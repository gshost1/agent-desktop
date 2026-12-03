"""Poll a direct oracle until its expected observation, preserving diagnostics."""

import json
import math
import os
import re
import subprocess
import sys
import time
from pathlib import Path


AX_CALL_TIMEOUT = 5
FIXTURE_BUNDLE = "com.agentdesktop.fixture"
FIXTURE_EXECUTABLE = ("AgentDeskFixture.app", "Contents", "MacOS", "AgentDeskFixture")


def repo_fixture_path(path, build_dir):
    if not path:
        return False
    try:
        root = build_dir.parent.resolve() / build_dir.name
        if build_dir.is_symlink():
            return False
        parts = Path(path).resolve().relative_to(root).parts
    except (OSError, RuntimeError, ValueError):
        return False
    return parts == FIXTURE_EXECUTABLE or (
        len(parts) == 5 and re.fullmatch(r"\.fixture-previous\.[A-Za-z0-9]+", parts[0])
        and parts[1:] == FIXTURE_EXECUTABLE
    )


def timeout_seconds():
    value = float(os.environ.get("DESKREF_E2E_AX_TIMEOUT", "20"))
    if not math.isfinite(value) or value <= 0:
        raise ValueError("DESKREF_E2E_AX_TIMEOUT must be a finite positive number of seconds")
    return value


def responsiveness_seconds():
    value = float(os.environ.get("DESKREF_E2E_AX_RESPONSIVE_MS", "2000"))
    if not math.isfinite(value) or value <= 0:
        raise ValueError("DESKREF_E2E_AX_RESPONSIVE_MS must be a finite positive number of milliseconds")
    return value / 1000


def record_ax_read(command, stdout, elapsed, status):
    path = os.environ.get("DESKREF_E2E_AX_LOG")
    if not path:
        return
    try:
        payload = json.loads(stdout) if stdout else {}
    except ValueError:
        payload = {}
    with open(path, "a", encoding="utf-8") as log:
        json.dump({"command": command, "elapsedMs": round(elapsed * 1000, 2),
                   "exit": status, "oracle": payload}, log, ensure_ascii=False)
        log.write("\n")



def finite_number(value):
    return isinstance(value, (int, float)) and not isinstance(value, bool) and math.isfinite(value)


def scroll_area_size(entry):
    if not isinstance(entry, dict):
        return 0
    width, height = entry.get("width"), entry.get("height")
    if not finite_number(width) or not finite_number(height) or width <= 0 or height <= 0:
        return 0
    return width * height


def largest_offset_pair(actual, before):
    if not isinstance(actual, list) or not isinstance(before, list):
        return None
    baseline_entries = [entry for entry in before if isinstance(entry, dict)]
    baseline = max(baseline_entries, key=scroll_area_size, default=None)
    if baseline is None or scroll_area_size(baseline) == 0:
        return None
    path = baseline.get("path")
    if not isinstance(path, str) or not path:
        return None
    current = next((entry for entry in actual if isinstance(entry, dict) and entry.get("path") == path), None)
    if current is None:
        return None
    before_offset, after_offset = baseline.get("offset"), current.get("offset")
    if not finite_number(before_offset) or not finite_number(after_offset):
        return None
    return before_offset, after_offset


def largest_offset_matches(actual, expected, direction):
    pair = largest_offset_pair(actual, json.loads(expected))
    if pair is None:
        return False
    before, after = pair
    return after > before if direction == "higher" else after < before

def matches(actual, expected):
    if expected == "@positive":
        return isinstance(actual, (int, float)) and not isinstance(actual, bool) and actual > 0
    if expected == "@any-positive":
        return isinstance(actual, list) and any(matches(value, "@positive") for value in actual)
    if expected == "@nonempty":
        return isinstance(actual, list) and bool(actual)
    if isinstance(expected, str) and expected.startswith("@changed:"):
        return actual != json.loads(expected.removeprefix("@changed:"))
    if isinstance(expected, str) and expected.startswith("@any-lower:"):
        before = json.loads(expected.removeprefix("@any-lower:"))
        return isinstance(actual, list) and len(actual) == len(before) and any(
            new < old for new, old in zip(actual, before)
        )
    for direction in ("higher", "lower"):
        prefix = f"@largest-{direction}:"
        if isinstance(expected, str) and expected.startswith(prefix):
            return largest_offset_matches(actual, expected.removeprefix(prefix), direction)
    return type(actual) is type(expected) and actual == expected


