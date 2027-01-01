#!/usr/bin/env python3
"""PLAN-1569 M9 type combinations, method-selection effects, and instance
dependency invalidation replay suite (V-01..V-04).

Modes:
  --self-test
      Verify frozen corpus fixtures, UTF-8 byte spans, and SHA-256 digests
      offline with zero candidate invocations.
  --cli BIN --sdk DIR --out DIR [--linker BIN]
      Execute V-01..V-04 against an explicit AACE CLI & SDK (`--ace-impl=auto`)
      plus default RACE non-interference verification.
"""
from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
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
CORPUS_REC = LANGUAGE / "15_generics/record-templates.case.ad"
CORPUS_ASYNC = LANGUAGE / "17_async/tasks-actors.case.ad"
DEFAULT_LINKER = Path(
    os.environ.get(
        "ACE_LINUX_ELF_LINKER",
        str(
            Path.home()
            / ".rustup/toolchains/stable-aarch64-unknown-linux-gnu/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
        ),
    )
)

# Frozen corpus SHA-256 locks (exact files from canonical language cases)
LOCK_1088: dict[str, dict[str, tuple[int, str]]] = {
    "av.parity.1088.generic-record-owner": {
        "main.at": (156, "5b8c146f7dcfd585c6d418bce871acb3a31cfd5763d4fa35894ab8ee9cb77870"),
    },
    "av.parity.1088.generic-inherited-bound": {
        "main.at": (173, "c0587fb14ab67f62520d93903dc5fd326bee25fa79f39da12c077675e26a7398"),
    },
    "av.parity.1088.generic-inherited-bound-unclaimed": {
        "main.at": (219, "1a6816fd9a82ca45ac13fc0ddbb8eb163484aabcada195729edde0e3fce7576c"),
    },
    "av.parity.1088.cross-module-record-template": {
        "main.at": (159, "9f184cb6e810d05a7b1496dab1b20430f5d3ff9156e3a405a7340e290fc0aafb"),
        "lib.at": (141, "32ccdbd2e23e2403316ce2d3883786e4e78dc176616e404f9c4b81f91e1b26ff"),
    },
}

LOCK_1364_BASE = (
    582,
    "b06a09cbee3de21eddf2760f2fa9f4173161a8677f54024859fdae2104bc394e",
    ((453, 465), (478, 490), (503, 515)),
)

LOCK_1370: dict[str, tuple[int, str, dict[str, tuple[int, int]]]] = {
    "av.parity.1370.async-generic-compose": (
        605,
        "78f0be5d0f2052906ec522e66f32b9a54f36f455dc26006c6dccefcd4a4f7418",
        {"sync": (454, 481), "async": (522, 561)},
    ),
    "av.parity.1370.async-generic-missing-bound": (
        346,
        "0fdcf926aa05c923d6d271608c0725fc971f8c2b2ff8721a8bd4649330597786",
        {"call": (291, 323), "arg2": (314, 322)},
    ),
}


def require(ok: bool, msg: str) -> None:
    if not ok:
        raise AssertionError(msg)


def sha256_bytes(data: bytes) -> str:
    return sha256(data).hexdigest()


def sha256_path(path: Path) -> str:
    return sha256_bytes(path.read_bytes())


def extract_case(corpus: Path, case_id: str) -> dict[str, bytes]:
    raw = corpus.read_bytes()
    block = raw.split(f'id: "{case_id}"\n'.encode(), 1)[1]
    next_case = block.find(b"\n## Case: ")
    if next_case >= 0:
        block = block[:next_case]
    files: dict[str, bytes] = {}
    first = block.split(b'### Auto\npath: "', 1)[1]
    pname = first.split(b'"\n', 1)[0].decode("utf-8")
    src = first.split(b"```auto\n", 1)[1].split(b"```\n", 1)[0]
    files[pname] = src
    rest = first.split(b"```\n", 1)[1]
    while b"\n#### " in rest:
        _, after = rest.split(b"\n#### ", 1)
        hdr, tail = after.split(b"\n", 1)
        name = hdr.decode("utf-8").strip()
        if name.endswith(".at"):
            code = tail.split(b"```auto\n", 1)[1].split(b"```\n", 1)[0]
            files[name] = code
            rest = tail.split(b"```\n", 1)[1]
        else:
            break
    return files


def load_frozen_fixtures() -> dict[str, Any]:
    cases_1088: dict[str, dict[str, bytes]] = {}
    for cid, expected in LOCK_1088.items():
        files = extract_case(CORPUS_REC, cid)
        require(set(files.keys()) == set(expected.keys()), f"1088 {cid} files drift: {files.keys()}")
        for fname, (elen, esha) in expected.items():
            data = files[fname]
            require(len(data) == elen and sha256_bytes(data) == esha, f"1088 {cid}/{fname} hash drift")
        cases_1088[cid] = files
    src525 = cases_1088["av.parity.1088.generic-inherited-bound-unclaimed"]["main.at"]
    require(src525[204:216] == b"get(Other())" and src525[208:215] == b"Other()", "1088 525 spans drift")

    src1364 = extract_case(CORPUS_REC, "av.parity.1364.multi-bound-alternating-instances")["main.at"]
    require(len(src1364) == LOCK_1364_BASE[0] and sha256_bytes(src1364) == LOCK_1364_BASE[1], "1364 hash drift")
    for lo, hi in LOCK_1364_BASE[2]:
        frag = src1364[lo:hi]
        require(frag.startswith(b"choose(") and frag.endswith(b")"), f"1364 span {lo}..{hi}: {frag!r}")

    cases_1370: dict[str, bytes] = {}
    for cid, (elen, esha, spans) in LOCK_1370.items():
        data = extract_case(CORPUS_ASYNC, cid)["main.at"]
        require(len(data) == elen and sha256_bytes(data) == esha, f"1370 {cid} hash drift")
        cases_1370[cid] = data
    s440 = cases_1370["av.parity.1370.async-generic-compose"]
    require(s440[454:481] == b"combine(Alpha(40), Beta(2))", "440 sync span drift")
    require(s440[522:561] == b"combine(Beta(mark(40)), Alpha(mark(2)))", "440 async span drift")
    s450 = cases_1370["av.parity.1370.async-generic-missing-bound"]
    require(s450[291:323] == b"combine(FirstOnly(40), Plain(2))" and s450[314:322] == b"Plain(2)", "450 span drift")

    # Derived 2-module same-name record fixtures (UTF-8 comment + owned Box<Str> vs scalar)
    v01_permod = {
        "common.at": b"pub spec Base { fn value() int }\npub type Box<T> { value T }\n",
        "mod_a.at": (
            "// 模块A：持有 Box<Str> 所有权字段\n"
            "use app.common.Base\n"
            "use app.common.Box\n"
            "pub type Item as Base {\n"
            "    boxed Box<Str>\n"
            "    fn value() int { return .boxed.value.len() }\n"
            "}\n"
            "fn get<T has Base>(x T) int { return x.value() }\n"
            "pub fn run_a() int {\n"
            '    let x = Item { boxed: Box<Str> { value: "abcd".clone() } }\n'
            '    let y = Item { boxed: Box<Str> { value: "efghij".clone() } }\n'
            "    return get<Item>(x) + get(y)\n"
            "}\n"
        ).encode("utf-8"),
        "mod_b.at": (
            "// 模块B：持有标量字段\n"
            "use app.common.Base\n"
            "pub type Item as Base {\n"
            "    n int\n"
            "    fn value() int { return .n }\n"
            "}\n"
            "fn get<T has Base>(x T) int { return x.value() }\n"
            "pub fn run_b() int {\n"
            "    let x = Item { n: 20 }\n"
            "    let y = Item { n: 12 }\n"
            "    return get<Item>(x) + get(y)\n"
            "}\n"
        ).encode("utf-8"),
        "main.at": b"use app.mod_a.run_a\nuse app.mod_b.run_b\nfn main() int { return run_a() + run_b() }\n",
    }
    v01_aliased = {
        "common.at": b"pub spec Base { fn value() int }\npub type Box<T> { value T }\n",
        "mod_a.at": (
            "use app.common.Base\n"
            "use app.common.Box\n"
            "pub type Item as Base {\n"
            "    boxed Box<Str>\n"
            "    fn value() int { return .boxed.value.len() }\n"
            "}\n"
        ).encode("utf-8"),
        "mod_b.at": (
            "use app.common.Base\n"
            "pub type Item as Base {\n"
            "    n int\n"
            "    fn value() int { return .n }\n"
            "}\n"
        ).encode("utf-8"),
        "main.at": (
            "// 同名记录经别名汇入同一泛型\n"
            "use app.common.Base\n"
            "use app.common.Box\n"
            "use app.mod_a.Item as OwnedItem\n"
            "use app.mod_b.Item as ScalarItem\n"
            "fn get<T has Base>(x T) int { return x.value() }\n"
            "fn main() int {\n"
            '    let a1 = OwnedItem { boxed: Box<Str> { value: "abcd".clone() } }\n'
            '    let a2 = OwnedItem { boxed: Box<Str> { value: "efghij".clone() } }\n'
            "    let b1 = ScalarItem { n: 20 }\n"
            "    let b2 = ScalarItem { n: 12 }\n"
            "    return get<OwnedItem>(a1) + get(a2) + get<ScalarItem>(b1) + get(b2)\n"
            "}\n"
        ).encode("utf-8"),
    }
    return {
        "1088": cases_1088,
        "1364_base": src1364,
        "1370": cases_1370,
        "v01_permod": v01_permod,
        "v01_aliased": v01_aliased,
    }


