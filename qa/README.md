# PrismDisplay 0.1.0 · Release review

[Release files](https://github.com/NoxusCZ/Prism-Display/releases/tag/v0.1.0) · [Tested source](https://github.com/NoxusCZ/Prism-Display/tree/654e4bc101cec3b5fa3c9ae4920884cff67072c6) · [Native builds and test logs](https://github.com/NoxusCZ/Prism-Display/actions/runs/50476261464)

**Recommendation — preview only.** Start with 1080p60 Mirror on a trusted LAN. The automated checks exercise the Windows video pipeline and the installer for each platform. A real Windows–Mac session, both virtual display implementations, sustained 120 Hz and physical input-to-screen delay remain open.

## Test coverage

| Check | Result and scope |
| --- | --- |
| Windows release tests | 15 passed in 201.65 seconds, including the two opt-in desktop tests. |
| Transport under disruption | A real encrypted video stream recovered from loss, duplication and a half-second interruption. Both peers detected a full outage and reconnected after a fresh pairing. |
| UI | Three Node tests covered defaults and binary headers. Ten DOM scenarios covered discovery controls, settings, IP validation, pairing, active sessions, input release and disconnect. The tests simulate the native bridge and never inject OS input. |
| Native runners | Build steps run the three Node tests, the 13 non-capture Rust tests, formatting, Clippy, TypeScript and the production frontend build. |

### Package validation

The [Windows runner](https://github.com/NoxusCZ/Prism-Display/actions/runs/50476261464/job/155748264193) tested the NSIS archive, installed it into a fresh directory, verified the installed executable against the extracted installer payload, launched it for five seconds and checked that uninstall removed the executable. Tauri changes a three-byte bundle marker during packaging. The portable build therefore has a different hash.

The [Apple silicon](https://github.com/NoxusCZ/Prism-Display/actions/runs/50476261464/job/155748263952) and [Intel](https://github.com/NoxusCZ/Prism-Display/actions/runs/50476261464/job/155748264200) jobs verify and mount the DMG read-only, validate the property list and executable architecture, copy the app, and start its executable for five seconds. These process checks leave screen capture, permissions, window appearance and real hardware interoperability for hands-on testing.

All three native builds passed. After publication, each installer was downloaded from GitHub and matched both its GitHub SHA-256 digest and [the published checksum file](https://github.com/NoxusCZ/Prism-Display/releases/download/v0.1.0/SHA256SUMS.txt). Both downloaded disk images passed a second archive test. The executable extracted from the downloaded Windows installer matched the SHA-256 value of the app installed on the runner.

The preview lacks publisher signing and macOS notarization. See [the release notes](../RELEASE.md) for installation and checksum instructions.

## What changed during testing

| What the test exposed | Change in this build | How to check it |
| --- | --- | --- |
| A cancelled pairing sometimes left the other side waiting. | Send the stop message three times at 5 ms intervals before leaving pairing. | Alternate which side declines for 100 connections. Both sides must return to idle without starting capture. An extended outage can still lose all three messages. |
| An incomplete or skipped frame could leave later frames referring to a missing picture. | Check H.264 output for a real IDR frame. After unrecoverable loss, drop dependent frames and request a fresh picture. | Drop a whole frame, time out a repair, then deliver a new keyframe. Verify that only decodable frames reach the decoder. |
| Repeated fragments could delay recovery, and loss counts could span different reporting periods. | Ignore invalid and duplicate slices before updating timing. Count repaired slices with their corresponding frame. | Reorder and duplicate packets while omitting one slice per parity group over 1,000 frames. Require byte-for-byte reconstruction. |
| The receiver counted skipped GPU submissions. | Count only accepted presentation calls. | Exercise the receiver using a real Direct3D swap chain. Physical display scanout still requires a separate measurement. |
| A drag could leave a mouse button down on focus loss. | Track pressed buttons and release them on blur, cancellation and lost capture. | Check the sequence of input messages for exactly one release per press. |
| The sender allocated a fresh encryption buffer per video packet and could drift with late wake-ups. | Reuse a packet buffer, keep frame deadlines on a fixed cadence, and restart the clock after a long pause. | Validate packet delivery and compare the same moving workload on the same display. Desktop activity differed across runs, so a speedup has not been established. |

## Measurements

The Windows machine ran Windows 11 Pro on an NVIDIA GeForce RTX 4060 Ti with a 1920 × 1080, 60 Hz desktop. The sender and receiver ran on that machine. All test video stayed in memory on encrypted loopback. The receiver submitted decoded frames to a hidden 640 × 360 Direct3D window. Higher resolutions scaled the source image.

### Mirror on an interactive desktop

Each row covers 30 consecutive one-second samples. FPS counts accepted presentations. The range shows the lowest and highest one-second rates. Bitrate, missing fragments and processing times use the last 29 samples to exclude startup. Processing times sample a single frame each second.

| Output | Target | Mean FPS | FPS range | Encode | Decode + submit | Missing fragments | Traffic |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1920 × 1080 | 60 Hz | 40.35 | 20.99–60.00 | 3.40 ms | 2.18 ms | 0.000% | 13.62 Mbps |
| 1920 × 1080 | 120 Hz | 49.55 | 19.00–61.00 | 7.81 ms | 1.10 ms | 0.000% | 8.45 Mbps |
| 2560 × 1440 | 60 Hz | 32.02 | 23.98–46.96 | 5.80 ms | 2.72 ms | 0.221% | 20.26 Mbps |
| 2560 × 1440 | 120 Hz | 29.69 | 20.99–30.00 | 5.39 ms | 4.41 ms | 0.000% | 16.67 Mbps |
| 3840 × 2160 | 60 Hz | 29.65 | 19.99–30.00 | 10.18 ms | 3.14 ms | 0.000% | 36.71 Mbps |
| 3840 × 2160 | 120 Hz | 29.62 | 18.99–30.00 | 10.11 ms | 4.77 ms | 0.000% | 19.14 Mbps |

All six sessions stayed active. None sustained its requested rate. The 4K encode sample alone averaged over the 8.33 ms frame budget at 120 Hz. Check the source refresh rate, GPU queue and screen activity before interpreting throughput. A previous quieter run produced only 4.33–6.33 FPS at 4K.

The Windows capturer waits for screen changes and refreshes an unchanged snapshot about every 250 ms. Activity varied between runs. This test checks continuous delivery, session state and teardown. It cannot certify native 4K motion or 120 Hz output from a 60 Hz source.

### Recovery from network interruptions

The [test relay](relay_qa.rs) forwards encrypted traffic between two real PrismDisplay network workers on localhost. It first checks that a declined connection ends before streaming. It then starts a fresh, view-only 1080p60 pairing.

1. For six seconds, the relay dropped every 37th large sender packet and duplicated every 43rd unless it had already been dropped. In this run it dropped 220 and duplicated 184. The receiver reported 30 FPS throughout those six intervals.
2. The relay blocked all sender traffic for 500 ms, dropping 501 packets. The affected interval fell to 14 FPS. The next four intervals each reached 30 FPS.
3. The relay blocked both directions until both peers reported a lost connection and returned to idle. This took **1.861 seconds** from the start of the outage. The watchdog counts from the last acknowledged heartbeat. After traffic resumed, a fresh pairing delivered 18 and 30 FPS in its first two intervals and disconnected normally.

### Fixed-frame measurement

This second test repeatedly encodes one real desktop frame at each size, decodes it and submits the result to the hidden window. It excludes network traffic and skips the first 30 iterations. A fixed frame is easier to compress than moving video. The times measure calls on the CPU, including waits inside those calls. They exclude the time until a frame becomes visible.

| Resolution | Stage | Median | 95th percentile | 99th percentile |
| --- | --- | ---: | ---: | ---: |
| 1080p | Encode | 1.94 ms | 3.85 ms | 5.35 ms |
| 1080p | Decode and submit | 0.38 ms | 1.75 ms | 2.12 ms |
| 1440p | Encode | 3.24 ms | 7.41 ms | 8.29 ms |
| 1440p | Decode and submit | 0.54 ms | 3.29 ms | 4.55 ms |
| 2160p | Encode | 6.66 ms | 10.02 ms | 10.32 ms |
| 2160p | Decode and submit | 0.62 ms | 3.57 ms | 5.07 ms |

Each row contains 300 samples. Including warm-up, the renderer accepted 301 of 330 submissions at 1080p, 310 at 1440p and 323 at 2160p. This test runs without pacing. A busy surface may skip a submission to avoid blocking the next frame.

## Code review and next steps

| Priority | Finding | Recommended change and acceptance test |
| --- | --- | --- |
| High | [Pairing](../src-tauri/src/transport.rs) has a 60-second timeout and no acknowledgement of a cancellation. | Add a short acknowledgement window for cancellation. Drop the first three stop packets and verify that neither peer enters capture or waits a full minute. |
| High | [Input](../src-tauri/src/media.rs) shares a worker with capture and encode. A slow encoder also delays input processing. | Measure input queue age. Coalesce motion between button events, preserve key and button order, and isolate input dispatch if the delay is high. Test with held keys during overload and disconnect. |
| High | [Telemetry](../src-tauri/src/transport.rs) adds a target buffer delay to sampled encode, decode and half the heartbeat round trip. It omits queue age and scanout. | Record timestamps and dropped-frame counts at each stage. Compare p50, p95 and p99 with a high-speed camera recording the same visible change on both displays. |
| Medium | [Media Foundation](../src-tauri/src/codec/windows_mf.hpp) creates an NV12 texture per input frame and repeatedly polls for events. | Profile allocation count and CPU time. Pool surfaces only after the encoder has released them. Compare event-driven completion with polling at 1080p and 4K, including the software fallback. |
| Medium | [Metal](../src-tauri/src/renderer/macos_metal.hpp) imports a luma texture, then uses the whole pixel buffer for Core Image rendering. | Use Instruments to quantify redundant work. Compare direct Core Image rendering with a full Metal conversion path and verify color, scaling and frame pacing. |
| Medium | [Video transport](../src-tauri/src/transport/video.rs) counts missing slices from observed frames. A completely lost frame has no slice count, and the sender uses fixed bitrate limits. | Track missing frame IDs separately, then test adaptive bitrate against a controlled bandwidth limit. Report frame drops, retransmissions and latency together. |

## Physical checks before a stable release

- Pair real Windows and Mac machines in both directions. Check Ethernet, Wi-Fi, manual IP and mDNS discovery. Repeat with the applicable screen recording, network and accessibility permissions denied and granted.
- Install a compatible Parsec VDD on a dedicated test PC and use a supported mode. Also test a Mac virtual display. Verify all four positions, pointer mapping, monitor removal, hot unplug, sleep and reconnect. The local Windows test confirmed the missing-driver message only.
- Compare a sustained moving workload on native 60 Hz and 120 Hz sources for 30 minutes per mode. Log CPU, GPU, memory, power, missed frames and input latency. Check remote keys and buttons on focus loss and abrupt disconnect.
- Configure publisher signing and macOS notarization. Check fresh browser downloads on clean consumer installations with the default operating system protections enabled.

## Repeat the checks

Run these commands from the repository root with [the build prerequisites](../SETUP.md) and Node 24. The extra UI dependencies are isolated under `qa/`. The interface suite runs the production JavaScript in a DOM with a simulated Tauri bridge. It checks user actions and messages, independently of native rendering.

```sh
npm ci
npm run build
node --test tests/ipc.test.mjs
npm ci --prefix qa --ignore-scripts
node qa/interface.mjs
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo test --locked --release --manifest-path src-tauri/Cargo.toml --lib
cargo clippy --locked --release --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

The following Windows tests **capture the current desktop**. Use an interactive desktop with no sensitive content. The scripts keep the captured frames in memory and bind their test sockets to localhost. The extra relay and codec tests build a disposable copy under `src-tauri/target/`.

```powershell
$env:PRISM_TEST_SECONDS = '30'
cargo test --manifest-path src-tauri/Cargo.toml --release --locked --lib -- --include-ignored --test-threads=1 --nocapture
.\qa\windows.ps1
```
