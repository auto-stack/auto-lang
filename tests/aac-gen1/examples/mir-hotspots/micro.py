"""Fixed GDB call counts against explicitly prepared controls."""
import json

from counters import count, symbol_table, unique
from cycle import Sample, require, sha


def prepare(suite):
    sample = Sample(suite, "debug", "micro-build")
    rows = json.loads(sample.call("build", [suite.launcher, "--micro"]))
    for row in rows:
        exe = sample.dir / row["case"] / "program.elf"
        row["sha256"] = sha(exe)
    sample.row["controls"] = rows
    sample.finish()
    (suite.root / "micro.json").write_text(json.dumps(rows))


def measure(suite):
    sample = Sample(suite, "debug", "micro")
    rows = json.loads((suite.root / "micro.json").read_text())
    require([r["case"] for r in rows] == ["empty", "ascii", "han", "astral",
            "end", "write", "projection"], "missing control")
    for row in rows:
        case = row["case"]
        exe = suite.root / "control-0-debug-micro-build" / case / "program.elf"
        require(sha(exe) == row["sha256"], "wrong control executable")
        symbols = symbol_table(exe)
        scalar = unique(symbols, "ac_rt_text_scalars")[0]
        pid, hits = count(sample, exe, {}, [scalar], case, row["expected"])
        require(hits[scalar] == 2 and sha(exe) == row["sha256"], "incorrect control count")
        ops = [inst["op"].split()[0] for inst in row["mir"]["instructions"]]
        require(ops.count("StrLen") == 2, f"{case} length count")
        if case in ("end", "write", "projection"):
            require(ops.count("BorrowEnd") >= 2 and not row["mir"]["block_same_view"],
                    "borrow lifetime conflated")
            if case == "projection":
                require(ops.count("ListRemove") == ops.count("ListInsert") == 2,
                        "missing extraction or restoration")
        else:
            require(ops.count("StrLenBytes") == 1 and row["mir"]["adjacent_same_view"] == row["mir"]["block_same_view"] == 1,
                    "expected two adjacent reads, one byte operation")
        row.update(pid=pid, counts=hits)
        print(case, pid, row["expected"], ops, hits, flush=True)
    sample.row["controls"] = rows
    sample.finish()


def units(suite):
    sample = Sample(suite, "debug", "mir")
    sample.bind(suite.dest)
    captured = [json.loads(s) for s in (suite.root / "rows.jsonl").read_text().splitlines()]
    sampled, = (r["profile"] for r in captured if r["scene"] == "sample")
    witness, = (r["profile"] for r in captured if r["scene"] == "witness")
    auto = {f["symbol"]: f for f in suite.trace["functions"]}
    by_name = {f["name"]: f for f in suite.trace["functions"]}
    suffix, = (name for name in by_name if name.endswith("_instances_types_use_matches_suffix"))
    top = sorted((s for s in sampled["nearest_auto"] if s in auto),
                 key=sampled["nearest_auto"].get, reverse=True)[:5]
    stack = [s for row in witness["witness"].values() for s in row if s in auto]
    names = sorted({suffix, *(auto[s]["name"] for s in [*top, *stack])})
    census = json.loads(sample.call("census", [suite.launcher, "--census", suite.dest]))
    require(census["ordered_mir_sha256"] == suite.trace["ordered_mir_sha256"], "wrong census")
    for item, entry in zip(census["functions"], suite.trace["functions"], strict=True):
        require(all(item[k] == entry[k] for k in ("index", "name", "symbol", "mir_blake3"))
                and item["estimated_bytes"] == entry["mir_estimate_bytes"], "wrong emitted unit")
    sample.row["census"] = census
    result = json.loads(sample.call("units", [suite.launcher, "--units", suite.dest, *names]))
    require([row["name"] for row in result] == names, "incomplete MIR")
    for row in result:
        entry = by_name[row["name"]]
        require(row["symbol"] == entry["symbol"] and row["estimated_bytes"] == entry["mir_estimate_bytes"]
                and row["index"] == entry["index"] and row["mir_blake3"] == entry["mir_blake3"],
                "wrong lowered unit")
        item = census["functions"][row["index"]]
        require(all(row[k] == v for k, v in item.items()), "census mismatch")
        row["object"] = entry
        print(row["name"], row["slots"], row["temp_slots"], row["adjacent_same_view"])
    sample.row["units"] = result
    sample.finish()
