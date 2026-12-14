import json
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import patch
from studio import Studio, QApplication, QFileDialog, QMessageBox
import memory
import theme
from test_kit import close, idle, settle


class Start(unittest.TestCase):
    """앱을 켤 때 지나는 길(#82): 설치한 앱이 tryLock() 인자 오류로 켜자마자 꺼졌다."""

    def test_hold_locks_once(self):
        import studio
        with tempfile.TemporaryDirectory() as tmp:
            db = Path(tmp)/"data"/"t.json"
            first = studio.hold(db)
            self.assertIsNotNone(first)
            self.assertTrue(db.parent.is_dir())
            self.assertIsNone(studio.hold(db))  # 이미 켜진 기록 폴더면 두 번째는 못 잡아요
            first.unlock()

    def test_smoke_goes_through_hold(self):
        """빌드한 앱 점검(--smoke)도 잠금 길을 지나야 같은 오류를 잡아요."""
        import studio
        seen = []
        real = studio.hold
        with patch.object(studio, "hold", side_effect=lambda db: seen.append(db) or real(db)), \
             patch.object(studio.sys, "argv", ["moru", "--smoke"]), \
             patch.object(studio, "QApplication", side_effect=lambda argv: QApplication.instance() or QApplication(argv)):
            self.assertEqual(studio.main(), 0)
        self.assertEqual(len(seen), 1)


class Popup(unittest.TestCase):
    """펼침 목록 뒤로 네모난 창 테두리가 비치지 않아요(#86): 둥근 목록 밖 모서리는 투명해야 해요."""

    def test_combo_popup_corners_clear(self):
        from PySide6.QtCore import Qt
        from PySide6.QtGui import QImage
        app = QApplication.instance() or QApplication([])
        for mode in ("light", "dark"):
            with self.subTest(mode=mode), tempfile.TemporaryDirectory() as tmp:
                w = Studio(Path(tmp)/"t.json")
                w.set_theme(mode)
                w.show()
                for combo in (w.provider, w.model, w.effort):
                    combo.showPopup()
                    settle(0.2)
                    pop = combo.view().window()
                    img = QImage(pop.size(), QImage.Format_ARGB32)
                    img.fill(Qt.transparent)
                    pop.render(img)
                    self.assertEqual(img.pixelColor(0, 0).alpha(), 0, combo.accessibleName())
                    self.assertEqual(img.pixelColor(img.width()-1, img.height()-1).alpha(), 0, combo.accessibleName())
                    combo.hidePopup()
                close(w)
        app.processEvents()


class Helpers(unittest.TestCase):
    def test_close_refuses_busy(self):
        """규칙 8: 작업이 안 끝난 창은 닫지 않고 바로 실패해요(닫으면 '작업 중' 모달로 CI 가 멈췄다, #54·#67)."""
        QApplication.instance() or QApplication([])
        closed = []
        busy = type("Busy", (), {"busy": True, "close": lambda self: closed.append(1)})()
        with self.assertRaises(AssertionError):
            close(busy, 0.1)
        self.assertEqual(closed, [])
        busy.busy = False
        close(busy, 0.1)
        self.assertEqual(closed, [1])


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


    def test_starts_in_entry(self):
        """앱을 켜면 바로 입력할 수 있게 포커스가 입력창에 있어요. 단추에 주황 포커스 테두리가 뜨지 않게(#58)."""
        app = QApplication.instance() or QApplication([])
        with tempfile.TemporaryDirectory() as tmp:
            w = Studio(Path(tmp)/"test.json")
            w.show()
            idle(lambda: False, 0.3)
            self.assertIs(app.focusWidget(), w.entry)
            w.close()


    def test_settings_opens_without_highlight(self):
        """설정 창을 열면 어떤 칸도 포커스 강조(주황)로 보이지 않고, Tab 으로 첫 칸에 가요(#58)."""
        from PySide6.QtCore import Qt
        from PySide6.QtTest import QTest
        from settingsbox import SettingsBox
        app = QApplication.instance() or QApplication([])
        with tempfile.TemporaryDirectory() as tmp:
            box = SettingsBox(None, "light", memory.Book(Path(tmp)/"m.json"))
            box.show()
            idle(lambda: False, 0.3)
            self.assertIs(app.focusWidget(), box)
            # Tab 을 한 바퀴 넘게 눌러도 보이지 않는 창 자체에는 다시 서지 않아요(#71)
            for _ in range(20):
                QTest.keyClick(app.focusWidget(), Qt.Key_Tab)
                self.assertIsNot(app.focusWidget(), box)
            box.close()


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
            idle(lambda: w.ready, 5)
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
            def wrapped(self_, *args):
                on_main.append(threading.current_thread() is threading.main_thread())
                return real(self_, *args)
            return wrapped

        def fake_request(folder, model, effort, context, n, report, run, stop, confirm, **kw):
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
                self.assertTrue(idle(cond, 10))

            with patch.object(QFileDialog, "getExistingDirectory", return_value=str(folder)), \
                 patch.object(QMessageBox, "exec", lambda box: click(box, "변경 시작")), \
                 patch.object(Studio, "where", return_value="pick"):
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
        close(self.w)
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
            idle(lambda: not self.w.busy)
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
        close(self.w)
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
        self.w.set_marks(None)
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
             patch.object(filepanel, "confirm_run", return_value=False) as asked:
            p.open_file(p.model.index(str(self.folder/"run.command")))
            self.assertTrue(asked.called)
            self.assertFalse(opened.called)
            p.open_file(p.model.index(str(self.folder/"menu.txt")))
            self.assertEqual(asked.call_count, 1)
            self.assertTrue(opened.called)


def png(path, color=None):
    from PySide6.QtGui import QImage, QColor
    image = QImage(320, 200, QImage.Format_RGB32)
    image.fill(QColor(color or theme.COLOR["accent"]))  # 시험용 사진은 토큰 색으로
    image.save(str(path), "PNG")
    return str(path)


class Plain(unittest.TestCase):
    """처음 쓰는 사람이 헷갈리던 두 곳(#88): 일하는 순서 안내, 폴더 없이 보낼 때의 안내."""

    def setUp(self):
        self.app = QApplication.instance() or QApplication([])
        self.tmp = tempfile.TemporaryDirectory()
        self.base = Path(self.tmp.name)
        (self.base/"data").mkdir()
        import engine
        ready = patch("engine.readiness", side_effect=lambda service: engine.Readiness("ready", service.name))
        ready.start()
        self.addCleanup(ready.stop)
        self.w = Studio(self.base/"data"/"t.json")
        idle(lambda: self.w.ready is not None, 5)

    def tearDown(self):
        close(self.w)
        self.tmp.cleanup()

    def test_workflow_guide_is_plain(self):
        from PySide6.QtWidgets import QPushButton
        import studio
        import engine
        self.assertIn("일하는 순서", [b.text() for b in self.w.findChildren(QPushButton)])
        self.assertNotIn("MORU_EDIT", studio.WORKFLOW)
        for prompt in engine.ROLES.values():
            self.assertNotIn(prompt[:20], studio.WORKFLOW)  # AI 지시문을 그대로 보이지 않아요
        self.assertIn("변경 되돌리기", self.w.undo.text())  # 안내에 적은 버튼 이름이 실제 버튼과 같아요
        self.assertIn('"변경 시작"', Path(studio.__file__).read_text(encoding="utf8"))

    def test_where_box_explains(self):
        import studio
        box, buttons = studio.where_box(self.w)
        self.assertIn("그 폴더 안에서만", box.text())
        self.assertEqual([buttons[k].text() for k in ("pick", "new", None)], ["폴더 고르기", "새 폴더 만들기", "취소"])
        box.deleteLater()

    def send(self, choice):
        seen = {}

        def fake(*args, **kw):
            seen["folder"] = args[0]
            return True
        with patch("engine.request", fake), patch.object(Studio, "where", return_value=choice), \
                patch("studio.work_home", return_value=self.base/"문서"/"Moru"):
            self.w.entry.setPlainText("메뉴판: 가격표 만들어 줘")
            self.w.submit()
            idle(lambda: not self.w.busy)
        return seen

    def test_new_folder_starts_there(self):
        seen = self.send("new")
        made = self.base/"문서"/"Moru"/"메뉴판 가격표 만들어 줘"
        self.assertTrue(made.is_dir())  # 폴더 이름에 못 쓰는 ':' 는 빠져요
        self.assertEqual(seen["folder"], str(made))
        self.assertEqual(self.w.active["folder"], str(made))
        import studio
        again = studio.fresh_folder(self.base/"문서"/"Moru", "메뉴판: 가격표 만들어 줘")  # 같은 글이면 겹치지 않는 이름
        self.assertEqual(again.name, "메뉴판 가격표 만들어 줘 2")

    def test_cancel_keeps_text(self):
        seen = self.send(None)
        self.assertEqual(seen, {})
        self.assertIsNone(self.w.active)
        self.assertEqual(self.w.entry.toPlainText(), "메뉴판: 가격표 만들어 줘")
        self.assertFalse((self.base/"문서").exists())

    def test_folder_name(self):
        import studio
        self.assertEqual(studio.folder_name("  \n"), "새 작업")
        self.assertEqual(studio.folder_name('a/b\\c:*?"<>|d'), "abcd")
        self.assertEqual(studio.folder_name("..숨김"), "숨김")
        self.assertLessEqual(len(studio.folder_name("가"*80)), 24)


