"""시나리오 확인용 가짜 `claude` 명령. 진짜 AI 를 부르지 않는다(유료 호출 없음).

scenarios.py 가 `claude` 라는 이름의 실행 파일로 감싸 PATH 맨 앞에 둔다. 흉내 내는 것:
- `claude auth status`: FAKE_STATE 폴더에 logged_in 파일이 있으면 0, 없으면 1 로 끝난다.
- `claude -p ... --output-format json`: 표준 입력의 프롬프트를 보고 engine.claude 가 읽는 JSON 을 낸다.
  - 질문 단계(답변 역할): 요청에 "만들어"가 있으면 MORU_EDIT 계획, 아니면 바로 답.
  - 쓰는 단계(--tools 에 Edit): 작업 폴더에 index.html 을 만들고, 요청에 "가격"이 있으면 menu.txt 를 고친다.
  - 요청에 "천천히"가 있으면 질문 단계 뒤 단계마다 오래 걸린다(중지 시험용).
- `--add-dir` 로 열어 준 폴더의 첨부(프롬프트의 "사용자가 첨부한 파일" 목록)는 실제로 읽을 수 있을 때만
  "첨부한 <이름>을 읽었어요" 라고 답한다(첨부가 인자로 넘어오는지 확인용).
- `--mcp-config` 로 연결을 받으면(#44) 답에 허용된 연결 도구(--allowedTools)와, 열쇠가 인자에 없이
  환경 변수(MORU_KEY_n)로만 왔는지를 적는다.
- 요청에 스킬·에이전트 창의 안내(#45)가 붙으면: "[만들기 전 추천]" 은 스킬 추천 계획(MORU_EDIT)을 내고
  쓰는 단계에서 moru-new/skills/excel-summary/SKILL.md 를 만든다(.claude 에는 못 쓰는 진짜 CLI 처럼). "[스킬·에이전트 점검]" 은 받은 정의 수를 답한다.
- 기억(#46): 질문 단계 안내에 MORU_MEMORY 가 있고 요청에 "앞으로"가 있으면 답 끝에 표식 줄을 붙인다.
  프롬프트에 기억 머리(Moru 가 기억하는 사용자 취향)가 있으면 답에 "기억한 대로" 를 넣고,
  '기억했어요' 안내 줄이 이전 기록으로 섞여 오면 답 맨 앞에 그렇다고 적는다(지운 기억이 남아 가는지 보는 용도).
- FAKE_BREAK=1 이면 변경 요청에도 계획 없이 답만 한다(흐름이 깨졌을 때 스크립트가 실패하는지 보는 용도).
"""
import json
import os
import sys
import time
from pathlib import Path

ASK_ROLE = "명시적으로 파일 생성이나 변경을 요청했다면"  # engine.ROLES[CHAT] 의 일부
ADVISE = "[만들기 전 추천]"  # engine.ADVISE 의 머리
CHECKUP = "[스킬·에이전트 점검]"  # engine.CHECKUP 의 머리
MEMORY_HEAD = "Moru 가 기억하는 사용자 취향"  # memory.HEAD 의 앞
SKILL = """---
name: excel-summary
description: 매주 받은 엑셀 파일을 합쳐 한 장으로 요약할 때 써요
---
1. 폴더의 엑셀 파일을 모두 읽어요.
"""


def main(args):
    state = Path(os.environ["FAKE_STATE"])
    if args[:2] == ["auth", "status"]:
        return 0 if (state/"logged_in").exists() else 1
    if "-p" not in args:
        print("가짜 claude: 지원하지 않는 명령", args, file=sys.stderr)
        return 2
    prompt = sys.stdin.read()
    request = prompt.rpartition("현재 요청\n")[2]
    tools = args[args.index("--tools")+1] if "--tools" in args else ""
    opened = [args[i+1] for i, a in enumerate(args[:-1]) if a == "--add-dir"]
    seen = [Path(line[2:].removesuffix(" (사진)")) for line in prompt.splitlines() if line.startswith("- ")]
    readable = [p.name for p in seen if p.is_file() and any(str(p).startswith(d) for d in opened)]
    if "--mcp-config" in args and ASK_ROLE in prompt:
        allowed = args[args.index("--allowedTools")+1] if "--allowedTools" in args else "없음"
        keys = sorted(k for k in os.environ if k.startswith("MORU_KEY_"))
        leaked = any("good" in a for a in args)
        result = (f"연결 도구 {allowed} 를 쓸 수 있어요. 열쇠는 "
                  + ("인자에 보였어요" if leaked else f"환경 변수 {len(keys)}개로 받았어요") + ".")
        print(json.dumps({"result": result, "is_error": False}, ensure_ascii=False))
        return 0
    if ASK_ROLE in prompt and CHECKUP in request:
        count = request.count("\n### ")
        print(json.dumps({"result": f"정의 {count}개를 읽었어요. 설명에 언제 쓰는지 적어 주세요.", "is_error": False},
                         ensure_ascii=False))
        return 0
    if ASK_ROLE in prompt and ADVISE in request:
        result = ("MORU_EDIT\n추천: 스킬\n매주 같은 순서로 하는 일이라 방법을 적어 두면 돼요.\n"
                  "에이전트는 일을 나눌 만큼 크지 않아요.\nmoru-new/skills/excel-summary/SKILL.md 를 만들어요.")
        print(json.dumps({"result": result, "is_error": False}, ensure_ascii=False))
        return 0
    if ASK_ROLE in prompt and readable and "만들어" not in request:
        result = "첨부한 " + ", ".join(readable) + "을 읽었어요. 따뜻한 색이 잘 어울려요."
        print(json.dumps({"result": result, "is_error": False}, ensure_ascii=False))
        return 0
    if ASK_ROLE in prompt and "만들어" not in request and (MEMORY_HEAD in prompt or "앞으로" in request):
        result = (("기억 안내 줄이 이전 기록에 섞였어요. " if "기억했어요" in prompt else "")
                  + ("기억한 대로 짧게, 비유로 답해요. " if MEMORY_HEAD in prompt else "") + "이 폴더는 빈 서랍장 같아요.")
        if "앞으로" in request and "MORU_MEMORY" in prompt:
            result += "\nMORU_MEMORY: 설명은 비유를 섞어 짧게"
        print(json.dumps({"result": result, "is_error": False}, ensure_ascii=False))
        return 0
    if ASK_ROLE in prompt:
        if "만들어" in request and os.environ.get("FAKE_BREAK") != "1":
            result = "MORU_EDIT\nindex.html 하나를 만들어 가게 메뉴를 보여 줄게요."
        else:
            result = "지금 폴더에는 아직 파일이 없어요. 만들고 싶은 것을 알려 주세요."
    else:
        if "천천히" in request:
            time.sleep(60)
        if "Edit" in tools and ADVISE in request:
            place = Path("moru-new/skills/excel-summary")
            place.mkdir(parents=True, exist_ok=True)
            (place/"SKILL.md").write_text(SKILL, encoding="utf8")
            result = "moru-new/skills/excel-summary/SKILL.md 를 만들었어요."
        elif "Edit" in tools:
            Path("index.html").write_text("<h1>가게 메뉴</h1>\n", encoding="utf8")
            if "가격" in request and Path("menu.txt").exists():
                Path("menu.txt").write_text(Path("menu.txt").read_text(encoding="utf8") + " 3000원", encoding="utf8")
            result = "index.html 을 만들었어요."
        else:
            result = "확인했어요. 바꿀 것은 없어요."
    print(json.dumps({"result": result, "is_error": False}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
