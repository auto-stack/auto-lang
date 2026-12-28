#!/usr/bin/env python3
"""Windows recovery path 3. Reproduce both historical promotions in isolation.

Step 1 asks the original M7 AACE to build the handwritten transitional S.
Step 2 separately rebuilds a generated-frontend compiler from frozen M7 RACE
crates and the PLAN-1508 source overlay. Neither is the current candidate.
The resulting Step 2 PE is a pinned recovery seed, never a Gen1 cache entry.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import time

import m85_frozen_race as race
from m85_frozen_race import check_pe, git, is_link, require, sha

PROMOTION = "1215538eacce9381aa3dce1cb3cfacb3d4ea3f2b"
REPLACEMENTS = ("aac/semantics/typecheck.at", "aac/mir/lower_base.at")
OVERLAY = ("aac", "tests/aac-gen1", "tests/aac-syntax")
COMPILER = "aac1053-compile.exe"
GENERATED = b"generated-auto-av\nauto-source/aac\n"
HANDWRITTEN = b"handwritten-auto-av\nhandwritten\n"
SMOKE = b"""fn eq(a Str, b str) bool { return a == b }
fn main() int {
    let owned = "m8".clone()
    if (eq(owned, "m8")) { return 42 }
    return 1
}
"""


def save(path, record):
    with path.open("x", encoding="utf-8") as stream:
        json.dump(record, stream, indent=2, sort_keys=True)
    return sha(path)


def read(path):
    require(path.is_file() and not is_link(path), f"missing-file {path}")
    return json.loads(path.read_bytes())


def admit_historical(old, pin):
    require(sha(old / "frozen-race.json") == pin, "historical-receipt-digest")
    rec = read(old / "frozen-race.json")
    build = read(old / "build.json")
    require(rec["schema"] == "m85.frozen-race-input/1" and
            rec["target"] == race.WINDOWS_TARGET and
            rec["tag"] == race.TAG and rec["commit"] == race.COMMIT and
            rec["build_sha256"] == sha(old / "build.json") and
            rec["frontend"] == ["handwritten-auto-av", "handwritten"] and
            rec["historical_aac_sha256"] == check_pe(old / "gen1" / COMPILER) and
            rec["compile_manifest_sha256"] == sha(old / "gen1/compile.manifest") and
            rec["tools_manifest_sha256"] == sha(old / "gen1/tools.manifest") and
            build["source"] == rec["source"] == race.sources(old, prepared=True) and
            build["artifacts"] == race.built_files(old) and
            build["toolchain"] == race.tools() and
            build["compiler"]["log_sha256"] == sha(old / build["compiler"]["log"]) and
            build["check_source_sha256"] == hashlib.sha256(race.CHECK).hexdigest(),
            "unbound-historical-input")
    return build


def overlay_files():
    # Refuse a different overlay shape (deletions, extra modules, Cargo
    # manifests) before materializing any promoted input.
    changed = git("diff", "--name-only", "-z", race.COMMIT, PROMOTION, "--", *OVERLAY)
    names = sorted(n.decode() for n in changed.split(b"\0") if n)
    require({p for p in names if p.startswith("aac/")} == set(REPLACEMENTS),
            "wrong-transition-changes")
    require(all(p.endswith((".at", ".rs", ".json")) and ".." not in Path(p).parts and
                not Path(p).anchor for p in names), "unexpected-overlay")
    return names


def promoted_sources(out):
    root = out / "source"
    expected = race.pinned_files()
    overlay = {}
    for name in overlay_files():
        raw = git("show", f"{PROMOTION}:{name}")
        expected[name] = hashlib.sha1(f"blob {len(raw)}\0".encode() + raw,
                                      usedforsecurity=False).hexdigest()
        overlay[name] = hashlib.sha256(raw).hexdigest()
    pending = [root]
    count = len(expected)
    require(not is_link(root), "linked-promoted-source")
    while pending:
        for path in pending.pop().iterdir():
            require(not is_link(path), f"linked-promoted-file {path}")
            if path.is_dir():
                if path != root / "target":
                    pending.append(path)
                continue
            name = path.relative_to(root).as_posix()
            raw = path.read_bytes()
            oid = hashlib.sha1(f"blob {len(raw)}\0".encode() + raw, usedforsecurity=False).hexdigest()
            require(expected.pop(name, None) == oid, f"wrong-overlay {name}")
    require(not expected, f"missing-overlay {next(iter(expected), '')}")
    return {"base": race.COMMIT, "overlay_commit": PROMOTION, "overlay": overlay,
            "files": count, "cargo_lock_sha256": sha(root / "Cargo.lock"),
            "crates_tree": git("rev-parse", race.COMMIT + ":crates").decode().strip()}


def standalone(out, env, toolchain, build_root, log, name, code, libs):
    deps = build_root / "target/debug/deps"
    args = [env["RUSTC"], "--edition=2021", "--crate-name", name, "-",
            "-L", f"dependency={deps}", "-C", f"linker={toolchain['linker']['path']}",
            "-C", "link-arg=/STACK:33554432", "-C", "link-arg=/timestamp:0",
            "-o", out / f"{name}.exe"]
    for native in race.native_paths(log):
        args.extend(["-L", f"native={native}"])
    issued = set()
    for line in log.read_bytes().splitlines():
        if not line.startswith(b"{"):
            continue
        item = json.loads(line)
        if item.get("reason") == "compiler-artifact":
            issued.update(Path(p) for p in item["filenames"])
    inputs = {}
    for lib in libs:
        matches = list(deps.glob(f"lib{lib}-*.rlib"))
        require(len(matches) == 1 and not is_link(matches[0]) and matches[0] in issued,
                f"unbound-library {lib}")
        inputs[str(matches[0])] = sha(matches[0])
        args.extend(["--extern", f"{lib}={matches[0]}"])
    command = race.run(out, env, f"build-{name}", args, code)
    require(all(sha(Path(p)) == expected for p, expected in inputs.items()), "changed-build-library")
    return dict(build=command, source_sha256=hashlib.sha256(code).hexdigest(),
                libraries=inputs, executable_sha256=check_pe(out / f"{name}.exe"))


def project_evidence(out, exe, label):
    """Read the AVAD generation/profile pairs emitted by M7 aac/mir/base_abc.at."""
    abc, report, log = (out / f"{label}.{ext}" for ext in ("abc", "txt", "log"))
    require(all(p.is_file() and not is_link(p) for p in (abc, report, log)), f"missing-{label}")
    raw = abc.read_bytes()
    # S has closures. The small text probe can use owned, collections or closures
    # depending on the frozen frontend's prelude. A scalar-only probe is wrong.
    expected = {(5, 6)} if label == "transition" else {(2, 3), (3, 4), (5, 6)}
    require(len(raw) >= 32 and raw[:4] == b"AVAD" and struct.unpack_from("<HH", raw, 4) in expected
            and raw[8:12] == b"\x01\x00\x00\x00"
            and report.read_bytes().splitlines() == [f"MIR aac.base-mir/1 {len(raw)}".encode()],
            f"invalid compilation {label}: header={raw[:12].hex()} report={report.read_bytes()[:300]!r}")
    return dict(compiler_sha256=check_pe(exe), abc_sha256=sha(abc), report_sha256=sha(report),
                log_sha256=sha(log))


def project_run(out, exe, project, label, *, inventory="main"):
    abc = out / f"{label}.abc"
    report = out / f"{label}.txt"
    require(not abc.exists() and not report.exists(), "stale-project-output")
    env = dict(SystemRoot=os.environ["SystemRoot"], AAC1047_HIR="mir", AAC1047_TYPED="1",
               AAC1047_SYS_TARGET="Windows", AAC1047_PROJECT=project.as_posix(),
               AAC1047_INVENTORY=inventory, AAC1047_PACKAGE="app", AAC1047_OUTPUT=report.as_posix(),
               AAC1047_STEPS="2000000000", A2X_RT_BUDGET="2199023255552", AAC1055_ABC=abc.as_posix())
    expected = check_pe(exe)
    print(f"Compiling {label} with {exe}", flush=True)
    start = time.perf_counter()
    with (out / f"{label}.log").open("xb") as log:
        subprocess.run([exe], cwd=project, env=env, stdout=log, stderr=subprocess.STDOUT,
                       timeout=4200, check=True)
    result = project_evidence(out, exe, label)
    require(result["compiler_sha256"] == expected, "changed-compiler")
    return dict(result, seconds=time.perf_counter() - start)


def reuse_transition(out, prior, exe, project, pin):
    """Reuse only a pinned ABC after re-exporting S. Never execute a helper from the failed run."""
    require(not any(is_link(p) for p in (prior, *prior.parents, prior / "source")),
            "linked-prior")
    require(project_files(prior / "source") == read(prior / "project.json") == project
            and read(prior / "stdlib.json") == read(out / "stdlib.json"), "wrong-prior-S")
    evidence = project_evidence(prior, exe, "transition")
    require(evidence["abc_sha256"] == pin and
            (prior / "transition.log").read_bytes().splitlines() == [b"value:0"], "wrong-prior-abc")
    for name in ("transition.abc", "transition.txt", "transition.log"):
        with (out / name).open("xb") as dest:
            dest.write((prior / name).read_bytes())
    require(project_evidence(out, exe, "transition") == evidence, "changed-prior-abc")
    return dict(evidence, reused_from=str(prior), transition_pin=pin)


def smoke(out, exe, frontend):
    identity = out / "frontend-id.txt"
    env = dict(SystemRoot=os.environ["SystemRoot"], AAC1047_HIR="frontend-id",
               AAC1047_OUTPUT=identity.as_posix())
    race.run(out, env, "frontend-id", [exe])
    require(identity.read_bytes() == frontend, "wrong-promoted-frontend")
    project = out / "str-eq"
    project.mkdir()
    (project / "main.at").write_bytes(SMOKE)
    return project_run(out, exe, project, "smoke")


def step2(out, old, build):
    """Second independent promotion. Do not reuse Step 1's compiler or target."""
    race.extract(out)
    for name in overlay_files():
        dst = out / "source" / name
        dst.parent.mkdir(exist_ok=True, parents=True)
        dst.write_bytes(git("show", f"{PROMOTION}:{name}"))
    source = promoted_sources(out)
    require(source["cargo_lock_sha256"] == build["source"]["cargo_lock_sha256"],
            "changed-Cargo.lock")
    tc = build["toolchain"]
    env = race.build_env(out, tc)
    cargo = [tc["cargo"]["path"], "build", "--offline", "--locked"]
    runtime = race.run(out, env, "runtime", [*cargo, "--profile", "runtime-dev",
                       "-p", "ace-collections-runtime", "-p", "ace-text-runtime",
                       "-p", "ace-typed-entry-runtime"])
    compiler = race.run(out, env, "compiler", [*cargo, "--message-format=json-render-diagnostics",
                        "-p", "ace-aac-gen1-conformance", "-p", "ace-aac-bridge",
                        "--bin", "prepare-gen1", "--bin", "gen1-worker", "--bin", "ace-aac-bridge"])
    helper = standalone(out, env, tc, out, out / compiler["log"], "check", race.CHECK,
                        ["ace_aac_gen1_conformance", "ace_native"])
    tools = race.built_files(out)
    debug = out / "target/debug"
    rt = out / "target/runtime-dev"
    env.update(ACE_PREPARE_GEN1_COMPILE_ONLY="1",
               ACE_AAC_COLLECTIONS_LIB=str(rt / "ace_collections_runtime.lib"),
               ACE_AAC_TEXT_LIB=str(rt / "ac_text_runtime.lib"),
               ACE_AAC1053_BRIDGE=str(debug / "ace-aac-bridge.exe"),
               ACE_AAC1053_WORKER=str(debug / "gen1-worker.exe"))
    gen = out / "gen1"
    prep = race.run(out, env, "prepare-gen1", [debug / "prepare-gen1.exe", gen])
    check = race.run(out, env, "check-legacy-manifests", [out / "check.exe", gen])
    exe = gen / COMPILER
    def legacy_args(folder):
        return (folder / "compile.manifest").read_text(encoding="utf-8").splitlines()[3:]
    require(legacy_args(gen) == legacy_args(old / "gen1"), "changed-historical-arguments")
    for name in ("ace-aac-bridge", "gen1-worker"):
        require(check_pe(gen / (name + ".exe")) == tools[name], f"wrong-promoted-tool {name}")
    proof = smoke(out, exe, GENERATED)
    require(tools == race.built_files(out) and source == promoted_sources(out), "changed-inputs")
    return dict(source=source, runtime=runtime, compiler=compiler, helper=helper, tools=tools,
                prepare=prep, check=check, smoke=proof, image_sha256=check_pe(exe),
                compile_manifest_sha256=sha(gen / "compile.manifest"),
                tools_manifest_sha256=sha(gen / "tools.manifest"))


