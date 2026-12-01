import re
import shlex
import unittest
from pathlib import Path


HERE = Path(__file__).resolve().parent
ACTION_VERBS = {"click", "fill", "type", "select", "check", "uncheck", "press", "scroll"}


def statements(source):
    heredoc = None
    for number, line in enumerate(source.splitlines(), 1):
        if heredoc:
            if line == heredoc:
                heredoc = None
            continue
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        delimiter = re.search(r"<<'([A-Z_]+)'$", line)
        if delimiter:
            heredoc = delimiter[1]
        yield number, line


def action(line):
    words = shlex.split(line)
    while words and re.match(r"^STEP_\w+=", words[0]):
        words.pop(0)
    if words[0] == "effect":
        return True
    if words[0] in {"step_do", "step_do_json"}:
        return words[1] != "ok"
    if words[0] == "text_step":
        words = ["step", *words[2:]]
    if words[0] in {"step", "step_json", "refusal"} and len(words) > 2:
        return words[2] in ACTION_VERBS or words[2] == "--stop-resident" or (
            words[2] == "open" and len(words) > 3
        )
    return False


class HarnessContract(unittest.TestCase):
    def test_every_default_scenario_exists_and_sources_lib(self):
        runner = (HERE / "run.sh").read_text()
        defaults = re.search(r'local all="([^"]+)"', runner)[1].split()
        paths = sorted((HERE / "scenarios").glob("*.sh"))
        self.assertCountEqual(defaults, [path.stem for path in paths])
        for path in paths:
            with self.subTest(scenario=path.stem):
                self.assertEqual(next(statements(path.read_text()))[1], 'source "$here/lib.sh"')

    def test_scenarios_declare_fixture_dependency(self):
        independent = {"usage", "resident", "textedit_calc_finder"}
        for path in (HERE / "scenarios").glob("*.sh"):
            with self.subTest(scenario=path.stem):
                source = path.read_text()
                dependency = "none" if path.stem in independent else "required"
                if path.stem == "errors":
                    dependency = "mixed"
                    self.assertIn('fixture_pending="${probe_setup_reason:-}"\nfixture_ready', source)
                self.assertEqual(re.findall(r"^# fixture: (.+)$", source, re.MULTILINE), [dependency])
                self.assertEqual("fixture_ready" in source, dependency != "none")

    def test_actions_are_followed_by_an_independent_oracle(self):
        for path in sorted((HERE / "scenarios").glob("*.sh")):
            lines = list(statements(path.read_text()))
            for index, (number, line) in enumerate(lines):
                if not action(line):
                    continue
                with self.subTest(scenario=path.stem, line=number):
                    following = [candidate for _, candidate in lines[index + 1:]]
                    if following and following[0].startswith('if [ "$scroll_in"'):
                        following = following[1:]
                    self.assertTrue(following)
                    self.assertRegex(following[0], r"^oracle_(fixture|ax|resident_stopped)\b")

    def test_scenarios_use_bounded_oracles_and_do_not_manage_files_or_processes(self):
        for path in sorted((HERE / "scenarios").glob("*.sh")):
            for number, line in statements(path.read_text()):
                with self.subTest(scenario=path.stem, line=number):
                    self.assertNotRegex(line, r"(?:^|[;&|]\s*)(?:sleep|kill|killall|pkill|mkdir|rm|mv|cp|touch|tee)\b")
                    unquoted = re.sub(r"'[^']*'|" r'"(?:[^"\\]|\\.)*"', "", line)
                    self.assertNotRegex(unquoted, r"(?:^|\s)(?:>[>]?|[12]>)(?!>)")
                    if line.startswith("fixture_value "):
                        self.assertRegex(line, r'^fixture_value \w+ "\$work/[^/]+"$')

    def test_cleanup_only_terminates_a_ledger_pid(self):
        library = (HERE / "lib.sh").read_text()
        cleanup = library.split("\ncleanup() {\n", 1)[1].split("\n}\n", 1)[0]
        self.assertIn('read -r pid executable', cleanup)
        self.assertIn('done < "$pids"', cleanup)
        self.assertIn('[ "$live" = "$executable" ] || continue', cleanup)
        self.assertIn('kill -TERM "$pid"', cleanup)
        self.assertNotRegex(library, r"\b(?:killall|pkill)\b")


if __name__ == "__main__":
    unittest.main()
