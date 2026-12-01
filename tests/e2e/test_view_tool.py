import io
import json
import unittest
from contextlib import redirect_stdout
from unittest.mock import patch

from view_tool import code, json_command, parse_line


# Excerpt from replaying tests/golden-2.0/views/cut-list.json with
# snap --app Editor --rows 2-3 --from 1 --to 3.
SELECTED_SNAP = r'''{
  "version": "2.0", "ok": true, "command": "snap",
  "text": "app \"Editor\" window \"Fixture\"\nlist \"Files\" 15 items:\n… 1 item before these (15 in all): deskref snap --rows 1-\n- [e1 button Item 2]\n-- 3 lines, 102 chars; cut: 1 item, 2 lines; more: deskref snap --rows 1- | deskref snap --from 4\n",
  "data": {
    "notes": [], "selection": {"from": 1, "root": null, "rows": [2, 3], "to": 3},
    "view": {
      "app": {"name": "Editor", "pid": 42, "started_ms": 1}, "version": 7,
      "windows": [{
        "id": 1, "kind": "window", "on_screen": true, "title": "Fixture",
        "body": {"id": 1, "kind": "group", "items": [{
          "id": 2, "kind": "list", "label": "Files", "type": "block", "items": [
            {"id": 11, "name": "Item 2", "ref": "e1", "role": "button",
             "stable": {"key": "node 11"}, "state": {"visible": true}, "type": "control"},
            {"id": 12, "name": "Item 3", "role": "button",
             "stable": {"key": "node 12"}, "state": {"visible": true}, "type": "control"}
          ]
        }]}
      }]
    }
  }
}'''


class ViewToolTests(unittest.TestCase):
    def test_json_view_reads_selected_snap(self):
        checks = (
            ("field", "data.view.app.name", '"Editor"'),
            ("field", "data.view.windows.0.title", '"Fixture"'),
            ("has", "data.view.windows", "role", '"button"'),
            ("field", "data.selection.rows", "[2,3]"),
            ("match", "text", r"cut: 1 item, 2 lines"),
        )
        with patch("view_tool.read", return_value=SELECTED_SNAP), redirect_stdout(io.StringIO()):
            for command, *args in checks:
                with self.subTest(command=command, path=args[0]):
                    json_command(f"json-{command}", ["snap.json", *args])
            with self.assertRaises(KeyError):
                json_command("json-field", ["snap.json", "data.observation.model.app.name", '"Editor"'])

    def test_json_ref_readers_require_new_shape_and_visible_refs(self):
        old_reply = json.loads(SELECTED_SNAP)
        old_reply["data"]["observation"] = {"model": old_reply["data"].pop("view")}
        replies = {"snap.json": SELECTED_SNAP, "old.json": json.dumps(old_reply)}
        with patch("view_tool.read", side_effect=replies.__getitem__), redirect_stdout(io.StringIO()) as out:
            json_command("json-ref", ["snap.json", "Item 2"])
            json_command("json-same-ref", ["snap.json", "snap.json", "Item 2"])
            self.assertEqual(out.getvalue(), "e1\ne1\n")
            with self.assertRaisesRegex(ValueError, "expected exactly one ref"):
                json_command("json-ref", ["snap.json", "Item 3"])
            with self.assertRaises(KeyError):
                json_command("json-ref", ["old.json", "Item 2"])
            with self.assertRaises(KeyError):
                json_command("json-same-ref", ["snap.json", "old.json", "Item 2"])

    def test_spec_format_2_0_d4_textedit_header(self):
        self.assertEqual(parse_line('app "TextEdit" window "deskref fixture.txt"'),
                         ("header", ("TextEdit", "deskref fixture.txt", 1, 1)))

    def test_spec_format_2_0_d4_sheet_options(self):
        kind, nodes = parse_line('  [e32 select Where = "Documents" options: Desktop | Documents | Downloads]')
        self.assertEqual(kind, "controls")
        self.assertEqual((nodes[0].ref, nodes[0].name, nodes[0].value, nodes[0].options),
                         ("e32", "Where", "Documents", ("Desktop", "Documents", "Downloads")))

    def test_spec_format_2_0_d4_menu_states(self):
        _, nodes = parse_line('  [e40 menuitem Font (collapsed)] [e41 menuitem Bold] [e42 menuitem Show Ruler (checked)]')
        self.assertEqual([node.states for node in nodes], [("collapsed",), (), ("checked",)])

    def test_spec_format_2_0_d7_receipt_and_change(self):
        self.assertEqual(parse_line("ok double-click [e12 row Report.pdf]")[1][0], "double-click")
        self.assertEqual(parse_line('~ title "Untitled" -> "report.txt"')[0], "change")
        self.assertEqual(parse_line("~ [e9 textbox Name (focused)]")[1][1][0].states, ("focused",))

    def test_spec_format_2_0_d7_error_and_hint(self):
        self.assertEqual(parse_line("error policy_denied: hover moves the real pointer")[1][0], "policy_denied")
        self.assertEqual(parse_line("hint: add --pointer to let this command move it")[0], "hint")

    def test_spec_format_2_0_d4_row_cut_forms(self):
        self.assertEqual(parse_line("… 5 more rows below: deskref scroll down e12"), ("cut", (5, "e12")))
        self.assertEqual(parse_line('… 5 more rows below: deskref scroll down in "Files"'),
                         ("cut", (5, 'in "Files"')))

    def test_goldens_replay_usage_double_check_example(self):
        kind, nodes = parse_line('[e9 select Size = "M" options: S | M | L]')
        self.assertEqual((kind, nodes[0].role, nodes[0].options), ("controls", "select", ("S", "M", "L")))

    def test_extended_quoted_control_and_modal_changes(self):
        _, nodes = parse_line(r'[e1 textbox "a (b) \"c\"" = "x] options: y" (focused, disabled)]')
        self.assertEqual((nodes[0].name, nodes[0].value, nodes[0].states),
                         ('a (b) "c"', 'x] options: y', ("focused", "disabled")))
        self.assertEqual(parse_line('opened sheet "Save":')[0], "change")
        self.assertEqual(parse_line('closed sheet "Save"')[0], "change")

    def test_status_never_accepts_json_as_text_even_with_error_line(self):
        envelope = '{"version":"2.0","ok":false,"error":{"code":"stale_ref"}}'
        self.assertEqual(code("text", envelope, "error stale_ref: missing", 1), "json-in-text")
        self.assertEqual(code("json", envelope, "", 1), "stale_ref")
        self.assertEqual(code("text", "", "error usage: bad command", 2), "usage")
        self.assertEqual(code("text", "", "", 0), "no-reply-code")


if __name__ == "__main__":
    unittest.main()
