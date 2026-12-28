"""Opt-in Spark diagnostic. Run --phase prepare first in a new campaign.
Run --phase timing in a quiet window (A/A then AB/BA). Diagnostics:
micro-build, micro, witness, sample, mir, f14, no-template, verify,
compare. Each phase visits both arms. Use a fresh campaign for replays.
Commands and process measurements retain PLAN-1481's Sample contract.
"""
import argparse
import fcntl
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "gen1-cycle"))
import cycle
import configs
import identity
import paired
from account import check_native
from cycle import CASES, Sample, append, read, require, sha
from processes import check, controls, watch
import summary
from instances import instances
import micro
from profile_gen1 import profile


def load(path):
    return json.loads(path.read_text())


def prepare(args):
    args.root.mkdir(mode=0o700)
    suite = cycle.Suite(args)
    origins = {}
    for arm in args.pair:
        sample = configs.Trial(suite, arm, "hotspots")
        sample.prepare_arm(sample.dir / "cache", cold=True, detail=True)
        sample.finish()
        (args.root / arm).mkdir()
        origins[arm] = dict(directory=sample.dir.name, run_id=sample.row["id"],
                            pid=sample.row["steps"][0]["pid"], pin=sample.row["pin"],
                            sha256=sample.row["elf"]["sha256"],
                            native_sha256=sha(sample.dir / "native.json"),
                            receipt_sha256=sha(sample.dest / identity.RECEIPT))
    require(origins["A"]["sha256"] != origins["B"]["sha256"], "identical compilers")
    (args.root / "origin.json").write_text(json.dumps(origins))


def reopen(args, arm):
    manifest = load(args.root / "manifest.json")
    origin = load(args.root / "origin.json")[arm]
    require(manifest["commit"] == args.commit and manifest["compile_fingerprint"] == args.fingerprint
            and tuple(manifest["cases"]) == CASES == summary.CASES and manifest["pair"] == args.pair,
            "wrong source or workload")
    for path, digest in manifest["files_sha256"].items():
        require(sha(Path(path)) == digest, f"stale dependency: {path}")
    prepared = args.root / origin["directory"]
    require(prepared.resolve(strict=True).parent == args.root, "wrong preparation directory")
    dest = prepared / "debug"
    path = dest / "preparation.receipt.json"
    require(sha(path) == origin["receipt_sha256"]
            and sha(prepared / "native.json") == origin["native_sha256"], "stale trace or receipt")
    r, trace = load(path), load(prepared / "native.json")
    direct = r["generation_details"]["direct_ac"]
    check_native(trace, origin["run_id"], origin["pid"], direct)
    identity.verify(r, *configs.ARMS[arm], args.fingerprint)
    isa = trace["isa"]
    require((isa["opt_level"], isa["regalloc_algorithm"]) == configs.ARMS[arm]
            and isa["is_pic"] is False, "unexpected configuration")
    env = {k: v for k, v in os.environ.items()
           if not k.startswith(("ACE_GEN1_", "AAC", "A2X_RT_", "ACE_PREPARE_"))}
    env[identity.PIN] = origin["pin"]
    admitted = json.loads(subprocess.check_output([args.launcher, "--admit", dest], env=env))
    exe = Path(admitted["exe"])
    require(admitted["closure"] == direct["closure_compare"] and admitted["closure"]["ok"] is True
            and admitted["fingerprint"] == args.fingerprint and admitted["key"] == r["key"]
            and admitted["native_id"] == origin["pin"].split(":")[0]
            and admitted["frontend_mode"] == "generated-auto-av" and admitted["handwritten_syntax_files"] == 0
            and admitted["elf"] == direct["elf_blake3"] == r["compiler_digest"]
            and exe == dest / identity.COMPILER and sha(exe) == origin["sha256"], "wrong closure or executable")
    return SimpleNamespace(root=args.root / arm, env=env, tag=manifest["tag"] + "-" + arm,
                           commit=args.commit, dest=dest, exe=exe, sha256=origin["sha256"],
                           trace=trace, abc={}, launcher=args.launcher, arm=arm, receipt=r)


