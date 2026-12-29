"""Offline PLAN-1520 checks. No builds, debugger or active processes."""
import copy
import struct
import time
import unittest
from unittest.mock import patch

import aace_cycle_hotspots as hot


class Controls(unittest.TestCase):
    def run(self, result=None):
        start = time.monotonic_ns()
        try:
            return super().run(result)
        finally:
            print(f"{self.id()} {(time.monotonic_ns() - start)/1e9:.9f}s")

    def test_counter_owner(self):
        child = dict(pid=12, start=9, ancestry=(10, 11), sha256="elf")
        data = {(12, 9): child}
        hot.verify_child({"pid": 11}, data, 12, "elf", False)
        for owner, pid, image in [(11, 13, "elf"), (13, 12, "elf"), (11, 12, "other")]:
            with self.assertRaisesRegex(ValueError, "PID|ELF"):
                hot.verify_child({"pid": owner}, data, pid, image, False)
        with self.assertRaisesRegex(ValueError, "PID"):
            hot.verify_child({"pid": 11}, {(12, 8): child}, 12, "elf", False)

    def test_linked_symbol(self):
        self.assertEqual(hot.unique({"f": [(20, 4)]}, "f"), (20, 4))
        for symbols in ({}, {"f": [(20, 0)]}, {"f": [(20, 4), (28, 4)]}):
            with self.assertRaisesRegex(ValueError, "missing or ambiguous"):
                hot.unique(symbols, "f")

    def test_literal_is_not_call(self):
        target = 3456
        prefix = struct.pack("<IIQ", 0x58000041, 0x14000003, target)
        branch = struct.pack("<I", 0xd63f0020)
        move = struct.pack("<I", 0xaa0203e0)
        self.assertEqual(hot.arm_lengths(prefix + branch, 128, target), [144])
        self.assertEqual(hot.arm_lengths(prefix + move + branch, 128, target), [148])
        self.assertFalse(hot.arm_lengths(prefix[8:] + branch, 128, target))
        with self.assertRaisesRegex(ValueError, "unresolved length call"):
            hot.arm_lengths(prefix + struct.pack("<I", 0xd63f0040), 128, target)

    def test_instrumentation(self):
        value = dict(report="ok", av=dict(abc="1", value=42), allocations={"allocs": 9})
        hot.verify_results(value, copy.deepcopy(value))
        for change in (dict(report="error"), dict(av=dict(abc="2", value=42)),
                       dict(av=dict(abc="1", value=43)), dict(allocations={"allocs": 13})):
            with self.assertRaisesRegex(ValueError, "instrumentation changed"):
                hot.verify_results(value, value | change)

    def test_inventory_and_suffix(self):
        known = {hot.SUFFIX: dict(entry=1, length_blr=list(range(2, 9))),
                 hot.INVENTORY: dict(entry=9, length_blr=[10]), hot.LOAD: dict(entry=11)}
        known.update({k: dict(entry=i) for i, k in enumerate(hot.STAGES, 12)})
        hits = dict(enumerate([17] * 6 + [9, 9, 1, 26, 4] + [0] * len(hot.STAGES), 1))
        positive = hot.count_contract(known, hits, hot.F14, "f14")
        self.assertEqual(positive["suffix_lengths"], 103)
        # A total and even a histogram of 103 can mask a wrong call site.
        with self.assertRaisesRegex(ValueError, "suffix counts"):
            hot.count_contract(known, hits | {2: hits[8], 8: hits[2]}, hot.F14, "f14")
        for i in (1, 4, 8, 10, 11, 14):
            with self.assertRaises(ValueError):
                hot.count_contract(known, hits | {i: hits[i] + 1}, hot.F14, "f14")

    def test_leak_or_duplicate(self):
        data = dict(allocs=12, frees=12, peak=64, process_sample_ok=1,
                    invalid=0, live=0, guest=0, bytes=0, arena_live=0, arena_invalid=0)
        log = "".join(f"MN-COLL {key}={n}\n" for key, n in data.items())
        self.assertEqual(hot.allocation(log), data)
        for bad in (log.replace("frees=12", "frees=11"), log.replace("live=0", "live=1"),
                    log + "MN-COLL allocs=12\n"):
            with self.assertRaisesRegex(ValueError, "invalid runtime"):
                hot.allocation(bad)

    def test_sample_accounting(self):
        fake = dict(n=10, own={"mn_coll_move": 3, "ac8.f": 5, "unknown": 2},
                    nearest_auto={"ac8.f": 8, "unknown": 2}, inclusive={"ac8.f": 9})
        with patch.object(hot.profile_gen1, "analyze", return_value=fake):
            result = hot.sample_profile(None, "", {"main": dict(symbol="ac8.f", source="main")})
            self.assertEqual(result["exclusive"], dict(auto=5, runtime=3, unknown=2, support=0))
            self.assertEqual(result["callers"], {"main": 8, "unknown": 2})
            fake["n"] = 11
            with self.assertRaisesRegex(ValueError, "incomplete attribution"):
                hot.sample_profile(None, "", {})


if __name__ == "__main__":
    unittest.main()
