#!/usr/bin/env bash
# fixture: required
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh"

fixture_ready || return 1
step_json ok open
json_check has "$reply_out" data.apps name '"AgentDeskFixture"'
text_step text_view ok open
text_line text_view '^  AgentDeskFixture: window 1 "AgentDesk Fixture"' "$reply_out"

step_json ok open "$fixture"
oracle_ax front frontmost '"com.agentdesktop.fixture"'
json_check field "$reply_out" data.observation.model.app.name '"AgentDeskFixture"'
json_check has "$reply_out" data.observation.model.windows name '"primary-button"'
text_step text_view ok open "$fixture"
oracle_ax front frontmost '"com.agentdesktop.fixture"'
text_view_check view "$reply_out" "$fixture" primary-button text-input

step_json ok open "$fixture" --window 1
oracle_ax com.agentdesktop.fixture windowTitle '"AgentDesk Fixture"'
text_step text_view ok open "$fixture" --window 1
oracle_ax com.agentdesktop.fixture windowTitle '"AgentDesk Fixture"'
text_line text_view '^app "AgentDeskFixture" window "AgentDesk Fixture"' "$reply_out"

step_json app_not_found open 'No Such App 7f3a'
oracle_ax front frontmost '"com.agentdesktop.fixture"'
json_check match "$reply_out" error.message 'running: .*AgentDeskFixture'
text_step text_replies app_not_found open 'No Such App 7f3a'
oracle_ax front frontmost '"com.agentdesktop.fixture"'
text_line text_replies '^error app_not_found: no app named "No Such App 7f3a"; running: .*AgentDeskFixture' "$reply_out" "$reply_err"
