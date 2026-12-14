import html
import os
import sys
import threading
import time
from pathlib import Path
from PySide6.QtCore import Qt, Signal, QLockFile, QTimer, QUrl
from PySide6.QtGui import QColor, QDesktopServices, QGuiApplication, QPalette, QFont, QIcon, QKeySequence, QShortcut, QTextCursor
from PySide6.QtWidgets import (
    QApplication, QWidget, QHBoxLayout, QVBoxLayout, QLabel, QPushButton,
    QComboBox, QTreeWidget, QTreeWidgetItem, QHeaderView, QPlainTextEdit, QFrame, QMessageBox, QScrollArea,
    QFileDialog, QStackedWidget, QInputDialog, QLineEdit, QSizePolicy
)
import engine as ai
import attach
import attachui
import snapshot
import update
import version
from filepanel import FilePanel, RevertBox, opener
from sharebox import ShareBox
from connectbox import ConnectBox
from settingsbox import SettingsBox
from extbox import ExtBox
import extensions
import connections
import memory
import theme
from store import Prefs, Store

APP = "Moru"
READY = "파일을 바꾸기 전에 먼저 물어볼게요."
REMEMBERED = "기억했어요: "  # 기억 안내 줄의 머리. 이 줄은 다음 요청의 이전 기록에 넣지 않는다(#46)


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


def box(parent, horizontal=False, margin=0, gap=8):
    layout = (QHBoxLayout if horizontal else QVBoxLayout)(parent)
    layout.setContentsMargins(*([margin]*4))
    layout.setSpacing(gap)
    return layout


def label(layout, text, name="muted"):
    widget = QLabel(text)
    widget.setTextFormat(Qt.PlainText)
    widget.setObjectName(name)
    if layout is not None:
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
    widget.setCursor(Qt.PointingHandCursor)
    rounded_popup(widget)
    layout.addWidget(widget)
    return widget


def rounded_popup(combo):
    """펼침 목록 창은 네모인데 테마는 안쪽 목록만 둥글게 그린다. 창 바탕을 투명·테두리 없음으로 두어
    모서리 밖 네모와 창 테두리가 비치지 않게 한다(#86)."""
    pop = combo.view().window()
    pop.setWindowFlags(pop.windowFlags() | Qt.FramelessWindowHint | Qt.NoDropShadowWindowHint)
    pop.setAttribute(Qt.WA_TranslucentBackground)
    pop.setObjectName("popup")


# "일하는 순서" 창(#88): AI 에게 주는 지시문(engine.ROLES)이 아니라 사람이 알아야 할 순서만 쉬운 말로
WORKFLOW = (
    "1. 먼저 읽고 답해요\n"
    "질문이면 폴더를 읽기만 하고 답해요. 파일은 바꾸지 않아요.\n\n"
    "2. 바꿀 일이 있으면 먼저 물어봐요\n"
    "무엇을 어떻게 바꿀지 먼저 보여 드려요.\n[변경 시작]을 누르셔야 바꾸기 시작해요.\n\n"
    "3. 바꾸기 전에 사본을 남겨요\n"
    "마음에 안 들면 [변경 되돌리기]로 원래대로 돌릴 수 있어요.\n\n"
    "4. 설계하고, 만들고, 안전한지 살펴봐요\n"
    "같은 폴더에서 세 번 바꿀 때마다 한 번은 코드도 정리해요."
)
# 폴더를 고르지 않고 보냈을 때 먼저 보이는 안내(#88): 설명 없이 폴더 선택 창만 뜨면 파일 첨부로 보였다
WHERE_TITLE = "어느 폴더에서 일할까요?"
WHERE_TEXT = ("Moru 는 고른 폴더 안의 파일을 읽어요.\n허락하시면 그 폴더 안에서만 파일을 만들거나 고쳐요.\n"
              "작업할 폴더를 고르거나, 새 폴더를 만들어 바로 시작하세요.")


def work_home():
    """[새 폴더 만들기]로 만든 폴더가 모이는 곳."""
    return Path.home()/"Documents"/"Moru"


def folder_name(text):
    """보낸 글의 첫 줄로 새 폴더 이름을 짓는다. 폴더 이름에 못 쓰는 글자는 뺀다."""
    first = (text.strip().splitlines() or [""])[0]
    name = "".join(c for c in first if c.isprintable() and c not in '/\\:*?"<>|')[:24].strip(" .")
    return name or "새 작업"


def fresh_folder(root, text):
    """root 아래에 겹치지 않는 새 폴더를 만들어 돌려준다(같은 이름이 있으면 뒤에 2, 3 …)."""
    base = folder_name(text)
    for n in range(1, 1000):
        path = root/(base if n == 1 else f"{base} {n}")
        try:
            path.mkdir(parents=True)
            return path
        except FileExistsError:
            continue
    raise FileExistsError(str(root/base))


def plain_box(parent, title, paragraphs, icon=QMessageBox.Information):
    """쉬운 안내 창: 단락마다 첫 줄을 굵게, 한 줄에 읽을 만한 폭으로(#88)."""
    box = QMessageBox(icon, title, "", QMessageBox.NoButton, parent)
    box.setTextFormat(Qt.RichText)
    box.setText("<br><br>".join("<b>"+html.escape(p.split("\n", 1)[0])+"</b>"
                                +("<br>"+html.escape(p.split("\n", 1)[1]).replace("\n", "<br>") if "\n" in p else "")
                                for p in paragraphs))
    box.setStyleSheet("QLabel#qt_msgbox_label {min-width: 380px}")
    return box


def where_box(parent):
    """폴더 안내 창과 버튼(고르기·새 폴더·취소)을 만든다. 시험이 열지 않고도 글과 버튼을 볼 수 있게 따로 둔다."""
    box = plain_box(parent, WHERE_TITLE, [WHERE_TITLE+"\n"+WHERE_TEXT], QMessageBox.Question)
    buttons = {"pick": box.addButton("폴더 고르기", QMessageBox.AcceptRole),
               "new": box.addButton("새 폴더 만들기", QMessageBox.ActionRole),
               None: box.addButton("취소", QMessageBox.RejectRole)}
    box.setDefaultButton(buttons["pick"])
    box.setEscapeButton(buttons[None])
    return box, buttons


def logo(size):
    widget = QLabel()
    widget.setPixmap(QIcon(str(theme.asset("moru.png"))).pixmap(size, size))
    widget.setFixedSize(size, size)
    return widget


def restyle(widget, **props):
    """동적 속성을 바꾼 뒤 스타일시트를 다시 적용한다."""
    for key, value in props.items():
        widget.setProperty(key, value)
    widget.style().unpolish(widget)
    widget.style().polish(widget)


def text_block(text, name="body"):
    widget = label(None, text, name)
    widget.setWordWrap(True)
    widget.setTextInteractionFlags(Qt.TextSelectableByMouse)
    widget.setSizePolicy(QSizePolicy.Preferred, QSizePolicy.Minimum)
    return widget


