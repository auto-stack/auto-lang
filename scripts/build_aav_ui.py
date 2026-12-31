"""Build the UI frontend or optional AAV UI session with a local offline SDK.

The checked-HIR preparer is a bootstrap tool. The standalone parser and the VM
both accept original component files. The standalone parser excludes VM modules.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct

import m85_windows_seed as seed

ROOT = Path(__file__).resolve().parents[1]
TARGET = seed.sdk.native_target()
PREPARER = "prepare_m7_aa2r_closure_native"
EXE = ".exe" if os.name == "nt" else ""
CARGO = "cargo.exe" if os.name == "nt" else "cargo"


def _linux_clean_env(out, *, cargo):
    paths = [Path("/usr/bin"), Path("/bin")]
    if cargo:
        cargo_bin = shutil.which("cargo")
        seed.require(bool(cargo_bin), "missing-cargo-on-path")
        paths.insert(0, Path(cargo_bin).resolve().parent)
        rustc_bin = shutil.which("rustc")
        if rustc_bin:
            rustc_dir = Path(rustc_bin).resolve().parent
            if rustc_dir not in paths:
                paths.insert(0, rustc_dir)
    env = {k: os.environ[k] for k in ("HOME", "USER", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN",
                                      "CARGO_HOME", "LD_LIBRARY_PATH") if k in os.environ}
    tmp = out / "tmp"
    tmp.mkdir(exist_ok=True)
    env.update(PATH=os.pathsep.join(map(str, paths)), TEMP=str(tmp), TMP=str(tmp), TMPDIR=str(tmp))
    if cargo:
        flags = [f"-Clink-arg=-Wl,-z,stack-size={seed.STACK}", "-Cdebuginfo=0"]
        for base, alias in ((Path.home(), "/home/build"), (out, "/workspace")):
            flags.append(f"--remap-path-prefix={base.as_posix()}={alias}")
        env.update(CARGO_TARGET_DIR=str(out / "target"), CARGO_NET_OFFLINE="true",
                   CARGO_BUILD_JOBS="4", RUSTC_WRAPPER="",
                   CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags))
    return env


def _clean_env(out, *, cargo):
    if os.name == "nt":
        return seed.clean_env(out, cargo=cargo)
    return _linux_clean_env(out, cargo=cargo)


def _binary_meta(path):
    if os.name == "nt":
        meta = seed.pe(path)
        seed.require(meta["stack_reserve"] == seed.STACK, "unexpected VM stack")
        return meta
    data = path.read_bytes()
    seed.require(len(data) >= 64 and data[:4] == b"\x7fELF" and data[4] == 2
                 and struct.unpack_from("<H", data, 18)[0] == seed.sdk.ELF_MACHINE_AARCH64,
                 f"not-native-elf-aarch64 {path}")
    return {"sha256": hashlib.sha256(data).hexdigest(), "elf_machine": "EM_AARCH64"}


def prepare(folder):
    target = folder / "target-prep"
    temp = folder / "tmp"
    temp.mkdir(exist_ok=True)
    env = dict(os.environ, AUTO_LANG_ROOT=str(ROOT), AUTO_PLAN_ARTIFACTS=str(folder),
               CARGO_TARGET_DIR=str(target), RUSTC_WRAPPER="", CARGO_BUILD_JOBS="4",
               CARGO_PROFILE_DEV_DEBUG="0", CARGO_PROFILE_DEV_INCREMENTAL="false",
               CARGO_NET_OFFLINE="true", RUST_MIN_STACK="16777216",
               TEMP=str(temp), TMP=str(temp), TMPDIR=str(temp))
    seed.run([CARGO, "build", "--offline", "--locked", "--frozen",
              "-p", "ace-av", "--example", PREPARER], ROOT, env)
    return target / "debug/examples" / (PREPARER + EXE)


def build(sdk, out, prep, release, frontend=False):
    tool = "ui_frontend" if frontend else "aav_ui"
    stem = tool.replace("_", "-")
    check = seed.sdk.validate_sdk_dir(sdk, TARGET)
    seed.require(check["valid"], check["errors"])
    manifest = json.loads((sdk / "sdk-manifest.json").read_bytes())
    aa2r = sdk / manifest["tools"]["aa2r"]["rel_path"]
    out.mkdir(parents=True, exist_ok=False)
    if prep is None:
        prep = prepare(out)
    env = _clean_env(out, cargo=False)
    inputs = out / "inputs"
    seed.run([prep, f"--{stem}-hir", inputs], out,
             dict(env, AUTO_LANG_ROOT=str(ROOT), AUTO_PLAN_ARTIFACTS=str(out),
                  RUST_MIN_STACK="16777216"))
    sources = {}
    for line in (inputs / "sources.sha256").read_text(encoding="utf-8").splitlines():
        digest, name = line.split("  ", 1)
        seed.require(name not in sources and not Path(name).anchor and ".." not in Path(name).parts
                     and seed.sha(ROOT / name) == digest, f"changed VM input {name}")
        sources[name] = digest
    required = {"aac/source/ui_frontend.at", "tests/aac-syntax/fixtures/aace-frontend/profiles.locked.json"}
    if frontend:
        required.add("aac/driver/ui_frontend_main.at")
        seed.require(not any(s.startswith("aav/") for s in sources), "VM in standalone parser")
    else:
        required.update({"aav/driver/aav_ui_main.at", "aav/host/ui_session.at",
                         "aav/host/ui_eval.at", "aav/core/exec.at"})
    seed.require(required <= sources.keys() and "aav/driver/aav_main.at" not in sources,
                 "wrong UI module set")
    seed.save(out / "sources.json", sources)
    hir = inputs / f"hirs/{stem}-closure.hir"
    workspace = out / "workspace"
    workspace.mkdir()
    project = workspace / f"{tool}_recovered"
    seed.run([aa2r, "emit", hir.as_posix(), project.as_posix()], workspace, env)
    seed.check_crate(project, tool, hir)
    cargo = _clean_env(out, cargo=True)
    cargo.update(CARGO_PROFILE_DEV_DEBUG="0", CARGO_PROFILE_DEV_INCREMENTAL="false",
                 CARGO_PROFILE_DEV_OVERFLOW_CHECKS="false", CARGO_PROFILE_DEV_DEBUG_ASSERTIONS="false")
    seed.run([CARGO, "generate-lockfile", "--offline"], project, cargo)
    profile = "release" if release else "debug"
    seed.run([CARGO, "build", "--frozen", "--locked", "--offline"]
             + (["--release"] if release else []), project, cargo)
    binary = out / f"bin/{stem}{EXE}"
    binary.parent.mkdir()
    shutil.copy2(out / "target" / profile / f"{tool}_recovered{EXE}", binary)
    meta = _binary_meta(binary)
    seed.save(out / "build.json", dict(profile=profile, target=TARGET, sdk_digest=check["sdk_digest"],
              bootstrap_sha256=seed.sha(prep), hir_sha256=seed.sha(hir), **meta))
    print(binary)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("sdk", "out", "preparer"):
        parser.add_argument("--" + key, required=key != "preparer", type=lambda s: Path(s).resolve())
    parser.add_argument("--frontend", action="store_true", help="build just the offline parser")
    parser.add_argument("--release", action="store_true")
    opts = parser.parse_args()
    build(opts.sdk, opts.out, opts.preparer, opts.release, opts.frontend)
