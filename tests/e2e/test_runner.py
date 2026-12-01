import csv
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
    snapshot)
        if [ "$2" = com.apple.TextEdit ]; then
            printf '{"windowTitle":"%s","text":"Deskref E2E bench document. The suite never writes to or saves it in TextEdit."}\n' "$(cat "$DESKREF_E2E_STATE.bench")"
        elif [ "${MOCK_PHASE:-}" = 'AX snapshot responsiveness' ] && [ "$#" -eq 3 ]; then
            echo 'delayed full snapshot' >&2
            exec sleep 5
        elif [ "${MOCK_PHASE:-}" = 'AX read' ]; then
            echo 'AXWindows read failed' >&2; exit 1
        elif [ "${MOCK_PHASE:-}" = 'window appearance' ]; then
            echo '{"windowTitle":null}'
        else
            echo '{"windowTitle":"AgentDesk Fixture"}'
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
    *) echo 'error usage: invalid command' >&2; exit 2 ;;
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

    def test_probe_setup_failure_records_each_phase_and_keeps_independent_steps(self):
        self.mock_prebuilt()
        for index, phase in enumerate(("fixture launch", "window appearance", "state file", "AX read", "AX snapshot responsiveness")):
            with self.subTest(phase=phase):
                self.out = self.root / f"out-{index}"
                limit = "2" if phase == "AX snapshot responsiveness" else "0.4"
                self.env.update(DESKREF_E2E_OUT=str(self.out), DESKREF_E2E_AX_TIMEOUT="3" if limit == "2" else limit, MOCK_PHASE=phase,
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
                    self.assertIn("Last oracle stderr (up to 20 lines):\ndelayed full snapshot", result.stdout)
                self.assertTrue(any(row["result"] == "PROBE" and row["diagnostic"] == "scroll_in" for row in rows))
                self.assertEqual(sum(row["scenario"] == "usage" and row["result"] == "PASS" for row in rows), 9)
                self.assertEqual(sum(row["scenario"] == "errors" and row["result"] == "PASS" for row in rows), 5)
                pending = [row for row in rows if row["result"] == "PENDING probe_setup"]
                self.assertGreater(sum(row["scenario"] == "snap" for row in pending), 1)
                self.assertGreater(sum(row["scenario"] == "errors" for row in pending), 1)
                self.assertTrue(all(row["diagnostic"] in failed[0]["diagnostic"] for row in pending))
                self.assertTrue(result.stdout.endswith(f"14 passed, 1 failed, {len(pending)} pending (probe_setup)\n"))

    def test_finder_offset_must_decrease_from_the_post_scroll_baseline(self):
        self.assertTrue(fixture_state.matches([0, 0.2], "@any-lower:[0,0.4]"))
        self.assertFalse(fixture_state.matches([0, 0.4], "@any-lower:[0,0.4]"))
        self.assertFalse(fixture_state.matches([0, 0.5], "@any-lower:[0,0.4]"))
        self.assertFalse(fixture_state.matches([0], "@any-lower:[0,0.4]"))
        self.assertFalse(fixture_state.matches([], "@any-lower:[]"))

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


if __name__ == "__main__":
    unittest.main()