class Thread(QScrollArea):
    """대화 한 개의 메시지 목록. 내 요청은 오른쪽 말풍선, AI 단계 보고는 카드로 보인다."""
    REPORTS = {ai.DESIGN, ai.BUILD, ai.CARE, ai.CHECK, "변경 요약", "되돌리기"}
    ERRORS = {"오류", "요청 확인 실패"}

    def __init__(self, viewer=None):
        super().__init__()
        self.viewer = viewer or (lambda path: None)  # 사진을 누르면 크게 보기
        self.setWidgetResizable(True)
        self.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff)
        inner = QWidget()
        inner.setObjectName("thread")
        self.column = box(inner, margin=4, gap=18)
        self.column.addStretch()
        self.setWidget(inner)

    def clear(self):
        while self.column.count() > 1:
            item = self.column.takeAt(0)
            if item.widget():
                item.widget().deleteLater()

    def add(self, title, body, files=()):
        if title.startswith("나"):
            widget = self._mine(title, body, files)
        elif title in self.REPORTS or title in self.ERRORS or title == "변경 계획":
            widget = self._report(title, body, files)
        else:
            widget = self._plain(title, body)
        self.column.insertWidget(self.column.count()-1, widget)
        QTimer.singleShot(0, lambda: self.verticalScrollBar().setValue(self.verticalScrollBar().maximum()))

    def _attached(self, rows, files, right):
        """사진은 바로 보이게, 다른 파일은 칩으로. 지워진 파일은 건너뛴다."""
        files = [f for f in files if Path(f).exists()]
        pictures = [f for f in files if attach.is_image(f)]
        others = [f for f in files if not attach.is_image(f)]
        for group in (pictures, others):
            if not group:
                continue
            line = box(None, True, gap=6)
            rows.addLayout(line)
            if right:
                line.addStretch(1)
            for path in group:
                line.addWidget(attachui.thumb(path, self.viewer) if group is pictures else attachui.chip(path))
            if not right:
                line.addStretch(1)

    def _mine(self, title, body, files=()):
        holder = QWidget()
        rows = box(holder, gap=4)
        self._attached(rows, files, right=True)
        line = box(None, True)
        rows.addLayout(line)
        line.addStretch(1)
        bubble = QFrame()
        bubble.setObjectName("bubble")
        bubble.setMaximumWidth(560)
        inside = box(bubble, margin=0)
        inside.setContentsMargins(14, 10, 14, 10)
        inside.addWidget(text_block(body))
        line.addWidget(bubble, 3)
        setting = title.split("·", 1)[-1].strip().replace("   /   ", ", ")
        if files:
            setting += f" (첨부 {len(files)}개)"
        meta = label(rows, setting, "meta")
        meta.setAlignment(Qt.AlignRight)
        return holder

    def _report(self, title, body, files=()):
        card = QFrame()
        card.setObjectName("report")
        card.setProperty("kind", "plan" if title == "변경 계획" else "error" if title in self.ERRORS else "")
        inside = box(card, gap=6)
        inside.setContentsMargins(16, 12, 16, 14)
        label(inside, title, "role")
        inside.addWidget(text_block(body))
        pages = [f for f in files if attach.is_page(f) and Path(f).exists()]
        self._attached(inside, [f for f in files if attach.is_image(f)], right=False)
        if pages:
            line = box(None, True, gap=6)
            inside.addLayout(line)
            for page in pages:
                link = QPushButton(f"{Path(page).name} 브라우저에서 보기")
                link.setCursor(Qt.PointingHandCursor)
                link.setToolTip(page)
                link.clicked.connect(lambda _=False, p=page: QDesktopServices.openUrl(QUrl.fromLocalFile(p)))
                line.addWidget(link)
            line.addStretch(1)
        return card

    def _plain(self, title, body):
        holder = QWidget()
        rows = box(holder, gap=6)
        if title != ai.CHAT:
            label(rows, title, "role")
        rows.addWidget(text_block(body))
        return holder


