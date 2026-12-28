#!/usr/bin/env python3
"""PLAN-1510 (M8 A4): Relocatable Windows AMD64 and Spark Linux ARM64 AACE SDK packager,
strict `m8.aace-sdk/1` validator, and out-of-repo consumer / dialect / upgrade
/ rollback / negative-control verifier.

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1510"
  mkdir -p "$P/tmp" "$P/sdk-v1" "$P/consumer" "$P/audit"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_NET_OFFLINE=true

  # 1. Assemble relocatable offline SDK from explicitly prepared artifacts (zero implicit builds)
  python3 -B scripts/m8_sdk_package.py --build-sdk --out "$P/sdk-v1"

  # 2. Validate an offline SDK directory
  python3 -B scripts/m8_sdk_package.py --validate-sdk "$P/sdk-v1"

  # 3. Relocate outside the repo and run all 5 AACE workflows + dialect regen + upgrade/rollback + negative controls + default RACE check
  python3 -B scripts/m8_sdk_package.py --verify-relocated --sdk "$P/sdk-v1" --workdir "$P/consumer"
"""

from __future__ import annotations

import argparse
from collections import OrderedDict
from datetime import datetime, timezone
import hashlib
import json
import os
import platform
import stat
from pathlib import Path, PurePosixPath
import shutil
import struct
import subprocess
import sys
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m8_isolation_audit as m8_audit  # noqa: E402

SDK_MANIFEST_SCHEMA = "m8.aace-sdk/1"
SDK_MANIFEST_FILENAME = "sdk-manifest.json"
RELOCATED_VERIFY_SCHEMA = "m8.aace-relocated-verify/1"
TARGET_TRIPLE = "aarch64-unknown-linux-gnu"
WINDOWS_TARGET = "x86_64-pc-windows-msvc"
# Linux AMD64 is staged for the guest. It is never executable on the Windows host.
GUEST_TARGET = "x86_64-unknown-linux-gnu"
SUPPORTED_TARGETS = (TARGET_TRIPLE, WINDOWS_TARGET, GUEST_TARGET)
WINDOWS_RUNTIMES = ("ace_collections_runtime.lib", "ac_text_runtime.lib")
SPARK_RUNTIMES = ("libace_collections_runtime.a", "libac_text_runtime.a")
FRONTEND_MODE = "generated-auto-av"
DEFAULT_PRODUCT_IMPL = "RACE"
ELF_MACHINE_AARCH64 = 183
ELF_MACHINE_X86_64 = 62
ELF_TARGETS = {TARGET_TRIPLE: ELF_MACHINE_AARCH64, GUEST_TARGET: ELF_MACHINE_X86_64}

GENERATED_FRONTEND_FILES = (
    "aace_frontend_rt.at",
    "aace_gen_kinds.at",
    "aace_gen_lexer.at",
    "aace_gen_parser.at",
    "aace_gen_ast.at",
)

STATIC_TOOL_KEYS = ("aac", "aav", "aa2r", "auto_parser_auto")
ALL_TOOL_KEYS = ("aac", "ace_aac_bridge", "aav", "aa2r", "auto_parser_auto")


def native_target() -> str:
    arch = platform.machine().lower()
    if sys.platform == "win32" and arch in ("amd64", "x86_64") and struct.calcsize("P") == 8:
        return WINDOWS_TARGET
    if sys.platform == "linux" and arch == "aarch64":
        return TARGET_TRIPLE
    raise ValueError(f"unsupported execution host: {sys.platform}/{arch}")


