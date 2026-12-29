#!/usr/bin/env python3
"""PLAN-1520. Diagnostics only, outside all wall-time and certification lanes."""
import argparse
from bisect import bisect_right
from collections import Counter
from contextlib import chdir
import json
import os
from pathlib import Path
import re
import struct
import subprocess
import sys
from types import SimpleNamespace

import aace_native_cycle as cycle
from aace_native_cycle import REPO, digest, local, require, sha, write

EXAMPLES = REPO / "tests/aac-gen1/examples"
HOT = EXAMPLES / "mir-hotspots"
sys.path[:0] = [str(HOT), str(EXAMPLES / "gen1-cycle")]
from counters import count, symbol_table, unique
from cycle import Sample
from instances import F14, PLAIN
import micro
import processes
import profile_gen1

SUFFIX = "instances_types.use_matches_suffix"
INVENTORY = "main.has_named_inventory"
LOAD = "main.load_source"
STAGES = ("core_hir.emit_base_mir", "core_hir.used_platform_operations",
          "core_hir.reachable_definitions", "core_hir.reachable_def_slot",
          "lower_base.lower_base", "lower_base.lower_body", "verify_base.verify_base_with_blame")
READER = REPO / "target/debug/examples/aace-mir-census"


def sources(dir_, rows):
    """semantic_tree.append_source concatenates bytes in inventory order.
    A dN is a definition row, never a byte offset. No order-based guess for
    missing, synthetic or cross-function spans.
    """
    chunks, names, starts, offset = [], [], [], 0
    for module in (dir_ / "inventory.txt").read_text().splitlines():
        data = (dir_ / "s-project" / (module + ".at")).read_bytes()
        for match in re.finditer(rb"^(?:pub[ \t]+)?fn[ \t]+(\w+)\(", data, re.M):
            names.append(module + "." + match[1].decode())
            starts.append(offset + match.start())
        names.append(None)
        starts.append(offset + len(data))
        chunks.append(data)
        offset += len(data)
    project = b"".join(chunks)
    seen = set()
    for row in rows:
        row["source"] = None
        if row["range"]:
            lo, hi = row["range"]
            i = bisect_right(starts, lo) - 1
            if 0 <= i < len(starts) - 1 and lo < hi <= starts[i + 1] and names[i]:
                require(names[i] not in seen, "ambiguous source name")
                row["source"] = names[i]
                seen.add(names[i])
        for site in row["sites"]:
            lo, hi = site["span"]
            expr = project[lo:hi]
            require(0 <= lo < hi <= len(project) and expr.endswith(b".len()"),
                    f"unresolved StrLen {row['name']}")
            site["expression"] = expr.decode()


def text_section(image):
    """One executable PT_LOAD in the Spark static ELF."""
    base, = struct.unpack_from("<Q", image, 32)
    size, n = struct.unpack_from("<HH", image, 54)
    segments = [struct.unpack_from("<IIQQQQ", image, base + i * size) for i in range(n)]
    (off, start, length), = [(off, va, length) for ty, flags, off, va, _, length in segments
                             if ty == 1 and flags & 1]
    require(off + length <= len(image), "truncated ELF text")
    return start, image[off:off + length]


def arm_lengths(body, address, target):
    """1490 LDR literal / B over data / BLR, plus AAC's optional MOV X0,Xn.
    Return the actual BLR addresses. Never count an address literal as a call.
    """
    result = []
    for hit in re.finditer(re.escape(struct.pack("<Q", target)), body):
        if hit.start() % 4 or hit.start() < 8:
            continue
        load, branch = struct.unpack_from("<II", body, hit.start() - 8)
        if load & ~31 != 0x58000040 or branch != 0x14000003:
            continue
        reg = load & 31
        pc = hit.end()
        word, = struct.unpack_from("<I", body, pc)
        if word & ~(31 << 16) == 0xaa0003e0:  # MOV X0, Xn
            require(reg != 0, "overwritten call target")
            pc += 4
            word, = struct.unpack_from("<I", body, pc)
        require(word == 0xd63f0000 | reg << 5, "unresolved length call")
        result.append(address + pc)
    return result


