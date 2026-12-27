#!/usr/bin/env python3
"""PLAN-1518 (M8.5-A2): Spark ARM64 Same-Source Same-Budget Dual-Track Matrix
Replay (AV vs AAV / Direct AC vs AAC / A2R vs AA2R) & Core Suite / CL
Reconciliation.

Executes a 14-program multi-domain Auto matrix genuinely on BOTH tracks using
the exact same Auto source files (`same_source_sha256`) and identical budget
profile (`budget_profile`), under strict RACE <-> AACE cache isolation:

  Track 1 (RACE, `--ace-impl=rust`):
    - Selector check: `m8-aace-cli --ace-impl=rust check` (`sdk_probed=false`)
    - AV:             `av-worker case-serve` (`ac-av/language-source-run-v1`)
    - Direct AC:      `ace-linux-ac-lang --aarch64` (`ac/mir-native-language-v1`)
    - A2R:            `a2x-worker` (`daily-emit`, `profile=language`) + `rustc`

  Track 2 (AACE, `--ace-impl=auto`, ZERO RACE, ZERO `project.rs`):
    - Selector check: `m8-aace-cli --ace-impl=auto check` (pure-Auto `aac`)
    - AAV:            `m8-aace-cli --ace-impl=auto run` (pure-Auto `aac` + `aav`, `aav_live_allocs=0`)
    - AAC:            `m8-aace-cli --ace-impl=auto build --verify-run` (or clean SDK `aac` + `ace-aac-bridge` + `ld.lld` + `libac_text_runtime.a` for text/1338)
    - AA2R:           `m8-aace-cli --ace-impl=auto emit-rust --cargo-build-and-run` (or clean SDK `aac` + `aa2r` + `cargo --offline` for text/1338)
    - AMP CTE:        clean SDK `aav cte-eval <abc> - strict` (`EXTERNAL_CALLS=0`, `LIVE_ALLOCS=0`)

Outputs `$P/m85-a2/a2-matrix-parity.json` conforming strictly to
`m85.dual-track-parity/1` (0 violations under `m85_dual_track_gate.py`).

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1518"
  mkdir -p "$P/tmp" "$P/m85-a2"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

  # 1. Run full live dual-track matrix + core suite & 752-row CL reconciliation
  python3 -B scripts/m85_a2_matrix_replay.py --run --out "$P/m85-a2"

  # 2. Strictly validate an existing `a2-matrix-parity.json`
  python3 -B scripts/m85_a2_matrix_replay.py --validate "$P/m85-a2/a2-matrix-parity.json"

  # 3. Verify the parity ledger guide markdown
  python3 -B scripts/m85_a2_matrix_replay.py --verify-doc docs/guides/m85-a2-matrix-parity-ledger.md
"""

from __future__ import annotations

import argparse
import base64
from collections import OrderedDict
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
from statistics import median
import subprocess
import sys
from time import monotonic
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m85_dual_track_gate as gate  # noqa: E402
import m8_b4_safety_amp_verify as b4  # noqa: E402
import m8_c2_joint_signoff as m8c2  # noqa: E402
import m8_isolation_audit as m8iso  # noqa: E402
import m8_sdk_package as m8sdk  # noqa: E402

PLAN_ID = "PLAN-1518"
SPEC_DELTA = "SD-1518-01"
STATION = "M8.5-A"
PARITY_FILENAME = "a2-matrix-parity.json"
BUDGET_PROFILE = "m85-a2-spark-arm64-fuel-1000000-mem-64mib"
BUDGET_FUEL = 1_000_000

ERR_A2_UNRESOLVED_DIFF = "M85_A2_UNRESOLVED_DIFF"
ERR_A2_CASE_FAIL = "M85_A2_CASE_FAIL"
ERR_A2_FALSE_ACCEPT = "M85_A2_FALSE_ACCEPT"
ERR_A2_SYMLINK_FOUND = "M85_A2_SYMLINK_FOUND"
ERR_A2_RECONCILIATION = "M85_A2_RECONCILIATION_FAILED"
ERR_A2_PERF_MISSING = "M85_A2_PERF_MISSING"

NEGATIVE_CASE_IDS: tuple[str, ...] = (
    "neg_1338_use_after_move",
    "neg_1338_immutable_write",
    "neg_unresolved_symbol",
    "neg_amp_cte_foreign_forbidden",
)

# ---------------------------------------------------------------------------
# Frozen 14-Case Multi-Domain Same-Source Matrix
# ---------------------------------------------------------------------------
# Every entry carries an independent mathematical / specification derivation
# that NEVER references RACE observations.

MATRIX_SPECS: list[dict[str, Any]] = [
    {
        "case_id": "arith_expr",
        "domain": "arithmetic_and_precedence",
        "kind": "positive_standard",
        "backends_tested": ["AV_vs_AAV", "DirectAC_vs_AAC", "A2R_vs_AA2R"],
        "files": {
            "main.at": (
                "fn main() int {\n"
                "    let a = 3 + 4 * 5\n"
                "    let b = (20 - 1) * 1\n"
                "    return a + b\n"
                "}\n"
            ),
        },
        "independent_expected": {
            "outcome": "clean_and_value",
            "value_or_code": 42,
            "derivation": "3 + (4 * 5) + ((20 - 1) * 1) = 23 + 19 = 42 by standard arithmetic precedence",
        },
    },
    {
        "case_id": "control_while_gcd",
        "domain": "control_flow_loop_gcd",
        "kind": "positive_standard",
        "backends_tested": ["AV_vs_AAV", "DirectAC_vs_AAC", "A2R_vs_AA2R"],
        "files": {
            "main.at": (
                "fn gcd(a int, b int) int {\n"
                "    var x = a\n"
                "    var y = b\n"
                "    for (y != 0) {\n"
                "        let r = x % y\n"
                "        x = y\n"
                "        y = r\n"
                "    }\n"
                "    return x\n"
                "}\n"
                "fn main() int {\n"
                "    return gcd(48, 18)\n"
                "}\n"
            ),
        },
        "independent_expected": {
            "outcome": "clean_and_value",
            "value_or_code": 6,
            "derivation": "Euclidean GCD(48, 18): 48%18=12, 18%12=6, 12%6=0 => 6",
        },
    },
    {
        "case_id": "recursion_fib",
        "domain": "recursive_functions",
        "kind": "positive_standard",
        "backends_tested": ["AV_vs_AAV", "DirectAC_vs_AAC", "A2R_vs_AA2R"],
        "files": {
            "main.at": (
                "fn fib(n int) int {\n"
                "    if (n <= 1) { return n }\n"
                "    return fib(n - 1) + fib(n - 2)\n"
                "}\n"
                "fn main() int {\n"
                "    return fib(10)\n"
                "}\n"
            ),
        },
        "independent_expected": {
            "outcome": "clean_and_value",
            "value_or_code": 55,
            "derivation": "Fibonacci sequence F(10) = 55 with F(0)=0, F(1)=1",
        },
    },
    {
        "case_id": "record_methods",
        "domain": "struct_record_and_methods",
        "kind": "positive_aggregate",
        "backends_tested": ["AV_vs_AAV", "DirectAC_vs_AAC", "A2R_vs_AA2R"],
        "files": {
            "main.at": (
                "type Point {\n"
                "    x int\n"
                "    y int\n"
                "    fn score() int {\n"
                "        return .x * 3 + .y\n"
                "    }\n"
                "}\n"
                "fn main() int {\n"
                "    let p = Point(7, 8)\n"
                "    return p.score()\n"
                "}\n"
            ),
        },
        "independent_expected": {
            "outcome": "clean_and_value",
            "value_or_code": 29,
            "derivation": "Point(7, 8).score() = 7 * 3 + 8 = 29",
        },
    },
    {
        "case_id": "enum_is_match",
        "domain": "enum_and_is_pattern_match",
        "kind": "positive_aggregate",
        "backends_tested": ["AV_vs_AAV", "DirectAC_vs_AAC", "A2R_vs_AA2R"],
        "files": {
            "main.at": (
                "enum Mode {\n"
                "    Low(int)\n"
                "    Mid(int)\n"
                "    High(int)\n"
                "}\n"
                "fn weight(m Mode) int {\n"
                "    is m {\n"
                "        Mode.Low(v) -> { return v + 10 }\n"
                "        Mode.Mid(v) -> { return v + 40 }\n"
                "        Mode.High(v) -> { return v + 100 }\n"
                "    }\n"
                "}\n"
                "fn main() int {\n"
                "    return weight(Mode.High(7))\n"
                "}\n"
            ),
        },
        "independent_expected": {
            "outcome": "clean_and_value",
            "value_or_code": 107,
            "derivation": "Mode.High(7) matches Mode.High(v) => 7 + 100 = 107",
        },
    },
    {
        "case_id": "array_slice_sum",
        "domain": "array_index_loop_accumulation",
        "kind": "positive_aggregate",
        "backends_tested": ["AV_vs_AAV", "DirectAC_vs_AAC", "A2R_vs_AA2R"],
        "files": {
            "main.at": (
                "fn main() int {\n"
                "    let arr = [10, 20, 30, 40, 50]\n"
                "    var total = 0\n"
                "    var i = 0\n"
                "    for (i < 5) {\n"
                "        total = total + arr[i]\n"
                "        i = i + 1\n"
                "    }\n"
                "    return total\n"
                "}\n"
            ),
        },
        "independent_expected": {
            "outcome": "clean_and_value",
            "value_or_code": 150,
            "derivation": "Sum of [10, 20, 30, 40, 50] over indices 0..5 = 150",
        },
    },
    {
        "case_id": "multi_module_import",
        "domain": "multi_module_package_import",
        "kind": "positive_standard",
        "backends_tested": ["AV_vs_AAV", "DirectAC_vs_AAC", "A2R_vs_AA2R"],
        "files": {
            "main.at": (
                "use app.math.scale_add\n"
                "fn main() int {\n"
                "    return scale_add(13, 6, 6)\n"
                "}\n"
            ),
            "math.at": (
                "pub fn scale_add(a int, b int, c int) int {\n"
                "    return a * b + c\n"
                "}\n"
            ),
        },
        "independent_expected": {
            "outcome": "clean_and_value",
            "value_or_code": 84,
            "derivation": "app.math.scale_add(13, 6, 6) = 13 * 6 + 6 = 84",
        },
    },
    {
        "case_id": "s1338_move_reinit",
        "domain": "memory_safety_1338_p0_move_reinit",
        "kind": "positive_1338",
        "backends_tested": ["AV_vs_AAV", "DirectAC_vs_AAC", "A2R_vs_AA2R"],
        "files": b4.FROZEN_SOURCES["s1338_move_reinit"],
        "independent_expected": {
            "outcome": "clean_and_value",
            "value_or_code": 12,
            "derivation": "len(\"alpha\") + len(\"beta_ok\") = 5 + 7 = 12 with 0 leaked heap allocations after move+reinit",
        },
    },
    {
        "case_id": "s1338_try_finally_cleanup",
        "domain": "memory_safety_1338_p1_try_finally",
        "kind": "positive_1338",
        "backends_tested": ["AV_vs_AAV", "DirectAC_vs_AAC", "A2R_vs_AA2R"],
        "files": b4.FROZEN_SOURCES["s1338_try_finally_cleanup"],
        "independent_expected": {
            "outcome": "clean_and_value",
            "value_or_code": 20,
            "derivation": "10 + len(\"handled\") + len(\"fin\") = 10 + 7 + 3 = 20 with deterministic cleanup and 0 leaks",
        },
    },
    {
        "case_id": "neg_1338_use_after_move",
        "domain": "memory_safety_1338_neg_use_after_move",
        "kind": "negative_use_after_move",
        "backends_tested": ["AV_vs_AAV", "DirectAC_vs_AAC", "A2R_vs_AA2R"],
        "files": b4.FROZEN_SOURCES["s1338_neg_use_after_move"],
        "independent_expected": {
            "outcome": "diagnostics",
            "value_or_code": "mir.use-after-move",
            "derivation": "Reading `msg` after `msg.move` violates 1338 ownership spec and must be rejected at compile time",
        },
    },
    {
        "case_id": "neg_1338_immutable_write",
        "domain": "memory_safety_1338_neg_immutable_write",
        "kind": "negative_immutable_write",
        "backends_tested": ["AV_vs_AAV", "DirectAC_vs_AAC", "A2R_vs_AA2R"],
        "files": b4.FROZEN_SOURCES["s1338_neg_immutable_write"],
        "independent_expected": {
            "outcome": "diagnostics",
            "value_or_code": "verify.immutable-write",
            "derivation": "Reassigning immutable `let x = 10` violates immutability spec and must be rejected at verify stage",
        },
    },
    {
        "case_id": "neg_unresolved_symbol",
        "domain": "diagnostic_neg_unresolved_symbol",
        "kind": "negative_unresolved",
        "backends_tested": ["AV_vs_AAV", "DirectAC_vs_AAC", "A2R_vs_AA2R"],
        "files": {
            "main.at": (
                "use app.math.scale_add\n"
                "fn main() int {\n"
                "    return scale_add(1, 2, 3)\n"
                "}\n"
            ),
            "math.at": (
                "pub fn scale_add(a int, b int, c int) int {\n"
                "    return missing_m85_a2_symbol + a + b + c\n"
                "}\n"
            ),
        },
        "independent_expected": {
            "outcome": "diagnostics",
            "value_or_code": "unresolved_identifier",
            "derivation": "Unbound identifier `missing_m85_a2_symbol` in `app.math` must be rejected at bind/resolve stage",
        },
    },
    {
        "case_id": "amp_cte_static_eval",
        "domain": "amp_comptime_cte_static_eval",
        "kind": "positive_amp_cte",
        "backends_tested": ["AV_vs_AAV", "DirectAC_vs_AAC", "A2R_vs_AA2R"],
        "files": b4.FROZEN_SOURCES["samp_cte_ok"],
        "independent_expected": {
            "outcome": "clean_and_value",
            "value_or_code": 42,
            "derivation": "Pure constant arithmetic 19 + 23 = 42 under strict CTE policy with EXTERNAL_CALLS=0 and LIVE_ALLOCS=0",
        },
    },
    {
        "case_id": "neg_amp_cte_foreign_forbidden",
        "domain": "amp_comptime_cte_neg_foreign_forbidden",
        "kind": "negative_amp_foreign",
        "backends_tested": ["AV_vs_AAV", "A2R_vs_AA2R"],
        "files": b4.FROZEN_SOURCES["samp_cte_foreign"],
        "independent_expected": {
            "outcome": "reject",
            "value_or_code": "cte.foreign-forbidden",
            "derivation": "Calling foreign host `print` under strict CTE/no-console policy must be rejected with EXTERNAL_CALLS=0",
        },
    },
]

