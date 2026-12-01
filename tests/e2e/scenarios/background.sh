#!/usr/bin/env bash
# fixture: required
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh"

fixture_ready || return 1
check 'activate only the TextEdit bench document' textedit_bench
[ "$check_status" -eq 0 ] || return 1
oracle_ax front frontmost '"com.apple.TextEdit"'
pointer="$(ax_value front pointer)"
oracle_ax front pointer "$pointer"

effect click click primary-button --app "$fixture"
oracle_fixture clickCount 1
oracle_ax front frontmost '"com.apple.TextEdit"'
oracle_ax front pointer "$pointer"
effect fill fill textbox text-input background --app "$fixture"
oracle_fixture text '"background"'
oracle_ax front frontmost '"com.apple.TextEdit"'
oracle_ax front pointer "$pointer"
oracle_ax com.apple.TextEdit text "\"$bench_text\"" "$bench_title"
