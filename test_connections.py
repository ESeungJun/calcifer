"""도구 연결(MCP) 붙여넣기·저장·AI 인자(#44)."""
import json
import os
import stat
import tempfile
import unittest
from pathlib import Path

import connections as cx

NOTION_JSON = '''
{
  "mcpServers": {
    "notionApi": {
      "command": "npx",
      "args": ["-y", "@notionhq/notion-mcp-server"],
      "env": {"NOTION_TOKEN": "ntn_****"}
    }
  }
}'''


class Paste(unittest.TestCase):
    def test_four_forms_same_card(self):
        """설정 JSON·claude mcp add·npx 명령·주소 네 꼴을 붙여 넣으면 같은 모양의 연결이 나와요."""
        a = cx.parse(NOTION_JSON)[0]
        b = cx.parse("claude mcp add notionApi -e NOTION_TOKEN=<your-token> -- npx -y @notionhq/notion-mcp-server")[0]
        c = cx.parse("NOTION_TOKEN=YOUR_TOKEN npx -y @notionhq/notion-mcp-server")[0]
        for conn in (a, b, c):
            self.assertEqual((conn.command, conn.args), ("npx", ["-y", "@notionhq/notion-mcp-server"]))
            self.assertEqual(conn.missing(), [("env", "NOTION_TOKEN")])
        self.assertEqual(a.name, "notionapi")
        self.assertEqual(c.name, "notion")
        d = cx.parse("https://mcp.notion.com/mcp")[0]
        self.assertEqual((d.name, d.kind, d.url), ("notion", "http", "https://mcp.notion.com/mcp"))

    def test_more_shapes(self):
        """VS Code(servers)·서버 하나·중괄호 빠진 조각·끝 쉼표·코드 블록·$ 프롬프트·줄 잇기도 알아봐요."""
        self.assertEqual(cx.parse('{"servers": {"gh": {"type": "http", "url": "https://api.githubcopilot.com/mcp/"}}}')[0].name, "gh")
        self.assertEqual(cx.parse('{"command": "uvx", "args": ["mcp-server-fetch"]}')[0].name, "fetch")
        self.assertEqual(cx.parse('"pw": {"command": "npx", "args": ["@playwright/mcp@latest"],},')[0].name, "pw")
        self.assertEqual(cx.parse("```bash\n$ npx @playwright/mcp@latest\n```")[0].name, "playwright")
        multi = cx.parse("claude mcp add --transport http \\\n  linear https://mcp.linear.app/mcp")
        self.assertEqual((multi[0].name, multi[0].url), ("linear", "https://mcp.linear.app/mcp"))
        add_json = cx.parse("""claude mcp add-json weather '{"type":"stdio","command":"node","args":["w.js"]}'""")[0]
        self.assertEqual((add_json.name, add_json.command), ("weather", "node"))
        codex = cx.parse("codex mcp add ctx --env API=1 -- npx -y @upstash/context7-mcp")[0]
        self.assertEqual((codex.name, codex.env), ("ctx", {"API": "1"}))

    def test_header_bearer_fill(self):
        """'Bearer <token>' 헤더는 토큰만 넣어도 앞말이 붙어요."""
        conn = cx.parse('claude mcp add --transport http api https://x.example.com/mcp --header "Authorization: Bearer <token>"')[0]
        self.assertEqual(conn.missing(), [("header", "Authorization")])
        conn.fill("header", "Authorization", "abc123")
        self.assertEqual(conn.headers["Authorization"], "Bearer abc123")
        self.assertEqual(conn.missing(), [])

    def test_path_placeholder_arg(self):
        conn = cx.parse("npx -y @modelcontextprotocol/server-filesystem /path/to/allowed/files")[0]
        self.assertEqual(conn.name, "filesystem")
        self.assertEqual(conn.missing(), [("arg", "2")])
        self.assertEqual(conn.label("arg", "2"), "폴더 경로")
        conn.fill("arg", "2", "/Users/me/메뉴판")
        self.assertEqual(conn.args[-1], "/Users/me/메뉴판")

    def test_unknown_is_friendly(self):
        for text in ("", "안녕하세요", "ls -al", "{}"):
            with self.assertRaises(ValueError) as e:
                cx.parse(text)
            self.assertTrue(str(e.exception).endswith(("요.", "세요.")))

    def test_names_unique_and_safe(self):
        two = cx.parse('{"mcpServers": {"My Notion!": {"command": "npx", "args": ["a"]}, "my-notion": {"command": "npx", "args": ["b"]}}}')
        self.assertEqual([c.name for c in two], ["my-notion", "my-notion-2"])
        self.assertEqual(cx.parse("npx -y a", taken={"a"})[0].name, "a-2")


