"""Smoke test for a built tippani-mcp: one request makes the whole trip through the real binary.

This script plays Tippani (it starts the binary as Chrome would, and answers its requests) and Claude (it starts the
binary as the MCP server and calls list_spaces). Run: python3 scripts/smoke.py <path to tippani-mcp>
"""
import json
import os
import struct
import subprocess
import sys
import tempfile
import threading

TIMEOUT = 30


def read_frame(stream):
    head = stream.read(4)
    if len(head) < 4:
        return None
    (size,) = struct.unpack("<I", head)
    return json.loads(stream.read(size))


def write_frame(stream, msg):
    body = json.dumps(msg).encode()
    stream.write(struct.pack("<I", len(body)) + body)
    stream.flush()


def main(binary):
    # A short home: macOS socket paths must fit in 104 bytes.
    home = tempfile.mkdtemp(prefix="tmcp", dir=None if os.name == "nt" else "/tmp")
    env = {**os.environ, "HOME": home, "USERPROFILE": home}

    helper = subprocess.Popen([binary, "chrome-extension://fpndickjmlmgidkfloncmimlohajjkic/"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env)
    assert read_frame(helper.stdout) == {"type": "hello"}, "the helper didn't say hello"

    seen = []

    def tippani():
        while (req := read_frame(helper.stdout)) is not None:
            seen.append(req["type"])
            write_frame(helper.stdin, {"id": req["id"], "ok": True, "data": [{"id": "s1", "name": "Smoke space"}]})

    threading.Thread(target=tippani, daemon=True).start()

    lines = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize",
         "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "1"}}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "list_spaces", "arguments": {}}},
    ]
    mcp = subprocess.run([binary], input="".join(json.dumps(l) + "\n" for l in lines).encode(),
                         capture_output=True, env=env, timeout=TIMEOUT)
    assert mcp.returncode == 0, f"MCP server exited {mcp.returncode}: {mcp.stderr.decode()}"
    answers = [json.loads(l) for l in mcp.stdout.decode().splitlines() if l.strip()]
    assert [a["id"] for a in answers] == [1, 2], answers
    result = answers[1]["result"]
    assert not result.get("isError"), result
    assert json.loads(result["content"][0]["text"]) == [{"id": "s1", "name": "Smoke space"}], result
    assert seen == ["ai.listSpaces"], seen

    helper.stdin.close()  # the browser goes away
    assert helper.wait(timeout=TIMEOUT) == 0, "the helper didn't exit cleanly"
    print(f"smoke ok: {binary}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: smoke.py <tippani-mcp>")
    main(os.path.abspath(sys.argv[1]))
