"""snapshot.py: 변경 전 사본 보관·비교·되돌리기."""
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import snapshot


class Snap(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        self.folder, self.base = root/"가게", root/"data"/"snapshots"
        self.folder.mkdir()
        (self.folder/"menu.txt").write_text("김밥", encoding="utf8")
        (self.folder/"old.txt").write_text("지울 것", encoding="utf8")
        (self.folder/"sub").mkdir()
        (self.folder/"sub"/"a.txt").write_text("그대로", encoding="utf8")

    def tearDown(self):
        self.tmp.cleanup()

    def test_diff_and_restore(self):
        """만든·고친·지운 파일을 나누고, 되돌리면 폴더가 사본 시점과 같아진다."""
        snap = snapshot.take(self.folder, self.base)
        (self.folder/"menu.txt").write_text("김밥, 라면", encoding="utf8")
        (self.folder/"old.txt").unlink()
        (self.folder/"new").mkdir()
        (self.folder/"new"/"index.html").write_text("<h1>메뉴</h1>", encoding="utf8")
        changes = snap.diff()
        self.assertEqual(changes.added, ["new/index.html"])
        self.assertEqual(changes.modified, ["menu.txt"])
        self.assertEqual(changes.removed, ["old.txt"])
        self.assertTrue(changes.summary().startswith("파일 1개를 만들고, 1개를 고치고, 1개를 지웠어요."))
        self.assertEqual(snap.restore(), 3)
        self.assertEqual((self.folder/"menu.txt").read_text(encoding="utf8"), "김밥")
        self.assertEqual((self.folder/"old.txt").read_text(encoding="utf8"), "지울 것")
        self.assertFalse((self.folder/"new"/"index.html").exists())
        moved = [p.relative_to(snap.place/"undone").parts[1:] for p in (snap.place/"undone").rglob("index.html")]
        self.assertEqual(moved, [("new", "index.html")], "새 파일은 지우지 않고 undone/<시각>/ 으로 옮긴다")
        self.assertFalse((self.folder/"new").exists(), "새 파일을 옮기고 남은 빈 폴더는 정리한다")
        self.assertFalse(snap.diff())

    def test_summary_single(self):
        changes = snapshot.Changes(["a.txt"], [], [])
        self.assertTrue(changes.summary().startswith("파일 1개를 만들었어요."))
        self.assertEqual(snapshot.Changes([], [], []).summary(), "바뀐 파일이 없어요.")

    def test_nothing_in_user_folder(self):
        """사본은 앱 데이터 폴더에만 생기고 사용자 폴더에는 아무것도 더하지 않는다."""
        before = sorted(p.name for p in self.folder.rglob("*"))
        snapshot.take(self.folder, self.base)
        self.assertEqual(sorted(p.name for p in self.folder.rglob("*")), before)

    def test_skip_dirs(self):
        """제외: .git·node_modules 안은 사본·비교·되돌리기에서 뺀다."""
        (self.folder/".git").mkdir()
        (self.folder/".git"/"HEAD").write_text("ref", encoding="utf8")
        snap = snapshot.take(self.folder, self.base)
        (self.folder/"node_modules").mkdir()
        (self.folder/"node_modules"/"x.js").write_text("1", encoding="utf8")
        (self.folder/".git"/"HEAD").write_text("바뀜", encoding="utf8")
        self.assertFalse(snap.diff())
        self.assertNotIn(".git/HEAD", snap.manifest)

    def test_limit(self):
        """한도: 파일 수나 크기가 넘으면 TooBig 이고 보관 폴더에 아무것도 남기지 않는다."""
        with patch.object(snapshot, "MAX_FILES", 2):
            with self.assertRaises(snapshot.TooBig):
                snapshot.take(self.folder, self.base)
        with patch.object(snapshot, "MAX_BYTES", 3):
            with self.assertRaises(snapshot.TooBig):
                snapshot.take(self.folder, self.base)
        self.assertFalse(self.base.exists() and any(self.base.iterdir()))

    def test_restore_keeps_current_content(self):
        """고친 파일의 지금 내용(사본 뒤 사용자가 쓴 것 포함)은 덮어쓰지 않고 undone/ 에 남긴다."""
        snap = snapshot.take(self.folder, self.base)
        (self.folder/"menu.txt").write_text("사용자가 나중에 쓴 것", encoding="utf8")
        snap.restore()
        kept = [p.read_text(encoding="utf8") for p in (snap.place/"undone").rglob("menu.txt")]
        self.assertEqual(kept, ["사용자가 나중에 쓴 것"])
        self.assertEqual((self.folder/"menu.txt").read_text(encoding="utf8"), "김밥")

    def test_restore_does_not_follow_links(self):
        """링크: 파일·폴더가 밖을 가리키는 링크로 바뀌어도 되돌리기가 폴더 밖에 쓰지 않는다."""
        outside = Path(self.tmp.name)/"밖"
        outside.mkdir()
        victim = outside/"victim.txt"
        victim.write_text("소중한 것", encoding="utf8")
        snap = snapshot.take(self.folder, self.base)
        (self.folder/"old.txt").unlink()
        (self.folder/"old.txt").symlink_to(victim)
        for f in (self.folder/"sub").iterdir():
            f.unlink()
        (self.folder/"sub").rmdir()
        (self.folder/"sub").symlink_to(outside, target_is_directory=True)
        snap.restore()
        self.assertEqual(victim.read_text(encoding="utf8"), "소중한 것")
        self.assertFalse((outside/"a.txt").exists())
        self.assertFalse((self.folder/"old.txt").is_symlink())
        self.assertEqual((self.folder/"old.txt").read_text(encoding="utf8"), "지울 것")
        self.assertEqual((self.folder/"sub"/"a.txt").read_text(encoding="utf8"), "그대로")

    def test_file_became_folder(self):
        """파일이 같은 이름의 폴더로 바뀌어도 원래 자리에 파일로 돌아온다."""
        snap = snapshot.take(self.folder, self.base)
        (self.folder/"old.txt").unlink()
        (self.folder/"old.txt").mkdir()
        (self.folder/"old.txt"/"x.md").write_text("새 것", encoding="utf8")
        snap.restore()
        self.assertTrue((self.folder/"old.txt").is_file())
        self.assertEqual((self.folder/"old.txt").read_text(encoding="utf8"), "지울 것")

    def test_restore_twice_keeps_both(self):
        """되돌리기를 두 번 해도 앞서 옮긴 것을 덮어쓰지 않는다(시각별 undone/ 폴더)."""
        snap = snapshot.take(self.folder, self.base)
        (self.folder/"n.txt").write_text("1", encoding="utf8")
        snap.restore()
        with patch.object(snapshot.time, "strftime", return_value="다음"):
            (self.folder/"n.txt").write_text("2", encoding="utf8")
            snap.restore()
        found = sorted(p.read_text(encoding="utf8") for p in (snap.place/"undone").rglob("n.txt"))
        self.assertEqual(found, ["1", "2"])

    def test_prune_and_same_place(self):
        keep = snapshot.take(self.folder, self.base)
        drop = snapshot.take(self.folder, self.base)
        self.assertEqual(snapshot.prune(self.base, [keep.place]), 1)
        self.assertTrue(keep.exists())
        self.assertFalse(drop.exists())
        self.assertTrue(snapshot.same_place(self.folder, self.folder/"sub"))
        self.assertTrue(snapshot.same_place(str(self.folder)+"/", self.folder))
        self.assertFalse(snapshot.same_place(self.folder, self.base))

    def test_fast_diff(self):
        """빠른 비교: 크기·수정 시각이 같은 파일은 해시하지 않고, 바뀐 파일만 해시한다."""
        snap = snapshot.take(self.folder, self.base)
        (self.folder/"menu.txt").write_text("김밥, 라면", encoding="utf8")
        with patch.object(snapshot, "digest", wraps=snapshot.digest) as spy:
            self.assertEqual(snap.diff().modified, ["menu.txt"])
        self.assertEqual([c.args[0].name for c in spy.call_args_list], ["menu.txt"])

    def test_old_manifest(self):
        """옛 형식(경로 → 해시 문자열) 사본도 비교·되돌리기가 된다."""
        import json
        snap = snapshot.take(self.folder, self.base)
        old = {k: v[0] for k, v in snap.manifest.items()}
        (snap.place/"manifest.json").write_text(json.dumps(old), encoding="utf8")
        (self.folder/"menu.txt").write_text("바뀜", encoding="utf8")
        self.assertEqual(snap.diff().modified, ["menu.txt"])
        snap.restore()
        self.assertEqual((self.folder/"menu.txt").read_text(encoding="utf8"), "김밥")

    def test_cancel_take(self):
        """중지: 사본을 뜨는 중 중지하면 Cancelled 이고 만들던 사본은 남지 않는다."""
        calls = []
        with self.assertRaises(snapshot.Cancelled):
            snapshot.take(self.folder, self.base, cancelled=lambda: calls.append(1) or len(calls) > 1)
        self.assertFalse(any(self.base.iterdir()))

    def test_empty_folder(self):
        """빈 폴더(기획서가 권하는 시작 상태)도 사본을 만들고, 새 파일을 되돌릴 수 있다."""
        empty = Path(self.tmp.name)/"빈폴더"
        empty.mkdir()
        snap = snapshot.take(empty, self.base)
        self.assertTrue(snap.exists())
        (empty/"index.html").write_text("메뉴", encoding="utf8")
        self.assertEqual(snap.diff().added, ["index.html"])
        snap.restore()
        self.assertEqual(list(empty.iterdir()), [])

    def test_restore_only_picked(self):
        """골라 되돌리기: 고른 파일만 사본 시점으로 돌아가고, 나머지 변경은 그대로 남아요."""
        folder = Path(self.tmp.name)/"골라"
        folder.mkdir()
        (folder/"a.txt").write_text("1", encoding="utf8")
        (folder/"b.txt").write_text("1", encoding="utf8")
        (folder/"c.txt").write_text("1", encoding="utf8")
        snap = snapshot.take(folder, self.base)
        (folder/"a.txt").write_text("2", encoding="utf8")
        (folder/"b.txt").write_text("2", encoding="utf8")
        (folder/"c.txt").unlink()
        (folder/"new.txt").write_text("새", encoding="utf8")
        self.assertEqual(snap.restore(only={"a.txt", "c.txt", "new.txt"}), 3)
        self.assertEqual((folder/"a.txt").read_text(encoding="utf8"), "1")
        self.assertEqual((folder/"c.txt").read_text(encoding="utf8"), "1")
        self.assertFalse((folder/"new.txt").exists())
        self.assertEqual((folder/"b.txt").read_text(encoding="utf8"), "2")
        left = snap.diff()
        self.assertEqual((left.added, left.modified, left.removed), ([], ["b.txt"], []))
        self.assertEqual(snap.restore(only=set()), 0)


if __name__ == "__main__":
    unittest.main()
