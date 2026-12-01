import unittest

from view_tool import code, parse_line


class ViewToolTests(unittest.TestCase):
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
