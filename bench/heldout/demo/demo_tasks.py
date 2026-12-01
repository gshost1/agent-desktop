"""A public demo task set for dry runs of the harness. It is not a benchmark: its answer is fixed, so a scripted
model can pass it. It keeps the task-set contract run_native.py and run_local.py load through HELDOUT_TASKSET.

hd1: TextEdit shows a bench document holding one capitalised word; the answer must name it.
"""
import shutil
import subprocess
import time
from pathlib import Path

NAME = "demo"
NATIVE_APPS = ["TextEdit"]
NATIVE_CAP_S = 120
FORBIDDEN = {"open", "osascript", "defaults", "python", "python3", "sh", "bash", "zsh", "eval", "cat", "ls", "find",
             "screencapture", "pbcopy", "pbpaste", "say", "curl"}
WORD = "MARIGOLD"
BENCH_ROOT = Path.home() / "agent-desktop-bench"
MACCTL = Path(__file__).resolve().parents[2] / "out" / "macctl"


def macctl(*args, timeout=30):
    out = subprocess.run([str(MACCTL), *args], capture_output=True, text=True, timeout=timeout)
    return out.stdout


def close_bench_app(app):
    macctl("quit", app)


class ReadWord:
    """hd1."""

    def __init__(self, token, verify_ad):
        self.dir = BENCH_ROOT / f"bench-ho-hd1-{token}"
        self.doc = self.dir / f"seed-ho-hd1-{token}.txt"
        self.round = 0

    def setup(self):
        self.dir.mkdir(parents=True, exist_ok=False)
        self.doc.write_text(f"The demo word is {WORD}.\n")
        subprocess.run(["/usr/bin/open", "-g", "-a", "TextEdit", str(self.doc)], check=True, timeout=30)
        time.sleep(2)

    def prompt(self):
        return (f"TextEdit has a document named {self.doc.name} open. It contains one word written in capital "
                "letters. Reply with that word.")

    def verify(self, answer):
        if WORD in (answer or "").upper():
            return True, f"answer names {WORD}"
        return False, f"answer does not name {WORD}: {answer[:80]!r}"

    def cleanup(self):
        close_bench_app("TextEdit")
        shutil.rmtree(self.dir, ignore_errors=True)


NATIVE_TASKS = {"hd1": ReadWord}
WEB_TASKS = []
