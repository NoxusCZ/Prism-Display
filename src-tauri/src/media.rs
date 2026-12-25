use crate::{
    codec::*,
    display::{Display, FrameCapturer, VirtualDisplayHost},
    error::{Error, ResultOf},
    input::Input,
    renderer::{GpuSurface, Surface},
    transport::{video::Frame, Media},
};
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use tauri::{
    window::{Effect, EffectsBuilder},
    WebviewWindow,
};
pub fn effects(window: &WebviewWindow) {
    #[cfg(windows)]
    let effect = Effect::Mica;
    #[cfg(target_os = "macos")]
    let effect = Effect::HudWindow;
    let _ = window.set_effects(EffectsBuilder::new().effect(effect).build());
}
pub fn run(media: Media, window: &WebviewWindow) -> ResultOf<()> {
    if media.host {
        return share(media);
    }
    let _ = window.set_effects(None);
    window
        .set_fullscreen(true)
        .map_err(|e| Error::Message(e.to_string()))?;
    let _ = window.set_focus();
    let outcome = receive(media, window);
    let _ = window.set_fullscreen(false);
    effects(window);
    outcome
}
// Both encoders emit Annex B streams. Hardware may delay a keyframe request,
// so label the first coded slice from the actual output.
fn is_idr(bytes: &[u8]) -> bool {
    bytes
        .windows(4)
        .filter(|s| s[..3] == [0, 0, 1])
        .map(|s| s[3] & 31)
        .find(|kind| (1..=5).contains(kind))
        == Some(5)
}

pub(crate) fn share(m: Media) -> ResultOf<()> {
    let config = m.settings.config;
    let mut display = Display::mount(config)?;

    let bounds = display.bounds();
    let game_mode = m.settings.game_mode;
    if game_mode && (!cfg!(windows) || config.mode != crate::protocol::Mode::Extend) {
        return Err(Error::Message("Game mode requires Windows Extend.".into()));
    }
    std::thread::scope(|scope| {
        let (quit, done) = crossbeam_channel::bounded::<()>(0);
        let events = &m.input;
        scope.spawn(move || {
            let mut input = Input::new(bounds);
            #[cfg(windows)]
            let mut background = crate::input::background::Pointer::new(bounds);
            let mut handle = |e| {
                if matches!(e, HidEvent::ReleaseAll) {
                    // Dropping Input releases held keys and buttons on the input thread.
                    input = Input::new(bounds);
                    #[cfg(windows)]
                    { background = crate::input::background::Pointer::new(bounds); }
                    return;
                }
                #[cfg(windows)]
                if game_mode {
                    return background.handle(e);
                }
                input.handle(e)
            };
            loop {
                crossbeam_channel::select_biased! {
                    recv(done) -> _ => break,
                    recv(events) -> msg => {
                        let Ok(first)=msg else{break};
                        dispatch_input(std::iter::once(first).chain(events.try_iter().take(63)), &mut handle);
                    }
                }
            }
        });
        let result = capture(&m, &mut display);
        drop(quit);
        result
    })
}
use crate::protocol::HidEvent;
#[test]
fn coalescing_preserves_button_boundaries() {
    let motion = |x| HidEvent::MouseMove { x, y: 0. };
    let button = |down| HidEvent::MouseButton {
        x: 0.,
        y: 0.,
        button: 0,
        down,
    };
    let mut output = vec![];
    dispatch_input(
        [
            motion(0.1),
            motion(0.2),
            button(true),
            motion(0.3),
            motion(0.4),
            button(false),
        ]
        .into_iter(),
        |e| output.push(e),
    );
    assert!(matches!(
        output.as_slice(),
        [
            HidEvent::MouseMove { x: 0.2, .. },
            HidEvent::MouseButton { down: true, .. },
            HidEvent::MouseMove { x: 0.4, .. },
            HidEvent::MouseButton { down: false, .. }
        ]
    ));
}
fn dispatch_input(events: impl Iterator<Item = HidEvent>, mut handle: impl FnMut(HidEvent)) {
    let mut motion = None;
    for event in events {
        if matches!(event, HidEvent::MouseMove { .. }) {
            motion = Some(event);
            continue;
        }
        if let Some(e) = motion.take() {
            handle(e)
        }
        handle(event)
    }
    if let Some(e) = motion {
        handle(e)
    }
}
fn capture(m: &Media, display: &mut Display) -> ResultOf<()> {
    let config = m.settings.config;
    let mut rate = m.rate.load(Ordering::Relaxed);
    let mut encoder = Encoder::create(display)?;
    let interval = Duration::from_secs_f64(1. / config.refresh_rate as f64);
    let mut due = Instant::now();
    let mut index = 0;
    while !m.stopped.load(Ordering::Acquire) {
        if let Some(wait) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
        let bits = m.rate.load(Ordering::Relaxed);
        if bits != rate {
            encoder.set_bitrate(bits);
            rate = bits;
        }
        let timeout = if index > 0 && config.refresh_rate == 60 {
            0
        } else {
            4
        };
        let Some(texture) = display.acquire(timeout)? else {
            continue;
        };
        #[cfg(windows)]
        let _ = m.pointer.try_send(display.pointer());
        let start = Instant::now();
        // Keep a fixed cadence across small wake-up delays. After a static
        // interval restart the clock instead of trying to catch up in bursts.
        due = if start >= due + interval {
            start + interval
        } else {
            due + interval
        };
        let key = m.key.swap(false, Ordering::AcqRel) || index % config.refresh_rate == 0;
        let bytes = unsafe { encoder.encode(texture, key) }?;
        if bytes.is_empty() {
            if key {
                m.key.store(true, Ordering::Release);
            }
            continue;
        }
        let key = is_idr(&bytes);
        index += 1;
        if m.send
            .try_send(Frame {
                bytes,
                key,
                queued: Instant::now(),
                repeated: display.repeated,
                encode_ms: start.elapsed().as_secs_f32() * 1000.,
            })
            .is_err()
        {
            m.key.store(true, Ordering::Release)
        }
    }
    Ok(())
}
fn receive(m: Media, window: &WebviewWindow) -> ResultOf<()> {
    let c = m.settings.config;
    let surface = Surface::attach(window, c.width, c.height)?;
    present_stream(m, surface)
}
pub(crate) fn present_stream(m: Media, mut surface: Surface) -> ResultOf<()> {
    let mut decoder = Decoder::create(&surface, m.settings.config.refresh_rate)?;
    while !m.stopped.load(Ordering::Acquire) {
        let Ok(frame) = m.receive.recv_timeout(Duration::from_millis(25)) else {
            continue;
        };
        let start = Instant::now();
        if let Some(texture) = decoder.decode(&frame.bytes)? {
            let shown = unsafe { surface.present(texture)? };
            let _ = m.timing.try_send((
                start.elapsed().as_secs_f32() * 1000.,
                start.duration_since(frame.queued).as_secs_f32() * 1000.,
                shown,
            ));
        }
    }
    Ok(())
}

