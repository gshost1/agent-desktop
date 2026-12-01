#!/bin/bash
# deskref 2.0 engine probes P1-P5. Run from a shell that has Accessibility (the same one deskref uses).
# Usage: bash probes/macos/d2/run_all.sh [out-dir]    (about 8 minutes; launches and quits apps it starts)
set -u
here="$(cd "$(dirname "$0")" && pwd)"
out="${1:-$HOME/d2-probes-out/$(date +%Y%m%d-%H%M%S)}"
bin="$out/bin"
mkdir -p "$bin"
log() { printf '%s %s\n' "$(date +%H:%M:%S)" "$*" | tee -a "$out/run.log"; }

for p in p1_identity p2_notify p4_pids p5_trust keys; do
  clang -O1 -Wall -framework ApplicationServices -o "$bin/$p" "$here/$p.c" 2>>"$out/build.log" ||
    { log "build failed: $p (see build.log)"; exit 1; }
done
{ sw_vers; uname -m; sysctl -n hw.memsize; } >"$out/system.txt"

started=""
pid_of() { pgrep -nx "$1"; }
ensure() {
  local app="$1" proc="$2"
  open -Ra "$app" 2>/dev/null || return 1
  if [ -z "$(pid_of "$proc")" ]; then started="$started$proc
"; fi
  open -a "$app"
  sleep 4
  [ -n "$(pid_of "$proc")" ]
}
version_of() { defaults read "/Applications/$1.app/Contents/Info" CFBundleShortVersionString 2>/dev/null ||
  defaults read "/System/Applications/$1.app/Contents/Info" CFBundleShortVersionString 2>/dev/null || echo "?"; }

log "P1/P3 identity: two reads 5 s apart per app"
p1_app() {
  local app="$1" proc="$2"
  if ! ensure "$app" "$proc"; then log "skip $app (not installed or did not start)"; return; fi
  local pid; pid="$(pid_of "$proc")"
  log "P1 $app pid=$pid version=$(version_of "$app")"
  { echo "== $app version=$(version_of "$app")"; "$bin/p1_identity" "$pid" 5; } >>"$out/p1.txt" 2>&1
}
p1_app "Finder" "Finder"
p1_app "Safari" "Safari"
p1_app "TextEdit" "TextEdit"
p1_app "Notes" "Notes"
p1_app "System Settings" "System Settings"
p1_app "Calculator" "Calculator"
p1_app "Activity Monitor" "Activity Monitor"
p1_app "Google Chrome" "Google Chrome"
p1_app "Slack" "Slack"
p1_app "Visual Studio Code" "Electron"
p1_app "Xcode" "Xcode"

log "P4 remote panels: TextEdit Save sheet"
if ensure "TextEdit" "TextEdit"; then
  te="$(pid_of TextEdit)"
  "$bin/keys" combo cmd+n; sleep 1
  "$bin/keys" combo cmd+s; sleep 2
  { echo "== TextEdit save sheet open"; "$bin/p4_pids" "$te"; } >>"$out/p4.txt" 2>&1
  for extra in $(pgrep -f "com.apple.appkit.xpc.openAndSavePanelService" ; pgrep -x "Open and Save Panel Service"); do
    echo "panel service pid=$extra" >>"$out/p4.txt"
  done
  "$bin/keys" combo esc; sleep 1
fi

log "P2 notification timelines: 6 s each, action at 1.5 s, model re-read every 50 ms"
p2() {
  local name="$1" app="$2" proc="$3" action="$4"
  if ! ensure "$app" "$proc"; then log "skip P2 $name"; return; fi
  local pid; pid="$(pid_of "$proc")"
  local extra; extra="$(pgrep -f com.apple.appkit.xpc.openAndSavePanelService | tr '\n' ' ')"
  log "P2 $name pid=$pid"
  { echo "== $name app=$app pid=$pid action=$action"; "$bin/p2_notify" 6 1500 50 "$action" "$pid" $extra; } \
    >"$out/p2-$name.txt" 2>&1
  sleep 1
}
K="$bin/keys"
p2 textedit-new-window "TextEdit" "TextEdit" "$K combo cmd+n"
p2 textedit-type "TextEdit" "TextEdit" "$K type 'hello probe world'"
p2 textedit-save-sheet "TextEdit" "TextEdit" "$K combo cmd+s"
"$K" combo esc; sleep 1
p2 textedit-menu "TextEdit" "TextEdit" "$K menu \$(pgrep -nx TextEdit) Format; sleep 2; $K combo esc"
p2 finder-new-window "Finder" "Finder" "$K combo cmd+n"
p2 finder-select-down "Finder" "Finder" "$K combo down"
p2 safari-new-tab "Safari" "Safari" "$K combo cmd+t"
p2 settings-search "System Settings" "System Settings" "$K combo cmd+f; $K type display"
p2 calculator-keys "Calculator" "Calculator" "$K type 12+3="
p2 notes-new-note "Notes" "Notes" "$K combo cmd+n; $K type 'probe note'"
p2 activity-idle "Activity Monitor" "Activity Monitor" "-"
p2 chrome-new-tab "Google Chrome" "Google Chrome" "$K combo cmd+t"
p2 slack-quick-switch "Slack" "Slack" "$K combo cmd+k; sleep 1; $K combo esc"
p2 vscode-palette "Visual Studio Code" "Electron" "$K combo cmd+shift+p; sleep 1; $K combo esc"

log "P5 TCC responsible process"
"$bin/p5_trust" >"$out/p5.txt" 2>&1
"$bin/p5_trust" daemon "$out/p5-daemon.txt"
sleep 3
cat "$out/p5-daemon.txt" >>"$out/p5.txt" 2>/dev/null || echo "daemon wrote nothing" >>"$out/p5.txt"

log "quitting apps this run started: $(printf '%s' "$started" | tr '\n' ',')"
printf '%s' "$started" | while IFS= read -r proc; do
  [ -z "$proc" ] || [ "$proc" = "Finder" ] && continue
  pkill -x "$proc" 2>/dev/null
done
log "done: $out"
