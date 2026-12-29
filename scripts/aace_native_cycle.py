#!/usr/bin/env python3
"""PLAN-1520 cold experiments. Only consume explicitly prepared development tools.

Preparation and tracing are separate from performance measurement. Never publish
these local images as a gen-next preparation or certification input.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import time

import m8_c1_three_path_recovery as recovery
import m8_sdk_package as package

REPO = Path(__file__).resolve().parents[1]
SEED = "d0322cf68e806fb04f0b744d579da8e97b8b13cbf4900db6144b6c83c3478124"
TARGET = "aarch64-unknown-linux-gnu"


def require(ok, detail):
    if not ok:
        raise ValueError(detail)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def sha(path):
    require(path.is_absolute() and path.resolve(strict=True) == path, f"path: {path}")
    return digest(path.read_bytes())


def write(path, value):
    with path.open("x", encoding="utf8") as f:
        json.dump(value, f, indent=2, ensure_ascii=False)
        f.write("\n")


def local(path, scope):
    require(path.is_absolute() and path == path.resolve() and path != scope
            and path.is_relative_to(scope), f"outside plan: {path}")
    return path


def disjoint(*paths):
    for i, path in enumerate(paths):
        for other in paths[:i]:
            require(not path.is_relative_to(other) and not other.is_relative_to(path),
                    f"overlapping directories: {path} and {other}")


def freeze(source, dest):
    expected = sha(source)
    with dest.open("xb") as f, source.open("rb") as inp:
        shutil.copyfileobj(inp, f)
    dest.chmod(0o500)
    require(sha(dest) == expected, f"changed: {source}")
    return expected


def prepare(root, seed, linker):
    """Pin an admitted historical seed. All other inputs are local dev builds."""
    recovery.admit_seed_binary(seed, expected_sha256=SEED)
    require(sha(seed) == SEED, "unverified seed")
    root.mkdir()
    start = root / "seed"
    start.mkdir()
    debug = REPO / "target/debug"
    identity = {
        "schema": "aace-native-seed/1",
        "directory": str(start),
        "seed_sha256": freeze(seed, start / "compiler.elf"),
        "bridge_sha256": freeze(debug / "ace-aac-bridge", start / "bridge"),
        "gen_next_sha256": freeze(debug / "gen-next", root / "gen-next"),
        "runtime_sha256": freeze(REPO / "target/runtime-dev/libace_collections_runtime.a",
                                 start / "collections.a"),
        "lld_sha256": sha(linker),
        "rust_lld_sha256": sha(linker.parents[1] / "rust-lld"),
        "lock_sha256": sha(REPO / "Cargo.lock"),
    }
    require(identity["seed_sha256"] == SEED, "seed changed during admission")
    write(start / "experiment.json", identity)
    return identity


def cold_command(root, generation, kind, *, fresh=True):
    require(kind in {"boot", "compiler"} and 1 <= generation <= 33, "generation")
    parent = root / ("seed" if generation == 1 else f"compiler-{generation - 1}")
    child = root / f"{kind}-{generation}"
    if fresh:
        require(not child.exists() and not child.is_symlink(), "existing output")
    return [str(root / "gen-next"), "--experiment-parent", str(parent / "experiment.json"),
            "--target", "linux-arm64", "--no-cache",
            *(["--compiler-entry"] if kind == "compiler" else []), str(parent), str(child)]


def check_generation(root, number, kind):
    """Check the independent consumer view, including every transition and its probes."""
    cmd = cold_command(root, number, kind, fresh=False)
    parent, child = map(Path, cmd[-2:])
    if number > 1:
        check_generation(root, number - 1, "compiler")
    else:
        seed = json.loads((parent / "experiment.json").read_bytes())
        require(seed["schema"] == "aace-native-seed/1" and seed["directory"] == str(parent)
                and seed["seed_sha256"] == sha(parent / "compiler.elf") == SEED
                and seed["bridge_sha256"] == sha(parent / "bridge")
                and seed["runtime_sha256"] == sha(parent / "collections.a")
                and seed["gen_next_sha256"] == sha(root / "gen-next")
                and seed["lock_sha256"] == sha(REPO / "Cargo.lock"), "seed identity")
    receipt = json.loads((child / "experiment.json").read_bytes())
    name = kind + ".elf"
    require(receipt["schema"] == "aace-native-generation/2" and receipt["image"] == name
            and receipt["directory"] == str(child)
            and receipt["parent_sha256"] == sha(parent / "experiment.json"), "wrong generation")
    for field, filename in (("image", name), ("inventory", "inventory.txt"),
                            ("abc", "s.abc"), ("report", "compile-report.txt"),
                            ("link", "experiment-link.txt")):
        require(receipt[field + "_sha256"] == sha(child / filename), f"{field} identity")
    require(not any((child / f).exists() for f in ("tools.manifest", "compile.manifest",
                                                  "generation.manifest")), "normal manifest")
    info = package.inspect_elf64_bytes((child / name).read_bytes())
    require(info["static_elf"] and info["e_machine"] == package.ELF_MACHINE_AARCH64, "wrong ELF")
    project = child / "s-project"
    modules = (child / "inventory.txt").read_text().splitlines()
    actual = sorted(p.relative_to(project).with_suffix("").as_posix()
                    for p in project.rglob("*.at") if p != project / "main.at")
    require(modules == ["main", *actual], "unexpected module closure")
    locked = sorted((REPO / "tests/aac-syntax/fixtures/aace-frontend/aac").glob("*.at"))
    require(len(locked) == 5 and all(sha(f) == sha(project / f.name) for f in locked),
            "generated frontend")
    if kind == "compiler":
        probe = child / "compiler-smoke/s.abc"
        check = subprocess.run([root / "gen-next", "--blake3", probe],
                               capture_output=True, text=True, check=True, timeout=3)
        require(receipt["probe"] == "compiler-smoke=" + check.stdout.strip(), "compiler probe")
    else:
        require(receipt["probe"] == "boot-exit=1123076701", "wide boot exit")
    return receipt


# The first project is the two-module SDK consumer. Expected values and
# rejections are independent of the compiler under observation.
MAIN = """use app.util.compute
fn main() int {
    let base = 10
    return compute(base, 4) + 2
}
"""
UTIL = """pub fn compute(a int, b int) int {
    var acc = 0
    var i = 0
    for (i < b) {
        acc = acc + a
        i = i + 1
    }
    return acc
}
"""
PLUS = UTIL.replace("return acc", "return acc + 1")
SIG = UTIL.replace("b int)", "b int, pad int)").replace("return acc", "return acc + pad")
COLLECTION = "fn main() int { let xs = List<int>.new(); xs.push(40); return xs.get(0) + 2 }\n"
BROKEN = "pub fn broken() int { return no_such_ident }\n"
CASES = (
    ("clean", MAIN, UTIL, 42),
    ("body", MAIN, PLUS, 43),
    ("undo", MAIN, UTIL, 42),
    ("signature", MAIN.replace("base, 4)", "base, 4, 0)"), SIG, 42),
    ("arity", MAIN, SIG, ("resolve", "source.argument", 0, "compute(base, 4)")),
    ("missing", "use app.util.broken\nfn main() int { return broken() }\n", BROKEN,
     ("semantic", "bind.unresolved", 1, "no_such_ident")),
    ("restore", MAIN, UTIL, 42),
    ("reopen", MAIN, UTIL, 42),
    ("hosted", COLLECTION, None, 42),
    ("arithmetic", "fn main() int { return 19 + 23 }\n", None, 42),
    ("text", 'fn main() int { return "abc".len() + 39 }\n', None, 42),
)


def joined(lines):
    """A pipe write may start before a traced worker's execve has returned."""
    events, pending = [], {}
    for line in lines:
        pid, op = line.split(maxsplit=1)
        # strace --seccomp-bpf can show an unclassified thread exit as
        # "???( <unfinished ...>". Only join the two requested syscalls.
        if not op.startswith(("write(", "execve(", "<... write resumed>", "<... execve resumed>")):
            continue
        if op.endswith("<unfinished ...>"):
            require(pid not in pending, "nested syscall")
            pending[pid] = len(events)
            events.append(op.removesuffix("<unfinished ...>").rstrip())
        elif op.startswith("<... "):
            idx = pending.pop(pid)
            require(op.split()[1] == events[idx].split("(")[0], "mismatched syscall")
            events[idx] += op.split("resumed>", 1)[1]
        else:
            events.append(op)
    require(not pending, "incomplete trace")
    return events