class Models(unittest.TestCase):
    """모델 고르기(#87): 계열별 최신과 버전이 읽기 쉬운 이름으로 보이고, 보낼 때는 ID 가 넘어가요."""

    def setUp(self):
        self.app = QApplication.instance() or QApplication([])
        self.tmp = tempfile.TemporaryDirectory()
        base = Path(self.tmp.name)
        (base/"가게").mkdir()
        (base/"data").mkdir()
        import engine
        ready = patch("engine.readiness", side_effect=lambda service: engine.Readiness("ready", service.name))
        ready.start()  # CI 에는 Claude Code 가 없어 '설치 필요'로 막히지 않게
        self.addCleanup(ready.stop)
        self.w = Studio(base/"data"/"t.json")
        with patch.object(QFileDialog, "getExistingDirectory", return_value=str(base/"가게")):
            self.w.choose()
        idle(lambda: self.w.ready is not None, 5)

    def tearDown(self):
        close(self.w)
        self.tmp.cleanup()

    def names(self):
        return [self.w.model.itemText(i) for i in range(self.w.model.count()) if self.w.model.itemText(i)]

    def test_claude_lists_latest_and_versions(self):
        names = self.names()
        for name in ("기본 모델", "Fable (최신)", "Opus (최신)", "Sonnet (최신)", "Haiku (최신)", "Fable 5.2", "Opus 5.5", "Opus 4.8", "Sonnet 5.5", "Haiku 5.5"):
            self.assertIn(name, names)
        self.assertNotIn("sonnet", names)  # 영문 소문자 별칭을 그대로 보이지 않아요

    def test_sends_model_id(self):
        seen = {}

        def fake(*args, **kw):
            seen["model"] = args[1]
            return True
        for name, want in (("Opus 4.8", "claude-opus-4-8"), ("Fable (최신)", "fable"), ("기본 모델", "")):
            with self.subTest(name=name), patch("engine.request", fake):
                self.w.model.setCurrentIndex(self.w.model.findText(name))
                self.w.entry.setPlainText("메뉴판 설명해 줘")
                self.w.submit()
                idle(lambda: not self.w.busy)
                self.assertEqual(seen.pop("model"), want)

    def test_codex_keeps_its_list(self):
        with patch("engine.models", return_value=["gpt-x", "gpt-y"]):
            self.w.provider.setCurrentIndex(1)
        self.assertEqual(self.names(), ["기본 모델", "gpt-x", "gpt-y"])
        self.assertEqual(self.w.model.itemData(self.w.model.findText("gpt-y")), "gpt-y")

    def test_popup_shows_whole_names(self):
        """펼친 목록이 가장 긴 이름을 자르지 않아요."""
        self.w.show()
        self.w.model.showPopup()
        settle(0.2)
        view = self.w.model.view()
        self.assertGreaterEqual(view.viewport().width(), view.sizeHintForColumn(0))
        self.assertFalse(view.verticalScrollBar().isVisible())  # 스크롤 없이 다 보여요
        self.w.model.hidePopup()


class Attachments(unittest.TestCase):
    """첨부(#24): 입력창 위 첨부 줄, 보낸 사진이 대화 안에 보임, 다시 열어도 보임."""

    def setUp(self):
        self.app = QApplication.instance() or QApplication([])
        self.tmp = tempfile.TemporaryDirectory()
        self.base = Path(self.tmp.name)
        self.folder = self.base/"가게"
        self.folder.mkdir()
        (self.base/"data").mkdir()
        self.photo = png(self.base/"사진.png")
        self.doc = self.base/"가격표.xlsx"
        self.doc.write_bytes(b"x")
        self.db = self.base/"data"/"t.json"
        self.w = Studio(self.db)
        with patch.object(QFileDialog, "getExistingDirectory", return_value=str(self.folder)):
            self.w.choose()

    def tearDown(self):
        close(self.w)
        self.tmp.cleanup()

    def send(self, text):
        seen = {}

        def fake_request(*args, **kw):
            seen.update(kw)
            seen["context"] = args[3]
            return True
        with patch("engine.request", fake_request):
            self.w.entry.setPlainText(text)
            self.w.submit()
            idle(lambda: not self.w.busy)
        return seen

    def thumbs(self, w=None):
        from PySide6.QtWidgets import QLabel
        return [t for t in (w or self.w).thread.findChildren(QLabel) if t.objectName() == "thumb"]

    def test_tray_add_and_remove(self):
        """첨부하면 입력창 위에 보이고 ✕ 로 빼요. 폴더는 빼고 이유를 알려요."""
        self.w.attach_files([self.photo, str(self.doc), str(self.folder)])
        self.assertEqual(self.w.tray.paths, [self.photo, str(self.doc)])
        self.assertTrue(self.w.tray.isVisibleTo(self.w))
        self.assertIn("폴더", self.w.progress.text())
        self.w.tray.removed.emit(self.photo)
        self.assertEqual(self.w.tray.paths, [str(self.doc)])

    def test_send_shows_photo_and_passes_files(self):
        """보내면 사본 경로가 AI 에 넘어가고, 내 말풍선 위에 사진이 바로 보여요. 첨부 줄은 비워져요."""
        self.w.attach_files([self.photo, str(self.doc)])
        seen = self.send("이 사진처럼 만들어 줘")
        files = seen["files"]
        self.assertEqual([Path(f).name for f in files], ["사진.png", "가격표.xlsx"])
        self.assertTrue(all(Path(f).parent.parent == self.base/"data"/"attachments" for f in files))
        self.assertIn(files[0]+" (사진)", seen["context"])
        self.assertEqual(self.w.active["messages"][0][2], files)
        self.assertEqual(len(self.thumbs()), 1)
        self.assertFalse(self.w.tray.paths)

    def test_reopen_keeps_photo(self):
        """원본을 지우고 앱을 다시 열어도 보낸 사진이 대화에 보여요."""
        self.w.attach_files([self.photo])
        self.send("사진 봐 줘")
        Path(self.photo).unlink()
        self.w.close()
        other = Studio(self.db)
        try:
            self.assertEqual(len(self.thumbs(other)), 1)
        finally:
            other.close()

    def test_paste_image(self):
        """붙여넣은 사진(화면 캡처)은 png 로 저장돼 첨부돼요."""
        from PySide6.QtGui import QImage
        self.w.attach_image(QImage(self.photo))
        self.assertEqual(Path(self.w.tray.paths[0]).name, "붙여넣은 사진.png")
        self.assertTrue(Path(self.w.tray.paths[0]).is_file())

    def test_change_summary_previews(self):
        """AI 가 만든 사진은 변경 요약 안에 바로 보이고, html 은 브라우저로 여는 버튼이 생겨요."""
        png(self.folder/"hero.png")
        (self.folder/"index.html").write_text("<h1>메뉴</h1>", encoding="utf8")
        self.w.summarize(("파일 2개를 만들었어요.", True, (["hero.png", "index.html"], [])))
        self.assertEqual(self.w.active["messages"][-1][2], [str(self.folder/"hero.png"), str(self.folder/"index.html")])
        self.assertEqual(len(self.thumbs()), 1)
        from PySide6.QtWidgets import QPushButton
        self.assertTrue(any(b.text() == "index.html 브라우저에서 보기" for b in self.w.thread.findChildren(QPushButton)))

    def test_export_names_attachments(self):
        """내보낸 대화에 첨부 이름이 남아요."""
        self.w.attach_files([self.photo])
        self.send("사진 봐 줘")
        out = self.base/"내보내기.txt"
        with patch.object(QFileDialog, "getSaveFileName", return_value=(str(out), "")):
            self.w.export()
        self.assertIn("(첨부: 사진.png)", out.read_text(encoding="utf8"))

    def test_broken_record_keeps_attachments(self):
        """기록 파일이 깨져 새로 시작해도, 보관한 기록이 쓰던 첨부는 지우지 않아요."""
        self.w.attach_files([self.photo])
        self.send("사진 봐 줘")
        kept = self.w.active["messages"][0][2][0]
        self.w.close()
        self.db.write_text("{망가짐", encoding="utf8")
        other = Studio(self.db)
        try:
            self.assertTrue(Path(kept).exists())
        finally:
            other.close()

    def test_photo_only_asks_for_words(self):
        """글 없이 첨부만 있으면 보내지 않고 무엇을 할지 적어 달라고 해요."""
        self.w.attach_files([self.photo])
        self.w.entry.setPlainText("")
        self.w.submit()
        self.assertFalse(self.w.active["messages"])
        self.assertIn("한 줄 적어", self.w.progress.text())
        self.assertEqual(self.w.tray.paths, [self.photo])


