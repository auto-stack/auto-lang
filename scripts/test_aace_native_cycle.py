"""Offline checks only. Explicit integration runs use prepared tools."""
import copy
import time
import unittest
from pathlib import Path

import aace_native_cycle as cycle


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

    def test_interleaved(self):
        trace = [r'30 execve("\x2f\x61", [] <unfinished ...>',
                 "31 write(4, ... <unfinished ...>",
                 "30 <... execve resumed>) = 0", "31 <... write resumed>) = 21"]
        trace.insert(2, "32 ???( <unfinished ...>")
        self.assertEqual(cycle.trace_events(trace), ([Path("/a")], []))
        with self.assertRaisesRegex(ValueError, "incomplete"):
            cycle.trace_events(trace[:-1])
        with self.assertRaisesRegex(ValueError, "exec failed"):
            cycle.trace_events([trace[0], trace[3].replace("= 0", "= -1")])

    def test_first_error(self):
        case = next(c for c in cycle.CASES if c[0] == "arity")
        first = dict(code="source.argument", stage="resolve", location="module=0 span=66..82")
        report = "ERROR source.argument 0 66..82 resolve"
        cycle.rejection(case, {"diagnostics": [first]}, report)
        for key in first:
            wrong = {**first, key: "wrong"}
            with self.assertRaisesRegex(ValueError, "wrong first"):
                cycle.rejection(case, {"diagnostics": [wrong, first]}, report)

    def test_hosted(self):
        abc = b"AVAD\x03\x00\x04\x00"
        request = dict(mode="native_hosted_collections", owner="app.main",
                       mir_schema="auto.mir.av-collections/1",
                       domains=dict(build=cycle.TARGET, host=cycle.TARGET, target=cycle.TARGET,
                                    abi="mn.collections.cell/3", execution="native-hosted-collections"),
                       options=dict(remaining_ms=30000, lang_nonce=1))
        self.assertEqual(cycle.route([(request, abc)], abc, True)["profile"], 4)
        for key, field, wrong in [("domains", "abi", "unknown"), ("options", "lang_nonce", 0),
                                  ("options", "remaining_ms", 180000)]:
            other = copy.deepcopy(request)
            other[key][field] = wrong
            with self.assertRaisesRegex(ValueError, "route"):
                cycle.route([(other, abc)], abc, True)
        with self.assertRaisesRegex(ValueError, "wrong ABC"):
            cycle.route([(request, abc)], abc + b"x", True)


if __name__ == "__main__":
    unittest.main()
