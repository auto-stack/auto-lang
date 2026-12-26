#!/usr/bin/env python3
"""PLAN-1474 (M6 B2): Spark Linux ARM64 Rust generated bindings, bulk data,
writable-slice rollback/commit, panic isolation (unwind vs abort), and A2R
sync Option/Result/RAII handle resource lifecycle driver.

Usage:
    python3 -B scripts/m6_bulk_bindings.py --root "$P/bulk" --out "$P/run"
"""

import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
from time import monotonic

from ace_linux_suite import invoke, sha256
from spark_parity import BIN, EXAMPLES, LIB, ROOT, TARGET, check_elf, command, write

MANIFEST_SCHEMA = 'm6.bulk-bindings-fixture/1'
APPROVAL_SCHEMA = 'm6.bulk-bindings-approval/1'
EXPECTED_ABI = 'aapcs64'
CAPS = ['foreign.scalar', 'foreign.resource', 'console.stdout']

# V-01: Same-source Auto batch program shared verbatim across AV, Direct AC, and A2R.
# Exercises:
# - Public methods on concrete typed instance `BatchConfig(2, 7)`
# - UTF-8 `"A\u{4E2D}\u{1F600}\0"` (9 bytes including embedded NUL) + empty `""`
# - Raw bytes `[0, 255, 122, 0]` (0x00 0xFF ...) + empty `List<u8>.new()`
# - Struct slice `List<BatchRecord>` element ordering + exact single business call per batch
# - CEnum `BatchMode` (`Sum = 1`, `Weighted = 2`)
V01_BULK_SRC = r"""use.rs m6_bulk
type BatchRecord { id i32; weight i32 }
type BatchConfig { scale i32; bias i32 }

fn main() int {
    let cfg = BatchConfig(2, 7)

    reset_counters()
    let t1 = BatchConfig_inspect_text(cfg, "A\u{4E2D}\u{1F600}\0")
    let c_text = business_calls()
    if c_text != 1 { return -1 }
    let t0 = BatchConfig_inspect_text(cfg, "")
    if t0 != 0 { return -2 }

    var b1 = List<u8>.new()
    b1.push(0.to(u8))
    b1.push(255.to(u8))
    b1.push(122.to(u8))
    b1.push(0.to(u8))
    let r_b1 = BatchConfig_inspect_bytes(cfg, b1)
    var b0 = List<u8>.new()
    let r_b0 = BatchConfig_inspect_bytes(cfg, b0)
    if r_b0 != 0 { return -3 }

    var recs_a = List<BatchRecord>.new()
    recs_a.push(BatchRecord(1, 10))
    recs_a.push(BatchRecord(2, 20))
    recs_a.push(BatchRecord(3, 30))
    var recs_b = List<BatchRecord>.new()
    recs_b.push(BatchRecord(3, 30))
    recs_b.push(BatchRecord(2, 20))
    recs_b.push(BatchRecord(1, 10))
    var recs_empty = List<BatchRecord>.new()

    reset_counters()
    let s_a = BatchConfig_score_records(cfg, recs_a, 1)
    let c_batch = business_calls()
    if c_batch != 1 { return -4 }
    let s_b = BatchConfig_score_records(cfg, recs_b, 1)
    if s_a == s_b { return -5 }
    let s_w = BatchConfig_score_records(cfg, recs_a, 2)
    let s_0 = BatchConfig_score_records(cfg, recs_empty, 1)
    let m1 = eval_mode(1, 5)
    let m2 = eval_mode(2, 5)

    print(t1)
    print(t0)
    print(r_b1)
    print(r_b0)
    print(s_a)
    print(s_b)
    print(s_w)
    print(s_0)
    print(c_batch)
    print(m1)
    print(m2)
    return 1474
}
"""

# V-01 recovery probe: tiny valid call proving clean reopen after negative controls.
V01_RECOVERY_SRC = """use.rs m6_bulk
fn main() int {
    reset_counters()
    let v = eval_mode(2, 6)
    if business_calls() != 1 { return -1 }
    print(v)
    return v
}
"""

# V-02: Same-source Auto writable slice program shared verbatim across AV, Direct AC, and A2R.
# Proves:
# - `[3, 5, 8]` write-then-Err(-7) preserves `[3, 5, 8]`
# - Subsequent valid call commits `[4, 6, 9]` and returns `Ok(45)`
# - Zero-length slice and 256-element boundary slice succeed
V02_WRITABLE_SRC = """use.rs m6_bulk
type BatchConfig { scale i32; bias i32 }

fn main() int {
    let cfg = BatchConfig(2, 7)
    var xs = [3, 5, 8]

    let r_fail = BatchConfig_bump_slice(cfg, xs.mut, -7)
    is r_fail {
        Ok(_) -> { return -1 }
        Err(e) -> { if e != -7 { return -2 } }
    }
    if xs[0] != 3 || xs[1] != 5 || xs[2] != 8 { return -3 }

    let r_ok = BatchConfig_bump_slice(cfg, xs.mut, 0)
    var ok_val = 0
    is r_ok {
        Ok(v) -> { ok_val = v }
        Err(_) -> { return -4 }
    }
    if xs[0] != 4 || xs[1] != 6 || xs[2] != 9 { return -5 }

    var empty = List<int>.new()
    let r_empty = BatchConfig_bump_slice(cfg, empty.mut, 0)
    var empty_val = -1
    is r_empty {
        Ok(v) -> { empty_val = v }
        Err(_) -> { return -6 }
    }

    var boundary = List<int>.new()
    var i = 0
    for i < 256 {
        boundary.push(i)
        i = i + 1
    }
    let r_bnd = BatchConfig_bump_slice(cfg, boundary.mut, 0)
    var bnd_val = -1
    is r_bnd {
        Ok(v) -> { bnd_val = v }
        Err(_) -> { return -7 }
    }
    if boundary[0] != 1 || boundary[255] != 256 { return -8 }

    print(ok_val)
    print(xs[0])
    print(xs[1])
    print(xs[2])
    print(empty_val)
    print(bnd_val)
    return 1474
}
"""

