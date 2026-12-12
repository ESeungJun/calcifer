"""첨부 보관 규칙(attach.py, #24). Qt 없이 돈다."""
import tempfile
import unittest
from pathlib import Path
import attach


class Attach(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.base = self.root/"attachments"
        (self.root/"원본").mkdir()

    def tearDown(self):
        self.tmp.cleanup()

    def make(self, name, data=b"x"):
        path = self.root/"원본"/name
        path.write_bytes(data)
        return str(path)

    def test_check_limits(self):
        """폴더·큰 파일·개수 초과는 빼고 이유를 알려요. 같은 파일은 한 번만."""
        a = self.make("a.png")
        big = self.make("big.zip")
        Path(big).write_bytes(b"0" * (attach.MAX_BYTES + 1))
        ok, notes = attach.check([a, a, str(self.root/"원본"), big])
        self.assertEqual(ok, [a])
        self.assertEqual(len(notes), 2)
        many = [self.make(f"{i}.txt") for i in range(attach.MAX_FILES + 2)]
        ok, notes = attach.check(many, already=1)
        self.assertEqual(len(ok), attach.MAX_FILES - 1)
        self.assertIn("까지", notes[-1])

    def test_keep_copies_outside(self):
        """첨부는 보관함에 복사되고, 원본을 지워도 남아요. 이름이 겹치면 번호를 붙여요."""
        a = self.make("사진.png", b"1")
        other = self.root/"다른"
        other.mkdir()
        (other/"사진.png").write_bytes(b"2")
        kept = attach.keep([a, str(other/"사진.png")], self.base)
        self.assertEqual([Path(k).name for k in kept], ["사진.png", "사진 (2).png"])
        Path(a).unlink()
        self.assertEqual(Path(kept[0]).read_bytes(), b"1")
        self.assertTrue(all(Path(k).parent.parent == self.base for k in kept))

    def test_pasted_kept_in_place(self):
        """붙여넣은 사진처럼 이미 보관함에 있는 것은 다시 복사하지 않고, 빈 폴더도 남기지 않아요."""
        place = attach.holding(self.base)
        pasted = place/"붙여넣은 사진.png"
        pasted.write_bytes(b"p")
        kept = attach.keep([str(pasted)], self.base)
        self.assertEqual(kept, [str(pasted)])
        self.assertEqual(len(list(self.base.iterdir())), 1)

    def test_describe_and_dirs(self):
        """AI 에게는 사본 경로와 사진 여부를 알려 주고, 읽을 폴더는 겹치지 않게 모아요."""
        kept = attach.keep([self.make("a.png"), self.make("b.pdf")], self.base)
        text = attach.describe(kept)
        self.assertIn(kept[0]+" (사진)", text)
        self.assertIn(kept[1], text)
        self.assertEqual(attach.dirs(kept), [str(Path(kept[0]).parent)])
        self.assertEqual(attach.describe([]), "")

    def test_prune(self):
        """어느 대화도 쓰지 않는 첨부 폴더만 지워요."""
        used = attach.keep([self.make("a.png")], self.base)
        attach.holding(self.base)  # 보내지 않은 붙여넣기
        attach.prune(self.base, used)
        self.assertEqual([p.name for p in self.base.iterdir()], [Path(used[0]).parent.name])
        self.assertTrue(Path(used[0]).exists())


if __name__ == "__main__":
    unittest.main()
