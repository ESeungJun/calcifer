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


class Notice(unittest.TestCase):
    def test_notice_blocks_send(self):
        """안내 띠: 로그인이 필요하면 띠가 보이고 보내기를 눌러도 요청이 시작되지 않는다."""
        import engine
        app = QApplication.instance() or QApplication([])
        with tempfile.TemporaryDirectory() as tmp, \
             patch.object(engine, "readiness", return_value=engine.Readiness("logged_out", "Claude Code")):
            w = Studio(Path(tmp)/"t.json")
            for _ in range(50):
                app.processEvents()
                if w.ready:
                    break
                import time; time.sleep(0.02)
            self.assertEqual(w.ready.state, "logged_out")
            self.assertFalse(w.notice_box.isHidden())
            self.assertEqual(w.notice_code.text(), "claude auth login")
            w.entry.setPlainText("안녕")
            with patch.object(QFileDialog, "getExistingDirectory", return_value=tmp) as pick:
                w.submit()
                pick.assert_not_called()
            self.assertFalse(w.busy)
            w.ready = engine.Readiness("ready", "Claude Code")
            w.describe()
            self.assertTrue(w.notice_box.isHidden())
            w.close()


class Undo(unittest.TestCase):
    def test_new_snapshot_drops_other_sessions(self):
        """같은 폴더의 다른 대화에 남은 사본은 새 변경을 기억할 때 지운다(오래된 사본으로 새 변경까지 되돌리지 않게)."""
        import snapshot
        app = QApplication.instance() or QApplication([])
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)/"가게"
            folder.mkdir()
            (folder/"a.txt").write_text("1", encoding="utf8")
            (Path(tmp)/"data").mkdir()  # 실제 앱은 database() 가 기록 폴더를 만든다
            w = Studio(Path(tmp)/"data"/"t.json")
            with patch.object(QFileDialog, "getExistingDirectory", return_value=str(folder)):
                w.choose()
                old = snapshot.take(folder, w.snapshots)
                w.remember(old)
                w.choose()
            w.list.setCurrentRow(0)
            new = snapshot.take(folder, w.snapshots)
            w.remember(new)
            self.assertFalse(old.exists())
            self.assertNotIn("snapshot", w.sessions[1])
            self.assertTrue(w.last_change())
            w.close()
