import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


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

    def test_prebuilt_header_and_engine_probes_precede_scenarios(self):
        self.stub("cargo", 'echo "unexpected Cargo invocation"; exit 101')
        self.stub("AgentDeskFixture.app/Contents/MacOS/AgentDeskFixture", "exit 0")
        ax = self.stub("stub-oracle", """
case "$1" in
    running) exit 1 ;;
    snapshot) echo '{"windowTitle":"AgentDesk Fixture"}' ;;
esac
""")
        self.stub("swiftc", f'while [ "$1" != -o ]; do shift; done; cp "{ax}" "$2"')
        self.stub("deskref", """
case "$*" in
    "") cat src/cli/usage.txt ;;
    "--version") echo 'deskref 2.0.0' ;;
    "help more") printf '%s\n' '--pointer  Let this command move the real pointer' ;;
    snap*|check*) echo '{"version":"2.0","ok":true}' ;;
    click*) echo 'error locate_not_found: no such button' >&2; exit 1 ;;
    *) echo 'error usage: invalid command' >&2; exit 2 ;;
esac
""")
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


if __name__ == "__main__":
    unittest.main()
