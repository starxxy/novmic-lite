> 🌐 **9号造物（Maker9）**：[产品介绍与下载](https://maker9.cn/products/novmic-lite/) · [博客首页](https://maker9.cn/) · [留言联系](https://maker9.cn/contact)

<p align="center">
  <img src="docs/assets/logo.png" width="88" height="88" alt="novmic Lite 图标">
</p>

<h1 align="center">novmic Lite</h1>

<p align="center">在可信局域网内，把手机输入送到 Windows 或 macOS 当前光标。</p>

<p align="center">
  <strong>简体中文</strong>
  ·
  <a href="README.en.md">English</a>
  ·
  <a href="https://starxxy.github.io/novmic-lite/">中文图文指南</a>
  ·
  <a href="https://starxxy.github.io/novmic-lite/en.html">English guide</a>
  ·
  <a href="https://github.com/starxxy/novmic-lite/releases/latest">下载</a>
</p>

![Windows 主窗口](docs/assets/guide/windows-main.png)

## 项目简介

novmic Lite 让手机继续使用熟悉的系统输入法和语音识别，并把文字直接送到 Windows 或 macOS 当前光标。电脑端使用 Rust 构建，Windows 为原生 Win32 界面，macOS 为原生 AppKit 界面。无需云端账号、Python、PyQt5、Flutter 桌面壳或 WebView2。

Windows 默认优先使用真实网卡上的 `192.168.*` 地址，其次使用真实网卡上的 `10.*` 地址；EasyTier、Hyper-V、VPN 等虚拟网卡排在其后。点击“选择网卡”可指定具体网卡，选择会在下次启动时恢复。

## 支持平台

| 平台 | 版本 | 架构 | 安装包 |
|---|---|---|---|
| Windows | Windows 10/11 | x64 | 安装器或便携 ZIP |
| macOS | macOS 13+ | Apple Silicon arm64 | DMG |
| macOS | macOS 13+ | Intel x86_64 | DMG |
| Android | Android 6+ | arm64-v8a、x86_64 | APK |

Windows 安装器和两个 macOS DMG 都携带同一份正式 Android APK。GitHub Release 另提供独立 APK 和 SHA256 清单。

## 三步开始

1. **电脑就绪。** 安装电脑端，确认手机能访问电脑在可信局域网中的地址和 TCP 9757。
2. **手机配对。** 电脑点“配对手机”，Android 点“扫码连接”，核对电脑名称和 12 位配对码。
3. **输入到光标。** 先点进电脑目标输入框，再在手机输入文字。电脑确认写入后，手机显示发送回执。

**换网后自动重连。** 手机和电脑都升级到 3.0.6 后，在同一可信局域网内，手机会在网络恢复或连接失败时通过 UDP 9757 重新查找已配对的电脑。通过双向验证后，手机会记住新地址。旧版电脑端或禁止广播的网络仍可通过已保存的地址连接。若地址已变且无法发现，请检查访客网络隔离和防火墙，或重新扫码。扫码和相册识别会等待应用回到前台再验证。

完整操作步骤、真实截图、方框和箭头说明见[中文图文指南](https://starxxy.github.io/novmic-lite/)。

## 下载

打开 [GitHub Release](https://github.com/starxxy/novmic-lite/releases/latest) 下载：

- `novmic-Lite-Setup-v3.0.6.exe`
- `novmic-Lite-windows-x64-v3.0.6.zip`
- `novmic-Lite-macOS-arm64-v3.0.6.dmg`
- `novmic-Lite-macOS-x86_64-v3.0.6.dmg`
- `novmic-Lite-android-v3.0.6.apk`
- `SHA256SUMS-github-v3.0.6.txt`

## 诊断日志

手机在“关于 → 运行日志”中查看、复制或清空日志；Windows 可在托盘菜单“运行日志”打开，macOS 可在菜单栏“运行日志”打开，两端“关于”里也显示日志路径。

- Windows：`%LOCALAPPDATA%\novmic-lite\logs\novmic-lite.log`
- macOS：`~/Library/Application Support/novmic-lite/logs/novmic-lite.log`
- Android：应用专属目录下的 `files/logs/novmic-lite.log`

日志只记录启动、网络连接、配对验证结果、投递状态等元数据，不记录输入、发送或剪贴板内容，也不记录配对码、密钥、随机数和认证证明。日志按 512 KiB 轮转，最多保留当前文件与两个历史文件。

## 测试范围

截至 2026-12-19，已在 Android 11 x86_64 模拟器与 macOS arm64 DMG 之间完成端到端验证，包括错误配对码拒绝、正确配对、发送文字、删除、空草稿回车、自动回车、断开提示、自动重连和焦点丢失后的失败回执。Windows 端安装、配对、输入、删除、托盘菜单和许可页面也已验证。

## 安全边界

配对会验证双方身份，但文字正文、配对页面和 APK 下载通过局域网明文传输。请仅在可信局域网使用，不要将 TCP 9757 暴露到公网，不要公开配对码、二维码或配对截图，也不要发送密码、密钥或验证码。密码框、安全桌面、管理员窗口和部分特殊控件可能拒绝输入。

## 许可与版权

© 2026 9hao.maker（GitHub @starxxy）。个人非商业免费，商用须事先取得书面授权。分享、修改和二次创作须保留署名、来源及许可，并注明修改。第三方组件适用其各自许可。

源码公开不代表采用 OSI 认可的开源协议。完整条款见 [LICENSE.txt](LICENSE.txt)。

## 构建

Windows、macOS 与 Android 构建方法见 [BUILD.md](BUILD.md)。
