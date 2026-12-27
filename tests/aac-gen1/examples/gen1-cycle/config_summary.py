"""Re-read complete gen1-cycle config trials. Never rank a partial comparison."""
import argparse
import json
import math
import re
import sys
from collections import defaultdict
from pathlib import Path

from cycle import sha
from unit_checks import _ordered_mir, _live, _ranges
from configs import ARMS, CASES, CHECKS, events, identity, inputs, invariant, tools, verify
from meter import validate
from summary import RESOURCE, measurements, observation, project_samples, require, stats

PHASES = {"batches": (6, ("four", "hit", "warm_batch", "pure")),
          "edits": (10, ("seed", "project", "initial_success", "edit_success", "undo_success",
                         "initial_refusal", "edit_refusal", "undo_refusal"))}


def read(path):
    return json.loads(path.read_text())


def check_prepared(path, row):
    r = row["receipt"]
    report = read(path / "prepare.stdout")
    require(report == dict(pin=row["pin"], hit=r["cache_hit"], key=r["key"],
                           fingerprint=r["fingerprint"]), "preparer output differs")
    require(re.fullmatch(r"[0-9a-f]{64}:exp1-[0-9a-f]{64}(?::[0-9a-f]{64}){4}", row["pin"])
            and row["pin"].split(":")[1:3] == [r["key"], r["compiler_digest"]], "invalid pin")
    require(r == read(path / "debug" / "preparation.receipt.json"), "receipt differs from disk")


def bind_controls(root, proof):
    # The site-specific readback contains ISA identity. Compare it to its own
    # producer. Only the ordered MIR and semantic observations cross arms.
    require(read(root / "manifest.json")["phase"] in ("all", "controls"), "missing control phase")
    seen = set()
    with (root / "rows.jsonl").open() as stream:
        for line in stream:
            row = json.loads(line)
            if row["scene"] not in ("detail", "changed"):
                continue
            arm = row["arm"]
            version = "base" if row["scene"] == "detail" else "edit"
            require(arm in ARMS and (arm, version) not in seen, "unknown or duplicate control")
            seen.add((arm, version))
            path = root / f'control-{arm}-0-debug-{row["scene"]}'
            check_prepared(path, row)
            r = row["receipt"]
            ref = proof["arms"][arm][version]
            direct = r["generation_details"]["direct_ac"]
            require(row["commit"] == proof["inputs"]["commit"]
                    and identity(r) == ref["identity"] and invariant(r) == ref["invariant"]
                    and not r["cache_hit"] and r["forced_cold"]
                    and row["units"] == ref["units"] and tools(row["tools_sha256"]) == ref["tools"]
                    and events(row["projects"][0]) == ref["events"], "changed control")
            if version == "base":
                require(row["elf"]["stripped"] == proof["arms"][arm]["stripped"], "wrong S trigger")
            ref["reads"] = verify(r, *ARMS[arm], ref["identity"]["fingerprint"])
            trace = read(path / "native.json")
            require(_ordered_mir(trace, direct) == ref["units"]["mir"]
                    == proof["arms"]["A"][version]["units"]["mir"], "MIR/ISA join differs")
            # Pre-M8 controls have no relocation graph and require every unit.
            u = ref["units"]
            if "linked_units" in u or "link_graph" in trace or "link_graph_error" in trace:
                live, removed = _live(trace)
                require(len(live) == u["linked_units"] and removed == u["gc_symbols"]
                        and sum(f["code_bytes"] for f in live) == u["linked_code_bytes"]
                        and sum(f["code_bytes"] for f in trace["functions"]) == u["code_bytes"],
                        "link graph accounting differs")
            else:
                live = trace["functions"]
            _ranges(path / "debug" / "aac1053-compile.exe", live)
            snapshots = path / "semantic.json"
            data = read(snapshots)
            require(sha(snapshots) == row["semantic_sha256"]
                    and tuple(o["case"] for o in data) == CHECKS
                    and row["diff"] == {"cases": len(CHECKS), "controls": [
                        "positions", "abc", "executed", "exit_channel"]}, "incomplete controls")
            ref["abc"] = {o["case"]: o["abc_blake3"] for o in data}
    require(seen == {(a, v) for a in proof["arms"] for v in ("base", "edit")},
            "missing configuration control")
    for arm in proof["arms"].values():
        for version in ("base", "edit"):
            ref = proof["arms"]["A"][version]
            require(all(arm[version][key] == ref[key] for key in ("tools", "abc", "invariant", "events"))
                    and arm[version]["reads"]["symbols"] == ref["reads"]["symbols"],
                    "different control inputs or semantics")


