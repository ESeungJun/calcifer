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


class Entry:
    def __init__(self, rel, size, secret):
        self.rel, self.size, self.secret = rel, size, secret

    def __repr__(self):
        return f"Entry({self.rel!r}, {self.size}, secret={self.secret})"


def secret(rel):
    """비밀값이 들었을 법한 파일인지(이름으로만 본다)."""
    name = Path(rel).name.lower()
    if name in SECRET_NAMES or name.startswith(".env"):
        return True
    if Path(name).suffix in SECRET_SUFFIXES:
        return True
    return bool(SECRET_WORDS.search(Path(name).stem))


def candidates(folder):
    """(후보 목록, 잘렸는지). 숨김(점으로 시작) 파일·폴더와 제외 폴더는 빼되, .env 처럼 비밀값 파일은
    숨김이어도 넣어서 '빠졌다'는 걸 사용자가 볼 수 있게 한다(기본 해제)."""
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
                found.append(Entry(rel, size, secret(rel)))
    found.sort(key=lambda e: e.rel)
    return found[:MAX_FILES], len(found) > MAX_FILES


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
