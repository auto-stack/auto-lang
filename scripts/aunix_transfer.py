#!/usr/bin/env python3
"""M3.5 X0: isolated Spark/Aunix transfer, admission and result collection.

The same verified script is used as the local CLI and as a fixed remote helper.
Remote calls carry one JSON object on stdin; paths and roots come from each
host's registered profile, never from the request or command line.
"""

from __future__ import annotations

import argparse
import base64
from dataclasses import dataclass
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import posixpath
import re
import shlex
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import time
import unicodedata
import uuid

PLAN_ID = "PLAN-1389"
SCHEMA_VERSION = 1
PROTOCOL = "m35-aunix-transfer/1"
TOOL_VERSION = "1"

MAX_MANIFEST_BYTES = 4 * 1024 * 1024
MAX_ARCHIVE_BYTES = 8 * 1024 * 1024 * 1024
MAX_ARCHIVE_MEMBERS = 100_000
MAX_RESULT_FILE_BYTES = 64 * 1024 * 1024
MAX_REQUEST_BYTES = 256 * 1024
MAX_HELPER_RESPONSE_BYTES = 16 * 1024 * 1024

DEFAULT_TOTAL_TIMEOUT = 300.0
DEFAULT_STEP_TIMEOUT = 30.0
SSH_CONNECT_TIMEOUT = 10

ALLOWED_RESULT_FILES = ("result.json", "stdout.txt", "stderr.txt")
ID_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$")
KIND_RE = re.compile(r"^[a-z][a-z0-9._-]{0,63}$")
SHA_RE = re.compile(r"^[0-9a-f]{64}$")
REV_RE = re.compile(r"^[0-9a-f]{7,64}$")
FPR_RE = re.compile(r"^SHA256:[A-Za-z0-9+/]{43}=?$")
ALIAS_RE = re.compile(r"^[A-Za-z0-9_][A-Za-z0-9_.@:-]{0,127}$")
REQUEST_ID_RE = re.compile(r"^req-[0-9a-f]{24,64}$")
ABI_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._:+-]{0,127}$")
REMOTE_EXE_RE = re.compile(r"^/[A-Za-z0-9._/-]+$")
MACHINES = frozenset({"x86_64", "aarch64"})
OS_NAMES = frozenset({"linux", "windows"})
NODE_IDS = frozenset({"windows", "spark", "aunix"})
PURPOSES = frozenset({"delivery", "development", "sdk-return"})
DIRECTIONS = frozenset({"spark-to-aunix", "aunix-to-spark"})
MANIFEST_KEYS = frozenset(
    {
        "schema_version",
        "plan_id",
        "build_id",
        "revision",
        "kind",
        "payload_machine",
        "abi",
        "archive",
        "files",
    }
)
REQUEST_KEYS = frozenset(
    {
        "schema_version",
        "plan_id",
        "request_id",
        "purpose",
        "direction",
        "target_id",
        "run_id",
        "build_id",
        "kind",
        "revision",
        "manifest_sha256",
        "payload_machine",
        "abi",
        "route",
        "expected",
    }
)
RECEIPT_KEYS = frozenset(
    {
        "schema_version",
        "plan_id",
        "request_id",
        "request_sha256",
        "build_id",
        "revision",
        "kind",
        "direction",
        "target_id",
        "run_id",
        "attempt_id",
        "route",
        "initiator",
        "manifest_sha256",
        "archive_sha256",
        "archive_bytes",
        "transferred_bytes",
        "payload_machine",
        "abi",
        "receiver",
        "started_at",
        "verified_at",
        "finished_at",
        "status",
        "failure_stage",
        "payload_path",
        "files",
    }
)
RESULT_IDENTITY_KEYS = (
    "schema_version",
    "plan_id",
    "kind",
    "request_id",
    "request_sha256",
    "receipt_sha256",
    "run_id",
    "build_id",
    "target_id",
    "direction",
    "exit_code",
    "status",
    "expected_value",
    "observed_value",
    "value_file_sha256",
    "stdout_sha256",
    "stderr_sha256",
)
FORBIDDEN_SOURCE_COMPONENTS = frozenset(
    {".git", ".svn", "__pycache__", "transfer.json", "receipt.json"}
)
FORBIDDEN_SOURCE_SUFFIXES = (".log", ".pyc")


class TransferError(RuntimeError):
    """A fail-closed error with a stable machine-readable stage."""

    def __init__(self, stage: str, detail: str) -> None:
        super().__init__(detail)
        self.stage = stage
        self.detail = detail


def utc_now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%fZ")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def script_sha256() -> str:
    return sha256_file(Path(__file__).resolve())


def _strict_pairs(pairs: list[tuple[str, object]]) -> dict[str, object]:
    result: dict[str, object] = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key: {key}")
        result[key] = value
    return result


def strict_json_bytes(data: bytes) -> object:
    try:
        text = data.decode("utf-8")
        return json.loads(text, object_pairs_hook=_strict_pairs)
    except (UnicodeDecodeError, json.JSONDecodeError, ValueError) as exc:
        raise TransferError("json", f"invalid UTF-8 JSON: {exc}") from exc


def strict_json_file(path: Path, max_bytes: int = MAX_MANIFEST_BYTES) -> object:
    data = read_regular_file(path, max_bytes, "json")
    return strict_json_bytes(data)


def json_bytes(obj: object) -> bytes:
    return (
        json.dumps(obj, ensure_ascii=False, sort_keys=True, indent=2) + "\n"
    ).encode("utf-8")


def compact_json_bytes(obj: object) -> bytes:
    return json.dumps(
        obj, ensure_ascii=False, sort_keys=True, separators=(",", ":")
    ).encode("utf-8")


def is_link_like(path: Path) -> bool:
    try:
        if path.is_symlink():
            return True
        isjunction = getattr(os.path, "isjunction", None)
        if isjunction is not None and isjunction(path):
            return True
    except OSError:
        return True
    return False


def read_regular_file(path: Path, max_bytes: int, stage: str) -> bytes:
    try:
        st = path.lstat()
    except OSError as exc:
        raise TransferError(stage, f"cannot stat required file: {path.name}") from exc
    if stat.S_ISLNK(st.st_mode) or is_link_like(path) or not stat.S_ISREG(st.st_mode):
        raise TransferError(stage, f"not a regular file: {path.name}")
    if st.st_size > max_bytes:
        raise TransferError(stage, f"file exceeds size limit: {path.name}")
    try:
        data = path.read_bytes()
    except OSError as exc:
        raise TransferError(stage, f"cannot read required file: {path.name}") from exc
    if len(data) != st.st_size:
        raise TransferError(stage, f"file changed while reading: {path.name}")
    return data


def write_exclusive(path: Path, data: bytes, mode: int = 0o600) -> None:
    flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL
    if hasattr(os, "O_BINARY"):
        flags |= os.O_BINARY
    try:
        fd = os.open(str(path), flags, mode)
    except FileExistsError as exc:
        raise TransferError("exclusive", f"refusing to overwrite: {path.name}") from exc
    except OSError as exc:
        raise TransferError("write", f"cannot create file: {path.name}") from exc
    try:
        with os.fdopen(fd, "wb") as fh:
            fh.write(data)
            fh.flush()
            os.fsync(fh.fileno())
        try:
            os.chmod(path, mode)
        except OSError:
            pass
    except OSError as exc:
        try:
            path.unlink()
        except OSError:
            pass
        raise TransferError("write", f"cannot write file: {path.name}") from exc


def atomic_write_json(path: Path, obj: object) -> None:
    data = json_bytes(obj)
    fd, tmp_name = tempfile.mkstemp(
        prefix=f".{path.name}.", suffix=".tmp", dir=str(path.parent)
    )
    tmp = Path(tmp_name)
    try:
        with os.fdopen(fd, "wb") as fh:
            fh.write(data)
            fh.flush()
            os.fsync(fh.fileno())
        os.replace(tmp, path)
    except OSError as exc:
        try:
            tmp.unlink()
        except OSError:
            pass
        raise TransferError("write", f"cannot atomically write {path.name}") from exc


def validate_id(value: object, label: str) -> str:
    if not isinstance(value, str) or not ID_RE.fullmatch(value):
        raise TransferError("schema", f"invalid {label}")
    return value


def validate_kind(value: object) -> str:
    if not isinstance(value, str) or not KIND_RE.fullmatch(value):
        raise TransferError("schema", "invalid kind")
    return value


def validate_revision(value: object) -> str:
    if not isinstance(value, str) or not REV_RE.fullmatch(value):
        raise TransferError("schema", "invalid revision")
    return value


def validate_sha(value: object, label: str) -> str:
    if not isinstance(value, str) or not SHA_RE.fullmatch(value):
        raise TransferError("schema", f"invalid {label} SHA-256")
    return value


def validate_abi(value: object) -> str:
    if not isinstance(value, str) or not ABI_RE.fullmatch(value):
        raise TransferError("schema", "invalid ABI")
    return value


def normalize_machine(value: object) -> str:
    if not isinstance(value, str):
        raise TransferError("schema", "machine must be a string")
    lowered = value.lower()
    if lowered in ("x86_64", "amd64", "x64"):
        return "x86_64"
    if lowered in ("aarch64", "arm64"):
        return "aarch64"
    raise TransferError("identity", "unsupported machine")


def validate_alias(value: object, label: str = "SSH alias") -> str:
    if not isinstance(value, str) or not ALIAS_RE.fullmatch(value):
        raise TransferError("profile", f"invalid {label}")
    if value.startswith("-"):
        raise TransferError("profile", f"invalid {label}")
    return value


def validate_remote_exe(value: object, label: str) -> str:
    if not isinstance(value, str) or not REMOTE_EXE_RE.fullmatch(value):
        raise TransferError("profile", f"invalid remote {label}")
    parts = value.split("/")
    if parts[0] != "" or any(part in ("", ".", "..") for part in parts[1:]):
        raise TransferError("profile", f"invalid remote {label}")
    return value


def validate_registered_root(value: object, label: str) -> str:
    if not isinstance(value, str) or not value:
        raise TransferError("profile", f"invalid {label}")
    if any(ord(ch) < 32 for ch in value) or "\x7f" in value:
        raise TransferError("profile", f"invalid {label}")
    if value.startswith("/"):
        if "\\" in value or value.startswith("//"):
            raise TransferError("profile", f"invalid {label}")
        parts = value.split("/")[1:]
        if any(part in ("", ".", "..") for part in parts):
            raise TransferError("profile", f"invalid {label}")
        return "/" + "/".join(parts)
    candidate = Path(value)
    if not candidate.is_absolute():
        raise TransferError("profile", f"{label} must be absolute")
    if any(part == ".." for part in candidate.parts):
        raise TransferError("profile", f"{label} must not contain '..'")
    return candidate.as_posix()


def validate_rel_path(path: object, label: str = "manifest path") -> str:
    if not isinstance(path, str) or not path or len(path) > 2048:
        raise TransferError("path", f"invalid {label}")
    if "\\" in path or "\x00" in path or any(ord(ch) < 32 for ch in path):
        raise TransferError("path", f"invalid character in {label}")
    if path.startswith("/") or path.endswith("/") or "//" in path:
        raise TransferError("path", f"invalid {label}")
    parts = path.split("/")
    if any(part in ("", ".", "..") for part in parts):
        raise TransferError("path", f"invalid component in {label}")
    if posixpath.normpath(path) != path:
        raise TransferError("path", f"non-canonical {label}")
    return path


def path_collision_key(path: str) -> str:
    return unicodedata.normalize("NFC", path).casefold()


def _expect_dict(value: object, stage: str = "schema", label: str = "object") -> dict:
    if not isinstance(value, dict):
        raise TransferError(stage, f"{label} must be an object")
    return value


def _require_str(obj: dict, key: str, stage: str = "schema") -> str:
    value = obj.get(key)
    if not isinstance(value, str) or not value:
        raise TransferError(stage, f"missing or invalid {key}")
    return value


def _check_allowed_keys(
    obj: dict, allowed: frozenset[str], label: str, required: frozenset[str] | None = None
) -> None:
    extra = set(obj) - allowed
    if extra:
        raise TransferError("schema", f"unknown {label} field(s): {sorted(extra)}")
    if required is not None:
        missing = required - set(obj)
        if missing:
            raise TransferError("schema", f"missing {label} field(s): {sorted(missing)}")


class Deadline:
    def __init__(self, seconds: float) -> None:
        if not isinstance(seconds, (int, float)) or seconds <= 0:
            raise TransferError("deadline", "timeout must be positive")
        self.started = time.monotonic()
        self.seconds = float(seconds)

    def remaining(self) -> float:
        return self.seconds - (time.monotonic() - self.started)

    def timeout(self, step: float = DEFAULT_STEP_TIMEOUT) -> float:
        rem = self.remaining()
        if rem <= 0:
            raise TransferError("timeout", "operation deadline expired")
        return min(float(step), rem)


@dataclass
class ProcessResult:
    returncode: int
    stdout: bytes
    stderr: bytes


class SubprocessRunner:
    def run(
        self, argv: list[str], input_data: bytes | None = None, timeout: float | None = None
    ) -> ProcessResult:
        try:
            proc = subprocess.run(
                argv,
                input=input_data,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                timeout=timeout,
                check=False,
            )
        except subprocess.TimeoutExpired as exc:
            raise TransferError(
                "timeout", f"subprocess {Path(argv[0]).name} exceeded its step budget"
            ) from exc
        except OSError as exc:
            raise TransferError(
                "tool", f"cannot launch local tool {Path(argv[0]).name}: {exc.strerror or exc}"
            ) from exc
        return ProcessResult(proc.returncode, proc.stdout, proc.stderr)


@dataclass
class Endpoint:
    role: str
    logical_id: str
    node_id: str
    alias: str
    identity_ref: str
    profile_path: str
    python: str
    helper: str


@dataclass
class ProfileContext:
    profile_path: Path
    profile: dict
    base_dir: Path
    identities: dict
    runner: SubprocessRunner
    deadline: Deadline
    ssh_bin: str
    scp_bin: str
    rsync_bin: str | None


PROFILE_TOP_KEYS = frozenset(
    {
        "schema_version",
        "plan_id",
        "node_id",
        "ssh_config",
        "identity_registry",
        "spark",
        "targets",
    }
)
SPARK_KEYS = frozenset(
    {
        "from_windows",
        "from_guest",
        "identity_ref",
        "machine",
        "os",
        "export_root",
        "inbox_root",
        "readiness_file",
        "readiness_sha256",
        "remote_profile",
        "python",
        "helper",
    }
)
TARGET_KEYS = frozenset(
    {
        "from_windows",
        "from_guest",
        "identity_ref",
        "machine",
        "os",
        "scope",
        "export_root",
        "remote_profile",
        "python",
        "helper",
    }
)
IDENTITY_KEYS = frozenset(
    {"host_key_sha256", "machine", "os", "system", "instance_digest"}
)


def _validate_identity(identity: object, label: str) -> dict:
    obj = _expect_dict(identity, "profile", label)
    _check_allowed_keys(obj, IDENTITY_KEYS, label)
    fpr = obj.get("host_key_sha256")
    if not isinstance(fpr, str) or not FPR_RE.fullmatch(fpr):
        raise TransferError("profile", f"invalid host key fingerprint for {label}")
    required = {"host_key_sha256", "machine", "os"}
    if not required.issubset(obj):
        raise TransferError("profile", f"incomplete identity record for {label}")
    machine = normalize_machine(obj["machine"])
    if obj["machine"] != machine:
        raise TransferError("profile", f"non-canonical machine for {label}")
    os_name = obj["os"]
    if not isinstance(os_name, str) or os_name not in OS_NAMES:
        raise TransferError("profile", f"invalid OS for {label}")
    if "instance_digest" in obj:
        inst = obj["instance_digest"]
        if not isinstance(inst, str) or not re.fullmatch(r"sha256:[0-9a-f]{64}", inst):
            raise TransferError("profile", f"invalid instance digest for {label}")
    if "system" in obj and (not isinstance(obj["system"], str) or not obj["system"]):
        raise TransferError("profile", f"invalid system identity for {label}")
    return obj


def _validate_machine_block(obj: object, keys: frozenset[str], label: str) -> dict:
    block = _expect_dict(obj, "profile", label)
    _check_allowed_keys(block, keys, label)
    required = keys - {"readiness_file", "readiness_sha256"}
    missing = required - set(block)
    if missing:
        raise TransferError("profile", f"missing {label} field(s): {sorted(missing)}")
    for k in ("identity_ref", "machine", "os"):
        if not isinstance(block[k], str):
            raise TransferError("profile", f"invalid {label}.{k}")
    if block["machine"] not in MACHINES:
        raise TransferError("profile", f"unsupported {label}.machine")
    if block["os"] not in OS_NAMES:
        raise TransferError("profile", f"unsupported {label}.os")
    validate_alias(block["identity_ref"], f"{label}.identity_ref")
    return block


def _resolve_profile_file(base: Path, value: object, label: str) -> Path:
    if not isinstance(value, str) or not value:
        raise TransferError("profile", f"invalid {label}")
    p = Path(value)
    if not p.is_absolute():
        p = base / p
    return p.resolve()


def _validate_identity_ref_matches(block: dict, identities: dict, label: str) -> dict:
    ref = block["identity_ref"]
    if ref not in identities:
        raise TransferError("identity", f"missing identity record for {label}")
    ident = identities[ref]
    if block["machine"] != ident["machine"] or block["os"] != ident["os"]:
        raise TransferError("identity", f"profile and registry disagree for {label}")
    return ident


def load_profile_context(
    profile_path: str | Path,
    *,
    runner: SubprocessRunner | None = None,
    timeout: float = DEFAULT_TOTAL_TIMEOUT,
) -> ProfileContext:
    path = Path(profile_path).resolve()
    raw = read_regular_file(path, MAX_REQUEST_BYTES, "profile")
    obj = _expect_dict(strict_json_bytes(raw), "profile", "profile")
    _check_allowed_keys(obj, PROFILE_TOP_KEYS, "profile")
    if obj.get("schema_version") != 1 or obj.get("plan_id") != PLAN_ID:
        raise TransferError("profile", "unsupported profile schema or plan")
    node_id = obj.get("node_id")
    if node_id not in NODE_IDS:
        raise TransferError("profile", "invalid node_id")
    base = path.parent
    if "ssh_config" in obj:
        ssh_config = _resolve_profile_file(base, obj["ssh_config"], "ssh_config")
        if not ssh_config.is_file():
            raise TransferError("profile", "ssh_config is not a file")
        obj["ssh_config"] = str(ssh_config)
    if "identity_registry" not in obj:
        raise TransferError("profile", "identity_registry is required")
    registry_path = _resolve_profile_file(
        base, obj["identity_registry"], "identity_registry"
    )
    reg_raw = read_regular_file(registry_path, MAX_REQUEST_BYTES, "identity")
    reg = _expect_dict(strict_json_bytes(reg_raw), "identity", "identity registry")
    _check_allowed_keys(
        reg, frozenset({"schema_version", "plan_id", "identities"}), "identity registry"
    )
    if reg.get("schema_version") != 1 or reg.get("plan_id") != PLAN_ID:
        raise TransferError("identity", "unsupported identity registry")
    raw_ids = _expect_dict(reg.get("identities"), "identity", "identities")
    identities: dict[str, dict] = {}
    for ref, ident in raw_ids.items():
        validate_alias(ref, "identity_ref")
        identities[ref] = _validate_identity(ident, ref)
    spark = _validate_machine_block(obj.get("spark"), SPARK_KEYS, "spark")
    _validate_identity_ref_matches(spark, identities, "spark")
    spark["machine"] = normalize_machine(spark["machine"])
    spark["export_root"] = validate_registered_root(spark["export_root"], "spark.export_root")
    spark["inbox_root"] = validate_registered_root(spark["inbox_root"], "spark.inbox_root")
    if "readiness_file" in spark:
        spark["readiness_file"] = validate_registered_root(
            spark["readiness_file"], "spark.readiness_file"
        )
    if "readiness_sha256" in spark:
        validate_sha(spark["readiness_sha256"], "spark.readiness_sha256")
    if ("readiness_file" in spark) != ("readiness_sha256" in spark):
        raise TransferError("profile", "readiness_file and readiness_sha256 must be paired")
    for key in ("remote_profile", "python", "helper"):
        spark[key] = validate_remote_exe(spark[key], f"spark.{key}")
    for key in ("from_windows", "from_guest"):
        spark[key] = validate_alias(spark[key], f"spark.{key}")
    raw_targets = _expect_dict(obj.get("targets"), "profile", "targets")
    if not raw_targets:
        raise TransferError("profile", "targets must not be empty")
    targets: dict[str, dict] = {}
    for target_id, block_obj in raw_targets.items():
        validate_id(target_id, "target id")
        block = _validate_machine_block(block_obj, TARGET_KEYS, f"targets.{target_id}")
        _validate_identity_ref_matches(block, identities, target_id)
        block["machine"] = normalize_machine(block["machine"])
        block["scope"] = validate_registered_root(block["scope"], f"{target_id}.scope")
        block["export_root"] = validate_registered_root(
            block["export_root"], f"{target_id}.export_root"
        )
        for key in ("remote_profile", "python", "helper"):
            block[key] = validate_remote_exe(block[key], f"{target_id}.{key}")
        for key in ("from_windows", "from_guest"):
            block[key] = validate_alias(block[key], f"{target_id}.{key}")
        targets[target_id] = block
    logical_entries = [("spark", spark)] + [(name, block) for name, block in targets.items()]
    seen_refs: set[str] = set()
    seen_fprs: set[str] = set()
    seen_scopes: set[str] = set()
    for name, block in logical_entries:
        ident = identities[block["identity_ref"]]
        if block["identity_ref"] in seen_refs or ident["host_key_sha256"] in seen_fprs:
            raise TransferError("identity", "duplicate logical identity or host key registration")
        seen_refs.add(block["identity_ref"])
        seen_fprs.add(ident["host_key_sha256"])
        if name != "spark":
            scope = block["scope"].casefold()
            if scope in seen_scopes:
                raise TransferError("profile", "duplicate target scope registration")
            seen_scopes.add(scope)
    obj["spark"] = spark
    obj["targets"] = targets
    return ProfileContext(
        profile_path=path,
        profile=obj,
        base_dir=base,
        identities=identities,
        runner=runner or SubprocessRunner(),
        deadline=Deadline(timeout),
        ssh_bin="ssh",
        scp_bin="scp",
        rsync_bin="rsync" if os.name != "nt" else None,
    )


