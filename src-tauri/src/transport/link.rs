//! Both transports carry the same pairing messages and encrypted packets.
use crossbeam_channel::{bounded, Receiver};
use std::{
    io::{self, Read, Write},
    net::{Shutdown, SocketAddr, TcpStream, UdpSocket},
    time::Duration,
};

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
            Self::Udp(s) => s.send_to(data, addr),
            Self::Tcp { stream, peer, .. } => {
                let mut stream = stream;
                if *peer != addr || data.is_empty() || data.len() > 1600 {
                    return Err(io::ErrorKind::InvalidInput.into());
                }
                let mut buf = [0; 1602];
                buf[..2].copy_from_slice(&(data.len() as u16).to_be_bytes());
                buf[2..2 + data.len()].copy_from_slice(data);
                stream.write_all(&buf[..2 + data.len()])?;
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