def census(generation, reader, output):
    number = int(generation.name.removeprefix("compiler-"))
    require(generation.name == f"compiler-{number}", "wrong generation path")
    receipt = cycle.check_generation(generation.parent, number, "compiler")
    exe = generation / "compiler.elf"
    reader_sha = sha(reader)
    listing = json.loads(subprocess.check_output([reader, generation], timeout=8))
    require(reader_sha == sha(reader), "changed reader")
    require(listing["abc_sha256"] == receipt["abc_sha256"], "different ABC")
    link = (generation / "experiment-link.txt").read_text()
    require(link.rstrip().endswith("image blake3=" + listing["image_blake3"]), "wrong image")
    objects = re.findall(r'^input "(ac8\.[^"]+)" blake3=([a-f0-9]{64})$', link, re.M)
    rows = listing["functions"]
    symbols = symbol_table(exe)
    require([s for s, _ in objects] == [r["symbol"] for r in rows]
            and len(objects) == len(set(s for s, _ in objects))
            and {s for s, _ in objects} == {s for s in symbols if s.startswith("ac8.")},
            "MIR/object/ELF symbol mismatch")
    sources(generation, rows)
    start, code = text_section(exe.read_bytes())
    length = unique(symbols, "mn_coll_str_len")[0]
    for row, (symbol, obj) in zip(rows, objects, strict=True):
        pc, size = unique(symbols, symbol)
        require(start <= pc < pc + size <= start + len(code), "function outside text")
        body = code[pc - start:pc - start + size]
        sites = arm_lengths(body, pc, length)
        require(len(sites) == row["str_len"], f"length mismatch in {symbol}")
        row.update(entry=pc, code_bytes=size, object_blake3=obj, length_blr=sites)
    known = {r["source"]: r for r in rows if r["source"]}
    suffix = known[SUFFIX]
    require([s["expression"] for s in suffix["sites"]] ==
            ["text.len()", "full_suffix.len()"] * 2 +
            ["text.len()", "text.len()", "full_suffix.len()"]
            and [s["expression"] for s in known[INVENTORY]["sites"]] == ["inventory.len()"],
            "wrong source witnesses")
    totals = Counter()
    for row in rows:
        totals.update(row["ops"])
    require(sha(exe) == receipt["image_sha256"]
            and sha(generation / "experiment-link.txt") == receipt["link_sha256"],
            "changed object or ELF")
    write(output / "census.json", listing)
    sizes = {k: sum(r[k] for r in rows) for k in
             ("slots", "temps", "instructions", "blocks", "frame_cells", "code_bytes")}
    static = dict(profile=listing["profile"], abc_sha256=listing["abc_sha256"],
                  image_sha256=receipt["image_sha256"], reader_sha256=reader_sha,
                  functions=len(rows), sizes=sizes,
                  mir_heap_estimate=listing["mir_heap_estimate"],
                  unresolved=[r["name"] for r in rows if not r["source"]],
                  length_functions=sum(bool(r["sites"]) for r in rows), ops=totals,
                  block_same_view=sum(r["block_same_view"] for r in rows),
                  adjacent_same_view=sum(r["adjacent_same_view"] for r in rows),
                  length_blr=sum(len(r["length_blr"]) for r in rows),
                  runtime_clone_symbol="mn_coll_clone" in symbols,
                  frame_extra=listing["frame_extra"], suffix=suffix)
    return static, rows, known


def diagnostic_suite(root):
    return SimpleNamespace(
        root=root, tag="aace-1520", commit=subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=REPO, text=True).strip(),
        env=dict(PATH="/usr/bin:/bin", TMPDIR=os.environ["TMPDIR"], HOME=str(root),
                 LC_ALL="C", PYTHONDONTWRITEBYTECODE="1"),
        launcher=REPO / "target/debug/examples/mir-hotspots")


