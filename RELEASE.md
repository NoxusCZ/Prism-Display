## Turn a second computer into a display

Install PrismDisplay on **both computers**. Connect them to the same trusted local network. Start with **Mirror** at **1080p, 60 Hz**. Choose the receiver under **Nearby devices**, compare all eight digits on both screens, then confirm on both. Remote input is off by default.

| Your computer | Download under Assets | Install |
| --- | --- | --- |
| Windows 10 or 11, x64 | `PrismDisplay_0.1.2_x64-setup.exe` | Run Setup and launch PrismDisplay from Start. Requires WebView2, Media Foundation and a Direct3D 11 GPU with H.264 decoding. |
| Mac with Apple silicon, macOS 14+ | `PrismDisplay_0.1.2_aarch64.dmg` | Open the image, drag PrismDisplay into Applications, eject the image and open the app. |
| Mac with Intel, macOS 14+ | `PrismDisplay_0.1.2_x64.dmg` | Use the same steps as on Apple silicon. |

On a Mac, check **Apple menu → About This Mac** to identify the chip. Grant Local Network access when prompted. A Mac sharing its screen needs Screen Recording. Accessibility is needed only for remote control.

**Extend** creates a second desktop. A Windows sender needs a separately installed compatible [Parsec Virtual Display Driver](https://support.parsec.app/hc/en-us/articles/32381178803604-VDD-Overview-Prerequisites-and-Installation). Mac Extend uses a private system API and is experimental. Use **Ctrl + Shift + D** on Windows or **Command + Shift + D** on Mac to disconnect.

### Changes in 0.1.2

- Install this version on **both** computers. Allow PrismDisplay under **System Settings → Privacy & Security → Local Network** on Mac. On Windows, allow the installed app on your trusted private network.
- Nearby devices now use Bonjour plus local announcements. Direct connections start with UDP and try TCP on port 48972 when the receiver is on the same subnet and UDP does not answer.
- Start a connection on one computer only. The other should stay on its home screen. A failed manual attempt keeps the receiver address ready to retry.
- Both Mac images include a drag-to-Applications layout with large icons and a direction arrow.

### Preview limitations

- These builds have no publisher signature. The Mac app is not notarized. Windows or macOS may warn or block installation. If your device requires a signed build, wait for a signed release.
- Automated checks cover package integrity and startup on each target. Windows Mirror has also been tested with encrypted local video at six presets. Physical two-computer playback, driver-backed Extend and Mac capture permissions still need hands-on validation.
- 60 and 120 Hz are requested rates. Actual FPS depends on desktop activity, the source display, codec, GPU and network. No end-to-end latency target has been verified.

### Verify the download

[Code signing policy](https://github.com/NoxusCZ/Prism-Display#code-signing-policy) · [Privacy policy](https://github.com/NoxusCZ/Prism-Display/blob/main/PRIVACY.md)

Compare the result with the matching line in `SHA256SUMS.txt`. From the download directory, run `Get-FileHash .\PrismDisplay_0.1.2_x64-setup.exe -Algorithm SHA256` in PowerShell or `shasum -a 256 PrismDisplay_0.1.2_*.dmg` in Terminal.

[Setup and troubleshooting](https://github.com/NoxusCZ/Prism-Display/blob/v0.1.2/README.md) · [Report an issue](https://github.com/NoxusCZ/Prism-Display/issues)
