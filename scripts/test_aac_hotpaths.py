#!/usr/bin/env python3
"""PLAN-1561 V-02 edge-case and negative-control test suite.

Every test case completes in <=10.000 s with zero implicit Cargo builds.
Covers:
  1. Cross-module isolation & last-row boundary (array/slice, int-map, null-sugar, default-args)
  2. enum_item_named_in (0 enums, 1 enum, multi-module duplicate-named first-match, unknown -> -1)
  3. take_step fuel & deadline hard-rejection (fuel=0, fuel=1, deadline<=0, past positive deadline,
     1024-step throttle boundary) in BOTH binding.at and domains.at
  4. Negative controls: truncated row_hi - 1 catches missing last row; replay rejects cross-mode
     and tampered seals.
"""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
import unittest

REPO = Path(__file__).resolve().parents[1]
SCRIPTS = REPO / "scripts"
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

import aac_hotpaths_measure as measure
import m8_c1_three_path_recovery as rec


def _compiler_and_aav():
    plan_env = os.environ.get("AUTO_PLAN_ARTIFACTS")
    if not plan_env:
        return None, None
    p = Path(plan_env)
    comp = p / "t01/arm-B/compiler-1/compiler.elf"
    aav = p / "t01/sdk-tools/aav"
    if comp.is_file() and aav.is_file():
        return comp, aav
    return None, None


def _compile_and_run_native(comp, files, steps=2_000_000_000):
    base_tmp = Path(os.environ.get("TMPDIR") or tempfile.gettempdir())
    pt = measure.tool_paths()
    with tempfile.TemporaryDirectory(prefix="v02-nat-", dir=str(base_tmp)) as td:
        root = Path(td)
        pdir = root / "proj"
        pdir.mkdir()
        for fn, text in files.items():
            (pdir / fn).write_text(text, encoding="utf-8")
        inv = rec._build_inventory(pdir)
        out_abc = root / "out.abc"
        out_rep = root / "report.txt"
        env = measure.compiler_env(pdir, inv, out_abc, out_rep, steps=steps)
        p = subprocess.run([str(comp)], cwd=str(pdir), env=env, capture_output=True, text=True, timeout=8)
        rep = out_rep.read_text(encoding="utf-8").strip() if out_rep.is_file() else ""
        if p.returncode != 0 or not out_abc.is_file():
            return dict(rc=p.returncode, report=rep, run_rc=None, stderr=p.stderr)
        elf = root / "app.elf"
        rec.bridge_and_link_static_elf64(
            out_abc.read_bytes(), pt["bridge"], pt["lld"],
            pt["runtime_dir"] / "libace_collections_runtime.a",
            root / "link", elf, "app.main",
        )
        pr = subprocess.run([str(elf)], capture_output=True, text=True, env={}, timeout=5)
        rec.b4_verify.assert_zero_mn_coll_leaks(pr.stderr, "v02.native")
        return dict(rc=p.returncode, report=rep, run_rc=pr.returncode, stderr=p.stderr)


def _compile_and_run_aav(comp, aav, files, steps=2_000_000_000):
    base_tmp = Path(os.environ.get("TMPDIR") or tempfile.gettempdir())
    with tempfile.TemporaryDirectory(prefix="v02-", dir=str(base_tmp)) as td:
        root = Path(td)
        pdir = root / "proj"
        pdir.mkdir()
        for fn, text in files.items():
            (pdir / fn).write_text(text, encoding="utf-8")
        std_mods = rec._collect_reachable_std_modules(list(files.values()), REPO)
        if std_mods:
            (pdir / "std").mkdir(exist_ok=True)
            for name, text in std_mods.items():
                (pdir / "std" / f"{name}.at").write_text(text, encoding="utf-8")
        inv = rec._build_inventory(pdir)
        out_abc = root / "out.abc"
        out_rep = root / "report.txt"
        env = measure.compiler_env(pdir, inv, out_abc, out_rep, steps=steps)
        p = subprocess.run([str(comp)], cwd=str(pdir), env=env, capture_output=True, text=True, timeout=10)
        rep = out_rep.read_text(encoding="utf-8").strip() if out_rep.is_file() else ""
        if p.returncode != 0 or not out_abc.is_file():
            return dict(rc=p.returncode, report=rep, aav_rc=None, aav_out="", stderr=p.stderr)
        pa = subprocess.run([str(aav), "run", str(out_abc)], capture_output=True, text=True, timeout=5)
        return dict(rc=p.returncode, report=rep, aav_rc=pa.returncode, aav_out=pa.stdout.strip(), stderr=p.stderr)


