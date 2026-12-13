"""화면 잘림·틀어짐 검사(#49). 사람 눈 대신 모든 창·대화상자를 크기·테마별로 띄워 본다.

찾는 것
- 한 줄 글자(QLabel)가 칸보다 넓다: 글자가 잘려 보인다
- 줄바꿈 글이 칸 높이에 다 안 들어간다: 아랫줄이 잘린다
- 버튼·체크 상자 글자가 버튼보다 넓다(sizeHint 보다 작게 눌렸다)
- 위젯이 창 밖으로 나갔다(스크롤 안쪽은 제외)
"""
import json
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import patch

from studio import QApplication, Studio

from PySide6.QtCore import Qt
from PySide6.QtWidgets import QAbstractButton, QAbstractScrollArea, QDialog, QLabel, QLineEdit, QWidget

SIZES = [(890, 570), (1050, 704), (1440, 900)]  # 가장 작은 창·기본·넓은 창
SLACK = 2  # 반올림·안티에일리어싱 여유(px)


def settle(app, seconds=0.3):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        app.processEvents()
        time.sleep(0.02)


def scrolled(w, root):
    """스크롤 영역 안쪽(내용이 창 밖으로 가는 게 정상)인지."""
    p = w.parentWidget()
    while p is not None and p is not root:
        if isinstance(p.parentWidget(), QAbstractScrollArea) and p is p.parentWidget().viewport():
            return True
        p = p.parentWidget()
    return False


def visible(w, root):
    """사용자 눈에 보이는 위젯인지(조상까지 보이고, 스크롤 영역 밖으로 밀려나지 않았는지)."""
    if not w.isVisibleTo(root) or w.width() <= 0 or w.height() <= 0:
        return False
    return not w.visibleRegion().isEmpty() or not root.isVisible()


def rich(label):
    """서식 글(html)인 라벨은 글자 폭을 따로 잴 수 없어 건너뛴다."""
    if label.textFormat() == Qt.RichText:
        return True
    return label.textFormat() == Qt.AutoText and "<" in label.text() and ">" in label.text()


def name(w):
    text = w.text() if hasattr(w, "text") else ""
    return f"{type(w).__name__}#{w.objectName() or '-'} '{str(text)[:30]}'"


def problems(root):
    """root 안에서 잘리거나 넘친 위젯 목록(사람이 읽는 한 줄씩)."""
    out = []
    layout = root.layout()
    if isinstance(root, QDialog) and layout is not None and layout.hasHeightForWidth():
        # 창 최소 높이는 줄바꿈 글자의 실제 폭 높이를 셈하지 않아 칸끼리 겹칠 수 있다(#62·#73)
        need = layout.totalHeightForWidth(root.width())
        if need > root.height() + SLACK:
            out.append(f"창 높이 모자람(칸이 겹침): 필요 {need}px / 높이 {root.height()}px")
    bounds = root.rect().adjusted(-SLACK, -SLACK, SLACK, SLACK)
    for w in root.findChildren(QWidget):
        if not visible(w, root):
            continue
        inner = scrolled(w, root)
        if not inner and w.isWindow() is False:
            box = w.rect().translated(w.mapTo(root, w.rect().topLeft()))
            if not bounds.contains(box):
                out.append(f"창 밖으로 나감: {name(w)} {box.getRect()} / 창 {root.width()}×{root.height()}")
        if isinstance(w, QLabel) and w.text() and w.pixmap().isNull() and not rich(w):
            room = w.contentsRect()
            fm = w.fontMetrics()
            if w.wordWrap():
                need = w.heightForWidth(w.width())
                if need > w.height() + SLACK:
                    out.append(f"줄바꿈 글 아래 잘림: {name(w)} 필요 {need}px / 높이 {w.height()}px")
            else:
                lines = w.text().split("\n")
                wide = max(fm.horizontalAdvance(line) for line in lines)
                if wide > room.width() + SLACK:
                    out.append(f"글자 옆 잘림: {name(w)} 필요 {wide}px / 폭 {room.width()}px")
                if fm.height() * len(lines) > room.height() + SLACK + len(lines):
                    out.append(f"글자 위아래 잘림: {name(w)} 필요 {fm.height() * len(lines)}px / 높이 {room.height()}px")
        elif isinstance(w, QLineEdit):
            need = w.sizeHint().height()
            if need > w.height() + SLACK:
                out.append(f"입력 칸 글자 위아래 잘림: {name(w)} 필요 {need}px / 높이 {w.height()}px")
        elif isinstance(w, QAbstractButton) and w.text():
            hint = w.sizeHint()
            if hint.width() > w.width() + SLACK:
                out.append(f"버튼 글자 잘림: {name(w)} 필요 {hint.width()}px / 폭 {w.width()}px")
            if hint.height() > w.height() + SLACK + 4:
                out.append(f"버튼 높이 모자람: {name(w)} 필요 {hint.height()}px / 높이 {w.height()}px")
    return out