def binding_for(ctx: ProfileContext, role: str, target_id: str) -> tuple[dict, dict]:
    if role == "spark":
        block = ctx.profile["spark"]
        return block, ctx.identities[block["identity_ref"]]
    if role == "target":
        targets = ctx.profile["targets"]
        if target_id not in targets:
            raise TransferError("target", "selected target is not registered")
        block = targets[target_id]
        return block, ctx.identities[block["identity_ref"]]
    raise TransferError("config", "unknown logical role")


def endpoint_for(
    ctx: ProfileContext, role: str, target_id: str, channel: str
) -> Endpoint:
    block, _ = binding_for(ctx, role, target_id)
    if channel not in ("from_windows", "from_guest"):
        raise TransferError("config", "invalid alias channel")
    alias = block[channel]
    return Endpoint(
        role=role,
        logical_id="spark" if role == "spark" else target_id,
        node_id="spark" if role == "spark" else "aunix",
        alias=alias,
        identity_ref=block["identity_ref"],
        profile_path=block["remote_profile"],
        python=block["python"],
        helper=block["helper"],
    )


def receiver_round_dir(
    ctx: ProfileContext, request: dict, *, profile_override: dict | None = None
) -> Path:
    profile = profile_override or ctx.profile
    target_id = request["target_id"]
    if request["direction"] == "spark-to-aunix":
        target = profile["targets"].get(target_id)
        if target is None:
            raise TransferError("target", "request target is not registered here")
        root = target["scope"]
    else:
        root = profile["spark"]["inbox_root"]
    return Path(posixpath.join(root, target_id, request["run_id"]))


def sender_export_dir(ctx: ProfileContext, role: str, target_id: str, build_id: str) -> Path:
    block, _ = binding_for(ctx, role, target_id)
    return Path(posixpath.join(block["export_root"], build_id))


def remote_join(*parts: str) -> str:
    return posixpath.join(*parts)


def local_os_name() -> str:
    return platform.system().lower()


def local_machine_name() -> str:
    return normalize_machine(platform.machine())


def local_system_identity() -> str:
    current = Path("/run/current-system")
    try:
        if current.is_symlink() and current.exists():
            return str(current.resolve())
    except OSError:
        pass
    pretty = platform.platform()
    if os.name != "nt":
        try:
            for line in Path("/etc/os-release").read_text(encoding="utf-8").splitlines():
                if line.startswith("PRETTY_NAME="):
                    pretty = line.split("=", 1)[1].strip().strip('"')
                    break
        except OSError:
            pass
    return f"{pretty} {platform.release()}".strip()


def local_instance_digest() -> str | None:
    candidates = (Path("/etc/machine-id"), Path("/var/lib/dbus/machine-id"))
    for path in candidates:
        try:
            if path.is_file():
                raw = path.read_bytes().strip()
                if raw:
                    return "sha256:" + sha256_bytes(raw)
        except OSError:
            continue
    return None


def local_probe_info() -> dict:
    return {
        "os": local_os_name(),
        "machine": local_machine_name(),
        "system": local_system_identity(),
        "instance_digest": local_instance_digest(),
        "python": platform.python_version(),
        "helper_sha256": script_sha256(),
        "tool_version": TOOL_VERSION,
        "protocol": PROTOCOL,
    }


def check_local_identity(ctx: ProfileContext, role: str, target_id: str) -> dict:
    block, ident = binding_for(ctx, role, target_id)
    actual = local_probe_info()
    verify_probe_identity(actual, ident)
    if ctx.profile["node_id"] != ("spark" if role == "spark" else "aunix"):
        raise TransferError("role", "operation is running on the wrong node role")
    return actual


def verify_probe_identity(actual: dict, expected: dict) -> None:
    if actual.get("os") != expected.get("os"):
        raise TransferError("identity", "remote OS does not match registered identity")
    if actual.get("machine") != expected.get("machine"):
        raise TransferError("identity", "remote CPU architecture does not match registered identity")
    if "system" in expected and actual.get("system") != expected.get("system"):
        raise TransferError("identity", "remote system generation does not match registered identity")
    if "instance_digest" in expected and actual.get("instance_digest") != expected.get("instance_digest"):
        raise TransferError("identity", "remote instance digest does not match registered identity")


def _which(ctx: ProfileContext, program: str) -> str | None:
    return shutil.which(program)


def _mental_alias_check(alias: str) -> None:
    validate_alias(alias)


def resolve_alias(ctx: ProfileContext, alias: str) -> dict:
    _mental_alias_check(alias)
    ssh = _which(ctx, "ssh")
    if not ssh:
        raise TransferError("preflight", "local ssh client is missing")
    args = [ssh]
    cfg = ctx.profile.get("ssh_config")
    if cfg:
        args += ["-F", cfg]
    args += ["-G", alias]
    proc = ctx.runner.run(args, timeout=ctx.deadline.timeout(10))
    if proc.returncode != 0:
        raise TransferError("alias", "local ssh cannot resolve registered alias")
    values: dict[str, str] = {}
    try:
        text = proc.stdout.decode("utf-8", "replace")
    except Exception as exc:
        raise TransferError("alias", "invalid ssh -G output") from exc
    for line in text.splitlines():
        parts = line.split(None, 1)
        if len(parts) == 2:
            key, value = parts
            if key not in values:
                values[key] = value.strip()
    for key in ("hostname", "user", "port"):
        if not values.get(key):
            raise TransferError("alias", f"ssh alias has no resolved {key}")
    try:
        port = int(values["port"])
    except ValueError as exc:
        raise TransferError("alias", "invalid resolved SSH port") from exc
    if not (1 <= port <= 65535):
        raise TransferError("alias", "invalid resolved SSH port")
    if values.get("proxyjump", "none").lower() != "none":
        raise TransferError("alias", "ProxyJump is not permitted for registered alias")
    if values.get("proxycommand", "none").lower() != "none":
        raise TransferError("alias", "ProxyCommand is not permitted for registered alias")
    if values.get("forwardagent", "no").lower() not in ("no", "false"):
        raise TransferError("alias", "agent forwarding is not permitted")
    strict = values.get("stricthostkeychecking", "").lower()
    if strict not in ("yes", "true"):
        raise TransferError("alias", "strict host key checking must be enabled")
    return values


FINGERPRINT_RE = re.compile(rb"Server host key: \S+ (SHA256:[A-Za-z0-9+/=]+)")


def _ssh_args(
    ctx: ProfileContext,
    endpoint: Endpoint,
    *,
    verbose: bool = True,
    connect_timeout: int = SSH_CONNECT_TIMEOUT,
) -> list[str]:
    ssh = _which(ctx, "ssh")
    if not ssh:
        raise TransferError("preflight", "local ssh client is missing")
    args = [ssh]
    cfg = ctx.profile.get("ssh_config")
    if cfg:
        args += ["-F", cfg]
    if verbose:
        args += ["-v"]
    args += [
        "-T",
        "-o",
        "BatchMode=yes",
        "-o",
        "StrictHostKeyChecking=yes",
        "-o",
        "ForwardAgent=no",
        "-o",
        "ClearAllForwardings=yes",
        "-o",
        f"ConnectTimeout={connect_timeout}",
        "-o",
        "ServerAliveInterval=5",
        "-o",
        "ServerAliveCountMax=2",
        endpoint.alias,
        f"{endpoint.python} -B {endpoint.helper} remote-helper",
    ]
    return args


def _fingerprints(stderr: bytes) -> list[str]:
    return [m.group(1).decode("ascii") for m in FINGERPRINT_RE.finditer(stderr)]


def _remote_call_once(
    ctx: ProfileContext,
    endpoint: Endpoint,
    envelope: dict,
    expected_fpr: str,
    stage: str,
) -> tuple[dict, str]:
    args = _ssh_args(ctx, endpoint)
    payload = compact_json_bytes(envelope)
    proc = ctx.runner.run(args, input_data=payload, timeout=ctx.deadline.timeout())
    fps = set(_fingerprints(proc.stderr))
    if len(fps) != 1:
        raise TransferError("hostkey", "could not establish one SSH server host key")
    actual_fpr = next(iter(fps))
    if actual_fpr != expected_fpr:
        raise TransferError("hostkey", "SSH server host key does not match registered identity")
    if proc.returncode != 0:
        raise TransferError(stage, f"remote helper transport failed (exit {proc.returncode})")
    if len(proc.stdout) > MAX_HELPER_RESPONSE_BYTES:
        raise TransferError("protocol", "remote helper response exceeds size limit")
    try:
        response = strict_json_bytes(proc.stdout.strip())
    except TransferError as exc:
        raise TransferError("protocol", "remote helper returned invalid JSON") from exc
    if not isinstance(response, dict):
        raise TransferError("protocol", "remote helper response is not an object")
    if response.get("protocol") != PROTOCOL:
        raise TransferError("protocol", "remote helper protocol mismatch")
    if response.get("helper_sha256") != script_sha256():
        raise TransferError("helper", "remote helper differs from this verified script")
    if response.get("ok") is not True:
        err_stage = response.get("stage", "remote")
        detail = response.get("detail", "remote helper reported failure")
        if not isinstance(err_stage, str) or not isinstance(detail, str):
            raise TransferError("protocol", "malformed remote helper error")
        raise TransferError(err_stage, detail)
    result = response.get("result")
    if not isinstance(result, dict):
        raise TransferError("protocol", "remote helper result is not an object")
    return result, actual_fpr


def remote_call(
    ctx: ProfileContext,
    endpoint: Endpoint,
    envelope: dict,
    expected_fpr: str,
    *,
    stage: str,
    mutating: bool = False,
) -> tuple[dict, str]:
    if mutating:
        _remote_call_once(
            ctx,
            endpoint,
            {"protocol": PROTOCOL, "op": "ping"},
            expected_fpr,
            "ssh",
        )
    return _remote_call_once(ctx, endpoint, envelope, expected_fpr, stage)


def probe_endpoint(
    ctx: ProfileContext,
    endpoint: Endpoint,
    expected_identity: dict,
    target_id: str,
) -> dict:
    resolved = resolve_alias(ctx, endpoint.alias)
    result, fpr = remote_call(
        ctx,
        endpoint,
        {
            "protocol": PROTOCOL,
            "op": "probe",
            "profile_path": endpoint.profile_path,
            "target_id": target_id,
        },
        expected_identity["host_key_sha256"],
        stage="preflight",
    )
    if resolved.get("stricthostkeychecking", "").lower() not in ("yes", "true"):
        raise TransferError("alias", "strict host key checking required")
    verify_probe_identity(result, expected_identity)
    if result.get("helper_sha256") != script_sha256():
        raise TransferError("helper", "remote helper differs from this verified script")
    return {"probe": result, "host_key_sha256": fpr, "resolved": resolved}


def helper_roots(profile: dict, target_id: str) -> dict:
    node_id = profile["node_id"]
    roots: dict[str, dict] = {}
    if node_id == "spark":
        for label, path in (
            ("spark.export_root", profile["spark"]["export_root"]),
            ("spark.inbox_root", profile["spark"]["inbox_root"]),
        ):
            p = Path(path)
            roots[label] = {
                "exists": p.is_dir(),
                "writable": os.access(p, os.W_OK) if p.is_dir() else False,
            }
        if "readiness_file" in profile["spark"]:
            p = Path(profile["spark"]["readiness_file"])
            roots["spark.readiness_file"] = {"exists": p.is_file()}
    elif node_id == "aunix":
        if target_id in profile["targets"]:
            t = profile["targets"][target_id]
            for label, path in (
                (f"{target_id}.scope", t["scope"]),
                (f"{target_id}.export_root", t["export_root"]),
            ):
                p = Path(path)
                roots[label] = {
                    "exists": p.is_dir(),
                    "writable": os.access(p, os.W_OK) if p.is_dir() else False,
                }
    return roots


def helper_probe(ctx: ProfileContext, envelope: dict) -> dict:
    profile_path = envelope.get("profile_path")
    target_id = validate_id(envelope.get("target_id"), "target id")
    if not isinstance(profile_path, str) or not profile_path.startswith("/"):
        raise TransferError("config", "remote profile path must be registered absolute path")
    info = local_probe_info()
    info["node_id"] = ctx.profile["node_id"]
    info["target_id"] = target_id
    info["roots"] = helper_roots(ctx.profile, target_id)
    return info


def _validate_manifest(
    manifest: object,
    *,
    expected_build_id: str | None = None,
) -> dict:
    obj = _expect_dict(manifest, "manifest", "manifest")
    _check_allowed_keys(obj, MANIFEST_KEYS, "manifest", required=MANIFEST_KEYS)
    if obj.get("schema_version") != 1 or obj.get("plan_id") != PLAN_ID:
        raise TransferError("manifest", "unsupported manifest schema or plan")
    validate_id(obj.get("build_id"), "build id")
    validate_revision(obj.get("revision"))
    validate_kind(obj.get("kind"))
    if obj.get("payload_machine") not in MACHINES:
        raise TransferError("manifest", "invalid payload machine")
    validate_abi(obj.get("abi"))
    archive = _expect_dict(obj.get("archive"), "manifest", "archive")
    if set(archive) != {"name", "bytes", "sha256"} or archive.get("name") != "payload.tar":
        raise TransferError("manifest", "invalid archive descriptor")
    if not isinstance(archive.get("bytes"), int) or isinstance(archive.get("bytes"), bool):
        raise TransferError("manifest", "invalid archive size")
    if archive["bytes"] < 0 or archive["bytes"] > MAX_ARCHIVE_BYTES:
        raise TransferError("manifest", "archive size outside allowed bounds")
    validate_sha(archive.get("sha256"), "archive")
    files = obj.get("files")
    if not isinstance(files, list) or not (1 <= len(files) <= MAX_ARCHIVE_MEMBERS):
        raise TransferError("manifest", "invalid file table size")
    seen: set[str] = set()
    seen_case: set[str] = set()
    directories_prefix: set[str] = set()
    file_collision_keys: set[str] = set()
    total = 0
    for entry in files:
        if not isinstance(entry, dict) or set(entry) != {"path", "bytes", "sha256", "executable"}:
            raise TransferError("manifest", "invalid file entry fields")
        rel = validate_rel_path(entry.get("path"))
        size = entry.get("bytes")
        if not isinstance(size, int) or isinstance(size, bool) or size < 0:
            raise TransferError("manifest", "invalid file size")
        if size > MAX_ARCHIVE_BYTES:
            raise TransferError("manifest", "file size outside allowed bounds")
        validate_sha(entry.get("sha256"), "file")
        if not isinstance(entry.get("executable"), bool):
            raise TransferError("manifest", "invalid executable flag")
        key = path_collision_key(rel)
        if rel in seen or key in seen_case or key in file_collision_keys:
            raise TransferError("manifest", "duplicate or case-colliding member path")
        parts = key.split("/")
        for index in range(1, len(parts)):
            prefix = "/".join(parts[:index])
            if prefix in seen_case:
                raise TransferError("manifest", "member path collides with a parent file")
            directories_prefix.add(prefix)
        if key in directories_prefix:
            raise TransferError("manifest", "member file collides with a directory path")
        file_collision_keys.add(key)
        seen.add(rel)
        seen_case.add(key)
        total += size
    if total > archive["bytes"] or total > MAX_ARCHIVE_BYTES:
        raise TransferError("manifest", "file table exceeds archive bounds")
    if expected_build_id is not None and obj["build_id"] != expected_build_id:
        raise TransferError("manifest", "manifest build_id mismatch")
    return obj


def _scan_source_tree(source: Path) -> list[tuple[str, Path, tuple[int, int, int, int], bool]]:
    if not source.exists() or is_link_like(source) or not source.is_dir():
        raise TransferError("source", "source must be a real directory")
    entries: list[tuple[str, Path, tuple[int, int, int, int], bool]] = []
    for root_dir, dirs, files in os.walk(source, topdown=True, followlinks=False):
        root_path = Path(root_dir)
        for name in list(dirs):
            p = root_path / name
            if is_link_like(p) or not p.is_dir():
                raise TransferError("source", "link or special directory in source")
            if name in FORBIDDEN_SOURCE_COMPONENTS or name.endswith(FORBIDDEN_SOURCE_SUFFIXES):
                raise TransferError("source", "forbidden evidence or log entry in source")
        for name in files:
            p = root_path / name
            rel = p.relative_to(source).as_posix()
            validate_rel_path(rel)
            if any(part in FORBIDDEN_SOURCE_COMPONENTS for part in rel.split("/")):
                raise TransferError("source", "forbidden control file in source")
            if name.endswith(FORBIDDEN_SOURCE_SUFFIXES):
                raise TransferError("source", "log/cache file in source")
            try:
                st = p.lstat()
            except OSError as exc:
                raise TransferError("source", "source entry vanished or is unreadable") from exc
            if stat.S_ISLNK(st.st_mode) or is_link_like(p) or not stat.S_ISREG(st.st_mode):
                raise TransferError("source", "links and special files are not allowed in source")
            sig = (int(st.st_dev), int(st.st_ino), int(st.st_size), int(st.st_mtime_ns))
            executable = bool(st.st_mode & 0o111)
            entries.append((rel, p, sig, executable))
    if not entries:
        raise TransferError("source", "source has no regular files")
    entries.sort(key=lambda item: item[0])
    seen_case: set[str] = set()
    for rel, _path, _sig, _exec in entries:
        key = path_collision_key(rel)
        if key in seen_case:
            raise TransferError("source", "case-colliding paths in source")
        seen_case.add(key)
    return entries


def _sig_now(path: Path) -> tuple[int, int, int, int]:
    try:
        st = path.lstat()
    except OSError as exc:
        raise TransferError("source", "source changed during sealing") from exc
    return (int(st.st_dev), int(st.st_ino), int(st.st_size), int(st.st_mtime_ns))


class _HashingReader:
    def __init__(self, fh) -> None:
        self.fh = fh
        self.h = hashlib.sha256()
        self.count = 0

    def read(self, size: int = -1) -> bytes:
        data = self.fh.read(size)
        if data:
            self.count += len(data)
            self.h.update(data)
        return data


