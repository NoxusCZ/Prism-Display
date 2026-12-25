use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ConnectionType {
    UsbBridge,
    Wifi6E,
    Lan,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub os: String,
    pub ip: String,
    pub port: u16,
    pub connection_type: ConnectionType,
    pub latency_ms: Option<f32>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Extend,
    Mirror,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct DisplayConfig {
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
    pub hidpi: bool,
    pub mode: Mode,
    pub position: Position,
}
impl DisplayConfig {
    pub fn valid(self) -> bool {
        (320..=4096).contains(&self.width)
            && (240..=4096).contains(&self.height)
            && self.width.is_multiple_of(2)
            && self.height.is_multiple_of(2)
            && matches!(self.refresh_rate, 60 | 120)
            && matches!(
                (self.position.x, self.position.y),
                (-1, 0) | (1, 0) | (0, -1) | (0, 1)
            )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum HidEvent {
    Text {
        value: char,
    },
    ReleaseAll,
    MouseMove {
        x: f64,
        y: f64,
    },
    MouseButton {
        x: f64,
        y: f64,
        button: u8,
        down: bool,
    },
    Scroll {
        #[serde(default)]
        at: Option<[f64; 2]>,
        dx: f64,
        dy: f64,
    },
    KeyEvent {
        code: String,
        down: bool,
    },
    GestureZoom {
        scale: f64,
    },
}
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TelemetryStats {
    pub source_fps: f32,
    pub queue_ms: f32,
    pub skipped: u32,
    pub retransmits: u32,
    pub target_mbps: f32,
    pub fps: f32,
    pub encode_ms: f32,
    pub network_ms: f32,
    pub decode_ms: f32,
    pub total_latency_ms: f32,
    pub bitrate_mbps: f32,
    pub packet_loss_pct: f32,
}
// Network byte order. Parity slices follow the data indices.
pub const MAGIC: u32 = u32::from_be_bytes(*b"PDV1");
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoPacketHeader {
    pub magic: u32,
    pub frame_id: u32,
    pub slice_index: u16,
    pub total_slices: u16,
    pub timestamp_us: u64,
    pub is_keyframe: bool,
    pub payload_len: u16,
}
impl VideoPacketHeader {
    pub const SIZE: usize = 23;
    pub fn write(self, b: &mut Vec<u8>) {
        b.extend(self.magic.to_be_bytes());
        b.extend(self.frame_id.to_be_bytes());
        b.extend(self.slice_index.to_be_bytes());
        b.extend(self.total_slices.to_be_bytes());
        b.extend(self.timestamp_us.to_be_bytes());
        b.push(self.is_keyframe as u8);
        b.extend(self.payload_len.to_be_bytes());
    }
    pub fn read(b: &[u8]) -> Option<Self> {
        if b.len() < Self::SIZE {
            return None;
        }
        let h = Self {
            magic: u32::from_be_bytes(b[0..4].try_into().ok()?),
            frame_id: u32::from_be_bytes(b[4..8].try_into().ok()?),
            slice_index: u16::from_be_bytes(b[8..10].try_into().ok()?),
            total_slices: u16::from_be_bytes(b[10..12].try_into().ok()?),
            timestamp_us: u64::from_be_bytes(b[12..20].try_into().ok()?),
            is_keyframe: b[20] != 0,
            payload_len: u16::from_be_bytes(b[21..23].try_into().ok()?),
        };
        (h.magic == MAGIC
            && b.len() == Self::SIZE + h.payload_len as usize
            && (1..=4096).contains(&h.total_slices))
        .then_some(h)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout() {
        let h = VideoPacketHeader {
            magic: MAGIC,
            frame_id: 1,
            slice_index: 0,
            total_slices: 1,
            timestamp_us: 42,
            is_keyframe: true,
            payload_len: 1,
        };
        let mut b = vec![];
        h.write(&mut b);
        assert_eq!(b.len(), 23);
        assert_eq!(VideoPacketHeader::read(&b), None);
        b.push(3);
        assert_eq!(VideoPacketHeader::read(&b), Some(h));
    }
}
