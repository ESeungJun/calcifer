"""스킬·에이전트 목록과 점검(#45). 화면 없음(Qt 를 가져오지 않음).

Claude Code 기준 위치:
- 스킬: <뿌리>/skills/<폴더>/SKILL.md
- 에이전트: <뿌리>/agents/<이름>.md
뿌리는 내 컴퓨터 전체(~/.claude, '모든 폴더')와 대화 폴더(<폴더>/.claude, '이 폴더') 둘이다.
끈 것은 지우지 않고 <뿌리>/moru-off/ 아래로 옮겨 두며, 켜면 제자리로 돌려 놓는다.
AI 를 부르지 않는다. AI 로 자세히 점검하거나 만들기 전 추천을 받을 때 넘길 글(bundle·summary)만 만든다.
"""
import os
import re
from dataclasses import dataclass, field
from pathlib import Path

SKILL = "스킬"
AGENT = "에이전트"
EVERYWHERE = "모든 폴더"
HERE = "이 폴더"
OFF = "moru-off"
MOST = 300  # 한 번에 보여 줄 최대 개수(폴더가 지나치게 많을 때 창이 멈추지 않게)
READ = 64 * 1024  # 파일 하나에서 읽는 최대 바이트
SHORT = 20  # 설명이 이보다 짧으면 언제 쓰는지 알기 어렵다
KEY = re.compile(r"^([A-Za-z_][\w-]*)\s*:(.*)$")


@dataclass
class Item:
    kind: str  # SKILL / AGENT
    name: str
    description: str
    path: Path  # SKILL.md 또는 에이전트 .md
    scope: str  # EVERYWHERE / HERE
    on: bool = True
    problems: list = field(default_factory=list)

    @property
    def target(self):
        """켜고 끄거나 휴지통으로 옮길 대상: 스킬은 폴더째, 에이전트는 파일 하나."""
        return self.path.parent if self.kind == SKILL else self.path


class Broken(ValueError):
    """머리말(맨 위 --- 사이)이 깨졌다."""


def _scalar(value):
    value = value.strip()
    if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
        return value[1:-1]
    return value


def front(text):
    """맨 위 머리말을 읽어 {이름: 값} 으로 돌려준다. 머리말이 없으면 None, 깨졌으면 Broken.
    YAML 전부가 아니라 스킬·에이전트에 쓰이는 꼴(한 줄 값, 따옴표, >·| 여러 줄, 들여 쓴 이어짐)만 읽는다."""
    lines = text.lstrip("﻿").splitlines()
    if not lines or lines[0].strip() != "---":
        return None
    try:
        end = next(i for i, line in enumerate(lines[1:], 1) if line.strip() == "---")
    except StopIteration:
        raise Broken("머리말이 닫히지 않았어요(맨 위 --- 가 하나뿐이에요)") from None
    data, key, block = {}, None, False
    for line in lines[1:end]:
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if line[:1] in " \t":
            if key is None:
                raise Broken("머리말 첫 줄이 들여 쓰여 있어요")
            if not isinstance(data[key], str):
                continue  # 목록 같은 값은 읽지 않는다
            data[key] = (data[key] + ("\n" if block == "|" else " ") + line.strip()).strip()
            continue
        match = KEY.match(line)
        if not match:
            raise Broken(f"머리말에서 읽을 수 없는 줄이 있어요: {line.strip()[:40]}")
        key, value = match.group(1), match.group(2).strip()
        block = value[:1] if value[:1] in ">|" else False
        data[key] = "" if block else _scalar(value)
    return data


def _read(path):
    with open(path, "rb") as f:
        return f.read(READ).decode("utf8", "replace")


def _item(kind, path, scope, on):
    stem = path.parent.name if kind == SKILL else path.stem
    item = Item(kind, stem, "", path, scope, on)
    try:
        data = front(_read(path))
    except Broken as exc:
        item.problems.append(str(exc))
        return item
    except OSError as exc:
        item.problems.append(f"파일을 읽지 못했어요({exc.strerror or exc})")
        return item
    if data is None:
        item.problems.append("머리말(맨 위 --- 사이 name·description)이 없어서 AI 가 언제 쓸지 몰라요")
        return item
    name, desc = data.get("name"), data.get("description")
    if isinstance(name, str) and name.strip():
        item.name = name.strip()
        if kind == SKILL and item.name != stem:
            item.problems.append(f"이름({item.name})이 폴더 이름({stem})과 달라요")
    else:
        item.problems.append("이름(name)이 비어 있어요")
    if isinstance(desc, str) and desc.strip():
        item.description = " ".join(desc.split())
        if len(item.description) < SHORT:
            item.problems.append("설명이 너무 짧아요. 언제 쓰는지 한 문장으로 적어 주세요")
    else:
        item.problems.append("설명(description)이 없어서 AI 가 언제 쓸지 몰라 거의 쓰이지 않아요")
    return item


