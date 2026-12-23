<p align="center"><img src="assets/calcifer.png" width="120" alt="Calcifer"></p>

<h1 align="center">Calcifer · 캘시퍼</h1>

<p align="center">터미널을 한 번도 열어 보지 않은 사람을 위한 AI 작업실입니다.<br>
하고 싶은 일을 평소 말로 적고, 계획을 보고 고르고, 마음에 안 드는 것만 되돌립니다.</p>

<p align="center">
  <a href="https://github.com/ESeungJun/calcifer/releases/latest/download/Calcifer-mac-apple-silicon.dmg"><b>⬇ Mac (Apple 칩) 내려받기</b></a> ·
  <a href="https://github.com/ESeungJun/calcifer/releases/latest/download/Calcifer-mac-intel.dmg"><b>⬇ Mac (Intel) 내려받기</b></a> ·
  <a href="https://github.com/ESeungJun/calcifer/releases/latest/download/Calcifer-windows.zip"><b>⬇ Windows 내려받기</b></a><br>
  <sub>Mac: 서명·공증 완료 · Windows: 아직 서명 전 · <a href="https://github.com/ESeungJun/calcifer/releases">모든 릴리스</a></sub>
</p>

<p align="center"><a href="README.md">English</a> · <b>한국어</b></p>

<p align="center"><a href="docs/video/demo-ko.mp4"><img src="docs/images/demo-ko.gif" width="100%" alt="홈페이지에 겨울 메뉴를 넣어 달라고 하면 변경 계획과 지울 파일이 먼저 보이고, 번호로 고르면 일을 시작하고, 끝나면 바뀐 곳만 한 줄씩 보여 주는 화면"></a><br>
<sub>▶ <a href="docs/video/demo-ko.mp4">선명한 영상으로 보기 (MP4, 10초)</a></sub></p>

---

AI 코딩 도구는 이미 작은 홈페이지를 만들고, 매주 하는 엑셀 정리를 대신 해 줄 수 있습니다.
어려운 것은 요청 바깥의 일입니다. 터미널 설치, 모델 이름, "이 MCP 서버를 설정에 넣으세요" 같은 준비, 그리고 내 파일이 어떻게 바뀔지 모르는 불안이 그렇습니다.

Calcifer 는 그 바깥의 일을 맡습니다. Claude Code·Codex·Gemini CLI 를 그대로 쓰면서, 준비는 앱 안에서 끝내고 파일은 확인을 받은 뒤에 바꿉니다.

## 왜 Calcifer 인가

**개발자가 아닌데 내 진짜 파일을 AI 에게 맡겨야 한다면, 그때 쓰는 앱입니다.**
Claude 앱은 Claude 에 맞춰져 있고, Orca 는 터미널과 워크트리로 일하는 방식에 맞춰져 있습니다. Calcifer 는 그 사이에 있습니다.

### 1. 망쳐도 돌아옵니다

바꾸기 전에 폴더 사본을 떠 두고, 끝나면 폴더 전체를 비교합니다. 그래서 git 이 없는 평범한 폴더에서도, AI 가 명령을 돌려 바꾼 파일까지, 마음에 안 드는 것만 골라 되돌립니다.

### 2. AI 하나에 묶이지 않습니다

Claude Code, Codex, Gemini CLI 중 무엇을 골라도 확인하고 되돌리는 방법이 같습니다. 쓰던 AI 의 사용량이 떨어지면 입력창에서 다른 AI 로 바꿔 같은 대화를 이어 갑니다.

### 3. 코드를 읽지 않고 결정합니다

시작하기 전에는 무엇을 바꿀지 계획으로, 끝난 뒤에는 `3,800원 → 4,000원`처럼 바뀐 글로 보여 줍니다. 파일 지우기, 명령 실행, 연결한 서비스에 글 보내기는 '믿고 맡기기'로 바꿔도 먼저 묻습니다.

## 이렇게 씁니다

1. 앱을 열고 쓸 AI 를 고릅니다. 설치나 로그인이 안 되어 있으면 앱이 안내합니다.
2. 폴더를 고릅니다. 처음에는 빈 폴더를 권합니다.
3. "카페 메뉴판 페이지를 만들어 줘"처럼 적고 Enter 를 누릅니다(줄바꿈은 Shift+Enter).
4. 변경 계획을 보고 번호로 고릅니다. 계획을 고쳐 달라고 할 수도 있습니다.
5. 바뀐 곳을 보고, 결과를 열어 보고, 원하지 않는 파일만 되돌립니다.

## 기능

### 시작할 때

