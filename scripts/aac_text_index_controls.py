#!/usr/bin/env python3
"""PLAN-1540 V-02/03. Run one real source control with prepared ELF files.

Use --list to enumerate cases. For calibration run fuel-probe at one proposed
--steps value with the original compiler in both arms. Freeze the lowest successful
value before running fuel, which requires that exact value and rejects one less.
The caller prepares the tools and owns the new output directory and its cleanup.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import struct
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from pathlib import Path

if __package__:
    from .m8_b4_safety_amp_verify import assert_zero_mn_coll_leaks
else:
    from m8_b4_safety_amp_verify import assert_zero_mn_coll_leaks

SCOPE = Path.home() / "autostack/plan-artifacts/plan-1540"
STEPS = 200_000_000
RT_BUDGET = "2199023255552"
LIMIT_NS = 10_000_000_000
CASES = (
    "scalar", "single", "empty", "escaped", "unicode", "duplicate",
    "before", "at", "after", "raw", "collection", "wrong-ordinal", "wrong-type", "missing",
    "key-miss", "raw-key-miss", "edit", "text-edit", "recover", "fuel-low", "fuel-probe", "fuel",
)


def require(condition: bool, reason: str) -> None:
    if not condition:
        raise ValueError(reason)


@dataclass(frozen=True)
class Request:
    main: str
    value: int | None
    util: str | None = None
    error: str | None = None
    mode: str = "mir"
    steps: int = STEPS

    def sources(self) -> dict[str, bytes]:
        sources = {"main": self.main.encode()}
        if self.util is not None:
            sources["util"] = self.util.encode()
        return sources


def requests(case: str, threshold: int, steps: int | None) -> list[Request]:
    require(case in CASES, f"unknown case {case}")
    require(2 <= threshold <= 64, "expected a small-table threshold between 2 and 64")
    if case in ("fuel", "fuel-probe"):
        require(steps is not None, "specify the frozen fuel or one calibration point")
    if steps is None:
        steps = 1 if case == "fuel-low" else STEPS
    require(1 <= steps <= STEPS, "invalid AAC1047_STEPS")

    def expression(expr: str, value: int) -> Request:
        return Request("fn main() int { return " + expr + " }\n", value, steps=steps)

    # Adjacent literal rows must remain distinct even where their decoded values agree.
    small = {
        "scalar": ("19 + 23", 42),
        "single": ('"abc".len() + 39', 42),
        "empty": ('"".len() + 42', 42),
        "escaped": ('"a\\n\\tb".len() + 38', 42),
        "unicode": ('"中é".len() + "中é".len() + "a\\n\\tb".len() + 34', 42),
        "duplicate": ('"same".len() + "x".len() + "same".len() + 33', 42),
        "wrong-ordinal": ('"a".len() + "bc".len()', 3),
    }
    if case in small:
        return [expression(*small[case])]
    if case in ("key-miss", "raw-key-miss"):
        # Only for explicitly staged missing_key subjects. The same valid
        # source succeeds on all ordinary compilers.
        req, = requests("at", threshold, steps)
        return [Request(req.main, None, mode="mir" if case == "key-miss" else "mir-raw",
                        error="mir.reference", steps=steps)]
    if case == "raw":
        req, = requests("at", threshold, steps)
        return [Request(req.main, req.value, mode="mir-raw", steps=steps)]
    if case == "collection":
        return [Request('fn main() int {\n    var v = List<int>.new()\n'
                        '    v.push("xyz".len())\n    return v.get(0) + 39\n}\n', 42, steps=steps)]
    if case == "wrong-type":
        # Existing driver verifier injection, using its frozen typed near-neighbour.
        return [Request("fn f(value int, enabled bool) int { if enabled { return value }\n"
                        " return 0 }\nfn main() int { return f(enabled: true, value: 7) }",
                        None, error="mir.type", mode="mir-type", steps=steps)]
    if case in ("before", "at", "after", "fuel-low", "fuel-probe", "fuel"):
        n = threshold + {"before": -1, "at": 0}.get(case, 1)
        literals = ["x" * (i % 3 + 1) for i in range(n)]
        req = expression(" + ".join(f'"{s}".len()' for s in literals), sum(map(len, literals)))
        if case in ("fuel-low", "fuel-probe", "fuel"):
            require(case != "fuel" or steps > 1, "one less must be a positive budget")
            refusal = Request(req.main, req.value if case == "fuel-probe" else None,
                              error="resource.semantic", steps=steps - int(case == "fuel"))
            return [req, refusal] if case == "fuel" else [refusal]
        return [req]

    # Same two modules and scalar edit as the PLAN-1520 SDK consumer.
    main = ("use app.util.compute\nfn main() int {\n    let base = 10\n"
            "    return compute(base, 4) + 2\n}\n")
    util = ("pub fn compute(a int, b int) int {\n    var acc = 0\n    var i = 0\n"
            "    for (i < b) {\n        acc = acc + a\n        i = i + 1\n    }\n"
            "    return acc\n}\n")
    if case in ("text-edit", "recover"):
        main = "use app.util.compute\nfn main() int { return compute() + 39 }\n"
        util = 'pub fn compute() int { return "abc".len() }\n'
    missing = Request("use app.util.broken\nfn main() int { return broken() }\n", None,
                      "pub fn broken() int { return no_such_ident }\n", "bind.unresolved", steps=steps)
    if case == "missing":
        return [missing]
    base = Request(main, 42, util, steps=steps)
    edit = util.replace("return acc", "return acc + 1").replace('"abc"', '"abcd"')
    middle = missing if case == "recover" else Request(main, 43, edit, steps=steps)
    return [base, middle, base]


def checksum(body: bytes) -> bytes:
    value = 0xcbf29ce484222325
    for byte in body:
        value = ((value ^ byte) * 0x100000001b3) & 0xffffffffffffffff
    return value.to_bytes(8, "little")


def wrong_ordinal(abc: bytes) -> bytes:
    """Mutate just the first Const operand in the two-literal AVAD v2 fixture."""
    body = bytearray(abc[:-8])
    require(body[:12] == b"AVAD\x02\0\x03\0\x01\0\0\0" and checksum(body) == abc[-8:],
            "wrong profile, missing source sidecar or damaged checksum")
    count, imports, funcs, entry = struct.unpack_from("<4I", body, 16)
    require((count, imports, funcs, entry) == (2, 0, 1, 0), "unexpected control shape")
    # The frozen two string records immediately precede the function signature.
    first = b"\x07\x01\0\0\0a"
    second = b"\x07\x02\0\0\0bc"
    require(body.count(first + second) + body.count(second + first) == 1, "text records")
    start = max(body.find(first + second), body.find(second + first))
    pos = start + len(first) + len(second) + 4
    name_len, = struct.unpack_from("<H", body, pos)
    pos += 2
    require(re.fullmatch(rb"d[0-9]+", body[pos:pos + name_len]) is not None, "function name")
    pos += name_len
    slots, = struct.unpack_from("<I", body, pos)
    pos += 4 + 5 * slots
    block, blocks, instructions, opcode, dst, index = struct.unpack_from("<IIIBII", body, pos)
    require(block == 0 and blocks == 1 and instructions >= 2 and opcode == 1 and dst < slots,
            "expected first instruction to be Const")
    require(index == int(body.startswith(second, start)), 'expected Const "a"')
    struct.pack_into("<I", body, pos + 17, 1 - index)
    return bytes(body) + checksum(body)


def check_report(req: Request, report: bytes, abc: bytes | None) -> None:
    if abc is not None:
        require(req.value is not None, "ABC published on refusal")
        require(abc.startswith(b"AVAD") and 40 <= len(abc) <= 8 * 1024 * 1024
                and checksum(abc[:-8]) == abc[-8:], "invalid or incomplete ABC")
        require(report == f"MIR aac.base-mir/1 {len(abc)}\n".encode(), f"report {report!r}")
        # In these short fixtures every string literal lowers to its own text record.
        # Check the ordered contiguous records, including duplicates and UTF-8 bytes.
        literals = [json.loads(q).encode() for src in req.sources().values()
                    for q in re.findall(rb'"[^"]*"', src)]
        if literals:
            encoded = b"".join(struct.pack("<BI", 7, len(s)) + s for s in reversed(literals))
            require(encoded in abc, "missing or reordered text literal records")
        return
    require(req.error is not None, f"missing ABC, report {report!r}")
    if req.error == "mir.reference":
        expected = f"ERROR mir.reference 0 0..{len(req.main.rstrip().encode())}\n".encode()
        require(report == expected, f"first diagnostic {report!r}")
        return
    if req.error == "mir.type":
        require(report == b"ERROR mir.type 0 0..75\n", f"first diagnostic {report!r}")
        return
    if req.error == "bind.unresolved":
        require(report == b"ERROR bind.unresolved 1 29..42\n", f"first diagnostic {report!r}")
    elif req.error == "resource.semantic" and report == b"ERROR resource.semantic\n":
        return
    else:
        error = re.escape(req.error.encode())
        match = re.fullmatch(rb"ERROR " + error + rb" 0 (\d+)\.\.(\d+)\n", report)
        require(match is not None and 0 <= int(match[1]) <= int(match[2]) <= len(req.main.encode()),
                f"first diagnostic {report!r}")


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def identity(path: Path) -> str:
    require(path.is_absolute() and path.resolve(strict=True) == path and path.is_file()
            and os.access(path, os.X_OK), f"prepared executable required: {path}")
    with path.open("rb") as stream:
        header = stream.read(20)
        require(header[:6] == b"\x7fELF\x02\x01" and header[18:20] == b"\xb7\0",
                f"expected a Linux ARM64 ELF: {path}")
        digest = hashlib.sha256(header)
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
        return digest.hexdigest()


def mn_counters(err: str, label: str) -> dict:
    """Hosted MN must provide the complete resource record exactly once."""
    counts = assert_zero_mn_coll_leaks(err, label)
    for key in ("guest", "live", "bytes", "invalid", "arena_live", "arena_invalid",
                "peak", "arena_peak", "allocs", "frees", "managed_commit_peak"):
        fields = [s for s in err.splitlines() if s.startswith(f"MN-COLL {key}=")]
        require(len(fields) == 1 and key in counts and counts[key] >= 0,
                f"{label} missing, invalid or duplicate {key}")
    require(all(counts[k] == 0 for k in
                ("guest", "live", "bytes", "invalid", "arena_live", "arena_invalid"))
            and counts["allocs"] == counts["frees"], f"{label} incomplete cleanup")
    return counts


def invoke(argv: list[Path | str], cwd: Path, env: dict[str, str], log: Path, deadline: int) -> bytes:
    remaining = deadline - time.monotonic_ns()
    require(remaining > 0, "case deadline exceeded")
    result = subprocess.run(argv, cwd=cwd, env=env, stdin=subprocess.DEVNULL, capture_output=True,
                            timeout=remaining / 1e9)
    log.with_suffix(".stdout").write_bytes(result.stdout)
    log.with_suffix(".stderr").write_bytes(result.stderr)
    require(result.returncode == 0, f"{argv[0]} exited {result.returncode}: {result.stderr[:300]!r}")
    if "AAC1047_HIR" in env:
        mn_counters(result.stderr.decode(), str(log))
    else:
        assert_zero_mn_coll_leaks(result.stderr.decode(), str(log))
    return result.stdout


def run_av(av: Path, path: Path, deadline: int) -> int:
    raw = invoke([av, path, "app.main"], path.parent, {}, path.with_suffix(".av-log"), deadline)
    facts = json.loads(raw)
    require(facts["abc_bytes"] == str(path.stat().st_size), "AV input size mismatch")
    return int(facts["value"])


def run_arm(directory: Path, compiler: Path, av: Path | None, queue: list[Request],
            mutate: bool, deadline: int) -> list[dict]:
    project = directory / "project"
    project.mkdir(parents=True)
    results = []
    for i, req in enumerate(queue):
        out = directory / str(i)
        out.mkdir()
        abc_path, report_path = out / "module.abc", out / "report"
        files = req.sources()
        for name, data in files.items():
            (project / f"{name}.at").write_bytes(data)
        env = dict(A2X_RT_BUDGET=RT_BUDGET, AAC1047_STEPS=str(req.steps), AAC1047_TYPED="1",
                   AAC1047_PROJECT=str(project), AAC1047_INVENTORY="\n".join(files),
                   AAC1047_PACKAGE="app", AAC1047_SYS_TARGET="Linux", AAC1047_HIR=req.mode,
                   AAC1047_OUTPUT=str(report_path), AAC1055_ABC=str(abc_path))
        invoke([compiler], project, env, out / "aac", deadline)
        require({p.name: p.read_bytes() for p in project.iterdir()}
                == {f"{name}.at": data for name, data in files.items()}, "changed project")
        report = report_path.read_bytes()
        abc = abc_path.read_bytes() if abc_path.exists() else None
        check_report(req, report, abc)
        require({p.name for p in out.iterdir()} == {"aac.stdout", "aac.stderr", "report"}
                | ({"module.abc"} if abc is not None else set()), "stale output")
        row = dict(steps=req.steps, mode=req.mode, sources={k: sha(v) for k, v in files.items()},
                   report=report.decode(), abc_sha256=None, av_value=None)
        if abc is not None:
            row.update(abc_sha256=sha(abc), abc_bytes=len(abc))
            if av is not None:
                value = run_av(av, abc_path, deadline)
                require(value == req.value, f"expected {req.value}, got {value}")
                row.update(av_value=value)
                if mutate:
                    bad_path = out / "wrong.abc"
                    bad = wrong_ordinal(abc)
                    bad_path.write_bytes(bad)
                    wrong = run_av(av, bad_path, deadline)
                    require(wrong == 4 and wrong != req.value, f"missed wrong ordinal: {wrong}")
                    row.update(wrong_sha256=sha(bad), wrong_value=wrong)
        results.append(row)
    if len(results) == 3:
        require(results[0] == results[-1] and results[0]["abc_sha256"] != results[1]["abc_sha256"],
                "stale artifact after edit or recovery")
    return results


def run_case(root: Path, original: Path, candidate: Path, case: str, *, av: Path | None = None,
             threshold: int = 32, steps: int | None = None) -> dict:
    started = time.monotonic_ns()
    queue = requests(case, threshold, steps)
    require(case != "wrong-ordinal" or av is not None, "wrong-ordinal requires --av")
    require(root.is_absolute() and SCOPE in root.parents and root.resolve() == root,
            f"use a new absolute directory beneath {SCOPE}")
    tools = {"original": original, "candidate": candidate}
    if av is not None:
        tools["av"] = av
    digests = {label: identity(path) for label, path in tools.items()}
    root.mkdir(parents=True, exist_ok=False)
    arms = [root / "original", root / "candidate"]
    with ThreadPoolExecutor(max_workers=2) as pool:
        runs = [pool.submit(run_arm, arm, tools[arm.name], av, queue,
                            case == "wrong-ordinal", started + LIMIT_NS) for arm in arms]
        left, right = (job.result() for job in runs)
    require(left == right, f"arm mismatch: {left!r} != {right!r}")
    for i, row in enumerate(left):
        pair = [arm / str(i) / "module.abc" for arm in arms]
        if row["abc_sha256"] is None:
            require(not any(p.exists() for p in pair), "refusal published ABC")
        else:
            a, b = (p.read_bytes() for p in pair)
            require(a == b and sha(a) == row["abc_sha256"], "ABC changed, including source sidecar")
    require({label: identity(path) for label, path in tools.items()} == digests, "tool changed")
    elapsed = time.monotonic_ns() - started
    require(elapsed <= LIMIT_NS, f"{case} exceeded 10 s: {elapsed} ns")
    return dict(case=case, threshold=threshold, elapsed_ns=elapsed, rt_budget=RT_BUDGET,
                tools=digests, requests=left, root=str(root))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--list", action="store_true")
    parser.add_argument("--root", type=Path)
    parser.add_argument("--original", type=Path)
    parser.add_argument("--candidate", type=Path)
    parser.add_argument("--av", type=Path)
    parser.add_argument("--case", choices=CASES)
    parser.add_argument("--threshold", type=int, default=32)
    parser.add_argument("--steps", type=int)
    args = vars(parser.parse_args())
    if args.pop("list"):
        print("\n".join(CASES))
        return
    if any(args[key] is None for key in ("root", "original", "candidate", "case")):
        parser.error("--root, --original, --candidate and --case are required")
    print(json.dumps(run_case(**args), sort_keys=True, ensure_ascii=False))


if __name__ == "__main__":
    started_ns = time.monotonic_ns()
    try:
        main()
    finally:
        print(f"elapsed={(time.monotonic_ns() - started_ns) / 1e9:.9f}s", file=sys.stderr)
