#!/usr/bin/env python3
"""PLAN-1524 (M8.5-CD): Turnkey Windows x64 (Station C) & VMware Aunix x64
(Station D) Handoff Kit Generator and Anti-Spoofing Cross-Platform Receipt Gate.

Strict platform-honesty rules (v06-m4-m13-platforms.md#m85 & Design 78 §5):
  - Spark Linux ARM64 (`aarch64-unknown-linux-gnu`) MUST NEVER fabricate or
    self-sign Station C (Windows x64) or Station D (VMware Aunix x64).
  - `master` keeps `default_product_impl = "RACE"` and 0-byte unchanged
    handwritten syntax files until A + B + C + D all pass (or explicit user
    waiver is granted for Station E).
  - Station C receipts MUST come from real `host_os == "windows"` and
    `host_arch == "x86_64"`; Linux / ARM64 receipts fail closed with
    `M85_CD_WRONG_HOST_PLATFORM`.
  - Station D receipts MUST come from real `guest_os == "linux"`,
    `guest_arch == "x86_64"`, and `hypervisor == "vmware"`; ARM64 / KVM
    receipts fail closed with `M85_CD_WRONG_GUEST_PLATFORM`.

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1524"
  mkdir -p "$P/tmp" "$P/m85-cd"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp"

  python3 -B scripts/m85_cd_windows_handoff.py --emit --out "$P/m85-cd"
  python3 -B scripts/m85_cd_windows_handoff.py --validate-handoff "$P/m85-cd/windows-cd-handoff-manifest.json"
  python3 -B scripts/m85_cd_windows_handoff.py --validate-c-receipt <station-c-receipt.json> [--handoff "$P/m85-cd/windows-cd-handoff-manifest.json"]
  python3 -B scripts/m85_cd_windows_handoff.py --validate-d-receipt <station-d-receipt.json> [--handoff "$P/m85-cd/windows-cd-handoff-manifest.json"]
"""

from __future__ import annotations

import argparse
from collections import OrderedDict
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m85_a3_product_parity as a3  # noqa: E402
import m85_b_kvm_guest_verify as station_b  # noqa: E402
import m85_dual_track_gate as gate  # noqa: E402
import m8_isolation_audit as m8iso  # noqa: E402

WINDOWS_CD_HANDOFF_SCHEMA = "m85.windows-cd-handoff/1"
STATION_C_RECEIPT_SCHEMA = "m85.station-c-windows-receipt/1"
STATION_D_RECEIPT_SCHEMA = "m85.station-d-vmware-receipt/1"

PLAN_ID = "PLAN-1524"
SPEC_DELTA = "SD-1524-01"
HANDOFF_FILENAME = "windows-cd-handoff-manifest.json"

STATION_C_PENDING_STATUS = "PENDING_WINDOWS_X64_HOST"
STATION_D_PENDING_STATUS = "PENDING_VMWARE_AUNIX_X64_HOST"
MASTER_CUTOVER_GATE = "REQUIRES_A_B_C_D_PASS_OR_EXPLICIT_USER_WAIVER"
DEFAULT_PRODUCT_IMPL = "RACE"

# Frozen validation & anti-spoofing error codes (SD-1524-01)
ERR_BAD_SCHEMA = "M85_CD_BAD_SCHEMA"
ERR_WRONG_HOST_PLATFORM = "M85_CD_WRONG_HOST_PLATFORM"
ERR_WRONG_GUEST_PLATFORM = "M85_CD_WRONG_GUEST_PLATFORM"
ERR_INCOMPLETE_CHECKLIST = "M85_CD_INCOMPLETE_CHECKLIST"
ERR_COMMIT_MISMATCH = "M85_CD_COMMIT_MISMATCH"
ERR_UNRESOLVED_DIFF = "M85_CD_UNRESOLVED_DIFF"
ERR_DEFAULT_IMPL_MUTATED = "M85_CD_DEFAULT_IMPL_MUTATED"
ERR_NOT_PASSED = "M85_CD_NOT_PASSED"
ERR_HANDOFF_INVALID = "M85_CD_HANDOFF_INVALID"
ERR_SELF_SIGN_FORBIDDEN = "M85_CD_SELF_SIGN_FORBIDDEN"
ERR_SYMLINK_FOUND = "M85_CD_SYMLINK_FOUND"
ERR_BUNDLE_MISMATCH = "M85_CD_BUNDLE_MISMATCH"

HEX40_RE = re.compile(r"^[0-9a-f]{40}$")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")

REQUIRED_10_REPOS: tuple[str, ...] = (
    "auto-lang",
    "auto-parser",
    "auto-ui",
    "auto-man",
    "auto-os",
    "auto-notes",
    "auto-explorer",
    "auto-launcher",
    "auto-term",
    "auto-os-config",
)

STATION_C_CHECKLIST_IDS: tuple[str, ...] = tuple(f"C-{i:02d}" for i in range(1, 13))
STATION_D_CHECKLIST_IDS: tuple[str, ...] = tuple(f"D-{i:02d}" for i in range(1, 10))

# The archived M8 handoff remains readable. New deliveries use the same
# Parser-022 sources with the single missing ace-native dependency locked.
PARSER_M8 = "d167ed8917f17a4be2f564573f60f3f341b82021"
PARSER_WINDOWS = "ec94e23571cce8c454720160e29eb6a81109a027"
PARSER_LOCKS = {
    PARSER_M8: "e33f47a62a0d4be5f1cfaf0cabdb25ee9507015da83c0143189a8848b6eca640",
    PARSER_WINDOWS: "8ddfa6ec653e76e984ba0a9567ab7f76a81578ce8020df59b9e454fbd93a9ab8",
}


def _viol(code: str, where: str, detail: str) -> dict[str, str]:
    return OrderedDict([
        ("code", code),
        ("category", "windows-cd-handoff"),
        ("where", where),
        ("detail", detail),
    ])


def sha256_file(path: Path) -> tuple[str, int]:
    h = hashlib.sha256()
    total = 0
    with path.open("rb") as fh:
        while True:
            chunk = fh.read(65536)
            if not chunk:
                break
            h.update(chunk)
            total += len(chunk)
    return h.hexdigest(), total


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


