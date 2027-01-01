#!/usr/bin/env python3
"""PLAN-1539 checked instance signature query, CTE evaluation admission,
host execution authority, dependency invalidation, and M9 first-batch joint
replay suite (V-01..V-05).

Modes:
  --self-test
      Verify frozen corpus fixtures, spans, SHA-256 digests, and offline
      bijection/type-boundary oracles with zero candidate invocations.
  --admit BIN --cli BIN --sdk DIR --out DIR
      Execute V-01..V-05 against THIS candidate's explicit AACE CLI & SDK.
"""
from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter
from typing import Any

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import m8_b4_safety_amp_verify as b4
import m8_sdk_package as sdk_pkg

LANGUAGE = ROOT / "crates/auto-lang/test/cases/language"
CORPUS_1364 = LANGUAGE / "15_generics/record-templates.case.ad"
CORPUS_1086 = LANGUAGE / "12_ownership/borrows-moves.case.ad"
CORPUS_1370 = LANGUAGE / "17_async/tasks-actors.case.ad"
DEFAULT_LINKER = Path(
    os.environ.get(
        "ACE_LINUX_ELF_LINKER",
        str(
            Path.home()
            / ".rustup/toolchains/stable-aarch64-unknown-linux-gnu/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
        ),
    )
)

# Frozen 6-version edit corpus from 6db5486f87 / ad2ea38388 / PLAN-1538
EDITS_1364: dict[str, tuple[int, str, tuple[tuple[int, int], ...], tuple[int | None, ...]]] = {
    "base": (
        582,
        "b06a09cbee3de21eddf2760f2fa9f4173161a8677f54024859fdae2104bc394e",
        ((453, 465), (478, 490), (503, 515)),
        (42, 43, 42),
    ),
    "shift": (
        583,
        "55ecd1eaf9e89e9170a3df23f580e5a1f67f4e9c10202d65469370a9e5f1567e",
        ((454, 466), (479, 491), (504, 516)),
        (42, 43, 42),
    ),
    "body": (
        586,
        "29e8e6ff7266a1d292bb98179727120778afa59c92f61f92d1b17258b0b05ee0",
        ((457, 469), (482, 494), (507, 519)),
        (43, 44, 43),
    ),
    "signature": (
        600,
        "5d3164f7eec96b06239f6ae81919a730849be3448e214038f97d4d0be950f588",
        ((462, 477), (490, 505), (518, 533)),
        (42, 43, 42),
    ),
    "missing": (
        575,
        "a525034be7c4387878b9a70bca2f395e968c3db2304831723da7e42006fa1a15",
        ((446, 458), (471, 483), (496, 508)),
        (None, None, None),
    ),
    "restore": (
        582,
        "b06a09cbee3de21eddf2760f2fa9f4173161a8677f54024859fdae2104bc394e",
        ((453, 465), (478, 490), (503, 515)),
        (42, 43, 42),
    ),
}
EDIT_ORDER = ("base", "shift", "body", "signature", "missing", "restore")
CALL_SUBST = ("Alpha,Beta", "Beta,Alpha", "Alpha,Beta")

LOCK_1370 = {
    "460": (
        "consumed-before-wait",
        "95c4063ae43ed6c648431befafc67229a2e47c4495790389fe1ee780a1302839",
        (93, 99),
    ),
    "470": (
        "capture-rejects",
        "13595db1090115b0d6eaef9b4fa1ed4eec9fdd32f0eddcf8d7a8b9aaa2e9982b",
        (130, 136),
    ),
}

SAMP_CTE = {
    "samp_cte_ok": b"fn main() int {\n    return 19 + 23\n}\n",
    "samp_cte_foreign": b'fn main() int {\n    print("forbidden")\n    return 42\n}\n',
    "samp_cte_fuel_loop": b"fn main() int {\n    var x = 0\n    for (true) { x = (x + 1) % 13 }\n    return x\n}\n",
}


def require(ok: bool, msg: str) -> None:
    if not ok:
        raise AssertionError(msg)


def sha256_bytes(data: bytes) -> str:
    return sha256(data).hexdigest()


