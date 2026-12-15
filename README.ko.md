<p align="center"><img src="assets/calcifer.png" width="120" alt="Calcifer"></p>

<h1 align="center">Calcifer · 캘시퍼</h1>

<p align="center">터미널을 처음 보는 사람을 위한 Claude Code·Codex 작업실입니다.<br>
폴더를 고르고, 하고 싶은 일을 평소 말로 적고, 계획을 확인한 뒤 바꿀지 정합니다.</p>

<p align="center"><a href="README.md">English</a> · <b>한국어</b></p>

<p align="center">
  <a href="https://github.com/ESeungJun/calcifer/releases/latest/download/Moru-mac-apple-silicon.dmg"><b>⬇ Mac (Apple 칩) 내려받기</b></a> ·
  <a href="https://github.com/ESeungJun/calcifer/releases/latest/download/Moru-mac-intel.dmg"><b>⬇ Mac (Intel) 내려받기</b></a><br>
  <a href="https://github.com/ESeungJun/calcifer/releases/latest/download/Moru-windows.zip"><b>⬇ Windows 내려받기</b></a><br>
  <sub>Mac: 서명·공증 완료 · Windows: 아직 서명 전 · <a href="https://github.com/ESeungJun/calcifer/releases">모든 릴리스</a></sub>
</p>

<p align="center"><img src="docs/images/hero.png" width="100%" alt="Calcifer: 가게 소개 글을 다듬어 달라는 요청과, 확인할 명령을 적고 승인을 기다리는 변경 계획"></p>

---

AI 코딩 도구는 이미 작은 웹페이지를 만들거나 매주 하는 엑셀 정리를 자동으로 해 줄 수 있습니다.
어려운 건 요청 바깥의 일입니다. 터미널, 모델 이름, 어느 폴더가 바뀌는지 모르는 불안,
"이 MCP 서버를 설정에 넣으세요" 같은 준비 과정이 그렇습니다.

Calcifer 는 AI 코딩 작업 도구의 익숙한 틀(왼쪽 대화 목록, 가운데 작업, 아래 입력과 모델 선택)은 그대로 두고,
기능을 늘리기보다 개발자가 아닌 사람이 한 단계씩 쉽게 쓸 수 있는 데 힘을 씁니다.

## 이렇게 씁니다

1. Claude Code 또는 Codex CLI 를 한 번 설치하고 로그인합니다. Calcifer 는 이미 있는 계정을 씁니다.
2. 새 대화에서 믿을 수 있는 폴더를 고릅니다. 처음에는 빈 폴더를 권합니다.
3. "카페 메뉴판을 만들려면 어떤 도구가 좋을까?"처럼 묻거나 "이 폴더에 메뉴판 웹페이지를 만들어 줘"처럼 요청합니다. 보내기는 Ctrl+Enter(Mac 은 ⌘+Return)입니다.
4. Calcifer 가 변경 계획과 폴더를 먼저 보여 줍니다. **변경 시작**을 누르기 전에는 파일이 바뀌지 않습니다.
5. 끝나면 만들어지거나 바뀐 파일을 보고, 열어 보고, 원하지 않는 것만 골라 되돌립니다.

## 기능

**입력창 하나** — 모드를 고르지 않습니다. 모호한 요청은 질문으로 돌아오고, 기술 선택은 추천안 하나와 이유를 먼저 보여 줍니다.

**승인한 뒤에만 변경** — 질문할 때는 읽기만 합니다. 파일 쓰기와 연결한 서비스에서 바꾸거나 보내는 일은 변경 계획을 승인한 뒤에만 합니다.

**골라서 되돌리기** — 변경마다 요약과 바뀐 파일이 남습니다. 전부 또는 일부만 되돌릴 수 있고, 내가 직접 고친 내용은 지켜집니다.

**붙여 넣기로 도구 연결** — 사이트가 알려 준 설정(JSON, `npx …` 명령, 주소)을 그대로 붙여 넣고 열쇠 칸만 채웁니다. 저장하기 전에 직접 켜 보고 할 수 있는 일을 보여 줍니다.

<p align="center"><img src="docs/images/connect.png" width="720" alt="설정 › 도구 연결: 설정을 붙여 넣는 칸, 도구 3개가 확인된 노션 연결, 열쇠 칸만 남은 구글 드라이브 연결"></p>

**스킬·에이전트 점검** — Claude Code 에 깔린 스킬·에이전트를 보여 주고, AI 가 쓰지 못할 만한 곳을 쉬운 말로 알려 줍니다. 만들고 싶은 일을 적으면 스킬·에이전트·도구 연결·자동 작업 중 무엇으로 만들지 추천합니다.

<p align="center"><img src="docs/images/skills.png" width="720" alt="설정 › 스킬·에이전트: 만들고 싶은 일을 적는 칸과, 설명이 빠진 스킬에 고칠 점을 붙인 목록"></p>

**쓸수록 맞춰짐** — "앞으로 설명은 짧게 해 줘"처럼 말하면 기억해 다음 요청부터 반영합니다. 기억한 것은 설정에서 보고, 고치고, 지우거나 끌 수 있습니다. 기억은 이 컴퓨터에만 저장되고 요청할 때 고른 AI 서비스에만 함께 보내집니다.

<p align="center"><img src="docs/images/memory.png" width="720" alt="설정 › 기억: 취향 기억하기 스위치와 고치거나 지울 수 있는 기억한 취향 두 개"></p>

**결과만 공유** — 고른 파일만 zip 으로 묶습니다. 대화와 개인 설정은 기본으로 빠집니다.

## 설치

| | |
|---|---|
| Mac | dmg 를 열고 Calcifer 를 응용 프로그램 폴더로 끌어다 놓습니다. Apple 칩(M1~M4)인지 Intel 인지는  메뉴 → 이 Mac에 관하여에서 볼 수 있습니다. |
| Windows | 압축을 풀고 `Moru-setup.exe` 로 설치합니다. 아직 서명 전이라 SmartScreen 이 막으면 **추가 정보 → 실행**을 누릅니다. |

Claude Code 또는 Codex CLI 를 설치하고 로그인해 두어야 합니다. Calcifer 는 AI 계정을 만들거나 CLI 를 설치해 주지 않습니다.
개발 요청은 AI 를 여러 번 부르므로 요금이나 사용량이 듭니다.
시작하기 전에 중요한 자료를 백업해 주세요. 중지해도 이미 바뀐 파일은 남습니다.

## 만든 재료

엔진은 Rust, 창은 Tauri 2, 화면은 Svelte 5 + TypeScript 로 만듭니다. Mac 판은 GitHub Actions 에서 서명·공증합니다. 1.x(Python) 에서 쓰던 대화 기록은 2.0 에서 그대로 열립니다.

Claude Code 와 함께 만들었습니다.

## 개발

Rust(stable)·Node 24·pnpm 이 필요합니다.

```sh
pnpm install
pnpm tauri dev          # 개발 버전 창
cargo test --workspace  # 엔진 시험
pnpm test && pnpm check # 화면 시험·타입 검사
```

OS 마다 따로 빌드합니다. 서명한 릴리스는 [배포 절차](docs/배포.md)를 따릅니다.
[협업 규칙](AGENTS.md) · [제품 목표](docs/기획서.md) · [구조](docs/설계서.md) · [작업 기록](docs/HANDOFF.md)

## 브랜치

`main` 이 통합 기준입니다. 작업은 짧은 `feat/` `fix/` `docs/` `chore/` 브랜치에서 하고 PR 로 squash 병합합니다. 릴리스 태그는 `vX.Y.Z` 입니다.
