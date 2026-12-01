#!/usr/bin/env bash
# Records 1.6 snapshot output on a Mac: the deskref 2.0 token baseline (R1) and the
# raw input for the 2.0 view goldens.
#
# Usage:   tests/golden-2.0/capture/capture-mac.sh [OUT_DIR]
# Env:     AD=/path/to/agent-desktop   1.6.x binary (default: agent-desktop on PATH)
#          INCLUDE_PRIVATE=1           also capture Mail and the first chat-style Electron app
#                                      found (their windows show personal mail and messages)
#          SKIP_FIXTURE_APP=1          skip building tests/fixture-app (needs swiftc)
# Output:  OUT_DIR (default ~/deskref2-r1-<timestamp>) and OUT_DIR.tar.gz
#
# The run takes focus for 5-10 minutes: it launches apps, opens a menu, a Save sheet (on a new,
# empty TextEdit document) and a Finder alert, and closes them again with Escape. Do not use the Mac while it runs. It quits only
# apps it launched itself, never saves a document and never clicks a button in a dialog.
set -uo pipefail

AD="${AD:-agent-desktop}"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/../../.." && pwd)"
OUT="${1:-$HOME/deskref2-r1-$(date +%Y%m%d-%H%M%S)}"
if [ -e "$OUT" ] && [ -n "$(ls -A "$OUT" 2>/dev/null)" ]; then
  echo "refusing to write into a folder that is not empty: $OUT" >&2
  exit 2
fi
mkdir -p "$OUT/raw" "$OUT/work"
export AGENT_DESKTOP_HOME="$OUT/adhome"
LOG="$OUT/run.log"
TIMES="$OUT/timings.tsv"
printf 'fixture\tvariant\texit\tms\tbytes\n' > "$TIMES"

log() { printf '%s %s\n' "$(date +%H:%M:%S)" "$*" | tee -a "$LOG"; }
now_ms() { perl -MTime::HiRes=time -e 'printf "%d\n", time*1000'; }

[ "$(uname -s)" = "Darwin" ] || { echo "macOS only" >&2; exit 2; }
version="$("$AD" version 2>&1 | tr -d '\n')"
case "$version" in
  *'"version":"1.6'*|*' 1.6.'*) ;;
  *) echo "need agent-desktop 1.6.x, got: $version" >&2; exit 2 ;;
esac
{
  echo "binary: $(command -v "$AD" || echo "$AD")"
  echo "version: $version"
  echo "macos: $(sw_vers -productVersion) $(sw_vers -buildVersion)"
  echo "hardware: $(sysctl -n hw.model) $(uname -m)"
  echo "started: $(date -u +%FT%TZ)"
} > "$OUT/env.txt"
"$AD" permissions > "$OUT/permissions.json" 2>&1
if ! grep -Eq '"accessibility":\{[^}]*"state":"granted"' "$OUT/permissions.json"; then
  echo "Accessibility is not granted to this terminal; see $OUT/permissions.json" >&2
  exit 2
fi

app_pids() { grep -oE '"pid":[0-9]+' | cut -d: -f2 | sort -u; }

apps_before="$("$AD" list-apps 2>> "$LOG")"
if ! printf '%s' "$apps_before" | grep -q '"ok":true'; then
  echo "list-apps failed, so the run could not tell your apps from its own; see $LOG" >&2
  exit 2
fi
pids_before="$(printf '%s' "$apps_before" | app_pids)"

poll() {
  local tries="$1" pattern="$2"; shift 2
  for _ in $(seq "$tries"); do
    "$AD" "$@" 2>> "$LOG" | grep -Eq "$pattern" && return 0
    sleep 0.5
  done
  log "timed out waiting for $pattern from: $*"
  return 1
}

wait_window() { poll 30 '"data":\[\{' list-windows --app "$1"; }

wait_surface() { poll 10 "\"type\":\"$2\"" list-surfaces --app "$1"; }

start_app() {
  local app="$1"; shift
  if [ "$#" -gt 0 ]; then
    open -a "$app" "$@" >> "$LOG" 2>&1
  else
    "$AD" launch "$app" --activate --timeout 30000 >> "$LOG" 2>&1
  fi
  wait_window "$app"
  "$AD" launch "$app" --activate --timeout 15000 >> "$LOG" 2>&1
}

run_one() {
  local name="$1" variant="$2"; shift 2
  local file="$OUT/raw/$name.$variant.json" t0 t1 code
  t0="$(now_ms)"
  "$AD" "$@" > "$file" 2>> "$LOG"
  code=$?
  t1="$(now_ms)"
  printf '%s\t%s\t%s\t%s\t%s\n' "$name" "$variant" "$code" "$((t1 - t0))" "$(wc -c < "$file" | tr -d ' ')" >> "$TIMES"
}

capture() {
  local name="$1" app="$2"; shift 2
  log "capture $name ($app $*)"
  run_one "$name" default    snapshot --app "$app" "$@"
  run_one "$name" lines      snapshot --app "$app" "$@" --lines
  run_one "$name" ic-lines   snapshot --app "$app" "$@" -i --compact --lines
  run_one "$name" deep       snapshot --app "$app" "$@" --max-depth 40 --include-bounds --timeout-ms 10000
  run_one "$name" surfaces   list-surfaces --app "$app"
}

open_menu() {
  local app="$1" title="$2" ref
  ref="$("$AD" snapshot --app "$app" --surface menubar --lines 2>> "$LOG" \
    | grep -oE "(@[a-z0-9]+:e[0-9]+) menuitem \\\\\"$title\\\\\"" | head -1 | cut -d' ' -f1)"
  [ -n "$ref" ] || { log "no menubar item $title in $app"; return 1; }
  "$AD" click "$ref" >> "$LOG" 2>&1
  wait_surface "$app" menu || log "menu $title did not report open; capturing anyway and closing it"
  return 0
}