def _scan(root, scope, on, found):
    skills, agents = root/"skills", root/"agents"
    if skills.is_dir():
        for place in sorted(skills.iterdir()):
            if len(found) >= MOST:
                return
            if (place/"SKILL.md").is_file():
                found.append(_item(SKILL, place/"SKILL.md", scope, on))
    if agents.is_dir():
        for path in sorted(agents.glob("*.md")):
            if len(found) >= MOST:
                return
            if path.is_file():
                found.append(_item(AGENT, path, scope, on))


def roots(home, folder=None):
    """(뿌리, 위치) 목록. 대화 폴더가 홈 자체면 같은 곳을 두 번 보지 않는다."""
    out = [(Path(home)/".claude", EVERYWHERE)]
    if folder:
        here = Path(folder)/".claude"
        try:
            same = here.resolve() == out[0][0].resolve()
        except OSError:
            same = False
        if not same:
            out.append((here, HERE))
    return out


def find(home, folder=None):
    """켠 것과 끈 것을 모두 찾아 점검까지 마친 목록. 고칠 점이 있는 것이 앞에 온다."""
    found = []
    for root, scope in roots(home, folder):
        _scan(root, scope, True, found)
        _scan(root/OFF, scope, False, found)
    names = {}
    for item in found:
        if item.on:
            names.setdefault((item.kind, item.name), []).append(item)
    for (kind, name), same in names.items():
        if len(same) > 1:
            where = ", ".join(sorted({i.scope for i in same}))
            for item in same:
                item.problems.append(f"같은 이름의 {kind}가 {len(same)}개 있어요({where}). 어느 것이 쓰일지 헷갈려요")
    found.sort(key=lambda i: (not i.problems, not i.on, i.scope != HERE, i.kind, i.name.lower()))
    return found


def _home_of(item):
    """켠 자리와 끈 자리."""
    target = item.target
    sub = "skills" if item.kind == SKILL else "agents"
    base = target.parent.parent  # <뿌리> 또는 <뿌리>/moru-off
    root = base.parent if item.on is False else base
    return root/sub/target.name, root/OFF/sub/target.name


def toggle(item):
    """켜져 있으면 moru-off 로 옮기고, 꺼져 있으면 제자리로 돌린다. 옮길 자리에 같은 이름이 있으면 FileExistsError.
    옮긴 뒤 새 경로를 가진 Item 을 돌려준다."""
    active, parked = _home_of(item)
    src, dst = (active, parked) if item.on else (parked, active)
    if dst.exists() or dst.is_symlink():
        raise FileExistsError(f"{dst} 에 같은 이름이 있어요")
    dst.parent.mkdir(parents=True, exist_ok=True)
    os.replace(src, dst)  # 같은 디스크 안 이름 바꾸기라 링크(바로 가기)도 그대로 옮겨진다
    path = dst/"SKILL.md" if item.kind == SKILL else dst
    return Item(item.kind, item.name, item.description, path, item.scope, not item.on, list(item.problems))


STAGE = "moru-new"  # 만들기 전 추천(#45)으로 AI 가 만든 것을 잠시 두는 곳. Claude Code 는 .claude 에 직접 못 쓴다


def install(folder):
    """<폴더>/moru-new/skills|agents 에 만들어진 것을 <폴더>/.claude/ 로 옮긴다. (설치한 것, 남긴 것) 이름 목록.
    같은 이름이 이미 있으면 덮어쓰지 않고 moru-new 에 남긴다. 다 옮기면 빈 moru-new 를 지운다."""
    stage, done, kept = Path(folder)/STAGE, [], []
    for sub, want in (("skills", lambda p: p.is_dir() and (p/"SKILL.md").is_file()),
                      ("agents", lambda p: p.is_file() and p.suffix == ".md")):
        source = stage/sub
        if not source.is_dir() or source.is_symlink():
            continue
        for place in sorted(source.iterdir()):
            if place.is_symlink() or not want(place):
                continue
            dst = Path(folder)/".claude"/sub/place.name
            if dst.exists() or dst.is_symlink():
                kept.append(Path(place.name).stem if sub == "agents" else place.name)
                continue
            dst.parent.mkdir(parents=True, exist_ok=True)
            os.replace(place, dst)
            done.append(Path(place.name).stem if sub == "agents" else place.name)
    for empty in (stage/"skills", stage/"agents", stage):
        try:
            empty.rmdir()
        except OSError:
            pass  # 남은 것이 있거나 처음부터 없다
    return done, kept


def summary(items, most=40):
    """만들기 전 추천에 넘길 '이미 있는 것' 목록(켠 것만, 짧게)."""
    lines = [f"- {i.kind} {i.name} ({i.scope}): {i.description[:120] or '설명 없음'}"
             for i in items if i.on][:most]
    return "이미 있는 스킬·에이전트\n" + ("\n".join(lines) if lines else "- 없음")


def bundle(items, each=4000, total=20000):
    """AI 로 자세히 점검할 때 넘길 정의 원문. 파일마다·전체 길이를 자른다."""
    parts, used = [], 0
    for item in items:
        try:
            text = _read(item.path)[:each]
        except OSError:
            continue
        piece = f"### {item.kind} {item.name} ({item.scope})\n{text}\n"
        if used + len(piece) > total:
            break
        parts.append(piece)
        used += len(piece)
    return "점검할 정의\n" + "".join(parts)
