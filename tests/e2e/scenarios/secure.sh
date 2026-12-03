#!/usr/bin/env bash
# fixture: required
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh"

fixture_ready || return 1
oracle_fixture secureLength 0
first=$((step_number + 1))
canary="e2e-masked-canary-$$"
STEP_LABEL='type --pointer textbox secure-input <synthetic canary>' STEP_RECEIPT=type step_json ok type --pointer textbox secure-input "$canary" --app "$fixture"
oracle_fixture secureLength ${#canary}
case "${text_replies:-inconclusive}" in
    missing|probe_setup) secure_expected=${#canary} ;;
    *) secure_expected=$(( ${#canary} * 2 )) ;;
esac
STEP_LABEL='type --pointer textbox secure-input <synthetic canary>' STEP_RECEIPT=type text_step text_replies ok type --pointer textbox secure-input "$canary" --app "$fixture"
oracle_fixture secureLength "$secure_expected"
step_json ok snap --app "$fixture"
json_check has "$reply_out" data.view value '"••••••••"'
text_step text_view ok snap --app "$fixture"
text_line text_view '\[e[0-9]+ textbox secure-input = "••••••••"' "$reply_out"
expect_absent "$canary" "$first"
