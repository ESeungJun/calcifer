"""docs/시나리오.md 의 시나리오를 실제 Moru 창(Studio)에서 처음부터 끝까지 돌린다.

시작 상태: 시나리오마다 새 기록 파일과 빈 작업 폴더(.work/verify-run/<시각>/ 아래), 가짜 claude(fake_cli.py),
창 1050×704, 라이트, 화면 없음(QT_QPA_PLATFORM=offscreen). 실제 AI·계정은 쓰지 않는다.
OS 대화상자(폴더 고르기·이름 바꾸기·저장 위치)만 대신 답하고, 변경 확인 창은 실제 버튼을 누른다.

사용: python scripts/verify/scenarios.py [캡처 폴더] [--only SC-01]
결과: 모두 통과면 0, 하나라도 실패면 1, Windows 면 2(지원 안 함). 실패하면 시나리오·단계·기대·실제를 한 줄로 출력한다.
"""
import json
import os
import sys
import time
from datetime import datetime
from pathlib import Path
from unittest.mock import patch

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

import studio  # noqa: E402  (경로를 넣은 뒤에 가져온다)
from studio import QApplication, QFileDialog, QInputDialog, QMessageBox, QPushButton, QTimer, Studio  # noqa: E402

LIMIT = 20  # 한 단계를 기다리는 최대 초


class Fail(Exception):
    pass


