import json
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
            w.focus(1)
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
            w.focus(0)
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
            body, changed, _files = w.change_report()
            self.assertTrue(body.startswith("바뀐 파일을 비교하지 못했어요"))
            self.assertTrue(changed)
            w.close()


def visible(w):
    """목록에 보이는 [(묶음 폴더 이름, [대화 제목…])]."""
    out = []
    for g in range(w.chats.topLevelItemCount()):
        group = w.chats.topLevelItem(g)
        if group.isHidden():
            continue
        titles = [group.child(c).text(0).strip() for c in range(group.childCount())
                  if not group.child(c).isHidden()]
        out.append((Path(group.data(0, w.FOLDER)).name, titles))
    return out


class Groups(unittest.TestCase):
    def setUp(self):
        self.app = QApplication.instance() or QApplication([])
        self.tmp = tempfile.TemporaryDirectory()
        base = Path(self.tmp.name)
        self.menu, self.memo = str(base/"메뉴"), str(base/"메모")
        for f in (self.menu, self.memo):
            Path(f).mkdir()
        db = base/"t.json"
        db.write_text(json.dumps([
            dict(folder=self.menu, title="가격 넣기", messages=[], count=0),
            dict(folder=self.memo, title="회의 정리", messages=[], count=0),
            dict(folder=self.menu, title="메뉴 만들기", messages=[], count=0),
        ], ensure_ascii=False), encoding="utf8")
        self.w = Studio(db)

    def tearDown(self):
        self.w.close()
        self.tmp.cleanup()

    def test_groups_by_folder(self):
        """같은 폴더의 대화가 한 묶음에 모이고, 최근 대화가 있는 묶음이 위에 와요."""
        self.assertEqual(visible(self.w), [("메뉴", ["가격 넣기", "메뉴 만들기"]), ("메모", ["회의 정리"])])
        self.assertEqual(self.w.chats.topLevelItem(0).text(1), "2")
        self.assertIs(self.w.active, self.w.sessions[0])

    def test_select_and_collapse(self):
        """대화를 누르면 그 대화가 열리고, 묶음 머리를 누르면 접혀요. 다시 그려도 접힌 채예요."""
        menu = self.w.chats.topLevelItem(0)
        self.w.chats.setCurrentItem(menu.child(1))
        self.assertEqual(self.w.active["title"], "메뉴 만들기")
        self.w.chats.setCurrentItem(menu)  # 머리는 대화를 바꾸지 않아요
        self.assertEqual(self.w.active["title"], "메뉴 만들기")
        memo = self.w.chats.topLevelItem(1)
        self.w.group_clicked(memo, 0)
        self.assertFalse(memo.isExpanded())
        self.w.refresh(2)
        self.assertFalse(self.w.chats.topLevelItem(1).isExpanded())
        self.assertTrue(self.w.chats.topLevelItem(1).text(0).startswith("▸"))

    def test_search_keeps_groups(self):
        """검색하면 묶음은 두고 맞는 대화만 보이고, 맞는 게 없는 묶음은 숨어요."""
        self.w.search.setText("메뉴 만")
        self.assertEqual(visible(self.w), [("메뉴", ["메뉴 만들기"])])
        self.w.search.setText("메모")  # 폴더 이름도 찾아요
        self.assertEqual(visible(self.w), [("메모", ["회의 정리"])])
        self.w.search.clear()
        self.assertEqual(len(visible(self.w)), 2)

    def test_new_chat_from_group(self):
        """묶음의 ＋를 누르면 그 폴더로 새 대화가 생기고 바로 열려요."""
        self.w.group_clicked(self.w.chats.topLevelItem(1), 2)
        self.assertEqual(self.w.active["folder"], self.memo)
        self.assertEqual(self.w.active["title"], "새 대화")
        self.assertEqual(visible(self.w)[0], ("메모", ["새 대화", "회의 정리"]))

    def test_busy_blocks_new_chat(self):
        """작업 중에는 ＋로 새 대화를 만들지 않아요."""
        self.w.controls(True)
        self.w.group_clicked(self.w.chats.topLevelItem(1), 2)
        self.assertEqual(len(self.w.sessions), 3)
        self.w.controls(False)

    def test_keyboard_fold_and_title(self):
        """키보드로 접어도 ▸ 표시가 맞고, 머리를 누른 뒤 첫 요청을 보내도 그 대화 제목이 바뀌어요."""
        memo = self.w.chats.topLevelItem(1)
        memo.setExpanded(False)  # ← 키와 같은 신호
        self.assertTrue(memo.text(0).startswith("▸"))
        self.w.refresh(0)
        self.assertFalse(self.w.chats.topLevelItem(1).isExpanded())
        self.w.chats.setCurrentItem(self.w.chats.topLevelItem(0))
        with patch("engine.request", return_value=True):
            self.w.entry.setPlainText("새 제목으로")
            self.w.submit()
            for _ in range(100):
                self.app.processEvents()
                if not self.w.busy:
                    break
        self.assertEqual(self.w.row(0).text(0).strip(), "새 제목으로")


