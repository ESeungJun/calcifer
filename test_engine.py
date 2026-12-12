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


class Diagnose(unittest.TestCase):
    def test_diagnose(self):
        """diagnose: CLI 오류 원문을 로그인·모델·사용량·네트워크로 나눈다."""
        cases = {
            "Invalid API key · Please run /login": "로그인이 필요해요",
            "Error: Not logged in": "로그인이 필요해요",
            "The model 'gpt-9' does not exist or you do not have access": "이 계정에서 쓸 수 없는 모델이에요",
            "429 Too Many Requests: usage limit reached": "사용량 한도에 걸렸어요",
            "getaddrinfo ENOTFOUND api.anthropic.com": "인터넷 연결을 확인해 주세요",
        }
        for raw, title in cases.items():
            self.assertEqual(e.diagnose(raw)[0], title, raw)
        self.assertIsNone(e.diagnose("알 수 없는 문제"))

    def test_explain_keeps_raw(self):
        text = e.explain("Error: Not logged in")
        self.assertTrue(text.startswith("로그인이 필요해요"))
        self.assertIn("Error: Not logged in", text)
        self.assertEqual(e.explain("boom"), "실행 실패. boom")


class Stopped(unittest.TestCase):
    def test_stop_is_not_failure_text(self):
        """중지는 실패 문구(실행 실패)가 아니라 중지 안내로 보인다."""
        text = e.explain(e.STOPPED)
        self.assertTrue(text.startswith("중지했어요"))
        self.assertNotIn("실행 실패", text)


class Files(unittest.TestCase):
    def test_request_passes_files_to_every_stage(self):
        """첨부는 질문 단계부터 확인 단계까지 모든 단계에 넘어가요. 없으면 넘기지 않아요."""
        seen = []

        def run(role, folder, model, effort, prompt, report, stop=None, **kw):
            seen.append((role, kw.get("files")))
            return "MORU_EDIT\n계획" if role == e.CHAT else "완료"
        e.request("폴더", "", "자동", "만들어", 1, lambda *a: None, run, e.Stop(), lambda p: True, files=["/a.png"])
        self.assertTrue(seen and all(f == ["/a.png"] for _, f in seen))
        seen.clear()
        e.request("폴더", "", "자동", "만들어", 1, lambda *a: None, run, e.Stop(), lambda p: True)
        self.assertTrue(all(f is None for _, f in seen))


class ReadOnly(unittest.TestCase):
    def test_readonly_never_asks_or_writes(self):
        """AI 로 점검(#45)은 답이 MORU_EDIT 로 시작해도 계획 확인·쓰기 단계로 가지 않아요."""
        seen, asked, shown = [], [], []

        def run(role, *args, **kw):
            seen.append(role)
            return "MORU_EDIT\n설명을 다듬어요" if role == e.CHAT else "완료"
        ok = e.request("폴더", "", "자동", "점검", 1, lambda *m: shown.append(m), run, e.Stop(),
                       lambda p: asked.append(p) or True, readonly=True)
        self.assertTrue(ok)
        self.assertEqual((seen, asked), ([e.CHAT], []))
        self.assertIn((e.CHAT, "설명을 다듬어요"), shown)
