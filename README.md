# Moru

코딩과 터미널을 처음 접하는 사람을 위한 Windows 및 macOS용 한국어 AI 작업실입니다.

![Moru 첫 화면](preview.png)

## 처음 사용하기

1. 사용할 Claude Code 또는 Codex CLI를 설치하고 로그인합니다. 현재 앱에는 AI 계정 가입이나 CLI 설치 기능이 없습니다.
2. Windows에서는 배포 폴더 안의 Moru.exe를 실행합니다. Mac용 테스트 빌드는 GitHub Actions의 Desktop 실행 결과에서 Moru-macOS를 받은 뒤 안쪽 ZIP도 풉니다. Apple 공증 전이라 macOS가 실행을 차단할 수 있습니다.
3. 새 대화에서 신뢰하는 폴더를 고릅니다. 처음에는 빈 폴더를 권합니다.
4. “카페 메뉴판을 만들려면 어떤 도구가 좋을까?”처럼 질문하거나 “이 폴더에 메뉴판 웹페이지를 만들어 줘”처럼 요청합니다. 보내기 또는 Ctrl+Enter(Mac에서는 ⌘+Return)를 사용합니다.
5. 변경 계획과 폴더를 확인하고 변경 시작 또는 그대로 두기를 선택합니다. 개발 요청은 AI를 여러 번 호출하므로 요금이나 사용량이 발생할 수 있습니다.
6. 입력창 아래에서 서비스, 모델, 생각할 시간을 바꿉니다. 지원하지 않는 조합이면 기본 모델과 자동을 선택하세요.

작업 전에 중요한 자료를 백업하세요. 중지해도 이미 수정된 파일은 남습니다. 답변 복사는 마지막 메시지, 내보내기는 전체 대화 텍스트를 저장합니다. 공유 전 개인정보를 확인하세요.

## 개발자용

Python 3.13 가상환경에서 아래 명령을 실행합니다. Windows 로컬 빌드에는 Python 3.14도 사용했습니다.

```sh
python -m pip install -r requirements.txt
python -m unittest
python moru.pyw
python -m PyInstaller --windowed --name "Moru" --icon assets/Moru.ico --add-data "assets:assets" moru.pyw
# macOS 는 --icon assets/Moru.icns
```

각 OS에서 별도로 빌드합니다. [협업 규칙](AGENTS.md) · [제품 목표](docs/기획서.md) · [구조](docs/설계서.md) · [작업 기록](docs/HANDOFF.md)
