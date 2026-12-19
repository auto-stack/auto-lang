"""Reconcile one Windows ace-syntax fixed-test-run/1 report, including on Spark."""

import hashlib
import json
import math
import re
from pathlib import PureWindowsPath


# The reviewed Windows nextest resource and timeout policy for this first group.
NEXTEST_SHA256 = "cb50ef4c34186076d80b555196e3b4d447f66c20075d2cf21e8a6a574cfc9705"


def test_set_sha256(selected):
    """D0 §8.2 hashes the sorted, unique binary::test strings, each with LF."""
    names = {f"{item['binary']}::{item['test']}" for item in selected}
    return hashlib.sha256("".join(name + "\n" for name in sorted(names)).encode()).hexdigest()


def expected_commands(root, archive, invocation):
    """Compare recorded argv as data only. Never execute a command from a report."""
    source = ["--archive-file", str(PureWindowsPath(archive))]
    options = ["--workspace-remap", str(PureWindowsPath(root)),
               "--config-file", invocation["config_file"], "--ignore-default-filter",
               "-E", invocation["expression"]]
    listing = ["cargo", "nextest", "list", *source, *options,
               "--run-ignored", "all", "--message-format", "json"]
    run = ["cargo", "nextest", "run", *source, "--archive-format", "tar-zst", *options,
           "--no-fail-fast", "--no-tests", "fail", "--message-format", "libtest-json-plus",
           "--message-format-version", "0.1"]
    return listing, run


def _require(condition, message):
    if not condition:
        raise ValueError(message)


def _duration(value):
    return type(value) in (float, int) and math.isfinite(value) and value >= 0


def _stage(stage, root, argv):
    meter = stage["meter"]
    _require(stage["cwd"] == str(root) and stage["argv"] == meter["argv"] == argv,
             "fixed workload command drift")
    _require(_duration(meter["wall_ms"]), "missing workload timing")
    return ("live_after_exit" not in meter
            and type(stage["exit"]) is int and type(meter["exit"]) is int
            and stage["exit"] == meter["exit"] == 0 and meter["error"] is None)


def _identity(report, request, invocation):
    groups = ["ace-syntax"]
    # checkout_state() hashes Git HEAD, empty tracked diff and the empty untracked list.
    state = hashlib.sha256((request["revision"] + "[]").encode()).hexdigest()
    _require(report["schema"] == "fixed-test-run/1"
             and request["groups"] == report["selected_groups"] == invocation["groups"] == groups
             and report["source_state"] == report["prepared_source_state"] == state
             and report["config_sha256"] == request["expected"]["config_sha256"]
             and report["debug_tools"] is False and report["discovery_complete"] is False
             and type(report["gate_passed"]) is bool, "wrong fixed run identity")
    # Typed equality matters for JSON booleans and integers.
    _require(json.dumps(report["invocations"], sort_keys=True) == json.dumps([invocation], sort_keys=True),
             "wrong invocation")
    [row] = report["results"]
    _require(row["groups"] == groups and row["prepared"] is True and row["tools"] == [],
             "wrong result group or toolset")
    root = PureWindowsPath(row["execution"]["cwd"])
    home = root / "target/test-groups/prepared" / state[:16]
    _require(root.is_absolute() and len(root.drive) == 2 and ".." not in root.parts
             and report["prepared_from"] == str(home / "prepared.json"), "wrong preparation")
    return row, root, home / "0/archive-0.tar.zst"


def _filtered(test):
    return (test == "tests::aavm2_t3::test_aavm2_t3_tower_milestone"
            or re.search(r"(^|::)(performance|linux)::", test) is not None)


