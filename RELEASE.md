## Turn a second computer into a display

Install PrismDisplay on **both computers**. Connect them to the same trusted local network. Start with **Mirror** at **1080p, 60 Hz**. Choose the receiver under **Nearby devices**, compare all eight digits on both screens, then confirm on both. Remote input is off by default.

| Your computer | Download under Assets | Install |
| --- | --- | --- |
| Windows 10 or 11, x64 | `PrismDisplay_0.1.4_x64-setup.exe` | Run Setup and launch PrismDisplay from Start. Requires WebView2, Media Foundation and a Direct3D 11 GPU with H.264 decoding. |
| Apple silicon and Intel Macs, macOS 14+ | `PrismDisplay_0.1.4_universal.dmg` | Quit any previous copy. Open the image, drag PrismDisplay onto Applications, replace the old app and eject the image. Launch from Applications. |

**First launch on Mac** — Open **PrismDisplay** from **Applications**. If macOS cannot verify the developer or check the app for malicious software, dismiss the alert. Only proceed if you trust the source and have verified the checksum below. Go to **System Settings → Privacy & Security → Security**. Beside the PrismDisplay message, click **Open Anyway**, then **Open** if prompted. Leave **Allow apps downloaded from** unchanged.

**Stop if macOS reports damage, detects malware or says the app will damage your computer.** See [Apple’s guide to security alerts](https://support.apple.com/en-us/102445).

**Mac permissions** — Grant Local Network access when prompted. A Mac sharing its screen needs Screen Recording. Accessibility is needed only for remote control.

**Extend** creates a second desktop. A Windows sender needs a separately installed compatible [Parsec Virtual Display Driver](https://support.parsec.app/hc/en-us/articles/32381368159124-Install-Parsec-App-on-Windows). Mac Extend uses a private system API and is experimental. Use **Ctrl + Shift + D** on Windows or **Command + Shift + D** on Mac to disconnect.

### Changes in 0.1.4

- Update the Mac to keep its screen awake during Mirror and Extend. This works when sending or receiving, even if nobody touches the keyboard or trackpad.
- The sleep prevention request starts after both computers approve pairing. Disconnecting or losing the connection releases it. The app leaves your saved power settings unchanged.
- Keeping the screen on uses extra battery. You can still lock the Mac or put it to sleep manually.
- If macOS reports damage, stop and compare the checksum below. Discard a mismatched download. If the checksum matches, report the exact warning and macOS version. Keep Gatekeeper enabled.

### Known limitations

- Windows is unsigned. The Mac app has an ad hoc integrity signature without a verified publisher. The Mac app is not notarized. Windows or macOS may warn or block installation. If your device requires a signed build, wait for a signed release.
- Automated checks cover package integrity and startup on each target. Windows Mirror has also been tested with encrypted local video at six presets. Physical two-computer playback, driver-backed Extend and Mac capture permissions still need hands-on validation.
- 60 and 120 Hz are requested rates. Actual FPS depends on desktop activity, the source display, codec, GPU and network. No end-to-end latency target has been verified.

### Verify the download

[Code signing policy](https://github.com/NoxusCZ/Prism-Display#code-signing-policy) · [Privacy policy](https://github.com/NoxusCZ/Prism-Display/blob/main/PRIVACY.md)

Compare the result with the matching line in `SHA256SUMS.txt`. From the download directory, run `Get-FileHash .\PrismDisplay_0.1.4_x64-setup.exe -Algorithm SHA256` in PowerShell or `shasum -a 256 PrismDisplay_0.1.4_universal.dmg` in Terminal.

[Setup and troubleshooting](https://github.com/NoxusCZ/Prism-Display/blob/v0.1.4/README.md) · [Report an issue](https://github.com/NoxusCZ/Prism-Display/issues)