def cross_check(root, name, row):
    require(re.fullmatch(r"(?:AB|AC|BS)-[ABCS]-[0-9]+-debug-[a-z_]+", name), "unknown sample")
    path = root / name
    if row["receipt"] is not None:
        check_prepared(path, row)
    obs, projects = [], []
    for step in row["steps"]:
        label = step["name"]
        require(re.fullmatch(r"[a-z0-9_-]+", label), "invalid step name")
        require({k: v for k, v in step.items() if k not in ("name", "cmd")}
                == read(path / (label + ".metrics.json")), "measurement differs from disk")
        if re.fullmatch(r"(?:[0-3]-)?(?:worker|compile)-.+", label):
            obs.append(read(path / (label + ".stdout")))
        elif re.fullmatch(r"(?:[0-3]-)?(?:events|native)", label):
            projects.append(read(path / (label + ".stdout")))
    require(obs == row["observations"] and projects == row["projects"], "consumer outputs differ")


def checked_rows(root, frozen):
    manifest = json.loads((root / "manifest.json").read_text())
    require((root / "complete").read_text().strip() == manifest["commit"]
            and not (root / "failures.jsonl").exists() and inputs(root) == frozen,
            f"{root}: incomplete or different input")
    with (root / "rows.jsonl").open() as f:
        for line in f:
            row = json.loads(line)
            name = f'{row["group"]}-{row["round"]}-debug-{row["scene"]}'
            require(row["id"] == f'{manifest["tag"]}-{name}' and row["mode"] == "debug"
                    and row["commit"] == manifest["commit"], "wrong sample identity")
            if row["group"] == "control" and row["scene"] == "build":
                continue
            if manifest["phase"] == "all" and row["group"].split("-")[0] == "control":
                continue
            if manifest["phase"] != "all":
                phase = manifest["phase"]
                require(row["scene"] in PHASES[phase][1] and row["round"] == manifest["round"]
                        and row["group"] == manifest["pair"] + "-" + row["arm"],
                        "wrong campaign partition")
            cross_check(root, name, row)
            yield row


def check_row(row, proof, parent):
    scene, arm = row["scene"], row["arm"]
    target = proof["edit" if scene.startswith("edit_") else "base"]
    r = row["receipt"]
    reuse = scene in ("project", "warm_batch", "pure")
    require((r is None) == reuse, "unexpected receipt coverage")
    if reuse:
        require(row["from_id"] == parent["id"], "wrong re-use")
        r = parent["receipt"]
    else:
        hit = scene.startswith(("initial_", "undo_")) or scene == "hit"
        require(r["cache_hit"] is hit and r["forced_cold"] is (scene == "four")
                and row["pin"].split(":")[1:3] == [r["key"], r["compiler_digest"]], "wrong pin/cache")
        reads = verify(r, *ARMS[arm], target["identity"]["fingerprint"])
        require(reads == target["reads"] and reads["isa_reads"] == target["units"]["units"] == row["isa_reads"], "ISA readback")
    require(identity(r) == target["identity"] and invariant(r) == target["invariant"],
            "different configuration or ELF")
    if scene.startswith(("edit_", "undo_")):
        require(tools(row["tools_sha256"]) == target["tools"], "wrong rebuilt tools")
    for o in row["observations"]:
        require(o["fingerprint"] == r["fingerprint"] and o["compiler_blake3"] == r["compiler_digest"]
                and all(o[k + "_blake3"] == r["tools"][k]["digest"] for k in ("worker", "bridge")),
                "observation drift")
        require(o["abc_blake3"] == target["abc"][o["case"]], "ABC differs from control")
        observation(row, o)
    for project in row["projects"]:
        if project["lane"] == "events":
            require(project["gen1_blake3"] == r["compiler_digest"] and
                    project["compile_fingerprint"] == r["fingerprint"]
                    and events(project) == target["events"], "event drift")
        list(project_samples(row, project))
    if scene not in ("four", "seed", "initial_success", "initial_refusal"):
        # Reuse baseline per-step, oracle, preparation and accounting checks.
        list(measurements(row))
        return
    steps = row["steps"]
    for s in steps:
        validate(s)
        require(s["rc"] == 0 and not s["cancelled"], "failed child")
    for key in RESOURCE:
        combine = max if key.endswith("_kib") else sum
        require(row[key] == combine(s[key] for s in steps), "wrong resource total")
    require(sum(s["wall_ns"] for s in steps) + row["residual_ns"] == row["wall_ns"]
            and row["residual_ns"] >= 0, "invalid wall")
    names = ["prepare"]
    obs = []
    if scene == "four":
        ends = [row["cold_ns"], *row["batch_ends_ns"]]
        require(len(ends) == 5 and ends[-1] == row["wall_ns"] and ends[0] >= steps[0]["wall_ns"]
                and ends[0] < row["five_ns"] < ends[1], "wrong batch boundaries")
        for i in range(4):
            names.extend(f"{i}-worker-{c}" for c in CASES)
            names.append(f"{i}-events")
            obs.extend(("worker", c) for c in CASES)
            require(ends[i+1] - ends[i] >= sum(s["wall_ns"] for s in steps[1+7*i:8+7*i]),
                    "batch shorter than children")
    if scene == "seed":
        names += ["compile-43", "compile-missing_name", "worker-43"]
        obs = [("compile", "43"), ("compile", "missing_name"), ("worker", "43")]
    require(names == [s["name"] for s in steps] and
            obs == [(o["kind"], o["case"]) for o in row["observations"]] and
            [s["lane"] for s in row["projects"]] == ["events"] * (4 if scene == "four" else 0),
            "incomplete batch or seed")


