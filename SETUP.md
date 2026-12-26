# PrismDisplay

PrismDisplay pairs a Windows PC or Mac with a second computer on a local IPv4 network. The computer that starts the connection shares its screen. The other computer receives the video in a fullscreen window. Both run the same app.

## Install PrismDisplay

Download from [GitHub Releases](https://github.com/NoxusCZ/Prism-Display/releases/tag/v0.1.8-r2) on each computer. Check the SHA-256 values as described in the [release notes](RELEASE.md). These builds lack publisher signatures and Mac notarization. Your system may warn or block them.

- **Windows x64** — Run [`PrismDisplay_0.1.8_x64-setup.exe`](https://github.com/NoxusCZ/Prism-Display/releases/download/v0.1.8-r2/PrismDisplay_0.1.8_x64-setup.exe) and start PrismDisplay from the Start menu.
- **macOS 14+** — Quit PrismDisplay. Open [`PrismDisplay_0.1.8_universal.dmg`](https://github.com/NoxusCZ/Prism-Display/releases/download/v0.1.8-r2/PrismDisplay_0.1.8_universal.dmg) on either Apple silicon or Intel, drag PrismDisplay to Applications, replace the previous copy, eject the image and launch from Applications. See [Mac installation and troubleshooting](README.md#install-on-macos).

### If macOS cannot verify PrismDisplay

Try opening **Applications → PrismDisplay** first. If macOS cannot verify the developer or check the app for malicious software, dismiss the warning. Only proceed if you trust the source and have [verified the download](RELEASE.md#verify-the-download).

Open **System Settings → Privacy & Security**, scroll to **Security** and find the message naming **PrismDisplay**. Click **Open Anyway**, then **Open** if prompted. Leave **Allow apps downloaded from** unchanged.

If macOS reports damage, detects malware or says the app will damage your computer, stop and leave the app closed. See [Apple’s guide to Mac security alerts](https://support.apple.com/en-us/102445).

## First connection

1. Open PrismDisplay on both computers. Connect them to a trusted LAN or an existing USB Ethernet or Thunderbolt network bridge. A charging cable alone does not provide a network.
2. On the sending computer, choose **Mirror** to share the primary desktop or **Extend** to add a monitor. Start with **1920 × 1080 at 60 Hz**. Use the settings slider to change resolution, refresh rate, input permissions and monitor position.
3. Choose the receiver under **Nearby devices**. If discovery is unavailable, choose **Connect by IP** and enter the receiver's local IPv4 address. With multiple network adapters, check that the address belongs to the network both computers share.
4. Verify all eight digits on both computers. Confirm only a matching code from a computer you recognize. Remote input is off at launch. With normal remote control, mouse coordinates map to the shared screen, but the keyboard controls the host's focused application, including applications on other screens.
5. For Extend, drag a window across the selected desktop edge. On the receiver, move to the top edge to reveal controls. The receiver can request a mode or resolution change. The sender must approve and both sides must pair again.
6. Use **Ctrl + Shift + D** on Windows or **Command + Shift + D** on macOS to disconnect. The onscreen Disconnect button also ends the session.

For background Chrome typing, clicks and scrolling during controller play, see [Game mode on Windows](README.md#game-mode-on-windows). Enable it before pairing. Some apps may still take focus.

### Switch from View only to remote control

Install 0.1.8 Revision 2 on both computers. While connected, open PrismDisplay on the **sharing computer** and click **Allow remote input**. On the second computer, click the shared desktop to begin. Choose **Stop remote input** on the sender to return to View only. The receiver cannot grant itself access.

For full Chrome shortcuts on Windows, leave Game mode off. Click inside Chrome on the shared display, then press **⌘T** from the Mac or click the **+** on the tab strip. Move the pointer to the top edge to reveal the toolbar, which sits at the bottom during remote control.

## Keeping a Mac awake during a session

Update the Mac to 0.1.8, quit older copies, then open PrismDisplay from Applications. Leave the lid open. During Mirror and Extend, the Mac checks its display request and renews playback activity every ten seconds. An updated Windows peer also requests that its own display and system stay awake. These requests end when streaming stops.

On the receiver, move the pointer to the top of the screen. **Keep awake on** means the local request succeeded. **Keep awake retrying** means a request failed and PrismDisplay will try again. If the screen still fades, note the time until dimming, the macOS version, whether the Mac was plugged in and whether Touch ID was required. A screen saver or a separate lock policy can activate independently of display sleep.

To check it, run `pmset -g assertions` on the Mac before pairing, during a session and after disconnecting. Look for **PrismDisplay active screen sharing** only during the session. Other apps may have their own requests. This feature addresses idle dimming and display sleep. Manual locks, battery protection and managed lock policies can still apply.

## High-resolution streaming

If you saw Windows error 10035 during QHD or UHD sharing, install 0.1.6 or newer on both computers, starting with the Windows sender. A temporarily busy UDP socket now causes a short retry or a skipped frame. The virtual display stays mounted while the connection recovers. No change to your firewall or driver is needed for this fix.

If the session still ends, record the exact message on both devices, resolution, refresh rate, connection type and whether the receiver was still responsive. A sustained outage can still trigger the two-second heartbeat timeout. This releases the virtual display so windows do not stay on an unreachable screen.

Developers can run a five-minute UHD test followed by a five-minute QHD test with the following command. The tests pair two localhost sockets, send synthetic video payloads at a target of 60 Hz and inject bursts of send failures every 12 seconds. They do not capture a desktop or mount a virtual monitor.

```sh
cargo test --locked --release --manifest-path src-tauri/Cargo.toml --lib pressure::long_session -- --ignored --nocapture
```

## If the other computer is missing

1. Update both devices to 0.1.2 or newer. Quit older copies before opening the new app. On Mac, drag the app into Applications and start that copy.
2. On the Mac, open [System Settings → Privacy & Security → Local Network](https://support.apple.com/en-gb/guide/mac-help/mchla4f49138/mac) and allow PrismDisplay. Quit and reopen the app after changing permissions. Screen Recording is a separate permission required when sharing.
3. On the PC, check that Windows Firewall permits the installed PrismDisplay app on your trusted private network. Keep the firewall enabled. An earlier development build may have a separate rule.
4. Leave the receiver at the home screen. Start the connection on the sender only. If discovery is empty, choose **Connect by IP** and enter the receiver’s IPv4 address. With several adapters, open **Connect by IP** on the receiver to see its addresses, then close that dialog. Choose the address on the same network as the sender.
5. Allow up to 12 seconds for a response. The app tries UDP, then TCP for a receiver on the same subnet. If neither works, check for client isolation on guest Wi-Fi or a managed VPN blocking local traffic. Seeing the same network name does not guarantee direct communication.

## Platform requirements

- **Windows** uses WebView2, Media Foundation and a D3D11 GPU with H.264 decoding. The x64 build targets modern Windows 10 and 11. Use a landscape primary screen for Mirror.
- **Windows Extend** needs an independently installed, compatible [Parsec Virtual Display Driver](https://support.parsec.app/hc/en-us/articles/32381178803604-VDD-Overview-Prerequisites-and-Installation) on the sender. Review the vendor's installation instructions and applicable terms. The installer does not install a driver or change driver settings. PrismDisplay calls the [Parsec VDD device interface](https://github.com/nomi-san/parsec-vdd/blob/main/docs/VDD_LIBRARY_USAGE.md) and selects an available Windows display mode. It cannot add arbitrary EDID modes. If the driver is absent or rejects a mode, use Mirror or choose a supported mode.
- **macOS 14+** uses ScreenCaptureKit, VideoToolbox and Metal. Allow screen recording for the sender and local network access for discovery. Remote control requires Accessibility access on the sender. Restart the app after changing permissions if prompted. Extend depends on the [private CGVirtualDisplay API](https://chromium.googlesource.com/chromium/src/+/HEAD/ui/display/mac/test/virtual_display_util_mac.mm). HiDPI uses half-size logical dimensions with the selected output pixel dimensions.
- **Network** uses UDP and TCP 48972 for sessions and mDNS on UDP 5353 for discovery. The app advertises its hostname, operating system and a per-launch identifier. Use a trusted local network. No public relay, cloud account, audio or recording is involved.

## Run from source

Install Node.js 22.12 or later and stable Rust with Cargo. Windows needs Visual Studio C++ Build Tools, MSVC and the Windows SDK. On macOS install Xcode with a macOS 14 or newer SDK. Run these commands in the directory containing package.json.

### Windows PowerShell

```powershell
npm.cmd ci
npm.cmd run desktop
```

To build the installer after closing the development window, run

```powershell
npm.cmd run release -- --bundles nsis
```

The executable is in `src-tauri/target/release/prism-display.exe` and the installer is in `src-tauri/target/release/bundle/nsis/`.

### macOS Terminal

```sh
npm ci
npm run desktop
```

To create the application and disk image on a Mac with Xcode and Python 3 installed, run

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
bash packaging/macos.sh
```

Find the disk image under `src-tauri/target/release/bundle/dmg/` and the app under `src-tauri/target/universal-apple-darwin/release/bundle/macos/`. The default ad hoc signature seals the app bundle. Distribution signing and notarization require the publisher's own credentials.

## Transport and performance

Video and control share a UDP connection or the TCP fallback on port 48972. Each TCP message adds a two-byte length before the original packet. The 23-byte video header uses big-endian integers. Each slice carries up to 1,120 bytes. One XOR parity slice per ten data slices supports single-loss recovery. A short retransmission cache supports NACKs. The receiver adjusts its target buffer between 1 and 12 ms and requests keyframes after unrecovered loss.

Control records use JSON with a binary sequence prefix. Key and button changes are acknowledged and ordered. Mouse motion is sent without retries. The initial exchange uses ephemeral X25519 keys, HKDF-SHA256 and an on-screen comparison code. Subsequent packets use directional ChaCha20-Poly1305 keys and a replay window. The protocol has not received an independent security audit.

The Windows sender prefers a hardware Media Foundation transform. If unavailable, it reads the converted NV12 texture back for software encoding. The receiver uses GPU video processing. On macOS the receiver imports IOSurface-backed frames and renders with Core Image and Metal. Native C++ and Objective-C++ are compiled by Cargo alongside the Rust modules.

The HUD shows measured throughput and frame cadence. The latency figure is an **estimate** from encoder and decoder timing, half of the heartbeat round trip, and sampled queue and reassembly time. It excludes scanout and does not measure glass-to-glass latency. At 60 Hz, unchanged images can repeat. Hover over the statistics to compare fresh captures with output FPS. Actual resolution and cadence depend on GPU, display mode and network capacity. Bridge detection uses interface names and link-local addresses. Other connections display LAN because the app does not verify the Wi-Fi generation.

## Publisher signing

The public preview workflow has no publisher credentials. The optional local paths below require an enrolled publisher. Keep private keys in the operating system key store.

- **Mac** — Install a [Developer ID Application certificate](https://developer.apple.com/developer-id/) in Keychain and configure a [notarytool keychain profile](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution). Set `APPLE_SIGNING_IDENTITY` to the certificate name and `PRISM_NOTARY_PROFILE` to the profile name. Run `bash packaging/macos.sh` with Xcode, Python 3 and the build tools installed. The script signs and submits the app and image, then verifies their tickets.
- **Windows** — With a publicly trusted code-signing certificate in the current user's certificate store, run `.\packaging\windows-signed.ps1 -Thumbprint $thumbprint -TimestampUrl $timestampUrl` using the certificate's thumbprint and the provider's RFC 3161 endpoint. The script configures Tauri signing and checks the installer's Authenticode signature and timestamp. [SmartScreen reputation](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation) can still produce warnings on new builds.

## Verification

```sh
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --release --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --release --lib
```

An opt-in test captures one real desktop frame in memory, sends encrypted packets between two loopback sockets and checks the received bytes. On Windows it decodes the received access unit and presents to a hidden D3D11 swap chain. No frame is written to disk.

```sh
cargo test --manifest-path src-tauri/Cargo.toml --release --lib local_encode -- --ignored
```

For a longer **Windows Mirror** test, use PowerShell on an interactive desktop. This captures your desktop in memory and sends video only over encrypted localhost sockets. Keep the desktop moving. A static desktop may produce no new frames. Set the duration per preset from 6 to 600 seconds. The six cases cover 1080p, 1440p and 2160p at 60 and 120 Hz.

```powershell
$env:PRISM_TEST_SECONDS = '30'
cargo test --manifest-path src-tauri/Cargo.toml --release --locked --lib windows_stream_matrix -- --ignored --nocapture
```

The test checks pairing, continued traffic and presentation to a hidden window. It does not measure screen-to-screen delay. The [release workflow](.github/workflows/desktop.yml) runs the non-capture tests, installs and removes the Windows build, verifies and mounts the same universal image on Apple silicon and Intel, and checks startup on each system.

Before a stable release, verify Mac permissions, Windows driver compatibility and live two-computer playback in both directions. Check display removal on disconnect and on loss of the peer, sustained 60/120 Hz, and input release after focus changes. The two-second watchdog signals shutdown. Driver and OS teardown can take additional time.
