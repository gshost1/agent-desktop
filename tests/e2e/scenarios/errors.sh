#!/usr/bin/env bash
# fixture: mixed
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh"

check 'open a fresh TextEdit bench document for refusal checks' textedit_bench
if [ "$check_status" -eq 0 ]; then
    step_json ref_malformed click e01 --app TextEdit
    oracle_ax com.apple.TextEdit text "\"$bench_text\"" "$bench_title"
    step_json stale_ref click e99999 --app TextEdit
    oracle_ax com.apple.TextEdit text "\"$bench_text\"" "$bench_title"
fi

fixture_pending="${probe_setup_reason:-}"
fixture_ready || return 1
step_json ok snap --app "$fixture"
removable="$(json_ref "$reply_out" removable-row)"
primary="$(json_ref "$reply_out" primary-button)"

refusal stale_ref click e99999 --app "$fixture"
oracle_fixture clickCount 0
effect click click remove-row --app "$fixture"
oracle_fixture removable false
refusal stale_ref click "$removable" --app "$fixture"
oracle_fixture removable false
text_reply_view "$reply_out" "$fixture" primary-button

refusal ref_malformed click e01 --app "$fixture"
oracle_fixture clickCount 0
refusal ref_other_app click "$primary" --app Finder
oracle_fixture clickCount 0
refusal locate_not_found click button 'No Such Button 7f3a' --app "$fixture"
oracle_fixture clickCount 0
step_json locate_ambiguous click twin-control --app "$fixture"
oracle_fixture twin '"idle"'
json_check length "$reply_out" error.details.candidates 2
text_step text_replies locate_ambiguous click twin-control --app "$fixture"
oracle_fixture twin '"idle"'
text_line text_replies '^error locate_ambiguous: 2 controls match "twin-control": \[e[0-9]+ button twin-control\], \[e[0-9]+ button twin-control\]' "$reply_out"
refusal window_not_found open "$fixture" --window 999
oracle_ax com.agentdesktop.fixture windowCount 1
refusal usage click
oracle_fixture clickCount 0

step_do_json policy_denied "$fixture" <<'STEPS'
hover "primary-button"
STEPS
oracle_fixture clickCount 0
json_check field "$reply_out" error.details.cause.needs '"pointer"'
if [ "$text_replies" = missing ]; then
    new_step
    pending text_replies 'text pointer-policy refusal and hint'
else
    step_do policy_denied "$fixture" <<'STEPS'
hover "primary-button"
STEPS
    oracle_fixture clickCount 0
    text_line text_replies '^error policy_denied: hover moves the real pointer' "$reply_out" "$reply_err"
    text_line text_replies '^hint: add --pointer to let this command move it' "$reply_out" "$reply_err"
fi