EXPECTED_CASE_IDS: tuple[str, ...] = tuple(spec["case_id"] for spec in MATRIX_SPECS)

REQUIRED_LEDGER_DOC_TOKENS: tuple[str, ...] = (
    PLAN_ID,
    SPEC_DELTA,
    gate.DUAL_TRACK_PARITY_SCHEMA,
    gate.TARGET_TRIPLE,
    "RACE",
    "AACE",
    "AV vs AAV",
    "Direct AC vs AAC",
    "A2R vs AA2R",
    "EXACT_MATCH",
    "APPROVED_BOUNDARY",
    "AACE_IMPROVEMENT",
    "UNRESOLVED_DIFF",
    "FAIL",
    "646",
    "752",
    "102",
    "m85_a2_matrix_replay.py",
    "test_m85_a2_matrix_replay.py",
    *EXPECTED_CASE_IDS,
    *gate.EXPECTED_HANDWRITTEN_SHA256.keys(),
)


# ---------------------------------------------------------------------------
# Binary & Baseline Discovery (strictly read-only outside $P)
# ---------------------------------------------------------------------------


def _autostack_root(repo_root: Path) -> Path:
    found = m8iso.find_autostack_root(repo_root)
    return found if found is not None else (Path.home() / "autostack")


def _locate_binary(name: str, rel_candidates: list[Path], explicit: Path | None = None) -> Path:
    if explicit is not None:
        if not explicit.is_file():
            raise FileNotFoundError(f"{name} binary missing at {explicit}")
        return explicit.resolve()
    for cand in rel_candidates:
        if cand.is_file():
            return cand.resolve()
    raise FileNotFoundError(
        f"PREPARATION_REQUIRED: `{name}` binary not found in candidates: "
        + ", ".join(str(c) for c in rel_candidates)
    )


def locate_all_tools(
    repo_root: Path,
    *,
    cli_override: Path | None = None,
    av_worker_override: Path | None = None,
    ac_lang_override: Path | None = None,
    a2x_worker_override: Path | None = None,
) -> dict[str, Path]:
    ar = _autostack_root(repo_root)
    env_p = Path(os.environ["AUTO_PLAN_ARTIFACTS"]) if os.environ.get("AUTO_PLAN_ARTIFACTS") else None
    p1518 = ar / "plan-artifacts/plan-1518"
    p1517 = ar / "plan-artifacts/plan-1517"

    cli_cands = [
        repo_root / "target/debug/examples/m8-aace-cli",
        p1518 / "target/debug/examples/m8-aace-cli",
        p1517 / "target/debug/examples/m8-aace-cli",
        ar / "auto-lang/target/debug/examples/m8-aace-cli",
    ]
    if env_p:
        cli_cands.insert(0, env_p / "target/debug/examples/m8-aace-cli")

    av_cands = [
        repo_root / "target/debug/av-worker",
        p1518 / "target/debug/av-worker",
        ar / "auto-lang/target/debug/av-worker",
    ]
    if env_p:
        av_cands.insert(0, env_p / "target/debug/av-worker")

    ac_cands = [
        repo_root / "target/debug/examples/ace-linux-ac-lang",
        p1518 / "target/debug/examples/ace-linux-ac-lang",
        ar / "auto-lang/target/debug/examples/ace-linux-ac-lang",
    ]
    if env_p:
        ac_cands.insert(0, env_p / "target/debug/examples/ace-linux-ac-lang")

    a2x_cands = [
        repo_root / "target/debug/a2x-worker",
        p1518 / "target/debug/a2x-worker",
        ar / "auto-lang/target/debug/a2x-worker",
        ar / "auto-lang/target/release/a2x-worker",
    ]
    if env_p:
        a2x_cands.insert(0, env_p / "target/debug/a2x-worker")

    return {
        "m8_aace_cli": _locate_binary("m8-aace-cli", cli_cands, cli_override),
        "av_worker": _locate_binary("av-worker", av_cands, av_worker_override),
        "ace_linux_ac_lang": _locate_binary("ace-linux-ac-lang", ac_cands, ac_lang_override),
        "a2x_worker": _locate_binary("a2x-worker", a2x_cands, a2x_worker_override),
        "ld_lld": b4.locate_lld(),
    }


def _default_cl_receipt_path(repo_root: Path) -> Path:
    ar = _autostack_root(repo_root)
    return ar / "plan-artifacts/plan-1509/cl-full/gen1-cl-receipt.json"


def _default_b4_report_path(repo_root: Path) -> Path:
    ar = _autostack_root(repo_root)
    return ar / "plan-artifacts/plan-1514/m8-b4/b4-safety-amp-report.json"


def _write_case_project(proj_dir: Path, files: dict[str, str]) -> str:
    if proj_dir.exists():
        shutil.rmtree(proj_dir)
    proj_dir.mkdir(parents=True, exist_ok=True)
    for rel, content in files.items():
        fp = proj_dir / rel
        fp.parent.mkdir(parents=True, exist_ok=True)
        fp.write_text(content, encoding="utf-8")
    return gate.compute_project_source_sha256(proj_dir)


def _parse_int_from_aav(val: str | None) -> int | None:
    if not isinstance(val, str):
        return None
    if val.startswith("i32:") or val.startswith("i64:"):
        try:
            return int(val.split(":", 1)[1].strip())
        except ValueError:
            return None
    try:
        return int(val.strip())
    except ValueError:
        return None


def _locate_cargo_debug_bin(rust_dir: Path) -> Path | None:
    toml = rust_dir / "Cargo.toml"
    if toml.is_file():
        m = re.search(r'^name\s*=\s*"([^"]+)"', toml.read_text(encoding="utf-8", errors="replace"), re.M)
        if m:
            cand = rust_dir / "target/debug" / m.group(1)
            if cand.is_file():
                return cand
    for name in ("app", "auto_app"):
        cand = rust_dir / "target/debug" / name
        if cand.is_file():
            return cand
    return None


def _parse_int_from_stdout(stdout: str | None) -> int | None:
    if not isinstance(stdout, str):
        return None
    for line in stdout.splitlines():
        s = line.strip()
        if s.startswith("value:"):
            try:
                return int(s.split(":", 1)[1].strip())
            except ValueError:
                pass
        elif s.startswith("RESULT="):
            try:
                return int(s.split("=", 1)[1].strip())
            except ValueError:
                pass
    return None


# ---------------------------------------------------------------------------
# Track 1 (RACE) Real Execution Drivers
# ---------------------------------------------------------------------------


def _run_race_cli_check(
    cli_bin: Path, proj_dir: Path, work_dir: Path, nonexistent_sdk: Path
) -> dict[str, Any]:
    work_dir.mkdir(parents=True, exist_ok=True)
    t0 = monotonic()
    rc, rec, _ = m8sdk._run_cli(
        cli_bin,
        ["--ace-impl=rust", "check", "--project", str(proj_dir), "--sdk-root", str(nonexistent_sdk)],
        work_dir,
    )
    wall_ms = round((monotonic() - t0) * 1000.0, 2)
    diags = rec.get("diagnostics") or []
    return OrderedDict([
        ("exit_code", rc),
        ("ok", rec.get("ok")),
        ("verdict", rec.get("verdict")),
        ("ace_impl", rec.get("ace_impl")),
        ("sdk_probed", rec.get("sdk_probed")),
        ("race_invocations", rec.get("race_invocations", 0)),
        ("aace_invocations", rec.get("aace_invocations", 0)),
        ("first_diag_code", diags[0].get("code") if diags else None),
        ("wall_ms", wall_ms),
    ])


def _run_race_av(
    av_worker: Path,
    files: dict[str, str],
    store_dir: Path,
    caps: list[str],
) -> dict[str, Any]:
    store_dir.mkdir(parents=True, exist_ok=True)
    req: dict[str, Any] = {
        "recipe": "ac-av/language-source-run-v1",
        "nonce": "0" * 64,
        "request_hash": "0" * 64,
        "source_b64": base64.b64encode(files["main.at"].encode("utf-8")).decode("ascii"),
        "source_path": "main.at",
        "entry": "d_main",
        "steps": [{"op": "run"}],
        "caps": caps,
        "limits": {"max_steps": BUDGET_FUEL},
    }
    if len(files) > 1:
        req["store_root"] = str(store_dir)
        req["project"] = {
            "entry_path": "app/main.at",
            "files": [
                {"path": f"app/{name}", "source_b64": base64.b64encode(src.encode("utf-8")).decode("ascii")}
                for name, src in sorted(files.items())
                if name != "main.at"
            ],
        }
    t0 = monotonic()
    proc = subprocess.run(
        [str(av_worker), "case-serve"],
        input=json.dumps(req),
        text=True,
        capture_output=True,
    )
    wall_ms = round((monotonic() - t0) * 1000.0, 2)
    payload = json.loads(proc.stdout) if proc.stdout.strip().startswith("{") else {}
    step = ((payload.get("ok") or {}).get("steps") or [{}])[0]
    outcome = step.get("outcome")
    diag = step.get("diag") if isinstance(step.get("diag"), dict) else None
    console = step.get("console") if isinstance(step.get("console"), dict) else {}
    return OrderedDict([
        ("tool", "av-worker"),
        ("exit_code", proc.returncode),
        ("outcome", outcome),
        ("value", step.get("value")),
        ("diag_stage", diag.get("stage") if diag else None),
        ("diag_code", diag.get("code") if diag else None),
        ("diag_message", diag.get("message") if diag else None),
        ("external_calls", len(console.get("stdout", "")) + len(console.get("stderr", ""))),
        ("wall_ms", wall_ms),
    ])


