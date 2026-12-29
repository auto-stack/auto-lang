#!/usr/bin/env python3
"""PLAN-1520. Read back three cold preparation pairs, never sign a timing run.

Use --root .../preparation-3600. Keep the driver stdout outside that root
in sibling files seed.stdout, compiler-1.stdout, boot-1.stdout, etc.
Use the accompanying .trace files to verify the real process chain.
No builds, generation, relinking or writes to the input directories.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess

import aace_native_cycle as cycle
from aace_native_cycle import digest, require, sha

STAGES = ("compile_ms", "bridge_ms", "link_ms", "probe_ms", "object_bytes")
# The two probes previously observed on the independently admitted r1 first pair.
PROBES = {
    "compiler": "compiler-smoke=7e6838c6afa22001e21f1ff287835f1a8c7fa1782be6035136e1f98761dc5c97",
    "boot": "boot-exit=1123076701",
}


def read(path):
    require(path.is_file() and path.resolve(strict=True) == path, f"missing or redirected: {path}")
    return path.read_bytes()


def capture(*args):
    result = subprocess.run(args, check=True, timeout=3, capture_output=True, env={})
    require(not result.stderr, f"unexpected diagnostic: {args[0]}")
    return result.stdout.decode().strip()


def check_seed(root, linker):
    raw = read(root.parent / "seed.stdout")
    pin = digest(raw)
    seed = json.loads(raw)
    require(raw == read(root / "seed/experiment.json") and pin == json.loads(read(root / "seed.pin")),
            "unbound seed publication")
    require(seed["schema"] == "aace-preparation-seed/1"
            and seed["preparation"] == dict(descendant_compile_seconds=3600, timing_eligible=False)
            and seed["preparation"]["timing_eligible"] is False, "wrong preparation")
    files = {"gen_next": root / "gen-next", "runtime": root / "seed/collections.a",
             "bridge": root / "seed/bridge", "seed": root / "seed/compiler.elf",
             "lld": linker, "rust_lld": linker.parents[1] / "rust-lld", "lock": cycle.REPO / "Cargo.lock"}
    for key, path in files.items():
        require(sha(path) == seed[key + "_sha256"], f"changed {key}")
    require(seed["seed_sha256"] == cycle.SEED and seed["directory"] == str(root / "seed"), "seed identity")
    return pin, seed


def check_publication(child, number, kind, parent):
    """Recover the publication pin independently of the mutable child and its adjacent .pin."""
    root = child.parent
    raw = read(root.parent / (child.name + ".stdout"))
    line, body = raw.decode().split("\n", 1)
    match = re.search(r" receipt_sha256=([0-9a-f]{64})$", line)
    require(match, f"missing publication: {child.name}")
    pin = match[1]
    require(pin == json.loads(read(root / (child.name + ".pin"))) == sha(child / "experiment.json"),
            f"publication mismatch: {child.name}")
    rec = cycle.check_generation(root, number, kind, published=pin, preparation=True)
    require(json.loads(body) == rec and rec["schema"] == "aace-preparation-generation/1"
            and rec["parent_sha256"] == parent, "wrong published ancestry")
    require(rec["probe"] == PROBES[kind], f"wrong {kind} probe")
    lane = dict(parent_compile_seconds=900 if number == 1 else 3600, timing_eligible=False)
    require(rec["preparation"] == lane and rec["preparation"]["timing_eligible"] is False,
            "wrong parent compile budget")
    stages = json.loads(read(root / (child.name + ".json")))
    require(all(type(stages[k]) is int and stages[k] >= 0 for k in STAGES)
            and stages["compile_ms"] > 0 and stages["object_bytes"] > 0, "invalid cold stages")
    fields = " ".join(f"{k}={stages[k]}" for k in STAGES)
    require(line == f"experiment {kind} {rec['probe']} {fields} receipt_sha256={pin}",
            f"wrong stage publication: {child.name}")
    size = (child / "s.abc").stat().st_size
    require(read(child / "compile-report.txt") == f"MIR aac.base-mir/1 {size}\n".encode(),
            "wrong compile report")
    expected = dict(receipt=pin, preparation=lane, abc_bytes=size, abc=rec["abc_sha256"],
                    elf_bytes=(child / rec["image"]).stat().st_size, image=rec["image_sha256"],
                    source=rec["source"], **{k: stages[k] for k in STAGES})
    require(stages == expected and stages["preparation"]["timing_eligible"] is False,
            f"wrong generation summary: {child.name}")
    return dict(expected, parent=parent, kind=kind, number=number, probe=rec["probe"],
                grammar=rec["grammar"], stdlib=rec["stdlib"], inventory=rec["inventory_sha256"],
                publication_sha256=digest(raw), link=rec["link_sha256"])


def object_manifest(raw, child, linker, version, runtime, image, entry):
    """Check the actual link-driver transcript, then retain only the ordered input lines.

    The linker destroys staged .o files. gen-next verified their digests against
    the Bridge bytes at publication. Neither paths nor PIDs are object identity.
    """
    lines = raw.decode().splitlines()
    objects = lines[5:-4]
    require(objects and lines[:5] == ["PLAN-1040 elf link receipt", f"linker: {linker}",
                                    "entry: _start", f"objs: {len(objects)}", "plan1404-linux-language"],
            "unexpected link header or count")
    names = []
    for line in objects:
        m = re.fullmatch(r'input "([a-zA-Z0-9_.-]+)" blake3=[0-9a-f]{64}', line)
        require(m, "malformed linked input")
        names.append(m[1])
    require(names[0] == "ac_start" and "_start" in names and len(set(names)) == len(names),
            "wrong wrapper or duplicate input")
    require(lines[-4] == f"runtime blake3={runtime}" and lines[-2] == f"version={version}"
            and lines[-1] == f"entry={entry:#x} page={os.sysconf('SC_PAGE_SIZE')} image blake3={image}",
            "wrong runtime, linker version or linked image")
    prefix = f"target={cycle.TARGET} argv="
    require(lines[-3].startswith(prefix), "wrong link target")
    argv = json.loads(lines[-3][len(prefix):])
    require(len(argv) == len(names) + 7, "wrong link argv length")
    tag = re.fullmatch(r"\.tmp-mn8-elf-([1-9][0-9]*)", Path(argv[5]).name)
    require(tag, "bad staged ELF name")
    workdir = child / "link" / (".arm-link-" + tag[1])
    paths = [str(workdir / f"{i:02}-{name.replace('.', '_')}.o") for i, name in enumerate(names)]
    require(argv == ["--entry=_start", "-static", "--build-id=none", "--gc-sections", "-o",
                     str(workdir / tag[0]), *paths, str(workdir / "runtime.a")], "wrong input order or flags")
    return ("\n".join(objects) + "\n").encode()


def compare_pair(root, kind, rows, manifests):
    a, b = (root / f"{kind}-{n}" for n in (2, 3))
    for name in ("s.abc", kind + ".elf"):
        require(not (a / name).samefile(b / name) and read(a / name) == read(b / name),
                f"{kind} Gen2/3 {name} aliased or differs")
    require(manifests[a.name] == manifests[b.name], f"{kind} Gen2/3 linked inputs differ")
    require(rows[a.name]["object_bytes"] == rows[b.name]["object_bytes"], "different Bridge sizes")


def trace_processes(raw, root, kind, number, parent_pin, linker, link):
    """Check every exec and child disposition. The wide Boot value is checked separately."""
    child = root / f"{kind}-{number}"
    parent = root / ("seed" if number == 1 else f"compiler-{number - 1}")
    rust_lld = linker.parents[1] / "rust-lld"
    driver = ["python3", "-B", "scripts/aace_native_cycle.py", "--preparation", "--suite",
              "generation", "--root", str(root), "--number", str(number), "--kind", kind]
    if number > 1:
        driver += ["--parent-sha256", parent_pin]
    gen = cycle.cold_command(root, number, kind, fresh=False, preparation=True)
    link_argv = json.loads(link.decode().splitlines()[-3].split(" argv=", 1)[1])
    commands = [driver, gen, [parent / "compiler.elf"], [root / "seed/bridge", "--worker"],
                [linker, "--version"], [rust_lld, "-flavor", "gnu", "--version"],
                [linker, *link_argv], [rust_lld, "-flavor", "gnu", *link_argv],
                [child / "link/aac1054-gen-next.elf"]]
    # accept_generation and the following inspect each read back every ancestor probe.
    probes = [[root / "gen-next", "--blake3", root / f"compiler-{i}/compiler-smoke/s.abc"]
              for i in range(1, number + (kind == "compiler"))]
    commands += probes * 2
    pids, exits = [], {}
    for line in raw.decode().splitlines():
        status = re.fullmatch(r"[0-9]+ +--- SIGCHLD .*si_code=CLD_EXITED, si_pid=(\d+), .*si_status=(\d+), .*", line)
        if status:
            pid, code = map(int, status.groups())
            require(pid in pids and pid not in exits, "wrong trace child")
            exits[pid] = code
            continue
        call = re.fullmatch(r'(\d+) +execve\(("[^"]+"), (\[.*\]), 0x[0-9a-f]+ /\* \d+ vars \*/\) += 0', line)
        i = len(pids)
        require(call and i < len(commands), "missing, unexpected or unsuccessful exec")
        args = list(map(str, commands[i]))
        require(json.loads(call[2]) == (args[0] if i else "/usr/bin/python3"), "unexpected executable")
        # strace -s 640 also caps the number of argv elements. The ELF receipt
        # already binds the full order. Check exactly the prefix visible here.
        shown = call[3]
        if shown.endswith(", ...]"):
            require(i in (6, 7) and len(args) > 640, "unexpected truncated command")
            shown, args = shown[:-6] + "]", args[:640]
        require(json.loads(shown) == args, "wrong trace command")
        pid = int(call[1])
        same_process = i in (5, 7)
        require(pid > 0 and (pid == pids[-1] if same_process else pid not in pids), "wrong exec PID")
        pids.append(pid)
    require(len(pids) == len(commands), "incomplete exec trace")
    expected = {p: 0 for p in pids[1:]}
    if kind == "boot":
        expected[pids[8]] = 1123076701 & 255
    require(exits == expected, "wrong process exit or missing child")
    require(Path(link_argv[5]).name == f".tmp-mn8-elf-{pids[1]}", "wrong link driver PID")
    return dict(trace_sha256=digest(raw), exec_pids=pids, parent_pid=pids[2], probe_pid=pids[8])


def verify(root, linker):
    require(root.name == "preparation-3600", "expected a preparation-3600 root")
    seed_pin, seed = check_seed(root, linker)
    runtime = capture(root / "gen-next", "--blake3", root / "seed/collections.a")
    version = capture(linker, "--version")
    parent = seed_pin
    rows, manifests = {}, {}
    for number in (1, 2, 3):
        for kind in PROBES:
            child = root / f"{kind}-{number}"
            row = check_publication(child, number, kind, parent)
            link = read(child / "experiment-link.txt")
            elf = child / (kind + ".elf")
            image = capture(root / "gen-next", "--blake3", elf)
            raw = read(elf)
            require(digest(raw) == row["image"] and digest(link) == row["link"], "changed link or ELF")
            objects = object_manifest(link, child, linker, version, runtime, image,
                                      int.from_bytes(raw[24:32], "little"))
            trace = read(root.parent / (child.name + ".trace"))
            row.update(trace_processes(trace, root, kind, number, parent, linker, link))
            manifests[child.name] = objects
            row.update(objects=objects.count(b"\n"), inputs_sha256=digest(objects))
            rows[child.name] = row
        parent = rows[f"compiler-{number}"]["receipt"]
    for kind in PROBES:
        for field in ("inventory", "source", "grammar", "stdlib"):
            require(len({rows[f"{kind}-{n}"][field] for n in (1, 2, 3)}) == 1, f"changed {kind} {field}")
        compare_pair(root, kind, rows, manifests)
    require(check_seed(root, linker) == (seed_pin, seed), "tools changed during inspection")
    return dict(schema="aace-preparation-fixed-point/1", timing_eligible=False, seed=seed,
                seed_receipt_sha256=seed_pin, rows=rows, equal_gen2_gen3=["abc", "ordered_link_inputs", "elf"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, required=True)
    args = parser.parse_args()
    scope = Path(os.environ["AUTO_PLAN_ARTIFACTS"])
    require(scope.is_absolute() and scope.name == "plan-1520" and scope.resolve(strict=True) == scope
            and Path.cwd() == cycle.REPO, "wrong PLAN-1520 scope")
    cycle.local(args.root.parent, scope)
    print(json.dumps(verify(cycle.local(args.root, scope), Path(os.environ["ACE_LINUX_ELF_LINKER"])), indent=2))