# A host adapter linked against the original M7 Cargo artifacts. It only
# exports M7's exact subject inventory and delegates verified ABC emission
# to the historical bridge. The historical compiler itself processes S.
TRANSITION = br"""
use std::{env, fs, path::PathBuf};
use ace_aac_gen1_conformance as m7;
use ace_aac_bridge::{Client, Domains, InputIdentity, NativeRuntime, Options, Outcome, Request};

fn main() {
    let mut args = env::args_os().skip(1);
    let out = PathBuf::from(args.next().unwrap());
    let source = out.join("source");
    let Some(bridge) = args.next() else {
        for (name, text) in m7::gen1_compile_modules() {
            fs::write(source.join(name), text).unwrap();
        }
        fs::write(source.join("main.at"), m7::COMPILE_DRIVER_SOURCE).unwrap();
        fs::create_dir(source.join("std")).unwrap();
        for (name, text) in ace_core::source::packages::stdlib_assembled_files()
            .into_iter().chain(ace_core::source::packages::stdlib_sys_files()) {
            if !name.starts_with("sysplat_lnx") && !name.starts_with("sysplat_mac") {
                fs::write(source.join("std").join(name), text).unwrap();
            }
        }
        return;
    };
    let abc = fs::read(out.join("transition.abc")).unwrap();
    let module = ace_av_core::abc::decode_abc(&abc).unwrap().module;
    assert!(module.globals.is_empty() && module.init.is_empty());
    let (schema, mode) = m7::native_bridge_route_module(&module).unwrap();
    let hash = |bytes: &[u8]| *blake3::hash(bytes).as_bytes();
    let req = Request {
        id: hash(&abc)[..16].try_into().unwrap(), mode, domains: Domains::windows(mode),
        inputs: InputIdentity {
            source: hash(&fs::read(out.join("project.json")).unwrap()),
            grammar: hash(&fs::read(source.join("syntax_grammar_data.at")).unwrap()),
            passes: hash(b"project;system=Windows;typed=1;artifact=mir+abc"),
            stdlib: hash(&fs::read(out.join("stdlib.json")).unwrap()),
            dependencies: hash(&abc),
        },
        owner: "app.main".to_owned(), mir_schema: schema.to_string(),
        capabilities: module.capabilities, external_provider: None, globals: vec![],
        initializers: vec![], options: Options { remaining_ms: 4200000, ..Default::default() },
    };
    let (resp, bytes) = Client::new(&PathBuf::from(bridge)).unwrap().run(&req, &abc).unwrap();
    let Outcome::Objects {units, wrapper, runtime: NativeRuntime::Collections, ..} = resp.outcome
        else { panic!("expected hosted collection objects") };
    let folder = out.join("objects");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("entry"), &wrapper.symbol).unwrap();
    // Match the frozen M7 link_driver::link_only_impl support-library path:
    // its no_std archive carries CRT/EH metadata and needs this COFF input.
    fs::write(folder.join("mn8-crt-stub.obj"), ace_native::emit::emit_crt_stub_coff().unwrap()).unwrap();
    let mut remaining = bytes.as_slice();
    for (i, item) in units.into_iter().chain([wrapper]).enumerate() {
        let (body, tail) = remaining.split_at(item.len as usize);
        assert_eq!(hash(body), item.hash);
        assert_eq!(&body[..2], &[0x64, 0x86]);
        fs::write(folder.join(format!("{i:06}.obj")), body).unwrap();
        remaining = tail;
    }
    assert!(remaining.is_empty());
}
"""