def parse_facts_page(text: str) -> dict[str, Any]:
    lines = [ln for ln in text.splitlines() if ln]
    require(bool(lines) and lines[0] == "HEADER aac.checked-instance-facts/1", f"bad facts header: {lines[:2]}")
    require(lines[-1].startswith("PAGE-DIGEST "), "missing PAGE-DIGEST")
    payload = "\n".join(lines[:-1]) + "\n"
    stated = lines[-1].split(" ", 1)[1]
    computed = b4.blake3_hash(payload.encode("utf-8")).hex()
    require(stated == computed, f"facts page digest mismatch: {stated} != {computed}")
    meta: dict[str, str] = {}
    records: dict[str, list[list[str]]] = {
        "SOURCE": [],
        "TEMPLATE": [],
        "INSTANCE": [],
        "CALLSITE": [],
        "SLOT": [],
        "EFFECT": [],
        "EFFECT-CHAIN": [],
        "CYCLE": [],
        "POS-DEP": [],
        "NEG-DEP": [],
        "RESOURCE-ACCESS": [],
        "RESOURCE-CONFLICT": [],
        "LAST-USE": [],
        "SUSPEND-FACT": [],
        "SUSPEND-STATUS": [],
    }
    for ln in lines[1:-1]:
        tag, _, rest = ln.partition(" ")
        if tag in records:
            records[tag].append(ln.split(" "))
        else:
            meta[tag] = rest
    return {"meta": meta, "records": records, "digest": stated, "raw": text}


def resign_facts_page(text: str) -> str:
    lines = [ln for ln in text.splitlines() if ln and not ln.startswith("PAGE-DIGEST ")]
    payload = "\n".join(lines) + "\n"
    digest = b4.blake3_hash(payload.encode("utf-8")).hex()
    return payload + f"PAGE-DIGEST {digest}\n"


def validate_sdk_and_cli(cli_path: Path, sdk_path: Path, linker_path: Path) -> dict[str, Any]:
    res = sdk_pkg.validate_sdk_dir(sdk_path)
    require(res["valid"], f"invalid SDK: {res}")
    manifest = json.loads((sdk_path / "sdk-manifest.json").read_bytes())
    require(
        manifest["target_triple"] == "aarch64-unknown-linux-gnu"
        and manifest["frontend_mode"] == "generated-auto-av"
        and manifest["handwritten_syntax_files"] == 0,
        "SDK must be generated-auto-av Spark ARM64",
    )
    for p in (cli_path, linker_path):
        require(p.is_file() and os.access(p, os.X_OK), f"missing executable: {p}")
    return {
        "sdk_digest": res["sdk_digest"],
        "sdk_version": manifest["sdk_version"],
        "sdk_manifest_sha256": sha256_path(sdk_path / "sdk-manifest.json"),
        "tool_sha256": {k: v["sha256"] for k, v in manifest["tools"].items()},
        "cli_sha256": sha256_path(cli_path),
        "linker_sha256": sha256_path(linker_path),
    }


def write_project(proj_dir: Path, files: dict[str, bytes]) -> Path:
    proj_dir.mkdir(parents=True, exist_ok=True)
    for rel, content in files.items():
        p = proj_dir / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(content)
    return proj_dir


def run_cli(
    cli_path: Path,
    sdk_path: Path,
    linker_path: Path,
    ident: dict[str, Any],
    cmd: str,
    proj: Path,
    work_dir: Path,
) -> tuple[int, dict[str, Any]]:
    work_dir.mkdir(parents=True, exist_ok=True)
    argv = [
        str(cli_path),
        "--ace-impl=auto",
        "--sdk-root",
        str(sdk_path),
        "--cache-dir",
        str(work_dir / "cache"),
        cmd,
        "--package",
        "app",
        "--project",
        str(proj),
    ]
    if cmd == "build":
        argv += ["--out", str(work_dir / "app.elf"), "--linker", str(linker_path)]
    elif cmd == "emit-rust":
        argv += ["--out-dir", str(work_dir / "rust_out")]
    proc = subprocess.run(argv, cwd=proj, env={}, capture_output=True, text=True, timeout=9)
    receipt = json.loads(proc.stdout)
    require(
        receipt["schema"] == "m8.aace-cli-receipt/1"
        and receipt["command"] == cmd
        and receipt["ace_impl"] == "auto"
        and receipt["origin"] == "cli_flag"
        and receipt["sdk_probed"] is True
        and receipt["race_invocations"] == 0
        and receipt["project_rs_invocations"] == 0
        and receipt["sdk_digest"] == ident["sdk_digest"]
        and receipt["tool_sha256"] == ident["tool_sha256"],
        f"CLI identity mismatch for {cmd}: {receipt}",
    )
    return proc.returncode, receipt


def run_cte_query(
    cli_path: Path,
    sdk_path: Path,
    ident: dict[str, Any],
    work_dir: Path,
    ops: list[dict[str, Any]],
    *,
    cte_cache_dir: Path | None = None,
) -> tuple[int, dict[str, Any]]:
    work_dir.mkdir(parents=True, exist_ok=True)
    req_path = work_dir / "request.json"
    req_path.write_text(json.dumps({"ops": ops}, indent=2), encoding="utf-8")
    argv = [
        str(cli_path),
        "--ace-impl=auto",
        "cte-query",
        "--sdk-root",
        str(sdk_path),
        "--cache-dir",
        str(work_dir / "cli-cache"),
        "--request-json",
        str(req_path),
    ]
    if cte_cache_dir is not None:
        argv += ["--cte-cache-dir", str(cte_cache_dir)]
    proc = subprocess.run(argv, cwd=work_dir, capture_output=True, text=True, timeout=9)
    rec = json.loads(proc.stdout)
    require(
        rec["schema"] == "m8.aace-cli-receipt/1"
        and rec["ace_impl"] == "auto"
        and rec["sdk_probed"] is True
        and rec["race_invocations"] == 0
        and rec["project_rs_invocations"] == 0
        and rec["sdk_digest"] == ident["sdk_digest"],
        f"CTE query identity mismatch: {rec}",
    )
    return proc.returncode, rec


def run_aac_facts(
    sdk_path: Path,
    proj: Path,
    inventory: list[str],
    work_dir: Path,
    *,
    hir_mode: str = "mir",
    facts_out: Path | None = None,
    diag_out: Path | None = None,
    facts_in: Path | None = None,
    gen: int | None = None,
    min_gen: int | None = None,
) -> tuple[str, Path]:
    work_dir.mkdir(parents=True, exist_ok=True)
    report_path = work_dir / "report.txt"
    abc_path = work_dir / "s.abc"
    if abc_path.exists():
        abc_path.unlink()
    env = {
        "A2X_RT_BUDGET": "2199023255552",
        "AAC1047_STEPS": "200000000",
        "AAC1047_PROJECT": str(proj),
        "AAC1047_PACKAGE": "app",
        "AAC1047_SYS_TARGET": "Linux",
        "AAC1047_INVENTORY": "\n".join(inventory),
        "AAC1047_OUTPUT": str(report_path),
        "AAC1047_TYPED": "1",
        "AAC1047_HIR": hir_mode,
        "AAC1055_ABC": str(abc_path),
    }
    if facts_out is not None:
        env["AAC1538_FACTS_OUT"] = str(facts_out)
        env["AAC1538_FACTS_STAGED"] = str(work_dir / "facts.stage")
    if diag_out is not None:
        env["AAC1538_DIAG_OUT"] = str(diag_out)
    if facts_in is not None:
        env["AAC1538_FACTS_IN"] = str(facts_in)
    if gen is not None:
        env["AAC1538_GEN"] = str(gen)
    if min_gen is not None:
        env["AAC1538_MIN_GEN"] = str(min_gen)
    proc = subprocess.run([str(sdk_path / "bin/aac1053-compile.exe")], cwd=proj, env=env, capture_output=True, text=True, timeout=9)
    require(proc.returncode == 0, f"aac exited {proc.returncode}: {proc.stderr}")
    return report_path.read_text(encoding="utf-8"), abc_path


