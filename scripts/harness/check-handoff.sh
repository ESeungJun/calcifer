#!/bin/bash
# 대화와 폴더의 파일을 묻지 않고 다른 회사로 보내게 하는 설정이 정한 파일에만 나오는지 본다.
#   auto_handoff: 한도로 멈추면 자동으로 넘기기(docs/RULES.md 24, 설계서 S9, 이슈 481)
#   check_ai: 다른 AI 가 안전 점검하기(docs/RULES.md 25, 설계서 S10, 이슈 482)
# 휴대폰·메신저·팀 설정처럼 다른 길로 바뀌면 안 된다.
# 저장소 루트에서: bash scripts/harness/check-handoff.sh [저장소 루트]
cd "${1:-.}" || exit 2
bad_all=0
# only <설정 이름> <읽는 함수가 있는 파일> <설계서 규칙> [더 허용할 파일(정규식)]
only() {
  local name="$1" home="crates/calcifer-core/src/run/$2" rule="$3" more="${4:-}"
  local allow="^($home|crates/calcifer-core/tests/(handoff|cross_check)\\.rs|src-tauri/src/commands\\.rs|ui/src/app\\.ts|ui/src/lib/Settings\\.svelte|ui/src/App\\.test\\.ts${more:+|$more})\$"
  local found bad
  found=$(find crates src-tauri ui/src -type d \( -name target -o -name node_modules -o -name gen \) -prune -o -type f \( -name '*.rs' -o -name '*.ts' -o -name '*.svelte' -o -name '*.html' -o -name '*.js' \) -print0 | xargs -0 grep -lw "$name")
  bad=$(printf '%s\n' "$found" | grep -vE "$allow" | grep .)
  if [ -n "$bad" ]; then
    echo "[check-handoff] 다른 회사로 보내는 설정($name)이 정한 곳 밖에 있어요:"
    printf '%s\n' "$bad" | sed 's/^/  /'
    echo "Fix: 이 설정은 사용자가 설정 화면에서만 바꿔요. 읽기는 $home 의 함수를 쓰고, 꼭 새 자리가 필요하면 docs/설계서.md 의 $rule 를 먼저 고친 뒤 이 파일의 allow 에 더해요."
    bad_all=1
  fi
  if ! printf '%s\n' "$found" | grep -qxF "$home"; then
    echo "[check-handoff] $home 에서 $name 를 찾지 못했어요."
    echo "Fix: 설정 이름이나 파일을 옮겼으면 이 검사의 이름과 allow 도 함께 고쳐요."
    bad_all=1
  fi
}
only auto_handoff handoff.rs S9
only check_ai check.rs S10
[ "$bad_all" -eq 0 ] || exit 1
echo "[check-handoff] 다른 회사로 보내는 설정은 정한 파일에만 있어요"
