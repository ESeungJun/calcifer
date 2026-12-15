# -*- coding: utf-8 -*-
"""Moru 문서 만들기 도우미(이슈 139). 파이썬 표준 라이브러리만 쓴다(인터넷이 막혀 패키지를 깔 수 없다).

Moru 가 `python3 -I -B -c "<이 파일>\n_main()"` 로 돌리고, 표준 입력으로 JSON 명세를 준다. AI 가 쓴 코드는 돌지 않는다.
    {"target": "<Moru 가 확인한 절대 경로>", "file": "가격표.xlsx", "sheets": [{"name": "메뉴", "rows": [["이름", "가격"], ["라떼", 4500]]}]}
    {"target": ..., "file": "안내문.docx", "blocks": [["h1", "제목"], ["p", "글"], ["li", "목록 한 줄"], ["table", [["이름", "가격"]]]]}
    {"target": ..., "file": "발표.pptx", "slides": [{"title": "제목", "lines": ["줄 하나"]}]}
    {"target": ..., "file": "안내문.pdf", "blocks": [...]}   # 워드와 같은 목록, A4, 한글 가능

표의 첫 줄은 머리줄로 굵게 보인다. 실패하면 까닭 한 줄을 표준 오류에 쓰고 1 로 끝난다.
"""
import json
import math
import os
import sys
import tempfile
import zipfile
from xml.sax.saxutils import escape as _esc

__all__ = ["excel", "word", "slides", "pdf"]


def _x(value):
    """XML 글자(제어 문자는 뺀다)"""
    text = "" if value is None else str(value)
    text = "".join(c for c in text if c in "\t\n" or ord(c) >= 32)
    return _esc(text, {'"': "&quot;"})


def _ready(path):
    """경로면 폴더를 만들어 둔다. 열린 파일(_main 이 만든 임시 파일)이면 그대로 쓴다"""
    if not hasattr(path, "write"):
        os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    return path


def _zip(path, parts):
    with zipfile.ZipFile(_ready(path), "w", zipfile.ZIP_DEFLATED) as z:
        for name, body in parts:
            z.writestr(name, body)
    return path


_HEAD = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
_PKG = "http://schemas.openxmlformats.org/package/2006/relationships"
_CT = "http://schemas.openxmlformats.org/package/2006/content-types"


def _types(overrides):
    items = "".join('<Override PartName="%s" ContentType="%s"/>' % o for o in overrides)
    return (_HEAD + '<Types xmlns="%s"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
            '<Default Extension="xml" ContentType="application/xml"/>%s</Types>') % (_CT, items)


def _rels(items):
    body = "".join('<Relationship Id="%s" Type="%s/%s" Target="%s"/>' % (i, _REL, t, target) for i, t, target in items)
    return _HEAD + '<Relationships xmlns="%s">%s</Relationships>' % (_PKG, body)


def _rows(rows):
    return [list(r) if isinstance(r, (list, tuple)) else [r] for r in (rows or [])]


# ---------------------------------------------------------------- 엑셀

def _col(n):
    s = ""
    n += 1
    while n:
        n, r = divmod(n - 1, 26)
        s = chr(65 + r) + s
    return s


def _wide(text):
    return sum(2 if ord(c) > 0x2E7F else 1 for c in str(text))


def _sheet_name(name, used):
    clean = "".join("_" if c in '[]:*?/\\' else c for c in str(name or "시트")).strip("'")[:31] or "시트"
    base, n = clean, 2
    while clean.lower() in used:
        tail = " (%d)" % n
        clean = base[: 31 - len(tail)] + tail
        n += 1
    used.add(clean.lower())
    return clean


