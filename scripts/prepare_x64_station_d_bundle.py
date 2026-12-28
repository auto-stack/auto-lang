"""Prepare Station D's AMD64 SDK and six applications on Windows only.

Build host dependencies first. The tools-only invocation warms the same Cargo
target that the complete invocation rechecks, without installing another SDK.
No ELF executables or Linux tests are run on the preparation host.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tomllib

import m8_sdk_package as sdk
import m85_windows_seed as seed_tools
from m8_c1_three_path_recovery import admit_seed_snapshot
import verify_elf_bundle as check
from verify_elf_bundle import digest, require

ROOT = Path(__file__).resolve().parent.parent
GNU = sdk.GUEST_TARGET


def output(cmd, cwd=ROOT):
    return subprocess.check_output(cmd, cwd=cwd, text=True, encoding="utf-8").strip()


def sha(path):
    return digest(path.read_bytes())


def cross_env(zig, work, target, cargo_target):
    # rustc invokes a GCC-style driver. Rust's musl crt objects and Zig's
    # crt objects must not both be linked. Keep Cargo & Zig caches in scope.
    musl = target == check.MUSL
    machine = "x86_64-linux-musl" if musl else "x86_64-linux-gnu.2.42"
    key = target.replace("-", "_")
    env = {k: v for k, v in os.environ.items() if k not in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")}
    for tool, name in [("cc", "CC"), ("c++", "CXX"), ("ar", "AR")]:
        args = "" if tool == "ar" else " -target " + machine
        shim = work / f"{name}-{key}.cmd"
        # cc-rs detects Clang and supplies Rust's four-component --target.
        # Zig needs the equivalent three-component spelling as its final target.
        script = f'@"{zig}" {tool} %*{args}\r\n'.encode()
        if not shim.exists() or shim.read_bytes() != script:
            shim.write_bytes(script)
        env[f"{name}_{key}"] = str(shim)
    flags = ["-Clinker-flavor=gcc", "-Cstrip=symbols"]
    if musl:
        flags.append("-Clink-self-contained=no")
    for src, dest in [(work, "/build"), (work.parent, "/inputs"), (ROOT, "/src"),
                      (output(["rustc", "--print", "sysroot"]), "/rust"),
                      (Path.home(), "/home/runner")]:
        flags.append(f"--remap-path-prefix={src}={dest}")
    env[f"CARGO_TARGET_{key.upper()}_LINKER"] = env[f"CC_{key}"]
    env.update(CARGO_TARGET_DIR=str(cargo_target), CARGO_NET_OFFLINE="true",
               CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags),
               ZIG_GLOBAL_CACHE_DIR=str(work / "zig-global"),
               ZIG_LOCAL_CACHE_DIR=str(work / "zig-local"))
    return env


def build(folder, target, args, env):
    cmd = ["cargo", "build", "--locked", "--offline", "--target", target, *args]
    print(folder, *cmd, file=sys.stderr, flush=True)
    subprocess.run(cmd, cwd=folder, env=env, check=True)


def build_tools(args):
    work = args.work_dir
    ws = args.seed_workspace
    require(ws.name == "workspace", "expected the zero-Auto seed's workspace directory")
    seed = admit_seed_snapshot(ws.parent, args.seed_digest)
    if args.seed_manifest_sha256:
        seed_tools.admit(ws.parent, args.seed_manifest_sha256)
        seed_tools.check_sources(ws.parent)
    cross = work / "cross"
    gnu = cross_env(args.zig, work, GNU, cross)
    musl = cross_env(args.zig, work, check.MUSL, cross)
    build(ROOT, GNU, ["-p", "ace-collections-runtime", "-p", "ace-text-runtime",
                      "--profile", "runtime-dev"], gnu)
    build(ROOT, GNU, ["-p", "ace-aac-bridge", "--bin", "ace-aac-bridge"], gnu)
    build(ws, check.MUSL, ["--workspace"], musl)
    admit_seed_snapshot(ws.parent, seed["seed_digest"])
    if args.seed_manifest_sha256:
        seed_tools.admit(ws.parent, args.seed_manifest_sha256)
    bins = cross / check.MUSL / "debug"
    inputs = dict(aac_bin=bins / "aac_recovered", aav_bin=bins / "aav_recovered",
                  aa2r_bin=bins / "aa2r_recovered", apa_bin=bins / "autoparser_recovered",
                  bridge_bin=cross / GNU / "debug/ace-aac-bridge",
                  runtime_dir=cross / GNU / "runtime-dev")
    for key, path in inputs.items():
        if key != "runtime_dir":
            elf = check.inspect(path.read_bytes())
            require(not elf["host_paths"], f"{path}: embedded host paths: {elf['host_paths']}")
            if key != "bridge_bin":
                require(not elf["dynamic"] and not elf["interpreter"], f"expected static {path}")
    return inputs, seed["seed_digest"]


def run_cli(args, work, src, command, *extra):
    argv = ["--ace-impl=auto", "--sdk-root", str(args.windows_sdk),
            "--cache-dir", str(work / "aace"), "--race-cache-dir", str(work / "race"),
            command, "--project", str(src), *map(str, extra)]
    status, record, stderr = sdk._run_cli(args.cli, argv, work)
    (work / f"{command}.json").write_text(json.dumps(record, indent=2), encoding="utf-8")
    require(status == 0 and record.get("ok") is True and record.get("aace_invocations", 0) > 0
            and record.get("race_invocations") == record.get("project_rs_invocations") == 0,
            f"Windows AACE {command} failed: {record} {stderr[-500:]}")
    return record


def compile_input(args, src, work, system, mode, abc=None):
    report = work / f"{system}-{mode}.txt"
    names = sorted((p.stem for p in src.glob("*.at")), key=lambda n: (n != "main", n))
    env = dict(SystemRoot=os.environ["SystemRoot"], AAC1047_PROJECT=src.as_posix(),
               AAC1047_PACKAGE="app", AAC1047_INVENTORY="\n".join(names),
               AAC1047_SYS_TARGET=system, AAC1047_STEPS="200000000", AAC1047_TYPED="1",
               A2X_RT_BUDGET="2199023255552", AAC1047_HIR=mode, AAC1047_OUTPUT=report.as_posix())
    if abc:
        env["AAC1055_ABC"] = abc.as_posix()
    subprocess.run([args.windows_sdk / "bin/aac1053-compile.exe"], cwd=src, env=env, check=True)
    raw = report.read_bytes()
    if abc:
        require(raw.splitlines()[0] == f"MIR aac.base-mir/1 {abc.stat().st_size}".encode(),
                f"{src}: invalid ABC report")
    else:
        require(raw.startswith(b"hir("), f"{src}: invalid verified HIR")
    return digest(raw)


def application(args, name, ref, scratch):
    print(f"Preparing {name}", file=sys.stderr, flush=True)
    work = scratch / name
    work.mkdir()
    dest = args.out / "apps" / name
    src = dest / "src"
    src.mkdir(parents=True)
    files = check.SPARK_APP_SPECS[name]["files"]
    require(check.source_sha(files) == ref["same_source_sha256"] and
            ref["expected_value"] == check.APPS[name], f"{name}: wrong Station A source or oracle")
    for filename, text in files.items():
        (src / filename).write_bytes(text.encode())

    run = run_cli(args, work, src, "run")
    value = check.APPS[name]
    require(run["aav_status"] == "OK" and run["aav_result"] == f"i32:{value}",
            f"{name}: Windows AAV disagrees with independent oracle")
    abc = dest / f"{name}.abc"
    compile_input(args, src, work, "Linux", "mir", abc)
    require(sha(abc) == run["abc_sha256"] == ref["checked_abc"]["sha256"],
            f"{name}: ABC differs across targets")
    subprocess.run([args.emitter, abc, work / "objects", dest / f"{name}.aac.elf"],
                   cwd=work, check=True)

    # AA2R is a Windows tool. Prove that its verified input is identical
    # for the target before cross-compiling the emitted Rust project.
    hir = compile_input(args, src, work, "Linux", "verify")
    require(hir == compile_input(args, src, work, "Windows", "verify"),
            f"{name}: target-specific HIR requires separate projection")
    rust = work / "rust"
    emitted = run_cli(args, work, src, "emit-rust", "--out-dir", rust)
    project = tomllib.loads((rust / "Cargo.toml").read_text(encoding="utf-8"))
    package = project["package"]["name"]
    files = seed_tools.files(rust)
    project_digest = files.pop("aa2r.manifest.json")
    manifest = json.loads((rust / "aa2r.manifest.json").read_bytes())
    declared = {r["path"]: r["sha256"] for r in manifest["files"]}
    require(manifest["schema"] == "aa2r.project-manifest/1" and
            manifest["emitter"] == "aa2r-pure-auto/1" and
            manifest["package"] == package == "app" and
            manifest["offline_zero_external_deps"] is True and not project.get("dependencies") and
            manifest["input_hir_sha256"] == emitted["hir_sha256"] and
            len(declared) == len(manifest["files"]) and declared == files,
            f"{name}: AA2R project identity mismatch")
    target = work / "cargo"
    env = cross_env(args.zig, args.work_dir, GNU, target)
    if not (rust / "Cargo.lock").exists():
        subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=rust, env=env, check=True)
    build(rust, GNU, [], env)
    shutil.copyfile(target / GNU / "debug" / package, dest / f"{name}.aa2r.elf")
    return dict(abc_sha256=sha(abc), hir_sha256=hir, value=value,
                aa2r_input_sha256=emitted["hir_sha256"], aa2r_manifest_sha256=project_digest)


def prepare(args):
    require(sys.platform == "win32", "C-11 preparation requires Windows")
    require(args.zig and Path(args.zig).is_file(), "Zig installation is required")
    work = args.work_dir.absolute()
    require(not any(sdk.is_link(p) or (p / ".git").exists() for p in (work, *work.parents)),
            "expected a dedicated external work directory without links")
    work.mkdir(parents=True, exist_ok=True)
    args.work_dir = work
    args.seed_workspace = args.seed_workspace.absolute()
    commit = output(["git", "rev-parse", "HEAD"])
    if args.expected_commit:
        require(commit == args.expected_commit, "wrong source commit")
        require(not output(["git", "status", "--porcelain"]), "expected clean frozen checkout")
        require(args.seed_manifest_sha256, "frozen handoff requires --seed-manifest-sha256")
    if not args.tools_only:
        for key in ("out", "cli", "windows_sdk", "emitter", "station_a_manifest"):
            path = getattr(args, key)
            require(path, "missing --" + key.replace("_", "-"))
            setattr(args, key, path.absolute())
        require(not (args.out.is_relative_to(work) or work.is_relative_to(args.out)),
                "work directory and shipping tree must be disjoint")
        for tool in [args.cli, args.emitter]:
            require(not sdk.is_link(tool) and sdk.inspect_pe_x64(tool.read_bytes())["valid"],
                    f"{tool}: expected Win64 PE")
        tool_hashes = sha(args.cli), sha(args.emitter)
        win = sdk.validate_sdk_dir(args.windows_sdk, sdk.WINDOWS_TARGET)
        require(win["valid"], f"Windows SDK: {win.get('errors')}")
        manifest = args.station_a_manifest.read_bytes()
        require(digest(manifest) == check.STATION_A, "expected the PLAN-1519 source witness")
        frozen = json.loads(manifest)["apps"]
        require(set(frozen) == set(check.APPS), "Station A application inventory mismatch")
        args.out = sdk.clean_output(args.out)
    inputs, seed = build_tools(args)
    if args.tools_only:
        return dict(seed_digest=seed, guest_executed=False,
                    inputs={k: str(path) for k, path in inputs.items()})
    sdk.build_sdk(args.out / "sdk", **inputs, target=GNU)
    scratch = work / args.out.name
    scratch.mkdir()
    windows_inputs = {app: application(args, app, frozen[app], scratch) for app in check.APPS}
    require(tool_hashes == (sha(args.cli), sha(args.emitter)) and
            sdk.validate_sdk_dir(args.windows_sdk, sdk.WINDOWS_TARGET) == win,
            "Windows tool or SDK changed during preparation")
    files = check.inventory(args.out) | {check.MANIFEST}
    bundle = dict(schema=check.SCHEMA, auto_lang_commit=commit,
                  station_a_manifest_sha256=check.STATION_A, target_triple=GNU,
                  target_elf_machine=62, static_runner_target=check.MUSL,
                  windows_inputs=windows_inputs, windows_sdk_digest=win["sdk_digest"],
                  windows_cli_sha256=sha(args.cli), emitter_sha256=sha(args.emitter),
                  seed_digest=seed, seed_manifest_sha256=args.seed_manifest_sha256,
                  frozen=bool(args.expected_commit), station_d_executed=False,
                  rustc=output(["rustc", "-V"]), zig=output([args.zig, "version"]),
                  **check.contents(args.out, files))
    if args.expected_commit:
        require(output(["git", "rev-parse", "HEAD"]) == commit and
                not output(["git", "status", "--porcelain"]), "checkout changed during prep")
    (args.out / check.MANIFEST).write_bytes((json.dumps(bundle, indent=2) + "\n").encode())
    report = check.audit(args.out, args.expected_commit)
    report.pop("images")
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--work-dir", required=True, type=Path)
    parser.add_argument("--seed-workspace", required=True, type=Path)
    parser.add_argument("--seed-digest", help="Expected digest from zero-seed admission")
    parser.add_argument("--seed-manifest-sha256", help="Windows zero-seed snapshot.json pin")
    parser.add_argument("--zig", type=Path, default=shutil.which("zig"))
    parser.add_argument("--tools-only", action="store_true")
    parser.add_argument("--out", type=Path)
    parser.add_argument("--station-a-manifest", type=Path)
    parser.add_argument("--windows-sdk", type=Path)
    parser.add_argument("--cli", type=Path)
    parser.add_argument("--emitter", type=Path)
    parser.add_argument("--expected-commit", help="Require this clean frozen auto-lang commit")
    args = parser.parse_args()
    try:
        print(json.dumps(prepare(args), indent=2))
    except (OSError, ValueError, KeyError, RuntimeError, subprocess.CalledProcessError) as exc:
        print(f"C-11 preparation failed: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