class Studio(QWidget):
    event = Signal(object)

    def __init__(self, db):
        super().__init__()
        self.store = Store(db)
        self.ext_home = Path.home()  # 스킬·에이전트를 찾을 홈(시험은 바꿔 끼운다)
        self.ext_box = None  # 열려 있는 스킬·에이전트 창
        self.prefs = Prefs(Path(db).parent/"ui.json")  # 화면 설정(접은 묶음 등). 기록과 따로
        self.snapshots = Path(db).parent/"snapshots"  # 변경 전 사본(사용자 폴더 밖)
        self.attachments = Path(db).parent/"attachments"  # 보낸 첨부의 사본(사용자 폴더 밖)
        self.links = connections.Book(Path(db).parent/"connections.json")  # 도구 연결(MCP, #44)
        self.settings_box = None
        self.memory = memory.Book(Path(db).parent/"memory.json")  # 쓸수록 맞춰지는 기억(#46), 모든 폴더 공통
        self.attaching = {}  # id(대화) 또는 None(대화 전) → 보내기 전 첨부 경로들
        self.pending = None  # 이번 요청에서 만든 사본. 승인되면 대화에 기억한다
        self.approved = False
        self.sessions = self.store.sessions
        # 기록을 다 읽었을 때만 정리한다. 깨진 기록을 보관하고 빈 목록으로 시작했다면 그 기록이 쓰던
        # 사본·첨부를 지우면 나중에 기록을 되살려도 사진이 사라진다
        tidy = not self.store.broken
        try:  # 지난번에 꺼지면서 남은, 어느 대화도 기억하지 않는 사본을 지운다
            if tidy:
                snapshot.prune(self.snapshots, [s["snapshot"]["place"] for s in self.sessions
                                            if isinstance(s.get("snapshot"), dict)
                                            and isinstance(s["snapshot"].get("place"), str)])
        except OSError:
            pass
        # 어느 대화도 쓰지 않는 첨부(보내지 않은 붙여넣기 등)를 지운다
        if tidy:
            attach.prune(self.attachments, [f for s in self.sessions for m in s["messages"] if len(m) > 2 for f in m[2]]
                         + [f for s in self.sessions for f in self.strings(s.get("attaching"))]
                         + self.strings(self.prefs.data.get("attaching")))
        # 대화가 없을 때 붙여 둔 첨부(#35). 없어진 파일은 뺀다
        loose = [f for f in self.strings(self.prefs.data.get("attaching")) if Path(f).is_file()]
        if loose:
            self.attaching[None] = loose
        self.notice = "\n".join(n for n in (self.store.notice, self.memory.notice) if n)
        self.busy = False
        self.active = None
        self.ready = None  # 지금 서비스의 engine.Readiness. 확인 전이면 None(보내기 허용)
        self.setWindowTitle(APP)
        self.resize(1280, 760)  # 파일 패널까지 펼쳐지는 크기(FILES_AT)
        self.setMinimumSize(890, 570)
        self.built = False
        mode = self.prefs.data.get("theme")
        self.theme_mode = mode if mode in theme.MODES else "system"
        self.apply_theme()
        QGuiApplication.styleHints().colorSchemeChanged.connect(self.system_scheme)
        row = box(self, True, gap=0)
        row.addWidget(self._sidebar())
        row.addWidget(self._main(), 1)
        self.built = True
        self.files = FilePanel()
        self.files_choice = None  # 사용자가 직접 접거나 편 상태. None 이면 창 폭으로 정한다
        self.files.toggled.connect(self.toggle_files)
        self.files.revert_one.connect(lambda rel: self.revert({rel}))
        row.addWidget(self.files)
        self.timer = QTimer(self)
        self.timer.setSingleShot(True)
        self.timer.timeout.connect(self.save)
        self.entry.textChanged.connect(self.draft)
        # 뒤에서 오는 결과(상태 확인 등)를 받기 전에 먼저 연결한다
        self.event.connect(self.receive)
        self.provider.currentIndexChanged.connect(self.models)
        self.models()
        self.refresh(0)
        if not self.active:
            self.tray.show_files(self.attaching.get(None, []))
        self.entry.setFocus()  # 켜자마자 입력할 수 있게. 첫 단추에 포커스 테두리가 뜨지 않게(#58)

    def _sidebar(self):
        rail = QFrame()
        rail.setObjectName("side")
        rail.setFixedWidth(236)
        left = box(rail, gap=10)
        left.setContentsMargins(14, 18, 14, 14)
        brand = box(None, True, gap=8)
        brand.setContentsMargins(6, 0, 0, 6)
        left.addLayout(brand)
        brand.addWidget(logo(24))
        label(brand, APP, "brand")
        brand.addStretch()
        self.new = button(left, "+   새 대화", self.choose)
        self.new.setToolTip("작업할 폴더를 골라 새 대화를 시작해요")
        self.search = QLineEdit()
        self.search.setPlaceholderText("대화 검색")
        self.search.setClearButtonEnabled(True)
        left.addWidget(self.search)
        left.addSpacing(6)
        label(left, "폴더별 대화", "section")
        # 폴더 묶음(머리) 아래 대화. 열: 이름 | 대화 수 | 이 폴더로 새 대화(＋)
        self.chats = QTreeWidget()
        self.chats.setObjectName("chats")
        self.chats.setColumnCount(3)
        self.chats.setHeaderHidden(True)
        self.chats.setRootIsDecorated(False)
        self.chats.setIndentation(0)
        self.chats.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff)
        self.chats.setTextElideMode(Qt.ElideRight)
        head = self.chats.header()
        head.setStretchLastSection(False)
        head.setSectionResizeMode(0, QHeaderView.Stretch)
        for col in (1, 2):
            head.setSectionResizeMode(col, QHeaderView.ResizeToContents)
        # 접은 묶음(폴더 경로). 다시 그려도, 앱을 다시 켜도 유지한다(#33)
        self.collapsed = set(self.strings(self.prefs.data.get("collapsed")))
        left.addWidget(self.chats, 1)
        self.search.textChanged.connect(self.filter)
        self.chats.currentItemChanged.connect(self.picked)
        self.chats.itemClicked.connect(self.group_clicked)
        # 마우스든 키보드(←·→)든 접고 펴면 표시와 기억을 맞춘다
        self.chats.itemExpanded.connect(lambda item: self.folded(item, True))
        self.chats.itemCollapsed.connect(lambda item: self.folded(item, False))
        self.links_button = button(left, "도구 연결", self.open_links, "ghost")
        self.links_button.setToolTip("노션·구글 드라이브 같은 서비스를 AI 가 쓸 수 있게 이어요")
        self.ext_button = button(left, "스킬·에이전트", self.open_ext, "ghost")
        self.ext_button.setToolTip("깔아 둔 스킬·에이전트를 점검하고, 새로 만들 때 무엇으로 만들지 추천받아요")
        button(left, "대화 이름 변경", self.rename, "ghost")
        button(left, "일하는 순서", self.guide, "ghost")
        ver = label(None, f"{APP} {version.VERSION}", "version")
        ver.setToolTip("지금 쓰는 Moru 버전이에요")
        bottom = QHBoxLayout()
        bottom.setContentsMargins(0, 0, 0, 0)
        bottom.addWidget(ver, 1)
        self.settings_button = button(bottom, "설정", self.open_settings, "ghost")
        self.settings_button.setToolTip("화면 테마와 Moru 가 기억하는 것을 보고 바꿔요")
        left.addLayout(bottom)
        self.update_link = QPushButton()
        self.update_link.setObjectName("updateLink")
        self.update_link.setCursor(Qt.PointingHandCursor)
        self.update_link.setToolTip("브라우저에서 새 설치 파일을 받아요. 받은 뒤 지금 Moru 를 끄고 새로 설치해 주세요")
        self.update_link.clicked.connect(lambda: QDesktopServices.openUrl(QUrl(self.update_url)))
        self.update_link.hide()
        self.update_url = ""
        left.addWidget(self.update_link)
        self.show_links()
        return rail

    def _main(self):
        body = QWidget()
        main = box(body, gap=10)
        main.setContentsMargins(28, 18, 28, 16)
        top = box(None, True, gap=4)
        main.addLayout(top)
        self.folder = button(top, "폴더 선택", self.choose, "chip")
        top.addStretch()
        self.share_button = button(top, "결과 공유", self.share, "ghost")
        self.share_button.setToolTip("폴더에서 고른 파일만 zip 으로 묶어요")
        button(top, "답변 복사", self.copy, "ghost")
        button(top, "내보내기", self.export, "ghost")
        self.pages = QStackedWidget()
        main.addWidget(self.pages, 1)
        self.pages.addWidget(self._intro())
        self.thread = Thread(self.view_image)
        self.pages.addWidget(self.thread)
        main.addWidget(self._notice())
        status = box(None, True, gap=10)
        status.setContentsMargins(6, 0, 6, 0)
        main.addLayout(status)
        self.progress = label(status, READY, "progress")
        self.detail = label(status, "", "muted")
        self.detail.setSizePolicy(QSizePolicy.Ignored, QSizePolicy.Preferred)
        status.setStretch(1, 1)
        self.undo = button(status, "변경 되돌리기", self.revert)
        self.undo.hide()
        main.addWidget(self._composer())
        self.note = label(main, "보낸 내용과 첨부 파일은 선택한 AI 서비스로 전달돼요. 대화 기록은 이 기기에만 저장돼요.")
        self.note.setAlignment(Qt.AlignCenter)
        return body

    def _notice(self):
        """서비스가 준비되지 않았을 때 입력창 위에 보이는 안내 띠."""
        self.notice_box = QFrame()
        self.notice_box.setObjectName("notice")
        rows = box(self.notice_box, gap=6)
        rows.setContentsMargins(16, 12, 12, 12)
        self.notice_title = label(rows, "", "title")
        self.notice_text = text_block("", "lead")
        rows.addWidget(self.notice_text)
        self.notice_code = label(rows, "", "code")
        self.notice_code.setTextInteractionFlags(Qt.TextSelectableByMouse)
        actions = box(None, True, gap=6)
        rows.addLayout(actions)
        self.copy_login = button(actions, "명령 복사", self.copy_command)
        self.open_guide = button(actions, "안내 열기", self.guide_page)
        button(actions, "다시 확인", self.check_ready)
        actions.addStretch()
        self.notice_box.hide()
        return self.notice_box

    def _intro(self):
        intro = QWidget()
        center = box(intro, gap=12)
        center.addStretch(3)
        mark = box(None, True)
        center.addLayout(mark)
        mark.addStretch()
        mark.addWidget(logo(56))
        mark.addStretch()
        center.addSpacing(6)
        label(center, "무엇을 만들어 볼까요?", "hero").setAlignment(Qt.AlignCenter)
        label(center, "하고 싶은 일을 편하게 적어 주세요. 필요한 도구부터 같이 골라 드릴게요.", "lead").setAlignment(Qt.AlignCenter)
        center.addSpacing(18)
        self.picks = QWidget()
        picks = box(self.picks, True, gap=10)
        center.addWidget(self.picks)
        picks.addStretch()
        for title, desc, text in [
            ("웹사이트 만들기", "가게 메뉴와 위치를 보여 주는 페이지",
             "작은 카페의 메뉴와 위치를 보여주는 웹사이트를 만들고 싶어. "),
            ("반복 업무 줄이기", "매주 하는 정리와 정산을 자동으로",
             "매주 반복하는 업무를 자동화하고 싶어. 어떤 정보가 필요해?"),
            ("폴더 이해하기", "지금 폴더에 있는 파일이 하는 일 설명",
             "이 폴더에 있는 파일들이 어떤 역할을 하는지 쉽게 설명해 줘.")]:
            picks.addWidget(self._card(title, desc, text))
        picks.addStretch()
        center.addStretch(4)
        return intro

    def _card(self, title, desc, text):
        card = QPushButton()
        card.setObjectName("card")
        card.setCursor(Qt.PointingHandCursor)
        card.setFixedHeight(84)
        card.setMinimumWidth(150)
        card.setMaximumWidth(210)
        card.setSizePolicy(QSizePolicy.Expanding, QSizePolicy.Fixed)
        card.setAccessibleName(title)
        card.clicked.connect(lambda: self.suggest(text))
        inside = box(card, gap=4)
        inside.setContentsMargins(16, 12, 16, 12)
        for words, name in ((title, "title"), (desc, "muted")):
            part = label(inside, words, name)
            part.setWordWrap(True)
            part.setAttribute(Qt.WA_TransparentForMouseEvents)
            part.setStyleSheet("background:transparent")
        inside.addStretch()
        return card

    def _composer(self):
        frame = QFrame()
        frame.setObjectName("composer")
        compose = box(frame, gap=6)
        compose.setContentsMargins(14, 10, 10, 10)
        self.tray = attachui.Tray()
        self.tray.removed.connect(self.unattach)
        compose.addWidget(self.tray)
        self.entry = attachui.Entry()
        self.entry.setFixedHeight(60)
        self.entry.setPlaceholderText("하고 싶은 일을 적어 주세요. 사진이나 파일을 끌어다 놓아도 돼요.\n"
                                      "Enter 로 보내고, 줄을 바꾸려면 Shift+Enter 를 눌러요.")
        self.entry.files.connect(self.attach_files)
        self.entry.send.connect(self.submit)  # Enter 로 보내기(#95)
        self.entry.image.connect(self.attach_image)
        compose.addWidget(self.entry)
        bar = box(None, True, gap=2)
        compose.addLayout(bar)
        self.clip = button(bar, "＋", self.pick_files, "clip")
        self.clip.setToolTip("사진·파일 첨부")
        self.clip.setAccessibleName("사진·파일 첨부")
        bar.addSpacing(6)
        self.provider = choice(bar, ["Claude Code", "Codex"], "AI 서비스")
        self.model = choice(bar, [], "AI 모델")
        self.model.setSizeAdjustPolicy(QComboBox.AdjustToMinimumContentsLengthWithIcon)
        self.model.setMinimumContentsLength(8)
        self.model.setMaxVisibleItems(24)  # 계열별 최신·버전을 스크롤 없이 한 번에(#87)
        self.effort = choice(bar, list(ai.EFFORT), "생각할 시간")
        bar.addStretch()
        self.send = button(bar, "↑", self.submit, "send")
        self.send.setToolTip("보내기 (Enter)")
        self.send.setAccessibleName("보내기")
        self.stop_button = button(bar, "■", self.cancel, "stop")
        self.stop_button.setToolTip("중지")
        self.stop_button.setAccessibleName("중지")
        self.stop_button.hide()
        QShortcut(QKeySequence("Ctrl+Return"), self, activated=self.submit)  # 예전 단축키(⌘+Return)도 그대로
        return frame

    def status(self, text, detail="", state=""):
        self.progress.setText(text)
        self.detail.setText(detail)
        self.detail.setToolTip(detail)
        restyle(self.progress, state=state)

    def models(self):
        self.model.clear()
        self.model.addItem("기본 모델", "")
        if self.provider.currentIndex():  # Codex: 설치된 Codex 가 알려 준 모델 이름 그대로
            for slug in ai.models():
                self.model.addItem(slug, slug)
        else:  # Claude Code: 계열별 최신, 그 아래 버전들(#87). 화면엔 이름, 보낼 땐 ID
            for group in ai.CLAUDE_MODELS:
                self.model.insertSeparator(self.model.count())
                for name, model_id in group:
                    self.model.addItem(name, model_id)
        self.ready = None  # 서비스가 바뀌었으니 이전 확인 결과는 버린다
        self.check_ready()

    def service(self):
        return ai.SERVICES[self.provider.currentIndex()]

    def check_ready(self):
        """설치·로그인 상태를 뒤에서 확인한다. 결과는 receive 의 "ready" 로 온다."""
        index, service = self.provider.currentIndex(), self.service()
        self.describe()  # 결과가 올 때까지 지난 결과를 그대로 보인다(다시 확인할 때 띠가 깜빡이지 않게)

        def work():
            result = ai.readiness(service)
            try:
                self.event.emit(("ready", index, result))
            except RuntimeError:
                pass  # 확인이 끝나기 전에 창이 닫혔다
        threading.Thread(target=work, daemon=True).start()

    def describe(self):
        """지금 서비스의 준비 상태를 안내 띠와 진행 줄에 보인다."""
        ready, name = self.ready, self.service().name
        if self.busy:
            return
        if not ready or not ready.blocked:
            self.notice_box.hide()
            self.picks.show()
            self.status(READY)
            return
        self.picks.hide()  # 준비 전에는 추천을 눌러도 보낼 수 없다. 할 일 하나만 보이게
        if ready.state == "missing":
            self.notice_title.setText(f"{name}가 아직 설치되지 않았어요")
            self.notice_text.setText("설치 안내를 따라 설치한 뒤 '다시 확인'을 눌러 주세요.\n"
                                     "입력창 아래에서 다른 AI 서비스를 골라도 돼요.")
            self.notice_code.hide()
            self.copy_login.hide()
            self.open_guide.setText("설치 안내 열기")
        else:
            self.notice_title.setText(f"{name}에 로그인이 필요해요")
            self.notice_text.setText("터미널을 열어 아래 명령을 붙여 넣고 Enter를 눌러 주세요.\n"
                                     "브라우저에서 로그인을 마치면 '다시 확인'을 눌러 주세요.")
            self.notice_code.setText(self.service().login)
            self.notice_code.show()
            self.copy_login.show()
            self.open_guide.setText("터미널 여는 법")
        self.notice_box.show()
        self.status("")  # 안내 띠가 같은 말을 하므로 진행 줄은 비운다

    def copy_command(self):
        QApplication.clipboard().setText(self.service().login)
        self.status("명령을 복사했어요.", "터미널에 붙여 넣고 Enter를 눌러 주세요.")

    def guide_page(self):
        QDesktopServices.openUrl(QUrl(self.service().guide))

    def draft(self):
        if self.active:
            self.active["draft"] = self.entry.toPlainText()
            self.timer.start(500)

    def cancel(self):
        self.stop.cancel()
        self.stop_button.setEnabled(False)
        self.status("중지하는 중", "이미 시작한 변경은 검토까지 마치고 멈춰요.", "busy")

    def suggest(self, text):
        if not self.entry.toPlainText().strip():
            self.entry.setPlainText(text)
            self.entry.moveCursor(QTextCursor.End)
        self.entry.setFocus()

    SESSION = Qt.UserRole  # 대화 줄: self.sessions 의 번호
    FOLDER = Qt.UserRole + 1  # 묶음 머리: 폴더 경로

    def groups(self):
        """[(폴더, [대화 번호…])]. 묶음 순서는 그 폴더의 가장 최근 대화 순서(목록 맨 앞이 최근)."""
        order = {}
        for i, s in enumerate(self.sessions):
            order.setdefault(s["folder"], []).append(i)
        return list(order.items())

    def group_text(self, folder, expanded):
        name = Path(folder).name or folder
        return ("▾  " if expanded else "▸  ")+name

    def filter(self, query):
        """묶음은 두고 맞는 대화만 보인다. 맞는 대화가 없는 묶음은 숨긴다."""
        query = query.casefold()
        for g in range(self.chats.topLevelItemCount()):
            group = self.chats.topLevelItem(g)
            shown = 0
            for c in range(group.childCount()):
                s = self.sessions[group.child(c).data(0, self.SESSION)]
                hide = bool(query) and query not in (s["title"]+" "+s["folder"]).casefold()
                group.child(c).setHidden(hide)
                shown += not hide
            group.setHidden(shown == 0)
            folder = group.data(0, self.FOLDER)
            open_ = bool(query) or folder not in self.collapsed
            self.chats.blockSignals(True)  # 검색 중 펼침은 접은 기억을 바꾸지 않는다
            group.setExpanded(open_)
            self.chats.blockSignals(False)
            group.setText(0, self.group_text(folder, open_))

    def refresh(self, index):
        self.search.clear()
        self.chats.blockSignals(True)
        self.chats.clear()
        muted = QColor(theme.COLOR["text-3"])  # 목록 글자색은 스타일시트로 칸마다 못 단다
        for folder, members in self.groups():
            group = QTreeWidgetItem(self.chats)
            group.setFlags(Qt.ItemIsEnabled)  # 머리는 고를 수 없고 누르면 접고 편다
            group.setData(0, self.FOLDER, folder)
            font = group.font(0)
            font.setWeight(QFont.DemiBold)
            group.setFont(0, font)
            group.setToolTip(0, folder)
            group.setText(1, str(len(members)))
            group.setForeground(1, muted)
            group.setText(2, "＋")
            group.setForeground(2, muted)
            group.setToolTip(2, "이 폴더로 새 대화")
            for i in members:
                item = QTreeWidgetItem(group, ["      "+self.sessions[i]["title"]])
                item.setData(0, self.SESSION, i)
                item.setToolTip(0, self.sessions[i]["title"])
        self.chats.blockSignals(False)
        self.filter("")
        self.focus(index)

    def row(self, index):
        """대화 번호의 목록 줄. 없으면 None."""
        for g in range(self.chats.topLevelItemCount()):
            group = self.chats.topLevelItem(g)
            for c in range(group.childCount()):
                if group.child(c).data(0, self.SESSION) == index:
                    return group.child(c)
        return None

    def focus(self, index):
        """대화 번호로 목록의 줄을 고른다(접혀 있으면 펼친다)."""
        item = self.row(index)
        if item is not None:
            item.parent().setExpanded(True)
            self.chats.setCurrentItem(item)

    def folded(self, group, open_):
        folder = group.data(0, self.FOLDER)
        if folder is not None:
            group.setText(0, self.group_text(folder, open_))
            before = set(self.collapsed)
            (self.collapsed.discard if open_ else self.collapsed.add)(folder)
            if self.collapsed != before:
                self.prefs.data["collapsed"] = sorted(self.collapsed)
                self.prefs.save()

    def picked(self, item, _previous=None):
        if item is not None and item.data(0, self.SESSION) is not None:
            self.select(item.data(0, self.SESSION))

    def group_clicked(self, item, column):
        folder = item.data(0, self.FOLDER)
        if folder is None or self.busy:
            return
        if column == 2:
            self.start(folder)
            return
        item.setExpanded(not item.isExpanded())

    def current_index(self):
        return self.sessions.index(self.active) if self.active in self.sessions else 0

    def save(self):
        try:
            self.store.save()
            return True
        except OSError as exc:
            QMessageBox.warning(self, "기록 저장 실패", str(exc))
            return False

    def choose(self):
        path = QFileDialog.getExistingDirectory(self, "Moru 가 일할 폴더를 골라 주세요")
        if path:
            self.start(path)

    def start(self, path):
        """그 폴더로 새 대화를 만들어 맨 앞(최근)에 둔다."""
        self.sessions.insert(0, dict(folder=path, title="새 대화", messages=[], count=0))
        self.save()
        self.refresh(0)

    def rename(self):
        if self.active and not self.busy:
            name, ok = QInputDialog.getText(self, "대화 이름", "이름", text=self.active["title"])
            if ok and name.strip():
                self.active["title"] = name.strip()
                self.save()
                self.refresh(self.current_index())

    def select(self, i):
        if i < 0:
            return
        initial = self.entry.toPlainText() if not self.active else ""
        loose = self.attaching.pop(None, []) if not self.active else []  # 대화 전 첨부도 초안처럼 옮긴다(#35)
        self.active = self.sessions[i]
        self.entry.setPlainText(self.active.get("draft", initial))
        path = self.active["folder"]
        name = Path(path).name or path
        self.folder.setText((name if len(name) <= 28 else name[:27]+"…")+"   ▾")
        self.folder.setToolTip(path+"\n누르면 다른 폴더로 새 대화를 시작해요")
        self.thread.clear()
        for msg in self.active["messages"]:
            self.display(*msg)
        self.pages.setCurrentIndex(int(bool(self.active["messages"])))
        self.undo.setVisible(not self.busy and bool(self.last_change()))
        self.show_files()
        if id(self.active) not in self.attaching:  # 지난번에 보내지 않은 첨부(없어진 파일은 뺀다)
            kept = [f for f in self.strings(self.active.get("attaching")) if Path(f).is_file()]
            if kept:
                self.attaching[id(self.active)] = kept
        if loose:
            current = self.attaching.setdefault(id(self.active), [])
            current.extend(f for f in loose if f not in current)
            self.keep_pending()
            self.prefs.data.pop("attaching", None)
            self.prefs.save()
        self.tray.show_files(self.attaching.get(id(self.active), []))
        self.describe()

    def display(self, title, body, files=()):
        self.pages.setCurrentIndex(1)
        self.thread.add(title, body, files)

    # ── 첨부 (#24) ──
    def attach_key(self):
        return id(self.active) if self.active else None

    def keep_pending(self):
        """보내지 않은 첨부를 그 대화 기록에 남긴다(#33). 대화 전 첨부는 화면 설정(ui.json)에(#35)."""
        if not self.active:
            loose = self.attaching.get(None, [])
            if loose or "attaching" in self.prefs.data:
                if loose:
                    self.prefs.data["attaching"] = list(loose)
                else:
                    self.prefs.data.pop("attaching", None)
                self.prefs.save()
            return
        current = self.attaching.get(id(self.active), [])
        if current:
            self.active["attaching"] = list(current)
        else:
            self.active.pop("attaching", None)
        self.timer.start(500)

    def attach_files(self, paths):
        if self.busy:
            return
        current = self.attaching.setdefault(self.attach_key(), [])
        ok, notes = attach.check(paths, len(current))
        current.extend(p for p in ok if p not in current)
        self.tray.show_files(current)
        self.keep_pending()
        if notes:
            self.status(notes[0], " ".join(notes[1:]), "error")

    def attach_image(self, image):
        """붙여넣은 사진(화면 캡처 등)은 보관함에 png 로 저장해 첨부한다."""
        if self.busy or image.isNull():
            return
        try:
            place = attach.holding(self.attachments)
        except OSError as exc:
            self.status("붙여넣은 사진을 저장하지 못했어요.", exc.strerror or str(exc), "error")
            return
        path = place/"붙여넣은 사진.png"
        if image.save(str(path), "PNG"):
            self.attach_files([str(path)])

    def pick_files(self):
        paths, _ = QFileDialog.getOpenFileNames(self, "첨부할 사진·파일 선택")
        if paths:
            self.attach_files(paths)

    def unattach(self, path):
        current = self.attaching.get(self.attach_key(), [])
        if path in current:
            current.remove(path)
        self.tray.show_files(current)
        self.keep_pending()

    def view_image(self, path):
        attachui.Viewer(path, self).exec()

    def guide(self):
        box = plain_box(self, "Moru 가 일하는 순서", WORKFLOW.split("\n\n"))
        box.addButton("확인", QMessageBox.AcceptRole)
        box.exec()

    def where(self):
        """폴더 없이 보낼 때 무엇을 고르는지 먼저 알린다. "pick"·"new"·None(취소)."""
        box, buttons = where_box(self)
        box.exec()
        return next((k for k, b in buttons.items() if b is box.clickedButton()), None)

    def start_somewhere(self, text):
        """안내 창에서 고른 대로 폴더를 정한다. 취소하면 아무것도 만들지 않는다."""
        choice = self.where()
        if choice == "pick":
            self.choose()
        elif choice == "new":
            try:
                path = fresh_folder(work_home(), text)
            except OSError as exc:
                self.status("새 폴더를 만들지 못했어요.", exc.strerror or str(exc), "error")
                return
            self.start(str(path))

    def copy(self):
        if self.active and self.active["messages"]:
            QApplication.clipboard().setText(self.active["messages"][-1][1])
            if not self.busy:
                self.status("마지막 메시지를 복사했어요.", "공유하기 전에 개인정보가 없는지 확인하세요.")

    # 테마(#50)
    def apply_theme(self):
        """지금 모드(컴퓨터 설정·밝게·어둡게)로 색을 바꿔 끼우고 다시 그린다."""
        if self.theme_mode == "system":
            dark = QGuiApplication.styleHints().colorScheme() == Qt.ColorScheme.Dark
        else:
            dark = self.theme_mode == "dark"
        theme.use(dark)
        app = QApplication.instance()
        if app:
            app.setPalette(palette())  # 스타일시트가 닿지 않는 곳(대화상자 바탕·스크롤 막대 등)
        self.setStyleSheet(theme.stylesheet())
        if self.built:
            muted = QColor(theme.COLOR["text-3"])
            for i in range(self.chats.topLevelItemCount()):
                for column in (1, 2):
                    self.chats.topLevelItem(i).setForeground(column, muted)
            self.files.update()
            self.update()

    def system_scheme(self, *_):
        if self.theme_mode == "system":
            self.apply_theme()

    def set_theme(self, mode):
        self.theme_mode = mode
        self.prefs.data["theme"] = mode
        self.prefs.save()
        self.apply_theme()

    def open_settings(self):
        box = SettingsBox(self, self.theme_mode, self.memory)
        box.setAttribute(Qt.WA_DeleteOnClose)
        box.changed.connect(self.set_theme)
        self.settings_box = box  # 열어 둔 사이 새 기억이 오면 목록을 다시 그린다
        try:
            box.exec()
        finally:
            self.settings_box = None

    def links_note(self):
        """변경 계획 창에 붙일 말: 승인하면 쓸 수 있는 연결(#44)."""
        names = [c.name for c in self.links.enabled() if not c.missing()]
        return ("\n\n승인하면 연결도 쓸 수 있어요: " + ", ".join(names)
                + ". 연결로 하는 일(보내기·만들기 등)은 되돌릴 수 없을 수 있어요.") if names else ""

    def show_links(self):
        n = len(self.links.enabled())
        self.links_button.setText(f"도구 연결  {n}" if n else "도구 연결")

    def open_links(self):
        """도구 연결 창(#44). 닫으면 켜진 연결 수를 다시 보인다."""
        folder = self.active["folder"] if self.active and Path(self.active["folder"]).is_dir() else None
        box = ConnectBox(self, self.links, folder)
        box.setAttribute(Qt.WA_DeleteOnClose)  # 열 때마다 창이 쌓이지 않게
        box.exec()
        self.show_links()

    def open_ext(self):
        """스킬·에이전트 창(#45). 점검·추천 요청은 보내기 흐름으로 넘긴다."""
        folder = self.active["folder"] if self.active and Path(self.active["folder"]).is_dir() else None
        box = ExtBox(self, self.ext_home, folder, busy=lambda: self.busy)
        box.setAttribute(Qt.WA_DeleteOnClose)
        box.ask.connect(self.ask_with)
        self.ext_box = box  # 창이 열린 동안 응답이 끝나면 버튼을 다시 켠다(controls)
        try:
            box.exec()
        finally:
            self.ext_box = None

    def ask_with(self, text, hidden):
        """text 를 보낸다. hidden 은 화면·기록에 남기지 않고 이번 요청에만 붙인다(추천·점검 안내)."""
        if self.busy:
            return
        self.submit((text, hidden))  # 입력창에 쓰던 글과 올려 둔 첨부는 건드리지 않는다

    @staticmethod
    def install_made(folder, before=frozenset()):
        """만들기 전 추천으로 moru-new 에 만든 스킬·에이전트를 .claude 로 옮긴다(Claude Code 는 .claude 에 직접 못 쓴다)."""
        try:
            done, kept = extensions.install(folder, before)
        except OSError as exc:
            return f"만든 스킬·에이전트를 설치하지 못했어요({exc.strerror or exc}). {extensions.STAGE} 폴더에 그대로 있어요."
        lines = [f"{name} 을(를) 이 폴더에 설치했어요. 왼쪽 아래 '스킬·에이전트'에서 볼 수 있어요." for name in done]
        if kept:
            lines.append(f"설치하지 않고 {extensions.STAGE} 폴더에 남겨 뒀어요: " + ", ".join(kept))
        return "\n".join(lines)

    def share(self):
        """결과 공유(#31): 대화 폴더에서 고른 파일만 zip 으로 묶는다."""
        if self.busy or not self.active or not Path(self.active["folder"]).is_dir():
            self.status("공유할 폴더가 없어요.", "먼저 폴더를 고르고 결과물을 만들어 주세요.")
            return
        box = ShareBox(self, self.active["folder"])
        box.exec()
        if not box.saved:
            return
        path, count = box.saved
        self.status(f"파일 {count}개를 zip 으로 저장했어요.", Path(path).name)
        done = QMessageBox(QMessageBox.Information, "결과 공유",
                           f"파일 {count}개를 묶었어요.\n{path}\n\n받는 사람에게 이 zip 파일을 보내 주세요.", parent=self)
        done.setTextFormat(Qt.PlainText)
        reveal = done.addButton(opener(), QMessageBox.ActionRole)
        done.addButton("닫기", QMessageBox.RejectRole)
        done.exec()
        if done.clickedButton() == reveal:
            QDesktopServices.openUrl(QUrl.fromLocalFile(str(Path(path).parent)))

    def export(self):
        if not self.active or not self.active["messages"]:
            return
        path, _ = QFileDialog.getSaveFileName(self, "대화 전체 저장 (공유 전 개인정보 확인)", APP+" 대화.txt", "Text (*.txt)")
        if path:
            try:
                Path(path).write_text("\n\n".join(m[0]+"\n"+m[1]+self.named(m) for m in self.active["messages"]),encoding="utf8")
            except OSError as exc:
                QMessageBox.warning(self, "저장 실패", str(exc))

    def controls(self, busy):
        self.busy = busy
        if self.ext_box is not None:
            self.ext_box.update_buttons()
        self.send.setVisible(not busy)
        self.stop_button.setVisible(busy)
        self.stop_button.setEnabled(busy)
        for w in (self.chats,self.clip,self.new,self.folder,self.share_button,self.provider,self.model,self.effort,self.send,self.search):
            w.setEnabled(not busy)
        self.undo.setVisible(not busy and bool(self.last_change()))

    def submit(self, asked=None):
        """입력창의 글과 첨부를 보낸다. asked=(글, 숨은 안내)면 그 글만 첨부 없이 보내고 입력창은 그대로 둔다(#45)."""
        text = asked[0] if asked else self.entry.toPlainText().strip()
        guide = asked[1] if asked else ""
        pending = [] if asked else list(self.attaching.get(self.attach_key(), []))  # 폴더를 고르기 전에 붙인 첨부도 가져간다
        if not text and pending and not self.busy:
            self.status("첨부로 무엇을 할지 한 줄 적어 주세요.", "예: 이 사진처럼 메뉴 페이지를 만들어 줘", "error")
            self.entry.setFocus()
            return
        if not text or self.busy:
            return
        if self.ready and self.ready.blocked:
            self.describe()
            self.notice_box.setFocus()
            return
        if not self.active:
            self.start_somewhere(text)
            if not self.active:  # 취소: 쓴 글은 입력창에 그대로 남는다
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
            item = self.row(self.current_index())  # 지금 고른 줄이 묶음 머리일 수 있다
            if item is not None:
                item.setText(0, "      "+session["title"])
                item.setToolTip(0, session["title"])
        try:
            files = attach.keep([p for p in pending if Path(p).is_file()], self.attachments)
        except OSError as exc:
            self.status("첨부를 보관하지 못해 보내지 않았어요.", exc.strerror or str(exc), "error")
            return
        told = [m for m in messages if not (m[0] == "안내" and m[1].startswith(REMEMBERED))]  # 지운 기억이 기록으로 남아 가지 않게
        context = ("이전 기록\n"+"\n".join(m[0]+" "+m[1]+self.named(m) for m in told)[-10000:]
                   +"\n현재 요청\n"+text+attach.describe(files))
        context += "\n" + guide if guide else ""
        advising = guide.startswith(ai.ADVISE)  # 승인 뒤 이번에 만든 스킬만 설치한다
        before = extensions.staged(folder) if advising else frozenset()
        checking = guide.startswith(ai.CHECKUP)  # 점검은 답만 받는다(파일을 바꾸지 않는다)
        remembering = self.memory.on and not guide  # 추천·점검 요청에서는 취향을 새로 기억하지 않는다
        taste = self.memory.prompt()  # 답변 단계에만 붙는다(승인 뒤 쓰기 단계로는 가지 않음)
        title = "나   ·   "+"   /   ".join(w.currentText() for w in (self.provider,self.model,self.effort))
        messages.append([title,text]+([files] if files else []))
        self.display(title,text,files)
        if not self.save():
            return
        if not asked:
            self.entry.clear()
            self.attaching.pop(self.attach_key(), None)
            self.attaching.pop(None, None)
            if self.active.pop("attaching", None) is not None:
                self.save()
            if self.prefs.data.pop("attaching", None) is not None:
                self.prefs.save()
            self.tray.show_files([])
        self.controls(True)
        self.status("요청 확인 중", "", "busy")
        args = (folder, self.model.currentData() or "",
                self.effort.currentText(), context, n, lambda *m:self.event.emit(m),
                ai.invoke if self.provider.currentIndex() else ai.claude)
        sent = files
        links = [c for c in self.links.enabled() if not c.missing()]

        def confirm(proposal):
            self.event.emit(("사본 보관 중: 바꾸기 전 폴더를 복사하고 있어요",))
            try:
                self.pending, note = snapshot.take(folder, self.snapshots, self.stop.stopped.is_set), ""
            except snapshot.Cancelled:
                self.pending, note = None, ""  # 중지했다. 확인 창은 뜨지 않는다
            except snapshot.TooBig as exc:
                self.pending, note = None, f"{exc}. 너무 커서 이번 변경은 되돌릴 수 없어요."
            except OSError as exc:
                self.pending, note = None, f"변경 전 사본을 만들지 못해 이번 변경은 되돌릴 수 없어요. ({exc.strerror or exc})"
            self.event.emit(("confirm",proposal,n,note))
            self.decision.wait()
            return self.approved

        def work():
            try:
                ok = ai.request(*args,self.stop,confirm,**({"files": sent} if sent else {}),
                                **({"links": links} if links else {}), **({"readonly": True} if checking else {}),
                                **({"remember": True} if remembering else {}), **({"taste": taste} if taste else {}))
            except Exception as exc:
                self.event.emit(("오류",str(exc)))
                ok = False
            if ok and advising and self.approved:
                note = self.install_made(folder, before)
                if note:  # 스킬이 아니라 자동 작업(스크립트)을 만들었으면 알릴 것이 없다
                    self.event.emit(("안내", note))
            # 변경 요약의 비교(해시)는 큰 폴더에서 오래 걸려 화면 스레드가 아닌 여기서 한다
            self.event.emit((None, ok, self.change_report() if self.approved else None))
        threading.Thread(target=work,daemon=True).start()

    def check_update(self, get=update.fetch, now=None):
        """새 버전을 하루 한 번 뒤에서 확인한다(#42). 지난번에 찾은 새 버전은 바로 보인다. 앱 시작(main)에서만 부른다."""
        saved = self.prefs.data.get("update")
        saved = saved if isinstance(saved, dict) else {}
        found = saved.get("version"), saved.get("url")
        if (all(isinstance(v, str) for v in found) and update.safe(found[1])
                and update.newer(found[0])):
            self.show_update(update.Update(*found))
        now = time.time() if now is None else now
        if not update.due(saved.get("checked"), now):
            return

        def work():
            data = get()
            try:
                self.event.emit(("update", now, data is not None, update.pick(data)))
            except RuntimeError:
                pass  # 확인이 끝나기 전에 창이 닫혔다
        threading.Thread(target=work, daemon=True).start()

    def show_update(self, found):
        self.update_url = found.url
        self.update_link.setText(f"새 버전 {found.version} 받기")
        self.update_link.show()

    def receive(self, msg):
        if msg[0] == "update":
            _, now, reached, found = msg
            if reached:  # 연결하지 못했으면 기록하지 않고 다음 실행 때 다시 확인한다
                self.prefs.data["update"] = {"checked": now, **({"version": found.version, "url": found.url}
                                                                 if found else {})}
                self.prefs.save()
                if found:
                    self.show_update(found)
                else:
                    self.update_link.hide()
            return
        if msg[0] == "revert-check":
            self.revert_ask(*msg[1:])
            return
        if msg[0] == "revert-done":
            self.revert_done(*msg[1:])
            return
        if msg[0] == ai.MEMORY:
            if self.memory.on and self.active is not None:
                saved = self.memory.add(msg[1])
                if self.settings_box is not None:
                    self.settings_box.fill()
                if saved or self.memory.why == "저장":
                    pair = ("안내", f"{REMEMBERED}{saved}\n설정 → 기억에서 고치거나 지울 수 있어요." if saved
                            else "기억하려 했지만 저장하지 못했어요. 컴퓨터 저장 공간을 확인해 주세요.")
                    self.active["messages"].append(pair)
                    self.display(*pair)
                    self.save()
            return
        if msg[0] == "ready":
            if msg[1] == self.provider.currentIndex():
                self.ready = msg[2]
                self.describe()
            return
        if msg[0] == "confirm":
            try:
                ask = QMessageBox(self)
                ask.setWindowTitle("파일 변경 확인")
                ask.setTextFormat(Qt.PlainText)
                folder = Path(self.active["folder"])
                ask.setText(f"'{folder.name or folder}' 폴더의 파일을 바꿀게요.\n"
                            "단계: "+" → ".join(ai.plan(msg[2]))+"\n\n"+msg[1][:450]+
                            "\n\nAI를 여러 번 불러요. "+(msg[3] or "변경 전 사본을 보관해 두어서 끝난 뒤 되돌릴 수 있어요.")
                            +self.links_note())
                yes = ask.addButton("변경 시작", QMessageBox.AcceptRole)
                no = ask.addButton("그대로 두기", QMessageBox.RejectRole)
                ask.setDefaultButton(no)
                if not self.stop.stopped.is_set():
                    ask.exec()
                if ask.clickedButton() == yes:
                    self.active["count"] += 1
                    self.approved = self.save()
                if self.approved:
                    self.remember(self.pending)  # 저장이 된 뒤에 다른 대화 사본을 정리한다
                    self.save()
                elif self.pending:
                    self.pending.discard()
                self.pending = None
                self.declined = not self.approved
            finally:
                self.decision.set()
        elif msg[0] is None:
            self.controls(False)
            self.summarize(msg[2] if len(msg) > 2 else None)
            if any(m[1].startswith("로그인이 필요해요") for m in self.active["messages"][-3:]):
                self.check_ready()  # 요청 중 로그인이 풀렸으면 안내 띠로 다시 알린다
            if self.stop.stopped.is_set():
                self.status("중지했어요.", "이미 바뀐 파일은 자동으로 되돌리지 않아요.", "error")
            elif self.declined:
                self.status("파일을 바꾸지 않았어요.")
            elif msg[1]:
                self.status("응답을 마쳤어요.", "결과를 확인해 주세요.")
            else:
                self.status("일부 단계가 실패했어요.", "바뀐 파일과 보고서를 확인해 주세요.", "error")
        elif len(msg)==1 and not msg[0].startswith("변경"):
            if ai.CHECK+" 진행 중" in msg[0]:
                self.stop_button.setEnabled(False)
            if "진행 중" in msg[0]:
                self.status(msg[0], "", "busy")
            else:
                self.detail.setText(msg[0][:80])
                self.detail.setToolTip(msg[0])
        else:
            pair = msg if len(msg)==2 else ("파일",msg[0])
            self.active["messages"].append(pair)
            self.display(*pair)
            self.save()

    def remember(self, snap):
        """승인된 변경의 사본을 이 대화에 기억한다. 대화마다 가장 최근 것 하나만 둔다."""
        # 같은 폴더의 다른 대화 사본은 이번 변경 전 상태가 아니게 되므로 함께 지운다
        for session in self.sessions:
            info = session.get("snapshot")
            if isinstance(info, dict) and snapshot.same_place(session["folder"], self.active["folder"]):
                if isinstance(info.get("place"), str):
                    snapshot.Snapshot(session["folder"], info["place"]).discard()
                session.pop("snapshot", None)
        if snap:
            self.active["snapshot"] = dict(place=str(snap.place), restored=False)

    def last_change(self, any_state=False):
        """지금 대화에서 되돌릴 수 있는 사본. 없거나 이미 되돌렸으면 None."""
        info = self.active.get("snapshot") if self.active else None
        if not isinstance(info, dict) or not isinstance(info.get("place"), str):
            return None
        if info.get("restored") and not any_state:
            return None
        snap = snapshot.Snapshot(self.active["folder"], info["place"])
        return snap if snap.exists() else None

    def change_report(self):
        """(작업 스레드) 지금 대화의 사본과 폴더를 비교해 (요약 글, 바뀐 것이 있는지)를 돌려준다."""
        snap = self.last_change()
        if not snap:
            return "변경 전 사본이 없어서 바뀐 파일 목록을 보여 드릴 수 없어요.", False, None
        try:
            changes = snap.diff()
        except (OSError, ValueError) as exc:  # ValueError: 사본 목록(manifest)이 깨짐. 여기서 막아야 끝 신호가 간다
            return f"바뀐 파일을 비교하지 못했어요. ({getattr(exc, 'strerror', None) or exc})", True, None
        return ((changes.summary() + ("\n\n'변경 되돌리기'로 변경 전으로 돌릴 수 있어요." if changes else "")),
                bool(changes), (changes.added, changes.modified))

    def summarize(self, report):
        """변경을 승인한 요청이 끝나면(완료·실패·중지) 무엇이 바뀌었는지 대화에 남긴다."""
        if not report:
            return  # 질문만 했거나 거절했다. 지난 변경의 되돌리기 버튼은 controls 가 그대로 둔다
        body, changed, files = report
        previews = []
        if files:
            self.set_marks(files)
            self.show_files()
            root = Path(self.active["folder"])
            previews = [str(root/rel) for rel in files[0]+files[1]
                        if attach.is_image(rel) or attach.is_page(rel)][:6]  # 사진은 바로 보기, html 은 브라우저로
        if not changed and self.last_change():
            self.active["snapshot"]["restored"] = True  # 되돌릴 것이 없다
        self.active["messages"].append(["변경 요약", body]+([previews] if previews else []))
        self.display("변경 요약", body, previews)
        self.save()
        self.undo.setVisible(bool(self.last_change()))

    def working(self, text):
        """요청이 아닌 긴 일(되돌리기)을 하는 동안: 입력을 막고 진행 줄에 안내한다. 중지 버튼은 없다."""
        self.controls(True)
        self.stop_button.hide()
        self.status(text, "", "busy")

    def in_background(self, tag, job):
        """job 을 작업 스레드에서 돌리고 결과를 (tag, 결과, 오류) 로 receive 에 보낸다."""
        def run():
            try:
                result = job()
            except Exception as exc:  # 어떤 오류든 결과를 보내야 화면이 '진행 중'에 머물지 않는다
                self.event.emit((tag, None, getattr(exc, "strerror", None) or str(exc)))
                return
            self.event.emit((tag, result, None))
        threading.Thread(target=run, daemon=True).start()

    def revert(self, only=None):
        """only(상대 경로 모음)를 주면 확인 창에 그 파일만 체크해 둔다(파일 패널의 '이 파일만 되돌리기')."""
        snap = self.last_change()
        if self.busy or not snap:
            return
        self.working("되돌릴 파일을 확인하는 중이에요")
        self.in_background("revert-check", lambda: (snap, snap.diff(), only))

    def revert_ask(self, result, error):
        """(화면 스레드) 비교 결과를 보여 주고, 되돌리기로 하면 복사는 다시 작업 스레드에서 한다."""
        self.controls(False)
        if error:
            QMessageBox.warning(self, "되돌리기", f"바뀐 파일을 비교하지 못했어요.\n{error}")
            self.status(READY)
            return
        snap, changes, only = result
        if not changes:  # 사용자가 이미 손으로 되돌렸다
            self.active["snapshot"]["restored"] = True
            self.set_marks(None)
            self.save()
            self.show_files()
            self.undo.hide()
            self.status("되돌릴 변경이 없어요.")
            return
        name = Path(self.active["folder"]).name or self.active["folder"]
        ask = RevertBox(self, name, changes, only)
        ask.exec()
        picked = ask.picked()
        if ask.clickedButton() != ask.yes or not picked:
            self.status(READY)
            return
        self.working("변경 전으로 되돌리는 중이에요")
        # 되돌린 뒤 남은 변경도 함께 본다(일부만 되돌렸으면 버튼·표시를 남긴다)
        self.in_background("revert-done", lambda: (snap.restore(picked), snap.diff()))

    def revert_done(self, result, error):
        count, left = result if result else (0, None)
        if error:
            body = (f"되돌리다가 멈췄어요. 일부 파일만 돌아갔을 수 있어요. ({error})\n"
                    "파일을 닫은 뒤 '변경 되돌리기'를 다시 눌러 주세요.")
        else:
            if left:
                body = (f"고른 파일 {count}개를 변경 전으로 되돌렸어요. 나머지 변경은 그대로예요.\n\n"
                        "남아 있는 변경\n" + left.summary())
                self.set_marks((left.added, left.modified))
            else:
                body = f"변경 전으로 되돌렸어요. 파일 {count}개를 원래대로 돌렸어요."
                self.active["snapshot"]["restored"] = True
                self.set_marks(None)
            self.show_files()
        self.active["messages"].append(["되돌리기", body])
        self.display("되돌리기", body)
        self.save()
        self.controls(False)
        self.status(body.split(".")[0] + ".", "", "error" if error else "")

    @staticmethod
    def named(message):
        """기록 한 줄의 첨부 이름(내보내기·이전 기록용)."""
        if len(message) > 2 and message[2]:
            return "\n(첨부: "+", ".join(Path(f).name for f in message[2])+")"
        return ""

    @staticmethod
    def strings(value):
        """기록에서 읽은 값 중 글자 목록만(손으로 고친 기록에도 버티게)."""
        return [x for x in value if isinstance(x, str)] if isinstance(value, list) else []

    def set_marks(self, files):
        """마지막 변경의 (만든 파일, 고친 파일)을 대화 기록에 남긴다. None 이면 지운다(#33: 앱을 꺼도 남게)."""
        if files and (files[0] or files[1]):
            self.active["marks"] = [list(files[0]), list(files[1])]
        else:
            self.active.pop("marks", None)

    def marks_of(self, session):
        marks = session.get("marks")
        if not isinstance(marks, list) or len(marks) != 2:
            return (), ()
        return tuple(self.strings(m) for m in marks)

    def show_files(self):
        """오른쪽 패널에 지금 대화의 폴더와 마지막 변경을 보인다."""
        if self.active:
            self.files.show_folder(self.active["folder"], *self.marks_of(self.active))
        else:
            self.files.show_folder(None)

    def toggle_files(self, open_):
        self.files_choice = open_
        self.fit_files()

    def fit_files(self):
        """사용자가 정하지 않았으면 넓은 창(FILES_AT 이상)에서만 펼친다."""
        open_ = self.files_choice if self.files_choice is not None else self.width() >= self.FILES_AT
        if open_ != self.files.is_open():
            self.files.expand(open_)

    FILES_AT = 1100  # 이보다 좁으면 패널을 막대로 접어 대화 폭을 지킨다

    def resizeEvent(self, event):
        super().resizeEvent(event)
        self.fit_files()

    def closeEvent(self,event):
        if self.timer.isActive():
            self.timer.stop()  # 닫은 뒤 타이머가 다시 저장하지 않게
            self.save()
        if self.busy:
            event.ignore()
            QMessageBox.information(self,"작업 중","응답이 끝난 뒤 닫아 주세요.")


