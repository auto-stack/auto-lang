#!/usr/bin/env python3
"""PLAN-1520. Spark-only paired A/A campaign. No control or preparation times enter it."""
import argparse
from collections import defaultdict
from pathlib import Path
import json
import os
import subprocess
import sys
import time

import aace_native_cycle as cycle
from aace_native_cycle import REPO, require, write, sha, local, digest
import aace_aa_stats as stats
import aace_aa_window as occupancy
from aace_aa_projects import run_batch, verify_batch, meter

CONTROL_SHA = "776b6a20de6d5ae9050e84cce554bca77d4d981d671561ae050bf633ba469500"
PREVIOUS = {"compiler": "d53c4adb6f22a609bc6c090f91786c42f70c47e25cb585c56e1c6a1108120b46",
            "boot": "e4052db2763eecc426bea0a2cc150b76549976af0f54a09ff0c28d449de5e42b"}
CASES = [case[0] for case in cycle.CASES[:-1]]
COUNTS = {"D": 10, "Boot": 1, "B": 6}
CLI = REPO / "target/debug/examples/m8-aace-cli"
RUNTIME = REPO / "target/runtime-dev"
CPU = [15, 16, 17, 18]
SCHEMA = "aace-spark-aa/1"


def read(path):
    return json.loads(path.read_bytes())


def plan():
    root = Path(os.environ["AUTO_PLAN_ARTIFACTS"])
    require(root == REPO.parents[2] / "plan-artifacts/plan-1520"
            and root.resolve(strict=True) == root, "wrong Plan root")
    return root


def linker():
    return Path(os.environ["ACE_LINUX_ELF_LINKER"])


def git(*args, repo=REPO):
    return subprocess.check_output(["git", "-C", repo, *args], text=True).strip()


def order(pair):
    return "AB" if pair % 2 else "BA"


def schedule():
    return [(group, pair) for group, n in COUNTS.items() for pair in range(1, n + 1)]


def pinned(path, expected):
    raw = path.read_bytes()
    require(digest(raw) == expected, f"changed independent input {path}")
    return json.loads(raw)


def reference():
    control = pinned(plan() / "control-checks/bound/control.json", CONTROL_SHA)
    require(control["schema"] == "aace-traced-control/1" and
            [r["case"] for r in control["rows"]] == CASES + ["text"], "wrong control")
    return control


def tools():
    return plan() / "t04/tools/package/sdk"


def check_sdk(sdk, inputs):
    result = cycle.package.validate_sdk_dir(sdk)
    require(result["valid"] and result["sdk_digest"] == inputs["sdk"], "changed SDK")
    manifest = read(sdk / "sdk-manifest.json")
    require({k: v["sha256"] for k, v in manifest["tools"].items()} == inputs["tools"]
            and manifest["frontend_digest"] == inputs["frontend"], "wrong SDK tools")


def check_build(row, kind):
    # References are output oracles only, never clocks or input images.
    expected = pinned(plan() / f"verified/{kind}-1.json", PREVIOUS[kind])
    require(all(row[k] == expected[k] for k in ("abc", "image", "source", "abc_bytes",
                                                "elf_bytes", "object_bytes"))
            and "preparation" not in row and 0 < row["compile_ms"] <= 900000,
            "wrong cold output or budget")