def admit_facts(
    sdk_path: Path,
    proj: Path,
    inventory: list[str],
    work_dir: Path,
    facts_path: Path,
    *,
    min_gen: int | None = None,
) -> str:
    rep, abc = run_aac_facts(sdk_path, proj, inventory, work_dir, hir_mode="admit-checked-facts", facts_in=facts_path, min_gen=min_gen)
    require(not abc.exists(), f"admit-checked-facts emitted unexpected ABC: {abc}")
    return rep.strip()


def run_aav_direct(sdk_path: Path, abc_path: Path, fuel: int = 20000000) -> dict[str, Any]:
    proc = subprocess.run([str(sdk_path / "bin/aav"), str(abc_path), "-", str(fuel)], env={}, capture_output=True, text=True, timeout=9)
    b4.assert_zero_mn_coll_leaks(proc.stderr, "aav")
    kv: dict[str, str] = {}
    prog_lines: list[str] = []
    for ln in proc.stdout.splitlines():
        if ln.startswith(("STATUS=", "CODE=", "RESULT=", "STEPS=", "LIVE_ALLOCS=")):
            k, v = ln.split("=", 1)
            kv[k] = v
        else:
            prog_lines.append(ln)
    return {
        "exit_code": proc.returncode,
        "program_stdout": prog_lines,
        "status": kv.get("STATUS", ""),
        "code": kv.get("CODE", ""),
        "result": kv.get("RESULT", ""),
        "steps": int(kv.get("STEPS", "0")),
        "live_allocs": int(kv.get("LIVE_ALLOCS", "-1")),
    }


def find_span(data: bytes, needle: bytes) -> list[int]:
    lo = data.index(needle)
    return [lo, lo + len(needle)]


# ---------------------------------------------------------------------------
# V-01: 1088 (510, 515, 535, 525) + 2-module same-name record (owned vs scalar)
# ---------------------------------------------------------------------------