def palette():
    """테마 색으로 만든 Qt 팔레트."""
    c = theme.COLOR
    pal = QPalette()
    for role, key in ((QPalette.Window, "bg"), (QPalette.WindowText, "text-1"), (QPalette.Base, "surface"),
                      (QPalette.AlternateBase, "surface-hover"), (QPalette.Text, "text-1"), (QPalette.Button, "surface"),
                      (QPalette.ButtonText, "text-1"), (QPalette.ToolTipBase, "primary"),
                      (QPalette.ToolTipText, "text-on-primary"), (QPalette.Highlight, "selection"),
                      (QPalette.HighlightedText, "text-1"), (QPalette.PlaceholderText, "text-3"),
                      (QPalette.Mid, "border"), (QPalette.Dark, "border-strong"), (QPalette.Light, "surface")):
        pal.setColor(role, QColor(c[key]))
    for role, key in ((QPalette.Text, "text-3"), (QPalette.ButtonText, "text-3"), (QPalette.WindowText, "text-3")):
        pal.setColor(QPalette.Disabled, role, QColor(c[key]))
    return pal


def setup(app):
    """앱 전체 모양: 기본 스타일, 글꼴, 창 아이콘."""
    app.setStyle("Fusion")
    app.setApplicationName(APP)
    font = QFont()
    font.setFamilies(theme.FONTS)
    font.setPixelSize(theme.TYPE["body"][0])
    app.setFont(font)
    app.setWindowIcon(QIcon(str(theme.asset("moru.png"))))