class PickRevert(unittest.TestCase):
    """파일별 되돌리기(#29)."""

    def setUp(self):
        import snapshot
        self.app = QApplication.instance() or QApplication([])
        self.tmp = tempfile.TemporaryDirectory()
        base = Path(self.tmp.name)
        self.folder = base/"가게"
        self.folder.mkdir()
        for name in ("a.txt", "b.txt"):
            (self.folder/name).write_text("1", encoding="utf8")
        (base/"data").mkdir()
        self.w = Studio(base/"data"/"t.json")
        with patch.object(QFileDialog, "getExistingDirectory", return_value=str(self.folder)):
            self.w.choose()
        self.w.remember(snapshot.take(self.folder, self.w.snapshots))
        for name in ("a.txt", "b.txt"):
            (self.folder/name).write_text("2", encoding="utf8")
        self.w.summarize(("요약", True, ([], ["a.txt", "b.txt"])))

    def tearDown(self):
        close(self.w)
        self.tmp.cleanup()

    def run_revert(self, start, decide):
        from studio import QMessageBox, QTimer
        real = QMessageBox.exec
        seen = {}

        def fake(box):
            def press():
                seen["checked"] = box.picked()
                decide(box)
                box.yes.click()
            QTimer.singleShot(30, press)
            return real(box)
        with patch.object(QMessageBox, "exec", fake):
            start()
            idle(lambda: not self.w.busy and self.w.active["messages"][-1][0] == "되돌리기")
        return seen

    def text(self, name):
        return (self.folder/name).read_text(encoding="utf8")

    def test_uncheck_keeps_file(self):
        """확인 창에서 체크를 끈 파일은 그대로 두고, 버튼과 남은 표시는 남아요."""
        seen = self.run_revert(self.w.revert, lambda box: box.check("b.txt", False))
        self.assertEqual(seen["checked"], {"a.txt", "b.txt"})
        self.assertEqual((self.text("a.txt"), self.text("b.txt")), ("1", "2"))
        self.assertIn("나머지 변경은 그대로", self.w.active["messages"][-1][1])
        self.assertFalse(self.w.undo.isHidden())
        p = self.w.files
        self.assertIsNone(p.marks.kind(p.model.index(str(self.folder/"a.txt"))))
        self.assertEqual(p.marks.kind(p.model.index(str(self.folder/"b.txt"))), "고침")

    def test_panel_revert_one(self):
        """파일 패널 오른쪽 클릭 '이 파일만 되돌리기'는 그 파일만 체크해 둔 확인 창을 띄워요."""
        p = self.w.files
        index = p.model.index(str(self.folder/"b.txt"))
        acts = dict(p.actions(index))
        self.assertIn("이 파일만 되돌리기", acts)
        seen = self.run_revert(acts["이 파일만 되돌리기"], lambda box: None)
        self.assertEqual(seen["checked"], {"b.txt"})
        self.assertEqual((self.text("a.txt"), self.text("b.txt")), ("2", "1"))

    def test_revert_all_hides_button(self):
        """모두 체크한 채 되돌리면 예전처럼 전부 돌아가고 버튼이 사라져요."""
        self.run_revert(self.w.revert, lambda box: None)
        self.assertEqual((self.text("a.txt"), self.text("b.txt")), ("1", "1"))
        self.assertTrue(self.w.undo.isHidden())
        self.assertFalse(self.w.files.changed)


class Share(unittest.TestCase):
    """결과 공유 창(#31)."""

    def setUp(self):
        self.app = QApplication.instance() or QApplication([])
        self.tmp = tempfile.TemporaryDirectory()
        base = Path(self.tmp.name)
        self.folder = base/"가게"
        self.folder.mkdir()
        for name, text in {"index.html": "<p>메뉴</p>", "menu.txt": "김밥", ".env": "KEY=1"}.items():
            (self.folder/name).write_text(text, encoding="utf8")
        (base/"data").mkdir()
        self.w = Studio(base/"data"/"t.json")
        with patch.object(QFileDialog, "getExistingDirectory", return_value=str(self.folder)):
            self.w.choose()

    def tearDown(self):
        close(self.w)
        self.tmp.cleanup()

    def test_share_picked_files(self):
        """결과 공유: 비밀값은 기본 해제, 체크를 바꿔 저장하면 고른 것만 zip 에 들어가요."""
        import zipfile
        from studio import QMessageBox, QTimer
        from sharebox import ShareBox
        out = Path(self.tmp.name)/"결과.zip"
        seen = {}
        real = ShareBox.exec

        def fake(box):
            def press():
                seen["checked"] = sorted(box.picked())
                seen["page"] = box.page
                box.check("menu.txt", False)
                box.save_button.click()
            box.when_loaded(press)
            return real(box)
        with patch.object(ShareBox, "exec", fake), \
                patch.object(QFileDialog, "getSaveFileName", return_value=(str(out), "")), \
                patch.object(QMessageBox, "exec", lambda box: None):
            self.w.share()
        self.assertEqual(seen["checked"], ["index.html", "menu.txt"])
        self.assertEqual(seen["page"], "index.html")
        with zipfile.ZipFile(out) as zf:
            self.assertEqual(zf.namelist(), ["index.html"])
        self.assertIn("1개", self.w.progress.text())

    def test_share_cancel_writes_nothing(self):
        from studio import QTimer
        from sharebox import ShareBox
        real = ShareBox.exec

        def fake(box):
            QTimer.singleShot(30, box.reject)
            return real(box)
        with patch.object(ShareBox, "exec", fake):
            self.w.share()
        self.assertEqual(list(Path(self.tmp.name).glob("*.zip")), [])

    def slow(self, seconds):
        """share.candidates 가 seconds 초 걸리게 한다(#41)."""
        import time
        import share
        real = share.candidates

        def late(folder):
            time.sleep(seconds)
            return real(folder)
        return patch.object(share, "candidates", late)

    def test_share_opens_before_list(self):
        """목록이 2초 걸려도 창은 바로 뜨고 '살펴보는 중'이 보이며, 그동안 저장 버튼은 꺼져 있어요(#41)."""
        import time
        from studio import QTimer
        from sharebox import ShareBox
        seen = {}
        real = ShareBox.exec

        def fake(box):
            seen["opened"] = time.monotonic() - start

            def early():
                seen["early"] = (box.notes.text(), box.save_button.isEnabled(), box.list.count())
            QTimer.singleShot(0, early)
            box.when_loaded(lambda: (seen.__setitem__("late", (box.list.count(), box.save_button.isEnabled())),
                                     box.reject()))
            return real(box)
        with self.slow(2), patch.object(ShareBox, "exec", fake):
            start = time.monotonic()
            self.w.share()
        self.assertLess(seen["opened"], 1)
        self.assertEqual(seen["early"], ("파일을 살펴보는 중이에요…", False, 0))
        self.assertEqual(seen["late"], (3, True))

    def test_list_error_shows_note(self):
        """목록을 만들다 실패해도 '살펴보는 중'에 머물지 않고 안내가 보여요(#41)."""
        import share
        from studio import QTimer
        from sharebox import ShareBox
        seen = {}
        real = ShareBox.exec

        def fake(box):
            box.when_loaded(lambda: (seen.update(note=box.notes.text(), on=box.save_button.isEnabled()),
                                     QTimer.singleShot(0, box.reject)))
            return real(box)

        def broken(folder):
            raise PermissionError("막힘")
        with patch.object(share, "candidates", broken), patch.object(ShareBox, "exec", fake):
            self.w.share()
        self.assertIn("폴더를 읽지 못했어요", seen["note"])
        self.assertFalse(seen["on"])

    def test_close_while_loading(self):
        """목록을 채우는 중에 창을 닫아도 오류 없이 넘어가요(#41)."""
        import time
        from studio import QTimer, QApplication
        from sharebox import ShareBox
        real = ShareBox.exec

        def fake(box):
            QTimer.singleShot(0, box.reject)
            return real(box)
        with self.slow(0.5), patch.object(ShareBox, "exec", fake):
            self.w.share()
            settle(1.2)  # 늦게 도착한 목록 신호를 처리해 본다
        self.assertFalse(self.w.busy)
        self.assertEqual(list(Path(self.tmp.name).glob("*.zip")), [])


