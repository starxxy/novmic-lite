# novmic Lite 3.0.2 构建说明

每次功能、修复或行为调整后都要递增版本号。常规迭代使用补丁版本，Android 的 `versionName` 和 `versionCode` 同步递增，并更新服务端 APK 文件名、Windows 与 macOS 版本元数据、构建脚本、安装包文件名、许可版本和文档下载引用。

## Windows x64 构建环境

本次使用 PowerShell 7、Rust 1.99.0 的 x86_64-pc-windows-msvc 工具链、Visual Studio C++ 构建工具、Windows SDK 和带简体中文语言文件的 Inno Setup 6。Windows 程序使用 Rust 和 Win32，运行时不需要 Python、PyQt5、Flutter 或 WebView2。构建手机端另需 JDK 17、Flutter 3.24.5、Android SDK 34、Build Tools 34.0.0。将 cargo、flutter、apksigner、aapt2 加入 PATH。

## 手机端

进入 mobile。将 LITE_SIGNING_PROPERTIES 环境变量指向项目外的正式签名配置，使用 storeFile、storePassword、keyAlias 和 keyPassword 四个键。密钥与该配置均不进入交付包。升级已有安装需沿用原签名。手机应用 ID 保持 com.novamic.lite。

```powershell
flutter pub get
flutter analyze --no-pub
flutter test --no-pub -r expanded
flutter build apk --release --no-pub --target-platform 'android-arm64,android-x64'
```

APK 在 `mobile/build/app/outputs/flutter-apk/app-release.apk`。扫码组件使用 Maven Central 的 com.google.zxing:core:3.5.3，随源码提供 JAR，SHA256 为 `8d8064c1636fdaef7189dd9055c7d59950a8940a12f2293956446ec3c109fd82`。Gradle Wrapper 来自 Flutter SDK。Gradle、Inno Setup 许可证见 tools。Flutter 和 Android 依赖声明见 mobile/assets，Dart 依赖另由 Flutter 生成 NOTICES.Z。升级依赖时在 mobile/android 执行 `./gradlew.bat :app:runtimeNotices '-Ptarget-platform=android-arm64,android-x64'` 并复核 build/android-runtime.txt 所列组件和各自许可。

## Windows 电脑端

在 windows 目录执行，以加载 .cargo/config.toml 的静态 CRT 配置。Windows 与 macOS 共用根目录 `common/server.rs` 和 `common/delivery.rs`。开发时可单独运行 `cargo build --release --locked`，手机端下载功能要求 EXE 旁提供对应 APK。

```powershell
cargo test --locked --release
cargo clippy --locked --release --all-targets -- -D warnings
./build.ps1
```

打包脚本检查手机端签名证书、应用 ID、版本和架构，收集 Windows 依赖声明，生成 target 下的安装器与便携 ZIP。根目录 LICENSE.txt 与 mobile/assets/LICENSE.txt 应保持一致。更改版权声明时同步更新双端关于页、windows/build.rs、windows/Lite.iss、README 和许可文件，重新编译并检查最终资源。

## macOS 电脑端

在装有 Xcode Command Line Tools 的 Mac 上构建，需要 Rust、`aarch64-apple-darwin` 与 `x86_64-apple-darwin` 两个目标，以及 `clang`、`lipo`、`codesign`、`hdiutil`、`shasum`。macOS 程序使用 Rust 核心、Objective-C/AppKit 界面和 ApplicationServices 输入投送，运行时不需要 Python、PyQt5 或 WebView。

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
./macos/build.sh /path/to/novmic-Lite-android-v3.0.2.apk ./dist-macos
```

`build.sh` 会先运行 `cargo test --locked` 与 `cargo clippy --locked --all-targets -- -D warnings`，再分别编译 arm64 和 x86_64 可执行文件，使用固定 Designated Requirement `identifier "com.novamic.lite.mac"` 做 ad-hoc 签名，并生成：

- `novmic-Lite-macOS-arm64-v3.0.2.dmg`
- `novmic-Lite-macOS-x86_64-v3.0.2.dmg`

脚本会核对内置 APK 的 SHA256 必须为 `33b64b0654e9df1432d94aabe19923462c639cb0c793ce8c350336cf84892ac5`，并把 LICENSE 与 macOS 依赖声明放入应用包。当前没有 Apple Developer 签名证书，两个包均为 ad-hoc 签名、未公证；如要公开分发，应改用 Developer ID Application 签名并完成 notarization。

## 图标

artwork 保留历史品牌的 N 图案及透明前景。Windows 使用 windows/icon.ico，macOS 使用 macos/AppIcon.icns，Android 位图已随附。仅在更新图案时需要用带 Pillow 的 Python 运行 tools/mark.py 或重新生成各平台图标。替换旧时间戳的图标后应更新其修改时间或清理本项目的构建缓存，避免复用过期图标。