- **터미널 없이 설치**: AI 설치와 로그인을 앱 안의 버튼으로 합니다. 설치 파일은 공식 배포처에서 받고, 이미 깔아 둔 것이 있으면 그대로 씁니다.
- **계정 나눠 쓰기**: 회사 계정과 개인 계정을 두고 입력창에서 고릅니다.
- **기록은 내 컴퓨터에**: Calcifer 서버가 없습니다. 대화와 기억은 이 컴퓨터에 저장하고, 요청과 필요한 파일 내용만 고른 AI 서비스로 갑니다.

### 일을 맡길 때

- **입력창 하나**: 질문인지 작업인지 고르지 않습니다. 모호하면 AI 가 보기를 내고, 번호로 답합니다.
- **파일과 그림**: 사진, 엑셀, 워드 파일을 끌어다 놓습니다. 표와 엑셀은 앱 안에서 바로 봅니다.
- **여러 일 동시에**: 다른 폴더의 대화는 함께 돌고, 같은 폴더는 차례를 기다립니다. 다음 요청을 미리 적어 둘 수도 있습니다.
- **여러 안 받기**: 같은 요청을 폴더 사본에서 따로 하게 하고 마음에 드는 안만 넣습니다.
- **예약**: 정해진 시간마다 읽기만 하는 요청을 보냅니다.

### 나에게 맞출 때

- **기억**: "앞으로 설명은 짧게 해 줘"라고 하면 다음에도 그렇게 합니다. 설정에서 보고, 고치고, 끌 수 있습니다.
- **폴더 지침**: 폴더마다 지켜야 할 것을 적어 둡니다.
- **스킬·에이전트**: 이미 있는 스킬을 점검하고, 하고 싶은 일을 적으면 무엇을 만들면 좋을지 추천합니다.
- **화면 언어**: 한국어와 English 를 고릅니다.

### 바깥과 이을 때

- **도구 연결**: Notion·GitHub·Linear 는 AI 가 한 단계씩 안내합니다. 다른 도구는 사이트가 준 설정을 그대로 붙여 넣습니다. 도구마다 그냥 쓰기, 확인한 뒤에만, 막기를 고릅니다.

<p align="center"><img src="docs/images/connect-ko.png" width="760" alt="설정의 도구 연결 화면. Notion·GitHub·Linear 카드와 연결 설정을 붙여 넣는 칸"></p>

- **휴대폰에서 보기**: QR 을 찍으면 같은 와이파이의 휴대폰 브라우저에서 답을 읽고 계획에 답합니다. 파일 지우기 같은 일은 컴퓨터에서만 허락합니다. 모르는 사람과 함께 쓰는 와이파이에서는 켜지 마세요.
- **텔레그램**: 밖에서 일을 맡기고 답을 받습니다. 이때 AI 는 폴더를 읽기만 합니다.

<p align="center"><img src="docs/images/phone.png" width="520" alt="휴대폰 브라우저에 보이는 대화 목록과, 변경 계획 아래의 '파일만 바꾸고 시작'·'그대로 두기' 버튼"></p>

- **쓰던 대화 이어 쓰기**: Claude 데스크톱 앱의 Code 대화를 복사본으로 이어 갑니다. 원래 대화는 그대로 있습니다.
- **저장 기록과 검토 요청**: git 과 GitHub 이 필요해지면 버튼으로 기록을 남기고, 돌아가고, 검토 요청을 보냅니다.
- **결과 공유**: 고른 파일만 zip 으로 묶거나, 대화를 PDF·웹페이지로 내보냅니다.

## 다른 도구와 다른 점

모두 좋은 도구이고, 누구를 먼저 생각했는지가 다릅니다. 아래는 2026년 12월 24일에 각 도구의 공식 문서로 확인한 내용입니다.

<table>
<tr><th width="13%"></th><th width="25%">Calcifer</th><th width="22%">Claude 데스크톱 (Code 탭)</th><th width="20%">ChatGPT 데스크톱 (Codex)</th><th width="20%">Orca</th></tr>
<tr><th align="left">쓰는 AI</th><td>Claude Code, Codex, Gemini CLI</td><td>Claude</td><td>Codex</td><td>터미널에서 도는 AI CLI 약 40종</td></tr>
<tr><th align="left">변경 전 확인</th><td>계획 전체를 먼저 보여 주는 것이 기본. 지우기·명령·연결 도구는 따로 허락</td><td>권한 모드로 고름. Manual 은 고칠 때마다 묻고, Plan 은 계획부터 제안</td><td>기본은 위험해 보이는 일만 물음</td><td>Manual, Auto, Yolo 중에서 고름</td></tr>
<tr><th align="left">바뀐 내용</th><td>바뀐 글만 한 줄씩, 필요하면 줄 단위</td><td>줄 단위 비교(diff), 줄에 의견 남기기</td><td>문서·표·그림을 앱 안에서 열어 봄</td><td>줄 단위 비교(diff), 줄에 메모 남기기</td></tr>
<tr><th align="left">git 이 없는 폴더</th><td>바뀐 내용 보기와 파일별 되돌리기가 됨</td><td>열 수 있음. 브랜치·워크트리는 git 필요</td><td>열 수 있음. 워크트리는 git 필요</td><td>열 수 있음. 워크트리 작업이 중심</td></tr>
<tr><th align="left">되돌리기</th><td>파일마다 골라서. git 이 없어도, 명령으로 바꾼 파일도 됨</td><td>Code 탭 문서에는 설명이 없음. 터미널의 Claude Code 는 편집 도구로 바꾼 파일만 앞 시점으로 되돌림</td><td>파일·부분마다 골라서. Git 저장소 필요</td><td>대화 시점을 골라 작업 폴더를 통째로(그 시점의 사본이 있을 때)</td></tr>
<tr><th align="left">휴대폰</th><td>같은 와이파이의 브라우저, 텔레그램(읽기만)</td><td>Remote Control 로 이어서 조작</td><td>앱에서 시작·검토·승인</td><td>전용 앱(베타)</td></tr>
</table>

