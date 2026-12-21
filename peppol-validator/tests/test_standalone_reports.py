import tempfile
import unittest
from pathlib import Path

from standalone_invoices import accepted_files, findings, safe_path


class StandaloneReports(unittest.TestCase):
    def report(self, content=""):
        return ('<schematron-output xmlns="http://purl.oclc.org/dsdl/svrl" phase="#ALL">'
                f'<fired-rule/>{content}</schematron-output>')

    def test_incomplete_or_unexpected_results_are_rejected(self):
        for result in (None, "", "<other/>", self.report().replace("<fired-rule/>", ""),
                       self.report().replace("#ALL", "partial"), self.report("<error/>"),
                       self.report("<successful-report/>"), self.report("<skipped-assert/>"),
                       self.report("<failed-assert/>")):
            with self.subTest(result=result), self.assertRaises(ValueError):
                findings(result)

    def test_valid_results_preserve_severity(self):
        self.assertEqual(findings(self.report()), [])
        for flag in ("warning", "fatal"):
            xml = self.report(f'<failed-assert flag="{flag}" id="R"><text>Reason</text></failed-assert>')
            self.assertEqual(findings(xml), [("R", flag)])

    def test_paths_and_rejected_outputs(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for name in ("../outside", "xsdrt/../../outside", "/absolute", "C:\\file"):
                with self.assertRaises(ValueError):
                    safe_path(root, name)
            (root / "cases.json").write_text('{"cases":[{"valid":true},{"valid":false}]}')
            self.assertEqual(accepted_files(root), [root.resolve() / "case-0.xml"])
            (root / "case-1.xml").touch()
            with self.assertRaises(ValueError):
                accepted_files(root)


if __name__ == "__main__":
    unittest.main()
