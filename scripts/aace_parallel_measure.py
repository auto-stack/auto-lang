#!/usr/bin/env python3
"""PLAN-1489: Spark AACE bounded parallel Bridge emission measurement & V-01..V-04 suite
(`--suite parallel`).

Measures real wall time, CPU time, kernel VmHWM (`MaxRSS`), and observed concurrency
on Spark (`taskset -c 15-18`, 4 pinned cores) under pure `[profile.dev]`:
- Direct serial (`parallel_threads: null`, 2 runs for A/A noise), same-scheduler single-thread
  (`parallel_threads: 1`), `N=2` (`parallel_threads: 2`), and `N=4` (`parallel_threads: 4`)
  on the real 4,137-unit `compiler-1/s.abc` AQ01 wire frame, interleaved A/B + B/A.
- Mixed `N=4` + PLAN-1486 `fn_cache` cold fill -> warm `forbid_emit` (`0` dispatched,
  `4,137` skipped).
- End-to-end `gen-next --no-cache` serial vs `N=4` on `compiler-1` (4,137 units) + `boot-1`
  (`boot-exit` verified), checking 100% byte-identical `compiler.elf` and `boot.elf`.
- Isolated SDK `m8-aace-cli` V-04 2-module scalar (`42 -> 43 -> bad ident reject without
  Bridge -> undo 42`) and hosted collections (`serial == par-2 == par-4` byte-identical ELF).

All temporary paths stay strictly inside AUTO_PLAN_ARTIFACTS (plan-1489).
Zero implicit Cargo builds.
"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import time

REPO = Path(__file__).resolve().parents[1]
SCRIPTS = REPO / "scripts"
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

import aace_residency_measure as rm
import m8_c1_three_path_recovery as rec
import m8_sdk_package as sdk_pkg

SCHEMA = "aace-parallel-measure/1"
SEED_SHA = "d0322cf68e806fb04f0b744d579da8e97b8b13cbf4900db6144b6c83c3478124"
TARGET = "aarch64-unknown-linux-gnu"


def require(ok: bool, msg: str) -> None:
    if not ok:
        raise ValueError(msg)


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def blake3_hex_file(path: Path) -> str:
    return rec.b4_verify.blake3_hash(path.read_bytes()).hex()


def blake3_hex_bytes(data: bytes) -> str:
    return rec.b4_verify.blake3_hash(data).hex()


def evaluate_parallel_tier(
    *,
    threads: int,
    serial_bridge_ms: list[float],
    par_bridge_ms: list[float],
    serial_rss_kib: list[int],
    par_rss_kib: list[int],
    observed_concurrency: list[int],
    serial_total_ms: float | None = None,
    par_total_ms: float | None = None,
    worker_cap_mib: float = 512.0,
    plan1488_bound_mib: float = 152.08,
) -> dict:
    """Evaluate speedup, A/A noise, memory bound, and B-scene gates for a thread tier."""
    require(len(serial_bridge_ms) >= 2 and len(par_bridge_ms) >= 1, "need serial A/A and par sample")
    aa_spread_pct = (max(serial_bridge_ms) - min(serial_bridge_ms)) / statistics.median(serial_bridge_ms) * 100.0
    s_med = statistics.median(serial_bridge_ms)
    p_med = statistics.median(par_bridge_ms)
    bridge_drop_pct = (s_med - p_med) / s_med * 100.0
    speedup = s_med / p_med if p_med > 0 else 0.0
    s_rss_med = statistics.median(serial_rss_kib)
    p_rss_med = statistics.median(par_rss_kib)
    p_rss_mib = round(p_rss_med / 1024.0, 2)
    rss_delta_pct = (p_rss_med - s_rss_med) / s_rss_med * 100.0
    max_conc = max(observed_concurrency) if observed_concurrency else 0
    total_drop_pct = None
    if serial_total_ms and par_total_ms and serial_total_ms > 0:
        total_drop_pct = round((serial_total_ms - par_total_ms) / serial_total_ms * 100.0, 2)
    return {
        "threads": threads,
        "aa_wall_noise_pct": round(aa_spread_pct, 3),
        "serial_bridge_median_ms": round(s_med, 2),
        "parallel_bridge_median_ms": round(p_med, 2),
        "bridge_drop_pct": round(bridge_drop_pct, 2),
        "bridge_speedup_x": round(speedup, 2),
        "serial_rss_median_mib": round(s_rss_med / 1024.0, 2),
        "parallel_rss_median_mib": p_rss_mib,
        "rss_delta_pct": round(rss_delta_pct, 2),
        "within_plan1488_bound": p_rss_mib <= plan1488_bound_mib,
        "within_worker_cap": p_rss_mib <= worker_cap_mib,
        "observed_max_concurrency": max_conc,
        "proven_parallel_ge_2": max_conc >= 2 if threads >= 2 else True,
        "total_drop_pct": total_drop_pct,
        "passes_b_total_10pct_gate": (total_drop_pct is not None and total_drop_pct >= 10.0),
        "passes_bridge_50pct_gate": bridge_drop_pct >= 50.0 and bridge_drop_pct > max(aa_spread_pct * 3.0, 1.0),
    }


def run_bridge_experiment_timed(
    bridge_bin: Path,
    bridge_b3: str,
    aq01_path: Path,
    ar01_out: Path,
    cfg_path: Path,
    wit_path: Path,
    threads: int | None,
    fn_cache_dir: Path | None = None,
    forbid_emit: bool = False,
    cpuset: str = "15-18",
) -> dict:
    """Execute `ace-aac-bridge --worker-experiment` pinned to Spark cpuset under `/usr/bin/time -v`."""
    for p in (cfg_path, wit_path, ar01_out):
        if p.exists():
            p.unlink()
    cfg = {
        "schema": "aace.bridge-codegen-experiment/1",
        "purpose": f"plan-1489-t{threads or 'serial'}",
        "target": TARGET,
        "abi": "mn.collections.cell/3",
        "mode": "native_hosted_collections",
        "opt_level": "speed",
        "regalloc_algorithm": "backtracking",
        "mir_rules_version": "off",
        "bridge_blake3": bridge_b3,
        "tool_digest": "plan-1489-wire",
        "runtime_blake3": "none",
    }
    if threads is not None:
        cfg["parallel_threads"] = threads
    if fn_cache_dir is not None:
        cfg["fn_cache"] = {
            "cache_dir": str(fn_cache_dir),
            "max_bytes": 536870912,
            "forbid_emit": forbid_emit,
        }
    cfg_bytes = (json.dumps(cfg, indent=2) + "\n").encode("utf-8")
    cfg_path.write_bytes(cfg_bytes)
    cfg_b3 = blake3_hex_bytes(cfg_bytes)

    cmd = [
        "taskset", "-c", cpuset, "/usr/bin/time", "-v",
        str(bridge_bin), "--worker-experiment", str(cfg_path), cfg_b3, str(wit_path),
    ]
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "TMPDIR": os.environ["TMPDIR"]}
    t0 = time.monotonic()
    with aq01_path.open("rb") as fin, ar01_out.open("wb") as fout:
        p = subprocess.run(cmd, stdin=fin, stdout=fout, stderr=subprocess.PIPE, env=env, timeout=300)
    wall_ms = (time.monotonic() - t0) * 1000.0
    stderr_text = p.stderr.decode("utf-8", errors="replace")
    require(p.returncode == 0, f"bridge experiment failed rc={p.returncode}: {stderr_text[-400:]!r}")
    metrics = rm.parse_time_v(stderr_text)
    ar01_bytes = ar01_out.read_bytes()
    resp, payload, entries = rm.parse_ar01_objects(ar01_bytes)
    wit = json.loads(wit_path.read_text(encoding="utf-8"))
    require(wit["status"] == "ok", f"witness failed: {wit}")
    return {
        "threads": threads,
        "wall_ms": round(wall_ms, 2),
        **metrics,
        "ar01_sha256": rm.sha256_bytes(ar01_bytes),
        "payload_bytes": len(payload),
        "unit_count": len(resp["outcome"]["units"]),
        "total_objects": len(entries),
        "isa_reads": wit["readback"]["isa_reads"],
        "parallel": wit.get("parallel"),
        "fn_cache": wit.get("fn_cache"),
    }


def run_parallel_suite(root: Path, scope: Path) -> dict:
    root = root.resolve()
    require(root == scope or scope in root.parents, f"root outside plan-1489 scope: {root}")
    root.mkdir(parents=True, exist_ok=True)

    bridge_bin = REPO / "target/debug/ace-aac-bridge"
    gen_next_bin = REPO / "target/debug/gen-next"
    cli_bin = REPO / "target/debug/examples/m8-aace-cli"
    lld_bin = Path(os.environ["ACE_LINUX_ELF_LINKER"])
    runtime_dir = REPO / "target/runtime-dev"
    seed_elf = scope / "seed.elf"
    require(sha256_file(seed_elf) == SEED_SHA, "1515 seed SHA mismatch")
    require(bridge_bin.is_file() and gen_next_bin.is_file() and cli_bin.is_file(), "missing prebuilt dev tools")
    bridge_b3 = blake3_hex_file(bridge_bin)

    # 1. Prepare seed parent directory for gen-next
    gen_root = root / "gen"
    seed_dir = gen_root / "seed"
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
    (seed_dir / "experiment.json").write_bytes((json.dumps(meta, indent=2) + "\n").encode("utf-8"))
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

    def run_gen(out_name: str, extra_args: list[str], compiler_entry: bool = False) -> tuple[dict, Path]:
        leaf = "compiler-1" if compiler_entry else "boot-1"
        live_dir = gen_root / leaf
        final_dir = gen_root / out_name
        shutil.rmtree(live_dir, ignore_errors=True)
        shutil.rmtree(final_dir, ignore_errors=True)
        argv = [
            "taskset", "-c", "15-18", "/usr/bin/time", "-v",
            str(gen_root / "gen-next"),
            "--experiment-parent", str(seed_dir / "experiment.json"),
            "--target", "linux-arm64", "--no-cache",
        ]
        if compiler_entry:
            argv.append("--compiler-entry")
        argv += extra_args + [str(seed_dir), str(live_dir)]
        print(f"[plan-1489] running gen-next {out_name} ({leaf})...", file=sys.stderr, flush=True)
        t0 = time.monotonic()
        p = subprocess.run(argv, cwd=str(gen_root), env=gen_env, capture_output=True, text=True, timeout=1200)
        wall_ms = (time.monotonic() - t0) * 1000.0
        require(p.returncode == 0, f"gen-next {out_name} failed rc={p.returncode}: {p.stderr[:400]!r}")
        tv = rm.parse_time_v(p.stderr)
        kv = rm.parse_gen_next_kv(p.stdout)
        rec_json = json.loads((live_dir / "experiment.json").read_text(encoding="utf-8"))
        live_dir.rename(final_dir)
        print(f"[plan-1489] done {out_name}: wall={wall_ms/1000:.2f}s tree_max_rss={tv['max_rss_mib']} MiB {p.stdout.strip()}", file=sys.stderr, flush=True)
        return {
            "wall_ms": round(wall_ms, 2),
            "tree_max_rss_kib": tv["max_rss_kib"],
            "tree_max_rss_mib": tv["max_rss_mib"],
            "kv": kv,
            "probe": rec_json["probe"],
            "image_sha256": rec_json["image_sha256"],
            "abc_sha256": rec_json["abc_sha256"],
        }, final_dir

    # 2. Real end-to-end gen-next: boot-1 (serial vs N=4) and compiler-1 (serial vs N=4)!
    boot_ser, boot_ser_dir = run_gen("boot-serial", [], compiler_entry=False)
    require(boot_ser["probe"].startswith("boot-exit="), f"bad boot probe: {boot_ser['probe']}")
    boot_p4, boot_p4_dir = run_gen(
        "boot-par4",
        ["--experimental-codegen-opt", "speed", "--experimental-codegen-regalloc", "backtracking",
         "--experimental-parallel-threads", "4",
         "--experimental-witness-out", str(root / "boot-par4.wit.json")],
        compiler_entry=False,
    )
    require(boot_p4["image_sha256"] == boot_ser["image_sha256"], "boot-1 par4 ELF != serial ELF!")
    require(boot_p4["probe"] == boot_ser["probe"], "boot-1 par4 probe mismatch!")

    comp_ser, comp_ser_dir = run_gen("comp-serial", [], compiler_entry=True)
    comp_p4, comp_p4_dir = run_gen(
        "comp-par4",
        ["--experimental-codegen-opt", "speed", "--experimental-codegen-regalloc", "backtracking",
         "--experimental-parallel-threads", "4",
         "--experimental-witness-out", str(root / "comp-par4.wit.json")],
        compiler_entry=True,
    )
    require(comp_p4["image_sha256"] == comp_ser["image_sha256"], "compiler-1 par4 ELF != serial ELF!")
    require(comp_p4["probe"] == comp_ser["probe"], "compiler-1 par4 smoke probe mismatch!")
    comp_p4_wit = json.loads((root / "comp-par4.wit.json").read_text(encoding="utf-8"))
    require(comp_p4_wit["parallel"]["observed_max_concurrency"] >= 2, "compiler-1 par4 did not observe concurrency >= 2!")

    # 3. Direct Bridge wire-frame interleaved measurements on 4,137-unit compiler-1.aq01:
    #    serial-1, serial-2 (A/A), sched-1 (N=1), par-2a, par-4a, par-4b, par-2b, par-4+cache!
    wire_dir = root / "wire"
    wire_dir.mkdir(parents=True, exist_ok=True)
    comp_abc = (comp_ser_dir / "s.abc").read_bytes()
    comp_aq01, _ = rm.build_aq01_for_hosted_abc(comp_abc, nonce_byte=21)
    comp_aq01_path = wire_dir / "compiler-1.aq01"
    comp_aq01_path.write_bytes(comp_aq01)

    print("[plan-1489] running interleaved Bridge parallel sweep (serial, N=1, N=2, N=4, N=4+fn_cache)...", file=sys.stderr, flush=True)
    s1 = run_bridge_experiment_timed(bridge_bin, bridge_b3, comp_aq01_path, wire_dir / "s1.ar01", wire_dir / "s1.cfg.json", wire_dir / "s1.wit.json", None)
    s2 = run_bridge_experiment_timed(bridge_bin, bridge_b3, comp_aq01_path, wire_dir / "s2.ar01", wire_dir / "s2.cfg.json", wire_dir / "s2.wit.json", None)
    t1 = run_bridge_experiment_timed(bridge_bin, bridge_b3, comp_aq01_path, wire_dir / "t1.ar01", wire_dir / "t1.cfg.json", wire_dir / "t1.wit.json", 1)
    t2a = run_bridge_experiment_timed(bridge_bin, bridge_b3, comp_aq01_path, wire_dir / "t2a.ar01", wire_dir / "t2a.cfg.json", wire_dir / "t2a.wit.json", 2)
    t4a = run_bridge_experiment_timed(bridge_bin, bridge_b3, comp_aq01_path, wire_dir / "t4a.ar01", wire_dir / "t4a.cfg.json", wire_dir / "t4a.wit.json", 4)
    t4b = run_bridge_experiment_timed(bridge_bin, bridge_b3, comp_aq01_path, wire_dir / "t4b.ar01", wire_dir / "t4b.cfg.json", wire_dir / "t4b.wit.json", 4)
    t2b = run_bridge_experiment_timed(bridge_bin, bridge_b3, comp_aq01_path, wire_dir / "t2b.ar01", wire_dir / "t2b.cfg.json", wire_dir / "t2b.wit.json", 2)

    # N=4 + PLAN-1486 fn_cache cold fill -> warm forbid_emit (0 dispatched, 4,137 skipped)
    par_fn_cache = root / "wire-fn-cache"
    shutil.rmtree(par_fn_cache, ignore_errors=True)
    t4_fill = run_bridge_experiment_timed(bridge_bin, bridge_b3, comp_aq01_path, wire_dir / "t4fill.ar01", wire_dir / "t4fill.cfg.json", wire_dir / "t4fill.wit.json", 4, fn_cache_dir=par_fn_cache, forbid_emit=False)
    t4_warm = run_bridge_experiment_timed(bridge_bin, bridge_b3, comp_aq01_path, wire_dir / "t4warm.ar01", wire_dir / "t4warm.cfg.json", wire_dir / "t4warm.wit.json", 4, fn_cache_dir=par_fn_cache, forbid_emit=True)

    for label, run in (("s2", s2), ("t1", t1), ("t2a", t2a), ("t4a", t4a), ("t4b", t4b), ("t2b", t2b), ("t4_fill", t4_fill), ("t4_warm", t4_warm)):
        require(run["ar01_sha256"] == s1["ar01_sha256"], f"compiler-1 AR01 mismatch on {label}!")
    require(t4_warm["parallel"]["dispatched_units"] == 0 and t4_warm["parallel"]["skipped_cache_hits"] == t4_fill["parallel"]["dispatched_units"],
            f"unexpected warm parallel fn_cache stats: {t4_warm['parallel']}")

    eval_t1 = evaluate_parallel_tier(
        threads=1,
        serial_bridge_ms=[s1["wall_ms"], s2["wall_ms"]],
        par_bridge_ms=[t1["wall_ms"]],
        serial_rss_kib=[s1["max_rss_kib"], s2["max_rss_kib"]],
        par_rss_kib=[t1["max_rss_kib"]],
        observed_concurrency=[t1["parallel"]["observed_max_concurrency"]],
    )
    eval_t2 = evaluate_parallel_tier(
        threads=2,
        serial_bridge_ms=[s1["wall_ms"], s2["wall_ms"]],
        par_bridge_ms=[t2a["wall_ms"], t2b["wall_ms"]],
        serial_rss_kib=[s1["max_rss_kib"], s2["max_rss_kib"]],
        par_rss_kib=[t2a["max_rss_kib"], t2b["max_rss_kib"]],
        observed_concurrency=[t2a["parallel"]["observed_max_concurrency"], t2b["parallel"]["observed_max_concurrency"]],
    )
    eval_t4 = evaluate_parallel_tier(
        threads=4,
        serial_bridge_ms=[s1["wall_ms"], s2["wall_ms"]],
        par_bridge_ms=[t4a["wall_ms"], t4b["wall_ms"]],
        serial_rss_kib=[s1["max_rss_kib"], s2["max_rss_kib"]],
        par_rss_kib=[t4a["max_rss_kib"], t4b["max_rss_kib"]],
        observed_concurrency=[t4a["parallel"]["observed_max_concurrency"], t4b["parallel"]["observed_max_concurrency"]],
        serial_total_ms=comp_ser["wall_ms"],
        par_total_ms=comp_p4["wall_ms"],
    )

    # 4. V-04: Isolated SDK & 2-module CLI scalar + hosted collections parity check
    sdk_dir = root / "sdk"
    shutil.rmtree(sdk_dir, ignore_errors=True)
    sdk_1515 = Path("/home/zpm/autostack/plan-artifacts/plan-1515/m8-c1/path1-previous-ace/sdk-path1/bin")
    sdk_pkg.build_sdk(
        out_dir=sdk_dir,
        aac_bin=comp_ser_dir / "compiler.elf",
        bridge_bin=bridge_bin,
        aav_bin=sdk_1515 / "aav",
        aa2r_bin=sdk_1515 / "aa2r",
        apa_bin=sdk_1515 / "auto-parser-auto.elf",
        runtime_dir=runtime_dir,
        repo_root=REPO,
    )

    def run_cli(proj: Path, cache: Path, out_elf: Path, expect_rc: int = 0, par_threads: int | None = None) -> tuple[float, dict]:
        env = {
            "AUTO_PLAN_ARTIFACTS": str(scope),
            "TMPDIR": os.environ["TMPDIR"],
            "ACE_LINUX_ELF_LINKER": str(lld_bin),
            "PATH": "/usr/bin:/bin",
            "LC_ALL": "C",
        }
        argv = [str(cli_bin), "--ace-impl=auto", "--sdk-root", str(sdk_dir), "--cache-dir", str(cache)]
        if par_threads is not None:
            argv += [
                "--experimental-codegen-opt", "speed",
                "--experimental-codegen-regalloc", "backtracking",
                "--experimental-parallel-threads", str(par_threads),
            ]
        argv += ["build", "--project", str(proj), "--out", str(out_elf), "--verify-run"]
        t0 = time.monotonic()
        p = subprocess.run(argv, env=env, capture_output=True, text=True)
        ms = (time.monotonic() - t0) * 1000.0
        require(p.returncode == expect_rc and bool(p.stdout.strip()),
                f"m8-aace-cli expected rc={expect_rc}, got {p.returncode}: {p.stderr[-300:]!r}")
        return ms, json.loads(p.stdout)

    d_scalar = root / "d-scalar-proj"
    d_scalar_cache = root / "d-scalar-cache"
    for p in (d_scalar, d_scalar_cache):
        shutil.rmtree(p, ignore_errors=True)
    d_scalar.mkdir(parents=True)
    (d_scalar / "main.at").write_text(rm.SCALAR_MAIN_42, encoding="utf-8")
    (d_scalar / "util.at").write_text(rm.SCALAR_UTIL, encoding="utf-8")
    _, sc42 = run_cli(d_scalar, d_scalar_cache, root / "s42.elf")
    require(sc42["verify_run_exit_code"] == 42 and sc42["race_invocations"] == 0 and sc42["project_rs_invocations"] == 0, "scalar 42 failed")
    s42_sha = sha256_file(root / "s42.elf")
    (d_scalar / "main.at").write_text(rm.SCALAR_MAIN_43, encoding="utf-8")
    _, sc43 = run_cli(d_scalar, d_scalar_cache, root / "s43.elf")
    require(sc43["verify_run_exit_code"] == 43, "scalar 43 failed")
    (d_scalar / "main.at").write_text(rm.SCALAR_MAIN_BAD, encoding="utf-8")
    _, scbad = run_cli(d_scalar, d_scalar_cache, root / "sbad.elf", expect_rc=1)
    require(scbad["ok"] is False and scbad["aace_invocations"] == 1 and not (root / "sbad.elf").exists(), "bad ident must not spawn Bridge")
    (d_scalar / "main.at").write_text(rm.SCALAR_MAIN_42, encoding="utf-8")
    _, scundo = run_cli(d_scalar, d_scalar_cache, root / "sundo.elf")
    require(scundo["verify_run_exit_code"] == 42 and sha256_file(root / "sundo.elf") == s42_sha, "scalar undo mismatch")

    d_coll = root / "d-coll-proj"
    d_coll_cache = root / "d-coll-cache"
    for p in (d_coll, d_coll_cache):
        shutil.rmtree(p, ignore_errors=True)
    d_coll.mkdir(parents=True)
    (d_coll / "main.at").write_text(rm.COLL_MAIN, encoding="utf-8")
    (d_coll / "util.at").write_text(rm.COLL_UTIL_42, encoding="utf-8")
    _, c_ser = run_cli(d_coll, d_coll_cache, root / "c-ser.elf", par_threads=None)
    _, c_p2 = run_cli(d_coll, d_coll_cache, root / "c-p2.elf", par_threads=2)
    _, c_p4 = run_cli(d_coll, d_coll_cache, root / "c-p4.elf", par_threads=4)
    c_ser_sha = sha256_file(root / "c-ser.elf")
    require(c_ser["verify_run_exit_code"] == 42 and sha256_file(root / "c-p2.elf") == c_ser_sha and sha256_file(root / "c-p4.elf") == c_ser_sha,
            "hosted collections CLI serial vs par2 vs par4 ELF mismatch")

    report = {
        "schema": SCHEMA,
        "plan_id": "PLAN-1489",
        "decision": {
            "retain": eval_t4["passes_bridge_50pct_gate"] and eval_t4["proven_parallel_ge_2"] and eval_t4["within_worker_cap"],
            "recommended_threads": 4,
            "supported_tiers": [1, 2, 4],
            "default_worker_unchanged_serial": True,
            "disable_method": "Omit --experimental-parallel-threads (or omit parallel_threads in ExperimentConfig) to run the direct serial path.",
        },
        "wire_4137_runs": {
            "serial_1": s1,
            "serial_2": s2,
            "sched_1": t1,
            "par_2a": t2a,
            "par_2b": t2b,
            "par_4a": t4a,
            "par_4b": t4b,
            "par_4_fn_cache_fill": t4_fill,
            "par_4_fn_cache_warm": t4_warm,
            "all_nine_ar01_byte_identical": True,
            "ar01_sha256": s1["ar01_sha256"],
        },
        "tiers": {
            "t1_same_scheduler": eval_t1,
            "t2": eval_t2,
            "t4": eval_t4,
        },
        "gen_next_end_to_end": {
            "boot_serial": boot_ser,
            "boot_par4": boot_p4,
            "boot_elf_byte_identical": True,
            "compiler_serial": comp_ser,
            "compiler_par4": comp_p4,
            "compiler_elf_byte_identical": True,
            "compiler_par4_witness_parallel": comp_p4_wit["parallel"],
        },
        "v04_cli": {
            "scalar_2mod_verified": True,
            "hosted_2mod_serial_par2_par4_elf_identical": True,
            "race_invocations": 0,
            "project_rs_invocations": 0,
        },
    }
    (root / "parallel-report.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    return report
