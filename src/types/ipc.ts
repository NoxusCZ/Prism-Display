export type ConnectionType = "UsbBridge" | "Wifi6E" | "Lan";
export interface DeviceInfo {
  id: string;
  name: string;
  os: string;
  ip: string;
  port: number;
  connection_type: ConnectionType;
  latency_ms: number | null;
}
export interface DisplayConfig {
  width: number;
  height: number;
  refresh_rate: 60 | 120;
  hidpi: boolean;
  mode: "Extend" | "Mirror";
  position: { x: number; y: number };
}
export interface VideoPacketHeader {
  magic: number;
  frame_id: number;
  slice_index: number;
  total_slices: number;
  timestamp_us: bigint;
  is_keyframe: boolean;
  payload_len: number;
}
export function readHeader(bytes: DataView): VideoPacketHeader {
  if (
    bytes.byteLength < 23 ||
    bytes.getUint32(0) !== 0x50445631 ||
    bytes.getUint16(21) + 23 !== bytes.byteLength ||
    !bytes.getUint16(10) ||
    bytes.getUint16(10) > 4096
  )
    throw Error("Invalid video packet");
  return {
    magic: bytes.getUint32(0),
    frame_id: bytes.getUint32(4),
    slice_index: bytes.getUint16(8),
    total_slices: bytes.getUint16(10),
    timestamp_us: bytes.getBigUint64(12),
    is_keyframe: !!bytes.getUint8(20),
    payload_len: bytes.getUint16(21),
  };
}
export type HidEvent =
  | { type: "Text"; value: string }
  | { type: "MouseMove"; x: number; y: number }
  | { type: "MouseButton"; x: number; y: number; button: number; down: boolean }
  | { type: "Scroll"; at: [number, number]; dx: number; dy: number }
  | { type: "KeyEvent"; code: string; down: boolean }
  | { type: "GestureZoom"; scale: number };
export interface TelemetryStats {
  source_fps: number;
  queue_ms: number;
  skipped: number;
  retransmits: number;
  target_mbps: number;
  fps: number;
  encode_ms: number;
  network_ms: number;
  decode_ms: number;
  total_latency_ms: number;
  bitrate_mbps: number;
  packet_loss_pct: number;
}
export interface Settings {
  config: DisplayConfig;
  control: boolean;
  game_mode?: boolean;
  native: boolean;
}
export interface Session {
  game_text?: boolean;
  windows_host?: boolean;
  live_control?: boolean;
  awake?: boolean | null;
  state: "idle" | "calling" | "pair" | "waiting" | "active";
  host: boolean;
  peer: string;
  code: string;
  settings: Settings | null;
  error: string;
  wired: boolean;
}
export interface Snapshot {
  addresses?: string[];
  me: DeviceInfo;
  devices: DeviceInfo[];
  session: Session;
  discoverable: boolean;
  warning: string;
}
export function inputSettings(value: Settings): Settings {
  // Changing away from Extend must never silently grant full control.
  if (value.game_mode && (!value.control || value.config.mode !== "Extend"))
    return { ...value, control: false, game_mode: false };
  return value;
}
export const initial: Settings = {
  config: {
    width: 1920,
    height: 1080,
    refresh_rate: 60,
    hidpi: false,
    mode: "Mirror",
    position: { x: 1, y: 0 },
  },
  control: false,
  game_mode: false,
  native: false,
};
export const resolutions = [
  [1920, 1080],
  [2560, 1440],
  [3840, 2160],
];
export const shortcut = navigator.userAgent.includes("Macintosh")
  ? "⌘ ⇧ D"
  : "Ctrl + Shift + D";