def is_link(path: Path) -> bool:
    try:
        meta = path.lstat()
    except FileNotFoundError:
        return False
    return stat.S_ISLNK(meta.st_mode) or bool(getattr(meta, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT)


def clean_output(path: Path) -> Path:
    """Never follow links, overwrite an existing tree, or stage inside a repository."""
    path = path.absolute()
    if any(is_link(part) for part in (path, *path.parents)):
        raise ValueError(f"linked output path: {path}")
    if any((part / ".git").exists() for part in (path, *path.parents)):
        raise ValueError(f"output must be outside source checkouts: {path}")
    if path.exists() and any(path.iterdir()):
        raise ValueError(f"expected empty output directory: {path}")
    path.mkdir(parents=True, exist_ok=True)
    return path.resolve()


def inspect_pe_x64(data: bytes) -> dict[str, Any]:
    """Check an executable, not just its DOS stub or declared machine."""
    invalid = {"valid": False, "code": "aace.sdk/invalid-pe"}
    wrong = {"valid": False, "code": "aace.sdk/wrong-target"}
    if data.startswith(b"\x7fELF"):
        return wrong
    if len(data) < 64 or not data.startswith(b"MZ"):
        return invalid
    pe, = struct.unpack_from("<I", data, 60)
    if pe < 64 or pe + 24 > len(data) or data[pe:pe+4] != b"PE\0\0":
        return invalid
    machine, count, opt_len, flags = struct.unpack_from("<HH12xHH", data, pe+4)
    if machine != 0x8664:
        return wrong
    opt = pe + 24
    table = opt + opt_len
    if not 0 < count <= 96 or opt_len < 112 or table + 40 * count > len(data):
        return invalid
    if flags & 0x2002 != 2 or struct.unpack_from("<H", data, opt)[0] != 0x20B:
        return invalid
    entry, = struct.unpack_from("<I", data, opt+16)
    executable = False
    sections = []
    for i in range(count):
        start, size, offset, attrs = struct.unpack_from("<III12xI", data, table + 40*i + 12)
        if size and (offset < table + 40*count or offset + size > len(data)):
            return invalid
        sections.append((start, size, offset))
        if start <= entry < start + size and attrs & 0x20000000:
            executable = True
    if not entry or not executable:
        return invalid
    # Resolve the import table through section RVAs. Dependency filenames
    # must be leaf names, never an application or development directory.
    def raw_offset(rva: int, amount: int) -> int | None:
        for start, size, offset in sections:
            if start <= rva and rva + amount <= start + size:
                return offset + rva - start
        return None

    imports = set()
    directories, = struct.unpack_from("<I", data, opt+108)
    if directories > (opt_len - 112) // 8:
        return invalid
    if directories >= 2:
        rva, size = struct.unpack_from("<II", data, opt+120)
        if rva or size:
            off = raw_offset(rva, size)
            if off is None or not 20 <= size <= 1024*1024:
                return invalid
            for pos in range(off, off+size-19, 20):
                if data[pos:pos+20] == bytes(20):
                    break
                name, = struct.unpack_from("<I", data, pos+12)
                index = raw_offset(name, 1)
                if index is None:
                    return invalid
                end = data.find(b"\0", index, index+256)
                if end <= index or raw_offset(name, end-index+1) is None:
                    return invalid
                try:
                    dll = data[index:end].decode("ascii").lower()
                except UnicodeError:
                    return invalid
                if not dll.endswith(".dll") or any(c in dll for c in "/\\:"):
                    return invalid
                imports.add(dll)
            else:
                return invalid
    return {"valid": True, "machine_name": "IMAGE_FILE_MACHINE_AMD64", "machine": machine,
            "imports": sorted(imports)}


def audit_windows_closure(root: Path) -> dict[str, Any]:
    """Audit all published bytes and require PE dependencies from the host OS."""
    if native_target() != WINDOWS_TARGET:
        raise ValueError("native Windows closure audit requires Windows x64")
    system = Path(os.environ["SystemRoot"]) / "System32"
    prefixes = {str(REPO_ROOT), str(Path.home()), str(root.resolve())}
    prefixes.update(str(p) for p in REPO_ROOT.parents if p.name.lower() == "autostack")
    needles = set()
    for value in prefixes:
        for slash in ("/", "\\"):
            marker = value.replace("/", slash).replace("\\", slash).lower()
            for codec in ("utf-8", "utf-16-le"):
                needles.add(marker.encode(codec))
    tools = {}
    count = 0
    for path in sorted(root.rglob("*")):
        if is_link(path):
            raise ValueError(f"linked payload inside Windows closure: {path}")
        if not path.is_file():
            continue
        count += 1
        raw = path.read_bytes()
        rel = path.relative_to(root).as_posix()
        folded = raw.lower()
        if any(marker in folded for marker in needles):
            raise ValueError(f"absolute development path in {rel}: rebuild with source path remapping")
        if path.suffix.lower() == ".exe":
            info = inspect_pe_x64(raw)
            if not info["valid"]:
                raise ValueError(f"invalid PE in closure: {rel}")
            for dll in info["imports"]:
                if not dll.startswith(("api-ms-win-", "ext-ms-win-")) and not (system / dll).is_file():
                    raise ValueError(f"unresolved external dependency {dll} from {rel}")
            tools[rel] = info["imports"]
    return {"files": count, "imports": tools, "development_paths": 0, "links": 0}


def inspect_coff_archive(data: bytes) -> dict[str, Any]:
    invalid = {"valid": False, "code": "aace.sdk/invalid-archive"}
    if not data.startswith(b"!<arch>\n"):
        return invalid
    offset = 8
    objects = 0
    while offset < len(data):
        h = data[offset:offset+60]
        if h[58:] != b"\x60\n" or not h[48:58].strip().isdigit():
            return invalid
        size = int(h[48:58])
        body = data[offset+60:offset+60+size]
        offset += 60 + size + size % 2
        if offset > len(data):
            return invalid
        if h[:16].rstrip() in (b"/", b"//", b"/SYM64/"):
            continue
        if len(body) < 20:
            return invalid
        extended = body.startswith(b"\0\0\xff\xff")
        if struct.unpack_from("<H", body, 6 if extended else 0)[0] != 0x8664:
            return {"valid": False, "code": "aace.sdk/wrong-target"}
        sections, = struct.unpack_from("<H", body, 2)
        if not extended and (not sections or 20 + sections * 40 > size):
            return invalid
        if extended and struct.unpack_from("<H", body, 4)[0] < 2 and struct.unpack_from("<I", body, 12)[0] > size-20:
            return invalid
        objects += 1
    if not objects:
        return invalid
    return {"valid": True, "objects": objects}


def utc_now_iso() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> tuple[str, int]:
    h = hashlib.sha256()
    total = 0
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
            total += len(chunk)
    return h.hexdigest(), total


def is_hex64(val: Any) -> bool:
    return isinstance(val, str) and len(val) == 64 and all(c in "0123456789abcdef" for c in val)


def aggregate_entries_sha256(entries: list[dict[str, Any]]) -> str:
    pairs = sorted((e["rel_path"], e["sha256"]) for e in entries)
    h = hashlib.sha256()
    for rel, sha in pairs:
        h.update(f"{rel}\t{sha}\n".encode("utf-8"))
    return h.hexdigest()


def compute_sdk_digest(manifest: dict[str, Any]) -> str:
    """Exact mirror of `auto_host_runtime::aace_cli::compute_sdk_digest`."""
    h = hashlib.sha256()
    for key in (
        "schema",
        "sdk_version",
        "target_triple",
        "frontend_mode",
        "frontend_profile",
        "frontend_digest",
        "stdlib_digest",
        "default_product_impl",
    ):
        val = str(manifest[key])
        h.update(f"{key}={val}\n".encode("utf-8"))
    tools = manifest["tools"]
    for key in ALL_TOOL_KEYS:
        entry = tools[key]
        h.update(f"tool.{key}\t{entry['rel_path']}\t{entry['sha256']}\n".encode("utf-8"))
    for label, field in (
        ("frontend", "frontend_files"),
        ("stdlib", "stdlib_files"),
        ("runtime", "runtime_archives"),
        ("grammar", "grammar_files"),
    ):
        agg = aggregate_entries_sha256(manifest.get(field, []))
        h.update(f"{label}={agg}\n".encode("utf-8"))
    return h.hexdigest()


def inspect_elf64_bytes(data: bytes) -> dict[str, Any]:
    """Parse ELF64 header and program headers to verify EM_AARCH64 and PT_INTERP/PT_DYNAMIC."""
    if len(data) < 64 or data[0:4] != b"\x7fELF":
        return {"is_elf": False, "error": "missing ELF magic"}
    ei_class = data[4]
    ei_data = data[5]
    if ei_class != 2 or ei_data != 1:
        return {
            "is_elf": True,
            "elf64_le": False,
            "error": f"expected ELF64 LE (2,1), got ({ei_class},{ei_data})",
        }
    e_type, e_machine = struct.unpack_from("<HH", data, 16)
    e_phoff = struct.unpack_from("<Q", data, 32)[0]
    e_phentsize, e_phnum = struct.unpack_from("<HH", data, 54)
    has_interp = False
    has_dynamic = False
    has_load = False
    if e_phnum and (e_phentsize < 56 or e_phoff < 64 or e_phoff + e_phentsize * e_phnum > len(data)):
        return {"is_elf": True, "elf64_le": False, "error": "malformed program header table"}
    if e_phnum:
        for i in range(e_phnum):
            p_type = struct.unpack_from("<I", data, e_phoff + i * e_phentsize)[0]
            if p_type == 1:
                off, size = struct.unpack_from("<Q16xQ", data, e_phoff + i * e_phentsize + 8)
                if off + size > len(data):
                    return {"is_elf": True, "elf64_le": False, "error": "truncated PT_LOAD"}
                has_load = has_load or size > 0
            elif p_type == 3:
                has_interp = True
            elif p_type == 2:
                has_dynamic = True
    machine_name = {
        ELF_MACHINE_AARCH64: "EM_AARCH64",
        ELF_MACHINE_X86_64: "EM_X86_64",
    }.get(e_machine, f"EM_{e_machine}")
    return {
        "is_elf": True,
        "elf64_le": True,
        "e_type": e_type,
        "e_machine": e_machine,
        "machine_name": machine_name,
        "has_pt_interp": has_interp,
        "has_pt_load": has_load,
        "has_pt_dynamic": has_dynamic,
        "static_elf": (not has_interp) and (not has_dynamic),
    }


def inspect_archive_bytes(data: bytes, machine: int = ELF_MACHINE_AARCH64) -> dict[str, Any]:
    """Validate every ar member, preserving the Spark single-object check."""
    names: set[str] = set()
    count = 0

    def result(valid: bool, error: str | None = None) -> dict[str, Any]:
        return {
            "valid_archive": valid, "elf_members": count, "machines": sorted(names),
            "matches_target": valid and error is None,
            "all_aarch64": valid and names == {"EM_AARCH64"}, "error": error,
        }

    if data.startswith(b"\x7fELF") and machine == ELF_MACHINE_AARCH64:
        info = inspect_elf64_bytes(data)
        names.add(info.get("machine_name", "unknown"))
        count = 1
        return result(info.get("elf64_le", False), None if info.get("e_machine") == machine else "wrong ELF target")
    if not data.startswith(b"!<arch>\n"):
        return result(False, "not an ar archive")
    pos = 8
    while pos < len(data):
        hdr = data[pos:pos+60]
        if hdr[58:] != b"\x60\n" or not hdr[48:58].strip().isdigit():
            return result(False, f"bad ar header at {pos}")
        size = int(hdr[48:58])
        member = data[pos+60:pos+60+size]
        pos += 60 + size + size % 2
        if pos > len(data):
            return result(False, "truncated ar member")
        if hdr[:16].rstrip() in (b"/", b"//", b"/SYM64/"):
            continue
        if not member.startswith(b"\x7fELF"):
            if machine == ELF_MACHINE_AARCH64:
                continue  # Historic Spark archives may contain non-ELF metadata.
            return result(False, "unexpected non-ELF member")
        info = inspect_elf64_bytes(member)
        names.add(info.get("machine_name", "unknown"))
        count += 1
        if not info.get("elf64_le") or info.get("e_machine") != machine:
            return result(True, f"wrong ELF member {info.get('machine_name')} for machine {machine}")
        if machine == ELF_MACHINE_X86_64 and info.get("e_type") != 1:
            return result(False, "expected an ELF relocatable object")
    return result(count > 0, None if count else "archive contains 0 ELF members")


def validate_relative_clean_path(rel: Any, field: str) -> str | None:
    if not isinstance(rel, str) or not rel:
        return f"aace.sdk/invalid-path: {field} must be a non-empty string"
    if "\x00" in rel:
        return f"aace.sdk/invalid-path: {field} contains NUL"
    if rel.startswith("/") or rel.startswith("\\") or (len(rel) >= 2 and rel[1] == ":"):
        return f"aace.sdk/absolute-path-forbidden: {field} (`{rel}`) must be relative"
    if "\\" in rel:
        return f"aace.sdk/invalid-path: {field} (`{rel}`) must use POSIX `/`"
    parts = PurePosixPath(rel).parts
    if any(p == ".." for p in parts):
        return f"aace.sdk/path-traversal-forbidden: {field} (`{rel}`) contains `..`"
    if ":" in rel or any(p in ("", ".") for p in rel.split("/")):
        return f"aace.sdk/invalid-path: {field} (`{rel}`) has invalid segment"
    return None


def validate_sdk_dir(sdk_root: Path, target: str = TARGET_TRIPLE) -> dict[str, Any]:
    """Strict Python validator mirroring `auto_host_runtime::aace_cli::validate_sdk_manifest`."""
    errors: list[dict[str, str]] = []

    def add_err(code: str, detail: str) -> None:
        errors.append({"code": code, "detail": detail})

    if target not in SUPPORTED_TARGETS:
        add_err("aace.sdk/wrong-target", f"unsupported target: {target}")
        return {"valid": False, "errors": errors}
    windows = target == WINDOWS_TARGET
    if not sdk_root.exists():
        add_err("aace.sdk/missing-root", f"SDK root does not exist: {sdk_root}")
        return {"valid": False, "errors": errors}
    if any(is_link(p) for p in (sdk_root, *sdk_root.parents)):
        add_err("aace.sdk/symlink-forbidden", f"SDK root is a symlink: {sdk_root}")
        return {"valid": False, "errors": errors}
    if not sdk_root.is_dir():
        add_err("aace.sdk/missing-root", f"SDK root is not a directory: {sdk_root}")
        return {"valid": False, "errors": errors}

    # Scan for symlinks anywhere under sdk_root
    for base, dirs, files in os.walk(sdk_root, followlinks=False):
        bp = Path(base)
        for name in sorted(dirs) + sorted(files):
            p = bp / name
            if is_link(p):
                add_err("aace.sdk/symlink-forbidden", f"symlink inside SDK: {p.relative_to(sdk_root).as_posix()}")
                if name in dirs:
                    dirs.remove(name)

    if errors:
        return {"valid": False, "errors": errors}
    mpath = sdk_root / SDK_MANIFEST_FILENAME
    if not mpath.is_file() or is_link(mpath):
        add_err("aace.sdk/missing-manifest", f"missing {SDK_MANIFEST_FILENAME}")
        return {"valid": False, "errors": errors}

    try:
        manifest = json.loads(mpath.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        add_err("aace.sdk/bad-manifest", f"malformed JSON: {exc}")
        return {"valid": False, "errors": errors}

    if not isinstance(manifest, dict):
        add_err("aace.sdk/bad-manifest", "manifest root must be a JSON object")
        return {"valid": False, "errors": errors}

    for field in ("frontend_digest", "stdlib_digest", "sdk_digest"):
        if not is_hex64(manifest.get(field)):
            add_err("aace.sdk/bad-manifest", f"invalid {field}")
    if manifest.get("schema") != SDK_MANIFEST_SCHEMA:
        add_err("aace.sdk/bad-schema", f"expected `{SDK_MANIFEST_SCHEMA}`, got {manifest.get('schema')!r}")
    if manifest.get("target_triple") != target:
        add_err("aace.sdk/wrong-target", f"expected `{target}`, got {manifest.get('target_triple')!r}")
    if not isinstance(manifest.get("sdk_version"), str) or not manifest.get("sdk_version", "").strip():
        add_err("aace.sdk/bad-manifest", "sdk_version must be nonempty")
    if manifest.get("frontend_profile") != "aac":
        add_err("aace.sdk/bad-manifest", "frontend_profile must be aac")
    if manifest.get("frontend_mode") != FRONTEND_MODE:
        add_err("aace.sdk/bad-frontend-mode", f"expected `{FRONTEND_MODE}`, got {manifest.get('frontend_mode')!r}")
    if manifest.get("handwritten_syntax_files") != 0:
        add_err("aace.sdk/handwritten-syntax-forbidden", f"handwritten_syntax_files must be 0, got {manifest.get('handwritten_syntax_files')!r}")
    if manifest.get("race_crates_count") != 0:
        add_err("aace.sdk/race-forbidden", f"race_crates_count must be 0, got {manifest.get('race_crates_count')!r}")
    if manifest.get("default_product_impl") != DEFAULT_PRODUCT_IMPL:
        add_err("aace.sdk/policy-violation", f"default_product_impl must be `{DEFAULT_PRODUCT_IMPL}`, got {manifest.get('default_product_impl')!r}")

    cache_iso = manifest.get("cache_isolation")
    if not isinstance(cache_iso, dict):
        add_err("aace.cache/invalid-namespace", "missing cache_isolation object")
    else:
        if cache_iso.get("ace_impl") != "auto" or cache_iso.get("shared_with_race") is not False:
            add_err("aace.cache/race-collision", "cache_isolation must set ace_impl='auto' and shared_with_race=false")
        a_ns = str(cache_iso.get("aace_cache_namespace_prefix", "")).strip().rstrip("/")
        r_ns = str(cache_iso.get("race_cache_namespace", "")).strip().rstrip("/")
        if windows:
            a_ns, r_ns = a_ns.casefold(), r_ns.casefold()
        if target != TARGET_TRIPLE and (a_ns != f"cache/aace/{target}" or r_ns != f"cache/race/{target}"):
            add_err("aace.cache/invalid-namespace", "namespace must identify the SDK target")
        if not a_ns or not r_ns:
            add_err("aace.cache/invalid-namespace", "empty cache namespace prefix")
        elif a_ns == r_ns or a_ns.startswith(r_ns + "/") or r_ns.startswith(a_ns + "/"):
            add_err("aace.cache/race-collision", f"AACE namespace `{a_ns}` overlaps RACE `{r_ns}`")

    declared: set[str] = set()
    def check_entry(entry: Any, field: str, is_tool: bool = False, is_archive: bool = False) -> None:
        if not isinstance(entry, dict):
            add_err("aace.sdk/bad-manifest", f"{field} must be an object")
            return
        rel = entry.get("rel_path")
        path_err = validate_relative_clean_path(rel, field)
        if path_err:
            code, detail = path_err.split(": ", 1)
            add_err(code, detail)
            return
        if not is_hex64(entry.get("sha256")):
            add_err("aace.sdk/bad-manifest", f"{field}.sha256 must be 64-hex")
            return
        if rel in declared:
            add_err("aace.sdk/bad-manifest", f"duplicate path: {rel}")
            return
        declared.add(rel)
        full = sdk_root / rel
        if is_link(full):
            add_err("aace.sdk/symlink-forbidden", f"{field} (`{rel}`) is a symlink")
            return
        if not full.is_file():
            add_err("aace.sdk/missing-file", f"missing {field} at `{rel}`")
            return
        actual_sha, actual_size = sha256_file(full)
        if actual_size != entry.get("size_bytes") or actual_sha != entry.get("sha256"):
            add_err(
                "aace.sdk/digest-mismatch",
                f"{field} (`{rel}`) integrity mismatch (expected sha={entry.get('sha256')} size={entry.get('size_bytes')}, got sha={actual_sha} size={actual_size})",
            )
            return
        if windows and (is_tool or is_archive):
            info = (inspect_pe_x64 if is_tool else inspect_coff_archive)(full.read_bytes())
            if not info["valid"]:
                add_err(info["code"], f"{field}: expected AMD64 PE/COFF")
            elif (not rel.endswith(".exe" if is_tool else ".lib")
                  or bool(entry.get("executable")) != is_tool
                  or "elf_machine" in entry or "static_elf" in entry):
                add_err("aace.sdk/bad-manifest", f"{field}: invalid PE/COFF descriptor")
            return
        if is_tool:
            raw = full.read_bytes()
            info = inspect_elf64_bytes(raw)
            if not info.get("elf64_le"):
                add_err("aace.sdk/invalid-elf", f"{field}: {info.get('error')}")
            elif info.get("e_machine") != ELF_TARGETS[target]:
                add_err("aace.sdk/wrong-target", f"{field} targets {info.get('machine_name')}, expected {target}")
            elif target == GUEST_TARGET and (info.get("e_type") not in (2, 3) or not info.get("has_pt_load")):
                add_err("aace.sdk/invalid-elf", f"{field} is not a loadable ELF executable")
            elif target == GUEST_TARGET and (entry.get("elf_machine") != "EM_X86_64" or entry.get("static_elf") != info["static_elf"]):
                add_err("aace.sdk/bad-manifest", f"{field}: inconsistent ELF metadata")
            elif (field != "tools.ace_aac_bridge" or entry.get("static_elf") is True) and not info.get("static_elf"):
                add_err("aace.sdk/non-static-elf", f"{field} must be static (PT_INTERP=0, PT_DYNAMIC=0)")
        if is_archive:
            raw = full.read_bytes()
            ainfo = inspect_archive_bytes(raw, ELF_TARGETS[target])
            if not ainfo.get("valid_archive"):
                add_err("aace.sdk/invalid-archive", f"{field}: {ainfo.get('error')}")
            elif not ainfo.get("matches_target"):
                add_err("aace.sdk/wrong-target", f"{field}: {ainfo.get('error')}")

    expected_names = {
        "aac": "aac1053-compile.exe", "ace_aac_bridge": "ace-aac-bridge.exe",
        "aav": "aav.exe" if windows else "aav", "aa2r": "aa2r.exe" if windows else "aa2r",
        "auto_parser_auto": "auto-parser-auto.exe" if windows else "auto-parser-auto.elf",
    }
    tools = manifest.get("tools")
    if not isinstance(tools, dict):
        add_err("aace.sdk/bad-manifest", "missing tools object")
    else:
        for tkey in ALL_TOOL_KEYS:
            if tkey not in tools:
                add_err("aace.sdk/missing-file", f"missing required tool `{tkey}`")
            else:
                check_entry(tools[tkey], f"tools.{tkey}", is_tool=True)
                if target != TARGET_TRIPLE and isinstance(tools[tkey], dict) and tools[tkey].get("rel_path") != "bin/" + expected_names[tkey]:
                    add_err("aace.sdk/bad-manifest", f"wrong executable path for {tkey}")

    for group, is_arch in (
        ("frontend_files", False),
        ("stdlib_files", False),
        ("runtime_archives", True),
        ("grammar_files", False),
    ):
        items = manifest.get(group, [])
        if not isinstance(items, list) or (not items and (group != "grammar_files" or target != TARGET_TRIPLE)):
            add_err("aace.sdk/missing-file", f"{group} must be a non-empty list")
            continue
        if isinstance(items, list):
            for idx, entry in enumerate(items):
                check_entry(entry, f"{group}[{idx}]", is_archive=is_arch)
                if target != TARGET_TRIPLE and not is_arch and isinstance(entry, dict):
                    if entry.get("executable") or not str(entry.get("rel_path")).endswith(".at"):
                        add_err("aace.sdk/bad-manifest", f"invalid SDK source in {group}")

    if target in (WINDOWS_TARGET, GUEST_TARGET):
        if not errors:
            if {f["rel_path"] for f in manifest["frontend_files"]} != {f"frontend/aac/{name}" for name in GENERATED_FRONTEND_FILES}:
                add_err("aace.sdk/missing-file", "generated AAC frontend requires all five modules")
            if [f["rel_path"] for f in manifest["grammar_files"]] != ["grammars/auto-source.at"]:
                add_err("aace.sdk/missing-file", "expected offline base grammar")
            if len(manifest["runtime_archives"]) != 2:
                add_err("aace.sdk/bad-manifest", "unexpected runtime archive set")
        for lib in (WINDOWS_RUNTIMES if windows else SPARK_RUNTIMES):
            if f"lib/runtime-dev/{lib}" not in declared:
                add_err("aace.sdk/missing-file", f"missing runtime: {lib}")
        allowed = declared | {SDK_MANIFEST_FILENAME, "cache-key.json"}
        for path in sdk_root.rglob("*"):
            if path.is_file() and path.relative_to(sdk_root).as_posix() not in allowed:
                add_err("aace.sdk/unlisted-file", f"undeclared SDK file: {path.name}")
        try:
            ck = json.loads((sdk_root / "cache-key.json").read_bytes())
        except (OSError, ValueError):
            ck = None
        if m8_audit.validate_cache_isolation(ck) or ck.get("target_triple") != target:
            add_err("aace.cache/invalid-namespace", "missing or incompatible cache-key.json")
        elif not errors:
            ns = ck["cache_namespace"]
            if (not ns.startswith(f"cache/aace/{target}/") or not ns.endswith(str(manifest.get("sdk_digest"))[:12])
                    or validate_relative_clean_path(ns, "cache_namespace")
                    or ck["race_cache_namespace"] != f"cache/race/{target}/race-default"
                    or ck.get("race_cache_key") != f"race:{target}:race-default"
                    or not str(ck.get("cache_key")).startswith(f"aace:{target}:")
                    or not str(ck.get("cache_key")).endswith(str(manifest.get("sdk_digest"))[:16])
                    or ck["frontend_identity"] != f"{FRONTEND_MODE}@{str(manifest.get('frontend_digest'))[:12]}"):
                add_err("aace.cache/invalid-namespace", "cache metadata not bound to this SDK")
    # Aggregate digests
    if not errors:
        if aggregate_entries_sha256(manifest["frontend_files"]) != manifest.get("frontend_digest"):
            add_err("aace.sdk/digest-mismatch", "frontend_digest mismatch")
        if aggregate_entries_sha256(manifest["stdlib_files"]) != manifest.get("stdlib_digest"):
            add_err("aace.sdk/digest-mismatch", "stdlib_digest mismatch")
        if compute_sdk_digest(manifest) != manifest.get("sdk_digest"):
            add_err("aace.sdk/digest-mismatch", "sdk_digest mismatch")

    return {
        "valid": len(errors) == 0,
        "sdk_root": str(sdk_root),
        "sdk_version": manifest.get("sdk_version"),
        "sdk_digest": manifest.get("sdk_digest"),
        "errors": errors,
    }


def _default_prepared_paths() -> dict[str, Path]:
    home = Path.home()
    p1508 = home / "autostack/plan-artifacts/plan-1508"
    p1510 = Path(os.environ.get("AUTO_PLAN_ARTIFACTS", str(home / "autostack/plan-artifacts/plan-1510")))
    return {
        "aac": p1508 / "three-gen/gen2/compile/aac1053-compile.exe",
        "bridge": p1508 / "three-gen/gen2/compile/ace-aac-bridge.exe",
        "aav": p1510 / "prep/aav/aav",
        "aa2r": p1510 / "prep/aa2r/aa2r",
        "auto_parser_auto": p1508 / "three-gen/generator/gen1/auto-parser-auto.elf",
        "runtime_dir": p1510 / "prep/runtime-dev",
    }


def _copy_regular_no_symlink(src: Path, dst: Path, executable: bool = False) -> None:
    if any(is_link(p) for p in (src, *src.parents)):
        raise ValueError(f"refusing to package symlink source: {src}")
    if not src.is_file():
        raise FileNotFoundError(f"missing source artifact: {src}")
    dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dst, follow_symlinks=False)
    if executable:
        dst.chmod(0o755)
    else:
        dst.chmod(0o644)


def _entry_for_file(sdk_root: Path, rel: str, executable: bool = False, check_elf: bool = False, check_ar: bool = False, target: str = TARGET_TRIPLE) -> dict[str, Any]:
    full = sdk_root / rel
    sha, size = sha256_file(full)
    entry: dict[str, Any] = OrderedDict([
        ("rel_path", rel),
        ("sha256", sha),
        ("size_bytes", size),
        ("executable", executable),
    ])
    if check_elf:
        info = inspect_elf64_bytes(full.read_bytes())
        if not info.get("elf64_le") or info.get("e_machine") != ELF_TARGETS[target]:
            raise ValueError(f"tool `{rel}` failed {target} ELF64 check: {info}")
        entry["elf_machine"] = info["machine_name"]
        entry["static_elf"] = bool(info["static_elf"])
    elif check_ar:
        ainfo = inspect_archive_bytes(full.read_bytes(), ELF_TARGETS[target])
        if not ainfo.get("valid_archive") or not ainfo.get("matches_target"):
            raise ValueError(f"runtime archive `{rel}` failed {target} archive check: {ainfo}")
        entry["elf_machine"] = ainfo["machines"][0]
    return entry


def build_sdk(
    out_dir: Path,
    aac_bin: Path,
    bridge_bin: Path,
    aav_bin: Path,
    aa2r_bin: Path,
    apa_bin: Path,
    runtime_dir: Path,
    sdk_version: str = "0.6.0-m8.1",
    repo_root: Path = REPO_ROOT,
    target: str = TARGET_TRIPLE,
) -> dict[str, Any]:
    """Assemble a clean, relocatable, symlink-free native offline AACE SDK.

    NEVER implicitly invokes `cargo build` or compilers: missing prebuilt inputs
    fail closed with explicit preparation commands.
    """
    if target not in SUPPORTED_TARGETS:
        raise ValueError(f"unsupported SDK target: {target}")
    windows = target == WINDOWS_TARGET
    runtimes = WINDOWS_RUNTIMES if windows else SPARK_RUNTIMES
    missing_hints = []
    required_inputs = [
        ("aac", aac_bin, "PLAN-1508 gen2 compile binary (`$HOME/autostack/plan-artifacts/plan-1508/three-gen/gen2/compile/aac1053-compile.exe`)"),
        ("ace_aac_bridge", bridge_bin, "PLAN-1508 bridge binary (`$HOME/autostack/plan-artifacts/plan-1508/three-gen/gen2/compile/ace-aac-bridge.exe`)"),
        ("aav", aav_bin, "Run: `cargo run --offline --locked -p ace-av --example prepare_m7_aav -- $AUTO_PLAN_ARTIFACTS/prep/aav`"),
        ("aa2r", aa2r_bin, "Run: `cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r -- $AUTO_PLAN_ARTIFACTS/prep/aa2r`"),
        ("auto_parser_auto", apa_bin, "PLAN-1508 direct-AAC generator (`$HOME/autostack/plan-artifacts/plan-1508/three-gen/generator/gen1/auto-parser-auto.elf`)"),
        *((name, runtime_dir / name, "Build the matching runtime-dev libraries") for name in (runtimes if target != TARGET_TRIPLE else runtimes[:1])),
    ]
    for label, path, hint in required_inputs:
        if not path.is_file():
            missing_hints.append(f"  - {label}: missing `{path}`\n    Prep: {hint}")
    if missing_hints:
        raise FileNotFoundError(
            "PREPARATION_REQUIRED: refusing implicit compilation inside m8_sdk_package.py.\n"
            + "\n".join(missing_hints)
        )

    out_dir = clean_output(out_dir)

    # 1. Native PE tools, or ELF64 tools with the pure Auto static-link requirement.
    tool_map = [
        ("aac", aac_bin, "bin/aac1053-compile.exe", True),
        ("ace_aac_bridge", bridge_bin, "bin/ace-aac-bridge.exe", False),
        ("aav", aav_bin, "bin/aav", True),
        ("aa2r", aa2r_bin, "bin/aa2r", True),
        ("auto_parser_auto", apa_bin, "bin/auto-parser-auto.elf", True),
    ]
    tools_entries: dict[str, Any] = OrderedDict()
    for key, src, rel, must_be_static in tool_map:
        if windows:
            rel = str(PurePosixPath(rel).with_suffix(".exe"))
        _copy_regular_no_symlink(src, out_dir / rel, executable=True)
        entry = _entry_for_file(out_dir, rel, executable=True, check_elf=not windows, target=target)
        if not windows and must_be_static and not entry.get("static_elf"):
            raise ValueError(f"pure-Auto tool `{key}` ({src}) must be static ELF64 (0 PT_INTERP, 0 PT_DYNAMIC)")
        tools_entries[key] = entry

    # 2. Generated 5-module frontend profile (`aac`, 0 handwritten syntax files)
    gen_src = repo_root / "tests/aac-syntax/fixtures/aace-frontend/aac"
    frontend_entries: list[dict[str, Any]] = []
    for fname in GENERATED_FRONTEND_FILES:
        src = gen_src / fname
        rel = f"frontend/aac/{fname}"
        _copy_regular_no_symlink(src, out_dir / rel, executable=False)
        frontend_entries.append(_entry_for_file(out_dir, rel))

    # 3. Clean stdlib `.at` sources (excluding any handwritten syntax files)
    stdlib_entries: list[dict[str, Any]] = []
    for sub_src, sub_dst in (
        (repo_root / "stdlib/ace/std", "stdlib/std"),
        (repo_root / "stdlib/ace/sys", "stdlib/sys"),
    ):
        if sub_src.is_dir():
            for src in sorted(sub_src.glob("*.at")):
                rel = f"{sub_dst}/{src.name}"
                _copy_regular_no_symlink(src, out_dir / rel, executable=False)
                stdlib_entries.append(_entry_for_file(out_dir, rel))

    # 4. Native runtime-dev static archives
    runtime_entries: list[dict[str, Any]] = []
    for ar_name in runtimes:
        src = runtime_dir / ar_name
        if src.is_file():
            rel = f"lib/runtime-dev/{ar_name}"
            _copy_regular_no_symlink(src, out_dir / rel, executable=False)
            runtime_entries.append(_entry_for_file(out_dir, rel, check_ar=not windows, target=target))

    # 5. Offline grammar source for `gen-frontend`
    grammar_entries: list[dict[str, Any]] = []
    grammar_src = repo_root / "grammars/auto-source.at"
    if grammar_src.is_file():
        rel = "grammars/auto-source.at"
        _copy_regular_no_symlink(grammar_src, out_dir / rel, executable=False)
        grammar_entries.append(_entry_for_file(out_dir, rel))

    frontend_digest = aggregate_entries_sha256(frontend_entries)
    stdlib_digest = aggregate_entries_sha256(stdlib_entries)

    manifest: dict[str, Any] = OrderedDict([
        ("schema", SDK_MANIFEST_SCHEMA),
        ("sdk_version", sdk_version),
        ("sdk_digest", ""),
        ("target_triple", target),
        ("frontend_mode", FRONTEND_MODE),
        ("frontend_profile", "aac"),
        ("frontend_digest", frontend_digest),
        ("stdlib_digest", stdlib_digest),
        ("handwritten_syntax_files", 0),
        ("race_crates_count", 0),
        ("default_product_impl", DEFAULT_PRODUCT_IMPL),
        ("tools", tools_entries),
        ("frontend_files", frontend_entries),
        ("stdlib_files", stdlib_entries),
        ("runtime_archives", runtime_entries),
        ("grammar_files", grammar_entries),
        ("cache_isolation", OrderedDict([
            ("ace_impl", "auto"),
            ("shared_with_race", False),
            ("aace_cache_namespace_prefix", f"cache/aace/{target}"),
            ("race_cache_namespace", f"cache/race/{target}"),
        ])),
    ])
    manifest["sdk_digest"] = compute_sdk_digest(manifest)
    (out_dir / SDK_MANIFEST_FILENAME).write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )

    # Also emit `cache-key.json` so `m8_isolation_audit.py --audit-closure` verifies cache isolation automatically.
    cache_key_doc = OrderedDict([
        ("ace_impl", "auto"),
        ("frontend_identity", f"{FRONTEND_MODE}@{frontend_digest[:12]}"),
        ("target_triple", target),
        ("shared_with_race", False),
        ("cache_namespace", f"cache/aace/{target}/{manifest['sdk_digest'][:12]}"),
        ("race_cache_namespace", f"cache/race/{target}/race-default"),
        ("cache_key", f"aace:{target}:{manifest['sdk_digest'][:16]}"),
        ("race_cache_key", f"race:{target}:race-default"),
    ])
    (out_dir / "cache-key.json").write_text(
        json.dumps(cache_key_doc, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )

    # Self-verify both our own strict SDK validator and PLAN-1507 closure isolation audit!
    val = validate_sdk_dir(out_dir, target)
    if not val["valid"]:
        raise RuntimeError(f"newly built SDK failed validation: {val['errors']}")
    audit = m8_audit.audit_clean_closure(out_dir)
    if not audit["passed"]:
        raise RuntimeError(f"newly built SDK failed M8 isolation audit: {audit['violations']}")

    return {
        "ok": True,
        "target_triple": target,
        "sdk_root": str(out_dir),
        "sdk_version": sdk_version,
        "sdk_digest": manifest["sdk_digest"],
        "frontend_digest": frontend_digest,
        "stdlib_digest": stdlib_digest,
        "tools_count": len(tools_entries),
        "frontend_files_count": len(frontend_entries),
        "stdlib_files_count": len(stdlib_entries),
        "runtime_archives_count": len(runtime_entries),
        "isolation_audit_passed": audit["passed"],
        "isolation_files_scanned": audit["stats"]["files_scanned"],
        "isolation_symlinks_found": audit["stats"]["symlinks_found"],
    }


def _find_cli_binary(explicit: Path | None) -> Path:
    if explicit is not None:
        if is_link(explicit) or not explicit.is_file():
            raise FileNotFoundError(f"m8-aace-cli binary missing at {explicit}")
        return explicit.resolve()
    candidates = [
        REPO_ROOT / "target/debug/examples/m8-aace-cli",
        REPO_ROOT / "target/release/examples/m8-aace-cli",
    ]
    for cand in candidates:
        if os.name == "nt":
            cand = cand.with_suffix(".exe")
        if cand.is_file() and not is_link(cand):
            return cand.resolve()
    raise FileNotFoundError(
        "PREPARATION_REQUIRED: m8-aace-cli binary missing.\n"
        "Run: `cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli`"
    )


def _find_minimal_env(extra: dict[str, str] | None = None) -> dict[str, str]:
    """Minimal PATH environment with CARGO_NET_OFFLINE=true and no repo leaks."""
    cargo_bin = Path.home() / ".cargo/bin"
    if os.name == "nt":
        env = {k: os.environ[k] for k in (
            "SystemRoot", "WINDIR", "USERPROFILE", "TEMP", "TMP", "APPDATA",
            "LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)", "ProgramData",
            "RUSTUP_HOME", "CARGO_HOME", "AC741_RUST_LLD", "AC741_SDK_UM_LIB",
        ) if k in os.environ}
        cargo_bin = Path(env.get("CARGO_HOME", Path.home() / ".cargo")) / "bin"
        env["PATH"] = os.pathsep.join([str(cargo_bin), str(Path(env["SystemRoot"]) / "System32")])
        env.update(CARGO_NET_OFFLINE="true", RUSTC_WRAPPER="")
        env.update(extra or {})
        return env
    sysroot_bin = ""
    try:
        sr = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
        lld = Path(sr) / "lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
        if lld.is_file():
            sysroot_bin = str(lld)
    except (OSError, subprocess.CalledProcessError):
        pass
    path_parts = [str(cargo_bin), "/usr/local/bin", "/usr/bin", "/bin"]
    env = {
        "HOME": str(Path.home()),
        "PATH": ":".join(path_parts),
        "CARGO_NET_OFFLINE": "true",
        "RUSTC_WRAPPER": "",
        "LC_ALL": "C",
    }
    if sysroot_bin:
        env["ACE_LINUX_ELF_LINKER"] = sysroot_bin
    if extra:
        env.update(extra)
    return env


def _run_cli(cli_bin: Path, args: list[str], cwd: Path, extra_env: dict[str, str] | None = None) -> tuple[int, dict[str, Any], str]:
    env = _find_minimal_env(extra_env)
    proc = subprocess.run(
        [str(cli_bin), *args],
        cwd=str(cwd),
        env=env,
        capture_output=True,
        text=True, encoding="utf-8",
    )
    stdout = proc.stdout.strip()
    try:
        parsed = json.loads(stdout) if stdout else {}
    except ValueError:
        parsed = {"raw_stdout": stdout, "raw_stderr": proc.stderr}
    return proc.returncode, parsed, proc.stderr


def _make_minimal_x86_64_ar() -> bytes:
    """Build a valid Unix `ar` archive containing one ELF64 EM_X86_64 object for negative controls."""
    elf = bytearray(64)
    elf[0:4] = b"\x7fELF"
    elf[4] = 2  # ELF64
    elf[5] = 1  # LE
    elf[6] = 1
    struct.pack_into("<H", elf, 16, 1)  # ET_REL
    struct.pack_into("<H", elf, 18, ELF_MACHINE_X86_64)
    body = bytes(elf)
    hdr = f"{'bad_x64.o':<16}{0:<12}{0:<6}{0:<6}{100644:<8}{len(body):<10}`\n".encode("ascii")
    return b"!<arch>\n" + hdr + body


def verify_relocated(sdk_src: Path, workdir: Path, cli_override: Path | None = None) -> dict[str, Any]:
    """Copy SDK outside the repo and verify all 5 workflows, dialect regen,
    v1->v2 upgrade, corrupted v2 fail-closed + automatic rollback to v1,
    all negative controls, and default omitted RACE execution."""
    cli_bin = _find_cli_binary(cli_override)
    target = native_target()
    windows = target == WINDOWS_TARGET
    validation = validate_sdk_dir(sdk_src, target)
    if not validation["valid"]:
        raise ValueError(f"refusing invalid SDK before relocation: {validation['errors']}")
    sdk_src = sdk_src.resolve()
    workdir = clean_output(workdir)
    if workdir.is_relative_to(sdk_src):
        raise ValueError("consumer workdir must be outside the SDK")

    # Relocate SDK v1 cleanly (no symlinks)
    sdk_v1 = workdir / "relocated-sdk-v1"
    shutil.copytree(sdk_src, sdk_v1, symlinks=False)
    v1_manifest = json.loads((sdk_v1 / SDK_MANIFEST_FILENAME).read_text(encoding="utf-8"))

    # Create a real multi-module Auto project outside the repo (`main.at` + `util.at`)
    proj_dir = workdir / "user-project"
    proj_dir.mkdir(parents=True, exist_ok=True)
    (proj_dir / "main.at").write_text(
        "use app.util.compute\n"
        "fn main() int {\n"
        "    let base = 10\n"
        "    return compute(base, 4) + 2\n"
        "}\n",
        encoding="utf-8",
    )
    (proj_dir / "util.at").write_text(
        "pub fn compute(a int, b int) int {\n"
        "    var acc = 0\n"
        "    var i = 0\n"
        "    for (i < b) {\n"
        "        acc = acc + a\n"
        "        i = i + 1\n"
        "    }\n"
        "    return acc\n"
        "}\n",
        encoding="utf-8",
    )

    bad_proj_dir = workdir / "invalid-project"
    bad_proj_dir.mkdir(parents=True, exist_ok=True)
    (bad_proj_dir / "main.at").write_text(
        "use app.util.broken\nfn main() int { return broken() }\n", encoding="utf-8"
    )
    (bad_proj_dir / "util.at").write_text(
        "pub fn broken() int { return no_such_ident }\n", encoding="utf-8"
    )

    aace_cache = workdir / "aace-cache"
    race_cache = workdir / "race-cache"
    common_auto = [
        "--ace-impl=auto",
        "--sdk-root", str(sdk_v1),
        "--cache-dir", str(aace_cache),
        "--race-cache-dir", str(race_cache),
    ]

    def assert_zero_race(rec: dict[str, Any], label: str) -> None:
        if rec.get("race_invocations") != 0 or rec.get("project_rs_invocations") != 0:
            raise AssertionError(f"{label}: expected 0 RACE/project.rs invocations, got {rec}")

    receipts: dict[str, Any] = OrderedDict()

    if windows:
        receipts["windows_closure"] = audit_windows_closure(sdk_v1)

    # 1. check (valid multi-module + invalid diagnostics)
    rc, check_rec, stderr = _run_cli(cli_bin, [*common_auto, "check", "--project", str(proj_dir)], workdir)
    if rc != 0 or not check_rec.get("ok") or check_rec.get("verdict") != "clean":
        raise RuntimeError(f"AACE check failed (rc={rc}): {check_rec} stderr={stderr}")
    assert_zero_race(check_rec, "check")
    receipts["check"] = check_rec

    rc_bad, bad_rec, _ = _run_cli(cli_bin, [*common_auto, "check", "--project", str(bad_proj_dir)], workdir)
    if rc_bad == 0 or bad_rec.get("verdict") != "diagnostics" or not bad_rec.get("diagnostics"):
        raise RuntimeError(f"AACE check invalid-project did not emit diagnostics (rc={rc_bad}): {bad_rec}")
    assert_zero_race(bad_rec, "check_invalid")
    receipts["check_diagnostics"] = bad_rec

    # 2. run (aac -> s.abc -> pure-Auto aav)
    rc, run_rec, stderr = _run_cli(cli_bin, [*common_auto, "run", "--project", str(proj_dir)], workdir)
    if rc != 0 or not run_rec.get("ok") or run_rec.get("aav_result") != "i32:42" or run_rec.get("aav_live_allocs") != 0:
        raise RuntimeError(f"AACE run failed (rc={rc}): {run_rec} stderr={stderr}")
    assert_zero_race(run_rec, "run")
    receipts["run"] = run_rec

    # 3. Compile checked ABC, invoke the native bridge, link and execute.
    built_image = workdir / ("out-bin/app.exe" if windows else "out-bin/app.elf")
    rc, build_rec, stderr = _run_cli(
        cli_bin,
        [*common_auto, "build", "--project", str(proj_dir), "--out", str(built_image), "--verify-run"],
        workdir,
    )
    if rc != 0 or not build_rec.get("ok") or build_rec.get("verify_run_exit_code") != 42 or not build_rec.get("pe_x86_64" if windows else "elf_static_aarch64"):
        raise RuntimeError(f"AACE build failed (rc={rc}): {build_rec} stderr={stderr}")
    assert_zero_race(build_rec, "build")
    if windows:
        if not inspect_pe_x64(built_image.read_bytes())["valid"] or sha256_file(built_image)[0] != build_rec.get("pe_sha256"):
            raise RuntimeError("built Windows PE failed identity validation")
    else:
        elf_info = inspect_elf64_bytes(built_image.read_bytes())
        if not elf_info.get("static_elf") or elf_info.get("e_machine") != ELF_MACHINE_AARCH64:
            raise RuntimeError(f"built user ELF64 failed static AArch64 check: {elf_info}")
    receipts["build"] = build_rec

    # 4. emit-rust (aac HIR -> aa2r -> offline Rust project -> cargo build --offline & run)
    rust_out = workdir / "out-rust-proj"
    rc, rust_rec, stderr = _run_cli(
        cli_bin,
        [*common_auto, "emit-rust", "--project", str(proj_dir), "--out-dir", str(rust_out), "--cargo-build-and-run"],
        workdir,
    )
    if rc != 0 or not rust_rec.get("ok") or not rust_rec.get("cargo_build_ok") or rust_rec.get("run_exit_code") != 0 or rust_rec.get("run_stdout") != "value:42":
        raise RuntimeError(f"AACE emit-rust failed (rc={rc}): {rust_rec} stderr={stderr}")
    assert_zero_race(rust_rec, "emit-rust")
    receipts["emit_rust"] = rust_rec

    # 5. gen-frontend (standard `aac` profile byte-exact match + dialect `age-component` rebuild)
    fe_aac_out = workdir / "gen-frontend-aac"
    rc, fe_aac_rec, stderr = _run_cli(
        cli_bin,
        [*common_auto, "gen-frontend", "--profile", "aac", "--out-dir", str(fe_aac_out)],
        workdir,
    )
    if rc != 0 or not fe_aac_rec.get("ok") or len(fe_aac_rec.get("modules", {})) != 5:
        raise RuntimeError(f"AACE gen-frontend(aac) failed (rc={rc}): {fe_aac_rec} stderr={stderr}")
    assert_zero_race(fe_aac_rec, "gen-frontend-aac")
    # Verify byte-exact parity against SDK packaged frontend/aac/*.at
    for fname in GENERATED_FRONTEND_FILES:
        got_sha, _ = sha256_file(fe_aac_out / fname)
        want_sha, _ = sha256_file(sdk_v1 / "frontend/aac" / fname)
        if got_sha != want_sha:
            raise RuntimeError(f"gen-frontend(aac) mismatch on {fname}: got {got_sha} != {want_sha}")
    receipts["gen_frontend_aac"] = fe_aac_rec

    fe_dialect_out = workdir / "gen-frontend-dialect"
    rc, fe_dial_rec, stderr = _run_cli(
        cli_bin,
        [*common_auto, "gen-frontend", "--profile", "age-component", "--out-dir", str(fe_dialect_out)],
        workdir,
    )
    if rc != 0 or not fe_dial_rec.get("ok") or len(fe_dial_rec.get("modules", {})) != 5:
        raise RuntimeError(f"AACE gen-frontend(age-component) failed (rc={rc}): {fe_dial_rec} stderr={stderr}")
    if fe_dial_rec.get("combined_sha256") == fe_aac_rec.get("combined_sha256"):
        raise RuntimeError("dialect profile `age-component` unexpectedly matched `aac` digest")
    assert_zero_race(fe_dial_rec, "gen-frontend-dialect")
    receipts["gen_frontend_dialect"] = fe_dial_rec

    # 6. Upgrade v1 -> v2 & corrupted v2 fail-closed + automatic rollback to v1
    sdk_v2 = workdir / "relocated-sdk-v2"
    shutil.copytree(sdk_v1, sdk_v2, symlinks=False)
    v2_manifest = json.loads((sdk_v2 / SDK_MANIFEST_FILENAME).read_text(encoding="utf-8"))
    v2_manifest["sdk_version"] = "0.6.0-m8.2"
    v2_manifest["sdk_digest"] = compute_sdk_digest(v2_manifest)
    (sdk_v2 / SDK_MANIFEST_FILENAME).write_text(
        json.dumps(v2_manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    v2_key = json.loads((sdk_v2 / "cache-key.json").read_bytes())
    v2_key.update(cache_namespace=f"cache/aace/{target}/{v2_manifest['sdk_digest'][:12]}",
                  cache_key=f"aace:{target}:{v2_manifest['sdk_digest'][:16]}")
    (sdk_v2 / "cache-key.json").write_text(json.dumps(v2_key, indent=2) + "\n", encoding="utf-8")
    if v2_manifest["sdk_digest"] == v1_manifest["sdk_digest"]:
        raise RuntimeError("v2 sdk_digest must differ from v1")

    rc, v2_run_rec, stderr = _run_cli(
        cli_bin,
        [
            "--ace-impl=auto",
            "--sdk-root", str(sdk_v2),
            "--cache-dir", str(aace_cache),
            "--race-cache-dir", str(race_cache),
            "run", "--project", str(proj_dir),
        ],
        workdir,
    )
    if rc != 0 or not v2_run_rec.get("ok") or v2_run_rec.get("aav_result") != "i32:42":
        raise RuntimeError(f"v2 upgraded SDK run failed: {v2_run_rec} stderr={stderr}")
    if v2_run_rec.get("cache_key") == run_rec.get("cache_key"):
        raise RuntimeError("v2 SDK must derive a distinct cache_key from v1")
    assert_zero_race(v2_run_rec, "upgrade_v2")

    # Corrupt v2 (`bin/aav` 1-byte flip), prove fail-closed rejection and automatic rollback to v1
    sdk_v2_corrupt = workdir / "relocated-sdk-v2-corrupt"
    shutil.copytree(sdk_v2, sdk_v2_corrupt, symlinks=False)
    aav_corrupt_path = sdk_v2_corrupt / v2_manifest["tools"]["aav"]["rel_path"]
    raw_aav = bytearray(aav_corrupt_path.read_bytes())
    raw_aav[-1] ^= 0xFF
    aav_corrupt_path.write_bytes(bytes(raw_aav))

    rc_corrupt, corrupt_rec, _ = _run_cli(
        cli_bin,
        [
            "--ace-impl=auto",
            "--sdk-root", str(sdk_v2_corrupt),
            "--cache-dir", str(aace_cache),
            "--race-cache-dir", str(race_cache),
            "run", "--project", str(proj_dir),
        ],
        workdir,
    )
    if rc_corrupt == 0 or corrupt_rec.get("ok") or (corrupt_rec.get("error") or {}).get("code") != "aace.sdk/digest-mismatch":
        raise RuntimeError(f"corrupted v2 was not rejected with digest-mismatch: rc={rc_corrupt} rec={corrupt_rec}")
    assert_zero_race(corrupt_rec, "corrupt_v2")
    if corrupt_rec.get("aace_invocations") != 0:
        raise RuntimeError(f"corrupted v2 launched a tool before failing closed: {corrupt_rec}")

    # Automatic rollback to v1 after corrupt v2 rejection
    rc_rb, rb_rec, stderr = _run_cli(cli_bin, [*common_auto, "run", "--project", str(proj_dir)], workdir)
    if rc_rb != 0 or not rb_rec.get("ok") or rb_rec.get("aav_result") != "i32:42" or rb_rec.get("sdk_digest") != v1_manifest["sdk_digest"]:
        raise RuntimeError(f"rollback to v1 failed: rc={rc_rb} rec={rb_rec} stderr={stderr}")
    assert_zero_race(rb_rec, "rollback_v1")

    receipts["upgrade_and_rollback"] = OrderedDict([
        ("v1_sdk_digest", v1_manifest["sdk_digest"]),
        ("v2_sdk_digest", v2_manifest["sdk_digest"]),
        ("v1_cache_key", run_rec.get("cache_key")),
        ("v2_cache_key", v2_run_rec.get("cache_key")),
        ("v2_upgrade_ok", True),
        ("corrupt_v2_rejected_code", (corrupt_rec.get("error") or {}).get("code")),
        ("corrupt_v2_race_invocations", corrupt_rec.get("race_invocations")),
        ("corrupt_v2_aace_invocations", corrupt_rec.get("aace_invocations")),
        ("rollback_to_v1_ok", True),
        ("rollback_v1_result", rb_rec.get("aav_result")),
    ])

    # 7. Fail-closed negative controls via real CLI binary
    neg_results: dict[str, Any] = OrderedDict()

    # 7a. Missing binary (`bin/aa2r`)
    sdk_missing = workdir / "neg-missing-tool"
    shutil.copytree(sdk_v1, sdk_missing, symlinks=False)
    (sdk_missing / v1_manifest["tools"]["aa2r"]["rel_path"]).unlink()
    rc_n, rec_n, _ = _run_cli(
        cli_bin,
        ["--ace-impl=auto", "--sdk-root", str(sdk_missing), "--cache-dir", str(aace_cache), "check", "--project", str(proj_dir)],
        workdir,
    )
    if rc_n == 0 or (rec_n.get("error") or {}).get("code") != "aace.sdk/missing-file" or rec_n.get("race_invocations") != 0:
        raise RuntimeError(f"neg missing-tool failed: rc={rc_n} rec={rec_n}")
    neg_results["missing_tool"] = {"rc": rc_n, "code": rec_n["error"]["code"], "race_invocations": rec_n["race_invocations"]}

    # 7b. Tampered manifest SHA
    sdk_tamper = workdir / "neg-tamper-manifest"
    shutil.copytree(sdk_v1, sdk_tamper, symlinks=False)
    tm = json.loads((sdk_tamper / SDK_MANIFEST_FILENAME).read_text(encoding="utf-8"))
    tm["sdk_digest"] = "0" * 64
    (sdk_tamper / SDK_MANIFEST_FILENAME).write_text(json.dumps(tm, indent=2) + "\n", encoding="utf-8")
    rc_n, rec_n, _ = _run_cli(
        cli_bin,
        ["--ace-impl=auto", "--sdk-root", str(sdk_tamper), "--cache-dir", str(aace_cache), "check", "--project", str(proj_dir)],
        workdir,
    )
    if rc_n == 0 or (rec_n.get("error") or {}).get("code") != "aace.sdk/digest-mismatch" or rec_n.get("race_invocations") != 0:
        raise RuntimeError(f"neg tamper-manifest failed: rc={rc_n} rec={rec_n}")
    neg_results["tampered_manifest"] = {"rc": rc_n, "code": rec_n["error"]["code"], "race_invocations": rec_n["race_invocations"]}

    # 7c. Wrong target archive (`EM_X86_64`) even with valid re-signed SHA
    sdk_x64 = workdir / "neg-x86-64-archive"
    shutil.copytree(sdk_v1, sdk_x64, symlinks=False)
    x64_ar_bytes = _make_minimal_x86_64_ar()
    ar_rel = "lib/runtime-dev/" + (WINDOWS_RUNTIMES if windows else SPARK_RUNTIMES)[0]
    (sdk_x64 / ar_rel).write_bytes(x64_ar_bytes)
    xm = json.loads((sdk_x64 / SDK_MANIFEST_FILENAME).read_text(encoding="utf-8"))
    for entry in xm["runtime_archives"]:
        if entry["rel_path"] == ar_rel:
            entry["sha256"] = sha256_bytes(x64_ar_bytes)
            entry["size_bytes"] = len(x64_ar_bytes)
    xm["sdk_digest"] = compute_sdk_digest(xm)
    (sdk_x64 / SDK_MANIFEST_FILENAME).write_text(json.dumps(xm, indent=2) + "\n", encoding="utf-8")
    rc_n, rec_n, _ = _run_cli(
        cli_bin,
        ["--ace-impl=auto", "--sdk-root", str(sdk_x64), "--cache-dir", str(aace_cache), "check", "--project", str(proj_dir)],
        workdir,
    )
    if rc_n == 0 or (rec_n.get("error") or {}).get("code") != "aace.sdk/wrong-target" or rec_n.get("race_invocations") != 0:
        raise RuntimeError(f"neg x86_64 archive failed: rc={rc_n} rec={rec_n}")
    neg_results["wrong_target_x86_64"] = {"rc": rc_n, "code": rec_n["error"]["code"], "race_invocations": rec_n["race_invocations"]}

    # 7d. RACE cache directory collision
    rc_n, rec_n, _ = _run_cli(
        cli_bin,
        [
            "--ace-impl=auto",
            "--sdk-root", str(sdk_v1),
            "--cache-dir", str(race_cache),
            "--race-cache-dir", str(race_cache),
            "check", "--project", str(proj_dir),
        ],
        workdir,
    )
    if rc_n == 0 or (rec_n.get("error") or {}).get("code") != "aace.cache/race-collision" or rec_n.get("race_invocations") != 0:
        raise RuntimeError(f"neg race-cache-collision failed: rc={rc_n} rec={rec_n}")
    neg_results["race_cache_collision"] = {"rc": rc_n, "code": rec_n["error"]["code"], "race_invocations": rec_n["race_invocations"]}

    # 7e. Invalid `AUTO_ACE_IMPL`
    rc_n, rec_n, _ = _run_cli(
        cli_bin,
        ["check", "--project", str(proj_dir)],
        workdir,
        extra_env={"AUTO_ACE_IMPL": "invalid-impl"},
    )
    if rc_n == 0 or (rec_n.get("error") or {}).get("code") != "ace.impl/unknown" or rec_n.get("race_invocations") != 0:
        raise RuntimeError(f"neg invalid AUTO_ACE_IMPL failed: rc={rc_n} rec={rec_n}")
    neg_results["invalid_auto_ace_impl"] = {"rc": rc_n, "code": rec_n["error"]["code"], "race_invocations": rec_n["race_invocations"]}

    receipts["negative_controls"] = neg_results

    # 8. Omitted `--ace-impl` default RACE verification (zero SDK probing, zero AACE invocations)
    rc_def, def_rec, stderr = _run_cli(
        cli_bin,
        ["check", "--project", str(proj_dir), "--sdk-root", str(workdir / "does-not-exist-sdk")],
        workdir,
    )
    if (
        rc_def != 0
        or not def_rec.get("ok")
        or def_rec.get("ace_impl") != "rust"
        or def_rec.get("origin") != "default_omitted"
        or def_rec.get("race_invocations") != 1
        or def_rec.get("aace_invocations") != 0
        or def_rec.get("sdk_probed") is not False
    ):
        raise RuntimeError(f"default RACE verification failed: rc={rc_def} rec={def_rec} stderr={stderr}")
    receipts["default_race"] = def_rec

    summary = OrderedDict([
        ("schema", RELOCATED_VERIFY_SCHEMA),
        ("generated_at_utc", utc_now_iso()),
        ("target_triple", target),
        ("relocated_sdk_v1", str(sdk_v1)),
        ("all_passed", True),
        ("receipts", receipts),
    ])
    (workdir / "relocated-verify-receipt.json").write_text(
        json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    return summary


def main(argv: list[str] | None = None) -> int:
    defaults = _default_prepared_paths()
    parser = argparse.ArgumentParser(description="PLAN-1510 offline native AACE SDK packager & verifier")
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--build-sdk", action="store_true", help="Assemble offline SDK from prepared artifacts")
    group.add_argument("--validate-sdk", type=Path, help="Strictly validate an offline SDK directory")
    group.add_argument("--verify-relocated", action="store_true", help="Relocate SDK out-of-repo and verify all workflows")

    parser.add_argument("--target", choices=SUPPORTED_TARGETS)
    parser.add_argument("--verify-clean-consumer", action="store_true", help="Run clean consumer verification immediately after packaging")
    parser.add_argument("--out", type=Path, help="Output directory for --build-sdk")
    parser.add_argument("--sdk", type=Path, help="SDK directory for --verify-relocated")
    parser.add_argument("--workdir", type=Path, help="Clean out-of-repo consumer workdir for --verify-relocated")
    parser.add_argument("--cli", type=Path, default=None, help="Path to compiled m8-aace-cli executable")
    parser.add_argument("--sdk-version", default="0.6.0-m8.1", help="SDK version string")
    parser.add_argument("--aac", type=Path, default=defaults["aac"])
    parser.add_argument("--bridge", type=Path, default=defaults["bridge"])
    parser.add_argument("--aav", type=Path, default=defaults["aav"])
    parser.add_argument("--aa2r", type=Path, default=defaults["aa2r"])
    parser.add_argument("--auto-parser-auto", type=Path, default=defaults["auto_parser_auto"])
    parser.add_argument("--runtime-dir", type=Path, default=defaults["runtime_dir"])

    args = parser.parse_args(argv)

    target = args.target or native_target()
    if args.verify_clean_consumer and (not args.build_sdk or not args.workdir):
        parser.error("--verify-clean-consumer requires --build-sdk and --workdir")
    if (args.verify_clean_consumer or args.verify_relocated) and target != native_target():
        parser.error("consumer verification requires a native SDK target")
    if args.build_sdk:
        if args.out is None:
            parser.error("--build-sdk requires --out <dir>")
        res = build_sdk(
            out_dir=args.out,
            aac_bin=args.aac,
            bridge_bin=args.bridge,
            aav_bin=args.aav,
            aa2r_bin=args.aa2r,
            apa_bin=args.auto_parser_auto,
            runtime_dir=args.runtime_dir,
            sdk_version=args.sdk_version,
            target=target,
        )
        if args.verify_clean_consumer:
            res["consumer"] = verify_relocated(args.out, args.workdir, args.cli)["all_passed"]
        print(json.dumps(res, ensure_ascii=False, indent=2))
        return 0

    if args.validate_sdk is not None:
        res = validate_sdk_dir(args.validate_sdk, target)
        print(json.dumps(res, ensure_ascii=False, indent=2))
        return 0 if res["valid"] else 2

    if args.verify_relocated:
        if args.sdk is None or args.workdir is None:
            parser.error("--verify-relocated requires --sdk <dir> and --workdir <dir>")
        res = verify_relocated(args.sdk, args.workdir, args.cli)
        print(json.dumps({
            "schema": res["schema"],
            "all_passed": res["all_passed"],
            "v1_sdk_digest": res["receipts"]["upgrade_and_rollback"]["v1_sdk_digest"],
            "v2_sdk_digest": res["receipts"]["upgrade_and_rollback"]["v2_sdk_digest"],
            "check_verdict": res["receipts"]["check"]["verdict"],
            "run_result": res["receipts"]["run"]["aav_result"],
            "build_exit_code": res["receipts"]["build"]["verify_run_exit_code"],
            "emit_rust_exit_code": res["receipts"]["emit_rust"]["run_exit_code"],
            "emit_rust_stdout": res["receipts"]["emit_rust"]["run_stdout"],
            "gen_frontend_aac_sha256": res["receipts"]["gen_frontend_aac"]["combined_sha256"],
            "gen_frontend_dialect_sha256": res["receipts"]["gen_frontend_dialect"]["combined_sha256"],
            "default_race_impl": res["receipts"]["default_race"]["ace_impl"],
            "default_race_aace_invocations": res["receipts"]["default_race"]["aace_invocations"],
            "negative_controls": res["receipts"]["negative_controls"],
        }, ensure_ascii=False, indent=2))
        return 0

    return 2


if __name__ == "__main__":
    raise SystemExit(main())
