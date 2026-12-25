import { test } from "node:test";
import assert from "node:assert/strict";
import {
  initial,
  inputSettings,
  readHeader,
  resolutions,
} from "../src/types/ipc.ts";

test("switching to Mirror from Game mode returns to view only", () => {
  const settings = { ...initial, game_mode: true, control: true };
  assert.deepEqual(inputSettings(settings), initial);
  const extend = {
    ...settings,
    config: { ...settings.config, mode: "Extend" },
  };
  assert.deepEqual(inputSettings(extend), extend);
});

test("first connection uses 1080p60 Mirror with remote input off", () => {
  const { config, control, native } = initial;
  assert.equal(config.mode, "Mirror");
  assert.equal(config.refresh_rate, 60);
  assert.deepEqual([config.width, config.height], [1920, 1080]);
  assert.deepEqual(resolutions, [
    [1920, 1080],
    [2560, 1440],
    [3840, 2160],
  ]);
  assert.equal(control, false);
  assert.equal(native, false);
});

// Network byte order, including a timestamp larger than Number.MAX_SAFE_INTEGER.
const bytes = Uint8Array.from([
  0x50, 0x44, 0x56, 0x31, 0, 0, 1, 2, 0, 0, 0, 1, 1, 2, 3, 4, 5, 6, 7, 8, 1, 0,
  2, 0xff, 0x80,
]);

test("PDV1 header preserves the full timestamp and payload length", () => {
  assert.deepEqual(readHeader(new DataView(bytes.buffer)), {
    magic: 0x50445631,
    frame_id: 258,
    slice_index: 0,
    total_slices: 1,
    timestamp_us: 0x0102030405060708n,
    is_keyframe: true,
    payload_len: 2,
  });
});

test("rejects every truncation and invalid magic, count or length", () => {
  for (let n = 0; n < bytes.length; n++) {
    assert.throws(
      () => readHeader(new DataView(bytes.buffer, 0, n)),
      /Invalid/,
    );
  }
  for (const [offset, value] of [
    [0, 0],
    [11, 0],
    [10, 0x11],
    [22, 3],
  ]) {
    const packet = bytes.slice();
    packet[offset] = value;
    assert.throws(() => readHeader(new DataView(packet.buffer)), /Invalid/);
  }
});