def metrics(rows):
    # Cold, first batch, and the four-batch parent share one preparation.
    # Calculate first-batch RSS only over its own prefix.
    for scene, row in rows.items():
        steps = row["steps"]
        yield scene, row["wall_ns"], steps
        if scene == "four":
            yield "cold", row["cold_ns"], steps[:1]
            yield "batch", row["batch_ends_ns"][0], steps[:8]


def paired(a, b):
    require(len(a) == len(b) > 0, "unpaired values")
    left, right = stats(a), stats(b)
    return dict(left=left, right=right, delta=stats([y-x for x, y in zip(a, b)]),
                change_pct=[100 * (right[i] - left[i]) / left[i] if left[i] else None for i in (1, 2)],
                worst_pct=max((100 * (y - x) / x for x, y in zip(a, b) if x), default=None))


def collect(parts, proof, pair):
    out, seen = [], set()
    slots = defaultdict(dict)
    for root in parts:
        rows = list(checked_rows(root, proof["inputs"]))
        require(rows, "no samples")
        for row in rows:
            group, n, arm = row["group"], row["round"], row["arm"]
            require(group.split("-")[0] in proof["pairs"], "unverified arm pair")
            if group.split("-")[0] != pair:
                continue
            require(group == f"{pair}-{arm}" and arm in pair and row["id"] not in seen, "bad group")
            seen.add(row["id"])
            slot = slots[n, arm]
            scene = row["scene"]
            require(scene not in slot, "duplicate round")
            parent = slot.get("seed" if scene == "project" else "hit")
            check_row(row, proof["arms"][arm], parent)
            slot[scene] = row
            out.append((n, arm, scene))
    expected = [(n, arm, s) for count, scenes in PHASES.values() for n in range(1, count + 1)
                for arm in (pair if n % 2 else pair[::-1]) for s in scenes]
    require(out == expected, f"{pair}: incomplete or reordered samples")
    return slots

