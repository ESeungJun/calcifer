import unittest
import engine as e


class Pipeline(unittest.TestCase):
    def check_sequence(self, n, expected, fail=None):
        seen = []
        def run(role, *args):
            seen.append(role)
            if role == fail:
                raise RuntimeError("failed")
            return "ok"
        self.assertEqual(e.workflow(".", "", "자동", "test", n, lambda *a: None, run), fail is None)
        self.assertEqual(seen, expected)

    def test_chat(self):
        self.check_sequence(0, [e.CHAT])

    def test_write(self):
        self.check_sequence(1, [e.DESIGN,e.BUILD,e.CHECK])

    def test_periodic(self):
        self.check_sequence(3, [e.DESIGN,e.BUILD,e.CARE,e.CHECK])

    def test_partial_write(self):
        self.check_sequence(3, [e.DESIGN,e.BUILD,e.CHECK], e.BUILD)

    def test_design_failure(self):
        self.check_sequence(1, [e.DESIGN], e.DESIGN)

    def test_review_failure(self):
        self.check_sequence(1, [e.DESIGN,e.BUILD,e.CHECK], e.CHECK)
