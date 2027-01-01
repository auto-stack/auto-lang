#!/usr/bin/env python3
"""PLAN-1561: AAC compile hotpaths verification (V-01) and Spark paired A/B
measurements (V-03) comparing Baseline A (unmodified compiler-1) vs Candidate B
(desugar module-row bounds + take_step clock throttling + core_hir enum pre-index).

All temporary paths stay strictly inside AUTO_PLAN_ARTIFACTS (plan-1561).
Zero implicit Cargo builds; all tools are prebuilt and digest-pinned.
"""
import argparse
from collections import defaultdict
from contextlib import chdir
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import threading
import time

REPO = Path(__file__).resolve().parents[1]
SCRIPTS = REPO / "scripts"
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))
sys.path.insert(0, str(REPO / "tests/aac-gen1/examples/gen1-cycle"))

import aace_aa_stats as stats
import aace_aa_window as occupancy
import aace_native_cycle as cycle
import m8_c1_three_path_recovery as rec
import m8_sdk_package as sdk_pkg
import meter

SCHEMA = "aac-compile-hotpaths-measure/1"
CPU = [15, 16, 17, 18]
SEED_SHA = "d0322cf68e806fb04f0b744d579da8e97b8b13cbf4900db6144b6c83c3478124"

# Multi-module D 10-case batch (matching PLAN-1521 hosted-collections suite)
COLL_MAIN = """use app.util.compute
fn main() int {
    var xs = List<int>.new()
    xs.push(10)
    xs.push(2)
    return compute(xs.len(), 40)
}
"""
COLL_UTIL_42 = """pub fn compute(a int, b int) int {
    var ys = List<int>.new()
    ys.push(a)
    ys.push(b)
    return ys.get(0) + ys.get(1)
}
"""
COLL_UTIL_43 = """pub fn compute(a int, b int) int {
    var ys = List<int>.new()
    ys.push(a)
    ys.push(b)
    return ys.get(0) + ys.get(1) + 1
}
"""
COLL_UTIL_ARITY = """pub fn compute(a int) int {
    return a
}
"""
COLL_UTIL_MISSING = """pub fn compute(a int, b int) int {
    return missing_symbol + a + b
}
"""
COLL_MAIN_SIG = """use app.util.compute
fn main() int {
    var xs = List<int>.new()
    xs.push(1)
    xs.push(2)
    xs.push(3)
    return compute(xs.len(), 38, 1)
}
"""
COLL_UTIL_SIG = """pub fn compute(a int, b int, c int) int {
    var ys = List<int>.new()
    ys.push(a)
    ys.push(b)
    ys.push(c)
    return ys.get(0) + ys.get(1) + ys.get(2)
}
"""
SCALAR_42 = """fn main() int {
    return 42
}
"""

D_CASES = [
    ("clean", COLL_MAIN, COLL_UTIL_42, 42, True),
    ("body", COLL_MAIN, COLL_UTIL_43, 43, True),
    ("undo", COLL_MAIN, COLL_UTIL_42, 42, True),
    ("reopen", COLL_MAIN, COLL_UTIL_42, 42, True),
    ("arity", COLL_MAIN, COLL_UTIL_ARITY, ("semantic", "bind.arguments", 0, "40"), True),
    ("missing", COLL_MAIN, COLL_UTIL_MISSING, ("semantic", "bind.unresolved", 1, "missing_symbol"), True),
    ("restore", COLL_MAIN, COLL_UTIL_42, 42, True),
    ("signature", COLL_MAIN_SIG, COLL_UTIL_SIG, 42, True),
    ("hosted", cycle.COLLECTION, None, 42, True),
    ("scalar_ctrl", SCALAR_42, None, 42, False),
]
D_CASE_NAMES = [c[0] for c in D_CASES]

