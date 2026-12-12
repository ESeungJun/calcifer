# 시스템 구조

단일 사용자 로컬 데스크톱 앱이다. Python과 PySide6로 두 OS의 화면과 실행 로직을 공유한다. 별도 서버 없이 설치된 AI CLI를 사용한다.

```mermaid
flowchart TD
  A[Studio 입력] --> B[읽기 전용 요청 확인]
  B --> C[일반 답변]
  B --> D[변경 계획 표시]
  D -->|거절| E[종료]
  D -->|승인| F[설계]
  F --> G[구현]
  G -->|3번째 요청| H[유지보수]
  G --> I[보안 검토]
  H --> I
  I --> J[결과 표시]
```

## 실행 경계

- moru.pyw → studio.main이 단일 인스턴스 잠금과 창을 만든다. Studio.submit은 요청 당시 설정을 복사한다. 작업 스레드는 Qt Signal로 화면에 전달하고 승인 창은 UI 스레드에서 처리한다. threading.Event로 결과를 기다린다.
- engine.request가 읽기 전용 응답 첫 줄의 MORU_EDIT 표식을 해석한다. 표식은 확인 창을 요청할 뿐이다. 승인한 경우에만 workflow를 시작한다. 모델의 분류 오류가 가능하고 승인 범위가 파일 단위로 강제되지는 않는다.
- 각 단계는 독립 CLI 호출이다. 최근 기록 1만 자와 단계별 결과 끝 5천 자를 이어 붙인다. 에이전트는 역할별 프롬프트이며 상시 동작하는 서비스가 아니다.
- 설계가 실패하면 구현을 건너뛴다. 구현 시작 후 실패하거나 중지를 요청해도 읽기 전용 검토를 시도한다. 중지는 현재 CLI 프로세스에 적용되며 하위 프로세스 전체 종료, 원상복구, 강제 종료 뒤 검토는 보장하지 않는다. 검토 결과는 사람의 확인이 필요한 보고서다.
- Claude Code는 restricted 및 strict-mcp-config로 파일 조회 도구만 허용하고 구현과 유지보수 때 Edit, Write를 추가한다. 셸 테스트를 수행하지 않는다. Codex는 exec JSON 이벤트를 읽고 read-only 또는 workspace-write를 요청한다. 파일 이벤트는 전체 변경 이력으로 간주하지 않는다.
- macOS는 PATH 외에 Homebrew, 사용자 로컬 bin, Volta, nvm 등을 확인한다. Windows는 exe를 찾는다. 설치 감지는 로그인 확인과 별개다.

## 데이터

Windows는 %LOCALAPPDATA%/Moru/sessions.json, macOS는 ~/Library/Application Support/Moru/sessions.json을 사용한다. 예전 이름의 MoruStudio 폴더만 있으면 첫 실행 때 Moru로 옮기고, 옮기지 못하면 예전 폴더를 그대로 쓴다. JSON 배열의 각 항목은 folder, title, messages(제목과 본문 쌍), count, 선택적 draft로 구성된다. 임시 파일을 쓴 뒤 교체한다. 초안은 폴더 선택 후 500ms 지연 저장한다. 같은 폴더 문자열의 승인 횟수를 합산하며 실패도 포함한다.

기록은 평문이다. 서비스 전환 시 과거 대화도 새 서비스에 전달될 수 있다. 비밀 정보가 있는 프로젝트는 피한다. 외부 게시 기능은 없다. 테스트는 임시 폴더와 모의 AI 응답을 사용한다.
