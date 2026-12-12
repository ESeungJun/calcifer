"""도구 연결 창(#44): 붙여 넣어 연결하고, 켜고 끄고 지운다. 화면 모듈(PySide6).

해석·저장은 connections.py, 연결 확인은 mcpprobe.py 에 있다.
"""
import threading
from PySide6.QtCore import Qt, Signal
from PySide6.QtWidgets import (
    QDialog, QFormLayout, QFrame, QHBoxLayout, QLabel, QLineEdit, QListWidget, QListWidgetItem,
    QPlainTextEdit, QPushButton, QVBoxLayout, QWidget,
)
import connections as cx
import mcpprobe

LEAD = ("노션·구글 드라이브 같은 서비스를 AI 가 쓸 수 있게 이어요.\n"
        "사이트에서 복사한 설정을 아래에 붙여 넣기만 하면 돼요.")
HINT = ("예) 사이트의 설정 JSON, `npx -y …` 명령, `claude mcp add …` 명령, https:// 로 시작하는 주소")
RULE = "질문할 때는 '읽기만 하는' 일만 쓰고, 바꾸거나 보내는 일은 변경 계획을 승인한 뒤에만 써요."


def describe(conn):
    """목록 한 줄: 이름과 할 수 있는 일 수."""
    if not conn.tools:
        what = "할 수 있는 일을 아직 확인하지 않았어요"
    else:
        reads = len(conn.read_tools())
        what = f"할 수 있는 일 {len(conn.tools)}가지" + (f" (질문에도 쓰는 읽기 {reads}가지)" if reads else "")
    if conn.missing():
        what = "열쇠를 채워야 해요"
    return f"{conn.name}   {what}"


def preview(tools, limit=6):
    names = [t.description.split(" — ")[0] if " — " in t.description else t.name for t in tools[:limit]]
    return ", ".join(names) + (f" 외 {len(tools) - limit}가지" if len(tools) > limit else "")


