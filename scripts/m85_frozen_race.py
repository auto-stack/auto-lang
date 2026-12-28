#!/usr/bin/env python3
"""Build only the historical Windows compiler input for M8.5 Station C path 3.

Export the locked v0.6-M7 workspace from local Git objects. The current
checkout supplies no compiler inputs. The legacy manifest stays intact and
is checked using the tag's fingerprint and host-image algorithms.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import time

from m8_sdk_package import WINDOWS_TARGET, clean_output, is_link, native_target
from m7_bootstrap_verify import check_pe, sha

ROOT = Path(__file__).resolve().parents[1]
TAG = "v0.6-M7"
COMMIT = "ec0e41fe152cca8fbc3209c75c796025e41bdeee"
ROOTS = (".cargo", "Cargo.toml", "Cargo.lock", "crates", "tests", "vendor",
         "stdlib", "aac", "aav", "aa2r", "grammars")
BINARIES = ("prepare-gen1", "gen1-worker", "ace-aac-bridge")
LIBRARIES = ("ace_collections_runtime", "ace_typed_entry_runtime", "ac_text_runtime")


def require(condition, msg):
    if not condition:
        raise ValueError(f"m85.frozen-race/{msg}")


def git(*args):
    return subprocess.check_output(["git", "--no-replace-objects", "-c", "core.autocrlf=false",
                                    "-C", ROOT, *args], timeout=180)


def pinned_files():
    head = git("rev-parse", "--verify", f"refs/tags/{TAG}^{{commit}}").decode().strip()
    require(head == COMMIT, f"wrong-tag {head}")
    result = {}
    for item in git("ls-tree", "-rz", COMMIT, "--", *ROOTS).split(b"\0"):
        if not item:
            continue
        meta, raw = item.split(b"\t", 1)
        mode, kind, oid = meta.decode().split()
        name = raw.decode()
        require(kind == "blob" and mode in ("100644", "100755"), f"not-file {name}")
        require(not Path(name).anchor and "\\" not in name and ":" not in name and
                all(p not in ("", ".", "..") for p in name.split("/")), f"invalid-path {name}")
        result[name] = oid
    require(len({n.casefold() for n in result}) == len(result), "case-collision")
    return result


def sources(out, *, prepared=False):
    """Check the actual staged bytes against the original Git object IDs."""
    root = out / "source"
    expected = pinned_files()
    pending = [root]
    count = 0
    require(not is_link(root), "linked-source-root")
    while pending:
        for path in pending.pop().iterdir():
            require(not is_link(path), f"linked-source {path}")
            if path.is_dir():
                # The frozen typed runtime places its build tree here.
                if not (prepared and path == root / "target"):
                    pending.append(path)
                continue
            name = path.relative_to(root).as_posix()
            raw = path.read_bytes()
            header = f"blob {len(raw)}\0".encode()
            oid = hashlib.sha1(header + raw, usedforsecurity=False).hexdigest()
            require(expected.pop(name, None) == oid, f"changed-source {name}")
            count += 1
    require(not expected, f"missing-source {next(iter(expected), '')}")
    return {"tag": TAG, "commit": COMMIT, "files": count, "roots": list(ROOTS),
            "cargo_lock_sha256": sha(root / "Cargo.lock"),
            "tree": git("rev-parse", COMMIT + "^{tree}").decode().strip()}


def extract(out):
    clean_output(out)
    root = out / "source"
    root.mkdir()
    expected = pinned_files()
    archive = out / "source.tar"
    git("archive", "--format=tar", f"--output={archive}", COMMIT, "--", *ROOTS)
    with tarfile.open(archive, "r:") as stream:
        for member in stream:
            if member.isdir():
                continue
            require(member.isfile() and member.name in expected, f"unexpected-entry {member.name}")
            dst = root / member.name
            dst.parent.mkdir(exist_ok=True, parents=True)
            with stream.extractfile(member) as payload, dst.open("xb") as target:
                shutil.copyfileobj(payload, target)
    return sources(out)


def tools():
    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    paths = {"rustc": sysroot / "bin/rustc.exe", "cargo": sysroot / "bin/cargo.exe",
             "linker": sysroot / "lib/rustlib" / WINDOWS_TARGET / "bin/rust-lld.exe"}
    record = {}
    for tool, path in paths.items():
        require(path.is_absolute() and path.is_file() and not is_link(path), f"missing-tool {path}")
        record[tool] = {"path": str(path), "sha256": sha(path)}
    version = subprocess.check_output([paths["rustc"], "-vV"], text=True).splitlines()
    require(f"host: {WINDOWS_TARGET}" in version, "wrong-rustc-host")
    record["version"] = version
    return record


def build_env(out, toolchain):
    env = {k: v for k, v in os.environ.items()
           if not k.startswith(("AUTO_", "AAC", "ACE_", "A2X_", "RUSTC", "RUSTFLAGS", "CARGO_"))
           or k == "CARGO_HOME"}
    tmp = out / "tmp"
    tmp.mkdir(exist_ok=True)
    rustc = toolchain["rustc"]["path"]
    env.update(TEMP=str(tmp), TMP=str(tmp), TMPDIR=str(tmp),
               AUTO_PLAN_ARTIFACTS=str(out), AUTO_LANG_ROOT=str(out / "source"),
               RUSTC=rustc, RUSTC_WRAPPER="", RUST_MIN_STACK="16777216",
               CARGO_NET_OFFLINE="true", CARGO_TARGET_DIR=str(out / "target"),
               CARGO_BUILD_JOBS="4", ACE_FIXED_TEST_RUNTIME_MODE="prepare-debug",
               CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=toolchain["linker"]["path"],
               PATH=str(Path(rustc).parent) + os.pathsep + env["PATH"])
    return env


def run(out, env, label, args, stdin=None):
    log = out / (label + ".log")
    attempt = 1
    while log.exists():
        attempt += 1
        log = out / f"{label}.{attempt}.log"
    started = time.perf_counter()
    print(f"Starting {label}", flush=True)
    with log.open("xb") as stream:
        p = subprocess.run(args, input=stdin, cwd=out / "source", env=env, timeout=2400,
                           stdout=stream, stderr=subprocess.STDOUT)
    elapsed = time.perf_counter() - started
    print(f"{label} exit={p.returncode} wall={elapsed:.6f}s", flush=True)
    require(p.returncode == 0, f"{label}-failed see {log}")
    return {"command": list(map(str, args)), "elapsed_seconds": elapsed,
            "log": log.name, "log_sha256": sha(log)}


# Compiled only in the explicit preparation stage, with the frozen libraries.
# It reads the legacy fields as written. No new-mode manifest is synthesized.
CHECK = b"""
use ace_aac_gen1_conformance as old;
use std::{env, fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(env::args_os().nth(1).unwrap());
    let compiler = fs::read_to_string(root.join(old::COMPILE_MANIFEST)).unwrap();
    let lines: Vec<_> = compiler.lines().collect();
    assert_eq!(lines[0], old::compile_fingerprint().to_string());
    let digest = |name: &str| old::host_tool_digest(&fs::read(root.join(name)).unwrap()).unwrap().to_string();
    assert_eq!(lines[1], digest(old::COMPILE_EXE));
    let runtime = PathBuf::from(env::var_os("ACE_AAC_COLLECTIONS_LIB").unwrap());
    assert_eq!(lines[2], ace_native::collections_runtime::file_hash(&runtime).unwrap());
    let tools = fs::read_to_string(root.join(old::TOOLS_MANIFEST)).unwrap();
    let lines: Vec<_> = tools.lines().collect();
    assert_eq!(lines[1], digest(old::BRIDGE_EXE));
    assert_eq!(lines[4], digest(old::WORKER_EXE));
}
"""


def built_files(out):
    target = out / "target"
    result = {name: check_pe(target / "debug" / f"{name}.exe") for name in BINARIES}
    result["check"] = check_pe(out / "check.exe")
    for lib in LIBRARIES:
        path = target / "runtime-dev" / f"{lib}.lib"
        require(not is_link(path) and path.is_file(), f"missing-runtime {lib}")
        result[lib] = sha(path)
    return result


def native_paths(log):
    """Replay Cargo's native search directories for the standalone manifest reader."""
    paths = set()
    success = False
    for line in log.read_bytes().splitlines():
        if not line.startswith(b"{"):
            continue
        message = json.loads(line)
        if message.get("reason") == "build-finished":
            success = message["success"]
        if message.get("reason") != "build-script-executed":
            continue
        for value in message["linked_paths"]:
            if value.startswith("native="):
                path = Path(value.removeprefix("native="))
                require(path.is_absolute() and path.is_dir() and not is_link(path),
                        f"invalid-native-path {path}")
                paths.add(path)
    require(success and any((p / "windows.0.52.0.lib").is_file() for p in paths),
            "missing-cargo-native-libraries")
    return sorted(paths)