def seal_source(
    source: str | Path,
    out: str | Path,
    *,
    build_id: str,
    revision: str,
    kind: str,
    payload_machine: str = "x86_64",
    abi: str | None = None,
) -> dict:
    validate_id(build_id, "build id")
    validate_revision(revision)
    validate_kind(kind)
    if payload_machine not in MACHINES:
        raise TransferError("schema", "invalid payload machine")
    if abi is None:
        if kind == "fixture":
            abi = "fixture-1"
        elif kind == "sdk-fixture":
            abi = "sdk-fixture-1"
        else:
            raise TransferError("schema", "--abi is required for this kind")
    validate_abi(abi)
    src = Path(source).resolve()
    out_abs = Path(out).resolve()
    if out_abs.name != build_id:
        raise TransferError("seal", "output directory name must equal build_id")
    if out_abs == src or src in out_abs.parents:
        raise TransferError("seal", "output must not be inside source")
    if out_abs.exists() or is_link_like(out_abs):
        raise TransferError("seal", "output already exists; refusing to overwrite a version")
    initial = _scan_source_tree(src)
    parent = out_abs.parent
    try:
        parent.mkdir(parents=True, exist_ok=True)
    except OSError as exc:
        raise TransferError("seal", "cannot create output parent") from exc
    stage = Path(tempfile.mkdtemp(prefix=f".{build_id}.seal-", dir=str(parent)))
    try:
        tar_path = stage / "payload.tar"
        files: list[dict] = []
        with tarfile.open(tar_path, mode="w", format=tarfile.PAX_FORMAT) as tf:
            for rel, path, sig, executable in initial:
                if _sig_now(path) != sig:
                    raise TransferError("source", "source changed before it was read")
                info = tarfile.TarInfo(rel)
                try:
                    fh = path.open("rb")
                except OSError as exc:
                    raise TransferError("source", "cannot read source file") from exc
                with fh:
                    pre_fstat = os.fstat(fh.fileno())
                    pre_sig = (
                        int(pre_fstat.st_dev),
                        int(pre_fstat.st_ino),
                        int(pre_fstat.st_size),
                        int(pre_fstat.st_mtime_ns),
                    )
                    if pre_sig != sig:
                        raise TransferError("source", "source changed while opening")
                    reader = _HashingReader(fh)
                    info.size = sig[2]
                    info.mtime = 0
                    info.mode = 0o755 if executable else 0o644
                    info.uid = 0
                    info.gid = 0
                    info.uname = ""
                    info.gname = ""
                    info.pax_headers = {}
                    tf.addfile(info, reader)
                    if reader.count != sig[2]:
                        raise TransferError("source", "source size changed while sealing")
                    if _sig_now(path) != sig:
                        raise TransferError("source", "source changed during sealing")
                files.append(
                    {
                        "path": rel,
                        "bytes": sig[2],
                        "sha256": reader.h.hexdigest(),
                        "executable": executable,
                    }
                )
        final_scan = _scan_source_tree(src)
        if [(r, s, e) for r, _p, s, e in final_scan] != [
            (r, s, e) for r, _p, s, e in initial
        ]:
            raise TransferError("source", "source file set changed during sealing")
        archive_bytes = tar_path.stat().st_size
        archive_sha = sha256_file(tar_path)
        manifest = {
            "schema_version": 1,
            "plan_id": PLAN_ID,
            "build_id": build_id,
            "revision": revision,
            "kind": kind,
            "payload_machine": payload_machine,
            "abi": abi,
            "archive": {
                "name": "payload.tar",
                "bytes": archive_bytes,
                "sha256": archive_sha,
            },
            "files": files,
        }
        _validate_manifest(manifest)
        manifest_bytes = json_bytes(manifest)
        manifest_sha = sha256_bytes(manifest_bytes)
        # sha256sum transfer.json is the independent producer-record digest.
        (stage / "transfer.json").write_bytes(manifest_bytes)
        try:
            os.chmod(stage / "transfer.json", 0o644)
        except OSError:
            pass
        if out_abs.exists():
            raise TransferError("seal", "output appeared concurrently")
        os.rename(stage, out_abs)
    except Exception:
        if stage.exists():
            shutil.rmtree(stage, ignore_errors=True)
        raise
    return {
        "build_id": build_id,
        "revision": revision,
        "kind": kind,
        "payload_machine": payload_machine,
        "abi": abi,
        "out": str(out_abs),
        "manifest_sha256": manifest_sha,
        "archive_sha256": archive_sha,
        "archive_bytes": archive_bytes,
        "file_count": len(files),
    }


def load_manifest_file(path: Path, expected_sha: str) -> tuple[dict, str]:
    raw = read_regular_file(path, MAX_MANIFEST_BYTES, "manifest")
    actual_sha = sha256_bytes(raw)
    if actual_sha != expected_sha:
        raise TransferError("manifest", "manifest digest does not match pinned expectation")
    manifest = _validate_manifest(strict_json_bytes(raw))
    return manifest, actual_sha


def inspect_export(
    ctx: ProfileContext,
    *,
    role: str,
    target_id: str,
    request: dict,
) -> dict:
    block, _ident = binding_for(ctx, role, target_id)
    if role == "spark" and ctx.profile["node_id"] != "spark":
        raise TransferError("role", "only the Spark producer may inspect its export")
    if role == "target" and ctx.profile["node_id"] != "aunix":
        raise TransferError("role", "only the Aunix producer may inspect its export")
    root = sender_export_dir(ctx, role, target_id, request["build_id"])
    if is_link_like(root) or not root.is_dir():
        raise TransferError("export", "export directory is missing or not a real directory")
    transfer_path = root / "transfer.json"
    archive_path = root / "payload.tar"
    manifest, actual_sha = load_manifest_file(transfer_path, request["manifest_sha256"])
    for key in ("build_id", "revision", "kind", "payload_machine", "abi"):
        if manifest[key] != request[key]:
            raise TransferError("manifest", f"manifest {key} differs from pinned request")
    target_block = ctx.profile["targets"][target_id]
    if manifest["payload_machine"] != target_block["machine"]:
        raise TransferError("manifest", "payload machine differs from declared target")
    if is_link_like(archive_path) or not archive_path.is_file():
        raise TransferError("archive", "payload archive is missing or not regular")
    actual = archive_path.stat()
    if actual.st_size != manifest["archive"]["bytes"]:
        raise TransferError("archive", "archive length differs from manifest")
    if sha256_file(archive_path) != manifest["archive"]["sha256"]:
        raise TransferError("archive", "archive SHA-256 differs from manifest")
    verify_archive(archive_path, manifest, extract_root=None)
    return {
        "build_id": manifest["build_id"],
        "manifest_sha256": actual_sha,
        "archive_sha256": manifest["archive"]["sha256"],
        "archive_bytes": manifest["archive"]["bytes"],
        "file_count": len(manifest["files"]),
        "payload_machine": manifest["payload_machine"],
        "abi": manifest["abi"],
        "kind": manifest["kind"],
        "revision": manifest["revision"],
    }


def _check_member_mode(member: tarfile.TarInfo) -> None:
    if not member.isfile() or member.islnk() or member.issym() or member.isdev() or member.isfifo():
        raise TransferError("archive", "archive contains a non-regular member")
    if member.mode & 0o7000:
        raise TransferError("archive", "special permission bits are not allowed in archive")


def verify_archive(
    archive_path: Path, manifest: dict, extract_root: Path | None
) -> list[dict]:
    expected = {e["path"]: e for e in manifest["files"]}
    expected_order = [e["path"] for e in manifest["files"]]
    seen: set[str] = set()
    seen_ci: set[str] = set()
    try:
        with tarfile.open(archive_path, mode="r:") as tf:
            members = tf.getmembers()
            tar_offset = int(tf.offset)
            if len(members) != len(expected):
                raise TransferError("archive", "archive member count differs from manifest")
            for member in members:
                _check_member_mode(member)
                rel = validate_rel_path(member.name, "archive member path")
                if rel not in expected:
                    raise TransferError("archive", "archive contains an extra member")
                if rel in seen or path_collision_key(rel) in seen_ci:
                    raise TransferError("archive", "duplicate or case-colliding archive member")
                seen.add(rel)
                seen_ci.add(path_collision_key(rel))
                entry = expected[rel]
                if member.size != entry["bytes"]:
                    raise TransferError("archive", "archive member size differs from manifest")
                if bool(member.mode & 0o111) != entry["executable"]:
                    raise TransferError("archive", "archive executable flag differs from manifest")
                if extract_root is not None:
                    dest = extract_root / rel
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    if is_link_like(dest) or dest.exists():
                        raise TransferError("extract", "extraction target already exists")
                if extract_root is None:
                    fh = tf.extractfile(member)
                    if fh is None:
                        raise TransferError("archive", "cannot read archive member")
                    with fh:
                        h = hashlib.sha256()
                        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
                            h.update(chunk)
                    if h.hexdigest() != entry["sha256"]:
                        raise TransferError("archive", "archive member digest differs from manifest")
                else:
                    fh = tf.extractfile(member)
                    if fh is None:
                        raise TransferError("archive", "cannot read archive member")
                    dest = extract_root / rel
                    flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL
                    if hasattr(os, "O_BINARY"):
                        flags |= os.O_BINARY
                    try:
                        fd = os.open(str(dest), flags, 0o600)
                    except OSError as exc:
                        raise TransferError("extract", "cannot create extracted file") from exc
                    h = hashlib.sha256()
                    written = 0
                    with os.fdopen(fd, "wb") as out_fh, fh:
                        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
                            written += len(chunk)
                            h.update(chunk)
                            out_fh.write(chunk)
                        out_fh.flush()
                    if written != entry["bytes"] or h.hexdigest() != entry["sha256"]:
                        raise TransferError("extract", "extracted member differs from manifest")
                    try:
                        os.chmod(dest, 0o755 if entry["executable"] else 0o644)
                    except OSError as exc:
                        raise TransferError("extract", "cannot set ordinary file mode") from exc
            if [m.name for m in members] != expected_order:
                raise TransferError("archive", "archive member order differs from manifest")
        with archive_path.open("rb") as raw_archive:
            raw_archive.seek(tar_offset)
            trailing = raw_archive.read()
        if any(trailing):
            raise TransferError("archive", "non-zero trailing bytes after tar end markers")
    except tarfile.TarError as exc:
        raise TransferError("archive", "invalid tar archive") from exc
    if seen != set(expected):
        raise TransferError("archive", "archive is missing manifest members")
    return manifest["files"]


def default_request_abi(kind: str) -> str | None:
    if kind == "fixture":
        return "fixture-1"
    if kind == "sdk-fixture":
        return "sdk-fixture-1"
    return None


def _request_core(fields: dict) -> dict:
    return {k: v for k, v in fields.items() if k != "request_id"}


def make_request(
    ctx: ProfileContext,
    *,
    target_id: str,
    build_id: str,
    kind: str,
    revision: str,
    manifest_sha256: str,
    run_id: str,
    direction: str = "spark-to-aunix",
    route: str | None = None,
    payload_machine: str = "x86_64",
    abi: str | None = None,
    expect_value: str | None = None,
) -> dict:
    validate_id(target_id, "target id")
    block, _ident = binding_for(ctx, "target", target_id)
    validate_id(build_id, "build id")
    validate_id(run_id, "run id")
    validate_kind(kind)
    if kind in ("fixture", "sdk-fixture") and expect_value is None:
        raise TransferError("request", "--expect-value is required for fixture requests")
    validate_revision(revision)
    validate_sha(manifest_sha256, "manifest")
    if payload_machine not in MACHINES:
        raise TransferError("schema", "invalid payload machine")
    if payload_machine != block["machine"]:
        raise TransferError("request", "payload machine differs from selected target")
    if abi is None:
        abi = default_request_abi(kind)
        if abi is None:
            raise TransferError("schema", "--abi is required for this kind")
    validate_abi(abi)
    direction = direction if isinstance(direction, str) else ""
    if direction not in DIRECTIONS:
        raise TransferError("request", "invalid direction")
    node = ctx.profile["node_id"]
    if direction == "spark-to-aunix":
        if route == "dev-tunnel":
            if node != "spark":
                raise TransferError("role", "development requests must be issued on Spark")
            purpose = "development"
        elif route is None:
            if node != "windows":
                raise TransferError("role", "formal delivery requests must be issued on Windows")
            purpose = "delivery"
        else:
            raise TransferError("request", "invalid route for forward request")
    else:
        if route is not None:
            raise TransferError("request", "SDK return requests do not bind a transport route")
        if node != "aunix":
            raise TransferError("role", "SDK return requests must be issued on Aunix")
        if not kind.startswith("sdk"):
            raise TransferError("request", "reverse direction is only for approved SDK material")
        purpose = "sdk-return"
    if kind.startswith("sdk") and direction != "aunix-to-spark":
        raise TransferError("request", "SDK material is only allowed on the reverse direction")
    expected: dict | None = None
    if expect_value is not None:
        if not isinstance(expect_value, str) or not expect_value or len(expect_value) > 128:
            raise TransferError("request", "invalid expected fixture value")
        if any(ord(ch) < 32 for ch in expect_value):
            raise TransferError("request", "invalid expected fixture value")
        expected = {"fixture_value": expect_value}
    core = {
        "schema_version": 1,
        "plan_id": PLAN_ID,
        "purpose": purpose,
        "direction": direction,
        "target_id": target_id,
        "run_id": run_id,
        "build_id": build_id,
        "kind": kind,
        "revision": revision,
        "manifest_sha256": manifest_sha256,
        "payload_machine": payload_machine,
        "abi": abi,
        "route": route,
        "expected": expected,
    }
    request = dict(core)
    request["request_id"] = "req-" + sha256_bytes(compact_json_bytes(_request_core(core)))[:24]
    return validate_request_obj(request)


def validate_request_obj(request: object) -> dict:
    obj = _expect_dict(request, "request", "request")
    _check_allowed_keys(obj, REQUEST_KEYS, "request", required=REQUEST_KEYS)
    if obj.get("schema_version") != 1 or obj.get("plan_id") != PLAN_ID:
        raise TransferError("request", "unsupported request schema or plan")
    if not isinstance(obj.get("request_id"), str) or not REQUEST_ID_RE.fullmatch(obj["request_id"]):
        raise TransferError("request", "invalid request_id")
    validate_id(obj.get("target_id"), "request target id")
    validate_id(obj.get("run_id"), "run_id")
    validate_id(obj.get("build_id"), "build_id")
    validate_kind(obj.get("kind"))
    validate_revision(obj.get("revision"))
    validate_sha(obj.get("manifest_sha256"), "manifest")
    if obj.get("payload_machine") not in MACHINES:
        raise TransferError("request", "invalid payload machine")
    validate_abi(obj.get("abi"))
    if obj.get("direction") not in DIRECTIONS:
        raise TransferError("request", "invalid direction")
    if obj.get("purpose") not in PURPOSES:
        raise TransferError("request", "invalid purpose")
    route = obj.get("route")
    if obj["direction"] == "spark-to-aunix":
        if obj["purpose"] == "development":
            if route != "dev-tunnel":
                raise TransferError("request", "development request must bind dev-tunnel")
        elif obj["purpose"] == "delivery":
            if route is not None:
                raise TransferError("request", "formal delivery route is chosen per attempt")
        else:
            raise TransferError("request", "direction and purpose differ")
    else:
        if obj["purpose"] != "sdk-return" or route is not None:
            raise TransferError("request", "reverse request has wrong purpose or route")
        if not obj["kind"].startswith("sdk"):
            raise TransferError("request", "reverse direction is only for SDK material")
    if obj["kind"].startswith("sdk") and obj["direction"] != "aunix-to-spark":
        raise TransferError("request", "SDK material is only allowed on the reverse direction")
    exp = obj.get("expected")
    if exp is not None:
        if not isinstance(exp, dict) or set(exp) != {"fixture_value"}:
            raise TransferError("request", "invalid expected-value object")
        val = exp.get("fixture_value")
        if not isinstance(val, str) or not val or len(val) > 128 or any(ord(ch) < 32 for ch in val):
            raise TransferError("request", "invalid expected fixture value")
    recomputed = "req-" + sha256_bytes(compact_json_bytes(_request_core(obj)))[:24]
    if obj["request_id"] != recomputed:
        raise TransferError("request", "request_id does not bind request contents")
    return obj


def request_sidecar(path: Path) -> Path:
    return Path(str(path) + ".sha256")


def write_request_file(request: dict, out: str | Path) -> dict:
    request = validate_request_obj(request)
    path = Path(out)
    if path.exists() or is_link_like(path) or request_sidecar(path).exists():
        raise TransferError("request", "request output already exists")
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
    except OSError as exc:
        raise TransferError("request", "cannot create request parent") from exc
    data = json_bytes(request)
    sidecar_data = f"{sha256_bytes(data)}  {path.name}\n".encode("utf-8")
    write_exclusive(path, data, 0o600)
    try:
        write_exclusive(request_sidecar(path), sidecar_data, 0o600)
    except Exception:
        try:
            path.unlink()
        except OSError:
            pass
        raise
    return {
        "request_id": request["request_id"],
        "request_sha256": sha256_bytes(data),
        "out": str(path.resolve()),
        "sidecar": str(request_sidecar(path).resolve()),
    }


def load_request_file(path: str | Path) -> tuple[bytes, dict, str]:
    p = Path(path)
    data = read_regular_file(p, MAX_REQUEST_BYTES, "request")
    side = read_regular_file(request_sidecar(p), 256, "request")
    try:
        text = side.decode("utf-8").strip()
        parts = text.split()
        expected = parts[0] if parts else ""
    except (UnicodeDecodeError, ValueError) as exc:
        raise TransferError("request_digest", "invalid request digest sidecar") from exc
    actual = sha256_bytes(data)
    if expected != actual:
        raise TransferError("request_digest", "request digest differs from its sidecar")
    req = validate_request_obj(strict_json_bytes(data))
    return data, req, actual


def validate_request_for_profile(
    ctx: ProfileContext,
    request: dict,
    target_id: str,
    *,
    purpose: str,
    route: str | None,
    role: str,
) -> None:
    if target_id not in ctx.profile["targets"]:
        raise TransferError("target", "selected target is not registered")
    if request["target_id"] != target_id:
        raise TransferError("request", "request target differs from selected target")
    target = ctx.profile["targets"][target_id]
    if request["payload_machine"] != target["machine"]:
        raise TransferError("request", "payload machine differs from target registration")
    if request["purpose"] != purpose:
        raise TransferError("request", "request purpose is not allowed for this operation")
    if request["direction"] != ("spark-to-aunix" if role == "target" else "aunix-to-spark"):
        raise TransferError("request", "request direction is not allowed for this operation")
    if request["route"] != (route if purpose == "development" else None):
        raise TransferError("request", "request route does not bind this operation")


