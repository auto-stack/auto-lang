"""Spark Gen1 A/A experiment. The only persistent source change is in a
guarded edit window. All logs, executables and backups belong to the plan."""
import argparse
from contextlib import contextmanager
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import time
import uuid

from account import check_native
from meter import run, validate

now = time.monotonic_ns
PREP = Path("target/release/prepare-gen1")
OBS = PREP.parent / "examples/gen1-observe"
PROJECT = OBS.with_name("gen1-project-cycle")
NUM = Path("aac/semantics/numeric_literal.at")
DRIVER = Path("tests/aac-syntax/semantic_driver.at")
DIGIT = b"if (c >= 48 && c <= 57) { value = c - 48 }"
EDIT = b"if (c >= 48 && c <= 57) { let digit = c - 48\n        value = digit }"
SENTINEL = b"if (c >= 48 && c <= 57) { value = c - 48\n        if (c == 56) { value = 7 } }"
MARK = b'return "bind.unresolved"'
CASES = ("14", "257", "43", "17", "42", "missing_name")
CARGO = ["cargo", "build", "--offline", "--locked", "-p", "ace-aac-gen1-conformance"]
WORKER = "ACE_AAC1053_WORKER"
BRIDGE = "ACE_AAC1053_BRIDGE"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def read(*cmd):
    return subprocess.check_output(cmd, text=True).strip()


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def append(file, obj):
    with file.open("a") as f:
        print(json.dumps(obj, separators=(",", ":")), file=f)


def restore(path, expected, data):
    require(not path.is_symlink() and path.read_bytes() == expected,
            f"unexpected edit to {path}, see backup in campaign root")
    # Do not replace the inode or permissions.
    require(path.stat().st_nlink == 1, f"unexpected hard link {path}")
    blocked = signal.pthread_sigmask(signal.SIG_BLOCK, [signal.SIGINT, signal.SIGTERM, signal.SIGHUP])
    try:
        with path.open("r+b") as f:
            f.write(data)
            f.truncate()
        require(path.read_bytes() == data, f"write failed: {path}")
    finally:
        signal.pthread_sigmask(signal.SIG_SETMASK, blocked)


def check_observation(row, receipt, kind, case, trace):
    for key, want in {
        "fingerprint": receipt["fingerprint"], "compiler_blake3": receipt["compiler_digest"],
        "worker_blake3": receipt["tools"]["worker"]["digest"],
        "bridge_blake3": receipt["tools"]["bridge"]["digest"],
        "kind": kind, "case": case, "mode": receipt["mode"], "trace": trace,
    }.items():
        require(row[key] == want, f"wrong {key} in {case}")
    stages = row["stages_ns"]
    names = {"setup", "parent"}
    if kind == "compile":
        names.update(["compile", "av"])
    elif trace:
        names.update(["admission", "compile", "bridge", "link", "run", "residual", "worker_io"])
    else:
        names.add("worker")
    require(names == set(stages) and sum(x or 0 for x in stages.values()) == row["elapsed_ns"]
            and all(x is None or x >= 0 for x in stages.values()), "missing or overlapping stages")
    if case.isdigit():
        require(row["value"] == int(case) and row["outcome"] == "exit"
                and re.fullmatch("[a-f0-9]{64}", row["abc_blake3"]), "value or ABC mismatch")
    elif case == "trap":
        require(row["outcome"] == "trap", "missing trap")
    else:
        code = "bind.unresolved.marker" if case == "marker" else "bind.unresolved"
        require(row["outcome"] == "refused" and row["report"] == f"ERROR {code} 0 23..35"
                and row["abc_blake3"] is None, "wrong first diagnostic")


def footprint(path):
    files = [p for p in path.rglob("*") if p.is_file()]
    return {"files": len(files), "bytes": sum(p.stat().st_size for p in files),
            "allocated": sum(p.stat().st_blocks * 512 for p in files)}


def elf_info(path, dest):
    text = read("size", "-A", str(path))
    subprocess.run(["objcopy", "--strip-debug", path, dest], check=True)
    return {"text": int(re.search(r"^\.text\s+(\d+)", text, re.M)[1]),
            "bytes": path.stat().st_size, "stripped": dest.stat().st_size, "sha256": sha(path)}


