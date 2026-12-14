"""첨부 화면 부품(#24): 입력창(끌어다 놓기·붙여넣기), 보내기 전 첨부 줄, 대화 안 사진·파일, 크게 보기 창.

화면 모듈이다(PySide6). 파일 보관 규칙은 attach.py 에 있다.
"""
from pathlib import Path
from PySide6.QtCore import Qt, QSize, Signal
from PySide6.QtGui import QImage, QImageReader, QKeySequence, QPixmap, QShortcut
from PySide6.QtWidgets import (
    QDialog, QFrame, QHBoxLayout, QLabel, QPlainTextEdit, QPushButton, QSizePolicy, QVBoxLayout, QWidget,
)
import attach
import filepanel

THUMB = QSize(148, 104)  # 대화 안 사진
CHIP = QSize(56, 56)  # 보내기 전 첨부 줄


def picture(path, size, cover=False):
    """사진을 size 안에 맞춰 읽는다(큰 사진도 줄여서 읽어 빠르게). 못 읽으면 None."""
    reader = QImageReader(str(path))
    reader.setAutoTransform(True)
    full = reader.size()
    if full.isValid() and not full.isEmpty():
        mode = Qt.KeepAspectRatioByExpanding if cover else Qt.KeepAspectRatio
        reader.setScaledSize(full.scaled(size, mode))
    image = reader.read()
    if image.isNull():
        return None
    pixmap = QPixmap.fromImage(image)
    if cover and (pixmap.width() > size.width() or pixmap.height() > size.height()):
        x, y = (pixmap.width()-size.width())//2, (pixmap.height()-size.height())//2
        pixmap = pixmap.copy(x, y, min(size.width(), pixmap.width()), min(size.height(), pixmap.height()))
    return pixmap


def size_text(path):
    try:
        n = Path(path).stat().st_size
    except OSError:
        return "없음"
    return f"{n // 1024 // 1024}MB" if n >= 1024*1024 else f"{max(1, n // 1024)}KB"


class Entry(QPlainTextEdit):
    """입력창. 파일을 끌어다 놓거나 사진·파일을 붙여넣으면 글 대신 첨부로 받는다.
    Enter 는 보내기(send), Shift+Enter 는 줄바꿈(#95). 한글처럼 글자를 조합하는 중의 Enter 는 확정만 한다."""
    files = Signal(list)  # 파일 경로들
    image = Signal(QImage)  # 붙여넣은 사진(화면 캡처 등)
    send = Signal()

    def __init__(self, *args):
        super().__init__(*args)
        self.composing = False  # 입력기가 아직 확정하지 않은 글자(preedit)가 있는지

    def inputMethodEvent(self, event):
        self.composing = bool(event.preeditString())
        super().inputMethodEvent(event)

    def keyPressEvent(self, event):
        enter = event.key() in (Qt.Key_Return, Qt.Key_Enter)
        plain = not (event.modifiers() & ~Qt.KeypadModifier)  # 숫자판 Enter 도 그냥 Enter 로 본다
        if enter and plain:
            event.accept()
            if not self.composing:  # 조합 중이면 확정은 입력기에 맡기고 보내지도 줄을 바꾸지도 않는다
                self.send.emit()
            return
        if enter and event.modifiers() & Qt.ShiftModifier:
            self.insertPlainText("\n")  # Shift+Enter 가 줄 나눔(U+2028)으로 들어가지 않게 줄바꿈으로 넣는다
            event.accept()
            return
        super().keyPressEvent(event)

    def canInsertFromMimeData(self, source):
        return source.hasUrls() or source.hasImage() or super().canInsertFromMimeData(source)

    def insertFromMimeData(self, source):
        local = [u.toLocalFile() for u in source.urls() if u.isLocalFile()] if source.hasUrls() else []
        if local:
            self.files.emit(local)
        elif source.hasImage():
            self.image.emit(QImage(source.imageData()))
        else:
            super().insertFromMimeData(source)


class Clickable(QLabel):
    clicked = Signal()

    def __init__(self):
        super().__init__()
        self.setCursor(Qt.PointingHandCursor)

    def mouseReleaseEvent(self, event):
        if event.button() == Qt.LeftButton and self.rect().contains(event.position().toPoint()):
            self.clicked.emit()
        super().mouseReleaseEvent(event)


