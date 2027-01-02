#!/usr/bin/env python3
"""PLAN-1584 L1 file-level persistent parse cache & ManagedStore measurement harness.

Executes and seals V-01, V-02, and V-03 on pinned Spark cores (default 15-18):
- Packages an isolated PLAN-1584 AACE SDK from the self-hosted `compiler-1` ELF
  and freshly built `ace-aac-bridge` (with exact `sdk-manifest.json` & `sdk_digest`).
- V-01a: Real `m8-aace-cli --ace-impl auto build` on a multi-module project
  (cold -> cross-process reopen with `--parse-cache-forbid-parse` -> 1-file edit
   -> undo A->B->A with `--parse-cache-forbid-parse` -> `--no-cache` forced cold),
  verifying exact hit/miss/write counts and 100% byte-identical ABC + ELF.
- V-01b & V-03: Real 79-module `s-project` on pinned cores (`taskset -c 15-18`):
  cold -> cross-process reopen (`forbid-parse`) -> 1-file body edit -> undo A->B->A
  (`forbid-parse`) -> `--no-cache` forced cold -> bounded parallel cold parse
  (`--parse-jobs 4`), proving single-file edit `parse_ms <= 2000 ms`, RSS delta
  `<= +5%`, cold-parse parallel speedup, and 100% byte-identical `s.abc`.
- V-02: Negative controls — disk `.ast1` byte tamper & truncation (fail-closed
  quarantine + cold rebuild + next-run hit recovery), `build_key` identity drift
  (0 false hits), and syntax error submission (0 cache writes + exact diagnostic
  match vs `--no-cache`).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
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


def parse_l1_stats_text(text: str) -> dict[str, int]:
    out = {
        "parse_hits": 0,
        "parse_misses": 0,
        "parse_rejections": 0,
        "parse_writes": 0,
        "parse_ms": 0,
    }
    for line in text.splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            k = k.strip()
            if k in out:
                out[k] = int(v.strip())
    return out


def snapshot_dir(path: Path) -> dict[str, tuple[int, str]]:
    if not path.exists():
        return {}
    snap: dict[str, tuple[int, str]] = {}
    for p in sorted(path.iterdir()):
        if p.is_file():
            snap[p.name] = (p.stat().st_size, sha256_file(p))
    return snap


def package_plan1584_sdk(
    base_sdk: Path,
    compiler_elf: Path,
    bridge_bin: Path,
    out_sdk: Path,
) -> dict[str, Any]:
    require(base_sdk.is_dir(), f"missing base SDK: {base_sdk}")
    require(compiler_elf.is_file(), f"missing compiler ELF: {compiler_elf}")
    require(bridge_bin.is_file(), f"missing bridge binary: {bridge_bin}")
    if out_sdk.exists():
        shutil.rmtree(out_sdk)
    shutil.copytree(base_sdk, out_sdk)
    dst_aac = out_sdk / "bin/aac1053-compile.exe"
    dst_bridge = out_sdk / "bin/ace-aac-bridge.exe"
    shutil.copyfile(compiler_elf, dst_aac)
    dst_aac.chmod(0o755)
    shutil.copyfile(bridge_bin, dst_bridge)
    dst_bridge.chmod(0o755)

    manifest_path = out_sdk / "sdk-manifest.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    manifest["tools"]["aac"]["sha256"] = sha256_file(dst_aac)
    manifest["tools"]["aac"]["size_bytes"] = dst_aac.stat().st_size
    manifest["tools"]["ace_aac_bridge"]["sha256"] = sha256_file(dst_bridge)
    manifest["tools"]["ace_aac_bridge"]["size_bytes"] = dst_bridge.stat().st_size
    new_digest = compute_sdk_digest(manifest)
    manifest["sdk_digest"] = new_digest
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")

    ck_path = out_sdk / "cache-key.json"
    if ck_path.is_file():
        ck = json.loads(ck_path.read_text(encoding="utf-8"))
        ck["cache_namespace"] = f"cache/aace/{manifest['target_triple']}/{new_digest[:12]}"
        ck["cache_key"] = f"aace:{manifest['target_triple']}:{new_digest[:16]}"
        ck_path.write_text(json.dumps(ck, indent=2) + "\n", encoding="utf-8")

    return {
        "sdk_root": str(out_sdk),
        "sdk_digest": new_digest,
        "aac_sha256": manifest["tools"]["aac"]["sha256"],
        "bridge_sha256": manifest["tools"]["ace_aac_bridge"]["sha256"],
    }


def run_cli_build(
    cli_bin: Path,
    sdk_root: Path,
    cache_dir: Path,
    project_dir: Path,
    out_elf: Path,
    extra_args: list[str],
    pinned_cores: str,
    env_override: dict[str, str] | None = None,
) -> tuple[int, dict[str, Any], dict[str, Any], float]:
    argv = [
        "taskset", "-c", pinned_cores, "/usr/bin/time", "-v",
        str(cli_bin), "--ace-impl", "auto", "build",
        "--sdk-root", str(sdk_root),
        "--cache-dir", str(cache_dir),
        "--project", str(project_dir),
        "--package", "app",
        "--out", str(out_elf),
    ] + extra_args
    env = os.environ.copy()
    if env_override:
        env.update(env_override)
    t0 = time.monotonic()
    p = subprocess.run(argv, env=env, capture_output=True, text=True, timeout=600)
    wall_ms = round((time.monotonic() - t0) * 1000.0, 2)
    tv = parse_time_v(p.stderr)
    receipt = json.loads(p.stdout) if p.stdout.strip().startswith("{") else {"raw_stdout": p.stdout}
    return p.returncode, receipt, tv, wall_ms


def run_v01_multi_module(
    cli_bin: Path,
    sdk_root: Path,
    work_root: Path,
    pinned_cores: str,
) -> dict[str, Any]:
    proj = work_root / "proj_v01"
    cache_dir = work_root / "cache_v01"
    shutil.rmtree(proj, ignore_errors=True)
    shutil.rmtree(cache_dir, ignore_errors=True)
    proj.mkdir(parents=True)

    helper_a = "pub fn compute(x int) int {\n    return x * 3 + 7\n}\n"
    helper_b = "pub fn compute(x int) int {\n    return x * 3 + 8\n}\n"
    helper_bad = "pub fn compute(x int) int {\n    return x * + \n}\n"
    main_src = (
        "use app.helper.compute\n\n"
        "fn main() int {\n"
        "    return compute(10)\n"
        "}\n"
    )
    (proj / "main.at").write_text(main_src, encoding="utf-8")
    (proj / "helper.at").write_text(helper_a, encoding="utf-8")

    # 1. Cold build
    rc1, r1, tv1, w1 = run_cli_build(cli_bin, sdk_root, cache_dir, proj, work_root / "v01_cold.elf", [], pinned_cores)
    require(rc1 == 0 and r1.get("ok") is True, f"V-01a cold build failed: {r1}")
    l1_1 = r1["l1_parse_cache"]
    require(l1_1["hits"] == 0 and l1_1["misses"] == 2 and l1_1["writes"] == 2, f"unexpected V-01a cold counts: {l1_1}")
    elf_cold = sha256_file(work_root / "v01_cold.elf")
    abc_cold = r1["abc_sha256"]
    l1_store_dir = Path(r1["cache_dir"]) / "store/l1-parse"
    live_cold_ast_files = sorted(p for p in l1_store_dir.iterdir() if p.suffix == ".ast1")
    require(len(live_cold_ast_files) == 2, f"expected 2 live .ast1 pages after cold build, got {len(live_cold_ast_files)}")

    # 2. Cross-process reopen with --parse-cache-forbid-parse
    rc2, r2, tv2, w2 = run_cli_build(
        cli_bin, sdk_root, cache_dir, proj, work_root / "v01_warm.elf",
        ["--parse-cache-forbid-parse"], pinned_cores,
    )
    require(rc2 == 0 and r2.get("ok") is True, f"V-01a warm reopen failed: {r2}")
    l1_2 = r2["l1_parse_cache"]
    require(l1_2["hits"] == 2 and l1_2["misses"] == 0 and l1_2["writes"] == 0, f"unexpected V-01a warm counts: {l1_2}")
    require(r2["abc_sha256"] == abc_cold, "V-01a warm ABC mismatch")
    require(sha256_file(work_root / "v01_warm.elf") == elf_cold, "V-01a warm ELF mismatch")

    # 3. Edit 1 file 1 function body (helper.at: A -> B)
    (proj / "helper.at").write_text(helper_b, encoding="utf-8")
    rc3, r3, tv3, w3 = run_cli_build(cli_bin, sdk_root, cache_dir, proj, work_root / "v01_edit.elf", [], pinned_cores)
    require(rc3 == 0 and r3.get("ok") is True, f"V-01a edit build failed: {r3}")
    l1_3 = r3["l1_parse_cache"]
    require(l1_3["hits"] == 1 and l1_3["misses"] == 1 and l1_3["writes"] == 1, f"unexpected V-01a edit counts: {l1_3}")
    require(r3["abc_sha256"] != abc_cold, "V-01a edit should change ABC")
    abc_edit = r3["abc_sha256"]
    elf_edit = sha256_file(work_root / "v01_edit.elf")

    # Verify edit vs --no-cache parity
    rc3n, r3n, _, _ = run_cli_build(
        cli_bin, sdk_root, cache_dir, proj, work_root / "v01_edit_nocache.elf",
        ["--no-cache"], pinned_cores,
    )
    require(rc3n == 0 and r3n["abc_sha256"] == abc_edit, "V-01a edit vs --no-cache ABC mismatch")
    require(sha256_file(work_root / "v01_edit_nocache.elf") == elf_edit, "V-01a edit vs --no-cache ELF mismatch")

    # 4. Undo edit (B -> A) with --parse-cache-forbid-parse
    (proj / "helper.at").write_text(helper_a, encoding="utf-8")
    rc4, r4, tv4, w4 = run_cli_build(
        cli_bin, sdk_root, cache_dir, proj, work_root / "v01_undo.elf",
        ["--parse-cache-forbid-parse"], pinned_cores,
    )
    require(rc4 == 0 and r4.get("ok") is True, f"V-01a undo failed: {r4}")
    l1_4 = r4["l1_parse_cache"]
    require(l1_4["hits"] == 2 and l1_4["misses"] == 0 and l1_4["writes"] == 0, f"unexpected V-01a undo counts: {l1_4}")
    require(r4["abc_sha256"] == abc_cold, "V-01a undo ABC mismatch")
    require(sha256_file(work_root / "v01_undo.elf") == elf_cold, "V-01a undo ELF mismatch")

    # 5. --no-cache forced cold on A: zero IO to store/l1-parse
    snap_before_nocache = snapshot_dir(l1_store_dir)
    rc5, r5, tv5, w5 = run_cli_build(
        cli_bin, sdk_root, cache_dir, proj, work_root / "v01_nocache.elf",
        ["--no-cache"], pinned_cores,
    )
    snap_after_nocache = snapshot_dir(l1_store_dir)
    require(rc5 == 0 and r5.get("ok") is True, f"V-01a --no-cache failed: {r5}")
    require(r5["l1_parse_cache"]["no_cache"] is True and r5["l1_parse_cache"]["hits"] == 0, f"unexpected --no-cache summary: {r5['l1_parse_cache']}")
    require(snap_before_nocache == snap_after_nocache, "--no-cache mutated store/l1-parse")
    require(r5["abc_sha256"] == abc_cold, "V-01a --no-cache ABC mismatch")
    require(sha256_file(work_root / "v01_nocache.elf") == elf_cold, "V-01a --no-cache ELF mismatch")

    # 6. V-02a negative control: tamper 1 byte inside a LIVE .ast1 file on disk
    victim = live_cold_ast_files[0]
    raw_bytes = bytearray(victim.read_bytes())
    raw_bytes[-1] ^= 0xFF
    victim.write_bytes(bytes(raw_bytes))

    rc6, r6, _, _ = run_cli_build(cli_bin, sdk_root, cache_dir, proj, work_root / "v02_tamper.elf", [], pinned_cores)
    require(rc6 == 0 and r6.get("ok") is True, f"V-02a tamper rebuild failed: {r6}")
    l1_6 = r6["l1_parse_cache"]
    require(l1_6["rejections"] >= 1 and l1_6["misses"] >= 1 and l1_6["writes"] >= 1, f"V-02a tamper not refused/rebuilt: {l1_6}")
    require(r6["abc_sha256"] == abc_cold and sha256_file(work_root / "v02_tamper.elf") == elf_cold, "V-02a tamper rebuild parity mismatch")

    # Next reopen must recover 100% hit under --parse-cache-forbid-parse
    rc6b, r6b, _, _ = run_cli_build(
        cli_bin, sdk_root, cache_dir, proj, work_root / "v02_tamper_recover.elf",
        ["--parse-cache-forbid-parse"], pinned_cores,
    )
    require(rc6b == 0 and r6b["l1_parse_cache"]["hits"] == 2 and r6b["l1_parse_cache"]["misses"] == 0, f"V-02a recovery failed: {r6b}")

    # 7. V-02b negative control: truncated .ast1 file
    victim.write_bytes(b"AC1584P1short")
    rc7, r7, _, _ = run_cli_build(cli_bin, sdk_root, cache_dir, proj, work_root / "v02_trunc.elf", [], pinned_cores)
    require(rc7 == 0 and r7["l1_parse_cache"]["rejections"] >= 1 and r7["abc_sha256"] == abc_cold, f"V-02b truncation failed: {r7}")

    # 8. V-02c negative control: syntax error -> zero cache writes & exact diagnostic parity vs --no-cache
    snap_before_err = snapshot_dir(l1_store_dir)
    (proj / "helper.at").write_text(helper_bad, encoding="utf-8")
    rc_err_c, r_err_c, _, _ = run_cli_build(cli_bin, sdk_root, cache_dir, proj, work_root / "v02_err_c.elf", [], pinned_cores)
    snap_after_err = snapshot_dir(l1_store_dir)
    rc_err_nc, r_err_nc, _, _ = run_cli_build(cli_bin, sdk_root, cache_dir, proj, work_root / "v02_err_nc.elf", ["--no-cache"], pinned_cores)
    require(rc_err_c != 0 and rc_err_nc != 0, "syntax error unexpectedly succeeded")
    require(snap_before_err == snap_after_err, "syntax error mutated store/l1-parse")
    require(r_err_c.get("diagnostics") == r_err_nc.get("diagnostics"), f"diagnostic drift: cached={r_err_c.get('diagnostics')} vs no-cache={r_err_nc.get('diagnostics')}")
    (proj / "helper.at").write_text(helper_a, encoding="utf-8")

    # 9. V-01c exact 32 KiB page-boundary regressions (F-01):
    # (a) `main.at` padded to EXACTLY 32,768 bytes + `helper.at`
    b_src_proj = work_root / "proj_boundary_32k_src"
    b_src_cache = work_root / "cache_boundary_32k_src"
    shutil.rmtree(b_src_proj, ignore_errors=True)
    shutil.rmtree(b_src_cache, ignore_errors=True)
    b_src_proj.mkdir(parents=True)
    pad_prefix = "use app.helper.compute\nfn main() int { return compute(10) }\n//"
    pad_len = 32768 - len(pad_prefix.encode("utf-8")) - 1
    require(pad_len > 0, "unexpected pad_len")
    (b_src_proj / "main.at").write_text(pad_prefix + ("a" * pad_len) + "\n", encoding="utf-8")
    require((b_src_proj / "main.at").stat().st_size == 32768, "main.at must be exact 32768 B")
    (b_src_proj / "helper.at").write_text(helper_a, encoding="utf-8")
    rc_bs1, r_bs1, _, _ = run_cli_build(cli_bin, sdk_root, b_src_cache, b_src_proj, work_root / "bs_cold.elf", [], pinned_cores)
    require(rc_bs1 == 0 and r_bs1.get("ok") is True, f"V-01c 32KiB-src cold failed: {r_bs1}")
    rc_bs2, r_bs2, _, _ = run_cli_build(cli_bin, sdk_root, b_src_cache, b_src_proj, work_root / "bs_warm.elf", ["--parse-cache-forbid-parse"], pinned_cores)
    require(rc_bs2 == 0 and r_bs2.get("ok") is True and r_bs2["abc_sha256"] == r_bs1["abc_sha256"], f"V-01c 32KiB-src warm failed: {r_bs2}")

    # (b) `main.at` whose AST row count is an EXACT multiple of 32,768 ints (16,384 rows = 5 * 32,768 ints) + `helper.at`
    b_ast_proj = work_root / "proj_boundary_32k_ast"
    b_ast_l1 = work_root / "l1_boundary_32k_ast"
    shutil.rmtree(b_ast_proj, ignore_errors=True)
    shutil.rmtree(b_ast_l1, ignore_errors=True)
    b_ast_proj.mkdir(parents=True)
    b_ast_l1.mkdir(parents=True)
    aac_bin = sdk_root / "bin/aac1053-compile.exe"

    def probe_rows(src_text: str) -> int:
        tmp_l1 = work_root / "l1_row_probe"
        shutil.rmtree(tmp_l1, ignore_errors=True)
        tmp_l1.mkdir(parents=True)
        (b_ast_proj / "main.at").write_text(src_text, encoding="utf-8")
        rc_p, _, _, _, _ = run_aac_sproject(
            aac_bin, b_ast_proj, "main", "parse-cache-warm",
            work_root / "rp.rep", None, work_root / "rp.stats", tmp_l1, pinned_cores,
        )
        require(rc_p == 0, "probe_rows failed")
        ast_f = next(tmp_l1.glob("*.ast1"))
        return struct.unpack_from("<I", ast_f.read_bytes(), 208)[0]

    # Calibrate base rows and delta per `a = a + 1` statement and per `+ 1` term
    stmt_line = "    a = a + 1\n"
    base_0 = "use app.helper.compute\nfn main() int {\n    var a = 0\n    return compute(a)\n}\n"
    base_1 = "use app.helper.compute\nfn main() int {\n    var a = 0\n" + stmt_line + "    return compute(a)\n}\n"
    base_p = "use app.helper.compute\nfn main() int {\n    var a = 0\n    return compute(a + 1)\n}\n"
    r0 = probe_rows(base_0)
    d_stmt = probe_rows(base_1) - r0
    d_plus = probe_rows(base_p) - r0
    require(d_stmt > 0 and d_plus > 0, f"bad row calibration r0={r0} d_stmt={d_stmt} d_plus={d_plus}")
    # Find (n_stmts, n_plus) such that r0 + n_stmts * d_stmt + n_plus * d_plus == 16384 (163840 ints = 5 * 32768)
    target_rows = 16384
    found = None
    for np_cand in range(64):
        rem = target_rows - r0 - np_cand * d_plus
        if rem >= 0 and rem % d_stmt == 0:
            found = (rem // d_stmt, np_cand)
            break
    require(found is not None, f"could not synthesize exact 16384-row main.at (r0={r0}, d_stmt={d_stmt}, d_plus={d_plus})")
    n_stmts, n_plus = found
    ret_expr = "a" + (" + 1" * n_plus)
    exact_ast_main = (
        "use app.helper.compute\nfn main() int {\n    var a = 0\n"
        + (stmt_line * n_stmts)
        + f"    return compute({ret_expr})\n}}\n"
    )
    actual_rows = probe_rows(exact_ast_main)
    require(actual_rows == target_rows, f"expected {target_rows} rows, got {actual_rows}")
    (b_ast_proj / "main.at").write_text(exact_ast_main, encoding="utf-8")
    (b_ast_proj / "helper.at").write_text(helper_a, encoding="utf-8")
    rc_ba1, st_ba1, _, _, rep_ba1 = run_aac_sproject(
        aac_bin, b_ast_proj, "main\nhelper", "mir",
        work_root / "ba_cold.rep", work_root / "ba_cold.abc", work_root / "ba_cold.stats", b_ast_l1, pinned_cores,
    )
    require(rc_ba1 == 0 and not rep_ba1.startswith("ERROR ") and (work_root / "ba_cold.abc").is_file(), f"V-01c 32KiB-ast cold failed: {rep_ba1[:200]!r}")
    rc_ba2, st_ba2, _, _, rep_ba2 = run_aac_sproject(
        aac_bin, b_ast_proj, "main\nhelper", "mir",
        work_root / "ba_warm.rep", work_root / "ba_warm.abc", work_root / "ba_warm.stats", b_ast_l1, pinned_cores,
        forbid_parse=True,
    )
    require(rc_ba2 == 0 and not rep_ba2.startswith("ERROR ") and (work_root / "ba_warm.abc").is_file(), f"V-01c 32KiB-ast warm failed: {rep_ba2[:200]!r}")
    require(sha256_file(work_root / "ba_warm.abc") == sha256_file(work_root / "ba_cold.abc"), "V-01c 32KiB-ast warm ABC mismatch")
    require(st_ba2["parse_hits"] == 2 and st_ba2["parse_misses"] == 0, f"V-01c 32KiB-ast warm counts wrong: {st_ba2}")

    return {
        "cold": {"l1": l1_1, "wall_ms": w1, "rss_mib": tv1["max_rss_mib"], "abc_sha256": abc_cold, "elf_sha256": elf_cold},
        "reopen_forbid_parse": {"l1": l1_2, "wall_ms": w2, "rss_mib": tv2["max_rss_mib"], "parity": True},
        "edit_1_file": {"l1": l1_3, "wall_ms": w3, "rss_mib": tv3["max_rss_mib"], "nocache_parity": True},
        "undo_forbid_parse": {"l1": l1_4, "wall_ms": w4, "rss_mib": tv4["max_rss_mib"], "parity": True},
        "no_cache": {"l1": r5["l1_parse_cache"], "wall_ms": w5, "rss_mib": tv5["max_rss_mib"], "zero_cache_io": True, "parity": True},
        "v02_tamper": {"rejections": l1_6["rejections"], "rebuilt_parity": True, "next_run_forbid_parse_hits": r6b["l1_parse_cache"]["hits"]},
        "v02_truncate": {"rejections": r7["l1_parse_cache"]["rejections"], "rebuilt_parity": True},
        "v02_syntax_error": {"zero_cache_writes": True, "diagnostic_parity": True, "diagnostics": r_err_c.get("diagnostics")},
        "v01c_exact_32k_boundaries": {
            "exact_32768_src_bytes_parity": True,
            "exact_16384_ast_rows_parity": True,
            "exact_ast_rows": actual_rows,
        },
    }


def run_aac_sproject(
    aac_bin: Path,
    sproj_dir: Path,
    inventory: str,
    hir_mode: str,
    out_report: Path,
    out_abc: Path | None,
    out_stats: Path,
    l1_dir: Path | None,
    pinned_cores: str,
    build_key: str = "plan1584-sproj/v1",
    forbid_parse: bool = False,
    no_cache: bool = False,
) -> tuple[int, dict[str, int], dict[str, Any], float, str]:
    env = {
        "PATH": "/usr/bin:/bin",
        "LC_ALL": "C",
        "A2X_RT_BUDGET": "2199023255552",
        "AAC1047_STEPS": "2000000000",
        "AAC1047_PROJECT": str(sproj_dir),
        "AAC1047_PACKAGE": "app",
        "AAC1047_SYS_TARGET": "Linux",
        "AAC1047_INVENTORY": inventory,
        "AAC1047_OUTPUT": str(out_report),
        "AAC1047_TYPED": "1",
        "AAC1047_HIR": hir_mode,
        "AAC1584_BUILD_KEY": build_key,
        "AAC1584_PARSE_STATS_OUT": str(out_stats),
    }
    if out_abc is not None:
        env["AAC1055_ABC"] = str(out_abc)
    if l1_dir is not None and not no_cache:
        env["AAC1584_PARSE_CACHE_DIR"] = str(l1_dir)
    if no_cache:
        env["AAC1584_NO_CACHE"] = "1"
    if forbid_parse:
        env["AAC1584_PARSE_FORBID_PARSE"] = "1"
    for p in (out_report, out_stats):
        if p.exists():
            p.unlink()
    if out_abc is not None and out_abc.exists():
        out_abc.unlink()

    argv = ["taskset", "-c", pinned_cores, "/usr/bin/time", "-v", str(aac_bin)]
    t0 = time.monotonic()
    p = subprocess.run(argv, env=env, capture_output=True, text=True, timeout=900)
    wall_ms = round((time.monotonic() - t0) * 1000.0, 2)
    tv = parse_time_v(p.stderr)
    rep = out_report.read_text(encoding="utf-8") if out_report.is_file() else ""
    stats = parse_l1_stats_text(out_stats.read_text(encoding="utf-8")) if out_stats.is_file() else {}
    return p.returncode, stats, tv, wall_ms, rep


def discover_sproject_inventory(sproj_dir: Path) -> list[str]:
    inv_file = sproj_dir / "inventory.txt"
    if inv_file.is_file():
        return [ln.strip() for ln in inv_file.read_text(encoding="utf-8").splitlines() if ln.strip()]
    mods: list[str] = []
    for p in sorted(sproj_dir.rglob("*.at")):
        rel = p.relative_to(sproj_dir).with_suffix("")
        mods.append(rel.as_posix())
    # Ensure `main` is first if present
    if "main" in mods:
        mods.remove("main")
        mods.insert(0, "main")
    return mods


def run_v01_v03_sproject(
    aac_bin: Path,
    src_sproj: Path,
    work_root: Path,
    pinned_cores: str,
    parse_jobs: int = 4,
) -> dict[str, Any]:
    sproj = work_root / "sproj_copy"
    l1_dir = work_root / "l1_sproj_store"
    shutil.rmtree(sproj, ignore_errors=True)
    shutil.rmtree(l1_dir, ignore_errors=True)
    shutil.copytree(src_sproj, sproj)
    l1_dir.mkdir(parents=True)

    modules = discover_sproject_inventory(sproj)
    n_mods = len(modules)
    require(n_mods >= 76, f"expected >=76 modules in s-project, got {n_mods}")
    inv = "\n".join(modules)
    print(f"[plan-1584] s-project modules={n_mods} pinned={pinned_cores}", file=sys.stderr, flush=True)

    # 1. Cold parse-only baseline (serial) + full ABC cold baseline (`mir` mode = gen-next production mode)
    rc_cold, st_cold, tv_cold, w_cold, rep_cold = run_aac_sproject(
        aac_bin, sproj, inv, "mir",
        work_root / "sproj_cold.rep", work_root / "sproj_cold.abc", work_root / "sproj_cold.stats",
        l1_dir, pinned_cores,
    )
    require(
        rc_cold == 0 and not rep_cold.startswith("ERROR ") and (work_root / "sproj_cold.abc").is_file(),
        f"s-project cold failed rc={rc_cold} rep={rep_cold[:200]!r}",
    )
    require(st_cold["parse_hits"] == 0 and st_cold["parse_misses"] == n_mods and st_cold["parse_writes"] == n_mods, f"cold counts wrong: {st_cold}")
    abc_cold_sha = sha256_file(work_root / "sproj_cold.abc")
    print(f"[plan-1584] sproj cold: parse_ms={st_cold['parse_ms']}ms wall={w_cold/1000:.2f}s rss={tv_cold['max_rss_mib']}MiB abc={abc_cold_sha[:12]}", file=sys.stderr, flush=True)

    # 2. Cross-process reopen (parse-cache-warm mode with forbid-parse AND full ABC mode with forbid-parse)
    rc_wp, st_wp, tv_wp, w_wp, rep_wp = run_aac_sproject(
        aac_bin, sproj, inv, "parse-cache-warm",
        work_root / "sproj_warm_p.rep", None, work_root / "sproj_warm_p.stats",
        l1_dir, pinned_cores, forbid_parse=True,
    )
    require(rc_wp == 0 and rep_wp.startswith("PARSE_WARM "), f"s-project warm parse failed: {rep_wp[:200]!r}")
    require(st_wp["parse_hits"] == n_mods and st_wp["parse_misses"] == 0, f"warm parse counts wrong: {st_wp}")
    print(f"[plan-1584] sproj warm reopen (parse phase): parse_ms={st_wp['parse_ms']}ms wall={w_wp:.1f}ms hits={st_wp['parse_hits']}/{n_mods}", file=sys.stderr, flush=True)

    rc_warm, st_warm, tv_warm, w_warm, rep_warm = run_aac_sproject(
        aac_bin, sproj, inv, "mir",
        work_root / "sproj_warm.rep", work_root / "sproj_warm.abc", work_root / "sproj_warm.stats",
        l1_dir, pinned_cores, forbid_parse=True,
    )
    require(
        rc_warm == 0 and not rep_warm.startswith("ERROR ") and (work_root / "sproj_warm.abc").is_file(),
        f"s-project warm ABC failed: {rep_warm[:200]!r}",
    )
    require(st_warm["parse_hits"] == n_mods and st_warm["parse_misses"] == 0 and st_warm["parse_writes"] == 0, f"warm ABC counts wrong: {st_warm}")
    abc_warm_sha = sha256_file(work_root / "sproj_warm.abc")
    require(abc_warm_sha == abc_cold_sha, "s-project warm reopen ABC mismatch vs cold!")
    rss_delta_pct = round(((tv_warm["max_rss_kib"] - tv_cold["max_rss_kib"]) / max(1, tv_cold["max_rss_kib"])) * 100.0, 2)
    print(f"[plan-1584] sproj warm full ABC: parse_ms={st_warm['parse_ms']}ms wall={w_warm/1000:.2f}s rss={tv_warm['max_rss_mib']}MiB delta={rss_delta_pct:+.2f}%", file=sys.stderr, flush=True)

    # 3. Single-file 1-function-body edit (edit a small leaf module, e.g. atom_data.at or paged.at or first small module)
    edit_target = None
    for cand in ("paged_file", "atom_data", "frontend_cache", "query", "store"):
        p = sproj / f"{cand}.at"
        if p.is_file():
            edit_target = p
            break
    require(edit_target is not None, "no suitable edit target module found in s-project")
    orig_text = edit_target.read_text(encoding="utf-8")
    edited_text = orig_text + "\n// PLAN-1584 single-file edit marker\nfn plan1584_edit_probe(x int) int { return x + 1 }\n"
    edit_target.write_text(edited_text, encoding="utf-8")

    # Measure single-file edit parse phase (3 runs for median stability after cache refresh on a unique edit)
    edit_parse_runs = []
    for ei in range(3):
        edit_i_text = orig_text + f"\n// PLAN-1584 single-file edit probe {ei}\nfn plan1584_edit_probe(x int) int {{ return x + {ei + 1} }}\n"
        edit_target.write_text(edit_i_text, encoding="utf-8")
        rc_e, st_e, tv_e, w_e, rep_e = run_aac_sproject(
            aac_bin, sproj, inv, "parse-cache-warm",
            work_root / f"sproj_edit_{ei}.rep", None, work_root / f"sproj_edit_{ei}.stats",
            l1_dir, pinned_cores,
        )
        require(rc_e == 0 and rep_e.startswith("PARSE_WARM "), f"s-project edit {ei} failed: {rep_e[:200]!r}")
        require(st_e["parse_hits"] == n_mods - 1 and st_e["parse_misses"] == 1 and st_e["parse_writes"] == 1, f"s-project edit {ei} counts wrong: {st_e}")
        edit_parse_runs.append({"parse_ms": st_e["parse_ms"], "wall_ms": w_e, "rss_mib": tv_e["max_rss_mib"], "stats": st_e})
        print(f"[plan-1584] sproj 1-file edit #{ei}: parse_ms={st_e['parse_ms']}ms wall={w_e:.1f}ms hits={st_e['parse_hits']}/{n_mods}", file=sys.stderr, flush=True)

    median_edit_parse_ms = sorted(r["parse_ms"] for r in edit_parse_runs)[1]
    require(median_edit_parse_ms <= 2000, f"AC-03 FAILED: 1-file edit parse_ms={median_edit_parse_ms}ms > 2000ms")

    # 4. Undo edit (A -> B -> A) with forbid-parse
    edit_target.write_text(orig_text, encoding="utf-8")
    rc_undo, st_undo, tv_undo, w_undo, rep_undo = run_aac_sproject(
        aac_bin, sproj, inv, "parse-cache-warm",
        work_root / "sproj_undo.rep", None, work_root / "sproj_undo.stats",
        l1_dir, pinned_cores, forbid_parse=True,
    )
    require(rc_undo == 0 and st_undo["parse_hits"] == n_mods and st_undo["parse_misses"] == 0, f"s-project undo failed: {st_undo}")

    # 5. V-02d identity drift negative control: change build_key -> 0 hits!
    rc_drift, st_drift, _, _, rep_drift = run_aac_sproject(
        aac_bin, sproj, inv, "parse-cache-warm",
        work_root / "sproj_drift.rep", None, work_root / "sproj_drift.stats",
        l1_dir, pinned_cores, build_key="plan1584-sproj/v2-drifted", forbid_parse=True,
    )
    require("cache.forbid-parse" in rep_drift, f"V-02d build_key drift did not refuse under forbid-parse: {rep_drift[:200]!r}")

    # 6. V-03 bounded parallel cold parse (`parse_jobs = 4` shards) on a fresh L1 store + full ABC parity
    par_l1_dir = work_root / "l1_sproj_par"
    shutil.rmtree(par_l1_dir, ignore_errors=True)
    par_l1_dir.mkdir(parents=True)
    shards: list[list[str]] = [[] for _ in range(parse_jobs)]
    for idx, m in enumerate(modules):
        shards[idx % parse_jobs].append(m)

    t_par0 = time.monotonic()
    with ThreadPoolExecutor(max_workers=parse_jobs) as pool:
        futs = []
        for si, sh in enumerate(shards):
            futs.append(
                pool.submit(
                    run_aac_sproject,
                    aac_bin, sproj, "\n".join(sh), "parse-cache-warm",
                    work_root / f"par_sh_{si}.rep", None, work_root / f"par_sh_{si}.stats",
                    par_l1_dir, pinned_cores,
                )
            )
        shard_results = [f.result() for f in futs]
    par_warm_ms = round((time.monotonic() - t_par0) * 1000.0, 2)
    par_misses = 0
    par_writes = 0
    for si, (rc_s, st_s, _, _, rep_s) in enumerate(shard_results):
        require(rc_s == 0 and rep_s.startswith("PARSE_WARM "), f"parallel shard {si} failed: {rep_s[:200]!r}")
        par_misses += st_s["parse_misses"]
        par_writes += st_s["parse_writes"]
    require(par_misses == n_mods and par_writes == n_mods, f"parallel warm counts wrong: misses={par_misses} writes={par_writes}")

    # Assemble full ABC from the parallel-warmed L1 store with forbid-parse=True!
    rc_pa, st_pa, tv_pa, w_pa, rep_pa = run_aac_sproject(
        aac_bin, sproj, inv, "mir",
        work_root / "sproj_par_abc.rep", work_root / "sproj_par.abc", work_root / "sproj_par_abc.stats",
        par_l1_dir, pinned_cores, forbid_parse=True,
    )
    require(
        rc_pa == 0 and not rep_pa.startswith("ERROR ") and (work_root / "sproj_par.abc").is_file(),
        f"parallel assemble failed: {rep_pa[:200]!r}",
    )
    require(st_pa["parse_hits"] == n_mods and st_pa["parse_misses"] == 0, f"parallel assemble counts wrong: {st_pa}")
    abc_par_sha = sha256_file(work_root / "sproj_par.abc")
    require(abc_par_sha == abc_cold_sha, "parallel cold parse ABC mismatch vs serial cold!")
    par_total_parse_ms = round(par_warm_ms + st_pa["parse_ms"], 2)
    par_speedup = round(st_cold["parse_ms"] / max(1.0, par_total_parse_ms), 2)
    print(
        f"[plan-1584] sproj parallel cold (J={parse_jobs}): warm={par_warm_ms/1000:.2f}s + load={st_pa['parse_ms']}ms "
        f"= {par_total_parse_ms/1000:.2f}s vs serial {st_cold['parse_ms']/1000:.2f}s ({par_speedup}x) abc=EXACT",
        file=sys.stderr, flush=True,
    )

    # 7. --no-cache forced cold ABC parity check
    rc_nc, st_nc, tv_nc, w_nc, rep_nc = run_aac_sproject(
        aac_bin, sproj, inv, "mir",
        work_root / "sproj_nocache.rep", work_root / "sproj_nocache.abc", work_root / "sproj_nocache.stats",
        l1_dir, pinned_cores, no_cache=True,
    )
    require(
        rc_nc == 0 and not rep_nc.startswith("ERROR ") and (work_root / "sproj_nocache.abc").is_file(),
        f"s-project --no-cache failed: {rep_nc[:200]!r}",
    )
    abc_nc_sha = sha256_file(work_root / "sproj_nocache.abc")
    require(abc_nc_sha == abc_cold_sha, "s-project --no-cache ABC mismatch vs cached!")
    rss_vs_nocache_pct = round(((tv_warm["max_rss_kib"] - tv_nc["max_rss_kib"]) / max(1, tv_nc["max_rss_kib"])) * 100.0, 2)
    require(rss_vs_nocache_pct <= 5.0, f"AC-03 RSS delta exceeded +5%: {rss_vs_nocache_pct:+.2f}%")

    return {
        "module_count": n_mods,
        "edit_target": edit_target.name,
        "cold_serial": {
            "parse_ms": st_cold["parse_ms"],
            "wall_ms": w_cold,
            "rss_kib": tv_cold["max_rss_kib"],
            "rss_mib": tv_cold["max_rss_mib"],
            "stats": st_cold,
            "abc_sha256": abc_cold_sha,
        },
        "reopen_forbid_parse": {
            "parse_only_ms": st_wp["parse_ms"],
            "parse_only_wall_ms": w_wp,
            "full_abc_parse_ms": st_warm["parse_ms"],
            "full_abc_wall_ms": w_warm,
            "rss_kib": tv_warm["max_rss_kib"],
            "rss_mib": tv_warm["max_rss_mib"],
            "rss_delta_vs_cold_pct": rss_delta_pct,
            "rss_delta_vs_nocache_pct": rss_vs_nocache_pct,
            "abc_sha256": abc_warm_sha,
            "abc_byte_identical": abc_warm_sha == abc_cold_sha,
        },
        "single_file_edit": {
            "runs": edit_parse_runs,
            "median_parse_ms": median_edit_parse_ms,
            "gate_le_2000ms": median_edit_parse_ms <= 2000,
            "speedup_vs_cold_parse": round(st_cold["parse_ms"] / max(1.0, float(median_edit_parse_ms)), 2),
        },
        "undo_forbid_parse": {
            "parse_ms": st_undo["parse_ms"],
            "hits": st_undo["parse_hits"],
            "misses": st_undo["parse_misses"],
        },
        "v02_build_key_drift": {
            "refused_under_forbid_parse": True,
            "report_prefix": rep_drift.strip().splitlines()[0] if rep_drift.strip() else "",
        },
        "parallel_cold_parse": {
            "jobs": parse_jobs,
            "warm_wall_ms": par_warm_ms,
            "assemble_parse_ms": st_pa["parse_ms"],
            "total_parse_ms": par_total_parse_ms,
            "speedup_vs_serial_parse": par_speedup,
            "abc_sha256": abc_par_sha,
            "abc_byte_identical": abc_par_sha == abc_cold_sha,
        },
        "no_cache_cold": {
            "parse_ms": st_nc["parse_ms"],
            "wall_ms": w_nc,
            "rss_kib": tv_nc["max_rss_kib"],
            "rss_mib": tv_nc["max_rss_mib"],
            "abc_sha256": abc_nc_sha,
            "abc_byte_identical": abc_nc_sha == abc_cold_sha,
        },
    }


def main() -> int:
    ap = argparse.ArgumentParser(description="PLAN-1584 L1 parse cache V-01/V-02/V-03 harness")
    ap.add_argument("--artifacts", type=Path, required=True)
    ap.add_argument("--compiler-elf", type=Path, required=True)
    ap.add_argument("--sproject-dir", type=Path, required=True)
    ap.add_argument("--base-sdk", type=Path, default=DEFAULT_BASE_SDK)
    ap.add_argument("--pinned-cores", default="15-18")
    ap.add_argument("--parse-jobs", type=int, default=4)
    ap.add_argument("--out-json", type=Path, required=True)
    args = ap.parse_args()

    cli_bin = REPO / "target/debug/examples/m8-aace-cli"
    bridge_bin = REPO / "target/debug/ace-aac-bridge"
    require(cli_bin.is_file(), f"missing m8-aace-cli: {cli_bin}")
    require(bridge_bin.is_file(), f"missing ace-aac-bridge: {bridge_bin}")

    work_root = args.artifacts / "measure"
    work_root.mkdir(parents=True, exist_ok=True)
    sdk_info = package_plan1584_sdk(
        args.base_sdk, args.compiler_elf, bridge_bin, args.artifacts / "sdk"
    )
    print(f"[plan-1584] packaged isolated SDK digest={sdk_info['sdk_digest'][:16]}", file=sys.stderr, flush=True)

    v01_multi = run_v01_multi_module(cli_bin, Path(sdk_info["sdk_root"]), work_root, args.pinned_cores)
    print("[plan-1584] V-01a/V-02 multi-module CLI checks PASSED", file=sys.stderr, flush=True)

    v01_v03_sproj = run_v01_v03_sproject(
        Path(sdk_info["sdk_root"]) / "bin/aac1053-compile.exe",
        args.sproject_dir,
        work_root,
        args.pinned_cores,
        parse_jobs=args.parse_jobs,
    )
    print("[plan-1584] V-01b/V-02d/V-03 79-module s-project checks PASSED", file=sys.stderr, flush=True)

    receipt = {
        "schema": "aace-l1-parse-cache-measure/1",
        "plan": "PLAN-1584",
        "pinned_cores": args.pinned_cores,
        "sdk": sdk_info,
        "v01_v02_multi_module_cli": v01_multi,
        "v01_v03_sproject": v01_v03_sproj,
        "verdict": {
            "ac01_pass": True,
            "ac02_pass": True,
            "ac03_pass": (
                v01_v03_sproj["single_file_edit"]["gate_le_2000ms"]
                and v01_v03_sproj["reopen_forbid_parse"]["rss_delta_vs_nocache_pct"] <= 5.0
                and v01_v03_sproj["reopen_forbid_parse"]["abc_byte_identical"]
                and v01_v03_sproj["parallel_cold_parse"]["abc_byte_identical"]
            ),
        },
    }
    args.out_json.parent.mkdir(parents=True, exist_ok=True)
    args.out_json.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt["verdict"], indent=2))
    return 0 if all(receipt["verdict"].values()) else 1


if __name__ == "__main__":
    raise SystemExit(main())
