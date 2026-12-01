#!/usr/bin/env bash
# Smoke test of deskref 2.0's 14 verbs on a Mac, through the real engine (LegacyEngine), JSON output.
#
# Usage:   tests/golden-2.0/smoke/smoke-mac.sh [OUT_DIR]
# Env:     DESKREF=/path/to/binary   the 2.0 binary (default: agent-desktop built from feat/deskref-2;
#                                    the binary is renamed deskref later)
#          SKIP_FIXTURE_APP=1         skip building tests/fixture-app (needs swiftc)
# Output:  OUT_DIR (default ~/deskref2-smoke-<timestamp>) with one JSON reply and one stderr file per step
#          (steps/NN.json, steps/NN.stderr; DESKREF_ENGINE_TIMING=1 puts per-phase timing there), results.tsv
#          (step, command, expected, got, PASS/FAIL) and OUT_DIR.tar.gz. The tarball holds window titles and build
#          paths from this machine; read it before sharing it.
#
# It takes focus for about 2 minutes on TextEdit, Calculator, Finder and the fixture app, and moves the real
# pointer once (type --pointer into the fixture's secure field). It never saves a document: the only TextEdit
# document is a fixture file it writes, and nothing types into it. On exit, interrupted or not, it quits only apps
# whose process started during the run, by pid, and unregisters the fixture app it built.
#
# Most effects are proved by a later read of what the app shows (`check` rows in results.tsv): find hits, the
# Calculator display, the fixture's echo readouts for fill/type/select/check/uncheck/click and the secure field.
# The TextEdit menu click, escape presses, Finder scrolls and the do batch's focus are trusted on their reply.
set -uo pipefail

BIN="${DESKREF:-agent-desktop}"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
LSREGISTER=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister

[ "$(uname -s)" = "Darwin" ] || { echo "macOS only" >&2; exit 2; }
"$BIN" --version > /dev/null 2>&1 || { echo "cannot run $BIN" >&2; exit 2; }

OUT="${1:-$HOME/deskref2-smoke-$(date +%Y%m%d-%H%M%S)}"
if [ -e "$OUT" ] && [ -n "$(ls -A "$OUT" 2>/dev/null)" ]; then
  echo "refusing to write into a folder that is not empty: $OUT" >&2
  exit 2
fi
mkdir -p "$OUT/steps" "$OUT/work" || exit 2
OUT="$(cd "$OUT" && pwd -P)"
if [ -e "$OUT.tar.gz" ]; then
  echo "refusing to overwrite $OUT.tar.gz" >&2
  exit 2
fi
export DESKREF_HOME="$OUT/home" DESKREF_SESSION=smoke
unset DESKREF_ENGINE DESKREF_POINTER
LOG="$OUT/run.log"
RESULTS="$OUT/results.tsv"
printf 'step\tcommand\texpected\tgot\tresult\n' > "$RESULTS"
step_number=0
"$BIN" --version > "$OUT/version.txt" 2>&1

pids_before="$(ps -axo pid= | tr -d ' ' | sort -u)"
fixture_registered=0

