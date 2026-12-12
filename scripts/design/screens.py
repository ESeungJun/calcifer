"""화면 확인(docs/도구.md): 같은 조건으로 화면 세 장을 찍는다: 첫 화면, 대화 중, 작은 창+긴 경로.
사용: QT_QPA_PLATFORM=offscreen python scripts/design/screens.py <저장 폴더> <접두어>
가짜 폴더·기록은 .work/ 아래에 만든다. 저장소 루트에서 실행한다."""
import json, sys, tempfile
from pathlib import Path
sys.path.insert(0, str(Path.cwd()))
from studio import Studio, QApplication

out, prefix = Path(sys.argv[1]), sys.argv[2]
app = QApplication.instance() or QApplication([])
import studio
studio.setup(app)
(Path.cwd()/".work").mkdir(exist_ok=True)
tmp = Path(tempfile.mkdtemp(dir=Path.cwd()/".work"))
folder = tmp/"카페-메뉴판"
folder.mkdir()
longf = tmp/("아주-긴-폴더-이름이-들어간-프로젝트-경로-" * 3)
longf.mkdir()
msgs = [["나   ·   Claude Code   /   기본 모델   /   자동", "동네 카페 메뉴판을 웹페이지로 만들고 싶어. 어떤 도구가 좋을까?"],
        ["답변", "처음이라면 HTML과 CSS 한 파일로 시작하는 걸 추천해요.\n- 설치할 것이 없고 브라우저로 바로 열 수 있어요.\n- 나중에 메뉴가 늘면 같은 파일을 고치기만 하면 돼요."],
        ["변경 계획", "index.html 과 style.css 두 파일을 새로 만들어요."]]
db = tmp/"s.json"
db.write_text(json.dumps([dict(folder=str(folder), title="카페 메뉴판 웹페이지", messages=msgs, count=1),
                          dict(folder=str(longf), title="매주 정산 자동화", messages=[], count=0),
                          dict(folder=str(folder), title="폴더 설명 듣기", messages=[], count=0)], ensure_ascii=False), encoding="utf8")
empty = tmp/"e.json"
w = Studio(empty); w.resize(1050, 704); w.show(); app.processEvents()
w.grab().save(str(out/f"{prefix}_1_첫화면.png")); w.close()
w = Studio(db); w.resize(1050, 704); w.show(); app.processEvents()
w.progress.setText("2/3  구현 진행 중"); w.grab().save(str(out/f"{prefix}_2_대화중.png")); w.close()
w = Studio(db); w.resize(890, 570); w.show(); w.focus(1); w.entry.setPlainText("매주 월요일마다 엑셀 정산표를 합쳐서 요약해 주는 걸 만들고 싶어"); app.processEvents()
w.grab().save(str(out/f"{prefix}_3_작은창.png")); w.close()
print("ok")
# 넓은 창: 오른쪽 파일 패널과 마지막 변경 표시(#22)
(folder/"images").mkdir(exist_ok=True)
for rel in ("index.html", "style.css", "images/hero.png", "메뉴_가격표.xlsx"):
    (folder/rel).write_text("x", encoding="utf8")
w = Studio(db); w.resize(1280, 760); w.show(); app.processEvents()
w.summarize(("파일 3개를 만들고, 1개를 고쳤어요.", True, (["index.html", "style.css", "images/hero.png"], ["메뉴_가격표.xlsx"])))
for _ in range(30):  # 파일 목록은 뒤에서 읽힌다
    app.processEvents()
    import time; time.sleep(0.03)
w.grab().save(str(out/f"{prefix}_4_넓은창.png")); w.close()
print("ok")
