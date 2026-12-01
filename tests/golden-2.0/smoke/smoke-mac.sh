#!/usr/bin/env bash
# Smoke test of deskref 2.0's 14 verbs on a Mac, through the real engine (LegacyEngine), JSON output.
#
# Usage:   tests/golden-2.0/smoke/smoke-mac.sh [OUT_DIR]
# Env:     DESKREF=/path/to/binary   the 2.0 binary (default: agent-desktop built from feat/deskref-2;
#                                    the binary is renamed deskref later)
#          SKIP_FIXTURE_APP=1         skip building tests/fixture-app (needs swiftc)
# Output:  OUT_DIR (default ~/deskref2-smoke-<timestamp>) with one JSON reply and one stderr file per step
#          (steps/NN.json, steps/NN.stderr; DESKREF_ENGINE_TIMING=1 puts per-phase timing there), results.tsv
#          (step, command, expected, got, PASS/FAIL) and OUT_DIR.tar.gz.
#
# It takes focus for about 2 minutes on TextEdit, Calculator, Finder and the fixture app, and moves the real
# pointer once (type --pointer into the fixture's secure field). It never saves a
# document: the only TextEdit document is a fixture file it writes, and nothing types into it. It quits only apps
# whose process started during the run, by pid.
set -uo pipefail

BIN="${DESKREF:-agent-desktop}"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
OUT="${1:-$HOME/deskref2-smoke-$(date +%Y%m%d-%H%M%S)}"
if [ -e "$OUT" ] && [ -n "$(ls -A "$OUT" 2>/dev/null)" ]; then
  echo "refusing to write into a folder that is not empty: $OUT" >&2
  exit 2
fi
mkdir -p "$OUT/steps" "$OUT/work"
export DESKREF_HOME="$OUT/home" DESKREF_SESSION=smoke
unset DESKREF_ENGINE
LOG="$OUT/run.log"
RESULTS="$OUT/results.tsv"
printf 'step\tcommand\texpected\tgot\tresult\n' > "$RESULTS"
step_number=0

[ "$(uname -s)" = "Darwin" ] || { echo "macOS only" >&2; exit 2; }
"$BIN" --version > "$OUT/version.txt" 2>&1 || { echo "cannot run $BIN" >&2; exit 2; }

pids_before="$(ps -axo pid= | tr -d ' ' | sort -u)"

reply_code() {
  if grep -q '"ok":true' "$1"; then
    echo ok
  else
    grep -oE '"code":"[a-z_]+"' "$1" | head -1 | cut -d'"' -f4
  fi
}

# step EXPECTED ARGS...: runs "$BIN" ARGS... --json and records whether the reply is EXPECTED
# ("ok" or an error code).
step() {
  local expected="$1"; shift
  step_number=$((step_number + 1))
  local file="$OUT/steps/$(printf '%02d' "$step_number").json"
  "$BIN" "$@" --json > "$file" 2> "${file%.json}.stderr"
  local got
  got="$(reply_code "$file")"
  local result=FAIL
  [ "$got" = "$expected" ] && result=PASS
  printf '%s\t%s\t%s\t%s\t%s\n' "$step_number" "$*" "$expected" "${got:-none}" "$result" >> "$RESULTS"
  printf '%-4s %-5s %s (expected %s, got %s)\n' "$step_number" "$result" "$*" "$expected" "${got:-none}"
}

# script_step EXPECTED APP TEXT: runs a do batch from stdin.
script_step() {
  local expected="$1" app="$2" text="$3"
  step_number=$((step_number + 1))
  local file="$OUT/steps/$(printf '%02d' "$step_number").json"
  printf '%s\n' "$text" | "$BIN" do --app "$app" --json > "$file" 2> "${file%.json}.stderr"
  local got
  got="$(reply_code "$file")"
  local result=FAIL
  [ "$got" = "$expected" ] && result=PASS
  printf '%s\tdo (%s)\t%s\t%s\t%s\n' "$step_number" "$(printf '%s' "$text" | tr '\n' ';')" "$expected" "${got:-none}" "$result" >> "$RESULTS"
  printf '%-4s %-5s do %s (expected %s, got %s)\n' "$step_number" "$result" "$(printf '%s' "$text" | tr '\n' ';')" "$expected" "${got:-none}"
}

# reply_check STEP_LABEL PATTERN FILE: records whether FILE (an earlier step's reply) matches the extended regex
# PATTERN, so a step is proved by what the app shows and not by its own ok.
reply_check() {
  local label="$1" pattern="$2" file="$3"
  step_number=$((step_number + 1))
  local result=FAIL
  grep -qE "$pattern" "$file" && result=PASS
  printf '%s\tcheck %s\t%s\t-\t%s\n' "$step_number" "$label" "$pattern" "$result" >> "$RESULTS"
  printf '%-4s %-5s check %s (%s)\n' "$step_number" "$result" "$label" "$pattern"
}

# reply_lacks STEP_LABEL PATTERN FILE: records whether FILE does not match the extended regex PATTERN.
reply_lacks() {
  local label="$1" pattern="$2" file="$3"
  step_number=$((step_number + 1))
  local result=PASS
  grep -qE "$pattern" "$file" && result=FAIL
  printf '%s\tcheck %s\tnot %s\t-\t%s\n' "$step_number" "$label" "$pattern" "$result" >> "$RESULTS"
  printf '%-4s %-5s check %s (not %s)\n' "$step_number" "$result" "$label" "$pattern"
}

