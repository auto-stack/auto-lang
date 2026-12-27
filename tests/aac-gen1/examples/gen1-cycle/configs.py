"""Opt-in Spark controls. Only the debug Gen1 object producer varies.

All consumers get the independently issued pin for *this* preparation,
including after a cache hit. Trace and disassembly are outside ranked runs.
"""
from copy import deepcopy
import json
from pathlib import Path
import shutil

from cycle import CASES, NUM, DIGIT, EDIT, OBS, Sample, now, require, sha
from identity import COMPILER, CYCLE, PIN, config_guards, verify
from summary import project_samples
from unit_checks import audit

ARMS = dict(A=("none", "backtracking"), B=("speed", "backtracking"),
            C=("none", "single_pass"), S=("speed_and_size", "backtracking"))
CHECKS = (*CASES, "trap", "overflow")


def tools(hashes):
    result = {Path(p).name: v for p, v in hashes.items()}
    require(len(result) == len(hashes), "ambiguous tool names")
    return result


def inputs(root):
    data = json.loads((root / "manifest.json").read_text())
    for key in ("tag", "phase", "pair", "groups", "round"):
        del data[key]
    data["files_sha256"] = tools(data["files_sha256"])
    return data


def invariant(receipt):
    # Both the structured choices and their actual backend flags must
    # agree with the arm (checked by verify). Everything else stays fixed.
    config = deepcopy(receipt["native_config"])
    for name in ("opt_level", "regalloc_algorithm"):
        del config["isa"][name], config["isa"]["flags"][name]
    return dict(config=config, **{k: receipt[k] for k in (
        "target", "abi", "compile_path", "codegen_backend", "runtime_identity",
        "linker_identity", "fingerprint", "purpose")})


def identity(receipt):
    return {k: receipt[k] for k in ("fingerprint", "key", "compiler_digest", "compiler_bytes")}


def events(lane, full=False):
    fields = ["case", "scenario", "sources", "report_blake3", "abc_bytes", "abc_blake3",
              "cells", "diagnostic"]
    if full:
        fields.append("report")
        require(all(s["report"] for s in lane["samples"]), "missing event report")
    return [{k: s.get(k) for k in fields} for s in lane["samples"]]


class Trial(Sample):
    def __init__(self, suite, arm, scene, n=0):
        self.arm = arm
        super().__init__(suite, "debug", scene, suite.pair + "-" + arm if n else "control-" + arm, n)
        self.row["arm"] = arm

    def prepare_arm(self, cache, *, hit=False, cold=False, detail=False, fp=None):
        self.cache = cache
        fp = fp or self.suite.original
        args = [CYCLE, "prepare-experiment", *ARMS[self.arm], "cold" if cold else "normal",
                cache, self.dir / "debug"]
        extra = {"ACE_GEN1_NATIVE_TRACE": str(self.dir / "native.json"),
                 "ACE_GEN1_RUN_ID": self.row["id"]} if detail else {}
        report = json.loads(self.call("prepare", args, extra))
        self.bind(args[-1])
        pin = report["pin"]
        require(report["key"] == self.receipt["key"] and report["hit"] is hit
                and report["fingerprint"] == fp and len(pin.split(":")) == 6
                and pin.split(":")[1:3] == [report["key"], self.receipt["compiler_digest"]],
                "wrong experiment report")
        self.env[PIN] = self.row["pin"] = pin
        reads = verify(self.receipt, *ARMS[self.arm], fp)
        self.row["isa_reads"] = reads["isa_reads"]
        self.check_preparation(hit, cold, detail, fp)
        if detail:
            direct = self.receipt["generation_details"]["direct_ac"]
            trace = json.loads(Path(self.row["native_file"]).read_text())
            self.row["units"] = audit(trace, direct, self.dest / COMPILER)
        return self

    def reuse(self, source):
        self.bind(source.dest)
        require(self.arm == source.arm and self.receipt == source.receipt, "cross-arm reuse")
        self.env[PIN] = source.env[PIN]
        self.row["from_id"] = source.row["id"]
        return self

    def snapshot(self, reference):
        observations = []
        for case in CHECKS:
            result = json.loads(self.call("snapshot-" + case, [OBS, "snapshot", case]))
            r = self.receipt
            require(result["kind"] == "snapshot" and result["case"] == case
                    and result["mode"] == r["mode"] and result["fingerprint"] == r["fingerprint"]
                    and result["compiler_blake3"] == r["compiler_digest"]
                    and all(result[t + "_blake3"] == r["tools"][t]["digest"]
                            for t in ("worker", "bridge")), "incorrect observation source")
            observations.append(result)
        path = self.dir / "semantic.json"
        path.write_text(json.dumps(observations))
        expected = reference.dir / path.name if reference else path
        diff = json.loads(self.call("compare", [OBS, "compare", expected, path]))
        require(diff["cases"] == len(CHECKS) and set(diff["controls"]) == {
            "abc", "positions", "executed", "exit_channel"}, "incomplete mutation controls")
        self.row.update(diff=diff, semantic_sha256=sha(path))
        self.project("events", extra={"ACE_GEN1_EVENTS_SNAPSHOT": "1"})
        lane = self.row["projects"][0]
        list(project_samples(self.row, lane))
        actual = events(lane, full=True)
        if reference:
            require(actual == events(reference.row["projects"][0], full=True), "event semantic drift")


