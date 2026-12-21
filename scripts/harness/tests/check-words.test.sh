#!/bin/bash
# check-words.sh 시험: 옛 낱말이 든 사전은 실패, 낱말 표대로면 통과, 예외 파일에 적은 문장은 통과
set -u
root="$(cd "$(dirname "$0")/../../.." && pwd)"; t="$root/.work/check-words-test"; rm -rf "$t"; mkdir -p "$t/ui" "$t/core"
fail=0
printf 'export default {\n  "연결 추가": "Add",\n};\n' > "$t/ui/a.ts"
printf '    ("허용했어요.", "Allowed."),\n' > "$t/core/a.rs"
bash "$root/scripts/harness/check-words.sh" "$t/ui" "$t/core" "$t/none" >/dev/null || { echo "실패: 낱말 표대로인데 막음"; fail=1; }
printf 'export default {\n  "연결 더하기": "Add",\n};\n' > "$t/ui/a.ts"
bash "$root/scripts/harness/check-words.sh" "$t/ui" "$t/core" "$t/none" >/dev/null && { echo "실패: 화면 사전의 옛 낱말을 못 잡음"; fail=1; }
printf '연결 더하기\n' > "$t/allow"
bash "$root/scripts/harness/check-words.sh" "$t/ui" "$t/core" "$t/allow" >/dev/null || { echo "실패: 예외 문장을 막음"; fail=1; }
printf 'export default {};\n' > "$t/ui/a.ts"; printf '    ("단추를 눌러요.", "Press."),\n' > "$t/core/a.rs"
bash "$root/scripts/harness/check-words.sh" "$t/ui" "$t/core" "$t/none" >/dev/null && { echo "실패: 엔진 사전의 옛 낱말을 못 잡음"; fail=1; }
printf 'export default {\n  "터미널 앱을 열어 아래 명령을 붙여 넣어 주세요.": "Open Terminal",\n};\n' > "$t/ui/a.ts"; printf '    ("허용했어요.", "Allowed."),\n' > "$t/core/a.rs"
bash "$root/scripts/harness/check-words.sh" "$t/ui" "$t/core" "$t/none" >/dev/null && { echo "실패: 터미널로 보내는 안내를 못 잡음"; fail=1; }
printf 'export default {\n  "터미널·개발 도구는 목록에 나오지 않아요.": "Terminal",\n};\n' > "$t/ui/a.ts"
bash "$root/scripts/harness/check-words.sh" "$t/ui" "$t/core" "$t/none" >/dev/null || { echo "실패: 앱 이름 터미널을 막음"; fail=1; }
[ $fail = 0 ] && echo "[check-words.test] 6개 통과"; exit $fail