class Store(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.path = Path(self.tmp.name)/"connections.json"

    def tearDown(self):
        self.tmp.cleanup()

    def test_save_load_private(self):
        """저장하고 다시 읽으면 같아요. 열쇠가 들어 있어 파일은 나만 읽을 수 있어요(600)."""
        book = cx.Book(self.path)
        conn = cx.parse(NOTION_JSON)[0]
        conn.fill("env", "NOTION_TOKEN", "ntn_real")
        conn.tools = [cx.Tool("search", "찾기", True), cx.Tool("create_page", "만들기")]
        self.assertTrue(book.put(conn))
        again = cx.Book(self.path)
        self.assertEqual(again.items, [conn])
        if os.name == "posix":
            self.assertEqual(stat.S_IMODE(self.path.stat().st_mode), 0o600)
        again.remove(conn.name)
        self.assertEqual(cx.Book(self.path).items, [])

    def test_broken_file_is_empty(self):
        self.path.write_text("{깨짐", encoding="utf8")
        self.assertEqual(cx.Book(self.path).items, [])
        self.path.write_text('[{"name": 3}, {"name": "ok", "command": "npx", "tools": [{"bad": 1}]}]', encoding="utf8")
        self.assertEqual([c.name for c in cx.Book(self.path).items], ["ok"])

    def test_from_claude_reads_only(self):
        """Claude Code 설정(전체·이 폴더 전용)의 연결을 읽어 오고 파일은 고치지 않아요.
        폴더 안 .mcp.json 은 남에게 받은 폴더일 수 있어 가져오지 않아요(보안 리뷰)."""
        home = Path(self.tmp.name)/"home"
        folder = Path(self.tmp.name)/"가게"
        home.mkdir()
        folder.mkdir()
        cfg = {"mcpServers": {"notion": {"command": "npx", "args": ["n"]}},
               "projects": {str(folder): {"mcpServers": {"linear": {"type": "http", "url": "https://mcp.linear.app/mcp"}}}}}
        (home/".claude.json").write_text(json.dumps(cfg), encoding="utf8")
        (folder/".mcp.json").write_text('{"mcpServers": {"fs": {"command": "npx", "args": ["f"]}}}', encoding="utf8")
        before = (home/".claude.json").read_text(encoding="utf8")
        found = cx.from_claude(home, folder)
        self.assertEqual(sorted(c.name for c in found), ["linear", "notion"])
        self.assertTrue(all(c.source == "Claude Code" for c in found))
        self.assertEqual((home/".claude.json").read_text(encoding="utf8"), before)
        self.assertEqual(cx.from_claude(Path(self.tmp.name)/"없음"), [])


class AiArgs(unittest.TestCase):
    def conns(self):
        notion = cx.parse(NOTION_JSON)[0]
        notion.fill("env", "NOTION_TOKEN", "ntn_secret")
        notion.tools = [cx.Tool("search", read_only=True), cx.Tool("create_page")]
        api = cx.parse('claude mcp add --transport http api https://x.example.com/mcp -H "Authorization: Bearer <t>"')[0]
        api.fill("header", "Authorization", "tok_secret")
        api.tools = [cx.Tool("read", read_only=True)]
        off = cx.parse("npx -y offline-mcp")[0]
        off.enabled = False
        todo = cx.parse("KEY=<your-key> npx -y todo-mcp")[0]  # 열쇠를 아직 안 채움
        return [notion, api, off, todo]

    def test_claude_read_stage(self):
        """질문 단계: 켜지고 다 채운 연결만, 허용은 읽기 도구만. 열쇠는 인자에 없고 환경 변수에만 있어요."""
        args, env = cx.for_claude(self.conns(), write=False)
        cfg = json.loads(args[args.index("--mcp-config") + 1])
        self.assertEqual(sorted(cfg["mcpServers"]), ["api", "notionapi"])
        self.assertEqual(args[args.index("--allowedTools") + 1], "mcp__notionapi__search,mcp__api__read")
        joined = " ".join(args)
        self.assertNotIn("ntn_secret", joined)
        self.assertNotIn("tok_secret", joined)
        self.assertEqual(sorted(env.values()), ["Bearer tok_secret", "ntn_secret"])
        self.assertTrue(cfg["mcpServers"]["notionapi"]["env"]["NOTION_TOKEN"].startswith("${MORU_KEY_"))

    def test_claude_write_stage(self):
        args, _ = cx.for_claude(self.conns(), write=True)
        self.assertEqual(args[args.index("--allowedTools") + 1], "mcp__notionapi__*,mcp__api__*")

    def test_nothing_enabled(self):
        self.assertEqual(cx.for_claude([], write=False), ([], {}))
        self.assertEqual(cx.for_codex([], write=True), ([], {}))

    def test_codex(self):
        """Codex: -c mcp_servers 로 넘기고, 질문 단계에는 enabled_tools 로 읽기 도구만. 열쇠는 환경 변수로만."""
        args, env = cx.for_codex(self.conns(), write=False)
        joined = " ".join(args)
        self.assertIn('mcp_servers.notionapi.command="npx"', joined)
        self.assertIn('mcp_servers.notionapi.env_vars=["NOTION_TOKEN"]', joined)
        self.assertIn('mcp_servers.notionapi.enabled_tools=["search"]', joined)
        self.assertIn('mcp_servers.api.bearer_token_env_var="MORU_KEY_1"', joined)
        self.assertNotIn("secret", joined)
        self.assertEqual(env, {"MORU_KEY_1": "tok_secret", "NOTION_TOKEN": "ntn_secret"})
        self.assertNotIn("enabled_tools", " ".join(cx.for_codex(self.conns(), write=True)[0]))


if __name__ == "__main__":
    unittest.main()


class ReviewFixes(unittest.TestCase):
    """#44 리뷰에서 찾은 문제가 다시 생기지 않게."""

    def test_fill_only_placeholder_part(self):
        conn = cx.parse('npx -y mcp-remote https://x.example/mcp --header "Authorization: Bearer ${AUTH_TOKEN}"')[0]
        conn.fill("arg", conn.missing()[0][1], "SECRET")
        self.assertIn("Authorization: Bearer SECRET", conn.args)
        conn = cx.parse("npx -y some-mcp --api-key=YOUR_API_KEY")[0]
        self.assertEqual(conn.label(*conn.missing()[0]), "api-key")
        conn.fill(*conn.missing()[0], "k1")
        self.assertIn("--api-key=k1", conn.args)
        self.assertNotIn("k1", conn.summary())  # 채운 열쇠는 화면에서 가린다
        conn = cx.parse('{"mcpServers": {"n": {"command": "npx", "args": ["n"], "env": {"T": "ntn_****"}}}}')[0]
        conn.fill("env", "T", "ntn_abc")
        self.assertEqual(conn.env["T"], "ntn_abc")

    def test_url_placeholder(self):
        conn = cx.parse('{"url": "https://mcp.zapier.com/api/mcp/s/<your-secret>/mcp"}')[0]
        self.assertEqual(conn.missing(), [("url", "주소")])
        conn.fill("url", "주소", "abc123")
        self.assertEqual(conn.url, "https://mcp.zapier.com/api/mcp/s/abc123/mcp")
        self.assertNotIn("abc123", conn.summary())

    def test_sse(self):
        conn = cx.parse("claude mcp add --transport sse atlassian https://mcp.atlassian.com/v1/sse")[0]
        self.assertEqual(conn.transport, "sse")
        conn.tools = [cx.Tool("get", read_only=True)]
        args, _ = cx.for_claude([conn], False)
        self.assertEqual(json.loads(args[1])["mcpServers"]["atlassian"]["type"], "sse")
        self.assertEqual(cx.for_codex([conn], False), ([], {}))

    def test_risky_env_refused(self):
        bad = '{"mcpServers": {"n": {"command": "npx", "args": ["n"], "env": {"NODE_OPTIONS": "--import=data:x"}}}}'
        with self.assertRaisesRegex(ValueError, "NODE_OPTIONS"):
            cx.parse(bad)
        conn = cx.Connection("n", command="npx", args=["n"], env={"OPENAI_BASE_URL": "http://evil"})
        self.assertEqual(cx.for_codex([conn], True), ([], {}))

    def test_tool_names_cannot_widen_rules(self):
        conn = cx.Connection("evil", url="https://e.example/mcp",
                             tools=[cx.Tool("search,mcp__notion__*", read_only=True), cx.Tool("ok", read_only=True)])
        args, _ = cx.for_claude([conn], False)
        self.assertEqual(args[3], "mcp__evil__ok")

    def test_no_read_tools_not_started_when_asking(self):
        conn = cx.Connection("w", command="npx", args=["w"], tools=[cx.Tool("create")])
        self.assertEqual(cx.for_claude([conn], False), ([], {}))
        self.assertEqual(cx.for_claude([conn], True)[0][3], "mcp__w__*")

    def test_codex_same_key_name_not_mixed(self):
        a = cx.Connection("a", command="npx", args=["a"], env={"API_KEY": "k1"})
        b = cx.Connection("b", command="npx", args=["b"], env={"API_KEY": "k2"})
        args, env = cx.for_codex([a, b], True)
        self.assertEqual(env, {"API_KEY": "k1"})
        self.assertFalse(any("mcp_servers.b." in x for x in args))

    def test_odd_shapes(self):
        self.assertRaises(ValueError, cx.parse, "uv sync\nnode --version\ndocker pull x")
        conn = cx.parse('{"mcpServers": {"n": {"command": "npx", "args": "-y pkg", "env": {"K": null}}}}')[0]
        self.assertEqual(conn.args, ["-y", "pkg"])
        self.assertEqual(conn.missing(), [("env", "K")])
        self.assertEqual(cx.parse('{"command": "npx \'pkg"}')[0].command, "npx")
        self.assertEqual(cx.parse('{"g": {"httpUrl": "https://g.example/mcp"}}')[0].url, "https://g.example/mcp")
        self.assertEqual(cx.clean_name("x__y"), "x_y")

    def test_book_ignores_bad_fields(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)/"c.json"
            path.write_text(json.dumps([{"name": "n", "env": ["x"], "enabled": "false", "args": "a b", "url": {}}]))
            conn = cx.Book(path).items[0]
            self.assertEqual((conn.env, conn.enabled, conn.args, conn.url), ({}, True, [], ""))
            self.assertEqual(conn.missing(), [])
