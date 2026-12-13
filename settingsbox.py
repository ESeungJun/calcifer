"""설정 창(#50): 화면 테마, 기억(#46). 화면 모듈(PySide6).
테마는 고르면 바로 바뀌고 저장은 Studio 가 ui.json 에 한다. 기억은 memory.Book 을 바로 고친다(memory.json)."""
from PySide6.QtCore import Qt, QTimer, Signal
from PySide6.QtWidgets import (QAbstractItemView, QButtonGroup, QCheckBox, QDialog, QFrame, QHBoxLayout, QLabel, QLayout, QLineEdit,
                               QListWidget, QListWidgetItem, QMessageBox, QPushButton, QRadioButton, QVBoxLayout)

import memory
import theme

NOTE = "고르면 바로 바뀌어요. '컴퓨터 설정 따라가기'는 컴퓨터를 어둡게 쓰면 Moru 도 어두워져요."
REMEMBER = "대화에서 알게 된 취향을 기억해요"
WHERE = "이 컴퓨터에만 저장돼요. 요청할 때마다 고른 AI 서비스에 함께 보내요. 모든 폴더에 같이 써요."
WHERE_OFF = "꺼 두면 새로 기억하지 않고, 적어 둔 것도 보내지 않아요."
EMPTY = "아직 기억한 것이 없어요. '앞으로 설명은 짧게 해 줘'처럼 말하면 여기에 쌓여요."
EMPTY_OFF = "아직 기억한 것이 없어요."
ROWS = 4  # 목록에서 스크롤 없이 보이는 줄 수
MOST_HEIGHT = 200  # 긴 기억이 많아도 목록은 이 높이까지만(작은 창에서도 창이 화면을 넘지 않게), 넘으면 스크롤
WIDTH = 400  # 창 안쪽 최소 폭(창 440 - 좌우 여백). 글꼴이 좁아도 줄이 접혀 길어지지 않게
ITEM_PAD, ITEM_EXTRA = 6, 17  # theme 의 #memoryList::item 좌우 여백, 위아래 여백+구분선
WHY = {  # memory.Book.why → 안내 한 줄
    "있음": "이미 기억하고 있어요.",
    "거름": "메일·전화번호·비밀번호 같은 것은 기억하지 않아요.",
    "가득": f"직접 적은 기억이 {memory.MOST}개로 가득 찼어요. 하나를 지워 주세요.",
    "저장": "저장하지 못했어요. 컴퓨터 저장 공간을 확인해 주세요.",
    "빔": "",
}


def when(item):
    """목록 도움말: 누가 언제 적었나."""
    try:
        day = f"{int(item['at'][5:7])}월 {int(item['at'][8:10])}일"
    except ValueError:
        day = ""
    return ("직접 적음" if item["by"] == memory.ME else "대화에서 기억함") + (f" ({day})" if day else "")