def micro_controls(suite, prepare):
    """Reuse PLAN-1490's direct-AC controls as a counter calibration only."""
    lib = REPO / "target/runtime-dev"
    linker = Path(os.environ["ACE_LINUX_ELF_LINKER"])
    suite.env.update(M35_RUNTIME_DIR=str(lib), ACE_LINUX_ELF_LINKER=str(linker))
    inputs = [suite.launcher, linker, linker.parents[1] / "rust-lld",
              lib / "libac_text_runtime.a", lib / "libace_collections_runtime.a",
              HOT / "units.rs", HOT / "micro.py", HOT / "counters.py", REPO / "Cargo.lock"]
    identity = {str(path): sha(path) for path in inputs}
    pin = suite.root / "calibration.json"
    if prepare:
        micro.prepare(suite)
        write(pin, dict(inputs=identity, controls=sha(suite.root / "micro.json")))
    else:
        require(json.loads(pin.read_bytes()) == dict(
            inputs=identity, controls=sha(suite.root / "micro.json")), "changed micro control")
        micro.measure(suite)
    require(identity == {str(path): sha(path) for path in inputs}, "changed calibration tool")


def count_contract(known, hits, modules, name):
    """Independent inventory loop: one final failing check, one load per module."""
    suffix, named, load = (known[key] for key in (SUFFIX, INVENTORY, LOAD))
    inventory, = named["length_blr"]
    require(hits[named["entry"]] == 1 and hits[inventory] == len("\n".join(modules)) + 1
            and hits[load["entry"]] == len(modules), f"{name}: inventory counter")
    visits = hits[suffix["entry"]]
    lengths = [hits[pc] for pc in suffix["length_blr"]]
    require(len(lengths) == 7 and all(0 <= n <= visits for n in lengths),
            "bad suffix counter")
    if name in ("f14", "no-template"):
        expected = [17] * 5 + [9] * 2 if name == "f14" else [0] * 7
        require(visits == expected[0] and lengths == expected,
                f"{name}: suffix counts differ from 1490")
    stages = {k: hits[known[k]["entry"]] for k in STAGES}
    typed, platform = name in ("f14", "no-template"), name == "platform"
    bodies = {"clean": 2, "hosted": 1, "platform": 2}.get(name, 0)
    expected_stages = [int(not typed)] * 2 + [int(platform), 2 * int(platform),
                                             int(not typed), bodies, int(not typed)]
    require(list(stages.values()) == expected_stages, f"{name}: stage counters {stages}")
    return dict(stages=stages, modules=hits[load["entry"]], inventory_len=hits[inventory],
                suffix_entries=visits, suffix_lengths=sum(lengths), suffix_blr_hits=lengths)


def worksheet(name, report, sheet):
    require(report.read_bytes().startswith(b"aac.type-report/1\n"), "wrong type report")
    if name == "f14":
        lines = sheet.read_text().splitlines()
        require(lines[0] == "aac.instance-report/1" and {"TYPE Box_bool", "TYPE Box_i32"} <= set(lines)
                and any(s.startswith("INSTANCE ") and s.endswith(" wrap i32 wrap_i32") for s in lines)
                and any(s.startswith("CALL ") and s.endswith(" app.main 131..138") for s in lines),
                "missing F14 instances")
    else:
        require(not sheet.exists(), "unexpected worksheet")
    return dict(report=sha(report), sheet=sha(sheet) if sheet.exists() else None)


def verify_child(step, observed, child_pid, image, plain):
    owner = os.getpid() if plain else step["pid"]
    processes.check(list(observed.values()), observed, owner, image, 1)
    child, = observed.values()
    require(child["pid"] == child_pid, "counter PID differs from observed compiler")
    step["compiler"] = child


def verify_results(plain, observed):
    require(plain == observed, "instrumentation changed output")


def source_inputs(name):
    if name == "platform":
        # Exact positive reachability control from PLAN-1068 T-17.
        fixture = REPO / "tests/aac-syntax/tests/aac1050_mir.rs"
        case = "fn aac1068_t17_platform_calls_bind_checked_imports_for_the_entry_in_av() {"
        source = fixture.read_text().split(case)[1].split('let source = b"')[1].split('";')[0]
        require(digest(source.encode()) ==
                "9a4761ab7cb6fec3116b3725f31cbc27c4ad5605a0eb481fac21e4cb5763db0c",
                "changed platform fixture")
        return {"main": source}
    if name in ("f14", "no-template"):
        return F14 if name == "f14" else PLAIN
    _, main, util, _ = next(case for case in cycle.CASES if case[0] == name)
    return {"main": main} if util is None else {"main": main, "util": util}


