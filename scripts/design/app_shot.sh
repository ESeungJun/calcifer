#!/bin/bash
# 2.0 앱 창 캡처(맥). 이 스크립트가 띄운 프로세스의 창만 찍고 그 프로세스만 닫는다.
# - 창은 이름이 아니라 프로세스 번호로 찾는다(사용자가 켜 둔 1.x Moru 를 잡지 않게, RULES.md 실수 기록).
# - 앱은 가짜 홈(.work/app-home)으로 띄워 실제 대화 기록을 읽거나 옮기지 않는다(보안 리뷰 #102).
#   시험 기록이 필요하면 .work/app-home/Library/Application Support/Calcifer/ 에 넣는다.
#   bash scripts/design/app_shot.sh <저장할 png> [앱 실행 파일]
#   실행 파일 기본값: target/debug/bundle/macos/Calcifer.app/Contents/MacOS/calcifer-app (pnpm tauri build --debug --bundles app)
set -u
out="${1:?사용법: app_shot.sh <저장할 png> [앱 실행 파일]}"
app="${2:-target/debug/bundle/macos/Calcifer.app/Contents/MacOS/calcifer-app}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
[ -x "$app" ] || { echo "앱이 없어요: $app (먼저 pnpm tauri build --debug --bundles app)"; exit 1; }
# 같은 앱(단일 실행)이 이미 켜져 있으면 새 프로세스는 그 창을 앞으로 부르고 끝나요. 사용자 창을 건드리지 않게 멈춰요.
if pgrep -f 'Calcifer\.app/Contents/MacOS/calcifer-app|target/(debug|release)/calcifer-app' >/dev/null; then
  echo "2.0 앱이 이미 켜져 있어요(pnpm tauri dev 포함). 닫고 다시 실행해 주세요."; exit 1
fi
fake="$root/.work/app-home"; mkdir -p "$fake/Library/Application Support"
HOME="$fake" "$app" >/dev/null 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null' EXIT
for _ in $(seq 1 30); do
  id=$(swift "$here/winid.swift" "$pid" 2>/dev/null | awk '$4 == "1" && $2 >= 400 && $3 >= 300 {print $1; exit}')
  [ -n "$id" ] && break
  sleep 0.5
done
[ -n "${id:-}" ] || { echo "창을 찾지 못했어요(프로세스 $pid)"; exit 1; }
sleep 1
mkdir -p "$(dirname "$out")"
screencapture -o -l "$id" "$out" && echo "저장: $out"