# V-02 negative controls
V02_NEG_ENUM_SRC = """use.rs m6_bulk
fn main() int {
    reset_counters()
    return eval_mode(99, 5)
}
"""

# V-02 host List capacity ceiling negative control (65,536 elements max on AV/AC/A2R;
# the > 1 MiB FFI TypedSlice pre-dispatch guard is directly proven in
# `plan1474_pre_dispatch_enum_utf8_slice_bounds_and_rollback_in_av` and
# `a2r_l05_direct_slice_bounds_invalid_utf8_and_panic_flag_rollback`).
V02_NEG_LIST_CAP_SRC = """use.rs m6_bulk
type BatchConfig { scale i32; bias i32 }
fn main() int {
    let cfg = BatchConfig(2, 7)
    var big = List<int>.new()
    var i = 0
    for i < 65537 {
        big.push(1)
        i = i + 1
    }
    let r = BatchConfig_bump_slice(cfg, big.mut, 0)
    is r {
        Ok(v) -> { return v }
        Err(e) -> { return e }
    }
}
"""

# V-02 panic trigger: writes [4, 6, 9] then panics inside m6_bulk_provider.
V02_PANIC_SRC = """use.rs m6_bulk
type BatchConfig { scale i32; bias i32 }
fn main() int {
    let cfg = BatchConfig(2, 7)
    var xs = [3, 5, 8]
    let r = BatchConfig_bump_slice(cfg, xs.mut, -99)
    is r {
        Ok(v) -> { return v }
        Err(e) -> { return e }
    }
}
"""

# V-03: Real generated Rust caller (and AV) sync Option/Result/RAII handle accounting.
V03_RESOURCE_SRC = """use.rs m6_resource
extern type BatchSession

fn normal_exit() int {
    let s = BatchSession_open(10)
    return BatchSession_read_seed(s)
}

fn early_return(flag bool) int {
    let s = BatchSession_open(20)
    if flag {
        return BatchSession_read_seed(s) + 5
    }
    return 0
}

fn consume_transfer() int {
    let s = BatchSession_open(30)
    let v = BatchSession_read_seed(s)
    let c = BatchSession_consume_seed(s)
    return v + c
}

fn opt_case(seed int) int {
    let opt = BatchSession_try_open(seed)
    is opt {
        Some(s) -> {
            let v = BatchSession_read_seed(s)
            return v + 1
        }
        None -> { return 99 }
    }
}

fn prop_ok_or_err(seed int, fail int) Result<int, int> {
    let s = BatchSession_open_checked(seed).?
    let v = check_i32(fail).?
    return Ok(BatchSession_read_seed(s) + v)
}

fn owned_tag_case(seed int) int {
    let r = format_owned_tag(seed)
    is r {
        Ok(s) -> { return s.len() }
        Err(e) -> { return e }
    }
}

fn main() int {
    reset_counters()

    // Legitimate zero scalars must NOT be falsely rejected as null.
    let ok0 = check_i32(0)
    is ok0 {
        Ok(z) -> { if z != 0 { return -1 } }
        Err(_) -> { return -2 }
    }
    let err7 = check_i32(-7)
    is err7 {
        Ok(_) -> { return -3 }
        Err(e) -> { if e != -7 { return -4 } }
    }
    let some0 = opt_i32(0)
    is some0 {
        Some(z) -> { if z != 0 { return -5 } }
        None -> { return -6 }
    }
    let none_v = opt_i32(-1)
    is none_v {
        Some(_) -> { return -7 }
        None -> {}
    }

    // Normal exit: 1 created, 1 dropped, 0 live
    if normal_exit() != 10 { return -10 }
    if session_live() != 0 || session_drops() != 1 { return -11 }

    // Early return: +1 drop (=2), 0 live
    if early_return(true) != 25 { return -12 }
    if session_live() != 0 || session_drops() != 2 { return -13 }

    // Consume transfer: +1 drop inside consume (=3), Rust Drop disarmed
    if consume_transfer() != 180 { return -14 }
    if session_live() != 0 || session_drops() != 3 { return -15 }

    // Option::Some -> +1 drop (=4); Option::None -> 0 drops (=4)
    if opt_case(7) != 8 { return -16 }
    if session_live() != 0 || session_drops() != 4 { return -17 }
    if opt_case(-1) != 99 { return -18 }
    if session_live() != 0 || session_drops() != 4 { return -19 }

    // Error propagation (.?):
    // - seed < 0 fails before handle creation -> 0 drops (=4)
    let p_uncreated = prop_ok_or_err(-1, 0)
    is p_uncreated {
        Ok(_) -> { return -20 }
        Err(e) -> { if e != -7 { return -21 } }
    }
    if session_live() != 0 || session_drops() != 4 { return -22 }

    // - seed >= 0 creates handle, check_i32(-7).? propagates -> handle dropped ONCE (=5)
    let p_prop = prop_ok_or_err(40, -7)
    is p_prop {
        Ok(_) -> { return -23 }
        Err(e) -> { if e != -7 { return -24 } }
    }
    if session_live() != 0 || session_drops() != 5 { return -25 }

    // - seed >= 0, fail == 0 -> Ok(40), handle dropped ONCE (=6)
    let p_ok = prop_ok_or_err(40, 0)
    is p_ok {
        Ok(v) -> { if v != 40 { return -26 } }
        Err(_) -> { return -27 }
    }
    if session_live() != 0 || session_drops() != 6 { return -28 }

    // Owned String buffer return: Ok(tag:1474) len=8, Err(-7)
    if owned_tag_case(1474) != 8 { return -29 }
    if owned_tag_case(-1) != -7 { return -30 }

    print(session_created())
    print(session_drops())
    print(session_live())
    return 1474
}
"""

