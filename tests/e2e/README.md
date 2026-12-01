# macOS deskref E2E

Run from the repository root in an unlocked macOS desktop session with Accessibility permission for the runner:

```sh
DESKREF_E2E_EXCLUSIVE=1 bash tests/e2e/run.sh
```

The suite drives AgentDeskFixture and Calculator and opens a temporary TextEdit document and Finder folder. Do not interact with the desktop while it runs. It does not save the TextEdit document. Cleanup closes the named bench windows and terminates only recorded processes started by the suite. Before launch, the runner also removes leftover fixture processes whose executable is in this checkout's `tests/fixture-app/build`. If a fixture from another build is still running, the runner reports its PID and executable path instead of terminating it.

The runner builds offline. Install the pinned Rust toolchain and cache or vendor the locked Cargo dependencies before running, or use prebuilt artifacts with `DESKREF_E2E_SKIP_BUILD=1`. Both modes need a local macOS SDK and Swift compiler to build the Accessibility oracle.

| Variable | Default and purpose |
| --- | --- |
| `SCENARIOS` | All scenarios. Set a space-separated subset, such as `usage snap`. |
| `ENGINES` | `legacy`. Set a space-separated engine list to repeat the suite. |
| `DESKREF_E2E_EXCLUSIVE` | Set to `1` to hold the shared desktop interaction lock. |
| `DESKREF_E2E_BIN` | `target/release/agent-desktop`. Set an absolute path to test a different binary. |
| `DESKREF_E2E_SKIP_BUILD` | Set to `1` to reuse the CLI, helper, and fixture. |
| `DESKREF_E2E_FIXTURE_DIR` | With skip-build, defaults to `tests/fixture-app/build`; must contain `AgentDeskFixture.app`. |
| `DESKREF_E2E_OUT` | Fresh directory under `${TMPDIR:-/tmp}`; contains `results.tsv`, `run.log`, and separate stdout and stderr files for each step. A sibling `.tar.gz` archives it. |
| `DESKREF_E2E_AX_TIMEOUT` | `20` seconds per oracle wait. Increase it for slower desktops. |
| `DESKREF_E2E_AX_RESPONSIVE_MS` | `2000` milliseconds for the targeted AX snapshot after the fixture window appears. |

The first line reports the binary path, version, and selected engines. Each engine then reports its probes for text views, text receipts and errors, and labelled scrolling. A check that requires a missing feature reports `PENDING <feature>`. Read the diagnostic in its stderr file or TSV row. The final summary counts passes, failures, and pending checks separately.

If fixture probe setup fails, the run records one failure with the phase and elapsed time. Fixture-dependent steps report `PENDING probe_setup`, while the remaining scenarios and parser probe still run. The `*.ax.jsonl` artifacts record each AX attempt, including the requested keys, subprocess time, and the oracle's `readMs` when it returns JSON.
