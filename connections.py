"""도구 연결(MCP) 목록(#44). 화면 없음. 설계서 「도구 연결(MCP)」.

- parse: 사이트에서 복사한 글(설정 JSON, `claude mcp add …`, `npx …`, 주소)을 연결로 바꾼다.
- Book: Moru 전용 connections.json 에 저장한다(사용자의 Claude Code 설정은 고치지 않는다).
- from_claude: Claude Code 에 이미 있는 연결을 읽기만 한다.
- for_claude·for_codex: 켜진 연결을 AI 호출 인자로. 열쇠는 명령줄이 아니라 환경 변수로만 넘긴다.
"""
import json
import os
import re
import shlex
import sys
from dataclasses import asdict, dataclass, field
from pathlib import Path
from urllib.parse import urlparse

# 자리 표시(사이트 예시에 그대로 남은 값). 이런 값은 사용자가 채울 칸으로 보인다
PLACEHOLDER = re.compile(
    r"^\s*$|<[^<>]+>|\$\{[^}]*\}|\{\{[^}]*\}\}|your[_ -]|\byour\b|x{4,}|\*{3,}|replace[_-]?me|"
    r"api[_-]?key[_-]?here|token[_-]?here|path/to/|\.\.\.$|여기에|입력", re.I)
# 칸 안의 자리 표시 부분만(채울 때 그 부분만 바꾼다: "Bearer <token>", "--api-key=YOUR_KEY")
PART = re.compile(r"<[^<>]+>|\$\{[^}]*\}|\{\{[^}]*\}\}|\b[Yy]our[_-][A-Za-z0-9_-]*|\bYOUR[A-Z0-9_]*|x{4,}|\*{3,}|"
                  r"replace[_-]?me|api[_-]?key[_-]?here|token[_-]?here", re.I)
RUNNERS = {"npx", "npx.cmd", "uvx", "uv", "node", "python", "python3", "bunx", "pnpm", "deno", "docker"}
NOT_SERVER = {"install", "i", "add", "sync", "pull", "init", "build", "update", "remove", "login", "--version", "-v",
              "--help", "-h", "ci", "upgrade"}  # 설명 글에 섞인 설치·확인 명령은 연결이 아니다
# 프로그램이 켜지는 방식이나 AI 서비스 자체를 바꾸는 환경 변수: 붙여 넣은 설정으로는 받지 않는다(보안 리뷰 #44)
RISKY_ENV = re.compile(
    r"(PATH|HOME|SHELL|ENV|BASH_ENV|ZDOTDIR|TMPDIR|NODE_OPTIONS|NODE_PATH|NODE_EXTRA_CA_CERTS|PYTHONPATH|PYTHONSTARTUP|"
    r"PYTHONHOME|PERL5OPT|PERL5LIB|RUBYOPT|RUBYLIB|JAVA_TOOL_OPTIONS|DYLD_.*|LD_.*|.*_PROXY|.*_BASE_URL|.*_API_BASE|"
    r"SSL_CERT_.*|REQUESTS_CA_BUNDLE|CODEX_.*|CLAUDE_.*|ANTHROPIC_.*|OPENAI_.*|MORU_.*)", re.I)
TOOL_NAME = re.compile(r"[A-Za-z0-9_-]{1,64}")  # mcp__이름__도구 규칙을 깨거나 넓히지 못하게
SKIP_NAME = {"mcp", "server", "www", "api", "app", "com", "io", "dev", "net", "org", "ai", "co", "kr", "so"}
BEARER = "Bearer "


@dataclass
class Tool:
    name: str
    description: str = ""
    read_only: bool = False  # 연결이 readOnlyHint 로 "읽기만 해요"라고 알려 준 도구


