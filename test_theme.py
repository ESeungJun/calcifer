"""테마 색(#50): 두 테마가 같은 이름을 갖고, 글자-배경 대비가 WCAG AA(4.5:1) 이상이에요."""
import unittest

import theme


class Theme(unittest.TestCase):
    def tearDown(self):
        theme.use(False)

    def test_same_names(self):
        self.assertEqual(set(theme.LIGHT), set(theme.DARK))

    def test_readable(self):
        for name, table in (("밝게", theme.LIGHT), ("어둡게", theme.DARK)):
            for fg, backs in theme.READABLE:
                for bg in backs:
                    with self.subTest(theme=name, fg=fg, bg=bg):
                        self.assertGreaterEqual(theme.contrast(table[fg], table[bg]), 4.5)

    def test_controls_visible(self):
        """체크 상자·라디오 테두리, 체크 표시, 초점 색은 배경과 3:1 이상(#58)."""
        for name, table in (("밝게", theme.LIGHT), ("어둡게", theme.DARK)):
            for fg, backs in theme.VISIBLE:
                for bg in backs:
                    with self.subTest(theme=name, fg=fg, bg=bg):
                        self.assertGreaterEqual(theme.contrast(table[fg], table[bg]), 3)

    def test_check_svg_matches_token(self):
        svg = theme.asset("check.svg").read_text()
        for table in (theme.LIGHT, theme.DARK):
            self.assertIn(f'stroke="{table["text-on-control"]}"', svg)

    def test_controls_soft_not_text_black(self):
        """컨트롤 테두리에 글자색(text-3 이상)을 쓰지 않아요. 촌스러운 검은 선이 다시 생기지 않게(#58)."""
        for dark in (False, True):
            theme.use(dark)
            sheet = theme.stylesheet()
            rules = [line for line in sheet.splitlines() if "::indicator" in line and "border" in line]
            self.assertTrue(rules)
            for line in rules:
                for loud in ("text-1", "text-2", "text-3", "primary"):
                    with self.subTest(dark=dark, token=loud):
                        self.assertNotIn(f"border:1px solid {theme.COLOR[loud]}", line)
            self.assertIn("QAbstractItemView {outline:0}", sheet)  # 목록에서 고른 줄의 검은 점선 사각형 없음
            self.assertIn(f"QLineEdit:focus {{border-color:{theme.COLOR['focus']}}}", sheet)

    def test_use_switches_stylesheet(self):
        theme.use(True)
        self.assertTrue(theme.is_dark())
        self.assertIn(theme.DARK["bg"], theme.stylesheet())
        theme.use(False)
        self.assertFalse(theme.is_dark())
        self.assertIn(theme.LIGHT["bg"], theme.stylesheet())

    def test_contrast_known_values(self):
        white, ink = theme.PALETTE["white"], theme.PALETTE["gray-900"]
        self.assertAlmostEqual(theme.contrast(white, white), 1, places=3)
        self.assertAlmostEqual(theme.contrast(ink, white), theme.contrast(white, ink), places=6)
        self.assertGreater(theme.contrast(ink, white), 15)


if __name__ == "__main__":
    unittest.main()
