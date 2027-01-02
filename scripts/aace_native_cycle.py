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
# Independently materialized from this Plan's reviewed subject (T-01). A new
# subject needs a new preflight, never derive this baseline from a child ELF.
SUBJECTS = {
    "compiler": "36cadadde7432210c7c918db2dde4cb865063db8e1a395b538faa187540628d5",
    "boot": "ad3328da86530fdb988268d61e2859008fe9bbdcceaf15db42d13da2601d1a18",
}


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


def check_lane(root, preparation):
    require((root.name == "preparation-3600") == preparation, "wrong preparation root or mode")


def preparation_record(number):
    if number == 0:
        return dict(descendant_compile_seconds=3600, timing_eligible=False)
    return dict(parent_compile_seconds=900 if number == 1 else 3600, timing_eligible=False)


def check_lane_record(record, number, preparation):
    if preparation:
        schema = "aace-preparation-generation/1" if number else "aace-preparation-seed/1"
        require(record["schema"] == schema and record.get("preparation") == preparation_record(number)
                and record["preparation"]["timing_eligible"] is False, "wrong preparation budget or identity")
    else:
        schema = "aace-native-generation/2" if number else "aace-native-seed/1"
        require(record["schema"] == schema and "preparation" not in record, "wrong baseline identity")


def prepare(root, seed, linker, runtime=None, runtime_sha256=None, *, preparation=False):
    """Pin an admitted historical seed. All other inputs are local dev builds."""
    check_lane(root, preparation)
    if preparation:
        require(runtime is not None and runtime_sha256 and sha(runtime) == runtime_sha256,
                "preparation requires its own pinned runtime")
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
        "runtime_sha256": freeze(runtime or REPO / "target/runtime-dev/libace_collections_runtime.a",
                                 start / "collections.a"),
        "lld_sha256": sha(linker),
        "rust_lld_sha256": sha(linker.parents[1] / "rust-lld"),
        "lock_sha256": sha(REPO / "Cargo.lock"),
    }
    require(identity["seed_sha256"] == SEED, "seed changed during admission")
    if preparation:
        identity.update(schema="aace-preparation-seed/1", preparation=preparation_record(0))
    if runtime is not None or runtime_sha256 is not None:
        require(runtime is not None and identity["runtime_sha256"] == runtime_sha256,
                "runtime changed during admission")
    write(start / "experiment.json", identity)
    write(root / "seed.pin", sha(start / "experiment.json"))
    return identity


def cold_command(root, generation, kind, *, fresh=True, preparation=False):
    check_lane(root, preparation)
    require(kind in {"boot", "compiler"} and 1 <= generation <= (3 if preparation else 33), "generation")
    parent = root / ("seed" if generation == 1 else f"compiler-{generation - 1}")
    child = root / f"{kind}-{generation}"
    if fresh:
        for path in (child, child.with_suffix(".pin"), child.with_suffix(".json")):
            require(not path.exists() and not path.is_symlink(), "existing output")
    return [str(root / "gen-next"), "--experiment-parent", str(parent / "experiment.json"),
            "--target", "linux-arm64", "--no-cache",
            *(["--experiment-preparation"] if preparation else []),
            *(["--compiler-entry"] if kind == "compiler" else []), str(parent), str(child)]


def generation_env(root, number, published=None):
    parent = "seed" if number == 1 else f"compiler-{number - 1}"
    pin = json.loads((root / (parent + ".pin")).read_bytes())
    if number > 1 or published is not None:
        require(published and published == pin, "supply the independent --parent-sha256 from publication")
    require(sha(root / parent / "experiment.json") == pin, "changed parent receipt")
    env = {key: os.environ[key] for key in ("AUTO_PLAN_ARTIFACTS", "TMPDIR", "ACE_LINUX_ELF_LINKER")}
    return dict(env, ACE_AAC_COLLECTIONS_LIB=str(root / "seed/collections.a"),
                ACE_EXPERIMENT_PARENT_SHA256=pin, PATH="/usr/bin:/bin", LC_ALL="C")


def accept_generation(root, number, kind, line, *, preparation=False):
    child = root / f"{kind}-{number}"
    tag, name, probe, *pairs = line.strip().split()
    values = dict(item.split("=", 1) for item in pairs)
    require(tag == "experiment" and name == kind and len(pairs) == 6 and
            set(values) == {"compile_ms", "bridge_ms", "link_ms", "probe_ms", "object_bytes",
                            "receipt_sha256"}, "incomplete generation")
    pin = values.pop("receipt_sha256")
    require(pin == sha(child / "experiment.json"), "changed publication")
    rec = check_generation(root, number, kind, published=pin, preparation=preparation)
    require(probe == rec["probe"], "probe identity")
    stages = {k: int(v) for k, v in values.items()}
    require(min(stages.values()) >= 0 and stages["object_bytes"] > 0, "invalid measurement")
    result = dict(stages, receipt=pin, abc_bytes=(child / "s.abc").stat().st_size,
                  elf_bytes=(child / rec["image"]).stat().st_size, image=rec["image_sha256"],
                  abc=rec["abc_sha256"], source=rec["source"])
    if preparation:
        require(stages["compile_ms"] > 0, "missing cold compilation")
        result["preparation"] = rec["preparation"]
    # Only a verified publication may become the next invocation's parent.
    write(root / (child.name + ".pin"), pin)
    return result


