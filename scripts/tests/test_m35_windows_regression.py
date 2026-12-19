"""Offline controls for the D6 CLI. Never build, acquire a real lease or spawn a test."""
import contextlib
import copy
import io
from pathlib import Path, PureWindowsPath
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import m35_windows_regression as win
from m35_windows_evidence import expected_commands, test_set_sha256

check_tree = win.check_tree
REV = "1" * 40
INPUTS = "2" * 64
RUSTC = "3" * 64
BINARY = "ace-syntax-grammar::overlay"
TEST = "round_trip"
KEY = BINARY + "$" + TEST


def request():
    expected = {k: win.INVOCATION[k] for k in ("runner", "domain", "workspace", "config_file",
                                               "expression", "tools")}
    expected.update(allowed_exclusions=win.EXCLUSIONS[:], require_gate_passed=True, min_executed=1,
                    allow_zero_executed=False, expected_test_count=1,
                    expected_test_set_sha256=win.sha(f"{BINARY}::{TEST}\n".encode()))
    return dict(schema="m35-win-request/1", request_id="1396-r01", plan_id="PLAN-1396",
                repo="auto-lang", revision=REV, inputs_sha256=INPUTS, groups=[win.GROUP],
                expected=dict(config_sha256=win.CONFIG, per_group={win.GROUP: expected}),
                target=win.TARGET, reason="D6 control", attempt=1, retry_of=None)


def report():
    root = PureWindowsPath(r"D:\tree")
    state = win.sha((REV + "[]").encode())
    home = root / "target/test-groups/prepared" / state[:16]
    config = dict(path=str(root / win.INVOCATION["config_file"]), sha256=win.NEXTEST_SHA256)
    env = dict(platform="win32", rustc=RUSTC, machine="CONTROL", prepared=True,
               debug_tools=False, configs=[config], expressions=[win.INVOCATION["expression"]])
    listing, run = expected_commands(root, home / "0/archive-0.tar.zst", win.INVOCATION)

    def stage(argv):
        return dict(cwd=str(root), argv=argv, exit=0, meter=dict(argv=argv, exit=0, error=None, wall_ms=1))

    item = dict(binary=BINARY, test=TEST, ignored=False)
    row = dict(outcome="PASS", executed=1, groups=[win.GROUP], selected=[item], excluded=[],
               errors=[], prepared=True, tools=[], invocation_seconds=0.2, native_unselected=[],
               preparation=stage(listing), execution=stage(run), not_run=[],
               bound_inputs=[dict(item, recipe="language")],
               child_validation=dict(valid=True, errors=[], required_bound_invocations=0,
                                     required_legacy_children=0),
               child_observations=dict(incomplete=0, invocations=[]),
               results={KEY: dict(type="test", event="ok", exec_time=0.001, name=KEY)})
    return dict(schema="fixed-test-run/1", selected_groups=[win.GROUP], config_sha256=win.CONFIG,
                source_state=state, prepared_source_state=state, debug_tools=False,
                prepared_from=str(home / "prepared.json"), invocations=[copy.deepcopy(win.INVOCATION)],
                gate_passed=True, discovery_complete=False, timing_environment=env,
                wall_seconds=0.3, results=[row])