# Dedicated V-01 multi-module sugar & enum parity cases (exercising all 3 hotpaths)
SUGAR_CASES = [
    (
        "sugar_array_slice",
        {
            "main.at": (
                "use app.m1.sum_arr as s1\n"
                "use app.m2.sum_arr as s2\n"
                "fn main() int {\n"
                "    let a = [1, 2, 3, 4]\n"
                "    return a[0] + a[3] + s1() + s2()\n"
                "}\n"
            ),
            "m1.at": (
                "pub fn sum_arr() int {\n"
                "    let xs = [10, 20, 30]\n"
                "    return xs[0] + xs[2]\n"
                "}\n"
            ),
            "m2.at": (
                "pub fn sum_arr() int {\n"
                "    let xs = [3, 4, 5]\n"
                "    return xs[1] + xs[2]\n"
                "}\n"
            ),
        },
        54,
    ),
    (
        "sugar_int_map",
        {
            "main.at": (
                "use app.m1.lookup as l1\n"
                "fn main() int {\n"
                "    var m = {\"a\": 1}\n"
                "    m[\"b\"] = 20\n"
                "    return m[\"b\"] + l1()\n"
                "}\n"
            ),
            "m1.at": (
                "pub fn lookup() int {\n"
                "    var m = {\"a\": 1}\n"
                "    m[\"b\"] = 22\n"
                "    return m[\"b\"]\n"
                "}\n"
            ),
        },
        42,
    ),
    (
        "sugar_default_args",
        {
            "main.at": (
                "use app.m1.run1 as r1\n"
                "use app.m2.run2 as r2\n"
                "fn bias(x int, delta int = 5) int {\n"
                "    return x + delta\n"
                "}\n"
                "fn main() int {\n"
                "    return bias(10) + r1() + r2()\n"
                "}\n"
            ),
            "m1.at": (
                "fn bias(x int, delta int = 10) int {\n"
                "    return x + delta\n"
                "}\n"
                "pub fn run1() int { return bias(7) }\n"
            ),
            "m2.at": (
                "fn bias(x int, delta int = 5) int {\n"
                "    return x + delta\n"
                "}\n"
                "pub fn run2() int { return bias(5) }\n"
            ),
        },
        42,
    ),
    (
        "sugar_null_opt",
        {
            "main.at": (
                "use app.m1.pick as p1\n"
                "use app.m2.pick as p2\n"
                "fn main() int {\n"
                "    let x = nil\n"
                "    let y = x ?? 12\n"
                "    return y + p1(true) + p2(false)\n"
                "}\n"
            ),
            "m1.at": (
                "pub fn pick(flag bool) int {\n"
                "    var v = None\n"
                "    if (flag) { v = Some(20) }\n"
                "    return v ?? 1\n"
                "}\n"
            ),
            "m2.at": (
                "pub fn pick(flag bool) int {\n"
                "    var v = None\n"
                "    if (flag) { v = Some(99) }\n"
                "    return v ?? 10\n"
                "}\n"
            ),
        },
        42,
    ),
    (
        "sugar_enum_multi",
        {
            "main.at": (
                "use app.m1.score as s1\n"
                "use app.m2.score as s2\n"
                "enum LocalKind {\n"
                "    Alpha\n"
                "    Beta\n"
                "}\n"
                "fn main() int {\n"
                "    let k = LocalKind.Beta\n"
                "    var acc = 0\n"
                "    is k {\n"
                "        LocalKind.Alpha -> { acc = 1 }\n"
                "        LocalKind.Beta -> { acc = 20 }\n"
                "    }\n"
                "    return acc + s1() + s2()\n"
                "}\n"
            ),
            "m1.at": (
                "enum Tag {\n"
                "    First\n"
                "    Second\n"
                "}\n"
                "pub fn score() int {\n"
                "    let t = Tag.First\n"
                "    is t {\n"
                "        Tag.First -> { return 11 }\n"
                "        Tag.Second -> { return 12 }\n"
                "    }\n"
                "    return 0\n"
                "}\n"
            ),
            "m2.at": (
                "enum OtherTag {\n"
                "    X\n"
                "    Y\n"
                "}\n"
                "pub fn score() int {\n"
                "    let t = OtherTag.X\n"
                "    is t {\n"
                "        OtherTag.X -> { return 11 }\n"
                "        OtherTag.Y -> { return 22 }\n"
                "    }\n"
                "    return 0\n"
                "}\n"
            ),
        },
        42,
    ),
    (
        "sugar_enum_negative",
        {
            "main.at": (
                "enum Color {\n"
                "    Red\n"
                "}\n"
                "fn main() int {\n"
                "    return NoSuchEnum.Blue\n"
                "}\n"
            ),
        },
        "ERROR",
    ),
]

# Group definitions: (armA_tag, armB_tag, pair_count)
# B_AB uses 2 balanced interleaved pairs (AB + BA) of full 76-module s-project
# (~41 min/pair at master baseline 1509s + 961s).
GROUP_SPECS = {
    "M_AA": ("A", "A", 10),
    "M_AB": ("A", "B", 10),
    "D_AA": ("A", "A", 10),
    "D_AB": ("A", "B", 10),
    "B_AB": ("A", "B", 2),
}


def require(ok, msg):
    if not ok:
        raise ValueError(msg)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def sha(path):
    return digest(Path(path).read_bytes())


def read_json(path):
    return json.loads(Path(path).read_bytes())


def write_json(path, obj):
    raw = (json.dumps(obj, indent=2, sort_keys=False) + "\n").encode()
    Path(path).write_bytes(raw)
    return digest(raw)


def plan_root():
    root = Path(os.environ["AUTO_PLAN_ARTIFACTS"])
    expected = REPO.parents[2] / "plan-artifacts/plan-1561"
    require(root == expected and root.resolve(strict=True) == root,
            f"wrong PLAN-1561 root: {root} != {expected}")
    return root


def local(path, base):
    require(path.is_absolute() and not path.is_symlink(), f"bad path {path}")
    resolved = path.resolve()
    require(resolved == path and (resolved == base or base in resolved.parents),
            f"path outside scope: {path}")
    return resolved


def git(*args, repo=REPO):
    return subprocess.check_output(["git", "-C", str(repo), *args], text=True).strip()


def order(pair):
    return "AB" if pair % 2 else "BA"


def schedule(groups=None):
    selected = list(GROUP_SPECS) if groups is None else list(groups)
    require(bool(selected) and all(g in GROUP_SPECS for g in selected)
            and len(selected) == len(set(selected)), "invalid group list")
    return [(g, i) for g in selected for i in range(1, GROUP_SPECS[g][2] + 1)]


def label(group, pair, attempt):
    return f"{group}-{pair:02d}-{attempt:03d}"


def note(*parts):
    print(time.strftime("%Y-%m-%dT%H:%M:%S%z"), *parts, flush=True)


def expected_rejection_location(main_src, util_src, expected):
    exp_stage, exp_code, exp_mod, exp_tok = expected
    data = (main_src, util_src)[exp_mod].encode()
    start = data.index(exp_tok.encode())
    span = f"{start}..{start + len(exp_tok.encode())}"
    return exp_stage, exp_code, f"module={exp_mod} span={span}"


def tool_paths():
    p = plan_root()
    lld = Path(os.environ["ACE_LINUX_ELF_LINKER"])
    return dict(
        plan=p,
        seed=p / "seed.elf",
        arm_a_compiler=p / "t01/arm-A/compiler-1/compiler.elf",
        arm_b_compiler=p / "t01/arm-B/compiler-1/compiler.elf",
        arm_a_sdk=p / "t01/arm-A/sdk",
        arm_b_sdk=p / "t01/arm-B/sdk",
        s_project_dir=p / "t01/arm-A/compiler-1/s-project",
        apa_src_dir=p / "t01/sdk-tools/apa-src",
        aav=p / "t01/sdk-tools/aav",
        bridge=REPO / "target/debug/ace-aac-bridge",
        cli=REPO / "target/debug/examples/m8-aace-cli",
        lld=lld,
        rust_lld=lld.parents[1] / "rust-lld",
        runtime_dir=REPO / "target/runtime-dev",
    )


