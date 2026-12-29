#!/usr/bin/env python3
"""M8.5, Windows path 2. Keep snapshot production separate from zero-seed recovery.

Prepare checked inputs with prepare_m7_aa2r_closure --hirs-only. Only "prepare"
uses an existing AA2R, admitted by binary hash. Transfer the resulting seed and
independently pin its manifest digest for "build" and "verify". The latter
commands never invoke the producer, the RACE compiler or an Auto installation.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import tomllib

import m8_sdk_package as sdk

ROOT = Path(__file__).resolve().parents[1]
LOCKED = ROOT / "tests/aac-syntax/fixtures/aace-frontend"
COMPONENTS = ("aa2r", "aav", "autoparser", "aac")
CRATES = tuple(f"{name}_recovered" for name in COMPONENTS)
SAMPLES = (14, 257, 43, 17)
INPUT_FILES = {
    "sources.sha256", "fixtures/semantic_negative.at", "fixtures/closure_42.abc",
    "fixtures/age_counter.abc", "fixtures/cte_forbidden_import.abc",
    *(f"fixtures/case_{value}.at" for value in SAMPLES),
    *(f"hirs/{name}-closure.hir" for name in COMPONENTS),
}
STACK = 32 * 1024 * 1024
SCHEMA = "m85.aa2r-windows-seed/1"
MANIFEST = "snapshot.json"


def require(ok, message):
    if not ok:
        raise ValueError(f"m85.seed/{message}")


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(path, data):
    with path.open("x", encoding="utf-8", newline="\n") as f:
        json.dump(data, f, sort_keys=True, indent=2)
        f.write("\n")


def files(root):
    """Physical files only. Never descend into Windows reparse points."""
    require(root.is_dir() and not sdk.is_link(root), f"bad-directory {root}")
    result = {}
    pending = [root]
    while pending:
        for p in pending.pop().iterdir():
            require(not sdk.is_link(p), f"linked-member {p}")
            if p.is_dir():
                pending.append(p)
            else:
                require(p.is_file(), f"non-file {p}")
                result[p.relative_to(root).as_posix()] = sha(p)
    return result


def check_sources(inputs):
    parser = Path(os.environ.get("AUTO_PARSER_AUTO_DIR", ROOT.parent / "auto-parser/bootstrap/auto-parser-auto"))
    records = {}
    for row in (inputs / "sources.sha256").read_text(encoding="utf-8").splitlines():
        digest, name = row.split("  ", 1)
        require(name not in records and not Path(name).anchor and ".." not in Path(name).parts,
                f"invalid-source {name}")
        path = parser / name.split("/", 1)[1] if name.startswith("auto-parser-auto/") else ROOT / name
        require(not sdk.is_link(path) and sha(path) == digest, f"stale-source {name}")
        records[name] = digest
    require({"Cargo.lock", "aa2r/driver/aa2r_main.at", "aav/driver/aav_main.at",
             "auto-parser-auto/grammar_frontend_gen.at", "tests/aac-syntax/semantic_driver.at",
             "crates/av/examples/prepare_m7_aa2r_closure_native.rs",
             "tests/aac-syntax/src/platform_signatures.rs",
             "crates/av-core/src/platform_io.rs",
             "crates/core/src/source/platform_io.rs"} <= records.keys(),
            "missing-source")
    return records


def pe(path):
    data = path.read_bytes()
    require(sdk.inspect_pe_x64(data)["valid"], f"not-native-pe {path}")
    header, = struct.unpack_from("<I", data, 60)
    reserve, = struct.unpack_from("<Q", data, header + 24 + 72)
    return {"sha256": hashlib.sha256(data).hexdigest(), "stack_reserve": reserve}


def run(argv, cwd, env, *, executable=None, expected=0):
    started = time.perf_counter()
    p = subprocess.run(argv, executable=executable, cwd=cwd, env=env,
                       capture_output=True, timeout=900)
    print(f"{Path(argv[0]).name} {argv[1:2]} exit={p.returncode} "
          f"wall={time.perf_counter() - started:.6f}s", flush=True)
    require(p.returncode == expected,
            f"command-failed {argv} rc={p.returncode} stdout={p.stdout[-500:]!r} stderr={p.stderr[-500:]!r}")
    return p.stdout


def check_crate(root, name, hir):
    crate = name + "_recovered"
    actual = files(root)
    manifest = json.loads((root / "aa2r.manifest.json").read_bytes())
    require(manifest["schema"] == "aa2r.project-manifest/1" and
            manifest["emitter"] == "aa2r-pure-auto/1" and manifest["package"] == crate and
            manifest["offline_zero_external_deps"] is True and
            manifest["input_hir_sha256"] == sha(hir), f"wrong-input {name}")
    declared = {item["path"]: item["sha256"] for item in manifest["files"]}
    require(len(declared) == len(manifest["files"]) and
            {"Cargo.toml", "src/main.rs", "src/aa2r_rt.rs"} <= declared.keys() and
            all(k == "Cargo.toml" or (k.startswith("src/") and k.endswith(".rs")) for k in declared),
            f"invalid-layout {name}")
    require({**declared, "aa2r.manifest.json": actual["aa2r.manifest.json"]} == actual,
            f"member-mismatch {name}")
    return actual


def emit(exe, hirs, workspace, env, *, bootstrap=False):
    results = {}
    for name in COMPONENTS:
        crate = name + "_recovered"
        hir = hirs / f"{name}-closure.hir"
        # Only the admitted legacy producer has a 64-byte token limit. Give
        # it a short argv[0] and relative names, with the exact exe selected
        # by absolute lpApplicationName. Recovered AA2R must handle long paths.
        if bootstrap:
            argv = [exe.name, "emit", "../hirs/" + hir.name, crate]
        else:
            argv = [str(exe), "emit", hir.as_posix(), (workspace / crate).as_posix()]
        stdout = run(argv, workspace, env, executable=exe)
        hashes = check_crate(workspace / crate, name, hir)
        require(stdout.startswith(f"OK emitted package={crate} ".encode()) and
                stdout.strip().endswith(hashes["aa2r.manifest.json"].encode()), f"wrong-emission {name}")
        results[crate] = hashes
    require(sum(map(len, results.values())) == 120, "expected-120-emitted-files")
    return results


def prepare(inputs, bootstrap, bootstrap_sha256, seed):
    require(not sdk.is_link(bootstrap) and pe(bootstrap)["sha256"] == bootstrap_sha256,
            "wrong-bootstrap")
    source_files = files(inputs)
    records = check_sources(inputs)
    require(set(source_files) == INPUT_FILES, "wrong-input-layout")
    require(not seed.resolve().is_relative_to(inputs.resolve()), "seed-inside-inputs")
    seed = sdk.clean_output(seed)
    for subdir in ("hirs", "fixtures"):
        shutil.copytree(inputs / subdir, seed / subdir)
    shutil.copyfile(inputs / "sources.sha256", seed / "sources.sha256")
    require(files(seed) == source_files, "changed-inputs")
    workspace = seed / "workspace"
    workspace.mkdir()
    emit(bootstrap, seed / "hirs", workspace, os.environ.copy(), bootstrap=True)
    cargo = '[workspace]\nresolver = "2"\nmembers = ' + json.dumps(CRATES) + "\n"
    (workspace / "Cargo.toml").write_bytes(cargo.encode())
    run(["cargo", "generate-lockfile", "--offline"], workspace, {**os.environ, "CARGO_NET_OFFLINE": "true"})
    check_sources(seed)
    payload = {"schema": SCHEMA, "target": sdk.WINDOWS_TARGET, "files": files(seed),
               "sources_count": len(records), "producer_sha256": bootstrap_sha256}
    save(seed / MANIFEST, payload)
    digest = sha(seed / MANIFEST)
    info = admit(seed, digest)
    return {"manifest_digest": digest, **info}


def admit(seed, digest):
    from m8_c1_three_path_recovery import admit_seed_snapshot
    require(isinstance(digest, str) and len(digest) == 64, "invalid-pin")
    actual = files(seed)
    require(actual.pop(MANIFEST, None) == digest, "manifest-digest-mismatch")
    manifest = json.loads((seed / MANIFEST).read_bytes())
    require(manifest["schema"] == SCHEMA and manifest["target"] == sdk.WINDOWS_TARGET,
            "wrong-target-or-schema")
    require(actual == manifest["files"], "tampered-seed")
    require({k for k in actual if not k.startswith("workspace/")} == INPUT_FILES,
            "wrong-input-layout")
    workspace = seed / "workspace"
    info = admit_seed_snapshot(seed)
    lock = tomllib.loads((workspace / "Cargo.lock").read_text(encoding="utf-8"))
    require(sorted(lock["package"], key=lambda p: p["name"]) ==
            [{"name": n, "version": "0.1.0"} for n in sorted(CRATES)], "foreign-dependency")
    require(info["workspace_files_count"] == 122 and len(files(workspace)) == 122,
            "incomplete-workspace")
    for name in COMPONENTS:
        check_crate(workspace / f"{name}_recovered", name, seed / "hirs" / f"{name}-closure.hir")
    return info


def clean_env(out, *, cargo):
    windows = Path(os.environ["SystemRoot"])
    paths = [windows / "System32", windows]
    if cargo:
        paths.insert(0, Path(shutil.which("cargo.exe")).parent)
    forbidden = {"auto", "aac", "aav", "aa2r", "aac1053-compile", "auto-parser-auto", *CRATES}
    for folder in paths:
        for p in folder.iterdir():
            require(p.stem.lower() not in forbidden or not p.is_file(), f"auto-on-path {p}")
    env = {k: os.environ[k] for k in ("SystemRoot", "SystemDrive", "WINDIR", "ComSpec",
                                      "ProgramFiles", "ProgramFiles(x86)", "ProgramData",
                                      "USERPROFILE", "LOCALAPPDATA", "APPDATA", "RUSTUP_HOME",
                                      "RUSTUP_TOOLCHAIN") if k in os.environ}
    tmp = out / "tmp"
    tmp.mkdir(exist_ok=True)
    env.update(PATH=os.pathsep.join(map(str, paths)), TEMP=str(tmp), TMP=str(tmp), TMPDIR=str(tmp))
    if cargo:
        # Rust source locations and PDB records must not pin a relocated SDK to
        # the machine that built it. The encoded form also preserves spaces.
        flags = [f"-Clink-arg=/STACK:{STACK}", "-Cdebuginfo=0", "-Clink-arg=/DEBUG:NONE"]
        for base, alias in ((Path.home(), "/home/build"), (out, "/workspace")):
            for prefix in dict.fromkeys((str(base), base.as_posix())):
                flags.append(f"--remap-path-prefix={prefix}={alias}")
        env.update(CARGO_TARGET_DIR=str(out / "target"), CARGO_HOME=str(out / "cargo-home"),
                   CARGO_NET_OFFLINE="true", CARGO_BUILD_JOBS="4", RUSTC_WRAPPER="",
                   CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags))
    return env


def binaries(out):
    result = {}
    for crate in CRATES:
        path = out / "target/release" / (crate + ".exe")
        require(not any(sdk.is_link(p) for p in (path, *path.parents)), f"linked-binary {path}")
        metadata = pe(path)
        require(metadata["stack_reserve"] == STACK, f"wrong-stack {path} {metadata}")
        result[crate] = metadata
    return result


def build(seed, digest, out):
    """Rebuild only the sealed Rust workspace in a fresh offline location."""
    info = admit(seed, digest)
    require(not out.resolve().is_relative_to(seed.resolve()), "build-inside-seed")
    out = sdk.clean_output(out)
    workspace = out / "workspace"
    shutil.copytree(seed / "workspace", workspace)
    require(files(workspace) == files(seed / "workspace"), "relocation-mismatch")
    env = clean_env(out, cargo=True)
    rustc = run(["rustc", "-vV"], workspace, env).decode().splitlines()
    require(f"host: {sdk.WINDOWS_TARGET}" in rustc, "wrong-rust-host")
    command = ["cargo", "build", "--offline", "--locked", "--release"]
    started = time.perf_counter()
    with (out / "build.log").open("xb") as log:
        status = subprocess.run(command, env=env, cwd=workspace, stdout=log,
                                stderr=subprocess.STDOUT, timeout=1800)
    elapsed = time.perf_counter() - started
    require(status.returncode == 0, f"cargo-build-failed rc={status.returncode} see {out / 'build.log'}")
    require(admit(seed, digest) == info and files(workspace) == files(seed / "workspace"),
            "changed-workspace")
    record = {"schema": "m85.aa2r-windows-build/1", "target": sdk.WINDOWS_TARGET,
              "manifest_digest": digest, "snapshot": info, "binaries": binaries(out),
              "command": command, "rustc": rustc, "minimal_path": env["PATH"],
              "stack_flags": env["CARGO_ENCODED_RUSTFLAGS"].split("\x1f"),
              "build_log_sha256": sha(out / "build.log"), "elapsed_seconds": elapsed}
    save(out / "build.json", record)
    return record


def verify_frontend(exe, folder, env):
    """The same oracles apply to fresh output and to retained evidence (env=None)."""
    from m8_c1_three_path_recovery import parse_emitted_frontend_modules
    if env is not None:
        folder.mkdir()
    profiles = json.loads((LOCKED / "profiles.locked.json").read_bytes())["profiles"]
    require({r["config"] for r in profiles} == {"scalar", "auto", "auto-plain", "aac",
            "config-document", "age-h0", "age-component", "age-package"} and len(profiles) == 8,
            "wrong-profiles")
    results = {}
    for profile in profiles:
        label = profile["config"]
        request, response = folder / (label + ".req"), folder / (label + ".txt")
        grammar = ROOT / "grammars/auto-source.at"
        require(sha(grammar) == profile["grammar_source_sha256"], f"stale-grammar {label}")
        body = f"PROFILE:{profile['profile']}\n---GRAMMAR---\n".encode() + grammar.read_bytes()
        for overlay in profile["overlays"]:
            body += b"\n---OVERLAY---\n" + (ROOT / "grammars/overlays" / (overlay + ".at")).read_bytes()
        if env is not None:
            request.write_bytes(body)
            run([exe, "emit", request, response], folder, env)
        require(request.read_bytes() == body, f"changed-frontend-request {label}")
        raw = response.read_bytes().decode()
        modules = parse_emitted_frontend_modules(raw)
        require(set(modules) == set(sdk.GENERATED_FRONTEND_FILES) and
                raw.count("=== MODULE ") == raw.count("=== END MODULE ") == 5,
                f"incomplete-frontend {label}")
        expected = {r["name"]: r["sha256"] for r in profile["files"]}
        matched = {}
        for name, text in modules.items():
            data = text.encode()
            matched[name] = hashlib.sha256(data).hexdigest()
            require(data == (LOCKED / label / name).read_bytes() and matched[name] == expected[name],
                    f"frontend-difference {label}/{name}")
        results[label] = matched
    return results


def verify_compiler(aac, aav, fixtures, folder, env):
    if env is not None:
        folder.mkdir()
    reports = {}

    def compile_case(label, mode):
        report = folder / (label + "." + mode)
        args = dict(AAC1047_INPUT=(fixtures / (label + ".at")).as_posix(),
                    AAC1047_HIR=mode, AAC1047_OUTPUT=report.as_posix(),
                    AAC1047_SYS_TARGET="Windows", AAC1047_STEPS="200000000", AAC1047_TYPED="1")
        if mode == "mir":
            args["AAC1055_ABC"] = (folder / (label + ".abc")).as_posix()
        if env is not None:
            run([aac], folder, {**env, **args})
        reports[report.name] = sha(report)
        return report.read_bytes()

    def execute(label, args, required, status=0):
        output = folder / (label + ".txt")
        if env is not None:
            output.write_bytes(run([aav, *args], folder, env, expected=status))
        rows = output.read_bytes().decode().splitlines()
        for line in (*required, "LIVE_ALLOCS=0"):
            key = line.split("=", 1)[0]
            require([s for s in rows if s.startswith(key + "=")] == [line], f"wrong-{label} {rows}")
        reports[label] = rows

    require(compile_case("identity", "frontend-id") == b"generated-auto-av\nauto-source/aac\n",
            "wrong-frontend")
    for value in SAMPLES:
        label = f"case_{value}"
        require(compile_case(label, "hir").startswith(b"hir("), f"missing-hir {label}")
        abc = folder / (label + ".abc")
        report = compile_case(label, "mir")
        require(report.strip() == f"MIR aac.base-mir/1 {abc.stat().st_size}".encode(), f"wrong-mir {label}")
        reports[abc.name] = sha(abc)
        execute(label, [abc], ["STATUS=OK", f"RESULT=i32:{value}"])
    require(compile_case("semantic_negative", "hir").startswith(b"ERROR "), "semantic-error-accepted")
    execute("closure", [fixtures / "closure_42.abc"], ["STATUS=OK", "RESULT=i32:42"])
    events = ("init=d_init;cells=0;ev=0:d_bump:10;ev=0:d_bump:5;ev=1:d_bump:7;"
              "ev=0:d_bump:not_an_int;ev=0:d_bump:1,2;ev=0:d_nonexistent;"
              "ev=5:d_bump:99;ev=0:d_bump:2147483647")
    execute("age", ["age-dispatch", fixtures / "age_counter.abc", "2", events],
            ["STATUS=OK", "DISPATCHED=3", "REJECTED=5", "INST_0=i32:15", "INST_1=i32:7"])
    execute("cte", ["cte-eval", folder / "case_43.abc", "-", "strict"],
            ["STATUS=OK", "RESULT=i32:43", "EXTERNAL_CALLS=0"])
    execute("forbidden", ["cte-eval", fixtures / "cte_forbidden_import.abc", "d_main", "strict"],
            ["STATUS=REJECT", "CODE=cte.foreign-forbidden", "EXTERNAL_CALLS=0"], status=3)
    return reports


def admit_build(seed, digest, out):
    info = admit(seed, digest)
    require(not any(sdk.is_link(p) for p in (out, out / "build.json", out / "build.log",
                                              out / "tmp", out / "recovery.json")),
            "linked-output")
    record = json.loads((out / "build.json").read_bytes())
    require(record["manifest_digest"] == digest and record["snapshot"] == info and
            record["command"] == ["cargo", "build", "--offline", "--locked", "--release"] and
            f"host: {sdk.WINDOWS_TARGET}" in record["rustc"] and
            record["target"] == sdk.WINDOWS_TARGET and record["schema"] == "m85.aa2r-windows-build/1",
            "wrong-build")
    require(sha(out / "build.log") == record["build_log_sha256"] and
            binaries(out) == record["binaries"] and files(out / "workspace") == files(seed / "workspace"),
            "changed-build")
    return record


def admit_recovery(seed, digest, out):
    """Bind both receipts to the pinned snapshot and retained files without executing any tool."""
    build_record = admit_build(seed, digest, out)
    result = json.loads((out / "recovery.json").read_bytes())
    require(result["schema"] == "m85.aa2r-windows-recovery/1"
            and result["seed_kind"] == "aa2r_offline_rust_snapshot"
            and result["target"] == sdk.WINDOWS_TARGET
            and result["manifest_digest"] == digest
            and result["seed_digest"] == build_record["snapshot"]["seed_digest"]
            and result["build_sha256"] == sha(out / "build.json")
            and result["recovered_binaries"] == build_record["binaries"], "wrong-recovery")
    name = result["replay_directory"]
    require(isinstance(name, str) and name not in {"", ".", ".."} and Path(name).name == name,
            "invalid-replay-directory")
    replay = out / name
    files(replay)  # Reject links before reading any of the retained outputs.
    regenerated = {}
    for component in COMPONENTS:
        crate = component + "_recovered"
        hashes = check_crate(replay / "second-generation" / crate, component,
                             seed / "hirs" / f"{component}-closure.hir")
        require(hashes == files(out / "workspace" / crate), f"gen2-difference {crate}")
        regenerated[crate] = hashes
    require(result["emitted"] == regenerated and
            result["aa2r_gen1_eq_gen2_files"] == sum(map(len, regenerated.values())) == 120,
            "changed-regenerated-workspace")
    modules = verify_frontend(None, replay / "frontend", None)
    require(result["frontend"] == modules and
            result["frontend_files"] == sum(map(len, modules.values())) == 40, "changed-frontend")
    reports = verify_compiler(None, None, seed / "fixtures", replay / "aac", None)
    require(result["compiler_and_aav"] == reports, "changed-compiler-or-aav")
    return result


def verify(seed, digest, out):
    record = admit_build(seed, digest, out)
    info = record["snapshot"]
    require(not (out / "recovery.json").exists(), "already-verified")
    env = clean_env(out, cargo=False)
    tools = out / "target/release"
    # Keep any failed replay for diagnosis and never reuse its files.
    replay = Path(tempfile.mkdtemp(dir=out, prefix="recovered tools long paths with spaces and UTF-8 验证 "))
    gen2 = replay / "second-generation"
    gen2.mkdir()
    regenerated = emit(tools / "aa2r_recovered.exe", seed / "hirs", gen2, env)
    for crate, hashes in regenerated.items():
        require(hashes == files(out / "workspace" / crate), f"gen2-difference {crate}")
    modules = verify_frontend(tools / "autoparser_recovered.exe", replay / "frontend", env)
    reports = verify_compiler(tools / "aac_recovered.exe", tools / "aav_recovered.exe",
                              seed / "fixtures", replay / "aac", env)
    require(admit(seed, digest) == info and binaries(out) == record["binaries"], "changed-during-replay")
    result = {"schema": "m85.aa2r-windows-recovery/1", "seed_kind": "aa2r_offline_rust_snapshot",
              "target": sdk.WINDOWS_TARGET, "manifest_digest": digest, "seed_digest": info["seed_digest"],
              "build_sha256": sha(out / "build.json"), "recovered_binaries": record["binaries"],
              "aa2r_gen1_eq_gen2_files": sum(map(len, regenerated.values())), "emitted": regenerated,
              "frontend_files": sum(map(len, modules.values())), "frontend": modules,
              "replay_directory": replay.name, "compiler_and_aav": reports}
    save(out / "recovery.json", result)
    return admit_recovery(seed, digest, out)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    prep = commands.add_parser("prepare", help="seal checked HIR and Rust sources using admitted AA2R")
    prep.add_argument("--inputs", type=Path, required=True)
    prep.add_argument("--bootstrap", type=Path, required=True)
    prep.add_argument("--bootstrap-sha256", required=True)
    prep.add_argument("--seed", type=Path, required=True)
    for name in ("build", "verify"):
        cmd = commands.add_parser(name)
        cmd.add_argument("--seed", type=Path, required=True)
        cmd.add_argument("--digest", required=True, help="externally pinned SHA-256 of snapshot.json")
        cmd.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    require(sdk.native_target() == sdk.WINDOWS_TARGET, "wrong-host")
    if args.action == "prepare":
        result = prepare(args.inputs.absolute(), args.bootstrap.absolute(),
                         args.bootstrap_sha256, args.seed.absolute())
    else:
        operation = build if args.action == "build" else verify
        result = operation(args.seed.absolute(), args.digest, args.out.absolute())
    print(json.dumps(result, sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, RuntimeError, KeyError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
