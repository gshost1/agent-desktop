"""Parse the deskref 2.0 text surfaces used by the native acceptance suite."""

import argparse
import json
import re
from dataclasses import dataclass
from pathlib import Path

ROLES = frozenset(
    "button link textbox checkbox switch radio select slider stepper tab row cell menuitem disclosure item".split()
)
QUOTED = r'"(?:[^"\\]|\\.)*"'
TOKEN = rf"(?:{QUOTED}|[^\]\"\\]|\\.)"
CONTROL = re.compile(rf"\[(e[1-9]\d*) ([a-z]+)(?: ({TOKEN}*))?\]")
HEADER = re.compile(rf'^app ({QUOTED}) window ({QUOTED}|\(untitled\))(?: · window (\d+) of (\d+))?$')
CUT = re.compile(rf'^… (\d+) more rows below(?:: deskref scroll down (e[1-9]\d*|in {QUOTED}))?$')
ERROR = re.compile(r"^error ([a-z][a-z0-9_]*): (.*)$")
RECEIPT = re.compile(r"^ok ([a-z][a-z-]*)(?=$|[ :;])")
CHANGE = re.compile(r"^(opened |closed |~ title |~ \[)")


@dataclass(frozen=True)
class Control:
    ref: str
    role: str
    name: str
    value: str | None
    options: tuple[str, ...]
    states: tuple[str, ...]


def unquote(text):
    return json.loads(text) if text.startswith('"') else text


def split_unquoted(text, separator):
    for token in re.finditer(rf'{QUOTED}|\\.|{re.escape(separator)}', text):
        if token.group() == separator:
            return text[:token.start()], text[token.end():]
    return text, None


def parse_control(match):
    ref, role, body = match.groups()
    if role not in ROLES:
        raise ValueError(f"unknown role word {role!r} for {ref}")
    body = body or ""
    body, states = split_unquoted(body, " (")
    if states is not None and not states.endswith(")"):
        raise ValueError(f"malformed state list for {ref}")
    body, options = split_unquoted(body, " options: ")
    name, value = split_unquoted(body, " = ")
    labels = []
    if options is not None:
        while options is not None:
            label, options = split_unquoted(options, " | ")
            labels.append(unquote(label))
    return Control(ref, role, unquote(name), None if value is None else unquote(value),
                   tuple(labels), tuple(states[:-1].split(", ")) if states else ())


def controls(text):
    return [parse_control(match) for line in text.splitlines() if not line.lstrip().startswith("\\")
            for match in CONTROL.finditer(line)]


def parse_line(line):
    line = line.strip()
    if match := HEADER.fullmatch(line):
        app, window, index, count = match.groups()
        return "header", (unquote(app), unquote(window), int(index or 1), int(count or 1))
    if match := ERROR.fullmatch(line):
        return "error", match.groups()
    if line.startswith("hint: "):
        return "hint", line[6:]
    if match := CUT.fullmatch(line):
        return "cut", (int(match[1]), match[2])
    if match := RECEIPT.match(line):
        return "receipt", (match[1], controls(line))
    if CHANGE.match(line):
        return "change", (line, controls(line))
    if nodes := controls(line):
        return "controls", nodes
    return "other", line


def code(mode, stdout, stderr, exit_status):
    try:
        envelope = json.loads(stdout)
    except ValueError:
        envelope = None
    envelope_found = isinstance(envelope, dict) and isinstance(envelope.get("ok"), bool)
    if mode == "json":
        if not envelope_found or envelope.get("version") != "2.0":
            return "invalid-json-envelope"
        if envelope["ok"]:
            return "ok"
        error = envelope.get("error")
        return error.get("code", "missing-error-code") if isinstance(error, dict) else "missing-error-code"
    if envelope_found:
        return "json-in-text"
    for stream in stdout, stderr:
        for line in stream.splitlines():
            if match := ERROR.fullmatch(line):
                return match[1]
    return "ok" if exit_status == 0 and stdout.strip() else "no-reply-code"


def read(path):
    return Path(path).read_text(encoding="utf-8")


def require(condition, detail):
    if not condition:
        raise ValueError(detail)


def objects(value):
    if isinstance(value, dict):
        yield value
        for child in value.values():
            yield from objects(child)
    elif isinstance(value, list):
        for child in value:
            yield from objects(child)


