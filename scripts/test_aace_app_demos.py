"""Generated-front-end regression tests for the original AutoUI 011, 012 and 014 apps.

Set AACE_UI_FRONTEND and AUTO_PLAN_ARTIFACTS. AUTO_UI_ROOT defaults to the
sibling auto-ui repository. To also compile and run the handlers, set
AACE_UI_SDK, AACE_AAV_SRC and AACE_DEMO_BACKENDS=aav,aac,aa2r. The generated
smoke executables use memory-backed storage and clipboard, without a window.
"""
from copy import deepcopy
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from aace_app_records import desktop_program
from aace_app_codegen import TY, bindings, compile_app
from aace_app_ir import parts, partition, role
from aace_ui import read_tree


UI = Path(os.environ.get("AUTO_UI_ROOT", Path(__file__).resolve().parents[2] / "auto-ui"))
BACKENDS = [b.strip() for b in os.environ.get("AACE_DEMO_BACKENDS", "").split(",") if b.strip()]


def load_program(name, work):
    directory = UI / "examples" / "ui" / name / "src" / "front"

    def parse(module):
        path = directory / (module + ".at")
        source = path.read_bytes()
        output = subprocess.run([os.environ["AACE_UI_FRONTEND"], path], check=True,
                                capture_output=True, cwd=work, timeout=8).stdout.decode()
        if path.read_bytes() != source:
            raise ValueError(f"input changed: {path}")
        return read_tree(source, output.split("\nEND_AST")[0])

    app = parse("app")
    deps = {}
    for use in app.walk():
        if use.kind == "age-use-sym-item":
            module = role(use, "module")
            deps[module] = [role(use, "head"), *(role(n, "sym") for n in parts(use, "age-use-sym-tail"))]
    roots = {module: parse(module) for module in deps}
    roots["app"] = app
    imports = {module: {} for module in deps}
    imports["app"] = deps
    return desktop_program(roots, "app", imports), app


def rust_boundary(p):
    """Use model literals from the parsed source, including the full city list."""
    def quote(value):
        return json.dumps(value, ensure_ascii=False)

    fields, defaults, variants = [], [], []
    for field in p.initial_fields:
        name = role(field, "field")
        ty = p.fields[name][0]
        literal = json.loads(role(field, "init"))
        fields.append(f"{name}: {TY[ty]}")
        if ty == "List<str>":
            expr = "vec![" + ",".join(quote(v) + ".into()" for v in literal) + "]"
        elif ty == "List<int>":
            expr = "vec!" + quote(literal)
        else:
            expr = quote(literal) + (".into()" if ty == "str" else "")
        defaults.append(f"{name}: {expr}")
    messages = {f.name: [ty for _, ty in f.params] for f in p.functions if f.handler}
    for name, types in {**messages, **p.unhandled}.items():
        variants.append(name + ("(" + ", ".join(map(TY.get, types)) + ")" if types else ""))
    return f"""
#![allow(unused, non_snake_case, unused_parens)]
struct App {{ {','.join(fields)} }}
fn app() -> App {{ App {{ {','.join(defaults)} }} }}
enum AppMsg {{ {','.join(variants)} }}
""" + r"""
thread_local! {
    static STORE: std::cell::RefCell<std::collections::HashMap<String,String>> = Default::default();
}
fn storage_get(k: &str) -> String {
    STORE.with(|a| a.borrow().get(k).cloned().unwrap_or_default())
}
fn storage_set(k: &str, v: &str) {
    STORE.with(|a| { a.borrow_mut().insert(k.into(), v.into()); })
}
fn clipboard_set(v: &str) -> bool { storage_set("clipboard", v); true }
include!("runtime.rs");
"""


CALCULATOR = """
fn main() {
    for (expr, expected) in [
        ("2+3", "5"), ("2+3*4", "14"), ("(2+3)*4", "20"), ("1+2+3", "6"),
        ("4/0", "DIV0"), ("1+", "ERROR"), ("2^3", "8"), ("-2+3", "1"),
        ("0.1+0.2", "0.3"), ("1/3", "0.3333333333"),
    ] {
        assert_eq!(eval_expr(expr.into()), expected, "{expr}");
    }
    use AppMsg::*;
    let mut a = app();
    for e in [Key2, KeyAdd, Digit(3), Equals, Copy] { assert!(a.handle(e)); }
    assert_eq!(a.display, "5");
    assert_eq!(storage_get("clipboard"), "5");
    for e in [SetMode("programmer".into()), PBase("HEX".into()), KeyA, POp("+".into()), KeyF, PEq] {
        assert!(a.handle(e));
    }
    assert_eq!(a.pacc_lo, 25);
}
"""

