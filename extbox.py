"""스킬·에이전트 창(#45): 목록·점검, 켜고 끄기, 휴지통으로, AI 로 자세히 점검, 만들기 전 추천. 화면 모듈(PySide6).
파일 찾기·점검·옮기기 규칙은 extensions.py, AI 에게 붙일 안내문은 engine.py 에 있다.
AI 요청은 이 창이 직접 보내지 않고 ask 신호로 Studio 의 보내기 흐름(질문 → 변경 계획 → 승인)에 넘긴다."""
from PySide6.QtCore import QFile, Qt, Signal
from PySide6.QtWidgets import (
    QHBoxLayout, QLabel, QListWidget, QListWidgetItem, QMessageBox, QPlainTextEdit, QPushButton,
    QVBoxLayout,
)
from fitbox import FitDialog
import engine
import extensions as ex

LEAD = ("스킬은 AI 가 따르는 작업 방법이고, 에이전트는 일을 나눠 맡는 도우미예요. "
        "이 컴퓨터(모든 폴더)와 지금 대화 폴더에 있는 것을 보여 주고, 잘 안 쓰일 만한 곳을 찾아 줘요.")
TOGGLE = "체크를 끄면 AI 가 쓰지 않게 잠시 치워 둬요. 지우지 않으니 다시 켜면 돌아와요. (Claude Code 기준)"
EMPTY = "아직 스킬·에이전트가 없어요. 아래에 하고 싶은 일을 적으면 무엇으로 만들지 추천해 드려요."
WISH = "예: 매주 받은 엑셀 파일을 합쳐서 한 장으로 요약해 주는 일"


def describe(item):
    """목록 한 칸의 글: 이름(종류, 위치) / 설명 / 고칠 점."""
    head = f"{item.name}   ({item.kind}, {item.scope}{'' if item.on else ', 꺼 둠'})"
    lines = [head, item.description[:90] + ("…" if len(item.description) > 90 else "") or "설명 없음"]
    lines += [f"고칠 점: {p}" for p in item.problems]
    return "\n".join(lines)


