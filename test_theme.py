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
