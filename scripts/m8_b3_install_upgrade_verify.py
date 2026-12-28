#!/usr/bin/env python3
"""PLAN-1513 (M8 B3): Relocated no-source-tree installation, atomic cross-version
upgrade preserving user data, 3-class corrupt upgrade fail-closed controls,
explicit rollback, default RACE preservation, and read-only CS-34..37 + auto-os
host packaging reconciliation on Spark Linux ARM64 or Windows AMD64.

Usage:
  P="$HOME/autostack/plan-artifacts/plan-1513"
  mkdir -p "$P/tmp" "$P/m8-b3"
  export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

  python3 -B scripts/m8_b3_install_upgrade_verify.py --run --out "$P/m8-b3"
  python3 -B scripts/m8_b3_install_upgrade_verify.py --validate-report "$P/m8-b3/b3-install-upgrade-report.json"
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
import shutil
import subprocess
import sys
import tempfile
from time import monotonic
from typing import Any

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m8_isolation_audit as m8_audit  # noqa: E402
import m8_sdk_package as sdk_pkg  # noqa: E402

REPORT_SCHEMA = "m8.b3-install-upgrade/1"
RELEASE_MANIFEST_SCHEMA = "m8.b3-installed-release/1"
POINTER_SCHEMA = "m8.b3-current-pointer/1"
WINDOWS = os.name == "nt"
TARGET_TRIPLE = sdk_pkg.WINDOWS_TARGET if WINDOWS else sdk_pkg.TARGET_TRIPLE
RUNTIMES = sdk_pkg.WINDOWS_RUNTIMES if WINDOWS else sdk_pkg.SPARK_RUNTIMES
NOTES_KIND = "pe-x86_64" if WINDOWS else "static-elf64"
NOTES_BIN = "bin/notes-core.exe" if WINDOWS else "bin/notes-core.elf"
NOTES_PATH = "apps/notes-core/" + NOTES_BIN
AAV_PATH = "sdk/bin/aav.exe" if WINDOWS else "sdk/bin/aav"
DEFAULT_PRODUCT_IMPL = "RACE"

DEFAULT_SDK_PATH = Path.home() / "autostack/plan-artifacts/plan-1510/sdk-v1"
REQUIRED_CORRUPT_SCENARIOS = (
    "tampered_binary",
    "wrong_target_x86_64",
    "missing_runtime_archive",
)
REQUIRED_PRODUCT_HOOK_IDS = ("CS-34", "CS-35", "CS-36", "CS-37", "CS-43")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
HEX40_RE = re.compile(r"^[0-9a-f]{40}$")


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


def write_json(path: Path, data: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def atomic_write_json(path: Path, data: Any) -> str:
    """Atomically replace a JSON file via same-directory temp file + fsync + os.replace.

    NEVER creates symlinks. Returns the SHA-256 of the committed bytes.
    """
    if sdk_pkg.is_link(path):
        raise ValueError(f"refusing to write through symlink: {path}")
    path.parent.mkdir(parents=True, exist_ok=True)
    payload = (json.dumps(data, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    fd, tmp_name = tempfile.mkstemp(prefix=f".{path.name}.", suffix=".tmp", dir=str(path.parent))
    tmp_path = Path(tmp_name)
    try:
        with os.fdopen(fd, "wb") as fh:
            fh.write(payload)
            fh.flush()
            os.fsync(fh.fileno())
        os.chmod(tmp_path, 0o644)
        os.replace(tmp_path, path)
    except Exception:
        if tmp_path.exists() or sdk_pkg.is_link(tmp_path):
            tmp_path.unlink(missing_ok=True)
        raise
    return sha256_bytes(payload)


def count_symlinks(root: Path) -> list[str]:
    """Return sorted relative POSIX paths of any symlinks under `root` (including `root`)."""
    found: list[str] = []
    if sdk_pkg.is_link(root):
        found.append(".")
        return found
    if not root.exists():
        return found
    for base, dirs, files in os.walk(root, followlinks=False):
        bp = Path(base)
        for name in sorted(dirs) + sorted(files):
            p = bp / name
            if sdk_pkg.is_link(p):
                found.append(p.relative_to(root).as_posix())
                if name in dirs:
                    dirs.remove(name)
    return sorted(found)


def snapshot_user_data(user_data_dir: Path) -> dict[str, Any]:
    """Compute exact per-file and aggregate SHA-256 snapshot of `user-data/`."""
    if not user_data_dir.is_dir() or sdk_pkg.is_link(user_data_dir):
        raise FileNotFoundError(f"user-data directory missing or symlink: {user_data_dir}")
    files_map: dict[str, dict[str, Any]] = OrderedDict()
    pairs: list[tuple[str, str]] = []
    for base, dirs, files in os.walk(user_data_dir, followlinks=False):
        dirs[:] = sorted(dirs)
        bp = Path(base)
        for dname in dirs:
            if sdk_pkg.is_link(bp / dname):
                raise ValueError(f"symlink forbidden in user-data: {(bp / dname)}")
        for fname in sorted(files):
            fpath = bp / fname
            if sdk_pkg.is_link(fpath):
                raise ValueError(f"symlink forbidden in user-data: {fpath}")
            rel = fpath.relative_to(user_data_dir).as_posix()
            digest, size = sha256_file(fpath)
            files_map[rel] = OrderedDict([
                ("sha256", digest),
                ("size_bytes", size),
            ])
            pairs.append((rel, digest))
    agg = m8_audit.aggregate_files_sha256(pairs)
    return OrderedDict([
        ("files_count", len(files_map)),
        ("aggregate_sha256", agg),
        ("files", files_map),
    ])


def _copy_tree_no_symlinks(src: Path, dst: Path) -> None:
    if sdk_pkg.is_link(src) or not src.is_dir():
        raise ValueError(f"source directory missing or symlink: {src}")
    if dst.exists() or sdk_pkg.is_link(dst):
        raise ValueError(f"refusing to overwrite an installed release or link: {dst}")
    for base, dirs, files in os.walk(src, followlinks=False):
        bp = Path(base)
        rel_base = bp.relative_to(src)
        out_base = dst / rel_base
        out_base.mkdir(parents=True, exist_ok=True)
        for dname in sorted(dirs):
            dp = bp / dname
            if sdk_pkg.is_link(dp):
                raise ValueError(f"refusing to copy symlink dir: {dp}")
        for fname in sorted(files):
            fp = bp / fname
            if sdk_pkg.is_link(fp):
                raise ValueError(f"refusing to copy symlink file: {fp}")
            target = out_base / fname
            shutil.copy2(fp, target, follow_symlinks=False)


def _find_cli_binary(explicit: Path | None) -> Path:
    if explicit is not None:
        if not explicit.is_file() or sdk_pkg.is_link(explicit):
            raise FileNotFoundError(f"m8-aace-cli binary missing or symlink at {explicit}")
        return explicit.resolve()

    candidates: list[Path] = [
        REPO_ROOT / "target/debug/examples/m8-aace-cli",
        REPO_ROOT / "target/release/examples/m8-aace-cli",
    ]
    common_dir = m8_audit.git_output(REPO_ROOT, ["rev-parse", "--git-common-dir"])
    if common_dir:
        cpath = Path(common_dir)
        if not cpath.is_absolute():
            cpath = (REPO_ROOT / cpath).resolve()
        else:
            cpath = cpath.resolve()
        main_checkout = cpath.parent
        candidates.extend([
            main_checkout / "target/debug/examples/m8-aace-cli",
            main_checkout / "target/release/examples/m8-aace-cli",
        ])

    for cand in candidates:
        if WINDOWS:
            cand = cand.with_suffix(".exe")
        if cand.is_file() and not sdk_pkg.is_link(cand):
            return cand.resolve()

    raise FileNotFoundError(
        "PREPARATION_REQUIRED: m8-aace-cli binary missing (refusing implicit build).\n"
        "Run: `cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli`"
    )


def _isolated_minimal_env(extra: dict[str, str] | None = None) -> dict[str, str]:
    """Minimal isolated environment with ZERO repo source paths and offline cargo."""
    env = sdk_pkg._find_minimal_env(extra)
    for leak in ("AUTO_ACE_IMPL", "AUTO_PLAN_ARTIFACTS", "AUTOSTACK_ROOT", "CARGO_MANIFEST_DIR", "PWD"):
        env.pop(leak, None)
    if extra:
        env.update(extra)
    return env


def _run_cli(
    cli_bin: Path,
    args: list[str],
    cwd: Path,
    extra_env: dict[str, str] | None = None,
) -> tuple[int, dict[str, Any], str]:
    env = _isolated_minimal_env(extra_env)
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


# ---------------------------------------------------------------------------
# Release validation, atomic activation, and explicit rollback state machine
# ---------------------------------------------------------------------------


def validate_release_dir(release_dir: Path) -> dict[str, Any]:
    """Fail-closed pre-activation gate for an installed release directory.

    NEVER executes any binary inside `release_dir` while validating.
    Checks:
      1. Zero symlinks anywhere under `release_dir`.
      2. Strict `m8.aace-sdk/1` validation of `<release>/sdk` (hashes, native executable and archive formats).
      3. Strict `release-manifest.json` (`m8.b3-installed-release/1`) & app payload integrity.
      4. `cache-key.json` RACE/AACE isolation validation.
    """
    errors: list[dict[str, str]] = []

    def add_err(code: str, detail: str) -> None:
        errors.append(OrderedDict([("code", code), ("detail", detail)]))

    if not release_dir.exists() or sdk_pkg.is_link(release_dir) or not release_dir.is_dir():
        add_err("aace.release/missing-root", f"release directory missing or symlink: {release_dir}")
        return OrderedDict([("valid", False), ("errors", errors)])

    symlinks = count_symlinks(release_dir)
    for sym in symlinks:
        add_err("aace.sdk/symlink-forbidden", f"symlink inside release: {sym}")

    if errors:
        return {"valid": False, "errors": errors}
    # 1. Validate embedded SDK
    sdk_dir = release_dir / "sdk"
    sdk_val = sdk_pkg.validate_sdk_dir(sdk_dir, TARGET_TRIPLE)
    if not sdk_val.get("valid"):
        for err in sdk_val.get("errors", []):
            add_err(err["code"], f"sdk: {err['detail']}")

    # 2. Validate release-manifest.json
    rm_path = release_dir / "release-manifest.json"
    manifest: dict[str, Any] = {}
    if not rm_path.is_file() or sdk_pkg.is_link(rm_path):
        add_err("aace.release/missing-manifest", "missing release-manifest.json")
    else:
        try:
            manifest = json.loads(rm_path.read_text(encoding="utf-8"))
        except (OSError, ValueError) as exc:
            add_err("aace.release/bad-manifest", f"invalid release-manifest.json: {exc}")
            manifest = {}

    if not isinstance(manifest, dict) or not manifest:
        add_err("aace.release/bad-manifest", "release-manifest.json must be a nonempty object")
        manifest = {}
    else:
        if not isinstance(manifest.get("release_id"), str) or not manifest["release_id"]:
            add_err("aace.release/bad-manifest", "missing release_id")
        if sdk_val.get("valid") and manifest.get("sdk_version") != sdk_val.get("sdk_version"):
            add_err("aace.release/version-mismatch", "declared SDK version differs from installed SDK")
        if manifest.get("schema") != RELEASE_MANIFEST_SCHEMA:
            add_err("aace.release/bad-schema", f"expected `{RELEASE_MANIFEST_SCHEMA}`, got {manifest.get('schema')!r}")
        if manifest.get("target_triple") != TARGET_TRIPLE:
            add_err("aace.sdk/wrong-target", f"expected `{TARGET_TRIPLE}`, got {manifest.get('target_triple')!r}")
        if manifest.get("default_product_impl") != DEFAULT_PRODUCT_IMPL:
            add_err("aace.sdk/policy-violation", f"default_product_impl must be `{DEFAULT_PRODUCT_IMPL}`")
        if sdk_val.get("valid") and manifest.get("sdk_digest") != sdk_val.get("sdk_digest"):
            add_err(
                "aace.release/sdk-digest-mismatch",
                f"release sdk_digest {manifest.get('sdk_digest')} != validated sdk {sdk_val.get('sdk_digest')}",
            )

        apps = manifest.get("apps")
        if not isinstance(apps, dict) or set(apps) != {"notes-core", "settings-core"}:
            add_err("aace.release/missing-apps", "release-manifest.json must declare packaged apps")
        else:
            for app_id, app_entry in apps.items():
                if not isinstance(app_entry, dict):
                    add_err("aace.release/bad-app", f"app `{app_id}` must be an object")
                    continue
                rel = app_entry.get("rel_path")
                perr = sdk_pkg.validate_relative_clean_path(rel, f"apps.{app_id}.rel_path")
                if perr:
                    code, detail = perr.split(": ", 1)
                    add_err(code, detail)
                    continue
                payload = release_dir / rel
                if sdk_pkg.is_link(payload):
                    add_err("aace.sdk/symlink-forbidden", f"app `{app_id}` payload is a symlink: {rel}")
                    continue
                if not payload.is_file():
                    add_err("aace.release/missing-app-payload", f"missing app `{app_id}` payload: {rel}")
                    continue
                actual_sha, actual_size = sha256_file(payload)
                if actual_sha != app_entry.get("sha256") or actual_size != app_entry.get("size_bytes"):
                    add_err(
                        "aace.release/app-digest-mismatch",
                        f"app `{app_id}` payload digest/size mismatch at `{rel}`",
                    )
                    continue
                kind = app_entry.get("kind")
                expected = (NOTES_KIND, NOTES_PATH) if app_id == "notes-core" else (
                    "checked-abc-aav", "apps/settings-core/payload/s.abc"
                )
                if (kind, rel) != expected:
                    add_err("aace.release/unknown-app-kind", f"unexpected payload for {app_id}: {kind} {rel}")
                elif kind == "pe-x86_64":
                    pe = sdk_pkg.inspect_pe_x64(payload.read_bytes())
                    if not pe["valid"]:
                        add_err(pe["code"], f"app {app_id}: invalid AMD64 PE")
                elif kind == "static-elf64":
                    elf_info = sdk_pkg.inspect_elf64_bytes(payload.read_bytes())
                    if not elf_info.get("elf64_le"):
                        add_err("aace.sdk/invalid-elf", f"app `{app_id}`: {elf_info.get('error')}")
                    elif elf_info.get("e_machine") != sdk_pkg.ELF_MACHINE_AARCH64:
                        add_err("aace.sdk/wrong-target", f"app `{app_id}` targets {elf_info.get('machine_name')}")
                    elif not elf_info.get("static_elf"):
                        add_err("aace.sdk/non-static-elf", f"app `{app_id}` must be static ELF64")
                elif kind == "checked-abc-aav":
                    if actual_size <= 0:
                        add_err("aace.release/empty-abc", f"app `{app_id}` ABC payload is empty")
                else:
                    add_err("aace.release/unknown-app-kind", f"app `{app_id}` unknown kind `{kind}`")

    # 3. Validate cache-key.json
    ck_path = release_dir / "cache-key.json"
    if not ck_path.is_file() or sdk_pkg.is_link(ck_path):
        add_err("aace.cache/missing-key", "missing release cache-key.json")
    else:
        try:
            ck_obj = json.loads(ck_path.read_text(encoding="utf-8"))
        except (OSError, ValueError) as exc:
            add_err("aace.cache/invalid-key", f"invalid cache-key.json: {exc}")
        else:
            for viol in m8_audit.validate_cache_isolation(ck_obj, "release/cache-key.json"):
                add_err(viol["code"], viol["detail"])
            if sdk_val.get("valid") and isinstance(ck_obj, dict):
                try:
                    sdk_key = json.loads((sdk_dir / "cache-key.json").read_bytes())
                except (OSError, ValueError):
                    sdk_key = None
                if ck_obj != sdk_key or ck_obj.get("cache_namespace") != manifest.get("cache_namespace"):
                    add_err("aace.cache/invalid-key", "release cache namespace differs from installed SDK")

    return OrderedDict([
        ("valid", len(errors) == 0),
        ("release_id", manifest.get("release_id")),
        ("sdk_version", sdk_val.get("sdk_version")),
        ("sdk_digest", sdk_val.get("sdk_digest")),
        ("symlinks_found", len(symlinks)),
        ("errors", errors),
    ])


def read_current_pointer(install_root: Path) -> dict[str, Any] | None:
    p = install_root / "current.json"
    if not p.exists():
        return None
    if sdk_pkg.is_link(p):
        raise ValueError(f"current.json must never be a symlink: {p}")
    return json.loads(p.read_text(encoding="utf-8"))


def attempt_activate_release(
    install_root: Path,
    candidate_dir: Path,
    release_id: str,
    transition: str,
) -> dict[str, Any]:
    """Pre-validate `candidate_dir` and atomically switch `current.json` ONLY if valid.

    On any validation or isolation failure, `current.json` is NEVER modified (fail-closed).
    """
    if (not re.fullmatch(r"[A-Za-z0-9_-]+(?:[.][A-Za-z0-9_-]+)*", release_id)
            or any(sdk_pkg.is_link(path) for path in
                   (install_root, install_root / "releases", install_root / "releases" / release_id))):
        raise ValueError("invalid release id or linked install destination")
    prev_ptr = read_current_pointer(install_root)
    prev_ptr_path = install_root / "current.json"
    prev_ptr_sha = sha256_file(prev_ptr_path)[0] if prev_ptr_path.is_file() else None

    val = validate_release_dir(candidate_dir)
    if val["valid"] and val["release_id"] != release_id:
        val["valid"] = False
        val["errors"].append({"code": "aace.release/identity-mismatch", "detail": "wrong candidate release_id"})
    if val["valid"] and WINDOWS:
        try:
            sdk_pkg.audit_windows_closure(candidate_dir)
        except (OSError, ValueError) as exc:
            val["valid"] = False
            val["errors"].append({"code": "aace.release/closure", "detail": str(exc)})
    if not val["valid"]:
        after_sha = sha256_file(prev_ptr_path)[0] if prev_ptr_path.is_file() else None
        return OrderedDict([
            ("activated", False),
            ("rejected_before_activation", True),
            ("release_id", release_id),
            ("transition", transition),
            ("rejection_codes", [e["code"] for e in val["errors"]]),
            ("errors", val["errors"]),
            ("pointer_unchanged", prev_ptr_sha == after_sha),
            ("active_release_after", prev_ptr.get("active_release") if prev_ptr else None),
        ])

    audit = m8_audit.audit_clean_closure(candidate_dir)
    if not audit["passed"]:
        after_sha = sha256_file(prev_ptr_path)[0] if prev_ptr_path.is_file() else None
        return OrderedDict([
            ("activated", False),
            ("rejected_before_activation", True),
            ("release_id", release_id),
            ("transition", transition),
            ("rejection_codes", [v["code"] for v in audit["violations"]]),
            ("errors", audit["violations"]),
            ("pointer_unchanged", prev_ptr_sha == after_sha),
            ("active_release_after", prev_ptr.get("active_release") if prev_ptr else None),
        ])

    # Ensure candidate resides under `<install_root>/releases/<release_id>`
    target_rel_dir = install_root / "releases" / release_id
    if candidate_dir.resolve() != target_rel_dir.resolve():
        _copy_tree_no_symlinks(candidate_dir, target_rel_dir)
        staged = validate_release_dir(target_rel_dir)
        if (not staged["valid"] or staged["release_id"] != release_id
                or staged["sdk_digest"] != val["sdk_digest"]
                or sha256_file(target_rel_dir / "release-manifest.json") != sha256_file(candidate_dir / "release-manifest.json")):
            raise RuntimeError("copied release differs from validated candidate")
        if WINDOWS:
            sdk_pkg.audit_windows_closure(target_rel_dir)

    generation = int(prev_ptr.get("generation", 0)) + 1 if prev_ptr else 1
    new_ptr = OrderedDict([
        ("schema", POINTER_SCHEMA),
        ("updated_at_utc", utc_now_iso()),
        ("generation", generation),
        ("transition", transition),
        ("active_release", release_id),
        ("active_release_rel_path", f"releases/{release_id}"),
        ("previous_release", prev_ptr.get("active_release") if prev_ptr else None),
        ("sdk_version", val["sdk_version"]),
        ("sdk_digest", val["sdk_digest"]),
        ("default_product_impl", DEFAULT_PRODUCT_IMPL),
        ("symlinks_allowed", False),
    ])
    ptr_sha = atomic_write_json(prev_ptr_path, new_ptr)

    return OrderedDict([
        ("activated", True),
        ("rejected_before_activation", False),
        ("release_id", release_id),
        ("transition", transition),
        ("generation", generation),
        ("pointer_sha256", ptr_sha),
        ("active_release_after", release_id),
        ("sdk_version", val["sdk_version"]),
        ("sdk_digest", val["sdk_digest"]),
        ("isolation_audit", OrderedDict([
            ("passed", audit["passed"]),
            ("files_scanned", audit["stats"]["files_scanned"]),
            ("symlinks_found", audit["stats"]["symlinks_found"]),
            ("violations_count", audit["violations_count"]),
        ])),
    ])


def rollback_release(install_root: Path, target_release_id: str) -> dict[str, Any]:
    """Atomically roll back `current.json` to an already-installed release after re-validating it."""
    target_dir = install_root / "releases" / target_release_id
    return attempt_activate_release(install_root, target_dir, target_release_id, transition="rollback")


# ---------------------------------------------------------------------------
# Candidate app source templates & packaging helpers (v1 / v2)
# ---------------------------------------------------------------------------


def _write_app_sources(staging_dir: Path, release_tag: str) -> tuple[Path, Path, int, int]:
    """Create 2 real multi-module Auto candidate apps (`notes-core` and `settings-core`)."""
    if release_tag == "v1":
        notes_base, notes_mult, notes_bias = 10, 4, 1      # 41
        settings_base, settings_mult, settings_bias = 25, 4, 1  # 101
    elif release_tag == "v2":
        notes_base, notes_mult, notes_bias = 12, 4, 4      # 52
        settings_base, settings_mult, settings_bias = 50, 4, 2  # 202
    else:
        raise ValueError(f"unsupported release_tag: {release_tag}")

    notes_dir = staging_dir / f"src-notes-core-{release_tag}"
    notes_dir.mkdir(parents=True, exist_ok=True)
    (notes_dir / "main.at").write_text(
        "use app.note_calc.note_score\n"
        "fn main() int {\n"
        f"    let base = {notes_base}\n"
        f"    return note_score(base, {notes_mult}) + {notes_bias}\n"
        "}\n",
        encoding="utf-8",
    )
    (notes_dir / "note_calc.at").write_text(
        "pub fn note_score(a int, b int) int {\n"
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

    settings_dir = staging_dir / f"src-settings-core-{release_tag}"
    settings_dir.mkdir(parents=True, exist_ok=True)
    (settings_dir / "main.at").write_text(
        "use app.prefs_calc.compute_dpi\n"
        "fn main() int {\n"
        f"    let unit = {settings_base}\n"
        f"    return compute_dpi(unit, {settings_mult}) + {settings_bias}\n"
        "}\n",
        encoding="utf-8",
    )
    (settings_dir / "prefs_calc.at").write_text(
        "pub fn compute_dpi(unit int, scale int) int {\n"
        "    var total = 0\n"
        "    var i = 0\n"
        "    for (i < scale) {\n"
        "        total = total + unit\n"
        "        i = i + 1\n"
        "    }\n"
        "    return total\n"
        "}\n",
        encoding="utf-8",
    )

    return (
        notes_dir,
        settings_dir,
        notes_base * notes_mult + notes_bias,
        settings_base * settings_mult + settings_bias,
    )


def _compile_checked_abc_via_sdk_aac(sdk_dir: Path, project_dir: Path, abc_out: Path, work_dir: Path) -> str:
    """Compile a multi-module Auto project to checked `s.abc` directly with SDK pure-Auto `aac`."""
    aac_bin = sdk_dir / "bin/aac1053-compile.exe"
    report_out = work_dir / "aac-compile-report.txt"
    inventory = "\n".join(["main", *[p.stem for p in sorted(project_dir.glob("*.at")) if p.name != "main.at"]])
    env = {
        "A2X_RT_BUDGET": "2199023255552",
        "AAC1047_STEPS": "200000000",
        "AAC1047_PROJECT": project_dir.as_posix(),
        "AAC1047_PACKAGE": "app",
        "AAC1047_SYS_TARGET": "Windows" if WINDOWS else "Linux",
        "AAC1047_INVENTORY": inventory,
        "AAC1047_OUTPUT": report_out.as_posix(),
        "AAC1047_TYPED": "1",
        "AAC1047_HIR": "mir",
        "AAC1055_ABC": abc_out.as_posix(),
    }
    if WINDOWS:
        env["SystemRoot"] = os.environ["SystemRoot"]
    proc = subprocess.run(
        [str(aac_bin)],
        cwd=str(project_dir),
        env=env,
        capture_output=True,
        text=True, encoding="utf-8",
    )
    if proc.returncode != 0:
        raise RuntimeError(f"SDK aac failed (rc={proc.returncode}): stderr={proc.stderr}")
    report_text = report_out.read_text(encoding="utf-8", errors="replace")
    if report_text.lstrip().startswith("ERROR "):
        raise RuntimeError(f"SDK aac emitted diagnostics: {report_text}")
    if not abc_out.is_file():
        raise RuntimeError(f"SDK aac did not produce {abc_out}")
    return sha256_file(abc_out)[0]


def _run_installed_release_apps(release_dir: Path, run_cwd: Path) -> dict[str, Any]:
    """Execute both installed apps purely from `release_dir` in a minimal isolated env (0 RACE)."""
    env = _isolated_minimal_env()

    # 1. notes-core native executable
    notes_bin = release_dir / NOTES_PATH
    validation = validate_release_dir(release_dir)
    if not validation["valid"]:
        raise ValueError(f"installed release no longer valid: {validation['errors']}")
    if WINDOWS:
        pe = sdk_pkg.inspect_pe_x64(notes_bin.read_bytes())
        machine = [("pe_machine", pe["machine_name"])]
    else:
        elf = sdk_pkg.inspect_elf64_bytes(notes_bin.read_bytes())
        machine = [("elf_machine", elf["machine_name"]), ("static_elf", elf["static_elf"])]
    notes_proc = subprocess.run([str(notes_bin)], cwd=str(run_cwd), env=env, capture_output=True, text=True)

    # 2. settings-core checked s.abc executed by installed SDK pure-Auto `bin/aav`
    aav_bin = release_dir / AAV_PATH
    settings_abc = release_dir / "apps/settings-core/payload/s.abc"
    aav_proc = subprocess.run(
        [str(aav_bin), settings_abc.as_posix(), "-", "20000000"],
        cwd=str(run_cwd),
        env=env if WINDOWS else {},
        capture_output=True,
        text=True, encoding="utf-8",
    )
    kv: dict[str, str] = {}
    for line in aav_proc.stdout.splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            kv[k.strip()] = v.strip()
    mn_leaks: dict[str, str] = {}
    for key in ("live", "bytes", "invalid", "arena_live", "arena_invalid"):
        prefix = f"MN-COLL {key}="
        for line in aav_proc.stderr.splitlines():
            if line.startswith(prefix):
                val = line[len(prefix):].strip()
                if val != "0":
                    mn_leaks[key] = val
    if aav_proc.returncode != 0 or kv.get("STATUS") != "OK" or kv.get("LIVE_ALLOCS") != "0" or mn_leaks:
        raise RuntimeError(
            f"installed settings-core via SDK aav failed: rc={aav_proc.returncode} kv={kv} leaks={mn_leaks} stderr={aav_proc.stderr}"
        )

    return OrderedDict([
        ("notes_core", OrderedDict([
            ("kind", NOTES_KIND),
            ("rel_path", NOTES_PATH),
            ("exit_code", notes_proc.returncode),
            *machine,
            ("race_invocations", 0),
        ])),
        ("settings_core", OrderedDict([
            ("kind", "checked-abc-aav"),
            ("rel_path", "apps/settings-core/payload/s.abc"),
            ("aav_status", kv.get("STATUS")),
            ("aav_result", kv.get("RESULT")),
            ("aav_steps", int(kv.get("STEPS", "0"))),
            ("aav_live_allocs", int(kv["LIVE_ALLOCS"])),
            ("mn_coll_leaks", len(mn_leaks)),
            ("race_invocations", 0),
        ])),
    ])


def _assemble_release(
    release_dir: Path,
    release_id: str,
    sdk_src: Path,
    sdk_version: str,
    cli_bin: Path,
    aace_cache_root: Path,
    race_cache_sentinel: Path,
    staging_work: Path,
) -> dict[str, Any]:
    """Package one self-contained, symlink-free release (`sdk/` + `apps/{notes-core,settings-core}`)."""
    release_dir.mkdir(parents=True, exist_ok=False)

    # 1. Copy clean SDK and set target `sdk_version` + recompute `sdk_digest` & `cache-key.json`
    sdk_dst = release_dir / "sdk"
    _copy_tree_no_symlinks(sdk_src, sdk_dst)
    manifest = json.loads((sdk_dst / sdk_pkg.SDK_MANIFEST_FILENAME).read_text(encoding="utf-8"))
    manifest["sdk_version"] = sdk_version
    manifest["sdk_digest"] = sdk_pkg.compute_sdk_digest(manifest)
    write_json(sdk_dst / sdk_pkg.SDK_MANIFEST_FILENAME, manifest)

    sdk_digest = manifest["sdk_digest"]
    frontend_digest = manifest["frontend_digest"]
    rel_cache_ns = f"cache/aace/{TARGET_TRIPLE}/{release_id}-{sdk_digest[:12]}"
    race_cache_ns = f"cache/race/{TARGET_TRIPLE}/race-default"
    cache_key_doc = OrderedDict([
        ("ace_impl", "auto"),
        ("frontend_identity", f"{sdk_pkg.FRONTEND_MODE}@{frontend_digest[:12]}"),
        ("target_triple", TARGET_TRIPLE),
        ("shared_with_race", False),
        ("cache_namespace", rel_cache_ns),
        ("race_cache_namespace", race_cache_ns),
        ("cache_key", f"aace:{TARGET_TRIPLE}:{release_id}:{sdk_digest[:16]}"),
        ("race_cache_key", f"race:{TARGET_TRIPLE}:race-default"),
    ])
    write_json(sdk_dst / "cache-key.json", cache_key_doc)
    write_json(release_dir / "cache-key.json", cache_key_doc)

    # 2. Build both real multi-module apps in disjoint release cache namespace via `m8-aace-cli`
    notes_src, settings_src, notes_expected, settings_expected = _write_app_sources(staging_work, release_id)
    rel_cache_dir = aace_cache_root / f"{release_id}-{sdk_digest[:12]}"
    rel_cache_dir.mkdir(parents=True, exist_ok=True)

    common_auto = [
        "--ace-impl=auto",
        "--sdk-root", str(sdk_dst),
        "--cache-dir", str(rel_cache_dir),
        "--race-cache-dir", str(race_cache_sentinel),
    ]

    # 2a. notes-core native executable
    notes_bin = release_dir / NOTES_PATH
    notes_bin.parent.mkdir(parents=True, exist_ok=True)
    rc, build_rec, stderr = _run_cli(
        cli_bin,
        [*common_auto, "build", "--project", str(notes_src), "--out", str(notes_bin), "--verify-run"],
        staging_work,
    )
    if (
        rc != 0
        or not build_rec.get("ok")
        or build_rec.get("race_invocations") != 0
        or build_rec.get("project_rs_invocations") != 0
        or not build_rec.get("pe_x86_64" if WINDOWS else "elf_static_aarch64")
        or build_rec.get("verify_run_exit_code") != notes_expected
    ):
        raise RuntimeError(f"build notes-core ({release_id}) failed: rc={rc} rec={build_rec} stderr={stderr}")
    notes_sha, notes_size = sha256_file(notes_bin)
    notes_bin.chmod(0o755)
    write_json(
        release_dir / "apps/notes-core/app-manifest.json",
        OrderedDict([
            ("app_id", "notes-core"),
            ("release_id", release_id),
            ("kind", NOTES_KIND),
            ("rel_path", NOTES_BIN),
            ("sha256", notes_sha),
            ("size_bytes", notes_size),
            *([("pe_machine", "IMAGE_FILE_MACHINE_AMD64")] if WINDOWS else [
                ("elf_machine", "EM_AARCH64"), ("static_elf", True)
            ]),
            ("expected_exit_code", notes_expected),
        ]),
    )

    # 2b. settings-core checked ABC verified via `m8-aace-cli run` + packaged as `payload/s.abc`
    rc, run_rec, stderr = _run_cli(
        cli_bin,
        [*common_auto, "run", "--project", str(settings_src)],
        staging_work,
    )
    expected_aav_result = f"i32:{settings_expected}"
    if (
        rc != 0
        or not run_rec.get("ok")
        or run_rec.get("race_invocations") != 0
        or run_rec.get("project_rs_invocations") != 0
        or run_rec.get("aav_result") != expected_aav_result
        or run_rec.get("aav_live_allocs") != 0
    ):
        raise RuntimeError(f"run settings-core ({release_id}) failed: rc={rc} rec={run_rec} stderr={stderr}")

    settings_abc = release_dir / "apps/settings-core/payload/s.abc"
    settings_abc.parent.mkdir(parents=True, exist_ok=True)
    abc_work = staging_work / f"abc-{release_id}"
    abc_work.mkdir(parents=True, exist_ok=True)
    abc_sha = _compile_checked_abc_via_sdk_aac(sdk_dst, settings_src, settings_abc, abc_work)
    if abc_sha != run_rec.get("abc_sha256"):
        raise RuntimeError(f"settings-core ({release_id}) s.abc SHA mismatch: {abc_sha} != {run_rec.get('abc_sha256')}")
    settings_abc.chmod(0o644)
    abc_size = settings_abc.stat().st_size
    write_json(
        release_dir / "apps/settings-core/app-manifest.json",
        OrderedDict([
            ("app_id", "settings-core"),
            ("release_id", release_id),
            ("kind", "checked-abc-aav"),
            ("rel_path", "payload/s.abc"),
            ("sha256", abc_sha),
            ("size_bytes", abc_size),
            ("expected_aav_result", expected_aav_result),
        ]),
    )

    # 3. Release manifest (strictly relative paths, zero repo source paths)
    rel_manifest = OrderedDict([
        ("schema", RELEASE_MANIFEST_SCHEMA),
        ("release_id", release_id),
        ("sdk_version", sdk_version),
        ("sdk_digest", sdk_digest),
        ("target_triple", TARGET_TRIPLE),
        ("default_product_impl", DEFAULT_PRODUCT_IMPL),
        ("cache_namespace", rel_cache_ns),
        ("apps", OrderedDict([
            ("notes-core", OrderedDict([
                ("kind", NOTES_KIND),
                ("rel_path", NOTES_PATH),
                ("sha256", notes_sha),
                ("size_bytes", notes_size),
                ("expected_exit_code", notes_expected),
            ])),
            ("settings-core", OrderedDict([
                ("kind", "checked-abc-aav"),
                ("rel_path", "apps/settings-core/payload/s.abc"),
                ("sha256", abc_sha),
                ("size_bytes", abc_size),
                ("expected_aav_result", expected_aav_result),
            ])),
        ])),
    ])
    write_json(release_dir / "release-manifest.json", rel_manifest)

    return OrderedDict([
        ("release_id", release_id),
        ("sdk_version", sdk_version),
        ("sdk_digest", sdk_digest),
        ("cache_dir", str(rel_cache_dir)),
        ("cache_namespace", rel_cache_ns),
        ("cli_build_cache_key", build_rec.get("cache_key")),
        ("cli_run_cache_key", run_rec.get("cache_key")),
        ("notes_core_build", OrderedDict([
            ("pe_sha256" if WINDOWS else "elf_sha256", notes_sha),
            ("pe_bytes" if WINDOWS else "elf_bytes", notes_size),
            ("verify_run_exit_code", build_rec.get("verify_run_exit_code")),
            ("race_invocations", build_rec.get("race_invocations")),
            ("project_rs_invocations", build_rec.get("project_rs_invocations")),
        ])),
        ("settings_core_package", OrderedDict([
            ("abc_sha256", abc_sha),
            ("abc_bytes", abc_size),
            ("aav_result", run_rec.get("aav_result")),
            ("aav_live_allocs", run_rec.get("aav_live_allocs")),
            ("race_invocations", run_rec.get("race_invocations")),
            ("project_rs_invocations", run_rec.get("project_rs_invocations")),
        ])),
    ])


# ---------------------------------------------------------------------------
# Stage 5: Read-only CS-34..37 + CS-43 & auto-os Host Packaging Audit
# ---------------------------------------------------------------------------


def _git_grep_lines(repo_dir: Path, ref: str, pattern: str, paths: list[str] | None = None) -> list[dict[str, Any]]:
    """Read-only `git grep -n -E` against a committed ref (never touches working tree)."""
    if not repo_dir.is_dir() or not (repo_dir / ".git").exists():
        return []
    cmd = ["git", "-C", str(repo_dir), "grep", "-n", "-E", pattern, ref]
    if paths:
        cmd.extend(["--", *paths])
    proc = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if proc.returncode not in (0, 1):
        return []
    hits: list[dict[str, Any]] = []
    prefix = f"{ref}:"
    for line in proc.stdout.splitlines():
        if line.startswith(prefix):
            line = line[len(prefix):]
        parts = line.split(":", 2)
        if len(parts) == 3 and parts[1].isdigit():
            hits.append(OrderedDict([
                ("file", parts[0]),
                ("line", int(parts[1])),
                ("snippet", parts[2].strip()),
            ]))
    return hits


def _scan_local_pattern(repo_dir: Path, rel_paths: list[str], pattern: re.Pattern[str]) -> list[dict[str, Any]]:
    hits: list[dict[str, Any]] = []
    for rel in rel_paths:
        target = repo_dir / rel
        if target.is_file():
            files_iter = [target]
        elif target.is_dir():
            files_iter = []
            for base, dirs, files in os.walk(target):
                dirs[:] = sorted(d for d in dirs if d not in m8_audit.SKIP_DIRS)
                for fname in sorted(files):
                    if fname.endswith((".rs", ".toml")):
                        files_iter.append(Path(base) / fname)
        else:
            continue
        for fpath in files_iter:
            text = fpath.read_text(encoding="utf-8", errors="replace")
            for idx, line in enumerate(text.splitlines(), start=1):
                if pattern.search(line):
                    hits.append(OrderedDict([
                        ("file", fpath.relative_to(repo_dir).as_posix()),
                        ("line", idx),
                        ("snippet", line.strip()),
                    ]))
    return hits


def audit_product_hooks_and_auto_os(repo_root: Path = REPO_ROOT) -> dict[str, Any]:
    """Read-only reconciliation of SVC-13 CS-34..37 & CS-43 + auto-os packaging contracts."""
    repo_root = repo_root.resolve()
    autostack = m8_audit.find_autostack_root(repo_root)

    auto_ui_dir = (autostack / "auto-ui") if autostack else Path("/nonexistent")
    auto_man_dir = (autostack / "auto-man") if autostack else Path("/nonexistent")
    auto_os_dir = (autostack / "auto-os") if autostack else Path("/nonexistent")

    lang_commit = m8_audit.git_output(repo_root, ["rev-parse", "HEAD"])
    ui_master_commit = m8_audit.git_output(auto_ui_dir, ["rev-parse", "--verify", "master^{commit}"])
    ui_pinned_commit = m8_audit.git_output(auto_ui_dir, ["rev-parse", "--verify", "7628a783^{commit}"])
    man_commit = m8_audit.git_output(auto_man_dir, ["rev-parse", "--verify", "599270eb^{commit}"])
    os_main_commit = m8_audit.git_output(auto_os_dir, ["rev-parse", "--verify", "main^{commit}"])
    os_m35_commit = m8_audit.git_output(auto_os_dir, ["rev-parse", "--verify", "v0.6-M3.5^{commit}"])

    # CS-34: auto-ace-session::install_ace_session_host + live callers in ace-session-host / av-repl
    cs34_def = _scan_local_pattern(
        repo_root, ["crates/auto-ace-session/src/lib.rs"], re.compile(r"pub fn install_ace_session_host\(")
    )
    cs34_callers = _scan_local_pattern(
        repo_root,
        ["crates/ace-session-host/src/lib.rs", "crates/ace-session-host/src/bin/av-repl.rs"],
        re.compile(r"install_ace_session_host\(|install_session_host\("),
    )

    # CS-35: auto-playground::ace_runtime::install_session_host
    cs35_hits = _scan_local_pattern(
        repo_root, ["crates/auto-playground/src/ace_runtime.rs"], re.compile(r"install_session_host\(")
    )

    # CS-36: auto-host-runtime inventory::collect!(UiCompatInstaller) + auto-ui submitter (master & 7628a783)
    cs36_lang = _scan_local_pattern(
        repo_root,
        ["crates/auto-host-runtime/src/lib.rs", "crates/auto-host-runtime/src/runtime_globals.rs"],
        re.compile(r"inventory::collect!\(UiCompatInstaller\)|pub struct UiCompatInstaller"),
    )
    cs36_ui_master = _git_grep_lines(auto_ui_dir, "master", r"inventory::submit!.*UiCompatInstaller", ["crates"])
    cs36_ui_7628 = _git_grep_lines(auto_ui_dir, "7628a783", r"inventory::submit!.*UiCompatInstaller", ["crates"])

    # CS-37: auto-host-runtime load_backend_cdylib + auto-ui caller (master & 7628a783)
    cs37_lang = _scan_local_pattern(
        repo_root,
        ["crates/auto-host-runtime/src/host_runtime/backend_abi.rs"],
        re.compile(r"pub fn load_backend_cdylib"),
    )
    cs37_ui_master = _git_grep_lines(auto_ui_dir, "master", r"load_backend_cdylib\(", ["crates"])
    cs37_ui_7628 = _git_grep_lines(auto_ui_dir, "7628a783", r"load_backend_cdylib\(", ["crates"])

    # CS-43: AceImplChoice across auto-lang, auto-ui, auto-man, auto-os
    cs43_lang = _scan_local_pattern(
        repo_root,
        [
            "crates/auto-host-runtime/src/ace_impl.rs",
            "crates/auto-lang-ace-host/examples/m8-aace-cli.rs",
            "crates/auto-lang-ace-host/examples/m5-ace-impl.rs",
        ],
        re.compile(r"pub enum AceImplChoice|parse_ace_impl_with_env"),
    )
    cs43_ui_master = _git_grep_lines(auto_ui_dir, "master", r"AceImplChoice", ["crates"])
    cs43_man = _git_grep_lines(auto_man_dir, "599270eb", r"AceImplChoice|AUTO_ACE_IMPL|--ace-impl", ["crates"])
    man_neutral_deps = _git_grep_lines(auto_man_dir, "599270eb", r"auto-host-runtime|auto-lang-ace-host", ["crates"])
    cs43_os = _git_grep_lines(auto_os_dir, "main", r"AceImplChoice|AUTO_ACE_IMPL|--ace-impl", ["host", "scripts"])

    # Read-only auto-os host packaging inspection (strictly via git show/ls-tree on `main`)
    os_packaging_files = [
        "apps.manifest",
        "apps.pins.json",
        "scripts/m35_release_candidate.py",
        "scripts/prepare_m35_release.py",
        "scripts/prepare_arm64_guest.py",
        "host/desktop/Cargo.toml",
    ]
    os_packaging_entries: list[dict[str, Any]] = []
    for rel in os_packaging_files:
        blob = m8_audit.git_show_bytes(auto_os_dir, f"main:{rel}")
        os_packaging_entries.append(OrderedDict([
            ("path", rel),
            ("present_on_main", blob is not None),
            ("bytes", len(blob) if blob is not None else 0),
            ("sha256", sha256_bytes(blob) if blob is not None else None),
        ]))

    os_desktop_cargo = (m8_audit.git_show_bytes(auto_os_dir, "main:host/desktop/Cargo.toml") or b"").decode(
        "utf-8", errors="replace"
    )
    os_m35_script = (m8_audit.git_show_bytes(auto_os_dir, "main:scripts/m35_release_candidate.py") or b"").decode(
        "utf-8", errors="replace"
    )
    os_guest_script = (m8_audit.git_show_bytes(auto_os_dir, "main:scripts/prepare_arm64_guest.py") or b"").decode(
        "utf-8", errors="replace"
    )

    hooks = OrderedDict([
        ("CS-34", OrderedDict([
            ("hook_id", "CS-34"),
            ("service_id", "SVC-13"),
            ("symbol", "crates/auto-ace-session/src/lib.rs::pub fn install_ace_session_host("),
            ("status_in_m8", "retained_race_product_hook"),
            ("removed_in_m8", False),
            ("verified_live_call_sites", OrderedDict([
                ("auto_lang_definition", cs34_def),
                ("auto_lang_callers", cs34_callers),
            ])),
            ("m8_retention_rationale",
             "RACE session host registration entry backing `ace-session-host` and `av-repl`; "
             "must remain intact throughout M8 while default product stays RACE."),
            ("m85_e_cutover_disposition",
             "Route through `AceImplChoice` in M8.5 dual-track CLI/REPL and retire RACE-only global singleton at M8.5-E."),
        ])),
        ("CS-35", OrderedDict([
            ("hook_id", "CS-35"),
            ("service_id", "SVC-13"),
            ("symbol", "crates/auto-playground/src/ace_runtime.rs::install_session_host("),
            ("status_in_m8", "retained_race_product_hook"),
            ("removed_in_m8", False),
            ("verified_live_call_sites", OrderedDict([
                ("auto_lang_callers", cs35_hits),
            ])),
            ("m8_retention_rationale",
             "RACE playground session host installer; retained untouched in M8 to prevent any default product regression."),
            ("m85_e_cutover_disposition",
             "Adopt dual-track `AceImplChoice` in M8.5 and switch playground default to AACE at M8.5-E."),
        ])),
        ("CS-36", OrderedDict([
            ("hook_id", "CS-36"),
            ("service_id", "SVC-13"),
            ("symbol", "crates/auto-host-runtime/src/lib.rs::inventory::collect!(UiCompatInstaller)"),
            ("status_in_m8", "retained_pending_m85_reconciliation"),
            ("removed_in_m8", False),
            ("verified_live_call_sites", OrderedDict([
                ("auto_lang_collector", cs36_lang),
                ("auto_ui_master_submitters", cs36_ui_master),
                ("auto_ui_7628a783_submitters", cs36_ui_7628),
            ])),
            ("m8_retention_rationale",
             "Verified active cross-repo UI SDK compatibility hook submitted by `auto-ui` "
             "`crates/auto-ui-runtime/src/lib.rs:205` on both `master` and `7628a783`; MUST NOT be deleted in M8."),
            ("m85_e_cutover_disposition",
             "Coordinate with `auto-ui` in M8.5 to decouple `plan900_ui_compat_install` from RACE or retain as neutral UI host hook before M8.5-E deletion."),
        ])),
        ("CS-37", OrderedDict([
            ("hook_id", "CS-37"),
            ("service_id", "SVC-13"),
            ("symbol", "crates/auto-host-runtime/src/host_runtime/backend_abi.rs::pub fn load_backend_cdylib"),
            ("status_in_m8", "retained_pending_m85_reconciliation"),
            ("removed_in_m8", False),
            ("verified_live_call_sites", OrderedDict([
                ("auto_lang_definition", cs37_lang),
                ("auto_ui_master_callers", cs37_ui_master),
                ("auto_ui_7628a783_callers", cs37_ui_7628),
            ])),
            ("m8_retention_rationale",
             "Verified active cross-repo external backend cdylib loader invoked by `auto-ui` "
             "`crates/auto-ui-tools/src/run_vm.rs:1398` on both `master` and `7628a783`; MUST NOT be deleted in M8."),
            ("m85_e_cutover_disposition",
             "Reconcile with AutoABI (`SVC-12`) and AACE static/native backend loading in M8.5 before M8.5-E RACE retirement."),
        ])),
        ("CS-43", OrderedDict([
            ("hook_id", "CS-43"),
            ("service_id", "SVC-13"),
            ("symbol", "crates/auto-host-runtime/src/ace_impl.rs::AceImplChoice"),
            ("status_in_m8", "active_neutral_selector"),
            ("removed_in_m8", False),
            ("verified_live_call_sites", OrderedDict([
                ("auto_lang_selector_and_clis", cs43_lang),
                ("auto_ui_master_consumers", cs43_ui_master),
                ("auto_man_599270eb_refs", cs43_man),
                ("auto_os_main_refs", cs43_os),
            ])),
            ("m8_retention_rationale",
             "Neutral single-point implementation selector (`Default::default() == AceImplChoice::Rust` = RACE); "
             "consumed by `m8-aace-cli` and `auto-ui` M6 sessions while `auto-man@599270eb` stays untouched on default RACE."),
            ("m85_e_cutover_disposition",
             "Wire `--ace-impl` into `auto-man` product CLI in M8.5 and flip default from `Rust` (RACE) to `Auto` (AACE) at M8.5-E after cross-platform sign-off."),
        ])),
    ])

    return OrderedDict([
        ("readonly_enforced", True),
        ("sibling_repos_modified", 0),
        ("repos_audited", OrderedDict([
            ("auto-lang", OrderedDict([("ref", "HEAD"), ("commit", lang_commit)])),
            ("auto-ui", OrderedDict([
                ("refs_read_via_git_only", ["master", "7628a783"]),
                ("master_commit", ui_master_commit),
                ("pinned_7628a783_commit", ui_pinned_commit),
                ("wip_working_tree_touched", False),
            ])),
            ("auto-man", OrderedDict([
                ("ref", "599270eb"),
                ("commit", man_commit),
                ("ace_impl_wired_in_m8", len(cs43_man) > 0),
                ("neutral_host_runtime_refs_count", len(man_neutral_deps)),
            ])),
            ("auto-os", OrderedDict([
                ("refs_read_via_git_only", ["main", "v0.6-M3.5"]),
                ("main_commit", os_main_commit),
                ("v06_m35_commit", os_m35_commit),
                ("wip_working_tree_touched", False),
            ])),
        ])),
        ("hooks", hooks),
        ("auto_os_host_packaging_contract", OrderedDict([
            ("files_checked_on_main", os_packaging_entries),
            ("desktop_uses_neutral_auto_host_runtime", "auto-host-runtime" in os_desktop_cargo),
            ("desktop_ace_min_feature_optional", 'ace-min = ["dep:auto-lang-ace-host"' in os_desktop_cargo),
            ("h2_schema", "auto.os-h2/1" if "auto.os-h2/1" in os_m35_script else None),
            ("arm64_guest_bundle_schema",
             "auto-os/arm64-guest-bundle-manifest/1" if "auto-os/arm64-guest-bundle-manifest/1" in os_guest_script else None),
            ("zero_symlink_no_exec_before_verify",
             ("is_symlink()" in os_m35_script) and ("Never execute a candidate while checking its files" in os_m35_script)),
            ("m85_handoff_alignment",
             "M8 B3 `install-root/{releases/<ver>/{sdk,apps},current.json,user-data}` directly provides the "
             "symlink-free, pre-validated payload template for M8.5-B (`auto-os/arm64-guest-bundle-manifest/1` "
             "Aunix ARM64 KVM) and M8.5-D (VMware Aunix x64) without mutating `auto-os` or `auto-man` in M8."),
        ])),
    ])


# ---------------------------------------------------------------------------
# End-to-end native B3 orchestrator (`--run`)
# ---------------------------------------------------------------------------


def run_b3_verification(
    out_dir: Path,
    sdk_src: Path = DEFAULT_SDK_PATH,
    cli_override: Path | None = None,
    repo_root: Path = REPO_ROOT,
) -> dict[str, Any]:
    """Execute all five stages with a native SDK."""
    if sdk_pkg.native_target() != TARGET_TRIPLE:
        raise RuntimeError("unsupported native installation target")
    t0 = monotonic()
    cli_bin = _find_cli_binary(cli_override)
    if sdk_pkg.is_link(sdk_src):
        raise ValueError(f"linked SDK source: {sdk_src}")
    sdk_src = sdk_src.resolve()
    if not sdk_src.is_dir():
        raise FileNotFoundError(
            f"PREPARATION_REQUIRED: clean M8 SDK missing at `{sdk_src}`.\n"
            "Run PLAN-1510: `python3 -B scripts/m8_sdk_package.py --build-sdk --out \"$HOME/autostack/plan-artifacts/plan-1510/sdk-v1\"`"
        )
    src_val = sdk_pkg.validate_sdk_dir(sdk_src, TARGET_TRIPLE)
    if WINDOWS and src_val["valid"]:
        sdk_pkg.audit_windows_closure(sdk_src)
    if not src_val["valid"]:
        raise RuntimeError(f"input SDK `{sdk_src}` failed validation: {src_val['errors']}")

    out_dir = sdk_pkg.clean_output(out_dir)
    install_root = out_dir / "install-root"
    staging_work = out_dir / "build-staging"
    for d in (install_root, staging_work):
        d.mkdir(parents=True)

    aace_cache_root = install_root / "cache/aace" / TARGET_TRIPLE
    aace_cache_root.mkdir(parents=True, exist_ok=True)
    race_cache_sentinel = install_root / "race-cache-sentinel"
    race_cache_sentinel.mkdir(parents=True, exist_ok=True)
    user_data_dir = install_root / "user-data"
    (user_data_dir / "notes").mkdir(parents=True, exist_ok=True)
    (user_data_dir / "settings").mkdir(parents=True, exist_ok=True)

    # -----------------------------------------------------------------------
    # Stage 1: Relocated No-Source-Tree Installation (`v1`)
    # -----------------------------------------------------------------------
    v1_dir = install_root / "releases/v1"
    v1_build_info = _assemble_release(
        release_dir=v1_dir,
        release_id="v1",
        sdk_src=sdk_src,
        sdk_version="0.6.0-m8.1",
        cli_bin=cli_bin,
        aace_cache_root=aace_cache_root,
        race_cache_sentinel=race_cache_sentinel,
        staging_work=staging_work,
    )
    if WINDOWS:
        v1_build_info["windows_closure"] = sdk_pkg.audit_windows_closure(v1_dir)
    v1_act = attempt_activate_release(install_root, v1_dir, "v1", transition="cold_install")
    if not v1_act["activated"]:
        raise RuntimeError(f"Stage 1 v1 activation failed: {v1_act}")

    v1_run = _run_installed_release_apps(v1_dir, install_root)
    if v1_run["notes_core"]["exit_code"] != 41 or v1_run["settings_core"]["aav_result"] != "i32:101":
        raise RuntimeError(f"Stage 1 v1 app run mismatch: {v1_run}")

    # Persist real user data (UTF-8 Chinese notes + JSON settings) derived from v1 run
    notes_md_path = user_data_dir / "notes/welcome.md"
    notes_md_path.write_text(
        f"# {TARGET_TRIPLE if WINDOWS else 'Spark ARM64'} 脱 RACE 净仓用户笔记\n\n"
        "- 安装版本: v1 (`0.6.0-m8.1`)\n"
        f"- 笔记核心检验码: {v1_run['notes_core']['exit_code']}\n"
        "- 跨版本升级与故障回退必须逐字节保留本文件（中文 UTF-8 校验：甲乙丙丁·永不丢失）。\n",
        encoding="utf-8",
    )
    prefs_json_path = user_data_dir / "settings/prefs.json"
    write_json(
        prefs_json_path,
        OrderedDict([
            ("schema", "autoos.user-prefs/1"),
            ("locale", "zh-CN"),
            ("theme", "windows-dark" if WINDOWS else "spark-dark"),
            ("dpi_scale", 101),
            ("notes_revision", v1_run["notes_core"]["exit_code"]),
            ("preserve_across_upgrade", True),
        ]),
    )
    user_data_v1_snap = snapshot_user_data(user_data_dir)
    # Re-run v1 apps alongside persisted user data to verify clean post-write execution
    v1_replay = _run_installed_release_apps(v1_dir, install_root)
    if v1_replay["notes_core"]["exit_code"] != 41 or v1_replay["settings_core"]["aav_result"] != "i32:101":
        raise RuntimeError(f"Stage 1 post-persist v1 replay mismatch: {v1_replay}")
    v1_isolation = m8_audit.audit_clean_closure(v1_dir, out_dir=out_dir / "audit-v1")
    if not v1_isolation["passed"] or v1_isolation["stats"]["symlinks_found"] != 0:
        raise RuntimeError(f"Stage 1 v1 isolation audit failed: {v1_isolation}")
    stage1_symlinks = count_symlinks(install_root)
    if stage1_symlinks:
        raise RuntimeError(f"Stage 1 found forbidden symlinks in install_root: {stage1_symlinks}")

    # -----------------------------------------------------------------------
    # Stage 2: Atomic Cross-Version Upgrade (`v1 -> v2`) Preserving User Data
    # -----------------------------------------------------------------------
    v2_stage_dir = staging_work / "release-v2-candidate"
    v2_build_info = _assemble_release(
        release_dir=v2_stage_dir,
        release_id="v2",
        sdk_src=sdk_src,
        sdk_version="0.6.0-m8.2",
        cli_bin=cli_bin,
        aace_cache_root=aace_cache_root,
        race_cache_sentinel=race_cache_sentinel,
        staging_work=staging_work,
    )
    if v2_build_info["sdk_digest"] == v1_build_info["sdk_digest"]:
        raise RuntimeError("Stage 2 v2 sdk_digest must differ from v1")

    if WINDOWS:
        v2_build_info["windows_closure"] = sdk_pkg.audit_windows_closure(v2_stage_dir)
    v2_act = attempt_activate_release(install_root, v2_stage_dir, "v2", transition="upgrade")
    if not v2_act["activated"]:
        raise RuntimeError(f"Stage 2 v2 activation failed: {v2_act}")
    v2_dir = install_root / "releases/v2"
    v2_isolation = m8_audit.audit_clean_closure(v2_dir, out_dir=out_dir / "audit-v2")
    if not v2_isolation["passed"]:
        raise RuntimeError(f"Stage 2 v2 isolation audit failed: {v2_isolation}")

    v2_run = _run_installed_release_apps(v2_dir, install_root)
    if v2_run["notes_core"]["exit_code"] != 52 or v2_run["settings_core"]["aav_result"] != "i32:202":
        raise RuntimeError(f"Stage 2 v2 app run mismatch: {v2_run}")

    user_data_v2_snap = snapshot_user_data(user_data_dir)
    if user_data_v2_snap["aggregate_sha256"] != user_data_v1_snap["aggregate_sha256"]:
        raise RuntimeError("Stage 2 user-data SHA-256 drifted during v1->v2 upgrade!")

    v1_cache_p = Path(v1_build_info["cache_dir"]).resolve()
    v2_cache_p = Path(v2_build_info["cache_dir"]).resolve()
    caches_disjoint = (
        v1_cache_p != v2_cache_p
        and v1_cache_p not in v2_cache_p.parents
        and v2_cache_p not in v1_cache_p.parents
        and v1_build_info["cli_run_cache_key"] != v2_build_info["cli_run_cache_key"]
    )
    if not caches_disjoint:
        raise RuntimeError(f"v1 and v2 cache namespaces are not disjoint: {v1_cache_p} vs {v2_cache_p}")
    race_sentinel_entries = list(race_cache_sentinel.iterdir())
    if race_sentinel_entries:
        raise RuntimeError(f"RACE cache sentinel was unexpectedly touched: {race_sentinel_entries}")

    # -----------------------------------------------------------------------
    # Stage 3: 3 Corrupt Upgrade Negative Controls (Fail-Closed Before Activation)
    # -----------------------------------------------------------------------
    probe_proj = staging_work / "src-settings-core-v2"
    corrupt_results: dict[str, Any] = OrderedDict()

    def _run_corrupt_case(name: str, expected_code: str, mutator) -> None:
        cand_dir = staging_work / f"corrupt-{name}"
        _copy_tree_no_symlinks(v2_dir, cand_dir)
        mutator(cand_dir)

        ptr_before = read_current_pointer(install_root)
        ptr_sha_before = sha256_file(install_root / "current.json")[0]
        ud_before = snapshot_user_data(user_data_dir)["aggregate_sha256"]

        # 1. Installer pre-activation gate MUST fail closed before touching current.json
        act_res = attempt_activate_release(install_root, cand_dir, f"v3-{name}", transition="upgrade")
        if (
            act_res["activated"] is not False
            or act_res["rejected_before_activation"] is not True
            or expected_code not in act_res["rejection_codes"]
            or act_res["pointer_unchanged"] is not True
            or act_res["active_release_after"] != "v2"
        ):
            raise RuntimeError(f"Stage 3 corrupt case `{name}` failed installer fail-closed check: {act_res}")

        # 2. Independent `m8-aace-cli` check against the corrupt SDK MUST also fail closed (0 AACE/RACE calls)
        rc_cli, cli_rec, _ = _run_cli(
            cli_bin,
            [
                "--ace-impl=auto",
                "--sdk-root", str(cand_dir / "sdk"),
                "--cache-dir", str(aace_cache_root / f"corrupt-{name}"),
                "--race-cache-dir", str(race_cache_sentinel),
                "check", "--project", str(probe_proj),
            ],
            staging_work,
        )
        cli_err_code = (cli_rec.get("error") or {}).get("code")
        if (
            rc_cli == 0
            or cli_err_code != expected_code
            or cli_rec.get("race_invocations") != 0
            or cli_rec.get("aace_invocations") != 0
        ):
            raise RuntimeError(
                f"Stage 3 corrupt case `{name}` CLI cross-check failed: rc={rc_cli} rec={cli_rec}"
            )

        # 3. Verify current.json untouched, user-data SHA untouched, and v2 still replays cleanly
        ptr_after = read_current_pointer(install_root)
        ptr_sha_after = sha256_file(install_root / "current.json")[0]
        ud_after = snapshot_user_data(user_data_dir)["aggregate_sha256"]
        if ptr_before != ptr_after or ptr_sha_before != ptr_sha_after or ud_before != ud_after:
            raise RuntimeError(f"Stage 3 corrupt case `{name}` mutated active pointer or user-data!")

        v2_post = _run_installed_release_apps(v2_dir, install_root)
        if v2_post["notes_core"]["exit_code"] != 52 or v2_post["settings_core"]["aav_result"] != "i32:202":
            raise RuntimeError(f"Stage 3 v2 replay failed after `{name}`: {v2_post}")

        corrupt_results[name] = OrderedDict([
            ("expected_error_code", expected_code),
            ("installer_rejected_before_activation", True),
            ("installer_rejection_codes", act_res["rejection_codes"]),
            ("cli_returncode", rc_cli),
            ("cli_error_code", cli_err_code),
            ("cli_race_invocations", cli_rec.get("race_invocations")),
            ("cli_aace_invocations", cli_rec.get("aace_invocations")),
            ("current_pointer_unchanged", True),
            ("active_release_remained", ptr_after["active_release"]),
            ("user_data_sha256_unchanged", True),
            ("v2_replay_passed", True),
        ])

    # 3a. tampered_binary: 1-byte flip in `sdk/bin/aav`
    def _mutate_tampered_binary(cdir: Path) -> None:
        aav = cdir / AAV_PATH
        raw = bytearray(aav.read_bytes())
        raw[-1] ^= 0xFF
        aav.write_bytes(bytes(raw))

    _run_corrupt_case("tampered_binary", "aace.sdk/digest-mismatch", _mutate_tampered_binary)

    # 3b. wrong_target_x86_64: EM_X86_64 archive even with re-signed SHA-256 & sdk_digest
    def _mutate_wrong_target_x86_64(cdir: Path) -> None:
        x64_ar = sdk_pkg._make_minimal_x86_64_ar()
        ar_rel = "lib/runtime-dev/" + RUNTIMES[0]
        (cdir / "sdk" / ar_rel).write_bytes(x64_ar)
        sm_path = cdir / "sdk" / sdk_pkg.SDK_MANIFEST_FILENAME
        sm = json.loads(sm_path.read_text(encoding="utf-8"))
        for entry in sm["runtime_archives"]:
            if entry["rel_path"] == ar_rel:
                entry["sha256"] = sha256_bytes(x64_ar)
                entry["size_bytes"] = len(x64_ar)
        sm["sdk_digest"] = sdk_pkg.compute_sdk_digest(sm)
        write_json(sm_path, sm)
        rm_path = cdir / "release-manifest.json"
        rm = json.loads(rm_path.read_text(encoding="utf-8"))
        rm["sdk_digest"] = sm["sdk_digest"]
        write_json(rm_path, rm)

    _run_corrupt_case("wrong_target_x86_64", "aace.sdk/wrong-target", _mutate_wrong_target_x86_64)

    # 3c. missing_runtime_archive: delete `sdk/lib/runtime-dev/libac_text_runtime.a`
    def _mutate_missing_runtime_archive(cdir: Path) -> None:
        (cdir / "sdk/lib/runtime-dev" / RUNTIMES[1]).unlink()

    _run_corrupt_case("missing_runtime_archive", "aace.sdk/missing-file", _mutate_missing_runtime_archive)

    # -----------------------------------------------------------------------
    # Stage 4: Explicit Rollback (`v2 -> v1`) + Default RACE Preservation
    # -----------------------------------------------------------------------
    rb_act = rollback_release(install_root, "v1")
    if not rb_act["activated"] or rb_act["active_release_after"] != "v1":
        raise RuntimeError(f"Stage 4 rollback to v1 failed: {rb_act}")

    ptr_after_rb = read_current_pointer(install_root)
    if ptr_after_rb is None or ptr_after_rb.get("active_release") != "v1":
        raise RuntimeError(f"Stage 4 current.json did not point to v1: {ptr_after_rb}")

    rb_run = _run_installed_release_apps(install_root / ptr_after_rb["active_release_rel_path"], install_root)
    if rb_run["notes_core"]["exit_code"] != 41 or rb_run["settings_core"]["aav_result"] != "i32:101":
        raise RuntimeError(f"Stage 4 rolled-back v1 app replay mismatch: {rb_run}")

    user_data_rb_snap = snapshot_user_data(user_data_dir)
    if user_data_rb_snap["aggregate_sha256"] != user_data_v1_snap["aggregate_sha256"]:
        raise RuntimeError("Stage 4 user-data SHA-256 drifted during v2->v1 rollback!")

    # Default RACE preservation check (omitted `--ace-impl`, unset `AUTO_ACE_IMPL`, nonexistent `--sdk-root`)
    rc_def, def_rec, def_stderr = _run_cli(
        cli_bin,
        ["check", "--project", str(probe_proj), "--sdk-root", str(out_dir / "does-not-exist-sdk")],
        staging_work,
    )
    default_race_ok = (
        rc_def == 0
        and def_rec.get("ok") is True
        and def_rec.get("ace_impl") == "rust"
        and def_rec.get("origin") == "default_omitted"
        and def_rec.get("race_invocations") == 1
        and def_rec.get("aace_invocations") == 0
        and def_rec.get("sdk_probed") is False
    )
    if not default_race_ok:
        raise RuntimeError(f"Stage 4 default RACE preservation failed: rc={rc_def} rec={def_rec} stderr={def_stderr}")

    # Final hygiene check across entire install-root
    final_symlinks = count_symlinks(install_root)
    if final_symlinks:
        raise RuntimeError(f"Final install_root contains forbidden symlinks: {final_symlinks}")

    # -----------------------------------------------------------------------
    # Stage 5: Read-Only `CS-34..37` + `CS-43` & `auto-os` Packaging Audit
    # -----------------------------------------------------------------------
    hooks_audit = audit_product_hooks_and_auto_os(repo_root)

    elapsed = round(monotonic() - t0, 3)
    report = OrderedDict([
        ("schema", REPORT_SCHEMA),
        ("generated_at_utc", utc_now_iso()),
        ("elapsed_seconds", elapsed),
        ("target_triple", TARGET_TRIPLE),
        ("host", OrderedDict([
            ("os", platform.system().lower()),
            ("arch", platform.machine()),
            ("python_version", platform.python_version()),
        ])),
        ("policy", OrderedDict([
            ("default_product_impl", DEFAULT_PRODUCT_IMPL),
            ("default_race_preserved", default_race_ok),
            ("aace_activation", "explicit-opt-in"),
            ("symlinks_allowed", False),
            ("sibling_repos_modified", 0),
        ])),
        ("install_root", OrderedDict([
            ("path", str(install_root)),
            ("outside_repo", not str(install_root).startswith(str(repo_root.resolve()) + os.sep)),
            ("symlinks_count", len(final_symlinks)),
            ("pointer_mechanism", "atomic_os_replace_current_json"),
            ("race_cache_sentinel_untouched", len(list(race_cache_sentinel.iterdir())) == 0),
        ])),
        ("stage1_cold_install_v1", OrderedDict([
            ("build", v1_build_info),
            ("activation", v1_act),
            ("app_execution", v1_run),
            ("post_persist_replay", v1_replay),
            ("isolation_audit", OrderedDict([
                ("passed", v1_isolation["passed"]),
                ("files_scanned", v1_isolation["stats"]["files_scanned"]),
                ("symlinks_found", v1_isolation["stats"]["symlinks_found"]),
                ("violations_count", v1_isolation["violations_count"]),
            ])),
            ("user_data_snapshot", user_data_v1_snap),
        ])),
        ("stage2_upgrade_v1_to_v2", OrderedDict([
            ("build", v2_build_info),
            ("activation", v2_act),
            ("app_execution", v2_run),
            ("isolation_audit", OrderedDict([
                ("passed", v2_isolation["passed"]),
                ("files_scanned", v2_isolation["stats"]["files_scanned"]),
                ("symlinks_found", v2_isolation["stats"]["symlinks_found"]),
                ("violations_count", v2_isolation["violations_count"]),
            ])),
            ("user_data_snapshot", user_data_v2_snap),
            ("user_data_preserved", user_data_v2_snap["aggregate_sha256"] == user_data_v1_snap["aggregate_sha256"]),
            ("cache_namespaces_disjoint", caches_disjoint),
            ("v1_cache_namespace", v1_build_info["cache_namespace"]),
            ("v2_cache_namespace", v2_build_info["cache_namespace"]),
        ])),
        ("stage3_corrupt_upgrade_controls", OrderedDict([
            ("all_rejected_before_activation", True),
            ("scenarios", corrupt_results),
        ])),
        ("stage4_rollback_and_default_race", OrderedDict([
            ("rollback_activation", rb_act),
            ("active_release_after_rollback", ptr_after_rb["active_release"]),
            ("v1_replay_after_rollback", rb_run),
            ("user_data_snapshot", user_data_rb_snap),
            ("user_data_preserved", user_data_rb_snap["aggregate_sha256"] == user_data_v1_snap["aggregate_sha256"]),
            ("default_race_preserved", default_race_ok),
            ("default_race_receipt", OrderedDict([
                ("returncode", rc_def),
                ("ok", def_rec.get("ok")),
                ("ace_impl", def_rec.get("ace_impl")),
                ("origin", def_rec.get("origin")),
                ("race_invocations", def_rec.get("race_invocations")),
                ("aace_invocations", def_rec.get("aace_invocations")),
                ("sdk_probed", def_rec.get("sdk_probed")),
            ])),
        ])),
        ("stage5_product_hooks_and_auto_os", hooks_audit),
        ("all_passed", True),
    ])

    violations = validate_b3_report(report)
    if violations:
        raise RuntimeError(f"generated B3 report failed self-validation: {violations}")

    report_path = out_dir / "b3-install-upgrade-report.json"
    write_json(report_path, report)
    return report


# ---------------------------------------------------------------------------
# Strict Report Schema & Invariant Validator (`m8.b3-install-upgrade/1`)
# ---------------------------------------------------------------------------


def _rviol(code: str, where: str, detail: str) -> dict[str, str]:
    return OrderedDict([("code", code), ("where", where), ("detail", detail)])


def validate_b3_report(data: Any) -> list[dict[str, str]]:
    """Validate a `m8.b3-install-upgrade/1` receipt against all PLAN-1513 invariants."""
    viols: list[dict[str, str]] = []
    if not isinstance(data, dict):
        return [_rviol("M8_B3_TYPE", "$", "report must be a JSON object")]

    if data.get("schema") != REPORT_SCHEMA:
        viols.append(_rviol("M8_B3_SCHEMA", "$.schema", f"expected `{REPORT_SCHEMA}`, got {data.get('schema')!r}"))
    if data.get("target_triple") != TARGET_TRIPLE:
        viols.append(_rviol("M8_B3_TARGET", "$.target_triple", f"expected `{TARGET_TRIPLE}`"))
    if data.get("all_passed") is not True:
        viols.append(_rviol("M8_B3_NOT_PASSED", "$.all_passed", "all_passed must be true"))

    policy = data.get("policy")
    if not isinstance(policy, dict):
        viols.append(_rviol("M8_B3_POLICY", "$.policy", "missing policy object"))
    else:
        if policy.get("default_product_impl") != DEFAULT_PRODUCT_IMPL:
            viols.append(_rviol("M8_B3_DEFAULT_RACE_VIOLATION", "$.policy.default_product_impl", "must be RACE"))
        if policy.get("default_race_preserved") is not True:
            viols.append(_rviol("M8_B3_DEFAULT_RACE_VIOLATION", "$.policy.default_race_preserved", "must be true"))
        if policy.get("symlinks_allowed") is not False:
            viols.append(_rviol("M8_B3_SYMLINK_FORBIDDEN", "$.policy.symlinks_allowed", "must be false"))
        if policy.get("sibling_repos_modified") != 0:
            viols.append(_rviol("M8_B3_SIBLING_MODIFIED", "$.policy.sibling_repos_modified", "must be 0"))

    ir = data.get("install_root")
    if not isinstance(ir, dict):
        viols.append(_rviol("M8_B3_INSTALL_ROOT", "$.install_root", "missing install_root object"))
    else:
        if ir.get("outside_repo") is not True:
            viols.append(_rviol("M8_B3_IN_REPO_ROOT", "$.install_root.outside_repo", "install root must be outside repo"))
        if ir.get("symlinks_count") != 0:
            viols.append(_rviol(
                "M8_B3_SYMLINK_FORBIDDEN",
                "$.install_root.symlinks_count",
                f"expected 0 symlinks, got {ir.get('symlinks_count')!r}",
            ))
        if ir.get("race_cache_sentinel_untouched") is not True:
            viols.append(_rviol("M8_B3_RACE_CACHE_TOUCHED", "$.install_root.race_cache_sentinel_untouched", "must be true"))

    # Stage 1
    s1 = data.get("stage1_cold_install_v1")
    v1_ud_sha = None
    v1_sdk_digest = None
    if not isinstance(s1, dict):
        viols.append(_rviol("M8_B3_STAGE1_MISSING", "$.stage1_cold_install_v1", "missing stage1"))
    else:
        iso1 = s1.get("isolation_audit") or {}
        if iso1.get("passed") is not True or iso1.get("violations_count") != 0 or iso1.get("symlinks_found") != 0:
            viols.append(_rviol("M8_B3_ISOLATION_FAILED", "$.stage1_cold_install_v1.isolation_audit", "v1 isolation failed"))
        v1_sdk_digest = (s1.get("build") or {}).get("sdk_digest")
        if not isinstance(v1_sdk_digest, str) or not HEX64_RE.match(v1_sdk_digest):
            viols.append(_rviol("M8_B3_BAD_DIGEST", "$.stage1_cold_install_v1.build.sdk_digest", "invalid sdk_digest"))
        ud1 = s1.get("user_data_snapshot") or {}
        v1_ud_sha = ud1.get("aggregate_sha256")
        if not isinstance(v1_ud_sha, str) or not HEX64_RE.match(v1_ud_sha):
            viols.append(_rviol("M8_B3_BAD_USER_DATA", "$.stage1_cold_install_v1.user_data_snapshot", "invalid aggregate_sha256"))
        app1 = s1.get("app_execution") or {}
        if (app1.get("notes_core") or {}).get("race_invocations") != 0 or (app1.get("settings_core") or {}).get("race_invocations") != 0:
            viols.append(_rviol("M8_B3_RACE_LEAK", "$.stage1_cold_install_v1.app_execution", "race_invocations must be 0"))

    # Stage 2
    s2 = data.get("stage2_upgrade_v1_to_v2")
    if not isinstance(s2, dict):
        viols.append(_rviol("M8_B3_STAGE2_MISSING", "$.stage2_upgrade_v1_to_v2", "missing stage2"))
    else:
        v2_sdk_digest = (s2.get("build") or {}).get("sdk_digest")
        if not isinstance(v2_sdk_digest, str) or not HEX64_RE.match(v2_sdk_digest):
            viols.append(_rviol("M8_B3_BAD_DIGEST", "$.stage2_upgrade_v1_to_v2.build.sdk_digest", "invalid v2 sdk_digest"))
        elif v1_sdk_digest and v2_sdk_digest == v1_sdk_digest:
            viols.append(_rviol("M8_B3_SAME_SDK_DIGEST", "$.stage2_upgrade_v1_to_v2.build.sdk_digest", "v2 sdk_digest must differ from v1"))
        ud2_sha = (s2.get("user_data_snapshot") or {}).get("aggregate_sha256")
        if s2.get("user_data_preserved") is not True or (v1_ud_sha and ud2_sha != v1_ud_sha):
            viols.append(_rviol(
                "M8_B3_USER_DATA_DRIFT_UPGRADE",
                "$.stage2_upgrade_v1_to_v2.user_data_snapshot",
                f"user-data SHA-256 drifted on upgrade: v1={v1_ud_sha} v2={ud2_sha}",
            ))
        v1_ns = str(s2.get("v1_cache_namespace", "")).strip().rstrip("/")
        v2_ns = str(s2.get("v2_cache_namespace", "")).strip().rstrip("/")
        if (
            s2.get("cache_namespaces_disjoint") is not True
            or not v1_ns
            or not v2_ns
            or v1_ns == v2_ns
            or v1_ns.startswith(v2_ns + "/")
            or v2_ns.startswith(v1_ns + "/")
        ):
            viols.append(_rviol(
                "M8_B3_CACHE_OVERLAP",
                "$.stage2_upgrade_v1_to_v2.cache_namespaces_disjoint",
                f"v1/v2 cache namespaces overlap: `{v1_ns}` vs `{v2_ns}`",
            ))

    # Stage 3
    s3 = data.get("stage3_corrupt_upgrade_controls")
    if not isinstance(s3, dict):
        viols.append(_rviol("M8_B3_STAGE3_MISSING", "$.stage3_corrupt_upgrade_controls", "missing stage3"))
    else:
        if s3.get("all_rejected_before_activation") is not True:
            viols.append(_rviol("M8_B3_CORRUPT_ACTIVATED", "$.stage3_corrupt_upgrade_controls", "must reject all before activation"))
        scenarios = s3.get("scenarios")
        if not isinstance(scenarios, dict):
            viols.append(_rviol("M8_B3_MISSING_CORRUPT_CONTROL", "$.stage3_corrupt_upgrade_controls.scenarios", "missing scenarios"))
        else:
            for sc in REQUIRED_CORRUPT_SCENARIOS:
                sobj = scenarios.get(sc)
                if not isinstance(sobj, dict):
                    viols.append(_rviol("M8_B3_MISSING_CORRUPT_CONTROL", f"$.stage3_corrupt_upgrade_controls.scenarios.{sc}", f"missing `{sc}`"))
                    continue
                if (
                    sobj.get("installer_rejected_before_activation") is not True
                    or sobj.get("current_pointer_unchanged") is not True
                    or sobj.get("active_release_remained") != "v2"
                ):
                    viols.append(_rviol(
                        "M8_B3_CORRUPT_ACTIVATED",
                        f"$.stage3_corrupt_upgrade_controls.scenarios.{sc}",
                        f"corrupt candidate `{sc}` activated or altered active release",
                    ))
                if sobj.get("user_data_sha256_unchanged") is not True or sobj.get("v2_replay_passed") is not True:
                    viols.append(_rviol(
                        "M8_B3_CORRUPT_DAMAGED_STATE",
                        f"$.stage3_corrupt_upgrade_controls.scenarios.{sc}",
                        f"corrupt candidate `{sc}` damaged user-data or v2 replay",
                    ))
                if sobj.get("cli_race_invocations") != 0 or sobj.get("cli_aace_invocations") != 0:
                    viols.append(_rviol(
                        "M8_B3_CORRUPT_EXECUTED_TOOL",
                        f"$.stage3_corrupt_upgrade_controls.scenarios.{sc}",
                        f"corrupt candidate `{sc}` launched tools before failing closed",
                    ))

    # Stage 4
    s4 = data.get("stage4_rollback_and_default_race")
    if not isinstance(s4, dict):
        viols.append(_rviol("M8_B3_STAGE4_MISSING", "$.stage4_rollback_and_default_race", "missing stage4"))
    else:
        if s4.get("active_release_after_rollback") != "v1":
            viols.append(_rviol("M8_B3_ROLLBACK_FAILED", "$.stage4_rollback_and_default_race.active_release_after_rollback", "must be v1"))
        ud_rb_sha = (s4.get("user_data_snapshot") or {}).get("aggregate_sha256")
        if s4.get("user_data_preserved") is not True or (v1_ud_sha and ud_rb_sha != v1_ud_sha):
            viols.append(_rviol(
                "M8_B3_USER_DATA_DRIFT_ROLLBACK",
                "$.stage4_rollback_and_default_race.user_data_snapshot",
                f"user-data SHA-256 drifted on rollback: v1={v1_ud_sha} rb={ud_rb_sha}",
            ))
        drec = s4.get("default_race_receipt") or {}
        if (
            s4.get("default_race_preserved") is not True
            or drec.get("ace_impl") != "rust"
            or drec.get("origin") != "default_omitted"
            or drec.get("aace_invocations") != 0
            or drec.get("sdk_probed") is not False
        ):
            viols.append(_rviol(
                "M8_B3_DEFAULT_RACE_VIOLATION",
                "$.stage4_rollback_and_default_race.default_race_receipt",
                "omitted --ace-impl must run RACE with aace_invocations==0 and sdk_probed==false",
            ))

    # Stage 5
    s5 = data.get("stage5_product_hooks_and_auto_os")
    if not isinstance(s5, dict):
        viols.append(_rviol("M8_B3_STAGE5_MISSING", "$.stage5_product_hooks_and_auto_os", "missing stage5"))
    else:
        if s5.get("readonly_enforced") is not True or s5.get("sibling_repos_modified") != 0:
            viols.append(_rviol("M8_B3_SIBLING_MODIFIED", "$.stage5_product_hooks_and_auto_os", "stage5 must be strictly read-only"))
        hooks = s5.get("hooks")
        if not isinstance(hooks, dict):
            viols.append(_rviol("M8_B3_MISSING_PRODUCT_HOOK", "$.stage5_product_hooks_and_auto_os.hooks", "missing hooks map"))
        else:
            for hid in REQUIRED_PRODUCT_HOOK_IDS:
                hobj = hooks.get(hid)
                if not isinstance(hobj, dict):
                    viols.append(_rviol(
                        "M8_B3_MISSING_PRODUCT_HOOK",
                        f"$.stage5_product_hooks_and_auto_os.hooks.{hid}",
                        f"missing required SVC-13 hook `{hid}`",
                    ))
                    continue
                if hobj.get("removed_in_m8") is not False:
                    viols.append(_rviol(
                        "M8_B3_HOOK_REMOVED_PREMATURELY",
                        f"$.stage5_product_hooks_and_auto_os.hooks.{hid}.removed_in_m8",
                        f"hook `{hid}` must not be removed in M8",
                    ))
                if not str(hobj.get("m8_retention_rationale", "")).strip() or not str(hobj.get("m85_e_cutover_disposition", "")).strip():
                    viols.append(_rviol(
                        "M8_B3_INCOMPLETE_HOOK_RATIONALE",
                        f"$.stage5_product_hooks_and_auto_os.hooks.{hid}",
                        f"hook `{hid}` must document M8 retention rationale and M8.5-E disposition",
                    ))

    return viols


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="PLAN-1513 (M8 B3) relocated install, atomic upgrade/rollback, corrupt controls, and CS-34..37 audit"
    )
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--run", action="store_true", help="Execute native B3 verification")
    group.add_argument("--validate-report", type=Path, help="Validate an existing m8.b3-install-upgrade/1 JSON receipt")

    parser.add_argument("--target", choices=sdk_pkg.SUPPORTED_TARGETS, default=TARGET_TRIPLE)
    parser.add_argument("--out", type=Path, help="Output directory for --run (e.g. $P/m8-b3)")
    parser.add_argument("--sdk", type=Path, default=DEFAULT_SDK_PATH, help="Clean M8 SDK directory")
    parser.add_argument("--cli", type=Path, default=None, help="Explicit path to m8-aace-cli executable")

    args = parser.parse_args(argv)

    if args.target != TARGET_TRIPLE:
        parser.error("wrong installation target for native host")
    if args.run:
        if args.out is None:
            parser.error("--run requires --out <dir>")
        report = run_b3_verification(out_dir=args.out, sdk_src=args.sdk, cli_override=args.cli)
        summary = OrderedDict([
            ("schema", report["schema"]),
            ("all_passed", report["all_passed"]),
            ("elapsed_seconds", report["elapsed_seconds"]),
            ("install_root_symlinks", report["install_root"]["symlinks_count"]),
            ("v1_sdk_digest", report["stage1_cold_install_v1"]["build"]["sdk_digest"]),
            ("v2_sdk_digest", report["stage2_upgrade_v1_to_v2"]["build"]["sdk_digest"]),
            ("v1_notes_exit_code", report["stage1_cold_install_v1"]["app_execution"]["notes_core"]["exit_code"]),
            ("v1_settings_aav_result", report["stage1_cold_install_v1"]["app_execution"]["settings_core"]["aav_result"]),
            ("v2_notes_exit_code", report["stage2_upgrade_v1_to_v2"]["app_execution"]["notes_core"]["exit_code"]),
            ("v2_settings_aav_result", report["stage2_upgrade_v1_to_v2"]["app_execution"]["settings_core"]["aav_result"]),
            ("user_data_sha256", report["stage1_cold_install_v1"]["user_data_snapshot"]["aggregate_sha256"]),
            ("user_data_preserved_upgrade", report["stage2_upgrade_v1_to_v2"]["user_data_preserved"]),
            ("user_data_preserved_rollback", report["stage4_rollback_and_default_race"]["user_data_preserved"]),
            ("cache_namespaces_disjoint", report["stage2_upgrade_v1_to_v2"]["cache_namespaces_disjoint"]),
            ("corrupt_controls_rejected", list(report["stage3_corrupt_upgrade_controls"]["scenarios"].keys())),
            ("rollback_active_release", report["stage4_rollback_and_default_race"]["active_release_after_rollback"]),
            ("default_race_preserved", report["stage4_rollback_and_default_race"]["default_race_preserved"]),
            ("hooks_audited", list(report["stage5_product_hooks_and_auto_os"]["hooks"].keys())),
            ("report_path", str((args.out.resolve()) / "b3-install-upgrade-report.json")),
        ])
        print(json.dumps(summary, ensure_ascii=False, indent=2))
        return 0

    if args.validate_report is not None:
        raw = json.loads(args.validate_report.read_text(encoding="utf-8"))
        viols = validate_b3_report(raw)
        print(json.dumps(OrderedDict([
            ("valid", len(viols) == 0),
            ("violations_count", len(viols)),
            ("violations", viols),
        ]), ensure_ascii=False, indent=2))
        return 0 if not viols else 2

    return 2


if __name__ == "__main__":
    raise SystemExit(main())
