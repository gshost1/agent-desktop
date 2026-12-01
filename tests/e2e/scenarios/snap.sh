#!/usr/bin/env bash
# fixture: required
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh"

fixture_ready || return 1
step_json ok snap --app "$fixture"
j1="$reply_out"
json_check has "$j1" data.observation.model role '"textbox"'
json_check has "$j1" data.observation.model name '"Name \"in quotes\" [e1]"'
json_check has "$j1" data.observation.model value '"line one\nline two"'
json_check has "$j1" data.observation.model states '["disabled"]'
step_json ok snap --app "$fixture"
json_check same-ref "$j1" "$reply_out" primary-button

text_step text_view ok snap --app "$fixture"
s1="$reply_out"
text_view_check view "$s1" "$fixture" primary-button text-input 'Name "in quotes" [e1]'
text_line text_view '\[e[0-9]+ textbox multiline-input = "line one\\nline two"' "$s1"
text_line text_view '\[e[0-9]+ button delayed-button \(disabled\)\]' "$s1"
text_line text_view '\[e[0-9]+ select .+ = "Alpha" options: Alpha \| Beta \| Gamma' "$s1"
text_line text_view '^ *… [0-9]+ more rows below(: deskref scroll down (e[0-9]+|in "(Files|Sidebar)"))?$' "$s1"
text_step text_view ok snap --app "$fixture"
text_view_check same-ref "$s1" "$reply_out" primary-button

step_json ok snap --app "$fixture" --rows 2-3 --from 1 --to 3
json_check field "$reply_out" data.selection.rows '[2,3]'
json_check field "$reply_out" data.selection.to 3
text_step text_view ok snap --app "$fixture" --rows 2-3
text_line text_view 'rows|items' "$reply_out"
text_step text_view ok snap --app "$fixture" --from 1 --to 3
text_line text_view '^-- 3 lines, .*cut: [0-9]+ lines; more: deskref snap --from 4' "$reply_out"

step_json ok snap --root primary-button --app "$fixture"
json_check has "$reply_out" data.observation.model name '"primary-button"'
text_step text_view ok snap --root primary-button --app "$fixture"
text_view_check view "$reply_out" "$fixture" primary-button
feature_check text_view "root excludes the other controls" _no_line "$reply_out" '\[e[0-9]+ textbox text-input'
