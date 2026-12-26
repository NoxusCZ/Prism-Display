<p align="center">
  <img src="public/prism.svg" width="82" height="82" alt="">
</p>

<h1 align="center">PrismDisplay</h1>

<p align="center"><strong>Use a second computer as an extra monitor or a fullscreen mirror.</strong></p>

<p align="center">
  <img alt="Version 0.1.8" src="https://img.shields.io/badge/version-0.1.8-8266e8?style=flat-square">
  <img alt="Windows and macOS" src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS-3286c9?style=flat-square">
  <img alt="In development" src="https://img.shields.io/badge/status-in%20development-c88d28?style=flat-square">
  <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/license-MIT-636675?style=flat-square"></a>
</p>

<p align="center">
  <a href="https://github.com/NoxusCZ/Prism-Display/releases/tag/v0.1.8-r2"><strong>Download v0.1.8 Revision 2</strong></a> ·
  <a href="https://github.com/NoxusCZ/Prism-Display/releases/download/v0.1.8-r2/PrismDisplay_0.1.8_x64-setup.exe">Windows x64 (.exe)</a> ·
  <a href="https://github.com/NoxusCZ/Prism-Display/releases/download/v0.1.8-r2/PrismDisplay_0.1.8_universal.dmg">Universal Mac (.dmg)</a> ·
  <a href="#connect-two-computers">First connection</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#source-guide">Source guide</a> ·
  <a href="#troubleshooting">Troubleshooting</a> ·
  <a href="SETUP.md">Setup guide</a>
</p>

PrismDisplay streams a desktop directly between two computers on a local network. Run the same app on both. The computer that starts the connection is the **sender**. The other computer is the **receiver**. To reverse roles, disconnect and start from the other computer.

| Choose | What you see | When to use it |
| --- | --- | --- |
| **Extend** | The sender adds a virtual monitor. Drag windows onto it across the edge you choose. | Keep an editor on your main screen and put documentation on the laptop beside it. |
| **Mirror** | The receiver shows a copy of the sender’s primary screen. | Show someone a presentation or check your first connection. |