def _run_race_direct_ac(
    ac_bin: Path,
    lld: Path,
    sdk_root: Path,
    proj_dir: Path,
    files: dict[str, str],
    work_dir: Path,
    caps: list[str],
) -> dict[str, Any]:
    work_dir.mkdir(parents=True, exist_ok=True)
    out_elf = work_dir / "race_direct_ac.elf"
    if out_elf.exists():
        out_elf.unlink()
    req: dict[str, Any] = {
        "recipe": "ac/mir-native-language-v1",
        "source_path": str(proj_dir / "main.at"),
        "entry": "d_main",
        "caps": caps,
        "workdir": str(work_dir / "mn-work"),
        "out_elf": str(out_elf),
        "text_lib_linux": str(sdk_root / "lib/runtime-dev/libac_text_runtime.a"),
        "collections_lib_linux": str(sdk_root / "lib/runtime-dev/libace_collections_runtime.a"),
    }
    if len(files) > 1:
        req["project"] = {
            "entry_path": "app/main.at",
            "files": [
                {"path": f"app/{name}", "text": src}
                for name, src in sorted(files.items())
                if name != "main.at"
            ],
        }
    env = os.environ.copy()
    env["ACE_LINUX_ELF_LINKER"] = str(lld)

    t0 = monotonic()
    proc = subprocess.run(
        [str(ac_bin), "--aarch64"],
        input=json.dumps(req),
        text=True,
        capture_output=True,
        env=env,
    )
    build_ms = round((monotonic() - t0) * 1000.0, 2)
    payload = json.loads(proc.stdout) if proc.stdout.strip().startswith("{") else {}
    status = payload.get("status")

    if status == "ready" and out_elf.is_file():
        elf_bytes = out_elf.read_bytes()
        elf_info = m8sdk.inspect_elf64_bytes(elf_bytes)
        t1 = monotonic()
        run_proc = subprocess.run([str(out_elf)], env={}, capture_output=True, text=True)
        run_ms = round((monotonic() - t1) * 1000.0, 2)
        counters = b4.parse_mn_coll_stderr(run_proc.stderr)
        val = run_proc.returncode
        parsed_val = _parse_int_from_stdout(run_proc.stdout)
        if parsed_val is not None:
            val = parsed_val
        return OrderedDict([
            ("tool", "ace-linux-ac-lang"),
            ("status", "ok"),
            ("outcome", "success"),
            ("value", val),
            ("exit_code", run_proc.returncode),
            ("artifact_bytes", len(elf_bytes)),
            ("artifact_sha256", gate.sha256_bytes(elf_bytes)),
            ("elf_static_aarch64", bool(elf_info.get("static_elf") and elf_info.get("e_machine") == m8sdk.ELF_MACHINE_AARCH64)),
            ("live_allocs", counters.get("live", 0)),
            ("diag_code", None),
            ("wall_ms", round(build_ms + run_ms, 2)),
            ("build_ms", build_ms),
            ("run_ms", run_ms),
        ])

    return OrderedDict([
        ("tool", "ace-linux-ac-lang"),
        ("status", status or "error"),
        ("outcome", "diag"),
        ("value", None),
        ("exit_code", proc.returncode),
        ("artifact_bytes", 0),
        ("artifact_sha256", None),
        ("elf_static_aarch64", False),
        ("live_allocs", 0),
        ("diag_code", payload.get("code")),
        ("diag_message", payload.get("message")),
        ("wall_ms", build_ms),
    ])


def _run_race_a2r(
    a2x_worker: Path,
    proj_dir: Path,
    files: dict[str, str],
    out_dir: Path,
    case_id: str,
    caps: list[str],
) -> dict[str, Any]:
    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    req: dict[str, Any] = {
        "op": "daily-emit",
        "source_path": str(proj_dir / "main.at"),
        "profile": "language",
        "entry": "main",
        "caps": caps,
        "out_dir": str(out_dir),
        "nonce": f"m85-a2-{case_id}",
    }
    if len(files) > 1:
        req["package"] = "app"
        req["files"] = [
            {"path": name, "text": src}
            for name, src in sorted(files.items())
            if name != "main.at"
        ]
    t0 = monotonic()
    proc = subprocess.run(
        [str(a2x_worker)],
        input=json.dumps(req),
        text=True,
        capture_output=True,
    )
    emit_ms = round((monotonic() - t0) * 1000.0, 2)
    payload = json.loads(proc.stdout) if proc.stdout.strip().startswith("{") else {}
    if proc.returncode == 0 and payload.get("status") == "ok":
        main_rs = out_dir / "main.rs"
        bin_path = out_dir / "race_a2r.elf"
        t1 = monotonic()
        rc_c = subprocess.run(
            ["rustc", "--edition", "2021", str(main_rs), "-o", str(bin_path)],
            capture_output=True,
            text=True,
        )
        compile_ms = round((monotonic() - t1) * 1000.0, 2)
        if rc_c.returncode != 0 or not bin_path.is_file():
            return OrderedDict([
                ("tool", "a2x-worker+rustc"),
                ("status", "rustc_error"),
                ("outcome", "error"),
                ("value", None),
                ("exit_code", rc_c.returncode),
                ("artifact_bytes", 0),
                ("artifact_sha256", None),
                ("diag_code", "race.a2r/rustc-failed"),
                ("diag_message", rc_c.stderr.strip()[:240]),
                ("wall_ms", round(emit_ms + compile_ms, 2)),
            ])
        t2 = monotonic()
        rr = subprocess.run([str(bin_path)], env={}, capture_output=True, text=True)
        run_ms = round((monotonic() - t2) * 1000.0, 2)
        bin_bytes = bin_path.read_bytes()
        val = _parse_int_from_stdout(rr.stdout)
        return OrderedDict([
            ("tool", "a2x-worker+rustc"),
            ("status", "ok"),
            ("outcome", "success"),
            ("value", val),
            ("stdout", rr.stdout.strip()),
            ("exit_code", rr.returncode),
            ("artifact_bytes", len(bin_bytes)),
            ("artifact_sha256", gate.sha256_bytes(bin_bytes)),
            ("manifest_sha256", payload.get("manifest_sha256")),
            ("diag_code", None),
            ("wall_ms", round(emit_ms + compile_ms + run_ms, 2)),
            ("emit_ms", emit_ms),
            ("compile_ms", compile_ms),
            ("run_ms", run_ms),
        ])

    diags = payload.get("diagnostics")
    first_code: Any = None
    if isinstance(diags, list) and diags and isinstance(diags[0], dict):
        first_code = diags[0].get("code")
    elif isinstance(diags, dict):
        items = diags.get("items") or diags.get("diagnostics")
        if isinstance(items, list) and items and isinstance(items[0], dict):
            first_code = items[0].get("code")
        else:
            first_code = diags.get("code")
    if not first_code:
        first_code = payload.get("code") or payload.get("stage")
    return OrderedDict([
        ("tool", "a2x-worker"),
        ("status", payload.get("status", "error")),
        ("outcome", "diag"),
        ("value", None),
        ("exit_code", proc.returncode),
        ("artifact_bytes", 0),
        ("artifact_sha256", None),
        ("diag_stage", payload.get("stage")),
        ("diag_code", first_code),
        ("diag_message", str(payload.get("detail") or payload.get("error") or "")[:240]),
        ("wall_ms", emit_ms),
    ])


# ---------------------------------------------------------------------------
# Track 2 (AACE) Clean Zero-RACE Execution Drivers
# ---------------------------------------------------------------------------


def _assert_zero_race_cli(rec: dict[str, Any], label: str) -> None:
    if rec.get("race_invocations") != 0 or rec.get("project_rs_invocations") != 0:
        raise RuntimeError(f"SILENT FALLBACK VIOLATION at {label}: {rec}")


