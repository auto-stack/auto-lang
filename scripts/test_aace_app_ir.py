"""Small, generated-frontend checks for the UI scalar boundary."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from aace_ui import read_tree
from aace_app_ir import Program, partition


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

    def test_mismatched_payload(self):
        from copy import deepcopy
        trees = deepcopy(self.trees)
        payload = next(t for t in trees["app"].walk() if t.kind == "age-msg-payload")
        payload.source = payload.source.replace(b"Set(int)", b"Set(str)")
        with self.assertRaisesRegex(ValueError, "payload mismatch"):
            Program(trees, "app", {"app": {"util": ["mul"]}, "util": {}})


if __name__ == "__main__":
    unittest.main()