def run_v01(cli: Path, sdk: Path, linker: Path, ident: dict[str, Any], root: Path, fx: dict[str, Any]) -> dict[str, Any]:
    t0 = perf_counter()
    vdir = root / "v01"

    def part_orig_one(short: str, cid: str) -> tuple[str, dict[str, Any]]:
        files = fx["1088"][cid]
        pdir = write_project(vdir / f"c{short}", files)
        inv = ["main"] + [Path(k).stem for k in files if k != "main.at"]
        rc_r, jr = run_cli(cli, sdk, linker, ident, "run", pdir, vdir / f"c{short}_run")
        require(rc_r == 0 and jr["ok"] and jr["aav_status"] == "OK" and jr["aav_result"] == "i32:42" and jr["aav_live_allocs"] == 0, f"1088 {short} run: {jr}")
        rc_b, jb = run_cli(cli, sdk, linker, ident, "build", pdir, vdir / f"c{short}_build")
        elf = vdir / f"c{short}_build/app.elf"
        require(rc_b == 0 and jb["ok"] and elf.is_file(), f"1088 {short} build: {jb}")
        ep = subprocess.run([str(elf)], env={}, capture_output=True, text=True, timeout=5)
        require(ep.returncode == 42, f"1088 {short} elf exit {ep.returncode}")
        rc_e, je = run_cli(cli, sdk, linker, ident, "emit-rust", pdir, vdir / f"c{short}_er")
        aa2r_stage = "emitted" if rc_e == 0 else je.get("error", {}).get("code", "rejected")
        fpath = vdir / f"c{short}.facts"
        rep, abc = run_aac_facts(sdk, pdir, inv, vdir / f"c{short}_aac", facts_out=fpath, gen=1)
        require(not rep.startswith("ERROR ") and abc.is_file(), f"1088 {short} facts failed: {rep}")
        fp = parse_facts_page(fpath.read_text(encoding="utf-8"))
        require(fp["meta"]["CLASS"] == "published" and fp["meta"]["EVALUABLE"] == "true", f"1088 {short} meta: {fp['meta']}")
        require(len(fp["records"]["NEG-DEP"]) == 0, f"1088 {short} unexpected NEG-DEP: {fp['records']['NEG-DEP']}")
        require(admit_facts(sdk, pdir, inv, vdir / f"c{short}_admit", fpath, min_gen=1) == "ADMITTED aac.checked-instance-facts/1", f"1088 {short} admit failed")
        return short, {"aav": "i32:42", "native_exit": 42, "aa2r_stage": aa2r_stage, "instances": len(fp["records"]["INSTANCE"])}

    def part_525() -> None:
        p525 = write_project(vdir / "c525", fx["1088"]["av.parity.1088.generic-inherited-bound-unclaimed"])
        for lane in ("check", "run", "build", "emit-rust"):
            w = vdir / f"c525_{lane}"
            rc, rec = run_cli(cli, sdk, linker, ident, lane, p525, w)
            require(rc == 1 and not rec["ok"] and rec["verdict"] == "diagnostics", f"525 {lane}: {rec}")
            d0 = rec["diagnostics"][0]
            require(
                d0["code"] == "source.instances-bound"
                and d0["stage"] == "resolve"
                and d0["location"] == "module=0 span=204..216"
                and "`Other` does not satisfy `Base` (slot 1, arg 0 208..215)" in d0["message"],
                f"525 {lane} diag: {d0}",
            )
            require(not (w / "app.elf").exists() and not (w / "rust_out/src/main.rs").exists(), f"525 {lane} emitted artifact")

    def part_permod() -> list[int]:
        pm_files = fx["v01_permod"]
        pm_inv = ["main", "common", "mod_a", "mod_b"]
        pm_proj = write_project(vdir / "permod", pm_files)
        rc_pm, j_pm = run_cli(cli, sdk, linker, ident, "run", pm_proj, vdir / "permod_run")
        require(rc_pm == 0 and j_pm["ok"] and j_pm["aav_result"] == "i32:42" and j_pm["aav_live_allocs"] == 0, f"permod run: {j_pm}")
        rc_pmb, j_pmb = run_cli(cli, sdk, linker, ident, "build", pm_proj, vdir / "permod_build")
        require(rc_pmb == 0 and j_pmb["ok"], f"permod build: {j_pmb}")
        require(subprocess.run([str(vdir / "permod_build/app.elf")], env={}, capture_output=True, timeout=5).returncode == 42, "permod elf != 42")

        pm_facts = vdir / "permod.facts"
        rep_pm, _ = run_aac_facts(sdk, pm_proj, pm_inv, vdir / "permod_aac", facts_out=pm_facts, gen=1)
        require(not rep_pm.startswith("ERROR "), f"permod facts: {rep_pm}")
        pm_good_bytes = pm_facts.read_bytes()
        pm_good_ino = pm_facts.stat().st_ino
        pmp = parse_facts_page(pm_facts.read_text(encoding="utf-8"))
        require(len(pmp["records"]["INSTANCE"]) == 2 and len(pmp["records"]["CALLSITE"]) == 4, f"permod inst/site count: {pmp['records']['INSTANCE']}")
        require({r[3] for r in pmp["records"]["INSTANCE"]} == {"app.mod_a", "app.mod_b"}, "permod decl modules")
        require(len({r[7] for r in pmp["records"]["INSTANCE"]}) == 2, "permod logical_id collision")
        require(admit_facts(sdk, pm_proj, pm_inv, vdir / "permod_admit", pm_facts, min_gen=1) == "ADMITTED aac.checked-instance-facts/1", "permod admit")

        ma, mb = pm_files["mod_a.at"], pm_files["mod_b.at"]
        sp_a_exp = find_span(ma, b"get<Item>(x)")
        sp_a_inf = find_span(ma, b"get(y)")
        sp_b_exp = find_span(mb, b"get<Item>(x)")
        sp_b_inf = find_span(mb, b"get(y)")
        rc_pq, rec_pq = run_cte_query(
            cli, sdk, ident, vdir / "permod_cte",
            [
                {"kind": "signature", "project": str(pm_proj), "module": "app.mod_a", "span": sp_a_exp},
                {"kind": "signature", "project": str(pm_proj), "module": "app.mod_a", "span": sp_a_inf},
                {"kind": "signature", "project": str(pm_proj), "module": "app.mod_b", "span": sp_b_exp},
                {"kind": "signature", "project": str(pm_proj), "module": "app.mod_b", "span": sp_b_inf},
                {"kind": "evaluate", "project": str(pm_proj), "module": "app.mod_a", "span": sp_a_exp, "expected_type": "int", "budget": 1, "cold": True},
                {"kind": "evaluate", "project": str(pm_proj), "module": "app.mod_a", "span": sp_a_inf, "expected_type": "int", "budget": 1, "cold": True},
                {"kind": "evaluate", "project": str(pm_proj), "module": "app.mod_b", "span": sp_b_exp, "expected_type": "int", "budget": 1, "cold": True},
                {"kind": "evaluate", "project": str(pm_proj), "module": "app.mod_b", "span": sp_b_inf, "expected_type": "int", "budget": 1, "cold": True},
            ],
        )
        require(rc_pq == 0 and rec_pq["ok"], f"permod cte-query failed: {rec_pq}")
        pq_res = rec_pq["cte_query"]["results"]
        for i in range(4):
            require(pq_res[i]["ok"] and pq_res[i]["grants_execution_permit"] is False and pq_res[i]["ct_executed"] is False, f"permod sig[{i}]: {pq_res[i]}")
        require(pq_res[0]["sig_key"] == pq_res[1]["sig_key"] and pq_res[2]["sig_key"] == pq_res[3]["sig_key"] and pq_res[0]["sig_key"] != pq_res[2]["sig_key"], "permod sig_key isolation")
        eval_vals = [pq_res[i]["value"] for i in range(4, 8)]
        require(eval_vals == [4, 6, 20, 12], f"permod eval values: {pq_res[4:]}")

        mb_rev = mb.replace(b"pub type Item as Base", b"pub type Item", 1)
        sp_b_rev_call = find_span(mb_rev, b"get<Item>(x)")
        sp_b_rev_arg = [sp_b_rev_call[0] + 4, sp_b_rev_call[0] + 8]
        require(mb_rev[sp_b_rev_arg[0]:sp_b_rev_arg[1]] == b"Item", "mod_b revoked arg span")
        write_project(pm_proj, {"mod_b.at": mb_rev})
        pm_diag_b = vdir / "permod_rev_b.diag"
        rep_rb, abc_rb = run_aac_facts(sdk, pm_proj, pm_inv, vdir / "permod_rev_b_aac", facts_out=pm_facts, diag_out=pm_diag_b, gen=2)
        require(
            rep_rb.startswith(f"ERROR source.instances-bound 3 {sp_b_rev_call[0]}..{sp_b_rev_call[1]} resolve ")
            and f"(slot 1, arg 3 {sp_b_rev_arg[0]}..{sp_b_rev_arg[1]})" in rep_rb,
            f"permod rev_b diag: {rep_rb}",
        )
        require(not abc_rb.exists(), "permod rev_b emitted ABC")
        require(pm_facts.read_bytes() == pm_good_bytes and pm_facts.stat().st_ino == pm_good_ino, "permod rev_b mutated good page")
        dp_b = parse_facts_page(pm_diag_b.read_text(encoding="utf-8"))
        require(dp_b["meta"]["CLASS"] == "diagnostic-only", "permod rev_b not diagnostic-only")
        sites_b = dp_b["records"]["CALLSITE"]
        require(len(sites_b) == 4, f"permod rev_b sites: {sites_b}")
        require(all(s[3] == "2" and s[12] == "resolved" for s in sites_b[:2]), f"mod_a falsely blamed: {sites_b}")
        require(all(s[3] == "3" and s[12] == "conflict" for s in sites_b[2:]), f"mod_b not marked conflict: {sites_b}")

        ma_rev = ma.replace(b"pub type Item as Base", b"pub type Item", 1)
        sp_a_rev_call = find_span(ma_rev, b"get<Item>(x)")
        sp_a_rev_arg = [sp_a_rev_call[0] + 4, sp_a_rev_call[0] + 8]
        write_project(pm_proj, {"mod_a.at": ma_rev, "mod_b.at": mb})
        pm_diag_a = vdir / "permod_rev_a.diag"
        rep_ra, abc_ra = run_aac_facts(sdk, pm_proj, pm_inv, vdir / "permod_rev_a_aac", facts_out=pm_facts, diag_out=pm_diag_a, gen=3)
        require(
            rep_ra.startswith(f"ERROR source.instances-bound 2 {sp_a_rev_call[0]}..{sp_a_rev_call[1]} resolve ")
            and f"(slot 1, arg 2 {sp_a_rev_arg[0]}..{sp_a_rev_arg[1]})" in rep_ra,
            f"permod rev_a diag: {rep_ra}",
        )
        require(not abc_ra.exists(), "permod rev_a emitted ABC")
        require(pm_facts.read_bytes() == pm_good_bytes and pm_facts.stat().st_ino == pm_good_ino, "permod rev_a mutated good page")
        dp_a = parse_facts_page(pm_diag_a.read_text(encoding="utf-8"))
        sites_a = dp_a["records"]["CALLSITE"]
        require(all(s[3] == "2" and s[12] == "conflict" for s in sites_a[:2]), f"mod_a not conflict: {sites_a}")
        require(all(s[3] == "3" and s[12] == "resolved" for s in sites_a[2:]), f"mod_b falsely blamed: {sites_a}")
        return eval_vals

    def part_aliased() -> bool:
        al_files = fx["v01_aliased"]
        al_inv = ["main", "common", "mod_a", "mod_b"]
        al_proj = write_project(vdir / "aliased", al_files)
        rc_al, j_al = run_cli(cli, sdk, linker, ident, "run", al_proj, vdir / "aliased_run")
        require(rc_al == 0 and j_al["ok"] and j_al["aav_result"] == "i32:42" and j_al["aav_live_allocs"] == 0, f"aliased run: {j_al}")
        al_facts = vdir / "aliased.facts"
        rep_al, _ = run_aac_facts(sdk, al_proj, al_inv, vdir / "aliased_aac", facts_out=al_facts, gen=1)
        require(not rep_al.startswith("ERROR "), f"aliased facts: {rep_al}")
        alp = parse_facts_page(al_facts.read_text(encoding="utf-8"))
        require({r[5] for r in alp["records"]["INSTANCE"]} == {"OwnedItem", "ScalarItem"}, f"aliased instances: {alp['records']['INSTANCE']}")
        require(admit_facts(sdk, al_proj, al_inv, vdir / "aliased_admit", al_facts, min_gen=1) == "ADMITTED aac.checked-instance-facts/1", "aliased admit")
        write_project(al_proj, {"mod_a.at": al_files["mod_a.at"].replace(b"pub type Item as Base", b"pub type Item", 1)})
        al_diag = vdir / "aliased_rev_a.diag"
        rep_alr, abc_alr = run_aac_facts(sdk, al_proj, al_inv, vdir / "aliased_rev_a_aac", diag_out=al_diag, gen=2)
        require(rep_alr.startswith("ERROR source.instances-bound 0 ") and "`OwnedItem` does not satisfy `Base`" in rep_alr and not abc_alr.exists(), f"aliased rev_a: {rep_alr}")
        dp_al = parse_facts_page(al_diag.read_text(encoding="utf-8"))
        al_sites = dp_al["records"]["CALLSITE"]
        require(len(al_sites) == 4 and al_sites[0][12] == "conflict" and al_sites[1][12] == "conflict" and al_sites[2][12] == "resolved" and al_sites[3][12] == "resolved", f"aliased partial sites: {al_sites}")
        # NB-03: Also test revoking ONLY mod_b conformance in aliased project
        write_project(al_proj, {
            "mod_a.at": al_files["mod_a.at"],
            "mod_b.at": al_files["mod_b.at"].replace(b"pub type Item as Base", b"pub type Item", 1),
        })
        al_diag_b = vdir / "aliased_rev_b.diag"
        rep_alb, abc_alb = run_aac_facts(sdk, al_proj, al_inv, vdir / "aliased_rev_b_aac", diag_out=al_diag_b, gen=3)
        require(rep_alb.startswith("ERROR source.instances-bound 0 ") and "`ScalarItem` does not satisfy `Base`" in rep_alb and not abc_alb.exists(), f"aliased rev_b: {rep_alb}")
        dp_alb = parse_facts_page(al_diag_b.read_text(encoding="utf-8"))
        alb_sites = dp_alb["records"]["CALLSITE"]
        require(len(alb_sites) == 4 and alb_sites[0][12] == "resolved" and alb_sites[1][12] == "resolved" and alb_sites[2][12] == "conflict" and alb_sites[3][12] == "conflict", f"aliased rev_b partial sites: {alb_sites}")
        return True

    def part_f02_unimported_shadow() -> bool:
        # F-02 regression: unrelated unimported module mod_a declaring conflicting
        # Item / ScalarItem / Item<T> must NEVER hijack or break main's explicit
        # `use app.mod_b.Item as ScalarItem` import.
        common_src = b"pub spec Base {\n    fn value() int\n}\n"
        mod_b_src = (
            b"use app.common.Base\n"
            b"pub type Item as Base {\n    n int\n    fn value() int { return .n }\n}\n"
        )
        main_src = (
            b"use app.common.Base\n"
            b"use app.mod_b.Item as ScalarItem\n"
            b"fn get<T has Base>(x T) int { return x.value() }\n"
            b"fn main() int {\n    let b = ScalarItem { n: 42 }\n    return get<ScalarItem>(b) + get(b)\n}\n"
        )
        conflicts = {
            "alias_int": b"pub type Item = int\n",
            "alias_scalar_int": b"pub type ScalarItem = int\n",
            "generic_item": b"pub type Item<T> {\n    x T\n}\n",
        }
        for cname, mod_a_src in conflicts.items():
            cproj = write_project(
                vdir / f"f02_{cname}",
                {"common.at": common_src, "mod_a.at": mod_a_src, "mod_b.at": mod_b_src, "main.at": main_src},
            )
            rc_c, j_c = run_cli(cli, sdk, linker, ident, "run", cproj, vdir / f"f02_{cname}_run")
            require(
                rc_c == 0 and j_c["ok"] and j_c["aav_result"] == "i32:84" and j_c["aav_live_allocs"] == 0,
                f"f02 {cname} failed: {j_c}",
            )
        return True

    def part_f03_nonroot_cte_no_hijack() -> bool:
        # F-03 regression: non-root app.mod_a CTE evaluation when main.at defines a
        # colliding `fn mod_a()` (both pure returning 999 and impure printing) MUST
        # evaluate app.mod_a's callsite to 42 with zero hijack and zero print dispatch.
        common_src = b"pub spec Base {\n    fn value() int\n}\n"
        mod_a_src = (
            b"use app.common.Base\n"
            b"pub type Item as Base {\n    n int\n    fn value() int { return .n }\n}\n"
            b"fn get<T has Base>(x T) int { return x.value() }\n"
            b"pub fn run_a() int {\n    let x = Item { n: 42 }\n    return get<Item>(x)\n}\n"
        )
        mod_b_src = b"use app.mod_a.run_a\npub fn run_b() int { return run_a() }\n"
        sp_a = find_span(mod_a_src, b"get<Item>(x)")
        for label, main_src in (
            ("pure_999", b"use app.mod_b.run_b\nfn mod_a() int { return 999 }\nfn main() int { return run_b() + mod_a() }\n"),
            ("impure_print", b'use app.mod_b.run_b\nfn mod_a() int { print("HIJACKED")\n return 999 }\nfn main() int { return run_b() + mod_a() }\n'),
        ):
            hproj = write_project(
                vdir / f"f03_{label}",
                {"common.at": common_src, "mod_a.at": mod_a_src, "mod_b.at": mod_b_src, "main.at": main_src},
            )
            rc_h, rec_h = run_cte_query(
                cli, sdk, ident, vdir / f"f03_{label}_cte",
                [{"kind": "evaluate", "project": str(hproj), "module": "app.mod_a", "span": sp_a, "cold": True}],
            )
            require(rc_h == 0, f"f03 {label} cte rc={rc_h}: {rec_h}")
            res_h = rec_h["cte_query"]["results"][0]
            require(
                res_h["ok"] is True and res_h["value"] == 42 and res_h["aav_dispatches"] == 1,
                f"f03 {label} hijacked or failed: {res_h}",
            )
        return True

    with ThreadPoolExecutor(max_workers=8) as subpool:
        f510 = subpool.submit(part_orig_one, "510", "av.parity.1088.generic-record-owner")
        f515 = subpool.submit(part_orig_one, "515", "av.parity.1088.generic-inherited-bound")
        f535 = subpool.submit(part_orig_one, "535", "av.parity.1088.cross-module-record-template")
        f525 = subpool.submit(part_525)
        fpm = subpool.submit(part_permod)
        fal = subpool.submit(part_aliased)
        ff02 = subpool.submit(part_f02_unimported_shadow)
        ff03 = subpool.submit(part_f03_nonroot_cte_no_hijack)
        orig_obs = dict([f510.result(), f515.result(), f535.result()])
        f525.result()
        eval_vals = fpm.result()
        al_ok = fal.result()
        f02_ok = ff02.result()
        f03_ok = ff03.result()

    return {
        "ok": True,
        "elapsed_s": round(perf_counter() - t0, 3),
        "orig_1088": orig_obs,
        "permod_eval": eval_vals,
        "aliased_ok": al_ok,
        "f02_unimported_shadow_ok": f02_ok,
        "f03_nonroot_cte_no_hijack_ok": f03_ok,
    }


