#!/usr/bin/env python3
import json
import subprocess
import sys
import threading

TIMEOUT_SECONDS = 20


def send(proc, message):
    proc.stdin.write((json.dumps(message) + "\n").encode())
    proc.stdin.flush()


def read_response(proc, request_id):
    while True:
        line = proc.stdout.readline()
        if not line:
            raise RuntimeError("mcp server closed stdout before answering id %s" % request_id)
        try:
            parsed = json.loads(line)
        except ValueError:
            continue
        if parsed.get("id") == request_id:
            return line.rstrip(b"\r\n"), parsed


def run(binary):
    proc = subprocess.Popen(
        [binary, "mcp"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
    )
    watchdog = threading.Timer(TIMEOUT_SECONDS, proc.kill)
    watchdog.start()
    try:
        send(proc, {
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "measure", "version": "0"},
            },
        })
        read_response(proc, 1)
        send(proc, {"jsonrpc": "2.0", "method": "notifications/initialized"})
        send(proc, {"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
        raw, parsed = read_response(proc, 2)
        return {"mcp_tools": len(parsed["result"]["tools"]), "mcp_tools_list_bytes": len(raw)}
    finally:
        watchdog.cancel()
        proc.kill()
        proc.wait()


if __name__ == "__main__":
    try:
        print(json.dumps(run(sys.argv[1])))
    except Exception as error:
        sys.stderr.write("measure_mcp: %s\n" % error)
        sys.exit(1)
