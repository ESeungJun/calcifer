import json
import os
import shutil
import signal
import sys
import subprocess
import threading
from pathlib import Path
import attach
import connections as cx
import memory

HOME = Path(os.environ.get("CODEX_HOME", Path.home()/".codex"))
DESIGN = "설계"
BUILD = "구현"
CARE = "유지보수"
CHECK = "보안 검토"
CHAT = "답변"
ROLES = {
    CHAT: "읽기 전용입니다. 명시적으로 파일 생성이나 변경을 요청했다면 첫 줄에 MORU_EDIT 만 출력한 뒤 변경할 파일과 계획을 짧게 설명하세요. 그 외에는 표식 없이 질문에 바로 답하세요. 모호하면 질문하세요. 기술 선택 시 언어, 엔진, 비용과 유지관리 난이도를 비교하고 하나를 추천하세요.",
    DESIGN: "기존 언어, 플랫폼, 프레임워크와 관례를 확인하고 적합한 구조를 정하세요. 신규라면 후보의 장단점을 쉽게 비교하세요. 모듈 경계, 변경 범위, 유지보수, 테스트와 되돌리기 계획을 간결하게 제시하세요.",
    BUILD: "설계를 참고해 요청 범위만 구현하세요. 단순한 구조와 명확한 이름을 사용하고 테스트와 사용 문서를 함께 관리하세요. 기존 사용자 변경을 보존하고 검증 결과와 변경 파일을 보고하세요.",
    CARE: "이번 작업의 변경 코드에서 중복, 복잡성, 불필요한 연산을 검토하세요. 동작 보존을 테스트로 확인 가능한 작은 개선만 적용하고 근거가 없으면 그대로 두세요. 결과를 보고하세요.",
    CHECK: "방어적 코드 리뷰 담당입니다. 이번 변경과 관련 파일에 대해 최소 권한, 입력 검증, 개인정보와 로그 보호, 의존성 관리 원칙 준수 여부를 읽기 전용으로 검토하세요. 비밀 값은 출력하지 마세요. 각 항목을 확인, 개선 필요, 미확인으로 구분하고 근거와 조치를 설명하세요. 공격 테스트는 하지 마세요. 마지막에 작업 결과와 사용법을 요약하세요."
}
# 스킬·에이전트 창(#45)이 요청 뒤에 붙이는 안내. 화면에는 보이지 않고 이번 요청에만 들어간다
ADVISE = ("[만들기 전 추천] 사용자가 만들고 싶은 일을 적었어요. 스킬(반복하는 작업 방법을 적은 SKILL.md), "
          "에이전트(일을 나눠 맡는 도우미 .md), 도구 연결(노션·구글 드라이브 같은 바깥 서비스, MCP), "
          "자동 작업(이 폴더의 스크립트) 중 가장 맞는 하나를 고르세요. 이미 있는 것으로 되면 새로 만들지 말고 그것을 쓰는 법을 알려 주세요. "
          "만들 것이 있으면 첫 줄에 MORU_EDIT, 둘째 줄에 '추천: <형태>'를 쓰고, 비개발자도 알 쉬운 말로 이유 두세 줄과 "
          "다른 형태가 덜 맞는 이유 한 줄, 마지막에 만들 파일을 적으세요. 스킬은 moru-new/skills/<영문-소문자-이름>/SKILL.md, "
          "에이전트는 moru-new/agents/<영문-소문자-이름>.md 에 만들고(.claude 폴더에는 직접 쓰지 마세요. 끝나면 Moru 가 옮겨 설치해요), "
          "맨 위 머리말에 name 과 언제 쓰는지 알 수 있는 description 을 넣어요. "
          "도구 연결이 가장 맞으면 MORU_EDIT 없이, 어떤 서비스의 연결 설정을 찾아 왼쪽 아래 '도구 연결'에 붙여 넣으면 되는지 안내하세요.")
CHECKUP = ("[스킬·에이전트 점검] 아래 정의마다 잘 쓰이려면 고칠 점을 쉬운 말로 짧게 제안하세요. 설명이 언제 쓰는지 알려 주는지, "
           "이름과 하는 일이 맞는지, 서로 겹치는지, 지시가 너무 길거나 모호한지를 봐요. 파일은 바꾸지 말고 MORU_EDIT 도 쓰지 마세요. "
           "비밀 값처럼 보이는 글은 옮겨 적지 마세요.")