class Sample:
    """One serial critical path. No nested detail is added to process wall time."""
    def __init__(self, suite, mode, scene, group="control", number=0):
        self.suite, self.mode = suite, mode
        name = f"{group}-{number}-{mode}-{scene}"
        self.dir = suite.root / name
        self.dir.mkdir()
        self.row = dict(load=os.getloadavg(), start_utc_ns=time.time_ns(), id=f"{suite.tag}-{name}", commit=suite.commit, mode=mode, scene=scene,
                        group=group, round=number, steps=[], receipt=None, observations=[],
                        projects=[], five_ns=None)
        self.env = dict(suite.env, ACE_GEN1_MODE=mode, AUTO_PLAN_ARTIFACTS=str(self.dir))
        self.start = now()

    def call(self, name, cmd, extra=None, *, reject=None, cancel=None):
        steps = self.row["steps"]
        require(name not in {s["name"] for s in steps}, "duplicate step")
        args = list(map(str, cmd))
        m, out, err = run(args, self.env | (extra or {}), self.dir / name, cancel)
        validate(m)
        steps.append(dict(m, name=name, cmd=args))
        if cancel is not None:
            require(m["rc"] == -signal.SIGKILL and m["cancelled"], "not cancelled")
        elif reject is not None:
            error = (err.decode(errors="replace") if cmd[0] in (PREP, OBS.with_name("gen1-cycle"))
                     else json.loads(out)["error"])
            require(m["rc"] == 1 and re.search(reject, error), f"{name}: wrong failure {error}")
        else:
            require(m["rc"] == 0, f"{name}: {err[-800:]} {out[-800:]}")
        return out

    def rebuild(self, edited):
        examples = ["--example", "gen1-observe"]
        tools = [PREP, OBS, Path(self.env[WORKER])]
        if self.suite.configs:
            # Both children include the edited language sources. The Python
            # driver has already replaced its original Rust launcher via exec.
            examples.extend(["--example", "gen1-cycle", "--example", "gen1-project-cycle"])
            tools.extend([OBS.with_name("gen1-cycle"), PROJECT])
        self.call("cargo-preparer", CARGO + ["--release", "--bin", "prepare-gen1", *examples])
        self.call("cargo-worker", CARGO + ["--bin", "gen1-worker"])
        self.call("strip-worker", ["objcopy", "--strip-debug", "target/debug/gen1-worker",
                                   self.env[WORKER]])
        fp = json.loads(self.call("identity", [OBS, "fingerprint"]))["fingerprint"]
        require((fp != self.suite.original) == edited, "stale embedded source")
        self.row["tools_sha256"] = {str(p): sha(p) for p in tools}
        return fp

    def bind(self, dest):
        self.env["AAC1053_GEN1_DIR"] = str(dest)
        self.dest = dest
        self.receipt = json.loads((dest / "preparation.receipt.json").read_text())
        require(self.receipt["mode"] == self.mode, "wrong prepared mode")

    def prepare(self, cache, *, cold=False, hit=False, detail=False, fingerprint=None):
        self.cache = cache
        dest = self.dir / self.mode
        trace = self.dir / "native.json"
        extra = {"ACE_GEN1_NATIVE_TRACE": str(trace), "ACE_GEN1_RUN_ID": self.row["id"]} if detail else {}
        self.call("prepare", [PREP, "--mode", self.mode, "--cache-dir", cache,
                              *(["--cold"] if cold else []), dest], extra)
        self.bind(dest)
        self.check_preparation(hit, cold, detail, fingerprint)

    def check_preparation(self, hit, cold, detail, fingerprint):
        trace = self.dir / "native.json"
        r = self.receipt
        require(r["cache_hit"] == hit and r["forced_cold"] == cold and
                r["fingerprint"] == (fingerprint or self.suite.original), "cache/source mismatch")
        require(r["target"] == "aarch64-unknown-linux-gnu" and not r["comparison_only"]
                and (r["compile_path"], r["codegen_backend"]) == {
                    "debug": ("direct-ac", "cranelift"), "release": ("a2r", "rustc-llvm")
                }[self.mode], "wrong producer")
        manifest = (self.dest / "compile.manifest").read_text().splitlines()
        producer = r["produced_by"] if hit else r
        for key, value in (("frontend_mode", "generated-auto-av"), ("handwritten_syntax_files", 0)):
            require(r[key] == producer[key] == value
                    and [v for v in manifest if v.startswith(key + "=")] == [f"{key}={value}"],
                    f"wrong Gen1 frontend: {key}")
        self.row["receipt"] = r
        stages = r["timings"]
        residual = stages["total_ms"] - sum(v for k, v in stages.items() if k != "total_ms")
        require(residual >= -len(stages), "overlapping receipt stages")
        self.row["receipt_residual_ms"] = residual
        if not hit and self.mode == "debug":
            direct = r["generation_details"]["direct_ac"]
            ms = direct["stages_ms"]
            # These fields alias the preparation slots. Never sum both layers.
            require(sum(ms[k] for k in ("assemble", "check", "closure_compare")) == stages["gen0_check_ms"]
                    and sum(ms[k] for k in ("lowering", "authorize", "units_admit", "emit")) == stages["a2r_emit_ms"]
                    and ms["link"] == stages["rustc_link_ms"]
                    and r["compiler_digest"] == direct["elf_blake3"], "direct AC accounting")
            self.row["native_residual_ms"] = ms["lower_emit_link"] - stages["a2r_emit_ms"] - ms["link"]
            require(self.row["native_residual_ms"] >= -5, "overlapping native steps")
        if detail:
            t = json.loads(trace.read_text())
            check_native(t, self.row["id"], self.row["steps"][-1]["pid"],
                         r["generation_details"]["direct_ac"])
            self.row["native"] = {k: v for k, v in t.items() if k != "functions"}
            self.row["native_file"] = str(trace)
        else:
            require(not trace.exists(), "unexpected sidecar")

    def observe(self, case, kind="worker", trace=False, prefix=""):
        args = [OBS, kind, case] + (["--trace"] if trace else [])
        result = json.loads(self.call(f"{prefix}{kind}-{case}", args))
        check_observation(result, self.receipt, kind, case, trace)
        self.row["observations"].append(result)
        if case.isdigit():
            digest = self.suite.abc.setdefault(case, result["abc_blake3"])
            require(result["abc_blake3"] == digest, "Worker/AV ABC mismatch")

    def project(self, lane, prefix="", extra=None):
        name = prefix + lane
        result = json.loads(self.call(name, [PROJECT, self.dir / (name + "-project"), lane], extra))
        require(result["schema"] == "gen1-project-cycle/1" and result["lane"] == lane and
                len(result["samples"]) == (8 if lane == "events" else 11), "missing cohort")
        if lane == "events":
            require(result["gen1_blake3"] == self.receipt["compiler_digest"] and
                    result["compile_fingerprint"] == self.receipt["fingerprint"] and
                    result["mode"] == self.mode, "wrong project compiler")
        self.row["projects"].append(result)

    def finish(self, end=None):
        measured = (end or now()) - self.start
        steps = self.row["steps"]
        residual = measured - sum(s["wall_ns"] for s in steps)
        require(residual >= 0, "double-counted process")
        self.row.update(wall_ns=measured, residual_ns=residual, end_load=os.getloadavg())
        for key in ("tree_peak_kib", "kernel_maxrss_kib"):
            self.row[key] = max(s[key] for s in steps)
        for key in ("user_ns", "sys_ns", "io_in_blocks", "io_out_blocks"):
            self.row[key] = sum(s[key] for s in steps)
        if self.row["receipt"]:
            self.row["elf"] = elf_info(self.dest / "aac1053-compile.exe", self.dir / "stripped.elf")
            self.row["cache"] = footprint(self.cache)
        append(self.suite.root / "rows.jsonl", self.row)
        print(self.row["id"], f"{measured/1e9:.3f}s", flush=True)


