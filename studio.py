import json
import os
import sys
import threading
from pathlib import Path
from html import escape
from PySide6.QtCore import Qt, Signal, QLockFile, QTimer
from PySide6.QtGui import QKeySequence, QShortcut, QTextCursor
from PySide6.QtWidgets import (
    QApplication, QWidget, QHBoxLayout, QVBoxLayout, QLabel, QPushButton,
    QComboBox, QListWidget, QTextEdit, QPlainTextEdit, QFrame, QMessageBox,
    QFileDialog, QStackedWidget, QInputDialog, QLineEdit
)
import engine as ai


APP = "Moru"


def database(base=None):
    """기록 파일 경로. 예전 이름(MoruStudio) 폴더만 있으면 새 폴더(Moru)로 옮긴다."""
    if base is None:
        base = (Path.home()/"Library/Application Support" if sys.platform == "darwin"
                else Path(os.getenv("LOCALAPPDATA", Path.home())))
    new, old = base/"Moru", base/"MoruStudio"
    if old.is_dir() and not new.exists():
        try:
            old.rename(new)
        except OSError:
            return old/"sessions.json"
    return new/"sessions.json"


STYLE = """
QWidget {background:white;color:#212524;font-size:13px}
#side,#side QLabel,QListWidget {background:#f5f6f6}
#brand {font-weight:700;font-size:19px;letter-spacing:-1px}
#hero {font-weight:700;font-size:25px;letter-spacing:-1px}
#muted {color:#676f6e;font-size:12px}
#title {font-size:15px;font-weight:600}
QPushButton,QComboBox,QLineEdit {background:white;border:1px solid #e1e5e3;border-radius:7px;padding:7px 10px}
QComboBox {padding-right:18px}

QPushButton:hover,QComboBox:hover {background:#eef1f0}
QPushButton:disabled {color:#a8afad}
#send {background:#156553;color:white;border:0;font-weight:600;padding:9px 17px}
#send:hover {background:#114d40}
#send:disabled {background:#9cafaa}
#flat {background:transparent;border:none;text-align:left;color:#4b5351}
#flat:hover {background:#e9eeec}
QListWidget,QTextEdit,QPlainTextEdit {border:none;outline:none}
QListWidget::item {padding:9px 7px;border-radius:6px}
QListWidget::item:selected {background:#e1e8e5;color:#124e42}
#composer {border:1px solid #d8dfdc;border-radius:14px;background:white}
#progress {color:#156553;font-weight:600}
QPlainTextEdit,QTextEdit {font-size:14px;selection-background-color:#b6dfd3;selection-color:black}
"""


def box(parent, horizontal=False, margin=0, gap=8):
    layout = (QHBoxLayout if horizontal else QVBoxLayout)(parent)
    layout.setContentsMargins(*([margin]*4))
    layout.setSpacing(gap)
    return layout


def label(layout, text, name="muted"):
    widget = QLabel(text)
    widget.setTextFormat(Qt.PlainText)
    widget.setObjectName(name)
    layout.addWidget(widget)
    return widget


def button(layout, text, callback, name=""):
    widget = QPushButton(text)
    widget.setObjectName(name)
    widget.setCursor(Qt.PointingHandCursor)
    widget.clicked.connect(lambda: callback())
    layout.addWidget(widget)
    return widget


def choice(layout, names, hint):
    widget = QComboBox()
    widget.addItems(names)
    widget.setToolTip(hint)
    widget.setAccessibleName(hint)
    layout.addWidget(widget)
    return widget