class Fixture:
    """화면 캡처 스크립트(scripts/design/screens.py)와 같은 가짜 기록·폴더."""

    def __init__(self, base):
        base = Path(base)
        self.folder = base/"카페-메뉴판"
        self.folder.mkdir()
        (self.folder/"images").mkdir()
        for rel in ("index.html", "style.css", "images/hero.png", "메뉴_가격표.xlsx", ".env"):
            (self.folder/rel).write_text("x", encoding="utf8")
        longf = base/("아주-긴-폴더-이름이-들어간-프로젝트-경로-" * 3)
        longf.mkdir()
        msgs = [["나   ·   Claude Code   /   기본 모델   /   자동",
                 "동네 카페 메뉴판을 웹페이지로 만들고 싶어. 어떤 도구가 좋을까?"],
                ["답변", "처음이라면 HTML과 CSS 한 파일로 시작하는 걸 추천해요.\n- 설치할 것이 없고 브라우저로 바로 열 수 있어요."],
                ["변경 계획", "index.html 과 style.css 두 파일을 새로 만들어요."]]
        self.db = base/"s.json"
        self.db.write_text(json.dumps([
            dict(folder=str(self.folder), title="카페 메뉴판 웹페이지", messages=msgs, count=1),
            dict(folder=str(longf), title="매주 월요일 엑셀 정산표를 합쳐서 요약하는 자동화", messages=[], count=0),
        ], ensure_ascii=False), encoding="utf8")
        self.empty = base/"e.json"


