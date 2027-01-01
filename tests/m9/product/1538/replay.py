"""PLAN-1538 checked instance, borrow, and bounded effect facts suite (V-01..V-05).

Modes:
  --self-test                     Verify frozen fixtures and oracles offline (no candidate).
  --cli CLI --sdk SDK --out DIR   Run V-01..V-05 against an explicit AACE CLI & SDK.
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

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import m8_b4_safety_amp_verify as b4
import m8_sdk_package as package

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

# Frozen SHA-256 digests and UTF-8 half-open callsite spans from ad2ea38388:tests/m9/edits/cases.json
EDITS_1364 = {
    "base": (
        582,
        "b06a09cbee3de21eddf2760f2fa9f4173161a8677f54024859fdae2104bc394e",
        ((453, 465), (478, 490), (503, 515)),
        42,
    ),
    "shift": (
        583,
        "55ecd1eaf9e89e9170a3df23f580e5a1f67f4e9c10202d65469370a9e5f1567e",
        ((454, 466), (479, 491), (504, 516)),
        42,
    ),
    "body": (
        586,
        "29e8e6ff7266a1d292bb98179727120778afa59c92f61f92d1b17258b0b05ee0",
        ((457, 469), (482, 494), (507, 519)),
        0,
    ),
    "signature": (
        600,
        "5d3164f7eec96b06239f6ae81919a730849be3448e214038f97d4d0be950f588",
        ((462, 477), (490, 505), (518, 533)),
        42,
    ),
    "missing": (
        575,
        "a525034be7c4387878b9a70bca2f395e968c3db2304831723da7e42006fa1a15",
        ((446, 458), (471, 483), (496, 508)),
        None,
    ),
    "restore": (
        582,
        "b06a09cbee3de21eddf2760f2fa9f4173161a8677f54024859fdae2104bc394e",
        ((453, 465), (478, 490), (503, 515)),
        42,
    ),
}

LOCK_1086 = {
    "mut-reborrow": (
        "d6a1703e6f9e136f53197b3c4a5c036cf1630a3bd343a9a69ec624effbadf7de",
        (88, 93),
    ),
    "mut-alias-rejected": (
        "daeb99a19701c68c91d86da8edf5d16e423da5a56bb614a4e25be168255d0f7e",
        ((114, 119), (121, 126)),
    ),
}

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
            require(frag.startswith(b"choose(") and frag.endswith(b")"), f"1364 {name} span {lo}..{hi}: {frag!r}")
    require(versions["missing"][478:479] == b"b", "1364 missing arg b span 478..479")
    return versions


def extract_1086() -> dict[str, bytes]:
    raw = CORPUS_1086.read_bytes()
    out: dict[str, bytes] = {}
    for key, (exp_sha, spans) in LOCK_1086.items():
        tail = raw.split(f'id: "av.parity.1086.{key}"\n'.encode(), 1)[1]
        src = tail.split(b"```auto\n", 1)[1].split(b"```", 1)[0]
        require(sha256_bytes(src) == exp_sha, f"1086 {key} sha drift")
        if key == "mut-reborrow":
            lo, hi = spans
            require(src[lo:hi] == b"p.mut", f"1086 mut-reborrow span {lo}..{hi}")
        else:
            (lo1, hi1), (lo2, hi2) = spans
            require(src[lo1:hi1] == b"p.mut" and src[lo2:hi2] == b"p.mut", "1086 mut-alias spans")
        out[key] = src
    return out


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


def parse_facts_page(text: str) -> dict:
    lines = [ln for ln in text.splitlines() if ln]
    require(lines and lines[0] == "HEADER aac.checked-instance-facts/1", f"bad header: {lines[:2]}")
    require(lines[-1].startswith("PAGE-DIGEST "), "missing PAGE-DIGEST")
    payload = "\n".join(lines[:-1]) + "\n"
    stated_digest = lines[-1].split(" ", 1)[1]
    computed = b4.blake3_hash(payload.encode()).hex()
    require(stated_digest == computed, f"page digest mismatch: {stated_digest} != {computed}")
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
    return {"meta": meta, "records": records, "digest": stated_digest, "raw": text}


def resign_facts_page(text: str) -> str:
    """Recompute PAGE-DIGEST after semantic tampering to prove consumer checks real invariants."""
    lines = [ln for ln in text.splitlines() if ln and not ln.startswith("PAGE-DIGEST ")]
    payload = "\n".join(lines) + "\n"
    digest = b4.blake3_hash(payload.encode()).hex()
    return payload + f"PAGE-DIGEST {digest}\n"


def validate_sdk_and_cli(cli_path: Path, sdk_path: Path, linker_path: Path) -> dict:
    res = package.validate_sdk_dir(sdk_path)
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


def write_project(proj_dir: Path, modules: dict[str, bytes]) -> None:
    proj_dir.mkdir(parents=True, exist_ok=True)
    for mod, data in modules.items():
        p = proj_dir / f"{mod}.at"
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(data)


def run_cli(cli_path: Path, sdk_path: Path, linker_path: Path, ident: dict, cmd: str, proj: Path, cache_dir: Path, out_dir: Path) -> tuple[int, dict]:
    cache_dir.mkdir(parents=True, exist_ok=True)
    out_dir.mkdir(parents=True, exist_ok=True)
    argv = [
        str(cli_path),
        "--ace-impl=auto",
        "--sdk-root",
        str(sdk_path),
        "--cache-dir",
        str(cache_dir),
        cmd,
        "--package",
        "app",
        "--project",
        str(proj),
    ]
    if cmd == "build":
        argv += ["--out", str(out_dir / "app.elf"), "--linker", str(linker_path)]
    proc = subprocess.run(argv, cwd=proj, env={}, capture_output=True, timeout=9)
    receipt = json.loads(proc.stdout.decode())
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
    effect_budget: int | None = None,
    cancel: bool = False,
    steps: int = 200000000,
) -> tuple[str, Path]:
    work_dir.mkdir(parents=True, exist_ok=True)
    report_path = work_dir / "report.txt"
    abc_path = work_dir / "s.abc"
    if abc_path.exists():
        abc_path.unlink()
    env = {
        "A2X_RT_BUDGET": "2199023255552",
        "AAC1047_STEPS": str(steps),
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
    if effect_budget is not None:
        env["AAC1538_EFFECT_BUDGET"] = str(effect_budget)
    if cancel:
        env["AAC1538_CANCEL"] = "1"
    proc = subprocess.run(
        [str(sdk_path / "bin/aac1053-compile.exe")],
        cwd=proj,
        env=env,
        capture_output=True,
        timeout=9,
    )
    require(proc.returncode == 0, f"aac exited {proc.returncode}: {proc.stderr.decode('utf-8', 'replace')}")
    return report_path.read_text(), abc_path


def admit_facts(sdk_path: Path, proj: Path, inventory: list[str], work_dir: Path, facts_path: Path, *, min_gen: int | None = None) -> str:
    rep, abc = run_aac_facts(
        sdk_path,
        proj,
        inventory,
        work_dir,
        hir_mode="admit-checked-facts",
        facts_in=facts_path,
        min_gen=min_gen,
    )
    require(not abc.exists(), f"admit-checked-facts emitted unexpected ABC: {abc}")
    return rep.strip()


def assert_admitted(sdk_path: Path, proj: Path, inventory: list[str], work_dir: Path, facts_path: Path, *, min_gen: int | None = None) -> None:
    rep = admit_facts(sdk_path, proj, inventory, work_dir, facts_path, min_gen=min_gen)
    require(rep == "ADMITTED aac.checked-instance-facts/1", f"expected ADMITTED, got: {rep!r}")


def assert_rejected_at_consumer(sdk_path: Path, proj: Path, inventory: list[str], work_dir: Path, tampered_text: str, expected_substr: str, *, min_gen: int | None = None) -> str:
    work_dir.mkdir(parents=True, exist_ok=True)
    bad_path = work_dir / "tampered.facts"
    bad_path.write_text(tampered_text)
    rep = admit_facts(sdk_path, proj, inventory, work_dir, bad_path, min_gen=min_gen)
    require(rep.startswith("ERROR ") and expected_substr in rep, f"expected consumer rejection {expected_substr!r}, got: {rep!r}")
    return rep


# ---------------------------------------------------------------------------
# V-01..V-05 candidate suites
# ---------------------------------------------------------------------------

def run_v01(cli: Path, sdk: Path, linker: Path, ident: dict, root: Path, edits: dict[str, bytes]) -> dict:
    t0 = perf_counter()
    v01_dir = root / "v01"
    proj = v01_dir / "proj1364"
    facts_path = v01_dir / "published.facts"
    obs = {}

    # 1. Sequential edits on ONE project: base -> shift -> body -> signature
    for idx, ver in enumerate(("base", "shift", "body", "signature"), start=1):
        write_project(proj, {"main": edits[ver]})
        rep, abc = run_aac_facts(sdk, proj, ["main"], v01_dir / f"aac-{ver}", facts_out=facts_path, gen=idx)
        require(not rep.startswith("ERROR ") and abc.is_file(), f"v01 {ver} failed: {rep}")
        parsed = parse_facts_page(facts_path.read_text())
        require(parsed["meta"]["CLASS"] == "published" and parsed["meta"]["PUBLISHABLE"] == "true", f"v01 {ver} class")
        require(parsed["meta"]["EVALUABLE"] == "true", f"v01 {ver} evaluable")
        exp_len, exp_sha, exp_spans, exp_exit = EDITS_1364[ver]
        src_row = parsed["records"]["SOURCE"][0]
        require(src_row[1:5] == ["0", "app.main", str(exp_len), exp_sha], f"v01 {ver} SOURCE: {src_row}")
        insts = parsed["records"]["INSTANCE"]
        sites = parsed["records"]["CALLSITE"]
        slots = parsed["records"]["SLOT"]
        require(len(insts) == 2, f"v01 {ver} expected 2 instances, got {len(insts)}")
        require(len(sites) == 3, f"v01 {ver} expected 3 callsites, got {len(sites)}")
        require(len(slots) == 6, f"v01 {ver} expected 6 slots, got {len(slots)}")
        # Every instance HIR-verified with distinct hir_def and ordered args
        by_args = {row[5]: row for row in insts}
        require(set(by_args.keys()) == {"Alpha,Beta", "Beta,Alpha"}, f"v01 {ver} args: {by_args.keys()}")
        for row in insts:
            require(row[13] == "true" and row[12].startswith("d"), f"v01 {ver} HIR unverified: {row}")
        require(by_args["Alpha,Beta"][12] != by_args["Beta,Alpha"][12], f"v01 {ver} same HIR def")
        # Calls 1 & 3 share Alpha,Beta key & hir_def; Call 2 is Beta,Alpha
        got_spans = tuple(tuple(int(x) for x in s[4].split("..")) for s in sites)
        require(got_spans == exp_spans, f"v01 {ver} spans {got_spans} != {exp_spans}")
        require(sites[0][6] == sites[2][6] != sites[1][6], f"v01 {ver} callsite instance sharing")
        require(sites[0][7] == sites[2][7] != sites[1][7], f"v01 {ver} callsite key sharing")
        require(sites[0][10] == sites[2][10] == by_args["Alpha,Beta"][12], f"v01 {ver} callsite HIR def")
        require(sites[1][10] == by_args["Beta,Alpha"][12], f"v01 {ver} call 2 HIR def")
        assert_admitted(sdk, proj, ["main"], v01_dir / f"admit-{ver}", facts_path, min_gen=idx)
        obs[ver] = {
            "logical": by_args["Alpha,Beta"][7],
            "sig": by_args["Alpha,Beta"][8],
            "body": by_args["Alpha,Beta"][9],
            "key_ab": by_args["Alpha,Beta"][10],
            "key_ba": by_args["Beta,Alpha"][10],
            "spans": [list(sp) for sp in got_spans],
            "digest": parsed["digest"],
        }
        # Verify CLI check + run on base, shift, body, signature
        rc_r, rec_r = run_cli(cli, sdk, linker, ident, "run", proj, v01_dir / f"cli-cache-{ver}", v01_dir / f"cli-out-{ver}")
        require(rc_r == 0 and rec_r["ok"] and rec_r["aav_status"] == "OK" and rec_r["aav_result"] == f"i32:{exp_exit}", f"v01 {ver} CLI run: {rec_r}")

    # Edit invariants: shift preserves sig+body; body preserves sig & changes body; signature changes sig
    require(obs["shift"]["sig"] == obs["base"]["sig"] and obs["shift"]["body"] == obs["base"]["body"], "shift changed sig/body")
    require(obs["body"]["sig"] == obs["base"]["sig"] and obs["body"]["body"] != obs["base"]["body"], "body failed sig-preservation")
    require(obs["signature"]["sig"] != obs["base"]["sig"], "signature did not change sig")

    # 2. Control: Multi-module same-name declarations (`app.main.choose` & `app.helper.choose`)
    mm_proj = v01_dir / "proj-multimod"
    mm_main = edits["base"].replace(
        b"fn main() int {",
        b"use app.helper.helper\nfn main() int {\n    let h = helper()\n    if h != 42 { return 0 }\n",
    )
    mm_helper = edits["base"].replace(b"fn main()", b"pub fn helper()")
    write_project(mm_proj, {"main": mm_main, "helper": mm_helper})
    mm_facts = v01_dir / "multimod.facts"
    rep, abc = run_aac_facts(sdk, mm_proj, ["main", "helper"], v01_dir / "aac-multimod", facts_out=mm_facts, gen=1)
    require(not rep.startswith("ERROR ") and abc.is_file(), f"v01 multimod failed: {rep}")
    mp = parse_facts_page(mm_facts.read_text())
    require(len(mp["records"]["INSTANCE"]) == 4, f"multimod expected 4 instances (2 per module), got {len(mp['records']['INSTANCE'])}")
    require(len(mp["records"]["CALLSITE"]) == 6, f"multimod expected 6 callsites, got {len(mp['records']['CALLSITE'])}")
    mods_seen = {row[3] for row in mp["records"]["INSTANCE"]}
    logs_seen = {row[7] for row in mp["records"]["INSTANCE"]}
    hdefs_seen = {row[12] for row in mp["records"]["INSTANCE"]}
    require(mods_seen == {"app.main", "app.helper"}, f"multimod decl modules: {mods_seen}")
    require(len(logs_seen) == 2, f"multimod same-name logical_ids collided: {logs_seen}")
    require(len(hdefs_seen) == 4, f"multimod HIR defs collided: {hdefs_seen}")
    assert_admitted(sdk, mm_proj, ["main", "helper"], v01_dir / "admit-multimod", mm_facts, min_gen=1)

    # 3. Control: UTF-8 multibyte shift (Chinese comment)
    zh_prefix = "// 中文偏移测试：验证 UTF-8 字节半开区间\n".encode("utf-8")
    zh_src = zh_prefix + edits["base"]
    zh_proj = v01_dir / "proj-zh"
    write_project(zh_proj, {"main": zh_src})
    zh_facts = v01_dir / "zh.facts"
    rep, _ = run_aac_facts(sdk, zh_proj, ["main"], v01_dir / "aac-zh", facts_out=zh_facts, gen=1)
    require(not rep.startswith("ERROR "), f"v01 zh failed: {rep}")
    zp = parse_facts_page(zh_facts.read_text())
    shift_b = len(zh_prefix)
    exp_zh = tuple((lo + shift_b, hi + shift_b) for lo, hi in EDITS_1364["base"][2])
    got_zh = tuple(tuple(int(x) for x in s[4].split("..")) for s in zp["records"]["CALLSITE"])
    require(got_zh == exp_zh, f"v01 zh byte spans {got_zh} != {exp_zh}")
    zh_ab = {row[5]: row for row in zp["records"]["INSTANCE"]}["Alpha,Beta"]
    require(zh_ab[8] == obs["base"]["sig"] and zh_ab[9] == obs["base"]["body"], "v01 zh changed sig/body")
    assert_admitted(sdk, zh_proj, ["main"], v01_dir / "admit-zh", zh_facts, min_gen=1)

    # 4. Control: Nested generic forwarding (`outer<T>` -> `inner<T>`)
    fwd_src = (
        b"spec First { fn first() int }\n"
        b"type Alpha as First { n int\n fn first() int { return .n } }\n"
        b"fn inner<T has First>(x T) int { return x.first() }\n"
        b"fn outer<T has First>(x T) int { return inner(x) }\n"
        b"fn main() int { let a = Alpha { n: 42 }; return outer(a) }\n"
    )
    fwd_proj = v01_dir / "proj-fwd"
    write_project(fwd_proj, {"main": fwd_src})
    fwd_facts = v01_dir / "fwd.facts"
    rep, _ = run_aac_facts(sdk, fwd_proj, ["main"], v01_dir / "aac-fwd", facts_out=fwd_facts, gen=1)
    require(not rep.startswith("ERROR "), f"v01 fwd failed: {rep}")
    fp = parse_facts_page(fwd_facts.read_text())
    inst_names = [row[6] for row in fp["records"]["INSTANCE"]]
    require("outer_Alpha" in inst_names and "inner_Alpha" in inst_names, f"v01 fwd instances: {inst_names}")
    outer_lo = fwd_src.index(b"outer(a)")
    outer_span = f"{outer_lo}..{outer_lo + len(b'outer(a)')}"
    fwd_sites = {s[8]: s for s in fp["records"]["CALLSITE"]}
    require(fwd_sites["outer_Alpha"][4] == outer_span and fwd_sites["outer_Alpha"][11] == "-", f"v01 fwd outer site: {fwd_sites['outer_Alpha']}")
    require(fwd_sites["inner_Alpha"][4] == outer_span and fwd_sites["inner_Alpha"][11] == f"0:{outer_span}", f"v01 fwd inner site: {fwd_sites['inner_Alpha']}")
    assert_admitted(sdk, fwd_proj, ["main"], v01_dir / "admit-fwd", fwd_facts, min_gen=1)

    return {"ok": True, "elapsed_s": perf_counter() - t0, "edits": obs}


def run_v02(cli: Path, sdk: Path, linker: Path, ident: dict, root: Path, edits: dict[str, bytes]) -> dict:
    t0 = perf_counter()
    v02_dir = root / "v02"
    proj = v02_dir / "proj"
    facts_path = v02_dir / "published.facts"
    diag_path = v02_dir / "missing.diag.facts"

    # Seed good page from base (gen=1)
    write_project(proj, {"main": edits["base"]})
    rep, _ = run_aac_facts(sdk, proj, ["main"], v02_dir / "aac-seed", facts_out=facts_path, gen=1)
    require(not rep.startswith("ERROR "), f"v02 seed failed: {rep}")
    base_bytes = facts_path.read_bytes()
    base_sha = sha256_bytes(base_bytes)
    base_ino = facts_path.stat().st_ino

    # Switch project to `missing` (Beta drops First, keeps methods)
    write_project(proj, {"main": edits["missing"]})
    rc_c, rec_c = run_cli(cli, sdk, linker, ident, "check", proj, v02_dir / "cli-miss-c", v02_dir / "out-miss-c")
    require(rc_c == 1 and not rec_c["ok"] and rec_c["verdict"] == "diagnostics", f"v02 missing check: {rec_c}")
    diag0 = rec_c["diagnostics"][0]
    require(
        diag0["code"] == "source.instances-bound"
        and diag0["location"] == "module=0 span=471..483"
        and "(slot 1, arg 0 478..479)" in diag0["message"],
        f"v02 missing CLI diag: {diag0}",
    )
    rep_m, abc_m = run_aac_facts(sdk, proj, ["main"], v02_dir / "aac-missing", facts_out=facts_path, diag_out=diag_path, gen=2)
    require(rep_m.startswith("ERROR source.instances-bound 0 471..483 resolve "), f"v02 missing aac: {rep_m}")
    require(not abc_m.exists(), "v02 missing emitted ABC")
    # Existing good page MUST be preserved untouched!
    require(facts_path.read_bytes() == base_bytes and facts_path.stat().st_ino == base_ino, "v02 missing altered prior good page")
    # Diagnostic-only partial facts retain all 3 callsites (calls 1 & 3 resolved, call 2 conflict at 478..479 slot 1 First)
    dp = parse_facts_page(diag_path.read_text())
    require(dp["meta"]["CLASS"] == "diagnostic-only" and dp["meta"]["PUBLISHABLE"] == "false" and dp["meta"]["EVALUABLE"] == "false", f"v02 diag meta: {dp['meta']}")
    dsites = dp["records"]["CALLSITE"]
    require(len(dsites) == 3, f"v02 missing diag callsites: {dsites}")
    require((dsites[0][4], dsites[0][12]) == ("446..458", "resolved"), f"v02 call 1 partial: {dsites[0]}")
    require((dsites[1][4], dsites[1][12]) == ("471..483", "conflict"), f"v02 call 2 conflict: {dsites[1]}")
    require((dsites[2][4], dsites[2][12]) == ("496..508", "resolved"), f"v02 call 3 partial: {dsites[2]}")
    slot_call2_1 = [s for s in dp["records"]["SLOT"] if s[1] == "S1" and s[2] == "1"][0]
    require(slot_call2_1[5] == "Beta" and slot_call2_1[7] == "478..479" and slot_call2_1[8] == "First" and slot_call2_1[9] == "conflict", f"v02 slot: {slot_call2_1}")
    # Diagnostic-only page MUST be rejected at real consumer!
    assert_rejected_at_consumer(sdk, proj, ["main"], v02_dir / "admit-diag", diag_path.read_text(), "consumer.diagnostic-only")

    # Restore -> byte-identical to independent cold build at same gen=10!
    write_project(proj, {"main": edits["restore"]})
    rep_r, abc_r = run_aac_facts(sdk, proj, ["main"], v02_dir / "aac-restore", facts_out=facts_path, gen=10)
    require(not rep_r.startswith("ERROR ") and abc_r.is_file(), f"v02 restore failed: {rep_r}")
    cold_proj = v02_dir / "proj-cold"
    cold_facts = v02_dir / "cold.facts"
    write_project(cold_proj, {"main": edits["base"]})
    rep_cold, _ = run_aac_facts(sdk, cold_proj, ["main"], v02_dir / "aac-cold", facts_out=cold_facts, gen=10)
    require(not rep_cold.startswith("ERROR "), f"v02 cold failed: {rep_cold}")
    require(facts_path.read_bytes() == cold_facts.read_bytes(), "v02 restore != cold build")
    assert_admitted(sdk, proj, ["main"], v02_dir / "admit-restore", facts_path, min_gen=10)

    # Tamper controls at REAL consumer (with recomputed PAGE-DIGEST to prove semantic checks!)
    good_text = facts_path.read_text()
    # 1. Tamper slot 1 (raw + re-signed)
    raw_tamper = good_text.replace("SLOT S0 1 T type Alpha 0 460..461 First resolved", "SLOT S0 1 T type Beta 0 460..461 First resolved", 1)
    assert_rejected_at_consumer(sdk, proj, ["main"], v02_dir / "tamper-slot-raw", raw_tamper, "consumer.digest-mismatch")
    assert_rejected_at_consumer(sdk, proj, ["main"], v02_dir / "tamper-slot-resigned", resign_facts_page(raw_tamper), "consumer.slot-mismatch")
    # 2. Swap callsite 1 & callsite 3 provenance (re-signed):
    #    (a) span-only swap caught by structural slot-span containment
    swapped_span = (
        good_text.replace("453..465", "TEMP_SPAN", 1)
        .replace("503..515", "453..465", 1)
        .replace("TEMP_SPAN", "503..515", 1)
    )
    assert_rejected_at_consumer(sdk, proj, ["main"], v02_dir / "tamper-swap-span", resign_facts_page(swapped_span), "consumer.slot-span-outside-callsite")
    #    (b) coherent callsite + slot swap caught by live callsite provenance cross-check
    swapped_full = (
        swapped_span.replace("460..461", "TEMP_A1").replace("510..511", "460..461").replace("TEMP_A1", "510..511")
        .replace("463..464", "TEMP_A2").replace("513..514", "463..464").replace("TEMP_A2", "513..514")
    )
    assert_rejected_at_consumer(sdk, proj, ["main"], v02_dir / "tamper-swap-full", resign_facts_page(swapped_full), "consumer.callsite-provenance-mismatch")
    # 3. Associate with old/different source version (shift project vs base page)
    shift_proj = v02_dir / "proj-shift"
    write_project(shift_proj, {"main": edits["shift"]})
    assert_rejected_at_consumer(sdk, shift_proj, ["main"], v02_dir / "tamper-stale-src", good_text, "consumer.stale-source-version")
    # 4. Delete callee definition / corrupt HIR def (re-signed)
    del_def = good_text.replace("choose_Beta_Alpha", "choose_Deleted_Def", 1)
    assert_rejected_at_consumer(sdk, proj, ["main"], v02_dir / "tamper-del-def", resign_facts_page(del_def), "consumer.instance-mismatch")

    return {"ok": True, "elapsed_s": perf_counter() - t0, "base_sha": base_sha, "restore_cold_equal": True}


def run_v03(cli: Path, sdk: Path, linker: Path, ident: dict, root: Path, edits: dict[str, bytes]) -> dict:
    t0 = perf_counter()
    v03_dir = root / "v03"
    base = edits["base"]

    def check_case(name: str, src: bytes, *, gen: int = 1, effect_budget: int | None = None) -> tuple[dict, Path, Path]:
        pdir = v03_dir / f"proj-{name}"
        write_project(pdir, {"main": src})
        fpath = v03_dir / f"{name}.facts"
        dpath = v03_dir / f"{name}.diag.facts"
        rep, _ = run_aac_facts(
            sdk, pdir, ["main"], v03_dir / f"aac-{name}",
            facts_out=fpath, diag_out=dpath, gen=gen, effect_budget=effect_budget,
        )
        if effect_budget is not None:
            require(rep.startswith("ERROR resource.semantic ") and not fpath.exists() and dpath.is_file(), f"v03 {name} budget: {rep}")
            return parse_facts_page(dpath.read_text()), pdir, dpath
        require(not rep.startswith("ERROR ") and fpath.is_file(), f"v03 {name} failed: {rep}")
        return parse_facts_page(fpath.read_text()), pdir, fpath

    # 1. Pure 1364 baseline
    pure_p, pure_proj, pure_fpath = check_case("pure", base)
    eff_by_def = {e[4]: e for e in pure_p["records"]["EFFECT"]}
    require(eff_by_def["choose_Alpha_Beta"][5:8] == ["pure", "resolved", "none"], f"v03 pure AB: {eff_by_def['choose_Alpha_Beta']}")
    require(eff_by_def["choose_Beta_Alpha"][5:8] == ["pure", "resolved", "none"], f"v03 pure BA: {eff_by_def['choose_Beta_Alpha']}")
    deps_ab = {(d[2], d[4]) for d in pure_p["records"]["POS-DEP"] if d[1] == eff_by_def["choose_Alpha_Beta"][1]}
    require(("method", "Alpha.first") in deps_ab and ("method", "Beta.second") in deps_ab and ("field", "Alpha.n") in deps_ab, f"v03 pure deps: {deps_ab}")

    # 2. Indirect print (including via helper)
    src_print = base.replace(
        b"    fn second() int { return 2 }\n",
        b"    fn second() int { return log_val(2) }\n",
    ).replace(
        b"spec First",
        b"fn log_val(v int) int { print(\"side\"); return v }\nspec First",
    )
    pr_p, pr_proj, pr_fpath = check_case("indirect-print", src_print)
    pr_eff = {e[4]: e for e in pr_p["records"]["EFFECT"]}["choose_Alpha_Beta"]
    require(pr_eff[5] == "impure" and "console" in pr_eff[7], f"v03 print: {pr_eff}")
    pr_chains = [c[3] for c in pr_p["records"]["EFFECT-CHAIN"] if c[1] == pr_eff[1]]
    require(any("choose_Alpha_Beta->Beta.second->log_val->console:print" in c for c in pr_chains), f"v03 print chain: {pr_chains}")
    require(pr_p["meta"]["EVALUABLE"] == "false", "v03 print must not be evaluable")

    # 3. Unexecuted conditional branch STILL counts as possible effect!
    src_dead = base.replace(
        b"    fn second() int { return 2 }\n",
        b"    fn second() int { if (false) { print(\"dead\") }\n return 2 }\n",
    )
    dead_p, _, _ = check_case("dead-branch", src_dead)
    dead_eff = {e[4]: e for e in dead_p["records"]["EFFECT"]}["choose_Alpha_Beta"]
    require(dead_eff[5] == "impure" and "console" in dead_eff[7], f"v03 dead branch: {dead_eff}")

    # 4. Indirect global write
    src_write = base.replace(
        b"    fn second() int { return 2 }\n",
        b"    fn second() int { bump_g(); return 2 }\n",
    ).replace(
        b"fn choose<",
        b"var g int = 0\nfn bump_g() { g = g + 1 }\nfn choose<",
    )
    wr_p, _, _ = check_case("indirect-write", src_write)
    wr_eff = {e[4]: e for e in wr_p["records"]["EFFECT"]}["choose_Alpha_Beta"]
    require(wr_eff[5] == "impure" and "write" in wr_eff[7], f"v03 write: {wr_eff}")
    wr_chains = [c[3] for c in wr_p["records"]["EFFECT-CHAIN"] if c[1] == wr_eff[1]]
    require(any("choose_Alpha_Beta->Beta.second->bump_g->write:global:g" in c for c in wr_chains), f"v03 write chain: {wr_chains}")

    # 5. Indirect platform/foreign call (`clock_mono_ms`)
    src_plat = base.replace(
        b"    fn second() int { return 2 }\n",
        b"    fn second() int { return read_clock() }\n",
    ).replace(
        b"fn choose<",
        b"fn read_clock() int { let t = clock_mono_ms(); if (t < 0) { return 1 }; return 2 }\nfn choose<",
    )
    pl_p, _, _ = check_case("indirect-platform", src_plat)
    pl_eff = {e[4]: e for e in pl_p["records"]["EFFECT"]}["choose_Alpha_Beta"]
    require(pl_eff[5] == "impure" and "platform" in pl_eff[7], f"v03 platform: {pl_eff}")
    pl_chains = [c[3] for c in pl_p["records"]["EFFECT-CHAIN"] if c[1] == pl_eff[1]]
    require(any("choose_Alpha_Beta->Beta.second->read_clock->platform:clock_mono_ms" in c for c in pl_chains), f"v03 platform chain: {pl_chains}")

    # 6. Unknown / dynamic edge (closure parameter call -> unknown, never pure!)
    src_unk = (
        b"fn apply(f fn(int) int, x int) int { return f(x) }\n"
        b"fn inc(v int) int { return v + 1 }\n"
        b"fn main() int { return apply(inc, 41) }\n"
    )
    uk_p, uk_proj, uk_fpath = check_case("unknown-dynamic", src_unk)
    uk_eff = {e[4]: e for e in uk_p["records"]["EFFECT"]}["apply"]
    require(uk_eff[5] == "unknown" and uk_eff[6] == "unknown" and int(uk_eff[9]) >= 1, f"v03 unknown: {uk_eff}")

    # 6b. F-01 regressions: `mut` param field write, `mut fn` receiver method, and pure local `var` control
    src_mut_param = (
        b"type Box { n int }\n"
        b"fn write_box(mut b Box) { b.n = 99 }\n"
        b"fn main() int { var b = Box { n: 1 }; write_box(b.mut); return b.n }\n"
    )
    mp_p, mp_proj, mp_fpath = check_case("mut-param-write", src_mut_param)
    mp_effs = {e[4]: e for e in mp_p["records"]["EFFECT"]}
    require(mp_effs["write_box"][5] == "impure" and "write" in mp_effs["write_box"][7], f"v03 mut-param write_box: {mp_effs['write_box']}")
    require(mp_effs["main"][5] == "impure" and "write" in mp_effs["main"][7], f"v03 mut-param main: {mp_effs['main']}")
    require(mp_p["meta"]["EVALUABLE"] == "false", f"v03 mut-param must not be evaluable: {mp_p['meta']}")
    assert_admitted(sdk, mp_proj, ["main"], v03_dir / "admit-mut-param", mp_fpath, min_gen=1)

    src_mut_recv = (
        b"type Counter {\n"
        b"    n int\n"
        b"    mut fn bump() { .n = .n + 1 }\n"
        b"    fn get_n() int { return .n }\n"
        b"}\n"
        b"fn step_counter(mut c Counter) int { c.bump(); return c.get_n() }\n"
        b"fn main() int { var c = Counter { n: 41 }; return step_counter(c.mut) }\n"
    )
    mr_p, mr_proj, mr_fpath = check_case("mut-receiver-method", src_mut_recv)
    mr_effs = {e[4]: e for e in mr_p["records"]["EFFECT"]}
    require("Counter.bump" in mr_effs and mr_effs["Counter.bump"][5] == "impure" and "write" in mr_effs["Counter.bump"][7], f"v03 mut-recv bump: {mr_effs}")
    require(mr_effs["step_counter"][5] == "impure" and "write" in mr_effs["step_counter"][7], f"v03 mut-recv step_counter: {mr_effs['step_counter']}")
    require(mr_effs["main"][5] == "impure" and "write" in mr_effs["main"][7], f"v03 mut-recv main: {mr_effs['main']}")
    require(mr_p["meta"]["EVALUABLE"] == "false", f"v03 mut-recv must not be evaluable: {mr_p['meta']}")
    mr_raw = mr_fpath.read_text()
    require("__mutm_" not in mr_raw and "__MpRet_" not in mr_raw, f"v03 mut-recv leaked synthetic desugar names: {mr_raw}")
    assert_admitted(sdk, mr_proj, ["main"], v03_dir / "admit-mut-recv", mr_fpath, min_gen=1)

    src_local_var = (
        b"fn local_only(x int) int { var acc = x; acc = acc + 1; return acc }\n"
        b"fn main() int { return local_only(41) }\n"
    )
    lv_p, lv_proj, lv_fpath = check_case("local-var-pure", src_local_var)
    lv_effs = {e[4]: e for e in lv_p["records"]["EFFECT"]}
    require(lv_effs["local_only"][5:8] == ["pure", "resolved", "none"], f"v03 local var pure: {lv_effs['local_only']}")
    require(lv_p["meta"]["EVALUABLE"] == "true", f"v03 local var evaluable: {lv_p['meta']}")
    assert_admitted(sdk, lv_proj, ["main"], v03_dir / "admit-local-var", lv_fpath, min_gen=1)

    # 7. Dependency cycle (valid runtime recursion NOT rejected!) vs legal acyclic neighbor
    src_cyc = (
        b"spec First { fn first() int }\n"
        b"type Alpha as First { n int\n fn first() int { return .n } }\n"
        b"fn count_rec<T has First>(a T, n int) int {\n"
        b"    if (n <= 0) { return a.first() }\n"
        b"    return count_rec(a, n - 1)\n"
        b"}\n"
        b"fn once_ok<T has First>(a T) int { return a.first() }\n"
        b"fn main() int {\n"
        b"    let a = Alpha { n: 21 }\n"
        b"    return count_rec(a, 3) + once_ok(a)\n"
        b"}\n"
    )
    cy_p, cy_proj, _ = check_case("cycle-vs-acyclic", src_cyc)
    cy_effs = {e[4]: e for e in cy_p["records"]["EFFECT"]}
    require(cy_effs["count_rec_Alpha"][5] == "unproved-cycle" and cy_effs["count_rec_Alpha"][6] == "cycle" and int(cy_effs["count_rec_Alpha"][8]) >= 1, f"v03 cycle: {cy_effs['count_rec_Alpha']}")
    require(any(c[2] == "count_rec_Alpha" and c[3] == "count_rec_Alpha" for c in cy_p["records"]["CYCLE"]), f"v03 cycle edge: {cy_p['records']['CYCLE']}")
    require(cy_effs["once_ok_Alpha"][5] == "pure" and cy_effs["once_ok_Alpha"][6] == "resolved" and int(cy_effs["once_ok_Alpha"][8]) == 0, f"v03 acyclic neighbor: {cy_effs['once_ok_Alpha']}")
    # Valid runtime recursion MUST run and exit 42!
    rc_cy, rec_cy = run_cli(cli, sdk, linker, ident, "run", cy_proj, v03_dir / "cli-cyc", v03_dir / "out-cyc")
    require(rc_cy == 0 and rec_cy["ok"] and rec_cy["aav_status"] == "OK" and rec_cy["aav_result"] == "i32:42", f"v03 cycle CLI run: {rec_cy}")

    # 8. Budget exhaustion (distinguished from semantic conflict; preserves resolved signatures!)
    bud_p, _, _ = check_case("budget", base, effect_budget=2)
    require(bud_p["meta"]["CLASS"] == "diagnostic-only" and bud_p["meta"]["REFUSAL-STAGE"] == "budget", f"v03 budget meta: {bud_p['meta']}")
    require(len(bud_p["records"]["INSTANCE"]) == 2 and all(r[8] != "" and r[13] == "true" for r in bud_p["records"]["INSTANCE"]), "v03 budget erased resolved signatures!")
    require(any(e[5] == "unknown-budget" and e[6] == "budget" and e[10] == "1" for e in bud_p["records"]["EFFECT"]), f"v03 budget effect: {bud_p['records']['EFFECT']}")

    # 9. Tamper controls at real consumer (all with recomputed PAGE-DIGEST!):
    #    forge `pure`, delete POS-DEP, plus F-02 bypasses (EVALUABLE, TARGET, EFFECT-CHAIN, NEG-DEP)
    pr_text = pr_fpath.read_text()
    forged_pure = pr_text.replace(" impure resolved console ", " pure resolved none ", 1)
    assert_rejected_at_consumer(sdk, pr_proj, ["main"], v03_dir / "tamper-forge-pure", resign_facts_page(forged_pure), "consumer.forged-purity")
    # Also strip I0's EFFECT-CHAIN & re-sign (keeping other impure owners structurally valid) so live cross-check catches forged pure!
    forged_clean = "\n".join(
        ln for ln in forged_pure.splitlines() if not ln.startswith("EFFECT-CHAIN I0 ")
    ) + "\n"
    assert_rejected_at_consumer(sdk, pr_proj, ["main"], v03_dir / "tamper-forge-pure-clean", resign_facts_page(forged_clean), "consumer.effect-mismatch")
    # Delete one POS-DEP (`Beta.second`) from pure 1364 (re-signed)
    del_dep = "\n".join(
        ln for ln in pure_fpath.read_text().splitlines() if "method app.main Beta.second " not in ln
    ) + "\n"
    assert_rejected_at_consumer(sdk, pure_proj, ["main"], v03_dir / "tamper-del-dep", resign_facts_page(del_dep), "consumer.missing-dependency")
    # F-02 P-03g1: flip EVALUABLE false -> true on impure page (re-signed)
    forged_eval = pr_text.replace("\nEVALUABLE false\n", "\nEVALUABLE true\n", 1)
    assert_rejected_at_consumer(sdk, pr_proj, ["main"], v03_dir / "tamper-evaluable", resign_facts_page(forged_eval), "consumer.forged-evaluable")
    # F-02 P-03g2: alter TARGET Linux -> Windows (re-signed)
    forged_target = pr_text.replace("\nTARGET Linux\n", "\nTARGET Windows\n", 1)
    assert_rejected_at_consumer(sdk, pr_proj, ["main"], v03_dir / "tamper-target", resign_facts_page(forged_target), "consumer.target-mismatch")
    # F-02 P-03g3: strip all EFFECT-CHAIN lines from impure page (re-signed)
    no_chains = "\n".join(ln for ln in pr_text.splitlines() if not ln.startswith("EFFECT-CHAIN ")) + "\n"
    assert_rejected_at_consumer(sdk, pr_proj, ["main"], v03_dir / "tamper-strip-chains", resign_facts_page(no_chains), "consumer.missing-effect-chain")
    # F-02 P-03g4: delete NEG-DEP from unknown-dynamic page (re-signed)
    no_neg_dep = "\n".join(ln for ln in uk_fpath.read_text().splitlines() if not ln.startswith("NEG-DEP ")) + "\n"
    assert_rejected_at_consumer(sdk, uk_proj, ["main"], v03_dir / "tamper-del-neg-dep", resign_facts_page(no_neg_dep), "consumer.missing-neg-dep")

    return {"ok": True, "elapsed_s": perf_counter() - t0}


def run_v04(cli: Path, sdk: Path, linker: Path, ident: dict, root: Path, cases_1086: dict[str, bytes], cases_1370: dict[str, bytes]) -> dict:
    t0 = perf_counter()
    v04_dir = root / "v04"

    # 1. 1086 mut-reborrow: exclusive borrow at 88..93, readable after call ends
    p_reb = v04_dir / "proj-reborrow"
    write_project(p_reb, {"main": cases_1086["mut-reborrow"]})
    f_reb = v04_dir / "reborrow.facts"
    rep, abc = run_aac_facts(sdk, p_reb, ["main"], v04_dir / "aac-reborrow", facts_out=f_reb, gen=1)
    require(not rep.startswith("ERROR ") and abc.is_file(), f"v04 reborrow failed: {rep}")
    rp = parse_facts_page(f_reb.read_text())
    exc_rows = [r for r in rp["records"]["RESOURCE-ACCESS"] if r[9] == "exclusive" and r[5] == "88..93"]
    require(len(exc_rows) == 1 and exc_rows[0][8] == "1" and exc_rows[0][12] == "resolved" and exc_rows[0][14] != "-", f"v04 reborrow access: {rp['records']['RESOURCE-ACCESS']}")
    require(any(lu[6] == "88..93" and lu[5] == "1" for lu in rp["records"]["LAST-USE"]), f"v04 reborrow last-use: {rp['records']['LAST-USE']}")
    # F-01: 1086 mut-reborrow `bump(mut p P)` MUST be `impure/write` and page `EVALUABLE false`!
    reb_effs = {e[4]: e for e in rp["records"]["EFFECT"]}
    require(reb_effs["bump"][5] == "impure" and "write" in reb_effs["bump"][7], f"v04 reborrow bump effect: {reb_effs['bump']}")
    require(rp["meta"]["EVALUABLE"] == "false", f"v04 reborrow evaluable: {rp['meta']}")
    assert_admitted(sdk, p_reb, ["main"], v04_dir / "admit-reborrow", f_reb, min_gen=1)
    rc_r, rec_r = run_cli(cli, sdk, linker, ident, "run", p_reb, v04_dir / "cli-reb", v04_dir / "out-reb")
    require(rc_r == 0 and rec_r["ok"] and rec_r["aav_status"] == "OK" and rec_r["aav_result"] == "i32:42", f"v04 reborrow CLI: {rec_r}")

    # 2. 1086 mut-alias-rejected: second p.mut at 121..126 distinguished from first 114..119, state unchanged
    p_ali = v04_dir / "proj-alias"
    write_project(p_ali, {"main": cases_1086["mut-alias-rejected"]})
    f_ali = v04_dir / "alias.facts"
    d_ali = v04_dir / "alias.diag.facts"
    rep_a, abc_a = run_aac_facts(sdk, p_ali, ["main"], v04_dir / "aac-alias", facts_out=f_ali, diag_out=d_ali, gen=1)
    require(rep_a.startswith("ERROR verify.mut-conflict 0 121..126 ") and not abc_a.exists() and not f_ali.exists(), f"v04 alias: {rep_a}")
    ap = parse_facts_page(d_ali.read_text())
    require(ap["meta"]["CLASS"] == "diagnostic-only" and any(c[2] == "121..126" and "state_unchanged=true" in " ".join(c) for c in ap["records"]["RESOURCE-CONFLICT"]), f"v04 alias diag: {ap['records']['RESOURCE-CONFLICT']}")

    # 3. 1370 460 (consumed-before-wait): sync read ends at 93..99, async captures only n, cleanup s stays with caller
    p_460 = v04_dir / "proj-460"
    write_project(p_460, {"main": cases_1370["460"]})
    f_460 = v04_dir / "460.facts"
    rep_460, abc_460 = run_aac_facts(sdk, p_460, ["main"], v04_dir / "aac-460", facts_out=f_460, gen=1)
    require(not rep_460.startswith("ERROR ") and abc_460.is_file(), f"v04 460 failed: {rep_460}")
    p460 = parse_facts_page(f_460.read_text())
    sf = p460["records"]["SUSPEND-FACT"]
    require(any(r[1] == "SYNC-CALL" and r[3] == "93..99" and r[5] == "1" for r in sf), f"v04 460 SYNC-CALL: {sf}")
    require(any(r[1] == "BORROW-END" and r[3] == "93..99" and r[5] == "1" for r in sf), f"v04 460 BORROW-END: {sf}")
    require(any(r[1] == "CLEANUP-OWNER" and "borrow_ended=0:93..99" in r[10] for r in sf), f"v04 460 CLEANUP-OWNER: {sf}")
    require(p460["records"]["SUSPEND-STATUS"] == [["SUSPEND-STATUS", "resolved", "true"]], f"v04 460 status: {p460['records']['SUSPEND-STATUS']}")
    require(any(lu[6] == "93..99" and lu[7] == "suspend-borrow-end" for lu in p460["records"]["LAST-USE"]), f"v04 460 last-use: {p460['records']['LAST-USE']}")
    assert_admitted(sdk, p_460, ["main"], v04_dir / "admit-460", f_460, min_gen=1)

    # 4. 1370 470 (capture-rejects): rejected at 130..136, state unchanged, ZERO backfill from 460!
    p_470 = v04_dir / "proj-470"
    write_project(p_470, {"main": cases_1370["470"]})
    f_470 = v04_dir / "470.facts"
    d_470 = v04_dir / "470.diag.facts"
    rep_470, abc_470 = run_aac_facts(sdk, p_470, ["main"], v04_dir / "aac-470", facts_out=f_470, diag_out=d_470, gen=1)
    require(rep_470.startswith("ERROR verify.closure-borrow-escape 0 130..136 ") and not abc_470.exists() and not f_470.exists(), f"v04 470: {rep_470}")
    p470 = parse_facts_page(d_470.read_text())
    require(p470["meta"]["CLASS"] == "diagnostic-only" and p470["records"]["SUSPEND-STATUS"] == [["SUSPEND-STATUS", "conflict", "true"]], f"v04 470 diag: {p470['records']['SUSPEND-STATUS']}")
    # Backfilling 460's published facts into 470 MUST be rejected!
    assert_rejected_at_consumer(sdk, p_470, ["main"], v04_dir / "tamper-460-into-470", f_460.read_text(), "consumer.live-source-invalid")

    # 5. Tamper controls: replace resource generation & delete last-use record (both 1086 and 1370)
    reb_text = f_reb.read_text()
    bad_gen_reb = reb_text.replace(" 1 exclusive ", " 2 exclusive ").replace(" 1 88..93 access-exclusive", " 2 88..93 access-exclusive")
    assert_rejected_at_consumer(sdk, p_reb, ["main"], v04_dir / "tamper-reb-gen", resign_facts_page(bad_gen_reb), "consumer.resource-gen-mismatch")
    no_lu_reb = "\n".join(ln for ln in reb_text.splitlines() if not ln.startswith("LAST-USE ")) + "\n"
    assert_rejected_at_consumer(sdk, p_reb, ["main"], v04_dir / "tamper-reb-lastuse", resign_facts_page(no_lu_reb), "consumer.missing-last-use")

    text_460 = f_460.read_text()
    bad_gen_lines = []
    for ln in text_460.splitlines():
        if ln.startswith("SUSPEND-FACT SYNC-CALL "):
            toks = ln.split(" ")
            toks[5] = "9"
            ln = " ".join(toks)
        bad_gen_lines.append(ln)
    bad_gen_460 = "\n".join(bad_gen_lines) + "\n"
    assert_rejected_at_consumer(sdk, p_460, ["main"], v04_dir / "tamper-460-gen", resign_facts_page(bad_gen_460), "consumer.suspension-mismatch")
    no_lu_460 = "\n".join(ln for ln in text_460.splitlines() if not ln.startswith("LAST-USE ")) + "\n"
    assert_rejected_at_consumer(sdk, p_460, ["main"], v04_dir / "tamper-460-lastuse", resign_facts_page(no_lu_460), "consumer.missing-last-use")
    # F-02 P-04d: alter SUSPEND-STATUS resolved true -> none true (re-signed)
    bad_susp_st = text_460.replace("\nSUSPEND-STATUS resolved true\n", "\nSUSPEND-STATUS none true\n", 1)
    assert_rejected_at_consumer(sdk, p_460, ["main"], v04_dir / "tamper-460-susp-status", resign_facts_page(bad_susp_st), "consumer.suspend-status-mismatch")

    return {"ok": True, "elapsed_s": perf_counter() - t0}


def run_v05(cli: Path, sdk: Path, linker: Path, ident: dict, root: Path, edits: dict[str, bytes]) -> dict:
    t0 = perf_counter()
    v05_dir = root / "v05"
    proj = v05_dir / "proj"
    facts_path = v05_dir / "published.facts"

    # Publish initial good page at gen=5
    write_project(proj, {"main": edits["base"]})
    rep0, abc0 = run_aac_facts(sdk, proj, ["main"], v05_dir / "aac-good5", facts_out=facts_path, gen=5)
    require(not rep0.startswith("ERROR ") and abc0.is_file(), f"v05 seed failed: {rep0}")
    good_bytes = facts_path.read_bytes()
    good_sha = sha256_bytes(good_bytes)
    good_ino = facts_path.stat().st_ino

    def assert_good_preserved(label: str) -> None:
        require(
            facts_path.is_file()
            and facts_path.read_bytes() == good_bytes
            and facts_path.stat().st_ino == good_ino,
            f"v05 {label} corrupted prior good page",
        )

    # 1. Inject check failure (`missing` at gen=6)
    write_project(proj, {"main": edits["missing"]})
    d1 = v05_dir / "diag-fail.facts"
    rep1, abc1 = run_aac_facts(sdk, proj, ["main"], v05_dir / "aac-fail", facts_out=facts_path, diag_out=d1, gen=6)
    require(rep1.startswith("ERROR source.instances-bound ") and not abc1.exists(), f"v05 check-fail: {rep1}")
    require(parse_facts_page(d1.read_text())["meta"]["REFUSAL-STAGE"] == "resolve", "v05 fail stage")
    assert_good_preserved("check-failure")

    # 2. Inject cancellation (`AAC1538_CANCEL=1` at gen=6)
    write_project(proj, {"main": edits["base"]})
    d2 = v05_dir / "diag-cancel.facts"
    rep2, abc2 = run_aac_facts(sdk, proj, ["main"], v05_dir / "aac-cancel", facts_out=facts_path, diag_out=d2, gen=6, cancel=True)
    require(rep2.startswith("ERROR facts.cancelled ") and not abc2.exists(), f"v05 cancel: {rep2}")
    require(parse_facts_page(d2.read_text())["meta"]["REFUSAL-STAGE"] == "cancel", "v05 cancel stage")
    assert_good_preserved("cancel")

    # 3. Inject budget exhaustion (`AAC1538_EFFECT_BUDGET=2` at gen=6)
    d3 = v05_dir / "diag-budget.facts"
    rep3, abc3 = run_aac_facts(sdk, proj, ["main"], v05_dir / "aac-budget", facts_out=facts_path, diag_out=d3, gen=6, effect_budget=2)
    require(rep3.startswith("ERROR resource.semantic ") and not abc3.exists(), f"v05 budget: {rep3}")
    require(parse_facts_page(d3.read_text())["meta"]["REFUSAL-STAGE"] == "budget", "v05 budget stage")
    assert_good_preserved("budget")

    # 4. Inject late/stale generation (`gen=4 < existing 5` on valid `shift` source!)
    write_project(proj, {"main": edits["shift"]})
    d4 = v05_dir / "diag-stale.facts"
    rep4, abc4 = run_aac_facts(sdk, proj, ["main"], v05_dir / "aac-stale", facts_out=facts_path, diag_out=d4, gen=4)
    require(rep4.startswith("ERROR facts.stale-generation ") and not abc4.exists(), f"v05 stale-gen: {rep4}")
    require(parse_facts_page(d4.read_text())["meta"]["REFUSAL-STAGE"] == "stale-gen", "v05 stale stage")
    assert_good_preserved("stale-gen")

    # Subsequent real read of preserved good page against `base` STILL succeeds!
    write_project(proj, {"main": edits["base"]})
    assert_admitted(sdk, proj, ["main"], v05_dir / "admit-preserved", facts_path, min_gen=5)

    # Fix source to `signature` at gen=6 -> publishes new page identical to cold build!
    write_project(proj, {"main": edits["signature"]})
    rep5, abc5 = run_aac_facts(sdk, proj, ["main"], v05_dir / "aac-recover", facts_out=facts_path, gen=6)
    require(not rep5.startswith("ERROR ") and abc5.is_file(), f"v05 recover failed: {rep5}")
    new_bytes = facts_path.read_bytes()
    require(sha256_bytes(new_bytes) != good_sha, "v05 recover did not publish new page")
    assert_admitted(sdk, proj, ["main"], v05_dir / "admit-recovered", facts_path, min_gen=6)

    cold_proj = v05_dir / "proj-cold-sig"
    cold_facts = v05_dir / "cold-sig.facts"
    write_project(cold_proj, {"main": edits["signature"]})
    rep_cold, _ = run_aac_facts(sdk, cold_proj, ["main"], v05_dir / "aac-cold-sig", facts_out=cold_facts, gen=6)
    require(not rep_cold.startswith("ERROR "), f"v05 cold sig failed: {rep_cold}")
    require(new_bytes == cold_facts.read_bytes(), "v05 recovered page != cold build")

    return {"ok": True, "elapsed_s": perf_counter() - t0, "good_sha": good_sha, "recovered_sha": sha256_bytes(new_bytes)}


def run_self_test() -> None:
    t0 = perf_counter()
    edits = extract_1364_edits()
    cases_1086 = extract_1086()
    cases_1370 = extract_1370()
    # Oracle mutation controls (offline)
    sample = (
        "HEADER aac.checked-instance-facts/1\n"
        "CLASS published\nPUBLISHABLE true\nEVALUABLE true\nGENERATION 1\n"
        "PACKAGE app\nTARGET Linux\nFRONTEND generated-auto-av\n"
        "REFUSAL-STAGE none\nREFUSAL-CODE none\n"
    )
    signed = resign_facts_page(sample)
    parsed = parse_facts_page(signed)
    require(parsed["meta"]["CLASS"] == "published", "self-test parse")
    try:
        parse_facts_page(signed.replace("CLASS published", "CLASS tampered"))
    except AssertionError:
        pass
    else:
        raise AssertionError("self-test failed to detect digest tamper")
    elapsed = perf_counter() - t0
    require(elapsed <= 10.0, f"self-test over 10s: {elapsed:.3f}s")
    print(
        f"PLAN-1538 self-test PASS: 1364({len(edits)} edits), 1086({len(cases_1086)}), "
        f"1370({len(cases_1370)}), digest-oracle ok, elapsed={elapsed:.6f}s"
    )


def main() -> int:
    ap = argparse.ArgumentParser(description="PLAN-1538 checked instance facts suite")
    ap.add_argument("--self-test", action="store_true", help="Offline fixture/oracle self-test only")
    ap.add_argument("--cli", type=Path, help="Path to m8-aace-cli executable")
    ap.add_argument("--sdk", type=Path, help="Path to prepared AACE SDK directory")
    ap.add_argument("--out", type=Path, help="Output directory under plan-artifacts")
    ap.add_argument("--linker", type=Path, default=DEFAULT_LINKER, help="Path to rustup ld.lld")
    args = ap.parse_args()

    if args.self_test:
        run_self_test()
        return 0

    require(args.cli is not None and args.sdk is not None and args.out is not None, "require --cli, --sdk, and --out")
    t_start = perf_counter()
    ident = validate_sdk_and_cli(args.cli, args.sdk, args.linker)
    edits = extract_1364_edits()
    cases_1086 = extract_1086()
    cases_1370 = extract_1370()
    args.out.mkdir(parents=True, exist_ok=True)

    with ThreadPoolExecutor(max_workers=5) as pool:
        futs = {
            "V-01": pool.submit(run_v01, args.cli, args.sdk, args.linker, ident, args.out, edits),
            "V-02": pool.submit(run_v02, args.cli, args.sdk, args.linker, ident, args.out, edits),
            "V-03": pool.submit(run_v03, args.cli, args.sdk, args.linker, ident, args.out, edits),
            "V-04": pool.submit(run_v04, args.cli, args.sdk, args.linker, ident, args.out, cases_1086, cases_1370),
            "V-05": pool.submit(run_v05, args.cli, args.sdk, args.linker, ident, args.out, edits),
        }
        results = {k: fut.result() for k, fut in futs.items()}

    total = perf_counter() - t_start
    for k, res in results.items():
        require(res["ok"] and res["elapsed_s"] <= 10.0, f"{k} failed or >10s: {res}")
        print(f"{k} PASS {res['elapsed_s']:.6f}s")
    summary = {
        "schema": "plan1538.replay-summary/1",
        "sdk_digest": ident["sdk_digest"],
        "sdk_version": ident["sdk_version"],
        "cli_sha256": ident["cli_sha256"],
        "total_s": total,
        "results": results,
    }
    (args.out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(f"PLAN-1538 ALL V-01..V-05 PASS total={total:.6f}s sdk={ident['sdk_digest'][:16]}")
    require(total <= 10.0, f"PLAN-1538 total exceeded 10s: {total:.3f}s")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
