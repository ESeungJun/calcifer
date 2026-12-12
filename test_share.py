"""결과 공유(#31): 후보 고르기·비밀값 판단·zip 만들기."""
import os
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

import share


class Share(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.folder = Path(self.tmp.name)/"가게"
        self.folder.mkdir()
        for rel, text in {"index.html": "<p>메뉴</p>", "css/tokens.css": "a{}", "menu.txt": "김밥",
                          ".env": "KEY=1", "server.pem": "x", "db_password.txt": "x", ".hidden.txt": "숨김",
                          "node_modules/lib.js": "x", ".git/config": "x", "사진/김밥.png": "x"}.items():
            (self.folder/rel).parent.mkdir(parents=True, exist_ok=True)
            (self.folder/rel).write_text(text, encoding="utf8")

    def tearDown(self):
        self.tmp.cleanup()

    def test_candidates(self):
        """후보: 숨김·제외 폴더는 빠지고, 비밀값 파일은 숨김이어도 보이되 표시가 붙어요."""
        found, cut, partial = share.candidates(self.folder)
        self.assertFalse(partial)
        names = {e.rel: e.secret for e in found}
        self.assertFalse(cut)
        self.assertEqual(set(names), {"index.html", "css/tokens.css", "menu.txt", ".env", "server.pem",
                                      "db_password.txt", "사진/김밥.png"})
        self.assertEqual({r for r, s in names.items() if s}, {".env", "server.pem", "db_password.txt"})

    def test_secret_names(self):
        for name in (".env.local", "id_rsa", "credentials.json", "api_key.txt", "비밀번호.txt", "cert.p12"):
            self.assertTrue(share.secret(name), name)
        for name in ("tokens.css", "index.html", "keyboard.png", "README.md", "passport-photo.jpg"):
            self.assertFalse(share.secret(name), name)

    def test_zip_only_picked(self):
        """zip: 고른 파일만 들어가고 폴더 밖 경로·링크는 건너뛰어요."""
        outside = Path(self.tmp.name)/"밖.txt"
        outside.write_text("밖", encoding="utf8")
        os.symlink(outside, self.folder/"link.txt")
        out = Path(self.tmp.name)/"결과.zip"
        count = share.make_zip(self.folder, ["index.html", "사진/김밥.png", "link.txt", "../밖.txt", "없는.txt"], out)
        self.assertEqual(count, 2)
        with zipfile.ZipFile(out) as zf:
            self.assertEqual(sorted(zf.namelist()), ["index.html", "사진/김밥.png"])
            self.assertEqual(zf.read("index.html").decode("utf8"), "<p>메뉴</p>")
        self.assertFalse(out.with_name("결과.zip.part").exists())

    def test_zip_inside_folder_skips_itself(self):
        out = self.folder/"결과.zip"
        out.write_bytes(b"old")
        self.assertEqual(share.make_zip(self.folder, ["menu.txt", "결과.zip"], out), 1)
        with zipfile.ZipFile(out) as zf:
            self.assertEqual(zf.namelist(), ["menu.txt"])

    def test_secret_in_content(self):
        """내용 비밀값: 글 파일 안에 키·비밀번호 줄이 있으면 기본 해제되고, 이름으로 걸린 것과 까닭이 달라요."""
        (self.folder/"config.js").write_text("const API_KEY = 'sk-ant-api03-" + "x"*40 + "';\n", encoding="utf8")
        (self.folder/"settings.json").write_text('{"password": "hunter2hunter"}', encoding="utf8")
        (self.folder/"app.js").write_text("const token = getToken();\npassword = input()\n", encoding="utf8")
        found = {e.rel: e.why for e in share.candidates(self.folder)[0]}
        self.assertEqual(found["config.js"], share.BY_CONTENT)
        self.assertEqual(found["settings.json"], share.BY_CONTENT)
        self.assertIsNone(found["app.js"])
        self.assertEqual(found[".env"], share.BY_NAME)
        self.assertIsNone(found["index.html"])

    def test_scan_limits(self):
        """내용 검사 한도: 사진·모르는 종류·큰 파일은 읽지 않아요."""
        key = "-----BEGIN RSA PRIVATE KEY-----\n"
        (self.folder/"photo.png").write_text(key, encoding="utf8")
        (self.folder/"data.bin").write_text(key, encoding="utf8")
        big = self.folder/"big.txt"
        big.write_text(key + "x"*(share.SCAN_MAX_SIZE+1), encoding="utf8")
        (self.folder/"small.txt").write_text(key, encoding="utf8")
        opened = []
        real = open
        with patch("builtins.open", lambda f, *a, **k: opened.append(Path(f).name) or real(f, *a, **k)):
            found = {e.rel: e.why for e in share.candidates(self.folder)[0]}
        self.assertEqual(found["small.txt"], share.BY_CONTENT)
        for name in ("photo.png", "data.bin", "big.txt"):
            self.assertIsNone(found[name], name)
            self.assertNotIn(name, opened)

    def test_scan_budget(self):
        """내용 검사 한도: 작은 파일부터 읽고, 한도를 넘으면 큰 파일은 건너뛰고 알려요."""
        key = "password = 'hunter2hunter'\n"
        (self.folder/"small.cfg").write_text(key, encoding="utf8")
        (self.folder/"large.txt").write_text(key + "x"*5000, encoding="utf8")
        with patch.object(share, "SCAN_BUDGET", 2000):
            found, cut, partial = share.candidates(self.folder)
        why = {e.rel: e.why for e in found}
        self.assertEqual(why["small.cfg"], share.BY_CONTENT)
        self.assertIsNone(why["large.txt"])
        self.assertTrue(partial)


if __name__ == "__main__":
    unittest.main()
