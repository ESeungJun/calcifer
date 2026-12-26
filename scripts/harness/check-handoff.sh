#!/bin/bash
# 자동으로 넘기는 설정(auto_handoff)이 정한 파일에만 나오는지 본다(docs/RULES.md 24, 설계서 S9, 이슈 481).
# 이 값이 켜지면 대화와 폴더의 파일이 묻지 않고 다른 회사로 간다. 휴대폰·메신저·팀 설정처럼 다른 길로 바뀌면 안 된다.
# 저장소 루트에서: bash scripts/harness/check-handoff.sh [저장소 루트]
cd "${1:-.}" || exit 2
allow='^(crates/calcifer-core/src/run/handoff\.rs|crates/calcifer-core/tests/handoff\.rs|src-tauri/src/commands\.rs|ui/src/app\.ts|ui/src/lib/Settings\.svelte|ui/src/App\.test\.ts)$'
found=$(find crates src-tauri ui/src -type d \( -name target -o -name node_modules -o -name gen \) -prune -o -type f \( -name '*.rs' -o -name '*.ts' -o -name '*.svelte' -o -name '*.html' -o -name '*.js' \) -print0 | xargs -0 grep -l 'auto_handoff')
bad=$(printf '%s\n' "$found" | grep -vE "$allow" | grep .)
if [ -n "$bad" ]; then
  echo "[check-handoff] 자동으로 넘기는 설정(auto_handoff)이 정한 곳 밖에 있어요:"
  printf '%s\n' "$bad" | sed 's/^/  /'
  echo "Fix: 이 설정은 사용자가 설정 화면에서만 바꿔요. 읽기는 crates/calcifer-core/src/run/handoff.rs 의 함수를 쓰고, 꼭 새 자리가 필요하면 docs/설계서.md 의 S9 를 먼저 고친 뒤 이 파일의 allow 에 더해요."
  exit 1
fi
if ! printf '%s\n' "$found" | grep -q 'run/handoff\.rs$'; then
  echo "[check-handoff] run/handoff.rs 에서 auto_handoff 를 찾지 못했어요."
  echo "Fix: 설정 이름이나 파일을 옮겼으면 이 검사의 이름과 allow 도 함께 고쳐요."
  exit 1
fi
echo "[check-handoff] 자동으로 넘기는 설정은 정한 파일에만 있어요"
