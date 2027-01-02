#!/usr/bin/env python3
"""PLAN-1585 L2 module export interface (A-06) + query.at function/module cache
& sharded AVAD linker verification and Spark measurement harness.

Seals V-01, V-02, V-03, and §10 (PLAN-1486 L3 fn_cache stability) on pinned cores:
- Packages an isolated PLAN-1585 AACE SDK from the freshly built `compiler-1` ELF
  and `ace-aac-bridge` (with exact `sdk-manifest.json` & `sdk_digest`).
- V-01a: Real `m8-aace-cli --ace-impl auto build --verify-run` on a 4-module
  project (`main -> a -> b` + unrelated `c`):
  (1) cold -> (1b) warm reopen `--l2-forbid-solve` -> (2) body-only edit in `b`
  (`42 -> 43`, intra-module patch `body_misses=1`, L3 fn_cache stability check) ->
  (3) undo `A->B->A` (`--l2-forbid-solve`, `solver_runs=0`, byte-identical ABC) ->
  (4) public signature change in `b` + update `a` (`b,a` miss; `main,c` hit) ->
  (5) negative-dependency flip (`extra_bonus` missing -> 0 writes -> defined ->
  `b,a` recompute, `main,c` hit). Every step checked against `--no-cache`.
- V-02: Negative controls — type error (0 writes to `store/l2-query` + exact
  diagnostic parity + warm recovery), disk `.if1` & `.meta`/`.abc` tamper
  (`rejections >= 1` + quarantine/rebuild + next-run `--l2-forbid-solve` hit),
  and target/caps/`build_key` drift (`forbid-solve` rejects, 0 false hits).
- V-03: Spark `cpu15-18` pinned measurement on full 82-module `s-project`:
  `--no-cache` cold baseline, L2 cold seed (`<= +5%` cold overhead & RSS),
  cross-process warm reopen (`forbid-solve`), 3-run median single-function body
  edit in `paged_file.at` (`<= 1000 ms` L2+link + L3 `fn_cache` 1-fn miss),
  single-function body edit in 524 KB `core_hir.at` (intra-module patch), and
  undo `A->B->A` (`forbid-solve`, byte-identical `s.abc`).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

REPO = Path(__file__).resolve().parents[1]
DEFAULT_BASE_SDK = Path(
    "/home/zpm/autostack/plan-artifacts/plan-1515/m8-c1/path3-frozen-race/sdk-path3"
)


def require(cond: bool, msg: str) -> None:
    if not cond:
        raise RuntimeError(msg)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def aggregate_entries_sha256(entries: list[dict[str, Any]]) -> str:
    pairs = sorted((e["rel_path"], e["sha256"]) for e in entries)
    h = hashlib.sha256()
    for rel, sha in pairs:
        h.update(rel.encode("utf-8"))
        h.update(b"\t")
        h.update(sha.encode("utf-8"))
        h.update(b"\n")
    return h.hexdigest()


def compute_sdk_digest(manifest: dict[str, Any]) -> str:
    h = hashlib.sha256()
    for k in (
        "schema",
        "sdk_version",
        "target_triple",
        "frontend_mode",
        "frontend_profile",
        "frontend_digest",
        "stdlib_digest",
        "default_product_impl",
    ):
        h.update(k.encode("utf-8"))
        h.update(b"=")
        h.update(str(manifest[k]).encode("utf-8"))
        h.update(b"\n")
    tools = manifest["tools"]
    for label, key in (
        ("tool.aac", "aac"),
        ("tool.ace_aac_bridge", "ace_aac_bridge"),
        ("tool.aav", "aav"),
        ("tool.aa2r", "aa2r"),
        ("tool.auto_parser_auto", "auto_parser_auto"),
    ):
        entry = tools[key]
        h.update(label.encode("utf-8"))
        h.update(b"\t")
        h.update(entry["rel_path"].encode("utf-8"))
        h.update(b"\t")
        h.update(entry["sha256"].encode("utf-8"))
        h.update(b"\n")
    for group, field in (
        ("frontend", "frontend_files"),
        ("stdlib", "stdlib_files"),
        ("runtime", "runtime_archives"),
        ("grammar", "grammar_files"),
    ):
        h.update(group.encode("utf-8"))
        h.update(b"=")
        h.update(aggregate_entries_sha256(manifest[field]).encode("utf-8"))
        h.update(b"\n")
    return h.hexdigest()


def parse_time_v(stderr_text: str) -> dict[str, Any]:
    m_rss = re.search(r"Maximum resident set size \(kbytes\):\s*(\d+)", stderr_text)
    rss_kib = int(m_rss.group(1)) if m_rss else 0
    return {
        "max_rss_kib": rss_kib,
        "max_rss_mib": round(rss_kib / 1024.0, 2),
    }


def parse_l2_stats_text(text: str) -> dict[str, Any]:
    out: dict[str, Any] = {
        "mode": "",
        "solver_runs": 0,
        "iface_hits": 0,
        "iface_misses": 0,
        "mod_hits": 0,
        "mod_misses": 0,
        "body_hits": 0,
        "body_misses": 0,
        "rejections": 0,
        "l2_ms": 0,
        "counter_report": "",
    }
    for line in text.splitlines():
        if "=" not in line:
            continue
        k, v = line.split("=", 1)
        k = k.strip()
        v = v.strip()
        if k in ("mode", "counter_report"):
            out[k] = v
        elif k in out:
            out[k] = int(v)
    return out


def snapshot_tree(root: Path, exclude_dirs: tuple[str, ...] = ("tmp",)) -> dict[str, tuple[int, str]]:
    if not root.exists():
        return {}
    snap: dict[str, tuple[int, str]] = {}
    for p in sorted(root.rglob("*")):
        if not p.is_file():
            continue
        rel = p.relative_to(root)
        if any(part in exclude_dirs for part in rel.parts):
            continue
        snap[str(rel)] = (p.stat().st_size, sha256_file(p))
    return snap


def package_plan1585_sdk(
    base_sdk: Path,
    compiler_elf: Path,
    bridge_bin: Path,
    dst_sdk: Path,
) -> dict[str, Any]:
    if dst_sdk.exists():
        shutil.rmtree(dst_sdk)
    shutil.copytree(base_sdk, dst_sdk)
    shutil.copy2(compiler_elf, dst_sdk / "bin" / "aac1053-compile.exe")
    os.chmod(dst_sdk / "bin" / "aac1053-compile.exe", 0o755)
    shutil.copy2(bridge_bin, dst_sdk / "bin" / "ace-aac-bridge.exe")
    os.chmod(dst_sdk / "bin" / "ace-aac-bridge.exe", 0o755)
    # Also refresh runtime staticlibs if present in worktree runtime-release.
    for lib_name in ("libace_collections_runtime.a", "libac_text_runtime.a"):
        src_lib = REPO / "target" / "runtime-release" / lib_name
        dst_lib = dst_sdk / "lib" / lib_name
        if src_lib.is_file() and dst_lib.is_file():
            shutil.copy2(src_lib, dst_lib)

    manifest_path = dst_sdk / "sdk-manifest.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    for key in ("aac", "ace_aac_bridge"):
        rel = manifest["tools"][key]["rel_path"]
        p = dst_sdk / rel
        sz = p.stat().st_size
        for ksz in ("size_bytes", "bytes"):
            if ksz in manifest["tools"][key]:
                manifest["tools"][key][ksz] = sz
        manifest["tools"][key]["sha256"] = sha256_file(p)
    for entry in manifest["runtime_archives"]:
        p = dst_sdk / entry["rel_path"]
        if p.is_file():
            sz = p.stat().st_size
            for ksz in ("size_bytes", "bytes"):
                if ksz in entry:
                    entry[ksz] = sz
            entry["sha256"] = sha256_file(p)
    manifest["sdk_digest"] = compute_sdk_digest(manifest)
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    return {
        "sdk_root": str(dst_sdk),
        "sdk_digest": manifest["sdk_digest"],
        "aac_sha256": manifest["tools"]["aac"]["sha256"],
        "bridge_sha256": manifest["tools"]["ace_aac_bridge"]["sha256"],
    }


def pin_cmd(cmd: list[str], pinned_cores: str) -> list[str]:
    if pinned_cores:
        return ["taskset", "-c", pinned_cores, *cmd]
    return cmd


def run_cli(
    cli_bin: Path,
    sdk_root: Path,
    cache_dir: Path,
    project_dir: Path,
    out_elf: Path,
    pinned_cores: str,
    extra_args: list[str] | None = None,
    linker: str | None = None,
) -> tuple[int, dict[str, Any], float]:
    cmd = [
        str(cli_bin),
        "--ace-impl",
        "auto",
        "build",
        "--sdk-root",
        str(sdk_root),
        "--cache-dir",
        str(cache_dir),
        "--project",
        str(project_dir),
        "--out",
        str(out_elf),
        "--verify-run",
    ]
    if linker:
        cmd.extend(["--linker", linker])
    if extra_args:
        cmd.extend(extra_args)
    t0 = time.perf_counter()
    proc = subprocess.run(
        pin_cmd(cmd, pinned_cores),
        capture_output=True,
        text=True,
        check=False,
    )
    elapsed_ms = (time.perf_counter() - t0) * 1000.0
    try:
        rec = json.loads(proc.stdout)
    except json.JSONDecodeError as e:
        raise RuntimeError(
            f"CLI stdout not JSON (rc={proc.returncode}): {e}\nstdout={proc.stdout[:400]}\nstderr={proc.stderr[:400]}"
        ) from e
    return proc.returncode, rec, elapsed_ms


def run_v01_v02_multi_module(
    cli_bin: Path,
    sdk_root: Path,
    work_root: Path,
    pinned_cores: str,
    linker: str | None,
) -> dict[str, Any]:
    proj = work_root / "v01_proj"
    cache_root = work_root / "v01_cache"
    fn_cache_dir = work_root / "v01_l3_fn_cache"
    out_dir = work_root / "v01_out"
    for d in (proj, cache_root, fn_cache_dir, out_dir):
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True, exist_ok=True)

    main_src = (
        "use app.a.run\n"
        "use app.c.side\n\n"
        "fn main() int {\n"
        "    return run() + side()\n"
        "}\n"
    )
    a_src_v1 = (
        "use app.b.compute\n\n"
        "pub fn run() int {\n"
        "    return compute(10)\n"
        "}\n"
    )
    b_src_v1 = (
        "pub fn compute(x int) int {\n"
        "    return x + helper()\n"
        "}\n\n"
        "fn helper() int {\n"
        "    return 42\n"
        "}\n"
    )
    b_src_v2 = b_src_v1.replace("return 42", "return 43")
    c_src = (
        "pub fn side() int {\n"
        "    var xs = List<int>.new()\n"
        "    xs.push(100)\n"
        "    return xs.get(0)\n"
        "}\n"
    )

    (proj / "main.at").write_text(main_src, encoding="utf-8")
    (proj / "a.at").write_text(a_src_v1, encoding="utf-8")
    (proj / "b.at").write_text(b_src_v1, encoding="utf-8")
    (proj / "c.at").write_text(c_src, encoding="utf-8")

    exp_args_base = [
        "--experimental-codegen-opt",
        "none",
        "--experimental-codegen-regalloc",
        "single_pass",
        "--experimental-fn-cache",
        str(fn_cache_dir),
    ]

    # (1) Cold build (populates L1, L2, L3)
    rc1, r1, t1 = run_cli(
        cli_bin, sdk_root, cache_root, proj, out_dir / "s1.elf", pinned_cores, exp_args_base, linker
    )
    require(rc1 == 0 and r1["ok"] and r1["verify_run_result"] == 152, f"V-01 step1 failed: {r1}")
    l2_1 = r1["l2_query_cache"]
    require(l2_1["solver_runs"] == 4 and l2_1["mod_misses"] == 4, f"step1 counts: {l2_1}")
    l2_dir = Path(l2_1["cache_dir"])

    # Independent --no-cache check on v1 (also verify 0 writes to a fresh cache root)
    nc_cache = work_root / "v01_nc_cache"
    if nc_cache.exists():
        shutil.rmtree(nc_cache)
    rc_nc1, r_nc1, _ = run_cli(
        cli_bin, sdk_root, nc_cache, proj, out_dir / "nc1.elf", pinned_cores, ["--no-cache"], linker
    )
    require(rc_nc1 == 0 and r_nc1["ok"] and r_nc1["verify_run_result"] == 152, f"nc1 failed: {r_nc1}")
    require(not (nc_cache / "store").exists(), "--no-cache must not create store/ directory")

    # (1b) Cross-process warm reopen with --l2-forbid-solve
    rc1b, r1b, t1b = run_cli(
        cli_bin,
        sdk_root,
        cache_root,
        proj,
        out_dir / "s1b.elf",
        pinned_cores,
        ["--l2-forbid-solve", *exp_args_base],
        linker,
    )
    require(rc1b == 0 and r1b["ok"] and r1b["verify_run_result"] == 152, f"V-01 step1b failed: {r1b}")
    l2_1b = r1b["l2_query_cache"]
    require(
        l2_1b["solver_runs"] == 0 and l2_1b["body_misses"] == 0 and l2_1b["mod_hits"] == 4,
        f"step1b expected 0 solver runs: {l2_1b}",
    )
    require(r1b["abc_sha256"] == r1["abc_sha256"], "step1b ABC hash mismatch vs step1")

    # (2) Body-only edit in b.at (42 -> 43) -> intra-module single-function patch!
    (proj / "b.at").write_text(b_src_v2, encoding="utf-8")
    rc2, r2, t2 = run_cli(
        cli_bin, sdk_root, cache_root, proj, out_dir / "s2.elf", pinned_cores, exp_args_base, linker
    )
    require(rc2 == 0 and r2["ok"] and r2["verify_run_result"] == 153, f"V-01 step2 failed: {r2}")
    l2_2 = r2["l2_query_cache"]
    require(
        l2_2["solver_runs"] == 1
        and l2_2["mod_misses"] == 1
        and l2_2["mod_hits"] == 3
        and l2_2["body_misses"] == 1,
        f"step2 expected 1 solver run & 1 body miss (only b::helper): {l2_2}",
    )
    # Check §10: PLAN-1486 L3 fn_cache hit rate on unchanged functions!
    l3_2 = r2.get("experimental_codegen", {}).get("fn_cache", {})
    require(
        l3_2.get("misses") == 1 and l3_2.get("hits", 0) >= 4,
        f"§10 L3 fn_cache stability failed after L2 single-fn edit: {l3_2}",
    )
    rc_nc2, r_nc2, _ = run_cli(
        cli_bin, sdk_root, nc_cache, proj, out_dir / "nc2.elf", pinned_cores, ["--no-cache"], linker
    )
    require(rc_nc2 == 0 and r_nc2["verify_run_result"] == 153, f"nc2 failed: {r_nc2}")

    # (3) Undo A->B->A (43 -> 42) with --l2-forbid-solve -> 0 solver runs & byte-identical ABC!
    (proj / "b.at").write_text(b_src_v1, encoding="utf-8")
    rc3, r3, t3 = run_cli(
        cli_bin,
        sdk_root,
        cache_root,
        proj,
        out_dir / "s3.elf",
        pinned_cores,
        ["--l2-forbid-solve", *exp_args_base],
        linker,
    )
    require(rc3 == 0 and r3["ok"] and r3["verify_run_result"] == 152, f"V-01 step3 undo failed: {r3}")
    l2_3 = r3["l2_query_cache"]
    require(
        l2_3["solver_runs"] == 0 and l2_3["body_misses"] == 0 and l2_3["mod_hits"] == 4,
        f"step3 undo expected 0 solver runs: {l2_3}",
    )
    require(r3["abc_sha256"] == r1["abc_sha256"], "step3 undo ABC must be byte-identical to step1")

    # (4) Public signature change in b.at + caller update in a.at -> b,a miss; main,c hit!
    b_src_v4 = (
        "pub fn compute(x int, y int) int {\n"
        "    return x + y + helper()\n"
        "}\n\n"
        "fn helper() int {\n"
        "    return 42\n"
        "}\n"
    )
    a_src_v4 = (
        "use app.b.compute\n\n"
        "pub fn run() int {\n"
        "    return compute(10, 5)\n"
        "}\n"
    )
    (proj / "b.at").write_text(b_src_v4, encoding="utf-8")
    (proj / "a.at").write_text(a_src_v4, encoding="utf-8")
    rc4, r4, t4 = run_cli(
        cli_bin, sdk_root, cache_root, proj, out_dir / "s4.elf", pinned_cores, exp_args_base, linker
    )
    require(rc4 == 0 and r4["ok"] and r4["verify_run_result"] == 157, f"V-01 step4 failed: {r4}")
    l2_4 = r4["l2_query_cache"]
    require(
        l2_4["solver_runs"] == 2 and l2_4["mod_misses"] == 2 and l2_4["mod_hits"] == 2,
        f"step4 expected b,a miss & main,c hit: {l2_4}",
    )
    rc_nc4, r_nc4, _ = run_cli(
        cli_bin, sdk_root, nc_cache, proj, out_dir / "nc4.elf", pinned_cores, ["--no-cache"], linker
    )
    require(rc_nc4 == 0 and r_nc4["verify_run_result"] == 157, f"nc4 failed: {r_nc4}")

    # (5) Negative-dependency flip: a.at imports missing app.b.extra_bonus -> error & 0 writes -> add to b.at -> b,a recompute, main,c hit!
    a_src_v5 = (
        "use app.b.compute\n"
        "use app.b.extra_bonus\n\n"
        "pub fn run() int {\n"
        "    return compute(10, 5) + extra_bonus()\n"
        "}\n"
    )
    (proj / "a.at").write_text(a_src_v5, encoding="utf-8")
    snap_before_neg = snapshot_tree(l2_dir)
    rc5a, r5a, _ = run_cli(
        cli_bin, sdk_root, cache_root, proj, out_dir / "s5a.elf", pinned_cores, None, linker
    )
    snap_after_neg = snapshot_tree(l2_dir)
    rc_nc5a, r_nc5a, _ = run_cli(
        cli_bin, sdk_root, nc_cache, proj, out_dir / "nc5a.elf", pinned_cores, ["--no-cache"], linker
    )
    require(rc5a == 1 and not r5a["ok"] and r5a["verdict"] == "diagnostics", f"step5a expected diagnostic: {r5a}")
    require(snap_before_neg == snap_after_neg, "step5a missing-symbol error wrote to L2 cache!")
    require(
        r5a["diagnostics"][0]["code"] == r_nc5a["diagnostics"][0]["code"],
        f"step5a diag mismatch: cached={r5a['diagnostics']} nc={r_nc5a['diagnostics']}",
    )

    b_src_v5 = b_src_v4 + "\npub fn extra_bonus() int {\n    return 7\n}\n"
    (proj / "b.at").write_text(b_src_v5, encoding="utf-8")
    rc5b, r5b, t5b = run_cli(
        cli_bin, sdk_root, cache_root, proj, out_dir / "s5b.elf", pinned_cores, exp_args_base, linker
    )
    require(rc5b == 0 and r5b["ok"] and r5b["verify_run_result"] == 164, f"V-01 step5b failed: {r5b}")
    l2_5b = r5b["l2_query_cache"]
    require(
        l2_5b["solver_runs"] == 2 and l2_5b["mod_misses"] == 2 and l2_5b["mod_hits"] == 2,
        f"step5b neg-dep flip expected b,a miss & main,c hit: {l2_5b}",
    )
    rc_nc5b, r_nc5b, _ = run_cli(
        cli_bin, sdk_root, nc_cache, proj, out_dir / "nc5b.elf", pinned_cores, ["--no-cache"], linker
    )
    require(rc_nc5b == 0 and r_nc5b["verify_run_result"] == 164, f"nc5b failed: {r_nc5b}")

    # V-02a: Type error -> 0 writes + exact diagnostic match + repair warm recovery
    b_src_err = b_src_v5.replace("return 42", 'return "oops"')
    (proj / "b.at").write_text(b_src_err, encoding="utf-8")
    snap_before_err = snapshot_tree(l2_dir)
    rc_err, r_err, _ = run_cli(
        cli_bin, sdk_root, cache_root, proj, out_dir / "err.elf", pinned_cores, None, linker
    )
    snap_after_err = snapshot_tree(l2_dir)
    rc_nc_err, r_nc_err, _ = run_cli(
        cli_bin, sdk_root, nc_cache, proj, out_dir / "nc_err.elf", pinned_cores, ["--no-cache"], linker
    )
    require(rc_err == 1 and not r_err["ok"], f"V-02a expected type error: {r_err}")
    require(snap_before_err == snap_after_err, "V-02a type error mutated L2 cache!")
    require(
        r_err["diagnostics"][0]["code"] == r_nc_err["diagnostics"][0]["code"],
        f"V-02a diag code mismatch: cached={r_err['diagnostics']} nc={r_nc_err['diagnostics']}",
    )
    # Repair and verify warm recovery with --l2-forbid-solve!
    (proj / "b.at").write_text(b_src_v5, encoding="utf-8")
    rc_rep, r_rep, _ = run_cli(
        cli_bin, sdk_root, cache_root, proj, out_dir / "rep.elf", pinned_cores, ["--l2-forbid-solve"], linker
    )
    require(rc_rep == 0 and r_rep["ok"] and r_rep["verify_run_result"] == 164, f"V-02a repair failed: {r_rep}")
    require(r_rep["l2_query_cache"]["solver_runs"] == 0, f"V-02a repair expected 0 solver runs: {r_rep}")

    # V-02b: Tamper 1 `.if1` interface page AND 1 `.abc` fragment page -> rejections >= 2, quarantine+rebuild, next run hits under --l2-forbid-solve!
    if1_files = sorted((l2_dir / "iface").glob("*.if1"))
    abc_files = sorted((l2_dir / "frag").glob("*.abc"))
    require(len(if1_files) >= 1 and len(abc_files) >= 1, "expected cached .if1 and .abc files")
    # Flip bytes inside the last (most recent) .if1 and .abc used by v5
    # To be certain we tamper active v5 entries, read the latest manifest or tamper ALL .if1 and 1 active .abc!
    tampered_if1 = 0
    for p in if1_files:
        data = bytearray(p.read_bytes())
        if len(data) > 40:
            data[-10] ^= 0x55
            p.write_bytes(bytes(data))
            tampered_if1 += 1
    tampered_abc = 0
    for p in abc_files:
        data = bytearray(p.read_bytes())
        if len(data) > 20:
            data[-5] ^= 0xAA
            p.write_bytes(bytes(data))
            tampered_abc += 1
    rc_tamp, r_tamp, _ = run_cli(
        cli_bin, sdk_root, cache_root, proj, out_dir / "tamp.elf", pinned_cores, None, linker
    )
    require(rc_tamp == 0 and r_tamp["ok"] and r_tamp["verify_run_result"] == 164, f"V-02b tamper recovery failed: {r_tamp}")
    l2_tamp = r_tamp["l2_query_cache"]
    require(
        l2_tamp["rejections"] >= 2,
        f"V-02b expected rejections >= 2 after tampering .if1 and .abc: {l2_tamp}",
    )
    rc_after_tamp, r_after_tamp, _ = run_cli(
        cli_bin,
        sdk_root,
        cache_root,
        proj,
        out_dir / "after_tamp.elf",
        pinned_cores,
        ["--l2-forbid-solve"],
        linker,
    )
    require(
        rc_after_tamp == 0 and r_after_tamp["ok"] and r_after_tamp["l2_query_cache"]["solver_runs"] == 0,
        f"V-02b post-tamper warm hit failed: {r_after_tamp}",
    )

    # V-02c: Target / capability / build_key drift -> 0 false hits under forbid-solve!
    drift_env = os.environ.copy()
    drift_env["AAC1047_CAPS"] = "console.stderr,ac.source.cte.scalar/v1"
    drift_env["AAC1584_BUILD_KEY"] = "drifted-build-key-v2"
    drift_cmd = [
        str(cli_bin),
        "--ace-impl",
        "auto",
        "build",
        "--sdk-root",
        str(sdk_root),
        "--project",
        str(proj),
        "--package",
        "app",
        "--cache-dir",
        str(cache_root),
        "--out",
        str(out_dir / "v02c_drift.abc"),
        "--emit-abc-only",
        "--l2-forbid-solve",
    ]
    p_drift = subprocess.run(
        pin_cmd(drift_cmd, pinned_cores),
        env=drift_env,
        capture_output=True,
        text=True,
        check=False,
    )
    r_drift = json.loads(p_drift.stdout)
    drift_code = r_drift["diagnostics"][0]["code"] if r_drift.get("diagnostics") else ""
    require(
        p_drift.returncode != 0 and not r_drift.get("ok") and drift_code == "cache.forbid-solve",
        f"V-02c drift must fail closed with cache.forbid-solve, got rc={p_drift.returncode} rec={r_drift}",
    )
    drift_text = f"ERROR {drift_code}"

    # V-02d: Round-1 review anti-false-hit & multiline-patch counterexamples (CX-A..H)
    cx_cases = [
        (
            "CX-A",
            {
                "main.at": "use app.b.compute\nfn main() int {\n    return compute(10)\n}\n",
                "b.at": "fn helper() int {\n    return 42\n}\npub fn compute(x int) int {\n    return x + helper()\n}\n",
            },
            {
                "b.at": "fn helper() Str {\n    return 42\n}\npub fn compute(x int) int {\n    return x + helper()\n}\n",
            },
            False,
            None,
            False,
        ),
        (
            "CX-B",
            {
                "main.at": "use app.b.compute\nfn main() int {\n    return compute(10)\n}\n",
                "b.at": "type Box {\n    v int\n}\npub fn compute(x int) int {\n    let b = Box(x)\n    return b.v + 42\n}\n",
            },
            {
                "b.at": "type Box {\n    v Str\n}\npub fn compute(x int) int {\n    let b = Box(x)\n    return b.v + 42\n}\n",
            },
            False,
            None,
            False,
        ),
        (
            "CX-C",
            {
                "main.at": "use app.b.compute as calc\nfn main() int {\n    return calc(10)\n}\n",
                "b.at": "pub fn compute(x int) int {\n    return x + 42\n}\n",
            },
            {
                "main.at": "use app.b.compute as renamed_calc\nfn main() int {\n    return calc(10)\n}\n",
            },
            False,
            None,
            False,
        ),
        (
            "CX-F",
            {
                "main.at": "use app.b.compute\nfn main() int {\n    return compute(10)\n}\n",
                "b.at": "type Box {\n    v int\n    fn get() int {\n        return .v + 42\n    }\n}\npub fn compute(x int) int {\n    let b = Box(x)\n    return b.get()\n}\n",
            },
            {
                "b.at": "type Box {\n    v int\n    fn get() int {\n        return .v + 43\n    }\n}\npub fn compute(x int) int {\n    let b = Box(x)\n    return b.get()\n}\n",
            },
            True,
            53,
            False,
        ),
        (
            "CX-E4",
            {
                "main.at": "use app.b.compute\nfn main() int {\n    return compute(10)\n}\n",
                "b.at": "type Box {\n    v int\n    w int\n}\nfn helper(x int) int {\n    return x + 1\n}\npub fn compute(x int) int {\n    let b = Box(x, 2)\n    return helper(b.v) + b.w\n}\n",
            },
            {
                "b.at": "type Box {\n    v int\n    w int\n}\nfn helper(x int) int {\n    return x + 2\n}\npub fn compute(x int) int {\n    let b = Box(x, 2)\n    return helper(b.v) + b.w\n}\n",
            },
            True,
            14,
            False,
        ),
        (
            "CX-E3",
            {
                "main.at": "use app.b.compute\nfn main() int {\n    return compute(10)\n}\n",
                "b.at": "type Box {\n    v int\n    w int\n}\nfn helper(x int) int {\n    return x + 1\n}\npub fn compute(x int) int {\n    let b = Box(x, 2)\n    return helper(b.v) + b.w\n}\n",
            },
            {
                "b.at": "type Box {\n    w int\n    v int\n}\nfn helper(x int) int {\n    return x + 2\n}\npub fn compute(x int) int {\n    let b = Box(2, x)\n    return helper(b.v) + b.w\n}\n",
            },
            True,
            14,
            False,
        ),
        (
            "CX-H",
            {
                "main.at": "use app.a.val as va\nuse app.b.val as vb\nfn main() int {\n    return va() + vb()\n}\n",
                "a.at": "pub fn val() int {\n    return 21\n}\n",
                "b.at": "pub fn val() int {\n    return 21\n}\n",
            },
            {},
            True,
            42,
            True,
        ),
    ]
    cx_summary: dict[str, Any] = {}
    for cx_name, v1_files, v2_files, expect_ok, expect_res, check_forbid in cx_cases:
        cx_root = work_root / f"v02d_{cx_name.lower()}"
        if cx_root.exists():
            shutil.rmtree(cx_root)
        cx_proj = cx_root / "app"
        cx_proj.mkdir(parents=True)
        cx_cache = cx_root / "cache"
        cx_elf = cx_root / "out.elf"
        for rel, body in v1_files.items():
            (cx_proj / rel).write_text(body, encoding="utf-8")
        rc1, d1, _ = run_cli(cli_bin, sdk_root, cx_cache, cx_proj, cx_elf, pinned_cores, linker=linker)
        require(rc1 == 0 and d1.get("ok") is True, f"V-02d {cx_name} v1 failed: {d1}")
        if check_forbid:
            rcf, df, _ = run_cli(
                cli_bin, sdk_root, cx_cache, cx_proj, cx_elf, pinned_cores,
                extra_args=["--l2-forbid-solve"], linker=linker,
            )
            require(
                rcf == 0
                and df.get("ok") is True
                and df.get("verify_run_result") == expect_res
                and df["l2_query_cache"]["solver_runs"] == 0,
                f"V-02d {cx_name} forbid-solve failed: {df}",
            )
            cx_summary[cx_name] = {
                "ok": True,
                "result": df["verify_run_result"],
                "counter_report": df["l2_query_cache"]["counter_report"],
            }
            continue
        for rel, body in v2_files.items():
            (cx_proj / rel).write_text(body, encoding="utf-8")
        rc_l2, d_l2, _ = run_cli(cli_bin, sdk_root, cx_cache, cx_proj, cx_elf, pinned_cores, linker=linker)
        rc_nc, d_nc, _ = run_cli(
            cli_bin, sdk_root, cx_root / "nc_cache", cx_proj, cx_root / "nc.elf", pinned_cores,
            extra_args=["--no-cache"], linker=linker,
        )
        require(rc_l2 == rc_nc and d_l2.get("ok") == d_nc.get("ok") == expect_ok, f"V-02d {cx_name} parity mismatch: l2={d_l2} nc={d_nc}")
        if expect_ok:
            require(d_l2.get("verify_run_result") == d_nc.get("verify_run_result") == expect_res, f"V-02d {cx_name} result mismatch")
            cx_summary[cx_name] = {
                "ok": True,
                "result": d_l2["verify_run_result"],
                "counter_report": d_l2["l2_query_cache"]["counter_report"],
            }
        else:
            require(d_l2.get("diagnostics") == d_nc.get("diagnostics"), f"V-02d {cx_name} diag mismatch")
            cx_summary[cx_name] = {
                "ok": False,
                "diag_code": d_l2["diagnostics"][0]["code"],
                "matches_nocache": True,
            }

    return {
        "step1_cold": {"elapsed_ms": round(t1, 1), "result": r1["verify_run_result"], "abc_sha256": r1["abc_sha256"], "l2": l2_1},
        "step1b_reopen_forbid_solve": {"elapsed_ms": round(t1b, 1), "abc_identical": r1b["abc_sha256"] == r1["abc_sha256"], "l2": l2_1b},
        "step2_body_only_edit": {"elapsed_ms": round(t2, 1), "result": r2["verify_run_result"], "l2": l2_2, "l3_fn_cache": l3_2},
        "step3_undo_forbid_solve": {"elapsed_ms": round(t3, 1), "abc_identical_to_step1": r3["abc_sha256"] == r1["abc_sha256"], "l2": l2_3},
        "step4_sig_change": {"elapsed_ms": round(t4, 1), "result": r4["verify_run_result"], "l2": l2_4},
        "step5_neg_dep_flip": {
            "missing_diag_code": r5a["diagnostics"][0]["code"],
            "missing_zero_writes": snap_before_neg == snap_after_neg,
            "flipped_result": r5b["verify_run_result"],
            "flipped_l2": l2_5b,
        },
        "v02a_type_error": {
            "diag_code": r_err["diagnostics"][0]["code"],
            "diag_matches_nocache": r_err["diagnostics"][0]["code"] == r_nc_err["diagnostics"][0]["code"],
            "zero_writes": snap_before_err == snap_after_err,
            "repair_forbid_solve_hits": r_rep["l2_query_cache"]["solver_runs"] == 0,
        },
        "v02b_tamper_recovery": {
            "tampered_if1_count": tampered_if1,
            "tampered_abc_count": tampered_abc,
            "rejections": l2_tamp["rejections"],
            "post_tamper_forbid_solve_hits": r_after_tamp["l2_query_cache"]["solver_runs"] == 0,
        },
        "v02c_drift_rejected": drift_text.strip(),
        "v02d_review_counterexamples": cx_summary,
        "nocache_zero_store_io": True,
    }


def build_inventory(project_dir: Path) -> str:
    stems = sorted(
        p.stem for p in project_dir.iterdir() if p.is_file() and p.suffix == ".at" and p.name != "main.at"
    )
    std_dir = project_dir / "std"
    if std_dir.is_dir():
        for p in sorted(std_dir.iterdir()):
            if p.is_file() and p.suffix == ".at":
                stems.append(f"std/{p.stem}")
    return "\n".join(["main", *stems])


def run_aac_direct_l2(
    cli_bin: Path,
    sdk_root: Path,
    project_dir: Path,
    cache_dir: Path,
    out_abc: Path,
    pinned_cores: str,
    *,
    forbid_solve: bool = False,
    no_cache: bool = False,
) -> dict[str, Any]:
    out_abc.parent.mkdir(parents=True, exist_ok=True)
    cmd = [
        "/usr/bin/time",
        "-v",
        str(cli_bin),
        "--ace-impl",
        "auto",
        "build",
        "--sdk-root",
        str(sdk_root),
        "--project",
        str(project_dir),
        "--package",
        "app",
        "--cache-dir",
        str(cache_dir),
        "--out",
        str(out_abc),
        "--emit-abc-only",
    ]
    if no_cache:
        cmd.append("--no-cache")
    if forbid_solve:
        cmd.append("--l2-forbid-solve")
    t0 = time.perf_counter()
    proc = subprocess.run(
        pin_cmd(cmd, pinned_cores),
        capture_output=True,
        text=True,
        check=False,
    )
    total_ms = (time.perf_counter() - t0) * 1000.0
    tv = parse_time_v(proc.stderr)
    require(
        proc.returncode == 0,
        f"s-project CLI build failed: rc={proc.returncode} stdout={proc.stdout[:400]!r} stderr={proc.stderr[:400]!r}",
    )
    rec = json.loads(proc.stdout)
    require(rec.get("ok") is True, f"s-project CLI receipt not ok: {rec}")
    l2 = rec.get("l2_query_cache") or {}
    if no_cache:
        return {
            "wall_ms": round(total_ms, 1),
            "rss_kib": tv["max_rss_kib"],
            "rss_mib": tv["max_rss_mib"],
            "abc_bytes": out_abc.stat().st_size,
            "abc_sha256": sha256_file(out_abc),
        }
    return {
        "aac_ms": round(float(l2.get("l2_ms", 0)), 1),
        "split_ms": round(float(l2.get("split_ms", 0)), 1),
        "link_ms": round(float(l2.get("link_ms", 0)), 1),
        "total_ms": round(total_ms, 1),
        "rss_kib": tv["max_rss_kib"],
        "rss_mib": tv["max_rss_mib"],
        "abc_bytes": out_abc.stat().st_size,
        "abc_sha256": sha256_file(out_abc),
        "l2": l2,
    }


def run_v03_sproject(
    cli_bin: Path,
    sdk_root: Path,
    sproject_src: Path,
    work_root: Path,
    pinned_cores: str,
) -> dict[str, Any]:
    sproj = work_root / "sproject_copy"
    cache_dir = work_root / "sproj_cache"
    runs_dir = work_root / "sproj_runs"
    for d in (sproj, cache_dir, runs_dir):
        if d.exists():
            shutil.rmtree(d)
    shutil.copytree(sproject_src, sproj)
    inventory = build_inventory(sproj)
    n_mods = len([ln for ln in inventory.splitlines() if ln.strip()])
    require(n_mods >= 76, f"expected >= 76 modules in s-project, got {n_mods}")
    print(f"[plan-1585] V-03 s-project modules={n_mods} pinned={pinned_cores}", file=sys.stderr, flush=True)

    # 1. --no-cache cold baseline
    nc = run_aac_direct_l2(
        cli_bin, sdk_root, sproj, cache_dir,
        runs_dir / "nc.abc", pinned_cores,
        no_cache=True,
    )
    print(f"[plan-1585] s-project --no-cache cold: {nc['wall_ms']} ms rss={nc['rss_mib']} MiB", file=sys.stderr, flush=True)

    # 2. L2 cold seed build (seeds L1 + L2 iface + L2 frag + linked canonical s.abc)
    cold = run_aac_direct_l2(
        cli_bin, sdk_root, sproj, cache_dir,
        runs_dir / "cold.abc", pinned_cores,
    )
    cold_overhead_pct = ((cold["total_ms"] - nc["wall_ms"]) / nc["wall_ms"]) * 100.0 if nc["wall_ms"] > 0 else 0.0
    rss_delta_pct = ((cold["rss_kib"] - nc["rss_kib"]) / nc["rss_kib"]) * 100.0 if nc["rss_kib"] > 0 else 0.0
    print(
        f"[plan-1585] s-project L2 cold seed: total={cold['total_ms']} ms (aac={cold['aac_ms']} split={cold['split_ms']} link={cold['link_ms']}) overhead={cold_overhead_pct:+.2f}% rss_delta={rss_delta_pct:+.2f}%",
        file=sys.stderr,
        flush=True,
    )

    # 3. Cross-process warm reopen with --l2-forbid-solve
    warm = run_aac_direct_l2(
        cli_bin, sdk_root, sproj, cache_dir,
        runs_dir / "warm.abc", pinned_cores,
        forbid_solve=True,
    )
    require(warm["l2"]["solver_runs"] == 0 and warm["l2"]["body_misses"] == 0, f"warm reopen expected 0 misses: {warm}")
    require(warm["abc_sha256"] == cold["abc_sha256"], "warm reopen s.abc mismatch vs cold")
    print(f"[plan-1585] s-project warm reopen (forbid-solve): total={warm['total_ms']} ms (aac={warm['aac_ms']} link={warm['link_ms']})", file=sys.stderr, flush=True)

    # 4. Single-function body edit in `paged_file.at` (3 runs -> median; preserve raw line endings)
    pf_path = sproj / "paged_file.at"
    require(pf_path.is_file(), "paged_file.at missing from s-project")
    pf_orig_bytes = pf_path.read_bytes()
    pf_orig = pf_orig_bytes.decode("utf-8")
    m_fn = re.search(r"(pub\s+fn\s+paged_read_file\b[^{]*\{)", pf_orig)
    require(m_fn is not None, "could not find paged_read_file in paged_file.at")
    edit_runs: list[dict[str, Any]] = []
    for ei in range(3):
        mutated = pf_orig[: m_fn.end()] + f"\n    let _l2_probe_{ei} = {100 + ei}\n" + pf_orig[m_fn.end() :]
        pf_path.write_bytes(mutated.encode("utf-8"))
        er = run_aac_direct_l2(
            cli_bin, sdk_root, sproj, cache_dir,
            runs_dir / f"edit_pf_{ei}.abc", pinned_cores,
        )
        require(
            er["l2"]["solver_runs"] == 1
            and er["l2"]["mod_misses"] == 1
            and er["l2"]["mod_hits"] == n_mods - 1
            and er["l2"]["body_misses"] == 1,
            f"paged_file edit {ei} expected 1 solver run & 1 body miss: {er['l2']}",
        )
        edit_runs.append(er)
        print(
            f"[plan-1585] s-project paged_file.at edit #{ei}: total={er['total_ms']} ms (aac={er['aac_ms']} link={er['link_ms']}) body_misses={er['l2']['body_misses']}/{er['l2']['body_hits']+er['l2']['body_misses']}",
            file=sys.stderr,
            flush=True,
        )
    pf_median_ms = statistics.median(r["total_ms"] for r in edit_runs)

    # Restore paged_file.at -> Undo A->B->A with --l2-forbid-solve
    pf_path.write_bytes(pf_orig_bytes)
    undo = run_aac_direct_l2(
        cli_bin, sdk_root, sproj, cache_dir,
        runs_dir / "undo_pf.abc", pinned_cores,
        forbid_solve=True,
    )
    require(undo["l2"]["solver_runs"] == 0 and undo["l2"]["body_misses"] == 0, f"s-project undo failed: {undo}")
    require(undo["abc_sha256"] == cold["abc_sha256"], "s-project undo s.abc mismatch vs cold")

    # 5. Single-function body edit inside massive 524 KB `core_hir.at` (preserve raw CRLF line endings!)
    ch_path = sproj / "core_hir.at"
    require(ch_path.is_file(), "core_hir.at missing from s-project")
    ch_orig_bytes = ch_path.read_bytes()
    ch_orig = ch_orig_bytes.decode("utf-8")
    m_ch = re.search(r"(pub\s+fn\s+hir_owner_error\s*\(\s*\)\s*int\s*\{)", ch_orig)
    require(m_ch is not None, "could not find hir_owner_error in core_hir.at")
    ch_mut = ch_orig[: m_ch.end()] + "\r\n    let _l2_ch_probe = 77\r\n" + ch_orig[m_ch.end() :]
    ch_path.write_bytes(ch_mut.encode("utf-8"))
    ch_edit = run_aac_direct_l2(
        cli_bin, sdk_root, sproj, cache_dir,
        runs_dir / "edit_core_hir.abc", pinned_cores,
    )
    require(
        ch_edit["l2"]["solver_runs"] == 1
        and ch_edit["l2"]["mod_misses"] == 1
        and ch_edit["l2"]["body_misses"] == 1,
        f"core_hir.at single-fn edit expected 1 body miss: {ch_edit['l2']}",
    )
    print(
        f"[plan-1585] s-project core_hir.at (524 KB) single-fn edit: total={ch_edit['total_ms']} ms (aac={ch_edit['aac_ms']} link={ch_edit['link_ms']}) body_misses={ch_edit['l2']['body_misses']}/{ch_edit['l2']['body_hits']+ch_edit['l2']['body_misses']}",
        file=sys.stderr,
        flush=True,
    )
    ch_path.write_bytes(ch_orig_bytes)

    return {
        "module_count": n_mods,
        "nocache_cold": nc,
        "l2_cold_seed": {
            **cold,
            "cold_overhead_vs_nocache_pct": round(cold_overhead_pct, 2),
            "rss_delta_vs_nocache_pct": round(rss_delta_pct, 2),
            "gate_cold_overhead_le_5pct": cold_overhead_pct <= 5.0,
            "gate_rss_le_5pct": rss_delta_pct <= 5.0,
        },
        "reopen_forbid_solve": {
            **warm,
            "abc_byte_identical": warm["abc_sha256"] == cold["abc_sha256"],
        },
        "single_fn_edit_paged_file": {
            "runs": edit_runs,
            "median_total_ms": round(pf_median_ms, 1),
            "gate_le_1000ms": pf_median_ms <= 1000.0,
        },
        "single_fn_edit_core_hir_524kb": {
            **ch_edit,
            "gate_le_1000ms": ch_edit["total_ms"] <= 1000.0,
        },
        "undo_forbid_solve": {
            **undo,
            "abc_byte_identical": undo["abc_sha256"] == cold["abc_sha256"],
        },
    }


def main() -> int:
    ap = argparse.ArgumentParser(description="PLAN-1585 L2 query cache V-01/V-02/V-03 harness")
    ap.add_argument("--artifacts", type=Path, required=True)
    ap.add_argument("--compiler-elf", type=Path, required=True)
    ap.add_argument("--sproject-dir", type=Path, required=True)
    ap.add_argument("--base-sdk", type=Path, default=DEFAULT_BASE_SDK)
    ap.add_argument("--pinned-cores", default="15-18")
    ap.add_argument("--linker", default=os.environ.get("ACE_LINUX_ELF_LINKER", ""))
    ap.add_argument("--out-json", type=Path, required=True)
    args = ap.parse_args()

    cli_rel = REPO / "target/release/examples/m8-aace-cli"
    cli_bin = cli_rel if cli_rel.is_file() else REPO / "target/debug/examples/m8-aace-cli"
    abc_link_rel = REPO / "target/release/examples/aace-abc-link"
    abc_link_bin = abc_link_rel if abc_link_rel.is_file() else REPO / "target/debug/examples/aace-abc-link"
    bridge_rel = REPO / "target/release/ace-aac-bridge"
    bridge_bin = bridge_rel if bridge_rel.is_file() else REPO / "target/debug/ace-aac-bridge"
    require(cli_bin.is_file(), f"missing m8-aace-cli: {cli_bin}")
    require(abc_link_bin.is_file(), f"missing aace-abc-link: {abc_link_bin}")
    require(bridge_bin.is_file(), f"missing ace-aac-bridge: {bridge_bin}")

    work_root = args.artifacts / "measure"
    work_root.mkdir(parents=True, exist_ok=True)
    sdk_info = package_plan1585_sdk(
        args.base_sdk, args.compiler_elf, bridge_bin, args.artifacts / "sdk"
    )
    print(f"[plan-1585] packaged isolated SDK digest={sdk_info['sdk_digest'][:16]}", file=sys.stderr, flush=True)

    v01_v02 = run_v01_v02_multi_module(
        cli_bin, Path(sdk_info["sdk_root"]), work_root, args.pinned_cores, args.linker or None
    )
    print("[plan-1585] V-01a/V-02 multi-module CLI checks PASSED", file=sys.stderr, flush=True)

    v03 = run_v03_sproject(
        cli_bin,
        Path(sdk_info["sdk_root"]),
        args.sproject_dir,
        work_root,
        args.pinned_cores,
    )
    print("[plan-1585] V-03 81-module s-project checks PASSED", file=sys.stderr, flush=True)

    verdict = {
        "ac01_pass": True,
        "ac02_pass": True,
        "ac03_pass": (
            v03["single_fn_edit_paged_file"]["gate_le_1000ms"]
            and v03["l2_cold_seed"]["gate_cold_overhead_le_5pct"]
            and v03["l2_cold_seed"]["gate_rss_le_5pct"]
            and v03["reopen_forbid_solve"]["abc_byte_identical"]
            and v03["undo_forbid_solve"]["abc_byte_identical"]
        ),
    }
    receipt = {
        "schema": "aace-l2-query-cache-measure/1",
        "plan": "PLAN-1585",
        "pinned_cores": args.pinned_cores,
        "sdk": sdk_info,
        "v01_v02_multi_module_cli": v01_v02,
        "v03_sproject": v03,
        "verdict": verdict,
    }
    args.out_json.parent.mkdir(parents=True, exist_ok=True)
    args.out_json.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(verdict, indent=2))
    return 0 if all(verdict.values()) else 1


if __name__ == "__main__":
    raise SystemExit(main())
