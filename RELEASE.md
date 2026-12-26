## Turn a second computer into a display

Install PrismDisplay on **both computers**. Connect them to the same trusted local network. Start with **Mirror** at **1080p, 60 Hz**. Choose the receiver under **Nearby devices**, compare all eight digits on both screens, then confirm on both. Remote input is off by default.

| Your computer | Download under Assets | Install |
| --- | --- | --- |
| Windows 10 or 11, x64 | [`PrismDisplay_0.1.8_x64-setup.exe`](https://github.com/NoxusCZ/Prism-Display/releases/download/v0.1.8-r2/PrismDisplay_0.1.8_x64-setup.exe) | Run Setup and launch PrismDisplay from Start. Requires WebView2, Media Foundation and a Direct3D 11 GPU with H.264 decoding. |
| Apple silicon and Intel Macs, macOS 14+ | [`PrismDisplay_0.1.8_universal.dmg`](https://github.com/NoxusCZ/Prism-Display/releases/download/v0.1.8-r2/PrismDisplay_0.1.8_universal.dmg) | Quit any previous copy. Open the image, drag PrismDisplay onto Applications, replace the old app and eject the image. Launch from Applications. |

**First launch on Mac** — Open **PrismDisplay** from **Applications**. If macOS cannot verify the developer or check the app for malicious software, dismiss the alert. Only proceed if you trust the source and have verified the checksum below. Go to **System Settings → Privacy & Security → Security**. Beside the PrismDisplay message, click **Open Anyway**, then **Open** if prompted. Leave **Allow apps downloaded from** unchanged.

**Stop if macOS reports damage, detects malware or says the app will damage your computer.** See [Apple’s guide to security alerts](https://support.apple.com/en-us/102445).

**Mac permissions** — Grant Local Network access when prompted. A Mac sharing its screen needs Screen Recording. Accessibility is needed only for remote control.

**Extend** creates a second desktop. A Windows sender needs a separately installed compatible [Parsec Virtual Display Driver](https://support.parsec.app/hc/en-us/articles/32381368159124-Install-Parsec-App-on-Windows). Mac Extend uses a private system API and is experimental. Use **Ctrl + Shift + D** on Windows or **Command + Shift + D** on Mac to disconnect.

### New in 0.1.8 Revision 2

- Replace the original 0.1.8 app on both computers. Installer filenames are unchanged. The four placement buttons in Display settings identify Revision 2.
- In Windows Extend, enable **Allow remote input** and **Game mode**. Move Chrome to the extension, return to your game and click a Chrome text field from the Mac. Try typing there. Game mode only targets the clicked background Chrome window. Chrome may ignore the input or take focus. Test before playing a match.
- The display diagram now stays inside its panel when you scroll. Drag display 2 or choose Left, Right, Above or Below, then save before connecting.

### Also in 0.1.8

- Normal remote control from a Mac to Windows now sends printable characters directly, including accented letters. Shortcuts and navigation keys use Windows key events. Some Mac system shortcuts and complex input methods may still stay local.
- If the second screen says **View only**, open PrismDisplay on the computer sharing its desktop and click **Allow remote input**. Click the shared desktop on the second computer to start. Choose **Stop remote input** on the sender to revoke access without disconnecting.
- With normal control enabled, Mac Command shortcuts map to Windows Ctrl shortcuts. Click inside Chrome to focus it, then use **⌘T** for a new tab. The toolbar now appears below the video’s tab strip.
- Update both computers for live permission changes. Input stays off by default. Game mode blocks keyboard shortcuts.

### Known limitations

- Windows is unsigned. The Mac app has an ad hoc integrity signature without a verified publisher. The Mac app is not notarized. Windows or macOS may warn or block installation. If your device requires a signed build, wait for a signed release.
- Automated checks cover package integrity and startup on each target. Windows Mirror has also been tested with encrypted local video at six presets. Physical two-computer playback, driver-backed Extend and Mac capture permissions still need hands-on validation.
- 60 and 120 Hz are requested rates. Actual FPS depends on desktop activity, the source display, codec, GPU and network. No end-to-end latency target has been verified.

### Verify the download

[Code signing policy](https://github.com/NoxusCZ/Prism-Display#code-signing-policy) · [Privacy policy](https://github.com/NoxusCZ/Prism-Display/blob/main/PRIVACY.md)

Compare the result with the matching line in [`SHA256SUMS.txt`](https://github.com/NoxusCZ/Prism-Display/releases/download/v0.1.8-r2/SHA256SUMS.txt). From the download directory, run `Get-FileHash .\PrismDisplay_0.1.8_x64-setup.exe -Algorithm SHA256` in PowerShell or `shasum -a 256 PrismDisplay_0.1.8_universal.dmg` in Terminal.

[Setup and troubleshooting](https://github.com/NoxusCZ/Prism-Display/blob/v0.1.8-r2/README.md) · [Report an issue](https://github.com/NoxusCZ/Prism-Display/issues)
