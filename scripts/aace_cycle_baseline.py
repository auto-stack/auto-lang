"""PLAN-1520 read-only V-01/02 summary. Never issue a timing or certification verdict."""
import json
import os
from pathlib import Path
import re

import aace_cycle_sdk as sdk
import aace_native_cycle as cycle
import aace_preparation_check as preparation
from aace_native_cycle import digest, local, require, sha

REQUIRED = {"sdk", "control", "replay", "recovery", "fixed_point"}


def inputs(scope, path, pin):
    data = local(path, scope).read_bytes()
    require(digest(data) == pin, "changed baseline input list")
    index = json.loads(data)
    require(index["schema"] == "aace-baseline-inputs/1" and set(index["files"]) == REQUIRED,
            "incomplete baseline input list")
    files, seen = {}, set()

    def read(item):
        src = local(Path(item["path"]), scope)
        raw = src.read_bytes()
        require(src not in seen and digest(raw) == item["sha256"], "changed or repeated input")
        seen.add(src)
        return src, raw

    for key, item in index["files"].items():
        src, raw = read(item)
        files[key] = src, json.loads(raw)
    failed = []
    for item in index["timeouts"]:
        src, raw = read(item)
        observations = re.findall(rb"gen-next\.compile: compiler exited Timeout \{ after: ([0-9.]+)s \}", raw)
        require(len(observations) == 1 and item["kind"] in ("compiler", "boot")
                and 900 <= float(observations[0]) < 901, "not an original 900s timeout")
        require(all(f["sha256"] != digest(raw) for f in failed), "duplicate timeout")
        failed.append(dict(kind=item["kind"], sha256=digest(raw), elapsed_s=observations[0].decode()))
    require(not failed or [f["kind"] for f in failed] == ["compiler", "compiler", "boot"],
            "original timeout set must be complete")
    return files, failed


def project(case, directory, row, trace, stamp, reference):
    name, main, util, expected = case
    source = {"main.at": digest(main.encode())}
    if util is not None:
        source["util.at"] = digest(util.encode())
    require(row["case"] == name and row["source"] == source and
            all(row.get(k) == reference.get(k) for k in ("rc", "report", "value", "elf", "abc", "gap")),
            f"inconsistent observation: {name}")
    folder = directory / name
    receipt = json.loads((folder / "receipt.json").read_bytes())
    require(receipt["ace_impl"] == "auto" and receipt["command"] == "build"
            and receipt["origin"] == "cli_flag" and receipt["sdk_digest"] == stamp["sdk"]
            and receipt["tool_sha256"] == stamp["tools"]
            and receipt["race_invocations"] == receipt["project_rs_invocations"] == 0,
            "unexpected SDK invocation")
    if trace:
        require(sha(folder / "trace") == row["trace_sha256"], "changed SDK trace")
    elf = folder / "app.elf"
    if isinstance(expected, tuple):
        require(row["rc"] == 1 and receipt["ok"] is False and not elf.exists()
                and "abc_sha256" not in receipt, "rejected project has output")
        cycle.rejection(case, receipt, row["report"])
        return "rejected"
    require(receipt["abc_sha256"] == row["abc"], "changed project ABC")
    if "gap" in row:
        require(name == "text" and row["rc"] == 3 and row["gap"] == "bridge.capability"
                and receipt["ok"] is False and receipt["error"]["code"] == "aace.bridge/rejected"
                and json.loads(receipt["error"]["message"].removeprefix("bridge failure: "))["code"] == row["gap"]
                and not elf.exists(), "wrong text gap")
        return "gap"
    require(row["rc"] == 0 and receipt["ok"] is True and row["value"] == expected
            == receipt["verify_run_result"] == receipt["verify_run_exit_code"]
            and sha(elf) == row["elf"] == receipt["elf_sha256"], "changed project ELF or result")
    return "passed"


