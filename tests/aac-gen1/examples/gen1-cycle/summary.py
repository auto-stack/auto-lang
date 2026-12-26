"""Read one or more PLAN-1481 rows.jsonl logs. Never write to an evidence root.

The scheduling unit is (mode, scene, group, round). A/B are repetitions of
the same baseline, not distinct optimizations. The cold row is a view of the
first command of batch. Neither it nor any nested interval is additive.
"""

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
from statistics import median
import sys

from meter import validate

ROUNDS = dict(cold=3, hit=3, batch=3, warm_batch=3, pure=3,
              edit_success=5, edit_refusal=5, undo_success=5, undo_refusal=5, project=5)
MODES = ("debug", "release")
GROUPS = ("A", "B")
CASES = ("14", "257", "43", "17", "42", "missing_name")
PROJECTS = {
    "events": ("cold", "reopen", "body", "signature", "undo", "conflict", "abc_recovery", "counter"),
    "native": ("cold", "reopen", "body", "signature", "undo", "elf_recovery", "project_entry",
               "numeric_calls_10000", "collection_ownership", "collection_error_cleanup", "text_collection_128"),
}
RESOURCE = ("tree_peak_kib", "kernel_maxrss_kib", "user_ns", "sys_ns", "io_in_blocks", "io_out_blocks")


def require(ok, why):
    if not ok:
        raise ValueError(why)


def count(n, key, *, positive=False):
    require(type(n) is int and n >= int(positive), f"bad {key}: {n!r}")
    return n


