#!/bin/bash
# Bench a candidate agent-desktop binary on the remote bench Mac, from the control Mac, in one command.
#
#   bash bench/heldout/bench_candidate.sh <label> <path-to-agent-desktop> [task ids|all] [n]
#   bash bench/heldout/bench_candidate.sh --status <label>      tail the remote log of the latest pass
#   bash bench/heldout/bench_candidate.sh --collect <label>     fetch the rows, print the report against every arm
#   bash bench/heldout/bench_candidate.sh --stop                ask the running pass to stop after its current run
#
# <label> names the arm (lowercase, digits, dots, dashes; not a built-in arm). The binary's
# agent-desktop-macos-helper must sit next to it (a release build of `-p agent-desktop -p agent-desktop-macos
# --bins` leaves both in target/release). Task ids are comma-separated (hn1,hw3) or all; n is the number of
# rounds (default 5), each round running every task once in the same rotation, seeds and caps as the Sonnet pass.
#
# It refuses when the estimated spend passes CAP_USD (default 15, list price), when a pass is already running,
# or when the label already holds a different binary. It syncs the harness (bench/heldout, without runs, out and
# the Swift helpers, whose compiled copies on the remote must not be rebuilt), copies the binary and helper as
# they are (ad-hoc linker signature kept), and starts cand_pass.sh detached in the remote GUI session. The pass
# stops itself past CAP_USD. WAIT=1 makes the command wait for the pass and collect at the end.
# CONTROL=<arm>:<native task ids>:<n> runs an already registered candidate arm (for example ad-main) as the
# same-day control, interleaved per round with the candidate; --collect writes its rows as <arm>-ctl.
# TASKSET=<local task module> runs another task set with the task-set contract (for example a private one
# outside the repo): its folder is copied to the remote bench HOME under .agent-desktop-bench-target/, owner-only,
# and must carry a FROZEN.md that pins every file's sha256. Its rows go to results/candidates/<set NAME>/.
# Env: MODEL (claude-sonnet-5-5), CAP_USD (enforced by the remote pass too), NATIVE_USD (estimate per native run, 0.10), NOTE (one line for VERSION), CONTROL, TASKSET, BENCH_HOST, BENCH_USER_FILE.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
BENCH_HOST=${BENCH_HOST:?set BENCH_HOST to the bench Mac (host or address); it is not stored in the repository}
BENCH_USER_FILE=${BENCH_USER_FILE:?set BENCH_USER_FILE to the file holding the bench account name}
SSHDIR=$HOME/.agent-desktop-bench-target/remote/ssh
RESULTS=$HOME/.agent-desktop-bench-target/remote/results
MODEL=${MODEL:-claude-sonnet-5-5}
CAP_USD=${CAP_USD:-15}
PY=${HELDOUT_PY:-python3.11}
BUILTIN=" ad-14 ad-137 ad-up peekaboo cua bh pw ab "
NATIVE_USD=${NATIVE_USD:-0.10}
WEB_USD=0.03

U=$(<"$BENCH_USER_FILE")
SSHOPTS=(-o SetEnv=LANG=en_US.UTF-8 -o BatchMode=yes -o ConnectTimeout=20 -i "$SSHDIR/bench_ed25519" -o "UserKnownHostsFile=$SSHDIR/known_hosts")
mask() { sed "s/$U/<user>/g"; }
r() { ssh "${SSHOPTS[@]}" "$U@$BENCH_HOST" "$@" 2> >(mask >&2) | mask; }
put() { rsync -a -e "ssh ${SSHOPTS[*]}" "$@" 2>&1 | mask; }
BH="bench-tools/home"
MIRROR="$BH/.t3/worktrees/agent-desktop/perf-speed-cost/bench"
LOGS="bench-tools/logs"