def allocation(log):
    # Process totals include GDB's observation overhead. Keep them separate
    # from the compiler runtime contract and never add up per-step peaks.
    pairs = re.findall(r"^MN-COLL (\w+)=(\d+)$", log, re.M)
    stats = {key: int(value) for key, value in pairs}
    require(len(stats) == len(pairs) and stats["allocs"] == stats["frees"] > 0
            and stats["peak"] > 0 and stats["process_sample_ok"] == 1
            and all(stats[k] == 0 for k in
                    ("invalid", "live", "guest", "bytes", "arena_live", "arena_invalid")),
            "invalid runtime accounting")
    return stats


def project_case(suite, known, name, oracle=None, sample_pcs=False):
    sample = Sample(suite, "debug", name)
    sample.row.update(timing_eligible=False, compiler_sha256=suite.sha256,
                      census_sha256=sha(suite.root / "census.json"),
                      control_sha256=suite.control_sha256)
    typed = name in ("f14", "no-template")
    files = source_inputs(name)
    directory = sample.dir / "app"
    for key, src in files.items():
        path = directory / (key + ".at")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(src.encode())
    sources = {k + ".at": digest(v.encode()) for k, v in files.items()}
    if oracle is not None:
        require(oracle["source"] == sources, "wrong project inputs")
    suffix, named, load = (known[key] for key in (SUFFIX, INVENTORY, LOAD))
    pcs = [suffix["entry"], *suffix["length_blr"], named["entry"],
           *named["length_blr"], load["entry"], *(known[k]["entry"] for k in STAGES)]
    require(len(set(pcs)) == len(pcs) == 11 + len(STAGES), "ambiguous counters")
    for lane in ("plain", "count", *(["witness", "sample"] if sample_pcs else [])):
        report, sheet, abc = (sample.dir / f"out.{ext}" for ext in ("report", "sheet", "abc"))
        env = dict(AAC1047_PROJECT=str(directory), AAC1047_PACKAGE="app", AAC1047_TYPED="1",
                   AAC1047_INVENTORY="\n".join(files), AAC1047_OUTPUT=str(report))
        if typed:
            env.update(A2X_RT_BUDGET="536870912", AAC1048_INSTANCES="1",
                       AAC1048_WORKSHEET=str(sheet))
        else:
            env.update(AAC1047_SYS_TARGET="Linux", AAC1055_ABC=str(abc), AAC1047_HIR="mir",
                       AAC1047_STEPS="200000000", A2X_RT_BUDGET="2199023255552")
        with chdir(directory), processes.watch(suite.exe) as seen:
            if lane == "plain":
                sample.call(lane, [suite.exe], env)
                pid = sample.row["steps"][-1]["pid"]
            elif lane == "count":
                pid, hits = count(sample, suite.exe, env, pcs, lane)
            else:
                pid, pc_log = sample_program(sample, suite.exe, env, lane)
        step = sample.row["steps"][-1]
        verify_child(step, seen, pid, suite.sha256, lane == "plain")
        require(sha(suite.exe) == suite.sha256 and sources == {
            str(p.relative_to(directory)): sha(p) for p in directory.rglob("*") if p.is_file()
        }, "changed diagnostic input")
        step["runtime"] = allocation((sample.dir / f"{lane}.stderr").read_text())
        if typed:
            require(not abc.exists(), "unexpected ABC")
            result = worksheet(name, report, sheet)
        else:
            require(not sheet.exists(), "unexpected worksheet")
            text = report.read_text().rstrip()
            require(text == f"MIR aac.base-mir/1 {abc.stat().st_size}", "wrong MIR report")
            if oracle is not None:
                profile_gen1.check_result(text, sha(abc),
                                          dict(report=oracle["report"], abc_sha256=oracle["abc"]))
            mode = "--platform" if name == "platform" else "--project"
            av = json.loads(subprocess.check_output([READER, mode, abc], timeout=3))
            require(av["value"] == 42 and av["abc"] == sha(abc), "different AV result")
            result = dict(report=sha(report), av=av)
        result["allocations"] = {k: step["runtime"][k] for k in ("allocs", "frees", "peak")}
        for path in (report, sheet, abc):
            if path.exists():
                path.rename(sample.dir / (lane + path.suffix))
        if lane == "plain":
            baseline = result
            sample.row.update(sources=sources, result=result)
        else:
            verify_results(baseline, result)
            if lane == "count":
                sample.row.update(hits=hits, counters=count_contract(known, hits, files, name))
            elif lane == "witness":
                sample.row["witness"] = first_entries(suite.exe, pc_log, known)
            else:
                sample.row["profile"] = sample_profile(suite.exe, pc_log, known)
    require(sha(READER) == suite.reader_sha256, "changed AV reader")
    sample.finish()
    print(name, sample.row["counters"])


