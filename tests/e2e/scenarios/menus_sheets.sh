#!/usr/bin/env bash
# fixture: required
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh"

fixture_ready || return 1
effect click click menu 'File > Fixture Actions > Mark Fixture' --app "$fixture"
oracle_fixture menuCount 1

step_json menu_path_not_found click menu 'File > Fixture Actions > No Such Item' --app "$fixture"
oracle_fixture menuCount 1
json_check match "$reply_out" error.message 'No Such Item.*Mark Fixture'
text_step text_replies menu_path_not_found click menu 'File > Fixture Actions > No Such Item' --app "$fixture"
oracle_fixture menuCount 1
text_line text_replies '^error menu_path_not_found: .*No Such Item.*Mark Fixture' "$reply_out" "$reply_err"

effect click click open-e2e-sheet --app "$fixture"
oracle_fixture sheet '"E2E Sheet"'
modal_change window_opened sheet 'E2E Sheet'
effect click click button OK --app "$fixture"
oracle_fixture sheetResult '"OK"'
modal_change window_closed sheet 'E2E Sheet'

effect click click open-e2e-alert --app "$fixture"
oracle_fixture alert '"E2E Alert"'
modal_change window_opened alert 'E2E Alert'
effect click click button OK --app "$fixture"
oracle_fixture alertResult '"OK"'
modal_change window_closed alert 'E2E Alert'
