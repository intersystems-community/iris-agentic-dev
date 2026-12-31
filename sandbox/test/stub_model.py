#!/usr/bin/env python3
"""A stand-in for the Anthropic Messages API, for tests that need an agent to call a tool without a
model. It records the tools the agent offers and what each call returned, and asks for the web
tools on the first turn. Runs inside the agent container."""

import json
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

LOG = sys.argv[1]
CALLS = [
    ("webfetch", {"url": "https://example.com", "format": "text"}),
    ("websearch", {"query": "iris"}),
]


def events(blocks, stop):
    yield "message_start", {
        "message": {
            "id": "msg_stub", "type": "message", "role": "assistant", "model": "stub",
            "content": [], "stop_reason": None, "usage": {"input_tokens": 1, "output_tokens": 1},
        }
    }
    for i, block in enumerate(blocks):
        if block[0] == "text":
            yield "content_block_start", {"index": i, "content_block": {"type": "text", "text": ""}}
            yield "content_block_delta", {"index": i, "delta": {"type": "text_delta", "text": block[1]}}
        else:
            _, name, args = block
            start = {"type": "tool_use", "id": f"toolu_{i}", "name": name, "input": {}}
            yield "content_block_start", {"index": i, "content_block": start}
            delta = {"type": "input_json_delta", "partial_json": json.dumps(args)}
            yield "content_block_delta", {"index": i, "delta": delta}
        yield "content_block_stop", {"index": i}
    yield "message_delta", {"delta": {"stop_reason": stop}, "usage": {"output_tokens": 1}}
    yield "message_stop", {}


class Stub(BaseHTTPRequestHandler):
    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        tools = [t.get("name") for t in body.get("tools", [])]
        results = [
            part
            for m in body.get("messages", [])
            if isinstance(m.get("content"), list)
            for part in m["content"]
            if part.get("type") == "tool_result"
        ]
        with open(LOG, "a") as f:
            f.write(json.dumps({"tools": tools, "results": results}) + "\n")
        if tools and not results:
            blocks, stop = [("tool", n, a) for n, a in CALLS], "tool_use"
        else:
            blocks, stop = [("text", "done")], "end_turn"
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        for name, data in events(blocks, stop):
            data["type"] = name
            self.wfile.write(f"event: {name}\ndata: {json.dumps(data)}\n\n".encode())

    def log_message(self, *args):
        pass


ThreadingHTTPServer(("127.0.0.1", 8765), Stub).serve_forever()