def subject_digest(project, modules):
    names = {path.relative_to(project).as_posix() for path in project.rglob("*")}
    require(names == {"std", *(m + ".at" for m in modules)}, "unexpected project file")
    return digest("".join(f"{m} {sha(project / (m + '.at'))}\n" for m in modules).encode())


def check_generation(root, number, kind, *, published=None, preparation=False):
    """Check the independent consumer view, including every transition and its probes."""
    cmd = cold_command(root, number, kind, fresh=False, preparation=preparation)
    parent, child = map(Path, cmd[-2:])
    if number > 1:
        check_generation(root, number - 1, "compiler", preparation=preparation)
    else:
        seed = json.loads((parent / "experiment.json").read_bytes())
        check_lane_record(seed, 0, preparation)
        require(not any((parent / f).exists() for f in ("tools.manifest", "compile.manifest",
                                                       "generation.manifest")), "normal seed manifest")
        require(seed["directory"] == str(parent)
                and seed["seed_sha256"] == sha(parent / "compiler.elf") == SEED
                and seed["bridge_sha256"] == sha(parent / "bridge")
                and seed["runtime_sha256"] == sha(parent / "collections.a")
                and seed["gen_next_sha256"] == sha(root / "gen-next")
                and seed["lock_sha256"] == sha(REPO / "Cargo.lock"), "seed identity")
    require(sha(parent / "experiment.json") ==
            json.loads((root / (parent.name + ".pin")).read_bytes()), "unbound parent")
    if published is None:
        published = json.loads((root / (child.name + ".pin")).read_bytes())
    path = child / "experiment.json"
    require(sha(path) == published, "unbound receipt")
    raw = path.read_bytes()
    require(digest(raw) == published, "changed receipt")
    receipt = json.loads(raw)
    name = kind + ".elf"
    check_lane_record(receipt, number, preparation)
    require(receipt["image"] == name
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
    require(subject_digest(project, modules) == SUBJECTS[kind], "changed subject")
    locked = sorted((REPO / "tests/aac-syntax/fixtures/aace-frontend/aac").glob("*.at"))
    require(len(locked) == 5 and all(sha(f) == sha(project / f.name) for f in locked),
            "generated frontend")
    if kind == "compiler":
        probe = child / "compiler-smoke/s.abc"
        require(sha(probe.with_name("main.at")) == digest(b"fn main() int { return 42 }\n")
                and sha(probe.with_name("compile-report.txt")) ==
                digest(f"MIR aac.base-mir/1 {probe.stat().st_size}\n".encode()), "probe inputs")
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
    """Keep syscall entry order even when a child runs before clone returns."""
    events, pending = [], {}
    calls = ("execve", "clone", "clone3", "write")
    for line in lines:
        pid, op = line.split(maxsplit=1)
        pid = int(pid)
        if op.startswith("+++ exited with "):
            events.append((pid, op))
        elif op.startswith("<... "):
            name = op.split()[1]
            if name not in calls:  # seccomp-bpf may also show unclassified thread exits
                continue
            require(pid in pending, "orphan syscall")
            idx = pending.pop(pid)
            before = events[idx][1]
            require(before.startswith(name + "("), "mismatched syscall")
            events[idx] = (pid, before + op.split("resumed>", 1)[1])
        elif op.partition("(")[0] in calls:
            require(pid not in pending, "nested syscall")
            if op.endswith("<unfinished ...>"):
                pending[pid] = len(events)
                op = op.removesuffix("<unfinished ...>").rstrip()
            events.append((pid, op))
    require(not pending, "incomplete trace")
    return events


def trace_events(lines):
    """Spark strace -f -v -xx. Only the isolated control environment is exposed."""
    execs, parents, exits, writes = [], {}, {}, []

    def unhex(raw):
        return bytes.fromhex(raw.replace("\\x", ""))

    for pid, op in joined(lines):
        if op.startswith("execve("):
            require(op.endswith("= 0"), f"exec failed: pid={pid}")
            require("..." not in op, "truncated execve")
            args, env = op.split("], [", 1)
            path, *argv = [unhex(s).decode() for s in args.split('"')[1::2]]
            environment = dict(unhex(s).decode().split("=", 1) for s in env.split('"')[1::2])
            require(argv and argv[0] == path, "wrong argv[0]")
            execs.append((pid, Path(path), argv, environment))
        elif op.startswith("clone"):
            result = int(op.rsplit("=", 1)[1].split()[0])
            if result > 0 and "CLONE_THREAD" not in op:
                require(result not in parents, "duplicate child")
                parents[result] = pid
        elif op.startswith("+++"):
            require(pid not in exits, "duplicate exit")
            exits[pid] = int(op.split()[3])
        else:
            fd = int(op[6:].split(",", 1)[0])
            data = unhex(op.split('"')[1])
            require("..." not in op and int(op.rsplit("=", 1)[1]) == len(data), "incomplete write")
            writes.append((pid, fd, data))
    return execs, parents, exits, writes


def check_processes(trace, commands, rc, expected):
    execs, parents, exits, _ = trace
    require([e[1] for e in execs] == commands, "unexpected process chain")
    pids = [e[0] for e in execs]
    # Spark's ld.lld execs rust-lld in place. Other commands are direct CLI children.
    linked = len(pids) == 6
    if linked:
        require(pids[3] == pids[4], "linker PID")
    require(len(set(pids)) == len(pids) - int(linked)
            and parents == {p: pids[0] for p in pids[1:]}, "wrong child PID")
    codes = [rc] + [0] * (len(pids) - 1)
    if linked:
        codes[-1] = expected
    require([exits.get(p) for p in pids] == codes, "wrong child exit")
    return [dict(pid=p, path=str(path), exit=exits[p]) for p, path, _, _ in execs]


def timestamped_trace(lines):
    """Preserve original argv / frame checks. Only exec and exit bound a stage."""
    plain, starts, ends = [], {}, {}
    for line in lines:
        pid, stamp, op = line.split(maxsplit=2)
        plain.append(f"{pid} {op}")
        pid = int(pid)
        sec, dot, us = stamp.partition(".")
        require(dot and sec.isdecimal() and us.isdecimal() and len(us) == 6, "bad trace clock")
        at = int(sec) * 1_000_000 + int(us)
        if op.startswith("execve("):
            # ld.lld execs rust-lld in the same process. Its one interval
            # starts at the wrapper and ends when the real linker exits.
            starts.setdefault(pid, at)
        elif op.startswith("+++ exited with "):
            ends[pid] = at
    return trace_events(plain), starts, ends


def phase_bounds(processes, starts, ends, outer_ns):
    """Diagnostic elapsed microseconds, not A/A samples. Stages never overlap."""
    ids = list(dict.fromkeys(row["pid"] for row in processes))
    require(len(ids) in (2, 3, 5) and set(ids) == starts.keys() and set(ids) <= ends.keys(),
            "missing trace boundary")
    cli = ids[0]
    total = ends[cli] - starts[cli]
    require(0 < total * 1000 <= outer_ns, "trace clock outside command")
    cursor = starts[cli]
    spans = {}
    for name, pid in zip(("aac", "bridge", "link", "verify_run"), ids[1:]):
        require(cursor <= starts[pid] < ends[pid] <= ends[cli], "overlap or invalid child clock")
        spans[name] = ends[pid] - starts[pid]
        cursor = ends[pid]
    return dict(cli_us=total, children_us=spans, residual_us=total - sum(spans.values()))


def bridge_frame(raw, magic):
    n = int.from_bytes(raw[4:8], "little")
    size = int.from_bytes(raw[8:12], "little")
    require(raw.startswith(magic) and n and 44 + n + size == len(raw), f"incomplete {magic!r}")
    meta, payload = raw[44:44 + n], raw[44 + n:]
    require(recovery.b4_verify._aq01_body_hash(meta, payload) == raw[12:44], "Bridge checksum")
    return json.loads(meta), payload


def exchange(trace, abc, manifest, hosted):
    execs, _, _, writes = trace
    cli, bridge = execs[0][0], execs[2][0]
    requests = [(p, fd, data) for p, fd, data in writes if data.startswith(b"AQ01")]
    require(len(requests) == 1 and requests[0][0] == cli and requests[0][1] > 2, "AQ01 writer")
    request = requests[0][2]
    # The Bridge writes header, metadata and objects in multiple stdout chunks.
    response = b"".join(data for p, fd, data in writes if p == bridge and fd == 1)
    require(all((p, fd) == (bridge, 1) for p, fd, data in writes if data.startswith(b"AR01")),
            "AR01 writer")
    meta, payload = bridge_frame(request, b"AQ01")
    reply, objects = bridge_frame(response, b"AR01")
    row = route([(meta, payload)], abc, hosted)
    blake3 = recovery.b4_verify.blake3_hash
    inputs = dict(source=abc, grammar=manifest["frontend_digest"].encode(),
                  passes=manifest["tools"]["aac"]["sha256"].encode(),
                  stdlib=manifest["stdlib_digest"].encode(), dependencies=manifest["sdk_digest"].encode())
    require(meta["inputs"] == {k: list(blake3(v)) for k, v in inputs.items()}
            and meta["globals"] == [] and meta["initializers"] == [], "AQ01 inputs")
    require(reply["id"] == meta["id"] and reply["request_hash"] == list(request[12:44]), "AR01 identity")
    row.update(requested=meta["capabilities"], bridge=dict(id=bytes(meta["id"]).hex(),
               nonce=meta["options"]["lang_nonce"], aq01=digest(request), ar01=digest(response)))
    return row, reply["outcome"], objects


def check_objects(outcome, objects, directory, hosted):
    require(outcome["status"] == "objects" and outcome["units"]
            and outcome["runtime"] == ("collections" if hosted else "none"), "AR01 outcome")
    files = sorted(directory.glob("*.o"))
    require(len(files) == 1 + len(outcome["units"]), "object count")
    # On the wire wrapper comes last, on disk it is 00-ac_start.o.
    for part, path in zip([*outcome["units"], outcome["wrapper"]], files[1:] + files[:1]):
        obj, objects = objects[:part["len"]], objects[part["len"]:]
        require(len(obj) == part["len"] > 0 and obj == path.read_bytes()
                and list(recovery.b4_verify.blake3_hash(obj)) == part["hash"], "AR01 object")
    require(not objects, "extra AR01 bytes")
    return files


def route(requests, abc, hosted):
    require(len(requests) == 1 and requests[0][1] == abc, "wrong ABC in Bridge request")
    meta = requests[0][0]
    require(len(abc) >= 8 and abc.startswith(b"AVAD"), "missing ABC profile")
    source = recovery.b4_verify.blake3_hash(abc)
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
            and meta["id"] == list(source[:16])
            and meta["options"] == dict(remaining_ms=30000,
                                        lang_nonce=int.from_bytes(source[:8], "little") | 1), "Bridge route")
    return {"profile": profile, "mode": mode, "abi": abi}


