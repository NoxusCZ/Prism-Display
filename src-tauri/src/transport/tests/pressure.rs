//! Real paired loopback sockets, synthetic frame data. No desktop capture.
use super::*;
use std::cell::Cell;

thread_local! {
    static BURST: Cell<Option<(Instant, u64)>> = const { Cell::new(None) };
}

pub(in crate::transport) fn simulate_pressure(size: usize) -> std::io::Result<()> {
    BURST.with(|state| {
        let Some((next, hits)) = state.get() else {
            return Ok(());
        };
        // Fail nine attempts in a row (three datagrams), including any retries.
        if hits.is_multiple_of(9) && (size < 1000 || Instant::now() < next) {
            return Ok(());
        }
        state.set(Some((Instant::now() + Duration::from_secs(12), hits + 1)));
        #[cfg(windows)]
        return Err(std::io::Error::from_raw_os_error(10035));
        #[cfg(not(windows))]
        Err(std::io::ErrorKind::WouldBlock.into())
    })
}

#[test]
fn uhd_backpressure_recovers_and_disconnects() {
    run(3840, 2160, 3);
}

#[test]
#[ignore = "Five minutes per resolution, synthetic video on localhost"]
fn long_session_with_busy_socket() {
    for (width, height) in [(3840, 2160), (2560, 1440)] {
        run(width, height, 300);
    }
}

fn run(width: u32, height: u32, seconds: u64) {
    let (progress, received) = bounded(1);
    let endpoint = |sender: bool| {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let options = socket2::SockRef::from(&socket);
        let _ = options.set_recv_buffer_size(4 << 20);
        let _ = options.set_send_buffer_size(2 << 20);
        let mut me = crate::discovery::local();
        me.ip = Ipv4Addr::LOCALHOST.to_string();
        me.port = socket.local_addr().unwrap().port();
        let (tx, actions) = bounded(8);
        let status = Arc::<Mutex<Status>>::default();
        let progress = progress.clone();
        let net = Network {
            lan: None,
            me: me.clone(),
            socket,
            size: [width, height],
            status: status.clone(),
            actions,
            app: None,
            quit: false,
            measurements: None,
            launch: Arc::new(move |m| {
                assert_eq!(m.host, sender);
                assert_eq!(m.settings.config.width, width);
                let mut next = Instant::now();
                let mut index = 0u64;
                let mut previous = next;
                let mut gap = Duration::ZERO;
                let size = if width == 3840 { 135_000 } else { 76_800 };
                while !m.stopped.load(Ordering::Acquire) {
                    if sender {
                        thread::sleep(next.saturating_duration_since(Instant::now()));
                        next = next.max(Instant::now() - Duration::from_millis(16))
                            + Duration::from_nanos(1_000_000_000 / 60);
                        let k = m.key.swap(false, Ordering::AcqRel) || index.is_multiple_of(60);
                        if m.send
                            .try_send(Frame {
                                bytes: vec![index as u8; size],
                                key: k,
                                encode_ms: 0.,
                                queued: Instant::now(),
                                repeated: false,
                            })
                            .is_err()
                        {
                            m.key.store(true, Ordering::Release);
                        }
                    } else {
                        let Ok(f) = m.receive.recv_timeout(Duration::from_millis(50)) else {
                            continue;
                        };
                        assert_eq!(f.bytes.len(), size);
                        assert!(f.bytes.iter().all(|v| *v == f.bytes[0]));
                        gap = gap.max(previous.elapsed());
                        previous = Instant::now();
                    }
                    index += 1;
                }
                if !sender {
                    progress.send((index, gap.max(previous.elapsed()))).unwrap();
                }
                Ok(())
            }),
        };
        (
            me,
            tx,
            status,
            thread::spawn(move || {
                if sender {
                    BURST.set(Some((Instant::now(), 0)));
                }
                net.run();
                BURST.get().map_or(0, |(_, hits)| hits)
            }),
        )
    };
    let (_, a, sa, ha) = endpoint(true);
    let (peer, b, sb, hb) = endpoint(false);
    let config = DisplayConfig {
        width,
        height,
        hidpi: false,
        mode: Mode::Extend,
        refresh_rate: 60,
        position: Position { x: 1, y: 0 },
    };
    a.send(Action::Connect(
        peer,
        Settings {
            config,
            control: false,
            game_mode: false,
            native: false,
        },
    ))
    .unwrap();
    wait(&sa, "pair");
    wait(&sb, "pair");
    a.send(Action::Confirm).unwrap();
    b.send(Action::Confirm).unwrap();
    wait(&sa, "active");
    wait(&sb, "active");
    for _ in 0..seconds {
        thread::sleep(Duration::from_secs(1));
        for state in [&sa, &sb] {
            let s = state.lock().unwrap();
            assert_eq!(s.state, "active", "{}", s.error);
        }
    }
    b.send(Action::Stop).unwrap();
    wait(&sa, "idle");
    wait(&sb, "idle");
    a.send(Action::Quit).unwrap();
    b.send(Action::Quit).unwrap();
    let failures = ha.join().unwrap();
    hb.join().unwrap();
    let (frames, gap) = received.recv_timeout(Duration::from_secs(1)).unwrap();
    println!("{width}x{height} {seconds}s: {failures} busy sends, {frames} frames delivered, longest gap {gap:?}");
    assert!(failures >= 9 * seconds.div_ceil(12));
    assert!(frames > 30 * seconds && gap < Duration::from_secs(2));
}
