"""새 버전 확인(#42). 화면 없음.

GitHub 의 최신 릴리스를 하루 한 번 읽어, 지금보다 새 버전이면 내 컴퓨터에 맞는 설치 파일 주소를 돌려준다.
자동으로 내려받거나 실행하지 않는다. 화면은 주소를 브라우저로 열기만 한다.
저장소가 비공개면 응답이 404 라 아무것도 보이지 않는다(docs/배포.md).
"""
import json
import platform
import sys
import urllib.request
from typing import NamedTuple
from urllib.parse import urlsplit

import version

REPO = "ESeungJun/moru"
LATEST = f"https://api.github.com/repos/{REPO}/releases/latest"
INTERVAL = 24*3600  # 확인 간격(초)
TIMEOUT = 8
MAX_BYTES = 1 << 20  # 응답은 이만큼만 읽는다
RELEASES = "/" + REPO + "/releases/"  # 브라우저로 열 주소는 이 저장소의 릴리스 아래로만(safe)


class Update(NamedTuple):
    version: str  # 새 버전 "1.1.0"
    url: str      # 내 컴퓨터에 맞는 설치 파일, 없으면 릴리스 페이지


def safe(url):
    """브라우저로 열어도 되는 이 저장소의 릴리스 주소인지(https://github.com/ESeungJun/moru/releases/…).
    앞부분 문자열만 비교하면 '…/moru/../../다른곳' 도 통과해 브라우저가 '..' 를 정리한 다른 곳을 연다(#75).
    그래서 주소를 나눠 scheme·host 를 보고, 경로에 '..'·'.'·인코딩(%)·역슬래시·제어 문자·쿼리·조각이 있으면 거른다."""
    if not isinstance(url, str) or "\\" in url or "%" in url or any(ord(c) <= 32 or ord(c) == 127 for c in url):
        return False
    try:
        parts = urlsplit(url)
    except ValueError:
        return False
    if parts.scheme != "https" or parts.netloc != "github.com" or parts.query or parts.fragment:
        return False  # netloc 이 정확히 github.com 이면 사용자 정보(@)·포트(:)도 없다
    if any(seg in (".", "..") for seg in parts.path.split("/")):
        return False
    return parts.path.startswith(RELEASES)


def parse(text):
    """'v1.2.3'·'1.2.3' → (1, 2, 3). 모양이 다르면 None."""
    if not isinstance(text, str):
        return None
    parts = text.strip().removeprefix("v").split(".")
    if len(parts) != 3 or not all(p.isdigit() for p in parts):
        return None
    return tuple(int(p) for p in parts)


def newer(latest, current=version.VERSION):
    a, b = parse(latest), parse(current)
    return bool(a and b and a > b)


def wanted(system=sys.platform, machine=None):
    """내 컴퓨터에 맞는 설치 파일 이름 끝. Rosetta 로 도는 Intel 판은 x86_64 로 보여 Intel dmg 를 고른다(그래도 돈다)."""
    machine = (machine or platform.machine()).lower()
    if system == "darwin":
        return "-mac-apple-silicon.dmg" if machine in ("arm64", "aarch64") else "-mac-intel.dmg"
    if system.startswith("win"):
        return "-windows.zip"
    return None


def pick(data, current=version.VERSION, system=sys.platform, machine=None):
    """릴리스 응답(dict)에서 새 버전과 받을 주소를 고른다. 새 버전이 아니거나 모양이 이상하면 None."""
    if not isinstance(data, dict) or data.get("draft") or data.get("prerelease"):
        return None
    tag = data.get("tag_name")
    if not newer(tag, current):
        return None
    page = data.get("html_url")
    if not safe(page):
        return None
    end = wanted(system, machine)
    assets = data.get("assets")
    for asset in assets if isinstance(assets, list) else []:
        if not isinstance(asset, dict):
            continue
        url, name = asset.get("browser_download_url"), asset.get("name")
        if end and isinstance(name, str) and name.endswith(end) and safe(url):
            return Update(".".join(map(str, parse(tag))), url)
    return Update(".".join(map(str, parse(tag))), page)


def due(last, now, interval=INTERVAL):
    """마지막 확인 시각(초)에서 interval 이 지났는지. 기록이 없거나 시계가 거꾸로 갔으면 확인한다."""
    return not isinstance(last, (int, float)) or now - last >= interval or now < last


def fetch(url=LATEST, timeout=TIMEOUT):
    """최신 릴리스 응답을 dict 로. 연결 실패·비공개(404)·깨진 응답이면 None."""
    req = urllib.request.Request(url, headers={"Accept": "application/vnd.github+json",
                                               "User-Agent": f"Moru/{version.VERSION}"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            data = json.loads(resp.read(MAX_BYTES))
    except (OSError, ValueError):
        return None
    return data if isinstance(data, dict) else None


def check(current=version.VERSION, get=fetch):
    """새 버전이 있으면 Update, 없거나 확인하지 못하면 None."""
    return pick(get(), current)
