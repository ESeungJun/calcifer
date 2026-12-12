# 작업 인수인계 · 2026-12-12

현재 작업은 feat/cross-platform-studio 브랜치에 있다. main의 3101f49는 Tk 기반 Windows 초기판이다. Qt 앱 작업은 49a7814부터 확인한다. 병합 전 다른 개발 도구가 main만 읽으면 이전 구현을 보게 된다.

## 이번 변경

- PySide6 화면, 단일 입력창, 읽기 전용 요청 확인과 변경 전 승인, 진행 단계와 중지
- Claude Code 및 Codex 경로 탐색, Mac 기록 경로, 대화 검색과 이름 변경, 초안 저장, 텍스트 내보내기
- Windows 로컬 패키징, GitHub Actions의 macOS 앱 빌드 및 실행 점검

## 확인한 내용

- Windows에서 unittest 11개 통과. capture.py로 한글 첫 화면을 확인했다. PyInstaller 패키지의 --smoke 종료 코드는 0이다.
- [Mac 빌드 48943105466](https://github.com/ESeungJun/moru-studio/actions/runs/48943105466)에서 테스트와 패키지 화면 생성 성공. macos-latest 단일 러너용 빌드다. Apple Developer ID 서명 및 공증과 실제 Finder 실행은 확인하지 않았다.
- 실제 AI 계정으로 유료 요청을 보내지 않았다. 모델별 승인 표식 준수, 파일 수정 결과, 중지 후 검토 보고서 품질은 미검증이다.

## 이어서 할 일

1. 사본 폴더에서 두 CLI의 일반 답변, 변경 거절, 승인, 세 번째 요청, 실패 후 검토를 실계정으로 확인한다. macOS Finder에서 PATH와 로그인 상태를 확인한다.
2. 중지 요청 중 CLI가 응답하지 않는 경우와 검토 지연의 복구 경로를 설계한다. Claude Code의 도구 거부를 성공으로 오해하지 않게 표시한다.
3. 파일별 변경 요약과 되돌리기를 설계한다. 다른 편집기에서 수정된 파일을 복구 대상으로 덮어쓰지 않는다.
4. 대화 저장소를 UI에서 분리하고 손상된 JSON의 복구 테스트를 추가한다. 다음 제품 범위는 PRODUCT.md를 참고한다.
