#!/usr/bin/env python3
"""Offline unit & negative-control suite for scripts/aunix_cross.py (PLAN-1386)."""

from __future__ import annotations

import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import unittest

SCRIPTS_DIR = Path(__file__).resolve().parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import aunix_cross as ac


def _make_minimal_elf64(*, e_type: int, e_machine: int) -> bytes:
    """Build a minimal 64-byte ELF64 little-endian header."""
    e_ident = b"\x7fELF" + bytes([2, 1, 1, 0]) + b"\x00" * 8
    return e_ident + struct.pack(
        "<HHIQQQIHHHHHH",
        e_type,
        e_machine,
        1,   # e_version
        0,   # e_entry
        0,   # e_phoff
        0,   # e_shoff
        0,   # e_flags
        64,  # e_ehsize
        56,  # e_phentsize
        0,   # e_phnum
        64,  # e_shentsize
        0,   # e_shnum
        0,   # e_shstrndx
    )


def _make_ar_archive(members: list[tuple[str, bytes]]) -> bytes:
    """Build a valid GNU ar archive from (name, payload) pairs."""
    chunks = [b"!<arch>\n"]
    for name, payload in members:
        header_name = f"{name}/".ljust(16, " ").encode("ascii")[:16]
        hdr = (
            header_name
            + b"0           "  # mtime (12)
            + b"0     "        # uid (6)
            + b"0     "        # gid (6)
            + b"100644  "      # mode (8)
            + f"{len(payload):<10}".encode("ascii")
            + b"`\n"
        )
        assert len(hdr) == 60
        chunks.append(hdr)
        chunks.append(payload)
        if len(payload) % 2 == 1:
            chunks.append(b"\n")
    return b"".join(chunks)


def _compile_native_dummy_zig(dst: Path, *, version: str = "0.14.1") -> Path:
    """Compile a native AArch64 dummy binary returning `zig version` using host cc."""
    dst.parent.mkdir(parents=True, exist_ok=True)
    src = dst.parent / "dummy_zig.c"
    src.write_text(
        f'#include <stdio.h>\n'
        f'#include <string.h>\n'
        f'int main(int argc, char** argv) {{\n'
        f'    if (argc >= 2 && strcmp(argv[1], "version") == 0) {{\n'
        f'        printf("{version}\\n");\n'
        f'        return 0;\n'
        f'    }}\n'
        f'    return 0;\n'
        f'}}\n',
        encoding="utf-8",
    )
    cc = shutil.which("cc") or shutil.which("gcc")
    assert cc, "Host C compiler (cc/gcc) required for native ELF test helper"
    subprocess.run([cc, str(src), "-o", str(dst)], check=True)
    dst.chmod(0o755)
    return dst


def _create_fake_rustc_with_x86_stdlib(root: Path, *, include_target_stdlib: bool = True) -> tuple[Path, Path]:
    """Create a native executable rustc wrapper (using host rustc -vV except target-libdir)."""
    sysroot = root / "fake-rust-sysroot"
    target_libdir = sysroot / "lib" / "rustlib" / ac.RUST_TARGET / "lib"
    if include_target_stdlib:
        target_libdir.mkdir(parents=True, exist_ok=True)
        (target_libdir / "libcore-test1386.rlib").write_bytes(b"!<arch>\n")
    real_rustc = shutil.which("rustc")
    real_cargo = shutil.which("cargo")
    assert real_rustc and real_cargo
    wrapper_rustc = root / "bin" / "rustc"
    wrapper_rustc.parent.mkdir(parents=True, exist_ok=True)
    wrapper_rustc.write_text(
        f'#!/bin/sh\n'
        f'if [ "${{1:-}}" = "--print" ] && [ "${{2:-}}" = "sysroot" ]; then\n'
        f'  printf "%s\\n" "{sysroot}"\n'
        f'  exit 0\n'
        f'fi\n'
        f'if [ "${{1:-}}" = "--print" ] && [ "${{2:-}}" = "target-libdir" ]; then\n'
        f'  printf "%s\\n" "{target_libdir}"\n'
        f'  exit 0\n'
        f'fi\n'
        f'exec "{real_rustc}" "$@"\n',
        encoding="utf-8",
    )
    wrapper_rustc.chmod(0o755)
    wrapper_cargo = root / "bin" / "cargo"
    wrapper_cargo.write_text(
        f'#!/bin/sh\nexec "{real_cargo}" "$@"\n',
        encoding="utf-8",
    )
    wrapper_cargo.chmod(0o755)
    return wrapper_rustc, wrapper_cargo