def _counts(row, invocation):
    selected, excluded, events = row["selected"], row["excluded"], row["results"]
    _require(isinstance(selected, list) and isinstance(excluded, list) and isinstance(events, dict),
             "malformed fixed test inventory")
    expected = set()
    args = invocation["args"]
    packages = {args[i + 1] for i, arg in enumerate(args) if arg == "-p"}
    for item in selected:
        binary, test = item["binary"], item["test"]
        _require(set(item) == {"binary", "test", "ignored"} and item["ignored"] is False
                 and isinstance(binary, str) and binary.partition("::")[0] in packages
                 and isinstance(test, str) and test and not _filtered(test)
                 and not any(c in binary + test for c in "\r\n$"), "invalid selected test")
        # nextest adds the Rust crate name for library targets in libtest-json-plus.
        prefix = binary if "::" in binary else binary + "::" + binary.replace("-", "_")
        expected.add(prefix + "$" + test)
    _require(len(expected) == len(selected) and events.keys() <= expected, "duplicate or unknown test")
    native = row["native_unselected"]
    _require(isinstance(native, list) and len(set(native)) == len(native)
             and all(name.partition("::")[0] in packages and _filtered(name.partition("$")[2])
                     for name in native), "unapproved exclusion")
    totals = {"ok": 0, "failed": 0, "ignored": 0}
    for name, event in events.items():
        _require(event["type"] == "test" and event["name"] == name
                 and event["event"] in totals
                 and (event["event"] != "ok" or _duration(event["exec_time"])), "invalid terminal event")
        totals[event["event"]] += 1
    return dict(selected=len(selected), discovered=len(selected) + len(excluded), executed=len(events),
                passed=totals["ok"], failed=totals["failed"], skipped=totals["ignored"],
                not_run=len(expected - events.keys()), excluded=len(excluded))


def assess(report, request, invocation, rustc_sha256):
    """Return D0 counts and checks, preserving observations when a workload fails."""
    try:
        row, root, archive = _identity(report, request, invocation)
        env = report["timing_environment"]
        config = {"path": str(root / invocation["config_file"]), "sha256": NEXTEST_SHA256}
        _require(env["platform"] == "win32" and env["rustc"] == rustc_sha256
                 and env["prepared"] is True and env["debug_tools"] is False
                 and env["configs"] == [config] and env["expressions"] == [invocation["expression"]],
                 "wrong Windows tools or configuration")
        wall = report["wall_seconds"]
        elapsed = row["invocation_seconds"]
        _require(_duration(wall) and _duration(elapsed) and 0 < elapsed <= wall, "invalid run timing")
        listing, run = expected_commands(root, archive, invocation)
        listed = _stage(row["preparation"], root, listing)
        ran = _stage(row["execution"], root, run)
        counts = _counts(row, invocation)
        digest = test_set_sha256(row["selected"])
        expected = request["expected"]["per_group"]["ace-syntax"]
        validation, children = row["child_validation"], row["child_observations"]
        _require(row["outcome"] in ("PASS", "FAIL"), "invalid workload outcome")
        summary = dict(groups=row["groups"], outcome=row["outcome"], executed=counts["executed"],
                       test_set_sha256=digest)
        checks = dict(config_sha256=report["config_sha256"], gate_passed=report["gate_passed"],
                      invocations=[summary], wall_seconds=wall)
        passed = (
            report["gate_passed"] and "error" not in report and listed and ran
            and row["outcome"] == "PASS" and "error" not in row and row["errors"] == []
            and row["not_run"] == [] and not counts["excluded"] and type(row["executed"]) is int
            and row["executed"] == counts["passed"] == counts["selected"] == expected["expected_test_count"]
            and counts["passed"] >= expected["min_executed"] > 0
            and digest == expected["expected_test_set_sha256"]
            and row["bound_inputs"] == [dict(item, recipe="language") for item in row["selected"]]
            and validation["valid"] is True and validation["errors"] == []
            and all(type(validation[k]) is int and validation[k] == 0
                    for k in ("required_bound_invocations", "required_legacy_children"))
            and type(children["incomplete"]) is int and children["incomplete"] == 0
            and children["invocations"] == []
        )
        return counts, checks, passed
    except (KeyError, TypeError, AttributeError, OverflowError) as exc:
        raise ValueError("malformed fixed-test-run report") from exc
