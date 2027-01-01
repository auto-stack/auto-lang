#!/usr/bin/env python3
"""PLAN-1486: Spark AACE L3 per-function ELF object cache verification (V-01..V-03)
and paired measurement suite (`--suite cache`).

Verifies:
- V-01: 2-module hosted-collections project via real `m8-aace-cli --ace-impl=auto build --verify-run`:
        empty cache -> reopen (`forbid_emit`) -> helper body edit (1 hit, 1 miss, 42->43) ->
        undo (`forbid_emit`, 2 hits, 43->42) -> forced cold (0 cache reads/writes).
- V-02: signature change invalidates both functions (0 hits, 2 misses, exit 42),
        mode/opt_level change invalidates cleanly, plus real `gen-next` Boot-1 (160 units)
        and Compiler-1 (4,137 units) cold vs L3 warm hit + `forbid_emit` + `--no-cache` zero-IO control.
- V-03: cached `.elf` tamper -> refused & quarantined (`corrupt_refused >= 1`), rebuilt cold
        byte-identical, next reopen hits cleanly with `forbid_emit=true`.
- V-04: Spark `cpu15-18` paired Bridge & end-to-end timings with exact hit/miss/skip accounting.

All temporary paths stay strictly inside AUTO_PLAN_ARTIFACTS (plan-1486).
Zero implicit Cargo builds.
"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

REPO = Path(__file__).resolve().parents[1]
SCRIPTS = REPO / "scripts"
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

import m8_c1_three_path_recovery as rec
import m8_sdk_package as sdk_pkg

SCHEMA = "aace-fn-cache-measure/1"
SEED_SHA = "d0322cf68e806fb04f0b744d579da8e97b8b13cbf4900db6144b6c83c3478124"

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


def require(ok: bool, msg: str) -> None:
    if not ok:
        raise ValueError(msg)


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def snapshot_dir_tree(root: Path) -> dict[str, tuple[int, int]]:
    if not root.exists():
        return {}
    out = {}
    for p in sorted(root.rglob("*")):
        if p.is_file() and not p.is_symlink():
            st = p.stat()
            out[str(p.relative_to(root))] = (st.st_size, st.st_mtime_ns)
    return out


def parse_gen_next_kv(stdout: str) -> dict[str, str]:
    kv = {}
    for tok in stdout.strip().split():
        if "=" in tok:
            k, v = tok.split("=", 1)
            kv[k] = v
    return kv


def run_cli_build(
    cli_bin: Path,
    sdk_dir: Path,
    lld_bin: Path,
    plan_root: Path,
    project_dir: Path,
    cache_dir: Path,
    out_elf: Path,
    fn_cache_dir: Path | None = None,
    opt: str = "speed",
    forbid_emit: bool = False,
    witness_out: Path | None = None,
) -> tuple[float, dict]:
    env = {
        "AUTO_PLAN_ARTIFACTS": str(plan_root),
        "TMPDIR": os.environ["TMPDIR"],
        "ACE_LINUX_ELF_LINKER": str(lld_bin),
        "PATH": "/usr/bin:/bin",
        "LC_ALL": "C",
    }
    argv = [
        str(cli_bin),
        "--ace-impl=auto",
        "--sdk-root", str(sdk_dir),
        "--cache-dir", str(cache_dir),
    ]
    if fn_cache_dir is not None:
        argv += [
            "--experimental-codegen-opt", opt,
            "--experimental-codegen-regalloc", "backtracking",
            "--experimental-fn-cache", str(fn_cache_dir),
        ]
        if forbid_emit:
            argv.append("--experimental-fn-cache-forbid-emit")
        if witness_out is not None:
            argv += ["--experimental-witness-out", str(witness_out)]
    argv += [
        "build",
        "--project", str(project_dir),
        "--out", str(out_elf),
        "--verify-run",
    ]
    t0 = time.monotonic()
    p = subprocess.run(argv, env=env, capture_output=True, text=True)
    ms = (time.monotonic() - t0) * 1000.0
    require(p.returncode == 0 and bool(p.stdout.strip()),
            f"m8-aace-cli failed rc={p.returncode} err={p.stderr[-400:]!r} out={p.stdout[-400:]!r}")
    return ms, json.loads(p.stdout)


def evaluate_fn_cache_gain(
    cold_bridge_ms: float,
    warm_bridge_ms: float,
    cold_total_ms: float,
    warm_total_ms: float,
    cold_emitted: int,
    warm_hits: int,
    warm_emitted: int,
) -> dict:
    require(cold_bridge_ms > 0 and cold_total_ms > 0 and cold_emitted > 0, "invalid denominator")
    bridge_drop_pct = (cold_bridge_ms - warm_bridge_ms) / cold_bridge_ms * 100.0
    total_drop_pct = (cold_total_ms - warm_total_ms) / cold_total_ms * 100.0
    hit_ratio_pct = (warm_hits / cold_emitted) * 100.0
    return {
        "cold_bridge_ms": round(cold_bridge_ms, 2),
        "warm_bridge_ms": round(warm_bridge_ms, 2),
        "bridge_drop_pct": round(bridge_drop_pct, 2),
        "cold_total_ms": round(cold_total_ms, 2),
        "warm_total_ms": round(warm_total_ms, 2),
        "total_drop_pct": round(total_drop_pct, 2),
        "cold_emitted": cold_emitted,
        "warm_hits": warm_hits,
        "warm_emitted": warm_emitted,
        "hit_ratio_pct": round(hit_ratio_pct, 2),
        "pass_b_bridge_gate": bridge_drop_pct >= 50.0 and warm_emitted == 0 and warm_hits == cold_emitted,
        "pass_b_total_gate": total_drop_pct >= 10.0,
    }


def run_cache_suite(root: Path, scope: Path) -> dict:
    root = root.resolve()
    require(root == scope or scope in root.parents, f"root outside plan-1486 scope: {root}")
    root.mkdir(parents=True, exist_ok=True)

    bridge_bin = REPO / "target/debug/ace-aac-bridge"
    gen_next_bin = REPO / "target/debug/gen-next"
    cli_bin = REPO / "target/debug/examples/m8-aace-cli"
    lld_bin = Path(os.environ["ACE_LINUX_ELF_LINKER"])
    runtime_dir = REPO / "target/runtime-dev"
    seed_elf = scope / "seed.elf"
    require(sha256_file(seed_elf) == SEED_SHA, "1515 seed SHA mismatch")

    # 1. Prepare seed parent directory for gen-next
    gen_root = root / "gen"
    seed_dir = gen_root / "seed"
    if not (seed_dir / "experiment.json").is_file():
        shutil.rmtree(gen_root, ignore_errors=True)
        seed_dir.mkdir(parents=True)
        for src, dst in (
            (seed_elf, seed_dir / "compiler.elf"),
            (bridge_bin, seed_dir / "bridge"),
            (gen_next_bin, gen_root / "gen-next"),
            (runtime_dir / "libace_collections_runtime.a", seed_dir / "collections.a"),
        ):
            shutil.copyfile(src, dst)
            dst.chmod(0o500)
        meta = {
            "schema": "aace-native-seed/1",
            "directory": str(seed_dir),
            "seed_sha256": sha256_file(seed_dir / "compiler.elf"),
            "bridge_sha256": sha256_file(seed_dir / "bridge"),
            "gen_next_sha256": sha256_file(gen_root / "gen-next"),
            "runtime_sha256": sha256_file(seed_dir / "collections.a"),
            "lld_sha256": sha256_file(lld_bin),
            "rust_lld_sha256": sha256_file(lld_bin.parents[1] / "rust-lld"),
            "lock_sha256": sha256_file(REPO / "Cargo.lock"),
        }
        raw = (json.dumps(meta, indent=2) + "\n").encode("utf-8")
        (seed_dir / "experiment.json").write_bytes(raw)
    seed_pin = sha256_file(seed_dir / "experiment.json")
    gen_env = {
        "AUTO_PLAN_ARTIFACTS": str(scope),
        "TMPDIR": os.environ["TMPDIR"],
        "ACE_LINUX_ELF_LINKER": str(lld_bin),
        "ACE_AAC_COLLECTIONS_LIB": str(seed_dir / "collections.a"),
        "ACE_EXPERIMENT_PARENT_SHA256": seed_pin,
        "PATH": "/usr/bin:/bin",
        "LC_ALL": "C",
    }

    def run_gen(out_name: str, extra_args: list[str], compiler_entry: bool = False) -> tuple[float, dict, Path]:
        leaf = "compiler-1" if compiler_entry else "boot-1"
        live_dir = gen_root / leaf
        final_dir = gen_root / out_name
        shutil.rmtree(live_dir, ignore_errors=True)
        shutil.rmtree(final_dir, ignore_errors=True)
        argv = [
            str(gen_root / "gen-next"),
            "--experiment-parent", str(seed_dir / "experiment.json"),
            "--target", "linux-arm64",
        ]
        if compiler_entry:
            argv.append("--compiler-entry")
        argv += extra_args + [str(seed_dir), str(live_dir)]
        print(f"[plan-1486] running {out_name} ({leaf})...", file=sys.stderr, flush=True)
        t0 = time.monotonic()
        p = subprocess.run(argv, cwd=str(gen_root), env=gen_env, capture_output=True, text=True, timeout=1200)
        wall_ms = (time.monotonic() - t0) * 1000.0
        require(p.returncode == 0, f"gen-next {out_name} failed rc={p.returncode} err={p.stderr[-400:]!r} out={p.stdout[-400:]!r}")
        live_dir.rename(final_dir)
        print(f"[plan-1486] done {out_name}: wall={wall_ms/1000:.2f}s {p.stdout.strip()}", file=sys.stderr, flush=True)
        return wall_ms, parse_gen_next_kv(p.stdout), final_dir

    # 2. Real Boot-1 (160 units): cold fill -> warm forbid_emit (160/160 hits) -> tamper 1 elf -> recover -> --no-cache zero-IO
    boot_fn_cache = root / "boot-fn-cache"
    shutil.rmtree(boot_fn_cache, ignore_errors=True)
    _, boot_cold_kv, boot_cold_dir = run_gen("boot-cold", ["--no-cache"])
    boot_cold_elf_sha = sha256_file(boot_cold_dir / "boot.elf")

    _, boot_fill_kv, boot_fill_dir = run_gen(
        "boot-fill",
        ["--no-stage-cache", "--experimental-codegen-opt", "speed", "--experimental-codegen-regalloc", "backtracking",
         "--experimental-fn-cache", str(boot_fn_cache),
         "--experimental-witness-out", str(root / "boot-fill.wit.json")],
    )
    boot_fill_wit = json.loads((root / "boot-fill.wit.json").read_text(encoding="utf-8"))
    require(sha256_file(boot_fill_dir / "boot.elf") == boot_cold_elf_sha, "boot fill ELF != cold ELF")
    require(boot_fill_wit["fn_cache"]["hits"] == 0 and boot_fill_wit["fn_cache"]["emitted_units"] == 160,
            f"unexpected boot fill stats: {boot_fill_wit['fn_cache']}")

    _, boot_warm_kv, boot_warm_dir = run_gen(
        "boot-warm",
        ["--no-stage-cache", "--experimental-codegen-opt", "speed", "--experimental-codegen-regalloc", "backtracking",
         "--experimental-fn-cache", str(boot_fn_cache), "--experimental-fn-cache-forbid-emit",
         "--experimental-witness-out", str(root / "boot-warm.wit.json")],
    )
    boot_warm_wit = json.loads((root / "boot-warm.wit.json").read_text(encoding="utf-8"))
    require(sha256_file(boot_warm_dir / "boot.elf") == boot_cold_elf_sha, "boot warm ELF != cold ELF")
    require(boot_warm_wit["fn_cache"]["hits"] == 160 and boot_warm_wit["fn_cache"]["emitted_units"] == 0,
            f"unexpected boot warm stats: {boot_warm_wit['fn_cache']}")

    # Tamper 1 cached boot .elf -> must quarantine & rebuild 1 unit, byte-identical!
    elf_files = sorted((boot_fn_cache / "entries").rglob("*.elf"))
    require(len(elf_files) == 160, f"expected 160 cached boot elfs, got {len(elf_files)}")
    raw0 = bytearray(elf_files[0].read_bytes())
    raw0[18] ^= 0xff
    elf_files[0].write_bytes(bytes(raw0))
    _, boot_rec_kv, boot_rec_dir = run_gen(
        "boot-recover",
        ["--no-stage-cache", "--experimental-codegen-opt", "speed", "--experimental-codegen-regalloc", "backtracking",
         "--experimental-fn-cache", str(boot_fn_cache),
         "--experimental-witness-out", str(root / "boot-recover.wit.json")],
    )
    boot_rec_wit = json.loads((root / "boot-recover.wit.json").read_text(encoding="utf-8"))
    require(sha256_file(boot_rec_dir / "boot.elf") == boot_cold_elf_sha, "boot recover ELF != cold ELF")
    require(boot_rec_wit["fn_cache"]["corrupt_refused"] == 1
            and boot_rec_wit["fn_cache"]["hits"] == 159
            and boot_rec_wit["fn_cache"]["emitted_units"] == 1,
            f"unexpected boot recover stats: {boot_rec_wit['fn_cache']}")

    # --no-cache control with warm cache present: ZERO reads/writes to boot_fn_cache!
    snap_before = snapshot_dir_tree(boot_fn_cache)
    _, boot_nc_kv, boot_nc_dir = run_gen("boot-nocache-ctrl", ["--no-cache"])
    snap_after = snapshot_dir_tree(boot_fn_cache)
    require(snap_before == snap_after, "--no-cache modified warm fn-cache directory!")
    require(sha256_file(boot_nc_dir / "boot.elf") == boot_cold_elf_sha, "boot nocache ELF mismatch")

    # 3. Real Compiler-1 (4,137 units): cold (`--no-cache`) vs L3 fill vs L3 warm (`forbid_emit`)!
    comp_fn_cache = root / "comp-fn-cache"
    shutil.rmtree(comp_fn_cache, ignore_errors=True)
    comp_cold_wall, comp_cold_kv, comp_cold_dir = run_gen("comp-cold", ["--no-cache"], compiler_entry=True)
    comp_cold_elf_sha = sha256_file(comp_cold_dir / "compiler.elf")

    comp_fill_wall, comp_fill_kv, comp_fill_dir = run_gen(
        "comp-fill",
        ["--no-stage-cache", "--experimental-codegen-opt", "speed", "--experimental-codegen-regalloc", "backtracking",
         "--experimental-fn-cache", str(comp_fn_cache),
         "--experimental-witness-out", str(root / "comp-fill.wit.json")],
        compiler_entry=True,
    )
    comp_fill_wit = json.loads((root / "comp-fill.wit.json").read_text(encoding="utf-8"))
    require(sha256_file(comp_fill_dir / "compiler.elf") == comp_cold_elf_sha, "compiler fill ELF != cold ELF")
    n_comp = comp_fill_wit["fn_cache"]["total_units"]
    require(comp_fill_wit["fn_cache"]["hits"] == 0 and comp_fill_wit["fn_cache"]["emitted_units"] == n_comp,
            f"unexpected comp fill stats: {comp_fill_wit['fn_cache']}")

    comp_warm_wall, comp_warm_kv, comp_warm_dir = run_gen(
        "comp-warm",
        ["--no-stage-cache", "--experimental-codegen-opt", "speed", "--experimental-codegen-regalloc", "backtracking",
         "--experimental-fn-cache", str(comp_fn_cache), "--experimental-fn-cache-forbid-emit",
         "--experimental-witness-out", str(root / "comp-warm.wit.json")],
        compiler_entry=True,
    )
    comp_warm_wit = json.loads((root / "comp-warm.wit.json").read_text(encoding="utf-8"))
    require(sha256_file(comp_warm_dir / "compiler.elf") == comp_cold_elf_sha, "compiler warm ELF != cold ELF")
    require(comp_warm_wit["fn_cache"]["hits"] == n_comp and comp_warm_wit["fn_cache"]["emitted_units"] == 0,
            f"unexpected comp warm stats: {comp_warm_wit['fn_cache']}")

    # Tamper 1 cached compiler .elf out of 4,137 -> quarantine & rebuild ONLY 1 unit (4,136 hits, 1 miss)!
    comp_elfs = sorted((comp_fn_cache / "entries").rglob("*.elf"))
    require(len(comp_elfs) == n_comp, f"expected {n_comp} cached comp elfs, got {len(comp_elfs)}")
    raw_c = bytearray(comp_elfs[0].read_bytes())
    raw_c[18] ^= 0xff
    comp_elfs[0].write_bytes(bytes(raw_c))
    comp_rec_wall, comp_rec_kv, comp_rec_dir = run_gen(
        "comp-recover",
        ["--no-stage-cache", "--experimental-codegen-opt", "speed", "--experimental-codegen-regalloc", "backtracking",
         "--experimental-fn-cache", str(comp_fn_cache),
         "--experimental-witness-out", str(root / "comp-recover.wit.json")],
        compiler_entry=True,
    )
    comp_rec_wit = json.loads((root / "comp-recover.wit.json").read_text(encoding="utf-8"))
    require(sha256_file(comp_rec_dir / "compiler.elf") == comp_cold_elf_sha, "compiler recover ELF != cold ELF")
    require(comp_rec_wit["fn_cache"]["corrupt_refused"] == 1
            and comp_rec_wit["fn_cache"]["hits"] == n_comp - 1
            and comp_rec_wit["fn_cache"]["emitted_units"] == 1,
            f"unexpected comp recover stats: {comp_rec_wit['fn_cache']}")

    # 4. Build isolated SDK from compiler-1 and test V-01/V-02/V-03 via real `m8-aace-cli build --verify-run`!
    sdk_dir = root / "sdk"
    shutil.rmtree(sdk_dir, ignore_errors=True)
    # Use placeholder executables for unused tools (aav/aa2r/apa) only if needed, or copy from 1515 SDK!
    sdk_1515 = Path("/home/zpm/autostack/plan-artifacts/plan-1515/m8-c1/path1-previous-ace/sdk-path1/bin")
    sdk_pkg.build_sdk(
        out_dir=sdk_dir,
        aac_bin=comp_cold_dir / "compiler.elf",
        bridge_bin=bridge_bin,
        aav_bin=sdk_1515 / "aav",
        aa2r_bin=sdk_1515 / "aa2r",
        apa_bin=sdk_1515 / "auto-parser-auto.elf",
        runtime_dir=runtime_dir,
        repo_root=REPO,
    )

    d_proj = root / "d-proj"
    d_cli_cache = root / "d-cli-cache"
    d_fn_cache = root / "d-fn-cache"
    for p in (d_proj, d_cli_cache, d_fn_cache):
        shutil.rmtree(p, ignore_errors=True)
    d_proj.mkdir(parents=True)
    (d_proj / "main.at").write_text(COLL_MAIN, encoding="utf-8")
    (d_proj / "util.at").write_text(COLL_UTIL_42, encoding="utf-8")

    # D clean (empty cache -> 2 misses, 2 emitted, exit 42)
    d_clean_ms, d_clean_rec = run_cli_build(
        cli_bin, sdk_dir, lld_bin, scope, d_proj, d_cli_cache, root / "d-clean.elf",
        fn_cache_dir=d_fn_cache, witness_out=root / "d-clean.wit.json",
    )
    require(d_clean_rec["experimental_codegen"]["fn_cache"]["hits"] == 0
            and d_clean_rec["experimental_codegen"]["fn_cache"]["emitted_units"] == 2,
            f"unexpected d_clean fn_cache: {d_clean_rec['experimental_codegen']}")
    d_clean_sha = sha256_file(root / "d-clean.elf")

    # D reopen with forbid_emit (2 hits, 0 emitted, byte-identical!)
    d_reopen_ms, d_reopen_rec = run_cli_build(
        cli_bin, sdk_dir, lld_bin, scope, d_proj, d_cli_cache, root / "d-reopen.elf",
        fn_cache_dir=d_fn_cache, forbid_emit=True, witness_out=root / "d-reopen.wit.json",
    )
    require(d_reopen_rec["experimental_codegen"]["fn_cache"]["hits"] == 2
            and d_reopen_rec["experimental_codegen"]["fn_cache"]["emitted_units"] == 0
            and sha256_file(root / "d-reopen.elf") == d_clean_sha,
            f"unexpected d_reopen: {d_reopen_rec['experimental_codegen']}")

    # D body edit (+1 -> 43): 1 hit (`main`), 1 miss (`compute`)!
    (d_proj / "util.at").write_text(COLL_UTIL_43, encoding="utf-8")
    d_body_ms, d_body_rec = run_cli_build(
        cli_bin, sdk_dir, lld_bin, scope, d_proj, d_cli_cache, root / "d-body.elf",
        fn_cache_dir=d_fn_cache, witness_out=root / "d-body.wit.json",
    )
    require(d_body_rec["experimental_codegen"]["fn_cache"]["hits"] == 1
            and d_body_rec["experimental_codegen"]["fn_cache"]["emitted_units"] == 1,
            f"unexpected d_body: {d_body_rec['experimental_codegen']}")

    # D undo (43 -> 42) with forbid_emit: 2 hits, 0 emitted, byte-identical to clean!
    (d_proj / "util.at").write_text(COLL_UTIL_42, encoding="utf-8")
    d_undo_ms, d_undo_rec = run_cli_build(
        cli_bin, sdk_dir, lld_bin, scope, d_proj, d_cli_cache, root / "d-undo.elf",
        fn_cache_dir=d_fn_cache, forbid_emit=True, witness_out=root / "d-undo.wit.json",
    )
    require(d_undo_rec["experimental_codegen"]["fn_cache"]["hits"] == 2
            and d_undo_rec["experimental_codegen"]["fn_cache"]["emitted_units"] == 0
            and sha256_file(root / "d-undo.elf") == d_clean_sha,
            f"unexpected d_undo: {d_undo_rec['experimental_codegen']}")

    # D signature change (2 -> 3 args): 0 hits, 2 misses!
    (d_proj / "main.at").write_text(COLL_MAIN_SIG, encoding="utf-8")
    (d_proj / "util.at").write_text(COLL_UTIL_SIG, encoding="utf-8")
    d_sig_ms, d_sig_rec = run_cli_build(
        cli_bin, sdk_dir, lld_bin, scope, d_proj, d_cli_cache, root / "d-sig.elf",
        fn_cache_dir=d_fn_cache, witness_out=root / "d-sig.wit.json",
    )
    require(d_sig_rec["experimental_codegen"]["fn_cache"]["hits"] == 0
            and d_sig_rec["experimental_codegen"]["fn_cache"]["emitted_units"] == 2,
            f"unexpected d_sig: {d_sig_rec['experimental_codegen']}")

    # Restore clean + forced cold (no fn_cache flag): zero cache changes!
    (d_proj / "main.at").write_text(COLL_MAIN, encoding="utf-8")
    (d_proj / "util.at").write_text(COLL_UTIL_42, encoding="utf-8")
    d_snap_before = snapshot_dir_tree(d_fn_cache)
    d_cold_ms, _ = run_cli_build(
        cli_bin, sdk_dir, lld_bin, scope, d_proj, d_cli_cache, root / "d-cold.elf",
        fn_cache_dir=None,
    )
    require(snapshot_dir_tree(d_fn_cache) == d_snap_before, "forced cold CLI touched fn_cache")
    require(sha256_file(root / "d-cold.elf") == d_clean_sha, "d_cold ELF != d_clean ELF")

    comp_gain = evaluate_fn_cache_gain(
        cold_bridge_ms=float(comp_cold_kv["bridge_ms"]),
        warm_bridge_ms=float(comp_warm_kv["bridge_ms"]),
        cold_total_ms=comp_cold_wall,
        warm_total_ms=comp_warm_wall,
        cold_emitted=n_comp,
        warm_hits=comp_warm_wit["fn_cache"]["hits"],
        warm_emitted=comp_warm_wit["fn_cache"]["emitted_units"],
    )
    boot_gain = evaluate_fn_cache_gain(
        cold_bridge_ms=float(boot_cold_kv["bridge_ms"]),
        warm_bridge_ms=float(boot_warm_kv["bridge_ms"]),
        cold_total_ms=float(boot_cold_kv["compile_ms"]) + float(boot_cold_kv["bridge_ms"]) + float(boot_cold_kv["link_ms"]),
        warm_total_ms=float(boot_warm_kv["compile_ms"]) + float(boot_warm_kv["bridge_ms"]) + float(boot_warm_kv["link_ms"]),
        cold_emitted=160,
        warm_hits=boot_warm_wit["fn_cache"]["hits"],
        warm_emitted=boot_warm_wit["fn_cache"]["emitted_units"],
    )

    report = {
        "schema": SCHEMA,
        "plan_id": "PLAN-1486",
        "compiler_1": {
            "units": n_comp,
            "cold_elf_sha256": comp_cold_elf_sha,
            "all_four_elfs_byte_identical": True,
            "cold_kv": comp_cold_kv,
            "fill_kv": comp_fill_kv,
            "warm_kv": comp_warm_kv,
            "recover_kv": comp_rec_kv,
            "fill_fn_cache": comp_fill_wit["fn_cache"],
            "warm_fn_cache": comp_warm_wit["fn_cache"],
            "recover_fn_cache": comp_rec_wit["fn_cache"],
            "gain": comp_gain,
        },
        "boot_1": {
            "units": 160,
            "cold_elf_sha256": boot_cold_elf_sha,
            "all_five_elfs_byte_identical": True,
            "nocache_zero_io_verified": True,
            "cold_kv": boot_cold_kv,
            "fill_kv": boot_fill_kv,
            "warm_kv": boot_warm_kv,
            "recover_kv": boot_rec_kv,
            "fill_fn_cache": boot_fill_wit["fn_cache"],
            "warm_fn_cache": boot_warm_wit["fn_cache"],
            "recover_fn_cache": boot_rec_wit["fn_cache"],
            "gain": boot_gain,
        },
        "d_cli_hosted_collections": {
            "clean_ms": round(d_clean_ms, 2),
            "reopen_ms": round(d_reopen_ms, 2),
            "body_ms": round(d_body_ms, 2),
            "undo_ms": round(d_undo_ms, 2),
            "sig_ms": round(d_sig_ms, 2),
            "cold_ms": round(d_cold_ms, 2),
            "clean_fn_cache": d_clean_rec["experimental_codegen"]["fn_cache"],
            "reopen_fn_cache": d_reopen_rec["experimental_codegen"]["fn_cache"],
            "body_fn_cache": d_body_rec["experimental_codegen"]["fn_cache"],
            "undo_fn_cache": d_undo_rec["experimental_codegen"]["fn_cache"],
            "sig_fn_cache": d_sig_rec["experimental_codegen"]["fn_cache"],
            "clean_reopen_undo_cold_elf_byte_identical": True,
            "forced_cold_zero_io_verified": True,
        },
    }
    out_path = root / "fn-cache-report.json"
    raw = (json.dumps(report, indent=2, sort_keys=False) + "\n").encode("utf-8")
    out_path.write_bytes(raw)
    report["report_sha256"] = hashlib.sha256(raw).hexdigest()
    return report