MEMORY = "기억"  # 답에서 떼어 낸 오래 갈 취향 한 줄을 화면에 넘길 때 쓰는 이름(#46)
MEMORY_GUIDE = ("사용자가 이번 요청에서 앞으로도 계속 지켜 주길 바라는 취향(말투, 설명 수준, 자주 쓰는 도구·파일 형식)을 "
                "새로 말했을 때만, 답 맨 끝에 'MORU_MEMORY: <한 문장>' 줄을 두 개까지 적으세요. 어느 폴더에서나 맞는 것만 적고, "
                "이번 요청에만 해당하는 것, 이미 기억에 있는 것, 이름·연락처·계정·비밀번호·열쇠 같은 개인정보는 적지 마세요. "
                "그 밖에는 이 줄을 쓰지 마세요.")
EFFORT = {"자동": None, "빠르게": "low", "균형": "medium", "깊게": "high"}
LIMIT = 20*60  # 단계 하나의 최대 실행 시간(초). 넘으면 프로세스 묶음을 끝내고 실패로 본다
WRITE_ROLES = (BUILD, CARE)
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
# POSIX 는 새 세션(프로세스 그룹)으로 띄워 중지할 때 하위 프로세스까지 끝낸다
SPAWN = (dict(creationflags=NO_WINDOW) if sys.platform == "win32" else dict(start_new_session=True))


def kill_tree(proc):
    """CLI 와 그 하위 프로세스를 함께 끝낸다. 하위 프로세스가 출력 파이프를 쥐고 남으면 읽기가 끝나지 않는다."""
    if proc.returncode is not None:
        # 이미 wait 로 정리된 프로세스다. 그 번호를 다른 프로세스가 다시 받았을 수 있어 건드리지 않는다
        return
    try:
        if sys.platform == "win32":
            subprocess.run(["taskkill", "/T", "/F", "/PID", str(proc.pid)],
                           capture_output=True, creationflags=NO_WINDOW, timeout=10)
        else:
            os.killpg(proc.pid, signal.SIGKILL)
    except (OSError, subprocess.SubprocessError):
        pass
    try:
        proc.kill()
    except OSError:
        pass


class Watchdog:
    """LIMIT 초가 지나면 프로세스 묶음을 끝낸다. with 블록을 나오면 타이머를 멈춘다."""

    def __init__(self, proc):
        self.limit = LIMIT
        self.expired = threading.Event()
        self.timer = threading.Timer(self.limit, self._fire, args=(proc,))
        self.timer.daemon = True

    def _fire(self, proc):
        self.expired.set()
        kill_tree(proc)

    def __enter__(self):
        self.timer.start()
        return self

    def __exit__(self, *exc):
        self.timer.cancel()
        return False

    def check(self):
        if self.expired.is_set():
            minutes = max(1, round(self.limit/60))
            raise RuntimeError(f"{minutes}분 안에 끝나지 않아 멈췄어요. 요청을 작게 나눠 다시 시도해 주세요.")


def executable(name):
    if sys.platform == "win32":
        return shutil.which(name + ".exe")
    # Finder 로 연 앱은 셸 설정의 PATH 를 받지 못한다. 흔한 설치 위치를 직접 더 본다
    home = Path.home()
    roots = [home/".local/bin", Path("/opt/homebrew/bin"), Path("/usr/local/bin"),
             home/".npm-global/bin", home/".volta/bin",
             home/".local/share/fnm/aliases/default/bin",
             home/"Library/Application Support/fnm/aliases/default/bin",
             home/".local/share/mise/shims", home/".asdf/shims", home/".nodenv/shims"]
    roots.extend(sorted((home/".nvm/versions/node").glob("*/bin"), reverse=True))
    return shutil.which(name, path=os.pathsep.join([os.environ.get("PATH", ""), *map(str, roots)]))


def program(name):
    """연결(MCP)을 켤 실행 파일. Windows 는 npx.cmd 같은 .cmd·.bat 도 찾는다(PATHEXT, #44)."""
    if sys.platform == "win32":
        return shutil.which(name)
    return executable(name)


def environment(exe):
    env = os.environ.copy()
    env["PATH"] = os.path.dirname(exe) + os.pathsep + env.get("PATH", "")
    return env