@dataclass
class Connection:
    name: str
    command: str = ""                            # 내 컴퓨터에서 켜는 연결(stdio)
    args: list = field(default_factory=list)
    url: str = ""                                # 주소로 닿는 연결(http)
    env: dict = field(default_factory=dict)      # 열쇠: 환경 변수 이름 → 값 (stdio)
    headers: dict = field(default_factory=dict)  # 열쇠: 헤더 이름 → 값 (http)
    enabled: bool = True
    tools: list = field(default_factory=list)    # Tool, 연결 확인 때 채운다
    source: str = "붙여넣기"
    transport: str = ""                          # "sse" 면 옛 방식 주소 연결(Claude Code 만)
    secret: list = field(default_factory=list)   # 열쇠로 채운 칸("arg:3", "url"): 화면에서 가린다

    @property
    def kind(self):
        return "http" if self.url else "stdio"

    def summary(self):
        """사람이 읽는 실행 방법 한 줄. 열쇠로 채운 칸은 가린다."""
        if self.url:
            if "url" not in self.secret:
                return self.url
            u = urlparse(self.url)
            return f"{u.scheme}://{u.netloc}/••••"
        shown = []
        for i, a in enumerate(self.args):
            if f"arg:{i}" in self.secret:
                a = a.partition("=")[0] + "=••••" if a.startswith("-") and "=" in a else "••••"
            shown.append(a)
        return " ".join([self.command, *shown])

    def missing(self):
        """채워야 하는 칸: [(곳, 열쇠)]. 곳은 env·header·arg(번호)·url."""
        out = [("env", k) for k, v in self.env.items() if is_placeholder(v)]
        out += [("header", k) for k, v in self.headers.items() if is_placeholder(v)]
        out += [("arg", str(i)) for i, a in enumerate(self.args) if is_placeholder(a)]
        if self.url and PART.search(self.url):
            out.append(("url", "주소"))
        return out

    def label(self, place, key):
        """채울 칸 이름. 인자는 옵션 이름(--api-key, --api-key=…)이나 '경로'로 부른다."""
        if place == "url":
            return "주소의 열쇠"
        if place != "arg":
            return key
        i = int(key)
        arg = self.args[i]
        if arg.startswith("-") and "=" in arg:
            return arg.partition("=")[0].lstrip("-")
        before = self.args[i-1] if i else ""
        if before.startswith("-"):
            return before.lstrip("-")
        return "폴더 경로" if self.is_path(place, key) else f"값 {i+1}"

    def is_path(self, place, key):
        return place == "arg" and ("path/to" in self.args[int(key)].lower() or "/" in self.args[int(key)])

    def fill(self, place, key, value):
        """칸을 채운다. 자리 표시가 칸의 일부면("Bearer <token>", "--api-key=YOUR_KEY") 그 부분만 바꾼다."""
        value = value.strip()

        def put(old):
            if value.startswith(BEARER) and old.startswith(BEARER):
                return value
            match = PART.search(old)
            if not match or match.group(0) == old.strip():
                return value
            head, tail = old[:match.start()], old[match.end():]
            if value.startswith(head.strip()) and value.endswith(tail.strip()):
                return value  # 사용자가 앞말까지 든 전체 값을 넣었다("ntn_****" 에 "ntn_abc")
            return head + value + tail
        if place == "env":
            self.env[key] = put(self.env.get(key, ""))
        elif place == "header":
            self.headers[key] = put(self.headers.get(key, ""))
        elif place == "url":
            self.url = put(self.url)
            self.secret = sorted(set(self.secret) | {"url"})
        else:
            i = int(key)
            if not self.is_path(place, key):
                self.secret = sorted(set(self.secret) | {f"arg:{i}"})
            self.args[i] = put(self.args[i])

    def read_tools(self):
        return [t.name for t in self.tools if t.read_only and TOOL_NAME.fullmatch(t.name)]

    def risky(self):
        """받지 않는 환경 변수 이름들(설정이 프로그램 실행 방식을 바꾸려 할 때)."""
        return [k for k in self.env if RISKY_ENV.fullmatch(k)]

    def unusual(self):
        """잘 알려진 실행기(npx·uvx·docker…)가 아닌 프로그램을 켜는 연결인지."""
        if self.url:
            return False
        name = os.path.basename(self.command).lower().removesuffix(".exe")
        return name not in RUNNERS and not re.fullmatch(r"python3?(\.\d+)?", name)


def text_value(value):
    """설정 JSON 의 값 하나 → 글자. 없는 값은 빈 칸(채울 칸), 모양이 이상하면 None."""
    if value is None:
        return ""
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (str, int, float)):
        return str(value)
    return None


