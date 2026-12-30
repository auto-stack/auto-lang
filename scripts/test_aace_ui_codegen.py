"""Scalar UI code generation. Set AACE_UI_CLI, AACE_UI_SDK and AUTO_PLAN_ARTIFACTS
to exercise the installed Windows toolchain and link both backends in one process.
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from aace_ui_codegen import _lower, compile_functions


FUNCTIONS = [
    dict(name="ui_init0", expr="2", arity=0),
    dict(name="ui_inc", expr="x + 1", arity=1),
    dict(name="ui_dec", expr="x-3", arity=1),
    dict(name="ui_toggle", expr="1 - x", arity=1),
    dict(name="ui_reset", expr="0", arity=1),
]


class UiCodegenTests(unittest.TestCase):
    def test_scalar_module(self):
        source, guards = _lower(FUNCTIONS)
        self.assertIn("fn ui_inc(x int) int { return x + 1 }", source)
        self.assertIn("fn ui_dec(x int) int { return x - 3 }", source)
        self.assertIn("fn ui_init0() int { return 2 }", source)
        self.assertEqual(guards["ui_inc"], "x > 2147483646")
        self.assertEqual(guards["ui_dec"], "x < -2147483645")
        self.assertEqual(guards["ui_toggle"], "x < -2147483646")
        self.assertIsNone(guards["ui_reset"])

    def test_reject_unsupported_inputs_before_launch(self):
        for invalid in ([], [FUNCTIONS[0]] * 2, [None],
                        [dict(name="ui_f", expr="x + 1", arity=0)],
                        [dict(name="ui_bad", expr="0", arity=False)],
                        [dict(name="main", expr="0", arity=0)],
                        [dict(name="ui_f()", expr="0", arity=0)]):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                _lower(invalid)
        for expr in ("-2", "x / 1", "x*x", "1-x+5", "x + 2147483648", "1 }\nfn main() {"):
            with self.subTest(expr=expr), self.assertRaises(ValueError):
                _lower([dict(name="ui_step", expr=expr, arity=1)])
        with self.assertRaisesRegex(ValueError, "unsupported UI backend"):
            compile_functions(FUNCTIONS, "aav", Path(), Path(), Path())

    @unittest.skipUnless(os.name == "nt" and all(os.environ.get(k) for k in
                         ("AACE_UI_CLI", "AACE_UI_SDK", "AUTO_PLAN_ARTIFACTS")),
                         "requires installed Windows AACE tools")
    def test_native_and_emitted_rust_in_one_host(self):
        out = Path(tempfile.mkdtemp(prefix="ui-codegen-", dir=os.environ["AUTO_PLAN_ARTIFACTS"]))
        cli, sdk = Path(os.environ["AACE_UI_CLI"]), Path(os.environ["AACE_UI_SDK"])
        aac, library = compile_functions(FUNCTIONS, "aac", cli, sdk, out / "aac")
        rust, no_library = compile_functions(FUNCTIONS, "aa2r", cli, sdk, out / "aa2r")
        self.assertIsNone(no_library)
        self.assertTrue(library.read_bytes().startswith(b"!<arch>\n"))
        self.assertEqual(set(json.loads((out / "aac/symbols.json").read_bytes())),
                         {item["name"] for item in FUNCTIONS})
        self.assertEqual((out / "aac/src/main.at").read_bytes(), (out / "aa2r/src/main.at").read_bytes())
        source = f"mod aac {{\n{aac}\n}}\nmod aa2r {{\n{rust}\n}}\nfn main() {{\n"
        for module in ("aac", "aa2r"):
            source += f"""
    assert_eq!({module}::ui_init0().unwrap(), 2);
    assert_eq!({module}::ui_inc(-3).unwrap(), -2);
    assert_eq!({module}::ui_dec(5).unwrap(), 2);
    assert_eq!({module}::ui_toggle(0).unwrap(), 1);
    assert_eq!({module}::ui_toggle(1).unwrap(), 0);
    assert_eq!({module}::ui_reset(42).unwrap(), 0);
    assert_eq!({module}::ui_inc(i32::MAX).unwrap_err(), "Overflow");
    assert_eq!({module}::ui_dec(i32::MIN).unwrap_err(), "Overflow");
    assert_eq!({module}::ui_toggle(i32::MIN).unwrap_err(), "Overflow");
    assert_eq!({module}::ui_toggle(-2147483646).unwrap(), i32::MAX);
"""
        source += '    println!("ok");\n}\n'
        (out / "host.rs").write_text(source, encoding="utf-8")
        env = dict(os.environ, CARGO_NET_OFFLINE="true", TEMP=str(out), TMP=str(out))
        subprocess.run(["rustc", "--edition=2021", "host.rs", f"-Clink-arg={library}",
                        "-o", "host.exe"], check=True, cwd=out, env=env, timeout=60)
        # A process-level arithmetic trap must not pass as a successful runner.
        result = subprocess.run([out / "host.exe"], cwd=out, check=True, capture_output=True,
                                env={"SystemRoot": os.environ["SystemRoot"]}, timeout=10)
        self.assertEqual(result.stdout.strip(), b"ok")


if __name__ == "__main__":
    unittest.main()