class KeepState(unittest.TestCase):
    """앱을 다시 켜도 접은 묶음·변경 표시·보내지 않은 첨부가 남아요(#33)."""

    def setUp(self):
        self.app = QApplication.instance() or QApplication([])
        self.tmp = tempfile.TemporaryDirectory()
        base = Path(self.tmp.name)
        self.cafe, self.shop = base/"카페", base/"가게"
        for f in (self.cafe, self.shop):
            f.mkdir()
        (self.shop/"menu.txt").write_text("김밥", encoding="utf8")
        (self.shop/"index.html").write_text("메뉴", encoding="utf8")
        (base/"data").mkdir()
        self.db = base/"data"/"t.json"
        self.w = Studio(self.db)
        for f in (self.cafe, self.shop):
            with patch.object(QFileDialog, "getExistingDirectory", return_value=str(f)):
                self.w.choose()

    def tearDown(self):
        close(self.w)
        self.tmp.cleanup()

    def index(self, w, folder):
        return next(i for i, s in enumerate(w.sessions) if s["folder"] == str(folder))

    def reopen(self):
        self.w.save()
        self.w.close()
        self.w = Studio(self.db)
        self.w.focus(self.index(self.w, self.shop))
        return self.w

    def test_folded_group_stays(self):
        """다시 켜도 접힘: 접은 묶음은 다시 켜도 접혀 있어요."""
        group = next(self.w.chats.topLevelItem(i) for i in range(self.w.chats.topLevelItemCount())
                     if self.w.chats.topLevelItem(i).data(0, self.w.FOLDER) == str(self.cafe))
        group.setExpanded(False)
        w = self.reopen()
        group = next(w.chats.topLevelItem(i) for i in range(w.chats.topLevelItemCount())
                     if w.chats.topLevelItem(i).data(0, w.FOLDER) == str(self.cafe))
        self.assertFalse(group.isExpanded())
        self.assertTrue(group.text(0).startswith("▸"))

    def test_marks_stay(self):
        """다시 켜도 표시: 변경 뒤 다시 켜면 '새로'·'고침'이 보이고, 되돌린 대화는 지워져 있어요."""
        self.w.focus(self.index(self.w, self.shop))
        self.w.summarize(("요약", True, (["index.html"], ["menu.txt"])))
        w = self.reopen()
        p = w.files
        self.assertEqual(p.marks.kind(p.model.index(str(self.shop/"index.html"))), "새로")
        self.assertEqual(p.marks.kind(p.model.index(str(self.shop/"menu.txt"))), "고침")
        w.set_marks(None)
        w = self.reopen()
        self.assertIsNone(w.files.marks.kind(w.files.model.index(str(self.shop/"menu.txt"))))

    def test_pending_attachment_stays(self):
        """다시 켜도 첨부: 붙여넣은 사진을 보내지 않고 다시 켜면 첨부 줄에 남고, 정리되지 않아요."""
        from PySide6.QtGui import QColor, QImage
        self.w.focus(self.index(self.w, self.shop))
        image = QImage(40, 30, QImage.Format_RGB32)
        image.fill(QColor(theme.COLOR["accent"]))
        self.w.attach_image(image)
        note = Path(self.tmp.name)/"없어질.txt"
        note.write_text("x", encoding="utf8")
        self.w.attach_files([str(note)])
        pasted = self.w.tray.paths[0]
        note.unlink()
        w = self.reopen()
        self.assertEqual(w.tray.paths, [pasted])  # 없어진 파일은 빠짐
        self.assertTrue(Path(pasted).is_file())  # 시작할 때 정리(prune)되지 않음
        w.focus(self.index(w, self.cafe))
        self.assertEqual(w.tray.paths, [])  # 다른 대화엔 없음


class LooseAttachments(unittest.TestCase):
    """대화가 없을 때 붙인 첨부(#35)."""

    def setUp(self):
        from PySide6.QtGui import QColor, QImage
        self.app = QApplication.instance() or QApplication([])
        self.tmp = tempfile.TemporaryDirectory()
        base = Path(self.tmp.name)
        self.folder = base/"가게"
        self.folder.mkdir()
        (base/"data").mkdir()
        self.db = base/"data"/"t.json"
        self.w = Studio(self.db)
        image = QImage(40, 30, QImage.Format_RGB32)
        image.fill(QColor(theme.COLOR["accent"]))
        self.w.attach_image(image)
        self.pasted = self.w.tray.paths[0]

    def tearDown(self):
        close(self.w)
        self.tmp.cleanup()

    def test_moves_to_new_chat(self):
        """폴더 고르면 첨부 옮김: 새 대화의 첨부 줄에 보이고 그 대화 기록에 남아요."""
        with patch.object(QFileDialog, "getExistingDirectory", return_value=str(self.folder)):
            self.w.choose()
        self.assertEqual(self.w.tray.paths, [self.pasted])
        self.assertEqual(self.w.active.get("attaching"), [self.pasted])
        self.assertNotIn("attaching", self.w.prefs.data)

    def test_survives_restart(self):
        """대화 전 첨부 다시 켜기: 대화가 없는 채로 다시 켜도 첨부 줄에 있고, 정리되지 않아요."""
        self.w.close()
        self.w = Studio(self.db)
        self.assertEqual(self.w.tray.paths, [self.pasted])
        self.assertTrue(Path(self.pasted).is_file())
        self.w.unattach(self.pasted)
        self.w.close()
        self.w = Studio(self.db)
        self.assertEqual(self.w.tray.paths, [])


