# 개발 협업

## 브랜치

- main은 통합 기준이다. main에 직접 푸시하지 않고 짧은 작업 브랜치에서 PR을 만든다. 서버의 강제 보호 규칙과는 별개인 팀 작업 방식이다.
- 기능은 feat/주제, 수정은 fix/주제, 문서는 docs/주제, 도구는 chore/주제를 사용한다. 커밋은 한 가지 목적에 집중한다.
- 시작할 때 git status -sb, git branch --show-current, git log -3 --oneline으로 다른 작업을 확인한다. 기존 변경을 지우거나 다른 도구가 사용 중인 브랜치를 전환하지 않는다.
- 병렬 개발은 각자 별도 worktree와 브랜치를 쓴다. git fetch origin 후 예를 들어 git worktree add ../moru-restore -b feat/restore origin/main 으로 시작한다. 이번 Qt 브랜치 병합 전 그 코드가 필요하면 origin/feat/cross-platform-studio를 기준으로 분기하고 PR 대상에도 해당 브랜치를 지정한다.
- 같은 파일을 동시에 수정해야 한다면 담당 범위를 먼저 공유한다. PR에 목적, 변경 파일, 검증 결과, 남은 위험을 기록한다. 검토 후 squash 병합을 권장한다.

## 완료 기준

README의 테스트와 `scripts/harness/check-*.sh`(규칙표·토큰·기능 지도)를 실행한다. 코드 규칙은 docs/RULES.md, 사용자가 부르는 기능 이름은 docs/기능지도.md, 도구 선택은 docs/도구.md, 결정은 docs/결정기록.md 에 남긴다. UI 변경은 한글, 작은 창, 긴 경로, 키보드 입력, 취소를 점검한다. 권한 변경은 승인 거절과 부분 변경 후 검토를 테스트한다. 실계정 호출 여부와 OS별 확인 범위를 구분한다. 사용자 대화, 비밀 값, 빌드 폴더는 커밋하지 않는다. 구조 변경은 docs/설계서.md에, 작업 종료 시 다음 작업과 알려진 문제는 docs/HANDOFF.md에 반영한다.
