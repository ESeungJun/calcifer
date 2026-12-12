"""결과 공유(#31): 대화 폴더에서 고른 파일만 zip 으로 묶는다. Qt 를 가져오지 않는다.

숨김 파일·폴더와 사본에서 빼는 폴더(node_modules 등)는 후보에 넣지 않는다. 링크는 따라가지 않는다.
비밀값으로 보이는 파일은 후보에는 두되 기본으로 고르지 않는다. 대화 기록·앱 설정은 대화 폴더 밖에 있어 들어가지 않는다.
"""
import re
import zipfile
from pathlib import Path
import snapshot

MAX_FILES = 2000  # 이보다 많으면 목록을 자르고 알린다
SECRET_NAMES = {
    ".env", ".npmrc", ".pypirc", ".netrc", ".git-credentials", "id_rsa", "id_ed25519", "id_ecdsa", "id_dsa",
    "credentials", "credentials.json", "secrets.json", "secret.json", "service-account.json", "keystore.jks",
}
SECRET_SUFFIXES = {".pem", ".key", ".p12", ".pfx", ".keystore", ".jks", ".kdbx", ".ppk", ".asc", ".gpg"}
# 이름에 이런 말이 들면 비밀값 파일로 본다. tokens.css(디자인 토큰)처럼 흔한 이름은 걸리지 않게 좁게 둔다
SECRET_WORDS = re.compile(r"(secret|passw(or)?d|credential|api[_-]?key|access[_-]?token|auth[_-]?token|비밀|비번|암호)", re.I)


# 내용 검사(#35): 글 파일만, 앞부분만 읽는다. 사진·압축 파일·큰 파일은 읽지 않는다
TEXT_SUFFIXES = {
    "", ".txt", ".md", ".csv", ".tsv", ".json", ".yaml", ".yml", ".toml", ".ini", ".cfg", ".conf", ".env", ".properties",
    ".xml", ".html", ".htm", ".css", ".js", ".mjs", ".cjs", ".ts", ".tsx", ".jsx", ".vue", ".svelte", ".py", ".rb", ".php",
    ".java", ".kt", ".swift", ".go", ".rs", ".c", ".h", ".cpp", ".cs", ".sh", ".bat", ".ps1", ".sql", ".gradle", ".plist",
}
SCAN_BYTES = 64*1024      # 파일마다 앞부분만
SCAN_MAX_SIZE = 2*1024*1024  # 이보다 큰 파일은 읽지 않는다
SCAN_BUDGET = 8*1024*1024    # 한 번에 읽는 양. 창이 바로 떠야 해서 작은 파일(설정 파일)부터 이만큼만 본다
# 이 낱말이 하나도 없는 글은 정규식을 돌리지 않는다(대부분의 글이 여기서 끝난다)
HINTS = ("private key", "sk-", "gh", "github_pat_", "akia", "aiza", "xox", "key", "secret", "passw", "token")
SECRET_TEXT = re.compile(
    r"-----BEGIN [A-Z ]*PRIVATE KEY-----"          # 개인 키
    r"|\bsk-(?:ant-|proj-)?[A-Za-z0-9_-]{20,}"      # Anthropic·OpenAI 키
    r"|\bgh[pousr]_[A-Za-z0-9]{30,}"                # GitHub 토큰
    r"|\bgithub_pat_[A-Za-z0-9_]{30,}"
    r"|\bAKIA[0-9A-Z]{16}\b"                        # AWS 접근 키
    r"|\bAIza[0-9A-Za-z_-]{35}"                     # Google API 키
    r"|\bxox[abprs]-[A-Za-z0-9-]{10,}"              # Slack 토큰
    r"|(?i:\b(?:api[_-]?key|secret|passw(?:or)?d|access[_-]?token|auth[_-]?token|client[_-]?secret)\b"
    r"[\"']?\s*[:=]\s*[\"'][^\"'\s]{8,}[\"'])"        # password = '…' 꼴
)
BY_NAME, BY_CONTENT = "name", "content"


