import csv
import json
import os
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
from unittest.mock import patch

from oracle import fixture_state


HERE = Path(__file__).resolve().parent


class RunnerTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.out = self.root / "out"
        self.stub("uname", "echo Darwin")
        self.env = {
            **os.environ,
            "PATH": f"{self.root}:{os.environ['PATH']}",
            "AGENT_DESKTOP_E2E_PYTHON": sys.executable,
            "DESKREF_E2E_OUT": str(self.out),
            "DESKREF_E2E_EXCLUSIVE": "0",
            "DESKREF_E2E_BIN": str(self.root / "deskref"),
            "DESKREF_E2E_FIXTURE_DIR": str(self.root),
            "ENGINES": "legacy",
            "RUSTUP_TOOLCHAIN": "test-local-toolchain",
            "SCENARIOS": "usage",
        }

    def stub(self, name, script):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(f"#!/bin/bash\n{script}\n")
        path.chmod(0o700)
        return path

    def run_suite(self, skip_build):
        return subprocess.run(
            ["/bin/bash", str(HERE / "run.sh")],
            env={**self.env, "DESKREF_E2E_SKIP_BUILD": str(int(skip_build))},
            capture_output=True, text=True, timeout=15,
        )

    def test_offline_cache_miss_reports_header_and_never_retries_online(self):
        cargo = self.stub("cargo", 'echo "cargo $*"; echo "missing cached dependency" >&2; exit 101')
        self.stub("rustup", f'test "$1 $2 $3" = "run test-local-toolchain cargo" || exit 99; shift 3; exec "{cargo}" "$@"')
        result = self.run_suite(skip_build=False)
        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertEqual(result.stdout, (self.out / "run.log").read_text())
        self.assertEqual(
            result.stdout.splitlines()[0],
            f"deskref E2E: binary={self.root}/deskref | version=unavailable | engines=legacy | probes=reported per engine below",
        )
        self.assertEqual(result.stdout.count("cargo build "), 1)
        self.assertIn("cargo build --locked --offline --release -p agent-desktop", result.stdout)
        self.assertIn("DESKREF_E2E_SKIP_BUILD=1", result.stdout)

    def mock_prebuilt(self):
        self.stub("cargo", 'echo "unexpected Cargo invocation"; exit 101')
        self.stub("AgentDeskFixture.app/Contents/MacOS/AgentDeskFixture", """
printf '%s\n' "$$" > "$DESKREF_E2E_STATE.pid"
if [ "${MOCK_PHASE:-}" != 'state file' ]; then
    echo '{"ready":true}' > "$DESKREF_E2E_STATE"
fi
""")
        ax = self.stub("stub-oracle", """
case "$1" in
    running) [ "$2" = com.apple.TextEdit ] ;;
    pid) [ "${MOCK_PHASE:-}" != 'fixture launch' ] && cat "$DESKREF_E2E_STATE.pid" ;;
    processes)
        if [ -f "$DESKREF_E2E_STATE.pid" ] && [ "${MOCK_PHASE:-}" != 'fixture launch' ]; then
            printf '{"processes":[{"pid":%s,"path":"%s","launchedAt":1}]}\n' "$(cat "$DESKREF_E2E_STATE.pid")" "$DESKREF_E2E_FIXTURE_DIR/AgentDeskFixture.app/Contents/MacOS/AgentDeskFixture"
        else
            echo '{"processes":[]}'
        fi ;;
    snapshot)
        [ "$#" -ge 4 ] || { echo 'snapshot needs a key' >&2; exit 1; }
        if [ "$2" = com.apple.TextEdit ]; then
            printf '{"windowTitle":"%s","text":"Deskref E2E bench document. The suite never writes to or saves it in TextEdit.","readMs":1}\n' "$(cat "$DESKREF_E2E_STATE.bench")"
        elif [ "${MOCK_PHASE:-}" = 'AX snapshot responsiveness' ] && [ "${5:-}" = focusedRole ]; then
            echo 'delayed targeted snapshot' >&2
            exec sleep 5
        elif [ "${MOCK_PHASE:-}" = 'AX read' ]; then
            echo 'AXWindows read failed' >&2; exit 1
        elif [ "${MOCK_PHASE:-}" = 'window appearance' ]; then
            echo '{"windowTitle":null}'
        else
            echo '{"windowTitle":"AgentDesk Fixture","focusedRole":"AXTable","readMs":1}'
        fi ;;
esac
""")
        self.stub("swiftc", f'while [ "$1" != -o ]; do shift; done; cp "{ax}" "$2"')
        self.stub("open", 'printf "%s\n" "${3##*/}" > "$DESKREF_E2E_STATE.bench"')
        self.stub("deskref", """
case "$*" in
    "") cat src/cli/usage.txt ;;
    "--version") echo 'deskref 2.0.0' ;;
    "help more") printf '%s\n' '--pointer  Let this command move the real pointer' ;;
    snap*|check*) echo '{"version":"2.0","ok":true}' ;;
    click*) echo 'error locate_not_found: no such button' >&2; exit 1 ;;
    "--json click e01 --app TextEdit") echo '{"version":"2.0","ok":false,"error":{"code":"ref_malformed"}}'; exit 1 ;;
    "--json click e99999 --app TextEdit") echo '{"version":"2.0","ok":false,"error":{"code":"stale_ref"}}'; exit 1 ;;
    *) echo 'error usage: invalid command'; exit 2 ;;
esac
""")

    def test_prebuilt_header_and_engine_probes_precede_scenarios(self):
        self.mock_prebuilt()
        result = self.run_suite(skip_build=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(result.stdout, (self.out / "run.log").read_text())
        first, probes, *_, summary = result.stdout.splitlines()
        self.assertEqual(
            first,
            f"deskref E2E: binary={self.root}/deskref | version=deskref 2.0.0 | engines=legacy | probes=reported per engine below",
        )
        self.assertEqual(probes, "PROBES legacy: text_view=missing text_replies=missing scroll_in=missing")
        self.assertEqual(summary, "9 passed, 0 failed, 0 pending ()")
        records = [json.loads(line) for line in (self.out / "steps/legacy/probes/setup.ax.jsonl").read_text().splitlines()]
        snapshots = [record for record in records if record["command"][0] == "snapshot"]
        self.assertEqual([record["command"][3:] for record in snapshots],
                         [["windowTitle"], ["windowTitle", "focusedRole"]])
        self.assertTrue(all(record["oracle"]["readMs"] == 1 for record in snapshots))

    def test_probe_setup_failure_records_each_phase_and_keeps_independent_steps(self):
        self.mock_prebuilt()
        for index, phase in enumerate(("fixture launch", "window appearance", "state file", "AX read", "AX snapshot responsiveness")):
            with self.subTest(phase=phase):
                self.out = self.root / f"out-{index}"
                limit = "0.6" if phase == "AX snapshot responsiveness" else "0.4"
                self.env.update(DESKREF_E2E_OUT=str(self.out), DESKREF_E2E_AX_TIMEOUT="0.4",
                                DESKREF_E2E_AX_RESPONSIVE_MS="600", MOCK_PHASE=phase,
                                SCENARIOS="usage snap errors")
                result = self.run_suite(skip_build=True)
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertEqual(result.stdout, (self.out / "run.log").read_text())
                self.assertIn(f"{phase}: waited ", result.stdout)
                self.assertIn(f"(limit {limit}s)", result.stdout)
                with (self.out / "results.tsv").open() as file:
                    rows = list(csv.DictReader(file, delimiter="\t"))
                failed = [row for row in rows if row["result"] == "FAIL"]
                self.assertEqual(len(failed), 1, failed)
                self.assertEqual(failed[0]["command"], "probe setup")
                self.assertIn("command=launch_fixture --check-responsiveness; exit=1;", failed[0]["diagnostic"])
                self.assertIn(f"{phase}: waited ", failed[0]["diagnostic"])
                if phase == "window appearance":
                    self.assertIn('Last oracle stdout (up to 20 lines):\n{"windowTitle":null}', result.stdout)
                if phase == "AX read":
                    self.assertIn("Last oracle stderr (up to 20 lines):\nAXWindows read failed", result.stdout)
                if phase == "AX snapshot responsiveness":
                    self.assertIn("Last oracle stderr (up to 20 lines):\ndelayed targeted snapshot", result.stdout)
                self.assertTrue(any(row["result"] == "PROBE" and row["diagnostic"] == "scroll_in" for row in rows))
                self.assertEqual(sum(row["scenario"] == "usage" and row["result"] == "PASS" for row in rows), 9)
                self.assertEqual(sum(row["scenario"] == "errors" and row["result"] == "PASS" for row in rows), 5)
                pending = [row for row in rows if row["result"] == "PENDING probe_setup"]
                self.assertGreater(sum(row["scenario"] == "snap" for row in pending), 1)
                self.assertGreater(sum(row["scenario"] == "errors" for row in pending), 1)
                self.assertTrue(all(row["diagnostic"] in failed[0]["diagnostic"] for row in pending))
                self.assertTrue(result.stdout.endswith(f"14 passed, 1 failed, {len(pending)} pending (probe_setup)\n"))

    def test_finder_large_area_offset_must_move_from_the_same_area_baseline(self):
        def entry(path, offset, width, height):
            return {"path": path, "offset": offset, "width": width, "height": height}

        before = [entry("0/1", 0.0, 180, 500), entry("0/2", 0.0, 760, 500)]
        higher = "@largest-higher:" + json.dumps(before)
        lower_before = [entry("0/1", 0.0, 180, 500), entry("0/2", 0.4, 760, 500)]
        lower = "@largest-lower:" + json.dumps(lower_before)
        sidebar_only = [entry("0/1", 0.5, 180, 500), entry("0/2", 0.0, 760, 500)]
        icon_view = [entry("0/1", 0.0, 180, 500), entry("0/2", 0.4, 760, 500)]
        missing_path = [entry("0/1", 0.5, 180, 500), entry("9/9", 0.4, 760, 500)]

        self.assertFalse(fixture_state.matches(sidebar_only, higher))
        self.assertTrue(fixture_state.matches(icon_view, higher))
        self.assertFalse(fixture_state.matches(missing_path, higher))
        self.assertTrue(fixture_state.matches(before, lower))
        self.assertFalse(fixture_state.matches(lower_before, lower))
        self.assertFalse(fixture_state.matches([], lower))

    def test_ax_poll_retries_timeout_then_nonzero_exit(self):
        count = self.root / "count"
        oracle = self.stub("retry-oracle", f"""
read -r count < '{count}' || count=0
printf '%s\n' "$((count + 1))" > '{count}'
case "$count" in
    0) exec sleep 2 ;;
    1) echo 'AX temporarily unavailable' >&2; exit 1 ;;
    *) echo '{{"windowTitle":"AgentDesk Fixture"}}' ;;
esac
""")
        stdout = StringIO()
        with patch.dict(os.environ, {"DESKREF_E2E_AX_TIMEOUT": "2"}), \
                patch.object(fixture_state, "AX_CALL_TIMEOUT", 0.3), redirect_stdout(stdout):
            status = fixture_state.main(["ax", str(oracle), "com.agentdesktop.fixture",
                                         "windowTitle", '"AgentDesk Fixture"'])
        self.assertEqual(status, 0)
        self.assertEqual(count.read_text(), "3\n")
        self.assertEqual(stdout.getvalue(), '"AgentDesk Fixture"\n')

    def test_fixture_reap_signals_only_repo_build_and_reports_foreign_fixture(self):
        build = self.root / "repo/tests/fixture-app/build"
        owned = build.joinpath(".fixture-previous.ABC", *fixture_state.FIXTURE_EXECUTABLE)
        foreign = self.root.joinpath("other", *fixture_state.FIXTURE_EXECUTABLE)
        gone = self.root / "gone"
        terminated = self.root / "terminated"
        repo_process = {"pid": 17, "path": str(owned), "launchedAt": 123}
        other_process = {"pid": 18, "path": str(foreign), "launchedAt": 124}
        oracle = self.stub("fixture-inventory", f"""
case "$1" in
    processes)
        if [ -e '{gone}' ]; then
            echo '{json.dumps({"processes": [other_process]})}'
        else
            echo '{json.dumps({"processes": [repo_process, other_process]})}'
        fi ;;
    terminate) printf '%s\n' "$*" >> '{terminated}'; touch '{gone}' ;;
esac
""")
        result = subprocess.run(
            [sys.executable, str(HERE / "oracle/fixture_state.py"), "fixture-reap", str(oracle),
             str(build)], env={**self.env, "DESKREF_E2E_AX_TIMEOUT": "1"},
            capture_output=True, text=True, check=False,
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn('"pid": 18', result.stderr)
        self.assertIn(str(foreign), result.stderr)
        self.assertEqual(terminated.read_text(), f"terminate com.agentdesktop.fixture 17 {owned} 123\n")

    def test_fixture_launch_rejects_duplicate_processes_with_identity_details(self):
        path = self.root.joinpath(*fixture_state.FIXTURE_EXECUTABLE)
        processes = [{"pid": pid, "path": str(path), "launchedAt": pid} for pid in (31, 32)]
        oracle = self.stub("duplicate-fixture", f"""echo '{json.dumps({"processes": processes})}'""")
        result = subprocess.run(
            [sys.executable, str(HERE / "oracle/fixture_state.py"), "fixture-one", str(oracle),
             str(self.root), str(path), "31"],
            env={**self.env, "DESKREF_E2E_AX_TIMEOUT": "0.2"}, capture_output=True, text=True, check=False,
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn(f"expected one fixture pid 31 at {path}", result.stderr)
        self.assertIn('"pid": 31', result.stderr)
        self.assertIn('"pid": 32', result.stderr)

    def test_truncated_ax_read_cannot_satisfy_oracle_with_partial_value(self):
        oracle = self.stub("truncated-ax", """echo '{"sheetOpen":false,"traversalLimit":"depthLimit","readMs":3}'""")
        result = subprocess.run(
            [sys.executable, str(HERE / "oracle/fixture_state.py"), "ax", str(oracle),
             "com.apple.TextEdit", "sheetOpen", "false"],
            env={**self.env, "DESKREF_E2E_AX_TIMEOUT": "0.2"}, capture_output=True, text=True, check=False,
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn("AX traversal reached depthLimit", result.stderr)

    def test_close_retries_with_exact_window_title(self):
        marker = self.root / "first-close"
        oracle = self.stub("close-oracle", f"""
[ "$*" = 'close com.apple.TextEdit deskref bench' ] || exit 2
if [ ! -e '{marker}' ]; then
    touch '{marker}'
    echo 'AX temporarily unavailable' >&2
    exit 1
fi
""")
        with patch.dict(os.environ, {"DESKREF_E2E_AX_TIMEOUT": "1"}):
            status = fixture_state.main(["ax-command", str(oracle), "close", "com.apple.TextEdit", "deskref bench"])
        self.assertEqual(status, 0)
        self.assertTrue(marker.exists())


if __name__ == "__main__":
    unittest.main()
