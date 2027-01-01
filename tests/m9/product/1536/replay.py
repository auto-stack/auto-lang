"""PLAN-1536 suspension fixtures and oracles. --self-test never invokes a candidate."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from hashlib import sha256
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from time import perf_counter

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import m8_b4_safety_amp_verify as b4
import m8_sdk_package as package

LANGUAGE = ROOT / "crates/auto-lang/test/cases/language"
CORPUS = LANGUAGE / "17_async/tasks-actors.case.ad"
CODE = "verify.closure-borrow-escape"
MESSAGE = "cannot be captured by another closure"
COMMANDS = ("check", "run", "build")
RESTORE = ("460", "470", "460")  # Same project and cache, compare to a separate cold 460.
SHIFT = "// 借用位置\n".encode()
RENAMES = {b"s": b"text", b"size": b"measure", b"n": b"length", b"f": b"task_result"}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def extract(corpus, name, digest, expected):
    _, case = corpus.split(f'id: "av.parity.1370.async-borrow-{name}"\n'.encode())
    case = case.split(b"\n## Case:", 1)[0]
    _, body = case.split(b'### Auto\npath: "main.at"\n\n```auto\n')
    source, probe = body.split(b"```\n\n### Probe av\n")
    require(source.endswith(b"\n") and sha256(source).hexdigest() == digest, "source drift")
    av = probe.split(b"\n### ", 1)[0].decode().splitlines()
    require(all(line in av for line in expected), "AV expectation drift")
    return source


@dataclass(frozen=True)
class Case:
    source: bytes
    value: int | None
    read: tuple[int, int]
    call: tuple[int, int]
    sleep: tuple[int, int]
    wait: tuple[int, int]


def sample(source, value, names=None, *, pre_call=False):
    def span(text, start=0):
        require(source.count(text, start) == 1, f"ambiguous {text!r}")
        lo = source.index(text, start)
        return lo, lo + len(text)

    s, size, n, f = ((names or {}).get(k, k) for k in (b"s", b"size", b"n", b"f"))
    read = span(s + b".len()")
    task = span(b"~{")
    sleep = span(b"sleep(25)")
    wait = span(f + b".wait")
    require(read < task < sleep < wait, "task boundaries")
    token = size + b"()"
    if value is None:
        # A preceding synchronous call must not hide the capture inside the future.
        call = span(token, task[1])
        require(source.count(token) == 1 + pre_call and sleep < call < wait
                and b'must-not-run' in source, "capture site")
    else:
        call = span(token)
        add = span(n + b" + " + str(value - len(b"abcdef")).encode())
        require(read < call < task and sleep < add < wait and b"must-not-run" not in source,
                "synchronous read")
    return Case(source, value, read, call, sleep, wait)


def cases():
    corpus = CORPUS.read_bytes()
    legal = extract(corpus, "consumed-before-wait",
                    "95c4063ae43ed6c648431befafc67229a2e47c4495790389fe1ee780a1302839",
                    ["exit: 42"])
    rejected = extract(corpus, "capture-rejects",
                       "13595db1090115b0d6eaef9b4fa1ed4eec9fdd32f0eddcf8d7a8b9aaa2e9982b",
                       ['stage: "verify"', f'code: "{CODE}"', f'message-contains: "{MESSAGE}"'])
    result = {}
    for key, source, value in (("460", legal, 42), ("470", rejected, None)):
        result[key] = sample(source, value)
        changed = re.sub(rb"\b(s|size|n|f)\b", lambda m: RENAMES[m[0]], source)
        result[key + "-renamed"] = sample(changed, value, RENAMES)
        result[key + "-utf8"] = sample(SHIFT + source, value)
    result["460-plus35"] = sample(legal.replace(b"+ 36", b"+ 35"), 41)
    twice = rejected.replace(b"    let f =", b"    let n = size()\n    let f =")
    result["470-after-sync"] = sample(twice, None, pre_call=True)
    return result


def check_cli(receipt, command, manifest):
    require(receipt["schema"] == "m8.aace-cli-receipt/1" and receipt["command"] == command
            and receipt["ace_impl"] == "auto" and receipt["origin"] == "cli_flag"
            and receipt["sdk_probed"] is True
            and receipt["race_invocations"] == receipt["project_rs_invocations"] == 0,
            "CLI route")
    tools = {name: entry["sha256"] for name, entry in manifest["tools"].items()}
    require(receipt["target_triple"] == manifest["target_triple"] == "aarch64-unknown-linux-gnu"
            and receipt["sdk_digest"] == manifest["sdk_digest"]
            and receipt["sdk_version"] == manifest["sdk_version"]
            and receipt["tool_sha256"] == tools, "SDK identity")


def check_rejection(case, command, manifest, rc, receipt, report, stderr, artifacts):
    """Check CLI and raw AAC first diagnostic, plus all newly written ABC/ELF paths."""
    require(case.value is None and command in COMMANDS, "wrong lane")
    check_cli(receipt, command, manifest)
    require(rc == 1 and receipt["ok"] is False and receipt["verdict"] == "diagnostics"
            and receipt["aace_invocations"] == 1 and "error" not in receipt, "not rejected by AAC")
    require(not artifacts and not any(k.startswith(("abc_", "elf_", "pe_", "hir_", "aav_", "verify_run_", "run_"))
                                      for k in receipt), "unexpected artifact or execution")
    require("must-not-run" not in stderr + report + str(receipt), "side effect")
    lo, hi = case.call
    prefix = f"ERROR {CODE} 0 {lo}..{hi} verify "
    first = report.partition("\n")[0]
    require(first.startswith(prefix) and MESSAGE in first, "raw first diagnostic")
    diagnostic = receipt["diagnostics"][0]
    require((diagnostic["stage"], diagnostic["code"], diagnostic["location"], diagnostic["message"])
            == ("verify", CODE, f"module=0 span={lo}..{hi}", first[len(prefix):]), "CLI diagnostic")


def check_owner(case, package, source, checked_module, checked_source_sha256):
    # Identical programs in different packages can produce byte-identical ABC.
    # The checked identity must come from the upstream record, not the CLI receipt.
    require(checked_module == f"{package}.main" == "app.main", "module mismatch")
    require(source == case.source and sha256(source).hexdigest() == checked_source_sha256,
            "source mismatch")


def check_payload(data, receipt):
    require(receipt["command"] == "run" and data and len(data) == receipt["abc_bytes"]
            and sha256(data).hexdigest() == receipt["abc_sha256"], "ABC receipt mismatch")


def check_run_path(path, receipt, pid):
    # The same cache namespace can contain earlier runs of this exact source.
    # Use the actual CLI child's PID, never infer it from the selected ABC path.
    require(path.is_absolute() and path.name == "s.abc"
            and path.parent.parent == Path(receipt["cache_dir"])
            and re.fullmatch(rf"m8cli_run_{pid}_[0-9]+", path.parent.name),
            "ABC not from this CLI run")


def admit_abc(tool, path, receipt, case, *, manifest, project, package, pid,
              checked_module, checked_source_sha256):
    """T-04 passes the run's s.abc, actual project and independently checked owner."""
    check_cli(receipt, "run", manifest)
    entry = project / "main.at"
    require(list(project.rglob("*.at")) == [entry] and not entry.is_symlink(), "wrong project")
    check_owner(case, package, entry.read_bytes(), checked_module, checked_source_sha256)
    check_run_path(path, receipt, pid)
    require(tool.is_absolute() and tool.is_file() and path.is_file() and path.resolve() == path,
            "prepared tool and ABC required")
    data = path.read_bytes()
    require(case.value in (41, 42), "no ABC expected for rejection")
    check_payload(data, receipt)
    proc = subprocess.run([tool, path, str(case.value), checked_module], cwd=path.parent,
                          check=True, stdout=subprocess.PIPE, timeout=8)
    result = json.loads(proc.stdout)
    require(result["module"] == checked_module and result["result"] == case.value
            and result["steps"] > 0 and result["parked_awaits"] == result["woken_awaits"] == 1
            and result["live_text_after_cleanup"] == 0, "independent ABC result")
    require(path.read_bytes() == data, "ABC changed during admission")
    return result


