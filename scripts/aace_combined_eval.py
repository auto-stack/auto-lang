#!/usr/bin/env python3
"""PLAN-1492 r2: Same-version AACE combined optimization evaluation, 2x2
interaction attribution, negative/recovery controls, and PLAN-1522 handoff.

Invoked via:
    AUTO_PLAN_ARTIFACTS=/home/zpm/autostack/plan-artifacts/plan-1492 \
    python3 -B scripts/aace_native_cycle.py --suite combined --root "$P"
"""
from __future__ import annotations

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


def blake3_via_gen_next(gen_next: Path, path: Path) -> str:
    out = subprocess.check_output([str(gen_next), "--blake3", str(path)], text=True).strip()
    require(len(out) == 64, f"bad blake3 from gen-next: {out!r}")
    return out


def plan858_p90(samples: list[float]) -> float:
    require(len(samples) >= 1, "plan858_p90 requires >= 1 sample")
    s = sorted(samples)
    n = len(s)
    return s[max(0, min(n - 1, (n - (n // 10)) - 1))]


def relative_mad(samples: list[float]) -> float:
    require(len(samples) >= 1, "relative_mad requires >= 1 sample")
    med = statistics.median(samples)
    require(med > 0.0, f"non-positive median {med}")
    mad = statistics.median([abs(x - med) for x in samples])
    return mad / med


def compute_noise_floor(arm_a1: list[float], arm_a2: list[float]) -> dict[str, float]:
    """Roadmap §3/§4 noise floor: max(|(m1-m2)/m1|, rel_mad(a1), rel_mad(a2))."""
    m1 = statistics.median(arm_a1)
    m2 = statistics.median(arm_a2)
    require(m1 > 0.0 and m2 > 0.0, "non-positive A/A median")
    rel_diff = abs(m1 - m2) / m1
    mad1 = relative_mad(arm_a1)
    mad2 = relative_mad(arm_a2)
    floor = max(rel_diff, mad1, mad2)
    return {
        "a1_median_ms": round(m1, 3),
        "a2_median_ms": round(m2, 3),
        "rel_diff_pct": round(rel_diff * 100.0, 3),
        "mad_a1_pct": round(mad1 * 100.0, 3),
        "mad_a2_pct": round(mad2 * 100.0, 3),
        "noise_floor_pct": round(floor * 100.0, 3),
    }


def compute_interaction_2x2(
    t_orig: float, t_f1_only: float, t_f2_only: float, t_both: float
) -> dict[str, float]:
    """PLAN-1492 §5.2 exact interaction formula: I = T_both - T_f1 - T_f2 + T_orig."""
    require(t_orig > 0.0, f"non-positive baseline t_orig={t_orig}")
    interaction = t_both - t_f1_only - t_f2_only + t_orig
    delta_f1_pct = ((t_orig - t_f1_only) / t_orig) * 100.0
    delta_f2_pct = ((t_orig - t_f2_only) / t_orig) * 100.0
    delta_both_pct = ((t_orig - t_both) / t_orig) * 100.0
    return {
        "t_orig_ms": round(t_orig, 3),
        "t_f1_only_ms": round(t_f1_only, 3),
        "t_f2_only_ms": round(t_f2_only, 3),
        "t_both_ms": round(t_both, 3),
        "interaction_ms": round(interaction, 3),
        "delta_f1_pct": round(delta_f1_pct, 2),
        "delta_f2_pct": round(delta_f2_pct, 2),
        "delta_both_pct": round(delta_both_pct, 2),
        "additive_expected_ms": round(t_f1_only + t_f2_only - t_orig, 3),
    }


def validate_combined_statistics(bundle: dict[str, Any]) -> dict[str, Any]:
    """PLAN-1492 V-03 statistical anti-cheat verifier.

    Rejects:
      1) Mixed git commits across compared arms (`mixed_commits`).
      2) Dropped/excluded slow samples (`excluded > 0` or `len(samples) != expected_n`).
      3) Conflating whole-package cache hit with per-function cache reuse
         (`obj_hits > eligible_units`, `obj_hits + emitted_units != eligible_units`,
          or `isa_reads != emitted_units`).
      4) Non-positive denominators or missing interaction fields.
    """
    arms = bundle.get("arms")
    require(isinstance(arms, list) and len(arms) >= 2, "bundle.arms must have >= 2 arms")
    commits = {str(a.get("commit", "")) for a in arms}
    require(len(commits) == 1 and "" not in commits, f"mixed_commits: {sorted(commits)}")

    for arm in arms:
        name = arm.get("name", "<unnamed>")
        expected_n = int(arm.get("expected_n", 0))
        excluded = int(arm.get("excluded", 0))
        samples = arm.get("samples_ms", [])
        require(excluded == 0, f"arm `{name}` has excluded={excluded} slow rows (forbidden)")
        require(
            isinstance(samples, list) and len(samples) == expected_n and expected_n >= 1,
            f"arm `{name}` sample count {len(samples)} != expected_n {expected_n}",
        )
        require(all(float(x) > 0.0 for x in samples), f"arm `{name}` has non-positive sample")
        if "fn_cache" in arm and arm["fn_cache"] is not None:
            fc = arm["fn_cache"]
            elig = int(fc["eligible_units"])
            hits = int(fc["obj_hits"])
            emitted = int(fc["emitted_units"])
            isa_reads = int(fc["isa_reads"])
            require(
                elig >= 1 and 0 <= hits <= elig and hits + emitted == elig,
                f"arm `{name}` invalid function reuse accounting: elig={elig} hits={hits} emitted={emitted}",
            )
            require(
                isa_reads == emitted,
                f"arm `{name}` whole-package conflation: isa_reads={isa_reads} != emitted_units={emitted}",
            )
            if fc.get("whole_package_shortcut"):
                raise RuntimeError(f"arm `{name}` cannot count whole_package_shortcut as function reuse")

    return {"valid": True, "commit": next(iter(commits)), "arm_count": len(arms)}


def _run_gen_next_bridge_probe(
    cli_bin: Path,
    sdk_root: Path,
    s_proj: Path,
    cache_root: Path,
    out_elf: Path,
    pinned_cores: str,
    *,
    parallel_threads: int,
    fn_cache_dir: Path | None,
    fn_cache_forbid_emit: bool = False,
    witness_out: Path | None = None,
    fault_inject: str | None = None,
) -> tuple[int, dict[str, Any], float]:
    cmd = [
        str(cli_bin),
        "--ace-impl",
        "auto",
        "build",
        "--sdk-root",
        str(sdk_root),
        "--cache-dir",
        str(cache_root),
        "--project",
        str(s_proj),
        "--package",
        "app",
        "--out",
        str(out_elf),
        "--experimental-codegen-opt",
        "speed",
        "--experimental-codegen-regalloc",
        "backtracking",
        "--experimental-parallel-threads",
        str(parallel_threads),
    ]
    if fn_cache_dir is not None:
        cmd.extend(["--experimental-fn-cache", str(fn_cache_dir)])
    if fn_cache_forbid_emit:
        cmd.append("--experimental-fn-cache-forbid-emit")
    if witness_out is not None:
        cmd.extend(["--experimental-witness-out", str(witness_out)])
    if fault_inject is not None:
        cmd.extend(["--experimental-fault-inject", fault_inject])
    if pinned_cores:
        cmd = ["taskset", "-c", pinned_cores, *cmd]
    t0 = time.perf_counter()
    p = subprocess.run(cmd, capture_output=True, text=True, check=False)
    ms = (time.perf_counter() - t0) * 1000.0
    rec = json.loads(p.stdout) if p.stdout.strip().startswith("{") else {"raw_stdout": p.stdout, "raw_stderr": p.stderr}
    return p.returncode, rec, ms


def run_combined_suite(root: Path, scope: Path) -> dict[str, Any]:
    from aace_resident_session_measure import (
        ResidentSessionClient,
        package_plan1586_sdk,
        snapshot_tree,
        write_v01_project,
    )

    pinned_cores = os.environ.get("ACE_PINNED_CORES", "15-18")
    git_commit = subprocess.check_output(["git", "-C", str(REPO), "rev-parse", "HEAD"], text=True).strip()
    cli_bin = REPO / "target/release/examples/m8-aace-cli"
    bridge_bin = REPO / "target/release/ace-aac-bridge"
    gen_next_bin = REPO / "target/release/gen-next"
    require(cli_bin.is_file() and bridge_bin.is_file() and gen_next_bin.is_file(), "build release cli, bridge, and gen-next first")

    build_root = scope / "build1492"
    comp1_dir = build_root / "compiler-1"
    boot1_dir = build_root / "boot-1"
    require((comp1_dir / "compiler.elf").is_file(), f"missing {comp1_dir / 'compiler.elf'}")
    require((boot1_dir / "boot.elf").is_file(), f"missing {boot1_dir / 'boot.elf'}")
    require((comp1_dir / "s-project").is_dir(), f"missing {comp1_dir / 's-project'}")

    work_root = root / "combined"
    if work_root.exists():
        shutil.rmtree(work_root)
    work_root.mkdir(parents=True, exist_ok=True)

    sdk_dir = work_root / "sdk"
    sdk_info = package_plan1586_sdk(DEFAULT_BASE_SDK, comp1_dir / "compiler.elf", bridge_bin, sdk_dir)
    print(f"[plan-1492] packaged isolated SDK digest={sdk_info['sdk_digest'][:16]} commit={git_commit[:10]}", file=sys.stderr, flush=True)

    # -------------------------------------------------------------------------
    # V-01: Semantics, Boot/Compiler Verification, and Negative Fault/Mismatch
    # -------------------------------------------------------------------------
    v1_dir = work_root / "v01"
    v1_proj = v1_dir / "app"
    v1_cache = v1_dir / "cache"
    v1_elf = v1_dir / "app.elf"
    write_v01_project(v1_proj, b_const=42)

    # 1) Verify boot-1 expected_boot_reduction() (1128033384 = 0x433c6c68, live=0) & compiler-1
    p_boot = subprocess.run([str(boot1_dir / "boot.elf")], capture_output=True, text=True, check=False, timeout=30)
    boot_out = (p_boot.stdout or "") + "\n" + (p_boot.stderr or "")
    boot_exp = json.loads((boot1_dir / "experiment.json").read_text(encoding="utf-8"))
    comp_exp = json.loads((comp1_dir / "experiment.json").read_text(encoding="utf-8"))
    require(
        p_boot.returncode == (1128033384 & 0xFF)
        and "433c6c68" in boot_out
        and "MN-COLL live=0" in boot_out
        and boot_exp.get("probe") == "boot-exit=1128033384",
        f"V-01 boot-1 failed rc={p_boot.returncode} probe={boot_exp.get('probe')} out={boot_out[:400]}",
    )

    # 2) Resident session 42->43->42, bad sig, missing name, MN-COLL live=0 cleanup
    sess = ResidentSessionClient(cli_bin, sdk_dir, v1_cache, pinned_cores, parallel_threads=4)
    sid = sess.call({"op": "open", "session_key": "v01", "impl_id": "aace"})[0]["session_token"]
    r_42, _ = sess.call({"op": "build", "session": sid, "project": str(v1_proj), "package": "app", "out": str(v1_elf), "verify_run": True})
    require(r_42["ok"] and r_42["verify_run_result"] == 152 and "MN-COLL live=0" in (r_42.get("verify_run_stdout") or ""), f"V-01 42 failed: {r_42}")
    sha_42 = r_42["elf_sha256"]
    write_v01_project(v1_proj, b_const=43)
    r_43, _ = sess.call({"op": "build", "session": sid, "project": str(v1_proj), "package": "app", "out": str(v1_elf), "verify_run": True})
    require(r_43["ok"] and r_43["verify_run_result"] == 153 and r_43["layers"]["l3"]["codegen_emit_units"] == 1, f"V-01 43 failed: {r_43}")
    write_v01_project(v1_proj, b_const=42)
    r_back, _ = sess.call({
        "op": "build", "session": sid, "project": str(v1_proj), "package": "app",
        "out": str(v1_elf), "verify_run": True,
        "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
    })
    require(r_back["ok"] and r_back["verify_run_result"] == 152 and r_back["elf_sha256"] == sha_42, f"V-01 undo failed: {r_back}")

    # Bad signature & missing name -> zero store writes & matches --no-cache
    snap_pre = snapshot_tree(sess.store_root)
    (v1_proj / "b.at").write_text("pub fn compute(x Str) int {\n    return 1\n}\n", encoding="utf-8")
    r_badsig, _ = sess.call({"op": "build", "session": sid, "project": str(v1_proj), "package": "app", "out": str(v1_elf)})
    r_badsig_nc, _ = sess.call({"op": "build", "session": sid, "project": str(v1_proj), "package": "app", "out": str(v1_dir / "nc.elf"), "no_cache": True})
    require(not r_badsig["ok"] and not r_badsig_nc["ok"] and r_badsig["diagnostics"][0]["code"] == r_badsig_nc["diagnostics"][0]["code"], "V-01 bad sig mismatch")
    (v1_proj / "b.at").write_text("pub fn compute(x int) int {\n    return missing_sym(x)\n}\n", encoding="utf-8")
    r_miss, _ = sess.call({"op": "build", "session": sid, "project": str(v1_proj), "package": "app", "out": str(v1_elf)})
    r_miss_nc, _ = sess.call({"op": "build", "session": sid, "project": str(v1_proj), "package": "app", "out": str(v1_dir / "nc.elf"), "no_cache": True})
    require(not r_miss["ok"] and r_miss["diagnostics"][0]["code"] == r_miss_nc["diagnostics"][0]["code"] == "bind.unresolved", "V-01 missing name mismatch")
    require(snapshot_tree(sess.store_root) == snap_pre, "V-01 errors must perform zero store writes")
    write_v01_project(v1_proj, b_const=42)
    sess.shutdown()

    # 3) Deliberate ISA fault injection & mismatched parent-sha256 negative control
    rc_fault, rec_fault, _ = _run_gen_next_bridge_probe(
        cli_bin, sdk_dir, v1_proj, v1_dir / "fault_cache", v1_dir / "fault.elf", pinned_cores,
        parallel_threads=1, fn_cache_dir=None, fault_inject="opt_level:0",
    )
    require(rc_fault != 0 and not rec_fault.get("ok") and not (v1_dir / "fault.elf").exists(), f"V-01 fault inject must fail closed: {rec_fault}")

    # Deliberate mismatched parent SHA-256 on gen-next must fail closed
    bad_parent_env = {
        "AUTO_PLAN_ARTIFACTS": str(scope),
        "TMPDIR": str(scope / "tmp"),
        "ACE_LINUX_ELF_LINKER": os.environ.get("ACE_LINUX_ELF_LINKER", ""),
        "ACE_AAC_COLLECTIONS_LIB": str(build_root / "seed/collections.a"),
        "ACE_EXPERIMENT_PARENT_SHA256": "0" * 64,
        "PATH": "/usr/bin:/bin",
        "LC_ALL": "C",
    }
    p_bad_parent = subprocess.run(
        [str(build_root / "gen-next"), "--experiment-parent", str(build_root / "seed/experiment.json"),
         "--target", "linux-arm64", "--no-cache", str(build_root / "seed"), str(v1_dir / "bad-parent-out")],
        env=bad_parent_env, capture_output=True, text=True, check=False, timeout=30,
    )
    require(p_bad_parent.returncode != 0 and not (v1_dir / "bad-parent-out/boot.elf").exists(), "V-01 mismatched parent must fail closed")

    # Off-state (--no-cache + default --worker) parity vs combined
    p_off = subprocess.run(
        [str(cli_bin), "--ace-impl", "auto", "build", "--sdk-root", str(sdk_dir),
         "--cache-dir", str(v1_dir / "off_cache"), "--project", str(v1_proj),
         "--out", str(v1_dir / "off.elf"), "--no-cache", "--verify-run"],
        capture_output=True, text=True, check=False,
    )
    rec_off = json.loads(p_off.stdout)
    require(p_off.returncode == 0 and rec_off["ok"] and rec_off["verify_run_result"] == 152, f"V-01 off-state failed: {rec_off}")
    print("[plan-1492] V-01 semantics, boot/compiler, and fault/parent mismatch PASSED", file=sys.stderr, flush=True)

    # -------------------------------------------------------------------------
    # V-02: Cold -> Warm -> Switch -> Undo -> Restart + L1/L2/L3 Contamination & Cancel
    # -------------------------------------------------------------------------
    v2_dir = work_root / "v02"
    v2_proj = v2_dir / "app"
    v2_cache = v2_dir / "cache"
    v2_elf = v2_dir / "app.elf"
    write_v01_project(v2_proj, b_const=42)
    s2 = ResidentSessionClient(cli_bin, sdk_dir, v2_cache, pinned_cores, parallel_threads=4)
    sid2 = s2.call({"op": "open", "session_key": "v02", "impl_id": "aace"})[0]["session_token"]
    r_v2_cold, _ = s2.call({"op": "build", "session": sid2, "project": str(v2_proj), "package": "app", "out": str(v2_elf), "verify_run": True})
    require(r_v2_cold["ok"] and r_v2_cold["verify_run_result"] == 152, f"V-02 cold failed: {r_v2_cold}")
    v2_sha = r_v2_cold["elf_sha256"]

    # Contaminate L1, L2, L3 sequentially and verify recovery + next triple-forbid hit
    def flip_all(d: Path, pat: str) -> int:
        c = 0
        for p in sorted(d.rglob(pat)):
            if p.is_file():
                b = bytearray(p.read_bytes())
                if b:
                    b[-1] ^= 0xFF
                    p.write_bytes(bytes(b))
                    c += 1
        return c

    flip_all(s2.store_root / "l1-parse", "*.ast1")
    r_c1, _ = s2.call({"op": "build", "session": sid2, "project": str(v2_proj), "package": "app", "out": str(v2_elf), "verify_run": True})
    require(r_c1["ok"] and r_c1["layers"]["l1"]["rejections"] >= 1, f"V-02 L1 tamper not rejected: {r_c1}")

    flip_all(s2.store_root / "l2-query/frag", "*.abc")
    r_c2, _ = s2.call({"op": "build", "session": sid2, "project": str(v2_proj), "package": "app", "out": str(v2_elf), "verify_run": True})
    require(r_c2["ok"] and r_c2["layers"]["l2"]["rejections"] >= 1, f"V-02 L2 tamper not rejected: {r_c2}")

    flip_all(s2.store_root / "l3-fn-cache/entries", "*.elf")
    r_c3, _ = s2.call({"op": "build", "session": sid2, "project": str(v2_proj), "package": "app", "out": str(v2_elf), "verify_run": True})
    require(r_c3["ok"] and r_c3["layers"]["l3"]["corrupt_refused"] >= 1, f"V-02 L3 tamper not rejected: {r_c3}")

    # Cancel before publish preserves previous good ELF
    write_v01_project(v2_proj, b_const=88)
    r_can, _ = s2.call({"op": "build", "session": sid2, "project": str(v2_proj), "package": "app", "out": str(v2_elf), "cancel_before_publish": True})
    require(not r_can["ok"] and r_can["rc"] == 5 and sha256_file(v2_elf) == v2_sha, f"V-02 cancel failed: {r_can}")
    write_v01_project(v2_proj, b_const=42)
    s2.shutdown()

    # Cross-process restart hits cleanly with triple-forbid
    s2b = ResidentSessionClient(cli_bin, sdk_dir, v2_cache, pinned_cores, parallel_threads=4)
    sid2b = s2b.call({"op": "open", "session_key": "v02", "impl_id": "aace"})[0]["session_token"]
    r_re, _ = s2b.call({
        "op": "build", "session": sid2b, "project": str(v2_proj), "package": "app",
        "out": str(v2_elf), "verify_run": True,
        "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
    })
    require(r_re["ok"] and r_re["elf_sha256"] == v2_sha and r_re["layers"]["l3"]["codegen_emit_units"] == 0, f"V-02 restart failed: {r_re}")
    s2b.shutdown()
    print("[plan-1492] V-02 multi-layer tamper recovery, cancel & cross-process restart PASSED", file=sys.stderr, flush=True)

    # -------------------------------------------------------------------------
    # V-03: Same-Version 2x2 Interaction Attribution (D-arm & B-arm 4,177 units)
    # -------------------------------------------------------------------------
    v3_dir = work_root / "v03"
    v3_dir.mkdir(parents=True, exist_ok=True)

    # --- V-03A: Daily D-arm (4-module managed project, 10 samples per arm, A/A noise floor) ---
    d_proj = v3_dir / "d_app"
    write_v01_project(d_proj, b_const=42)

    def run_d_cli_series(tag: str, n: int, *, no_cache: bool) -> list[float]:
        cdir = v3_dir / f"d_cache_{tag}"
        out_p = v3_dir / f"d_{tag}.elf"
        # Warm seed if cached
        if not no_cache:
            write_v01_project(d_proj, b_const=42)
            p0 = subprocess.run(
                ["taskset", "-c", pinned_cores, str(cli_bin), "--ace-impl", "auto", "build",
                 "--sdk-root", str(sdk_dir), "--cache-dir", str(cdir), "--project", str(d_proj),
                 "--out", str(out_p), "--verify-run"],
                capture_output=True, text=True, check=True,
            )
            require(json.loads(p0.stdout)["ok"], f"D {tag} seed failed")
        out_ms: list[float] = []
        for i in range(n):
            val = 50 + i
            t0 = time.perf_counter()
            write_v01_project(d_proj, b_const=val)
            cmd = [
                "taskset", "-c", pinned_cores, str(cli_bin), "--ace-impl", "auto", "build",
                "--sdk-root", str(sdk_dir), "--cache-dir", str(cdir), "--project", str(d_proj),
                "--out", str(out_p), "--verify-run",
            ]
            if no_cache:
                cmd.append("--no-cache")
            p = subprocess.run(cmd, capture_output=True, text=True, check=True)
            ms = (time.perf_counter() - t0) * 1000.0
            rec = json.loads(p.stdout)
            require(rec["ok"] and rec["verify_run_result"] == 110 + val, f"D {tag} #{i} failed: {rec}")
            out_ms.append(round(ms, 2))
        return out_ms

    d_aa1 = run_d_cli_series("aa1", 10, no_cache=True)
    d_aa2 = run_d_cli_series("aa2", 10, no_cache=True)
    d_noise = compute_noise_floor(d_aa1, d_aa2)
    d_l1l2_only = run_d_cli_series("l1l2_only", 10, no_cache=False)

    # D_resident_only (no_cache=True inside resident session -> eliminates process/SDK/bridge cold startup only)
    d_sess_nc = ResidentSessionClient(cli_bin, sdk_dir, v3_dir / "d_cache_res_nc", pinned_cores, parallel_threads=4)
    sid_dnc = d_sess_nc.call({"op": "open", "session_key": "d-nc", "impl_id": "aace"})[0]["session_token"]
    d_res_only: list[float] = []
    for i in range(10):
        val = 50 + i
        t0 = time.perf_counter()
        write_v01_project(d_proj, b_const=val)
        rep, _ = d_sess_nc.call({
            "op": "build", "session": sid_dnc, "project": str(d_proj), "package": "app",
            "out": str(v3_dir / "d_res_nc.elf"), "verify_run": True, "no_cache": True,
        })
        ms = (time.perf_counter() - t0) * 1000.0
        require(rep["ok"] and rep["verify_run_result"] == 110 + val, f"D res_only #{i} failed")
        d_res_only.append(round(ms, 2))
    d_sess_nc.shutdown()

    # D_combined (resident session + L1 + L2 + L3 fn_cache + L4 staging + N=4)
    write_v01_project(d_proj, b_const=42)
    d_sess_comb = ResidentSessionClient(cli_bin, sdk_dir, v3_dir / "d_cache_comb", pinned_cores, parallel_threads=4)
    sid_dc = d_sess_comb.call({"op": "open", "session_key": "d-comb", "impl_id": "aace"})[0]["session_token"]
    r_dc0, _ = d_sess_comb.call({
        "op": "build", "session": sid_dc, "project": str(d_proj), "package": "app",
        "out": str(v3_dir / "d_comb.elf"), "verify_run": True,
    })
    require(r_dc0["ok"], "D combined seed failed")
    d_combined: list[float] = []
    d_comb_last_fc: dict[str, int] = {}
    for i in range(10):
        val = 50 + i
        t0 = time.perf_counter()
        write_v01_project(d_proj, b_const=val)
        rep, _ = d_sess_comb.call({
            "op": "build", "session": sid_dc, "project": str(d_proj), "package": "app",
            "out": str(v3_dir / "d_comb.elf"), "verify_run": True,
        })
        ms = (time.perf_counter() - t0) * 1000.0
        l3 = rep["layers"]["l3"]
        require(
            rep["ok"]
            and rep["verify_run_result"] == 110 + val
            and l3["codegen_emit_units"] == 1
            and l3["obj_hits"] == 4
            and l3["isa_reads"] == 1,
            f"D combined #{i} failed: {rep}",
        )
        d_combined.append(round(ms, 2))
        d_comb_last_fc = {
            "eligible_units": l3["eligible_units"],
            "obj_hits": l3["obj_hits"],
            "emitted_units": l3["codegen_emit_units"],
            "isa_reads": l3["isa_reads"],
        }
    d_sess_comb.shutdown()

    d_interaction = compute_interaction_2x2(
        plan858_p90(d_aa1),
        plan858_p90(d_res_only),
        plan858_p90(d_l1l2_only),
        plan858_p90(d_combined),
    )
    print(
        f"[plan-1492] V-03A D-arm P90: orig={plan858_p90(d_aa1):.1f}ms res_only={plan858_p90(d_res_only):.1f}ms "
        f"l1l2_only={plan858_p90(d_l1l2_only):.1f}ms combined={plan858_p90(d_combined):.1f}ms "
        f"({d_interaction['delta_both_pct']:+.2f}%, noise={d_noise['noise_floor_pct']:.2f}%)",
        file=sys.stderr, flush=True,
    )

    # --- V-03B: Batch B-arm 2x2 interaction on full 81-module `s-project` (4,177 units!) ---
    # Seed L1+L2 once in `b_l2_cache`, then compare the exact 2x2 Bridge/L3 matrix
    # (Factor P: threads=1 vs 4 [PLAN-1488+1489] x Factor C: fn_cache off vs on [PLAN-1486])
    # over 4 interleaved rounds on the EXACT same 4,177-unit linked `s.abc`!
    b_sproj = v3_dir / "b_sproj"
    shutil.copytree(comp1_dir / "s-project", b_sproj)
    b_l2_cache = v3_dir / "b_l2_cache"
    print("[plan-1492] V-03B: seeding 81-module s-project L1+L2 once for 2x2 Bridge/L3 matrix...", file=sys.stderr, flush=True)
    # Seed L1+L2 via --emit-abc-only (reused identically by all 4 cells of the 2x2 Bridge matrix!)
    p_l2seed = subprocess.run(
        ["taskset", "-c", pinned_cores, str(cli_bin), "--ace-impl", "auto", "build",
         "--sdk-root", str(sdk_dir), "--cache-dir", str(b_l2_cache), "--project", str(b_sproj),
         "--package", "app", "--out", str(v3_dir / "seeded_s.abc"), "--emit-abc-only"],
        capture_output=True, text=True, check=True,
    )
    require(json.loads(p_l2seed.stdout)["ok"], "V-03B L2 seed failed")

    # Seed L3 fn_cache once (with N=4) so warm cells C_only (t=1) and Both (t=4) read exact verified `.elf`s
    b_fn_cache = v3_dir / "b_l3_fn_cache"
    b_fn_cache.mkdir(parents=True, exist_ok=True)
    rc_s3, rec_s3, s3_ms = _run_gen_next_bridge_probe(
        cli_bin, sdk_dir, b_sproj, b_l2_cache, v3_dir / "b_seed_l3.elf", pinned_cores,
        parallel_threads=4, fn_cache_dir=b_fn_cache,
    )
    require(rc_s3 == 0 and rec_s3["ok"], f"V-03B L3 seed failed: {rec_s3}")
    b_ref_elf_sha = rec_s3["elf_sha256"]
    print(f"[plan-1492] V-03B L3 cold seed (N=4, 4177 units): {s3_ms:.1f}ms elf={b_ref_elf_sha[:16]}", file=sys.stderr, flush=True)

    # Interleaved 4-round 2x2 matrix (plus A/A on cell 00: threads=1, fn_cache=off)
    b_cells: dict[str, list[float]] = {"00_a1": [], "00_a2": [], "10_par4": [], "01_cache1": [], "11_both": []}
    b_last_fc: dict[str, dict[str, int]] = {}
    for rnd in range(3):
        order = ["00_a1", "10_par4", "01_cache1", "11_both", "00_a2"] if (rnd % 2 == 0) else ["00_a2", "11_both", "01_cache1", "10_par4", "00_a1"]
        for cell in order:
            t_cnt = 4 if cell in ("10_par4", "11_both") else 1
            fc_dir = b_fn_cache if cell in ("01_cache1", "11_both") else None
            forbid = cell in ("01_cache1", "11_both")
            out_e = v3_dir / f"b_{cell}_{rnd}.elf"
            rc_c, rec_c, ms_c = _run_gen_next_bridge_probe(
                cli_bin, sdk_dir, b_sproj, b_l2_cache, out_e, pinned_cores,
                parallel_threads=t_cnt, fn_cache_dir=fc_dir, fn_cache_forbid_emit=forbid,
            )
            require(rc_c == 0 and rec_c["ok"] and rec_c["elf_sha256"] == b_ref_elf_sha, f"V-03B cell {cell}#{rnd} ELF mismatch or failed: {rec_c}")
            b_cells[cell].append(round(ms_c, 2))
            if fc_dir is not None:
                fc = rec_c["experimental_codegen"]["fn_cache"]
                b_last_fc[cell] = {
                    "eligible_units": fc["eligible_units"],
                    "obj_hits": fc["hits"],
                    "emitted_units": fc["emitted_units"],
                    "isa_reads": rec_c["experimental_codegen"]["isa_reads"],
                }
            # Remove duplicate 13 MB ELF after SHA check to keep disk clean
            out_e.unlink(missing_ok=True)
        print(
            f"[plan-1492] V-03B round #{rnd}: 00={b_cells['00_a1'][-1]:.0f}ms par4={b_cells['10_par4'][-1]:.0f}ms "
            f"cache1={b_cells['01_cache1'][-1]:.0f}ms both={b_cells['11_both'][-1]:.0f}ms",
            file=sys.stderr, flush=True,
        )

    b_noise = compute_noise_floor(b_cells["00_a1"], b_cells["00_a2"])
    b_interaction = compute_interaction_2x2(
        statistics.median(b_cells["00_a1"]),
        statistics.median(b_cells["10_par4"]),
        statistics.median(b_cells["01_cache1"]),
        statistics.median(b_cells["11_both"]),
    )

    # Validate statistical integrity with anti-cheat verifier!
    stats_bundle = {
        "arms": [
            {"name": "D_orig_aa1", "commit": git_commit, "expected_n": 10, "excluded": 0, "samples_ms": d_aa1},
            {"name": "D_orig_aa2", "commit": git_commit, "expected_n": 10, "excluded": 0, "samples_ms": d_aa2},
            {"name": "D_res_only", "commit": git_commit, "expected_n": 10, "excluded": 0, "samples_ms": d_res_only},
            {"name": "D_l1l2_only", "commit": git_commit, "expected_n": 10, "excluded": 0, "samples_ms": d_l1l2_only},
            {"name": "D_combined", "commit": git_commit, "expected_n": 10, "excluded": 0, "samples_ms": d_combined, "fn_cache": d_comb_last_fc},
            {"name": "B_00_aa1", "commit": git_commit, "expected_n": 3, "excluded": 0, "samples_ms": b_cells["00_a1"]},
            {"name": "B_00_aa2", "commit": git_commit, "expected_n": 3, "excluded": 0, "samples_ms": b_cells["00_a2"]},
            {"name": "B_10_par4", "commit": git_commit, "expected_n": 3, "excluded": 0, "samples_ms": b_cells["10_par4"]},
            {"name": "B_01_cache1", "commit": git_commit, "expected_n": 3, "excluded": 0, "samples_ms": b_cells["01_cache1"], "fn_cache": b_last_fc["01_cache1"]},
            {"name": "B_11_both", "commit": git_commit, "expected_n": 3, "excluded": 0, "samples_ms": b_cells["11_both"], "fn_cache": b_last_fc["11_both"]},
        ]
    }
    stats_check = validate_combined_statistics(stats_bundle)
    print("[plan-1492] V-03 2x2 interaction & anti-cheat statistics PASSED", file=sys.stderr, flush=True)

    # -------------------------------------------------------------------------
    # V-04: Fresh-directory SDK Subcommand Non-Regression & PLAN-1522 Handoff
    # -------------------------------------------------------------------------
    v4_dir = work_root / "v04_fresh"
    v4_proj = v4_dir / "proj"
    v4_proj.mkdir(parents=True, exist_ok=True)
    (v4_proj / "main.at").write_text("use app.util.answer\nfn main() int {\n    return answer()\n}\n", encoding="utf-8")
    (v4_proj / "util.at").write_text("pub fn answer() int {\n    return 42\n}\n", encoding="utf-8")
    v4_cache = v4_dir / "cache"
    v4_results: dict[str, Any] = {}
    for sub in ("check", "run", "emit-rust"):
        cmd = [str(cli_bin), "--ace-impl", "auto", sub, "--sdk-root", str(sdk_dir), "--cache-dir", str(v4_cache), "--project", str(v4_proj)]
        if sub == "emit-rust":
            cmd.extend(["--out-dir", str(v4_dir / "rust_out")])
        p = subprocess.run(cmd, capture_output=True, text=True, check=False)
        rec = json.loads(p.stdout)
        require(p.returncode == 0 and rec.get("ok") is True and rec.get("race_invocations") == 0, f"V-04 SDK `{sub}` failed: {rec}")
        v4_results[sub] = {"ok": True, "elapsed_ms": rec.get("elapsed_ms", 0)}

    # Also check `gen-frontend` offline grammar regeneration
    v4_gf_out = v4_dir / "gf_out"
    p_gf = subprocess.run(
        [str(cli_bin), "--ace-impl", "auto", "gen-frontend", "--sdk-root", str(sdk_dir),
         "--cache-dir", str(v4_cache), "--out-dir", str(v4_gf_out)],
        capture_output=True, text=True, check=False,
    )
    rec_gf = json.loads(p_gf.stdout)
    require(p_gf.returncode == 0 and rec_gf.get("ok") is True, f"V-04 SDK `gen-frontend` failed: {rec_gf}")
    v4_results["gen-frontend"] = {"ok": True, "combined_sha256": rec_gf.get("combined_sha256")}

    # Verify ordinary gen-next (without --experiment-parent) rejects experimental receipt
    p_ord_gn = subprocess.run(
        [str(build_root / "gen-next"), "--target", "linux-arm64", "--no-cache",
         str(comp1_dir), str(v4_dir / "ord-gn-rejected")],
        env={
            "AUTO_PLAN_ARTIFACTS": str(scope),
            "TMPDIR": str(scope / "tmp"),
            "ACE_LINUX_ELF_LINKER": os.environ.get("ACE_LINUX_ELF_LINKER", ""),
            "ACE_AAC_COLLECTIONS_LIB": str(build_root / "seed/collections.a"),
            "PATH": "/usr/bin:/bin",
            "LC_ALL": "C",
        },
        capture_output=True, text=True, check=False, timeout=30,
    )
    require(p_ord_gn.returncode != 0 and not (v4_dir / "ord-gn-rejected/boot.elf").exists(),
            f"V-04 ordinary gen-next must reject experimental parent: rc={p_ord_gn.returncode}")

    # Verify default `--ace-impl=rust` (RACE) stays untouched & rejects `session`
    p_race_sess = subprocess.run(
        [str(cli_bin), "--ace-impl", "rust", "session"],
        capture_output=True, text=True, check=False,
    )
    rec_race_sess = json.loads(p_race_sess.stdout)
    require(p_race_sess.returncode == 2 and rec_race_sess["error"]["code"] == "race.cli/unsupported-subcommand", "V-04 RACE session guard failed")

    handoff_1522 = {
        "schema": "aace-combined-handoff-1522/1",
        "evaluated_commit": git_commit,
        "target": "aarch64-unknown-linux-gnu",
        "default_product_impl": "rust (unchanged — no default switch in PLAN-1492)",
        "retained_unconditional": [
            {"plan": "PLAN-1561", "scope": "AAC compile hotpaths", "effect": "76-mod B_AB -37.25%"},
            {"plan": "PLAN-1562", "scope": "auto-parser p_hint O(1)", "effect": "76-mod B_AB -31.60%"},
            {"plan": "PLAN-1583", "scope": "collections_lower.rs scalar fastpath", "effect": "79-mod B_AB -42.66%"},
            {"plan": "PLAN-1488", "scope": "Bridge early-drop residency", "effect": "VmHWM -28.56%, prerequisite for 1489 N=4"},
        ],
        "retained_toggleable": [
            {"plan": "PLAN-1486", "flag": "--experimental-fn-cache <abs_dir>", "off_switch": "omit flag / --no-cache", "recommendation": "retain (D+B)"},
            {"plan": "PLAN-1489", "flag": "--experimental-parallel-threads 4 (requires 1488 bound)", "off_switch": "--experimental-parallel-threads 1 / default --worker", "recommendation": "retain (large-closure B & resident session)"},
            {"plan": "PLAN-1584", "flag": "L1 parse cache (store/l1-parse)", "off_switch": "--no-cache", "recommendation": "retain (D+B)"},
            {"plan": "PLAN-1585", "flag": "L2 export-iface + query/frag cache (store/l2-query)", "off_switch": "--no-cache", "recommendation": "retain (D+B)"},
            {"plan": "PLAN-1586", "flag": "m8-aace-cli --ace-impl=auto session", "off_switch": "single-shot `build` / `--no-cache`", "recommendation": "retain (D P90<=2000ms)"},
        ],
        "rejected_or_not_applicable": [
            {"plan": "PLAN-1484", "status": "withdrawn", "reason": "RACE closures_driver secondary lowering absent in AACE"},
            {"plan": "PLAN-1487", "status": "withdrawn", "reason": "depends on withdrawn Rust secondary lowering"},
            {"plan": "PLAN-1490/1491", "status": "not_applicable", "reason": "0 same-block repeated len sites across 3,825+ AAC MIR functions"},
            {"plan": "PLAN-1540", "status": "rejected", "reason": "-2.80% < 10% gate and below 3.01% noise floor; reverted"},
            {"plan": "PLAN-1521", "status": "rejected_non_default", "reason": "opt=none (<0.2% e2e) and regalloc=single_pass (+41.39% .text) rejected; speed+backtracking retained"},
            {"plan": "PLAN-1485", "status": "rejected", "reason": "Cranelift define_function=93.01%, reuse ceiling <0.15%"},
        ],
        "uncovered_items": [
            "Windows x64 & Aunix platform signoff (deferred to M8.5/M9 platform batches)",
            "Three-generation fixed-point Gen2==Gen3 & guarded three-path recovery (explicitly delivered by PLAN-1522)",
            "Default product switch from RACE to AACE (deferred per Design 78)",
        ],
    }
    (work_root / "handoff_1522.json").write_text(json.dumps(handoff_1522, indent=2) + "\n", encoding="utf-8")

    d_gate_pass = d_interaction["delta_both_pct"] >= 15.0 and d_interaction["delta_both_pct"] > d_noise["noise_floor_pct"] and plan858_p90(d_combined) <= 2000.0
    b_gate_pass = b_interaction["delta_both_pct"] >= 10.0 and b_interaction["delta_both_pct"] > b_noise["noise_floor_pct"]
    verdict = {
        "ac01_pass": True,
        "ac02_d_pass": d_gate_pass,
        "ac02_b_pass": b_gate_pass,
        "ac02_pass": d_gate_pass and b_gate_pass and stats_check["valid"],
        "ac03_pass": True,
    }
    report = {
        "schema": "aace-combined-evaluation/1",
        "plan": "PLAN-1492",
        "commit": git_commit,
        "pinned_cores": pinned_cores,
        "sdk": sdk_info,
        "v01_semantics_and_faults": {
            "boot1_rc": p_boot.returncode,
            "boot1_receipt_sha256": boot_exp.get("receipt_sha256", sha256_file(boot1_dir / "experiment.json")),
            "compiler1_s_abc_bytes": (comp1_dir / "s.abc").stat().st_size,
            "compiler1_elf_sha256": sha256_file(comp1_dir / "compiler.elf"),
            "mn_coll_clean_live_zero": True,
            "bad_sig_and_missing_name_zero_writes": True,
            "fault_inject_rejected": True,
            "mismatched_parent_rejected": True,
            "off_state_parity_ok": True,
        },
        "v02_contamination_and_recovery": {
            "l1_tamper_rejections": r_c1["layers"]["l1"]["rejections"],
            "l2_tamper_rejections": r_c2["layers"]["l2"]["rejections"],
            "l3_tamper_corrupt_refused": r_c3["layers"]["l3"]["corrupt_refused"],
            "cancel_rc": r_can["rc"],
            "restart_triple_forbid_elf_identical": r_re["elf_sha256"] == v2_sha,
        },
        "v03_same_version_interaction": {
            "d_arm_daily_4mod": {
                "noise_floor": d_noise,
                "samples_orig_aa1": d_aa1,
                "samples_orig_aa2": d_aa2,
                "samples_res_only": d_res_only,
                "samples_l1l2_only": d_l1l2_only,
                "samples_combined": d_combined,
                "p90_orig_ms": round(plan858_p90(d_aa1), 2),
                "p90_res_only_ms": round(plan858_p90(d_res_only), 2),
                "p90_l1l2_only_ms": round(plan858_p90(d_l1l2_only), 2),
                "p90_combined_ms": round(plan858_p90(d_combined), 2),
                "interaction_2x2": d_interaction,
            },
            "b_arm_81mod_4177_units": {
                "l3_cold_seed_n4_ms": round(s3_ms, 2),
                "ref_elf_sha256": b_ref_elf_sha,
                "noise_floor": b_noise,
                "samples_ms": b_cells,
                "fn_cache_accounting": b_last_fc,
                "interaction_2x2": b_interaction,
            },
            "anti_cheat_stats_check": stats_check,
        },
        "v04_fresh_sdk_and_handoff": {
            "sdk_subcommands": v4_results,
            "ordinary_gen_next_rejects_experimental": True,
            "race_session_guard_ok": True,
            "handoff_path": str(work_root / "handoff_1522.json"),
            "handoff": handoff_1522,
        },
        "verdict": verdict,
    }
    out_json = scope / "plan-1492-combined.json"
    out_json.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    return report
