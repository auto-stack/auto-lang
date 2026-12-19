#!/usr/bin/env python3
"""M3.5 X1: Spark ARM64 host -> Aunix x86_64 GNU Rust/C/C++ cross toolchain manager.

Provides fail-closed tool inspection, deterministic toolchain descriptors,
POSIX target wrappers, isolated host/target process environments, pure-Python +
readelf ELF64/archive validation, and a controlled 4-sample + mixed C/C++/Rust
probe generator.
"""

from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shlex
import shutil
import struct
import subprocess
import sys

SCHEMA_VERSION = 1
TEMPLATE_VERSION = 1
RUST_TARGET = "x86_64-unknown-linux-gnu"
ZIG_TARGET = "x86_64-linux-gnu.2.42"
PACKAGE_ABI = "x86_64-unknown-linux-gnu.2.42"
MAX_GLIBC_VERSION = (2, 42)

EM_X86_64 = 0x3E
EM_AARCH64 = 0xB7

ELF_MACHINE_NAMES = {
    EM_X86_64: "x86_64",
    EM_AARCH64: "AArch64",
}

ELF_TYPE_NAMES = {
    1: "REL",
    2: "EXEC",
    3: "DYN",
}

CONFLICTING_HOST_ENV_KEYS = (
    "CARGO_BUILD_TARGET",
    "RUSTFLAGS",
    "CARGO_ENCODED_RUSTFLAGS",
    "RUSTC_WRAPPER",
    "RUSTC_WORKSPACE_WRAPPER",
    "CC",
    "CXX",
    "AR",
    "CFLAGS",
    "CXXFLAGS",
    "PKG_CONFIG_PATH",
    "PKG_CONFIG_SYSROOT_DIR",
    "PKG_CONFIG_ALLOW_CROSS",
)

FORBIDDEN_DESCRIPTOR_KEYS = frozenset({"command", "commands", "shell", "exec", "cmd", "script"})
ALLOWED_TOP_LEVEL_KEYS = frozenset(
    {
        "schema_version",
        "template_version",
        "host",
        "host_arch",
        "rust_target",
        "zig_target",
        "abi",
        "rustc",
        "cargo",
        "zig",
        "script_sha256",
        "linker",
        "wrappers",
        "fingerprint",
        "metadata",
    }
)


class CrossToolchainError(RuntimeError):
    """Structured fail-closed error raised during cross-toolchain checks."""

    def __init__(self, stage: str, detail: str) -> None:
        self.stage = stage
        self.detail = detail
        super().__init__(f"[{stage}] {detail}")


class CrossEnvConflictError(CrossToolchainError):
    """Raised when merging incompatible or conflicting environment entries."""

    def __init__(self, detail: str) -> None:
        super().__init__("env_conflict", detail)


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def _expected_host_elf_machine() -> tuple[int, str] | None:
    mach = os.uname().machine.lower()
    if mach in ("aarch64", "arm64"):
        return (EM_AARCH64, "AArch64")
    if mach in ("x86_64", "amd64"):
        return (EM_X86_64, "x86_64")
    return None


def _parse_version_tuple(raw: str) -> tuple[int, ...]:
    return tuple(int(part) for part in raw.split("."))


