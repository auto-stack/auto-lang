#!/usr/bin/env python3
"""Independent X0 baseline fixture for real Spark/Aunix transfer validation."""

from __future__ import annotations

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile

PLAN_ID = "PLAN-1389"


def utc_now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%fZ")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def emit(obj: dict, stream=None) -> None:
    (stream or sys.stdout).write(
        json.dumps(obj, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n"
    )


def error(stage: str, detail: str, code: int = 2) -> int:
    emit({"ok": False, "stage": stage, "detail": detail}, sys.stderr)
    return code


def write_new(path: Path, data: bytes) -> None:
    flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL
    if hasattr(os, "O_BINARY"):
        flags |= os.O_BINARY
    fd = os.open(str(path), flags, 0o600)
    with os.fdopen(fd, "wb") as fh:
        fh.write(data)


def command_make(args: argparse.Namespace) -> int:
    if args.version not in ("v1", "v2"):
        return error("usage", "version must be v1 or v2")
    expected = "42" if args.version == "v1" else "43"
    out = Path(args.out).resolve()
    if out.exists() or out.is_symlink():
        return error("make", "fixture output already exists")
    out.parent.mkdir(parents=True, exist_ok=True)
    stage = Path(tempfile.mkdtemp(prefix=f".fixture-{args.version}-", dir=str(out.parent)))
    try:
        contents = {
            "value.txt": (f"{expected}\n").encode("ascii"),
            "nested/说明 文件.txt": "X0 fixture — 中文与空格\n".encode("utf-8"),
            "nested/deep/a b c.txt": b"nested path with spaces\n",
            "empty.bin": b"",
            "data.bin": bytes(range(256)) + b"\x00\xff\x80",
            "bin/run.sh": b"#!/bin/sh\ncat \"$(dirname \"$0\")/../value.txt\"\n",
        }
        executable = {"bin/run.sh"}
        for rel, data in sorted(contents.items()):
            path = stage / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            write_new(path, data)
            os.chmod(path, 0o755 if rel in executable else 0o644)
        if out.exists():
            return error("make", "fixture output appeared concurrently")
        os.rename(stage, out)
        emit(
            {
                "ok": True,
                "command": "make",
                "version": args.version,
                "expected_value": expected,
                "out": str(out),
                "files": sorted(contents),
            }
        )
        return 0
    except OSError as exc:
        shutil.rmtree(stage, ignore_errors=True)
        return error("make", f"cannot create fixture: {exc.strerror or exc}")


def read_json(path: Path) -> tuple[dict, bytes]:
    raw = path.read_bytes()
    if len(raw) > 4 * 1024 * 1024:
        raise ValueError("JSON file too large")
    obj = json.loads(raw.decode("utf-8"))
    if not isinstance(obj, dict):
        raise ValueError("JSON value is not an object")
    return obj, raw


def command_consume(args: argparse.Namespace) -> int:
    inp = Path(args.input).resolve()
    out = Path(args.out).resolve()
    if out.exists() or out.is_symlink():
        return error("consume", "result output already exists")
    if not inp.is_dir():
        return error("consume", "accepted input directory is missing")
    receipt_path = inp.parent / "receipt.json"
    try:
        receipt, receipt_raw = read_json(receipt_path)
    except (OSError, ValueError, UnicodeDecodeError) as exc:
        return error("consume", f"cannot read adjacent receipt: {exc}")
    required = (
        "request_id",
        "request_sha256",
        "run_id",
        "build_id",
        "target_id",
        "direction",
        "status",
    )
    if (
        receipt.get("schema_version") != 1
        or receipt.get("plan_id") != PLAN_ID
        or receipt.get("status") != "accepted"
        or any(key not in receipt for key in required)
    ):
        return error("consume", "adjacent receipt does not describe an accepted X0 candidate")
    receipt_sha = sha256_bytes(receipt_raw)
    started = utc_now()
    exit_code = 0
    status = "passed"
    stdout_bytes = b""
    stderr_bytes = b""
    observed = None
    value_digest = "0" * 64
    failure_reason = None
    expected = args.expect
    try:
        value_path = inp / "value.txt"
        if value_path.is_symlink() or not value_path.is_file():
            raise AssertionError("baseline value.txt is missing or not regular")
        raw_value = value_path.read_bytes()
        value_digest = sha256_bytes(raw_value)
        observed = raw_value.decode("utf-8").strip()
        if args.fail_internal:
            raise AssertionError("intentional internal assertion for X0 failure collection")
        if observed == expected:
            stdout_bytes = f"value={observed}\n".encode("utf-8")
            stderr_bytes = b""
            exit_code = 0
            status = "passed"
        else:
            stdout_bytes = f"value={observed}\n".encode("utf-8")
            stderr_bytes = f"expected {expected} observed {observed}\n".encode("utf-8")
            exit_code = 7
            status = "failed"
            failure_reason = "observed fixture value differs from independent expectation"
    except AssertionError as exc:
        exit_code = 101
        status = "internal_error"
        failure_reason = str(exc)
        stderr_bytes = f"assertion failure: {failure_reason}\n".encode("utf-8")
        stdout_bytes = b""
    except (OSError, UnicodeError) as exc:
        exit_code = 101
        status = "internal_error"
        failure_reason = f"fixture read failure: {type(exc).__name__}"
        stderr_bytes = f"internal failure: {failure_reason}\n".encode("utf-8")
        stdout_bytes = b""
    result = {
        "schema_version": 1,
        "plan_id": PLAN_ID,
        "kind": "fixture-consumer",
        "request_id": receipt["request_id"],
        "request_sha256": receipt["request_sha256"],
        "receipt_sha256": receipt_sha,
        "run_id": receipt["run_id"],
        "build_id": receipt["build_id"],
        "target_id": receipt["target_id"],
        "direction": receipt["direction"],
        "exit_code": exit_code,
        "status": status,
        "expected_value": expected,
        "observed_value": observed,
        "value_file_sha256": value_digest,
        "stdout_sha256": sha256_bytes(stdout_bytes),
        "stderr_sha256": sha256_bytes(stderr_bytes),
        "failure_reason": failure_reason,
        "execution_count": 1,
        "started_at": started,
        "finished_at": utc_now(),
    }
    out.parent.mkdir(parents=True, exist_ok=True)
    stage = Path(tempfile.mkdtemp(prefix=f".consume-{status}-", dir=str(out.parent)))
    try:
        write_new(stage / "stdout.txt", stdout_bytes)
        write_new(stage / "stderr.txt", stderr_bytes)
        write_new(
            stage / "result.json",
            (json.dumps(result, ensure_ascii=False, sort_keys=True, indent=2) + "\n").encode(
                "utf-8"
            ),
        )
        if out.exists():
            return error("consume", "result output appeared concurrently")
        os.rename(stage, out)
    except OSError as exc:
        shutil.rmtree(stage, ignore_errors=True)
        return error("consume", f"cannot publish consumer result: {exc.strerror or exc}")
    sys.stdout.buffer.write(stdout_bytes)
    sys.stdout.buffer.flush()
    sys.stderr.buffer.write(stderr_bytes)
    sys.stderr.buffer.flush()
    return exit_code


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="X0 baseline fixture")
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("make", help="create v1/v2 baseline source directory")
    p.add_argument("--version", required=True)
    p.add_argument("--out", required=True)
    p = sub.add_parser("consume", help="consume an accepted fixture candidate")
    p.add_argument("--input", required=True)
    p.add_argument("--expect", required=True)
    p.add_argument("--out", required=True)
    p.add_argument("--fail-internal", action="store_true")
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.command == "make":
        return command_make(args)
    if args.command == "consume":
        return command_consume(args)
    return error("usage", "unknown command")


if __name__ == "__main__":
    raise SystemExit(main())
