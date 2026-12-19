#!/usr/bin/env python3
"""Offline correctness tests for the M3.5 X0 transfer tool (PLAN-1389)."""

from __future__ import annotations

import base64
import contextlib
import copy
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
SCRIPTS = ROOT / "scripts"
TESTS = Path(__file__).resolve().parent
for entry in (str(SCRIPTS), str(TESTS)):
    if entry not in sys.path:
        sys.path.insert(0, entry)

import aunix_transfer as at
import aunix_transfer_fixture as fixture

REV = "a" * 40


def make_request_dict(
    manifest_sha: str,
    *,
    build_id: str = "x0-v1",
    run_id: str = "r01",
    kind: str = "fixture",
    abi: str = "fixture-1",
    payload_machine: str = "x86_64",
    purpose: str = "delivery",
    direction: str = "spark-to-aunix",
    route: str | None = None,
    expect: str | None = "42",
) -> dict:
    core = {
        "schema_version": 1,
        "plan_id": "PLAN-1389",
        "purpose": purpose,
        "direction": direction,
        "target_id": "vm-a",
        "run_id": run_id,
        "build_id": build_id,
        "kind": kind,
        "revision": REV,
        "manifest_sha256": manifest_sha,
        "payload_machine": payload_machine,
        "abi": abi,
        "route": route,
        "expected": {"fixture_value": expect} if expect is not None else None,
    }
    core["request_id"] = "req-" + at.sha256_bytes(at.compact_json_bytes(core))[:24]
    return at.validate_request_obj(core)


class X0Case(unittest.TestCase):
    maxDiff = None

    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory(prefix="x0-unit-")
        self.base = Path(self.tmp.name).resolve()
        self.machine = at.local_machine_name()
        self.local_os = at.local_os_name()
        self.local_system = at.local_system_identity()
        self.local_instance = at.local_instance_digest()
        self._seq = 0

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def fp(self, label: str) -> str:
        digest = hashlib.sha384(label.encode("utf-8")).digest()[:32]
        return "SHA256:" + base64.b64encode(digest).decode("ascii").rstrip("=")

    def identity(
        self, label: str, *, machine: str, os_name: str, local: bool = False,
        system: str | None = None,
    ) -> dict:
        ident = {
            "host_key_sha256": self.fp(label),
            "machine": machine,
            "os": os_name,
        }
        if local:
            ident["system"] = self.local_system
            if self.local_instance:
                ident["instance_digest"] = self.local_instance
        elif system is not None:
            ident["system"] = system
        return ident

    def make_profile(
        self, node_id: str = "aunix", *, directory: str | None = None,
        mutate: callable | None = None,
    ) -> tuple[Path, dict, Path]:
        self._seq += 1
        cfg_dir = self.base / (directory or f"config-{node_id}-{self._seq}")
        cfg_dir.mkdir(parents=True, exist_ok=True)
        spark_export = self.base / "spark" / "export"
        spark_inbox = self.base / "spark" / "inbox"
        target_scope = self.base / "aunix" / "guest-a"
        target_export = target_scope / "export"
        for path in (spark_export, spark_inbox, target_scope, target_export):
            path.mkdir(parents=True, exist_ok=True)
        readiness = "PLAN-1389 Spark export readiness\n"
        readiness_path = spark_export / "readiness.txt"
        readiness_path.write_bytes(readiness.encode("utf-8"))
        if node_id == "aunix":
            spark_ident = self.identity("spark-unit", machine="aarch64", os_name="linux")
            target_ident = self.identity("target-unit", machine=self.machine, os_name=self.local_os, local=True)
            target_machine = self.machine
            target_os = self.local_os
        elif node_id == "spark":
            spark_ident = self.identity("spark-unit", machine=self.machine, os_name=self.local_os, local=True)
            target_ident = self.identity("target-unit", machine=self.machine, os_name="linux")
            target_machine = self.machine
            target_os = "linux"
        else:
            spark_ident = self.identity("spark-unit", machine=self.machine, os_name="linux")
            target_ident = self.identity("target-unit", machine=self.machine, os_name="linux",
                                         system="test-target-system")
            target_machine = self.machine
            target_os = "linux"
        registry = {
            "schema_version": 1,
            "plan_id": "PLAN-1389",
            "identities": {"spark-id": spark_ident, "target-id": target_ident},
        }
        profile = {
            "schema_version": 1,
            "plan_id": "PLAN-1389",
            "node_id": node_id,
            "identity_registry": "identities.json",
            "spark": {
                "from_windows": "spark-build",
                "from_guest": "spark-read",
                "identity_ref": "spark-id",
                "machine": spark_ident["machine"],
                "os": spark_ident["os"],
                "export_root": spark_export.as_posix(),
                "inbox_root": spark_inbox.as_posix(),
                "readiness_file": readiness_path.as_posix(),
                "readiness_sha256": at.sha256_bytes(readiness.encode("utf-8")),
                "remote_profile": "/remote/config/spark.profile.json",
                "python": "/usr/bin/python3",
                "helper": "/remote/tools/scripts/aunix_transfer.py",
            },
            "targets": {
                "vm-a": {
                    "from_windows": "aunix-a",
                    "from_guest": "aunix",
                    "identity_ref": "target-id",
                    "machine": target_machine,
                    "os": target_os,
                    "scope": target_scope.as_posix(),
                    "export_root": target_export.as_posix(),
                    "remote_profile": "/remote/config/aunix.profile.json",
                    "python": "/nix/store/python/bin/python3",
                    "helper": "/remote/tools/scripts/aunix_transfer.py",
                }
            },
        }
        if mutate is not None:
            mutate(profile, registry)
        (cfg_dir / "identities.json").write_text(json.dumps(registry, ensure_ascii=False), encoding="utf-8")
        profile_path = cfg_dir / "profile.json"
        profile_path.write_text(json.dumps(profile, ensure_ascii=False), encoding="utf-8")
        return profile_path, profile, cfg_dir

    def ctx(self, profile_path: Path, **kwargs) -> at.ProfileContext:
        return at.load_profile_context(profile_path, **kwargs)

    def source_dir(self, version: str = "v1") -> Path:
        self._seq += 1
        out = self.base / f"source-{version}-{self._seq}"
        proc = subprocess.run(
            [sys.executable, "-B", str(TESTS / "aunix_transfer_fixture.py"),
             "make", "--version", version, "--out", str(out)],
            capture_output=True, text=True, timeout=10,
        )
        if proc.returncode != 0:
            self.fail(f"fixture make failed: {proc.stderr}")
        self.assertEqual(json.loads(proc.stdout)["expected_value"], "42" if version == "v1" else "43")
        return out

    def seal(
        self, version: str = "v1", build_id: str = "x0-v1",
        export_name: str = "export", payload_machine: str | None = None,
        kind: str = "fixture", abi: str | None = None,
    ) -> tuple[Path, dict, Path]:
        source = self.source_dir(version)
        export_root = self.base / export_name
        out = export_root / build_id
        abi = abi or ("fixture-1" if kind == "fixture" else "sdk-fixture-1")
        summary = at.seal_source(
            source, out, build_id=build_id, revision=REV, kind=kind,
            payload_machine=payload_machine or self.machine, abi=abi,
        )
        return source, summary, out

    def write_request(self, req: dict, name: str = "pull.json") -> tuple[Path, bytes, str]:
        self._seq += 1
        out = self.base / f"requests-{self._seq}" / name
        written = at.write_request_file(req, out)
        raw, parsed, sha = at.load_request_file(out)
        self.assertEqual(written["request_sha256"], sha)
        self.assertEqual(parsed, req)
        return out, raw, sha

    def prepare_attempt(
        self, ctx: at.ProfileContext, req: dict, sha: str, attempt_id: str,
        export_dir: Path, *, route: str = "relay", role: str = "target",
        target_id: str = "vm-a", initiator: str = "windows",
    ) -> at.ProfileContext | Path:
        prepared = at.prepare_incoming_local(
            ctx, req, sha, target_id=target_id, role=role, route=route,
            attempt_id=attempt_id, initiator=initiator,
        )
        if prepared.get("state") == "already_accepted":
            return prepared
        self.assertEqual(prepared["state"], "prepared")
        round_dir = at.receiver_round_dir(ctx, req)
        attempt_dir = round_dir / "incoming" / attempt_id
        for name in ("transfer.json", "payload.tar"):
            (attempt_dir / name).write_bytes((export_dir / name).read_bytes())
        return attempt_dir

    def commit(
        self, ctx: at.ProfileContext, req: dict, sha: str, attempt_id: str, *,
        route: str = "relay", role: str = "target", target_id: str = "vm-a",
        initiator: str = "windows",
    ) -> dict:
        return at.commit_incoming_local(
            ctx, req, sha, target_id=target_id, role=role, route=route,
            attempt_id=attempt_id, initiator=initiator,
        )

    def accept(
        self, ctx: at.ProfileContext, req: dict, sha: str, attempt_id: str,
        export_dir: Path, *, route: str = "relay", role: str = "target",
        target_id: str = "vm-a", initiator: str = "windows",
    ) -> dict:
        out = self.prepare_attempt(
            ctx, req, sha, attempt_id, export_dir, route=route, role=role,
            target_id=target_id, initiator=initiator,
        )
        self.assertIsInstance(out, Path)
        return self.commit(
            ctx, req, sha, attempt_id, route=route, role=role,
            target_id=target_id, initiator=initiator,
        )

    def round_dir(self, ctx: at.ProfileContext, req: dict) -> Path:
        return at.receiver_round_dir(ctx, req)

    def consume(
        self, ctx: at.ProfileContext, req: dict, expect: str,
        result_name: str | None = None, *, fail_internal: bool = False,
    ) -> tuple[int, Path, bytes, bytes]:
        round_dir = self.round_dir(ctx, req)
        result_dir = round_dir / "results" / (result_name or req["build_id"])
        payload = round_dir / "accepted" / req["build_id"] / "payload"
        argv = [sys.executable, "-B", str(TESTS / "aunix_transfer_fixture.py"),
                "consume", "--input", str(payload), "--expect", expect,
                "--out", str(result_dir)]
        if fail_internal:
            argv.append("--fail-internal")
        proc = subprocess.run(argv, capture_output=True, timeout=10)
        return proc.returncode, result_dir, proc.stdout, proc.stderr