# reply_absent STEP_LABEL TEXT FIRST_STEP: records whether no reply or stderr from FIRST_STEP on contains TEXT.
reply_absent() {
  local label="$1" text="$2" first="$3" number file result=PASS
  for ((number = first; number <= step_number; number++)); do
    for file in "$(printf '%s/steps/%02d' "$OUT" "$number")".{json,stderr}; do
      [ -f "$file" ] && grep -qF -- "$text" "$file" && result=FAIL
    done
  done
  step_number=$((step_number + 1))
  printf '%s\tcheck %s\tabsent\t-\t%s\n' "$step_number" "$label" "$result" >> "$RESULTS"
  printf '%-4s %-5s check %s (absent)\n' "$step_number" "$result" "$label"
}

last_reply() { printf '%s/steps/%02d.json' "$OUT" "$step_number"; }

usage_bytes="$("$BIN" 2>/dev/null | wc -c | tr -d ' ')"
echo "usage text: $usage_bytes bytes" | tee -a "$LOG"

cat > "$OUT/work/deskref smoke.txt" <<'TXT'
deskref 2.0 smoke document. Nothing types into it and it is never saved.
TXT
open -a TextEdit "$OUT/work/deskref smoke.txt" >> "$LOG" 2>&1
sleep 3

step ok open TextEdit
step ok snap --app TextEdit
step ok read --app TextEdit
step ok find "smoke document" --app TextEdit
step ok click menu "Edit > Select All" --app TextEdit
step ok press escape --app TextEdit
step ok wait --text "smoke document" --app TextEdit --timeout 5000
step ok open

step ok open Calculator
step ok click button "7" --app Calculator
step ok press 2 --app Calculator
step ok snap --app Calculator
step ok press escape --app Calculator

open -a Finder /Applications >> "$LOG" 2>&1
sleep 2
step ok open Finder
step ok scroll down --app Finder
step ok scroll up --app Finder

if [ "${SKIP_FIXTURE_APP:-0}" != "1" ] && command -v swiftc > /dev/null; then
  if bash "$repo/tests/fixture-app/build.sh" "$OUT/work" >> "$LOG" 2>&1; then
    /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister \
      -f "$OUT/work/AgentDeskFixture.app" >> "$LOG" 2>&1
    open "$OUT/work/AgentDeskFixture.app" >> "$LOG" 2>&1
    sleep 4
    step ok open AgentDeskFixture
    step ok fill textbox "text-input" "hello" --app AgentDeskFixture
    step ok type textbox "text-input" " world" --app AgentDeskFixture
    step ok select "option-picker" "Beta" --app AgentDeskFixture
    step ok check "toggle-box" --app AgentDeskFixture
    step ok uncheck "toggle-box" --app AgentDeskFixture
    step ok click "primary-button" --app AgentDeskFixture
    step ok wait --text "click-1" --app AgentDeskFixture --timeout 5000
    secure_set='(\\n|")(secure-echo: )?set(\\n|")'
    step ok read --app AgentDeskFixture
    reply_lacks "secure-echo not yet set" "$secure_set" "$(last_reply)"
    secure_first="$step_number"
    step ok type --pointer textbox "secure-input" "smoke-pw-4d1c" --app AgentDeskFixture
    step ok read --app AgentDeskFixture
    reply_check "secure-echo shows the entry" "$secure_set" "$(last_reply)"
    step ok snap --app AgentDeskFixture
    reply_absent "typed secret never printed" "smoke-pw-4d1c" "$secure_first"
    script_step ok AgentDeskFixture "$(printf 'focus textbox "text-input"\nnote "smoke"')"
    script_step policy_denied AgentDeskFixture 'hover "primary-button"'
    step ok snap --app AgentDeskFixture
    first_ref="$(grep -oE '"ref":"e[0-9]+"' "$OUT/steps/$(printf '%02d' "$step_number").json" | head -1 | cut -d'"' -f4)"
    if [ -n "$first_ref" ]; then
      step ok read "$first_ref" --app AgentDeskFixture
    fi
  else
    echo "fixture app did not build; see $LOG" | tee -a "$LOG"
  fi
fi

step stale_ref click e99999 --app TextEdit
step locate_not_found click button "No Such Button 7f3a" --app TextEdit
step usage click

ps -axo pid=,comm= | while read -r pid comm; do
  printf '%s\n' "$pids_before" | grep -qx "$pid" && continue
  case "$comm" in
    */TextEdit.app/*|*/Calculator.app/*|*/AgentDeskFixture.app/*) kill -TERM "$pid" 2>/dev/null && echo "quit $comm ($pid)" >> "$LOG" ;;
  esac
done

passed="$(awk -F'\t' 'NR>1 && $5=="PASS"' "$RESULTS" | wc -l | tr -d ' ')"
total="$(awk -F'\t' 'NR>1' "$RESULTS" | wc -l | tr -d ' ')"
echo "$passed of $total steps passed" | tee -a "$LOG"
tar -czf "$OUT.tar.gz" -C "$(dirname "$OUT")" "$(basename "$OUT")"
echo "output: $OUT.tar.gz"