# ---------------------------------------------------------------------------
# V-02: 1370 440 (sync+async reversed-arg compose) & 450 (async missing bound)
# ---------------------------------------------------------------------------

def run_v02(cli: Path, sdk: Path, linker: Path, ident: dict[str, Any], root: Path, fx: dict[str, Any]) -> dict[str, Any]:
    t0 = perf_counter()
    vdir = root / "v02"

    # 1. Original 1370 440
    p440 = write_project(vdir / "c440", {"main.at": fx["1370"]["av.parity.1370.async-generic-compose"]})
    rc_c, jc = run_cli(cli, sdk, linker, ident, "check", p440, vdir / "c440_chk")
    require(rc_c == 0 and jc["ok"], f"440 check: {jc}")
    rc_r, jr = run_cli(cli, sdk, linker, ident, "run", p440, vdir / "c440_run")
    require(rc_r == 0 and jr["ok"] and jr["aav_status"] == "OK" and jr["aav_result"] == "i32:42" and jr["aav_live_allocs"] == 0, f"440 run: {jr}")

    f440 = vdir / "c440.facts"
    rep440, abc440 = run_aac_facts(sdk, p440, ["main"], vdir / "c440_aac", facts_out=f440, gen=1)
    require(not rep440.startswith("ERROR ") and abc440.is_file(), f"440 aac: {rep440}")
    aav440 = run_aav_direct(sdk, abc440)
    require(
        aav440["exit_code"] == 0
        and aav440["status"] == "OK"
        and aav440["result"] == "i32:42"
        and aav440["live_allocs"] == 0
        and aav440["program_stdout"] == ["42", "40", "2", "43"],
        f"440 aav stdout/result mismatch: {aav440}",
    )
    fp440 = parse_facts_page(f440.read_text(encoding="utf-8"))
    require(fp440["meta"]["CLASS"] == "published", f"440 facts meta: {fp440['meta']}")
    require({r[5] for r in fp440["records"]["INSTANCE"]} == {"Alpha,Beta", "Beta,Alpha"}, f"440 instances: {fp440['records']['INSTANCE']}")
    require(all(r[13] == "true" and r[12].startswith("d") for r in fp440["records"]["INSTANCE"]), "440 unverified HIR")
    c440_spans = [s[4] for s in fp440["records"]["CALLSITE"]]
    require(c440_spans == ["454..481", "522..561"], f"440 callsite spans: {c440_spans}")
    require(any(s[1] == "resolved" for s in fp440["records"]["SUSPEND-STATUS"]), f"440 suspend status: {fp440['records']['SUSPEND-STATUS']}")
    require(admit_facts(sdk, p440, ["main"], vdir / "c440_admit", f440, min_gen=1) == "ADMITTED aac.checked-instance-facts/1", "440 admit")

    # Explicitly run & record Native (D-1144-01) and AA2R actual reached stages!
    rc_b440, jb440 = run_cli(cli, sdk, linker, ident, "build", p440, vdir / "c440_build")
    rc_e440, je440 = run_cli(cli, sdk, linker, ident, "emit-rust", p440, vdir / "c440_er")
    native_440 = {"rc": rc_b440, "ok": jb440["ok"], "error": jb440.get("error")}
    aa2r_440 = {"rc": rc_e440, "ok": je440["ok"], "error": je440.get("error")}

    # 2. Original 1370 450 (async missing bound on slot 2 `Plain(2)`)
    p450 = write_project(vdir / "c450", {"main.at": fx["1370"]["av.parity.1370.async-generic-missing-bound"]})
    lanes_450: dict[str, Any] = {}
    for lane in ("check", "run", "build", "emit-rust"):
        w = vdir / f"c450_{lane}"
        rc, rec = run_cli(cli, sdk, linker, ident, lane, p450, w)
        require(rc == 1 and not rec["ok"] and rec["verdict"] == "diagnostics", f"450 {lane}: {rec}")
        d0 = rec["diagnostics"][0]
        require(
            d0["code"] == "source.instances-bound"
            and d0["stage"] == "resolve"
            and d0["location"] == "module=0 span=291..323"
            and "`Plain` does not satisfy `Second` (slot 2, arg 0 314..322)" in d0["message"],
            f"450 {lane} diag: {d0}",
        )
        require("must-not-run" not in json.dumps(rec), f"450 {lane} leaked must-not-run")
        require(not (w / "app.elf").exists() and not (w / "rust_out/src/main.rs").exists(), f"450 {lane} emitted artifact")
        lanes_450[lane] = {"rc": rc, "stage": d0["stage"], "code": d0["code"], "location": d0["location"]}
    d450 = vdir / "c450.diag"
    rep450, abc450 = run_aac_facts(sdk, p450, ["main"], vdir / "c450_aac", diag_out=d450, gen=1)
    require(rep450.startswith("ERROR source.instances-bound 0 291..323 resolve ") and not abc450.exists(), f"450 aac: {rep450}")
    dp450 = parse_facts_page(d450.read_text(encoding="utf-8"))
    slots450 = dp450["records"]["SLOT"]
    require(len(slots450) == 2 and slots450[0][9] == "resolved" and slots450[1][5] == "Plain" and slots450[1][7] == "314..322" and slots450[1][8] == "Second" and slots450[1][9] == "conflict", f"450 slots: {slots450}")
    require(admit_facts(sdk, p450, ["main"], vdir / "c450_admit", d450).startswith("ERROR consumer.diagnostic-only"), "450 diag admitted")

    return {
        "ok": True,
        "elapsed_s": round(perf_counter() - t0, 3),
        "440_aav_stdout": aav440["program_stdout"],
        "440_aav_result": aav440["result"],
        "440_native_boundary": native_440,
        "440_aa2r_boundary": aa2r_440,
        "450_lanes": lanes_450,
    }