V03_NEG_WRONG_HANDLE_SRC = """use.rs m6_resource
extern type BatchSession
extern type AuxTag
fn main() int {
    let t = AuxTag_create(5)
    return BatchSession_read_seed(t)
}
"""

V03_NEG_USE_AFTER_CONSUME_SRC = """use.rs m6_resource
extern type BatchSession
fn main() int {
    let s = BatchSession_open(10)
    let a = BatchSession_consume_seed(s)
    let b = BatchSession_read_seed(s)
    return a + b
}
"""


def require_spark_host():
    if platform.system() != 'Linux' or platform.machine() not in ('aarch64', 'arm64'):
        raise RuntimeError(f'expected Linux aarch64 host, got {platform.system()}/{platform.machine()}')


def verify_fixture_and_approval(fixture_root: Path):
    manifest_path = fixture_root / 'manifest.json'
    approval_path = fixture_root / 'approval.json'
    if not manifest_path.is_file() or not approval_path.is_file():
        raise ValueError(f'missing manifest.json or approval.json under {fixture_root}')
    manifest = json.loads(manifest_path.read_text(encoding='utf8'))
    approval = json.loads(approval_path.read_text(encoding='utf8'))
    if manifest.get('schema') != MANIFEST_SCHEMA:
        raise ValueError(f'unexpected manifest schema: {manifest.get("schema")}')
    if approval.get('schema') != APPROVAL_SCHEMA:
        raise ValueError(f'unexpected approval schema: {approval.get("schema")}')
    if manifest.get('target') != TARGET or manifest.get('abi') != EXPECTED_ABI:
        raise ValueError(f'unexpected target/abi in manifest: {manifest.get("target")}/{manifest.get("abi")}')
    if approval.get('target') != TARGET or approval.get('abi') != EXPECTED_ABI:
        raise ValueError(f'unexpected target/abi in approval: {approval.get("target")}/{approval.get("abi")}')
    files = manifest.get('files')
    if not isinstance(files, dict) or not files:
        raise ValueError('manifest lacks files digest map')
    for rel, expected_sha in files.items():
        path = fixture_root / rel
        if not path.is_file():
            raise ValueError(f'missing prepared artifact: {rel}')
        actual = sha256(path)
        if actual != expected_sha:
            raise ValueError(f'changed prepared artifact: {rel} ({actual} != {expected_sha})')
    pm = manifest['provider']
    ap = approval['provider']
    for key in ('descriptor_sha256', 'dll_sha256', 'static_archive_sha256',
                'static_archive_blake3', 'a2r_static_archive_sha256', 'decls_blake3'):
        if pm[key] != ap[key]:
            raise ValueError(f'approval mismatch for provider.{key}')
    # Verify gen1 == gen2 byte-for-byte
    for name in ('shim.rs', 'manifest.json', 'manual.json', 'report.json'):
        b1 = (fixture_root / 'generated' / 'gen1' / name).read_bytes()
        b2 = (fixture_root / 'generated' / 'gen2' / name).read_bytes()
        if b1 != b2:
            raise ValueError(f'non-deterministic regeneration for {name}')
    return manifest, approval


def run_av(source: str, foreign: dict, caps: list, cell: Path, tag: str):
    store = cell / f'store-{tag}'
    store.mkdir(parents=True, exist_ok=True)
    nonce = hashlib.sha256(f'{os.getpid()}|{tag}|av'.encode()).hexdigest()
    req = {
        'recipe': 'ac-av/language-source-run-v1',
        'nonce': nonce,
        'source_b64': base64.b64encode(source.encode('utf8')).decode('ascii'),
        'source_path': 'main.at',
        'entry': 'd_main',
        'steps': [{'op': 'run'}],
        'caps': caps,
        'store_root': str(store),
        'foreign': foreign,
    }
    req['request_hash'] = hashlib.sha256(
        json.dumps(req, sort_keys=True, separators=(',', ':')).encode('utf8')
    ).hexdigest()
    code, stdout, stderr, secs = invoke(
        [BIN / 'av-worker', 'case-serve'],
        cell,
        os.environ,
        30,
        input_bytes=(json.dumps(req) + '\n').encode('utf8'),
    )
    if code != 0:
        return dict(ok=False, stage='worker', exit=code, detail=stderr.decode(errors='replace'), seconds=secs)
    resp = json.loads(stdout)
    if resp.get('nonce') != nonce or resp.get('request_hash') != req['request_hash']:
        raise ValueError('av-worker envelope mismatch')
    step = resp['ok']['steps'][0]
    console = step.get('console') or {}
    out_lines = base64.b64decode(console.get('stdout_b64', '')).decode('utf8', 'replace').splitlines()
    err_text = base64.b64decode(console.get('stderr_b64', '')).decode('utf8', 'replace')
    outcome = step.get('outcome')
    if outcome in ('success', 'exit'):
        return dict(ok=True, outcome=outcome, value=step.get('value'), stdout=out_lines,
                    stderr=err_text, seconds=secs)
    return dict(ok=False, stage=outcome, diag=step.get('diag'), stdout=out_lines,
                stderr=err_text, seconds=secs)


