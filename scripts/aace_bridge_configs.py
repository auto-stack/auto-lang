#!/usr/bin/env python3
"""PLAN-1521: AACE shared Bridge codegen config verification (V-01..V-03) and
Spark paired single-factor D/B measurements (V-04).

All temporary paths stay strictly inside AUTO_PLAN_ARTIFACTS (plan-1521).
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
import m7_bootstrap_verify as boot_verify
import m8_c1_three_path_recovery as rec
import m8_sdk_package as sdk_pkg
import meter

SCHEMA = "aace-bridge-codegen-measure/1"
CPU = [15, 16, 17, 18]
SEED_SHA = "d0322cf68e806fb04f0b744d579da8e97b8b13cbf4900db6144b6c83c3478124"
ALLOWLIST_OPT = ("speed", "none")
ALLOWLIST_REGALLOC = ("backtracking", "single_pass")
HOSTED_CONFIGS = [
    ("speed_bt", "speed", "backtracking"),
    ("none_bt", "none", "backtracking"),
    ("speed_sp", "speed", "single_pass"),
]

# Multi-module hosted-collections consumer cases (all valid builds hit profile 4/6
# `native_hosted_collections`, exercising Bridge's experimental codegen on every build).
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
COLL_DIVZERO = """fn main() int {
    var xs = List<int>.new()
    xs.push(10)
    let z = xs.len() - 1
    return 42 / z
}
"""
COLL_OVERFLOW = """fn main() int {
    var xs = List<int>.new()
    xs.push(2147483647)
    return xs.get(0) + 1
}
"""
SCALAR_42 = """fn main() int {
    return 42
}
"""

# 10-case D batch: 7 hosted-collections builds + 2 rejections + 1 scalar non-applicable control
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

# Group definitions: (armA_cfg, armB_cfg, pair_count)
# Each config is (opt_level, regalloc_algorithm).
GROUP_SPECS = {
    "D_AA": (("speed", "backtracking"), ("speed", "backtracking"), 10),
    "D_OPT": (("speed", "backtracking"), ("none", "backtracking"), 10),
    "D_REG": (("speed", "backtracking"), ("speed", "single_pass"), 10),
    "B_AA": (("speed", "backtracking"), ("speed", "backtracking"), 6),
    "B_OPT": (("speed", "backtracking"), ("none", "backtracking"), 6),
    "B_REG": (("speed", "backtracking"), ("speed", "single_pass"), 6),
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
    expected = REPO.parents[2] / "plan-artifacts/plan-1521"
    require(root == expected and root.resolve(strict=True) == root, "wrong PLAN-1521 root")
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


def elf_size_metrics(elf_path, work_dir):
    """Measure unstripped ELF bytes, .text section bytes, and stripped ELF bytes."""
    unstripped = elf_path.stat().st_size
    text_bytes = 0
    try:
        out = subprocess.check_output(
            ["readelf", "-SW", str(elf_path)], text=True, stderr=subprocess.DEVNULL, timeout=5
        )
        for line in out.splitlines():
            parts = line.split()
            if ".text" in parts:
                idx = parts.index(".text")
                # Format: [Nr] Name Type Addr Off Size ...
                if idx + 4 < len(parts):
                    text_bytes = int(parts[idx + 4], 16)
                    break
    except Exception:
        text_bytes = 0
    stripped_path = work_dir / (elf_path.name + ".stripped")
    stripped = unstripped
    strip_bin = shutil.which("llvm-strip") or shutil.which("strip")
    if strip_bin:
        shutil.copyfile(elf_path, stripped_path)
        p = subprocess.run([strip_bin, "--strip-all", str(stripped_path)],
                           capture_output=True, timeout=5)
        if p.returncode == 0 and stripped_path.is_file():
            stripped = stripped_path.stat().st_size
        if stripped_path.exists():
            stripped_path.unlink()
    return dict(elf_bytes=unstripped, text_bytes=text_bytes, stripped_elf_bytes=stripped)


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
        bridge=REPO / "target/debug/ace-aac-bridge",
        gen_next=REPO / "target/debug/gen-next",
        cli=REPO / "target/debug/examples/m8-aace-cli",
        aa2r_prep=REPO / "target/debug/examples/aace-prepare-aa2r",
        av=REPO / "target/debug/abc-av-run",
        lld=lld,
        rust_lld=lld.parents[1] / "rust-lld",
        runtime_dir=REPO / "target/runtime-dev",
        runtime_triple_dir=REPO / "target/aarch64-unknown-linux-gnu/runtime-dev",
        prep_root=p / "t01",
    )


def prepare_baseline(prep_root, resume=False):
    """T-01: Build baseline Compiler-1, Boot-1, AAV, AA2R, APA, and SDK in $P/t01."""
    pt = tool_paths()
    require(sha(pt["seed"]) == SEED_SHA, "seed SHA mismatch")
    if resume:
        require(prep_root.is_dir(), f"missing prep root for resume: {prep_root}")
    else:
        require(not prep_root.exists(), f"prep root already exists: {prep_root}")
        prep_root.mkdir(parents=True)

    # 1. Prepare 1520-style generation root for gen-next --experiment-parent
    gen_root = prep_root / "generations"
    seed_dir = gen_root / "seed"
    if resume and (seed_dir / "experiment.json").is_file():
        seed_pin = sha(seed_dir / "experiment.json")
    else:
        gen_root.mkdir()
        seed_dir.mkdir()
        for src, dst in (
            (pt["seed"], seed_dir / "compiler.elf"),
            (pt["bridge"], seed_dir / "bridge"),
            (pt["gen_next"], gen_root / "gen-next"),
            (pt["runtime_dir"] / "libace_collections_runtime.a", seed_dir / "collections.a"),
        ):
            shutil.copyfile(src, dst)
            dst.chmod(0o500)
        seed_meta = {
            "schema": "aace-native-seed/1",
            "directory": str(seed_dir),
            "seed_sha256": sha(seed_dir / "compiler.elf"),
            "bridge_sha256": sha(seed_dir / "bridge"),
            "gen_next_sha256": sha(gen_root / "gen-next"),
            "runtime_sha256": sha(seed_dir / "collections.a"),
            "lld_sha256": sha(pt["lld"]),
            "rust_lld_sha256": sha(pt["rust_lld"]),
            "lock_sha256": sha(REPO / "Cargo.lock"),
        }
        seed_pin = write_json(seed_dir / "experiment.json", seed_meta)
        write_json(gen_root / "seed.pin", seed_pin)

    gen_env = {
        "AUTO_PLAN_ARTIFACTS": str(pt["plan"]),
        "TMPDIR": os.environ["TMPDIR"],
        "ACE_LINUX_ELF_LINKER": str(pt["lld"]),
        "ACE_AAC_COLLECTIONS_LIB": str(seed_dir / "collections.a"),
        "ACE_EXPERIMENT_PARENT_SHA256": seed_pin,
        "PATH": "/usr/bin:/bin",
        "LC_ALL": "C",
    }

    # 2. Build baseline Compiler-1 (unmodified default Bridge)
    comp_dir = gen_root / "compiler-1"
    comp_elf = comp_dir / "compiler.elf"
    if resume and (comp_dir / "experiment.json").is_file() and comp_elf.is_file():
        note("prepare: reusing verified baseline compiler-1")
        comp_stdout = "(resumed)"
    else:
        note("prepare: building baseline compiler-1 from 1515 seed")
        p_comp = subprocess.run(
            [str(gen_root / "gen-next"), "--experiment-parent", str(seed_dir / "experiment.json"),
             "--target", "linux-arm64", "--no-cache", "--compiler-entry",
             str(seed_dir), str(comp_dir)],
            cwd=gen_root, env=gen_env, capture_output=True, text=True, check=True, timeout=1200,
        )
        comp_stdout = p_comp.stdout.strip()
        note("prepare: compiler-1:", comp_stdout)
    require(comp_elf.is_file(), "missing compiler-1/compiler.elf")

    # 3. Build baseline Boot-1 (unmodified default Bridge)
    boot_dir = gen_root / "boot-1"
    if resume and (boot_dir / "experiment.json").is_file() and (boot_dir / "boot.elf").is_file():
        note("prepare: reusing verified baseline boot-1")
        boot_stdout = "(resumed)"
    else:
        note("prepare: building baseline boot-1 from 1515 seed")
        p_boot = subprocess.run(
            [str(gen_root / "gen-next"), "--experiment-parent", str(seed_dir / "experiment.json"),
             "--target", "linux-arm64", "--no-cache",
             str(seed_dir), str(boot_dir)],
            cwd=gen_root, env=gen_env, capture_output=True, text=True, check=True, timeout=1200,
        )
        boot_stdout = p_boot.stdout.strip()
        note("prepare: boot-1:", boot_stdout)

    # 4. Prepare AAV, AA2R, and auto-parser-auto (APA) using seed & Direct AC
    tools_dir = prep_root / "sdk-tools"
    if resume and tools_dir.exists():
        shutil.rmtree(tools_dir)
    tools_dir.mkdir()

    note("prepare: building AA2R via aace-prepare-aa2r")
    aa2r_dir = tools_dir / "aa2r"
    aa2r_env = {
        "AUTO_PLAN_ARTIFACTS": str(pt["plan"]),
        "TMPDIR": os.environ["TMPDIR"],
        "ACE_LINUX_ELF_LINKER": str(pt["lld"]),
        "ACE_AAC_COLLECTIONS_LIB": str(seed_dir / "collections.a"),
        "PATH": "/usr/bin:/bin",
        "LC_ALL": "C",
    }
    subprocess.run([str(pt["aa2r_prep"]), str(aa2r_dir)],
                   cwd=REPO, env=aa2r_env, capture_output=True, check=True, timeout=300)
    aa2r_bin = aa2r_dir / "aa2r"
    require(aa2r_bin.is_file(), "missing aa2r binary")

    note("prepare: building AAV from seed")
    aav_src = tools_dir / "aav-src"
    aav_src.mkdir()
    (aav_src / "std").mkdir()
    aav_texts = []
    for fp in sorted((REPO / "aav").rglob("*.at")):
        dst = aav_src / ("main.at" if fp.relative_to(REPO).as_posix() == "aav/driver/aav_main.at" else fp.name)
        dst.write_bytes(fp.read_bytes())
        aav_texts.append(dst.read_text())
    for name, text in rec._collect_reachable_std_modules(aav_texts, REPO).items():
        (aav_src / "std" / f"{name}.at").write_text(text)
    aav_inv = rec._build_inventory(aav_src)
    aav_abc, _ = rec.compile_auto_project(
        seed_dir / "compiler.elf", aav_src, aav_inv,
        tools_dir / "aav.abc", tools_dir / "aav.report.txt", steps=2_000_000_000,
    )
    aav_bin = tools_dir / "aav"
    rec.bridge_and_link_static_elf64(
        aav_abc, pt["bridge"], pt["lld"], seed_dir / "collections.a",
        tools_dir / "aav-link", aav_bin, "app.main",
    )
    require(aav_bin.is_file(), "missing aav binary")

    note("prepare: building auto-parser-auto (APA) from seed")
    apa_src = tools_dir / "apa-src"
    apa_src.mkdir()
    apa_inv = rec.materialize_auto_parser_auto_project(apa_src, REPO.parent / "auto-parser")
    apa_abc, _ = rec.compile_auto_project(
        seed_dir / "compiler.elf", apa_src, apa_inv,
        tools_dir / "apa.abc", tools_dir / "apa.report.txt", steps=2_000_000_000,
    )
    apa_bin = tools_dir / "auto-parser-auto.elf"
    rec.bridge_and_link_static_elf64(
        apa_abc, pt["bridge"], pt["lld"], seed_dir / "collections.a",
        tools_dir / "apa-link", apa_bin, "aac1508.auto-parser-auto",
    )
    require(apa_bin.is_file(), "missing apa binary")

    # 5. Assemble baseline SDK in $P/t01/sdk
    sdk_dir = prep_root / "sdk"
    sdk_res = sdk_pkg.build_sdk(
        sdk_dir, aac_bin=comp_elf, bridge_bin=pt["bridge"], aav_bin=aav_bin,
        aa2r_bin=aa2r_bin, apa_bin=apa_bin, runtime_dir=pt["runtime_dir"], repo_root=REPO,
    )
    val = sdk_pkg.validate_sdk_dir(sdk_dir)
    require(sdk_res["ok"] and val["valid"], "baseline SDK validation failed")

    summary = dict(
        schema="plan-1521-prepare/1",
        commit=git("rev-parse", "HEAD"),
        seed_sha256=SEED_SHA,
        seed_pin=seed_pin,
        compiler_1_sha256=sha(comp_elf),
        compiler_1_sizes=elf_size_metrics(comp_elf, tools_dir),
        compiler_1_stdout=comp_stdout,
        boot_1_sha256=sha(boot_dir / "boot.elf"),
        boot_1_stdout=boot_stdout,
        sdk_digest=val["sdk_digest"],
        bridge_sha256=sha(pt["bridge"]),
        gen_next_sha256=sha(pt["gen_next"]),
        cli_sha256=sha(pt["cli"]),
        runtime_sha256=sha(seed_dir / "collections.a"),
        runtime_triple_sha256=sha(pt["runtime_triple_dir"] / "libace_collections_runtime.a"),
        aav_sha256=sha(aav_bin),
        aa2r_sha256=sha(aa2r_bin),
        apa_sha256=sha(apa_bin),
    )
    pin = write_json(prep_root / "prepare.json", summary)
    note("prepare: complete! sdk_digest=", val["sdk_digest"], "prepare_pin=", pin)
    return summary


def run_cli_case(out_dir, project_dir, cache_dir, sdk_dir, pt, cfg=None,
                 *, witness_out=None, fault_inject=None, verify_run=True):
    """Run one m8-aace-cli --ace-impl=auto build invocation with optional experimental codegen."""
    out_dir.mkdir(parents=True, exist_ok=True)
    elf = out_dir / "app.elf"
    argv = [
        str(pt["cli"]), "--ace-impl=auto", "--sdk-root", str(sdk_dir),
        "--cache-dir", str(cache_dir), "build",
        "--project", str(project_dir), "--out", str(elf),
    ]
    if verify_run:
        argv.append("--verify-run")
    if cfg is not None:
        opt, algo = cfg
        argv.extend(["--experimental-codegen-opt", opt,
                     "--experimental-codegen-regalloc", algo])
    if witness_out is not None:
        argv.extend(["--experimental-witness-out", str(witness_out)])
    if fault_inject is not None:
        argv.extend(["--experimental-fault-inject", fault_inject])
    env = dict(
        ACE_LINUX_ELF_LINKER=str(pt["lld"]),
        TMPDIR=os.environ["TMPDIR"],
        PATH="/usr/bin:/bin",
        LC_ALL="C",
    )
    with chdir(out_dir):
        m, stdout_b, stderr_b = meter.run(argv, env, out_dir / "cli", cancel_after=60)
    meter.validate(m)
    rec_obj = json.loads(stdout_b)
    return m, rec_obj, elf, stderr_b


def run_configs_suite(root):
    """T-03 / --suite configs: End-to-end V-01, V-02, V-03 verification across all configs."""
    pt = tool_paths()
    prep = read_json(pt["prep_root"] / "prepare.json")
    sdk_dir = pt["prep_root"] / "sdk"
    val = sdk_pkg.validate_sdk_dir(sdk_dir)
    require(val["valid"] and val["sdk_digest"] == prep["sdk_digest"], "baseline SDK drift")
    out_root = root / "configs-verify"
    require(not out_root.exists(), f"configs output already exists: {out_root}")
    out_root.mkdir(parents=True)

    report = dict(schema="plan-1521-configs/1", sdk_digest=prep["sdk_digest"],
                  v01={}, v02={}, v03={}, pollution_checks={})

    # --- V-01: Default parity + single-factor configs + 1st-unit fault injection ---
    v01_dir = out_root / "v01"
    v01_dir.mkdir()
    proj_coll = v01_dir / "proj-coll"
    proj_coll.mkdir()
    (proj_coll / "main.at").write_text(COLL_MAIN)
    (proj_coll / "util.at").write_text(COLL_UTIL_42)
    proj_scalar = v01_dir / "proj-scalar"
    proj_scalar.mkdir()
    (proj_scalar / "main.at").write_text(SCALAR_42)

    # Default unmodified runs
    _, def_coll_rec, def_coll_elf, _ = run_cli_case(
        v01_dir / "def-coll", proj_coll, v01_dir / "c-def-coll", sdk_dir, pt, cfg=None)
    require(def_coll_rec["ok"] and def_coll_rec["verify_run_exit_code"] == 42
            and "experimental_codegen" not in def_coll_rec, "default coll failed")
    def_coll_elf_sha = def_coll_rec["elf_sha256"]
    def_coll_abc_sha = def_coll_rec["abc_sha256"]

    _, def_sc_rec, _, _ = run_cli_case(
        v01_dir / "def-scalar", proj_scalar, v01_dir / "c-def-sc", sdk_dir, pt, cfg=None)
    require(def_sc_rec["ok"] and def_sc_rec["verify_run_exit_code"] == 42
            and "experimental_codegen" not in def_sc_rec, "default scalar failed")
    def_sc_elf_sha = def_sc_rec["elf_sha256"]

    cfg_results = {}
    for name, opt, algo in HOSTED_CONFIGS:
        wit_c = v01_dir / f"wit-coll-{name}.json"
        _, r_c, e_c, _ = run_cli_case(
            v01_dir / f"coll-{name}", proj_coll, v01_dir / f"c-coll-{name}", sdk_dir, pt,
            cfg=(opt, algo), witness_out=wit_c)
        require(r_c["ok"] and r_c["verify_run_exit_code"] == 42
                and r_c["abc_sha256"] == def_coll_abc_sha, f"v01 coll {name} failed")
        ec = r_c["experimental_codegen"]
        require(ec["applicable"] is True and ec["opt_level"] == opt
                and ec["regalloc_algorithm"] == algo and ec["mir_rules_version"] == "off"
                and ec["isa_reads"] == ec["collection_units"] >= 2
                and ec["non_applicable_objects"] >= 1, f"v01 coll witness {name} bad")
        wit_obj = read_json(wit_c)
        require(wit_obj["isa_identity"]["opt_level"] == opt
                and wit_obj["isa_identity"]["regalloc_algorithm"] == algo
                and wit_obj["readback"]["isa_reads"] == len(wit_obj["collection_units"]),
                f"v01 witness file mismatch on {name}")
        if (opt, algo) == ("speed", "backtracking"):
            require(r_c["elf_sha256"] == def_coll_elf_sha,
                    "explicit same-value speed+backtracking must match default ELF byte-for-byte")
        else:
            require(r_c["elf_sha256"] != def_coll_elf_sha,
                    f"{name} unexpectedly produced byte-identical ELF to speed+backtracking")
        sizes = elf_size_metrics(e_c, v01_dir)
        cfg_results[name] = dict(
            opt_level=opt, regalloc_algorithm=algo,
            abc_sha256=r_c["abc_sha256"], elf_sha256=r_c["elf_sha256"],
            isa_identity_blake3=ec["isa_identity_blake3"],
            collection_units=ec["collection_units"],
            non_applicable_objects=ec["non_applicable_objects"],
            sizes=sizes,
        )
        # Scalar control with experimental flag must stay non-applicable & byte-identical
        wit_s = v01_dir / f"wit-scalar-{name}.json"
        _, r_s, _, _ = run_cli_case(
            v01_dir / f"sc-{name}", proj_scalar, v01_dir / f"c-sc-{name}", sdk_dir, pt,
            cfg=(opt, algo), witness_out=wit_s)
        require(r_s["ok"] and r_s["verify_run_exit_code"] == 42
                and r_s["elf_sha256"] == def_sc_elf_sha
                and r_s["experimental_codegen"]["applicable"] is False,
                f"v01 scalar control {name} failed")

    # Fault injections at unit index 0 (opt_level & regalloc_algorithm)
    faults = {}
    for fk in ("opt_level", "regalloc_algorithm"):
        f_dir = v01_dir / f"fault-{fk}"
        m_f, r_f, e_f, _ = run_cli_case(
            f_dir, proj_coll, v01_dir / f"c-fault-{fk}", sdk_dir, pt,
            cfg=("speed", "backtracking"), fault_inject=f"{fk}:0")
        require(m_f["rc"] != 0 and r_f["ok"] is False and not e_f.exists()
                and "mn.admit.isa" in r_f["error"]["message"]
                and f"index=0 {fk}:" in r_f["error"]["message"],
                f"v01 fault {fk} not caught at index=0: {r_f}")
        faults[fk] = dict(rc=m_f["rc"], error=r_f["error"])
    report["v01"] = dict(default_coll_elf=def_coll_elf_sha, default_scalar_elf=def_sc_elf_sha,
                         configs=cfg_results, faults=faults)

    # --- V-02: Same-root A -> B -> A switch & CLI flag rejection ---
    v02_dir = out_root / "v02"
    v02_dir.mkdir()
    shared_cache = v02_dir / "shared-cache"
    _, r_a1, _, _ = run_cli_case(v02_dir / "a1", proj_coll, shared_cache, sdk_dir, pt, cfg=("speed", "backtracking"))
    _, r_b1, _, _ = run_cli_case(v02_dir / "b1", proj_coll, shared_cache, sdk_dir, pt, cfg=("none", "backtracking"))
    _, r_a2, _, _ = run_cli_case(v02_dir / "a2", proj_coll, shared_cache, sdk_dir, pt, cfg=("speed", "backtracking"))
    require(r_a1["elf_sha256"] == r_a2["elf_sha256"] == def_coll_elf_sha
            and r_b1["elf_sha256"] != r_a1["elf_sha256"], "v02 A->B->A switch failed")

    # Disallowed allowlist values and non-build subcommands must fail closed (exit 2)
    env_base = dict(ACE_LINUX_ELF_LINKER=str(pt["lld"]), TMPDIR=os.environ["TMPDIR"],
                    PATH="/usr/bin:/bin", LC_ALL="C")
    rejected_cli = {}
    for tag, extra_args in (
        ("bad_opt", ["--ace-impl=auto", "--sdk-root", str(sdk_dir), "--cache-dir", str(v02_dir / "cb"),
                     "build", "--project", str(proj_coll), "--experimental-codegen-opt", "speed_and_size",
                     "--experimental-codegen-regalloc", "backtracking"]),
        ("bad_regalloc", ["--ace-impl=auto", "--sdk-root", str(sdk_dir), "--cache-dir", str(v02_dir / "cb2"),
                          "build", "--project", str(proj_coll), "--experimental-codegen-opt", "speed",
                          "--experimental-codegen-regalloc", "bogus"]),
        ("check_subcmd", ["--ace-impl=auto", "--sdk-root", str(sdk_dir), "--cache-dir", str(v02_dir / "cc"),
                          "check", "--project", str(proj_coll), "--experimental-codegen-opt", "speed",
                          "--experimental-codegen-regalloc", "backtracking"]),
        ("run_subcmd", ["--ace-impl=auto", "--sdk-root", str(sdk_dir), "--cache-dir", str(v02_dir / "cr"),
                        "run", "--project", str(proj_coll), "--experimental-codegen-opt", "speed",
                        "--experimental-codegen-regalloc", "backtracking"]),
        ("race_impl", ["--ace-impl=rust", "check", "--project", str(proj_coll),
                       "--experimental-codegen-opt", "speed",
                       "--experimental-codegen-regalloc", "backtracking"]),
    ):
        p_rej = subprocess.run([str(pt["cli"]), *extra_args], cwd=v02_dir, env=env_base,
                               capture_output=True, text=True, timeout=8)
        rec_rej = json.loads(p_rej.stdout)
        require(p_rej.returncode == 2 and rec_rej["ok"] is False
                and rec_rej["error"]["code"].startswith("aace.experiment/"),
                f"v02 CLI reject {tag} failed: rc={p_rej.returncode} out={rec_rej}")
        rejected_cli[tag] = rec_rej["error"]["code"]
    report["v02"] = dict(aba_same_root_ok=True, a1_elf=r_a1["elf_sha256"],
                         b1_elf=r_b1["elf_sha256"], a2_elf=r_a2["elf_sha256"],
                         rejected_cli=rejected_cli)

    # --- V-03: Semantic parity across all 3 configs + overflow/div-zero/cleanup + non-pollution ---
    v03_dir = out_root / "v03"
    v03_dir.mkdir()
    ref_abcs = {}
    v03_summary = {}
    for arm_name, cfg in [("default", None)] + [(n, (o, a)) for n, o, a in HOSTED_CONFIGS]:
        arm_dir = v03_dir / arm_name
        arm_dir.mkdir()
        batch_rows = run_d_batch(arm_dir / "d-batch", sdk_dir, pt, cfg=cfg)
        # Verify identical ABC across all arms for every case
        for row in batch_rows:
            cname = row["case"]
            if cname not in ref_abcs:
                ref_abcs[cname] = row["abc_sha256"]
            else:
                require(row["abc_sha256"] == ref_abcs[cname],
                        f"v03 ABC drift on {arm_name}/{cname}")
        # Also verify overflow and div-zero trap identically + zero MN-COLL leaks
        trap_results = {}
        for tname, tsrc in (("divzero", COLL_DIVZERO), ("overflow", COLL_OVERFLOW)):
            tproj = arm_dir / f"proj-{tname}"
            tproj.mkdir()
            (tproj / "main.at").write_text(tsrc)
            _, tr, telf, _ = run_cli_case(
                arm_dir / f"out-{tname}", tproj, arm_dir / f"cache-{tname}",
                sdk_dir, pt, cfg=cfg, verify_run=False)
            require(tr["ok"] and telf.is_file(), f"v03 {arm_name}/{tname} build failed")
            run_t = subprocess.run([str(telf)], cwd=arm_dir, env={}, capture_output=True, text=True, timeout=2)
            require(run_t.returncode != 0, f"v03 {arm_name}/{tname} did not trap!")
            rec.b4_verify.assert_zero_mn_coll_leaks(run_t.stderr, f"v03.{arm_name}.{tname}")
            trap_results[tname] = dict(rc=run_t.returncode, abc_sha256=tr["abc_sha256"])
        v03_summary[arm_name] = dict(
            cases=len(batch_rows),
            traps=trap_results,
            hosted_elf_sha256=[r["elf_sha256"] for r in batch_rows if r["case"] == "hosted"][0],
        )
    report["v03"] = v03_summary

    # Verify check, run (AAV), and emit-rust (AA2R) remain completely unpolluted
    pol_dir = out_root / "pollution"
    pol_dir.mkdir()
    for sub, extra, check_fn in (
        ("check", ["check", "--project", str(proj_coll)],
         lambda r: r["ok"] and r["verdict"] == "clean"),
        ("run", ["run", "--project", str(proj_coll)],
         lambda r: r["ok"] and r["aav_result"] == "i32:42" and r["aav_live_allocs"] == 0),
        ("emit-rust", ["emit-rust", "--project", str(proj_scalar), "--out-dir", str(pol_dir / "rs")],
         lambda r: r["ok"] and r["verdict"] == "emitted"),
    ):
        p_sub = subprocess.run(
            [str(pt["cli"]), "--ace-impl=auto", "--sdk-root", str(sdk_dir),
             "--cache-dir", str(pol_dir / f"c-{sub}"), *extra],
            cwd=pol_dir, env=env_base, capture_output=True, text=True, timeout=15,
        )
        r_sub = json.loads(p_sub.stdout)
        require(p_sub.returncode == 0 and check_fn(r_sub) and "experimental_codegen" not in r_sub,
                f"v03 pollution check {sub} failed: {r_sub}")
        report["pollution_checks"][sub] = r_sub["verdict"]

    write_json(out_root / "configs-report.json", report)
    return report


def run_gen_next_configs_suite(root):
    """T-03: Live end-to-end gen-next Boot child verification (V-01/V-02/V-03):
    default parity, all 3 single-factor configs, A->B->A cache isolation,
    1st-unit fault injection (opt_level:0, regalloc_algorithm:0), and
    live stage2-exp key-swap tamper rejection + clean rebuild + reopen hit."""
    pt = tool_paths()
    prep = read_json(pt["prep_root"] / "prepare.json")
    out_root = root / "gen-next-v02"
    require(not out_root.exists(), f"gen-next-v02 already exists: {out_root}")
    out_root.mkdir(parents=True)

    stage1_cache = out_root / "stage1-cache"
    exp_cache = out_root / "exp-cache"
    stage1_cache.mkdir()
    exp_cache.mkdir()
    prep_seed = pt["prep_root"] / "generations/seed"
    base_seed_meta = read_json(prep_seed / "experiment.json")

    def run_boot(tag, opt, algo, *, use_exp_cache=None, fault=None):
        gen_root = out_root / f"run-{tag}"
        gen_root.mkdir()
        seed_dir = gen_root / "seed"
        seed_dir.mkdir()
        for fn in ("compiler.elf", "bridge", "collections.a"):
            shutil.copyfile(prep_seed / fn, seed_dir / fn)
            (seed_dir / fn).chmod(0o500)
        shutil.copyfile(pt["gen_next"], gen_root / "gen-next")
        (gen_root / "gen-next").chmod(0o500)
        seed_meta = dict(base_seed_meta, directory=str(seed_dir), gen_next_sha256=sha(gen_root / "gen-next"))
        seed_pin = write_json(seed_dir / "experiment.json", seed_meta)
        dst = gen_root / "boot-1"
        wit = out_root / f"wit-{tag}.json"
        env = {
            "AUTO_PLAN_ARTIFACTS": str(pt["plan"]),
            "TMPDIR": os.environ["TMPDIR"],
            "ACE_LINUX_ELF_LINKER": str(pt["lld"]),
            "ACE_AAC_COLLECTIONS_LIB": str(seed_dir / "collections.a"),
            "ACE_EXPERIMENT_PARENT_SHA256": seed_pin,
            "ACE_GEN_NEXT_CACHE_DIR": str(stage1_cache),
            "PATH": "/usr/bin:/bin",
            "LC_ALL": "C",
        }
        argv = [
            str(gen_root / "gen-next"),
            "--experiment-parent", str(seed_dir / "experiment.json"),
            "--target", "linux-arm64",
            "--experimental-codegen-opt", opt,
            "--experimental-codegen-regalloc", algo,
            "--experimental-witness-out", str(wit),
        ]
        if use_exp_cache is not None:
            argv.extend(["--experimental-cache-dir", str(use_exp_cache)])
        if fault is not None:
            argv.extend(["--experimental-fault-inject", fault])
        argv.extend([str(seed_dir), str(dst)])
        p = subprocess.run(argv, cwd=gen_root, env=env, capture_output=True, text=True, timeout=1200)
        return p, dst, wit, gen_root

    results = {}
    keys = {}
    base_boot_sha = prep["boot_1_sha256"]
    run_dirs = []
    for name, opt, algo in HOSTED_CONFIGS:
        note("gen-next-configs: running boot", name)
        p, dst, wit, gdir = run_boot(f"boot-{name}", opt, algo, use_exp_cache=exp_cache)
        run_dirs.append(gdir)
        require(p.returncode == 0, f"boot {name} failed rc={p.returncode} err={p.stderr[-400:]}")
        rec_j = read_json(dst / "experiment.json")
        cg = rec_j["codegen_experiment"]
        require(cg["opt_level"] == opt and cg["regalloc_algorithm"] == algo
                and cg["stage2_cache_hit"] is False and cg["collection_units"] > 0,
                f"boot {name} codegen_experiment bad: {cg}")
        wit_j = read_json(wit)
        require(wit_j["status"] == "ok"
                and wit_j["isa_identity"]["opt_level"] == opt
                and wit_j["isa_identity"]["regalloc_algorithm"] == algo
                and wit_j["readback"]["isa_reads"] == len(wit_j["collection_units"]),
                f"boot {name} witness bad")
        if (opt, algo) == ("speed", "backtracking"):
            require(rec_j["image_sha256"] == base_boot_sha,
                    f"boot speed_bt mismatch baseline: {rec_j['image_sha256']} != {base_boot_sha}")
        else:
            require(rec_j["image_sha256"] != base_boot_sha,
                    f"boot {name} unexpectedly identical to baseline")
        keys[name] = cg["stage2_cache_key"]
        results[name] = dict(
            stdout=p.stdout.strip(), image_sha256=rec_j["image_sha256"],
            abc_sha256=rec_j["abc_sha256"], stage2_cache_key=cg["stage2_cache_key"],
            collection_units=cg["collection_units"],
            sizes=elf_size_metrics(dst / "boot.elf", out_root),
        )

    # A -> B -> A revisit speed_bt must hit stage2-exp cache
    note("gen-next-configs: A->B->A reopen speed_bt")
    p_aba, dst_aba, _, gdir = run_boot("boot-aba", "speed", "backtracking", use_exp_cache=exp_cache)
    run_dirs.append(gdir)
    require(p_aba.returncode == 0, f"boot aba failed: {p_aba.stderr[-300:]}")
    rec_aba = read_json(dst_aba / "experiment.json")
    require(rec_aba["codegen_experiment"]["stage2_cache_hit"] is True
            and rec_aba["image_sha256"] == base_boot_sha, "boot aba did not hit stage2-exp cleanly")

    # Fault injections at index=0 (empty fresh exp_cache, hits stage1 cache in <1s)
    faults = {}
    for fk in ("opt_level", "regalloc_algorithm"):
        note("gen-next-configs: fault", fk)
        fc = out_root / f"fault-cache-{fk}"
        fc.mkdir()
        p_f, dst_f, _, gdir = run_boot(f"boot-fault-{fk}", "speed", "backtracking",
                                       use_exp_cache=fc, fault=f"{fk}:0")
        run_dirs.append(gdir)
        require(p_f.returncode != 0 and not (dst_f / "boot.elf").exists()
                and not (dst_f / "experiment.json").exists()
                and "mn.admit.isa" in p_f.stderr and f"index=0 {fk}:" in p_f.stderr,
                f"gen-next fault {fk} not caught cleanly: rc={p_f.returncode} err={p_f.stderr[-400:]}")
        faults[fk] = dict(rc=p_f.returncode, stderr_tail=p_f.stderr.strip().splitlines()[-1])

    # Live cache key-swap tamper: overwrite speed_bt's stage2-exp bundle + meta + ledger with none_bt's
    note("gen-next-configs: live stage2-exp key-swap tamper & rebuild & reopen")
    k_speed, k_none = keys["speed_bt"], keys["none_bt"]
    require(k_speed != k_none, "cache keys collided")
    for suffix in (".bin", ".meta.json"):
        shutil.copyfile(exp_cache / "stage2-exp" / f"{k_none}{suffix}",
                        exp_cache / "stage2-exp" / f"{k_speed}{suffix}")
    shutil.copyfile(exp_cache / "production-ledger" / f"{k_none}.json",
                    exp_cache / "production-ledger" / f"{k_speed}.json")

    p_reb, dst_reb, _, gdir = run_boot("boot-tamper-rebuild", "speed", "backtracking", use_exp_cache=exp_cache)
    run_dirs.append(gdir)
    require(p_reb.returncode == 0, f"tamper rebuild failed: {p_reb.stderr[-400:]}")
    rec_reb = read_json(dst_reb / "experiment.json")
    require("stage2-exp cache-refused" in p_reb.stderr
            and rec_reb["codegen_experiment"]["stage2_cache_hit"] is False
            and rec_reb["image_sha256"] == base_boot_sha,
            f"tamper not refused or wrong rebuild: err={p_reb.stderr[-400:]}")

    p_hit, dst_hit, _, gdir = run_boot("boot-reopen-after-repair", "speed", "backtracking", use_exp_cache=exp_cache)
    run_dirs.append(gdir)
    require(p_hit.returncode == 0, f"reopen after repair failed: {p_hit.stderr[-400:]}")
    rec_hit = read_json(dst_hit / "experiment.json")
    require(rec_hit["codegen_experiment"]["stage2_cache_hit"] is True
            and rec_hit["image_sha256"] == base_boot_sha,
            "reopen after repair did not hit repaired stage2-exp")

    report = dict(
        schema="plan-1521-gen-next-configs/1",
        baseline_boot_1_sha256=base_boot_sha,
        configs=results,
        aba_cache_hit=True,
        faults=faults,
        tamper_key_swap=dict(
            refused_stderr=[l for l in p_reb.stderr.splitlines() if "cache-refused" in l],
            rebuilt_image_sha256=rec_reb["image_sha256"],
            reopen_cache_hit=True,
        ),
    )
    write_json(out_root / "gen-next-configs-report.json", report)
    # Clean heavy generation binaries to keep disk tidy
    for gdir in run_dirs:
        shutil.rmtree(gdir)
    shutil.rmtree(stage1_cache)
    shutil.rmtree(exp_cache)
    return report


def run_d_batch(root, sdk_dir, pt, cfg=None):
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
        m, rec_obj, elf, _ = run_cli_case(out, project, cache, sdk_dir, pt, cfg=cfg, verify_run=True)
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
            row = dict(case=name, rc=m["rc"], ok=False, elf_sha256=None, elf_bytes=0,
                       text_bytes=0, stripped_elf_bytes=0, abc_sha256=None, value=None,
                       isa_reads=0, metrics=m)
        else:
            require(m["rc"] == 0 and rec_obj["ok"] is True and rec_obj["verdict"] == "built"
                    and rec_obj["aace_invocations"] == 2 and rec_obj["elf_static_aarch64"]
                    and rec_obj["verify_run_exit_code"] == expected,
                    f"build failed on {name}: {rec_obj}")
            isa_reads = 0
            if cfg is not None:
                ec = rec_obj.get("experimental_codegen") or {}
                if is_coll:
                    require(ec.get("applicable") is True and ec.get("opt_level") == cfg[0]
                            and ec.get("regalloc_algorithm") == cfg[1]
                            and ec.get("isa_reads", 0) > 0,
                            f"missing collections ISA witness on {name}: {ec}")
                    isa_reads = ec["isa_reads"]
                else:
                    require(ec.get("applicable") is False, f"scalar must be non-applicable on {name}")
            run_p = subprocess.run([str(elf)], cwd=out, capture_output=True, text=True, env={}, timeout=2)
            require(run_p.returncode == expected, f"independent exec mismatch on {name}")
            if is_coll:
                rec.b4_verify.assert_zero_mn_coll_leaks(run_p.stderr, f"d.{name}")
            sizes = elf_size_metrics(elf, out)
            row = dict(case=name, rc=m["rc"], ok=True, elf_sha256=rec_obj["elf_sha256"],
                       abc_sha256=rec_obj["abc_sha256"], value=expected, isa_reads=isa_reads,
                       **sizes, metrics=m)
            elf.unlink()
        t1 = time.monotonic_ns()
        row.update(start_ns=t0, end_ns=t1, ns=t1 - t0)
        rows.append(row)
    shutil.rmtree(root / "edit-cache", ignore_errors=True)
    shutil.rmtree(root / "solo-cache", ignore_errors=True)
    return rows


def parse_gen_next_line(line):
    tag, kind, probe, *pairs = line.strip().split()
    values = dict(item.split("=", 1) for item in pairs)
    require(tag == "experiment" and kind == "compiler" and len(pairs) == 6
            and set(values) == {"compile_ms", "bridge_ms", "link_ms", "probe_ms",
                                "object_bytes", "receipt_sha256"}, f"bad gen-next line: {line}")
    return dict(
        probe=probe,
        compile_ms=int(values["compile_ms"]),
        bridge_ms=int(values["bridge_ms"]),
        link_ms=int(values["link_ms"]),
        probe_ms=int(values["probe_ms"]),
        object_bytes=int(values["object_bytes"]),
        receipt_sha256=values["receipt_sha256"],
    )


def run_b_arm(directory, cfg, pt):
    """Cold gen-next --no-cache Compiler-1 build under experimental codegen cfg,
    followed by fresh SDK build and 4 warm D batches (plus 1 medium generator compile check)."""
    directory.mkdir()
    opt, algo = cfg
    gen_root = directory / "generations"
    gen_root.mkdir()
    seed_dir = gen_root / "seed"
    seed_dir.mkdir()
    prep_seed = pt["prep_root"] / "generations/seed"
    for fn in ("compiler.elf", "bridge", "collections.a"):
        shutil.copyfile(prep_seed / fn, seed_dir / fn)
        (seed_dir / fn).chmod(0o500)
    shutil.copyfile(pt["gen_next"], gen_root / "gen-next")
    (gen_root / "gen-next").chmod(0o500)
    seed_meta = read_json(prep_seed / "experiment.json")
    seed_meta["directory"] = str(seed_dir)
    seed_meta["gen_next_sha256"] = sha(gen_root / "gen-next")
    seed_pin = write_json(seed_dir / "experiment.json", seed_meta)

    comp_dir = gen_root / "compiler-1"
    wit_path = directory / "compiler-1-witness.json"
    env = {
        "AUTO_PLAN_ARTIFACTS": str(pt["plan"]),
        "TMPDIR": os.environ["TMPDIR"],
        "ACE_LINUX_ELF_LINKER": str(pt["lld"]),
        "ACE_AAC_COLLECTIONS_LIB": str(seed_dir / "collections.a"),
        "ACE_EXPERIMENT_PARENT_SHA256": seed_pin,
        "PATH": "/usr/bin:/bin",
        "LC_ALL": "C",
    }
    argv = [
        str(gen_root / "gen-next"),
        "--experiment-parent", str(seed_dir / "experiment.json"),
        "--target", "linux-arm64", "--no-cache", "--compiler-entry",
        "--experimental-codegen-opt", opt,
        "--experimental-codegen-regalloc", algo,
        "--experimental-witness-out", str(wit_path),
        str(seed_dir), str(comp_dir),
    ]
    t0 = time.monotonic_ns()
    with chdir(gen_root):
        m_gen, stdout_b, stderr_b = meter.run(argv, env, directory / "gen-next", cancel_after=1200)
    meter.validate(m_gen)
    require(not m_gen["cancelled"] and m_gen["rc"] == 0,
            f"gen-next failed rc={m_gen['rc']} stderr={stderr_b[-400:]!r}")
    parsed = parse_gen_next_line(stdout_b.decode("utf-8"))
    exp_receipt = read_json(comp_dir / "experiment.json")
    cg = exp_receipt["codegen_experiment"]
    require(cg["opt_level"] == opt and cg["regalloc_algorithm"] == algo
            and cg["stage2_cache_hit"] is False and cg["collection_units"] > 3000,
            f"gen-next codegen_experiment mismatch: {cg}")
    wit = read_json(wit_path)
    require(wit["status"] == "ok" and wit["isa_identity"]["opt_level"] == opt
            and wit["isa_identity"]["regalloc_algorithm"] == algo
            and wit["readback"]["isa_reads"] == len(wit["collection_units"]),
            "gen-next witness verification failed")
    comp_elf = comp_dir / "compiler.elf"
    sizes = elf_size_metrics(comp_elf, directory)

    # Assemble fresh SDK using the newly built compiler-1 and prebuilt AAV/AA2R/APA
    t_sdk0 = time.monotonic_ns()
    sdk_dir = directory / "sdk"
    tdir = pt["prep_root"] / "sdk-tools"
    sdk_res = sdk_pkg.build_sdk(
        sdk_dir, aac_bin=comp_elf, bridge_bin=pt["bridge"],
        aav_bin=tdir / "aav", aa2r_bin=tdir / "aa2r/aa2r", apa_bin=tdir / "auto-parser-auto.elf",
        runtime_dir=pt["runtime_dir"], repo_root=REPO,
    )
    require(sdk_res["ok"] and sdk_pkg.validate_sdk_dir(sdk_dir)["valid"], "fresh B SDK failed")
    t1 = time.monotonic_ns()

    # 4 warm D batches using the newly built compiler-1 (with matching experimental cfg)
    batches = []
    for i in range(4):
        batches.append(run_d_batch(directory / f"batch{i}", sdk_dir, pt, cfg=cfg))
    t2 = time.monotonic_ns()

    # Cleanup heavy binaries to keep disk bounded (retain witness & receipt summaries)
    shutil.rmtree(sdk_dir)
    shutil.rmtree(gen_root)
    return dict(
        start=t0, after_build=t1, end=t2,
        cold_ns=t1 - t0, sdk_ns=t1 - t_sdk0,
        cold_plus_1_ns=batches[0][-1]["end_ns"] - t0,
        cold_plus_4_ns=batches[3][-1]["end_ns"] - t0,
        warm_ns=[b[-1]["end_ns"] - b[0]["start_ns"] for b in batches],
        gen_metrics=m_gen,
        compile_ms=parsed["compile_ms"],
        bridge_ms=parsed["bridge_ms"],
        link_ms=parsed["link_ms"],
        probe_ms=parsed["probe_ms"],
        object_bytes=parsed["object_bytes"],
        abc_sha256=exp_receipt["abc_sha256"],
        elf_sha256=exp_receipt["image_sha256"],
        isa_identity_blake3=cg["isa_identity_blake3"],
        collection_units=cg["collection_units"],
        non_applicable_objects=cg["non_applicable_objects"],
        **sizes,
        batches=batches,
    )


class PlanWindow:
    """Single-instance lease and 500ms observer for PLAN-1521, reusing 1520 Observer."""
    def __init__(self, root, mode="strict"):
        require(mode in occupancy.MODES, f"unknown occupancy mode: {mode!r}")
        self.root = Path(root)
        self.mode = mode
        self.lock = self.worker = None
        self.ready = False

    def __enter__(self):
        p = plan_root()
        require(self.root.is_relative_to(p / "t04") and self.root.resolve() == self.root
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

        self.worker = threading.Thread(target=observe, name="spark-1521")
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
    prep = read_json(pt["prep_root"] / "prepare.json")
    sdk_dir = pt["prep_root"] / "sdk"
    val = sdk_pkg.validate_sdk_dir(sdk_dir)
    require(val["valid"] and val["sdk_digest"] == prep["sdk_digest"], "baseline SDK drift")
    cpu = Path("/sys/devices/system/cpu")
    require(sorted(os.sched_getaffinity(0)) == CPU and os.uname().machine == "aarch64",
            "run on Spark with taskset -c 15-18")
    require(Path.cwd() == REPO and git("branch", "--show-current") == "plan-1521-dev"
            and not git("status", "--porcelain"), "freeze a clean PLAN-1521 branch")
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
        prepare_sha256=sha(pt["prep_root"] / "prepare.json"),
        tools=dict(
            seed=SEED_SHA,
            bridge=sha(pt["bridge"]),
            gen_next=sha(pt["gen_next"]),
            cli=sha(pt["cli"]),
            lld=sha(pt["lld"]),
            rust_lld=sha(pt["rust_lld"]),
            runtime=sha(pt["runtime_dir"] / "libace_collections_runtime.a"),
            runtime_triple=sha(pt["runtime_triple_dir"] / "libace_collections_runtime.a"),
            sdk=val["sdk_digest"],
            lock=sha(REPO / "Cargo.lock"),
        ),
        groups={g: dict(A=list(GROUP_SPECS[g][0]), B=list(GROUP_SPECS[g][1]),
                        pairs=GROUP_SPECS[g][2]) for g in selected},
        d_cases=D_CASE_NAMES,
    )


def run_arm(directory, group, arm, pt):
    cfg_a, cfg_b, _ = GROUP_SPECS[group]
    cfg = cfg_a if arm == "A" else cfg_b
    if group.startswith("D_"):
        directory.mkdir()
        t0 = time.monotonic_ns()
        batches = [run_d_batch(directory / "batch0", pt["prep_root"] / "sdk", pt, cfg=cfg)]
        t1 = time.monotonic_ns()
        row = dict(start=t0, end=t1, cfg=list(cfg), batches=batches)
    elif group.startswith("B_"):
        row = run_b_arm(directory, cfg, pt)
        row["cfg"] = list(cfg)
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
    extra_buckets = defaultdict(lambda: {"A": [], "B": []})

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
                if item["ok"]:
                    extra_buckets[f"{g}/{item['case']}/elf_bytes"][a].append(item["elf_bytes"])
                    extra_buckets[f"{g}/{item['case']}/text_bytes"][a].append(item["text_bytes"])
                    extra_buckets[f"{g}/{item['case']}/stripped_elf_bytes"][a].append(item["stripped_elf_bytes"])
        elif g.startswith("B_"):
            m = row["gen_metrics"]
            all_m = [m] + [it["metrics"] for b in row["batches"] for it in b]
            b1_m = [m] + [it["metrics"] for it in row["batches"][0]]
            push(f"{g}/cold", pair_num, a, row["cold_ns"], m["tree_peak_kib"], m["kernel_maxrss_kib"])
            push(f"{g}/bridge", pair_num, a, row["bridge_ms"] * 1_000_000, m["tree_peak_kib"], m["kernel_maxrss_kib"])
            push(f"{g}/compile", pair_num, a, row["compile_ms"] * 1_000_000, m["tree_peak_kib"], m["kernel_maxrss_kib"])
            push(f"{g}/link", pair_num, a, row["link_ms"] * 1_000_000, m["tree_peak_kib"], m["kernel_maxrss_kib"])
            push(f"{g}/cold_plus_1", pair_num, a, row["cold_plus_1_ns"],
                 max(x["tree_peak_kib"] for x in b1_m), max(x["kernel_maxrss_kib"] for x in b1_m))
            push(f"{g}/cold_plus_4", pair_num, a, row["cold_plus_4_ns"],
                 max(x["tree_peak_kib"] for x in all_m), max(x["kernel_maxrss_kib"] for x in all_m))
            for idx, b in enumerate(row["batches"], 1):
                bm = [it["metrics"] for it in b]
                push(f"{g}/warm_{idx}", pair_num, a, row["warm_ns"][idx - 1],
                     max(x["tree_peak_kib"] for x in bm), max(x["kernel_maxrss_kib"] for x in bm))
            for fld in ("object_bytes", "elf_bytes", "text_bytes", "stripped_elf_bytes"):
                extra_buckets[f"{g}/{fld}"][a].append(row[fld])

    summary = {}
    for key, obs in sorted(buckets.items()):
        group = key.split("/", 1)[0]
        summary[key] = dict(
            wall=stats.paired(obs, GROUP_SPECS[group][2]),
            tree_peak_kib=stats.summarize(rss_buckets[key], unit="KiB"),
            kernel_maxrss_kib=stats.summarize(kmax_buckets[key], unit="KiB"),
        )
    sizes = {}
    for key, val in sorted(extra_buckets.items()):
        sizes[key] = dict(A=val["A"][0] if val["A"] else 0,
                          B=val["B"][0] if val["B"] else 0,
                          A_all_equal=len(set(val["A"])) <= 1,
                          B_all_equal=len(set(val["B"])) <= 1)
    return dict(metrics=summary, sizes=sizes)


def evaluate_factor_decisions(summary_metrics):
    """Evaluate D (P90 >=15% drop & >noise) and B (cold_plus_1/4 P50 >=10% drop & >noise) per factor."""
    decisions = {}
    for factor, d_grp, b_grp in (("opt_level", "D_OPT", "B_OPT"), ("regalloc", "D_REG", "B_REG")):
        d_res = None
        if f"{d_grp}/body" in summary_metrics and "D_AA/body" in summary_metrics:
            aa = summary_metrics["D_AA/body"]["wall"]
            ab = summary_metrics[f"{d_grp}/body"]["wall"]
            aa_p90_floor = max(abs(aa["p90_delta_pct"]), aa["A"]["mad_pct"], aa["B"]["mad_pct"])
            gain_p90 = -ab["p90_delta_pct"]
            noise_p90 = max(aa_p90_floor, ab["A"]["mad_pct"], ab["B"]["mad_pct"])
            rss_reg = summary_metrics[f"{d_grp}/body"]["tree_peak_kib"]["p50_delta_pct"]
            d_res = dict(
                gain_p90_pct=gain_p90, noise_p90_pct=noise_p90, rss_delta_pct=rss_reg,
                recommend=bool(gain_p90 >= 15.0 and gain_p90 > noise_p90 and rss_reg <= 5.0),
            )
        b_res = None
        if f"{b_grp}/cold_plus_1" in summary_metrics and "B_AA/cold_plus_1" in summary_metrics:
            aa1 = summary_metrics["B_AA/cold_plus_1"]["wall"]
            ab1 = summary_metrics[f"{b_grp}/cold_plus_1"]["wall"]
            aa4 = summary_metrics["B_AA/cold_plus_4"]["wall"]
            ab4 = summary_metrics[f"{b_grp}/cold_plus_4"]["wall"]
            g1 = -ab1["p50_delta_pct"]
            n1 = max(aa1["p50_floor_pct"], ab1["A"]["mad_pct"], ab1["B"]["mad_pct"])
            g4 = -ab4["p50_delta_pct"]
            n4 = max(aa4["p50_floor_pct"], ab4["A"]["mad_pct"], ab4["B"]["mad_pct"])
            rss_reg = summary_metrics[f"{b_grp}/cold"]["tree_peak_kib"]["p50_delta_pct"]
            b_res = dict(
                cold_plus_1_gain_pct=g1, cold_plus_1_noise_pct=n1,
                cold_plus_4_gain_pct=g4, cold_plus_4_noise_pct=n4,
                bridge_delta_pct=summary_metrics[f"{b_grp}/bridge"]["wall"]["p50_delta_pct"],
                warm1_delta_pct=summary_metrics[f"{b_grp}/warm_1"]["wall"]["p50_delta_pct"],
                rss_delta_pct=rss_reg,
                recommend_batch_1=bool(g1 >= 10.0 and g1 > n1 and rss_reg <= 5.0),
                recommend_batch_4=bool(g4 >= 10.0 and g4 > n4 and rss_reg <= 5.0),
            )
        decisions[factor] = dict(D=d_res, B=b_res)
    return decisions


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
        wall_slack = max(15_000_000, int((last - begin) * 0.002))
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
    parser.add_argument("phase", choices=("prepare", "configs", "gen-next-configs", "freeze", "run", "verify", "combine", "arm"))
    parser.add_argument("--root", type=Path)
    parser.add_argument("--pin")
    parser.add_argument("--seal")
    parser.add_argument("--groups", help="comma-separated groups for freeze")
    parser.add_argument("--slice", action="append", default=[], help="dir:pin:seal for combine")
    parser.add_argument("--group")
    parser.add_argument("--arm", choices=("A", "B"))
    parser.add_argument("--pinned-cores", action="store_true")
    parser.add_argument("--resume", action="store_true")
    args = parser.parse_args(argv)
    mode = "pinned-cores" if args.pinned_cores else "strict"
    p = plan_root()
    if args.phase == "prepare":
        r = local(args.root or (p / "t01"), p)
        print(json.dumps(prepare_baseline(r, resume=args.resume), indent=2))
        return
    if args.phase == "configs":
        r = local(args.root or (p / "t03"), p)
        print(json.dumps(run_configs_suite(r), indent=2))
        return
    if args.phase == "gen-next-configs":
        r = local(args.root or (p / "t03"), p)
        print(json.dumps(run_gen_next_configs_suite(r), indent=2))
        return
    if args.phase == "arm":
        r = local(args.root, p / "t04")
        require(bool(args.group) and bool(args.arm) and not args.pinned_cores, "bad arm args")
        run_arm(r, args.group, args.arm, tool_paths())
        return
    if args.phase == "combine":
        base = p / "t04"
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
                for k in ("boot_id", "cpu", "prepare_sha256", "tools"):
                    require(fr[k] == ref[k], f"identity drift on {k}")
            all_rows.extend(st["rows"])
            sources.append(dict(root=r.name, freeze=parts[1], seal=parts[2],
                                groups=list(fr["groups"]), excluded=st["excluded"]))
        s = summarize_rows(all_rows)
        dec = evaluate_factor_decisions(s["metrics"])
        print(json.dumps(dict(schema="aace-bridge-codegen-combined/1", occupancy_mode=mode,
                              sources=sources, decisions=dec, **s), indent=2))
        return
    r = local(args.root, p / "t04")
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
        dec = evaluate_factor_decisions(s["metrics"])
        print(json.dumps(dict(schema=SCHEMA, occupancy_mode=mode, freeze=args.pin, seal=args.seal,
                              exclusions=st["excluded"], decisions=dec, **s), indent=2))


if __name__ == "__main__":
    main()
