#!/bin/bash
# 맥 릴리스 빌드(#39, 2.0 #108): Tauri 빌드 → Developer ID 서명(강화 런타임·타임스탬프) → 앱 공증·staple → dmg 서명·공증·staple.
#
# 쓰는 법: mac.sh [build|sign]  (없으면 둘 다)
#   build  서명 없이 dist/Calcifer.app 까지. 서명 비밀값이 필요 없다
#   sign   dist/Calcifer.app 을 서명·공증하고 dmg 를 만든다
#   CI 는 두 단계로 나눠 부른다: 빌드 중에는 npm·cargo 의존성 코드(build.rs 등)가 돌므로
#   서명 인증서·공증 키를 그 환경에 두지 않는다(#108 보안 리뷰).
#
# 필요한 환경 변수
#   SIGN_IDENTITY   서명 인증서 이름(예: "Developer ID Application: … (TEAMID)")
#   공증(셋 다 있으면 공증한다. 없으면 SKIP_NOTARIZE=1 로 서명까지만)
#     NOTARY_KEY      App Store Connect API 키 파일(.p8) 경로
#     NOTARY_KEY_ID   키 ID
#     NOTARY_ISSUER   발급자 ID
#   ARCH_NAME       dmg 이름에 붙일 이름(apple-silicon / intel). 없으면 이 맥의 칩으로 정한다
#
# 결과: dist/Calcifer.app, dist/Calcifer-mac-<ARCH_NAME>.dmg
# 파일 이름에 버전을 넣지 않는다: README 의 releases/latest/download/<파일> 링크와 1.x 의 새 버전 알림이
# 이름 끝(-mac-apple-silicon.dmg 등)만 보고 찾는다(#56).
# 서명은 Tauri 에 맡기지 않고 여기서 한다: 1.x 와 같은 순서로 dmg 까지 공증하고, 로컬과 CI 가 같은 길을 쓴다.
set -euo pipefail
cd "$(dirname "$0")/../.."
MODE=${1:-all}
case "$MODE" in build|sign|all) ;; *) echo "쓰는 법: mac.sh [build|sign]"; exit 2 ;; esac
VERSION=$(node -p 'require("./package.json").version')
if [ -z "${ARCH_NAME:-}" ]; then
  [ "$(uname -m)" = arm64 ] && ARCH_NAME=apple-silicon || ARCH_NAME=intel
fi
ENT=packaging/entitlements.plist
APP=dist/Calcifer.app
DMG="dist/Calcifer-mac-$ARCH_NAME.dmg"

if [ "$MODE" != sign ]; then
  echo "== 빌드 Calcifer $VERSION ($ARCH_NAME)"
  rm -rf dist && mkdir -p dist
  pnpm tauri build --bundles app --no-sign --ci -- --locked
  cp -R target/release/bundle/macos/Calcifer.app "$APP"
  echo "== 앱 조작 도우미(이슈 297)"
  cargo build --release --locked -p calcifer-desktop
  bash scripts/release/desktop-helper.sh "$APP" "$VERSION"
fi
[ "$MODE" = build ] && { echo "빌드 끝: $APP"; exit 0; }

[ -d "$APP" ] || { echo "$APP 이 없어요. 먼저 mac.sh build"; exit 1; }
: "${SIGN_IDENTITY:?SIGN_IDENTITY 가 없어요}"
got=$(plutil -extract CFBundleShortVersionString raw "$APP/Contents/Info.plist")
[ "$got" = "$VERSION" ] || { echo "앱 버전($got)이 package.json($VERSION)과 달라요"; exit 1; }

sign() { codesign --force --options runtime --timestamp --entitlements "$ENT" --sign "$SIGN_IDENTITY" "$@"; }
HELPER="$APP/Contents/Helpers/Calcifer Desktop.app"
HELPER_ENT=packaging/desktop-helper/entitlements.plist
[ -d "$HELPER" ] || { echo "앱 조작 도우미가 없어요: $HELPER (mac.sh build 로 만들어요)"; exit 1; }
sign_helper() { codesign --force --options runtime --timestamp --entitlements "$HELPER_ENT" --sign "$SIGN_IDENTITY" "$@"; }

echo "== 서명(안쪽부터)"
# 안쪽 실행 파일·라이브러리(Mach-O)를 깊은 것부터, 그다음 앱. Tauri 앱은 보통 본체 하나뿐이다
while IFS= read -r f; do
  if file -b "$f" | grep -q '^Mach-O'; then sign "$f"; fi
done < <(find "$APP/Contents" -type f ! -path "$APP/Contents/MacOS/calcifer-app" ! -path "$HELPER/*" | awk '{ print gsub("/","/"), $0 }' | sort -rn | cut -d' ' -f2-)
# 도우미는 자기 권한 파일로 묶음째 서명한다(본체보다 먼저)
sign_helper "$HELPER/Contents/MacOS/calcifer-desktop"
sign_helper "$HELPER"
sign "$APP"
codesign --verify --deep --strict --verbose=2 "$APP"

notarize() {  # $1: 올릴 파일(zip·dmg)
  local out
  out=$(xcrun notarytool submit "$1" --key "$NOTARY_KEY" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER" \
        --wait --output-format json)
  echo "$out"
  if ! printf '%s' "$out" | grep -q '"status" *: *"Accepted"'; then
    id=$(printf '%s' "$out" | sed -n 's/.*"id" *: *"\([^"]*\)".*/\1/p' | head -1)
    [ -n "$id" ] && xcrun notarytool log "$id" --key "$NOTARY_KEY" --key-id "$NOTARY_KEY_ID" --issuer "$NOTARY_ISSUER" || true
    echo "공증이 받아들여지지 않았어요"; return 1
  fi
}

if [ "${SKIP_NOTARIZE:-}" != 1 ]; then
  : "${NOTARY_KEY:?NOTARY_KEY 가 없어요(공증 없이 하려면 SKIP_NOTARIZE=1)}" "${NOTARY_KEY_ID:?}" "${NOTARY_ISSUER:?}"
  echo "== 앱 공증"
  ditto -c -k --keepParent "$APP" dist/Calcifer-notarize.zip
  notarize dist/Calcifer-notarize.zip
  rm -f dist/Calcifer-notarize.zip
  xcrun stapler staple "$APP"
fi

echo "== dmg"
stage=$(mktemp -d "${RUNNER_TEMP:-dist}/dmg.XXXXXX")
cp -R "$APP" "$stage/"
ln -s /Applications "$stage/Applications"
hdiutil create -volname "Calcifer $VERSION" -srcfolder "$stage" -ov -format UDZO "$DMG" >/dev/null
rm -rf "$stage"
codesign --force --timestamp --sign "$SIGN_IDENTITY" "$DMG"
if [ "${SKIP_NOTARIZE:-}" != 1 ]; then
  echo "== dmg 공증"
  notarize "$DMG"
  xcrun stapler staple "$DMG"
  xcrun stapler validate "$APP"
  spctl --assess --type execute -vv "$APP"
  spctl --assess --type open --context context:primary-signature -vv "$DMG"
fi
echo "완료: $DMG"
