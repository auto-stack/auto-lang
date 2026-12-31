"""PLAN-1534 T-00 / T-02. Fixture/oracle self-test and product CLI replay.

Modes:
  --self-test                 Verify frozen fixtures and rejection oracles offline.
  --cli CLI --sdk SDK --out D Run V-01..V-05 against an explicit AACE CLI & SDK.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, replace
from hashlib import sha256
import json
import os
from os import environ
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter

from fixtures import ANCHOR, CASES

ROOT = Path(__file__).resolve().parents[4]
CORPUS = ROOT / "crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad"
SPEC_METHODS = ROOT / "crates/auto-lang/test/cases/language/15_generics/spec-methods.case.ad"
SPEC_DISPATCH = ROOT / "crates/auto-lang/test/cases/language/15_generics/spec-dispatch.case.ad"
SCOPE = Path(environ.get("AUTO_PLAN_ARTIFACTS", Path.home() / "autostack/plan-artifacts/plan-1534"))
DEFAULT_LINKER = Path(
    environ.get(
        "ACE_LINUX_ELF_LINKER",
        str(Path.home() / ".rustup/toolchains/stable-aarch64-unknown-linux-gnu/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"),
    )
)
COMMANDS = {"check", "run", "build", "emit-rust"}
CODE = "source.instances-bound"

BOUND_MSG_RE = re.compile(
    r"^type argument `([^`]+)` does not satisfy `([^`]+)` \(slot (\d+)(?:, arg (\d+) (\d+)\.\.(\d+))?\)$"
)
SLOT_MSG_RE = re.compile(
    r"^.+ \(slot (\d+)(?:, arg (\d+) (\d+)\.\.(\d+))?\)$"
)
LOC_RE = re.compile(r"^module=(\d+) span=(\d+)\.\.(\d+)$")


def require(ok, detail):
    if not ok:
        raise AssertionError(detail)


def sha256_path(path):
    return sha256(path.read_bytes()).hexdigest()


def extract_case(corpus_path, heading_name):
    marker = f"\n## Case: {heading_name}\n".encode()
    raw = corpus_path.read_bytes()
    require(marker in raw, f"missing case {heading_name} in {corpus_path}")
    block = raw.split(marker, 1)[1].split(b"\n## Case: ", 1)[0]
    source, _ = block.split(b'### Auto\npath: "main.at"\n\n```auto\n', 1)[1].split(b"```\n", 1)
    return source


def inputs():
    """Preserve the original main.at bytes, including the last LF."""
    sources, probes = {}, {}
    for block in CORPUS.read_bytes().split(b"\n## Case: ")[1:]:
        heading = block.splitlines()[0]
        if not heading.startswith(b"1364-"):
            continue
        name = heading[5:].decode()
        require(name not in sources and f'id: "av.parity.1364.{name}"'.encode() in block.splitlines(), name)
        source, tail = block.split(b'### Auto\npath: "main.at"\n\n```auto\n')[1].split(b"```\n", 1)
        sources[name] = source
        probes[name] = tail.split(b"### Probe av\n")[1].split(b"### Probe ", 1)[0].decode().splitlines()
    require(len(sources) == 7, "original 1364 coverage")
    before, after = b"type Beta as First, Second", b"type Beta as Second"
    mixed = sources[ANCHOR].replace(before, after)
    sources["mixed"] = mixed
    sources["swapped"] = mixed.replace(
        b"    let x = choose(a, b)\n    let y = choose(b, a)",
        "    // 换序\n    let y = choose(b, a)\n    let x = choose(a, b)".encode())
    for var in ("x", "z"):
        sources[f"legal-{var}"] = mixed.split(b"    let x =")[0] + (
            f"    let {var} = choose(a, b)\n    if {var} == 42 {{ return 42 }}\n"
            "    return 0\n}\n").encode()
    sources["restored"] = mixed.replace(after, before)
    require(sources["restored"] == sources[ANCHOR] and sources.keys() == CASES.keys(), "source set")
    return sources, probes


@dataclass(frozen=True)
class Conflict:
    """Test-side comparison key. Do not infer the slot from error prose."""
    call: tuple[int, int]
    argument: tuple[int, int]
    slot: int
    concrete: str
    bound: str
    module: int = 0
    arg_module: int = 0


# Keep first-error ordering independent of the per-slot worksheet, especially
# for Lookalike, where both slots fail, and the repeated Alpha/Beta calls.
FIRST = {
    "multi-bound-first-missing": Conflict((246, 284), (254, 268), 1, "SecondOnly", "First"),
    "multi-bound-second-missing": Conflict((264, 296), (287, 295), 2, "Plain", "Second"),
    "multi-bound-lookalike-unclaimed": Conflict((275, 311), (283, 296), 1, "Lookalike", "First"),
    "mixed": Conflict((471, 483), (478, 479), 1, "Beta", "First"),
    "swapped": Conflict((460, 472), (467, 468), 1, "Beta", "First"),
}


def first_conflict(name):
    return next((Conflict(call.span, arg.span, slot, arg.concrete, arg.bound)
                 for call in CASES[name][1]
                 for slot, arg in enumerate(call.args, 1) if not arg.satisfied), None)


def span_of(source, needle, start=0):
    require(source.count(needle, start) == 1, f"ambiguous slice {needle!r}")
    lo = source.index(needle, start)
    return lo, lo + len(needle)


def parse_bound_conflict(diag):
    """Extract structured Conflict from CLI diagnostic projection."""
    m_loc = LOC_RE.match(diag["location"])
    require(m_loc is not None, f"malformed location: {diag['location']!r}")
    mod, lo, hi = int(m_loc.group(1)), int(m_loc.group(2)), int(m_loc.group(3))
    m_msg = BOUND_MSG_RE.match(diag["message"])
    require(m_msg is not None, f"missing structured slot/arg detail: {diag['message']!r}")
    concrete, bound = m_msg.group(1), m_msg.group(2)
    slot = int(m_msg.group(3))
    require(m_msg.group(4) is not None, f"missing arg span in message: {diag['message']!r}")
    arg_mod, arg_lo, arg_hi = int(m_msg.group(4)), int(m_msg.group(5)), int(m_msg.group(6))
    return Conflict((lo, hi), (arg_lo, arg_hi), slot, concrete, bound, mod, arg_mod)


def parse_slot_location(diag):
    """Extract (mod, (lo, hi), slot, arg_mod, (arg_lo, arg_hi)) for non-bound errors."""
    m_loc = LOC_RE.match(diag["location"])
    require(m_loc is not None, f"malformed location: {diag['location']!r}")
    mod, lo, hi = int(m_loc.group(1)), int(m_loc.group(2)), int(m_loc.group(3))
    m_msg = SLOT_MSG_RE.match(diag["message"])
    require(m_msg is not None, f"missing slot/arg detail: {diag['message']!r}")
    slot = int(m_msg.group(1))
    require(m_msg.group(2) is not None, f"missing arg span: {diag['message']!r}")
    return mod, (lo, hi), slot, int(m_msg.group(2)), (int(m_msg.group(3)), int(m_msg.group(4)))


def verify_fixture(name, source, probe):
    digest, calls = CASES[name]
    require(sha256(source).hexdigest() == digest and source.endswith(b"\n"), name + " source drift")
    # Include every occurrence, even when the two outer calls have the same instance.
    positions = sorted(m.span() for text in {c.text for c in calls}
                       for m in re.finditer(re.escape(text.encode()), source))
    require(positions == [c.span for c in calls], name + " occurrences")
    for call in calls:
        lo, hi = call.span
        require(source[lo:hi] == call.text.encode(), name + " application")
        bounds = ("Base",) if call.text.startswith("Outer<") else ("First", "Second")
        require(tuple(arg.bound for arg in call.args) == bounds, name + " declaration slots")
        for arg in call.args:
            start, end = arg.span
            require(lo < start < end < hi and source[start:end] == arg.text.encode(), name + " argument")
            lo = end
    failure = first_conflict(name)
    require(failure == FIRST.get(name), name + " first conflict")
    if probe is not None:
        fields = ['stage: "resolve"', f'code: "{CODE}"',
                  f'message-contains: "does not satisfy `{failure.bound}`"'] if failure else ["exit: 42"]
        require(all(field in probe for field in fields), name + " original AV oracle")
    if name in (ANCHOR, "restored"):
        keys = [tuple(arg.concrete for arg in call.args) for call in calls]
        require(keys[0] == keys[2] != keys[1] and [c.value for c in calls] == [42, 43, 42]
                and b"if x == 42 && y == 43 && z == 42 { return 42 }" in source, name + " guard")
    elif name != "inherited-bound-nested-record":
        for call in calls:
            expected = 42 if all(a.satisfied for a in call.args) else None
            require(call.value == expected, name + " expected result")


def verify_conflict(name, source, observed):
    require(sha256(source).hexdigest() == CASES[name][0], "wrong source version")
    require(observed is not None and observed == FIRST.get(name), "wrong first conflict")


def verify_rejection(name, source, command, exit_code, receipt, report, observed, *, expected=None):
    """Compare the existing m8-aace-cli projection and raw AAC report.

    observed must come from the candidate's source/slot mapping (T-02).
    The caller must also trace actual child processes and watch output paths.
    """
    if expected is None:
        verify_conflict(name, source, observed)
        want = FIRST[name]
    else:
        require(observed == expected, f"{name}: observed {observed} != expected {expected}")
        want = expected
    require(command in COMMANDS and exit_code == 1 and receipt["command"] == command, "CLI exit")
    require(receipt["schema"] == "m8.aace-cli-receipt/1" and receipt["ace_impl"] == "auto"
            and receipt["origin"] == "cli_flag" and receipt["sdk_probed"] is True
            and receipt["aace_invocations"] == 1
            and receipt["race_invocations"] == receipt["project_rs_invocations"] == 0, "routing")
    require(receipt["ok"] is False and receipt["verdict"] == "diagnostics"
            and "error" not in receipt, "expected diagnostic")
    require(not any(k.startswith(("abc_", "elf_", "hir_", "aav_", "aa2r_", "verify_run_", "run_"))
                    or k in {"rust_files", "cargo_build_ok", "out_dir"} for k in receipt), "published result")
    diag, = receipt["diagnostics"]
    parsed = parse_bound_conflict(diag)
    require(parsed == want, f"{name}: CLI parsed {parsed} != {want}")
    start, end = want.call
    span = f"{start}..{end}"
    require((diag["stage"], diag["code"], diag["location"]) == ("resolve", CODE, f"module={want.module} span={span}"),
            "CLI first diagnostic")
    first = report.splitlines()[0]
    require(first == f"ERROR {CODE} {want.module} {span} resolve {diag['message']}"
            and f"type argument `{want.concrete}` does not satisfy `{want.bound}`" in diag["message"]
            and f"(slot {want.slot}, arg {want.arg_module} {want.argument[0]}..{want.argument[1]})" in diag["message"],
            f"raw AAC first diagnostic: {first!r}")
    return first


def verify_four(entries):
    """Keep all four invocations, including duplicate or missing command errors."""
    require(len(entries) == 4 and {cmd for cmd, _ in entries} == COMMANDS, "entry coverage")
    require(all(first for _, first in entries) and len({first for _, first in entries}) == 1, "different first diagnostics")


def snapshot(root):
    """Watch a publication directory (including old outputs), separate from reports."""
    files = {}
    for path in root.rglob("*"):
        require(not path.is_symlink(), path)
        stat = path.stat()
        files[path.relative_to(root)] = None if path.is_dir() else (
            stat.st_ino, stat.st_mode, stat.st_mtime_ns, sha256(path.read_bytes()).digest())
    return files


def verify_preserved(root, old):
    require(root.is_dir() and snapshot(root) == old, "rejection changed published outputs")


def expect_failure(check, *args, **kwargs):
    try:
        check(*args, **kwargs)
    except AssertionError:
        return
    raise AssertionError(f"mutation survived {check.__name__}")


def output_control(path, *, existing):
    with TemporaryDirectory(dir=SCOPE) as folder:
        root = Path(folder)
        target = root / path
        if existing:
            target.parent.mkdir(exist_ok=True)
            target.write_bytes(b"previous output")
        old = snapshot(root)
        verify_preserved(root, old)
        target.parent.mkdir(exist_ok=True)
        target.write_bytes(b"unexpected output")
        expect_failure(verify_preserved, root, old)


def timed(label, check, *args, **kwargs):
    start = perf_counter()
    try:
        return check(*args, **kwargs)
    finally:
        elapsed = perf_counter() - start
        print(f"{label} {elapsed:.9f}s")
        require(elapsed <= 10, label + " exceeded 10s")


def check_cli_oracle(source):
    """Unit inputs for the existing CLI envelope only. Never write these as receipts."""
    mixed = FIRST["mixed"]
    message = "type argument `Beta` does not satisfy `First` (slot 1, arg 0 478..479)"
    diag = dict(stage="resolve", code=CODE, location="module=0 span=471..483", message=message)
    sample = dict(schema="m8.aace-cli-receipt/1", ace_impl="auto", origin="cli_flag", sdk_probed=True,
                  ok=False, verdict="diagnostics", diagnostics=[diag], aace_invocations=1,
                  race_invocations=0, project_rs_invocations=0)
    report = f"ERROR {CODE} 0 471..483 resolve {message}\n"
    entries = []
    for cmd in ("check", "run", "build", "emit-rust"):
        first = timed("oracle-" + cmd, verify_rejection, "mixed", source, cmd, 1,
                      dict(sample, command=cmd), report, mixed)
        entries.append((cmd, first))
    verify_four(entries)
    for label, stage, module, span, msg in (
        ("zero-span", "resolve", 0, "0..0", message),
        ("shifted-span", "resolve", 0, "472..483", message),
        ("wrong-module", "resolve", 1, "471..483", message),
        ("wrong-stage", "verify", 0, "471..483", message),
        ("wrong-slot-msg", "resolve", 0, "471..483", message.replace("slot 1", "slot 2")),
        ("wrong-arg-msg", "resolve", 0, "471..483", message.replace("478..479", "478..480")),
        ("missing-slot-msg", "resolve", 0, "471..483", "type argument `Beta` does not satisfy `First`"),
    ):
        wrong = dict(diag, stage=stage, location=f"module={module} span={span}", message=msg)
        raw = f"ERROR {CODE} {module} {span} {stage} {msg}\n"
        timed(label, expect_failure, verify_rejection, "mixed", source, "check", 1,
              dict(sample, command="check", diagnostics=[wrong]), raw, mixed)
    for cmd, key, value in (("check", "race_invocations", 1), ("run", "aav_status", "OK"),
                            ("run", "abc_bytes", 5), ("build", "elf_path", "app.elf"),
                            ("emit-rust", "rust_files", ["main.rs"])):
        timed("leak-" + key, expect_failure, verify_rejection, "mixed", source, cmd, 1,
              {**sample, "command": cmd, key: value}, report, mixed)
    timed("old-raw-report", expect_failure, verify_rejection, "mixed", source, "check", 1,
          dict(sample, command="check"), report.replace("471..483", "0..0"), mixed)
    timed("wrong-exit", expect_failure, verify_rejection, "mixed", source, "check", 2,
          dict(sample, command="check"), report, mixed)


def self_test():
    sources, probes = timed("extract", inputs)
    for name, source in sources.items():
        timed(name, verify_fixture, name, source, probes.get(name))
    mixed, swapped = FIRST["mixed"], FIRST["swapped"]
    timed("cli-oracle-controls", check_cli_oracle, sources["mixed"])
    entries = [(cmd, mixed) for cmd in ("check", "run", "build", "emit-rust")]
    timed("four-entries", verify_four, entries)
    timed("missing-entry", expect_failure, verify_four, entries[:-1])
    timed("duplicate-entry", expect_failure, verify_four, entries[:-1] + entries[:1])
    timed("inconsistent-first", expect_failure, verify_four, entries[:-1] + [("emit-rust", swapped)])
    timed("current-conflict", verify_conflict, "mixed", sources["mixed"], first_conflict("mixed"))
    for label, mutation in (
        ("call-offset", replace(mixed, call=(470, 483))),
        ("argument-offset", replace(mixed, argument=(479, 480))),
        ("slot", replace(mixed, slot=2)),
        ("type", replace(mixed, concrete="Alpha")),
        ("bound", replace(mixed, bound="Second")),
        ("stale-diagnostic", swapped),
    ):
        timed(label, expect_failure, verify_conflict, "mixed", sources["mixed"], mutation)
    timed("stale-source", expect_failure, verify_conflict, "mixed", sources["restored"], mixed)
    timed("restored-diagnostic", expect_failure, verify_conflict, "restored", sources["restored"], mixed)
    for path in ("s.abc", "app.elf", "rust/Cargo.toml", "instance.sheet"):
        for existing in (False, True):
            timed(("replace-" if existing else "new-") + path, output_control, path, existing=existing)
    print("PLAN-1534 fixture/oracle self-test only. Product CLI, SDK and integrations NOT_RUN.")


# ---------------------------------------------------------------------------
# T-02: Real product candidate verification (V-01 .. V-05)
# ---------------------------------------------------------------------------

def validate_candidate_tools(cli_path, sdk_path, linker_path):
    sys.path.insert(0, str(ROOT / "scripts"))
    import m8_sdk_package as package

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
    return dict(
        sdk_digest=res["sdk_digest"],
        sdk_manifest_sha256=sha256_path(sdk_path / "sdk-manifest.json"),
        tool_sha256={k: v["sha256"] for k, v in manifest["tools"].items()},
        cli_sha256=sha256_path(cli_path),
        linker_sha256=sha256_path(linker_path),
    )


def write_project(proj_dir, modules):
    proj_dir.mkdir(parents=True, exist_ok=True)
    for mod, data in modules.items():
        target = proj_dir / f"{mod}.at"
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)


def run_cli_cmd(cli_path, sdk_path, linker_path, ident, cmd, project, cache_root, pub_dir):
    cache_dir = cache_root / cmd
    cache_dir.mkdir(parents=True, exist_ok=True)
    pattern = f"m8cli_{cmd}_*"
    before = set(cache_dir.rglob(pattern))
    argv = [
        str(cli_path),
        "--ace-impl=auto",
        "--sdk-root", str(sdk_path),
        "--cache-dir", str(cache_dir),
        cmd,
        "--package", "app",
        "--project", str(project),
    ]
    if cmd == "build":
        argv.extend(["--out", str(pub_dir / "app.elf"), "--linker", str(linker_path), "--verify-run"])
    elif cmd == "emit-rust":
        argv.extend(["--out-dir", str(pub_dir / "rust")])
    proc = subprocess.run(argv, cwd=project, env={}, capture_output=True, timeout=9)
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
    after = set(cache_dir.rglob(pattern)) - before
    require(len(after) == 1, f"expected 1 scratch dir for {cmd}, got {after}")
    scratch = next(iter(after))
    report_file = {
        "check": "check-report.txt",
        "run": "run-compile.txt",
        "build": "build-compile.txt",
        "emit-rust": "emit-rust-verify.hir",
    }[cmd]
    report = (scratch / report_file).read_text()
    return proc.returncode, receipt, report, scratch


def run_worksheet(sdk_path, project, modules, out_dir):
    out_dir.mkdir(parents=True, exist_ok=True)
    report_path = out_dir / "worksheet.report"
    sheet_path = out_dir / "instance.sheet"
    abc_path = out_dir / "s.abc"
    env = dict(
        A2X_RT_BUDGET="2199023255552",
        AAC1047_STEPS="200000000",
        AAC1047_SYS_TARGET="Linux",
        AAC1047_TYPED="1",
        AAC1047_PROJECT=str(project),
        AAC1047_PACKAGE="app",
        AAC1047_INVENTORY="\n".join(modules.keys()),
        AAC1047_OUTPUT=str(report_path),
        AAC1048_INSTANCES="1",
        AAC1048_WORKSHEET=str(sheet_path),
        AAC1055_ABC=str(abc_path),
    )
    proc = subprocess.run([str(sdk_path / "bin/aac1053-compile.exe")], cwd=project, env=env, capture_output=True, timeout=9)
    require(proc.returncode == 0, f"worksheet aac exited {proc.returncode}: {proc.stderr}")
    require(not abc_path.exists(), "worksheet mode emitted unexpected ABC")
    return report_path.read_text(), (sheet_path.read_text() if sheet_path.exists() else None)


def verify_positive_case(ctx, name, modules, expected_exit, *, check_clean=True, check_sheet=None, check_emit_rust=False):
    t0 = perf_counter()
    case_dir = ctx["out"] / name
    proj = case_dir / "project"
    cache = case_dir / "cache"
    pub = case_dir / "pub"
    pub.mkdir(parents=True, exist_ok=True)
    write_project(proj, modules)
    evidence = {"kind": "positive", "expected_exit": expected_exit}

    def do_cmd(cmd):
        return cmd, run_cli_cmd(ctx["cli"], ctx["sdk"], ctx["linker"], ctx["ident"], cmd, proj, cache, pub)

    cmds = ["run", "build"]
    if check_clean:
        cmds.insert(0, "check")
    if check_emit_rust:
        cmds.append("emit-rust")

    with ThreadPoolExecutor(max_workers=len(cmds) + (1 if check_sheet else 0)) as inner:
        cmd_futs = [inner.submit(do_cmd, c) for c in cmds]
        sheet_fut = inner.submit(run_worksheet, ctx["sdk"], proj, modules, case_dir / "worksheet") if check_sheet else None
        cmd_res = dict(f.result() for f in cmd_futs)
        sheet_res = sheet_fut.result() if sheet_fut else None

    if check_clean:
        rc_c, rec_c, rep_c, scratch_c = cmd_res["check"]
        require(
            rc_c == 0 and rec_c["ok"] is True and rec_c["verdict"] == "clean"
            and rec_c["aace_invocations"] == 1 and rep_c.lstrip().startswith("hir(")
            and not (scratch_c / "s.abc").exists(),
            f"{name} check failed: rc={rc_c} rec={rec_c} rep={rep_c[:160]!r}",
        )
        evidence["check"] = {"verdict": rec_c["verdict"], "hir_bytes": rec_c["hir_bytes"], "hir_sha256": rec_c["hir_sha256"]}

    rc_r, rec_r, rep_r, scratch_r = cmd_res["run"]
    require(
        rc_r == 0 and rec_r["ok"] is True and rec_r["verdict"] == "ok"
        and rec_r["aace_invocations"] == 2
        and rec_r["aav_status"] == "OK" and rec_r["aav_result"] == f"i32:{expected_exit}"
        and rec_r["aav_steps"] > 0 and rec_r["aav_live_allocs"] == 0,
        f"{name} run failed: rc={rc_r} rec={rec_r}",
    )
    abc_r = (scratch_r / "s.abc").read_bytes()
    require(rec_r["abc_bytes"] == len(abc_r) and rec_r["abc_sha256"] == sha256(abc_r).hexdigest(), f"{name} run abc mismatch")

    rc_b, rec_b, rep_b, scratch_b = cmd_res["build"]
    elf = pub / "app.elf"
    require(
        rc_b == 0 and rec_b["ok"] is True and rec_b["verdict"] == "built"
        and rec_b["aace_invocations"] == 2
        and elf.is_file() and rec_b["elf_static_aarch64"] is True
        and rec_b["elf_sha256"] == sha256_path(elf)
        and rec_b["verify_run_exit_code"] == expected_exit
        and rec_b["verify_run_result"] == expected_exit,
        f"{name} build failed: rc={rc_b} rec={rec_b}",
    )
    abc_b = (scratch_b / "s.abc").read_bytes()
    require(abc_r == abc_b, f"{name}: run and build produced different ABCs")
    evidence["abc_sha256"] = rec_r["abc_sha256"]
    evidence["elf_sha256"] = rec_b["elf_sha256"]

    if check_emit_rust:
        rc_e, rec_e, _, _ = cmd_res["emit-rust"]
        # Record true AA2R stage reached; unsupported record HIR is NOT counted as AA2R success.
        evidence["emit_rust"] = {
            "rc": rc_e,
            "ok": rec_e["ok"],
            "error": rec_e.get("error"),
            "aa2r_status": rec_e.get("aa2r_status"),
        }

    if check_sheet is not None:
        wrep, wsheet = sheet_res
        require(wrep.startswith("aac.type-report/1\n") and wsheet is not None, f"{name} worksheet failed: {wrep[:160]!r}")
        check_sheet(wsheet.splitlines())
        evidence["worksheet_sha256"] = sha256(wsheet.encode()).hexdigest()

    for mod, data in modules.items():
        require((proj / f"{mod}.at").read_bytes() == data, f"{name} modified input {mod}")
    elapsed = perf_counter() - t0
    evidence["elapsed_s"] = round(elapsed, 6)
    (case_dir / "result.json").write_text(json.dumps(evidence, indent=2) + "\n")
    require(elapsed <= 10.0, f"{name} exceeded 10s: {elapsed:.3f}s")
    return name, elapsed, evidence


def verify_bound_rejection_case(ctx, name, modules, expected, *, call_text, arg_text, fixture_key=None, check_worksheet=True):
    t0 = perf_counter()
    case_dir = ctx["out"] / name
    proj = case_dir / "project"
    cache = case_dir / "cache"
    pub = case_dir / "pub"
    pub.mkdir(parents=True, exist_ok=True)
    write_project(proj, modules)
    mod_list = list(modules.values())
    require(mod_list[expected.module][expected.call[0]:expected.call[1]] == call_text, f"{name} call slice fixture")
    require(mod_list[expected.arg_module][expected.argument[0]:expected.argument[1]] == arg_text, f"{name} arg slice fixture")

    old_pub = snapshot(pub)
    with ThreadPoolExecutor(max_workers=5) as inner:
        cmd_futs = [
            (cmd, inner.submit(run_cli_cmd, ctx["cli"], ctx["sdk"], ctx["linker"], ctx["ident"], cmd, proj, cache, pub))
            for cmd in ("check", "run", "build", "emit-rust")
        ]
        sheet_fut = inner.submit(run_worksheet, ctx["sdk"], proj, modules, case_dir / "worksheet") if check_worksheet else None
        entries = []
        for cmd, fut in cmd_futs:
            rc, rec, rep, scratch = fut.result()
            require(not (scratch / "s.abc").exists(), f"{name}/{cmd} leaked s.abc")
            diag, = rec["diagnostics"]
            observed = parse_bound_conflict(diag)
            first = verify_rejection(
                fixture_key or name,
                mod_list[0],
                cmd,
                rc,
                rec,
                rep,
                observed,
                expected=None if fixture_key else expected,
            )
            entries.append((cmd, first))
        sheet_res = sheet_fut.result() if sheet_fut else None
    verify_four(entries)
    verify_preserved(pub, old_pub)

    if check_worksheet:
        wrep, wsheet = sheet_res
        require(wsheet is None, f"{name} published worksheet on rejection")
        require(wrep.splitlines()[0] == entries[0][1], f"{name} worksheet mismatch: {wrep.splitlines()[0]!r} vs {entries[0][1]!r}")

    for mod, data in modules.items():
        require((proj / f"{mod}.at").read_bytes() == data, f"{name} modified input {mod}")
    elapsed = perf_counter() - t0
    evidence = {
        "kind": "bound-rejection",
        "first": entries[0][1],
        "expected": {
            "module": expected.module,
            "call": list(expected.call),
            "arg_module": expected.arg_module,
            "argument": list(expected.argument),
            "slot": expected.slot,
            "concrete": expected.concrete,
            "bound": expected.bound,
        },
        "elapsed_s": round(elapsed, 6),
    }
    (case_dir / "result.json").write_text(json.dumps(evidence, indent=2) + "\n")
    require(elapsed <= 10.0, f"{name} exceeded 10s: {elapsed:.3f}s")
    return name, elapsed, evidence


def verify_generic_rejection_case(ctx, name, modules, want_code, want_stage, *, call_span=None, arg_span=None, slot=None, commands=("check", "run", "build", "emit-rust")):
    t0 = perf_counter()
    case_dir = ctx["out"] / name
    proj = case_dir / "project"
    cache = case_dir / "cache"
    pub = case_dir / "pub"
    pub.mkdir(parents=True, exist_ok=True)
    write_project(proj, modules)
    old_pub = snapshot(pub)
    with ThreadPoolExecutor(max_workers=len(commands)) as inner:
        futs = [
            (cmd, inner.submit(run_cli_cmd, ctx["cli"], ctx["sdk"], ctx["linker"], ctx["ident"], cmd, proj, cache, pub))
            for cmd in commands
        ]
        entries = []
        for cmd, fut in futs:
            rc, rec, rep, scratch = fut.result()
            require(rc == 1 and rec["ok"] is False and rec["verdict"] == "diagnostics" and "error" not in rec, f"{name}/{cmd}: {rec}")
            require(rec["aace_invocations"] == 1 and not (scratch / "s.abc").exists(), f"{name}/{cmd} leaked child/abc")
            require(not any(k.startswith(("abc_", "elf_", "hir_", "aav_", "aa2r_", "verify_run_", "run_"))
                            or k in {"rust_files", "cargo_build_ok", "out_dir"} for k in rec), f"{name}/{cmd} leaked field")
            diag, = rec["diagnostics"]
            require(diag["code"] == want_code and diag["stage"] == want_stage, f"{name}/{cmd}: got {diag}")
            if call_span is not None:
                mod, cspan, got_slot, amod, aspan = parse_slot_location(diag)
                require((mod, cspan, got_slot, amod, aspan) == (0, call_span, slot, 0, arg_span),
                        f"{name}/{cmd}: got {(mod, cspan, got_slot, amod, aspan)}")
            entries.append((cmd, rep.splitlines()[0]))
    if len(commands) == 4:
        verify_four(entries)
    else:
        require(len({f for _, f in entries}) == 1, f"{name} inconsistent diagnostics: {entries}")
    verify_preserved(pub, old_pub)
    elapsed = perf_counter() - t0
    evidence = {"kind": "rejection", "code": want_code, "stage": want_stage, "first": entries[0][1], "elapsed_s": round(elapsed, 6)}
    (case_dir / "result.json").write_text(json.dumps(evidence, indent=2) + "\n")
    require(elapsed <= 10.0, f"{name} exceeded 10s: {elapsed:.3f}s")
    return name, elapsed, evidence


def verify_v05_preserve_and_restore(ctx, mixed_src, restored_src, clean_restored_evidence):
    """V-05: pre-seeded artifacts survive rejection untouched; restoring matches clean build."""
    t0 = perf_counter()
    case_dir = ctx["out"] / "v05-preserve-restore"
    proj = case_dir / "project"
    cache = case_dir / "cache"
    pub = case_dir / "pub"
    (pub / "rust/src").mkdir(parents=True, exist_ok=True)
    (pub / "app.elf").write_bytes(b"PRIOR_ELF_SENTINEL\n")
    (pub / "rust/Cargo.toml").write_bytes(b"[package]\nname = \"prior\"\n")
    (pub / "rust/src/main.rs").write_bytes(b"fn main() {}\n")
    (pub / "instance.sheet").write_bytes(b"PRIOR_SHEET_SENTINEL\n")

    write_project(proj, {"main": mixed_src})
    old_pub = snapshot(pub)
    with ThreadPoolExecutor(max_workers=4) as inner:
        futs = [
            (cmd, inner.submit(run_cli_cmd, ctx["cli"], ctx["sdk"], ctx["linker"], ctx["ident"], cmd, proj, cache, pub))
            for cmd in ("check", "run", "build", "emit-rust")
        ]
        entries = []
        check_obs = None
        for cmd, fut in futs:
            rc, rec, rep, scratch = fut.result()
            require(not (scratch / "s.abc").exists(), f"v05/{cmd} leaked s.abc")
            diag, = rec["diagnostics"]
            first = verify_rejection("mixed", mixed_src, cmd, rc, rec, rep, parse_bound_conflict(diag))
            entries.append((cmd, first))
            if cmd == "check":
                check_obs = (rc, rec, rep)
    verify_four(entries)
    verify_preserved(pub, old_pub)

    # Restore in the SAME project directory and verify parity with clean restored build.
    write_project(proj, {"main": restored_src})
    restore_pub = case_dir / "restored-pub"
    restore_pub.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(max_workers=3) as inner:
        fc = inner.submit(run_cli_cmd, ctx["cli"], ctx["sdk"], ctx["linker"], ctx["ident"], "check", proj, cache, restore_pub)
        fr = inner.submit(run_cli_cmd, ctx["cli"], ctx["sdk"], ctx["linker"], ctx["ident"], "run", proj, cache, restore_pub)
        fb = inner.submit(run_cli_cmd, ctx["cli"], ctx["sdk"], ctx["linker"], ctx["ident"], "build", proj, cache, restore_pub)
        rc_c, rec_c, rep_c, _ = fc.result()
        rc_r, rec_r, _, _ = fr.result()
        rc_b, rec_b, _, _ = fb.result()
    require(rc_c == 0 and rec_c["verdict"] == "clean" and rep_c.lstrip().startswith("hir("), rec_c)
    require(rc_r == 0 and rec_r["aav_result"] == "i32:42" and rec_r["aav_live_allocs"] == 0, rec_r)
    require(rc_b == 0 and rec_b["verify_run_exit_code"] == 42 and rec_b["verify_run_result"] == 42, rec_b)
    require(rec_r["abc_sha256"] == clean_restored_evidence["abc_sha256"], "restored ABC drifted from clean directory")
    require(rec_c["hir_sha256"] == clean_restored_evidence["check"]["hir_sha256"], "restored HIR drifted from clean directory")

    # Mutation controls on the real mixed receipt/report.
    real_rc, real_rec, real_rep = check_obs
    real_obs = parse_bound_conflict(real_rec["diagnostics"][0])
    expect_failure(verify_conflict, "mixed", mixed_src, replace(real_obs, slot=2))
    expect_failure(verify_conflict, "mixed", mixed_src, replace(real_obs, call=(472, 483)))
    expect_failure(verify_conflict, "mixed", mixed_src, replace(real_obs, argument=(478, 480)))
    expect_failure(verify_conflict, "mixed", restored_src, real_obs)
    expect_failure(verify_rejection, "mixed", mixed_src, "check", real_rc, real_rec, real_rep.replace("471..483", "0..0"), real_obs)

    elapsed = perf_counter() - t0
    evidence = {
        "kind": "v05-preserve-restore",
        "preserved_files": sorted(str(p) for p in old_pub),
        "restored_abc_sha256": rec_r["abc_sha256"],
        "elapsed_s": round(elapsed, 6),
    }
    (case_dir / "result.json").write_text(json.dumps(evidence, indent=2) + "\n")
    require(elapsed <= 10.0, f"v05-preserve-restore exceeded 10s: {elapsed:.3f}s")
    return "v05-preserve-restore", elapsed, evidence


def product_replay(args):
    t_start = perf_counter()
    cli_path = args.cli.resolve(strict=True)
    sdk_path = args.sdk.resolve(strict=True)
    linker_path = args.linker.resolve(strict=True)
    out_dir = args.out
    require(out_dir.is_absolute() and not out_dir.exists(), f"--out must be a new absolute path: {out_dir}")
    require(SCOPE.resolve() in out_dir.resolve().parents, f"--out must reside under {SCOPE}")

    ident = validate_candidate_tools(cli_path, sdk_path, linker_path)
    out_dir.mkdir(parents=True)
    (out_dir / "tools.json").write_text(json.dumps(ident, indent=2) + "\n")
    sources, probes = inputs()
    for name, src in sources.items():
        verify_fixture(name, src, probes.get(name))

    ctx = {"cli": cli_path, "sdk": sdk_path, "linker": linker_path, "out": out_dir, "ident": ident}
    prep_s = perf_counter() - t_start

    # Helper worksheet checks for V-01 / V-02
    def check_alternating_sheet(lines):
        require(lines[0] == "aac.instance-report/1", lines[:2])
        insts = [l.split()[1] for l in lines if l.startswith("INSTANCE ")]
        calls = [l.split() for l in lines if l.startswith("CALL ")]
        require([c[2:] for c in calls] == [["app.main", "453..465"], ["app.main", "478..490"], ["app.main", "503..515"]], calls)
        keys = [c[1] for c in calls]
        require(len(insts) == 2 and keys[0] == keys[2] != keys[1], (insts, keys))

    def check_nested_record_sheet(lines):
        require(lines == ["TYPE Outer_Num", "TYPE Box_i32", "TYPE Outer_Box_i32"], lines)

    def check_compose_sheet(lines):
        require(lines[0] == "aac.instance-report/1" and any(l.startswith("CALL ") and l.endswith(" app.main 310..347") for l in lines), lines)

    # Build V-03 & V-04 sources
    v03_prefix = (
        b"spec First { fn first() int }\n"
        b"spec Second { fn second() int }\n"
        b"type A as First { n int; fn first() int { return .n } }\n"
        b"type B as Second { n int; fn second() int { return .n } }\n"
        b"type Plain { n int }\n"
        b"fn choose<T has First, U has Second>(a U, b T) int { return b.first() + a.second() }\n"
        b"fn main() int { return "
    )
    v03_infer_bad = v03_prefix + b"choose(B(2), Plain(40)) }\n"
    v03_explicit_bad = v03_prefix + b"choose<A, Plain>(Plain(2), A(40)) }\n"

    # V-03 non-zero module with same-name valid control in module 0!
    v03_mod0 = sources[ANCHOR].replace(
        b"fn main() int {",
        b"use app.helper.helper\nfn main() int { let h = helper(); if h == 0 { return 0 }\n",
    )
    v03_mod1 = sources["mixed"].replace(b"fn main()", b"pub fn helper()")
    v03_mod1_call = span_of(v03_mod1, b"choose(b, a)")
    v03_mod1_arg = (v03_mod1_call[0] + 7, v03_mod1_call[0] + 8)

    # V-03 nested record claimed vs revoked
    v03_rec_claimed = sources["inherited-bound-nested-record"].replace(
        b"as Derived { inner T }",
        b"as Derived { inner T; fn extra() int { return 2 } }",
    )
    v03_rec_missing = v03_rec_claimed.replace(b"Box<T> as Derived", b"Box<T>")
    v03_rec_call = span_of(v03_rec_missing, b"Outer<Box<int>>")
    v03_rec_arg = (v03_rec_call[0] + 6, v03_rec_call[0] + 14)

    # V-03 multi-round expansion origin preservation
    v03_multi_round = (
        b"spec First { fn first() int }\n"
        b"type Plain { n int }\n"
        b"fn inner<U has First>(y U) int { return y.first() }\n"
        b"fn outer<T>(x T) int { return inner(x) }\n"
        b"fn main() int { return outer(Plain(1)) }\n"
    )
    v03_mr_call = span_of(v03_multi_round, b"outer(Plain(1))")

    # F-01 regressions: cross-module deduplicated record template & wrapped generic fn
    f2_defs = (
        b"pub spec First { fn first() int }\n"
        b"pub type Tag<T has First> { v int }\n"
    )
    f2_main_dedup = (
        b"use app.defs.First\n"
        b"use app.defs.Tag\n"
        b"use app.helper.helper\n"
        b"type Item as First { n int; fn first() int { return .n } }\n"
        b"fn main() int {\n"
        b"    let o Tag<Item> = Tag<Item> { v: 40 }\n"
        b"    return o.v + helper()\n"
        b"}\n"
    )
    f2_main_ctrl = (
        b"use app.helper.helper\n"
        b"fn main() int { return helper() }\n"
    )
    f2_helper = (
        b"use app.defs.Tag\n"
        b"type Item { n int }\n"
        b"pub fn helper() int {\n"
        b"    let o Tag<Item> = Tag<Item> { v: 2 }\n"
        b"    return o.v\n"
        b"}\n"
    )
    f2_h_lo = f2_helper.index(b"Tag<Item>")
    f2_h_call = (f2_h_lo, f2_h_lo + 9)
    f2_h_arg = (f2_h_lo + 4, f2_h_lo + 8)

    f2f_defs = f2_defs + b"pub fn wrap<T>() int { let o Tag<T> = Tag<T> { v: 21 }; return o.v }\n"
    f2f_main_dedup = (
        b"use app.defs.First\n"
        b"use app.defs.wrap\n"
        b"use app.helper.helper\n"
        b"type Item as First { n int; fn first() int { return .n } }\n"
        b"fn main() int { return wrap<Item>() + helper() }\n"
    )
    f2f_helper = (
        b"use app.defs.wrap\n"
        b"type Item { n int }\n"
        b"pub fn helper() int { return wrap<Item>() }\n"
    )
    f2f_d_lo = f2f_defs.index(b"Tag<T>")
    f2f_d_call = (f2f_d_lo, f2f_d_lo + 6)
    f2f_hw = span_of(f2f_helper, b"wrap<Item>()")
    f2f_hw_arg = (f2f_hw[0] + 5, f2f_hw[0] + 9)

    # F-02 regression: verify (check/emit-rust) and mir (run/build) must share
    # stage ordering (resolve/expand -> post-expand verify) on templated projects.
    f1a_src = (
        b"spec First { fn first() int }\n"
        b"type Plain { n int }\n"
        b"fn inc2(mut a int, mut b int) int { a = a + 1; b = b + 1; return a + b }\n"
        b"fn use_first<T has First>(x T) int { return x.first() }\n"
        b"fn main() int {\n"
        b"    var v = 1\n"
        b"    let r1 = inc2(v.mut, v.mut)\n"
        b"    let r2 = use_first(Plain(2))\n"
        b"    return r1 + r2\n"
        b"}\n"
    )
    f1a_call = span_of(f1a_src, b"use_first(Plain(2))")
    f1a_arg = span_of(f1a_src, b"Plain(2)")

    # V-04 solver & non-bound controls
    def graph_src(base, derived):
        return (
            f"spec {base} {{ fn value() int {{ return 42 }} }}\nspec {derived} {{}}\n"
            "type Num as Derived {}\nfn get<T has Base>(x T) int { return x.value() }\n"
            "fn main() int { return get(Num()) }\n"
        ).encode()

    def depth_src(edges):
        chain = ["Derived", *(f"Parent{i}" for i in range(1, edges)), "Base"]
        derived = " {}\nspec ".join(f"{a}: {b}" for a, b in zip(chain, chain[1:]))
        return graph_src("Base", derived)

    v04_missing_edge = graph_src("Base", "Derived")
    v04_cycle_at_bound = graph_src("Base: Derived", "Derived: Base")
    v04_unknown_spec = (
        b"type Num {}\nfn get<T has Missing>(x T) int { return 42 }\n"
        b"fn main() int { return get(Num()) }\n"
    )
    v04_depth_8 = depth_src(8)
    v04_depth_9 = depth_src(9)
    v04_default_body = extract_case(SPEC_METHODS, "1364-inherited-default-changed-value")
    v04_default_override = v04_default_body.replace(
        b"    fn delta(x int) int { return .n + x }\n}",
        b"    fn delta(x int) int { return .n + x }\n    fn value(x int) int { return x + 1 }\n}",
    )
    v04_ambiguity = extract_case(SPEC_METHODS, "035-spec-default-ambiguity")
    v04_dispatch_unclaimed = extract_case(SPEC_DISPATCH, "435-dispatch-unclaimed")

    v03_exp_call = span_of(v03_explicit_bad, b"choose<A, Plain>(Plain(2), A(40))")
    v03_explicit_bad_arg = (v03_exp_call[0] + len(b"choose<A, "), v03_exp_call[0] + len(b"choose<A, Plain"))
    v01_v02_tasks = [
        # V-01 positive (4)
        lambda: verify_positive_case(ctx, "v01-compose", {"main": sources["multi-param-bounds-compose"]}, 42, check_sheet=check_compose_sheet, check_emit_rust=True),
        lambda: verify_positive_case(ctx, "v01-nested-record", {"main": sources["multi-bound-nested-record"]}, 42),
        lambda: verify_positive_case(ctx, "v01-alternating", {"main": sources[ANCHOR]}, 42, check_sheet=check_alternating_sheet, check_emit_rust=True),
        lambda: verify_positive_case(ctx, "v01-inherited-nested", {"main": sources["inherited-bound-nested-record"]}, 42, check_sheet=check_nested_record_sheet),
        # V-01 negative (3)
        lambda: verify_bound_rejection_case(ctx, "v01-first-missing", {"main": sources["multi-bound-first-missing"]}, FIRST["multi-bound-first-missing"], call_text=b"combine(SecondOnly(40), SecondOnly(2))", arg_text=b"SecondOnly(40)", fixture_key="multi-bound-first-missing"),
        lambda: verify_bound_rejection_case(ctx, "v01-second-missing", {"main": sources["multi-bound-second-missing"]}, FIRST["multi-bound-second-missing"], call_text=b"combine(FirstOnly(40), Plain(2))", arg_text=b"Plain(2)", fixture_key="multi-bound-second-missing"),
        lambda: verify_bound_rejection_case(ctx, "v01-lookalike-unclaimed", {"main": sources["multi-bound-lookalike-unclaimed"]}, FIRST["multi-bound-lookalike-unclaimed"], call_text=b"combine(Lookalike(40), Lookalike(2))", arg_text=b"Lookalike(40)", fixture_key="multi-bound-lookalike-unclaimed"),
        # V-02 (4; restored matches v01-alternating byte-for-byte and is verified in V-05)
        lambda: verify_bound_rejection_case(ctx, "v02-mixed", {"main": sources["mixed"]}, FIRST["mixed"], call_text=b"choose(b, a)", arg_text=b"b", fixture_key="mixed"),
        lambda: verify_bound_rejection_case(ctx, "v02-swapped", {"main": sources["swapped"]}, FIRST["swapped"], call_text=b"choose(b, a)", arg_text=b"b", fixture_key="swapped"),
        lambda: verify_positive_case(ctx, "v02-legal-x", {"main": sources["legal-x"]}, 42),
        lambda: verify_positive_case(ctx, "v02-legal-z", {"main": sources["legal-z"]}, 42),
    ]
    v03_v04_tasks = [
        # V-03 (6)
        lambda: verify_bound_rejection_case(ctx, "v03-infer-reversed-bad", {"main": v03_infer_bad}, Conflict(span_of(v03_infer_bad, b"choose(B(2), Plain(40))"), span_of(v03_infer_bad, b"Plain(40)"), 1, "Plain", "First"), call_text=b"choose(B(2), Plain(40))", arg_text=b"Plain(40)"),
        lambda: verify_bound_rejection_case(ctx, "v03-explicit-bad", {"main": v03_explicit_bad}, Conflict(span_of(v03_explicit_bad, b"choose<A, Plain>(Plain(2), A(40))"), v03_explicit_bad_arg, 2, "Plain", "Second"), call_text=b"choose<A, Plain>(Plain(2), A(40))", arg_text=b"Plain"),
        lambda: verify_bound_rejection_case(ctx, "v03-other-module", {"main": v03_mod0, "helper": v03_mod1}, Conflict(v03_mod1_call, v03_mod1_arg, 1, "Beta", "First", 1, 1), call_text=b"choose(b, a)", arg_text=b"b"),
        lambda: verify_positive_case(ctx, "v03-record-claimed", {"main": v03_rec_claimed}, 42),
        lambda: verify_bound_rejection_case(ctx, "v03-record-missing", {"main": v03_rec_missing}, Conflict(v03_rec_call, v03_rec_arg, 1, "Box_i32", "Base"), call_text=b"Outer<Box<int>>", arg_text=b"Box<int>"),
        lambda: verify_bound_rejection_case(ctx, "v03-multi-round-bad", {"main": v03_multi_round}, Conflict(v03_mr_call, v03_mr_call, 1, "Plain", "First"), call_text=b"outer(Plain(1))", arg_text=b"outer(Plain(1))", check_worksheet=False),
        lambda: verify_bound_rejection_case(ctx, "v03-f2c-cross-mod-record-dedup", {"main": f2_main_dedup, "defs": f2_defs, "helper": f2_helper}, Conflict(f2_h_call, f2_h_arg, 1, "Item", "First", 2, 2), call_text=b"Tag<Item>", arg_text=b"Item"),
        lambda: verify_bound_rejection_case(ctx, "v03-f2d-cross-mod-record-control", {"main": f2_main_ctrl, "defs": f2_defs, "helper": f2_helper}, Conflict(f2_h_call, f2_h_arg, 1, "Item", "First", 2, 2), call_text=b"Tag<Item>", arg_text=b"Item"),
        lambda: verify_bound_rejection_case(ctx, "v03-f2f-cross-mod-wrap-dedup", {"main": f2f_main_dedup, "defs": f2f_defs, "helper": f2f_helper}, Conflict(f2f_d_call, f2f_hw_arg, 1, "Item", "First", 1, 2), call_text=b"Tag<T>", arg_text=b"Item"),
        lambda: verify_bound_rejection_case(ctx, "v03-f2g-cross-mod-wrap-control", {"main": f2_main_ctrl, "defs": f2f_defs, "helper": f2f_helper}, Conflict(f2f_d_call, f2f_hw_arg, 1, "Item", "First", 1, 2), call_text=b"Tag<T>", arg_text=b"Item"),
        lambda: verify_bound_rejection_case(ctx, "v05-f1a-verify-mir-stage-order", {"main": f1a_src}, Conflict(f1a_call, f1a_arg, 1, "Plain", "First"), call_text=b"use_first(Plain(2))", arg_text=b"Plain(2)"),
        # V-04 (9)
        lambda: verify_bound_rejection_case(ctx, "v04-missing-edge", {"main": v04_missing_edge}, Conflict(span_of(v04_missing_edge, b"get(Num())"), span_of(v04_missing_edge, b"Num()"), 1, "Num", "Base"), call_text=b"get(Num())", arg_text=b"Num()"),
        lambda: verify_generic_rejection_case(ctx, "v04-cycle-at-bound", {"main": v04_cycle_at_bound}, "type.unresolved", "resolve", call_span=span_of(v04_cycle_at_bound, b"get(Num())"), arg_span=span_of(v04_cycle_at_bound, b"Num()"), slot=1),
        lambda: verify_generic_rejection_case(ctx, "v04-unknown-spec", {"main": v04_unknown_spec}, "type.unresolved", "resolve", call_span=span_of(v04_unknown_spec, b"get(Num())"), arg_span=span_of(v04_unknown_spec, b"Num()"), slot=1),
        lambda: verify_positive_case(ctx, "v04-depth-8", {"main": v04_depth_8}, 42),
        lambda: verify_generic_rejection_case(ctx, "v04-depth-9", {"main": v04_depth_9}, "resource.semantic", "resolve", call_span=span_of(v04_depth_9, b"get(Num())"), arg_span=span_of(v04_depth_9, b"Num()"), slot=1),
        lambda: verify_positive_case(ctx, "v04-default-body", {"main": v04_default_body}, 46, check_clean=False),
        lambda: verify_positive_case(ctx, "v04-default-override", {"main": v04_default_override}, 42, check_clean=False),
        lambda: verify_generic_rejection_case(ctx, "v04-ambiguity", {"main": v04_ambiguity}, "ambiguous-candidates", "resolve", commands=("run", "build")),
        lambda: verify_generic_rejection_case(ctx, "v04-plain-dispatch-unclaimed", {"main": v04_dispatch_unclaimed}, "source.type-mismatch", "verify", commands=("run", "build")),
    ]

    if args.suite == "core":
        tasks = v01_v02_tasks
    elif args.suite == "extended":
        tasks = v03_v04_tasks
    else:
        tasks = v01_v02_tasks + v03_v04_tasks

    results = {}
    times = {}
    with ThreadPoolExecutor(max_workers=args.workers) as pool:
        futs = [pool.submit(fn) for fn in tasks]
        for fut in futs:
            name, elapsed, ev = fut.result()
            results[name] = ev
            times[name] = elapsed
            print(f"{name} {elapsed:.6f}s PASS", flush=True)

    if args.suite in ("all", "core"):
        v05_name, v05_elapsed, v05_ev = verify_v05_preserve_and_restore(
            ctx, sources["mixed"], sources["restored"], results["v01-alternating"]
        )
        results[v05_name] = v05_ev
        times[v05_name] = v05_elapsed
        print(f"{v05_name} {v05_elapsed:.6f}s PASS", flush=True)

    require(validate_candidate_tools(cli_path, sdk_path, linker_path) == ident, "tools changed during run")
    total_s = perf_counter() - t_start
    summary = {
        "preparation_s": round(prep_s, 6),
        "total_s": round(total_s, 6),
        "cases": len(results),
        "times": {k: round(v, 6) for k, v in times.items()},
        "tools": ident,
    }
    (out_dir / "times.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(f"PLAN-1534 product replay: {len(results)}/{len(results)} PASS, total {total_s:.6f}s")
    require(total_s <= 10.0, f"product replay exceeded 10s budget: {total_s:.3f}s")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--cli", type=Path)
    parser.add_argument("--sdk", type=Path)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--linker", type=Path, default=DEFAULT_LINKER)
    parser.add_argument("--suite", choices=("all", "core", "extended"), default="all")
    parser.add_argument("--workers", type=int, default=4)
    cli_args = parser.parse_args()
    if cli_args.self_test:
        require(cli_args.cli is None and cli_args.sdk is None, "--self-test takes no --cli/--sdk")
        timed("self-test", self_test)
    else:
        require(cli_args.cli and cli_args.sdk and cli_args.out, "specify --self-test or --cli/--sdk/--out")
        product_replay(cli_args)
