"""Contract tests for the generated component profile's report."""
import unittest

from aace_ui import read_tree


class GeneratedReportTests(unittest.TestCase):
    data = "中文".encode("utf-8")
    report = ("FRONTEND=generated-auto-av\nGRAMMAR=auto-source/age-package+auto-ui-component\n"
              "RC=2\nCST\nDIAGS\nAST\nAST\n-1 _ program 0..5 0 0 0\n0 name ident 3..6 0 0 0\n")

    def test_envelope_is_not_a_source_slice(self):
        root = read_tree(self.data, self.report)
        self.assertEqual(root.text(), "中文")
        self.assertEqual(root.one(role="name").text(), "文")

    def test_live_session_without_cst(self):
        direct = self.report.replace("CST\n", "")
        self.assertEqual(read_tree(self.data, direct).one(role="name").text(), "文")
        for header in ("RC=1", "RC=2\nextra"):
            with self.assertRaises(ValueError):
                read_tree(self.data, direct.replace("RC=2", header))

    def test_reject_wrong_producer_recovery_and_truncation(self):
        for old, new in [("generated-auto-av", "legacy"), ("RC=2", "RC=1"),
                         ("DIAGS\n", "DIAGS\nbad input\n"), ("0 name", "1 name"),
                         ("3..6", "4..6"), ("3..6", "3..8"), ("3..6 0 0 0", "3..6 0 0 2")]:
            with self.subTest(new=new), self.assertRaises(ValueError):
                read_tree(self.data, self.report.replace(old, new))


if __name__ == "__main__":
    unittest.main()