class Entry:
    def __init__(self, rel, size, why=None):
        self.rel, self.size, self.why = rel, size, why  # why: 비밀값으로 본 까닭(BY_NAME·BY_CONTENT) 또는 None

    @property
    def secret(self):
        return self.why is not None

    def __repr__(self):
        return f"Entry({self.rel!r}, {self.size}, why={self.why})"


def secret_text(path, size):
    """글 파일 앞부분에 비밀값처럼 보이는 글이 있는지. 읽지 못하면 False."""
    if Path(path).suffix.lower() not in TEXT_SUFFIXES or size > SCAN_MAX_SIZE:
        return False
    try:
        with open(path, "rb") as f:
            text = f.read(SCAN_BYTES).decode("utf8", "ignore")
    except OSError:
        return False
    lower = text.lower()
    if not any(h in lower for h in HINTS):
        return False
    return bool(SECRET_TEXT.search(text))


def secret(rel):
    """비밀값이 들었을 법한 파일인지(이름으로만 본다)."""
    name = Path(rel).name.lower()
    if name in SECRET_NAMES or name.startswith(".env"):
        return True
    if Path(name).suffix in SECRET_SUFFIXES:
        return True
    return bool(SECRET_WORDS.search(Path(name).stem))


def candidates(folder):
    """(후보 목록, 잘렸는지, 내용을 다 못 봤는지). 숨김(점으로 시작) 파일·폴더와 제외 폴더는 빼되,
    .env 처럼 비밀값 파일은 숨김이어도 넣어서 '빠졌다'는 걸 사용자가 볼 수 있게 한다(기본 해제).
    내용 검사는 목록에 남은 파일만, 작은 파일부터 SCAN_BUDGET 까지 읽는다."""
    root = Path(folder)
    found, stack = [], [root]
    while stack:
        here = stack.pop()
        try:
            entries = sorted(here.iterdir(), key=lambda p: p.name)
        except OSError:
            continue
        for entry in entries:
            if entry.is_symlink():
                continue
            hidden = entry.name.startswith(".")
            if entry.is_dir():
                if not hidden and entry.name not in snapshot.SKIP_DIRS:
                    stack.append(entry)
            elif entry.is_file() and entry.name not in snapshot.SKIP_FILES:
                rel = entry.relative_to(root).as_posix()
                if hidden and not secret(rel):
                    continue
                try:
                    size = entry.stat().st_size
                except OSError:
                    continue
                found.append(Entry(rel, size, BY_NAME if secret(rel) else None))
    found.sort(key=lambda e: e.rel)
    kept = found[:MAX_FILES]
    budget, partial = SCAN_BUDGET, False
    for entry in sorted((e for e in kept if not e.why), key=lambda e: e.size):
        if Path(entry.rel).suffix.lower() not in TEXT_SUFFIXES or entry.size > SCAN_MAX_SIZE:
            continue
        cost = min(entry.size, SCAN_BYTES)
        if cost > budget:
            partial = True
            break
        budget -= cost
        if secret_text(root/entry.rel, entry.size):
            entry.why = BY_CONTENT
    return kept, len(found) > MAX_FILES, partial


def make_zip(folder, rels, out):
    """rels(상대 경로)만 out 에 묶는다. 폴더 밖이거나 링크·없는 파일은 건너뛴다. 넣은 수를 돌려준다."""
    root = Path(folder).resolve()
    out = Path(out)
    count = 0
    tmp = out.with_name(out.name + ".part")
    try:
        with zipfile.ZipFile(tmp, "w", zipfile.ZIP_DEFLATED) as zf:
            for rel in sorted(set(rels)):
                path = Path(folder)/rel
                if path.is_symlink() or not path.is_file():
                    continue
                if root not in path.resolve().parents:
                    continue
                if path.resolve() == out.resolve():
                    continue  # 결과 zip 을 같은 폴더에 저장할 때 자기 자신은 넣지 않는다
                zf.write(path, Path(rel).as_posix())
                count += 1
        tmp.replace(out)
    except BaseException:
        tmp.unlink(missing_ok=True)
        raise
    return count


def size_text(n):
    if n >= 1024*1024:
        return f"{n/1024/1024:.1f}MB"
    return f"{max(1, n//1024)}KB"
