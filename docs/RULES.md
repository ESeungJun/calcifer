# 코드 규칙표

> 이 저장소 고유 규칙(브랜치·PR·완료 기준)은 `AGENTS.md` 가 원본이에요. 이 표는 그중 장치로 막는 코드 규칙만 모아요. 검사기 `check-tokens.sh` 는 이 저장소에서 `py`·`pyw` 도 보도록 넓혔어요.

이 저장소의 코드 규칙마다 무엇이 막는지 적는다. 장치가 없으면 `글` 이라고 그대로 적는다.
`scripts/harness/check-rules.sh` 가 적힌 장치·시험 파일이 실제로 있는지, 장치에 시험이 있는지 확인한다(CI 에서도 돈다).

규칙이 생기는 곳은 세 군데다.
- **설계서**: `docs/설계서.md` "구조 규칙" 표(`S1`, `S2` …: 의존 방향, 모듈 경계, 금지 API). 출처 칸에 `설계서 S1` 처럼 ID 를 적는다. 빠진 ID 가 있으면 check-rules 가 실패한다. 구현 하네스를 깔 때 몇 개를 바로 장치로 만든다.
- **리뷰 지적**: review-all·사람 리뷰에서 같은 지적이 두 번 나오면 여기에 올린다.
- **사용자 지적**: 사용자가 같은 실수를 두 번 짚으면 여기에 올린다.

경로는 백틱으로 감싸고 `/` 나 `.` 이 들어가게 쓴다(예: `lint.config.js`, `tests/rule1.test.ts`). 칸 안에 세로선을 쓰려면 `\|`.

장치로 만드는 순서: 코드 구조·타입으로 아예 못 하게 → 린트 규칙 → 테스트 → CI → 그래도 판단이 필요하면 글.
새 장치는 **과거 실수를 시험으로 먼저 넣어 실패하는 것을 확인한 뒤** 만든다.

