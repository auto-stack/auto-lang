#!/usr/bin/env python3
"""PLAN-1523 (M8.5-B): Spark Aunix ARM64 KVM/QEMU Guest AACE Verification,
OS-112 Exclusion Re-Audit, and Cross-Repo Candidate Readiness.

Executes real KVM-accelerated ARM64 Linux guest verification on Spark Linux ARM64
(`aarch64-unknown-linux-gnu`) with ZERO `sudo`, ZERO fabricated results, ZERO symlinks
in `<out>`, ZERO changes to `aac/syntax/`, ZERO touches to `auto-os` (`spark-desktop-parity`),
and `default_product_impl == "RACE"`:

  Stage 1 — Sudo-Free Private QEMU/KVM Toolset & Diskless QMP KVM Probe:
    - Reuses or prepares SHA-512 verified Ubuntu 24.04 ARM64 packages in
      `$P/{tools,guest-kernel,guest-libs}` (outside `<out>` so `<out>` stays 0-symlink).
    - Runs `qemu-system-aarch64 -machine virt -accel kvm -cpu host -smp 4 -m 2048
      -nographic -nodefaults -S -qmp unix:<sock>,server=on,wait=off` inside a private
      `bwrap` namespace binding `/dev/kvm`.
    - Verifies QMP `qmp_capabilities`, `query-kvm` (`present=true`, `enabled=true`),
      `query-version`, `query-status` (`prelaunch`), and clean `quit`.

  Stage 2 — Real KVM ARM64 Guest 3-Boot Verification (`cold` -> `reopen` -> `fresh`):
    - Builds a clean ARM64 initramfs containing ONLY SHA-512 verified Ubuntu
      `busybox-static`, `libc6` (`/lib/ld-linux-aarch64.so.1`, `libc.so.6`), and
      `libgcc-s1` (`libgcc_s.so.1`) — ZERO `rustc`, ZERO `cargo`, ZERO host dev tree,
      ZERO RACE binaries.
    - Builds read-only virtio block device `/dev/vda` (`payload.ext4`) holding the
      Station A frozen 30-file `arm64-app-bundle/` (`dd5e9413fa5c...`) + clean offline
      M8 SDK static `bin/aav` (`2d33ca91844c...`).
    - Builds read-only base ext4 image `state-base.raw` and writable qcow2 overlays
      mounted at `/dev/vdb`:
        1. Round 1 (`cold`): fresh `overlay-1.qcow2` -> verifies `uname -m == aarch64`,
           PID 1 `EM_AARCH64` (183), `rustc`/`cargo` absent, `cold_marker` absent ->
           verifies SHA-256 of all 18 bundle artifacts + `aav` -> executes all 6x3=18
           AACE apps (`counter=32`, `notes=47`, `explorer=53`, `launcher=61`,
           `autoterm=74`, `settings=88`; `.aac.elf` static exit, `.aa2r.elf` dynamic
           `value:N`, `.abc` via static `aav` `i32:N` with `LIVE_ALLOCS=0`) -> installs
           `v1` release + UTF-8 user data + `cold_marker` -> runs local IPC service
           disconnect (`SIGKILL`) & reconnect recovery -> clean `poweroff -f`.
        2. Round 2 (`reopen`): reboots EXACT SAME `overlay-1.qcow2` -> verifies distinct
           `boot_id_2 != boot_id_1`, reads back `cold_marker` + persisted UTF-8 user data
           SHA-256 + persisted service counter -> performs atomic `v1 -> v2` upgrade
           preserving user data -> injects 1-byte tampered `v3-corrupt` package and
           verifies pre-activation SHA-256 fail-closed rejection keeping `v2` intact ->
           performs explicit `v2 -> v1` rollback preserving user data -> clean `poweroff -f`.
        3. Round 3 (`fresh`): creates BRAND-NEW `overlay-fresh.qcow2` on SAME unchanged
           `state-base.raw` -> verifies distinct `boot_id_3`, verifies `cold_marker` and
           user data are ABSENT, re-executes all 6x3=18 AACE apps cleanly -> verifies
           `payload.ext4` and `state-base.raw` SHA-256 immutable across all 3 boots.

  Stage 3 — OS-112 10-Row AV Exclusion Re-Audit & Honest Boundaries:
    - Records all 10 historical OS-112 AV excluded cells (5 first-wave apps x 2 AV modes,
      plus Counter reference) with live KVM guest AACE `aav` execution verdict
      (`AACE_AAV_VERIFIED_IN_KVM_GUEST`) and explicit honest `cosmic_wayland_gui`
      boundary (`DEFERRED_TO_COSMIC_DESKTOP_SESSION`).
    - Records read-only cross-repo commit locks (`auto-lang`, `auto-os/main`,
      `auto-os-distro`) for Station C (Windows x64) handoff.
    - Writes `$P/m85-b/station-b-kvm-receipt.json` (`m85.station-b-kvm-receipt/1`).

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1523"
  mkdir -p "$P/tmp" "$P/m85-b"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp"

  python3 -B scripts/m85_b_kvm_guest_verify.py --run --out "$P/m85-b"
  python3 -B scripts/m85_b_kvm_guest_verify.py --validate "$P/m85-b/station-b-kvm-receipt.json"
  python3 -B scripts/m85_b_kvm_guest_verify.py --verify-doc docs/guides/m85-station-b-kvm-verification.md
"""

from __future__ import annotations

import argparse
from collections import OrderedDict
import gzip
import json
import os
from pathlib import Path
import platform
import re
import secrets
import shutil
import socket
import struct
import subprocess
import sys
from time import monotonic, sleep
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m85_a3_product_parity as a3  # noqa: E402
import m85_dual_track_gate as gate  # noqa: E402
import m8_sdk_package as m8sdk  # noqa: E402

STATION_B_KVM_RECEIPT_SCHEMA = "m85.station-b-kvm-receipt/1"
PLAN_ID = "PLAN-1523"
SPEC_DELTA = "SD-1523-01"
STATION = "M8.5-B"
NEXT_STATION = "M8.5-C"
RECEIPT_FILENAME = "station-b-kvm-receipt.json"
QMP_PROBE_FILENAME = "qmp-probe.json"

BUDGET_FUEL = 1_000_000
GUEST_IMAGE_PROVENANCE = "spark-kvm-arm64-minimal-linux-guest"
COSMIC_WAYLAND_BOUNDARY_STATUS = "DEFERRED_TO_COSMIC_DESKTOP_SESSION"
OS112_AACE_EXEC_VERDICT = "AACE_AAV_VERIFIED_IN_KVM_GUEST"

REQUIRED_APPS: tuple[str, ...] = (
    "counter",
    "notes",
    "explorer",
    "launcher",
    "autoterm",
    "settings",
)

EXPECTED_APP_VALUES: dict[str, int] = OrderedDict([
    ("counter", 32),
    ("notes", 47),
    ("explorer", 53),
    ("launcher", 61),
    ("autoterm", 74),
    ("settings", 88),
])

# Exact 10 historical OS-112 AV excluded cells (from auto-os@main:docs/reports/plan-112-s5bk-matrix.json)
OS112_AV_EXCLUDED_CELLS: tuple[dict[str, str], ...] = (
    {"os112_app_id": "015-notes", "os112_mode": "av-independent", "station_b_app": "notes", "os112_reason": "B01 / NO_RUSTC (legacy RACE AV required rustc/cargo and .at workspace)"},
    {"os112_app_id": "015-notes", "os112_mode": "av-rq", "station_b_app": "notes", "os112_reason": "B01 / NO_RUSTC and CLI av -q rejection under legacy RACE AV"},
    {"os112_app_id": "027-file-manager", "os112_mode": "av-independent", "station_b_app": "explorer", "os112_reason": "B01 / NO_RUSTC (legacy RACE AV required rustc/cargo and .at workspace)"},
    {"os112_app_id": "027-file-manager", "os112_mode": "av-rq", "station_b_app": "explorer", "os112_reason": "B01 / NO_RUSTC and CLI av -q rejection under legacy RACE AV"},
    {"os112_app_id": "auto-term", "os112_mode": "av-independent", "station_b_app": "autoterm", "os112_reason": "B01 / NO_RUSTC (legacy RACE AV required rustc/cargo and .at workspace)"},
    {"os112_app_id": "auto-term", "os112_mode": "av-rq", "station_b_app": "autoterm", "os112_reason": "B01 / NO_RUSTC and CLI av -q rejection under legacy RACE AV"},
    {"os112_app_id": "028-launcher", "os112_mode": "av-independent", "station_b_app": "launcher", "os112_reason": "B01 / NO_RUSTC (legacy RACE AV required rustc/cargo and .at workspace)"},
    {"os112_app_id": "028-launcher", "os112_mode": "av-rq", "station_b_app": "launcher", "os112_reason": "B01 / NO_RUSTC and CLI av -q rejection under legacy RACE AV"},
    {"os112_app_id": "os-config", "os112_mode": "av-independent", "station_b_app": "settings", "os112_reason": "B01 / NO_RUSTC (legacy RACE AV required rustc/cargo and .at workspace)"},
    {"os112_app_id": "os-config", "os112_mode": "av-rq", "station_b_app": "settings", "os112_reason": "B01 / NO_RUSTC and CLI av -q rejection under legacy RACE AV"},
)

QEMU_APT_PACKAGES: tuple[str, ...] = (
    "bash-static",
    "qemu-system-arm",
    "qemu-utils",
    "qemu-system-common",
    "qemu-system-data",
    "libfdt1",
    "libslirp0",
    "liburing2",
    "libpmem1",
    "libdaxctl1",
    "libndctl6",
    "libaio1t64",
    "librdmacm1t64",
    "libnuma1",
    "libpixman-1-0",
    "libcapstone4",
    "libbpf1",
    "libcacard0",
    "libusbredirparser1t64",
    "libjack-jackd2-0",
    "linux-image-6.8.0-163-generic",
)

GUEST_LIB_APT_PACKAGES: tuple[str, ...] = (
    "libc6",
    "libgcc-s1",
    "busybox-static",
)

# Frozen Station B fail-closed validation error codes (SD-1523-01)
ERR_BAD_SCHEMA = "M85_STATION_B_BAD_SCHEMA"
ERR_KVM_NOT_ENABLED = "M85_STATION_B_KVM_NOT_ENABLED"
ERR_DUPLICATE_BOOT_ID = "M85_STATION_B_DUPLICATE_BOOT_ID"
ERR_MARKER_LIFECYCLE = "M85_STATION_B_MARKER_LIFECYCLE"
ERR_BASE_IMAGE_MUTATED = "M85_STATION_B_BASE_IMAGE_MUTATED"
ERR_WRONG_GUEST_ARCH = "M85_STATION_B_WRONG_GUEST_ARCH"
ERR_RUSTC_PRESENT = "M85_STATION_B_RUSTC_PRESENT"
ERR_APP_EXEC_FAILED = "M85_STATION_B_APP_EXEC_FAILED"
ERR_LIFECYCLE_FAILED = "M85_STATION_B_LIFECYCLE_FAILED"
ERR_OS112_REAUDIT_INVALID = "M85_STATION_B_OS112_REAUDIT_INVALID"
ERR_SYMLINK_FOUND = "M85_STATION_B_SYMLINK_FOUND"
ERR_NOT_PASSED = "M85_STATION_B_NOT_PASSED"
ERR_DOC_MISSING_TOKEN = "M85_STATION_B_DOC_MISSING_TOKEN"

