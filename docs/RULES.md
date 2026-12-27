# 코드 규칙표

> 이 저장소 고유 규칙(브랜치·PR·완료 기준)은 `AGENTS.md` 가 원본이에요. 이 표는 그중 장치로 막는 코드 규칙만 모아요. 1.x 파이썬 판 규칙(1·4·7·8번)은 2.0 출시 때 파일과 함께 지웠어요(#108).

이 저장소의 코드 규칙마다 무엇이 막는지 적는다. 장치가 없으면 `글` 이라고 그대로 적는다.
`scripts/harness/check-rules.sh` 가 적힌 장치·시험 파일이 실제로 있는지, 장치에 시험이 있는지 확인한다(CI 에서도 돈다).

규칙이 생기는 곳은 세 군데다.
- **설계서**: `docs/설계서.md` "구조 규칙" 표(`S1`, `S2` …: 의존 방향, 모듈 경계, 금지 API). 출처 칸에 `설계서 S1` 처럼 ID 를 적는다. 빠진 ID 가 있으면 check-rules 가 실패한다. 구현 하네스를 깔 때 몇 개를 바로 장치로 만든다.
- **리뷰 지적**: 이 저장소에만 있는 지적은 한 번이라도 `docs/리뷰기준.md` 에 쌓고, 같은 지적이 두 번 나오면 여기에 올린다.
- **사용자 지적**: 사용자가 같은 실수를 두 번 짚으면 여기에 올린다.

경로는 백틱으로 감싸고 `/` 나 `.` 이 들어가게 쓴다(예: `lint.config.js`, `tests/rule1.test.ts`). 칸 안에 세로선을 쓰려면 `\|`.

장치로 만드는 순서: 코드 구조·타입으로 아예 못 하게 → 린트 규칙 → 테스트 → CI → 그래도 판단이 필요하면 글.
새 장치는 **과거 실수를 시험으로 먼저 넣어 실패하는 것을 확인한 뒤** 만든다.

| 번호 | 규칙 | 출처 | 장치 | 시험 | 메모 |
|---|---|---|---|---|---|
| 26 | 다른 AI 의 안전 점검과 의견 묻기가 실패하거나 멈춰도 만든 일의 성공·실패와 한도 카드는 `check_ai` 가 `null` 일 때와 같다 | 설계서 S11(이슈 482) | `crates/calcifer-core/tests/cross_check.rs` | `crates/calcifer-core/tests/cross_check.rs` | 점검한 AI 의 한도로 한도 카드가 생기지 않아요 |
| 25 | 설정(`check_ai`)으로 바꾼 안전 점검은 고른 AI 하나로만 하고, 읽기만 하며 Calcifer 의 도구 연결·허락한 명령과 허락 글·스킬을 받지 않는다 | 설계서 S10(이슈 482) | `crates/calcifer-core/tests/cross_check.rs`, `scripts/harness/check-handoff.sh` | `crates/calcifer-core/tests/cross_check.rs`, `scripts/harness/tests/check-handoff.test.sh` | 다른 AI 의 지적 뒤 첫 변경은 "믿고 맡기기"여도 계획을 보여 줘요 |
| 24 | 자동으로 다른 AI 에 넘기는 것은 방금 한도로 끝난 일을 한 번, 설정 화면에서 고른 AI 하나로만 한다. `auto_handoff` 는 정한 파일에만 둔다 | 설계서 S9(이슈 481) | `scripts/harness/check-handoff.sh` | `scripts/harness/tests/check-handoff.test.sh`, `crates/calcifer-core/tests/handoff.rs` | 켜지면 대화와 파일이 묻지 않고 다른 회사로 가요. 휴대폰·메신저·팀 설정에서 바꾸는 길을 만들지 않아요 |
| 23 | 이어받은 차례는 앞 AI 에게 한 허락을 물려받지 않고 파일을 바꾸기 전에 다시 묻는다 | 설계서 S8(이슈 481) | `crates/calcifer-core/tests/handoff.rs` | `crates/calcifer-core/tests/handoff.rs` | '믿고 맡기기'여도 물어요 |
| 22 | 이어받기로 보낼 글은 엔진이 기록에서 만들고, 화면이 보낸 글은 받지 않는다 | 설계서 S7(이슈 481) | `src-tauri/src/handoff.rs` | `src-tauri/src/handoff.rs` | 모르는 칸이 있으면 거절해요(`handoff_input_takes_no_text`) |
| 21 | 화면을 덮는 창은 `ui/src/lib/Dialog.svelte` 로만 만들고, 덮개·초점·Esc·바깥 누르기를 화면마다 다시 적지 않는다. 확인 상자의 '예'에는 처음 초점을 두지 않는다 | 이슈 427(같은 코드가 15곳에 복사돼, 창 장면 31개 중 12개는 열려도 초점이 안으로 가지 않음) | `ui/src/dialogs.test.ts` | `ui/src/dialogs.test.ts`, `ui/src/lib/modal.test.ts` | 상자 없는 덮개(사진 크게 보기 `Thumb`)와 좁은 창에서만 대화를 덮는 오른쪽 패널(`RightPanel`)이 예외이고 초점은 같은 `modal` 을 쓴다. 패널은 옆 칸 방식(`modal(…, true)`)이라 늘 다른 창 아래이고, 초점이 패널 안에 있을 때만 Esc·Tab 을 받는다 |
| 20 | 강조색(`--accent`·`--accent-soft`)은 상태·뜻이 있는 작은 표시(꼬리표·점·스위치·진행 막대·고른 칸)에만 바탕으로 쓰고, 제목 띠·카드 바탕을 꾸미는 데 깔지 않는다 | 이슈 431(사용자 2026-12-21 "억지로 색상 쓰지마") | `ui/src/colors.test.ts` | `ui/src/colors.test.ts` | 시험을 넣을 때 있던 자리는 BASELINE(전체 점검 때 줄일 대상). 새 자리는 무채색으로 되는지 먼저 본다 |
| 19 | 단추 모양(색·테두리·그림자·굵기·투명도)은 `ui/src/base.css` 의 공용 `.btn`·`.btn.primary`·`.btn.ghost`·`.btn.primary.danger` 에서만 정하고, 크기도 보통·`.s`·`.l` 셋만 쓰고(이슈 483), 화면 코드는 놓는 자리(flex·margin·width)만 정한다. 불꽃색(`--action`) 단추도 공용 `.btn.primary` 로만 만든다 | 이슈 431(같은 규칙이 32곳에 복사돼 모양이 갈라짐), 483(크기만 풀어 줬더니 높이가 여섯 가지가 됨) | `ui/src/buttons.test.ts` | `ui/src/buttons.test.ts` | 위험 단추의 빨간 글자(`.btn.danger` color)만 예외. 주 행동 색은 `--action` |
| 6 | 기록 파일(대화·화면 설정) 읽기·쓰기는 `store.rs` 한 곳에서만 | 설계서 S5 | 글 | | 1.x 의 `store.py` 규칙을 이었어요. 1.x 기록 호환은 `crates/calcifer-core/tests/legacy_records.rs` 가 지켜요 |
| 5 | 파일을 쓰는 단계는 승인 뒤에만 돈다 | 설계서 S3 | `crates/calcifer-core/tests/fake_cli.rs` | `crates/calcifer-core/tests/fake_cli.rs` | approval_declined_keeps_files(가짜 CLI 로 거절하면 폴더가 그대로인지) |
| 2 | 색은 디자인 토큰으로만 쓴다(하드코딩 금지) | 설계서 S4 | `scripts/harness/check-tokens.sh` | `scripts/harness/tests/check-tokens.test.sh` | 2.0 토큰 원본은 `ui/src/tokens.css`(svelte·css 도 검사). 토큰 원본·기준선은 `scripts/harness/tokens.allow`(기존 위반은 `check-tokens.sh --baseline` 으로 옮김). 화면이 없는 저장소는 이 줄, CI 단계, `check-tokens.sh`·`tokens.allow`·`tests/check-tokens.test.sh` 를 지운다 |
| 3 | 기능 지도의 코드·확인 스크립트·시나리오가 실제로 있다 | qa-check | `scripts/harness/check-map.sh` | `scripts/harness/tests/check-map.test.sh` | 지도는 `docs/기능지도.md`, 확인 스크립트는 `scripts/verify/` |
| 9 | AI 답은 마크다운 변환기(`markdown.rs`)를 거친 HTML 만 화면에 넣는다(원문 HTML 을 그리지 않음) | 설계서 S6 | `scripts/harness/check-security.sh` | `scripts/harness/tests/check-security.test.sh` | `{@html}` 은 `ui/src/Markdown.svelte` 에서만, `innerHTML` 대입 금지. 변환 규칙(원문 HTML·링크 거르기)은 P1 에서 `markdown.rs` cargo test 로 더함. |
| 10 | 엔진 crates/calcifer-core 는 tauri 에 기대지 않는다 | 설계서 S1 | `scripts/harness/check-rust.sh` | `scripts/harness/tests/check-rust.test.sh` | Cargo.toml 의 모든 표기(`tauri.workspace`·`[dependencies.tauri]`·`package = "tauri"`), cargo 가 있으면 `cargo tree` 로 간접 의존, 코드의 `tauri::` 를 본다. CI 는 rust 작업에서 돈다 |
| 11 | 프로세스는 `engine/proc.rs` 한 곳에서만 만들고 띄운다(이슈 430) | 설계서 S2 | `scripts/harness/check-rust.sh` | `scripts/harness/tests/check-rust.test.sh` | `process::Command`(별칭 가져오기 포함)·`Command::new`·`.spawn()`·`.output()` 을 찾고, 주석·문자열 속은 보지 않는다. 허용: `crates/calcifer-core/src/engine/proc.rs`, 엔진 통합 시험 `crates/calcifer-core/tests/`(가짜 CLI). shell 플러그인 의존은 어디서든 금지 |
| 12 | 웹뷰 보안 기본값: CSP 를 끄지 않고 `unsafe-eval`·바깥 주소를 넣지 않으며, capabilities 는 허용 목록(화면이 쓰는 core 권한, `core:default`·`core:tray`·`core:menu` 제외, #155) 안에서만, `remote` 금지 | 리뷰 2026-12-14 #102 | `scripts/harness/check-security.sh` | `scripts/harness/tests/check-security.test.sh` | 설계서 「신뢰 경계」. 권한을 더하면 검사기의 `allow_perms` 와 설계서를 같은 PR 에서 고친다. 창 이동 막기는 `src-tauri/src/lib.rs` 의 `is_app_url` 시험(cargo test)이 지킨다 |
| 13 | 의존성은 알려진 취약점·허용 밖 라이선스·crates.io 밖 출처가 없어야 한다 | 사용자 2026-12-15 | `scripts/harness/check-deps.sh` | `scripts/harness/tests/check-deps.test.sh` | 설정 `deny.toml`(cargo-deny). 쓰지 않는 길의 알림은 이유와 함께 `ignore` 에. CI 는 rust 작업에서 설치해 돌린다. 로컬은 `cargo install cargo-deny --locked` |
| 14 | 문서가 코드 전환을 따라오고, 실수 기록이 멈추지 않는다(경고) | keel #108·#110 | `scripts/harness/check-drift.sh` | `scripts/harness/tests/check-drift.test.sh` | 문서를 고친 뒤 새 폴더, 규칙표 뒤 fix 커밋 10개 초과, 같은 범위 fix 3번을 알림. 관계없는 폴더는 `scripts/harness/drift.ignore`. review-all 이 리뷰 시작 때 돌림 |
| 16 | 화면 글은 `t("…")`(목록은 `tk`)로 감싸고 영어 사전에 함께 넣는다 | 이슈 246 | `scripts/harness/check-i18n.sh` | `scripts/harness/tests/check-i18n.test.sh` | 한국어 문장 자체가 키(gettext 방식). 사전은 `ui/src/i18n/en/<영역>.ts`. 번역하면 안 되는 글(엔진 값과 비교, AI 에게 보내는 지시)은 그 줄이나 윗줄에 `// i18n-ok: 이유`. CI 는 rust 작업(pnpm install 뒤) |
| 17 | 엔진이 사용자에게 보이는 글은 `tr!("…")` 로 감싸고 영어 사전에 함께 넣는다. 화면은 엔진 글을 글자로 비교하지 않는다 | 이슈 246 | `scripts/harness/check-i18n-rust.sh` | `scripts/harness/tests/check-i18n-rust.test.sh` | 사전은 `crates/calcifer-core/src/i18n/en/<영역>.rs`. AI 지시·화면이 비교하는 값·로그는 줄 끝 `// i18n-ok: 이유`, 여러 줄은 `// i18n-ok-begin/end`. 화면이 엔진 실패 종류를 알아야 하면 표시·칸으로 보낸다(GitErr.handoff, SetupState.cancellable) |
| 18 | 사용자에게 보이는 글은 낱말 표의 말을 쓴다(더하기·단추·허락·그만두기·갈래 같은 옛 낱말 금지) | 이슈 357, 사용자 2026-12-18 | `scripts/harness/check-words.sh` | `scripts/harness/tests/check-words.test.sh` | 표는 `docs/design/DESIGN_SYSTEM.md`. 화면·엔진 영어 사전의 키를 본다. 그대로 둘 문장은 이유와 함께 `scripts/harness/words.allow` |
| 15 | CI 자리가 하네스 검사·시험을 다 부른다 | keel #121 | `scripts/harness/check-ci.sh` | `scripts/harness/tests/check-ci.test.sh` | CI 자리는 `.github/workflows/desktop.yml` 의 harness 작업(check-rust·check-deps 는 rust 작업). 검사를 더하거나 CI 를 옮기면 같은 PR 에서 고친다 |

## 실수 기록

`mistake-guard` 스킬로 적는다. 같은 꼴이면 횟수만 올린다. 횟수가 2 이상이면 표 번호(위 표의 번호)나 `보류: 이유` 를 적는다. 비면 `check-rules.sh` 가 실패한다.

| 날짜 | 실수 | 어디서 발견 | 횟수 | 표 번호 |
|---|---|---|---|---|
| 2026-12-21 | 주황 외곽선을 빼 달라는 요청에 외곽선만 지우고 같은 주황을 제목 띠·카드 바탕·선택지 글자로 다시 깔았음(뜻 없는 장식 색) | 사용자(PR #437 검토, 스크린샷) | 2 | 20 |
| 2026-12-21 | 화면 UX/UI 전반 개편 요청을 겉모양 손질로 좁게 읽고, 디자인 절차(design-system)·디자인 점검 스킬 없이 토큰·CSS 부터 고침. 구성 진단·시안 확인 단계가 빠짐 | 사용자("디자인 체크용 스킬은 왜 안 썼어") | 1 | |
| 2026-12-15 | 화면 시험 이름·설명에 `#211`·`#214` 처럼 이슈 번호를 써서 check-tokens 가 3자리 hex 색으로 잡음 | check-tokens(PR #211, #214 작업 중) | 2 | 보류: check-tokens 가 이미 커밋 전에 막고, `#214` 는 진짜 색과 구별할 수 없음. 시험 글에는 `이슈 214` 로 쓴다 |
| 2026-12-13 | 화면 시험이 보낸 요청의 작업 스레드가 끝나기 전에 창을 닫아 '작업 중' 확인 창이 떠 CI 단위 시험이 10분 넘게 멈춤(빠른 맥에서는 통과). 로그인 확인 결과에도 기대고 있었음 | PR #54 CI(mac), PR #66 CI(mac, #67 되돌리기 시험) | 2 | 보류: 1.x 화면 시험과 함께 지움(8번, #108). 2.0 화면 시험은 vitest 라 창을 띄우지 않음 |
| 2026-12-14 | 2.0 시험 앱 창을 창 주인 이름(Moru)으로 찾다가 사용자가 켜 둔 1.x Moru 창(대화 내용 포함)을 캡처함. 바로 지움 | 캡처 확인(#102) | 1 | |
