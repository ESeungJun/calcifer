import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from studio import Studio, QApplication, QFileDialog


class Screen(unittest.TestCase):
    def test_draft(self):
        app = QApplication.instance() or QApplication([])
        with tempfile.TemporaryDirectory() as tmp:
            db = Path(tmp)/"test.json"
            w = Studio(db)
            w.entry.setPlainText("처음")
            with patch.object(QFileDialog, "getExistingDirectory", return_value=tmp):
                w.choose()
                self.assertEqual(w.entry.toPlainText(), "처음")
                w.choose()
            self.assertFalse(w.entry.toPlainText())
            w.entry.setPlainText("새 대화")
            w.list.setCurrentRow(1)
            self.assertEqual(w.entry.toPlainText(), "처음")
            w.close()
            other = Studio(db)
            self.assertEqual(other.entry.toPlainText(), "새 대화")
            other.close()


class Database(unittest.TestCase):
    def test_migrate_old_folder(self):
        """옛 기록 옮기기: MoruStudio 폴더만 있으면 Moru 로 옮겨 기록을 잃지 않는다."""
        from studio import database
        with tempfile.TemporaryDirectory() as tmp:
            old = Path(tmp)/"MoruStudio"
            old.mkdir()
            (old/"sessions.json").write_text("[]", encoding="utf8")
            db = database(Path(tmp))
            self.assertEqual(db, Path(tmp)/"Moru"/"sessions.json")
            self.assertTrue(db.exists())
            self.assertFalse(old.exists())

    def test_keep_new_folder(self):
        """두 폴더가 다 있으면 새 폴더를 쓰고 옛 폴더는 건드리지 않는다."""
        from studio import database
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp)/"MoruStudio").mkdir()
            (Path(tmp)/"Moru").mkdir()
            self.assertEqual(database(Path(tmp)), Path(tmp)/"Moru"/"sessions.json")
            self.assertTrue((Path(tmp)/"MoruStudio").exists())


class Thread(unittest.TestCase):
    def test_kinds(self):
        """내 요청은 말풍선+설정, 변경 계획·오류는 보고 카드로 보인다."""
        from studio import Thread as View, QFrame, QLabel
        app = QApplication.instance() or QApplication([])
        view = View()
        view.add("나   ·   Claude Code   /   기본 모델   /   자동", "메뉴판 만들어 줘")
        view.add("변경 계획", "index.html 을 만들어요")
        view.add("오류", "로그인을 확인하세요")
        view.add("답변", "좋아요")
        texts = [w.text() for w in view.widget().findChildren(QLabel)]
        self.assertIn("Claude Code, 기본 모델, 자동", texts)
        kinds = [f.property("kind") for f in view.widget().findChildren(QFrame, "report")]
        self.assertEqual(kinds, ["plan", "error"])
        self.assertEqual(len(view.widget().findChildren(QFrame, "bubble")), 1)
        view.clear()
        app.processEvents()
        self.assertEqual(view.column.count(), 1)
