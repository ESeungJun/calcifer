"""연결 확인(#44). 화면 없음, AI 호출 없음.

연결(MCP 서버)을 직접 켜서 첫 인사(initialize)와 도구 목록(tools/list)만 주고받고 끈다.
결과는 할 수 있는 일 목록, 또는 비개발자가 알아들을 이유와 할 일.
subprocess 를 쓰는 예외 모듈이다(설계서 S2): 사용자가 붙여 넣은 연결만 켠다.
"""
import json
import os
import queue
import subprocess
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass, field

import connections as cx
import engine
import version

PROTOCOL = "2025-06-18"
TIMEOUT = 90  # 처음 켤 때 npx 가 내려받느라 오래 걸릴 수 있다
MAX_PAGES = 5
MORE = "할 수 있는 일이 많아서 앞의 일부만 확인했어요."
LIMIT = 4 << 20  # 답 하나의 최대 크기


class NoList(Exception):
    """tools/list 가 오류로 답했다."""


class NoRedirect(urllib.request.HTTPRedirectHandler):
    """열쇠 헤더를 단 요청이 다른 곳으로 따라가지 않게, 옮김 답(3xx)은 오류로 돌려받는다."""

    def redirect_request(self, *args, **kwargs):
        return None


OPENER = urllib.request.build_opener(NoRedirect)
INSTALL = {  # 실행 파일이 없을 때 무엇을 깔면 되는지
    "npx": ("Node.js", "https://nodejs.org"), "node": ("Node.js", "https://nodejs.org"),
    "uvx": ("uv", "https://docs.astral.sh/uv/"), "uv": ("uv", "https://docs.astral.sh/uv/"),
    "docker": ("Docker Desktop", "https://www.docker.com/products/docker-desktop/"),
    "python": ("Python", "https://www.python.org/downloads/"), "python3": ("Python", "https://www.python.org/downloads/"),
}


@dataclass
class Result:
    ok: bool
    tools: list = field(default_factory=list)  # connections.Tool
    problem: str = ""  # 쉬운 말: 무엇이 안 됐고 무엇을 하면 되는지
    detail: str = ""   # 원문(접어서 보인다)


def request(n, method, params=None):
    msg = {"jsonrpc": "2.0", "id": n, "method": method}
    if params is not None:
        msg["params"] = params
    return msg


def hello():
    return request(1, "initialize", {"protocolVersion": PROTOCOL, "capabilities": {},
                                     "clientInfo": {"name": "Moru", "version": version.VERSION}})


INITIALIZED = {"jsonrpc": "2.0", "method": "notifications/initialized"}


def to_tools(items):
    out = []
    for t in items if isinstance(items, list) else []:
        if not isinstance(t, dict) or not isinstance(t.get("name"), str):
            continue
        notes = t.get("annotations") if isinstance(t.get("annotations"), dict) else {}
        text = t.get("description") if isinstance(t.get("description"), str) else ""
        if not cx.TOOL_NAME.fullmatch(t["name"]):
            continue  # 쉼표·공백 등으로 허용 규칙(mcp__이름__도구)을 넓히려는 이름은 버린다
        title = notes.get("title") or t.get("title") or ""
        line = (title + " — " if isinstance(title, str) and title else "") + text.strip().split("\n")[0]
        # 질문 단계에 쓰는 읽기 도구: 읽기만 한다고 밝혔고, 바깥 세상(아무 주소)에 닿는다고 밝히지 않은 것
        reads = notes.get("readOnlyHint") is True and notes.get("openWorldHint") is not True
        out.append(cx.Tool(t["name"], line[:200], reads))
    return out


def listing(got, tools):
    """tools/list 답 하나를 읽는다. 오류 답이면 NoList."""
    if not isinstance(got, dict) or "error" in got:
        raise NoList(json.dumps(got.get("error") if isinstance(got, dict) else got)[:600])
    result = got.get("result") if isinstance(got.get("result"), dict) else {}
    tools += to_tools(result.get("tools"))
    return result.get("nextCursor")