class Suite:
    def __init__(self, args):
        self.root, self.original = args.root, args.fingerprint
        self.configs = args.suite == "configs"
        self.tag = uuid.uuid4().hex
        self.commit = read("git", "rev-parse", "HEAD")
        self.abc = {}
        self.env = dict(os.environ)
        for key in list(self.env):
            if key.startswith(("ACE_GEN1_", "AAC", "A2X_RT_", "ACE_PREPARE_")):
                del self.env[key]
        self.env.update(ACE_PREPARE_GEN1_COMPILE_ONLY="1",
                        **{WORKER: str(self.root / "gen1-worker"),
                           BRIDGE: str(self.root / "ace-aac-bridge")})
        runtime = Path(self.env["M35_RUNTIME_DIR"])
        require(runtime.is_absolute() and all(Path(self.env[key]).samefile(runtime / lib) for key, lib in
                [("ACE_AAC_COLLECTIONS_LIB", "libace_collections_runtime.a"),
                 ("ACE_LINUX_TEXT_OBJECT", "libac_text_runtime.a")]), "different runtimes")
        self.sources = {path: path.read_bytes() for path in (NUM, DRIVER)}
        for path, data in self.sources.items():
            require(not path.is_symlink() and data == subprocess.check_output(
                ["git", "show", f"HEAD:{path}"]), f"dirty {path}")
            (self.root / path.name).write_bytes(data)
        tool = Sample(self, "debug", "build")
        tool.call("examples", CARGO + ["--release", "--example", "gen1-project-cycle"])
        tool.call("bridge", CARGO + ["-p", "ace-aac-bridge", "--bin", "ace-aac-bridge",
                                      "--bin", "abc-av-run"])
        tool.call("strip-bridge", ["objcopy", "--strip-debug", "target/debug/ace-aac-bridge",
                                   self.env[BRIDGE]])
        tool.rebuild(False)
        self.build_tools = tool.row["tools_sha256"]
        tool.finish()
        shutil.copy2(OBS, self.root / "old-observe")
        shutil.copy2(PREP, self.root / "old-preparer")
        frontend = Path("tests/aac-syntax/fixtures/aace-frontend")
        tools = [PREP, OBS, PROJECT, Path("target/debug/abc-av-run"), Path("Cargo.lock"),
                 frontend / "profiles.locked.json", *sorted((frontend / "aac").glob("*.at"))]
        tools.extend(Path(self.env[k]) for k in (WORKER, BRIDGE, "ACE_LINUX_ELF_LINKER",
                                                "ACE_AAC_COLLECTIONS_LIB", "ACE_LINUX_TEXT_OBJECT"))
        if self.configs:
            tools.append(OBS.with_name("gen1-cycle"))
        manifest = dict(schema="gen1-cycle/1", commit=self.commit, tag=self.tag,
                        rustc=read("rustc", "-vV"), cargo=read("cargo", "-V"),
                        cpu=read("lscpu", "-p=CPU,CORE,SOCKET,NODE,MAXMHZ,MINMHZ"),
                        model=read("cat", "/sys/class/dmi/id/product_name"),
                        system=read("uname", "-a"),
                        affinity=sorted(os.sched_getaffinity(0)),
                        governors={str(p): p.read_text().strip() for p in sorted(
                            Path("/sys/devices/system/cpu/cpufreq").glob("policy*/scaling_governor"))},
                        suite=args.suite, phase=args.phase, cases=CASES, compile_fingerprint=self.original,
                        jobs=self.env["CARGO_BUILD_JOBS"], compile_runtime_budget=33554432,
                        worker_runtime_budget=134217728, worker_steps=8000000, request_ms=5000,
                        worker_deadline_ms=6000, producer="Spark AArch64", groups=["A", "B"],
                        files_sha256={str(p): sha(p) for p in [*tools, NUM, DRIVER]},
                        edit=EDIT.decode(), function_cache=None, project_cache=None)
        if self.configs:
            manifest.update(pair=args.pair, groups=list(args.pair or ""), round=args.round)
        (self.root / "manifest.json").write_text(json.dumps(manifest, indent=2))

    @contextmanager
    def mutate(self, sample, path, before, after):
        orig = self.sources[path]
        require(orig.count(before) == 1, f"nonunique edit {path}")
        new = orig.replace(before, after)
        sample.row["source"] = {"path": str(path), "before": hashlib.sha256(orig).hexdigest(),
                                "after": hashlib.sha256(new).hexdigest()}
        sample.start = now()
        completed = False
        try:
            restore(path, orig, new)
            yield sample.rebuild(True)
            completed = True
        finally:
            self.undo_start = now()
            if path.read_bytes() != orig:
                restore(path, new, orig)
            if not completed:
                # An error aborts the normal undo step. Preserve the error and
                # rebuild the source-bound binaries before leaving the tree.
                recovery = Sample(self, sample.mode, "aborted-" + sample.dir.name)
                recovery.rebuild(False)
                recovery.finish()

    def controls(self):
        mode = "debug"
        plain = Sample(self, mode, "off")
        plain.prepare(plain.dir / "cache", cold=True)
        plain.observe("43")
        plain.observe("missing_name")
        plain.observe("trap")
        plain.finish()
        detail = Sample(self, mode, "on")
        detail.prepare(detail.dir / "cache", cold=True, detail=True)
        require(plain.receipt["compiler_digest"] == detail.receipt["compiler_digest"],
                "observation changed compiler")
        detail.observe("43", trace=True)
        detail.observe("missing_name", trace=True)
        detail.observe("trap", trace=True)
        detail.finish()
        bad = Sample(self, mode, "guards")
        for name, env, reject, cancel in [
                ("caps", {"AAC1448_REQUEST_CAPS": "platform.mem"}, r"authorize.*unauthorized", None),
                ("cancel", {}, None, 0.8)]:
            dest = bad.dir / name
            bad.call(name, [PREP, "--mode", mode, "--cold", "--cache-dir", bad.dir / (name+"-cache"),
                            dest], env, reject=reject, cancel=cancel)
            require(not dest.exists(), "failed run published an output")
            require(not any((bad.dir / (name+"-cache") / "entries").glob("*")),
                    "failed run published a cache entry")
        pid = bad.row["steps"][-1]["pid"]
        debris = list(bad.dir.glob(".round.staging-*"))
        require(all(d.name.startswith(f".round.staging-{pid}-") and not d.is_symlink()
                    for d in debris), "unexpected staging owner")
        bad.row["isolated_cancel_staging"] = [d.name for d in debris]
        bad.prepare(bad.dir / "cancel-cache")
        bad.observe("42")
        bad.finish()
        for scene, path, before, after in [
                ("sentinel", NUM, DIGIT, SENTINEL),
                ("marker", DRIVER, MARK, b'return "bind.unresolved.marker"'),
                ("mir", NUM, DIGIT, EDIT)]:
            s = Sample(self, mode, scene)
            cache = s.dir / "cache"
            with self.mutate(s, path, before, after) as fp:
                s.prepare(cache, detail=scene == "mir", fingerprint=fp)
                if scene == "sentinel":
                    # With '8' decoded as 7, 81 - 38 becomes 71 - 37.
                    src, abc = s.dir / "main.at", s.dir / "sentinel.abc"
                    src.write_text("fn main() int { return 81 - 38 }\n")
                    s.call("sentinel", [s.dest / "aac1053-compile.exe"],
                           dict(AAC1047_INPUT=str(src), AAC1047_OUTPUT=str(s.dir / "report"),
                                AAC1047_TYPED="1", AAC1047_HIR="mir", AAC1055_ABC=str(abc),
                                A2X_RT_BUDGET="33554432"))
                    value = json.loads(s.call("av", ["target/debug/abc-av-run", abc]))["value"]
                    require(value == "34", f"missed decimal branch: {value}")
                    s.row["sentinel"] = value
                elif scene == "marker":
                    s.observe("marker", "compile")
                    s.observe("marker")
                    s.call("wrong-label", [OBS, "compile", "missing_name"], reject=r"^unexpected report .*bind\.unresolved\.marker 0 23\.\.35")
                    stale = r"Gen1 preparation is stale \(source fingerprint differs\)"
                    s.call("stale-parent", [self.root / "old-observe", "worker", "42"],
                           reject=stale)
                    # Hit a valid old entry through the old preparer, then require
                    # fresh admission to reject it before launching the compiler.
                    old = s.dir / "old"
                    old_worker = s.dir / "old-worker"
                    shutil.copy2(plain.dest / "gen1-worker.exe", old_worker)
                    s.call("old-preparer", [self.root / "old-preparer", "--mode", mode,
                           "--cache-dir", plain.cache, old], {WORKER: str(old_worker)})
                    prior = json.loads((old / "preparation.receipt.json").read_text())
                    require(prior["cache_hit"] and not prior["forced_cold"] and prior["skipped_stages"]
                            and prior["tools"]["worker"]["digest"] == plain.receipt["tools"]["worker"]["digest"]
                            and all(prior[k] == prior["produced_by"][k] == plain.receipt[k]
                                    for k in ("key", "fingerprint", "compiler_digest")), "not the old artifact")
                    s.call("stale-compiler", [OBS, "compile", "42"], {"AAC1053_GEN1_DIR": str(old)},
                           reject=stale)
                    swapped = s.dir / "swapped"
                    shutil.copytree(s.dest, swapped)
                    shutil.copy2(old_worker, swapped / "gen1-worker.exe")
                    s.call("stale-worker", [OBS, "worker", "42"], {"AAC1053_GEN1_DIR": str(swapped)},
                           reject="worker executable digest differs from preparation")
                else:
                    require(s.row["native"]["radix_digit_mir"] != detail.row["native"]["radix_digit_mir"],
                            "edit did not change raw MIR")
                    s.observe("43", "compile")
                    s.observe("43", trace=True)
                    s.observe("missing_name")
                s.finish()
            undo = Sample(self, mode, "restore-" + scene)
            undo.start = self.undo_start
            undo.rebuild(False)
            undo.bind(plain.dest)
            undo.observe("42")
            undo.finish()

    def batches(self, mode, group, n):
        batch = Sample(self, mode, "batch", group, n)
        cache = batch.dir / "cache"
        batch.prepare(cache, cold=True)
        # The cold row is a view of the first interval, not a second request.
        cold_end = now()
        self.batch(batch)
        cold = Sample(self, mode, "cold", group, n)
        cold.start = batch.start
        cold.row.update(start_utc_ns=batch.row["start_utc_ns"], load=batch.row["load"])
        cold.bind(batch.dest)
        cold.cache = cache
        cold.row.update(steps=batch.row["steps"][:1], receipt=batch.receipt,
                        parent_id=batch.row["id"], receipt_residual_ms=batch.row["receipt_residual_ms"])
        cold.finish(cold_end)
        hit = Sample(self, mode, "hit", group, n)
        hit.prepare(cache, hit=True)
        require(hit.receipt["compiler_digest"] == batch.receipt["compiler_digest"], "wrong hit")
        hit.finish()
        if n == 1 and group == "A":
            for trace in [False, True]:
                diagnostic = Sample(self, mode, "trace" if trace else "plain")
                diagnostic.bind(hit.dest)
                for case in ("43", "missing_name", "trap"):
                    diagnostic.observe(case, trace=trace)
                diagnostic.finish()
        warm = Sample(self, mode, "warm_batch", group, n)
        warm.bind(hit.dest)
        self.batch(warm)
        pure = Sample(self, mode, "pure", group, n)
        pure.bind(hit.dest)
        for case in CASES:
            pure.observe(case, "compile")
        pure.finish()

    @staticmethod
    def batch(sample):
        for case in CASES:
            sample.observe(case)
            if case == "42":
                sample.row["five_ns"] = now() - sample.start
        sample.project("events")
        sample.finish()

    def edits(self, mode, selected_round):
        seed = Sample(self, mode, "seed")
        seed.prepare(seed.dir / "cache")
        seed.observe("43", "compile")
        seed.observe("missing_name", "compile")
        seed.observe("43")
        seed.finish()
        for n in ([selected_round] if selected_round else range(1, 6)):
            for group in ("AB" if n % 2 else "BA"):
                project = Sample(self, mode, "project", group, n)
                project.bind(seed.dest)
                project.project("events")
                project.project("native")
                project.finish()
                for scene, case in (("success", "43"), ("refusal", "missing_name")):
                    # Independent snapshots preserve the original rustc
                    # incremental directory and exclude all previously seen edits.
                    initial = Sample(self, mode, f"initial-{group}-{scene}", number=n)
                    cache = initial.dir / "clone"
                    shutil.copytree(seed.cache, cache)
                    initial.start = now()
                    initial.prepare(cache, hit=True)
                    require(initial.receipt["key"] == seed.receipt["key"], "nonidentical seed")
                    initial.finish()
                    edit = Sample(self, mode, "edit_" + scene, group, n)
                    with self.mutate(edit, NUM, DIGIT, EDIT) as fp:
                        edit.prepare(cache, fingerprint=fp)
                        require(edit.receipt["key"] != seed.receipt["key"], "stale key")
                        edit.observe(case)
                        edit.finish()
                    undo = Sample(self, mode, "undo_" + scene, group, n)
                    undo.start = self.undo_start
                    undo.rebuild(False)
                    undo.prepare(cache, hit=True)
                    require(undo.receipt["key"] == seed.receipt["key"], "wrong undo")
                    undo.observe(case)
                    undo.finish()
                    if n == 1 and group == "A" and scene == "success":
                        replay = Sample(self, mode, "seen")
                        with self.mutate(replay, NUM, DIGIT, EDIT) as again:
                            replay.prepare(cache, hit=True, fingerprint=again)
                            replay.observe(case)
                            replay.finish()
                        reset = Sample(self, mode, "reset")
                        reset.rebuild(False)
                        reset.bind(seed.dest)
                        reset.observe(case)
                        reset.finish()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fingerprint")
    parser.add_argument("--suite", required=True, choices=["baseline", "identity", "configs"])
    parser.add_argument("--root", required=True, type=Path)
    parser.add_argument("--phase", choices=["all", "controls", "batches", "edits"], default="all")
    parser.add_argument("--mode", choices=["debug", "release"])
    parser.add_argument("--round", type=int, choices=range(1, 11))
    parser.add_argument("--pair", choices=["AB", "AC", "BS"])
    parser.add_argument("--control", type=Path, help="completed configs control root for a timed pair")
    args = parser.parse_args()
    if args.suite == "identity" and (args.round or args.phase != "all" or args.mode):
        parser.error("identity requires the entire debug experiment")
    if args.suite == "configs":
        timed = args.phase in ("batches", "edits")
        if (args.mode or (timed and not (args.pair and args.round and args.control))
                or (not timed and (args.pair or args.round or args.control))
                or (args.phase == "batches" and args.round > 6)):
            parser.error("configs: all/controls or --control ROOT --pair PAIR --phase batches/edits --round N")
    elif args.pair or args.control or (args.round and (args.phase not in ("batches", "edits")
            or args.round > (3 if args.phase == "batches" else 5))):
        parser.error("select batches 1..3 or edits 1..5")
    repo = Path.cwd()
    branch = re.fullmatch(r"plan-(\d+)-dev", read("git", "branch", "--show-current"))
    require(branch and (repo / ".git").is_file() and repo.parent.name == f"lang-{branch[1]}"
            and repo.parent.parent.name == ".wt" and repo.name == "auto-lang", "not plan worktree")
    p = Path(os.environ["AUTO_PLAN_ARTIFACTS"])
    require(p.is_absolute() and p.resolve(strict=True) == p and
            p == repo.parents[2] / "plan-artifacts" / f"plan-{branch[1]}" and
            args.root.parent == p and args.root.resolve() == args.root, "unsafe campaign root")
    require("DGX_Spark" in Path("/sys/class/dmi/id/product_name").read_text(), "not Spark")
    require(not os.getenv("CARGO_TARGET_DIR") and not read("git", "status", "--porcelain"),
            "dirty plan worktree or nonlocal target")
    def interrupt(signum, _frame):
        raise KeyboardInterrupt(f"cancelled by signal {signum}")

    for signum in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(signum, interrupt)
    lock = (p / "cycle.lock").open("a")
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    args.root.mkdir(mode=0o700)
    modes = [args.mode] if args.mode else ["debug", "release"]
    try:
        suite = Suite(args)
        if suite.configs:
            from configs import campaign
            campaign(suite, args)
        elif args.suite == "identity":
            from identity import campaign
            campaign(suite, Sample, require)
        elif args.phase in ("all", "controls"):
            suite.controls()
        if args.suite == "baseline" and args.phase in ("all", "batches"):
            for n in ([args.round] if args.round else range(1, 4)):
                for group in ("AB" if n % 2 else "BA"):
                    for mode in modes:
                        suite.batches(mode, group, n)
        if args.suite == "baseline" and args.phase in ("all", "edits"):
            for mode in modes:
                suite.edits(mode, args.round)
        require(not read("git", "status", "--porcelain") and suite.commit == read("git", "rev-parse", "HEAD"),
                "source changed during run")
        (suite.root / "complete").write_text(suite.commit + "\n")
    except BaseException as exc:
        append(args.root / "failures.jsonl", {"error": repr(exc), "time_ns": time.time_ns()})
        raise


if __name__ == "__main__":
    main()
