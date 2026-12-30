"""Small, generated-frontend checks for the UI scalar boundary."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from aace_ui import read_tree
from aace_app_ir import Program, partition, checked_int, Lower
from aace_app_codegen import bindings
from aace_perf_host import instrument


UI = """use util: mul
widget App {
    msg {
        Set(int)
    }
    model {
        var n int = 0
    }
    on {
        .Set(a int) -> {
            if a > 2 && a < 10 {
                .n = mul(a, 2); .n = .n + 1
            }
        }
    }
}
"""
UTIL = """pub fn mul(a int, b int) int {
    return a * b
}
"""


@unittest.skipUnless(os.environ.get("AACE_UI_FRONTEND") and os.environ.get("AUTO_PLAN_ARTIFACTS"),
                     "requires the standalone AutoUI parser")
class AppIR(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.trees = {}
        with tempfile.TemporaryDirectory(dir=os.environ["AUTO_PLAN_ARTIFACTS"]) as folder:
            for key, src in (("util", UTIL), ("app", UI)):
                path = Path(folder) / (key + ".at")
                path.write_bytes(src.encode())
                run = subprocess.run([os.environ["AACE_UI_FRONTEND"], path], check=True,
                                     capture_output=True, cwd=folder, timeout=5)
                output = run.stdout.decode("utf8").split("\nEND_AST")[0]
                cls.trees[key] = read_tree(src.encode(), output)

    def program(self, symbols):
        return Program(self.trees, "app", {"app": {"util": symbols}, "util": {}})

    def test_check_import(self):
        with self.assertRaisesRegex(ValueError, "missing import util.mul"):
            self.program([])

    def test_payload_short_circuit_and_split(self):
        p = self.program(["mul"])
        self.assertEqual(p.functions[1].params, [("a", "int")])
        self.assertIn("&&", p.units[1])
        self.assertEqual(p.units[1].count("ahost(2,"), 2)
        self.assertIn("au0(v0, 2)", p.units[1])
        parts = list(partition(p, limit=1))
        self.assertEqual(len(parts), 2)
        self.assertIn("return au4(v0, v1)", parts[0][1])
        self.assertIn("ahost(62, a, b, 0)", parts[0][1])
        self.assertIn("return ahost(100, x0, x1, 0)", parts[1][1])
        self.assertNotIn("v0 * v1", parts[1][1])

    def test_checked_target_guards(self):
        p = self.program(["mul"])
        lower = Lower(p, p.functions[0])
        for op in "/%":
            self.assertEqual(lower.int_op(op, "v0", "2"), f"(v0 {op} 2)")
            for rhs in ("0", "-1", "v1"):
                self.assertTrue(lower.int_op(op, "v0", rhs).startswith("au"))
            generated = checked_int(9, op)
            self.assertIn("b == 0", generated)
            self.assertIn("b == -1 && a == (-2147483647 - 1)", generated)
        for op, sign in (("+", "-"), ("-", "+")):
            text = checked_int(9, op)
            self.assertIn(f"2147483647 {sign} b", text)
            self.assertIn(f"(-2147483647 - 1) {sign} b", text)
            self.assertEqual(text.count("return ahost(52,"), 2)

    def test_import_table_and_counter_binding(self):
        p = self.program(["mul"])
        for limit, branches in ((1, 1), (24000, 0)):
            groups, sources = zip(*partition(p, limit))
            body = bindings(p, groups, "aac", sources)
            self.assertEqual(body.count("=> { abc0::au0(x, y) }"), branches)
            self.assertNotIn("let more =", body)
            self.assertIn("app_perf::call(op)", instrument(body))

    def test_grouped_boolean_operands_keep_short_circuit_scope(self):
        fragment = """pub fn mixed(l int, m int, r int) int {
    if (l == 1 || m == 1) && r == 1 { return 1 }
    if l == 1 && (m == 1 || r == 1) { return 2 }
    return 0
}
"""
        with tempfile.TemporaryDirectory(dir=os.environ["AUTO_PLAN_ARTIFACTS"]) as folder:
            path = Path(folder) / "mixed.at"
            path.write_bytes(fragment.encode())
            run = subprocess.run([os.environ["AACE_UI_FRONTEND"], path], check=True,
                                 capture_output=True, cwd=folder, timeout=5)
            tree = read_tree(fragment.encode(), run.stdout.decode().split("\nEND_AST")[0])
        p = Program({"mixed": tree}, "mixed", {"mixed": {}})
        self.assertIn("if (abit(v0 == 1 || v1 == 1) == 1 && v2 == 1)", p.units[0])
        self.assertIn("if (v0 == 1 && abit(v1 == 1 || v2 == 1) == 1)", p.units[0])

    def test_canonical_str_comparison(self):
        fragment = """pub fn is_digit(x str) int {
    if x == "4" { return 1 }
    if x == "四" { return 2 }
    return 0
}
"""
        with tempfile.TemporaryDirectory(dir=os.environ["AUTO_PLAN_ARTIFACTS"]) as folder:
            path = Path(folder) / "digit.at"
            path.write_bytes(fragment.encode())
            run = subprocess.run([os.environ["AACE_UI_FRONTEND"], path], check=True,
                                 capture_output=True, cwd=folder, timeout=5)
            tree = read_tree(fragment.encode(), run.stdout.decode().split("\nEND_AST")[0])
        p = Program({"digit":tree}, "digit", {"digit":{}})
        self.assertEqual(p.strings[""], 0)
        self.assertIn(f"if (v0 == {-p.strings['4']})", p.units[0])
        self.assertIn(f"ahost(20, v0, {-p.strings['四']}, 0)", p.units[0])
        self.assertNotIn("ahost(3,", p.units[0])

    def test_mismatched_payload(self):
        from copy import deepcopy
        trees = deepcopy(self.trees)
        payload = next(t for t in trees["app"].walk() if t.kind == "age-msg-payload")
        payload.source = payload.source.replace(b"Set(int)", b"Set(str)")
        with self.assertRaisesRegex(ValueError, "payload mismatch"):
            Program(trees, "app", {"app": {"util": ["mul"]}, "util": {}})


if __name__ == "__main__":
    unittest.main()
