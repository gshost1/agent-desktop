#!/usr/bin/env bash
# fixture: required
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh"

fixture_ready || return 1
step_json ok snap --app "$fixture"
primary="$(json_ref "$reply_out" primary-button)"

effect click click "$primary" --app "$fixture"
oracle_fixture clickCount 1
text_line text_replies '^(~ .*click-1|\+ .*click-1)' "$effect_out"
effect fill fill textbox text-input hello --app "$fixture"
oracle_fixture text '"hello"'
effect type type text-input ' world' --app "$fixture"
oracle_fixture text '"hello world"'
effect type type '!' --app "$fixture"
oracle_fixture text '"hello world!"'
effect select select option-picker Beta --app "$fixture"
oracle_fixture picker '"Beta"'
effect check check toggle-box --app "$fixture"
oracle_fixture toggle true
effect uncheck uncheck toggle-box --app "$fixture"
oracle_fixture toggle false
effect double-click click button double-target --double --pointer --app "$fixture"
oracle_fixture double '"double-clicked"'
effect right-click click button e2e-right --right --pointer --app "$fixture"
oracle_fixture rightCount 1

step_json ok click button 'E2E Choice' nth 2 --app "$fixture"
oracle_fixture secondCount 1
step_json ok click 'E2E Choice' in 'First Fixture Group' --app "$fixture"
oracle_fixture firstCount 1
step_json ok click 'E2E Choice' after 'Second Fixture Group' --app "$fixture"
oracle_fixture secondCount 2