# ---------------------------------------------------------------------------
# V-03: 1364 selective method-body effect propagation + same-width control
# ---------------------------------------------------------------------------

def run_v03(cli: Path, sdk: Path, linker: Path, ident: dict[str, Any], root: Path, fx: dict[str, Any]) -> dict[str, Any]:
    t0 = perf_counter()
    vdir = root / "v03"
    base1364: bytes = fx["1364_base"]
    # Add an unselected helper method with fixed-width padding for exact same-width control!
    pad_clean = b"    fn unused() int { /* 0123456789abcdef */ return 0 }\n"
    pad_print = b'    fn unused() int { print("unselected_1"); return 0 }\n'
    require(len(pad_clean) == len(pad_print), f"same-width control length mismatch: {len(pad_clean)} vs {len(pad_print)}")

    src_clean = base1364.replace(b"    fn second() int { return 2 }\n", b"    fn second() int { return 2 }\n" + pad_clean, 1)
    src_bf_print = src_clean.replace(b"    fn first() int { return .n + 3 }\n", b'    fn first() int { print("beta-first"); return .n + 3 }\n', 1)
    src_unused_print = src_clean.replace(pad_clean, pad_print, 1)
    require(len(src_clean) == len(src_unused_print), "same-width control file length mismatch")

    def call_spans(src: bytes) -> list[list[int]]:
        s0 = src.index(b"choose(a, b)")
        s1 = src.index(b"choose(b, a)")
        s2 = src.rindex(b"choose(a, b)")
        return [[s0, s0 + 12], [s1, s1 + 12], [s2, s2 + 12]]

    proj = write_project(vdir / "proj1364", {"main.at": src_clean})
    cache = vdir / "cte_cache"
    sp0 = call_spans(src_clean)

    # 1. Warm all 3 calls (`42 / 43 / 42`)
    rc_w, rec_w = run_cte_query(
        cli, sdk, ident, vdir / "warm",
        [{"kind": "evaluate", "project": str(proj), "module": "app.main", "span": s, "expected_type": "int", "budget": 1} for s in sp0],
        cte_cache_dir=cache,
    )
    require(rc_w == 0 and rec_w["ok"], f"v03 warm failed: {rec_w}")
    wres = rec_w["cte_query"]["results"]
    require([r["value"] for r in wres] == [42, 43, 42], f"v03 warm values: {wres}")
    require([r["exec_delta"] for r in wres] == [1, 1, 0] and [r["hit_delta"] for r in wres] == [0, 0, 1], f"v03 warm deltas: {wres}")

    # 2. Edit ONLY `Beta.first` (selected ONLY by middle call `Beta,Alpha`) to print while preserving value
    write_project(proj, {"main.at": src_bf_print})
    sp_bf = call_spans(src_bf_print)
    f_bf = vdir / "bf_print.facts"
    rep_bf, abc_bf = run_aac_facts(sdk, proj, ["main"], vdir / "aac_bf", facts_out=f_bf, gen=2)
    require(not rep_bf.startswith("ERROR ") and abc_bf.is_file(), f"v03 bf_print aac: {rep_bf}")
    fp_bf = parse_facts_page(f_bf.read_text(encoding="utf-8"))
    effs = {e[4]: e for e in fp_bf["records"]["EFFECT"]}
    require(effs["choose_Alpha_Beta"][5:8] == ["pure", "resolved", "none"], f"v03 Alpha,Beta tainted! {effs['choose_Alpha_Beta']}")
    require(effs["choose_Beta_Alpha"][5:8] == ["impure", "resolved", "console"], f"v03 Beta,Alpha not impure! {effs['choose_Beta_Alpha']}")
    chains_ba = [c[3] for c in fp_bf["records"]["EFFECT-CHAIN"] if c[1] == effs["choose_Beta_Alpha"][1]]
    chains_ab = [c[3] for c in fp_bf["records"]["EFFECT-CHAIN"] if c[1] == effs["choose_Alpha_Beta"][1]]
    require(any("choose_Beta_Alpha->Beta.first->console:print" in c for c in chains_ba) and not chains_ab, f"v03 chains: ba={chains_ba} ab={chains_ab}")

    # Runtime MUST actually print "beta-first" and return 42!
    aav_bf = run_aav_direct(sdk, abc_bf)
    require(aav_bf["exit_code"] == 0 and aav_bf["result"] == "i32:42" and aav_bf["program_stdout"] == ["beta-first"] and aav_bf["live_allocs"] == 0, f"v03 bf runtime stdout: {aav_bf}")

    # On SAME warm cache: call 2 (`Beta,Alpha`) refuses WITHOUT returning cached 43 and ZERO AAV execution;
    # calls 1 & 3 (`Alpha,Beta`) STILL hit warm cache (42); read-only signature query on call 2 STILL answers (0 exec)!
    rc_e, rec_e = run_cte_query(
        cli, sdk, ident, vdir / "eval_bf",
        [
            {"kind": "evaluate", "project": str(proj), "module": "app.main", "span": sp_bf[0], "expected_type": "int", "budget": 1},
            {"kind": "evaluate", "project": str(proj), "module": "app.main", "span": sp_bf[1], "expected_type": "int", "budget": 1},
            {"kind": "evaluate", "project": str(proj), "module": "app.main", "span": sp_bf[2], "expected_type": "int", "budget": 1},
            {"kind": "signature", "project": str(proj), "module": "app.main", "span": sp_bf[1]},
        ],
        cte_cache_dir=cache,
    )
    eres = rec_e["cte_query"]["results"]
    require(eres[0]["ok"] and eres[0]["value"] == 42 and eres[0]["reused"] is True and eres[0]["exec_delta"] == 0 and eres[0]["hit_delta"] == 1, f"v03 call 1: {eres[0]}")
    require(eres[1]["ok"] is False and eres[1]["reason"] == "cte.effect-not-pure" and "value" not in eres[1] and eres[1]["aav_dispatches"] == 0 and eres[1]["exec_delta"] == 0 and eres[1]["hit_delta"] == 0, f"v03 call 2 must refuse warm 43: {eres[1]}")
    require(eres[2]["ok"] and eres[2]["value"] == 42 and eres[2]["reused"] is True and eres[2]["exec_delta"] == 0 and eres[2]["hit_delta"] == 1, f"v03 call 3: {eres[2]}")
    require(eres[3]["ok"] and eres[3]["status"] == "ANSWERED" and eres[3]["grants_execution_permit"] is False and eres[3]["ct_executed"] is False and eres[3]["aav_dispatches"] == 0, f"v03 call 2 sig: {eres[3]}")

    # 3. Control: same-width edit in UNSELECTED method `Beta.unused` -> NEITHER instance tainted, ALL 3 warm-hit [42,43,42], NO runtime print!
    write_project(proj, {"main.at": src_unused_print})
    f_un = vdir / "unused_print.facts"
    rep_un, abc_un = run_aac_facts(sdk, proj, ["main"], vdir / "aac_unused", facts_out=f_un, gen=3)
    require(not rep_un.startswith("ERROR ") and abc_un.is_file(), f"v03 unused aac: {rep_un}")
    fp_un = parse_facts_page(f_un.read_text(encoding="utf-8"))
    effs_un = {e[4]: e for e in fp_un["records"]["EFFECT"]}
    require(effs_un["choose_Alpha_Beta"][5] == "pure" and effs_un["choose_Beta_Alpha"][5] == "pure", f"v03 unused control tainted! {effs_un}")
    aav_un = run_aav_direct(sdk, abc_un)
    require(aav_un["exit_code"] == 0 and aav_un["result"] == "i32:42" and aav_un["program_stdout"] == [], f"v03 unused printed! {aav_un}")
    rc_u, rec_u = run_cte_query(
        cli, sdk, ident, vdir / "eval_unused",
        [{"kind": "evaluate", "project": str(proj), "module": "app.main", "span": s, "expected_type": "int", "budget": 1} for s in sp0],
        cte_cache_dir=cache,
    )
    ures = rec_u["cte_query"]["results"]
    require(rc_u == 0 and [r["value"] for r in ures] == [42, 43, 42] and all(r["reused"] is True and r["exec_delta"] == 0 and r["hit_delta"] == 1 for r in ures), f"v03 unused control cache miss: {ures}")

    # 4. Restore `Beta.first` -> `Beta,Alpha` returns pure and evaluates to 43 again (warm hit)!
    write_project(proj, {"main.at": src_clean})
    rc_rst, rec_rst = run_cte_query(
        cli, sdk, ident, vdir / "eval_restore",
        [{"kind": "evaluate", "project": str(proj), "module": "app.main", "span": s, "expected_type": "int", "budget": 1} for s in sp0],
        cte_cache_dir=cache,
    )
    rres = rec_rst["cte_query"]["results"]
    require(rc_rst == 0 and [r["value"] for r in rres] == [42, 43, 42] and all(r["reused"] is True and r["exec_delta"] == 0 for r in rres), f"v03 restore failed: {rres}")

    return {"ok": True, "elapsed_s": round(perf_counter() - t0, 3), "bf_runtime_stdout": aav_bf["program_stdout"], "unused_control_stdout": aav_un["program_stdout"]}