def identity(occupancy_mode="strict"):
    require(occupancy_mode in occupancy.MODES, "unknown occupancy mode")
    p = plan()
    base = p / "t04/tools/base"
    sdk = tools()
    expected = reference()["inputs"]
    check_sdk(sdk, expected)
    source = read(sdk.parent / "prepare-sdk.json")
    require(source["schema"] == "aace-sdk-preparation/1"
            and source["sdk"]["sdk_root"] == str(sdk)
            and source["sdk"]["sdk_digest"] == expected["sdk"], "wrong tool preparation")
    seed = read(base / "seed/experiment.json")
    cycle.check_lane_record(seed, 0, False)
    require(source["inputs"]["seed"] == seed
            and sha(CLI) == expected["cli"] and sha(linker()) == expected["linker"]
            and sha(linker().parents[1] / "rust-lld") == expected["rust_lld"]
            and sha(REPO / "Cargo.lock") == expected["lock"]
            and sha(p / "t01/seed.elf") == cycle.SEED == seed["seed_sha256"]
            and sha(REPO / "target/debug/gen-next") == seed["gen_next_sha256"]
            and sha(REPO / "target/debug/ace-aac-bridge") == seed["bridge_sha256"]
            == expected["tools"]["ace_aac_bridge"]
            and sha(RUNTIME / "libace_collections_runtime.a") == seed["runtime_sha256"],
            "tool identity mismatch")
    require(source["inputs"]["receipt"] == cycle.check_generation(base, 1, "compiler")
            and source["inputs"]["receipt"]["image_sha256"] == expected["tools"]["aac"],
            "wrong control compiler")
    check_build(read(base / "compiler-1.json"), "compiler")
    cpu = Path("/sys/devices/system/cpu")
    require(sorted(os.sched_getaffinity(0)) == CPU and os.uname().machine == "aarch64",
            "run on Spark with taskset -c 15-18")
    require(Path.cwd() == REPO and git("branch", "--show-current") == "plan-1520-dev"
            and not git("status", "--porcelain"), "freeze a clean PLAN-1520 branch")
    deps = {}
    for name in ("auto-parser", "auto-down"):
        repo = REPO.parent / name
        require(not git("status", "--porcelain", repo=repo), "dirty sibling")
        deps[name] = git("rev-parse", "HEAD", repo=repo)
    return dict(schema=SCHEMA, commit=git("rev-parse", "HEAD"), deps=deps,
                host=list(os.uname()), boot_id=Path("/proc/sys/kernel/random/boot_id").read_text().strip(),
                cpu=CPU, governors=[(cpu / f"cpu{i}/cpufreq/scaling_governor").read_text().strip()
                                    for i in CPU], priority=os.getpriority(os.PRIO_PROCESS, 0),
                occupancy_mode=occupancy_mode,
                python=sys.version, linker=str(linker()), cli=str(CLI), seed=seed,
                sdk=expected, tools_sha256=sha(sdk.parent / "prepare-sdk.json"),
                inputs=CONTROL_SHA, oracle=PREVIOUS, cwd=str(REPO),
                cases=CASES, counts=COUNTS, order=[g + str(i) + order(i) for g, i in schedule()],
                batch_sizes=[1, 4], first_is_prefix=True, case_weight=1,
                exclusions={"M": "no legal candidate", "text": "D-1520-01",
                            "descendant": "900s timeout; preparation is ineligible"},
                limits=dict(cli_s=8, parent_s=900, child_check_s=1, runtime_wu=2199023255552,
                            cli_steps=200000000, gen_steps=2000000000),
                overhead=dict(rss_ms=10, startup_ms=1, occupancy_ms=500),
                thresholds_pct=dict(edit=15, batch=10, regression=5))


def cold(root, kind):
    """Child command under wait4. All copying, CPU, I/O and packing are in the cold cost."""
    p = plan()
    local(root, p / "t04")
    chain = root / "chain"
    root.mkdir()
    cycle.prepare(chain, p / "t01/seed.elf", linker())
    cmd = cycle.cold_command(chain, 1, kind)
    t0 = time.monotonic_ns()
    proc = subprocess.run(cmd, cwd=chain, env=cycle.generation_env(chain, 1), stdout=subprocess.PIPE)
    (root / "publication").write_bytes(proc.stdout)
    proc.check_returncode()
    row = cycle.accept_generation(chain, 1, kind, proc.stdout.decode())
    check_build(row, kind)
    t1 = time.monotonic_ns()
    if kind == "compiler":
        sdk = root / "sdk"
        aux = tools() / "bin"
        require(not sdk.exists() and not sdk.is_symlink(), "nonempty SDK destination")
        cycle.package.build_sdk(sdk, aac_bin=chain / "compiler-1/compiler.elf",
            bridge_bin=chain / "seed/bridge", aav_bin=aux / "aav", aa2r_bin=aux / "aa2r",
            apa_bin=aux / "auto-parser-auto.elf", runtime_dir=RUNTIME, repo_root=REPO)
        check_sdk(sdk, reference()["inputs"])
        require(sha(sdk / "bin/aac1053-compile.exe") == row["image"], "different measured compiler")
    t2 = time.monotonic_ns()
    write(root / "cold.json", dict(kind=kind, result=row, argv=cmd,
                                 gen_check_ns=t1-t0, sdk_ns=t2-t1 if kind == "compiler" else None))


