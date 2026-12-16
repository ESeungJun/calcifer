#!/bin/bash
# check-i18n 시험(이슈 246). 저장소 루트에서: bash scripts/harness/tests/check-i18n.test.sh
# 작업 폴더는 이 폴더 안 .work (임시 폴더를 쓰지 않는다). svelte 를 찾게 저장소의 node_modules 를 쓴다.
here="$(cd "$(dirname "$0")" && pwd)"; repo="$(cd "$here/../../.." && pwd)"; ck="$(dirname "$here")/check-i18n.mjs"
work="$here/.work/ci-$$"; rm -rf "$work"; mkdir -p "$work"
trap 'rm -rf "$work"' EXIT
# harness 작업처럼 의존성을 설치하지 않은 곳에서는 건너뛴다(rust 작업이 설치 뒤 따로 돌림)
[ -d "$repo/node_modules/svelte" ] || { echo "check-i18n 시험: svelte 가 없어 건너뛰어요(pnpm install 뒤 다시)"; exit 0; }
pass=0; fail=0
check() { if eval "$2"; then pass=$((pass+1)); else fail=$((fail+1)); echo "실패: $1"; fi; }
run() { (cd "$work" && NODE_PATH="$repo/node_modules" node "$ck" src allow.txt 2>&1); }
put() { mkdir -p "$work/$(dirname "$1")"; printf '%s' "$2" > "$work/$1"; }
reset() { rm -rf "$work/src" "$work/allow.txt"; mkdir -p "$work/src/i18n/en"; ln -sfn "$repo/node_modules" "$work/node_modules"; }
dict() { put src/i18n/en/a.ts "export default { $1 };"; }

reset; dict ''; put src/A.svelte '<p>안녕하세요</p>'
out=$(run)
check "감싸지 않은 화면 글을 잡음" '! run >/dev/null'
check "파일:줄을 알려 줌" 'printf "%s" "$out" | grep -q "src/A.svelte:1:"'

reset; dict '"안녕하세요": "Hello"'; put src/A.svelte '<script lang="ts">import { t } from "./i18n/index.svelte";</script>
<p>{t("안녕하세요")}</p>'
check "t 로 감싸고 사전에 있으면 통과" 'run >/dev/null'

reset; dict ''; put src/A.svelte '<script lang="ts">import { t } from "./i18n/index.svelte";</script>
<p>{t("안녕하세요")}</p>'
check "사전에 없는 문장을 잡음" 'run | grep -q "영어 사전에 없는"'

reset; dict '"쓰지 않음": "Unused"'; put src/A.svelte '<p>hi</p>'
check "쓰지 않는 사전 문장을 잡음" 'run | grep -q "쓰지 않는 사전"'

reset; dict ''; put src/b.ts '// 주석의 한국어는 괜찮아요
/* 여러 줄
   주석 */
export const x = 1;'
check "주석은 보지 않음" 'run >/dev/null'

reset; dict ''; put src/b.ts 'export const m = `파일 ${n}개`;'
check ".ts 템플릿 문자열을 잡음" '! run >/dev/null'

reset; dict ''; put src/b.ts 'declare const t: (s: string) => string; const n = 1;
export const m = t(`파일 ${n}개`);'
check "t 안의 템플릿 문자열을 잡음" 'run | grep -q "t 안에서는"'

reset; dict ''; put src/b.ts 'export const stage = "구현"; // i18n-ok: 엔진 값과 비교'
check "i18n-ok 표시는 건너뜀" 'run >/dev/null'

reset; dict ''; put src/A.svelte '<p title="설명">x</p>'
check "속성 값의 한국어를 잡음" '! run >/dev/null'

reset; dict ''; put src/A.svelte '<p>안녕</p>'; printf 'src/A.svelte  # 기준선\n' > "$work/allow.txt"
check "예외 파일은 건너뜀" 'run >/dev/null'

reset; put src/i18n/en/a.ts 'export default { "가": "A" };'; put src/i18n/en/b.ts 'export default { "가": "B" };'
put src/A.svelte '<script lang="ts">import { t } from "./i18n/index.svelte";</script>{t("가")}'
check "같은 문장을 다르게 번역하면 잡음" 'run | grep -q "다르게 번역"'

reset; dict ''; put src/b.ts 'declare const t: (s: string) => string; declare const x: boolean;
export const m = t(x ? "가나다" : "라마바");'
check "t 첫 칸이 식이면 안의 한국어를 잡음" '! run >/dev/null'

reset; dict ''; put src/b.ts 'declare const t: (s: string) => string; declare const y: string;
export const m = t("사아자 " + y);'
check "t 첫 칸을 이어 붙이면 잡음" '! run >/dev/null'

reset; dict ''; put src/b.ts 'export const stage = "구현"; // i18n-ok: 엔진 값과 비교
export const shown = "보이는 글";'
check "코드 줄 끝의 i18n-ok 는 다음 줄을 면제하지 않음" '! run >/dev/null'

reset; dict ''; put src/b.ts '// i18n-ok: 엔진 값과 비교
export const stage = "구현";'
check "주석만 있는 윗줄의 i18n-ok 는 면제함" 'run >/dev/null'

reset; dict ''; put src/A.test.ts 'it("한국어", () => {});'
check "시험 파일은 보지 않음" 'run >/dev/null'

echo "check-i18n 시험: 통과 $pass · 실패 $fail"
[ "$fail" -eq 0 ]