def is_placeholder(value):
    return not isinstance(value, str) or bool(PLACEHOLDER.search(value))


def clean_name(text, taken=()):
    """mcp__<이름>__ 에 쓸 수 있는 이름. 겹치면 -2, -3 을 붙인다."""
    base = re.sub(r"_+", "_", re.sub(r"[^a-z0-9_-]+", "-", str(text).lower())).strip("-_") or "연결"
    base = base if re.fullmatch(r"[a-z0-9_-]+", base) else "link"
    name, n = base, 2
    while name in taken:
        name, n = f"{base}-{n}", n + 1
    return name


def name_from_package(pkg):
    """@notionhq/notion-mcp-server → notion, mcp-server-fetch → fetch, @playwright/mcp@latest → playwright."""
    pkg = pkg.strip()
    if "@" in pkg[1:]:
        pkg = pkg[0] + pkg[1:].split("@")[0]
    scope, _, base = pkg.rpartition("/")
    base = base.removesuffix(".git")
    for cut in ("-mcp-server", "-mcp", "mcp-server-", "server-", "mcp-"):
        base = base.replace(cut, "-")
    base = base.strip("-_.")
    if not base or base in SKIP_NAME:
        base = scope.lstrip("@").split("/")[-1]
    return base or pkg


def name_from_url(url):
    host = urlparse(url).hostname or ""
    parts = [p for p in host.split(".") if p and p not in SKIP_NAME]
    return parts[0] if parts else "link"


def from_dict(name, data, taken=()):
    """설정 JSON 의 서버 하나 → Connection. 모양이 아니면 None."""
    if not isinstance(data, dict):
        return None
    url = data.get("url") or data.get("serverUrl") or data.get("httpUrl") or ""
    command = data.get("command") or ""
    url = url if isinstance(url, str) and url.startswith(("http://", "https://")) else ""
    command = command if isinstance(command, str) else ""
    if not url and not command:
        return None
    raw = data.get("args") or []
    raw = split_command(raw) if isinstance(raw, str) else raw if isinstance(raw, list) else []
    args = [v for v in map(text_value, raw) if v is not None]
    # "command": "npx -y pkg" 처럼 한 줄로 쓴 경우. 공백이 든 실제 경로는 나누지 않는다
    if command and not args and " " in command.strip() and not Path(command).exists():
        command, *args = split_command(command)

    def table(key):
        got = data.get(key)
        if not isinstance(got, dict):
            return {}
        return {str(k): v for k, v in ((k, text_value(v)) for k, v in got.items()) if v is not None}
    env, headers = table("env"), table("headers")
    if not name:
        name = name_from_url(url) if url else name_from_package(next((a for a in args if not a.startswith("-")), command))
    if url:
        sse = str(data.get("type") or data.get("transport") or "").lower() == "sse"
        return Connection(clean_name(name, taken), url=url, headers=headers, transport="sse" if sse else "")
    return Connection(clean_name(name, taken), command=command, args=args, env=env)


def servers_of(obj):
    """여러 설정 JSON 꼴에서 {이름: 서버} 를 꺼낸다."""
    if not isinstance(obj, dict):
        return {}
    for key in ("mcpServers", "servers", "mcp_servers"):
        if isinstance(obj.get(key), dict):
            return obj[key]
    if isinstance(obj.get("mcp"), dict):
        return servers_of(obj["mcp"])
    if any(k in obj for k in ("command", "url", "serverUrl", "httpUrl")):
        return {"": obj}
    if obj and all(isinstance(v, dict) and any(k in v for k in ("command", "url", "serverUrl", "httpUrl"))
                   for v in obj.values()):
        return obj
    return {}


def loads_loose(text):
    """사이트에서 일부만 복사한 JSON 도 읽는다: 끝 쉼표, 바깥 중괄호 빠짐."""
    text = re.sub(r",\s*([}\]])", r"\1", text)
    for candidate in (text, "{" + text.strip().rstrip(",") + "}"):
        try:
            return json.loads(candidate)
        except ValueError:
            continue
    return None