class ExtBox(FitDialog):
    ask = Signal(str, str)  # 화면에 보일 요청, 이번 요청에만 붙일 안내(engine.ADVISE·CHECKUP + 목록)

    def __init__(self, parent, home, folder=None, busy=False):
        super().__init__(parent)
        self.setObjectName("extensions")
        self.home, self.folder = home, folder
        self._busy = busy if callable(busy) else (lambda: busy)  # 창이 열린 동안에도 지금 상태를 읽는다
        self.items = []
        self.setWindowTitle("스킬·에이전트")
        self.setMinimumWidth(560)
        col = QVBoxLayout(self)
        col.setContentsMargins(20, 18, 20, 16)
        col.setSpacing(10)
        title = QLabel("스킬·에이전트")
        title.setObjectName("dialogTitle")
        col.addWidget(title)
        for text in (LEAD, TOGGLE):
            note = QLabel(text)
            note.setObjectName("muted")
            note.setWordWrap(True)
            col.addWidget(note)
        self.list = QListWidget()
        self.list.setObjectName("extList")
        self.list.setWordWrap(True)
        self.list.setSelectionMode(QListWidget.ExtendedSelection)  # Shift·Cmd 로 여러 개
        self.list.setMinimumHeight(170)
        self.list.itemChanged.connect(self.switched)
        self.list.itemSelectionChanged.connect(self.update_buttons)
        col.addWidget(self.list, 1)
        self.empty = QLabel(EMPTY)
        self.empty.setObjectName("muted")
        self.empty.setWordWrap(True)
        col.addWidget(self.empty)
        self.note = QLabel()
        self.note.setObjectName("muted")
        self.note.setWordWrap(True)
        col.addWidget(self.note)
        row = QHBoxLayout()
        self.check_button = QPushButton("고른 것 AI 로 점검")
        self.check_button.setToolTip("고른 스킬·에이전트 내용을 선택한 AI 서비스로 보내 고칠 점을 물어봐요. 파일은 바꾸지 않아요")
        self.check_button.clicked.connect(self.checkup)
        self.trash_button = QPushButton("휴지통으로")
        self.trash_button.clicked.connect(self.trash)
        row.addStretch()
        row.addWidget(self.trash_button)
        row.addWidget(self.check_button)
        col.addLayout(row)
        section = QLabel("새로 만들기 전에 추천받기")
        section.setObjectName("sectionTitle")
        col.addWidget(section)
        self.wish = QPlainTextEdit()
        self.wish.setPlaceholderText(WISH)
        self.wish.setFixedHeight(64)
        self.wish.textChanged.connect(self.update_buttons)
        col.addWidget(self.wish)
        bar = QHBoxLayout()
        bar.addStretch()
        self.advise_button = QPushButton("무엇으로 만들지 추천받기")
        self.advise_button.setObjectName("primary")
        self.advise_button.clicked.connect(self.advise)
        close = QPushButton("닫기")
        close.clicked.connect(self.reject)
        bar.addWidget(self.advise_button)
        bar.addWidget(close)
        col.addLayout(bar)
        self.reload()

    @property
    def busy(self):
        return self._busy()

    def reload(self):
        unread = []
        self.items = ex.find(self.home, self.folder, unread)
        self.list.blockSignals(True)
        self.list.clear()
        for item in self.items:
            row = QListWidgetItem(describe(item))
            row.setFlags(row.flags() | Qt.ItemIsUserCheckable)
            row.setCheckState(Qt.Checked if item.on else Qt.Unchecked)
            row.setToolTip(str(item.path))
            self.list.addItem(row)
        self.list.blockSignals(False)
        self.list.setVisible(bool(self.items))
        self.empty.setVisible(not self.items)
        fix = sum(1 for i in self.items if i.problems)
        notes = [f"고칠 점이 있는 것 {fix}개를 위에 모아 뒀어요."] if fix else []
        notes += [f"읽지 못한 폴더가 있어요: {', '.join(unread[:3])}"] if unread else []
        self.note.setText("\n".join(notes))
        self.update_buttons()

    def chosen(self):
        return [self.items[self.list.row(r)] for r in self.list.selectedItems()]

    def update_buttons(self):
        picked = [i for i in self.chosen() if not i.linked]
        self.trash_button.setEnabled(bool(picked) and not self.busy)  # AI 가 폴더에서 일하는 동안에는 옮기지 않는다
        self.check_button.setEnabled(bool(picked) and not self.busy)
        self.advise_button.setEnabled(bool(self.wish.toPlainText().strip()) and not self.busy)
        self.advise_button.setToolTip("지금 응답이 끝난 뒤에 추천받을 수 있어요" if self.busy else "")

    def switched(self, row):
        item = self.items[self.list.row(row)]
        want = row.checkState() == Qt.Checked
        if want == item.on:
            return
        if self.busy or item.linked:
            self.note.setText("지금 응답이 끝난 뒤에 켜고 끌 수 있어요." if self.busy else ex.LINKED)
            self.list.blockSignals(True)
            row.setCheckState(Qt.Checked if item.on else Qt.Unchecked)
            self.list.blockSignals(False)
            return
        try:
            ex.toggle(item)
        except OSError as exc:  # PermissionError(링크)도 여기로
            self.note.setText(f"{item.name} 을(를) {'켜지' if want else '끄지'} 못했어요. {exc.strerror or exc}")
            self.list.blockSignals(True)
            row.setCheckState(Qt.Checked if item.on else Qt.Unchecked)
            self.list.blockSignals(False)
            return
        self.reload()

    def trash(self):
        picked = [i for i in self.chosen() if not i.linked and ex.clean(i.guard, i.target)]
        if not picked or self.busy:
            return
        names = "\n".join(f"{i.name}  ({ex.label(i.target.name)}, {i.scope})" for i in picked)
        answer = QMessageBox.question(self, "휴지통으로", f"아래를 휴지통으로 옮길까요? 휴지통에서 되살릴 수 있어요.\n\n{names}")
        if answer != QMessageBox.Yes:
            return
        failed = [i.name for i in picked if not QFile.moveToTrash(str(i.target))]
        self.reload()
        if failed:
            self.note.setText("휴지통으로 옮기지 못했어요: " + ", ".join(failed))

    def checkup(self):
        picked = [i for i in self.chosen() if not i.linked]
        if not picked or self.busy:
            return
        names = ", ".join(i.name for i in picked[:5]) + (f" 외 {len(picked)-5}개" if len(picked) > 5 else "")
        self.ask.emit(f"스킬·에이전트 점검: {names}", engine.CHECKUP + "\n" + ex.bundle(picked))
        self.accept()

    def advise(self):
        wish = self.wish.toPlainText().strip()
        if not wish or self.busy:
            return
        self.ask.emit(f"만들기 전 추천: {wish}", engine.ADVISE + "\n" + ex.summary(self.items))
        self.accept()
