"""Build the UI frontend or optional AAV UI session with a local Windows SDK, entirely offline.

The checked-HIR preparer is a bootstrap tool. The standalone parser and the VM
both accept original component files. The standalone parser excludes VM modules.
"""
import argparse
import os
from pathlib import Path
import shutil

import m85_windows_seed as seed

ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-pc-windows-msvc"
PREPARER = "prepare_m7_aa2r_closure_native"


def prepare(folder):
    target = folder / "target-prep"
    temp = folder / "tmp"
    temp.mkdir(exist_ok=True)
    env = dict(os.environ, AUTO_LANG_ROOT=str(ROOT), AUTO_PLAN_ARTIFACTS=str(folder),
               CARGO_TARGET_DIR=str(target), RUSTC_WRAPPER="", CARGO_BUILD_JOBS="5",
               CARGO_PROFILE_DEV_DEBUG="0", CARGO_PROFILE_DEV_INCREMENTAL="false",
               CARGO_NET_OFFLINE="true", RUST_MIN_STACK="16777216",
               TEMP=str(temp), TMP=str(temp), TMPDIR=str(temp))
    seed.run(["cargo.exe", "build", "--offline", "--locked", "--frozen",
              "-p", "ace-av", "--example", PREPARER], ROOT, env)
    return target / "debug/examples" / (PREPARER + ".exe")


def build(sdk, out, prep, release, frontend=False):
    tool = "ui_frontend" if frontend else "aav_ui"
    stem = tool.replace("_", "-")
    check = seed.sdk.validate_sdk_dir(sdk, TARGET)
    seed.require(check["valid"], check["errors"])
    out.mkdir(parents=True, exist_ok=False)
    if prep is None:
        prep = prepare(out)
    env = seed.clean_env(out, cargo=False)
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
    seed.run([sdk / "bin/aa2r.exe", "emit", hir.as_posix(), project.as_posix()], workspace, env)
    seed.check_crate(project, tool, hir)
    cargo = seed.clean_env(out, cargo=True)
    cargo.update(CARGO_PROFILE_DEV_DEBUG="0", CARGO_PROFILE_DEV_INCREMENTAL="false",
                 CARGO_PROFILE_DEV_OVERFLOW_CHECKS="false", CARGO_PROFILE_DEV_DEBUG_ASSERTIONS="false")
    seed.run(["cargo.exe", "generate-lockfile", "--offline"], project, cargo)
    profile = "release" if release else "debug"
    seed.run(["cargo.exe", "build", "--frozen", "--locked", "--offline"]
             + (["--release"] if release else []), project, cargo)
    binary = out / f"bin/{stem}.exe"
    binary.parent.mkdir()
    shutil.copyfile(out / "target" / profile / f"{tool}_recovered.exe", binary)
    meta = seed.pe(binary)
    seed.require(meta["stack_reserve"] == seed.STACK, "unexpected VM stack")
    seed.save(out / "build.json", dict(profile=profile, sdk_digest=check["sdk_digest"],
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
