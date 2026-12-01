#!/usr/bin/env bash
# fixture: required
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh"

fixture_ready || return 1
step_json ok snap --session a1 --app "$fixture"
a1_view="$reply_out"
primary="$(json_ref "$a1_view" primary-button)"
step_json stale_ref click "$primary" --session a2 --app "$fixture"
oracle_fixture clickCount 0
text_step text_replies stale_ref click "$primary" --session a2 --app "$fixture"
oracle_fixture clickCount 0
text_line text_replies "^error stale_ref: .*$primary" "$reply_out" "$reply_err"

step_json ok snap --session a2 --app "$fixture"
a2_view="$reply_out"
other="$(json_ref "$a2_view" primary-button)"
effect click click "$other" --session a2 --app "$fixture"
oracle_fixture clickCount 1
step_json ok snap --session a1 --app "$fixture"
json_check same-ref "$a1_view" "$reply_out" primary-button
effect click click "$primary" --session a1 --app "$fixture"
oracle_fixture clickCount 2
