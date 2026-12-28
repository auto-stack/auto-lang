"""Attribute individual PC samples to linked functions, never to guessed ranges."""
from bisect import bisect_right
from collections import Counter
from contextlib import chdir
import json
from pathlib import Path
import re

from counters import symbol_table, unique
from cycle import Sample, require, sha
from instances import PLAIN
from processes import check, watch


def classify(exe, pcs):
    symbols = symbol_table(exe)
    rows = sorted((start, start + size, name) for name, hits in symbols.items()
                  for start, size in hits if size)
    starts = [r[0] for r in rows]

    def lookup(pc):
        idx = bisect_right(starts, pc) - 1
        if idx >= 0 and pc < rows[idx][1]:
            return rows[idx][2]
        return "unknown"

    return [[lookup(pc if i == 0 else pc - 4) for i, pc in enumerate(row)] for row in pcs]


def analyze(exe, out, lane):
    if lane == "sample":
        pcs = [list(map(int, row.split())) for row in re.findall(r"^sample-pcs ([0-9 ]+)$", out, re.M)]
        require(len(pcs) >= 100, "too few samples")
        stacks = classify(exe, pcs)
        own = Counter(s[0] for s in stacks)
        inclusive = Counter(name for stack in stacks for name in set(stack))
        auto = Counter(next((name for name in stack if name.startswith("ac8.")), "unknown")
                       for stack in stacks)
        return dict(n=len(pcs), own=own, inclusive=inclusive, nearest_auto=auto,
                    length_samples=sum("mn_coll_str_len" in row or "ac_rt_text_scalars" in row
                                       for row in stacks))
    entries = re.findall(r"^witness (\S+) ([0-9 ]+)$", out, re.M)
    stacks = classify(exe, [list(map(int, row.split())) for _, row in entries])
    hits = {name: stack for (name, _), stack in zip(entries, stacks)}
    require(len(hits) == len(entries) and all(row[0] == name for name, row in hits.items())
            and {"mn_coll_str_len", "ac_rt_text_scalars", "mn_coll_clone", "mn_coll_share",
                 "mn_coll_move", "ac_rt_own_clone", "ac_rt_own_from_lit"} == hits.keys(), "invalid witness")
    payload = {name: int(n) for name, n in re.findall(r"^copied (\S+) (\d+)$", out, re.M)}
    require(payload.keys() == hits.keys() & {"ac_rt_own_clone", "ac_rt_own_from_lit"},
            "copy return missing")
    return dict(witness=hits, first_success_payload_bytes=payload)


def check_result(report, abc, oracle):
    require(report == oracle["report"] and abc == oracle["abc_sha256"],
            "instrumentation changed the result")


def profile(suite, lane):
    sample = Sample(suite, "debug", lane)
    sample.bind(suite.dest)
    # Original golden SHA256 + AV validation in a fresh admitted consumer.
    sample.observe("43", "compile")
    oracle, = sample.row["observations"]
    source, report, abc = (sample.dir / p for p in ("main.at", "report", "out.abc"))
    source.write_text(PLAIN["main"])
    symbols = symbol_table(suite.exe)
    for name in ("mn_coll_str_len", "ac_rt_text_scalars"):
        unique(symbols, name)
    env = dict(MIR_DIAGNOSTIC=lane, A2X_RT_BUDGET="33554432", AAC1047_INPUT=str(source),
               AAC1047_OUTPUT=str(report), AAC1047_TYPED="1", AAC1047_HIR="mir",
               AAC1055_ABC=str(abc), PYTHONDONTWRITEBYTECODE="1")
    script = Path(__file__).resolve().with_name("observe.gdb.py")
    args = ["timeout", "8", "gdb", "-nx", "-q", "-batch", "-iex", "set debuginfod enabled off",
            "-iex", "set auto-load off", "-ex", "set disable-randomization off",
            "-ex", "set startup-with-shell off", "-ex", "starti", "-x", script, "--args", suite.exe]
    with chdir(sample.dir), watch(suite.exe) as seen:
        out = sample.call(lane, args, env).decode()
    step = sample.row["steps"][-1]
    check(list(seen.values()), seen, step["pid"], suite.sha256, 1)
    child, = seen.values()
    require(re.findall(r"^probe-pid (\d+)$", out, re.M) == [str(child["pid"])]
            and re.findall(r"^probe-exit (.*)$", out, re.M) == ["0"], "missing process outcome")
    check_result(report.read_text().rstrip(), sha(abc), oracle)
    data = analyze(suite.exe, out, lane)
    sample.row["profile"] = data | dict(source_sha256=sha(source), gen1=child)
    sample.finish()
    print(json.dumps(data))