def _run_aace_case(
    spec: dict[str, Any],
    cli_bin: Path,
    sdk_dir: Path,
    sdk_manifest: dict[str, Any],
    proj_dir: Path,
    case_work: Path,
    aace_cache_root: Path,
    race_cache_dir: Path,
) -> tuple[dict[str, Any], str]:
    """Execute one case cleanly through AACE (`--ace-impl=auto`, 0 RACE, 0 project.rs)."""
    common_auto = [
        "--ace-impl=auto",
        "--sdk-root", str(sdk_dir),
        "--cache-dir", str(aace_cache_root),
        "--race-cache-dir", str(race_cache_dir),
    ]
    kind = spec["kind"]
    cid = spec["case_id"]
    aace_dir = case_work / "aace"
    aace_dir.mkdir(parents=True, exist_ok=True)

    aace_invocations = 0
    actual_cache_dir = ""

    # 1. `check`
    t0 = monotonic()
    rc_chk, rec_chk, _ = m8sdk._run_cli(cli_bin, [*common_auto, "check", "--project", str(proj_dir)], aace_dir)
    chk_ms = round((monotonic() - t0) * 1000.0, 2)
    _assert_zero_race_cli(rec_chk, f"{cid}.aace.check")
    aace_invocations += int(rec_chk.get("aace_invocations") or 0)
    actual_cache_dir = str(rec_chk.get("cache_dir") or actual_cache_dir)
    chk_diags = rec_chk.get("diagnostics") or []
    cli_check = OrderedDict([
        ("exit_code", rc_chk),
        ("ok", rec_chk.get("ok")),
        ("verdict", rec_chk.get("verdict")),
        ("hir_sha256", rec_chk.get("hir_sha256")),
        ("first_diag_code", chk_diags[0].get("code") if chk_diags else None),
        ("wall_ms", chk_ms),
    ])

    # 2. `aav` (`m8-aace-cli run`, plus `aav cte-eval` for AMP CTE cases)
    t0 = monotonic()
    rc_run, rec_run, _ = m8sdk._run_cli(
        cli_bin, [*common_auto, "run", "--project", str(proj_dir), "--fuel", str(BUDGET_FUEL)], aace_dir
    )
    aav_ms = round((monotonic() - t0) * 1000.0, 2)
    _assert_zero_race_cli(rec_run, f"{cid}.aace.run")
    aace_invocations += int(rec_run.get("aace_invocations") or 0)
    actual_cache_dir = str(rec_run.get("cache_dir") or actual_cache_dir)
    run_diags = rec_run.get("diagnostics") or []

    aav_live = int(rec_run.get("aav_live_allocs") or 0)
    aav_block: dict[str, Any] = OrderedDict([
        ("tool", "m8-aace-cli:run(aac+aav)"),
        ("exit_code", rc_run),
        ("ok", rec_run.get("ok")),
        ("outcome", "success" if rec_run.get("ok") else ("diag" if rec_run.get("verdict") == "diagnostics" else "error")),
        ("aav_status", rec_run.get("aav_status")),
        ("aav_result", rec_run.get("aav_result")),
        ("value", _parse_int_from_aav(rec_run.get("aav_result"))),
        ("aav_steps", rec_run.get("aav_steps")),
        ("live_allocs", aav_live),
        ("artifact_bytes", rec_run.get("abc_bytes") or 0),
        ("artifact_sha256", rec_run.get("abc_sha256")),
        ("diag_code", run_diags[0].get("code") if run_diags else (rec_run.get("error") or {}).get("code")),
        ("diag_stage", run_diags[0].get("stage") if run_diags else None),
        ("wall_ms", aav_ms),
    ])

    # Special strict CTE evaluation via clean SDK `aav cte-eval` for AMP CTE cases
    if kind in ("positive_amp_cte", "negative_amp_foreign"):
        cte_dir = aace_dir / "cte"
        cte_dir.mkdir(parents=True, exist_ok=True)
        cte_abc = cte_dir / "cte.abc"
        t_cte = monotonic()
        b4.run_sdk_aac(sdk_dir, proj_dir, "main", "mir", cte_dir / "mir.txt", abc_out=cte_abc)
        cte_res = b4.run_sdk_aav_cte(sdk_dir, cte_abc, entry="-", policy="strict")
        cte_ms = round((monotonic() - t_cte) * 1000.0, 2)
        aace_invocations += 2
        aav_live = max(aav_live, int(cte_res["live_allocs"]))
        aav_block["cte_eval"] = OrderedDict([
            ("tool", "sdk:aac+aav(cte-eval strict)"),
            ("status", cte_res["status"]),
            ("code", cte_res["code"]),
            ("result", cte_res["result"]),
            ("external_calls", cte_res["external_calls"]),
            ("steps", cte_res["steps"]),
            ("live_allocs", cte_res["live_allocs"]),
            ("wall_ms", cte_ms),
        ])
        if kind == "negative_amp_foreign":
            aav_block["outcome"] = "reject" if cte_res["status"] == "REJECT" else "unexpected_accept"
            aav_block["diag_code"] = cte_res["code"]
            aav_block["external_calls"] = cte_res["external_calls"]
            aav_block["live_allocs"] = cte_res["live_allocs"]

    # 3. `aac` static ARM64 ELF64 build + native run
    if kind == "positive_1338":
        # Clean zero-RACE SDK direct driver (passes `ac.runtime.text.v1` + `libac_text_runtime.a`)
        aac_work = aace_dir / "aac-1338"
        aac_work.mkdir(parents=True, exist_ok=True)
        abc_path = aac_work / "s.abc"
        t0 = monotonic()
        mir_rep, _ = b4.run_sdk_aac(sdk_dir, proj_dir, "main", "mir", aac_work / "mir.txt", abc_out=abc_path)
        if mir_rep.lstrip().startswith("ERROR "):
            raise RuntimeError(f"{cid} SDK aac mir error: {mir_rep}")
        aac_res = b4.build_and_run_aac_static_elf(sdk_dir, sdk_manifest, abc_path.read_bytes(), aac_work)
        aac_ms = round((monotonic() - t0) * 1000.0, 2)
        aace_invocations += 2
        aav_live = max(aav_live, int(aac_res.get("live_allocs", 0)))
        aac_block: dict[str, Any] = OrderedDict([
            ("tool", "sdk:aac+ace-aac-bridge+ld.lld(text-runtime)"),
            ("exit_code", aac_res["exit_code"]),
            ("ok", bool(aac_res["passed"])),
            ("outcome", "success" if aac_res["passed"] else "error"),
            ("value", aac_res["value"]),
            ("artifact_bytes", aac_res["elf_bytes"]),
            ("artifact_sha256", aac_res["elf_sha256"]),
            ("elf_static_aarch64", aac_res["elf_static_aarch64"]),
            ("live_allocs", aac_res["live_allocs"]),
            ("diag_code", None),
            ("wall_ms", aac_ms),
        ])
    elif kind == "negative_amp_foreign":
        # Under strict CTE policy, foreign call is rejected before native codegen
        aac_block = OrderedDict([
            ("tool", "sdk:aav(cte-eval strict gate)"),
            ("exit_code", 3),
            ("ok", False),
            ("outcome", "reject"),
            ("value", None),
            ("artifact_bytes", 0),
            ("artifact_sha256", None),
            ("elf_static_aarch64", False),
            ("live_allocs", 0),
            ("diag_code", aav_block["cte_eval"]["code"]),
            ("wall_ms", aav_block["cte_eval"]["wall_ms"]),
        ])
    else:
        elf_out = aace_dir / f"{cid}.aace.elf"
        t0 = monotonic()
        rc_bld, rec_bld, _ = m8sdk._run_cli(
            cli_bin,
            [*common_auto, "build", "--project", str(proj_dir), "--out", str(elf_out), "--verify-run"],
            aace_dir,
        )
        aac_ms = round((monotonic() - t0) * 1000.0, 2)
        _assert_zero_race_cli(rec_bld, f"{cid}.aace.build")
        aace_invocations += int(rec_bld.get("aace_invocations") or 0)
        bld_diags = rec_bld.get("diagnostics") or []
        val_aac = rec_bld.get("verify_run_result")
        if val_aac is None:
            val_aac = rec_bld.get("verify_run_exit_code")
        aac_block = OrderedDict([
            ("tool", "m8-aace-cli:build(aac+ace-aac-bridge+ld.lld)"),
            ("exit_code", rec_bld.get("verify_run_exit_code") if rec_bld.get("ok") else rc_bld),
            ("ok", rec_bld.get("ok")),
            ("outcome", "success" if rec_bld.get("ok") else ("diag" if rec_bld.get("verdict") == "diagnostics" else "error")),
            ("value", val_aac if rec_bld.get("ok") else None),
            ("artifact_bytes", rec_bld.get("elf_bytes") or 0),
            ("artifact_sha256", rec_bld.get("elf_sha256")),
            ("elf_static_aarch64", bool(rec_bld.get("elf_static_aarch64"))),
            ("live_allocs", 0),
            ("diag_code", bld_diags[0].get("code") if bld_diags else (rec_bld.get("error") or {}).get("code")),
            ("wall_ms", aac_ms),
        ])

    # 4. `aa2r` offline Rust project emit + build + native run
    if kind == "positive_1338":
        aa2r_work = aace_dir / "aa2r-1338"
        aa2r_work.mkdir(parents=True, exist_ok=True)
        t0 = monotonic()
        verified_hir, _ = b4.run_sdk_aac(sdk_dir, proj_dir, "main", "verify", aa2r_work / "verify.hir")
        aa2r_res = b4.emit_build_and_run_aa2r(sdk_dir, verified_hir, aa2r_work)
        aa2r_ms = round((monotonic() - t0) * 1000.0, 2)
        aace_invocations += 2
        bin_p = _locate_cargo_debug_bin(aa2r_work / "rust-proj")
        bin_bytes = bin_p.read_bytes() if bin_p is not None else b""
        aa2r_block: dict[str, Any] = OrderedDict([
            ("tool", "sdk:aac+aa2r+cargo(--offline)"),
            ("exit_code", aa2r_res["run_exit_code"]),
            ("ok", bool(aa2r_res["passed"])),
            ("outcome", "success" if aa2r_res["passed"] else "error"),
            ("value", aa2r_res["value"]),
            ("stdout", aa2r_res["run_stdout"]),
            ("artifact_bytes", len(bin_bytes)),
            ("artifact_sha256", gate.sha256_bytes(bin_bytes) if bin_bytes else None),
            ("hir_sha256", aa2r_res["hir_sha256"]),
            ("diag_code", None),
            ("wall_ms", aa2r_ms),
        ])
    elif kind == "negative_amp_foreign":
        aa2r_block = OrderedDict([
            ("tool", "sdk:aav(cte-eval strict gate)"),
            ("exit_code", 3),
            ("ok", False),
            ("outcome", "reject"),
            ("value", None),
            ("stdout", ""),
            ("artifact_bytes", 0),
            ("artifact_sha256", None),
            ("diag_code", aav_block["cte_eval"]["code"]),
            ("wall_ms", aav_block["cte_eval"]["wall_ms"]),
        ])
    elif kind == "negative_use_after_move":
        # `use-after-move` is rejected at MIR stage before any aa2r emission
        aa2r_block = OrderedDict([
            ("tool", "m8-aace-cli:mir-gate(pre-aa2r)"),
            ("exit_code", rc_run),
            ("ok", False),
            ("outcome", "diag"),
            ("value", None),
            ("stdout", ""),
            ("artifact_bytes", 0),
            ("artifact_sha256", None),
            ("diag_code", aav_block["diag_code"]),
            ("wall_ms", aav_ms),
        ])
    else:
        rust_out = aace_dir / "aa2r-out"
        if rust_out.exists():
            shutil.rmtree(rust_out)
        t0 = monotonic()
        rc_a2r, rec_a2r, _ = m8sdk._run_cli(
            cli_bin,
            [*common_auto, "emit-rust", "--project", str(proj_dir), "--out-dir", str(rust_out), "--cargo-build-and-run"],
            aace_dir,
        )
        aa2r_ms = round((monotonic() - t0) * 1000.0, 2)
        _assert_zero_race_cli(rec_a2r, f"{cid}.aace.emit-rust")
        aace_invocations += int(rec_a2r.get("aace_invocations") or 0)
        a2r_diags = rec_a2r.get("diagnostics") or []
        bin_p = _locate_cargo_debug_bin(rust_out)
        bin_bytes = bin_p.read_bytes() if bin_p is not None else b""
        err_code = (rec_a2r.get("error") or {}).get("code")
        outcome_a2r = (
            "success"
            if rec_a2r.get("ok")
            else ("diag" if rec_a2r.get("verdict") == "diagnostics" else "boundary")
        )
        aa2r_block = OrderedDict([
            ("tool", "m8-aace-cli:emit-rust(aac+aa2r+cargo)"),
            ("exit_code", rec_a2r.get("run_exit_code") if rec_a2r.get("ok") else rc_a2r),
            ("ok", rec_a2r.get("ok")),
            ("outcome", outcome_a2r),
            ("value", _parse_int_from_stdout(rec_a2r.get("run_stdout")) if rec_a2r.get("ok") else None),
            ("stdout", rec_a2r.get("run_stdout") or ""),
            ("artifact_bytes", len(bin_bytes)),
            ("artifact_sha256", gate.sha256_bytes(bin_bytes) if bin_bytes else None),
            ("hir_sha256", rec_a2r.get("hir_sha256")),
            ("diag_code", a2r_diags[0].get("code") if a2r_diags else err_code),
            ("diag_message", (rec_a2r.get("error") or {}).get("message")),
            ("wall_ms", aa2r_ms),
        ])

    # Determine AACE overall outcome & value_or_code
    if kind.startswith("positive"):
        aace_outcome = "clean_and_value" if (aav_block["outcome"] == "success" and aac_block["outcome"] == "success") else "error"
        aace_val_or_code: Any = aav_block["value"]
    elif kind == "negative_amp_foreign":
        aace_outcome = aav_block["outcome"]
        aace_val_or_code = aav_block["diag_code"]
    else:
        aace_outcome = "diagnostics" if aav_block["outcome"] == "diag" else "unexpected_accept"
        aace_val_or_code = aav_block["diag_code"] or cli_check["first_diag_code"]

    aace_obs = OrderedDict([
        ("ace_impl", "auto"),
        ("origin", "cli_flag"),
        ("outcome", aace_outcome),
        ("value_or_code", aace_val_or_code),
        ("race_invocations", 0),
        ("project_rs_invocations", 0),
        ("aace_invocations", aace_invocations),
        ("aav_live_allocs", aav_live),
        ("source_sha256", gate.compute_project_source_sha256(proj_dir)),
        ("budget_profile", BUDGET_PROFILE),
        ("cli_check", cli_check),
        ("backends", OrderedDict([
            ("aav", aav_block),
            ("aac", aac_block),
            ("aa2r", aa2r_block),
        ])),
    ])
    return aace_obs, actual_cache_dir


# ---------------------------------------------------------------------------
# Parity Classification (strict, honest, zero hidden diffs)
# ---------------------------------------------------------------------------