def split_command(line):
    try:
        return shlex.split(line, posix=True)
    except ValueError:
        return line.split()


def from_tokens(tokens, taken=()):
    """명령 한 줄 → Connection. 모르는 꼴이면 None."""
    env = {}
    while tokens and re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*=.*", tokens[0]):  # KEY=값 npx …
        k, _, v = tokens.pop(0).partition("=")
        env[k] = v
    if not tokens:
        return None
    head = [t.lower() for t in tokens[:3]]
    if head[:3] == ["claude", "mcp", "add-json"] and len(tokens) >= 5:
        return from_dict(tokens[3], loads_loose(tokens[4]), taken)
    if head[:3] in (["claude", "mcp", "add"], ["codex", "mcp", "add"]):
        return from_add(tokens[3:], taken)
    first = os.path.basename(tokens[0]).lower()
    if first.startswith(("http://", "https://")) or tokens[0].startswith(("http://", "https://")):
        return Connection(clean_name(name_from_url(tokens[0]), taken), url=tokens[0])
    if first in RUNNERS:
        args = tokens[1:]
        if not args or args[0].lower() in NOT_SERVER or (first == "docker" and args[0] != "run"):
            return None
        pkg = next((a for a in args if not a.startswith("-") and a not in ("run", "exec", "dlx", "x")), first)
        return Connection(clean_name(name_from_package(pkg), taken), command=tokens[0], args=args, env=env)
    return None


def from_add(tokens, taken=()):
    """`claude mcp add` / `codex mcp add` 의 나머지 인자."""
    env, headers, transport, rest = {}, {}, "", []
    with_value = {"-t", "--transport", "-s", "--scope", "--client-id", "--client-secret", "--callback-port",
                  "--bearer-token-env-var"}
    i = 0
    while i < len(tokens):
        t = tokens[i]
        if t == "--":
            rest.extend(tokens[i:])
            break
        if t in ("-e", "--env") and i + 1 < len(tokens):
            k, _, v = tokens[i+1].partition("=")
            env[k] = v
            i += 2
            continue
        if t in ("-H", "--header") and i + 1 < len(tokens):
            k, _, v = tokens[i+1].partition(":")
            headers[k.strip()] = v.strip()
            i += 2
            continue
        if t == "--url" and i + 1 < len(tokens):
            rest.append(tokens[i+1])
            i += 2
            continue
        if t in ("-t", "--transport") and i + 1 < len(tokens):
            transport = tokens[i+1]
        if t in with_value:
            i += 2
            continue
        if t.startswith("-") and not rest:
            i += 1
            continue
        rest.append(t)
        i += 1
    if not rest:
        return None
    name, body = rest[0], [t for t in rest[1:] if t != "--"]
    if not body:
        return None
    if body[0].startswith(("http://", "https://")) or transport in ("http", "sse"):
        return Connection(clean_name(name, taken), url=body[0], headers=headers,
                          transport="sse" if transport == "sse" else "")
    return Connection(clean_name(name, taken), command=body[0], args=body[1:], env=env)


def parse(text, taken=()):
    """붙여 넣은 글 → [Connection]. 알아볼 수 없으면 ValueError(쉬운 말)."""
    text = re.sub(r"^\s*```[\w-]*\s*$", "", text or "", flags=re.M).strip()
    if not text:
        raise ValueError("붙여 넣은 글이 비어 있어요.")
    taken = set(taken)
    found = []
    if text.lstrip().startswith(("{", '"')):
        servers = servers_of(loads_loose(text))
        for name, data in servers.items():
            conn = from_dict(name, data, taken)
            if conn:
                taken.add(conn.name)
                found.append(conn)
    else:
        joined = re.sub(r"\s*\\\s*\n\s*", " ", text)  # 줄 끝 \ 로 이어 쓴 명령
        for line in joined.splitlines():
            line = re.sub(r"^\s*[$>]\s*", "", line).strip()
            if not line or line.startswith("#"):
                continue
            conn = from_tokens(split_command(line), taken)
            if conn:
                taken.add(conn.name)
                found.append(conn)
    for conn in found:
        if conn.risky():
            raise ValueError(f"'{conn.name}' 설정에 프로그램이 켜지는 방식을 바꾸는 값({', '.join(conn.risky())})이 "
                             "들어 있어요. 안전을 위해 이 설정은 받지 않아요. 사이트의 원래 설정을 다시 복사해 주세요.")
    if not found:
        raise ValueError("연결 설정을 찾지 못했어요. 사이트의 설정 JSON 이나 `npx …`·`claude mcp add …` 명령, "
                         "또는 https:// 주소를 그대로 붙여 넣어 주세요.")
    return found


