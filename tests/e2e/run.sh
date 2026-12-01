#!/usr/bin/env bash
set -uo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
[ "$(uname -s)" = Darwin ] || { echo "macOS is required for deskref E2E" >&2; exit 2; }

# shellcheck source=tests/e2e/python.sh
source "$here/python.sh"
require_e2e_python || exit 2
if [ "${DESKREF_E2E_EXCLUSIVE:-0}" = 1 ]; then
    if [ -z "${AGENT_DESKTOP_INTERACTION_LEASE_FD:-}" ]; then
        exec "$e2e_python" "$here/interaction_lock.py" run /bin/bash "$here/run.sh" "$@"
    fi
    "$e2e_python" "$here/interaction_lock.py" verify "$AGENT_DESKTOP_INTERACTION_LEASE_FD" || exit 2
fi

umask 077
DESKREF_E2E_OUT="${DESKREF_E2E_OUT:-${TMPDIR:-/tmp}/deskref-e2e-$(date +%Y%m%d-%H%M%S)-$$}"
if [ -L "$DESKREF_E2E_OUT" ] || { [ -d "$DESKREF_E2E_OUT" ] && [ -n "$(ls -A "$DESKREF_E2E_OUT")" ]; }; then
    echo "refusing to use a symlink or nonempty output directory: $DESKREF_E2E_OUT" >&2
    exit 2
fi
mkdir -p "$DESKREF_E2E_OUT" || exit 2
DESKREF_E2E_OUT="$(cd "$DESKREF_E2E_OUT" && pwd -P)"
export DESKREF_E2E_OUT
export PYTHONDONTWRITEBYTECODE=1
unset DESKREF_POINTER DESKREF_RESIDENT
# shellcheck source=tests/e2e/lib.sh
source "$here/lib.sh" --report-only
out="$DESKREF_E2E_OUT"
log="$out/run.log"
results="$out/results.tsv"
printf 'engine\tscenario\tstep\tcommand\texpected\tactual\texit\tresult\tdiagnostic\n' > "$results"

archive() {
    tar -czf "$out.tar.gz" -C "$(dirname "$out")" "$(basename "$out")" &&
        printf 'Archived: %s.tar.gz\n' "$out" >&2
}

summary() {
    awk -F '\t' -v engine="${1:-}" '
        NR > 1 && (engine == "" || $1 == engine) {
            if ($8 == "PASS") passed++
            if ($8 == "FAIL") failed++
            if ($8 == "PENDING text_view") { pending++; view = 1 }
            if ($8 == "PENDING text_replies") { pending++; replies = 1 }
            if ($8 == "PENDING scroll_in") { pending++; scroll = 1 }
            if ($8 == "PENDING probe_setup") { pending++; setup = 1 }
        }
        END {
            if (view) features = "text_view"
            if (replies) features = features (features ? ", " : "") "text_replies"
                if (scroll) features = features (features ? ", " : "") "scroll_in"
                if (setup) features = features (features ? ", " : "") "probe_setup"
            printf "%d passed, %d failed, %d pending (%s)\n", passed, failed, pending, features
        }' "$results"
}

set_scope() {
    export DESKREF_HOME="$work/home" DESKREF_SESSION="$1" DESKREF_E2E_STATE="$work/fixture.json"
}

probe_engine() (
    local scenario=probes step_number=0 work="$base/probes" step_dir="$out/steps/$engine/probes"
    mkdir -p "$work" "$step_dir" || exit 2
    set_scope probe
    # shellcheck source=tests/e2e/lib.sh
    source "$here/lib.sh"
    if DESKREF_E2E_AX_LOG="$step_dir/setup.ax.jsonl" launch_fixture --check-responsiveness > "$work/setup.out" 2> "$work/setup.err"; then
        cat "$work/setup.out"
        probe text_view snap --app "$fixture"
        probe text_replies check toggle-box --app "$fixture"
    else
        local setup_status=$? reason
        read -r reason < "$work/setup.err"
        cat "$work/setup.err"
        printf '%s\n' "$reason" > "$work/setup-failure"
        printf '%s\n' probe_setup > "$work/text_view"
        printf '%s\n' probe_setup > "$work/text_replies"
        new_step
        cp "$work/setup.out" "$step_out"
        cp "$work/setup.err" "$step_err"
        finish_step 'probe setup' ok failed "$setup_status" "$reason" 'launch_fixture --check-responsiveness'
    fi
    probe scroll_in scroll down in X --app 'No Such Probe App 7f3a'
)

