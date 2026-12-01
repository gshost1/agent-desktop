#!/usr/bin/env bash
#
# Measures the 2.0 release targets for one built binary.
# usage: scripts/measure-2.0.sh <binary> [--json] [--views DIR]
#
# commands = top-level names in `--help`, excluding `help` and `mcp`
# (the two the command count in AGENTS.md leaves out).
# skills_bytes = stdout bytes of `skills get desktop` plus `skills get platform`.

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export TMPDIR="${TMPDIR:-$HOME/.cache/d2-cut-tmp}"
mkdir -p "$TMPDIR"

binary=""
as_json=0
views_dir=""
while [ "$#" -gt 0 ]; do
    case "$1" in
        --json) as_json=1 ;;
        --views) views_dir="${2:?--views needs a directory}"; shift ;;
        *) binary="$1" ;;
    esac
    shift
done
[ -n "$binary" ] && [ -x "$binary" ] || { echo "usage: $0 <binary> [--json] [--views DIR]" >&2; exit 2; }

size_of() { wc -c < "$1" | tr -d ' '; }

names=()
values=()
add() { names+=("$1"); values+=("$2"); }

add rust_lines "$(cd "$root" && git ls-files -z '*.rs' | xargs -0 cat | wc -l | tr -d ' ')"
add binary_bytes "$(size_of "$binary")"
for helper in "$(dirname "$binary")/deskref-macos-helper" "$(dirname "$binary")/agent-desktop-macos-helper"; do
    if [ -f "$helper" ]; then add helper_bytes "$(size_of "$helper")"; break; fi
done
add noarg_usage_bytes "$("$binary" 2>&1 </dev/null | wc -c | tr -d ' ' || true)"

if "$binary" skills get desktop >/dev/null 2>&1; then
    desktop_bytes="$("$binary" skills get desktop | wc -c | tr -d ' ')"
    platform_bytes="$("$binary" skills get platform | wc -c | tr -d ' ')"
    add skills_bytes "$((desktop_bytes + platform_bytes))"
fi

if mcp_json="$(python3 -I "$root/scripts/measure_mcp.py" "$binary" 2>/dev/null)"; then
    add mcp_tools "$(printf '%s' "$mcp_json" | python3 -I -c 'import json,sys;print(json.load(sys.stdin)["mcp_tools"])')"
    add mcp_tools_list_bytes "$(printf '%s' "$mcp_json" | python3 -I -c 'import json,sys;print(json.load(sys.stdin)["mcp_tools_list_bytes"])')"
fi

add commands "$("$binary" --help | sed -n '/^Commands:/,/^Options:/p' | grep -E '^  [a-z]' | awk '{print $1}' | grep -cvxE 'help|mcp' || true)"

if [ -n "$views_dir" ]; then
    views_json="$(python3 -I "$root/scripts/measure_view_tokens.py" "$views_dir")"
    for key in view_files view_tokens_p50 view_tokens_p90; do
        add "$key" "$(printf '%s' "$views_json" | python3 -I -c 'import json,sys;print(json.load(sys.stdin)[sys.argv[1]])' "$key")"
    done
fi

if [ "$as_json" = 1 ]; then
    out="{"
    i=0
    while [ "$i" -lt "${#names[@]}" ]; do
        [ "$i" -gt 0 ] && out="$out,"
        out="$out\"${names[$i]}\":${values[$i]}"
        i=$((i + 1))
    done
    echo "$out}"
else
    echo "| metric | value |"
    echo "|---|---|"
    i=0
    while [ "$i" -lt "${#names[@]}" ]; do
        echo "| ${names[$i]} | ${values[$i]} |"
        i=$((i + 1))
    done
fi