**Claude Cowork** 도 터미널 없이 폴더의 파일을 다루고, 완전히 지우기 전에 허락을 받습니다. Claude 유료 요금제에서 Claude 로 씁니다. Calcifer 는 AI 를 골라 쓰고, 바꾸기 전에 계획을 확인하고, 파일별로 되돌리는 데 힘을 씁니다.

**이럴 때는 다른 도구가 더 맞습니다**

- Claude 만 쓰고 앞으로도 그럴 생각이라면 Claude 앱이 낫습니다.
- 밖에서도 휴대폰으로 모든 일을 하고 싶다면 Claude 나 ChatGPT 앱이 낫습니다.
- 브랜치 여러 개에서 에이전트를 나란히 돌리는 개발자라면 Orca 가 낫습니다.
- Linux 를 쓴다면 Claude 데스크톱(베타), ChatGPT 데스크톱, Orca 중에서 골라야 합니다. Calcifer 는 Mac 과 Windows 만 지원합니다.

## 설치

| | |
|---|---|
| Mac | dmg 를 열고 Calcifer 를 응용 프로그램 폴더로 끌어다 놓습니다. Apple 칩인지 Intel 인지는 애플 메뉴 → 이 Mac에 관하여에서 볼 수 있습니다. |
| Windows | 압축을 풀고 `Calcifer-setup.exe` 로 설치합니다. 아직 서명 전이라 SmartScreen 이 막으면 **추가 정보 → 실행**을 누릅니다. |

**Moru 2.0 이나 1.x 를 쓰고 있었다면** 이번에는 위 링크에서 직접 받아 설치해 주세요. 이름이 Calcifer 로 바뀌었고, 대화 기록은 그대로 이어집니다. 다음 버전부터는 앱 안에서 업데이트합니다.

**시작하기 전에 알아 두세요**

- AI 서비스 계정이 필요합니다. 사용량과 요금은 그 계정으로 나갑니다. 파일을 바꾸는 요청은 AI 를 여러 번 부릅니다.
- 폴더가 200MB 나 파일 5,000개를 넘으면 사본을 뜨지 못해 되돌릴 수 없습니다. 이때는 바꾸기 전에 알려 줍니다. 중요한 자료는 따로 백업해 주세요.
- 연결한 서비스에 이미 보낸 글은 되돌리지 못합니다.
- 개인이 만드는 앱입니다. Anthropic, OpenAI, Google 과 관련이 없습니다.

## 만든 재료

엔진은 Rust, 창은 Tauri 2, 화면은 Svelte 5 와 TypeScript 로 만듭니다. Mac 판은 GitHub Actions 에서 서명·공증합니다.

Claude Code 와 함께 만들었습니다.

## 개발

Rust(stable), Node 24, pnpm 이 필요합니다.

```sh
pnpm install
pnpm tauri dev          # 개발 버전 창
cargo test --workspace  # 엔진 시험
pnpm test && pnpm check # 화면 시험·타입 검사
```

OS 마다 따로 빌드합니다. 서명한 릴리스는 [배포 절차](docs/배포.md)를 따릅니다.
처음 본다면 [구현도](docs/구현도.md)부터 읽어 주세요. [협업 규칙](AGENTS.md) · [제품 목표](docs/기획서.md) · [구조](docs/설계서.md) · [작업 기록](docs/HANDOFF.md)

## 브랜치

`main` 이 통합 기준입니다. 작업은 짧은 `feat/` `fix/` `docs/` `chore/` 브랜치에서 하고 PR 로 squash 병합합니다. 릴리스 태그는 `vX.Y.Z` 입니다.
