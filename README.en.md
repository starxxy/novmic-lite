# novmic Lite

[简体中文](README.zh-CN.md) · [English](README.en.md) · [Bilingual home](README.md) · [Illustrated guide](https://starxxy.github.io/novmic-lite/?lang=en)

Use your phone keyboard or voice input and send text directly to the active cursor on Windows or macOS. The desktop clients are built in Rust with native Win32 and AppKit interfaces. No cloud account, Python, PyQt5, Flutter desktop shell or WebView2 is required.

[Download 3.0.0](https://github.com/starxxy/novmic-lite/releases/latest) · [Open the guide with frames and arrows](https://starxxy.github.io/novmic-lite/?lang=en)

## Supported platforms

| Platform | Version | Architecture | Package |
|---|---|---|---|
| Windows | Windows 10/11 | x64 | Installer or portable ZIP |
| macOS | macOS 13+ | Apple Silicon arm64 | DMG |
| macOS | macOS 13+ | Intel x86_64 | DMG |
| Android | Android 6+ | arm64-v8a, x86_64 | APK |

The Windows installer and both macOS DMGs bundle the same official Android APK. The GitHub release also provides a standalone APK and SHA256 checksums.

## Three steps

1. **Ready the computer.** Install a desktop client and make sure the phone can reach its trusted-LAN address on TCP 9757. Switch the displayed network interface if the default address is not reachable from the phone.
2. **Pair the phone.** Choose “Pair phone” on the computer, tap “Scan to pair” on Android, and compare the computer name and 12-digit code. You can also import a pairing image or enter the address and code manually.
3. **Type to the cursor.** Focus the target field on the computer, then type on the phone. The phone shows a receipt after the desktop confirms the input.

![Windows desktop client](docs/assets/guide/windows-main.png)

## Verified scope

As of 2026-12-19, an Android 11 x86_64 emulator completed end-to-end testing against the macOS arm64 DMG. The test covered rejection of an incorrect pairing code, successful pairing, text delivery, deletion, Enter on an empty draft, auto-Enter, disconnect status, automatic reconnection, and the failure receipt when focus was lost. Installation, pairing, text delivery, deletion, the tray menu and the license screen were also verified on Windows.

## Limits

- Automatic input depends on the foreground window and input focus. Elevated windows, secure desktops, password fields, some games and custom controls may reject synthetic keystrokes.
- A receipt means the system accepted the keystrokes. Still verify the visible result.
- Windows uninstall keeps the local pairing file. On macOS, pairing data is stored in `~/Library/Application Support/novmic-lite/`. To revoke trust, quit the app, move `pairing.txt` away, and pair again.
- The Android application ID is `com.novamic.lite`. Preserve app data when upgrading from an earlier build.
- The Windows installer is not Authenticode-signed. macOS builds use ad-hoc signatures without Developer ID signing or notarization, so the system may require manual approval on first launch.

## License

© 2026 9hao.maker (GitHub @starxxy). Free for personal, non-commercial use. Commercial use requires prior written permission. Sharing, modification and derivative work must retain attribution, source and license, and state any changes.

Third-party components remain under their respective licenses. See [LICENSE.txt](LICENSE.txt) for the complete terms.