def sha256_path(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def extract_1364_edits() -> dict[str, bytes]:
    raw = CORPUS_1364.read_bytes()
    block = raw.split(b'id: "av.parity.1364.multi-bound-alternating-instances"\n', 1)[1]
    base = block.split(b'### Auto\npath: "main.at"\n\n```auto\n', 1)[1].split(b"```\n", 1)[0]
    versions: dict[str, bytes] = {
        "base": base,
        "shift": base.replace(b"    let x", b"\n    let x", 1),
        "body": base.replace(b"a.first() + b.second()", b"a.first() + b.second() + 1", 1),
        "signature": (
            base.replace(b"b U)", b"b U, pad int)", 1)
            .replace(b"choose(a, b)", b"choose(a, b, 0)", 2)
            .replace(b"choose(b, a)", b"choose(b, a, 0)", 1)
        ),
        "missing": base.replace(b"type Beta as First, Second", b"type Beta as Second", 1),
    }
    versions["restore"] = versions["missing"].replace(
        b"type Beta as Second", b"type Beta as First, Second", 1
    )
    for name, (exp_len, exp_sha, exp_spans, _) in EDITS_1364.items():
        src = versions[name]
        require(len(src) == exp_len and src.endswith(b"\n"), f"1364 {name} len drift")
        require(sha256_bytes(src) == exp_sha, f"1364 {name} sha256 drift")
        for lo, hi in exp_spans:
            frag = src[lo:hi]
            require(
                frag.startswith(b"choose(") and frag.endswith(b")"),
                f"1364 {name} span {lo}..{hi}: {frag!r}",
            )
    return versions


def extract_1370() -> dict[str, bytes]:
    raw = CORPUS_1370.read_bytes()
    out: dict[str, bytes] = {}
    for key, (suffix, exp_sha, (lo, hi)) in LOCK_1370.items():
        tail = raw.split(f'id: "av.parity.1370.async-borrow-{suffix}"\n'.encode(), 1)[1]
        src = tail.split(b'### Auto\npath: "main.at"\n\n```auto\n', 1)[1].split(b"```\n", 1)[0]
        require(sha256_bytes(src) == exp_sha, f"1370 {key} sha drift")
        require(src[lo:hi] == b"size()", f"1370 {key} span {lo}..{hi}")
        out[key] = src
    return out


def write_project(proj_dir: Path, files: dict[str, bytes]) -> Path:
    proj_dir.mkdir(parents=True, exist_ok=True)
    for rel, content in files.items():
        p = proj_dir / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(content)
    return proj_dir


def resign_facts_page(page_text: str) -> str:
    idx = page_text.rfind("\nPAGE-DIGEST ")
    require(idx >= 0, "missing PAGE-DIGEST")
    payload = page_text[: idx + 1]
    digest = b4.blake3_hash(payload.encode("utf-8")).hex()
    return payload + f"PAGE-DIGEST {digest}\n"


def run_raw_aac(
    sdk: Path,
    proj_dir: Path,
    hir_mode: str,
    report_out: Path,
    *,
    inventory: str = "main",
    package: str = "app",
    abc_out: Path | None = None,
    extra_env: dict[str, str] | None = None,
) -> tuple[int, str, str]:
    aac_bin = sdk / "bin/aac1053-compile.exe"
    env = {
        "A2X_RT_BUDGET": "2199023255552",
        "AAC1047_STEPS": "200000000",
        "AAC1047_PROJECT": str(proj_dir),
        "AAC1047_PACKAGE": package,
        "AAC1047_SYS_TARGET": "Linux",
        "AAC1047_INVENTORY": inventory,
        "AAC1047_OUTPUT": str(report_out),
        "AAC1047_TYPED": "1",
        "AAC1047_HIR": hir_mode,
    }
    if abc_out is not None:
        env["AAC1055_ABC"] = str(abc_out)
    if extra_env:
        env.update(extra_env)
    proc = subprocess.run([str(aac_bin)], cwd=str(proj_dir), env=env, capture_output=True, text=True)
    text = report_out.read_text(encoding="utf-8") if report_out.is_file() else ""
    return proc.returncode, text, proc.stderr


def run_cte_query(
    cli: Path,
    sdk: Path,
    work_dir: Path,
    ops: list[dict[str, Any]],
    *,
    cte_cache_dir: Path | None = None,
    manifest: dict[str, Any],
) -> tuple[int, dict[str, Any]]:
    work_dir.mkdir(parents=True, exist_ok=True)
    req_path = work_dir / "request.json"
    req_path.write_text(json.dumps({"ops": ops}, indent=2), encoding="utf-8")
    cmd = [
        str(cli),
        "--ace-impl=auto",
        "cte-query",
        "--sdk-root",
        str(sdk),
        "--cache-dir",
        str(work_dir / "cli-cache"),
        "--request-json",
        str(req_path),
    ]
    if cte_cache_dir is not None:
        cmd.extend(["--cte-cache-dir", str(cte_cache_dir)])
    proc = subprocess.run(cmd, cwd=str(work_dir), capture_output=True, text=True)
    rec = json.loads(proc.stdout)
    require(rec["schema"] == "m8.aace-cli-receipt/1", f"bad receipt schema: {rec}")
    require(rec["ace_impl"] == "auto" and rec["sdk_probed"] is True, f"bad impl: {rec}")
    require(
        rec["race_invocations"] == 0 and rec["project_rs_invocations"] == 0,
        f"RACE fallback detected: {rec}",
    )
    require(rec["sdk_digest"] == manifest["sdk_digest"], "sdk_digest mismatch")
    return proc.returncode, rec


def run_aav_cte_direct(sdk: Path, abc: Path, fuel: int | None = None) -> dict[str, Any]:
    cmd = [str(sdk / "bin/aav"), "cte-eval", str(abc), "-", "strict"]
    if fuel is not None:
        cmd.append(str(fuel))
    proc = subprocess.run(cmd, capture_output=True, text=True)
    kv: dict[str, str] = {}
    for ln in proc.stdout.splitlines():
        if "=" in ln:
            k, v = ln.split("=", 1)
            kv[k.strip()] = v.strip()
    return {
        "exit_code": proc.returncode,
        "stdout": proc.stdout,
        "stderr": proc.stderr,
        "format": kv.get("FORMAT", ""),
        "status": kv.get("STATUS", ""),
        "code": kv.get("CODE", ""),
        "result": kv.get("RESULT", ""),
        "external_calls": int(kv.get("EXTERNAL_CALLS", "-1")),
        "steps": int(kv.get("STEPS", "-1")),
        "live_allocs": int(kv.get("LIVE_ALLOCS", "-1")),
    }


def check_v01(cli: Path, sdk: Path, out: Path, manifest: dict[str, Any], edits: dict[str, bytes]) -> dict[str, Any]:
    """V-01: Two real Auto readers (signature vs evaluate) on 1364 + single-change controls."""
    t0 = perf_counter()
    vdir = out / "v01"
    base_src = edits["base"]
    base_proj = write_project(vdir / "base", {"main.at": base_src})

    # 1. Read-only signature queries across all 3 callsites of 1364 base
    spans = EDITS_1364["base"][2]
    sig_ops = [
        {"kind": "signature", "project": str(base_proj), "module": "app.main", "span": [lo, hi]}
        for lo, hi in spans
    ]
    rc, rec = run_cte_query(cli, sdk, vdir / "sig_base", sig_ops, manifest=manifest)
    require(rc == 0 and rec["ok"] is True, f"v01 base sig failed: {rec}")
    cq = rec["cte_query"]
    require(cq["authority_stats"]["issued"] == 0, f"v01 signature issued permit! {cq['authority_stats']}")
    sres = cq["results"]
    require(len(sres) == 3, f"expected 3 sig results, got {len(sres)}")
    for idx, r in enumerate(sres):
        require(r["ok"] is True and r["status"] == "ANSWERED", f"v01 sig[{idx}] failed: {r}")
        require(r["grants_execution_permit"] is False and r["ct_executed"] is False, f"v01 permit/exec leak: {r}")
        require(r["aav_dispatches"] == 0 and r["exec_delta"] == 0 and r["publish_delta"] == 0, f"v01 exec leak: {r}")
        require(r["reads"] == ["site", "visibility", "signature"], f"v01 bad reads: {r['reads']}")
        require(r["decl"] == "choose" and r["subst"] == CALL_SUBST[idx], f"v01 bad subst[{idx}]: {r}")
        require(r["return_type"] == "int", f"v01 bad ret: {r}")
    require(sres[0]["sig_key"] == sres[2]["sig_key"] and sres[0]["sig_key"] != sres[1]["sig_key"], "v01 sig_key identity mismatch")

    # 2. Single-change controls on call 2 (Beta,Alpha, 478..490):
    # 2a. Broken/deleted choose body -> signature STILL readable, eval REJECTED (0 dispatch)
    bad_body_src = base_src.replace(b"return a.first() + b.second()", b"return missing_body_sym()    ")
    bad_body_proj = write_project(vdir / "bad_body", {"main.at": bad_body_src})
    # 2b. Broken Beta.first body -> signature STILL readable, eval REJECTED (0 dispatch)
    bad_bf_src = base_src.replace(b"return .n + 3", b"return miss_f")
    bad_bf_proj = write_project(vdir / "bad_bf", {"main.at": bad_bf_src})
    # 2c. Broken Alpha.second body -> signature STILL readable, eval REJECTED (0 dispatch)
    bad_as_src = base_src.replace(b"return 0", b"return m", 1)
    bad_as_proj = write_project(vdir / "bad_as", {"main.at": bad_as_src})
    # 2d. Impure effect (print inside choose) -> signature STILL readable, eval REJECTED (0 dispatch)
    impure_src = base_src.replace(
        b"    return a.first() + b.second()",
        b'    print("impure")\n    return a.first() + b.second()',
    )
    impure_span_lo = impure_src.index(b"choose(b, a)")
    impure_span = [impure_span_lo, impure_span_lo + len(b"choose(b, a)")]
    impure_proj = write_project(vdir / "impure", {"main.at": impure_src})
    # 2e. Deleted choose signature -> BOTH signature & eval REJECTED
    no_sig_src = base_src.replace(
        b"fn choose<T has First, U has Second>(a T, b U) int {\n    return a.first() + b.second()\n}\n",
        b"",
    )
    no_sig_lo = no_sig_src.index(b"choose(b, a)")
    no_sig_proj = write_project(vdir / "no_sig", {"main.at": no_sig_src})
    # 2f. Hidden callsite (call 2 removed) -> BOTH REJECTED
    hidden_src = base_src.replace(b"    let y = choose(b, a)\n", b"    let y = 43          \n")
    hidden_proj = write_project(vdir / "hidden", {"main.at": hidden_src})

    ctrl_ops = [
        # (sig ok, eval reject) pairs
        {"kind": "signature", "project": str(bad_body_proj), "module": "app.main", "span": [478, 490]},
        {"kind": "evaluate", "project": str(bad_body_proj), "module": "app.main", "span": [478, 490], "cold": True},
        {"kind": "signature", "project": str(bad_bf_proj), "module": "app.main", "span": [478, 490]},
        {"kind": "evaluate", "project": str(bad_bf_proj), "module": "app.main", "span": [478, 490], "cold": True},
        {"kind": "signature", "project": str(bad_as_proj), "module": "app.main", "span": [478, 490]},
        {"kind": "evaluate", "project": str(bad_as_proj), "module": "app.main", "span": [478, 490], "cold": True},
        {"kind": "signature", "project": str(impure_proj), "module": "app.main", "span": impure_span},
        {"kind": "evaluate", "project": str(impure_proj), "module": "app.main", "span": impure_span, "cold": True},
        # (both reject) controls
        {"kind": "signature", "project": str(no_sig_proj), "module": "app.main", "span": [no_sig_lo, no_sig_lo + 12]},
        {"kind": "evaluate", "project": str(no_sig_proj), "module": "app.main", "span": [no_sig_lo, no_sig_lo + 12], "cold": True},
        {"kind": "signature", "project": str(hidden_proj), "module": "app.main", "span": [478, 490]},
        {"kind": "evaluate", "project": str(hidden_proj), "module": "app.main", "span": [478, 490], "cold": True},
        {"kind": "signature", "project": str(base_proj), "module": "app.wrong", "span": [478, 490]},
        {"kind": "evaluate", "project": str(base_proj), "module": "app.wrong", "span": [478, 490], "cold": True},
        {"kind": "signature", "project": str(base_proj), "module": "app.main", "span": [478, 489]},
        {"kind": "evaluate", "project": str(base_proj), "module": "app.main", "span": [478, 489], "cold": True},
    ]
    _, crec = run_cte_query(cli, sdk, vdir / "controls", ctrl_ops, manifest=manifest)
    cres = crec["cte_query"]["results"]
    # First 4 pairs: signature ok (no exec/permit), eval rejected (0 dispatch)
    for pair_idx, label in enumerate(("deleted_body", "deleted_beta_first", "deleted_alpha_second", "impure_effect")):
        sr = cres[pair_idx * 2]
        er = cres[pair_idx * 2 + 1]
        require(
            sr["ok"] is True and sr["subst"] == "Beta,Alpha" and sr["grants_execution_permit"] is False and sr["ct_executed"] is False,
            f"v01 {label} sig should answer: {sr}",
        )
        require(
            er["ok"] is False and er["aav_dispatches"] == 0 and er["exec_delta"] == 0 and "value" not in er,
            f"v01 {label} eval must reject with 0 dispatch: {er}",
        )
    # Last 4 pairs: BOTH signature and eval rejected (0 dispatch)
    for pair_idx, label in enumerate(("deleted_signature", "hidden_call", "wrong_module", "forged_span")):
        sr = cres[8 + pair_idx * 2]
        er = cres[8 + pair_idx * 2 + 1]
        require(sr["ok"] is False and sr["grants_execution_permit"] is False and sr["ct_executed"] is False, f"v01 {label} sig must reject: {sr}")
        require(er["ok"] is False and er["aav_dispatches"] == 0 and er["exec_delta"] == 0, f"v01 {label} eval must reject: {er}")
    return {
        "passed": True,
        "elapsed_s": round(perf_counter() - t0, 3),
        "base_sig_keys": [r["sig_key"] for r in sres],
        "controls_verified": 8,
    }


def check_v02(cli: Path, sdk: Path, out: Path, manifest: dict[str, Any], edits: dict[str, bytes]) -> dict[str, Any]:
    """V-02: Real checked CTE eval (42/43/42 + different-value control), negative controls, and F-01/F-02 cold/warm type boundaries."""
    t0 = perf_counter()
    vdir = out / "v02"
    base_src = edits["base"]
    base_proj = write_project(vdir / "base", {"main.at": base_src})
    spans = EDITS_1364["base"][2]
    diff_src = base_src.replace(b"Beta { n: 40 }", b"Beta { n: 50 }")
    diff_proj = write_project(vdir / "diff_val", {"main.at": diff_src})
    ind_print_src = b'fn log_it() int { print("indirect"); return 3 }\n' + base_src.replace(b"return .n + 3", b"return .n + log_it()")
    ind_lo = ind_print_src.index(b"choose(b, a)")
    ind_proj = write_project(vdir / "ind_print", {"main.at": ind_print_src})

    def run_part_evals() -> list[int]:
        eval_ops = [
            {"kind": "evaluate", "project": str(base_proj), "module": "app.main", "span": [lo, hi], "expected_type": "int", "budget": 1, "cold": True}
            for lo, hi in spans
        ]
        rc, rec = run_cte_query(cli, sdk, vdir / "eval_base", eval_ops, manifest=manifest)
        require(rc == 0 and rec["ok"] is True, f"v02 base eval failed: {rec}")
        eres = rec["cte_query"]["results"]
        got_vals = [r["value"] for r in eres]
        require(got_vals == [42, 43, 42], f"v02 expected [42, 43, 42], got {got_vals}")
        for r in eres:
            require(r["entry_fn"] == "__aac_ct_eval" and r["external_calls"] == 0 and r["live_allocs"] == 0 and r["steps"] > 0, f"v02 bad exec: {r}")
            require(r["aav_tool_sha256"] == manifest["tools"]["aav"]["sha256"], "v02 wrong aav tool sha")
        return got_vals

    def run_part_main_and_diff() -> list[int]:
        run_proc = subprocess.run(
            [str(cli), "--ace-impl=auto", "run", "--sdk-root", str(sdk), "--cache-dir", str(vdir / "run-cache"), "--project", str(base_proj)],
            capture_output=True, text=True,
        )
        run_rec = json.loads(run_proc.stdout)
        require(run_proc.returncode == 0 and run_rec["aav_result"] == "i32:42", f"v02 main control failed: {run_rec}")
        rc_d, drec = run_cte_query(
            cli, sdk, vdir / "eval_diff",
            [{"kind": "evaluate", "project": str(diff_proj), "module": "app.main", "span": [lo, hi], "expected_type": "int", "budget": 1, "cold": True} for lo, hi in spans],
            manifest=manifest,
        )
        dvals = [r["value"] for r in drec["cte_query"]["results"]]
        require(rc_d == 0 and dvals == [42, 53, 42], f"v02 diff val failed: {drec}")
        return dvals

    def run_part_neg_controls() -> None:
        live_facts = vdir / "live_facts.txt"
        rc_f, _, _ = run_raw_aac(sdk, base_proj, "verify", vdir / "facts_rep.txt", extra_env={"AAC1538_FACTS_OUT": str(live_facts)})
        require(rc_f == 0 and live_facts.is_file(), "v02 failed to produce live checked facts page")
        live_text = live_facts.read_text(encoding="utf-8")

        del_dep_lines = [ln for ln in live_text.splitlines() if not (ln.startswith("POS-DEP I1 ") and "Beta.first" in ln)]
        del_dep_path = vdir / "facts_del_dep.txt"
        del_dep_path.write_text(resign_facts_page("\n".join(del_dep_lines) + "\n"), encoding="utf-8")

        inst_i1 = [ln for ln in live_text.splitlines() if ln.startswith("INSTANCE I1 ")][0]
        dup_owner_text = live_text.replace(inst_i1 + "\n", inst_i1 + "\n" + inst_i1 + "\n", 1)
        dup_owner_path = vdir / "facts_dup_owner.txt"
        dup_owner_path.write_text(resign_facts_page(dup_owner_text), encoding="utf-8")

        parts_i1 = inst_i1.split(" ")
        nosig_i1 = " ".join(parts_i1[:8] + ["0"] + parts_i1[9:])
        nosig_path = vdir / "facts_nosig.txt"
        nosig_path.write_text(resign_facts_page(live_text.replace(inst_i1, nosig_i1, 1)), encoding="utf-8")
        nobody_i1 = " ".join(parts_i1[:9] + ["0"] + parts_i1[10:])
        nobody_path = vdir / "facts_nobody.txt"
        nobody_path.write_text(resign_facts_page(live_text.replace(inst_i1, nobody_i1, 1)), encoding="utf-8")

        # Round-1 F-02 controls: P-02c (local reassign k=50), P-08b (field write b.n=50), P-08a (impure side_arg())
        base_str = base_src.decode("utf-8") if isinstance(base_src, bytes) else base_src
        p02c_src = base_str.replace(
            "    let b = Beta { n: 40 }\n",
            "    var k = 40\n    k = 50\n    let b = Beta { n: k }\n",
            1,
        )
        p02c_proj = write_project(vdir / "p02c_reassign", {"main.at": p02c_src.encode("utf-8")})
        p02c_lo = p02c_src.index("choose(b, a)")

        p08b_src = base_str.replace(
            "    let b = Beta { n: 40 }\n",
            "    var b = Beta { n: 40 }\n    b.n = 50\n",
            1,
        )
        p08b_proj = write_project(vdir / "p08b_field_write", {"main.at": p08b_src.encode("utf-8")})
        p08b_lo = p08b_src.index("choose(b, a)")

        p08a_src = (
            'fn side_arg() int {\n    print("arg-side")\n    return 40\n}\n\n'
            + base_str.replace("let b = Beta { n: 40 }", "let b = Beta { n: side_arg() }", 1)
        )
        p08a_proj = write_project(vdir / "p08a_impure_arg", {"main.at": p08a_src.encode("utf-8")})
        p08a_lo = p08a_src.index("choose(b, a)")

        neg_ops = [
            {"kind": "evaluate", "project": str(base_proj), "module": "app.main", "span": [478, 490], "facts_in": str(del_dep_path), "skip_live_diff": True, "cold": True},
            {"kind": "evaluate", "project": str(base_proj), "module": "app.main", "span": [478, 490], "facts_in": str(dup_owner_path), "skip_live_diff": True, "cold": True},
            {"kind": "evaluate", "project": str(base_proj), "module": "app.main", "span": [478, 490], "target": "Windows", "cold": True},
            {"kind": "evaluate", "project": str(base_proj), "module": "app.main", "span": [478, 490], "expected_type": "bool", "cold": True},
            {"kind": "evaluate", "project": str(ind_proj), "module": "app.main", "span": [ind_lo, ind_lo + 12], "cold": True},
            {"kind": "evaluate", "project": str(base_proj), "module": "app.main", "span": [478, 490], "facts_in": str(nosig_path), "skip_live_diff": True, "cold": True},
            {"kind": "evaluate", "project": str(base_proj), "module": "app.main", "span": [478, 490], "facts_in": str(nobody_path), "skip_live_diff": True, "cold": True},
            {"kind": "signature", "project": str(base_proj), "module": "app.main", "span": [478, 490], "facts_in": str(nobody_path)},
            {"kind": "signature", "project": str(base_proj), "module": "app.main", "span": [478, 490], "facts_in": str(nosig_path)},
            {"kind": "evaluate", "project": str(p02c_proj), "module": "app.main", "span": [p02c_lo, p02c_lo + 12], "cold": True},
            {"kind": "evaluate", "project": str(p08b_proj), "module": "app.main", "span": [p08b_lo, p08b_lo + 12], "cold": True},
            {"kind": "evaluate", "project": str(p08a_proj), "module": "app.main", "span": [p08a_lo, p08a_lo + 12], "cold": True},
        ]
        _, nrec = run_cte_query(cli, sdk, vdir / "neg_controls", neg_ops, manifest=manifest)
        nres = nrec["cte_query"]["results"]
        for i, label in enumerate(("del_dep", "dup_owner", "wrong_target", "wrong_type", "indirect_print", "missing_sig", "missing_body")):
            require(nres[i]["ok"] is False and nres[i]["aav_dispatches"] == 0 and "value" not in nres[i], f"v02 neg {label} accepted: {nres[i]}")
        require(nres[7]["ok"] is True and nres[7]["grants_execution_permit"] is False, f"v02 missing_body sig must answer: {nres[7]}")
        require(nres[8]["ok"] is False, f"v02 missing_sig sig must reject: {nres[8]}")
        require(nres[9]["ok"] is False and nres[9]["reason"] == "cte.arg-mutation-unsupported" and nres[9]["aav_dispatches"] == 0 and nres[9]["exec_delta"] == 0, f"v02 P-02c reassign must reject at admission: {nres[9]}")
        require(nres[10]["ok"] is False and nres[10]["reason"] == "cte.arg-mutation-unsupported" and nres[10]["aav_dispatches"] == 0 and nres[10]["exec_delta"] == 0, f"v02 P-08b field write must reject at admission: {nres[10]}")
        require(nres[11]["ok"] is False and nres[11]["reason"] == "cte.effect-not-pure" and nres[11]["aav_dispatches"] == 0 and nres[11]["exec_delta"] == 0, f"v02 P-08a impure arg must reject at admission: {nres[11]}")

    def run_part_boundaries() -> int:
        warm_cache = vdir / "warm_cache"
        warm_op = {"kind": "evaluate", "project": str(base_proj), "module": "app.main", "span": [478, 490], "expected_type": "int", "budget": 1, "operands": [43, 0]}
        rc_w0, wrec0 = run_cte_query(cli, sdk, vdir / "warm_seed", [warm_op], cte_cache_dir=warm_cache, manifest=manifest)
        require(rc_w0 == 0 and wrec0["cte_query"]["results"][0]["value"] == 43, f"v02 warm seed failed: {wrec0}")
        cache_files = sorted(warm_cache.glob("*.json"))
        require(len(cache_files) == 1, f"expected 1 warm cache file, got {cache_files}")
        before_sha = sha256_path(cache_files[0])

        bad_boundary_ops = [
            {**warm_op, "operands": [43, False]},
            {**warm_op, "operands": [43, 0.0]},
            {**warm_op, "operands": [43.0, 0]},
            {**warm_op, "budget": True},
            {**warm_op, "budget": 1.0},
            {**warm_op, "budget": 0},
            {**warm_op, "span": [478.0, 490]},
            {**warm_op, "span": [478, 490.0]},
            {**warm_op, "span": [False, 490]},
            {**warm_op, "span": [478]},
        ]
        cold_bad = [{**op, "cold": True} for op in bad_boundary_ops]
        _, cbrec = run_cte_query(cli, sdk, vdir / "cold_bounds", cold_bad, manifest=manifest)
        _, wbrec = run_cte_query(cli, sdk, vdir / "warm_bounds", bad_boundary_ops, cte_cache_dir=warm_cache, manifest=manifest)
        for i, (cr, wr) in enumerate(zip(cbrec["cte_query"]["results"], wbrec["cte_query"]["results"])):
            require(cr["ok"] is False and wr["ok"] is False, f"v02 boundary[{i}] accepted: cold={cr} warm={wr}")
            require(cr["reason"] == wr["reason"] and "value" not in cr and "value" not in wr, f"v02 boundary[{i}] drift: cold={cr} warm={wr}")
            require(cr["aav_dispatches"] == 0 and wr["aav_dispatches"] == 0, f"v02 boundary[{i}] dispatched!")
        require(sha256_path(cache_files[0]) == before_sha, "v02 warm cache mutated on boundary rejection!")
        rc_w1, wrec1 = run_cte_query(cli, sdk, vdir / "warm_reopen", [warm_op], cte_cache_dir=warm_cache, manifest=manifest)
        w1 = wrec1["cte_query"]["results"][0]
        require(rc_w1 == 0 and w1["value"] == 43 and w1["reused"] is True and w1["exec_delta"] == 0 and w1["hit_delta"] == 1, f"v02 warm reopen failed: {w1}")
        return len(bad_boundary_ops)

    with ThreadPoolExecutor(max_workers=4) as subpool:
        f_eval = subpool.submit(run_part_evals)
        f_diff = subpool.submit(run_part_main_and_diff)
        f_neg = subpool.submit(run_part_neg_controls)
        f_bnd = subpool.submit(run_part_boundaries)
        got_vals = f_eval.result()
        dvals = f_diff.result()
        f_neg.result()
        n_bounds = f_bnd.result()

    return {
        "passed": True,
        "elapsed_s": round(perf_counter() - t0, 3),
        "base_values": got_vals,
        "diff_values": dvals,
        "type_boundary_controls": n_bounds,
    }


def calibrate_foreign_abc_runtime(
    sdk: Path, manifest: dict[str, Any], abc_path: Path, work_dir: Path
) -> dict[str, Any]:
    """Build & run the EXACT `samp_cte_foreign` ABC on the runtime ELF executor
    with its declared platform I/O capabilities (`ac.runtime.text.v1`,
    `platform.io.stdout`, `platform.io.write`) to prove the foreign `print`
    call truly dispatches and writes `forbidden` when external calls are allowed."""
    abc_bytes = abc_path.read_bytes()
    mir_schema, mode, abi, execution = b4._route_abc_profile(abc_bytes)
    caps = ["ac.runtime.text.v1", "platform.io.stdout", "platform.io.write"]
    abc_hash = b4.blake3_hash(abc_bytes)
    sdk_hash = b4.blake3_hash(manifest["sdk_digest"].encode("utf-8"))
    lang_nonce = int.from_bytes(abc_hash[:8], "little") | 1
    req = {
        "id": list(abc_hash[:16]),
        "mode": mode,
        "domains": {
            "build": b4.TARGET_TRIPLE,
            "host": b4.TARGET_TRIPLE,
            "target": b4.TARGET_TRIPLE,
            "abi": abi,
            "execution": execution,
        },
        "inputs": {
            "source": list(abc_hash),
            "grammar": list(b4.blake3_hash(manifest["frontend_digest"].encode("utf-8"))),
            "passes": list(b4.blake3_hash(manifest["tools"]["aac"]["sha256"].encode("utf-8"))),
            "stdlib": list(b4.blake3_hash(manifest["stdlib_digest"].encode("utf-8"))),
            "dependencies": list(sdk_hash),
        },
        "owner": "app.main",
        "mir_schema": mir_schema,
        "options": {"remaining_ms": 30000, "lang_nonce": lang_nonce},
        "capabilities": caps,
        "globals": [],
        "initializers": [],
    }
    meta = json.dumps(req, separators=(",", ":")).encode("utf-8")
    frame = b"AQ01" + len(meta).to_bytes(4, "little") + len(abc_bytes).to_bytes(4, "little") + b4._aq01_body_hash(meta, abc_bytes) + meta + abc_bytes
    proc = subprocess.run([str(sdk / "bin/ace-aac-bridge.exe"), "--worker"], input=frame, capture_output=True)
    require(proc.returncode == 0, f"calibration bridge failed: {proc.stderr.decode('utf-8', 'replace')}")
    resp = proc.stdout
    require(len(resp) >= 44 and resp[:4] == b"AR01", "calibration bad AR01")
    r_meta_len = int.from_bytes(resp[4:8], "little")
    r_meta = resp[44 : 44 + r_meta_len]
    r_pay = resp[44 + r_meta_len :]
    parsed = json.loads(r_meta.decode("utf-8"))
    outcome = parsed.get("outcome", {})
    require(outcome.get("status") == "objects", f"calibration bridge rejected: {outcome}")
    work_dir.mkdir(parents=True, exist_ok=True)
    objs: list[Path] = []
    rem = r_pay
    units = []
    for u in outcome["units"]:
        ulen = int(u["len"])
        units.append((u["symbol"], rem[:ulen]))
        rem = rem[ulen:]
    wrap = work_dir / "00-wrap.o"
    wrap.write_bytes(rem)
    objs.append(wrap)
    for idx, (_, obj) in enumerate(units, start=1):
        p = work_dir / f"{idx:02d}-unit.o"
        p.write_bytes(obj)
        objs.append(p)
    out_elf = work_dir / "cal_foreign.elf"
    rt = outcome.get("runtime", "none")
    link_cmd = [str(DEFAULT_LINKER), "--entry=_start", "-static", "--build-id=none", "--gc-sections", "-o", str(out_elf), *(str(p) for p in objs)]
    if rt == "collections":
        link_cmd.append(str(sdk / "lib/runtime-dev/libace_collections_runtime.a"))
    elif rt == "text":
        link_cmd.append(str(sdk / "lib/runtime-dev/libac_text_runtime.a"))
    lproc = subprocess.run(link_cmd, capture_output=True, text=True)
    require(lproc.returncode == 0, f"calibration link failed: {lproc.stderr}")
    out_elf.chmod(0o755)
    rproc = subprocess.run([str(out_elf)], env={}, capture_output=True, text=True)
    return {"exit_code": rproc.returncode, "stdout": rproc.stdout, "stderr": rproc.stderr, "abc_sha256": sha256_bytes(abc_bytes)}


def check_v03(cli: Path, sdk: Path, out: Path, manifest: dict[str, Any], edits: dict[str, bytes]) -> dict[str, Any]:
    """V-03: 3-point permission revocation + wrong-gen + over-budget + cancel + 3 strict AAV controls + foreign calibration."""
    t0 = perf_counter()
    vdir = out / "v03"
    base_proj = write_project(vdir / "base", {"main.at": edits["base"]})
    cache_dir = vdir / "perm_cache"
    base_op = {"kind": "evaluate", "project": str(base_proj), "module": "app.main", "span": [478, 490], "expected_type": "int", "budget": 1}

    # 1. Checkpoint 1 (pre-dispatch): revoke, wrong-gen, over-budget, cancel -> ZERO dispatch, ZERO publish
    c1_ops = [
        {**base_op, "permit_mode": "deny-before-dispatch"},
        {**base_op, "permit_mode": "wrong-gen"},
        {**base_op, "permit_mode": "over-budget"},
        {**base_op, "permit_mode": "cancel"},
    ]
    _, c1_rec = run_cte_query(cli, sdk, vdir / "ckpt1", c1_ops, cte_cache_dir=cache_dir, manifest=manifest)
    c1_res = c1_rec["cte_query"]["results"]
    expected_c1 = ("authority.revoked", "authority.published-gen-mismatch", "authority.exhausted", "authority.connection-invalidated")
    for r, exp_code in zip(c1_res, expected_c1):
        require(
            r["ok"] is False and r["reason"] == exp_code and r["exec_delta"] == 0 and r["aav_dispatches"] == 0 and r["publish_delta"] == 0,
            f"v03 ckpt1 mismatch ({exp_code}): {r}",
        )
    require(not list(cache_dir.glob("*.json")) if cache_dir.exists() else True, "v03 ckpt1 published a cache file!")

    # 2. Checkpoint 2 (post-execution, pre-publish): real exec_delta == 1, ZERO publish!
    _, c2_rec = run_cte_query(cli, sdk, vdir / "ckpt2", [{**base_op, "permit_mode": "revoke-before-publish"}], cte_cache_dir=cache_dir, manifest=manifest)
    c2 = c2_rec["cte_query"]["results"][0]
    require(
        c2["ok"] is False and c2["checkpoint"] == "post-exec-pre-publish" and c2["reason"] == "authority.revoked"
        and c2["exec_delta"] == 1 and c2["aav_dispatches"] == 1 and c2["publish_delta"] == 0,
        f"v03 ckpt2 failed: {c2}",
    )
    require(not list(cache_dir.glob("*.json")) if cache_dir.exists() else True, "v03 ckpt2 published after revocation!")

    # 3. Normal `allow` -> executes & publishes cleanly; verify ZERO permit stored in cache JSON!
    rc_ok, ok_rec = run_cte_query(cli, sdk, vdir / "allow", [{**base_op, "permit_mode": "allow"}], cte_cache_dir=cache_dir, manifest=manifest)
    ok_r = ok_rec["cte_query"]["results"][0]
    require(rc_ok == 0 and ok_r["value"] == 43 and ok_r["exec_delta"] == 1 and ok_r["publish_delta"] == 1, f"v03 allow failed: {ok_r}")
    cfiles = sorted(cache_dir.glob("*.json"))
    require(len(cfiles) == 1, f"v03 expected 1 cache file: {cfiles}")
    raw_cached = json.loads(cfiles[0].read_text(encoding="utf-8"))
    require("permit" not in raw_cached and "permit_id" not in raw_cached, f"permit leaked into cache: {raw_cached}")

    # 4. Checkpoint 3 (pre-cache-hit return): revoked permit MUST NOT return cached value!
    _, c3_rec = run_cte_query(cli, sdk, vdir / "ckpt3", [{**base_op, "permit_mode": "revoke-before-hit"}], cte_cache_dir=cache_dir, manifest=manifest)
    c3 = c3_rec["cte_query"]["results"][0]
    require(
        c3["ok"] is False and c3["checkpoint"] == "pre-cache-hit" and c3["reason"] == "authority.revoked"
        and "value" not in c3 and c3["hit_delta"] == 0 and c3["exec_delta"] == 0 and c3["publish_delta"] == 0,
        f"v03 ckpt3 failed: {c3}",
    )

    # 4b. Forged permit injected into persisted cache JSON -> rejected!
    forged_cache = vdir / "forged_cache"
    forged_cache.mkdir(parents=True, exist_ok=True)
    forged_data = dict(raw_cached, permit=999)
    (forged_cache / cfiles[0].name).write_text(json.dumps(forged_data), encoding="utf-8")
    _, frec = run_cte_query(cli, sdk, vdir / "forged_hit", [base_op], cte_cache_dir=forged_cache, manifest=manifest)
    fr = frec["cte_query"]["results"][0]
    require(fr["ok"] is False and fr["reason"] == "cte.cache-forged-permit", f"v03 forged permit not rejected: {fr}")

    # 5. Three strict AAV controls (1514) + runtime foreign-call calibration!
    ok_proj = write_project(vdir / "samp_cte_ok", {"main.at": SAMP_CTE["samp_cte_ok"]})
    for_proj = write_project(vdir / "samp_cte_foreign", {"main.at": SAMP_CTE["samp_cte_foreign"]})
    loop_proj = write_project(vdir / "samp_cte_fuel_loop", {"main.at": SAMP_CTE["samp_cte_fuel_loop"]})

    ok_abc = vdir / "ok.abc"
    for_abc = vdir / "for.abc"
    loop_abc = vdir / "loop.abc"
    for pdir, abc in ((ok_proj, ok_abc), (for_proj, for_abc), (loop_proj, loop_abc)):
        rc_m, mtxt, _ = run_raw_aac(sdk, pdir, "mir", abc.with_suffix(".mir.txt"), abc_out=abc)
        require(rc_m == 0 and not mtxt.lstrip().startswith("ERROR ") and abc.is_file(), f"v03 mir compile failed: {pdir}")

    # Calibration positive control: run the EXACT SAME `for.abc` on runtime ELF executor
    # with declared platform I/O caps -> ACTUALLY prints "forbidden" and exits 42!
    cal_rec = calibrate_foreign_abc_runtime(sdk, manifest, for_abc, vdir / "cal_runtime")
    require(
        cal_rec["exit_code"] == 42 and "forbidden" in cal_rec["stdout"],
        f"v03 foreign calibration failed: {cal_rec}",
    )

    aav_ok = run_aav_cte_direct(sdk, ok_abc)
    require(
        aav_ok["exit_code"] == 0 and aav_ok["format"] == "AR01" and aav_ok["status"] == "OK"
        and aav_ok["code"] == "ok" and aav_ok["result"] == "i32:42"
        and aav_ok["external_calls"] == 0 and aav_ok["live_allocs"] == 0 and aav_ok["steps"] > 0,
        f"v03 samp_cte_ok failed: {aav_ok}",
    )
    aav_for = run_aav_cte_direct(sdk, for_abc)
    require(
        aav_for["exit_code"] == 3 and aav_for["format"] == "AR01" and aav_for["status"] == "REJECT"
        and aav_for["code"] == "cte.foreign-forbidden"
        and aav_for["external_calls"] == 0 and aav_for["live_allocs"] == 0
        and all(ln != "forbidden" for ln in aav_for["stdout"].splitlines())
        and "forbidden" not in aav_for["stderr"],
        f"v03 samp_cte_foreign failed: {aav_for}",
    )
    aav_loop = run_aav_cte_direct(sdk, loop_abc, fuel=2000)
    require(
        aav_loop["exit_code"] == 2 and aav_loop["format"] == "AR01" and aav_loop["status"] == "TRAP"
        and aav_loop["code"] == "av.resource.instr-steps"
        and aav_loop["external_calls"] == 0 and aav_loop["live_allocs"] == 0,
        f"v03 samp_cte_fuel_loop failed: {aav_loop}",
    )

    # 6. Normal `check` and default RACE non-interference (0 implicit CTE, 0 AACE probing in RACE)
    race_chk = subprocess.run([str(cli), "check", "--project", str(ok_proj)], capture_output=True, text=True)
    race_rec = json.loads(race_chk.stdout)
    require(
        race_chk.returncode == 0 and race_rec["ace_impl"] == "rust" and race_rec["sdk_probed"] is False
        and race_rec["aace_invocations"] == 0 and race_rec["race_invocations"] == 1,
        f"v03 default RACE check drifted: {race_rec}",
    )
    race_cte = subprocess.run([str(cli), "cte-query"], capture_output=True, text=True)
    race_cte_rec = json.loads(race_cte.stdout)
    require(
        race_cte.returncode == 2 and race_cte_rec["sdk_probed"] is False and race_cte_rec["aace_invocations"] == 0,
        f"v03 default RACE cte-query probed SDK: {race_cte_rec}",
    )

    return {
        "passed": True,
        "elapsed_s": round(perf_counter() - t0, 3),
        "foreign_calibration_abc_sha256": cal_rec["abc_sha256"],
        "foreign_calibration_stdout": cal_rec["stdout"].strip(),
        "aav_ok_steps": aav_ok["steps"],
        "aav_foreign_steps": aav_for["steps"],
        "aav_loop_steps": aav_loop["steps"],
    }


def check_v04(cli: Path, sdk: Path, out: Path, manifest: dict[str, Any], edits: dict[str, bytes]) -> dict[str, Any]:
    """V-04: 6 edit versions x 3 modes (continuous edit, fresh-process reopen, cold build = 18 groups) + tamper/blocked-publish preservation."""
    t0 = perf_counter()
    vdir = out / "v04"
    proj_dirs = {ver: write_project(vdir / f"proj_{ver}", {"main.at": edits[ver]}) for ver in EDIT_ORDER}

    def ops_for(ver: str, *, cold: bool = False) -> list[dict[str, Any]]:
        spans = EDITS_1364[ver][2]
        return [
            {
                "kind": "evaluate",
                "project": str(proj_dirs[ver]),
                "module": "app.main",
                "span": [lo, hi],
                "expected_type": "int",
                "budget": 1,
                "cold": cold,
            }
            for lo, hi in spans
        ]

    # Run continuous (1 process), sequential reopen (6 processes), and independent cold (6 parallel processes) concurrently!
    cont_cache = vdir / "cont_cache"
    reopen_cache = vdir / "reopen_cache"
    all_cont_ops = [op for ver in EDIT_ORDER for op in ops_for(ver, cold=False)]

    def run_continuous() -> dict[str, list[dict[str, Any]]]:
        _, cont_rec = run_cte_query(cli, sdk, vdir / "continuous", all_cont_ops, cte_cache_dir=cont_cache, manifest=manifest)
        cont_res = cont_rec["cte_query"]["results"]
        return {ver: cont_res[i * 3 : (i + 1) * 3] for i, ver in enumerate(EDIT_ORDER)}

    def run_reopen() -> dict[str, list[dict[str, Any]]]:
        out_map: dict[str, list[dict[str, Any]]] = {}
        for ver in EDIT_ORDER:
            _, rrec = run_cte_query(cli, sdk, vdir / f"reopen_{ver}", ops_for(ver, cold=False), cte_cache_dir=reopen_cache, manifest=manifest)
            out_map[ver] = rrec["cte_query"]["results"]
        return out_map

    def run_cold_one(ver: str) -> tuple[str, list[dict[str, Any]]]:
        _, crec = run_cte_query(cli, sdk, vdir / f"cold_{ver}", ops_for(ver, cold=True), manifest=manifest)
        return ver, crec["cte_query"]["results"]

    def run_missing_diag() -> None:
        miss_diag = vdir / "missing_diag.txt"
        run_raw_aac(sdk, proj_dirs["missing"], "verify", vdir / "miss_rep.txt", extra_env={"AAC1538_DIAG_OUT": str(miss_diag)})
        miss_lines = miss_diag.read_text(encoding="utf-8").splitlines()
        s1_conflicts = [ln for ln in miss_lines if ln.startswith("SLOT S1 ") and " conflict " in ln]
        other_conflicts = [ln for ln in miss_lines if ln.startswith("SLOT ") and not ln.startswith("SLOT S1 ") and " conflict " in ln]
        require(len(s1_conflicts) == 1 and len(other_conflicts) == 0, f"v04 missing conflict scope wrong: s1={s1_conflicts} other={other_conflicts}")

    def run_tamper_and_block() -> None:
        tamper_cache = vdir / "tamper_cache"
        base_op2 = ops_for("base", cold=False)[1]
        body_op2 = ops_for("body", cold=False)[1]
        rc_s, _ = run_cte_query(cli, sdk, vdir / "tamper_seed", [base_op2], cte_cache_dir=tamper_cache, manifest=manifest)
        require(rc_s == 0, "v04 tamper seed failed")
        cfile = sorted(tamper_cache.glob("*.json"))[0]
        good_bytes = cfile.read_bytes()
        good_sha = sha256_bytes(good_bytes)
        _, brec = run_cte_query(cli, sdk, vdir / "blocked_pub", [{**body_op2, "block_publish": True}], cte_cache_dir=tamper_cache, manifest=manifest)
        br = brec["cte_query"]["results"][0]
        require(br["ok"] is False and br["reason"] == "cte.publish-blocked" and br["exec_delta"] == 1 and br["publish_delta"] == 0, f"v04 blocked publish failed: {br}")
        require(sha256_path(cfile) == good_sha, "v04 blocked publish corrupted existing page!")
        # Round-1 F-01 tamper controls: result_int=999 (P-01b), result_int=null+abc_sha256 (P-08c), abc_sha256-only, result_val+result_int
        for label, mutator, expect_reasons in (
            ("p01b_result_int_only", lambda o: o.update({"result_int": 999}), ("cte.cache-corrupt", "cte.cache-checksum-mismatch")),
            ("p08c_null_int_and_abc", lambda o: o.update({"result_int": None, "abc_sha256": "deadbeef" * 8}), ("cte.cache-corrupt", "cte.cache-checksum-mismatch")),
            ("abc_sha256_only", lambda o: o.update({"abc_sha256": "0" * 64}), ("cte.cache-checksum-mismatch",)),
            ("result_val_and_int", lambda o: o.update({"result_val": "999", "result_int": 999}), ("cte.cache-checksum-mismatch",)),
        ):
            tampered_obj = json.loads(good_bytes.decode("utf-8"))
            mutator(tampered_obj)
            cfile.write_text(json.dumps(tampered_obj), encoding="utf-8")
            _, trec = run_cte_query(cli, sdk, vdir / f"tamper_{label}", [base_op2], cte_cache_dir=tamper_cache, manifest=manifest)
            tr = trec["cte_query"]["results"][0]
            require(
                tr["ok"] is False
                and tr["reason"] in expect_reasons
                and tr["hit_delta"] == 0
                and tr["aav_dispatches"] == 0
                and "value" not in tr,
                f"v04 tamper {label} not rejected: {tr}",
            )
        cfile.write_bytes(good_bytes)
        rc_r1, rrec1 = run_cte_query(cli, sdk, vdir / "tamper_recover", [base_op2], cte_cache_dir=tamper_cache, manifest=manifest)
        r1 = rrec1["cte_query"]["results"][0]
        require(rc_r1 == 0 and r1["value"] == 43 and r1["reused"] is True and r1["exec_delta"] == 0, f"v04 recover base failed: {r1}")
        rc_r2, rrec2 = run_cte_query(cli, sdk, vdir / "body_publish_ok", [body_op2], cte_cache_dir=tamper_cache, manifest=manifest)
        r2 = rrec2["cte_query"]["results"][0]
        require(rc_r2 == 0 and r2["value"] == 44 and r2["publish_delta"] == 1, f"v04 recover body publish failed: {r2}")

    def run_arg_dep_invalidation() -> None:
        # Round-1 F-02 P-08f: editing pure arg helper `arg_val()` 40 -> 50 MUST invalidate warm cache and return 53!
        base_src = (proj_dirs["base"] / "main.at").read_text(encoding="utf-8")
        arg40_src = (
            "fn arg_val() int {\n    return 40\n}\n\n"
            + base_src.replace("let b = Beta { n: 40 }", "let b = Beta { n: arg_val() }", 1)
        )
        arg50_src = arg40_src.replace("return 40", "return 50", 1)
        p40 = write_project(vdir / "p08f_arg40", {"main.at": arg40_src.encode("utf-8")})
        p50 = write_project(vdir / "p08f_arg50", {"main.at": arg50_src.encode("utf-8")})
        lo40 = arg40_src.index("choose(b, a)")
        lo50 = arg50_src.index("choose(b, a)")
        arg_cache = vdir / "p08f_cache"
        op40 = {"kind": "evaluate", "project": str(p40), "module": "app.main", "span": [lo40, lo40 + 12], "expected_type": "int", "budget": 1, "cold": False}
        op50 = {"kind": "evaluate", "project": str(p50), "module": "app.main", "span": [lo50, lo50 + 12], "expected_type": "int", "budget": 1, "cold": False}
        rc1, rec1 = run_cte_query(cli, sdk, vdir / "p08f_run1", [op40], cte_cache_dir=arg_cache, manifest=manifest)
        r1 = rec1["cte_query"]["results"][0]
        require(rc1 == 0 and r1["ok"] is True and r1["value"] == 43 and r1["exec_delta"] == 1 and r1["hit_delta"] == 0, f"v04 P-08f seed failed: {r1}")
        rc2, rec2 = run_cte_query(cli, sdk, vdir / "p08f_run2", [op40], cte_cache_dir=arg_cache, manifest=manifest)
        r2 = rec2["cte_query"]["results"][0]
        require(rc2 == 0 and r2["ok"] is True and r2["value"] == 43 and r2["reused"] is True and r2["exec_delta"] == 0 and r2["hit_delta"] == 1, f"v04 P-08f warm hit failed: {r2}")
        rc3, rec3 = run_cte_query(cli, sdk, vdir / "p08f_run3", [op50], cte_cache_dir=arg_cache, manifest=manifest)
        r3 = rec3["cte_query"]["results"][0]
        require(
            rc3 == 0
            and r3["ok"] is True
            and r3["value"] == 53
            and r3["exec_delta"] == 1
            and r3["hit_delta"] == 0
            and r3["dep_hash"] != r1["dep_hash"]
            and r3["value_key"] != r1["value_key"],
            f"v04 P-08f arg_val edit failed to invalidate: before={r1} after={r3}",
        )

    with ThreadPoolExecutor(max_workers=11) as subpool:
        f_cont = subpool.submit(run_continuous)
        f_reopen = subpool.submit(run_reopen)
        f_colds = [subpool.submit(run_cold_one, ver) for ver in EDIT_ORDER]
        f_miss = subpool.submit(run_missing_diag)
        f_tamp = subpool.submit(run_tamper_and_block)
        f_argdep = subpool.submit(run_arg_dep_invalidation)
        cont_by_ver = f_cont.result()
        reopen_by_ver = f_reopen.result()
        cold_by_ver = dict(f.result() for f in f_colds)
        f_miss.result()
        f_tamp.result()
        f_argdep.result()

    # Verify exact values and solve/exec/hit/publish/sig_hit deltas across all 18 groups!
    summary_18: dict[str, Any] = {}
    for ver in EDIT_ORDER:
        exp_vals = list(EDITS_1364[ver][3])
        exp_spans = [[lo, hi] for lo, hi in EDITS_1364[ver][2]]
        for mode_name, res_list in (("continuous", cont_by_ver[ver]), ("reopen", reopen_by_ver[ver]), ("cold", cold_by_ver[ver])):
            vals = [r.get("value") if r["ok"] else None for r in res_list]
            require(vals == exp_vals, f"v04 {ver}/{mode_name} values {vals} != {exp_vals}")
            if ver == "missing":
                for r in res_list:
                    require(r["ok"] is False and r["exec_delta"] == 0 and r["publish_delta"] == 0 and r["hit_delta"] == 0, f"v04 missing leak: {r}")
            else:
                require([r["site"] for r in res_list] == exp_spans, f"v04 {ver}/{mode_name} spans not rebound!")
                for r in res_list:
                    if r["hit_delta"] == 1:
                        require(r["exec_delta"] == 0 and r["aav_dispatches"] == 0, f"v04 hit executed! {r}")

        # Verify warm reuse semantics on continuous & reopen:
        for mode_name, res_list in (("continuous", cont_by_ver[ver]), ("reopen", reopen_by_ver[ver])):
            execs = [r["exec_delta"] for r in res_list]
            hits = [r["hit_delta"] for r in res_list]
            if ver == "base":
                require(execs == [1, 1, 0] and hits == [0, 0, 1], f"v04 base/{mode_name} deltas: exec={execs} hit={hits}")
            elif ver == "shift":
                # Position-independent value reuse: ALL 3 hit with exec_delta == 0, rebound to shifted spans!
                require(execs == [0, 0, 0] and hits == [1, 1, 1], f"v04 shift/{mode_name} must warm-hit: exec={execs} hit={hits}")
            elif ver == "body":
                # Signature preserved, value recomputed!
                require(execs == [1, 1, 0] and hits == [0, 0, 1], f"v04 body/{mode_name} deltas: exec={execs} hit={hits}")
                if mode_name == "continuous":
                    require([r["sig_hit_delta"] for r in res_list] == [1, 1, 1], f"v04 body must preserve sig_key: {res_list}")
            elif ver == "signature":
                # Signature changed -> new sig_key, recomputed!
                require(execs == [1, 1, 0] and hits == [0, 0, 1], f"v04 sig/{mode_name} deltas: exec={execs} hit={hits}")
                if mode_name == "continuous":
                    require(res_list[0]["sig_key"] != cont_by_ver["base"][0]["sig_key"], "v04 signature edit kept old sig_key!")
            elif ver == "restore":
                # Restores exact base values (warm-hits preserved base pages with 0 exec!)
                require(execs == [0, 0, 0] and hits == [1, 1, 1], f"v04 restore/{mode_name} must warm-hit: exec={execs} hit={hits}")

        # Cold build always executes cleanly on valid versions
        if ver != "missing":
            require([r["exec_delta"] for r in cold_by_ver[ver]] == [1, 1, 1], f"v04 cold/{ver} did not execute all 3")

        summary_18[ver] = {
            "values": exp_vals,
            "continuous_exec": [r["exec_delta"] for r in cont_by_ver[ver]],
            "reopen_exec": [r["exec_delta"] for r in reopen_by_ver[ver]],
            "cold_exec": [r["exec_delta"] for r in cold_by_ver[ver]],
        }

    return {
        "passed": True,
        "elapsed_s": round(perf_counter() - t0, 3),
        "groups": summary_18,
    }


def check_v05(admit: Path, cli: Path, sdk: Path, out: Path, manifest: dict[str, Any], trace_1533: Path | None = None) -> dict[str, Any]:
    """V-05: Joint 1533..1538 on THIS SAME candidate, passing 1536's real 460 s.abc directly into 1537."""
    t0 = perf_counter()
    vdir = out / "v05"
    vdir.mkdir(parents=True, exist_ok=True)
    py = sys.executable

    def run_sub(name: str, cmd: list[str]) -> tuple[str, float, str]:
        st = perf_counter()
        proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
        dt = round(perf_counter() - st, 3)
        if proc.returncode != 0:
            raise AssertionError(f"v05 upstream {name} failed (rc={proc.returncode}):\nSTDOUT:\n{proc.stdout[-1500:]}\nSTDERR:\n{proc.stderr[-1500:]}")
        return name, dt, proc.stdout

    # Run each upstream suite sequentially so none contend on CPU against their own <=10s checks!
    u1536_out = vdir / "u1536"
    u1537_out = vdir / "u1537"
    jobs: list[tuple[str, list[str]]] = []
    if trace_1533 is not None:
        require(trace_1533.is_file(), f"v05 --trace-1533 missing or not executable file: {trace_1533}")
        jobs.append((
            "1533",
            [py, "-B", "tests/m9/product/1533/replay.py", "--cli", str(cli), "--sdk", str(sdk), "--trace", str(trace_1533), "--out", str(vdir / "u1533"), "--linker", str(DEFAULT_LINKER)],
        ))
    jobs.extend([
        ("1534", [py, "-B", "tests/m9/product/1534/replay.py", "--cli", str(cli), "--sdk", str(sdk), "--out", str(vdir / "u1534"), "--linker", str(DEFAULT_LINKER)]),
        ("1535", [py, "-B", "tests/m9/product/1535/replay.py", "--cli", str(cli), "--sdk", str(sdk), "--out", str(vdir / "u1535")]),
        ("1536", [py, "-B", "tests/m9/product/1536/replay.py", "--admit", str(admit), "--cli", str(cli), "--sdk", str(sdk), "--out", str(u1536_out)]),
        ("1538", [py, "-B", "tests/m9/product/1538/replay.py", "--cli", str(cli), "--sdk", str(sdk), "--out", str(vdir / "u1538"), "--linker", str(DEFAULT_LINKER)]),
    ])
    timings: dict[str, float] = {}
    for name, cmd in jobs:
        _, dt, _ = run_sub(name, cmd)
        timings[name] = dt

    # Extract 1536's real 460 s.abc, verify SHA-256 and owner via m9_1536_abc, then hand directly to 1537!
    s1536 = json.loads((u1536_out / "summary.json").read_text(encoding="utf-8"))
    exp_460_sha = s1536["details"]["460"]["abc_sha256"]
    exp_460_bytes = s1536["details"]["460"]["abc_bytes"]
    abcs_460 = [p for p in sorted((u1536_out / "460").rglob("s.abc")) if sha256_path(p) == exp_460_sha]
    require(len(abcs_460) == 1, f"v05 expected exact 460 s.abc matching {exp_460_sha}, found {abcs_460}")
    abc_460 = abcs_460[0]
    require(abc_460.stat().st_size == exp_460_bytes, "v05 460 s.abc byte length mismatch")

    # Verify owner & value independently via m9_1536_abc
    adm_proc = subprocess.run([str(admit), str(abc_460), "42", "app.main"], capture_output=True, text=True)
    require(adm_proc.returncode == 0, f"v05 460 s.abc owner admit failed: {adm_proc.stdout} {adm_proc.stderr}")

    # Pass the EXACT 460 s.abc from 1536 into 1537/replay.py on THIS candidate's AAV & CLI!
    _, dt_1537, _ = run_sub(
        "1537",
        [
            py, "-B", "tests/m9/product/1537/replay.py",
            "--cli", str(cli), "--sdk", str(sdk),
            "--aav", str(sdk / "bin/aav"),
            "--abc", str(abc_460), "--out", str(u1537_out),
        ],
    )
    timings["1537"] = dt_1537

    return {
        "passed": True,
        "elapsed_s": round(perf_counter() - t0, 3),
        "abc_460_path": str(abc_460),
        "abc_460_sha256": exp_460_sha,
        "abc_460_bytes": exp_460_bytes,
        "upstream_timings_s": timings,
    }


def self_test() -> None:
    t0 = perf_counter()
    edits = extract_1364_edits()
    t1370 = extract_1370()
    require(len(edits) == 6 and len(t1370) == 2, "fixture count drift")
    # Verify bijection & ordered type-argument distinctness on 1364 base
    base = edits["base"]
    slices = [base[lo:hi].decode() for lo, hi in EDITS_1364["base"][2]]
    require(slices == ["choose(a, b)", "choose(b, a)", "choose(a, b)"], f"1364 call slices drift: {slices}")
    require(b"must-not-run" in t1370["470"] and b"must-not-run" not in t1370["460"], "1370 marker drift")
    print(json.dumps({
        "self_test": "pass",
        "elapsed_s": round(perf_counter() - t0, 4),
        "edits_1364": {k: sha256_bytes(v) for k, v in edits.items()},
        "cases_1370": {k: sha256_bytes(v) for k, v in t1370.items()},
    }, indent=2))


def run_candidate(args: argparse.Namespace) -> None:
    t0 = perf_counter()
    for p in (args.admit, args.cli, args.sdk, args.out):
        require(p.is_absolute(), f"absolute path required: {p}")
    require(args.admit.is_file() and args.cli.is_file() and args.sdk.is_dir(), "prepared admit/cli/sdk required")
    val = sdk_pkg.validate_sdk_dir(args.sdk)
    require(val["valid"], f"SDK validation failed: {val}")
    manifest = json.loads((args.sdk / "sdk-manifest.json").read_text(encoding="utf-8"))
    require(
        manifest["schema"] == "m8.aace-sdk/1"
        and manifest["frontend_mode"] == "generated-auto-av"
        and manifest["handwritten_syntax_files"] == 0
        and manifest["race_crates_count"] == 0,
        f"bad SDK manifest: {manifest}",
    )
    if args.out.exists():
        shutil.rmtree(args.out)
    args.out.mkdir(parents=True, exist_ok=True)
    edits = extract_1364_edits()

    results: dict[str, Any] = {}
    t_daily = perf_counter()
    with ThreadPoolExecutor(max_workers=4) as pool:
        futs = {
            "V-01": pool.submit(check_v01, args.cli, args.sdk, args.out, manifest, edits),
            "V-02": pool.submit(check_v02, args.cli, args.sdk, args.out, manifest, edits),
            "V-03": pool.submit(check_v03, args.cli, args.sdk, args.out, manifest, edits),
            "V-04": pool.submit(check_v04, args.cli, args.sdk, args.out, manifest, edits),
        }
        for key, fut in futs.items():
            results[key] = fut.result()
    daily_s = round(perf_counter() - t_daily, 3)
    if not args.skip_v05:
        trace_1533 = args.trace_1533
        if trace_1533 is None and os.environ.get("M9_1533_TRACE"):
            trace_1533 = Path(os.environ["M9_1533_TRACE"])
        results["V-05"] = check_v05(args.admit, args.cli, args.sdk, args.out, manifest, trace_1533=trace_1533)

    total_s = round(perf_counter() - t0, 3)
    summary = {
        "schema": "m9.plan-1539-replay/1",
        "passed": True,
        "daily_v01_v04_elapsed_s": daily_s,
        "total_elapsed_s": total_s,
        "sdk_digest": manifest["sdk_digest"],
        "cli_sha256": sha256_path(args.cli),
        "admit_sha256": sha256_path(args.admit),
        "aav_sha256": manifest["tools"]["aav"]["sha256"],
        "aac_sha256": manifest["tools"]["aac"]["sha256"],
        "results": results,
    }
    (args.out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(summary, indent=2))
    for k in ("V-01", "V-02", "V-03", "V-04"):
        require(results[k]["elapsed_s"] <= 10.0, f"{k} exceeded 10s budget: {results[k]['elapsed_s']}s")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--admit", type=Path)
    parser.add_argument("--cli", type=Path)
    parser.add_argument("--sdk", type=Path)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--trace-1533", type=Path, default=None, help="Prepared 1533 trace binary for V-05")
    parser.add_argument("--skip-v05", action="store_true", help="Run V-01..V-04 only (debugging)")
    args = parser.parse_args()
    if args.self_test:
        self_test()
    else:
        require(args.admit and args.cli and args.sdk and args.out, "provide --self-test or --admit --cli --sdk --out")
        run_candidate(args)


if __name__ == "__main__":
    main()