def validate_receipt(
    raw: bytes,
    request: dict,
    request_sha: str,
    *,
    expected_receiver: dict,
    expected_attempt: str | None = None,
) -> tuple[dict, str]:
    obj = strict_json_bytes(raw)
    receipt = _expect_dict(obj, "receipt", "receipt")
    _check_allowed_keys(receipt, RECEIPT_KEYS, "receipt", required=RECEIPT_KEYS)
    if receipt.get("schema_version") != 1 or receipt.get("plan_id") != PLAN_ID:
        raise TransferError("receipt", "unsupported receipt schema or plan")
    if receipt.get("status") != "accepted":
        raise TransferError("receipt", "candidate is not in accepted state")
    for key in ("build_id", "revision", "kind", "direction", "target_id", "run_id",
                "manifest_sha256", "payload_machine", "abi"):
        if receipt.get(key) != request[key]:
            raise TransferError("receipt", f"receipt {key} differs from pinned request")
    if receipt.get("request_id") != request["request_id"] or receipt.get("request_sha256") != request_sha:
        raise TransferError("receipt", "receipt does not bind this request")
    validate_id(receipt.get("attempt_id"), "receipt attempt id")
    if expected_attempt is not None and receipt["attempt_id"] != expected_attempt:
        raise TransferError("receipt", "receipt attempt id differs")
    validate_abi(receipt.get("abi"))
    validate_sha(receipt.get("archive_sha256"), "receipt archive")
    validate_sha(receipt.get("manifest_sha256"), "receipt manifest")
    for key in ("archive_bytes", "transferred_bytes"):
        if not isinstance(receipt.get(key), int) or isinstance(receipt.get(key), bool) or receipt[key] < 0:
            raise TransferError("receipt", f"invalid numeric field {key}")
    if receipt["transferred_bytes"] < receipt["archive_bytes"]:
        raise TransferError("receipt", "transferred byte count is below archive length")
    if receipt.get("payload_path") != "payload":
        raise TransferError("receipt", "invalid payload_path")
    if not isinstance(receipt.get("files"), list):
        raise TransferError("receipt", "invalid receipt file table")
    for key in ("started_at", "verified_at", "finished_at"):
        if not isinstance(receipt.get(key), str) or not receipt[key]:
            raise TransferError("receipt", f"invalid {key}")
    if receipt.get("failure_stage") is not None:
        raise TransferError("receipt", "accepted receipt carries a failure stage")
    recv = _expect_dict(receipt.get("receiver"), "receipt", "receiver")
    receiver_keys = {"os", "machine", "host_key_sha256", "identity_ref", "system", "instance_digest"}
    if set(recv) - receiver_keys:
        raise TransferError("receipt", "receiver identity has unknown fields")
    for key in ("os", "machine", "host_key_sha256", "identity_ref"):
        if recv.get(key) != expected_receiver.get(key):
            raise TransferError("receipt", f"receiver {key} differs from expected identity")
    for key in ("system", "instance_digest"):
        if key in expected_receiver and recv.get(key) != expected_receiver[key]:
            raise TransferError("receipt", f"receiver {key} differs from expected identity")
    route = receipt.get("route")
    initiator = receipt.get("initiator")
    if request["direction"] == "spark-to-aunix":
        if request["purpose"] == "development":
            allowed = {("dev-tunnel", "spark")}
        else:
            allowed = {("pull", "aunix"), ("relay", "windows")}
    else:
        allowed = {("direct", "aunix"), ("relay", "windows")}
    if (route, initiator) not in allowed:
        raise TransferError("receipt", "receipt route/initiator is not allowed for request")
    return receipt, sha256_bytes(raw)


def _read_result_summary(
    result_path: Path,
    request: dict,
    request_sha: str,
    receipt_sha: str,
    expected_value_sha: str | None = None,
) -> dict:
    raw = read_regular_file(result_path, MAX_RESULT_FILE_BYTES, "result")
    obj = strict_json_bytes(raw)
    result = _expect_dict(obj, "result", "result")
    required = set(RESULT_IDENTITY_KEYS) | {"failure_reason"}
    missing = required - set(result)
    if missing:
        raise TransferError("result_invalid", f"missing result fields: {sorted(missing)}")
    if result.get("schema_version") != 1 or result.get("plan_id") != PLAN_ID:
        raise TransferError("result_invalid", "unsupported result schema or plan")
    for key in (
        "kind",
        "request_id",
        "request_sha256",
        "receipt_sha256",
        "run_id",
        "build_id",
        "target_id",
        "direction",
    ):
        expected = "fixture-consumer" if key == "kind" else (
            receipt_sha if key == "receipt_sha256" else (
                request_sha if key == "request_sha256" else request[key]
            )
        )
        if result.get(key) != expected:
            raise TransferError("result_binding", f"result {key} does not bind request/receipt")
    exit_code = result.get("exit_code")
    if not isinstance(exit_code, int) or isinstance(exit_code, bool):
        raise TransferError("result_invalid", "result exit_code must be integer")
    status = result.get("status")
    if status not in ("passed", "failed", "internal_error"):
        raise TransferError("result_invalid", "unknown consumer result status")
    if status == "passed" and exit_code != 0:
        raise TransferError("result_invalid", "passed result has nonzero exit_code")
    if status != "passed" and exit_code == 0:
        raise TransferError("result_invalid", "non-passing result has zero exit_code")
    for key in ("expected_value", "observed_value", "value_file_sha256", "stdout_sha256", "stderr_sha256"):
        if key not in result:
            raise TransferError("result_invalid", f"missing result field {key}")
    validate_sha(result.get("value_file_sha256"), "observed value")
    validate_sha(result.get("stdout_sha256"), "stdout")
    validate_sha(result.get("stderr_sha256"), "stderr")
    if result.get("expected_value") != (request.get("expected") or {}).get("fixture_value"):
        raise TransferError("result_binding", "result expected_value differs from pinned request")
    if expected_value_sha is not None and status != "internal_error":
        if result.get("value_file_sha256") != expected_value_sha:
            raise TransferError(
                "result_binding", "result value_file_sha256 differs from accepted payload"
            )
    if status == "passed" and result.get("observed_value") != result.get("expected_value"):
        raise TransferError("result_invalid", "passed result observed value differs from expectation")
    return {
        "result": result,
        "result_sha256": sha256_bytes(raw),
        "exit_code": exit_code,
        "status": status,
    }


def _result_artifacts(
    round_dir: Path,
    request: dict,
    receipt_sha: str,
    request_sha: str,
    expected_value_sha: str | None = None,
) -> dict:
    result_dir = round_dir / "results" / request["build_id"]
    if is_link_like(result_dir):
        raise TransferError("result_invalid", "result directory is a link")
    if not result_dir.exists():
        return {"present": False, "files": [], "state": "accepted_not_run"}
    if not result_dir.is_dir():
        raise TransferError("result_invalid", "result path is not a directory")
    present_names: list[str] = []
    for name in ALLOWED_RESULT_FILES:
        p = result_dir / name
        if p.exists() or is_link_like(p):
            try:
                raw = read_regular_file(p, MAX_RESULT_FILE_BYTES, "result")
            except TransferError as exc:
                return {
                    "present": True,
                    "files": present_names + [name],
                    "state": "result_invalid",
                    "failure_reason": exc.detail,
                }
            present_names.append(name)
    if "result.json" not in present_names:
        if present_names:
            return {
                "present": True,
                "files": present_names,
                "state": "result_invalid",
                "reason": "result.json missing",
            }
        return {"present": False, "files": [], "state": "accepted_not_run"}
    try:
        info = _read_result_summary(
            result_dir / "result.json", request, request_sha, receipt_sha,
            expected_value_sha=expected_value_sha,
        )
    except TransferError as exc:
        result_sha: str | None = None
        parsed: dict = {}
        try:
            raw_result = read_regular_file(
                result_dir / "result.json", MAX_RESULT_FILE_BYTES, "result"
            )
            result_sha = sha256_bytes(raw_result)
            try:
                parsed = _expect_dict(strict_json_bytes(raw_result), "result", "result")
            except TransferError:
                parsed = {}
        except TransferError:
            try:
                result_sha = sha256_file(result_dir / "result.json")
            except OSError:
                result_sha = None
        return {
            "present": True,
            "files": present_names,
            "state": "result_invalid",
            "failure_reason": exc.detail,
            "result_sha256": result_sha,
            "exit_code": parsed.get("exit_code"),
            "consumer_status": parsed.get("status"),
            "expected_value": parsed.get("expected_value"),
            "observed_value": parsed.get("observed_value"),
        }
    result = info["result"]
    if info["status"] == "passed" and info["exit_code"] == 0:
        state = "business_pass"
    elif info["status"] == "internal_error":
        state = "internal_failure"
    else:
        state = "business_fail"
    return {
        "present": True,
        "files": present_names,
        "state": state,
        "result_sha256": info["result_sha256"],
        "exit_code": info["exit_code"],
        "consumer_status": info["status"],
        "expected_value": result.get("expected_value"),
        "observed_value": result.get("observed_value"),
        "failure_reason": result.get("failure_reason"),
    }


def _ensure_real_dir(path: Path, stage: str) -> None:
    if path.exists() or is_link_like(path):
        if is_link_like(path) or not path.is_dir():
            raise TransferError(stage, "registered directory path is not a real directory")
        return
    try:
        path.mkdir(parents=True, exist_ok=True)
    except OSError as exc:
        raise TransferError(stage, "cannot create registered directory") from exc


def _receiver_root_path(ctx: ProfileContext, request: dict) -> Path:
    if request["direction"] == "spark-to-aunix":
        return Path(ctx.profile["targets"][request["target_id"]]["scope"])
    return Path(ctx.profile["spark"]["inbox_root"])


def _tree_parts(root: Path, target: Path, stage: str) -> list[Path]:
    root = Path(root)
    target = Path(target)
    if is_link_like(root) or not root.is_dir():
        raise TransferError(stage, "registered receiver root is missing or not a real directory")
    try:
        rel = target.relative_to(root)
    except ValueError as exc:
        raise TransferError(stage, "receiver path escapes registered root") from exc
    paths: list[Path] = []
    current = root
    for part in rel.parts:
        if part in ("", ".", ".."):
            raise TransferError(stage, "invalid receiver path component")
        current = current / part
        paths.append(current)
    return paths


def _ensure_real_tree(root: Path, target: Path, stage: str) -> None:
    for current in _tree_parts(root, target, stage):
        if is_link_like(current):
            raise TransferError(stage, "registered path contains a link")
        if current.exists():
            if not current.is_dir():
                raise TransferError(stage, "registered path component is not a directory")
            continue
        try:
            current.mkdir(mode=0o700)
        except FileExistsError:
            pass
        except OSError as exc:
            raise TransferError(stage, "cannot create registered directory") from exc
        if is_link_like(current) or not current.is_dir():
            raise TransferError(stage, "registered path became an invalid directory")


def _assert_real_tree(root: Path, target: Path, stage: str) -> None:
    for current in _tree_parts(root, target, stage):
        if is_link_like(current) or not current.exists() or not current.is_dir():
            raise TransferError(stage, "registered path component is missing or invalid")


def _assert_real_existing_prefix(root: Path, target: Path, stage: str) -> None:
    for current in _tree_parts(root, target, stage):
        if is_link_like(current):
            raise TransferError(stage, "registered path contains a link")
        if not current.exists():
            break
        if not current.is_dir():
            raise TransferError(stage, "registered path component is not a directory")


def _round_dir_local(ctx: ProfileContext, request: dict, role: str) -> Path:
    return receiver_round_dir(ctx, request)


def _receiver_descriptor(ctx: ProfileContext, role: str, target_id: str) -> dict:
    block, ident = binding_for(ctx, role, target_id)
    actual = local_probe_info()
    verify_probe_identity(actual, ident)
    return {
        "identity_ref": block["identity_ref"],
        "os": ident["os"],
        "machine": ident["machine"],
        "host_key_sha256": ident["host_key_sha256"],
        "system": actual.get("system"),
        "instance_digest": actual.get("instance_digest"),
    }


def _receiver_expected(ctx: ProfileContext, role: str, target_id: str) -> dict:
    block, ident = binding_for(ctx, role, target_id)
    expected = {
        "identity_ref": block["identity_ref"],
        "os": ident["os"],
        "machine": ident["machine"],
        "host_key_sha256": ident["host_key_sha256"],
    }
    for key in ("system", "instance_digest"):
        if key in ident:
            expected[key] = ident[key]
    return expected


def _validate_receipt_file_table(files: object) -> list[dict]:
    if not isinstance(files, list) or not (1 <= len(files) <= MAX_ARCHIVE_MEMBERS):
        raise TransferError("receipt", "invalid receipt file table")
    seen: set[str] = set()
    seen_ci: set[str] = set()
    dirs: set[str] = set()
    clean: list[dict] = []
    total = 0
    for entry in files:
        if not isinstance(entry, dict) or set(entry) != {"path", "bytes", "sha256", "executable"}:
            raise TransferError("receipt", "invalid receipt file entry")
        rel = validate_rel_path(entry.get("path"))
        size = entry.get("bytes")
        if not isinstance(size, int) or isinstance(size, bool) or size < 0 or size > MAX_ARCHIVE_BYTES:
            raise TransferError("receipt", "invalid receipt file size")
        validate_sha(entry.get("sha256"), "receipt file")
        if not isinstance(entry.get("executable"), bool):
            raise TransferError("receipt", "invalid receipt executable flag")
        key = path_collision_key(rel)
        if rel in seen or key in seen_ci:
            raise TransferError("receipt", "duplicate receipt member")
        parts = key.split("/")
        for index in range(1, len(parts)):
            prefix = "/".join(parts[:index])
            if prefix in seen_ci:
                raise TransferError("receipt", "receipt path collides with parent file")
            dirs.add(prefix)
        if key in dirs:
            raise TransferError("receipt", "receipt file collides with directory path")
        seen.add(rel)
        seen_ci.add(key)
        total += size
        clean.append(dict(entry))
    if total > MAX_ARCHIVE_BYTES:
        raise TransferError("receipt", "receipt file table exceeds allowed bytes")
    return clean


def _validate_receipt_files_against_archive(receipt: dict) -> list[dict]:
    files = _validate_receipt_file_table(receipt.get("files"))
    total = sum(e["bytes"] for e in files)
    if total > receipt["archive_bytes"]:
        raise TransferError("receipt", "receipt file table exceeds archive size")
    return files


def _payload_verify_tree(payload_root: Path, files: list[dict]) -> None:
    if is_link_like(payload_root) or not payload_root.is_dir():
        raise TransferError("accepted_payload", "accepted payload directory is missing or invalid")
    expected = {e["path"]: e for e in files}
    expected_dirs: set[str] = set()
    for rel in expected:
        parts = rel.split("/")
        for index in range(1, len(parts)):
            expected_dirs.add("/".join(parts[:index]))
    actual_files: set[str] = set()
    for root_dir, dirs, names in os.walk(payload_root, topdown=True, followlinks=False):
        root_path = Path(root_dir)
        for d in dirs:
            p = root_path / d
            if is_link_like(p) or not p.is_dir():
                raise TransferError("accepted_payload", "link in accepted payload")
            rel_d = p.relative_to(payload_root).as_posix()
            if rel_d not in expected_dirs:
                raise TransferError("accepted_payload", "extra directory in accepted payload")
        for name in names:
            p = root_path / name
            rel = p.relative_to(payload_root).as_posix()
            if rel not in expected:
                raise TransferError("accepted_payload", "extra file in accepted payload")
            st = p.lstat()
            if stat.S_ISLNK(st.st_mode) or is_link_like(p) or not stat.S_ISREG(st.st_mode):
                raise TransferError("accepted_payload", "non-regular member in accepted payload")
            entry = expected[rel]
            if st.st_size != entry["bytes"] or sha256_file(p) != entry["sha256"]:
                raise TransferError("accepted_payload", "accepted member digest differs from receipt")
            if os.name != "nt" and bool(st.st_mode & 0o111) != entry["executable"]:
                raise TransferError("accepted_payload", "accepted executable flag differs from receipt")
            actual_files.add(rel)
    if actual_files != set(expected):
        raise TransferError("accepted_payload", "accepted payload is missing files")


def _read_accepted_receipt(
    ctx: ProfileContext,
    request: dict,
    request_sha: str,
    role: str,
    target_id: str,
    *,
    verify_payload: bool,
) -> dict | None:
    round_dir = _round_dir_local(ctx, request, role)
    accepted = round_dir / "accepted" / request["build_id"]
    if not accepted.exists():
        if is_link_like(accepted):
            raise TransferError("accepted", "accepted path is a link")
        return None
    if is_link_like(accepted) or not accepted.is_dir():
        raise TransferError("accepted", "accepted candidate is not a real directory")
    receipt_raw = read_regular_file(accepted / "receipt.json", MAX_MANIFEST_BYTES, "receipt")
    receipt, receipt_sha = validate_receipt(
        receipt_raw,
        request,
        request_sha,
        expected_receiver=_receiver_expected(ctx, role, target_id),
    )
    files = _validate_receipt_files_against_archive(receipt)
    if verify_payload:
        _payload_verify_tree(accepted / "payload", files)
    summary = receipt_summary(receipt, receipt_sha)
    summary["state"] = "already_accepted"
    return summary


def receipt_summary(receipt: dict, receipt_sha: str) -> dict:
    summary = {k: v for k, v in receipt.items() if k != "files"}
    summary["file_count"] = len(receipt.get("files", []))
    summary["receipt_sha256"] = receipt_sha
    value_entry = next(
        (e for e in receipt.get("files", []) if e.get("path") == "value.txt"), None
    )
    if value_entry is not None:
        summary["payload_value_file_sha256"] = value_entry["sha256"]
    return summary


def _failure_record(
    ctx: ProfileContext,
    round_dir: Path,
    request: dict,
    request_sha: str,
    attempt_id: str,
    route: str,
    stage: str,
    detail: str,
) -> None:
    failures_dir = round_dir / "failures"
    try:
        _ensure_real_tree(_receiver_root_path(ctx, request), failures_dir, "failure")
        record = {
            "schema_version": 1,
            "plan_id": PLAN_ID,
            "request_id": request["request_id"],
            "request_sha256": request_sha,
            "build_id": request["build_id"],
            "run_id": request["run_id"],
            "target_id": request["target_id"],
            "direction": request["direction"],
            "attempt_id": attempt_id,
            "route": route,
            "stage": stage,
            "detail": detail[:500],
            "recorded_at": utc_now(),
        }
        write_exclusive(failures_dir / f"{attempt_id}.json", json_bytes(record), 0o600)
    except (TransferError, OSError):
        # Preserve the first failure record and the original validation error.
        pass


class _ExclusiveFileLock:
    def __init__(self, path: Path, wait_seconds: float = 5.0) -> None:
        self.path = path
        self.wait_seconds = wait_seconds
        self.held = False

    def __enter__(self) -> "_ExclusiveFileLock":
        until = time.monotonic() + self.wait_seconds
        while True:
            try:
                fd = os.open(
                    str(self.path),
                    os.O_WRONLY | os.O_CREAT | os.O_EXCL,
                    0o600,
                )
            except FileExistsError:
                if time.monotonic() >= until:
                    raise TransferError("lock", "another receiver commit holds the round lock")
                time.sleep(0.05)
                continue
            except OSError as exc:
                raise TransferError("lock", "cannot create receiver round lock") from exc
            try:
                os.write(
                    fd,
                    compact_json_bytes(
                        {"pid": os.getpid(), "acquired_at": utc_now(), "host": socket_hostname()}
                    ),
                )
            finally:
                os.close(fd)
            self.held = True
            return self

    def __exit__(self, exc_type, exc, tb) -> None:
        if self.held:
            try:
                self.path.unlink()
            except FileNotFoundError:
                pass
            self.held = False


def socket_hostname() -> str:
    import socket

    return socket.gethostname()


def _verify_marker_against(
    marker: dict,
    request: dict,
    request_sha: str,
    attempt_id: str,
    route: str,
    role: str,
    target_id: str,
) -> None:
    required = {
        "schema_version",
        "plan_id",
        "request_id",
        "request_sha256",
        "build_id",
        "run_id",
        "target_id",
        "direction",
        "attempt_id",
        "route",
        "initiator",
        "prepared_at",
        "receiver_role",
    }
    if set(marker) != required:
        raise TransferError("incoming", "staging marker has unexpected fields")
    if marker.get("schema_version") != 1 or marker.get("plan_id") != PLAN_ID:
        raise TransferError("incoming", "staging marker schema mismatch")
    for key in ("request_id", "request_sha256", "build_id", "run_id", "target_id", "direction"):
        expected = request_sha if key == "request_sha256" else request[key]
        if marker.get(key) != expected:
            raise TransferError("incoming", "staging marker does not bind this request")
    if marker.get("attempt_id") != attempt_id or marker.get("receiver_role") != role:
        raise TransferError("incoming", "staging attempt or receiver role mismatch")
    if marker.get("target_id") != target_id:
        raise TransferError("incoming", "staging target mismatch")
    if marker.get("route") != route:
        raise TransferError("incoming", "staging route mismatch")
    if marker.get("initiator") not in allowed_initiators(role, route):
        raise TransferError("incoming", "staging initiator is not allowed for route")
    if not isinstance(marker.get("prepared_at"), str) or not marker["prepared_at"]:
        raise TransferError("incoming", "invalid staging start timestamp")


def allowed_initiators(role: str, route: str) -> set[str]:
    if role == "target":
        return {
            "pull": {"aunix"},
            "relay": {"windows"},
            "dev-tunnel": {"spark"},
        }.get(route, set())
    if role == "spark":
        return {"direct": {"aunix"}, "relay": {"windows"}}.get(route, set())
    return set()