def project_files(root):
    files = {}
    for path in sorted(root.rglob("*")):
        require(not is_link(path), "linked-S")
        if path.is_file():
            require(path.suffix == ".at", f"unexpected-S-input {path}")
            files[path.relative_to(root).as_posix()] = sha(path)
    for name in REPLACEMENTS:
        require(files[Path(name).name] == hashlib.sha256(git("show", f"{PROMOTION}:{name}")).hexdigest(),
                f"wrong-promotion-source {name}")
    require("syntax_grammar_data.at" in files and "syntax_frontend.at" in files and
            "profile_identity.at" not in files, "wrong-handwritten-closure")
    return files


def sdk_lib():
    if "AC741_SDK_UM_LIB" in os.environ:
        return Path(os.environ["AC741_SDK_UM_LIB"]).absolute()
    versions = Path(os.environ["ProgramFiles(x86)"]) / "Windows Kits/10/Lib"
    return max((p / "um/x64" for p in versions.iterdir() if (p / "um/x64/kernel32.lib").is_file()),
               key=lambda p: tuple(map(int, p.parents[1].name.split("."))))


def link_inputs(old, out, build):
    lib = sdk_lib()
    files = [lib / "kernel32.lib", lib / "bcrypt.lib", Path(build["toolchain"]["linker"]["path"]),
             old / "target/runtime-dev/ace_collections_runtime.lib", out / "link.rsp",
             out / "objects/entry", *sorted((out / "objects").glob("*.obj"))]
    require(len(files) > 7 and out / "objects/mn8-crt-stub.obj" in files
            and all(p.is_file() and not is_link(p) for p in files), "missing-link-input")
    return {str(p): sha(p) for p in files}


