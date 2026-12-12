# 작업 인수인계 · 2026-12-12 (2차)

2026-12-12 Qt 판(`feat/cross-platform-studio`)을 main 에 합쳤어요. 작업 브랜치는 main 에서 따고 PR 대상도 main 이에요. 저장소 이름은 `ESeungJun/moru`(옛 moru-studio, 옛 주소는 GitHub 가 넘겨 줘요).

## 이번에 한 것 (이슈 · PR)

- #1 · PR #4: 제품 이름을 **Moru** 로 통일. 앱 `Moru.app`/`Moru.exe`, 기록 폴더 `Moru`(옛 `MoruStudio` 는 첫 실행 때 옮김)
- #5 · PR #7: keel 설치. 문서는 docs/기획서.md·설계서.md(옛 PRODUCT·ARCHITECTURE), RULES.md·기능지도.md·도구.md·결정기록.md, 하네스 검사는 desktop.yml 의 harness job
- #6 · PR #8: 앱 아이콘(assets/moru.svg → png·icns·ico)과 화면 다듬기. 토큰 원본 theme.py, 디자인 시스템 docs/design/
- #2 · PR #9: 깨진 sessions.json 이어도 앱이 켜짐. 기록 읽기·쓰기는 store.py
- #3 · PR #10: 중지 때 하위 프로세스까지 끝냄, 단계마다 20분 제한, 쓰는 단계의 도구 거부는 실패로
- 기획서에 제품 핵심 원칙: 기능 수보다 비개발자가 하나의 기능을 얼마나 편하게 쓰는가

## 확인한 내용

- macOS(Intel, Python 3.13) 로컬 unittest 27개 통과, 하네스 검사(check-rules·check-tokens·check-map) 통과, PR 마다 CI(mac 빌드·하네스) 통과
- 이 맥에서 PyInstaller 빌드: 아이콘·자산 포함, `--smoke` 종료 코드 0
- 화면은 offscreen 캡처(`scripts/design/screens.py`)로 전후 비교. 실제 창의 펼친 목록·네이티브 대화상자, Windows 화면은 보지 않았어요
- 실제 AI 계정으로 유료 요청을 보내지 않았어요

## 이어서 할 일

1. 사본 폴더에서 두 CLI 의 일반 답변, 변경 거절, 승인, 세 번째 요청, 실패 후 검토, 중지·도구 거부를 실계정으로 확인한다. macOS Finder 에서 PATH 와 로그인 상태를 확인한다.
2. keel D 단계: docs/시나리오.md(핵심 흐름 SC)와 scripts/verify/ 확인 스크립트.
3. 기획서 "다음 목표"를 핵심 원칙(기능 수보다 쉬움)으로 다시 우선순위 매기기. 확장 관리(MCP·스킬·에이전트)는 뒤로 미룰 후보.
4. 파일별 변경 요약과 되돌리기 설계(옛 2·3번). 다른 편집기에서 바뀐 파일을 덮어쓰지 않는다.
5. 알려진 문제: Windows 의 taskkill 경로·화면 미확인, 다크 모드 없음, 린트 없음(docs/도구.md).

## 2026-12-12 첫 실행 안내 (#13)

- 앱을 열거나 서비스를 바꾸면 `engine.readiness` 로 설치·로그인을 뒤에서 확인하고, 준비가 안 됐으면 입력창 위 안내 띠를 보이고 보내기를 막아요.
- 요청 중 오류는 `engine.explain` 이 로그인·모델·사용량·네트워크로 나눠 쉬운 제목과 할 일을 먼저 보여요.
- 확인하지 못한 것: 실제로 로그아웃한 계정의 요청 오류 원문(빈 설정 폴더로 상태 명령만 확인), Windows 의 `.exe` 상태 명령, 'unknown' 상태 문구.

## 2026-12-12 시나리오와 확인 스크립트 (#15)

- `docs/시나리오.md` SC-01~04, `python scripts/verify/scenarios.py [캡처 폴더]` 가 실제 창을 가짜 claude 로 돌려요(CI mac 에서도). 기능지도의 확인 칸 11개가 이 스크립트를 가리켜요(F7·F11 은 손).
- 시나리오에서 찾은 문구 2건은 #16(자잘한 정리)에 있어요.

## 2026-12-12 변경 요약·되돌리기 (#19)

- `snapshot.py` 가 확인 창 전에 폴더 사본을 앱 데이터 폴더에 뜨고, 끝나면 변경 요약 카드와 '변경 되돌리기' 버튼을 보여요. 시나리오 SC-05.
- 남은 것: 파일별로 골라 되돌리기, 변경 요약·되돌리기의 비교를 작업 스레드로 옮기기(지금은 주 스레드에서 해시, 200MB 면 잠깐 멈춤), 사본을 뜨는 중 중지가 바로 듣게 하기, Windows 에서 큰 폴더 복사 속도 확인.