def rejection(case, rec, report):
    _, main, util, (stage, code, mod, token) = case
    data = (main, util)[mod].encode()
    start = data.index(token.encode())
    span = f"{start}..{start + len(token.encode())}"
    first = rec["diagnostics"][0]
    fields = report.splitlines()[0].split(maxsplit=5)
    require(first["code"] == code and first["stage"] == stage
            and first["location"] == f"module={mod} span={span}"
            and fields[:4] == ["ERROR", code, str(mod), span]
            and (len(fields) == 4 and stage == "semantic" or len(fields) > 4 and fields[4] == stage),
            f"wrong first diagnostic: {first}")


def check_corrupt(rec, bad, good):
    require(rec["schema"] == "m8.aace-cli-receipt/1" and rec["ok"] is False
            and rec["ace_impl"] == "auto" and rec["origin"] == "cli_flag"
            and rec["command"] == "build" and rec["sdk_probed"] is True
            and rec["project_rs_invocations"] == rec["race_invocations"] == rec["aace_invocations"] == 0
            and not any(k in rec for k in ("elf_path", "abc_sha256", "sdk_digest", "cache_dir"))
            and rec["error"]["code"] == "aace.sdk/digest-mismatch" and bad != good
            and "bin/aac1053-compile.exe" in rec["error"]["message"]
            and rec["error"]["message"].endswith(f"SHA-256 mismatch: expected `{good}`, found `{bad}`"),
            "wrong SDK rejection")


