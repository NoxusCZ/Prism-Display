mod crypto;
mod link;
use link::Link;
pub mod video;
use crate::{
    discovery::PORT,
    display::watchdog::Watchdog,
    error::{Error, ResultOf},
    protocol::*,
};
use crossbeam_channel::{bounded, Receiver, Sender};
use crypto::{Cipher, Offer};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};
use video::{Frame, Jitter};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    pub config: DisplayConfig,
    pub control: bool,
    pub native: bool,
    // Omit when disabled to preserve old pairing transcripts.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub game_mode: bool,
}
#[derive(Serialize, Default, Clone)]
pub struct Status {
    pub game_text: bool,
    pub windows_host: bool,
    pub live_control: bool,
    pub awake: Option<bool>,
    #[cfg(test)]
    #[serde(skip)]
    pub power_checks: usize,
    pub state: String,
    pub host: bool,
    pub peer: String,
    pub code: String,
    pub settings: Option<Settings>,
    pub error: String,
    pub wired: bool,
}
pub enum Action {
    SetControl(String, bool),
    Connect(DeviceInfo, Settings),
    Confirm,
    Stop,
    Input(HidEvent),
    Change(DisplayConfig),
    Quit,
}
pub struct Media {
    pub host: bool,
    pub settings: Settings,
    pub stopped: Arc<AtomicBool>,
    pub key: Arc<AtomicBool>,
    pub input: Receiver<HidEvent>,
    pub send: Sender<Frame>,
    pub receive: Receiver<Frame>,
    pub timing: Sender<(f32, f32, bool)>,
    pub rate: Arc<std::sync::atomic::AtomicU32>,
    pub pointer: Sender<[f32; 2]>,
}
type Launch = Arc<dyn Fn(Media) -> ResultOf<()> + Send + Sync>;
#[derive(Serialize, Deserialize)]
struct Hello {
    #[serde(default)]
    game_text: bool,
    #[serde(default)]
    windows: bool,
    #[serde(default)]
    live_control: bool,
    version: u32,
    public: [u8; 32],
    name: String,
    settings: Option<Settings>,
    size: [u32; 2],
}
#[derive(Serialize, Deserialize)]
enum Control {
    Permission(bool),
    Ping(u64),
    Pong(u64),
    Accept,
    Stop(String),
    Input(HidEvent),
    Change(DisplayConfig),
    Nack(u32, Vec<u16>),
    Key,
    Stats(TelemetryStats),
    Pointer([f32; 2]),
}
struct Channel {
    addr: SocketAddr,
    cipher: Cipher,
    seq: u32,
    expect: u32,
    inflight: BTreeMap<u32, (Instant, Vec<u8>)>,
    buffer: BTreeMap<u32, Control>,
}
impl Channel {
    fn send(&mut self, s: &Link, c: Control, reliable: bool) -> ResultOf<()> {
        let seq = if reliable {
            self.seq += 1;
            self.seq
        } else {
            0
        };
        let mut b = seq.to_be_bytes().to_vec();
        b.extend(serde_json::to_vec(&c)?);
        // Even a locally dropped reliable datagram must enter the retry queue.
        s.send_to(&self.cipher.seal(&b), self.addr)?;
        if reliable {
            self.inflight.insert(seq, (Instant::now(), b));
        }
        Ok(())
    }
    fn retry(&mut self, s: &Link) -> ResultOf<()> {
        if self.inflight.len() > 512 {
            return Err(Error::Message("Control connection stalled".into()));
        }
        for (t, b) in self.inflight.values_mut() {
            if t.elapsed() > Duration::from_millis(28) {
                let sent = s.send_to(&self.cipher.seal(b), self.addr)?;
                *t = Instant::now();
                if sent == 0 {
                    break;
                }
            }
        }
        Ok(())
    }
    fn receive(
        &mut self,
        s: &Link,
        data: &mut [u8],
        jitter: &mut Jitter,
        video: bool,
    ) -> Vec<Control> {
        let mut out = vec![];
        let Some(b) = self.cipher.open(data) else {
            return out;
        };
        if b.len() < 5 {
            return out;
        }
        let seq = u32::from_be_bytes(b[0..4].try_into().unwrap());
        if seq == MAGIC {
            if video {
                jitter.add(b)
            }
            return out;
        }
        if seq == u32::MAX {
            if b.len() == 8 {
                self.inflight
                    .remove(&u32::from_be_bytes(b[4..8].try_into().unwrap()));
            }
            return out;
        }
        let Ok(ctrl) = serde_json::from_slice(&b[4..]) else {
            return out;
        };
        if seq == 0 {
            out.push(ctrl)
        } else if seq <= self.expect + 512 {
            let mut ack = u32::MAX.to_be_bytes().to_vec();
            ack.extend(seq.to_be_bytes());
            let _ = s.send_to(&self.cipher.seal(&ack), self.addr);
            if seq >= self.expect {
                self.buffer.insert(seq, ctrl);
            }
            while let Some(c) = self.buffer.remove(&self.expect) {
                self.expect += 1;
                out.push(c);
            }
        }
        out
    }
}
fn next_rate(bits: u32, ceiling: u32, peer: &TelemetryStats, clean: &mut u8) -> u32 {
    if peer.packet_loss_pct > 1. || peer.skipped > 1 {
        *clean = 0;
        (bits * 4 / 5).max(3_000_000)
    } else if peer.packet_loss_pct < 0.2 && peer.skipped == 0 {
        *clean += 1;
        if *clean >= 4 {
            *clean = 0;
            (bits + 1_000_000).min(ceiling)
        } else {
            bits
        }
    } else {
        *clean = 0;
        bits
    }
}
fn valid_hello(data: &[u8]) -> Option<Hello> {
    let h: Hello = serde_json::from_slice(data).ok()?;
    (h.version == 1 && h.settings.as_ref().is_some_and(|s| s.config.valid()) && h.name.len() < 256)
        .then_some(h)
}
pub struct Network {
    socket: UdpSocket,
    lan: Option<crate::discovery::Lan>,
    me: DeviceInfo,
    size: [u32; 2],
    pub status: Arc<Mutex<Status>>,
    actions: Receiver<Action>,
    launch: Launch,
    app: Option<AppHandle>,
    quit: bool,
    #[cfg(test)]
    measurements: Option<Sender<TelemetryStats>>,
}
impl Network {
    pub fn bind(
        me: DeviceInfo,
        size: [u32; 2],
        actions: Receiver<Action>,
        app: AppHandle,
        peers: crate::discovery::Peers,
        launch: Launch,
    ) -> ResultOf<Self> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, PORT))?;
        let sock = socket2::SockRef::from(&socket);
        let _ = sock.set_recv_buffer_size(4 << 20);
        let _ = sock.set_send_buffer_size(2 << 20);
        Ok(Self {
            lan: Some(crate::discovery::Lan::new(&socket, &me, peers)),
            socket,
            me,
            size,
            status: Arc::default(),
            actions,
            app: Some(app),
            launch,
            quit: false,
            #[cfg(test)]
            measurements: None,
        })
    }
    pub fn run(mut self) {
        let mut error = String::new();
        while !self.quit {
            *self.status.lock().unwrap() = Status {
                state: "idle".into(),
                error,
                ..Default::default()
            };
            error = self.wait().err().map(|e| e.to_string()).unwrap_or_default();
        }
    }
    fn wait(&mut self) -> ResultOf<()> {
        self.socket
            .set_read_timeout(Some(Duration::from_millis(40)))?;
        let mut data = [0; 1600];
        loop {
            while let Ok(a) = self.actions.try_recv() {
                match a {
                    Action::Quit => {
                        self.quit = true;
                        return Ok(());
                    }
                    Action::Connect(peer, settings) => {
                        if !settings.config.valid() {
                            return Err(Error::Message("Invalid display settings.".into()));
                        }
                        let ip = peer
                            .ip
                            .parse::<Ipv4Addr>()
                            .map_err(|_| Error::Message("Enter an IPv4 address.".into()))?;
                        if ip.is_multicast()
                            || ip.is_unspecified()
                            || ip.is_broadcast()
                            || (!cfg!(test) && ip.is_loopback())
                        {
                            return Err(Error::Message(
                                "Enter another computer's local IPv4 address.".into(),
                            ));
                        }
                        return self.pair(
                            (ip, peer.port).into(),
                            Some(settings),
                            None,
                            peer.connection_type == ConnectionType::UsbBridge || ip.is_link_local(),
                            Link::Udp(self.socket.try_clone()?),
                        );
                    }
                    _ => {}
                }
            }
            if let Some(lan) = &mut self.lan {
                lan.tick(&self.socket);
                if let Some(Ok((stream, addr))) = lan.listener.as_ref().map(|l| l.accept()) {
                    if lan.nearby(addr) || (cfg!(test) && addr.ip().is_loopback()) {
                        if let Ok(link) = Link::tcp(stream) {
                            if let Ok((n, _)) = link.recv_from(&mut data) {
                                if let Some(hello) = valid_hello(&data[..n]) {
                                    return self.pair(addr, None, Some(hello), false, link);
                                }
                            }
                        }
                    }
                }
            }
            if let Ok((n, addr)) = self.socket.recv_from(&mut data) {
                if let Some(lan) = &mut self.lan {
                    lan.observe(addr, &data[..n]);
                }
                if let Ok(hello) = serde_json::from_slice::<Hello>(&data[..n]) {
                    if hello.version == 1
                        && hello.settings.as_ref().is_some_and(|s| s.config.valid())
                        && hello.name.len() < 256
                    {
                        return self.pair(
                            addr,
                            None,
                            Some(hello),
                            matches!(addr.ip(),std::net::IpAddr::V4(ip) if ip.is_link_local()),
                            Link::Udp(self.socket.try_clone()?),
                        );
                    }
                }
            }
        }
    }
    fn pair(
        &mut self,
        addr: SocketAddr,
        request: Option<Settings>,
        incoming: Option<Hello>,
        wired: bool,
        mut link: Link,
    ) -> ResultOf<()> {
        let host = request.is_some();
        let offer = Offer::new()?;
        let hello = serde_json::to_vec(&Hello {
            game_text: true,
            windows: cfg!(windows),
            live_control: true,
            version: 1,
            public: offer.public,
            name: self.me.name.clone(),
            settings: request.clone(),
            size: self.size,
        })?;
        link.set_read_timeout(Some(Duration::from_millis(2)))?;
        *self.status.lock().unwrap() = Status {
            host,
            state: "calling".into(),
            peer: addr.to_string(),
            settings: request.clone(),
            wired,
            ..Default::default()
        };
        let start = Instant::now();
        let mut b = [0; 1600];
        let remote = if let Some(h) = incoming {
            link.send_to(&hello, addr)?;
            h
        } else {
            let mut sent = None;
            let mut tried_tcp = false;
            loop {
                if start.elapsed().as_secs() > 10 {
                    return Err(Error::Message("No response from the receiver. Open PrismDisplay on both devices, allow Local Network on Mac and private network access on Windows. Check port 48972 and guest Wi-Fi isolation.".into()));
                }
                if !tried_tcp && start.elapsed() >= Duration::from_secs(2) {
                    tried_tcp = true;
                    if (cfg!(test) && addr.ip().is_loopback())
                        || (addr.port() == PORT
                            && self.lan.as_ref().is_some_and(|l| l.nearby(addr)))
                    {
                        if let Ok(stream) =
                            std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(800))
                        {
                            let mut tcp = Link::tcp(stream)?;
                            tcp.send_to(&hello, addr)?;
                            if let Ok((n, _)) = tcp.recv_from(&mut b) {
                                if let Ok(h) = serde_json::from_slice::<Hello>(&b[..n]) {
                                    if h.version == 1 && h.settings.is_none() {
                                        tcp.set_read_timeout(Some(Duration::from_millis(2)))?;
                                        link = tcp;
                                        break h;
                                    }
                                }
                            }
                        }
                    }
                }
                if sent.is_none_or(|t: Instant| t.elapsed() > Duration::from_millis(350)) {
                    link.send_to(&hello, addr)?;
                    sent = Some(Instant::now());
                }
                match self.actions.try_recv() {
                    Ok(Action::Quit) => {
                        self.quit = true;
                        return Ok(());
                    }
                    Ok(Action::Stop) => return Ok(()),
                    _ => {}
                }
                if let Ok((n, a)) = link.recv_from(&mut b) {
                    if a != addr {
                        continue;
                    }
                    if let Ok(h) = serde_json::from_slice::<Hello>(&b[..n]) {
                        if h.version == 1 && h.settings.is_none() {
                            break h;
                        }
                    }
                }
            }
        };
        let mut settings = request.or(remote.settings).unwrap();
        if settings.native {
            let [w, h] = if host { remote.size } else { self.size };
            settings.config.width = w.min(4096) & !1;
            settings.config.height = h.min(4096) & !1;
        }
        if !settings.config.valid() {
            return Err(Error::Message("Unsupported receiver size.".into()));
        }
        let cipher = offer.pair(remote.public, host, &serde_json::to_vec(&settings)?)?;
        *self.status.lock().unwrap() = Status {
            state: "pair".into(),
            live_control: remote.live_control,
            game_text: remote.game_text,
            windows_host: if host { cfg!(windows) } else { remote.windows },
            host,
            peer: format!("{} · {}", remote.name, addr.ip()),
            code: cipher.code.clone(),
            settings: Some(settings.clone()),
            wired,
            ..Default::default()
        };
        let mut ch = Channel {
            addr,
            cipher,
            seq: 0,
            expect: 1,
            inflight: BTreeMap::new(),
            buffer: BTreeMap::new(),
        };
        let mut approved = false;
        let mut accepted = false;
        loop {
            if start.elapsed().as_secs() > 60 {
                return Err(Error::Message("Pairing timed out.".into()));
            }
            if let Ok(cmd) = self.actions.try_recv() {
                match cmd {
                    Action::Confirm => {
                        approved = true;
                        self.status.lock().unwrap().state = "waiting".into();
                        ch.send(&link, Control::Accept, true)?;
                    }
                    Action::Stop | Action::Quit => {
                        self.quit = matches!(cmd, Action::Quit);
                        // Reliable controls are acknowledged by Channel::receive.
                        ch.send(&link, Control::Stop(String::new()), true)?;
                        let stop = ch.seq;
                        let until = Instant::now() + Duration::from_millis(180);
                        while ch.inflight.contains_key(&stop) && Instant::now() < until {
                            if let Ok((n, peer)) = link.recv_from(&mut b) {
                                if peer == addr {
                                    ch.receive(&link, &mut b[..n], &mut Jitter::default(), false);
                                }
                            }
                            ch.retry(&link)?;
                        }
                        return Ok(());
                    }
                    _ => {}
                }
            }
            ch.retry(&link)?;
            if let Ok((n, a)) = link.recv_from(&mut b) {
                if a != addr {
                    continue;
                }
                if !host && b[0] == b'{' && serde_json::from_slice::<Hello>(&b[..n]).is_ok() {
                    link.send_to(&hello, addr)?;
                    continue;
                }
                for c in ch.receive(&link, &mut b[..n], &mut Jitter::default(), false) {
                    match c {
                        Control::Accept => accepted = true,
                        Control::Stop(_) => return Ok(()),
                        _ => {}
                    }
                }
            }
            if approved && accepted {
                break;
            }
        }
        self.status.lock().unwrap().state = "active".into();
        let result = self.stream(host, settings, wired, &mut ch, &mut link);
        let msg = result
            .as_ref()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        for _ in 0..3 {
            let _ = ch.send(&link, Control::Stop(msg.clone()), false);
        }
        result
    }
    fn stream(
        &mut self,
        host: bool,
        mut settings: Settings,
        wired: bool,
        ch: &mut Channel,
        s: &mut Link,
    ) -> ResultOf<()> {
        let dog = Watchdog::start();
        let launch = self.launch.clone();
        let key = Arc::new(AtomicBool::new(true));
        let (input, events) = bounded(512);
        let (send, outgoing) = bounded(1);
        let cfg = settings.config;
        let ceiling = (cfg.width * cfg.height / 6 * cfg.refresh_rate).clamp(6_000_000, 65_000_000);
        let rate = Arc::new(std::sync::atomic::AtomicU32::new(ceiling));
        let (incoming, receive) = bounded(2);
        let (timing, timings) = bounded(100);
        let (pointer, pointers) = bounded(4);
        let media = Media {
            host,
            settings: settings.clone(),
            stopped: dog.stopped.clone(),
            key: key.clone(),
            input: events,
            rate: rate.clone(),
            send,
            receive,
            timing,
            pointer,
        };
        let mut last_position = [-1.; 2];
        let mut last_pointer = Instant::now();
        let worker = thread::spawn(move || launch(media));

        let result = (|| {
            // Both peers enter here only after mutual approval. Release before
            // joining the media worker, even on a timeout or transport error.
            let mut awake = crate::display::DisplayAwake::default();
            let mut jitter = Jitter {
                delay: if wired { 1 } else { 2 },
                ..Default::default()
            };
            let start = Instant::now();
            let mut power_check = start;
            let mut resume_video = start;
            let mut next_cut = start;
            let mut ping = start;
            let mut last = start;
            let mut data = [0; 1600];
            let mut id = 0;
            let mut cache: VecDeque<(u32, Vec<Vec<u8>>)> = VecDeque::new();
            let mut datagram = Vec::with_capacity(1200);
            let mut bytes = 0;
            let mut count = 0;
            let mut stats = TelemetryStats::default();
            let mut fresh = 0;
            let mut clean = 0;
            let mut sender_queue = 0.;
            let mut receiver_queue = 0.;
            let mut last_key = start;
            s.set_nonblocking(true)?;
            loop {
                if dog.stopped.load(Ordering::Acquire) {
                    return Err(Error::Message(
                        "Connection lost. The display has been released.".into(),
                    ));
                }
                if worker.is_finished() {
                    return Ok(());
                }
                let now = start.elapsed().as_micros() as u64;
                if Instant::now() >= power_check {
                    let ok = awake.refresh();
                    let mut status = self.status.lock().unwrap();
                    status.awake = Some(ok);
                    #[cfg(test)]
                    {
                        status.power_checks += 1;
                    }
                    power_check = Instant::now() + Duration::from_secs(10);
                }
                if ping.elapsed() >= Duration::from_millis(240) {
                    ch.send(s, Control::Ping(now), false)?;
                    ping = Instant::now();
                }
                ch.retry(s)?;
                for cmd in self.actions.try_iter() {
                    match cmd {
                        Action::Stop | Action::Quit => {
                            self.quit = matches!(cmd, Action::Quit);
                            return Ok(());
                        }
                        Action::SetControl(code, enabled) if host => {
                            let mut status = self.status.lock().unwrap();
                            if !status.live_control
                                || status.code != code
                                || settings.control == enabled
                            {
                                continue;
                            }
                            settings.control = enabled;
                            status.settings = Some(settings.clone());
                            drop(status);
                            if !enabled {
                                input.try_send(HidEvent::ReleaseAll).map_err(|_| {
                                    Error::Message("Input queue full. Control stopped.".into())
                                })?;
                            }
                            ch.send(s, Control::Permission(enabled), true)?;
                        }
                        Action::Input(e) if !host && settings.control => {
                            let reliable = !matches!(e, HidEvent::MouseMove { .. });
                            ch.send(s, Control::Input(e), reliable)?;
                        }
                        Action::Change(c) if !host && c.valid() => {
                            ch.send(s, Control::Change(c), true)?
                        }
                        _ => {}
                    }
                }
                if host {
                    if let Some(position) = pointers.try_iter().last() {
                        if position != last_position
                            || last_pointer.elapsed() >= Duration::from_millis(500)
                        {
                            ch.send(s, Control::Pointer(position), false)?;
                            last_position = position;
                            last_pointer = Instant::now();
                        }
                    }
                    if Instant::now() < resume_video {
                        if outgoing.try_recv().is_ok() {
                            key.store(true, Ordering::Release);
                        }
                    } else if let Ok(f) = outgoing.try_recv() {
                        id += 1;
                        stats.encode_ms = f.encode_ms;
                        sender_queue = f.queued.elapsed().as_secs_f32() * 1000.;
                        let parts = video::split(&f, id, now);
                        let mut dropped = 0;
                        for part in &parts {
                            ch.cipher.seal_into(part, &mut datagram);
                            let sent = s.send_to(&datagram, ch.addr)?;
                            bytes += sent;
                            if sent == 0 {
                                dropped += 1;
                                // Let parity / NACK repair isolated drops. Under
                                // sustained pressure leave room for heartbeats.
                                if dropped >= 3 {
                                    break;
                                }
                            }
                        }
                        if dropped >= 3 || parts.is_empty() {
                            let blocked = Instant::now();
                            resume_video = blocked + Duration::from_millis(25);
                            key.store(true, Ordering::Release);
                            clean = 0;
                            if blocked >= next_cut {
                                let bits = rate.load(Ordering::Relaxed);
                                rate.store((bits * 4 / 5).max(3_000_000), Ordering::Relaxed);
                                next_cut = blocked + Duration::from_secs(1);
                            }
                        } else {
                            count += 1;
                            fresh += u32::from(!f.repeated);
                            cache.push_back((id, parts));
                            if cache.len() > 8 {
                                cache.pop_front();
                            }
                        }
                    }
                } else {
                    let (frame, nack) = jitter.poll();
                    if let Some(f) = frame {
                        if incoming.try_send(f).is_err() {
                            jitter.invalidate();
                        }
                    }
                    if let Some((id, lost)) = nack {
                        ch.send(s, Control::Nack(id, lost), false)?;
                    }
                    if jitter.request_key && last_key.elapsed() > Duration::from_millis(75) {
                        ch.send(s, Control::Key, false)?;
                        jitter.request_key = false;
                        last_key = Instant::now();
                    }
                    for (ms, wait, shown) in timings.try_iter() {
                        receiver_queue = wait;
                        if !shown {
                            jitter.skipped += 1;
                            continue;
                        }
                        count += 1;
                        stats.decode_ms = ms;
                    }
                }
                if last.elapsed() >= Duration::from_secs(1) {
                    let sec = last.elapsed().as_secs_f32();
                    stats.fps = count as f32 / sec;
                    stats.bitrate_mbps = bytes as f32 * 8. / sec / 1e6;
                    if !host {
                        stats.packet_loss_pct =
                            100. * jitter.missing as f32 / jitter.slices.max(1) as f32;
                        stats.skipped = std::mem::take(&mut jitter.skipped);
                        jitter.missing = 0;
                        jitter.slices = 0;
                    }
                    if host {
                        stats.source_fps = fresh as f32 / sec;
                        fresh = 0;
                        stats.target_mbps = rate.load(Ordering::Relaxed) as f32 / 1e6;
                    }
                    stats.queue_ms = if host { sender_queue } else { receiver_queue };
                    stats.total_latency_ms = stats.encode_ms
                        + stats.network_ms
                        + stats.decode_ms
                        + sender_queue
                        + receiver_queue;
                    ch.send(s, Control::Stats(stats), false)?;
                    stats.queue_ms = sender_queue + receiver_queue;
                    #[cfg(test)]
                    if let Some(sink) = &self.measurements {
                        let _ = sink.try_send(stats);
                    }
                    if let Some(app) = &self.app {
                        let _ = app.emit("telemetry-update", stats);
                    }
                    if host {
                        stats.retransmits = 0;
                    }
                    last = Instant::now();
                    bytes = 0;
                    count = 0;
                }
                if let Ok((n, addr)) = s.recv_from(&mut data) {
                    if addr != ch.addr {
                        continue;
                    }
                    if !host {
                        bytes += n;
                    }
                    for control in ch.receive(s, &mut data[..n], &mut jitter, !host) {
                        match control {
                            Control::Stop(reason) => {
                                return if reason.is_empty() {
                                    Ok(())
                                } else {
                                    Err(Error::Message(reason))
                                }
                            }
                            Control::Ping(t) => ch.send(s, Control::Pong(t), false)?,
                            Control::Pong(t) => {
                                dog.ack();
                                stats.network_ms =
                                    (start.elapsed().as_micros() as u64).saturating_sub(t) as f32
                                        / 2000.;
                            }
                            Control::Nack(n, parts) if host && Instant::now() >= resume_video => {
                                if let Some((_, saved)) = cache.iter().find(|f| f.0 == n) {
                                    for index in parts.into_iter().take(100) {
                                        if let Some(p) = saved.get(index as usize) {
                                            ch.cipher.seal_into(p, &mut datagram);
                                            let sent = s.send_to(&datagram, ch.addr)?;
                                            if sent == 0 {
                                                break;
                                            }
                                            stats.retransmits += 1;
                                            bytes += sent;
                                        }
                                    }
                                }
                            }
                            Control::Key if host => key.store(true, Ordering::Release),
                            Control::Pointer(p) if !host => {
                                if let Some(app) = &self.app {
                                    let _ = app.emit("desktop-pointer", p);
                                }
                            }
                            Control::Permission(enabled) if !host => {
                                settings.control = enabled;
                                self.status.lock().unwrap().settings = Some(settings.clone());
                            }
                            Control::Input(e) if host && settings.control => {
                                input.try_send(e).map_err(|_| {
                                    Error::Message("Too many pending input events.".into())
                                })?
                            }
                            Control::Stats(peer) => {
                                if host {
                                    receiver_queue = peer.queue_ms;
                                    stats.skipped = peer.skipped;
                                    let bits = rate.load(Ordering::Relaxed);
                                    rate.store(
                                        next_rate(bits, ceiling, &peer, &mut clean),
                                        Ordering::Relaxed,
                                    );
                                    stats.decode_ms = peer.decode_ms;
                                    stats.packet_loss_pct = peer.packet_loss_pct
                                } else {
                                    sender_queue = peer.queue_ms;
                                    stats.retransmits = peer.retransmits;
                                    stats.target_mbps = peer.target_mbps;
                                    stats.source_fps = peer.source_fps;
                                    stats.encode_ms = peer.encode_ms;
                                }
                            }
                            Control::Change(cfg) if host && cfg.valid() => {
                                if let Some(app) = &self.app {
                                    let _ = app.emit("display-request", cfg);
                                }
                            }
                            _ => {}
                        }
                    }
                } else {
                    thread::sleep(Duration::from_micros(350))
                }
            }
        })();
        let _ = s.set_nonblocking(false);
        dog.stop();
        drop(input);
        worker
            .join()
            .map_err(|_| Error::Message("Media worker ended unexpectedly.".into()))??;
        result
    }
}
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    mod pressure;
    pub(super) use pressure::simulate_pressure;
    fn wait(s: &Mutex<Status>, state: &str) {
        let start = Instant::now();
        loop {
            let status = s.lock().unwrap();
            if status.state == state {
                break;
            }
            assert!(
                start.elapsed() < Duration::from_secs(6),
                "expected {state}, got {} {}",
                status.state,
                status.error
            );
            drop(status);
            thread::sleep(Duration::from_millis(10));
        }
    }
    #[test]
    fn pair_two_sockets() {
        assert!(paired_transfer(None, true).is_none());
    }

    #[test]
    fn view_only_blocks_input() {
        assert!(paired_transfer(None, false).is_none());
    }

    #[test]
    fn bitrate_backs_off_and_recovers_gradually() {
        let mut clean = 0;
        let mut peer = TelemetryStats {
            skipped: 2,
            ..Default::default()
        };
        let cap = 20_000_000;
        let mut rate = next_rate(cap, cap, &peer, &mut clean);
        assert_eq!(rate, 16_000_000);
        peer.skipped = 0;
        for _ in 0..4 {
            rate = next_rate(rate, cap, &peer, &mut clean);
        }
        assert_eq!(rate, 17_000_000);
        peer.packet_loss_pct = 3.;
        for _ in 0..40 {
            rate = next_rate(rate, cap, &peer, &mut clean);
        }
        assert_eq!(rate, 3_000_000);
    }

    #[test]
    fn repeated_pair_and_decline() {
        let endpoint = || {
            let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            let mut me = crate::discovery::local();
            me.ip = Ipv4Addr::LOCALHOST.to_string();
            me.port = socket.local_addr().unwrap().port();
            let (tx, actions) = bounded(8);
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
                measurements: None,
                launch: Arc::new(|_| panic!("No capture without consent from both sides")),
            };
            (me, tx, status, thread::spawn(|| network.run()))
        };
        let (_, a, sa, ha) = endpoint();
        let (peer, b, sb, hb) = endpoint();
        let config = DisplayConfig {
            width: 1920,
            height: 1080,
            hidpi: false,
            mode: Mode::Mirror,
            refresh_rate: 60,
            position: Position { x: 1, y: 0 },
        };
        for i in 0..100 {
            a.send(Action::Connect(
                peer.clone(),
                Settings {
                    control: false,
                    game_mode: false,
                    native: false,
                    config,
                },
            ))
            .unwrap();
            wait(&sa, "pair");
            wait(&sb, "pair");
            assert_eq!(sa.lock().unwrap().code, sb.lock().unwrap().code);
            let (confirm, status, cancel) = if i % 2 == 0 {
                (&a, &sa, &b)
            } else {
                (&b, &sb, &a)
            };
            confirm.send(Action::Confirm).unwrap();
            wait(status, "waiting");
            cancel.send(Action::Stop).unwrap();
            wait(&sa, "idle");
            wait(&sb, "idle");
        }
        a.send(Action::Quit).unwrap();
        b.send(Action::Quit).unwrap();
        ha.join().unwrap();
        hb.join().unwrap();
    }

    pub(crate) fn paired_transfer(frame: Option<&[u8]>, control: bool) -> Option<Vec<u8>> {
        transfer(frame, control, false, false)
    }
    #[test]
    fn direct_ip_falls_back_to_tcp_when_udp_is_silent() {
        let bytes = vec![77; 64512];
        assert_eq!(
            transfer(Some(&bytes), false, true, false).unwrap().len(),
            bytes.len()
        );
    }
    #[test]
    fn idle_session_renews_power_on_both_peers() {
        transfer(None, false, false, true);
    }

    fn transfer(
        frame: Option<&[u8]>,
        control: bool,
        tcp: bool,
        idle_test: bool,
    ) -> Option<Vec<u8>> {
        let silent = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let payload = frame.map(|f| Arc::new(f.to_vec()));
        let (video_tx, video_rx) = bounded(1);
        let (delivered, rx) = bounded(8);
        let endpoint = |receiver: bool| {
            let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            // macOS may cap the permitted UDP buffer below our preferred size.
            let _ = socket2::SockRef::from(&socket).set_recv_buffer_size(4 << 20);
            let payload = payload.clone();
            let video_tx = video_tx.clone();
            let mut me = crate::discovery::local();
            me.ip = "127.0.0.1".into();
            me.port = socket.local_addr().unwrap().port();
            let (tx, actions) = bounded(8);
            let status = Arc::<Mutex<Status>>::default();
            let delivered = delivered.clone();
            if receiver && tcp {
                me.port = silent.local_addr().unwrap().port();
            }
            let lan = (receiver && tcp)
                .then(|| crate::discovery::Lan::new(&socket, &me, Default::default()));
            let net = Network {
                lan,
                me: me.clone(),
                socket,
                size: [1920, 1080],
                actions,
                status: status.clone(),
                app: None,
                quit: false,
                measurements: None,
                launch: Arc::new(move |m| {
                    if let Some(bytes) = &payload {
                        if m.host {
                            m.send
                                .send(Frame {
                                    bytes: bytes.to_vec(),
                                    key: true,
                                    encode_ms: 0.,
                                    queued: Instant::now(),
                                    repeated: false,
                                })
                                .unwrap();
                        } else {
                            let packet = m.receive.recv_timeout(Duration::from_secs(2)).unwrap();
                            video_tx.send(packet.bytes).unwrap();
                        }
                    }
                    while !m.stopped.load(Ordering::Acquire) {
                        if let Ok(e) = m.input.recv_timeout(Duration::from_millis(15)) {
                            delivered.send(e).unwrap();
                        }
                    }
                    Ok(())
                }),
            };
            (me, tx, status, thread::spawn(|| net.run()))
        };
        let (_, a, sa, ha) = endpoint(false);
        let (peer, b, sb, hb) = endpoint(true);
        let config = DisplayConfig {
            width: 1280,
            height: 720,
            hidpi: false,
            mode: Mode::Extend,
            refresh_rate: 60,
            position: Position { x: 1, y: 0 },
        };
        a.send(Action::Connect(
            peer,
            Settings {
                config,
                control,
                native: true,
                game_mode: false,
            },
        ))
        .unwrap();
        wait(&sa, "pair");
        wait(&sb, "pair");
        assert_eq!(sa.lock().unwrap().code, sb.lock().unwrap().code);
        a.send(Action::Confirm).unwrap();
        wait(&sa, "waiting");
        assert_eq!(sb.lock().unwrap().state, "pair");
        assert_eq!(sa.lock().unwrap().awake, None);
        assert_eq!(sb.lock().unwrap().awake, None);
        b.send(Action::Confirm).unwrap();
        wait(&sa, "active");
        wait(&sb, "active");
        let output = frame.map(|original| {
            let reassembled = video_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            assert!(reassembled == original, "UDP frame corrupted");
            reassembled
        });
        assert_eq!(
            sa.lock().unwrap().settings.as_ref().unwrap().config.width,
            1920
        );
        if idle_test {
            for _ in 0..13 {
                thread::sleep(Duration::from_secs(5));
                for peer in [&sa, &sb] {
                    let status = peer.lock().unwrap();
                    assert_eq!(status.state, "active");
                    assert_eq!(status.awake, Some(true));
                }
            }
            for peer in [&sa, &sb] {
                assert!(peer.lock().unwrap().power_checks >= 7);
            }
        }
        for down in [true, false] {
            b.send(Action::Input(HidEvent::KeyEvent {
                code: "ShiftLeft".into(),
                down,
            }))
            .unwrap();
        }
        if control {
            for down in [true, false] {
                assert!(
                    matches!(rx.recv_timeout(Duration::from_secs(1)).unwrap(),HidEvent::KeyEvent{down:d,..} if d==down)
                )
            }
        } else {
            assert!(matches!(
                rx.recv_timeout(Duration::from_millis(300)),
                Err(crossbeam_channel::RecvTimeoutError::Timeout)
            ));
            let code = sa.lock().unwrap().code.clone();
            let allowed =
                |s: &Arc<Mutex<Status>>| s.lock().unwrap().settings.as_ref().unwrap().control;
            b.send(Action::SetControl(code.clone(), true)).unwrap();
            a.send(Action::SetControl("stale".into(), true)).unwrap();
            thread::sleep(Duration::from_millis(50));
            assert!(!allowed(&sa) && !allowed(&sb));
            for enabled in [true, false] {
                a.send(Action::SetControl(code.clone(), enabled)).unwrap();
                let begin = Instant::now();
                while allowed(&sb) != enabled {
                    assert!(begin.elapsed() < Duration::from_secs(2));
                    thread::sleep(Duration::from_millis(5));
                }
                assert_eq!(allowed(&sa), enabled);
                if enabled {
                    for value in ['A', 'ž', '9'] {
                        b.send(Action::Input(HidEvent::Text { value })).unwrap();
                        assert!(
                            matches!(rx.recv_timeout(Duration::from_secs(1)), Ok(HidEvent::Text{value:v}) if v==value)
                        );
                    }
                }
                if !enabled {
                    assert!(matches!(
                        rx.recv_timeout(Duration::from_secs(1)),
                        Ok(HidEvent::ReleaseAll)
                    ));
                }
                for down in [true, false] {
                    b.send(Action::Input(HidEvent::MouseButton {
                        x: 0.4,
                        y: 0.02,
                        button: 0,
                        down,
                    }))
                    .unwrap();
                    let result = rx.recv_timeout(Duration::from_millis(250));
                    if enabled {
                        assert!(matches!(result, Ok(HidEvent::MouseButton{down:d,..}) if d==down));
                    } else {
                        assert!(matches!(
                            result,
                            Err(crossbeam_channel::RecvTimeoutError::Timeout)
                        ));
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(2200));
        wait(&sa, "active");
        wait(&sb, "active");
        b.send(Action::Stop).unwrap();
        wait(&sb, "idle");
        wait(&sa, "idle");
        assert_eq!(sa.lock().unwrap().awake, None);
        assert_eq!(sb.lock().unwrap().awake, None);
        a.send(Action::Quit).unwrap();
        b.send(Action::Quit).unwrap();
        ha.join().unwrap();
        hb.join().unwrap();
        output
    }
    #[test]
    fn watchdog_expires() {
        let w = Watchdog::start();
        thread::sleep(Duration::from_millis(2150));
        assert!(w.stopped.load(Ordering::Acquire));
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "Captures the interactive Windows desktop using local sockets only for all six presets."]
    fn windows_stream_matrix() {
        let seconds = std::env::var("PRISM_TEST_SECONDS")
            .map(|v| {
                v.parse::<usize>()
                    .expect("PRISM_TEST_SECONDS must be an integer")
            })
            .unwrap_or(6)
            .clamp(6, 600);
        for (width, height) in [(1920, 1080), (2560, 1440), (3840, 2160)] {
            for refresh_rate in [60, 120] {
                let config = DisplayConfig {
                    width,
                    height,
                    refresh_rate,
                    hidpi: false,
                    mode: Mode::Mirror,
                    position: Position { x: 1, y: 0 },
                };
                let endpoint = || {
                    let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
                    let options = socket2::SockRef::from(&socket);
                    options.set_recv_buffer_size(4 << 20).unwrap();
                    options.set_send_buffer_size(2 << 20).unwrap();
                    let mut me = crate::discovery::local();
                    me.ip = Ipv4Addr::LOCALHOST.to_string();
                    me.port = socket.local_addr().unwrap().port();
                    let (tx, actions) = bounded(8);
                    let (sink, samples) = bounded(seconds + 2);
                    let status = Arc::<Mutex<Status>>::default();
                    let net = Network {
                        lan: None,
                        me: me.clone(),
                        socket,
                        size: [width, height],
                        status: status.clone(),
                        actions,
                        app: None,
                        quit: false,
                        measurements: Some(sink),
                        launch: Arc::new(move |m| {
                            assert!(!m.settings.control);
                            if m.host {
                                crate::media::share(m)
                            } else {
                                let (_window, surface) =
                                    crate::renderer::TestWindow::hidden(width, height);
                                crate::media::present_stream(m, surface)
                            }
                        }),
                    };
                    (me, tx, status, samples, thread::spawn(|| net.run()))
                };
                let (_, a, sa, host_stats, ha) = endpoint();
                let (peer, b, sb, rx_stats, hb) = endpoint();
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
                assert_eq!(sa.lock().unwrap().code, sb.lock().unwrap().code);
                a.send(Action::Confirm).unwrap();
                b.send(Action::Confirm).unwrap();
                let mut out = Vec::new();
                for _ in 0..seconds {
                    let Ok(stats) = rx_stats.recv_timeout(Duration::from_secs(3)) else {
                        break;
                    };
                    out.push(stats);
                }
                let sent: Vec<_> = host_stats.try_iter().collect();
                let host = sa.lock().unwrap().clone();
                let receiver = sb.lock().unwrap().clone();
                b.send(Action::Quit).unwrap();
                a.send(Action::Quit).unwrap();
                ha.join().unwrap();
                hb.join().unwrap();
                println!(
                    "{width}x{height} @ {refresh_rate} Hz | host {} {} | receiver {} {}",
                    host.state, host.error, receiver.state, receiver.error
                );
                assert_eq!(out.len(), seconds);
                assert!(sent.len() >= seconds - 1);
                let fps = out.iter().map(|s| s.fps).sum::<f32>() / out.len() as f32;
                let mut delays: Vec<_> = out[2..].iter().map(|s| s.total_latency_ms).collect();
                delays.sort_by(f32::total_cmp);
                let steady = &out[2..];
                println!("after 2s startup: {:.2} fps, min {:.2}, estimated latency p50 {:.2} p95 {:.2} p99 {:.2} ms",
                    steady.iter().map(|s|s.fps).sum::<f32>()/steady.len() as f32,
                    steady.iter().map(|s|s.fps).fold(f32::INFINITY,f32::min),
                    delays[delays.len()/2],delays[delays.len()*95/100],delays[delays.len()*99/100]);
                let avg = |f: fn(&TelemetryStats) -> f32| {
                    out[1..].iter().map(f).sum::<f32>() / (seconds - 1) as f32
                };
                let mut rates: Vec<_> = out.iter().map(|s| s.fps).collect();
                rates.sort_by(f32::total_cmp);
                println!("receiver {fps:.2} fps (min {:.2}, max {:.2}) | sampled encode {:.2} ms | sampled decode {:.2} ms | loss {:.3}% | {:.2} Mbps",rates[0],rates[seconds - 1],avg(|s|s.encode_ms),avg(|s|s.decode_ms),avg(|s|s.packet_loss_pct),avg(|s|s.bitrate_mbps));
                println!("fresh {:.2} fps | mean estimated pipeline {:.2} ms | queue {:.2} ms | skipped {}",avg(|s|s.source_fps),avg(|s|s.total_latency_ms),avg(|s|s.queue_ms),out.iter().map(|s|s.skipped).sum::<u32>());
                assert_eq!(host.state, "active");
                assert_eq!(receiver.state, "active");
                assert!(out[1..].iter().all(|s| s.fps > 0. && s.bitrate_mbps > 0.));
            }
        }
    }
}