def inspect_elf(path: Path) -> dict:
    """Inspect an ELF64 little-endian file using Python header parsing + readelf."""
    if not path.exists():
        raise CrossToolchainError("elf", f"ELF file does not exist: {path}")
    if path.is_symlink():
        # Follow resolved path for tool binaries unless caller rejects symlinks elsewhere.
        resolved = path.resolve()
    else:
        resolved = path
    with resolved.open("rb") as fh:
        hdr = fh.read(64)
    if len(hdr) < 20 or hdr[:4] != b"\x7fELF":
        raise CrossToolchainError("elf", f"Not an ELF file: {path}")
    ei_class, ei_data = hdr[4], hdr[5]
    if ei_class != 2 or ei_data != 1:
        raise CrossToolchainError(
            "elf",
            f"Unsupported ELF class/endianness for {path}: class={ei_class} data={ei_data}",
        )
    e_type, e_machine = struct.unpack_from("<HH", hdr, 16)
    arch = ELF_MACHINE_NAMES.get(e_machine, f"unknown(0x{e_machine:x})")
    elf_type = ELF_TYPE_NAMES.get(e_type, f"unknown({e_type})")

    interp: str | None = None
    needed: list[str] = []
    soname: str | None = None
    runpath: list[str] = []
    rpath: list[str] = []
    glibc_versions: list[str] = []

    readelf_bin = shutil.which("readelf")
    if readelf_bin:
        proc = subprocess.run(
            [readelf_bin, "-lW", "-dW", "--version-info", str(resolved)],
            env={**os.environ, "LC_ALL": "C"},
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
        if proc.returncode == 0:
            for line in proc.stdout.splitlines():
                m_interp = re.search(r"Requesting program interpreter:\s*([^\]]+)\]", line)
                if m_interp:
                    interp = m_interp.group(1).strip()
                m_needed = re.search(r"\(NEEDED\)\s+Shared library:\s*\[([^\]]+)\]", line)
                if m_needed:
                    needed.append(m_needed.group(1).strip())
                m_soname = re.search(r"\(SONAME\)\s+Library soname:\s*\[([^\]]+)\]", line)
                if m_soname:
                    soname = m_soname.group(1).strip()
                m_runpath = re.search(r"\(RUNPATH\)\s+Library runpath:\s*\[([^\]]+)\]", line)
                if m_runpath:
                    runpath.extend(p for p in m_runpath.group(1).split(":") if p)
                m_rpath = re.search(r"\(RPATH\)\s+Library rpath:\s*\[([^\]]+)\]", line)
                if m_rpath:
                    rpath.extend(p for p in m_rpath.group(1).split(":") if p)
            for ver in re.findall(r"Name:\s*GLIBC_([0-9]+(?:\.[0-9]+)+)", proc.stdout):
                if ver not in glibc_versions:
                    glibc_versions.append(ver)

    max_glibc = None
    if glibc_versions:
        max_ver_tuple = max(_parse_version_tuple(v) for v in glibc_versions)
        max_glibc = ".".join(str(x) for x in max_ver_tuple)

    return {
        "path": str(path),
        "ei_class": ei_class,
        "ei_data": ei_data,
        "e_type": e_type,
        "elf_type": elf_type,
        "e_machine": e_machine,
        "arch": arch,
        "interp": interp,
        "needed": needed,
        "soname": soname,
        "runpath": runpath,
        "rpath": rpath,
        "glibc_versions": sorted(glibc_versions, key=_parse_version_tuple),
        "max_glibc_version": max_glibc,
    }


def verify_x86_64_elf(path: Path, *, max_glibc: tuple[int, ...] = MAX_GLIBC_VERSION) -> dict:
    """Verify an ELF64 binary targets x86_64 without host/ARM contamination."""
    info = inspect_elf(path)
    if info["e_machine"] != EM_X86_64:
        raise CrossToolchainError(
            "elf_arch",
            f"Expected ELF machine x86_64 (0x{EM_X86_64:x}), got {info['arch']} (0x{info['e_machine']:x}) for {path}",
        )
    interp = info.get("interp")
    if interp:
        if "aarch64" in interp or "arm" in interp:
            raise CrossToolchainError(
                "elf_interp",
                f"Invalid non-x86_64 ELF interpreter {interp!r} for {path}",
            )
        if not ("x86-64" in interp or "x86_64" in interp):
            raise CrossToolchainError(
                "elf_interp",
                f"Unexpected ELF interpreter {interp!r} for x86_64 target {path}",
            )
    for lib in info.get("needed", []):
        if "aarch64" in lib or lib.startswith("/lib/aarch64") or lib.startswith("/usr/"):
            raise CrossToolchainError(
                "elf_needed",
                f"Contaminated NEEDED entry {lib!r} in {path}",
            )
    for rp in (*info.get("runpath", []), *info.get("rpath", [])):
        if "aarch64" in rp or rp.startswith("/usr/lib") or rp.startswith("/lib/aarch64"):
            raise CrossToolchainError(
                "elf_rpath",
                f"Contaminated RPATH/RUNPATH entry {rp!r} in {path}",
            )
    max_glibc_str = info.get("max_glibc_version")
    if max_glibc_str and _parse_version_tuple(max_glibc_str) > max_glibc:
        limit_str = ".".join(str(x) for x in max_glibc)
        raise CrossToolchainError(
            "elf_glibc",
            f"ELF {path} requires GLIBC_{max_glibc_str}, exceeding target limit GLIBC_{limit_str}",
        )
    return info


def inspect_ar_archive(path: Path) -> list[dict]:
    """Parse a GNU `ar` static library and inspect every ELF object member."""
    if not path.is_file():
        raise CrossToolchainError("archive", f"Archive file does not exist: {path}")
    raw = path.read_bytes()
    magic = b"!<arch>\n"
    if not raw.startswith(magic):
        raise CrossToolchainError("archive", f"Not a GNU ar archive (bad magic): {path}")

    pos = len(magic)
    gnu_longnames = b""
    members: list[dict] = []

    while pos < len(raw):
        if pos % 2 == 1:
            pos += 1
        if pos >= len(raw):
            break
        if pos + 60 > len(raw):
            raise CrossToolchainError("archive", f"Truncated ar member header at offset {pos} in {path}")
        hdr = raw[pos : pos + 60]
        pos += 60
        if hdr[58:60] != b"`\n":
            raise CrossToolchainError("archive", f"Malformed ar header trailer at offset {pos - 60} in {path}")
        raw_name = hdr[:16].decode("ascii", errors="replace").rstrip(" ")
        size_str = hdr[48:58].decode("ascii", errors="replace").strip()
        try:
            size = int(size_str)
        except ValueError as exc:
            raise CrossToolchainError("archive", f"Invalid member size {size_str!r} in {path}") from exc
        if pos + size > len(raw):
            raise CrossToolchainError("archive", f"Truncated ar member payload for {raw_name!r} in {path}")
        payload = raw[pos : pos + size]
        pos += size

        name = raw_name
        if raw_name == "//":
            gnu_longnames = payload
            continue
        if raw_name in ("/", "/SYM64/"):
            continue
        if raw_name.startswith("/") and raw_name[1:].isdigit():
            offset = int(raw_name[1:])
            end = gnu_longnames.find(b"/\n", offset)
            if end == -1:
                end = gnu_longnames.find(b"\n", offset)
            if end != -1:
                name = gnu_longnames[offset:end].decode("utf-8", errors="replace")
        elif raw_name.startswith("#1/") and raw_name[3:].isdigit():
            nlen = int(raw_name[3:])
            name = payload[:nlen].rstrip(b"\x00").decode("utf-8", errors="replace")
            payload = payload[nlen:]
        elif raw_name.endswith("/"):
            name = raw_name[:-1]

        if len(payload) < 20 or payload[:4] != b"\x7fELF":
            raise CrossToolchainError(
                "archive_member",
                f"Archive member {name!r} in {path} is not an ELF object",
            )
        ei_class, ei_data = payload[4], payload[5]
        if ei_class != 2 or ei_data != 1:
            raise CrossToolchainError(
                "archive_member",
                f"Archive member {name!r} in {path} is not ELF64 little-endian",
            )
        e_type, e_machine = struct.unpack_from("<HH", payload, 16)
        members.append(
            {
                "name": name,
                "size": len(payload),
                "e_type": e_type,
                "e_machine": e_machine,
                "arch": ELF_MACHINE_NAMES.get(e_machine, f"unknown(0x{e_machine:x})"),
            }
        )

    return members


def verify_x86_64_archive(path: Path) -> list[dict]:
    """Verify every ELF object member in a GNU ar archive is x86_64."""
    members = inspect_ar_archive(path)
    if not members:
        raise CrossToolchainError("archive", f"Archive {path} contains zero ELF object members")
    for member in members:
        if member["e_machine"] != EM_X86_64:
            raise CrossToolchainError(
                "archive_arch",
                f"Archive member {member['name']!r} in {path} has wrong architecture "
                f"{member['arch']} (0x{member['e_machine']:x}); expected x86_64",
            )
    return members


def _resolve_tool_executable(tool: str | Path, stage: str) -> tuple[Path, Path]:
    """Return (invoke_path, resolved_path), preserving symlink argv[0] for rustup proxies."""
    raw = str(tool).strip()
    if not raw:
        raise CrossToolchainError(stage, f"Empty {stage} executable path")
    p = Path(raw)
    if len(p.parts) == 1 and os.sep not in raw and "/" not in raw:
        found = shutil.which(raw)
        if not found:
            raise CrossToolchainError(stage, f"Required host tool {raw!r} not found in PATH")
        p = Path(found)
    if not p.exists():
        raise CrossToolchainError(
            stage,
            f"Missing host tool at {p}. Provide an existing native binary; do not auto-install.",
        )
    invoke_path = Path(os.path.abspath(str(p)))
    resolved = invoke_path.resolve()
    if not resolved.is_file():
        raise CrossToolchainError(stage, f"Host tool path is not a regular file: {resolved}")
    if not os.access(resolved, os.X_OK):
        raise CrossToolchainError(stage, f"Host tool is not executable: {resolved}")
    return invoke_path, resolved


def _verify_native_binary_arch(path: Path, stage: str) -> str:
    expected = _expected_host_elf_machine()
    try:
        info = inspect_elf(path)
    except CrossToolchainError as exc:
        raise CrossToolchainError(stage, f"{path} is not a valid native ELF executable: {exc.detail}") from exc
    if expected is not None:
        exp_machine, exp_name = expected
        if info["e_machine"] != exp_machine:
            raise CrossToolchainError(
                stage,
                f"Wrong architecture for {path}: expected host {exp_name} (0x{exp_machine:x}), "
                f"got {info['arch']} (0x{info['e_machine']:x})",
            )
    return info["arch"]


def inspect_host_tools(
    zig: Path | str,
    *,
    rustc: str | Path = "rustc",
    cargo: str | Path = "cargo",
    rustup: str | Path | None = "rustup",
) -> dict:
    """Inspect native zig, rustc, cargo, and installed Rust x86_64 target stdlib."""
    zig_raw = str(zig).strip()
    if not zig_raw:
        raise CrossToolchainError(
            "zig",
            "Missing --zig path. Provide an installed ARM64 zig binary (do not auto-install).",
        )
    zig_path = Path(zig_raw)
    if not zig_path.exists():
        raise CrossToolchainError(
            "zig",
            f"ARM64 zig executable not found at {zig_path}. Provide --zig <installed-zig-path>; "
            "this tool does not auto-download or install zig.",
        )
    _, zig_real = _resolve_tool_executable(zig_path, "zig")
    zig_arch = _verify_native_binary_arch(zig_real, "zig_arch")

    zig_ver_proc = subprocess.run(
        [str(zig_real), "version"],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if zig_ver_proc.returncode != 0 or not zig_ver_proc.stdout.strip():
        raise CrossToolchainError(
            "zig_version",
            f"Failed to query version from {zig_real} (rc={zig_ver_proc.returncode}): {zig_ver_proc.stderr.strip()}",
        )
    zig_version = zig_ver_proc.stdout.splitlines()[0].strip()
    if not re.match(r"^[0-9]+\.[0-9]+(\.[0-9]+)?([-+._a-zA-Z0-9]+)?$", zig_version):
        raise CrossToolchainError("zig_version", f"Unrecognized zig version string: {zig_version!r}")

    rustc_inv, rustc_real = _resolve_tool_executable(rustc, "rustc")
    cargo_inv, cargo_real = _resolve_tool_executable(cargo, "cargo")

    rustc_vv = subprocess.run(
        [str(rustc_inv), "-vV"],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if rustc_vv.returncode != 0:
        raise CrossToolchainError("rustc", f"Failed to run {rustc_inv} -vV: {rustc_vv.stderr.strip()}")
    vv_lines = rustc_vv.stdout.splitlines()
    if not vv_lines:
        raise CrossToolchainError("rustc", f"Empty output from {rustc_inv} -vV")
    rustc_meta: dict[str, str] = {"version_line": vv_lines[0].strip()}
    for line in vv_lines[1:]:
        if ":" in line:
            k, v = line.split(":", 1)
            rustc_meta[k.strip()] = v.strip()
    host_triple = rustc_meta.get("host", "")
    if not host_triple:
        raise CrossToolchainError("rustc", f"Missing host triple in `{rustc_inv} -vV`")

    sysroot_proc = subprocess.run(
        [str(rustc_inv), "--print", "sysroot"],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if sysroot_proc.returncode != 0 or not sysroot_proc.stdout.strip():
        raise CrossToolchainError("rustc", f"Failed to locate rustc sysroot via {rustc_inv}")
    sysroot_path = Path(sysroot_proc.stdout.strip())
    sysroot_rustc = sysroot_path / "bin" / "rustc"
    rustc_hash_target = sysroot_rustc.resolve() if sysroot_rustc.is_file() else rustc_real
    sysroot_cargo = sysroot_path / "bin" / "cargo"
    cargo_hash_target = sysroot_cargo.resolve() if sysroot_cargo.is_file() else cargo_real

    target_libdir_proc = subprocess.run(
        [str(rustc_inv), "--print", "target-libdir", "--target", RUST_TARGET],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if target_libdir_proc.returncode != 0 or not target_libdir_proc.stdout.strip():
        raise CrossToolchainError(
            "rust_target",
            f"Failed to resolve rustc target-libdir for {RUST_TARGET}: {target_libdir_proc.stderr.strip()}",
        )
    target_libdir = Path(target_libdir_proc.stdout.strip())

    installed_targets: list[str] | None = None
    if rustup is not None:
        rustup_raw = str(rustup).strip()
        rustup_exe = None
        if rustup_raw:
            if os.sep in rustup_raw or "/" in rustup_raw:
                if Path(rustup_raw).exists():
                    rustup_exe = rustup_raw
            else:
                rustup_exe = shutil.which(rustup_raw)
        if rustup_exe:
            rp = subprocess.run(
                [rustup_exe, "target", "list", "--installed"],
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
            )
            if rp.returncode == 0:
                installed_targets = [line.strip() for line in rp.stdout.splitlines() if line.strip()]

    rlibs = sorted(target_libdir.glob("libcore-*.rlib")) if target_libdir.is_dir() else []
    if not rlibs:
        rustup_note = (
            f" Installed rustup targets: {installed_targets}."
            if installed_targets is not None
            else " (rustup unavailable; checked target-libdir directly)."
        )
        raise CrossToolchainError(
            "rust_target",
            f"Rust target stdlib for {RUST_TARGET} is not installed (no libcore-*.rlib in {target_libdir})."
            f"{rustup_note} Environment owner action: `rustup target add {RUST_TARGET}` (not auto-installed).",
        )

    cargo_ver_proc = subprocess.run(
        [str(cargo_inv), "--version"],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if cargo_ver_proc.returncode != 0 or not cargo_ver_proc.stdout.strip():
        raise CrossToolchainError("cargo", f"Failed to run {cargo_inv} --version: {cargo_ver_proc.stderr.strip()}")
    cargo_version = cargo_ver_proc.stdout.splitlines()[0].strip()

    expected_host = _expected_host_elf_machine()
    host_arch = expected_host[1] if expected_host else os.uname().machine

    return {
        "host": host_triple,
        "host_arch": host_arch,
        "zig": {
            "path": zig_real,
            "arch": zig_arch,
            "version": zig_version,
            "sha256": sha256_file(zig_real),
        },
        "rustc": {
            "path": rustc_inv,
            "sysroot": str(sysroot_path),
            "target_libdir": str(target_libdir),
            "version": rustc_meta.get("version_line", ""),
            "release": rustc_meta.get("release", ""),
            "commit_hash": rustc_meta.get("commit-hash", ""),
            "sha256": sha256_file(rustc_hash_target),
        },
        "cargo": {
            "path": cargo_inv,
            "version": cargo_version,
            "sha256": sha256_file(cargo_hash_target),
        },
        "installed_targets": installed_targets,
        "target_rlib_count": len(list(target_libdir.glob("*.rlib"))),
        "script_sha256": sha256_file(Path(__file__).resolve()),
    }


def _render_wrapper_bytes(zig_real: Path, role: str) -> bytes:
    q_zig = shlex.quote(str(zig_real))
    if role in ("cc", "ld"):
        cmd = f"exec {q_zig} cc -target {ZIG_TARGET} \"$@\"\n"
    elif role == "cxx":
        cmd = f"exec {q_zig} c++ -target {ZIG_TARGET} \"$@\"\n"
    elif role == "ar":
        cmd = f"exec {q_zig} ar \"$@\"\n"
    else:
        raise CrossToolchainError("wrapper", f"Unknown wrapper role: {role!r}")
    return f"#!/bin/sh\nset -eu\n{cmd}".encode("utf-8")


WRAPPER_SPECS = (
    ("cc", "bin/zig-cc"),
    ("cxx", "bin/zig-cxx"),
    ("ar", "bin/zig-ar"),
    ("ld", "bin/zig-ld"),
)


def _compute_semantic_fingerprint(descriptor: dict) -> str:
    """Compute deterministic fingerprint excluding timestamps and absolute directories."""
    payload = {
        "schema_version": descriptor["schema_version"],
        "template_version": descriptor["template_version"],
        "host": descriptor["host"],
        "host_arch": descriptor["host_arch"],
        "rust_target": descriptor["rust_target"],
        "zig_target": descriptor["zig_target"],
        "abi": descriptor["abi"],
        "rustc": descriptor["rustc"],
        "cargo": descriptor["cargo"],
        "zig": descriptor["zig"],
        "script_sha256": descriptor["script_sha256"],
        "linker": descriptor["linker"],
        "wrapper_roles": [role for role, _ in WRAPPER_SPECS],
    }
    encoded = json.dumps(payload, sort_keys=True, separators=(",", ":"), ensure_ascii=True).encode("utf-8")
    return sha256_bytes(encoded)


def configure_toolchain(
    zig: Path | str,
    out: Path | str,
    *,
    rustc: str | Path = "rustc",
    cargo: str | Path = "cargo",
    rustup: str | Path | None = "rustup",
) -> dict:
    """Validate host/target tools, emit POSIX wrappers, and write toolchain.json."""
    tools = inspect_host_tools(zig, rustc=rustc, cargo=cargo, rustup=rustup)
    out_dir = Path(out).resolve()
    bin_dir = out_dir / "bin"
    bin_dir.mkdir(parents=True, exist_ok=True)

    wrappers: dict[str, dict[str, str]] = {}
    for role, relpath in WRAPPER_SPECS:
        target_path = out_dir / relpath
        if target_path.is_symlink():
            raise CrossToolchainError("wrapper", f"Refusing symlink wrapper destination: {target_path}")
        content = _render_wrapper_bytes(tools["zig"]["path"], role)
        target_path.write_bytes(content)
        target_path.chmod(0o755)
        wrappers[role] = {
            "relpath": relpath,
            "sha256": sha256_bytes(content),
        }

    descriptor = {
        "schema_version": SCHEMA_VERSION,
        "template_version": TEMPLATE_VERSION,
        "host": tools["host"],
        "host_arch": tools["host_arch"],
        "rust_target": RUST_TARGET,
        "zig_target": ZIG_TARGET,
        "abi": PACKAGE_ABI,
        "rustc": {
            "version": tools["rustc"]["version"],
            "release": tools["rustc"]["release"],
            "commit_hash": tools["rustc"]["commit_hash"],
            "sha256": tools["rustc"]["sha256"],
        },
        "cargo": {
            "version": tools["cargo"]["version"],
            "sha256": tools["cargo"]["sha256"],
        },
        "zig": {
            "version": tools["zig"]["version"],
            "arch": tools["zig"]["arch"],
            "sha256": tools["zig"]["sha256"],
        },
        "script_sha256": tools["script_sha256"],
        "linker": {
            "wrapper": "bin/zig-ld",
            "flavor": "gcc",
            "args": ["cc", "-target", ZIG_TARGET],
        },
        "wrappers": wrappers,
        "fingerprint": "",
        "metadata": {
            "generated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "out_dir": str(out_dir),
            "zig_path": str(tools["zig"]["path"]),
            "rustc_sysroot": tools["rustc"]["sysroot"],
            "target_rlib_count": tools["target_rlib_count"],
        },
    }
    descriptor["fingerprint"] = _compute_semantic_fingerprint(descriptor)
    tc_path = out_dir / "toolchain.json"
    tc_path.write_text(json.dumps(descriptor, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return {
        "toolchain_file": str(tc_path),
        "descriptor": descriptor,
    }


def _scan_forbidden_keys(node: object, path: str = "") -> None:
    if isinstance(node, dict):
        for k, v in node.items():
            if k in FORBIDDEN_DESCRIPTOR_KEYS:
                raise CrossToolchainError(
                    "schema",
                    f"Forbidden executable/command key {k!r} found in toolchain descriptor at {path or '<root>'}",
                )
            _scan_forbidden_keys(v, f"{path}.{k}" if path else str(k))
    elif isinstance(node, list):
        for idx, item in enumerate(node):
            _scan_forbidden_keys(item, f"{path}[{idx}]")


def _validate_safe_relpath(rel: str, root: Path, stage: str) -> Path:
    if not isinstance(rel, str) or not rel or rel.startswith("/") or "\\" in rel:
        raise CrossToolchainError(stage, f"Unsafe wrapper relpath: {rel!r}")
    posix = PurePosixPath(rel)
    if ".." in posix.parts or "." in posix.parts:
        raise CrossToolchainError(stage, f"Path traversal in wrapper relpath: {rel!r}")
    candidate = root / rel
    if candidate.is_symlink():
        raise CrossToolchainError(stage, f"Symlink wrapper is not allowed: {candidate}")
    resolved_root = root.resolve()
    resolved_cand = candidate.resolve()
    try:
        resolved_cand.relative_to(resolved_root)
    except ValueError as exc:
        raise CrossToolchainError(stage, f"Wrapper path escapes toolchain dir: {candidate}") from exc
    return candidate


def verify_toolchain(
    toolchain_path: Path | str,
    zig: Path | str,
    *,
    rustc: str | Path = "rustc",
    cargo: str | Path = "cargo",
    rustup: str | Path | None = "rustup",
) -> dict:
    """Re-verify toolchain.json schema, host binaries, fingerprint, and wrapper bytes."""
    tc_path = Path(toolchain_path)
    if not tc_path.exists() or tc_path.is_symlink() or not tc_path.is_file():
        raise CrossToolchainError("toolchain", f"Invalid toolchain descriptor path: {tc_path}")
    try:
        doc = json.loads(tc_path.read_text(encoding="utf-8"))
    except Exception as exc:
        raise CrossToolchainError("schema", f"Malformed JSON in {tc_path}: {exc}") from exc
    if not isinstance(doc, dict):
        raise CrossToolchainError("schema", f"Toolchain descriptor must be a JSON object: {tc_path}")

    unknown_keys = set(doc.keys()) - ALLOWED_TOP_LEVEL_KEYS
    if unknown_keys:
        raise CrossToolchainError("schema", f"Unexpected descriptor keys: {sorted(unknown_keys)}")
    _scan_forbidden_keys(doc)

    if doc.get("schema_version") != SCHEMA_VERSION:
        raise CrossToolchainError(
            "schema",
            f"Unsupported schema_version {doc.get('schema_version')!r}; expected {SCHEMA_VERSION}",
        )
    if doc.get("template_version") != TEMPLATE_VERSION:
        raise CrossToolchainError(
            "schema",
            f"Unsupported template_version {doc.get('template_version')!r}; expected {TEMPLATE_VERSION}",
        )
    if (
        doc.get("rust_target") != RUST_TARGET
        or doc.get("zig_target") != ZIG_TARGET
        or doc.get("abi") != PACKAGE_ABI
    ):
        raise CrossToolchainError(
            "target",
            f"Target/ABI mismatch in {tc_path}: got rust={doc.get('rust_target')!r}, "
            f"zig={doc.get('zig_target')!r}, abi={doc.get('abi')!r}",
        )

    tools = inspect_host_tools(zig, rustc=rustc, cargo=cargo, rustup=rustup)
    if doc.get("host") != tools["host"] or doc.get("host_arch") != tools["host_arch"]:
        raise CrossToolchainError("host_mismatch", f"Descriptor host mismatch: {doc.get('host')!r} vs {tools['host']!r}")
    if doc.get("script_sha256") != tools["script_sha256"]:
        raise CrossToolchainError("script_drift", "aunix_cross.py digest changed since configure; run configure again")

    for section in ("zig", "rustc", "cargo"):
        recorded = doc.get(section)
        if not isinstance(recorded, dict):
            raise CrossToolchainError("schema", f"Missing {section} metadata in {tc_path}")
        live = tools[section]
        if recorded.get("sha256") != live["sha256"] or recorded.get("version") != live["version"]:
            raise CrossToolchainError(
                f"{section}_drift",
                f"Live {section} differs from {tc_path}: recorded version={recorded.get('version')!r} "
                f"sha={recorded.get('sha256')!r}, live version={live['version']!r} sha={live['sha256']!r}",
            )

    expected_fp = _compute_semantic_fingerprint(doc)
    if doc.get("fingerprint") != expected_fp:
        raise CrossToolchainError(
            "fingerprint",
            f"Semantic fingerprint mismatch in {tc_path}: expected {expected_fp}, got {doc.get('fingerprint')!r}",
        )

    wrappers = doc.get("wrappers")
    if not isinstance(wrappers, dict):
        raise CrossToolchainError("wrapper", f"Missing wrappers table in {tc_path}")
    tc_root = tc_path.parent
    for role, expected_rel in WRAPPER_SPECS:
        entry = wrappers.get(role)
        if not isinstance(entry, dict) or entry.get("relpath") != expected_rel:
            raise CrossToolchainError("wrapper", f"Invalid wrapper entry for role {role!r} in {tc_path}")
        wpath = _validate_safe_relpath(entry["relpath"], tc_root, "wrapper")
        if not wpath.is_file() or not os.access(wpath, os.X_OK):
            raise CrossToolchainError("wrapper", f"Wrapper {wpath} is missing or not executable")
        actual_bytes = wpath.read_bytes()
        actual_sha = sha256_bytes(actual_bytes)
        if actual_sha != entry.get("sha256"):
            raise CrossToolchainError(
                "wrapper_tampered",
                f"Wrapper {wpath} SHA-256 mismatch: expected {entry.get('sha256')}, got {actual_sha}",
            )
        expected_bytes = _render_wrapper_bytes(tools["zig"]["path"], role)
        if actual_bytes != expected_bytes:
            raise CrossToolchainError(
                "wrapper_mismatch",
                f"Wrapper {wpath} does not match --zig {tools['zig']['path']}; relocate with `configure`",
            )

    return {
        "verified": True,
        "toolchain_file": str(tc_path.resolve()),
        "fingerprint": expected_fp,
        "descriptor": doc,
        "zig_path": str(tools["zig"]["path"]),
    }


def target_env(
    toolchain: Path | str,
    zig: Path | str,
    *,
    cache_dir: Path | str | None = None,
    rustc: str | Path = "rustc",
    cargo: str | Path = "cargo",
    rustup: str | Path | None = "rustup",
) -> dict:
    """Verify toolchain and return isolated x86_64 Cargo/CC/CXX/AR env deltas + linker."""
    verified = verify_toolchain(toolchain, zig, rustc=rustc, cargo=cargo, rustup=rustup)
    tc_root = Path(verified["toolchain_file"]).parent
    cache_root = Path(cache_dir).resolve() if cache_dir is not None else (tc_root / "cache")
    zig_global_cache = cache_root / "zig-cache"
    zig_local_cache = cache_root / "zig-local"
    zig_global_cache.mkdir(parents=True, exist_ok=True)
    zig_local_cache.mkdir(parents=True, exist_ok=True)

    cc_path = (tc_root / "bin/zig-cc").resolve()
    cxx_path = (tc_root / "bin/zig-cxx").resolve()
    ar_path = (tc_root / "bin/zig-ar").resolve()
    ld_path = (tc_root / "bin/zig-ld").resolve()

    delta = {
        "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER": str(ld_path),
        "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS": "-C linker-flavor=gcc",
        "CC_x86_64_unknown_linux_gnu": str(cc_path),
        "CXX_x86_64_unknown_linux_gnu": str(cxx_path),
        "AR_x86_64_unknown_linux_gnu": str(ar_path),
        "CRATE_CC_NO_DEFAULTS": "1",
        "CFLAGS_x86_64_unknown_linux_gnu": "-fPIC",
        "CXXFLAGS_x86_64_unknown_linux_gnu": "-fPIC",
        "ZIG_GLOBAL_CACHE_DIR": str(zig_global_cache),
        "ZIG_LOCAL_CACHE_DIR": str(zig_local_cache),
    }
    return {
        "env": delta,
        "unset": list(CONFLICTING_HOST_ENV_KEYS),
        "linker": str(ld_path),
        "toolchain": verified["descriptor"],
        "fingerprint": verified["fingerprint"],
    }


cross_env_for_target = target_env


def merge_env(
    base_env: dict[str, str],
    *deltas: dict[str, str],
    unset: tuple[str, ...] | list[str] = CONFLICTING_HOST_ENV_KEYS,
) -> dict[str, str]:
    """Copy base_env, strip conflicting host keys, and fail on cross-delta collisions."""
    merged = dict(base_env)
    for key in unset:
        merged.pop(key, None)

    seen_from_deltas: dict[str, str] = {}
    for delta in deltas:
        for key, value in delta.items():
            if key in seen_from_deltas and seen_from_deltas[key] != value:
                raise CrossEnvConflictError(
                    f"Conflicting environment value for {key!r}: "
                    f"{seen_from_deltas[key]!r} vs {value!r}"
                )
            seen_from_deltas[key] = value
            merged[key] = value
    return merged


def generate_probe_workspace(
    src_dir: Path | str,
    *,
    c_value: int = 19,
    extra_link_lib: str | None = None,
) -> dict:
    """Emit zero-dependency C, C++, Rust, and mixed Cargo probe samples."""
    root = Path(src_dir).resolve()
    root.mkdir(parents=True, exist_ok=True)

    c_dir = root / "c_sample"
    cpp_dir = root / "cpp_sample"
    rust_dir = root / "rust_sample"
    mixed_dir = root / "mixed_sample"
    for d in (c_dir, cpp_dir, rust_dir / "src", mixed_dir / "src", mixed_dir / "c", mixed_dir / "cpp"):
        d.mkdir(parents=True, exist_ok=True)

    c_main = c_dir / "main.c"
    c_main.write_text(
        '#include <stdio.h>\nint main(void) {\n    printf("c=42\\n");\n    return 0;\n}\n',
        encoding="utf-8",
    )

    cpp_main = cpp_dir / "main.cpp"
    cpp_main.write_text(
        '#include <cstdio>\n'
        '#include <string>\n'
        'struct BaseProbe {\n'
        '    virtual ~BaseProbe() = default;\n'
        '    virtual int value() const = 0;\n'
        '};\n'
        'struct AnswerProbe : BaseProbe {\n'
        '    explicit AnswerProbe(int v) : v_(v) {}\n'
        '    int value() const override { return v_; }\n'
        '    int v_;\n'
        '};\n'
        'int main() {\n'
        '    AnswerProbe probe(42);\n'
        '    BaseProbe* iface = &probe;\n'
        '    std::string label = "cpp";\n'
        '    std::printf("%s=%d\\n", label.c_str(), iface->value());\n'
        '    return 0;\n'
        '}\n',
        encoding="utf-8",
    )

    (rust_dir / "Cargo.toml").write_text(
        '[package]\nname = "probe_rust"\nversion = "0.1.0"\nedition = "2021"\n\n[workspace]\n',
        encoding="utf-8",
    )
    (rust_dir / "Cargo.lock").write_text(
        'version = 3\n\n[[package]]\nname = "probe_rust"\nversion = "0.1.0"\n',
        encoding="utf-8",
    )
    (rust_dir / "src" / "main.rs").write_text(
        'fn main() {\n    println!("rust=42");\n}\n',
        encoding="utf-8",
    )

    (mixed_dir / "Cargo.toml").write_text(
        '[package]\nname = "probe_mixed"\nversion = "0.1.0"\nedition = "2021"\nbuild = "build.rs"\n\n[workspace]\n',
        encoding="utf-8",
    )
    (mixed_dir / "Cargo.lock").write_text(
        'version = 3\n\n[[package]]\nname = "probe_mixed"\nversion = "0.1.0"\n',
        encoding="utf-8",
    )
    (mixed_dir / "c" / "add_c.c").write_text(
        f'int probe_c_value(void) {{\n    return {int(c_value)};\n}}\n',
        encoding="utf-8",
    )
    (mixed_dir / "cpp" / "add_cpp.cpp").write_text(
        'struct CppCalc {\n'
        '    virtual ~CppCalc() = default;\n'
        '    virtual int compute() const { return 23; }\n'
        '};\n'
        'extern "C" int probe_cpp_value(void) {\n'
        '    CppCalc calc;\n'
        '    return calc.compute();\n'
        '}\n',
        encoding="utf-8",
    )

    extra_line = (
        f'    println!("cargo:rustc-link-lib={extra_link_lib}");\n'
        if extra_link_lib
        else ""
    )
    build_rs_template = r'''use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn run_checked(cmd: &mut Command) {
    let desc = format!("{cmd:?}");
    let status = cmd.status().unwrap_or_else(|e| panic!("failed to spawn {desc}: {e}"));
    assert!(status.success(), "command failed: {desc} ({status})");
}

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn main() {
    println!("cargo:rerun-if-changed=c/add_c.c");
    println!("cargo:rerun-if-changed=cpp/add_cpp.cpp");
    let host = env::var("HOST").expect("HOST");
    let target = env::var("TARGET").expect("TARGET");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let cc = env::var("CC_x86_64_unknown_linux_gnu").expect("CC_x86_64_unknown_linux_gnu");
    let cxx = env::var("CXX_x86_64_unknown_linux_gnu").expect("CXX_x86_64_unknown_linux_gnu");
    let ar = env::var("AR_x86_64_unknown_linux_gnu").expect("AR_x86_64_unknown_linux_gnu");

    let c_obj = out_dir.join("add_c.o");
    let cpp_obj = out_dir.join("add_cpp.o");
    let c_lib = out_dir.join("libprobe_c.a");
    let cpp_lib = out_dir.join("libprobe_cpp.a");

    run_checked(Command::new(&cc).args(["-c", "-fPIC", "c/add_c.c", "-o"]).arg(&c_obj));
    run_checked(Command::new(&ar).arg("rcs").arg(&c_lib).arg(&c_obj));

    run_checked(Command::new(&cxx).args(["-c", "-fPIC", "cpp/add_cpp.cpp", "-o"]).arg(&cpp_obj));
    run_checked(Command::new(&ar).arg("rcs").arg(&cpp_lib).arg(&cpp_obj));

    let trace = format!(
        "{{\"host\":\"{}\",\"target\":\"{}\",\"cc\":\"{}\",\"cxx\":\"{}\",\"ar\":\"{}\"}}",
        json_escape(&host),
        json_escape(&target),
        json_escape(&cc),
        json_escape(&cxx),
        json_escape(&ar),
    );
    fs::write(out_dir.join("build_trace.json"), trace).expect("write build_trace.json");

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=probe_c");
    println!("cargo:rustc-link-lib=static=probe_cpp");
    println!("cargo:rustc-link-lib=c++");
__EXTRA_LINE__}
'''
    (mixed_dir / "build.rs").write_text(
        build_rs_template.replace("__EXTRA_LINE__", extra_line),
        encoding="utf-8",
    )
    (mixed_dir / "src" / "main.rs").write_text(
        'extern "C" {\n'
        '    fn probe_c_value() -> i32;\n'
        '    fn probe_cpp_value() -> i32;\n'
        '}\n'
        'fn main() {\n'
        '    let sum = unsafe { probe_c_value() + probe_cpp_value() };\n'
        '    println!("mixed={sum}");\n'
        '}\n',
        encoding="utf-8",
    )

    return {
        "c_main": str(c_main),
        "cpp_main": str(cpp_main),
        "rust_dir": str(rust_dir),
        "mixed_dir": str(mixed_dir),
        "expected": {
            "c": "c=42",
            "cpp": "cpp=42",
            "rust": "rust=42",
            "mixed": f"mixed={int(c_value) + 23}",
        },
    }


def _cargo_build_x86_64(
    crate_dir: Path,
    bin_name: str,
    target_dir: Path,
    env: dict[str, str],
) -> tuple[Path, list[Path]]:
    cmd = [
        "cargo",
        "build",
        "--locked",
        "--target",
        RUST_TARGET,
        "--target-dir",
        str(target_dir),
        "--bin",
        bin_name,
        "--message-format=json",
    ]
    proc = subprocess.run(cmd, cwd=str(crate_dir), env=env, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if proc.returncode != 0:
        raise CrossToolchainError(
            "cargo_build",
            f"Cargo build failed for {bin_name} in {crate_dir}:\n{proc.stderr.strip()}\n{proc.stdout[-2000:]}",
        )
    exes: list[Path] = []
    archives: list[Path] = []
    for line in proc.stdout.splitlines():
        if not line.startswith("{"):
            continue
        row = json.loads(line)
        if row.get("reason") == "compiler-artifact":
            if row.get("executable") and row.get("target", {}).get("name") == bin_name:
                exes.append(Path(row["executable"]))
        elif row.get("reason") == "build-script-executed":
            out_dir = Path(row.get("out_dir", ""))
            if out_dir.is_dir():
                archives.extend(sorted(out_dir.glob("*.a")))
    if len(exes) != 1:
        raise CrossToolchainError("cargo_build", f"Expected 1 executable for {bin_name}, got {exes}")
    return exes[0], archives


def run_probe(
    toolchain: Path | str,
    zig: Path | str,
    out: Path | str,
    *,
    c_value: int = 19,
    extra_link_lib: str | None = None,
) -> dict:
    """Build 4 x86_64 probe binaries + mixed static archives and emit probe-report.json."""
    out_dir = Path(out).resolve()
    bin_dir = out_dir / "bin"
    src_dir = out_dir / "src"
    target_dir = out_dir / "target"
    bin_dir.mkdir(parents=True, exist_ok=True)

    env_bundle = target_env(toolchain, zig, cache_dir=out_dir / "cache")
    proc_env = merge_env(os.environ, env_bundle["env"], unset=env_bundle["unset"])
    layout = generate_probe_workspace(src_dir, c_value=c_value, extra_link_lib=extra_link_lib)

    cc_wrapper = env_bundle["env"]["CC_x86_64_unknown_linux_gnu"]
    cxx_wrapper = env_bundle["env"]["CXX_x86_64_unknown_linux_gnu"]

    artifacts: dict[str, dict] = {}

    c_out = bin_dir / "c"
    c_proc = subprocess.run([cc_wrapper, layout["c_main"], "-o", str(c_out)], env=proc_env, capture_output=True, text=True)
    if c_proc.returncode != 0:
        raise CrossToolchainError("probe_c", f"C sample compile failed: {c_proc.stderr.strip()}")
    artifacts["c"] = {"path": str(c_out), "sha256": sha256_file(c_out), "expected_stdout": layout["expected"]["c"], "elf": verify_x86_64_elf(c_out)}

    cpp_out = bin_dir / "cpp"
    cpp_proc = subprocess.run([cxx_wrapper, layout["cpp_main"], "-o", str(cpp_out)], env=proc_env, capture_output=True, text=True)
    if cpp_proc.returncode != 0:
        raise CrossToolchainError("probe_cpp", f"C++ sample compile failed: {cpp_proc.stderr.strip()}")
    artifacts["cpp"] = {"path": str(cpp_out), "sha256": sha256_file(cpp_out), "expected_stdout": layout["expected"]["cpp"], "elf": verify_x86_64_elf(cpp_out)}

    rust_exe, _ = _cargo_build_x86_64(Path(layout["rust_dir"]), "probe_rust", target_dir, proc_env)
    rust_out = bin_dir / "rust"
    shutil.copy2(rust_exe, rust_out)
    rust_out.chmod(0o755)
    artifacts["rust"] = {"path": str(rust_out), "sha256": sha256_file(rust_out), "expected_stdout": layout["expected"]["rust"], "elf": verify_x86_64_elf(rust_out)}

    mixed_exe, mixed_archives = _cargo_build_x86_64(Path(layout["mixed_dir"]), "probe_mixed", target_dir, proc_env)
    mixed_out = bin_dir / "mixed"
    shutil.copy2(mixed_exe, mixed_out)
    mixed_out.chmod(0o755)
    archive_reports = {str(a): verify_x86_64_archive(a) for a in mixed_archives}
    artifacts["mixed"] = {
        "path": str(mixed_out),
        "sha256": sha256_file(mixed_out),
        "expected_stdout": layout["expected"]["mixed"],
        "elf": verify_x86_64_elf(mixed_out),
        "archives": archive_reports,
    }

    report = {
        "schema_version": SCHEMA_VERSION,
        "toolchain_fingerprint": env_bundle["fingerprint"],
        "c_value": int(c_value),
        "binaries": artifacts,
    }
    report_path = out_dir / "probe-report.json"
    report_path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return report


def _build_cli() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Spark -> Aunix x86_64 cross-toolchain tool")
    sub = parser.add_subparsers(dest="command", required=True)

    p_cfg = sub.add_parser("configure", help="Validate tools, emit POSIX wrappers, and write toolchain.json")
    p_cfg.add_argument("--zig", required=True, type=Path)
    p_cfg.add_argument("--out", required=True, type=Path)

    p_ver = sub.add_parser("verify", help="Re-verify toolchain.json, wrappers, and live host/target tools")
    p_ver.add_argument("--toolchain", required=True, type=Path)
    p_ver.add_argument("--zig", required=True, type=Path)

    p_prb = sub.add_parser("probe", help="Generate and cross-build 4 x86_64 probe binaries + mixed archives")
    p_prb.add_argument("--toolchain", required=True, type=Path)
    p_prb.add_argument("--zig", required=True, type=Path)
    p_prb.add_argument("--out", required=True, type=Path)
    p_prb.add_argument("--c-value", type=int, default=19)
    p_prb.add_argument("--extra-link-lib", default=None)

    return parser


def main(argv: list[str] | None = None) -> int:
    args = _build_cli().parse_args(argv)
    try:
        if args.command == "configure":
            res = configure_toolchain(args.zig, args.out)
            print(json.dumps({"toolchain_file": res["toolchain_file"], "fingerprint": res["descriptor"]["fingerprint"]}, indent=2))
            return 0
        if args.command == "verify":
            res = verify_toolchain(args.toolchain, args.zig)
            print(json.dumps({"verified": True, "toolchain_file": res["toolchain_file"], "fingerprint": res["fingerprint"]}, indent=2))
            return 0
        if args.command == "probe":
            res = run_probe(args.toolchain, args.zig, args.out, c_value=args.c_value, extra_link_lib=args.extra_link_lib)
            print(json.dumps({"probe_report": str(args.out.resolve() / "probe-report.json"), "toolchain_fingerprint": res["toolchain_fingerprint"]}, indent=2))
            return 0
    except CrossToolchainError as exc:
        print(f"ERROR {exc}", file=sys.stderr)
        return 2
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