def replay_oracles(path, pin, stamp):
    """Bind an untraced replay to all eleven observations, in their original order."""
    data = path.read_bytes()
    require(digest(data) == pin, "control digest")
    record = json.loads(data)
    require(record["schema"] == "aace-traced-control/1" and record["inputs"] == stamp,
            "control tool identity")
    rows = record["rows"]
    require([r["case"] for r in rows] == [c[0] for c in CASES], "control order")
    return {row["case"]: row for row in rows}


def replay_result(case, reference, row, rec, elf, abc_file):
    """Check actual outputs without assuming that an untraced process used a given route."""
    name, _, _, expected = case
    require(all(reference[k] == row[k] for k in ("case", "source", "report", "rc")),
            f"{name}: changed result with tracing off")
    if isinstance(expected, tuple):
        require(row["rc"] == 1 and rec["ok"] is False and rec["verdict"] == "diagnostics"
                and rec["aace_invocations"] == 1 and not abc_file.exists() and not elf.exists(),
                f"{name}: replay accepted bad source")
        rejection(case, rec, row["report"])
        return
    abc = abc_file.read_bytes()
    require(sha(abc_file) == reference["abc"] == rec["abc_sha256"]
            and rec["aace_invocations"] == 2 and rec["abc_bytes"] == len(abc)
            and row["report"] == f"MIR aac.base-mir/1 {len(abc)}", "replay ABC")
    row["abc"] = rec["abc_sha256"]
    if "gap" in reference:
        require(name == "text" and row["rc"] == 3 and rec["ok"] is False
                and rec["error"]["code"] == "aace.bridge/rejected" and not elf.exists(),
                "wrong replay gap")
        refusal = json.loads(rec["error"]["message"].removeprefix("bridge failure: "))
        require(refusal["kind"] == "admission" and refusal["code"] == reference["gap"]
                == "bridge.capability", "wrong replay rejection")
        row.update(gap=refusal["code"], expected=expected)
        return
    require(row["rc"] == 0 and rec["ok"] is True and rec["verdict"] == "built"
            and rec["elf_path"] == str(elf) and rec["elf_static_aarch64"] is True
            and rec["elf_bytes"] == elf.stat().st_size == reference["elf_bytes"]
            and sha(elf) == rec["elf_sha256"] == reference["elf"], "replay ELF")
    actual = subprocess.run([str(elf)], cwd=elf.parent, env={}, capture_output=True, timeout=1)
    require(actual.returncode == rec["verify_run_exit_code"] == rec["verify_run_result"]
            == reference["value"] == expected and sha(elf) == reference["elf"], "wrong replay value")
    row.update(value=actual.returncode, elf=rec["elf_sha256"])


