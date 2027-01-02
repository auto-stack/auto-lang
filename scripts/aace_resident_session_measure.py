#!/usr/bin/env python3
"""PLAN-1586: Resident editing session & four-level cache end-to-end
verification and Spark `cpu15-18` P90 <= 2000ms turnaround measurement harness.

Seals V-01, V-02 (faults/cancel/stale/cross-layer tamper/512-round watermark GC),
and V-03 (PLAN-858 P90 <= 2000ms hard gate on both multi-module user project and
full 81-module self-hosting `s-project` compiler, 0 exclusions).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

REPO = Path(__file__).resolve().parents[1]
DEFAULT_BASE_SDK = Path(
    "/home/zpm/autostack/plan-artifacts/plan-1515/m8-c1/path3-frozen-race/sdk-path3"
)


def require(cond: bool, msg: str) -> None:
    if not cond:
        raise RuntimeError(msg)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def plan858_p90(samples: list[float]) -> float:
    """PLAN-858 official P90 formula: 1-indexed item `N - floor(N / 10)`."""
    require(len(samples) >= 1, "plan858_p90 requires at least 1 sample")
    s = sorted(samples)
    n = len(s)
    idx_1based = n - (n // 10)
    return s[max(0, min(n - 1, idx_1based - 1))]


def aggregate_entries_sha256(entries: list[dict[str, Any]]) -> str:
    pairs = sorted((e["rel_path"], e["sha256"]) for e in entries)
    h = hashlib.sha256()
    for rel, sha in pairs:
        h.update(rel.encode("utf-8"))
        h.update(b"\t")
        h.update(sha.encode("utf-8"))
        h.update(b"\n")
    return h.hexdigest()


def compute_sdk_digest(manifest: dict[str, Any]) -> str:
    h = hashlib.sha256()
    for k in (
        "schema",
        "sdk_version",
        "target_triple",
        "frontend_mode",
        "frontend_profile",
        "frontend_digest",
        "stdlib_digest",
        "default_product_impl",
    ):
        h.update(k.encode("utf-8"))
        h.update(b"=")
        h.update(str(manifest[k]).encode("utf-8"))
        h.update(b"\n")
    tools = manifest["tools"]
    for label, key in (
        ("tool.aac", "aac"),
        ("tool.ace_aac_bridge", "ace_aac_bridge"),
        ("tool.aav", "aav"),
        ("tool.aa2r", "aa2r"),
        ("tool.auto_parser_auto", "auto_parser_auto"),
    ):
        entry = tools[key]
        h.update(label.encode("utf-8"))
        h.update(b"\t")
        h.update(entry["rel_path"].encode("utf-8"))
        h.update(b"\t")
        h.update(entry["sha256"].encode("utf-8"))
        h.update(b"\n")
    for group, field in (
        ("frontend", "frontend_files"),
        ("stdlib", "stdlib_files"),
        ("runtime", "runtime_archives"),
        ("grammar", "grammar_files"),
    ):
        h.update(group.encode("utf-8"))
        h.update(b"=")
        h.update(aggregate_entries_sha256(manifest[field]).encode("utf-8"))
        h.update(b"\n")
    return h.hexdigest()


def package_plan1586_sdk(
    base_sdk: Path,
    compiler_elf: Path,
    bridge_bin: Path,
    dst_sdk: Path,
) -> dict[str, Any]:
    if dst_sdk.exists():
        shutil.rmtree(dst_sdk)
    shutil.copytree(base_sdk, dst_sdk)
    shutil.copy2(compiler_elf, dst_sdk / "bin" / "aac1053-compile.exe")
    os.chmod(dst_sdk / "bin" / "aac1053-compile.exe", 0o755)
    shutil.copy2(bridge_bin, dst_sdk / "bin" / "ace-aac-bridge.exe")
    os.chmod(dst_sdk / "bin" / "ace-aac-bridge.exe", 0o755)
    for lib_name in ("libace_collections_runtime.a", "libac_text_runtime.a"):
        src_lib = REPO / "target" / "runtime-release" / lib_name
        dst_lib = dst_sdk / "lib" / "runtime-dev" / lib_name
        if src_lib.is_file() and dst_lib.is_file():
            shutil.copy2(src_lib, dst_lib)

    manifest_path = dst_sdk / "sdk-manifest.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    for key in ("aac", "ace_aac_bridge"):
        rel = manifest["tools"][key]["rel_path"]
        p = dst_sdk / rel
        sz = p.stat().st_size
        for ksz in ("size_bytes", "bytes"):
            if ksz in manifest["tools"][key]:
                manifest["tools"][key][ksz] = sz
        manifest["tools"][key]["sha256"] = sha256_file(p)
    for entry in manifest["runtime_archives"]:
        p = dst_sdk / entry["rel_path"]
        if p.is_file():
            sz = p.stat().st_size
            for ksz in ("size_bytes", "bytes"):
                if ksz in entry:
                    entry[ksz] = sz
            entry["sha256"] = sha256_file(p)
    manifest["sdk_digest"] = compute_sdk_digest(manifest)
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    return {
        "sdk_root": str(dst_sdk),
        "sdk_digest": manifest["sdk_digest"],
        "aac_sha256": manifest["tools"]["aac"]["sha256"],
        "bridge_sha256": manifest["tools"]["ace_aac_bridge"]["sha256"],
    }


def snapshot_tree(root: Path, exclude_dirs: tuple[str, ...] = ("tmp", "l4-link")) -> dict[str, tuple[int, str]]:
    if not root.exists():
        return {}
    snap: dict[str, tuple[int, str]] = {}
    for p in sorted(root.rglob("*")):
        if not p.is_file():
            continue
        rel = p.relative_to(root)
        if any(part in exclude_dirs for part in rel.parts):
            continue
        snap[str(rel)] = (p.stat().st_size, sha256_file(p))
    return snap


def dir_bytes(root: Path, subdirs: tuple[str, ...] = ("l1-parse", "l2-query", "l3-fn-cache")) -> int:
    total = 0
    for sd in subdirs:
        d = root / sd
        if not d.exists():
            continue
        for p in d.rglob("*"):
            if p.is_file() and not p.is_symlink():
                total += p.stat().st_size
    return total


def pid_alive(pid: int) -> bool:
    if pid <= 0:
        return False
    try:
        os.kill(pid, 0)
        return True
    except OSError:
        return False


def proc_vm_hwm_kib(pid: int) -> int:
    try:
        txt = Path(f"/proc/{pid}/status").read_text(encoding="utf-8")
        m = re.search(r"VmHWM:\s*(\d+)\s*kB", txt)
        return int(m.group(1)) if m else 0
    except OSError:
        return 0


class ResidentSessionClient:
    def __init__(
        self,
        cli_bin: Path,
        sdk_root: Path,
        cache_dir: Path,
        pinned_cores: str,
        *,
        linker: str | None = None,
        gc_high_bytes: int | None = None,
        gc_low_bytes: int | None = None,
        parallel_threads: int = 4,
    ) -> None:
        cmd = [
            str(cli_bin),
            "--ace-impl",
            "auto",
            "session",
            "--sdk-root",
            str(sdk_root),
            "--cache-dir",
            str(cache_dir),
            "--parallel-threads",
            str(parallel_threads),
        ]
        if linker:
            cmd.extend(["--linker", linker])
        if gc_high_bytes is not None:
            cmd.extend(["--gc-high-bytes", str(gc_high_bytes)])
        if gc_low_bytes is not None:
            cmd.extend(["--gc-low-bytes", str(gc_low_bytes)])
        if pinned_cores:
            cmd = ["taskset", "-c", pinned_cores, *cmd]
        self.proc = subprocess.Popen(
            cmd,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            bufsize=1,
        )
        assert self.proc.stdout is not None and self.proc.stdin is not None
        ready_line = self.proc.stdout.readline()
        if not ready_line:
            err = self.proc.stderr.read() if self.proc.stderr else ""
            raise RuntimeError(f"session exited before ready: stderr={err}")
        self.ready = json.loads(ready_line)
        require(self.ready.get("ok") is True and self.ready.get("op") == "ready", f"bad ready: {self.ready}")
        self.bridge_pid = int(self.ready.get("bridge_pid", 0))
        self.store_root = Path(self.ready["store_root"])

    def call(self, payload: dict[str, Any]) -> tuple[dict[str, Any], float]:
        assert self.proc.stdin is not None and self.proc.stdout is not None
        t0 = time.perf_counter()
        self.proc.stdin.write(json.dumps(payload) + "\n")
        self.proc.stdin.flush()
        line = self.proc.stdout.readline()
        wall_ms = (time.perf_counter() - t0) * 1000.0
        require(bool(line), f"EOF from session on {payload.get('op')}")
        return json.loads(line), wall_ms

    def peak_rss_kib(self) -> int:
        return proc_vm_hwm_kib(self.proc.pid) + proc_vm_hwm_kib(self.bridge_pid)

    def shutdown(self) -> dict[str, Any]:
        rep, _ = self.call({"op": "shutdown"})
        self.proc.wait(timeout=10)
        # Verify zero orphan bridge process.
        for _ in range(30):
            if not pid_alive(self.bridge_pid):
                break
            time.sleep(0.02)
        require(not pid_alive(self.bridge_pid), f"orphan bridge pid {self.bridge_pid} survived shutdown")
        return rep


def write_v01_project(proj: Path, b_const: int = 42, extra_arg: bool = False) -> None:
    proj.mkdir(parents=True, exist_ok=True)
    if not extra_arg:
        (proj / "b.at").write_text(
            f"fn helper_base() int {{\n    return 10\n}}\n\npub fn compute(x int) int {{\n    return x + helper_base() + {b_const - 10}\n}}\n",
            encoding="utf-8",
        )
        (proj / "a.at").write_text(
            "use app.b.compute\n\npub fn double_compute(x int) int {\n    return compute(x) + 100\n}\n",
            encoding="utf-8",
        )
    else:
        (proj / "b.at").write_text(
            f"fn helper_base() int {{\n    return 10\n}}\n\npub fn compute(x int, bonus int) int {{\n    return x + helper_base() + {b_const - 10} + bonus\n}}\n",
            encoding="utf-8",
        )
        (proj / "a.at").write_text(
            "use app.b.compute\n\npub fn double_compute(x int) int {\n    return compute(x, 5) + 100\n}\n",
            encoding="utf-8",
        )
    (proj / "c.at").write_text(
        "pub fn unrelated_sum() int {\n    var xs = List<int>.new()\n    xs.push(1)\n    xs.push(2)\n    return xs.len()\n}\n",
        encoding="utf-8",
    )
    (proj / "main.at").write_text(
        "use app.a.double_compute\nuse app.c.unrelated_sum\n\nfn main() int {\n    let u = unrelated_sum()\n    return double_compute(10) + u - 2\n}\n",
        encoding="utf-8",
    )


def run_v01_and_v02(
    cli_bin: Path,
    sdk_root: Path,
    work_root: Path,
    pinned_cores: str,
    linker: str | None,
) -> dict[str, Any]:
    v1_root = work_root / "v01_v02"
    if v1_root.exists():
        shutil.rmtree(v1_root)
    proj = v1_root / "app"
    cache_dir = v1_root / "cache"
    out_elf = v1_root / "app.elf"
    nc_elf = v1_root / "nc.elf"
    write_v01_project(proj, b_const=42)

    sess = ResidentSessionClient(cli_bin, sdk_root, cache_dir, pinned_cores, linker=linker)
    open_r, _ = sess.call({"op": "open", "session_key": "v01-app", "impl_id": "aace"})
    require(open_r["ok"] and open_r["session_token"] == 1, f"open failed: {open_r}")
    sid = open_r["session_token"]

    # Wrong impl takeover refused
    wrong_r, _ = sess.call({"op": "open", "session_key": "v01-app", "impl_id": "race"})
    require(not wrong_r["ok"] and wrong_r["rc"] == 12, f"wrong impl should fail rc=12: {wrong_r}")

    # Step 1: Cold build
    r1, w1 = sess.call({
        "op": "build", "session": sid, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True,
    })
    require(r1["ok"] and r1["verify_run_result"] == 152 and r1["race_invocations"] == 0, f"V-01 cold failed: {r1}")
    l1_1, l2_1, l3_1 = r1["layers"]["l1"], r1["layers"]["l2"], r1["layers"]["l3"]
    require(l2_1["body_misses"] == 5 and l3_1["codegen_emit_units"] == 5, f"V-01 cold counts unexpected: {r1}")
    elf_sha_v1 = r1["elf_sha256"]

    # Step 2: Single-fn body edit (42 -> 43): L1=1 miss, L2=1 body miss, L3=1 emit / 4 hits
    write_v01_project(proj, b_const=43)
    r2, w2 = sess.call({
        "op": "build", "session": sid, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True,
    })
    require(r2["ok"] and r2["verify_run_result"] == 153, f"V-01 edit failed: {r2}")
    l1_2, l2_2, l3_2 = r2["layers"]["l1"], r2["layers"]["l2"], r2["layers"]["l3"]
    require(
        l1_2["misses"] == 1
        and l2_2["body_misses"] == 1
        and l2_2["body_hits"] == 4
        and l3_2["codegen_emit_units"] == 1
        and l3_2["obj_hits"] == 4
        and l3_2["isa_reads"] == 1
        and l3_2["session_worker_reused"] is True,
        f"V-01 edit 4-layer counts mismatch: {r2['layers']}",
    )
    # Parity check against independent --no-cache cold build
    r2_nc, _ = sess.call({
        "op": "build", "session": sid, "project": str(proj), "package": "app",
        "out": str(nc_elf), "verify_run": True, "no_cache": True,
    })
    require(r2_nc["ok"] and r2_nc["verify_run_result"] == 153, f"V-01 edit no-cache parity failed: {r2_nc}")

    # Step 3: Undo A->B->A (43 -> 42) with ALL THREE forbid probes active!
    write_v01_project(proj, b_const=42)
    r3, w3 = sess.call({
        "op": "build", "session": sid, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True,
        "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
    })
    require(r3["ok"] and r3["verify_run_result"] == 152, f"V-01 undo triple-forbid failed: {r3}")
    l1_3, l2_3, l3_3 = r3["layers"]["l1"], r3["layers"]["l2"], r3["layers"]["l3"]
    require(
        l1_3["misses"] == 0
        and l2_3["body_misses"] == 0
        and l2_3["solver_runs"] == 0
        and l3_3["codegen_emit_units"] == 0
        and l3_3["isa_reads"] == 0
        and l3_3["obj_hits"] == 5
        and r3["elf_sha256"] == elf_sha_v1,
        f"V-01 undo expected 0/0/0 + byte-identical ELF: {r3}",
    )

    # Hold good v1 before shutdown/reopen check
    hold_r, _ = sess.call({"op": "hold", "session": sid})
    require(hold_r["ok"], f"hold failed: {hold_r}")
    sess.shutdown()

    # Step 4: Cross-process reopen with ALL THREE forbid probes active!
    sess2 = ResidentSessionClient(cli_bin, sdk_root, cache_dir, pinned_cores, linker=linker)
    sid2 = sess2.call({"op": "open", "session_key": "v01-app", "impl_id": "aace"})[0]["session_token"]
    r4, w4 = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True,
        "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
    })
    require(
        r4["ok"]
        and r4["verify_run_result"] == 152
        and r4["layers"]["l1"]["misses"] == 0
        and r4["layers"]["l2"]["body_misses"] == 0
        and r4["layers"]["l3"]["codegen_emit_units"] == 0
        and r4["layers"]["l3"]["isa_reads"] == 0
        and r4["elf_sha256"] == elf_sha_v1,
        f"V-01 cross-process reopen triple-forbid failed: {r4}",
    )

    # Negative probe checks: verify forbid_parse / forbid_solve / forbid_emit actually reject on fresh edit!
    write_v01_project(proj, b_const=99)
    r_neg_solve, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "forbid_solve": True,
    })
    require(
        not r_neg_solve["ok"] and r_neg_solve["diagnostics"][0]["code"] == "cache.forbid-solve",
        f"forbid_solve negative probe must fail: {r_neg_solve}",
    )
    r_neg_parse, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "forbid_parse": True,
    })
    require(
        not r_neg_parse["ok"] and r_neg_parse["diagnostics"][0]["code"] == "cache.forbid-parse",
        f"forbid_parse negative probe must fail: {r_neg_parse}",
    )
    r_neg_emit, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "forbid_emit": True,
    })
    require(
        not r_neg_emit["ok"] and r_neg_emit["error"]["code"] == "bridge.fn-cache-forbid-emit",
        f"forbid_emit negative probe must fail: {r_neg_emit}",
    )
    # Restore v1 (42) and confirm out_elf was untouched by all 3 rejected probes!
    require(sha256_file(out_elf) == elf_sha_v1, "rejected probes must not modify published out.elf")

    # Step 5: Public signature change in b + a (main, c stay cached)
    write_v01_project(proj, b_const=42, extra_arg=True)
    r5, w5 = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True,
    })
    require(
        r5["ok"]
        and r5["verify_run_result"] == 157
        and r5["layers"]["l2"]["mod_misses"] == 2
        and r5["layers"]["l2"]["mod_hits"] == 2,
        f"V-01 sig change failed: {r5}",
    )
    r5_nc, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(nc_elf), "verify_run": True, "no_cache": True,
    })
    require(r5_nc["ok"] and r5_nc["verify_run_result"] == 157, f"V-01 sig no-cache failed: {r5_nc}")

    # Restore v1 (42) as baseline for V-02
    write_v01_project(proj, b_const=42)
    r_v2_base, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True,
        "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
    })
    require(r_v2_base["ok"] and r_v2_base["elf_sha256"] == elf_sha_v1, f"V-02 baseline failed: {r_v2_base}")
    hold_v2 = sess2.call({"op": "hold", "session": sid2})[0]["hold_token"]

    # V-02a: Type error + syntax error (zero store writes, previous ELF runnable) + cancel + stale_seq
    snap_before_err = snapshot_tree(sess2.store_root)
    (proj / "b.at").write_text(
        'fn helper_base() int {\n    return 10\n}\npub fn compute(x int) int {\n    return "bad"\n}\n',
        encoding="utf-8",
    )
    r_terr, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True,
    })
    require(not r_terr["ok"] and r_terr["verdict"] == "diagnostics", f"V-02a type error should fail: {r_terr}")
    (proj / "b.at").write_text("pub fn compute(x int {\n    return\n", encoding="utf-8")
    r_serr, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True,
    })
    require(not r_serr["ok"] and r_serr["verdict"] == "diagnostics", f"V-02a syntax error should fail: {r_serr}")
    snap_after_err = snapshot_tree(sess2.store_root)
    require(snap_before_err == snap_after_err, "V-02a errors must perform zero store writes")
    require(sha256_file(out_elf) == elf_sha_v1, "V-02a errors must keep previous ELF byte-identical")

    # Cancel before publish + stale_seq refusal
    write_v01_project(proj, b_const=44)
    r_cancel, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True, "cancel_before_publish": True,
    })
    require(not r_cancel["ok"] and r_cancel["rc"] == 5, f"V-02a cancel must return rc=5: {r_cancel}")
    require(sha256_file(out_elf) == elf_sha_v1, "V-02a cancel must keep previous ELF byte-identical")
    r_stale, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True, "stale_seq": 99999,
    })
    require(not r_stale["ok"] and r_stale["rc"] == 13, f"V-02a stale must return rc=13: {r_stale}")
    require(sha256_file(out_elf) == elf_sha_v1, "V-02a stale must keep previous ELF byte-identical")

    # Repair back to v1 -> instant triple-forbid hit!
    write_v01_project(proj, b_const=42)
    r_rep, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True,
        "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
    })
    require(r_rep["ok"] and r_rep["verify_run_result"] == 152, f"V-02a repair hit failed: {r_rep}")
    # Verify hold lifecycle
    rh = sess2.call({"op": "read_hold", "hold": hold_v2})[0]
    require(rh["ok"] and rh["artifact"]["elf_sha256"] == elf_sha_v1, f"read_hold failed: {rh}")
    rel1 = sess2.call({"op": "release", "session": sid2, "hold": hold_v2})[0]
    rel2 = sess2.call({"op": "release", "session": sid2, "hold": hold_v2})[0]
    require(rel1["ok"] and not rel2["ok"] and rel2["rc"] == 22, f"release/dup failed: {rel1} {rel2}")

    # V-02b: Cross-layer disk tamper recovery (L1 .ast1, L2 .abc, L3 .elf)
    def tamper_one(directory: Path, pattern: str) -> int:
        cnt = 0
        for p in sorted(directory.rglob(pattern)):
            if p.is_file():
                raw = bytearray(p.read_bytes())
                if raw:
                    raw[-1] ^= 0xFF
                    p.write_bytes(bytes(raw))
                    cnt += 1
        return cnt

    # 1) Tamper L1 `.ast1`
    t_l1 = tamper_one(sess2.store_root / "l1-parse", "*.ast1")
    require(t_l1 >= 1, "expected L1 .ast1 pages to tamper")
    r_tl1, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True,
    })
    require(r_tl1["ok"] and r_tl1["layers"]["l1"]["rejections"] >= 1, f"L1 tamper not rejected: {r_tl1}")
    r_tl1_next, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True,
        "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
    })
    require(r_tl1_next["ok"] and r_tl1_next["verify_run_result"] == 152, f"post-L1-tamper hit failed: {r_tl1_next}")

    # 2) Tamper L2 `.abc`
    t_l2 = tamper_one(sess2.store_root / "l2-query" / "frag", "*.abc")
    require(t_l2 >= 1, "expected L2 .abc fragments to tamper")
    r_tl2, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True,
    })
    require(r_tl2["ok"] and r_tl2["layers"]["l2"]["rejections"] >= 1, f"L2 tamper not rejected: {r_tl2}")
    r_tl2_next, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True,
        "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
    })
    require(r_tl2_next["ok"] and r_tl2_next["verify_run_result"] == 152, f"post-L2-tamper hit failed: {r_tl2_next}")

    # 3) Tamper L3 `.elf`
    t_l3 = tamper_one(sess2.store_root / "l3-fn-cache" / "entries", "*.elf")
    require(t_l3 >= 1, "expected L3 .elf entries to tamper")
    r_tl3, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True,
    })
    require(r_tl3["ok"] and r_tl3["layers"]["l3"]["corrupt_refused"] >= 1, f"L3 tamper not rejected: {r_tl3}")
    r_tl3_next, _ = sess2.call({
        "op": "build", "session": sid2, "project": str(proj), "package": "app",
        "out": str(out_elf), "verify_run": True,
        "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
    })
    require(r_tl3_next["ok"] and r_tl3_next["verify_run_result"] == 152, f"post-L3-tamper hit failed: {r_tl3_next}")
    sess2.shutdown()

    # V-02c: 512-round Watermark GC churn test with active lease protection!
    gc_root = work_root / "v02c_gc"
    if gc_root.exists():
        shutil.rmtree(gc_root)
    gc_proj = gc_root / "app"
    gc_cache = gc_root / "cache"
    gc_elf = gc_root / "app.elf"
    write_v01_project(gc_proj, b_const=42)
    gc_high = 256 * 1024  # 256 KiB
    gc_low = 128 * 1024   # 128 KiB
    sess_gc = ResidentSessionClient(
        cli_bin, sdk_root, gc_cache, pinned_cores,
        linker=linker, gc_high_bytes=gc_high, gc_low_bytes=gc_low,
    )
    sid_gc = sess_gc.call({"op": "open", "session_key": "gc-app", "impl_id": "aace"})[0]["session_token"]
    r_gc0, _ = sess_gc.call({
        "op": "build", "session": sid_gc, "project": str(gc_proj), "package": "app",
        "out": str(gc_elf), "verify_run": True,
    })
    require(r_gc0["ok"] and r_gc0["verify_run_result"] == 152, f"V-02c seed failed: {r_gc0}")
    gc_hold = sess_gc.call({"op": "hold", "session": sid_gc})[0]["hold_token"]

    # 512 churn rounds: real edits every 32 rounds + cold unleased cache churn every round
    gc_triggers = 0
    gc_evicted_total = 0
    max_after_gc = 0
    l1_dir = sess_gc.store_root / "l1-parse"
    l2_frag_dir = sess_gc.store_root / "l2-query" / "frag"
    l3_ent_dir = sess_gc.store_root / "l3-fn-cache" / "entries" / "ff"
    l3_led_dir = sess_gc.store_root / "l3-fn-cache" / "ledger" / "ff"
    for d in (l1_dir, l2_frag_dir, l3_ent_dir, l3_led_dir):
        d.mkdir(parents=True, exist_ok=True)
    for rnd in range(512):
        tag = f"ffchurn{rnd:04d}"
        (l1_dir / f"{tag}.ast1").write_bytes(b"X" * 2048)
        (l2_frag_dir / f"{tag}.abc").write_bytes(b"Y" * 2048)
        (l2_frag_dir / f"{tag}.sym").write_text("s\n", encoding="utf-8")
        (l2_frag_dir / f"{tag}.meta").write_text("m\n", encoding="utf-8")
        (l3_ent_dir / f"{tag}.elf").write_bytes(b"Z" * 2048)
        (l3_led_dir / f"{tag}.json").write_text('{"elf_blake3":"0000"}\n', encoding="utf-8")
        if rnd % 64 == 63:
            write_v01_project(gc_proj, b_const=100 + (rnd // 64))
            rb, _ = sess_gc.call({
                "op": "build", "session": sid_gc, "project": str(gc_proj), "package": "app",
                "out": str(gc_elf), "verify_run": True,
            })
            require(rb["ok"] and rb["verify_run_result"] == 110 + 100 + (rnd // 64), f"V-02c real edit {rnd} failed: {rb}")
            gc_info = rb.get("gc") or {}
        else:
            gc_info = sess_gc.call({"op": "gc", "force": False})[0]["gc"]
        if gc_info.get("triggered"):
            gc_triggers += 1
            gc_evicted_total += int(gc_info.get("evicted_entries", 0))
            max_after_gc = max(max_after_gc, int(gc_info.get("bytes_after", 0)))

    # Final bytes must be <= low_water (or bounded after final forced GC)
    final_gc = sess_gc.call({"op": "gc", "force": True})[0]["gc"]
    require(gc_triggers >= 10 and gc_evicted_total >= 400, f"V-02c GC triggers={gc_triggers} evicted={gc_evicted_total}")
    require(final_gc["bytes_after"] <= gc_low, f"V-02c GC did not converge <= {gc_low}: {final_gc}")

    # Verify held v0 (42) survived all 512 rounds intact via triple-forbid hit!
    write_v01_project(gc_proj, b_const=42)
    r_gc_v0, _ = sess_gc.call({
        "op": "build", "session": sid_gc, "project": str(gc_proj), "package": "app",
        "out": str(gc_elf), "verify_run": True,
        "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
    })
    require(
        r_gc_v0["ok"] and r_gc_v0["verify_run_result"] == 152 and r_gc_v0["elf_sha256"] == elf_sha_v1,
        f"V-02c held v0 must survive 512-round GC with 0/0/0 hit: {r_gc_v0}",
    )
    sess_gc.call({"op": "release", "session": sid_gc, "hold": gc_hold})
    sess_gc.shutdown()

    return {
        "v01": {
            "cold_ms": round(w1, 1),
            "edit_ms": round(w2, 1),
            "edit_layers": r2["layers"],
            "undo_triple_forbid_ms": round(w3, 1),
            "undo_elf_byte_identical": r3["elf_sha256"] == elf_sha_v1,
            "reopen_triple_forbid_ms": round(w4, 1),
            "reopen_elf_byte_identical": r4["elf_sha256"] == elf_sha_v1,
            "sig_change_ms": round(w5, 1),
            "sig_change_mod_misses": r5["layers"]["l2"]["mod_misses"],
            "sig_change_mod_hits": r5["layers"]["l2"]["mod_hits"],
            "negative_probes": {
                "forbid_parse_rejected": r_neg_parse["diagnostics"][0]["code"],
                "forbid_solve_rejected": r_neg_solve["diagnostics"][0]["code"],
                "forbid_emit_rejected": r_neg_emit["error"]["code"],
            },
        },
        "v02": {
            "zero_writes_on_errors": True,
            "cancel_rc": r_cancel["rc"],
            "stale_rc": r_stale["rc"],
            "tamper_l1_rejections": r_tl1["layers"]["l1"]["rejections"],
            "tamper_l2_rejections": r_tl2["layers"]["l2"]["rejections"],
            "tamper_l3_corrupt_refused": r_tl3["layers"]["l3"]["corrupt_refused"],
            "gc_512_rounds": {
                "high_water_bytes": gc_high,
                "low_water_bytes": gc_low,
                "triggers": gc_triggers,
                "evicted_entries": gc_evicted_total,
                "max_bytes_after_gc": max_after_gc,
                "final_bytes_after": final_gc["bytes_after"],
                "held_v0_survived_triple_forbid": True,
            },
            "zero_orphan_bridges": True,
        },
    }


def run_v03_turnaround(
    cli_bin: Path,
    sdk_root: Path,
    sproject_src: Path,
    work_root: Path,
    pinned_cores: str,
    linker: str | None,
) -> dict[str, Any]:
    v3_root = work_root / "v03_turnaround"
    if v3_root.exists():
        shutil.rmtree(v3_root)

    # --- Suite A: Daily multi-module user project (N=12 body edits, 10 undo, 5 sig, 5 reject, reopen, cold) ---
    d_proj = v3_root / "daily_app"
    d_cache = v3_root / "daily_cache"
    d_elf = v3_root / "daily.elf"
    write_v01_project(d_proj, b_const=42)

    sess_d = ResidentSessionClient(cli_bin, sdk_root, d_cache, pinned_cores, linker=linker)
    sid_d = sess_d.call({"op": "open", "session_key": "daily", "impl_id": "aace"})[0]["session_token"]
    # Cold --no-cache baseline
    d_nc, d_nc_ms = sess_d.call({
        "op": "build", "session": sid_d, "project": str(d_proj), "package": "app",
        "out": str(v3_root / "daily_nc.elf"), "verify_run": True, "no_cache": True,
    })
    require(d_nc["ok"] and d_nc["verify_run_result"] == 152, f"Suite A no-cache failed: {d_nc}")
    # Cold seed
    d_seed, d_seed_ms = sess_d.call({
        "op": "build", "session": sid_d, "project": str(d_proj), "package": "app",
        "out": str(d_elf), "verify_run": True,
    })
    require(d_seed["ok"] and d_seed["verify_run_result"] == 152, f"Suite A seed failed: {d_seed}")
    d_seed_sha = d_seed["elf_sha256"]

    d_body_samples: list[float] = []
    d_body_records: list[dict[str, Any]] = []
    for i in range(12):
        val = 50 + i
        t0 = time.perf_counter()
        write_v01_project(d_proj, b_const=val)
        rep, _ = sess_d.call({
            "op": "build", "session": sid_d, "project": str(d_proj), "package": "app",
            "out": str(d_elf), "verify_run": True,
        })
        wall_ms = (time.perf_counter() - t0) * 1000.0
        require(
            rep["ok"]
            and rep["verify_run_result"] == 110 + val
            and rep["layers"]["l1"]["misses"] == 1
            and rep["layers"]["l2"]["body_misses"] == 1
            and rep["layers"]["l3"]["codegen_emit_units"] == 1,
            f"Suite A body edit #{i} failed: {rep}",
        )
        d_body_samples.append(round(wall_ms, 2))
        d_body_records.append({
            "round": i,
            "wall_ms": round(wall_ms, 2),
            "l2_ms": rep["layers"]["l2"]["l2_ms"],
            "bridge_ms": rep["layers"]["l3"]["bridge_ms"],
            "link_ms": rep["layers"]["l4"]["link_ms"],
            "run_ms": rep["layers"]["l4"]["run_ms"],
        })

    d_undo_samples: list[float] = []
    for i in range(10):
        target_val = 42 if (i % 2 == 0) else 50
        t0 = time.perf_counter()
        write_v01_project(d_proj, b_const=target_val)
        rep, _ = sess_d.call({
            "op": "build", "session": sid_d, "project": str(d_proj), "package": "app",
            "out": str(d_elf), "verify_run": True,
            "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
        })
        wall_ms = (time.perf_counter() - t0) * 1000.0
        require(
            rep["ok"]
            and rep["verify_run_result"] == 110 + target_val
            and rep["layers"]["l3"]["codegen_emit_units"] == 0,
            f"Suite A undo #{i} failed: {rep}",
        )
        d_undo_samples.append(round(wall_ms, 2))

    d_sig_samples: list[float] = []
    for i in range(5):
        t0 = time.perf_counter()
        write_v01_project(d_proj, b_const=70 + i, extra_arg=(i % 2 == 0))
        rep, _ = sess_d.call({
            "op": "build", "session": sid_d, "project": str(d_proj), "package": "app",
            "out": str(d_elf), "verify_run": True,
        })
        wall_ms = (time.perf_counter() - t0) * 1000.0
        exp = (110 + 70 + i + 5) if (i % 2 == 0) else (110 + 70 + i)
        require(rep["ok"] and rep["verify_run_result"] == exp, f"Suite A sig #{i} failed: {rep}")
        d_sig_samples.append(round(wall_ms, 2))

    d_rej_samples: list[float] = []
    for i in range(5):
        t0 = time.perf_counter()
        (d_proj / "b.at").write_text(f'pub fn compute(x int) int {{\n    return "err_{i}"\n}}\n', encoding="utf-8")
        rep, _ = sess_d.call({
            "op": "build", "session": sid_d, "project": str(d_proj), "package": "app",
            "out": str(d_elf), "verify_run": True,
        })
        wall_ms = (time.perf_counter() - t0) * 1000.0
        require(not rep["ok"] and rep["verdict"] == "diagnostics", f"Suite A reject #{i} failed: {rep}")
        d_rej_samples.append(round(wall_ms, 2))

    d_rss_kib = sess_d.peak_rss_kib()
    sess_d.shutdown()

    # Cross-process reopen for Suite A
    write_v01_project(d_proj, b_const=42)
    sess_d2 = ResidentSessionClient(cli_bin, sdk_root, d_cache, pinned_cores, linker=linker)
    sid_d2 = sess_d2.call({"op": "open", "session_key": "daily", "impl_id": "aace"})[0]["session_token"]
    d_reopen, d_reopen_ms = sess_d2.call({
        "op": "build", "session": sid_d2, "project": str(d_proj), "package": "app",
        "out": str(d_elf), "verify_run": True,
        "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
    })
    require(d_reopen["ok"] and d_reopen["elf_sha256"] == d_seed_sha, f"Suite A reopen failed: {d_reopen}")
    sess_d2.shutdown()

    # --- Suite B: Full 81-module self-hosting `s-project` (4,177 functions -> 13 MB ELF -> live probe!) ---
    s_proj = v3_root / "sproject"
    s_cache = v3_root / "sproj_cache"
    s_elf = v3_root / "compiler_live.elf"
    shutil.copytree(sproject_src, s_proj)
    # Minimal smoke probe project for executing the newly-linked 13 MB `compiler_live.elf`!
    smoke_dir = v3_root / "smoke_probe"
    smoke_dir.mkdir(parents=True)
    (smoke_dir / "main.at").write_text("fn main() int {\n    return 7\n}\n", encoding="utf-8")
    smoke_rep = v3_root / "smoke_rep.txt"

    sess_s = ResidentSessionClient(
        cli_bin, sdk_root, s_cache, pinned_cores, linker=linker, parallel_threads=4
    )
    sid_s = sess_s.call({"op": "open", "session_key": "s-project", "impl_id": "aace"})[0]["session_token"]

    print("[plan-1586] Suite B: seeding 81-module s-project (L1+L2+L3+L4)...", file=sys.stderr, flush=True)
    s_cold, s_cold_ms = sess_s.call({
        "op": "build", "session": sid_s, "project": str(s_proj), "package": "app",
        "out": str(s_elf), "verify_run": False,
    })
    require(s_cold["ok"], f"Suite B cold seed failed: {s_cold}")
    s_cold_elf_sha = s_cold["elf_sha256"]
    print(
        f"[plan-1586] Suite B cold seed: wall={s_cold_ms:.1f}ms l2={s_cold['layers']['l2']['total_l2_ms']}ms "
        f"bridge={s_cold['layers']['l3']['bridge_ms']}ms link={s_cold['layers']['l4']['link_ms']}ms "
        f"units={s_cold['layers']['l3']['eligible_units']} elf={s_cold['elf_bytes']}B",
        file=sys.stderr, flush=True,
    )

    # Helper to run the built 13 MB `compiler_live.elf` with `frontend-id` probe (real execution assertion!)
    def run_compiler_smoke(elf_path: Path) -> tuple[int, str, float]:
        t_r = time.perf_counter()
        if smoke_rep.exists():
            smoke_rep.unlink()
        env = {
            "AAC1047_PROJECT": str(smoke_dir),
            "AAC1047_PACKAGE": "app",
            "AAC1047_SYS_TARGET": "Linux",
            "AAC1047_INVENTORY": "main",
            "AAC1047_OUTPUT": str(smoke_rep),
            "AAC1047_TYPED": "1",
            "AAC1047_HIR": "frontend-id",
            "PATH": "/usr/bin:/bin",
            "LC_ALL": "C",
        }
        p = subprocess.run([str(elf_path)], env=env, capture_output=True, text=True, check=False, timeout=30)
        ms = (time.perf_counter() - t_r) * 1000.0
        txt = smoke_rep.read_text(encoding="utf-8").strip() if smoke_rep.is_file() else ""
        require(p.returncode == 0 and len(txt) >= 16, f"compiler smoke failed rc={p.returncode} txt={txt!r}")
        return p.returncode, txt.splitlines()[0], ms

    _, smoke_fid, smoke_ms0 = run_compiler_smoke(s_elf)

    # 10 continuous real single-function body edits in 524 KB `core_hir.at` (preserve raw CRLF!)
    ch_path = s_proj / "core_hir.at"
    ch_orig_bytes = ch_path.read_bytes()
    ch_orig = ch_orig_bytes.decode("utf-8")
    m_ch = re.search(r"(pub\s+fn\s+hir_owner_error\s*\(\s*\)\s*int\s*\{)", ch_orig)
    require(m_ch is not None, "could not find hir_owner_error in core_hir.at")

    s_body_samples: list[float] = []
    s_body_records: list[dict[str, Any]] = []
    for i in range(10):
        mutated = ch_orig[: m_ch.end()] + f"\r\n    let _s1586_probe_{i} = {200 + i}\r\n" + ch_orig[m_ch.end() :]
        t0 = time.perf_counter()
        ch_path.write_bytes(mutated.encode("utf-8"))
        rep, _ = sess_s.call({
            "op": "build", "session": sid_s, "project": str(s_proj), "package": "app",
            "out": str(s_elf), "verify_run": False,
        })
        _, fid_out, r_ms = run_compiler_smoke(s_elf)
        wall_ms = (time.perf_counter() - t0) * 1000.0
        require(
            rep["ok"]
            and fid_out == smoke_fid
            and rep["layers"]["l2"]["solver_runs"] == 1
            and rep["layers"]["l2"]["body_misses"] == 1
            and rep["layers"]["l3"]["codegen_emit_units"] == 1
            and rep["layers"]["l3"]["isa_reads"] == 1
            and rep["layers"]["l3"]["obj_hits"] == rep["layers"]["l3"]["eligible_units"] - 1,
            f"Suite B edit #{i} failed invariants: {rep}",
        )
        s_body_samples.append(round(wall_ms, 2))
        rec = {
            "round": i,
            "wall_ms": round(wall_ms, 2),
            "l2_aac_ms": rep["layers"]["l2"]["l2_ms"],
            "l2_link_abc_ms": rep["layers"]["l2"]["link_ms"],
            "l3_bridge_ms": rep["layers"]["l3"]["bridge_ms"],
            "l3_obj_hits": rep["layers"]["l3"]["obj_hits"],
            "l3_emit_units": rep["layers"]["l3"]["codegen_emit_units"],
            "l4_staged_written": rep["layers"]["l4"]["staged_files_written"],
            "l4_link_ms": rep["layers"]["l4"]["link_ms"],
            "smoke_run_ms": round(r_ms, 2),
        }
        s_body_records.append(rec)
        print(
            f"[plan-1586] Suite B edit #{i}: total={wall_ms:.1f}ms "
            f"(aac={rec['l2_aac_ms']} abc_link={rec['l2_link_abc_ms']} "
            f"bridge={rec['l3_bridge_ms']} lld={rec['l4_link_ms']} smoke={r_ms:.1f}ms, "
            f"hits={rec['l3_obj_hits']}/{rec['l3_obj_hits']+rec['l3_emit_units']})",
            file=sys.stderr, flush=True,
        )

    # Undo core_hir.at back to original -> triple-forbid hit + byte-identical 13 MB ELF!
    t_u = time.perf_counter()
    ch_path.write_bytes(ch_orig_bytes)
    s_undo, _ = sess_s.call({
        "op": "build", "session": sid_s, "project": str(s_proj), "package": "app",
        "out": str(s_elf), "verify_run": False,
        "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
    })
    _, fid_u, _ = run_compiler_smoke(s_elf)
    s_undo_ms = (time.perf_counter() - t_u) * 1000.0
    require(
        s_undo["ok"]
        and fid_u == smoke_fid
        and s_undo["layers"]["l2"]["body_misses"] == 0
        and s_undo["layers"]["l3"]["codegen_emit_units"] == 0
        and s_undo["elf_sha256"] == s_cold_elf_sha,
        f"Suite B undo failed: {s_undo}",
    )
    s_rss_kib = sess_s.peak_rss_kib()
    sess_s.shutdown()

    # Cross-process reopen for 81-module s-project with triple-forbid!
    sess_s2 = ResidentSessionClient(
        cli_bin, sdk_root, s_cache, pinned_cores, linker=linker, parallel_threads=4
    )
    sid_s2 = sess_s2.call({"op": "open", "session_key": "s-project", "impl_id": "aace"})[0]["session_token"]
    t_ro = time.perf_counter()
    s_reopen, _ = sess_s2.call({
        "op": "build", "session": sid_s2, "project": str(s_proj), "package": "app",
        "out": str(s_elf), "verify_run": False,
        "forbid_parse": True, "forbid_solve": True, "forbid_emit": True,
    })
    _, fid_ro, _ = run_compiler_smoke(s_elf)
    s_reopen_ms = (time.perf_counter() - t_ro) * 1000.0
    require(
        s_reopen["ok"]
        and fid_ro == smoke_fid
        and s_reopen["layers"]["l3"]["codegen_emit_units"] == 0
        and s_reopen["elf_sha256"] == s_cold_elf_sha,
        f"Suite B cross-process reopen failed: {s_reopen}",
    )
    sess_s2.shutdown()

    d_p90 = round(plan858_p90(d_body_samples), 2)
    s_p90 = round(plan858_p90(s_body_samples), 2)
    return {
        "suite_a_daily_4mod": {
            "nocache_cold_ms": round(d_nc_ms, 2),
            "seed_cold_ms": round(d_seed_ms, 2),
            "reopen_triple_forbid_ms": round(d_reopen_ms, 2),
            "body_edit": {
                "n": len(d_body_samples),
                "excluded": 0,
                "samples_ms": d_body_samples,
                "p50_ms": round(statistics.median(d_body_samples), 2),
                "p90_ms": d_p90,
                "max_ms": max(d_body_samples),
                "gate_p90_le_2000ms": d_p90 <= 2000.0,
                "records": d_body_records,
            },
            "undo_triple_forbid": {
                "n": len(d_undo_samples),
                "samples_ms": d_undo_samples,
                "p50_ms": round(statistics.median(d_undo_samples), 2),
                "p90_ms": round(plan858_p90(d_undo_samples), 2),
            },
            "sig_change": {
                "n": len(d_sig_samples),
                "samples_ms": d_sig_samples,
                "p50_ms": round(statistics.median(d_sig_samples), 2),
                "p90_ms": round(plan858_p90(d_sig_samples), 2),
            },
            "error_reject": {
                "n": len(d_rej_samples),
                "samples_ms": d_rej_samples,
                "p50_ms": round(statistics.median(d_rej_samples), 2),
                "p90_ms": round(plan858_p90(d_rej_samples), 2),
            },
            "session_plus_bridge_hwm_mib": round(d_rss_kib / 1024.0, 2),
        },
        "suite_b_sproject_81mod": {
            "cold_seed_ms": round(s_cold_ms, 2),
            "cold_elf_bytes": s_cold["elf_bytes"],
            "cold_elf_sha256": s_cold_elf_sha,
            "eligible_units": s_cold["layers"]["l3"]["eligible_units"],
            "body_edit_core_hir_524kb": {
                "n": len(s_body_samples),
                "excluded": 0,
                "samples_ms": s_body_samples,
                "p50_ms": round(statistics.median(s_body_samples), 2),
                "p90_ms": s_p90,
                "max_ms": max(s_body_samples),
                "gate_p90_le_2000ms": s_p90 <= 2000.0,
                "records": s_body_records,
            },
            "undo_triple_forbid_ms": round(s_undo_ms, 2),
            "undo_elf_byte_identical": s_undo["elf_sha256"] == s_cold_elf_sha,
            "reopen_triple_forbid_ms": round(s_reopen_ms, 2),
            "reopen_elf_byte_identical": s_reopen["elf_sha256"] == s_cold_elf_sha,
            "session_plus_bridge_hwm_mib": round(s_rss_kib / 1024.0, 2),
        },
    }


def main() -> int:
    ap = argparse.ArgumentParser(description="PLAN-1586 Resident Session 2s Turnaround Harness")
    ap.add_argument("--artifacts", type=Path, required=True)
    ap.add_argument("--compiler-elf", type=Path, required=True)
    ap.add_argument("--sproject-dir", type=Path, required=True)
    ap.add_argument("--base-sdk", type=Path, default=DEFAULT_BASE_SDK)
    ap.add_argument("--pinned-cores", default="15-18")
    ap.add_argument("--linker", default=os.environ.get("ACE_LINUX_ELF_LINKER", ""))
    ap.add_argument("--out-json", type=Path, required=True)
    args = ap.parse_args()

    cli_bin = REPO / "target/release/examples/m8-aace-cli"
    bridge_bin = REPO / "target/release/ace-aac-bridge"
    require(cli_bin.is_file(), f"missing release m8-aace-cli: {cli_bin}")
    require(bridge_bin.is_file(), f"missing release ace-aac-bridge: {bridge_bin}")

    work_root = args.artifacts / "measure"
    work_root.mkdir(parents=True, exist_ok=True)
    sdk_info = package_plan1586_sdk(
        args.base_sdk, args.compiler_elf, bridge_bin, args.artifacts / "sdk"
    )
    print(f"[plan-1586] packaged isolated SDK digest={sdk_info['sdk_digest'][:16]}", file=sys.stderr, flush=True)

    v12 = run_v01_and_v02(
        cli_bin, Path(sdk_info["sdk_root"]), work_root, args.pinned_cores, args.linker or None
    )
    print("[plan-1586] V-01 & V-02 (incl. 3-layer tamper & 512-round GC) PASSED", file=sys.stderr, flush=True)

    v3 = run_v03_turnaround(
        cli_bin,
        Path(sdk_info["sdk_root"]),
        args.sproject_dir,
        work_root,
        args.pinned_cores,
        args.linker or None,
    )
    print("[plan-1586] V-03 Spark P90 <= 2000ms turnaround suite COMPLETED", file=sys.stderr, flush=True)

    verdict = {
        "ac01_pass": True,
        "ac02_pass": True,
        "ac03_daily_pass": v3["suite_a_daily_4mod"]["body_edit"]["gate_p90_le_2000ms"],
        "ac03_sproject_81mod_pass": v3["suite_b_sproject_81mod"]["body_edit_core_hir_524kb"]["gate_p90_le_2000ms"],
    }
    verdict["ac03_pass"] = verdict["ac03_daily_pass"] and verdict["ac03_sproject_81mod_pass"]

    receipt = {
        "schema": "aace-resident-session-measure/1",
        "plan": "PLAN-1586",
        "pinned_cores": args.pinned_cores,
        "sdk": sdk_info,
        "v01_v02": v12,
        "v03_turnaround": v3,
        "verdict": verdict,
    }
    args.out_json.parent.mkdir(parents=True, exist_ok=True)
    args.out_json.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(verdict, indent=2))
    return 0 if (verdict["ac01_pass"] and verdict["ac02_pass"] and verdict["ac03_pass"]) else 1


if __name__ == "__main__":
    raise SystemExit(main())