CLOCK = """
fn main() {
    use AppMsg::*;
    let mut a = app();
    assert!(!a.handle(SetTM("unused".into())));
    for e in [Init, Start, TQuick(1), TStart, Tick, DoLap, Tick, Tick, Tick] { assert!(a.handle(e)); }
    assert_eq!(a.lap1, "00:00.25");
    assert_eq!(a.time_display, "00:01");
    assert_eq!(a.t_left, 0);
    assert_eq!(a.t_on, "false");
    assert!(!a.banner.is_empty());
    assert_eq!(a.w_rows.len(), a.cities.len());
    assert!(a.w_rows[0].contains(&a.w_local));
    assert!(a.w_rows[2].starts_with("New York  "));
    assert!(a.s_rot.starts_with("rotate("));
    assert!(a.local_date_str.starts_with("20"));
    for e in [DismissBanner, AQuick(6,30), AAdd, AQuick(11,12), AAdd] { assert!(a.handle(e)); }
    let mut reloaded = app();
    assert!(reloaded.handle(Init));
    assert_eq!(reloaded.alarm1, "06:30");
    assert_eq!(reloaded.alarm2, "11:12");
    assert!(a.handle(ADel(1)));
    assert!(reloaded.handle(Init));
    assert_eq!(reloaded.alarm1, "");
    assert_eq!(reloaded.alarm2, "11:12");
    // Capture adjacent minutes as well to tolerate a minute boundary.
    let minute = a.w_local[..2].parse::<u32>().unwrap() * 60
               + a.w_local[3..5].parse::<u32>().unwrap();
    let next = (minute + 1) % 1440;
    a.alarm1 = a.w_local[..5].into();
    a.alarm2 = format!("{:02}:{:02}", next / 60, next % 60);
    a.w_tick = 3;
    assert!(a.handle(Tick));
    assert!(a.banner.ends_with(&a.w_local[..5]));
    assert!(a.handle(DismissBanner));
    a.w_tick = 3;
    let before = a.w_local[..5].to_owned();
    assert!(a.handle(Tick));
    if before == a.w_local[..5] { assert!(a.banner.is_empty()); }
    assert!(a.handle(SetLocal(-1)));
    let elapsed = a.elapsed;
    assert!(!a.handle(Tick));
    assert_eq!(a.w_tick, 0);
    assert_eq!(a.elapsed, elapsed);
}
"""


def prepare(p, checks, out, backend):
    sdk = Path(os.environ["AACE_UI_SDK"]).resolve()
    vm = Path(os.environ["AACE_AAV_SRC"]).resolve() if backend == "aav" else None
    _, archive = compile_app(p, backend, sdk, out, vm)
    (out / "smoke.rs").write_bytes((rust_boundary(p) + checks).encode())
    cmd = ["rustc", "--edition=2021", "smoke.rs", "-C", "link-arg=/STACK:67108864"]
    if archive:
        cmd.extend(["-C", f"link-arg={archive}"])
    subprocess.run(cmd, cwd=out, check=True, timeout=120)
    return out / "smoke.exe"


@unittest.skipUnless(os.environ.get("AACE_UI_FRONTEND") and os.environ.get("AUTO_PLAN_ARTIFACTS"),
                     "requires the standalone AutoUI parser and an artifact directory")
class AppDemos(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        root = Path(tempfile.mkdtemp(prefix="demo-tests-", dir=os.environ["AUTO_PLAN_ARTIFACTS"])).resolve()
        cls.calc, _ = load_program("011-calculator", root)
        cls.clock, cls.clock_tree = load_program("012-clock", root)
        cls.weather, cls.weather_tree = load_program("014-weather", root)
        cls.executables = {}
        for backend in BACKENDS:
            for name, p, checks in (("011", cls.calc, CALCULATOR), ("012", cls.clock, CLOCK)):
                cls.executables[name, backend] = prepare(p, checks, root / name / backend, backend)

    def test_original_calculator(self):
        p = self.calc
        self.assertEqual(p.signatures["apply_top"].params, [("nums", "List<str>"), ("ops", "List<str>")])
        self.assertIn("Key2", p.inferred_messages)
        self.assertIn("Copy", p.inferred_messages)
        groups, sources = zip(*partition(p))
        text = bindings(p, groups, "aac", sources)
        self.assertIn("clipboard_set(a.s(x))", text)
        self.assertIn("AppMsg::Copy =>", text)
        self.assertNotIn("pub fn apply_top(", text)

    def test_original_clock(self):
        p = self.clock
        self.assertEqual(p.signatures["AQuick"].params, [("h", "int"), ("m", "int")])
        self.assertEqual(set(p.unhandled), {"SetTH", "SetTM", "SetTS"})
        groups, sources = zip(*partition(p))
        text = bindings(p, groups, "aac", sources)
        self.assertIn("AppMsg::SetTH(..) => return false", text)
        self.assertIn("AppMsg::AQuick(x0, x1)", text)
        self.assertNotIn("clipboard_set(", text)
        self.assertIn("ahost(77,", "".join(p.units))

    def test_dynamic_record_fields(self):
        p = self.weather
        self.assertEqual({name for name, (ty, _) in p.fields.items() if ty == "records"},
                         {"hourly", "daily"})
        self.assertIn("ahost(53,", "".join(p.units))
        self.assertNotIn("ahost(53,", "".join(self.clock.units))

    def test_inconsistent_record_schema(self):
        tree = deepcopy(self.weather_tree)
        original = tree.source
        changed = original.replace(b"icon: .icon", b"typo: .icon")
        self.assertNotEqual(original, changed)
        for node in tree.walk():
            node.source = changed
        with self.assertRaisesRegex(ValueError, "expected keys"):
            desktop_program({"app": tree}, "app", {"app": {}})

    def test_reject_wrong_second_payload(self):
        # Change only the in-memory signature, preserving all source offsets.
        handler = self.clock.signatures["AQuick"]
        original = handler.body.source
        changed = original.replace(b"AQuick(int, int)", b"AQuick(int, str)")
        self.assertNotEqual(changed, original)
        tree = deepcopy(self.clock_tree)
        for node in tree.walk():
            node.source = changed
        with self.assertRaisesRegex(ValueError, "expected int, found str"):
            desktop_program({"app": tree}, "app", {"app": {}})

    @unittest.skipUnless(BACKENDS, "set AACE_DEMO_BACKENDS to execute compiled apps")
    def test_handlers(self):
        for case, exe in self.executables.items():
            with self.subTest(case=case):
                subprocess.run([exe], cwd=exe.parent, timeout=8, check=True)


if __name__ == "__main__":
    unittest.main()