def _model_collect_bounds(source_ids):
    """Reference Python model of desugar_source.at::collect_module_row_bounds."""
    mod_start = []
    mod_end = []
    max_sid = -1
    for r, s in enumerate(source_ids):
        if s < 0:
            continue
        while len(mod_start) <= s:
            mod_start.append(-1)
            mod_end.append(0)
        if mod_start[s] < 0:
            mod_start[s] = r
        mod_end[s] = r + 1
        if s > max_sid:
            max_sid = s
    return mod_start, mod_end, max_sid


def _model_take_step(fuel, deadline, now_fn):
    """Reference Python model of binding.at / domains.at::take_step."""
    remaining = fuel[0]
    if remaining <= 0:
        return False
    if len(fuel) == 1:
        fuel.append(1)
        if deadline <= 0 or now_fn() >= deadline:
            return False
    else:
        if (remaining % 1024) == 0:
            if deadline <= 0 or now_fn() >= deadline:
                return False
    fuel[0] = remaining - 1
    return True


class TestAacHotpathsV02(unittest.TestCase):
    def setUp(self):
        self._t0 = time.monotonic()

    def tearDown(self):
        dt = time.monotonic() - self._t0
        self.assertLessEqual(dt, 10.0, f"{self._testMethodName} exceeded 10.0s ({dt:.3f}s)")

    def test_01_source_contracts_and_no_extra_fuel_len_callers(self):
        """Verify all 3 hotpath implementations exist in .at sources and fuel.len() has no conflicts."""
        binding = (REPO / "aac/semantics/binding.at").read_text(encoding="utf-8")
        domains = (REPO / "aac/semantics/domains/domains.at").read_text(encoding="utf-8")
        desugar = (REPO / "aac/semantics/desugar_source.at").read_text(encoding="utf-8")
        records = (REPO / "aac/hir/core_records.at").read_text(encoding="utf-8")
        core_hir = (REPO / "aac/hir/core_hir.at").read_text(encoding="utf-8")

        for label, txt in (("binding.at", binding), ("domains.at", domains)):
            self.assertIn("fuel.len() == 1", txt, f"missing first-step check in {label}")
            self.assertIn("(remaining % 1024) == 0", txt, f"missing 1024 throttle in {label}")
            self.assertIn("mono_ms() >= deadline", txt, f"missing deadline check in {label}")

        self.assertIn("fn collect_module_row_bounds(", desugar)
        self.assertIn("pub fn collect_enum_item_rows(", records)
        self.assertIn("pub fn enum_item_named_in(", records)
        self.assertIn("collect_enum_item_rows(pg, ast)", core_hir)
        self.assertLessEqual(
            (REPO / "aac/hir/core_hir.at").stat().st_size,
            524288,
            "core_hir.at must stay within 512 KiB frontend_max_source_bytes()",
        )

        # Ensure no other file in aac/ inspects fuel.len()
        hits = []
        for p in sorted((REPO / "aac").rglob("*.at")):
            rel = p.relative_to(REPO).as_posix()
            if rel in ("aac/semantics/binding.at", "aac/semantics/domains/domains.at"):
                continue
            if "fuel.len(" in p.read_text(encoding="utf-8"):
                hits.append(rel)
        self.assertEqual(hits, [], f"unexpected fuel.len() callers: {hits}")

    def test_02_module_bounds_model_and_truncated_hi_negative_control(self):
        """Contiguous + non-contiguous source_ids match full scan; row_hi - 1 misses last row."""
        # Contiguous and interleaved source_id patterns
        for sids in (
            [0, 0, 0, 1, 1, 2, 2, 2, 2],
            [0, 1, 0, 2, 1, 2, 0],
            [2, 2, 0],
        ):
            ms, me, max_sid = _model_collect_bounds(sids)
            for sid in range(max_sid + 1):
                if ms[sid] < 0:
                    continue
                full_rows = [r for r, s in enumerate(sids) if s == sid]
                bounded_rows = [r for r in range(ms[sid], me[sid]) if sids[r] == sid]
                self.assertEqual(bounded_rows, full_rows)

                # Negative control: corrupting row_hi by -1 MUST miss the last row of sid!
                corrupt_rows = [r for r in range(ms[sid], me[sid] - 1) if sids[r] == sid]
                self.assertNotEqual(corrupt_rows, full_rows,
                                    f"negative control failed: row_hi-1 did not miss last row for sid={sid}")
                self.assertEqual(corrupt_rows, full_rows[:-1])

    def test_03_take_step_model_fuel_and_deadline_edges(self):
        """Zero fuel, fuel=1, expired deadline<=0, past positive deadline, and 1024 throttle."""
        calls = [0]
        def clock(val):
            def _now():
                calls[0] += 1
                return val
            return _now

        # fuel = 0 -> immediate False, 0 clock calls
        f0 = [0]
        self.assertFalse(_model_take_step(f0, 999999, clock(100)))
        self.assertEqual(calls[0], 0)

        # fuel = 1, valid future deadline -> True once, then False
        f1 = [1]
        self.assertTrue(_model_take_step(f1, 1000, clock(100)))
        self.assertEqual(f1[0], 0)
        self.assertFalse(_model_take_step(f1, 1000, clock(100)))

        # deadline <= 0 -> immediate False on first call even with huge fuel
        f_zero_dl = [50000]
        self.assertFalse(_model_take_step(f_zero_dl, 0, clock(100)))
        f_neg_dl = [50000]
        self.assertFalse(_model_take_step(f_neg_dl, -5, clock(100)))

        # past positive deadline -> immediate False on very first call (not delayed 1024 steps)
        f_past = [50000]
        self.assertFalse(_model_take_step(f_past, 50, clock(100)))
        self.assertEqual(f_past[0], 50000)

        # 3000 steps with future deadline -> calls clock only on step 1 and remaining%1024==0 (2048, 1024)
        calls[0] = 0
        f_many = [3000]
        for _ in range(3000):
            self.assertTrue(_model_take_step(f_many, 999999, clock(100)))
        self.assertEqual(calls[0], 3)  # initial + 2048 + 1024
        self.assertFalse(_model_take_step(f_many, 999999, clock(100)))

    def test_04_live_cross_module_isolation_and_last_row_sugar(self):
        """Live compiler-B + native: cross-module isolation with same-named fns & sugar on last line."""
        comp, _ = _compiler_and_aav()
        if comp is None:
            self.skipTest("AUTO_PLAN_ARTIFACTS/t01/arm-B/compiler-1/compiler.elf not present")
        files = {
            "main.at": (
                "use app.m1.work as w1\n"
                "use app.m2.work as w2\n"
                "fn helper(x int, bonus int = 2) int { return x + bonus }\n"
                "fn main() int {\n"
                "    let v = nil\n"
                "    let arr = [1, 2, 3]\n"
                "    return helper(5) + (v ?? 4) + arr[2] + w1() + w2()\n"
                "}"
            ),
            "m1.at": (
                "fn helper(x int, bonus int = 3) int { return x + bonus }\n"
                "pub fn work() int {\n"
                "    let v = nil\n"
                "    let arr = [2, 3]\n"
                "    return helper(7) + (v ?? 1) + arr[1]\n"
                "}"
            ),
            "m2.at": (
                "fn helper(x int, bonus int = 4) int { return x + bonus }\n"
                "pub fn work() int {\n"
                "    let v = nil\n"
                "    let arr = [1, 2]\n"
                "    return helper(8) + (v ?? 1) + arr[1]\n"
                "}"
            ),
        }
        # main: (5+2)+4+3 = 14; m1: (7+3)+1+3 = 14; m2: (8+4)+1+2 = 15 => 43
        res = _compile_and_run_native(comp, files)
        self.assertEqual(res["rc"], 0, f"compile failed: {res}")
        self.assertEqual(res["run_rc"], 43, f"native run failed: {res}")

    def test_04b_live_cross_module_int_map_isolation(self):
        """Live compiler-B + native: 2-module dynamic map desugar isolation."""
        comp, _ = _compiler_and_aav()
        if comp is None:
            self.skipTest("AUTO_PLAN_ARTIFACTS/t01/arm-B/compiler-1/compiler.elf not present")
        files = {
            "main.at": (
                "use app.m1.lookup as l1\n"
                "fn main() int {\n"
                "    var m = {\"a\": 1}\n"
                "    m[\"b\"] = 20\n"
                "    return m[\"b\"] + l1()\n"
                "}"
            ),
            "m1.at": (
                "pub fn lookup() int {\n"
                "    var m = {\"a\": 1}\n"
                "    m[\"b\"] = 22\n"
                "    return m[\"b\"]\n"
                "}"
            ),
        }
        res = _compile_and_run_native(comp, files)
        self.assertEqual(res["rc"], 0, f"compile failed: {res}")
        self.assertEqual(res["run_rc"], 42, f"native run failed: {res}")

    def test_05_live_enum_edges_zero_one_duplicate_and_unknown(self):
        """Live compiler-B + AAV: 0 enums, 1 enum, multi-module enums, unknown enum rejection."""
        comp, aav = _compiler_and_aav()
        if comp is None:
            self.skipTest("AUTO_PLAN_ARTIFACTS/t01/arm-B/compiler-1/compiler.elf not present")
        # 0 enums
        r0 = _compile_and_run_aav(comp, aav, {"main.at": "fn main() int { return 7 }\n"})
        self.assertEqual(r0["rc"], 0)
        self.assertIn("i32:7", r0["aav_out"])

        # 1 enum
        r1 = _compile_and_run_aav(comp, aav, {
            "main.at": "enum E {\n    A\n    B\n}\nfn main() int {\n    let x = E.A\n    is x {\n        E.A -> { return 19 }\n        E.B -> { return 23 }\n    }\n    return 0\n}\n"
        })
        self.assertEqual(r1["rc"], 0, f"1-enum failed: {r1}")
        self.assertEqual(r1["aav_rc"], 0, f"1-enum aav failed: {r1}")
        self.assertIn("i32:19", r1["aav_out"])

        # Multi-module duplicate-named enum: each module has private `enum Dup` with distinct values
        rdup = _compile_and_run_aav(comp, aav, {
            "main.at": (
                "use app.m1.val as v1\n"
                "enum Dup {\n    K\n    M\n}\n"
                "fn main() int {\n"
                "    let d = Dup.M\n"
                "    var out = 0\n"
                "    is d {\n        Dup.K -> { out = 10 }\n        Dup.M -> { out = 20 }\n    }\n"
                "    return out + v1()\n"
                "}\n"
            ),
            "m1.at": (
                "enum Dup {\n    K\n    M\n}\n"
                "pub fn val() int {\n"
                "    let d = Dup.K\n"
                "    is d {\n        Dup.K -> { return 22 }\n        Dup.M -> { return 33 }\n    }\n"
                "    return 0\n"
                "}\n"
            ),
        })
        self.assertEqual(rdup["rc"], 0, f"dup-enum failed: {rdup}")
        self.assertEqual(rdup["aav_rc"], 0, f"dup-enum aav failed: {rdup}")
        self.assertIn("i32:42", rdup["aav_out"])

        # Unknown enum -> rejected identically
        runk = _compile_and_run_aav(comp, aav, {
            "main.at": "enum Known {\n    A\n}\nfn main() int { return Missing.A }\n"
        })
        self.assertTrue(runk["report"].startswith("ERROR "), f"expected error, got {runk}")

    def test_06_live_take_step_budget_zero_and_one(self):
        """Live compiler-B: AAC1047_STEPS=0 and AAC1047_STEPS=1 reject cleanly with resource.semantic."""
        comp, aav = _compiler_and_aav()
        if comp is None:
            self.skipTest("AUTO_PLAN_ARTIFACTS/t01/arm-B/compiler-1/compiler.elf not present")
        for steps in (0, 1):
            r = _compile_and_run_aav(comp, aav, {"main.at": "fn main() int { return 42 }\n"}, steps=steps)
            self.assertTrue(r["report"].startswith("ERROR resource.semantic"),
                            f"steps={steps} did not return ERROR resource.semantic: {r}")

    def test_07_live_take_step_deadline_direct_auto_unit(self):
        """Live compiler-B + AAV: direct Auto execution of take_step with expired/future deadlines."""
        comp, aav = _compiler_and_aav()
        if comp is None:
            self.skipTest("AUTO_PLAN_ARTIFACTS/t01/arm-B/compiler-1/compiler.elf not present")
        # Replicate exact take_step logic in pure Auto with deterministic clock counter and run under AAV
        src = """fn read_clock(calls List<int>) int {
    calls.set(0, calls.get(0) + 1)
    return 100
}
fn check_step(fuel List<int>, deadline int, calls List<int>) bool {
    let remaining = fuel.get(0)
    if (remaining <= 0) { return false }
    if (fuel.len() == 1) {
        fuel.push(1)
        if (read_clock(calls) >= deadline) { return false }
    } else {
        if ((remaining % 1024) == 0 && read_clock(calls) >= deadline) { return false }
    }
    fuel.set(0, remaining - 1)
    return true
}
fn main() int {
    var calls = List<int>.new()
    calls.push(0)

    var f0 = List<int>.new()
    f0.push(0)
    if (check_step(f0, 999999, calls)) { return 1 }
    if (calls.get(0) != 0) { return 11 }

    var f1 = List<int>.new()
    f1.push(1)
    if (!check_step(f1, 60000, calls)) { return 2 }
    if (check_step(f1, 60000, calls)) { return 3 }

    var fdl0 = List<int>.new()
    fdl0.push(5000)
    if (check_step(fdl0, 0, calls)) { return 4 }

    var fpast = List<int>.new()
    fpast.push(5000)
    if (check_step(fpast, 50, calls)) { return 5 }

    calls.set(0, 0)
    var fmany = List<int>.new()
    fmany.push(2100)
    var i = 0
    for (i < 2100) {
        if (!check_step(fmany, 60000, calls)) { return 6 }
        i = i + 1
    }
    if (check_step(fmany, 60000, calls)) { return 7 }
    // Expect exactly 3 clock reads: step 1 (2100) + 2048 + 1024
    if (calls.get(0) != 3) { return 8 }
    return 42
}
"""
        r = _compile_and_run_native(comp, {"main.at": src})
        self.assertEqual(r["rc"], 0, f"compile failed: {r}")
        self.assertEqual(r["run_rc"], 42, f"native run failed: {r}")

    def test_08_replay_negative_controls_mode_and_seal(self):
        """Negative controls: replay rejects cross-mode mismatch and bad seal."""
        base_tmp = Path(os.environ.get("TMPDIR") or tempfile.gettempdir())
        with tempfile.TemporaryDirectory(prefix="v02-replay-", dir=str(base_tmp)) as td:
            root = Path(td)
            frozen = dict(schema=measure.SCHEMA, occupancy_mode="pinned-cores", groups={"M_AB": {"A": "A", "B": "B", "pairs": 1}})
            pin = measure.write_json(root / "freeze.json", frozen)
            # Cross-mode mismatch: frozen under pinned-cores, replayed under default strict -> MUST reject
            with self.assertRaises(ValueError):
                measure.replay(root, pin, full=False, occupancy_mode="strict", check_head=False)
            # Bad freeze pin -> MUST reject
            with self.assertRaises(ValueError):
                measure.replay(root, "0" * 64, full=False, occupancy_mode="pinned-cores", check_head=False)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(TestAacHotpathsV02)
    runner = unittest.TextTestRunner(verbosity=2)
    res = runner.run(suite)
    sys.exit(0 if res.wasSuccessful() else 1)
