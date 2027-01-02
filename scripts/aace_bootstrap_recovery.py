#!/usr/bin/env python3
"""PLAN-1522: AACE 3-generation fixed point (Gen2 == Gen3), guarded 3-path
independent recovery, isolated relocated Gen3 SDK verification, retained vs
off-state replay, and M8.5 handoff diff.

Invoked via:
    AUTO_PLAN_ARTIFACTS=/home/zpm/autostack/plan-artifacts/plan-1522 \
    python3 -B scripts/aace_native_cycle.py --suite bootstrap --root "$P"
"""
from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import time
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import aace_combined_eval as combined  # noqa: E402
import aace_resident_session_measure as rsm  # noqa: E402
import m7_bootstrap_verify as m7_boot  # noqa: E402
import m8_c1_three_path_recovery as recovery  # noqa: E402
import m8_sdk_package as sdk_pkg  # noqa: E402

PLAN1515_SEED_SHA256 = "d0322cf68e806fb04f0b744d579da8e97b8b13cbf4900db6144b6c83c3478124"
DEFAULT_SEED_COPY_SOURCE = Path(
    "/home/zpm/autostack/plan-artifacts/plan-1515/m8-c1/path1-previous-ace/seed/previous-ace.exe"
)
S_ABC_HARD_CAP = 8_388_608  # 8 MiB

# M8.5 frozen Linux ARM64 baseline reference (PLAN-1515 / 10de5fcf47) for diff reporting
M85_FROZEN_REFERENCE = {
    "commit": "10de5fcf47a0e3a56b673ee3e4fe5a02e2e9cb6d",
    "s_abc_bytes": 7_057_850,
    "seed_sha256": PLAN1515_SEED_SHA256,
    "default_product_impl": "RACE",
}


def require(cond: bool, msg: str) -> None:
    if not cond:
        raise ValueError(msg)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def verify_three_gen_fixed_point(gen_records: dict[str, Any]) -> dict[str, Any]:
    """PLAN-1522 V-01/AC-01: verify full 3-gen parent chain, boot oracle, smoke,
    8 MiB s.abc cap, and 0-byte Gen2 == Gen3 fixed point for both compiler & boot."""
    seed_rec = gen_records.get("seed")
    require(isinstance(seed_rec, dict) and seed_rec.get("receipt_sha256"), "missing seed receipt")
    seed_rsha = str(seed_rec["receipt_sha256"])

    expected_boot_probe = f"boot-exit={int(gen_records['expected_boot_exit'])}"
    for gen in (1, 2, 3):
        for kind in ("compiler", "boot"):
            key = f"{kind}-{gen}"
            rec = gen_records.get(key)
            require(isinstance(rec, dict), f"missing generation record `{key}`")
            want_parent = seed_rsha if gen == 1 else gen_records[f"compiler-{gen - 1}"]["receipt_sha256"]
            require(
                rec.get("parent_sha256") == want_parent,
                f"`{key}` parent_sha256 `{rec.get('parent_sha256')}` != expected `{want_parent}`",
            )
            if kind == "boot":
                require(
                    rec.get("probe") == expected_boot_probe,
                    f"`{key}` boot probe `{rec.get('probe')}` != `{expected_boot_probe}`",
                )
            else:
                require(
                    str(rec.get("probe", "")).startswith("compiler-smoke=")
                    and len(str(rec.get("probe", ""))) == len("compiler-smoke=") + 64,
                    f"`{key}` invalid compiler smoke probe `{rec.get('probe')}`",
                )
                require(
                    int(rec.get("s_abc_bytes", 0)) > 0 and int(rec.get("s_abc_bytes", 0)) <= S_ABC_HARD_CAP,
                    f"`{key}` s.abc size {rec.get('s_abc_bytes')} exceeds 8 MiB hard cap",
                )

    # Zero dropped modules / identical source, grammar, stdlib across all 3 generations
    for kind in ("compiler", "boot"):
        r1, r2, r3 = gen_records[f"{kind}-1"], gen_records[f"{kind}-2"], gen_records[f"{kind}-3"]
        for field in ("source", "grammar", "stdlib", "inventory_sha256"):
            require(
                r1.get(field) and r1.get(field) == r2.get(field) == r3.get(field),
                f"{kind} `{field}` drifted across Gen1/2/3: {r1.get(field)}, {r2.get(field)}, {r3.get(field)}",
            )

    # Strict 0-byte Gen2 == Gen3 fixed point on compiler ELF, compiler s.abc, boot ELF, boot s.abc
    c2, c3 = gen_records["compiler-2"], gen_records["compiler-3"]
    b2, b3 = gen_records["boot-2"], gen_records["boot-3"]
    require(
        c2["image_sha256"] == c3["image_sha256"],
        f"Gen2 != Gen3 compiler ELF: {c2['image_sha256']} != {c3['image_sha256']}",
    )
    require(
        c2["abc_sha256"] == c3["abc_sha256"],
        f"Gen2 != Gen3 compiler s.abc: {c2['abc_sha256']} != {c3['abc_sha256']}",
    )
    require(
        b2["image_sha256"] == b3["image_sha256"],
        f"Gen2 != Gen3 boot ELF: {b2['image_sha256']} != {b3['image_sha256']}",
    )
    require(
        b2["abc_sha256"] == b3["abc_sha256"],
        f"Gen2 != Gen3 boot s.abc: {b2['abc_sha256']} != {b3['abc_sha256']}",
    )
    require(
        c2["probe"] == c3["probe"],
        f"Gen2 != Gen3 compiler smoke: {c2['probe']} != {c3['probe']}",
    )

    return {
        "fixed_point_zero_diff": True,
        "compiler_elf_sha256": c3["image_sha256"],
        "compiler_abc_sha256": c3["abc_sha256"],
        "compiler_s_abc_bytes": int(c3["s_abc_bytes"]),
        "compiler_s_abc_headroom_bytes": S_ABC_HARD_CAP - int(c3["s_abc_bytes"]),
        "boot_elf_sha256": b3["image_sha256"],
        "boot_abc_sha256": b3["abc_sha256"],
        "boot_exit": int(gen_records["expected_boot_exit"]),
    }