def link_env(exe, links, keys):
    """연결(MCP)을 켤 실행 파일(npx 등)이 있는 폴더를 PATH 에 더하고, 열쇠 환경 변수를 넣는다(#44)."""
    env = environment(exe)
    dirs = [os.path.dirname(p) for p in map(program, cx.commands(links)) if p]
    if dirs:
        env["PATH"] = os.pathsep.join(dict.fromkeys(dirs)) + os.pathsep + env["PATH"]
    env.update(keys)
    return env


class Service:
    """화면에 고를 수 있는 AI 서비스 하나. 안내 글은 비개발자가 그대로 따라 할 수 있게 쓴다."""

    def __init__(self, name, exe, status_args, login, guide):
        self.name, self.exe, self.status_args, self.login, self.guide = name, exe, status_args, login, guide


SERVICES = [
    # 설치·로그인 방법: code.claude.com/docs/en/terminal-guide, github.com/openai/codex README (2026-12-12 확인)
    Service("Claude Code", "claude", ["auth", "status"], "claude auth login",
            "https://code.claude.com/docs/en/terminal-guide"),
    Service("Codex", "codex", ["login", "status"], "codex login",
            "https://github.com/openai/codex#quickstart"),
]


class Readiness:
    """서비스 준비 상태. state: ready · missing(설치 안 됨) · logged_out · unknown(확인 못 함, 보내기는 허용)"""

    def __init__(self, state, service):
        self.state, self.service = state, service

    @property
    def blocked(self):
        return self.state in ("missing", "logged_out")


def readiness(service):
    """설치와 로그인을 확인한다. 로그인 상태 명령은 둘 다 로그인돼 있으면 0, 아니면 1 로 끝난다."""
    exe = executable(service.exe)
    if not exe:
        return Readiness("missing", service.name)
    try:
        done = subprocess.run([exe, *service.status_args], capture_output=True, timeout=20,
                              env=environment(exe), stdin=subprocess.DEVNULL, **SPAWN)
    except (OSError, subprocess.SubprocessError):
        return Readiness("unknown", service.name)
    return Readiness({0: "ready", 1: "logged_out"}.get(done.returncode, "unknown"), service.name)


LOGIN_WORDS = ("not logged in", "please log in", "please run /login", "login required", "unauthorized",
               "401", "invalid api key", "authentication", "oauth token")
MODEL_WORDS = ("not found", "not supported", "unsupported", "invalid", "does not exist", "unknown",
               "not available")
LIMIT_WORDS = ("rate limit", "usage limit", "quota", "429", "too many requests", "credit balance",
               "overloaded")
NETWORK_WORDS = ("enotfound", "econnrefused", "econnreset", "network", "getaddrinfo", "connection",
                 "timed out", "certificate")

# 오류 원문(소문자) → (제목, 할 일). 위에서부터 처음 맞는 것을 쓴다
DIAGNOSES = [
    (lambda low: any(w in low for w in LOGIN_WORDS),
     "로그인이 필요해요", "입력창 위 안내대로 로그인한 뒤 다시 보내 주세요."),
    (lambda low: "model" in low and any(w in low for w in MODEL_WORDS),
     "이 계정에서 쓸 수 없는 모델이에요",
     "입력창 아래에서 모델을 '기본 모델', 생각할 시간을 '자동'으로 바꿔 다시 보내 주세요."),
    (lambda low: any(w in low for w in LIMIT_WORDS),
     "사용량 한도에 걸렸어요", "잠시 뒤 다시 보내거나 다른 AI 서비스를 골라 주세요."),
    (lambda low: any(w in low for w in NETWORK_WORDS),
     "인터넷 연결을 확인해 주세요", "연결이 돌아오면 다시 보내 주세요."),
]


def diagnose(text):
    """CLI 오류 원문을 쉬운 제목과 할 일로 바꾼다. 모르는 오류면 None."""
    low = text.casefold()
    for match, title, action in DIAGNOSES:
        if match(low):
            return title, action
    return None


STOPPED = "사용자가 중지했어요."


def explain(text):
    """오류를 화면에 보일 글로. 아는 오류면 쉬운 설명을 먼저, 원문은 아래에 둔다."""
    if text == STOPPED:
        return "중지했어요. 이 단계는 끝까지 하지 않았어요."
    found = diagnose(text)
    if not found:
        return "실행 실패. " + text
    title, action = found
    return f"{title}. {action}\n\n자세한 내용\n{text}"


