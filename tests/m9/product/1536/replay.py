"""PLAN-1536 suspension fixtures and oracles. --self-test never invokes a candidate."""
import argparse
from dataclasses import dataclass
from hashlib import sha256
import json
import re
import subprocess
from pathlib import Path
from time import perf_counter

LANGUAGE = Path(__file__).resolve().parents[4] / "crates/auto-lang/test/cases/language"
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


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", required=True, action="store_true")
    parser.parse_args()
    self_test()
