"""대화 기록 저장소. 화면 코드와 떼어 두어 따로 시험한다."""
import json
from datetime import datetime


def _valid(item):
    """한 대화 항목이 화면이 기대하는 모양인지 본다."""
    if not isinstance(item, dict):
        return False
    if not isinstance(item.get("folder"), str) or not isinstance(item.get("title"), str):
        return False
    messages = item.get("messages")
    if not isinstance(messages, list):
        return False
    if not all(isinstance(m, list) and len(m) == 2 and all(isinstance(x, str) for x in m)
               for m in messages):
        return False
    if not isinstance(item.get("count", 0), int) or isinstance(item.get("count", 0), bool):
        return False
    return isinstance(item.get("draft", ""), str)


class Store:
    """sessions.json 을 읽고 쓴다. 깨진 파일은 옆에 보관하고 빈 목록(또는 읽은 만큼)으로 시작한다."""

    def __init__(self, path):
        self.path = path
        self.notice = ""
        self.sessions = self._load()

    def _keep_broken(self):
        stamp = datetime.now().strftime("%Y%m%d-%H%M%S")
        target = self.path.with_name(f"{self.path.stem}.broken-{stamp}{self.path.suffix}")
        try:
            self.path.replace(target)
        except OSError:
            return None
        return target

    def _load(self):
        if not self.path.exists():
            return []
        try:
            data = json.loads(self.path.read_text(encoding="utf8"))
        except (OSError, ValueError) as exc:
            data, error = None, exc
        else:
            error = None if isinstance(data, list) else "목록 형식이 아님"
        if error is not None:
            kept = self._keep_broken()
            self.notice = ("대화 기록 파일을 읽지 못해 새 기록으로 시작했어요."
                           + (f"\n원래 파일은 {kept.name} 로 보관했어요." if kept else ""))
            return []
        sessions = [dict(item, count=item.get("count", 0)) for item in data if _valid(item)]
        dropped = len(data) - len(sessions)
        if dropped:
            kept = self._keep_broken()
            self.notice = (f"대화 기록 {dropped}개를 읽지 못해 건너뛰었어요."
                           + (f"\n원래 파일은 {kept.name} 로 보관했어요." if kept else ""))
            self.sessions = sessions
            try:
                self.save()
            except OSError:
                pass
        return sessions

    def save(self):
        """임시 파일에 쓴 뒤 바꿔 끼운다. 실패하면 OSError 를 그대로 올린다."""
        temp = self.path.with_suffix(".tmp")
        temp.write_text(json.dumps(self.sessions, ensure_ascii=False), encoding="utf8")
        temp.replace(self.path)
