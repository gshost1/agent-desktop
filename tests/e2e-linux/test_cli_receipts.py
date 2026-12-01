import importlib.util
import json
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]


class CliReceiptTests(unittest.TestCase):
    def test_capture_receipts_enforce_success_and_refusal_status(self):
        spec = importlib.util.spec_from_file_location("capture_cli", REPO / "scripts/check-linux-capture-cli.py")
        capture = importlib.util.module_from_spec(spec)
        with tempfile.TemporaryDirectory() as directory:
            binary = Path(directory) / "ad"
            spec.loader.exec_module(capture)
            capture.AD = str(binary)
            for ok, status in ((True, 0), (False, 1), (True, 17), (False, 17), (False, 0), (True, 1)):
                with self.subTest(ok=ok, status=status):
                    binary.write_text(f"#!{sys.executable}\nimport sys\nprint({json.dumps({'ok': ok})!r})\nsys.exit({status})\n")
                    binary.chmod(0o700)
                    if status == (0 if ok else 1):
                        self.assertEqual(capture.ad("permissions")["ok"], ok)
                    else:
                        with self.assertRaises(AssertionError):
                            capture.ad("permissions")
