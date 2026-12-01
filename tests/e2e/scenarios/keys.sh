#!/usr/bin/env bash
# fixture: required
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh"

fixture_ready || return 1
effect fill fill textbox text-input keyboard-seed --app "$fixture"
oracle_fixture text '"keyboard-seed"'
effect press press return textbox text-input --app "$fixture"
oracle_fixture submits 1
effect press press cmd+a textbox text-input --app "$fixture"
oracle_fixture focus '"text-input"'
effect type type replacement --app "$fixture"
oracle_fixture text '"replacement"'

effect click click open-e2e-sheet --app "$fixture"
oracle_fixture sheet '"E2E Sheet"'
effect press press escape --app "$fixture"
oracle_fixture sheetResult '"Cancel"'

effect press press shift+ctrl+f11 textbox text-input --app "$fixture"
oracle_fixture text '"replacement"'
oracle_fixture submits 1
