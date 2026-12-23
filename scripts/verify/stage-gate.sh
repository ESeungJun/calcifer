#!/usr/bin/env bash
# 확인 단계 판정(이슈 310)을 임시 서명한 시험용 묶음으로 따라가 본다(맥만).
# 본체 자리의 실행 파일이 단계를 등록 → 중계가 그 단계 표로 붙음 → 등록을 놓음, 세 때의 답을 찍는다.
# 실제 앱은 건드리지 않는다: 허락 목록에 없는 번들 ID 로 불러 "판정을 지났는지"만 본다.
# 쓰는 법: scripts/verify/stage-gate.sh   (결과: 통과면 0)
# SIGN_IDENTITY 를 주면 그 인증서로 출시 빌드를 서명해, 본체인 척하는 프로그램이 막히는지도 본다(이슈 320):
#   SIGN_IDENTITY="Developer ID Application: …" scripts/verify/stage-gate.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
VERSION=$(node -p 'require("./package.json").version')
OUT=.work/verify/stage-gate
rm -rf "$OUT"; mkdir -p "$OUT"
SIGN_IDENTITY=${SIGN_IDENTITY:-}
if [ -n "$SIGN_IDENTITY" ]; then
  cargo build -q --release -p calcifer-desktop; BUILT=target/release/calcifer-desktop
else
  cargo build -q -p calcifer-desktop; BUILT=target/debug/calcifer-desktop
fi
cargo build -q -p calcifer-core --example stage_qa
APP="$PWD/$OUT/Calcifer.app"
HELPER="$APP/Contents/Helpers/Calcifer Desktop.app"
# 끝나면 묶음을 지운다. 아무 단계나 등록해 주는 시험용 본체가 정식 서명을 단 채 남으면, 다른 프로그램이 그것을 띄워
# 진짜 앱의 도우미에 등록할 수 있다. 서명하기 전에 걸어 중간에 멈춰도 지운다(결과 글 *.txt 는 남김)
cleanup() {
  pkill -f "$PWD/$OUT/" 2>/dev/null || true
  rm -rf "$APP" "$PWD/$OUT/copy" "$PWD/$OUT/alone"
}
trap cleanup EXIT
trap 'exit 130' INT TERM
mkdir -p "$APP/Contents/MacOS" "$HELPER/Contents/MacOS"
cp target/debug/examples/stage_qa "$APP/Contents/MacOS/calcifer-app"
cp "$BUILT" "$HELPER/Contents/MacOS/calcifer-desktop"
sed "s/__VERSION__/0.0.0/g" packaging/desktop-helper/Info.plist > "$HELPER/Contents/Info.plist"
if [ -n "$SIGN_IDENTITY" ]; then
  cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>io.github.eseungjun.calcifer</string>
<key>CFBundleExecutable</key><string>calcifer-app</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>
PLIST
  sign() { codesign --force --options runtime --timestamp=none --sign "$SIGN_IDENTITY" "$@"; }
  sign --entitlements packaging/desktop-helper/entitlements.plist "$HELPER"
  sign "$APP"
  codesign --verify --deep --strict "$APP"
else
  codesign -s - -f "$HELPER" >/dev/null 2>&1
fi
RELAY="$HELPER/Contents/MacOS/calcifer-desktop"
TOKEN=$(printf 'q%.0s' $(seq 1 64))
APPS='["com.example.nothing"]'
KEY='{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"desktop_key","arguments":{"app":"com.example.nothing","key":"enter"}}}'
ask() { echo "$KEY" | "$RELAY" --desktop-mcp "$APPS" "$@" 2>/dev/null || true; }

mkfifo "$OUT/hold"
"$APP/Contents/MacOS/calcifer-app" "$TOKEN" "$APPS" < "$OUT/hold" > "$OUT/main.txt" &
MAIN=$!
exec 3> "$OUT/hold"
for _ in $(seq 1 400); do grep -q . "$OUT/main.txt" 2>/dev/null && break; sleep 0.1; done
echo "본체 등록: $(head -1 "$OUT/main.txt")"
ask "$TOKEN" > "$OUT/1-registered.txt"
ask > "$OUT/2-no-token.txt"
ask "$(printf 'z%.0s' $(seq 1 64))" > "$OUT/3-other-token.txt"
echo done >&3; exec 3>&-; wait $MAIN
sleep 0.5
ask "$TOKEN" > "$OUT/4-released.txt"