def self_test():
    start = perf_counter()
    samples = cases()
    preparation = perf_counter() - start
    times = {}

    def verify(name, fn, *args, failure=None):
        then = perf_counter()
        try:
            fn(*args)
        except ValueError as exc:
            if str(exc) != failure:
                raise
        else:
            require(failure is None, f"ineffective control: {name}")
        times[name] = perf_counter() - then

    # Independent byte offsets, including the UTF-8 prefix and renamed identifiers.
    expected = {
        "460": (93, 99), "470": (130, 136),
        "460-renamed": (107, 116), "470-renamed": (149, 158),
        "460-utf8": (109, 115), "470-utf8": (146, 152),
        "460-plus35": (93, 99), "470-after-sync": (149, 155),
    }
    require(samples.keys() == expected.keys(), "case selection")
    for key, case in samples.items():
        verify(key, require, case.call == expected[key], f"{key}: {case.call}")
    legal, capture, restored = (samples[k] for k in RESTORE)
    verify("460-spans", require, (legal.read, legal.sleep, legal.wait)
           == ((71, 78), (115, 124), (146, 152)), "460 spans")

    def restore_source():
        require(legal.source != capture.source and restored == cases()["460"], "restore source")

    verify("restore", restore_source)

    digest = sha256(legal.source).hexdigest()
    verify("owner", check_owner, legal, "app", legal.source, "app.main", digest)
    verify("package", check_owner, legal, "other", legal.source, "app.main", digest,
           failure="module mismatch")
    verify("module", check_owner, legal, "app", legal.source, "other.main", digest,
           failure="module mismatch")
    verify("source", check_owner, legal, "app", capture.source, "app.main", digest,
           failure="source mismatch")
    verify("version", check_owner, legal, "app", legal.source, "app.main",
           sha256(capture.source).hexdigest(), failure="source mismatch")

    # Unit inputs to the assertion only. No CLI, SDK, execution or resource evidence is produced.
    cache = Path.cwd() / "cache"
    path = cache / "m8cli_run_123_0" / "s.abc"
    route = {"cache_dir": str(cache)}
    verify("current-run", check_run_path, path, route, 123)
    verify("old-run", check_run_path, path, route, 124, failure="ABC not from this CLI run")
    verify("wrong-cache", check_run_path, path, {"cache_dir": str(cache.parent)}, 123,
           failure="ABC not from this CLI run")
    payload = dict(command="run", abc_bytes=2, abc_sha256=sha256(b"ab").hexdigest())
    verify("payload-digest", check_payload, b"ab", payload)
    verify("payload-substituted", check_payload, b"ba", payload, failure="ABC receipt mismatch")
    verify("payload-length", check_payload, b"ab", dict(payload, abc_bytes=1),
           failure="ABC receipt mismatch")
    raw = f"ERROR {CODE} 0 130..136 verify {MESSAGE}\n"
    diag = dict(code=CODE, stage="verify", location="module=0 span=130..136", message=MESSAGE)
    sdk = dict(sdk_version="test", sdk_digest="unit", target_triple="aarch64-unknown-linux-gnu")
    manifest = dict(sdk, tools={"aac": {"sha256": "tool"}})
    rejection = dict(sdk, schema="m8.aace-cli-receipt/1", ace_impl="auto", origin="cli_flag",
                     sdk_probed=True, race_invocations=0, project_rs_invocations=0,
                     tool_sha256={"aac": "tool"}, ok=False, verdict="diagnostics",
                     aace_invocations=1, diagnostics=[diag])
    for cmd in COMMANDS:
        rec = dict(rejection, command=cmd)
        verify(cmd, check_rejection, capture, cmd, manifest, 1, rec, raw, "", [])
        verify(cmd + "-artifact", check_rejection, capture, cmd, manifest, 1, rec, raw, "",
               ["app.elf" if cmd == "build" else "s.abc"], failure="unexpected artifact or execution")

    def reject(name, reason, *, case=capture, report=raw, stderr="", **fields):
        rec = dict(rejection, command="run")
        rec.update(fields)
        verify(name, check_rejection, case, "run", manifest, 1, rec, report, stderr, [], failure=reason)

    for field, bad in (("schema", "old"), ("command", "check"), ("ace_impl", "rust"),
                       ("origin", "default_omitted"), ("sdk_probed", False),
                       ("race_invocations", 1), ("project_rs_invocations", 1)):
        reject(field, "CLI route", **{field: bad})
    for field, bad in (("sdk_digest", "old"), ("sdk_version", "old"), ("target_triple", "other"),
                       ("tool_sha256", {})):
        reject(field, "SDK identity", **{field: bad})
    for name, text in (
        ("old-resolve", "ERROR source.closure-capture-unsupported 0 0..0 resolve capture\n" + raw),
        ("stage", raw.replace(" verify ", " resolve ")),
        ("zero", raw.replace("130..136", "0..0")),
        ("sleep", raw.replace("130..136", "119..124")),
        ("message", raw.replace(MESSAGE, "unrelated") + raw),
    ):
        reject(name, "raw first diagnostic", report=text)
    reject("old-position", "raw first diagnostic", case=samples["470-utf8"])
    reject("earlier-sync", "raw first diagnostic", case=samples["470-after-sync"],
           report=raw.replace("130..136", "93..99"))
    reject("cli-first", "CLI diagnostic", diagnostics=[dict(diag, stage="resolve"), diag])
    reject("aav", "unexpected artifact or execution", aav_result="i32:42")
    reject("hir", "unexpected artifact or execution", hir_bytes=1)
    reject("extra-call", "not rejected by AAC", aace_invocations=2)
    reject("print", "side effect", stderr="must-not-run")
    for name, seconds in times.items():
        print(f"{name} {seconds:.9f}s")
    elapsed = perf_counter() - start
    print(f"{len(times)} fixture/oracle checks, preparation {preparation:.9f}s, total {elapsed:.9f}s")
    require(elapsed <= 10, "self-test over 10 seconds")