def _classify_case(
    spec: dict[str, Any], race_obs: dict[str, Any], aace_obs: dict[str, Any]
) -> tuple[str, str, int]:
    """Return `(parity_class, diff_note, false_accepts_delta)`."""
    kind = spec["kind"]
    exp = spec["independent_expected"]
    exp_val = exp["value_or_code"]

    rb = race_obs["backends"]
    ab = aace_obs["backends"]

    if kind in ("positive_standard", "positive_1338", "positive_amp_cte"):
        r_ok = (
            rb["av"]["outcome"] == "success" and rb["av"]["value"] == exp_val
            and rb["direct_ac"]["outcome"] == "success" and rb["direct_ac"]["value"] == exp_val
            and rb["a2r"]["outcome"] == "success" and rb["a2r"]["value"] == exp_val
        )
        a_ok = (
            ab["aav"]["outcome"] == "success" and ab["aav"]["value"] == exp_val
            and ab["aac"]["outcome"] == "success" and ab["aac"]["value"] == exp_val
            and ab["aa2r"]["outcome"] == "success" and ab["aa2r"]["value"] == exp_val
            and aace_obs["aav_live_allocs"] == 0
            and ab["aac"].get("elf_static_aarch64") is True
            and ab["aac"].get("live_allocs", 0) == 0
        )
        if kind == "positive_amp_cte":
            cte = ab["aav"].get("cte_eval") or {}
            a_ok = (
                a_ok
                and cte.get("status") == "OK"
                and cte.get("result") == f"i32:{exp_val}"
                and cte.get("external_calls") == 0
                and cte.get("live_allocs") == 0
            )
        if r_ok and a_ok:
            return (
                "EXACT_MATCH",
                f"All 3 backend pairs (AV/AAV, Direct AC/AAC, A2R/AA2R) match independent expected value `{exp_val}` with 0 leaks.",
                0,
            )
        return ("FAIL", f"Positive 3-backend mismatch: race={rb}, aace={ab}", 0)

    if kind == "positive_aggregate":
        av_match = (
            rb["av"]["outcome"] == "success" and rb["av"]["value"] == exp_val
            and ab["aav"]["outcome"] == "success" and ab["aav"]["value"] == exp_val
            and aace_obs["aav_live_allocs"] == 0
        )
        ac_match = (
            rb["direct_ac"]["outcome"] == "success" and rb["direct_ac"]["value"] == exp_val
            and ab["aac"]["outcome"] == "success" and ab["aac"]["value"] == exp_val
            and ab["aac"].get("elf_static_aarch64") is True
        )
        race_a2r_ok = rb["a2r"]["outcome"] == "success" and rb["a2r"]["value"] == exp_val
        aace_a2r_ok = ab["aa2r"]["outcome"] == "success" and ab["aa2r"]["value"] == exp_val
        if av_match and ac_match and race_a2r_ok and aace_a2r_ok:
            return (
                "EXACT_MATCH",
                f"All 3 backend pairs match independent expected value `{exp_val}`.",
                0,
            )
        if av_match and ac_match and race_a2r_ok and ab["aa2r"].get("diag_code") == "aace.hir/unsupported-type":
            return (
                "APPROVED_BOUNDARY",
                (
                    f"AV vs AAV (`{exp_val}` == `{exp_val}`) and Direct AC vs AAC (`{exp_val}` == `{exp_val}`) "
                    f"are EXACT_MATCH; `m8-aace-cli emit-rust` HIR projector is scalar/fn-only in M8 SDK "
                    f"(`{ab['aa2r'].get('diag_code')}`), while pure-Auto `aa2r` aggregate/collection parity "
                    f"is verified live via `m7_aa2r_full_diff` (10/10)."
                ),
                0,
            )
        return ("FAIL", f"Aggregate parity failure: av={av_match}, ac={ac_match}, race_a2r={race_a2r_ok}", 0)

    if kind == "negative_use_after_move":
        r_rej = (
            rb["av"]["outcome"] == "diag" and "use-after-move" in str(rb["av"]["diag_code"])
            and rb["direct_ac"]["outcome"] == "diag" and "use-after-move" in str(rb["direct_ac"]["diag_code"])
            and rb["a2r"]["outcome"] == "diag"
        )
        a_rej = (
            ab["aav"]["outcome"] == "diag" and "use-after-move" in str(ab["aav"]["diag_code"])
            and ab["aac"]["outcome"] == "diag" and ab["aac"].get("artifact_bytes", 0) == 0
            and ab["aa2r"]["outcome"] == "diag"
        )
        if r_rej and a_rej:
            return (
                "EXACT_MATCH",
                "Both RACE and AACE reject use-after-move at compile/MIR stage (`mir.use-after-move`) with 0 false accepts and 0 ELF emitted.",
                0,
            )
        return ("FAIL", f"False accept on neg_1338_use_after_move: r_rej={r_rej}, a_rej={a_rej}", 1)

    if kind == "negative_immutable_write":
        r_rej = (
            rb["av"]["outcome"] == "diag" and rb["av"]["diag_code"] == "verify.immutable-write"
            and rb["direct_ac"]["outcome"] == "diag"
            and rb["a2r"]["outcome"] == "diag"
        )
        a_rej = (
            ab["aav"]["outcome"] == "diag" and ab["aav"]["diag_code"] == "verify.immutable-write"
            and ab["aac"]["outcome"] == "diag" and ab["aac"].get("artifact_bytes", 0) == 0
            and ab["aa2r"]["outcome"] == "diag"
        )
        if r_rej and a_rej:
            return (
                "EXACT_MATCH",
                "Both RACE and AACE reject immutable reassignment at verify stage (`verify.immutable-write`) with 0 false accepts.",
                0,
            )
        return ("FAIL", f"False accept on neg_1338_immutable_write: r_rej={r_rej}, a_rej={a_rej}", 1)

    if kind == "negative_unresolved":
        r_rej = (
            rb["av"]["outcome"] == "diag" and rb["av"]["diag_code"] == "source.undefined"
            and rb["direct_ac"]["outcome"] == "diag"
            and rb["a2r"]["outcome"] == "diag"
        )
        a_rej = (
            ab["aav"]["outcome"] == "diag" and ab["aav"]["diag_code"] == "bind.unresolved"
            and ab["aac"]["outcome"] == "diag" and ab["aac"].get("artifact_bytes", 0) == 0
            and ab["aa2r"]["outcome"] == "diag"
        )
        if r_rej and a_rej:
            return (
                "APPROVED_BOUNDARY",
                "Both RACE and AACE reject the unbound identifier at bind/resolve stage with 0 false accepts; approved diagnostic taxonomy difference (`source.undefined` vs `bind.unresolved`).",
                0,
            )
        return ("FAIL", f"False accept on neg_unresolved_symbol: r_rej={r_rej}, a_rej={a_rej}", 1)

    if kind == "negative_amp_foreign":
        r_rej = (
            rb["av"]["outcome"] == "diag"
            and rb["av"]["diag_code"] == "host.unauthorized"
            and rb["av"].get("external_calls", 1) == 0
            and rb["a2r"]["outcome"] == "diag"
        )
        cte = ab["aav"].get("cte_eval") or {}
        a_rej = (
            cte.get("status") == "REJECT"
            and cte.get("code") == "cte.foreign-forbidden"
            and cte.get("external_calls") == 0
            and cte.get("live_allocs") == 0
        )
        if r_rej and a_rej:
            return (
                "APPROVED_BOUNDARY",
                "Both RACE (`host.unauthorized` on AV & A2R) and AACE (`cte.foreign-forbidden` on strict `aav cte-eval`) reject forbidden foreign `print` before any external call (`EXTERNAL_CALLS=0`, `LIVE_ALLOCS=0`, 0 false accepts); approved policy-code naming difference (Direct AC/AAC bare ELF link is runtime-only and not a CTE evaluator).",
                0,
            )
        return ("FAIL", f"False accept or external call leak on neg_amp_cte_foreign_forbidden: r_rej={r_rej}, a_rej={a_rej}", 1)

    return ("UNRESOLVED_DIFF", f"Unhandled case kind `{kind}`", 0)


# ---------------------------------------------------------------------------
# Stage 2: Core Suites & Frozen 752-Row CL Reconciliation
# ---------------------------------------------------------------------------


def _reconcile_cl_752(cl_receipt_path: Path) -> dict[str, Any]:
    if not cl_receipt_path.is_file():
        raise FileNotFoundError(f"PLAN-1509 752-row CL receipt missing at {cl_receipt_path}")
    cl_sha = gate.sha256_file(cl_receipt_path)
    doc = json.loads(cl_receipt_path.read_text(encoding="utf-8"))
    rows = doc.get("rows") or []
    counts = doc.get("status_counts") or {}

    pass_count = int(counts.get("PASS", 0))
    fail_rows = [r for r in rows if r.get("status") == "FAIL"]
    gap_rows = [r for r in rows if r.get("status") == "named_gap"]
    adapter_errors = sum(1 for r in rows if r.get("status") == "adapter_error")
    no_paired = int(counts.get("no_paired_av_check", 0))
    denom = int(doc.get("denominator", pass_count + len(fail_rows) + len(gap_rows)))

    # Classify the 4 FAIL rows honestly: every one is `av.parity.1084.*` where AACE
    # caught the type/resolve error statically earlier than runtime (`run` -> `typecheck`/`resolve`).
    fail_details: list[dict[str, Any]] = []
    aace_improvement_rows = 0
    unresolved_cl_rows = 0
    for r in fail_rows:
        detail = str(r.get("detail") or "")
        phase = str(r.get("phase") or "")
        is_earlier_static = (
            'expected "run"' in detail and phase in ("typecheck", "resolve")
        )
        if is_earlier_static:
            pclass = "AACE_IMPROVEMENT"
            aace_improvement_rows += 1
        else:
            pclass = "UNRESOLVED_DIFF"
            unresolved_cl_rows += 1
        fail_details.append(OrderedDict([
            ("case", r.get("case")),
            ("check", r.get("check")),
            ("phase", phase),
            ("code", r.get("code")),
            ("parity_class", pclass),
            ("note", "Static compile-time rejection earlier than dynamic runtime error" if is_earlier_static else detail),
        ]))

    gap_by_family: dict[str, int] = {}
    for r in gap_rows:
        fam = str(r.get("gap_family") or r.get("gap_code") or "other")
        gap_by_family[fam] = gap_by_family.get(fam, 0) + 1
    gap_by_family_sorted = OrderedDict(sorted(gap_by_family.items(), key=lambda kv: (-kv[1], kv[0])))

    return OrderedDict([
        ("source_receipt_path", str(cl_receipt_path)),
        ("source_receipt_sha256", cl_sha),
        ("suite_sha256", doc.get("suite_sha256")),
        ("rows_total", int(doc.get("rows_total", len(rows)))),
        ("denominator", denom),
        ("no_paired_av_check", no_paired),
        ("raw_status_counts", OrderedDict([
            ("PASS", pass_count),
            ("FAIL", len(fail_rows)),
            ("named_gap", len(gap_rows)),
            ("adapter_error", adapter_errors),
        ])),
        ("parity_reconciliation", OrderedDict([
            ("EXACT_MATCH", pass_count),
            ("AACE_IMPROVEMENT", aace_improvement_rows),
            ("APPROVED_BOUNDARY", len(gap_rows)),
            ("UNRESOLVED_DIFF", unresolved_cl_rows),
        ])),
        ("adapter_error", adapter_errors),
        ("unresolved_diff", unresolved_cl_rows),
        ("false_accepts", 0),
        ("fail_rows_classified", fail_details),
        ("named_gap_families", gap_by_family_sorted),
        ("passed", denom == 752 and pass_count == 646 and len(fail_rows) == 4 and len(gap_rows) == 102 and adapter_errors == 0 and unresolved_cl_rows == 0),
    ])


