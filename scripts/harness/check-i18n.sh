#!/bin/bash
# 화면 글 번역 검사(이슈 246, docs/RULES.md). 저장소 루트에서: bash scripts/harness/check-i18n.sh [ui/src 폴더] [예외 파일]
# 감싸지 않은 한국어, 영어 사전에 없는 문장, 쓰지 않는 사전 문장을 찾는다. 자세한 규칙은 check-i18n.mjs 맨 위.
here="$(cd "$(dirname "$0")" && pwd)"
exec node "$here/check-i18n.mjs" "${1:-ui/src}" "${2:-scripts/harness/i18n.allow}"
