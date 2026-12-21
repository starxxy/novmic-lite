<p align="center">
  <img src="docs/assets/logo.png" width="88" height="88" alt="novmic Lite icon">
</p>

<h1 align="center">novmic Lite</h1>

<p align="center">Send phone input to the active cursor on Windows or macOS over a trusted local network.</p>

<p align="center">
  <a href="README.md">简体中文</a>
  ·
  <strong>English</strong>
  ·
  <a href="https://starxxy.github.io/novmic-lite/">Chinese guide</a>
  ·
  <a href="https://starxxy.github.io/novmic-lite/en.html">English guide</a>
  ·
  <a href="https://github.com/starxxy/novmic-lite/releases/latest">Download</a>
</p>

![Windows client](docs/assets/guide/windows-main.png)

## Overview

novmic Lite keeps your phone keyboard and voice input, then sends typed text directly to the active cursor on Windows or macOS. The desktop clients are built in Rust with native Win32 and AppKit interfaces. No cloud account, Python, PyQt5, Flutter desktop shell or WebView2 is required.

On Windows, real adapters with a `192.168.*` address are preferred first, followed by real adapters with a `10.*` address. Virtual adapters such as EasyTier, Hyper-V and VPN interfaces are ranked after them. Use “Choose network adapter” to select a specific adapter, and the choice is restored on the next launch.

## Supported platforms

| Platform | Version | Architecture | Package |
|---|---|---|---|
| Windows | Windows 10/11 | x64 | Installer or portable ZIP |
| macOS | macOS 13+ | Apple Silicon arm64 | DMG |
| macOS | macOS 13+ | Intel x86_64 | DMG |
| Android | Android 6+ | arm64-v8a, x86_64 | APK |

The Windows installer and both macOS DMGs bundle the same official Android APK. The GitHub release also provides a standalone APK and SHA256 checksums.

## Three steps

1. **Ready the computer.** Install a desktop client and make sure the phone can reach its trusted-LAN address on TCP 9757.
2. **Pair the phone.** Choose “Pair phone” on the computer, tap “Scan to pair” on Android, and compare the computer name and 12-digit code.
3. **Type to the cursor.** Focus the target field on the computer, then type on the phone. The phone shows a receipt after the desktop confirms the input.

See the [English illustrated guide](https://starxxy.github.io/novmic-lite/en.html) for the numbered screenshots.

**Reconnecting after a network change.** With 3.0.6 on both devices, the phone uses UDP 9757 to find paired computers on the same trusted LAN when connectivity returns or a connection fails. It saves a new address only after mutual authentication. Older desktops and networks that block broadcasts can still use saved addresses. If the address changed and discovery fails, check client isolation and firewall settings or scan again. Camera and gallery pairing wait until the app is back in the foreground.

## Download

Open the [latest GitHub release](https://github.com/starxxy/novmic-lite/releases/latest) for:

- `novmic-Lite-Setup-v3.0.6.exe`
- `novmic-Lite-windows-x64-v3.0.6.zip`
- `novmic-Lite-macOS-arm64-v3.0.6.dmg`
- `novmic-Lite-macOS-x86_64-v3.0.6.dmg`
- `novmic-Lite-android-v3.0.6.apk`
- `SHA256SUMS-github-v3.0.6.txt`

## Diagnostics

On Android, open **About → Logs** to view, copy or clear logs. On Windows, open **Logs** from the tray menu; on macOS, open it from the menu bar. Both desktop About dialogs also show the log path.

- Windows: `%LOCALAPPDATA%\novmic-lite\logs\novmic-lite.log`
- macOS: `~/Library/Application Support/novmic-lite/logs/novmic-lite.log`
- Android: `files/logs/novmic-lite.log` in the app-specific directory

Logs contain only lifecycle, network, pairing-verification and delivery-status metadata. They never include typed or clipboard text, pairing codes, keys, nonces or authentication proofs. Logs rotate at 512 KiB, keeping the active file and two older files.

## Verified scope

As of 2026-12-19, an Android 11 x86_64 emulator completed end-to-end testing against the macOS arm64 DMG. The test covered rejection of an incorrect pairing code, successful pairing, text delivery, deletion, Enter on an empty draft, auto-Enter, disconnect status, automatic reconnection, and the failure receipt when focus was lost. Installation, pairing, text delivery, deletion, the tray menu and the license screen were also verified on Windows.

## Security boundary

Pairing authenticates both sides, but text bodies, pairing pages and APK downloads travel as plaintext over the LAN. Use only a trusted local network. Do not expose TCP 9757 to the internet, publish pairing codes or screenshots, or send passwords, keys or one-time codes. Password fields, secure desktops, elevated windows and some custom controls may reject input.

## License and copyright

© 2026 9hao.maker (GitHub @starxxy). Free for personal, non-commercial use. Commercial use requires prior written permission. Sharing, modification and derivative work must retain attribution, source and license, and state any changes. Third-party components remain under their respective licenses.

Public source availability does not make this an OSI-approved open-source license. See [LICENSE.txt](LICENSE.txt) for the complete terms.

## Build

See [BUILD.md](BUILD.md) for Windows, macOS and Android build instructions.
