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
import urllib.request
from dataclasses import dataclass, field

import connections as cx
import engine
import version

PROTOCOL = "2025-06-18"
TIMEOUT = 90  # 처음 켤 때 npx 가 내려받느라 오래 걸릴 수 있다
MAX_PAGES = 5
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
        title = notes.get("title") or t.get("title") or ""
        line = (title + " — " if isinstance(title, str) and title else "") + text.strip().split("\n")[0]
        out.append(cx.Tool(t["name"], line[:200], notes.get("readOnlyHint") is True))
    return out


def probe(conn, timeout=TIMEOUT):
    try:
        return probe_http(conn, timeout) if conn.url else probe_stdio(conn, timeout)
    except Exception as exc:  # 확인은 앱을 멈추게 하지 않는다
        return Result(False, problem="연결을 확인하지 못했어요.", detail=str(exc)[-600:])


# 내 컴퓨터에서 켜는 연결(stdio): 한 줄에 JSON 하나
def probe_stdio(conn, timeout):
    exe = engine.executable(conn.command)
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
                if isinstance(msg, dict) and msg.get("id") == n:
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
                got = answer(2 + page).get("result") or {}
                tools += to_tools(got.get("tools"))
                cursor = got.get("nextCursor")
                if not cursor:
                    break
            return Result(True, tools)
        except (TimeoutError, queue.Empty):
            return Result(False, problem=f"{timeout}초 동안 답이 없었어요. 인터넷 연결을 확인하고 다시 해 주세요.")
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
def post(conn, msg, session, timeout):
    headers = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream",
               "MCP-Protocol-Version": PROTOCOL, "User-Agent": f"Moru/{version.VERSION}", **conn.headers}
    if session:
        headers["Mcp-Session-Id"] = session
    req = urllib.request.Request(conn.url, json.dumps(msg).encode("utf8"), headers, method="POST")
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        body = resp.read(4 << 20).decode("utf8", "replace")
        sid = resp.headers.get("Mcp-Session-Id") or session
        kind = resp.headers.get("Content-Type", "")
    if "id" not in msg:
        return None, sid
    if "text/event-stream" in kind:
        for line in body.splitlines():
            if line.startswith("data:"):
                try:
                    data = json.loads(line[5:].strip())
                except ValueError:
                    continue
                if isinstance(data, dict) and data.get("id") == msg["id"]:
                    return data, sid
        raise ValueError("답을 찾지 못했어요")
    return json.loads(body), sid


def probe_http(conn, timeout):
    try:
        first, sid = post(conn, hello(), None, timeout)
        if "error" in first:
            return Result(False, problem="연결이 첫 인사를 받지 않았어요.", detail=json.dumps(first["error"])[:600])
        post(conn, INITIALIZED, sid, timeout)
        tools, cursor = [], None
        for page in range(MAX_PAGES):
            got, sid = post(conn, request(2 + page, "tools/list", {"cursor": cursor} if cursor else {}), sid, timeout)
            got = got.get("result") or {}
            tools += to_tools(got.get("tools"))
            cursor = got.get("nextCursor")
            if not cursor:
                break
        return Result(True, tools)
    except urllib.error.HTTPError as exc:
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
