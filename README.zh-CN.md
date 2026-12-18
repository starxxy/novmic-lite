# novmic Lite

[简体中文](README.zh-CN.md) · [English](README.en.md) · [返回双语首页](README.md) · [图文操作指南](https://starxxy.github.io/novmic-lite/)

在手机上使用熟悉的输入法和语音识别，把文字直接送到 Windows 或 macOS 当前光标。电脑端由 Rust 构建，Windows 使用原生 Win32，macOS 使用原生 AppKit。无需云端账号，也不依赖 Python、PyQt5、Flutter 桌面壳或 WebView2。

[下载 3.0.0](https://github.com/starxxy/novmic-lite/releases/latest) · [查看带方框和箭头的操作指南](https://starxxy.github.io/novmic-lite/)

## 支持平台

| 平台 | 版本 | 架构 | 安装方式 |
|---|---|---|---|
| Windows | Windows 10/11 | x64 | 安装器或便携 ZIP |
| macOS | macOS 13+ | Apple Silicon arm64 | DMG |
| macOS | macOS 13+ | Intel x86_64 | DMG |
| Android | Android 6+ | arm64-v8a、x86_64 | APK |

Windows 安装器和两个 macOS DMG 都携带同一份正式 Android APK。GitHub Release 另提供独立 APK 和 SHA256 清单。

## 三步开始

1. **电脑就绪。** 安装电脑端，确认手机能访问电脑在可信局域网中的地址和 TCP 9757。多网卡时，在电脑端切换到手机可达的地址。
2. **手机配对。** 电脑点“配对手机”，Android 点“扫码连接”，核对电脑名称和 12 位配对码。也可以从相册识别，或手动输入地址和配对码。
3. **输入到光标。** 先点进电脑目标输入框，再在手机输入文字。电脑确认写入后，手机显示发送回执。

![Windows 主窗口](docs/assets/guide/windows-main.png)

## 实际测试范围

截至 2026-12-19，已在 Android 11 x86_64 模拟器与 macOS arm64 DMG 之间完成端到端验证，包括错误配对码拒绝、正确配对、发送文字、删除、空草稿回车、自动回车、断开提示、自动重连和焦点丢失后的失败回执。Windows 端安装、配对、输入、删除、托盘菜单和许可页面也已验证。

## 注意事项

- 自动输入依赖前台窗口和输入焦点。管理员窗口、安全桌面、密码框、部分游戏和特殊控件可能拒绝输入。
- 回执表示系统接收了按键，仍应核对实际输入结果。
- Windows 卸载会保留本地配对文件，macOS 的配对信息位于 `~/Library/Application Support/novmic-lite/`。需要撤销信任时，退出程序后移走 `pairing.txt` 并重新配对。
- Android 包名为 `com.novamic.lite`，升级旧版时请保留应用数据。
- Windows 安装包未做 Authenticode 签名。macOS 包为 ad-hoc 签名，未使用 Developer ID，也未公证，首次打开时系统可能要求手动允许。

## 使用许可

© 2026 9hao.maker（GitHub @starxxy）。个人非商业免费，商用须事先取得书面授权。分享、修改和二次创作须保留署名、来源及许可，并注明修改。

第三方组件及其许可继续适用。完整条款见 [LICENSE.txt](LICENSE.txt)。
