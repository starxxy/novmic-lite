<p align="center">
  <img src="docs/assets/logo.png" width="88" height="88" alt="novmic Lite icon">
</p>

<h1 align="center">novmic Lite</h1>

<p align="center">
  Send phone keyboard text to the current cursor on Windows and macOS over a trusted local network.
</p>

<p align="center">
  <a href="README.zh-CN.md">简体中文</a>
  ·
  <a href="README.en.md">English</a>
  ·
  <a href="https://starxxy.github.io/novmic-lite/">图文操作指南 / Illustrated guide</a>
  ·
  <a href="https://github.com/starxxy/novmic-lite/releases/latest">Download</a>
</p>

![Windows desktop client](docs/assets/guide/windows-main.png)

## 项目简介 / What it is

<table>
<tr>
<th width="50%">简体中文</th>
<th width="50%">English</th>
</tr>
<tr>
<td>

novmic Lite 让手机继续使用熟悉的系统输入法和语音识别，并把文字直接送到 Windows 或 macOS 当前光标。电脑端使用 Rust 构建，Windows 为原生 Win32 界面，macOS 为原生 AppKit 界面。无需云端账号、Python、PyQt5、Flutter 桌面壳或 WebView2。

</td>
<td>

novmic Lite keeps your phone keyboard and voice input, then sends typed text directly to the active cursor on Windows or macOS. The desktop clients are built in Rust with native Win32 and AppKit interfaces. No cloud account, Python, PyQt5, Flutter desktop shell or WebView2 is required.

</td>
</tr>
<tr>
<td>

**支持平台**

- Windows 10/11 x64
- macOS 13+，arm64 与 x86_64 分别提供
- Android 6+，arm64-v8a 与 x86_64
- Windows 安装器和两个 macOS DMG 都携带同一份 Android APK

**开始使用**

1. 安装电脑端，确认手机能访问电脑在可信局域网中的 TCP 9757。
2. 电脑点“配对手机”，Android 扫码并核对 12 位配对码。
3. 先点进电脑目标输入框，再从手机输入和发送。

[查看带真实截图、方框和箭头的中英双语操作指南](https://starxxy.github.io/novmic-lite/)

</td>
<td>

**Supported platforms**

- Windows 10/11 x64
- macOS 13+ with separate arm64 and x86_64 builds
- Android 6+ with arm64-v8a and x86_64 support
- The Windows installer and both macOS DMGs bundle the same Android APK

**Get started**

1. Install a desktop client and make sure the phone can reach its trusted-LAN address on TCP 9757.
2. Choose “Pair phone” on the desktop, scan the code on Android and compare the 12-digit pairing code.
3. Focus the target field on the computer, then type and send from the phone.

[Read the illustrated bilingual guide with real screenshots, frames and arrows](https://starxxy.github.io/novmic-lite/?lang=en)

</td>
</tr>
</table>

## 下载 / Download

Open the [latest GitHub release](https://github.com/starxxy/novmic-lite/releases/latest) for:

| Platform | File |
|---|---|
| Windows 10/11 x64 | `novmic-Lite-Setup-v3.0.0.exe` |
| Windows portable | `novmic-Lite-windows-x64-v3.0.0.zip` |
| macOS Apple Silicon | `novmic-Lite-macOS-arm64-v3.0.0.dmg` |
| macOS Intel | `novmic-Lite-macOS-x86_64-v3.0.0.dmg` |
| Android | `novmic-Lite-android-v3.0.0.apk` |
| Integrity | `SHA256SUMS.txt` |

## 安全边界 / Security boundary

<table>
<tr>
<th width="50%">简体中文</th>
<th width="50%">English</th>
</tr>
<tr>
<td>

配对会验证双方身份，但文字正文、配对页面和 APK 下载通过局域网明文传输。请仅在可信局域网使用，不要将 TCP 9757 暴露到公网，不要公开配对码、二维码或配对截图，也不要发送密码、密钥或验证码。密码框、安全桌面、管理员窗口和部分特殊控件可能拒绝输入。

</td>
<td>

Pairing authenticates both sides, but text bodies, pairing pages and APK downloads travel as plaintext over the LAN. Use only a trusted local network. Do not expose TCP 9757 to the internet, publish pairing codes or screenshots, or send passwords, keys or one-time codes. Password fields, secure desktops, elevated windows and some custom controls may reject input.

</td>
</tr>
</table>

## 许可与版权 / License and copyright

<table>
<tr>
<th width="50%">简体中文</th>
<th width="50%">English</th>
</tr>
<tr>
<td>

© 2026 9hao.maker（GitHub @starxxy）。个人非商业免费，商用须事先取得书面授权。分享、修改和二次创作须保留署名、来源及许可，并注明修改。第三方组件适用其各自许可。

源码公开不代表采用 OSI 认可的开源协议。完整条款见 [LICENSE.txt](LICENSE.txt)。

</td>
<td>

© 2026 9hao.maker (GitHub @starxxy). Free for personal, non-commercial use. Commercial use requires prior written permission. Sharing, modification and derivative work must retain attribution, source and license, and state any changes. Third-party components remain under their respective licenses.

Public source availability does not make this an OSI-approved open-source license. See [LICENSE.txt](LICENSE.txt) for the complete terms.

</td>
</tr>
</table>

## 构建 / Build

See [BUILD.md](BUILD.md) for Windows, macOS and Android build instructions.