def step1(out, old, build, *, prior=None, transition_pin=None):
    race.clean_output(out)
    tc = build["toolchain"]
    env = race.build_env(out, tc)
    src = out / "source"
    src.mkdir()
    helper = standalone(out, env, tc, old, old / build["compiler"]["log"],
                        "transition_driver", TRANSITION, ["ace_aac_gen1_conformance",
                        "ace_aac_bridge", "ace_av_core", "ace_core", "ace_native", "blake3"])
    driver = out / "transition_driver.exe"
    export = race.run(out, env, "export", [driver, out])
    for name in REPLACEMENTS:
        path = src / Path(name).name
        require(path.read_bytes() == git("show", f"{race.COMMIT}:{name}"), "unexpected-M7-module")
        path.write_bytes(git("show", f"{PROMOTION}:{name}"))
    project = project_files(src)
    save(out / "project.json", project)
    save(out / "stdlib.json", {k: v for k, v in project.items() if k.startswith("std/")})
    inventory = "\n".join(["main", *sorted(n[:-3] for n in project if n != "main.at")])
    compiler = old / "gen1" / COMPILER
    if prior is None:
        compile_record = project_run(out, compiler, src, "transition", inventory=inventory)
    else:
        compile_record = reuse_transition(out, prior, compiler, project, transition_pin)
    save(out / "transition-evidence.json", compile_record)
    bridge = old / "target/debug/ace-aac-bridge.exe"
    require(check_pe(bridge) == build["artifacts"]["ace-aac-bridge"] and
            check_pe(driver) == helper["executable_sha256"] and project_files(src) == project,
            "changed-transition-inputs")
    emission = race.run(out, env, "emit", [driver, out, bridge])
    entry = (out / "objects/entry").read_text(encoding="ascii")
    require(entry.replace("_", "").isalnum(), "invalid-PE-entry")
    exe = out / "transition.exe"
    lib = sdk_lib()
    objects = sorted((out / "objects").glob("*.obj"))
    args = ["/nologo", "/subsystem:console", f"/entry:{entry}", "/stack:33554432", "/timestamp:0",
            f"/out:{exe}", *objects, lib / "kernel32.lib", lib / "bcrypt.lib",
            old / "target/runtime-dev/ace_collections_runtime.lib"]
    response = out / "link.rsp"
    response.write_bytes(subprocess.list2cmdline(list(map(str, args))).encode())
    identities = link_inputs(old, out, build)
    link = race.run(out, env, "link", [tc["linker"]["path"], "-flavor", "link", "@" + str(response)])
    require(link_inputs(old, out, build) == identities, "changed-link-input")
    image = exe.read_bytes()
    nt, = struct.unpack_from("<I", image, 60)
    require(struct.unpack_from("<I", image, nt + 8)[0] == 0 and
            struct.unpack_from("<Q", image, nt + 24 + 72)[0] == 33554432, "transition-image-flags")
    proof = smoke(out, exe, HANDWRITTEN)
    return dict(helper=helper, export=export, project=project, compile=compile_record,
                emission=emission, link_inputs=identities, link=link,
                smoke=proof, image_sha256=check_pe(exe))