def consumer(root, sdk, pin, cli, linker, *, recover=False, replay=None):
    """Run diagnostic controls. No output from this lane is eligible for timing."""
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
    require(not (recover and replay), "mixed controls")
    reference = replay_oracles(*replay, stamp) if replay else None
    root.mkdir()
    if recover:
        # Preserve the input SDK. Only the private copy may be damaged.
        sdk = shutil.copytree(sdk, root / "private-sdk", symlinks=True)
        require(stamp == identities(), "bad SDK copy")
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
        source = {k: digest(v.encode()) for k, v in files.items()}
        require(source == {p.name: sha(p) for p in project.iterdir()}, "wrong input project")
        before = set(cache.rglob("build-compile.txt"))
        elf = out / "app.elf"
        argv = [str(cli), "--ace-impl=auto", "--sdk-root", str(sdk), "--cache-dir", str(cache),
                "build", "--project", str(project), "--out", str(elf), "--verify-run"]
        trace = out / "trace"
        trace_start = time.monotonic_ns()
        command = argv if replay else [
            "strace", "--seccomp-bpf", "-s", "16384", "-f", "-v", "-xx", "-ttt",
            "-e", "trace=execve,clone,clone3,write", "-o", str(trace), *argv]
        result = subprocess.run(command, cwd=root, capture_output=True, timeout=8, env=env)
        outer_ns = time.monotonic_ns() - trace_start
        (out / "receipt.json").write_bytes(result.stdout)
        (out / "stderr").write_bytes(result.stderr)
        rec = json.loads(result.stdout)
        require(rec["schema"] == "m8.aace-cli-receipt/1" and rec["ace_impl"] == "auto"
                and rec["origin"] == "cli_flag" and rec["sdk_probed"] is True
                and rec["command"] == "build" and rec["sdk_digest"] == pin
                and rec["tool_sha256"] == tools and rec["project_rs_invocations"] == 0
                and rec["race_invocations"] == 0, f"{name}: CLI identity")
        report_path, = set(cache.rglob("build-compile.txt")) - before
        require(report_path.parent.parent == Path(rec["cache_dir"]), "cache namespace")
        report_bytes = report_path.read_bytes()
        report = report_bytes.decode().rstrip()
        abc_file = report_path.with_name("s.abc")
        require(source == {p.name: sha(p) for p in project.iterdir()}, "changed project")
        row = dict(case=name, source=source, argv=argv, report=report, rc=result.returncode)
        if reference is not None:
            replay_result(case, reference[name], row, rec, elf, abc_file)
            row["elapsed_ns"] = time.monotonic_ns() - start
            require(row["elapsed_ns"] < 10_000_000_000, f"{name}: replay exceeded 10s")
            return row
        observed, starts, ends = timestamped_trace(trace.read_text().splitlines())
        execs, _, _, writes = observed
        expected_chain = [cli, sdk / "bin/aac1053-compile.exe"]
        rejected = isinstance(expected, tuple)
        text_gap = name == "text" and rec["ok"] is False
        if not rejected:
            expected_chain.append(sdk / "bin/ace-aac-bridge.exe")
            if not text_gap:
                expected_chain += [linker, rust_lld, elf]
        processes = check_processes(observed, expected_chain, result.returncode, expected)
        cli_pid, aac_pid = execs[0][0], execs[1][0]
        require(execs[0][2:] == (argv, env) and report_path.parent.name == f"m8cli_build_{cli_pid}_0"
                and b"".join(d for p, fd, d in writes if p == cli_pid and fd == 1) == result.stdout,
                "CLI trace identity")
        aac_env = dict(AAC1047_INVENTORY="\n".join(Path(k).stem for k in files),
                       AAC1047_PROJECT=str(project), AAC1047_PACKAGE="app", AAC1047_SYS_TARGET="Linux",
                       AAC1047_OUTPUT=str(report_path), AAC1055_ABC=str(abc_file), AAC1047_TYPED="1",
                       AAC1047_HIR="mir", AAC1047_STEPS="200000000", A2X_RT_BUDGET="2199023255552")
        require(execs[1][2:] == ([str(expected_chain[1])], aac_env), "AAC input or budget")
        emitted = b"".join(d for p, fd, d in writes if p == aac_pid and fd > 2)
        abc = b"" if rejected else abc_file.read_bytes()
        require(emitted == abc + report_bytes, "AAC output trace")
        row.update(processes=processes, trace_sha256=sha(trace), traced_ns=outer_ns,
                   phase_bounds=phase_bounds(processes, starts, ends, outer_ns))
        if rejected:
            require(result.returncode == 1 and rec["ok"] is False and rec["verdict"] == "diagnostics"
                    and rec["aace_invocations"] == 1
                    and not any(d.startswith((b"AQ01", b"AR01")) for _, _, d in writes)
                    and not elf.exists() and not abc_file.exists(), f"{name}: false acceptance")
            rejection(case, rec, report)
        else:
            require(rec["aace_invocations"] == 2, f"{name}: did not reach Bridge")
            require(execs[2][2] == [str(expected_chain[2]), "--worker"], "wrong Bridge invocation")
            require(report == f"MIR aac.base-mir/1 {len(abc)}" and rec["abc_sha256"] == digest(abc)
                    and rec["abc_bytes"] == len(abc), "ABC identity")
            bridge, outcome, objects = exchange(observed, abc, manifest, name == "hosted")
            row.update(bridge)
            capabilities = recovery.parse_abc_header_caps(abc)[3]
            requested = row["requested"]
            row.update(abc_capabilities=capabilities)
            if text_gap:
                # Additional probe, ineligible for timing when the SDK cannot link it.
                error = rec["error"]
                refusal = json.loads(error["message"].removeprefix("bridge failure: "))
                require(result.returncode == 3 and error["code"] == "aace.bridge/rejected"
                        and outcome == dict(status="failure", error=refusal) and not objects
                        and refusal["kind"] == "admission" and refusal["code"] == "bridge.capability"
                        and capabilities == ["ac.runtime.text.v1"] and requested == []
                        and not elf.exists(), "unexpected text failure")
                row.update(gap=refusal["code"], expected=expected, abc=digest(abc))
            else:
                require(result.returncode == 0 and rec["ok"] is True and rec["verdict"] == "built",
                        f"{name}: build failed, {report}")
                require(requested == capabilities, "capability mismatch")
                hosted = row["profile"] in (4, 6)
                paths = check_objects(outcome, objects, report_path.parent / "link-objs", hosted)
                link_args = ["--entry=_start", "-static", "--build-id=none"]
                if hosted:
                    link_args.append("--gc-sections")
                link_args.extend(["-o", str(elf), *map(str, paths)])
                if hosted:
                    link_args.append(str(sdk / "lib/runtime-dev/libace_collections_runtime.a"))
                require(execs[3][2][1:] == link_args and execs[4][2][1:] == ["-flavor", "gnu", *link_args]
                        and execs[5][2:] == ([str(elf)], {}), "link or verify-run input")
                row.update(object_bytes=len(objects), elf_bytes=elf.stat().st_size)
                info = package.inspect_elf64_bytes(elf.read_bytes())
                require(rec["elf_path"] == str(elf) and sha(elf) == rec["elf_sha256"]
                        and rec["elf_bytes"] == row["elf_bytes"] and rec["verify_run_result"] == expected
                        and rec["elf_static_aarch64"] and info["static_elf"]
                        and info["e_machine"] == package.ELF_MACHINE_AARCH64, "ELF identity")
                actual = subprocess.run([str(elf)], cwd=out, env={}, capture_output=True, timeout=1)
                require(actual.returncode == rec["verify_run_exit_code"] == expected
                        and sha(elf) == rec["elf_sha256"], f"{name}: wrong exit or changed ELF")
                row.update(value=actual.returncode, abc=digest(abc), elf=sha(elf))
        row["elapsed_ns"] = time.monotonic_ns() - start
        require(row["elapsed_ns"] < 10_000_000_000, f"{name}: control exceeded 10s")
        return row

    if recover:
        project, cache = root / "project", root / "cache"
        project.mkdir()
        by_name = {c[0]: c for c in CASES}
        clean = run_case(by_name["clean"], project, cache)
        tool = sdk / "bin/aac1053-compile.exe"
        original = tool.read_bytes()
        good = tools["aac"]
        require(digest(original) == good and not tool.is_symlink() and tool.stat().st_nlink == 1,
                "private AAC identity")
        # Poison the previous work product as well. A reopen must prove a new
        # compilation without silently substituting prior data or rewriting it.
        prior, = cache.rglob("s.abc")
        require(sha(prior) == clean["abc"], "no matching ABC")
        prior.write_bytes(b"broken")
        before = {p: sha(p) for p in cache.rglob("*") if p.is_file()}
        before_elf = root / "clean/app.elf"
        trace = root / "rejection.trace"
        try:
            tool.chmod(0o700)
            tool.write_bytes(original[:-1] + bytes([original[-1] ^ 1]))
            bad = sha(tool)
            result = subprocess.run(["strace", "-f", "-v", "-xx", "-s", "16384",
                                     "-e", "trace=execve,clone,clone3", "-o", str(trace),
                                     *clean["argv"]], cwd=root, env=env, capture_output=True, timeout=8)
            (root / "rejection.json").write_bytes(result.stdout)
            require(result.returncode == 2, "corrupt SDK not rejected")
            check_corrupt(json.loads(result.stdout), bad, good)
            observed = trace_events(trace.read_text().splitlines())
            processes = check_processes(observed, [cli], 2, None)
            require(observed[0][0][2:] == (clean["argv"], env)
                    and sha(before_elf) == clean["elf"]
                    and before == {p: sha(p) for p in cache.rglob("*") if p.is_file()},
                    "rejection changed outputs")
        finally:
            tool.write_bytes(original)
            tool.chmod(0o500)
        require(stamp == identities(), "failed SDK repair")
        reopened = run_case(by_name["reopen"], project, cache)
        require(all(clean[k] == reopened[k] for k in ("source", "abc", "elf", "value"))
                and sha(prior) == before[prior] and sha(before_elf) == clean["elf"]
                and stamp == identities(), "recovery mismatch")
        write(root / "recovery.json", dict(schema="aace-recovery/1", inputs=stamp, clean=clean,
              rejected=dict(bad=bad, processes=processes, trace_sha256=sha(trace)), reopen=reopened))
        return [clean["value"], "aace.sdk/digest-mismatch", reopened["value"]]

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
    if replay:
        require(sha(replay[0]) == replay[1], "changed control")
        write(root / "replay.json", dict(schema="aace-untraced-replay/1", inputs=stamp,
              control_sha256=replay[1], timing_eligible=False, rows=rows))
    else:
        write(root / "control.json", dict(schema="aace-traced-control/1", inputs=stamp, rows=rows))
    return [(r["case"], r.get("value", r.get("gap", r["report"]))) for r in rows]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", required=True, type=Path)
    parser.add_argument("--suite", required=True,
                        choices=["prepare", "control", "recovery", "replay", "generation", "inspect", "baseline", "configs", "emission", "cache", "residency", "parallel", "combined", "bootstrap"])
    parser.add_argument("--kind", choices=["compiler", "boot"], default="compiler")
    parser.add_argument("--number", type=int, default=1)
    parser.add_argument("--parent-sha256", help="previous publication digest, required after the seed")
    parser.add_argument("--preparation", action="store_true",
                        help="isolated three-generation preparation only, never a timing sample")
    parser.add_argument("--seed", type=Path)
    parser.add_argument("--runtime", type=Path, help="isolated development archive for a separate diagnostic")
    parser.add_argument("--runtime-sha256")
    parser.add_argument("--sdk", type=Path)
    parser.add_argument("--sdk-digest")
    parser.add_argument("--control", type=Path)
    parser.add_argument("--control-sha256")
    args = parser.parse_args()
    scope = Path(os.environ["AUTO_PLAN_ARTIFACTS"])
    if args.suite == "configs":
        require(scope.is_absolute() and scope.resolve(strict=True) == scope
                and scope.name == "plan-1521", "set AUTO_PLAN_ARTIFACTS to the plan-1521 directory")
        from aace_bridge_configs import local as bridge_local, run_configs_suite
        root = bridge_local(args.root, scope)
        print(json.dumps(run_configs_suite(root), indent=2))
        return
    if args.suite == "emission":
        require(scope.is_absolute() and scope.resolve(strict=True) == scope
                and scope.name == "plan-1485", "set AUTO_PLAN_ARTIFACTS to the plan-1485 directory")
        from aace_emission_reuse_ceiling import run_emission_suite
        print(json.dumps(run_emission_suite(args.root, scope), indent=2))
        return
    if args.suite == "cache":
        require(scope.is_absolute() and scope.resolve(strict=True) == scope
                and scope.name == "plan-1486", "set AUTO_PLAN_ARTIFACTS to the plan-1486 directory")
        from aace_fn_cache_measure import run_cache_suite
        print(json.dumps(run_cache_suite(args.root, scope), indent=2))
        return
    if args.suite == "residency":
        require(scope.is_absolute() and scope.resolve(strict=True) == scope
                and scope.name == "plan-1488", "set AUTO_PLAN_ARTIFACTS to the plan-1488 directory")
        from aace_residency_measure import run_residency_suite
        print(json.dumps(run_residency_suite(args.root, scope), indent=2))
        return
    if args.suite == "parallel":
        require(scope.is_absolute() and scope.resolve(strict=True) == scope
                and scope.name == "plan-1489", "set AUTO_PLAN_ARTIFACTS to the plan-1489 directory")
        from aace_parallel_measure import run_parallel_suite
        print(json.dumps(run_parallel_suite(args.root, scope), indent=2))
        return
    if args.suite == "combined":
        require(scope.is_absolute() and scope.resolve(strict=True) == scope
                and scope.name == "plan-1492", "set AUTO_PLAN_ARTIFACTS to the plan-1492 directory")
        from aace_combined_eval import run_combined_suite
        print(json.dumps(run_combined_suite(args.root, scope), indent=2))
        return
    if args.suite == "bootstrap":
        require(scope.is_absolute() and scope.resolve(strict=True) == scope
                and scope.name == "plan-1522", "set AUTO_PLAN_ARTIFACTS to the plan-1522 directory")
        from aace_bootstrap_recovery import run_bootstrap_suite
        print(json.dumps(run_bootstrap_suite(args.root, scope), indent=2))
        return
    require(scope.is_absolute() and scope.resolve(strict=True) == scope
            and scope.name == "plan-1520", "set AUTO_PLAN_ARTIFACTS to the plan-1520 directory")
    if args.suite == "baseline":
        # Read only. No stage may create a generation or write into the scope root here.
        from aace_cycle_baseline import summarize
        require(args.root == scope and args.control and args.control_sha256
                and not any((args.preparation, args.seed, args.parent_sha256, args.runtime,
                             args.runtime_sha256, args.sdk, args.sdk_digest)), "expected pinned baseline inputs")
        print(json.dumps(summarize(scope, args.control, args.control_sha256), indent=2))
        return
    root = local(args.root, scope)
    scratch = local(Path(os.environ["TMPDIR"]), scope)
    require(scratch.is_dir(), "missing scratch")
    disjoint(root, scratch)
    linker = Path(os.environ["ACE_LINUX_ELF_LINKER"])
    check_lane(root, args.preparation)
    require(not args.preparation or args.suite in ("prepare", "generation", "inspect"),
            "preparation does not apply to SDK suites")
    require(args.parent_sha256 is None or args.suite == "generation",
            "--parent-sha256 only applies to generation")
    runtime = None
    if args.runtime or args.runtime_sha256:
        require(args.suite == "prepare" and args.runtime and args.runtime_sha256,
                "runtime override requires prepare and a digest")
        runtime = local(args.runtime, scope)
        disjoint(root, scratch, runtime)
        require(runtime.parts[-2:] == ("runtime-dev", "libace_collections_runtime.a")
                and sha(runtime) == args.runtime_sha256, "runtime identity")
    if args.suite in ("generation", "inspect"):
        start = json.loads((root / "seed/experiment.json").read_text())
        check_lane_record(start, 0, args.preparation)
        require(sha(linker) == start["lld_sha256"] and
                sha(linker.parents[1] / "rust-lld") == start["rust_lld_sha256"], "linker identity")
        require(sha(root / "gen-next") == start["gen_next_sha256"], "gen-next identity")
        if args.suite == "generation":
            cmd = cold_command(root, args.number, args.kind, preparation=args.preparation)
            env = generation_env(root, args.number, args.parent_sha256)
            result = subprocess.run(cmd, cwd=root, env=env,
                                    stdout=subprocess.PIPE, text=True, check=True)
            stages = accept_generation(root, args.number, args.kind, result.stdout, preparation=args.preparation)
            write(root / f"{args.kind}-{args.number}.json", stages)
            print(result.stdout.strip())
        print(json.dumps(check_generation(root, args.number, args.kind, preparation=args.preparation), indent=2))
    if args.suite in ("control", "recovery", "replay"):
        require(args.sdk and args.sdk_digest, "provide --sdk and --sdk-digest")
        disjoint(root, scratch, args.sdk)
        replay = None
        if args.suite == "replay":
            require(args.control and args.control_sha256, "provide --control and --control-sha256")
            replay = (local(args.control, scope), args.control_sha256)
            disjoint(root, scratch, args.sdk, args.control.parent)
        print(consumer(root, local(args.sdk, scope), args.sdk_digest,
                       REPO / "target/debug/examples/m8-aace-cli", linker,
                       recover=args.suite == "recovery", replay=replay))
    if args.suite == "prepare":
        require(args.seed is not None, "provide the verified seed copy with --seed")
        print(json.dumps(prepare(root, local(args.seed, scope), linker, runtime,
                                 args.runtime_sha256, preparation=args.preparation), indent=2))


if __name__ == "__main__":
    main()
