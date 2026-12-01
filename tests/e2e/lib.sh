#!/usr/bin/env bash

fixture=AgentDeskFixture

failure_detail() {
    local command="$1" status="$2" explanation="$3" stdout="$4" stderr="$5" output
    output="$(for file in "$stderr" "$stdout"; do
        [ -f "$file" ] && awk 'NF && ++n <= 3 {print substr($0, 1, 500)}' "$file"
        [ "$stderr" != "$stdout" ] || break
    done | awk 'NF {printf "%s%s", sep, $0; sep=" | "}')"
    printf 'command=%s; exit=%s; %s; output=%s' "$command" "$status" "$explanation" "${output:-<none>}"
}

fallback_failure() {
    local command="$1" status="$2" diagnostic
    diagnostic="$(failure_detail "$command" "$status" 'unexpected exit outside a recorded step' "$3" "$3")"
    printf '%s\t%s\t-\t%s\tok\tfailed\t%s\tFAIL\t%s\n' "$engine" "$scenario" "$command" "$status" "${diagnostic//$'\t'/ }" >> "$results"
    printf 'FAIL %s/%s %s\n' "$engine" "$scenario" "$diagnostic"
}

if [ "${1:-}" = --report-only ]; then return 0; fi

pids="$work/pids.tsv"
bench_windows="$work/bench-windows.tsv"
: > "$pids"
: > "$bench_windows"

new_step() {
    step_number=$((step_number + 1))
    local stem
    stem="$step_dir/$(printf '%02d' "$step_number")"
    step_out="$stem.out"
    step_err="$stem.err"
    step_elapsed="$stem.ms"
    : > "$step_out"
    : > "$step_err"
}

finish_step() {
    local label="$1" expected="$2" actual="$3" status="$4" detail="${5:-}"
    local result=PASS
    case "$actual" in
        'PENDING text_view'|'PENDING text_replies'|'PENDING scroll_in'|'PENDING probe_setup') result="$actual" ;;
    esac
    if [ "$result" = PASS ] && { [ -n "$detail" ] || [ "$expected" != "$actual" ]; }; then
        result=FAIL
    fi
    if [ "$result" = FAIL ]; then
        detail="$(failure_detail "${6:-$label}" "$status" "${detail:-expected $expected; got $actual}" "$step_out" "$step_err")"
    fi
    detail="${detail//$'\n'/ | }"
    [ -z "$detail" ] || printf 'E2E: %s\n' "$detail" >> "$step_err"
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
        "$engine" "$scenario" "$step_number" "${label//$'\t'/ }" "${expected//$'\t'/ }" \
        "${actual//$'\t'/ }" "$status" "$result" "${detail//$'\t'/ }" >> "$results"
    printf '%s %s/%s %02d %s (%s)\n' "$result" "$engine" "$scenario" "$step_number" "$label" "${detail:-$actual}"
}

feature_gap() {
    case "$1" in
        text_view) echo 'text view rendering missing: binary printed a JSON envelope' ;;
        text_replies) echo 'text receipt or error rendering missing: see engine probe files' ;;
        scroll_in) echo 'scroll ... in "<label>" refused by the parser' ;;
    esac
}

pending() {
    local feature="$1" label="$2" reason
    if [ -n "${fixture_pending:-}" ] || [ "${!feature:-}" = probe_setup ]; then
        finish_step "$label" ok 'PENDING probe_setup' - "$probe_setup_reason"
    else
        reason="$(feature_gap "$feature")"
        finish_step "$label" ok "PENDING $feature" - "$reason"
    fi
}