def _git_output(repo_dir: Path, args: list[str]) -> str | None:
    if not repo_dir.exists():
        return None
    proc = subprocess.run(
        ["git", "-C", str(repo_dir), *args],
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        return None
    return proc.stdout.strip()


def _autostack_root(repo_root: Path) -> Path:
    found = m8iso.find_autostack_root(repo_root)
    return found if found is not None else (Path.home() / "autostack")


def build_station_c_checklist(auto_lang_commit: str, auto_parser_commit: str) -> list[dict[str, Any]]:
    """PLAN-1526 in verification. All items remain unsigned.

    PowerShell 7 commands use the bindings, prerequisites and execution order
    in docs/guides/m85-windows-intake-and-runbook.md. The full evidence
    requirements include the independent comparisons and desktop observations.
    """
    recovery = (
        "python -B scripts/m8_c1_three_path_recovery.py --platform windows-x64 "
        '--gen-next "$D/gen-next.exe" --gen-next-sha256 $GenNextPin --gen1 $G '
        "--previous-ace $Previous --previous-ace-sha256 $PreviousPin "
        "--seed-snapshot $Seed --seed-digest $SeedPin --zero-build $Cold "
        "--frozen-race $Race --race-digest $RacePin --promotions $Stages --promotion-digest $PromotionPin"
    )
    return [
        OrderedDict([
            ("id", "C-01"),
            ("title", "RACE default preserved + explicit --ace-impl=auto dual-track parity"),
            ("milestone_refs", ["M8.5-C", "M5", "M8"]),
            ("required", True),
            ("owner", "auto-lang"),
            ("claim_cmd", (
                f"if ((git rev-parse HEAD) -ne '{auto_lang_commit}' -or (git -C ../auto-parser rev-parse HEAD) -ne '{auto_parser_commit}') {{ throw 'wrong candidate' }}"
            )),
            ("verify_cmd", (
                "cargo test --offline --locked -p auto-host-runtime --lib -- ace_impl aace_cli && "
                "& $Cli --sdk-root \"$P/missing\" --cache-dir \"$P/aace-cache\" --race-cache-dir \"$P/race-cache\" check --project \"$P/apps/counter/src\" && "
                "& $Cli --ace-impl=auto --sdk-root $WinSdk --cache-dir \"$P/aace-cache\" --race-cache-dir \"$P/race-cache\" check --project \"$P/apps/counter/src\""
            )),
            ("expected_evidence", (
                "Omitted --ace-impl resolves to RACE (origin=default_omitted, sdk_probed=false, aace_invocations=0); "
                "explicit --ace-impl=auto runs clean AACE with race_invocations=0 and disjoint cache namespace."
            )),
            ("status", STATION_C_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "C-02"),
            ("title", "MSVC toolchain, PE/COFF object emission, DLL import/export & Win64 ABI"),
            ("milestone_refs", ["M8.5-C", "M5", "M6"]),
            ("required", True),
            ("owner", "auto-lang"),
            ("claim_cmd", (
                "rustc -vV"
            )),
            ("verify_cmd", (
                "& $Cli --ace-impl=auto --sdk-root $WinSdk --cache-dir \"$P/aace-cache\" --race-cache-dir \"$P/race-cache\" build --project \"$P/apps/counter/src\" --out \"$P/station-c/counter.exe\" --verify-run && "
                "cargo test --offline --locked -p ace-abi --test conformance -- --test-threads=1 win64 ffi_1b_wide_scalars_1304 ffi_2a_repr_c_struct_enum_1306 && "
                "python -B scripts/test_m8_sdk_package.py TestM8SdkPackage.test_windows_pe_and_coff_require_real_target_and_valid_layout TestM8SdkPackage.test_guest_elf_and_archives_cannot_be_used_for_windows_or_spark && "
                "python -B -c \"import sys,pathlib; sys.path.insert(0,'scripts'); import m8_sdk_package as sdk; read=pathlib.Path.read_bytes; pe,elf=map(pathlib.Path,sys.argv[1:]); sys.exit(0 if sdk.inspect_pe_x64(read(pe)).get('valid') and sdk.inspect_pe_x64(read(elf)).get('code')=='aace.sdk/wrong-target' else 1)\" \"$P/station-c/counter.exe\" \"$Bundle/apps/counter/counter.aac.elf\""
            )),
            ("expected_evidence", (
                "x86_64-pc-windows-msvc PE/COFF machine=0x8664 (AMD64), Win64 shadow-space/calling convention verified, "
                "and same-arch Linux x86_64 ELF inputs rejected fail-closed."
            )),
            ("status", STATION_C_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "C-03"),
            ("title", "Windows native 3-generation bootstrap fixed point & 3-path recovery"),
            ("milestone_refs", ["M8.5-C", "M7", "M8"]),
            ("required", True),
            ("owner", "auto-lang"),
            ("claim_cmd", (
                "git rev-parse --verify 'v0.6-M7^{commit}'"
            )),
            ("verify_cmd", (
                "python -B scripts/m7_bootstrap_verify.py --target $Win --gen-next \"$D/gen-next.exe\" --gen1 $G --out \"$P/bootstrap-r1\" && "
                f'{recovery} --run --path-jobs 1 --out "$P/win-c1" && '
                f'{recovery} --validate-receipt "$P/win-c1/three-path-recovery.json"'
            )),
            ("expected_evidence", (
                "Windows Gen1 -> Gen2 -> Gen3 PE fixed point converges byte-identically; all 3 recovery paths "
                "(previous-ACE seed, AA2R zero-seed, frozen RACE snapshot) pass."
            )),
            ("status", STATION_C_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "C-04"),
            ("title", "M4 Windows replay: checked_events 12/12, lsp_cli_roundtrip_971 & CRLF spans"),
            ("milestone_refs", ["M4", "M8.5-C"]),
            ("required", True),
            ("owner", "auto-lang"),
            ("claim_cmd", (
                "& \"$EX/m4-checked-events.exe\" prepare --gen1 $G --out \"$P/m4ce-r1\""
            )),
            ("verify_cmd", (
                "cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend -- --test-threads=1 m4::checked_events:: && "
                "cargo test --offline --locked -p ace-aac-syntax-conformance --features portable-frontend --test portable_frontend -- --test-threads=1 --skip m4::checked_events:: --skip ::performance:: && "
                "cargo test --offline --locked --manifest-path ../auto-ui/Cargo.toml -p auto-lsp --test lsp_cli_roundtrip_971 -- --test-threads=1"
            )),
            ("expected_evidence", (
                "All 12/12 checked_events cases pass on Windows Gen1 frontend, lsp_cli_roundtrip_971 passes, "
                "CRLF line/column/UTF-16 spans and Windows path separators match independent expectations, "
                "and 1425/1437 static-lib blocking holds."
            )),
            ("status", STATION_C_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "C-05"),
            ("title", "M5 Windows SDK, plugin upgrade/rollback & undeclared-dep / wrong-host rejection"),
            ("milestone_refs", ["M5", "M8.5-C"]),
            ("required", True),
            ("owner", "auto-lang"),
            ("claim_cmd", (
                "python -B scripts/m8_sdk_package.py --target $Win --validate-sdk $WinSdk"
            )),
            ("verify_cmd", (
                "python -B scripts/m8_sdk_package.py --target $Win --verify-relocated --sdk $WinSdk --cli $Cli --workdir \"$P/sdkwork/consumer2\" && "
                "python -B scripts/test_m8_sdk_package.py && "
                "Test-WindowsDialectUpgrade"
            )),
            ("expected_evidence", (
                "Relocatable Windows SDK verified with 0 symlinks, 0 absolute host paths, plugin upgrade/rollback tested, "
                "and undeclared deps or ARM64/Linux host tools rejected fail-closed."
            )),
            ("status", STATION_C_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "C-06"),
            ("title", "M6 Win64 FFI argument passing, DLL dynamic loading, callbacks & async cancellation"),
            ("milestone_refs", ["M6", "M8.5-C"]),
            ("required", True),
            ("owner", "auto-lang"),
            ("claim_cmd", (
                "& \"$EX/prepare_1398.exe\" \"$P/dll\" $Win"
            )),
            ("verify_cmd", (
                "cargo test --offline --locked -p ace-abi --test conformance -- --test-threads=1 ffi_3a_general_callback_1309 ffi_3b_slice_async_parity_1310 win64 CancelScope cancel_scope && "
                "cargo test --offline --locked -p ace-av --test conformance -- --test-threads=1 sync_cancel_1230::sync_cancel_1230_v01_ && "
                "cargo test --offline --locked -p ace-av --features test-toolchain --test plan1398_dynamic_scalar --test p1007_foreign_views --test p1007_event_ports --test p1007_event_provider_threads -- --test-threads=1 --skip process_abi_matches_native && "
                "cargo test --offline --locked -p auto-lang-ace-host --test m6_inprocess_service -- --test-threads=1"
            )),
            ("expected_evidence", (
                "Win64 struct/float/int ABI, real MSVC DLL export loading, reentrant callbacks, async cancellation "
                "and final release (live_instances=0, live_owned_bytes=0) pass."
            )),
            ("status", STATION_C_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "C-07"),
            ("title", "M7 Windows seed, generated frontend regeneration, PE fixed point & Rust snapshot recovery"),
            ("milestone_refs", ["M7", "M8.5-C"]),
            ("required", True),
            ("owner", "auto-lang"),
            ("claim_cmd", (
                "& \"$D/gen-next.exe\" --build-generator --target windows-x64-msvc $G $ParserRoot \"$P/win-gen\" 900"
            )),
            ("verify_cmd", (
                "python -B scripts/m85_windows_seed.py verify --seed $Seed --digest $SeedPin --out $Cold && "
                "cargo test --offline --locked --manifest-path ../auto-parser/Cargo.toml -p auto-parser-dialect --test plan022_pure_auto_generator -- --test-threads=1 && "
                "cargo test --offline --locked -p ace-aac-syntax-conformance --test m7_generated_frontend_default -- --test-threads=1 && "
                "cargo test --offline --locked -p ace-aac-gen1-conformance --test certification -- cert_v04_ledger cert_manifest_and_ledger"
            )),
            ("expected_evidence", (
                "Pure-Auto frontend regenerated on Windows matches Spark grammar digest; Gen2==Gen3 PE fixed point verified; "
                "1143 deferred cases accounted for explicitly; Rust snapshot recovery reproduces Windows tools."
            )),
            ("status", STATION_C_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "C-08"),
            ("title", "M8 dual-track Windows product build, relocated install/upgrade preserving data & rollback"),
            ("milestone_refs", ["M8", "M8.5-C"]),
            ("required", True),
            ("owner", "auto-lang"),
            ("claim_cmd", (
                "$env:CARGO_NET_OFFLINE = 'true'"
            )),
            ("verify_cmd", (
                "python -B scripts/m8_b3_install_upgrade_verify.py --run --target $Win --sdk $WinSdk --cli $Cli --out \"$P/sdkwork/b32\" && "
                "python -B scripts/test_m8_b3_install_upgrade_verify.py"
            )),
            ("expected_evidence", (
                "Cold install v1 -> atomic upgrade v2 preserving UTF-8 user data SHA-256 -> corrupt package pre-activation "
                "rejection -> explicit rollback v2 -> v1 all pass on Windows NTFS."
            )),
            ("status", STATION_C_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "C-09"),
            ("title", "Parser-021 handoff: session_restore.rs:476 Windows file-handle lock (OS error 32) cleanup"),
            ("milestone_refs", ["M4", "M8.5-C", "Parser-021"]),
            ("required", True),
            ("owner", "auto-lang"),
            ("claim_cmd", (
                "cargo test --offline --locked -p ace-aac-incremental-conformance --test session_restore --no-run"
            )),
            ("verify_cmd", (
                "foreach ($round in 1..10) { cargo test --offline --locked -p ace-aac-incremental-conformance --test session_restore -- --test-threads=1 --nocapture; if ($LASTEXITCODE) { throw \"session_restore round $round failed\" } }"
            )),
            ("expected_evidence", (
                "session_restore.rs:476 and the strict restore failure case (historical line 944) tempdir/handle cleanup completes cleanly on Windows with 0 OS error 32 "
                "(ERROR_SHARING_VIOLATION) failures across repeated runs."
            )),
            ("status", STATION_C_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "C-10"),
            ("title", "Real Windows x64 desktop (auto-ui / AGE / RQHost) & IDE/LSP dual-track verification"),
            ("milestone_refs", ["M4", "M8", "M8.5-C"]),
            ("required", True),
            ("owner", "auto-ui"),
            ("claim_cmd", (
                "git -C ../auto-ui rev-parse HEAD && "
                "cargo build --offline --locked --manifest-path ../auto-ui/Cargo.toml -p auto-ui-runtime --features age-renderqueue --example age_renderqueue --test plan169_age_renderqueue"
            )),
            ("verify_cmd", (
                "cargo test --offline --locked --manifest-path ../auto-ui/Cargo.toml -p auto-lsp --test lsp_cli_roundtrip_971 --test lsp_ace_diagnostics_971 --test integration_test --test lsp_protocol_test -- --test-threads=1 && "
                "cargo test --offline --locked --manifest-path ../auto-ui/Cargo.toml -p age-ace-session --test m4_aace_checked_events --test m6_aace_age_session -- --test-threads=1 --nocapture && "
                "cargo test --offline --locked --manifest-path ../auto-ui/Cargo.toml -p auto-ui-tools --test m4_aace_component_event_arguments --test m6_aace_component_session -- --test-threads=1 --nocapture && "
                "cargo test --offline --locked --manifest-path ../auto-ui/Cargo.toml -p auto-ui-runtime --features age-renderqueue --test plan169_age_renderqueue -- --test-threads=1 && "
                "cargo test --offline --locked -p auto-ape --lib --tests"
            )),
            ("expected_evidence", (
                "Real Windows desktop windowing, IDE/LSP diagnostics/hover/goto-def, AGE session & component host pass "
                "under both default RACE and explicit --ace-impl=auto."
            )),
            ("status", STATION_C_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "C-11"),
            ("title", "Linux AMD64 (x86_64-unknown-linux-gnu) target prep manifest & 6-app bundle handoff to Station D"),
            ("milestone_refs", ["M8.5-C", "M8.5-D"]),
            ("required", True),
            ("owner", "auto-lang + auto-ui"),
            ("claim_cmd", (
                "rustup target list --installed && "
                "zig version"
            )),
            ("verify_cmd", (
                "python -B scripts/prepare_x64_station_d_bundle.py --work-dir \"$P/xw\" --seed-workspace \"$Seed/workspace\" --seed-manifest-sha256 $SeedPin --station-a-manifest \"$P/spark/bundle-manifest.json\" --windows-sdk $WinSdk --cli $Cli --emitter \"$D/emit-linux-amd64.exe\" --expected-commit $Sha --out $Bundle && "
                "python -B scripts/verify_elf_bundle.py --machine EM_X86_64 --expected-commit $Sha --expected-sha256 (Get-ContentDigest \"$Bundle/bundle-manifest.json\") $Bundle"
            )),
            ("expected_evidence", (
                "Same-revision x86_64-unknown-linux-gnu ELF64 app bundle (counter, notes, explorer, launcher, autoterm, settings) "
                "plus offline x64 SDK/aav emitted with 0 symlinks and EM_X86_64=62 verified for Station D. "
                "C-11.manifest_sha256 must equal linux_amd64_handoff_manifest_sha256 and the bundle manifest SHA-256."
            )),
            ("status", STATION_C_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "C-12"),
            ("title", "Zero unresolved diffs, zero silent RACE fallbacks & signed Windows x64 Station C receipt"),
            ("milestone_refs", ["M8.5-C"]),
            ("required", True),
            ("owner", "auto-lang + auto-ui"),
            ("claim_cmd", (
                "python -B scripts/m85_cd_windows_handoff.py --validate-handoff $Handoff"
            )),
            ("verify_cmd", (
                "python -B scripts/m85_cd_windows_handoff.py --validate-c-receipt $CReceipt --handoff $Handoff --bundle $Bundle"
            )),
            ("expected_evidence", (
                "Receipt passes m85.station-c-windows-receipt/1 gate with host_os=windows, host_arch=x86_64, "
                "unresolved_diff=0, silent_fallbacks=0, default_product_impl=RACE."
            )),
            ("status", STATION_C_PENDING_STATUS),
        ]),
    ]


def build_station_d_checklist(auto_lang_commit: str, auto_os_commit: str, auto_os_distro_commit: str) -> list[dict[str, Any]]:
    """Return the frozen 9-item Station D (VMware Aunix x64) mandatory checklist."""
    return [
        OrderedDict([
            ("id", "D-01"),
            ("title", "VMware Aunix x64 cold boot from clean snapshot & uname -m == x86_64 verification"),
            ("milestone_refs", ["M8.5-D"]),
            ("required", True),
            ("owner", "auto-os"),
            ("claim_cmd", (
                f"git -C auto-os checkout {auto_os_commit} && "
                f"git -C auto-os-distro checkout {auto_os_distro_commit}"
            )),
            ("verify_cmd", (
                "vmrun -T ws revertToSnapshot <aunix-x64.vmx> clean-base && "
                "vmrun -T ws start <aunix-x64.vmx> && "
                "uname -m && cat /proc/sys/kernel/random/boot_id"
            )),
            ("expected_evidence", (
                "Real VMware Workstation/Player Aunix x64 guest boots cold with uname -m == x86_64, "
                "distinct boot_id across cold/reopen/fresh runs, and no host dev tree mounted."
            )),
            ("status", STATION_D_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "D-02"),
            ("title", "AMD64 ELF64, dynamic loader, SysV ABI, real shared libs & ARM64 ELF fail-closed rejection"),
            ("milestone_refs", ["M5", "M6", "M8.5-D"]),
            ("required", True),
            ("owner", "auto-os"),
            ("claim_cmd", "readelf -h <x64-app-bundle>/apps/counter/counter.aa2r.elf"),
            ("verify_cmd", (
                "readelf -h -l -d <x64-app-bundle>/apps/*/*.elf && "
                "ldd <x64-app-bundle>/apps/counter/counter.aa2r.elf && "
                "!<arm64-app-bundle>/apps/counter/counter.aac.elf"
            )),
            ("expected_evidence", (
                "All x64 ELF binaries carry EM_X86_64 (62), resolve /lib64/ld-linux-x86-64.so.2 and real system libc/libgcc, "
                "and ARM64 EM_AARCH64 (183) binaries or mismatched libs are rejected fail-closed."
            )),
            ("status", STATION_D_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "D-03"),
            ("title", "M4-M6 Aunix x64 corpus replay, offline consumer isolation & SysV AMD64 FFI"),
            ("milestone_refs", ["M4", "M5", "M6", "M8.5-D"]),
            ("required", True),
            ("owner", "auto-lang + auto-os"),
            ("claim_cmd", f"git checkout {auto_lang_commit} (x64 bundle from Station C C-11)"),
            ("verify_cmd", (
                "env -i PATH=/usr/bin:/bin <x64-sdk>/bin/aav <x64-corpus>/*.abc && "
                "<x64-ffi-suite>/sysv_amd64_ffi_verify"
            )),
            ("expected_evidence", (
                "M4 corpus, M5 offline consumer (no Spark dev dir, dialect mismatch rejected), and M6 SysV AMD64 "
                "FFI/shared-lib/callbacks/POSIX async pass with LIVE_ALLOCS=0."
            )),
            ("status", STATION_D_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "D-04"),
            ("title", "Logged-in Wayland real interactive session (closing Parser-021 & Station B GUI gap)"),
            ("milestone_refs", ["M4", "M8.5-D", "Parser-021"]),
            ("required", True),
            ("owner", "auto-os + auto-ui"),
            ("claim_cmd", "echo $XDG_SESSION_TYPE $WAYLAND_DISPLAY"),
            ("verify_cmd", (
                "test \"$XDG_SESSION_TYPE\" = \"wayland\" && "
                "python3 scripts/verify_wayland_interactive_session.py --out /tmp/d04-wayland.json"
            )),
            ("expected_evidence", (
                "Real logged-in Wayland compositor session processes keyboard/pointer/resize/close events on real "
                "AACE-built windows with zero compositor crashes or protocol errors."
            )),
            ("status", STATION_D_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "D-05"),
            ("title", "COSMIC x64 desktop & all 6 first-wave apps (Counter, Notes, Explorer, Launcher, AutoTerm, Settings)"),
            ("milestone_refs", ["M8", "M8.5-D"]),
            ("required", True),
            ("owner", "auto-os + auto-ui"),
            ("claim_cmd", "ls <x64-app-bundle>/apps/{counter,notes,explorer,launcher,autoterm,settings}"),
            ("verify_cmd", (
                "for app in counter notes explorer launcher autoterm settings; do "
                "  env -i <x64-app-bundle>/apps/$app/$app.aac.elf; "
                "  env -i <x64-app-bundle>/apps/$app/$app.aa2r.elf; "
                "  env -i <x64-sdk>/bin/aav <x64-app-bundle>/apps/$app/$app.abc - 1000000; "
                "done"
            )),
            ("expected_evidence", (
                "All 6 first-wave apps run cleanly on COSMIC x64 desktop and match expected outputs "
                "(32, 47, 53, 61, 74, 88) with LIVE_ALLOCS=0 and real window launch/close."
            )),
            ("status", STATION_D_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "D-06"),
            ("title", "Aunix x64 system services disconnect, crash recovery & clean reconnect"),
            ("milestone_refs", ["M8.5-D"]),
            ("required", True),
            ("owner", "auto-os"),
            ("claim_cmd", "systemctl status aunix-session.target"),
            ("verify_cmd", (
                "python3 scripts/verify_aunix_service_reconnect.py --out /tmp/d06-service.json"
            )),
            ("expected_evidence", (
                "System service survives forced disconnect/SIGKILL, reconnects cleanly, recovers persisted state, "
                "and leaves 0 orphan processes or leaked handles."
            )),
            ("status", STATION_D_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "D-07"),
            ("title", "Aunix x64 atomic upgrade preserving user data, corrupt package rejection & rollback"),
            ("milestone_refs", ["M8", "M8.5-D"]),
            ("required", True),
            ("owner", "auto-os"),
            ("claim_cmd", "sha256sum /var/lib/aunix/user-data/notes-zh.txt"),
            ("verify_cmd", (
                "python3 scripts/verify_aunix_upgrade_rollback.py --v1 <x64-v1> --v2 <x64-v2> --out /tmp/d07-upgrade.json"
            )),
            ("expected_evidence", (
                "v1 -> v2 upgrade preserves UTF-8 user data SHA-256 across reboot; 1-byte tampered / wrong-arch "
                "upgrade rejected pre-activation; v2 -> v1 rollback restores v1 cleanly with user data intact."
            )),
            ("status", STATION_D_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "D-08"),
            ("title", "M7/M8 x64 no-dev-tree release package execution & fault recovery verification"),
            ("milestone_refs", ["M7", "M8", "M8.5-D"]),
            ("required", True),
            ("owner", "auto-os"),
            ("claim_cmd", "! command -v rustc && ! command -v cargo"),
            ("verify_cmd", (
                "python3 scripts/verify_x64_release_no_dev_tree.py --bundle <x64-app-bundle> --out /tmp/d08-release.json"
            )),
            ("expected_evidence", (
                "Aunix x64 guest has zero rustc/cargo/host dev tree; standalone release package runs, verifies "
                "all digests, and recovers cleanly from injected state/package faults."
            )),
            ("status", STATION_D_PENDING_STATUS),
        ]),
        OrderedDict([
            ("id", "D-09"),
            ("title", "Same-revision diff ledger against Stations A/B/C & signed VMware x64 Station D receipt"),
            ("milestone_refs", ["M8.5-D", "M8.5-E"]),
            ("required", True),
            ("owner", "auto-os"),
            ("claim_cmd", "python3 -c \"import platform; print(platform.system(), platform.machine())\""),
            ("verify_cmd", (
                "python3 scripts/m85_cd_windows_handoff.py --validate-d-receipt <P>/station-d-vmware-receipt.json "
                "--handoff <P>/windows-cd-handoff-manifest.json"
            )),
            ("expected_evidence", (
                "Receipt passes m85.station-d-vmware-receipt/1 gate with guest_os=linux, guest_arch=x86_64, "
                "hypervisor=vmware, same auto_lang_commit, unresolved_diff=0, silent_fallbacks=0."
            )),
            ("status", STATION_D_PENDING_STATUS),
        ]),
    ]


def collect_cross_repo_freeze(repo_root: Path) -> tuple[dict[str, Any], dict[str, Any]]:
    """Start from PLAN-1516 and bind the actual language, parser and distro inputs."""
    autostack = _autostack_root(repo_root)
    p1516_path = autostack / "plan-artifacts/plan-1516/m8-c2-final/m85-migration-freeze-manifest.json"
    if not p1516_path.is_file():
        raise FileNotFoundError(f"PLAN-1516 freeze manifest missing: {p1516_path}")
    p1516 = json.loads(p1516_path.read_text(encoding="utf-8"))
    base_repos = p1516.get("cross_repo_freeze") or {}

    auto_lang_head = _git_output(repo_root, ["rev-parse", "HEAD"])
    if not auto_lang_head or not HEX40_RE.match(auto_lang_head):
        raise RuntimeError(f"cannot determine git HEAD for {repo_root}")
    auto_lang_branch = _git_output(repo_root, ["rev-parse", "--abbrev-ref", "HEAD"]) or "HEAD"
    auto_lang_lock_sha, _ = sha256_file(repo_root / "Cargo.lock")

    repos_out: dict[str, Any] = OrderedDict()
    for name in REQUIRED_10_REPOS:
        entry = base_repos.get(name)
        if not isinstance(entry, dict):
            raise RuntimeError(f"PLAN-1516 cross_repo_freeze missing `{name}`")
        rec = OrderedDict([
            ("name", name),
            ("frozen_commit", entry["frozen_commit"]),
            ("frozen_ref", entry["frozen_ref"]),
            ("frozen_cargo_lock_sha256", entry.get("frozen_cargo_lock_sha256")),
            ("wip_checkout_excluded", bool(entry.get("wip_checkout_excluded", False))),
            ("tags", entry.get("tags", {})),
            ("role", entry.get("role", "")),
        ])
        if name == "auto-lang":
            rec["frozen_commit"] = auto_lang_head
            rec["frozen_ref"] = auto_lang_branch
            rec["frozen_cargo_lock_sha256"] = auto_lang_lock_sha
            rec["m8_baseline_commit"] = entry["frozen_commit"]
            v06_m8_tag = _git_output(repo_root, ["rev-parse", "--verify", "v0.6-M8^{commit}"])
            if v06_m8_tag:
                tags = OrderedDict(rec["tags"])
                tags["v0.6-M8"] = v06_m8_tag
                rec["tags"] = tags
        elif name == "auto-parser":
            ap_dir = repo_root.parent / "auto-parser"
            if not ap_dir.is_dir():
                ap_dir = autostack / "auto-parser"
            if (entry["frozen_commit"] != PARSER_M8
                    or entry.get("frozen_cargo_lock_sha256") != PARSER_LOCKS[PARSER_M8]):
                raise RuntimeError("unexpected PLAN-1516 Parser baseline")
            if (_git_output(ap_dir, ["rev-parse", "HEAD"]) != PARSER_WINDOWS
                    or _git_output(ap_dir, ["status", "--porcelain"]) != ""
                    or sha256_file(ap_dir / "Cargo.lock")[0] != PARSER_LOCKS[PARSER_WINDOWS]):
                raise RuntimeError("expected clean Windows-compatible Parser-022 checkout and lock")
            rec["m8_baseline_commit"] = PARSER_M8
            rec["frozen_commit"] = PARSER_WINDOWS
            rec["frozen_ref"] = _git_output(ap_dir, ["rev-parse", "--abbrev-ref", "HEAD"]) or "HEAD"
            rec["frozen_cargo_lock_sha256"] = PARSER_LOCKS[PARSER_WINDOWS]
            ap_m8 = _git_output(ap_dir, ["rev-parse", "--verify", "v0.6-M8^{commit}"])
            if ap_m8:
                tags = OrderedDict(rec["tags"])
                tags["v0.6-M8"] = ap_m8
                rec["tags"] = tags
        repos_out[name] = rec

    # Supplementary distro repo locked during Station B (PLAN-1523)
    distro_dir = autostack / "auto-os-distro"
    default_distro = "dba24061a43167282bab081dcd9df4dbc1520aab"
    p1523_path = autostack / "plan-artifacts/plan-1523/m85-b/station-b-kvm-receipt.json"
    distro_head = default_distro
    if p1523_path.is_file():
        p1523 = json.loads(p1523_path.read_text(encoding="utf-8"))
        for section in (p1523.get("cross_repo_locks"), p1523.get("supplementary_repos"), p1523):
            if isinstance(section, dict) and isinstance(section.get("auto_os_distro_commit"), str):
                distro_head = section["auto_os_distro_commit"]
                break
    if distro_dir.exists() and not _git_output(distro_dir, ["rev-parse", "--verify", f"{distro_head}^{{commit}}"]):
        raise RuntimeError(f"frozen auto-os-distro commit missing from {distro_dir}: {distro_head}")
    distro_branch = _git_output(distro_dir, ["rev-parse", "--abbrev-ref", "HEAD"]) or "main"
    distro_lock_path = distro_dir / "Cargo.lock"
    distro_lock_sha = sha256_file(distro_lock_path)[0] if distro_lock_path.is_file() else None
    supplementary = OrderedDict([
        ("auto-os-distro", OrderedDict([
            ("name", "auto-os-distro"),
            ("frozen_commit", distro_head),
            ("frozen_ref", distro_branch),
            ("frozen_cargo_lock_sha256", distro_lock_sha),
            ("role", "Read-only Aunix OS distro packaging repo (locked at Station B / PLAN-1523)"),
        ])),
    ])
    return repos_out, supplementary


def collect_spark_upstream_receipts(repo_root: Path) -> dict[str, Any]:
    """Verify and hash the complete Spark M8 -> M8.5-A -> M8.5-B receipt chain."""
    autostack = _autostack_root(repo_root)
    specs = OrderedDict([
        ("plan_1515_three_path_recovery", OrderedDict([
            ("plan_id", "PLAN-1515"),
            ("stage", "M8-C1"),
            ("schema", "m8.three-path-recovery/1"),
            ("path", autostack / "plan-artifacts/plan-1515/m8-c1/three-path-recovery.json"),
        ])),
        ("plan_1516_m8_freeze", OrderedDict([
            ("plan_id", "PLAN-1516"),
            ("stage", "M8-C2"),
            ("schema", "m8.m85-migration-freeze/1"),
            ("path", autostack / "plan-artifacts/plan-1516/m8-c2-final/m85-migration-freeze-manifest.json"),
        ])),
        ("plan_1510_offline_sdk", OrderedDict([
            ("plan_id", "PLAN-1510"),
            ("stage", "M8-A4"),
            ("schema", "m8.aace-sdk/1"),
            ("path", autostack / "plan-artifacts/plan-1510/sdk-v1/sdk-manifest.json"),
        ])),
        ("plan_1517_station_a1", OrderedDict([
            ("plan_id", "PLAN-1517"),
            ("stage", "M8.5-A1"),
            ("schema", "m85.a1-isolation-receipt/1"),
            ("path", autostack / "plan-artifacts/plan-1517/m85-a1/a1-isolation-receipt.json"),
        ])),
        ("plan_1518_station_a2", OrderedDict([
            ("plan_id", "PLAN-1518"),
            ("stage", "M8.5-A2"),
            ("schema", "m85.dual-track-parity/1"),
            ("path", autostack / "plan-artifacts/plan-1518/m85-a2/a2-matrix-parity.json"),
        ])),
        ("plan_1519_station_a3_freeze", OrderedDict([
            ("plan_id", "PLAN-1519"),
            ("stage", "M8.5-A3"),
            ("schema", "m85.station-a-freeze/1"),
            ("path", autostack / "plan-artifacts/plan-1519/m85-a3/station-a-freeze-manifest.json"),
        ])),
        ("plan_1519_arm64_app_bundle", OrderedDict([
            ("plan_id", "PLAN-1519"),
            ("stage", "M8.5-A3"),
            ("schema", "m85.arm64-app-bundle/1"),
            ("path", autostack / "plan-artifacts/plan-1519/m85-a3/arm64-app-bundle/bundle-manifest.json"),
        ])),
        ("plan_1523_station_b_kvm", OrderedDict([
            ("plan_id", "PLAN-1523"),
            ("stage", "M8.5-B"),
            ("schema", "m85.station-b-kvm-receipt/1"),
            ("path", autostack / "plan-artifacts/plan-1523/m85-b/station-b-kvm-receipt.json"),
        ])),
    ])

    receipts: dict[str, Any] = OrderedDict()
    for key, spec in specs.items():
        path: Path = spec["path"]
        if not path.is_file():
            raise FileNotFoundError(f"upstream receipt missing ({key}): {path}")
        file_sha, file_size = sha256_file(path)
        data = json.loads(path.read_text(encoding="utf-8"))
        if data.get("schema") != spec["schema"]:
            raise ValueError(f"{key}: expected schema {spec['schema']}, got {data.get('schema')!r}")

        # Run authoritative validator for key gates
        validator_ok = True
        if key == "plan_1515_three_path_recovery":
            viols = m8iso.validate_three_path_recovery(data)
            if viols:
                raise ValueError(f"PLAN-1515 recovery validation failed: {viols[:2]}")
        elif key == "plan_1517_station_a1":
            viols = gate.validate_isolation_receipt(data)
            if viols:
                raise ValueError(f"PLAN-1517 A1 receipt validation failed: {viols[:2]}")
        elif key == "plan_1518_station_a2":
            viols = gate.validate_dual_track_report(data)
            if viols:
                raise ValueError(f"PLAN-1518 A2 parity validation failed: {viols[:2]}")
        elif key == "plan_1519_station_a3_freeze":
            viols = a3.validate_station_a_freeze(data)
            if viols:
                raise ValueError(f"PLAN-1519 Station A freeze validation failed: {viols[:2]}")
        elif key == "plan_1523_station_b_kvm":
            viols = station_b.validate_station_b_receipt(data)
            if viols:
                raise ValueError(f"PLAN-1523 Station B KVM receipt validation failed: {viols[:2]}")

        entry: dict[str, Any] = OrderedDict([
            ("plan_id", spec["plan_id"]),
            ("stage", spec["stage"]),
            ("schema", spec["schema"]),
            ("path", str(path)),
            ("sha256", file_sha),
            ("size_bytes", file_size),
            ("validated", validator_ok),
        ])
        if key == "plan_1510_offline_sdk":
            entry["sdk_version"] = data.get("sdk_version")
            entry["sdk_digest"] = data.get("sdk_digest")
        if key == "plan_1519_arm64_app_bundle":
            entry["bundle_digest"] = data.get("bundle_digest")
            entry["files_count"] = data.get("files_count", 30)
            entry["apps_count"] = len(data.get("apps", {}))
        receipts[key] = entry
    return receipts


def check_handwritten_syntax_on_disk(repo_root: Path) -> dict[str, Any]:
    files_list: list[dict[str, Any]] = []
    missing: list[str] = []
    mismatches: list[str] = []
    for rel, expected_sha in gate.EXPECTED_HANDWRITTEN_SHA256.items():
        p = repo_root / rel
        if not p.is_file():
            missing.append(rel)
            files_list.append(OrderedDict([
                ("path", rel),
                ("present", False),
                ("unchanged", False),
                ("expected_sha256", expected_sha),
                ("actual_sha256", None),
                ("bytes", 0),
            ]))
            continue
        actual_sha, nbytes = sha256_file(p)
        ok = actual_sha == expected_sha
        if not ok:
            mismatches.append(rel)
        files_list.append(OrderedDict([
            ("path", rel),
            ("present", True),
            ("unchanged", ok),
            ("expected_sha256", expected_sha),
            ("actual_sha256", actual_sha),
            ("bytes", nbytes),
        ]))
    return OrderedDict([
        ("files_count", len(files_list)),
        ("all_present", len(missing) == 0),
        ("all_unchanged", len(missing) == 0 and len(mismatches) == 0),
        ("missing", missing),
        ("mismatches", mismatches),
        ("files", files_list),
    ])


def emit_handoff_manifest(out_dir: Path, repo_root: Path = REPO_ROOT) -> tuple[Path, dict[str, Any]]:
    """Generate `$P/m85-cd/windows-cd-handoff-manifest.json` (`m85.windows-cd-handoff/1`)."""
    out_dir.mkdir(parents=True, exist_ok=True)
    repos_10, supplementary = collect_cross_repo_freeze(repo_root)
    upstream = collect_spark_upstream_receipts(repo_root)
    hw = check_handwritten_syntax_on_disk(repo_root)
    if not hw["all_unchanged"]:
        raise RuntimeError(f"handwritten syntax files mutated on disk: {hw['missing']} {hw['mismatches']}")

    auto_lang_commit = repos_10["auto-lang"]["frozen_commit"]
    auto_parser_commit = repos_10["auto-parser"]["frozen_commit"]
    auto_os_commit = repos_10["auto-os"]["frozen_commit"]
    auto_os_distro_commit = supplementary["auto-os-distro"]["frozen_commit"]

    station_c_items = build_station_c_checklist(auto_lang_commit, auto_parser_commit)
    station_d_items = build_station_d_checklist(auto_lang_commit, auto_os_commit, auto_os_distro_commit)

    symlinks = count_symlinks(out_dir)

    manifest: dict[str, Any] = OrderedDict([
        ("schema", WINDOWS_CD_HANDOFF_SCHEMA),
        ("generated_at_utc", datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")),
        ("plan_id", PLAN_ID),
        ("spec_delta", SPEC_DELTA),
        ("emitter_host", OrderedDict([
            ("os", platform.system().lower()),
            ("arch", platform.machine().lower()),
            ("role", "spark-arm64-handoff-emitter-only"),
        ])),
        ("default_product_impl", DEFAULT_PRODUCT_IMPL),
        ("station_c_status", STATION_C_PENDING_STATUS),
        ("station_d_status", STATION_D_PENDING_STATUS),
        ("spark_self_sign_forbidden", True),
        ("master_cutover_gate", MASTER_CUTOVER_GATE),
        ("receipt_schemas", OrderedDict([
            ("handoff", WINDOWS_CD_HANDOFF_SCHEMA),
            ("station_c", STATION_C_RECEIPT_SCHEMA),
            ("station_d", STATION_D_RECEIPT_SCHEMA),
        ])),
        ("anti_spoofing_contract", OrderedDict([
            ("station_c_required_host_os", "windows"),
            ("station_c_required_host_arch", "x86_64"),
            ("station_d_required_guest_os", "linux"),
            ("station_d_required_guest_arch", "x86_64"),
            ("station_d_required_hypervisor", "vmware"),
            ("required_auto_lang_commit", auto_lang_commit),
            ("forbidden_self_sign_host", "linux/aarch64"),
            ("forbidden_self_sign_guest", "kvm/aarch64"),
        ])),
        ("cross_repo_freeze", repos_10),
        ("supplementary_repos", supplementary),
        ("spark_upstream_receipts", upstream),
        ("handwritten_syntax_on_disk", hw),
        ("station_c_checklist", OrderedDict([
            ("station", "M8.5-C"),
            ("target_host", "Windows x64 (x86_64-pc-windows-msvc)"),
            ("status", STATION_C_PENDING_STATUS),
            ("total_items", len(station_c_items)),
            ("items", station_c_items),
        ])),
        ("station_d_checklist", OrderedDict([
            ("station", "M8.5-D"),
            ("target_guest", "VMware Aunix x64 (x86_64-unknown-linux-gnu)"),
            ("status", STATION_D_PENDING_STATUS),
            ("total_items", len(station_d_items)),
            ("items", station_d_items),
        ])),
        ("hygiene", OrderedDict([
            ("symlinks_found", len(symlinks)),
            ("symlinks", symlinks),
        ])),
    ])

    viols = validate_handoff_manifest(manifest)
    if viols:
        raise RuntimeError(f"emitted handoff manifest failed self-validation: {viols}")

    out_path = out_dir / HANDOFF_FILENAME
    out_path.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return out_path, manifest


def validate_handoff_manifest(data: Any) -> list[dict[str, str]]:
    """Fail-closed validation of a `m85.windows-cd-handoff/1` manifest."""
    viols: list[dict[str, str]] = []
    if not isinstance(data, dict):
        return [_viol(ERR_BAD_SCHEMA, "$", "handoff manifest must be a JSON object")]

    if data.get("schema") != WINDOWS_CD_HANDOFF_SCHEMA:
        viols.append(_viol(
            ERR_BAD_SCHEMA,
            "$.schema",
            f"expected `{WINDOWS_CD_HANDOFF_SCHEMA}`, got {data.get('schema')!r}",
        ))

    if data.get("default_product_impl") != DEFAULT_PRODUCT_IMPL:
        viols.append(_viol(
            ERR_DEFAULT_IMPL_MUTATED,
            "$.default_product_impl",
            f"must remain `{DEFAULT_PRODUCT_IMPL}`, got {data.get('default_product_impl')!r}",
        ))
    if data.get("station_c_status") != STATION_C_PENDING_STATUS:
        viols.append(_viol(
            ERR_SELF_SIGN_FORBIDDEN,
            "$.station_c_status",
            f"Spark handoff MUST declare `{STATION_C_PENDING_STATUS}`, got {data.get('station_c_status')!r}",
        ))
    if data.get("station_d_status") != STATION_D_PENDING_STATUS:
        viols.append(_viol(
            ERR_SELF_SIGN_FORBIDDEN,
            "$.station_d_status",
            f"Spark handoff MUST declare `{STATION_D_PENDING_STATUS}`, got {data.get('station_d_status')!r}",
        ))
    if data.get("spark_self_sign_forbidden") is not True:
        viols.append(_viol(
            ERR_SELF_SIGN_FORBIDDEN,
            "$.spark_self_sign_forbidden",
            "spark_self_sign_forbidden must be true",
        ))
    if data.get("master_cutover_gate") != MASTER_CUTOVER_GATE:
        viols.append(_viol(
            ERR_HANDOFF_INVALID,
            "$.master_cutover_gate",
            f"expected `{MASTER_CUTOVER_GATE}`, got {data.get('master_cutover_gate')!r}",
        ))

    # 10-repo freeze check
    repos = data.get("cross_repo_freeze")
    if not isinstance(repos, dict):
        viols.append(_viol(ERR_HANDOFF_INVALID, "$.cross_repo_freeze", "missing cross_repo_freeze object"))
    else:
        for name in REQUIRED_10_REPOS:
            entry = repos.get(name)
            if not isinstance(entry, dict):
                viols.append(_viol(ERR_HANDOFF_INVALID, f"$.cross_repo_freeze.{name}", f"missing repo `{name}`"))
                continue
            commit = entry.get("frozen_commit")
            if not isinstance(commit, str) or not HEX40_RE.match(commit):
                viols.append(_viol(
                    ERR_COMMIT_MISMATCH,
                    f"$.cross_repo_freeze.{name}.frozen_commit",
                    f"invalid 40-hex commit: {commit!r}",
                ))
        if isinstance(repos.get("auto-parser"), dict):
            parser_repo = repos["auto-parser"]
            parser_commit = parser_repo.get("frozen_commit")
            if (not isinstance(parser_commit, str) or parser_commit not in PARSER_LOCKS
                    or parser_repo.get("frozen_cargo_lock_sha256") != PARSER_LOCKS[parser_commit]):
                viols.append(_viol(
                    ERR_COMMIT_MISMATCH,
                    "$.cross_repo_freeze.auto-parser.frozen_commit",
                    "expected a frozen Parser-022 commit and its exact Cargo.lock",
                ))
        if isinstance(repos.get("auto-os"), dict):
            if not str(repos["auto-os"].get("frozen_commit", "")).startswith("5c9024a85b"):
                viols.append(_viol(
                    ERR_COMMIT_MISMATCH,
                    "$.cross_repo_freeze.auto-os.frozen_commit",
                    "expected auto-os/main@5c9024a85b",
                ))

    supp = data.get("supplementary_repos")
    if not isinstance(supp, dict) or not isinstance(supp.get("auto-os-distro"), dict):
        viols.append(_viol(ERR_HANDOFF_INVALID, "$.supplementary_repos.auto-os-distro", "missing auto-os-distro lock"))
    else:
        dcommit = str(supp["auto-os-distro"].get("frozen_commit", ""))
        if not dcommit.startswith("dba24061a4") or not HEX40_RE.match(dcommit):
            viols.append(_viol(
                ERR_COMMIT_MISMATCH,
                "$.supplementary_repos.auto-os-distro.frozen_commit",
                f"expected auto-os-distro@dba24061a4, got {dcommit!r}",
            ))

    # Upstream Spark receipts
    upstream = data.get("spark_upstream_receipts")
    required_upstream = (
        "plan_1515_three_path_recovery",
        "plan_1516_m8_freeze",
        "plan_1510_offline_sdk",
        "plan_1517_station_a1",
        "plan_1518_station_a2",
        "plan_1519_station_a3_freeze",
        "plan_1519_arm64_app_bundle",
        "plan_1523_station_b_kvm",
    )
    if not isinstance(upstream, dict):
        viols.append(_viol(ERR_HANDOFF_INVALID, "$.spark_upstream_receipts", "missing spark_upstream_receipts"))
    else:
        for k in required_upstream:
            rec = upstream.get(k)
            if not isinstance(rec, dict):
                viols.append(_viol(ERR_HANDOFF_INVALID, f"$.spark_upstream_receipts.{k}", f"missing `{k}`"))
                continue
            sha = rec.get("sha256")
            if not isinstance(sha, str) or not HEX64_RE.match(sha):
                viols.append(_viol(ERR_HANDOFF_INVALID, f"$.spark_upstream_receipts.{k}.sha256", "invalid sha256"))
            if rec.get("validated") is not True:
                viols.append(_viol(ERR_HANDOFF_INVALID, f"$.spark_upstream_receipts.{k}.validated", "must be true"))

    # Handwritten syntax unchanged
    hw = data.get("handwritten_syntax_on_disk")
    if not isinstance(hw, dict) or hw.get("files_count") != 5 or hw.get("all_unchanged") is not True:
        viols.append(_viol(ERR_HANDOFF_INVALID, "$.handwritten_syntax_on_disk", "all 5 handwritten syntax files must remain unchanged"))

    # Station C 12-item checklist
    sc = data.get("station_c_checklist")
    if not isinstance(sc, dict):
        viols.append(_viol(ERR_INCOMPLETE_CHECKLIST, "$.station_c_checklist", "missing station_c_checklist"))
    else:
        items = sc.get("items")
        if not isinstance(items, list) or len(items) != len(STATION_C_CHECKLIST_IDS):
            viols.append(_viol(
                ERR_INCOMPLETE_CHECKLIST,
                "$.station_c_checklist.items",
                f"expected {len(STATION_C_CHECKLIST_IDS)} Station C items",
            ))
        else:
            ids = tuple(item.get("id") for item in items if isinstance(item, dict))
            if ids != STATION_C_CHECKLIST_IDS:
                viols.append(_viol(
                    ERR_INCOMPLETE_CHECKLIST,
                    "$.station_c_checklist.items",
                    f"expected IDs {STATION_C_CHECKLIST_IDS}, got {ids}",
                ))
            for item in items:
                if not isinstance(item, dict) or not item.get("verify_cmd") or not item.get("claim_cmd"):
                    viols.append(_viol(
                        ERR_INCOMPLETE_CHECKLIST,
                        f"$.station_c_checklist.items.{item.get('id') if isinstance(item, dict) else '?'}",
                        "checklist item missing claim_cmd or verify_cmd",
                    ))

    # Station D 9-item checklist
    sd = data.get("station_d_checklist")
    if not isinstance(sd, dict):
        viols.append(_viol(ERR_INCOMPLETE_CHECKLIST, "$.station_d_checklist", "missing station_d_checklist"))
    else:
        items = sd.get("items")
        if not isinstance(items, list) or len(items) != len(STATION_D_CHECKLIST_IDS):
            viols.append(_viol(
                ERR_INCOMPLETE_CHECKLIST,
                "$.station_d_checklist.items",
                f"expected {len(STATION_D_CHECKLIST_IDS)} Station D items",
            ))
        else:
            ids = tuple(item.get("id") for item in items if isinstance(item, dict))
            if ids != STATION_D_CHECKLIST_IDS:
                viols.append(_viol(
                    ERR_INCOMPLETE_CHECKLIST,
                    "$.station_d_checklist.items",
                    f"expected IDs {STATION_D_CHECKLIST_IDS}, got {ids}",
                ))
            for item in items:
                if not isinstance(item, dict) or not item.get("verify_cmd") or not item.get("claim_cmd"):
                    viols.append(_viol(
                        ERR_INCOMPLETE_CHECKLIST,
                        f"$.station_d_checklist.items.{item.get('id') if isinstance(item, dict) else '?'}",
                        "checklist item missing claim_cmd or verify_cmd",
                    ))

    hyg = data.get("hygiene")
    if not isinstance(hyg, dict) or hyg.get("symlinks_found") != 0:
        viols.append(_viol(ERR_SYMLINK_FOUND, "$.hygiene.symlinks_found", "must be 0"))

    return viols


def _validate_checklist_results(
    results: Any,
    expected_ids: tuple[str, ...],
    where_prefix: str,
) -> list[dict[str, str]]:
    viols: list[dict[str, str]] = []
    if not isinstance(results, dict):
        return [_viol(ERR_INCOMPLETE_CHECKLIST, where_prefix, "checklist_results must be an object mapping item IDs")]
    for cid in expected_ids:
        item = results.get(cid)
        if not isinstance(item, dict):
            viols.append(_viol(ERR_INCOMPLETE_CHECKLIST, f"{where_prefix}.{cid}", f"missing checklist item `{cid}`"))
            continue
        if item.get("status") != "PASSED":
            viols.append(_viol(
                ERR_INCOMPLETE_CHECKLIST,
                f"{where_prefix}.{cid}.status",
                f"item `{cid}` status must be `PASSED`, got {item.get('status')!r}",
            ))
        ev = item.get("evidence")
        if not isinstance(ev, str) or not ev.strip():
            viols.append(_viol(
                ERR_INCOMPLETE_CHECKLIST,
                f"{where_prefix}.{cid}.evidence",
                f"item `{cid}` requires non-empty verification evidence",
            ))
    return viols


def validate_station_c_receipt(
    data: Any,
    expected_auto_lang_commit: str | None = None,
) -> list[dict[str, str]]:
    """Strict anti-spoofing gate for `m85.station-c-windows-receipt/1`."""
    viols: list[dict[str, str]] = []
    if not isinstance(data, dict):
        return [_viol(ERR_BAD_SCHEMA, "$", "Station C receipt must be a JSON object")]

    if data.get("schema") != STATION_C_RECEIPT_SCHEMA:
        viols.append(_viol(
            ERR_BAD_SCHEMA,
            "$.schema",
            f"expected `{STATION_C_RECEIPT_SCHEMA}`, got {data.get('schema')!r}",
        ))

    host_os = str(data.get("host_os", "")).strip().lower()
    host_arch = str(data.get("host_arch", "")).strip().lower()
    if host_os != "windows" or host_arch != "x86_64":
        viols.append(_viol(
            ERR_WRONG_HOST_PLATFORM,
            "$.host_os/$.host_arch",
            (
                f"Station C MUST run on real Windows x86_64 host (host_os='windows', host_arch='x86_64'); "
                f"got host_os={host_os!r}, host_arch={host_arch!r} (Spark Linux/aarch64 self-signing is forbidden)"
            ),
        ))

    commit = data.get("auto_lang_commit")
    if not isinstance(commit, str) or not HEX40_RE.match(commit):
        viols.append(_viol(ERR_COMMIT_MISMATCH, "$.auto_lang_commit", f"invalid 40-hex commit: {commit!r}"))
    elif expected_auto_lang_commit and commit != expected_auto_lang_commit:
        viols.append(_viol(
            ERR_COMMIT_MISMATCH,
            "$.auto_lang_commit",
            f"commit mismatch: expected `{expected_auto_lang_commit}`, got `{commit}`",
        ))

    if data.get("default_product_impl") != DEFAULT_PRODUCT_IMPL:
        viols.append(_viol(
            ERR_DEFAULT_IMPL_MUTATED,
            "$.default_product_impl",
            f"Station C must preserve default_product_impl=`{DEFAULT_PRODUCT_IMPL}`, got {data.get('default_product_impl')!r}",
        ))

    unresolved = data.get("unresolved_diff")
    silent = data.get("silent_fallbacks")
    if not isinstance(unresolved, int) or isinstance(unresolved, bool) or unresolved != 0:
        viols.append(_viol(
            ERR_UNRESOLVED_DIFF,
            "$.unresolved_diff",
            f"unresolved_diff must be 0, got {unresolved!r}",
        ))
    if not isinstance(silent, int) or isinstance(silent, bool) or silent != 0:
        viols.append(_viol(
            ERR_UNRESOLVED_DIFF,
            "$.silent_fallbacks",
            f"silent_fallbacks must be 0, got {silent!r}",
        ))

    viols.extend(_validate_checklist_results(data.get("checklist_results"), STATION_C_CHECKLIST_IDS, "$.checklist_results"))
    if data.get("station") != "M8.5-C" or data.get("target_triple") != "x86_64-pc-windows-msvc":
        viols.append(_viol(ERR_WRONG_HOST_PLATFORM, "$.target_triple", "expected Station C and Windows x64 MSVC"))
    if data.get("session_restore_os_error_32_verified") is not True:
        viols.append(_viol(ERR_INCOMPLETE_CHECKLIST, "$.session_restore_os_error_32_verified",
                           "C-09 requires Windows session cleanup verification"))
    digest = data.get("linux_amd64_handoff_manifest_sha256")
    items = data.get("checklist_results")
    c11 = items.get("C-11") if isinstance(items, dict) else None
    if (not isinstance(digest, str) or not HEX64_RE.fullmatch(digest)
            or not isinstance(c11, dict) or c11.get("manifest_sha256") != digest):
        viols.append(_viol(ERR_BUNDLE_MISMATCH, "$.checklist_results.C-11.manifest_sha256",
                           "C-11 must pin the same AMD64 preparation manifest as the receipt"))

    if data.get("passed") is not True:
        viols.append(_viol(ERR_NOT_PASSED, "$.passed", "Station C receipt `passed` must be true"))

    return viols


def validate_station_d_receipt(
    data: Any,
    expected_auto_lang_commit: str | None = None,
) -> list[dict[str, str]]:
    """Strict anti-spoofing gate for `m85.station-d-vmware-receipt/1`."""
    viols: list[dict[str, str]] = []
    if not isinstance(data, dict):
        return [_viol(ERR_BAD_SCHEMA, "$", "Station D receipt must be a JSON object")]

    if data.get("schema") != STATION_D_RECEIPT_SCHEMA:
        viols.append(_viol(
            ERR_BAD_SCHEMA,
            "$.schema",
            f"expected `{STATION_D_RECEIPT_SCHEMA}`, got {data.get('schema')!r}",
        ))

    guest_os = str(data.get("guest_os", "")).strip().lower()
    guest_arch = str(data.get("guest_arch", "")).strip().lower()
    hypervisor = str(data.get("hypervisor", "")).strip().lower()
    if guest_os != "linux" or guest_arch != "x86_64" or hypervisor != "vmware":
        viols.append(_viol(
            ERR_WRONG_GUEST_PLATFORM,
            "$.guest_os/$.guest_arch/$.hypervisor",
            (
                f"Station D MUST run on VMware Aunix Linux x86_64 guest "
                f"(guest_os='linux', guest_arch='x86_64', hypervisor='vmware'); "
                f"got guest_os={guest_os!r}, guest_arch={guest_arch!r}, hypervisor={hypervisor!r} "
                f"(Spark ARM64 KVM self-signing is forbidden)"
            ),
        ))

    commit = data.get("auto_lang_commit")
    if not isinstance(commit, str) or not HEX40_RE.match(commit):
        viols.append(_viol(ERR_COMMIT_MISMATCH, "$.auto_lang_commit", f"invalid 40-hex commit: {commit!r}"))
    elif expected_auto_lang_commit and commit != expected_auto_lang_commit:
        viols.append(_viol(
            ERR_COMMIT_MISMATCH,
            "$.auto_lang_commit",
            f"commit mismatch: expected `{expected_auto_lang_commit}`, got `{commit}`",
        ))

    if data.get("default_product_impl") != DEFAULT_PRODUCT_IMPL:
        viols.append(_viol(
            ERR_DEFAULT_IMPL_MUTATED,
            "$.default_product_impl",
            f"Station D must preserve default_product_impl=`{DEFAULT_PRODUCT_IMPL}`, got {data.get('default_product_impl')!r}",
        ))

    unresolved = data.get("unresolved_diff")
    silent = data.get("silent_fallbacks")
    if not isinstance(unresolved, int) or isinstance(unresolved, bool) or unresolved != 0:
        viols.append(_viol(
            ERR_UNRESOLVED_DIFF,
            "$.unresolved_diff",
            f"unresolved_diff must be 0, got {unresolved!r}",
        ))
    if not isinstance(silent, int) or isinstance(silent, bool) or silent != 0:
        viols.append(_viol(
            ERR_UNRESOLVED_DIFF,
            "$.silent_fallbacks",
            f"silent_fallbacks must be 0, got {silent!r}",
        ))

    viols.extend(_validate_checklist_results(data.get("checklist_results"), STATION_D_CHECKLIST_IDS, "$.checklist_results"))

    if data.get("passed") is not True:
        viols.append(_viol(ERR_NOT_PASSED, "$.passed", "Station D receipt `passed` must be true"))

    return viols


def _expected_commit_from_handoff(handoff_path: Path | None) -> str | None:
    if handoff_path is None:
        return None
    data = json.loads(handoff_path.read_text(encoding="utf-8"))
    return (data.get("cross_repo_freeze") or {}).get("auto-lang", {}).get("frozen_commit")


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="PLAN-1524 (M8.5-CD): Windows x64 & VMware Aunix x64 handoff kit and anti-spoofing gate",
    )
    parser.add_argument("--emit", action="store_true", help="Emit windows-cd-handoff-manifest.json")
    parser.add_argument("--out", type=Path, help="Output directory for --emit")
    parser.add_argument("--validate-handoff", type=Path, metavar="FILE", help="Validate m85.windows-cd-handoff/1 JSON")
    parser.add_argument("--validate-c-receipt", type=Path, metavar="FILE", help="Validate m85.station-c-windows-receipt/1 JSON")
    parser.add_argument("--bundle", type=Path, help="Station C AMD64 output (default: x64-app-bundle beside receipt)")
    parser.add_argument("--validate-d-receipt", type=Path, metavar="FILE", help="Validate m85.station-d-vmware-receipt/1 JSON")
    parser.add_argument("--handoff", type=Path, metavar="FILE", help="Optional handoff manifest pinning expected auto_lang_commit")
    parser.add_argument("--expected-commit", type=str, default=None, help="Explicit expected 40-hex auto_lang_commit")
    args = parser.parse_args(argv)

    if args.emit:
        if args.out is None:
            print("ERROR: --emit requires --out <dir>", file=sys.stderr)
            return 2
        out_path, manifest = emit_handoff_manifest(args.out, REPO_ROOT)
        digest, nbytes = sha256_file(out_path)
        print(
            f"m85_cd_windows_handoff --emit: PASS ({out_path}, {nbytes} B, sha256={digest}, "
            f"repos=10+1, C={manifest['station_c_checklist']['total_items']}, "
            f"D={manifest['station_d_checklist']['total_items']}, "
            f"symlinks={manifest['hygiene']['symlinks_found']})"
        )
        return 0

    if args.validate_handoff is not None:
        data = json.loads(args.validate_handoff.read_text(encoding="utf-8"))
        viols = validate_handoff_manifest(data)
        if not viols:
            print(f"m85_cd_windows_handoff --validate-handoff: PASS ({args.validate_handoff}, 0 violations)")
            return 0
        print(f"m85_cd_windows_handoff --validate-handoff: FAIL ({len(viols)} violations)", file=sys.stderr)
        for v in viols:
            print(f"  - [{v['code']}] {v['where']}: {v['detail']}", file=sys.stderr)
        return 1

    if args.validate_c_receipt is not None:
        data = json.loads(args.validate_c_receipt.read_text(encoding="utf-8"))
        if args.handoff is None:
            viols = [_viol(ERR_COMMIT_MISMATCH, "$.auto_lang_commit", "Station C requires --handoff")]
        else:
            handoff = json.loads(args.handoff.read_text(encoding="utf-8"))
            viols = validate_handoff_manifest(handoff)
            if not viols:
                repos = handoff["cross_repo_freeze"]
                expected_commit = repos["auto-lang"]["frozen_commit"]
                if args.expected_commit is not None and args.expected_commit != expected_commit:
                    viols.append(_viol(ERR_COMMIT_MISMATCH, "$.auto_lang_commit", "conflicting handoff and commit pins"))
                if repos["auto-parser"]["frozen_commit"] != PARSER_WINDOWS:
                    viols.append(_viol(ERR_COMMIT_MISMATCH, "$.cross_repo_freeze.auto-parser",
                                       "the historical Parser lock cannot authorize Windows Station C"))
                viols.extend(validate_station_c_receipt(data, expected_auto_lang_commit=expected_commit))
        if not viols:
            import struct
            from verify_elf_bundle import audit
            try:
                audit(args.bundle or args.validate_c_receipt.parent / "x64-app-bundle",
                      data["auto_lang_commit"], data["linux_amd64_handoff_manifest_sha256"])
            except (OSError, KeyError, TypeError, ValueError, struct.error) as exc:
                viols.append(_viol(ERR_BUNDLE_MISMATCH, "$.checklist_results.C-11", str(exc)))
        if not viols:
            print(f"m85_cd_windows_handoff --validate-c-receipt: PASS ({args.validate_c_receipt}, 0 violations)")
            return 0
        print(f"m85_cd_windows_handoff --validate-c-receipt: FAIL ({len(viols)} violations)", file=sys.stderr)
        for v in viols:
            print(f"  - [{v['code']}] {v['where']}: {v['detail']}", file=sys.stderr)
        return 1

    if args.validate_d_receipt is not None:
        expected_commit = args.expected_commit or _expected_commit_from_handoff(args.handoff)
        data = json.loads(args.validate_d_receipt.read_text(encoding="utf-8"))
        viols = validate_station_d_receipt(data, expected_auto_lang_commit=expected_commit)
        if not viols:
            print(f"m85_cd_windows_handoff --validate-d-receipt: PASS ({args.validate_d_receipt}, 0 violations)")
            return 0
        print(f"m85_cd_windows_handoff --validate-d-receipt: FAIL ({len(viols)} violations)", file=sys.stderr)
        for v in viols:
            print(f"  - [{v['code']}] {v['where']}: {v['detail']}", file=sys.stderr)
        return 1

    parser.print_help()
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
