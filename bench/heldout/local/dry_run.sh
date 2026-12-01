#!/bin/bash
# Dry run of the local-model arm with no model: local/step_stub.py plays a fixed script against the public demo
# task set (HELDOUT_TASKSET=demo/demo_tasks.py). The right answer must pass the verifier and a wrong one must fail,
# and the saved view must show the document's word, which only the real tool reading the real app can produce.
set -euo pipefail
H=$(cd "$(dirname "$0")/.." && pwd)
B=$(dirname "$H")
P=${HELDOUT_PY:-python3}
OWNER="perf/speed-cost heldout dry run"
work=$(mktemp -d "${TMPDIR:-/tmp}/ho-dry.XXXXXX")
port=$($P -I -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
stub_pid=""
cleanup() { [ -n "$stub_pid" ] && kill "$stub_pid" 2>/dev/null; bash "$B/lockq.sh" release "$OWNER" > /dev/null 2>&1 || true; }
trap cleanup EXIT
bash "$B/lockq.sh" take "$OWNER" 5 > /dev/null

play() {
  printf '%s' "$1" > "$work/script.json"
  rm -f "$work/script.log"
  $P -I "$H/local/step_stub.py" "$port" "$work/script.json" &
  stub_pid=$!
  for _ in $(seq 1 50); do $P -I -c "import socket; socket.create_connection(('127.0.0.1', $port), 1)" 2>/dev/null && break; sleep 0.1; done
  $P -I "$H/arms/run_local.py" --arm ad16 --task hd1 --step-url "http://127.0.0.1:$port/step" --model scripted \
    --host ci --experiment "dry-run-$2"
  kill "$stub_pid"; wait "$stub_pid" 2>/dev/null || true; stub_pid=""
}

play '{"replies": ["agent-desktop snapshot --app TextEdit --lines", "answer: MARIGOLD"]}' right
play '{"replies": ["agent-desktop snapshot --app TextEdit --lines", "answer: DAISY"]}' wrong

$P -I - "$H/runs/demo/results-native-local.jsonl" <<'PY'
import json, sys
from pathlib import Path
rows = {r["experiment"]: r for r in map(json.loads, Path(sys.argv[1]).read_text().splitlines())}
right, wrong = rows["dry-run-right"], rows["dry-run-wrong"]
view = (Path(right["views"]) / "000.txt").read_text()
checks = [("right answer passes", right["success"] is True), ("wrong answer fails", wrong["success"] is False),
          ("one tool call each", right["calls"] == 1 and wrong["calls"] == 1),
          ("the view came from TextEdit and shows the word", "MARIGOLD" in view),
          ("both rows valid, cleanup clean, no violations",
           all(r.get("valid") and not r.get("cleanup_failed") and not r.get("violations") for r in (right, wrong)))]
for name, ok in checks:
    print(("ok    " if ok else "FAIL  ") + name)
print(f"right: {right['verify']} | wrong: {wrong['verify']} | view {len(view)} bytes")
sys.exit(0 if all(ok for _, ok in checks) else 1)
PY
