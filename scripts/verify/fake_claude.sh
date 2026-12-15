#!/bin/sh
# 시나리오 확인용 가짜 `claude`(2.0, #108). 진짜 AI 를 부르지 않는다(유료 호출 없음).
# 쓰는 법: 이 파일을 `claude` 라는 이름으로 PATH 맨 앞 폴더에 링크하고, 따로 된 HOME 으로 앱을 띄운다
#          (docs/시나리오.md 「확인」). 흉내 내는 것:
# - `claude auth status`: $FAKE_STATE/logged_in 파일이 있으면 0(로그인됨), 없으면 1 로 끝난다.
# - `claude -p … --output-format stream-json`: 표준 입력의 프롬프트를 보고 엔진이 읽는 줄을 낸다.
#   - 첫 답변 단계: 이번 요청("현재 요청" 뒤)에 "만들어" 가 있으면 CALCIFER_EDIT 계획, 아니면 바로 답. 다른 읽기 단계(설계·보안 검토)는 짧은 보고.
#   - 쓰는 단계(acceptEdits): 작업 폴더에 index.html 을 만들고, 요청에 "가격" 이 있으면 menu.txt 를 고친다.
#   - 질문에 "표" 가 있으면 마크다운 표로 답한다(창 크기별 표 확인용).
#   - 요청에 "천천히" 가 있으면 단계마다 60초 걸린다(중지 시험용).
# - FAKE_BREAK=1 이면 변경 요청에도 계획 없이 답만 한다(흐름이 깨졌을 때 확인이 실패하는지 보는 용도).
set -u
state=${FAKE_STATE:-}
if [ "${1:-}" = auth ] && [ "${2:-}" = status ]; then
  [ -n "$state" ] && [ -f "$state/logged_in" ] && exit 0
  exit 1
fi

prompt=$(cat)
# 엔진(run.rs context)은 "이전 기록 … 현재 요청 <글>" 꼴로 넣는다. 낱말은 이번 요청에서만 본다
request=${prompt##*현재 요청}
write=no
for a in "$@"; do [ "$a" = acceptEdits ] && write=yes; done
case "$request" in *천천히*) sleep 60 ;; *) sleep 1 ;; esac

line() { printf '%s\n' "$1"; }
here=$(printf '%s' "$PWD" | sed 's/\\/\\\\/g; s/"/\\"/g')  # JSON 문자열 안에 넣을 수 있게
tool() {  # $1: 도구 이름, $2: 파일 경로
  line "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"$1\",\"input\":{\"file_path\":\"$2\"}}]}}"
}
result() {  # $1: 답(JSON 문자열 안쪽, \n 은 줄바꿈)
  line "{\"type\":\"result\",\"is_error\":false,\"result\":\"$1\",\"usage\":{\"input_tokens\":10,\"output_tokens\":5}}"
}

if [ "$write" = yes ]; then
  printf '<!doctype html>\n<title>가게</title>\n<h1>작은 카페</h1>\n' > index.html
  tool Write "$here/index.html"
  case "$request" in
    *가격*) [ -f menu.txt ] && printf '아메리카노 4500\n' > menu.txt && tool Edit "$here/menu.txt" ;;
  esac
  result "index.html 을 만들었어요."
  exit 0
fi

tool Read "$here"
# 첫 답변 단계만 계획을 낸다(engine.rs 답변 역할 문구로 가린다). 설계·보안 검토 같은 다른 읽기 단계는 짧은 보고만
case "$prompt" in *"명시적으로 파일 생성이나 변경을 요청했다면"*) ;; *) result "검토했어요. 문제 없어요."; exit 0 ;; esac
case "$request" in
  *만들어*)
    if [ "${FAKE_BREAK:-}" = 1 ]; then result "답이에요."; else result "CALCIFER_EDIT\\nindex.html 을 새로 만들게요."; fi ;;
  *표*) result "**메뉴** 가격표예요.\n\n| 이름 | 가격 | 설명 |\n|---|---|---|\n| 아메리카노 | 4000 | 진하게 내린 커피에 물을 더한 기본 메뉴 |\n| 카페라테 | 4500 | 우유를 넣어 부드러운 맛 |" ;;
  *) result "가짜 답이에요. 질문을 잘 받았어요." ;;
esac