def verify_stage(root, n, old, pin, build):
    out = root / n
    require(not is_link(out), f"linked-stage {n}")
    data = read(out / "promotion.json")
    require(data["schema"] == "m85.windows-frozen-promotion/1" and data["stage"] == n and
            data["tag"] == race.TAG and data["commit"] == race.COMMIT and
            data["overlay_commit"] == PROMOTION and data["target"] == race.WINDOWS_TARGET and
            data["race_digest"] == pin and data["toolchain"] == build["toolchain"],
            f"identity-mismatch {n}")
    helper = data["helper"]
    for path, digest in helper["libraries"].items():
        path = Path(path)
        require(path.parent == (old if n == "step1" else out) / "target/debug/deps"
                and not is_link(path) and sha(path) == digest, f"stale-rlib {path}")
    if n == "step2":
        exe = out / "gen1" / COMPILER
        code, tool, frontend = race.CHECK, out / "check.exe", GENERATED
        logs = ["runtime", "compiler", "prepare", "check"]
        require(data["tools"] == race.built_files(out) and data["source"] == promoted_sources(out)
                and data["compile_manifest_sha256"] == sha(out / "gen1/compile.manifest")
                and data["tools_manifest_sha256"] == sha(out / "gen1/tools.manifest"),
                "changed-step2")
    else:
        exe = out / "transition.exe"
        code, tool, frontend = TRANSITION, out / "transition_driver.exe", HANDWRITTEN
        logs = ["export", "emission", "link"]
        evidence = project_evidence(out, old / "gen1" / COMPILER, "transition")
        if "reused_from" in data["compile"]:
            require(data["compile"]["transition_pin"] == evidence["abc_sha256"]
                    and (out / "transition.log").read_bytes().splitlines() == [b"value:0"],
                    "wrong-transition-pin")
        require(data["project"] == project_files(out / "source") and
                read(out / "project.json") == data["project"] and
                read(out / "stdlib.json") == {k: v for k, v in data["project"].items()
                                              if k.startswith("std/")} and
                data["compile"] == read(out / "transition-evidence.json") and
                all(data["compile"][key] == value for key, value in evidence.items()) and
                data["link_inputs"] == link_inputs(old, out, build), "changed-step1")
    for item in [helper["build"], *(data[key] for key in logs)]:
        log = out / item["log"]
        require(log.parent == out and not is_link(log) and sha(log) == item["log_sha256"],
                f"stale-build-log {log}")
    require(helper["source_sha256"] == hashlib.sha256(code).hexdigest()
            and helper["executable_sha256"] == check_pe(tool) and
            data["image_sha256"] == data["smoke"]["compiler_sha256"] == check_pe(exe) and
            (out / "frontend-id.txt").read_bytes() == frontend and
            (out / "str-eq/main.at").read_bytes() == SMOKE and
            all(data["smoke"][key] == value for key, value in project_evidence(out, exe, "smoke").items()),
            f"changed-promotion {n}")
    return dict(stage=n, manifest_sha256=sha(out / "promotion.json"), image=str(exe),
                image_sha256=data["image_sha256"], frontend=frontend.decode().splitlines())