def hold(db):
    """기록 폴더를 이 앱 하나만 쓰게 잠근다. 이미 다른 Moru 가 잡고 있으면 None.
    tryLock 은 기다릴 시간(밀리초)을 꼭 넘긴다: PySide6 6.12 는 인자 없이 부르면 TypeError 로 앱이 바로 꺼졌다(#82)."""
    db.parent.mkdir(parents=True, exist_ok=True)
    lock = QLockFile(str(db)+".lock")
    return lock if lock.tryLock(0) else None


def main():
    app = QApplication(sys.argv)
    setup(app)
    if "--smoke" in sys.argv:  # 빌드한 앱 점검: 실제로 켤 때와 같은 잠금 길을 임시 폴더에서 지난다(#82)
        from tempfile import TemporaryDirectory
        with TemporaryDirectory() as tmp:
            db = Path(tmp)/"test.json"
            lock = hold(db)
            if lock is None:
                return 1
            window = Studio(db)
            window.grab()
            lock.unlock()
            return 0
    db = database()
    lock = hold(db)
    if lock is None:
        QMessageBox.warning(None,APP,"이미 실행 중이거나 기록 폴더를 열 수 없습니다.")
        return 1
    window = Studio(db)
    window.show()
    window.check_update()
    if window.notice:
        QMessageBox.information(window, "대화 기록", window.notice)
    return app.exec()