def launch_cold(directory, kind):
    env = {k: os.environ[k] for k in ("AUTO_PLAN_ARTIFACTS", "TMPDIR", "ACE_LINUX_ELF_LINKER")}
    env.update(PATH="/usr/bin:/bin", LC_ALL="C", PYTHONDONTWRITEBYTECODE="1")
    cmd = [sys.executable, "-B", str(Path(__file__).resolve()), "cold",
           "--root", str(directory / "new"), "--kind", kind]
    metrics, _, err = meter.run(cmd, env, directory / "cold")
    meter.validate(metrics)
    require(not metrics["cancelled"] and metrics["rc"] == 0, f"cold child: {err[-800:]!r}")
    return dict(metrics=metrics, record=read(directory / "new/cold.json"))


def check_cold(directory, kind, observed, frozen):
    metrics = read(directory / "cold.metrics.json")
    meter.validate(metrics)
    new = directory / "new"
    chain = new / "chain"
    record = read(new / "cold.json")
    require(metrics == observed["metrics"] and metrics["rc"] == 0 and not metrics["cancelled"]
            and record == observed["record"] and record["kind"] == kind
            and record["argv"] == cycle.cold_command(chain, 1, kind, fresh=False)
            and read(chain / "seed/experiment.json") == dict(frozen["seed"], directory=str(chain / "seed")),
            "wrong cold run")
    row = record["result"]
    check_build(row, kind)
    receipt = cycle.check_generation(chain, 1, kind, published=row["receipt"])
    line = (new / "publication").read_text().strip().split()
    require(line[:3] == ["experiment", kind, receipt["probe"]]
            and dict(x.split("=", 1) for x in line[3:]) ==
            dict(receipt_sha256=row["receipt"], **{k: str(row[k]) for k in
                 ("compile_ms", "bridge_ms", "link_ms", "probe_ms", "object_bytes")})
            and receipt["abc_sha256"] == row["abc"] and receipt["image_sha256"] == row["image"]
            and metrics["wall_ns"] >= record["gen_check_ns"] >= row["compile_ms"] * 1000000,
            "cold publication mismatch")
    if kind == "compiler":
        check_sdk(new / "sdk", frozen["sdk"])


def run_arm(directory, group, arm, pair, control):
    directory.mkdir()
    sdk = tools()
    build = None
    started = time.monotonic_ns()
    if group != "D":
        build = launch_cold(directory, "compiler" if group == "B" else "boot")
        sdk = directory / "new/sdk"
    after_build = time.monotonic_ns()
    batches = []
    for i in range({"D": 1, "Boot": 0, "B": 4}[group]):
        batches.append(run_batch(directory / f"batch{i}", sdk, control, CLI, linker()))
    row = dict(group=group, arm=arm, pair=pair, start=started, after_build=after_build,
               end=time.monotonic_ns(), build=build, batches=batches)
    write(directory / "arm.json", row)
    return row


def check_arm(directory, row, group, pair, arm, control, frozen):
    require((row["group"], row["pair"], row["arm"]) == (group, pair, arm)
            and len(row["batches"]) == {"D": 1, "Boot": 0, "B": 4}[group]
            and (row["build"] is None) == (group == "D")
            and row["start"] <= row["after_build"] <= row["end"], "wrong arm")
    if row["build"]:
        check_cold(directory, "compiler" if group == "B" else "boot", row["build"], frozen)
        require(row["after_build"] - row["start"] >= row["build"]["metrics"]["wall_ns"],
                "cold duration lost")
    last = row["after_build"]
    for i, batch in enumerate(row["batches"]):
        sdk = tools() if group == "D" else directory / "new/sdk"
        verify_batch(directory / f"batch{i}", sdk, control, CLI, linker(), batch)
        require(last <= batch[0]["start_ns"] < batch[-1]["end_ns"] <= row["end"], "batch overlap")
        last = batch[-1]["end_ns"]