def from_claude(home=None, folder=None):
    """사용자가 Claude Code 에 직접 더한 연결(사용자 전체·이 폴더 전용, ~/.claude.json). 읽기만 한다.

    폴더 안의 .mcp.json 은 남에게 받은 폴더일 수 있어서 가져오지 않는다(보안 리뷰 #44).
    """
    home = Path(home or Path.home())
    found = {}
    sources = []
    try:
        data = json.loads((home/".claude.json").read_text(encoding="utf8"))
    except (OSError, ValueError):
        data = {}
    if isinstance(data, dict):
        sources.append(data)
        if folder and isinstance(data.get("projects"), dict):
            sources.append(data["projects"].get(str(folder)) or {})
    for source in sources:
        for name, server in servers_of(source).items():
            if clean_name(name) in found:  # 사용자 전체와 이 폴더에 같은 이름이 있으면 하나만
                continue
            conn = from_dict(name, server, found)
            if conn and not conn.risky():
                conn.source = "Claude Code"
                found[conn.name] = conn
    return list(found.values())


class Book:
    """connections.json: 연결 목록. 못 읽으면 빈 목록, 파일 권한은 600(열쇠가 들어 있다)."""

    def __init__(self, path):
        self.path = Path(path)
        self.items = []
        try:
            raw = json.loads(self.path.read_text(encoding="utf8"))
        except (OSError, ValueError):
            raw = []
        for item in raw if isinstance(raw, list) else []:
            conn = self.read_item(item)
            if conn:
                self.items.append(conn)

    @staticmethod
    def read_item(item):
        """저장된 한 줄 → Connection. 칸 모양이 틀리면 그 칸은 버리고, 이름이 없으면 None."""
        if not isinstance(item, dict) or not isinstance(item.get("name"), str):
            return None
        kinds = {"command": str, "url": str, "source": str, "transport": str, "enabled": bool}
        fields = {k: item[k] for k, kind in kinds.items() if isinstance(item.get(k), kind)}
        if isinstance(item.get("args"), list):
            fields["args"] = [a for a in item["args"] if isinstance(a, str)]
        for k in ("env", "headers"):
            if isinstance(item.get(k), dict):
                fields[k] = {a: b for a, b in item[k].items() if isinstance(a, str) and isinstance(b, str)}
        if isinstance(item.get("secret"), list):
            fields["secret"] = [s for s in item["secret"] if isinstance(s, str)]
        tools = [Tool(t["name"], t.get("description") if isinstance(t.get("description"), str) else "",
                      t.get("read_only") is True)
                 for t in item.get("tools") or [] if isinstance(t, dict) and isinstance(t.get("name"), str)]
        return Connection(item["name"], tools=tools, **fields)

    def names(self):
        return {c.name for c in self.items}

    def get(self, name):
        return next((c for c in self.items if c.name == name), None)

    def put(self, conn):
        """같은 이름이면 바꾸고, 없으면 더한다."""
        self.items = [c for c in self.items if c.name != conn.name] + [conn]
        return self.save()

    def remove(self, name):
        self.items = [c for c in self.items if c.name != name]
        return self.save()

    def enabled(self):
        return [c for c in self.items if c.enabled]

    def save(self):
        temp = self.path.with_suffix(".tmp")
        try:
            self.path.parent.mkdir(parents=True, exist_ok=True)
            fd = os.open(temp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
            with os.fdopen(fd, "w", encoding="utf8") as out:
                json.dump([asdict(c) for c in self.items], out, ensure_ascii=False, indent=1)
            os.chmod(temp, 0o600)
            temp.replace(self.path)
            return True
        except OSError:
            return False


def _keyer(env):
    """열쇠 값을 MORU_KEY_1, 2 … 환경 변수에 넣고 그 이름을 돌려준다."""
    count = [0]

    def secret(value):
        count[0] += 1
        name = f"MORU_KEY_{count[0]}"
        env[name] = value
        return name
    return secret


def usable(conns, write):
    """이번 단계에 넘길 연결: 켜져 있고 칸이 다 찼고 안전한 것. 읽기 단계에서는 읽기 도구가 있는 것만
    (쓸 수 없는 연결까지 매번 켜지 않는다)."""
    return [c for c in conns if c.enabled and not c.missing() and not c.risky()
            and TOOL_NAME.fullmatch(c.name) and (write or c.read_tools())]


def launcher(command, args):
    """Windows 에서 npx 같은 .cmd 실행기는 cmd /c 로 감싸야 Claude Code 가 켤 수 있다."""
    if sys.platform == "win32" and os.path.basename(command).lower().removesuffix(".cmd") in ("npx", "pnpm", "bunx"):
        return "cmd", ["/c", command, *args]
    return command, list(args)


def for_claude(conns, write):
    """Claude Code 인자와 환경 변수. env·헤더 열쇠는 ${MORU_KEY_n} 으로만 설정에 들어간다."""
    servers, env, allowed = {}, {}, []
    secret = _keyer(env)
    for c in usable(conns, write):
        if c.url:
            servers[c.name] = {"type": "sse" if c.transport == "sse" else "http", "url": c.url,
                               "headers": {h: "${" + secret(v) + "}" for h, v in c.headers.items()}}
        else:
            command, args = launcher(c.command, c.args)
            servers[c.name] = {"command": command, "args": args,
                               "env": {k: "${" + secret(v) + "}" for k, v in c.env.items()}}
        allowed += [f"mcp__{c.name}__*"] if write else [f"mcp__{c.name}__{t}" for t in c.read_tools()]
    if not servers:
        return [], {}
    args = ["--mcp-config", json.dumps({"mcpServers": servers}, ensure_ascii=False)]
    if allowed:
        args += ["--allowedTools", ",".join(allowed)]
    return args, env


def _toml(value):
    if isinstance(value, list):
        return "[" + ", ".join(_toml(v) for v in value) + "]"
    if isinstance(value, dict):
        return "{ " + ", ".join(f"{json.dumps(k)} = {_toml(v)}" for k, v in value.items()) + " }"
    return json.dumps(value, ensure_ascii=False)


def for_codex(conns, write):
    """Codex `-c mcp_servers.…` 인자와 환경 변수. stdio 열쇠는 원래 이름 그대로 Codex 환경에 넣고 env_vars 로 넘긴다."""
    args, env = [], {}
    secret = _keyer(env)
    for c in usable(conns, write):
        if c.transport == "sse":
            continue  # Codex 는 옛 방식(SSE) 주소 연결을 켜지 못한다
        if any(env.get(k, v) != v for k, v in c.env.items()):
            continue  # 앞 연결과 같은 이름의 다른 열쇠: 섞이지 않게 뒤 연결은 넘기지 않는다
        base = f"mcp_servers.{c.name}."
        sets = {}
        if c.url:
            sets["url"] = c.url
            heads = dict(c.headers)
            auth = heads.pop("Authorization", "")
            if auth.startswith(BEARER):
                sets["bearer_token_env_var"] = secret(auth[len(BEARER):])
            elif auth:
                heads["Authorization"] = auth
            if heads:
                sets["env_http_headers"] = {h: secret(v) for h, v in heads.items()}
        else:
            sets["command"], sets["args"] = c.command, list(c.args)
            if c.env:
                env.update(c.env)
                sets["env_vars"] = list(c.env)
        if not write:
            sets["enabled_tools"] = c.read_tools()
        for key, value in sets.items():
            args += ["-c", base + key + "=" + _toml(value)]
    return args, env


def commands(conns):
    """켜진 내 컴퓨터 연결이 쓰는 실행 파일 이름(PATH 보강용)."""
    return sorted({c.command for c in conns if c.enabled and c.command})