check_label() {
  [[ $1 =~ ^[a-z0-9][a-z0-9.-]{0,40}$ ]] || { echo "label must match [a-z0-9][a-z0-9.-]*: $1" >&2; exit 2; }
  [[ $BUILTIN != *" $1 "* ]] || { echo "label $1 is a built-in arm" >&2; exit 2; }
}

taskset_info() {
  "$PY" -I - "$TASKSET" "$@" <<'PY'
import importlib.util, sys
spec = importlib.util.spec_from_file_location("heldout_taskset", sys.argv[1])
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)
if sys.argv[2] == "name":
    print(m.NAME)
else:
    native, web = list(m.NATIVE_TASKS), [t["id"] for t in m.WEB_TASKS]
    picked = native + web if sys.argv[3] == "all" else sys.argv[3].split(",")
    unknown = [t for t in picked if t not in native + web]
    if unknown:
        sys.exit(f"unknown task {unknown}")
    print(sum(t in native for t in picked), sum(t in web for t in picked))
PY
}

collect() {
  local label=$1 dir=$RESULTS/candidates rows=heldout/runs
  if [ -n "${TASKSET:-}" ]; then local ts; ts=$(taskset_info name); dir=$dir/$ts; rows=heldout/runs/$ts; fi
  mkdir -p "$dir/raw-$label"
  local kind
  for kind in native web; do
    put "$U@$BENCH_HOST:$MIRROR/$rows/results-$kind.jsonl" "$dir/raw-$label/" 2>/dev/null || echo "no $kind rows on the bench Mac"
  done
  put "$U@$BENCH_HOST:$MIRROR/$rows/web/$label-$MODEL/runs.jsonl" "$dir/raw-$label/web-runs.jsonl" || true
  "$PY" -I - "$dir/raw-$label" "$label" "$dir" "$HERE/.." <<'PY'
import json, sys
from pathlib import Path
raw, label, out = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3])
sys.path.insert(0, sys.argv[4])
import pricing
def price(line):
    cost, _ = pricing.row_cost(json.loads(line))
    return cost or 0.0
for name in ("results-native.jsonl", "results-web.jsonl"):
    p = raw / name
    rows = [l for l in p.read_text().splitlines() if l.strip() and json.loads(l).get("arm") == label] if p.exists() else []
    (out / f"{label}-{name}").write_text("".join(l + "\n" for l in rows))
    print(f"{label}-{name}: {len(rows)} rows")
cost = sum(price(l) for l in (out / f"{label}-results-native.jsonl").read_text().splitlines() if l.strip())
web = raw / "web-runs.jsonl"
cost += sum(price(l) for l in web.read_text().splitlines() if l.strip()) if web.exists() else 0
print(f"{label} list-price spend: ${cost:.2f}")
PY
  local extra=()
  if r "test -f $LOGS/cand-$label.control" > /dev/null 2>&1; then
    local spec from ctl
    spec=$(r "cat $LOGS/cand-$label.control"); from=${spec##* }; ctl=${spec%%:*}
    "$PY" -I - "$dir/raw-$label/results-native.jsonl" "$from" "$ctl" "$dir/$label-control-results-native.jsonl" "$HERE/.." <<'PY'
import json, sys
from pathlib import Path
src, start, arm, out = Path(sys.argv[1]), int(sys.argv[2]), sys.argv[3], Path(sys.argv[4])
sys.path.insert(0, sys.argv[5])
import pricing
rows = [json.loads(l) for l in src.read_text().splitlines()[start:] if l.strip()]
rows = [dict(r, arm=f"{arm}-ctl") for r in rows if r.get("arm") == arm]
out.write_text("".join(json.dumps(r) + "\n" for r in rows))
print(f"control {arm}-ctl: {len(rows)} rows, list-price ${sum(pricing.row_cost(r)[0] or 0.0 for r in rows):.2f}")
PY
    extra=("$dir/$label-control-results-native.jsonl")
  fi
  local base=("$RESULTS/results-native.jsonl" "$RESULTS/results-web.jsonl" "$RESULTS/ad137-results-web.jsonl")
  [ -n "${TASKSET:-}" ] && base=()
  "$PY" -I "$HERE/report.py" --model "$MODEL" --focus "$label" --results ${base[@]+"${base[@]}"} \
    "$dir/$label-results-native.jsonl" "$dir/$label-results-web.jsonl" ${extra[@]+"${extra[@]}"} > "$dir/REPORT-$label.md"
  echo "report: $dir/REPORT-$label.md"
}