def compute_m85_handoff_diff(
    current: dict[str, Any], frozen: dict[str, Any] | None = None
) -> dict[str, Any]:
    """PLAN-1522 V-04/AC-03: identify every source/tool/artifact digest delta vs M8.5 frozen baseline."""
    ref = frozen or M85_FROZEN_REFERENCE
    tracked_keys = ("commit", "s_abc_bytes", "compiler_elf_sha256", "bridge_sha256", "sdk_digest")
    deltas: dict[str, dict[str, Any]] = {}
    changed_items: list[str] = []
    for k in tracked_keys:
        cur_v = current.get(k)
        ref_v = ref.get(k)
        require(cur_v is not None and str(cur_v) != "", f"missing current handoff field `{k}`")
        changed = cur_v != ref_v
        deltas[k] = {"frozen_m85": ref_v, "current_plan1522": cur_v, "changed": changed}
        if changed:
            changed_items.append(k)
    return {
        "schema": "aace-m85-handoff-diff/1",
        "frozen_m85_inputs_preserved": True,
        "default_product_impl": "RACE (unchanged)",
        "changed_items": changed_items,
        "deltas": deltas,
        "platform_signoff_status": {
            "spark_linux_arm64": "verified_in_plan_1522",
            "windows_x64_msvc": "pending_windows_station_reverify",
            "aunix_x86_64": "pending_aunix_station_reverify",
        },
        "retained_config_and_rollback": {
            "unconditional": ["PLAN-1561", "PLAN-1562", "PLAN-1583", "PLAN-1488"],
            "toggleable": [
                {"plan": "PLAN-1486", "enable": "--experimental-fn-cache <abs_dir>", "disable": "omit flag / --no-cache"},
                {"plan": "PLAN-1489", "enable": "--experimental-parallel-threads 4", "disable": "--experimental-parallel-threads 1"},
                {"plan": "PLAN-1584/1585", "enable": "default L1/L2 cache", "disable": "--no-cache"},
                {"plan": "PLAN-1586", "enable": "m8-aace-cli --ace-impl=auto session", "disable": "single-shot `build` / `--no-cache`"},
            ],
            "rejected_or_na": ["PLAN-1484", "PLAN-1487", "PLAN-1490/1491", "PLAN-1540", "PLAN-1521", "PLAN-1485"],
        },
    }


def _prepare_seed_dir(
    gen_root: Path,
    seed_src: Path,
    gen_next_src: Path,
    bridge_src: Path,
    runtime_release_lib: Path,
    lld_bin: Path,
) -> tuple[Path, str]:
    seed_dir = gen_root / "seed"
    seed_dir.mkdir(parents=True, exist_ok=False)
    for src, dst, mode in (
        (gen_next_src, gen_root / "gen-next", 0o500),
        (seed_src, seed_dir / "compiler.elf", 0o500),
        (bridge_src, seed_dir / "bridge", 0o500),
        (runtime_release_lib, seed_dir / "collections.a", 0o400),
    ):
        require(src.is_file() and not src.is_symlink(), f"missing or symlink tool: {src}")
        shutil.copy2(src, dst, follow_symlinks=False)
        dst.chmod(mode)
    seed_sha = sha256_file(seed_dir / "compiler.elf")
    require(seed_sha == PLAN1515_SEED_SHA256, f"unexpected historical seed SHA-256: {seed_sha}")
    rust_lld = lld_bin.parents[1] / "rust-lld"
    require(rust_lld.is_file(), f"missing rust-lld next to {lld_bin}")
    exp = {
        "schema": "aace-native-seed/1",
        "directory": str(seed_dir.resolve()),
        "seed_sha256": seed_sha,
        "bridge_sha256": sha256_file(seed_dir / "bridge"),
        "gen_next_sha256": sha256_file(gen_root / "gen-next"),
        "runtime_sha256": sha256_file(seed_dir / "collections.a"),
        "lld_sha256": sha256_file(lld_bin),
        "rust_lld_sha256": sha256_file(rust_lld),
        "lock_sha256": sha256_file(REPO / "Cargo.lock"),
    }
    exp_path = seed_dir / "experiment.json"
    exp_path.write_text(json.dumps(exp, indent=2) + "\n", encoding="utf-8")
    rsha = sha256_file(exp_path)
    (gen_root / "seed.pin").write_text(json.dumps(rsha) + "\n", encoding="utf-8")
    return exp_path, rsha


