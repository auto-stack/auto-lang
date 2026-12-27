"""Reconcile one PLAN-1481 serial Spark sidecar with its producer and receipt."""

from collections import Counter
from graphlib import TopologicalSorter
import json
from pathlib import Path
import re
import sys


def _require(ok, field):
    if not ok:
        raise ValueError(f"invalid native observation: {field}")


def _positive(n):
    return type(n) is int and n > 0


def _digest(s):
    return re.fullmatch("[0-9a-f]{64}", s)


def check_native(trace: dict, run_id: str, pid: int, direct: dict) -> None:
    try:
        _require(trace["schema"] == "gen1-native-trace/1" and trace["success"] is True
                 and _positive(trace["pid"]) and trace["pid"] == pid
                 and run_id and trace["run_id"] == run_id, "producer")
        isa, ready = trace["isa"], direct["stage_trace"]
        _require(direct["compile_path"] == "direct-ac" and direct["codegen_backend"] == "cranelift"
                 and ready["last_stage"] == "ready" and direct["arm"] == "closures-platform-linux"
                 and direct["target"] == isa["triple"] == "aarch64-unknown-linux-gnu"
                 and _digest(direct["elf_blake3"]) and direct["elf_blake3"] == direct["link_arm_digest"]
                 and _positive(direct["elf_bytes"]), "direct AC")
        _require(isa["opt_level"] in ("none", "speed", "speed_and_size")
                 and isa["regalloc_algorithm"] in ("backtracking", "single_pass")
                 and type(isa["is_pic"]) is bool and isinstance(isa["features"], list)
                 and isa["features"] and all("=" in f for f in isa["features"]), "ISA")
        for key in ("opt_level", "regalloc_algorithm", "is_pic", "enable_verifier"):
            values = [line.split(" = ", 1)[1] for line in isa["flags"].splitlines()
                      if line.startswith(key + " = ")]
            _require(values == [json.dumps(True if key == "enable_verifier" else isa[key])], key)
        _stages(trace["stages"], direct["stages_ms"], ready, trace["counts"], isa["opt_level"])
        _counts(trace, direct["units"], ready)
    except (KeyError, IndexError, TypeError, AttributeError) as exc:
        raise ValueError(f"malformed native observation: {exc}") from exc


