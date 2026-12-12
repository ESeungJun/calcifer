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

class Request(unittest.TestCase):
    def simulate(self, answer, approve, interrupt=False):
        seen = []
        stop = e.Stop()
        def run(role, *args, **kwargs):
            seen.append(role)
            if interrupt and role == e.BUILD:
                stop.cancel()
            return answer
        e.request(".", "", "자동", "test", 1, lambda *a: None, run, stop, lambda _: approve)
        return seen

    def test_direct(self):
        self.assertEqual(self.simulate("hello", True), [e.CHAT])

    def test_decline(self):
        self.assertEqual(self.simulate("MORU_EDIT\nplan", False), [e.CHAT])

    def test_approve(self):
        self.assertEqual(self.simulate("MORU_EDIT\nplan", True), [e.CHAT, e.DESIGN, e.BUILD, e.CHECK])

    def test_stop(self):
        self.assertEqual(self.simulate("MORU_EDIT\nplan", True, True), [e.CHAT, e.DESIGN, e.BUILD, e.CHECK])
