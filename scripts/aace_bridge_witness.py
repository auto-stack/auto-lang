#!/usr/bin/env python3
"""PLAN-1520. Replay one SDK request on its own Spark Bridge worker.

Debug-only CPU intervals include breakpoint costs and omit descheduled time.
The project timing harness must never use these intervals as A/A samples.
The separate --text-gap diagnostic never replaces the failed CLI result.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import time

import aace_native_cycle as cycle
from aace_native_cycle import digest, require, sha, write

LOWER = "ace_native::collections_lower::"
SYMBOLS = {
    "execute": "ace_aac_bridge::execution::run",
    "decode": "ace_av_core::abc::decode_abc",
    "verify": "ace_av_core::abc_verify::verify_abc",
    "hosted": "ace_aac_bridge::execution::spark_collections_objects",
    "split": "ace_av::cache::split_units",
    "admit": LOWER + "admit_hosted_unit",
    "layout": LOWER + "admit_layouts_lane",
    "emit": LOWER + "emit_hosted_unit_elf_for_target",
    "isa": "ace_native::emit::make_isa_for_target_speed",
    "emit_admitted": LOWER + "emit_admitted",
    "builder_new": "<cranelift_frontend::frontend::FunctionBuilder>::new",
    "builder_finalize": "<cranelift_frontend::frontend::FunctionBuilder>::finalize",
    "compile": "<cranelift_codegen::context::Context>::compile",
    "optimize": "<cranelift_codegen::context::Context>::optimize",
    "finish": "<cranelift_object::backend::ObjectModule>::finish",
    "object_emit": "<cranelift_object::backend::ObjectProduct>::emit",
    "define": "<cranelift_object::backend::ObjectModule as cranelift_module::module::Module>::define_function",
    "support": "ace_native::linux_support::emit_linux_support_object_for",
    "exit_shim": "ace_native::console::emit_lang_exit_shim_elf_for",
    "wrapper": LOWER + "emit_wrapper_elf_hosted_mode_for",
    "append": "ace_aac_bridge::execution::append_object",
}


def addresses(exe):
    table = subprocess.check_output(
        ["/usr/bin/nm", "-nCS", "--defined-only", exe], timeout=2, text=True)
    names = {symbol: key for key, symbol in SYMBOLS.items()}
    result = {}
    for line in table.splitlines():
        parts = line.split(maxsplit=3)
        if len(parts) != 4 or parts[2] not in ("T", "t") or parts[3] not in names:
            continue
        key = names[parts[3]]
        require(key not in result and int(parts[1], 16) > 0, "ambiguous Bridge symbol")
        result[key] = int(parts[0], 16)
    require(result.keys() == SYMBOLS.keys() and len(set(result.values())) == len(result),
            "missing or aliased Bridge symbol")
    return result


# The SDK dev worker is an AArch64 PIE. Read the executable offset-zero
# mapping of this debugger's child. Use no attach, eval of user input, or
# fixed address. x30 at a function's first instruction is the caller's return.
PROBE = r"""
import gdb, json, os
pid = gdb.selected_inferior().pid
def require(ok):
    if not ok:
        raise ValueError("invalid Bridge probe")
require(pid > 0)
proc = "/proc/%d/" % pid
exe = os.readlink(proc + "exe")
with open(proc + "maps") as src:
    segment, = [p[0] for p in (line.split(maxsplit=5) for line in src)
                if len(p) == 6 and p[5].rstrip() == exe and int(p[2], 16) == 0 and "x" in p[1]]
base, limit = [int(x, 16) for x in segment.split("-")]
with open(proc + "stat") as src:
    tick = int(src.read().rsplit(") ", 1)[1].split()[19])
def cpu():
    with open(proc + "schedstat") as src:
        return int(src.read().split()[0])
def stop_at(pc):
    require(base <= pc < limit and pc % 4 == 0)
    return gdb.Breakpoint("*%d" % pc, internal=True)
