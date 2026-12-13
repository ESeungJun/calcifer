"""도구 연결 창(#44): 붙여 넣어 연결하고, 켜고 끄고 지운다. 화면 모듈(PySide6).

해석·저장은 connections.py, 연결 확인은 mcpprobe.py 에 있다.
"""
import copy
import os
import re
import threading
from PySide6.QtCore import Qt, QTimer, Signal
from PySide6.QtWidgets import (
    QCheckBox, QDialog, QFormLayout, QFrame, QHBoxLayout, QLabel, QLineEdit, QListWidget, QListWidgetItem,
    QPlainTextEdit, QPushButton, QScrollArea, QVBoxLayout, QWidget,
)
import connections as cx
import mcpprobe

LEAD = ("노션·구글 드라이브 같은 서비스를 AI 가 쓸 수 있게 이어요.\n"
        "사이트에서 복사한 설정을 아래에 붙여 넣기만 하면 돼요.")
HINT = ("예) 사이트의 설정 JSON, `npx -y …` 명령, `claude mcp add …` 명령, https:// 로 시작하는 주소")
RULE = ("질문할 때는 '읽기만 하는' 일만 쓰고, 바꾸거나 보내는 일은 변경 계획을 승인한 뒤에만 써요. "
        "읽는 일도 내용을 그 서비스로 보내니 믿을 수 있는 곳에서 받은 연결만 켜 주세요.")
KEYISH = re.compile(r"key|token|secret|pass|auth|cred|cookie", re.I)


