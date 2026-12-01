"""A scripted stand-in for the local model's /step endpoint, for a dry run of run_local.py with no model.

python3 -I step_stub.py <port> <script.json>

The script (kept outside the repository when it names a private task's app) is
  {"replies": ["agent-desktop snapshot --app \\"TextEdit\\" -i --lines", "answer: report.rtf"]}
Each POST /step gets the next reply in order; past the end it answers "answer: (script ended)". A reply that starts
with `answer:` comes back as the answer, any other as the command. Every request appends one line to <script>.log:
the step number, the history length, and the byte size and exit code of the last output, never the output itself.
"""
import json
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

PORT, SCRIPT = int(sys.argv[1]), Path(sys.argv[2])
LOG = SCRIPT.with_suffix(".log")
REPLIES = json.loads(SCRIPT.read_text())["replies"]
STATE = {"next": 0}


def parse(reply):
    text = reply.strip()
    if text.startswith("answer:"):
        return {"command": None, "answer": text[len("answer:"):].strip()}
    return {"command": text.splitlines()[0] if text else None, "answer": None}


class Handler(BaseHTTPRequestHandler):
    def do_POST(self):
        if self.path != "/step":
            self.send_error(404)
            return
        body = json.loads(self.rfile.read(int(self.headers.get("Content-Length", "0"))) or b"{}")
        history = body.get("history") or []
        n = STATE["next"]
        reply = REPLIES[n] if n < len(REPLIES) else "answer: (script ended)"
        STATE["next"] = n + 1
        last = history[-1] if history else {}
        with open(LOG, "a") as fh:
            fh.write(json.dumps({"step": n, "history": len(history), "last_output_bytes": len(last.get("output", "")),
                                 "last_exit_code": last.get("exit_code")}) + "\n")
        out = dict(parse(reply), reply=reply, prompt_tokens=0, completion_tokens=0, truncated_view=False)
        data = json.dumps(out).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, *args):
        pass


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
