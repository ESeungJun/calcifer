#!/bin/bash
# check-handoff.sh 시험(docs/RULES.md 24번). 저장소 루트에서: bash scripts/harness/tests/check-handoff.test.sh
here="$(cd "$(dirname "$0")" && pwd)"; ch="$(dirname "$here")/check-handoff.sh"
work="$here/.work/ch-$$"; rm -rf "$work"; mkdir -p "$work/crates/calcifer-core/src/run" "$work/src-tauri/src" "$work/ui/src/lib"
trap 'rm -rf "$work"' EXIT
pass=0; fail=0
check() { if eval "$2"; then pass=$((pass+1)); else fail=$((fail+1)); echo "실패: $1"; fi; }
run() { bash "$ch" "$work" 2>&1; }

echo 'pref("auto_handoff")' > "$work/crates/calcifer-core/src/run/handoff.rs"
echo 'pref("check_ai")' > "$work/crates/calcifer-core/src/run/check.rs"
echo 'auto_handoff?: string' > "$work/ui/src/app.ts"
check "정한 파일에만 있으면 통과" 'run >/dev/null'
echo 'set("auto_handoff")' > "$work/crates/calcifer-core/src/messenger.rs"
check "메신저 코드에서 쓰면 실패" '! run >/dev/null'
check "어느 파일인지와 고치는 방법을 알림" 'run | grep -q "messenger.rs" && run | grep -q "Fix:"'
rm "$work/crates/calcifer-core/src/messenger.rs"
echo 'auto_handoff' > "$work/ui/src/lib/Other.svelte"
check "정한 곳 밖의 화면에서 쓰면 실패" '! run >/dev/null'
rm "$work/ui/src/lib/Other.svelte"
echo '// 비었음' > "$work/crates/calcifer-core/src/run/handoff.rs"
check "이름이 바뀌어 아무것도 못 찾으면 실패" '! run >/dev/null'

echo 'pref("auto_handoff")' > "$work/crates/calcifer-core/src/run/handoff.rs"
check "되돌리면 다시 통과" 'run >/dev/null'
echo 'set("check_ai")' > "$work/crates/calcifer-core/src/messenger.rs"
check "점검할 AI 를 메신저 코드에서 쓰면 실패" '! run >/dev/null && run | grep -q "S10"'
rm "$work/crates/calcifer-core/src/messenger.rs"
echo 'pref("check_ai")' >> "$work/crates/calcifer-core/src/run/handoff.rs"
check "두 설정의 읽는 자리를 섞으면 실패" '! run >/dev/null'

echo "check-handoff 시험: 통과 $pass, 실패 $fail"
[ "$fail" -eq 0 ]
