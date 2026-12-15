#!/bin/bash
# check-deps.sh 시험(docs/RULES.md 13번). 저장소 루트에서: bash scripts/harness/tests/check-deps.test.sh
# 진짜 cargo-deny 대신 가짜를 PATH 앞에 두고, 점검 결과에 따라 통과·실패가 갈리는지 본다.
# 작업 폴더는 이 폴더 안 .work (임시 폴더를 쓰지 않는다)
here="$(cd "$(dirname "$0")" && pwd)"; cd_="$(dirname "$here")/check-deps.sh"
work="$here/.work/cd-$$"; rm -rf "$work"; mkdir -p "$work/bin"
trap 'rm -rf "$work"' EXIT
pass=0; fail=0
check() { if eval "$2"; then pass=$((pass+1)); else fail=$((fail+1)); echo "실패: $1"; fi; }
# 가짜 cargo: `cargo deny ...` 를 받으면 FAKE_DENY 값대로 끝난다
fake() {
  printf '#!/bin/bash\n[ "$1" = deny ] && { echo "error[vulnerability]: 가짜"; exit "$FAKE_DENY"; }\nexit 0\n' > "$work/bin/cargo"
  printf '#!/bin/bash\nexit 0\n' > "$work/bin/cargo-deny"
  chmod +x "$work/bin/cargo" "$work/bin/cargo-deny"
}
run() { (PATH="$work/bin:/usr/bin:/bin" bash "$cd_" 2>&1); }

fake
check "점검이 통과하면 통과" 'FAKE_DENY=0 run >/dev/null'
check "점검에 걸리면 실패" '! FAKE_DENY=1 run >/dev/null'
check "걸리면 고치는 방법을 알려 줌" 'FAKE_DENY=1 run | grep -q "Fix:"'

rm -f "$work/bin/cargo-deny"
check "cargo-deny 가 없으면 설치 방법을 알리고 실패" '! run >/dev/null && run | grep -q "cargo install cargo-deny"'

echo "check-deps 시험: 통과 $pass, 실패 $fail"
[ "$fail" -eq 0 ]
