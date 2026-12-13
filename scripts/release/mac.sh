#!/bin/bash
# 맥 릴리스 빌드(#39): PyInstaller → Developer ID 서명(강화 런타임·타임스탬프) → 공증·staple → dmg.
#
# 필요한 환경 변수
#   SIGN_IDENTITY   서명 인증서 이름(예: "Developer ID Application: … (TEAMID)")
#   공증(셋 다 있으면 공증한다. 없으면 SKIP_NOTARIZE=1 로 서명까지만)
#     NOTARY_KEY      App Store Connect API 키 파일(.p8) 경로
#     NOTARY_KEY_ID   키 ID
#     NOTARY_ISSUER   발급자 ID
#   ARCH_NAME       dmg 이름에 붙일 이름(apple-silicon / intel). 없으면 이 맥의 칩으로 정한다
#
# 결과: dist/Moru.app, dist/Moru-mac-<ARCH_NAME>.dmg
# 파일 이름에 버전을 넣지 않는다: README 의 releases/latest/download/<파일> 링크가 늘 최신을 가리키게(#56)
set -euo pipefail
cd "$(dirname "$0")/../.."
PY=${PYTHON:-python}
VERSION=$("$PY" -c 'import version; print(version.VERSION)')
: "${SIGN_IDENTITY:?SIGN_IDENTITY 가 없어요}"
if [ -z "${ARCH_NAME:-}" ]; then
  [ "$(uname -m)" = arm64 ] && ARCH_NAME=apple-silicon || ARCH_NAME=intel
fi
ENT=packaging/entitlements.plist
APP=dist/Moru.app
DMG="dist/Moru-mac-$ARCH_NAME.dmg"

echo "== 빌드 Moru $VERSION ($ARCH_NAME)"
rm -rf build dist
"$PY" -m PyInstaller --noconfirm --windowed --name Moru --icon assets/Moru.icns --add-data "assets:assets" \
  --osx-bundle-identifier io.github.eseungjun.moru moru.pyw
plutil -replace CFBundleShortVersionString -string "$VERSION" "$APP/Contents/Info.plist"
plutil -replace CFBundleVersion -string "$VERSION" "$APP/Contents/Info.plist"
plutil -replace NSHumanReadableCopyright -string "Moru $VERSION" "$APP/Contents/Info.plist"

sign() { codesign --force --options runtime --timestamp --entitlements "$ENT" --sign "$SIGN_IDENTITY" "$@"; }

echo "== 서명(안쪽부터)"
# 1) 안쪽 실행 파일·라이브러리(Mach-O)를 깊은 것부터 2) .framework 묶음 3) 앱
while IFS= read -r f; do
  if file -b "$f" | grep -q '^Mach-O'; then sign "$f"; fi
done < <(find "$APP/Contents" -type f ! -path "$APP/Contents/MacOS/Moru" | awk '{ print gsub("/","/"), $0 }' | sort -rn | cut -d' ' -f2-)
while IFS= read -r fw; do sign "$fw"; done < <(find "$APP/Contents" -type d -name '*.framework' | awk '{ print gsub("/","/"), $0 }' | sort -rn | cut -d' ' -f2-)
sign "$APP"
codesign --verify --deep --strict --verbose=2 "$APP"

echo "== 실행 확인(--smoke)"
QT_QPA_PLATFORM=offscreen "$APP/Contents/MacOS/Moru" --smoke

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
  ditto -c -k --keepParent "$APP" dist/Moru-notarize.zip
  notarize dist/Moru-notarize.zip
  rm -f dist/Moru-notarize.zip
  xcrun stapler staple "$APP"
fi

echo "== dmg"
stage=$(mktemp -d "${RUNNER_TEMP:-dist}/dmg.XXXXXX")
cp -R "$APP" "$stage/"
ln -s /Applications "$stage/Applications"
hdiutil create -volname "Moru $VERSION" -srcfolder "$stage" -ov -format UDZO "$DMG" >/dev/null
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