class TestAunixCross(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory(prefix="aunix_cross_test_")
        self.root = Path(self._tmp.name)

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def test_01_configure_and_verify_with_spaces_in_path(self) -> None:
        zig = _compile_native_dummy_zig(self.root / "zig dir with spaces" / "zig")
        rustc, cargo = _create_fake_rustc_with_x86_stdlib(self.root / "rust env", include_target_stdlib=True)
        out_dir = self.root / "out dir with spaces"
        res = ac.configure_toolchain(zig, out_dir, rustc=rustc, cargo=cargo, rustup=None)
        tc_file = Path(res["toolchain_file"])
        self.assertTrue(tc_file.is_file())
        doc = res["descriptor"]
        self.assertEqual(doc["schema_version"], 1)
        self.assertEqual(doc["rust_target"], "x86_64-unknown-linux-gnu")
        self.assertEqual(doc["zig_target"], "x86_64-linux-gnu.2.42")
        self.assertEqual(doc["abi"], "x86_64-unknown-linux-gnu.2.42")
        for _, rel in ac.WRAPPER_SPECS:
            w = out_dir / rel
            self.assertTrue(w.is_file())
            self.assertTrue(os.access(w, os.X_OK))
        ver = ac.verify_toolchain(tc_file, zig, rustc=rustc, cargo=cargo, rustup=None)
        self.assertTrue(ver["verified"])
        self.assertEqual(ver["fingerprint"], doc["fingerprint"])

    def test_02_relocated_configure_preserves_semantic_fingerprint(self) -> None:
        zig = _compile_native_dummy_zig(self.root / "zig")
        rustc, cargo = _create_fake_rustc_with_x86_stdlib(self.root / "rust")
        r1 = ac.configure_toolchain(zig, self.root / "loc_a", rustc=rustc, cargo=cargo, rustup=None)
        r2 = ac.configure_toolchain(zig, self.root / "loc_b", rustc=rustc, cargo=cargo, rustup=None)
        self.assertNotEqual(r1["descriptor"]["metadata"]["out_dir"], r2["descriptor"]["metadata"]["out_dir"])
        self.assertEqual(r1["descriptor"]["fingerprint"], r2["descriptor"]["fingerprint"])

    def test_03_reject_missing_empty_and_unexecutable_zig(self) -> None:
        for bad in ("", self.root / "does-not-exist-zig"):
            with self.assertRaises(ac.CrossToolchainError) as ctx:
                ac.inspect_host_tools(bad)
            self.assertEqual(ctx.exception.stage, "zig")

        nonexec = _compile_native_dummy_zig(self.root / "nonexec_zig")
        nonexec.chmod(0o644)
        with self.assertRaises(ac.CrossToolchainError) as ctx:
            ac.inspect_host_tools(nonexec)
        self.assertEqual(ctx.exception.stage, "zig")

    def test_04_reject_wrong_arch_zig_elf(self) -> None:
        wrong_zig = self.root / "x86_64_zig"
        wrong_zig.write_bytes(_make_minimal_elf64(e_type=3, e_machine=ac.EM_X86_64))
        wrong_zig.chmod(0o755)
        with self.assertRaises(ac.CrossToolchainError) as ctx:
            ac.inspect_host_tools(wrong_zig)
        self.assertEqual(ctx.exception.stage, "zig_arch")
        self.assertIn("x86_64", ctx.exception.detail)

    def test_05_reject_rustc_missing_x86_64_target_stdlib(self) -> None:
        zig = _compile_native_dummy_zig(self.root / "zig")
        rustc, cargo = _create_fake_rustc_with_x86_stdlib(
            self.root / "rust_missing_target",
            include_target_stdlib=False,
        )
        with self.assertRaises(ac.CrossToolchainError) as ctx:
            ac.inspect_host_tools(zig, rustc=rustc, cargo=cargo, rustup=None)
        self.assertEqual(ctx.exception.stage, "rust_target")
        self.assertIn("x86_64-unknown-linux-gnu", ctx.exception.detail)

    def test_06_verify_rejects_tampered_wrapper_and_different_zig(self) -> None:
        zig1 = _compile_native_dummy_zig(self.root / "zig1", version="0.14.1")
        zig2 = _compile_native_dummy_zig(self.root / "zig2", version="0.14.1")
        rustc, cargo = _create_fake_rustc_with_x86_stdlib(self.root / "rust")
        out_dir = self.root / "tc"
        res = ac.configure_toolchain(zig1, out_dir, rustc=rustc, cargo=cargo, rustup=None)
        tc_file = Path(res["toolchain_file"])

        # Passing different zig binary fails immediately
        with self.assertRaises(ac.CrossToolchainError):
            ac.verify_toolchain(tc_file, zig2, rustc=rustc, cargo=cargo, rustup=None)

        # Tampering wrapper fails with wrapper_tampered
        wrapper_cc = out_dir / "bin" / "zig-cc"
        orig = wrapper_cc.read_bytes()
        wrapper_cc.write_bytes(orig + b"\n# tampered\n")
        with self.assertRaises(ac.CrossToolchainError) as ctx:
            ac.verify_toolchain(tc_file, zig1, rustc=rustc, cargo=cargo, rustup=None)
        self.assertEqual(ctx.exception.stage, "wrapper_tampered")

    def test_07_verify_rejects_unknown_schema_forbidden_commands_and_traversal(self) -> None:
        zig = _compile_native_dummy_zig(self.root / "zig")
        rustc, cargo = _create_fake_rustc_with_x86_stdlib(self.root / "rust")
        out_dir = self.root / "tc_schema"
        res = ac.configure_toolchain(zig, out_dir, rustc=rustc, cargo=cargo, rustup=None)
        tc_file = Path(res["toolchain_file"])

        import json
        base_doc = json.loads(tc_file.read_text(encoding="utf-8"))

        bad_schema = dict(base_doc, schema_version=99)
        tc_file.write_text(json.dumps(bad_schema), encoding="utf-8")
        with self.assertRaises(ac.CrossToolchainError) as ctx:
            ac.verify_toolchain(tc_file, zig, rustc=rustc, cargo=cargo, rustup=None)
        self.assertEqual(ctx.exception.stage, "schema")

        bad_cmd = dict(base_doc)
        bad_cmd["linker"] = dict(base_doc["linker"], command="rm -rf /")
        tc_file.write_text(json.dumps(bad_cmd), encoding="utf-8")
        with self.assertRaises(ac.CrossToolchainError) as ctx:
            ac.verify_toolchain(tc_file, zig, rustc=rustc, cargo=cargo, rustup=None)
        self.assertEqual(ctx.exception.stage, "schema")

        bad_rel = dict(base_doc)
        bad_rel["wrappers"] = dict(base_doc["wrappers"], cc={"relpath": "../evil", "sha256": "0" * 64})
        tc_file.write_text(json.dumps(bad_rel), encoding="utf-8")
        with self.assertRaises(ac.CrossToolchainError):
            ac.verify_toolchain(tc_file, zig, rustc=rustc, cargo=cargo, rustup=None)

    def test_08_target_env_isolates_parent_and_rejects_delta_conflicts(self) -> None:
        zig = _compile_native_dummy_zig(self.root / "zig")
        rustc, cargo = _create_fake_rustc_with_x86_stdlib(self.root / "rust")
        res = ac.configure_toolchain(zig, self.root / "tc_env", rustc=rustc, cargo=cargo, rustup=None)
        tc_file = Path(res["toolchain_file"])

        os_snapshot = dict(os.environ)
        env_bundle = ac.target_env(tc_file, zig, rustc=rustc, cargo=cargo, rustup=None)
        self.assertEqual(dict(os.environ), os_snapshot)

        fake_parent = {
            "PATH": os.environ.get("PATH", ""),
            "CARGO_BUILD_TARGET": "aarch64-unknown-linux-gnu",
            "RUSTFLAGS": "-C target-cpu=native",
            "PKG_CONFIG_PATH": "/usr/lib/aarch64-linux-gnu/pkgconfig",
        }
        merged = ac.merge_env(fake_parent, env_bundle["env"], unset=env_bundle["unset"])
        self.assertNotIn("CARGO_BUILD_TARGET", merged)
        self.assertNotIn("RUSTFLAGS", merged)
        self.assertNotIn("PKG_CONFIG_PATH", merged)
        self.assertEqual(merged["CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER"], env_bundle["linker"])

        with self.assertRaises(ac.CrossEnvConflictError) as ctx:
            ac.merge_env(fake_parent, {"OPENSSL_NO_VENDOR": "1"}, {"OPENSSL_NO_VENDOR": "0"})
        self.assertIn("OPENSSL_NO_VENDOR", ctx.exception.detail)

    def test_09_native_host_binary_runs_while_target_env_is_constructed(self) -> None:
        zig = _compile_native_dummy_zig(self.root / "zig")
        rustc, cargo = _create_fake_rustc_with_x86_stdlib(self.root / "rust")
        res = ac.configure_toolchain(zig, self.root / "tc_host", rustc=rustc, cargo=cargo, rustup=None)
        _ = ac.target_env(res["toolchain_file"], zig, rustc=rustc, cargo=cargo, rustup=None)

        # Compile and run a real native AArch64 Rust binary using host environment.
        host_rs = self.root / "host_probe.rs"
        host_bin = self.root / "host_probe"
        host_rs.write_text(
            'fn main() {\n'
            '    println!("host_arch={}", std::env::consts::ARCH);\n'
            '}\n',
            encoding="utf-8",
        )
        subprocess.run(["rustc", str(host_rs), "-o", str(host_bin)], check=True)
        run_out = subprocess.check_output([str(host_bin)], text=True).strip()
        self.assertEqual(run_out, "host_arch=aarch64")

    def test_10_elf_validator_accepts_x86_64_and_rejects_aarch64(self) -> None:
        x86_bin = self.root / "ok_x86_64"
        arm_bin = self.root / "bad_aarch64"
        x86_bin.write_bytes(_make_minimal_elf64(e_type=3, e_machine=ac.EM_X86_64))
        arm_bin.write_bytes(_make_minimal_elf64(e_type=3, e_machine=ac.EM_AARCH64))

        info = ac.verify_x86_64_elf(x86_bin)
        self.assertEqual(info["arch"], "x86_64")
        with self.assertRaises(ac.CrossToolchainError) as ctx:
            ac.verify_x86_64_elf(arm_bin)
        self.assertEqual(ctx.exception.stage, "elf_arch")

    def test_11_archive_validator_rejects_aarch64_member(self) -> None:
        x86_obj = _make_minimal_elf64(e_type=1, e_machine=ac.EM_X86_64)
        arm_obj = _make_minimal_elf64(e_type=1, e_machine=ac.EM_AARCH64)

        good_ar = self.root / "libgood.a"
        good_ar.write_bytes(_make_ar_archive([("add_c.o", x86_obj), ("add_cpp.o", x86_obj)]))
        members = ac.verify_x86_64_archive(good_ar)
        self.assertEqual(len(members), 2)

        bad_ar = self.root / "libbad.a"
        bad_ar.write_bytes(_make_ar_archive([("add_c.o", x86_obj), ("wrong_arm.o", arm_obj)]))
        with self.assertRaises(ac.CrossToolchainError) as ctx:
            ac.verify_x86_64_archive(bad_ar)
        self.assertEqual(ctx.exception.stage, "archive_arch")
        self.assertIn("wrong_arm.o", ctx.exception.detail)

    def test_12_probe_workspace_generator_variants(self) -> None:
        v19 = ac.generate_probe_workspace(self.root / "probe19", c_value=19)
        self.assertEqual(v19["expected"]["mixed"], "mixed=42")
        self.assertTrue(Path(v19["c_main"]).is_file())
        self.assertTrue(Path(v19["cpp_main"]).is_file())
        self.assertTrue((Path(v19["mixed_dir"]) / "build.rs").is_file())

        v20 = ac.generate_probe_workspace(
            self.root / "probe20",
            c_value=20,
            extra_link_lib="nonexistent_m35_lib",
        )
        self.assertEqual(v20["expected"]["mixed"], "mixed=43")
        build_rs = (Path(v20["mixed_dir"]) / "build.rs").read_text(encoding="utf-8")
        self.assertIn("cargo:rustc-link-lib=nonexistent_m35_lib", build_rs)

    def test_13_cli_configure_and_verify_roundtrip(self) -> None:
        zig = _compile_native_dummy_zig(self.root / "cli zig")
        rustc, cargo = _create_fake_rustc_with_x86_stdlib(self.root / "cli rust")
        out_dir = self.root / "cli out"
        env = dict(os.environ)
        env["PATH"] = f"{rustc.parent}:{env.get('PATH', '')}"

        p1 = subprocess.run(
            [sys.executable, "-B", str(SCRIPTS_DIR / "aunix_cross.py"), "configure", "--zig", str(zig), "--out", str(out_dir)],
            env=env,
            capture_output=True,
            text=True,
        )
        self.assertEqual(p1.returncode, 0, p1.stderr)
        p2 = subprocess.run(
            [sys.executable, "-B", str(SCRIPTS_DIR / "aunix_cross.py"), "verify", "--toolchain", str(out_dir / "toolchain.json"), "--zig", str(zig)],
            env=env,
            capture_output=True,
            text=True,
        )
        self.assertEqual(p2.returncode, 0, p2.stderr)

    def test_14_cli_real_spark_missing_zig_fails_closed(self) -> None:
        out_dir = self.root / "missing_zig_out"
        proc = subprocess.run(
            [
                sys.executable,
                "-B",
                str(SCRIPTS_DIR / "aunix_cross.py"),
                "configure",
                "--zig",
                str(self.root / "absent-zig"),
                "--out",
                str(out_dir),
            ],
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(proc.returncode, 0)
        self.assertIn("[zig]", proc.stderr)
        self.assertFalse((out_dir / "toolchain.json").exists())


if __name__ == "__main__":
    unittest.main()