# ---------------------------------------------------------------------------
# V-04: Candidate add/remove, stale/tamper rejection (1538 & 1539), lifecycle
# ---------------------------------------------------------------------------

def run_v04(cli: Path, sdk: Path, linker: Path, ident: dict[str, Any], root: Path, fx: dict[str, Any]) -> dict[str, Any]:
    t0 = perf_counter()
    vdir = root / "v04"
    base1364: bytes = fx["1364_base"]
    base515: bytes = fx["1088"]["av.parity.1088.generic-inherited-bound"]["main.at"]

    def part_515_override() -> list[int]:
        p515 = write_project(vdir / "p515", {"main.at": base515})
        c515 = vdir / "cache515"
        sp515_0 = find_span(base515, b"get(Num())")
        rc0, r0 = run_cte_query(cli, sdk, ident, vdir / "q515_base", [{"kind": "evaluate", "project": str(p515), "module": "app.main", "span": sp515_0, "expected_type": "int", "budget": 1}], cte_cache_dir=c515)
        res0 = r0["cte_query"]["results"][0]
        require(rc0 == 0 and res0["value"] == 42 and res0["exec_delta"] == 1 and res0["publish_delta"] == 1, f"v04 515 base: {res0}")

        ovr515 = base515.replace(b"type Num as Derived {}", b"type Num as Derived { fn value() int { return 99 } }", 1)
        write_project(p515, {"main.at": ovr515})
        sp515_1 = find_span(ovr515, b"get(Num())")
        rc1, r1 = run_cte_query(cli, sdk, ident, vdir / "q515_ovr", [{"kind": "evaluate", "project": str(p515), "module": "app.main", "span": sp515_1, "expected_type": "int", "budget": 1}], cte_cache_dir=c515)
        res1 = r1["cte_query"]["results"][0]
        require(rc1 == 0 and res1["value"] == 99 and res1["reused"] is False and res1["exec_delta"] == 1 and res1["dep_hash"] != res0["dep_hash"] and res1["value_key"] != res0["value_key"], f"v04 515 override: {res1}")

        write_project(p515, {"main.at": base515})
        rc2, r2 = run_cte_query(cli, sdk, ident, vdir / "q515_rem", [{"kind": "evaluate", "project": str(p515), "module": "app.main", "span": sp515_0, "expected_type": "int", "budget": 1}], cte_cache_dir=c515)
        res2 = r2["cte_query"]["results"][0]
        require(rc2 == 0 and res2["value"] == 42 and res2["reused"] is True and res2["exec_delta"] == 0 and res2["value_key"] == res0["value_key"], f"v04 515 remove: {res2}")
        return [res0["value"], res1["value"], res2["value"]]

    def part_1364_lifecycle_and_tamper() -> dict[str, Any]:
        p1364 = write_project(vdir / "p1364", {"main.at": base1364})
        c1364 = vdir / "cache1364"
        sp_ba = [478, 490]
        op_ba = {"kind": "evaluate", "project": str(p1364), "module": "app.main", "span": sp_ba, "expected_type": "int", "budget": 1}

        f_base = vdir / "base.facts"
        rep_b, _ = run_aac_facts(sdk, p1364, ["main"], vdir / "aac_base", facts_out=f_base, gen=1)
        require(not rep_b.startswith("ERROR "), f"v04 base facts: {rep_b}")
        base_facts_text = f_base.read_text(encoding="utf-8")
        _, rec_cold = run_cte_query(cli, sdk, ident, vdir / "step_cold", [{**op_ba, "cold": False}], cte_cache_dir=c1364)
        r_cold = rec_cold["cte_query"]["results"][0]
        require(r_cold["ok"] and r_cold["value"] == 43 and r_cold["exec_delta"] == 1 and r_cold["hit_delta"] == 0 and r_cold["publish_delta"] == 1, f"v04 cold: {r_cold}")

        _, rec_reopen = run_cte_query(cli, sdk, ident, vdir / "step_reopen", [op_ba], cte_cache_dir=c1364)
        r_reopen = rec_reopen["cte_query"]["results"][0]
        require(r_reopen["ok"] and r_reopen["value"] == 43 and r_reopen["reused"] is True and r_reopen["exec_delta"] == 0 and r_reopen["hit_delta"] == 1 and r_reopen["publish_delta"] == 0, f"v04 reopen: {r_reopen}")

        _, rec_rev = run_cte_query(
            cli, sdk, ident, vdir / "step_revoke",
            [
                {**op_ba, "permit_mode": "deny-before-dispatch", "cold": True},
                {**op_ba, "permit_mode": "revoke-before-publish", "cold": True},
                {**op_ba, "permit_mode": "revoke-before-hit"},
            ],
            cte_cache_dir=c1364,
        )
        rev_res = rec_rev["cte_query"]["results"]
        require(rev_res[0]["ok"] is False and rev_res[0]["reason"] == "authority.revoked" and rev_res[0]["exec_delta"] == 0 and rev_res[0]["publish_delta"] == 0, f"v04 rev0: {rev_res[0]}")
        require(rev_res[1]["ok"] is False and rev_res[1]["reason"] == "authority.revoked" and rev_res[1]["exec_delta"] == 1 and rev_res[1]["publish_delta"] == 0, f"v04 rev1: {rev_res[1]}")
        require(rev_res[2]["ok"] is False and rev_res[2]["reason"] == "authority.revoked" and "value" not in rev_res[2] and rev_res[2]["hit_delta"] == 0 and rev_res[2]["publish_delta"] == 0, f"v04 rev2: {rev_res[2]}")

        miss1364 = base1364.replace(b"type Beta as First, Second", b"type Beta as Second", 1)
        write_project(p1364, {"main.at": miss1364})
        d_miss = vdir / "miss.diag"
        rep_m, abc_m = run_aac_facts(sdk, p1364, ["main"], vdir / "aac_miss", diag_out=d_miss, gen=2)
        require(rep_m.startswith("ERROR source.instances-bound 0 471..483 resolve ") and not abc_m.exists(), f"v04 miss: {rep_m}")
        require("NEG-DEP S1 spec Beta.First missing-witness" in d_miss.read_text(encoding="utf-8"), "v04 missing NEG-DEP")

        edit_bf = base1364.replace(b"    fn first() int { return .n + 3 }\n", b'    fn first() int { print("bf"); return .n + 3 }\n', 1)
        p_edit = write_project(vdir / "p1364_edit", {"main.at": edit_bf})
        p_shift = write_project(vdir / "p1364_shift", {"main.at": base1364.replace(b"    let x", b"\n    let x", 1)})
        sp_ed_ba = find_span(edit_bf, b"choose(b, a)")
        write_project(p1364, {"main.at": base1364})
        mut_dep_lines = [ln for ln in base_facts_text.splitlines() if not (ln.startswith("POS-DEP I1 ") and "Beta.first" in ln)]
        mut_dep_path = vdir / "tampered_dep.facts"
        mut_dep_path.write_text(resign_facts_page("\n".join(mut_dep_lines) + "\n"), encoding="utf-8")

        f_edit = vdir / "edit.facts"
        run_aac_facts(sdk, p_edit, ["main"], vdir / "aac_edit", facts_out=f_edit, gen=1)
        edit_txt = f_edit.read_text(encoding="utf-8")
        forged_pure_lines = [
            ln.replace(" impure resolved console ", " pure resolved none ") if ln.startswith("EFFECT I1 ") else ln
            for ln in edit_txt.splitlines()
            if not ln.startswith("EFFECT-CHAIN I1 ")
        ]
        forged_pure_path = vdir / "forged_pure.facts"
        forged_pure_path.write_text(resign_facts_page("\n".join(forged_pure_lines) + "\n"), encoding="utf-8")

        # Run independent 1538 admission & 1539 tamper/recovery checks in parallel!
        p_fresh = write_project(vdir / "p1364_fresh_cold", {"main.at": base1364})
        f_restored = vdir / "restored.facts"
        f_fresh = vdir / "fresh_cold.facts"
        with ThreadPoolExecutor(max_workers=4) as tpool:
            fa1 = tpool.submit(admit_facts, sdk, p_edit, ["main"], vdir / "admit_stale", f_base, min_gen=1)
            fa2 = tpool.submit(admit_facts, sdk, p_shift, ["main"], vdir / "admit_stale_shift", f_base, min_gen=1)
            fa3 = tpool.submit(admit_facts, sdk, p1364, ["main"], vdir / "admit_mut_dep", mut_dep_path, min_gen=1)
            fa4 = tpool.submit(admit_facts, sdk, p_edit, ["main"], vdir / "admit_forged_pure", forged_pure_path, min_gen=1)
            fc_tamper = tpool.submit(
                run_cte_query, cli, sdk, ident, vdir / "cte_tamper_all",
                [
                    {"kind": "evaluate", "project": str(p_edit), "module": "app.main", "span": sp_ed_ba, "facts_in": str(f_base), "cold": True},
                    {"kind": "evaluate", "project": str(p1364), "module": "app.main", "span": sp_ba, "facts_in": str(mut_dep_path), "cold": True},
                    {"kind": "evaluate", "project": str(p1364), "module": "app.main", "span": sp_ba, "facts_in": str(mut_dep_path), "skip_live_diff": True, "cold": True},
                    {"kind": "evaluate", "project": str(p_edit), "module": "app.main", "span": sp_ed_ba, "facts_in": str(forged_pure_path), "cold": True},
                ],
            )
            fr_rest = tpool.submit(run_aac_facts, sdk, p1364, ["main"], vdir / "aac_restored", facts_out=f_restored, gen=10)
            fr_fresh = tpool.submit(run_aac_facts, sdk, p_fresh, ["main"], vdir / "aac_fresh", facts_out=f_fresh, gen=10)
            fq_recov = tpool.submit(run_cte_query, cli, sdk, ident, vdir / "step_recovery", [op_ba], cte_cache_dir=c1364)
            fq_fresh = tpool.submit(run_cte_query, cli, sdk, ident, vdir / "step_fresh", [{**op_ba, "project": str(p_fresh), "cold": True}])

            require(fa1.result().startswith("ERROR consumer."), f"v04 1538 stale accepted: {fa1.result()}")
            require(fa2.result().startswith("ERROR consumer.stale-source-version"), f"v04 1538 stale shift accepted: {fa2.result()}")
            require(fa3.result().startswith("ERROR consumer.missing-dependency"), f"v04 1538 mutated dep accepted: {fa3.result()}")
            require(fa4.result().startswith("ERROR consumer.effect-mismatch"), f"v04 1538 forged pure accepted: {fa4.result()}")
            _, rec_t = fc_tamper.result()
            for idx, rr in enumerate(rec_t["cte_query"]["results"]):
                require(rr["ok"] is False and rr["aav_dispatches"] == 0 and "value" not in rr, f"v04 1539 tamper[{idx}] accepted: {rr}")
            fr_rest.result()
            fr_fresh.result()
            require(f_restored.read_bytes() == f_fresh.read_bytes(), "v04 restored facts != fresh-dir cold build")
            _, rec_recov = fq_recov.result()
            _, rec_fresh = fq_fresh.result()

        rr_recov = rec_recov["cte_query"]["results"][0]
        rr_fresh = rec_fresh["cte_query"]["results"][0]
        require(
            rr_recov["ok"] and rr_fresh["ok"]
            and rr_recov["value"] == rr_fresh["value"] == 43
            and rr_recov["value_key"] == rr_fresh["value_key"]
            and rr_recov["sig_key"] == rr_fresh["sig_key"]
            and rr_recov["dep_hash"] == rr_fresh["dep_hash"]
            and rr_recov["reused"] is True and rr_recov["exec_delta"] == 0 and rr_recov["publish_delta"] == 0,
            f"v04 recovery vs fresh mismatch: recov={rr_recov} fresh={rr_fresh}",
        )
        return {
            "cold": {"solve": r_cold["solve_delta"], "exec": r_cold["exec_delta"], "hit": r_cold["hit_delta"], "publish": r_cold["publish_delta"]},
            "reopen": {"solve": r_reopen["solve_delta"], "exec": r_reopen["exec_delta"], "hit": r_reopen["hit_delta"], "publish": r_reopen["publish_delta"]},
            "revoke": [{"exec": r["exec_delta"], "hit": r["hit_delta"], "publish": r["publish_delta"]} for r in rev_res],
            "recovery": {"solve": rr_recov["solve_delta"], "exec": rr_recov["exec_delta"], "hit": rr_recov["hit_delta"], "publish": rr_recov["publish_delta"]},
        }

    def part_race_default() -> bool:
        p_race = write_project(vdir / "p_race_scalar", {"main.at": b"fn main() int { return 42 }\n"})
        race_proc = subprocess.run([str(cli), "check", "--project", str(p_race)], capture_output=True, text=True, timeout=9)
        race_rec = json.loads(race_proc.stdout)
        require(
            race_proc.returncode == 0
            and race_rec["ace_impl"] == "rust"
            and race_rec["sdk_probed"] is False
            and race_rec["aace_invocations"] == 0
            and race_rec["race_invocations"] == 1,
            f"v04 RACE default drifted: {race_rec}",
        )
        return True

    with ThreadPoolExecutor(max_workers=3) as subpool:
        f_515 = subpool.submit(part_515_override)
        f_1364 = subpool.submit(part_1364_lifecycle_and_tamper)
        f_race = subpool.submit(part_race_default)
        vals_515 = f_515.result()
        counters = f_1364.result()
        race_ok = f_race.result()

    return {
        "ok": True,
        "elapsed_s": round(perf_counter() - t0, 3),
        "515_override_values": vals_515,
        "counters": counters,
        "restore_equals_fresh_cold": True,
        "race_default_clean": race_ok,
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--cli", type=Path)
    ap.add_argument("--sdk", type=Path)
    ap.add_argument("--out", type=Path)
    ap.add_argument("--linker", type=Path, default=DEFAULT_LINKER)
    args = ap.parse_args()

    t_start = perf_counter()
    fx = load_frozen_fixtures()
    if args.self_test:
        # Also verify offline resign/tamper round-trip
        sample = "HEADER aac.checked-instance-facts/1\nCLASS published\nPAGE-DIGEST deadbeef\n"
        resigned = resign_facts_page(sample)
        require(parse_facts_page(resigned)["meta"]["CLASS"] == "published", "self-test parse_facts_page")
        print(json.dumps({"schema": "plan-1569.self-test/1", "ok": True, "elapsed_s": round(perf_counter() - t_start, 4)}, indent=2))
        return 0

    require(args.cli is not None and args.sdk is not None and args.out is not None, "--cli, --sdk, and --out are required")
    ident = validate_sdk_and_cli(args.cli.resolve(), args.sdk.resolve(), args.linker.resolve())
    args.out.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=args.out, prefix="work_") as tmp:
        work = Path(tmp)
        with ThreadPoolExecutor(max_workers=4) as pool:
            f1 = pool.submit(run_v01, args.cli.resolve(), args.sdk.resolve(), args.linker.resolve(), ident, work, fx)
            f2 = pool.submit(run_v02, args.cli.resolve(), args.sdk.resolve(), args.linker.resolve(), ident, work, fx)
            f3 = pool.submit(run_v03, args.cli.resolve(), args.sdk.resolve(), args.linker.resolve(), ident, work, fx)
            f4 = pool.submit(run_v04, args.cli.resolve(), args.sdk.resolve(), args.linker.resolve(), ident, work, fx)
            r1, r2, r3, r4 = f1.result(), f2.result(), f3.result(), f4.result()
    summary = {
        "schema": "plan-1569.combinations-replay/1",
        "ok": True,
        "elapsed_s": round(perf_counter() - t_start, 3),
        "identity": ident,
        "v01": r1,
        "v02": r2,
        "v03": r3,
        "v04": r4,
    }
    (args.out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
