"""PLAN-1520 offline project controls. Never launch the CLI or execute an ELF."""
import copy
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from time import monotonic_ns
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import aace_aa_projects as aa


class Controls(unittest.TestCase):
    def run(self, result=None):
        start = monotonic_ns()
        try:
            return super().run(result)
        finally:
            print(f"{self.id()} {(monotonic_ns() - start)/1e9:.9f}s")

    def setUp(self):
        parent = Path(os.environ["AUTO_PLAN_ARTIFACTS"]) / "t04/projects-check"
        parent.mkdir(parents=True, exist_ok=True)
        self.tmp = TemporaryDirectory(dir=parent)
        self.addCleanup(self.tmp.cleanup)
        self.base = Path(self.tmp.name)
        self.control = dict(inputs=dict(sdk="a" * 64, frontend="b" * 64, tools={"aac": "c" * 64}),
                            rows=[])
        self.args = self.base / "batch", self.base / "sdk", self.control, self.base / "cli", self.base / "lld"
        self.enterContext(patch.object(aa, "_bind"))
        self.enterContext(patch.object(aa.meter, "run", side_effect=self.produce))
        self.execute = self.enterContext(patch.object(aa.cycle.subprocess, "run"))
        for i, (name, _, _, expected) in enumerate(aa.CASES):
            files = aa._inputs(self.args[0], self.args[1], self.args[3], i)[0]
            source = {k: aa.digest(v.encode()) for k, v in files.items()}
            row = dict(case=name, source=source, rc=1 if isinstance(expected, tuple) else 0)
            if not row["rc"]:
                row.update(report="MIR aac.base-mir/1 3", abc=aa.digest(b"abc"), elf=aa.digest(b"elf"),
                           value=expected, elf_bytes=3, object_bytes=1)
            self.control["rows"].append(row)

    def produce(self, argv, env, log, cancel_after):
        i = int(log.parent.name[-2:])
        name, main, util, expected = aa.CASES[i]
        row, stamp = self.control["rows"][i], self.control["inputs"]
        key, ns = aa._namespace(stamp, Path(argv[argv.index("--cache-dir") + 1]))
        metrics = dict(pid=i + 1, reaped_pid=i + 1, rc=row["rc"], complete=True, cancelled=False,
                       live_pids=[], interval_ms=10, startup_interval_ms=1, wall_ns=1, samples=1,
                       processes=1, max_processes=1, tree_peak_kib=1, kernel_maxrss_kib=1,
                       user_ns=0, sys_ns=0, io_in_blocks=0, io_out_blocks=0, missed=0, max_gap_ns=1)
        work = ns / f"m8cli_build_{i + 1}_0"
        work.mkdir(parents=True)
        rec = dict(schema="m8.aace-cli-receipt/1", command="build", ace_impl="auto", origin="cli_flag",
                   sdk_probed=True, sdk_digest=stamp["sdk"], tool_sha256=stamp["tools"],
                   race_invocations=0, project_rs_invocations=0, cache_key=key, cache_dir=str(ns))
        if row["rc"]:
            stage, code, mod, token = expected
            start = (main, util)[mod].index(token)
            span = f"{start}..{start + len(token)}"
            rec.update(ok=False, verdict="diagnostics", aace_invocations=1,
                       diagnostics=[dict(stage=stage, code=code, location=f"module={mod} span={span}")])
            suffix = "" if stage == "semantic" else " " + stage
            row["report"] = f"ERROR {code} {mod} {span}{suffix}"
        else:
            elf = log.parent / "app.elf"
            elf.write_bytes(b"elf")
            (work / "s.abc").write_bytes(b"abc")
            (work / "link-objs").mkdir()
            (work / "link-objs/ac.o").write_bytes(b"o")
            rec.update(ok=True, verdict="built", aace_invocations=2, elf_path=str(elf),
                       elf_static_aarch64=True, elf_bytes=3, abc_bytes=3, abc_sha256=row["abc"],
                       elf_sha256=row["elf"], verify_run_result=expected, verify_run_exit_code=expected)
            self.execute.return_value = SimpleNamespace(returncode=expected)
        (work / "build-compile.txt").write_text(row["report"])
        log.with_suffix(".stdout").write_text(json.dumps(rec))
        log.with_suffix(".stderr").write_bytes(b"")
        log.with_suffix(".metrics.json").write_text(json.dumps(metrics))

    def test_edits_and_replay(self):
        rows = aa.run_batch(*self.args)
        self.assertEqual(len(rows), 10)
        self.assertEqual(self.execute.call_count, 8)
        aa.verify_batch(*self.args, rows)
        self.assertEqual(self.execute.call_count, 8)
        self.assertEqual([r.get("value") for r in rows], [42, 43, 42, 42, None, None, 42, 42, 42, 42])
        self.assertEqual(rows[6]["source"], rows[7]["source"])
        self.assertTrue(all(r["cache_hits"] is None and r["skipped"] == 0 for r in rows))

    def test_denominator_and_order(self):
        rows = aa.run_batch(*self.args)
        for invalid in (rows[:-1], rows + rows[:1], rows[::-1], [rows[0]] + rows[:-1]):
            with self.assertRaises(ValueError):
                aa.verify_batch(*self.args, invalid)

    def test_reject_forged_claims(self):
        rows = aa.run_batch(*self.args)
        for key, val in (("cache_hits", 1), ("skipped", 1), ("source", {}), ("ns", 1)):
            wrong = copy.deepcopy(rows)
            wrong[0][key] = val
            with self.assertRaises(ValueError):
                aa.verify_batch(*self.args, wrong)
        swapped = list(self.args)
        swapped[1] = self.base / "other-sdk"
        with self.assertRaises(ValueError):
            aa.verify_batch(*swapped, rows)

    def test_tampered_receipt(self):
        rows = aa.run_batch(*self.args)
        receipt = self.args[0] / "case-00/cli.stdout"
        record = json.loads(receipt.read_bytes())
        record["race_invocations"] = 1
        receipt.write_text(json.dumps(record))
        with self.assertRaisesRegex(ValueError, "CLI identity"):
            aa.verify_batch(*self.args, rows)


if __name__ == "__main__":
    unittest.main()
