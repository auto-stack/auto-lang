"""PLAN-1490 paired observations. Never mix GDB/Worker traces into timing."""
import json
from pathlib import Path
import shutil
import subprocess

import configs
from counters import symbol_table, unique
from cycle import CASES, Sample, require, sha
from profile_gen1 import check_result
from summary import baseline_noise
from unit_checks import audit


def semantic(obs):
    return {name: obs[name] for name in ("case", "kind", "value", "outcome", "report", "abc_blake3")}


def timing(a, b):
    """A/A reuses the same binary. All 40 samples launch fresh Gen1 processes."""
    oracle = None
    results = {}
    for pair, right in (("AA", a), ("AB", b)):
        values = [{}, {}]
        for n in range(1, 11):
            for i in ((0, 1) if n % 2 else (1, 0)):
                arm = (a, right)[i]
                sample = Sample(arm, "debug", "timing", f"{pair}-{i}", n)
                sample.bind(arm.dest)
                sample.observe("43", "compile")
                sample.finish()
                obs, = sample.row["observations"]
                oracle = oracle or semantic(obs)
                require(semantic(obs) == oracle and obs["stages_ns"]["compile"] > 0,
                        "invalid timed result")
                values[i][n] = obs["stages_ns"]["compile"]
        out = results[pair] = baseline_noise(*values)
        if pair == "AA":
            out["floor_pct"] = max(abs(out["p50_delta_pct"]), *out["mad_pct"])
        print(pair, json.dumps(out), flush=True)
    (a.root.parent / "timing.json").write_text(json.dumps(results))


def rejects(label, fn, message):
    try:
        fn()
    except ValueError as exc:
        if str(exc) != message:
            raise
        return label
    raise AssertionError(f"accepted {label}")


def controls(arm, other, oracle):
    # Work only on copies. First prove the unchanged copy is admissible.
    folder = arm.root / "swap"
    shutil.copytree(arm.dest, folder)
    command = [arm.launcher, "--admit", folder]
    original = json.loads(subprocess.check_output(command, env=arm.env))
    exe = folder / arm.exe.name
    require(Path(original["exe"]) == exe and sha(exe) == arm.sha256, "wrong control copy")
    shutil.copyfile(other.exe, exe)
    require(arm.sha256 != sha(exe) == other.sha256, "ELF exchange failed")
    wrong = subprocess.run(command, env=arm.env, capture_output=True, text=True)
    require(wrong.returncode == 1 and "Gen1 executable digest differs from preparation" in wrong.stderr,
            f"ELF exchange not rejected: {wrong.stderr}")
    symbols = symbol_table(arm.exe)
    target = "ac_rt_text_scalars"
    unique(symbols, target)
    del symbols[target]
    return ["swapped ELF", rejects("missing symbol", lambda: unique(symbols, target),
                                  "missing or ambiguous function " + target),
            rejects("changed report", lambda: check_result("invalid", oracle["abc_sha256"], oracle),
                    "instrumentation changed the result"),
            rejects("changed ABC", lambda: check_result(oracle["report"], "0" * 64, oracle),
                    "instrumentation changed the result")]


def results(arm):
    rows = [json.loads(line) for line in (arm.root / "rows.jsonl").read_text().splitlines()]
    diagnostics = {row["scene"]: row for row in rows if row["scene"] != "timing"}
    expected = {"micro-build", "micro", "f14", "no-template", "sample", "witness",
                "events", "native", "mir", *("verify-" + case for case in CASES)}
    require(diagnostics.keys() == expected and len(rows) == len(expected) + (30 if arm.arm == "A" else 10)
            and len({row["id"] for row in rows}) == len(rows)
            and all(row["commit"] == arm.commit and row["id"].startswith(arm.tag + "-")
                    for row in rows), "incomplete cohort")
    return diagnostics


def verify_samples(rows):
    observations = [semantic(o) for case in CASES for o in rows["verify-" + case]["observations"]]
    events, = rows["events"]["projects"]
    instances = {}
    for case in ("f14", "no-template"):
        data = rows[case]["instances"]
        hits = data["hits"]
        instances[case] = dict(sources=data["sources"], result=data["result"],
                               entry=hits[str(data["entry"])],
                               lengths=sorted(hits[str(site)] for site in data["lengths"]))
    native, = rows["native"]["projects"]
    native_values = [(s["scenario"], s["exit_code"]) for s in native["samples"]]
    return dict(observations=observations, events=configs.events(events), instances=instances,
                native=native_values, worker=rows["f14"]["instances"]["worker"],
                copies=rows["witness"]["profile"]["first_success_payload_bytes"])


def compare(a, b):
    require(configs.invariant(a.receipt) == configs.invariant(b.receipt), "producer mismatch")
    left, right = results(a), results(b)
    require(verify_samples(left) == verify_samples(right), "semantic mismatch")
    census = left["mir"]["census"]
    require(census == right["mir"]["census"], "checked MIR mismatch")
    result = {}
    for arm, other, rows in ((a, b, left), (b, a, right)):
        direct = arm.receipt["generation_details"]["direct_ac"]
        result[arm.arm] = audit(arm.trace, direct, arm.exe)
        result[arm.arm]["rejected"] = controls(arm, other, rows["sample"]["observations"][0])
    require(result["A"]["mir"] == result["B"]["mir"] == census["ordered_mir_sha256"],
            "wrong MIR order")
    result["object_changes"] = sum(x["object_blake3"] != y["object_blake3"]
                                   for x, y in zip(a.trace["functions"], b.trace["functions"], strict=True))
    result["census"] = {k: sum(row[k] for row in census["functions"]) for k in (
        "str_len", "block_same_view", "adjacent_same_view", "slots", "temp_slots")}
    (a.root.parent / "comparison.json").write_text(json.dumps(result))
    print(json.dumps(result["census"]), "changed objects", result["object_changes"])