def projects(files, stamp):
    control, _ = files["control"]
    replay, plain = files["replay"]
    repair, recovery = files["recovery"]
    cycle.disjoint(control.parent, replay.parent, repair.parent)
    require(plain["schema"] == "aace-untraced-replay/1" and plain["timing_eligible"] is False
            and recovery["schema"] == "aace-recovery/1" and stamp == recovery["inputs"] == plain["inputs"],
            "different SDK inputs")
    oracle = cycle.replay_oracles(control, plain["control_sha256"], stamp)
    rows = {}
    for case, replayed in zip(cycle.CASES, plain["rows"], strict=True):
        name = case[0]
        original = oracle[name]
        result = project(case, control.parent, original, True, stamp, original)
        require(result == project(case, replay.parent, replayed, False, stamp, original), "different outcome")
        rows[name] = result
    for name in ("clean", "reopen"):
        case = next(c for c in cycle.CASES if c[0] == name)
        require(project(case, repair.parent, recovery[name], True, stamp, oracle[name]) == "passed",
                "bad recovery")
    rejected = recovery["rejected"]
    require(sha(repair.parent / "rejection.trace") == rejected["trace_sha256"]
            and len(rejected["processes"]) == 1 and rejected["processes"][0]["exit"] == 2,
            "unexpected recovery subprocess")
    cycle.check_corrupt(json.loads((repair.parent / "rejection.json").read_bytes()),
                        rejected["bad"], stamp["tools"]["aac"])
    return rows


def summarize(scope, path, pin):
    require(Path.cwd() == cycle.REPO, "wrong worktree")
    files, failed = inputs(scope, path, pin)
    linker = Path(os.environ["ACE_LINUX_ELF_LINKER"])
    source, built = files["sdk"]
    directory = source.parent / "sdk"
    seed = local(Path(built["inputs"]["seed"]["directory"]), scope)
    cold = local(seed.parent, scope)
    valid = cycle.package.validate_sdk_dir(directory)
    stamp = files["control"][1]["inputs"]
    require(built["schema"] == "aace-sdk-preparation/1" and built["sdk"]["sdk_root"] == str(directory)
            and valid["valid"] and valid["sdk_digest"] == built["sdk"]["sdk_digest"] == stamp["sdk"]
            and sha(linker) == stamp["linker"] and sha(linker.parents[1] / "rust-lld") == stamp["rust_lld"]
            and sha(cycle.REPO / "target/debug/examples/m8-aace-cli") == stamp["cli"]
            and sha(cycle.REPO / "Cargo.lock") == stamp["lock"], "unexpected SDK or tool")
    require(seed.name == "seed" and built["inputs"] == sdk.snapshot(cold / "compiler-1", 1, linker)
            and built["inputs"]["receipt"]["image_sha256"] == stamp["tools"]["aac"], "wrong SDK producer")
    boot = cycle.check_generation(cold, 1, "boot")
    rows = projects(files, stamp)
    fixed_path, fixed = files["fixed_point"]
    root = local(fixed_path.parent / "preparation-3600", scope)
    cycle.disjoint(root, cold, directory)
    require(fixed["timing_eligible"] is False, "preparation cannot supply a timed baseline")
    require(fixed == preparation.verify(root, linker), "separate preparation did not reproduce")
    for kind, first in (("compiler", built["inputs"]["receipt"]), ("boot", boot)):
        row = fixed["rows"][kind + "-1"]
        require(row["abc"] == first["abc_sha256"] and row["inventory"] == first["inventory_sha256"],
                "different first-generation inputs or ABC")
    require(inputs(scope, path, pin) == (files, failed), "changed baseline inputs")
    return dict(schema="aace-functional-baseline/1", timing_eligible=False, inputs_sha256=pin,
                sdk=stamp["sdk"], projects=rows, recovery=[42, "aace.sdk/digest-mismatch", 42],
                baseline_900=dict(descendants="timed_out" if failed else "unverified", failures=failed),
                preparation_3600=dict(fixed_point_sha256=sha(fixed_path), timing_eligible=False,
                                      compared=fixed["equal_gen2_gen3"]))