class SettingsBox(QDialog):
    changed = Signal(str)  # 고른 테마 모드(theme.MODES 의 열쇠)

    def __init__(self, parent, mode, book=None):
        super().__init__(parent)
        self.setObjectName("settings")
        self.setWindowTitle("설정")
        self.book = book
        col = QVBoxLayout(self)
        col.setSizeConstraint(QLayout.SetFixedSize)  # 내용에 맞춘 크기: 기억이 늘고 줄면 창도 따라간다
        col.setContentsMargins(20, 18, 20, 16)
        col.setSpacing(10)
        title = QLabel("설정")
        title.setObjectName("dialogTitle")
        title.setMinimumWidth(WIDTH)  # 내용 맞춤 크기(SetFixedSize)에서도 최소 폭이 먹게 한 칸에 건다
        col.addWidget(title)
        section = QLabel("화면 테마")
        section.setObjectName("sectionTitle")
        col.addWidget(section)
        self.group = QButtonGroup(self)
        self.choices = {}
        for key, text in theme.MODES.items():
            choice = QRadioButton(text)
            choice.setChecked(key == mode)
            choice.toggled.connect(lambda on, key=key: on and self.changed.emit(key))
            self.group.addButton(choice)
            self.choices[key] = choice
            col.addWidget(choice)
        note = QLabel(NOTE)
        note.setObjectName("muted")
        note.setWordWrap(True)
        col.addWidget(note)
        if book is not None:
            self.memory_section(col)
        bar = QHBoxLayout()
        bar.addStretch()
        close = QPushButton("닫기")
        close.setDefault(True)  # Enter 는 닫기만. 지우기가 기본 단추가 되면 Enter 로 확인 없이 지워진다
        close.clicked.connect(self.accept)
        bar.addWidget(close)
        col.addLayout(bar)

    # ── 기억 (#46) ──
    def memory_section(self, col):
        line = QFrame()
        line.setObjectName("divider")
        line.setFixedHeight(1)
        col.addWidget(line)
        section = QLabel("기억")
        section.setObjectName("sectionTitle")
        col.addWidget(section)
        self.remember = QCheckBox(REMEMBER)
        self.remember.setChecked(self.book.on)
        self.remember.toggled.connect(self.turn)
        col.addWidget(self.remember)
        self.where = QLabel(WHERE)
        self.where.setObjectName("muted")
        self.where.setWordWrap(True)
        col.addWidget(self.where)
        self.empty = QLabel(EMPTY)
        self.empty.setObjectName("muted")
        self.empty.setWordWrap(True)
        col.addWidget(self.empty)
        self.list = QListWidget()
        self.list.setObjectName("memoryList")
        self.list.setWordWrap(True)
        self.list.itemSelectionChanged.connect(self.update_buttons)
        self.list.itemChanged.connect(self.edited)
        self.later = False
        self.list.itemDelegate().closeEditor.connect(lambda *_: self.later and QTimer.singleShot(0, self.fill))
        col.addWidget(self.list)
        bar = QHBoxLayout()
        self.remove_button = QPushButton("지우기")
        self.remove_button.clicked.connect(self.remove)
        self.clear_button = QPushButton("모두 지우기")
        self.clear_button.clicked.connect(self.clear)
        self.hint = QLabel("두 번 눌러 고쳐요")
        self.hint.setObjectName("muted")
        for widget in (self.remove_button, self.clear_button, self.hint):
            bar.addWidget(widget)
        bar.addStretch()
        col.addLayout(bar)
        add = QHBoxLayout()
        self.entry = QLineEdit()
        self.entry.setPlaceholderText("기억해 둘 것을 적어 주세요 (예: 답은 존댓말로 짧게)")
        self.entry.setMaxLength(memory.LONG)
        self.entry.returnPressed.connect(self.add)
        self.add_button = QPushButton("더하기")
        self.add_button.clicked.connect(self.add)
        add.addWidget(self.entry, 1)
        add.addWidget(self.add_button)
        for button in (self.remove_button, self.clear_button, self.add_button):
            button.setAutoDefault(False)
        col.addLayout(add)
        self.memory_note = QLabel("")
        self.memory_note.setObjectName("muted")
        self.memory_note.setWordWrap(True)
        self.memory_note.hide()
        col.addWidget(self.memory_note)
        self.fill()

    def keyPressEvent(self, event):
        if self.book is not None and self.focusWidget() is self.entry and event.key() in (Qt.Key_Return, Qt.Key_Enter):
            return  # 입력칸의 Enter 는 더하기만(returnPressed). 창을 닫지 않아야 거절 이유가 보인다
        super().keyPressEvent(event)

    def fill(self):
        if self.list.state() == QAbstractItemView.EditingState:
            self.later = True  # 줄을 고치는 중이면 고친 글이 사라지지 않게, 편집이 끝난 뒤 다시 그린다
            return
        self.later = False
        self.list.blockSignals(True)
        self.list.clear()
        for item in self.book.items:
            row = QListWidgetItem(item["text"])
            row.setData(Qt.UserRole, item["text"])  # 줄 번호 대신 이 글로 찾는다(열어 둔 사이 새 기억이 와도 어긋나지 않게)
            row.setFlags(row.flags() | Qt.ItemIsEditable)
            row.setToolTip(when(item))
            self.list.addItem(row)
        self.list.blockSignals(False)
        on = self.book.on
        self.where.setText(WHERE if on else WHERE_OFF)
        self.empty.setText(EMPTY if on else EMPTY_OFF)
        self.list.setProperty("off", not on)  # 꺼져 있으면 목록 글자를 흐리게(theme #memoryList[off="true"])
        self.list.style().unpolish(self.list)
        self.list.style().polish(self.list)
        has = bool(self.book.items)
        for widget in (self.list, self.remove_button, self.clear_button, self.hint):
            widget.setVisible(has)  # 기억이 없으면 목록과 지우기 단추 대신 안내 한 줄만
        self.empty.setVisible(not has)
        self.fit()
        self.update_buttons()

    def fit(self):
        """ROWS 줄까지는 잘리지 않게 목록 높이를 맞추고 창 크기를 다시 잡는다. 그보다 많으면 스크롤."""
        if not self.book.items:
            return
        # Qt 가 알려 주는 줄 높이는 스타일시트 여백(theme #memoryList::item 위아래 8px·구분선 1px)을 빼서
        # 글꼴로 접히는 줄 수를 재고 그 여백을 더한다
        metrics = self.list.fontMetrics()
        width = max(self.list.viewport().width() - 2 * ITEM_PAD, 120)
        rows = sum(metrics.boundingRect(0, 0, width, 10000, Qt.TextWordWrap, item["text"]).height() + ITEM_EXTRA
                   for item in self.book.items[:ROWS])
        self.list.setFixedHeight(min(self.list.frameWidth() * 2 + rows, MOST_HEIGHT))

    def showEvent(self, event):
        # 열자마자 첫 라디오가 포커스를 받아 주황 글자로 보이지 않게, 창 자체에 포커스를 둔다(#58).
        # Tab 을 누르면 첫 칸으로 가고, Enter 는 그대로 기본 단추('닫기')가 받는다.
        # ClickFocus: Tab 순환에는 끼지 않는다(StrongFocus 면 '닫기' 다음 Tab 이 보이지 않는 칸에 멈췄다, #71)
        self.setFocusPolicy(Qt.ClickFocus)
        QTimer.singleShot(0, self.setFocus)
        super().showEvent(event)
        if self.book is not None:
            QTimer.singleShot(0, self.fit)  # 처음 뜬 뒤 목록 폭이 정해지면 다시 잰다

    def update_buttons(self):
        self.remove_button.setEnabled(bool(self.list.selectedItems()))
        self.clear_button.setEnabled(bool(self.book.items))

    def say(self, text):
        self.memory_note.setText(text)
        self.memory_note.setVisible(bool(text))

    def turn(self, on):
        self.book.turn(on)
        self.fill()

    def edited(self, row):
        index = self.book.find(row.data(Qt.UserRole))
        if index < 0 or self.book.edit(index, row.text()):
            self.say("")
        else:
            self.say(WHY.get(self.book.why) or "고치지 않았어요.")
        self.fill()

    def remove(self):
        for text in [r.data(Qt.UserRole) for r in self.list.selectedItems()]:
            index = self.book.find(text)
            if index >= 0:
                self.book.remove(index)
        self.say("")
        self.fill()

    def clear(self):
        answer = QMessageBox.question(self, "모두 지우기", "기억한 것을 모두 지울까요? 되돌릴 수 없어요.")
        if answer == QMessageBox.Yes:
            self.book.clear()
            self.say("")
            self.fill()

    def add(self):
        text = self.entry.text().strip()
        if not text:
            return
        saved = self.book.add(text, by=memory.ME)
        if saved or self.book.why == "있음":
            self.entry.clear()
        self.say("" if saved else WHY.get(self.book.why, ""))
        self.fill()