with open("addresses.json") as src:
    entries = {stop_at(base + off).number: key for key, off in json.load(src).items()}
events, stops, stack = [], [], []
gdb.events.stop.connect(stops.append)
while gdb.selected_inferior().pid:
    require(gdb.selected_inferior().pid == pid and os.readlink(proc + "exe") == exe)
    gdb.execute("continue", to_string=True)
    if not gdb.selected_inferior().pid:
        break
    thread, = gdb.selected_inferior().threads()
    require(thread.ptid[:2] == (pid, pid))
    now = cpu()
    stop, = stops
    stops.clear()
    point, = stop.breakpoints
    frame = gdb.newest_frame()
    if point.number in entries:
        key = entries[point.number]
        ret = int(frame.read_register("x30"))
        stack.append((stop_at(ret).number, key))
        events.append(["enter", key, now])
    else:
        expected, key = stack.pop()
        require(expected == point.number)
        point.delete()
        events.append(["exit", key, now])
require(not stack and int(gdb.parse_and_eval("$_exitcode")) == 0)
with open("events.json", "x") as f:
    json.dump(dict(pid=pid, start_tick=tick, exe=exe, base=base, events=events), f)
"""


# Contract for this one verified List<int> example, never a generic profile.
# FunctionBuilder's inclusive interval includes instructions from new through
# finalize. Only its two endpoints are symbols. Preserve both measured calls.
FUNCTION = ("builder_new", "builder_finalize", ("define", ("compile", "optimize")),
            "finish", "object_emit")
HOSTED = ("execute", "decode", "verify",
          ("hosted", "split", ("admit", "layout"),
           ("emit", "layout", "isa", ("emit_admitted", *FUNCTION)), "append",
           "support", "append", ("exit_shim", *FUNCTION), "append",
           ("wrapper", *FUNCTION), "append"))


def expected_calls(node):
    name, children = (node, ()) if isinstance(node, str) else (node[0], node[1:])
    yield ("enter", name)
    for child in children:
        yield from expected_calls(child)
    yield ("exit", name)


def measured_calls(events):
    require([(op, name) for op, name, _ in events] == list(expected_calls(HOSTED)),
            "missing return or unexpected hosted call sequence")
    for op, name, at in events:
        if op == "enter" and name == "builder_new":
            yield "enter", "builder", at
        yield op, name, at
        if op == "exit" and name == "builder_finalize":
            yield "exit", "builder", at


def intervals(events):
    """Return inclusive and exclusive CPU intervals. Only exclusive times add."""
    stack, spans = [], []
    prev = 0
    for action, name, at in measured_calls(events):
        require(type(at) is int and at >= prev, "out-of-order event")
        prev = at
        if action == "enter":
            require(stack or not spans, "multiple roots")
            stack.append([name, at, 0])
            continue
        require(action == "exit" and stack and stack[-1][0] == name, "unpaired return")
        _, start, children = stack.pop()
        elapsed = at - start
        require(elapsed > 0 and 0 <= children <= elapsed, "out-of-bounds interval")
        enclosing = [r[0] for r in stack] + [name]
        owner = next((key for key in enclosing if key in ("emit", "support", "exit_shim", "wrapper")), None)
        spans.append(dict(stage=name, parent=stack[-1][0] if stack else None,
                          owner=owner, derived=name == "builder",
                          start_cpu_ns=start, end_cpu_ns=at,
                          total_cpu_ns=elapsed, self_cpu_ns=elapsed - children))
        if stack:
            stack[-1][2] += elapsed
    require(spans and not stack, "missing return")
    require(sum(r["self_cpu_ns"] for r in spans) == spans[-1]["total_cpu_ns"],
            "double-counted CPU intervals")
    return spans


def match_response(actual, original):
    require(actual == original, "Bridge response changed")
    meta, payload = cycle.bridge_frame(actual, b"AR01")
    out = meta["outcome"]
    parts = [*out["units"], out["wrapper"]]
    require(out["status"] == "objects" and out["runtime"] == "collections" and out["entry"].startswith("ac8.")
            and [p["symbol"] for p in parts] == [out["entry"], "_start", "mn-lang-exit-shim-elf", "ac_start"],
            "wrong hosted object order")
    for part in parts:
        size = part["len"]
        require(type(size) is int and 0 < size <= len(payload), "object outside response")
        require(list(cycle.recovery.b4_verify.blake3_hash(payload[:size])) == part["hash"],
                "wrong hosted object")
        payload = payload[size:]
    require(not payload, "extra object bytes")
    return {p["symbol"]: p["len"] for p in parts}


def extract(control, pin, sdk, case):
    raw = control.read_bytes()
    require(digest(raw) == pin, "wrong control pin")
    record = json.loads(raw)
    inp = record["inputs"]
    row, = [r for r in record["rows"] if r["case"] == case]
    _, source, _, oracle = next(c for c in cycle.CASES if c[0] == case)
    hosted = case == "hosted"
    require(record["schema"] == "aace-traced-control/1" and oracle == 42
            and row["value" if hosted else "expected"] == oracle and row["rc"] == (0 if hosted else 3)
            and row["source"] == {"main.at": digest(source.encode())}, "wrong SDK witness")
    exe = sdk / "bin/ace-aac-bridge.exe"
    manifest = json.loads((sdk / "sdk-manifest.json").read_bytes())
    valid = cycle.package.validate_sdk_dir(sdk)
    require(valid["valid"] and valid["sdk_digest"] == inp["sdk"]
            and sha(exe) == inp["tools"]["ace_aac_bridge"]
            and sha(cycle.REPO / "Cargo.lock") == inp["lock"], "wrong SDK or lock")
    raw_trace = (control.parent / case / "trace").read_bytes()
    require(digest(raw_trace) == row["trace_sha256"], "changed SDK trace")
    observed, starts, ends = cycle.timestamped_trace(raw_trace.decode().splitlines())
    processes = cycle.check_processes(observed, [Path(r["path"]) for r in row["processes"]], row["rc"], oracle)
    require(processes == row["processes"] and observed[0][2][2] == [str(exe), "--worker"]
            and cycle.phase_bounds(processes, starts, ends, row["traced_ns"]) == row["phase_bounds"],
            "wrong Bridge invocation")
    cli, worker = processes[0]["pid"], processes[2]["pid"]
    request, = [d for p, fd, d in observed[3] if p == cli and fd > 2 and d.startswith(b"AQ01")]
    response = b"".join(d for p, fd, d in observed[3] if p == worker and fd == 1)
    _, abc = cycle.bridge_frame(request, b"AQ01")
    summary, outcome, objects = cycle.exchange(observed, abc, manifest, hosted)
    require(summary["bridge"] == row["bridge"] and digest(abc) == row["abc"]
            and len(objects) == (row["object_bytes"] if hosted else 0), "wrong Bridge binding")
    if not hosted:
        require(len(processes) == 3 and row["gap"] == "bridge.capability"
                and outcome["status"] == "failure" and outcome["error"]["kind"] == "admission"
                and outcome["error"]["code"] == row["gap"], "not the original text rejection")
    return exe, inp, row, request, response


def text_request(request):
    """Only the frozen pure text sample. Do not forward arbitrary input capabilities."""
    meta, abc = cycle.bridge_frame(request, b"AQ01")
    require(meta["capabilities"] == [] and abc.startswith(b"AVAD") and int.from_bytes(abc[6:8], "little") == 3
            and cycle.recovery.parse_abc_header_caps(abc)[3] == ["ac.runtime.text.v1"],
            "not the text capability gap")
    data = json.dumps(dict(meta, capabilities=["ac.runtime.text.v1"]), separators=(",", ":")).encode()
    lengths = len(data).to_bytes(4, "little") + len(abc).to_bytes(4, "little")
    return b"AQ01" + lengths + cycle.recovery.b4_verify._aq01_body_hash(data, abc) + data + abc


def text_gap(root, sdk, inputs, row, request, expected, original, pin):
    linker = Path(os.environ["ACE_LINUX_ELF_LINKER"])
    runtime = sdk / "lib/runtime-dev/libac_text_runtime.a"
    manifest = json.loads((sdk / "sdk-manifest.json").read_bytes())
    archive, = [r for r in manifest["runtime_archives"] if sdk / r["rel_path"] == runtime]
    exe = sdk / "bin/ace-aac-bridge.exe"

    def identities():
        require(sha(runtime) == archive["sha256"] and sha(exe) == inputs["tools"]["ace_aac_bridge"]
                and sha(linker) == inputs["linker"] and sha(linker.parents[1] / "rust-lld") == inputs["rust_lld"],
                "wrong linker, Bridge or text archive")

    def run(command, data=b""):
        return subprocess.run(command, input=data, capture_output=True, cwd=root, env={}, timeout=2)

    identities()
    require(original == expected, "changed text rejection")
    changed = text_request(request)
    worker = run([exe, "--worker"], changed)
    require(worker.returncode == 0 and not worker.stderr, "text worker failed")
    reply, payload = cycle.bridge_frame(worker.stdout, b"AR01")
    out = reply["outcome"]
    require(bytes(reply["id"]).hex() == row["bridge"]["id"] and reply["request_hash"] == list(changed[12:44])
            and out["status"] == "objects" and out["runtime"] == "text", "wrong text response")
    parts = [*out["units"], out["wrapper"]]
    require(out["entry"].startswith("ac8.") and [p["symbol"] for p in parts] ==
            [out["entry"], "_start", "mn_typed_trap", "mn_lang_exit_report", "ac_start"], "text object order")
    paths = []
    for i, part in enumerate(parts):
        size = part["len"]
        require(type(size) is int and 0 < size <= len(payload), "text object size")
        data, payload = payload[:size], payload[size:]
        require(list(cycle.recovery.b4_verify.blake3_hash(data)) == part["hash"], "wrong text object")
        path = root / f"{i}.o"
        path.write_bytes(data)
        paths.append(path)
    require(not payload, "extra text object bytes")
    # Match the CLI link order. The only input added on the second run is the SDK text archive.
    elf = root / "probe.elf"
    command = [linker, "--entry=_start", "-static", "--build-id=none", "--gc-sections",
               "-o", elf, paths[-1], *paths[:-1]]
    missing = run(command)
    require(missing.returncode == 1 and b"undefined symbol: ac_rt_text_scalars" in missing.stderr
            and not elf.exists(), "wrong missing-runtime control")
    linked = run([*command, runtime])
    require(linked.returncode == 0 and not linked.stderr, "text archive link failed")
    info = cycle.package.inspect_elf64_bytes(elf.read_bytes())
    require(info["static_elf"] and info["e_machine"] == cycle.package.ELF_MACHINE_AARCH64, "wrong text ELF")
    image = sha(elf)
    actual = run([elf])
    require(actual.returncode == 42 and sha(elf) == image, "text result changed")
    identities()
    write(root / "text-gap.json", dict(
        schema="aace-text-gap/1", timing_eligible=False, control=pin, inputs=inputs,
        cli_error=row["gap"], original=row["bridge"], abc=row["abc"], request=digest(changed),
        response=digest(worker.stdout), objects=parts, missing="ac_rt_text_scalars",
        runtime=archive["sha256"], diagnostic_elf=image, diagnostic_exit=actual.returncode))
    print("CLI still rejected. Text-only request needs ac_rt_text_scalars. SDK archive probe returned 42.")


def check_child(result, exe, log, gdb_ns):
    pid = result["pid"]
    require(result["exe"] == str(exe) and type(pid) is int and pid > 0
            and result["start_tick"] > 0
            and log.splitlines()[-1:] == [f"[Inferior 1 (process {pid}) exited normally]"],
            "wrong debugger child")
    spans = intervals(result["events"])
    require(spans[-1]["end_cpu_ns"] <= gdb_ns, "worker CPU outside debugger interval")
    return spans


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("control", "root", "sdk"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--control-sha256", required=True)
    parser.add_argument("--text-gap", action="store_true", help="isolate D-1520-01 without GDB")
    args = parser.parse_args()
    scope = Path(os.environ["AUTO_PLAN_ARTIFACTS"])
    require(scope.is_absolute() and scope.resolve(strict=True) == scope and scope.name == "plan-1520"
            and cycle.REPO == Path.cwd(), "wrong experiment scope")
    root, sdk, control, temp = [cycle.local(p, scope) for p in
                                (args.root, args.sdk, args.control, Path(os.environ["TMPDIR"]))]
    cycle.disjoint(root, sdk, control.parent, temp)
    case = "text" if args.text_gap else "hosted"
    exe, inputs, row, request, expected = extract(control, args.control_sha256, sdk, case)
    pin = inputs["tools"]["ace_aac_bridge"]
    root.mkdir()
    env = dict(PATH="/usr/bin:/bin", LC_ALL="C", HOME=str(root), TMPDIR=str(temp),
               SHELL="/bin/sh", PYTHONDONTWRITEBYTECODE="1")
    (root / "request.bin").write_bytes(request)
    begin = time.monotonic_ns()
    plain = subprocess.run([exe, "--worker"], input=request, capture_output=True, timeout=2,
                           cwd=root, env=env, check=True)
    plain_ns = time.monotonic_ns() - begin
    require(not plain.stderr and sha(exe) == pin, "changed or noisy worker")
    if args.text_gap:
        return text_gap(root, sdk, inputs, row, request, expected, plain.stdout, args.control_sha256)
    parts = match_response(plain.stdout, expected)
    write(root / "addresses.json", addresses(exe))
    (root / "probe.gdb.py").write_text(PROBE)
    cmd = ["/usr/bin/gdb", "-nx", "-batch", "-q", "-iex", "set debuginfod enabled off",
           "-iex", "set auto-load off", "-ex", "set disable-randomization off",
           "-ex", "set print frame-info location",
           "-ex", "starti --worker < request.bin > response.bin", "-x", "probe.gdb.py", str(exe)]
    begin = time.monotonic_ns()
    with (root / "gdb.log").open("xb") as log:
        subprocess.run(cmd, cwd=root, env=env, timeout=5, check=True,
                       stdout=log, stderr=subprocess.STDOUT)
    gdb_ns = time.monotonic_ns() - begin
    result = json.loads((root / "events.json").read_bytes())
    require(sha(exe) == pin, "changed debugger worker")
    match_response((root / "response.bin").read_bytes(), expected)
    spans = check_child(result, exe, (root / "gdb.log").read_text(), gdb_ns)
    counts = {name: sum(s["stage"] == name for s in spans) for name in SYMBOLS}
    for span, symbol in zip((s for s in spans if s["stage"] == "append"), parts, strict=True):
        span["symbol"] = symbol
    write(root / "witness.json", dict(
        schema="aace-bridge-witness/1", timing_eligible=False, control=args.control_sha256,
        bridge_sha256=pin, sdk_digest=inputs["sdk"], trace_sha256=row["trace_sha256"],
        trace_worker=row["processes"][2], abc_sha256=row["abc"], frames=row["bridge"], objects=parts,
        plain_wall_ns=plain_ns, gdb_wall_ns=gdb_ns, spans=spans, counts=counts, child=result))
    print(f"{sum(counts.values())} calls, {len(spans)} spans, execute CPU {spans[-1]['total_cpu_ns']} ns, "
          f"worker wall {plain_ns} ns, debugger wall {gdb_ns} ns")


if __name__ == "__main__":
    main()
