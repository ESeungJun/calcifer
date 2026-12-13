"""Moru 디자인 토큰 원본(docs/design/DESIGN_SYSTEM.md 와 1:1).

화면 코드는 여기 있는 이름만 쓴다. 색 값은 이 파일에만 둔다(scripts/harness/tokens.allow).
Qt 를 가져오지 않는다(설계서 S1). 스타일시트 문자열과 자산 경로만 만든다.
"""
import sys
from pathlib import Path

# 원시 팔레트: 따뜻한 회색 단계 + 불꽃 강조색 하나
PALETTE = {
    "white": "#FFFFFF",
    "gray-25": "#FAFAF9",
    "gray-50": "#F6F6F4",
    "gray-100": "#EFEFEC",
    "gray-150": "#E8E8E4",
    "gray-200": "#E2E2DE",
    "gray-300": "#D3D3CE",
    "gray-400": "#8E8E88",  # 2026-12-13 #58: 체크 상자·라디오 테두리(흰 바탕 3.29·옆 막대 3.04, 비텍스트 3:1)
    "gray-500": "#6A6A64",  # 2026-12-13 #50: 흰 배경 대비 3.4 → 5.4 (WCAG AA)
    "gray-600": "#575752",
    "gray-800": "#2F2F2D",
    "gray-900": "#1C1C1B",
    "ember-500": "#F26B3A",
    "ember-600": "#D9541F",
    "ember-700": "#B4441A",
    "ember-50": "#FDF1EC",
    "red-600": "#C2362B",
    "green-600": "#2F7D4F",
    # 어두운 테마(#50): 따뜻한 먹색 단계 + 밝힌 강조색
    "ink-950": "#141413",
    "ink-900": "#1A1A19",
    "ink-850": "#232322",
    "ink-800": "#2A2A28",
    "ink-700": "#3A3A37",
    "ink-600": "#4A4A46",
    "ink-500": "#6E6E68",  # #58: 어두운 테마 컨트롤 테두리(ink-850 대비 3.07)
    "ink-300": "#96968F",
    "ink-200": "#B4B4AE",
    "ink-100": "#EFEFEC",
    "ember-400": "#F5895F",
    "ember-950": "#3A2419",
    "red-400": "#EE7B70",
    "green-400": "#67BD8B",
}

