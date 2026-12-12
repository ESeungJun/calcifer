"""시나리오 확인용 가짜 MCP 서버(stdio). 네트워크·AI 없음.

FAKE_TOKEN 이 "good" 이 아니면 바로 꺼진다(열쇠 확인용). 도구 두 개: search(읽기 전용), create_page.
"""
import json
import os
import sys

if os.environ.get("FAKE_TOKEN") != "good":
    sys.stderr.write("invalid token\n")
    sys.exit(1)
for line in sys.stdin:
    msg = json.loads(line)
    if msg.get("method") == "initialize":
        result = {"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}, "serverInfo": {"name": "fake"}}
    elif msg.get("method") == "tools/list":
        result = {"tools": [{"name": "search", "description": "메뉴 찾기", "annotations": {"readOnlyHint": True}},
                            {"name": "create_page", "description": "페이지 만들기"}]}
    else:
        continue
    sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": msg["id"], "result": result}) + "\n")
    sys.stdout.flush()
