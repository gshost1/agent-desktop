"""Poll a direct oracle until its expected observation, preserving diagnostics."""

import json
import subprocess
import sys
import time
from pathlib import Path


def matches(actual, expected):
    if expected == "@positive":
        return isinstance(actual, (int, float)) and not isinstance(actual, bool) and actual > 0
    if expected == "@any-positive":
        return isinstance(actual, list) and any(matches(value, "@positive") for value in actual)
    if expected == "@nonempty":
        return isinstance(actual, list) and bool(actual)
    if isinstance(expected, str) and expected.startswith("@changed:"):
        return actual != json.loads(expected.removeprefix("@changed:"))
    return type(actual) is type(expected) and actual == expected


def main(args):
    mode, source, *args = args
    if mode == "fixture":
        key, *args = args

        def observe():
            return Path(source).read_text(encoding="utf-8")

    elif mode == "ax":
        app, key, *args = args
        window = args[1:] if args else []
        command = [source, "front"] if app == "front" else [source, "snapshot", app, *window]

        def observe():
            return subprocess.run(command, check=True, text=True, capture_output=True, timeout=2).stdout

        args = args[:1]
    else:
        raise ValueError(f"unknown oracle {mode!r}")
    expected = args[0] if args else None
    if expected is not None:
        try:
            expected = json.loads(expected)
        except ValueError:
            pass
    deadline = time.monotonic() + 4
    detail = "no observation"
    while True:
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
        except subprocess.CalledProcessError as error:
            detail = error.stderr.strip()
        except (OSError, ValueError, KeyError, subprocess.TimeoutExpired) as error:
            detail = str(error)
        if time.monotonic() >= deadline:
            print(f"{mode} {key}: {detail}", file=sys.stderr)
            return 1
        time.sleep(0.05)


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
