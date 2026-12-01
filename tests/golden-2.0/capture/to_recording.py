"""Turn a capture-mac.sh `deep` snapshot (agent-desktop 1.6 JSON) into a deskref 2.0 replay recording.

Usage: python3 to_recording.py CAPTURE_DIR OUT_DIR [--contract N] [--scrub FROM=TO ...]

Every string in the output passes through the scrub list, longest FROM first: pass the capture machine's user name,
full name and computer name (privacy-check.txt in the capture lists them) so a committed recording names no person or
machine. `/Users/<name>` paths become `/Users/user` as well.

Each `<fixture>.deep.json` becomes `<fixture>.recording.json`: one `observe` call whose result is the
contract's `Observation`, approximating how the engine builds its model (contract §3): nodes 1.6 gave a ref
with a control role become controls (an unnamed one is named from its text, as the engine does), static text
becomes text items, named containers and lists become blocks, and unnamed containers dissolve into their parent.
Stable keys that repeat are marked ambiguous. Node ids are assigned in tree
order. The result is an approximation of what the engine will report, good for renderer goldens and
token measurements, not a statement of what the engine does.
"""

import json
import pathlib
import re
import sys

ROLE_WORDS = {
    "button": "button", "menubutton": "button", "popupbutton": "select", "combobox": "select",
    "link": "link", "textfield": "textbox", "textarea": "textbox", "searchfield": "textbox",
    "securetextfield": "textbox", "checkbox": "checkbox", "switch": "switch", "radiobutton": "radio",
    "radio": "radio", "slider": "slider", "stepper": "stepper", "incrementor": "stepper", "tab": "tab",
    "row": "row", "outlinerow": "row", "treeitem": "row", "cell": "cell", "menuitem": "menuitem", "disclosure": "disclosure",
    "disclosuretriangle": "disclosure",
}
TEXT_ROLES = {"statictext", "text", "label", "heading", "paragraph", "image"}
BLOCK_KINDS = {
    "list": "list", "listbox": "list", "table": "table", "grid": "table", "outline": "outline",
    "tree": "outline", "toolbar": "toolbar", "tablist": "tab_group", "tabgroup": "tab_group",
    "menu": "menu", "menubar": "menu", "webarea": "web_area", "row": "row",
}
SECURE_MASK = "••••••••"
WINDOW_KINDS = {"sheet": "sheet", "dialog": "dialog", "alert": "alert", "popover": "popover", "menu": "menu"}


class Builder:
    def __init__(self, bundle):
        self.next_id = 0
        self.bundle = bundle

    def new_id(self):
        self.next_id += 1
        return self.next_id

    def items(self, node, path):
        role = node.get("role", "")
        name = node.get("name") or ""
        children = node.get("children") or []
        if node.get("ref_id") and (role in ROLE_WORDS or not children):
            return [self.control(node, path)]
        if role in TEXT_ROLES:
            text = name or node.get("value") or ""
            if not text:
                return [i for child in children for i in self.items(child, path)]
            return [{"type": "text", "id": self.new_id(), "text": text}]
        inner_path = path + [name] if name else path
        inner = [i for child in children for i in self.items(child, inner_path)]
        if not name and role not in BLOCK_KINDS:
            return inner
        if not inner and not name:
            return []
        return [self.block(role, name, inner)]

    def block(self, role, name, items):
        kind = BLOCK_KINDS.get(role, "group")
        block = {"type": "block", "id": self.new_id(), "kind": kind}
        if name:
            block["label"] = name
        if items:
            block["items"] = items
        return block

    def control(self, node, path):
        role = ROLE_WORDS.get(node.get("role", ""), "item")
        name = node.get("name") or " ".join(texts(node))[:80].strip()
        states = [s for s in node.get("states") or [] if s != "offscreen"]
        key = "|".join([self.bundle, node.get("role", ""), *path, name])
        control = {
            "type": "control",
            "id": self.new_id(),
            "stable": {"key": key},
            "role": role,
            "name": name,
            "state": {"visible": "offscreen" not in (node.get("states") or [])},
        }
        value = node.get("value")
        secure = "secure" in (node.get("states") or [])
        if value is not None and role not in ("button", "link", "menuitem"):
            control["value"] = SECURE_MASK if secure and value else value
        if states:
            control["state"]["states"] = states
        actions = node.get("available_actions") or []
        if actions:
            control["state"]["actions"] = [a.lower() for a in actions]
        return control