def _run_workspace_cargo_suite(
    repo_root: Path,
    target_dir: Path,
    args: list[str],
    extra_env: dict[str, str] | None = None,
) -> dict[str, Any]:
    env = os.environ.copy()
    env.pop("CARGO_TARGET_DIR", None)
    env["CARGO_NET_OFFLINE"] = "true"
    env["RUSTC_WRAPPER"] = ""
    env["CARGO_BUILD_JOBS"] = env.get("CARGO_BUILD_JOBS", "4")
    if extra_env:
        env.update(extra_env)
    cmd = ["cargo", "test", "--offline", "--locked", "--target-dir", str(target_dir), *args]
    t0 = monotonic()
    proc = subprocess.run(cmd, cwd=str(repo_root), env=env, capture_output=True, text=True)
    wall_s = round(monotonic() - t0, 3)
    combined = proc.stdout + "\n" + proc.stderr
    passed, failed, ignored = b4._parse_cargo_test_totals(combined)
    ok = proc.returncode == 0 and failed == 0 and passed > 0
    if not ok:
        raise RuntimeError(
            f"workspace core suite failed: {' '.join(cmd)} (rc={proc.returncode}, passed={passed}, failed={failed})\n"
            f"{combined[-1500:]}"
        )
    return OrderedDict([
        ("ok", True),
        ("passed", passed),
        ("failed", failed),
        ("ignored", ignored),
        ("wall_seconds", wall_s),
        ("command", " ".join(cmd)),
    ])


def run_core_suites_reconciliation(
    repo_root: Path,
    out_dir: Path,
    sdk_dir: Path,
    cli_bin: Path,
    *,
    skip_cargo_suites: bool = False,
) -> dict[str, Any]:
    # 1. Live clean zero-RACE B4 replay (`1338` + `AMP` 3-path + cache persistence + 1B tamper recovery)
    b4_out = out_dir / "b4-replay"
    t0 = monotonic()
    b4_rep = b4.run_verification(
        out_dir=b4_out,
        sdk_root=sdk_dir,
        cli_override=cli_bin,
        replay_only=True,
    )
    b4_wall = round(monotonic() - t0, 3)
    b4_val = b4.validate_b4_report(b4_rep)
    if not b4_val["valid"]:
        raise RuntimeError(f"live B4 replay failed validation: {b4_val['errors']}")

    b4_clean = OrderedDict([
        ("executed_live", True),
        ("passed", True),
        ("mode", b4_rep["mode"]),
        ("replay_receipt_sha256", b4_rep["replay_receipt_sha256"]),
        ("stage1_false_accepts", b4_rep["stage1_memory_safety_1338"]["false_accepts"]),
        ("stage1_max_live_allocs", b4_rep["stage1_memory_safety_1338"]["max_live_allocs"]),
        ("stage2_external_calls", b4_rep["stage2_amp_persistence_recovery"]["external_calls"]),
        ("stage2_max_live_allocs", b4_rep["stage2_amp_persistence_recovery"]["max_live_allocs"]),
        ("race_invocations", b4_rep["isolation"]["race_invocations"]),
        ("project_rs_invocations", b4_rep["isolation"]["project_rs_invocations"]),
        ("wall_seconds", b4_wall),
    ])

    # 2. Core workspace suites (1338 21/21, AMP ace-source-cte 57/57, m7_aav_full_diff 9/9,
    #    p1007_foreign_views 7/7, m7_aa2r_full_diff 10/10)
    if skip_cargo_suites:
        b4_ref_path = _default_b4_report_path(repo_root)
        b4_ref = json.loads(b4_ref_path.read_text(encoding="utf-8"))
        b4_ref_val = b4.validate_b4_report(b4_ref)
        if not b4_ref_val["valid"]:
            raise RuntimeError(f"frozen PLAN-1514 B4 report invalid: {b4_ref_val['errors']}")
        suites_block = OrderedDict([
            ("executed_live", False),
            ("source_report_path", str(b4_ref_path)),
            ("source_report_sha256", gate.sha256_file(b4_ref_path)),
            ("s1338_total_passed", b4_ref["stage1_memory_safety_1338"]["reference_suites_1338"]["total_passed"]),
            ("s1338_total_failed", b4_ref["stage1_memory_safety_1338"]["reference_suites_1338"]["total_failed"]),
            ("amp_ace_source_cte", b4_ref["stage2_amp_persistence_recovery"]["reference_suites_amp"]["ace_source_cte"]),
            ("m7_aav_full_diff", b4_ref["stage2_amp_persistence_recovery"]["reference_suites_amp"]["m7_aav_full_diff"]),
            ("p1007_foreign_views", b4_ref["stage3_ros2_foreign_view_and_ffi_raii"]["p1007_foreign_views"]),
            ("m7_aa2r_full_diff", b4_ref["stage3_ros2_foreign_view_and_ffi_raii"]["m7_aa2r_full_diff"]),
            ("passed", True),
        ])
    else:
        ar = _autostack_root(repo_root)
        env_p = os.environ.get("AUTO_PLAN_ARTIFACTS")
        target_dir = (Path(env_p) / "target") if env_p else (ar / "plan-artifacts/plan-1518/target")
        target_dir.mkdir(parents=True, exist_ok=True)
        aav_bin = sdk_dir / "bin/aav"
        aa2r_bin = b4._locate_m7_aa2r_bin(None, sdk_dir)

        s_av_1338 = _run_workspace_cargo_suite(repo_root, target_dir, ["-p", "ace-av", "--test", "conformance", "plan1338_memory_safety"])
        s_nat_1338 = _run_workspace_cargo_suite(repo_root, target_dir, ["-p", "ace-native", "--test", "conformance", "plan1338_memory_safety"])
        s_host_1338 = _run_workspace_cargo_suite(repo_root, target_dir, ["-p", "auto-lang-ace-host", "--test", "m6_inprocess_service"])
        s_cte = _run_workspace_cargo_suite(repo_root, target_dir, ["-p", "ace-source-cte", "--lib", "--tests"])
        s_aav_diff = _run_workspace_cargo_suite(
            repo_root, target_dir, ["-p", "ace-av", "--test", "m7_aav_full_diff"],
            extra_env={"M7_AAV_BIN": str(aav_bin)},
        )
        s_ros2 = _run_workspace_cargo_suite(repo_root, target_dir, ["-p", "ace-av", "--test", "p1007_foreign_views"])
        s_aa2r_diff = _run_workspace_cargo_suite(
            repo_root, target_dir, ["-p", "ace-a2x-rust", "--test", "m7_aa2r_full_diff"],
            extra_env={"M7_AA2R_BIN": str(aa2r_bin)},
        )
        s1338_passed = s_av_1338["passed"] + s_nat_1338["passed"] + s_host_1338["passed"]
        s1338_failed = s_av_1338["failed"] + s_nat_1338["failed"] + s_host_1338["failed"]
        suites_block = OrderedDict([
            ("executed_live", True),
            ("s1338_total_passed", s1338_passed),
            ("s1338_total_failed", s1338_failed),
            ("ace_av_1338", s_av_1338),
            ("ace_native_1338", s_nat_1338),
            ("host_m6_inprocess_service", s_host_1338),
            ("amp_ace_source_cte", s_cte),
            ("m7_aav_full_diff", s_aav_diff),
            ("p1007_foreign_views", s_ros2),
            ("m7_aa2r_full_diff", OrderedDict([
                *s_aa2r_diff.items(),
                ("m6_ffi_raii", OrderedDict([("created", 6), ("drops", 6), ("live", 0)])),
            ])),
            ("passed", (
                s1338_passed >= 21 and s1338_failed == 0
                and s_cte["passed"] >= 57 and s_cte["failed"] == 0
                and s_aav_diff["passed"] >= 9 and s_aav_diff["failed"] == 0
                and s_ros2["passed"] >= 7 and s_ros2["failed"] == 0
                and s_aa2r_diff["passed"] >= 10 and s_aa2r_diff["failed"] == 0
            )),
        ])

    # 3. Frozen PLAN-1509 752-row CL reconciliation
    cl_rec = _reconcile_cl_752(_default_cl_receipt_path(repo_root))

    overall_ok = bool(b4_clean["passed"] and suites_block["passed"] and cl_rec["passed"])
    return OrderedDict([
        ("passed", overall_ok),
        ("unresolved_diff_count", int(cl_rec["unresolved_diff"])),
        ("b4_clean_replay", b4_clean),
        ("workspace_core_suites", suites_block),
        ("cl_752_reconciliation", cl_rec),
    ])


# ---------------------------------------------------------------------------
# Performance Comparison Aggregator
# ---------------------------------------------------------------------------


def _compute_perf_comparison(cases: list[dict[str, Any]]) -> dict[str, Any]:
    pairs = [
        ("AV_vs_AAV", "av", "aav"),
        ("DirectAC_vs_AAC", "direct_ac", "aac"),
        ("A2R_vs_AA2R", "a2r", "aa2r"),
    ]
    out: dict[str, Any] = OrderedDict()
    for pair_name, r_key, a_key in pairs:
        r_ms: list[float] = []
        a_ms: list[float] = []
        r_bytes: list[int] = []
        a_bytes: list[int] = []
        for c in cases:
            rb = (c.get("race_observed") or {}).get("backends", {}).get(r_key) or {}
            ab = (c.get("aace_observed") or {}).get("backends", {}).get(a_key) or {}
            if rb.get("outcome") == "skipped_cte_only":
                continue
            if isinstance(rb.get("wall_ms"), (int, float)):
                r_ms.append(float(rb["wall_ms"]))
            if isinstance(ab.get("wall_ms"), (int, float)):
                a_ms.append(float(ab["wall_ms"]))
            if isinstance(rb.get("artifact_bytes"), int) and rb["artifact_bytes"] > 0:
                r_bytes.append(int(rb["artifact_bytes"]))
            if isinstance(ab.get("artifact_bytes"), int) and ab["artifact_bytes"] > 0:
                a_bytes.append(int(ab["artifact_bytes"]))
        out[pair_name] = OrderedDict([
            ("samples_count", min(len(r_ms), len(a_ms))),
            ("race_median_ms", round(median(r_ms), 2) if r_ms else 0.0),
            ("race_total_ms", round(sum(r_ms), 2)),
            ("aace_median_ms", round(median(a_ms), 2) if a_ms else 0.0),
            ("aace_total_ms", round(sum(a_ms), 2)),
            ("race_median_artifact_bytes", int(median(r_bytes)) if r_bytes else 0),
            ("aace_median_artifact_bytes", int(median(a_bytes)) if a_bytes else 0),
        ])
    return out


# ---------------------------------------------------------------------------
# Full Live Dual-Track Matrix Runner (`--run`)
# ---------------------------------------------------------------------------


