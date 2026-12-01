#!/usr/bin/env bash
# fixture: required
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh"

fixture_ready || return 1
oracle_fixture sidebar 0
effect scroll scroll down --app "$fixture"
oracle_fixture scrollTotal '@positive'
effect scroll scroll up --app "$fixture"
oracle_fixture scrollTotal 0
effect scroll scroll button files1-row-6 --app "$fixture"
oracle_fixture files1 '@positive'

effect scroll scroll down in Sidebar --app "$fixture"
if [ "$scroll_in" = missing ]; then
    oracle_fixture sidebar 0
else
    oracle_fixture sidebar '@positive'
fi

fixture_value files1 "$work/files1.before"
fixture_value files2 "$work/files2.before"
step_json locate_ambiguous scroll down in Files --app "$fixture"
oracle_fixture files1 "$(cat "$work/files1.before")"
oracle_fixture files2 "$(cat "$work/files2.before")"
text_step text_replies locate_ambiguous scroll down in Files --app "$fixture"
oracle_fixture files1 "$(cat "$work/files1.before")"
oracle_fixture files2 "$(cat "$work/files2.before")"
scroll_text_line '^error locate_ambiguous: 2 blocks are labelled "Files": .+' "$reply_out" "$reply_err"
scroll_text_line '^hint: .+' "$reply_out" "$reply_err"

sidebar_before="$(fixture_value sidebar)"
step_json locate_not_found scroll down in sidebar --app "$fixture"
oracle_fixture sidebar "$sidebar_before"
text_step text_replies locate_not_found scroll down in sidebar --app "$fixture"
oracle_fixture sidebar "$sidebar_before"
scroll_text_line '^error locate_not_found: ' "$reply_out" "$reply_err"

effect scroll scroll down --until files1-row-12 --app "$fixture"
oracle_fixture scrollTotal '@positive'
step_json ok find files1-row-12 --app "$fixture"
json_check has "$reply_out" data.hits text '"files1-row-12"'
step_json ok find files1-row-12 --role button --app "$fixture"
json_check has "$reply_out" data.hits text '"files1-row-12"'
text_step text_view ok find primary-button --role button --app "$fixture"
text_line text_view 'primary-button' "$reply_out"

step_json ok read --app "$fixture"
json_check match "$reply_out" data.text 'fixture-title'
step_json ok read text-input --app "$fixture"
json_check match "$reply_out" data.text 'text-input'
text_step text_view ok read --app "$fixture"
text_line text_view 'fixture-title' "$reply_out"
text_step text_view ok read text-input --app "$fixture"
text_line text_view 'text-input' "$reply_out"