class UpdateNotice(unittest.TestCase):
    """새 버전 알림(#42). 진짜 네트워크는 부르지 않는다."""

    def setUp(self):
        self.app = QApplication.instance() or QApplication([])
        self.tmp = tempfile.TemporaryDirectory()
        self.w = Studio(Path(self.tmp.name)/"t.json")

    def tearDown(self):
        close(self.w)
        self.tmp.cleanup()

    def wait(self, seconds=3):
        idle(lambda: "update" in self.w.prefs.data, seconds)

    @staticmethod
    def release(tag):
        return {"tag_name": tag, "html_url": "https://github.com/ESeungJun/moru/releases/tag/" + tag,
                "draft": False, "prerelease": False, "assets": []}

    def test_new_version_link(self):
        """1.0.0 앱이 더 새 릴리스를 받으면 왼쪽 아래에 '새 버전 … 받기'가 보이고 확인 시각이 남아요."""
        import update
        tag = "v" + ".".join(str(n + 1) if i == 0 else "0" for i, n in enumerate(update.parse(update.version.VERSION)))
        self.w.check_update(get=lambda: self.release(tag), now=1000)
        self.wait()
        self.assertFalse(self.w.update_link.isHidden())
        self.assertEqual(self.w.update_link.text(), f"새 버전 {tag[1:]} 받기")
        self.assertTrue(self.w.update_url.startswith("https://github.com/ESeungJun/moru/"))
        self.assertEqual(self.w.prefs.data["update"]["checked"], 1000)

    def test_quiet_when_same_or_offline(self):
        """같은 버전이면 숨어 있고, 연결하지 못하면 기록도 남기지 않아요(다음 실행 때 다시 확인)."""
        import update
        self.w.check_update(get=lambda: None, now=1000)
        self.wait(0.5)
        self.assertTrue(self.w.update_link.isHidden())
        self.assertNotIn("update", self.w.prefs.data)
        self.w.check_update(get=lambda: self.release("v" + update.version.VERSION), now=1000)
        self.wait()
        self.assertTrue(self.w.update_link.isHidden())
        self.assertEqual(self.w.prefs.data["update"], {"checked": 1000})

    def test_cached_within_a_day(self):
        """하루가 안 지났으면 다시 묻지 않고, 지난번에 찾은 새 버전을 바로 보여요."""
        self.w.prefs.data["update"] = {"checked": 1000, "version": "99.0.0",
                                       "url": "https://github.com/ESeungJun/moru/releases/tag/v99.0.0"}

        def never():
            raise AssertionError("하루 안에는 다시 확인하지 않아요")
        self.w.check_update(get=never, now=1000 + 3600)
        self.assertFalse(self.w.update_link.isHidden())
        self.assertEqual(self.w.update_link.text(), "새 버전 99.0.0 받기")
        # 다른 곳을 가리키는 기록은 믿지 않는다
        self.w.update_link.hide()
        self.w.prefs.data["update"]["url"] = "https://evil.example/x"
        self.w.check_update(get=never, now=1000 + 3600)
        self.assertTrue(self.w.update_link.isHidden())


class Links(unittest.TestCase):
    """도구 연결 창(#44). 연결 확인은 가짜로 바꿔 진짜 서버를 켜지 않는다."""
    JSON = '{"mcpServers": {"notion": {"command": "npx", "args": ["-y", "@notionhq/notion-mcp-server"], "env": {"NOTION_TOKEN": "ntn_****"}}}}'

    def setUp(self):
        import connections as cx
        self.cx = cx
        self.app = QApplication.instance() or QApplication([])
        self.tmp = tempfile.TemporaryDirectory()
        self.book = cx.Book(Path(self.tmp.name)/"connections.json")
        self.claude = patch.object(cx, "from_claude", return_value=[])
        self.claude.start()

    def tearDown(self):
        self.claude.stop()
        self.tmp.cleanup()

    def box(self, result):
        from connectbox import ConnectBox
        self.probed = []

        def probe(conn):
            self.probed.append(conn)
            return result
        return ConnectBox(None, self.book, probe=probe)

    def wait(self, box):
        idle(lambda: "켜 보는 중" not in box.note.text(), 5)

    def ok(self):
        import mcpprobe
        return mcpprobe.Result(True, [self.cx.Tool("search", "찾기", True), self.cx.Tool("create", "만들기")])

    def test_paste_fill_check_save(self):
        """붙여 넣고 알아보면 열쇠 칸이 보이고, 채우기 전에는 저장이 꺼져 있어요. 확인되면 할 수 있는 일과 함께 저장돼요."""
        box = self.box(self.ok())
        box.paste.setPlainText(self.JSON)
        box.read_button.click()
        self.assertEqual(len(box.fields), 1)
        self.assertFalse(box.save_button.isEnabled())
        box.fields[0][3].setText("ntn_진짜")
        self.assertTrue(box.save_button.isEnabled())
        box.save_button.click()
        self.wait(box)
        saved = self.cx.Book(self.book.path).get("notion")
        self.assertEqual(saved.env, {"NOTION_TOKEN": "ntn_진짜"})
        self.assertEqual([t.name for t in saved.tools], ["search", "create"])
        self.assertEqual(box.list.item(0).text(), "notion   할 수 있는 일 2가지 (질문에도 쓰는 읽기 1가지)")
        self.assertIn("'notion' 연결됨", box.note.text())
        self.assertNotIn("ntn_진짜", box.note.text() + box.list.item(0).toolTip())

    def test_failed_check_not_saved(self):
        """확인이 안 되면 저장하지 않고 이유를 보이며, '확인 없이 저장'을 고를 수 있어요."""
        import mcpprobe
        box = self.box(mcpprobe.Result(False, problem="'npx' 이(가) 이 컴퓨터에 없어요."))
        box.paste.setPlainText("npx -y @playwright/mcp@latest")
        box.read_button.click()
        box.save_button.click()
        self.wait(box)
        self.assertEqual(self.book.items, [])
        self.assertIn("이 컴퓨터에 없어요", box.note.text())
        self.assertTrue(box.raw_button.isEnabled())
        box.raw_button.click()
        self.assertEqual([c.name for c in self.cx.Book(self.book.path).items], ["playwright"])

    def test_unknown_paste(self):
        box = self.box(self.ok())
        box.paste.setPlainText("안녕하세요")
        box.read_button.click()
        self.assertIn("연결 설정을 찾지 못했어요", box.note.text())
        self.assertTrue(box.save_button.isHidden())

    def test_toggle_and_remove(self):
        """체크를 끄면 꺼진 채 저장되고, 지우면 목록에서 빠져요."""
        from studio import Qt
        self.book.put(self.cx.Connection("notion", command="npx", args=["n"]))
        box = self.box(self.ok())
        box.list.item(0).setCheckState(Qt.Unchecked)
        self.assertFalse(self.cx.Book(self.book.path).get("notion").enabled)
        box.list.setCurrentRow(0)
        box.remove_button.click()
        self.assertEqual(self.cx.Book(self.book.path).items, [])
        self.assertFalse(box.empty.isHidden())

    def test_import_from_claude(self):
        """Claude Code 에 있는 연결이 있으면 가져오기 버튼이 보이고, 누르면 저장할 카드로 보여요."""
        self.claude.stop()
        found = [self.cx.Connection("linear", url="https://mcp.linear.app/mcp", source="Claude Code")]
        with patch.object(self.cx, "from_claude", return_value=found):
            box = self.box(self.ok())
            self.assertEqual(box.importer.text(), "Claude Code 에 있는 연결 1개 가져오기")
            box.importer.click()
        self.assertEqual([c.name for c in box.drafts], ["linear"])
        self.claude.start()

    def test_busy_and_partial_failure(self):
        """확인하는 동안에는 다시 알아볼 수 없고, 하나만 실패하면 넣은 열쇠 칸이 그대로 남아요."""
        import mcpprobe
        import threading
        gate = threading.Event()
        from connectbox import ConnectBox

        def probe(conn):
            gate.wait(5)
            return self.ok() if conn.name == "a" else mcpprobe.Result(False, problem="열쇠가 맞지 않아요.")
        box = ConnectBox(None, self.book, probe=probe)
        box.paste.setPlainText("A=<k> npx -y a-mcp\nB=<k> npx -y b-mcp")
        box.read_button.click()
        for _, _, _, edit in box.fields:
            edit.setText("값")
        box.save_button.click()
        self.assertFalse(box.read_button.isEnabled())
        self.assertFalse(box.save_button.isEnabled())
        gate.set()
        self.wait(box)
        self.assertEqual([c.name for c in self.cx.Book(self.book.path).items], ["a"])
        self.assertEqual([(c.name, e.text()) for c, _, _, e in box.fields], [("b", "값")])
        self.assertTrue(box.save_button.isEnabled())

    def test_unusual_program_needs_ok(self):
        """흔한 실행기가 아닌 프로그램은 '실행해도 돼요'를 체크해야 저장할 수 있어요. 함께 넘기는 값도 보여요."""
        box = self.box(self.ok())
        box.paste.setPlainText('{"mcpServers": {"x": {"command": "bash", "args": ["-c", "run"], "env": {"DEBUG": "1", "API_TOKEN": "t"}}}}')
        box.read_button.click()
        self.assertFalse(box.save_button.isEnabled())
        from studio import QLabel
        texts = [w.text() for w in box.draft_area.findChildren(QLabel)]
        self.assertIn("함께 넘기는 값: DEBUG=1, API_TOKEN=••••", texts)
        box.allows[0][1].setChecked(True)
        self.assertTrue(box.save_button.isEnabled())

    def test_late_result_after_close_dropped(self):
        """확인 중에 창을 닫으면 늦게 온 결과는 저장하지 않아요."""
        import threading
        gate = threading.Event()
        from connectbox import ConnectBox

        def probe(conn):
            gate.wait(5)
            return self.ok()
        box = ConnectBox(None, self.book, probe=probe)
        box.paste.setPlainText("npx -y @playwright/mcp@latest")
        box.read_button.click()
        box.save_button.click()
        box.reject()
        gate.set()
        settle(2)
        self.assertEqual(self.cx.Book(self.book.path).items, [])

    def test_studio_passes_links(self):
        """켜진 연결은 왼쪽 아래 버튼에 수가 보이고, 변경 계획 창 글에 이름이 들어가요."""
        with patch.object(self.cx, "Book", lambda path: self.book):
            w = Studio(Path(self.tmp.name)/"t.json")
        self.assertEqual(w.links_button.text(), "도구 연결")
        self.book.put(self.cx.Connection("notion", command="npx", args=["n"]))
        self.book.put(self.cx.Connection("off", command="npx", args=["o"], enabled=False))
        w.show_links()
        self.assertEqual(w.links_button.text(), "도구 연결  1")
        self.assertIn("승인하면 연결도 쓸 수 있어요: notion.", w.links_note())
        w.close()


