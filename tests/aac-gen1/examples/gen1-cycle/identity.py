"""Spark-only preparation/consumer reversals. Reuse gen1-cycle's meter and workload."""
import json
import re
import subprocess
import time
from pathlib import Path

PIN = "ACE_GEN1_EXPERIMENT_EXPECT"
CYCLE = Path("target/release/examples/gen1-cycle")
COMPILER = "aac1053-compile.exe"
MANIFEST = "compile.manifest"
RECEIPT = "preparation.receipt.json"


def verify(row, opt, algorithm, fp):
    desc = row["native_config"]
    producer = row["produced_by"] if row["cache_hit"] else row
    isa = desc["isa"]
    direct = producer["generation_details"]["direct_ac"]
    units = direct["units"]
    evidence = direct["stage_trace"]["isa_readback"]
    if not (row["mode"] == "debug" and row["fingerprint"] == fp
            and row["rustc_args"] == [] and row["effective_rustc_args"] == []
            and producer["cache_hit"] is False and producer["native_config"] == desc
            and producer["key"] == row["key"] and row["key"].startswith("exp1-")
            and producer["compiler_digest"] == row["compiler_digest"] == direct["elf_blake3"]
            and desc["experiment"] and desc["middle_end"]["rules"] == "off"
            and (isa["opt_level"], isa["regalloc_algorithm"]) == (opt, algorithm)
            and (isa["flags"]["opt_level"], isa["flags"]["regalloc_algorithm"]) == (opt, algorithm)
            and isa["flags"]["is_pic"] == "false"
            and isa["flags"]["enable_verifier"] == "true"
            and (isa["cranelift_version"], isa["regalloc2_version"]) == ("0.126.2", "0.13.5")
            and direct["authorization"]["requested_caps"] == desc["requested_caps"]
            and len(set(evidence["symbols"])) == len(evidence["symbols"]) == evidence["isa_reads"] == units > 0):
        raise ValueError("producer coverage or identity mismatch")
    return evidence