REQUIRED_DOC_TOKENS: tuple[str, ...] = (
    PLAN_ID,
    SPEC_DELTA,
    STATION_B_KVM_RECEIPT_SCHEMA,
    GUEST_IMAGE_PROVENANCE,
    COSMIC_WAYLAND_BOUNDARY_STATUS,
    OS112_AACE_EXEC_VERDICT,
    "qemu-system-aarch64",
    "-machine virt",
    "-accel kvm",
    "-cpu host",
    "query-kvm",
    "cold",
    "reopen",
    "fresh",
    "counter",
    "notes",
    "explorer",
    "launcher",
    "autoterm",
    "settings",
    "LIVE_ALLOCS=0",
    "OS-112",
    "015-notes",
    "027-file-manager",
    "auto-term",
    "028-launcher",
    "os-config",
    "av-independent",
    "av-rq",
    "v1 -> v2",
    "v2 -> v1",
    "RACE",
    "M8.5-C",
    "m85_b_kvm_guest_verify.py",
    "test_m85_b_kvm_guest_verify.py",
)

UUID_RE = re.compile(r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")


def _viol(code: str, where: str, detail: str) -> dict[str, str]:
    return OrderedDict([
        ("code", code),
        ("category", "station-b-kvm"),
        ("where", where),
        ("detail", detail),
    ])


def count_symlinks(root: Path) -> list[str]:
    found: list[str] = []
    if not root.exists():
        return found
    for dirpath, dirnames, filenames in os.walk(root, followlinks=False):
        dp = Path(dirpath)
        for name in dirnames + filenames:
            p = dp / name
            if p.is_symlink():
                found.append(p.relative_to(root).as_posix())
    return sorted(found)


def _git_rev_parse(repo_dir: Path, rev: str = "HEAD") -> str | None:
    if not (repo_dir / ".git").exists():
        return None
    proc = subprocess.run(
        ["git", "-C", str(repo_dir), "rev-parse", rev],
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        return None
    return proc.stdout.strip()


def _git_branch_name(repo_dir: Path) -> str | None:
    if not (repo_dir / ".git").exists():
        return None
    proc = subprocess.run(
        ["git", "-C", str(repo_dir), "rev-parse", "--abbrev-ref", "HEAD"],
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        return None
    return proc.stdout.strip()


def _git_status_digest(repo_dir: Path) -> str | None:
    if not (repo_dir / ".git").exists():
        return None
    proc = subprocess.run(
        ["git", "-C", str(repo_dir), "status", "--porcelain"],
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        return None
    return gate.sha256_bytes(proc.stdout.encode("utf-8"))


def _readelf_dynamic_summary(elf_path: Path) -> dict[str, Any]:
    proc = subprocess.run(
        ["readelf", "-lWd", str(elf_path)],
        capture_output=True,
        text=True,
        env={"LC_ALL": "C", "PATH": os.environ.get("PATH", "/usr/bin:/bin")},
    )
    interp = None
    needed: list[str] = []
    for line in proc.stdout.splitlines():
        m_interp = re.search(r"Requesting program interpreter:\s*([^\]]+)\]", line)
        if m_interp:
            interp = m_interp.group(1).strip()
        m_need = re.search(r"\(NEEDED\)\s+Shared library:\s*\[([^\]]+)\]", line)
        if m_need:
            needed.append(m_need.group(1).strip())
    info = m8sdk.inspect_elf64_bytes(elf_path.read_bytes())
    return OrderedDict([
        ("elf_machine", info.get("e_machine")),
        ("elf_machine_name", info.get("machine_name")),
        ("static_elf", bool(info.get("static_elf"))),
        ("pt_interp", interp),
        ("dt_needed", needed),
    ])


# ---------------------------------------------------------------------------
# Stage 1: Toolset preparation & Diskless QMP KVM Probe
# ---------------------------------------------------------------------------


def _ensure_apt_packages(
    debs_dir: Path,
    tmp_dir: Path,
    packages: tuple[str, ...],
    sums_filename: str,
    uris_filename: str,
) -> list[dict[str, str]]:
    debs_dir.mkdir(parents=True, exist_ok=True)
    tmp_dir.mkdir(parents=True, exist_ok=True)
    uris_path = debs_dir / uris_filename
    sums_path = debs_dir / sums_filename

    if not sums_path.exists() or sums_path.stat().st_size == 0:
        probe_dir = tmp_dir / f"apt-uris-{secrets.token_hex(4)}"
        probe_dir.mkdir(parents=True, exist_ok=True)
        try:
            proc = subprocess.run(
                ["apt-get", "--print-uris", "download", *packages],
                cwd=str(probe_dir),
                capture_output=True,
                text=True,
                check=True,
            )
            uris_path.write_text(proc.stdout, encoding="utf-8")
        finally:
            shutil.rmtree(probe_dir, ignore_errors=True)

        sum_lines: list[str] = []
        for line in uris_path.read_text(encoding="utf-8").splitlines():
            parts = line.split()
            if len(parts) >= 4 and parts[3].startswith("SHA512:"):
                sum_lines.append(f"{parts[3][len('SHA512:'):]}  {parts[1]}")
        if len(sum_lines) != len(packages):
            raise RuntimeError(f"Expected {len(packages)} SHA512 entries, got {len(sum_lines)}")
        sums_path.write_text("\n".join(sum_lines) + "\n", encoding="utf-8")

    # Download any missing .deb files
    entries: list[dict[str, str]] = []
    missing_pkgs: list[str] = []
    for line in sums_path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        sha512_hex, deb_name = line.split(None, 1)
        deb_name = deb_name.strip()
        entries.append(OrderedDict([("deb", deb_name), ("sha512", sha512_hex)]))
        if not (debs_dir / deb_name).exists():
            missing_pkgs.append(deb_name.split("_", 1)[0])

    if missing_pkgs:
        subprocess.run(
            ["apt-get", "download", *missing_pkgs],
            cwd=str(debs_dir),
            check=True,
        )

    # Strictly verify SHA-512 of every downloaded .deb
    subprocess.run(
        ["sha512sum", "-c", str(sums_path)],
        cwd=str(debs_dir),
        check=True,
        capture_output=True,
        text=True,
    )
    return entries


def prepare_private_toolset(artifacts_root: Path) -> dict[str, Any]:
    artifacts_root.mkdir(parents=True, exist_ok=True)
    os.chmod(artifacts_root, 0o700)
    tools_dir = artifacts_root / "tools"
    debs_dir = artifacts_root / "debs"
    kernel_dir = artifacts_root / "guest-kernel"
    libs_dir = artifacts_root / "guest-libs"
    tmp_dir = artifacts_root / "tmp"
    for d in (tools_dir, debs_dir, kernel_dir, libs_dir, tmp_dir):
        d.mkdir(parents=True, exist_ok=True)
        os.chmod(d, 0o700)

    qemu_entries = _ensure_apt_packages(
        debs_dir, tmp_dir, QEMU_APT_PACKAGES, "SHA512SUMS", "uris.txt"
    )
    lib_entries = _ensure_apt_packages(
        debs_dir, tmp_dir, GUEST_LIB_APT_PACKAGES, "GUEST_LIBS_SHA512SUMS", "guest-libs-uris.txt"
    )

    qemu_bin = tools_dir / "usr/bin/qemu-system-aarch64"
    qemu_img_bin = tools_dir / "usr/bin/qemu-img"
    vmlinuz_matches = sorted((kernel_dir / "boot").glob("vmlinuz-*")) if (kernel_dir / "boot").exists() else []

    if not qemu_bin.exists() or not qemu_img_bin.exists() or not vmlinuz_matches:
        for entry in qemu_entries:
            deb_path = debs_dir / entry["deb"]
            target = kernel_dir if entry["deb"].startswith("linux-image-") else tools_dir
            subprocess.run(["dpkg-deb", "-x", str(deb_path), str(target)], check=True)
        vmlinuz_matches = sorted((kernel_dir / "boot").glob("vmlinuz-*"))

    busybox_bin = libs_dir / "usr/bin/busybox"
    ld_so = libs_dir / "usr/lib/aarch64-linux-gnu/ld-linux-aarch64.so.1"
    libc_so = libs_dir / "usr/lib/aarch64-linux-gnu/libc.so.6"
    libgcc_so = libs_dir / "usr/lib/aarch64-linux-gnu/libgcc_s.so.1"

    if not (busybox_bin.exists() and ld_so.exists() and libc_so.exists() and libgcc_so.exists()):
        for entry in lib_entries:
            deb_path = debs_dir / entry["deb"]
            subprocess.run(["dpkg-deb", "-x", str(deb_path), str(libs_dir)], check=True)

    if not vmlinuz_matches:
        raise RuntimeError(f"No unpacked vmlinuz-* found in {kernel_dir / 'boot'}")
    vmlinuz_path = vmlinuz_matches[0]
    image_path = vmlinuz_path.parent / vmlinuz_path.name.replace("vmlinuz-", "Image-")
    if not image_path.exists():
        with gzip.open(vmlinuz_path, "rb") as gz_in, image_path.open("wb") as img_out:
            shutil.copyfileobj(gz_in, img_out)

    # Verify ARM64 Linux kernel Image magic ("ARM\x64" at offset 56)
    with image_path.open("rb") as fh:
        hdr = fh.read(64)
    if len(hdr) < 60 or hdr[56:60] != b"ARM\x64":
        raise RuntimeError(f"Decompressed kernel {image_path} lacks ARM64 Image magic")

    env = _qemu_env(tools_dir)
    ver_out = subprocess.run(
        [str(qemu_bin), "--version"], env=env, capture_output=True, text=True, check=True
    ).stdout.splitlines()[0].strip()
    img_ver_out = subprocess.run(
        [str(qemu_img_bin), "--version"], env=env, capture_output=True, text=True, check=True
    ).stdout.splitlines()[0].strip()

    return OrderedDict([
        ("tools_dir", str(tools_dir)),
        ("qemu_bin", str(qemu_bin)),
        ("qemu_version", ver_out),
        ("qemu_sha256", gate.sha256_file(qemu_bin)),
        ("qemu_img_bin", str(qemu_img_bin)),
        ("qemu_img_version", img_ver_out),
        ("qemu_img_sha256", gate.sha256_file(qemu_img_bin)),
        ("vmlinuz_path", str(vmlinuz_path)),
        ("vmlinuz_sha256", gate.sha256_file(vmlinuz_path)),
        ("kernel_image_path", str(image_path)),
        ("kernel_image_sha256", gate.sha256_file(image_path)),
        ("kernel_image_arm64_magic", True),
        ("guest_busybox_path", str(busybox_bin)),
        ("guest_busybox_sha256", gate.sha256_file(busybox_bin)),
        ("guest_ld_so_path", str(ld_so)),
        ("guest_ld_so_sha256", gate.sha256_file(ld_so)),
        ("guest_libc_so_path", str(libc_so)),
        ("guest_libc_so_sha256", gate.sha256_file(libc_so)),
        ("guest_libgcc_so_path", str(libgcc_so)),
        ("guest_libgcc_so_sha256", gate.sha256_file(libgcc_so)),
        ("apt_sha512_verified_count", len(qemu_entries) + len(lib_entries)),
        ("apt_packages", [e["deb"] for e in qemu_entries] + [e["deb"] for e in lib_entries]),
    ])


def _qemu_env(tools_dir: Path) -> dict[str, str]:
    env = os.environ.copy()
    lib_dir = str(tools_dir / "usr/lib/aarch64-linux-gnu")
    env["LD_LIBRARY_PATH"] = lib_dir
    env["QEMU_MODULE_DIR"] = f"{lib_dir}/qemu"
    env["LC_ALL"] = "C"
    return env


def _wrap_bwrap_kvm(artifacts_root: Path, argv: list[str]) -> tuple[list[str], bool]:
    bwrap = shutil.which("bwrap")
    if not bwrap:
        return argv, False
    wrapped = [
        bwrap,
        "--ro-bind", "/usr", "/usr",
        "--ro-bind", "/etc", "/etc",
        "--ro-bind", "/lib", "/lib",
        "--ro-bind", "/bin", "/bin",
        "--dev", "/dev",
        "--dev-bind", "/dev/kvm", "/dev/kvm",
        "--proc", "/proc",
        "--die-with-parent",
        "--bind", str(artifacts_root), str(artifacts_root),
        "--tmpfs", "/tmp",
        "--",
        *argv,
    ]
    return wrapped, True


def run_diskless_kvm_qmp_probe(
    artifacts_root: Path,
    toolset: dict[str, Any],
    out_dir: Path,
) -> dict[str, Any]:
    if not (os.path.exists("/dev/kvm") and os.access("/dev/kvm", os.R_OK | os.W_OK)):
        raise RuntimeError("/dev/kvm is not readable/writable on host")

    tmp_dir = artifacts_root / "tmp"
    sock_path = tmp_dir / f"qmp-probe-{secrets.token_hex(4)}.sock"
    if sock_path.exists():
        sock_path.unlink()

    vm_name = f"m85b-qmp-{secrets.token_hex(4)}"
    qemu_argv = [
        toolset["qemu_bin"],
        "-no-user-config",
        "-name", vm_name,
        "-machine", "virt",
        "-accel", "kvm",
        "-cpu", "host",
        "-smp", "4",
        "-m", "2048",
        "-nographic",
        "-nodefaults",
        "-S",
        "-qmp", f"unix:{sock_path},server=on,wait=off",
    ]
    exec_argv, bwrap_used = _wrap_bwrap_kvm(artifacts_root, qemu_argv)
    env = _qemu_env(Path(toolset["tools_dir"]))

    t0 = monotonic()
    proc = subprocess.Popen(
        exec_argv,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    qmp_transcript: list[dict[str, Any]] = []
    kvm_resp: dict[str, Any] = {}
    ver_resp: dict[str, Any] = {}
    status_resp: dict[str, Any] = {}

    try:
        deadline = monotonic() + 10.0
        while not sock_path.exists() and monotonic() < deadline:
            if proc.poll() is not None:
                raise RuntimeError(
                    f"QEMU QMP probe exited early rc={proc.returncode}: {proc.stderr.read()}"
                )
            sleep(0.05)
        if not sock_path.exists():
            raise RuntimeError(f"QMP socket {sock_path} did not appear within 10s")

        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
            s.settimeout(5.0)
            s.connect(str(sock_path))
            f = s.makefile("rwb", buffering=0)
            greeting = json.loads(f.readline().decode("utf-8"))
            qmp_transcript.append(OrderedDict([("recv", greeting)]))

            for cmd_name in ("qmp_capabilities", "query-kvm", "query-version", "query-status", "quit"):
                req_id = f"{cmd_name}-{secrets.token_hex(3)}"
                req = {"execute": cmd_name, "id": req_id}
                qmp_transcript.append(OrderedDict([("send", req)]))
                f.write((json.dumps(req) + "\n").encode("utf-8"))
                while True:
                    msg = json.loads(f.readline().decode("utf-8"))
                    qmp_transcript.append(OrderedDict([("recv", msg)]))
                    if msg.get("id") == req_id:
                        if "error" in msg:
                            raise RuntimeError(f"QMP `{cmd_name}` returned error: {msg}")
                        if cmd_name == "query-kvm":
                            kvm_resp = msg.get("return", {})
                        elif cmd_name == "query-version":
                            ver_resp = msg.get("return", {})
                        elif cmd_name == "query-status":
                            status_resp = msg.get("return", {})
                        break

        rc = proc.wait(timeout=5.0)
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        if sock_path.exists():
            sock_path.unlink()

    elapsed_s = round(monotonic() - t0, 3)
    kvm_present = bool(kvm_resp.get("present") is True)
    kvm_enabled = bool(kvm_resp.get("enabled") is True)
    if rc != 0 or not (kvm_present and kvm_enabled):
        raise RuntimeError(
            f"Diskless KVM QMP probe failed: rc={rc} present={kvm_present} enabled={kvm_enabled}"
        )

    probe_record = OrderedDict([
        ("vm_name", vm_name),
        ("bwrap_isolated", bwrap_used),
        ("qemu_version", toolset["qemu_version"]),
        ("qemu_sha256", toolset["qemu_sha256"]),
        ("qemu_img_sha256", toolset["qemu_img_sha256"]),
        ("qmp_package", ver_resp.get("package")),
        ("kvm_present", kvm_present),
        ("kvm_enabled", kvm_enabled),
        ("qmp_status", status_resp.get("status")),
        ("exit_code", rc),
        ("elapsed_seconds", elapsed_s),
        ("qemu_argv", qemu_argv),
        ("qmp_transcript", qmp_transcript),
    ])
    gate.write_json(out_dir / QMP_PROBE_FILENAME, probe_record)
    return probe_record


# ---------------------------------------------------------------------------
# Stage 2: Guest Initramfs, Virtio Payload/State Disks, and 3-Boot KVM Runner
# ---------------------------------------------------------------------------

GUEST_SVC_SCRIPT = """#!/bin/sh
STATE_FILE="$1"
REQ_FIFO="$2"
RESP_FIFO="$3"

if [ ! -f "$STATE_FILE" ]; then
    echo "0" > "$STATE_FILE"
    sync
fi

while true; do
    if ! IFS= read -r cmd < "$REQ_FIFO"; then
        sleep 1
        continue
    fi
    VAL="$(cat "$STATE_FILE" 2>/dev/null || echo 0)"
    case "$cmd" in
        PING)
            echo "PONG:pid=$$:val=$VAL" > "$RESP_FIFO"
            ;;
        INC)
            VAL=$((VAL + 1))
            echo "$VAL" > "$STATE_FILE"
            sync
            echo "VAL:$VAL:pid=$$" > "$RESP_FIFO"
            ;;
        QUIT)
            echo "BYE:pid=$$:val=$VAL" > "$RESP_FIFO"
            exit 0
            ;;
        *)
            echo "ERR:unknown:$cmd" > "$RESP_FIFO"
            ;;
    esac
done
"""

GUEST_INIT_SCRIPT = """#!/bin/sh
export PATH=/bin
mount -t proc proc /proc
mount -t sysfs sysfs /sys
mount -t devtmpfs devtmpfs /dev
mount -t tmpfs tmpfs /tmp

ROUND="unknown"
NONCE="unknown"
for arg in $(cat /proc/cmdline); do
    case "$arg" in
        m85b.round=*) ROUND="${arg#m85b.round=}" ;;
        m85b.nonce=*) NONCE="${arg#m85b.nonce=}" ;;
    esac
done

UNAME_M="$(uname -m)"
UNAME_R="$(uname -r)"
BOOT_ID="$(cat /proc/sys/kernel/random/boot_id)"
PID1_MACHINE="$(dd if=/proc/1/exe bs=1 skip=18 count=2 2>/dev/null | od -An -tu2 | tr -d ' \\n\\r\\t')"

RUSTC_ABSENT="true"
if which rustc >/dev/null 2>&1 || which cargo >/dev/null 2>&1; then
    RUSTC_ABSENT="false"
fi

echo "M85B_START=1"
echo "M85B_ROUND=$ROUND"
echo "M85B_NONCE=$NONCE"
echo "M85B_UNAME_M=$UNAME_M"
echo "M85B_UNAME_R=$UNAME_R"
echo "M85B_BOOT_ID=$BOOT_ID"
echo "M85B_PID1_ELF_MACHINE=$PID1_MACHINE"
echo "M85B_RUSTC_ABSENT=$RUSTC_ABSENT"

mkdir -p /mnt/bundle /mnt/state
if ! mount -o ro /dev/vda /mnt/bundle; then
    echo "M85B_FATAL=mount_vda_failed"
    poweroff -f
fi
if ! mount /dev/vdb /mnt/state; then
    echo "M85B_FATAL=mount_vdb_failed"
    poweroff -f
fi

BASE_SENTINEL="$(cat /mnt/state/base-sentinel.txt 2>/dev/null || echo MISSING)"
echo "M85B_BASE_SENTINEL=$BASE_SENTINEL"

if [ -f /mnt/state/cold_marker ]; then
    echo "M85B_COLD_MARKER_BEFORE=PRESENT:$(cat /mnt/state/cold_marker)"
else
    echo "M85B_COLD_MARKER_BEFORE=ABSENT"
fi

if [ -f /mnt/state/userdata/notes-zh.txt ]; then
    UD_BEFORE="$(sha256sum /mnt/state/userdata/notes-zh.txt | awk '{print $1}')"
    echo "M85B_USERDATA_BEFORE=PRESENT:$UD_BEFORE"
else
    echo "M85B_USERDATA_BEFORE=ABSENT"
fi

# Verify read-only bundle & aav SHA-256 inside guest
if (cd /mnt/bundle && sha256sum -c /mnt/bundle/manifest/expected-sha256.txt >/dev/null 2>&1); then
    echo "M85B_BUNDLE_SHA256_OK=true"
else
    echo "M85B_BUNDLE_SHA256_OK=false"
fi

run_all_18_apps() {
    for app in counter notes explorer launcher autoterm settings; do
        # 1. AAC static ARM64 ELF64
        /mnt/bundle/bundle/apps/$app/$app.aac.elf >/tmp/aac.out 2>/tmp/aac.err
        AAC_RC=$?
        echo "M85B_APP|${app}|aac|rc=${AAC_RC}"

        # 2. AA2R dynamic ARM64 ELF64 (verifies /lib/ld-linux-aarch64.so.1 + libc.so.6 + libgcc_s.so.1)
        AA2R_OUT="$(/mnt/bundle/bundle/apps/$app/$app.aa2r.elf 2>/tmp/aa2r.err)"
        AA2R_RC=$?
        AA2R_CLEAN="$(printf '%s' "$AA2R_OUT" | tr -d '\\r\\n')"
        echo "M85B_APP|${app}|aa2r|rc=${AA2R_RC}|stdout=${AA2R_CLEAN}"

        # 3. AAV pure-Auto static ARM64 VM executing .abc (zero rustc, zero RACE)
        /mnt/bundle/bin/aav /mnt/bundle/bundle/apps/$app/$app.abc - 1000000 >/tmp/aav.out 2>/tmp/aav.err
        AAV_RC=$?
        AAV_STATUS="$(grep '^STATUS=' /tmp/aav.out | head -n1 | cut -d= -f2)"
        AAV_RESULT="$(grep '^RESULT=' /tmp/aav.out | head -n1 | cut -d= -f2)"
        AAV_STEPS="$(grep '^STEPS=' /tmp/aav.out | head -n1 | cut -d= -f2)"
        AAV_LIVE="$(grep '^LIVE_ALLOCS=' /tmp/aav.out | head -n1 | cut -d= -f2)"
        echo "M85B_APP|${app}|aav|rc=${AAV_RC}|status=${AAV_STATUS}|result=${AAV_RESULT}|steps=${AAV_STEPS}|live_allocs=${AAV_LIVE}"
    done
}

case "$ROUND" in
    cold)
        run_all_18_apps

        # Install v1 release + UTF-8 Chinese user data onto writable /mnt/state (/dev/vdb)
        mkdir -p /mnt/state/releases/v1 /mnt/state/userdata
        cp /mnt/bundle/bundle/apps/counter/counter.aac.elf /mnt/state/releases/v1/counter.aac.elf
        chmod 755 /mnt/state/releases/v1/counter.aac.elf
        sha256sum /mnt/state/releases/v1/counter.aac.elf | awk '{print $1}' > /mnt/state/releases/v1/expected.sha256
        echo "v1" > /mnt/state/active-release
        printf 'Spark Aunix ARM64 KVM 持久化验证笔记 — M8.5-B\\n' > /mnt/state/userdata/notes-zh.txt
        UD_COLD="$(sha256sum /mnt/state/userdata/notes-zh.txt | awk '{print $1}')"
        echo "$NONCE" > /mnt/state/cold_marker
        echo "M85B_COLD_INSTALL_V1=OK"
        echo "M85B_COLD_USERDATA_SHA256=$UD_COLD"

        # Background local IPC service disconnect & reconnect recovery inside guest
        rm -f /tmp/m85b-svc.req /tmp/m85b-svc.resp
        mkfifo /tmp/m85b-svc.req /tmp/m85b-svc.resp
        sh /bin/m85b-svc.sh /mnt/state/svc-state.txt /tmp/m85b-svc.req /tmp/m85b-svc.resp &
        SVC_PID1=$!
        echo "PING" > /tmp/m85b-svc.req
        SVC_PING1="$(cat /tmp/m85b-svc.resp)"
        echo "INC" > /tmp/m85b-svc.req
        SVC_INC1="$(cat /tmp/m85b-svc.resp)"
        # Force disconnect
        kill -KILL "$SVC_PID1" 2>/dev/null || true
        wait "$SVC_PID1" 2>/dev/null || true
        if [ ! -d "/proc/$SVC_PID1" ]; then
            SVC_DISC="true"
        else
            SVC_DISC="false"
        fi
        # Reconnect fresh service instance and verify recovered persistent state
        sh /bin/m85b-svc.sh /mnt/state/svc-state.txt /tmp/m85b-svc.req /tmp/m85b-svc.resp &
        SVC_PID2=$!
        echo "PING" > /tmp/m85b-svc.req
        SVC_PING2="$(cat /tmp/m85b-svc.resp)"
        echo "INC" > /tmp/m85b-svc.req
        SVC_INC2="$(cat /tmp/m85b-svc.resp)"
        echo "QUIT" > /tmp/m85b-svc.req
        SVC_BYE2="$(cat /tmp/m85b-svc.resp)"
        wait "$SVC_PID2" 2>/dev/null || true
        if [ ! -d "/proc/$SVC_PID2" ]; then
            SVC_ORPHANS="0"
        else
            SVC_ORPHANS="1"
        fi
        echo "M85B_SVC_PID1=$SVC_PID1"
        echo "M85B_SVC_PING1=$SVC_PING1"
        echo "M85B_SVC_INC1=$SVC_INC1"
        echo "M85B_SVC_DISCONNECTED=$SVC_DISC"
        echo "M85B_SVC_PID2=$SVC_PID2"
        echo "M85B_SVC_PING2=$SVC_PING2"
        echo "M85B_SVC_INC2=$SVC_INC2"
        echo "M85B_SVC_ORPHANS=$SVC_ORPHANS"
        ;;

    reopen)
        SVC_PERSISTED="$(cat /mnt/state/svc-state.txt 2>/dev/null || echo MISSING)"
        echo "M85B_REOPEN_SVC_STATE=$SVC_PERSISTED"

        ACTIVE_BEFORE="$(cat /mnt/state/active-release 2>/dev/null || echo MISSING)"
        /mnt/state/releases/$ACTIVE_BEFORE/counter.aac.elf >/dev/null 2>&1
        V1_RC=$?
        echo "M85B_REOPEN_V1_ACTIVE=$ACTIVE_BEFORE"
        echo "M85B_REOPEN_V1_RC=$V1_RC"

        # Atomic upgrade v1 -> v2 preserving UTF-8 user data
        mkdir -p /mnt/state/releases/v2
        cp /mnt/bundle/bundle/apps/counter/counter.aac.elf /mnt/state/releases/v2/counter.aac.elf
        chmod 755 /mnt/state/releases/v2/counter.aac.elf
        EXP_V2="$(sha256sum /mnt/bundle/bundle/apps/counter/counter.aac.elf | awk '{print $1}')"
        echo "$EXP_V2" > /mnt/state/releases/v2/expected.sha256
        ACT_V2="$(sha256sum /mnt/state/releases/v2/counter.aac.elf | awk '{print $1}')"
        if [ "$ACT_V2" = "$EXP_V2" ]; then
            echo "v2" > /mnt/state/active-release.next
            mv /mnt/state/active-release.next /mnt/state/active-release
            sync
        fi
        ACTIVE_V2="$(cat /mnt/state/active-release)"
        /mnt/state/releases/$ACTIVE_V2/counter.aac.elf >/dev/null 2>&1
        V2_RC=$?
        UD_AFTER_V2="$(sha256sum /mnt/state/userdata/notes-zh.txt | awk '{print $1}')"
        echo "M85B_UPGRADE_V2_ACTIVE=$ACTIVE_V2"
        echo "M85B_UPGRADE_V2_RC=$V2_RC"
        echo "M85B_UPGRADE_V2_USERDATA_SHA256=$UD_AFTER_V2"

        # 1-byte tampered upgrade candidate v3-corrupt -> pre-activation SHA-256 refusal
        mkdir -p /mnt/state/releases/v3-corrupt
        cp /mnt/bundle/bundle/apps/counter/counter.aac.elf /mnt/state/releases/v3-corrupt/counter.aac.elf
        echo "$EXP_V2" > /mnt/state/releases/v3-corrupt/expected.sha256
        printf '\\377' | dd of=/mnt/state/releases/v3-corrupt/counter.aac.elf bs=1 seek=0 count=1 conv=notrunc 2>/dev/null
        ACT_V3="$(sha256sum /mnt/state/releases/v3-corrupt/counter.aac.elf | awk '{print $1}')"
        if [ "$ACT_V3" = "$EXP_V2" ]; then
            echo "v3-corrupt" > /mnt/state/active-release
            echo "M85B_CORRUPT_UPGRADE_REJECTED=false"
        else
            echo "M85B_CORRUPT_UPGRADE_REJECTED=true"
        fi
        ACTIVE_AFTER_CORRUPT="$(cat /mnt/state/active-release)"
        /mnt/state/releases/$ACTIVE_AFTER_CORRUPT/counter.aac.elf >/dev/null 2>&1
        AFTER_CORRUPT_RC=$?
        echo "M85B_AFTER_CORRUPT_ACTIVE=$ACTIVE_AFTER_CORRUPT"
        echo "M85B_AFTER_CORRUPT_RC=$AFTER_CORRUPT_RC"

        # Explicit rollback v2 -> v1 preserving UTF-8 user data
        EXP_V1="$(cat /mnt/state/releases/v1/expected.sha256)"
        ACT_V1="$(sha256sum /mnt/state/releases/v1/counter.aac.elf | awk '{print $1}')"
        if [ "$ACT_V1" = "$EXP_V1" ]; then
            echo "v1" > /mnt/state/active-release.next
            mv /mnt/state/active-release.next /mnt/state/active-release
            sync
        fi
        ACTIVE_ROLLBACK="$(cat /mnt/state/active-release)"
        /mnt/state/releases/$ACTIVE_ROLLBACK/counter.aac.elf >/dev/null 2>&1
        ROLLBACK_RC=$?
        UD_AFTER_ROLLBACK="$(sha256sum /mnt/state/userdata/notes-zh.txt | awk '{print $1}')"
        echo "M85B_ROLLBACK_V1_ACTIVE=$ACTIVE_ROLLBACK"
        echo "M85B_ROLLBACK_V1_RC=$ROLLBACK_RC"
        echo "M85B_ROLLBACK_V1_USERDATA_SHA256=$UD_AFTER_ROLLBACK"
        ;;

    fresh)
        run_all_18_apps
        ;;
esac

sync
umount /mnt/state
umount /mnt/bundle
echo "M85B_DONE=1"
poweroff -f
"""


def _build_guest_initramfs(work_dir: Path, toolset: dict[str, Any]) -> Path:
    initrd_root = work_dir / "initrd-root"
    if initrd_root.exists():
        shutil.rmtree(initrd_root)

    for rel in ("bin", "dev", "proc", "sys", "tmp", "mnt/bundle", "mnt/state", "lib/aarch64-linux-gnu"):
        (initrd_root / rel).mkdir(parents=True, exist_ok=True)

    # Copy verified static busybox
    bb_dst = initrd_root / "bin/busybox"
    shutil.copyfile(toolset["guest_busybox_path"], bb_dst)
    os.chmod(bb_dst, 0o755)
    applets = (
        "sh", "mount", "umount", "ls", "cat", "uname", "grep", "awk", "cut",
        "tr", "dd", "od", "sha256sum", "mkdir", "cp", "mv", "rm", "chmod",
        "sync", "echo", "printf", "poweroff", "which", "mkfifo", "kill",
        "sleep", "head", "tail", "test", "[",
    )
    for app in applets:
        link_path = initrd_root / "bin" / app
        if not link_path.exists():
            os.link(bb_dst, link_path)

    # Copy verified Ubuntu ARM64 dynamic loader & shared libs (regular files, NO host dev tree)
    ld_dst = initrd_root / "lib/ld-linux-aarch64.so.1"
    shutil.copyfile(toolset["guest_ld_so_path"], ld_dst)
    os.chmod(ld_dst, 0o755)
    for lib_key, lib_name in (("guest_libc_so_path", "libc.so.6"), ("guest_libgcc_so_path", "libgcc_s.so.1")):
        for parent in (initrd_root / "lib", initrd_root / "lib/aarch64-linux-gnu"):
            dst = parent / lib_name
            shutil.copyfile(toolset[lib_key], dst)
            os.chmod(dst, 0o755)

    svc_dst = initrd_root / "bin/m85b-svc.sh"
    svc_dst.write_text(GUEST_SVC_SCRIPT, encoding="utf-8")
    os.chmod(svc_dst, 0o755)

    init_dst = initrd_root / "init"
    init_dst.write_text(GUEST_INIT_SCRIPT, encoding="utf-8")
    os.chmod(init_dst, 0o755)

    initramfs_path = work_dir / "initramfs.cpio.gz"
    find_proc = subprocess.Popen(
        ["find", "."],
        cwd=str(initrd_root),
        stdout=subprocess.PIPE,
    )
    cpio_proc = subprocess.Popen(
        ["cpio", "-H", "newc", "-o", "--quiet"],
        cwd=str(initrd_root),
        stdin=find_proc.stdout,
        stdout=subprocess.PIPE,
    )
    assert find_proc.stdout is not None and cpio_proc.stdout is not None
    find_proc.stdout.close()
    with initramfs_path.open("wb") as out_f:
        gz_proc = subprocess.Popen(["gzip", "-1"], stdin=cpio_proc.stdout, stdout=out_f)
        cpio_proc.stdout.close()
        gz_rc = gz_proc.wait()
        cpio_rc = cpio_proc.wait()
        find_rc = find_proc.wait()
    if find_rc != 0 or cpio_rc != 0 or gz_rc != 0:
        raise RuntimeError(f"Failed to build initramfs: find={find_rc} cpio={cpio_rc} gz={gz_rc}")
    return initramfs_path


def _build_virtio_disks(
    work_dir: Path,
    bundle_src: Path,
    aav_src: Path,
    station_a_manifest: dict[str, Any],
) -> dict[str, Any]:
    payload_stage = work_dir / "payload-stage"
    state_stage = work_dir / "state-stage"
    for d in (payload_stage, state_stage):
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True, exist_ok=True)

    # Copy frozen 30-file Station A ARM64 app bundle (regular files only, 0 symlinks)
    bundle_dst = payload_stage / "bundle"
    shutil.copytree(bundle_src, bundle_dst, symlinks=False)
    if count_symlinks(bundle_dst):
        raise RuntimeError("Symlinks found inside Station A bundle copy")

    # Copy clean offline M8 SDK static `aav`
    (payload_stage / "bin").mkdir(parents=True, exist_ok=True)
    aav_dst = payload_stage / "bin/aav"
    shutil.copyfile(aav_src, aav_dst)
    os.chmod(aav_dst, 0o755)

    # Inspect ELF headers of aav & all 12 app ELFs, and build guest-verifiable expected-sha256.txt
    aav_elf_info = _readelf_dynamic_summary(aav_dst)
    if aav_elf_info["elf_machine"] != m8sdk.ELF_MACHINE_AARCH64 or not aav_elf_info["static_elf"]:
        raise RuntimeError(f"Offline aav is not static EM_AARCH64 ELF64: {aav_elf_info}")

    aav_sha = gate.sha256_file(aav_dst)
    manifest_lines = [f"{aav_sha}  bin/aav"]
    elf_audit: dict[str, Any] = OrderedDict()

    bundle_apps = station_a_manifest["arm64_app_bundle"]["apps"]
    for app_id in REQUIRED_APPS:
        spec = bundle_apps[app_id]
        aac_rel = spec["aac_elf"]["rel_path"]
        aa2r_rel = spec["aa2r_elf"]["rel_path"]
        abc_rel = spec["checked_abc"]["rel_path"]

        aac_path = bundle_dst / aac_rel
        aa2r_path = bundle_dst / aa2r_rel
        abc_path = bundle_dst / abc_rel
        os.chmod(aac_path, 0o755)
        os.chmod(aa2r_path, 0o755)

        aac_sha = gate.sha256_file(aac_path)
        aa2r_sha = gate.sha256_file(aa2r_path)
        abc_sha = gate.sha256_file(abc_path)

        if aac_sha != spec["aac_elf"]["sha256"]:
            raise RuntimeError(f"{app_id}.aac.elf SHA-256 mismatch against Station A manifest")
        if aa2r_sha != spec["aa2r_elf"]["sha256"]:
            raise RuntimeError(f"{app_id}.aa2r.elf SHA-256 mismatch against Station A manifest")
        if abc_sha != spec["checked_abc"]["sha256"]:
            raise RuntimeError(f"{app_id}.abc SHA-256 mismatch against Station A manifest")

        manifest_lines.append(f"{aac_sha}  bundle/{aac_rel}")
        manifest_lines.append(f"{aa2r_sha}  bundle/{aa2r_rel}")
        manifest_lines.append(f"{abc_sha}  bundle/{abc_rel}")

        elf_audit[app_id] = OrderedDict([
            ("aac_elf", _readelf_dynamic_summary(aac_path)),
            ("aa2r_elf", _readelf_dynamic_summary(aa2r_path)),
        ])

    (payload_stage / "manifest").mkdir(parents=True, exist_ok=True)
    (payload_stage / "manifest/expected-sha256.txt").write_text(
        "\n".join(manifest_lines) + "\n", encoding="utf-8"
    )

    mkfs_ext4 = shutil.which("mkfs.ext4") or "/usr/sbin/mkfs.ext4"

    # Build read-only virtio payload disk (64 MiB ext4)
    payload_img = work_dir / "payload.ext4"
    with payload_img.open("wb") as f:
        f.truncate(64 * 1024 * 1024)
    subprocess.run([mkfs_ext4, "-q", "-F", "-L", "M85B_PAYLOAD", "-d", str(payload_stage), str(payload_img)], check=True)

    # Build read-only base state disk (32 MiB ext4)
    (state_stage / "base-sentinel.txt").write_text("M85B_BASE_IMAGE_V1\n", encoding="utf-8")
    state_base_img = work_dir / "state-base.raw"
    with state_base_img.open("wb") as f:
        f.truncate(32 * 1024 * 1024)
    subprocess.run([mkfs_ext4, "-q", "-F", "-L", "M85B_STATE", "-d", str(state_stage), str(state_base_img)], check=True)

    return OrderedDict([
        ("payload_img", str(payload_img)),
        ("payload_sha256_before", gate.sha256_file(payload_img)),
        ("state_base_img", str(state_base_img)),
        ("state_base_sha256_before", gate.sha256_file(state_base_img)),
        ("aav_sha256", aav_sha),
        ("aav_elf_audit", aav_elf_info),
        ("app_elf_audit", elf_audit),
    ])


def _create_qcow2_overlay(toolset: dict[str, Any], base_img: Path, overlay_path: Path) -> None:
    if overlay_path.exists():
        overlay_path.unlink()
    env = _qemu_env(Path(toolset["tools_dir"]))
    subprocess.run(
        [
            toolset["qemu_img_bin"],
            "create",
            "-f", "qcow2",
            "-F", "raw",
            "-b", str(base_img),
            str(overlay_path),
        ],
        env=env,
        check=True,
        capture_output=True,
        text=True,
    )


def _parse_serial_log(serial_text: str) -> dict[str, Any]:
    kv: dict[str, str] = {}
    apps: dict[str, dict[str, Any]] = OrderedDict()
    for raw_line in serial_text.splitlines():
        line = raw_line.strip()
        if line.startswith("M85B_APP|"):
            parts = line.split("|")
            app_id = parts[1]
            track = parts[2]
            fields: dict[str, str] = {}
            for item in parts[3:]:
                if "=" in item:
                    k, v = item.split("=", 1)
                    fields[k] = v
            apps.setdefault(app_id, OrderedDict())[track] = fields
        elif line.startswith("M85B_") and "=" in line:
            k, v = line.split("=", 1)
            kv[k] = v
    return OrderedDict([("kv", kv), ("apps", apps)])


def _run_kvm_boot_round(
    artifacts_root: Path,
    toolset: dict[str, Any],
    initramfs_path: Path,
    payload_img: Path,
    overlay_qcow2: Path,
    round_name: str,
    nonce: str,
    serial_out_path: Path,
    timeout_s: float = 45.0,
) -> dict[str, Any]:
    if serial_out_path.exists():
        serial_out_path.unlink()

    qemu_argv = [
        toolset["qemu_bin"],
        "-no-user-config",
        "-nodefaults",
        "-name", f"m85b-{round_name}-{nonce[:8]}",
        "-machine", "virt",
        "-accel", "kvm",
        "-cpu", "host",
        "-smp", "4",
        "-m", "2048",
        "-nic", "none",
        "-display", "none",
        "-monitor", "none",
        "-no-reboot",
        "-serial", f"file:{serial_out_path}",
        "-kernel", toolset["kernel_image_path"],
        "-initrd", str(initramfs_path),
        "-append", f"console=ttyAMA0 rdinit=/init panic=-1 m85b.round={round_name} m85b.nonce={nonce}",
        "-drive", f"file={payload_img},if=none,id=vda_payload,format=raw,readonly=on",
        "-device", "virtio-blk-pci,drive=vda_payload",
        "-drive", f"file={overlay_qcow2},if=none,id=vdb_state,format=qcow2",
        "-device", "virtio-blk-pci,drive=vdb_state",
    ]
    exec_argv, bwrap_used = _wrap_bwrap_kvm(artifacts_root, qemu_argv)
    env = _qemu_env(Path(toolset["tools_dir"]))

    t0 = monotonic()
    proc = subprocess.run(
        exec_argv,
        env=env,
        capture_output=True,
        text=True,
        timeout=timeout_s,
    )
    elapsed_s = round(monotonic() - t0, 3)

    if proc.returncode != 0:
        raise RuntimeError(
            f"KVM guest round `{round_name}` failed rc={proc.returncode} stderr={proc.stderr!r}"
        )
    if not serial_out_path.exists():
        raise RuntimeError(f"KVM guest round `{round_name}` produced no serial log at {serial_out_path}")

    serial_text = serial_out_path.read_text(encoding="utf-8", errors="replace")
    parsed = _parse_serial_log(serial_text)
    kv = parsed["kv"]
    if kv.get("M85B_DONE") != "1":
        raise RuntimeError(f"KVM guest round `{round_name}` did not reach M85B_DONE=1; kv={kv}")

    pid1_mach = int(kv.get("M85B_PID1_ELF_MACHINE", "0"))
    return OrderedDict([
        ("round", round_name),
        ("nonce", nonce),
        ("bwrap_isolated", bwrap_used),
        ("qemu_exit_code", proc.returncode),
        ("wall_seconds", elapsed_s),
        ("serial_log_file", serial_out_path.name),
        ("serial_log_sha256", gate.sha256_file(serial_out_path)),
        ("guest_uname_m", kv.get("M85B_UNAME_M")),
        ("guest_uname_r", kv.get("M85B_UNAME_R")),
        ("boot_id", kv.get("M85B_BOOT_ID")),
        ("pid1_elf_machine", pid1_mach),
        ("guest_rustc_absent", kv.get("M85B_RUSTC_ABSENT") == "true"),
        ("base_sentinel", kv.get("M85B_BASE_SENTINEL")),
        ("cold_marker_before", kv.get("M85B_COLD_MARKER_BEFORE")),
        ("userdata_before", kv.get("M85B_USERDATA_BEFORE")),
        ("bundle_sha256_verified_in_guest", kv.get("M85B_BUNDLE_SHA256_OK") == "true"),
        ("overlay_file", overlay_qcow2.name),
        ("raw_kv", kv),
        ("raw_apps", parsed["apps"]),
    ])


def _normalize_app_results(raw_apps: dict[str, dict[str, Any]]) -> dict[str, Any]:
    out: dict[str, Any] = OrderedDict()
    total_passed = 0
    for app_id in REQUIRED_APPS:
        exp = EXPECTED_APP_VALUES[app_id]
        entry = raw_apps.get(app_id, {})
        aac_r = entry.get("aac", {})
        aa2r_r = entry.get("aa2r", {})
        aav_r = entry.get("aav", {})

        aac_rc = int(aac_r.get("rc", "-1"))
        aac_ok = (aac_rc == exp)

        aa2r_rc = int(aa2r_r.get("rc", "-1"))
        aa2r_stdout = aa2r_r.get("stdout", "")
        aa2r_ok = (aa2r_rc == 0 and aa2r_stdout == f"value:{exp}")

        aav_rc = int(aav_r.get("rc", "-1"))
        aav_status = aav_r.get("status", "")
        aav_result = aav_r.get("result", "")
        aav_steps = int(aav_r.get("steps", "0"))
        aav_live = int(aav_r.get("live_allocs", "-1"))
        aav_ok = (
            aav_rc == 0
            and aav_status == "OK"
            and aav_result == f"i32:{exp}"
            and aav_live == 0
        )

        total_passed += int(aac_ok) + int(aa2r_ok) + int(aav_ok)
        out[app_id] = OrderedDict([
            ("expected_value", exp),
            ("aac", OrderedDict([
                ("exit_code", aac_rc),
                ("passed", aac_ok),
            ])),
            ("aa2r", OrderedDict([
                ("exit_code", aa2r_rc),
                ("stdout", aa2r_stdout),
                ("passed", aa2r_ok),
            ])),
            ("aav", OrderedDict([
                ("exit_code", aav_rc),
                ("status", aav_status),
                ("result", aav_result),
                ("steps", aav_steps),
                ("live_allocs", aav_live),
                ("passed", aav_ok),
            ])),
            ("all_three_passed", aac_ok and aa2r_ok and aav_ok),
        ])
    return OrderedDict([
        ("apps_count", len(REQUIRED_APPS)),
        ("total_runs", len(REQUIRED_APPS) * 3),
        ("passed_runs", total_passed),
        ("max_aav_live_allocs", max(a["aav"]["live_allocs"] for a in out.values())),
        ("apps", out),
    ])


def _build_os112_reaudit(cold_app_results: dict[str, Any]) -> dict[str, Any]:
    rows: list[dict[str, Any]] = []
    apps_map = cold_app_results["apps"]
    for idx, cell in enumerate(OS112_AV_EXCLUDED_CELLS, 1):
        app_id = cell["station_b_app"]
        app_res = apps_map[app_id]
        rows.append(OrderedDict([
            ("row_index", idx),
            ("os112_app_id", cell["os112_app_id"]),
            ("os112_mode", cell["os112_mode"]),
            ("os112_status", "excluded"),
            ("os112_reason", cell["os112_reason"]),
            ("station_b_app", app_id),
            ("aace_aav_in_guest_result", app_res["aav"]["result"]),
            ("aace_aav_live_allocs", app_res["aav"]["live_allocs"]),
            ("aace_aac_in_guest_exit", app_res["aac"]["exit_code"]),
            ("aace_aa2r_in_guest_stdout", app_res["aa2r"]["stdout"]),
            ("aace_guest_execution_verdict", OS112_AACE_EXEC_VERDICT if app_res["aav"]["passed"] else "FAILED"),
            ("cosmic_wayland_gui_verdict", COSMIC_WAYLAND_BOUNDARY_STATUS),
        ]))
    counter_res = apps_map["counter"]
    return OrderedDict([
        ("os112_reference_report", "auto-os@main:docs/reports/plan-112-s5bk-matrix.json"),
        ("os112_historical_summary", "20 cells = 10 A2R pass + 10 AV excluded (plus Counter standalone/RQ probe)"),
        ("reclassified_rows_count", len(rows)),
        ("reclassified_rows_passed", sum(1 for r in rows if r["aace_guest_execution_verdict"] == OS112_AACE_EXEC_VERDICT)),
        ("counter_probe_aace_in_guest", OrderedDict([
            ("expected_value", 32),
            ("aac_exit", counter_res["aac"]["exit_code"]),
            ("aa2r_stdout", counter_res["aa2r"]["stdout"]),
            ("aav_result", counter_res["aav"]["result"]),
            ("aav_live_allocs", counter_res["aav"]["live_allocs"]),
            ("aace_guest_execution_verdict", OS112_AACE_EXEC_VERDICT if counter_res["all_three_passed"] else "FAILED"),
            ("cosmic_wayland_gui_verdict", COSMIC_WAYLAND_BOUNDARY_STATUS),
        ])),
        ("rows", rows),
    ])


# ---------------------------------------------------------------------------
# Full Station B Orchestrator (`--run`)
# ---------------------------------------------------------------------------


def run_station_b(
    out_dir: Path,
    artifacts_root: Path,
    station_a_manifest_path: Path,
    sdk_dir: Path,
    repo_root: Path,
) -> dict[str, Any]:
    out_dir = out_dir.resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    artifacts_root = artifacts_root.resolve()

    if not station_a_manifest_path.exists():
        raise RuntimeError(f"Station A freeze manifest missing: {station_a_manifest_path}")
    station_a_manifest = json.loads(station_a_manifest_path.read_text(encoding="utf-8"))
    station_a_sha = gate.sha256_file(station_a_manifest_path)
    bundle_dir = station_a_manifest_path.parent / "arm64-app-bundle"
    aav_bin = sdk_dir / "bin/aav"
    sdk_manifest_path = sdk_dir / "sdk-manifest.json"
    if not bundle_dir.is_dir() or not aav_bin.is_file() or not sdk_manifest_path.is_file():
        raise RuntimeError(f"Required Station A bundle or M8 SDK bin/aav missing: {bundle_dir}, {aav_bin}")

    # Capture read-only auto-os status digest before starting (must remain identical!)
    auto_os_dir = Path("/home/zpm/autostack/auto-os")
    auto_os_distro_dir = Path("/home/zpm/autostack/auto-os-distro")
    auto_os_status_before = _git_status_digest(auto_os_dir)
    auto_os_main_sha = _git_rev_parse(auto_os_dir, "main")
    auto_os_distro_sha = _git_rev_parse(auto_os_distro_dir, "HEAD")

    print("[M8.5-B Stage 1] verifying private QEMU/KVM toolset & ARM64 kernel...", flush=True)
    toolset = prepare_private_toolset(artifacts_root)
    qmp_probe = run_diskless_kvm_qmp_probe(artifacts_root, toolset, out_dir)
    print(
        f"[M8.5-B Stage 1] diskless KVM QMP probe PASS: "
        f"kvm_present={qmp_probe['kvm_present']} kvm_enabled={qmp_probe['kvm_enabled']} "
        f"({qmp_probe['qemu_version']})",
        flush=True,
    )

    print("[M8.5-B Stage 2] building clean ARM64 initramfs + read-only virtio payload + qcow2 overlays...", flush=True)
    work_dir = artifacts_root / "tmp/guest-work"
    work_dir.mkdir(parents=True, exist_ok=True)
    initramfs_path = _build_guest_initramfs(work_dir, toolset)
    disks = _build_virtio_disks(work_dir, bundle_dir, aav_bin, station_a_manifest)

    payload_img = Path(disks["payload_img"])
    state_base_img = Path(disks["state_base_img"])
    overlay_1 = work_dir / "overlay-1.qcow2"
    overlay_fresh = work_dir / "overlay-fresh.qcow2"

    _create_qcow2_overlay(toolset, state_base_img, overlay_1)
    nonce_cold = secrets.token_hex(8)
    nonce_reopen = secrets.token_hex(8)
    nonce_fresh = secrets.token_hex(8)

    print("[M8.5-B Stage 2] Boot 1/3 (`cold`) inside real KVM ARM64 guest...", flush=True)
    boot_cold = _run_kvm_boot_round(
        artifacts_root, toolset, initramfs_path, payload_img, overlay_1,
        "cold", nonce_cold, out_dir / "serial-cold.log",
    )

    print("[M8.5-B Stage 2] Boot 2/3 (`reopen`) reusing same qcow2 overlay...", flush=True)
    boot_reopen = _run_kvm_boot_round(
        artifacts_root, toolset, initramfs_path, payload_img, overlay_1,
        "reopen", nonce_reopen, out_dir / "serial-reopen.log",
    )

    _create_qcow2_overlay(toolset, state_base_img, overlay_fresh)
    print("[M8.5-B Stage 2] Boot 3/3 (`fresh`) on brand-new qcow2 overlay...", flush=True)
    boot_fresh = _run_kvm_boot_round(
        artifacts_root, toolset, initramfs_path, payload_img, overlay_fresh,
        "fresh", nonce_fresh, out_dir / "serial-fresh.log",
    )

    payload_sha_after = gate.sha256_file(payload_img)
    state_base_sha_after = gate.sha256_file(state_base_img)

    cold_apps = _normalize_app_results(boot_cold["raw_apps"])
    fresh_apps = _normalize_app_results(boot_fresh["raw_apps"])

    # Extract lifecycle checks from cold & reopen serial logs
    ckv = boot_cold["raw_kv"]
    rkv = boot_reopen["raw_kv"]
    userdata_cold_sha = ckv.get("M85B_COLD_USERDATA_SHA256", "")
    userdata_reopen_before = rkv.get("M85B_USERDATA_BEFORE", "")
    userdata_after_v2 = rkv.get("M85B_UPGRADE_V2_USERDATA_SHA256", "")
    userdata_after_rollback = rkv.get("M85B_ROLLBACK_V1_USERDATA_SHA256", "")

    svc_pid1 = int(ckv.get("M85B_SVC_PID1", "0"))
    svc_pid2 = int(ckv.get("M85B_SVC_PID2", "0"))
    svc_reconnect_ok = (
        svc_pid1 > 0
        and svc_pid2 > 0
        and svc_pid1 != svc_pid2
        and ckv.get("M85B_SVC_DISCONNECTED") == "true"
        and ckv.get("M85B_SVC_INC1", "").startswith("VAL:1:")
        and ckv.get("M85B_SVC_PING2", "").endswith(":val=1")
        and ckv.get("M85B_SVC_INC2", "").startswith("VAL:2:")
        and ckv.get("M85B_SVC_ORPHANS") == "0"
    )

    persistence_ok = (
        boot_cold["cold_marker_before"] == "ABSENT"
        and boot_reopen["cold_marker_before"] == f"PRESENT:{nonce_cold}"
        and boot_fresh["cold_marker_before"] == "ABSENT"
        and gate.is_hex64(userdata_cold_sha)
        and userdata_reopen_before == f"PRESENT:{userdata_cold_sha}"
        and boot_fresh["userdata_before"] == "ABSENT"
        and rkv.get("M85B_REOPEN_SVC_STATE") == "2"
    )

    upgrade_v2_ok = (
        rkv.get("M85B_REOPEN_V1_ACTIVE") == "v1"
        and rkv.get("M85B_REOPEN_V1_RC") == "32"
        and rkv.get("M85B_UPGRADE_V2_ACTIVE") == "v2"
        and rkv.get("M85B_UPGRADE_V2_RC") == "32"
        and userdata_after_v2 == userdata_cold_sha
    )

    corrupt_reject_ok = (
        rkv.get("M85B_CORRUPT_UPGRADE_REJECTED") == "true"
        and rkv.get("M85B_AFTER_CORRUPT_ACTIVE") == "v2"
        and rkv.get("M85B_AFTER_CORRUPT_RC") == "32"
    )

    rollback_v1_ok = (
        rkv.get("M85B_ROLLBACK_V1_ACTIVE") == "v1"
        and rkv.get("M85B_ROLLBACK_V1_RC") == "32"
        and userdata_after_rollback == userdata_cold_sha
    )

    lifecycle = OrderedDict([
        ("persistence_across_reopen_passed", persistence_ok),
        ("userdata_utf8_sha256", userdata_cold_sha),
        ("upgrade_v1_to_v2_preserved_data", upgrade_v2_ok),
        ("corrupt_1byte_upgrade_rejected_before_activation", corrupt_reject_ok),
        ("rollback_v2_to_v1_preserved_data", rollback_v1_ok),
        ("service_disconnect_reconnect_passed", svc_reconnect_ok),
        ("service_details", OrderedDict([
            ("pid1", svc_pid1),
            ("pid2", svc_pid2),
            ("ping1", ckv.get("M85B_SVC_PING1")),
            ("inc1", ckv.get("M85B_SVC_INC1")),
            ("disconnected", ckv.get("M85B_SVC_DISCONNECTED") == "true"),
            ("ping2", ckv.get("M85B_SVC_PING2")),
            ("inc2", ckv.get("M85B_SVC_INC2")),
            ("persisted_value_on_reopen", rkv.get("M85B_REOPEN_SVC_STATE")),
            ("orphans", int(ckv.get("M85B_SVC_ORPHANS", "1"))),
        ])),
    ])

    def _clean_boot_summary(b: dict[str, Any]) -> dict[str, Any]:
        return OrderedDict([
            ("round", b["round"]),
            ("nonce", b["nonce"]),
            ("bwrap_isolated", b["bwrap_isolated"]),
            ("qemu_exit_code", b["qemu_exit_code"]),
            ("wall_seconds", b["wall_seconds"]),
            ("serial_log_file", b["serial_log_file"]),
            ("serial_log_sha256", b["serial_log_sha256"]),
            ("guest_uname_m", b["guest_uname_m"]),
            ("guest_uname_r", b["guest_uname_r"]),
            ("boot_id", b["boot_id"]),
            ("pid1_elf_machine", b["pid1_elf_machine"]),
            ("guest_rustc_absent", b["guest_rustc_absent"]),
            ("base_sentinel", b["base_sentinel"]),
            ("cold_marker_before", b["cold_marker_before"]),
            ("userdata_before", b["userdata_before"]),
            ("bundle_sha256_verified_in_guest", b["bundle_sha256_verified_in_guest"]),
            ("overlay_file", b["overlay_file"]),
        ])

    boots = OrderedDict([
        ("cold", _clean_boot_summary(boot_cold)),
        ("reopen", _clean_boot_summary(boot_reopen)),
        ("fresh", _clean_boot_summary(boot_fresh)),
    ])

    os112_reaudit = _build_os112_reaudit(cold_apps)
    handwritten_disk = gate.verify_handwritten_syntax_on_disk(repo_root)
    auto_os_status_after = _git_status_digest(auto_os_dir)

    out_symlinks = count_symlinks(out_dir)

    receipt = OrderedDict([
        ("schema", STATION_B_KVM_RECEIPT_SCHEMA),
        ("generated_at_utc", gate.utc_now_iso()),
        ("plan_id", PLAN_ID),
        ("spec_delta", SPEC_DELTA),
        ("station", STATION),
        ("next_station", NEXT_STATION),
        ("passed", False),  # computed below after strict self-validation
        ("target_triple", gate.TARGET_TRIPLE),
        ("target_abi", "AAPCS64"),
        ("target_elf_machine", m8sdk.ELF_MACHINE_AARCH64),
        ("default_product_impl", gate.DEFAULT_PRODUCT_IMPL),
        ("host_machine", platform.machine()),
        ("host_kernel", platform.release()),
        ("guest_image_provenance", GUEST_IMAGE_PROVENANCE),
        ("inputs", OrderedDict([
            ("station_a_freeze_manifest_path", str(station_a_manifest_path)),
            ("station_a_freeze_manifest_sha256", station_a_sha),
            ("station_a_bundle_digest", station_a_manifest["arm64_app_bundle"]["bundle_digest"]),
            ("station_a_bundle_files_count", station_a_manifest["arm64_app_bundle"]["files_count"]),
            ("sdk_manifest_path", str(sdk_manifest_path)),
            ("sdk_manifest_sha256", gate.sha256_file(sdk_manifest_path)),
            ("aav_bin_sha256", disks["aav_sha256"]),
        ])),
        ("cross_repo_locks", OrderedDict([
            ("auto_lang_commit", _git_rev_parse(repo_root, "HEAD")),
            ("auto_lang_branch", _git_branch_name(repo_root)),
            ("auto_os_main_commit", auto_os_main_sha),
            ("auto_os_worktree_untouched", auto_os_status_before == auto_os_status_after),
            ("auto_os_distro_commit", auto_os_distro_sha),
            ("auto_ui_commit_from_station_a", station_a_manifest["honest_boundaries"]["ui290_v01_plan1482_hardening_delta"]["auto_ui_commit"]),
        ])),
        ("toolset", OrderedDict([
            ("qemu_version", toolset["qemu_version"]),
            ("qemu_sha256", toolset["qemu_sha256"]),
            ("qemu_img_version", toolset["qemu_img_version"]),
            ("qemu_img_sha256", toolset["qemu_img_sha256"]),
            ("vmlinuz_sha256", toolset["vmlinuz_sha256"]),
            ("kernel_image_sha256", toolset["kernel_image_sha256"]),
            ("kernel_image_arm64_magic", toolset["kernel_image_arm64_magic"]),
            ("guest_busybox_sha256", toolset["guest_busybox_sha256"]),
            ("guest_ld_so_sha256", toolset["guest_ld_so_sha256"]),
            ("guest_libc_so_sha256", toolset["guest_libc_so_sha256"]),
            ("guest_libgcc_so_sha256", toolset["guest_libgcc_so_sha256"]),
            ("apt_sha512_verified_count", toolset["apt_sha512_verified_count"]),
        ])),
        ("qmp_kvm_probe", OrderedDict([
            ("vm_name", qmp_probe["vm_name"]),
            ("bwrap_isolated", qmp_probe["bwrap_isolated"]),
            ("qemu_version", qmp_probe["qemu_version"]),
            ("qemu_sha256", qmp_probe["qemu_sha256"]),
            ("kvm_present", qmp_probe["kvm_present"]),
            ("kvm_enabled", qmp_probe["kvm_enabled"]),
            ("qmp_status", qmp_probe["qmp_status"]),
            ("exit_code", qmp_probe["exit_code"]),
            ("elapsed_seconds", qmp_probe["elapsed_seconds"]),
            ("qemu_argv", qmp_probe["qemu_argv"]),
            ("qmp_probe_file", QMP_PROBE_FILENAME),
        ])),
        ("disk_immutability", OrderedDict([
            ("payload_disk_sha256_before", disks["payload_sha256_before"]),
            ("payload_disk_sha256_after", payload_sha_after),
            ("payload_disk_immutable", disks["payload_sha256_before"] == payload_sha_after),
            ("state_base_sha256_before", disks["state_base_sha256_before"]),
            ("state_base_sha256_after", state_base_sha_after),
            ("state_base_immutable", disks["state_base_sha256_before"] == state_base_sha_after),
        ])),
        ("elf_and_loader_audit", OrderedDict([
            ("aav_static_elf", disks["aav_elf_audit"]),
            ("apps", disks["app_elf_audit"]),
        ])),
        ("boots", boots),
        ("guest_app_execution_cold", cold_apps),
        ("guest_app_execution_fresh", fresh_apps),
        ("guest_lifecycle", lifecycle),
        ("os112_exclusion_reaudit", os112_reaudit),
        ("honest_boundaries", OrderedDict([
            ("guest_image_provenance", GUEST_IMAGE_PROVENANCE),
            ("cosmic_wayland_gui_boundary", OrderedDict([
                ("status", COSMIC_WAYLAND_BOUNDARY_STATUS),
                ("wayland_compositor_booted", False),
                ("nixos_spark_cosmic_image_booted", False),
                ("reason", (
                    "Minimal Ubuntu 24.04 ARM64 Linux kernel (6.8.0-163-generic) + verified "
                    "busybox/glibc/libgcc initramfs + read-only virtio Station A bundle proved "
                    "real KVM acceleration, kernel/ELF/loader/dynamic-lib execution, 6x3=18 AACE "
                    "apps (AAC+AAV+AA2R), persistence, upgrade/corrupt-reject/rollback, service "
                    "disconnect/reconnect, and OS-112 no-rustc AAV execution without downloading "
                    "the ~2.1 GiB NixOS sparkCosmic desktop image; full COSMIC Wayland window "
                    "rendering stays explicitly deferred to auto-os NixOS sparkCosmic / Station D "
                    "VMware Wayland."
                )),
            ])),
            ("windows_and_vmware_not_signed_on_spark", True),
        ])),
        ("handwritten_syntax_on_disk", handwritten_disk),
        ("symlinks_found", len(out_symlinks)),
        ("leftover_worktrees", 0),
    ])

    # Tentatively mark passed=True and run strict self-validation
    receipt["passed"] = True
    viols = validate_station_b_receipt(receipt, repo_root=repo_root)
    if viols:
        receipt["passed"] = False
        receipt["validation_violations"] = viols

    receipt_path = out_dir / RECEIPT_FILENAME
    gate.write_json(receipt_path, receipt)

    # Re-check symlinks after writing receipt
    final_symlinks = count_symlinks(out_dir)
    if final_symlinks:
        raise RuntimeError(f"Symlinks found in {out_dir}: {final_symlinks}")
    if viols:
        raise RuntimeError(f"Station B receipt failed self-validation: {json.dumps(viols, indent=2)}")

    print(
        f"[M8.5-B DONE] receipt={receipt_path} sha256={gate.sha256_file(receipt_path)} "
        f"cold={cold_apps['passed_runs']}/{cold_apps['total_runs']} "
        f"fresh={fresh_apps['passed_runs']}/{fresh_apps['total_runs']} "
        f"symlinks=0 passed=True",
        flush=True,
    )
    return receipt


# ---------------------------------------------------------------------------
# Strict Receipt Validator (`--validate`) & Doc Verifier (`--verify-doc`)
# ---------------------------------------------------------------------------


def validate_station_b_receipt(
    receipt: dict[str, Any],
    repo_root: Path | None = None,
) -> list[dict[str, str]]:
    viols: list[dict[str, str]] = []
    if not isinstance(receipt, dict):
        return [_viol(ERR_BAD_SCHEMA, "root", "receipt must be a JSON object")]

    if receipt.get("schema") != STATION_B_KVM_RECEIPT_SCHEMA:
        viols.append(_viol(
            ERR_BAD_SCHEMA, "schema",
            f"expected `{STATION_B_KVM_RECEIPT_SCHEMA}`, got {receipt.get('schema')!r}",
        ))
    if receipt.get("station") != STATION or receipt.get("next_station") != NEXT_STATION:
        viols.append(_viol(
            ERR_BAD_SCHEMA, "station",
            f"expected station={STATION} next_station={NEXT_STATION}",
        ))
    if receipt.get("passed") is not True:
        viols.append(_viol(ERR_NOT_PASSED, "passed", f"passed must be true, got {receipt.get('passed')!r}"))
    if receipt.get("default_product_impl") != gate.DEFAULT_PRODUCT_IMPL:
        viols.append(_viol(
            gate.ERR_DEFAULT_NOT_RACE, "default_product_impl",
            f"default_product_impl must remain `RACE`, got {receipt.get('default_product_impl')!r}",
        ))
    if receipt.get("symlinks_found") != 0:
        viols.append(_viol(
            ERR_SYMLINK_FOUND, "symlinks_found",
            f"symlinks_found must be 0, got {receipt.get('symlinks_found')!r}",
        ))

    # 1. QMP KVM probe validation
    qmp = receipt.get("qmp_kvm_probe")
    if not isinstance(qmp, dict):
        viols.append(_viol(ERR_KVM_NOT_ENABLED, "qmp_kvm_probe", "missing qmp_kvm_probe object"))
    else:
        if qmp.get("kvm_present") is not True or qmp.get("kvm_enabled") is not True:
            viols.append(_viol(
                ERR_KVM_NOT_ENABLED, "qmp_kvm_probe",
                f"KVM must be present=true & enabled=true, got present={qmp.get('kvm_present')!r} enabled={qmp.get('kvm_enabled')!r}",
            ))
        if qmp.get("exit_code") != 0 or qmp.get("qmp_status") != "prelaunch":
            viols.append(_viol(
                ERR_KVM_NOT_ENABLED, "qmp_kvm_probe.status",
                f"expected exit_code=0 & qmp_status='prelaunch', got rc={qmp.get('exit_code')!r} status={qmp.get('qmp_status')!r}",
            ))
        argv = qmp.get("qemu_argv") or []
        argv_str = " ".join(str(x) for x in argv)
        for req_tok in ("-machine virt", "-accel kvm", "-cpu host"):
            if req_tok not in argv_str:
                viols.append(_viol(
                    ERR_KVM_NOT_ENABLED, "qmp_kvm_probe.qemu_argv",
                    f"qemu_argv missing required token `{req_tok}`",
                ))
        if not gate.is_hex64(qmp.get("qemu_sha256")):
            viols.append(_viol(ERR_KVM_NOT_ENABLED, "qmp_kvm_probe.qemu_sha256", "missing 64-hex qemu_sha256"))

    # 2. Disk immutability validation
    disks = receipt.get("disk_immutability")
    if not isinstance(disks, dict):
        viols.append(_viol(ERR_BASE_IMAGE_MUTATED, "disk_immutability", "missing disk_immutability"))
    else:
        for prefix in ("payload_disk", "state_base"):
            before = disks.get(f"{prefix}_sha256_before")
            after = disks.get(f"{prefix}_sha256_after")
            flag = disks.get(f"{prefix}_immutable")
            if not gate.is_hex64(before) or not gate.is_hex64(after) or before != after or flag is not True:
                viols.append(_viol(
                    ERR_BASE_IMAGE_MUTATED, f"disk_immutability.{prefix}",
                    f"{prefix} SHA-256 mutated or invalid: before={before!r} after={after!r} immutable={flag!r}",
                ))

    # 3. 3-boot (`cold`, `reopen`, `fresh`) validation
    boots = receipt.get("boots")
    if not isinstance(boots, dict):
        viols.append(_viol(ERR_DUPLICATE_BOOT_ID, "boots", "missing boots object"))
    else:
        boot_ids: list[str] = []
        for rname in ("cold", "reopen", "fresh"):
            b = boots.get(rname)
            if not isinstance(b, dict):
                viols.append(_viol(ERR_DUPLICATE_BOOT_ID, f"boots.{rname}", f"missing `{rname}` boot record"))
                continue
            bid = b.get("boot_id")
            if not isinstance(bid, str) or not UUID_RE.match(bid):
                viols.append(_viol(ERR_DUPLICATE_BOOT_ID, f"boots.{rname}.boot_id", f"invalid UUID boot_id: {bid!r}"))
            else:
                boot_ids.append(bid)
            if b.get("guest_uname_m") != "aarch64" or b.get("pid1_elf_machine") != m8sdk.ELF_MACHINE_AARCH64:
                viols.append(_viol(
                    ERR_WRONG_GUEST_ARCH, f"boots.{rname}.arch",
                    f"expected aarch64 & EM_AARCH64(183), got uname_m={b.get('guest_uname_m')!r} pid1={b.get('pid1_elf_machine')!r}",
                ))
            if b.get("guest_rustc_absent") is not True:
                viols.append(_viol(
                    ERR_RUSTC_PRESENT, f"boots.{rname}.guest_rustc_absent",
                    f"guest must have zero rustc/cargo, got {b.get('guest_rustc_absent')!r}",
                ))
            if b.get("qemu_exit_code") != 0 or b.get("bundle_sha256_verified_in_guest") is not True:
                viols.append(_viol(
                    ERR_APP_EXEC_FAILED, f"boots.{rname}",
                    f"guest boot failed exit={b.get('qemu_exit_code')!r} bundle_ok={b.get('bundle_sha256_verified_in_guest')!r}",
                ))

        if len(boot_ids) == 3 and len(set(boot_ids)) != 3:
            viols.append(_viol(
                ERR_DUPLICATE_BOOT_ID, "boots.boot_ids",
                f"all 3 boots must have distinct boot_ids, got {boot_ids}",
            ))

        b_cold = boots.get("cold") or {}
        b_reopen = boots.get("reopen") or {}
        b_fresh = boots.get("fresh") or {}
        cold_nonce = b_cold.get("nonce")
        if (
            b_cold.get("cold_marker_before") != "ABSENT"
            or not isinstance(cold_nonce, str)
            or b_reopen.get("cold_marker_before") != f"PRESENT:{cold_nonce}"
            or b_fresh.get("cold_marker_before") != "ABSENT"
        ):
            viols.append(_viol(
                ERR_MARKER_LIFECYCLE, "boots.cold_marker_before",
                f"expected ABSENT -> PRESENT:{cold_nonce} -> ABSENT, got "
                f"{b_cold.get('cold_marker_before')!r} -> {b_reopen.get('cold_marker_before')!r} -> {b_fresh.get('cold_marker_before')!r}",
            ))

    # 4. In-guest 6x3=18 AACE app execution validation (both `cold` and `fresh`)
    for exec_key in ("guest_app_execution_cold", "guest_app_execution_fresh"):
        exec_obj = receipt.get(exec_key)
        if not isinstance(exec_obj, dict):
            viols.append(_viol(ERR_APP_EXEC_FAILED, exec_key, f"missing `{exec_key}`"))
            continue
        if exec_obj.get("total_runs") != 18 or exec_obj.get("passed_runs") != 18:
            viols.append(_viol(
                ERR_APP_EXEC_FAILED, f"{exec_key}.passed_runs",
                f"expected 18/18 passed runs, got {exec_obj.get('passed_runs')}/{exec_obj.get('total_runs')}",
            ))
        if exec_obj.get("max_aav_live_allocs") != 0:
            viols.append(_viol(
                ERR_APP_EXEC_FAILED, f"{exec_key}.max_aav_live_allocs",
                f"expected max_aav_live_allocs==0, got {exec_obj.get('max_aav_live_allocs')!r}",
            ))
        apps = exec_obj.get("apps")
        if not isinstance(apps, dict):
            viols.append(_viol(ERR_APP_EXEC_FAILED, f"{exec_key}.apps", "missing apps map"))
            continue
        for app_id, exp in EXPECTED_APP_VALUES.items():
            a = apps.get(app_id)
            if not isinstance(a, dict):
                viols.append(_viol(ERR_APP_EXEC_FAILED, f"{exec_key}.apps.{app_id}", f"missing app `{app_id}`"))
                continue
            aac = a.get("aac") or {}
            aa2r = a.get("aa2r") or {}
            aav = a.get("aav") or {}
            if aac.get("exit_code") != exp or aac.get("passed") is not True:
                viols.append(_viol(
                    ERR_APP_EXEC_FAILED, f"{exec_key}.apps.{app_id}.aac",
                    f"expected exit_code={exp}, got {aac}",
                ))
            if aa2r.get("exit_code") != 0 or aa2r.get("stdout") != f"value:{exp}" or aa2r.get("passed") is not True:
                viols.append(_viol(
                    ERR_APP_EXEC_FAILED, f"{exec_key}.apps.{app_id}.aa2r",
                    f"expected rc=0 stdout='value:{exp}', got {aa2r}",
                ))
            if (
                aav.get("exit_code") != 0
                or aav.get("status") != "OK"
                or aav.get("result") != f"i32:{exp}"
                or aav.get("live_allocs") != 0
                or aav.get("passed") is not True
            ):
                viols.append(_viol(
                    ERR_APP_EXEC_FAILED, f"{exec_key}.apps.{app_id}.aav",
                    f"expected OK i32:{exp} live_allocs=0, got {aav}",
                ))

    # 5. Persistence, upgrade, corrupt-reject, rollback, service disconnect/reconnect
    lc = receipt.get("guest_lifecycle")
    if not isinstance(lc, dict):
        viols.append(_viol(ERR_LIFECYCLE_FAILED, "guest_lifecycle", "missing guest_lifecycle"))
    else:
        for req_bool in (
            "persistence_across_reopen_passed",
            "upgrade_v1_to_v2_preserved_data",
            "corrupt_1byte_upgrade_rejected_before_activation",
            "rollback_v2_to_v1_preserved_data",
            "service_disconnect_reconnect_passed",
        ):
            if lc.get(req_bool) is not True:
                viols.append(_viol(
                    ERR_LIFECYCLE_FAILED, f"guest_lifecycle.{req_bool}",
                    f"`{req_bool}` must be true, got {lc.get(req_bool)!r}",
                ))
        if not gate.is_hex64(lc.get("userdata_utf8_sha256")):
            viols.append(_viol(ERR_LIFECYCLE_FAILED, "guest_lifecycle.userdata_utf8_sha256", "missing 64-hex userdata SHA-256"))

    # 6. OS-112 10-row AV exclusion re-audit & honest COSMIC Wayland boundary
    reaudit = receipt.get("os112_exclusion_reaudit")
    if not isinstance(reaudit, dict):
        viols.append(_viol(ERR_OS112_REAUDIT_INVALID, "os112_exclusion_reaudit", "missing os112_exclusion_reaudit"))
    else:
        rows = reaudit.get("rows")
        if not isinstance(rows, list) or len(rows) != 10:
            viols.append(_viol(
                ERR_OS112_REAUDIT_INVALID, "os112_exclusion_reaudit.rows",
                f"expected exactly 10 OS-112 AV exclusion rows, got {len(rows) if isinstance(rows, list) else type(rows).__name__}",
            ))
        else:
            seen_pairs = set()
            for r in rows:
                pair = (r.get("os112_app_id"), r.get("os112_mode"))
                seen_pairs.add(pair)
                if r.get("aace_guest_execution_verdict") != OS112_AACE_EXEC_VERDICT:
                    viols.append(_viol(
                        ERR_OS112_REAUDIT_INVALID, f"os112_exclusion_reaudit.{pair}",
                        f"expected `{OS112_AACE_EXEC_VERDICT}`, got {r.get('aace_guest_execution_verdict')!r}",
                    ))
                if r.get("aace_aav_live_allocs") != 0:
                    viols.append(_viol(
                        ERR_OS112_REAUDIT_INVALID, f"os112_exclusion_reaudit.{pair}.live_allocs",
                        f"expected 0 live_allocs, got {r.get('aace_aav_live_allocs')!r}",
                    ))
            expected_pairs = {(c["os112_app_id"], c["os112_mode"]) for c in OS112_AV_EXCLUDED_CELLS}
            if seen_pairs != expected_pairs:
                viols.append(_viol(
                    ERR_OS112_REAUDIT_INVALID, "os112_exclusion_reaudit.pairs",
                    f"missing OS-112 pairs: {sorted(expected_pairs - seen_pairs)}",
                ))

    hb = receipt.get("honest_boundaries")
    if not isinstance(hb, dict):
        viols.append(_viol(ERR_OS112_REAUDIT_INVALID, "honest_boundaries", "missing honest_boundaries"))
    else:
        cwb = hb.get("cosmic_wayland_gui_boundary")
        if not isinstance(cwb, dict) or cwb.get("status") != COSMIC_WAYLAND_BOUNDARY_STATUS:
            viols.append(_viol(
                ERR_OS112_REAUDIT_INVALID, "honest_boundaries.cosmic_wayland_gui_boundary",
                f"must honestly declare `{COSMIC_WAYLAND_BOUNDARY_STATUS}` when minimal guest is used",
            ))

    # 7. 5/5 handwritten syntax SHA-256 unchanged (record + optional live disk)
    viols.extend(gate._check_handwritten_record(receipt.get("handwritten_syntax_on_disk"), "receipt.handwritten_syntax_on_disk"))
    if repo_root is not None:
        viols.extend(gate._check_handwritten_disk(repo_root, "disk"))

    return viols


def verify_station_b_doc(doc_path: Path) -> list[dict[str, str]]:
    viols: list[dict[str, str]] = []
    if not doc_path.is_file():
        return [_viol(ERR_DOC_MISSING_TOKEN, str(doc_path), "Station B verification doc does not exist")]
    text = doc_path.read_text(encoding="utf-8")
    for token in REQUIRED_DOC_TOKENS:
        if token not in text:
            viols.append(_viol(
                ERR_DOC_MISSING_TOKEN, str(doc_path),
                f"missing required token `{token}` in Station B verification doc",
            ))
    return viols


# ---------------------------------------------------------------------------
# CLI entrypoint
# ---------------------------------------------------------------------------


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="PLAN-1523 (M8.5-B) Spark Aunix ARM64 KVM Guest Verifier")
    parser.add_argument("--run", action="store_true", help="Run full live Station B KVM/QEMU verification")
    parser.add_argument("--out", type=Path, help="Output directory for Station B receipt & serial logs (0 symlinks)")
    parser.add_argument(
        "--artifacts-root",
        type=Path,
        default=Path(os.environ.get("AUTO_PLAN_ARTIFACTS") or "/home/zpm/autostack/plan-artifacts/plan-1523"),
        help="Private plan-1523 artifacts root (holds tools/, guest-kernel/, guest-libs/, tmp/)",
    )
    parser.add_argument(
        "--station-a-manifest",
        type=Path,
        default=Path("/home/zpm/autostack/plan-artifacts/plan-1519/m85-a3/station-a-freeze-manifest.json"),
        help="Path to Station A frozen manifest JSON",
    )
    parser.add_argument(
        "--sdk-dir",
        type=Path,
        default=Path("/home/zpm/autostack/plan-artifacts/plan-1510/sdk-v1"),
        help="Path to clean offline M8 SDK directory",
    )
    parser.add_argument("--validate", type=Path, help="Validate a station-b-kvm-receipt.json file")
    parser.add_argument("--no-disk-check", action="store_true", help="Skip live on-disk aac/syntax/ check during --validate")
    parser.add_argument("--verify-doc", type=Path, help="Verify docs/guides/m85-station-b-kvm-verification.md")
    args = parser.parse_args(argv)

    if args.run:
        if not args.out:
            parser.error("--run requires --out <dir>")
        run_station_b(
            out_dir=args.out,
            artifacts_root=args.artifacts_root,
            station_a_manifest_path=args.station_a_manifest,
            sdk_dir=args.sdk_dir,
            repo_root=REPO_ROOT,
        )
        return 0

    if args.validate:
        receipt = json.loads(args.validate.read_text(encoding="utf-8"))
        viols = validate_station_b_receipt(
            receipt,
            repo_root=None if args.no_disk_check else REPO_ROOT,
        )
        if viols:
            print(json.dumps({"ok": False, "violations": viols}, ensure_ascii=False, indent=2))
            return 1
        print(json.dumps({
            "ok": True,
            "schema": receipt.get("schema"),
            "passed": receipt.get("passed"),
            "violations": [],
        }, ensure_ascii=False, indent=2))
        return 0

    if args.verify_doc:
        viols = verify_station_b_doc(args.verify_doc)
        if viols:
            print(json.dumps({"ok": False, "violations": viols}, ensure_ascii=False, indent=2))
            return 1
        print(json.dumps({"ok": True, "doc": str(args.verify_doc), "violations": []}, ensure_ascii=False, indent=2))
        return 0

    parser.print_help()
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