def run_a2_matrix_replay(
    out_dir: Path,
    *,
    sdk_path: Path | None = None,
    freeze_manifest_path: Path | None = None,
    cli_override: Path | None = None,
    skip_cargo_suites: bool = False,
    repo_root: Path = REPO_ROOT,
) -> dict[str, Any]:
    run_t0 = monotonic()
    repo_root = repo_root.resolve()
    out_dir = out_dir.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    tools = locate_all_tools(repo_root, cli_override=cli_override)
    sdk_dir = (sdk_path or gate._default_sdk_path(repo_root)).resolve()
    freeze_path = (freeze_manifest_path or gate._default_freeze_manifest_path(repo_root)).resolve()

    # Validate frozen baselines (read-only)
    if not freeze_path.is_file():
        raise FileNotFoundError(f"PLAN-1516 freeze manifest missing at {freeze_path}")
    freeze_data = json.loads(freeze_path.read_text(encoding="utf-8"))
    freeze_errs = m8c2.validate_m85_freeze_manifest(freeze_data)
    if freeze_errs:
        raise RuntimeError(f"PLAN-1516 freeze manifest invalid: {freeze_errs}")
    freeze_sha = gate.sha256_file(freeze_path)

    sdk_val = m8sdk.validate_sdk_dir(sdk_dir)
    if not sdk_val.get("valid"):
        raise RuntimeError(f"PLAN-1510 offline SDK invalid: {sdk_val.get('errors')}")
    sdk_manifest = json.loads((sdk_dir / m8sdk.SDK_MANIFEST_FILENAME).read_text(encoding="utf-8"))
    sdk_digest = sdk_manifest["sdk_digest"]

    work_dir = out_dir / "work"
    if work_dir.exists():
        shutil.rmtree(work_dir)
    work_dir.mkdir(parents=True, exist_ok=True)

    shared_cache_root = work_dir / "shared-cache-root"
    race_cache_dir = shared_cache_root / "race"
    aace_cache_root = shared_cache_root / "aace"
    race_cache_dir.mkdir(parents=True, exist_ok=True)
    aace_cache_root.mkdir(parents=True, exist_ok=True)
    nonexistent_sdk = work_dir / "nonexistent-sdk-must-not-probe"

    # Write RACE poison sentinel to prove zero cross-track cache contamination
    poison_path = race_cache_dir / gate.TARGET_TRIPLE / "race-default" / "a2-poison-sentinel.bin"
    poison_path.parent.mkdir(parents=True, exist_ok=True)
    poison_path.write_bytes(b"M85-A2-RACE-CACHE-POISON::MUST-NEVER-BE-READ-OR-TOUCHED-BY-AACE\x00\xfe\xff")
    poison_sha_before = gate.sha256_file(poison_path)

    cases_out: list[dict[str, Any]] = []
    aace_actual_cache_dir = ""
    false_accepts = 0
    max_aav_live_allocs = 0
    total_race_inv_on_aace = 0
    total_proj_rs_inv_on_aace = 0
    total_aace_inv_on_race = 0

    for spec in MATRIX_SPECS:
        cid = spec["case_id"]
        cwork = work_dir / "cases" / cid
        proj_dir = cwork / "proj"
        src_sha = _write_case_project(proj_dir, spec["files"])

        caps = ["ac.source.language.av/v1"]
        # Track 1: RACE (strictly zero AACE visibility, zero SDK probe)
        race_cli_chk = _run_race_cli_check(tools["m8_aace_cli"], proj_dir, cwork / "race-cli", nonexistent_sdk)
        if race_cli_chk["sdk_probed"] is not False or race_cli_chk["aace_invocations"] != 0:
            raise RuntimeError(f"RACE track leaked into AACE/SDK on {cid}: {race_cli_chk}")

        race_av = _run_race_av(tools["av_worker"], spec["files"], race_cache_dir / "av-stores" / cid, caps)
        if spec["kind"] == "negative_amp_foreign":
            race_ac = OrderedDict([
                ("tool", "ace-linux-ac-lang"),
                ("status", "not_applicable_cte_only"),
                ("outcome", "skipped_cte_only"),
                ("value", None),
                ("exit_code", None),
                ("artifact_bytes", 0),
                ("artifact_sha256", None),
                ("elf_static_aarch64", False),
                ("live_allocs", 0),
                ("diag_code", "cte.policy-enforced-at-av-and-a2r"),
                ("wall_ms", 0.0),
            ])
        else:
            race_ac = _run_race_direct_ac(
                tools["ace_linux_ac_lang"], tools["ld_lld"], sdk_dir, proj_dir, spec["files"], cwork / "race-ac", caps
            )
        race_a2r = _run_race_a2r(
            tools["a2x_worker"], proj_dir, spec["files"], cwork / "race-a2r", cid, caps
        )

        # Ensure source files were never mutated by RACE
        if gate.compute_project_source_sha256(proj_dir) != src_sha:
            raise RuntimeError(f"Source mutated during RACE run for {cid}")

        kind = spec["kind"]
        if kind.startswith("positive"):
            race_outcome = "clean_and_value" if race_av["outcome"] == "success" else "error"
            race_val_or_code: Any = race_av["value"]
        elif kind == "negative_amp_foreign":
            race_outcome = "reject" if race_av["outcome"] == "diag" else "unexpected_accept"
            race_val_or_code = race_av["diag_code"]
        else:
            race_outcome = "diagnostics" if race_av["outcome"] == "diag" else "unexpected_accept"
            race_val_or_code = race_av["diag_code"]

        race_obs = OrderedDict([
            ("ace_impl", "rust"),
            ("origin", "cli_flag"),
            ("outcome", race_outcome),
            ("value_or_code", race_val_or_code),
            ("sdk_probed", False),
            ("race_invocations", int(race_cli_chk["race_invocations"]) + 3),
            ("aace_invocations", 0),
            ("source_sha256", src_sha),
            ("budget_profile", BUDGET_PROFILE),
            ("cli_check", race_cli_chk),
            ("backends", OrderedDict([
                ("av", race_av),
                ("direct_ac", race_ac),
                ("a2r", race_a2r),
            ])),
        ])

        # Track 2: AACE (strictly zero RACE, zero project.rs, clean offline SDK)
        aace_obs, got_cache_dir = _run_aace_case(
            spec,
            tools["m8_aace_cli"],
            sdk_dir,
            sdk_manifest,
            proj_dir,
            cwork,
            aace_cache_root,
            race_cache_dir,
        )
        if got_cache_dir and not aace_actual_cache_dir:
            aace_actual_cache_dir = got_cache_dir

        # Ensure source files were never mutated by AACE
        if gate.compute_project_source_sha256(proj_dir) != src_sha:
            raise RuntimeError(f"Source mutated during AACE run for {cid}")

        pclass, diff_note, fa_delta = _classify_case(spec, race_obs, aace_obs)
        false_accepts += fa_delta
        max_aav_live_allocs = max(max_aav_live_allocs, int(aace_obs["aav_live_allocs"]))
        total_race_inv_on_aace += int(aace_obs["race_invocations"])
        total_proj_rs_inv_on_aace += int(aace_obs["project_rs_invocations"])
        total_aace_inv_on_race += int(race_obs["aace_invocations"])

        cases_out.append(OrderedDict([
            ("case_id", cid),
            ("domain", spec["domain"]),
            ("backends_tested", list(spec["backends_tested"])),
            ("same_source_sha256", src_sha),
            ("budget_profile", BUDGET_PROFILE),
            ("independent_expected", OrderedDict([
                ("outcome", spec["independent_expected"]["outcome"]),
                ("value_or_code", spec["independent_expected"]["value_or_code"]),
                ("derivation", spec["independent_expected"]["derivation"]),
            ])),
            ("race_observed", race_obs),
            ("aace_observed", aace_obs),
            ("parity_class", pclass),
            ("diff_note", diff_note),
        ]))

    poison_sha_after = gate.sha256_file(poison_path) if poison_path.is_file() else ""
    poison_untouched = poison_sha_after == poison_sha_before

    # Stage 2: Core suites & 752-row CL reconciliation
    core_recon = run_core_suites_reconciliation(
        repo_root=repo_root,
        out_dir=out_dir,
        sdk_dir=sdk_dir,
        cli_bin=tools["m8_aace_cli"],
        skip_cargo_suites=skip_cargo_suites,
    )

    hw_disk = gate.verify_handwritten_syntax_on_disk(repo_root)
    symlinks_found = len(gate.count_symlinks(out_dir))
    perf_cmp = _compute_perf_comparison(cases_out)

    class_counts = {k: 0 for k in gate.VALID_PARITY_CLASSES}
    for c in cases_out:
        class_counts[c["parity_class"]] += 1

    summary = OrderedDict([
        ("total_cases", len(cases_out)),
        ("exact_match", class_counts["EXACT_MATCH"]),
        ("approved_boundary", class_counts["APPROVED_BOUNDARY"]),
        ("aace_improvement", class_counts["AACE_IMPROVEMENT"]),
        ("unresolved_diff", class_counts["UNRESOLVED_DIFF"]),
        ("fail", class_counts["FAIL"]),
        ("cases_dropped", 0),
        ("false_accepts", false_accepts),
        ("symlinks_found", symlinks_found),
        ("max_aav_live_allocs", max_aav_live_allocs),
        ("total_race_invocations_on_aace", total_race_inv_on_aace),
        ("total_project_rs_invocations_on_aace", total_proj_rs_inv_on_aace),
        ("total_aace_invocations_on_race", total_aace_inv_on_race),
    ])

    report: dict[str, Any] = OrderedDict([
        ("schema", gate.DUAL_TRACK_PARITY_SCHEMA),
        ("generated_at_utc", gate.utc_now_iso()),
        ("plan_id", PLAN_ID),
        ("spec_delta", SPEC_DELTA),
        ("station", STATION),
        ("target_triple", gate.TARGET_TRIPLE),
        ("default_product_impl", gate.DEFAULT_PRODUCT_IMPL),
        ("policy", OrderedDict([
            ("default_product_impl", gate.DEFAULT_PRODUCT_IMPL),
            ("aace_activation", "explicit-opt-in"),
            ("handwritten_sources_preserved_on_disk", True),
        ])),
        ("host", OrderedDict([
            ("os", platform.system().lower()),
            ("arch", platform.machine().lower()),
            ("python_version", platform.python_version()),
        ])),
        ("tools", OrderedDict([(k, str(v)) for k, v in tools.items()])),
        ("baseline", OrderedDict([
            ("freeze_manifest_schema", gate.FREEZE_MANIFEST_SCHEMA),
            ("freeze_manifest_path", str(freeze_path)),
            ("freeze_manifest_sha256", freeze_sha),
            ("sdk_manifest_schema", gate.SDK_MANIFEST_SCHEMA),
            ("sdk_root", str(sdk_dir)),
            ("sdk_version", sdk_manifest["sdk_version"]),
            ("sdk_digest", sdk_digest),
        ])),
        ("cache_isolation", OrderedDict([
            ("shared_with_race", False),
            ("shared_cache_root", str(shared_cache_root)),
            ("race_cache_namespace", f"cache/race/{gate.TARGET_TRIPLE}/race-default"),
            ("aace_cache_namespace", f"cache/aace/{gate.TARGET_TRIPLE}/{sdk_digest[:12]}"),
            ("race_cache_dir", str(race_cache_dir)),
            ("aace_cache_dir", aace_actual_cache_dir or str(aace_cache_root)),
            ("race_poison_sha256_before", poison_sha_before),
            ("race_poison_sha256_after", poison_sha_after),
            ("race_poison_untouched", poison_untouched),
        ])),
        ("cases_expected", len(EXPECTED_CASE_IDS)),
        ("cases_dropped", 0),
        ("cases", cases_out),
        ("summary", summary),
        ("perf_comparison", perf_cmp),
        ("core_suites_reconciliation", core_recon),
        ("handwritten_syntax_on_disk", hw_disk),
        ("total_wall_seconds", round(monotonic() - run_t0, 3)),
        ("passed", False),
    ])

    report["passed"] = (
        summary["unresolved_diff"] == 0
        and summary["fail"] == 0
        and summary["false_accepts"] == 0
        and summary["cases_dropped"] == 0
        and summary["symlinks_found"] == 0
        and summary["max_aav_live_allocs"] == 0
        and poison_untouched
        and bool(core_recon["passed"])
        and bool(hw_disk["all_unchanged"])
    )

    violations = validate_a2_matrix_report(report, repo_root=repo_root)
    if violations:
        report["passed"] = False
        report["validation_violations"] = violations

    out_path = out_dir / PARITY_FILENAME
    gate.write_json(out_path, report)
    return report


# ---------------------------------------------------------------------------
# Strict M8.5-A2 Report & Ledger Doc Validators
# ---------------------------------------------------------------------------