def event_controls(suite, Sample, require, cache, b, replaced):
    # Prepare ordinary v3 with the suite's public preparer and source-bound tools.
    # A cache hit is essential: changing the only record of a cold round would
    # not exercise the independent reader's produced_by checks.
    seed = Sample(suite, "debug", "ordinary-cold")
    seed.prepare(cache, cold=True)
    seed.finish()
    warm = Sample(suite, "debug", "ordinary-warm")
    warm.prepare(cache, hit=True)
    key = warm.receipt["key"]
    require(key.startswith("ac1-") and key == seed.receipt["key"] and
            warm.receipt["compiler_digest"] == seed.receipt["compiler_digest"] and
            PIN not in warm.env, "unexpected ordinary preparation")
    results = warm.row["event_admissions"] = []

    # These are event-only probes. Keep the Worker nonce/compile refusals separate.
    def check(case, env, changes=None, error=None):
        started = time.monotonic_ns()
        folder = Path(env["AAC1053_GEN1_DIR"])
        saved = {name: (folder / name).read_bytes() for name in changes or {}}
        try:
            for name, content in (changes or {}).items():
                if content is None:
                    (folder / name).unlink()
                else:
                    require(content.encode() != saved[name], f"{case}: unchanged {name}")
                    (folder / name).write_text(content)
            proc = subprocess.run([CYCLE, "event-admission"], env=env, text=True,
                                  capture_output=True, timeout=8)
            expected = 1 if error else 0
            require(proc.returncode == expected and not proc.stdout and
                    (not error or f"event admission: {error}" in proc.stderr),
                    f"{case}: event admission returned {proc.returncode}: {proc.stderr}")
        finally:
            for name, data in saved.items():
                (folder / name).write_bytes(data)
        results.append(dict(case=case, rc=proc.returncode, stderr=proc.stderr,
                            wall_ns=time.monotonic_ns() - started))

    check("ordinary-warm", warm.env)
    check("changed-current-tools", replaced.env)
    tools = "tools.manifest"
    ordinary_tools = (warm.dest / tools).read_text()
    experiment_tools = (b.dest / tools).read_text()
    require(ordinary_tools.replace("compiler_key " + key, "compiler_key " + b.receipt["key"])
            == experiment_tools, "expected only compiler_key to differ")

    # F-01: reconstruct the historical v3 shape from this run, with no native
    # markers in either receipt. Verify the historical control itself is legal.
    legacy = json.loads((warm.dest / RECEIPT).read_text())
    for record in (legacy, legacy["produced_by"]):
        del record["native_config"]
        record["key"] = record["key"].removeprefix("ac1-")
    del legacy["produced_by"]["generation_details"]["direct_ac"]["stage_trace"]["isa_readback"]
    historical = json.dumps(legacy, indent=2, ensure_ascii=False)
    public = (warm.dest / MANIFEST).read_text().split("native_id=")[0]
    old = {MANIFEST: public.replace("key=ac1-", "key="),
           tools: ordinary_tools.replace("compiler_key ac1-", "compiler_key ")}
    check("historical-warm", warm.env, {**old, RECEIPT: historical})
    check("historical-no-receipt", warm.env, {**old, RECEIPT: None})

    plain = {k: v for k, v in b.env.items() if k != PIN}
    public = (b.dest / MANIFEST).read_text().removeprefix("exp1:").split("native_id=")[0]
    public = public.replace("gen1-compile-experiment/1", "gen1-compile-manifest/3")
    public = public.replace("key=exp1-", "key=")
    mismatch = "event tools compiler_key mismatch"
    check("downgraded-b-no-receipt", plain, {MANIFEST: public, RECEIPT: None}, mismatch)
    check("downgraded-b-old-receipt", plain, {MANIFEST: public, RECEIPT: historical}, mismatch)
    stripped_tools = experiment_tools.replace("compiler_key exp1-", "compiler_key ")
    check("downgraded-b-stale-receipt", plain,
          {MANIFEST: public, tools: stripped_tools, RECEIPT: historical},
          "stripped or conflicting event preparation identity")
    check("restored-b", b.env)
    check("ordinary-experimental-key", warm.env, {tools: experiment_tools}, mismatch)
    check("restored-tools", warm.env)

    # F-02: mutate just the original mode, preserving the canonical encoding.
    raw = (warm.dest / RECEIPT).read_text()
    receipt = json.loads(raw)
    require(receipt["produced_by"]["mode"] == "debug" and
            json.dumps(receipt, indent=2, ensure_ascii=False) == raw, "unexpected warm receipt")
    receipt["produced_by"]["mode"] = "release"
    check("producer-mode", warm.env, {RECEIPT: json.dumps(receipt, indent=2, ensure_ascii=False)},
          "event native producer receipt mismatch")
    for side in ("current", "producer"):
        other = json.loads(raw)
        target = other if side == "current" else other["produced_by"]
        target["abi"] = "inconsistent"
        check(side + "-abi", warm.env,
              {RECEIPT: json.dumps(other, indent=2, ensure_ascii=False)},
              "event native producer receipt mismatch")
    check("restored-producer", warm.env)
    warm.finish()


def _consumer_probe(source, env, require, *, restored=None):
    """Reach both readers directly, including the actual Worker after launch."""
    start = time.monotonic_ns()
    nonce = f"guard-{start}"
    folder = Path(env["AAC1053_GEN1_DIR"])
    request = dict(schema="gen1worker/1", prep_dir=str(folder), source_path=str(source),
                   nonce=nonce, mode="debug", observe=["channel"], budget_ms=5000)
    proc = subprocess.run([folder / "gen1-worker.exe"], env=dict(env, ACE_GEN1_CYCLE_NONCE=nonce),
                          input=json.dumps(request) + "\n", capture_output=True, text=True,
                          timeout=8, check=True)
    reply, timing = json.loads(proc.stdout), json.loads(proc.stderr)
    require(reply["schema"] == request["schema"] and timing["schema"] == "gen1-cycle-worker/1"
            and reply["nonce"] == timing["nonce"] == nonce, "wrong Worker reply or trace")
    outcome = reply["outcome"]
    event = subprocess.run([CYCLE, "event-admission"], env=env, text=True,
                           capture_output=True, timeout=8)
    if restored is None:
        require(outcome["kind"] == "failure" and outcome["code"] == "gen1.preparation"
                and timing["stages_ns"]["compile"] is None, "Worker executed rejected artifact")
        require(event.returncode == 1 and not event.stdout and "event admission:" in event.stderr,
                "event admission accepted wrong directory")
    else:
        require(outcome["kind"] == "exit" and outcome["code"] == outcome["channel"]["payload"] == 14
                and outcome["channel"]["observable"] is True and timing["stages_ns"]["compile"] > 0
                and outcome["evidence"]["compiler_blake3"] == restored["compiler_digest"],
                f"restored Worker failed: {outcome}")
        require(event.returncode == 0 and not event.stdout, f"restored event failed: {event.stderr}")
    return dict(outcome=outcome, timing=timing, event_rc=event.returncode,
                event_stderr=event.stderr, wall_ns=time.monotonic_ns() - start)