def parse_ac_wide_exit(stderr_text: str, nonce: int):
    prefix = f'MN-LANG-EXIT {nonce:016x} '
    for line in stderr_text.splitlines():
        if line.startswith(prefix):
            raw = int(line[len(prefix):].strip(), 16)
            return raw - 0x100000000 if raw >= 0x80000000 else raw
    return None


def run_ac(source: str, foreign: dict, caps: list, cell: Path, tag: str, *, out_elf: Path = None):
    src_path = cell / f'{tag}.at'
    src_path.write_text(source, encoding='utf8')
    link_dir = cell / f'link-{tag}'
    link_dir.mkdir(parents=True, exist_ok=True)
    elf = out_elf if out_elf is not None else (cell / f'{tag}.elf')
    nonce = int.from_bytes(hashlib.sha256(f'{tag}|ac'.encode()).digest()[:8], 'little') | (1 << 63)
    req = {
        'recipe': 'ac/mir-native-language-v1',
        'source_path': str(src_path),
        'virtual_path': 'main.at',
        'entry': 'd_main',
        'caps': caps,
        'foreign': foreign,
        'workdir': str(link_dir),
        'out_elf': str(elf),
        'lang_nonce': nonce,
        'text_lib_linux': str(LIB / 'libac_text_runtime.a'),
        'collections_lib_linux': str(LIB / 'libace_collections_runtime.a'),
        'sched_lib_linux': str(LIB / 'libac_sched_runtime.a'),
    }
    started = monotonic()
    rc, out, err = command([EXAMPLES / 'ace-linux-ac-lang', '--aarch64'], cell, req, allow_error=True)
    if rc != 0 or not out:
        return dict(ok=False, stage='build', detail=err.decode(errors='replace'), seconds=monotonic() - started)
    res = json.loads(out)
    if res.get('status') != 'ready':
        return dict(ok=False, stage=res.get('status'), code=res.get('code'),
                    detail=res.get('message'), seconds=monotonic() - started)
    if res.get('target') != TARGET or res.get('abi') != 'aapcs64/priv-i32-bool-v1':
        raise ValueError(f'unexpected AC target/abi: {res}')
    elf_sha = check_elf(elf, static=True)
    run_rc, run_out, run_err, run_secs = invoke([elf], cell, os.environ, 15)
    err_text = run_err.decode('utf8', 'replace')
    wide = parse_ac_wide_exit(err_text, nonce)
    out_lines = run_out.decode('utf8', 'replace').splitlines()
    # Direct AC reports return values > 255 via MN-LANG-EXIT on stderr; values
    # in 0..=255 travel directly in the process exit code (70 without MN-LANG-EXIT
    # or a fatal signal is a runtime trap from ace_foreign_fail / mn_coll_abort).
    if run_rc < 0 or (wide is None and run_rc == 70):
        return dict(
            ok=False,
            stage='exec',
            exit=run_rc,
            value=wide,
            stdout=out_lines,
            stderr=err_text,
            elf=str(elf),
            elf_sha256=elf_sha,
            seconds=monotonic() - started,
            run_seconds=run_secs,
        )
    val = wide if wide is not None else run_rc
    return dict(
        ok=True,
        exit=run_rc,
        value=val,
        stdout=out_lines,
        stderr=err_text,
        elf=str(elf),
        elf_sha256=elf_sha,
        seconds=monotonic() - started,
        run_seconds=run_secs,
    )


def run_a2r(source: str, foreign: dict, caps: list, cell: Path, tag: str, *, link_dir: Path, static_lib_name: str):
    src_path = cell / f'{tag}.at'
    src_path.write_text(source, encoding='utf8')
    emit_dir = cell / f'emit-{tag}'
    req = {
        'op': 'daily-emit',
        'profile': 'language',
        'source_path': str(src_path),
        'entry': 'main',
        'caps': list(dict.fromkeys(['ac.source.language.av/v1', *caps])),
        'out_dir': str(emit_dir),
        'foreign': foreign,
    }
    started = monotonic()
    rc, out, err = command([BIN / 'a2x-worker'], cell, req, allow_error=True)
    if rc != 0:
        detail = out.decode('utf8', 'replace') or err.decode('utf8', 'replace')
        return dict(ok=False, stage='emit', exit=rc, detail=detail, seconds=monotonic() - started)
    exe = cell / f'{tag}-a2r.elf'
    extra = ['-L', f'native={link_dir}', '-l', f'static={static_lib_name}']
    lrc, _, lerr = command(
        ['rustc', '--edition', '2021', '--target', TARGET, '-o', exe, emit_dir / 'main.rs', *extra],
        cell,
        allow_error=True,
    )
    if lrc != 0:
        return dict(ok=False, stage='link', exit=lrc,
                    detail=lerr.decode('utf8', 'replace'), seconds=monotonic() - started)
    exe_sha = check_elf(exe, static=False)
    run_rc, run_out, run_err, run_secs = invoke([exe], cell, os.environ, 15)
    lines = run_out.decode('utf8', 'replace').splitlines()
    if not lines or not lines[-1].startswith('value:'):
        return dict(ok=False, stage='exec', exit=run_rc, stdout=lines,
                    stderr=run_err.decode('utf8', 'replace'), emit_dir=str(emit_dir),
                    seconds=monotonic() - started)
    val = int(lines[-1][6:].strip())
    return dict(
        ok=True,
        exit=run_rc,
        value=val,
        stdout=lines[:-1],
        stderr=run_err.decode('utf8', 'replace'),
        elf=str(exe),
        elf_sha256=exe_sha,
        emit_dir=str(emit_dir),
        seconds=monotonic() - started,
        run_seconds=run_secs,
    )