close_overlay() {
  "$AD" press escape --app "$1" --headed >> "$LOG" 2>&1
  sleep 1
}

log "out: $OUT"

start_app Finder /Applications
capture finder-applications Finder

cat > "$OUT/work/deskref fixture.txt" <<'TXT'
deskref 2.0 fixture document.

This file exists so the capture has a text view with known content. It holds three
paragraphs, a list and a heading-like line, and nothing personal.

Shopping list
- paper
- pens
- a stapler
TXT
start_app TextEdit "$OUT/work/deskref fixture.txt"
capture textedit-document TextEdit

if open_menu TextEdit Format; then
  capture textedit-menu-format TextEdit --surface menu
  close_overlay TextEdit
fi

"$AD" press cmd+n --app TextEdit --headed >> "$LOG" 2>&1
wait_window TextEdit
"$AD" press cmd+s --app TextEdit --headed >> "$LOG" 2>&1
wait_surface TextEdit sheet
capture textedit-save-sheet TextEdit --surface sheet
capture textedit-save-sheet-window TextEdit
close_overlay TextEdit
"$AD" press cmd+w --app TextEdit --headed >> "$LOG" 2>&1

start_app Calculator
capture calculator Calculator

open "x-apple.systempreferences:com.apple.Appearance-Settings.extension" >> "$LOG" 2>&1
wait_window "System Settings"
sleep 2
capture system-settings-appearance "System Settings"

start_app "Font Book"
capture font-book "Font Book"

start_app "Activity Monitor"
capture activity-monitor "Activity Monitor"

start_app Safari "https://example.com"
sleep 3
capture safari-example Safari
if open_menu Safari File; then
  capture safari-menu-file Safari --surface menu
  close_overlay Safari
fi

osascript -e 'tell application "Finder" to display alert "deskref fixture alert" message "A fixture for the 2.0 view format. The capture closes it with Escape." buttons {"Cancel", "OK"} default button "OK" giving up after 30' >> "$LOG" 2>&1 &
alert_pid=$!
if wait_surface Finder alert; then
  capture alert-finder Finder --surface alert
  capture alert-finder-window Finder
else
  log "no alert surface on Finder"
fi
close_overlay Finder
kill "$alert_pid" 2>/dev/null

process_name() {
  defaults read "/Applications/$1.app/Contents/Info" CFBundleName 2>/dev/null || echo "$1"
}

for app in "Visual Studio Code" "Cursor" "Obsidian"; do
  if [ -d "/Applications/$app.app" ]; then
    start_app "$app"
    sleep 4
    capture "electron-$(echo "$app" | tr 'A-Z ' 'a-z-')" "$(process_name "$app")"
    break
  fi
done

if [ "${INCLUDE_PRIVATE:-0}" = "1" ]; then
  start_app Mail
  capture mail Mail
  for app in Slack Discord Claude Signal; do
    if [ -d "/Applications/$app.app" ]; then
      start_app "$app"
      sleep 4
      capture "electron-$(echo "$app" | tr 'A-Z ' 'a-z-')" "$(process_name "$app")"
      break
    fi
  done
fi

if [ "${SKIP_FIXTURE_APP:-0}" != "1" ] && command -v swiftc > /dev/null; then
  log "build fixture app"
  if bash "$repo/tests/fixture-app/build.sh" "$OUT/work" >> "$LOG" 2>&1; then
    lsregister=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
    "$lsregister" -f "$OUT/work/AgentDeskFixture.app" >> "$LOG" 2>&1
    "$AD" launch com.agentdesktop.fixture --activate --timeout 30000 >> "$LOG" 2>&1 \
      || open "$OUT/work/AgentDeskFixture.app" >> "$LOG" 2>&1
    wait_window AgentDeskFixture
    capture fixture-app AgentDeskFixture
  fi
fi

"$AD" list-apps 2>> "$LOG" | grep -oE '"name":"[^"]*","pid":[0-9]+' | while IFS= read -r entry; do
  name="$(printf '%s' "$entry" | sed -E 's/"name":"([^"]*)".*/\1/')"
  pid="${entry##*:}"
  printf '%s\n' "$pids_before" | grep -qx "$pid" && continue
  [ "$name" = "Finder" ] && continue
  log "quit $name (pid $pid, started by this run)"
  osascript -e "tell application \"$name\" to quit" >> "$LOG" 2>&1
done

{
  echo "finished: $(date -u +%FT%TZ)"
  echo "private apps: ${INCLUDE_PRIVATE:-0}"
} >> "$OUT/env.txt"

full_name="$(id -F 2>/dev/null)"
host="$(scutil --get ComputerName 2>/dev/null)"
local_host="$(scutil --get LocalHostName 2>/dev/null)"
{
  echo "Files that contain the account's user name, full name or computer name."
  echo "Review these before the capture leaves this Mac or reaches a commit."
  for needle in "$USER" "$full_name" "$host" "$local_host"; do
    [ -n "$needle" ] || continue
    printf '%s: ' "$needle"
    grep -rliF "$needle" "$OUT" 2>/dev/null | sed "s|^$OUT/||" | tr '\n' ' '
    echo
  done
} > "$OUT/privacy-check.txt"

rm -rf "$OUT/adhome"
tar -czf "$OUT.tar.gz" -C "$(dirname "$OUT")" "$(basename "$OUT")"
log "done: $OUT.tar.gz ($(du -h "$OUT.tar.gz" | cut -f1))"
awk -F'\t' 'NR>1 && $3!=0 {bad++} END {print (bad+0) " of " NR-1 " captures exited non-zero (see timings.tsv)"}' "$TIMES" | tee -a "$LOG"
cat "$OUT/privacy-check.txt"
