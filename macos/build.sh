#!/bin/bash
# Copyright © 2026 9hao.maker. See LICENSE.txt.
# 在 Mac 上原生构建 novmic Lite 3.0.0，分别生成 arm64 与 x86_64 两个 DMG。
# 用法：macos/build.sh <已签名的 novmic-Lite-android-v3.0.0.apk> <输出目录>
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MAC="$ROOT/macos"
APK="${1:?用法：build.sh <novmic-Lite-android-v3.0.0.apk> <输出目录>}"
OUT="${2:?用法：build.sh <novmic-Lite-android-v3.0.0.apk> <输出目录>}"
APK_NAME="novmic-Lite-android-v3.0.0.apk"
APK_SHA="c5ac97125e399c3780e0867fda6296f60c4ab162557f2c091a23a10654426d71"
BUNDLE_ID="com.novamic.lite.mac"
MIN_OS="13.0"
ARCHES=(arm64 x86_64)

for tool in clang lipo codesign hdiutil shasum cargo rustc; do
  command -v "$tool" >/dev/null || { echo "缺少构建工具：$tool" >&2; exit 1; }
done
rustup target list --installed | grep -qx aarch64-apple-darwin || { echo "缺少 aarch64-apple-darwin 目标" >&2; exit 1; }
rustup target list --installed | grep -qx x86_64-apple-darwin || { echo "缺少 x86_64-apple-darwin 目标" >&2; exit 1; }

have="$(shasum -a 256 "$APK" | awk '{print $1}')"
[ "$have" = "$APK_SHA" ] || { echo "APK 校验值不符：$have" >&2; exit 1; }

export MACOSX_DEPLOYMENT_TARGET="$MIN_OS"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
build="$OUT/.build"
rm -rf "$build"
mkdir -p "$build"

cd "$MAC"
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release --target aarch64-apple-darwin --target x86_64-apple-darwin

link_arch() {
  local arch="$1" target lib
  case "$arch" in
    arm64) target="arm64-apple-macos$MIN_OS"; lib="$MAC/target/aarch64-apple-darwin/release/libnovmic_core.a" ;;
    x86_64) target="x86_64-apple-macos$MIN_OS"; lib="$MAC/target/x86_64-apple-darwin/release/libnovmic_core.a" ;;
  esac
  for unit in App Input; do
    clang -target "$target" -fobjc-arc -O2 -Wall -Wextra -Wno-unused-parameter \
      -Wno-deprecated-declarations -mmacosx-version-min="$MIN_OS" \
      -c "$MAC/$unit.m" -o "$build/$unit-$arch.o"
  done
  clang -target "$target" -mmacosx-version-min="$MIN_OS" -Wl,-dead_strip \
    -o "$build/NovmicLite-$arch" "$build/App-$arch.o" "$build/Input-$arch.o" "$lib" \
    -framework AppKit -framework Foundation -framework CoreFoundation \
    -framework ServiceManagement -framework CoreGraphics -framework ApplicationServices \
    -framework Security -lobjc -lSystem -liconv -lresolv
}

for arch in "${ARCHES[@]}"; do
  link_arch "$arch"
  stage="$OUT/.stage-$arch"
  app="$stage/novmic Lite.app"
  dmg="$OUT/novmic-Lite-macOS-$arch-v3.0.0.dmg"
  rm -rf "$stage"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  cp "$MAC/Info.plist" "$app/Contents/Info.plist"
  cp "$build/NovmicLite-$arch" "$app/Contents/MacOS/NovmicLite"
  cp "$MAC/AppIcon.icns" "$app/Contents/Resources/AppIcon.icns"
  cp "$MAC/THIRD-PARTY.txt" "$app/Contents/Resources/THIRD-PARTY.txt"
  cp "$ROOT/LICENSE.txt" "$app/Contents/Resources/LICENSE.txt"
  cp "$APK" "$app/Contents/Resources/$APK_NAME"
  codesign --force --sign - --identifier "$BUNDLE_ID" \
    --requirements "=designated => identifier \"$BUNDLE_ID\"" \
    --options runtime "$app"
  codesign --verify --deep --strict --verbose=2 "$app"
  file "$app/Contents/MacOS/NovmicLite"
  test "$(shasum -a 256 "$app/Contents/Resources/$APK_NAME" | awk '{print $1}')" = "$APK_SHA"
  ln -s /Applications "$stage/Applications"
  rm -f "$dmg"
  hdiutil create -volname "novmic Lite" -srcfolder "$stage" -ov -format UDZO "$dmg" >/dev/null
  hdiutil verify "$dmg" | tail -1
  shasum -a 256 "$dmg"
  stat -f '%z %N' "$dmg"
  rm -rf "$stage"
done
rm -rf "$build"
echo "构建完成：$OUT"