class ScriptedRunner:
    def __init__(self, handler):
        self.handler = handler
        self.calls = []

    def run(self, argv, input_data=None, timeout=None):
        self.calls.append((list(argv), input_data, timeout))
        return self.handler(argv, input_data)


class FixtureAndSealTests(X0Case):
    def test_fixture_make_versions_and_file_types(self) -> None:
        v1 = self.source_dir("v1")
        v2 = self.source_dir("v2")
        self.assertEqual((v1 / "value.txt").read_bytes(), b"42\n")
        self.assertEqual((v2 / "value.txt").read_bytes(), b"43\n")
        self.assertEqual((v1 / "nested/说明 文件.txt").read_bytes().decode("utf-8"),
                         "X0 fixture — 中文与空格\n")
        self.assertEqual((v1 / "nested/deep/a b c.txt").read_bytes(), b"nested path with spaces\n")
        self.assertEqual((v1 / "empty.bin").read_bytes(), b"")
        self.assertEqual((v1 / "data.bin").read_bytes(), bytes(range(256)) + b"\x00\xff\x80")
        self.assertEqual(
            sorted(p.relative_to(v1).as_posix() for p in v1.rglob("*") if p.is_file()),
            sorted(p.relative_to(v2).as_posix() for p in v2.rglob("*") if p.is_file()),
        )

    def test_seal_manifest_digest_and_types(self) -> None:
        source, summary, export_dir = self.seal()
        transfer_path = export_dir / "transfer.json"
        actual_sha = at.sha256_bytes(transfer_path.read_bytes())
        self.assertEqual(summary["manifest_sha256"], actual_sha)
        manifest = json.loads(transfer_path.read_text(encoding="utf-8"))
        self.assertEqual(manifest["build_id"], "x0-v1")
        self.assertEqual(manifest["revision"], REV)
        self.assertEqual(manifest["archive"]["bytes"], (export_dir / "payload.tar").stat().st_size)
        self.assertEqual(manifest["archive"]["sha256"], at.sha256_file(export_dir / "payload.tar"))
        self.assertEqual(len(manifest["files"]), 6)
        paths = [entry["path"] for entry in manifest["files"]]
        self.assertEqual(paths, sorted(paths))
        self.assertNotIn("transfer.json", paths)
        self.assertIn("nested/说明 文件.txt", paths)
        self.assertIn("empty.bin", paths)
        self.assertIn("data.bin", paths)
        run_sh = next(e for e in manifest["files"] if e["path"] == "bin/run.sh")
        if os.name != "nt":
            self.assertTrue(run_sh["executable"])
        empty = next(e for e in manifest["files"] if e["path"] == "empty.bin")
        self.assertEqual(empty["bytes"], 0)
        self.assertEqual(empty["sha256"], at.sha256_bytes(b""))

    def test_seal_is_deterministic_and_extractable(self) -> None:
        _, first, first_dir = self.seal(export_name="export-a")
        _, second, second_dir = self.seal(export_name="export-b")
        self.assertEqual((first_dir / "payload.tar").read_bytes(),
                         (second_dir / "payload.tar").read_bytes())
        self.assertEqual((first_dir / "transfer.json").read_bytes(),
                         (second_dir / "transfer.json").read_bytes())
        manifest = json.loads((first_dir / "transfer.json").read_text(encoding="utf-8"))
        at.verify_archive(first_dir / "payload.tar", manifest, extract_root=None)
        dest = self.base / "verified-extract"
        dest.mkdir()
        at.verify_archive(first_dir / "payload.tar", manifest, extract_root=dest)
        self.assertEqual((dest / "value.txt").read_bytes(), b"42\n")
        self.assertEqual((dest / "data.bin").read_bytes(), bytes(range(256)) + b"\x00\xff\x80")
        if os.name != "nt":
            self.assertTrue((dest / "bin/run.sh").stat().st_mode & 0o111)

    def test_seal_rejects_overwrite_bad_name_and_output_inside_source(self) -> None:
        source, _summary, export_dir = self.seal()
        before = {p.relative_to(source).as_posix(): p.read_bytes() for p in source.rglob("*") if p.is_file()}
        with self.assertRaises(at.TransferError) as ctx:
            at.seal_source(source, export_dir, build_id="x0-v1", revision=REV, kind="fixture")
        self.assertEqual(ctx.exception.stage, "seal")
        with self.assertRaises(at.TransferError):
            at.seal_source(source, self.base / "export-wrong-name", build_id="x0-v2", revision=REV, kind="fixture")
        with self.assertRaises(at.TransferError):
            at.seal_source(source, source / "x0-v9", build_id="x0-v9", revision=REV, kind="fixture")
        after = {p.relative_to(source).as_posix(): p.read_bytes() for p in source.rglob("*") if p.is_file()}
        self.assertEqual(before, after)
        self.assertTrue((export_dir / "transfer.json").is_file())

    def test_seal_rejects_logs_control_files_and_changed_source(self) -> None:
        src = self.source_dir("v1")
        (src / "run.log").write_text("log", encoding="utf-8")
        with self.assertRaises(at.TransferError) as ctx:
            at.seal_source(src, self.base / "export" / "x0-v1", build_id="x0-v1", revision=REV, kind="fixture")
        self.assertEqual(ctx.exception.stage, "source")
        (src / "run.log").unlink()
        original_read = at._HashingReader.read
        target = src / "value.txt"
        changed = {"done": False}

        def mutating_read(reader, size=-1):
            data = original_read(reader, size)
            if not changed["done"]:
                changed["done"] = True
                with target.open("ab") as fh:
                    fh.write(b"x")
            return data

        with mock.patch.object(at._HashingReader, "read", new=mutating_read):
            with self.assertRaises(at.TransferError) as ctx:
                at.seal_source(src, self.base / "export" / "x0-v1", build_id="x0-v1",
                               revision=REV, kind="fixture")
        self.assertEqual(ctx.exception.stage, "source")
        self.assertFalse((self.base / "export" / "x0-v1").exists())

    def test_seal_rejects_source_symlink_on_posix(self) -> None:
        src = self.source_dir("v1")
        try:
            os.symlink(src / "value.txt", src / "link.txt")
        except OSError as exc:
            self.skipTest(f"symlinks unavailable: {exc}")
        with self.assertRaises(at.TransferError) as ctx:
            at.seal_source(src, self.base / "export" / "x0-v1", build_id="x0-v1",
                           revision=REV, kind="fixture")
        self.assertEqual(ctx.exception.stage, "source")

    def test_manifest_rejects_traversal_duplicate_case_and_parent_collision(self) -> None:
        _source, _summary, export_dir = self.seal()
        manifest = json.loads((export_dir / "transfer.json").read_text(encoding="utf-8"))
        bad = copy.deepcopy(manifest)
        bad["files"][0]["path"] = "../escape.txt"
        with self.assertRaises(at.TransferError):
            at._validate_manifest(bad)
        bad = copy.deepcopy(manifest)
        bad["files"][0]["path"] = "/absolute.txt"
        with self.assertRaises(at.TransferError):
            at._validate_manifest(bad)
        bad = copy.deepcopy(manifest)
        bad["files"].append(dict(bad["files"][0]))
        with self.assertRaises(at.TransferError):
            at._validate_manifest(bad)
        bad = copy.deepcopy(manifest)
        entry = copy.deepcopy(bad["files"][0])
        entry["path"] = entry["path"].swapcase()
        if entry["path"] not in {e["path"] for e in bad["files"]}:
            bad["files"].append(entry)
            with self.assertRaises(at.TransferError):
                at._validate_manifest(bad)
        bad = copy.deepcopy(manifest)
        bad["files"] = [
            {"path": "parent", "bytes": 0, "sha256": at.sha256_bytes(b""), "executable": False},
            {"path": "parent/child", "bytes": 0, "sha256": at.sha256_bytes(b""), "executable": False},
        ]
        with self.assertRaises(at.TransferError):
            at._validate_manifest(bad)
        bad = copy.deepcopy(manifest)
        bad["payload_machine"] = "mips"
        with self.assertRaises(at.TransferError):
            at._validate_manifest(bad)

    def test_request_write_tamper_and_overwrite_controls(self) -> None:
        profile_path, _profile, _cfg = self.make_profile("windows")
        ctx = self.ctx(profile_path)
        _src, summary, _export = self.seal()
        request = at.make_request(
            ctx, target_id="vm-a", build_id="x0-v1", kind="fixture", revision=REV,
            manifest_sha256=summary["manifest_sha256"], run_id="r01",
            payload_machine=self.machine, abi="fixture-1", expect_value="42",
        )
        out = self.base / "req" / "pull.json"
        written = at.write_request_file(request, out)
        self.assertEqual(at.sha256_file(out), written["request_sha256"])
        self.assertEqual((self.base / "req" / "pull.json.sha256").read_text(encoding="ascii").strip(),
                         f"{written['request_sha256']}  pull.json")
        at.load_request_file(out)
        with self.assertRaises(at.TransferError) as ctxerr:
            at.write_request_file(request, out)
        self.assertEqual(ctxerr.exception.stage, "request")
        raw = out.read_bytes()
        out.write_bytes(raw.replace(b'"run_id": "r01"', b'"run_id": "r02"', 1))
        with self.assertRaises(at.TransferError) as ctxerr:
            at.load_request_file(out)
        self.assertEqual(ctxerr.exception.stage, "request_digest")
        out.write_bytes(raw)
        (self.base / "req" / "pull.json.sha256").unlink()
        with self.assertRaises(at.TransferError):
            at.load_request_file(out)

    def test_request_requires_fixture_expectation_and_valid_direction(self) -> None:
        profile_path, _profile, _cfg = self.make_profile("windows")
        ctx = self.ctx(profile_path)
        _src, summary, _export = self.seal()
        common = dict(target_id="vm-a", build_id="x0-v1", kind="fixture", revision=REV,
                      manifest_sha256=summary["manifest_sha256"], run_id="r01",
                      payload_machine=self.machine, abi="fixture-1")
        with self.assertRaises(at.TransferError) as ctxerr:
            at.make_request(ctx, **common)
        self.assertEqual(ctxerr.exception.stage, "request")
        with self.assertRaises(at.TransferError):
            at.make_request(ctx, **common, expect_value="42", direction="aunix-to-spark")
        sdk_common = dict(common, kind="sdk-fixture", abi="sdk-fixture-1")
        with self.assertRaises(at.TransferError):
            at.make_request(ctx, **sdk_common, expect_value="42")
        wrong_machine = dict(
            common, payload_machine="aarch64" if self.machine == "x86_64" else "x86_64"
        )
        with self.assertRaises(at.TransferError):
            at.make_request(ctx, **wrong_machine, expect_value="42")

    def test_profile_rejects_missing_identity_and_duplicate_identity(self) -> None:
        path, _profile, _cfg = self.make_profile("aunix")
        at.load_profile_context(path)
        registry_path = path.parent / "identities.json"
        orig = json.loads(registry_path.read_text(encoding="utf-8"))
        broken = copy.deepcopy(orig)
        del broken["identities"]["target-id"]
        registry_path.write_text(json.dumps(broken), encoding="utf-8")
        with self.assertRaises(at.TransferError) as ctxerr:
            at.load_profile_context(path)
        self.assertEqual(ctxerr.exception.stage, "identity")
        broken = copy.deepcopy(orig)
        broken["identities"]["spark-id"]["host_key_sha256"] = broken["identities"]["target-id"]["host_key_sha256"]
        registry_path.write_text(json.dumps(broken), encoding="utf-8")
        with self.assertRaises(at.TransferError):
            at.load_profile_context(path)
        registry_path.write_text(json.dumps(orig), encoding="utf-8")
        profile_obj = json.loads(path.read_text(encoding="utf-8"))
        profile_obj["targets"] = {}
        path.write_text(json.dumps(profile_obj), encoding="utf-8")
        with self.assertRaises(at.TransferError):
            at.load_profile_context(path)