# Claude Code 에 넘길 모델(#87): 묶음마다 (화면 이름, --model 값). 별칭은 그 계열의 최신을 따라가고,
# 버전 이름은 그 버전에 고정한다. 새 모델이 나오면 이 표만 고친다. Mythos 는 승인된 조직만 써서 넣지 않는다.
CLAUDE_MODELS = (
    (("Fable (최신)", "fable"), ("Opus (최신)", "opus"), ("Sonnet (최신)", "sonnet"), ("Haiku (최신)", "haiku")),
    (("Fable 5.2", "claude-fable-5-2"), ("Fable 5.1", "claude-fable-5-1"), ("Fable 5", "claude-fable-5")),
    (("Opus 5.5", "claude-opus-5-5"), ("Opus 5", "claude-opus-5"), ("Opus 4.8", "claude-opus-4-8"),
     ("Opus 4.7", "claude-opus-4-7"), ("Opus 4.6", "claude-opus-4-6")),
    (("Sonnet 5.5", "claude-sonnet-5-5"), ("Sonnet 5", "claude-sonnet-5"), ("Sonnet 4.6", "claude-sonnet-4-6")),
    (("Haiku 5.5", "claude-haiku-5-5"), ("Haiku 4.5", "claude-haiku-4-5")),
)


def models():
    try:
        data = json.loads((HOME/"models_cache.json").read_text(encoding="utf8"))
        return [m["slug"] for m in data["models"] if m.get("visibility") == "list"]
    except (OSError, ValueError, KeyError, TypeError):
        return []


class Stop:
    def __init__(self):
        self.stopped = threading.Event()
        self.proc = None

    def cancel(self):
        self.stopped.set()
        if self.proc:
            kill_tree(self.proc)

    def track(self, proc):
        self.proc = proc
        if self.stopped.is_set():
            self.cancel()


def invoke(role, folder, model, effort, prompt, report, stop=None, files=(), links=()):
    exe = executable("codex")
    if not exe:
        raise RuntimeError("Codex 실행 파일을 찾지 못했습니다. Codex CLI 설치와 로그인을 확인하세요.")
    mode = "workspace-write" if role in WRITE_ROLES else "read-only"
    args = [exe, "exec", "--ephemeral", "--skip-git-repo-check", "--json", "-s", mode]
    if model:
        args.extend(["-m", model])
    if EFFORT[effort]:
        args.extend(["-c", 'model_reasoning_effort="' + EFFORT[effort] + '"'])
    for path in files:  # 사진은 프롬프트에 붙이고, 다른 첨부는 프롬프트의 경로로 읽는다
        if attach.is_image(path):
            args.extend(["-i", path])
    mcp, keys = cx.for_codex(links, role in WRITE_ROLES)  # 쓰는 단계 밖에서는 읽기 도구만(#44)
    args.extend(mcp)
    with subprocess.Popen(args + ["-"], cwd=folder, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          env=link_env(exe, links, keys), **SPAWN) as proc, Watchdog(proc) as watch:
        if stop:
            stop.track(proc)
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
        watch.check()
        if proc.wait() or not answer:
            raise RuntimeError("로그인과 모델 설정을 확인하세요. " + errors[0].decode("utf8", "replace"))
        return answer


def plan(number):
    if not number:
        return [CHAT]
    return [DESIGN, BUILD] + ([CARE] if number % 3 == 0 else []) + [CHECK]


def workflow(folder, model, effort, context, number, report, run=invoke):
    stages = plan(number)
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
            result = explain(str(exc))
        report(role, result)
        context += "\n" + role + " 보고서\n" + result[-5000:]
    return not failure


