#!/usr/bin/env python3
"""D6 one-shot Windows handoff. Only 'run' may execute a fixed test group."""
from __future__ import annotations

import argparse
import contextlib
import hashlib
import io
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile

from m35_windows_evidence import NEXTEST_SHA256, assess

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts/test-governance"))
from case_artifacts import check_output_path

ARTIFACTS = Path("D:/autostack/plan-artifacts")
GROUP = "ace-syntax"
TARGET = "x86_64-pc-windows-msvc"
CONFIG = "d7fd81e698a39e6c57a9ea58075ad8491e08a13eff0851ec574ea204a0390d10"
DRIVER = "scripts/fixed-tests.py"
PACKAGES = ("runtime", "grammar", "core", "artifacts")
FILES = {".cargo/config.toml", ".config/nextest-full.toml", ".gitattributes", "Cargo.lock",
         DRIVER, "scripts/test-governance/toolchains.json", "scripts/test-groups.toml"}
EXCLUSIONS = ["performance::", "linux::", "tests::aavm2_t3::test_aavm2_t3_tower_milestone"]
# Freeze the complete D1 selection independently of the sender and local environment.
INVOCATION = {
    "name": GROUP, "title": "ACE包 ace", "runner": "nextest", "workspace": ".",
    "args": [v for pkg in PACKAGES for v in ("-p", "ace-syntax-" + pkg)]
            + ["--lib", "--tests", "--config-file", ".config/nextest-full.toml"],
    "expression": "((((all()) and not test(/(^|::)performance::/))) and not test(/(^|::)linux::/))"
                  " and not test(=tests::aavm2_t3::test_aavm2_t3_tower_milestone)",
    "tools": [], "domain": "ace", "all": False, "groups": [GROUP],
    "expressions": ["(all()) and not test(/(^|::)performance::/)"],
    "config_file": ".config/nextest-full.toml",
}
BOUND = ("plan_id", "repo", "revision", "inputs_sha256", "target", "groups")
HISTORY = ("request_id", "attempt", "status", "exit_code", "reason")
DATA_ERRORS = (ValueError, TypeError, KeyError, IndexError, AttributeError, RecursionError)
ERRORS = DATA_ERRORS + (OSError, subprocess.SubprocessError)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def canonical(value):
    return (json.dumps(value, sort_keys=True, ensure_ascii=False, allow_nan=False, indent=2)
            + "\n").encode()


def parse(raw):
    def unique(pairs):
        obj = dict(pairs)
        require(len(obj) == len(pairs), "duplicate JSON key")
        return obj

    obj = json.loads(raw.decode("utf-8"), object_pairs_hook=unique)
    require(type(obj) is dict, "JSON object required")
    canonical(obj)  # reject NaN, infinity and invalid Unicode anywhere
    return obj


def read(path, digest=None):
    raw = check_output_path(path).read_bytes()
    require(digest is None or sha(raw) == digest, "independent SHA-256 mismatch: " + path.name)
    return parse(raw)


def publish(path, value):
    check_output_path(path)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as f:
        f.write(canonical(value))
        f.flush()
        os.fsync(f.fileno())
    os.replace(f.name, path)


def program(name):
    path = shutil.which(name)
    require(path and Path(path).is_absolute() and not Path(path).resolve().is_relative_to(ROOT),
            "expected installed " + name)
    return path


def git(*args, data=None):
    return subprocess.check_output([program("git"), *args], cwd=ROOT, input=data, timeout=30)


def manifest(revision):
    """Read the D0 blob list in one batch, requiring identical actual input bytes."""
    dirs = ["crates/syntax-" + pkg for pkg in PACKAGES]
    names = git("ls-tree", "-rz", "--name-only", revision, "--", *FILES, *dirs)
    paths = sorted(names.decode().rstrip("\0").split("\0"))
    require(FILES.issubset(paths) and all(d + "/Cargo.toml" in paths for d in dirs),
            "incomplete D0 input set")
    require(all("\n" not in p and "\r" not in p for p in paths), "invalid tracked name")
    batch = "".join(f"{revision}:{p}\n" for p in paths).encode()
    stream = io.BytesIO(git("cat-file", "--batch", data=batch))
    files = []
    for rel in paths:
        _, kind, size = stream.readline().split()
        blob = stream.read(int(size))
        path = check_output_path(ROOT / rel)
        require(kind == b"blob" and stream.read(1) == b"\n" and path.read_bytes() == blob,
                "working bytes differ from Git: " + rel)
        files.append({"path": rel, "size": len(blob), "sha256": sha(blob)})
    return {"schema": "m35-input-manifest/1", "repo": "auto-lang", "revision": revision,
            "hash_source": "git-blob-raw-bytes", "file_count": len(files), "files": files,
            "eol_policy": "git-cat-file-blob-no-normalization; .gitattributes pinned in files[]"}