class ReceiverTests(X0Case):
    def setUp(self) -> None:
        super().setUp()
        self.profile_path, self.profile, self.cfg_dir = self.make_profile("aunix")
        self.receiver = self.ctx(self.profile_path)
        _source, self.summary, self.export_dir = self.seal()
        self.request = make_request_dict(
            self.summary["manifest_sha256"], payload_machine=self.machine,
            expect="42",
        )
        self.request_path, self.request_raw, self.request_sha = self.write_request(self.request)

    def test_accept_commit_receipt_and_accepted_status(self) -> None:
        result = self.accept(self.receiver, self.request, self.request_sha, "a1", self.export_dir)
        self.assertEqual(result["state"], "accepted")
        self.assertEqual(result["status"], "accepted")
        self.assertEqual(result["request_sha256"], self.request_sha)
        self.assertEqual(result["attempt_id"], "a1")
        self.assertEqual(result["manifest_sha256"], self.summary["manifest_sha256"])
        self.assertEqual(result["archive_sha256"], self.summary["archive_sha256"])
        self.assertEqual(result["transferred_bytes"],
                         self.summary["archive_bytes"] + (self.export_dir / "transfer.json").stat().st_size)
        round_dir = self.round_dir(self.receiver, self.request)
        accepted = round_dir / "accepted" / "x0-v1"
        receipt_raw = (accepted / "receipt.json").read_bytes()
        self.assertEqual(at.sha256_bytes(receipt_raw), result["receipt_sha256"])
        self.assertEqual((accepted / "payload" / "value.txt").read_bytes(), b"42\n")
        self.assertFalse((round_dir / "incoming" / "a1").exists())
        index = json.loads((round_dir / "accepted-index.json").read_text(encoding="utf-8"))
        self.assertEqual(index["entries"]["x0-v1"]["receipt_sha256"], result["receipt_sha256"])
        status = at.status_receiver_local(
            self.receiver, self.request, self.request_sha, target_id="vm-a", role="target"
        )
        self.assertEqual(status["state"], "accepted_not_run")
        self.assertEqual(status["receipt_sha256"], result["receipt_sha256"])
        self.assertTrue(status["accepted"])

    def test_repeat_request_returns_already_accepted_without_new_staging(self) -> None:
        first = self.accept(self.receiver, self.request, self.request_sha, "a1", self.export_dir)
        round_dir = self.round_dir(self.receiver, self.request)
        before_files = sorted(p.relative_to(round_dir).as_posix() for p in round_dir.rglob("*"))
        again = self.prepare_attempt(
            self.receiver, self.request, self.request_sha, "a2", self.export_dir, route="relay"
        )
        self.assertIsInstance(again, dict)
        self.assertEqual(again["state"], "already_accepted")
        self.assertEqual(again["receipt_sha256"], first["receipt_sha256"])
        self.assertFalse((round_dir / "incoming" / "a2").exists())
        after_files = sorted(p.relative_to(round_dir).as_posix() for p in round_dir.rglob("*"))
        self.assertEqual(before_files, after_files)
        status = at.status_receiver_local(
            self.receiver, self.request, self.request_sha, target_id="vm-a", role="target"
        )
        self.assertEqual(status["state"], "accepted_not_run")

    def test_same_build_id_with_different_manifest_rejected(self) -> None:
        self.accept(self.receiver, self.request, self.request_sha, "a1", self.export_dir)
        _source, other, other_export = self.seal(version="v2", export_name="export-v2")
        conflict = make_request_dict(
            other["manifest_sha256"], payload_machine=self.machine, expect="43"
        )
        _path, raw, sha = self.write_request(conflict, name="conflict.json")
        with self.assertRaises(at.TransferError) as ctxerr:
            self.accept(self.receiver, conflict, sha, "a2", other_export)
        self.assertIn(ctxerr.exception.stage, ("receipt", "conflict"))
        round_dir = self.round_dir(self.receiver, self.request)
        self.assertEqual((round_dir / "accepted" / "x0-v1" / "payload" / "value.txt").read_bytes(), b"42\n")
        self.assertTrue((round_dir / "accepted" / "x0-v1" / "receipt.json").is_file())

    def test_manifest_digest_and_wrong_machine_rejected(self) -> None:
        attempt_dir = self.prepare_attempt(
            self.receiver, self.request, self.request_sha, "a-bad-sha", self.export_dir
        )
        transfer = attempt_dir / "transfer.json"
        raw = transfer.read_bytes()
        transfer.write_bytes(raw.replace(b'"x0-v1"', b'"x0-vX"', 1))
        with self.assertRaises(at.TransferError) as ctxerr:
            self.commit(self.receiver, self.request, self.request_sha, "a-bad-sha")
        self.assertEqual(ctxerr.exception.stage, "manifest")
        round_dir = self.round_dir(self.receiver, self.request)
        self.assertFalse((round_dir / "accepted" / "x0-v1").exists())
        self.assertTrue((round_dir / "failures" / "a-bad-sha.json").is_file())
        # A manifest with a valid file digest but a wrong payload architecture must also fail.
        attempt_dir2 = self.prepare_attempt(
            self.receiver, self.request, self.request_sha, "a-wrong-arch", self.export_dir
        )
        manifest = json.loads((attempt_dir2 / "transfer.json").read_text(encoding="utf-8"))
        manifest["payload_machine"] = "aarch64" if self.machine == "x86_64" else "x86_64"
        (attempt_dir2 / "transfer.json").write_bytes(at.json_bytes(manifest))
        wrong_sha = at.sha256_bytes((attempt_dir2 / "transfer.json").read_bytes())
        wrong_req = make_request_dict(wrong_sha, payload_machine=self.machine, expect="42")
        _, _, wsha = self.write_request(wrong_req, name="wrong-arch.json")
        # Reprepare under a distinct attempt bound to the modified digest.
        attempt_dir3 = self.prepare_attempt(
            self.receiver, wrong_req, wsha, "a-wrong-arch3", self.export_dir
        )
        (attempt_dir3 / "transfer.json").write_bytes((attempt_dir2 / "transfer.json").read_bytes())
        with self.assertRaises(at.TransferError) as ctxerr:
            self.commit(self.receiver, wrong_req, wsha, "a-wrong-arch3")
        self.assertEqual(ctxerr.exception.stage, "manifest")
        self.assertFalse((round_dir / "accepted" / "x0-v1").exists())

    def test_truncated_payload_rejected_keeps_failure_and_old_accepted(self) -> None:
        first = self.accept(self.receiver, self.request, self.request_sha, "a1", self.export_dir)
        _source, summary2, export2 = self.seal(version="v2", build_id="x0-v2", export_name="export-v2")
        req2 = make_request_dict(summary2["manifest_sha256"], build_id="x0-v2",
                                 payload_machine=self.machine, expect="43")
        _p, _r, sha2 = self.write_request(req2, name="v2.json")
        attempt = self.prepare_attempt(self.receiver, req2, sha2, "a2-bad", export2)
        bad = (attempt / "payload.tar").read_bytes()
        (attempt / "payload.tar").write_bytes(bad[: len(bad) // 2])
        with self.assertRaises(at.TransferError) as ctxerr:
            self.commit(self.receiver, req2, sha2, "a2-bad")
        self.assertEqual(ctxerr.exception.stage, "archive")
        round_dir = self.round_dir(self.receiver, req2)
        failure = json.loads((round_dir / "failures" / "a2-bad.json").read_text(encoding="utf-8"))
        self.assertEqual(failure["stage"], "archive")
        self.assertFalse((round_dir / "accepted" / "x0-v2").exists())
        status = at.status_receiver_local(
            self.receiver, self.request, self.request_sha, target_id="vm-a", role="target"
        )
        self.assertEqual(status["state"], "accepted_not_run")
        self.assertEqual(status["receipt_sha256"], first["receipt_sha256"])
        self.assertEqual((round_dir / "accepted" / "x0-v1" / "payload" / "value.txt").read_bytes(), b"42\n")
        self.assertEqual((attempt / "payload.tar").stat().st_size, len(bad) // 2)

    def test_staging_extra_files_and_new_attempt_after_failure(self) -> None:
        attempt = self.prepare_attempt(
            self.receiver, self.request, self.request_sha, "a-extra", self.export_dir
        )
        (attempt / "unexpected.txt").write_text("not allowed", encoding="utf-8")
        with self.assertRaises(at.TransferError) as ctxerr:
            self.commit(self.receiver, self.request, self.request_sha, "a-extra")
        self.assertEqual(ctxerr.exception.stage, "incoming")
        status = at.status_receiver_local(
            self.receiver, self.request, self.request_sha, target_id="vm-a", role="target"
        )
        self.assertEqual(status["state"], "rejected")
        self.assertEqual(status["failures"][0]["stage"], "incoming")
        # The same attempt remains unusable; a new attempt can succeed after the fault.
        with self.assertRaises(at.TransferError) as ctxerr:
            at.prepare_incoming_local(
                self.receiver, self.request, self.request_sha, target_id="vm-a", role="target",
                route="relay", attempt_id="a-extra", initiator="windows",
            )
        self.assertEqual(ctxerr.exception.stage, "incoming")
        with self.assertRaises(at.TransferError) as ctxerr:
            self.commit(self.receiver, self.request, self.request_sha, "a-extra")
        self.assertEqual(ctxerr.exception.stage, "incoming")
        result = self.accept(self.receiver, self.request, self.request_sha, "a-good", self.export_dir)
        self.assertEqual(result["state"], "accepted")
        status = at.status_receiver_local(
            self.receiver, self.request, self.request_sha, target_id="vm-a", role="target"
        )
        self.assertEqual(status["state"], "accepted_not_run")

    def test_status_distinguishes_not_received_and_partial(self) -> None:
        status = at.status_receiver_local(
            self.receiver, self.request, self.request_sha, target_id="vm-a", role="target"
        )
        self.assertEqual(status["state"], "not_received")
        round_dir = self.round_dir(self.receiver, self.request)
        at._ensure_real_dir(round_dir / "incoming", "incoming")
        attempt = round_dir / "incoming" / "a-partial"
        attempt.mkdir()
        (attempt / ".attempt.json").write_bytes(at.json_bytes({
            "schema_version": 1, "plan_id": "PLAN-1389",
            "request_id": self.request["request_id"], "request_sha256": self.request_sha,
            "build_id": "x0-v1", "run_id": "r01", "target_id": "vm-a",
            "direction": "spark-to-aunix", "attempt_id": "a-partial",
            "route": "relay", "initiator": "windows",
            "prepared_at": at.utc_now(), "receiver_role": "target",
        }))
        (attempt / "transfer.json").write_bytes((self.export_dir / "transfer.json").read_bytes())
        status = at.status_receiver_local(
            self.receiver, self.request, self.request_sha, target_id="vm-a", role="target"
        )
        self.assertEqual(status["state"], "partial")
        self.assertEqual(status["pending_attempts"][0]["attempt_id"], "a-partial")
        (attempt / "payload.tar").write_bytes((self.export_dir / "payload.tar").read_bytes())
        status = at.status_receiver_local(
            self.receiver, self.request, self.request_sha, target_id="vm-a", role="target"
        )
        self.assertEqual(status["state"], "staged_not_committed")

    def test_archive_rules_reject_extra_duplicate_link_and_traversal(self) -> None:
        manifest = json.loads((self.export_dir / "transfer.json").read_text(encoding="utf-8"))
        base_tar = self.export_dir / "payload.tar"
        with tarfile.open(base_tar, mode="r:") as tf:
            members = [(copy.copy(m), tf.extractfile(m).read()) for m in tf.getmembers() if m.isfile()]

        def write_tar(path: Path, entries: list[tuple[tarfile.TarInfo, bytes | None]]) -> None:
            with tarfile.open(path, mode="w", format=tarfile.PAX_FORMAT) as out:
                for info, data in entries:
                    if data is None:
                        out.addfile(info)
                    else:
                        out.addfile(info, io.BytesIO(data))

        extra = self.base / "extra.tar"
        ext = tarfile.TarInfo("extra.txt")
        ext.size = 1
        ext.mode = 0o644
        write_tar(extra, members + [(ext, b"x")])
        with self.assertRaises(at.TransferError) as ctxerr:
            at.verify_archive(extra, manifest, extract_root=None)
        self.assertEqual(ctxerr.exception.stage, "archive")
        symlink = self.base / "symlink.tar"
        link = tarfile.TarInfo("value.txt")
        link.type = tarfile.SYMTYPE
        link.linkname = "../outside"
        write_tar(symlink, [(copy.copy(members[0][0]), members[0][1]),
                            (link, None), *members[2:]])
        with self.assertRaises(at.TransferError) as ctxerr:
            at.verify_archive(symlink, manifest, extract_root=None)
        self.assertEqual(ctxerr.exception.stage, "archive")
        traversal = self.base / "traversal.tar"
        bad_members = [(copy.copy(m), d) for m, d in members]
        bad_members[0][0].name = "../value.txt"
        write_tar(traversal, bad_members)
        with self.assertRaises(at.TransferError) as ctxerr:
            at.verify_archive(traversal, manifest, extract_root=None)
        self.assertIn(ctxerr.exception.stage, ("path", "archive"))
        duplicate = self.base / "duplicate.tar"
        dup = [(copy.copy(m), d) for m, d in members]
        dup[1][0].name = dup[0][0].name
        write_tar(duplicate, dup)
        with self.assertRaises(at.TransferError):
            at.verify_archive(duplicate, manifest, extract_root=None)
        trailing = self.base / "trailing.tar"
        trailing.write_bytes(base_tar.read_bytes() + b"TRAILING-NONZERO")
        with self.assertRaises(at.TransferError) as ctxerr:
            at.verify_archive(trailing, manifest, extract_root=None)
        self.assertEqual(ctxerr.exception.stage, "archive")

    def test_concurrent_commits_accept_exactly_once(self) -> None:
        attempts = []
        for attempt_id in ("a-one", "a-two"):
            attempts.append(self.prepare_attempt(
                self.receiver, self.request, self.request_sha, attempt_id, self.export_dir
            ))
        barrier = threading.Barrier(2)
        outcomes: list[dict] = []
        errors: list[BaseException] = []

        def worker(attempt_id: str) -> None:
            barrier.wait(timeout=3)
            try:
                outcomes.append(self.commit(
                    self.receiver, self.request, self.request_sha, attempt_id
                ))
            except BaseException as exc:  # noqa: BLE001
                errors.append(exc)

        threads = [threading.Thread(target=worker, args=(aid,)) for aid in ("a-one", "a-two")]
        for thread in threads:
            thread.start()
        for thread in threads:
            thread.join(timeout=10)
        self.assertEqual(errors, [])
        states = sorted(o["state"] for o in outcomes)
        self.assertEqual(states, ["accepted", "already_accepted"])
        round_dir = self.round_dir(self.receiver, self.request)
        accepted = list((round_dir / "accepted").iterdir())
        self.assertEqual([p.name for p in accepted], ["x0-v1"])
        receipt = json.loads((accepted[0] / "receipt.json").read_text(encoding="utf-8"))
        self.assertIn(receipt["attempt_id"], ("a-one", "a-two"))
        index = json.loads((round_dir / "accepted-index.json").read_text(encoding="utf-8"))
        self.assertEqual(list(index["entries"]), ["x0-v1"])

    def test_lost_ack_recovers_through_status_and_tampered_payload_detected(self) -> None:
        result = self.accept(self.receiver, self.request, self.request_sha, "a-lost", self.export_dir)
        status = at.status_receiver_local(
            self.receiver, self.request, self.request_sha, target_id="vm-a", role="target"
        )
        self.assertEqual(status["state"], "accepted_not_run")
        self.assertEqual(status["receipt_sha256"], result["receipt_sha256"])
        # The sender lost the success response and retries its commit with a fresh
        # attempt id; the immutable accepted receipt wins without new staging.
        retried = self.commit(
            self.receiver, self.request, self.request_sha, "a-lost-retry"
        )
        self.assertEqual(retried["state"], "already_accepted")
        self.assertEqual(retried["receipt_sha256"], result["receipt_sha256"])
        self.assertFalse(
            (self.round_dir(self.receiver, self.request) / "incoming" / "a-lost-retry").exists()
        )
        accepted_value = self.round_dir(self.receiver, self.request) / "accepted" / "x0-v1" / "payload" / "value.txt"
        accepted_value.write_bytes(b"99\n")
        with self.assertRaises(at.TransferError) as ctxerr:
            self.prepare_attempt(
                self.receiver, self.request, self.request_sha, "a-recheck", self.export_dir
            )
        self.assertEqual(ctxerr.exception.stage, "accepted_payload")
        accepted_value.write_bytes(b"42\n")
        again = self.prepare_attempt(
            self.receiver, self.request, self.request_sha, "a-recheck2", self.export_dir
        )
        self.assertEqual(again["state"], "already_accepted")

    def test_scope_ancestor_symlink_is_rejected_before_staging(self) -> None:
        scope = Path(self.receiver.profile["targets"]["vm-a"]["scope"])
        target_dir = scope / "vm-a"
        outside = self.base / "outside"
        outside.mkdir()
        try:
            os.symlink(outside, target_dir, target_is_directory=True)
        except OSError as exc:
            self.skipTest(f"directory symlinks unavailable: {exc}")
        try:
            with self.assertRaises(at.TransferError) as ctxerr:
                at.prepare_incoming_local(
                    self.receiver, self.request, self.request_sha, target_id="vm-a",
                    role="target", route="relay", attempt_id="a-link", initiator="windows",
                )
            self.assertEqual(ctxerr.exception.stage, "incoming")
            self.assertEqual(list(outside.iterdir()), [])
        finally:
            target_dir.unlink()

    def test_status_and_collect_reject_accepted_scope_ancestor_link(self) -> None:
        self.accept(self.receiver, self.request, self.request_sha, "a-linkcheck", self.export_dir)
        req, path, sha = self.request, self.request_path, self.request_sha
        rc, _result_dir, _out, _err = self.consume(self.receiver, req, "42")
        self.assertEqual(rc, 0)
        scope = Path(self.receiver.profile["targets"]["vm-a"]["scope"])
        target_dir = scope / "vm-a"
        moved = self.base / "moved-scope"
        moved.mkdir()
        os.rename(target_dir, moved / "vm-a")
        try:
            os.symlink(moved / "vm-a", target_dir, target_is_directory=True)
        except OSError as exc:
            os.rename(moved / "vm-a", target_dir)
            self.skipTest(f"directory symlinks unavailable: {exc}")
        try:
            with self.assertRaises(at.TransferError):
                at.status_receiver_local(
                    self.receiver, req, sha, target_id="vm-a", role="target"
                )
            with self.assertRaises(at.TransferError):
                at.collect_local(
                    self.receiver, "vm-a", path,
                    out=self.base / "collected-via-link", require_result=True,
                )
            with self.assertRaises(at.TransferError):
                at.prepare_collect_local(
                    self.receiver, req, sha, target_id="vm-a", role="target"
                )
        finally:
            target_dir.unlink()
            os.rename(moved / "vm-a", target_dir)

    def test_v1_reopen_v2_failure_retry_and_final_reopen(self) -> None:
        first = self.accept(self.receiver, self.request, self.request_sha, "a1", self.export_dir)
        round_dir = self.round_dir(self.receiver, self.request)
        accepted_v1 = round_dir / "accepted" / "x0-v1"
        receipt_v1 = (accepted_v1 / "receipt.json").read_bytes()

        def consume_raw(payload: Path, expect: str, out: Path, fail_internal: bool = False):
            argv = [sys.executable, "-B", str(TESTS / "aunix_transfer_fixture.py"), "consume",
                    "--input", str(payload), "--expect", expect, "--out", str(out)]
            if fail_internal:
                argv.append("--fail-internal")
            return subprocess.run(argv, capture_output=True, timeout=10)

        p1 = consume_raw(accepted_v1 / "payload", "42", self.base / "reopen-1")
        self.assertEqual(p1.returncode, 0, p1.stderr)
        self.assertEqual(p1.stdout, b"value=42\n")
        _source2, summary2, export2 = self.seal(version="v2", build_id="x0-v2", export_name="export-v2")
        req2 = make_request_dict(summary2["manifest_sha256"], build_id="x0-v2",
                                 payload_machine=self.machine, expect="43")
        _path2, _raw2, sha2 = self.write_request(req2, name="v2.json")
        bad = self.prepare_attempt(self.receiver, req2, sha2, "v2-bad", export2)
        (bad / "payload.tar").write_bytes(b"not a tar")
        with self.assertRaises(at.TransferError) as ctxerr:
            self.commit(self.receiver, req2, sha2, "v2-bad")
        self.assertEqual(ctxerr.exception.stage, "archive")
        self.assertFalse((round_dir / "accepted" / "x0-v2").exists())
        p2 = consume_raw(accepted_v1 / "payload", "42", self.base / "reopen-2")
        self.assertEqual(p2.returncode, 0)
        self.assertEqual(p2.stdout, b"value=42\n")
        self.assertEqual((accepted_v1 / "receipt.json").read_bytes(), receipt_v1)
        good = self.accept(self.receiver, req2, sha2, "v2-good", export2)
        self.assertEqual(good["state"], "accepted")
        p3 = consume_raw(round_dir / "accepted" / "x0-v2" / "payload", "43", self.base / "reopen-3")
        self.assertEqual(p3.returncode, 0)
        self.assertEqual(p3.stdout, b"value=43\n")
        p4 = consume_raw(accepted_v1 / "payload", "42", self.base / "reopen-4")
        self.assertEqual(p4.returncode, 0)
        self.assertEqual(p4.stdout, b"value=42\n")
        self.assertEqual((accepted_v1 / "receipt.json").read_bytes(), receipt_v1)
        status = at.status_receiver_local(
            self.receiver, self.request, self.request_sha, target_id="vm-a", role="target"
        )
        self.assertEqual(status["state"], "accepted_not_run")
        self.assertEqual(status["receipt_sha256"], first["receipt_sha256"])

    def test_inspect_export_rejects_mismatch_request(self) -> None:
        _src, summary, export = self.seal(export_name="aunix/guest-a/export")
        req = make_request_dict(summary["manifest_sha256"], payload_machine=self.machine, expect="42")
        good = at.inspect_export(self.receiver, role="target", target_id="vm-a", request=req)
        self.assertEqual(good["manifest_sha256"], summary["manifest_sha256"])
        wrong = dict(req, revision="b" * 40)
        # Keep the request syntactically valid but bind a different revision.
        core = {k: v for k, v in wrong.items() if k != "request_id"}
        wrong["request_id"] = "req-" + at.sha256_bytes(at.compact_json_bytes(core))[:24]
        wrong = at.validate_request_obj(wrong)
        with self.assertRaises(at.TransferError) as ctxerr:
            at.inspect_export(self.receiver, role="target", target_id="vm-a", request=wrong)
        self.assertEqual(ctxerr.exception.stage, "manifest")
        (export / "payload.tar").write_bytes(b"corrupt")
        with self.assertRaises(at.TransferError) as ctxerr:
            at.inspect_export(self.receiver, role="target", target_id="vm-a", request=req)
        self.assertEqual(ctxerr.exception.stage, "archive")

    def test_reverse_inbox_receiver_keeps_payload_abi_separate_from_receiver(self) -> None:
        spark_path, _profile, _cfg = self.make_profile("spark")
        spark_ctx = self.ctx(spark_path)
        _src, summary, export = self.seal(
            kind="sdk-fixture", build_id="sdk-v1", export_name="sdk-export",
            abi="sdk-fixture-1", payload_machine=self.machine,
        )
        req = make_request_dict(
            summary["manifest_sha256"], build_id="sdk-v1", run_id="s01",
            kind="sdk-fixture", abi="sdk-fixture-1", purpose="sdk-return",
            direction="aunix-to-spark", route=None,
            payload_machine=self.machine, expect="42",
        )
        _path, _raw, sha = self.write_request(req, name="sdk-request.json")
        result = self.accept(
            spark_ctx, req, sha, "s01a", export, route="relay", role="spark",
            target_id="vm-a", initiator="windows",
        )
        self.assertEqual(result["state"], "accepted")
        self.assertEqual(result["payload_machine"], self.machine)
        self.assertEqual(result["direction"], "aunix-to-spark")
        self.assertEqual(result["kind"], "sdk-fixture")
        inbox_round = at.receiver_round_dir(spark_ctx, req)
        self.assertEqual(
            inbox_round,
            Path(posixpath_join_safe(at.load_profile_context(spark_path).profile["spark"]["inbox_root"],
                                     "vm-a", "s01")),
        )
        status = at.status_receiver_local(
            spark_ctx, req, sha, target_id="vm-a", role="spark"
        )
        self.assertEqual(status["state"], "accepted_not_run")


def posixpath_join_safe(*parts: str) -> str:
    import posixpath

    return posixpath.join(*parts)


class CollectTests(X0Case):
    def setUp(self) -> None:
        super().setUp()
        self.profile_path, self.profile, self.cfg_dir = self.make_profile("aunix")
        self.receiver = self.ctx(self.profile_path)
        _source, self.summary, self.export_dir = self.seal()
        self.request = make_request_dict(
            self.summary["manifest_sha256"], payload_machine=self.machine, expect="42",
        )
        self.request_path, self.raw, self.sha = self.write_request(self.request)

    def accepted(self, version: str = "v1", build_id: str = "x0-v1", expect: str = "42",
                 run_id: str = "r01", route: str = "relay", initiator: str = "windows"):
        if version == "v1" and build_id == "x0-v1":
            req = self.request
            path = self.request_path
            sha = self.sha
            export_dir = self.export_dir
        else:
            _src, summary, export_dir = self.seal(
                version=version, build_id=build_id, export_name=f"export-{build_id}-{version}"
            )
            req = make_request_dict(
                summary["manifest_sha256"], build_id=build_id, run_id=run_id,
                payload_machine=self.machine, expect=expect,
            )
            path, _raw, sha = self.write_request(req, name=f"{build_id}-{run_id}.json")
        self.accept(
            self.receiver, req, sha, f"{run_id}-{build_id}-a1", export_dir,
            route=route, target_id="vm-a", role="target", initiator=initiator,
        )
        return req, path, sha

    def test_collect_pass_files_and_idempotent_retrieval(self) -> None:
        req, path, sha = self.accepted()
        rc, result_dir, _out, _err = self.consume(self.receiver, req, "42")
        self.assertEqual(rc, 0)
        rows = [sys.executable, "-B", str(SCRIPTS / "aunix_transfer.py")]
        out = self.base / "collected-v1"
        summary, code = at.collect_local(
            self.receiver, "vm-a", path, out=out, require_result=True
        )
        self.assertEqual(code, 0)
        self.assertTrue(summary["ok"])
        self.assertEqual(summary["state"], "business_pass")
        self.assertEqual(summary["exit_code"], 0)
        self.assertEqual(summary["consumer_status"], "passed")
        self.assertEqual(summary["receipt_sha256"], at.sha256_file(out / "receipt.json"))
        self.assertEqual(sorted(p.name for p in out.iterdir()),
                         ["collection.json", "receipt.json", "result.json", "stderr.txt", "stdout.txt"])
        self.assertEqual((out / "stdout.txt").read_bytes(), b"value=42\n")
        self.assertEqual((out / "stderr.txt").read_bytes(), b"")
        collection = json.loads((out / "collection.json").read_text(encoding="utf-8"))
        self.assertEqual(collection["state"], "business_pass")
        self.assertTrue(collection["complete"])
        self.assertEqual(len(collection["files"]), 4)
        round_dir = self.round_dir(self.receiver, req)
        tree_before = {p.relative_to(round_dir).as_posix(): p.read_bytes()
                       for p in round_dir.rglob("*") if p.is_file()}
        out_before = {p.name: p.read_bytes() for p in out.iterdir()}
        summary2, code2 = at.collect_local(
            self.receiver, "vm-a", path, out=out, require_result=True
        )
        self.assertEqual(code2, 0)
        self.assertEqual(summary2["state"], "business_pass")
        self.assertTrue(summary2["already_collected"])
        tree_after = {p.relative_to(round_dir).as_posix(): p.read_bytes()
                      for p in round_dir.rglob("*") if p.is_file()}
        out_after = {p.name: p.read_bytes() for p in out.iterdir()}
        self.assertEqual(tree_before, tree_after)
        self.assertEqual(out_before, out_after)
        self.assertEqual(
            sorted(p.name for p in (round_dir / "results").iterdir()), ["x0-v1"]
        )

    def test_collect_wrong_expectation_is_business_fail_not_success(self) -> None:
        # A consumer that ran with the pinned but incorrect expectation records a
        # genuine business failure against that request.
        req_r2 = make_request_dict(self.summary["manifest_sha256"], run_id="r02",
                                   payload_machine=self.machine, expect="43")
        path, _raw, sha = self.write_request(req_r2, name="wrong-expect-request.json")
        self.accept(self.receiver, req_r2, sha, "r02-a1", self.export_dir)
        req = req_r2
        rc, result_dir, _out, _err = self.consume(self.receiver, req, "43")
        self.assertEqual(rc, 7)
        self.assertEqual((result_dir / "stdout.txt").read_bytes(), b"value=42\n")
        self.assertIn(b"expected 43 observed 42", (result_dir / "stderr.txt").read_bytes())
        out = self.base / "collected-wrong-expect"
        summary, code = at.collect_local(
            self.receiver, "vm-a", path, out=out, require_result=True
        )
        self.assertEqual(code, 4)
        self.assertFalse(summary["ok"])
        self.assertEqual(summary["state"], "business_fail")
        self.assertEqual(summary["exit_code"], 7)
        self.assertEqual(summary["observed_value"], "42")
        self.assertEqual(summary["expected_value"], "43")
        self.assertTrue((out / "result.json").is_file())
        status = at.status_receiver_local(
            self.receiver, req, sha, target_id="vm-a", role="target"
        )
        self.assertEqual(status["state"], "business_fail")
        self.assertEqual(status["result"]["exit_code"], 7)

    def test_collect_internal_failure_is_distinct(self) -> None:
        req, path, _sha = self.accepted()
        rc, result_dir, _out, _err = self.consume(self.receiver, req, "42", fail_internal=True)
        self.assertEqual(rc, 101)
        result = json.loads((result_dir / "result.json").read_text(encoding="utf-8"))
        self.assertEqual(result["status"], "internal_error")
        out = self.base / "collected-internal"
        summary, code = at.collect_local(
            self.receiver, "vm-a", path, out=out, require_result=True
        )
        self.assertEqual(code, 5)
        self.assertFalse(summary["ok"])
        self.assertEqual(summary["state"], "internal_failure")
        self.assertEqual(summary["exit_code"], 101)
        self.assertIn("intentional", summary["failure_reason"])

    def test_collect_missing_input_is_internal_failure_not_business_fail(self) -> None:
        req, path, _sha = self.accepted()
        round_dir = self.round_dir(self.receiver, req)
        (round_dir / "accepted" / "x0-v1" / "payload" / "value.txt").unlink()
        rc, result_dir, _out, _err = self.consume(self.receiver, req, "42")
        self.assertEqual(rc, 101)
        result = json.loads((result_dir / "result.json").read_text(encoding="utf-8"))
        self.assertEqual(result["status"], "internal_error")
        self.assertIsNone(result["observed_value"])
        status = at.status_receiver_local(
            self.receiver, req, self.sha, target_id="vm-a", role="target"
        )
        self.assertEqual(status["state"], "internal_failure")
        summary, code = at.collect_local(
            self.receiver, "vm-a", path,
            out=self.base / "collected-missing-input", require_result=True,
        )
        self.assertEqual(code, 5)
        self.assertFalse(summary["ok"])
        self.assertEqual(summary["state"], "internal_failure")
        self.assertEqual(summary["exit_code"], 101)
        self.assertNotEqual(summary["state"], "business_fail")

    def test_collect_pending_then_updates_without_rerunning_consumer(self) -> None:
        req, path, _sha = self.accepted()
        out = self.base / "collected-pending"
        summary, code = at.collect_local(
            self.receiver, "vm-a", path, out=out, require_result=True
        )
        self.assertEqual(code, 3)
        self.assertFalse(summary["ok"])
        self.assertEqual(summary["state"], "pending_result")
        self.assertFalse(summary["complete"])
        self.assertEqual(sorted(p.name for p in out.iterdir()), ["collection.json", "receipt.json"])
        receipt_sha = (out / "receipt.json").read_bytes()
        rc, _result_dir, _out, _err = self.consume(self.receiver, req, "42")
        self.assertEqual(rc, 0)
        summary2, code2 = at.collect_local(
            self.receiver, "vm-a", path, out=out, require_result=True
        )
        self.assertEqual(code2, 0)
        self.assertEqual(summary2["state"], "business_pass")
        self.assertTrue(summary2["ok"])
        self.assertTrue(summary2["updated"])
        self.assertEqual((out / "receipt.json").read_bytes(), receipt_sha)
        self.assertEqual(sorted(p.name for p in out.iterdir()),
                         ["collection.json", "receipt.json", "result.json", "stderr.txt", "stdout.txt"])
        self.assertTrue(json.loads((out / "collection.json").read_text(encoding="utf-8"))["complete"])
        summary3, code3 = at.collect_local(
            self.receiver, "vm-a", path, out=out, require_result=True
        )
        self.assertEqual(code3, 0)
        self.assertTrue(summary3["already_collected"])

    def test_collect_without_require_result_reports_not_run_cleanly(self) -> None:
        req, path, _sha = self.accepted()
        out = self.base / "collected-not-run"
        summary, code = at.collect_local(
            self.receiver, "vm-a", path, out=out, require_result=False
        )
        self.assertEqual(code, 0)
        self.assertTrue(summary["ok"])
        self.assertEqual(summary["state"], "accepted_not_run")
        self.assertFalse(summary.get("complete", False))
        self.assertEqual(sorted(p.name for p in out.iterdir()), ["collection.json", "receipt.json"])

    def test_collect_rejects_missing_accepted_and_wrong_round(self) -> None:
        out = self.base / "collected-none"
        with self.assertRaises(at.TransferError) as ctxerr:
            at.collect_local(self.receiver, "vm-a", self.request_path, out=out, require_result=True)
        self.assertEqual(ctxerr.exception.stage, "collect_not_accepted")
        self.assertFalse(out.exists())
        self.accepted()
        req2 = make_request_dict(self.summary["manifest_sha256"], run_id="r02",
                                 payload_machine=self.machine, expect="42")
        path2, _raw2, _sha2 = self.write_request(req2, name="r02.json")
        # r02 has no accepted version; it must not read r01's candidate.
        with self.assertRaises(at.TransferError) as ctxerr:
            at.collect_local(self.receiver, "vm-a", path2, out=self.base / "collected-r02")
        self.assertEqual(ctxerr.exception.stage, "collect_not_accepted")

    def test_collect_rejects_rebound_result_json(self) -> None:
        req, path, _sha = self.accepted()
        rc, result_dir, _out, _err = self.consume(self.receiver, req, "42")
        self.assertEqual(rc, 0)
        result_path = result_dir / "result.json"
        result = json.loads(result_path.read_text(encoding="utf-8"))
        result["request_id"] = "req-" + ("0" * 24)
        result_path.write_text(json.dumps(result), encoding="utf-8")
        summary, code = at.collect_local(
            self.receiver, "vm-a", path, out=self.base / "collected-rebound", require_result=True
        )
        self.assertEqual(code, 6)
        self.assertFalse(summary["ok"])
        self.assertEqual(summary["state"], "result_invalid")
        self.assertIn("bind", summary["failure_reason"])

    def test_collect_rejects_tampered_stdout_digest(self) -> None:
        req, path, _sha = self.accepted()
        rc, result_dir, _out, _err = self.consume(self.receiver, req, "42")
        self.assertEqual(rc, 0)
        (result_dir / "stdout.txt").write_bytes(b"value=42\nTAMPER\n")
        summary, code = at.collect_local(
            self.receiver, "vm-a", path, out=self.base / "collected-tamper", require_result=True
        )
        self.assertEqual(code, 6)
        self.assertFalse(summary["ok"])
        self.assertEqual(summary["state"], "result_invalid")
        self.assertIn("streams", summary["failure_reason"])

    def test_collect_binds_result_value_digest_to_accepted_payload(self) -> None:
        req, path, _sha = self.accepted()
        rc, result_dir, _out, _err = self.consume(self.receiver, req, "42")
        self.assertEqual(rc, 0)
        result_path = result_dir / "result.json"
        result = json.loads(result_path.read_text(encoding="utf-8"))
        result["value_file_sha256"] = "f" * 64
        result_path.write_text(json.dumps(result), encoding="utf-8")
        status = at.status_receiver_local(
            self.receiver, req, self.sha, target_id="vm-a", role="target"
        )
        self.assertEqual(status["state"], "result_invalid")
        summary, code = at.collect_local(
            self.receiver, "vm-a", path,
            out=self.base / "collected-value-digest", require_result=True,
        )
        self.assertEqual(code, 6)
        self.assertEqual(summary["state"], "result_invalid")
        self.assertIn("value_file_sha256", summary["failure_reason"])

    def test_status_and_collect_handle_corrupt_non_object_result_json(self) -> None:
        req, path, _sha = self.accepted()
        rc, result_dir, _out, _err = self.consume(self.receiver, req, "42")
        self.assertEqual(rc, 0)
        (result_dir / "result.json").write_text("[]\n", encoding="utf-8")
        status = at.status_receiver_local(
            self.receiver, req, self.sha, target_id="vm-a", role="target"
        )
        self.assertEqual(status["state"], "result_invalid")
        summary, code = at.collect_local(
            self.receiver, "vm-a", path,
            out=self.base / "collected-nonobject-result", require_result=True,
        )
        self.assertEqual(code, 6)
        self.assertEqual(summary["state"], "result_invalid")
        # A directory in place of result.json is also a recorded invalid result,
        # not an uncaught status failure.
        (result_dir / "result.json").unlink()
        (result_dir / "result.json").mkdir()
        status2 = at.status_receiver_local(
            self.receiver, req, self.sha, target_id="vm-a", role="target"
        )
        self.assertEqual(status2["state"], "result_invalid")


class TransportLogicTests(X0Case):
    def test_resolve_alias_enforces_strict_host_key_and_no_forwarding(self) -> None:
        profile_path, _profile, _cfg = self.make_profile("windows")
        ctx = self.ctx(profile_path)
        good = (
            "hostname 192.0.2.10\nuser runner\nport 22\n"
            "stricthostkeychecking yes\nproxyjump none\nproxycommand none\n"
            "forwardagent no\n"
        ).encode()
        ctx.runner = ScriptedRunner(lambda argv, data: at.ProcessResult(0, good, b""))
        resolved = at.resolve_alias(ctx, "spark-build")
        self.assertEqual(resolved["hostname"], "192.0.2.10")
        for bad_line in (
            "stricthostkeychecking ask",
            "stricthostkeychecking no",
            "proxyjump host-b",
            "proxycommand ssh elsewhere",
            "forwardagent yes",
        ):
            lines = good.decode().splitlines()
            key = bad_line.split()[0]
            lines = [bad_line if line.startswith(key + " ") else line for line in lines]
            output = ("\n".join(lines) + "\n").encode()
            ctx.runner = ScriptedRunner(lambda argv, data, out=output: at.ProcessResult(0, out, b""))
            with self.assertRaises(at.TransferError) as ctxerr:
                at.resolve_alias(ctx, "spark-build")
            self.assertEqual(ctxerr.exception.stage, "alias")

    def test_remote_call_requires_exact_host_key_and_helper_identity(self) -> None:
        profile_path, _profile, _cfg = self.make_profile("windows")
        ctx = self.ctx(profile_path)
        fpr = self.fp("actual-host")
        endpoint = at.Endpoint(
            role="spark", logical_id="spark", node_id="spark", alias="spark-build",
            identity_ref="spark-id", profile_path="/remote/config/spark.profile.json",
            python="/usr/bin/python3", helper="/remote/scripts/aunix_transfer.py",
        )
        response = at.compact_json_bytes({
            "protocol": at.PROTOCOL,
            "helper_sha256": at.script_sha256(),
            "ok": True,
            "result": {"hello": "world"},
        })

        def handler(argv, data):
            return at.ProcessResult(
                0, response,
                f"debug1: Server host key: ssh-ed25519 {fpr}\n".encode(),
            )

        ctx.runner = ScriptedRunner(handler)
        result, actual_fpr = at._remote_call_once(
            ctx, endpoint, {"protocol": at.PROTOCOL, "op": "ping"}, fpr, "ssh"
        )
        self.assertEqual(actual_fpr, fpr)
        self.assertEqual(result, {"hello": "world"})
        with self.assertRaises(at.TransferError) as ctxerr:
            at._remote_call_once(
                ctx, endpoint, {"protocol": at.PROTOCOL, "op": "ping"}, self.fp("other"), "ssh"
            )
        self.assertEqual(ctxerr.exception.stage, "hostkey")
        wrong_helper = at.compact_json_bytes({
            "protocol": at.PROTOCOL, "helper_sha256": "0" * 64, "ok": True, "result": {},
        })
        ctx.runner = ScriptedRunner(
            lambda argv, data: at.ProcessResult(
                0, wrong_helper,
                f"debug1: Server host key: ssh-ed25519 {fpr}\n".encode(),
            )
        )
        with self.assertRaises(at.TransferError) as ctxerr:
            at._remote_call_once(
                ctx, endpoint, {"protocol": at.PROTOCOL, "op": "ping"}, fpr, "ssh"
            )
        self.assertEqual(ctxerr.exception.stage, "helper")
        with self.assertRaises(at.TransferError) as ctxerr:
            at.remote_call(
                ctx, endpoint, {"op": "anything"}, fpr, stage="commit", mutating=True
            )
        self.assertEqual(ctxerr.exception.stage, "helper")

    def test_scp_dash3_detection_and_loopback_checks(self) -> None:
        profile_path, _profile, _cfg = self.make_profile("windows")
        ctx = self.ctx(profile_path)
        usage = (
            b"usage: scp [-346ABCOpqRrsTv] [-c cipher] [-F ssh_config] source ... target\n"
        )
        ctx.runner = ScriptedRunner(lambda argv, data: at.ProcessResult(1, b"", usage))
        self.assertTrue(at._scp_supports_dash3(ctx))
        ctx.runner = ScriptedRunner(lambda argv, data: at.ProcessResult(1, b"", b"usage: scp [-12] source target\n"))
        self.assertFalse(at._scp_supports_dash3(ctx))
        self.assertTrue(at._dev_loopback_ok({
            "hostname": "127.0.0.1", "port": "22022", "stricthostkeychecking": "true",
        }))
        self.assertFalse(at._dev_loopback_ok({
            "hostname": "0.0.0.0", "port": "22022", "stricthostkeychecking": "true",
        }))
        self.assertFalse(at._dev_loopback_ok({
            "hostname": "127.0.0.1", "port": "22", "stricthostkeychecking": "true",
        }))
        self.assertFalse(at._dev_loopback_ok({
            "hostname": "127.0.0.1", "port": "22022", "stricthostkeychecking": "ask",
        }))

    def test_subprocess_timeout_is_classified_as_timeout_not_success(self) -> None:
        runner = at.SubprocessRunner()
        started = time.monotonic()
        with self.assertRaises(at.TransferError) as ctxerr:
            runner.run(
                [sys.executable, "-B", "-c", "import time; time.sleep(2)"],
                timeout=0.15,
            )
        self.assertEqual(ctxerr.exception.stage, "timeout")
        self.assertLess(time.monotonic() - started, 5.0)

    def test_restricted_spark_read_gate_allowlist_and_legacy_scp(self) -> None:
        export = self.base / "export-root"
        (export / "x0-v1").mkdir(parents=True)
        (export / "readiness.txt").write_bytes(b"ready\n")
        (export / "x0-v1" / "transfer.json").write_text("{}", encoding="utf-8")
        (export / "x0-v1" / "payload.tar").write_bytes(b"tar")
        outside = self.base / "outside.txt"
        outside.write_text("no", encoding="utf-8")
        readiness = export / "readiness.txt"
        payload = export / "x0-v1" / "payload.tar"
        for command, final in (
            (f"scp -f {readiness.as_posix()}", str(readiness)),
            (f"scp -f -p -- {payload.as_posix()}", str(payload)),
            (
                f"scp -v -f {(export / 'x0-v1' / 'transfer.json').as_posix()}",
                str(export / "x0-v1" / "transfer.json"),
            ),
        ):
            argv = at.restricted_spark_read_argv(command, export, "/usr/bin/scp")
            self.assertEqual(argv[0], "/usr/bin/scp")
            self.assertEqual(argv[-1], final)
            self.assertIn("-f", argv)
        denied = [
            f"cat {readiness}",
            f"scp -t {readiness.as_posix()}",
            f"scp -f {outside.as_posix()}",
            f"scp -f {(export / 'x0-v1' / 'other.bin').as_posix()}",
            f"scp -f {(export / 'x0-v1' / '..' / 'x0-v1' / 'transfer.json').as_posix()}",
            f"scp -rf {(export / 'x0-v1').as_posix()}",
            f"scp -f {readiness.as_posix()} extra",
            f"scp -f -oProxyCommand=x {readiness.as_posix()}",
            "scp -f relative/path",
            "",
            None,
        ]
        for command in denied:
            with self.assertRaises(at.TransferError) as ctxerr:
                at.restricted_spark_read_argv(command, export, "/usr/bin/scp")
            self.assertEqual(ctxerr.exception.stage, "gate")
        profile_path, _profile, _cfg = self.make_profile("windows")
        ctx = self.ctx(profile_path)
        args = at._scp_args(ctx, ["alias:path"], "local", verbose=True, legacy=True)
        self.assertIn("-O", args)
        self.assertIn("-v", args)

    def test_spark_listener_requires_only_loopback_22022(self) -> None:
        spark_path, _profile, _cfg = self.make_profile("spark")
        ctx = self.ctx(spark_path)
        real_which = at._which
        fake_which = lambda c, program: ("/usr/bin/ss" if program == "ss" else real_which(c, program))
        with mock.patch.object(at, "_which", new=fake_which):
            ctx.runner = ScriptedRunner(
                lambda argv, data: at.ProcessResult(
                    0, b"LISTEN 0 128 127.0.0.1:22022 0.0.0.0:*\n", b""
                )
            )
            at._check_spark_loopback_listener(ctx)
            ctx.runner = ScriptedRunner(
                lambda argv, data: at.ProcessResult(
                    0, b"LISTEN 0 128 0.0.0.0:22022 0.0.0.0:*\n", b""
                )
            )
            with self.assertRaises(at.TransferError) as ctxerr:
                at._check_spark_loopback_listener(ctx)
            self.assertEqual(ctxerr.exception.stage, "preflight")
            ctx.runner = ScriptedRunner(lambda argv, data: at.ProcessResult(0, b"", b""))
            with self.assertRaises(at.TransferError):
                at._check_spark_loopback_listener(ctx)

    def test_deliver_relay_requires_explicit_reason_before_network(self) -> None:
        profile_path, _profile, _cfg = self.make_profile("windows")
        ctx = self.ctx(profile_path)
        ctx.runner = ScriptedRunner(lambda argv, data: self.fail("unexpected subprocess before validation"))
        _src, summary, _export = self.seal()
        req = at.make_request(
            ctx, target_id="vm-a", build_id="x0-v1", kind="fixture", revision=REV,
            manifest_sha256=summary["manifest_sha256"], run_id="r01",
            payload_machine=self.machine, abi="fixture-1", expect_value="42",
        )
        path, _raw, _sha = self.write_request(req)
        with self.assertRaises(at.TransferError) as ctxerr:
            at.deliver_local(ctx, "vm-a", path, "a1", route="relay", reason=None)
        self.assertEqual(ctxerr.exception.stage, "retry")
        with self.assertRaises(at.TransferError) as ctxerr:
            at.deliver_local(ctx, "vm-a", path, "a1", route="relay", reason="has\nnewline")
        self.assertEqual(ctxerr.exception.stage, "retry")

    def test_deliver_pull_failure_stops_without_automatic_relay(self) -> None:
        profile_path, _profile, _cfg = self.make_profile("windows")
        ctx = self.ctx(profile_path)
        _src, summary, _export = self.seal()
        req = at.make_request(
            ctx, target_id="vm-a", build_id="x0-v1", kind="fixture", revision=REV,
            manifest_sha256=summary["manifest_sha256"], run_id="r01",
            payload_machine=self.machine, abi="fixture-1", expect_value="42",
        )
        path, _raw, _sha = self.write_request(req)

        def fake_probe(ctx_arg, endpoint, identity, target_id):
            if endpoint.role == "spark":
                return {"probe": {"roots": {"spark.export_root": {"exists": True, "writable": False}}}}
            return {"probe": {"roots": {"vm-a.scope": {"exists": True, "writable": True}}}}

        calls: list[str] = []

        def fake_remote_call(ctx_arg, endpoint, envelope, expected_fpr, **kwargs):
            op = envelope.get("op")
            calls.append(str(op))
            if op == "receive-pull":
                raise at.TransferError("transfer", "simulated B direct unreachable")
            raise AssertionError(f"unexpected automatic operation after B failure: {op}")

        with mock.patch.object(at, "probe_endpoint", side_effect=fake_probe), \
                mock.patch.object(at, "_inspect_export_remote", return_value={}), \
                mock.patch.object(at, "remote_call", side_effect=fake_remote_call):
            with self.assertRaises(at.TransferError) as ctxerr:
                at.deliver_local(ctx, "vm-a", path, "b-fail", route="pull")
        self.assertEqual(ctxerr.exception.stage, "transfer")
        self.assertEqual(calls, ["receive-pull"])

    def test_request_role_and_direction_boundaries(self) -> None:
        spark_path, _profile, _cfg = self.make_profile("spark")
        spark_ctx = self.ctx(spark_path)
        windows_path, _wp, _wc = self.make_profile("windows")
        windows_ctx = self.ctx(windows_path)
        aunix_path, _ap, _ac = self.make_profile("aunix")
        aunix_ctx = self.ctx(aunix_path)
        _src, summary, _export = self.seal()
        common = dict(target_id="vm-a", build_id="x0-v1", kind="fixture", revision=REV,
                      manifest_sha256=summary["manifest_sha256"], run_id="r01",
                      payload_machine=self.machine, abi="fixture-1", expect_value="42")
        dev = at.make_request(spark_ctx, route="dev-tunnel", **common)
        self.assertEqual(dev["purpose"], "development")
        self.assertEqual(dev["route"], "dev-tunnel")
        with self.assertRaises(at.TransferError):
            at.make_request(windows_ctx, route="dev-tunnel", **common)
        with self.assertRaises(at.TransferError):
            at.make_request(aunix_ctx, **common)
        reverse_common = dict(
            target_id="vm-a", build_id="sdk-v1", kind="sdk-fixture", revision=REV,
            manifest_sha256=summary["manifest_sha256"], run_id="s01",
            payload_machine=self.machine, abi="sdk-fixture-1", expect_value="42",
            direction="aunix-to-spark",
        )
        sdk = at.make_request(aunix_ctx, **reverse_common)
        self.assertEqual(sdk["purpose"], "sdk-return")
        self.assertIsNone(sdk["route"])
        with self.assertRaises(at.TransferError):
            at.make_request(windows_ctx, **reverse_common)

    def test_preflight_missing_target_rejected_without_network(self) -> None:
        profile_path, _profile, _cfg = self.make_profile("windows")
        ctx = self.ctx(profile_path)
        ctx.runner = ScriptedRunner(lambda argv, data: self.fail("unexpected subprocess"))
        with self.assertRaises(at.TransferError) as ctxerr:
            at.preflight_local(ctx, "not-registered", "pull")
        self.assertEqual(ctxerr.exception.stage, "target")
        with self.assertRaises(at.TransferError):
            at.status_local(ctx, "not-registered", self.base / "missing.json")