def texts(node):
    found = []
    for child in node.get("children") or []:
        if child.get("role") in TEXT_ROLES:
            text = child.get("name") or child.get("value") or ""
            if text:
                found.append(text)
        found.extend(texts(child))
    return found


def mark_ambiguous(value, counts):
    if isinstance(value, dict):
        stable = value.get("stable")
        if isinstance(stable, dict) and counts.get(stable.get("key"), 0) > 1:
            stable["ambiguous"] = True
        for item in value.values():
            mark_ambiguous(item, counts)
    elif isinstance(value, list):
        for item in value:
            mark_ambiguous(item, counts)


def count_keys(value, counts):
    if isinstance(value, dict):
        stable = value.get("stable")
        if isinstance(stable, dict):
            counts[stable["key"]] = counts.get(stable["key"], 0) + 1
        for item in value.values():
            count_keys(item, counts)
    elif isinstance(value, list):
        for item in value:
            count_keys(item, counts)


def window_model(builder, tree, title_hint):
    window_id = builder.new_id()
    items = [i for child in tree.get("children") or [] for i in builder.items(child, [])]
    body = {"id": builder.new_id(), "kind": "group"}
    if items:
        body["items"] = items
    kind = WINDOW_KINDS.get(tree.get("role", ""), "window")
    return {"id": window_id, "kind": kind, "title": tree.get("name") or title_hint or "", "on_screen": True,
            "body": body}


def recording(deep, contract_version):
    data = deep["data"]
    app_name = data.get("app") if isinstance(data.get("app"), str) else (data.get("app") or {}).get("name", "")
    app = {"pid": 1000, "name": app_name or "", "started_ms": 1_700_000_000_000}
    builder = Builder(app["name"])
    window = window_model(builder, data["tree"], (data.get("window") or {}).get("title"))
    model = {"app": app, "version": 1, "windows": [window]}
    if not data.get("complete", True):
        model["truncated"] = {"nodes_read": data.get("nodes_observed", data.get("ref_count", 0)), "reason": "budget"}
    counts = {}
    count_keys(window, counts)
    mark_ambiguous(window, counts)
    call = {"method": "observe", "app": app, "window": None, "since": None}
    return {"contract_version": contract_version,
            "calls": [{"call": call, "result": "ok", "value": {"model": model}}]}


def scrubbed(value, pairs):
    if isinstance(value, str):
        value = re.sub(r"/Users/[^/\s\"]+", "/Users/user", value)
        for old, new in pairs:
            value = value.replace(old, new)
        return value
    if isinstance(value, list):
        return [scrubbed(item, pairs) for item in value]
    if isinstance(value, dict):
        return {key: scrubbed(item, pairs) for key, item in value.items()}
    return value


def main():
    args = sys.argv[1:]
    capture, out = pathlib.Path(args[0]), pathlib.Path(args[1])
    contract_version, pairs = 19, []
    rest = args[2:]
    while rest:
        flag, value = rest[0], rest[1]
        if flag == "--contract":
            contract_version = int(value)
        elif flag == "--scrub":
            old, new = value.split("=", 1)
            pairs.append((old, new))
        rest = rest[2:]
    pairs.sort(key=lambda pair: -len(pair[0]))
    out.mkdir(parents=True, exist_ok=True)
    for path in sorted((capture / "raw").glob("*.deep.json")):
        deep = json.loads(path.read_text())
        if not deep.get("ok"):
            print(f"skip {path.name}: {deep.get('error', {}).get('code')}")
            continue
        name = path.name.removesuffix(".deep.json")
        target = out / f"{name}.recording.json"
        data = scrubbed(recording(deep, contract_version), pairs)
        target.write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n")
        print(f"wrote {target.name}")


if __name__ == "__main__":
    main()