def driver(*args):
    return [sys.executable, "-B", "-X", "utf8", str(ROOT / DRIVER), GROUP, *args]


def check_tree(args):
    require(git("rev-parse", "HEAD").strip().decode() == args.revision, "wrong HEAD")
    require(not git("status", "--porcelain", "--untracked-files=all"), "dirty checkout")
    inputs = manifest(args.revision)
    require(sha(canonical(inputs)) == args.inputs_sha256, "unapproved D0 inputs or lock")
    require(sha((ROOT / INVOCATION["config_file"]).read_bytes()) == NEXTEST_SHA256,
            "unapproved nextest configuration")
    selected = parse(subprocess.check_output(driver("--select-only"), cwd=ROOT, timeout=30))
    expected = {"schema": "fixed-test-run/1", "selected_groups": [GROUP], "config_sha256": CONFIG,
                "invocations": [INVOCATION], "results": [], "gate_passed": False}
    require(canonical(selected) == canonical(expected), "unapproved fixed selection")
    return inputs


def validate(args):
    require(re.fullmatch(r"PLAN-[1-9][0-9]{0,8}", args.plan)
            and re.fullmatch("[0-9a-f]{40}", args.revision) and args.group == GROUP
            and re.fullmatch("[0-9a-f]{64}", args.rustc_sha256), "invalid local approval")
    req = read(args.request, args.sha256)
    require(set(req) == set(BOUND) | {"schema", "request_id", "reason", "expected", "attempt",
                                     "retry_of"}, "unexpected request fields")
    require(req["schema"] == "m35-win-request/1" and req["repo"] == "auto-lang"
            and req["plan_id"] == args.plan and req["revision"] == args.revision
            and req["inputs_sha256"] == args.inputs_sha256 and req["target"] == TARGET
            and req["groups"] == [GROUP], "request outside local approval")
    id_pattern = args.plan[5:] + r"-[A-Za-z0-9_-]{1,64}"
    require(re.fullmatch(id_pattern, req["request_id"]), "invalid request ID")
    require(re.fullmatch(r"[\w .,，。()（）+-]{1,240}", req["reason"]) and req["reason"].strip(),
            "expected short plain-text reason")
    n, prev = req["attempt"], req["retry_of"]
    require(type(n) is int and ((n == 1 and prev is None and args.previous_sha256 is None)
            or (n > 1 and re.fullmatch(id_pattern, prev) and args.previous_sha256
                and re.fullmatch("[0-9a-f]{64}", args.previous_sha256)
                and prev.lower() != req["request_id"].lower())), "invalid attempt")
    group = req["expected"]["per_group"][GROUP]
    count, digest = group["expected_test_count"], group["expected_test_set_sha256"]
    require(type(count) is int and count > 0 and re.fullmatch("[0-9a-f]{64}", digest),
            "missing independent test set")
    oracle = {k: INVOCATION[k] for k in ("runner", "domain", "workspace", "config_file",
                                         "expression", "tools")}
    oracle.update(min_executed=1, expected_test_count=count, expected_test_set_sha256=digest,
                  allow_zero_executed=False, allowed_exclusions=EXCLUSIONS, require_gate_passed=True)
    expected = {"config_sha256": CONFIG, "per_group": {GROUP: oracle}}
    require(canonical(req["expected"]) == canonical(expected), "unapproved group contract")
    check_tree(args)
    return req


def history(args, req, base):
    if req["retry_of"] is None:
        return []
    previous = read(base / req["retry_of"] / "result.json", args.previous_sha256)
    require(previous["schema"] == "m35-win-result/1"
            and all(previous[k] == req[k] for k in BOUND)
            and previous["request_id"] == req["retry_of"], "previous attempt identity mismatch")
    chain = previous.get("previous_attempts", []) + [{k: previous[k] for k in HISTORY}]
    require(len(chain) == req["attempt"] - 1
            and previous["retry_of"] == (chain[-2]["request_id"] if len(chain) > 1 else None),
            "incomplete retry history")
    seen = {req["request_id"].lower()}
    for i, row in enumerate(chain, 1):
        rid = row["request_id"]
        require(set(row) == set(HISTORY) and type(row["attempt"]) is int and row["attempt"] == i
                and re.fullmatch(args.plan[5:] + r"-[A-Za-z0-9_-]{1,64}", rid)
                and rid.lower() not in seen and row["status"] in ("BLOCKED", "FAIL", "NOT_RUN")
                and ((type(row["exit_code"]) is int and row["status"] != "NOT_RUN")
                     or (row["exit_code"] is None and row["status"] != "FAIL"))
                and re.fullmatch(r"[A-Za-z0-9 _.-]{1,120}", row["reason"]), "invalid retry chain")
        seen.add(rid.lower())
    return chain


