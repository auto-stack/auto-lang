"""Join the detailed Spark trace to the verified producer and its unstripped ELF."""

import hashlib
from pathlib import Path
import re
import subprocess


def _ordered_mir(trace, direct):
    if "mir_error" in trace:
        raise ValueError(f"MIR observation failed: {trace['mir_error']}")
    reads = direct["stage_trace"]["isa_readback"]
    rows = trace["functions"]
    if not (direct["units"] == reads["isa_reads"] == len(reads["symbols"]) == len(rows)
            == trace["counts"]["isa_reads"] == trace["stages"]["mir_digest"]["calls"] > 0):
        raise ValueError("incomplete function ISA/MIR coverage")
    digest = hashlib.sha256(b"gen1-ordered-mir/1")
    for i, (row, symbol) in enumerate(zip(rows, reads["symbols"], strict=True)):
        if row["index"] != i or row["symbol"] != symbol:
            raise ValueError(f"ISA readback mismatch at unit {i}: {symbol}")
        if not re.fullmatch("[0-9a-f]{64}", row.get("mir_blake3", "")):
            raise ValueError(f"invalid MIR digest at unit {i}: {symbol}")
        name = symbol.encode()
        digest.update(len(name).to_bytes(8, "little"))
        digest.update(name)
        digest.update(row["mir_blake3"].encode("ascii"))
    if digest.hexdigest() != trace["ordered_mir_sha256"]:
        raise ValueError("ordered MIR digest mismatch")
    return digest.hexdigest()


def _live(trace):
    # Only the disassembly proxy is restricted to retained definitions.
    # All emitted functions still contribute to the ordered MIR/ISA proof.
    if "link_graph_error" in trace:
        raise ValueError(trace["link_graph_error"])
    rows = trace["functions"]
    graph = trace["link_graph"]
    edges = {r["symbol"]: e for r, e in zip(rows, graph["edges"], strict=True)}
    if len(edges) != len(rows) or not graph["roots"]:
        raise ValueError("duplicate unit or missing link roots")
    if any(dst not in edges for refs in [graph["roots"], *edges.values()] for dst in refs):
        raise ValueError("unknown ac8 relocation target")
    live = set()
    stack = list(graph["roots"])
    while stack:
        symbol = stack.pop()
        if symbol not in live:
            live.add(symbol)
            stack.extend(edges[symbol])
    return ([r for r in rows if r["symbol"] in live],
            [r["symbol"] for r in rows if r["symbol"] not in live])


def _ranges(elf, rows):
    # Gen1 links in unit order. Collect *all* ac8 definitions so an extra
    # function, a missing suffix or a duplicate cannot hide in a filtered set.
    ranges = []
    output = subprocess.check_output(["nm", "-nS", "--defined-only", elf], text=True)
    for line in output.splitlines():
        fields = line.split()
        if not fields or not fields[-1].startswith("ac8."):
            continue
        i = len(ranges)
        if (len(fields) != 4 or fields[2] != "T" or i >= len(rows)
                or fields[3] != rows[i]["symbol"]):
            raise ValueError(f"ELF symbol mismatch at unit {i}: {line}")
        address, size = int(fields[0], 16), int(fields[1], 16)
        if (address % 4 or size % 4 or size <= 0 or size != rows[i]["code_bytes"]
                or (ranges and address < ranges[-1][1])):
            raise ValueError(f"invalid ELF function extent at unit {i}: {line}")
        ranges.append((address, address + size))
    if len(ranges) != len(rows):
        raise ValueError(f"missing ELF function at unit {len(ranges)}")
    return ranges


_STACK = re.compile(rb"\[(?:sp|x29)[,\]]")
_REG = rb"(?:[wxbsdqh]\d+|v\d+\.\d+[bhsd])"
_MOVE = re.compile(_REG + rb",\s*" + _REG)


def _proxy(elf, ranges):
    # Stream one disassembly. Check every four-byte position, including zeros
    # and embedded literals, and skip any padding or non-unit code in gaps.
    i = loads = stores = moves = 0
    start, end = ranges[0]
    expected = start
    command = ["objdump", "-dz", "-j", ".text", "--no-show-raw-insn",
               f"--start-address={start:#x}", f"--stop-address={ranges[-1][1]:#x}", elf]
    with subprocess.Popen(command, stdout=subprocess.PIPE) as proc:
        for line in proc.stdout:
            if b":\t" not in line:
                continue
            addr, op, *operands = line.split(b"\t", 2)
            pc = int(addr[:-1], 16)
            if pc < start:
                continue
            if pc != expected:
                raise ValueError(f"incomplete disassembly at unit {i}, expected {expected:#x}")
            if operands:
                if op in (b"mov", b"fmov") and _MOVE.fullmatch(operands[0].strip()):
                    moves += 1
                elif op.startswith(b"ld") and _STACK.search(operands[0]):
                    loads += 1
                elif op.startswith(b"st") and _STACK.search(operands[0]):
                    stores += 1
            expected += 4
            if expected == end:
                i += 1
                if i < len(ranges):
                    start, end = ranges[i]
                    expected = start
    if proc.returncode:
        raise subprocess.CalledProcessError(proc.returncode, command)
    if i != len(ranges):
        raise ValueError(f"truncated disassembly at unit {i}")
    return dict(stack_loads=loads, stack_stores=stores, register_moves=moves,
                proxy="Static LD*/ST* via SP or X29 (pairs count once) and register MOV/FMOV "
                      "excluding SP and zero registers. Includes ABI, locals and frame traffic, "
                      "may decode inline literals, misses indirect stack addresses and other "
                      "copy idioms. This proxy cannot isolate allocator spills.")


def audit(trace: dict, direct: dict, elf: Path) -> dict:
    """After account.check_native and receipt/ELF admission, outside timed samples."""
    mir = _ordered_mir(trace, direct)
    if elf.stat().st_size != direct["elf_bytes"]:
        raise ValueError("unexpected Gen1 ELF size")
    rows = trace["functions"]
    live, removed = _live(trace)
    ranges = _ranges(elf, live)
    return dict(mir=mir, units=len(rows), object_bytes=sum(f["object_bytes"] for f in rows),
                code_bytes=sum(f["code_bytes"] for f in rows), linked_units=len(live),
                linked_code_bytes=sum(end - start for start, end in ranges),
                gc_symbols=removed, **_proxy(elf, ranges))
