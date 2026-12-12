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

    def test_diff_off_main_thread(self):
        """화면 밖 비교: 변경 요약과 되돌리기의 비교(diff)·복사(restore)는 화면 스레드에서 하지 않는다."""
        import threading
        import time
        import engine
        import snapshot
        from studio import QMessageBox, QTimer
        app = QApplication.instance() or QApplication([])
        on_main = []
        real_diff, real_restore = snapshot.Snapshot.diff, snapshot.Snapshot.restore

        def spy(real):
            def wrapped(self_):
                on_main.append(threading.current_thread() is threading.main_thread())
                return real(self_)
            return wrapped

        def fake_request(folder, model, effort, context, n, report, run, stop, confirm):
            if confirm("index.html 을 만들게요"):
                (Path(folder)/"index.html").write_text("메뉴", encoding="utf8")
            return True

        real_exec = QMessageBox.exec

        def click(box, label):
            QTimer.singleShot(50, lambda: next(b for b in box.buttons() if b.text() == label).click())
            return real_exec(box)

        with tempfile.TemporaryDirectory() as tmp, \
             patch.object(snapshot.Snapshot, "diff", spy(real_diff)), \
             patch.object(snapshot.Snapshot, "restore", spy(real_restore)), \
             patch.object(engine, "request", fake_request), \
             patch.object(engine, "readiness", return_value=engine.Readiness("ready", "Claude Code")):
            folder = Path(tmp)/"가게"
            folder.mkdir()
            (Path(tmp)/"data").mkdir()
            w = Studio(Path(tmp)/"data"/"t.json")

            def wait(cond):
                end = time.monotonic() + 10
                while not cond() and time.monotonic() < end:
                    app.processEvents()
                    time.sleep(0.02)
                self.assertTrue(cond())

            with patch.object(QFileDialog, "getExistingDirectory", return_value=str(folder)), \
                 patch.object(QMessageBox, "exec", lambda box: click(box, "변경 시작")):
                w.entry.setPlainText("메뉴 만들어 줘")
                w.submit()
                wait(lambda: not w.busy and w.active["messages"][-1][0] == "변경 요약")
            with patch.object(QMessageBox, "exec", lambda box: click(box, "되돌리기")):
                w.undo.click()
                wait(lambda: not w.busy and w.active["messages"][-1][0] == "되돌리기")
            self.assertFalse((folder/"index.html").exists())
            self.assertTrue(on_main and not any(on_main), on_main)
            w.close()

    def test_broken_manifest_does_not_hang(self):
        """사본 목록이 깨져도 변경 요약은 오류 문구로 끝나고 화면이 '진행 중'에 머물지 않는다."""
        import snapshot
        app = QApplication.instance() or QApplication([])
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)/"가게"
            folder.mkdir()
            (Path(tmp)/"data").mkdir()
            w = Studio(Path(tmp)/"data"/"t.json")
            with patch.object(QFileDialog, "getExistingDirectory", return_value=str(folder)):
                w.choose()
            snap = snapshot.take(folder, w.snapshots)
            w.remember(snap)
            (snap.place/"manifest.json").write_text("{망가짐", encoding="utf8")
            body, changed = w.change_report()
            self.assertTrue(body.startswith("바뀐 파일을 비교하지 못했어요"))
            self.assertTrue(changed)
            w.close()