def build(out, *, resume=False):
    source = sources(out)
    toolchain = tools()
    env = build_env(out, toolchain)
    target = out / "target"
    require(not (out / "build.json").exists() and not (out / "gen1").exists(),
            "build-already-completed")
    if resume:
        # Only reuse the interrupted Cargo cache belonging to this exact export.
        # Both locked build commands still run and supply the new receipt.
        for path in (target, *target.rglob("*")):
            require(not is_link(path), f"linked-cache {path}")
        dep = target / "debug/prepare-gen1.d"
        require(dep.is_file() and str(out / "source/tests/aac-gen1/src") in dep.read_text(encoding="utf-8")
                and (out / "build-check.log").is_file(), "unrelated-build-cache")
    else:
        require(not target.exists() and not is_link(target), "expected-empty-target")
    cargo = [toolchain["cargo"]["path"], "build", "--offline", "--locked"]
    runtime = run(out, env, "runtime", [*cargo, "--profile", "runtime-dev",
                  "-p", "ace-collections-runtime", "-p", "ace-text-runtime", "-p", "ace-typed-entry-runtime"])
    compiler = run(out, env, "compiler", [*cargo, "--message-format=json-render-diagnostics",
                   "-p", "ace-aac-gen1-conformance", "-p", "ace-aac-bridge",
                   "--bin", "prepare-gen1", "--bin", "gen1-worker", "--bin", "ace-aac-bridge"])
    deps = out / "target/debug/deps"
    args = [env["RUSTC"], "--edition=2021", "--crate-name", "check_frozen", "-",
            "-L", f"dependency={deps}", "-C", f"linker={toolchain['linker']['path']}",
            "-C", "link-arg=/STACK:33554432", "-o", out / "check.exe"]
    for path in native_paths(out / compiler["log"]):
        args.extend(["-L", f"native={path}"])
    for lib in ("ace_aac_gen1_conformance", "ace_native"):
        matches = list(deps.glob(f"lib{lib}-*.rlib"))
        require(len(matches) == 1, f"ambiguous-crate {lib}")
        args.extend(["--extern", f"{lib}={matches[0]}"])
    check = run(out, env, "build-check", args, CHECK)
    require(source == sources(out) and toolchain == tools(), "changed-build-input")
    record = {"schema": "m85.frozen-race-build/1", "source": source, "toolchain": toolchain,
              "runtime": runtime, "compiler": compiler, "check": check,
              "check_source_sha256": hashlib.sha256(CHECK).hexdigest(), "artifacts": built_files(out)}
    with (out / "build.json").open("x", encoding="utf-8") as f:
        json.dump(record, f, indent=2)
    return record