probe() {
    local feature="$1" status actual availability=available
    shift
    new_step
    bash "$here/guard-command.sh" "$@" > "$step_out" 2> "$step_err"
    status=$?
    actual="$("$e2e_python" "$here/view_tool.py" status text "$step_out" "$step_err" "$status")"
    if [ "$feature" = text_view ]; then
        case "$actual:$status" in
            json-in-text:0) availability=missing ;;
            ok:0)
                "$e2e_python" "$here/view_tool.py" view "$step_out" "$fixture" >> "$step_err" 2>&1 ||
                    availability=inconclusive
                ;;
            *) availability=inconclusive ;;
        esac
    elif [ "$feature" = text_replies ]; then
        local error_out="${step_out%.out}.error.out" error_err="${step_err%.err}.error.err" error_status error_actual
        bash "$here/guard-command.sh" click button 'No Such Probe Button 7f3a' --app "$fixture" > "$error_out" 2> "$error_err"
        error_status=$?
        error_actual="$("$e2e_python" "$here/view_tool.py" status text "$error_out" "$error_err" "$error_status")"
        case "$actual:$status" in
            json-in-text:0) availability=missing ;;
            ok:0)
                "$e2e_python" "$here/view_tool.py" action "$step_out" check >> "$step_err" 2>&1 ||
                    availability=inconclusive
                ;;
            *) availability=inconclusive ;;
        esac
        case "$error_actual:$error_status" in
            locate_not_found:1) ;;
            json-in-text:1) [ "$availability" = inconclusive ] || availability=missing ;;
            *) availability=inconclusive ;;
        esac
    elif [ "$status" -eq 2 ] && [ "$actual" = usage ]; then
        availability=missing
    elif [ "$status" -ne 0 ] && [ "$status" -ne 1 ]; then
        availability=inconclusive
    fi
    printf '%s\n' "$availability" > "$work/$feature"
    if [ "$availability" = inconclusive ]; then
        finish_step "probe $feature" conclusive "$actual" "$status" "inconclusive $feature probe" "deskref $*"
    else
        printf '%s\t%s\t%s\t%s\tconclusive\t%s\t%s\tPROBE\t%s\n' \
            "$engine" "$scenario" "$step_number" "$*" "$availability" "$status" "$feature" >> "$results"
    fi
}

cli_step() {
    local mode="$1" expected="$2"
    shift 2
    local label="${STEP_LABEL:-${*:-<no arguments>}}" status actual detail="" expected_status=1 feature=text_replies
    local labelled_scroll=0
    if [ "${1:-}" = scroll ] && [ "${3:-}" = in ]; then labelled_scroll=1; fi
    [ "$expected" != ok ] || expected_status=0
    [ "$expected" != usage ] || expected_status=2
    new_step
    reply_out="$step_out" reply_err="$step_err" reply_elapsed="$step_elapsed"
    if [ -n "${fixture_pending:-}" ]; then
        pending probe_setup "$label"
        return
    fi
    case "${1:-}" in open|snap|find|read) [ "$expected" != ok ] || feature=text_view ;; esac
    if [ "$mode" = json ]; then set -- --json "$@"; fi
    if [ "${STEP_STDIN:-0}" = 1 ]; then
        local input="${step_out%.out}.in"
        if cp /dev/stdin "$input" 2> "$step_err"; then
            :
        else
            finish_step "$label" "$expected" 'stdin not captured' "$?" 'could not preserve do input' 'cp /dev/stdin'
            return
        fi
        DESKREF_E2E_ELAPSED="$step_elapsed" bash "$here/guard-command.sh" "$@" < "$input" > "$step_out" 2> "$step_err"
        status=$?
    else
        DESKREF_E2E_ELAPSED="$step_elapsed" bash "$here/guard-command.sh" "$@" < /dev/null > "$step_out" 2> "$step_err"
        status=$?
    fi
    actual="$("$e2e_python" "$here/view_tool.py" status "$mode" "$step_out" "$step_err" "$status")"
    if [ "$actual" = json-in-text ] && [ "${!feature:-inconclusive}" = missing ]; then
        pending "$feature" "$label"
        return
    fi
    if [ "$actual" = usage ] && [ "${scroll_in:-inconclusive}" = missing ] && [ "$labelled_scroll" -eq 1 ]; then
        pending scroll_in "$label"
        return
    fi
    if [ -z "$detail" ] && { [ "$actual" != "$expected" ] || [ "$status" -ne "$expected_status" ]; }; then
        detail="expected $expected (exit $expected_status); got ${actual:-no reply} (exit $status)"
    fi
    if [ -z "$detail" ] && [ -n "${STEP_RECEIPT:-}" ]; then
        if [ "$mode" = json ]; then
            "$e2e_python" "$here/view_tool.py" json-delivery "$step_out" >> "$step_err" 2>&1 ||
                detail='missing or non-successful JSON delivery'
        else
            "$e2e_python" "$here/view_tool.py" action "$step_out" "$STEP_RECEIPT" >> "$step_err" 2>&1 ||
                detail="missing text receipt: ok $STEP_RECEIPT"
        fi
    fi
    finish_step "$label" "$expected" "${actual:-no reply}" "$status" "$detail" "deskref ${STEP_LABEL:-$*}"
}

