"""README 첫 화면(preview.png)을 찍는다: QT_QPA_PLATFORM=offscreen python capture.py"""
from pathlib import Path
from studio import Studio, QApplication, setup

app = QApplication([])
setup(app)
window = Studio(Path("empty.json"))
window.ensurePolished()
window.grab().save("preview.png")
