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
    pub queued: Instant,
    pub repeated: bool,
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
        let mut p = [0; SLICE + 2];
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
    repaired: usize,
}
impl Assembly {
    fn insert(&mut self, index: usize, bytes: &[u8]) {
        let count = self.parts.len();
        if index < count && self.parts[index].is_none() {
            self.parts[index] = Some(bytes.to_vec());
            self.received += 1;
        } else if index >= count && self.parity[index - count].is_none() {
            self.parity[index - count] = Some(bytes.to_vec());
        } else {
            return;
        }
        self.updated = Instant::now();
    }
    fn recover(&mut self) {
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
        self.repaired += recovered;
    }
}
#[derive(Default)]
pub struct Jitter {
    pub(super) queue: BTreeMap<u32, Assembly>,
    pub(super) last: u32,
    pub delay: u64,
    pub missing: usize,
    pub skipped: u32,
    pub slices: usize,
    pub request_key: bool,
    pub(super) waiting_for_key: bool,
}
impl Jitter {
    pub fn invalidate(&mut self) {
        self.waiting_for_key = true;
        self.request_key = true;
    }
    pub fn add(&mut self, b: &[u8]) {
        let Some(h) = Header::read(b) else { return };
        if h.frame_id <= self.last {
            return;
        }
        let count = h.total_slices as usize;
        let index = h.slice_index as usize;
        let size = h.payload_len as usize;
        let valid = if index < count {
            size == SLICE || (index + 1 == count && (1..=SLICE).contains(&size))
        } else {
            index - count < count.div_ceil(GROUP) && size == SLICE + 2
        };
        if !valid {
            return;
        }
        let f = self.queue.entry(h.frame_id).or_insert_with(|| Assembly {
            start: Instant::now(),
            updated: Instant::now(),
            parts: vec![None; count],
            parity: vec![None; count.div_ceil(GROUP)],
            key: h.is_keyframe,
            nack: false,
            received: 0,
            repaired: 0,
        });
        if count == f.parts.len() && h.is_keyframe == f.key {
            f.insert(index, &b[Header::SIZE..])
        }
        if self.queue.len() > 8 {
            let (id, dropped) = self.queue.pop_first().unwrap();
            self.skipped = self.skipped.saturating_add(id.saturating_sub(self.last));
            self.last = id;
            self.slices += dropped.parts.len();
            self.missing += dropped.repaired + dropped.parts.len() - dropped.received;
            self.invalidate();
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
            f.recover();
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
                self.missing += f.repaired + f.parts.len() - f.received;
                self.slices += f.parts.len();
                self.invalidate();
                self.queue.remove(&id);
                self.skipped = self.skipped.saturating_add(id.saturating_sub(self.last));
                self.last = id;
                return (None, None);
            }
        }
        let f = self.queue.remove(&id).unwrap();
        let gap = self.last == 0 || self.last + 1 != id;
        self.skipped = self
            .skipped
            .saturating_add(id.saturating_sub(self.last + 1));
        self.last = id;
        self.missing += f.repaired;
        self.slices += f.parts.len();
        // Delta frames can refer to an image the decoder never received.
        // Discard them until an independently decodable frame arrives.
        if f.key {
            self.waiting_for_key = false;
            self.request_key = false;
        } else if gap || self.waiting_for_key {
            self.skipped = self.skipped.saturating_add(1);
            self.invalidate();
            return (None, None);
        }
        if id % 40 == 0 {
            self.delay = self.delay.saturating_sub(1).max(1)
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
                queued: f.start,
                repeated: false,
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
        queued: Instant::now(),
        repeated: false,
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
        key: true,
        encode_ms: 0.,
        queued: Instant::now(),
        repeated: false,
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

#[test]
fn loss_reorder_and_duplicate_stress() {
    let mut q = Jitter::default();
    let mut losses = 0;
    for id in 1..=1000 {
        let len = 1 + (id as usize * 1013) % (SLICE * 51);
        let frame = Frame {
            bytes: (0..len)
                .map(|i| (i ^ (i >> 8) ^ id as usize) as u8)
                .collect(),
            key: id == 1,
            encode_ms: 0.,
            queued: Instant::now(),
            repeated: false,
        };
        let n = len.div_ceil(SLICE);
        let packets = split(&frame, id, 0);
        for (i, p) in packets.iter().enumerate().rev() {
            let group_len = (n - (i / GROUP * GROUP).min(n)).clamp(1, GROUP);
            if i < n && i % GROUP == id as usize % group_len {
                losses += 1;
                continue;
            }
            q.add(p);
            q.add(p);
        }
        q.delay = 0;
        let got = q.poll().0.unwrap();
        assert!(got.bytes == frame.bytes, "incorrect repair for {id}");
        q.add(&packets[0]);
        assert!(q.queue.is_empty());
    }
    assert_eq!(q.missing, losses);
    assert!(!q.request_key);
}

#[test]
fn wait_for_idr_after_loss_or_timeout() {
    let packets = |id, key| {
        split(
            &Frame {
                bytes: vec![42; SLICE + 1],
                key,
                encode_ms: 0.,
                queued: Instant::now(),
                repeated: false,
            },
            id,
            0,
        )
    };
    let mut q = Jitter::default();
    for (id, key, accepted) in [
        (1, true, true),
        (3, false, false),
        (4, false, false),
        (5, true, true),
        (6, false, true),
    ] {
        for p in packets(id, key) {
            q.add(&p);
        }
        assert_eq!(q.poll().0.is_some(), accepted);
        assert_eq!(q.request_key, !accepted);
    }
    q.add(&packets(7, false)[0]);
    assert!(q.poll().1.is_some());
    q.queue.get_mut(&7).unwrap().start -= Duration::from_secs(1);
    assert!(q.poll().0.is_none());
    assert!(q.request_key);
    assert_eq!(q.missing, 1);
    for (id, key) in [(8, false), (9, true)] {
        for p in packets(id, key) {
            q.add(&p);
        }
        q.delay = 0;
        assert_eq!(q.poll().0.is_some(), key);
    }
}

#[test]
fn invalid_slices_and_queue_limits() {
    let frame = Frame {
        bytes: vec![1; SLICE + 1],
        key: true,
        encode_ms: 0.,
        queued: Instant::now(),
        repeated: false,
    };
    let mut q = Jitter::default();
    let mut p = split(&frame, 1, 0);
    p[0][8..10].copy_from_slice(&u16::MAX.to_be_bytes());
    q.add(&p[0]);
    p[1][8..10].copy_from_slice(&0u16.to_be_bytes());
    q.add(&p[1]);
    assert!(q.queue.is_empty());
    for id in 1..=50 {
        q.add(&split(&frame, id, 0)[0]);
        assert!(q.queue.len() <= 8);
    }
    assert_eq!(q.last, 42);
    assert!(q.request_key);
    assert!(split(
        &Frame {
            bytes: vec![0; SLICE * 4096 + 1],
            ..frame
        },
        51,
        0
    )
    .is_empty());
}
