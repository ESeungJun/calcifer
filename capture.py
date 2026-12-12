from studio import *
app = QApplication([])
app.setStyle("Fusion")
window = Studio(Path("empty.json"))
window.ensurePolished()
window.grab().save("preview.png")