def _stages(stages, ms, ready, counts, opt_level):
    # Only direct children count towards each parent's total. A pass such as
    # env_scan may charge multiple parents on different calls.
    children = Counter()
    for name, s in stages.items():
        edges = s["parents_ns"]
        _require(_positive(s["calls"]) and _positive(s["total_ns"])
                 and type(s["self_ns"]) is int and s["self_ns"] >= 0, name)
        _require(set(edges) <= stages.keys() and all(map(_positive, edges.values()))
                 and (not edges if name == "native" else sum(edges.values()) == s["total_ns"]), name)
        children.update(edges)
    for name in TopologicalSorter({k: s["parents_ns"] for k, s in stages.items()}).static_order():
        s = stages[name]
        _require(s["self_ns"] + children[name] == s["total_ns"], name)

    outer = "lowering authorize units_admit emit link"
    # DirectAcTrace uses a nested stopwatch, truncated to milliseconds.
    for name in outer.split():
        delta = stages[name]["total_ns"] - ms[name] * 1_000_000
        _require(ready[name + "_ms"] == ms[name] and 0 <= delta < 2_000_000, name)
    _require(stages["native"]["total_ns"] // 1_000_000 <= ms["lower_emit_link"], "lower_emit_link")

    def expect(names, parents, calls=None):
        for name in names.split():
            _require(set(stages[name]["parents_ns"]) == set(parents.split())
                     and (calls is None or calls == stages[name]["calls"]), name)

    n, defs = counts["units"], counts["function_defs"]
    expect("native", "", 1)
    expect(outer, "native", 1)
    expect("enumerate_defs interfaces", "units_admit", 1)
    expect("unit_lower", "units_admit", defs)
    expect("def_scan def_lookup", "unit_lower", defs)
    expect("env_scan", "unit_lower lowering")
    expect("prune", "units_admit", 2)
    expect("prune_clone", "prune", counts["prune_kept"])
    expect("layout", "units_admit interfaces emit", 3 * n)
    expect("verify_mir", "layout", 3 * n)
    expect("isa object_module context function_builder_context function_builder clif "
           "define_function finish object_emit", "emit", n)
    expect("compile", "define_function", n)
    # Cranelift 0.126.2 Context::optimize calls egraph_pass for both
    # optimizing levels. Its final verify_if is nested under that pass.
    graph = "Egraph based optimizations"
    if opt_level == "none":
        _require(graph not in stages and "Loop analysis" not in stages, "unexpected optimization")
        expect("verifier", "compile", 4 * n)
    else:
        for name, parents, calls in [(graph, {"compile"}, n), ("Loop analysis", {graph}, n),
                                     ("verifier", {"compile", graph}, 5 * n)]:
            _require(set(stages[name]["parents_ns"]) == parents and stages[name]["calls"] == calls,
                     name)
    expect("vcode_lower regalloc vcode_emit", "compile", n)
    expect("vcode_emit_finish", "vcode_emit", n)
    expect("wrapper support platform_shim", "emit", 1)
    expect("object_admit object_write", "link", counts["link_inputs"])
    expect("linker_version runtime_admit runtime_write linker_execute elf_audit link_publish", "link", 1)


def _counts(trace, units, ready):
    c, rows = trace["counts"], trace["functions"]
    _require(c["isa_mismatches"] == 0 and all(_positive(v) for k, v in c.items()
                                             if k != "isa_mismatches"), "counters")
    _require(c["units"] == units == ready["unit_count"] == len(rows) == c["isa_reads"], "units")
    _require(c["objects"] == units + 2 and c["objects"] + 1 == c["link_inputs"]
             == c["object_writes"] == c["inflight_objects"], "objects")
    _require(c["function_object_bytes"] < c["object_bytes"] and c["runtime_bytes"]
             and c["object_bytes"] + c["wrapper_bytes"] == c["link_input_bytes"]
             == c["object_write_bytes"] == c["inflight_object_bytes"], "link bytes")
    defs = c["function_defs"]
    _require(units <= defs == c["module_functions"] and c["module_estimate_bytes"]
             and c["module_host_imports"] == len(ready["host_imports"])
             and defs <= c["lookup_defs_visited"] <= c["kind_defs_visited"] == defs * c["definitions"]
             and c["env_exprs_visited"] and c["env_bodies_visited"], "lowering")
    _require(c["prune_inputs"] == c["inflight_units"] == defs + units and c["prune_lookups"]
             and c["prune_kept"] == 2 * units and c["inflight_unit_estimate_bytes"]
             >= c["prune_clone_estimate_bytes"] == 2 * sum(f["mir_estimate_bytes"] for f in rows), "prune")
    _require(_digest(trace["radix_digit_mir"]) and c["radix_digit_units"] == 1
             == sum(f["name"].endswith("_radix_digit") for f in rows), "radix_digit")
    _require(len({f["symbol"] for f in rows}) == units, "duplicate symbol")
    for i, f in enumerate(rows):
        _require(f["index"] == i and f["symbol"].endswith("." + f["name"]) and _digest(f["object_blake3"])
                 and f["object_bytes"] > f["code_bytes"] and f["compile_ns"] <= f["define_function_ns"]
                 and all(_positive(v) for k, v in f.items() if k.endswith(("_ns", "_bytes"))), f"unit {i}")
    for name in ("clif", "compile", "define_function"):
        _require(sum(f[name + "_ns"] for f in rows) == trace["stages"][name]["total_ns"], name)
    _require(sum(f["object_bytes"] for f in rows) == c["function_object_bytes"]
             and sum(f["code_bytes"] for f in rows) == c["machine_code_bytes"], "function bytes")


if __name__ == "__main__":
    trace, receipt = (json.loads(Path(p).read_text()) for p in sys.argv[1:])
    args = trace["run_id"], trace["pid"], receipt["generation_details"]["direct_ac"]
    check_native(trace, *args)
    trace["stages"]["verifier"]["calls"] -= 1
    try:
        check_native(trace, *args)
    except ValueError as exc:
        _require("verifier" in str(exc), "wrong verification rejection")
    else:
        raise AssertionError("accepted missing verifier call")
    trace["stages"]["verifier"]["calls"] += 1
    del trace["stages"]["regalloc"]
    try:
        check_native(trace, *args)
    except ValueError as exc:
        print(f"native accounting OK, missing stage rejected ({exc})")
    else:
        raise AssertionError("accepted missing regalloc")