def windows_host(args):
    require(sys.platform == "win32" and platform.machine().lower() in ("amd64", "x86_64")
            and sys.maxsize > 2**32, "run requires native Windows x64")
    require((ROOT / ".git").is_file() and Path.cwd() == ROOT, "use a dedicated Git worktree")
    rustc = subprocess.check_output([program("rustc"), "-vV"], cwd=ROOT, timeout=15, text=True)
    require("host: " + TARGET in rustc.splitlines() and sha(rustc.encode()) == args.rustc_sha256,
            "unapproved Windows MSVC toolchain")
    return host(args, sha(os.environ["COMPUTERNAME"].encode()))


def host(args, machine_digest):
    require(re.fullmatch("[0-9a-f]{64}", machine_digest), "missing execution identity")
    return dict(os="Windows", arch="x86_64", rustc_host=TARGET, rustc_sha256=args.rustc_sha256,
                machine_sha256=machine_digest)


def check_prepared(args):
    # Only the local owner's canonical preparation. Never accept a manifest path or argv.
    state = sha((args.revision + "[]").encode())
    home = ROOT / "target/test-groups/prepared" / state[:16]
    manifest_path = home / "prepared.json"
    prepared = read(manifest_path, args.prepared_sha256)
    [entry] = prepared["invocations"]
    archive = check_output_path(home / "0/archive-0.tar.zst")
    require(archive.is_file() and prepared["schema"] == "fixed-test-prepared/1"
            and prepared["config_sha256"] == CONFIG and prepared["source_state"] == state
            and prepared["toolchain"] == args.rustc_sha256 and prepared["debug_tools"] is False
            and prepared["host"] == dict(system="Windows", machine=platform.machine(), rustc_host=TARGET)
            and entry["index"] == 0 and entry["tool_env"] == {} and entry["receipts"] == []
            and all(entry[k] == INVOCATION[k] for k in
                    ("runner", "groups", "tools", "expression", "expressions", "workspace",
                     "domain", "config_file"))
            and entry["archive"]["path"] == str(archive)
            and entry["archive"]["argv"] == ["cargo", "nextest", "archive", *INVOCATION["args"],
                                              "--archive-file", str(archive)],
            "wrong local preparation")
    # fixed-tests searches for the newest matching preparation. Refuse ambiguous inputs.
    for other in home.parent.glob("*/prepared.json"):
        if other != manifest_path:
            require(read(other)["source_state"] != state, "ambiguous preparations")
    with archive.open("rb") as f:
        require(hashlib.file_digest(f, "sha256").hexdigest() == entry["archive"]["sha256"],
                "archive drift")


@contextlib.contextmanager
def idle_window():
    """Serialize D6 starts as well as respecting the original driver's per-tree lease."""
    import ctypes
    from ctypes import wintypes
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.CreateMutexW.restype = wintypes.HANDLE
    kernel.CloseHandle.argtypes = (wintypes.HANDLE,)
    handle = kernel.CreateMutexW(None, False, r"Global\AutoLangWindowsRegression")
    require(handle, "cannot establish Windows execution lease")
    try:
        require(ctypes.get_last_error() != 183, "another D6 session is active")
        probe = r"""
        $ErrorActionPreference = 'Stop'
        $jobs = Get-CimInstance Win32_Process | Where-Object {
            $_.Name -match '^(cargo(-nextest)?|rustc|rust-lld|link|cl|nextest|av-worker|ac-worker|auto-case|test-case-pilot|full-regression-driver)\.exe$' -or
            ($_.Name -match '^python(3)?\.exe$' -and $_.CommandLine -match 'fixed-tests\.py| -m (unittest|pytest)')
        }
        if ($jobs) { exit 3 }
        """
        subprocess.run([program("pwsh"), "-NoProfile", "-NonInteractive", "-Command", probe],
                       cwd=ROOT, check=True, timeout=20)
        require(not (ROOT / "target/test-groups/active").exists(), "check fixed-test lease")
        yield
    finally:
        kernel.CloseHandle(handle)


def receipt(req, args, identity, chain, folder, code, blocked=None):
    result = {k: req[k] for k in (*BOUND, "request_id", "attempt", "retry_of")}
    if chain:
        result["previous_attempts"] = chain
    counts = dict.fromkeys(("selected", "discovered", "executed", "passed", "failed",
                            "skipped", "not_run", "excluded"), 0)
    checks = dict(config_sha256=CONFIG, gate_passed=False, invocations=[])
    digest = None
    status, reason = "BLOCKED", blocked or "missing or invalid fixed report"
    if code is not None:
        try:
            raw = check_output_path(folder / "fixed/results.json").read_bytes()
            digest = sha(raw)
            report = parse(raw)
            machine = report["timing_environment"]["machine"]
            require(machine and host(args, sha(machine.encode())) == identity, "wrong machine")
            counts, checks, passed = assess(report, req, INVOCATION, args.rustc_sha256)
            if not blocked:
                status = "PASS" if passed and code == 0 else "FAIL"
                reason = "verified fixed group" if status == "PASS" else "fixed checks failed"
        except ERRORS:
            pass  # Preserve the original report and real exit. No trustworthy counts.
    elif not blocked:
        status, reason = "NOT_RUN", "window not approved"
    result.update(schema="m35-win-result/1", host=identity, request_sha256=args.sha256,
                  status=status, exit_code=code, reason=reason, counts={GROUP: counts},
                  checks=checks, evidence_sha256=digest)
    return result