def validate_receiver_request(
    ctx: ProfileContext,
    request: dict,
    *,
    target_id: str,
    role: str,
    route: str,
) -> None:
    if target_id not in ctx.profile["targets"]:
        raise TransferError("target", "selected target is not registered here")
    target = ctx.profile["targets"][target_id]
    validate_request_for_profile(
        ctx,
        request,
        target_id,
        purpose=request["purpose"],
        route=route,
        role="target" if request["direction"] == "spark-to-aunix" else "spark",
    )
    if request["payload_machine"] != target["machine"]:
        raise TransferError("request", "payload machine does not match selected guest")
    if role == "target":
        if ctx.profile["node_id"] != "aunix":
            raise TransferError("role", "target receiver helper must run on Aunix")
        if request["direction"] != "spark-to-aunix":
            raise TransferError("request", "target receiver accepts only forward delivery")
        if request["purpose"] == "delivery":
            if route not in ("pull", "relay"):
                raise TransferError("request", "formal forward receiver route is invalid")
        elif request["purpose"] == "development":
            if route != "dev-tunnel":
                raise TransferError("request", "development receiver route must be dev-tunnel")
        else:
            raise TransferError("request", "target receiver refuses this purpose")
    elif role == "spark":
        if ctx.profile["node_id"] != "spark":
            raise TransferError("role", "inbox receiver helper must run on Spark")
        if request["direction"] != "aunix-to-spark" or request["purpose"] != "sdk-return":
            raise TransferError("request", "inbox receiver accepts only SDK return")
        if route not in ("direct", "relay"):
            raise TransferError("request", "inbox receiver route is invalid")
    else:
        raise TransferError("request", "unknown receiver role")


def prepare_incoming_local(
    ctx: ProfileContext,
    request: dict,
    request_sha: str,
    *,
    target_id: str,
    role: str,
    route: str,
    attempt_id: str,
    initiator: str,
) -> dict:
    validate_id(attempt_id, "attempt id")
    validate_receiver_request(ctx, request, target_id=target_id, role=role, route=route)
    if initiator not in allowed_initiators(role, route):
        raise TransferError("request", "initiator is not allowed for this route")
    _check_local_identity_for_role(ctx, role, target_id)
    root = _receiver_root_path(ctx, request)
    if is_link_like(root) or not root.is_dir() or not os.access(root, os.W_OK):
        raise TransferError("preflight", "registered receiver root is missing or not writable")
    round_dir = _round_dir_local(ctx, request, role)
    _assert_real_existing_prefix(root, round_dir, "incoming")
    _assert_real_existing_prefix(root, round_dir / "accepted", "incoming")
    already = _read_accepted_receipt(
        ctx, request, request_sha, role, target_id, verify_payload=True
    )
    if already is not None:
        return already
    incoming_dir = round_dir / "incoming"
    _ensure_real_tree(root, incoming_dir, "incoming")
    attempt_dir = incoming_dir / attempt_id
    if attempt_dir.exists() or is_link_like(attempt_dir):
        raise TransferError("incoming", "attempt staging directory already exists")
    try:
        os.mkdir(attempt_dir, 0o700)
        try:
            os.chmod(attempt_dir, 0o700)
        except OSError:
            pass
    except OSError as exc:
        raise TransferError("incoming", "cannot create exclusive attempt staging") from exc
    marker = {
        "schema_version": 1,
        "plan_id": PLAN_ID,
        "request_id": request["request_id"],
        "request_sha256": request_sha,
        "build_id": request["build_id"],
        "run_id": request["run_id"],
        "target_id": target_id,
        "direction": request["direction"],
        "attempt_id": attempt_id,
        "route": route,
        "initiator": initiator,
        "prepared_at": utc_now(),
        "receiver_role": role,
    }
    try:
        write_exclusive(attempt_dir / ".attempt.json", json_bytes(marker), 0o600)
    except Exception:
        shutil.rmtree(attempt_dir, ignore_errors=True)
        raise
    return {
        "state": "prepared",
        "attempt_id": attempt_id,
        "request_id": request["request_id"],
        "route": route,
        "initiator": initiator,
        "started_at": marker["prepared_at"],
    }


def _check_local_identity_for_role(ctx: ProfileContext, role: str, target_id: str) -> None:
    block, ident = binding_for(ctx, role, target_id)
    wanted_node = "spark" if role == "spark" else "aunix"
    if ctx.profile["node_id"] != wanted_node:
        raise TransferError("role", "helper profile is not on the expected node")
    verify_probe_identity(local_probe_info(), ident)


def _incoming_entries(attempt_dir: Path) -> set[str]:
    try:
        names = {p.name for p in attempt_dir.iterdir()}
    except OSError as exc:
        raise TransferError("incoming", "cannot inspect staging") from exc
    if names != {".attempt.json", "transfer.json", "payload.tar"}:
        raise TransferError("incoming", "staging has missing or extra files")
    return names


def _write_success_index(round_dir: Path, request: dict, receipt_sha: str, attempt_id: str) -> None:
    path = round_dir / "accepted-index.json"
    if path.exists():
        obj = _expect_dict(strict_json_bytes(read_regular_file(path, MAX_MANIFEST_BYTES, "index")),
                           "index", "accepted index")
        if obj.get("schema_version") != 1 or obj.get("plan_id") != PLAN_ID:
            raise TransferError("index", "accepted index schema mismatch")
        if obj.get("target_id") != request["target_id"] or obj.get("run_id") != request["run_id"]:
            raise TransferError("index", "accepted index does not belong to this round")
        entries = _expect_dict(obj.get("entries"), "index", "entries")
    else:
        obj = {
            "schema_version": 1,
            "plan_id": PLAN_ID,
            "target_id": request["target_id"],
            "run_id": request["run_id"],
            "entries": {},
        }
        entries = obj["entries"]
    entry = {
        "attempt_id": attempt_id,
        "manifest_sha256": request["manifest_sha256"],
        "receipt_sha256": receipt_sha,
        "accepted_at": utc_now(),
    }
    previous = entries.get(request["build_id"])
    if previous is not None and previous != entry:
        # A same-version retry may advance attempt_id only on a fresh commit, never rewrite.
        raise TransferError("index", "accepted index already binds this build to another attempt")
    entries[request["build_id"]] = entry
    atomic_write_json(path, obj)


def commit_incoming_local(
    ctx: ProfileContext,
    request: dict,
    request_sha: str,
    *,
    target_id: str,
    role: str,
    route: str,
    attempt_id: str,
    initiator: str,
) -> dict:
    validate_id(attempt_id, "attempt id")
    validate_receiver_request(ctx, request, target_id=target_id, role=role, route=route)
    if initiator not in allowed_initiators(role, route):
        raise TransferError("request", "initiator is not allowed for this route")
    _check_local_identity_for_role(ctx, role, target_id)
    round_dir = _round_dir_local(ctx, request, role)
    incoming_dir = round_dir / "incoming"
    attempt_dir = incoming_dir / attempt_id
    candidate_dir: Path | None = None
    with _ExclusiveFileLock(round_dir / ".commit.lock"):
        try:
            _assert_real_existing_prefix(
                _receiver_root_path(ctx, request), round_dir, "incoming"
            )
            _assert_real_existing_prefix(
                _receiver_root_path(ctx, request), round_dir / "accepted", "incoming"
            )
            already = _read_accepted_receipt(
                ctx, request, request_sha, role, target_id, verify_payload=True
            )
            if already is not None:
                return already
            failed_record = round_dir / "failures" / f"{attempt_id}.json"
            if failed_record.exists() or is_link_like(failed_record):
                raise TransferError(
                    "incoming", "attempt already has a failure record; start a new attempt"
                )
            if not attempt_dir.exists() or is_link_like(attempt_dir) or not attempt_dir.is_dir():
                raise TransferError("incoming", "attempt staging directory is missing")
            _assert_real_tree(_receiver_root_path(ctx, request), attempt_dir, "incoming")
            marker_raw = read_regular_file(attempt_dir / ".attempt.json", MAX_REQUEST_BYTES, "incoming")
            marker = _expect_dict(strict_json_bytes(marker_raw), "incoming", "attempt marker")
            _verify_marker_against(marker, request, request_sha, attempt_id, route, role, target_id)
            if marker["initiator"] != initiator:
                raise TransferError("incoming", "staging initiator differs from commit initiator")
            _incoming_entries(attempt_dir)
            transfer_path = attempt_dir / "transfer.json"
            payload_path = attempt_dir / "payload.tar"
            transfer_raw = read_regular_file(transfer_path, MAX_MANIFEST_BYTES, "manifest")
            if sha256_bytes(transfer_raw) != request["manifest_sha256"]:
                raise TransferError("manifest", "transfer.json digest differs from pinned expectation")
            manifest = _validate_manifest(strict_json_bytes(transfer_raw))
            for key in ("build_id", "revision", "kind", "payload_machine", "abi"):
                if manifest[key] != request[key]:
                    raise TransferError("manifest", f"manifest {key} differs from pinned request")
            if manifest["payload_machine"] != ctx.profile["targets"][target_id]["machine"]:
                raise TransferError("manifest", "manifest payload machine differs from selected guest")
            payload_stat = payload_path.lstat()
            if (
                stat.S_ISLNK(payload_stat.st_mode)
                or is_link_like(payload_path)
                or not stat.S_ISREG(payload_stat.st_mode)
            ):
                raise TransferError("archive", "payload.tar is not a regular file")
            if payload_stat.st_size != manifest["archive"]["bytes"]:
                raise TransferError("archive", "payload.tar length differs from manifest")
            if sha256_file(payload_path) != manifest["archive"]["sha256"]:
                raise TransferError("archive", "payload.tar digest differs from manifest")
            _ensure_real_tree(_receiver_root_path(ctx, request), round_dir / "accepted", "accepted")
            candidate_dir = Path(
                tempfile.mkdtemp(prefix=f".{attempt_id}.candidate-", dir=str(incoming_dir))
            )
            payload_out = candidate_dir / "payload"
            os.mkdir(payload_out, 0o700)
            try:
                os.chmod(payload_out, 0o700)
            except OSError:
                pass
            verify_archive(payload_path, manifest, extract_root=payload_out)
            receiver = _receiver_descriptor(ctx, role, target_id)
            verified_at = utc_now()
            receipt = {
                "schema_version": 1,
                "plan_id": PLAN_ID,
                "request_id": request["request_id"],
                "request_sha256": request_sha,
                "build_id": request["build_id"],
                "revision": request["revision"],
                "kind": request["kind"],
                "direction": request["direction"],
                "target_id": request["target_id"],
                "run_id": request["run_id"],
                "attempt_id": attempt_id,
                "route": route,
                "initiator": initiator,
                "manifest_sha256": request["manifest_sha256"],
                "archive_sha256": manifest["archive"]["sha256"],
                "archive_bytes": manifest["archive"]["bytes"],
                "transferred_bytes": len(transfer_raw) + payload_stat.st_size,
                "payload_machine": manifest["payload_machine"],
                "abi": manifest["abi"],
                "receiver": receiver,
                "started_at": marker["prepared_at"],
                "verified_at": verified_at,
                "finished_at": verified_at,
                "status": "accepted",
                "failure_stage": None,
                "payload_path": "payload",
                "files": manifest["files"],
            }
            validate_receipt(
                json_bytes(receipt),
                request,
                request_sha,
                expected_receiver=_receiver_expected(ctx, role, target_id),
                expected_attempt=attempt_id,
            )
            receipt_bytes = json_bytes(receipt)
            receipt_sha = sha256_bytes(receipt_bytes)
            write_exclusive(candidate_dir / "receipt.json", receipt_bytes, 0o600)
            accepted_dest = round_dir / "accepted" / request["build_id"]
            if accepted_dest.exists() or is_link_like(accepted_dest):
                raise TransferError("conflict", "accepted version appeared while committing")
            try:
                os.rename(candidate_dir, accepted_dest)
            except OSError as exc:
                raise TransferError("commit", "cannot atomically commit accepted candidate") from exc
            candidate_dir = None
            try:
                _write_success_index(round_dir, request, receipt_sha, attempt_id)
            except TransferError:
                # The immutable accepted directory is authoritative; index is derived.
                pass
            shutil.rmtree(attempt_dir, ignore_errors=True)
            result = receipt_summary(receipt, receipt_sha)
            result["state"] = "accepted"
            return result
        except TransferError as exc:
            if exc.stage != "conflict" or not (round_dir / "accepted" / request["build_id"]).exists():
                _failure_record(
                    ctx, round_dir, request, request_sha, attempt_id, route, exc.stage, exc.detail
                )
            raise
        finally:
            if candidate_dir is not None:
                shutil.rmtree(candidate_dir, ignore_errors=True)


def status_receiver_local(
    ctx: ProfileContext,
    request: dict,
    request_sha: str,
    *,
    target_id: str,
    role: str,
) -> dict:
    round_dir = _round_dir_local(ctx, request, role)
    # Validate that the selected profile and request direction match.
    if role == "target":
        if ctx.profile["node_id"] != "aunix" or request["direction"] != "spark-to-aunix":
            raise TransferError("role", "status receiver role mismatch")
    elif role == "spark":
        if ctx.profile["node_id"] != "spark" or request["direction"] != "aunix-to-spark":
            raise TransferError("role", "status receiver role mismatch")
    else:
        raise TransferError("role", "unknown status role")
    if is_link_like(root := _receiver_root_path(ctx, request)) or not root.is_dir():
        return {
            "state": "not_received",
            "accepted": False,
            "reason": "registered receiver root is missing",
            "request_id": request["request_id"],
            "build_id": request["build_id"],
            "run_id": request["run_id"],
            "target_id": request["target_id"],
            "direction": request["direction"],
        }
    _assert_real_existing_prefix(root, round_dir, "status")
    _assert_real_existing_prefix(root, round_dir / "accepted", "status")
    _assert_real_existing_prefix(root, round_dir / "results", "status")
    try:
        accepted = _read_accepted_receipt(
            ctx, request, request_sha, role, target_id, verify_payload=False
        )
    except TransferError as exc:
        return {
            "state": "accepted_corrupt",
            "accepted": True,
            "reason": exc.detail,
            "request_id": request["request_id"],
            "build_id": request["build_id"],
            "run_id": request["run_id"],
            "target_id": request["target_id"],
            "direction": request["direction"],
        }
    base = {
        "request_id": request["request_id"],
        "build_id": request["build_id"],
        "run_id": request["run_id"],
        "target_id": request["target_id"],
        "direction": request["direction"],
        "receiver_role": role,
    }
    if accepted is not None:
        result_info = _result_artifacts(
            round_dir, request, accepted["receipt_sha256"], request_sha,
            expected_value_sha=accepted.get("payload_value_file_sha256"),
        )
        accepted.update(base)
        accepted["accepted"] = True
        accepted["state"] = result_info["state"]
        accepted["result"] = result_info
        return accepted
    pending_attempts: list[dict] = []
    incoming = round_dir / "incoming"
    if incoming.is_dir() and not is_link_like(incoming):
        try:
            children = list(incoming.iterdir())
        except OSError:
            children = []
        for child in sorted(children, key=lambda p: p.name):
            if child.name.startswith(".") or not child.is_dir() or is_link_like(child):
                continue
            marker_path = child / ".attempt.json"
            if not marker_path.is_file():
                continue
            try:
                marker = _expect_dict(
                    strict_json_bytes(read_regular_file(marker_path, MAX_REQUEST_BYTES, "incoming")),
                    "incoming",
                    "attempt marker",
                )
                if (
                    marker.get("plan_id") != PLAN_ID
                    or marker.get("request_id") != request["request_id"]
                    or marker.get("request_sha256") != request_sha
                ):
                    continue
                t = child / "transfer.json"
                p = child / "payload.tar"
                both = t.is_file() and p.is_file() and not is_link_like(t) and not is_link_like(p)
                pending_attempts.append(
                    {
                        "attempt_id": child.name,
                        "route": marker.get("route"),
                        "prepared_at": marker.get("prepared_at"),
                        "stage": "staged_not_committed" if both else "partial",
                    }
                )
            except (TransferError, OSError):
                continue
    failures: list[dict] = []
    fail_dir = round_dir / "failures"
    if fail_dir.is_dir() and not is_link_like(fail_dir):
        try:
            fail_children = sorted(fail_dir.glob("*.json"))
        except OSError:
            fail_children = []
        for fpath in fail_children:
            try:
                rec = _expect_dict(
                    strict_json_bytes(read_regular_file(fpath, MAX_REQUEST_BYTES, "failure")),
                    "failure",
                    "failure record",
                )
                if (
                    rec.get("plan_id") == PLAN_ID
                    and rec.get("request_id") == request["request_id"]
                    and rec.get("request_sha256") == request_sha
                ):
                    failures.append(
                        {
                            "attempt_id": rec.get("attempt_id"),
                            "stage": rec.get("stage"),
                            "recorded_at": rec.get("recorded_at"),
                        }
                    )
            except (TransferError, OSError):
                continue
    failed_ids = {f.get("attempt_id") for f in failures}
    pending_attempts = [a for a in pending_attempts if a.get("attempt_id") not in failed_ids]
    if any(a["stage"] == "staged_not_committed" for a in pending_attempts):
        state = "staged_not_committed"
    elif pending_attempts:
        state = "partial"
    elif failures:
        state = "rejected"
    else:
        state = "not_received"
    out = dict(base)
    out.update(
        {
            "state": state,
            "accepted": False,
            "receipt_sha256": None,
            "pending_attempts": pending_attempts,
            "failures": failures,
        }
    )
    return out


def prepare_collect_local(
    ctx: ProfileContext,
    request: dict,
    request_sha: str,
    *,
    target_id: str,
    role: str,
) -> dict:
    _check_local_identity_for_role(ctx, role, target_id)
    round_dir = _round_dir_local(ctx, request, role)
    _assert_real_existing_prefix(_receiver_root_path(ctx, request), round_dir, "collect")
    _assert_real_existing_prefix(
        _receiver_root_path(ctx, request), round_dir / "accepted", "collect"
    )
    _assert_real_existing_prefix(
        _receiver_root_path(ctx, request), round_dir / "results", "collect"
    )
    accepted = _read_accepted_receipt(
        ctx, request, request_sha, role, target_id, verify_payload=False
    )
    if accepted is None:
        status = status_receiver_local(ctx, request, request_sha, target_id=target_id, role=role)
        raise TransferError("collect_not_accepted", f"candidate is {status['state']}")
    accepted_dir = round_dir / "accepted" / request["build_id"]
    receipt_raw = read_regular_file(accepted_dir / "receipt.json", MAX_MANIFEST_BYTES, "receipt")
    files = [
        {
            "name": "receipt.json",
            "size": len(receipt_raw),
            "sha256": sha256_bytes(receipt_raw),
        }
    ]
    result_dir = round_dir / "results" / request["build_id"]
    if result_dir.exists() or is_link_like(result_dir):
        if is_link_like(result_dir) or not result_dir.is_dir():
            raise TransferError("result_invalid", "results path is not a real directory")
        for name in ALLOWED_RESULT_FILES:
            p = result_dir / name
            if not p.exists() and not is_link_like(p):
                continue
            raw = read_regular_file(p, MAX_RESULT_FILE_BYTES, "result")
            files.append({"name": name, "size": len(raw), "sha256": sha256_bytes(raw)})
    result_info = _result_artifacts(
        round_dir, request, accepted["receipt_sha256"], request_sha,
        expected_value_sha=accepted.get("payload_value_file_sha256"),
    )
    return {
        "request_id": request["request_id"],
        "build_id": request["build_id"],
        "run_id": request["run_id"],
        "target_id": request["target_id"],
        "direction": request["direction"],
        "receipt_sha256": accepted["receipt_sha256"],
        "files": files,
        "state": result_info["state"],
    }


def _connection_opts(connect_timeout: int = SSH_CONNECT_TIMEOUT) -> list[str]:
    return [
        "-o",
        "BatchMode=yes",
        "-o",
        "StrictHostKeyChecking=yes",
        "-o",
        "ForwardAgent=no",
        "-o",
        "ClearAllForwardings=yes",
        "-o",
        f"ConnectTimeout={connect_timeout}",
        "-o",
        "ControlMaster=no",
        "-o",
        "ControlPath=none",
        "-o",
        "ServerAliveInterval=5",
        "-o",
        "ServerAliveCountMax=2",
    ]