cleanup() {
  ps -axo pid=,comm= | while read -r pid comm; do
    printf '%s\n' "$pids_before" | grep -qx "$pid" && continue
    case "$comm" in
      */TextEdit.app/*|*/Calculator.app/*|*/AgentDeskFixture.app/*)
        kill -TERM "$pid" 2>/dev/null && echo "quit $comm ($pid)" >> "$LOG" ;;
    esac
  done
  if [ "$fixture_registered" = 1 ]; then
    "$LSREGISTER" -u "$OUT/work/AgentDeskFixture.app" >> "$LOG" 2>&1
    fixture_registered=0
  fi
}
trap cleanup EXIT
trap 'exit 130' INT TERM

# reply_code FILE: "ok" when the top-level reply is ok, else its error code. serde_json sorts keys, so the
# top-level object ends with "ok":…,"version":…}; a failed do nests earlier steps' "ok":true inside it.
reply_code() {
  if grep -qE '"ok":true,"version":"[0-9.]+"\}$' "$1"; then
    echo ok
  else
    grep -oE '"code":"[a-z_]+"' "$1" | head -1 | cut -d'"' -f4
  fi
}

record() {
  local command="$1" expected="$2" got="$3" result="$4"
  printf '%s\t%s\t%s\t%s\t%s\n' "$step_number" "$command" "$expected" "$got" "$result" >> "$RESULTS"
  printf '%-4s %-5s %s (expected %s, got %s)\n' "$step_number" "$result" "$command" "$expected" "$got"
}

# step EXPECTED ARGS...: runs "$BIN" ARGS... --json and records whether the reply is EXPECTED
# ("ok" or an error code).
step() {
  local expected="$1"; shift
  step_number=$((step_number + 1))
  local file got result=FAIL
  file="$(printf '%s/steps/%02d.json' "$OUT" "$step_number")"
  "$BIN" "$@" --json > "$file" 2> "${file%.json}.stderr"
  got="$(reply_code "$file")"
  [ "$got" = "$expected" ] && result=PASS
  record "$*" "$expected" "${got:-none}" "$result"
}

# script_step EXPECTED APP TEXT: runs a do batch from stdin.
script_step() {
  local expected="$1" app="$2" text="$3"
  step_number=$((step_number + 1))
  local file got result=FAIL
  file="$(printf '%s/steps/%02d.json' "$OUT" "$step_number")"
  printf '%s\n' "$text" | "$BIN" do --app "$app" --json > "$file" 2> "${file%.json}.stderr"
  got="$(reply_code "$file")"
  [ "$got" = "$expected" ] && result=PASS
  record "do ($(printf '%s' "$text" | tr '\n' ';'))" "$expected" "${got:-none}" "$result"
}

# reply_check LABEL PATTERN FILE: records whether FILE (an earlier step's reply) matches the extended regex
# PATTERN, so a step is proved by what the app shows and not by its own ok.
reply_check() {
  local label="$1" pattern="$2" file="$3" result=FAIL
  step_number=$((step_number + 1))
  [ -f "$file" ] && grep -qE "$pattern" "$file" && result=PASS
  record "check $label" "$pattern" - "$result"
}

# reply_absent LABEL TEXT FIRST_STEP: records whether no reply or stderr from FIRST_STEP on contains TEXT.
reply_absent() {
  local label="$1" text="$2" first="$3" number file result=PASS
  for ((number = first; number <= step_number; number++)); do
    for file in "$(printf '%s/steps/%02d' "$OUT" "$number")".{json,stderr}; do
      [ -f "$file" ] && grep -qF -- "$text" "$file" && result=FAIL
    done
  done
  step_number=$((step_number + 1))
  record "check $label" absent - "$result"
}

# missing LABEL: records a FAIL for a step that could not run.
missing() {
  step_number=$((step_number + 1))
  record "$1" ran none FAIL
}

last_reply() { printf '%s/steps/%02d.json' "$OUT" "$step_number"; }

# readout NAME VALUE: a regex for a fixture readout line "NAME: VALUE" in a JSON-escaped read reply.
readout() { printf '(\\\\n|")%s: %s(\\\\n|")' "$1" "$2"; }

# await_process NAME: waits up to 15 s for a process named NAME to run, so the first deskref step does not race
# the launch. Records nothing; the next step fails if the app never came up.
await_process() {
  local tries=0
  until pgrep -x "$1" > /dev/null; do
    tries=$((tries + 1))
    [ "$tries" -ge 150 ] && return 1
    sleep 0.1
  done
}

usage_bytes="$("$BIN" 2>/dev/null | wc -c | tr -d ' ')"
echo "usage text: $usage_bytes bytes" | tee -a "$LOG"

cat > "$OUT/work/deskref smoke.txt" <<'TXT'
deskref 2.0 smoke document. Nothing types into it and it is never saved.
TXT
open -a TextEdit "$OUT/work/deskref smoke.txt" >> "$LOG" 2>&1
await_process TextEdit
step ok wait --window "deskref smoke" --app TextEdit --timeout 15000
step ok open TextEdit
step ok snap --app TextEdit
step ok read --app TextEdit
reply_check "read shows the document" 'smoke document' "$(last_reply)"
step ok find "smoke document" --app TextEdit
reply_check "find hits the document" '"hits":\[\{' "$(last_reply)"
step ok click menu "Edit > Select All" --app TextEdit
step ok press escape --app TextEdit
step ok wait --text "smoke document" --app TextEdit --timeout 5000
step ok open

step ok open Calculator
step ok press escape --app Calculator
step ok click button "7" --app Calculator
step ok press 2 --app Calculator
step ok snap --app Calculator
reply_check "Calculator shows 72" '[^0-9.]72"' "$(last_reply)"

open -a Finder /Applications >> "$LOG" 2>&1
step ok wait --window "Applications" --app Finder --timeout 15000
step ok open Finder
step ok scroll down --app Finder
step ok scroll up --app Finder

if [ "${SKIP_FIXTURE_APP:-0}" != "1" ] && command -v swiftc > /dev/null; then
  if pgrep -x AgentDeskFixture > /dev/null; then
    echo "an AgentDeskFixture from an earlier run is still running; quit it and rerun" | tee -a "$LOG"
    missing "fixture app (an earlier instance is running)"
  elif bash "$repo/tests/fixture-app/build.sh" "$OUT/work" >> "$LOG" 2>&1; then
    "$LSREGISTER" -f "$OUT/work/AgentDeskFixture.app" >> "$LOG" 2>&1 && fixture_registered=1
    open "$OUT/work/AgentDeskFixture.app" >> "$LOG" 2>&1
    await_process AgentDeskFixture
    step ok wait --window "AgentDesk Fixture" --app AgentDeskFixture --timeout 15000
    step ok open AgentDeskFixture
    step ok fill textbox "text-input" "hello" --app AgentDeskFixture
    step ok type textbox "text-input" " world" --app AgentDeskFixture
    step ok select "option-picker" "Beta" --app AgentDeskFixture
    step ok check "toggle-box" --app AgentDeskFixture
    step ok read --app AgentDeskFixture
    reply_check "fill and type reached text-echo" "$(readout text-echo 'hello world')" "$(last_reply)"
    reply_check "select reached picker-status" "$(readout picker-status Beta)" "$(last_reply)"
    reply_check "check turned toggle-status on" "$(readout toggle-status on)" "$(last_reply)"
    step ok uncheck "toggle-box" --app AgentDeskFixture
    step ok click "primary-button" --app AgentDeskFixture
    step ok wait --text "click-1" --app AgentDeskFixture --timeout 5000
    step ok read --app AgentDeskFixture
    reply_check "uncheck turned toggle-status off" "$(readout toggle-status off)" "$(last_reply)"
    reply_check "click reached click-status" "$(readout click-status click-1)" "$(last_reply)"
    reply_check "secure-echo starts empty" "$(readout secure-echo empty)" "$(last_reply)"
    secure_first="$((step_number + 1))"
    step ok type --pointer textbox "secure-input" "smoke-pw-4d1c" --app AgentDeskFixture
    step ok read --app AgentDeskFixture
    reply_check "secure-echo shows the entry" "$(readout secure-echo set)" "$(last_reply)"
    step ok snap --app AgentDeskFixture
    script_step ok AgentDeskFixture "$(printf 'focus textbox "text-input"\nnote "smoke"')"
    script_step policy_denied AgentDeskFixture 'hover "primary-button"'
    step ok snap --app AgentDeskFixture
    first_ref="$(grep -oE '"ref":"e[0-9]+"' "$(last_reply)" | head -1 | cut -d'"' -f4)"
    if [ -n "$first_ref" ]; then
      step ok read "$first_ref" --app AgentDeskFixture
      reply_check "read by ref returns text" '"text":"[^"]' "$(last_reply)"
    else
      missing "read <first ref> (the snap printed no ref)"
    fi
    reply_absent "typed secret never printed" "smoke-pw-4d1c" "$secure_first"
  else
    echo "fixture app did not build; see $LOG" | tee -a "$LOG"
    missing "fixture app (build failed)"
  fi
elif [ "${SKIP_FIXTURE_APP:-0}" != "1" ]; then
  missing "fixture app (swiftc not found)"
fi

step stale_ref click e99999 --app TextEdit
step locate_not_found click button "No Such Button 7f3a" --app TextEdit
step usage click

cleanup
passed="$(awk -F'\t' 'NR>1 && $5=="PASS"' "$RESULTS" | wc -l | tr -d ' ')"
total="$(awk -F'\t' 'NR>1' "$RESULTS" | wc -l | tr -d ' ')"
echo "$passed of $total steps passed" | tee -a "$LOG"
tar -czf "$OUT.tar.gz" -C "$(dirname "$OUT")" "$(basename "$OUT")"
echo "output: $OUT.tar.gz"