def resources(measures):
    return dict(**{k: max(m[k] for m in measures) for k in
                   ("tree_peak_kib", "kernel_maxrss_kib", "max_gap_ns", "max_processes")},
                **{k: sum(m[k] for m in measures) for k in
                   ("user_ns", "sys_ns", "io_in_blocks", "io_out_blocks", "samples", "missed")})


def metrics(row):
    """Single and four-batch clocks are nested. Report separately, never add them."""
    if row["group"] == "D":
        for case in row["batches"][0]:
            yield case["case"], case["ns"], resources([case["metrics"]])
        return
    stages = [row["build"]["metrics"]]
    yield "cold", row["after_build"] - row["start"], resources(stages)
    for i, batch in enumerate(row["batches"], 1):
        commands = [case["metrics"] for case in batch]
        stages.extend(commands)
        end = batch[-1]["end_ns"]
        if i in (1, 4):
            yield f"cold_plus_{i}", end - row["start"], resources(stages)
        yield f"warm_{i}", end - batch[0]["start_ns"], resources(commands)


def results(rows, complete=True):
    data = defaultdict(list)
    for row in rows:
        for name, ns, usage in metrics(row):
            data[(row["group"], name)].append(dict(pair=row["pair"], arm=row["arm"], ns=ns, **usage))
    summary = {}
    for (group, name), samples in data.items():
        count = COUNTS[group] if complete else len(samples) // 2
        entry = {"wall": stats.paired([{k: r[k] for k in ("pair", "arm", "ns")}
                                       for r in samples], count)}
        for key in ("tree_peak_kib", "kernel_maxrss_kib"):
            entry[key] = stats.summarize({a: [r[key] for r in samples if r["arm"] == a]
                                          for a in "AB"}, unit="KiB")
        summary[group + "/" + name] = dict(**entry, observations=samples)
    if complete:
        require(len(rows) == 2 * sum(COUNTS.values()) and len(summary) == len(CASES) + 1 + 7,
                "missing measured workloads")
    return summary


def validate_pair(event, group, pair, attempt, previous, occupancy_mode="strict"):
    require(event["previous"] == previous and
            (event["group"], event["pair"], event["attempt"]) == (group, pair, attempt),
            "broken trial history")
    clean = occupancy.validate(event["window"], expected_mode=occupancy_mode)
    require(list(event["arms"]) == list(order(pair)) and event["eligible"] is clean,
            "missing arm or wrong eligibility")
    return clean


def label(group, pair, attempt):
    return f"{group}{pair:02d}-{attempt:03d}"


def replay(root, pin, full, occupancy_mode="strict"):
    frozen = pinned(root / "freeze.json", pin)
    require(identity(occupancy_mode) == frozen, "different preflight identity")
    control = reference()
    entries = sorted(root.glob("*/event.json"), key=lambda f: read(f)["serial"])
    require({d for d in root.iterdir() if d.is_dir()} == {f.parent for f in entries},
            "retained unfinished attempt; inspect before a fresh campaign")
    jobs, rows, excluded = schedule(), [], []
    previous, attempt, index, last, prior_end = pin, 1, 0, 0, 0
    for serial, path in enumerate(entries, 1):
        require(index < len(jobs), "unexpected extra pair")
        group, pair = jobs[index]
        event = read(path)
        require(event["serial"] == serial and path.parent.name == label(group, pair, attempt),
                "missing or repeated attempt")
        clean = validate_pair(event, group, pair, attempt, previous, occupancy_mode=occupancy_mode)
        report = event["window"]
        require(report["start_ns"] > prior_end, "window order")
        prior_end = report["end_ns"]
        begin = last
        for arm, arm_pin in event["arms"].items():
            directory = path.parent / arm
            row = pinned(directory / "arm.json", arm_pin)
            require(last < row["start"] < row["end"], "overlap or duplicate measurement")
            last = row["end"]
            if arm == order(pair)[0]:
                begin = row["start"]
            check_arm(directory, row, group, pair, arm, control, frozen)
            if clean:
                rows.append(row)
        require(last - begin <= report["end_ns"] - report["start_ns"] + 10000000
                and last - begin <= report["samples"] * report["max_gap_ns"], "observer coverage")
        previous = sha(path)
        if clean:
            index += 1
            attempt = 1
        else:
            excluded.append(path.parent.name)
            attempt += 1
    if full:
        require(index == len(jobs) and read(root / "complete.json") ==
                dict(freeze=pin, head=previous, attempts=len(entries)), "incomplete campaign")
    return dict(index=index, attempt=attempt, serial=len(entries), head=previous,
                excluded=excluded, rows=rows)


