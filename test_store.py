import json
import tempfile
import unittest
from pathlib import Path
from store import Store


class StoreTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.path = Path(self.tmp.name)/"sessions.json"

    def tearDown(self):
        self.tmp.cleanup()

    def test_missing(self):
        store = Store(self.path)
        self.assertEqual(store.sessions, [])
        self.assertEqual(store.notice, "")

    def test_broken_file(self):
        """깨진 파일 복구: 원본을 보관하고 빈 목록으로 시작한다."""
        self.path.write_text("[{", encoding="utf8")
        store = Store(self.path)
        self.assertEqual(store.sessions, [])
        kept = list(self.path.parent.glob("sessions.broken-*.json"))
        self.assertEqual(len(kept), 1)
        self.assertEqual(kept[0].read_text(encoding="utf8"), "[{")
        self.assertIn(kept[0].name, store.notice)

    def test_not_a_list(self):
        self.path.write_text('{"folder": "x"}', encoding="utf8")
        self.assertEqual(Store(self.path).sessions, [])

    def test_drop_bad_items(self):
        """잘못된 항목 거르기: 모양이 틀린 항목만 빼고 나머지는 남긴다."""
        good = dict(folder="/a", title="좋음", messages=[["나", "안녕"]], count=2)
        old = dict(folder="/b", title="count 없음", messages=[])
        bad = [dict(folder="/c", title="t", messages="x"), "문자열", dict(title="폴더 없음", messages=[])]
        self.path.write_text(json.dumps([good, old, *bad], ensure_ascii=False), encoding="utf8")
        store = Store(self.path)
        self.assertEqual([s["title"] for s in store.sessions], ["좋음", "count 없음"])
        self.assertEqual(store.sessions[1]["count"], 0)
        self.assertIn("3개", store.notice)
        self.assertEqual(len(list(self.path.parent.glob("sessions.broken-*.json"))), 1)
        self.assertEqual(len(json.loads(self.path.read_text(encoding="utf8"))), 2)

    def test_save_roundtrip(self):
        store = Store(self.path)
        store.sessions.append(dict(folder="/a", title="한글", messages=[], count=0))
        store.save()
        self.assertEqual(Store(self.path).sessions[0]["title"], "한글")


if __name__ == "__main__":
    unittest.main()


class PrefsFile(unittest.TestCase):
    """화면 설정(ui.json, #33)."""

    def test_broken_prefs(self):
        """깨진 화면 설정: 빈 설정으로 열리고, 다시 저장하면 고쳐져요."""
        from store import Prefs
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)/"ui.json"
            for broken in ("{", "[1, 2]", "null"):
                path.write_text(broken, encoding="utf8")
                prefs = Prefs(path)
                self.assertEqual(prefs.data, {})
            prefs.data["collapsed"] = ["/a"]
            self.assertTrue(prefs.save())
            self.assertEqual(Prefs(path).data, {"collapsed": ["/a"]})