def process_alive(pid):
    if pid <= 0:
        raise ValueError("expected a positive pid")
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        pass
    return True


def print_last_output(stdout, stderr):
    for name, output in (("stdout", stdout), ("stderr", stderr)):
        if isinstance(output, bytes):
            output = output.decode(errors="replace")
        if output:
            print(f"Last oracle {name} (up to 20 lines):", file=sys.stderr)
            print("\n".join(output.splitlines()[-20:]), file=sys.stderr)


def main(args):
    limit = timeout_seconds()
    if args == ["validate-timeout"]:
        responsiveness_seconds()
        return 0
    mode, source, *args = args
    start = time.monotonic()
    if mode == "ax-responsive":
        limit = responsiveness_seconds()
    deadline = start + limit
    last_stdout = last_stderr = ""

    def ax(command):
        nonlocal last_stdout, last_stderr
        call_started = time.monotonic()
        remaining = deadline - call_started
        if mode != "ax-responsive":
            remaining = min(AX_CALL_TIMEOUT, remaining)
        if remaining <= 0:
            raise subprocess.TimeoutExpired(command, limit)
        try:
            result = subprocess.run(
                [source, *command], text=True, capture_output=True, timeout=remaining,
                env={**os.environ, "DESKREF_E2E_AX_TIMEOUT": str(remaining)},
            )
        except subprocess.TimeoutExpired as error:
            last_stdout, last_stderr = error.stdout, error.stderr
            record_ax_read(command, last_stdout, time.monotonic() - call_started, "timeout")
            raise
        last_stdout, last_stderr = result.stdout, result.stderr
        record_ax_read(command, last_stdout, time.monotonic() - call_started, result.returncode)
        return result

    if mode in ("fixture-reap", "fixture-one"):
        build_dir = Path(args[0])
        expected = Path(args[1]).resolve() if mode == "fixture-one" else None
        expected_pid = int(args[2]) if expected is not None else None
        signalled = set()
        detail = "fixture process inventory unavailable"
        while time.monotonic() < deadline:
            try:
                result = ax(["processes", FIXTURE_BUNDLE])
                result.check_returncode()
                processes = json.loads(result.stdout)["processes"]
                goal = "zero fixture processes" if expected_pid is None else f"one fixture pid {expected_pid} at {expected}"
                detail = f"expected {goal}; found {json.dumps(processes)}"
                if mode == "fixture-one":
                    if len(processes) == 1 and processes[0]["pid"] == expected_pid and (
                        processes[0]["path"] and Path(processes[0]["path"]).resolve() == expected
                    ):
                        print(json.dumps(processes[0]))
                        return 0
                elif not processes:
                    return 0
                else:
                    for process in processes:
                        pid, path, launched_at = (process[key] for key in ("pid", "path", "launchedAt"))
                        identity = (pid, path, launched_at)
                        if not repo_fixture_path(path, build_dir) or launched_at is None:
                            continue
                        if identity not in signalled:
                            ax(["terminate", FIXTURE_BUNDLE, *map(str, identity)]).check_returncode()
                            signalled.add(identity)
                    if not any((p["pid"], p["path"], p["launchedAt"]) in signalled for p in processes):
                        detail += "; refusing to terminate processes not identified as this repo's fixture build"
                        break
            except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
                detail = str(error)
            remaining = deadline - time.monotonic()
            if remaining > 0:
                time.sleep(min(0.05, remaining))
        print(f"fixture launch: waited {time.monotonic() - start:.2f}s (limit {limit:g}s); {detail}", file=sys.stderr)
        print_last_output(last_stdout, last_stderr)
        return 1

    if mode == "ax-command" and args[0] == "close":
        while time.monotonic() < deadline:
            try:
                if ax(args).returncode == 0:
                    return 0
            except (OSError, subprocess.TimeoutExpired):
                pass
            remaining = deadline - time.monotonic()
            if remaining > 0:
                time.sleep(min(0.05, remaining))
        print(f"AX close: waited {time.monotonic() - start:.2f}s (limit {limit:g}s); {args[1:]!r}", file=sys.stderr)
        print_last_output(last_stdout, last_stderr)
        return 1

    if mode == "ax-command":
        try:
            result = ax(args)
        except (OSError, subprocess.TimeoutExpired) as error:
            print(f"AX read: waited {time.monotonic() - start:.2f}s (limit {limit:g}s); {error}", file=sys.stderr)
            print_last_output(last_stdout, last_stderr)
            return 2
        sys.stdout.write(result.stdout)
        sys.stderr.write(result.stderr)
        return result.returncode

    if mode == "ax-responsive":
        app, title = args
        try:
            result = ax(["snapshot", app, title, "windowTitle", "focusedRole"])
            result.check_returncode()
            payload = json.loads(result.stdout)
            if payload.get("windowTitle") != title:
                raise ValueError(f"snapshot did not return window {title!r}")
            if "focusedRole" not in payload:
                raise ValueError("snapshot did not report focusedRole")
            elapsed = time.monotonic() - start
            if elapsed > limit:
                raise ValueError("snapshot exceeded responsiveness limit")
        except (OSError, subprocess.SubprocessError, ValueError) as error:
            print(f"AX snapshot responsiveness: waited {time.monotonic() - start:.2f}s "
                  f"(limit {limit:g}s); {error}", file=sys.stderr)
            print_last_output(last_stdout, last_stderr)
            return 1
        print(f"AX snapshot responsiveness: {elapsed:.2f}s (limit {limit:g}s)")
        return 0

    if mode == "fixture":
        key, *args = args
        phase = "state file"

        def observe():
            return Path(source).read_text(encoding="utf-8")

    elif mode == "ax":
        app, key, *args = args
        window = args[1:] if args else []
        command = ["front", key] if app == "front" else ["snapshot", app, window[0] if window else "", key]
        phase = "window appearance" if key in ("windowTitle", "windowCount") else "AX read"

        def observe():
            result = ax(command)
            result.check_returncode()
            return result.stdout

        args = args[:1]
    elif mode == "ax-pid":
        app, *args = args
        key = "pid"
        phase = "AX read"

        def observe():
            result = ax(["pid", app])
            result.check_returncode()
            return json.dumps({"pid": int(result.stdout)})

    elif mode == "pid-file":
        key, phase = "pid", "state file"

        def observe():
            pid = int(Path(source).read_text())
            if not process_alive(pid):
                raise ValueError(f"pid {pid} is not live")
            return json.dumps({"pid": pid})

    elif mode == "stopped":
        pid, *files = args
        key, phase, args = "stopped", "process exit", ["true"]

        def observe():
            return json.dumps({"stopped": not process_alive(int(pid)) and
                               not any(Path(file).exists() for file in files)})

    else:
        raise ValueError(f"unknown oracle {mode!r}")
    expected = args[0] if args else None
    if expected is not None:
        try:
            expected = json.loads(expected)
        except ValueError:
            pass
    detail = "no observation"
    failure_phase = phase
    while time.monotonic() < deadline:
        try:
            data = json.loads(observe())
            if mode == "ax" and "traversalLimit" in data:
                raise ValueError(f"AX traversal reached {data['traversalLimit']}")
            if mode == "fixture" and key == "scrollTotal":
                actual = sum(data[name] for name in ("files1", "files2", "sidebar", "mainScroll", "scroll", "lazyScroll"))
            elif mode == "fixture" and key == "refusalState":
                actual = [data[name] for name in ("clickCount", "twin", "removable", "hover", "menuCount")]
            else:
                actual = data[key]
            if not args or matches(actual, expected):
                print(json.dumps(actual, ensure_ascii=False))
                return 0
            detail = f"expected {expected!r}, got {actual!r}"
            failure_phase = phase
        except subprocess.CalledProcessError as error:
            detail = (error.stderr or "").strip().splitlines()[-1:] or [f"AX oracle exited {error.returncode}"]
            detail = detail[0]
            failure_phase = "AX read"
        except (OSError, ValueError, KeyError, subprocess.TimeoutExpired) as error:
            detail = str(error)
            failure_phase = "AX read" if mode == "ax" else phase
        remaining = deadline - time.monotonic()
        if remaining > 0:
            time.sleep(min(0.05, remaining))
    print(f"{failure_phase}: waited {time.monotonic() - start:.2f}s (limit {limit:g}s); {mode} {key}: {detail}",
          file=sys.stderr)
    print_last_output(last_stdout, last_stderr)
    return 1


if __name__ == "__main__":
    try:
        raise SystemExit(main(sys.argv[1:]))
    except (ValueError, subprocess.TimeoutExpired) as error:
        raise SystemExit(str(error))
