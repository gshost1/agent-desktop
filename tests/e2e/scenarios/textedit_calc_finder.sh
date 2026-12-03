#!/usr/bin/env bash
# fixture: none
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh"

check 'open a fresh TextEdit bench document' textedit_bench
[ "$check_status" -eq 0 ] || return 1
step_json ok open TextEdit
oracle_ax com.apple.TextEdit windowTitle "\"$bench_title\""
step_json ok snap --app TextEdit
json_check field "$reply_out" data.view.app.name '"TextEdit"'
step_json ok read --app TextEdit
json_check match "$reply_out" data.text 'Deskref E2E bench document'
step_json ok find 'bench document' --app TextEdit
json_check match "$reply_out" data.hits.0.text 'bench document'
effect click click menu 'Edit > Select All' --app TextEdit
oracle_ax com.apple.TextEdit selection "\"$bench_text\"" "$bench_title"
effect press press escape --app TextEdit
oracle_ax com.apple.TextEdit sheetOpen false "$bench_title"
oracle_ax com.apple.TextEdit text "\"$bench_text\"" "$bench_title"
step_json ok wait --text 'bench document' --app TextEdit --timeout 5000

check 'start owned Calculator process' calculator_safe
[ "$check_status" -eq 0 ] || return 1
step_json ok open Calculator
oracle_ax com.apple.calculator windowCount '@positive'
effect click click button 7 --app Calculator
oracle_ax com.apple.calculator display '"7"'
effect press press 2 --app Calculator
oracle_ax com.apple.calculator display '"72"'

check 'open the owned Finder bench folder' finder_bench
[ "$check_status" -eq 0 ] || return 1
step_json ok open Finder
oracle_ax com.apple.finder windowTitle "\"$finder_title\""
finder_offsets_before="$(ax_value com.apple.finder scrollOffsets '@nonempty' "$finder_title")" || return 1
effect scroll scroll down --app Finder
oracle_ax com.apple.finder scrollOffsets "@largest-higher:${finder_offsets_before:-[]}" "$finder_title"
finder_offsets_after_down="$(cat "$step_out")"
effect scroll scroll up --app Finder
oracle_ax com.apple.finder scrollOffsets "@largest-lower:${finder_offsets_after_down:-[]}" "$finder_title"