step() { cli_step text "$@"; }
step_json() { cli_step json "$@"; }
step_do() { STEP_STDIN=1 STEP_LABEL="do --app $2 (stdin)" cli_step text "$1" 'do' --app "$2"; }
step_do_json() { STEP_STDIN=1 STEP_LABEL="do --app $2 (stdin)" cli_step json "$1" 'do' --app "$2"; }

text_step() {
    local feature="$1"
    shift
    if [ "${!feature:-inconclusive}" = missing ] || [ "${!feature:-}" = probe_setup ]; then
        new_step
        reply_out="$step_out" reply_err="$step_err" reply_elapsed="$step_elapsed"
        pending "$feature" "text: ${STEP_LABEL:-${*:2}}"
    else
        step "$@"
    fi
}

feature_check() {
    local feature="$1" label="$2"
    shift 2
    if [ "${!feature:-inconclusive}" = missing ] || [ "${!feature:-}" = probe_setup ]; then
        new_step
        pending "$feature" "$label"
    else
        check "$label" "$@"
    fi
}

effect() {
    local receipt="$1"
    shift
    if [ "$text_replies" = missing ] || [ "$text_replies" = probe_setup ]; then
        STEP_RECEIPT="$receipt" step_json ok "$@"
        effect_out="$reply_out"
        effect_mode=json
        text_step text_replies ok "$@"
    else
        STEP_RECEIPT="$receipt" step ok "$@"
        effect_out="$reply_out"
        effect_mode=text
    fi
}

refusal() {
    local code="$1" before
    shift
    before="$(fixture_value refusalState)"
    step_json "$code" "$@"
    oracle_fixture refusalState "$before"
    text_step text_replies "$code" "$@"
    oracle_fixture refusalState "$before"
    text_line text_replies "^error $code: " "$reply_out" "$reply_err"
}

modal_change() {
    local change="$1" kind="$2" title="$3"
    if [ "$effect_mode" = json ]; then
        json_check has "$effect_out" data.outcome.changes.records type "\"$change\""
    fi
    if [ "$change" = window_opened ]; then
        text_line text_replies "^opened $kind \"$title\":" "$effect_out"
        text_line text_replies '\[e[0-9]+ button OK\]' "$effect_out"
    else
        text_line text_replies "^closed $kind \"$title\"" "$effect_out"
    fi
}

text_reply_view() {
    local file="$1"
    shift
    feature_check text_replies "current view attached to the error" "$e2e_python" "$here/view_tool.py" view "$file" "$@"
}

elapsed_at_most() {
    local ms
    read -r ms < "$1" || return 1
    printf '%s ms (limit %s ms)\n' "$ms" "$2"
    [ "$ms" -le "$2" ]
}

text_line() {
    local feature="$1" pattern="$2"
    shift 2
    feature_check "$feature" "text line $pattern" grep -En -- "$pattern" "$@"
}

scroll_text_line() {
    if [ "$text_replies" = missing ]; then
        text_line text_replies "$@"
    else
        text_line scroll_in "$@"
    fi
}

text_view_check() {
    local command="$1"
    shift
    feature_check text_view "text $command" "$e2e_python" "$here/view_tool.py" "$command" "$@"
}

json_check() {
    local command="$1"
    shift
    check "JSON $command" "$e2e_python" "$here/view_tool.py" "json-$command" "$@"
}
json_ref() {
    if [ -n "${fixture_pending:-}" ]; then printf 'e0\n'; return; fi
    "$e2e_python" "$here/view_tool.py" json-ref "$1" "$2" || printf 'e0\n'
}

check() {
    local label="$1" status
    shift
    new_step
    if [ -n "${fixture_pending:-}" ]; then
        check_status=0
        pending probe_setup "$label"
        return
    fi
    "$@" > "$step_out" 2> "$step_err"
    status=$?
    check_status="$status"
    if [ "$status" -eq 0 ]; then
        finish_step "$label" ok ok "$status"
    else
        finish_step "$label" ok failed "$status" "check failed: $label" "$*"
    fi
}

