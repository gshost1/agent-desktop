"""Poll a direct oracle until its expected observation, preserving diagnostics."""

import json
import math
import os
import subprocess
import sys
import time
from pathlib import Path


AX_CALL_TIMEOUT = 5


def timeout_seconds():
    value = float(os.environ.get("DESKREF_E2E_AX_TIMEOUT", "20"))
    if not math.isfinite(value) or value <= 0:
        raise ValueError("DESKREF_E2E_AX_TIMEOUT must be a finite positive number of seconds")
    return value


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
        return 0
    mode, source, *args = args
    start = time.monotonic()
    if mode == "ax-responsive":
        limit = min(2, limit)
    deadline = start + limit
    last_stdout = last_stderr = ""

    def ax(command):
        nonlocal last_stdout, last_stderr
        remaining = min(AX_CALL_TIMEOUT, deadline - time.monotonic())
        if remaining <= 0:
            raise subprocess.TimeoutExpired(command, limit)
        try:
            result = subprocess.run(
                [source, *command], text=True, capture_output=True, timeout=remaining,
                env={**os.environ, "DESKREF_E2E_AX_TIMEOUT": str(remaining)},
            )
        except subprocess.TimeoutExpired as error:
            last_stdout, last_stderr = error.stdout, error.stderr
            raise
        last_stdout, last_stderr = result.stdout, result.stderr
        return result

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
            result = ax(["snapshot", app, title])
            result.check_returncode()
            if json.loads(result.stdout).get("windowTitle") != title:
                raise ValueError(f"snapshot did not return window {title!r}")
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
        command = ["front"] if app == "front" else ["snapshot", app, window[0] if window else "", key]
        phase = "window appearance" if key in ("windowTitle", "windowCount") else "AX read"

        def observe():
            result = ax(command)
            result.check_returncode()
            return result.stdout

        args = args[:1]
    elif mode == "ax-pid":
        app, *args = args
        key = "pid"
        phase = "fixture launch" if app == "com.agentdesktop.fixture" else "AX read"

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
            failure_phase = phase if mode == "ax-pid" else "AX read"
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
