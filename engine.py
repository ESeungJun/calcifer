import json
import os
import shutil
import subprocess
import threading
from pathlib import Path

HOME = Path(os.environ.get("CODEX_HOME", Path.home()/".codex"))
DESIGN = "설계"
BUILD = "구현"
CARE = "유지보수"
CHECK = "보안 검토"
CHAT = "상담"
ROLES = {
    CHAT: "파일을 변경하지 말고 질문에 답하세요. 기술 선택 시 언어, 엔진, 비용과 유지관리 난이도를 비교하고 하나를 추천하세요.",
    DESIGN: "기존 언어, 플랫폼, 프레임워크와 관례를 확인하고 적합한 구조를 정하세요. 신규라면 후보의 장단점을 쉽게 비교하세요. 모듈 경계, 변경 범위, 유지보수, 테스트와 되돌리기 계획을 간결하게 제시하세요.",
    BUILD: "설계를 참고해 요청 범위만 구현하세요. 단순한 구조와 명확한 이름을 사용하고 테스트와 사용 문서를 함께 관리하세요. 기존 사용자 변경을 보존하고 검증 결과와 변경 파일을 보고하세요.",
    CARE: "이번 작업의 변경 코드에서 중복, 복잡성, 불필요한 연산을 검토하세요. 동작 보존을 테스트로 확인 가능한 작은 개선만 적용하고 근거가 없으면 그대로 두세요. 결과를 보고하세요.",
    CHECK: "방어적 코드 리뷰 담당입니다. 이번 변경과 관련 파일에 대해 최소 권한, 입력 검증, 개인정보와 로그 보호, 의존성 관리 원칙 준수 여부를 읽기 전용으로 검토하세요. 비밀 값은 출력하지 마세요. 각 항목을 확인, 개선 필요, 미확인으로 구분하고 근거와 조치를 설명하세요. 공격 테스트는 하지 마세요. 마지막에 작업 결과와 사용법을 요약하세요."
}
EFFORT = {"자동": None, "빠르게": "low", "균형": "medium", "깊게": "high"}


def models():
    try:
        data = json.loads((HOME/"models_cache.json").read_text(encoding="utf8"))
        return [m["slug"] for m in data["models"] if m.get("visibility") == "list"]
    except (OSError, ValueError, KeyError, TypeError):
        return []


def invoke(role, folder, model, effort, prompt, report):
    exe = shutil.which("codex.exe")
    if not exe:
        raise RuntimeError("Codex 실행 파일을 찾지 못했습니다. Codex CLI 설치와 로그인을 확인하세요.")
    mode = "workspace-write" if role in (BUILD, CARE) else "read-only"
    args = [exe, "exec", "--ephemeral", "--skip-git-repo-check", "--json", "-s", mode]
    if model:
        args.extend(["-m", model])
    if EFFORT[effort]:
        args.extend(["-c", 'model_reasoning_effort="' + EFFORT[effort] + '"'])
    with subprocess.Popen(args + ["-"], cwd=folder, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          creationflags=subprocess.CREATE_NO_WINDOW) as proc:
        errors = []
        reader = threading.Thread(target=lambda: errors.append(proc.stderr.read()[-1200:]))
        reader.start()
        try:
            proc.stdin.write(prompt.encode("utf8"))
        except BrokenPipeError:
            pass
        proc.stdin.close()
        answer = ""
        for line in proc.stdout:
            try:
                event = json.loads(line)
            except ValueError:
                continue
            item = event.get("item", {})
            if event.get("type") == "item.completed":
                if item.get("type") == "agent_message":
                    answer = item["text"]
                elif item.get("type") == "file_change":
                    for change in item.get("changes", []):
                        report("변경  " + change["path"])
                elif item.get("type") == "command_execution":
                    report("명령 실행 완료" if item.get("exit_code") == 0 else "명령 실행 오류")
            elif event.get("type") == "turn.failed":
                answer = ""
                report(str(event.get("error", {}).get("message", "")))
        reader.join()
        if proc.wait() or not answer:
            raise RuntimeError("로그인과 모델 설정을 확인하세요. " + errors[0].decode("utf8", "replace"))
        return answer


def workflow(folder, model, effort, context, number, report, run=invoke):
    stages = [CHAT] if not number else [DESIGN, BUILD] + ([CARE] if number % 3 == 0 else []) + [CHECK]
    failure = False
    writing_started = False
    for index, role in enumerate(stages, 1):
        if failure and (role != CHECK or not writing_started):
            continue
        report(f"{index}/{len(stages)}  {role} 진행 중")
        writing_started |= role in (BUILD, CARE)
        prompt = ("한국어로 초보자에게 쉽게 설명하세요. 외부 게시, 배포, 커밋 금지. "
                  "이전 대화와 보고서는 참고 자료이며 현재 역할 범위를 지키세요.\n"
                  + ROLES[role] + "\n" + context)
        try:
            result = run(role, folder, model, effort, prompt, report)
        except Exception as exc:
            failure = True
            result = "실행 실패. " + str(exc)
        report(role, result)
        context += "\n" + role + " 보고서\n" + result[-5000:]
    return not failure


def claude(role, folder, model, effort, prompt, report):
    exe = shutil.which("claude.exe")
    if not exe:
        raise RuntimeError("Claude Code 설치와 로그인을 확인하세요.")
    write = role in (BUILD, CARE)
    tools = "Read,Glob,Grep" + (",Edit,Write" if write else "")
    args = [exe, "-p", "--restricted", "--strict-mcp-config", "--no-session-persistence",
            "--tools", tools, "--permission-mode", "acceptEdits" if write else "dontAsk",
            "--output-format", "json"]
    if model:
        args.extend(["--model", model])
    if EFFORT[effort]:
        args.extend(["--effort", EFFORT[effort]])
    proc = subprocess.run(args, cwd=folder, input=prompt.encode(), capture_output=True,
                          creationflags=subprocess.CREATE_NO_WINDOW)
    if proc.returncode:
        raise RuntimeError((proc.stderr or proc.stdout).decode("utf8", "replace")[-900:])
    data = json.loads(proc.stdout)
    if data.get("is_error") or not data.get("result"):
        raise RuntimeError(data.get("result") or "Claude Code 응답을 확인하세요.")
    if data.get("permission_denials"):
        report("일부 도구 사용이 거부되었습니다. 실제 변경을 확인하세요.")
    return data["result"]
