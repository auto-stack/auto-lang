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

    def test_only_requested_math_functions_are_linked(self):
        source = b"fn root(x float) float { return math.sqrt(x) }\n"
        with tempfile.TemporaryDirectory(dir=os.environ["AUTO_PLAN_ARTIFACTS"]) as work:
            path = Path(work) / "math.at"
            path.write_bytes(source)
            r = subprocess.run([os.environ["AACE_UI_FRONTEND"], path], cwd=work,
                               check=True, capture_output=True, timeout=6)
            tree = read_tree(source, r.stdout.decode().split("\nEND_AST")[0])
        p = Program({"app": tree}, "app", {"app": {}})
        groups, sources = zip(*partition(p))
        code = bindings(p, groups, "aac", sources)
        self.assertIn("a.f(x).sqrt()", code)
        for unused in ("sin", "cos", "tan"):
            self.assertNotIn(f"a.f(x).{unused}()", code)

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
        self.assertIn("a > -46340 && a < 46340", parts[0][1])
        self.assertNotIn("ahost(62,", parts[0][1])
        self.assertNotIn("ahost(51,", p.units[0])
        self.assertIn("return ahost(1000, x0, x1, 0)", parts[1][1])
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
        mul_text = checked_int(9, "*")
        self.assertIn("a > -46340 && a < 46340 && b > -46340 && b < 46340", mul_text)
        self.assertNotIn("ahost(62,", mul_text)
        self.assertEqual(mul_text.count("return ahost(52,"), 4)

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

    def widget_program(self, body):
        src = ("widget App {\n" + body + "\n}\n").encode()
        with tempfile.TemporaryDirectory(dir=os.environ["AUTO_PLAN_ARTIFACTS"]) as folder:
            path = Path(folder) / "app.at"
            path.write_bytes(src)
            run = subprocess.run([os.environ["AACE_UI_FRONTEND"], path], check=True,
                                 capture_output=True, cwd=folder, timeout=5)
            tree = read_tree(src, run.stdout.decode().split("\nEND_AST")[0])
        return Program({"app": tree}, "app", {"app": {}})

    def test_static_model_is_executable(self):
        p = self.widget_program("""
    model { var value str = "Test" }
    view { button "Label" { style: "bg-card" } }
""")
        self.assertTrue(p.no_action)
        self.assertTrue(p.functions[0].initializer)
        self.assertIn("ahost(2, 0, -1, 0)", p.units[0])
        for backend in ("aav", "aac", "aa2r"):
            src = bindings(p, [range(1)], backend)
            self.assertIn("fn __init_fields", src)
            self.assertIn("AppMsg::__NoAction => true", src)
            self.assertNotIn("AppMsg::__init_fields", src)

    def test_inline_numeric_value_precedes_body(self):
        p = self.widget_program("""
    model {
        var source double = 0.0
        var target double = 0.0
    }
    view {
        input (value: .source) {
            oninput: () => { .target = math.round(.source * 5.0) }
        }
    }
""")
        self.assertEqual(p.fields["source"], ("float", "0"))
        body = p.units[0]
        self.assertLess(body.index("ahost(2, 0, v0"), body.index("ahost(1, 0,"))
        self.assertIn("ahost(2, 1, ahost(13,", body)
        src = bindings(p, [range(1)], "aac")
        self.assertIn("AppMsg::__Input_source(x0)", src)
        self.assertIn("parse::<f64>()", src)
        self.assertIn("is_finite()", src)

    def test_inline_condition_bare_input_and_inferred_payload(self):
        p = self.widget_program("""
    msg { Save(str) }
    model {
        var note str = ""
        var tag str = ""
        var ready bool = false
    }
    view {
        col {
            textarea { value: .note }
            input (value: .tag) {
                oninput: () => { if .tag != "" { .ready = true } }
            }
        }
    }
    on { .Save(value) -> { print(value) } }
""")
        self.assertEqual(p.functions[0].params, [("value", "str")])
        self.assertIn("ahost(14, v0,", p.units[0])
        self.assertIn("ahost(2, 0, v0", p.units[1])
        self.assertIn("if (ahost(1, 1, 0, 0) != 0)", p.units[2])
        self.assertIn("ahost(2, 2, 1,", p.units[2])

    def test_click_uses_checked_compound_assignment(self):
        p = self.widget_program("""
    model { var n int = 0 }
    view {
        col {
            button "-" { onclick: () => { .n -= 1 } }
            button "+" { onclick: () => { .n += 1 } }
        }
    }
""")
        self.assertEqual([f.name for f in p.functions], ["__Click0", "__Click1"])
        self.assertIn("au3(ahost(1, 0, 0, 0), 1)", p.units[0])
        self.assertIn("au2(ahost(1, 0, 0, 0), 1)", p.units[1])
        self.assertIn("return ahost(52,", next(partition(p))[1])

    def test_readonly_data_is_not_a_scalar(self):
        body = """
    msg { Save }
    model {
        var notes = [{ q: "Question", a: "Answer" }]
        var ready bool = false
    }
    on { .Save -> { .ready = true } }
"""
        p = self.widget_program(body)
        self.assertEqual(p.fields, {"ready": ("bool", "0")})
        self.assertIn("notes", p.static_data)
        with self.assertRaisesRegex(ValueError, "cannot assign static data field"):
            self.widget_program(body.replace(".ready = true", '.notes = ""'))

    def test_mismatched_payload(self):
        from copy import deepcopy
        trees = deepcopy(self.trees)
        payload = next(t for t in trees["app"].walk() if t.kind == "age-msg-payload")
        payload.source = payload.source.replace(b"Set(int)", b"Set(str)")
        with self.assertRaisesRegex(ValueError, "payload mismatch"):
            Program(trees, "app", {"app": {"util": ["mul"]}, "util": {}})

    def test_string_pushdown_unit_slice_concat3_len_hoist_and_perf_instrument(self):
        source = (
            b'fn scan(s str) int {\n'
            b'    var i int = 0\n'
            b'    var hits int = 0\n'
            b'    while i < s.len() {\n'
            b'        if s.slice(i, i + 1) == "0" {\n'
            b'            hits = hits + 1\n'
            b'        }\n'
            b'        i = i + 1\n'
            b'    }\n'
            b'    return hits + s.len()\n'
            b'}\n'
            b'fn join3(a str, b str, c str) str {\n'
            b'    return a + b + c\n'
            b'}\n'
        )
        with tempfile.TemporaryDirectory(dir=os.environ["AUTO_PLAN_ARTIFACTS"]) as work:
            path = Path(work) / "str_opt.at"
            path.write_bytes(source)
            r = subprocess.run([os.environ["AACE_UI_FRONTEND"], path], cwd=work,
                               check=True, capture_output=True, timeout=6)
            tree = read_tree(source, r.stdout.decode().split("\nEND_AST")[0])
        p = Program({"app": tree}, "app", {"app": {}})
        scan_ir = p.units[0]
        join3_ir = p.units[1]
        # Unit slice s.slice(i, i + 1) fuses to op 83 without checked add on end index.
        self.assertIn("ahost(83, v0, v2, 0)", scan_ir)
        self.assertNotIn("ahost(6,", scan_ir)
        # Immutable str parameter s.len() is hoisted once at entry, not called inside the loop.
        self.assertEqual(scan_ir.count("ahost(7, v0, 0, 0)"), 1)
        # Chained 3-way concat a + b + c fuses to op 84.
        self.assertIn("ahost(84, v0, v1, v2)", join3_ir)
        self.assertNotIn("ahost(5,", join3_ir)
        # Generated host bindings emit STRINGS_META and remain instrumentable by aace_perf_host.
        groups, sources = zip(*partition(p))
        code = bindings(p, groups, "aac", sources)
        self.assertIn("static STRINGS_META: &[i32]", code)
        self.assertIn("pub fn perf_reset(", instrument(code))

    def test_partition_deduplicates_shared_1hop_leaf(self):
        # Unit 0 calls both a 1-hop helper (au1) and its 0-dep leaf (au2) directly.
        # Inlining au1 bundles au2; the outer loop must NOT emit fn au2 a second time.
        from types import SimpleNamespace
        fn0 = SimpleNamespace(symbol="au0", params=[], handler=True)
        fn1 = SimpleNamespace(symbol="au1", params=[], handler=False)
        fn2 = SimpleNamespace(symbol="au2", params=[], handler=False)
        u0 = "fn au0() int {\nreturn au1() + au2()\n}\n" + ("// pad\n" * 400)
        u1 = "fn au1() int {\nreturn au2()\n}\n"
        u2 = "fn au2() int {\nreturn 7\n}\n"
        prog = SimpleNamespace(functions=[fn0, fn1, fn2], units=[u0, u1, u2], unit_limit=2800)
        parts = list(partition(prog, limit=2800))
        self.assertGreaterEqual(len(parts), 2)
        src0 = parts[0][1]
        self.assertEqual(src0.count("fn au1("), 1)
        self.assertEqual(src0.count("fn au2("), 1)


if __name__ == "__main__":
    unittest.main()