def trace_events(lines):
    """Decode strace -f -xx records for these small projects, fail on truncated frames."""
    commands, requests = [], []
    for line in joined(lines):
        if "execve(" in line or r'"\x41\x51\x30\x31' in line:
            raw = line.split('"')[1]
            data = bytes.fromhex(raw.replace("\\x", ""))
            if "execve(" in line:
                require(line.endswith("= 0"), f"exec failed: {data!r}")
                commands.append(Path(data.decode()))
            else:
                n = int.from_bytes(data[4:8], "little")
                size = int.from_bytes(data[8:12], "little")
                require(len(data) == 44 + n + size and size > 0 and line.endswith(f"= {len(data)}"), "incomplete AQ01")
                meta = json.loads(data[44:44 + n])
                requests.append((meta, data[44 + n:]))
    return commands, requests


def route(requests, abc, hosted):
    require(len(requests) == 1 and requests[0][1] == abc, "wrong ABC in Bridge request")
    meta = requests[0][0]
    require(len(abc) >= 8, "missing ABC profile")
    profile = int.from_bytes(abc[6:8], "little")
    schema = {1: "probe", 2: "data", 3: "owned", 4: "collections", 6: "closures", 7: "entry-unit"}
    require(profile in schema and (not hosted or profile in (4, 6)), "profile")
    mode, abi, execution = (
        ("native_hosted_collections", "mn.collections.cell/3", "native-hosted-collections")
        if profile in (4, 6) else ("native_objects", "aapcs64/priv-i32-bool-v1", "native-object")
    )
    require(meta["mode"] == mode and meta["owner"] == "app.main"
            and meta["domains"] == dict(build=TARGET, host=TARGET, target=TARGET,
                                        abi=abi, execution=execution)
            and meta["mir_schema"] == f"auto.mir.av-{schema[profile]}/1"
            and meta["options"]["remaining_ms"] == 30000
            and meta["options"]["lang_nonce"] % 2 == 1, "Bridge route")
    return {"profile": profile, "mode": mode, "abi": abi}