#[test]
fn distinguish_idr_from_parameter_sets_and_delta_frames() {
    assert!(!is_idr(&[]));
    assert!(!is_idr(&[0, 0, 1, 0x67, 0, 0, 0, 1, 0x68]));
    assert!(!is_idr(&[0, 0, 1, 0x41, 0, 0, 1, 0x65]));
    assert!(is_idr(&[0, 0, 1, 0x67, 0, 0, 0, 1, 0x65]));
}

#[test]
#[ignore = "Requires an interactive desktop. Sends one encrypted frame over loopback only."]
fn local_encode() {
    use crate::protocol::*;
    let mut d = Display::mount(DisplayConfig {
        width: 1920,
        height: 1080,
        refresh_rate: 60,
        mode: Mode::Mirror,
        hidpi: false,
        position: Position { x: 1, y: 0 },
    })
    .unwrap();
    let mut encoder = Encoder::create(&d).unwrap();
    let frame = d.acquire(1500).unwrap().expect("No desktop frame");
    let bytes = unsafe { encoder.encode(frame, true) }.unwrap();
    assert!(is_idr(&bytes));
    let bytes = crate::transport::tests::paired_transfer(Some(&bytes), true).unwrap();
    assert!(
        bytes
            .windows(4)
            .any(|s| s[..3] == [0, 0, 1] && s[3] & 31 == 7),
        "Expected H.264 parameter sets"
    );
    #[cfg(windows)]
    {
        let (_window, mut surface) = crate::renderer::TestWindow::hidden(1920, 1080);
        let mut decoder = Decoder::create(&surface, 60).unwrap();
        let mut displayed = 0;
        for _ in 0..5 {
            if let Some(frame) = decoder.decode(&bytes).unwrap() {
                displayed += u32::from(unsafe { surface.present(frame) }.unwrap());
            }
        }
        assert!(displayed > 0, "No GPU frames decoded");
    }
}