expect_line() { check "line $2 in ${1##*/}" grep -En -- "$2" "$1"; }
_no_line() {
    local status
    grep -En -- "$2" "$1"
    status=$?
    [ "$status" -eq 1 ]
}
expect_no_line() { check "no line $2 in ${1##*/}" _no_line "$1" "$2"; }
_absent() {
    local text="$1" first="$2" last="$3" number stem file status
    for ((number=first; number<=last; number++)); do
        stem="$step_dir/$(printf '%02d' "$number")"
        for file in "$stem.out" "$stem.err"; do
            grep -qF -- "$text" "$file"
            status=$?
            if [ "$status" -ne 1 ]; then
                printf 'literal search failed or found a leak in %s\n' "$file" >&2
                return 1
            fi
        done
    done
}
expect_absent() { check "literal absent from step files $2..$step_number" _absent "$1" "$2" "$step_number"; }
view() { local command="$1"; shift; check "view $command" "$e2e_python" "$here/view_tool.py" "$command" "$@"; }
ref_of() { "$e2e_python" "$here/view_tool.py" ref "$1" "$2" "${3:-}" || printf 'e0\n'; }
oracle_fixture() {
    check "fixture $1 = $2" "$e2e_python" "$here/oracle/fixture_state.py" fixture "$DESKREF_E2E_STATE" "$1" "$2"
}
fixture_value() {
    if [ -n "${fixture_pending:-}" ]; then printf 'null\n' > "${2:-/dev/stdout}"; return; fi
    "$e2e_python" "$here/oracle/fixture_state.py" fixture "$DESKREF_E2E_STATE" "$1" > "${2:-/dev/stdout}"
}
oracle_ax() {
    local label="AX $1 $2 = $3"
    case "$3" in @any-lower:*) label="AX $1 $2: at least one offset lower than ${3#@any-lower:}" ;; esac
    check "$label" "$e2e_python" "$here/oracle/fixture_state.py" ax "$ax_bin" "$@"
}
ax_value() {
    if [ -n "${fixture_pending:-}" ]; then printf 'null\n'; return; fi
    "$e2e_python" "$here/oracle/fixture_state.py" ax "$ax_bin" "$@"
}

ax_command() {
    "$e2e_python" "$here/oracle/fixture_state.py" ax-command "$ax_bin" "$@"
}

launch_fixture() {
    local pid running_status=0 start=$SECONDS
    ax_command running com.agentdesktop.fixture > "$work/fixture-running.out" 2> "$work/fixture-running.err" || running_status=$?
    if [ "$running_status" -eq 0 ]; then
        echo "fixture launch: waited 0s (limit ${DESKREF_E2E_AX_TIMEOUT}s); refusing to drive a pre-existing AgentDeskFixture process" >&2
        return 1
    elif [ "$running_status" -ne 1 ]; then
        echo "fixture launch: waited $((SECONDS - start))s (limit ${DESKREF_E2E_AX_TIMEOUT}s); ax-oracle running failed (exit $running_status)" >&2
        cat "$work/fixture-running.out" "$work/fixture-running.err" >&2
        return "$running_status"
    fi
    if [ ! -x "$fixture_bin" ]; then
        echo "fixture launch: waited 0s (limit ${DESKREF_E2E_AX_TIMEOUT}s); not executable: $fixture_bin" >&2
        return 1
    fi
    "$fixture_bin" >> "$work/fixture.log" 2>&1 < /dev/null &
    pid=$!
    printf '%s\t%s\n' "$pid" "$fixture_bin" >> "$pids"
    "$e2e_python" "$here/oracle/fixture_state.py" ax-pid "$ax_bin" com.agentdesktop.fixture "$pid" &&
        ax_value com.agentdesktop.fixture windowTitle '"AgentDesk Fixture"' 'AgentDesk Fixture' || return "$?"
    if [ "${1:-}" = --check-responsiveness ]; then
        "$e2e_python" "$here/oracle/fixture_state.py" ax-responsive "$ax_bin" com.agentdesktop.fixture 'AgentDesk Fixture' || return "$?"
    fi
    "$e2e_python" "$here/oracle/fixture_state.py" fixture "$DESKREF_E2E_STATE" ready true
}

fixture_ready() {
    check "start isolated fixture" launch_fixture
    [ "$check_status" -eq 0 ]
}

cleanup() {
    local status=$? app title pid executable live
    while IFS=$'\t' read -r app title; do
        [ -n "$title" ] || continue
        cleanup_check "ax-oracle close $app $title" ax_command close "$app" "$title" || status=1
    done < "$bench_windows"
    while IFS=$'\t' read -r pid executable; do
        case "$pid" in ""|*[!0-9]*) continue ;; esac
        live="$(ps -p "$pid" -o comm= 2>/dev/null)"
        [ "$live" = "$executable" ] || continue
        printf 'cleanup: terminating owned pid %s (%s)\n' "$pid" "$executable"
        cleanup_check "kill -TERM $pid" kill -TERM "$pid" || status=1
        cleanup_check "oracle stopped $pid" "$e2e_python" "$here/oracle/fixture_state.py" stopped - "$pid" || status=1
    done < "$pids"
    exit "$status"
}