def prepare(out):
    record = json.loads((out / "build.json").read_bytes())
    require(record["schema"] == "m85.frozen-race-build/1" and
            record["source"] == sources(out) and record["toolchain"] == tools() and
            record["check_source_sha256"] == hashlib.sha256(CHECK).hexdigest() and
            record["artifacts"] == built_files(out), "stale-build")
    env = build_env(out, record["toolchain"])
    debug = out / "target/debug"
    runtime = out / "target/runtime-dev"
    env.update(ACE_PREPARE_GEN1_COMPILE_ONLY="1",
               ACE_AAC_COLLECTIONS_LIB=str(runtime / "ace_collections_runtime.lib"),
               ACE_AAC_TEXT_LIB=str(runtime / "ac_text_runtime.lib"),
               ACE_AAC1053_BRIDGE=str(debug / "ace-aac-bridge.exe"),
               ACE_AAC1053_WORKER=str(debug / "gen1-worker.exe"))
    gen1 = out / "gen1"
    require(not gen1.exists() and not is_link(gen1), "expected-new-gen1")
    stages = [run(out, env, "prepare-gen1", [debug / "prepare-gen1.exe", gen1])]
    compiler = gen1 / "aac1053-compile.exe"
    digest = check_pe(compiler)
    lines = (gen1 / "compile.manifest").read_text(encoding="utf-8").splitlines()
    args = ("--edition 2021 -C link-arg=/STACK:16777216 -C opt-level=1 "
            "-C debug-assertions=yes -C overflow-checks=yes")
    require(lines[3:] == [*record["toolchain"]["version"], f"rustc_args={args}"],
            "historical-mode-mismatch")
    declared = (gen1 / "tools.manifest").read_text(encoding="utf-8").splitlines()
    require(len(declared) == 6, "missing-support-tools")
    for offset, name in ((0, "ace-aac-bridge"), (3, "gen1-worker")):
        require(declared[offset] == name and Path(declared[offset + 2]) == debug / (name + ".exe")
                and check_pe(gen1 / (name + ".exe")) == record["artifacts"][name],
                f"wrong-tool {name}")
    stages.append(run(out, env, "check-legacy-manifests", [out / "check.exe", gen1]))
    identity = out / "frontend-id.txt"
    env.update(AAC1047_HIR="frontend-id", AAC1047_OUTPUT=str(identity))
    stages.append(run(out, env, "frontend-id", [compiler]))
    require(identity.read_bytes() == b"handwritten-auto-av\nhandwritten\n", "wrong-frozen-frontend")
    require(check_pe(compiler) == digest and record["source"] == sources(out, prepared=True)
            and record["toolchain"] == tools() and record["artifacts"] == built_files(out),
            "changed-during-preparation")
    result = {"schema": "m85.frozen-race-input/1", "seed_kind": "frozen_race_source_tag",
              "tag": TAG, "commit": COMMIT, "target": WINDOWS_TARGET,
              "build_sha256": sha(out / "build.json"), "source": record["source"],
              "historical_aac_sha256": digest, "historical_aac": str(compiler),
              "seed_digest": hashlib.sha256(f"{TAG}:{COMMIT}:{digest}".encode()).hexdigest(),
              "compile_manifest_sha256": sha(gen1 / "compile.manifest"),
              "tools_manifest_sha256": sha(gen1 / "tools.manifest"),
              "frontend": identity.read_text(encoding="utf-8").splitlines(),
              "runtime_target": str(out / "source/target"), "stages": stages}
    with (out / "frozen-race.json").open("x", encoding="utf-8") as f:
        json.dump(result, f, indent=2)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--stage", choices=["extract", "build", "prepare", "all"], default="all")
    parser.add_argument("--resume-build", action="store_true",
                        help="rerun both locked Cargo builds after a manifest-reader build failure")
    args = parser.parse_args()
    if args.resume_build and args.stage != "build":
        parser.error("--resume-build requires --stage build")
    require(native_target() == WINDOWS_TARGET, "wrong-host")
    out = args.out.absolute()
    require(not any(is_link(p) or (p / ".git").exists() for p in (out, *out.parents)),
            "invalid-output")
    for stage in (extract, build, prepare):
        if args.stage in ("all", stage.__name__):
            result = build(out, resume=True) if args.resume_build else stage(out)
            print(json.dumps(result, sort_keys=True), flush=True)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, KeyError, subprocess.SubprocessError, tarfile.TarError) as error:
        sys.exit(str(error))