class Files(unittest.TestCase):
    def setUp(self):
        self.app = QApplication.instance() or QApplication([])
        self.tmp = tempfile.TemporaryDirectory()
        base = Path(self.tmp.name)
        self.folder = base/"가게"
        (self.folder/"images").mkdir(parents=True)
        (self.folder/"menu.txt").write_text("김밥", encoding="utf8")
        (self.folder/"images"/"hero.png").write_bytes(b"x")
        (base/"data").mkdir()
        self.w = Studio(base/"data"/"t.json")
        with patch.object(QFileDialog, "getExistingDirectory", return_value=str(self.folder)):
            self.w.choose()

    def tearDown(self):
        self.w.close()
        self.tmp.cleanup()

    def test_folder_tree(self):
        """폴더를 고르면 오른쪽 패널이 그 폴더를 보여요."""
        p = self.w.files
        self.assertEqual(Path(p.model.filePath(p.view.rootIndex())), self.folder)
        self.assertTrue(p.view.isVisibleTo(p))
        self.assertTrue(p.reveal.isEnabled())

    def test_change_marks(self):
        """요청이 끝나면 새 파일은 '새로', 고친 파일은 '고침', 그 파일이 든 폴더는 점으로 표시돼요. 되돌리면 지워져요."""
        self.w.summarize(("요약", True, (["images/hero.png"], ["menu.txt"])))
        p = self.w.files
        index = lambda rel: p.model.index(str(self.folder/rel))
        self.assertEqual(p.marks.kind(index("images/hero.png")), "새로")
        self.assertEqual(p.marks.kind(index("menu.txt")), "고침")
        self.assertEqual(p.marks.kind(index("images")), "dir")
        self.assertTrue(p.changed)
        self.w.marks.clear()
        self.w.show_files()
        self.assertIsNone(p.marks.kind(index("menu.txt")))

    def test_marks_follow_session(self):
        """다른 대화로 가면 그 대화의 변경 표시로 바뀌어요."""
        self.w.summarize(("요약", True, ([], ["menu.txt"])))
        with patch.object(QFileDialog, "getExistingDirectory", return_value=str(self.folder)):
            self.w.choose()
        self.assertFalse(self.w.files.changed)
        self.w.focus(1)
        self.assertTrue(self.w.files.changed)

    def test_missing_folder(self):
        """폴더가 사라졌으면 트리 대신 안내가 보여요."""
        self.w.files.show_folder(str(self.folder/"없음"))
        self.assertTrue(self.w.files.missing.isVisibleTo(self.w.files))
        self.assertFalse(self.w.files.view.isVisibleTo(self.w.files))

    def test_small_window_folds(self):
        """작은 창(890×570)에서는 막대로 접혀 대화 폭을 지키고, 사용자가 펴면 펴진 채예요."""
        self.w.resize(890, 570)
        self.w.show()
        self.app.processEvents()
        self.assertFalse(self.w.files.is_open())
        self.assertGreaterEqual(self.w.files.parentWidget().width() - 236 - self.w.files.width(), 420)
        self.w.files.rail.click()
        self.assertTrue(self.w.files.is_open())
        self.w.resize(1280, 760)
        self.app.processEvents()
        self.assertTrue(self.w.files.is_open())
        self.w.files.toggled.emit(False)
        self.assertFalse(self.w.files.is_open())

    def test_runnable_asks_first(self):
        """두 번 눌러 여는 파일이 실행 파일이면 먼저 묻고, 취소하면 열지 않아요. 보통 파일은 바로 열어요."""
        import filepanel
        (self.folder/"run.command").write_text("echo hi", encoding="utf8")
        p = self.w.files
        with patch.object(filepanel.QDesktopServices, "openUrl") as opened, \
             patch.object(filepanel.FilePanel, "confirm_run", return_value=False) as asked:
            p.open_file(p.model.index(str(self.folder/"run.command")))
            self.assertTrue(asked.called)
            self.assertFalse(opened.called)
            p.open_file(p.model.index(str(self.folder/"menu.txt")))
            self.assertEqual(asked.call_count, 1)
            self.assertTrue(opened.called)