def run_cli(cli, sdk, base, project, cmd, manifest, shared=None):
    lane = base / cmd
    lane.mkdir(parents=True)
    cache = shared or lane / "cache"
    cache.mkdir(parents=True, exist_ok=True)
    existing = set(cache.rglob("*"))
    output = lane / "app.elf"
    argv = [str(cli), "--ace-impl=auto", "--sdk-root", str(sdk), "--cache-dir",
            str(cache), cmd, "--project", str(project)]
    if cmd == "build":
        argv += ["--out", str(output)]
    proc = subprocess.Popen(argv, cwd=lane, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    pid = proc.pid
    stdout, stderr = proc.communicate(timeout=10)
    (lane / "receipt.json").write_bytes(stdout)
    (lane / "stderr").write_bytes(stderr)
    receipt = json.loads(stdout)
    check_cli(receipt, cmd, manifest)
    report_name = {"check": "check-report.txt", "run": "run-compile.txt", "build": "build-compile.txt"}[cmd]
    report, = set(cache.rglob(report_name)) - existing
    new_abc = sorted(p for p in (set(cache.rglob("*.abc")) - existing) if p.is_file())
    artifacts = [str(p) for p in new_abc]
    if output.exists():
        artifacts.append(str(output))
    return proc.returncode, pid, receipt, report.read_text(), stderr.decode("utf-8", "replace"), new_abc, artifacts


def raw_aac_probe(sdk, project, lane, mode, steps=200000000):
    lane.mkdir(parents=True)
    report, abc = lane / "report.txt", lane / "program.abc"
    env = dict(A2X_RT_BUDGET="2199023255552", AAC1047_STEPS=str(steps),
               AAC1047_PROJECT=str(project), AAC1047_PACKAGE="app",
               AAC1047_SYS_TARGET="Linux", AAC1047_INVENTORY="main",
               AAC1047_OUTPUT=str(report), AAC1047_TYPED="1", AAC1047_HIR=mode,
               AAC1055_ABC=str(abc))
    proc = subprocess.run([str(sdk / "bin/aac1053-compile.exe")], cwd=lane,
                          capture_output=True, env=env, timeout=10)
    require(proc.returncode == 0 and not abc.exists(), (lane, proc.stderr[:200]))
    return report.read_text()


def verify_facts_observer(facts_bin, key, case):
    env = {"SCHED_SOURCE": case.source.decode(), "SCHED_STEPS": "100000"}
    proc = subprocess.run([str(facts_bin)], check=True, capture_output=True, env=env, timeout=8)
    text = proc.stdout.decode()
    require(not proc.stderr and text.startswith("value:aac.suspension-facts/1\n"), (key, text, proc.stderr))
    require("FRONTEND generated-auto-av\n" in text
            and f"SOURCE {len(case.source)} {b4.blake3_hash(case.source).hex()}\n" in text, (key, text))
    if case.value is None:
        lo, hi = case.call
        require("STATUS -233\n" in text and f"ERROR-SPAN 0 {lo}..{hi}\n" in text
                and f"ERROR {CODE} 0 {lo}..{hi} verify " in text and MESSAGE in text
                and "SUSPENSION-STATUS" not in text and "BORROW-END" not in text, (key, text))
        atomic = subprocess.run([str(facts_bin)], check=True, capture_output=True,
                                env=dict(env, SCHED_MODE="conflict-atomic"), timeout=8)
        atext = atomic.stdout.decode()
        require(f"REJECT -233 UNCHANGED 0 {lo}..{hi}\n" in atext
                and f"ERROR {CODE} 0 {lo}..{hi} verify " in atext, (key, atext))
    else:
        rlo, rhi = case.read
        clo, chi = case.call
        slo, shi = case.sleep
        wlo, whi = case.wait
        require("STATUS 0\n" in text and "SUSPENSION-STATUS resolved\n" in text, (key, text))
        require(f"BORROW-READ 0 {rlo}..{rhi} " in text, (key, text))
        require(f"SYNC-CALL 0 {clo}..{chi} " in text, (key, text))
        require(f"BORROW-END 0 {clo}..{chi} " in text and " reason=sync-call\n" in text, (key, text))
        cap_lines = [ln for ln in text.splitlines() if ln.startswith("CAPTURE ")]
        require(len(cap_lines) == 1 and f" origin=0:{clo}..{chi} " in cap_lines[0]
                and " kind=value " in cap_lines[0], (key, cap_lines))
        sleep_lines = [ln for ln in text.splitlines() if ln.startswith(f"SUSPEND 0 {slo}..{shi} kind=sleep ")]
        wait_lines = [ln for ln in text.splitlines() if ln.startswith(f"SUSPEND 0 {wlo}..{whi} kind=wait ")]
        cleanup_lines = [ln for ln in text.splitlines() if ln.startswith("CLEANUP-OWNER ")]
        require(len(sleep_lines) == 1 and len(wait_lines) == 1 and len(cleanup_lines) == 1, (key, text))
        s_root = re.search(r"root=(\d+) gen=1 ", cleanup_lines[0])[1]
        s_owner = re.search(r"owner=(\d+) ", cleanup_lines[0])[1]
        n_root = re.search(r"root=(\d+) gen=1 ", cap_lines[0])[1]
        task_id = re.search(r"task=(\d+) ", cap_lines[0])[1]
        require(s_root != n_root and s_owner != task_id, (key, text))
        require(f"live_task={n_root}:1 " in sleep_lines[0]
                and f"live_caller={s_root}:1" in sleep_lines[0], (key, sleep_lines))
        require(f"task={task_id} owner={s_owner} " in wait_lines[0]
                and f"live_caller={s_root}:1," in wait_lines[0]
                and f"live_task={n_root}:1" in wait_lines[0], (key, wait_lines))
        require(f"borrow_ended=0:{clo}..{chi} release=scope" in cleanup_lines[0], (key, cleanup_lines))


def run_candidate_case(args, key, case, manifest):
    start = perf_counter()
    base = args.out / key
    project = base / "project"
    project.mkdir(parents=True)
    (project / "main.at").write_bytes(case.source)
    if args.facts is not None:
        verify_facts_observer(args.facts, key, case)
    if case.value is None:
        for cmd in COMMANDS:
            rc, _pid, rec, report, stderr, _abc, artifacts = run_cli(
                args.cli, args.sdk, base, project, cmd, manifest)
            check_rejection(case, cmd, manifest, rc, rec, report, stderr, artifacts)
        if key == "470":
            res_rep = raw_aac_probe(args.sdk, project, base / "resources", "resources")
            lo, hi = case.call
            require(res_rep.startswith(f"ERROR {CODE} 0 {lo}..{hi} verify ")
                    and MESSAGE in res_rep and "ACCESS " not in res_rep
                    and "CHECKED-RESOURCES" not in res_rep, (key, res_rep))
        return key, perf_counter() - start, None
    # Legal case (460 and its variants)
    rc, _pid, rec, report, stderr, new_abc, artifacts = run_cli(
        args.cli, args.sdk, base, project, "check", manifest)
    require(rc == 0 and rec["ok"] is True and rec["verdict"] == "clean"
            and rec["aace_invocations"] == 1 and not artifacts and not new_abc
            and report.startswith("hir("), (key, rc, rec, report[:120]))
    rc, pid, rec, report, stderr, new_abc, artifacts = run_cli(
        args.cli, args.sdk, base, project, "run", manifest)
    require(len(new_abc) == 1, (key, new_abc))
    abc_path = new_abc[0].resolve()
    check_run_path(abc_path, rec, pid)
    data = abc_path.read_bytes()
    check_payload(data, rec)
    require(rc == 0 and rec["ok"] is True and rec["verdict"] == "ok"
            and rec["aace_invocations"] == 2 and rec["aav_status"] == "OK"
            and rec["aav_steps"] > 0 and rec["aav_result"] == f"i32:{case.value}"
            and rec["aav_live_allocs"] == 0 and report.startswith("MIR "), (key, rc, rec))
    admitted = None
    if key in ("460", "460-plus35"):
        admitted = admit_abc(
            args.admit, abc_path, rec, case, manifest=manifest, project=project,
            package="app", pid=pid, checked_module="app.main",
            checked_source_sha256=sha256(case.source).hexdigest())
        if key == "460":
            # V-04 mutation controls on the real 460 ABC.
            bad_val = subprocess.run([str(args.admit), str(abc_path), "41", "app.main"],
                                     capture_output=True, timeout=8)
            require(bad_val.returncode != 0, "admit accepted wrong expected value")
            bad_owner = subprocess.run([str(args.admit), str(abc_path), "42", "other.main"],
                                       capture_output=True, timeout=8)
            require(bad_owner.returncode != 0, "admit accepted wrong owner")
            tampered = base / "tampered.abc"
            mut = bytearray(data)
            mut[-1] ^= 1
            tampered.write_bytes(bytes(mut))
            bad_bytes = subprocess.run([str(args.admit), str(tampered), "42", "app.main"],
                                       capture_output=True, timeout=8)
            require(bad_bytes.returncode != 0, "admit accepted tampered ABC")
    return key, perf_counter() - start, {
        "abc_bytes": len(data), "abc_sha256": sha256(data).hexdigest(),
        "aav_result": rec["aav_result"], "aav_steps": rec["aav_steps"],
        "admitted": admitted,
    }


def run_no_sleep_control(args, samples, manifest):
    start = perf_counter()
    base = args.out / "controls/no-sleep"
    no_sleep_src = samples["470"].source.replace(b"sleep(25); ", b"")
    ns_lo = no_sleep_src.index(b"size()", no_sleep_src.index(b"~{"))
    ns_case = Case(no_sleep_src, None, (71, 78), (ns_lo, ns_lo + 6), (0, 0), (0, 0))
    ns_proj = base / "project"
    ns_proj.mkdir(parents=True)
    (ns_proj / "main.at").write_bytes(no_sleep_src)
    for cmd in COMMANDS:
        rc, _pid, rec, report, stderr, _abc, artifacts = run_cli(
            args.cli, args.sdk, base, ns_proj, cmd, manifest)
        check_rejection(ns_case, cmd, manifest, rc, rec, report, stderr, artifacts)
    return "control-no-sleep", perf_counter() - start, None


def run_1363_neighbors(args, manifest):
    start = perf_counter()
    base = args.out / "controls"
    ref_corpus = (LANGUAGE / "06_functions/references-closures.case.ad").read_bytes()
    sync1363 = ref_corpus.split(b'id: "av.parity.1363.closure-borrow-sync"')[1].split(b"```auto\n")[1].split(b"```")[0]
    esc1363 = ref_corpus.split(b'id: "av.parity.1363.closure-borrow-escape-rejects"')[1].split(b"```auto\n")[1].split(b"```")[0]
    s1363_proj = base / "1363-sync/project"
    s1363_proj.mkdir(parents=True)
    (s1363_proj / "main.at").write_bytes(sync1363)
    rc, _pid, rec, rep, _, _, arts = run_cli(args.cli, args.sdk, base / "1363-sync", s1363_proj, "check", manifest)
    require(rc == 0 and rec["verdict"] == "clean" and not arts and rep.startswith("hir("), ("1363-sync check", rec))
    rc, _pid, rec, _, _, _, _ = run_cli(args.cli, args.sdk, base / "1363-sync", s1363_proj, "run", manifest)
    require(rc == 0 and rec["aav_result"] == "i32:6" and rec["aav_live_allocs"] == 0, ("1363-sync run", rec))

    e1363_proj = base / "1363-escape/project"
    e1363_proj.mkdir(parents=True)
    (e1363_proj / "main.at").write_bytes(esc1363)
    for cmd in ("run", "build"):
        rc, _pid, rec, rep, _, _, arts = run_cli(args.cli, args.sdk, base / "1363-escape", e1363_proj, cmd, manifest)
        diag = rec["diagnostics"][0]
        require(rc == 1 and not arts and diag["stage"] == "resolve"
                and diag["code"] == "source.closure-capture-unsupported", ("1363-escape", cmd, rec))
    return "control-1363", perf_counter() - start, None


def run_direct_str_neighbor(args, manifest):
    start = perf_counter()
    base = args.out / "controls/direct-str"
    direct_str = b'fn wait(text str) ~int { print(text); return 42 }\nfn main() int { return wait("x").wait }\n'
    ds_proj = base / "project"
    ds_proj.mkdir(parents=True)
    (ds_proj / "main.at").write_bytes(direct_str)
    for cmd in COMMANDS:
        rc, _pid, rec, rep, _, _, arts = run_cli(args.cli, args.sdk, base, ds_proj, cmd, manifest)
        diag = rec["diagnostics"][0]
        require(rc == 1 and not arts and diag["stage"] == "resolve"
                and diag["code"] == "source.closure-capture-unsupported", ("direct-str", cmd, rec))
    return "control-direct-str", perf_counter() - start, None


def run_restore_control(args, samples, manifest):
    start = perf_counter()
    base = args.out / "controls"
    restore_proj = base / "restore/project"
    restore_proj.mkdir(parents=True)
    shared_cache = base / "restore/cache"
    shared_cache.mkdir(parents=True)
    prior_sha = None
    prior_abc = None
    for idx, name in enumerate(RESTORE):
        case = samples[name]
        (restore_proj / "main.at").write_bytes(case.source)
        lane = base / f"restore/step-{idx}-{name}"
        rc, pid, rec, report, stderr, new_abc, artifacts = run_cli(
            args.cli, args.sdk, lane, restore_proj, "run", manifest, shared_cache)
        if name == "470":
            check_rejection(case, "run", manifest, rc, rec, report, stderr, artifacts)
            require(prior_abc.read_bytes() and sha256(prior_abc.read_bytes()).hexdigest() == prior_sha,
                    "470 modified prior good 460 ABC")
        else:
            require(rc == 0 and rec["aav_result"] == "i32:42" and rec["aav_live_allocs"] == 0
                    and len(new_abc) == 1, ("restore", idx, rec))
            abc_path = new_abc[0].resolve()
            check_run_path(abc_path, rec, pid)
            digest = sha256(abc_path.read_bytes()).hexdigest()
            require(digest == rec["abc_sha256"], "restore abc digest")
            if prior_sha is None:
                prior_sha, prior_abc = digest, abc_path
            else:
                require(digest == prior_sha, "restored 460 ABC drifted from initial 460")

    cold_proj = base / "cold-460/project"
    cold_proj.mkdir(parents=True)
    (cold_proj / "main.at").write_bytes(samples["460"].source)
    rc, pid, rec, _, _, new_abc, _ = run_cli(args.cli, args.sdk, base / "cold-460", cold_proj, "run", manifest)
    require(rc == 0 and rec["aav_result"] == "i32:42" and len(new_abc) == 1
            and sha256(new_abc[0].read_bytes()).hexdigest() == prior_sha, "restore vs cold 460 mismatch")

    if args.facts is not None:
        ctrl = subprocess.run([str(args.facts)], check=True, capture_output=True,
                              env={"SCHED_SOURCE": samples["460"].source.decode(), "SCHED_MODE": "controls"},
                              timeout=8)
        ctext = ctrl.stdout.decode()
        expected_ctrl = (
            "value:generated-auto-av\n"
            "REJECT -231 UNCHANGED RETRY\n"
            "REJECT -231 UNCHANGED RETRY\n"
            "REJECT -231 UNCHANGED RETRY\n"
            "REJECT -13 UNCHANGED RETRY\n"
        )
        require(not ctrl.stderr and ctext.strip() == expected_ctrl.strip(), ("suspension_controls", ctext, ctrl.stderr))

    return "control-restore", perf_counter() - start, {"restore_abc_sha256": prior_sha}


def round1_regression_specs():
    """Round-1 independent review regressions (F-01, F-02a/b/c/d, F-03a/b)."""
    return [
        # (name, source_bytes, expected_kind, expected_value_or_span_text)
        ("r1-f01-var-future",
         b'fn main() int {\n    var f = ~{ sleep(1); 10 }\n    let a = f.wait\n    f = ~{ sleep(1); 32 }\n    return a + f.wait\n}\n',
         "run", "i32:42"),
        ("r1-f01-var-s-two-sync",
         b'fn main() int {\n    var s Str = "abcdef"\n    let size = () => { return s.len() }\n    let a = size()\n    s = "xy"\n    let b = size()\n    let f = ~{ sleep(25); a + b + 34 }\n    return f.wait\n}\n',
         "run", "i32:42"),
        ("r1-f01-var-n-two-async",
         b'fn main() int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    var n = size()\n    let f1 = ~{ sleep(1); n }\n    n = 36\n    let f2 = ~{ sleep(1); n }\n    return f1.wait + f2.wait\n}\n',
         "no-verify-error", ("gen=1", "gen=2")),
        ("r1-f01-var-s-470",
         b'fn main() int {\n    var s Str = "abcdef"\n    let size = () => { return s.len() }\n    s = "xy"\n    let f = ~{ sleep(25); size() }\n    return f.wait\n}\n',
         "reject", b"size()"),
        ("r1-f02a-transitive",
         b'fn main() int {\n    let s Str = "abcdef"\n    let a = () => { return s.len() }\n    let b = () => { return a() }\n    let f = ~{ sleep(25); b() }\n    return f.wait\n}\n',
         "reject", b"b()"),
        ("r1-f02a-transitive-param",
         b'fn main() int {\n    let s Str = "abcdef"\n    let a = () => { return s.len() }\n    let b = (k int) => { return a() + k }\n    let f = ~{ sleep(25); b(1) }\n    return f.wait\n}\n',
         "reject", b"b(1)"),
        ("r1-f02b-var-alias",
         b'fn main() int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    var g = size\n    let f = ~{ sleep(25); g() }\n    return f.wait\n}\n',
         "reject", b"g()"),
        ("r1-f02b-var-reassign",
         b'fn main() int {\n    let s Str = "abcdef"\n    let other = () => { return 0 }\n    let size = () => { return s.len() }\n    var g = other\n    g = size\n    let f = ~{ sleep(25); g() }\n    return f.wait\n}\n',
         "reject", b"g()"),
        ("r1-f02c-clone",
         b'fn main() int {\n    let s = "abcdef".clone()\n    let size = () => { return s.len() }\n    let f = ~{ sleep(25); size() }\n    return f.wait\n}\n',
         "reject", b"size()"),
        ("r1-f02c-fn-ret",
         b'fn make() Str { return "abcdef".clone() }\nfn main() int {\n    let s = make()\n    let size = () => { return s.len() }\n    let f = ~{ sleep(25); size() }\n    return f.wait\n}\n',
         "reject", b"size()"),
        ("r1-f02c-view",
         b'fn main() int {\n    let s Str = "abcdef"\n    let v = s.view\n    let size = () => { return v.len() }\n    let f = ~{ sleep(25); size() }\n    return f.wait\n}\n',
         "reject", b"size()"),
        ("r1-f02c-box",
         b'type Box { s Str }\nfn main() int {\n    let b = Box { s: "abcdef".clone() }\n    let size = () => { return b.s.len() }\n    let f = ~{ sleep(25); size() }\n    return f.wait\n}\n',
         "reject", b"size()"),
        ("r1-f02c-list",
         b'fn main() int {\n    let xs = List<int>.new()\n    let size = () => { return xs.len() }\n    let f = ~{ sleep(25); size() }\n    return f.wait\n}\n',
         "reject", b"size()"),
        ("r1-f02d-inline",
         b'fn main() int {\n    let s Str = "abcdef"\n    let f = ~{ sleep(25); let g = () => { return s.len() }; g() }\n    return f.wait\n}\n',
         "reject", b"g()"),
        ("r1-f02-local-str-view",
         b'fn main() int {\n    let s Str = "abcdef"\n    let v str = s.view\n    let f = ~{ sleep(25); v.len() }\n    return f.wait\n}\n',
         "reject", b"v"),
        ("r1-f03a-unused-shadow",
         b'fn main() int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let f = ~{ sleep(25); let size = () => { return 42 }; size() }\n    return f.wait\n}\n',
         "run", "i32:42"),
        ("r1-f03b-inside-tilde-fn",
         b'fn work() ~int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let n = size()\n    sleep(25)\n    return n + 36\n}\nfn main() int { return work().wait }\n',
         "check", ("SYNC-CALL", "BORROW-END")),
        ("r1-f03b-after-sleep",
         b'fn work() ~int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    sleep(25)\n    return size()\n}\nfn main() int { return work().wait }\n',
         "reject", b"size()"),
        # Round-2 review regressions (F-04, F-05, F-06):
        ("r2-f04-if-else-rev",
         b'fn main() int {\n    let s Str = "abcdef"\n    let pure = () => { return 9 }\n    let size = () => { return s.len() }\n    var g = pure\n    let cond = true\n    if (cond) { g = size } else { g = pure }\n    let f = ~{ sleep(25); g() }\n    return f.wait\n}\n',
         "reject", b"g()"),
        ("r2-f04-init-size-if",
         b'fn main() int {\n    let s Str = "abcdef"\n    let pure = () => { return 9 }\n    let size = () => { return s.len() }\n    var g = size\n    let cond = false\n    if (cond) { g = pure }\n    let f = ~{ sleep(25); g() }\n    return f.wait\n}\n',
         "reject", b"g()"),
        ("r2-f05-470-generic-unused",
         b'fn id<T>(x T) T { return x }\nfn main() int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let f = ~{ sleep(25); size() }\n    return f.wait\n}\n',
         "reject-generic", b"size()"),
        ("r2-f05-460-generic-unused",
         b'fn id<T>(x T) T { return x }\nfn main() int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let n = size()\n    let f = ~{ sleep(25); n + 36 }\n    return f.wait\n}\n',
         "run", "i32:42"),
        ("r2-f05-470-legal-spec",
         b'spec Meter {\n    fn measure() int\n}\ntype Box as Meter {\n    x int\n    fn measure() int { return .x }\n}\nfn get_m<T has Meter>(v T) int { return v.measure() }\nfn main() int {\n    let b = Box { x: 1 }\n    let m = get_m(b)\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let f = ~{ sleep(25); size() + m }\n    return f.wait\n}\n',
         "reject-generic", b"size()"),
        ("r2-f05-470-bound-err",
         b'spec Meter {\n    fn measure() int\n}\ntype Plain {\n    x int\n}\nfn get_m<T has Meter>(v T) int { return v.measure() }\nfn main() int {\n    let p = Plain { x: 1 }\n    let m = get_m(p)\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let f = ~{ sleep(25); size() + m }\n    return f.wait\n}\n',
         "bound-err", b"get_m(p)"),
        ("r2-f06-method-str",
         b'type Maker {\n    x int\n    fn make() Str { return "abcdef".clone() }\n}\nfn main() int {\n    let m = Maker { x: 1 }\n    let s = m.make()\n    let size = () => { return s.len() }\n    let f = ~{ sleep(25); size() }\n    return f.wait\n}\n',
         "reject", b"size()"),
        ("r2-f06-ext-method-str",
         b'type Maker {\n    x int\n}\next Maker {\n    fn make() Str { return "abcdef".clone() }\n}\nfn main() int {\n    let m = Maker { x: 1 }\n    let s = m.make()\n    let size = () => { return s.len() }\n    let f = ~{ sleep(25); size() }\n    return f.wait\n}\n',
         "reject", b"size()"),
        ("r2-f06-method-scalar",
         b'type Maker {\n    x int\n    fn count() int { return 6 }\n}\nfn main() int {\n    let m = Maker { x: 1 }\n    let n = m.count()\n    let f = ~{ sleep(25); n + 36 }\n    return f.wait\n}\n',
         "check", ("CAPTURE", "SUSPENSION-STATUS resolved")),
        ("r2-f06-concat-lit",
         b'fn main() int {\n    let s = "abc" + "def"\n    let size = () => { return s.len() }\n    let f = ~{ sleep(25); size() }\n    return f.wait\n}\n',
         "reject", b"size()"),
        ("r2-f06-concat-vars",
         b'fn main() int {\n    let a Str = "abc"\n    let b Str = "def"\n    let s = a + b\n    let size = () => { return s.len() }\n    let f = ~{ sleep(25); size() }\n    return f.wait\n}\n',
         "reject", b"size()"),
        ("r2-f06-int-add",
         b'fn main() int {\n    let a = 3\n    let b = 3\n    let n = a + b\n    let f = ~{ sleep(25); n + 36 }\n    return f.wait\n}\n',
         "run", "i32:42"),
        # Round-3 review regressions (F-07 multi-hop var/let joins, F-08 alias+template deferral):
        ("r3-f07-a5-let-alias",
         b'fn main() int {\n    let s Str = "abcdef"\n    let pure = () => { return 9 }\n    let size = () => { return s.len() }\n    var g = pure\n    let cond = true\n    if (cond) { g = size } else { g = pure }\n    let h = g\n    let f = ~{ sleep(25); h() }\n    return f.wait\n}\n',
         "reject", b"h()"),
        ("r3-f07-a6-init-let",
         b'fn main() int {\n    let s Str = "abcdef"\n    let pure = () => { return 9 }\n    let size = () => { return s.len() }\n    var g = size\n    let cond = false\n    if (cond) { g = pure }\n    let h = g\n    let f = ~{ sleep(25); h() }\n    return f.wait\n}\n',
         "reject", b"h()"),
        ("r3-f07-a8-var-assign",
         b'fn main() int {\n    let s Str = "abcdef"\n    let pure = () => { return 9 }\n    let size = () => { return s.len() }\n    var g = pure\n    let cond = true\n    if (cond) { g = size } else { g = pure }\n    var h = pure\n    h = g\n    let f = ~{ sleep(25); h() }\n    return f.wait\n}\n',
         "reject", b"h()"),
        ("r3-f07-2hop-var-let",
         b'fn main() int {\n    let s Str = "abcdef"\n    let pure = () => { return 9 }\n    let size = () => { return s.len() }\n    var g = pure\n    let c1 = true\n    let c2 = true\n    if (c1) { g = size } else { g = pure }\n    var h = pure\n    if (c2) { h = g }\n    let k = h\n    let f = ~{ sleep(25); k() }\n    return f.wait\n}\n',
         "reject", b"k()"),
        ("r3-f07-a4-overwrite-let",
         b'fn main() int {\n    let s Str = "abcdef"\n    let pure = () => { return 9 }\n    let size = () => { return s.len() }\n    var g = size\n    g = pure\n    let h = g\n    let f = ~{ sleep(25); h() }\n    return f.wait\n}\n',
         "no-verify-error", ("CAPTURE", "SUSPENSION-STATUS resolved")),
        ("r3-f08-b8-alias-generic",
         b'fn id<T>(x T) T { return x }\nfn main() int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let g = size\n    let f = ~{ sleep(25); g() }\n    return f.wait\n}\n',
         "reject-generic", b"g()"),
        ("r3-f08-b8b-alias-bound-err",
         b'spec Meter {\n    fn measure() int\n}\ntype Plain {\n    x int\n}\nfn get_m<T has Meter>(v T) int { return v.measure() }\nfn main() int {\n    let p = Plain { x: 1 }\n    let m = get_m(p)\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let g = size\n    let f = ~{ sleep(25); g() + m }\n    return f.wait\n}\n',
         "bound-err", b"get_m(p)"),
        ("r3-f08-b10-if-else-generic",
         b'fn id<T>(x T) T { return x }\nfn main() int {\n    let s Str = "abcdef"\n    let pure = () => { return 9 }\n    let size = () => { return s.len() }\n    var g = pure\n    let cond = true\n    if (cond) { g = size } else { g = pure }\n    let f = ~{ sleep(25); g() }\n    return f.wait\n}\n',
         "reject-generic", b"g()"),
        ("r3-f08-b7-1363-generic",
         b'fn id<T>(x T) T { return x }\nfn apply(f fn()int) int { return f() }\nfn main() int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    return apply(size)\n}\n',
         "reject-1363", b"size"),
        # Round-4 review regressions (F-09 ~T / #[async] body closure deferral with templates):
        ("r4-f09-b17-tilde-tpl",
         b'fn id<T>(x T) T { return x }\nfn work() ~int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    sleep(25)\n    return size()\n}\nfn main() int { return work().wait }\n',
         "reject-generic", b"size()"),
        ("r4-f09-b18-attr-async-tpl",
         b'fn id<T>(x T) T { return x }\n#[async]\nfn work() int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    sleep(25)\n    return size()\n}\nfn main() int { return work().wait }\n',
         "reject-generic", b"size()"),
        ("r4-f09-c3-sync-then-sleep-tpl",
         b'fn id<T>(x T) T { return x }\nfn work() ~int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let a = size()\n    sleep(25)\n    return a + size()\n}\nfn main() int { return work().wait }\n',
         "reject-generic", b"size()"),
        ("r4-f09-c13-tilde-1534-spec",
         b'spec Meter {\n    fn measure() int\n}\ntype Box as Meter {\n    x int\n    fn measure() int { return .x }\n}\nfn get_m<T has Meter>(v T) int { return v.measure() }\nfn work() ~int {\n    let b = Box { x: 1 }\n    let m = get_m(b)\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    sleep(25)\n    return size() + m\n}\nfn main() int { return work().wait }\n',
         "reject-generic", b"size()"),
        ("r4-f09-b16-tilde-sync-ctrl",
         b'fn id<T>(x T) T { return x }\nfn work() ~int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let n = size()\n    sleep(25)\n    return n + 36\n}\nfn main() int { return work().wait }\n',
         "check", ("SYNC-CALL", "BORROW-END")),
        # Round-5 review regressions (F-10 parameterized ~T / #[async] sync hoisting + .wait crossing):
        ("r5-f10-borrow-tilde-param",
         b'fn work(n int) ~int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let k = size()\n    sleep(25)\n    return n + k\n}\nfn main() int { return work(36).wait }\n',
         "check", ("SYNC-CALL", "BORROW-END")),
        ("r5-f10-borrow-attr-async-param",
         b'#[async]\nfn work(n int) int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let k = size()\n    sleep(25)\n    return n + k\n}\nfn main() int { return work(36).wait }\n',
         "check", ("SYNC-CALL", "BORROW-END")),
        ("r5-f10-borrow-tilde-param-tpl",
         b'fn id<T>(x T) T { return x }\nfn work(n int) ~int {\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let k = size()\n    sleep(25)\n    return id(n) + k\n}\nfn main() int { return work(36).wait }\n',
         "check", ("SYNC-CALL", "BORROW-END")),
        ("r5-f10-sync-before-wait-param",
         b'fn work(n int) ~int {\n    let f = ~{ sleep(1); 1 }\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let k = size()\n    let a = f.wait\n    return k + a + n\n}\nfn main() int { return work(35).wait }\n',
         "check", ("SYNC-CALL", "BORROW-END")),
        ("r5-f10-mut-cl-tilde-param",
         b'fn work(n int) ~int {\n    var x = 5\n    let inc = () => { x = x + 1; return x }\n    let k = inc()\n    sleep(25)\n    return n + k\n}\nfn main() int { return work(36).wait }\n',
         "check", ("SUSPENSION-STATUS resolved",)),
        ("r5-f10-after-wait-tpl",
         b'fn id<T>(x T) T { return x }\nfn work() ~int {\n    let f = ~{ sleep(1); 1 }\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let a = f.wait\n    return size() + a\n}\nfn main() int { return work().wait }\n',
         "reject-generic", b"size()"),
        ("r5-f10-after-wait-param-tpl",
         b'fn id<T>(x T) T { return x }\nfn work(n int) ~int {\n    let f = ~{ sleep(1); 1 }\n    let s Str = "abcdef"\n    let size = () => { return s.len() }\n    let a = f.wait\n    return size() + a + id(n)\n}\nfn main() int { return work(35).wait }\n',
         "reject-generic", b"size()"),
    ]


def run_round1_case(args, name, src, kind, expected, manifest):
    start = perf_counter()
    case_dir = args.out / "round1" / name
    proj = case_dir / "project"
    proj.mkdir(parents=True)
    (proj / "main.at").write_bytes(src)
    if kind == "run":
        for cmd in ("check", "run"):
            rc, _pid, rec, _rep, stderr, _abcs, _arts = run_cli(
                args.cli, args.sdk, case_dir / cmd, proj, cmd, manifest)
            require(rc == 0 and rec["ok"] is True and not stderr, (name, cmd, rec, stderr))
            if cmd == "run":
                require(rec["aav_result"] == expected and rec["aav_live_allocs"] == 0,
                        (name, expected, rec))
        if args.facts is not None:
            p = subprocess.run([str(args.facts)], check=True, capture_output=True,
                               env={"SCHED_SOURCE": src.decode()}, timeout=8)
            out = p.stdout.decode()
            require(not p.stderr and "STATUS 0\n" in out and "SUSPENSION-STATUS resolved\n" in out,
                    (name, "facts", out, p.stderr))
            if name == "r1-f01-var-future":
                require(":1 task=" in out and ":2 task=" in out, (name, "two future gens", out))
            if name == "r1-f01-var-s-two-sync":
                require("gen=1" in out and "gen=2" in out, (name, "two s gens", out))
    elif kind == "check":
        rc, _pid, rec, _rep, stderr, _abcs, _arts = run_cli(
            args.cli, args.sdk, case_dir / "check", proj, "check", manifest)
        require(rc == 0 and rec["ok"] is True and not stderr, (name, "check", rec, stderr))
        if args.facts is not None:
            p = subprocess.run([str(args.facts)], check=True, capture_output=True,
                               env={"SCHED_SOURCE": src.decode()}, timeout=8)
            out = p.stdout.decode()
            require(not p.stderr and "STATUS 0\n" in out and "SUSPENSION-STATUS resolved\n" in out,
                    (name, "facts", out, p.stderr))
            for needle in expected:
                require(needle in out, (name, needle, out))
    elif kind == "no-verify-error":
        rc, _pid, rec, _rep, stderr, _abcs, _arts = run_cli(
            args.cli, args.sdk, case_dir / "check", proj, "check", manifest)
        require(not stderr, (name, stderr))
        for diag in rec.get("diagnostics", []):
            require(diag["code"] not in ("verify.resource-unknown", "verify.closure-borrow-escape"),
                    (name, "unexpected suspension error", diag))
        if args.facts is not None:
            p = subprocess.run([str(args.facts)], check=True, capture_output=True,
                               env={"SCHED_SOURCE": src.decode()}, timeout=8)
            out = p.stdout.decode()
            require(not p.stderr and "STATUS 0\n" in out and "SUSPENSION-STATUS resolved\n" in out,
                    (name, "facts", out, p.stderr))
            for needle in expected:
                require(needle in out, (name, needle, out))
    elif kind == "reject-generic":
        lo = src.rindex(expected)
        hi = lo + len(expected)
        want_span = f"0 {lo}..{hi}"
        for cmd in COMMANDS:
            rc, _pid, rec, _rep, stderr, _abcs, arts = run_cli(
                args.cli, args.sdk, case_dir / cmd, proj, cmd, manifest)
            require(rc == 1 and rec["ok"] is False and not arts and not stderr, (name, cmd, rec, arts))
            diag = rec["diagnostics"][0]
            loc = diag["location"]
            require(diag["stage"] == "verify" and diag["code"] == "verify.closure-borrow-escape"
                    and loc.startswith("module=0 span=")
                    and "cannot be captured by another closure" in diag["message"], (name, cmd, diag))
            s_lo, s_hi = map(int, loc.split("span=")[1].split(".."))
            require(s_lo > 0 and (s_hi - s_lo) == len(expected), (name, cmd, loc, expected))
        if args.facts is not None:
            p = subprocess.run([str(args.facts)], check=True, capture_output=True,
                               env={"SCHED_SOURCE": src.decode()}, timeout=8)
            out = p.stdout.decode()
            require(not p.stderr and "STATUS -233\n" in out and f"ERROR-SPAN {want_span}\n" in out
                    and "SUSPENSION-STATUS resolved" not in out and "BORROW-END" not in out,
                    (name, "facts", out, p.stderr))
    elif kind == "bound-err":
        lo = src.rindex(expected)
        hi = lo + len(expected)
        want_cli_loc = f"module=0 span={lo}..{hi}"
        for cmd in COMMANDS:
            rc, _pid, rec, _rep, stderr, _abcs, arts = run_cli(
                args.cli, args.sdk, case_dir / cmd, proj, cmd, manifest)
            require(rc == 1 and rec["ok"] is False and not arts and not stderr, (name, cmd, rec, arts))
            diag = rec["diagnostics"][0]
            require(diag["stage"] == "resolve" and diag["code"] == "source.instances-bound"
                    and diag["location"] == want_cli_loc, (name, cmd, want_cli_loc, diag))
    elif kind == "reject-1363":
        for cmd in ("run", "build"):
            rc, _pid, rec, _rep, stderr, _abcs, arts = run_cli(
                args.cli, args.sdk, case_dir / cmd, proj, cmd, manifest)
            require(rc == 1 and rec["ok"] is False and not arts and not stderr, (name, cmd, rec, arts))
            diag = rec["diagnostics"][0]
            require(diag["stage"] == "resolve" and diag["code"] == "source.closure-capture-unsupported",
                    (name, cmd, diag))
    else:
        lo = src.rindex(expected)
        hi = lo + len(expected)
        want_span = f"0 {lo}..{hi}"
        want_cli_loc = f"module=0 span={lo}..{hi}"
        for cmd in COMMANDS:
            rc, _pid, rec, _rep, stderr, _abcs, arts = run_cli(
                args.cli, args.sdk, case_dir / cmd, proj, cmd, manifest)
            require(rc == 1 and rec["ok"] is False and not arts and not stderr, (name, cmd, rec, arts))
            diag = rec["diagnostics"][0]
            require(diag["stage"] == "verify" and diag["code"] == "verify.closure-borrow-escape"
                    and diag["location"] == want_cli_loc and "cannot be captured by another closure" in diag["message"],
                    (name, cmd, want_cli_loc, diag))
        if args.facts is not None:
            p = subprocess.run([str(args.facts)], check=True, capture_output=True,
                               env={"SCHED_SOURCE": src.decode()}, timeout=8)
            out = p.stdout.decode()
            require(not p.stderr and "STATUS -233\n" in out and f"ERROR-SPAN {want_span}\n" in out
                    and "SUSPENSION-STATUS resolved" not in out and "BORROW-END" not in out,
                    (name, "facts", out, p.stderr))
    return name, perf_counter() - start, None


def run_candidate(args):
    start = perf_counter()
    require(all(x.is_absolute() for x in (args.cli, args.sdk, args.admit, args.out)), "absolute paths required")
    require(args.cli.is_file() and args.admit.is_file(), "prepared cli and admit binary required")
    if args.facts is not None:
        require(args.facts.is_absolute() and args.facts.is_file(), "prepared facts binary required")
    manifest = json.loads((args.sdk / "sdk-manifest.json").read_bytes())
    require(manifest["schema"] == "m8.aace-sdk/1"
            and manifest["frontend_mode"] == "generated-auto-av"
            and manifest["handwritten_syntax_files"] == manifest["race_crates_count"] == 0, manifest)
    identity = package.validate_sdk_dir(args.sdk)
    require(identity["valid"], identity)
    args.out.mkdir(parents=True, exist_ok=False)
    samples = cases()
    r1_specs = round1_regression_specs()
    workers = min(len(samples) + len(r1_specs) + 4, os.cpu_count() or 4)
    times = {}
    details = {}
    with ThreadPoolExecutor(max_workers=workers) as pool:
        futs = [pool.submit(run_candidate_case, args, key, case, manifest) for key, case in samples.items()]
        futs.append(pool.submit(run_no_sleep_control, args, samples, manifest))
        futs.append(pool.submit(run_1363_neighbors, args, manifest))
        futs.append(pool.submit(run_direct_str_neighbor, args, manifest))
        futs.append(pool.submit(run_restore_control, args, samples, manifest))
        for rname, rsrc, rkind, rexp in r1_specs:
            futs.append(pool.submit(run_round1_case, args, rname, rsrc, rkind, rexp, manifest))
        for fut in futs:
            name, elapsed, info = fut.result()
            times[name] = elapsed
            if info is not None:
                details[name] = info
    times["total"] = perf_counter() - start
    summary = {
        "sdk_digest": manifest["sdk_digest"],
        "cli_sha256": sha256(args.cli.read_bytes()).hexdigest(),
        "admit_sha256": sha256(args.admit.read_bytes()).hexdigest(),
        "facts_sha256": sha256(args.facts.read_bytes()).hexdigest() if args.facts else None,
        "times": times,
        "details": details,
    }
    (args.out / "summary.json").write_text(json.dumps(summary, indent=2))
    print(json.dumps(summary, indent=2))
    require(max(times.values()) <= 10.0, f"time budget exceeded: {times}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--cli", type=Path)
    parser.add_argument("--sdk", type=Path)
    parser.add_argument("--admit", type=Path)
    parser.add_argument("--facts", type=Path)
    parser.add_argument("--out", type=Path)
    parsed = parser.parse_args()
    if parsed.self_test:
        self_test()
    else:
        require(parsed.cli and parsed.sdk and parsed.admit and parsed.out,
                "provide --self-test or --cli --sdk --admit --out")
        run_candidate(parsed)
