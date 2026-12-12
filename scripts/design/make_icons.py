"""assets/moru.svg 하나에서 앱 아이콘을 만든다.

만드는 것: assets/moru.png(512, 창·로고), assets/Moru.icns(macOS), assets/Moru.ico(Windows)
사용: python scripts/design/make_icons.py   (SVG 를 고치면 다시 돌려 함께 커밋)
"""
import struct
import sys
from pathlib import Path
from PySide6.QtCore import QBuffer, QByteArray, QIODevice, Qt
from PySide6.QtGui import QGuiApplication, QImage, QPainter
from PySide6.QtSvg import QSvgRenderer

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT/"assets"


def render(renderer, size):
    image = QImage(size, size, QImage.Format_ARGB32)
    image.fill(Qt.transparent)
    painter = QPainter(image)
    painter.setRenderHint(QPainter.Antialiasing)
    painter.setRenderHint(QPainter.SmoothPixmapTransform)
    renderer.render(painter)
    painter.end()
    data = QByteArray()
    buffer = QBuffer(data)
    buffer.open(QIODevice.WriteOnly)
    image.save(buffer, "PNG")
    return bytes(data)


def icns(pngs):
    # PNG 를 담는 icns 항목 형식: 16·32·64·128·256·512·1024
    kinds = {16: b"icp4", 32: b"icp5", 64: b"icp6", 128: b"ic07", 256: b"ic08", 512: b"ic09", 1024: b"ic10"}
    body = b"".join(kinds[s]+struct.pack(">I", len(p)+8)+p for s, p in pngs.items() if s in kinds)
    return b"icns"+struct.pack(">I", len(body)+8)+body


def ico(pngs):
    sizes = [s for s in (16, 24, 32, 48, 64, 128, 256) if s in pngs]
    head = struct.pack("<HHH", 0, 1, len(sizes))
    offset = 6 + 16*len(sizes)
    table, blobs = b"", b""
    for s in sizes:
        data = pngs[s]
        table += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(data), offset+len(blobs))
        blobs += data
    return head+table+blobs


def main():
    app = QGuiApplication.instance() or QGuiApplication(sys.argv[:1])
    renderer = QSvgRenderer(str(ASSETS/"moru.svg"))
    if not renderer.isValid():
        raise SystemExit("assets/moru.svg 를 읽지 못했어요")
    pngs = {s: render(renderer, s) for s in (16, 24, 32, 48, 64, 128, 256, 512, 1024)}
    (ASSETS/"moru.png").write_bytes(pngs[512])
    (ASSETS/"Moru.icns").write_bytes(icns(pngs))
    (ASSETS/"Moru.ico").write_bytes(ico(pngs))
    print("ok", *(p.name for p in sorted(ASSETS.glob("[mM]oru.*"))))
    del app


if __name__ == "__main__":
    main()
