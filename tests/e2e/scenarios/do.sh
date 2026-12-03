#!/usr/bin/env bash
# fixture: required
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh"

fixture_ready || return 1
step_do_json locate_not_found "$fixture" <<'STEPS'
fill textbox "text-input" "first ran"
click button "No Such Button 7f3a"
click "primary-button"
STEPS
oracle_fixture text '"first ran"'
oracle_fixture clickCount 0
json_check length "$reply_out" error.details.steps 2

step_do_json usage "$fixture" <<'STEPS'
click "primary-button"
click "unterminated
STEPS
oracle_fixture clickCount 0
json_check match "$reply_out" error.message '^line 2:'
if [ "$text_replies" = missing ]; then
    new_step
    pending text_replies 'text do stops at the first refusal'
else
    step_do locate_not_found "$fixture" <<'STEPS'
fill textbox "text-input" "text first ran"
click button "No Such Button 7f3a"
click "primary-button"
STEPS
    oracle_fixture text '"text first ran"'
    oracle_fixture clickCount 0
    text_line text_replies '^error locate_not_found: ' "$reply_out" "$reply_err"
fi

step_do_json ok "$fixture" <<'STEPS'
note "one"
note "two"
note "three"
note "four"
note "five"
note "six"
STEPS
json_check field "$reply_out" data.steps.0.data.receipt '"ok note (1 of 5)"'
json_check field "$reply_out" data.steps.5.data.receipt '"ok note (5 of 5); dropped \"one\""'
json_check field "$reply_out" data.steps.5.data.notes '["two","three","four","five","six"]'
step_json ok snap --app "$fixture"
json_check field "$reply_out" data.notes '["two","three","four","five","six"]'
if [ "$text_replies" = missing ]; then
    new_step
    pending text_replies 'text note receipt and clear'
else
    step_do ok "$fixture" <<'STEPS'
note "text receipt"
note --clear
STEPS
    text_line text_replies '^ok note \(5 of 5\)' "$reply_out"
    text_line text_replies '^ok note \(0 of 5\)' "$reply_out"
fi

step_do_json ok "$fixture" <<'STEPS'
note --clear
STEPS
json_check field "$reply_out" data.steps.0.data.receipt '"ok note (0 of 5)"'
step_json ok snap --app "$fixture"
json_check field "$reply_out" data.notes '[]'