GATE='계획을 확인받은 단계에서만'
fail=0
PASSED='허용한 앱이 아니에요' # 판정을 지난 뒤에야 나오는 답(시험용 앱은 허락 목록에 없음)
check() { # 이름 파일 판정을_지나야_하나
  if grep -q "$GATE" "$2"; then got=막힘; elif grep -q "$PASSED" "$2"; then got=지남; else got=답없음; fi
  [ "$got" = "$3" ] && echo "통과: $1 → $got" || { echo "실패: $1 → $got (기대 $3)"; cat "$2"; fail=1; }
}
grep -q '^registered' "$OUT/main.txt" || { echo "실패: 본체가 등록하지 못함"; fail=1; }
check "등록된 단계 표로 누르기" "$OUT/1-registered.txt" 지남
check "단계 표 없이 누르기" "$OUT/2-no-token.txt" 막힘
check "등록 안 된 표로 누르기" "$OUT/3-other-token.txt" 막힘
check "등록을 놓은 뒤 누르기" "$OUT/4-released.txt" 막힘

# 아래는 본체인 척하는 프로그램(이슈 320). 임시 서명 묶음은 경로만 보므로 서명한 묶음에서만 돌린다
[ -n "$SIGN_IDENTITY" ] || { echo "건너뜀: 본체인 척하기(SIGN_IDENTITY 없음)"; exit $fail; }
refused() { # 이름 결과_파일
  if grep -q '^registered' "$2"; then echo "실패: $1 → 등록됨"; fail=1
  elif grep -q '^error' "$2"; then echo "통과: $1 → 거절"
  else echo "실패: $1 → 답없음"; cat "$2"; fail=1; fi
}
# 1) 본체 폴더에 넣은 다른 실행 파일(임시 서명). 도우미는 이미 떠 있다
cp target/debug/examples/stage_qa "$APP/Contents/MacOS/other"
codesign -s - -f "$APP/Contents/MacOS/other" 2>/dev/null
"$APP/Contents/MacOS/other" "$TOKEN" "$APPS" < /dev/null > "$OUT/5-other.txt" || true
refused "본체 폴더의 다른 실행 파일" "$OUT/5-other.txt"
rm "$APP/Contents/MacOS/other"

# 2) 줄을 써 두고 본체 실행 파일로 exec
SERVER=$(pgrep -f "$RELAY --serve")
python3 -I scripts/verify/stage-exec.py "$HELPER" "$APP/Contents/MacOS/calcifer-app" "$TOKEN" "$SERVER" "$VERSION" > "$OUT/6-exec-main.txt" 2>&1 &
EXEC=$!
sleep 2.5
kill -0 $EXEC || { echo "실패: exec 한 프로그램이 살아 있지 않음"; cat "$OUT/6-exec-main.txt"; fail=1; }
ask "$TOKEN" > "$OUT/6-exec.txt"
kill $EXEC 2>/dev/null || true; wait $EXEC 2>/dev/null || true
check "등록 줄을 쓰고 본체로 exec" "$OUT/6-exec.txt" 막힘

# 3) 묶음을 복사해 본체 실행 파일만 바꿈: 안쪽 도우미가 뜨지 않는다(뜨기를 30초 기다린다)
mkdir -p "$OUT/copy"; cp -R "$APP" "$OUT/copy/Calcifer.app"
FAKE="$PWD/$OUT/copy/Calcifer.app"
cp target/debug/examples/stage_qa "$FAKE/Contents/MacOS/calcifer-app"
codesign -s - -f "$FAKE/Contents/MacOS/calcifer-app" 2>/dev/null || true
"$FAKE/Contents/MacOS/calcifer-app" "$TOKEN" "$APPS" < /dev/null > "$OUT/7-copy.txt" || true
refused "본체만 바꾼 복사본" "$OUT/7-copy.txt"

# 4) 도우미 실행 파일만 묶음 밖에서 띄움: 서명 전 출시 빌드는 이유를 남기고 끝나고, 서명한 것은 맥이 끝낼 수도 있다
mkdir -p "$OUT/alone"; cp "$RELAY" "$OUT/alone/calcifer-desktop"
alone() { # 이름 실행_파일 결과_파일
  if (echo "$KEY" | "$2" --desktop-mcp "$APPS" > "$3" 2>&1) 2>/dev/null; then
    echo "실패: $1 → 조작 서버로 돎"; cat "$3"; fail=1
  else echo "통과: $1 → 끝남 $(cat "$3")"; fi
}
alone "묶음 밖 도우미(출시 빌드)" "$BUILT" "$OUT/8-built.txt"
grep -q "Calcifer 앱 안에서만" "$OUT/8-built.txt" || { echo "실패: 이유가 없음"; fail=1; }
alone "묶음 밖 도우미(서명한 것)" "$OUT/alone/calcifer-desktop" "$OUT/9-signed.txt"
exit $fail
