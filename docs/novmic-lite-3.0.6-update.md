# novmic Lite 3.0.6 更新说明

## 问题

电脑切换无线网络后，手机仍只重试配对时保存的旧 IP。扫码返回时，Flutter 还没有恢复到前台，配对流程会把生命周期竞态误判成连接失败。

## 修复

- 电脑端在 UDP 9757 提供带配对码证明的局域网发现响应。
- 手机端在连接失败、网络恢复或地址变化时主动发现电脑，并在 WebSocket 双向认证成功后保存新地址。
- Android 通过 MethodChannel 把本地 Wi-Fi/以太网变化通知 Dart，并在没有本地 IPv4 时暂停拨号。
- 扫码配对等待 Flutter 恢复到前台，复用已验证的连接，区分二维码无效与连接失败。
- 保留异常断联后的 1、2、4、8、16、30 秒退避重连。

## 验证

- Flutter analyze 通过，Flutter 测试 38 项全部通过。
- Windows Rust 测试 17 项全部通过，Clippy 通过。
- macOS Rust 测试 16 项全部通过，Clippy 和两个 Apple 目标的交叉编译检查通过。
- Android 11 x86_64 模拟器完成扫码配对、Wi-Fi 断开恢复、电脑服务重启和无响应心跳超时重连验证。
- UDP 发现联测确认错误配对码不会获得有效响应。

## 未验证项

本次在 Windows 主机上完成 Android、Windows 和 macOS Rust 目标验证。macOS DMG 需要在 macOS 主机上执行 `BUILD.md` 中的构建命令，未在本机生成 DMG。

（由 Codex 于 2026-12-21 自动提交）