def assert_exec_match(label: str, obs: dict, expected_value: int, expected_stdout: list):
    if not obs.get('ok'):
        raise AssertionError(f'{label} failed: {obs}')
    if obs.get('value') != expected_value:
        raise AssertionError(f'{label} value {obs.get("value")} != {expected_value}: {obs}')
    if obs.get('stdout') != expected_stdout:
        raise AssertionError(f'{label} stdout {obs.get("stdout")} != {expected_stdout}: {obs}')


def assert_no_infra_error(label: str, obs: dict):
    detail = str(obs.get('detail') or '')
    stderr = str(obs.get('stderr') or '')
    code = str(obs.get('code') or '')
    diag_msg = str((obs.get('diag') or {}).get('message') or '')
    for haystack in (detail, stderr, code, diag_msg):
        if 'PREPARATION_REQUIRED' in haystack or 'mn.infra' in haystack:
            raise AssertionError(f'{label} failed with unexpected infra/prep error: {obs}')


def assert_rejected_guard(gname: str, bname: str, obs: dict):
    if obs.get('ok'):
        raise AssertionError(f'V-01 guard {gname} on {bname} unexpectedly succeeded: {obs}')
    if obs.get('stdout'):
        raise AssertionError(f'V-01 guard {gname} on {bname} produced output before rejection: {obs}')
    assert_no_infra_error(f'V-01 guard {gname} ({bname})', obs)
    if gname == 'swapped_library':
        if bname == 'av':
            if obs.get('stage') != 'diag' or (obs.get('diag') or {}).get('code') != 'foreign.artifact':
                raise AssertionError(f'expected AV foreign.artifact diag, got: {obs}')
        elif bname == 'ac':
            if (obs.get('stage') != 'error' or obs.get('code') != 'mn.foreign.prepared'
                    or 'foreign.artifact' not in str(obs.get('detail', ''))):
                raise AssertionError(f'expected AC mn.foreign.prepared/foreign.artifact, got: {obs}')
        elif bname == 'a2r':
            if obs.get('stage') != 'emit' or 'a2x.foreign-artifact' not in str(obs.get('detail', '')):
                raise AssertionError(f'expected A2R emit/a2x.foreign-artifact, got: {obs}')
    elif gname == 'stale_declaration':
        if bname == 'av':
            if obs.get('stage') != 'diag' or (obs.get('diag') or {}).get('code') != 'foreign.prepared':
                raise AssertionError(f'expected AV foreign.prepared diag, got: {obs}')
        elif bname == 'ac':
            if (obs.get('stage') != 'error' or obs.get('code') != 'mn.foreign.prepared'
                    or 'foreign.prepared' not in str(obs.get('detail', ''))):
                raise AssertionError(f'expected AC mn.foreign.prepared/foreign.prepared, got: {obs}')
        elif bname == 'a2r':
            if obs.get('stage') != 'emit' or 'a2x.foreign-prepared' not in str(obs.get('detail', '')):
                raise AssertionError(f'expected A2R emit/a2x.foreign-prepared, got: {obs}')
    elif gname == 'missing_capability':
        if bname == 'av':
            if obs.get('stage') != 'diag' or (obs.get('diag') or {}).get('code') != 'source.foreign-capability':
                raise AssertionError(f'expected AV source.foreign-capability diag, got: {obs}')
        elif bname == 'ac':
            if (obs.get('stage') != 'diagnosed' or obs.get('code') != 'mn.unsupported.frontend'
                    or 'source.foreign-capability' not in str(obs.get('detail', ''))):
                raise AssertionError(f'expected AC diagnosed/source.foreign-capability, got: {obs}')
        elif bname == 'a2r':
            if obs.get('stage') != 'emit' or 'source.foreign-capability' not in str(obs.get('detail', '')):
                raise AssertionError(f'expected A2R emit/source.foreign-capability, got: {obs}')
    else:
        raise AssertionError(f'unknown guard name {gname}')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--root', required=True, help='Prepared m6_bulk fixture root')
    parser.add_argument('--out', required=True, help='Fresh output directory for run evidence')
    args = parser.parse_args()

    require_spark_host()
    fixture_root = Path(args.root).resolve()
    run_dir = Path(args.out).resolve()
    if run_dir.exists():
        shutil.rmtree(run_dir)
    run_dir.mkdir(parents=True, exist_ok=True)

    manifest, approval = verify_fixture_and_approval(fixture_root)

    # Auto-resolve ld.lld from rustc sysroot matching PLAN-1473 so a clean shell
    # works without requiring manual ACE_LINUX_ELF_LINKER export.
    if not os.environ.get('ACE_LINUX_ELF_LINKER'):
        sysroot = subprocess.check_output(['rustc', '--print', 'sysroot']).decode('utf8').strip()
        lld = Path(sysroot) / 'lib/rustlib' / TARGET / 'bin/gcc-ld/ld.lld'
        if not lld.is_file():
            raise ValueError(f'PREPARATION_REQUIRED: missing linker at {lld}')
        os.environ['ACE_LINUX_ELF_LINKER'] = str(lld)
    linker_path = Path(os.environ['ACE_LINUX_ELF_LINKER'])
    if not linker_path.is_file():
        raise ValueError(f'PREPARATION_REQUIRED: missing linker at {linker_path}')

    valid_foreign = {
        'kind': 'rust',
        'provider': 'm6_bulk',
        'artifact_root': str((fixture_root / manifest['provider']['descriptor']).parent),
    }
    resource_foreign = {
        'kind': 'rust',
        'provider': 'm6_resource',
        'artifact_root': str((fixture_root / manifest['resource_provider']['descriptor']).parent),
    }
    abort_foreign = {
        'kind': 'rust',
        'provider': 'm6_bulk',
        'artifact_root': str((fixture_root / manifest['provider']['abort_descriptor']).parent),
    }
    swapped_foreign = {
        'kind': 'rust',
        'provider': 'm6_bulk',
        'artifact_root': str((fixture_root / manifest['negative']['swapped_descriptor']).parent),
    }
    stale_foreign = {
        'kind': 'rust',
        'provider': 'm6_bulk',
        'artifact_root': str((fixture_root / manifest['negative']['stale_descriptor']).parent),
    }
    a2r_link_dir = fixture_root / 'providers' / 'm6_bulk' / 'out'
    a2r_lib_name = 'm6_bulk_a2r'
    res_link_dir = fixture_root / 'providers' / 'm6_resource' / 'out'
    res_lib_name = 'm6_resource'

    # 1. Direct Rust control
    env_clean = dict(os.environ)
    env_clean.pop('LD_LIBRARY_PATH', None)
    rc_ctl, out_ctl, err_ctl, secs_ctl = invoke(
        [fixture_root / manifest['controls']['direct_rust']], run_dir, env_clean, 15
    )
    if rc_ctl != 0:
        raise AssertionError(f'direct_rust failed: rc={rc_ctl} err={err_ctl!r}')
    direct = json.loads(out_ctl.decode('utf8'))

    # 2. V-01 / AC-01: Pre-dispatch identity/capability rejections + clean recovery + three-way bulk parity
    v01_dir = run_dir / 'v01'
    v01_dir.mkdir(parents=True, exist_ok=True)

    guards = {}
    for gname, fspec, gcaps in [
        ('swapped_library', swapped_foreign, CAPS),
        ('stale_declaration', stale_foreign, CAPS),
        ('missing_capability', valid_foreign, ['console.stdout']),
    ]:
        av_g = run_av(V01_RECOVERY_SRC, fspec, gcaps, v01_dir, f'guard-{gname}-av')
        ac_g = run_ac(V01_RECOVERY_SRC, fspec, gcaps, v01_dir, f'guard-{gname}-ac')
        a2r_g = run_a2r(V01_RECOVERY_SRC, fspec, gcaps, v01_dir, f'guard-{gname}-a2r',
                        link_dir=a2r_link_dir, static_lib_name=a2r_lib_name)
        for bname, obs in (('av', av_g), ('ac', ac_g), ('a2r', a2r_g)):
            assert_rejected_guard(gname, bname, obs)
        guards[gname] = dict(av=av_g, ac=ac_g, a2r=a2r_g, provider_calls_dispatched=0)

    # Clean recovery reopen on all 3 backends
    rec_av = run_av(V01_RECOVERY_SRC, valid_foreign, CAPS, v01_dir, 'recovery-av')
    rec_ac = run_ac(V01_RECOVERY_SRC, valid_foreign, CAPS, v01_dir, 'recovery-ac')
    rec_a2r = run_a2r(V01_RECOVERY_SRC, valid_foreign, CAPS, v01_dir, 'recovery-a2r',
                      link_dir=a2r_link_dir, static_lib_name=a2r_lib_name)
    for bname, obs in (('av', rec_av), ('ac', rec_ac), ('a2r', rec_a2r)):
        assert_exec_match(f'V-01 recovery {bname}', obs, 18, ['18'])

    # Three-way bulk parity vs Direct Rust
    expected_v01_stdout = [
        str(direct['text_nonempty']),
        str(direct['text_empty']),
        str(direct['bytes_nonempty']),
        str(direct['bytes_empty']),
        str(direct['recs_sum_a']),
        str(direct['recs_sum_b']),
        str(direct['recs_weighted_a']),
        str(direct['recs_empty']),
        str(direct['recs_single_batch_calls']),
        str(direct['mode_sum']),
        str(direct['mode_weighted']),
    ]
    bulk_av = run_av(V01_BULK_SRC, valid_foreign, CAPS, v01_dir, 'bulk-av')
    bulk_ac = run_ac(V01_BULK_SRC, valid_foreign, CAPS, v01_dir, 'bulk-ac')
    bulk_a2r = run_a2r(V01_BULK_SRC, valid_foreign, CAPS, v01_dir, 'bulk-a2r',
                       link_dir=a2r_link_dir, static_lib_name=a2r_lib_name)
    for bname, obs in (('av', bulk_av), ('ac', bulk_ac), ('a2r', bulk_a2r)):
        assert_exec_match(f'V-01 bulk {bname}', obs, 1474, expected_v01_stdout)

    # 3. V-02 / AC-02: Writable slice rollback/commit, negative controls, unwind vs abort panic isolation
    v02_dir = run_dir / 'v02'
    v02_dir.mkdir(parents=True, exist_ok=True)
    # 256 elements [0..256] incremented to [1..257], sum = 256*257/2 = 32896, *2 + 7 = 65799
    expected_v02_stdout = [
        str(direct['bump_ok']),
        '4', '6', '9',
        str(direct['bump_empty']),
        str(32896 * 2 + 7),
    ]
    wr_av = run_av(V02_WRITABLE_SRC, valid_foreign, CAPS, v02_dir, 'writable-av')
    wr_ac = run_ac(V02_WRITABLE_SRC, valid_foreign, CAPS, v02_dir, 'writable-ac')
    wr_a2r = run_a2r(V02_WRITABLE_SRC, valid_foreign, CAPS, v02_dir, 'writable-a2r',
                     link_dir=a2r_link_dir, static_lib_name=a2r_lib_name)
    for bname, obs in (('av', wr_av), ('ac', wr_ac), ('a2r', wr_a2r)):
        assert_exec_match(f'V-02 writable {bname}', obs, 1474, expected_v02_stdout)

    # Unknown enum discriminant rejected pre-dispatch on all 3 backends
    enum_av = run_av(V02_NEG_ENUM_SRC, valid_foreign, CAPS, v02_dir, 'neg-enum-av')
    enum_ac = run_ac(V02_NEG_ENUM_SRC, valid_foreign, CAPS, v02_dir, 'neg-enum-ac')
    enum_a2r = run_a2r(V02_NEG_ENUM_SRC, valid_foreign, CAPS, v02_dir, 'neg-enum-a2r',
                       link_dir=a2r_link_dir, static_lib_name=a2r_lib_name)
    for bname, obs in (('av', enum_av), ('ac', enum_ac), ('a2r', enum_a2r)):
        if obs.get('ok'):
            raise AssertionError(f'V-02 unknown enum on {bname} unexpectedly succeeded: {obs}')
        assert_no_infra_error(f'V-02 unknown enum ({bname})', obs)
    if (enum_av.get('stage') != 'infra'
            or 'foreign.enum' not in str((enum_av.get('diag') or {}).get('message', ''))):
        raise AssertionError(f'expected AV foreign.enum reject, got: {enum_av}')
    if enum_ac.get('stage') != 'exec' or enum_ac.get('exit') != 70 or enum_ac.get('stdout'):
        raise AssertionError(f'expected AC exec exit=70 foreign.enum trap, got: {enum_ac}')
    if enum_a2r.get('stage') != 'exec' or 'trap:Foreign' not in (enum_a2r.get('stdout') or []):
        raise AssertionError(f'expected A2R exec trap:Foreign on unknown enum, got: {enum_a2r}')

    # Host List capacity ceiling (65,536 elements) rejected across AV, AC, A2R
    # (the > 1 MiB FFI TypedSlice pre-dispatch guard is directly verified in AV and A2R Rust tests).
    list_cap_av = run_av(V02_NEG_LIST_CAP_SRC, valid_foreign, CAPS, v02_dir, 'neg-list-cap-av')
    list_cap_ac = run_ac(V02_NEG_LIST_CAP_SRC, valid_foreign, CAPS, v02_dir, 'neg-list-cap-ac')
    list_cap_a2r = run_a2r(V02_NEG_LIST_CAP_SRC, valid_foreign, CAPS, v02_dir, 'neg-list-cap-a2r',
                           link_dir=a2r_link_dir, static_lib_name=a2r_lib_name)
    for bname, obs in (('av', list_cap_av), ('ac', list_cap_ac), ('a2r', list_cap_a2r)):
        if obs.get('ok'):
            raise AssertionError(f'V-02 list capacity ceiling on {bname} unexpectedly succeeded: {obs}')
        assert_no_infra_error(f'V-02 list capacity ceiling ({bname})', obs)
    if (list_cap_av.get('stage') != 'resource'
            or (list_cap_av.get('diag') or {}).get('code') != 'av.resource.list-elems'):
        raise AssertionError(f'expected AV resource/av.resource.list-elems, got: {list_cap_av}')
    if list_cap_ac.get('stage') != 'exec' or list_cap_ac.get('exit') != 70 or list_cap_ac.get('stdout'):
        raise AssertionError(f'expected AC exec exit=70 LIST_CAP trap, got: {list_cap_ac}')
    if list_cap_a2r.get('stage') != 'exec' or 'trap:ListIndex' not in (list_cap_a2r.get('stdout') or []):
        raise AssertionError(f'expected A2R exec trap:ListIndex on list capacity ceiling, got: {list_cap_a2r}')

    # Catchable unwind panic (AV + A2R using panic=unwind shims): caught inside shim, no unwind across ABI
    panic_unwind_av = run_av(V02_PANIC_SRC, valid_foreign, CAPS, v02_dir, 'panic-unwind-av')
    assert_no_infra_error('V-02 unwind panic (av)', panic_unwind_av)
    if (panic_unwind_av.get('ok') or panic_unwind_av.get('stage') != 'infra'
            or 'foreign.panic' not in str((panic_unwind_av.get('diag') or {}).get('message', ''))
            or 'in-unit catch' not in str((panic_unwind_av.get('diag') or {}).get('message', ''))):
        raise AssertionError(f'V-02 unwind panic on AV should return in-unit catch foreign.panic, got: {panic_unwind_av}')
    panic_unwind_a2r = run_a2r(V02_PANIC_SRC, valid_foreign, CAPS, v02_dir, 'panic-unwind-a2r',
                               link_dir=a2r_link_dir, static_lib_name=a2r_lib_name)
    assert_no_infra_error('V-02 unwind panic (a2r)', panic_unwind_a2r)
    if (panic_unwind_a2r.get('ok') or panic_unwind_a2r.get('stage') != 'exec'
            or not any('trap:Foreign' in l for l in panic_unwind_a2r.get('stdout', []))):
        raise AssertionError(f'V-02 unwind panic on A2R should trap cleanly via panic flag, got: {panic_unwind_a2r}')

    # panic=abort isolated child process proof (NEVER claimed caught in-process!) + clean reopen
    panic_abort_av = run_av(V02_PANIC_SRC, abort_foreign, CAPS, v02_dir, 'panic-abort-av')
    if panic_abort_av.get('ok') or panic_abort_av.get('stage') != 'worker' or panic_abort_av.get('exit', 0) == 0:
        raise AssertionError(
            f'V-02 panic=abort must terminate isolated child process non-zero, got: {panic_abort_av}'
        )
    reopen_after_abort = run_av(V01_RECOVERY_SRC, valid_foreign, CAPS, v02_dir, 'reopen-after-abort-av')
    assert_exec_match('V-02 clean reopen after panic=abort', reopen_after_abort, 18, ['18'])

    # 4. V-03 / AC-03: Real generated Rust caller (A2R) + AV sync Option/Result/RAII handle accounting
    v03_dir = run_dir / 'v03'
    v03_dir.mkdir(parents=True, exist_ok=True)
    res_av = run_av(V03_RESOURCE_SRC, resource_foreign, CAPS, v03_dir, 'resource-av')
    res_a2r = run_a2r(V03_RESOURCE_SRC, resource_foreign, CAPS, v03_dir, 'resource-a2r',
                      link_dir=res_link_dir, static_lib_name=res_lib_name)
    assert_exec_match('V-03 resource AV', res_av, 1474, ['6', '6', '0'])
    assert_exec_match('V-03 resource A2R', res_a2r, 1474, ['6', '6', '0'])

    # Audit generated A2R Rust source: nominal handle wrapper has private raw, no Clone/Copy
    emit_dir = Path(res_a2r['emit_dir'])
    gen_rt = (emit_dir / 'a2x_runtime.rs').read_text(encoding='utf8')
    if 'pub struct A2xHandle_BatchSession' not in gen_rt:
        raise AssertionError('A2R generated runtime missing nominal A2xHandle_BatchSession')
    if '#[derive(Clone' in gen_rt.split('pub mod a2x_handle_BatchSession')[1].split('pub use a2x_handle_BatchSession')[0]:
        raise AssertionError('A2xHandle_BatchSession must NOT derive Clone')

    # V-03 compile-time negative controls: wrong handle type & use-after-consume
    neg_wrong_a2r = run_a2r(V03_NEG_WRONG_HANDLE_SRC, resource_foreign, CAPS, v03_dir, 'neg-wrong-a2r',
                            link_dir=res_link_dir, static_lib_name=res_lib_name)
    neg_uac_a2r = run_a2r(V03_NEG_USE_AFTER_CONSUME_SRC, resource_foreign, CAPS, v03_dir, 'neg-uac-a2r',
                          link_dir=res_link_dir, static_lib_name=res_lib_name)
    assert_no_infra_error('V-03 wrong handle type (a2r)', neg_wrong_a2r)
    assert_no_infra_error('V-03 use-after-consume (a2r)', neg_uac_a2r)
    if (neg_wrong_a2r.get('ok') or neg_wrong_a2r.get('stage') != 'emit'
            or 'source.type-mismatch' not in str(neg_wrong_a2r.get('detail', ''))):
        raise AssertionError(f'V-03 wrong handle type must fail emit with source.type-mismatch: {neg_wrong_a2r}')
    if (neg_uac_a2r.get('ok') or neg_uac_a2r.get('stage') != 'emit'
            or 'source.handle-use-after-move' not in str(neg_uac_a2r.get('detail', ''))):
        raise AssertionError(f'V-03 use-after-consume must fail emit with source.handle-use-after-move: {neg_uac_a2r}')

    summary = {
        'schema': 'm6.bulk-bindings-run/1',
        'target': TARGET,
        'abi': EXPECTED_ABI,
        'cargo_lock_sha256': manifest['cargo_lock_sha256'],
        'determinism': manifest['determinism'],
        'direct_rust': direct,
        'v01': {
            'guards_zero_dispatch': guards,
            'recovery': dict(av=rec_av, ac=rec_ac, a2r=rec_a2r),
            'parity': dict(av=bulk_av, ac=bulk_ac, a2r=bulk_a2r),
            'single_batch_business_calls': direct['recs_single_batch_calls'],
            'copy_accounting': {
                'utf8_sample_bytes': 9,
                'raw_bytes_sample_bytes': 4,
                'batch_records_3_bytes': 24,
                'batch_config_recptr_bytes': 8,
                'writable_slice_3_i32_bytes': 12,
                'av_strategy': 'aligned_shadow_copy_for_recptr_and_typed_slice_borrowed_view_for_text_bytes',
                'ac_strategy': 'ace_foreign_raw_alloc_staging_copy_committed_only_on_status_zero',
                'a2r_strategy': 'zero_copy_borrow_for_const_text_bytes_slices_private_vec_staging_for_mut_slices',
            },
        },
        'v02': {
            'writable_slice_parity': dict(av=wr_av, ac=wr_ac, a2r=wr_a2r),
            'unknown_enum_reject': dict(av=enum_av, ac=enum_ac, a2r=enum_a2r),
            'list_capacity_reject': dict(av=list_cap_av, ac=list_cap_ac, a2r=list_cap_a2r),
            'panic_unwind_caught_in_shim': dict(av=panic_unwind_av, a2r=panic_unwind_a2r),
            'panic_abort_isolated_process': {
                'caught_in_process': False,
                'isolated_child_exit': panic_abort_av['exit'],
                'worker_stage': panic_abort_av['stage'],
                'clean_reopen_after_abort': reopen_after_abort,
            },
        },
        'v03': {
            'resource_lifecycle': dict(av=res_av, a2r=res_a2r),
            'session_created': 6,
            'session_drops': 6,
            'session_live': 0,
            'neg_wrong_handle_type': neg_wrong_a2r,
            'neg_use_after_consume': neg_uac_a2r,
        },
    }
    write(run_dir / 'summary.json', summary)
    print(json.dumps({
        'status': 'PASS',
        'target': TARGET,
        'v01_single_batch_calls': direct['recs_single_batch_calls'],
        'v02_writable_ok_elems': [4, 6, 9],
        'v02_panic_abort_exit': panic_abort_av['exit'],
        'v03_sessions': {'created': 6, 'drops': 6, 'live': 0},
        'summary': str(run_dir / 'summary.json'),
    }, indent=2))


if __name__ == '__main__':
    main()
