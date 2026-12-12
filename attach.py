"""첨부 파일 보관(#24). Qt 를 가져오지 않는다.

보낸 첨부는 앱 데이터 폴더의 attachments/<id>/ 로 복사해 둔다. 원본을 옮기거나 지워도 대화에서 보이고,
AI 에게는 이 사본 경로를 읽기 전용 참고 자료로 넘긴다. 사용자 작업 폴더에는 아무것도 만들지 않는다.
"""
import shutil
import uuid
from pathlib import Path

IMAGES = {".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp"}
PAGES = {".html", ".htm"}
MAX_FILES = 10
MAX_BYTES = 20 * 1024 * 1024  # 파일 하나


class Refused(Exception):
    """첨부할 수 없는 파일. 문구는 그대로 사용자에게 보인다."""


def is_image(path):
    return Path(path).suffix.lower() in IMAGES


def is_page(path):
    return Path(path).suffix.lower() in PAGES


def check(paths, already=0):
    """첨부 전에 거를 것을 거른다. (받을 경로들, 안내 문구들)을 돌려준다."""
    ok, notes = [], []
    for raw in paths:
        path = Path(raw)
        if not path.is_file():
            notes.append(f"'{path.name}' 은(는) 파일이 아니어서 뺐어요. 폴더는 첨부할 수 없어요.")
        elif path.stat().st_size > MAX_BYTES:
            notes.append(f"'{path.name}' 은(는) {MAX_BYTES // 1024 // 1024}MB 보다 커서 뺐어요.")
        elif already + len(ok) >= MAX_FILES:
            notes.append(f"한 번에 {MAX_FILES}개까지 첨부할 수 있어요.")
            break
        elif str(path) not in ok:
            ok.append(str(path))
    return ok, notes


def keep(paths, base):
    """첨부를 base/<id>/ 로 복사하고 사본 경로 목록을 돌려준다. 이름이 겹치면 번호를 붙인다."""
    if not paths:
        return []
    folder = Path(base)/uuid.uuid4().hex
    folder.mkdir(parents=True)
    kept = []
    try:
        for raw in paths:
            source = Path(raw)
            if source.parent.parent == Path(base):  # 붙여넣은 사진처럼 이미 보관함에 있는 것
                kept.append(str(source))
                continue
            target = folder/source.name
            n = 2
            while target.exists():
                target = folder/f"{source.stem} ({n}){source.suffix}"
                n += 1
            shutil.copy2(source, target)
            kept.append(str(target))
    except OSError:
        shutil.rmtree(folder, ignore_errors=True)
        raise
    if not any(folder.iterdir()):
        folder.rmdir()
    return kept


def holding(base):
    """붙여넣은 사진을 둘 새 자리(base/<id>/). 보낼 때 keep 이 그대로 쓴다."""
    folder = Path(base)/uuid.uuid4().hex
    folder.mkdir(parents=True)
    return folder


def describe(paths):
    """AI 에게 넘길 첨부 안내. 경로는 사용자 폴더 밖 사본이다."""
    if not paths:
        return ""
    lines = "\n".join(f"- {p}{' (사진)' if is_image(p) else ''}" for p in paths)
    return ("\n사용자가 첨부한 파일(읽기 전용 참고 자료, 작업 폴더 밖에 있어요. 필요하면 읽어서 참고하세요):\n"
            + lines)


def dirs(paths):
    """첨부가 든 폴더들(중복 없이, 순서 유지). AI 가 읽을 수 있게 열어 줄 곳."""
    return list(dict.fromkeys(str(Path(p).parent) for p in paths))


def prune(base, keep_paths):
    """어느 대화도 쓰지 않는 첨부 폴더를 지운다."""
    base = Path(base)
    if not base.is_dir():
        return
    used = {Path(p).parent.name for p in keep_paths}
    for folder in base.iterdir():
        if folder.is_dir() and folder.name not in used:
            shutil.rmtree(folder, ignore_errors=True)