# The native AAC image has no mn_coll_clone symbol. Record only its own
# linked entry points. Keep the first copy size separate from total traffic.
WITNESSES = ("mn_coll_str_len", "ac_rt_text_scalars", "mn_coll_share", "mn_coll_move",
             "mn_coll_frame_open", "mn_coll_frame_leave", "ac_rt_own_from_lit",
             "ac_rt_own_clone", "memcpy")
WITNESS_GDB = """
import gdb
child = gdb.selected_inferior().pid
print("probe-pid", child)
pending, stops = {}, []
gdb.events.stop.connect(stops.append)
entries = {gdb.Breakpoint("*" + name).number: name for name in names}
while gdb.selected_inferior().pid:
    gdb.execute("continue", to_string=True)
    if not gdb.selected_inferior().pid:
        break
    point, = stops.pop().breakpoints
    point.enabled = False
    frame = gdb.newest_frame()
    if point.number in pending:
        name, count = pending.pop(point.number)
        if int(frame.read_register("x0")) == 0 or count <= 0:
            raise ValueError("failed first copy or frame")
        print("payload", name, count)
    else:
        name = entries[point.number]
        if name in ("ac_rt_own_clone", "ac_rt_own_from_lit", "mn_coll_frame_open"):
            ret = gdb.Breakpoint("*" + str(int(frame.read_register("x30"))))
            pending[ret.number] = (name, int(frame.read_register("x1")) & 0xffffffff)
        stack = []
        while frame is not None and len(stack) < 24:
            stack.append(int(frame.pc()))
            try:
                frame = frame.older()
            except gdb.error:
                break
        print("witness", name, *stack)
if pending:
    raise ValueError("unfinished first copy or frame")
print("probe-exit", int(gdb.parse_and_eval("$_exitcode")))
"""


def first_entries(exe, text, known):
    raw = re.findall(r"^witness (\S+) ([0-9 ]+)$", text, re.M)
    stacks = profile_gen1.classify(exe, [[int(item) for item in pcs.split()] for _, pcs in raw])
    observed = {name: row for (name, _), row in zip(raw, stacks, strict=True)}
    require(len(raw) == len(observed) and set(observed) <= set(WITNESSES)
            and set(WITNESSES) - set(observed) <= {"ac_rt_own_clone"}
            and all(row[0] == name for name, row in observed.items()), "missing runtime entry")
    lengths = re.findall(r"^payload (\S+) (\d+)$", text, re.M)
    payload = {name: int(value) for name, value in lengths}
    require(len(payload) == len(lengths) and payload.keys() == observed.keys() &
            {"ac_rt_own_clone", "ac_rt_own_from_lit", "mn_coll_frame_open"},
            "missing return")
    cells = payload.pop("mn_coll_frame_open")
    by_symbol = {r["symbol"]: r for r in known.values()}
    caller = observed["mn_coll_frame_open"][1]
    require(by_symbol[caller]["frame_cells"] == cells, "wrong runtime frame count")
    return dict(stacks=observed, first_frame=dict(source=by_symbol[caller]["source"],
                cells=cells, payload_bytes=cells * 16), first_copy_bytes=payload,
                unobserved=sorted(set(WITNESSES) - set(observed)))