build_offline() {
    local toolchain
    local -a cargo_command=(cargo)
    if command -v rustup >/dev/null 2>&1; then
        toolchain="${RUSTUP_TOOLCHAIN:-$(sed -nE 's/^channel[[:space:]]*=[[:space:]]*"([^"]+)".*/\1/p' "$repo/rust-toolchain.toml")}"
        [ -n "$toolchain" ] || { echo 'Could not read the pinned Rust toolchain'; return 1; }
        cargo_command=(rustup run "$toolchain" cargo)
    fi
    "${cargo_command[@]}" build --locked --offline --release -p agent-desktop &&
        "${cargo_command[@]}" build --locked --offline --release -p agent-desktop-macos --bin agent-desktop-macos-helper
}

run_suite() {
    cd "$repo" || return 2
    export DESKREF_E2E_BIN="${DESKREF_E2E_BIN:-$repo/target/release/agent-desktop}"
    case "$DESKREF_E2E_BIN" in /*) ;; *) DESKREF_E2E_BIN="$repo/$DESKREF_E2E_BIN" ;; esac
    export AGENT_DESKTOP_E2E_PYTHON="$e2e_python"
    export DESKREF_E2E_AX_TIMEOUT="${DESKREF_E2E_AX_TIMEOUT:-20}"
    local all="usage open snap act keys scroll_find_read menus_sheets wait do errors refs secure background textedit_calc_finder resident"
    local -a selected engines
    read -r -a selected <<< "${SCENARIOS:-$all}"
    read -r -a engines <<< "${ENGINES:-legacy}"
    local engine_names
    engine_names="$(printf '%s' "${engines[*]:-<none>}")"
    local repo_fixture_build="$repo/tests/fixture-app/build"
    local fixture_dir="$repo_fixture_build"
    local build_status=0 version=unavailable version_status=1
    if [ "${DESKREF_E2E_SKIP_BUILD:-0}" = 1 ]; then
        fixture_dir="${DESKREF_E2E_FIXTURE_DIR:-$repo_fixture_build}"
    else
        build_offline > "$out/cargo-build.log" 2>&1 || build_status=$?
    fi
    if [ "$build_status" -eq 0 ] && [ -x "$DESKREF_E2E_BIN" ]; then
        if version="$(bash "$here/guard-command.sh" --version 2> "$out/version.err")" && [ -n "$version" ]; then
            version_status=0
        else
            version=unavailable
        fi
    fi
    printf 'deskref E2E: binary=%s | version=%s | engines=%s | probes=reported per engine below\n' \
        "${DESKREF_E2E_BIN//$'\n'/ }" "${version//$'\n'/ }" "$engine_names"
    if [ -f "$out/cargo-build.log" ]; then
        cat "$out/cargo-build.log"
    fi
    if [ "$build_status" -ne 0 ]; then
        echo 'Offline Cargo build failed. Install the pinned Rust toolchain and cache or vendor the locked dependencies before running, or supply prebuilt artifacts with DESKREF_E2E_SKIP_BUILD=1.'
        return 2
    fi
    [ -x "$DESKREF_E2E_BIN" ] || { echo "not executable: $DESKREF_E2E_BIN"; return 2; }
    [ "$version_status" -eq 0 ] || { echo "could not read binary version: see $out/version.err"; return 2; }
    if [ "${DESKREF_E2E_SKIP_BUILD:-0}" != 1 ]; then
        bash "$repo/tests/fixture-app/build.sh" "$fixture_dir" || return 2
    fi
    fixture_bundle="$fixture_dir/AgentDeskFixture.app"
    fixture_bin="$fixture_bundle/Contents/MacOS/AgentDeskFixture"
    ax_bin="$out/ax-oracle"
    "$e2e_python" "$here/oracle/fixture_state.py" validate-timeout || return 2
    swiftc -O -framework AppKit -framework ApplicationServices "$here/oracle/ax_oracle.swift" -o "$ax_bin" || return 2
    "$e2e_python" "$here/oracle/fixture_state.py" ax-command "$ax_bin" trusted || return 2

    if [ "${#selected[@]}" -eq 0 ] || [ "${#engines[@]}" -eq 0 ]; then
        echo 'empty ENGINES or SCENARIOS selection'
        return 2
    fi
    local scenario engine
    for scenario in "${selected[@]}"; do
        case " $all " in *" $scenario "*) ;; *) echo "unknown scenario: $scenario"; return 2 ;; esac
    done
    for engine in "${engines[@]}"; do
        case "$engine" in ""|*[!a-zA-Z0-9_-]*) echo "invalid engine name: $engine"; return 2 ;; esac
    done
    for engine in "${engines[@]}"; do
        local base="$out/$engine"
        mkdir "$base" || return 2
        # shellcheck disable=SC2031
        export DESKREF_ENGINE="$engine"
        if [ "$engine" = resident ]; then
            DESKREF_HOME="$base/probe" DESKREF_SESSION=probe \
                bash "$here/guard-command.sh" open > "$base/probe.out" 2> "$base/probe.err"
            local probe_status=$?
            if [ "$probe_status" -eq 2 ] && grep -Eq '^error usage: .*resident.*not built' "$base/probe.err" "$base/probe.out"; then
                printf 'PROBES %s: not run (engine unavailable)\n' "$engine"
                echo "SKIP resident: not built yet"
                printf 'resident: %s\n' "$(summary "$engine")"
                continue
            fi
        fi
        local probe_run_status=0
        probe_engine > "$base/probes.log" 2>&1 || probe_run_status=$?
        if [ "$probe_run_status" -ne 0 ]; then
            if [ ! -s "$base/probes/setup-failure" ]; then
                if ! awk -F '\t' -v e="$engine" '$1 == e && $2 == "probes" && $8 == "FAIL" {found=1} END {exit !found}' "$results"; then
                    scenario=probes fallback_failure probe_engine "$probe_run_status" "$base/probes.log"
                fi
            fi
        fi
        local probe_setup_reason=""
        if [ -s "$base/probes/setup-failure" ]; then
            probe_setup_reason="$(cat "$base/probes/setup-failure")"
        fi
        text_view="$(cat "$base/probes/text_view" 2>/dev/null || echo inconclusive)"
        text_replies="$(cat "$base/probes/text_replies" 2>/dev/null || echo inconclusive)"
        scroll_in="$(cat "$base/probes/scroll_in" 2>/dev/null || echo inconclusive)"
        printf 'PROBES %s: text_view=%s text_replies=%s scroll_in=%s\n' "$engine" "$text_view" "$text_replies" "$scroll_in"
        cat "$base/probes.log"
        for scenario in "${selected[@]}"; do
            local scenario_path="$scenario"
            [ "${#engines[@]}" -eq 1 ] || scenario_path="$engine/$scenario"
            local step_dir="$out/steps/$scenario_path"
            local work="$base/$scenario"
            mkdir -p "$step_dir" "$work" || return 2
            (
                set_scope "e2e-$$-$scenario"
                step_number=0
                if [ -f "$here/scenarios/$scenario.sh" ]; then
                    fixture_pending=""
                    if grep -qx '# fixture: required' "$here/scenarios/$scenario.sh"; then
                        fixture_pending="$probe_setup_reason"
                    fi
                    # shellcheck source=/dev/null
                    source "$here/scenarios/$scenario.sh"
                else
                    # shellcheck source=tests/e2e/lib.sh
                    source "$here/lib.sh"
                    check "scenario not implemented at this checkpoint: $scenario" false
                fi
            ) > "$work/scenario.log" 2>&1
            local scenario_status=$?
            cat "$work/scenario.log"
            if [ "$scenario_status" -ne 0 ] &&
                ! awk -F '\t' -v e="$engine" -v s="$scenario" '$1 == e && $2 == s && $8 == "FAIL" {found=1} END {exit !found}' "$results"; then
                fallback_failure "source scenarios/$scenario.sh" "$scenario_status" "$work/scenario.log"
            fi
        done
        printf '%s: %s\n' "$engine" "$(summary "$engine")"
    done
    ! grep -q $'\tFAIL\t' "$results"
}

run_suite 2>&1 | tee "$log"
status=${PIPESTATUS[0]}
summary | tee -a "$log"
archive || exit 2
exit "$status"
