"""오른쪽 파일 패널(#22): 지금 대화 폴더의 파일 구조와 마지막 변경 표시.

화면 모듈이다(PySide6). 폴더를 읽기만 하고 쓰지 않는다. 파일 열기는 운영체제 기본 앱에 맡긴다.
"""
import sys
from pathlib import Path
from PySide6.QtCore import Qt, QDir, QRect, QSize, QUrl, Signal
from PySide6.QtGui import QColor, QDesktopServices, QFont, QFontMetrics
from PySide6.QtWidgets import (
    QFileSystemModel, QFrame, QHBoxLayout, QLabel, QListWidget, QListWidgetItem, QMenu, QMessageBox, QPushButton, QStyledItemDelegate,
    QTreeView, QVBoxLayout,
)
import snapshot
import theme

NEW, MODIFIED = "새로", "고침"
DIM = set(snapshot.SKIP_DIRS)  # 사본에서 빼는 폴더는 흐리게(숨긴 폴더 .git 등은 아예 안 보임)
WIDTH, RAIL = 252, 40
# 두 번 눌러 열면 프로그램처럼 실행되는 파일. AI 가 만든 파일일 수 있어 열기 전에 묻는다
RUNNABLE = {".app", ".exe", ".msi", ".bat", ".cmd", ".com", ".ps1", ".vbs", ".vbe", ".js", ".jse", ".wsf",
            ".scr", ".lnk", ".command", ".sh", ".tool", ".pkg", ".jar", ".py", ".pyw", ".workflow", ".scpt"}


def opener():
    if sys.platform == "darwin":
        return "Finder에서 열기"
    if sys.platform.startswith("win"):
        return "탐색기에서 열기"
    return "폴더 열기"


def confirm_run(parent, name):
    box = QMessageBox(QMessageBox.Warning, "실행되는 파일", f"'{name}' 은(는) 열면 프로그램처럼 실행돼요.\n"
                      "내용을 확인한 파일만 열어 주세요.", parent=parent)
    run = box.addButton("열기", QMessageBox.AcceptRole)
    box.addButton("취소", QMessageBox.RejectRole)
    box.exec()
    return box.clickedButton() is run


def open_path(parent, path):
    """파일을 기본 앱으로 연다. 실행되는 파일이면 먼저 묻는다. 열었으면 True."""
    path = Path(path)
    runnable = path.suffix.lower() in RUNNABLE
    if not (path.is_file() or (runnable and path.exists())):
        return False
    if runnable and not confirm_run(parent, path.name):
        return False
    return QDesktopServices.openUrl(QUrl.fromLocalFile(str(path)))


class RevertBox(QMessageBox):
    """되돌리기 확인 창. 바뀐 파일을 체크 목록으로 보이고 고른 것만 되돌린다(#29).

    picked(): 고른 상대 경로 모음. 처음엔 only(없으면 전부)가 체크돼 있다.
    """
    KINDS = (("added", "만든 파일", "보관 폴더로 옮겨요"), ("modified", "고친 파일", "원래 내용으로"),
             ("removed", "지운 파일", "되살려요"))

    def __init__(self, parent, name, changes, only=None):
        super().__init__(parent)
        self.setWindowTitle("변경 되돌리기")
        self.setTextFormat(Qt.PlainText)
        self.setText(f"'{name}' 폴더에서 고른 파일을 이번 변경 전으로 되돌릴까요?\n"
                     "새로 만든 파일은 지우지 않고 Moru 보관 폴더로 옮겨요.")
        self.list = QListWidget()
        self.list.setObjectName("revertList")
        for attr, kind, what in self.KINDS:
            for rel in getattr(changes, attr):
                item = QListWidgetItem(f"{rel}   ({kind}, {what})")
                item.setData(Qt.UserRole, rel)
                item.setFlags(Qt.ItemIsEnabled | Qt.ItemIsUserCheckable)
                item.setCheckState(Qt.Checked if only is None or rel in only else Qt.Unchecked)
                self.list.addItem(item)
        rows = self.list.count()
        self.list.setMinimumWidth(420)
        self.list.setFixedHeight(min(rows, 8) * 30 + 6)
        grid = self.layout()
        grid.addWidget(self.list, 1, 1, 1, max(1, grid.columnCount()-1))
        self.yes = self.addButton("되돌리기", QMessageBox.AcceptRole)
        self.setDefaultButton(self.addButton("취소", QMessageBox.RejectRole))
        self.list.itemChanged.connect(lambda _: self.yes.setEnabled(bool(self.picked())))
        self.yes.setEnabled(bool(self.picked()))

    def picked(self):
        return {self.list.item(i).data(Qt.UserRole) for i in range(self.list.count())
                if self.list.item(i).checkState() == Qt.Checked}

    def check(self, rel, on):
        for i in range(self.list.count()):
            if self.list.item(i).data(Qt.UserRole) == rel:
                self.list.item(i).setCheckState(Qt.Checked if on else Qt.Unchecked)