def field(value, path):
    for key in path.split("."):
        value = value[int(key)] if isinstance(value, list) else value[key]
    return value


def json_command(command, args):
    source, *args = args
    envelope = json.loads(read(source))
    if command == "json-field":
        path, expected = args
        actual = field(envelope, path)
        require(actual == json.loads(expected), f"{path}: expected {expected}, got {actual!r}")
        print(json.dumps(actual, ensure_ascii=False))
    elif command == "json-length":
        path, length = args
        actual = field(envelope, path)
        require(isinstance(actual, list) and len(actual) == int(length),
                f"expected {length} entries at {path}, got {actual!r}")
        print(length)
    elif command == "json-match":
        path, pattern = args
        actual = field(envelope, path)
        require(isinstance(actual, str) and re.search(pattern, actual),
                f"{path}: expected {pattern!r}, got {actual!r}")
        print(actual)
    elif command == "json-has":
        path, key, expected = args
        actual = [item[key] for item in objects(field(envelope, path)) if key in item]
        require(json.loads(expected) in actual, f"{path}: no {key} equal to {expected}; got {actual!r}")
        print(expected)
    elif command == "json-ref":
        name, = args
        model = field(envelope, "data.observation.model")
        refs = {item["ref"] for item in objects(model)
                if item.get("type") == "control" and item.get("name") == name and "ref" in item}
        require(len(refs) == 1, f"expected exactly one ref for {name!r}; got {refs}")
        print(next(iter(refs)))
    elif command == "json-delivery":
        delivery = field(envelope, "data.outcome.delivery.type")
        require(delivery in ("delivered", "verified", "not_delivered"), f"non-successful delivery: {delivery!r}")
        print(delivery)
    elif command == "json-same-ref":
        other, name = args
        def refs(reply):
            return {item["ref"] for item in objects(field(reply, "data.observation.model"))
                    if item.get("name") == name and "ref" in item}
        left, right = refs(envelope), refs(json.loads(read(other)))
        require(len(left) == 1 and left == right, f"{name!r}: {left} != {right}")
        print(next(iter(left)))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=("status", "ref", "view", "action", "same-ref", "different-ref",
                        "json-field", "json-length", "json-match", "json-has", "json-ref",
                        "json-delivery", "json-same-ref"))
    parser.add_argument("args", nargs="+")
    options = parser.parse_args()
    command, args = options.command, options.args
    if command.startswith("json-"):
        json_command(command, args)
        return
    if command == "status":
        mode, stdout, stderr, status = args
        print(code(mode, read(stdout), read(stderr), int(status)))
        return
    if command in ("same-ref", "different-ref"):
        left, right, name = args
        refs = [matching_refs(read(path), name) for path in (left, right)]
        require(all(len(found) == 1 for found in refs), f"{name!r} must resolve once in each view; got {refs}")
        require((refs[0] == refs[1]) == (command == "same-ref"), f"{name!r}: {refs}")
        print(refs)
        return
    path, *args = args
    text = read(path)
    if command == "ref":
        name, role = args
        refs = matching_refs(text, name, role)
        require(len(refs) == 1, f"expected exactly one ref for {role} {name!r}; got {refs}")
        print(next(iter(refs)))
    elif command == "view":
        app, *required_names = args
        lines = text.splitlines()
        header = parse_line(lines[0]) if lines else None
        require(header and header[0] == "header" and header[1][0] == app, f"expected view header for {app!r}")
        nodes = controls(text)
        require(nodes, "view contains no controls")
        for name in required_names:
            require(any(node.name == name for node in nodes), f"missing control {name!r}")
        print(f"{header[1]}: {len(nodes)} controls")
    elif command == "action":
        receipt, *change_patterns = args
        records = [parse_line(line) for line in text.splitlines()]
        actual = [data[0] for kind, data in records if kind == "receipt"]
        require(actual[:1] == [receipt], f"expected {receipt!r} receipt, got {actual}")
        for pattern in change_patterns:
            require(re.search(pattern, text, re.MULTILINE), f"missing action output matching {pattern!r}")
        print(f"ok {receipt}")


def matching_refs(text, name, role=""):
    return {node.ref for node in controls(text) if node.name == name and (not role or role == node.role)}


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, TypeError, IndexError, KeyError) as error:
        raise SystemExit(str(error))