def excel(path, sheets):
    """sheets: {"시트 이름": [[칸, ...], ...]} 또는 [("시트 이름", 줄 목록), ...]. 숫자는 숫자 칸으로 들어간다."""
    items = list(sheets.items()) if isinstance(sheets, dict) else list(sheets)
    if not items:
        items = [("시트1", [])]
    used, names, parts = set(), [], []
    for i, (name, rows) in enumerate(items, 1):
        names.append(_sheet_name(name, used))
        rows = _rows(rows)
        widths = {}
        out = []
        for r, row in enumerate(rows, 1):
            cells = []
            for c, value in enumerate(row):
                if value is None or value == "":
                    continue
                # 숫자가 아닌 숫자(NaN·무한)는 엑셀이 복구 창을 띄우므로 빈 칸으로 둔다
                if isinstance(value, float) and not math.isfinite(value):
                    continue
                ref = "%s%d" % (_col(c), r)
                style = ' s="1"' if r == 1 else ""
                widths[c] = max(widths.get(c, 0), _wide(value))
                if isinstance(value, (int, float)) and not isinstance(value, bool):
                    cells.append('<c r="%s"%s><v>%s</v></c>' % (ref, style, value))
                else:
                    cells.append('<c r="%s" t="inlineStr"%s><is><t xml:space="preserve">%s</t></is></c>' % (ref, style, _x(value)))
            out.append('<row r="%d">%s</row>' % (r, "".join(cells)))
        cols = "".join('<col min="%d" max="%d" width="%d" customWidth="1"/>' % (c + 1, c + 1, min(60, max(8, w + 2)))
                       for c, w in sorted(widths.items()))
        cols = "<cols>%s</cols>" % cols if cols else ""
        parts.append(("xl/worksheets/sheet%d.xml" % i, _HEAD +
                      '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">%s<sheetData>%s</sheetData></worksheet>'
                      % (cols, "".join(out))))
    n = len(names)
    book = "".join('<sheet name="%s" sheetId="%d" r:id="rId%d"/>' % (_x(nm), i, i) for i, nm in enumerate(names, 1))
    styles = (_HEAD + '<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">'
              '<fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts>'
              '<fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills>'
              '<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>'
              '<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>'
              '<cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>'
              '<xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/></cellXfs></styleSheet>')
    sheet_type = "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"
    return _zip(path, [
        ("[Content_Types].xml", _types(
            [("/xl/workbook.xml", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"),
             ("/xl/styles.xml", "application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml")]
            + [("/xl/worksheets/sheet%d.xml" % i, sheet_type) for i in range(1, n + 1)])),
        ("_rels/.rels", _rels([("rId1", "officeDocument", "xl/workbook.xml")])),
        ("xl/workbook.xml", _HEAD + '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="%s"><sheets>%s</sheets></workbook>' % (_REL, book)),
        ("xl/_rels/workbook.xml.rels", _rels([("rId%d" % i, "worksheet", "worksheets/sheet%d.xml" % i) for i in range(1, n + 1)]
                                              + [("rId%d" % (n + 1), "styles", "styles.xml")])),
        ("xl/styles.xml", styles),
    ] + parts)


# ---------------------------------------------------------------- 워드

_W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
# 한글 글꼴: 만든 컴퓨터에 있는 기본 고딕(없으면 여는 프로그램이 비슷한 글꼴로 바꾼다)
_KO = "Apple SD Gothic Neo" if sys.platform == "darwin" else "Malgun Gothic"
_FONT = '<w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="%s"/>' % _KO


def _run(text, size, bold=False):
    pieces = str(text).split("\n")
    body = "<w:br/>".join('<w:t xml:space="preserve">%s</w:t>' % _x(p) for p in pieces)
    return '<w:r><w:rPr>%s%s<w:sz w:val="%d"/><w:szCs w:val="%d"/></w:rPr>%s</w:r>' % (
        _FONT, "<w:b/>" if bold else "", size, size, body)


def _para(text, size=22, bold=False, before=0, after=120, indent=""):
    return '<w:p><w:pPr><w:spacing w:before="%d" w:after="%d"/>%s</w:pPr>%s</w:p>' % (before, after, indent, _run(text, size, bold))


def _blocks(blocks):
    for b in blocks or []:
        if isinstance(b, str):
            yield "p", b
        else:
            kind, value = (list(b) + [""])[:2]
            yield str(kind).lower(), value


def word(path, blocks):
    """blocks: [("h1"|"h2"|"p"|"li", 글) 또는 ("table", [[칸, ...], ...]), ...]"""
    body = []
    for kind, value in _blocks(blocks):
        if kind == "h1":
            body.append(_para(value, 36, True, 240, 160))
        elif kind == "h2":
            body.append(_para(value, 28, True, 200, 120))
        elif kind == "li":
            body.append(_para("• " + str(value), indent='<w:ind w:left="360" w:hanging="240"/>', after=60))
        elif kind == "table":
            rows = _rows(value)
            cols = max((len(r) for r in rows), default=0)
            if not cols:
                continue
            grid = "".join('<w:gridCol w:w="%d"/>' % (9000 // cols) for _ in range(cols))
            line = '<w:%s w:val="single" w:sz="4" w:space="0" w:color="999999"/>'
            borders = "".join(line % s for s in ("top", "left", "bottom", "right", "insideH", "insideV"))
            trs = []
            for r, row in enumerate(rows):
                tcs = "".join('<w:tc><w:tcPr><w:tcW w:w="%d" w:type="dxa"/></w:tcPr><w:p>%s</w:p></w:tc>'
                              % (9000 // cols, _run("" if c is None else c, 20, r == 0)) for c in list(row) + [""] * (cols - len(row)))
                trs.append("<w:tr>%s</w:tr>" % tcs)
            body.append('<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/><w:tblBorders>%s</w:tblBorders></w:tblPr>'
                        '<w:tblGrid>%s</w:tblGrid>%s</w:tbl>' % (borders, grid, "".join(trs)))
            body.append(_para("", after=0))
        else:
            body.append(_para(value))
    sect = ('<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" '
            'w:left="1440" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr>')
    doc = _HEAD + '<w:document xmlns:w="%s"><w:body>%s<w:p/>%s</w:body></w:document>' % (_W, "".join(body), sect)
    return _zip(path, [
        ("[Content_Types].xml", _types([("/word/document.xml",
                                         "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml")])),
        ("_rels/.rels", _rels([("rId1", "officeDocument", "word/document.xml")])),
        ("word/document.xml", doc),
    ])


# ---------------------------------------------------------------- 파워포인트

_A = "http://schemas.openxmlformats.org/drawingml/2006/main"
_P = "http://schemas.openxmlformats.org/presentationml/2006/main"
_NS = 'xmlns:a="%s" xmlns:r="%s" xmlns:p="%s"' % (_A, _REL, _P)
_GROUP = ('<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
          '<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>')


def _theme():
    colors = [("dk1", '<a:sysClr val="windowText" lastClr="000000"/>'), ("lt1", '<a:sysClr val="window" lastClr="FFFFFF"/>'),
              ("dk2", '<a:srgbClr val="1F2937"/>'), ("lt2", '<a:srgbClr val="F3F4F6"/>')]
    colors += [("accent%d" % i, '<a:srgbClr val="%s"/>' % c) for i, c in
               enumerate(["2F6FEB", "E8833A", "2F7D4F", "B54646", "7C5CC4", "3A8FA8"], 1)]
    colors += [("hlink", '<a:srgbClr val="2F6FEB"/>'), ("folHlink", '<a:srgbClr val="7C5CC4"/>')]
    clr = "".join("<a:%s>%s</a:%s>" % (n, v, n) for n, v in colors)
    font = '<a:latin typeface="Arial"/><a:ea typeface=""/><a:cs typeface=""/>'
    solid = '<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>'
    line = '<a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>'
    return (_HEAD + '<a:theme xmlns:a="%s" name="Moru"><a:themeElements><a:clrScheme name="Moru">%s</a:clrScheme>'
            '<a:fontScheme name="Moru"><a:majorFont>%s</a:majorFont><a:minorFont>%s</a:minorFont></a:fontScheme>'
            '<a:fmtScheme name="Moru"><a:fillStyleLst>%s</a:fillStyleLst><a:lnStyleLst>%s</a:lnStyleLst>'
            '<a:effectStyleLst>%s</a:effectStyleLst><a:bgFillStyleLst>%s</a:bgFillStyleLst></a:fmtScheme>'
            '</a:themeElements></a:theme>') % (_A, clr, font, font, solid * 3, line * 3,
                                               "<a:effectStyle><a:effectLst/></a:effectStyle>" * 3, solid * 3)


def _box(sid, name, x, y, cx, cy, paras):
    return ('<p:sp><p:nvSpPr><p:cNvPr id="%d" name="%s"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
            '<p:spPr><a:xfrm><a:off x="%d" y="%d"/><a:ext cx="%d" cy="%d"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr>'
            '<p:txBody><a:bodyPr wrap="square"><a:normAutofit/></a:bodyPr><a:lstStyle/>%s</p:txBody></p:sp>') % (sid, name, x, y, cx, cy, paras)


def _ppara(text, size, bold=False, bullet=False):
    ppr = ('<a:pPr marL="228600" indent="-228600"><a:buFont typeface="Arial"/><a:buChar char="•"/></a:pPr>' if bullet
           else "<a:pPr><a:buNone/></a:pPr>")
    run = ('<a:r><a:rPr lang="ko-KR" sz="%d" b="%d"><a:latin typeface="Arial"/><a:ea typeface="%s"/></a:rPr>'
           '<a:t>%s</a:t></a:r>') % (size, 1 if bold else 0, _KO, _x(text))
    return "<a:p>%s%s</a:p>" % (ppr, run)


def slides(path, pages):
    """pages: [{"title": 제목, "lines": [글머리 줄, ...]}, ...] (16:9)"""
    pages = list(pages or []) or [{"title": "", "lines": []}]
    n = len(pages)
    parts = []
    for i, page in enumerate(pages, 1):
        page = page if isinstance(page, dict) else {"title": str(page)}
        title = _box(2, "제목", 457200, 365760, 11277600, 1143000, _ppara(page.get("title", ""), 3600, True))
        lines = [str(t) for t in page.get("lines", []) or []]
        body = _box(3, "내용", 457200, 1645920, 11277600, 4754880,
                    "".join(_ppara(t, 2000, bullet=True) for t in lines) or "<a:p/>")
        parts.append(("ppt/slides/slide%d.xml" % i, _HEAD + '<p:sld %s><p:cSld><p:spTree>%s%s%s</p:spTree></p:cSld>'
                      '<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>' % (_NS, _GROUP, title, body)))
        parts.append(("ppt/slides/_rels/slide%d.xml.rels" % i, _rels([("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml")])))
    ids = "".join('<p:sldId id="%d" r:id="rId%d"/>' % (255 + i, i + 2) for i in range(1, n + 1))
    pres = (_HEAD + '<p:presentation %s><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst>'
            '<p:sldIdLst>%s</p:sldIdLst><p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/>'
            '</p:presentation>') % (_NS, ids)
    cmap = ('<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" '
            'accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>')
    master = (_HEAD + '<p:sldMaster %s><p:cSld><p:bg><p:bgPr><a:solidFill><a:schemeClr val="bg1"/></a:solidFill>'
              '<a:effectLst/></p:bgPr></p:bg><p:spTree>%s</p:spTree></p:cSld>%s'
              '<p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst></p:sldMaster>') % (_NS, _GROUP, cmap)
    layout = (_HEAD + '<p:sldLayout %s type="blank" preserve="1"><p:cSld name="빈 화면"><p:spTree>%s</p:spTree></p:cSld>'
              '<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>') % (_NS, _GROUP)
    pml = "application/vnd.openxmlformats-officedocument.presentationml."
    return _zip(path, [
        ("[Content_Types].xml", _types(
            [("/ppt/presentation.xml", pml + "presentation.main+xml"),
             ("/ppt/slideMasters/slideMaster1.xml", pml + "slideMaster+xml"),
             ("/ppt/slideLayouts/slideLayout1.xml", pml + "slideLayout+xml"),
             ("/ppt/theme/theme1.xml", "application/vnd.openxmlformats-officedocument.theme+xml"),
             ("/ppt/presProps.xml", pml + "presProps+xml"),
             ("/ppt/viewProps.xml", pml + "viewProps+xml"),
             ("/ppt/tableStyles.xml", pml + "tableStyles+xml")]
            + [("/ppt/slides/slide%d.xml" % i, pml + "slide+xml") for i in range(1, n + 1)])),
        ("_rels/.rels", _rels([("rId1", "officeDocument", "ppt/presentation.xml")])),
        ("ppt/presentation.xml", pres),
        ("ppt/_rels/presentation.xml.rels", _rels([("rId1", "slideMaster", "slideMasters/slideMaster1.xml"),
                                                   ("rId2", "theme", "theme/theme1.xml")]
                                                  + [("rId%d" % (i + 2), "slide", "slides/slide%d.xml" % i) for i in range(1, n + 1)]
                                                  + [("rId%d" % (n + 3), "presProps", "presProps.xml"),
                                                     ("rId%d" % (n + 4), "viewProps", "viewProps.xml"),
                                                     ("rId%d" % (n + 5), "tableStyles", "tableStyles.xml")])),
        ("ppt/presProps.xml", _HEAD + "<p:presentationPr %s/>" % _NS),
        ("ppt/viewProps.xml", _HEAD + "<p:viewPr %s/>" % _NS),
        ("ppt/tableStyles.xml", _HEAD + '<a:tblStyleLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
                                         'def="{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}"/>'),
        ("ppt/slideMasters/slideMaster1.xml", master),
        ("ppt/slideMasters/_rels/slideMaster1.xml.rels", _rels([("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml"),
                                                                ("rId2", "theme", "../theme/theme1.xml")])),
        ("ppt/slideLayouts/slideLayout1.xml", layout),
        ("ppt/slideLayouts/_rels/slideLayout1.xml.rels", _rels([("rId1", "slideMaster", "../slideMasters/slideMaster1.xml")])),
        ("ppt/theme/theme1.xml", _theme()),
    ] + parts)


# ---------------------------------------------------------------- PDF
# 한글은 PDF 읽기 프로그램이 가진 한국어 글꼴(Adobe-Korea1)로 그린다. 글꼴을 파일에 넣지 않아 작고, 패키지가 필요 없다.

_PAGE_W, _PAGE_H, _MARGIN = 595, 842, 56


def _unit(c):
    return 0.5 if 32 <= ord(c) < 127 else 1.0


def _wrap(text, size, width):
    # 바꿔 그릴 글자로 먼저 바꿔야 줄 폭이 맞는다(예: ™ 한 글자 → (TM) 네 글자)
    text = _plain(str(text))
    lines = []
    for raw in text.split("\n"):
        line, w, last_space = "", 0.0, -1
        for c in raw:
            cw = _unit(c) * size
            if w + cw > width and line:
                if last_space > 0:
                    lines.append(line[:last_space])
                    line = line[last_space + 1:]
                else:
                    lines.append(line)
                    line = ""
                w = sum(_unit(x) * size for x in line)
                last_space = line.rfind(" ")
            if c == " ":
                last_space = len(line)
            line += c
            w += cw
        lines.append(line)
    return lines


# 한국어 PDF 글꼴은 영문·한글·한자만 믿을 수 있다. 그 밖의 기호(·・―□ 등)는 글꼴 목록에 있어도
# PDF 프로그램이 엉뚱한 글자로 그리는 일이 있어(미리보기에서 ·가 ∬로) 비슷한 영문 글자로 바꾼다. 없으면 ?
_SWAP = {"✓": "V", "✔": "V", "✗": "X", "✘": "X", "☐": "[ ]", "☑": "[V]", "☒": "[X]", "□": "[ ]", "■": "[V]",
         "©": "(c)", "®": "(R)", "™": "(TM)", "–": "-", "—": "-", "―": "-", "─": "-", "•": "-", "·": "-", "…": "...",
         "‘": "'", "’": "'", "“": '"', "”": '"', "×": "x", "₩": "W", "￦": "W", "℃": "C", "→": "->", "←": "<-",
         "\u00a0": " ", "\u3000": " ", "\t": "    "}


def _drawable(c):
    o = ord(c)
    if 0xAC00 <= o <= 0xD7A3 or 0x3131 <= o <= 0x318E or 0x4E00 <= o <= 0x9FFF:
        try:
            c.encode("euc_kr")
            return True
        except UnicodeEncodeError:
            return False
    return 32 <= o < 127


def _plain(text):
    """PDF 글꼴로 그릴 수 있는 글자만 남긴다(줄바꿈은 그대로)"""
    return "".join(c if c == "\n" or _drawable(c) else _SWAP.get(c, "?") for c in text)


def _hex(text):
    text = _plain(text)
    return "".join("%04X" % ord(c) for c in text)


def pdf(path, blocks):
    """blocks: word 와 같은 목록. A4 세로, 표는 칸을 띄어 한 줄로 그린다."""
    width = _PAGE_W - 2 * _MARGIN
    pages, ops, y = [], [], _PAGE_H - _MARGIN

    def put(text, size, indent=0.0, gap=0.4, first=""):
        nonlocal ops, y
        wrapped = _wrap(text, size, width - indent - _unit(" ") * size * len(first))
        for i, line in enumerate(wrapped):
            if y - size < _MARGIN:
                pages.append(ops)
                ops, y = [], _PAGE_H - _MARGIN
            y -= size * 1.35
            lead = first if i == 0 else " " * len(first)
            ops.append("BT /F1 %d Tf %.1f %.1f Td <%s> Tj ET" % (size, _MARGIN + indent, y, _hex(lead + line)))
        y -= size * gap

    for kind, value in _blocks(blocks):
        if kind == "h1":
            y -= 6
            put(value, 20, gap=0.5)
        elif kind == "h2":
            y -= 4
            put(value, 15, gap=0.4)
        elif kind == "li":
            put(value, 11, indent=12, gap=0.2, first="- ")
        elif kind == "table":
            rows = _rows(value)
            for r, row in enumerate(rows):
                put("    ".join("" if c is None else str(c) for c in row), 10, gap=0.1)
                if r == 0 and len(rows) > 1:
                    put("-" * int(width / 5.5), 10, gap=0.1)
            y -= 6
        else:
            put(value, 11, gap=0.6)
    pages.append(ops)

    objs = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        None,  # 쪽 목록은 쪽 번호를 안 뒤에 채운다
        "<< /Type /Font /Subtype /Type0 /BaseFont /HYGoThic-Medium /Encoding /UniKS-UCS2-H /DescendantFonts [4 0 R] >>",
        "<< /Type /Font /Subtype /CIDFontType0 /BaseFont /HYGoThic-Medium "
        "/CIDSystemInfo << /Registry (Adobe) /Ordering (Korea1) /Supplement 1 >> /FontDescriptor 5 0 R /DW 1000 /W [1 95 500] >>",
        "<< /Type /FontDescriptor /FontName /HYGoThic-Medium /Flags 6 /FontBBox [-6 -145 1003 880] /ItalicAngle 0 "
        "/Ascent 880 /Descent -120 /CapHeight 880 /StemV 93 >>",
    ]
    kids = []
    for page_ops in pages:
        stream = "\n".join(page_ops)
        objs.append("<< /Length %d >>\nstream\n%s\nendstream" % (len(stream), stream))
        objs.append("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 %d %d] /Resources << /Font << /F1 3 0 R >> >> /Contents %d 0 R >>"
                    % (_PAGE_W, _PAGE_H, len(objs)))
        kids.append("%d 0 R" % len(objs))
    objs[1] = "<< /Type /Pages /Kids [%s] /Count %d >>" % (" ".join(kids), len(kids))
    out = bytearray(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")
    offsets = []
    for i, body in enumerate(objs, 1):
        offsets.append(len(out))
        out += ("%d 0 obj\n%s\nendobj\n" % (i, body)).encode("ascii")
    xref = len(out)
    out += ("xref\n0 %d\n0000000000 65535 f \n" % (len(objs) + 1)).encode("ascii")
    out += "".join("%010d 00000 n \n" % o for o in offsets).encode("ascii")
    out += ("trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objs) + 1, xref)).encode("ascii")
    if hasattr(_ready(path), "write"):
        path.write(bytes(out))
    else:
        with open(path, "wb") as f:
            f.write(bytes(out))
    return path


# ---------------------------------------------------------------- Moru 가 부르는 곳

def _main():
    """표준 입력의 명세로 문서 하나를 만든다. 같은 폴더의 임시 파일에 쓴 뒤 바꿔 넣어 반쯤 쓴 파일이 남지 않게 한다."""
    spec = json.loads(sys.stdin.buffer.read().decode("utf-8"))
    target = spec["target"]
    ext = os.path.splitext(target)[1].lower()
    # 임시 파일은 이름을 미리 알 수 없게, 링크를 따라가지 않고 새로 만든다(mkstemp: O_CREAT|O_EXCL).
    # 정해진 이름이면 AI 가 그 이름으로 폴더 밖을 가리키는 링크를 미리 두어 밖의 파일을 덮어쓰게 할 수 있다
    fd, tmp = tempfile.mkstemp(dir=os.path.dirname(target), prefix=".moru-만드는중-", suffix=ext)
    try:
        with os.fdopen(fd, "w+b") as out:
            _build(out, ext, spec)
        os.chmod(tmp, 0o644)
        os.replace(tmp, target)
    except Exception as e:  # 까닭을 한 줄로 알리고 끝낸다
        try:
            os.remove(tmp)
        except OSError:
            pass
        sys.stderr.buffer.write(("%s: %s\n" % (type(e).__name__, e)).encode("utf-8"))
        sys.exit(1)


def _build(out, ext, spec):
    """명세를 열린 파일 out 에 쓴다"""
    if ext == ".xlsx":
        sheets = spec.get("sheets") or []
        if isinstance(sheets, dict):
            items = list(sheets.items())
        else:
            items = [(s.get("name") or "시트%d" % i, s.get("rows") or []) if isinstance(s, dict) else ("시트%d" % i, s)
                     for i, s in enumerate(sheets, 1)]
        excel(out, items)
    elif ext == ".docx":
        word(out, spec.get("blocks") or [])
    elif ext == ".pdf":
        pdf(out, spec.get("blocks") or [])
    elif ext == ".pptx":
        slides(out, spec.get("slides") or [])
    else:
        raise ValueError("모르는 형식 " + ext)