class Marks(QStyledItemDelegate):
    """파일 줄 오른쪽에 '새로'·'고침' 표시를 그리고, 변경이 든 폴더에는 점을 찍는다."""

    def __init__(self, model, parent=None):
        super().__init__(parent)
        self.model = model
        self.root = None
        self.files = {}  # 폴더 기준 상대 경로(/) → NEW|MODIFIED
        self.dirs = set()  # 변경이 든 폴더의 상대 경로

    def set(self, root, added=(), modified=()):
        self.root = Path(root) if root else None
        self.files = {**{p: NEW for p in added}, **{p: MODIFIED for p in modified}}
        self.dirs = {"/".join(Path(p).parts[:i]) for p in self.files for i in range(1, len(Path(p).parts))}

    def kind(self, index):
        """그 줄의 표시: NEW·MODIFIED·'dir'(변경이 든 폴더)·None."""
        if self.root is None:
            return None
        try:
            rel = Path(self.model.filePath(index)).relative_to(self.root).as_posix()
        except ValueError:
            return None
        if rel in self.files:
            return self.files[rel]
        return "dir" if rel in self.dirs else None

    def initStyleOption(self, option, index):
        super().initStyleOption(option, index)
        if self.model.fileName(index) in DIM:
            option.palette.setColor(option.palette.ColorRole.Text, QColor(theme.COLOR["text-3"]))

    def paint(self, painter, option, index):
        kind = self.kind(index)
        if not kind:
            return super().paint(painter, option, index)
        c = theme.COLOR
        painter.save()
        if kind == "dir":
            super().paint(painter, option, index)
            painter.setRenderHint(painter.RenderHint.Antialiasing)
            painter.setPen(Qt.NoPen)
            painter.setBrush(QColor(c["accent"]))
            r = option.rect
            painter.drawEllipse(r.right()-14, r.center().y()-3, 6, 6)
            painter.restore()
            return
        font = QFont(option.font)
        font.setPixelSize(theme.TYPE["caption"][0]-1)
        font.setWeight(QFont.DemiBold)
        fm = QFontMetrics(font)
        badge = QRect(0, 0, fm.horizontalAdvance(kind)+10, fm.height()+2)
        badge.moveCenter(option.rect.center())
        badge.moveRight(option.rect.right()-6)
        option.rect = option.rect.adjusted(0, 0, -badge.width()-10, 0)  # 이름이 표시 밑으로 들어가지 않게
        super().paint(painter, option, index)
        painter.setRenderHint(painter.RenderHint.Antialiasing)
        painter.setPen(Qt.NoPen)
        painter.setBrush(QColor(c["accent-soft"] if kind == NEW else c["surface-hover"]))
        painter.drawRoundedRect(badge, theme.RADIUS["sm"]-2, theme.RADIUS["sm"]-2)
        painter.setPen(QColor(c["accent-text"] if kind == NEW else c["text-2"]))
        painter.setFont(font)
        painter.drawText(badge, Qt.AlignCenter, kind)
        painter.restore()

    def sizeHint(self, option, index):
        size = super().sizeHint(option, index)
        return QSize(size.width(), max(size.height(), 28))