def _ssh_e_string(ctx: ProfileContext, *, verbose: bool = False) -> str:
    ssh = _which(ctx, "ssh")
    if not ssh:
        raise TransferError("preflight", "local ssh client is missing")
    parts = [ssh]
    cfg = ctx.profile.get("ssh_config")
    if cfg:
        parts += ["-F", cfg]
    parts += (["-v"] if verbose else []) + ["-T"] + _connection_opts()
    return shlex.join(parts)


def _scp_args(
    ctx: ProfileContext,
    sources: list[str],
    destination: str,
    *,
    three: bool = False,
    verbose: bool = False,
    legacy: bool = False,
) -> list[str]:
    scp = _which(ctx, "scp")
    if not scp:
        raise TransferError("preflight", "local scp client is missing")
    args = [scp]
    cfg = ctx.profile.get("ssh_config")
    if cfg:
        args += ["-F", cfg]
    if three:
        args.append("-3")
    if legacy:
        args.append("-O")
    args.append("-v" if verbose else "-q")
    args += _connection_opts()
    args += list(sources)
    args.append(destination)
    return args


def _run_transport(
    ctx: ProfileContext,
    argv: list[str],
    *,
    stage: str,
    expected_fpr: str | set[str] | tuple[str, ...] | None = None,
) -> ProcessResult:
    proc = ctx.runner.run(argv, timeout=ctx.deadline.timeout())
    fps = set(_fingerprints(proc.stderr))
    if expected_fpr is None:
        expected_set: set[str] | None = None
    elif isinstance(expected_fpr, str):
        expected_set = {expected_fpr}
    else:
        expected_set = set(expected_fpr)
    if expected_set is not None and fps and not fps.issubset(expected_set):
        raise TransferError("hostkey", "SSH host key differs from registered identity")
    if proc.returncode != 0:
        raise TransferError(stage, f"{Path(argv[0]).name} failed (exit {proc.returncode})")
    if expected_set is not None and fps != expected_set:
        raise TransferError("hostkey", "observed SSH host keys differ from registered identities")
    return proc


def _export_dir_string(block: dict, build_id: str) -> str:
    return remote_join(block["export_root"], build_id)


def _receiver_round_string(profile: dict, request: dict) -> str:
    target_id = request["target_id"]
    if request["direction"] == "spark-to-aunix":
        root = profile["targets"][target_id]["scope"]
    else:
        root = profile["spark"]["inbox_root"]
    return remote_join(root, target_id, request["run_id"])


def _push_files_local(
    ctx: ProfileContext,
    endpoint: Endpoint,
    local_dir: Path,
    remote_dir: str,
    expected_fpr: str,
) -> None:
    names = ("transfer.json", "payload.tar")
    rsync = _which(ctx, "rsync") if os.name != "nt" else None
    if rsync:
        for name in names:
            src = str(local_dir / name)
            dest = f"{endpoint.alias}:{remote_join(remote_dir, name)}"
            argv = [
                rsync,
                "--protect-args",
                "-t",
                "-e",
                _ssh_e_string(ctx, verbose=True),
                "--",
                src,
                dest,
            ]
            proc = ctx.runner.run(argv, timeout=ctx.deadline.timeout())
            fps = set(_fingerprints(proc.stderr))
            if fps and not fps.issubset({expected_fpr}):
                raise TransferError("hostkey", "rsync SSH host key differs from registered identity")
            if proc.returncode != 0:
                raise TransferError("transfer", f"rsync push failed (exit {proc.returncode})")
            if fps != {expected_fpr}:
                raise TransferError("hostkey", "rsync did not expose the registered SSH host key")
        return
    for name in names:
        src = str(local_dir / name)
        dest = f"{endpoint.alias}:{remote_join(remote_dir, name)}"
        _run_transport(
            ctx, _scp_args(ctx, [src], dest, verbose=True),
            stage="transfer", expected_fpr=expected_fpr,
        )


def _push_files_relay(
    ctx: ProfileContext,
    source_alias: str,
    source_dir: str,
    destination_alias: str,
    destination_dir: str,
    source_expected_fpr: str,
    destination_expected_fpr: str,
) -> None:
    for name in ("transfer.json", "payload.tar"):
        src = f"{source_alias}:{remote_join(source_dir, name)}"
        dst = f"{destination_alias}:{remote_join(destination_dir, name)}"
        _run_transport(
            ctx,
            _scp_args(ctx, [src], dst, three=True, verbose=True),
            stage="transfer",
            expected_fpr={source_expected_fpr, destination_expected_fpr},
        )


def _pull_file_local(
    ctx: ProfileContext,
    alias: str,
    remote_source: str,
    destination: Path,
    expected_fpr: str,
) -> None:
    source = f"{alias}:{remote_source}"
    _run_transport(
        ctx,
        _scp_args(ctx, [source], str(destination), verbose=True, legacy=True),
        stage="transfer",
        expected_fpr=expected_fpr,
    )


def restricted_spark_read_argv(
    original_command: str | None,
    export_root: Path,
    scp_bin: str | None = None,
) -> list[str]:
    """Validate SSH_ORIGINAL_COMMAND for the forced read-only Spark entry point."""
    if not isinstance(original_command, str) or not original_command or len(original_command) > 4096:
        raise TransferError("gate", "missing or oversized original command")
    try:
        tokens = shlex.split(original_command)
    except ValueError as exc:
        raise TransferError("gate", "malformed original command") from exc
    if not tokens or tokens[0] not in ("scp", "/usr/bin/scp"):
        raise TransferError("gate", "only restricted source scp mode is allowed")
    flags: list[str] = []
    index = 1
    while index < len(tokens) and tokens[index].startswith("-"):
        token = tokens[index]
        if token == "--":
            index += 1
            break
        if token not in ("-f", "-p", "-v", "-q"):
            raise TransferError("gate", "scp option is not allowed on read entry")
        flags.append(token)
        index += 1
    remainder = tokens[index:]
    if len(remainder) != 1 or "-f" not in flags:
        raise TransferError("gate", "restricted entry accepts exactly one source-mode path")
    raw_path = remainder[0]
    root = Path(export_root)
    if is_link_like(root) or not root.is_dir():
        raise TransferError("gate", "Spark export root is not a real directory")
    target = Path(raw_path)
    if not target.is_absolute():
        raise TransferError("gate", "Spark read path must be absolute")
    try:
        rel = target.relative_to(root)
    except ValueError as exc:
        raise TransferError("gate", "Spark read path escapes registered export root") from exc
    parts = rel.parts
    if len(parts) == 1 and parts[0] == "readiness.txt":
        pass
    elif (
        len(parts) == 2
        and ID_RE.fullmatch(parts[0])
        and parts[1] in ("transfer.json", "payload.tar")
    ):
        pass
    else:
        raise TransferError("gate", "Spark read path is not an approved export member")
    current = root
    for part in parts[:-1]:
        current = current / part
        if is_link_like(current) or not current.is_dir():
            raise TransferError("gate", "Spark export path contains a link or non-directory")
    leaf = current / parts[-1]
    if is_link_like(leaf) or not leaf.is_file():
        raise TransferError("gate", "Spark export member is missing or not regular")
    if scp_bin is None:
        scp_bin = shutil.which("scp", path="/usr/bin:/bin") or "/usr/bin/scp"
    return [scp_bin, *flags, str(leaf)]


def restricted_read_helper_main() -> int:
    root = Path(__file__).resolve().parents[2] / "export"
    try:
        argv = restricted_spark_read_argv(os.environ.get("SSH_ORIGINAL_COMMAND"), root)
    except TransferError as exc:
        sys.stderr.write(f"[restricted-read] {exc.detail}\n")
        return 2
    try:
        os.execv(argv[0], argv)
    except OSError:
        sys.stderr.write("[restricted-read] cannot start local scp source mode\n")
        return 2


def decode_request_envelope(envelope: dict) -> tuple[dict, str, bytes]:
    b64 = envelope.get("request_b64")
    expected = envelope.get("request_sha256")
    validate_sha(expected, "request")
    if not isinstance(b64, str) or len(b64) > MAX_REQUEST_BYTES * 2:
        raise TransferError("request", "missing or oversized request encoding")
    try:
        raw = base64.b64decode(b64.encode("ascii"), validate=True)
    except Exception as exc:
        raise TransferError("request", "invalid request encoding") from exc
    if len(raw) > MAX_REQUEST_BYTES:
        raise TransferError("request", "request exceeds size limit")
    if sha256_bytes(raw) != expected:
        raise TransferError("request_digest", "remote request digest differs")
    request = validate_request_obj(strict_json_bytes(raw))
    return request, expected, raw


def request_b64(raw: bytes) -> str:
    return base64.b64encode(raw).decode("ascii")


def _inspect_export_remote(
    ctx: ProfileContext,
    endpoint: Endpoint,
    role: str,
    target_id: str,
    request: dict,
    request_sha: str,
    request_raw: bytes,
    expected_identity: dict,
) -> dict:
    envelope = {
        "protocol": PROTOCOL,
        "op": "inspect-export",
        "profile_path": endpoint.profile_path,
        "role": role,
        "target_id": target_id,
        "request_b64": request_b64(request_raw),
        "request_sha256": request_sha,
    }
    result, _fpr = remote_call(
        ctx,
        endpoint,
        envelope,
        expected_identity["host_key_sha256"],
        stage="inspect-export",
    )
    return result


def helper_inspect_export(ctx: ProfileContext, envelope: dict) -> dict:
    request, request_sha, _raw = decode_request_envelope(envelope)
    role = envelope.get("role")
    if role not in ("spark", "target"):
        raise TransferError("request", "invalid inspect role")
    target_id = validate_id(envelope.get("target_id"), "target id")
    if request["target_id"] != target_id:
        raise TransferError("request", "inspect target differs from request")
    if role == "spark":
        if request["direction"] != "spark-to-aunix":
            raise TransferError("request", "Spark export inspect needs forward request")
    else:
        if request["direction"] != "aunix-to-spark" or request["purpose"] != "sdk-return":
            raise TransferError("request", "Aunix export inspect needs SDK return")
    return inspect_export(ctx, role=role, target_id=target_id, request=request)


def helper_prepare_incoming(ctx: ProfileContext, envelope: dict) -> dict:
    request, request_sha, _raw = decode_request_envelope(envelope)
    target_id = validate_id(envelope.get("target_id"), "target id")
    role = envelope.get("role")
    route = envelope.get("route")
    attempt_id = validate_id(envelope.get("attempt_id"), "attempt id")
    initiator = envelope.get("initiator")
    if not isinstance(initiator, str):
        raise TransferError("request", "invalid initiator")
    return prepare_incoming_local(
        ctx,
        request,
        request_sha,
        target_id=target_id,
        role=role,
        route=route,
        attempt_id=attempt_id,
        initiator=initiator,
    )


def helper_commit_incoming(ctx: ProfileContext, envelope: dict) -> dict:
    request, request_sha, _raw = decode_request_envelope(envelope)
    target_id = validate_id(envelope.get("target_id"), "target id")
    role = envelope.get("role")
    route = envelope.get("route")
    attempt_id = validate_id(envelope.get("attempt_id"), "attempt id")
    initiator = envelope.get("initiator")
    if not isinstance(initiator, str):
        raise TransferError("request", "invalid initiator")
    return commit_incoming_local(
        ctx,
        request,
        request_sha,
        target_id=target_id,
        role=role,
        route=route,
        attempt_id=attempt_id,
        initiator=initiator,
    )


def receive_pull_local(ctx: ProfileContext, envelope: dict) -> dict:
    request, request_sha, _raw = decode_request_envelope(envelope)
    target_id = validate_id(envelope.get("target_id"), "target id")
    role = envelope.get("role")
    route = envelope.get("route")
    attempt_id = validate_id(envelope.get("attempt_id"), "attempt id")
    initiator = envelope.get("initiator")
    if role != "target" or route != "pull" or initiator != "aunix":
        raise TransferError("request", "pull receiver parameters are invalid")
    if initiator not in allowed_initiators(role, route):
        raise TransferError("request", "pull initiator is not allowed")
    prepared = prepare_incoming_local(
        ctx,
        request,
        request_sha,
        target_id=target_id,
        role=role,
        route=route,
        attempt_id=attempt_id,
        initiator=initiator,
    )
    if prepared.get("state") == "already_accepted":
        return prepared
    round_dir = _round_dir_local(ctx, request, role)
    attempt_dir = round_dir / "incoming" / attempt_id
    spark, spark_ident = binding_for(ctx, "spark", target_id)
    alias = spark["from_guest"]
    try:
        resolve_alias(ctx, alias)
        export_dir = _export_dir_string(spark, request["build_id"])
        for name in ("transfer.json", "payload.tar"):
            _pull_file_local(
                ctx,
                alias,
                remote_join(export_dir, name),
                attempt_dir / name,
                spark_ident["host_key_sha256"],
            )
    except TransferError as exc:
        _failure_record(
            ctx,
            round_dir,
            request,
            request_sha,
            attempt_id,
            route,
            exc.stage,
            exc.detail,
        )
        raise
    return commit_incoming_local(
        ctx,
        request,
        request_sha,
        target_id=target_id,
        role=role,
        route=route,
        attempt_id=attempt_id,
        initiator=initiator,
    )


def check_pull_local(ctx: ProfileContext, envelope: dict) -> dict:
    target_id = validate_id(envelope.get("target_id"), "target id")
    _check_local_identity_for_role(ctx, "target", target_id)
    spark, spark_ident = binding_for(ctx, "spark", target_id)
    if "readiness_file" not in spark or "readiness_sha256" not in spark:
        raise TransferError("profile", "Spark readiness sample is not registered")
    alias = spark["from_guest"]
    resolved = resolve_alias(ctx, alias)
    if resolved.get("stricthostkeychecking", "").lower() not in ("yes", "true"):
        raise TransferError("alias", "strict host check required for pull")
    scope = Path(ctx.profile["targets"][target_id]["scope"])
    if not scope.is_dir() or is_link_like(scope):
        raise TransferError("preflight", "target scope is missing")
    probe_dir = Path(tempfile.mkdtemp(prefix=".preflight-", dir=str(scope)))
    try:
        dest = probe_dir / "readiness"
        try:
            _pull_file_local(
                ctx,
                alias,
                spark["readiness_file"],
                dest,
                spark_ident["host_key_sha256"],
            )
        except TransferError as exc:
            if exc.stage in ("transfer", "tool"):
                raise TransferError(
                    "b_read_access", "guest cannot read the registered Spark readiness sample"
                ) from exc
            raise
        raw = read_regular_file(dest, 1024 * 1024, "preflight")
        actual = sha256_bytes(raw)
        if actual != spark["readiness_sha256"]:
            raise TransferError("b_read_access", "Spark readiness sample digest differs")
        return {
            "read_access": True,
            "target_id": target_id,
            "host_key_sha256": spark_ident["host_key_sha256"],
            "readiness_sha256": actual,
        }
    finally:
        shutil.rmtree(probe_dir, ignore_errors=True)


def return_sdk_direct_local(ctx: ProfileContext, envelope: dict) -> dict:
    request, request_sha, request_raw = decode_request_envelope(envelope)
    target_id = validate_id(envelope.get("target_id"), "target id")
    route = envelope.get("route")
    attempt_id = validate_id(envelope.get("attempt_id"), "attempt id")
    initiator = envelope.get("initiator")
    if route != "direct" or initiator != "aunix":
        raise TransferError("request", "direct SDK return parameters are invalid")
    if target_id not in ctx.profile["targets"]:
        raise TransferError("target", "selected target is not registered here")
    target = ctx.profile["targets"][target_id]
    if request["target_id"] != target_id:
        raise TransferError("request", "SDK return target differs from selected target")
    if request["direction"] != "aunix-to-spark" or request["purpose"] != "sdk-return":
        raise TransferError("request", "direct SDK return request has wrong direction/purpose")
    if request["payload_machine"] != target["machine"]:
        raise TransferError("request", "SDK payload machine differs from guest registration")
    _check_local_identity_for_role(ctx, "target", target_id)
    inspect_export(ctx, role="target", target_id=target_id, request=request)
    spark, spark_ident = binding_for(ctx, "spark", target_id)
    endpoint = endpoint_for(ctx, "spark", target_id, "from_guest")
    probed = probe_endpoint(ctx, endpoint, spark_ident, target_id)
    root_info = probed["probe"].get("roots", {}).get("spark.inbox_root", {})
    if not root_info.get("exists") or not root_info.get("writable"):
        raise TransferError("preflight", "Spark inbox is not writable")
    prepare_env = {
        "protocol": PROTOCOL,
        "op": "prepare-incoming",
        "profile_path": endpoint.profile_path,
        "target_id": target_id,
        "role": "spark",
        "route": "direct",
        "attempt_id": attempt_id,
        "initiator": "aunix",
        "request_b64": request_b64(request_raw),
        "request_sha256": request_sha,
    }
    prepared, _fpr = remote_call(
        ctx,
        endpoint,
        prepare_env,
        spark_ident["host_key_sha256"],
        stage="prepare",
        mutating=True,
    )
    if prepared.get("state") == "already_accepted":
        return prepared
    if prepared.get("state") != "prepared":
        raise TransferError("protocol", "remote prepare returned unexpected state")
    target_root = remote_join(
        spark["inbox_root"], target_id, request["run_id"], "incoming", attempt_id
    )
    local_export = Path(remote_join(target["export_root"], request["build_id"]))
    _push_files_local(
        ctx, endpoint, local_export, target_root,
        expected_fpr=spark_ident["host_key_sha256"],
    )
    commit_env = dict(prepare_env)
    commit_env["op"] = "commit-incoming"
    committed, _fpr = remote_call(
        ctx,
        endpoint,
        commit_env,
        spark_ident["host_key_sha256"],
        stage="commit",
        mutating=True,
    )
    return committed


def _dev_loopback_ok(resolved: dict) -> bool:
    return (
        resolved.get("hostname") == "127.0.0.1"
        and str(resolved.get("port")) == "22022"
        and resolved.get("stricthostkeychecking", "").lower() in ("yes", "true")
    )


def _check_spark_loopback_listener(ctx: ProfileContext) -> None:
    ss = _which(ctx, "ss")
    if not ss:
        raise TransferError("preflight", "Spark ss tool is missing")
    proc = ctx.runner.run(
        [ss, "-H", "-lnt", "sport = :22022"], timeout=ctx.deadline.timeout(10)
    )
    if proc.returncode != 0:
        raise TransferError("preflight", "cannot inspect Spark loopback listener")
    lines = [line.strip() for line in proc.stdout.decode("utf-8", "replace").splitlines() if line.strip()]
    if not lines:
        raise TransferError("preflight", "registered dev-tunnel listener is absent")
    allowed = {"127.0.0.1:22022"}
    for line in lines:
        fields = line.split()
        if len(fields) < 4 or fields[3] not in allowed:
            raise TransferError("preflight", "dev-tunnel listener is not loopback-only on 22022")


def _scp_supports_dash3(ctx: ProfileContext) -> bool:
    scp = _which(ctx, "scp")
    if not scp:
        return False
    try:
        proc = ctx.runner.run([scp, "-h"], timeout=ctx.deadline.timeout(10))
    except TransferError:
        return False
    text = (proc.stdout + b"\n" + proc.stderr).decode("utf-8", "replace")
    return "-3" in text and "usage:" in text.lower()


def _check_existing_roots(probe_result: dict, root_key: str, *, writable: bool) -> dict:
    roots = probe_result.get("roots", {})
    info = roots.get(root_key, {})
    if not info.get("exists") or (writable and not info.get("writable")):
        raise TransferError("preflight", f"{root_key} is missing or not writable")
    return info


