#!/usr/bin/env python3
"""PLAN-1540. Materialize the Auto boundary probe OR exercise prepared ELF files.

Compile and link the emitted --project separately. The fast tests never build
their own tools. The byte-limit tests populate real pages up to the guard inputs. They
do not claim to synthesize a loadable 8 MiB program.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import re
import signal
import subprocess
import time
from pathlib import Path

if __package__:
    from . import aac_text_index_controls as controls
    from . import m8_c1_three_path_recovery as recovery
else:
    import aac_text_index_controls as controls
    import m8_c1_three_path_recovery as recovery

require = controls.require


def one(pattern: str, src: str) -> str:
    matches = re.findall(pattern, src, re.MULTILINE)
    require(len(matches) == 1, f"missing/ambiguous AAC anchor: {pattern}")
    return matches[0]


def functions(src: str, *names: str) -> str:
    return "\n".join(one(r"^(?:pub )?fn " + name + r"\([^\n]*?(?:\}$|\n(?s:.*?)^\}$)", src)
                     for name in names)


def probe_source(abc: str, paged: str, binding: str, ir: str) -> str:
    """Lift the actual admission, charge, emit and lookup paths into a small Auto program."""
    total = one(r"^    let constants = literals \+ text_row_count\(texts\)\n"
                r"    if \(types \+ constants \+ count > 65536\).*$", abc)
    emit = one(r"^        write_const\(out, exact, at\)\n        at = at \+ exact_literal_stride\(\)\n"
               r"    \}\n((?s:.*?))^    var sidecar = paged_new\(\)$", abc)
    require(emit.count("write_text_const(out, texts, at)") == 1, "expected one text output loop")
    lookup = one(r"^ +let ordinal = (?:indexed_)?text_ordinal\(texts, .*\)$", abc).strip()
    missing = one(r"^ +if \(ordinal < 0\) \{ return invalid_mir_reference\(\) \}$", abc).strip()
    helpers = one(r"^fn text_ordinal\((?s:.*?)(?=^fn write_text_const\()", abc)
    guards = [one(r"^ +if \(paged_len\(out\) > 8388608 - " + tail + r" \|\| .+$", abc)
              for tail in ("1032", r"paged_len\(sidecar\) - 12")]
    instruction, final = (guard.strip() for guard in guards)

    return "\n\n".join([
        "use std.time.mono_ms",
        functions(paged, "paged_new", "paged_len", "paged_get", "paged_push"),
        functions(binding, "bind_budget", "take_step"),
        functions(ir, "account", "invalid_mir_reference"),
        functions(abc, "word", "text_row_count", "write_text_const"),
        helpers,
        f"""fn emit_table(out List<List<int>>, texts List<List<int>>, fuel List<int>, deadline i64, first int, disorder bool) int {{
    let types = 12
    let literals = 1
    let count = 1
{total}
    var at = 0
{emit}{special_checks("indexed_text_ordinal" in lookup)}
    {lookup}
    {missing}
    return ordinal
}}

fn admit_instruction(out List<List<int>>, fuel List<int>, deadline i64) int {{
    {instruction}
    return 0
}}

fn admit_final(out List<List<int>>, sidecar List<List<int>>, fuel List<int>, deadline i64) int {{
    {final}
    return 0
}}""",
        EDGES,
        CHECKS,
    ])


def special_checks(indexed):
    shape = ""
    if indexed:
        shape = """
    if (text_index_enabled() && constants >= literals + 32) {
        if (text_rows.len() == 0) { return -97 }
        if ((text_rows.get(0) < 0) != disorder) { return -98 }
    } else {
        if (text_rows.len() != 0 || text_ordinals.len() != 0) { return -96 }
    }"""
    return shape


EDGES = """fn edge_cases(deadline i64) bool {
    var texts = paged_new()
    if (!find_row(texts, 0, -61, false, deadline)) { return false }
    paged_push(texts, 2000000000)
    paged_push(texts, 32765)
    var n = 0
    for (n < 32765) {
        paged_push(texts, 97)
        n = n + 1
    }
    if (!find_row(texts, 2000000000, 0, false, deadline)) { return false }
    // Synthetic header straddles the first page. Equal keys have distinct values.
    paged_push(texts, -10)
    paged_push(texts, 0)
    paged_push(texts, 50)
    paged_push(texts, 1)
    paged_push(texts, 65)
    paged_push(texts, -11)
    paged_push(texts, 0)
    paged_push(texts, 50)
    paged_push(texts, 1)
    paged_push(texts, 66)
    var row = 27
    for (row > 0) {
        row = row - 1
        paged_push(texts, row)
        paged_push(texts, 0)
    }
    if (!find_row(texts, -10, 1, false, deadline)) { return false }
    if (!find_row(texts, -11, 3, false, deadline)) { return false }
    if (!find_row(texts, 50, 2, false, deadline)) { return false }
    if (!find_row(texts, 0, 31, false, deadline)) { return false }
    if (!find_row(texts, 49, -61, false, deadline)) { return false }
    paged_push(texts, 51)
    paged_push(texts, 0)
    if (!find_row(texts, 51, 32, true, deadline)) { return false }
    if (!find_row(texts, 50, 2, true, deadline)) { return false }
    return find_row(texts, 49, -61, true, deadline)
}
"""


CHECKS = """fn find_row(texts List<List<int>>, key int, expected int, disorder bool, deadline i64) bool {
    var fuel = List<int>.new()
    fuel.push(100)
    var out = paged_new()
    let result = emit_table(out, texts, fuel, deadline, key, disorder)
    return result == expected && fuel.get(0) == 100 - text_row_count(texts)
}