def probe(conn, timeout=TIMEOUT):
    if conn.transport == "sse":
        return Result(False, problem="이 연결은 옛 방식(SSE)이라 미리 켜 볼 수 없어요. "
                      "'확인 없이 저장'으로 저장하면 Claude Code 로 쓸 때 켜져요.")
    try:
        return probe_http(conn, timeout) if conn.url else probe_stdio(conn, timeout)
    except NoList as exc:
        return Result(False, problem="연결이 할 수 있는 일 목록을 주지 않았어요. 설정이 맞는지 확인해 주세요.",
                      detail=str(exc))
    except Exception as exc:  # 확인은 앱을 멈추게 하지 않는다
        return Result(False, problem="연결을 확인하지 못했어요.", detail=str(exc)[-600:])


# 내 컴퓨터에서 켜는 연결(stdio): 한 줄에 JSON 하나
def probe_stdio(conn, timeout):
    exe = engine.program(conn.command)
    if not exe:
        what, where = INSTALL.get(os.path.basename(conn.command).lower(), (conn.command, ""))
        return Result(False, problem=f"'{conn.command}' 이(가) 이 컴퓨터에 없어요. {what} 를 설치한 뒤 다시 확인해 주세요."
                      + (f" ({where})" if where else ""))
    env = engine.environment(exe)
    env.update(conn.env)
    lines, errors = queue.Queue(), []
    with subprocess.Popen([exe, *conn.args], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, env=env, **engine.SPAWN) as proc:
        def read_out():
            for raw in proc.stdout:
                lines.put(raw)
            lines.put(None)
        threading.Thread(target=read_out, daemon=True).start()
        threading.Thread(target=lambda: errors.append(proc.stderr.read()[-2000:]), daemon=True).start()
        deadline = time.monotonic() + timeout

        def send(msg):
            proc.stdin.write((json.dumps(msg) + "\n").encode("utf8"))
            proc.stdin.flush()

        def answer(n):
            while True:
                left = deadline - time.monotonic()
                if left <= 0:
                    raise TimeoutError
                raw = lines.get(timeout=left)
                if raw is None:
                    raise EOFError
                try:
                    msg = json.loads(raw)
                except ValueError:
                    continue  # 로그를 stdout 에 찍는 연결도 있다
                if isinstance(msg, dict) and msg.get("id") == n and "method" not in msg:  # 서버가 먼저 보낸 요청은 건너뛴다
                    return msg
        try:
            send(hello())
            first = answer(1)
            if "error" in first:
                return Result(False, problem="연결이 첫 인사를 받지 않았어요.", detail=json.dumps(first["error"])[:600])
            send(INITIALIZED)
            tools, cursor = [], None
            for page in range(MAX_PAGES):
                send(request(2 + page, "tools/list", {"cursor": cursor} if cursor else {}))
                cursor = listing(answer(2 + page), tools)
                if not cursor:
                    break
            return Result(True, tools, detail=MORE if cursor else "")
        except (TimeoutError, queue.Empty):
            detail = (errors[0] if errors else b"").decode("utf8", "replace").strip()
            return Result(False, problem=f"{timeout}초 동안 답이 없었어요. 인터넷 연결을 확인하고 다시 해 주세요.",
                          detail=detail[-600:])
        except (EOFError, BrokenPipeError, OSError):
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                pass
            time.sleep(0.1)  # 오류 출력을 마저 읽게 둔다
            detail = (errors[0] if errors else b"").decode("utf8", "replace").strip()
            hint = ("열쇠(" + ", ".join(conn.env) + ")가 맞는지 확인해 주세요." if conn.env
                    else "붙여 넣은 설정이 맞는지 확인해 주세요.")
            return Result(False, problem="연결이 켜지자마자 꺼졌어요. " + hint, detail=detail[-600:])
        finally:
            engine.kill_tree(proc)


# 주소로 닿는 연결(http): JSON 또는 이벤트 스트림으로 답한다
def same_place(a, b):
    a, b = urllib.parse.urlparse(a), urllib.parse.urlparse(b)
    return (a.scheme, a.netloc) == (b.scheme, b.netloc)