def claude(role, folder, model, effort, prompt, report, stop=None, files=(), links=()):
    exe = executable("claude")
    if not exe:
        raise RuntimeError("Claude Code 설치와 로그인을 확인하세요.")
    write = role in WRITE_ROLES
    tools = "Read,Glob,Grep" + (",Edit,Write" if write else "")
    args = [exe, "-p", "--restricted", "--strict-mcp-config", "--no-session-persistence",
            "--tools", tools, "--permission-mode", "acceptEdits" if write else "dontAsk",
            "--output-format", "json"]
    if model:
        args.extend(["--model", model])
    if EFFORT[effort]:
        args.extend(["--effort", EFFORT[effort]])
    for place in attach.dirs(files):  # 첨부 사본 폴더를 읽을 수 있게 연다(Read 는 사진도 읽는다)
        args.extend(["--add-dir", place])
    # 켜진 연결(MCP). 쓰는 단계 밖에서는 읽기 전용 도구만 허용한다. 열쇠는 환경 변수로만(#44)
    mcp, keys = cx.for_claude(links, write)
    args.extend(mcp)
    with subprocess.Popen(args, cwd=folder, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, env=link_env(exe, links, keys), **SPAWN) as proc, Watchdog(proc) as watch:
        if stop:
            stop.track(proc)
        output, error = proc.communicate(prompt.encode("utf8"))
    watch.check()
    if proc.returncode:
        raise RuntimeError((error or output).decode("utf8", "replace")[-900:])
    data = json.loads(output)
    if data.get("is_error") or not data.get("result"):
        raise RuntimeError(data.get("result") or "Claude Code 응답을 확인하세요.")
    if data.get("permission_denials"):
        tools = ", ".join(sorted({d.get("tool_name", "?") for d in data["permission_denials"]
                                   if isinstance(d, dict)})) or "도구"
        if write:
            # 쓰는 단계에서 거부되면 요청한 변경이 다 되지 않았을 수 있다. 성공으로 보이지 않게 실패로 올린다
            raise RuntimeError(f"일부 변경이 거부됐어요({tools}). 실제로 바뀐 파일을 확인해 주세요.\n\n"
                               + data["result"])
        report(f"읽기 전용 단계에서 {tools} 사용이 거부됐어요. 파일은 바뀌지 않았어요.")
    return data["result"]

def request(folder, model, effort, context, number, report, run, stop, confirm, files=(), links=(), readonly=False,
            remember=False, taste=""):
    """readonly 면 답이 MORU_EDIT 로 시작해도 계획·승인·쓰기로 가지 않고 답으로만 보인다(AI 로 점검, #45).
    remember 면 답변 단계에 기억 안내를 붙이고, 답 끝 표식 줄을 report(MEMORY, 줄) 로 넘긴다(#46).
    taste(기억한 취향, memory.prompt)는 답변 단계에만 붙는다(이 단계는 읽기 전용 연결 도구만 열린다).
    승인 뒤 쓰기 단계와 쓰기 도구로는 가지 않는다.
    표식 줄은 기억이 꺼져 있어도 답·계획에서 늘 뺀다."""
    extra = {"files": list(files)} if files else {}  # 첨부·연결이 없으면 예전 호출 모양 그대로
    if links:
        extra["links"] = list(links)

    def guarded(role, *args):
        if role == CHECK:
            return run(role, *args, **extra)
        if stop.stopped.is_set():
            raise RuntimeError(STOPPED)
        try:
            result = run(role, *args, stop=stop, **extra)
        finally:
            if stop.stopped.is_set():
                raise RuntimeError(STOPPED)
        return result

    report("요청 확인 중")
    try:
        answer = guarded(CHAT, folder, model, effort,
                         ROLES[CHAT]+("\n"+MEMORY_GUIDE if remember else "")+"\n"+taste+context, report)
    except Exception as exc:
        report("요청 확인 실패", explain(str(exc)))
        return False
    answer, notes = memory.take(answer)

    def remembered():  # 답·계획이 먼저 보이고 그 아래에 '기억했어요'가 오게 보낸 뒤에 넘긴다
        for note in notes if remember else ():
            report(MEMORY, note)
    first, _, proposal = answer.strip().partition("\n")
    if first.strip() != "MORU_EDIT":
        if answer.strip():  # 답이 표식 줄뿐이면 빈 말풍선을 띄우지 않는다
            report(CHAT, answer)
        remembered()
        return True
    if readonly:
        report(CHAT, proposal.strip() or answer)
        remembered()
        return True
    proposal = proposal.strip() or "구체적인 계획이 없습니다. 요청을 더 자세히 적어 주세요."
    report("변경 계획", proposal)
    remembered()
    if stop.stopped.is_set() or not confirm(proposal):
        report("안내", "파일을 변경하지 않았습니다.")
        return False
    return workflow(folder, model, effort, context+"\n승인된 계획\n"+proposal,
                    number, report, guarded)