def arm_compiler(tag, pt):
    return pt["arm_a_compiler"] if tag == "A" else pt["arm_b_compiler"]


def arm_sdk(tag, pt):
    return pt["arm_a_sdk"] if tag == "A" else pt["arm_b_sdk"]


def compiler_env(project_dir, inventory, out_abc, out_report, steps=2_000_000_000):
    return {
        "A2X_RT_BUDGET": "2199023255552",
        "AAC1047_STEPS": str(steps),
        "AAC1047_PROJECT": str(project_dir),
        "AAC1047_PACKAGE": "app",
        "AAC1047_SYS_TARGET": "Linux",
        "AAC1047_INVENTORY": "\n".join(inventory),
        "AAC1047_OUTPUT": str(out_report),
        "AAC1047_TYPED": "1",
        "AAC1047_HIR": "mir",
        "AAC1055_ABC": str(out_abc),
        "LC_ALL": "C",
    }


def run_compiler_raw(compiler_bin, project_dir, inventory, out_dir, steps=2_000_000_000, cancel_after=600):
    out_dir.mkdir(parents=True, exist_ok=True)
    out_abc = out_dir / "out.abc"
    out_rep = out_dir / "report.txt"
    for fp in (out_abc, out_rep):
        if fp.exists():
            fp.unlink()
    env = compiler_env(project_dir, inventory, out_abc, out_rep, steps=steps)
    with chdir(project_dir):
        m, stdout_b, stderr_b = meter.run([str(compiler_bin)], env, out_dir / "aac", cancel_after=cancel_after)
    meter.validate(m)
    require(not m["cancelled"], f"compiler cancelled after {cancel_after}s")
    stderr_s = stderr_b.decode("utf-8", errors="replace")
    rec.b4_verify.assert_zero_mn_coll_leaks(stderr_s, f"aac({compiler_bin.name})")
    rep = out_rep.read_text(encoding="utf-8").strip() if out_rep.is_file() else ""
    abc_bytes = out_abc.read_bytes() if out_abc.is_file() else None
    abc_sha = digest(abc_bytes) if abc_bytes is not None else None
    return dict(
        rc=m["rc"],
        report=rep,
        abc_sha256=abc_sha,
        abc_bytes=len(abc_bytes) if abc_bytes is not None else 0,
        abc_path=str(out_abc) if abc_bytes is not None else None,
        metrics=m,
    )


def run_cli_case(out_dir, project_dir, cache_dir, sdk_dir, pt, verify_run=True):
    elf = out_dir / "app.elf"
    env = {
        "AUTO_PLAN_ARTIFACTS": str(pt["plan"]),
        "TMPDIR": os.environ["TMPDIR"],
        "ACE_LINUX_ELF_LINKER": str(pt["lld"]),
        "PATH": "/usr/bin:/bin",
        "LC_ALL": "C",
    }
    argv = [
        str(pt["cli"]), "--ace-impl=auto",
        "--sdk-root", str(sdk_dir),
        "--cache-dir", str(cache_dir),
        "build",
        "--project", str(project_dir),
        "--out", str(elf),
    ]
    if verify_run:
        argv.append("--verify-run")
    with chdir(out_dir):
        m, stdout_b, stderr_b = meter.run(argv, env, out_dir / "cli", cancel_after=60)
    meter.validate(m)
    require(not m["cancelled"] and bool(stdout_b.strip()),
            f"m8-aace-cli failed or empty receipt: rc={m['rc']} err={stderr_b[-300:]!r}")
    return m, json.loads(stdout_b), elf


def run_d_batch(root, sdk_dir, pt):
    root.mkdir(parents=True)
    for lane in ("edit", "solo"):
        (root / f"{lane}-project").mkdir()
    val = sdk_pkg.validate_sdk_dir(sdk_dir)
    require(val["valid"], "invalid SDK in D batch")
    sdk_digest = val["sdk_digest"]
    rows = []
    for i, (name, main_src, util_src, expected, is_coll) in enumerate(D_CASES):
        lane = "edit" if util_src is not None else "solo"
        project, cache = root / f"{lane}-project", root / f"{lane}-cache"
        out = root / f"case-{i:02d}"
        out.mkdir()
        t0 = time.monotonic_ns()
        files = {"main.at": main_src}
        if util_src is not None:
            files["util.at"] = util_src
        for fn, text in files.items():
            fp = project / fn
            if not fp.exists() or fp.read_bytes() != text.encode():
                require(name != "reopen", "reopen mutated project")
                fp.write_bytes(text.encode())
        m, rec_obj, elf = run_cli_case(out, project, cache, sdk_dir, pt, verify_run=True)
        require(rec_obj["schema"] == "m8.aace-cli-receipt/1"
                and rec_obj["ace_impl"] == "auto" and rec_obj["sdk_digest"] == sdk_digest
                and rec_obj["race_invocations"] == rec_obj["project_rs_invocations"] == 0,
                f"CLI identity failed on {name}")
        if isinstance(expected, tuple):
            exp_stage, exp_code, exp_loc = expected_rejection_location(main_src, util_src, expected)
            diags = rec_obj.get("diagnostics") or []
            require(m["rc"] == 1 and rec_obj["ok"] is False and rec_obj["verdict"] == "diagnostics"
                    and rec_obj["aace_invocations"] == 1 and not elf.exists()
                    and bool(diags) and diags[0]["stage"] == exp_stage
                    and diags[0]["code"] == exp_code and diags[0]["location"] == exp_loc,
                    f"rejection failed on {name}: rc={m['rc']} diags={diags!r}")
            row = dict(case=name, rc=m["rc"], ok=False, elf_sha256=None, abc_sha256=None,
                       diags=diags, value=None, metrics=m)
        else:
            require(m["rc"] == 0 and rec_obj["ok"] is True and rec_obj["verdict"] == "built"
                    and rec_obj["aace_invocations"] == 2 and rec_obj["elf_static_aarch64"]
                    and rec_obj["verify_run_exit_code"] == expected,
                    f"build failed on {name}: {rec_obj}")
            run_p = subprocess.run([str(elf)], cwd=out, capture_output=True, text=True, env={}, timeout=5)
            require(run_p.returncode == expected, f"independent exec mismatch on {name}")
            if is_coll:
                rec.b4_verify.assert_zero_mn_coll_leaks(run_p.stderr, f"d.{name}")
            row = dict(case=name, rc=m["rc"], ok=True, elf_sha256=rec_obj["elf_sha256"],
                       abc_sha256=rec_obj["abc_sha256"], diags=[], value=expected, metrics=m)
            elf.unlink()
        t1 = time.monotonic_ns()
        row.update(start_ns=t0, end_ns=t1, ns=t1 - t0)
        rows.append(row)
    shutil.rmtree(root / "edit-cache", ignore_errors=True)
    shutil.rmtree(root / "solo-cache", ignore_errors=True)
    return rows