# 의미 토큰: 화면 코드는 이 이름만 쓴다. 밝게(LIGHT)·어둡게(DARK) 같은 이름, use() 가 COLOR 에 바꿔 끼운다
LIGHT = {
    "bg": PALETTE["white"],
    "sidebar": PALETTE["gray-50"],
    "surface": PALETTE["white"],
    "surface-hover": PALETTE["gray-100"],
    "surface-selected": PALETTE["gray-150"],
    "bubble": PALETTE["gray-100"],
    "border": PALETTE["gray-200"],
    "border-strong": PALETTE["gray-300"],
    "text-1": PALETTE["gray-900"],
    "text-2": PALETTE["gray-600"],
    "text-3": PALETTE["gray-500"],
    "text-on-primary": PALETTE["white"],
    "primary": PALETTE["gray-900"],
    "primary-hover": PALETTE["gray-800"],
    "primary-disabled": PALETTE["gray-300"],
    "accent": PALETTE["ember-500"],
    "accent-text": PALETTE["ember-700"],
    "accent-soft": PALETTE["ember-50"],
    "danger": PALETTE["red-600"],
    "success": PALETTE["green-600"],
    "selection": PALETTE["ember-50"],
    "control": PALETTE["gray-400"],
    "control-on": PALETTE["ember-600"],
    "text-on-control": PALETTE["white"],
    "focus": PALETTE["ember-500"],
}
DARK = {
    "bg": PALETTE["ink-900"],
    "sidebar": PALETTE["ink-950"],
    "surface": PALETTE["ink-850"],
    "surface-hover": PALETTE["ink-800"],
    "surface-selected": PALETTE["ink-700"],
    "bubble": PALETTE["ink-800"],
    "border": PALETTE["ink-700"],
    "border-strong": PALETTE["ink-600"],
    "text-1": PALETTE["ink-100"],
    "text-2": PALETTE["ink-200"],
    "text-3": PALETTE["ink-300"],
    "text-on-primary": PALETTE["gray-900"],
    "primary": PALETTE["ink-100"],
    "primary-hover": PALETTE["white"],
    "primary-disabled": PALETTE["ink-600"],
    "accent": PALETTE["ember-500"],
    "accent-text": PALETTE["ember-400"],
    "accent-soft": PALETTE["ember-950"],
    "danger": PALETTE["red-400"],
    "success": PALETTE["green-400"],
    "selection": PALETTE["ember-950"],
    "control": PALETTE["ink-500"],
    "control-on": PALETTE["ember-600"],
    "text-on-control": PALETTE["white"],
    "focus": PALETTE["ember-400"],
}
COLOR = dict(LIGHT)
MODES = {"system": "컴퓨터 설정 따라가기", "light": "밝게", "dark": "어둡게"}
# 글자-배경 짝(WCAG AA 4.5:1 이상이어야 함, test_theme): (글자, [배경…])
READABLE = [
    ("text-1", ["bg", "sidebar", "surface", "bubble", "surface-hover", "surface-selected", "accent-soft"]),
    ("text-2", ["bg", "sidebar", "surface", "bubble", "surface-hover"]),
    ("text-3", ["bg", "sidebar", "surface", "bubble", "surface-hover"]),
    ("accent-text", ["bg", "sidebar", "surface", "accent-soft"]),
    ("danger", ["bg", "surface"]),
    ("success", ["bg", "surface"]),
    ("text-on-primary", ["primary"]),
]
# 글자가 아닌 UI(컨트롤 테두리·체크·초점) 대비는 3:1 이상(WCAG 1.4.11, test_theme)
VISIBLE = [
    ("control", ["bg", "surface", "sidebar"]),
    ("text-on-control", ["control-on"]),
    ("control-on", ["bg", "surface"]),
    ("focus", ["bg", "surface"]),
]


def use(dark):
    """지금 테마를 바꾼다. 화면은 stylesheet() 를 다시 걸고 목록을 다시 그려야 새 색이 보인다."""
    COLOR.clear()
    COLOR.update(DARK if dark else LIGHT)


def is_dark():
    return COLOR["bg"] == DARK["bg"]