def verify(suite):
    for case in CASES:
        sample = Sample(suite, "debug", "verify-" + case)
        sample.bind(suite.dest)
        for kind in ("compile", "worker"):
            with watch(suite.exe) as seen:
                sample.observe(case, kind, trace=kind == "worker")
            step = sample.row["steps"][-1]
            check(list(seen.values()), seen, step["pid"], suite.sha256, 1)
            step["gen1"] = list(seen.values())
            if case == "43" and kind == "compile":
                controls(seen, step["pid"], suite.sha256, sha(suite.dest / "gen1-worker.exe"))
        direct, worker = sample.row["observations"]
        for field in ("report", "value", "outcome", "abc_blake3"):
            require(direct[field] == worker[field], f"{case}: mismatch {field}")
        sample.finish()

    sample = Sample(suite, "debug", "events")
    sample.bind(suite.dest)
    with watch(suite.exe) as seen:
        sample.project("events")
    events, = sample.row["projects"]
    # project_samples consumes the original per-case AV cells and diagnostic oracles.
    names = [name for name, _ in summary.project_samples(sample.row, events)]
    step, = sample.row["steps"]
    check(list(seen.values()), seen, step["pid"], suite.sha256, len(names))
    step["gen1"] = [dict(child, scenario=name) for child, name in zip(seen.values(), names)]
    sample.finish()
    # This direct AC control does not execute Gen1. Keep its denominator separate.
    native = Sample(suite, "debug", "native")
    native.project("native")
    controls_native = [n for n, _ in summary.project_samples(native.row, native.row["projects"][0])]
    native.finish()
    print(json.dumps({"native": controls_native, "direct_and_worker": CASES, "events": names, "excluded": [],
                      "rejected": ["wrong Gen1 PID", "wrong Gen1 ELF"]}))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("launcher", type=Path)
    parser.add_argument("fingerprint")
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--campaign", default="hotspots")
    parser.add_argument("--phase", choices=["prepare", "verify", "f14", "no-template",
                        "sample", "witness", "micro-build", "micro", "mir", "timing", "compare"], default="verify")
    parser.set_defaults(suite="configs", pair="AB", round=0)
    args = parser.parse_args()
    repo, p = Path.cwd(), args.root
    branch = re.fullmatch(r"plan-(\d+)-dev", read("git", "branch", "--show-current"))
    require(branch and (repo / ".git").is_file()
            and repo == repo.parents[2] / ".wt" / f"lang-{branch[1]}" / "auto-lang"
            and "DGX_Spark" in Path("/sys/class/dmi/id/product_name").read_text(), "wrong worktree")
    require(p.is_absolute() and p.resolve(strict=True) == p == Path(os.environ["AUTO_PLAN_ARTIFACTS"])
            and p == repo.parents[2] / "plan-artifacts" / f"plan-{branch[1]}"
            and re.fullmatch("[A-Za-z0-9_-]+", args.campaign), "wrong campaign root")
    require(not os.getenv("CARGO_TARGET_DIR") and not read("git", "status", "--porcelain"),
            "dirty worktree or nonlocal target")
    args.commit = read("git", "rev-parse", "HEAD")
    args.root = p / args.campaign
    require(args.root.resolve() == args.root, "linked campaign root")
    with (p / "cycle.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        try:
            if args.phase == "prepare":
                prepare(args)
            else:
                arms = [reopen(args, name) for name in args.pair]
                if args.phase == "timing":
                    paired.timing(*arms)
                elif args.phase == "compare":
                    paired.compare(*arms)
                else:
                    for arm in arms:
                        if args.phase in ("f14", "no-template"):
                            instances(arm, args.phase)
                        elif args.phase in ("sample", "witness"):
                            profile(arm, args.phase)
                        else:
                            {"verify": verify, "micro-build": micro.prepare, "micro": micro.measure,
                             "mir": micro.units}[args.phase](arm)
            require(args.commit == read("git", "rev-parse", "HEAD")
                    and not read("git", "status", "--porcelain"), "source changed")
        except BaseException as exc:
            append(p / "hotspot-failures.jsonl", dict(error=repr(exc), phase=args.phase,
                                                       campaign=args.campaign, time_ns=cycle.now()))
            raise


if __name__ == "__main__":
    main()
