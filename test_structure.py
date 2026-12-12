"""설계서 구조 규칙을 막는 시험(docs/RULES.md S1·S2)."""
import ast
import unittest
from pathlib import Path

ROOT = Path(__file__).parent
SOURCES = [p for p in ROOT.glob("*.py") if not p.name.startswith("test_")] + [ROOT/"moru.pyw"]


def imports(path):
    names = set()
    for node in ast.walk(ast.parse(path.read_text(encoding="utf8"))):
        if isinstance(node, ast.Import):
            names.update(a.name.split(".")[0] for a in node.names)
        elif isinstance(node, ast.ImportFrom) and node.module:
            names.add(node.module.split(".")[0])
    return names


class Structure(unittest.TestCase):
    def test_engine_has_no_ui(self):
        """S1: 화면이 아닌 모듈(engine 등)은 PySide6 를 가져오지 않는다."""
        for path in SOURCES:
            if path.name in ("studio.py", "filepanel.py", "attachui.py", "sharebox.py", "connectbox.py", "settingsbox.py", "extbox.py", "capture.py", "moru.pyw"):
                continue
            self.assertNotIn("PySide6", imports(path), path.name)

    def test_cli_only_in_engine(self):
        """S2: AI CLI(subprocess) 호출은 engine.py 한 곳에서만 한다."""
        for path in SOURCES:
            if path.name in ("engine.py", "mcpprobe.py"):  # mcpprobe: 사용자가 붙여 넣은 MCP 서버만 켜 본다(설계서 S2)
                continue
            self.assertNotIn("subprocess", imports(path), path.name)

    def test_records_only_in_store(self):
        """S5: 대화 기록 파일(json) 읽기·쓰기는 store.py 한 곳에서만 한다."""
        for name in ("studio.py", "moru.pyw"):
            self.assertNotIn("json", imports(ROOT/name), name)


if __name__ == "__main__":
    unittest.main()