def sample_program(sample, exe, env, lane):
    script = HOT / "observe.gdb.py"
    if lane == "witness":
        symbols = symbol_table(exe)
        for key in WITNESSES:
            unique(symbols, key)
        script = sample.dir / "witness.gdb.py"
        script.write_text(f"names = {WITNESSES!r}\n" + WITNESS_GDB)
    args = ["timeout", "8", "gdb", "-nx", "-q", "-batch", "-iex", "set debuginfod enabled off",
            "-iex", "set auto-load off", "-ex", "set disable-randomization off",
            "-ex", "set startup-with-shell off", "-ex", "starti", "-x", script, "--args", exe]
    log = sample.call(lane, args, dict(env, MIR_DIAGNOSTIC=lane)).decode()
    pids = re.findall(r"^probe-pid (\d+)$", log, re.M)
    require(len(pids) == 1 and re.findall(r"^probe-exit (.*)$", log, re.M) == ["0"],
            "incomplete sampling")
    return int(pids[0]), log


def sample_profile(exe, log, known):
    profile = profile_gen1.analyze(exe, log, "sample")
    # Only the interrupted PC contributes to own. The first Auto caller
    # and inclusive frames are separate views, never additive.
    own = Counter()
    by_symbol = {r["symbol"]: r for r in known.values()}
    for symbol, n in profile["own"].items():
        group = ("unknown" if symbol == "unknown" else "auto" if symbol.startswith("ac8.")
                 else "runtime" if symbol.startswith(("mn_", "ac_rt_"))
                 or "ac_text_runtime" in symbol or "ace_collections_runtime" in symbol else "support")
        own[group] += n
    require(sum(own.values()) == sum(profile["nearest_auto"].values()) == profile["n"],
            "incomplete attribution")
    profile["exclusive"] = {group: own[group] for group in ("auto", "runtime", "support", "unknown")}
    profile["stack_limit"] = sum(len(row.split()) == 24
                                 for row in re.findall(r"^sample-pcs ([0-9 ]+)$", log, re.M))
    profile["callers"] = {by_symbol[s]["source"] if s in by_symbol else s: n
                          for s, n in profile["nearest_auto"].items()}
    return profile


def consumer_oracle(suite, name, path, expected_digest):
    require(sha(path) == expected_digest, "wrong control digest")
    control = json.loads(path.read_bytes())
    require(control["schema"] == "aace-traced-control/1"
            and control["inputs"]["tools"]["aac"] == suite.sha256, "wrong control generation")
    row, = (r for r in control["rows"] if r["case"] == name)
    expected, = (r[3] for r in cycle.CASES if r[0] == name)
    require(type(row["value"]) is int and row["value"] == expected
            and row["rc"] == 0 and row["report"].startswith("MIR aac.base-mir/1 "),
            "wrong native oracle")
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--generation", type=Path)
    parser.add_argument("--control", type=Path)
    parser.add_argument("--control-sha256")
    parser.add_argument("--phase", required=True,
                        choices=("micro-build", "micro", "census", "f14", "no-template", "clean", "hosted", "platform"))
    args = parser.parse_args()
    scope = Path(os.environ["AUTO_PLAN_ARTIFACTS"])
    require(Path.cwd() == REPO and scope.name == "plan-1520"
            and scope.is_absolute() and scope.resolve(strict=True) == scope, "wrong plan scope")
    root = local(args.root, scope)
    scratch = local(Path(os.environ["TMPDIR"]), scope)
    cycle.disjoint(root, scratch)
    suite = diagnostic_suite(root)
    if args.phase in ("micro-build", "micro"):
        if args.phase == "micro-build":
            root.mkdir()
        micro_controls(suite, args.phase == "micro-build")
        return
    require(args.generation, "missing --generation")
    generation = local(args.generation, scope)
    cycle.disjoint(root, generation.parent, scratch)
    root.mkdir()
    static, _, known = census(generation, READER, root)
    write(root / "static.json", static)
    if args.phase == "census":
        print(json.dumps(static))
        return
    suite.exe = generation / "compiler.elf"
    suite.sha256 = static["image_sha256"]
    suite.reader_sha256 = static["reader_sha256"]
    suite.control_sha256 = None
    oracle = None
    if args.phase in ("clean", "hosted"):
        require(args.control and args.control_sha256, "missing control and pin")
        oracle = consumer_oracle(suite, args.phase, local(args.control, scope), args.control_sha256)
        suite.control_sha256 = args.control_sha256
    project_case(suite, known, args.phase, oracle, sample_pcs=oracle is not None)


if __name__ == "__main__":
    main()
