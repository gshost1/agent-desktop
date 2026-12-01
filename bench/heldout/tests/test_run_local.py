import json
import os
import socket
import subprocess
import sys
import tempfile
import time
import types
import unittest
from pathlib import Path

HELDOUT = Path(__file__).resolve().parent.parent
_OWN_TASKSET = "HELDOUT_TASKSET" not in os.environ
os.environ.setdefault("HELDOUT_TASKSET", str(HELDOUT / "demo" / "demo_tasks.py"))
sys.path.insert(0, str(HELDOUT))
sys.path.insert(0, str(HELDOUT / "arms"))
import run_local  # noqa: E402
if _OWN_TASKSET:
    del os.environ["HELDOUT_TASKSET"]

STUB = HELDOUT / "local" / "step_stub.py"


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


class StubServer:
    def __init__(self, replies, folder):
        self.script = Path(folder) / "script.json"
        self.script.write_text(json.dumps({"replies": replies}))
        self.port = free_port()
        self.proc = subprocess.Popen([sys.executable, "-I", str(STUB), str(self.port), str(self.script)])
        deadline = time.time() + 10
        while time.time() < deadline:
            try:
                socket.create_connection(("127.0.0.1", self.port), timeout=0.2).close()
                return
            except OSError:
                time.sleep(0.05)
        raise RuntimeError("stub did not start")

    @property
    def url(self):
        return f"http://127.0.0.1:{self.port}/step"

    def log(self):
        log = self.script.with_suffix(".log")
        return [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []

    def stop(self):
        self.proc.kill()
        self.proc.wait()


def fake_tool(folder, name):
    path = Path(folder) / name
    path.write_text('#!/bin/sh\necho "VIEW from $(basename "$0") args: $*"\n')
    path.chmod(0o755)
    return path


class ToolArgvTests(unittest.TestCase):
    def test_maps_the_model_word_to_the_arm_program(self):
        argv, refused = run_local.tool_argv('agent-desktop snap --app "Text Edit"', "deskref")
        self.assertIsNone(refused)
        self.assertEqual(argv, ["deskref", "snap", "--app", "Text Edit"])

    def test_a_hash_is_text_not_a_comment(self):
        argv, refused = run_local.tool_argv("agent-desktop open http://x/#frag --app A", "deskref")
        self.assertIsNone(refused)
        self.assertEqual(argv, ["deskref", "open", "http://x/#frag", "--app", "A"])

    def test_quoted_operators_are_text(self):
        argv, refused = run_local.tool_argv('agent-desktop fill e3 "a; b | c"', "agent-desktop")
        self.assertIsNone(refused)
        self.assertEqual(argv, ["agent-desktop", "fill", "e3", "a; b | c"])

    def test_refuses_shell_syntax_and_other_programs(self):
        for cmd in ["agent-desktop snap | head", "agent-desktop snap; open /", "agent-desktop snap > out.txt",
                    "agent-desktop snap $(whoami)", "agent-desktop snap&& ls", "osascript -e 'beep'", "", 'agent-desktop "unclosed']:
            argv, refused = run_local.tool_argv(cmd, "agent-desktop")
            self.assertIsNone(argv, cmd)
            self.assertTrue(refused, cmd)


class DriveTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR"))
        self.dir = Path(self.tmp.name)
        self.bin = self.dir / "bin"
        self.bin.mkdir()
        fake_tool(self.bin, "agent-desktop")
        fake_tool(self.bin, "deskref")
        self.env = dict(os.environ, PATH=f"{self.bin}:{os.environ['PATH']}")
        self.task = types.SimpleNamespace(prompt=lambda: "read the word")

    def tearDown(self):
        self.tmp.cleanup()

    def run_drive(self, arm, replies, deadline_s=60):
        stub = StubServer(replies, self.dir)
        try:
            rdir = self.dir / f"run-{arm}"
            rdir.mkdir()
            a = types.SimpleNamespace(arm=arm, step_url=stub.url)
            result = run_local.drive(a, self.task, self.env, str(self.dir), rdir, time.time() + deadline_s)
            return result, rdir, stub.log()
        finally:
            stub.stop()

    def test_runs_commands_through_the_arm_program_and_stops_on_the_answer(self):
        result, rdir, log = self.run_drive("deskref2", ['agent-desktop snap --app "TextEdit"', "answer: MARIGOLD"])
        self.assertEqual(result["stop"], "answer")
        self.assertEqual(result["answer"], "MARIGOLD")
        self.assertEqual(result["calls"], 1)
        self.assertEqual((rdir / "views" / "000.txt").read_text().strip(), "VIEW from deskref args: snap --app TextEdit")
        self.assertEqual([entry["history"] for entry in log], [0, 1])
        self.assertEqual(log[1]["last_exit_code"], 0)
        self.assertEqual(result["forbidden"], [])

    def test_the_1_6_arm_runs_agent_desktop(self):
        result, rdir, _ = self.run_drive("ad16", ["agent-desktop snapshot --app TextEdit -i --lines", "answer: x"])
        self.assertIn("VIEW from agent-desktop", (rdir / "views" / "000.txt").read_text())

    def test_a_refused_command_is_answered_without_running_anything(self):
        result, rdir, log = self.run_drive("ad16", ["agent-desktop snap | head", "answer: x"])
        self.assertEqual((rdir / "views" / "000.txt").read_text(), "bench: shell syntax is not run: one tool command per reply")
        self.assertEqual(log[1]["last_exit_code"], 2)

    def test_an_unparseable_reply_stops_the_run(self):
        result, _, _ = self.run_drive("ad16", ["   "])
        self.assertEqual(result["stop"], "unparseable_reply")
        self.assertEqual(result["calls"], 0)

    def test_the_cap_stops_the_loop(self):
        result, _, _ = self.run_drive("ad16", ["agent-desktop snap"] * 5, deadline_s=-1)
        self.assertEqual(result["stop"], "cap")
        self.assertEqual(result["calls"], 0)


class RunToolTests(unittest.TestCase):
    def test_a_timeout_kills_the_whole_process_group(self):
        with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as tmp:
            marker = Path(tmp) / "late"
            script = Path(tmp) / "tool"
            script.write_text(f'#!/bin/sh\n(sleep 2; touch "{marker}") &\nsleep 30\n')
            script.chmod(0o755)
            t0 = time.time()
            rc, output, _ = run_local.run_tool([str(script)], dict(os.environ), tmp, timeout=0.5)
            self.assertEqual(rc, 124)
            self.assertLess(time.time() - t0, 5)
            time.sleep(2.5)
            self.assertFalse(marker.exists(), "a grandchild outlived the timeout")

    def test_output_that_is_not_utf8_is_kept_with_replacements(self):
        with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as tmp:
            script = Path(tmp) / "tool"
            script.write_text("#!/bin/sh\nprintf 'ok \\377\\376 done'\n")
            script.chmod(0o755)
            rc, output, _ = run_local.run_tool([str(script)], dict(os.environ), tmp)
            self.assertEqual(rc, 0)
            self.assertIn("ok", output)
            self.assertIn("done", output)


class StopResidentTests(unittest.TestCase):
    def test_only_deskref_gets_stopped_and_the_call_is_recorded(self):
        with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as tmp:
            fake_tool(tmp, "deskref")
            env = dict(os.environ, PATH=f"{tmp}:{os.environ['PATH']}")
            self.assertIsNone(run_local.stop_resident("agent-desktop", env, tmp))
            self.assertEqual(run_local.stop_resident("deskref", env, tmp),
                             "exit 0: VIEW from deskref args: --stop-resident")


class DemoTaskTests(unittest.TestCase):
    def test_the_demo_macctl_takes_the_timeout_desktop_passes(self):
        import inspect
        self.assertIn("timeout", inspect.signature(run_local.th.macctl).parameters)

    def test_the_demo_verifier_needs_the_word(self):
        task = run_local.th.NATIVE_TASKS["hd1"]("t0", "/nonexistent")
        self.assertTrue(task.verify("the word is marigold")[0])
        self.assertFalse(task.verify("the word is daisy")[0])


if __name__ == "__main__":
    unittest.main()