> [!IMPORTANT]
> **PrismDisplay v0.1.8** — Update both computers to use [Game mode](#game-mode-on-windows). The [build workflow](.github/workflows/desktop.yml) checks Windows x64 and both Mac architectures. Live Mac capture, virtual display integration and streaming between physical computers still need verification. Refresh rates are targets.

## Before you install

> [!IMPORTANT]
> **Extending a Windows desktop? Install the [Parsec Virtual Display Driver](#install-on-windows) first** on the PC whose desktop you want to extend. PrismDisplay setup does not include this driver. Skip it for **Mirror**, for a computer used only as the second screen, or when sharing from a Mac.

- Put both computers on the same trusted IPv4 network. Use Wi-Fi or Ethernet. USB-C or Thunderbolt needs an active network bridge with an IP address on each end.
- Start with **Mirror · 1920 × 1080 · 60 Hz** to check the connection.
- **[Download PrismDisplay](https://github.com/NoxusCZ/Prism-Display/releases/tag/v0.1.8-r2)** for each computer. The release includes SHA-256 checksums. These builds lack publisher signatures and Mac notarization, so your system may warn or block them. Build instructions appear below.

## Install on Windows

**Windows 10 or 11, x64** with WebView2, Media Foundation and a Direct3D 11 GPU capable of H.264 decoding.

1. **For Extend on a Windows sender, install the driver with Parsec.** If the Virtual Display Driver is already installed, skip to step 2. Otherwise, [download Parsec for Windows](https://parsec.app/downloads) and run the installer. On the [component selection screen](https://support.parsec.app/hc/en-us/articles/32381368159124-Install-Parsec-App-on-Windows), make sure **Virtual Display Driver** is checked, then finish setup. If you previously installed Parsec without the driver, [add it separately](https://support.parsec.app/hc/en-us/articles/32381178803604-VDD-Overview-Prerequisites-and-Installation).
2. **Install PrismDisplay.** Run [`PrismDisplay_0.1.8_x64-setup.exe`](https://github.com/NoxusCZ/Prism-Display/releases/download/v0.1.8-r2/PrismDisplay_0.1.8_x64-setup.exe) and follow the wizard.
3. **Launch PrismDisplay** from Start. If Windows asks about network access, allow it only on a trusted private network.

Windows Extend is experimental. Parsec documents the driver for its own sessions. Compatibility with PrismDisplay still needs hands-on verification. Start with **1920 × 1080 at 60 Hz** and choose a mode the driver supports.

<details>
<summary><strong>Build the Windows installer from source</strong></summary>

1. Install [Git for Windows](https://git-scm.com/download/win) and [Node.js](https://nodejs.org/en/download) 22.12 or later with npm.
2. Follow the [Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/) to install Visual Studio Build Tools. Select **Desktop development with C++** with MSVC and the Windows SDK. Install the [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) if missing.
3. Install stable [Rust and Cargo](https://rustup.rs/) with the MSVC toolchain.
4. Open a new PowerShell window and run the following. If you already cloned the repository, start in its root directory and skip the first two commands.

```powershell
git clone https://github.com/NoxusCZ/Prism-Display.git
cd Prism-Display
npm.cmd ci
npm.cmd run release -- --bundles nsis
```

Open `src-tauri\target\release\bundle\nsis` and run the generated `*-setup.exe`. To run the compiled app directly, open `src-tauri\target\release\prism-display.exe`.

</details>

## Install on macOS

**macOS 14 or later** with Metal. The Mac implementation is experimental.

**One download for Apple silicon and Intel.** macOS selects the native version for your Mac.

1. Quit any running copy of PrismDisplay. [Download the universal Mac installer](https://github.com/NoxusCZ/Prism-Display/releases/download/v0.1.8-r2/PrismDisplay_0.1.8_universal.dmg).
2. Open the disk image and drag **PrismDisplay** onto **Applications**. Choose **Replace** if you are upgrading.
3. Eject the disk image. Open **PrismDisplay** from **Applications**.

### If macOS cannot verify PrismDisplay

This version has no Apple notarization. If the app opens normally, skip these steps. If macOS says it cannot verify the developer or check the app for malicious software, follow [Apple’s instructions](https://support.apple.com/en-us/102445) only if you trust the source and have [verified the download](RELEASE.md#verify-the-download).

1. Dismiss the warning after trying to open **PrismDisplay** from **Applications**.
2. Open **Apple menu → System Settings → Privacy & Security** and scroll down to **Security**.
3. Find the message naming **PrismDisplay** near **Allow apps downloaded from**. Leave that setting unchanged. Click **Open Anyway** beside the message.
4. Confirm **Open** if prompted. macOS saves the exception for this app.

> [!WARNING]
> **Stop if macOS reports damage, detects malware or says the app will damage your computer.** Do not use Open Anyway for those alerts. Discard a mismatched download. If the warning persists with a matching file, [report the exact message and your macOS version](https://github.com/NoxusCZ/Prism-Display/issues).

<details>
<summary><strong>Build the Mac app and disk image from source</strong></summary>

1. On a Mac, install [Xcode](https://developer.apple.com/xcode/) with a macOS 14 or newer SDK. Open Xcode once to complete setup. The [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) also describe the command line tools for desktop builds.
2. Install [Node.js](https://nodejs.org/en/download) 22.12 or later with npm and stable [Rust and Cargo](https://rustup.rs/).
3. Open a new Terminal window and run the following. If you already cloned the repository, start in its root directory and skip the first two commands.

```sh
git clone https://github.com/NoxusCZ/Prism-Display.git
cd Prism-Display
npm ci
rustup target add aarch64-apple-darwin x86_64-apple-darwin
bash packaging/macos.sh
```

Find the universal disk image in `src-tauri/target/release/bundle/dmg/`. The build applies an ad hoc signature to the final app by default. This checks integrity without verifying publisher identity. [Developer ID signing and notarization](SETUP.md#publisher-signing) require the publisher’s credentials.

</details>

**First launch** — In [System Settings → Privacy & Security](https://support.apple.com/guide/mac-help/mchl211c911f/mac), grant permissions for the features you use. Quit and reopen PrismDisplay if macOS asks.

| Permission | Where it’s needed |
| --- | --- |
| Local Network | On either Mac for nearby discovery and connections, when prompted. |
| Screen Recording / Screen & System Audio Recording | On a Mac sharing its desktop. PrismDisplay captures video only. |
| Accessibility | On a Mac accepting remote keyboard and mouse input. Leave it off for view-only sessions. |

## Connect two computers

1. **Open PrismDisplay on both computers.** Leave the receiver on the main screen. Its local IP address appears at the bottom.
2. **Choose Mirror or Extend on the sender.** Windows senders need the [Parsec driver](#install-on-windows) before choosing Extend. For Extend, open **Display settings**, drag display **2** to the correct edge of display **1**, then select **Save settings**.
3. **Choose the receiver** under **Nearby devices** and select **Connect**. If the list is empty, choose **Connect by IP** and enter the receiver’s IPv4 address.
4. **Compare all eight digits** on both screens. Check the device, mode and input permission. Select **Codes match** on both computers only if the codes agree. Cancel an unexpected request.
5. **Use the display.** The receiver goes fullscreen. In Extend, drag a window across the edge you selected. If the laptop sits to your left, place display **2** on the left and drag through the left edge.

Move the receiver’s pointer to the **top edge** to reveal the toolbar. Pin it to keep the controls visible. A mode or resolution change sends a request to the sender. The sender can decline or choose **Reconnect** and verify a new pairing code.

**Keeping displays awake.** During Mirror and Extend, each computer requests that its screen stay on. The Mac also renews playback activity every ten seconds, even when the picture is still. Move the pointer to the top of the receiver to check **Keep awake on** or **Keep awake retrying**. This shows the local request status. Disconnect when you finish to restore normal idle behavior and save battery. Manual sleep, closing the lid and enforced security policies can still interrupt a session.

**Disconnect** from either app, or press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>D</kbd> on Windows or <kbd>⌘</kbd> + <kbd>Shift</kbd> + <kbd>D</kbd> on macOS.

### Display settings

| Setting | Available choices | Practical effect |
| --- | --- | --- |
| Resolution | 1920 × 1080, 2560 × 1440, 3840 × 2160, Match receiver | Higher resolutions increase encoding and network load. Match receiver uses the receiver’s monitor size within the supported dimension limits. |
| Refresh rate | 60 or 120 Hz | Start at 60 Hz. Try 120 Hz after confirming the driver, GPU and network can keep up. |
| Arrangement | Left, right, above or below | Selects the edge where the pointer and windows cross to the virtual monitor. |
| HiDPI | macOS Extend only | Uses half the selected width and height in logical points while retaining the output pixel count. |
| Allow remote input | Off at launch | Sends mouse, scrolling and keyboard events from the receiver to the sender. |

> [!WARNING]
> **With normal remote control, keyboard input goes to the focused app on the sender**, even if that app is on another display. Pointer coordinates are limited to the shared screen. Enable remote input only for someone you trust.

### Switch from View only to remote control

Install 0.1.8 Revision 2 on both computers. While connected, open PrismDisplay on the **sharing computer** and click **Allow remote input**. On the second computer, click the shared desktop to begin. Choose **Stop remote input** on the sender to return to View only. The receiver cannot grant itself access.

For full Chrome shortcuts on Windows, leave Game mode off. Click inside Chrome on the shared display, then press **⌘T** from the Mac or click the **+** on the tab strip. Move the pointer to the top edge to reveal the toolbar, which sits at the bottom during remote control.

### Game mode on Windows

If you play with a controller and want to scroll a browser on the second screen, try **Game mode**. This experimental option leaves the Windows pointer in place and sends left clicks and scrolling to compatible background apps.

1. Install 0.1.8 Revision 2 on both machines. On the Windows PC, select **Extend** and open **Display settings**.
2. Enable **Allow remote input**, then **Game mode**. Save and connect to the second computer.
3. Move the browser window onto the extension and return focus to your game on the PC. On the Mac, click or scroll with two fingers.

With Chrome on the Windows extension, click its text field from the Mac, then type. Revision 2 supports printable characters, Backspace, Delete, Enter and the left and right arrows. If the window moves or another app covers the click, click the field again. PrismDisplay targets only the clicked background Chrome window and does not send Game mode keystrokes to the system keyboard.

Some apps ignore background input or take focus and pause the game. Try it in a practice match first. Game mode blocks shortcuts, dragging and right clicks. For full trackpad and keyboard control, leave Game mode off. Switching from Game mode to Mirror resets control to view only.

### Reading the live statistics

- **~ms** estimates latency by adding encode time, half the heartbeat round trip, sampled queue and reassembly time and decode time. It excludes display scanout. Measuring the full delay from a physical action to a visible response requires a separate test.
- **FPS** counts frames sent or presented per second. At 60 Hz the sender reuses the latest captured image when the desktop has no update. Hover over the statistics to see fresh captures, skipped frames, retransmissions and the requested encoder bitrate. Test with a moving window or scrolling text.
- **Mbps** shows traffic per second. Hover over the statistics to see estimated packet loss. The indicator turns amber above 3%.
- **Bridge / LAN** shows the detected connection type. Bridge detection uses adapter names and link-local addresses. LAN includes Wi-Fi.

## How it works

The React interface manages pairing and settings. Rust coordinates the session and calls native C++ or Objective-C++ code for capture, encoding, decoding and presentation. Video frames stay outside the React interface.

```mermaid
sequenceDiagram
    participant S as Sender
    participant R as Receiver
    S->>R: Send public key and display settings
    R->>S: Return public key and monitor size
    Note over S,R: Both users confirm the same eight-digit code
    loop Active session
        S->>S: Capture and encode the primary or virtual display
        S->>R: Encrypted H.264 slices and recovery data
        R->>R: Reassemble, decode and present
        R-->>S: Request missing slices when needed
        opt Remote input enabled
            R->>S: Mouse and keyboard events
        end
        opt Heartbeat due
            S->>R: Heartbeat
            R->>S: Acknowledgement
        end
    end
    Note over S,R: Disconnect or heartbeat timeout ends the session
    S->>S: Release the virtual display if created
```

| Stage | Windows | macOS |
| --- | --- | --- |
| Add a display | Parsec VDD device interface | Private `CGVirtualDisplay` API |
| Capture | DXGI Desktop Duplication into a D3D11 texture | ScreenCaptureKit into a pixel buffer |
| Encode and decode | Media Foundation H.264, with a software encoder fallback | VideoToolbox H.264 |
| Present | D3D11 video processor and DXGI swap chain | Core Image and Metal |
| Apply remote input | `SendInput` | Core Graphics events |

<details>
<summary><strong>Discovery, pairing and privacy</strong></summary>

PrismDisplay advertises `_prismdisplay._udp.local.` over mDNS on UDP **5353**. While idle it also broadcasts a small presence message every two seconds on eligible private IPv4 networks. Nearby computers can see the advertised hostname, operating system and a per-launch identifier. Broadcast entries expire after eight seconds without an update.

Direct IP entry skips discovery. Both connection methods try UDP **48972** first. When a receiver on the same subnet does not answer within two seconds, version 0.1.2 also tries TCP **48972**. The fallback uses the same pairing and encryption. TCP may add delay on a congested network. Both devices must allow local network access.

The initial exchange includes public keys, device names, screen dimensions and requested settings. Each side uses ephemeral X25519 keys and HKDF-SHA256 to derive separate transmit and receive keys and the comparison code. Both users must approve before capture starts. Session traffic uses ChaCha20-Poly1305 and a replay window.

The app connects directly without a cloud account or relay. It has no audio stream or built-in recording feature. The protocol has not received an independent security audit. Use a trusted network.

</details>

<details>
<summary><strong>Video packets, loss recovery and connection cleanup</strong></summary>

The sender splits H.264 Annex B video into slices of up to 1,120 data bytes. Each has a 23-byte big-endian header with a frame ID, slice index, slice count, timestamp, keyframe flag and payload length. One XOR parity slice per group of up to ten data slices lets the receiver recover one missing slice per group.

For larger gaps, the receiver requests missing slices from the sender’s eight-frame cache. It can request a fresh keyframe if recovery fails. The jitter buffer adjusts its target delay between 1 and 12 ms to absorb differences in packet arrival times.

Video and control messages share one connection. The control channel acknowledges and orders key and button changes. On UDP, pointer motion skips retransmission so stale movement does not hold up the next update.

Starting in 0.1.6, a full UDP send queue triggers brief retries. If three packets in a frame still cannot be sent, the sender pauses video for 25 ms, requests a fresh keyframe and reduces the bitrate target by 20% at most once per second. It continues processing heartbeats and user commands. TCP fallback resumes incomplete writes without duplicating bytes.

Both peers send heartbeats roughly every 240 ms. After two seconds without an acknowledgement, the watchdog signals the media worker to stop. The sender releases its virtual display as the capture object closes. The operating system or driver may take additional time to remove it.

</details>

## Source guide

Start with [`App.tsx`](src/App.tsx) for the interface, [`lib.rs`](src-tauri/src/lib.rs) for the commands the interface calls, and [`media.rs`](src-tauri/src/media.rs) to follow a frame through the app.

<details>
<summary><strong>Interface and shared types</strong> · <code>src/</code></summary>

| File | Responsibility |
| --- | --- |
| [`index.html`](index.html) · [`main.tsx`](src/main.tsx) | Create the root element, load fonts and styles, and mount React. |
| [`App.tsx`](src/App.tsx) | Read session state, save preferences, handle pairing and switch between sender and receiver views. |
| [`ControlCenter.tsx`](src/components/ControlCenter.tsx) | List devices, select the display mode, connect by IP and show the local address. |
| [`Displays.tsx`](src/components/Displays.tsx) | Draw the laptop and monitor illustration for each mode. |
| [`DisplayDrawer.tsx`](src/components/DisplayDrawer.tsx) | Edit resolution, refresh rate, monitor position, HiDPI and input permissions. |
| [`ReceiverOverlay.tsx`](src/components/ReceiverOverlay.tsx) | Show fullscreen controls and translate receiver input into coordinates inside the video. |
| [`useTelemetry.ts`](src/hooks/useTelemetry.ts) · [`TelemetryPill.tsx`](src/components/TelemetryPill.tsx) | Listen for `telemetry-update` events and display the latest connection statistics. |
| [`ipc.ts`](src/types/ipc.ts) | Define TypeScript messages, default settings, resolution presets and the video header reader. |
| [`globals.css`](src/styles/globals.css) | Style the desktop window, panels, controls, overlay and reduced-motion behavior. |

</details>

<details>
<summary><strong>Session and networking</strong> · <code>src-tauri/src/</code></summary>

| File | Responsibility |
| --- | --- |
| [`main.rs`](src-tauri/src/main.rs) · [`lib.rs`](src-tauri/src/lib.rs) | Start Tauri, manage app state, register the disconnect shortcut and expose commands to React. |
| [`error.rs`](src-tauri/src/error.rs) | Convert network, discovery and application errors into messages the interface can display. |
| [`protocol.rs`](src-tauri/src/protocol.rs) | Define devices, display settings, input events, statistics and binary video headers. |
| [`discovery.rs`](src-tauri/src/discovery.rs) | Advertise the local device, browse nearby services and prefer bridge addresses. |
| [`transport/link.rs`](src-tauri/src/transport/link.rs) | Carry paired sessions over UDP or length-prefixed TCP messages. |
| [`transport.rs`](src-tauri/src/transport.rs) | Handle pairing, acknowledgements, retransmissions, heartbeats, statistics and the media worker. |
| [`transport/crypto.rs`](src-tauri/src/transport/crypto.rs) | Derive session keys and comparison codes, authenticate packets and reject replays. |
| [`transport/video.rs`](src-tauri/src/transport/video.rs) | Split and reassemble frames, recover lost slices and adjust the jitter buffer. |
| [`media.rs`](src-tauri/src/media.rs) | Pace capture and encoding on the sender, or decode and present frames on the receiver. |
| [`display/watchdog.rs`](src-tauri/src/display/watchdog.rs) | Track heartbeat acknowledgements and signal shutdown after a timeout. |

</details>

<details>
<summary><strong>Native display, video and input code</strong> · <code>src-tauri/src/</code></summary>

The `mod.rs` files define shared interfaces. Platform-specific Rust files connect those interfaces to OS calls or native code. The Windows and macOS capture files include the matching codec and renderer headers.

| Shared interface | Windows implementation | macOS implementation |
| --- | --- | --- |
| [Display lifecycle and capture](src-tauri/src/display/mod.rs) | [`windows.rs`](src-tauri/src/display/windows.rs) · [`windows.cpp`](src-tauri/src/display/windows.cpp) | [`macos.rs`](src-tauri/src/display/macos.rs) · [`macos.mm`](src-tauri/src/display/macos.mm) |
| [H.264 encoding and decoding](src-tauri/src/codec/mod.rs) | [`windows_mf.rs`](src-tauri/src/codec/windows_mf.rs) · [`windows_mf.hpp`](src-tauri/src/codec/windows_mf.hpp) | [`macos_vt.rs`](src-tauri/src/codec/macos_vt.rs) · [`macos_vt.hpp`](src-tauri/src/codec/macos_vt.hpp) |
| [GPU presentation](src-tauri/src/renderer/mod.rs) | [`windows_d3d11.rs`](src-tauri/src/renderer/windows_d3d11.rs) · [`windows_d3d11.hpp`](src-tauri/src/renderer/windows_d3d11.hpp) | [`macos_metal.rs`](src-tauri/src/renderer/macos_metal.rs) · [`macos_metal.hpp`](src-tauri/src/renderer/macos_metal.hpp) |
| [Coordinate mapping and input](src-tauri/src/input/mod.rs) | [`windows_hid.rs`](src-tauri/src/input/windows_hid.rs) | [`macos_hid.rs`](src-tauri/src/input/macos_hid.rs) |

</details>

<details>
<summary><strong>Build files, permissions and assets</strong></summary>

| Files | Responsibility |
| --- | --- |
| [`package.json`](package.json) · [`package-lock.json`](package-lock.json) | Define npm commands and pin the frontend dependency tree. |
| [`tsconfig.json`](tsconfig.json) · [`vite.config.ts`](vite.config.ts) | Configure TypeScript checks, React, Tailwind and the local development server. |
| [`Cargo.toml`](src-tauri/Cargo.toml) · [`Cargo.lock`](src-tauri/Cargo.lock) | Define Rust dependencies, platform features and locked versions. |
| [`build.rs`](src-tauri/build.rs) | Compile C++ on Windows or Objective-C++ on macOS and link the native libraries. |
| [`tauri.conf.json`](src-tauri/tauri.conf.json) | Configure the app window, frontend build, content security policy and installer formats. |
| [`capabilities/default.json`](src-tauri/capabilities/default.json) · [`Info.plist`](src-tauri/Info.plist) | Declare Tauri window permissions and macOS privacy descriptions. |
| [`prism.svg`](public/prism.svg) · [`icons/`](src-tauri/icons/) | Store the logo and generated app icons. The desktop targets are Windows and macOS. |
| [`.gitignore`](.gitignore) · [`SETUP.md`](SETUP.md) | Keep generated files out of Git and provide a standalone setup and testing reference. |

</details>

## Development and testing

See the [v0.1.6 recovery report](qa/v0.1.6.md) for five-minute UHD and QHD tests with Windows socket error 10035.

The [v0.1.3 installer report](qa/v0.1.3.md) covers the universal Mac download and signature checks. The [v0.1.2 connection report](qa/v0.1.2.md) covers discovery, the retry dialog, TCP fallback and the limits of local testing.

See the [v0.1.1 performance report](qa/v0.1.1.md) for measured frame rates, latency and remaining hardware checks. The [original review](qa/README.md) includes the baseline and instructions for running the test scripts.

After `npm ci`, run `npm run desktop` to launch the full app with live frontend updates. On Windows PowerShell, use `npm.cmd` in place of `npm`. The `npm run dev` command alone starts the browser interface without native discovery or screen capture.

Run these checks from the repository root with Rustfmt and Clippy installed.

```sh
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --release --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --release --lib
```

The default tests cover packet layout, pairing, view-only restrictions, replay rejection, a 1,000-frame loss and reordering test, keyframe recovery, input mapping and the watchdog. Use `node --test tests/ipc.test.mjs` with Node 24 to check UI defaults and the packet reader. The optional test below **captures one real desktop frame** and sends it between encrypted localhost sockets. On Windows it also decodes the received frame and presents it to a hidden Direct3D window. The frame stays in memory.

```sh
cargo test --manifest-path src-tauri/Cargo.toml --release --lib local_encode -- --ignored
```

To exercise all six presets on Windows, see the [extended test instructions](SETUP.md#verification). For a two-computer check, start in Mirror, switch to Extend after disconnecting, drag a window onto the extra display, then disconnect the receiver. Confirm the sender removes the virtual display and that the receiver leaves fullscreen.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| No nearby devices | Open both apps, check that they share a network and refresh discovery. Try **Connect by IP** if multicast discovery is blocked. |
| Connection times out | Verify the receiver’s IPv4 address, especially with a VPN or multiple adapters. Check access to UDP and TCP 48972 on the trusted network. Guest Wi-Fi may isolate devices. |
| The app cannot listen on UDP and TCP 48972 | Close any other running copy of PrismDisplay and reopen the app. |
| Windows Mirror fails | Use a landscape primary screen and an unlocked interactive desktop. Check Media Foundation and GPU support. |
| Windows Extend fails | Verify the Parsec driver on the sender. Try a driver-supported 1920 × 1080 mode at 60 Hz. |
| macOS capture or input fails | Check the sender’s Screen Recording and Accessibility permissions, then restart the app. |
| Windows network error 10035 | Update both computers to 0.1.6 or later. See [high-resolution streaming](SETUP.md#high-resolution-streaming). |
| Movement stutters | Try 1080p at 60 Hz over Ethernet. Watch packet loss while moving a window, then raise one setting at a time. |
| Controls disappeared | Move the pointer to the top edge of the receiver. Pin the toolbar or use the disconnect shortcut. |

When [reporting an issue](https://github.com/NoxusCZ/Prism-Display/issues), include both operating systems, which computer sent the video, the display mode, resolution, refresh rate, connection type and steps to reproduce it. Remove pairing codes, IP addresses and private screen content.

## Code signing policy

**The v0.1.8 Windows installer is unsigned. The Mac app is ad hoc signed and has no Apple notarization.** PrismDisplay is seeking free Windows signing through [SignPath.io](https://signpath.io/) with a certificate from the [SignPath Foundation](https://signpath.org/). No certificate has been issued to this project. Check the notes for each release before installing.

[NoxusCZ](https://github.com/NoxusCZ) maintains the repository, reviews contributions and approves signing requests. Only Windows builds from reviewed source in this repository built by [GitHub Actions](.github/workflows/desktop.yml) are eligible for signing. The maintainer must verify the source revision, product name, version and build checks before approving a request. Third-party drivers are installed separately.

Read the [privacy policy](PRIVACY.md) for details about automatic network discovery and what a paired computer can receive.

## License

PrismDisplay source from this change forward is available under the [MIT License](LICENSE). For older releases through v0.1.2, see the license in the corresponding tag. Third-party components retain their own licenses.
