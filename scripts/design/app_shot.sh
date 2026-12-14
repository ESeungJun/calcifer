#!/bin/bash
# 2.0 앱 창 캡처(맥). 이 스크립트가 띄운 프로세스의 창만 찍고 그 프로세스만 닫는다.
# 사용자가 켜 둔 같은 이름의 앱(예: 1.x Moru)을 잡지 않으려고 창을 이름이 아니라 프로세스 번호로 찾는다(RULES.md 실수 기록).
#   bash scripts/design/app_shot.sh <저장할 png> [앱 실행 파일]
#   실행 파일 기본값: target/debug/bundle/macos/Moru.app/Contents/MacOS/moru-app (pnpm tauri build --debug --bundles app)
set -u
out="$1"; app="${2:-target/debug/bundle/macos/Moru.app/Contents/MacOS/moru-app}"
here="$(cd "$(dirname "$0")" && pwd)"
[ -x "$app" ] || { echo "앱이 없어요: $app (먼저 pnpm tauri build --debug --bundles app)"; exit 1; }
"$app" >/dev/null 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null' EXIT
for _ in $(seq 1 30); do
  id=$(swift "$here/winid.swift" "$pid" 2>/dev/null | awk '$2 >= 400 && $3 >= 300 {print $1; exit}')
  [ -n "$id" ] && break
  sleep 0.5
done
[ -n "${id:-}" ] || { echo "창을 찾지 못했어요(프로세스 $pid)"; exit 1; }
sleep 1
mkdir -p "$(dirname "$out")"
screencapture -o -l "$id" "$out" && echo "저장: $out"