def run_v01_equivalence(out_root):
    """V-01: Byte-for-byte ABC, diagnostic, and runtime equivalence between A and B."""
    pt = tool_paths()
    if out_root.exists():
        shutil.rmtree(out_root)
    out_root.mkdir(parents=True)

    # 1. D 10-case multi-module suite via SDK-A vs SDK-B
    note("V-01: running D 10-case parity (SDK-A vs SDK-B)")
    d_a = run_d_batch(out_root / "d-A", pt["arm_a_sdk"], pt)
    d_b = run_d_batch(out_root / "d-B", pt["arm_b_sdk"], pt)
    d_summary = []
    for ra, rb in zip(d_a, d_b):
        require(ra["case"] == rb["case"] and ra["ok"] == rb["ok"] and ra["rc"] == rb["rc"],
                f"D parity mismatch on {ra['case']}")
        require(ra["abc_sha256"] == rb["abc_sha256"] and ra["elf_sha256"] == rb["elf_sha256"]
                and ra["diags"] == rb["diags"],
                f"D artifact/diag drift on {ra['case']}: A={ra} vs B={rb}")
        d_summary.append(dict(case=ra["case"], ok=ra["ok"], abc_sha256=ra["abc_sha256"],
                              elf_sha256=ra["elf_sha256"],
                              a_ms=round(ra["ns"] / 1e6, 2), b_ms=round(rb["ns"] / 1e6, 2)))

    # 2. Dedicated multi-module sugar & enum cases via compiler-A vs compiler-B + AAV
    note("V-01: running 6 dedicated sugar/enum parity cases")
    sugar_summary = []
    for cname, files, expected in SUGAR_CASES:
        pdir = out_root / f"sugar-{cname}" / "proj"
        pdir.mkdir(parents=True)
        for fn, text in files.items():
            (pdir / fn).write_text(text, encoding="utf-8")
        inv = rec._build_inventory(pdir)
        ra = run_compiler_raw(pt["arm_a_compiler"], pdir, inv, out_root / f"sugar-{cname}" / "A", cancel_after=60)
        rb = run_compiler_raw(pt["arm_b_compiler"], pdir, inv, out_root / f"sugar-{cname}" / "B", cancel_after=60)
        require(ra["rc"] == rb["rc"] and ra["report"] == rb["report"]
                and ra["abc_sha256"] == rb["abc_sha256"] and ra["abc_bytes"] == rb["abc_bytes"],
                f"Sugar parity mismatch on {cname}: A=({ra['rc']},{ra['report']},{ra['abc_sha256']}) "
                f"vs B=({rb['rc']},{rb['report']},{rb['abc_sha256']})")
        aav_val = None
        if expected == "ERROR":
            require(ra["report"].startswith("ERROR ") and ra["abc_sha256"] is None,
                    f"expected ERROR on {cname}, got {ra['report']!r}")
        else:
            require(ra["abc_sha256"] is not None, f"expected ABC on {cname}, got {ra['report']!r}")
            p_aav = subprocess.run([str(pt["aav"]), "run", ra["abc_path"]],
                                   capture_output=True, text=True, timeout=5)
            if p_aav.returncode == 0 and f"i32:{expected}" in p_aav.stdout:
                aav_val = f"aav:i32:{expected}"
            else:
                # Collections lane (`av.collections/1`): execute natively via Bridge + static ELF64
                elf_p = out_root / f"sugar-{cname}" / "run.elf"
                rec.bridge_and_link_static_elf64(
                    Path(ra["abc_path"]).read_bytes(),
                    pt["bridge"],
                    pt["lld"],
                    pt["runtime_dir"] / "libace_collections_runtime.a",
                    out_root / f"sugar-{cname}" / "link",
                    elf_p,
                    "app.main",
                )
                p_run = subprocess.run([str(elf_p)], capture_output=True, text=True, env={}, timeout=5)
                require(p_run.returncode == expected,
                        f"native exec mismatch on {cname}: rc={p_run.returncode} != {expected} err={p_run.stderr!r}")
                rec.b4_verify.assert_zero_mn_coll_leaks(p_run.stderr, f"v01.{cname}")
                aav_val = f"native:exit:{p_run.returncode}"
                elf_p.unlink()
        sugar_summary.append(dict(case=cname, expected=expected, report=ra["report"],
                                  abc_sha256=ra["abc_sha256"], aav=aav_val))

    # 3. M: auto-parser-auto generator project parity
    note("V-01: running M (auto-parser-auto) parity")
    apa_inv = rec._build_inventory(pt["apa_src_dir"])
    m_a = run_compiler_raw(pt["arm_a_compiler"], pt["apa_src_dir"], apa_inv, out_root / "apa-A", cancel_after=300)
    m_b = run_compiler_raw(pt["arm_b_compiler"], pt["apa_src_dir"], apa_inv, out_root / "apa-B", cancel_after=300)
    require(m_a["rc"] == 0 and m_b["rc"] == 0 and m_a["abc_sha256"] == m_b["abc_sha256"]
            and m_a["abc_sha256"] is not None and m_a["report"] == m_b["report"],
            f"M (APA) parity mismatch: A={m_a['abc_sha256']} vs B={m_b['abc_sha256']}")
    m_a_ms = round(m_a["metrics"]["wall_ns"] / 1e6, 1)
    m_b_ms = round(m_b["metrics"]["wall_ns"] / 1e6, 1)
    note(f"V-01 M (APA): sha256={m_a['abc_sha256'][:16]} A={m_a_ms}ms B={m_b_ms}ms ({(m_b_ms-m_a_ms)/m_a_ms*100:+.1f}%)")

    # 4. B: Full 76-module s-project parity
    note("V-01: running B (76-module s-project) parity")
    s_inv = rec._build_inventory(pt["s_project_dir"])
    b_a = run_compiler_raw(pt["arm_a_compiler"], pt["s_project_dir"], s_inv, out_root / "sproj-A",
                           steps=2_000_000_000, cancel_after=2400)
    b_b = run_compiler_raw(pt["arm_b_compiler"], pt["s_project_dir"], s_inv, out_root / "sproj-B",
                           steps=2_000_000_000, cancel_after=2400)
    require(b_a["rc"] == 0 and b_b["rc"] == 0 and b_a["abc_sha256"] == b_b["abc_sha256"]
            and b_a["abc_sha256"] is not None and b_a["report"] == b_b["report"],
            f"B (s-project) parity mismatch: A={b_a['abc_sha256']} vs B={b_b['abc_sha256']}")
    b_a_ms = round(b_a["metrics"]["wall_ns"] / 1e6, 1)
    b_b_ms = round(b_b["metrics"]["wall_ns"] / 1e6, 1)
    note(f"V-01 B (s-project): sha256={b_a['abc_sha256'][:16]} A={b_a_ms}ms B={b_b_ms}ms ({(b_b_ms-b_a_ms)/b_a_ms*100:+.1f}%)")

    # Remove bulky ABC binaries after digest pinning
    for sub in ("apa-A", "apa-B", "sproj-A", "sproj-B"):
        fp = out_root / sub / "out.abc"
        if fp.exists():
            fp.unlink()

    report = dict(
        schema="plan-1561-v01-equivalence/1",
        compiler_a_sha256=sha(pt["arm_a_compiler"]),
        compiler_b_sha256=sha(pt["arm_b_compiler"]),
        d_cases=d_summary,
        sugar_cases=sugar_summary,
        apa=dict(modules=len(apa_inv), abc_sha256=m_a["abc_sha256"], abc_bytes=m_a["abc_bytes"],
                 a_ms=m_a_ms, b_ms=m_b_ms, delta_pct=round((m_b_ms - m_a_ms) / m_a_ms * 100.0, 2)),
        s_project=dict(modules=len(s_inv), abc_sha256=b_a["abc_sha256"], abc_bytes=b_a["abc_bytes"],
                       a_ms=b_a_ms, b_ms=b_b_ms, delta_pct=round((b_b_ms - b_a_ms) / b_a_ms * 100.0, 2)),
        all_byte_identical=True,
    )
    write_json(out_root / "v01-report.json", report)
    return report