class ConnectBox(QDialog):
    """연결 목록 + 붙여넣기 → 알아보기 → 열쇠 채우기 → 확인하고 저장."""
    probed = Signal(object)  # [(Connection, mcpprobe.Result)]

    def __init__(self, parent, book, folder=None, probe=mcpprobe.probe):
        super().__init__(parent)
        self.setObjectName("connect")
        self.book, self.folder, self.probe = book, folder, probe
        self.drafts = []   # 알아본 연결(아직 저장 전)
        self.fields = []   # (연결, 곳, 열쇠, 입력칸)
        self.after = []    # 확인이 끝난 뒤 부를 함수(시험용)
        self.setWindowTitle("도구 연결")
        self.setMinimumWidth(560)
        col = QVBoxLayout(self)
        col.setContentsMargins(20, 18, 20, 16)
        col.setSpacing(10)
        title = QLabel("도구 연결")
        title.setObjectName("dialogTitle")
        col.addWidget(title)
        lead = QLabel(LEAD)
        lead.setObjectName("muted")
        lead.setWordWrap(True)
        col.addWidget(lead)

        self.list = QListWidget()
        self.list.setObjectName("linkList")
        self.list.itemChanged.connect(self.toggled)
        col.addWidget(self.list)
        self.empty = QLabel("아직 연결이 없어요.")
        self.empty.setObjectName("muted")
        col.addWidget(self.empty)
        row = QHBoxLayout()
        self.importer = QPushButton()
        self.importer.clicked.connect(self.take_claude)
        row.addWidget(self.importer)
        row.addStretch()
        self.remove_button = QPushButton("지우기")
        self.remove_button.clicked.connect(self.remove)
        row.addWidget(self.remove_button)
        col.addLayout(row)
        self.list.currentItemChanged.connect(lambda *_: self.remove_button.setEnabled(self.list.currentItem() is not None))

        line = QFrame()
        line.setObjectName("divider")
        line.setFrameShape(QFrame.HLine)
        col.addWidget(line)
        add = QLabel("새 연결 붙여 넣기")
        add.setObjectName("sectionTitle")
        col.addWidget(add)
        self.paste = QPlainTextEdit()
        self.paste.setObjectName("pasteBox")
        self.paste.setPlaceholderText(HINT)
        self.paste.setFixedHeight(96)
        col.addWidget(self.paste)
        self.read_button = QPushButton("알아보기")
        self.read_button.clicked.connect(self.read)
        self.paste.textChanged.connect(lambda: self.read_button.setEnabled(bool(self.paste.toPlainText().strip())))
        self.read_button.setEnabled(False)
        row = QHBoxLayout()
        row.addStretch()
        row.addWidget(self.read_button)
        col.addLayout(row)

        self.draft_area = QWidget()
        self.draft_form = QVBoxLayout(self.draft_area)
        self.draft_form.setContentsMargins(0, 0, 0, 0)
        self.draft_form.setSpacing(6)
        col.addWidget(self.draft_area)
        self.note = QLabel()
        self.note.setObjectName("muted")
        self.note.setWordWrap(True)
        self.note.setTextInteractionFlags(Qt.TextSelectableByMouse)
        col.addWidget(self.note)

        rule = QLabel(RULE)
        rule.setObjectName("muted")
        rule.setWordWrap(True)
        col.addWidget(rule)
        bar = QHBoxLayout()
        bar.addStretch()
        self.raw_button = QPushButton("확인 없이 저장")
        self.raw_button.setToolTip("확인이 안 되는 연결도 저장해요. 할 수 있는 일을 모르면 질문할 때는 쓰지 않아요")
        self.raw_button.clicked.connect(lambda: self.store(self.filled(), []))
        bar.addWidget(self.raw_button)
        self.save_button = QPushButton("연결 확인하고 저장")
        self.save_button.setObjectName("primary")
        self.save_button.clicked.connect(self.check)
        bar.addWidget(self.save_button)
        close = QPushButton("닫기")
        close.clicked.connect(self.accept)
        bar.addWidget(close)
        col.addLayout(bar)
        self.probed.connect(self.checked)
        self.refresh()
        self.show_drafts([])

    # 목록
    def refresh(self):
        self.list.blockSignals(True)
        self.list.clear()
        for conn in self.book.items:
            item = QListWidgetItem(describe(conn))
            item.setData(Qt.UserRole, conn.name)
            item.setFlags(Qt.ItemIsEnabled | Qt.ItemIsSelectable | Qt.ItemIsUserCheckable)
            item.setCheckState(Qt.Checked if conn.enabled else Qt.Unchecked)
            tip = conn.summary()
            if conn.tools:
                tip += "\n할 수 있는 일: " + preview(conn.tools)
            item.setToolTip(tip + "\n체크를 끄면 AI 가 이 연결을 쓰지 않아요.")
            self.list.addItem(item)
        self.list.blockSignals(False)
        self.list.setVisible(bool(self.book.items))
        self.list.setFixedHeight(min(max(len(self.book.items), 1), 6) * 30 + 10)
        self.empty.setVisible(not self.book.items)
        self.remove_button.setVisible(bool(self.book.items))
        self.remove_button.setEnabled(self.list.currentItem() is not None)
        fresh = [c for c in cx.from_claude(folder=self.folder) if c.name not in self.book.names()]
        self.claude_found = fresh
        self.importer.setText(f"Claude Code 에 있는 연결 {len(fresh)}개 가져오기")
        self.importer.setToolTip("Claude Code 설정은 그대로 두고 Moru 로 복사해 와요")
        self.importer.setVisible(bool(fresh))

    def toggled(self, item):
        conn = self.book.get(item.data(Qt.UserRole))
        if conn:
            conn.enabled = item.checkState() == Qt.Checked
            self.book.save()

    def remove(self):
        item = self.list.currentItem()
        if item:
            self.book.remove(item.data(Qt.UserRole))
            self.note.setText(f"'{item.data(Qt.UserRole)}' 연결을 지웠어요.")
            self.refresh()

    def take_claude(self):
        self.show_drafts(self.claude_found)
        self.note.setText("가져올 연결이에요. 확인하고 저장하면 Moru 에서 쓸 수 있어요.")

    # 붙여넣기
    def read(self):
        try:
            found = cx.parse(self.paste.toPlainText(), taken=self.book.names())
        except ValueError as exc:
            self.show_drafts([])
            self.note.setText(str(exc))
            return
        self.show_drafts(found)
        self.note.setText(f"연결 {len(found)}개를 찾았어요." + (" 열쇠 칸을 채워 주세요." if self.fields else ""))

    def show_drafts(self, drafts):
        while self.draft_form.count():
            w = self.draft_form.takeAt(0).widget()
            if w:
                w.deleteLater()
        self.drafts, self.fields = list(drafts), []
        for conn in self.drafts:
            card = QFrame()
            card.setObjectName("linkCard")
            box = QVBoxLayout(card)
            box.setContentsMargins(12, 10, 12, 10)
            name = QLabel(conn.name)
            name.setObjectName("cardTitle")
            box.addWidget(name)
            how = QLabel(conn.summary())
            how.setObjectName("muted")
            how.setWordWrap(True)
            box.addWidget(how)
            missing = conn.missing()
            if missing:
                form = QFormLayout()
                for place, key in missing:
                    edit = QLineEdit()
                    if place != "arg":
                        edit.setEchoMode(QLineEdit.Password)
                    edit.setPlaceholderText("사이트에서 받은 값을 넣어 주세요" if place != "arg" else "예: /Users/나/문서")
                    edit.textChanged.connect(self.update_buttons)
                    form.addRow(conn.label(place, key), edit)
                    self.fields.append((conn, place, key, edit))
                box.addLayout(form)
            self.draft_form.addWidget(card)
        self.draft_area.setVisible(bool(self.drafts))
        self.update_buttons()

    def update_buttons(self):
        ready = bool(self.drafts) and all(e.text().strip() for *_, e in self.fields)
        self.save_button.setEnabled(ready)
        self.raw_button.setEnabled(ready)
        self.save_button.setVisible(bool(self.drafts))
        self.raw_button.setVisible(bool(self.drafts))

    def filled(self):
        for conn, place, key, edit in self.fields:
            conn.fill(place, key, edit.text())
        return self.drafts

    def check(self):
        drafts = self.filled()
        self.save_button.setEnabled(False)
        self.raw_button.setEnabled(False)
        self.note.setText("연결을 켜 보는 중이에요… 처음에는 내려받느라 1분쯤 걸릴 수 있어요.")

        def work():
            results = [(c, self.probe(c)) for c in drafts]
            try:
                self.probed.emit(results)
            except RuntimeError:
                pass  # 확인 중에 창이 닫혔다
        threading.Thread(target=work, daemon=True).start()

    def checked(self, results):
        good = [(c, r) for c, r in results if r.ok]
        bad = [(c, r) for c, r in results if not r.ok]
        for conn, result in good:
            conn.tools = result.tools
        lines = [f"'{c.name}' 연결됨: 할 수 있는 일 {len(r.tools)}가지" + (f" ({preview(r.tools)})" if r.tools else "")
                 for c, r in good]
        lines += [f"'{c.name}' 연결 안 됨: {r.problem}" + (f"\n{r.detail}" if r.detail else "") for c, r in bad]
        if good:
            self.store([c for c, _ in good], [c for c, _ in bad], lines)
        else:
            self.note.setText("\n".join(lines))
            self.update_buttons()
        for fn in self.after:
            fn()
        self.after.clear()

    def store(self, keep, rest, lines=None):
        """keep 을 저장하고, 남은 것(rest)은 고칠 수 있게 그대로 보인다. lines 가 없으면 '확인 없이 저장'."""
        ok = all([self.book.put(c) for c in keep])
        self.refresh()
        self.show_drafts(rest)
        if not rest:
            self.paste.clear()
        text = "\n".join(lines or [f"'{c.name}' 를 저장했어요. 할 수 있는 일은 아직 확인하지 않았어요." for c in keep])
        if not ok:
            text += "\n저장하지 못했어요. 기록 폴더를 쓸 수 있는지 확인해 주세요."
        self.note.setText(text)