def note(*parts):
    print(time.strftime("%Y-%m-%dT%H:%M:%S%z"), *parts, flush=True)


def campaign(root, pin, occupancy_mode="strict"):
    frozen = pinned(root / "freeze.json", pin)
    require(not (root / "complete.json").exists(), "campaign already closed")
    control = reference()
    with occupancy.Window(root, mode=occupancy_mode) as window:
        state = replay(root, pin, False, occupancy_mode=occupancy_mode)
        previous, serial, attempt = state["head"], state["serial"], state["attempt"]
        for group, pair in schedule()[state["index"]:]:
            while True:
                require(identity(occupancy_mode) == frozen, "changed campaign identity")
                while not window.wait_idle():
                    note("waiting", group, pair)
                key = label(group, pair, attempt)
                note("start", key, order(pair))
                directory = root / key
                directory.mkdir()
                arms = {}
                window.start_pair()
                try:
                    for arm in order(pair):
                        row = run_arm(directory / arm, group, arm, pair, control)
                        arms[arm] = sha(directory / arm / "arm.json")
                        note(key, arm, round((row["end"] - row["start"]) / 1e9, 3))
                except BaseException as exc:
                    write(directory / "failure.json", dict(error=repr(exc), window=window.end_pair()))
                    raise
                report = window.end_pair()
                clean = occupancy.validate(report, expected_mode=occupancy_mode)
                serial += 1
                event = dict(previous=previous, serial=serial, group=group, pair=pair,
                             attempt=attempt, arms=arms, window=report, eligible=clean)
                write(directory / "event.json", event)
                previous = sha(directory / "event.json")
                note("accepted" if clean else "excluded", key, previous,
                     dict(peak_proc=round(report["peak_process_cores"], 3),
                          peak_ext=round(report["peak_external_cores"], 3),
                          conflicts=report["conflicts"][:2],
                          external_obs=len(report.get("external_observations", []))))
                require(identity(occupancy_mode) == frozen, "identity changed during trial")
                if clean:
                    attempt = 1
                    break
                attempt += 1
                if attempt > 3:
                    note("busy after repeated interference, retain all attempts")
                    return
        write(root / "complete.json", dict(freeze=pin, head=previous, attempts=serial))
        note("complete", sha(root / "complete.json"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=("freeze", "run", "verify", "cold"))
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--kind", choices=("compiler", "boot"))
    parser.add_argument("--pin")
    parser.add_argument("--seal")
    parser.add_argument("--pinned-cores", action="store_true",
                        help="Record external host load without excluding pairs on 20-core Spark.")
    args = parser.parse_args()
    root = local(args.root, plan() / "t04")
    cycle.disjoint(root, tools().parents[1], local(Path(os.environ["TMPDIR"]), plan()))
    require((args.phase == "cold") == bool(args.kind) and
            not (args.phase == "cold" and args.pinned_cores) and
            (args.phase in ("run", "verify")) == bool(args.pin) and
            (args.phase == "verify") == bool(args.seal), "wrong mode or missing pin")
    mode = "pinned-cores" if args.pinned_cores else "strict"
    if args.phase == "cold":
        cold(root, args.kind)
    elif args.phase == "freeze":
        frozen = identity(mode)
        root.mkdir()
        write(root / "freeze.json", frozen)
        print(sha(root / "freeze.json"))
    elif args.phase == "run":
        campaign(root, args.pin, occupancy_mode=mode)
    else:
        pinned(root / "complete.json", args.seal)
        state = replay(root, args.pin, True, occupancy_mode=mode)
        print(json.dumps(dict(schema=SCHEMA, occupancy_mode=mode, freeze=args.pin, seal=args.seal,
                              exclusions=state["excluded"], results=results(state["rows"])), indent=2))


if __name__ == "__main__":
    main()