def post(conn, url, msg, session, deadline):
    """요청 하나. 마감 시각을 넘기면 TimeoutError. 같은 곳 안의 307·308 옮김은 한 번 따라간다."""
    headers = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream",
               "MCP-Protocol-Version": PROTOCOL, "User-Agent": f"Moru/{version.VERSION}", **conn.headers}
    if session:
        headers["Mcp-Session-Id"] = session
    for hop in range(2):
        left = deadline - time.monotonic()
        if left <= 0:
            raise TimeoutError
        req = urllib.request.Request(url, json.dumps(msg).encode("utf8"), headers, method="POST")
        try:
            resp = OPENER.open(req, timeout=left)
            break
        except urllib.error.HTTPError as exc:
            moved = urllib.parse.urljoin(url, exc.headers.get("Location") or "")
            if exc.code in (307, 308) and hop == 0 and moved != url and same_place(url, moved):
                url = moved
                continue
            raise
    with resp:
        sid = resp.headers.get("Mcp-Session-Id") or session
        if "id" not in msg:
            return None, sid, url
        if "text/event-stream" not in resp.headers.get("Content-Type", ""):
            return json.loads(resp.read(LIMIT).decode("utf8", "replace")), sid, url
        size = 0
        while time.monotonic() < deadline and size < LIMIT:  # 원하는 답이 오면 바로 닫는다(핑만 오는 흐름 대비)
            line = resp.readline(LIMIT)
            if not line:
                break
            size += len(line)
            line = line.decode("utf8", "replace")
            if line.startswith("data:"):
                try:
                    data = json.loads(line[5:].strip())
                except ValueError:
                    continue
                if isinstance(data, dict) and data.get("id") == msg["id"] and "method" not in data:
                    return data, sid, url
        if time.monotonic() >= deadline:
            raise TimeoutError
        raise ValueError("답을 찾지 못했어요")


def probe_http(conn, timeout):
    deadline = time.monotonic() + timeout
    try:
        url = conn.url
        first, sid, url = post(conn, url, hello(), None, deadline)
        if "error" in first:
            return Result(False, problem="연결이 첫 인사를 받지 않았어요.", detail=json.dumps(first["error"])[:600])
        post(conn, url, INITIALIZED, sid, deadline)
        tools, cursor = [], None
        for page in range(MAX_PAGES):
            got, sid, url = post(conn, url, request(2 + page, "tools/list", {"cursor": cursor} if cursor else {}),
                                 sid, deadline)
            cursor = listing(got, tools)
            if not cursor:
                break
        return Result(True, tools, detail=MORE if cursor else "")
    except TimeoutError:
        return Result(False, problem=f"{timeout}초 동안 답이 없었어요. 인터넷 연결을 확인하고 다시 해 주세요.")
    except urllib.error.HTTPError as exc:
        if 300 <= exc.code < 400:
            where = urllib.parse.urlparse(urllib.parse.urljoin(conn.url, exc.headers.get("Location") or "")).netloc
            return Result(False, problem=f"주소가 다른 곳({where or '알 수 없음'})으로 옮겨졌어요. "
                          "열쇠를 지키려고 따라가지 않았어요. 사이트에서 새 주소를 확인해 주세요.")
        if exc.code in (401, 403):
            if conn.headers:
                return Result(False, problem="열쇠가 맞지 않아요. 사이트에서 새 열쇠(토큰)를 받아 다시 넣어 주세요.")
            return Result(False, problem="이 연결은 사이트 로그인이 필요해요. 아직 Moru 는 로그인 연결을 직접 열지 못해요. "
                          "사이트에 열쇠(API 토큰)로 쓰는 방법이 있으면 그 설정을 붙여 넣어 주세요.")
        if exc.code == 404:
            return Result(False, problem="주소에 연결이 없어요. 주소를 다시 확인해 주세요.")
        return Result(False, problem=f"연결이 오류로 답했어요({exc.code}). 잠시 뒤 다시 해 주세요.")
    except (urllib.error.URLError, TimeoutError, OSError) as exc:
        return Result(False, problem="주소에 닿지 못했어요. 인터넷 연결과 주소를 확인해 주세요.", detail=str(exc)[:600])
    except ValueError as exc:
        return Result(False, problem="연결의 답을 읽지 못했어요. MCP 주소가 맞는지 확인해 주세요.", detail=str(exc)[:600])