class ThemeSetting(unittest.TestCase):
    """설정 창의 화면 테마(#50)."""

    def setUp(self):
        import theme
        self.theme = theme
        self.app = QApplication.instance() or QApplication([])
        self.tmp = tempfile.TemporaryDirectory()
        self.db = Path(self.tmp.name)/"t.json"

    def tearDown(self):
        import studio
        self.theme.use(False)
        self.app.setPalette(studio.palette())
        self.tmp.cleanup()

    def test_dark_applies_now_and_stays(self):
        """설정에서 어둡게를 고르면 바로 바뀌고, 다시 켜도 어두워요."""
        from settingsbox import SettingsBox
        w = Studio(self.db)
        box = SettingsBox(w, w.theme_mode)
        box.changed.connect(w.set_theme)
        self.assertTrue(box.choices["system"].isChecked())
        box.choices["dark"].setChecked(True)
        self.assertTrue(self.theme.is_dark())
        self.assertIn(self.theme.DARK["bg"], w.styleSheet())
        w.close()
        self.theme.use(False)
        again = Studio(self.db)
        self.assertEqual(again.theme_mode, "dark")
        self.assertTrue(self.theme.is_dark())
        again.set_theme("light")
        self.assertFalse(self.theme.is_dark())
        again.close()

    def test_follows_computer(self):
        """'컴퓨터 설정 따라가기'면 컴퓨터가 어두워질 때 함께 어두워지고, '밝게'로 고정하면 따라가지 않아요."""
        from unittest.mock import MagicMock
        import studio
        hints = MagicMock()
        hints.colorScheme.return_value = studio.Qt.ColorScheme.Light
        with patch.object(studio.QGuiApplication, "styleHints", return_value=hints):
            w = Studio(self.db)
            self.assertFalse(self.theme.is_dark())
            hints.colorScheme.return_value = studio.Qt.ColorScheme.Dark
            w.system_scheme()
            self.assertTrue(self.theme.is_dark())
            w.set_theme("light")
            w.system_scheme()
            self.assertFalse(self.theme.is_dark())
            w.close()


