#!/usr/bin/env python3
"""Fast unit tests (<= 10.000s, ZERO implicit builds) for PLAN-1510 (M8 A4):
  - `m8.aace-sdk/1` manifest schema, canonical digest & positive fixture validation;
  - Relative path hygiene (rejects absolute paths, `..` traversal, Windows backslashes);
  - Symlink rejection inside SDK root;
  - Missing core tool & tampered file/manifest digest fail-closed rejection;
  - Wrong target (`x86_64-unknown-linux-gnu` and `EM_X86_64` ELF / `.a` archive) rejection;
  - Non-static pure-Auto ELF (`PT_INTERP` / `PT_DYNAMIC`) rejection;
  - RACE / AACE cache namespace collision rejection;
  - `build_sdk` fail-closed `PREPARATION_REQUIRED` when any prepared binary is missing (zero implicit compile);
  - Live `docs/guides/m8-aace-cli-and-sdk.md` consistency check.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
import struct
import sys
import tempfile
from time import monotonic
import unittest
from unittest.mock import patch

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m8_sdk_package as sdk_pkg  # noqa: E402

WALL_LIMIT_SECONDS = 10.000

REQUIRED_GUIDE_TOKENS = (
    "m8.aace-sdk/1",
    "m8-aace-cli",
    "--ace-impl=auto",
    "RACE",
    "aarch64-unknown-linux-gnu",
    "generated-auto-av",
    "check",
    "run",
    "build",
    "emit-rust",
    "gen-frontend",
    "race_invocations",
    "project_rs_invocations",
    "aace_invocations",
    "m8_sdk_package.py",
    "test_m8_sdk_package.py",
    "m8_isolation_audit.py",
    "aace-module-dependencies.py",
    "--check-m8-isolation",
    "AaceCacheNamespace",
    "EM_X86_64",
    "v1",
    "v2",
)


def _make_elf64(machine: int, with_interp: bool = False, with_dynamic: bool = False) -> bytes:
    ph_types = [1]  # PT_LOAD
    if with_interp:
        ph_types.append(3)  # PT_INTERP
    if with_dynamic:
        ph_types.append(2)  # PT_DYNAMIC
    ph_size = 56
    buf = bytearray(64 + len(ph_types) * ph_size)
    buf[0:4] = b"\x7fELF"
    buf[4] = 2  # ELF64
    buf[5] = 1  # LE
    buf[6] = 1  # EV_CURRENT
    struct.pack_into("<HH", buf, 16, 2, machine)
    struct.pack_into("<Q", buf, 32, 64)
    struct.pack_into("<HHH", buf, 52, 64, ph_size, len(ph_types))
    for i, pt in enumerate(ph_types):
        struct.pack_into("<I", buf, 64 + i * ph_size, pt)
    return bytes(buf)


def _make_pe(machine: int = 0x8664) -> bytes:
    data = bytearray(1024)
    data[:2] = b"MZ"
    struct.pack_into("<I", data, 60, 128)
    struct.pack_into("<4sHH12xHH", data, 128, b"PE\0\0", machine, 1, 240, 2)
    struct.pack_into("<H14xI", data, 152, 0x20B, 0x1000)
    struct.pack_into("<III12xI", data, 152+240+12, 0x1000, 512, 512, 0x60000020)
    return bytes(data)


def _make_coff(machine: int = 0x8664) -> bytes:
    return struct.pack("<HH56x", machine, 1)


def _make_ar(member_name: str, body: bytes) -> bytes:
    hdr = f"{member_name:<16}{0:<12}{0:<6}{0:<6}{100644:<8}{len(body):<10}`\n".encode("ascii")
    pad = b"\n" if len(body) % 2 == 1 else b""
    return b"!<arch>\n" + hdr + body + pad


def _write_sdk_file(
    root: Path,
    rel: str,
    data: bytes,
    executable: bool = False,
    elf_machine: str | None = None,
    static_elf: bool | None = None,
) -> dict:
    full = root / rel
    full.parent.mkdir(parents=True, exist_ok=True)
    full.write_bytes(data)
    entry = {
        "rel_path": rel,
        "sha256": sdk_pkg.sha256_bytes(data),
        "size_bytes": len(data),
        "executable": executable,
    }
    if elf_machine is not None:
        entry["elf_machine"] = elf_machine
    if static_elf is not None:
        entry["static_elf"] = static_elf
    return entry


def _create_fixture_sdk(root: Path, version: str = "0.6.0-m8.1") -> dict:
    arm_static = _make_elf64(sdk_pkg.ELF_MACHINE_AARCH64, False, False)
    arm_dyn = _make_elf64(sdk_pkg.ELF_MACHINE_AARCH64, True, True)
    arm_ar = _make_ar("coll.o", arm_static)

    tools = {
        "aac": _write_sdk_file(root, "bin/aac1053-compile.exe", arm_static, True, "EM_AARCH64", True),
        "ace_aac_bridge": _write_sdk_file(root, "bin/ace-aac-bridge.exe", arm_dyn, True, "EM_AARCH64", False),
        "aav": _write_sdk_file(root, "bin/aav", arm_static, True, "EM_AARCH64", True),
        "aa2r": _write_sdk_file(root, "bin/aa2r", arm_static, True, "EM_AARCH64", True),
        "auto_parser_auto": _write_sdk_file(root, "bin/auto-parser-auto.elf", arm_static, True, "EM_AARCH64", True),
    }
    frontend_files = [
        _write_sdk_file(root, "frontend/aac/aace_frontend_rt.at", b"pub fn page_elems() int { return 256 }\n")
    ]
    stdlib_files = [
        _write_sdk_file(root, "stdlib/std/math.at", b"pub fn id(x int) int { return x }\n")
    ]
    runtime_archives = [
        _write_sdk_file(root, "lib/runtime-dev/libace_collections_runtime.a", arm_ar, False, "EM_AARCH64")
    ]
    grammar_files = [
        _write_sdk_file(root, "grammars/auto-source.at", b'grammar(name: "auto-source") {}\n')
    ]
    manifest = {
        "schema": sdk_pkg.SDK_MANIFEST_SCHEMA,
        "sdk_version": version,
        "sdk_digest": "",
        "target_triple": sdk_pkg.TARGET_TRIPLE,
        "frontend_mode": sdk_pkg.FRONTEND_MODE,
        "frontend_profile": "aac",
        "frontend_digest": sdk_pkg.aggregate_entries_sha256(frontend_files),
        "stdlib_digest": sdk_pkg.aggregate_entries_sha256(stdlib_files),
        "handwritten_syntax_files": 0,
        "race_crates_count": 0,
        "default_product_impl": sdk_pkg.DEFAULT_PRODUCT_IMPL,
        "tools": tools,
        "frontend_files": frontend_files,
        "stdlib_files": stdlib_files,
        "runtime_archives": runtime_archives,
        "grammar_files": grammar_files,
        "cache_isolation": {
            "ace_impl": "auto",
            "shared_with_race": False,
            "aace_cache_namespace_prefix": "cache/aace/aarch64-unknown-linux-gnu",
            "race_cache_namespace": "cache/race/aarch64-unknown-linux-gnu",
        },
    }
    manifest["sdk_digest"] = sdk_pkg.compute_sdk_digest(manifest)
    (root / sdk_pkg.SDK_MANIFEST_FILENAME).write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    return manifest


class TestM8SdkPackage(unittest.TestCase):
    def test_windows_pe_and_coff_require_real_target_and_valid_layout(self) -> None:
        self.assertTrue(sdk_pkg.inspect_pe_x64(_make_pe())["valid"])
        self.assertFalse(sdk_pkg.inspect_pe_x64(_make_pe()[:-1])["valid"])
        self.assertEqual(sdk_pkg.inspect_pe_x64(_make_pe(0xAA64))["code"], "aace.sdk/wrong-target")
        ar = _make_ar("foo.obj", _make_coff())
        self.assertTrue(sdk_pkg.inspect_coff_archive(ar)["valid"])
        self.assertFalse(sdk_pkg.inspect_coff_archive(ar[:-1])["valid"])
        self.assertFalse(sdk_pkg.inspect_coff_archive(_make_ar("/", b"index"))["valid"])
        mixed = ar + _make_ar("bad.obj", _make_coff(0xAA64))[8:]
        self.assertEqual(sdk_pkg.inspect_coff_archive(mixed)["code"], "aace.sdk/wrong-target")
        with tempfile.TemporaryDirectory() as td:
            root = Path(td) / "sdk"
            _create_fixture_sdk(root)
            val = sdk_pkg.validate_sdk_dir(root, sdk_pkg.WINDOWS_TARGET)
            self.assertFalse(val["valid"])
            self.assertIn("aace.sdk/wrong-target", {e["code"] for e in val["errors"]})

    def test_guest_elf_and_archives_cannot_be_used_for_windows_or_spark(self) -> None:
        archive = sdk_pkg._make_minimal_x86_64_ar()
        self.assertTrue(sdk_pkg.inspect_archive_bytes(archive, sdk_pkg.ELF_MACHINE_X86_64)["matches_target"])
        self.assertFalse(sdk_pkg.inspect_archive_bytes(archive)["matches_target"])
        self.assertEqual(sdk_pkg.inspect_coff_archive(archive)["code"], "aace.sdk/wrong-target")
        mixed = archive + _make_ar("wrong.o", _make_elf64(sdk_pkg.ELF_MACHINE_AARCH64, False, False))[8:]
        self.assertFalse(sdk_pkg.inspect_archive_bytes(mixed, sdk_pkg.ELF_MACHINE_X86_64)["matches_target"])
        self.assertFalse(sdk_pkg.inspect_archive_bytes(archive + b"x", sdk_pkg.ELF_MACHINE_X86_64)["valid_archive"])

    def test_01_valid_fixture_sdk_passes(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td) / "sdk"
            manifest = _create_fixture_sdk(root)
            res = sdk_pkg.validate_sdk_dir(root)
            self.assertTrue(res["valid"], res["errors"])
            self.assertEqual(res["sdk_digest"], manifest["sdk_digest"])

    def test_02_rejects_absolute_and_traversal_paths(self) -> None:
        self.assertIn("absolute-path-forbidden", sdk_pkg.validate_relative_clean_path("/etc/passwd", "x") or "")
        self.assertIn("absolute-path-forbidden", sdk_pkg.validate_relative_clean_path("C:/tools/aav", "x") or "")
        self.assertIn("path-traversal-forbidden", sdk_pkg.validate_relative_clean_path("../aav", "x") or "")
        self.assertIn("path-traversal-forbidden", sdk_pkg.validate_relative_clean_path("bin/../aav", "x") or "")
        self.assertIsNone(sdk_pkg.validate_relative_clean_path("bin/aav", "x"))

        with tempfile.TemporaryDirectory() as td:
            root = Path(td) / "sdk"
            manifest = _create_fixture_sdk(root)
            manifest["tools"]["aav"]["rel_path"] = "/bin/aav"
            manifest["sdk_digest"] = sdk_pkg.compute_sdk_digest(manifest)
            (root / sdk_pkg.SDK_MANIFEST_FILENAME).write_text(json.dumps(manifest, indent=2), encoding="utf-8")
            res = sdk_pkg.validate_sdk_dir(root)
            self.assertFalse(res["valid"])
            self.assertTrue(any(e["code"] == "aace.sdk/absolute-path-forbidden" for e in res["errors"]))

    def test_03_rejects_symlinks_inside_sdk(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td) / "sdk"
            _create_fixture_sdk(root)
            if os.name == "nt":
                # No Windows junctions or symlinks in test trees. Exercise the
                # same gate with an injected reparse-point observation.
                with patch.object(sdk_pkg, "is_link", side_effect=lambda p: p == root / "bin"):
                    res = sdk_pkg.validate_sdk_dir(root)
            else:
                os.symlink(root / "bin/aav", root / "bin/aav-sym")
                res = sdk_pkg.validate_sdk_dir(root)
            self.assertFalse(res["valid"])
            self.assertTrue(any(e["code"] == "aace.sdk/symlink-forbidden" for e in res["errors"]))

    def test_04_rejects_missing_tool_and_tampered_file(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root1 = Path(td) / "sdk1"
            _create_fixture_sdk(root1)
            (root1 / "bin/aa2r").unlink()
            res1 = sdk_pkg.validate_sdk_dir(root1)
            self.assertFalse(res1["valid"])
            self.assertTrue(any(e["code"] == "aace.sdk/missing-file" for e in res1["errors"]))

            root2 = Path(td) / "sdk2"
            _create_fixture_sdk(root2)
            aav = root2 / "bin/aav"
            raw = bytearray(aav.read_bytes())
            raw[-1] ^= 0xFF
            aav.write_bytes(bytes(raw))
            res2 = sdk_pkg.validate_sdk_dir(root2)
            self.assertFalse(res2["valid"])
            self.assertTrue(any(e["code"] == "aace.sdk/digest-mismatch" for e in res2["errors"]))

    def test_05_rejects_wrong_target_manifest_and_x86_64_archive(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            # 1. Wrong target_triple
            root1 = Path(td) / "sdk1"
            m1 = _create_fixture_sdk(root1)
            m1["target_triple"] = "x86_64-unknown-linux-gnu"
            m1["sdk_digest"] = sdk_pkg.compute_sdk_digest(m1)
            (root1 / sdk_pkg.SDK_MANIFEST_FILENAME).write_text(json.dumps(m1, indent=2), encoding="utf-8")
            res1 = sdk_pkg.validate_sdk_dir(root1)
            self.assertFalse(res1["valid"])
            self.assertTrue(any(e["code"] == "aace.sdk/wrong-target" for e in res1["errors"]))

            # 2. EM_X86_64 object inside runtime archive (even with valid SHA!)
            root2 = Path(td) / "sdk2"
            m2 = _create_fixture_sdk(root2)
            x64_ar = _make_ar("bad.o", _make_elf64(sdk_pkg.ELF_MACHINE_X86_64, False, False))
            m2["runtime_archives"] = [
                _write_sdk_file(root2, "lib/runtime-dev/libace_collections_runtime.a", x64_ar, False, "EM_X86_64")
            ]
            m2["sdk_digest"] = sdk_pkg.compute_sdk_digest(m2)
            (root2 / sdk_pkg.SDK_MANIFEST_FILENAME).write_text(json.dumps(m2, indent=2), encoding="utf-8")
            res2 = sdk_pkg.validate_sdk_dir(root2)
            self.assertFalse(res2["valid"])
            self.assertTrue(any(e["code"] == "aace.sdk/wrong-target" for e in res2["errors"]))

    def test_06_rejects_non_static_pure_auto_tool(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td) / "sdk"
            m = _create_fixture_sdk(root)
            dyn_elf = _make_elf64(sdk_pkg.ELF_MACHINE_AARCH64, with_interp=True, with_dynamic=True)
            m["tools"]["aav"] = _write_sdk_file(root, "bin/aav", dyn_elf, True, "EM_AARCH64", True)
            m["sdk_digest"] = sdk_pkg.compute_sdk_digest(m)
            (root / sdk_pkg.SDK_MANIFEST_FILENAME).write_text(json.dumps(m, indent=2), encoding="utf-8")
            res = sdk_pkg.validate_sdk_dir(root)
            self.assertFalse(res["valid"])
            self.assertTrue(any(e["code"] == "aace.sdk/non-static-elf" for e in res["errors"]))

    def test_07_rejects_cache_collision_and_policy_violation(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td) / "sdk"
            m = _create_fixture_sdk(root)
            m["cache_isolation"]["aace_cache_namespace_prefix"] = "cache/race/aarch64-unknown-linux-gnu/sub"
            m["handwritten_syntax_files"] = 1
            m["default_product_impl"] = "AACE"
            m["sdk_digest"] = sdk_pkg.compute_sdk_digest(m)
            (root / sdk_pkg.SDK_MANIFEST_FILENAME).write_text(json.dumps(m, indent=2), encoding="utf-8")
            res = sdk_pkg.validate_sdk_dir(root)
            self.assertFalse(res["valid"])
            codes = {e["code"] for e in res["errors"]}
            self.assertIn("aace.cache/race-collision", codes)
            self.assertIn("aace.sdk/handwritten-syntax-forbidden", codes)
            self.assertIn("aace.sdk/policy-violation", codes)

    def test_08_build_sdk_fails_closed_without_implicit_compilation(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            missing = Path(td) / "missing"
            with self.assertRaises(FileNotFoundError) as ctx:
                sdk_pkg.build_sdk(
                    out_dir=Path(td) / "out",
                    aac_bin=missing / "aac",
                    bridge_bin=missing / "bridge",
                    aav_bin=missing / "aav",
                    aa2r_bin=missing / "aa2r",
                    apa_bin=missing / "apa",
                    runtime_dir=missing / "rt",
                )
            self.assertIn("PREPARATION_REQUIRED", str(ctx.exception))

    def test_09_guide_doc_consistency(self) -> None:
        guide = REPO_ROOT / "docs/guides/m8-aace-cli-and-sdk.md"
        self.assertTrue(guide.is_file(), f"missing guide: {guide}")
        text = guide.read_text(encoding="utf-8")
        missing = [tok for tok in REQUIRED_GUIDE_TOKENS if tok not in text]
        self.assertEqual(missing, [], f"guide missing tokens: {missing}")


def main() -> int:
    t0 = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(TestM8SdkPackage)
    runner = unittest.TextTestRunner(verbosity=2)
    result = runner.run(suite)
    elapsed = monotonic() - t0
    print(f"\n[test_m8_sdk_package] elapsed={elapsed:.3f}s limit={WALL_LIMIT_SECONDS:.3f}s")
    if elapsed > WALL_LIMIT_SECONDS:
        print(f"ERROR: test_m8_sdk_package exceeded wall budget ({elapsed:.3f}s > {WALL_LIMIT_SECONDS:.3f}s)")
        return 1
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())