def stats(values):
    xs = sorted(values)
    n = len(xs)
    require(n, "empty distribution")
    return [n, median(xs), xs[n - n // 10 - 1], xs[0], xs[-1]]


def baseline_noise(left, right):
    """Matched rounds only. Report raw changes and within-group spread."""
    pairs = sorted(left.keys() & right.keys())
    if not pairs:
        return None
    a, b = ([side[i] for i in pairs] for side in (left, right))
    x, y = stats(a), stats(b)
    delta = stats([n - m for m, n in zip(a, b)])
    result = dict(A=x, B=y, paired_B_minus_A=delta)
    if min(x[1], y[1]) > 0:
        spread = [median(abs(v - p) for v in xs) / p for xs, p in ((a, x[1]), (b, y[1]))]
        result.update(p50_delta_pct=round(100 * (y[1] - x[1]) / x[1], 4),
                      p90_delta_pct=round(100 * (y[2] - x[2]) / x[2], 4),
                      mad_pct=[round(s * 100, 4) for s in spread])
    return result


def observation(row, obs):
    kind, case = obs["kind"], obs["case"]
    require(obs["mode"] == row["mode"] and kind in ("worker", "compile") and case in CASES,
            "unknown observation")
    refused = case == "missing_name"
    if refused:
        require(obs["outcome"] == "refused" and obs["report"] == "ERROR bind.unresolved 0 23..35"
                and obs["abc_blake3"] is None, "wrong rejection or ABC present")
    else:
        require(obs["outcome"] == "exit" and obs["value"] == int(case)
                and len(obs["abc_blake3"]) == 64, f"wrong answer or missing ABC for {case}")
    trace = obs["trace"]
    require(type(trace) is bool and (not trace or kind == "worker"), "bad trace flag")
    keys = {"setup", "parent"}
    skipped = set()
    if kind == "compile":
        keys.update(("compile", "av"))
        if refused:
            skipped.add("av")
    elif trace:
        keys.update(("admission", "compile", "bridge", "link", "run", "worker_io", "residual"))
        if refused:
            skipped.update(("bridge", "link", "run"))
    else:
        keys.add("worker")
    stages = obs["stages_ns"]
    require(stages.keys() == keys and {k for k in keys if stages[k] is None} == skipped,
            "missing or unexpected stages")
    numbers = {k + "_ns": count(stages[k], k) for k in keys - skipped}
    elapsed = count(obs["elapsed_ns"], "elapsed", positive=True)
    require(sum(numbers.values()) == elapsed, "observation stages do not reconcile")
    numbers["elapsed_ns"] = elapsed
    for key, n in obs["bytes"].items():
        if n is not None:
            numbers[key + "_bytes"] = count(n, key, positive=True)
    return numbers


def project_samples(row, lane):
    name = lane["lane"]
    require(lane["schema"] == "gen1-project-cycle/1" and lane["project_cache"] is None
            and lane["mode"] == (row["mode"] if name == "events" else None), "bad project identity")
    samples = lane["samples"]
    require(tuple(s["scenario"] for s in samples) == PROJECTS[name], "project sample coverage")
    for s in samples:
        scene = s["scenario"]
        m = {k: count(n, k) for k, n in s.items()
             if n is not None and (k.endswith(("_ns", "_bytes")) or k == "object_count")}
        compile_ns = m["compile_ns"]
        if name == "events":
            require(0 < compile_ns <= m["project_io_compile_ns"], "project compile not nested")
            compile_ns = m["project_io_compile_ns"]
            if scene == "conflict":
                require(s["diagnostic"] == "-10|use-path 85..99 2 23..37" and s["run_ns"] is None
                        and s["abc_bytes"] is None, "project refusal")
            else:
                cells = [[7, 7], [12, 5]] if scene == "counter" else [[{"body": 50, "signature": 51}.get(scene, 49)]]
                require(s["cells"] == cells and m["abc_bytes"] and m["av_admit_link_ns"], "event result")
        else:
            require(s["exit_code"] == {"body": 43, "signature": 44}.get(scene, 42)
                    and m["elf_bytes"] and m["object_count"], "ELF result")
            if s["collections"] is not None:
                counters = s["collections"]["resources"]
                for key in ("allocs", "frees", "peak", "arena_peak"):
                    m[key] = count(counters[key], key)
        if scene != "conflict":
            require(compile_ns > 0 and m["run_ns"] > 0, "empty project timing")
        accounted = compile_ns + sum(m.get(k, 0) for k in (
            "av_admit_link_ns", "run_ns", "bad_abc_reject_restore_ns", "bad_elf_reject_restore_ns"))
        m["parent_ns"] = count(m["wall_ns"] - accounted, "project residual")
        yield scene, m


def measurements(row):
    """Yield separate distributions. None of the distributions is added to its parent."""
    mode, scene = row["mode"], row["scene"]
    prefix = f"{mode}/{scene}"
    main = {k: count(row[k], k, positive=k in ("wall_ns", "tree_peak_kib", "kernel_maxrss_kib"))
            for k in (*RESOURCE, "wall_ns", "residual_ns")}
    main["cpu_ns"] = main["user_ns"] + main["sys_ns"]
    steps = row["steps"]
    require(steps and len({s["name"] for s in steps}) == len(steps), "empty or duplicate steps")
    for k in RESOURCE:
        combine = max if k.endswith("_kib") else sum
        require(combine(count(s[k], k) for s in steps) == main[k], f"wrong process total: {k}")
    if scene in ("batch", "warm_batch"):
        expected = (["prepare"] if scene == "batch" else []) + ["worker-" + c for c in CASES] + ["events"]
    elif scene == "project":
        expected = ["events", "native"]
    elif scene == "pure":
        expected = ["compile-" + c for c in CASES]
    elif scene.startswith(("edit_", "undo_")):
        expected = ["cargo-preparer", "cargo-worker", "strip-worker", "identity", "prepare",
                    "worker-43" if scene.endswith("success") else "worker-missing_name"]
    else:
        expected = ["prepare"]
    require([s["name"] for s in steps] == expected, "wrong step coverage")
    for step in steps:
        validate(step)
        require(step["name"] and step["rc"] == 0 and not step.get("cancelled")
                and not step.get("live_pids") and step.get("complete", True), "incomplete command")
        for key in ("wall_ns", "tree_peak_kib"):
            count(step[key], key, positive=True)
        yield "steps", f"{prefix}/{step['name']}", {
            key: step[key] for key in ("wall_ns", "tree_peak_kib", "max_gap_ns", "samples", "missed")
            if key in step}
    require(sum(s["wall_ns"] for s in steps) + main["residual_ns"] == main["wall_ns"],
            "step sum differs from parent")
    if row["five_ns"] is not None:
        main["five_ns"] = count(row["five_ns"], "five_ns", positive=True)
        require(main["five_ns"] <= main["wall_ns"], "five-case batch exceeds parent")
    if scene in ("batch", "warm_batch"):
        require("five_ns" in main, "missing five-case time")
    yield "scenes", prefix, main

    receipt = row["receipt"]
    require((receipt is None) == (scene in ("warm_batch", "pure", "project")), "receipt coverage")
    identities = set()
    if receipt is not None:
        hit = scene in ("hit", "undo_success", "undo_refusal")
        require(receipt["cache_hit"] is hit and receipt["mode"] == mode, "wrong mode or cache state")
        require(receipt["forced_cold"] is (scene in ("cold", "batch")), "wrong cold policy")
        identities.add((receipt["fingerprint"], receipt["compiler_digest"]))
        timing = receipt["timings"]
        expected = ("identity_ms", "tool_validation_ms", "lock_wait_ms", "cache_lookup_ms",
                    "gen0_check_ms", "a2r_emit_ms", "rustc_link_ms", "publish_ms", "total_ms")
        require(set(expected) <= timing.keys(), "missing receipt stage")
        prep = {k: count(timing[k], k) for k in expected}
        residual = prep["total_ms"] - sum(n for k, n in prep.items() if k != "total_ms")
        require(-len(expected) <= residual == row["receipt_residual_ms"], "receipt residual")
        prep.update(residual_ms=residual, text_bytes=count(row["elf"]["text"], "text", positive=True),
                    stripped_bytes=count(row["elf"]["stripped"], "stripped", positive=True),
                    cache_bytes=count(row["cache"]["bytes"], "cache"),
                    cache_allocated=count(row["cache"]["allocated"], "allocated"))
        prep["compiler_bytes"] = count(receipt["compiler_bytes"], "compiler_bytes", positive=True)
        require(prep["compiler_bytes"] == row["elf"]["bytes"], "compiler size mismatch")
        prep["skipped_stages"] = len(receipt["skipped_stages"])
        if hit:
            require(prep["skipped_stages"] > 0 and not any(prep[k] for k in
                    ("gen0_check_ms", "a2r_emit_ms", "rustc_link_ms")), "unexpected work on hit")
        elif mode == "debug":
            direct = receipt["generation_details"]["direct_ac"]
            prep.update({"direct_" + k + "_ms": count(v, k) for k, v in direct["stages_ms"].items()})
            prep["units"] = count(direct["units"], "units", positive=True)
        yield "preparation", prefix, prep

    obs = row["observations"]
    if scene in ("pure", "batch", "warm_batch"):
        cases = CASES
    elif scene.startswith(("edit_", "undo_")):
        cases = ("43" if scene.endswith("success") else "missing_name",)
    else:
        cases = ()
    kind = "compile" if scene == "pure" else "worker"
    require(tuple((o["kind"], o["case"]) for o in obs) == tuple((kind, c) for c in cases),
            "wrong observation order, kind or count")
    for o in obs:
        identities.add((o["fingerprint"], o["compiler_blake3"]))
        metrics = observation(row, o)
        trace = "trace" if o["trace"] else "plain"
        yield "observations", f"{prefix}/{kind}/{trace}/{o['case']}", metrics

    projects = row["projects"]
    lanes = {"project": ["events", "native"], "batch": ["events"], "warm_batch": ["events"]}
    require(sorted(p["lane"] for p in projects) == lanes.get(scene, []), "project lane coverage")
    for p in projects:
        if p["lane"] == "events":
            identities.add((p["compile_fingerprint"], p["gen1_blake3"]))
        for scenario, values in project_samples(row, p):
            yield "projects", f"{prefix}/{p['lane']}/{scenario}", values
    require(len(identities) == 1 and all(len(s) == 64 for pair in identities for s in pair),
            "missing or inconsistent producer identity")


def summarize(rows, partial=False):
    ids, commits, selected = set(), set(), {}
    abc, fingerprints, counts = {}, defaultdict(set), Counter()
    controls = Counter()
    metrics = defaultdict(lambda: defaultdict(lambda: defaultdict(list)))
    comparisons = defaultdict(lambda: defaultdict(lambda: {"A": {}, "B": {}}))
    cache = defaultdict(Counter)
    for row in rows:
        ident = row["id"]
        require(ident and ident not in ids, f"duplicate or empty id: {ident}")
        ids.add(ident)
        mode, scene, group = row["mode"], row["scene"], row["group"]
        commits.add(row["commit"])
        if group == "control":
            controls[f"{mode}/{scene}"] += 1
            continue
        require(mode in MODES and group in GROUPS and scene in ROUNDS, f"{ident}: unknown cohort")
        r = count(row["round"], "round", positive=True)
        key = (mode, scene, group, r)
        require(key not in selected and r <= ROUNDS[scene], f"{ident}: repeated or excess {key}")
        selected[key] = row
        try:
            for section, name, numbers in measurements(row):
                for field, n in numbers.items():
                    metrics[section][name][field].append(n)
                    if section == "scenes" and field in ("wall_ns", "tree_peak_kib", "five_ns"):
                        comparisons[name][field][group][r] = n
        except (KeyError, ValueError, TypeError, AttributeError) as exc:
            raise ValueError(f"{ident}: {exc}") from exc
        if row["receipt"] is not None:
            fingerprints["edited" if scene.startswith("edit_") else "original"].add(row["receipt"]["fingerprint"])
            summary = cache[f"{mode}/{scene}"]
            summary["requests"] += 1
            summary["forced"] += int(row["receipt"]["forced_cold"])
            summary["eligible"] += int(not row["receipt"]["forced_cold"])
            summary["hits"] += int(row["receipt"]["cache_hit"])

        for obs in row["observations"]:
            case, digest = obs["case"], obs["abc_blake3"]
            if case.isdigit():
                require(abc.setdefault(case, digest) == digest, "cross-producer ABC mismatch")
                counts[case, obs["kind"]] += 1
    if not partial:
        require(all(counts[c, k] for c in CASES[:-1] for k in ("worker", "compile")),
                "incomplete AV comparison")
        require(len(fingerprints["original"]) == len(fingerprints["edited"]) == 1 and
                fingerprints["original"] != fingerprints["edited"], "wrong edit fingerprints")
    require(len(commits) == 1 and all(commits), "expected measurements from one commit")
    expected = {(m, s, g, r) for m in MODES for s, n in ROUNDS.items()
                for g in GROUPS for r in range(1, n + 1)}
    missing = expected - selected.keys()
    require(partial or not missing, f"missing {len(missing)} rows, first: {sorted(missing)[:3]}")
    nested = 0
    for (m, s, g, r), row in selected.items():
        if s != "cold":
            continue
        parent = selected.get((m, "batch", g, r))
        if parent:
            require(row["parent_id"] == parent["id"] and row["receipt"] == parent["receipt"]
                    and len(row["steps"]) == 1 and row["steps"][0] == parent["steps"][0],
                    f"{row['id']}: cold must be the first batch command")
            nested += 1

    result = dict(schema="gen1-cycle-summary/1", commit=commits.pop(), partial=partial,
                  stats_order=["n", "p50", "p90", "min", "max"],
                  counts=dict(input=len(ids), excluded_control=sum(controls.values()),
                              selected=len(selected), expected=len(expected), missing=len(missing),
                              nested_cold=nested, independent_parents=len(selected) - nested),
                  controls=controls, cache=cache,
                  notes=["P90 is rank n-floor(n/10). Noise uses paired rounds, B minus A and median absolute deviations.",
                         "cold is nested in batch. five_ns, steps, preparation and cases are views, not additional work.",
                         "Cache denominators are per scene. Do not add nested cold to batch."])
    for section, names in metrics.items():
        result[section] = {name: {field: stats(ns) for field, ns in fields.items()}
                           for name, fields in names.items()}
    result["noise"] = {name: {key: baseline_noise(sides["A"], sides["B"])
                              for key, sides in fields.items()} for name, fields in comparisons.items()}
    return result


def read_rows(roots):
    for root in roots:
        manifest = json.loads((root / "manifest.json").read_text())
        path = root / "rows.jsonl"
        with path.open(encoding="utf-8") as source:
            for line_no, line in enumerate(source, 1):
                try:
                    row = json.loads(line)
                except json.JSONDecodeError as exc:
                    raise ValueError(f"{path}:{line_no}: {exc}") from exc
                require(isinstance(row, dict), f"{path}:{line_no}: expected an object")
                require(row["commit"] == manifest["commit"] and row["id"].startswith(manifest["tag"] + "-"),
                        "wrong campaign identity")
                for o in row["observations"]:
                    if row["group"] != "control":
                        require((o["fingerprint"] != manifest["compile_fingerprint"]) ==
                                row["scene"].startswith("edit_"), "stale observer")
                yield row
            require(source.tell(), f"{path}: empty log")


def self_test():
    """Fast synthetic invariants only; no preparation, subprocess or file output."""
    require(stats(range(1, 11)) == [10, 5.5, 9, 1, 10], "P90")
    require(stats([9, 4, 3]) == [3, 4, 9, 3, 9], "small cohort P90")
    noise = baseline_noise({1: 42, 2: 51}, {2: 50, 1: 44})
    require(noise["paired_B_minus_A"] == [2, .5, 2, -1, 2], "pairing")
    row = dict(id="r", mode="debug", commit="test", scene="hit", group="A", round=1,
               wall_ns=100, tree_peak_kib=42, kernel_maxrss_kib=45, user_ns=8, sys_ns=5,
               io_in_blocks=0, io_out_blocks=3, residual_ns=1, observations=[], projects=[],
               five_ns=None, receipt_residual_ms=0, elf=dict(text=1, stripped=2, bytes=2),
               cache=dict(bytes=2, allocated=3),
               steps=[dict(name="prepare", rc=0, wall_ns=99, tree_peak_kib=42, kernel_maxrss_kib=45,
                           pid=9, reaped_pid=9, complete=True, live_pids=[], cancelled=False, samples=2,
                           interval_ms=10, startup_interval_ms=1, missed=0, processes=1, max_processes=1,
                           max_gap_ns=52,
                           user_ns=8, sys_ns=5, io_in_blocks=0, io_out_blocks=3)],
               receipt=dict(mode="debug", cache_hit=True, forced_cold=False, fingerprint="f"*64,
                            compiler_digest="a"*64, compiler_bytes=2, skipped_stages=["stage"],
                            timings=dict(identity_ms=0, tool_validation_ms=0, lock_wait_ms=0,
                                         cache_lookup_ms=0, gen0_check_ms=0, a2r_emit_ms=0,
                                         rustc_link_ms=0, publish_ms=0, total_ms=0)))
    sample = summarize([row, dict(row, id="excluded", group="control")], partial=True)
    require(sample["counts"]["selected"] == 1 and sample["counts"]["expected"] == 160,
            "control exclusion and denominator")
    for rows, partial in (([row], False), ([row, row], True), ([row, dict(row, id="other")], True),
                          ([dict(row, residual_ns=2)], True), ([dict(row, tree_peak_kib=0)], True)):
        try:
            summarize(rows, partial)
        except ValueError:
            continue
        raise AssertionError("invalid cohort was accepted")
    return {"self_test": "ok"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--partial", action="store_true", help="allow missing rounds for a pilot")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("roots", nargs="*", type=Path)
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    if not args.roots:
        parser.error("supply at least one measurement root")
    if not args.partial:
        reference = None
        for root in args.roots:
            manifest = json.loads((root / "manifest.json").read_text())
            require((root / "complete").read_text().strip() == manifest["commit"]
                    and not (root / "failures.jsonl").exists(), "unfinished or failed run")
            for key in ("tag", "phase"):
                manifest.pop(key)
            manifest["files_sha256"] = {Path(p).name: h for p, h in manifest["files_sha256"].items()}
            require(reference is None or manifest == reference, "different measurement inputs")
            reference = manifest
    return summarize(read_rows(args.roots), args.partial)


if __name__ == "__main__":
    try:
        print(json.dumps(main(), sort_keys=True, separators=(",", ":"), allow_nan=False))
    except (KeyError, ValueError, TypeError, OSError, AttributeError) as exc:
        print(json.dumps({"error": str(exc)}), file=sys.stderr)
        sys.exit(1)