class PlanWindow:
    """Single-instance lease and 500ms observer for PLAN-1561, reusing 1520 Observer."""
    def __init__(self, root, mode="strict"):
        require(mode in occupancy.MODES, f"unknown occupancy mode: {mode!r}")
        self.root = Path(root)
        self.mode = mode
        self.lock = self.worker = None
        self.ready = False

    def __enter__(self):
        p = plan_root()
        require(self.root.is_relative_to(p / "t03") and self.root.resolve() == self.root
                and "DGX_Spark" in Path("/sys/class/dmi/id/product_name").read_text(),
                "wrong Spark campaign root")
        self.root.mkdir(parents=True, exist_ok=True)
        self.lock = (p / "cycle.lock").open("a")
        try:
            fcntl.flock(self.lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BaseException:
            self.lock.close()
            raise
        return self

    def __exit__(self, *_):
        try:
            if self.worker is not None:
                self.end_pair()
        finally:
            self.lock.close()

    def wait_idle(self):
        require(self.lock and not self.lock.closed and self.worker is None, "window state")
        start = time.monotonic_ns()
        check = occupancy.Observer(self.mode)
        self.ready = False
        with (self.root / "window-waits.jsonl").open("a") as log:
            while True:
                full = check.sample()
                self.wait_ns = time.monotonic_ns() - start
                if check.conflicts or full or self.wait_ns >= 60_000_000_000:
                    self.ready = full and not check.conflicts
                    print(json.dumps(dict(check.result(), clean=self.ready, wait_ns=self.wait_ns)),
                          file=log, flush=True)
                    if self.ready or self.wait_ns >= 60_000_000_000:
                        return self.ready
                    check = occupancy.Observer(self.mode)
                time.sleep(min(occupancy.INTERVAL, max(0.0, 60.0 - self.wait_ns / 1e9)))

    def start_pair(self):
        require(self.ready and not self.lock.closed, "wait_idle first")
        self.ready = False
        self.stop = threading.Event()
        self.check = occupancy.Observer(self.mode)
        self.check.sample()

        def observe():
            try:
                while not self.stop.wait(occupancy.INTERVAL):
                    self.check.sample()
            except Exception as exc:
                self.check.conflicts["observer"] = dict(reason="observer", error=repr(exc))

        self.worker = threading.Thread(target=observe, name="spark-1561")
        self.worker.start()

    def end_pair(self):
        require(self.worker is not None, "no active pair")
        self.stop.set()
        self.worker.join()
        self.worker = None
        self.check.sample()
        return dict(self.check.result(), wait_ns=self.wait_ns)


def identity(occupancy_mode="strict", groups=None):
    require(occupancy_mode in occupancy.MODES, "unknown occupancy mode")
    selected = list(GROUP_SPECS) if groups is None else list(groups)
    require(bool(selected) and all(g in GROUP_SPECS for g in selected)
            and len(selected) == len(set(selected)), "invalid group list")
    pt = tool_paths()
    val_a = sdk_pkg.validate_sdk_dir(pt["arm_a_sdk"])
    val_b = sdk_pkg.validate_sdk_dir(pt["arm_b_sdk"])
    require(val_a["valid"] and val_b["valid"], "invalid A/B SDK")
    cpu = Path("/sys/devices/system/cpu")
    require(sorted(os.sched_getaffinity(0)) == CPU and os.uname().machine == "aarch64",
            "run on Spark with taskset -c 15-18")
    require(Path.cwd() == REPO and git("branch", "--show-current") == "plan-1561-dev"
            and not git("status", "--porcelain"), "freeze a clean PLAN-1561 branch")
    deps = {}
    for name in ("auto-parser", "auto-down"):
        repo = REPO.parent / name
        require(not git("status", "--porcelain", repo=repo), "dirty sibling")
        deps[name] = git("rev-parse", "HEAD", repo=repo)
    return dict(
        schema=SCHEMA,
        commit=git("rev-parse", "HEAD"),
        deps=deps,
        host=list(os.uname()),
        boot_id=Path("/proc/sys/kernel/random/boot_id").read_text().strip(),
        cpu=CPU,
        governors=[(cpu / f"cpu{i}/cpufreq/scaling_governor").read_text().strip() for i in CPU],
        priority=os.getpriority(os.PRIO_PROCESS, 0),
        occupancy_mode=occupancy_mode,
        python=sys.version,
        tools=dict(
            seed=SEED_SHA,
            compiler_a=sha(pt["arm_a_compiler"]),
            compiler_b=sha(pt["arm_b_compiler"]),
            sdk_a=val_a["sdk_digest"],
            sdk_b=val_b["sdk_digest"],
            bridge=sha(pt["bridge"]),
            cli=sha(pt["cli"]),
            aav=sha(pt["aav"]),
            lld=sha(pt["lld"]),
            rust_lld=sha(pt["rust_lld"]),
            runtime=sha(pt["runtime_dir"] / "libace_collections_runtime.a"),
            lock=sha(REPO / "Cargo.lock"),
        ),
        groups={g: dict(A=GROUP_SPECS[g][0], B=GROUP_SPECS[g][1],
                        pairs=GROUP_SPECS[g][2]) for g in selected},
        d_cases=D_CASE_NAMES,
    )


def run_arm(directory, group, arm, pt):
    tag_a, tag_b, _ = GROUP_SPECS[group]
    tag = tag_a if arm == "A" else tag_b
    directory.mkdir()
    if group.startswith("D_"):
        t0 = time.monotonic_ns()
        batches = [run_d_batch(directory / "batch0", arm_sdk(tag, pt), pt)]
        t1 = time.monotonic_ns()
        row = dict(start=t0, end=t1, tag=tag, batches=batches)
    elif group.startswith("M_"):
        apa_inv = rec._build_inventory(pt["apa_src_dir"])
        t0 = time.monotonic_ns()
        res = run_compiler_raw(arm_compiler(tag, pt), pt["apa_src_dir"], apa_inv,
                               directory / "apa", steps=2_000_000_000, cancel_after=300)
        t1 = time.monotonic_ns()
        require(res["rc"] == 0 and res["abc_sha256"] is not None, f"M arm failed: {res}")
        if res["abc_path"] and Path(res["abc_path"]).exists():
            Path(res["abc_path"]).unlink()
        row = dict(start=t0, end=t1, tag=tag, abc_sha256=res["abc_sha256"],
                   abc_bytes=res["abc_bytes"], metrics=res["metrics"])
    elif group.startswith("B_"):
        s_inv = rec._build_inventory(pt["s_project_dir"])
        t0 = time.monotonic_ns()
        res = run_compiler_raw(arm_compiler(tag, pt), pt["s_project_dir"], s_inv,
                               directory / "sproj", steps=2_000_000_000, cancel_after=2400)
        t1 = time.monotonic_ns()
        require(res["rc"] == 0 and res["abc_sha256"] is not None, f"B arm failed: {res}")
        if res["abc_path"] and Path(res["abc_path"]).exists():
            Path(res["abc_path"]).unlink()
        row = dict(start=t0, end=t1, tag=tag, abc_sha256=res["abc_sha256"],
                   abc_bytes=res["abc_bytes"], metrics=res["metrics"])
    else:
        raise ValueError(f"unknown group {group}")
    row.update(group=group, arm=arm)
    write_json(directory / "arm.json", row)
    return row


def launch_arm(directory, group, arm):
    cmd = [
        sys.executable, "-B", str(Path(__file__).resolve()),
        "arm", "--root", str(directory), "--group", group, "--arm", arm,
    ]
    proc = subprocess.run(cmd, cwd=str(REPO), env=dict(os.environ))
    require(proc.returncode == 0, f"arm child failed rc={proc.returncode}")
    return read_json(directory / "arm.json")


def validate_pair(event, group, pair, attempt, previous, occupancy_mode="strict"):
    require(event["previous"] == previous
            and (event["group"], event["pair"], event["attempt"]) == (group, pair, attempt),
            "broken trial history")
    clean = occupancy.validate(event["window"], expected_mode=occupancy_mode)
    require(list(event["arms"]) == list(order(pair)) and event["eligible"] is clean,
            "missing arm or wrong eligibility")
    return clean


def summarize_rows(rows):
    buckets = defaultdict(list)
    rss_buckets = defaultdict(lambda: {"A": [], "B": []})
    kmax_buckets = defaultdict(lambda: {"A": [], "B": []})
    abc_by_group = defaultdict(set)

    def push(key, pair, arm, ns, tree_kib, kmax_kib):
        buckets[key].append(dict(pair=pair, arm=arm, ns=ns))
        rss_buckets[key][arm].append(tree_kib)
        kmax_buckets[key][arm].append(kmax_kib)

    for pair_num, row in rows:
        g, a = row["group"], row["arm"]
        if g.startswith("D_"):
            b = row["batches"][0]
            batch_ns = b[-1]["end_ns"] - b[0]["start_ns"]
            bm = [it["metrics"] for it in b]
            push(f"{g}/batch_total", pair_num, a, batch_ns,
                 max(x["tree_peak_kib"] for x in bm), max(x["kernel_maxrss_kib"] for x in bm))
            for item in b:
                m = item["metrics"]
                push(f"{g}/{item['case']}", pair_num, a, item["ns"],
                     m["tree_peak_kib"], m["kernel_maxrss_kib"])
        elif g.startswith("M_"):
            m = row["metrics"]
            push(f"{g}/aac", pair_num, a, m["wall_ns"], m["tree_peak_kib"], m["kernel_maxrss_kib"])
            abc_by_group[g].add(row["abc_sha256"])
        elif g.startswith("B_"):
            m = row["metrics"]
            push(f"{g}/s_project", pair_num, a, m["wall_ns"], m["tree_peak_kib"], m["kernel_maxrss_kib"])
            abc_by_group[g].add(row["abc_sha256"])

    # Verify byte-identical ABC across every pair in M and B
    for g, digests in abc_by_group.items():
        require(len(digests) == 1, f"ABC drift detected in {g}: {digests}")

    summary = {}
    for key, obs in sorted(buckets.items()):
        group = key.split("/", 1)[0]
        summary[key] = dict(
            wall=stats.paired(obs, GROUP_SPECS[group][2]),
            tree_peak_kib=stats.summarize(rss_buckets[key], unit="KiB"),
            kernel_maxrss_kib=stats.summarize(kmax_buckets[key], unit="KiB"),
        )
    return dict(metrics=summary, abc_digests={g: sorted(v)[0] for g, v in sorted(abc_by_group.items())})


def evaluate_gates(summary_metrics):
    out = {}
    if "M_AB/aac" in summary_metrics and "M_AA/aac" in summary_metrics:
        aa = summary_metrics["M_AA/aac"]["wall"]
        ab = summary_metrics["M_AB/aac"]["wall"]
        gain = -ab["p50_delta_pct"]
        noise = max(aa["p50_floor_pct"], ab["A"]["mad_pct"], ab["B"]["mad_pct"])
        rss = summary_metrics["M_AB/aac"]["tree_peak_kib"]["p50_delta_pct"]
        out["M"] = dict(gain_p50_pct=gain, noise_p50_pct=noise, rss_delta_pct=rss,
                        pass_gate=bool(gain >= 15.0 and gain > noise and rss <= 5.0))
    if "B_AB/s_project" in summary_metrics:
        ab = summary_metrics["B_AB/s_project"]["wall"]
        gain = -ab["p50_delta_pct"]
        noise = max(ab["A"]["mad_pct"], ab["B"]["mad_pct"])
        rss = summary_metrics["B_AB/s_project"]["tree_peak_kib"]["p50_delta_pct"]
        out["B"] = dict(gain_p50_pct=gain, noise_p50_pct=noise, rss_delta_pct=rss,
                        pass_gate=bool(gain >= 15.0 and gain > noise and rss <= 5.0))
    if "D_AB/batch_total" in summary_metrics and "D_AA/batch_total" in summary_metrics:
        aa = summary_metrics["D_AA/batch_total"]["wall"]
        ab = summary_metrics["D_AB/batch_total"]["wall"]
        gain = -ab["p50_delta_pct"]
        noise = max(aa["p50_floor_pct"], ab["A"]["mad_pct"], ab["B"]["mad_pct"])
        rss = summary_metrics["D_AB/batch_total"]["tree_peak_kib"]["p50_delta_pct"]
        out["D"] = dict(gain_p50_pct=gain, noise_p50_pct=noise, rss_delta_pct=rss,
                        no_regression=bool(-gain <= max(noise, 2.0) and rss <= 5.0))
    return out


def replay(root, pin, full, occupancy_mode="strict", check_head=True):
    raw = (root / "freeze.json").read_bytes()
    require(digest(raw) == pin, "freeze pin mismatch")
    frozen = json.loads(raw)
    selected = list(frozen["groups"])
    if check_head:
        require(identity(occupancy_mode, groups=selected) == frozen, "different preflight identity")
    else:
        require(frozen.get("schema") == SCHEMA and frozen.get("occupancy_mode") == occupancy_mode,
                "campaign schema or occupancy mode mismatch")
    entries = sorted(root.glob("*/event.json"), key=lambda f: read_json(f)["serial"])
    require({d for d in root.iterdir() if d.is_dir()} == {f.parent for f in entries},
            "retained unfinished attempt")
    jobs, rows, excluded = schedule(selected), [], []
    previous, attempt, index, last, prior_end = pin, 1, 0, 0, 0
    for serial, path in enumerate(entries, 1):
        require(index < len(jobs), "unexpected extra pair")
        group, pair = jobs[index]
        event = read_json(path)
        require(event["serial"] == serial and path.parent.name == label(group, pair, attempt),
                "missing or repeated attempt")
        clean = validate_pair(event, group, pair, attempt, previous, occupancy_mode=occupancy_mode)
        report = event["window"]
        require(report["start_ns"] > prior_end, "window order")
        prior_end = report["end_ns"]
        begin = last
        for arm, arm_pin in event["arms"].items():
            arm_path = path.parent / arm / "arm.json"
            arm_raw = arm_path.read_bytes()
            require(digest(arm_raw) == arm_pin, f"arm digest mismatch {arm_path}")
            row = json.loads(arm_raw)
            require(row["group"] == group and row["arm"] == arm and last < row["start"] < row["end"],
                    "arm overlap or drift")
            if arm == order(pair)[0]:
                begin = row["start"]
            last = row["end"]
            if clean:
                rows.append((pair, row))
        # Wall-clock (`time.time_ns`) can slew relative to `monotonic_ns` under NTP;
        # monotonic sample coverage (`samples * max_gap_ns`) remains strictly bounded.
        wall_slack = max(1_000_000_000, int((last - begin) * 0.02))
        require(last - begin <= report["end_ns"] - report["start_ns"] + wall_slack
                and last - begin <= report["samples"] * report["max_gap_ns"], "observer coverage")
        previous = sha(path)
        if clean:
            index += 1
            attempt = 1
        else:
            excluded.append(path.parent.name)
            attempt += 1
    if full:
        require(index == len(jobs) and read_json(root / "complete.json") ==
                dict(freeze=pin, head=previous, attempts=len(entries)), "incomplete campaign")
    return dict(frozen=frozen, index=index, attempt=attempt, serial=len(entries), head=previous,
                excluded=excluded, rows=rows)


def campaign(root, pin, occupancy_mode="strict"):
    raw = (root / "freeze.json").read_bytes()
    require(digest(raw) == pin, "freeze pin mismatch")
    frozen = json.loads(raw)
    selected = list(frozen["groups"])
    require(not (root / "complete.json").exists(), "campaign already closed")
    with PlanWindow(root, mode=occupancy_mode) as window:
        state = replay(root, pin, False, occupancy_mode=occupancy_mode)
        previous, serial, attempt = state["head"], state["serial"], state["attempt"]
        for group, pair in schedule(selected)[state["index"]:]:
            while True:
                require(identity(occupancy_mode, groups=selected) == frozen, "changed campaign identity")
                while not window.wait_idle():
                    note("waiting", group, pair)
                key = label(group, pair, attempt)
                note("start", key, order(pair))
                directory = root / key
                directory.mkdir()
                arms = {}
                window.start_pair()
                try:
                    for arm in order(pair):
                        row = launch_arm(directory / arm, group, arm)
                        arms[arm] = sha(directory / arm / "arm.json")
                        note(key, arm, round((row["end"] - row["start"]) / 1e9, 3))
                except BaseException as exc:
                    write_json(directory / "failure.json", dict(error=repr(exc), window=window.end_pair()))
                    raise
                report = window.end_pair()
                clean = occupancy.validate(report, expected_mode=occupancy_mode)
                serial += 1
                event = dict(previous=previous, serial=serial, group=group, pair=pair,
                             attempt=attempt, arms=arms, window=report, eligible=clean)
                previous = write_json(directory / "event.json", event)
                note("accepted" if clean else "excluded", key, previous,
                     dict(peak_proc=round(report["peak_process_cores"], 3),
                          peak_ext=round(report["peak_external_cores"], 3),
                          max_gap_ms=round(report["max_gap_ns"] / 1e6, 1),
                          external_obs=len(report.get("external_observations", []))))
                require(identity(occupancy_mode, groups=selected) == frozen, "identity changed during trial")
                if clean:
                    attempt = 1
                    break
                attempt += 1
                if attempt > 3:
                    note("busy after repeated interference, retain all attempts")
                    return
        seal = write_json(root / "complete.json", dict(freeze=pin, head=previous, attempts=serial))
        note("complete", seal)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=("v01", "freeze", "run", "verify", "combine", "arm"))
    parser.add_argument("--root", type=Path)
    parser.add_argument("--pin")
    parser.add_argument("--seal")
    parser.add_argument("--groups", help="comma-separated groups for freeze")
    parser.add_argument("--slice", action="append", default=[], help="dir:pin:seal for combine")
    parser.add_argument("--group")
    parser.add_argument("--arm", choices=("A", "B"))
    parser.add_argument("--pinned-cores", action="store_true")
    args = parser.parse_args(argv)
    mode = "pinned-cores" if args.pinned_cores else "strict"
    p = plan_root()
    if args.phase == "v01":
        r = local(args.root or (p / "v01"), p)
        print(json.dumps(run_v01_equivalence(r), indent=2))
        return
    if args.phase == "arm":
        r = local(args.root, p / "t03")
        require(bool(args.group) and bool(args.arm) and not args.pinned_cores, "bad arm args")
        run_arm(r, args.group, args.arm, tool_paths())
        return
    if args.phase == "combine":
        base = p / "t03"
        all_rows, sources, ref = [], [], None
        for raw in args.slice:
            parts = raw.split(":")
            require(len(parts) == 3, f"bad slice {raw}")
            r = local(Path(parts[0]), base)
            require(sha(r / "complete.json") == parts[2], "seal mismatch")
            st = replay(r, parts[1], True, occupancy_mode=mode, check_head=False)
            fr = st["frozen"]
            if ref is None:
                ref = fr
            else:
                for k in ("boot_id", "cpu", "tools"):
                    require(fr[k] == ref[k], f"identity drift on {k}")
            all_rows.extend(st["rows"])
            sources.append(dict(root=r.name, freeze=parts[1], seal=parts[2],
                                groups=list(fr["groups"]), excluded=st["excluded"]))
        s = summarize_rows(all_rows)
        gates = evaluate_gates(s["metrics"])
        print(json.dumps(dict(schema="aac-compile-hotpaths-combined/1", occupancy_mode=mode,
                              sources=sources, gates=gates, **s), indent=2))
        return
    r = local(args.root, p / "t03")
    require((args.phase in ("run", "verify")) == bool(args.pin)
            and (args.phase == "verify") == bool(args.seal), "missing pin or seal")
    if args.phase == "freeze":
        selected = args.groups.split(",") if args.groups else None
        frozen = identity(mode, groups=selected)
        r.mkdir(parents=True, exist_ok=False)
        print(write_json(r / "freeze.json", frozen))
    elif args.phase == "run":
        campaign(r, args.pin, occupancy_mode=mode)
    else:
        require(sha(r / "complete.json") == args.seal, "seal mismatch")
        st = replay(r, args.pin, True, occupancy_mode=mode, check_head=True)
        s = summarize_rows(st["rows"])
        gates = evaluate_gates(s["metrics"])
        print(json.dumps(dict(schema=SCHEMA, occupancy_mode=mode, freeze=args.pin, seal=args.seal,
                              exclusions=st["excluded"], gates=gates, **s), indent=2))


if __name__ == "__main__":
    main()
