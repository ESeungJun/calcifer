"""변경 전 폴더 사본: 보관(take) → 비교(diff) → 되돌리기(restore). 화면과 AI 를 모른다(설계서 S1).

사본은 앱 데이터 폴더 아래에 두고, 사용자 폴더에는 아무것도 만들지 않는다.
되돌릴 때 AI 가 새로 만든 파일은 지우지 않고 사본 폴더의 undone/ 으로 옮긴다.
"""
import hashlib
import json
import shutil
import time
import uuid
from pathlib import Path

# 사본·비교·되돌리기에서 빼는 폴더. 크고 다시 만들 수 있거나(의존성) 따로 기록을 가진 것(.git)
# build·dist 같은 이름은 비개발자 문서 폴더에도 흔해서 빼지 않는다
SKIP_DIRS = {".git", ".hg", ".svn", "node_modules", ".venv", "venv", "__pycache__", ".idea", ".gradle"}
SKIP_FILES = {".DS_Store", "Thumbs.db"}
MAX_BYTES = 200 * 1024 * 1024
MAX_FILES = 5000


class TooBig(Exception):
    """폴더가 한도보다 커서 사본을 만들지 않았다."""


class Cancelled(Exception):
    """사본을 뜨는 중에 중지했다. 만들던 사본은 지웠다."""


def files(folder):
    """비교 대상 파일의 상대 경로(정렬). 제외 폴더 안과 링크는 보지 않는다."""
    root = Path(folder)
    found = []
    stack = [root]
    while stack:
        here = stack.pop()
        for entry in here.iterdir():
            if entry.is_symlink():
                continue
            if entry.is_dir():
                if entry.name not in SKIP_DIRS:
                    stack.append(entry)
            elif entry.is_file() and entry.name not in SKIP_FILES:
                found.append(entry.relative_to(root).as_posix())
    return sorted(found)