cleanup_check() {
    local label="$1" status=0
    shift
    "$@" > "$work/cleanup.out" 2> "$work/cleanup.err" || status=$?
    [ "$status" -ne 0 ] || return 0
    new_step
    cp "$work/cleanup.out" "$step_out"
    cp "$work/cleanup.err" "$step_err"
    finish_step "$label" ok failed "$status" 'cleanup command failed'
    return "$status"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

record_app_pid() {
    local app="$1" pid executable
    pid="$("$e2e_python" "$here/oracle/fixture_state.py" ax-pid "$ax_bin" "$app")" || return 1
    executable="$(ps -p "$pid" -o comm=)" || return 1
    [ -n "$executable" ] && printf '%s\t%s\n' "$pid" "$executable" >> "$pids"
}

textedit_bench() {
    bench_text='Deskref E2E bench document. The suite never writes to or saves it in TextEdit.'
    bench_title="deskref-e2e-$$-$scenario.txt"
    printf '%s' "$bench_text" > "$work/$bench_title"
    local running_status=0
    ax_command running com.apple.TextEdit || running_status=$?
    [ "$running_status" -le 1 ] || return 1
    printf 'com.apple.TextEdit\t%s\n' "$bench_title" >> "$bench_windows"
    open -b com.apple.TextEdit "$work/$bench_title" || return "$?"
    if [ "$running_status" -eq 1 ]; then record_app_pid com.apple.TextEdit || return "$?"; fi
    ax_value com.apple.TextEdit windowTitle "\"$bench_title\"" "$bench_title"
}

calculator_safe() {
    local running_status=0
    ax_command running com.apple.calculator || running_status=$?
    if [ "$running_status" -eq 0 ]; then
        echo "refusing to drive a pre-existing Calculator process"
        return 1
    fi
    [ "$running_status" -eq 1 ] || return 1
    open -b com.apple.calculator || return 1
    ax_value com.apple.calculator windowCount '@positive' &&
        record_app_pid com.apple.calculator
}

finder_bench() {
    local i
    finder_title="deskref-e2e-$$-$scenario-folder"
    mkdir "$work/$finder_title" || return 1
    for ((i=0; i<250; i++)); do
        : > "$work/$finder_title/item-$(printf '%03d' "$i").txt"
    done
    printf 'com.apple.finder\t%s\n' "$finder_title" >> "$bench_windows"
    open -b com.apple.finder "$work/$finder_title" || return 1
    ax_value com.apple.finder windowTitle "\"$finder_title\"" "$finder_title" &&
        ax_value com.apple.finder scrollOffsets @nonempty "$finder_title"
}

record_resident() {
    local pid executable
    pid="$("$e2e_python" "$here/oracle/fixture_state.py" pid-file "$DESKREF_HOME/resident.pid")" || return 1
    case "$pid" in ""|*[!0-9]*) return 1 ;; esac
    executable="$(ps -p "$pid" -o comm=)" || return 1
    case "$executable" in */deskref|*/agent-desktop|*/deskref-macos-helper|*/agent-desktop-macos-helper) ;; *) return 1 ;; esac
    printf '%s\t%s\n' "$pid" "$executable" >> "$pids"
    resident_pid="$pid"
}

resident_start() {
    export DESKREF_ENGINE=resident
    bash "$here/guard-command.sh" open > "$work/resident.out" 2> "$work/resident.err"
    local status=$?
    if [ "$status" -eq 2 ] && grep -Eq '^error usage: .*resident.*not built' "$work/resident.err" "$work/resident.out"; then
        echo "SKIP resident: not built yet"
        return 2
    fi
    check "resident starts and writes its pid" record_resident
    [ "$status" -eq 0 ] && [ "$check_status" -eq 0 ]
}

resident_is_stopped() {
    "$e2e_python" "$here/oracle/fixture_state.py" stopped - "$resident_pid" "$DESKREF_HOME/resident.pid"
}

oracle_resident_stopped() {
    check "resident pidfile is gone and pid $resident_pid is dead" resident_is_stopped
}
