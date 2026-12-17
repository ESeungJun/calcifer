#!/usr/bin/env bash
# 앱 조작 도우미(이슈 297)를 Calcifer.app 안 Contents/Helpers 에 넣는다.
# 쓰는 법: desktop-helper.sh <Calcifer.app> [버전]   (도우미 실행 파일은 target/release/calcifer-desktop)
set -euo pipefail
cd "$(dirname "$0")/../.."
APP=${1:?Calcifer.app 경로를 주세요}
VERSION=${2:-$(node -p 'require("./package.json").version')}
EXE=target/release/calcifer-desktop
[ -f "$EXE" ] || cargo build --release --locked -p calcifer-desktop
HELPER="$APP/Contents/Helpers/Calcifer Desktop.app"
rm -rf "$HELPER"
mkdir -p "$HELPER/Contents/MacOS" "$HELPER/Contents/Resources"
cp "$EXE" "$HELPER/Contents/MacOS/calcifer-desktop"
cp src-tauri/icons/icon.icns "$HELPER/Contents/Resources/icon.icns"
sed "s/__VERSION__/$VERSION/g" packaging/desktop-helper/Info.plist > "$HELPER/Contents/Info.plist"
plutil -lint "$HELPER/Contents/Info.plist" >/dev/null
echo "도우미를 넣었어요: $HELPER"