def rejection(case, rec, report):
    _, main, util, (stage, code, mod, token) = case
    data = (main, util)[mod].encode()
    start = data.index(token.encode())
    span = f"{start}..{start + len(token.encode())}"
    first = rec["diagnostics"][0]
    require(first["code"] == code and first["stage"] == stage
            and first["location"] == f"module={mod} span={span}"
            and report.splitlines()[0].split()[:4] == ["ERROR", code, str(mod), span],
            f"wrong first diagnostic: {first}")


def consumer(root, sdk, pin, cli, linker):
    """Run a traced control. This lane deliberately produces no timing samples."""
    rust_lld = linker.parents[1] / "rust-lld"
    manifest = json.loads((sdk / "sdk-manifest.json").read_bytes())
    tools = {k: v["sha256"] for k, v in manifest["tools"].items()}

    def identities():
        valid = package.validate_sdk_dir(sdk)
        require(valid["valid"] and valid["sdk_digest"] == pin, "SDK identity")
        return dict(cli=sha(cli), linker=sha(linker), rust_lld=sha(rust_lld), sdk=pin,
                    frontend=manifest["frontend_digest"], tools=tools,
                    lock=sha(REPO / "Cargo.lock"))

    stamp = identities()
    root.mkdir()
    env = {"ACE_LINUX_ELF_LINKER": str(linker), "TMPDIR": os.environ["TMPDIR"],
           "PATH": "/usr/bin:/bin", "LC_ALL": "C"}

    def run_case(case, project, cache):
        start = time.monotonic_ns()
        name, main, util, expected = case
        out = root / name
        out.mkdir()
        files = {"main.at": main}
        if util is not None:
            files["util.at"] = util
        for filename, text in files.items():
            path = project / filename
            if not path.exists() or path.read_bytes() != text.encode():
                path.write_bytes(text.encode())
        before = set(cache.rglob("build-compile.txt"))
        elf = out / "app.elf"
        argv = [str(cli), "--ace-impl=auto", "--sdk-root", str(sdk), "--cache-dir", str(cache),
                "build", "--project", str(project), "--out", str(elf), "--verify-run"]
        trace = out / "trace"
        result = subprocess.run(["strace", "--seccomp-bpf", "-s", "16384", "-f", "-xx", "-e", "trace=execve,write",
                                 "-o", str(trace), *argv], cwd=root, capture_output=True,
                                timeout=8, env=env)
        (out / "receipt.json").write_bytes(result.stdout)
        (out / "stderr").write_bytes(result.stderr)
        rec = json.loads(result.stdout)
        require(rec["schema"] == "m8.aace-cli-receipt/1" and rec["ace_impl"] == "auto"
                and rec["command"] == "build" and rec["sdk_digest"] == pin
                and rec["tool_sha256"] == tools and rec["project_rs_invocations"] == 0
                and rec["race_invocations"] == 0, f"{name}: CLI identity")
        report_path, = set(cache.rglob("build-compile.txt")) - before
        require(report_path.parent.parent == Path(rec["cache_dir"]), "cache namespace")
        report = report_path.read_text().rstrip()
        abc_file = report_path.with_name("s.abc")
        commands, requests = trace_events(trace.read_text().splitlines())
        expected_chain = [cli, sdk / "bin/aac1053-compile.exe"]
        source = {k: digest(v.encode()) for k, v in files.items()}
        require(source == {p.name: sha(p) for p in project.iterdir()}, "changed project")
        row = dict(case=name, source=source, argv=argv, report=report, rc=result.returncode)
        if isinstance(expected, tuple):
            require(result.returncode == 1 and rec["ok"] is False and rec["verdict"] == "diagnostics"
                    and rec["aace_invocations"] == 1 and not requests
                    and not elf.exists() and not abc_file.exists(), f"{name}: false acceptance")
            rejection(case, rec, report)
        else:
            require(rec["aace_invocations"] == 2, f"{name}: did not reach Bridge")
            abc = abc_file.read_bytes()
            require(report == f"MIR aac.base-mir/1 {len(abc)}" and rec["abc_sha256"] == digest(abc)
                    and rec["abc_bytes"] == len(abc), "ABC identity")
            row.update(route(requests, abc, name == "hosted"))
            capabilities = recovery.parse_abc_header_caps(abc)[3]
            requested = requests[0][0]["capabilities"]
            row.update(abc_capabilities=capabilities, requested=requested)
            expected_chain.append(sdk / "bin/ace-aac-bridge.exe")
            if name == "text" and rec["ok"] is False:
                # Additional probe, ineligible for timing when the SDK cannot link it.
                error = rec["error"]
                refusal = json.loads(error["message"].removeprefix("bridge failure: "))
                require(result.returncode == 3 and error["code"] == "aace.bridge/rejected"
                        and refusal["kind"] == "admission" and refusal["code"] == "bridge.capability"
                        and capabilities == ["ac.runtime.text.v1"] and requested == []
                        and not elf.exists(), "unexpected text failure")
                row.update(gap=refusal["code"], expected=expected, abc=digest(abc))
            else:
                require(result.returncode == 0 and rec["ok"] is True and rec["verdict"] == "built",
                        f"{name}: build failed, {report}")
                require(requested == capabilities, "capability mismatch")
                expected_chain += [linker, rust_lld, elf]
                info = package.inspect_elf64_bytes(elf.read_bytes())
                require(rec["elf_path"] == str(elf) and sha(elf) == rec["elf_sha256"]
                        and rec["elf_static_aarch64"] and info["static_elf"]
                        and info["e_machine"] == package.ELF_MACHINE_AARCH64, "ELF identity")
                actual = subprocess.run([str(elf)], cwd=out, env={}, capture_output=True, timeout=1)
                require(actual.returncode == rec["verify_run_exit_code"] == expected, f"{name}: wrong exit")
                row.update(value=actual.returncode, abc=digest(abc), elf=sha(elf))
        require(commands == expected_chain, f"{name}: unexpected process chain {commands}")
        row["elapsed_ns"] = time.monotonic_ns() - start
        return row

    def sequence(label, cases):
        project = root / (label + "-project")
        project.mkdir()
        return [run_case(case, project, root / (label + "-cache")) for case in cases]

    # Preserve the entire edit/reject/restore chain in one directory. Independent
    # single-module controls share neither input files nor caches with it.
    with ThreadPoolExecutor(max_workers=2) as pool:
        probes = pool.submit(sequence, "single", [case for case in CASES if case[2] is None])
        rows = sequence("edit", [case for case in CASES if case[2] is not None])
        rows.extend(probes.result())
    require([row["case"] for row in rows] == [case[0] for case in CASES], "case mismatch")
    require(stamp == identities(), "changed tools")
    write(root / "control.json", dict(schema="aace-traced-control/1", inputs=stamp, rows=rows))
    return [(r["case"], r.get("value", r.get("gap", r["report"]))) for r in rows]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", required=True, type=Path)
    parser.add_argument("--suite", required=True, choices=["prepare", "control", "generation", "inspect"])
    parser.add_argument("--kind", choices=["compiler", "boot"], default="compiler")
    parser.add_argument("--number", type=int, default=1)
    parser.add_argument("--seed", type=Path)
    parser.add_argument("--sdk", type=Path)
    parser.add_argument("--sdk-digest")
    args = parser.parse_args()
    scope = Path(os.environ["AUTO_PLAN_ARTIFACTS"])
    require(scope.is_absolute() and scope.resolve(strict=True) == scope
            and scope.name == "plan-1520", "set AUTO_PLAN_ARTIFACTS to the plan-1520 directory")
    root = local(args.root, scope)
    scratch = local(Path(os.environ["TMPDIR"]), scope)
    require(scratch.is_dir(), "missing scratch")
    disjoint(root, scratch)
    linker = Path(os.environ["ACE_LINUX_ELF_LINKER"])
    if args.suite in ("generation", "inspect"):
        start = json.loads((root / "seed/experiment.json").read_text())
        require(sha(linker) == start["lld_sha256"] and
                sha(linker.parents[1] / "rust-lld") == start["rust_lld_sha256"], "linker identity")
        require(sha(root / "gen-next") == start["gen_next_sha256"], "gen-next identity")
        if args.suite == "generation":
            cmd = cold_command(root, args.number, args.kind)
            env = dict(os.environ, ACE_AAC_COLLECTIONS_LIB=str(root / "seed/collections.a"))
            subprocess.run(cmd, cwd=root, env=env, check=True)
        print(json.dumps(check_generation(root, args.number, args.kind), indent=2))
    if args.suite == "control":
        require(args.sdk and args.sdk_digest, "provide --sdk and --sdk-digest")
        disjoint(root, scratch, args.sdk)
        print(consumer(root, local(args.sdk, scope), args.sdk_digest,
                       REPO / "target/debug/examples/m8-aace-cli", linker))
    if args.suite == "prepare":
        require(args.seed is not None, "provide the verified seed copy with --seed")
        print(json.dumps(prepare(root, local(args.seed, scope), linker), indent=2))


if __name__ == "__main__":
    main()
