"""설정 창(#50): 화면 테마. 화면 모듈(PySide6). 고르면 바로 바뀌고, 저장은 Studio 가 ui.json 에 한다."""
from PySide6.QtCore import Signal
from PySide6.QtWidgets import QButtonGroup, QDialog, QHBoxLayout, QLabel, QPushButton, QRadioButton, QVBoxLayout

import theme

NOTE = "고르면 바로 바뀌어요. '컴퓨터 설정 따라가기'는 컴퓨터를 어둡게 쓰면 Moru 도 어두워져요."


class SettingsBox(QDialog):
    changed = Signal(str)  # 고른 테마 모드(theme.MODES 의 열쇠)

    def __init__(self, parent, mode):
        super().__init__(parent)
        self.setObjectName("settings")
        self.setWindowTitle("설정")
        self.setMinimumWidth(380)
        col = QVBoxLayout(self)
        col.setContentsMargins(20, 18, 20, 16)
        col.setSpacing(10)
        title = QLabel("설정")
        title.setObjectName("dialogTitle")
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
        bar = QHBoxLayout()
        bar.addStretch()
        close = QPushButton("닫기")
        close.clicked.connect(self.accept)
        bar.addWidget(close)
        col.addLayout(bar)