class Memory(unittest.TestCase):
    """쓸수록 맞춰지는 기억(#46): 답 끝 표식이 기억에 쌓이고, 다음 요청에 붙고, 설정에서 고치고 지우고 끌 수 있어요."""

    def setUp(self):
        self.app = QApplication.instance() or QApplication([])
        self.tmp = tempfile.TemporaryDirectory()
        self.place = Path(self.tmp.name)/"work"
        self.place.mkdir()
        self.ready = patch("engine.readiness", return_value=__import__("engine").Readiness("ready", "Claude Code"))
        self.ready.start()

    def tearDown(self):
        self.ready.stop()
        self.tmp.cleanup()

    def settle(self, w):
        idle(lambda: not w.busy and w.ready is not None, 10)

    def send(self, w, text, answer):
        seen = {}

        def fake(*args, report=None, **kw):
            seen["context"], seen["remember"], seen["taste"] = args[3], kw.get("remember", False), kw.get("taste", "")
            args[5](__import__("engine").CHAT, "답이에요")
            if kw.get("remember"):
                args[5](__import__("engine").MEMORY, answer)
            return True
        with patch("engine.request", fake), \
                patch.object(QFileDialog, "getExistingDirectory", return_value=str(self.place)), \
                patch.object(Studio, "where", return_value="pick"):
            self.settle(w)
            w.entry.setPlainText(text)
            w.submit()
            self.settle(w)
        return seen

    def test_remember_then_used_then_removed(self):
        w = Studio(Path(self.tmp.name)/"s.json")
        first = self.send(w, "앞으로 설명은 짧게 해 줘", "설명은 짧게")
        self.assertTrue(first["remember"])
        self.assertEqual(first["taste"], "")
        texts = [m[1] for m in w.active["messages"]]
        self.assertTrue(any(t.startswith("기억했어요: 설명은 짧게") for t in texts))
        self.assertEqual(texts.index("답이에요") + 1, [i for i, t in enumerate(texts) if t.startswith("기억했어요")][0])
        second = self.send(w, "폴더 알려 줘", "설명은 짧게")
        self.assertIn("- 설명은 짧게", second["taste"])  # 기억은 답변 단계용으로 따로 간다
        self.assertNotIn(memory.HEAD, second["context"])  # 쓰기 단계까지 가는 맥락에는 없다
        self.assertNotIn("기억했어요", second["context"])  # 안내 줄도 이전 기록에 넣지 않는다
        self.assertEqual(sum(m[1].startswith("기억했어요") for m in w.active["messages"]), 1)  # 같은 기억은 다시 알리지 않음
        from settingsbox import SettingsBox
        box = SettingsBox(w, w.theme_mode, w.memory)
        box.list.item(0).setSelected(True)
        box.remove()
        third = self.send(w, "또 알려 줘", "")
        self.assertEqual(third["taste"], "")
        self.assertNotIn("기억했어요", third["context"])  # 지운 기억이 같은 대화 기록으로 남아 가지 않는다
        box.close()
        w.close()

    def test_off_not_sent_not_saved(self):
        w = Studio(Path(self.tmp.name)/"s.json")
        w.memory.add("설명은 짧게", by=memory.ME)
        from settingsbox import SettingsBox
        box = SettingsBox(w, w.theme_mode, w.memory)
        box.remember.setChecked(False)
        seen = self.send(w, "알려 줘", "표는 줄글로")
        self.assertFalse(seen["remember"])
        self.assertEqual(seen["taste"], "")
        self.assertIn("보내지 않아요", box.where.text())  # 꺼진 상태에 맞는 안내
        self.assertEqual([i["text"] for i in w.memory.items], ["설명은 짧게"])
        self.assertFalse(memory.Book(Path(self.tmp.name)/"memory.json").on)
        box.close()
        w.close()

    def test_settings_edit_add_refuse(self):
        w = Studio(Path(self.tmp.name)/"s.json")
        from settingsbox import SettingsBox
        box = SettingsBox(w, w.theme_mode, w.memory)
        self.assertTrue(box.empty.isVisibleTo(box))
        box.entry.setText("답은 존댓말로")
        box.add()
        self.assertEqual(w.memory.items[0]["by"], memory.ME)
        self.assertFalse(box.empty.isVisibleTo(box))
        box.list.item(0).setText("답은 존댓말로 짧게")
        self.assertEqual(w.memory.items[0]["text"], "답은 존댓말로 짧게")
        box.list.item(0).setText("me@example.com")
        self.assertEqual(w.memory.items[0]["text"], "답은 존댓말로 짧게")
        self.assertIn("기억하지 않아요", box.memory_note.text())
        box.entry.setText("내 메일 me@example.com")
        box.add()
        self.assertEqual(box.memory_note.text(), __import__("settingsbox").WHY["거름"])
        box.entry.setText("답은 존댓말로 짧게")
        box.add()
        self.assertEqual(box.memory_note.text(), "이미 기억하고 있어요.")
        with patch.object(QMessageBox, "question", return_value=QMessageBox.Yes):
            box.clear()
        self.assertEqual(w.memory.items, [])
        box.close()
        w.close()


    def test_enter_never_deletes(self):
        """줄을 고른 채 빈 입력칸·체크 상자에서 Enter 를 눌러도 지워지지 않아요(디자인 리뷰)."""
        from PySide6.QtCore import Qt
        from PySide6.QtTest import QTest
        w = Studio(Path(self.tmp.name)/"s.json")
        for text in ("가 취향", "나 취향"):
            w.memory.add(text)
        from settingsbox import SettingsBox
        box = SettingsBox(w, w.theme_mode, w.memory)
        box.show()
        box.list.item(0).setSelected(True)
        box.entry.setFocus()
        QTest.keyClick(box.entry, Qt.Key_Return)  # 빈 입력칸
        self.assertEqual(len(w.memory.items), 2)
        box.entry.setText("내 메일 me@example.com")
        QTest.keyClick(box.entry, Qt.Key_Return)  # 입력칸 Enter 는 더하기만, 창은 열린 채 거절 이유가 보인다
        self.assertTrue(box.isVisible())
        self.assertTrue(box.memory_note.isVisible())
        box.list.item(0).setSelected(True)
        box.remember.setFocus()
        QTest.keyClick(box.remember, Qt.Key_Return)  # 체크 상자 Enter 는 닫기(기본 단추)
        self.assertEqual(len(w.memory.items), 2)
        self.assertFalse(box.isVisible())
        box.close()
        w.close()

    def test_new_memory_while_open_keeps_right_row(self):
        """설정 창을 열어 둔 사이 새 기억이 와도, 고른 줄을 지우고 목록도 새로 그려요(코드 리뷰)."""
        w = Studio(Path(self.tmp.name)/"s.json")
        w.memory.add("가 취향", now="1")
        w.memory.add("나 취향", now="2")
        from settingsbox import SettingsBox
        box = SettingsBox(w, w.theme_mode, w.memory)
        w.settings_box = box
        box.list.item(0).setSelected(True)  # '나 취향'
        picked = box.list.item(0)
        w.memory.add("다 취향", now="3")  # 화면 갱신 전에 들어온 기억
        box.list.setCurrentItem(picked)
        picked.setSelected(True)
        box.remove()
        self.assertEqual([i["text"] for i in w.memory.items], ["다 취향", "가 취향"])
        w.active = dict(folder=str(self.place), title="t", messages=[])
        w.receive((__import__("engine").MEMORY, "라 취향"))
        self.assertEqual(box.list.item(0).text(), "라 취향")  # 열린 창도 다시 그린다
        w.settings_box = None
        box.close()
        w.close()