class FilePanel(QFrame):
    """펼친 패널과 접힌 막대 두 모양. toggled(펼침 여부)는 사용자가 직접 접고 편 것만 알린다."""
    toggled = Signal(bool)
    revert_one = Signal(str)  # 이 파일만 되돌리기(폴더 기준 상대 경로)

    def __init__(self):
        super().__init__()
        self.setObjectName("files")
        self.folder = None
        self.changed = False
        outer = QHBoxLayout(self)
        outer.setContentsMargins(0, 0, 0, 0)
        outer.setSpacing(0)

        # 접힌 막대: 누르면 펼친다. 바뀐 파일이 있으면 점
        self.rail = QPushButton("‹\n파일")
        self.rail.setObjectName("filesRail")
        self.rail.setToolTip("폴더의 파일 보기")
        self.rail.setFixedWidth(RAIL)
        self.rail.setSizePolicy(self.rail.sizePolicy().horizontalPolicy(), self.rail.sizePolicy().Policy.Expanding)
        self.rail.clicked.connect(lambda: self.toggled.emit(True))
        outer.addWidget(self.rail)

        self.body = QFrame()
        self.body.setObjectName("filesBody")
        self.body.setFixedWidth(WIDTH)
        col = QVBoxLayout(self.body)
        col.setContentsMargins(10, 18, 10, 12)
        col.setSpacing(6)
        head = QHBoxLayout()
        head.setContentsMargins(6, 0, 0, 4)
        title = QLabel("파일")
        title.setObjectName("filesTitle")
        head.addWidget(title)
        head.addStretch()
        fold = QPushButton("접기  ›")
        fold.setObjectName("filesFold")
        fold.setToolTip("파일 패널 접기")
        fold.clicked.connect(lambda: self.toggled.emit(False))
        head.addWidget(fold)
        col.addLayout(head)

        self.model = QFileSystemModel(self)
        self.model.setFilter(QDir.AllEntries | QDir.NoDotAndDotDot)  # 숨김 파일(.git 등)은 빼고
        self.model.setReadOnly(True)
        self.view = QTreeView()
        self.view.setObjectName("fileTree")
        self.view.setModel(self.model)
        for column in (1, 2, 3):
            self.view.hideColumn(column)
        self.view.setHeaderHidden(True)
        self.view.setIndentation(14)
        self.view.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff)
        self.view.setTextElideMode(Qt.ElideMiddle)
        self.view.setEditTriggers(QTreeView.NoEditTriggers)
        self.view.setSortingEnabled(True)  # 폴더 먼저, 이름 순
        self.view.sortByColumn(0, Qt.AscendingOrder)
        self.marks = Marks(self.model, self.view)
        self.view.setItemDelegate(self.marks)
        self.view.doubleClicked.connect(self.open_file)
        self.view.setContextMenuPolicy(Qt.CustomContextMenu)
        self.view.customContextMenuRequested.connect(self.menu)
        col.addWidget(self.view, 1)
        self.missing = QLabel("폴더를 찾을 수 없어요.\n옮겼거나 지웠다면 새 대화에서 다시 골라 주세요.")
        self.missing.setObjectName("muted")
        self.missing.setWordWrap(True)
        self.missing.hide()
        col.addWidget(self.missing)
        self.reveal = QPushButton(opener())
        self.reveal.clicked.connect(self.open_folder)
        col.addWidget(self.reveal)
        legend = QLabel("두 번 누르면 파일이 열려요.\n'새로'·'고침'은 마지막 변경에서 바뀐 파일이에요.")
        legend.setObjectName("muted")
        legend.setWordWrap(True)
        col.addWidget(legend)
        outer.addWidget(self.body)
        self.expand(True)

    def expand(self, open_):
        self.body.setVisible(open_)
        self.rail.setVisible(not open_)
        self.setFixedWidth(WIDTH if open_ else RAIL)
        self.update_rail()

    def is_open(self):
        return self.body.isVisibleTo(self)

    def show_folder(self, folder, added=(), modified=()):
        """그 폴더를 보이고 마지막 변경을 표시한다. folder 가 None 이면 비운다."""
        self.folder = folder
        ok = bool(folder) and Path(folder).is_dir()
        self.view.setVisible(ok)
        self.reveal.setEnabled(ok)
        self.missing.setVisible(bool(folder) and not ok)
        self.marks.set(folder if ok else None, added, modified)
        self.changed = ok and bool(self.marks.files)
        if ok:
            root = self.model.setRootPath(folder)
            self.view.setRootIndex(root)
            for rel in self.marks.dirs:  # 바뀐 파일이 든 폴더는 펼쳐 둔다
                self.view.expand(self.model.index(str(Path(folder)/rel)))
        self.view.viewport().update()
        self.update_rail()

    def update_rail(self):
        self.rail.setText("‹\n파일\n•" if self.changed else "‹\n파일")
        self.rail.setProperty("changed", self.changed)
        self.rail.style().unpolish(self.rail)
        self.rail.style().polish(self.rail)

    def actions(self, index):
        """그 줄의 오른쪽 클릭 메뉴 항목 [(글자, 할 일)]."""
        items = [("열기", lambda: self.open_file(index))]
        kind = self.marks.kind(index)
        if kind in (NEW, MODIFIED):
            rel = Path(self.model.filePath(index)).relative_to(self.marks.root).as_posix()
            items.append(("이 파일만 되돌리기", lambda: self.revert_one.emit(rel)))
        return items

    def menu(self, point):
        index = self.view.indexAt(point)
        if not index.isValid():
            return
        menu = QMenu(self)
        for text, act in self.actions(index):
            menu.addAction(text, act)
        menu.exec(self.view.viewport().mapToGlobal(point))

    def open_file(self, index):
        open_path(self, self.model.filePath(index))  # 폴더(.app 제외)는 두 번 누르면 펼치기만

    def open_folder(self):
        if self.folder and Path(self.folder).is_dir():
            QDesktopServices.openUrl(QUrl.fromLocalFile(self.folder))
