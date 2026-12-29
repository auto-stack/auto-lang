"""Offline controls for hosted Bridge intervals and the text gap diagnostic."""
import json
import time
import unittest
from unittest.mock import patch

import aace_bridge_witness as witness


def calls():
    return [[op, key, i] for i, (op, key) in enumerate(witness.expected_calls(witness.HOSTED), 1)]


def response(*, swap=False, corrupt=False, size=1, extra=b""):
    blake3 = witness.cycle.recovery.b4_verify.blake3_hash
    names = ["ac8.test", "_start", "mn-lang-exit-shim-elf", "ac_start"]
    if swap:
        names[1], names[2] = names[2], names[1]
    parts = [dict(symbol=name, len=1, hash=list(blake3(bytes([i])))) for i, name in enumerate(names)]
    parts[-1]["len"] = size
    outcome = dict(status="objects", runtime="collections", entry=names[0],
                   units=parts[:-1], wrapper=parts[-1])
    meta = json.dumps(dict(outcome=outcome)).encode()
    data = (b"\x01\x00" if corrupt else b"\x00\x01") + b"\x02\x03" + extra
    lengths = len(meta).to_bytes(4, "little") + len(data).to_bytes(4, "little")
    return b"AR01" + lengths + blake3(lengths + meta + data) + meta + data


class Controls(unittest.TestCase):
    def run(self, result=None):
        start = time.monotonic_ns()
        try:
            return super().run(result)
        finally:
            print(f"{self.id()} {(time.monotonic_ns() - start)/1e9:.9f}s")

    def test_no_overlap(self):
        events = calls()
        spans = witness.intervals(events)
        self.assertEqual(len(events), 78)
        self.assertEqual(len(spans), 42)
        self.assertEqual(sum(r["self_cpu_ns"] for r in spans), 77)
        self.assertEqual(spans[-1]["total_cpu_ns"], 77)
        self.assertEqual([(r["owner"], r["total_cpu_ns"], r["self_cpu_ns"]) for r in spans
                          if r["stage"] == "builder"],
                         [("emit", 3, 1), ("exit_shim", 3, 1), ("wrapper", 3, 1)])
        self.assertEqual([r["parent"] for r in spans if r["stage"] == "layout"], ["admit", "emit"])

    def test_missing_or_wrong_return(self):
        events = calls()
        for damaged in (events[:-1], events[:2] + events[3:], events + events):
            with self.assertRaisesRegex(ValueError, "call sequence"):
                witness.intervals(damaged)
        events[2][1] = "execute"
        with self.assertRaisesRegex(ValueError, "call sequence"):
            witness.intervals(events)

    def test_out_of_bounds(self):
        for at in (-1, 2, 5, True):
            events = calls()
            events[2][2] = at
            with self.assertRaises(ValueError):
                witness.intervals(events)

    def test_wrong_pid_and_impossible_cpu(self):
        child = dict(pid=7, exe="worker", start_tick=10, events=calls())
        log = "[Inferior 1 (process 7) exited normally]\n"
        self.assertEqual(len(witness.check_child(child, "worker", log, 100)), 42)
        with self.assertRaisesRegex(ValueError, "debugger child"):
            witness.check_child(dict(child, pid=8), "worker", log, 100)
        with self.assertRaisesRegex(ValueError, "outside"):
            witness.check_child(child, "worker", log, 70)

    def test_missing_symbol(self):
        with patch.object(witness.subprocess, "check_output", return_value=""):
            with self.assertRaisesRegex(ValueError, "missing"):
                witness.addresses("worker")

    def test_text_only(self):
        text = "ac.runtime.text.v1"

        def request(profile=3, caps=(text,), requested=()):
            raw = [c.encode() for c in caps]
            abc = (b"AVAD" + bytes(2) + profile.to_bytes(2, "little") + bytes(24)
                   + len(raw).to_bytes(2, "little")
                   + b"".join(len(c).to_bytes(2, "little") + c for c in raw))
            meta = json.dumps(dict(capabilities=requested, options=dict(remaining_ms=30000))).encode()
            lengths = len(meta).to_bytes(4, "little") + len(abc).to_bytes(4, "little")
            return b"AQ01" + lengths + witness.cycle.recovery.b4_verify._aq01_body_hash(meta, abc) + meta + abc

        original = request()
        changed = witness.text_request(original)
        meta, abc = witness.cycle.bridge_frame(changed, b"AQ01")
        self.assertEqual(abc, witness.cycle.bridge_frame(original, b"AQ01")[1])
        self.assertEqual(meta, dict(capabilities=[text], options=dict(remaining_ms=30000)))
        for wrong in (request(4), request(caps=()), request(caps=(text, "other")),
                      request(requested=(text,)), original[:-1]):
            with self.assertRaises(ValueError):
                witness.text_request(wrong)

    def test_wrong_object(self):
        valid = response()
        self.assertEqual(len(witness.match_response(valid, valid)), 4)
        with self.assertRaisesRegex(ValueError, "response changed"):
            witness.match_response(response(swap=True), valid)
        for kwargs in (dict(swap=True), dict(corrupt=True), dict(size=2), dict(size=-1),
                       dict(size=0), dict(size=True), dict(extra=b"!")):
            damaged = response(**kwargs)
            with self.subTest(kwargs=kwargs), self.assertRaises(ValueError):
                witness.match_response(damaged, damaged)


if __name__ == "__main__":
    unittest.main()