def config_guards(checks, left, right, cache, require):
    """Exercise a prepared pair outside the timed trials. Leave both inputs intact."""
    require(left.receipt["key"] != right.receipt["key"] and left.env[PIN] != right.env[PIN],
            "expected distinct experimental identities")
    checks.call("reopen", [CYCLE, "reopen-experiment", checks.dir / "same",
                           left.dest, left.env[PIN], right.dest, right.env[PIN]])
    source = checks.dir / "main.at"
    source.write_text("fn main() int { return 2 + 12 }\n")
    probes = checks.row["pin_guards"] = []
    for target, other in ((right, left), (left, right)):
        rejected = _consumer_probe(source, target.env | {PIN: other.env[PIN]}, require)
        error = "experiment expectation mismatch"
        require(rejected["outcome"]["detail"] == error and
                f"event admission: {error}" in rejected["event_stderr"],
                f"wrong PIN refusal: {rejected}")
        restored = _consumer_probe(source, target.env, require, restored=target.receipt)
        probes.append(dict(target=target.receipt["key"], wrong=other.receipt["key"],
                           rejected=rejected, restored=restored))

    # The injected ISA is always none + backtracking, even for the B/S pair.
    isa = right.receipt["native_config"]["isa"]
    opt, alloc = isa["opt_level"], isa["regalloc_algorithm"]
    if opt != "none":
        detail = f"opt_level: expected {opt}, actual none"
    else:
        require(alloc != "backtracking", "first-unit injection would be ineffective")
        detail = f"regalloc_algorithm: expected {alloc}, actual backtracking"
    dest, isolated = checks.dir / "mismatch-first", cache / "mismatch-first"
    require(not dest.exists() and not isolated.exists(), "stale injection output")
    producer = right.receipt.get("produced_by", right.receipt)
    trace = producer["generation_details"]["direct_ac"]["stage_trace"]
    # The readback stores ac8.<owner>.<unit>, while the diagnostic names the unit.
    unit = trace["isa_readback"]["symbols"][0].split(".", 2)[2]
    error = f"[emit] mn.admit.isa: unit `{unit}`: index=0 {detail}"
    output = checks.call("mismatch-first", [CYCLE, "prepare-experiment", opt, alloc,
                                            "mismatch-first", isolated, dest],
                         reject=re.escape(error))
    require(not output and not dest.exists() and not isolated.exists()
            and not any(checks.dir.glob(".round.staging-*")), "failed injection published")
    checks.row["first_unit_error"] = (checks.dir / "mismatch-first.stderr").read_text().strip()