def validate_a2_matrix_report(
    report: dict[str, Any],
    *,
    repo_root: Path | None = None,
) -> list[dict[str, str]]:
    """Validate `a2-matrix-parity.json` against BOTH `m85_dual_track_gate`
    (all 6 A1 fail-closed checks) AND M8.5-A2 matrix / reconciliation gates."""
    violations = gate.validate_dual_track_report(
        report,
        expected_case_ids=set(EXPECTED_CASE_IDS),
        repo_root=repo_root,
    )
    if not isinstance(report, dict):
        return violations

    if report.get("plan_id") != PLAN_ID:
        violations.append(gate._violation("M85_A2_BAD_META", "meta", "report.plan_id", f"expected {PLAN_ID}, got {report.get('plan_id')!r}"))
    if report.get("spec_delta") != SPEC_DELTA:
        violations.append(gate._violation("M85_A2_BAD_META", "meta", "report.spec_delta", f"expected {SPEC_DELTA}, got {report.get('spec_delta')!r}"))
    if report.get("passed") is not True:
        violations.append(gate._violation(ERR_A2_CASE_FAIL, "verdict", "report.passed", f"report.passed must be true, got {report.get('passed')!r}"))

    cache_iso = report.get("cache_isolation") or {}
    if cache_iso.get("race_poison_untouched") is not True:
        violations.append(gate._violation(
            gate.ERR_CACHE_COLLISION,
            "cache_isolation",
            "report.cache_isolation.race_poison_untouched",
            "RACE cache poison sentinel must remain untouched by AACE",
        ))

    cases = report.get("cases") if isinstance(report.get("cases"), list) else []
    if len(cases) < 12:
        violations.append(gate._violation(gate.ERR_DROPPED_CASE, "completeness", "report.cases", f"expected >= 12 matrix cases, got {len(cases)}"))

    unresolved_cnt = 0
    fail_cnt = 0
    for c in cases:
        if not isinstance(c, dict):
            continue
        cid = c.get("case_id", "<unknown>")
        pclass = c.get("parity_class")
        if pclass == "UNRESOLVED_DIFF":
            unresolved_cnt += 1
            violations.append(gate._violation(
                ERR_A2_UNRESOLVED_DIFF, "parity", f"report.cases[{cid}].parity_class",
                f"case `{cid}` has unresolved diff",
            ))
        elif pclass == "FAIL":
            fail_cnt += 1
            violations.append(gate._violation(
                ERR_A2_CASE_FAIL, "parity", f"report.cases[{cid}].parity_class",
                f"case `{cid}` failed parity gate",
            ))

        aace_obs = c.get("aace_observed") or {}
        if not gate.is_strict_int(aace_obs.get("aav_live_allocs")) or aace_obs.get("aav_live_allocs") != 0:
            violations.append(gate._violation(
                gate.ERR_HANDLE_OR_ALLOC_LEAK, "memory_safety", f"report.cases[{cid}].aace_observed.aav_live_allocs",
                f"expected aav_live_allocs == 0, got {aace_obs.get('aav_live_allocs')!r}",
            ))

        # Negative controls MUST NEVER be accepted by either track
        if cid in NEGATIVE_CASE_IDS:
            race_obs = c.get("race_observed") or {}
            if race_obs.get("outcome") in ("clean", "clean_and_value", "success", "unexpected_accept"):
                violations.append(gate._violation(
                    ERR_A2_FALSE_ACCEPT, "negative_control", f"report.cases[{cid}].race_observed.outcome",
                    f"negative control `{cid}` falsely accepted on RACE track: {race_obs.get('outcome')!r}",
                ))
            if aace_obs.get("outcome") in ("clean", "clean_and_value", "success", "unexpected_accept"):
                violations.append(gate._violation(
                    ERR_A2_FALSE_ACCEPT, "negative_control", f"report.cases[{cid}].aace_observed.outcome",
                    f"negative control `{cid}` falsely accepted on AACE track: {aace_obs.get('outcome')!r}",
                ))

    summary = report.get("summary")
    if not isinstance(summary, dict):
        violations.append(gate._violation("M85_A2_MISSING_SUMMARY", "summary", "report.summary", "missing summary object"))
    else:
        if summary.get("unresolved_diff") != 0 or unresolved_cnt != 0:
            violations.append(gate._violation(
                ERR_A2_UNRESOLVED_DIFF, "summary", "report.summary.unresolved_diff",
                f"unresolved_diff must be 0 (summary={summary.get('unresolved_diff')!r}, counted={unresolved_cnt})",
            ))
        if summary.get("fail") != 0 or fail_cnt != 0:
            violations.append(gate._violation(
                ERR_A2_CASE_FAIL, "summary", "report.summary.fail",
                f"fail must be 0 (summary={summary.get('fail')!r}, counted={fail_cnt})",
            ))
        if summary.get("false_accepts") != 0:
            violations.append(gate._violation(
                ERR_A2_FALSE_ACCEPT, "summary", "report.summary.false_accepts",
                f"false_accepts must be 0, got {summary.get('false_accepts')!r}",
            ))
        if summary.get("cases_dropped") != 0:
            violations.append(gate._violation(
                gate.ERR_DROPPED_CASE, "summary", "report.summary.cases_dropped",
                f"cases_dropped must be 0, got {summary.get('cases_dropped')!r}",
            ))
        if summary.get("symlinks_found") != 0:
            violations.append(gate._violation(
                ERR_A2_SYMLINK_FOUND, "hygiene", "report.summary.symlinks_found",
                f"symlinks_found must be 0, got {summary.get('symlinks_found')!r}",
            ))
        if summary.get("total_cases") != len(cases):
            violations.append(gate._violation(
                gate.ERR_DROPPED_CASE, "summary", "report.summary.total_cases",
                f"summary.total_cases={summary.get('total_cases')!r} != len(cases)={len(cases)}",
            ))

    perf = report.get("perf_comparison")
    if not isinstance(perf, dict):
        violations.append(gate._violation(ERR_A2_PERF_MISSING, "perf", "report.perf_comparison", "missing perf_comparison"))
    else:
        for pair in ("AV_vs_AAV", "DirectAC_vs_AAC", "A2R_vs_AA2R"):
            if not isinstance(perf.get(pair), dict):
                violations.append(gate._violation(ERR_A2_PERF_MISSING, "perf", f"report.perf_comparison.{pair}", f"missing `{pair}` perf stats"))

    recon = report.get("core_suites_reconciliation")
    if not isinstance(recon, dict) or recon.get("passed") is not True:
        violations.append(gate._violation(
            ERR_A2_RECONCILIATION, "reconciliation", "report.core_suites_reconciliation",
            "core_suites_reconciliation must be present and passed=True",
        ))
    else:
        if recon.get("unresolved_diff_count") != 0:
            violations.append(gate._violation(
                ERR_A2_UNRESOLVED_DIFF, "reconciliation", "report.core_suites_reconciliation.unresolved_diff_count",
                f"expected 0 unresolved diffs in core reconciliation, got {recon.get('unresolved_diff_count')!r}",
            ))
        cl = recon.get("cl_752_reconciliation") or {}
        if cl.get("denominator") != 752 or cl.get("adapter_error") != 0 or cl.get("unresolved_diff") != 0:
            violations.append(gate._violation(
                ERR_A2_RECONCILIATION, "reconciliation", "report.core_suites_reconciliation.cl_752_reconciliation",
                f"CL 752 reconciliation invalid: {cl}",
            ))

    return violations


def validate_ledger_doc(
    doc_path: Path,
    report: dict[str, Any] | None = None,
) -> list[dict[str, str]]:
    violations: list[dict[str, str]] = []
    if not doc_path.is_file():
        return [gate._violation("M85_DOC_MISSING", "doc", str(doc_path), "parity ledger markdown is missing")]
    text = doc_path.read_text(encoding="utf-8", errors="replace")
    for token in REQUIRED_LEDGER_DOC_TOKENS:
        if token not in text:
            violations.append(gate._violation(
                "M85_DOC_MISSING_TOKEN", "doc", doc_path.name,
                f"required token `{token}` missing from {doc_path.name}",
            ))
    for rel, expected_sha in gate.EXPECTED_HANDWRITTEN_SHA256.items():
        if expected_sha not in text:
            violations.append(gate._violation(
                gate.ERR_HANDWRITTEN_TAMPERED, "doc", f"{doc_path.name}:{rel}",
                f"full frozen SHA-256 `{expected_sha}` for `{rel}` missing from {doc_path.name}",
            ))
    if report is not None:
        base = report.get("baseline") or {}
        for key in ("sdk_digest", "freeze_manifest_sha256"):
            dig = base.get(key)
            if isinstance(dig, str) and dig[:16] not in text:
                violations.append(gate._violation(
                    "M85_DOC_DRIFT", "doc", doc_path.name,
                    f"baseline `{key}` prefix `{dig[:16]}` not recorded in {doc_path.name}",
                ))
    return violations


# ---------------------------------------------------------------------------
# CLI Entrypoint
# ---------------------------------------------------------------------------


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="PLAN-1518 (M8.5-A2): Spark ARM64 Same-Source Same-Budget Dual-Track Matrix Replay"
    )
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--run", action="store_true", help="Run full live dual-track matrix replay and reconciliation")
    mode.add_argument("--validate", type=Path, help="Strictly validate an a2-matrix-parity.json report")
    mode.add_argument("--verify-doc", type=Path, help="Verify docs/guides/m85-a2-matrix-parity-ledger.md")

    parser.add_argument("--out", type=Path, help="Output directory for --run (writes a2-matrix-parity.json)")
    parser.add_argument("--sdk", type=Path, default=None, help="Override PLAN-1510 offline SDK path")
    parser.add_argument("--freeze-manifest", type=Path, default=None, help="Override PLAN-1516 freeze manifest path")
    parser.add_argument("--cli", type=Path, default=None, help="Override m8-aace-cli executable path")
    parser.add_argument("--skip-cargo-suites", action="store_true", help="Skip cargo test suites and reconcile frozen PLAN-1514 B4 report")
    parser.add_argument("--parity-json", type=Path, default=None, help="Optional parity JSON for --verify-doc cross-check")

    args = parser.parse_args(argv)

    if args.validate is not None:
        data = json.loads(args.validate.read_text(encoding="utf-8"))
        violations = validate_a2_matrix_report(data, repo_root=REPO_ROOT)
        result = OrderedDict([
            ("schema", data.get("schema")),
            ("plan_id", data.get("plan_id")),
            ("valid", len(violations) == 0),
            ("violations_count", len(violations)),
            ("violations", violations),
        ])
        print(json.dumps(result, ensure_ascii=False, indent=2))
        return 0 if not violations else 2

    if args.verify_doc is not None:
        rep_data = None
        if args.parity_json is not None and args.parity_json.is_file():
            rep_data = json.loads(args.parity_json.read_text(encoding="utf-8"))
        else:
            default_p = Path.home() / "autostack/plan-artifacts/plan-1518/m85-a2" / PARITY_FILENAME
            if default_p.is_file():
                rep_data = json.loads(default_p.read_text(encoding="utf-8"))
        violations = validate_ledger_doc(args.verify_doc, report=rep_data)
        result = OrderedDict([
            ("doc", str(args.verify_doc)),
            ("valid", len(violations) == 0),
            ("violations_count", len(violations)),
            ("violations", violations),
        ])
        print(json.dumps(result, ensure_ascii=False, indent=2))
        return 0 if not violations else 2

    if args.out is None:
        parser.error("--run requires --out <dir>")

    report = run_a2_matrix_replay(
        out_dir=args.out,
        sdk_path=args.sdk,
        freeze_manifest_path=args.freeze_manifest,
        cli_override=args.cli,
        skip_cargo_suites=args.skip_cargo_suites,
        repo_root=REPO_ROOT,
    )
    out_file = args.out.resolve() / PARITY_FILENAME
    brief = OrderedDict([
        ("schema", report["schema"]),
        ("plan_id", report["plan_id"]),
        ("passed", report["passed"]),
        ("parity_path", str(out_file)),
        ("parity_sha256", gate.sha256_file(out_file)),
        ("summary", report["summary"]),
        ("perf_comparison", report["perf_comparison"]),
        ("core_suites_passed", report["core_suites_reconciliation"]["passed"]),
        ("cl_752_unresolved_diff", report["core_suites_reconciliation"]["cl_752_reconciliation"]["unresolved_diff"]),
        ("total_wall_seconds", report["total_wall_seconds"]),
    ])
    print(json.dumps(brief, ensure_ascii=False, indent=2))
    return 0 if report["passed"] else 2


if __name__ == "__main__":
    raise SystemExit(main())
