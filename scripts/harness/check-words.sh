#!/bin/bash
# 낱말 표 검사(이슈 357, docs/RULES.md 18, docs/design/DESIGN_SYSTEM.md 낱말 표).
# 안내가 "터미널을 열어…"로 끝나는 문장도 막는다(이슈 404): 설치·로그인은 앱 안 단추로.
# 화면·엔진 영어 사전의 키(= 사용자에게 보이는 한국어 문장)에 쓰지 않기로 한 낱말이 있으면 실패한다.
# 저장소 루트에서: bash scripts/harness/check-words.sh [화면 사전 폴더] [엔진 사전 폴더] [예외 파일]
# 예외 파일(words.allow)에는 그대로 둘 문장을 한 줄에 하나씩 적는다(# 로 이유).
ui="${1:-ui/src/i18n/en}"; core="${2:-crates/calcifer-core/src/i18n/en}"; allow="${3:-scripts/harness/words.allow}"
exec python3 - "$ui" "$core" "$allow" <<'PY'
import io, os, re, sys
ui, core, allow = sys.argv[1:4]
BAN = r"폴더별 대화|더하기|단추|허락|그만두기|끝났어요|끝나지 못|작업 갈래|갈래|하는 중|고치기|거두기|떼기"
# 터미널로 보내는 안내(이슈 404). 앱 이름 "터미널"(앱 조작 목록 등)은 잡지 않는다
TERM = r"터미널(?: 앱)?(?:을|를) 열어|터미널에서"
skip = set()
if os.path.exists(allow):
    skip = {l.rstrip("\n") for l in io.open(allow, encoding="utf-8") if l.strip() and not l.startswith("#")}
keys = []
for d, pat, ext in ((ui, r'^\s*"((?:[^"\\]|\\.)*)":', ".ts"), (core, r'\(\s*"((?:[^"\\]|\\.)*)"\s*,', ".rs")):
    if not os.path.isdir(d):
        continue
    for f in sorted(os.listdir(d)):
        if f.endswith(ext):
            s = io.open(os.path.join(d, f), encoding="utf-8").read()
            keys += [(f, m.group(1)) for m in re.finditer(pat, s, re.M)]
bad = [(f, k, re.search(BAN, k).group(0)) for f, k in keys if re.search(BAN, k) and k not in skip]
for f, k, w in bad:
    print(f"[check-words] {f}: '{w}' → 낱말 표의 말로: {k[:70]}")
term = [(f, k) for f, k in keys if re.search(TERM, k) and k not in skip]
for f, k in term:
    print(f"[check-words] {f}: 터미널로 보내는 안내 → 앱 안 단추(설치·로그인)로 끝내요(이슈 404): {k[:70]}")
bad += term
if bad:
    print(f"[check-words] 쓰지 않기로 한 낱말 {len(bad)}곳. 표는 docs/design/DESIGN_SYSTEM.md, 그대로 둘 문장은 scripts/harness/words.allow")
    sys.exit(1)
print(f"[check-words] 문장 {len(keys)}개 확인, 쓰지 않기로 한 낱말 없음")
PY