class Studio(QWidget):
    event = Signal(object)

    def __init__(self, db):
        super().__init__()
        self.db = db
        self.sessions = json.loads(db.read_text(encoding="utf8")) if db.exists() else []
        self.busy = False
        self.active = None
        self.setWindowTitle(APP)
        self.resize(1050, 704)
        self.setMinimumSize(890, 570)
        self.setStyleSheet(STYLE)
        row = box(self, True, gap=0)
        rail = QFrame()
        rail.setObjectName("side")
        rail.setFixedWidth(209)
        row.addWidget(rail)
        left = box(rail, margin=14, gap=12)
        label(left, "  "+APP, "brand")
        self.new = button(left, "＋   새 대화", self.choose)
        self.search = QLineEdit()
        self.search.setPlaceholderText("대화 검색")
        left.addWidget(self.search)
        label(left, "  최근 대화")
        self.list = QListWidget()
        left.addWidget(self.list, 1)
        self.search.textChanged.connect(self.filter)
        self.list.currentRowChanged.connect(self.select)
        button(left, "대화 이름 변경", self.rename, "flat")
        button(left, "자동 작업 안내", self.guide, "flat")
        body = QWidget()
        row.addWidget(body, 1)
        main = box(body, margin=22, gap=12)
        top = box(None, True)
        main.addLayout(top)
        self.folder = button(top, "폴더 선택  +", self.choose)
        top.addStretch()
        button(top, "답변 복사", self.copy, "flat")
        button(top, "내보내기", self.export)
        self.pages = QStackedWidget()
        main.addWidget(self.pages, 1)
        intro = QWidget()
        center = box(intro, gap=13)
        center.addStretch()
        label(center, "무엇을 만들어 볼까요?", "hero").setAlignment(Qt.AlignCenter)
        label(center, "아이디어를 편하게 적어 주세요. 필요한 도구부터 함께 고를게요.").setAlignment(Qt.AlignCenter)
        center.addSpacing(10)
        picks = box(None, True)
        center.addLayout(picks)
        picks.addStretch()
        for title, text in [
            ("웹사이트 만들기", "작은 카페의 메뉴와 위치를 보여주는 웹사이트를 만들고 싶어. "),
            ("반복 업무 줄이기", "매주 반복하는 업무를 자동화하고 싶어. 어떤 정보가 필요해?"),
            ("기존 작업 이해하기", "이 폴더에 있는 파일들이 어떤 역할을 하는지 쉽게 설명해 줘.")]:
            button(picks, title, lambda t=text: self.suggest(t))
        picks.addStretch()
        center.addStretch()
        self.pages.addWidget(intro)
        self.log = QTextEdit()
        self.log.setReadOnly(True)
        self.pages.addWidget(self.log)
        self.progress = label(main, "파일을 바꾸기 전에 먼저 물어볼게요.", "progress")
        frame = QFrame()
        frame.setObjectName("composer")
        main.addWidget(frame)
        compose = box(frame, margin=11)
        self.entry = QPlainTextEdit()
        self.entry.setFixedHeight(63)
        self.entry.setPlaceholderText("하고 싶은 일을 적어 주세요…")
        compose.addWidget(self.entry)
        bar = box(None, True, gap=5)
        compose.addLayout(bar)

        self.provider = choice(bar, ["Claude Code", "Codex"], "AI 서비스")
        self.model = choice(bar, [], "AI 모델")
        self.model.setSizeAdjustPolicy(QComboBox.AdjustToMinimumContentsLengthWithIcon)
        self.model.setMinimumContentsLength(10)
        self.effort = choice(bar, list(ai.EFFORT), "생각할 시간")
        bar.addStretch()
        self.send = button(bar, "보내기 ↑", self.submit, "send")
        QShortcut(QKeySequence("Ctrl+Return"), self, activated=self.submit)
        self.note = label(main, "선택한 AI에 대화와 관련 파일이 전달될 수 있습니다. 기록은 이 기기에 저장됩니다.")
        self.timer = QTimer(self)
        self.timer.setSingleShot(True)
        self.timer.timeout.connect(self.save)
        self.entry.textChanged.connect(self.draft)
        self.stop_button = button(bar, "중지", self.cancel)
        self.stop_button.hide()
        self.provider.currentIndexChanged.connect(self.models)
        self.models()
        self.event.connect(self.receive)
        self.refresh(0)

    def models(self):
        self.model.clear()
        self.model.addItems(["기본 모델"] + (ai.models() if self.provider.currentIndex() else ["sonnet","opus","haiku"]))

        self.describe()

    def describe(self):
        exe = "codex" if self.provider.currentIndex() else "claude"
        self.progress.setText("파일을 바꾸기 전에 먼저 물어볼게요." if ai.executable(exe) else
                              self.provider.currentText()+" 실행 파일을 찾지 못했어요. 설치 후 앱을 다시 열거나 다른 AI를 선택하세요.")

    def draft(self):
        if self.active:
            self.active["draft"] = self.entry.toPlainText()
            self.timer.start(500)

    def cancel(self):
        self.stop.cancel()
        self.stop_button.setEnabled(False)
        self.progress.setText("중지 요청됨  ·  시작한 변경은 검토 후 종료합니다.")

    def suggest(self, text):
        if not self.entry.toPlainText().strip():
            self.entry.setPlainText(text)
            self.entry.moveCursor(QTextCursor.End)
        self.entry.setFocus()

    def filter(self, query):
        for i, s in enumerate(self.sessions):
            self.list.setRowHidden(i, query.casefold() not in (s["title"]+" "+s["folder"]).casefold())

    def refresh(self, index):
        self.search.clear()
        self.list.blockSignals(True)
        self.list.clear()
        for i,s in enumerate(self.sessions):
            self.list.addItem(s["title"])
            self.list.item(i).setToolTip(s["folder"])
        self.list.blockSignals(False)
        self.list.setCurrentRow(index)

    def save(self):
        temp = self.db.with_suffix(".tmp")
        try:
            temp.write_text(json.dumps(self.sessions, ensure_ascii=False), encoding="utf8")
            temp.replace(self.db)
            return True
        except OSError as exc:
            QMessageBox.warning(self, "기록 저장 실패", str(exc))
            return False

    def choose(self):
        path = QFileDialog.getExistingDirectory(self, "작업할 폴더 선택")
        if path:
            self.sessions.insert(0, dict(folder=path, title="새 대화", messages=[], count=0))
            self.save()
            self.refresh(0)

    def rename(self):
        if self.active and not self.busy:
            name, ok = QInputDialog.getText(self, "대화 이름", "이름", text=self.active["title"])
            if ok and name.strip():
                self.active["title"] = name.strip()
                self.save()
                self.refresh(self.list.currentRow())

    def select(self, i):
        if i < 0:
            return
        initial = self.entry.toPlainText() if not self.active else ""
        self.active = self.sessions[i]
        self.entry.setPlainText(self.active.get("draft", initial))
        path = self.active["folder"]
        self.folder.setText((Path(path).name or path)[:32]+"  ▾")
        self.folder.setToolTip(path+"\n다른 폴더로 새 대화 시작")
        self.log.clear()
        for msg in self.active["messages"]:
            self.display(*msg)
        self.pages.setCurrentIndex(int(bool(self.active["messages"])))

        self.describe()

    def display(self, title, body):
        self.pages.setCurrentIndex(1)
        self.log.append('<p style="color:#176750;font-weight:600">'+escape(title)+'</p><p>'+
                        escape(body).replace("\n","<br>")+'</p><br>')
        self.log.moveCursor(QTextCursor.End)

    def guide(self):
        QMessageBox.information(self, "자동 작업", "같은 폴더에서 개발 요청 3회마다 유지보수가 추가됩니다.\n\n"+
                                "\n\n".join(k+"\n"+v for k,v in ai.ROLES.items()))

    def copy(self):
        if self.active and self.active["messages"]:
            QApplication.clipboard().setText(self.active["messages"][-1][1])
            if not self.busy:
                self.progress.setText("마지막 메시지를 복사했습니다. 공유 전에 개인정보를 확인하세요.")

    def export(self):
        if not self.active or not self.active["messages"]:
            return
        path, _ = QFileDialog.getSaveFileName(self, "대화 전체 저장 · 공유 전 개인정보 확인", APP+" 대화.txt", "Text (*.txt)")
        if path:
            try:
                Path(path).write_text("\n\n".join(a+"\n"+b for a,b in self.active["messages"]),encoding="utf8")
            except OSError as exc:
                QMessageBox.warning(self, "저장 실패", str(exc))

    def controls(self, busy):
        self.busy = busy
        self.send.setVisible(not busy)
        self.stop_button.setVisible(busy)
        self.stop_button.setEnabled(busy)
        for w in (self.list,self.new,self.folder,self.provider,self.model,self.effort,self.send,self.search):
            w.setEnabled(not busy)

    def submit(self):
        text = self.entry.toPlainText().strip()
        if not text or self.busy:
            return
        if not self.active:
            self.choose()
            if not self.active:
                return
        session = self.active
        folder = session["folder"]
        if not Path(folder).is_dir():
            QMessageBox.warning(self,"폴더 없음","새 대화에서 폴더를 다시 선택하세요.")
            return
        n = 1 + sum(s["count"] for s in self.sessions if s["folder"] == folder)
        self.stop = ai.Stop()
        self.decision = threading.Event()
        self.approved = False
        self.declined = False
        messages = session["messages"]
        if not messages:
            session["title"] = text.splitlines()[0][:32]
            self.list.currentItem().setText(session["title"])
        context = "이전 기록\n"+"\n".join(a+" "+b for a,b in messages)[-10000:]+"\n현재 요청\n"+text
        title = "나   ·   "+"   /   ".join(w.currentText() for w in (self.provider,self.model,self.effort))
        messages.append([title,text])
        self.display(title,text)
        if not self.save():
            return
        self.entry.clear()
        self.controls(True)
        args = (folder, self.model.currentText() if self.model.currentIndex() else "",
                self.effort.currentText(), context, n, lambda *m:self.event.emit(m),
                ai.invoke if self.provider.currentIndex() else ai.claude)

        def confirm(proposal):
            self.event.emit(("confirm",proposal,n))
            self.decision.wait()
            return self.approved

        def work():
            try:
                ok = ai.request(*args,self.stop,confirm)
            except Exception as exc:
                self.event.emit(("오류",str(exc)))
                ok = False
            self.event.emit((None,ok))
        threading.Thread(target=work,daemon=True).start()

    def receive(self, msg):
        if msg[0] == "confirm":
            try:
                ask = QMessageBox(self)
                ask.setWindowTitle("파일 변경 확인")
                ask.setTextFormat(Qt.PlainText)
                ask.setText(self.active["folder"]+"\n"+" → ".join(ai.plan(msg[2]))+
                            "\n\n"+msg[1][:450]+"\n\nAI를 여러 번 호출합니다. 중요한 파일은 먼저 백업하세요.")
                yes = ask.addButton("변경 시작", QMessageBox.AcceptRole)
                no = ask.addButton("그대로 두기", QMessageBox.RejectRole)
                ask.setDefaultButton(no)
                if not self.stop.stopped.is_set():
                    ask.exec()
                if ask.clickedButton() == yes:
                    self.active["count"] += 1
                    self.approved = self.save()
                self.declined = not self.approved
            finally:
                self.decision.set()
        elif msg[0] is None:
            self.controls(False)
            self.progress.setText("응답 완료  ·  결과를 확인하세요." if msg[1] else "일부 단계 실패  ·  변경 내용을 확인하세요.")
            if self.stop.stopped.is_set():
                self.progress.setText("중지됨  ·  이미 변경된 파일은 자동으로 복구되지 않습니다.")
            elif self.declined:
                self.progress.setText("변경하지 않았어요.")
        elif len(msg)==1 and not msg[0].startswith("변경"):
            if ai.CHECK+" 진행 중" in msg[0]:
                self.stop_button.setEnabled(False)
            stage = self.progress.text().split("  ·  ")[0]
            self.progress.setText(msg[0] if "진행 중" in msg[0] else stage+"  ·  "+msg[0][:45])
        else:
            pair = msg if len(msg)==2 else ("파일",msg[0])
            self.active["messages"].append(pair)
            self.display(*pair)
            self.save()

    def closeEvent(self,event):
        if self.timer.isActive():
            self.save()
        if self.busy:
            event.ignore()
            QMessageBox.information(self,"작업 중","응답이 끝난 뒤 닫아 주세요.")


def main():
    app = QApplication(sys.argv)
    app.setStyle("Fusion")
    if "--smoke" in sys.argv:
        from tempfile import TemporaryDirectory
        with TemporaryDirectory() as tmp:
            window = Studio(Path(tmp)/"test.json")
            window.grab()
            return 0
    db = database()
    db.parent.mkdir(parents=True, exist_ok=True)
    lock = QLockFile(str(db)+".lock")
    if not lock.tryLock():
        QMessageBox.warning(None,APP,"이미 실행 중이거나 기록 폴더를 열 수 없습니다.")
        return 1
    window = Studio(db)
    window.show()
    return app.exec()