def proof(sample):
    r = sample.receipt
    return dict(identity=identity(r), invariant=invariant(r), units=sample.row["units"],
                radix=sample.row["native"]["radix_digit_mir"],
                events=events(sample.row["projects"][0]), tools=tools(sample.row["tools_sha256"]))


def controls(suite):
    cache = suite.root / "switch"
    ordinary = Sample(suite, "debug", "ordinary")
    ordinary.prepare(ordinary.dir / "cache", cold=True)
    ordinary.observe("257")
    ordinary.finish()
    require(ordinary.receipt["key"].startswith("ac1-") and PIN not in ordinary.env,
            "public control is not the ordinary path")

    add_size = False
    seeds, details, changes, table = {}, {}, {}, {}
    for arm in ARMS:
        if arm == "S" and not add_size:
            break
        seed = seeds[arm] = Trial(suite, arm, "switch").prepare_arm(cache)
        seed.observe("257")
        seed.finish()
        warm = Trial(suite, arm, "warm").prepare_arm(cache, hit=True)
        warm.observe("43")
        warm.finish()
        cold = details[arm] = Trial(suite, arm, "detail")
        cold.prepare_arm(cold.dir / "cache", cold=True, detail=True)
        cold.row["tools_sha256"] = suite.build_tools
        require(identity(seed.receipt) == identity(warm.receipt) == identity(cold.receipt),
                "warm or traced compiler differs from independent generation")
        cold.snapshot(details.get("A") if arm != "A" else None)
        for case in CASES:
            cold.observe(case, trace=True)
        cold.finish()
        if arm == "A":
            require(ordinary.receipt["compiler_digest"] == seed.receipt["compiler_digest"],
                    "experiment changed default Gen1")
        else:
            if arm == "B":
                add_size = 100 * cold.row["elf"]["stripped"] > 105 * details["A"].row["elf"]["stripped"]
            left = "B" if arm == "S" else "A"
            checks = Trial(suite, arm, "guards")
            config_guards(checks, seeds[left], seed, cache, require)
            checks.finish()
            restored = Trial(suite, "A", "return-from-" + arm).prepare_arm(cache, hit=True)
            require(identity(restored.receipt) == identity(seeds["A"].receipt), "wrong rollback")
            restored.observe("257")
            restored.project("events")
            restored.finish()

        edit = changes[arm] = Trial(suite, arm, "changed")
        with suite.mutate(edit, NUM, DIGIT, EDIT) as fp:
            edit.prepare_arm(edit.dir / "cache", cold=True, detail=True, fp=fp)
            edit.snapshot(changes.get("A") if arm != "A" else None)
            edit.finish()
        undo = Trial(suite, arm, "undo")
        undo.start = suite.undo_start
        undo.rebuild(False)
        require(undo.row["tools_sha256"] == suite.build_tools, "source/tool restoration failed")
        undo.reuse(seed).observe("43")
        undo.finish()
        table[arm] = {"base": proof(cold), "edit": proof(edit), "stripped": cold.row["elf"]["stripped"]}
        require(table[arm]["base"]["radix"] != table[arm]["edit"]["radix"], "no MIR body change")
        for version in ("base", "edit"):
            original, candidate = table["A"][version], table[arm][version]
            require(all(original[k] == candidate[k] for k in ("invariant", "tools", "radix"))
                    and original["units"]["mir"] == candidate["units"]["mir"]
                    and original["units"]["units"] == candidate["units"]["units"],
                    f"{version}: changed input, MIR or settings outside the experiment")
            keys = {v[version]["identity"]["key"] for v in table.values()}
            require(len(keys) == len(table), "cache keys alias")
    proof_file = dict(schema="gen1-configs/1", inputs=inputs(suite.root), arms=table,
                      pairs=["AB", "AC"] + (["BS"] if add_size else []))
    (suite.root / "controls.json").write_text(json.dumps(proof_file, indent=2))
    return proof_file