def thumb(path, viewer):
    """대화 안 사진 한 장. 누르면 창 안에서 크게 본다. 못 읽으면 파일 칩."""
    pixmap = picture(path, THUMB, cover=True)
    if pixmap is None:
        return chip(path)
    widget = Clickable()
    widget.setObjectName("thumb")
    widget.setPixmap(pixmap)
    widget.setFixedSize(pixmap.size())
    widget.setToolTip(Path(path).name+"\n누르면 크게 보여요")
    widget.setAccessibleName("사진 "+Path(path).name)
    widget.clicked.connect(lambda: viewer(path))
    return widget


def chip(path, remove=None):
    """파일 이름 칩. 누르면 기본 앱으로 연다(실행 파일은 먼저 물음). remove 가 있으면 ✕ 로 뺀다."""
    frame = QFrame()
    frame.setObjectName("fileChip")
    row = QHBoxLayout(frame)
    row.setContentsMargins(10, 6, 8 if remove else 10, 6)
    row.setSpacing(8)
    ext = QLabel((Path(path).suffix[1:] or "파일").upper()[:4])
    ext.setObjectName("ext")
    row.addWidget(ext)
    name = QPushButton(Path(path).name)
    name.setObjectName("chipName")
    name.setCursor(Qt.PointingHandCursor)
    name.setToolTip(str(path))
    name.clicked.connect(lambda: filepanel.open_path(frame, path))
    row.addWidget(name)
    size = QLabel(size_text(path))
    size.setObjectName("meta")
    row.addWidget(size)
    if remove:
        row.addWidget(close_button(remove, Path(path).name))
    frame.setSizePolicy(QSizePolicy.Maximum, QSizePolicy.Fixed)
    return frame


def close_button(remove, name):
    x = QPushButton("✕")
    x.setObjectName("remove")
    x.setCursor(Qt.PointingHandCursor)
    x.setToolTip("첨부에서 빼기")
    x.setAccessibleName(f"{name} 빼기")
    x.clicked.connect(remove)
    return x


class Tray(QWidget):
    """보내기 전 첨부 줄: 사진은 작은 미리보기, 다른 파일은 칩. ✕ 로 뺀다."""
    removed = Signal(str)

    def __init__(self):
        super().__init__()
        self.setObjectName("tray")
        self.row = QHBoxLayout(self)
        self.row.setContentsMargins(0, 0, 0, 0)
        self.row.setSpacing(8)
        self.paths = []
        self.hide()

    def show_files(self, paths):
        self.paths = list(paths)
        while self.row.count():
            item = self.row.takeAt(0)
            if item.widget():
                item.widget().deleteLater()
        for path in self.paths:
            self.row.addWidget(self._item(path))
        self.row.addStretch()
        self.setVisible(bool(self.paths))

    def _item(self, path):
        remove = lambda _=False, p=path: self.removed.emit(p)
        pixmap = picture(path, CHIP, cover=True) if attach.is_image(path) else None
        if pixmap is None:
            return chip(path, remove)
        holder = QLabel()
        holder.setObjectName("trayThumb")
        holder.setPixmap(pixmap)
        holder.setFixedSize(CHIP)
        holder.setToolTip(Path(path).name)
        x = close_button(remove, Path(path).name)
        x.setParent(holder)
        x.setFixedSize(20, 20)
        x.move(CHIP.width()-22, 2)
        return holder


class Viewer(QDialog):
    """사진 크게 보기. 창 안에서 띄우고 Esc·바깥 누르기·닫기로 닫는다."""

    def __init__(self, path, parent):
        super().__init__(parent)
        self.setObjectName("viewer")
        self.setWindowTitle(Path(path).name)
        self.setModal(True)
        col = QVBoxLayout(self)
        col.setContentsMargins(16, 16, 16, 12)
        col.setSpacing(10)
        area = parent.window().size()*0.85 if parent else QSize(900, 640)
        pixmap = picture(path, QSize(area.width()-32, area.height()-80))
        self.view = QLabel()
        self.view.setAlignment(Qt.AlignCenter)
        if pixmap is None:
            self.view.setText("사진을 열 수 없어요. 파일이 옮겨졌거나 지원하지 않는 형식이에요.")
        else:
            self.view.setPixmap(pixmap)
        col.addWidget(self.view, 1)
        bar = QHBoxLayout()
        name = QLabel(Path(path).name)
        name.setObjectName("meta")
        bar.addWidget(name)
        bar.addStretch()
        opener = QPushButton("기본 앱으로 열기")
        opener.clicked.connect(lambda: filepanel.open_path(self, path))
        bar.addWidget(opener)
        done = QPushButton("닫기")
        done.clicked.connect(self.accept)
        bar.addWidget(done)
        col.addLayout(bar)
        QShortcut(QKeySequence(Qt.Key_Space), self, activated=self.accept)
        self.view.mousePressEvent = lambda event: self.accept()