def tall(layout, width):
    """줄바꿈 글자가 든 레이아웃이 그 폭에서 필요한 높이. 폭을 모르거나 셈할 수 없으면 0."""
    if width <= 0 or not layout.hasHeightForWidth():
        return 0
    return max(layout.totalHeightForWidth(width), 0)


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
        self.drafts = []   # 알아본 연결(아직 저장 전, 자리 표시 그대로)
        self.fields = []   # (연결, 곳, 열쇠, 입력칸)
        self.allows = []   # (연결, '실행해도 돼요' 체크): 잘 알려진 실행기가 아닌 프로그램
        self.after = []    # 확인이 끝난 뒤 부를 함수(시험용)
        self.round = 0     # 확인 차례 번호: 창을 닫았거나 새로 알아본 뒤 온 늦은 결과는 버린다
        self.busy = False
        self.claude_all = cx.from_claude(folder=folder)  # 창을 열 때 한 번만 읽는다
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
        # 카드가 여럿이면 창이 화면 높이의 2/3 를 넘지 못해 칸이 눌린다(#50 잘림 검사): 카드만 스크롤한다
        self.draft_scroll = QScrollArea()
        self.draft_scroll.setWidgetResizable(True)
        self.draft_scroll.setFrameShape(QFrame.NoFrame)
        self.draft_scroll.setWidget(self.draft_area)
        col.addWidget(self.draft_scroll, 1)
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
        fresh = [c for c in self.claude_all if c.name not in self.book.names()]
        self.claude_found = fresh
        self.importer.setText(f"Claude Code 에 있는 연결 {len(fresh)}개 가져오기")
        self.importer.setToolTip("Claude Code 설정은 그대로 두고 Moru 로 복사해 와요")
        self.importer.setVisible(bool(fresh))
        self.importer.setEnabled(not self.busy)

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

    def show_drafts(self, drafts, values=None):
        """알아본 연결 카드. values 는 다시 보일 때 넣어 둘 칸 값 {(이름, 곳, 열쇠): 글자}."""
        while self.draft_form.count():
            w = self.draft_form.takeAt(0).widget()
            if w:
                w.deleteLater()
        self.drafts, self.fields, self.allows = list(drafts), [], []
        values = values or {}
        for conn in self.drafts:
            card = QFrame()
            card.setObjectName("linkCard")
            box = QVBoxLayout(card)
            box.setContentsMargins(12, 10, 12, 10)
            name = QLabel(conn.name)
            name.setObjectName("cardTitle")
            box.addWidget(name)
            how = QLabel(("주소: " if conn.url else "이 컴퓨터에서 실행해요: ") + conn.summary())
            how.setObjectName("muted")
            how.setWordWrap(True)
            box.addWidget(how)
            shown = [f"{k}={'••••' if KEYISH.search(k) or cx.is_placeholder(v) else v}"
                     for k, v in {**conn.env, **conn.headers}.items()]
            if shown:  # 붙여 넣은 설정에 든 값을 모두 보인다(열쇠로 보이는 값은 가림)
                extra = QLabel("함께 넘기는 값: " + ", ".join(shown))
                extra.setObjectName("muted")
                extra.setWordWrap(True)
                box.addWidget(extra)
            if conn.unusual():
                allow = QCheckBox(f"'{os.path.basename(conn.command)}' 프로그램을 이 컴퓨터에서 실행해도 돼요")
                allow.setToolTip("npx·uvx·docker 같은 흔한 실행기가 아니에요. 믿을 수 있는 곳에서 받은 설정일 때만 체크해 주세요")
                allow.toggled.connect(self.update_buttons)
                box.addWidget(allow)
                self.allows.append((conn, allow))
            missing = conn.missing()
            if missing:
                form = QFormLayout()
                for place, key in missing:
                    edit = QLineEdit(values.get((conn.name, place, key), ""))
                    path = conn.is_path(place, key)
                    if not path:
                        edit.setEchoMode(QLineEdit.Password)
                    edit.setPlaceholderText("예: /Users/나/문서" if path else "사이트에서 받은 값을 넣어 주세요")
                    edit.setMinimumHeight(edit.sizeHint().height())
                    edit.textChanged.connect(self.update_buttons)
                    form.addRow(conn.label(place, key), edit)
                    self.fields.append((conn, place, key, edit))
                box.addLayout(form)
            self.draft_form.addWidget(card)
        self.draft_scroll.setVisible(bool(self.drafts))
        self.fit_drafts()
        QTimer.singleShot(0, self.fit_drafts)  # 글꼴·스타일이 입혀진 뒤 다시 잰다
        self.update_buttons()

    def fit_drafts(self):
        """카드 영역 높이: 카드가 다 보이게, 단 240px 를 넘으면 스크롤한다.
        안쪽 위젯은 자기 높이보다 줄지 않게 둔다. 그래야 창이 낮을 때 카드가 눌려 잘리지 않고 스크롤 막대가 생긴다(#62)."""
        try:
            # 줄바꿈 글자는 폭에 따라 키가 바뀐다: 기본 크기가 아니라 지금 폭으로 잰다
            need = tall(self.draft_form, self.draft_scroll.viewport().width()) or self.draft_area.sizeHint().height()
            self.draft_area.setMinimumHeight(need)
            self.draft_scroll.setMinimumHeight(min(need, 240))
            self.fit_window()
        except RuntimeError:
            pass  # 창이 이미 지워졌다

    def fit_window(self):
        """창 최소 높이는 줄바꿈 글자를 셈하지 않아 실제 폭에서 모자랄 수 있다. 모자라면 칸이 겹쳐 카드가 잘리니(#62)
        지금 폭에서 필요한 높이를 창 최소 높이로 둔다(작으면 Qt 가 창을 키운다). 화면이 모자라면 카드 영역 최소 높이를
        줄여 스크롤로 넘긴다. resize 로 직접 늘리면 사용자가 창을 줄일 때마다 되튀어서 최소 높이로만 막는다(#71)."""
        need = tall(self.layout(), self.width())
        if not need:
            return
        room = self.screen().availableGeometry().height() if self.screen() else need
        over = need - room
        if over > 0:
            self.draft_scroll.setMinimumHeight(max(self.draft_scroll.minimumHeight() - over, 80))
            need = tall(self.layout(), self.width()) or need
        floor = min(need, room)
        if self.minimumHeight() != floor:
            self.setMinimumHeight(floor)

    def showEvent(self, event):
        super().showEvent(event)
        self.fit_drafts()

    def resizeEvent(self, event):
        super().resizeEvent(event)
        if hasattr(self, "draft_scroll"):  # 칸을 다 만들기 전에도 불릴 수 있다
            self.fit_drafts()  # 폭이 바뀌면 줄바꿈 글자 높이도 바뀐다

    def update_buttons(self):
        ready = (bool(self.drafts) and not self.busy and all(e.text().strip() for *_, e in self.fields)
                 and all(a.isChecked() for _, a in self.allows))
        self.save_button.setEnabled(ready)
        self.raw_button.setEnabled(ready)
        self.save_button.setVisible(bool(self.drafts))
        self.raw_button.setVisible(bool(self.drafts))
        self.read_button.setEnabled(not self.busy and bool(self.paste.toPlainText().strip()))
        self.importer.setEnabled(not self.busy)

    def values(self):
        return {(c.name, p, k): e.text() for c, p, k, e in self.fields}

    def filled(self):
        """칸을 채운 사본. 카드의 연결(자리 표시 그대로)은 두어서, 실패하면 같은 칸으로 다시 고칠 수 있다."""
        out = []
        for conn in self.drafts:
            done = copy.deepcopy(conn)
            for c, place, key, edit in self.fields:
                if c is conn:
                    done.fill(place, key, edit.text())
            out.append(done)
        return out

    def set_busy(self, on):
        self.busy = on
        self.paste.setReadOnly(on)
        self.update_buttons()

    def check(self):
        pairs = list(zip(self.drafts, self.filled()))
        self.round += 1
        number = self.round
        self.set_busy(True)
        self.note.setText("연결을 켜 보는 중이에요… 처음에는 내려받느라 1분쯤 걸릴 수 있어요.")

        def work():
            results = [(original, done, self.probe(done)) for original, done in pairs]
            try:
                self.probed.emit((number, results))
            except RuntimeError:
                pass  # 확인 중에 창이 지워졌다
        threading.Thread(target=work, daemon=True).start()

    def done(self, code):
        """창이 닫히면 확인 차례를 넘겨, 늦게 온 결과가 저장되지 않게 한다."""
        self.round += 1
        super().done(code)

    def checked(self, payload):
        number, results = payload
        if number != self.round:
            return
        values = self.values()
        self.set_busy(False)
        good = [(d, r) for _, d, r in results if r.ok]
        bad = [(o, d, r) for o, d, r in results if not r.ok]
        for conn, result in good:
            conn.tools = result.tools
        lines = [f"'{c.name}' 연결됨: 할 수 있는 일 {len(r.tools)}가지" + (f" ({preview(r.tools)})" if r.tools else "")
                 + (f" {r.detail}" if r.detail else "") for c, r in good]
        lines += [f"'{d.name}' 연결 안 됨: {r.problem}" + (f"\n{r.detail}" if r.detail else "") for _, d, r in bad]
        if good:
            self.store([c for c, _ in good], [o for o, _, _ in bad], lines, values)
        else:
            self.note.setText("\n".join(lines))
            self.update_buttons()
        for fn in self.after:
            fn()
        self.after.clear()

    def store(self, keep, rest, lines=None, values=None):
        """keep 을 저장하고, 남은 것(rest)은 넣은 값 그대로 고칠 수 있게 보인다. lines 가 없으면 '확인 없이 저장'."""
        ok = all([self.book.put(c) for c in keep])
        self.refresh()
        self.show_drafts(rest, values)
        if not rest:
            self.paste.clear()
        text = "\n".join(lines or [f"'{c.name}' 를 저장했어요. 할 수 있는 일은 아직 확인하지 않았어요." for c in keep])
        if not ok:
            text += "\n저장하지 못했어요. 기록 폴더를 쓸 수 있는지 확인해 주세요."
        self.note.setText(text)
