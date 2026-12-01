#!/usr/bin/env bash
# fixture: required
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh"

fixture_ready || return 1
effect click click appear-later --app "$fixture"
oracle_fixture scheduleAppear 1
step_json ok wait --text appeared-text --timeout 5000 --app "$fixture"
oracle_fixture appearedText '"appeared-text"'
json_check field "$reply_out" data.outcome.met true
text_step text_replies ok wait --text appeared-text --app "$fixture"
text_line text_replies '^ok wait ' "$reply_out"

effect click click remove-row --app "$fixture"
oracle_fixture removable false
step_json ok wait --gone removable-row --app "$fixture"
json_check field "$reply_out" data.outcome.met true
text_step text_replies ok wait --gone removable-row --app "$fixture"

effect click click enable-later --app "$fixture"
oracle_fixture scheduleEnable 1
step_json ok wait --ref delayed-button --state enabled --timeout 5000 --app "$fixture"
oracle_fixture delayedEnabled true
text_step text_replies ok wait --ref delayed-button --state enabled --app "$fixture"

effect click click open-e2e-window --app "$fixture"
oracle_fixture window '"E2E Second Window"'
step_json ok wait --window 'E2E Second Window' --app "$fixture"
oracle_ax com.agentdesktop.fixture windowCount 2
text_step text_replies ok wait --window 'E2E Second Window' --app "$fixture"

step_json wait_timeout wait --text 'Never Appears 7f3a' --timeout 750 --app "$fixture"
check '750 ms timeout returns within 1750 ms' elapsed_at_most "$reply_elapsed" 1750
text_step text_replies wait_timeout wait --text 'Never Appears 7f3a' --timeout 750 --app "$fixture"
text_line text_replies '^error wait_timeout: "Never Appears 7f3a" did not appear' "$reply_out" "$reply_err"
