"""Offline checks only. Explicit integration runs use prepared tools."""
import copy
import json
import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

import aace_native_cycle as cycle
import aace_cycle_baseline as baseline
import aace_combined_eval as combined
import aace_bootstrap_recovery as bootrec


class Controls(unittest.TestCase):
    def run(self, result=None):
        start = time.monotonic_ns()
        try:
            return super().run(result)
        finally:
            print(f"{self.id()} {(time.monotonic_ns() - start)/1e9:.9f}s")

    def test_generation(self):
        root = Path("/example")
        cmd = cycle.cold_command(root, 2, "boot")
        self.assertEqual(cmd[1:6], ["--experiment-parent", "/example/compiler-1/experiment.json",
                                    "--target", "linux-arm64", "--no-cache"])
        self.assertEqual(cmd[-2:], ["/example/compiler-1", "/example/boot-2"])
        self.assertIn("--compiler-entry", cycle.cold_command(root, 1, "compiler"))
        with self.assertRaisesRegex(ValueError, "generation"):
            cycle.cold_command(root, 0, "boot")

    def test_preparation_cannot_use_a_baseline_root_or_sdk(self):
        root = Path("/example/preparation-3600")
        for n in (1, 2, 3):
            for kind in ("compiler", "boot"):
                cmd = cycle.cold_command(root, n, kind, preparation=True)
                self.assertEqual(cmd.count("--experiment-preparation"), 1)
                self.assertNotIn("3600", cmd)
                self.assertIn("--no-cache", cmd)
                self.assertEqual(cmd[-1], str(root / f"{kind}-{n}"))
                with self.assertRaisesRegex(ValueError, "wrong preparation root"):
                    cycle.check_generation(root, n, kind)
                with self.assertRaisesRegex(ValueError, "wrong preparation root"):
                    cycle.cold_command(root.parent, n, kind, preparation=True)
        with self.assertRaisesRegex(ValueError, "generation"):
            cycle.cold_command(root, 4, "compiler", preparation=True)
        with self.assertRaisesRegex(ValueError, "pinned runtime"):
            cycle.prepare(root, Path("seed"), Path("linker"), preparation=True)

    def test_stale_publication_rejected_before_launch(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "preparation-3600"
            root.mkdir()
            for suffix in (".pin", ".json"):
                stale = root / ("boot-2" + suffix)
                stale.write_text("stale")
                with self.assertRaisesRegex(ValueError, "existing output"):
                    cycle.cold_command(root, 2, "boot", preparation=True)
                self.assertFalse((root / "boot-2").exists())
                stale.unlink()
            self.assertIn("--experiment-preparation", cycle.cold_command(root, 2, "boot", preparation=True))

    def test_preparation_identity_and_parent_seconds(self):
        for n in range(4):
            key = "parent_compile_seconds" if n else "descendant_compile_seconds"
            schema = "aace-preparation-generation/1" if n else "aace-preparation-seed/1"
            expected = 900 if n == 1 else 3600
            record = dict(schema=schema, preparation={key: expected, "timing_eligible": False})
            cycle.check_lane_record(record, n, True)
            baseline = dict(schema="aace-native-generation/2" if n else "aace-native-seed/1")
            cycle.check_lane_record(baseline, n, False)
            with self.assertRaisesRegex(ValueError, "baseline"):
                cycle.check_lane_record(record, n, False)
            with self.assertRaisesRegex(ValueError, "baseline"):
                cycle.check_lane_record(dict(baseline, preparation=record["preparation"]), n, False)
            for change in ({key: 3600 if expected == 900 else 900}, {"timing_eligible": True},
                           {"timing_eligible": 0}, {"extra": 1}):
                wrong = dict(record, preparation={**record["preparation"], **change})
                with self.assertRaisesRegex(ValueError, "preparation"):
                    cycle.check_lane_record(wrong, n, True)
            with self.assertRaisesRegex(ValueError, "preparation"):
                cycle.check_lane_record(baseline, n, True)

    def test_invalid_generation_never_pins_parent(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            child = root / "compiler-1"
            child.mkdir()
            receipt = child / "experiment.json"
            receipt.write_text("{}")
            line = ("experiment compiler ok compile_ms=1 bridge_ms=2 link_ms=3 "
                    "probe_ms=4 object_bytes=5 receipt_sha256=" + cycle.sha(receipt))
            with patch.object(cycle, "check_generation", return_value={"probe": "ok"}):
                for bad in [line.replace(" ok ", " wrong "), line.replace("bytes=5", "bytes=0"),
                            line.replace("compile_ms=1", "compile_ms=-1"), line[:-1]]:
                    with self.assertRaises(ValueError):
                        cycle.accept_generation(root, 1, "compiler", bad)
                    self.assertFalse((root / "compiler-1.pin").exists())

    def test_external_parent_pin(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            parent = root / "compiler-1"
            parent.mkdir()
            receipt = parent / "experiment.json"
            receipt.write_text("{}")
            original = cycle.sha(receipt)
            pin = root / "compiler-1.pin"
            cycle.write(pin, original)
            with patch.dict(cycle.os.environ, AUTO_PLAN_ARTIFACTS=tmp, TMPDIR=tmp,
                            ACE_LINUX_ELF_LINKER="/example"):
                env = cycle.generation_env(root, 2, original)
                self.assertEqual(env["ACE_EXPERIMENT_PARENT_SHA256"], original)
            receipt.write_text('{"changed":true}')
            pin.write_text(json.dumps(cycle.sha(receipt)))
            for value in [None, original]:
                with self.assertRaisesRegex(ValueError, "independent"):
                    cycle.generation_env(root, 2, value)

    def test_changed_runtime_not_published(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "cold"
            with (patch.object(cycle.recovery, "admit_seed_binary"),
                  patch.object(cycle, "sha", return_value=cycle.SEED),
                  patch.object(cycle, "freeze", side_effect=[cycle.SEED, "bridge", "driver", "other"])):
                with self.assertRaisesRegex(ValueError, "runtime changed"):
                    cycle.prepare(root, Path("seed"), Path("/bin/lld"), Path("runtime"), "expected")
            self.assertFalse((root / "seed/experiment.json").exists())
            self.assertFalse((root / "seed.pin").exists())

    def test_isolation(self):
        root = Path("/example")
        self.assertEqual(cycle.local(root / "one", root), root / "one")
        for path in [root, root / "../other", Path("/example2/one"), Path("relative")]:
            with self.assertRaisesRegex(ValueError, "outside"):
                cycle.local(path, root)

    def test_outputs(self):
        root = Path("/example")
        cycle.disjoint(root / "sdk", root / "out", root / "tmp")
        for path in [root, root / "sdk", root / "sdk/control"]:
            with self.assertRaisesRegex(ValueError, "overlapping"):
                cycle.disjoint(path, root / "sdk")

    def test_complete_subject(self):
        with tempfile.TemporaryDirectory() as tmp:
            project = Path(tmp).resolve()
            (project / "std").mkdir()
            modules = ["main", "helper", "std/core"]
            for name in modules:
                (project / (name + ".at")).write_text(name)
            before = cycle.subject_digest(project, modules)
            self.assertNotEqual(before, cycle.subject_digest(project, modules[::-1]))
            for name in modules:
                path = project / (name + ".at")
                path.write_text("other")
                self.assertNotEqual(before, cycle.subject_digest(project, modules))
                path.write_text(name)
            (project / "stray").touch()
            with self.assertRaisesRegex(ValueError, "unexpected project file"):
                cycle.subject_digest(project, modules)

    def test_bad_sdk_rejected_before_launch(self):
        rec = dict(schema="m8.aace-cli-receipt/1", ok=False, ace_impl="auto", origin="cli_flag",
                   command="build", sdk_probed=True, project_rs_invocations=0, race_invocations=0,
                   aace_invocations=0, error=dict(code="aace.sdk/digest-mismatch",
                   message="bin/aac1053-compile.exe SHA-256 mismatch: expected `one`, found `two`"))
        cycle.check_corrupt(rec, "two", "one")
        for k, v in (("aace_invocations", 1), ("project_rs_invocations", 1), ("race_invocations", 1),
                     ("elf_path", "stale"), ("sdk_probed", False), ("ok", True)):
            with self.assertRaisesRegex(ValueError, "wrong SDK"):
                cycle.check_corrupt({**rec, k: v}, "two", "one")
        with self.assertRaisesRegex(ValueError, "wrong SDK"):
            cycle.check_corrupt(rec, "one", "two")

    def test_baseline_files_and_timeout_history(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            path = root / "index.json"

            def bind(name, data):
                src = root / name
                src.write_bytes(data)
                return dict(path=str(src), sha256=cycle.sha(src))

            files = {k: bind(k, b"{}") for k in baseline.REQUIRED}
            logs = [dict(bind(f"fail{i}", f"gen-next.compile: compiler exited Timeout {{ after: 900.{i}s }}".encode()),
                         kind=kind) for i, kind in enumerate(("compiler", "compiler", "boot"))]

            def read(records):
                index = dict(schema="aace-baseline-inputs/1", files=files, timeouts=records)
                path.write_text(json.dumps(index))
                return baseline.inputs(root, path, cycle.sha(path))

            self.assertEqual(len(read(logs)[1]), 3)
            self.assertEqual(read([])[1], [])
            for bad in (logs[:2], logs[::-1], [logs[0], logs[0], logs[2]],
                        [dict(logs[0], sha256="0"*64), *logs[1:]],
                        [dict(bind("late", b"gen-next.compile: compiler exited Timeout { after: 3600.2s }"),
                              kind="compiler"), *logs[1:]]):
                with self.assertRaises(ValueError):
                    read(bad)
            with self.assertRaisesRegex(ValueError, "changed baseline input list"):
                baseline.inputs(root, path, "f"*64)
            files.pop("recovery")
            with self.assertRaisesRegex(ValueError, "incomplete"):
                read(logs)

    def test_baseline_project_cannot_hide_an_error(self):
        case = next(c for c in cycle.CASES if c[0] == "text")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            folder = root / "text"
            folder.mkdir()
            rec = dict(ace_impl="auto", command="build", origin="cli_flag", sdk_digest="sdk",
                       tool_sha256={}, race_invocations=0, project_rs_invocations=0, abc_sha256="abc",
                       ok=False, error=dict(code="aace.bridge/rejected",
                                            message='bridge failure: {"code":"bridge.capability"}'))
            row = dict(case="text", source={"main.at": cycle.digest(case[1].encode())}, rc=3,
                       abc="abc", gap="bridge.capability")
            stamp = dict(sdk="sdk", tools={})

            def check(receipt, observed):
                (folder / "receipt.json").write_text(json.dumps(receipt))
                return baseline.project(case, root, observed, False, stamp, row)

            self.assertEqual(check(rec, row), "gap")
            for wrong in (dict(row, rc=0), dict(row, value=42), dict(row, gap="other")):
                with self.assertRaises(ValueError):
                    check(rec, wrong)
            for wrong in (dict(rec, ok=True), dict(rec, project_rs_invocations=1),
                          dict(rec, race_invocations=1), dict(rec, abc_sha256="other")):
                with self.assertRaises(ValueError):
                    check(wrong, row)
            (folder / "app.elf").write_bytes(b"old")
            with self.assertRaisesRegex(ValueError, "wrong text gap"):
                check(rec, row)

    def test_replay_denominator(self):
        stamp = {"sdk": "pinned"}
        rows = [{"case": case[0]} for case in cycle.CASES]
        path = Mock()

        def load(observed, expected=stamp):
            raw = json.dumps(dict(schema="aace-traced-control/1", inputs=stamp, rows=observed)).encode()
            path.read_bytes.return_value = raw
            return cycle.replay_oracles(path, cycle.digest(raw), expected)

        self.assertEqual(list(load(rows)), [r["case"] for r in rows])
        for wrong in (rows[:-1], rows[::-1], [rows[1], *rows[1:]]):
            with self.assertRaisesRegex(ValueError, "control order"):
                load(wrong)
        with self.assertRaisesRegex(ValueError, "tool identity"):
            load(rows, {"sdk": "changed"})
        with self.assertRaisesRegex(ValueError, "control digest"):
            cycle.replay_oracles(path, "different", stamp)

    def test_replay_rejects_stale_output(self):
        case = next(c for c in cycle.CASES if c[0] == "arity")
        observed = dict(case="arity", rc=1, report="ERROR source.argument 0 66..82 resolve", source={})
        rec = dict(ok=False, verdict="diagnostics", aace_invocations=1,
                   diagnostics=[dict(code="source.argument", stage="resolve", location="module=0 span=66..82")])
        with tempfile.TemporaryDirectory() as tmp:
            elf, abc = Path(tmp) / "app.elf", Path(tmp) / "s.abc"
            cycle.replay_result(case, observed, observed.copy(), rec, elf, abc)
            with self.assertRaisesRegex(ValueError, "changed result"):
                cycle.replay_result(case, observed, observed | {"rc": 0}, rec, elf, abc)
            for path in [elf, abc]:
                path.touch()
                with self.assertRaisesRegex(ValueError, "accepted bad source"):
                    cycle.replay_result(case, observed, observed.copy(), rec, elf, abc)
                path.unlink()

    def test_interleaved(self):
        trace = [r'30 execve("\x2f\x61", ["\x2f\x61"], [] <unfinished ...>',
                 r'31 write(4, "\x61", 1 <unfinished ...>',
                 "30 <... execve resumed>) = 0", "31 <... write resumed>) = 1"]
        trace.insert(2, "32 ???( <unfinished ...>")
        self.assertEqual(cycle.trace_events(trace), ([(30, Path("/a"), ["/a"], {})], {}, {}, [(31, 4, b"a")]))
        with self.assertRaisesRegex(ValueError, "incomplete"):
            cycle.trace_events(trace[:-1])
        with self.assertRaisesRegex(ValueError, "exec failed"):
            cycle.trace_events([trace[0], trace[3].replace("= 0", "= -1")])
        with self.assertRaisesRegex(ValueError, "incomplete write"):
            cycle.trace_events([r'31 write(4, "\x61"..., 10) = 10'])

    def test_processes(self):
        trace = [r'10 execve("\x2f\x61", ["\x2f\x61"], []) = 0',
                 "10 clone3({flags=CLONE_VM|CLONE_VFORK}, 88) = -1 ENOSYS (unsupported)",
                 "10 clone(flags=CLONE_VM|CLONE_VFORK|SIGCHLD <unfinished ...>",
                 r'20 execve("\x2f\x62", ["\x2f\x62"], ["\x41\x3d\x31"]) = 0',
                 "10 <... clone resumed>) = 20", "20 +++ exited with 0 +++", "10 +++ exited with 1 +++"]
        commands = [Path("/a"), Path("/b")]
        parsed = cycle.trace_events(trace)
        self.assertEqual(parsed[0][1][3], {"A": "1"})
        self.assertEqual(cycle.check_processes(parsed, commands, 1, None)[1]["pid"], 20)
        for idx, value in [(2, "11 clone(flags=SIGCHLD <unfinished ...>"),
                           (4, "10 <... clone resumed>) = 21"), (5, "20 +++ exited with 1 +++")]:
            other = trace.copy()
            other[idx] = value
            with self.assertRaises(ValueError):
                cycle.check_processes(cycle.trace_events(other), commands, 1, None)

    def test_phase_bounds(self):
        lines = [rf'{pid} 1.{tick:06d} execve("\x2f", ["\x2f"], []) = 0'
                 for pid, tick in [(1, 0), (2, 1), (3, 5), (4, 7), (4, 9), (5, 11)]]
        lines += [f"{pid} 1.{tick:06d} +++ exited with 0 +++"
                  for pid, tick in [(2, 4), (3, 6), (4, 10), (5, 13), (1, 14)]]
        parsed, starts, ends = cycle.timestamped_trace(lines)
        rows = [dict(pid=p) for p, *_ in parsed[0]]
        spans = cycle.phase_bounds(rows, starts, ends, 15000)
        self.assertEqual(spans, dict(cli_us=14, residual_us=5, children_us=dict(
            aac=3, bridge=1, link=3, verify_run=2)))
        for wrong, limit in [(ends | {2: starts[3] + 1}, 15000),
                             (ends | {5: ends[1] + 1}, 15000), (ends, 13000), ({}, 15000)]:
            with self.assertRaises(ValueError):
                cycle.phase_bounds(rows, starts, wrong, limit)
        with self.assertRaisesRegex(ValueError, "trace clock"):
            cycle.timestamped_trace([lines[0].replace("1.000000", "1.0")])

    def test_first_error(self):
        case = next(c for c in cycle.CASES if c[0] == "arity")
        first = dict(code="source.argument", stage="resolve", location="module=0 span=66..82")
        report = "ERROR source.argument 0 66..82 resolve"
        cycle.rejection(case, {"diagnostics": [first]}, report)
        with self.assertRaisesRegex(ValueError, "wrong first"):
            cycle.rejection(case, {"diagnostics": [first]}, report.replace("resolve", "semantic"))
        for key in first:
            wrong = {**first, key: "wrong"}
            with self.assertRaisesRegex(ValueError, "wrong first"):
                cycle.rejection(case, {"diagnostics": [wrong, first]}, report)

    def hosted(self):
        abc = b"AVAD\x03\x00\x04\x00"
        blake3 = cycle.recovery.b4_verify.blake3_hash
        source = blake3(abc)
        inputs = dict(source=abc, grammar=b"g", passes=b"a", stdlib=b"s", dependencies=b"d")
        manifest = dict(frontend_digest="g", tools={"aac": {"sha256": "a"}}, stdlib_digest="s", sdk_digest="d")
        request = dict(id=list(source[:16]), mode="native_hosted_collections", owner="app.main",
                       inputs={k: list(blake3(v)) for k, v in inputs.items()},
                       capabilities=[], globals=[], initializers=[],
                       mir_schema="auto.mir.av-collections/1",
                       domains=dict(build=cycle.TARGET, host=cycle.TARGET, target=cycle.TARGET,
                                    abi="mn.collections.cell/3", execution="native-hosted-collections"),
                       options=dict(remaining_ms=30000, lang_nonce=int.from_bytes(source[:8], "little") | 1))
        return abc, manifest, request

    def test_hosted(self):
        abc, _, request = self.hosted()
        self.assertEqual(cycle.route([(request, abc)], abc, True)["profile"], 4)
        for key, field, wrong in [("domains", "abi", "unknown"), ("options", "lang_nonce", 0),
                                  ("options", "lang_nonce", request["options"]["lang_nonce"] ^ 2),
                                  ("options", "remaining_ms", 180000)]:
            other = copy.deepcopy(request)
            other[key][field] = wrong
            with self.assertRaisesRegex(ValueError, "route"):
                cycle.route([(other, abc)], abc, True)
        with self.assertRaisesRegex(ValueError, "wrong ABC"):
            cycle.route([(request, abc)], abc + b"x", True)
        with self.assertRaisesRegex(ValueError, "route"):
            cycle.route([({**request, "id": []}, abc)], abc, True)

    def test_exchange(self):
        def frame(magic, meta, payload):
            raw = json.dumps(meta).encode()
            size = len(raw).to_bytes(4, "little") + len(payload).to_bytes(4, "little")
            return magic + size + cycle.recovery.b4_verify.blake3_hash(size + raw + payload) + raw + payload

        abc, manifest, request = self.hosted()
        aq = frame(b"AQ01", request, abc)
        reply = dict(id=request["id"], request_hash=list(aq[12:44]), outcome={"status": "objects"})
        ar = frame(b"AR01", reply, b"objects")

        def observed(aq, ar, sender=11, worker=13):
            writes = [(sender, 4, aq), (worker, 1, ar[:22]), (worker, 1, ar[22:])]
            return [(11,), (12,), (13,)], {}, {}, writes

        trace = observed(aq, ar)
        self.assertEqual(cycle.exchange(trace, abc, manifest, True)[2], b"objects")
        with self.assertRaisesRegex(ValueError, "AQ01 inputs"):
            cycle.exchange(trace, abc, {**manifest, "sdk_digest": "changed"}, True)
        for key in ["id", "request_hash"]:
            other = frame(b"AR01", {**reply, key: []}, b"objects")
            with self.assertRaisesRegex(ValueError, "AR01 identity"):
                cycle.exchange(observed(aq, other), abc, manifest, True)
        for other in [observed(aq, ar, sender=12), observed(aq, ar, worker=12), observed(aq[:-1], ar),
                      observed(aq, ar[:-1] + b"!"), observed(aq[:-1] + b"!", ar), observed(aq, ar + ar)]:
            with self.assertRaises(ValueError):
                cycle.exchange(other, abc, manifest, True)

    def test_object_order(self):
        directory = Mock()
        # Real Path sorting is lexicographic, 00 wrapper then 01 unit.
        directory.glob.return_value = [Path("00.o"), Path("01.o")]
        blake3 = cycle.recovery.b4_verify.blake3_hash
        outcome = dict(status="objects", runtime="collections", units=[dict(len=1, hash=list(blake3(b"u")))],
                       wrapper=dict(len=1, hash=list(blake3(b"w"))))
        with patch.object(Path, "read_bytes", side_effect=[b"u", b"w"] * 3):
            cycle.check_objects(outcome, b"uw", directory, True)
            for bad in [b"uw!", b"wu"]:
                with self.assertRaises(ValueError):
                    cycle.check_objects(outcome, bad, directory, True)

    def test_combined_interaction_and_noise_floor(self):
        nf = combined.compute_noise_floor([100.0, 101.0, 99.0], [100.5, 100.0, 99.5])
        self.assertGreaterEqual(nf["noise_floor_pct"], 0.0)
        self.assertLess(nf["noise_floor_pct"], 2.0)
        # T_both - T_f1 - T_f2 + T_orig = 60 - 70 - 80 + 100 = +10 (sub-additive overlap)
        inter = combined.compute_interaction_2x2(100.0, 70.0, 80.0, 60.0)
        self.assertAlmostEqual(inter["interaction_ms"], 10.0)
        self.assertAlmostEqual(inter["delta_f1_pct"], 30.0)
        self.assertAlmostEqual(inter["delta_f2_pct"], 20.0)
        self.assertAlmostEqual(inter["delta_both_pct"], 40.0)
        self.assertAlmostEqual(inter["additive_expected_ms"], 50.0)

    def test_combined_stats_anti_cheat(self):
        good = {
            "arms": [
                {"name": "orig", "commit": "abc1234", "expected_n": 3, "excluded": 0, "samples_ms": [100.0, 102.0, 101.0]},
                {
                    "name": "both",
                    "commit": "abc1234",
                    "expected_n": 3,
                    "excluded": 0,
                    "samples_ms": [40.0, 41.0, 39.0],
                    "fn_cache": {"eligible_units": 5, "obj_hits": 4, "emitted_units": 1, "isa_reads": 1},
                },
            ]
        }
        res = combined.validate_combined_statistics(good)
        self.assertTrue(res["valid"])
        self.assertEqual(res["commit"], "abc1234")

        # 1) Mixed git commits must be rejected
        mixed = copy.deepcopy(good)
        mixed["arms"][1]["commit"] = "def5678"
        with self.assertRaisesRegex(RuntimeError, "mixed_commits"):
            combined.validate_combined_statistics(mixed)

        # 2) Excluded/dropped slow rows must be rejected
        dropped = copy.deepcopy(good)
        dropped["arms"][0]["excluded"] = 1
        with self.assertRaisesRegex(RuntimeError, "excluded"):
            combined.validate_combined_statistics(dropped)

        short = copy.deepcopy(good)
        short["arms"][0]["samples_ms"] = [100.0, 101.0]
        with self.assertRaisesRegex(RuntimeError, "sample count"):
            combined.validate_combined_statistics(short)

        # 3) Conflating whole-package hit with per-function cache reuse must be rejected
        conflated_isa = copy.deepcopy(good)
        conflated_isa["arms"][1]["fn_cache"]["isa_reads"] = 5
        with self.assertRaisesRegex(RuntimeError, "whole-package conflation"):
            combined.validate_combined_statistics(conflated_isa)

        conflated_shortcut = copy.deepcopy(good)
        conflated_shortcut["arms"][1]["fn_cache"]["whole_package_shortcut"] = True
        with self.assertRaisesRegex(RuntimeError, "whole_package_shortcut"):
            combined.validate_combined_statistics(conflated_shortcut)

        bad_accounting = copy.deepcopy(good)
        bad_accounting["arms"][1]["fn_cache"]["obj_hits"] = 5
        with self.assertRaisesRegex(RuntimeError, "invalid function reuse accounting"):
            combined.validate_combined_statistics(bad_accounting)

    def test_bootstrap_fixed_point_and_m85_diff(self):
        seed_sha = "1" * 64
        c1_r, c2_r, c3_r = "2" * 64, "3" * 64, "4" * 64
        smoke = "compiler-smoke=" + ("a" * 64)
        base = {
            "expected_boot_exit": 1128033384,
            "seed": {"receipt_sha256": seed_sha},
            "compiler-1": {"parent_sha256": seed_sha, "receipt_sha256": c1_r, "image_sha256": "c" * 64, "abc_sha256": "d" * 64, "s_abc_bytes": 8_362_203, "probe": smoke, "source": "s1", "grammar": "g1", "stdlib": "st1", "inventory_sha256": "i1"},
            "boot-1": {"parent_sha256": seed_sha, "receipt_sha256": "b1", "image_sha256": "e" * 64, "abc_sha256": "f" * 64, "probe": "boot-exit=1128033384", "source": "bs1", "grammar": "g1", "stdlib": "st1", "inventory_sha256": "bi1"},
            "compiler-2": {"parent_sha256": c1_r, "receipt_sha256": c2_r, "image_sha256": "9" * 64, "abc_sha256": "8" * 64, "s_abc_bytes": 8_362_203, "probe": smoke, "source": "s1", "grammar": "g1", "stdlib": "st1", "inventory_sha256": "i1"},
            "boot-2": {"parent_sha256": c1_r, "receipt_sha256": "b2", "image_sha256": "7" * 64, "abc_sha256": "6" * 64, "probe": "boot-exit=1128033384", "source": "bs1", "grammar": "g1", "stdlib": "st1", "inventory_sha256": "bi1"},
            "compiler-3": {"parent_sha256": c2_r, "receipt_sha256": c3_r, "image_sha256": "9" * 64, "abc_sha256": "8" * 64, "s_abc_bytes": 8_362_203, "probe": smoke, "source": "s1", "grammar": "g1", "stdlib": "st1", "inventory_sha256": "i1"},
            "boot-3": {"parent_sha256": c2_r, "receipt_sha256": "b3", "image_sha256": "7" * 64, "abc_sha256": "6" * 64, "probe": "boot-exit=1128033384", "source": "bs1", "grammar": "g1", "stdlib": "st1", "inventory_sha256": "bi1"},
        }
        res = bootrec.verify_three_gen_fixed_point(base)
        self.assertTrue(res["fixed_point_zero_diff"])
        self.assertEqual(res["compiler_s_abc_headroom_bytes"], 8_388_608 - 8_362_203)

        # 1-byte Gen3 compiler ELF divergence -> rejected
        bad_elf = copy.deepcopy(base)
        bad_elf["compiler-3"]["image_sha256"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "Gen2 != Gen3 compiler ELF"):
            bootrec.verify_three_gen_fixed_point(bad_elf)

        # Forged parent link -> rejected
        bad_parent = copy.deepcopy(base)
        bad_parent["compiler-3"]["parent_sha256"] = seed_sha
        with self.assertRaisesRegex(ValueError, "parent_sha256"):
            bootrec.verify_three_gen_fixed_point(bad_parent)

        # Dropped module (source drift) -> rejected
        bad_src = copy.deepcopy(base)
        bad_src["compiler-2"]["source"] = "drifted"
        with self.assertRaisesRegex(ValueError, "drifted"):
            bootrec.verify_three_gen_fixed_point(bad_src)

        # M8.5 handoff diff identifies actual tool/source changes
        diff = bootrec.compute_m85_handoff_diff({
            "commit": "abc123", "s_abc_bytes": 8_362_203,
            "compiler_elf_sha256": "9" * 64, "bridge_sha256": "8" * 64, "sdk_digest": "7" * 64,
        })
        self.assertIn("commit", diff["changed_items"])
        self.assertIn("s_abc_bytes", diff["changed_items"])
        self.assertEqual(diff["platform_signoff_status"]["windows_x64_msvc"], "pending_windows_station_reverify")


if __name__ == "__main__":
    unittest.main()