def summarize(slots, pair, noise):
    values = defaultdict(lambda: defaultdict(list))
    counts = defaultdict(lambda: defaultdict(int))
    details = defaultdict(lambda: defaultdict(list))
    for (n, arm), rows in slots.items():
        for scene, wall, steps in metrics(rows):
            def put(field, value):
                values[scene + "/" + field][arm].append(value)
            put("wall_ns", wall)
            for k in (*RESOURCE, "max_processes"):
                put(k, (max if k.endswith("_kib") or k == "max_processes" else sum)(s[k] for s in steps))
            if scene in ("cold", "batch"):
                continue
            r = rows[scene]
            if r.get("five_ns"):
                put("five_ns", r["five_ns"])
            if r["receipt"]:
                info = r["receipt"]
                for k in ("cache_hit", "forced_cold"):
                    counts[arm][k] += int(info[k])
                counts[arm]["requests"] += 1
                counts[arm]["skipped"] += len(info["skipped_stages"])
                put("skipped", len(info["skipped_stages"]))
                for k in ("text", "stripped", "bytes"):
                    put(k, r["elf"][k])
                for k, v in info["timings"].items():
                    put(k, v)
            for s in steps:
                if s["name"] in ("cargo-preparer", "cargo-worker", "strip-worker", "identity", "prepare"):
                    put(s["name"] + "_ns", s["wall_ns"])
            for o in r["observations"]:
                for k, v in observation(r, o).items():
                    details[f'{scene}/{o["case"]}/{k}'][arm].append(v)
            for lane in r["projects"]:
                for case, data in project_samples(r, lane):
                    for k, v in data.items():
                        details[f'{scene}/{lane["lane"]}/{case}/{k}'][arm].append(v)
    def stats_for(data):
        return {k: paired(*(v[a] for a in pair)) for k, v in data.items()}
    changes = stats_for(values)
    return dict(stats=changes, details=stats_for(details), cache=counts, decisions=selection(changes, noise))


def selection(changes, noise):
    def delta(key, p90=False):
        return changes[key]["change_pct"][int(p90)]
    def improves(key, threshold, p90=False):
        d = -delta(key, p90)
        return d >= threshold and d > noise[key]
    d, mem = "edit_success/wall_ns", "edit_success/tree_peak_kib"
    latency, peak = delta(d, True), delta(mem)
    development = (delta("cold/wall_ns") <= 5 and latency <= 5 and peak <= 5
                   and (improves(d, 15, True) or improves(mem, 15)))
    result = dict(development=development)
    for scene in ("batch", "four"):
        result[scene] = (improves(scene + "/wall_ns", 10)
                         and delta(scene + "/tree_peak_kib") <= 5)
    warm = changes["warm_batch/wall_ns"]
    for key in ("cold", "hit"):
        prep = changes[key + "/wall_ns"]
        extra = prep["right"][1] - prep["left"][1]
        saving = warm["left"][1] - warm["right"][1]
        result["break_even_" + key] = (math.ceil(extra / saving)
            if extra > 0 and saving > 0 and improves("warm_batch/wall_ns", 0) else None)
    return result


def frozen(reference):
    require(reference["schema"] == "gen1-cycle-summary/1"
            and re.fullmatch(r"[0-9a-f]{40}", reference.get("commit", ""))
            and reference["counts"]["selected"] == reference["counts"]["expected"] == 160
            and reference["counts"]["missing"] == 0 and reference["partial"] is False, "invalid A/A")
    noise = {}
    for scene in ("edit_success", "cold", "hit", "batch", "warm_batch"):
        for field in ("wall_ns", "tree_peak_kib"):
            sample = reference["noise"]["debug/" + scene][field]
            quantile = "p90" if scene == "edit_success" and field == "wall_ns" else "p50"
            noise[scene + "/" + field] = max(abs(sample[quantile + "_delta_pct"]), *sample["mad_pct"])
    for field in ("wall_ns", "tree_peak_kib"):
        noise["four/" + field] = max(noise[s + "/" + field] for s in ("batch", "warm_batch"))
    return noise


def run(baseline, control, parts):
    noise = frozen(json.loads(baseline.read_text()))
    proof = json.loads((control / "controls.json").read_text())
    require((control / "complete").read_text().strip() == proof["inputs"]["commit"]
            and inputs(control) == proof["inputs"] and not (control / "failures.jsonl").exists()
            and proof["schema"] == "gen1-configs/1", "incomplete controls")
    bind_controls(control, proof)
    arms = proof["arms"]
    size = 100 * arms["B"]["stripped"] > 105 * arms["A"]["stripped"]
    pairs = ["AB", "AC"] + (["BS"] if size else [])
    require(proof["pairs"] == pairs and set(arms) == set("".join(pairs)), "S trigger")
    return dict(schema="gen1-config-results/1", noise=noise, commit=proof["inputs"]["commit"],
                stats_order=["n", "median", "p90", "min", "max"],
                comparisons={p: summarize(collect(parts, proof, p), p, noise) for p in pairs})


