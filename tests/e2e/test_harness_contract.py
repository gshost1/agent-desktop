import csv
import re
import shlex
import subprocess
import tempfile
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

    def test_secure_type_modes_have_independently_observable_lengths(self):
        source = (HERE / "scenarios" / "secure.sh").read_text()
        fixture = (HERE.parent / "fixture-app" / "AgentDeskFixture.swift").read_text()
        self.assertIn('oracle_fixture secureLength 0', source)
        self.assertIn('oracle_fixture secureLength ${#canary}', source)
        self.assertIn('secure_expected=$(( ${#canary} * 2 ))', source)
        self.assertIn('oracle_fixture secureLength "$secure_expected"', source)
        self.assertIn('"secureLength": secureValue.count', fixture)

    def test_ax_oracle_scroll_offsets_identify_the_owning_scroll_area(self):
        source = (HERE / "oracle" / "ax_oracle.swift").read_text()
        self.assertIn('var offsets: [[String: Any]] = []', source)
        self.assertIn('"path": path', source)
        self.assertIn('"offset": value.doubleValue', source)
        self.assertIn('"width"] = Double(size.width)', source)
        self.assertIn('"height"] = Double(size.height)', source)
        self.assertIn('"AXVerticalScrollBar"', source)
        self.assertIn('["AXTable", "AXOutline", "AXList", "AXRow", "AXCollection"]', source)

    def test_scenarios_use_bounded_oracles_and_do_not_manage_files_or_processes(self):
        for path in sorted((HERE / "scenarios").glob("*.sh")):
            for number, line in statements(path.read_text()):
                with self.subTest(scenario=path.stem, line=number):
                    self.assertNotRegex(line, r"(?:^|[;&|]\s*)(?:sleep|kill|killall|pkill|mkdir|rm|mv|cp|touch|tee)\b")
                    unquoted = re.sub(r"'[^']*'|" r'"(?:[^"\\]|\\.)*"', "", line)
                    self.assertNotRegex(unquoted, r"(?:^|\s)(?:>[>]?|[12]>)(?!>)")
                    if line.startswith("fixture_value "):
                        self.assertRegex(line, r'^fixture_value \w+ "\$work/[^/]+"$')
                    oracle = re.search(r"\b(oracle_ax|ax_value)\s+\S+\s+(\w+)", line)
                    if line.startswith("oracle_ax ") or "$(ax_value " in line:
                        self.assertIsNotNone(oracle, "AX calls must name an observation key")

    def test_cleanup_only_terminates_a_ledger_pid(self):
        library = (HERE / "lib.sh").read_text()
        cleanup = library.split("\ncleanup() {\n", 1)[1].split("\n}\n", 1)[0]
        self.assertIn('read -r pid executable', cleanup)
        self.assertIn('done < "$pids"', cleanup)
        self.assertIn('[ "$live" = "$executable" ] || continue', cleanup)
        self.assertIn('kill -TERM "$pid"', cleanup)
        self.assertNotRegex(library, r"\b(?:killall|pkill)\b")

    def test_library_supplies_failure_details_even_when_caller_omits_them(self):
        with tempfile.TemporaryDirectory() as directory:
            work = Path(directory)
            result = subprocess.run(
                ["bash", "-c", """
engine=legacy scenario=background work="$1" step_dir="$1" results="$1/results.tsv" step_number=0
source "$2/lib.sh"
new_step
echo 'oracle did not see the window' > "$step_err"
finish_step 'fixture setup' ok failed 17
cleanup_check 'close bench window' bash -c 'echo "AX close failed" >&2; exit 23' || :
fallback_failure 'source scenarios/background.sh' 2 "$step_err"
""", "bash", directory, str(HERE)],
                check=True, capture_output=True, text=True,
            )
            self.assertEqual(result.stdout.count("FAIL legacy/background"), 3)
            with (work / "results.tsv").open() as file:
                rows = list(csv.reader(file, delimiter="\t"))
            for row, output in zip(rows, ("oracle did not see the window", "AX close failed", "AX close failed"), strict=True):
                self.assertEqual(len(row), 9)
                self.assertEqual(row[7], "FAIL")
                self.assertIn(f"command={row[3]}; exit={row[6]};", row[8])
                self.assertIn(f"output={output}", row[8])


if __name__ == "__main__":
    unittest.main()
