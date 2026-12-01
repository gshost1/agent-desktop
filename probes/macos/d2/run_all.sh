#!/bin/bash
# deskref 2.0 engine probes P1-P5. Run from a shell that has Accessibility (the same one deskref uses).
# Usage: bash probes/macos/d2/run_all.sh [out-dir]    (about 10 minutes; quits only the apps it started)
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

app_path() {
  local dir
  for dir in /Applications /System/Applications /System/Applications/Utilities /System/Library/CoreServices; do
    if [ -d "$dir/$1.app" ]; then echo "$dir/$1.app"; return 0; fi
  done
  return 1
}
info_of() { defaults read "$(app_path "$1")/Contents/Info" "$2" 2>/dev/null || echo "?"; }
proc_of() { info_of "$1" CFBundleExecutable; }
pid_of() { pgrep -nx "$1"; }

started=""
ensure() {
  local app="$1" proc was
  app_path "$app" >/dev/null || return 1
  proc="$(proc_of "$app")"
  was="$(pid_of "$proc")"
  open -a "$app" 2>/dev/null || return 1
  if [ -z "$was" ]; then started="$started$proc
"; fi
  sleep 4
  [ -n "$(pid_of "$proc")" ]
}

APPS="Finder
Safari
TextEdit
Notes
System Settings
Calculator
Activity Monitor
Google Chrome
Slack
Visual Studio Code
Xcode"

log "P1/P3 identity: warm-up read, then two reads 5 s apart per app (idle stability only)"
while IFS= read -r app; do
  if ! ensure "$app"; then log "skip P1 $app (not installed or did not start)"; continue; fi
  pid="$(pid_of "$(proc_of "$app")")"
  log "P1 $app pid=$pid version=$(info_of "$app" CFBundleShortVersionString)"
  { echo "== $app version=$(info_of "$app" CFBundleShortVersionString)"; "$bin/p1_identity" "$pid" 5 </dev/null; } \
    >>"$out/p1.txt" 2>&1
done <<EOF
$APPS
EOF

K="$bin/keys"
log "P4 remote panels: TextEdit Save sheet"
if ensure "TextEdit"; then
  te="$(pid_of TextEdit)"
  "$K" combo cmd+n; sleep 1
  "$K" combo cmd+s; sleep 2
  { echo "== TextEdit save sheet open"; "$bin/p4_pids" "$te";
    echo "panel service pids: $(pgrep -f com.apple.appkit.xpc.openAndSavePanelService | tr '\n' ' ')"; } \
    >>"$out/p4.txt" 2>&1
  "$K" combo esc; sleep 1
fi

log "P2 notification timelines: 6 s each, action at 1.5 s, focused window re-hashed every 50 ms"
p2() {
  local name="$1" app="$2" action="$3" pid extra
  if ! ensure "$app"; then log "skip P2 $name"; return; fi
  pid="$(pid_of "$(proc_of "$app")")"
  extra="$(pgrep -f com.apple.appkit.xpc.openAndSavePanelService | tr '\n' ' ')"
  log "P2 $name pid=$pid"
  # shellcheck disable=SC2086
  { echo "== $name app=$app pid=$pid action=$action"; "$bin/p2_notify" 6 1500 50 "$action" "$pid" $extra; } \
    >"$out/p2-$name.txt" 2>&1
  sleep 1
}
p2 textedit-new-window "TextEdit" "$K combo cmd+n"
p2 textedit-type "TextEdit" "$K type 'hello probe world'"
p2 textedit-save-sheet "TextEdit" "$K combo cmd+s"
"$K" combo esc; sleep 1
p2 textedit-menu "TextEdit" "$K menu \$(pgrep -nx TextEdit) Format; sleep 2; $K combo esc"
p2 finder-new-window "Finder" "$K combo cmd+n"
p2 finder-select-down "Finder" "$K combo down"
p2 safari-new-tab "Safari" "$K combo cmd+t"
p2 settings-search "System Settings" "$K combo cmd+f; $K type display"
p2 calculator-keys "Calculator" "$K type 12+3="
p2 notes-new-note "Notes" "$K combo cmd+n"
p2 activity-idle "Activity Monitor" "-"
p2 chrome-new-tab "Google Chrome" "$K combo cmd+t"
p2 slack-quick-switch "Slack" "$K combo cmd+k; sleep 1; $K combo esc"
p2 vscode-palette "Visual Studio Code" "$K combo cmd+shift+p; sleep 1; $K combo esc"

log "P5 TCC responsible process"
"$bin/p5_trust" >"$out/p5.txt" 2>&1
"$bin/p5_trust" daemon "$out/p5-daemon.txt"
sleep 3
cat "$out/p5-daemon.txt" >>"$out/p5.txt" 2>/dev/null || echo "daemon wrote nothing" >>"$out/p5.txt"

log "quitting apps this run started: $(printf '%s' "$started" | tr '\n' ',')"
printf '%s' "$started" | while IFS= read -r proc; do
  if [ -z "$proc" ] || [ "$proc" = "Finder" ] || [ "$proc" = "?" ]; then continue; fi
  pkill -x "$proc" 2>/dev/null
done
log "done: $out"