def preflight_local(ctx: ProfileContext, target_id: str, route: str) -> dict:
    validate_id(target_id, "target id")
    target, target_ident = binding_for(ctx, "target", target_id)
    if route == "dev-tunnel":
        if ctx.profile["node_id"] != "spark":
            raise TransferError("role", "dev-tunnel preflight must run on Spark")
        local = _check_local_identity_for_role(ctx, "spark", target_id) or local_probe_info()
        resolved = resolve_alias(ctx, target["from_guest"])
        if not _dev_loopback_ok(resolved):
            raise TransferError("preflight", "dev alias must resolve to the registered loopback endpoint")
        _check_spark_loopback_listener(ctx)
        spark_roots = helper_roots(ctx.profile, target_id)
        if not spark_roots.get("spark.export_root", {}).get("exists") or not spark_roots.get(
            "spark.export_root", {}
        ).get("writable"):
            raise TransferError("preflight", "Spark export root is missing or not writable")
        endpoint = endpoint_for(ctx, "target", target_id, "from_guest")
        probed = probe_endpoint(ctx, endpoint, target_ident, target_id)
        _check_existing_roots(probed["probe"], f"{target_id}.scope", writable=True)
        return {
            "ok": True,
            "command": "preflight",
            "route": route,
            "target_id": target_id,
            "local": {
                "node_id": "spark",
                "machine": local["machine"],
                "os": local["os"],
                "system": local["system"],
                "instance_digest": local["instance_digest"],
            },
            "loopback_endpoint": "127.0.0.1:22022",
            "target": probed["probe"],
            "host_key_sha256": target_ident["host_key_sha256"],
            "helper_sha256": script_sha256(),
        }
    if route not in ("pull", "relay"):
        raise TransferError("preflight", "unknown preflight route")
    if ctx.profile["node_id"] != "windows":
        raise TransferError("role", "formal preflight must run on Windows")
    if not _which(ctx, "ssh") or not _which(ctx, "scp"):
        raise TransferError("preflight", "Windows SSH/SCP tools are missing")
    spark, spark_ident = binding_for(ctx, "spark", target_id)
    spark_ep = endpoint_for(ctx, "spark", target_id, "from_windows")
    target_ep = endpoint_for(ctx, "target", target_id, "from_windows")
    spark_probe = probe_endpoint(ctx, spark_ep, spark_ident, target_id)
    _check_existing_roots(spark_probe["probe"], "spark.export_root", writable=False)
    target_probe = probe_endpoint(ctx, target_ep, target_ident, target_id)
    _check_existing_roots(target_probe["probe"], f"{target_id}.scope", writable=True)
    result_checks: dict = {
        "spark_reachable": True,
        "target_reachable": True,
        "strict_host_keys": True,
    }
    if route == "relay":
        if not _scp_supports_dash3(ctx):
            raise TransferError("preflight", "Windows scp does not support -3 relay")
        result_checks["scp_dash3"] = True
    else:
        envelope = {
            "protocol": PROTOCOL,
            "op": "check-pull",
            "profile_path": target["remote_profile"],
            "target_id": target_id,
        }
        read_check, _fpr = remote_call(
            ctx,
            target_ep,
            envelope,
            target_ident["host_key_sha256"],
            stage="preflight",
            mutating=True,
        )
        if read_check.get("read_access") is not True:
            raise TransferError("b_read_access", "guest Spark read probe did not pass")
        result_checks["guest_can_read_spark"] = True
        result_checks["readiness_sha256"] = read_check.get("readiness_sha256")
    return {
        "ok": True,
        "command": "preflight",
        "route": route,
        "target_id": target_id,
        "spark": spark_probe["probe"],
        "target": target_probe["probe"],
        "checks": result_checks,
        "helper_sha256": script_sha256(),
    }


def _valid_reason(reason: object, *, required: bool) -> str | None:
    if reason is None:
        if required:
            raise TransferError("retry", "explicit relay reason is required")
        return None
    if not isinstance(reason, str) or not reason or len(reason) > 200 or any(
        ord(ch) < 32 for ch in reason
    ):
        raise TransferError("retry", "invalid route reason")
    return reason


def deliver_local(
    ctx: ProfileContext,
    target_id: str,
    request_path: str | Path,
    attempt_id: str,
    route: str = "pull",
    reason: str | None = None,
) -> dict:
    request_raw, request, request_sha = load_request_file(request_path)
    validate_id(target_id, "target id")
    validate_id(attempt_id, "attempt id")
    if target_id not in ctx.profile["targets"]:
        raise TransferError("target", "selected target is not registered")
    if route == "dev-tunnel":
        if request["purpose"] != "development" or request["direction"] != "spark-to-aunix":
            raise TransferError("request", "only a development request can use dev-tunnel")
        if ctx.profile["node_id"] != "spark":
            raise TransferError("role", "dev-tunnel delivery must run on Spark")
        if reason is not None:
            _valid_reason(reason, required=False)
        validate_request_for_profile(
            ctx, request, target_id, purpose="development", route="dev-tunnel", role="target"
        )
        _check_local_identity_for_role(ctx, "spark", target_id)
        target, target_ident = binding_for(ctx, "target", target_id)
        if not _dev_loopback_ok(resolve_alias(ctx, target["from_guest"])):
            raise TransferError("alias", "dev alias must resolve to registered loopback endpoint")
        inspect_export(ctx, role="spark", target_id=target_id, request=request)
        endpoint = endpoint_for(ctx, "target", target_id, "from_guest")
        probe_endpoint(ctx, endpoint, target_ident, target_id)
        common = {
            "profile_path": endpoint.profile_path,
            "target_id": target_id,
            "role": "target",
            "route": "dev-tunnel",
            "attempt_id": attempt_id,
            "initiator": "spark",
            "request_b64": request_b64(request_raw),
            "request_sha256": request_sha,
        }
        prepared, _fpr = remote_call(
            ctx,
            endpoint,
            {"protocol": PROTOCOL, "op": "prepare-incoming", **common},
            target_ident["host_key_sha256"],
            stage="prepare",
            mutating=True,
        )
        if prepared.get("state") == "already_accepted":
            prepared["route_reason"] = reason
            return prepared
        if prepared.get("state") != "prepared":
            raise TransferError("protocol", "remote prepare returned unexpected state")
        remote_round = _receiver_round_string(ctx.profile, request)
        remote_dir = remote_join(remote_round, "incoming", attempt_id)
        local_export = sender_export_dir(ctx, "spark", target_id, request["build_id"])
        _push_files_local(
            ctx, endpoint, local_export, remote_dir,
            expected_fpr=target_ident["host_key_sha256"],
        )
        committed, _fpr = remote_call(
            ctx,
            endpoint,
            {"protocol": PROTOCOL, "op": "commit-incoming", **common},
            target_ident["host_key_sha256"],
            stage="commit",
            mutating=True,
        )
        committed["route_reason"] = reason
        return committed
    if route not in ("pull", "relay"):
        raise TransferError("request", "invalid delivery route")
    if ctx.profile["node_id"] != "windows":
        raise TransferError("role", "formal delivery must be scheduled on Windows")
    if request["purpose"] != "delivery" or request["direction"] != "spark-to-aunix":
        raise TransferError("request", "only a formal forward request can use pull/relay")
    validate_request_for_profile(
        ctx, request, target_id, purpose="delivery", route=route, role="target"
    )
    reason = _valid_reason(reason, required=(route == "relay"))
    spark, spark_ident = binding_for(ctx, "spark", target_id)
    target, target_ident = binding_for(ctx, "target", target_id)
    spark_ep = endpoint_for(ctx, "spark", target_id, "from_windows")
    target_ep = endpoint_for(ctx, "target", target_id, "from_windows")
    spark_probe = probe_endpoint(ctx, spark_ep, spark_ident, target_id)
    _check_existing_roots(spark_probe["probe"], "spark.export_root", writable=False)
    target_probe = probe_endpoint(ctx, target_ep, target_ident, target_id)
    _check_existing_roots(target_probe["probe"], f"{target_id}.scope", writable=True)
    _inspect_export_remote(
        ctx, spark_ep, "spark", target_id, request, request_sha, request_raw, spark_ident
    )
    if route == "pull":
        envelope = {
            "protocol": PROTOCOL,
            "op": "receive-pull",
            "profile_path": target_ep.profile_path,
            "target_id": target_id,
            "role": "target",
            "route": "pull",
            "attempt_id": attempt_id,
            "initiator": "aunix",
            "request_b64": request_b64(request_raw),
            "request_sha256": request_sha,
        }
        result, _fpr = remote_call(
            ctx,
            target_ep,
            envelope,
            target_ident["host_key_sha256"],
            stage="receive",
            mutating=True,
        )
        result["route_reason"] = reason
        return result
    common = {
        "profile_path": target_ep.profile_path,
        "target_id": target_id,
        "role": "target",
        "route": "relay",
        "attempt_id": attempt_id,
        "initiator": "windows",
        "request_b64": request_b64(request_raw),
        "request_sha256": request_sha,
    }
    prepared, _fpr = remote_call(
        ctx,
        target_ep,
        {"protocol": PROTOCOL, "op": "prepare-incoming", **common},
        target_ident["host_key_sha256"],
        stage="prepare",
        mutating=True,
    )
    if prepared.get("state") == "already_accepted":
        prepared["route_reason"] = reason
        return prepared
    if prepared.get("state") != "prepared":
        raise TransferError("protocol", "remote prepare returned unexpected state")
    source_dir = _export_dir_string(spark, request["build_id"])
    destination_dir = remote_join(
        _receiver_round_string(ctx.profile, request), "incoming", attempt_id
    )
    _push_files_relay(
        ctx,
        spark["from_windows"],
        source_dir,
        target["from_windows"],
        destination_dir,
        spark_ident["host_key_sha256"],
        target_ident["host_key_sha256"],
    )
    committed, _fpr = remote_call(
        ctx,
        target_ep,
        {"protocol": PROTOCOL, "op": "commit-incoming", **common},
        target_ident["host_key_sha256"],
        stage="commit",
        mutating=True,
    )
    committed["route_reason"] = reason
    return committed


def _request_receiver_endpoint(
    ctx: ProfileContext, request: dict, target_id: str, route: str | None
) -> tuple[Endpoint, dict, dict, str]:
    if request["direction"] == "spark-to-aunix":
        if request["purpose"] == "development":
            if route != "dev-tunnel":
                raise TransferError("request", "development request requires --route dev-tunnel")
            if ctx.profile["node_id"] != "spark":
                raise TransferError("role", "development status/collect must run on Spark")
            target, ident = binding_for(ctx, "target", target_id)
            resolved = resolve_alias(ctx, target["from_guest"])
            if not _dev_loopback_ok(resolved):
                raise TransferError("alias", "dev alias must resolve to registered loopback endpoint")
            ep = endpoint_for(ctx, "target", target_id, "from_guest")
            return ep, ident, target, "target"
        if request["purpose"] == "delivery":
            if route not in (None, "pull", "relay"):
                raise TransferError("request", "invalid status/collect route for delivery")
            if ctx.profile["node_id"] == "aunix":
                target, ident = binding_for(ctx, "target", target_id)
                return Endpoint("target", target_id, "aunix", "", target["identity_ref"],
                                "", "", ""), ident, target, "target-local"
            if ctx.profile["node_id"] != "windows":
                raise TransferError("role", "formal status/collect must run on Windows")
            target, ident = binding_for(ctx, "target", target_id)
            ep = endpoint_for(ctx, "target", target_id, "from_windows")
            return ep, ident, target, "target"
        raise TransferError("request", "status/collect refuses this purpose")
    if request["direction"] == "aunix-to-spark" and request["purpose"] == "sdk-return":
        spark, ident = binding_for(ctx, "spark", target_id)
        if ctx.profile["node_id"] == "spark":
            return Endpoint("spark", "spark", "spark", "", spark["identity_ref"], "", "", ""), ident, spark, "spark-local"
        if ctx.profile["node_id"] != "windows":
            raise TransferError("role", "SDK status must run on Windows or Spark")
        ep = endpoint_for(ctx, "spark", target_id, "from_windows")
        return ep, ident, spark, "spark"
    raise TransferError("request", "status/collect request direction is not supported")


def status_local(
    ctx: ProfileContext,
    target_id: str,
    request_path: str | Path,
    route: str | None = None,
) -> dict:
    raw, request, request_sha = load_request_file(request_path)
    validate_id(target_id, "target id")
    if target_id not in ctx.profile["targets"]:
        raise TransferError("target", "selected target is not registered")
    if request["target_id"] != target_id:
        raise TransferError("request", "request target differs from selected target")
    ep, ident, block, role = _request_receiver_endpoint(ctx, request, target_id, route)
    if request["payload_machine"] != ctx.profile["targets"][target_id]["machine"]:
        raise TransferError("request", "request payload machine differs from selected target")
    if role.endswith("-local"):
        actual_role = role[:-len("-local")]
        _check_local_identity_for_role(ctx, actual_role, target_id)
        result = status_receiver_local(
            ctx, request, request_sha, target_id=target_id, role=actual_role
        )
    else:
        probe_endpoint(ctx, ep, ident, target_id)
        envelope = {
            "protocol": PROTOCOL,
            "op": "status",
            "profile_path": ep.profile_path,
            "target_id": target_id,
            "request_b64": request_b64(raw),
            "request_sha256": request_sha,
        }
        result, _fpr = remote_call(
            ctx, ep, envelope, ident["host_key_sha256"], stage="status"
        )
    result = dict(result)
    result["ok"] = True
    result["command"] = "status"
    result["query_route"] = route
    return result


def helper_status(ctx: ProfileContext, envelope: dict) -> dict:
    request, request_sha, _raw = decode_request_envelope(envelope)
    target_id = validate_id(envelope.get("target_id"), "target id")
    if request["target_id"] != target_id:
        raise TransferError("request", "status target differs from request")
    role = "target" if request["direction"] == "spark-to-aunix" else "spark"
    return status_receiver_local(ctx, request, request_sha, target_id=target_id, role=role)


def helper_prepare_collect(ctx: ProfileContext, envelope: dict) -> dict:
    request, request_sha, _raw = decode_request_envelope(envelope)
    target_id = validate_id(envelope.get("target_id"), "target id")
    if request["target_id"] != target_id:
        raise TransferError("request", "collect target differs from request")
    role = "target" if request["direction"] == "spark-to-aunix" else "spark"
    return prepare_collect_local(ctx, request, request_sha, target_id=target_id, role=role)


def _validate_collect_manifest(prep: dict) -> list[dict]:
    files = prep.get("files")
    if not isinstance(files, list) or not files or len(files) > len(ALLOWED_RESULT_FILES) + 1:
        raise TransferError("collect_manifest", "invalid collect file manifest")
    allowed = {"receipt.json", *ALLOWED_RESULT_FILES}
    seen: set[str] = set()
    clean: list[dict] = []
    for entry in files:
        if not isinstance(entry, dict) or set(entry) != {"name", "size", "sha256"}:
            raise TransferError("collect_manifest", "invalid collect file entry")
        name = entry.get("name")
        if name not in allowed or name in seen:
            raise TransferError("collect_manifest", "unknown or duplicate collect file")
        size = entry.get("size")
        if not isinstance(size, int) or isinstance(size, bool) or size < 0 or size > MAX_RESULT_FILE_BYTES + MAX_MANIFEST_BYTES:
            raise TransferError("collect_manifest", "invalid collected file size")
        validate_sha(entry.get("sha256"), "collected file")
        seen.add(name)
        clean.append(dict(entry))
    if "receipt.json" not in seen:
        raise TransferError("collect_manifest", "receipt.json is absent from collect manifest")
    receipt_entry = next(e for e in clean if e["name"] == "receipt.json")
    if prep.get("receipt_sha256") != receipt_entry["sha256"]:
        raise TransferError("collect_manifest", "receipt digest in collect manifest is inconsistent")
    return clean


def _classify_result_files(
    root: Path,
    file_names: list[str],
    request: dict,
    request_sha: str,
    receipt_sha: str,
    expected_value_sha: str | None = None,
) -> dict:
    result_names = [n for n in file_names if n != "receipt.json"]
    if "result.json" not in result_names:
        if result_names:
            return {"state": "result_invalid", "failure_reason": "result.json missing"}
        return {"state": "accepted_not_run"}
    if "stdout.txt" not in result_names or "stderr.txt" not in result_names:
        return {"state": "result_invalid", "failure_reason": "stdout.txt/stderr.txt missing"}
    try:
        info = _read_result_summary(
            root / "result.json", request, request_sha, receipt_sha,
            expected_value_sha=expected_value_sha,
        )
    except TransferError as exc:
        if exc.stage == "business_fail":
            raw_result = read_regular_file(
                root / "result.json", MAX_RESULT_FILE_BYTES, "result"
            )
            parsed = _expect_dict(strict_json_bytes(raw_result), "result", "result")
            return {
                "state": "business_fail",
                "failure_reason": exc.detail,
                "result_sha256": sha256_bytes(raw_result),
                "exit_code": parsed.get("exit_code"),
                "consumer_status": parsed.get("status"),
                "expected_value": parsed.get("expected_value"),
                "observed_value": parsed.get("observed_value"),
            }
        return {"state": "result_invalid", "failure_reason": exc.detail}
    result = info["result"]
    stdout_sha = sha256_file(root / "stdout.txt")
    stderr_sha = sha256_file(root / "stderr.txt")
    if stdout_sha != result["stdout_sha256"] or stderr_sha != result["stderr_sha256"]:
        return {"state": "result_invalid", "failure_reason": "captured streams differ from result digests"}
    if info["status"] == "passed" and info["exit_code"] == 0:
        state = "business_pass"
    elif info["status"] == "internal_error":
        state = "internal_failure"
    else:
        state = "business_fail"
    return {
        "state": state,
        "result_sha256": info["result_sha256"],
        "exit_code": info["exit_code"],
        "consumer_status": info["status"],
        "expected_value": result.get("expected_value"),
        "observed_value": result.get("observed_value"),
        "failure_reason": result.get("failure_reason"),
    }


