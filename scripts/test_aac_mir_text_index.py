"""Fast offline checks for text row witnesses. No build or generated input needed."""

from pathlib import Path
import struct
import sys
import time
import unittest
from unittest.mock import patch

import aac_mir_text_index as idx


class TestOrdinals(unittest.TestCase):
    def run(self, result=None):
        start = time.monotonic_ns()
        try:
            return super().run(result)
        finally:
            elapsed = time.monotonic_ns() - start
            print(f"{self.id()} {elapsed / 1e9:.9f}s", file=sys.stderr)
            self.assertLessEqual(elapsed, 10_000_000_000)

    def test_actual_counter_rejects_silent_fallback_and_drift(self):
        # 31..0, request the last key. Five partition tests plus final equality.
        keys = list(range(42, 10, -1))
        witness = struct.pack("<35I", 32, *keys, 11, 7)
        record = struct.pack("<36I", 32, *keys, 11, 13, 7)
        self.assertEqual(idx.observed_queries(witness, record),
                         dict(hits=1, binary=6, fallback=0))
        for altered in (witness, record[:-4], record[:-8] + struct.pack("<II", 0, 7),
                        record[:-8] + struct.pack("<II", 11, 7),
                        record[:-4] + struct.pack("<I", 6)):
            with self.assertRaises(ValueError):
                idx.observed_queries(witness, altered)

    def test_mandatory_arms_and_samples(self):
        with patch.object(Path, "read_bytes") as read, patch.object(idx, "check_subjects"):
            for arms in ({"old": "a", "observer": "b"},
                         {role: "same" for role in idx.ROLES}):
                manifest = idx.json.dumps(dict(schema="aac-text-controls/1",
                                               samples=[dict(name="at", arms=arms)])).encode()
                read.return_value = manifest
                with self.assertRaisesRegex(ValueError, "arm set|aliased"):
                    idx.controls(idx.REPO, idx.sha(manifest))
            blank = b'{"schema":"aac-text-controls/1","samples":[]}'
            read.return_value = blank
            with self.assertRaisesRegex(ValueError, "incomplete samples"):
                idx.controls(idx.REPO, idx.sha(blank))
            with self.assertRaisesRegex(ValueError, "changed controls"):
                idx.controls(idx.REPO, "0" * 64)

    def test_threshold_and_sparse_rows(self):
        for size in (0, 1, 31, 32, 33, 65522):
            keys = list(reversed(range(size)))
            if size:
                keys[0] = 2_000_000_000
            wanted, facts = idx.predict(keys, [2_000_000_000, 0, 50_000_000])
            self.assertEqual(wanted, [0 if size else -1, size - 1 if size >= 2 else -1, -1])
            self.assertEqual(facts["hits"], 2 if size >= 32 else 0)
            self.assertEqual(facts["active"], size >= 32)

    def test_synthetic_duplicates_inversions_and_disabled(self):
        keys = [100, -10, 50, -11, 50, *reversed(range(27))]
        queries = [-10, 50, -11, 0, 49]
        positions, predicted = idx.predict(keys, queries)
        self.assertEqual(positions, [1, 2, 3, 31, -1])
        self.assertEqual(predicted["hits"], 2)
        self.assertEqual(predicted["fallback"], 2 + 4 + 32)
        for table, enabled in [(keys + [51], True), (keys, False)]:
            got, fallback = idx.predict(table, queries, enabled)
            self.assertEqual(got, positions)
            self.assertEqual(fallback["hits"], 0)
            self.assertEqual(fallback["fallback"], fallback["linear"])

    def test_relabelled_generator_arms(self):
        arms = dict(old="t01/g-old/out.abc", observer="t01/g-diag0/out.abc",
                    on="t01/g-on/out.abc", off="t01/g-off/out.abc",
                    candidate_observer="t01/g-diag1/out.abc", counted="t01/g-diag2/out.abc")
        sample = dict(name="generator", arms=arms, owner="aac1508.auto-parser-auto")
        idx.check_bindings(sample, False)
        arms["on"], arms["off"] = arms["off"], arms["on"]
        with self.assertRaisesRegex(ValueError, "switched"):
            idx.check_bindings(sample, False)
        del arms["counted"]
        with self.assertRaisesRegex(ValueError, "arm set"):
            idx.check_bindings(sample, False)

    def test_first_row_not_text_equality(self):
        wire = b"abc"
        witness = struct.pack("<6I", 3, 16, 16, 13, 16, 99)
        ref = dict(constant=1, ordinal=0)
        facts = dict(schema="aac-text-census/1", owner="x", abc_sha256=idx.sha(wire),
                     abc_bytes=3, texts=["same", "other", "same"], scalar_count=1,
                     constants=4, functions=[dict(refs=[ref])], text_refs=1, linear_comparisons=1)
        self.assertEqual(idx.audit(facts, witness, wire, "x")["fuel_left"], 99)
        for altered in [witness[:-4], witness + bytes(4), struct.pack("<6I", 3, 16, 16, 13, 14, 99)]:
            with self.assertRaises(ValueError):
                idx.audit(facts, altered, wire, "x")
        with self.assertRaises(ValueError):
            idx.audit(facts, witness, wire + b"!", "x")
        for ordinal in [1, 2]:
            ref.update(ordinal=ordinal, constant=1 + ordinal)
            facts["linear_comparisons"] = ordinal + 1
            with self.assertRaisesRegex(ValueError, "wrong text"):
                idx.audit(facts, witness, wire, "x")

    def test_single_switch_and_trace_are_separate(self):
        source = "fn text_index_enabled() bool { return true }"
        self.assertEqual(idx.disabled(source), source.replace("true", "false"))
        for invalid in ("", source + source):
            with self.assertRaises(ValueError):
                idx.disabled(invalid)
        base = (idx.REPO / "aac/mir/base_abc.at").read_text()
        self.assertNotIn("AAC1055_ABC", base)
        trace = idx.observer(base)
        self.assertEqual(trace.count("word(witness,"), 4)
        self.assertEqual(trace.count("account("), base.count("account("))

    def test_wrong_tool_never_runs(self):
        with patch.object(idx.subprocess, "run") as run:
            with self.assertRaisesRegex(ValueError, "reader identity"):
                idx.read_census(Path(__file__), "0" * 64, Path("missing"), "app")
            run.assert_not_called()


if __name__ == "__main__":
    unittest.main()