fn table_case(texts List<List<int>>, steps int, deadline i64, expected int, remaining int, written int) bool {
    var fuel = List<int>.new()
    fuel.push(steps)
    var out = paged_new()
    let status = emit_table(out, texts, fuel, deadline, 0, false)
    if (fuel.get(0) != remaining) { return false }
    if (expected == 0) {
        if (status != written - 1) { return false }
    } else {
        if (status != expected) { return false }
    }
    if (paged_len(out) != written * 5) { return false }
    if (written > 0 && paged_get(out, written * 5 - 5) != 7) { return false }
    return true
}

fn table_of(size int) List<List<int>> {
    var texts = paged_new()
    var row = size
    for (row > 0) {
        row = row - 1
        paged_push(texts, row)
        paged_push(texts, 0)
    }
    return texts.move
}

fn main() int {
    let clock = mono_ms()
    if (clock < 0i64) { return 1 }
    let deadline = clock + 8000i64
    var fuel = List<int>.new()
    fuel.push(18)
    var output = paged_new()
    var sidecar = paged_new()
    for (output.len() < 255) {
        var page = List<int>.new()
        for (page.len() < 32768) { page.push(0) }
        output.push(page.move)
    }
    for (paged_len(output) < 8387576) { paged_push(output, 0) }
    for (paged_len(sidecar) < 16) { paged_push(sidecar, 1) }
    if (admit_instruction(output, fuel, deadline) != 0 || fuel.get(0) != 17) { return 3 }
    paged_push(output, 0)
    if (admit_instruction(output, fuel, deadline) != -13 || fuel.get(0) != 17) { return 2 }
    for (paged_len(output) < 8388580) { paged_push(output, 0) }
    if (admit_final(output, sidecar, fuel, deadline) != 0 || fuel.get(0) != 0) { return 5 }
    paged_push(output, 0)
    fuel.set(0, 17)
    if (admit_final(output, sidecar, fuel, deadline) != -13 || fuel.get(0) != 17) { return 4 }
    var small = table_of(32)
    if (!table_case(small, 32, clock, -13, 32, 0)) { return 6 }
    if (!table_case(small, 31, deadline, -13, 0, 31)) { return 7 }
    if (!table_case(small, 32, deadline, 0, 0, 32)) { return 8 }
    var large = table_of(65522)
    if (!table_case(large, 65522, deadline, 0, 0, 65522)) { return 9 }
    paged_push(large, 0)
    paged_push(large, 0)
    if (!table_case(large, 65523, deadline, -13, 65523, 0)) { return 10 }
    if (!table_case(small, 32, deadline, 0, 0, 32)) { return 11 }
    if (!edge_cases(deadline)) { return 12 }
    return 42
}
"""


def fresh(path: Path) -> None:
    require(path.is_absolute() and controls.SCOPE in path.parents and path.resolve() == path,
            f"use a fresh directory beneath {controls.SCOPE}")
    path.mkdir(parents=True, exist_ok=False)


def materialize(source_dir: Path, project: Path) -> dict:
    names = ("base_abc.at", "paged.at", "binding.at", "base_ir.at")
    sources = {name: (source_dir / name).read_bytes() for name in names}
    src = probe_source(*(data.decode().replace("\r\n", "\n") for data in sources.values()))
    files = {"main.at": src}
    for name, body in recovery._collect_reachable_std_modules([src], recovery.REPO_ROOT).items():
        rel = f"std/{name}.at"
        require((source_dir / rel).read_text() == body, f"stdlib mismatch: {name}")
        files[rel] = body
    fresh(project)
    (project / "std").mkdir()
    for name, body in files.items():
        (project / name).write_text(body, encoding="utf-8")
    return dict(inputs={name: controls.sha(data) for name, data in sources.items()},
                project={name: controls.sha(body.encode()) for name, body in files.items()})


def run_probe(exe: Path) -> dict:
    result = subprocess.run([exe], env={"A2X_RT_BUDGET": controls.RT_BUDGET}, cwd=exe.parent,
                            stdin=subprocess.DEVNULL, capture_output=True, timeout=9)
    require(result.returncode == 42, f"boundary probe status {result.returncode}: {result.stderr[:300]!r}")
    leaks = controls.mn_counters(result.stderr.decode(), "boundary probe")
    return dict(status=result.returncode, counters=leaks, rows=[65522, 65523],
                totals=[65536, 65537], projected_bytes=[8388608, 8388609], fuel=[31, 32])


def run_cancel(compiler: Path, av: Path, root: Path, deadline: int) -> dict:
    spec = importlib.util.spec_from_file_location(
        "meter", recovery.REPO_ROOT / "tests/aac-gen1/examples/gen1-cycle/meter.py")
    meter = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(meter)
    req, = controls.requests("at", 32, None)
    av_digest = controls.identity(av)
    fresh(root)
    project = root / "project"
    project.mkdir()
    (project / "main.at").write_text(req.main)
    outputs = root / "published"
    outputs.mkdir()
    abc, report = outputs / "out.abc", outputs / "report"
    env = dict(A2X_RT_BUDGET=controls.RT_BUDGET, AAC1047_STEPS=str(req.steps), AAC1047_TYPED="1",
               AAC1047_PROJECT=str(project), AAC1047_INVENTORY="main", AAC1047_PACKAGE="app",
               AAC1047_SYS_TARGET="Linux", AAC1047_HIR=req.mode,
               AAC1047_OUTPUT=str(report), AAC1055_ABC=str(abc))
    metrics = {}
    for phase in ("before", "cancel", "reopen"):
        timeout = (deadline - time.monotonic_ns()) / 1e9
        require(timeout > 0, "cancel/reopen deadline")
        if phase == "cancel":
            timeout = min(timeout, metrics["before"]["wall_ns"] / 1e10)
        row, _, err = meter.run([str(compiler)], env, root / phase, cancel_after=timeout)
        meter.validate(row)
        metrics[phase] = row
        require(list(project.iterdir()) == [project / "main.at"] and
                (project / "main.at").read_text() == req.main, "project changed")
        if phase == "cancel":
            require(row["cancelled"] and row["rc"] == -signal.SIGKILL, "not cancelled")
            require(not list(outputs.iterdir()), "partial publication after cancellation")
            continue
        require(row["rc"] == 0 and not row["cancelled"], f"{phase}: {err[:300]!r}")
        controls.mn_counters(err.decode(), phase)
        require(set(outputs.iterdir()) == {abc, report}, "unexpected output")
        pair = report.read_bytes(), abc.read_bytes()
        controls.check_report(req, *pair)
        if phase == "before":
            original = pair
            abc.unlink()
            report.unlink()
        else:
            require(pair == original, "reopened output changed")
    value = controls.run_av(av, abc, deadline)
    require(value == req.value, f"unexpected AV result {value}")
    return dict(av_sha256=av_digest, abc_sha256=controls.sha(original[1]), value=value, metrics=metrics)


def main() -> None:
    start = time.monotonic_ns()
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--source-dir", type=Path)
    mode.add_argument("--probe", type=Path)
    mode.add_argument("--compiler", type=Path)
    parser.add_argument("--project", type=Path)
    parser.add_argument("--sha256")
    parser.add_argument("--root", type=Path)
    parser.add_argument("--av", type=Path)
    args = parser.parse_args()
    if args.source_dir:
        require(args.project is not None, "provide --project for source preparation")
        result = materialize(args.source_dir, args.project)
    else:
        exe = args.probe or args.compiler
        require(controls.identity(exe) == args.sha256, "missing or stale prepared executable")
        if args.probe:
            result = run_probe(exe)
        else:
            require(args.root and args.av, "provide --root and --av for cancellation")
            result = run_cancel(exe, args.av, args.root, start + controls.LIMIT_NS)
        require(controls.identity(exe) == args.sha256, "executable changed")
        result["executable_sha256"] = args.sha256
    result["elapsed_ns"] = time.monotonic_ns() - start
    print(json.dumps(result, sort_keys=True))
    require(result["elapsed_ns"] <= controls.LIMIT_NS, "case exceeded 10 seconds")


if __name__ == "__main__":
    main()
