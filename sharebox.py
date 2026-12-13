"""결과 공유 창(#31): 대화 폴더의 파일을 골라 zip 으로 저장한다. 화면 모듈(PySide6).

묶는 규칙(후보·비밀값·zip)은 share.py 에 있다.
"""
import threading
from pathlib import Path
from PySide6.QtCore import Qt, QUrl, Signal
from PySide6.QtGui import QDesktopServices
from PySide6.QtWidgets import (
    QFileDialog, QHBoxLayout, QLabel, QListWidget, QListWidgetItem, QPushButton, QVBoxLayout,
)
from fitbox import FitDialog
import share


class ShareBox(FitDialog):
    """파일 체크 목록 + 비밀값 경고 + html 미리보기 + zip 저장.

    목록은 작업 스레드에서 만들고(#41) loaded 로 받아 채운다. 그동안 저장 버튼은 꺼져 있다.
    """
    loaded = Signal(object)  # share.candidates 결과 (목록, 잘렸는지, 일부만 봤는지), 실패하면 OSError

    def __init__(self, parent, folder):
        super().__init__(parent)
        self.setObjectName("share")
        self.folder = Path(folder)
        self.saved = None  # 저장한 zip 경로
        self.setWindowTitle("결과 공유")
        self.setMinimumWidth(520)
        col = QVBoxLayout(self)
        col.setContentsMargins(20, 18, 20, 16)
        col.setSpacing(10)
        title = QLabel(f"'{self.folder.name or folder}' 에서 보낼 파일을 골라 주세요")
        title.setObjectName("shareTitle")
        col.addWidget(title)
        lead = QLabel("고른 파일만 zip 하나로 묶어요. 대화 기록과 앱 설정은 들어가지 않아요.")
        lead.setObjectName("muted")
        lead.setWordWrap(True)
        col.addWidget(lead)

        self.entries = []
        self.filled = False  # 목록을 다 채웠는지(QDialog.done 과 이름이 겹치지 않게)
        self.after = []  # 목록을 채운 뒤 부를 함수(when_loaded)
        self.list = QListWidget()
        self.list.setObjectName("shareList")
        self.list.setFixedHeight(3*30 + 10)
        col.addWidget(self.list)

        self.notes = QLabel("파일을 살펴보는 중이에요…")
        self.notes.setObjectName("muted")
        self.notes.setWordWrap(True)
        col.addWidget(self.notes)

        self.bar = bar = QHBoxLayout()
        self.page = None
        bar.addStretch()
        cancel = QPushButton("취소")
        cancel.clicked.connect(self.reject)
        bar.addWidget(cancel)
        self.save_button = QPushButton("zip 으로 저장")
        self.save_button.setObjectName("primary")
        self.save_button.setDefault(True)
        self.save_button.clicked.connect(self.save)
        bar.addWidget(self.save_button)
        col.addLayout(bar)
        self.list.itemChanged.connect(lambda _: self.update_button())
        self.update_button()
        self.loaded.connect(self.fill)

        def work():
            try:
                result = share.candidates(folder)
            except OSError as exc:  # 스레드에서 조용히 죽으면 창이 '살펴보는 중'에 머문다
                result = exc
            try:
                self.loaded.emit(result)
            except RuntimeError:
                pass  # 목록을 다 만들기 전에 창이 닫혔다
        threading.Thread(target=work, daemon=True).start()

    def fill(self, result):
        """작업 스레드가 만든 후보 목록으로 체크 목록·안내·미리보기 버튼을 채운다."""
        if isinstance(result, OSError):
            result = ([], False, False)
            failed = True
        else:
            failed = False
        self.entries, cut, partial = result
        self.list.blockSignals(True)  # 채우는 동안 체크 변경 신호마다 버튼을 다시 그리지 않는다
        for entry in self.entries:
            text = f"{entry.rel}   {share.size_text(entry.size)}"
            if entry.why == share.BY_CONTENT:
                text += "   안에 비밀값처럼 보이는 글이 있어요"
            elif entry.secret:
                text += "   비밀값이 들었을 수 있어요"
            item = QListWidgetItem(text)
            item.setData(Qt.UserRole, entry.rel)
            item.setFlags(Qt.ItemIsEnabled | Qt.ItemIsUserCheckable)
            item.setCheckState(Qt.Unchecked if entry.secret else Qt.Checked)
            if entry.secret:
                item.setToolTip("비밀번호·키가 들었을 수 있어 기본으로 뺐어요. 내용을 확인한 뒤에만 넣어 주세요.")
            self.list.addItem(item)
        self.list.blockSignals(False)
        self.list.setFixedHeight(min(max(len(self.entries), 3), 10) * 30 + 10)
        secrets = sum(e.secret for e in self.entries)
        notes = []
        if failed:
            notes.append("폴더를 읽지 못했어요. 폴더가 있는지, 열 수 있는지 확인해 주세요.")
        elif not self.entries:
            notes.append("보낼 파일이 없어요. 먼저 결과물을 만들어 주세요.")
        if secrets:
            notes.append(f"비밀값이 들었을 수 있는 파일 {secrets}개는 기본으로 뺐어요.")
        unseen = "큰 파일은 안에 비밀값이 있는지 확인하지 못했어요. 보내기 전에 한 번 살펴 주세요."
        if cut:
            notes.append(f"파일이 많아 앞의 {share.MAX_FILES}개만 보여요." + (" " + unseen if partial else ""))
        elif partial:
            notes.append("파일이 많아 " + unseen)
        self.notes.setText("\n".join(notes))
        self.notes.setVisible(bool(notes))
        pages = [e.rel for e in self.entries if Path(e.rel).suffix.lower() in (".html", ".htm")]
        self.page = next((p for p in pages if Path(p).name.lower() == "index.html"), pages[0] if pages else None)
        if self.page:
            look = QPushButton(f"{Path(self.page).name} 미리보기")
            look.setToolTip("기본 브라우저로 열어 보내기 전에 확인해요")
            look.clicked.connect(lambda: QDesktopServices.openUrl(QUrl.fromLocalFile(str(self.folder/self.page))))
            self.bar.insertWidget(0, look)
        self.filled = True
        self.update_button()
        for fn in self.after:
            fn()
        self.after.clear()

    def when_loaded(self, fn):
        """목록을 다 채운 뒤 fn 을 화면 스레드에서 부른다(이미 채웠으면 바로). 시험·시나리오가 쓴다.

        loaded 에 함수를 바로 잇지 않는다: QObject 가 아닌 함수는 보낸 작업 스레드에서 불려 화면을 만지게 된다.
        """
        if self.filled:
            fn()
        else:
            self.after.append(fn)

    def picked(self):
        return [self.list.item(i).data(Qt.UserRole) for i in range(self.list.count())
                if self.list.item(i).checkState() == Qt.Checked]

    def check(self, rel, on):
        for i in range(self.list.count()):
            if self.list.item(i).data(Qt.UserRole) == rel:
                self.list.item(i).setCheckState(Qt.Checked if on else Qt.Unchecked)

    def update_button(self):
        n = len(self.picked())
        self.save_button.setEnabled(bool(n))
        self.save_button.setText(f"파일 {n}개 zip 으로 저장" if n else "zip 으로 저장")

    def target(self):
        """저장할 곳을 묻는다. 기본은 폴더 옆 '<폴더 이름>-결과.zip'."""
        default = str(self.folder.parent/f"{self.folder.name}-결과.zip")
        path, _ = QFileDialog.getSaveFileName(self, "zip 저장", default, "ZIP (*.zip)")
        if path and not path.lower().endswith(".zip"):
            path += ".zip"
        return path

    def save(self):
        path = self.target()
        if not path:
            return
        try:
            count = share.make_zip(self.folder, self.picked(), path)
        except OSError as exc:
            self.notes.setText(f"저장하지 못했어요. ({exc.strerror or exc})")
            self.notes.setVisible(True)
            return
        self.saved = (path, count)
        self.accept()