def verify(args, req, folder, digest, chain, local_host=None):
    result = read(folder / "result.json", digest)
    require(result["request_sha256"] == args.sha256, "conflicting request ID")
    code = result["exit_code"]
    identity = result["host"]
    require((code is None or type(code) is int)
            and identity == host(args, identity["machine_sha256"])
            and (local_host is None or local_host == identity), "wrong execution identity")
    blocked = None
    if result["status"] == "BLOCKED":
        reason = "busy or preparation unavailable" if code is None else "post-run identity or cleanup"
        if result["reason"] == reason:
            blocked = reason
    reconstructed = receipt(req, args, identity, chain, folder, code, blocked)
    require(canonical(result) == canonical(reconstructed), "receipt disagrees with original evidence")
    return result


def run(args, req):
    identity = windows_host(args)
    base = ARTIFACTS / ("plan-" + args.plan[5:]) / "auto-lang"
    folder = base / req["request_id"]
    require(args.out.is_absolute() and ".." not in args.out.parts and args.out == folder
            and check_output_path(folder) == folder and base.is_dir(), "use plan root/request_id")
    chain = history(args, req, base)
    claim = dict(request_sha256=args.sha256, revision=args.revision, prepared_sha256=args.prepared_sha256)
    try:
        folder.mkdir()
    except FileExistsError:
        # Incomplete or conflicting sessions are never reclaimed by run.
        original = read(folder / "claim.json")
        require(all(original[k] == v for k, v in claim.items()), "conflicting request or preparation")
        digest = check_output_path(folder / "result.sha256").read_text(encoding="ascii").strip()
        return verify(args, req, folder, digest, chain, identity)
    publish(folder / "claim.json", dict(claim, pid=os.getpid()))
    code = blocked = None
    if args.idle:
        try:
            with idle_window():
                check_prepared(args)
                check_tree(args)
                require(windows_host(args) == identity, "host changed before launch")
                # The original driver owns Job accounting, timeouts and child cleanup.
                code = subprocess.run(driver("--out", str(folder / "fixed")), cwd=ROOT).returncode
                check_tree(args)
                check_prepared(args)
                require(windows_host(args) == identity, "host changed after execution")
                require(not (ROOT / "target/test-groups/active").exists(), "lease cleanup failed")
        except ERRORS as exc:
            print(f"blocked: {exc}", file=sys.stderr)
            blocked = "busy or preparation unavailable" if code is None else "post-run identity or cleanup"
    result = receipt(req, args, identity, chain, folder, code, blocked)
    digest = sha(canonical(result))
    with (folder / "result.sha256").open("x", encoding="ascii") as f:
        f.write(digest + "\n")
    publish(folder / "result.json", result)
    return result


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    sub = parser.add_subparsers(dest="action", required=True)
    for action in ("validate", "run", "verify-result"):
        cmd = sub.add_parser(action, allow_abbrev=False)
        cmd.add_argument("--request", required=True, type=Path)
        for name in ("sha256", "plan", "revision", "inputs-sha256", "group", "rustc-sha256"):
            cmd.add_argument("--" + name, required=True)
        cmd.add_argument("--previous-sha256", help="independent digest of previous result on a retry")
        if action == "run":
            cmd.add_argument("--out", required=True, type=Path)
            cmd.add_argument("--prepared-sha256", required=True)
            cmd.add_argument("--idle", action="store_true", help="owner approved this idle window")
        if action == "verify-result":
            cmd.add_argument("--result", required=True, type=Path)
            cmd.add_argument("--result-sha256", required=True)
    args = parser.parse_args(argv)
    try:
        req = validate(args)
        if args.action == "validate":
            print("Validated request", req["request_id"], "(selection only)")
            return 0
        if args.action == "run":
            result = run(args, req)
        else:
            require(args.result.name == "result.json", "expected result.json")
            result = verify(args, req, args.result.parent, args.result_sha256,
                            history(args, req, args.result.parent.parent))
        print(result["status"], result["request_id"], sha(canonical(result)), result["counts"])
        return 0 if result["status"] == "PASS" else 1
    except ERRORS as exc:
        print(f"REJECTED: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