case "${1:-}" in
  --status) check_label "$2"
    r "L=$LOGS/cand-$2.log; tail -n +\$(grep -n 'CAND START' \$L | tail -1 | cut -d: -f1) \$L | tail -n 25"; exit 0 ;;
  --collect) check_label "$2"; collect "$2"; exit 0 ;;
  --stop) r "touch bench-tools/STOP && echo STOP written"; exit 0 ;;
  ""|-h|--help) sed -n 2,21p "$0"; exit 2 ;;
esac

LABEL=$1; BIN=$2; TASKS=${3:-all}; N=${4:-5}
check_label "$LABEL"
[ -f "$BIN" ] || { echo "no binary: $BIN" >&2; exit 2; }
HELPER=$(dirname "$BIN")/agent-desktop-macos-helper
[ -f "$HELPER" ] || { echo "no agent-desktop-macos-helper next to $BIN" >&2; exit 2; }
file -b "$BIN" | grep -q arm64 || { echo "$BIN is not an arm64 Mach-O" >&2; exit 2; }
[[ $N =~ ^[1-9][0-9]?$ ]] || { echo "n must be 1-99" >&2; exit 2; }
ALL="hn1 hn2 hn3 hn4 hn5 hn6 hn7 hn8 hw1 hw2 hw3 hw4 hw5 hw6 hw7 hp1 hp2 hp3"
if [ -n "${TASKSET:-}" ]; then
  [ -f "$TASKSET" ] && [ -f "$(dirname "$TASKSET")/FROZEN.md" ] || { echo "TASKSET needs the module and a FROZEN.md beside it" >&2; exit 2; }
  read -r nn nw < <(taskset_info count "$TASKS") || exit 2
