# Claude Code 시작점

@AGENTS.md

먼저 docs/HANDOFF.md에서 현재 브랜치, 검증 범위와 다음 작업을 확인한다. 구조를 처음 볼 때는 docs/구현도.md(구성도·요청 흐름·모듈 지도·데이터 위치)부터 읽는다. 사용자 흐름을 바꾸기 전에 docs/기획서.md를, 실행 경로나 파일 권한을 바꾸기 전에 docs/설계서.md를 읽는다. 제품에 내장된 AI 역할 프롬프트는 crates/calcifer-core/src/engine.rs 에 있다. 이 문서의 지침은 저장소를 개발하는 협업자용이다.

## Claude 작업 방식

- 화면·동작 확인은 `.claude/skills/calcifer-verify` 순서를 따른다. 사용자 화면·마우스는 쓰지 않는다.
- 화면 구성·디자인을 바꾸는 요청(버튼감·색·배치 같은 겉모양 손질 포함)은 CSS 를 고치기 전에 `docs/도구.md` 「디자인 점검·화면 구성」 순서(design-system 절차 + impeccable 진단 → 시안 확인 → 구현)를 따른다. 강조색은 상태 표시에만(RULES 20, 2026-12-21 사용자).
- 폴더별로 대화·작업을 보여 주는 목록(왼쪽 목록 등)을 만들거나 고칠 때는 `.claude/skills/calcifer-folder-list` 의 묶기·배치 규칙을 따른다(이슈 363).
- 한 단계 개발이 끝나 보고할 때(머지·보고 직전) 개발 버전을 띄워 둔다. 저장소 루트에서 `pnpm tauri dev` 를 백그라운드로 돌리고(로그 `.work/dev/tauri-dev.log`), 창이 뜬 것을 확인한 뒤 보고에 "띄워 둠"을 적는다. 이미 자기가 띄운 개발 버전이 있으면 닫고 새로 띄운다. 사용자가 켜 둔 설치본은 건드리지 않는다(2026-12-14 사용자).
- 이름은 Calcifer(2026-12-15 Moru 에서 바꿈)다. 로컬 폴더(`~/Desktop/Claude Project/calcifer`)와 GitHub 저장소(`ESeungJun/calcifer`), 검토 결과물 폴더(`~/Documents/검토요청/calcifer/`)도 같은 이름이다(2026-12-18 폴더 이름 바꿈).
