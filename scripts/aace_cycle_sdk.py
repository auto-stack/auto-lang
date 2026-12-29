#!/usr/bin/env python3
"""PLAN-1520 explicit SDK preparation, outside all measured and daily lanes.

First build aace-prepare-aa2r (ace-aac-gen1-conformance, dev example), the
Bridge and both runtime-dev archives. --generation is a pinned compiler-N
from aace_native_cycle.py. --root must be a fresh sibling under the plan.
AAV and the generator use the admitted seed. AA2R uses the Direct AC host.
There is no implicit Cargo build or fallback to historical SDK tools.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import time

import aace_native_cycle as cycle
from aace_native_cycle import REPO, disjoint, local, package, recovery, require, sha, write

DRIVER = REPO / "target/debug/examples/aace-prepare-aa2r"
DRIVER_RS = REPO / "tests/aac-gen1/examples/aace-prepare-aa2r.rs"
FRONTEND = REPO / "tests/aac-syntax/fixtures/aace-frontend/aac"
PARSER = REPO.parent / "auto-parser"
RUNTIME = REPO / "target/runtime-dev"
COLLECTIONS = "libace_collections_runtime.a"
TEXT = "libac_text_runtime.a"


def check_paths(scope, temp, generation, root):
    require(scope.is_absolute() and scope.resolve(strict=True) == scope
            and scope.name == "plan-1520", "set AUTO_PLAN_ARTIFACTS to the plan-1520 directory")
    for path in (temp, generation, root):
        local(path, scope)
    require(temp.is_dir() and generation.is_dir(), "missing temp or generation directory")
    disjoint(temp, generation.parent, root)
    require(not root.exists() and not root.is_symlink(), "existing SDK output")
    match = re.fullmatch(r"compiler-([1-9][0-9]*)", generation.name)
    require(match, "expected compiler-N")
    return int(match[1])


def snapshot(generation, number, lld):
    chain = generation.parent
    receipt = cycle.check_generation(chain, number, "compiler")
    seed = json.loads((chain / "seed/experiment.json").read_bytes())
    require(sha(lld) == seed["lld_sha256"]
            and sha(lld.parents[1] / "rust-lld") == seed["rust_lld_sha256"], "wrong linker")
    require(sha(RUNTIME / COLLECTIONS) == seed["runtime_sha256"], "wrong runtime")
    require(sha(REPO / "target/debug/ace-aac-bridge") == seed["bridge_sha256"], "wrong Bridge")
    # Bind the complete AA2R and AAV source sets, including any new files.
    resources = [p for path in ("aa2r", "aav", "stdlib/ace/asm", "stdlib/ace/sys", "stdlib/ace/std")
                 for p in sorted((REPO / path).rglob("*.at"))]
    resources.extend([REPO / "grammars/auto-source.at", DRIVER_RS, DRIVER, RUNTIME / TEXT])
    return dict(seed=seed, receipt=receipt, pin=sha(generation / "experiment.json"),
                files={str(p.relative_to(REPO)): sha(p) for p in resources})


def direct_aa2r(root, seed, inputs):
    env = {k: os.environ[k] for k in ("AUTO_PLAN_ARTIFACTS", "TMPDIR", "ACE_LINUX_ELF_LINKER")}
    env.update(ACE_AAC_COLLECTIONS_LIB=str(seed / "collections.a"), LC_ALL="C", PATH="/usr/bin:/bin")
    proc = subprocess.run([DRIVER, root / "aa2r"], cwd=REPO, env=env,
                          stdout=subprocess.PIPE, check=True, timeout=180)
    record = json.loads(proc.stdout)
    require(record["driver_sha256"] == inputs["files"][str(DRIVER_RS.relative_to(REPO))],
            "stale AA2R driver")
    require(record["sources"] == {k: v for k, v in inputs["files"].items() if k.startswith("aa2r/")},
            "AA2R source mismatch")
    require(record["image_sha256"] == sha(root / "aa2r/aa2r"), "AA2R image mismatch")
    return record


def materialize_aav(src, files):
    src.mkdir()
    (src / "std").mkdir()
    texts = []
    for path, expected in files.items():
        if not path.startswith("aav/"):
            continue
        dest = src / ("main.at" if path == "aav/driver/aav_main.at" else Path(path).name)
        with dest.open("xb") as out:
            out.write((REPO / path).read_bytes())
        require(sha(dest) == expected, f"AAV source mismatch: {path}")
        texts.append(dest.read_text())
    require((src / "main.at").is_file() and len(texts) == 7, "AAV module closure")
    for name, text in recovery._collect_reachable_std_modules(texts, REPO).items():
        (src / "std" / (name + ".at")).write_text(text)
    return recovery._build_inventory(src)


def materialize_generator(src, commit):
    actual = subprocess.check_output(["git", "-C", PARSER, "rev-parse", "HEAD"], text=True).strip()
    require(actual == commit, "wrong parser commit")
    modules = recovery.materialize_auto_parser_auto_project(src, PARSER)
    for name in recovery.m8_audit.PLAN022_AUTOPARSER_MODULES:
        path = "bootstrap/auto-parser-auto/" + name
        require(sha(PARSER / path) == sha(src / name) ==
                cycle.digest(recovery.git_show_bytes(PARSER, f"{commit}:{path}")),
                f"wrong parser source: {name}")
    return modules


def seed_tool(root, name, seed, lld, inputs, parser_commit):
    out = root / name
    out.mkdir()
    src = out / "src"
    if name == "aav":
        modules = materialize_aav(src, inputs["files"])
        owner = "app.main"
    else:
        modules = materialize_generator(src, parser_commit)
        owner = "aac1508.auto-parser-auto"

    def sources():
        return {module: sha(src / (module + ".at")) for module in modules}

    before = sources()
    abc, ms = recovery.compile_auto_project(seed / "compiler.elf", src, modules, out / "s.abc",
                                            out / "report", steps=2_000_000_000)
    link = recovery.bridge_and_link_static_elf64(
        abc, seed / "bridge", lld, seed / "collections.a", out / "obj", out / name, owner)
    require(before == sources() and link["elf_sha256"] == sha(out / name), f"changed {name}")
    return dict(sources=before, abc=cycle.digest(abc), compile_ms=ms, link=link)


def smoke(args):
    proc = subprocess.run(args, env={}, capture_output=True, check=True, text=True, timeout=5)
    recovery.b4_verify.assert_zero_mn_coll_leaks(proc.stderr, args[0].name)
    return proc.stdout


def check_images(manifest, images, frontend):
    require({k: v["sha256"] for k, v in manifest["tools"].items()} == images,
            "unexpected tool digest")
    require(manifest["frontend_digest"] == frontend["aggregate_sha256"]
            and {Path(v["rel_path"]).name: v["sha256"] for v in manifest["frontend_files"]}
            == frontend["modules_sha256"], "generator output mismatch")


def assemble(root, generation, number, lld):
    seed = generation.parent / "seed"
    inputs = snapshot(generation, number, lld)
    root.mkdir()
    start = time.monotonic_ns()
    aa2r = direct_aa2r(root, seed, inputs)
    after_aa2r = time.monotonic_ns()
    aav = seed_tool(root, "aav", seed, lld, inputs, aa2r["parser_commit"])
    after_aav = time.monotonic_ns()
    apa = seed_tool(root, "auto-parser-auto.elf", seed, lld, inputs, aa2r["parser_commit"])
    generator = Path(apa["link"]["elf_path"])
    frontend = recovery.run_auto_parser_auto_emit_aac(
        generator, REPO / "grammars/auto-source.at", root / "frontend", FRONTEND)
    after_apa = time.monotonic_ns()

    sdk = root / "sdk"
    require(not sdk.exists() and not sdk.is_symlink(), "existing SDK directory")
    built = package.build_sdk(
        sdk, aac_bin=generation / "compiler.elf", bridge_bin=seed / "bridge",
        aav_bin=Path(aav["link"]["elf_path"]), aa2r_bin=root / "aa2r/aa2r",
        apa_bin=generator, runtime_dir=RUNTIME, repo_root=REPO)
    manifest = json.loads((sdk / package.SDK_MANIFEST_FILENAME).read_bytes())
    check_images(manifest, {
        "aac": inputs["receipt"]["image_sha256"], "ace_aac_bridge": inputs["seed"]["bridge_sha256"],
        "aav": aav["link"]["elf_sha256"], "aa2r": aa2r["image_sha256"],
        "auto_parser_auto": apa["link"]["elf_sha256"],
    }, frontend)
    require(smoke([sdk / "bin/aa2r", "version"]).strip() == "aa2r/1 pure-auto-full",
            "AA2R version")
    aav_out = smoke([sdk / "bin/aav", generation / "compiler-smoke/s.abc"])
    require(re.fullmatch(r"STATUS=OK\nCODE=ok\nRESULT=i32:42\nSTEPS=[1-9]\d*\nLIVE_ALLOCS=0\n", aav_out),
            f"AAV witness: {aav_out!r}")
    require(snapshot(generation, number, lld) == inputs, "changed SDK inputs")
    validation = package.validate_sdk_dir(sdk)
    require(validation["valid"] and validation["sdk_digest"] == built["sdk_digest"],
            "changed SDK output")
    elapsed_ns = dict(aa2r=after_aa2r - start, aav=after_aav - after_aa2r,
                      generator=after_apa - after_aav, package=time.monotonic_ns() - after_apa)
    write(root / "prepare-sdk.json", dict(schema="aace-sdk-preparation/1", inputs=inputs,
          direct_aa2r=aa2r, seed_aav=aav, seed_generator=apa, frontend=frontend, sdk=built,
          aav_witness=aav_out, elapsed_ns=elapsed_ns))
    return dict(**built, elapsed_ns=elapsed_ns)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generation", required=True, type=Path)
    parser.add_argument("--root", required=True, type=Path)
    args = parser.parse_args()
    number = check_paths(Path(os.environ["AUTO_PLAN_ARTIFACTS"]), Path(os.environ["TMPDIR"]),
                         args.generation, args.root)
    print(json.dumps(assemble(args.root, args.generation, number,
                              Path(os.environ["ACE_LINUX_ELF_LINKER"])), indent=2))


if __name__ == "__main__":
    main()