class Layout(unittest.TestCase):
    def setUp(self):
        self.app = QApplication.instance() or QApplication([])
        import studio
        studio.setup(self.app)
        self.tmp = tempfile.TemporaryDirectory()
        self.fx = Fixture(self.tmp.name)
        self.claude = patch("connections.from_claude", return_value=[])
        self.claude.start()

    def tearDown(self):
        import studio
        import theme
        self.claude.stop()
        theme.use(False)
        self.app.setStyleSheet("")
        self.app.setPalette(studio.palette())
        self.tmp.cleanup()

    def dress(self, dark):
        """대화상자도 실제 앱처럼 테마 스타일을 입힌다(부모 창 없이 띄우므로)."""
        import studio
        import theme
        theme.use(dark)
        self.app.setPalette(studio.palette())
        self.app.setStyleSheet(theme.stylesheet())

    def check(self, widget, label):
        widget.show()
        settle(self.app)
        found = problems(widget)
        self.assertEqual(found, [], f"{label}\n" + "\n".join(found))
        from fitbox import FitDialog
        if isinstance(widget, FitDialog):
            # 사용자가 창을 낮게 줄여도 최소 높이에서 멈추고(되튀지 않음) 칸이 겹치지 않아요(#71·#73)
            widget.resize(widget.width(), 200)
            settle(self.app)
            self.assertEqual(widget.height(), widget.minimumHeight(), f"{label}: 줄인 창이 최소 높이와 달라요")
            found = problems(widget)
            self.assertEqual(found, [], f"{label}(낮게 줄임)\n" + "\n".join(found))

    def test_main_window(self):
        """빈 첫 화면·대화 중 창을 세 크기·두 테마로 띄워 잘림이 없어요."""
        for mode in ("light", "dark"):
            for db in (self.fx.empty, self.fx.db):
                for size in SIZES:
                    with self.subTest(mode=mode, db=db.name, size=size):
                        self.main_window(mode, db, size)

    def main_window(self, mode, db, size):
        w = Studio(db)
        w.set_theme(mode)
        w.resize(*size)
        if db is self.fx.db:
            w.focus(0)
            w.entry.setPlainText("매주 월요일마다 엑셀 정산표를 합쳐서 요약해 주는 걸 만들고 싶어")
            w.progress.setText("2/3  구현 진행 중")
        self.check(w, f"메인 창 {mode} {db.name} {size}")
        w.close()

    def test_connect_box(self):
        """도구 연결 창: 빈 상태, 붙여 넣은 뒤(열쇠 칸·낯선 프로그램), 저장한 뒤. 두 테마."""
        for dark in (False, True):
            with self.subTest(dark=dark):
                self.dress(dark)
                self.connect_box()

    def connect_box(self):
        import connections as cx
        import mcpprobe
        from connectbox import ConnectBox
        book = cx.Book(Path(tempfile.mkdtemp(dir=self.tmp.name))/"c.json")
        box = ConnectBox(None, book, probe=lambda c: mcpprobe.Result(True, [cx.Tool("search", "찾기", True)]))
        self.check(box, "도구 연결 빈 창")
        box.paste.setPlainText('{"mcpServers": {"notion": {"command": "npx", "args": ["-y", "@notionhq/notion-mcp-server"],'
                               ' "env": {"NOTION_TOKEN": "ntn_****", "DEBUG": "1"}},'
                               ' "x": {"command": "/usr/local/bin/my-server", "args": ["--api-key", "<KEY>"]}}}')
        box.read_button.click()
        box.adjustSize()
        self.check(box, "도구 연결 붙여 넣은 뒤")
        box.close()
        # 캡처와 같은 흐름: 붙여 넣고 알아본 뒤 창이 스스로 크기를 정해요. 카드 영역이 아래 안내와 겹치면 안 돼요(#62)
        box = ConnectBox(None, book, probe=lambda c: mcpprobe.Result(True, []))
        box.paste.setPlainText('{"mcpServers": {"notion": {"command": "npx", "args": ["-y", "@notionhq/notion-mcp-server"],'
                               ' "env": {"NOTION_TOKEN": "ntn_****"}}, "x": {"command": "/usr/local/bin/my-server", "args": []}}}')
        box.read_button.click()
        box.adjustSize()
        box.show()
        settle(self.app)
        scroll, note = box.draft_scroll, box.note
        self.assertLessEqual(scroll.geometry().bottom(), note.geometry().top(), "알아본 연결 카드가 아래 안내와 겹쳐 잘렸어요")
        area = box.draft_area
        self.assertGreaterEqual(area.height(), area.heightForWidth(area.width()) if area.hasHeightForWidth() else area.sizeHint().height())
        # 사용자가 창을 줄이면 최소 높이에서 멈추고, 그보다 크게 되튀지 않아요(#71)
        floor = box.minimumHeight()
        box.resize(box.width(), 300)
        settle(self.app)
        self.assertEqual(box.height(), floor, "창을 줄였더니 최소 높이보다 크게 되튀었어요")
        self.assertLessEqual(scroll.geometry().bottom(), note.geometry().top(), "줄인 창에서 연결 카드가 안내와 겹쳤어요")
        book.put(cx.Connection("notion", command="npx", args=["n"], tools=[cx.Tool("search", read_only=True)]))
        box.refresh()
        box.show_drafts([])
        box.adjustSize()
        self.check(box, "도구 연결 저장 뒤")
        box.close()

    def test_ext_box(self):
        from extbox import ExtBox
        home = Path(tempfile.mkdtemp(dir=self.tmp.name))
        for name, text in (("menu-page", "---\nname: menu-page\ndescription: 가게 메뉴판 웹페이지를 만들거나 고칠 때 써요. 사진을 보고 색을 맞춰요\n---\n"),
                           ("memo", "메모\n"), ("dup", "---\nname: other\n---\n")):
            (home/".claude"/"skills"/name).mkdir(parents=True)
            (home/".claude"/"skills"/name/"SKILL.md").write_text(text, encoding="utf8")
        for dark in (False, True):
            with self.subTest(dark=dark):
                self.dress(dark)
                box = ExtBox(None, home)
                box.wish.setPlainText("매주 받은 엑셀을 합쳐서 요약해 주는 일")
                self.check(box, "스킬·에이전트 창")
                box.close()
                empty = ExtBox(None, Path(tempfile.mkdtemp(dir=self.tmp.name)))
                self.check(empty, "스킬·에이전트 빈 창")
                empty.close()

    def test_settings_box(self):
        from settingsbox import SettingsBox
        for dark in (False, True):
            with self.subTest(dark=dark):
                self.dress(dark)
                box = SettingsBox(None, "system")
                self.check(box, "설정 창")
                box.close()
                import memory
                book = memory.Book(Path(tempfile.mkdtemp(dir=self.tmp.name))/"memory.json")
                empty = SettingsBox(None, "system", book)
                self.check(empty, "설정 창(기억 없음)")
                empty.close()
                book.add("설명은 비유를 섞어 짧게, 처음 듣는 말은 한 줄로 풀어서 알려 주기")
                book.add("표는 마크다운 말고 줄글로", by=memory.ME)
                full = SettingsBox(None, "system", book)
                self.check(full, "설정 창(기억 있음)")
                full.close()

    def test_share_box(self):
        from sharebox import ShareBox
        self.dress(True)
        box = ShareBox(None, self.fx.folder)
        box.show()
        end = time.monotonic() + 5
        while not box.filled and time.monotonic() < end:
            settle(self.app, 0.05)
        self.check(box, "결과 공유 창")
        box.close()

    def test_fit_dialog_follows_content(self):
        """창이 뜬 뒤 내용만 늘어도(줄바꿈 긴 글) 창 최소 높이가 따라가 칸이 겹치지 않아요(#73)."""
        from extbox import ExtBox
        box = ExtBox(None, Path(tempfile.mkdtemp(dir=self.tmp.name)))
        box.show()
        settle(self.app)
        first = box.minimumHeight()
        label = next(w for w in box.findChildren(QLabel) if w.wordWrap() and w.isVisible())
        label.setText(label.text() + " " + "긴 설명을 여러 줄 더해요. " * 30)
        settle(self.app)
        self.assertGreater(box.minimumHeight(), first)
        self.assertEqual(problems(box), [])
        box.close()

    def test_detector_catches_squeezed_button(self):
        """빨강 시험: 일부러 좁힌 버튼·글자는 검사기가 잡아요."""
        from PySide6.QtWidgets import QPushButton
        root = QWidget()
        root.resize(300, 120)
        button = QPushButton("연결 확인하고 저장", root)
        button.setGeometry(10, 10, 40, 30)
        field = QLineEdit(root)
        field.setPlaceholderText("사이트에서 받은 값을 넣어 주세요")
        field.setGeometry(100, 10, 150, 8)
        label = QLabel("아주 긴 안내 문장이 한 줄에 다 들어가지 않아요", root)
        label.setGeometry(10, 50, 60, 20)
        out = QLabel("밖", root)
        out.setGeometry(280, 100, 60, 40)
        root.show()
        settle(self.app, 0.1)
        found = "\n".join(problems(root))
        self.assertIn("버튼 글자 잘림", found)
        self.assertIn("글자 옆 잘림", found)
        self.assertIn("창 밖으로 나감", found)
        self.assertIn("입력 칸 글자 위아래 잘림", found)
        root.close()


if __name__ == "__main__":
    unittest.main()