def timed(sample, proof, cache, *, edited=None, **options):
    expected = proof[sample.arm]["edit" if edited else "base"]
    sample.prepare_arm(cache, fp=edited, **options)
    require(identity(sample.receipt) == expected["identity"]
            and sample.row["isa_reads"] == expected["units"]["units"]
            and invariant(sample.receipt) == expected["invariant"], "unverified timed producer")
    if "tools_sha256" in sample.row:
        require(tools(sample.row["tools_sha256"]) == expected["tools"], "timed tools differ")
    return sample


def batch(sample, proof, prefix=""):
    for case in CASES:
        sample.observe(case, prefix=prefix)
        if case == "42" and not sample.row["five_ns"]:
            sample.row["five_ns"] = now() - sample.start
    sample.project("events", prefix)
    require(events(sample.row["projects"][-1]) == proof[sample.arm]["base"]["events"],
            "event drift")


def batches(suite, proof, pair, n):
    for arm in pair:
        four = Trial(suite, arm, "four", n)
        cache = four.dir / "cache"
        timed(four, proof, cache, cold=True)
        four.row["cold_ns"] = now() - four.start
        marks = four.row["batch_ends_ns"] = []
        for i in range(4):
            batch(four, proof, f"{i}-")
            marks.append(now() - four.start)
        four.finish(four.start + marks[-1])
        hit = timed(Trial(suite, arm, "hit", n), proof, cache, hit=True)
        hit.finish()
        warm = Trial(suite, arm, "warm_batch", n).reuse(hit)
        batch(warm, proof)
        warm.finish()
        pure = Trial(suite, arm, "pure", n).reuse(hit)
        for case in CASES:
            pure.observe(case, "compile")
        pure.finish()


def edits(suite, proof, pair, n):
    for arm in pair:
        seed = Trial(suite, arm, "seed", n)
        timed(seed, proof, seed.dir / "cache")
        seed.observe("43", "compile")
        seed.observe("missing_name", "compile")
        seed.observe("43")
        seed.finish()
        project = Trial(suite, arm, "project", n).reuse(seed)
        project.project("events")
        require(events(project.row["projects"][0]) == proof[arm]["base"]["events"],
                "project drift")
        project.project("native")
        project.finish()
        for scene, case in (("success", "43"), ("refusal", "missing_name")):
            initial = Trial(suite, arm, "initial_" + scene, n)
            cache = initial.dir / "clone"
            shutil.copytree(seed.cache, cache)
            initial.start = now()
            timed(initial, proof, cache, hit=True)
            initial.finish()
            edit = Trial(suite, arm, "edit_" + scene, n)
            with suite.mutate(edit, NUM, DIGIT, EDIT) as fp:
                timed(edit, proof, cache, edited=fp)
                edit.observe(case)
                edit.finish()
            undo = Trial(suite, arm, "undo_" + scene, n)
            undo.start = suite.undo_start
            undo.rebuild(False)
            timed(undo, proof, cache, hit=True)
            undo.observe(case)
            undo.finish()


def campaign(suite, args):
    if args.control:
        root = args.control
        require(root.parent == suite.root.parent and root.resolve(strict=True) == root
                and (root / "complete").read_text().strip() == suite.commit
                and not (root / "failures.jsonl").exists(), "invalid control root")
        proof = json.loads((root / "controls.json").read_text())
        require(proof["schema"] == "gen1-configs/1" and proof["inputs"] == inputs(suite.root)
                and args.pair in proof["pairs"], "control mismatch or unverified arm")
    else:
        proof = controls(suite)
    if args.phase == "controls":
        return
    for pair in ([args.pair] if args.pair else proof["pairs"]):
        suite.pair = pair
        suite.abc.clear()
        for phase, runner, count in (("batches", batches, 6), ("edits", edits, 10)):
            if args.phase in ("all", phase):
                for n in ([args.round] if args.round else range(1, count + 1)):
                    runner(suite, proof["arms"], pair if n % 2 else pair[::-1], n)
