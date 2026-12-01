#!/usr/bin/env bash

fixture=AgentDeskFixture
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
        'PENDING text_view'|'PENDING text_replies'|'PENDING scroll_in') result="$actual" ;;
    esac
    if [ -n "$detail" ] && [ "$result" = PASS ]; then
        result=FAIL
    fi
    [ -z "$detail" ] || printf 'E2E: %s\n' "$detail" >> "$step_err"
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
        "$engine" "$scenario" "$step_number" "${label//$'\t'/ }" "${expected//$'\t'/ }" \
        "${actual//$'\t'/ }" "$status" "$result" "$detail" >> "$results"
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
    local feature="$1" label="$2"
    finish_step "$label" ok "PENDING $feature" - "$(feature_gap "$feature")"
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
        finish_step "probe $feature" conclusive "$actual" "$status" "inconclusive $feature probe; see this step's .out and .err"
    else
        printf '%s\t%s\t%s\t%s\tconclusive\t%s\t%s\tPROBE\t%s\n' \
            "$engine" "$scenario" "$step_number" "$*" "$availability" "$status" "$feature" >> "$results"
        printf 'PROBE %s %s: %s\n' "$engine" "$feature" "$availability"
    fi
}

cli_step() {
    local mode="$1" expected="$2"
    shift 2
    local label="${STEP_LABEL:-$*}" status actual detail="" expected_status=1 feature=text_replies
    [ "$expected" != ok ] || expected_status=0
    [ "$expected" != usage ] || expected_status=2
    new_step
    case "${1:-}" in open|snap|find|read) [ "$expected" != ok ] || feature=text_view ;; esac
    if [ "$mode" = json ]; then set -- --json "$@"; fi
    DESKREF_E2E_ELAPSED="$step_elapsed" bash "$here/guard-command.sh" "$@" > "$step_out" 2> "$step_err"
    status=$?
    actual="$("$e2e_python" "$here/view_tool.py" status "$mode" "$step_out" "$step_err" "$status")"
    if [ "$actual" = json-in-text ] && [ "${!feature:-inconclusive}" = missing ]; then
        pending "$feature" "$label"
        return
    fi
    if [ "$actual" = usage ] && [ "${scroll_in:-inconclusive}" = missing ] &&
        [ "${1:-}" = scroll ] && [ "${3:-}" = in ]; then
        pending scroll_in "$label"
        return
    fi
    if [ -z "$detail" ] && { [ "$actual" != "$expected" ] || [ "$status" -ne "$expected_status" ]; }; then
        detail="expected $expected (exit $expected_status); got ${actual:-no reply} (exit $status)"
    fi
    finish_step "$label" "$expected" "${actual:-no reply}" "$status" "$detail"
}

step() { cli_step text "$@"; }
step_json() { cli_step json "$@"; }
step_do() { local expected="$1" app="$2"; STEP_LABEL="do --app $app (stdin)" cli_step text "$expected" 'do' --app "$app"; }

check() {
    local label="$1" status
    shift
    new_step
    "$@" > "$step_out" 2> "$step_err"
    status=$?
    if [ "$status" -eq 0 ]; then
        finish_step "$label" ok ok "$status"
    else
        finish_step "$label" ok failed "$status" "$label failed; see this step's .out and .err"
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
    "$e2e_python" "$here/oracle/fixture_state.py" fixture "$DESKREF_E2E_STATE" "$1" > "${2:-/dev/stdout}"
}
oracle_ax() {
    check "AX $1 $2 = $3" "$e2e_python" "$here/oracle/fixture_state.py" ax "$ax_bin" "$@"
}
ax_value() {
    "$e2e_python" "$here/oracle/fixture_state.py" ax "$ax_bin" "$@"
}

launch_fixture_window() {
    if "$ax_bin" running com.agentdesktop.fixture; then
        echo "refusing to drive a pre-existing AgentDeskFixture process"
        return 1
    fi
    "$fixture_bin" >> "$work/fixture.log" 2>&1 < /dev/null &
    printf '%s\t%s\n' "$!" "$fixture_bin" >> "$pids"
    ax_value com.agentdesktop.fixture windowTitle '"AgentDesk Fixture"'
}

launch_fixture() {
    launch_fixture_window &&
        "$e2e_python" "$here/oracle/fixture_state.py" fixture "$DESKREF_E2E_STATE" ready true
}

cleanup() {
    local status=$? app title pid executable live deadline
    while IFS=$'\t' read -r app title; do
        [ -n "$title" ] || continue
        "$ax_bin" close "$app" "$title" || status=1
    done < "$bench_windows"
    while IFS=$'\t' read -r pid executable; do
        case "$pid" in ""|*[!0-9]*) continue ;; esac
        if [ "$executable" = resident ]; then
            live="$(ps -p "$pid" -o command= 2>/dev/null)"
            case "$live" in *deskref*|*agent-desktop*) ;; *) continue ;; esac
        else
            live="$(ps -p "$pid" -o comm= 2>/dev/null)"
            [ "$live" = "$executable" ] || continue
        fi
        printf 'cleanup: terminating owned pid %s (%s)\n' "$pid" "$executable"
        kill -TERM "$pid" 2>/dev/null || status=1
        deadline=$((SECONDS + 4))
        while kill -0 "$pid" 2>/dev/null && [ "$SECONDS" -lt "$deadline" ]; do sleep 0.05; done
        if kill -0 "$pid" 2>/dev/null; then
            echo "cleanup: owned pid $pid did not exit"
            status=1
        fi
    done < "$pids"
    exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

record_app_pid() {
    local app="$1" pid
    pid="$("$ax_bin" pid "$app")" || return 1
    printf '%s\t%s\n' "$pid" "$(ps -p "$pid" -o comm=)" >> "$pids"
}

textedit_bench() {
    bench_text='Deskref E2E bench document. The suite never writes to or saves it in TextEdit.'
    bench_title="deskref-e2e-$$-$scenario.txt"
    printf '%s' "$bench_text" > "$work/$bench_title"
    local already_running=0
    "$ax_bin" running com.apple.TextEdit && already_running=1
    printf 'com.apple.TextEdit\t%s\n' "$bench_title" >> "$bench_windows"
    open -a TextEdit "$work/$bench_title" || return 1
    if [ "$already_running" -eq 0 ]; then record_app_pid com.apple.TextEdit || return 1; fi
    ax_value com.apple.TextEdit windowTitle "\"$bench_title\""
}