def campaign(suite, Sample, require):
    root = suite.root
    cache = root / "identity-cache"

    def prepare(name, opt, hit, action="normal", extra=None):
        s = Sample(suite, "debug", name)
        dest = s.dir / "debug"
        s.cache = cache
        args = [CYCLE, "prepare-experiment", opt, "backtracking", action, cache, dest]
        report = json.loads(s.call("prepare", args, extra))
        s.bind(dest)
        s.env[PIN] = report["pin"]
        s.row["receipt"] = r = s.receipt
        require(r["cache_hit"] == report["hit"] == hit and report["key"] == r["key"] and
                r["forced_cold"] == (action == "cold") and report["fingerprint"] == suite.original,
                "unexpected experiment cache state")
        evidence = verify(r, opt, "backtracking", suite.original)
        require(report["pin"].split(":")[1:3] == [r["key"], r["compiler_digest"]], "pin")
        s.row["pin"] = report["pin"]
        s.row["isa_reads"] = evidence["isa_reads"]
        return s

    a = prepare("a", "none", False)
    a.observe("14", "compile")
    a.observe("14")
    a.project("events")
    a.finish()
    warm = prepare("a-warm", "none", True)
    warm.finish()
    b = prepare("b", "speed", False)
    b.observe("14", "compile")
    b.observe("14")
    b.project("events")
    b.finish()
    require(a.receipt["key"] != b.receipt["key"] and
            a.receipt["compiler_digest"] != b.receipt["compiler_digest"], "config crossover")
    again = prepare("a-restart", "none", True)
    again.finish()
    cold = prepare("a-cold", "none", False, "cold")
    cold.finish()
    for item in (warm, again, cold):
        require(item.receipt["key"] == a.receipt["key"] and
                item.receipt["compiler_digest"] == a.receipt["compiler_digest"], "A identity changed")

    bad = Sample(suite, "debug", "guards")
    # A rejected flag can exit before the first nonempty RSS sample.
    # This is an argument-validation witness, never a resource sample.
    invalid = bad.dir / "invalid"
    started = time.monotonic_ns()
    refusal = subprocess.run([CYCLE, "prepare-experiment", "none", "invalid_regalloc",
                              "normal", cache, invalid], env=bad.env,
                             capture_output=True, text=True, timeout=8)
    bad.row["invalid_argument"] = dict(wall_ns=time.monotonic_ns() - started,
                                       rc=refusal.returncode, stderr=refusal.stderr)
    require(refusal.returncode == 1 and not refusal.stdout and not invalid.exists() and
            "regalloc_algorithm=invalid_regalloc" in refusal.stderr, "invalid allocator admitted")
    for label, level, alloc, action, message, extra, cancel in [
            ("mismatch", "speed", "backtracking", "mismatch", r"emit.*mn.admit.isa.*index=1.*expected speed.*actual none", {}, None),
            ("withdraw", "none", "backtracking", "normal", r"authorize.*mn.unsupported.host.unauthorized",
             {"AAC1448_REQUEST_CAPS": "platform.mem"}, None),
            ("cancel", "none", "backtracking", "cold", None, {}, 0.8)]:
        dest = bad.dir / label
        bad.call(label, [CYCLE, "prepare-experiment", level, alloc, action, cache, dest],
                 extra, reject=message, cancel=cancel)
        require(not dest.exists(), "failed run published")
    pid = bad.row["steps"][-1]["pid"]
    debris = list(bad.dir.glob(".round.staging-*"))
    require(all(d.name.startswith(f".round.staging-{pid}-") and not d.is_symlink()
                for d in debris), "unexpected staging owner")
    bad.row["isolated_cancel_staging"] = [d.name for d in debris]
    bad.finish()
    restored = prepare("restored", "none", True)
    restored.observe("14")
    restored.finish()

    # Change tools while retaining the compiler. Unstripped copies are valid
    # current tools with different identities.
    replaced = prepare("replace", "none", True, extra={
        "ACE_AAC1053_WORKER": str(Path("target/debug/gen1-worker").resolve()),
        "ACE_AAC1053_BRIDGE": str(Path("target/debug/ace-aac-bridge").resolve())})
    for name in ("worker", "bridge"):
        require(replaced.receipt["tools"][name]["digest"] !=
                replaced.receipt["produced_by"]["tools"][name]["digest"], "unchanged " + name)
    replaced.observe("14")
    replaced.finish()

    # A fresh process re-admits the same path after acceptance, rejection and repair.
    checks = Sample(suite, "debug", "reopen")
    for i in range(2):
        checks.call(f"swap{i}", [CYCLE, "reopen-experiment", checks.dir / "same",
                                 a.dest, a.env[PIN], b.dest, b.env[PIN]])
    source = checks.dir / "main.at"
    source.write_text("fn main() int { return 2 + 12 }\n")

    def refuse(env):
        probe = _consumer_probe(source, env, require)
        checks.row.setdefault("refusals", []).append(probe["outcome"]["detail"])

    refuse(dict(b.env, **{PIN: a.env[PIN]}))
    refuse({k: v for k, v in b.env.items() if k != PIN})
    refuse(dict(b.env, AAC1448_REQUEST_CAPS="platform.mem"))
    text = (b.dest / MANIFEST).read_text()
    # Remove the experiment markers and external expectation together.
    # A v3 reader must also look for residual evidence in producer receipts.
    plain = {k: v for k, v in b.env.items() if k != PIN}
    downgraded = text.removeprefix("exp1:").replace("gen1-compile-experiment/1", "gen1-compile-manifest/3")
    try:
        (b.dest / MANIFEST).write_text(downgraded.replace("key=exp1-", "key=ac1-"))
        refuse(plain)
    finally:
        (b.dest / MANIFEST).write_text(text)
    def strip_markers(sample):
        saved = {k: (sample.dest / k).read_text() for k in [MANIFEST, "tools.manifest", RECEIPT]}
        try:
            public = saved[MANIFEST].removeprefix("exp1:").split("native_id=")[0]
            public = public.replace("gen1-compile-experiment/1", "gen1-compile-manifest/3")
            (sample.dest / MANIFEST).write_text(public.replace("key=exp1-", "key="))
            (sample.dest / "tools.manifest").write_text(saved["tools.manifest"].replace("compiler_key exp1-", "compiler_key "))
            raw = json.loads(saved[RECEIPT])
            del raw["native_config"]
            raw["key"] = raw["key"].removeprefix("exp1-")
            (sample.dest / RECEIPT).write_text(json.dumps(raw, indent=2))
            refuse({k: v for k, v in sample.env.items() if k != PIN})
        finally:
            for k, value in saved.items():
                (sample.dest / k).write_text(value)
    strip_markers(b)
    strip_markers(warm)
    for filename, contents in [
            (MANIFEST, (a.dest / MANIFEST).read_bytes()),
            (COMPILER, (a.dest / COMPILER).read_bytes()),
            (RECEIPT, (a.dest / RECEIPT).read_bytes()),
            ("tools.manifest", (a.dest / "tools.manifest").read_bytes()),
            (MANIFEST, (text + "mode=debug\n").encode()),
            (MANIFEST, (text + "future_setting=1\n").encode()),
            (MANIFEST, text.split("native_id=")[0].encode()),
            (MANIFEST, text.replace("gen1-compile-experiment/1", "gen1-compile-manifest/3").encode())]:
        path = b.dest / filename
        good = path.read_bytes()
        try:
            path.write_bytes(contents)
            refuse(b.env)
        finally:
            path.write_bytes(good)
    checks.finish()
    event_controls(suite, Sample, require, cache, b, replaced)

    # Change production evidence while keeping valid JSON. A bad cached
    # compiler must be quarantined and rebuilt before it may serve a hit.
    entry = cache / "entries" / a.receipt["key"]
    stored = entry / "receipt.json"
    damaged = stored.read_text()
    require(damaged.count('"isa_reads": ') == 1, "no producer readback")
    stored.write_text(damaged.replace('"isa_reads": ', '"isa_reads": 1', 1))
    rebuilt = prepare("rebuild", "none", False)
    require(rebuilt.receipt["quarantined_entries"] and rebuilt.receipt["cache_refusals"],
            "bad receipt was not quarantined")
    rebuilt.finish()
    reread = prepare("reopen-good", "none", True)
    require(reread.receipt["compiler_digest"] == a.receipt["compiler_digest"], "lost good ELF")
    reread.observe("14")
    reread.finish()
    require(not list(cache.glob("locks/*.lock")), "stale cache lock")

    # Two processes waiting on the same untouched key must publish two
    # complete rounds from just one generation, with independent tooling.
    race = root / "same-key"
    race.mkdir()
    def contender(index):
        dest = race / str(index)
        args = [CYCLE, "prepare-experiment", "none", "backtracking", "normal", race / "cache", dest]
        result = subprocess.run(args, env=suite.env, capture_output=True, text=True, check=True, timeout=180)
        report = json.loads(result.stdout)
        current = json.loads((dest / RECEIPT).read_text())
        verify(current, "none", "backtracking", suite.original)
        require(report["key"] == a.receipt["key"] == current["key"], "race changed key")
        return report["hit"]
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(max_workers=2) as pool:
        hits = list(pool.map(contender, range(2)))
    require(sorted(hits) == [False, True], "race published twice")
    (race / "outcomes.json").write_text(json.dumps(hits))