| 번호 | 규칙 | 출처 | 장치 | 시험 | 메모 |
|---|---|---|---|---|---|
| 1 | 화면이 아닌 모듈은 PySide6 를 가져오지 않는다 | 설계서 S1 | `test_structure.py` | `test_structure.py` | 시험이 곧 장치(unittest) |
| 4 | AI CLI 호출은 engine.py 한 곳에서만 | 설계서 S2 | `test_structure.py` | `test_structure.py` | |
| 6 | 대화 기록 읽기·쓰기는 store.py 한 곳에서만 | 설계서 S5 | `test_structure.py` | `test_structure.py` | 화면 모듈은 json 을 가져오지 않음 |
| 5 | 파일을 쓰는 단계는 승인 뒤에만 돈다 | 설계서 S3 | `test_engine.py` | `test_engine.py` | Request.test_decline·test_approve |
| 2 | 색은 디자인 토큰으로만 쓴다(하드코딩 금지) | 설계서 S4 | `scripts/harness/check-tokens.sh` | `scripts/harness/tests/check-tokens.test.sh` | 2.0 토큰 원본은 `ui/src/tokens.css`(svelte·css 도 검사). 토큰 원본·기준선은 `scripts/harness/tokens.allow`(기존 위반은 `check-tokens.sh --baseline` 으로 옮김). 화면이 없는 저장소는 이 줄, CI 단계, `check-tokens.sh`·`tokens.allow`·`tests/check-tokens.test.sh` 를 지운다 |
| 3 | 기능 지도의 코드·확인 스크립트·시나리오가 실제로 있다 | qa-check | `scripts/harness/check-map.sh` | `scripts/harness/tests/check-map.test.sh` | 지도는 `docs/기능지도.md`, 확인 스크립트는 `scripts/verify/` |
| 8 | 화면 시험은 뒤 작업을 시간으로 기다리고, 작업 중인 창은 닫지 않는다 | 리뷰 2026-12-13 #54·#67 | `test_kit.py` | `test_screen.py` | 공통 도우미 `idle`(시간으로 기다림)·`settle`·`close`(15초 안에 끝나지 않으면 닫지 않고 바로 실패, #74). 시험 파일에 대기 반복을 직접 쓰지 않는다. test_screen Helpers.test_close_refuses_busy 가 지킨다 |
| 7 | 화면 글자가 잘리거나 위젯이 창 밖으로 나가지 않는다(메인 창 세 크기·대화상자) | 사용자 2026-12-13 #49 | `test_layout.py` | `test_layout.py` | 새 창·대화상자를 만들면 `test_layout.Layout` 에 상태를 더한다. 대화상자는 창 높이가 그 폭에서 필요한 높이 이상인지도 본다(#73). 새 대화상자는 `fitbox.FitDialog` 를 이어받는다. 검사기 자체는 test_detector_catches_squeezed_button 이 지킨다 |
| 9 | AI 답은 마크다운 변환기(`markdown.rs`)를 거친 HTML 만 화면에 넣는다(원문 HTML 을 그리지 않음) | 설계서 S6 | `scripts/harness/check-security.sh` | `scripts/harness/tests/check-security.test.sh` | `{@html}` 은 `ui/src/Markdown.svelte` 에서만, `innerHTML` 대입 금지. 변환 규칙(원문 HTML·링크 거르기)은 P1 에서 `markdown.rs` cargo test 로 더함. 1·4번의 2.0 판은 10·11번. 3·5·6번은 해당 기능을 옮기는 단계(P1·P2)에서 cargo test 로 |
| 10 | (2.0) 엔진 crates/moru-core 는 tauri 에 기대지 않는다 | 설계서 S1 | `scripts/harness/check-rust.sh` | `scripts/harness/tests/check-rust.test.sh` | 1번의 2.0 판. Cargo.toml 의 모든 표기(`tauri.workspace`·`[dependencies.tauri]`·`package = "tauri"`), cargo 가 있으면 `cargo tree` 로 간접 의존, 코드의 `tauri::` 를 본다. CI 는 rust 작업에서 돈다 |
| 11 | (2.0) 프로세스는 engine·mcpprobe·gitview 에서만 띄운다 | 설계서 S2 | `scripts/harness/check-rust.sh` | `scripts/harness/tests/check-rust.test.sh` | 4번의 2.0 판. `process::Command`(별칭 가져오기 포함)·`Command::new` 를 찾고, 주석·문자열 속은 보지 않는다. 허용: `crates/moru-core/src/engine`·`mcpprobe`·`gitview`(파일 또는 폴더, gitview 는 읽기 전용 git·gh 만), 엔진 통합 시험 `crates/moru-core/tests/`(가짜 CLI). shell 플러그인 의존은 어디서든 금지 |
| 12 | (2.0) 웹뷰 보안 기본값: CSP 를 끄지 않고 `unsafe-eval`·바깥 주소를 넣지 않으며, capabilities 는 허용 목록(`core:default`) 안에서만, `remote` 금지 | 리뷰 2026-12-14 #102 | `scripts/harness/check-security.sh` | `scripts/harness/tests/check-security.test.sh` | 설계서 「신뢰 경계」. 권한을 더하면 검사기의 `allow_perms` 와 설계서를 같은 PR 에서 고친다. 창 이동 막기는 `src-tauri/src/lib.rs` 의 `is_app_url` 시험(cargo test)이 지킨다 |

## 실수 기록

`mistake-guard` 스킬로 적는다. 같은 꼴이면 횟수만 올린다. 횟수가 2 이상이면 표 번호(위 표의 번호)나 `보류: 이유` 를 적는다. 비면 `check-rules.sh` 가 실패한다.

| 날짜 | 실수 | 어디서 발견 | 횟수 | 표 번호 |
|---|---|---|---|---|
| 2026-12-13 | 화면 시험이 보낸 요청의 작업 스레드가 끝나기 전에 창을 닫아 '작업 중' 확인 창이 떠 CI 단위 시험이 10분 넘게 멈춤(빠른 맥에서는 통과). 로그인 확인 결과에도 기대고 있었음 | PR #54 CI(mac), PR #66 CI(mac, #67 되돌리기 시험) | 2 | 8 |
| 2026-12-14 | 2.0 시험 앱 창을 창 주인 이름(Moru)으로 찾다가 사용자가 켜 둔 1.x Moru 창(대화 내용 포함)을 캡처함. 바로 지움 | 캡처 확인(#102) | 1 | |
