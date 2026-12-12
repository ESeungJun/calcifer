"""가짜 CLI 로 중지·시간 초과·도구 거부를 시험한다(POSIX). 실제 AI 계정은 부르지 않는다."""
import json
import os
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from unittest.mock import patch
import engine as e

HANG = """#!/bin/sh
sleep 30 &
sleep 30
"""


def fake(folder, body):
    path = Path(folder)/"fake-cli"
    path.write_text(body, encoding="utf8")
    path.chmod(0o755)
    return str(path)


@unittest.skipIf(sys.platform == "win32", "POSIX 셸 스크립트로 시험")
class Process(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()

    def tearDown(self):
        self.tmp.cleanup()

    def run_in_thread(self, call):
        box = {}
        def target():
            try:
                box["value"] = call()
            except Exception as exc:
                box["error"] = exc
        thread = threading.Thread(target=target, daemon=True)
        thread.start()
        return thread, box

    def test_stop_kills_children(self):
        """하위 프로세스까지 중지: 자식이 출력 파이프를 쥐고 있어도 몇 초 안에 끝난다."""
        exe = fake(self.tmp.name, HANG)
        stop = e.Stop()
        with patch.object(e, "executable", return_value=exe):
            thread, box = self.run_in_thread(
                lambda: e.invoke(e.BUILD, self.tmp.name, "", "자동", "x", lambda *a: None, stop))
            time.sleep(1)
            started = time.monotonic()
            stop.cancel()
            thread.join(8)
        self.assertFalse(thread.is_alive(), "중지 뒤에도 끝나지 않음")
        self.assertLess(time.monotonic()-started, 8)
        self.assertIn("error", box)

    def test_timeout(self):
        """시간 초과: 제한을 넘으면 그 단계가 실패로 끝난다."""
        exe = fake(self.tmp.name, HANG)
        with patch.object(e, "executable", return_value=exe), patch.object(e, "LIMIT", 1):
            thread, box = self.run_in_thread(
                lambda: e.claude(e.BUILD, self.tmp.name, "", "자동", "x", lambda *a: None))
            thread.join(8)
        self.assertFalse(thread.is_alive())
        self.assertIn("끝나지 않아", str(box.get("error")))

    def denied(self, role):
        out = json.dumps({"result": "index.html 을 만들었어요", "is_error": False,
                          "permission_denials": [{"tool_name": "Write"}]}, ensure_ascii=False)
        exe = fake(self.tmp.name, "#!/bin/sh\ncat >/dev/null\nprintf '%s' '" + out + "'\n")
        seen = []
        with patch.object(e, "executable", return_value=exe):
            return e.claude(role, self.tmp.name, "", "자동", "x", lambda *m: seen.append(m))

    def test_denial_fails_write_step(self):
        """도구 거부는 실패: 쓰는 단계에서 거부가 있으면 실패로 보고하고 결과 글은 남긴다."""
        with self.assertRaises(RuntimeError) as ctx:
            self.denied(e.BUILD)
        self.assertIn("거부", str(ctx.exception))
        self.assertIn("index.html", str(ctx.exception))

    def test_denial_in_read_step_is_note(self):
        self.assertEqual(self.denied(e.CHAT), "index.html 을 만들었어요")


if __name__ == "__main__":
    unittest.main()


class Reaped(unittest.TestCase):
    def test_skip_reaped(self):
        """정리된 프로세스는 끝내지 않는다(번호 재사용 대비)."""
        class Done:
            pid, returncode = 1, 0
            def kill(self):
                raise AssertionError("kill 하면 안 됨")
        with patch.object(e.os, "killpg", side_effect=AssertionError("killpg 하면 안 됨")):
            e.kill_tree(Done())


@unittest.skipIf(sys.platform == "win32", "POSIX 셸 스크립트로 시험")
class Ready(unittest.TestCase):
    def check(self, body):
        with tempfile.TemporaryDirectory() as tmp:
            exe = fake(tmp, body) if body else None
            with patch.object(e, "executable", return_value=exe):
                return e.readiness(e.SERVICES[0]).state

    def test_readiness(self):
        """readiness: 로그인 상태 명령이 0 이면 준비, 1 이면 로그인 필요, 실행 파일이 없으면 설치 필요."""
        self.assertEqual(self.check("#!/bin/sh\nexit 0\n"), "ready")
        self.assertEqual(self.check("#!/bin/sh\nexit 1\n"), "logged_out")
        self.assertEqual(self.check(None), "missing")
        self.assertEqual(self.check("#!/bin/sh\nexit 3\n"), "unknown")
        self.assertFalse(e.Readiness("unknown", "x").blocked)


ECHO_CLAUDE = """#!/bin/sh
printf '%s\\n' "$@" > "$(dirname "$0")/args.txt"
cat > /dev/null
echo '{"result": "봤어요", "is_error": false}'
"""
ECHO_CODEX = """#!/bin/sh
printf '%s\\n' "$@" > "$(dirname "$0")/args.txt"
cat > /dev/null
echo '{"type":"item.completed","item":{"type":"agent_message","text":"봤어요"}}'
"""


@unittest.skipIf(sys.platform == "win32", "POSIX 셸 스크립트로 시험")
class Attachments(unittest.TestCase):
    """첨부가 CLI 인자로 넘어가는지(#24). 가짜 CLI 가 받은 인자를 적어 둔다."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.place = Path(self.tmp.name)/"attachments"/"abc"
        self.place.mkdir(parents=True)
        self.photo, self.doc = str(self.place/"사진.png"), str(self.place/"메모.pdf")
        for f in (self.photo, self.doc):
            Path(f).write_bytes(b"x")

    def tearDown(self):
        self.tmp.cleanup()

    def args(self):
        return (Path(self.tmp.name)/"args.txt").read_text(encoding="utf8").splitlines()

    def test_claude_add_dir(self):
        """Claude Code 에는 첨부 폴더를 --add-dir 로 한 번 열어 줘요."""
        exe = fake(self.tmp.name, ECHO_CLAUDE)
        with patch.object(e, "executable", return_value=exe):
            e.claude(e.CHAT, self.tmp.name, "", "자동", "x", lambda *a: None, files=[self.photo, self.doc])
        args = self.args()
        self.assertEqual(args.count("--add-dir"), 1)
        self.assertEqual(args[args.index("--add-dir")+1], str(self.place))

    def test_codex_image(self):
        """Codex 에는 사진만 -i 로 붙이고, 다른 파일은 프롬프트의 경로로 읽게 해요."""
        exe = fake(self.tmp.name, ECHO_CODEX)
        with patch.object(e, "executable", return_value=exe):
            e.invoke(e.CHAT, self.tmp.name, "", "자동", "x", lambda *a: None, files=[self.photo, self.doc])
        args = self.args()
        self.assertEqual(args[args.index("-i")+1], self.photo)
        self.assertNotIn(self.doc, args)

    def test_no_files_same_args(self):
        """첨부가 없으면 예전과 같은 인자예요."""
        exe = fake(self.tmp.name, ECHO_CLAUDE)
        with patch.object(e, "executable", return_value=exe):
            e.claude(e.CHAT, self.tmp.name, "", "자동", "x", lambda *a: None)
        self.assertNotIn("--add-dir", self.args())


@unittest.skipIf(sys.platform == "win32", "POSIX 셸 스크립트로 시험")
class Links(unittest.TestCase):
    """켜진 연결(MCP)이 AI 호출 인자로 넘어가고, 열쇠는 인자에 없는지(#44)."""

    def setUp(self):
        import connections as cx
        self.tmp = tempfile.TemporaryDirectory()
        notion = cx.Connection("notion", command="npx", args=["-y", "n"], env={"NOTION_TOKEN": "ntn_secret"},
                               tools=[cx.Tool("search", read_only=True), cx.Tool("create_page")])
        self.links = [notion]

    def tearDown(self):
        self.tmp.cleanup()

    def args(self):
        return (Path(self.tmp.name)/"args.txt").read_text(encoding="utf8").splitlines()

    def test_claude_read_and_write(self):
        exe = fake(self.tmp.name, ECHO_CLAUDE)
        with patch.object(e, "executable", return_value=exe):
            e.claude(e.CHAT, self.tmp.name, "", "자동", "x", lambda *a: None, links=self.links)
            read = self.args()
            e.claude(e.BUILD, self.tmp.name, "", "자동", "x", lambda *a: None, links=self.links)
            write = self.args()
        self.assertIn("--strict-mcp-config", read)
        self.assertEqual(read[read.index("--allowedTools")+1], "mcp__notion__search")
        self.assertEqual(write[write.index("--allowedTools")+1], "mcp__notion__*")
        self.assertFalse(any("ntn_secret" in a for a in read + write))

    def test_codex_links(self):
        exe = fake(self.tmp.name, ECHO_CODEX)
        with patch.object(e, "executable", return_value=exe):
            e.invoke(e.CHAT, self.tmp.name, "", "자동", "x", lambda *a: None, links=self.links)
        args = self.args()
        self.assertIn('mcp_servers.notion.enabled_tools=["search"]', args)
        self.assertFalse(any("ntn_secret" in a for a in args))

    def test_request_passes_links(self):
        seen = []

        def run(role, *args, **kwargs):
            seen.append(kwargs.get("links"))
            return "답"
        e.request(".", "", "자동", "x", 0, lambda *a: None, run, e.Stop(), lambda _: False, links=self.links)
        self.assertEqual(seen, [self.links])
        seen.clear()
        e.request(".", "", "자동", "x", 0, lambda *a: None, run, e.Stop(), lambda _: False)
        self.assertEqual(seen, [None])