class Run:
    """한 번의 실행. 가짜 CLI 를 PATH 맨 앞에 두고, 시나리오마다 새 창을 연다."""

    def __init__(self, shots):
        self.app = QApplication.instance() or QApplication([])
        studio.setup(self.app)
        self.shots = Path(shots) if shots else None
        if self.shots:
            self.shots.mkdir(parents=True, exist_ok=True)
        self.base = ROOT/".work"/"verify-run"/datetime.now().strftime("%Y%m%d-%H%M%S")
        self.state = self.base/"state"
        self.state.mkdir(parents=True)
        bin_dir = self.base/"bin"
        bin_dir.mkdir()
        fake = bin_dir/"claude"
        fake.write_text(f'#!/bin/sh\nexec "{sys.executable}" "{Path(__file__).with_name("fake_cli.py")}" "$@"\n')
        fake.chmod(0o755)
        os.environ["FAKE_STATE"] = str(self.state)
        os.environ["PATH"] = str(bin_dir) + os.pathsep + os.environ.get("PATH", "")
        self.choice = None  # 다음 변경 확인 창에서 누를 버튼 글자
        self.dialogs = 0  # 계획 창 캡처 번호(같은 이름으로 덮어쓰지 않게)
        self.sc = ""
        self.window = None

    # ── 도우미 ──
    def login(self, on):
        flag = self.state/"logged_in"
        flag.touch() if on else flag.unlink(missing_ok=True)

    def open(self, db):
        self.window = Studio(db)
        self.window.resize(1050, 704)
        self.window.show()
        self.wait("준비 상태 확인", lambda: self.window.ready is not None)
        return self.window

    def wait(self, step, cond, limit=LIMIT):
        end = time.monotonic() + limit
        while time.monotonic() < end:
            self.app.processEvents()
            if cond():
                return
            time.sleep(0.02)
        raise Fail(f"{self.sc} {step}: {limit}초 안에 기대한 상태가 되지 않았어요")

    def expect(self, step, ok, expected, actual):
        if not ok:
            raise Fail(f"{self.sc} {step}: 기대 {expected!r} / 실제 {actual!r}")

    def shot(self, name, widget=None):
        if self.shots:
            self.app.processEvents()  # 글자가 바뀐 뒤 배치가 다시 잡힌 화면을 찍는다
            (widget or self.window).grab().save(str(self.shots/f"{self.sc}_{name}.png"))

    def send(self, text, folder=None):
        w = self.window
        w.entry.setPlainText(text)
        with patch.object(QFileDialog, "getExistingDirectory", return_value=str(folder or "")), \
                patch.object(Studio, "where", return_value="pick"):  # 폴더 안내 창(#88)에서 [폴더 고르기]
            w.send.click()

    def done(self, step):
        self.wait(step, lambda: not self.window.busy)
        self.app.processEvents()
        return self.window.progress.text()

    def answer_dialog(self, box):
        """변경 확인 창이 뜨면 캡처한 뒤 self.choice 글자의 버튼을 실제로 누른다."""
        def press():
            for rel in getattr(self, "uncheck", ()):  # 되돌리기 확인 창: 이 파일은 체크를 끈다
                box.check(rel, False)
            self.uncheck = ()
            self.dialogs += 1
            self.shot(f"계획창{self.dialogs}_{self.choice.replace(' ', '')}", box)
            for b in box.buttons():
                if b.text() == self.choice:
                    b.click()
                    return
            box.reject()
        QTimer.singleShot(100, press)
        return ORIGINAL_EXEC(box)

    def folder(self, name):
        path = self.base/self.sc/name
        path.mkdir(parents=True)
        return path

    # ── 시나리오 ──
    def sc01(self):
        self.login(False)
        w = self.open(self.base/"SC-01.json")
        self.expect("1. 안내 띠", not w.notice_box.isHidden(), "띠 보임", "숨김")
        self.expect("1. 로그인 명령", w.notice_code.text() == "claude auth login", "claude auth login", w.notice_code.text())
        self.shot("1_로그인필요")
        place = self.folder("빈폴더")
        self.send("안녕", place)
        self.expect("2. 로그인 전 보내기", not w.sessions and not w.busy, "대화 안 생김", f"대화 {len(w.sessions)}개")
        self.login(True)
        again = next(b for b in w.notice_box.findChildren(QPushButton) if b.text() == "다시 확인")
        again.click()
        self.wait("3. 다시 확인 뒤 띠 사라짐", lambda: w.notice_box.isHidden())
        self.shot("3_로그인됨")
        self.send("이 폴더에 뭐가 있어?", place)
        self.expect("4. 폴더 고르기", w.active and w.active["folder"] == str(place), str(place), w.active and w.active["folder"])
        status = self.done("5. 답 기다리기")
        last = w.active["messages"][-1]
        self.expect("5. 답이 대화에", "아직 파일이 없어요" in last[1], "답변 본문", last)
        self.expect("5. 진행 줄", status == "응답을 마쳤어요.", "응답을 마쳤어요.", status)
        self.shot("5_첫답")

    def sc02(self):
        self.login(True)
        w = self.open(self.base/"SC-02.json")
        place = self.folder("가게")
        self.choice = "그대로 두기"
        self.send("가게 메뉴 페이지를 만들어 줘", place)
        status = self.done("2. 그대로 두기")
        self.expect("2. 파일 안 생김", not (place/"index.html").exists(), "index.html 없음", "있음")
        self.expect("2. 진행 줄", status == "파일을 바꾸지 않았어요.", "파일을 바꾸지 않았어요.", status)
        self.shot("2_그대로둠")
        self.choice = "변경 시작"
        seen = []
        w.event.connect(lambda msg: seen.append(msg[0]) if msg and isinstance(msg[0], str) else None)
        self.send("가게 메뉴 페이지를 만들어 줘")
        status = self.done("3. 변경 시작")
        self.expect("3. 파일 생김", (place/"index.html").exists(), "index.html 있음", "없음")
        self.expect("3. 빈 폴더에서도 되돌리기 가능", not w.undo.isHidden(), "변경 되돌리기 보임", w.active["messages"][-1])
        mark = w.files.marks.kind(w.files.model.index(str(place/"index.html")))
        self.expect("3. 오른쪽 파일에 새로 표시", mark == "새로", "새로", mark)
        self.expect("3. 진행 줄", status == "응답을 마쳤어요.", "응답을 마쳤어요.", status)
        steps = [s for s in seen if "진행 중" in s]
        self.expect("4. 단계 표시", any("구현 진행 중" in s for s in steps), "구현 진행 중", steps)
        self.shot("3_변경완료")
        self.send("천천히 메뉴를 하나 더 만들어 줘")
        self.wait("5. 단계 시작", lambda: "진행 중" in w.progress.text() and "1/" in w.progress.text())
        w.stop_button.click()
        status = self.done("5. 중지")
        self.expect("5. 진행 줄", status == "중지했어요.", "중지했어요.", status)
        self.expect("5. 입력창 다시 열림", w.send.isEnabled() and w.entry.isEnabled(), "보내기 가능", "막힘")
        bodies = [m[1] for m in w.active["messages"][-3:]]
        self.expect("5. 중지 안내", not any("실행 실패" in b for b in bodies), "실패 문구 없음", bodies)
        self.shot("5_중지")

    def sc03(self):
        self.login(True)
        db = self.base/"SC-03.json"
        menu, memo = str(self.folder("메뉴")), str(self.folder("메모"))
        db.write_text(json.dumps([
            dict(folder=menu, title="가게 메뉴", count=1, messages=[["나", "메뉴 만들어 줘"], ["답변", "메뉴를 만들었어요."]]),
            dict(folder=memo, title="회의 메모", count=0, messages=[["나", "정리해 줘"], ["답변", "정리했어요."]]),
        ], ensure_ascii=False), encoding="utf8")
        w = self.open(db)
        w.search.setText("메뉴")
        shown = [g.child(c).text(0).strip() for g in map(w.chats.topLevelItem, range(w.chats.topLevelItemCount()))
                 if not g.isHidden() for c in range(g.childCount()) if not g.child(c).isHidden()]
        self.expect("1. 검색", shown == ["가게 메뉴"], ["가게 메뉴"], shown)
        self.shot("1_검색")
        w.search.clear()
        w.focus(0)
        with patch.object(QInputDialog, "getText", return_value=("점심 메뉴", True)):
            w.rename()
        row = w.chats.currentItem().text(0).strip()
        self.expect("2. 이름 변경", row == "점심 메뉴", "점심 메뉴", row)
        w.copy()
        clip = QApplication.clipboard().text()
        self.expect("3. 답변 복사", clip == "메뉴를 만들었어요.", "메뉴를 만들었어요.", clip)
        out = self.base/self.sc/"내보낸 대화.txt"
        with patch.object(QFileDialog, "getSaveFileName", return_value=(str(out), "")):
            w.export()
        text = out.read_text(encoding="utf8") if out.exists() else ""
        self.expect("4. 내보내기", "메뉴 만들어 줘" in text and "메뉴를 만들었어요." in text, "대화 전체", text)
        self.shot("4_가져가기")

    def sc04(self):
        self.login(True)
        db = self.base/"SC-04.json"
        place = str(self.folder("가게"))
        db.write_text(json.dumps([dict(folder=place, title="가게", count=0, messages=[["나", "안녕"], ["답변", "반가워요."]])],
                                 ensure_ascii=False), encoding="utf8")
        w = self.open(db)
        w.entry.setPlainText("메뉴에 가격도 넣어 줘")
        w.close()  # 닫을 때 초안을 저장한다
        w = self.open(db)
        self.expect("2. 대화 유지", w.active and w.active["messages"][-1][1] == "반가워요.", "반가워요.", w.active)
        self.expect("2. 초안 유지", w.entry.toPlainText() == "메뉴에 가격도 넣어 줘", "메뉴에 가격도 넣어 줘", w.entry.toPlainText())
        self.shot("2_다시열기")
        w.close()
        db.write_text("{망가진", encoding="utf8")
        w = self.open(db)
        kept = list(db.parent.glob("sessions.broken-*.json")) + list(db.parent.glob(db.stem+".broken-*.json"))
        self.expect("3. 깨진 기록 안내", bool(w.notice), "안내 있음", w.notice)
        self.expect("3. 원본 보관", bool(kept), "broken 파일", [p.name for p in db.parent.iterdir()])
        self.shot("3_깨진기록")

    def sc05(self):
        self.login(True)
        place = self.folder("가게")
        db = self.folder("data")/"sessions.json"  # 사본 폴더(data/snapshots)를 다른 시나리오와 나누지 않게
        w = self.open(db)
        (place/"menu.txt").write_text("김밥", encoding="utf8")
        store = db.parent/"snapshots"
        self.choice = "그대로 두기"
        self.send("가격을 넣어 메뉴 페이지를 만들어 줘", place)
        self.done("1. 그대로 두기")
        left = list(store.iterdir()) if store.exists() else []
        self.expect("1. 거절하면 사본을 버림", not left, "사본 없음", left)
        self.expect("1. 되돌리기 버튼 없음", w.undo.isHidden(), "숨김", "보임")
        self.choice = "변경 시작"
        self.send("가격을 넣어 메뉴 페이지를 만들어 줘")
        self.done("2. 변경 시작")
        title, body = w.active["messages"][-1][:2]
        self.expect("2. 변경 요약 카드", title == "변경 요약" and "새 파일  index.html" in body
                    and "고친 파일  menu.txt" in body, "index.html 새 파일, menu.txt 고침", body)
        self.expect("2. 되돌리기 버튼", not w.undo.isHidden(), "보임", "숨김")
        names = sorted(p.name for p in place.rglob("*"))
        self.expect("2. 사용자 폴더에 보관 파일 없음", names == ["index.html", "menu.txt"], ["index.html", "menu.txt"], names)
        self.shot("2_변경요약")
        self.send("무엇이 바뀌었어?")
        self.done("3. 질문 뒤에도")
        self.expect("3. 질문 뒤에도 되돌리기 버튼", not w.undo.isHidden(), "보임", "숨김")
        self.choice = "되돌리기"
        self.uncheck = ("menu.txt",)  # 4: index.html 만 되돌린다
        w.undo.click()
        self.wait("4. 골라 되돌리기 끝", lambda: w.active["messages"][-1][0] == "되돌리기" and not w.busy)
        self.expect("4. 새 파일 치움", not (place/"index.html").exists(), "index.html 없음", "있음")
        menu = (place/"menu.txt").read_text(encoding="utf8")
        self.expect("4. 고르지 않은 파일은 그대로", menu != "김밥", "바뀐 내용 유지", menu)
        self.expect("4. 버튼 남음", not w.undo.isHidden(), "보임", "숨김")
        mark = w.files.marks.kind(w.files.model.index(str(place/"menu.txt")))
        self.expect("4. 남은 변경 표시", mark == "고침", "고침", mark)
        self.shot("4_골라되돌림")
        count = len(w.active["messages"])
        w.undo.click()
        self.wait("5. 되돌리기 끝", lambda: len(w.active["messages"]) > count and not w.busy)
        menu = (place/"menu.txt").read_text(encoding="utf8")
        self.expect("5. 고친 파일 복구", menu == "김밥", "김밥", menu)
        self.expect("5. 되돌리기 안내", w.active["messages"][-1][0] == "되돌리기", "되돌리기 카드", w.active["messages"][-1])
        self.expect("5. 버튼 숨김", w.undo.isHidden(), "숨김", "보임")
        self.shot("5_되돌림")


    def sc06(self):
        """사진·파일을 첨부해 보내면 대화 안에 사진이 보이고, AI 가 첨부를 읽을 수 있다."""
        from PySide6.QtGui import QColor, QImage
        from PySide6.QtWidgets import QLabel
        self.login(True)
        w = self.open(self.base/"SC-06.json")
        place = self.folder("가게")
        photo = self.base/self.sc/"메뉴판 사진.png"
        image = QImage(480, 320, QImage.Format_RGB32)
        image.fill(QColor(242, 107, 58))
        image.save(str(photo), "PNG")
        note = self.base/self.sc/"가격표.txt"
        note.write_text("김밥 3000원", encoding="utf8")
        w.attach_files([str(photo), str(note)])
        self.expect("1. 첨부 줄", w.tray.paths == [str(photo), str(note)], "사진·파일 2개", w.tray.paths)
        self.shot("1_첨부")
        self.send("이 사진 분위기 어때?", place)
        status = self.done("2. 보내기")
        self.expect("2. 진행 줄", status == "응답을 마쳤어요.", "응답을 마쳤어요.", status)
        thumbs = [t for t in w.thread.findChildren(QLabel) if t.objectName() == "thumb"]
        self.expect("2. 말풍선에 사진", len(thumbs) == 1, "사진 1장", len(thumbs))
        answer = w.active["messages"][-1][1]
        self.expect("3. AI 가 첨부를 읽음", "메뉴판 사진.png" in answer and "가격표.txt" in answer,
                    "두 첨부 이름이 답에 나옴", answer)
        self.expect("3. 첨부 줄 비움", not w.tray.paths, "비움", w.tray.paths)
        self.shot("2_보낸뒤")

    def sc07(self):
        """변경을 마친 폴더에서 결과 공유로 고른 파일만 zip 으로 묶는다. 비밀값 파일은 기본으로 빠진다."""
        import zipfile
        from sharebox import ShareBox
        self.login(True)
        w = self.open(self.base/"SC-07.json")
        place = self.folder("가게")
        (place/"menu.txt").write_text("김밥", encoding="utf8")
        (place/".env").write_text("KEY=비밀", encoding="utf8")
        self.choice = "변경 시작"
        self.send("메뉴 페이지를 만들어 줘", place)
        self.done("1. 변경 시작")
        self.expect("1. index.html 생김", (place/"index.html").exists(), "있음", "없음")
        out = self.base/self.sc/"가게-결과.zip"
        seen = {}
        real = ShareBox.exec

        def fake(box):
            def press():
                seen["picked"] = sorted(box.picked())
                seen["all"] = [e.rel for e in box.entries]
                self.shot("2_공유창", box)
                box.check("menu.txt", False)
                box.save_button.click()
            box.when_loaded(lambda: QTimer.singleShot(50, press))
            return real(box)
        self.choice = "닫기"
        with patch.object(ShareBox, "exec", fake), \
                patch.object(QFileDialog, "getSaveFileName", return_value=(str(out), "")):
            w.share_button.click()
        self.expect("2. 목록에 .env 도 보임", ".env" in seen.get("all", []), ".env 있음", seen.get("all"))
        self.expect("2. .env 는 기본 해제", seen.get("picked") == ["index.html", "menu.txt"],
                    ["index.html", "menu.txt"], seen.get("picked"))
        names = zipfile.ZipFile(out).namelist() if out.exists() else None
        self.expect("3. 고른 파일만 zip 에", names == ["index.html"], ["index.html"], names)
        status = w.progress.text()
        self.expect("3. 진행 줄 안내", status == "파일 1개를 zip 으로 저장했어요.", "파일 1개를 zip 으로 저장했어요.", status)
        self.shot("3_저장뒤")


    def sc08(self):
        """사이트에서 복사한 연결 설정을 붙여 넣어 열쇠를 채우고 확인·저장한 뒤, 질문에 그 연결의 읽기 도구만 쓰인다."""
        from connectbox import ConnectBox
        self.login(True)
        w = self.open(self.base/"SC-08"/"s.json")
        place = self.folder("가게")
        server = Path(__file__).with_name("fake_mcp.py")
        paste = json.dumps({"mcpServers": {"notion": {"command": sys.executable, "args": [str(server)],
                                                      "env": {"FAKE_TOKEN": "<YOUR_TOKEN>"}}}}, indent=2)
        seen = {}
        real = ConnectBox.exec

        def fake(box):
            def step1():
                box.paste.setPlainText(paste)
                box.read_button.click()
                seen["fields"] = [f[2] for f in box.fields]
                seen["locked"] = box.save_button.isEnabled()
                box.fields[0][3].setText("good")
                self.shot("1_붙여넣기", box)
                box.after.append(lambda: QTimer.singleShot(50, step2))
                box.save_button.click()

            def step2():
                seen["list"] = [box.list.item(i).text() for i in range(box.list.count())]
                seen["note"] = box.note.text()
                self.shot("1_저장뒤", box)
                box.accept()
            QTimer.singleShot(50, step1)
            return real(box)
        with patch.object(ConnectBox, "exec", fake):
            w.links_button.click()
        self.expect("1. 열쇠 칸", seen.get("fields") == ["FAKE_TOKEN"], ["FAKE_TOKEN"], seen.get("fields"))
        self.expect("1. 채우기 전 저장 꺼짐", seen.get("locked") is False, False, seen.get("locked"))
        want = "notion   할 수 있는 일 2가지 (질문에도 쓰는 읽기 1가지)"
        self.expect("1. 목록에 남음", seen.get("list") == [want], [want], seen.get("list") or seen.get("note"))
        self.expect("2. 왼쪽 아래 수", w.links_button.text() == "도구 연결  1", "도구 연결  1", w.links_button.text())
        self.send("노션에서 이번 주 메뉴 찾아 줘", place)
        self.done("3. 질문")
        answer = w.sessions[-1]["messages"][-1][1] if w.sessions else ""
        want = "연결 도구 mcp__notion__search 를 쓸 수 있어요. 열쇠는 환경 변수 1개로 받았어요."
        self.expect("3. 읽기 도구만·열쇠는 환경 변수로", answer == want, want, answer)
        self.shot("3_답")


    def sc09(self):
        """깔아 둔 스킬·에이전트의 고칠 점을 보고, 하고 싶은 일을 적어 형태 추천을 받은 뒤 승인하면 스킬이 만들어진다."""
        from extbox import ExtBox
        self.login(True)
        w = self.open(self.base/"SC-09"/"s.json")
        home = self.folder("home")
        place = self.folder("정산")
        good = home/".claude"/"skills"/"menu-page"
        good.mkdir(parents=True)
        (good/"SKILL.md").write_text("---\nname: menu-page\ndescription: 가게 메뉴판 웹페이지를 만들거나 고칠 때 써요\n---\n본문\n",
                                     encoding="utf8")
        bare = home/".claude"/"skills"/"memo"
        bare.mkdir()
        (bare/"SKILL.md").write_text("메모를 정리해요\n", encoding="utf8")
        w.ext_home = home
        seen = {}
        real = ExtBox.exec

        def fake(box):
            def step():
                seen["rows"] = [box.list.item(i).text() for i in range(box.list.count())]
                box.wish.setPlainText("매주 받은 엑셀을 합쳐서 요약해 주는 일")
                self.shot("1_목록", box)
                self.choice = "변경 시작"
                with patch.object(QFileDialog, "getExistingDirectory", return_value=str(place)), \
                        patch.object(Studio, "where", return_value="pick"):
                    box.advise_button.click()
            QTimer.singleShot(50, step)
            return real(box)
        with patch.object(ExtBox, "exec", fake):
            w.ext_button.click()
        rows = seen.get("rows") or []
        self.expect("1. 목록 2개", len(rows) == 2, 2, rows)
        self.expect("1. 머리말 없는 스킬이 위에 이유와 함께", rows and rows[0].startswith("memo") and "고칠 점: 머리말" in rows[0],
                    "memo + 고칠 점: 머리말…", rows[:1])
        self.done("2. 추천과 승인 뒤 만들기")
        texts = [m[1] for m in w.active["messages"]] if w.active else []
        self.expect("2. 화면에는 적은 일만", texts[:1] == ["만들기 전 추천: 매주 받은 엑셀을 합쳐서 요약해 주는 일"],
                    "만들기 전 추천: …", texts[:1])
        self.expect("2. 형태 추천이 계획에", any("추천: 스킬" in t for t in texts), "추천: 스킬", texts)
        made = place/".claude"/"skills"/"excel-summary"/"SKILL.md"
        self.expect("3. 승인 뒤 Moru 가 .claude 로 설치", made.is_file() and not (place/"moru-new").exists(), str(made), "없음")
        self.expect("3. 설치 안내", any("excel-summary 을(를) 이 폴더에 설치했어요" in t for t in texts), "설치했어요", texts[-2:])
        self.shot("3_만든뒤")

        def again(box):
            seen["after"] = [box.items[i].name for i in range(len(box.items))]
            QTimer.singleShot(0, box.reject)
            return real(box)
        with patch.object(ExtBox, "exec", again):
            w.ext_button.click()
        self.expect("4. 새 스킬이 이 폴더에", "excel-summary" in (seen.get("after") or []), "excel-summary", seen.get("after"))


    def sc10(self):
        """취향을 말하면 기억하고, 다음 요청에 붙고, 설정에서 지우면 더는 붙지 않는다."""
        from settingsbox import SettingsBox
        self.login(True)
        w = self.open(self.base/"SC-10"/"s.json")
        place = self.folder("서랍")
        self.send("앞으로 설명은 비유를 섞어서 짧게 해 줘. 이 폴더는 뭐야?", place)
        self.done("1. 취향 말하기")
        texts = [m[1] for m in w.active["messages"]]
        self.expect("1. 표식 줄은 대화에 안 보임", not any("MORU_MEMORY" in t for t in texts), "표식 없음", texts)
        self.expect("1. '기억했어요' 안내", any(t.startswith("기억했어요: 설명은 비유를 섞어 짧게") for t in texts),
                    "기억했어요: 설명은 비유를 섞어 짧게", texts[-2:])
        self.shot("1_기억했어요")
        self.send("다른 폴더 이야기도 해 줘")
        self.done("2. 다음 요청")
        last = w.active["messages"][-1][1]
        self.expect("2. 기억이 다음 요청에 붙음", last.startswith("기억한 대로"), "기억한 대로 …", last)
        seen = {}
        real = SettingsBox.exec

        def fake(box):
            def step():
                seen["rows"] = [box.list.item(i).text() for i in range(box.list.count())]
                self.shot("3_설정_기억", box)
                box.list.item(0).setSelected(True)
                box.remove()
                seen["after"] = box.list.count()
                box.accept()
            QTimer.singleShot(50, step)
            return real(box)
        with patch.object(SettingsBox, "exec", fake):
            w.settings_button.click()
        self.expect("3. 설정 창에 기억 한 줄", seen.get("rows") == ["설명은 비유를 섞어 짧게"], "설명은 비유를 섞어 짧게", seen.get("rows"))
        self.expect("3. 지우기", seen.get("after") == 0, 0, seen.get("after"))
        self.send("하나 더 알려 줘")
        self.done("4. 지운 뒤 요청")
        last = w.active["messages"][-1][1]
        self.expect("4. 지운 기억은 붙지 않음", "기억한 대로" not in last and "섞였어요" not in last, "기억 없이 답", last)