class Handoff(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.base = self.root / "plan-1396/auto-lang"
        self.base.mkdir(parents=True)
        self.file = self.root / "request.json"
        self.req = request()
        self.raw = report()
        self.code = 0
        self.previous = []
        self.launches = []
        self.output = io.StringIO()
        self.enterContext(contextlib.redirect_stdout(self.output))
        self.enterContext(contextlib.redirect_stderr(self.output))
        self.enterContext(patch.object(win, "ARTIFACTS", self.root))
        self.tree = self.enterContext(patch.object(win, "check_tree"))
        self.enterContext(patch.object(win, "windows_host", side_effect=lambda a: win.host(a, win.sha(b"CONTROL"))))
        self.ready = self.enterContext(patch.object(win, "check_prepared"))
        self.window = self.enterContext(patch.object(win, "idle_window", side_effect=contextlib.nullcontext))
        self.invoke = self.enterContext(patch.object(win.subprocess, "run", side_effect=self.driver))

    @property
    def folder(self):
        return self.base / self.req["request_id"]

    def driver(self, argv, cwd):
        self.assertEqual(cwd, win.ROOT)
        self.assertEqual(argv, win.driver("--out", str(self.folder / "fixed")))
        self.launches.append(argv)
        if self.raw is not None:
            (self.folder / "fixed").mkdir()
            win.publish(self.folder / "fixed/results.json", self.raw)
        return subprocess.CompletedProcess(argv, self.code)

    def common(self, raw=None):
        raw = win.canonical(self.req) if raw is None else raw
        self.file.write_bytes(raw)
        return ["--request", str(self.file), "--sha256", win.sha(raw), "--revision", REV,
                "--plan", "PLAN-1396", "--inputs-sha256", INPUTS, "--group", "ace-syntax",
                "--rustc-sha256", RUSTC, *self.previous]

    def execute(self, *, idle=True, out=None):
        return win.main(["run", *self.common(), "--out", str(out or self.folder),
                         "--prepared-sha256", "4" * 64, *(["--idle"] if idle else [])])

    def result(self):
        return win.read(self.folder / "result.json")

    def verify(self, digest=None):
        path = self.folder / "result.json"
        return win.main(["verify-result", *self.common(), "--result", str(path),
                         "--result-sha256", digest or win.sha(path.read_bytes())])

    def test_request_and_independent_approval(self):
        self.assertEqual(win.main(["validate", *self.common()]), 0)
        for flag, value in [("--sha256", "0" * 64), ("--inputs-sha256", "0" * 64),
                            ("--plan", "PLAN-1"), ("--revision", "0" * 40), ("--group", "ace")]:
            args = self.common()
            args[args.index(flag) + 1] = value
            self.assertEqual(win.main(["validate", *args]), 2, flag)
        with self.assertRaises(SystemExit):
            win.main(["run", "--request", str(self.file)])
        self.assertFalse(self.invoke.called)

    def test_closed_schema(self):
        for key, value in (("groups", []), ("groups", ["ace-syntax"] * 2), ("repo", "auto-ui"),
                           ("target", "aarch64-unknown-linux-gnu"), ("attempt", True),
                           ("schema", "m35-win-request/2"), ("argv", []), ("command", "cargo"),
                           ("reason", "x && cmd"), ("env", {}), ("request_id", "../escape"),
                           ("request_id", "1396-x/../y"), ("request_id", r"C:\outside")):
            self.req = dict(request(), **{key: value})
            self.assertEqual(self.execute(), 2, key)
        for group in ("all", "ace", "ace-linux", "ace-spark-av", "ace-perf", "--ignored",
                      "--test-name", "--run-prepared"):
            self.req = dict(request(), groups=[group])
            self.assertEqual(self.execute(), 2, group)
        for key, value in (("require_gate_passed", 1), ("min_executed", True), ("tools", ["av"]),
                           ("expression", "all()"), ("expected_test_count", 0), ("shell", "x")):
            self.req = request()
            self.req["expected"]["per_group"][win.GROUP][key] = value
            self.assertEqual(self.execute(), 2, key)
        duplicate = win.canonical(request()).replace(b'"runner":', b'"runner":"invalid","runner":')
        self.assertEqual(win.main(["validate", *self.common(duplicate)]), 2)
        self.assertEqual(list(self.base.iterdir()), [])
        self.assertFalse(self.invoke.called)

    def test_inputs_and_selection_drift(self):
        real = check_tree
        with patch.object(win, "git", side_effect=[REV.encode(), b""]), \
                patch.object(win, "manifest", return_value={"changed": "Cargo.lock"}):
            with self.assertRaisesRegex(ValueError, "inputs or lock"):
                real(type("Approval", (), dict(revision=REV, inputs_sha256=INPUTS)))
        with patch.object(win, "git", side_effect=[REV.encode(), b""]), \
                patch.object(win, "manifest", return_value={}), \
                patch.object(win.subprocess, "check_output", return_value=b'{"invocations":[]}'):
            with self.assertRaisesRegex(ValueError, "selection"):
                real(type("Approval", (), dict(revision=REV, inputs_sha256=win.sha(win.canonical({})))))

    def test_output_confinement(self):
        for path in (self.root / "outside", self.base / "x/../1396-r01", self.base / "other"):
            self.assertEqual(self.execute(out=path), 2)
        with patch("case_artifacts._reparse", side_effect=lambda p: p == self.base):
            self.assertEqual(self.execute(), 2)
        self.assertFalse((self.root / "outside").exists())
        self.assertFalse(self.invoke.called)
        self.assertFalse(self.folder.exists())

    def test_round_trip_and_read_only_replay(self):
        self.assertEqual(self.execute(), 0, self.output.getvalue())
        self.assertEqual(self.result()["counts"]["ace-syntax"]["passed"], 1)
        self.assertEqual(self.verify(), 0)
        self.assertEqual(self.execute(), 0)
        self.req["reason"] = "different approved content"
        self.assertEqual(self.execute(), 2)
        self.assertEqual(len(self.launches), 1)

    def test_recompute_from_raw_report(self):
        self.assertEqual(self.execute(), 0)
        self.assertEqual(self.verify("0" * 64), 2)
        original = self.result()
        for key, value in (("request_id", "1396-r02"), ("exit_code", False), ("counts", {}),
                           ("host", {}), ("revision", "8" * 40), ("unexpected", "x")):
            win.publish(self.folder / "result.json", dict(original, **{key: value}))
            self.assertEqual(self.verify(), 2)
        self.raw["results"][0]["child_validation"]["valid"] = False
        win.publish(self.folder / "fixed/results.json", self.raw)
        changed = dict(original, evidence_sha256=win.sha(win.canonical(self.raw)))
        win.publish(self.folder / "result.json", changed)
        self.assertEqual(self.verify(), 2)
        (self.folder / "fixed/results.json").unlink()
        self.assertEqual(self.verify(), 2)

    def test_false_success_controls(self):
        for i, change in enumerate((
                lambda r: r.update(gate_passed=False),
                lambda r: r.update(results=[]),
                lambda r: r.update(source_state="stale"),
                lambda r: r["invocations"][0]["args"].append("--ignored"),
                lambda r: r["results"][0].update(executed=True),
                lambda r: r["results"][0].update(native_unselected=["other"]),
                lambda r: r["results"][0].update(bound_inputs=[]),
                lambda r: r["results"][0].update(executed=0, selected=[], results={}),
                lambda r: r["results"][0].update(excluded=[KEY]),
                lambda r: r["results"][0]["results"][KEY].update(event="failed"),
                lambda r: r["results"][0]["results"][KEY].update(name="wrong"),
                lambda r: r["results"][0]["child_validation"].update(valid=False),
                lambda r: r["results"][0]["child_observations"].update(incomplete=1),
                lambda r: r["results"][0]["execution"]["meter"].update(exit=1),
                lambda r: r["results"][0]["preparation"].update(exit=1),
                lambda r: r["results"][0].update(outcome="FAIL"),
                lambda r: r["results"][0].update(not_run=[KEY]),
        )):
            with self.subTest(control=i):
                self.req["request_id"] = f"1396-control{i}"
                self.raw = report()
                change(self.raw)
                self.assertEqual(self.execute(), 1)
                self.assertNotEqual(self.result()["status"], "PASS")
                self.assertEqual(self.result()["exit_code"], 0)
                self.assertEqual(self.verify(), 1)

    def test_failure_and_missing_report(self):
        self.code = 27
        self.assertEqual(self.execute(), 1)
        self.assertEqual(self.result()["exit_code"], 27)
        self.assertEqual(self.result()["status"], "FAIL")
        self.assertEqual(self.verify(), 1)
        self.req["request_id"] = "1396-empty"
        self.code, self.raw = 0, None
        self.assertEqual(self.execute(), 1)
        self.assertEqual(self.result()["status"], "BLOCKED")
        self.assertIsNone(self.result()["evidence_sha256"])

    def test_busy_and_unapproved(self):
        self.assertEqual(self.execute(idle=False), 1)
        self.assertEqual(self.result()["status"], "NOT_RUN")
        self.assertEqual(self.verify(), 1)
        self.req["request_id"] = "1396-busy"
        self.window.side_effect = ValueError("busy")
        self.assertEqual(self.execute(), 1)
        self.assertEqual(self.result()["status"], "BLOCKED")
        self.assertIsNone(self.result()["exit_code"])
        self.assertEqual(self.execute(), 1)
        self.assertFalse(self.invoke.called)

    def test_in_flight_and_interrupted(self):
        def interrupt(*args, **kwargs):
            self.assertEqual(self.execute(), 2)
            raise KeyboardInterrupt

        self.invoke.side_effect = interrupt
        with self.assertRaises(KeyboardInterrupt):
            self.execute()
        self.assertTrue((self.folder / "claim.json").is_file())
        self.assertFalse((self.folder / "result.json").exists())
        self.assertEqual(self.execute(), 2)
        self.assertEqual(self.invoke.call_count, 1)

    def test_drift_and_unavailable_preparation(self):
        self.ready.side_effect = ValueError("missing")
        self.assertEqual(self.execute(), 1)
        self.assertIsNone(self.result()["exit_code"])
        self.req["request_id"] = "1396-drift"
        self.ready.side_effect = None
        self.tree.side_effect = [None, None, ValueError("changed")]
        self.assertEqual(self.execute(), 1)
        self.assertEqual(self.result()["status"], "BLOCKED")
        self.assertEqual(self.result()["exit_code"], 0)
        self.assertEqual(len(self.launches), 1)

    def test_retry_chain(self):
        self.assertEqual(self.execute(idle=False), 1)
        first = self.result()
        path = self.folder / "result.json"
        self.req.update(attempt=2, request_id="1396-r02", retry_of="1396-r01")
        self.assertEqual(self.execute(), 2)
        for candidate in (dict(first, exit_code=0), dict(first, retry_of="1396-x"),
                          dict(first, revision="5" * 40), first):
            win.publish(path, candidate)
            self.previous = ["--previous-sha256", win.sha(path.read_bytes())]
            self.assertEqual(self.execute(), 0 if candidate == first else 2)
        self.assertEqual(self.verify(), 0)
        self.assertEqual(self.result()["previous_attempts"][0]["status"], "NOT_RUN")
        self.assertEqual(len(self.launches), 1)

    def test_d0_hash_and_expected_set(self):
        items = [dict(binary="b", test="t"), dict(binary="a", test="t")]
        self.assertEqual(test_set_sha256([*items, *items]), win.sha(b"a::t\nb::t\n"))
        self.req["expected"]["per_group"][win.GROUP]["expected_test_set_sha256"] = "0" * 64
        self.assertEqual(self.execute(), 1)
        self.assertEqual(self.result()["status"], "FAIL")


if __name__ == "__main__":
    unittest.main()
