"""Explicit Windows integration lane. Run and compare the two raw PE fixed points."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import time

from m8_sdk_package import WINDOWS_TARGET, inspect_pe_x64, is_link

COMPILER = "aac1053-compile.exe"
TARGET = "windows-x64-msvc"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def physical_file(path):
    require(path.is_file() and not any(is_link(p) for p in (path, *path.parents)),
            f"missing or linked input {path}")
    return path


def check_pe(path):
    physical_file(path)
    require(inspect_pe_x64(path.read_bytes())["valid"], f"expected PE32+ AMD64 at {path}")
    return sha(path)


def blake3(gen_next, path):
    """Only the caller-selected generation driver hashes retained materials."""
    result = subprocess.run([gen_next, "--blake3", physical_file(path)],
                            capture_output=True, check=True, timeout=60)
    digest = result.stdout.decode("ascii").strip()
    require(re.fullmatch(r"[0-9a-f]{64}", digest), f"invalid BLAKE3 for {path}")
    return digest


# The independent Rust boot_oracle folds grammar_id and the three counts into
# the exit. Pin its result to the inputs, never to an exit from a child receipt.
def expected_boot_exit(repo_root):
    grammar = physical_file(repo_root / "grammars/auto-source.at")
    lock = physical_file(repo_root / "tests/aac-syntax/fixtures/aace-frontend/profiles.locked.json")
    profiles = [p for p in json.loads(lock.read_bytes())["profiles"] if p["config"] == "aac"]
    require(len(profiles) == 1, "expected a single locked AAC profile")
    profile = profiles[0]
    require(sha(grammar) == profile["grammar_source_sha256"] ==
            "e9b142d0f4cd9ad55e511b8a08ec8f8882843a96ca6e4160fb10ef8547eb5dc3",
            "unexpected Boot grammar source")
    require(profile["grammar_id"] == "281b2a67c3e787674b14daa71485a168dac590ea673e988f306eb9a9e847c23b"
            and (profile["n_tokens"], profile["n_rules"], profile["n_fields"]) == (125, 488, 182),
            "unexpected Boot grammar profile")
    return 1128033384


def check_boot_validation(validation, repo_root):
    require(validation == f"boot-exit={expected_boot_exit(repo_root)}", "wrong Windows Boot reduction")


def smoke_digest(gen_next, folder):
    require(physical_file(folder / "main.at").read_bytes() == b"fn main() int { return 42 }\n",
            f"unexpected smoke input in {folder}")
    return blake3(gen_next, folder / "s.abc")


def execute(argv, log, timeout):
    started = time.monotonic()
    with log.open("xb") as stream:
        result = subprocess.run(argv, stdout=stream, stderr=subprocess.STDOUT, timeout=timeout)
    elapsed = time.monotonic() - started
    require(result.returncode == 0, f"{argv[0]} exited {result.returncode}, see {log}")
    return elapsed


def audit_child(directory, entry, generation, *, gen_next, parent, seed=None, seed_sha=None):
    record = json.loads(physical_file(directory / "generation.manifest").read_bytes())
    image = COMPILER if entry == "compiler" else f"aac1054-gen{generation}.exe"
    require(record["schema"] == "aac-gen-next/1" and record["target"] == TARGET
            and record["entry"] == entry and record["child_exe"] == image
            and record["frontend_mode"] == "generated-auto-av"
            and type(record["handwritten_syntax_files"]) is int
            and record["handwritten_syntax_files"] == 0, f"foreign generation in {directory}")
    exe, abc = directory / image, directory / "s.abc"
    require(check_pe(exe) == record["image_sha256"] and exe.stat().st_size == record["image_bytes"]
            and sha(physical_file(abc)) == record["s_abc_sha256"]
            and abc.stat().st_size == record["s_abc_bytes"]
            and blake3(gen_next, exe) == record["image_blake3"]
            and blake3(gen_next, abc) == record["s_abc_blake3"], f"changed output in {directory}")
    require((seed is None) == (seed_sha is None), "missing recovery parent or digest")
    # Both frozen S entrypoints route through NativeCollections. gen-next
    # hashes the first actual link library, not the scalar-trap support file.
    runtime = Path(os.environ.get("ACE_AAC_COLLECTIONS_LIB", ""))
    require(runtime.is_absolute(), "ACE_AAC_COLLECTIONS_LIB must name an absolute runtime library")
    require(blake3(gen_next, seed or parent / COMPILER) == record["parent_compiler_digest"]
            and blake3(gen_next, parent / "ace-aac-bridge.exe") == record["bridge_digest"]
            and blake3(gen_next, runtime) == record["runtime_identity"],
            f"wrong parent or native services in {directory}")
    validation = record["validation"]
    if entry == "compiler":
        observed = smoke_digest(gen_next, directory / "compiler-smoke")
        require(validation == f"compiler-smoke={observed}", "changed compiler smoke")
    else:
        check_boot_validation(validation, Path(__file__).resolve().parent.parent)
    if seed_sha is None:
        require("recovery_seed" not in record, "unexpected recovery path")
    else:
        evidence = record["recovery_seed"]
        require(evidence["sha256"] == seed_sha == check_pe(seed) and evidence["target"] == TARGET
                and evidence["purpose"] == "recovery-compiler" and evidence["smoke_result"] == 42
                and evidence["smoke_abc_blake3"] == smoke_digest(gen_next, directory / "seed-smoke")
                and evidence["cache_enabled"] is False, "unbound recovery parent")
    # gen-next writes a native consumer manifest as well as the JSON receipt.
    # Bind it to the exact compiler/Boot, parent, services and observed smoke.
    name = "compile.manifest" if entry == "compiler" else f"gen{generation}.manifest"
    lines = physical_file(directory / name).read_text(encoding="utf-8").splitlines()
    require(len(lines) == 18
            and lines[1:5] == [record[k] for k in ("image_blake3", "parent_compiler_digest",
                                                   "bridge_digest", "runtime_identity")]
            and lines[6:9] == [validation, "bridge-source=" + record["source_digest"],
                               "bridge-grammar=" + record["grammar_digest"]]
            and lines[10] == "bridge-stdlib=" + record["stdlib_digest"]
            and lines[12:] == ["abc=" + record["s_abc_blake3"], "target=" + TARGET,
                                "abc-sha256=" + record["s_abc_sha256"],
                                "image-sha256=" + record["image_sha256"],
                                "frontend_mode=generated-auto-av", "handwritten_syntax_files=0"],
            f"wrong native manifest in {directory}")
    return record


def compare(children):
    for entry in ("compiler", "boot"):
        second, third = (children[f"gen{n}-{entry}"] for n in (2, 3))
        for key in ("image_sha256", "s_abc_sha256", "validation", "source_digest",
                    "grammar_digest", "stdlib_digest", "runtime_identity", "bridge_digest"):
            require(second[key] == third[key], f"{entry} Gen2/Gen3 mismatch in {key}")
        require(third["parent_compiler_digest"] == children["gen2-compiler"]["image_blake3"],
                f"wrong Gen3 {entry} parent")


def run(gen_next, gen1, out, seed=None, seed_sha=None):
    gen_next, gen1, out = map(Path.absolute, (gen_next, gen1, out))
    require(os.name == "nt", "Windows verification requires a Windows host")
    exe_sha = check_pe(gen_next)
    require((seed is None) == (seed_sha is None), "seed and a pinned SHA-256 must be supplied together")
    if seed is not None:
        seed = seed.absolute()
        require(check_pe(seed) == seed_sha, "recovery seed mismatch")
    else:
        manifest = (gen1 / "compile.manifest").read_text().splitlines()
        require(all(k in manifest for k in ("mode=release", "format=gen1-compile-manifest/3",
                    f"target={WINDOWS_TARGET}", f"execution_target={WINDOWS_TARGET}")),
                "expected public Windows Gen1 release")
        seed_sha = check_pe(gen1 / COMPILER)
    out.mkdir(parents=True, exist_ok=False)
    children = {}
    for generation in (2, 3):
        parent = gen1 if generation == 2 else out / "gen2-compiler"
        recovery = seed is not None and generation == 2
        for entry in ("compiler", "boot"):
            name = f"gen{generation}-{entry}"
            child = out / name
            argv = [gen_next, "--target", TARGET, "--no-cache"]
            if recovery:
                argv.extend(["--recovery-seed", seed, "--seed-sha256", seed_sha])
            if entry == "compiler":
                argv.append("--compiler-entry")
            argv.extend([parent, child, "4200"])
            print(f"building {child}", flush=True)
            elapsed = execute(argv, out / f"{name}.log", 4350)
            item = audit_child(child, entry, generation, gen_next=gen_next, parent=parent,
                               seed=seed if recovery else None, seed_sha=seed_sha if recovery else None)
            item["wall_seconds"] = elapsed
            children[name] = item
    compare(children)
    require(check_pe(gen_next) == exe_sha and check_pe(seed or gen1 / COMPILER) == seed_sha,
            "tool or parent changed during verification")
    result = dict(schema="m85.windows-pe-bootstrap/1", target=WINDOWS_TARGET,
                  gen_next_sha256=exe_sha, parent_sha256=seed_sha, children=children)
    (out / "windows-bootstrap.json").write_text(json.dumps(result, indent=2), encoding="utf-8")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", choices=[WINDOWS_TARGET], required=True)
    parser.add_argument("--gen-next", type=Path, required=True)
    parser.add_argument("--gen1", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    run(args.gen_next, args.gen1, args.out)


if __name__ == "__main__":
    main()