else
  if [ "$TASKS" != all ]; then
    for t in ${TASKS//,/ }; do [[ " $ALL " == *" $t "* ]] || { echo "unknown task $t" >&2; exit 2; }; done
  fi
  list=${TASKS//,/ }; [ "$TASKS" = all ] && list=$ALL
  nn=0; nw=0; for t in $list; do [[ $t == hn* ]] && nn=$((nn + 1)) || nw=$((nw + 1)); done
fi
cn=0; cr=0
if [ -n "${CONTROL:-}" ]; then
  IFS=: read -r ctl_label ctl_list cr <<< "$CONTROL"
  [[ $cr =~ ^[1-9][0-9]?$ ]] || { echo "CONTROL must be <arm>:<native task ids>:<n>" >&2; exit 2; }
  for t in ${ctl_list//,/ }; do cn=$((cn + 1)); done
fi
est=$("$PY" -I -c "print(round($N * ($nn * $NATIVE_USD + $nw * $WEB_USD) + $cr * $cn * $NATIVE_USD, 2))")
echo "estimate: $N rounds x ($nn native x \$$NATIVE_USD + $nw web x \$$WEB_USD) + control $cr x $cn native = \$$est (cap \$$CAP_USD)"
"$PY" -I -c "import sys; sys.exit(0 if $est <= $CAP_USD else 1)" || { echo "estimate passes CAP_USD; not starting" >&2; exit 4; }

SHA=$(shasum -a 256 "$BIN" | cut -c1-16)
VERSION="$("$BIN" --version) candidate $LABEL sha256 $SHA${NOTE:+ ($NOTE)}"
[[ $(codesign -dv "$BIN" 2>&1) == *"Signature=adhoc"* ]] || echo "warning: $BIN is not ad-hoc signed like ad-14" >&2

busy=$(r "pgrep -fl 'cand_pass.sh|arms_pass.sh|remote_run_all.sh|ab_pass.sh|web_pass.sh' | grep -v pgrep | wc -l | tr -d ' '")
[ "$busy" = 0 ] || { echo "a pass is already running on the bench Mac; not starting" >&2; exit 5; }
CAND="$BH/.agent-desktop-bench-target/heldout-tools/candidates/$LABEL"
old=$(r "cat $CAND/VERSION 2>/dev/null || true")
if [ -n "$old" ] && [[ $old != *"sha256 $SHA"* ]]; then
  echo "label $LABEL already holds another binary ($old); pick a new label" >&2; exit 6
fi
r "rm -f bench-tools/STOP bench-tools/STOP-SPEND; mkdir -p $CAND"
put --exclude 'runs*' --exclude 'out/' --exclude '__pycache__' --exclude '*.swift' --exclude 'REPORT*' \
  --exclude 'COSTS*' "$HERE/" "$U@$BENCH_HOST:$MIRROR/heldout/"
put "$HERE/../driver.py" "$HERE/../pricing.py" "$U@$BENCH_HOST:$MIRROR/"
put "$BIN" "$HELPER" "$U@$BENCH_HOST:$CAND/"
printf '%s\n' "$VERSION" > "${TMPDIR:-/tmp}/ho-cand-version"
put "${TMPDIR:-/tmp}/ho-cand-version" "$U@$BENCH_HOST:$CAND/VERSION"
r "cd $CAND && LC_ALL=C shasum -a 256 agent-desktop | cut -c1-16 && ./agent-desktop --version"
if [ -n "${CONTROL:-}" ]; then
  r "test -x $BH/.agent-desktop-bench-target/heldout-tools/candidates/$ctl_label/agent-desktop" || { echo "no registered arm $ctl_label for the control" >&2; exit 2; }
  ROWS_REMOTE=heldout/runs; [ -n "${TASKSET:-}" ] && ROWS_REMOTE=heldout/runs/$(taskset_info name)
  r "L=$MIRROR/$ROWS_REMOTE/results-native.jsonl; echo $CONTROL \$( [ -f \$L ] && wc -l < \$L | tr -d ' ' || echo 0) > $LOGS/cand-$LABEL.control"
else
  r "rm -f $LOGS/cand-$LABEL.control"
fi
TS_ARG=""
if [ -n "${TASKSET:-}" ]; then
  TS_DIR=$(cd "$(dirname "$TASKSET")" && pwd); TS_REMOTE=.agent-desktop-bench-target/$(basename "$TS_DIR")
  r "mkdir -p -m 700 $BH/$TS_REMOTE && chmod 700 $BH/$TS_REMOTE"
  put --exclude 'feas/' --exclude '__pycache__' --exclude 'tests/' --exclude '*.swift' "$TS_DIR/" "$U@$BENCH_HOST:$BH/$TS_REMOTE/"
  TS_ARG=$TS_REMOTE/$(basename "$TASKSET")
fi
r "CAP_USD=$CAP_USD zsh $MIRROR/heldout/remote/cand_start.sh cand-$LABEL.log $LABEL $TASKS $N $MODEL ${CONTROL:-none} $TS_ARG"
echo "started: $LABEL on $TASKS, n=$N, model $MODEL. Watch: bash $0 --status $LABEL; collect: bash $0 --collect $LABEL"
if [ "${WAIT:-0}" = 1 ]; then
  until r "L=$LOGS/cand-$LABEL.log; tail -n +\$(grep -n 'CAND START' \$L | tail -1 | cut -d: -f1) \$L | grep -E 'CAND COMPLETE|ending the pass|SPEND CAP|API REFUSED|no candidate|does not match'" > /dev/null; do
    sleep 120
  done
  r "tail -n 3 $LOGS/cand-$LABEL.log"
  collect "$LABEL"
fi
