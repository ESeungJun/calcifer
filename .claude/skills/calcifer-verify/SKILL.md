---
name: calcifer-verify
description: Calcifer 화면·동작을 확인하는 순서. 사용자 화면·마우스를 쓰지 않고 화면 밖 장면 캡처(pnpm shots) → 정렬 수치 점검(--align) → 필요할 때만 화면 밖 실제 앱(CALCIFER_OFFSCREEN) 순으로 보고, 못 한 확인은 못 했다고 적는다. Calcifer 에서 화면을 고친 뒤, "화면 확인", "캡처해 봐", "앱에서 돼?", 전후 비교 캡처를 찍을 때 쓴다.
---

# calcifer-verify

Calcifer 는 데스크톱 앱만 지원해요(웹 판 없음). 확인은 사용자 맥북 화면·마우스·키보드를 쓰지 않고 해요(2026-12-14·15 사용자). 도구 선택의 근거와 이력은 `docs/도구.md` 「화면 확인·캡처」 줄이 원본이에요. 이 스킬은 그 순서만 묶어요.

## 1. 무엇을 확인하나 고르기

| 바뀐 것 | 할 것 |
|---|---|
| 화면 배치·색·글자(Svelte) | 2절 장면 캡처 |
| 아이콘·글자 줄 맞춤 | 2절 + `--align` |
| 엔진 동작(승인·되돌리기·동시 실행) | `cargo test --workspace`(가짜 CLI 시험 `crates/calcifer-core/tests/fake_cli.rs`) |
| OS 창(알림·저장 창·메뉴 막대)·실제 흐름 | 3절 화면 밖 실제 앱 |
| 포커스·실제 클릭이 있어야만 되는 것 | 하지 않음. 4절 |

## 2. 화면 밖 장면 캡처

```bash
pnpm shots [장면 이름 일부] [--out 폴더]      # 기본 .work/shots/<날짜-시각>, 창 크기 3개
pnpm shots [장면] --size 2200x1200             # 그 크기 하나만(큰 모니터에서 쏠림 확인, 이슈 389)
pnpm shots --align                            # 아이콘과 옆 글자의 세로 가운데가 0.5px 넘게 어긋난 곳을 줄로 알림
```
- 맥 앱 창과 같은 WebKit 으로 화면 밖에서 그려요. 화면이 잠겨 있어도 돼요.
- 장면은 `scripts/verify/scenes.mjs`, 대화 자료는 진짜 엔진이 만든 `scenes/base.json`. 새 화면이면 장면을 더해요.
- 전후 비교는 고치기 전에 "전"을 먼저 찍어요(`before-after`). 결과물은 `~/Documents/검토요청/calcifer/YYYY-MM-DD_<작업>/`.

## 3. 화면 밖 실제 앱 (필요할 때만)

```bash
CALCIFER_OFFSCREEN=1 pnpm tauri dev           # 개발 버전만. 창이 화면 밖에 포커스 없이 떠요
```
- 조작은 `orca computer`(접근성, 백그라운드), 캡처는 그 창 캡처나 `screencapture -x -o -l<창 번호>`. 창 번호는 화면 밖 창까지 보는 CGWindowList 로 찾아요(이 맥에는 `.work/dev/winid.js` 가 있지만 저장소에는 없어요).
- 가짜 `claude` 로 유료 호출 없이: `scripts/verify/fake_claude.sh`, 따로 된 HOME·PATH 로(`docs/시나리오.md` 머리의 「확인」 줄과 실행 예).
- 하지 않는 것: 창을 앞으로 가져오기(AXRaise·activate), 실제 마우스 이벤트, 크롬으로 개발 서버(localhost:1420) 열기.
- 사용자가 켜 둔 앱(설치본 Calcifer, 사용자가 쓰는 개발 버전 창)은 캡처·조작하지 않아요. 창은 창 번호로 골라요(앱 이름으로 찾으면 사용자 창이 잡혀요, 실수 기록 2026-12-14).

## 4. 못 한 확인

포커스·실제 클릭이 있어야만 되는 확인(입력칸 포커스, 알림 누르기)은 하지 않아요. 보고에 "확인 못 함: 무엇·왜"로 적고, 그걸 다룰 도구를 설치할지 사용자에게 먼저 물어요.

## 5. 끝나면

- 단계 개발이 끝나 보고할 때는 `CLAUDE.md` 대로 개발 버전을 띄워 두고 "띄워 둠"을 적어요.
- 한 번 확인한 흐름은 `scripts/verify/` 에 남겨 다음부터 다시 돌려요(`scripts/verify/README.md`).
