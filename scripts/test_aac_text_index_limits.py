#!/usr/bin/env python3
"""Fast checks for the PLAN-1540 Auto probe generator, without any tool builds."""
import sys
import time
import unittest

if __package__:
    from . import aac_text_index_limits as limits
else:
    import aac_text_index_limits as limits


class LimitProbe(unittest.TestCase):
    def setUp(self):
        self.start = time.monotonic_ns()
        aac = limits.recovery.REPO_ROOT / "aac"
        self.abc = (aac / "mir/base_abc.at").read_text()
        self.deps = [(aac / name).read_text() for name in
                     ("support/paged.at", "semantics/binding.at", "mir/base_ir.at")]

    def tearDown(self):
        elapsed = time.monotonic_ns() - self.start
        print(f"{self.id()} {elapsed / 1e9:.9f}s", file=sys.stderr)
        self.assertLessEqual(elapsed, limits.controls.LIMIT_NS)

    def test_guard_inputs_and_actual_text_loop(self):
        src = limits.probe_source(self.abc, *self.deps)
        self.assertIn("paged_len(out) > 8388608 - 1032 || !account(fuel, deadline, 0)", src)
        self.assertIn("paged_len(out) > 8388608 - paged_len(sidecar) - 12 || !account(fuel, deadline, paged_len(sidecar))", src)
        self.assertIn("types + constants + count > 65536", src)
        trigger = self.abc.index("        write_const(out, exact, at)")
        first = self.abc.index("    }\n", trigger) + len("    }\n")
        self.assertIn(self.abc[first:self.abc.index("    var sidecar = paged_new()", first)], src)
        self.assertEqual(src.count("let ordinal = "), 1)
        self.assertIn(next(line.strip() for line in self.abc.splitlines()
                           if "let ordinal = " in line), src)
        self.assertIn("if (mono_ms() >= deadline) { return false }", src)
        self.assertEqual(src.count("fn bind_budget("), 1)
        self.assertNotIn("fn bind_arguments(", src)

    def test_unknown_or_ambiguous_source_rejected(self):
        for key in ("types + constants + count > 65536", "8388608 - 1032",
                    "8388608 - paged_len(sidecar) - 12", "write_text_const(out, texts, at)",
                    "let ordinal = "):
            with self.assertRaises(ValueError, msg=key):
                limits.probe_source(self.abc.replace(key, "changed"), *self.deps)
        with self.assertRaises(ValueError):
            limits.probe_source(self.abc + self.abc, *self.deps)

    def test_helper_boundaries(self):
        inline = "pub fn first() int { return 0 }"
        multi = "fn second() int {\n    return 42\n}"
        text = inline + "\n" + multi
        self.assertEqual(limits.functions(text, "first"), inline)
        self.assertEqual(limits.functions(text, "second"), multi)
        with self.assertRaises(ValueError):
            limits.functions(text + "\n" + multi, "second")


if __name__ == "__main__":
    unittest.main()
