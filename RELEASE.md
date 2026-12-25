## Turn a second computer into a display

Install PrismDisplay on **both computers**. Connect them to the same trusted local network. Start with **Mirror** at **1080p, 60 Hz**. Choose the receiver under **Nearby devices**, compare all eight digits on both screens, then confirm on both. Remote input is off by default.

| Your computer | Download under Assets | Install |
| --- | --- | --- |
| Windows 10 or 11, x64 | [`PrismDisplay_0.1.7_x64-setup.exe`](https://github.com/NoxusCZ/Prism-Display/releases/download/v0.1.7/PrismDisplay_0.1.7_x64-setup.exe) | Run Setup and launch PrismDisplay from Start. Requires WebView2, Media Foundation and a Direct3D 11 GPU with H.264 decoding. |
| Apple silicon and Intel Macs, macOS 14+ | [`PrismDisplay_0.1.7_universal.dmg`](https://github.com/NoxusCZ/Prism-Display/releases/download/v0.1.7/PrismDisplay_0.1.7_universal.dmg) | Quit any previous copy. Open the image, drag PrismDisplay onto Applications, replace the old app and eject the image. Launch from Applications. |

**First launch on Mac** — Open **PrismDisplay** from **Applications**. If macOS cannot verify the developer or check the app for malicious software, dismiss the alert. Only proceed if you trust the source and have verified the checksum below. Go to **System Settings → Privacy & Security → Security**. Beside the PrismDisplay message, click **Open Anyway**, then **Open** if prompted. Leave **Allow apps downloaded from** unchanged.

**Stop if macOS reports damage, detects malware or says the app will damage your computer.** See [Apple’s guide to security alerts](https://support.apple.com/en-us/102445).

**Mac permissions** — Grant Local Network access when prompted. A Mac sharing its screen needs Screen Recording. Accessibility is needed only for remote control.

**Extend** creates a second desktop. A Windows sender needs a separately installed compatible [Parsec Virtual Display Driver](https://support.parsec.app/hc/en-us/articles/32381368159124-Install-Parsec-App-on-Windows). Mac Extend uses a private system API and is experimental. Use **Ctrl + Shift + D** on Windows or **Command + Shift + D** on Mac to disconnect.

### New in 0.1.7

- **Game mode for Windows Extend** lets you try left clicks and two-finger scrolling from a second computer while keeping the Windows pointer in place. On the Windows sender, choose **Extend → Display settings → Allow remote input → Game mode**, then save and connect.
- Game mode disables remote typing, dragging and right clicks. Some apps may ignore background input or take focus and pause a game. For full trackpad and keyboard control, leave Game mode off.
- The receiver toolbar now shows the active input mode. Switching from Game mode to Mirror returns to view only.

### Known limitations

- Windows is unsigned. The Mac app has an ad hoc integrity signature without a verified publisher. The Mac app is not notarized. Windows or macOS may warn or block installation. If your device requires a signed build, wait for a signed release.
- Automated checks cover package integrity and startup on each target. Windows Mirror has also been tested with encrypted local video at six presets. Physical two-computer playback, driver-backed Extend and Mac capture permissions still need hands-on validation.
- 60 and 120 Hz are requested rates. Actual FPS depends on desktop activity, the source display, codec, GPU and network. No end-to-end latency target has been verified.

### Verify the download

[Code signing policy](https://github.com/NoxusCZ/Prism-Display#code-signing-policy) · [Privacy policy](https://github.com/NoxusCZ/Prism-Display/blob/main/PRIVACY.md)

Compare the result with the matching line in [`SHA256SUMS.txt`](https://github.com/NoxusCZ/Prism-Display/releases/download/v0.1.7/SHA256SUMS.txt). From the download directory, run `Get-FileHash .\PrismDisplay_0.1.7_x64-setup.exe -Algorithm SHA256` in PowerShell or `shasum -a 256 PrismDisplay_0.1.7_universal.dmg` in Terminal.

[Setup and troubleshooting](https://github.com/NoxusCZ/Prism-Display/blob/v0.1.7/README.md) · [Report an issue](https://github.com/NoxusCZ/Prism-Display/issues)
