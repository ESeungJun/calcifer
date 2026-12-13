"""README 화면(#56): 가짜 폴더·대화로 대표 화면과 기능 화면을 찍어 docs/images/ 에 둔다.
사용: QT_QPA_PLATFORM=offscreen python scripts/design/readme_shots.py  (저장소 루트에서)
실제 홈 폴더·계정·연결을 읽지 않는다: 가짜 폴더는 .work/ 아래 임시 폴더(끝나면 지움)에 만들고,
Claude Code 설정 읽기와 CLI 설치·로그인 확인은 막아 '준비됨'으로 둔다(찍는 기기에 따라 안내 띠가 끼지 않게, #71)."""
import json
import shutil
import sys
import tempfile
import time
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path.cwd()))
from studio import QApplication, Studio  # noqa: E402
import studio  # noqa: E402

OUT = Path.cwd()/"docs"/"images"
OUT.mkdir(parents=True, exist_ok=True)
app = QApplication.instance() or QApplication([])
studio.setup(app)
(Path.cwd()/".work").mkdir(exist_ok=True)
tmp = Path(tempfile.mkdtemp(dir=Path.cwd()/".work"))  # 이 스크립트가 만든 폴더만 끝에서 지운다


def settle(seconds=0.6):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        app.processEvents()
        time.sleep(0.02)


cafe, money = tmp/"카페-메뉴판", tmp/"매주-정산"
for f in (cafe, money):
    f.mkdir()
(cafe/"images").mkdir()
for rel in ("index.html", "style.css", "images/hero.png", "메뉴_가격표.xlsx"):
    (cafe/rel).write_text("x", encoding="utf8")
msgs = [["나   ·   Claude Code   /   기본 모델   /   자동", "동네 카페 메뉴판을 웹페이지로 만들고 싶어. 어떤 도구가 좋을까?"],
        ["답변", "처음이라면 HTML과 CSS 한 파일로 시작하는 걸 추천해요.\n- 설치할 것이 없고 브라우저로 바로 열 수 있어요.\n"
                 "- 나중에 메뉴가 늘면 같은 파일을 고치기만 하면 돼요."],
        ["변경 계획", "index.html 과 style.css 두 파일을 새로 만들어요."]]
db = tmp/"s.json"
db.write_text(json.dumps([dict(folder=str(cafe), title="카페 메뉴판 웹페이지", messages=msgs, count=1),
                          dict(folder=str(money), title="엑셀 정산표 합치기", messages=[], count=0),
                          dict(folder=str(cafe), title="폴더 설명 듣기", messages=[], count=0)], ensure_ascii=False),
              encoding="utf8")

import engine  # noqa: E402

with patch("connections.from_claude", return_value=[]), \
        patch("engine.readiness", side_effect=lambda service: engine.Readiness("ready", service.name)):
    w = Studio(db)
    w.set_theme("light")
    w.resize(1280, 760)
    w.show()
    w.summarize(("파일 3개를 만들고, 1개를 고쳤어요.", True, (["index.html", "style.css", "images/hero.png"], ["메뉴_가격표.xlsx"])))
    settle()
    w.grab().save(str(OUT/"hero.png"))

    import connections as cx
    import mcpprobe
    from connectbox import ConnectBox
    cb = ConnectBox(w, cx.Book(tmp/"c.json"), probe=lambda c: mcpprobe.Result(True, [cx.Tool("search", "찾기", True)]))
    cb.paste.setPlainText('{"mcpServers": {"notion": {"command": "npx", "args": ["-y", "@notionhq/notion-mcp-server"],'
                          ' "env": {"NOTION_TOKEN": "<여기에 열쇠>"}}}}')
    cb.read_button.click()
    cb.show()
    settle()
    cb.grab().save(str(OUT/"connect.png"))
    cb.close()

    from extbox import ExtBox
    home = tmp/"home"
    for name, text in (("menu-page", "---\nname: menu-page\ndescription: 가게 메뉴판 웹페이지를 만들거나 고칠 때 써요\n---\n"),
                       ("memo", "메모\n")):
        (home/".claude"/"skills"/name).mkdir(parents=True)
        (home/".claude"/"skills"/name/"SKILL.md").write_text(text, encoding="utf8")
    eb = ExtBox(w, home)
    eb.wish.setPlainText("매주 받은 엑셀을 합쳐서 요약해 주는 일")
    eb.show()
    settle()
    eb.grab().save(str(OUT/"skills.png"))
    eb.close()

    import memory
    from settingsbox import SettingsBox
    book = memory.Book(tmp/"m.json")
    for text in ("표는 마크다운 말고 줄글로", "설명은 비유를 섞어 짧게"):
        book.add(text, by=memory.ME)
    sb = SettingsBox(w, "light", book)
    sb.show()
    settle()
    sb.grab().save(str(OUT/"memory.png"))
    sb.close()
    w.close()
shutil.rmtree(tmp, ignore_errors=True)
print("ok", OUT.relative_to(Path.cwd()))
