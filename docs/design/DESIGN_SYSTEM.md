# Calcifer 디자인 시스템

## 2.0 (Rust + Tauri 2, #100)

- 토큰 원본: [`ui/src/tokens.css`](../../ui/src/tokens.css) (CSS 변수, 확정 시안 [2.0_화면.html](시안/2.0_화면.html) 에서 옮김)
- 눈으로 보는 견본: [견본_2.0.html](견본_2.0.html) 세 장. 1·2절은 토큰 파일을 그대로 불러와 그려서 값이 어긋나지 않아요(이 파일에 색 값 없음). 3절은 확정 시안을 그대로 띄워요. 1 Foundations(색 25개·글자 대비·모서리·글자 단계), 2 Components(상태별), 3 Screens(확정 시안)
- 테마: 기본은 컴퓨터 설정을 따르고, `<html data-theme="light|dark">` 로 고정해요.
- 값을 바꿀 때는 **tokens.css → 견본 캡처로 확인 → 이 문서** 순서. 화면 코드(`ui/src/**/*.svelte`)에는 색 값을 쓰지 않아요(`check-tokens.sh`, RULES.md 2번).
- 글자 크기 토큰: `--fs-title` 22 · `--fs-window` 16 · `--fs-section` 14 · `--fs-body` 13 · `--fs-small` 12 · `--fs-tiny` 11(px, 견본 1절 글자 단계와 같음). 화면 코드는 px 대신 이 변수를 써요.
- 어두운 값은 tokens.css 두 곳(어둡게 고정·컴퓨터 설정 따라가기)에 같게 적고, `ui/src/tokens.test.ts` 가 둘이 같은지 봐요.
- 글자 대비: 두 테마 모두 견본 1절 표의 12쌍이 WCAG AA(4.5:1)를 넘어요(2026-12-14 계산).
- 작은 글자 짝(11px 굵게): 배지 `--text-on-badge`/`--badge`, 상태 꼬리표 `--success-text`/`--success-soft`·`--danger-text`/`--danger-soft`·`--accent-text`/`--accent-soft` 도 두 테마에서 AA 를 넘어요. `ui/src/tokens.test.ts` 가 계산해서 막아요. 화면 코드에서 `color-mix` 로 옅은 바탕을 만들지 않고 이 토큰을 써요.
- 확정 시안과 달라진 곳(2026-12-14 사용자 요청): 대화 위쪽 버튼 줄(폴더 칩·결과 공유·답변 복사·내보내기)을 없앴어요. 결과 공유·내보내기·폴더 열기는 왼쪽 대화 줄 ⋯ 메뉴, 결과 공유는 변경 요약 카드에도, 답 복사는 말풍선마다 있어요. 오른쪽 패널은 292px 로 넓히고 위쪽 아이콘 줄로 파일 · 저장 기록 · 검토 요청 칸을 바꿔요. 1100px 미만 창에서는 탭 줄 끝 아이콘으로 대화 위에 덮어 열어요.
- 카드의 닫기·지우기(×): 카드 꼴 UI 에서는 항상 오른쪽 위에 둬요(2026-12-18 사용자 지시). 다른 행동 단추와 한 줄에 섞지 않아요. ×는 모서리에만 두고 그 아래 오른쪽을 통째로 비우지 않아요: 글은 × 옆을 돌아 흐르고 다음 줄부터 카드 폭을 다 써요(2026-12-18 사용자 지적). 한 줄짜리 줄(맡겨 둔 요청·실행 단추)은 오른쪽 끝이 곧 오른쪽 위예요.
- 아이콘과 글자: 한 줄에 놓인 아이콘은 옆 글자 첫 줄의 세로 가운데에 맞춰요(제목·설명 두 줄 묶음 옆 아이콘만 묶음 가운데). 화면을 고친 뒤 `pnpm shots --align` 으로 어긋난 곳이 0인지 봐요. 글자는 줄 상자가 아니라 실제 획의 가운데로 재요(숫자·한글·줄표는 상자 가운데가 같아도 달라 보임). 화살표·줄표 같은 표시는 글자(▾ ▸ –)로 쓰지 말고 가운데에 그리는 도형(`Caret.svelte`, 막대)으로 그려요(2026-12-18 사용자 지적).
- 일 카드(할 일 등): 위는 글, 아래는 상태 글(왼쪽)과 단추 줄(오른쪽). 그 카드에서 가장 자주 누를 행동 하나만 주 단추(검정)로, 나머지는 글자 단추로 둬요.
- 문구(2026-12-18 사용자): 할 말만 짧게 써요. 단추는 한두 낱말('완료', '추가', '완료 목록 정리'), 안내는 한 문장. 풀어 쓴 말('끝남으로 표시', '끝난 것 지우기')보다 굳은 낱말(완료·진행 중·추가·정리)을 쓰고, 같은 뜻은 앱 전체에서 같은 낱말로 적어요. 뜻이 분명한 행동(시작 ▶)은 아이콘만 두고 이름은 title·aria-label 에 적어요.
- 낱말 표(#357, 2026-12-18 사용자 결정). 같은 뜻은 앱 전체에서 아래 낱말로 적어요.

  | 쓰는 말 | 쓰지 않는 말 |
  |---|---|
  | 추가 (목록·항목) / 입력 (코드·토큰 같은 값) | 더하기, 넣기 |
  | 수정 | 고치기 |
  | 취소 | 그만두기 |
  | 완료 | 끝남, 끝났어요 |
  | 실패 | 끝나지 못함 |
  | 해제 (연결·허용) | 떼기, 거두기 |
  | 제외 (파일·첨부) / 삭제 (버튼·맡겨 둔 요청) | 빼기 |
  | 허용 | 허락 |
  | 버튼 | 단추 |
  | 브랜치 | 갈래, 작업 갈래 |
  | 확인 중, 시작 중, 작업 중 | 확인하는 중, 시작하는 중, 일하는 중 |
  | 프로젝트 (왼쪽 목록 머리, 이슈 379) | 폴더별 대화 |

  '기록'(commit)·'검토 요청'(PR)·'꾸러미'는 2026-12-14 결정대로 둬요.
  옛 낱말이 다시 들어오면 `scripts/harness/check-words.sh` 가 막아요.
- 긴 안내 글(두 문장 이상, 60자 넘는 설명)은 `More.svelte` 로 첫 문장만 보이고 '자세히'를 누르면 펼쳐요. 경고·안전 설명·따라 하는 순서 글, 그리고 뒤 문장에 정보가 밖으로 나간다는 알림이 있는 글은 접지 않고 전부 보여요(#357).
- 표시만 있는 버튼(✓ 같은 것)은 무엇을 하는지 알 수 없어요. 뜻이 굳은 것(× 닫기·지우기, ⋯ 메뉴, ＋ 추가)이 아니면 글자로 적어요(2026-12-18 사용자 지적).
- 한국어 줄바꿈: `body { word-break: keep-all }`(`ui/src/base.css`), 제목은 `text-wrap: balance`, 본문 끝 줄은 `text-wrap: pretty`. 긴 경로만 `overflow-wrap: anywhere`.

| 컴포넌트 | 상태 | 견본 위치 | 토큰 |
|---|---|---|---|
| 버튼(기본·주요·위험) | 기본, 눌러 볼 때, 키보드 선택, 쓸 수 없음 | 2절 「버튼」 | `--surface` `--primary` `--primary-hover` `--primary-disabled` `--focus` `--danger` |
| 입력 | 기본, 선택, 오류(+안내 글) | 2절 「입력」 | `--border` `--focus` `--danger` |
| 상태 아이콘 | 진행 중(돌기, 움직임 줄이기 설정이면 멈춤), 내 차례(물음표: 변경 확인 기다림·고를 것 있음, 이슈 371), 새 답, 실패, 하는 일 없음(회색 말풍선, 목록 줄에서만) | 2절 「상태 아이콘」 | `--accent` `--accent-soft` `--success` `--success-soft` `--danger` |
| 탭 | 열림, 눌러 볼 때, 기본 + 상태 아이콘·닫기 | 2절 「탭」 | `--tabbar` `--bg` `--surface-hover` |
| 목록 줄 | 선택, 눌러 볼 때, 안 읽음(굵기 700 + 오른쪽 초록 점), 상태 아이콘, 딸린 줄(세로 선 + 들여쓰기, 12px 한 줄), 폴더 머리(폴더 종류 아이콘·이름·가장 급한 상태·개수) | 2절 「목록 줄」 | `--surface-selected` `--surface-hover` |
| 말풍선 | 내 요청(오른쪽), AI 답(왼쪽, 마크다운 표) | 2절 「말풍선·작업 내역·카드」 | `--bubble` `--ai-bubble` |
| 첨부 읽음 표시(이슈 139) | 내 요청 첨부 썸네일 아래 바탕 없는 작은 글(간격 xs 4): 읽음·안 읽음·못 읽는 형식. 그 아래 할 일 안내(간격 sm 8). 썸네일 버튼이 `aria-describedby` 로 읽음 글을 가리킴 | 시안 없음(꼬리표보다 가벼운 표시라 바탕을 두지 않음) | `--fs-tiny` `--success-text`(읽음) `--text-2`(안 읽음·안내) `--danger-text`(못 읽는 형식) |
| 작업 내역 | 접힘(한 줄 요약), 펼침 | 같은 곳 | `--border` `--text-2` |
| 카드 | 변경 확인(강조 테두리 + 머리 줄 띠만 옅은 강조색, 본문은 보통 카드 바탕, 이슈 377), 변경 요약('새 파일'·'바뀐 파일' 꼬리표) | 같은 곳 | `--accent-soft` `--accent-text` `--surface-selected` |
| 오른쪽 패널 | 아이콘 줄(고른 칸 `--surface-selected`, 숫자 배지), 칸 제목 줄(아이콘 버튼, 다시 불러오는 동안 돎), 좁은 창에서 덮어 열기 | 앱 캡처(`~/Documents/검토요청/calcifer/2026-12-14_2.0-전체-기능/`) | `--badge` `--text-on-badge` `--surface-selected` `--border-strong` |
| 파일 종류 아이콘 | 폴더(닫힘·열림), 그림·문서·표·발표·PDF·영상·소리·압축·코드·웹페이지·설정 자료·일반 파일(18px, 종이 모양 바탕에 안쪽 그림만 다름). 확장자로 고름(`ui/src/lib/filekind.ts`, #185) | 앱 캡처(`~/Documents/검토요청/calcifer/2026-12-15_파일목록-아이콘/`) | 기본 `--text-3`, 폴더 `--accent-text`, 표 `--success-text`, PDF `--danger-text` |
| 저장 기록·검토 요청 | 불러오는 중, 오류, 기록 없음, 목록(안 올림·갈래 합침 꼬리표), 열림·합쳐짐·닫힘·초안 꼬리표, 명령 복사 상자 | 같은 곳 | `--accent-soft` `--accent-text` `--success-soft` `--success-text` `--danger-soft` `--danger-text` |
| 사용량 막대 | 보통, 80% 넘음(주황), 확인 못 함(안내) | 2절 「사용량 막대·안내」 | `--success` `--accent` `--surface-hover` |

---

## 1.x 파이썬 판 (2.0 출시 때 지움, #108)

- 1.x 토큰 원본 `theme.py` 와 견본·캡처·아이콘 스크립트(`scripts/design/*.py`)는 지웠어요. `v1.1.3` 태그에 그대로 있어요.
- [견본.html](견본.html) 은 1.x 견본 기록으로만 남겨요. 지금 견본은 [견본_2.0.html](견본_2.0.html) 이에요.
- 앱 아이콘 원본은 [`assets/calcifer.svg`](../../assets/calcifer.svg)(B 화로, #183), 2.0 아이콘은 `src-tauri/icons/` 에 있어요.

## 방향
- 흰 배경, 따뜻한 옅은 회색, 강조색은 **불꽃(ember)** 하나. 주 버튼은 강조색이 아니라 짙은 먹색(primary)으로 두고, 강조색은 로고 불꽃·변경 계획 카드·진행 중 글자에만 써요.
- 테두리는 가늘고 옅게, 그림자 없이 면 색 차이로 위계를 나눠요.
- 밝게·어둡게 두 테마(#50). 기본은 컴퓨터 설정을 따라가고, 왼쪽 아래 **설정**에서 밝게·어둡게로 고정할 수 있어요. 두 테마는 같은 의미 토큰 이름을 쓰고(`theme.LIGHT`·`theme.DARK`), `theme.use()` 가 바꿔 끼워요. 화면 코드는 그대로예요.

## 색 (의미 토큰)

| 토큰 | 원시 | 쓰는 곳 |
|---|---|---|
| `bg` | white | 본문 배경 |
| `sidebar` | gray-50 | 왼쪽 사이드바 |
| `surface` / `surface-hover` / `surface-selected` | white / gray-100 / gray-150 | 버튼·카드 면, 호버, 선택·눌림 |
| `bubble` | gray-100 | 내 요청 말풍선 |
| `border` / `border-strong` | gray-200 / gray-300 | 기본 테두리(입력·여러 줄 입력·목록 틀) / 카드 호버 테두리, 스크롤 막대 |
| `control` | gray-400 | 체크 상자·라디오 테두리, 켠 채 비활성인 체크 상자 채움. 글자색(text-3)을 쓰지 않아 검은 선처럼 보이지 않게(#58) |
| `control-on` / `text-on-control` | ember-600 / white | 체크·라디오를 켰을 때 채움 / 그 위 체크 표시(`assets/check.svg`) |
| `focus` | ember-500 | 한 줄·여러 줄 입력과 버튼의 키보드 포커스 테두리, 체크·라디오 호버·포커스 테두리 |
| `text-1` / `text-2` / `text-3` | gray-900 / gray-600 / gray-500 | 본문 / 보조 / 설명·캡션 (2026-12-13 #50 에 gray-600·500 을 어둡게 조정) |
| `primary` / `primary-hover` / `primary-disabled` | gray-900 / gray-800 / gray-300 | 보내기·중지 버튼 |
| `accent` / `accent-text` / `accent-soft` | ember-500 / ember-700 / ember-50 | 변경 계획 카드 테두리 / 진행 중 글자 / 변경 계획 카드 면·선택 영역 |
| `danger` / `success` | red-600 / green-600 | 오류 카드·글자 / (예약) |

큰 화면 배치(이슈 389): 대화 칸·입력창·그 위 알림 줄은 가운데 기둥(최대 880px)에 둬요. 좌우 여백 `--gutter` 하나를 `Chat.svelte` `.center` 가 정하고(좁으면 28px, 넓으면 남는 폭의 반) 입력창·옵션 줄·맡겨 둔 요청·연결 도우미가 함께 써요. 설정 본문(최대 820px)은 남은 칸 가운데에 둬요. 새 줄을 대화 칸에 더하면 좌우 여백을 `var(--gutter, 28px)` 로 써요.

스크롤 막대는 폭 10px 자리 안에 4px 짜리 둥근 손잡이(`border-strong`, 올리면 `text-3`)로 그리고, 내용 위에 겹치지 않게 제 자리를 차지한다(`ui/src/base.css`). 대화창과 탭 줄은 막대를 숨기고, 대화창은 '최신 메시지로' 단추가 위치를 알려 준다(이슈 303).

어두운 테마 값: 배경 ink-900, 사이드바 ink-950, 면 ink-850 / 호버 ink-800 / 선택 ink-700, 테두리 ink-700 / ink-600, 글자 ink-100 / ink-200 / ink-300, 주 버튼 ink-100(글자 gray-900), 컨트롤 테두리 ink-500, 켠 컨트롤 ember-600, 포커스 ember-400, 강조 글자 ember-400, 강조 면 ember-950, 오류 red-400, 성공 green-400.

대비: `theme.READABLE` 의 모든 글자-배경 짝이 두 테마에서 WCAG AA(4.5:1) 이상이에요(`test_theme`). 가장 낮은 짝은 말풍선 위 `text-3`(밝게 4.7:1, 어둡게 4.8:1). 글자가 아닌 컨트롤(`theme.VISIBLE`: 컨트롤 테두리·체크 표시·켠 채움·포커스)은 배경과 3:1 이상이에요(WCAG 1.4.11). 값은 견본의 대비 표에 있어요.

| 컴포넌트 | 이름 | 상태 | 견본 |
|---|---|---|---|
| 체크 상자·라디오 | `QCheckBox::indicator`, 목록 안 체크 `QAbstractItemView::indicator`(같은 모양), `QRadioButton::indicator`. 체크 표시 `assets/check.svg`(색은 `text-on-control`, `test_theme` 이 맞는지 봐요) | 기본(`control` 테두리, surface 바탕, 모서리 xs 4)·호버/포커스(`focus` 테두리, 포커스 때는 이름 글자도 `accent-text` 라 켜진 상자에서도 보임)·선택(`control-on` 채움 + 흰 체크)·비활성(border 테두리, surface-hover 바탕)·선택+비활성(`control` 채움 + 흰 체크) | 견본 "체크 상자", "라디오", `~/Documents/검토요청/calcifer/2026-12-13_톤맞추기/` |
| 여러 줄 입력·목록 틀 | `QPlainTextEdit`, `QTextEdit`, `QListWidget`, `QTreeWidget`, `QTreeView` 공통 | surface 바탕, `border` 테두리, 모서리 md 8. 여러 줄 입력 포커스는 `focus`. 목록 포커스는 `border-strong` 으로만 살짝 진해지고(창을 열자마자 큰 상자에 진한 선이 생기지 않게), 체크 목록(`#shareList`·`#revertList`·`#linkList`)은 지금 있는 줄에 surface-hover 배경을 깔아요. 목록에서 고른 줄의 점선 포커스 사각형은 없앰(`QAbstractItemView {outline:0}`). 대화 목록 `#chats`·파일 트리 `#fileTree` 는 틀 없음. 주 화면 입력창 `#composer` 는 늘 포커스가 있어서 포커스 테두리를 따로 두지 않고 기본 틀(border, 모서리 xl) 그대로예요 | 견본 "여러 줄 입력" |
| 설정 창 | `settingsbox.SettingsBox`(`#dialogTitle`, `#sectionTitle`, `#muted`, 구분선 `#divider`, 기억 목록 `#memoryList`(칸 사이 선, 두 번 눌러 고치기)) | 화면 테마 세 가지(고르면 바로 바뀜) · 기억 없음 안내·기억 있음·고치기 거절 안내(`#muted`) | `~/Documents/검토요청/calcifer/2026-12-13_테마/`, `~/Documents/검토요청/calcifer/2026-12-13_기억/` |

## 글자

| 토큰 | 크기 / 굵기 | 쓰는 곳 |
|---|---|---|
| `hero` | 22 / 700 | 첫 화면 제목 |
| `brand` | 16 / 700 | 사이드바 Calcifer |
| `title` | 15 / 600 | 추천 카드 제목 |
| `body` | 13 / 400 | 본문, 입력 |
| `label` | 12 / 500 | 버튼, 선택 상자, 보고 카드 제목 |
| `caption` | 12 / 400 | 설명, 진행 줄, 설정 표시 |

글꼴: Pretendard(설치돼 있으면) → Apple SD Gothic Neo / SF Pro Text(macOS) → Segoe UI / Malgun Gothic(Windows). 앱이 글꼴 파일을 싣지는 않아요.

**한국어 줄바꿈**: Qt `QLabel.setWordWrap` 은 웹의 `word-break: keep-all` 같은 설정이 없어요. 문구를 짧게 써서 한 줄에 들어가게 하고, 두 줄이 되는 곳(추천 카드 설명)은 띄어쓰기에서 끊기는지 캡처로 확인해요.

## 간격·모서리
- 간격: xs 4 · sm 8 · md 12 · lg 16 · xl 24 · 2xl 32 (px)
- 모서리: xs 4(체크 상자·파일 확장자 표) · sm 6 · md 8(버튼·입력·목록 행) · lg 12(카드·보고) · xl 16(입력창·말풍선) · pill 16(폴더 칩, 높이 32). Qt 는 높이 절반보다 큰 반지름을 무시해요.

## 컴포넌트 (견본 2절)

| 컴포넌트 | 객체 이름(QSS) | 상태 | 견본 위치 |
|---|---|---|---|
| 버튼 | `QPushButton` | 기본·호버·눌림·비활성·포커스 | 견본 2절 "버튼" |
| 고스트 버튼 | `#ghost` | 기본·호버·비활성 | "고스트 버튼" |
| 폴더 칩 | `#chip` | 기본·호버 | "폴더 칩" |
| 보내기·중지 | `#send`, `#stop` | 기본·호버·비활성 | "보내기·중지" |
| 선택 상자 | `QComboBox` | 기본·호버·비활성, 펼친 목록 | "선택 상자" |
| 입력 | `QLineEdit`(기본·포커스 `focus` 테두리), `#composer QPlainTextEdit`(틀 안 글 상자, 포커스 테두리 없음) | 기본·포커스 | "입력" |
| 추천 카드 | `#card` | 기본·호버, 폭 150~210 로 줄어듦 | "추천 카드" |
| 첨부 | `#clip`(＋ 30px 원), `#tray`·`#trayThumb`(56px, ✕ `#remove`), `#fileChip`(`#ext` 종류 글자·`#chipName`·크기), `#thumb`(대화 안 148×104), `#viewer`(크게 보기) | 기본·호버, 사진 못 읽으면 칩 | 시안 `시안/3단_화면.html` |
| 강조 버튼 | `#primary` | 기본·호버·비활성 | 공유 창 '파일 n개 zip 으로 저장' |
| 결과 공유 창 | `sharebox.ShareBox`(`#shareTitle`, 체크 목록 `#shareList`, `#muted` 안내) | 비밀값 파일은 기본 해제·이유 표시, 고른 게 없으면 저장 꺼짐 | SC-07 캡처 |
| 스킬·에이전트 창 | `extbox.ExtBox`(`#dialogTitle`, 목록 `#extList`(칸 사이 선), `#sectionTitle`, `#primary` 추천 버튼, `#muted` 안내) | 빈 목록·고칠 점 있는 것 위·꺼 둠 표시·응답 중(AI 버튼 꺼짐) | `~/Documents/검토요청/calcifer/2026-12-13_스킬에이전트/` |
| 도구 연결 창 | `connectbox.ConnectBox`(`#dialogTitle`, 목록 `#linkList`, `#sectionTitle`, 붙여넣기 `#pasteBox`, 알아본 연결 카드 `#linkCard`·`#cardTitle`, 구분선 `#divider`) | 빈 목록·붙여 넣고 열쇠 채우기(채우기 전 저장 꺼짐)·확인 중·저장 뒤·확인 실패(이유 표시, '확인 없이 저장') | SC-08 캡처, `~/Documents/검토요청/calcifer/2026-12-13_도구연결/` |
| 되돌리기 확인 창 | `filepanel.RevertBox`(QMessageBox + 체크 목록 `#revertList`) | 파일마다 체크(처음엔 모두), 하나도 안 고르면 되돌리기 버튼 꺼짐 | SC-05 캡처 |
| 파일 패널 | `#files`·`#fileTree`·`#filesRail`·`#filesFold`, 표시는 `filepanel.Marks` | 펼침(252px)·접힌 막대(40px, 바뀐 파일 있으면 점·accent-text)·'새로'(accent-soft/accent-text)·'고침'(surface-hover/text-2)·변경 든 폴더 점(accent)·제외 폴더 흐림(text-3) | 시안 `시안/3단_화면.html` |
| 대화 목록 행 | `#chats::item` (QTreeWidget) | 기본·호버·선택. 폴더 묶음 머리는 굵게, 대화 수·＋는 text-3, 고를 수 없고 누르면 접힘 | "대화 목록 행", 시안 `시안/3단_화면.html` |
| 폴더 묶음(이슈 363) | `ui/src/lib/Sidebar.svelte` `.lead`·`.subs-toggle`·`.subhead` | 묶음 머리: 겹친 폴더 아이콘 16px(혼자인 폴더는 한 장 14px, 이슈 384). 부모 이름으로 모은 묶음은 이름 text-2. 폴더 칩: 기본·호버·펼침/접힘, 바쁜 상태 있음(아이콘+수)/없음. 하위 폴더 줄: 500·text-2, 앞 가로 눈금, 접기 화살표(하나씩 접힘, 이슈 379)·가장 급한 상태, 시간은 대화 둘 이상일 때. 규칙은 `.claude/skills/calcifer-folder-list` | 장면 `pnpm shots 폴더-묶음`, 견본 2절 「폴더 묶음」(이슈 366) |
| 대화 줄 한 줄(이슈 372) | `ui/src/lib/Sidebar.svelte` `.open`·`.svc`·`.model`·`.time`·`.grip`, `rowline.ts` | 상태 아이콘 · 서비스 아이콘(12) · 제목(text-2, 새 답 700) · 모델(fs-tiny text-3, 고른 모델만) · 새 답 점 · 시간(fs-tiny text-3, 작업 중 '2/4' primary). 상태 글은 툴팁·화면 읽기. 기본·호버(⋯ 가 시간 자리)·고름·새 답. 목록 폭 300(끌어서 220~420), 작은 창 236, 260 미만이면 모델 숨김 | 장면 `pnpm shots 폴더-묶음`·`목록-상태`, 견본 2절 |
| 말풍선 | `#bubble` + `#meta` | 하나 | "대화" |
| 보고 카드 | `#report[kind=""/"plan"/"error"]` | 단계 보고·변경 계획·오류 | "보고 카드" |
| 안내 띠 | `#notice` + `#code`(명령) | 설치 필요·로그인 필요. 띠가 보이면 추천 카드는 숨김 | "안내 띠" |
| 변경 되돌리기 | `QPushButton`(진행 줄 오른쪽) | 되돌릴 사본이 있을 때만 보임, 진행 중엔 숨김 | "버튼" |
| 진행 줄 | `#progress[state=""/"busy"/"error"]` + 세부 `#muted` | 대기·진행·오류 | "진행 줄" |

## 화면 (견본 3절)
- 첫 화면, 대화 중, 가장 작은 창(890×570)+긴 폴더 이름. 캡처는 `docs/design/screens/`.