def collect_local(
    ctx: ProfileContext,
    target_id: str,
    request_path: str | Path,
    *,
    route: str | None = None,
    out: str | Path | None = None,
    require_result: bool = False,
) -> tuple[dict, int]:
    raw, request, request_sha = load_request_file(request_path)
    validate_id(target_id, "target id")
    if target_id not in ctx.profile["targets"]:
        raise TransferError("target", "selected target is not registered")
    if request["target_id"] != target_id:
        raise TransferError("request", "request target differs from selected target")
    if request["payload_machine"] != ctx.profile["targets"][target_id]["machine"]:
        raise TransferError("request", "request payload machine differs from selected target")
    ep, ident, _receiver_block, role = _request_receiver_endpoint(
        ctx, request, target_id, route
    )
    local_role = role[:-len("-local")] if role.endswith("-local") else None
    if request_path is None:
        raise TransferError("collect", "request path is required")
    request_abs = Path(request_path).resolve()
    out_path = (
        Path(out).resolve()
        if out is not None
        else request_abs.parent / "collected" / target_id / request["run_id"] / request["build_id"]
    )
    if out_path == request_abs or out_path == request_abs.parent:
        raise TransferError("collect", "output directory conflicts with request path")
    if is_link_like(out_path):
        raise TransferError("collect", "output directory must not be a link")
    parent = out_path.parent
    try:
        parent.mkdir(parents=True, exist_ok=True)
    except OSError as exc:
        raise TransferError("collect", "cannot create collect output parent") from exc
    temp_dir = Path(tempfile.mkdtemp(prefix=f".{request['build_id']}.collect-", dir=str(parent)))
    try:
        if local_role is not None:
            _check_local_identity_for_role(ctx, local_role, target_id)
            prepared = prepare_collect_local(
                ctx, request, request_sha, target_id=target_id, role=local_role
            )
            files = _validate_collect_manifest(prepared)
            round_dir = _round_dir_local(ctx, request, local_role)
            for entry in files:
                name = entry["name"]
                if name == "receipt.json":
                    source = round_dir / "accepted" / request["build_id"] / "receipt.json"
                else:
                    source = round_dir / "results" / request["build_id"] / name
                data = read_regular_file(source, MAX_RESULT_FILE_BYTES + MAX_MANIFEST_BYTES, "collect")
                write_exclusive(temp_dir / name, data, 0o600)
        else:
            probe_endpoint(ctx, ep, ident, target_id)
            envelope = {
                "protocol": PROTOCOL,
                "op": "prepare-collect",
                "profile_path": ep.profile_path,
                "target_id": target_id,
                "request_b64": request_b64(raw),
                "request_sha256": request_sha,
            }
            prepared, _fpr = remote_call(
                ctx, ep, envelope, ident["host_key_sha256"], stage="collect"
            )
            files = _validate_collect_manifest(prepared)
            round_str = _receiver_round_string(ctx.profile, request)
            for entry in files:
                name = entry["name"]
                if name == "receipt.json":
                    remote_relative = remote_join(
                        round_str, "accepted", request["build_id"], "receipt.json"
                    )
                else:
                    remote_relative = remote_join(
                        round_str, "results", request["build_id"], name
                    )
                dest = temp_dir / name
                _run_transport(
                    ctx,
                    _scp_args(
                        ctx,
                        [f"{ep.alias}:{remote_relative}"],
                        str(dest),
                        verbose=True,
                    ),
                    stage="collect",
                    expected_fpr=ident["host_key_sha256"],
                )
        for entry in files:
            local_file = temp_dir / entry["name"]
            data = read_regular_file(
                local_file, MAX_RESULT_FILE_BYTES + MAX_MANIFEST_BYTES, "collect"
            )
            if len(data) != entry["size"] or sha256_bytes(data) != entry["sha256"]:
                raise TransferError("collect", "collected file differs from remote manifest")
        receipt_raw = read_regular_file(temp_dir / "receipt.json", MAX_MANIFEST_BYTES, "receipt")
        receipt, receipt_sha = validate_receipt(
            receipt_raw,
            request,
            request_sha,
            expected_receiver=_receiver_expected(ctx, role[:-len("-local")] if local_role else role, target_id),
        )
        receipt_entry = next(e for e in files if e["name"] == "receipt.json")
        if receipt_sha != receipt_entry["sha256"] or receipt_sha != prepared.get("receipt_sha256"):
            raise TransferError("collect", "receipt digest differs from prepared manifest")
        _validate_receipt_files_against_archive(receipt)
        names = [e["name"] for e in files]
        receipt_files = _validate_receipt_files_against_archive(receipt)
        value_entry = next(
            (e for e in receipt_files if e.get("path") == "value.txt"), None
        )
        outcome = _classify_result_files(
            temp_dir, names, request, request_sha, receipt_sha,
            expected_value_sha=value_entry["sha256"] if value_entry is not None else None,
        )
        state = outcome["state"]
        exit_code = 0
        ok = True
        if state == "accepted_not_run":
            if require_result:
                state = "pending_result"
                ok = False
                exit_code = 3
        elif state == "business_pass":
            pass
        elif state == "business_fail":
            ok = False
            exit_code = 4
        elif state == "internal_failure":
            ok = False
            exit_code = 5
        elif state == "result_invalid":
            ok = False
            exit_code = 6
        else:
            raise TransferError("collect", "unknown collect outcome")
        summary = {
            "ok": ok,
            "command": "collect",
            "state": state,
            "require_result": require_result,
            "complete": state not in ("accepted_not_run", "pending_result"),
            "target_id": target_id,
            "request_id": request["request_id"],
            "request_sha256": request_sha,
            "build_id": request["build_id"],
            "run_id": request["run_id"],
            "direction": request["direction"],
            "route": route,
            "receipt_sha256": receipt_sha,
            "files": files,
            "output": str(out_path),
        }
        if "result_sha256" in outcome:
            summary["result_sha256"] = outcome["result_sha256"]
        for key in ("exit_code", "consumer_status", "expected_value", "observed_value", "failure_reason"):
            if key in outcome:
                summary[key] = outcome[key]
        collection = {
            "schema_version": 1,
            "plan_id": PLAN_ID,
            "collected_at": utc_now(),
            "request_id": request["request_id"],
            "request_sha256": request_sha,
            "receipt_sha256": receipt_sha,
            "build_id": request["build_id"],
            "run_id": request["run_id"],
            "target_id": target_id,
            "direction": request["direction"],
            "state": state,
            "require_result": require_result,
            "complete": state not in ("accepted_not_run", "pending_result"),
            "files": files,
            "result_sha256": outcome.get("result_sha256"),
        }
        if out_path.exists():
            if is_link_like(out_path) or not out_path.is_dir():
                raise TransferError("collect_out", "existing output path is not a real directory")
            prev_raw = read_regular_file(out_path / "collection.json", MAX_REQUEST_BYTES, "collection")
            previous = _expect_dict(strict_json_bytes(prev_raw), "collection_out", "previous collection")
            if (
                previous.get("schema_version") != 1
                or previous.get("plan_id") != PLAN_ID
                or previous.get("request_id") != request["request_id"]
                or previous.get("request_sha256") != request_sha
                or previous.get("receipt_sha256") != receipt_sha
            ):
                raise TransferError("collect_out", "existing output belongs to another collection")
            existing: dict[str, str] = {}
            allowed_out = {"collection.json", "receipt.json", *ALLOWED_RESULT_FILES}
            for child in out_path.iterdir():
                if child.name not in allowed_out or child.is_dir() or is_link_like(child):
                    raise TransferError("collect_out", "existing output has unexpected entries")
                if child.name == "collection.json":
                    continue
                raw_existing = read_regular_file(child, MAX_RESULT_FILE_BYTES + MAX_MANIFEST_BYTES, "collect_out")
                existing[child.name] = sha256_bytes(raw_existing)
            remote_map = {e["name"]: e["sha256"] for e in files}
            for name, digest in existing.items():
                if remote_map.get(name) != digest:
                    raise TransferError("collect_out", "existing output differs from remote collection")
            if set(existing) == set(remote_map):
                summary["already_collected"] = True
                summary["output"] = str(out_path)
                return summary, exit_code
            if (
                set(existing) < set(remote_map)
                and previous.get("state") in ("accepted_not_run", "pending_result")
                and set(existing) | (set(remote_map) & set(ALLOWED_RESULT_FILES)) == set(remote_map)
            ):
                for name in sorted(set(remote_map) - set(existing)):
                    data = read_regular_file(temp_dir / name, MAX_RESULT_FILE_BYTES, "collect")
                    write_exclusive(out_path / name, data, 0o600)
                atomic_write_json(out_path / "collection.json", collection)
                summary["updated"] = True
                summary["output"] = str(out_path)
                return summary, exit_code
            raise TransferError("collect_out", "existing output cannot be advanced to this collection")
        atomic_write_json(temp_dir / "collection.json", collection)
        if out_path.exists():
            raise TransferError("collect_out", "output path appeared concurrently")
        try:
            os.rename(temp_dir, out_path)
            temp_dir = None
        except OSError as exc:
            raise TransferError("collect_out", "cannot atomically publish collection output") from exc
        return summary, exit_code
    finally:
        if temp_dir is not None and temp_dir.exists():
            shutil.rmtree(temp_dir, ignore_errors=True)


def return_sdk_local(
    ctx: ProfileContext,
    target_id: str,
    request_path: str | Path,
    attempt_id: str,
    route: str = "direct",
    reason: str | None = None,
) -> dict:
    raw, request, request_sha = load_request_file(request_path)
    validate_id(target_id, "target id")
    validate_id(attempt_id, "attempt id")
    if target_id not in ctx.profile["targets"]:
        raise TransferError("target", "selected target is not registered")
    if request["target_id"] != target_id:
        raise TransferError("request", "SDK return target differs from selected target")
    if request["direction"] != "aunix-to-spark" or request["purpose"] != "sdk-return":
        raise TransferError("request", "return-sdk requires an Aunix-to-Spark SDK request")
    if request["payload_machine"] != ctx.profile["targets"][target_id]["machine"]:
        raise TransferError("request", "SDK payload machine differs from guest registration")
    if route not in ("direct", "relay"):
        raise TransferError("request", "invalid SDK return route")
    reason = _valid_reason(reason, required=(route == "relay"))
    base_env = {
        "protocol": PROTOCOL,
        "target_id": target_id,
        "attempt_id": attempt_id,
        "request_b64": request_b64(raw),
        "request_sha256": request_sha,
    }
    if route == "direct":
        if ctx.profile["node_id"] == "aunix":
            result = return_sdk_direct_local(
                ctx,
                {
                    **base_env,
                    "op": "return-sdk-direct",
                    "route": "direct",
                    "initiator": "aunix",
                },
            )
            result["route_reason"] = reason
            result["command"] = "return-sdk"
            result["ok"] = True
            return result
        if ctx.profile["node_id"] != "windows":
            raise TransferError("role", "direct SDK return must start on Windows or Aunix")
        target, target_ident = binding_for(ctx, "target", target_id)
        ep = endpoint_for(ctx, "target", target_id, "from_windows")
        probe_endpoint(ctx, ep, target_ident, target_id)
        result, _fpr = remote_call(
            ctx,
            ep,
            {
                **base_env,
                "op": "return-sdk-direct",
                "profile_path": ep.profile_path,
                "route": "direct",
                "initiator": "aunix",
            },
            target_ident["host_key_sha256"],
            stage="return-sdk",
            mutating=True,
        )
        result["route_reason"] = reason
        result["command"] = "return-sdk"
        result["ok"] = True
        return result
    if ctx.profile["node_id"] != "windows":
        raise TransferError("role", "SDK relay return must run on Windows")
    target, target_ident = binding_for(ctx, "target", target_id)
    spark, spark_ident = binding_for(ctx, "spark", target_id)
    target_ep = endpoint_for(ctx, "target", target_id, "from_windows")
    spark_ep = endpoint_for(ctx, "spark", target_id, "from_windows")
    probe_endpoint(ctx, target_ep, target_ident, target_id)
    spark_probe = probe_endpoint(ctx, spark_ep, spark_ident, target_id)
    _check_existing_roots(spark_probe["probe"], "spark.inbox_root", writable=True)
    _inspect_export_remote(
        ctx, target_ep, "target", target_id, request, request_sha, raw, target_ident
    )
    common = {
        "profile_path": spark_ep.profile_path,
        "target_id": target_id,
        "role": "spark",
        "route": "relay",
        "attempt_id": attempt_id,
        "initiator": "windows",
        "request_b64": request_b64(raw),
        "request_sha256": request_sha,
    }
    prepared, _fpr = remote_call(
        ctx,
        spark_ep,
        {"protocol": PROTOCOL, "op": "prepare-incoming", **common},
        spark_ident["host_key_sha256"],
        stage="prepare",
        mutating=True,
    )
    if prepared.get("state") == "already_accepted":
        prepared["route_reason"] = reason
        prepared["command"] = "return-sdk"
        prepared["ok"] = True
        return prepared
    if prepared.get("state") != "prepared":
        raise TransferError("protocol", "remote prepare returned unexpected state")
    source_dir = _export_dir_string(target, request["build_id"])
    destination_dir = remote_join(
        spark["inbox_root"], target_id, request["run_id"], "incoming", attempt_id
    )
    _push_files_relay(
        ctx,
        target["from_windows"],
        source_dir,
        spark["from_windows"],
        destination_dir,
        target_ident["host_key_sha256"],
        spark_ident["host_key_sha256"],
    )
    committed, _fpr = remote_call(
        ctx,
        spark_ep,
        {"protocol": PROTOCOL, "op": "commit-incoming", **common},
        spark_ident["host_key_sha256"],
        stage="commit",
        mutating=True,
    )
    committed["route_reason"] = reason
    committed["command"] = "return-sdk"
    committed["ok"] = True
    return committed


HELPER_OPS = {
    "probe": helper_probe,
    "inspect-export": helper_inspect_export,
    "prepare-incoming": helper_prepare_incoming,
    "commit-incoming": helper_commit_incoming,
    "receive-pull": receive_pull_local,
    "check-pull": check_pull_local,
    "return-sdk-direct": return_sdk_direct_local,
    "status": helper_status,
    "prepare-collect": helper_prepare_collect,
}


def decode_helper_envelope(raw: bytes) -> dict:
    if len(raw) > MAX_REQUEST_BYTES * 3:
        raise TransferError("protocol", "helper request exceeds size limit")
    obj = _expect_dict(strict_json_bytes(raw), "protocol", "helper request")
    if obj.get("protocol") != PROTOCOL:
        raise TransferError("protocol", "helper protocol mismatch")
    op = obj.get("op")
    if not isinstance(op, str) or (op != "ping" and op not in HELPER_OPS):
        raise TransferError("protocol", "unknown helper operation")
    return obj


def handle_helper_operation(raw: bytes) -> dict:
    try:
        envelope = decode_helper_envelope(raw)
        op = envelope["op"]
        if op == "ping":
            result = {
                "tool": "aunix_transfer",
                "plan_id": PLAN_ID,
                "tool_version": TOOL_VERSION,
                "python": platform.python_version(),
                "helper_sha256": script_sha256(),
            }
        else:
            profile_path = envelope.get("profile_path")
            if not isinstance(profile_path, str) or not REMOTE_EXE_RE.fullmatch(profile_path):
                raise TransferError("profile", "remote helper requires an absolute registered profile path")
            if not os.path.exists(profile_path):
                raise TransferError("profile", "remote profile is missing")
            ctx = load_profile_context(profile_path)
            result = HELPER_OPS[op](ctx, envelope)
        return {
            "protocol": PROTOCOL,
            "helper_sha256": script_sha256(),
            "ok": True,
            "result": result,
        }
    except TransferError as exc:
        return {
            "protocol": PROTOCOL,
            "helper_sha256": script_sha256(),
            "ok": False,
            "stage": exc.stage,
            "detail": exc.detail,
        }
    except Exception as exc:  # noqa: BLE001 - helper must not leak partial failures as success
        if os.environ.get("AUNIX_TRANSFER_DEBUG"):
            import traceback

            traceback.print_exc(file=sys.stderr)
        return {
            "protocol": PROTOCOL,
            "helper_sha256": script_sha256(),
            "ok": False,
            "stage": "internal",
            "detail": f"remote helper internal failure ({type(exc).__name__})",
        }


def _emit_json(obj: dict, stream=None) -> None:
    target_stream = stream or sys.stdout
    target_stream.write(
        json.dumps(obj, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n"
    )
    target_stream.flush()


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="aunix_transfer.py",
        description="M3.5 X0 isolated Spark/Aunix transfer and result collection",
    )
    parser.add_argument("--version", action="version", version=f"aunix_transfer {TOOL_VERSION} ({PLAN_ID})")
    subs = parser.add_subparsers(dest="command", required=True)

    def add_timeout(sp):
        sp.add_argument("--timeout", type=float, default=DEFAULT_TOTAL_TIMEOUT)

    def add_profile(sp):
        sp.add_argument("--profile", required=True)

    sp = subs.add_parser("remote-helper", help="fixed remote helper entry (JSON on stdin)")
    subs.add_parser("restricted-read-helper", help=argparse.SUPPRESS)

    sp = subs.add_parser("preflight", help="verify selected registered route and identities")
    add_profile(sp)
    sp.add_argument("--target", required=True)
    sp.add_argument("--route", choices=("pull", "relay", "dev-tunnel"), default="pull")
    add_timeout(sp)

    sp = subs.add_parser("seal", help="freeze a source directory into an immutable export")
    sp.add_argument("--source", required=True)
    sp.add_argument("--out", required=True)
    sp.add_argument("--kind", required=True)
    sp.add_argument("--build-id", required=True)
    sp.add_argument("--revision", required=True)
    sp.add_argument("--payload-machine", default="x86_64")
    sp.add_argument("--abi")

    sp = subs.add_parser("request", help="write an immutable request bound to a manifest digest")
    add_profile(sp)
    sp.add_argument("--target", required=True)
    sp.add_argument("--build-id", required=True)
    sp.add_argument("--kind", required=True)
    sp.add_argument("--revision", required=True)
    sp.add_argument("--manifest-sha256", required=True)
    sp.add_argument("--run-id", required=True)
    sp.add_argument("--out", required=True)
    sp.add_argument("--direction", choices=tuple(sorted(DIRECTIONS)), default="spark-to-aunix")
    sp.add_argument("--route", choices=("dev-tunnel",))
    sp.add_argument("--payload-machine", default="x86_64")
    sp.add_argument("--abi")
    sp.add_argument("--expect-value")
    add_timeout(sp)

    sp = subs.add_parser("deliver", help="deliver one request attempt through pull, relay or dev-tunnel")
    add_profile(sp)
    sp.add_argument("--target", required=True)
    sp.add_argument("--request", required=True)
    sp.add_argument("--attempt-id", required=True)
    sp.add_argument("--route", choices=("pull", "relay", "dev-tunnel"), default="pull")
    sp.add_argument("--reason")
    add_timeout(sp)

    sp = subs.add_parser("status", help="query receiver authority for a request without mutation")
    add_profile(sp)
    sp.add_argument("--target", required=True)
    sp.add_argument("--request", required=True)
    sp.add_argument("--route", choices=("pull", "relay", "dev-tunnel", "direct"))
    add_timeout(sp)

    sp = subs.add_parser("collect", help="retrieve receipt and allowed result files, then validate")
    add_profile(sp)
    sp.add_argument("--target", required=True)
    sp.add_argument("--request", required=True)
    sp.add_argument("--route", choices=("pull", "relay", "dev-tunnel", "direct"))
    sp.add_argument("--out")
    sp.add_argument("--require-result", action="store_true")
    add_timeout(sp)

    sp = subs.add_parser("return-sdk", help="return approved SDK material from Aunix to Spark inbox")
    add_profile(sp)
    sp.add_argument("--target", required=True)
    sp.add_argument("--request", required=True)
    sp.add_argument("--attempt-id", required=True)
    sp.add_argument("--route", choices=("direct", "relay"), default="direct")
    sp.add_argument("--reason")
    add_timeout(sp)
    return parser


def _load_ctx(args: argparse.Namespace) -> ProfileContext:
    return load_profile_context(args.profile, timeout=args.timeout)


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    try:
        if args.command == "remote-helper":
            raw = sys.stdin.buffer.read(MAX_REQUEST_BYTES * 3 + 1)
            response = handle_helper_operation(raw)
            sys.stdout.write(compact_json_bytes(response).decode("utf-8") + "\n")
            sys.stdout.flush()
            return 0
        if args.command == "restricted-read-helper":
            return restricted_read_helper_main()
        if args.command == "seal":
            result = seal_source(
                args.source,
                args.out,
                build_id=args.build_id,
                revision=args.revision,
                kind=args.kind,
                payload_machine=args.payload_machine,
                abi=args.abi,
            )
            result.update({"ok": True, "command": "seal"})
            _emit_json(result)
            return 0
        ctx = _load_ctx(args)
        if args.command == "preflight":
            result = preflight_local(ctx, args.target, args.route)
        elif args.command == "request":
            request = make_request(
                ctx,
                target_id=args.target,
                build_id=args.build_id,
                kind=args.kind,
                revision=args.revision,
                manifest_sha256=args.manifest_sha256,
                run_id=args.run_id,
                direction=args.direction,
                route=args.route,
                payload_machine=args.payload_machine,
                abi=args.abi,
                expect_value=args.expect_value,
            )
            written = write_request_file(request, args.out)
            result = {**request, **written, "ok": True, "command": "request"}
        elif args.command == "deliver":
            result = deliver_local(
                ctx,
                args.target,
                args.request,
                args.attempt_id,
                route=args.route,
                reason=args.reason,
            )
            result["ok"] = True
            result["command"] = "deliver"
        elif args.command == "status":
            result = status_local(ctx, args.target, args.request, route=args.route)
        elif args.command == "collect":
            result, code = collect_local(
                ctx,
                args.target,
                args.request,
                route=args.route,
                out=args.out,
                require_result=args.require_result,
            )
            _emit_json(result)
            return code
        elif args.command == "return-sdk":
            result = return_sdk_local(
                ctx,
                args.target,
                args.request,
                args.attempt_id,
                route=args.route,
                reason=args.reason,
            )
            result.setdefault("ok", True)
            result.setdefault("command", "return-sdk")
        else:
            raise TransferError("cli", "unknown command")
        _emit_json(result)
        return 0
    except TransferError as exc:
        _emit_json(
            {
                "ok": False,
                "command": getattr(args, "command", None),
                "stage": exc.stage,
                "detail": exc.detail,
            },
            stream=sys.stderr,
        )
        return 2
    except KeyboardInterrupt:
        _emit_json(
            {"ok": False, "command": getattr(args, "command", None), "stage": "interrupt",
             "detail": "operation interrupted"},
            stream=sys.stderr,
        )
        return 130


if __name__ == "__main__":
    raise SystemExit(main())
