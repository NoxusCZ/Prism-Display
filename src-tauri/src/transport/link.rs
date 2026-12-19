//! Both transports carry the same pairing messages and encrypted packets.
use crossbeam_channel::{bounded, Receiver};
use std::{
    io::{self, Read, Write},
    net::{Shutdown, SocketAddr, TcpStream, UdpSocket},
    time::{Duration, Instant},
};

fn congested(e: &io::Error) -> bool {
    // WSAEWOULDBLOCK (10035) maps to WouldBlock. ENOBUFS is also temporary.
    e.kind() == io::ErrorKind::WouldBlock
        || matches!(
            (std::env::consts::OS, e.raw_os_error()),
            ("windows", Some(10055)) | ("macos", Some(55))
        )
}

// A UDP datagram is atomic. Zero means local congestion dropped this packet.
// Never wait for a whole frame's worth of packets while the socket is full.
fn datagram(mut send: impl FnMut() -> io::Result<usize>) -> io::Result<usize> {
    for attempt in 0..3 {
        match send() {
            Err(e) if congested(&e) || e.kind() == io::ErrorKind::Interrupted => {
                if attempt < 2 {
                    std::thread::yield_now();
                }
            }
            result => return result,
        }
    }
    Ok(0)
}

// A TCP write can stop halfway through a length-prefixed packet. Resume only
// the unsent suffix. Abandoning a partial record would corrupt the stream.
fn write_record(mut writer: impl Write, mut bytes: &[u8]) -> io::Result<()> {
    let start = Instant::now();
    while !bytes.is_empty() {
        match writer.write(bytes) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => bytes = &bytes[n..],
            Err(e)
                if congested(&e)
                    || matches!(
                        e.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
                    ) =>
            {
                if start.elapsed() >= Duration::from_millis(750) {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub(super) enum Link {
    Udp(UdpSocket),
    Tcp {
        stream: TcpStream,
        packets: Receiver<Vec<u8>>,
        peer: SocketAddr,
        timeout: Option<Duration>,
    },
}
impl Link {
    pub fn tcp(stream: TcpStream) -> io::Result<Self> {
        let peer = stream.peer_addr()?;
        stream.set_nonblocking(false)?;
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(Duration::from_millis(300)))?;
        stream.set_read_timeout(Some(Duration::from_secs(65)))?;
        let mut reader = stream.try_clone()?;
        let (tx, packets) = bounded(256);
        std::thread::spawn(move || {
            let mut prefix = [0; 2];
            while reader.read_exact(&mut prefix).is_ok() {
                let len = u16::from_be_bytes(prefix) as usize;
                if !(1..=1600).contains(&len) {
                    break;
                }
                let mut packet = vec![0; len];
                if reader.read_exact(&mut packet).is_err() || tx.send(packet).is_err() {
                    break;
                }
            }
        });
        Ok(Self::Tcp {
            stream,
            packets,
            peer,
            timeout: Some(Duration::from_millis(500)),
        })
    }
    pub fn set_read_timeout(&mut self, value: Option<Duration>) -> io::Result<()> {
        match self {
            Self::Udp(s) => s.set_read_timeout(value),
            Self::Tcp { timeout, .. } => {
                *timeout = value;
                Ok(())
            }
        }
    }
    pub fn set_nonblocking(&mut self, on: bool) -> io::Result<()> {
        match self {
            Self::Udp(s) => s.set_nonblocking(on),
            Self::Tcp { timeout, .. } => {
                *timeout = if on {
                    None
                } else {
                    Some(Duration::from_millis(2))
                };
                Ok(())
            }
        }
    }
    pub fn send_to(&self, data: &[u8], addr: SocketAddr) -> io::Result<usize> {
        match self {
            Self::Udp(s) => datagram(|| {
                #[cfg(test)]
                super::tests::simulate_pressure(data.len())?;
                s.send_to(data, addr)
            }),
            Self::Tcp { stream, peer, .. } => {
                if *peer != addr || data.is_empty() || data.len() > 1600 {
                    return Err(io::ErrorKind::InvalidInput.into());
                }
                let mut buf = [0; 1602];
                buf[..2].copy_from_slice(&(data.len() as u16).to_be_bytes());
                buf[2..2 + data.len()].copy_from_slice(data);
                if let Err(e) = write_record(stream, &buf[..2 + data.len()]) {
                    let _ = stream.shutdown(Shutdown::Both);
                    return Err(e);
                }
                Ok(data.len())
            }
        }
    }
    pub fn recv_from(&self, out: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
        match self {
            Self::Udp(s) => s.recv_from(out),
            Self::Tcp {
                packets,
                peer,
                timeout,
                ..
            } => {
                let data = packets
                    .recv_timeout(timeout.unwrap_or_default())
                    .map_err(|e| {
                        if e.is_timeout() {
                            io::ErrorKind::WouldBlock
                        } else {
                            io::ErrorKind::UnexpectedEof
                        }
                    })?;
                if data.len() > out.len() {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                out[..data.len()].copy_from_slice(&data);
                Ok((data.len(), *peer))
            }
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        if let Self::Tcp { stream, .. } = self {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn udp_bounds_retries_and_preserves_fatal_errors() {
        let mut calls = 0;
        assert_eq!(
            datagram(|| {
                calls += 1;
                if calls == 1 {
                    Err(io::ErrorKind::WouldBlock.into())
                } else {
                    Ok(7)
                }
            })
            .unwrap(),
            7
        );
        assert_eq!(calls, 2);
        assert_eq!(
            datagram(|| Err(io::ErrorKind::WouldBlock.into())).unwrap(),
            0
        );
        assert_eq!(
            datagram(|| Err(io::ErrorKind::PermissionDenied.into()))
                .unwrap_err()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
        #[cfg(windows)]
        for code in [10035, 10055] {
            assert_eq!(
                datagram(|| Err(io::Error::from_raw_os_error(code))).unwrap(),
                0
            );
        }
    }

    #[test]
    fn tcp_resumes_partial_record_without_repeating_prefix() {
        #[derive(Default)]
        struct Sink(Vec<u8>, usize);
        impl Write for Sink {
            fn write(&mut self, data: &[u8]) -> io::Result<usize> {
                self.1 += 1;
                if self.1 == 2 {
                    return Err(io::ErrorKind::WouldBlock.into());
                }
                let n = data.len().min(2);
                self.0.extend_from_slice(&data[..n]);
                Ok(n)
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut sink = Sink::default();
        write_record(&mut sink, b"\x00\x03abc").unwrap();
        assert_eq!(sink.0, b"\x00\x03abc");
    }
}