def digest(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


class Changes:
    def __init__(self, added, modified, removed):
        self.added, self.modified, self.removed = added, modified, removed

    def __bool__(self):
        return bool(self.added or self.modified or self.removed)

    def summary(self):
        """변경 요약 카드에 보일 글."""
        if not self:
            return "바뀐 파일이 없어요."
        parts = [(n, link, end) for n, link, end in ((len(self.added), "만들고", "만들었어요."),
                                                     (len(self.modified), "고치고", "고쳤어요."),
                                                     (len(self.removed), "지우고", "지웠어요.")) if n]
        head = "파일 " + ", ".join(f"{n}개를 {end if i == len(parts) - 1 else link}"
                                  for i, (n, link, end) in enumerate(parts))
        lines = ([f"새 파일  {p}" for p in self.added] + [f"고친 파일  {p}" for p in self.modified]
                 + [f"지운 파일  {p}" for p in self.removed])
        more = f"\n외 {len(lines) - 12}개" if len(lines) > 12 else ""
        return head + "\n" + "\n".join(lines[:12]) + more


class Snapshot:
    """폴더 하나의 변경 전 사본. place 아래에 files/(사본)와 manifest.json 을 둔다.

    manifest: 경로 → [sha256, 크기, 수정 시각(ns)]. 예전 사본은 경로 → sha256 문자열이라 둘 다 읽는다.
    """

    def __init__(self, folder, place):
        self.folder, self.place = Path(folder), Path(place)

    @property
    def manifest(self):
        return json.loads((self.place/"manifest.json").read_text(encoding="utf8"))

    def exists(self):
        return (self.place/"manifest.json").is_file()

    def diff(self):
        before = self.manifest
        now = files(self.folder)
        added = [p for p in now if p not in before]
        modified = [p for p in now if p in before and self._changed(p, before[p])]
        present = set(now)
        removed = [p for p in before if p not in present]
        return Changes(added, modified, removed)

    def _changed(self, rel, entry):
        """크기·수정 시각이 사본 때와 같으면 해시를 건너뛴다(큰 폴더에서 비교를 빠르게)."""
        path = self.folder/rel
        if isinstance(entry, list):
            stat = path.stat()
            if [stat.st_size, stat.st_mtime_ns] == entry[1:3]:
                return False
            entry = entry[0]
        return digest(path) != entry

    def restore(self, only=None):
        """폴더를 사본 시점으로 돌린다. 바꾼 파일 수를 돌려준다. only(상대 경로 모음)를 주면 그 파일만.

        지금 상태는 지우거나 덮어쓰지 않는다. 새 파일·고친 파일의 지금 내용, 길을 막는 링크·폴더는
        먼저 undone/<시각>/ 으로 옮기고(되돌리기를 다시 되돌릴 수 있게), 그다음 사본을 복사한다.
        쓰는 경로는 링크를 따라가지 않고 폴더 안인지 확인한다.
        """
        changes = self.diff()
        if only is not None:
            keep = set(only)
            changes = Changes(*[[p for p in group if p in keep]
                                for group in (changes.added, changes.modified, changes.removed)])
        undone = self.place/"undone"/time.strftime("%Y%m%d-%H%M%S")
        root = self.folder.resolve()

        def stash(path):
            target = undone/path.relative_to(self.folder)
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.move(str(path), str(target))

        def clear_way(rel):
            """rel 의 부모 폴더를 실제 폴더로 만들고, 그 길에 있는 링크·파일은 옮긴다."""
            here = self.folder
            for part in Path(rel).parts[:-1]:
                here = here/part
                if here.is_symlink() or (here.exists() and not here.is_dir()):
                    stash(here)
                here.mkdir(exist_ok=True)
            target = self.folder/rel
            if target.is_symlink() or target.exists():
                stash(target)
            if root not in target.resolve().parents:
                raise OSError(f"폴더 밖 경로라 건너뛰어요: {rel}")
            return target

        for rel in changes.added + changes.modified:
            path = self.folder/rel
            if path.exists() and not path.is_symlink():
                stash(path)
        for rel in changes.added:  # 새 파일을 옮기고 남은 빈 폴더 정리(파일이 폴더로 바뀐 경우 대비)
            here = (self.folder/rel).parent
            while here != self.folder and here.is_dir() and not any(here.iterdir()):
                here.rmdir()
                here = here.parent
        for rel in changes.modified + changes.removed:
            shutil.copy2(self.place/"files"/rel, clear_way(rel))
        return len(changes.added) + len(changes.modified) + len(changes.removed)

    def discard(self):
        shutil.rmtree(self.place, ignore_errors=True)


def prune(base, keep):
    """base 아래 사본 중 keep(사본 폴더 경로들)에 없는 것을 지운다. 앱을 켤 때 남은 사본을 정리한다."""
    base = Path(base)
    if not base.is_dir():
        return 0
    keep = {Path(k).resolve() for k in keep}
    gone = 0
    for place in base.iterdir():
        if place.is_dir() and place.resolve() not in keep:
            shutil.rmtree(place, ignore_errors=True)
            gone += 1
    return gone


def same_place(a, b):
    """두 폴더가 같거나 한쪽이 다른 쪽 안에 있으면 True. 한쪽의 변경이 다른 쪽 사본을 낡게 만든다."""
    a, b = Path(a).resolve(), Path(b).resolve()
    return a == b or a in b.parents or b in a.parents


def take(folder, base, cancelled=lambda: False):
    """folder 의 사본을 base/<새 id>/ 에 만든다. 한도를 넘으면 TooBig, 중간에 cancelled() 가 참이면
    Cancelled. 둘 다 아무것도 남기지 않는다."""
    folder = Path(folder)
    names = files(folder)
    if len(names) > MAX_FILES:
        raise TooBig(f"파일이 {len(names):,}개예요")
    size = sum((folder/p).stat().st_size for p in names)
    if size > MAX_BYTES:
        raise TooBig(f"폴더가 {size // (1024*1024):,}MB예요")
    snap = Snapshot(folder, Path(base)/uuid.uuid4().hex)
    try:
        snap.place.mkdir(parents=True)  # 빈 폴더여도 manifest 를 쓸 자리가 있어야 한다
        manifest = {}
        for p in names:
            if cancelled():
                raise Cancelled()
            target = snap.place/"files"/p
            target.parent.mkdir(parents=True, exist_ok=True)
            stat = (folder/p).stat()
            shutil.copy2(folder/p, target)
            manifest[p] = [digest(target), stat.st_size, stat.st_mtime_ns]
        (snap.place/"manifest.json").write_text(json.dumps(manifest, ensure_ascii=False), encoding="utf8")
    except (OSError, Cancelled):
        snap.discard()
        raise
    return snap
