//! Tests only. All three UDP sockets bind to 127.0.0.1.
use super::*;
use crate::{
    codec::*,
    display::{Display, FrameCapturer, VirtualDisplayHost},
    renderer::{GpuSurface, TestWindow},
};

fn mirror(width: u32, height: u32, refresh_rate: u32) -> DisplayConfig {
    DisplayConfig {
        width,
        height,
        refresh_rate,
        hidpi: false,
        mode: Mode::Mirror,
        position: Position { x: 1, y: 0 },
    }
}
fn wait_for(s: &Arc<Mutex<Status>>, expected: &str) {
    let start = Instant::now();
    loop {
        let current = s.lock().unwrap().clone();
        if current.state == expected {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "{} {} expected {}",
            current.state,
            current.error,
            expected
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
#[ignore]
fn disruption_and_reconnect() {
    let endpoint = || {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        socket2::SockRef::from(&socket)
            .set_recv_buffer_size(4 << 20)
            .unwrap();
        let addr = socket.local_addr().unwrap();
        let mut me = crate::discovery::local();
        me.ip = Ipv4Addr::LOCALHOST.to_string();
        me.port = addr.port();
        let (tx, actions) = bounded(64);
        let (sink, samples) = bounded(64);
        let status = Arc::<Mutex<Status>>::default();
        let network = Network {
            lan: None,
            me: me.clone(),
            socket,
            size: [1920, 1080],
            actions,
            status: status.clone(),
            app: None,
            quit: false,
            measurements: Some(sink),
            launch: Arc::new(move |m| {
                assert!(!m.settings.control);
                if m.host {
                    crate::media::share(m)
                } else {
                    let (_window, surface) = TestWindow::hidden(1920, 1080);
                    crate::media::present_stream(m, surface)
                }
            }),
        };
        (
            me,
            addr,
            tx,
            status,
            samples,
            thread::spawn(|| network.run()),
        )
    };
    let (_, sender, a, sa, _, ha) = endpoint();
    let (mut peer, receiver, b, sb, rx, hb) = endpoint();
    let proxy = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    peer.port = proxy.local_addr().unwrap().port();
    proxy
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    socket2::SockRef::from(&proxy)
        .set_recv_buffer_size(4 << 20)
        .unwrap();
    #[derive(PartialEq)]
    enum Stage {
        Decline,
        Clean,
        Loss,
        PauseSender,
        Offline,
        Done,
    }
    let (tx_stage, stage) = bounded(32);
    let relay = thread::spawn(move || {
        let mut buf = [0u8; 1600];
        let (mut forwarded, mut dropped, mut duplicated, mut burst, mut interrupted) =
            (0usize, 0, 0, 0, 0);
        let mut state = Stage::Clean;
        let mut declined = 0;
        loop {
            if let Ok(n) = stage.try_recv() {
                state = n;
            }
            if state == Stage::Done {
                break;
            }
            let Ok((len, src)) = proxy.recv_from(&mut buf) else {
                continue;
            };
            assert!(src == sender || src == receiver);
            if state == Stage::Decline && src == receiver && len > 32 && declined < 3 {
                declined += 1;
                continue;
            }
            if state == Stage::Offline {
                interrupted += 1;
                continue;
            }
            let dest = if src == sender { receiver } else { sender };
            if src == sender && len > 700 {
                forwarded += 1;
                if state == Stage::Loss {
                    if forwarded.is_multiple_of(37) {
                        dropped += 1;
                        continue;
                    }
                    if forwarded.is_multiple_of(43) {
                        duplicated += 1;
                        proxy.send_to(&buf[..len], dest).unwrap();
                    }
                }
            }
            if state == Stage::PauseSender && src == sender {
                burst += 1;
                continue;
            }
            proxy.send_to(&buf[..len], dest).unwrap();
        }
        println!("Large packets {forwarded}, intentional drops {dropped}, duplicates {duplicated}, burst drops {burst}, outage drops {interrupted}");
        assert_eq!(declined, 3);
        assert!(dropped > 0 && duplicated > 0 && burst > 0 && interrupted > 0);
    });
    let call = || {
        a.send(Action::Connect(
            peer.clone(),
            Settings {
                control: false,
                native: false,
                config: mirror(1920, 1080, 60),
            },
        ))
        .unwrap();
        wait_for(&sa, "pair");
        wait_for(&sb, "pair");
        assert_eq!(sa.lock().unwrap().code, sb.lock().unwrap().code);
    };
    let confirm = || {
        a.send(Action::Confirm).unwrap();
        b.send(Action::Confirm).unwrap();
        wait_for(&sa, "active");
        wait_for(&sb, "active");
    };
    call();
    a.send(Action::Confirm).unwrap();
    wait_for(&sa, "waiting");
    tx_stage.send(Stage::Decline).unwrap();
    thread::sleep(Duration::from_millis(150));
    b.send(Action::Stop).unwrap();
    wait_for(&sa, "idle");
    wait_for(&sb, "idle");
    assert!(rx.try_recv().is_err());
    tx_stage.send(Stage::Clean).unwrap();
    call();
    confirm();
    let sample = || {
        let s = rx.recv_timeout(Duration::from_secs(3)).unwrap();
        println!(
            "fps {:.1}, observed missing slices {:.2}%, encoder target {:.1} Mbps",
            s.fps, s.packet_loss_pct, s.target_mbps
        );
        s.fps
    };
    assert!(sample() > 0.);
    tx_stage.send(Stage::Loss).unwrap();
    for _ in 0..6 {
        assert!(sample() > 0.);
    }
    tx_stage.send(Stage::PauseSender).unwrap();
    thread::sleep(Duration::from_millis(500));
    tx_stage.send(Stage::Clean).unwrap();
    sample();
    for _ in 0..4 {
        assert!(sample() > 0.);
    }
    let lost = Instant::now();
    tx_stage.send(Stage::Offline).unwrap();
    wait_for(&sa, "idle");
    wait_for(&sb, "idle");
    println!(
        "Both returned to idle after {:.3}s",
        lost.elapsed().as_secs_f32()
    );
    assert!(lost.elapsed() < Duration::from_secs(3));
    assert!(sa.lock().unwrap().error.contains("Connection lost"));
    assert!(sb.lock().unwrap().error.contains("Connection lost"));
    tx_stage.send(Stage::Clean).unwrap();
    thread::sleep(Duration::from_millis(300));
    rx.try_iter().for_each(drop);
    call();
    confirm();
    assert!(sample() > 0.);
    assert!(sample() > 0.);
    b.send(Action::Stop).unwrap();
    wait_for(&sb, "idle");
    wait_for(&sa, "idle");
    a.send(Action::Quit).unwrap();
    b.send(Action::Quit).unwrap();
    ha.join().unwrap();
    hb.join().unwrap();
    tx_stage.send(Stage::Done).unwrap();
    relay.join().unwrap();
}

#[test]
#[ignore]
fn fixed_frame_timings() {
    for (w, h) in [(1920, 1080), (2560, 1440), (3840, 2160)] {
        let mut display = Display::mount(mirror(w, h, 60)).unwrap();
        let mut encoder = Encoder::create(&display).unwrap();
        let (_window, mut surface) = TestWindow::hidden(w, h);
        let mut decoder = Decoder::create(&surface, 60).unwrap();
        let texture = display.acquire(1500).unwrap().unwrap();
        let mut enc = vec![];
        let mut dec = vec![];
        let mut submitted = 0;
        for i in 0..330 {
            let t = Instant::now();
            let bytes = unsafe { encoder.encode(texture, i % 60 == 0) }.unwrap();
            let ms = t.elapsed().as_secs_f32() * 1000.;
            if bytes.is_empty() {
                continue;
            }
            if i >= 30 {
                enc.push(ms);
            }
            let t = Instant::now();
            if let Some(frame) = decoder.decode(&bytes).unwrap() {
                if unsafe { surface.present(frame) }.unwrap() {
                    submitted += 1;
                }
                if i >= 30 {
                    dec.push(t.elapsed().as_secs_f32() * 1000.);
                }
            }
        }
        assert!(submitted > 0);
        for (stage, mut samples) in [("encode", enc), ("decode+submit", dec)] {
            samples.sort_by(f32::total_cmp);
            let n = samples.len();
            assert!(n >= 290);
            println!(
                "{w}x{h} {stage} n={n} p50 {:.2} p95 {:.2} p99 {:.2} ms, submitted {submitted}",
                samples[n / 2],
                samples[n * 95 / 100],
                samples[n * 99 / 100]
            );
        }
    }
}
