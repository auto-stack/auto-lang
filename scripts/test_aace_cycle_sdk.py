"""Offline PLAN-1520 SDK preflight checks. No compiler or project builds."""
import copy
from pathlib import Path
import tempfile
import time
import unittest

import aace_cycle_sdk as sdk


class SdkInputs(unittest.TestCase):
    def run(self, result=None):
        start = time.monotonic_ns()
        try:
            return super().run(result)
        finally:
            print(f"{self.id()} {(time.monotonic_ns() - start) / 1e9:.9f}s")

    def test_disjoint_fresh_sdk(self):
        with tempfile.TemporaryDirectory() as tmp:
            scope = Path(tmp) / "plan-1520"
            generation = scope / "run/compiler-2"
            generation.mkdir(parents=True)
            scratch = scope / "temp"
            scratch.mkdir()
            good = scope / "prep"
            self.assertEqual(sdk.check_paths(scope, scratch, generation, good), 2)
            for bad in [generation, generation.parent / "sdk", scratch / "sdk",
                        scope / "../bad", scope.parent / "bad"]:
                with self.assertRaises(ValueError):
                    sdk.check_paths(scope, scratch, generation, bad)
            boot = generation.with_name("boot-1")
            boot.mkdir()
            with self.assertRaisesRegex(ValueError, "expected compiler"):
                sdk.check_paths(scope, scratch, boot, good)
            good.mkdir()
            with self.assertRaisesRegex(ValueError, "existing"):
                sdk.check_paths(scope, scratch, generation, good)

    def test_sdk_producers(self):
        images = {name: sdk.cycle.digest(name.encode()) for name in sdk.package.ALL_TOOL_KEYS}
        files = {name: sdk.cycle.digest(name.encode()) for name in sdk.package.GENERATED_FRONTEND_FILES}
        records = [{"rel_path": "frontend/aac/" + filename, "sha256": sha}
                   for filename, sha in files.items()]
        manifest = dict(tools={k: {"sha256": v} for k, v in images.items()},
                        frontend_files=records, frontend_digest=sdk.package.aggregate_entries_sha256(records))
        frontend = dict(aggregate_sha256=manifest["frontend_digest"], modules_sha256=files)
        sdk.check_images(manifest, images, frontend)
        for key in images:
            other = copy.deepcopy(manifest)
            other["tools"][key]["sha256"] = "0" * 64
            with self.assertRaisesRegex(ValueError, "tool digest"):
                sdk.check_images(other, images, frontend)
        for key in ("frontend_digest", "frontend_files"):
            other = copy.deepcopy(manifest)
            if key == "frontend_digest":
                other[key] = "0" * 64
            else:
                other[key][0]["sha256"] = "0" * 64
            with self.assertRaisesRegex(ValueError, "generator output"):
                sdk.check_images(other, images, frontend)

    def test_aav_inventory(self):
        files = {str(p.relative_to(sdk.REPO)): sdk.sha(p) for p in (sdk.REPO / "aav").rglob("*.at")}
        driver = "aav/driver/aav_main.at"
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp) / "good"
            modules = sdk.materialize_aav(src, files)
            self.assertEqual(modules[0], "main")
            self.assertEqual(sdk.sha(src / "main.at"), files[driver])
            self.assertIn("std/bytes", modules)
            self.assertEqual(len([m for m in modules if not m.startswith("std/")]), 7)
            with self.assertRaisesRegex(ValueError, "source mismatch"):
                sdk.materialize_aav(Path(tmp) / "bad", {**files, driver: "0" * 64})
            files.pop("aav/host/age_session.at")
            with self.assertRaisesRegex(ValueError, "module closure"):
                sdk.materialize_aav(Path(tmp) / "missing", files)


if __name__ == "__main__":
    unittest.main()