def admit(root, old, pin, digest):
    root, old = Path(root).absolute(), Path(old).absolute()
    require(sha(root / "promotions.json") == digest, "promotion-pin")
    build = admit_historical(old, pin)
    record = read(root / "promotions.json")
    actual = [verify_stage(root, n, old, pin, build) for n in ("step1", "step2")]
    require(record == {"schema": "m85.windows-frozen-stages/1", "race_digest": pin,
                       "stages": actual}, "stale-promotions")
    return Path(actual[1]["image"]), actual[1]["image_sha256"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--frozen-race", required=True, type=Path)
    parser.add_argument("--race-digest", required=True)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--stage", choices=["step1", "step2", "seal", "verify", "all"], default="all")
    parser.add_argument("--digest", help="Independent SHA-256 of promotions.json for verify")
    parser.add_argument("--resume-from", type=Path, help="Read-only retained step1 directory for S reuse")
    parser.add_argument("--transition-sha256", help="Independent pin of the retained transition.abc")
    args = parser.parse_args()
    if args.resume_from is not None or args.transition_sha256 is not None:
        if args.stage != "step1" or not (args.resume_from and args.transition_sha256):
            parser.error("S reuse requires --stage step1 --resume-from DIR --transition-sha256 HEX")
        prior = args.resume_from.absolute()
        if prior.is_relative_to(args.out.absolute()) or args.out.absolute().is_relative_to(prior):
            parser.error("S reuse requires a separate output root")
    old, root = args.frozen_race.absolute(), args.out.absolute()
    pin = args.race_digest
    require(race.native_target() == race.WINDOWS_TARGET, "wrong-host")
    for path in (old, root):
        require(not any(is_link(p) or (p / ".git").exists() for p in (path, *path.parents)),
                f"invalid-root {path}")
    require(not old.is_relative_to(root) and not root.is_relative_to(old), "overlapping-directories")
    if args.stage == "verify":
        print(admit(root, old, pin, args.digest))
        return
    root.mkdir(parents=True, exist_ok=True)
    build = admit_historical(old, pin)
    for stage in (step1, step2):
        n = stage.__name__
        if args.stage not in ("all", n):
            continue
        require(not (root / n).exists() and not is_link(root / n), "expected-fresh-stage")
        if args.resume_from is not None:
            result = stage(root / n, old, build, prior=prior, transition_pin=args.transition_sha256)
        else:
            result = stage(root / n, old, build)
        require(admit_historical(old, pin) == build, "historical-input-changed")
        result.update(schema="m85.windows-frozen-promotion/1", stage=n, race_digest=pin,
                      tag=race.TAG, commit=race.COMMIT, overlay_commit=PROMOTION,
                      target=race.WINDOWS_TARGET, toolchain=build["toolchain"])
        save(root / n / "promotion.json", result)
        print(json.dumps(verify_stage(root, n, old, pin, build)), flush=True)
    if args.stage in ("seal", "all"):
        stages = [verify_stage(root, n, old, pin, build) for n in ("step1", "step2")]
        digest = save(root / "promotions.json", dict(schema="m85.windows-frozen-stages/1",
                      race_digest=pin, stages=stages))
        print(f"promotions_sha256={digest}")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, KeyError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