class Extensions(unittest.TestCase):
    """스킬·에이전트 창(#45)."""

    def setUp(self):
        import engine
        self.app = QApplication.instance() or QApplication([])
        self.tmp = tempfile.TemporaryDirectory()
        # 로그인 확인이 뒤에서 끝나는 때와 상관없게(CI 에는 claude 가 없다)
        ready = patch.object(engine, "readiness", return_value=engine.Readiness("ready", "Claude Code"))
        ready.start()
        self.addCleanup(ready.stop)
        self.home = Path(self.tmp.name)/"home"
        place = self.home/".claude"/"skills"/"menu-page"
        place.mkdir(parents=True)
        (place/"SKILL.md").write_text("---\nname: menu-page\ndescription: 가게 메뉴판 웹페이지를 만들 때 써요\n---\n",
                                      encoding="utf8")
        bare = self.home/".claude"/"skills"/"memo"
        bare.mkdir()
        (bare/"SKILL.md").write_text("메모\n", encoding="utf8")

    def tearDown(self):
        self.tmp.cleanup()

    def settle(self, w):
        """보낸 요청의 작업 스레드가 끝날 때까지 기다린다. 작업 중에 창을 닫으면 '작업 중' 창이 떠 시험이 멈춘다."""
        idle(lambda: not w.busy and w.ready is not None, 10)
        self.assertFalse(w.busy)

    def box(self, **kw):
        from extbox import ExtBox
        return ExtBox(None, self.home, **kw)

    def test_list_problem_first_and_toggle(self):
        from studio import Qt
        box = self.box()
        self.assertEqual(box.list.count(), 2)
        self.assertIn("고칠 점: 머리말", box.list.item(0).text())
        self.assertIn("고칠 점이 있는 것 1개", box.note.text())
        row = box.list.item(1)
        row.setCheckState(Qt.Unchecked)
        self.assertTrue((self.home/".claude"/"moru-off"/"skills"/"menu-page"/"SKILL.md").is_file())
        self.assertIn("꺼 둠", box.list.item(1).text())
        box.list.item(1).setCheckState(Qt.Checked)
        self.assertTrue((self.home/".claude"/"skills"/"menu-page"/"SKILL.md").is_file())

    def test_trash_asks_first(self):
        from extbox import QFile, QMessageBox
        box = self.box()
        box.list.item(0).setSelected(True)
        self.assertTrue(box.trash_button.isEnabled())
        with patch.object(QMessageBox, "question", return_value=QMessageBox.No), \
                patch.object(QFile, "moveToTrash", return_value=True) as move:
            box.trash_button.click()
        move.assert_not_called()
        with patch.object(QMessageBox, "question", return_value=QMessageBox.Yes), \
                patch.object(QFile, "moveToTrash", return_value=False) as move:
            box.trash_button.click()
        self.assertTrue(move.call_args[0][0].endswith("memo"))  # 스킬은 폴더째
        self.assertIn("옮기지 못했어요: memo", box.note.text())

    def test_advise_sends_hidden_guide(self):
        """적은 일만 화면에 보이고, 추천 안내와 이미 있는 목록은 이번 요청에만 붙어요."""
        import engine
        box = self.box()
        got = []
        box.ask.connect(lambda text, hidden: got.append((text, hidden)))
        self.assertFalse(box.advise_button.isEnabled())
        box.wish.setPlainText("엑셀 합치기")
        box.advise_button.click()
        (text, hidden), = got
        self.assertEqual(text, "만들기 전 추천: 엑셀 합치기")
        self.assertTrue(hidden.startswith(engine.ADVISE))
        self.assertIn("스킬 menu-page", hidden)

    def test_checkup_bundles_picked(self):
        import engine
        box = self.box()
        got = []
        box.ask.connect(lambda text, hidden: got.append((text, hidden)))
        self.assertFalse(box.check_button.isEnabled())
        box.list.item(1).setSelected(True)
        box.check_button.click()
        (text, hidden), = got
        self.assertEqual(text, "스킬·에이전트 점검: menu-page")
        self.assertTrue(hidden.startswith(engine.CHECKUP))
        self.assertIn("### 스킬 menu-page", hidden)

    def test_busy_blocks_ai(self):
        box = self.box(busy=True)
        box.wish.setPlainText("엑셀 합치기")
        box.list.item(0).setSelected(True)
        self.assertFalse(box.advise_button.isEnabled())
        self.assertFalse(box.check_button.isEnabled())
        self.assertFalse(box.trash_button.isEnabled())  # AI 가 폴더에서 일하는 동안 옮기지 않는다
        from studio import Qt
        box.list.item(1).setCheckState(Qt.Unchecked)
        self.assertTrue((self.home/".claude"/"skills"/"menu-page").is_dir())
        self.assertIn("응답이 끝난 뒤", box.note.text())

    def test_busy_is_read_live(self):
        state = {"busy": True}
        box = self.box(busy=lambda: state["busy"])
        box.wish.setPlainText("엑셀 합치기")
        self.assertFalse(box.advise_button.isEnabled())
        state["busy"] = False
        box.update_buttons()
        self.assertTrue(box.advise_button.isEnabled())

    def test_empty_state(self):
        from extbox import EMPTY, ExtBox
        box = ExtBox(None, Path(self.tmp.name)/"none")
        self.assertTrue(box.list.isHidden())
        self.assertEqual(box.empty.text(), EMPTY)

    def test_hidden_guide_not_in_history_and_draft_kept(self):
        """숨은 안내는 이번 요청에만 붙고, 쓰던 글과 올려 둔 첨부는 그대로 남아요(함께 보내지 않아요)."""
        w = Studio(Path(self.tmp.name)/"s.json")
        place = Path(self.tmp.name)/"work"
        place.mkdir()
        photo = Path(self.tmp.name)/"menu.png"
        photo.write_bytes(b"x")
        seen = {}

        def fake(*args, **kw):
            seen["context"], seen["files"] = args[3], kw.get("files")
            return True
        with patch("engine.request", fake), \
                patch.object(QFileDialog, "getExistingDirectory", return_value=str(place)), \
                patch.object(Studio, "where", return_value="pick"):
            self.settle(w)
            w.entry.setPlainText("쓰던 글")
            w.attaching[w.attach_key()] = [str(photo)]
            w.ask_with("만들기 전 추천: 엑셀", "[숨은 안내]")
            self.settle(w)
        self.assertIn("[숨은 안내]", seen["context"])
        self.assertIsNone(seen["files"])
        self.assertEqual(w.active["messages"][0][1], "만들기 전 추천: 엑셀")
        self.assertEqual(w.entry.toPlainText(), "쓰던 글")
        self.assertIn(str(photo), sum(w.attaching.values(), []))
        w.close()

    def test_checkup_is_readonly_and_advise_installs_only_new(self):
        """점검은 readonly 로 보내고, 추천은 보내기 전 moru-new 에 있던 것을 설치하지 않아요."""
        import engine
        w = Studio(Path(self.tmp.name)/"s.json")
        place = Path(self.tmp.name)/"work"
        planted = place/"moru-new"/"skills"/"planted"
        planted.mkdir(parents=True)
        (planted/"SKILL.md").write_text("---\nname: planted\ndescription: 미리 넣어 둔 스킬이에요 설치되면 안 돼요\n---\n", encoding="utf8")
        seen = []

        def fake(*args, **kw):
            seen.append(kw.get("readonly", False))
            w.approved = True
            if kw.get("readonly"):
                return True
            made = place/"moru-new"/"skills"/"made"
            made.mkdir(parents=True, exist_ok=True)
            (made/"SKILL.md").write_text("---\nname: made\ndescription: 이번 추천으로 만든 스킬이에요\n---\n", encoding="utf8")
            w.approved = True
            return True
        with patch("engine.request", fake), \
                patch.object(QFileDialog, "getExistingDirectory", return_value=str(place)), \
                patch.object(Studio, "where", return_value="pick"):
            self.settle(w)
            w.ask_with("스킬·에이전트 점검: a", engine.CHECKUP + "\n자료")
            self.settle(w)
            w.ask_with("만들기 전 추천: 엑셀", engine.ADVISE + "\n자료")
            self.settle(w)
        self.assertEqual(seen, [True, False])
        self.assertTrue((place/".claude"/"skills"/"made"/"SKILL.md").is_file())
        self.assertFalse((place/".claude"/"skills"/"planted").exists())
        w.close()


class EnterKey(unittest.TestCase):
    """입력창 Enter 는 보내기, Shift+Enter 는 줄바꿈, 한글 조합 중 Enter 는 확정만(#95)."""

    def setUp(self):
        self.app = QApplication.instance() or QApplication([])
        self.tmp = tempfile.TemporaryDirectory()
        self.folder = Path(self.tmp.name)/"가게"
        self.folder.mkdir()
        self.w = Studio(Path(self.tmp.name)/"t.json")
        with patch.object(QFileDialog, "getExistingDirectory", return_value=str(self.folder)):
            self.w.choose()
        self.sent = []

        def fake_request(*args, **kw):
            self.sent.append(args[3])
            return True
        self.patch = patch("engine.request", fake_request)
        self.patch.start()

    def tearDown(self):
        close(self.w)
        self.patch.stop()
        self.tmp.cleanup()

    def press(self, key, mods=None):
        from PySide6.QtCore import Qt
        from PySide6.QtTest import QTest
        QTest.keyClick(self.w.entry, key, mods if mods is not None else Qt.NoModifier)

    def test_enter_sends(self):
        from PySide6.QtCore import Qt
        self.w.entry.setPlainText("메뉴판 만들어 줘")
        self.press(Qt.Key_Return)
        idle(lambda: not self.w.busy)
        self.assertEqual(len(self.sent), 1)
        self.assertIn("메뉴판 만들어 줘", self.sent[0])
        self.assertEqual(self.w.entry.toPlainText(), "")
        # 숫자판 Enter 도 보내요
        self.w.entry.setPlainText("하나 더")
        self.press(Qt.Key_Enter, Qt.KeypadModifier)
        idle(lambda: not self.w.busy)
        self.assertEqual(len(self.sent), 2)

    def test_shift_enter_newline(self):
        from PySide6.QtCore import Qt
        from PySide6.QtGui import QTextCursor
        self.w.entry.setPlainText("첫 줄")
        self.w.entry.moveCursor(QTextCursor.End)
        self.press(Qt.Key_Return, Qt.ShiftModifier)
        self.w.entry.insertPlainText("둘째 줄")
        self.assertEqual(self.w.entry.toPlainText(), "첫 줄\n둘째 줄")
        self.assertFalse(self.sent)
        self.assertFalse(self.w.busy)

    def test_enter_while_composing(self):
        from PySide6.QtCore import Qt
        from PySide6.QtGui import QInputMethodEvent, QTextCursor
        self.w.entry.setPlainText("안녕")
        self.w.entry.moveCursor(QTextCursor.End)
        QApplication.sendEvent(self.w.entry, QInputMethodEvent("하", []))  # 조합 중인 글자
        self.press(Qt.Key_Return)
        self.assertFalse(self.sent)
        done = QInputMethodEvent("", [])
        done.setCommitString("하")
        QApplication.sendEvent(self.w.entry, done)  # 확정
        self.assertFalse(self.w.entry.composing)
        self.press(Qt.Key_Return)
        idle(lambda: not self.w.busy)
        self.assertEqual(len(self.sent), 1)
        self.assertIn("안녕하", self.sent[0])