def contrast(fg, bg):
    """WCAG 대비율(1~21)."""
    def lum(code):
        def lin(v):
            v /= 255
            return v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4
        r, g, b = (int(code.lstrip("#")[i:i + 2], 16) for i in (0, 2, 4))
        return 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
    hi, lo = sorted((lum(fg), lum(bg)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)

# 글자: (크기 px, 굵기)
TYPE = {
    "hero": (22, 700),
    "title": (15, 600),
    "brand": (16, 700),
    "body": (13, 400),
    "label": (12, 500),
    "caption": (12, 400),
}
FONTS = ["Pretendard", "Apple SD Gothic Neo", "SF Pro Text", "Segoe UI", "Malgun Gothic"]

SPACE = {"xs": 4, "sm": 8, "md": 12, "lg": 16, "xl": 24, "2xl": 32}
RADIUS = {"xs": 4, "sm": 6, "md": 8, "lg": 12, "xl": 16, "pill": 16}  # Qt 는 높이 절반보다 큰 반지름을 무시해서 pill 은 16(칩 높이 32)


def asset(name):
    """자산 경로. PyInstaller 묶음에서는 압축을 푼 폴더 기준."""
    base = Path(getattr(sys, "_MEIPASS", Path(__file__).parent))
    return base/"assets"/name


def _font(key):
    size, weight = TYPE[key]
    return f"font-size:{size}px;font-weight:{weight}"


def stylesheet():
    """앱 전체 Qt 스타일시트. 객체 이름(#name)으로 컴포넌트 변형을 고른다."""
    c, r = COLOR, RADIUS
    chevron = asset("chevron.svg").as_posix()
    check = asset("check.svg").as_posix()  # 체크 표시 색은 두 테마 모두 text-on-control(test_theme 이 svg 와 맞는지 봄)
    return f"""
QWidget {{background:{c['bg']};color:{c['text-1']};{_font('body')}}}
QToolTip {{background:{c['primary']};color:{c['text-on-primary']};border:0;padding:5px 8px;border-radius:{r['sm']}px}}

#side, #side QLabel {{background:{c['sidebar']}}}
#chats {{background:{c['sidebar']};border:0;outline:0}}
#chats::item {{padding:7px 4px;color:{c['text-1']};border:0}}
#chats::item:hover {{background:{c['surface-hover']}}}
#chats::item:selected {{background:{c['surface-selected']};color:{c['text-1']}}}
#chats::branch {{background:{c['sidebar']}}}
#files, #filesBody, #filesBody QLabel {{background:{c['sidebar']}}}
#files {{border-left:1px solid {c['border']}}}
#filesTitle {{{_font('label')};font-weight:600}}
#fileTree {{background:{c['sidebar']};border:0;outline:0}}
#fileTree::item {{padding:2px 0;color:{c['text-1']}}}
#fileTree::item:hover {{background:{c['surface-hover']}}}
#fileTree::item:selected {{background:{c['surface-selected']};color:{c['text-1']}}}
#filesRail {{background:{c['sidebar']};border:0;border-radius:0;color:{c['text-2']};{_font('caption')};padding:18px 2px 0 2px;text-align:top}}
#filesFold {{background:transparent;border:0;color:{c['text-3']};{_font('caption')};padding:2px 4px}}
#filesFold:hover {{color:{c['text-1']}}}
#filesRail:hover {{background:{c['surface-hover']}}}
#filesRail[changed="true"] {{color:{c['accent-text']}}}
#brand {{{_font('brand')};letter-spacing:-0.3px}}
#section {{color:{c['text-3']};{_font('caption')};padding-left:10px}}

QPushButton {{background:{c['surface']};color:{c['text-1']};border:1px solid {c['border']};
  border-radius:{r['md']}px;padding:7px 12px;{_font('label')}}}
QPushButton:hover {{background:{c['surface-hover']}}}
QPushButton:pressed {{background:{c['surface-selected']}}}
QPushButton:disabled {{color:{c['text-3']};background:{c['surface']}}}
QPushButton:focus {{border-color:{c['focus']}}}
#ghost {{background:transparent;border:0;color:{c['text-2']};text-align:left;padding:7px 10px}}
#ghost:hover {{background:{c['surface-hover']};color:{c['text-1']}}}
#ghost:disabled {{color:{c['text-3']}}}
#chip {{border-radius:{r['pill']}px;padding:6px 14px;min-height:18px;color:{c['text-1']}}}
#card {{text-align:left;border-radius:{r['lg']}px;padding:14px 16px;background:{c['surface']}}}
#card:hover {{background:{c['surface-hover']};border-color:{c['border-strong']}}}
#send, #stop {{background:{c['primary']};color:{c['text-on-primary']};border:0;border-radius:17px;
  min-width:34px;max-width:34px;min-height:34px;max-height:34px;padding:0;font-size:16px;font-weight:700}}
#send:hover, #stop:hover {{background:{c['primary-hover']}}}
#send:disabled {{background:{c['primary-disabled']}}}
#primary {{background:{c['primary']};color:{c['text-on-primary']};border:0}}
#primary:hover {{background:{c['primary-hover']}}}
#primary:disabled {{background:{c['primary-disabled']};color:{c['text-on-primary']}}}
#shareTitle, #dialogTitle {{{_font('title')}}}
#sectionTitle, #cardTitle {{color:{c['text-1']};{_font('label')}}}
#shareList, #revertList, #linkList {{background:{c['surface']};border:1px solid {c['border']};border-radius:{r['md']}px;padding:4px}}
#shareList::item, #revertList::item, #linkList::item {{padding:4px 2px}}
#extList, #memoryList {{padding:4px 0}}
#extList::item, #memoryList::item {{padding:8px 6px;border-bottom:1px solid {c['border']};color:{c['text-1']}}}
#extList::item:hover, #memoryList::item:hover {{background:{c['surface-hover']}}}
#extList::item:selected, #memoryList::item:selected {{background:{c['surface-selected']};color:{c['text-1']}}}
#memoryList[off="true"]::item {{color:{c['text-3']}}}
#linkCard {{background:{c['surface']};border:1px solid {c['border']};border-radius:{r['md']}px}}
#linkCard QLabel, #linkCard QCheckBox {{background:transparent}}
QRadioButton, QCheckBox {{spacing:8px}}
QCheckBox::indicator, QAbstractItemView::indicator {{width:14px;height:14px;border-radius:{r['xs']}px;
  border:1px solid {c['control']};background:{c['surface']}}}
QRadioButton::indicator {{width:14px;height:14px;border-radius:8px;border:1px solid {c['control']};background:{c['surface']}}}
QCheckBox::indicator:hover, QRadioButton::indicator:hover, QAbstractItemView::indicator:hover,
QCheckBox::indicator:focus, QRadioButton::indicator:focus {{border-color:{c['focus']}}}
QCheckBox::indicator:checked, QAbstractItemView::indicator:checked {{border:1px solid {c['control-on']};background:{c['control-on']};image:url("{check}")}}
QRadioButton::indicator:checked {{border:5px solid {c['control-on']};background:{c['text-on-control']};width:6px;height:6px}}
QCheckBox::indicator:disabled, QRadioButton::indicator:disabled, QAbstractItemView::indicator:disabled {{border-color:{c['border']};background:{c['surface-hover']}}}
QCheckBox::indicator:checked:disabled, QAbstractItemView::indicator:checked:disabled {{border-color:{c['control']};background:{c['control']}}}
QRadioButton::indicator:checked:disabled {{border-color:{c['primary-disabled']};background:{c['surface']}}}
QCheckBox:focus, QRadioButton:focus {{color:{c['accent-text']}}}
QCheckBox:disabled, QRadioButton:disabled {{color:{c['text-3']}}}

QAbstractItemView {{outline:0}}
QListWidget, QTreeWidget, QTreeView, QPlainTextEdit, QTextEdit {{background:{c['surface']};border:1px solid {c['border']};
  border-radius:{r['md']}px;selection-background-color:{c['selection']};selection-color:{c['text-1']}}}
QListWidget:focus, QTreeWidget:focus, QTreeView:focus {{border-color:{c['border-strong']}}}
#shareList::item:focus, #revertList::item:focus, #linkList::item:focus {{background:{c['surface-hover']}}}
QPlainTextEdit:focus, QTextEdit:focus {{border-color:{c['focus']}}}
QPlainTextEdit, QTextEdit {{padding:6px}}
#pasteBox {{{_font('body')}}}
#divider {{color:{c['border']};background:{c['border']};max-height:1px;border:0}}

QLineEdit {{background:{c['surface']};border:1px solid {c['border']};border-radius:{r['md']}px;padding:7px 10px;
  selection-background-color:{c['selection']};selection-color:{c['text-1']}}}
QLineEdit:focus {{border-color:{c['focus']}}}
#side QLineEdit {{background:{c['surface']}}}

QComboBox {{combobox-popup:0;background:transparent;border:0;border-radius:{r['md']}px;padding:5px 22px 5px 9px;
  color:{c['text-2']};{_font('label')}}}
QComboBox:hover {{background:{c['surface-hover']};color:{c['text-1']}}}
QComboBox:disabled {{color:{c['text-3']}}}
QComboBox::drop-down {{border:0;width:18px;subcontrol-origin:padding;subcontrol-position:center right;right:4px}}
QComboBox::down-arrow {{image:url("{chevron}");width:12px;height:12px}}
QFrame#popup {{background:transparent;border:0}}
QComboBox QAbstractItemView {{background:{c['surface']};border:1px solid {c['border']};border-radius:{r['md']}px;
  padding:4px;outline:0;selection-background-color:{c['surface-hover']};selection-color:{c['text-1']}}}
QComboBox QAbstractItemView::item {{padding:3px 8px;border-radius:{r['sm']}px;color:{c['text-2']}}}
QComboBox QAbstractItemView::item:selected {{background:{c['surface-hover']};color:{c['text-1']}}}

#composer {{background:{c['surface']};border:1px solid {c['border']};border-radius:{r['xl']}px}}
#composer QPlainTextEdit {{background:transparent;border:0;padding:0;{_font('body')};
  selection-background-color:{c['selection']};selection-color:{c['text-1']}}}

#hero {{{_font('hero')};letter-spacing:-0.6px}}
#lead {{color:{c['text-2']};{_font('body')}}}
#muted {{color:{c['text-3']};{_font('caption')}}}
#version {{color:{c['text-3']};{_font('caption')};padding:2px 10px 0 10px}}
#updateLink {{color:{c['accent-text']};{_font('caption')};text-align:left;border:none;background:transparent;padding:2px 13px}}
#updateLink:hover {{text-decoration:underline}}
#progress {{color:{c['text-2']};{_font('caption')}}}
#progress[state="busy"] {{color:{c['accent-text']}}}
#progress[state="error"] {{color:{c['danger']}}}

QScrollArea {{border:0;background:{c['bg']}}}
#thread {{background:{c['bg']}}}
#bubble {{background:{c['bubble']};border-radius:{r['xl']}px}}
#clip {{background:{c['surface']};border:1px solid {c['border']};border-radius:15px;padding:0;
  min-width:30px;max-width:30px;min-height:30px;max-height:30px;color:{c['text-2']};font-size:16px}}
#clip:hover {{background:{c['surface-hover']};color:{c['text-1']}}}
#tray, #tray QLabel {{background:transparent}}
#trayThumb, #thumb {{border:1px solid {c['border']};border-radius:{r['md']}px}}
#fileChip {{background:{c['surface']};border:1px solid {c['border']};border-radius:{r['md']}px}}
#fileChip QLabel {{background:transparent}}
#fileChip #ext {{background:{c['text-2']};color:{c['surface']};border-radius:{r['xs']}px;padding:1px 4px;font-size:10px;font-weight:700}}
#chipName {{background:transparent;border:0;padding:0;{_font('label')};text-align:left}}
#chipName:hover {{color:{c['accent-text']}}}
#remove {{background:{c['primary']};color:{c['text-on-primary']};border:0;border-radius:10px;padding:0;
  min-width:20px;max-width:20px;min-height:20px;max-height:20px;font-size:10px}}
#remove:hover {{background:{c['text-2']}}}
#viewer {{background:{c['bg']}}}
#bubble QLabel {{background:transparent}}
#meta {{color:{c['text-3']};{_font('caption')}}}
#role {{color:{c['text-2']};{_font('label')}}}
#report {{background:{c['surface']};border:1px solid {c['border']};border-radius:{r['lg']}px}}
#report QLabel {{background:transparent}}
#report[kind="plan"] {{border-color:{c['accent']};background:{c['accent-soft']}}}
#report[kind="error"] {{border-color:{c['danger']}}}
#body {{{_font('body')};color:{c['text-1']}}}

#notice {{background:{c['accent-soft']};border:1px solid {c['accent']};border-radius:{r['lg']}px}}
#notice QLabel {{background:transparent}}
#notice QPushButton {{background:{c['surface']}}}
#code {{font-family:Menlo,Consolas,monospace;{_font('label')};background:{c['surface']};border:1px solid {c['border']};
  border-radius:{r['sm']}px;padding:6px 10px}}

QScrollBar:vertical {{background:transparent;width:10px;margin:2px}}
QScrollBar::handle:vertical {{background:{c['border-strong']};border-radius:4px;min-height:32px}}
QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical {{height:0}}
QScrollBar::add-page:vertical, QScrollBar::sub-page:vertical {{background:transparent}}
QMessageBox QLabel {{{_font('body')}}}
"""
