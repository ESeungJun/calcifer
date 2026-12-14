#!/bin/bash
# check-security.sh 시험(docs/RULES.md 9·12번, 설계서 S6·「신뢰 경계」). 저장소 루트에서: bash scripts/harness/tests/check-security.test.sh
# 작업 폴더는 이 폴더 안 .work (임시 폴더를 쓰지 않는다)
here="$(cd "$(dirname "$0")" && pwd)"; cs="$(dirname "$here")/check-security.sh"
work="$here/.work/cs-$$"; rm -rf "$work"; mkdir -p "$work"
trap 'rm -rf "$work"' EXIT
pass=0; fail=0
check() { if eval "$2"; then pass=$((pass+1)); else fail=$((fail+1)); echo "실패: $1"; fi; }
run() { (cd "$work" && bash "$cs" 2>&1); }
put() { mkdir -p "$work/$(dirname "$1")"; printf '%b' "$2" > "$work/$1"; }
reset() {
  rm -rf "$work"; mkdir -p "$work"
  put src-tauri/tauri.conf.json '{"app":{"security":{"csp":"default-src '"'"'self'"'"'; object-src '"'"'none'"'"'"}}}\n'
  put src-tauri/capabilities/default.json '{"permissions":["core:event:default","core:window:default"]}\n'
  put ui/src/App.svelte '<p>{text}</p>\n'
}

reset
check "깨끗하면 통과" 'run >/dev/null'

reset; put ui/src/Chat.svelte '<div>{@html answer}</div>\n'
check "Markdown.svelte 밖의 {@html} 을 잡음(S6)" '! run >/dev/null'
check "파일:줄을 알려 줌" 'run | grep -q "ui/src/Chat.svelte:1"'

reset; put ui/src/Markdown.svelte '<div>{@html html}</div>\n'
check "Markdown.svelte 의 {@html} 은 허용(S6)" 'run >/dev/null'

reset; put ui/src/x.ts 'el.innerHTML = answer;\n'
check "innerHTML 대입을 잡음(S6)" '! run >/dev/null'

reset; put src-tauri/tauri.conf.json '{"app":{"security":{"csp":"default-src '"'"'self'"'"'; script-src '"'"'self'"'"' '"'"'unsafe-eval'"'"'"}}}\n'
check "CSP 의 unsafe-eval 을 잡음" '! run >/dev/null'

reset; put src-tauri/tauri.conf.json '{"app":{"security":{"csp":"default-src '"'"'self'"'"' https://cdn.example"}}}\n'
check "CSP 의 바깥 주소를 잡음" '! run >/dev/null'

reset; put src-tauri/tauri.conf.json '{"app":{"security":{"csp":null}}}\n'
check "CSP 를 끄면 잡음" '! run >/dev/null'

reset; put src-tauri/capabilities/default.json '{"permissions":["core:event:default","shell:allow-execute"]}\n'
check "허용 목록 밖 권한을 잡음" '! run >/dev/null'

reset; put src-tauri/capabilities/remote.json '{"remote":{"urls":["https://x"]},"permissions":["core:event:default"]}\n'
check "remote 권한을 잡음" '! run >/dev/null'

reset; put src-tauri/capabilities/default.json '{"permissions":["core:default"]}\n'
check "core:default 를 잡음(메뉴 막대·앱 메뉴 명령까지 열림, #155)" '! run >/dev/null'

reset; put src-tauri/capabilities/default.json '{"permissions":["core:event:default","core:tray:default"]}\n'
check "core:tray 를 잡음(#155)" '! run >/dev/null'

echo "check-security 시험: 통과 $pass, 실패 $fail"
[ "$fail" -eq 0 ]
