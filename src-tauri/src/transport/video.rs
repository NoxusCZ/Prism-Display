use crate::protocol::{VideoPacketHeader as Header, MAGIC};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
const SLICE: usize = 1120;
const GROUP: usize = 10;
pub struct Frame {
    pub bytes: Vec<u8>,
    pub key: bool,
    pub encode_ms: f32,
}
fn xor(target: &mut [u8], src: &[u8]) {
    for (a, b) in target.iter_mut().zip(src) {
        *a ^= *b
    }
}
pub fn split(frame: &Frame, id: u32, time: u64) -> Vec<Vec<u8>> {
    let count = frame.bytes.len().div_ceil(SLICE);
    if count == 0 || count > 4096 {
        return vec![];
    }
    let packet = |i: usize, payload: &[u8]| {
        let mut b = Vec::with_capacity(Header::SIZE + payload.len());
        Header {
            magic: MAGIC,
            frame_id: id,
            slice_index: i as u16,
            total_slices: count as u16,
            timestamp_us: time,
            is_keyframe: frame.key,
            payload_len: payload.len() as u16,
        }
        .write(&mut b);
        b.extend(payload);
        b
    };
    let mut out = Vec::with_capacity(count + count.div_ceil(GROUP));
    let mut parity = vec![];
    for (g, group) in frame.bytes.chunks(SLICE * GROUP).enumerate() {
        let mut p = vec![0; SLICE + 2];
        for (i, chunk) in group.chunks(SLICE).enumerate() {
            xor(&mut p, &(chunk.len() as u16).to_be_bytes());
            xor(&mut p[2..], chunk);
            out.push(packet(g * GROUP + i, chunk));
        }
        parity.push(packet(count + g, &p));
    }
    out.extend(parity);
    out
}
pub(super) struct Assembly {
    start: Instant,
    updated: Instant,
    parts: Vec<Option<Vec<u8>>>,
    parity: Vec<Option<Vec<u8>>>,
    key: bool,
    nack: bool,
    received: usize,
}
impl Assembly {
    fn insert(&mut self, index: usize, bytes: &[u8]) {
        self.updated = Instant::now();
        let count = self.parts.len();
        if index < count {
            if bytes.is_empty() || bytes.len() > SLICE || self.parts[index].is_some() {
                return;
            }
            self.parts[index] = Some(bytes.to_vec());
            self.received += 1;
        } else if index - count < self.parity.len() && bytes.len() == SLICE + 2 {
            self.parity[index - count] = Some(bytes.to_vec());
        }
    }
    fn recover(&mut self) -> usize {
        let mut recovered = 0;
        for (group, parity) in self.parts.chunks_mut(GROUP).zip(&self.parity) {
            let Some(p) = parity else { continue };
            if group.iter().filter(|x| x.is_none()).count() != 1 {
                continue;
            }
            let mut data = p.clone();
            for bytes in group.iter().flatten() {
                xor(&mut data, &(bytes.len() as u16).to_be_bytes());
                xor(&mut data[2..], bytes)
            }
            let len = u16::from_be_bytes([data[0], data[1]]) as usize;
            if (1..=SLICE).contains(&len) {
                *group.iter_mut().find(|x| x.is_none()).unwrap() = Some(data[2..2 + len].to_vec());
                recovered += 1;
            }
        }
        self.received += recovered;
        recovered
    }
}
#[derive(Default)]
pub struct Jitter {
    pub(super) queue: BTreeMap<u32, Assembly>,
    pub(super) last: u32,
    pub delay: u64,
    pub missing: usize,
    pub slices: usize,
    pub request_key: bool,
}
impl Jitter {
    pub fn add(&mut self, b: &[u8]) {
        let Some(h) = Header::read(b) else { return };
        if h.frame_id <= self.last {
            return;
        }
        let count = h.total_slices as usize;
        let f = self.queue.entry(h.frame_id).or_insert_with(|| Assembly {
            start: Instant::now(),
            updated: Instant::now(),
            parts: vec![None; count],
            parity: vec![None; count.div_ceil(GROUP)],
            key: h.is_keyframe,
            nack: false,
            received: 0,
        });
        if count == f.parts.len() {
            f.insert(h.slice_index as usize, &b[Header::SIZE..])
        }
        if self.queue.len() > 8 {
            self.queue.pop_first();
            self.request_key = true;
        }
    }
    pub fn poll(&mut self) -> (Option<Frame>, Option<(u32, Vec<u16>)>) {
        let Some((&id, f)) = self.queue.first_key_value() else {
            return (None, None);
        };
        let elapsed = f.start.elapsed();
        if elapsed < Duration::from_millis(self.delay) {
            return (None, None);
        }
        if self.delay > 0
            && f.received < f.parts.len()
            && f.updated.elapsed() < Duration::from_micros(650)
            && elapsed < Duration::from_millis(60)
        {
            return (None, None);
        }
        let f = self.queue.get_mut(&id).unwrap();
        if f.received != f.parts.len() {
            self.missing += f.recover();
            if f.received != f.parts.len() {
                if !f.nack {
                    f.nack = true;
                    let lost = f
                        .parts
                        .iter()
                        .enumerate()
                        .filter(|(_, v)| v.is_none())
                        .map(|(i, _)| i as u16)
                        .take(100)
                        .collect();
                    self.delay = (self.delay + 1).min(12);
                    return (None, Some((id, lost)));
                }
                if elapsed < Duration::from_millis(self.delay + 18) {
                    return (None, None);
                }
                self.missing += f.parts.len() - f.received;
                self.slices += f.parts.len();
                self.request_key = true;
                self.queue.remove(&id);
                self.last = id;
                return (None, None);
            }
        }
        let f = self.queue.remove(&id).unwrap();
        if self.last + 1 != id && !f.key {
            self.request_key = true
        }
        self.last = id;
        self.slices += f.parts.len();
        if id % 40 == 0 {
            self.delay = self.delay.saturating_sub(1).max(2)
        }
        let mut bytes = Vec::with_capacity(f.received * SLICE);
        for part in f.parts.into_iter().flatten() {
            bytes.extend(part)
        }
        (
            Some(Frame {
                bytes,
                key: f.key,
                encode_ms: 0.,
            }),
            None,
        )
    }
}
#[test]
fn repairs_tail_and_out_of_order() {
    let frame = Frame {
        bytes: (0..12509).map(|i| i as u8).collect(),
        key: true,
        encode_ms: 0.,
    };
    let packets = split(&frame, 1, 1);
    let mut q = Jitter::default();
    for (i, b) in packets.iter().enumerate().rev() {
        if i != 5 && i != 11 {
            q.add(b)
        }
    }
    assert_eq!(q.poll().0.unwrap().bytes, frame.bytes);
    assert_eq!(q.missing, 2);
}
#[test]
fn nack_for_double_loss() {
    let frame = Frame {
        bytes: vec![1; 9000],
        key: false,
        encode_ms: 0.,
    };
    let p = split(&frame, 1, 1);
    let mut q = Jitter::default();
    for b in &p[2..] {
        q.add(b)
    }
    assert_eq!(q.poll().1.unwrap().1, vec![0, 1]);
    q.add(&p[0]);
    q.delay = 0;
    assert_eq!(q.poll().0.unwrap().bytes, frame.bytes)
}