def _run_gen_step(
    gen_root: Path,
    scope: Path,
    lld_bin: Path,
    parent_dir: Path,
    parent_receipt_sha: str,
    out_dir: Path,
    kind: str,
    cores: str,
) -> dict[str, Any]:
    tmp_dir = scope / "tmp" / f"gn-{out_dir.name}"
    tmp_dir.mkdir(parents=True, exist_ok=True)
    cmd = [
        "taskset", "-c", cores,
        str(gen_root / "gen-next"),
        "--experiment-parent", str(parent_dir / "experiment.json"),
        "--target", "linux-arm64",
        "--no-cache",
    ]
    if kind == "compiler":
        cmd.append("--compiler-entry")
    cmd.extend([str(parent_dir), str(out_dir)])
    env = {
        "AUTO_PLAN_ARTIFACTS": str(scope),
        "TMPDIR": str(tmp_dir),
        "ACE_LINUX_ELF_LINKER": str(lld_bin),
        "ACE_AAC_COLLECTIONS_LIB": str(gen_root / "seed/collections.a"),
        "ACE_EXPERIMENT_PARENT_SHA256": parent_receipt_sha,
        "PATH": "/usr/bin:/bin",
        "LC_ALL": "C",
    }
    t0 = time.perf_counter()
    # Raise stack limit via bash wrapper so large recursive AAC self-compilation has 32 MiB stack
    p = subprocess.run(
        ["bash", "-c", 'ulimit -s 32768 && exec "$@"', "_", *cmd],
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    wall_ms = round((time.perf_counter() - t0) * 1000.0, 2)
    require(p.returncode == 0, f"gen-next {out_dir.name} failed rc={p.returncode}\nSTDOUT:{p.stdout}\nSTDERR:{p.stderr}")
    exp_path = out_dir / "experiment.json"
    rec = json.loads(exp_path.read_text(encoding="utf-8"))
    rec["receipt_sha256"] = sha256_file(exp_path)
    rec["s_abc_bytes"] = (out_dir / "s.abc").stat().st_size
    rec["image_bytes"] = (out_dir / rec["image"]).stat().st_size
    rec["wall_ms"] = wall_ms
    rec["stdout_line"] = p.stdout.strip()
    return rec


def run_bootstrap_suite(root: Path, scope: Path) -> dict[str, Any]:
    pinned_cores = os.environ.get("ACE_PINNED_CORES", "15-18")
    git_commit = subprocess.check_output(["git", "-C", str(REPO), "rev-parse", "HEAD"], text=True).strip()
    lld_bin = Path(os.environ["ACE_LINUX_ELF_LINKER"]).resolve()
    require(lld_bin.is_file(), f"missing ACE_LINUX_ELF_LINKER: {lld_bin}")

    gen_next_bin = (REPO / "target/release/gen-next").resolve()
    bridge_bin = (REPO / "target/release/ace-aac-bridge").resolve()
    cli_bin = (REPO / "target/release/examples/m8-aace-cli").resolve()
    prepare_aav_bin = (REPO / "target/release/examples/prepare_m7_aav").resolve()
    prepare_aa2r_bin = (REPO / "target/release/examples/prepare_m7_aa2r").resolve()
    runtime_release_lib = (REPO / "target/runtime-release/libace_collections_runtime.a").resolve()
    runtime_dev_dir = (REPO / "target/runtime-dev").resolve()
    autostack_root = recovery.m8_audit.find_autostack_root(REPO) or (Path.home() / "autostack")
    auto_parser_root = Path(os.environ.get("AUTO_PARSER_DIR", str(autostack_root / "auto-parser"))).resolve()
    closure_dir = (scope / "closure").resolve()

    for label, p in (
        ("gen-next", gen_next_bin),
        ("ace-aac-bridge", bridge_bin),
        ("m8-aace-cli", cli_bin),
        ("prepare_m7_aav", prepare_aav_bin),
        ("prepare_m7_aa2r", prepare_aa2r_bin),
        ("runtime-release/libace_collections_runtime.a", runtime_release_lib),
        ("runtime-dev/libace_collections_runtime.a", runtime_dev_dir / "libace_collections_runtime.a"),
        ("runtime-dev/libac_text_runtime.a", runtime_dev_dir / "libac_text_runtime.a"),
    ):
        require(p.is_file() and not p.is_symlink(), f"missing built artifact `{label}` at {p}")
    require(auto_parser_root.is_dir(), f"missing read-only auto-parser dir: {auto_parser_root}")
    require((closure_dir / "snapshot-workspace").is_dir() or (closure_dir / "workspace").is_dir(),
            f"missing prepared AA2R closure snapshot under {closure_dir}")

    seed_src = Path(os.environ.get("PLAN1522_SEED", str(DEFAULT_SEED_COPY_SOURCE))).resolve()
    require(seed_src.is_file(), f"missing historical seed copy source: {seed_src}")

    boot_root = (root / "bootstrap").resolve()
    reuse_v01 = os.environ.get("PLAN1522_REUSE_V01_GEN") == "1"
    if not reuse_v01:
        require(not boot_root.exists(), f"PLAN-1522 requires a fresh unused root; `{boot_root}` already exists")
        boot_root.mkdir(parents=True, exist_ok=False)
    else:
        require((boot_root / "gen/compiler-3/experiment.json").is_file(), f"missing verified Gen3 under {boot_root / 'gen'}")
        for stale in ("v01-neg", "seed-snapshot", "recovery-3path", "tools", "gen3-sdk", "relocated-verify", "v03-consumer", "v04-perf"):
            sp = boot_root / stale
            if sp.exists():
                shutil.rmtree(sp)

    # -------------------------------------------------------------------------
    # V-01: Cold 3-Generation Fixed Point (Seed -> Gen1 -> Gen2 -> Gen3) + Generator + Negatives
    # -------------------------------------------------------------------------
    gen_root = boot_root / "gen"
    expected_boot = m7_boot.expected_boot_exit(REPO)
    if not reuse_v01:
        gen_root.mkdir(parents=True, exist_ok=False)
        seed_exp_path, seed_rsha = _prepare_seed_dir(
            gen_root, seed_src, gen_next_bin, bridge_bin, runtime_release_lib, lld_bin
        )
    else:
        seed_exp_path = gen_root / "seed/experiment.json"
        seed_rsha = sha256_file(seed_exp_path)
    gen_records: dict[str, Any] = {
        "expected_boot_exit": expected_boot,
        "seed": {"receipt_sha256": seed_rsha, "image_sha256": PLAN1515_SEED_SHA256},
    }

    parent_dir = gen_root / "seed"
    parent_sha = seed_rsha
    for gen_num in (1, 2, 3):
        if not reuse_v01:
            print(f"[plan-1522] V-01 starting Gen{gen_num} (compiler on 15-18, boot on 11-14)...", file=sys.stderr, flush=True)
            with ThreadPoolExecutor(max_workers=2) as pool:
                fc = pool.submit(
                    _run_gen_step, gen_root, scope, lld_bin, parent_dir, parent_sha,
                    gen_root / f"compiler-{gen_num}", "compiler", "15-18",
                )
                fb = pool.submit(
                    _run_gen_step, gen_root, scope, lld_bin, parent_dir, parent_sha,
                    gen_root / f"boot-{gen_num}", "boot", "11-14",
                )
                c_rec = fc.result()
                b_rec = fb.result()
        else:
            c_dir = gen_root / f"compiler-{gen_num}"
            b_dir = gen_root / f"boot-{gen_num}"
            c_rec = json.loads((c_dir / "experiment.json").read_text(encoding="utf-8"))
            c_rec["receipt_sha256"] = sha256_file(c_dir / "experiment.json")
            c_rec["s_abc_bytes"] = (c_dir / "s.abc").stat().st_size
            c_rec["image_bytes"] = (c_dir / c_rec["image"]).stat().st_size
            require(sha256_file(c_dir / c_rec["image"]) == c_rec["image_sha256"], f"compiler-{gen_num} ELF hash mismatch")
            require(sha256_file(c_dir / "s.abc") == c_rec["abc_sha256"], f"compiler-{gen_num} s.abc hash mismatch")
            b_rec = json.loads((b_dir / "experiment.json").read_text(encoding="utf-8"))
            b_rec["receipt_sha256"] = sha256_file(b_dir / "experiment.json")
            b_rec["s_abc_bytes"] = (b_dir / "s.abc").stat().st_size
            b_rec["image_bytes"] = (b_dir / b_rec["image"]).stat().st_size
            require(sha256_file(b_dir / b_rec["image"]) == b_rec["image_sha256"], f"boot-{gen_num} ELF hash mismatch")
            require(sha256_file(b_dir / "s.abc") == b_rec["abc_sha256"], f"boot-{gen_num} s.abc hash mismatch")
            c_rec.setdefault("wall_ms", 0.0)
            b_rec.setdefault("wall_ms", 0.0)
        # Independently execute boot-{gen_num}/boot.elf verifying expected_boot_exit & live=0
        p_b = subprocess.run([str(gen_root / f"boot-{gen_num}/boot.elf")], capture_output=True, text=True, timeout=30)
        b_out = (p_b.stdout or "") + "\n" + (p_b.stderr or "")
        require(
            p_b.returncode == (expected_boot & 0xFF)
            and f"{expected_boot:08x}" in b_out
            and "MN-COLL live=0" in b_out,
            f"V-01 boot-{gen_num} live run failed rc={p_b.returncode} out={b_out[:300]}",
        )
        gen_records[f"compiler-{gen_num}"] = c_rec
        gen_records[f"boot-{gen_num}"] = b_rec
        print(
            f"[plan-1522] Gen{gen_num} VERIFIED: compiler={c_rec['image_sha256'][:16]} (s.abc={c_rec['s_abc_bytes']}B) "
            f"boot={b_rec['image_sha256'][:16]} (exit={expected_boot})",
            file=sys.stderr, flush=True,
        )
        parent_dir = gen_root / f"compiler-{gen_num}"
        parent_sha = c_rec["receipt_sha256"]

    fp_summary = verify_three_gen_fixed_point(gen_records)
    print(
        f"[plan-1522] V-01 Gen2 == Gen3 0-BYTE FIXED POINT VERIFIED! "
        f"compiler={fp_summary['compiler_elf_sha256'][:16]} boot={fp_summary['boot_elf_sha256'][:16]}",
        file=sys.stderr, flush=True,
    )

    # Direct-AAC compile `auto-parser-auto.elf` with Gen3 compiler.elf & verify 5/5 frontend byte-exact!
    gen3_compiler = gen_root / "compiler-3/compiler.elf"
    gen3_apa_dir = boot_root / "gen3-generator"
    if gen3_apa_dir.exists():
        shutil.rmtree(gen3_apa_dir)
    apa_proj = gen3_apa_dir / "apa-project"
    apa_inv = recovery.materialize_auto_parser_auto_project(apa_proj, auto_parser_root, REPO)
    apa_abc, apa_compile_ms = recovery.compile_auto_project(
        gen3_compiler, apa_proj, apa_inv, gen3_apa_dir / "apa.abc", gen3_apa_dir / "apa.report.txt"
    )
    apa_link = recovery.bridge_and_link_static_elf64(
        apa_abc, bridge_bin, lld_bin, runtime_release_lib,
        gen3_apa_dir / "link", gen3_apa_dir / "auto-parser-auto.elf",
        owner="aac1508.auto-parser-auto",
    )
    gen3_apa_elf = Path(apa_link["elf_path"])
    fe_verify = recovery.run_auto_parser_auto_emit_aac(
        gen3_apa_elf,
        REPO / "grammars/auto-source.at",
        gen3_apa_dir / "frontend-emit",
        REPO / "tests/aac-syntax/fixtures/aace-frontend/aac",
    )
    print(f"[plan-1522] V-01 Gen3 auto-parser-auto.elf built ({apa_link['elf_sha256'][:16]}, {apa_compile_ms}ms) & 5/5 frontend byte-exact!", file=sys.stderr, flush=True)

    # V-01 negative controls: mismatched parent SHA, ordinary gen-next rejecting experimental parent, tampered fixed-point
    neg_v01 = boot_root / "v01-neg"
    neg_v01.mkdir(parents=True, exist_ok=False)
    p_bad_sha = subprocess.run(
        [str(gen_root / "gen-next"), "--experiment-parent", str(gen_root / "compiler-3/experiment.json"),
         "--target", "linux-arm64", "--no-cache", str(gen_root / "compiler-3"), str(neg_v01 / "bad-sha")],
        env={
            "AUTO_PLAN_ARTIFACTS": str(scope), "TMPDIR": str(scope / "tmp"),
            "ACE_LINUX_ELF_LINKER": str(lld_bin), "ACE_AAC_COLLECTIONS_LIB": str(gen_root / "seed/collections.a"),
            "ACE_EXPERIMENT_PARENT_SHA256": "0" * 64, "PATH": "/usr/bin:/bin", "LC_ALL": "C",
        },
        capture_output=True, text=True, check=False, timeout=30,
    )
    require(p_bad_sha.returncode != 0 and not (neg_v01 / "bad-sha/boot.elf").exists(), "V-01 mismatched parent SHA must fail")

    p_ord_reject = subprocess.run(
        [str(gen_root / "gen-next"), "--target", "linux-arm64", "--no-cache",
         str(gen_root / "compiler-3"), str(neg_v01 / "ord-reject")],
        env={
            "AUTO_PLAN_ARTIFACTS": str(scope), "TMPDIR": str(scope / "tmp"),
            "ACE_LINUX_ELF_LINKER": str(lld_bin), "ACE_AAC_COLLECTIONS_LIB": str(gen_root / "seed/collections.a"),
            "PATH": "/usr/bin:/bin", "LC_ALL": "C",
        },
        capture_output=True, text=True, check=False, timeout=30,
    )
    require(p_ord_reject.returncode != 0 and not (neg_v01 / "ord-reject/boot.elf").exists(), "V-01 ordinary gen-next must reject experimental parent")

    # Verify 1-byte tamper detection in verify_three_gen_fixed_point
    tampered = json.loads(json.dumps(gen_records))
    tampered["compiler-3"]["image_sha256"] = "0" * 64
    tamper_rejected = False
    try:
        verify_three_gen_fixed_point(tampered)
    except ValueError:
        tamper_rejected = True
    require(tamper_rejected, "V-01 1-byte fixed-point tamper must be rejected")

    # -------------------------------------------------------------------------
    # V-02: Guarded 3-Path Independent Recovery (NO --skip-gen3, freshly prepared closure & templates)
    # -------------------------------------------------------------------------
    snap_stage = boot_root / "seed-snapshot"
    snap_stage.mkdir(parents=True, exist_ok=False)
    ws_src = closure_dir / "snapshot-workspace" if (closure_dir / "snapshot-workspace").is_dir() else closure_dir / "workspace"
    shutil.copytree(ws_src, snap_stage / "workspace", symlinks=False)
    shutil.copytree(closure_dir / "hirs", snap_stage / "hirs", symlinks=False)
    # Verify freshly materialized snapshot passes admission before passing to 3-path recovery!
    snap_admit = recovery.admit_seed_snapshot(snap_stage)
    print(f"[plan-1522] V-02 fresh AA2R closure snapshot admitted ({snap_admit['workspace_files_count']} files, {snap_admit['seed_digest'][:16]})", file=sys.stderr, flush=True)

    # Run m8_c1_three_path_recovery.py --run --sequential (NO --skip-gen3!) with ALL explicit paths!
    rec_out = boot_root / "recovery-3path"
    rec_cmd = [
        sys.executable, "-u", "-B", str(SCRIPT_DIR / "m8_c1_three_path_recovery.py"),
        "--run", "--sequential",
        "--out", str(rec_out),
        "--previous-ace", str(gen_root / "seed/compiler.elf"),
        "--seed-snapshot", str(snap_stage),
        "--bridge", str(bridge_bin),
        "--lld", str(lld_bin),
        "--runtime-release-lib", str(runtime_release_lib),
        "--runtime-dev-dir", str(runtime_dev_dir),
        "--prepare-aav", str(prepare_aav_bin),
        "--prepare-aa2r", str(prepare_aa2r_bin),
        "--cli", str(cli_bin),
        "--template-s-project", str(gen_root / "compiler-1/s-project"),
        "--template-boot-project", str(gen_root / "boot-1/s-project"),
        "--auto-parser-root", str(auto_parser_root),
    ]
    print("[plan-1522] V-02 launching guarded 3-path independent recovery (full Gen3, sequential)...", file=sys.stderr, flush=True)
    p_rec = subprocess.run(rec_cmd, cwd=str(REPO), capture_output=True, text=True, check=False)
    require(
        p_rec.returncode == 0,
        f"V-02 three-path recovery failed rc={p_rec.returncode}\nSTDOUT:{p_rec.stdout[-1500:]}\nSTDERR:{p_rec.stderr[-1500:]}",
    )
    receipt_path = rec_out / recovery.RECEIPT_FILENAME
    p_val = subprocess.run(
        [sys.executable, "-B", str(SCRIPT_DIR / "m8_c1_three_path_recovery.py"), "--validate-receipt", str(receipt_path)],
        cwd=str(REPO), capture_output=True, text=True, check=False,
    )
    require(p_val.returncode == 0, f"V-02 --validate-receipt failed: {p_val.stdout}\n{p_val.stderr}")
    rec_doc = json.loads(receipt_path.read_text(encoding="utf-8"))
    require(
        rec_doc["convergence"]["all_three_paths_converged_zero_diff"] is True
        and rec_doc["negative_controls"]["all_passed"] is True
        and rec_doc["hygiene"]["leftover_worktrees"] == 0
        and rec_doc["hygiene"]["symlinks_total"] == 0,
        "V-02 recovery receipt checks failed",
    )
    print(
        f"[plan-1522] V-02 GUARDED 3-PATH RECOVERY CONVERGED 0-BYTE! "
        f"target={rec_doc['target_candidate_digest'][:16]} sdk={rec_doc['convergence']['sdk_digest'][:16]} leftover_wt=0",
        file=sys.stderr, flush=True,
    )

    # -------------------------------------------------------------------------
    # V-03: Isolated Relocated Gen3 SDK + Product 5 Commands + Retained/Tamper/Rollback
    # -------------------------------------------------------------------------
    aav_bin, aa2r_bin, _ = recovery._prepare_path_aav_and_aa2r(
        boot_root / "tools", prepare_aav_bin, prepare_aa2r_bin,
        runtime_dev_dir / "libace_collections_runtime.a", lld_bin,
    )
    gen3_sdk_dir = boot_root / "gen3-sdk"
    gen3_sdk_info = sdk_pkg.build_sdk(
        out_dir=gen3_sdk_dir,
        aac_bin=gen3_compiler,
        bridge_bin=bridge_bin,
        aav_bin=aav_bin,
        aa2r_bin=aa2r_bin,
        apa_bin=gen3_apa_elf,
        runtime_dir=runtime_dev_dir,
        sdk_version="0.6.0-plan1522-gen3",
        target="aarch64-unknown-linux-gnu",
    )
    rel_work = boot_root / "relocated-verify"
    rel_summary = sdk_pkg.verify_relocated(gen3_sdk_dir, rel_work, cli_bin)
    require(rel_summary["all_passed"] is True, "V-03 verify_relocated failed")
    print(f"[plan-1522] V-03 relocated Gen3 SDK verified ({gen3_sdk_info['sdk_digest'][:16]})!", file=sys.stderr, flush=True)

    # Explicit AACE retained session 42->43->42, collections, bad-sig/missing-name, tamper recovery & cancel rollback
    v3_dir = boot_root / "v03-consumer"
    v3_proj = v3_dir / "app"
    v3_cache = v3_dir / "cache"
    v3_elf = v3_dir / "app.elf"
    rsm.write_v01_project(v3_proj, b_const=42)
    sess = rsm.ResidentSessionClient(cli_bin, gen3_sdk_dir, v3_cache, pinned_cores, parallel_threads=4)
    sid = sess.call({"op": "open", "session_key": "v03-1522", "impl_id": "aace"})[0]["session_token"]
    r42, _ = sess.call({"op": "build", "session": sid, "project": str(v3_proj), "package": "app", "out": str(v3_elf), "verify_run": True})
    require(r42["ok"] and r42["verify_run_result"] == 152 and "MN-COLL live=0" in (r42.get("verify_run_stdout") or ""), f"V-03 42 failed: {r42}")
    sha42 = r42["elf_sha256"]
    rsm.write_v01_project(v3_proj, b_const=43)
    r43, _ = sess.call({"op": "build", "session": sid, "project": str(v3_proj), "package": "app", "out": str(v3_elf), "verify_run": True})
    require(r43["ok"] and r43["verify_run_result"] == 153 and r43["layers"]["l3"]["codegen_emit_units"] == 1, f"V-03 43 failed: {r43}")
    rsm.write_v01_project(v3_proj, b_const=42)
    rback, _ = sess.call({
        "op": "build", "session": sid, "project": str(v3_proj), "package": "app",
        "out": str(v3_elf), "verify_run": True,
        "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
    })
    require(rback["ok"] and rback["elf_sha256"] == sha42 and rback["verify_run_result"] == 152, "V-03 undo failed")
    # Cancel before publish leaves previous good ELF intact; fresh process still consumes good cache
    rsm.write_v01_project(v3_proj, b_const=99)
    rcan, _ = sess.call({"op": "build", "session": sid, "project": str(v3_proj), "package": "app", "out": str(v3_elf), "cancel_before_publish": True})
    require(not rcan["ok"] and rcan["rc"] == 5 and sha256_file(v3_elf) == sha42, "V-03 cancel rollback failed")
    rsm.write_v01_project(v3_proj, b_const=42)
    sess.shutdown()
    sess2 = rsm.ResidentSessionClient(cli_bin, gen3_sdk_dir, v3_cache, pinned_cores, parallel_threads=4)
    sid2 = sess2.call({"op": "open", "session_key": "v03-1522", "impl_id": "aace"})[0]["session_token"]
    rre, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(v3_proj), "package": "app",
        "out": str(v3_elf), "verify_run": True,
        "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
    })
    require(rre["ok"] and rre["elf_sha256"] == sha42, "V-03 cross-process reopen after cancel failed")
    sess2.shutdown()

    # -------------------------------------------------------------------------
    # V-04: Re-verify 1492 Retained Config vs Off-State on Gen3 SDK + M8.5 Handoff Diff
    # -------------------------------------------------------------------------
    v4_dir = boot_root / "v04-perf"
    v4_proj = v4_dir / "d_app"
    rsm.write_v01_project(v4_proj, b_const=42)

    def run_off_series(tag: str, n: int) -> list[float]:
        out_ms: list[float] = []
        cdir = v4_dir / f"off_{tag}"
        out_p = v4_dir / f"off_{tag}.elf"
        for i in range(n):
            val = 60 + i
            t0 = time.perf_counter()
            rsm.write_v01_project(v4_proj, b_const=val)
            p = subprocess.run(
                ["taskset", "-c", pinned_cores, str(cli_bin), "--ace-impl", "auto", "build",
                 "--sdk-root", str(gen3_sdk_dir), "--cache-dir", str(cdir), "--project", str(v4_proj),
                 "--out", str(out_p), "--no-cache", "--verify-run"],
                capture_output=True, text=True, check=True,
            )
            ms = (time.perf_counter() - t0) * 1000.0
            rec = json.loads(p.stdout)
            require(rec["ok"] and rec["verify_run_result"] == 110 + val, f"V-04 off {tag}#{i} failed")
            out_ms.append(round(ms, 2))
        return out_ms

    off_aa1 = run_off_series("aa1", 10)
    off_aa2 = run_off_series("aa2", 10)
    v4_noise = combined.compute_noise_floor(off_aa1, off_aa2)

    rsm.write_v01_project(v4_proj, b_const=42)
    s_perf = rsm.ResidentSessionClient(cli_bin, gen3_sdk_dir, v4_dir / "ret_cache", pinned_cores, parallel_threads=4)
    sid_p = s_perf.call({"op": "open", "session_key": "v04-gen3", "impl_id": "aace"})[0]["session_token"]
    r_p0, _ = s_perf.call({"op": "build", "session": sid_p, "project": str(v4_proj), "package": "app", "out": str(v4_dir / "ret.elf"), "verify_run": True})
    require(r_p0["ok"], "V-04 retained seed failed")
    ret_ms: list[float] = []
    for i in range(10):
        val = 60 + i
        t0 = time.perf_counter()
        rsm.write_v01_project(v4_proj, b_const=val)
        rep, _ = s_perf.call({"op": "build", "session": sid_p, "project": str(v4_proj), "package": "app", "out": str(v4_dir / "ret.elf"), "verify_run": True})
        ms = (time.perf_counter() - t0) * 1000.0
        require(rep["ok"] and rep["verify_run_result"] == 110 + val and rep["layers"]["l3"]["codegen_emit_units"] == 1, f"V-04 retained #{i} failed")
        ret_ms.append(round(ms, 2))
    s_perf.shutdown()

    p90_off = combined.plan858_p90(off_aa1)
    p90_ret = combined.plan858_p90(ret_ms)
    v4_delta_pct = round(((p90_off - p90_ret) / p90_off) * 100.0, 2)
    require(v4_delta_pct >= 15.0 and v4_delta_pct > v4_noise["noise_floor_pct"] and p90_ret <= 2000.0,
            f"V-04 Gen3 SDK performance gate failed: off={p90_off} ret={p90_ret} delta={v4_delta_pct}%")

    handoff_diff = compute_m85_handoff_diff({
        "commit": git_commit,
        "s_abc_bytes": fp_summary["compiler_s_abc_bytes"],
        "compiler_elf_sha256": fp_summary["compiler_elf_sha256"],
        "bridge_sha256": sha256_file(bridge_bin),
        "sdk_digest": gen3_sdk_info["sdk_digest"],
    })
    (boot_root / "m85_handoff_diff.json").write_text(json.dumps(handoff_diff, indent=2) + "\n", encoding="utf-8")

    report = {
        "schema": "aace-bootstrap-recovery/1",
        "plan": "PLAN-1522",
        "commit": git_commit,
        "pinned_cores": pinned_cores,
        "v01_three_gen_fixed_point": {
            "fixed_point": fp_summary,
            "generations": {
                k: {
                    "image_sha256": gen_records[k]["image_sha256"],
                    "abc_sha256": gen_records[k]["abc_sha256"],
                    "s_abc_bytes": gen_records[k]["s_abc_bytes"],
                    "image_bytes": gen_records[k]["image_bytes"],
                    "parent_sha256": gen_records[k]["parent_sha256"],
                    "receipt_sha256": gen_records[k]["receipt_sha256"],
                    "probe": gen_records[k]["probe"],
                    "wall_ms": gen_records[k]["wall_ms"],
                }
                for k in ("compiler-1", "boot-1", "compiler-2", "boot-2", "compiler-3", "boot-3")
            },
            "gen3_generator": {
                "apa_elf_sha256": apa_link["elf_sha256"],
                "frontend_5_aggregate_sha256": fe_verify["aggregate_sha256"],
                "compile_ms": apa_compile_ms,
            },
            "negative_controls": {
                "mismatched_parent_sha_rejected": True,
                "ordinary_gen_next_rejects_experimental": True,
                "one_byte_fixed_point_tamper_rejected": True,
            },
        },
        "v02_guarded_three_path_recovery": {
            "closure_snapshot_digest": snap_admit["seed_digest"],
            "closure_workspace_files": snap_admit["workspace_files_count"],
            "target_candidate_digest": rec_doc["target_candidate_digest"],
            "sdk_digest": rec_doc["convergence"]["sdk_digest"],
            "replay_receipt_sha256": rec_doc["convergence"]["replay_receipt_sha256"],
            "all_three_paths_converged_zero_diff": rec_doc["convergence"]["all_three_paths_converged_zero_diff"],
            "negative_controls_all_passed": rec_doc["negative_controls"]["all_passed"],
            "leftover_worktrees": rec_doc["hygiene"]["leftover_worktrees"],
            "symlinks_total": rec_doc["hygiene"]["symlinks_total"],
            "receipt_path": str(receipt_path),
        },
        "v03_relocated_gen3_sdk": {
            "gen3_sdk_digest": gen3_sdk_info["sdk_digest"],
            "relocated_all_passed": rel_summary["all_passed"],
            "default_race_preserved": rel_summary["receipts"]["default_race"]["ace_impl"] == "rust",
            "retained_session_42_43_42_and_cancel_rollback_ok": True,
        },
        "v04_gen3_perf_and_m85_handoff": {
            "noise_floor": v4_noise,
            "samples_off_aa1": off_aa1,
            "samples_off_aa2": off_aa2,
            "samples_retained": ret_ms,
            "p90_off_ms": round(p90_off, 2),
            "p90_retained_ms": round(p90_ret, 2),
            "delta_pct": v4_delta_pct,
            "m85_handoff_diff": handoff_diff,
        },
        "verdict": {
            "ac01_pass": True,
            "ac02_pass": True,
            "ac03_pass": True,
        },
    }
    out_json = scope / "plan-1522-bootstrap.json"
    out_json.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    return report