def self_test():
    # An arm reaching 15 % still fails when another primary or cold time regresses.
    values = {k: dict(change_pct=[0, 0], left=[1, 100], right=[1, 100]) for k in (
        "edit_success/wall_ns", "edit_success/tree_peak_kib", "cold/wall_ns", "hit/wall_ns",
        "batch/wall_ns", "four/wall_ns", "batch/tree_peak_kib", "four/tree_peak_kib",
        "warm_batch/wall_ns")}
    noise = dict.fromkeys(values, 3)
    values["edit_success/wall_ns"]["change_pct"] = [0, -15]
    values["four/wall_ns"]["change_pct"] = [-10, 0]
    values["batch/wall_ns"]["change_pct"] = [-10, 0]
    values["batch/tree_peak_kib"]["change_pct"] = [5.1, 0]
    values["cold/wall_ns"].update(change_pct=[5, 0], right=[1, 105])
    values["warm_batch/wall_ns"].update(change_pct=[-4, 0], right=[1, 96])
    result = selection(values, noise)
    require(result == dict(development=True, batch=False, four=True,
                           break_even_cold=2, break_even_hit=None), "boundary test")
    values["cold/wall_ns"]["change_pct"][0] = 5.1
    noise["warm_batch/wall_ns"] = 4
    result = selection(values, noise)
    require(not result["development"] and result["break_even_cold"] is None, "noise/guard test")
    require(paired([1, 3, 5], [2, 1, 9])["delta"] == [3, 1, 4, -2, 4], "pair order")
    rows = [{"symbol": s} for s in ("a", "b", "c", "d")]
    trace = {"functions": rows, "link_graph": {"roots": ["a"], "edges": [
        ["c"], ["d"], ["a"], ["b"]]}}
    require(_live(trace) == ([rows[0], rows[2]], ["b", "d"]), "link reachability/order")
    trace["link_graph"]["edges"][1].append("unknown")
    try:
        _live(trace)
    except ValueError as err:
        require("unknown ac8" in str(err), "unexpected link error")
    else:
        raise AssertionError("accepted unknown relocation from discarded function")
    print("configuration gates OK")


def test_evidence(baseline, control, part):
    """Replay the review's four counterexamples in memory, leaving the originals intact."""
    from copy import deepcopy

    def reject(message, check, *args):
        try:
            check(*args)
        except ValueError as exc:
            require(message in str(exc), f"unexpected rejection: {exc}")
        else:
            raise AssertionError(f"accepted invalid evidence: {message}")

    reference = read(baseline)
    frozen(reference)
    del reference["commit"]
    reject("invalid A/A", frozen, reference)

    proof = read(control / "controls.json")
    bind_controls(control, proof)
    row = next(r for r in checked_rows(part, proof["inputs"])
               if r["scene"] == "four" and r["arm"] == "B")
    arm = proof["arms"]["B"]
    check_row(row, arm, None)
    name = f'AB-B-{row["round"]}-debug-four'
    cross_check(part, name, row)
    bad = deepcopy(row)
    bad["observations"][1]["abc_blake3"] = bad["observations"][0]["abc_blake3"]
    reject("consumer outputs differ", cross_check, part, name, bad)
    reject("ABC differs", check_row, bad, arm, None)
    bad = deepcopy(row)
    bad["pin"] = ":".join(bad["pin"].split(":")[:3])
    reject("preparer output differs", cross_check, part, name, bad)
    bad = deepcopy(row)
    direct = bad["receipt"]["generation_details"]["direct_ac"]
    direct["stage_trace"]["isa_readback"]["symbols"][0] = "UNREAD"
    reject("receipt differs", cross_check, part, name, bad)
    reject("ISA readback", check_row, bad, arm, None)
    print("rejected missing commit, wrong ABC, truncated pin and changed ISA symbol")


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        sys.exit(self_test())
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check-evidence", action="store_true", help="exercise negative controls on AB batch 1")
    parser.add_argument("baseline", type=Path, help="frozen complete A/A summary")
    parser.add_argument("controls", type=Path)
    parser.add_argument("parts", type=Path, nargs="+", help="timed roots in collection order")
    args = parser.parse_args()
    if args.check_evidence:
        sys.exit(test_evidence(args.baseline, args.controls, args.parts[0]))
    print(json.dumps(run(args.baseline, args.controls, args.parts), sort_keys=True, allow_nan=False))
