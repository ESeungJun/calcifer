"""연결 확인(#44): 가짜 MCP 서버(stdio·http)로 도구 목록과 실패 안내를 본다. 진짜 네트워크·AI 는 부르지 않는다."""
import json
import sys
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

import connections as cx
import mcpprobe

FAKE = r'''
import json, os, sys
if os.environ.get("NEED") and os.environ.get("TOKEN") != "good":
    sys.stderr.write("invalid token\n"); sys.exit(1)
print("starting fake server")  # stdout 에 섞인 로그
sys.stdout.flush()
for line in sys.stdin:
    msg = json.loads(line)
    if msg.get("method") == "initialize":
        out = {"jsonrpc": "2.0", "id": msg["id"], "result": {"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}, "serverInfo": {"name": "fake", "version": "1"}}}
    elif msg.get("method") == "tools/list":
        if not msg.get("params", {}).get("cursor"):
            out = {"jsonrpc": "2.0", "id": msg["id"], "result": {"tools": [{"name": "search", "description": "페이지 찾기\n자세히", "annotations": {"readOnlyHint": True}}], "nextCursor": "p2"}}
        else:
            out = {"jsonrpc": "2.0", "id": msg["id"], "result": {"tools": [{"name": "create_page", "title": "페이지 만들기", "description": "새 페이지"}]}}
    else:
        continue
    sys.stdout.write(json.dumps(out) + "\n"); sys.stdout.flush()
'''


class Stdio(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.script = Path(self.tmp.name)/"fake_mcp.py"
        self.script.write_text(FAKE, encoding="utf8")

    def tearDown(self):
        self.tmp.cleanup()

    def conn(self, **env):
        return cx.Connection("fake", command=sys.executable, args=[str(self.script)], env=env)

    def test_tools_listed(self):
        """연결을 켜서 도구 두 쪽을 다 받고, 읽기 전용 표시를 그대로 가져와요."""
        got = mcpprobe.probe(self.conn(), timeout=20)
        self.assertTrue(got.ok, got.problem + got.detail)
        self.assertEqual([(t.name, t.read_only) for t in got.tools], [("search", True), ("create_page", False)])
        self.assertEqual(got.tools[0].description, "페이지 찾기")
        self.assertEqual(got.tools[1].description, "페이지 만들기 — 새 페이지")

    def test_wrong_key(self):
        """열쇠가 틀려 바로 꺼지면 열쇠를 확인하라는 안내와 원문이 와요."""
        got = mcpprobe.probe(self.conn(NEED="1", TOKEN="bad"), timeout=20)
        self.assertFalse(got.ok)
        self.assertIn("열쇠(NEED, TOKEN)", got.problem)
        self.assertIn("invalid token", got.detail)
        self.assertTrue(mcpprobe.probe(self.conn(NEED="1", TOKEN="good"), timeout=20).ok)

    def test_missing_program(self):
        got = mcpprobe.probe(cx.Connection("x", command="npx-없는-프로그램"))
        self.assertFalse(got.ok)
        self.assertIn("이 컴퓨터에 없어요", got.problem)
        self.assertIn("Node.js", mcpprobe.probe(cx.Connection("x", command="/없는/곳/npx")).problem)


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_POST(self):
        msg = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if self.server.need and self.headers.get("Authorization") != "Bearer ok":
            self.send_response(401)
            self.end_headers()
            return
        if "id" not in msg:
            self.send_response(202)
            self.end_headers()
            return
        if msg["method"] == "initialize":
            body = {"jsonrpc": "2.0", "id": msg["id"], "result": {"protocolVersion": "2025-06-18", "capabilities": {}}}
        else:
            assert self.headers.get("Mcp-Session-Id") == "s1"
            body = {"jsonrpc": "2.0", "id": msg["id"], "result": {"tools": [{"name": "read", "annotations": {"readOnlyHint": True}}]}}
        data = ("event: message\ndata: " + json.dumps(body) + "\n\n").encode("utf8")
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.send_header("Mcp-Session-Id", "s1")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


class Http(unittest.TestCase):
    def serve(self, need):
        server = HTTPServer(("127.0.0.1", 0), Handler)
        server.need = need
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.shutdown)
        return f"http://127.0.0.1:{server.server_port}/mcp"

    def test_stream_answer(self):
        """이벤트 스트림으로 답하는 주소 연결도 세션을 이어 도구 목록을 받아요."""
        got = mcpprobe.probe(cx.Connection("web", url=self.serve(False)), timeout=5)
        self.assertTrue(got.ok, got.problem)
        self.assertEqual([(t.name, t.read_only) for t in got.tools], [("read", True)])

    def test_login_or_key(self):
        """열쇠 없이 401 이면 로그인이 필요하다고, 열쇠가 틀리면 열쇠를 바꾸라고 알려 줘요."""
        url = self.serve(True)
        self.assertIn("로그인이 필요해요", mcpprobe.probe(cx.Connection("web", url=url), timeout=5).problem)
        wrong = cx.Connection("web", url=url, headers={"Authorization": "Bearer no"})
        self.assertIn("열쇠가 맞지 않아요", mcpprobe.probe(wrong, timeout=5).problem)
        right = cx.Connection("web", url=url, headers={"Authorization": "Bearer ok"})
        self.assertTrue(mcpprobe.probe(right, timeout=5).ok)

    def test_unreachable(self):
        got = mcpprobe.probe(cx.Connection("web", url="http://127.0.0.1:9/mcp"), timeout=2)
        self.assertIn("닿지 못했어요", got.problem)


if __name__ == "__main__":
    unittest.main()