SCENARIOS = {"SC-01": Run.sc01, "SC-02": Run.sc02, "SC-03": Run.sc03, "SC-04": Run.sc04, "SC-05": Run.sc05,
             "SC-06": Run.sc06, "SC-07": Run.sc07, "SC-08": Run.sc08, "SC-09": Run.sc09, "SC-10": Run.sc10}
ORIGINAL_EXEC = QMessageBox.exec


def main(argv):
    if sys.platform == "win32":
        print("가짜 claude 를 sh 스크립트로 감싸서 macOS·Linux 에서만 돌아요. Windows 는 손으로 확인해 주세요.")
        return 2
    only = argv[argv.index("--only")+1] if "--only" in argv else None
    shots = next((a for a in argv if not a.startswith("--") and a != only), None)
    run = Run(shots)
    failed = 0
    with patch.object(QMessageBox, "exec", lambda box: run.answer_dialog(box)):
        for sc, body in SCENARIOS.items():
            if only and sc != only:
                continue
            run.sc = sc
            try:
                body(run)
                print(f"✅ {sc}")
            except Fail as exc:
                failed += 1
                print(f"❌ {exc}")
            except Exception as exc:  # 화면 구조가 바뀌어 스크립트가 못 따라간 것도 실패로 본다
                failed += 1
                print(f"❌ {sc} 스크립트 오류: {type(exc).__name__}: {exc}")
            finally:
                if run.window:
                    if run.window.busy:
                        run.window.stop.cancel()
                    run.window.close()
                    run.window = None
    print(f"시나리오 {len(SCENARIOS) if not only else 1}개 중 실패 {failed}개. 기록: {run.base}")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
