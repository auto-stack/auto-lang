#!/usr/bin/env python3
"""PLAN-1473 (M6 B2): Spark Linux ARM64 AAPCS64 three-way ABI parity driver.

Runs V-01 (mixed scalars + C/Rust/direct-Rust controls + raw bits + decl limit),
V-02 (all six PLAN-1403 by-value aggregate prototypes across AV, Direct AC, A2R
plus mutated-input re-run and caller-private copy checks), and V-03 (negative
controls: single field-layout change, same-name EM_X86_64 archive preserving
prior ELF, reduced capability, wrong arguments, stale/over-limit declaration,
and clean recovery).

Usage:
    python3 -B scripts/m6_abi_parity.py --root "$P/abi" --out "$P/run"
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

MANIFEST_SCHEMA = 'm6.abi-parity-fixture/1'
APPROVAL_SCHEMA = 'm6.foreign-approval/1'
EXPECTED_ABI = 'aapcs64'
CAPS = ['foreign.scalar', 'foreign.resource', 'console.stdout']

# Checked Auto sources shared verbatim across AV, Direct AC, and A2R.
SCALAR_BASE_SRC = """use.rs scalar_r
fn main() int {
    let m0 = mix(1.to(i64), 2.5.to(f32), 3.to(u32), 4.25.to(f64), 5.5.to(f32), 6.to(u64), 7.25.to(f64))
    let m1 = mix(1.to(i64), 2.5.to(f32), 3.to(u32), 4.25.to(f64), 6.5.to(f32), 6.to(u64), 7.25.to(f64))
    let m2 = mix(1.to(i64), 2.5.to(f32), 3.to(u32), 4.25.to(f64), 5.5.to(f32), 6.to(u64), 8.25.to(f64))
    if m0 != 146.25.to(f64) { return -1 }
    if m1 != 151.25.to(f64) { return -2 }
    if m2 != 153.25.to(f64) { return -3 }
    let c0 = count()
    if c0 != 3.to(u64) { return -4 }
    let n9 = ninth(1.0.to(f32), 2.0.to(f32), 3.0.to(f32), 4.0.to(f32), 5.0.to(f32), 6.0.to(f32), 7.0.to(f32), 8.0.to(f32), 9.0.to(f32))
    if n9 != 285.0.to(f32) { return -5 }
    let sp = spill(1.to(u64), 2.to(u64), 3.to(u64), 4.to(u64), 5.to(u64), 6.to(u64), 7.to(u64), 15.0.to(f64), 8.to(u64), 9.to(u64), 16.0.to(f32), 10.to(u64), 11.to(u64), 12.to(u64), 13.to(u64), 14.to(u64))
    if sp != 1496.to(u64) { return -6 }
    let fp = fps(1.0.to(f64), 2.0.to(f64), 3.0.to(f64), 4.0.to(f64), 5.0.to(f64), 6.0.to(f64), 7.0.to(f64), 8.0.to(f64), 9.0.to(f32), 11.to(u64), 10.0.to(f64))
    if fp != 506.0.to(f64) { return -7 }
    let p16 = 65536.to(u64)
    let p32 = p16 * p16
    let p31 = 32768.to(u64) * p16
    let want_neg0f = p31
    let want_neg0d = p31 * p32
    let neg0f = single(((-1.0) * 0.0).to(f32))
    let neg0d = dbl(((-1.0) * 0.0).to(f64))
    let b_neg0f = lane(0.to(i64), neg0f, 0.to(u32), neg0d, neg0f, 0.to(u64), neg0d, 4.to(u32))
    let b_neg0d = lane(0.to(i64), neg0f, 0.to(u32), neg0d, neg0f, 0.to(u64), neg0d, 3.to(u32))
    if b_neg0f != want_neg0f { return -8 }
    if b_neg0d != want_neg0d { return -9 }
    let neg_hi = (-2).to(i64) * p32.to(i64) + 1.to(i64)
    let pos_hi = 2.to(u64) * p32 + 1.to(u64)
    let b0 = lane(neg_hi, 2.5.to(f32), 3.to(u32), 4.25.to(f64), neg0f, pos_hi, 7.25.to(f64), 0.to(u32))
    let b1 = lane(neg_hi, 2.5.to(f32), 3.to(u32), 4.25.to(f64), neg0f, pos_hi, 7.25.to(f64), 1.to(u32))
    let b2 = lane(neg_hi, 2.5.to(f32), 3.to(u32), 4.25.to(f64), neg0f, pos_hi, 7.25.to(f64), 2.to(u32))
    let b3 = lane(neg_hi, 2.5.to(f32), 3.to(u32), 4.25.to(f64), neg0f, pos_hi, 7.25.to(f64), 3.to(u32))
    let b4 = lane(neg_hi, 2.5.to(f32), 3.to(u32), 4.25.to(f64), neg0f, pos_hi, 7.25.to(f64), 4.to(u32))
    let b5 = lane(neg_hi, 2.5.to(f32), 3.to(u32), 4.25.to(f64), neg0f, pos_hi, 7.25.to(f64), 5.to(u32))
    let b6 = lane(neg_hi, 2.5.to(f32), 3.to(u32), 4.25.to(f64), neg0f, pos_hi, 7.25.to(f64), 6.to(u32))
    if b0 != (p32 - 2.to(u64)) * p32 + 1.to(u64) { return -10 }
    if b1 != 1075838976.to(u64) { return -11 }
    if b2 != 3.to(u64) { return -12 }
    if b3 != 1074855936.to(u64) * p32 { return -13 }
    if b4 != want_neg0f { return -14 }
    if b5 != pos_hi { return -15 }
    if b6 != 1075642368.to(u64) * p32 { return -16 }
    touch(10.to(u64))
    let c1 = count()
    if c1 != 13.to(u64) { return -17 }
    let v = version()
    if v != 1398 { return -18 }
    let ng = negate(-123)
    if ng != 123 { return -19 }
    let hi = high(neg_hi)
    if hi != neg_hi { return -20 }
    let u32max = (p32 - 1.to(u64)).to(u32)
    let bw = bits(u32max)
    if bw != u32max { return -21 }
    print((m0 * 4.0.to(f64)).to(i32))
    print((m1 * 4.0.to(f64)).to(i32))
    print((m2 * 4.0.to(f64)).to(i32))
    print(n9.to(i32))
    print(sp.to(i32))
    print(fp.to(i32))
    print((b_neg0d / p32 / p16).to(i32))
    print((b_neg0d % p32).to(i32))
    print(c0.to(i32))
    print(c1.to(i32))
    print(v)
    return v
}
"""

SCALAR_MUTATED_SRC = """use.rs scalar_r
fn main() int {
    let m = mix(2.to(i64), 3.5.to(f32), 4.to(u32), 5.25.to(f64), 7.5.to(f32), 8.to(u64), 9.25.to(f64))
    if m != 192.25.to(f64) { return -1 }
    let n9 = ninth(2.0.to(f32), 2.0.to(f32), 3.0.to(f32), 4.0.to(f32), 5.0.to(f32), 6.0.to(f32), 7.0.to(f32), 8.0.to(f32), 10.0.to(f32))
    if n9 != 295.0.to(f32) { return -2 }
    touch(4.to(u64))
    let c = count()
    if c != 5.to(u64) { return -3 }
    print((m * 4.0.to(f64)).to(i32))
    print(n9.to(i32))
    print(c.to(i32))
    return 1399
}
"""

AGG_TYPES = """type Small3 { a u8; b u8; c u8 }
type Trio { x f32; y f32; z f32 }
type Pair { a f64; b f64 }
type Quad { lo Pair; hi Pair }
type Mix { x f64; n i64 }
type Large { a u64; b u64; c u64 }
"""

AGG_BASE_BODY = AGG_TYPES + """fn main() int {
    let s0 = Small3(10.to(u8), 20.to(u8), 30.to(u8))
    let s = bump(s0)
    if s.a != 11.to(u8) || s.b != 22.to(u8) || s.c != 33.to(u8) { return -1 }
    if s0.a != 10.to(u8) || s0.b != 20.to(u8) || s0.c != 30.to(u8) { return -11 }
    let t = Trio(1.0.to(f32), 2.0.to(f32), 4.0.to(f32))
    let r = rotate(t, 1.5.to(f32))
    if r.x != 5.5.to(f32) || r.y != (-0.5).to(f32) || r.z != 3.0.to(f32) { return -2 }
    if t.x != 1.0.to(f32) || t.y != 2.0.to(f32) || t.z != 4.0.to(f32) { return -12 }
    let q0 = Quad(Pair(1.0.to(f64), 2.0.to(f64)), Pair(4.0.to(f64), 8.0.to(f64)))
    let q = swapq(3, q0, 2.5.to(f64))
    if q.lo.a != 10.5.to(f64) || q.lo.b != 1.0.to(f64) || q.hi.a != 5.0.to(f64) || q.hi.b != 4.0.to(f64) { return -3 }
    let m0 = Mix(1.25.to(f64), (-7).to(i64))
    let m = mixed(m0, 5.to(i64), 3.25.to(f64))
    if m.x != 4.5.to(f64) || m.n != (-12).to(i64) { return -4 }
    let orig = Large(11.to(u64), 22.to(u64), 33.to(u64))
    let l = big(2.to(u64), orig, 5.to(u64))
    if l.a != 35.to(u64) || l.b != 110.to(u64) || l.c != 18.to(u64) { return -5 }
    if orig.a != 11.to(u64) || orig.b != 22.to(u64) || orig.c != 33.to(u64) { return -15 }
    let p = pressure(1.0.to(f64), 2.0.to(f64), 3.0.to(f64), 4.0.to(f64), 5.0.to(f64), 6.0.to(f64), 7.0.to(f64), t, 8.0.to(f64))
    if p.a != 29.0.to(f64) || p.b != 34.0.to(f64) { return -6 }
    print(s.a.to(i32))
    print(s.b.to(i32))
    print(s.c.to(i32))
    print((r.x * 2.0.to(f32)).to(i32))
    print((r.y * 2.0.to(f32)).to(i32))
    print((r.z * 2.0.to(f32)).to(i32))
    print((q.lo.a * 2.0.to(f64)).to(i32))
    print((q.lo.b * 2.0.to(f64)).to(i32))
    print((q.hi.a * 2.0.to(f64)).to(i32))
    print((q.hi.b * 2.0.to(f64)).to(i32))
    print((m.x * 2.0.to(f64)).to(i32))
    print(m.n.to(i32))
    print(l.a.to(i32))
    print(l.b.to(i32))
    print(l.c.to(i32))
    print(orig.a.to(i32))
    print(orig.b.to(i32))
    print(orig.c.to(i32))
    print(p.a.to(i32))
    print(p.b.to(i32))
    return 1403
}
"""

AGG_MUTATED_BODY = AGG_TYPES + """fn main() int {
    let s = bump(Small3(40.to(u8), 50.to(u8), 60.to(u8)))
    if s.a != 41.to(u8) || s.b != 52.to(u8) || s.c != 63.to(u8) { return -1 }
    let t = Trio(2.0.to(f32), 3.0.to(f32), 5.0.to(f32))
    let r = rotate(t, 2.0.to(f32))
    if r.x != 7.0.to(f32) || r.y != 0.0.to(f32) || r.z != 6.0.to(f32) { return -2 }
    let q = swapq(1, Quad(Pair(2.0.to(f64), 3.0.to(f64)), Pair(5.0.to(f64), 9.0.to(f64))), 1.5.to(f64))
    if q.lo.a != 10.5.to(f64) || q.lo.b != 4.0.to(f64) || q.hi.a != 4.5.to(f64) || q.hi.b != 3.0.to(f64) { return -3 }
    let m = mixed(Mix(2.5.to(f64), 10.to(i64)), 3.to(i64), 1.5.to(f64))
    if m.x != 4.0.to(f64) || m.n != 7.to(i64) { return -4 }
    let orig = Large(12.to(u64), 20.to(u64), 30.to(u64))
    let l = big(3.to(u64), orig, 4.to(u64))
    if l.a != 33.to(u64) || l.b != 80.to(u64) || l.c != 19.to(u64) { return -5 }
    if orig.a != 12.to(u64) || orig.b != 20.to(u64) || orig.c != 30.to(u64) { return -15 }
    let p = pressure(1.0.to(f64), 2.0.to(f64), 3.0.to(f64), 4.0.to(f64), 5.0.to(f64), 6.0.to(f64), 7.0.to(f64), t, 10.0.to(f64))
    if p.a != 30.0.to(f64) || p.b != 43.0.to(f64) { return -6 }
    print(s.a.to(i32))
    print(s.b.to(i32))
    print(s.c.to(i32))
    print((r.x * 2.0.to(f32)).to(i32))
    print((r.y * 2.0.to(f32)).to(i32))
    print((r.z * 2.0.to(f32)).to(i32))
    print((q.lo.a * 2.0.to(f64)).to(i32))
    print((q.lo.b * 2.0.to(f64)).to(i32))
    print((q.hi.a * 2.0.to(f64)).to(i32))
    print((q.hi.b * 2.0.to(f64)).to(i32))
    print((m.x * 2.0.to(f64)).to(i32))
    print(m.n.to(i32))
    print(l.a.to(i32))
    print(l.b.to(i32))
    print(l.c.to(i32))
    print(orig.a.to(i32))
    print(orig.b.to(i32))
    print(orig.c.to(i32))
    print(p.a.to(i32))
    print(p.b.to(i32))
    return 1404
}
"""

SCALAR_BASE_STDOUT = [
    '585', '605', '613', '285', '1496', '506', '32768', '0', '3', '13', '1398',
]
SCALAR_MUTATED_STDOUT = ['769', '295', '5']
AGG_BASE_STDOUT = [
    '11', '22', '33', '11', '-1', '6', '21', '2', '10', '8', '9', '-12',
    '35', '110', '18', '11', '22', '33', '29', '34',
]
AGG_MUTATED_STDOUT = [
    '41', '52', '63', '14', '0', '12', '21', '8', '9', '6', '8', '7',
    '33', '80', '19', '12', '20', '30', '30', '43',
]


def verify_fixture_root(fixture_root: Path):
    """Fail closed if any prepared artifact, approval, or digest is missing/changed."""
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
        raise ValueError(f'unexpected target/abi: {manifest.get("target")} / {manifest.get("abi")}')
    if approval.get('target') != TARGET or approval.get('abi') != EXPECTED_ABI:
        raise ValueError('approval target/abi mismatch')
    if sha256(approval_path) != manifest['approval']['sha256']:
        raise ValueError('approval.json digest mismatch')
    if manifest.get('cargo_lock_sha256') != sha256(ROOT / 'Cargo.lock'):
        raise ValueError('Cargo.lock digest mismatch (stale fixture)')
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
    for pname in ('scalar_r', 'scalar_c', 'agg_r', 'agg_c'):
        pm = manifest['providers'][pname]
        ap = approval['providers'][pname]
        for key in ('descriptor_sha256', 'dll_sha256', 'static_archive_sha256',
                    'static_archive_blake3', 'decls_blake3'):
            if pm[key] != ap[key]:
                raise ValueError(f'approval mismatch for {pname}.{key}')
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
    return dict(
        ok=True,
        exit=run_rc,
        value=wide,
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
    # A2R wrapper prints guest stdout lines followed by a final `value:<n>` line.
    if not lines or not lines[-1].startswith('value:'):
        return dict(ok=False, stage='exec', exit=run_rc, stdout=lines,
                    stderr=run_err.decode('utf8', 'replace'), seconds=monotonic() - started)
    val = int(lines[-1][6:].strip())
    return dict(
        ok=True,
        exit=run_rc,
        value=val,
        stdout=lines[:-1],
        stderr=run_err.decode('utf8', 'replace'),
        elf=str(exe),
        elf_sha256=exe_sha,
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


def run_controls(fixture_root: Path, run_dir: Path):
    results = {}
    checks = [
        ('scalar_c_to_rust', 'C->Rust 146.25 151.25 153.25 285 1496 506 bits=7'),
        ('scalar_rust_to_c', 'Rust->C 146.25 151.25 153.25 285 1496 506 bits=7'),
        ('agg_c_to_rust', 'C->Rust 6'),
        ('agg_rust_to_c', 'Rust->C 6'),
    ]
    env = dict(os.environ)
    env.pop('LD_LIBRARY_PATH', None)
    for name, expected in checks:
        exe = fixture_root / 'consumers' / name
        rc, out, err, secs = invoke([exe], run_dir, env, 15)
        text = out.decode('utf8', 'replace').strip()
        if rc != 0 or text != expected:
            raise AssertionError(f'control {name} failed: rc={rc} out={text!r} err={err!r}')
        results[name] = dict(ok=True, stdout=text, seconds=secs)
    for name in ('scalar_direct_rust', 'agg_direct_rust'):
        exe = fixture_root / 'consumers' / name
        rc, out, err, secs = invoke([exe], run_dir, env, 15)
        if rc != 0:
            raise AssertionError(f'control {name} failed: rc={rc} err={err!r}')
        payload = json.loads(out.decode('utf8'))
        results[name] = dict(ok=True, payload=payload, seconds=secs)
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, required=True, help='Prepared fixture directory from prepare_m6_abi')
    parser.add_argument('--out', type=Path, required=True, help='New absolute output directory outside checkout')
    args = parser.parse_args()

    if (platform.system(), platform.machine(), Path.cwd()) != ('Linux', 'aarch64', ROOT):
        parser.error('must run on Linux aarch64 in the checkout root')
    fixture_root = args.root.resolve()
    out_dir = args.out.resolve()
    if not args.out.is_absolute() or out_dir.is_relative_to(ROOT) or out_dir.exists():
        parser.error('use a new absolute --out outside the checkout')

    manifest, approval = verify_fixture_root(fixture_root)

    # Verify tool identities before running anything.
    if not os.environ.get('ACE_LINUX_ELF_LINKER'):
        sysroot = subprocess.check_output(['rustc', '--print', 'sysroot']).decode('utf8').strip()
        lld = Path(sysroot) / 'lib/rustlib' / TARGET / 'bin/gcc-ld/ld.lld'
        if not lld.is_file():
            raise ValueError(f'PREPARATION_REQUIRED: missing linker at {lld}')
        os.environ['ACE_LINUX_ELF_LINKER'] = str(lld)
    linker_path = Path(os.environ['ACE_LINUX_ELF_LINKER'])
    tools = [BIN / 'av-worker', BIN / 'a2x-worker', EXAMPLES / 'ace-linux-ac-lang']
    tool_hashes = {str(t.relative_to(ROOT)): check_elf(t) for t in tools}
    tool_hashes['ld.lld'] = check_elf(linker_path)
    for lib_name in ('libac_text_runtime.a', 'libace_collections_runtime.a', 'libac_sched_runtime.a'):
        tool_hashes[lib_name] = sha256(LIB / lib_name)

    out_dir.mkdir(parents=True)
    started = monotonic()
    log_path = out_dir / 'results.jsonl'
    records = []

    def record(name, section, data):
        entry = dict(name=name, section=section, **data)
        records.append(entry)
        with log_path.open('a', encoding='utf8') as f:
            print(json.dumps(entry, ensure_ascii=False), file=f, flush=True)
        status = 'PASS' if entry.get('pass') else 'FAIL'
        print(f'[{section}] {name}: {status}', flush=True)

    # ------------------------------------------------------------------
    # V-01: Typed C/Rust/Direct-Rust controls + 3-way mixed scalar parity
    # ------------------------------------------------------------------
    controls = run_controls(fixture_root, out_dir)
    record('typed_controls', 'V-01', {'pass': True, 'controls': controls})

    scalar_r_spec = {
        'kind': 'rust',
        'provider': 'scalar_r',
        'artifact_root': str(fixture_root / 'providers/scalar_r'),
    }
    scalar_c_spec = {
        'kind': 'c',
        'provider': 'scalar_c',
        'artifact_root': str(fixture_root / 'providers/scalar_c'),
    }
    agg_r_spec = {
        'kind': 'rust',
        'provider': 'agg_r',
        'artifact_root': str(fixture_root / 'providers/agg_r'),
    }
    agg_c_spec = {
        'kind': 'c',
        'provider': 'agg_c',
        'artifact_root': str(fixture_root / 'providers/agg_c'),
    }

    for variant, src, want_val, want_out in [
        ('scalar_base', SCALAR_BASE_SRC, 1398, SCALAR_BASE_STDOUT),
        ('scalar_mutated', SCALAR_MUTATED_SRC, 1399, SCALAR_MUTATED_STDOUT),
    ]:
        cell = out_dir / variant
        cell.mkdir()
        av_obs = run_av(src, scalar_r_spec, CAPS, cell, f'{variant}-av')
        assert_exec_match(f'{variant}/av', av_obs, want_val, want_out)
        ac_obs = run_ac(src, scalar_r_spec, CAPS, cell, f'{variant}-ac')
        assert_exec_match(f'{variant}/ac', ac_obs, want_val, want_out)
        a2r_obs = run_a2r(
            src,
            scalar_r_spec,
            CAPS,
            cell,
            f'{variant}-a2r',
            link_dir=fixture_root / 'providers/scalar_r/out',
            static_lib_name='scalar_r',
        )
        assert_exec_match(f'{variant}/a2r', a2r_obs, want_val, want_out)
        # Also verify scalar_c via AV & Direct AC as C provider control.
        c_src = src.replace('use.rs scalar_r', 'use.c scalar_c', 1)
        av_c_obs = run_av(c_src, scalar_c_spec, CAPS, cell, f'{variant}-av-c')
        assert_exec_match(f'{variant}/av-c', av_c_obs, want_val, want_out)
        ac_c_obs = run_ac(c_src, scalar_c_spec, CAPS, cell, f'{variant}-ac-c')
        assert_exec_match(f'{variant}/ac-c', ac_c_obs, want_val, want_out)
        record(variant, 'V-01', {
            'pass': True,
            'expected_value': want_val,
            'expected_stdout': want_out,
            'av': av_obs,
            'ac_direct': ac_obs,
            'a2r': a2r_obs,
            'av_c_control': av_c_obs,
            'ac_c_control': ac_c_obs,
        })

    # Declaration limit negative control (17 params > 16 cap)
    over_cell = out_dir / 'v01_decl_limit'
    over_cell.mkdir()
    over_spec = {
        'kind': 'rust',
        'provider': 'scalar_over',
        'artifact_root': str(fixture_root / 'controls/decl_limit'),
    }
    over_src = (
        'use.rs scalar_over\n'
        'fn main() int { return over17(1.to(u64),1.to(u64),1.to(u64),1.to(u64),1.to(u64),'
        '1.to(u64),1.to(u64),1.to(u64),1.to(u64),1.to(u64),1.to(u64),1.to(u64),'
        '1.to(u64),1.to(u64),1.to(u64),1.to(u64),1.to(u64)).to(int) }\n'
    )
    over_av = run_av(over_src, over_spec, CAPS, over_cell, 'over-av')
    over_ac = run_ac(over_src, over_spec, CAPS, over_cell, 'over-ac')
    over_a2r = run_a2r(
        over_src,
        over_spec,
        CAPS,
        over_cell,
        'over-a2r',
        link_dir=fixture_root / 'controls/decl_limit/out',
        static_lib_name='scalar_over',
    )
    if over_av['ok'] or over_ac['ok'] or over_a2r['ok']:
        raise AssertionError(f'17-param declaration limit must be rejected: {over_av} {over_ac} {over_a2r}')
    if (
        over_av.get('diag', {}).get('stage') != 'admit'
        or 'rust-import.domain' not in over_av.get('diag', {}).get('message', '')
        or over_ac.get('code') != 'mn.foreign.prepared'
        or 'rust-import.domain' not in over_ac.get('detail', '')
        or over_a2r.get('stage') != 'emit'
        or 'rust-import.domain' not in over_a2r.get('detail', '')
    ):
        raise AssertionError(f'17-param refusal stage/code mismatch: {over_av} {over_ac} {over_a2r}')
    record('decl_limit_over17_rejected', 'V-01', {
        'pass': True,
        'zero_incompatible_calls': True,
        'av': over_av,
        'ac_direct': over_ac,
        'a2r': over_a2r,
    })

    # ------------------------------------------------------------------
    # V-02: All 6 aggregate prototypes (baseline + mutated) across 3 ends
    # ------------------------------------------------------------------
    agg_base_r = 'use.rs agg_r\n' + AGG_BASE_BODY
    agg_mut_r = 'use.rs agg_r\n' + AGG_MUTATED_BODY
    agg_base_c = 'use.c agg_c\n' + AGG_BASE_BODY
    agg_mut_c = 'use.c agg_c\n' + AGG_MUTATED_BODY

    good_agg_elf = out_dir / 'good_agg_r.elf'
    good_agg_sha = None
    for variant, src_r, src_c, want_val, want_out, target_elf in [
        ('agg_base', agg_base_r, agg_base_c, 1403, AGG_BASE_STDOUT, good_agg_elf),
        ('agg_mutated', agg_mut_r, agg_mut_c, 1404, AGG_MUTATED_STDOUT, None),
    ]:
        cell = out_dir / variant
        cell.mkdir()
        av_obs = run_av(src_r, agg_r_spec, CAPS, cell, f'{variant}-av')
        assert_exec_match(f'{variant}/av', av_obs, want_val, want_out)
        ac_obs = run_ac(src_r, agg_r_spec, CAPS, cell, f'{variant}-ac', out_elf=target_elf)
        assert_exec_match(f'{variant}/ac', ac_obs, want_val, want_out)
        if target_elf is not None:
            good_agg_sha = ac_obs['elf_sha256']
        a2r_obs = run_a2r(
            src_r,
            agg_r_spec,
            CAPS,
            cell,
            f'{variant}-a2r',
            link_dir=fixture_root / 'providers/agg_r/out',
            static_lib_name='agg_r',
        )
        assert_exec_match(f'{variant}/a2r', a2r_obs, want_val, want_out)
        # C provider independent control via AV and Direct AC.
        av_c_obs = run_av(src_c, agg_c_spec, CAPS, cell, f'{variant}-av-c')
        assert_exec_match(f'{variant}/av-c', av_c_obs, want_val, want_out)
        ac_c_obs = run_ac(src_c, agg_c_spec, CAPS, cell, f'{variant}-ac-c')
        assert_exec_match(f'{variant}/ac-c', ac_c_obs, want_val, want_out)
        record(variant, 'V-02', {
            'pass': True,
            'expected_value': want_val,
            'expected_stdout': want_out,
            'av': av_obs,
            'ac_direct': ac_obs,
            'a2r': a2r_obs,
            'av_c_control': av_c_obs,
            'ac_c_control': ac_c_obs,
        })

    # Verify baseline vs mutated outputs genuinely differ on all 6 prototypes.
    if AGG_BASE_STDOUT == AGG_MUTATED_STDOUT:
        raise AssertionError('mutated aggregate test did not change output')

    # ------------------------------------------------------------------
    # V-03: Negative controls, prior ELF preservation, and clean recovery
    # ------------------------------------------------------------------
    neg = out_dir / 'v03_controls'
    neg.mkdir()

    def assert_refused_before_exec(label, obs):
        if obs.get('ok'):
            raise AssertionError(f'{label}: expected refusal, got {obs}')
        if 'value' in obs or 'run_seconds' in obs or obs.get('stdout', []):
            raise AssertionError(f'{label}: refused run must not execute provider: {obs}')

    # V-03a: Single field-layout change (Small3.a: u8 -> f64 in Auto source vs admitted provider)
    layout_src = agg_base_r.replace(
        'type Small3 { a u8; b u8; c u8 }',
        'type Small3 { a f64; b u8; c u8 }',
        1,
    ).replace('Small3(10.to(u8), 20.to(u8), 30.to(u8))', 'Small3(10.0.to(f64), 20.to(u8), 30.to(u8))', 1)
    lay_av = run_av(layout_src, agg_r_spec, CAPS, neg, 'layout-av')
    lay_ac = run_ac(layout_src, agg_r_spec, CAPS, neg, 'layout-ac', out_elf=good_agg_elf)
    lay_a2r = run_a2r(
        layout_src,
        agg_r_spec,
        CAPS,
        neg,
        'layout-a2r',
        link_dir=fixture_root / 'providers/agg_r/out',
        static_lib_name='agg_r',
    )
    for tag, obs in [('layout/av', lay_av), ('layout/ac', lay_ac), ('layout/a2r', lay_a2r)]:
        assert_refused_before_exec(tag, obs)
    if (
        lay_av.get('diag', {}).get('stage') != 'bind'
        or lay_av.get('diag', {}).get('code') != 'source.undefined'
        or lay_ac.get('stage') != 'diagnosed'
        or 'source.undefined' not in lay_ac.get('detail', '')
        or lay_a2r.get('stage') != 'emit'
        or 'source.undefined' not in lay_a2r.get('detail', '')
    ):
        raise AssertionError(f'layout mismatch stage/code unexpected: {lay_av} {lay_ac} {lay_a2r}')
    if sha256(good_agg_elf) != good_agg_sha:
        raise AssertionError('layout mismatch refusal modified prior ELF')
    record('single_field_layout_change', 'V-03', {
        'pass': True,
        'zero_incompatible_calls': True,
        'av': lay_av,
        'ac_direct': lay_ac,
        'a2r': lay_a2r,
        'prior_elf_preserved': True,
    })

    # V-03a2: Provider-side single field-layout tamper (Small3.a: u8 -> f64 in agg_r.descriptor.json)
    prov_tamper_root = neg / 'tampered_field_agg_r'
    shutil.copytree(fixture_root / 'providers/agg_r', prov_tamper_root)
    desc_path = prov_tamper_root / 'agg_r.descriptor.json'
    desc_obj = json.loads(desc_path.read_text(encoding='utf8'))
    orig_prov = base64.b64decode(desc_obj['source_b64']).decode('utf8')
    mutated_prov = orig_prov.replace('pub a: u8,', 'pub a: f64,', 1)
    if mutated_prov == orig_prov:
        raise AssertionError('failed to tamper Small3.a in agg_r.descriptor.json source_b64')
    desc_obj['source_b64'] = base64.b64encode(mutated_prov.encode('utf8')).decode('ascii')
    desc_path.write_text(json.dumps(desc_obj, indent=2) + '\n', encoding='utf8')
    prov_tamper_spec = {'kind': 'rust', 'provider': 'agg_r', 'artifact_root': str(prov_tamper_root)}
    pt_av = run_av(agg_base_r, prov_tamper_spec, CAPS, neg, 'prov-tamper-av')
    pt_ac = run_ac(agg_base_r, prov_tamper_spec, CAPS, neg, 'prov-tamper-ac', out_elf=good_agg_elf)
    pt_a2r = run_a2r(
        agg_base_r,
        prov_tamper_spec,
        CAPS,
        neg,
        'prov-tamper-a2r',
        link_dir=prov_tamper_root / 'out',
        static_lib_name='agg_r',
    )
    for tag, obs in [('prov-tamper/av', pt_av), ('prov-tamper/ac', pt_ac), ('prov-tamper/a2r', pt_a2r)]:
        assert_refused_before_exec(tag, obs)
    if (
        pt_av.get('diag', {}).get('stage') != 'admit'
        or pt_av.get('diag', {}).get('code') != 'foreign.prepared'
        or pt_ac.get('code') != 'mn.foreign.prepared'
        or pt_a2r.get('stage') != 'emit'
        or 'a2x.foreign-prepared' not in pt_a2r.get('detail', '')
    ):
        raise AssertionError(f'provider-side layout tamper stage/code unexpected: {pt_av} {pt_ac} {pt_a2r}')
    if sha256(good_agg_elf) != good_agg_sha:
        raise AssertionError('provider-side layout tamper refusal modified prior ELF')
    shutil.rmtree(prov_tamper_root)
    record('provider_field_layout_tamper', 'V-03', {
        'pass': True,
        'zero_incompatible_calls': True,
        'av': pt_av,
        'ac_direct': pt_ac,
        'a2r': pt_a2r,
        'prior_elf_preserved': True,
    })

    # V-03b: Same-name wrong-machine (EM_X86_64) static archive
    wrong_root = neg / 'wrong_machine_agg_r'
    shutil.copytree(fixture_root / 'providers/agg_r', wrong_root)
    shutil.copyfile(
        fixture_root / 'controls/x86_64/libwrong_x86_64.a',
        wrong_root / 'out/libagg_r.a',
    )
    wrong_spec = {'kind': 'rust', 'provider': 'agg_r', 'artifact_root': str(wrong_root)}
    wm_ac = run_ac(agg_base_r, wrong_spec, CAPS, neg, 'wrong-machine-ac', out_elf=good_agg_elf)
    wm_a2r = run_a2r(
        agg_base_r,
        wrong_spec,
        CAPS,
        neg,
        'wrong-machine-a2r',
        link_dir=wrong_root / 'out',
        static_lib_name='agg_r',
    )
    assert_refused_before_exec('wrong-machine/ac', wm_ac)
    assert_refused_before_exec('wrong-machine/a2r', wm_a2r)
    if (
        wm_ac.get('code') != 'mn.unsupported.target-runtime'
        or 'machine 62 (x86-64)' not in wm_ac.get('detail', '')
        or wm_a2r.get('stage') != 'link'
        or 'skipping incompatible' not in wm_a2r.get('detail', '')
    ):
        raise AssertionError(f'wrong-machine refusal stage/code unexpected: {wm_ac} {wm_a2r}')
    if sha256(good_agg_elf) != good_agg_sha:
        raise AssertionError('wrong-machine archive refusal modified prior good ELF')
    # Re-execute the preserved prior good ELF to prove it still runs cleanly!
    prior_rc, prior_out, _, _ = invoke([good_agg_elf], neg, os.environ, 15)
    prior_lines = prior_out.decode('utf8', 'replace').splitlines()
    if prior_lines != AGG_BASE_STDOUT:
        raise AssertionError(f'prior good ELF corrupted after refusal: {prior_lines}')
    record('wrong_machine_x86_64_archive', 'V-03', {
        'pass': True,
        'zero_incompatible_calls': True,
        'ac_direct': wm_ac,
        'a2r': wm_a2r,
        'prior_elf_sha256': good_agg_sha,
        'prior_elf_still_runs': True,
        'prior_elf_exit': prior_rc,
    })

    # V-03c: Reduced capability (console.stdout only — missing foreign capabilities)
    cap_av = run_av(agg_base_r, agg_r_spec, ['console.stdout'], neg, 'cap-av')
    cap_ac = run_ac(agg_base_r, agg_r_spec, ['console.stdout'], neg, 'cap-ac', out_elf=good_agg_elf)
    cap_a2r = run_a2r(
        agg_base_r,
        agg_r_spec,
        ['console.stdout'],
        neg,
        'cap-a2r',
        link_dir=fixture_root / 'providers/agg_r/out',
        static_lib_name='agg_r',
    )
    for tag, obs in [('cap/av', cap_av), ('cap/ac', cap_ac), ('cap/a2r', cap_a2r)]:
        assert_refused_before_exec(tag, obs)
    if (
        cap_av.get('diag', {}).get('stage') != 'bind'
        or cap_av.get('diag', {}).get('code') != 'source.foreign-capability'
        or cap_ac.get('stage') != 'diagnosed'
        or 'source.foreign-capability' not in cap_ac.get('detail', '')
        or cap_a2r.get('stage') != 'emit'
        or 'source.foreign-capability' not in cap_a2r.get('detail', '')
    ):
        raise AssertionError(f'reduced-cap refusal stage/code unexpected: {cap_av} {cap_ac} {cap_a2r}')
    if sha256(good_agg_elf) != good_agg_sha:
        raise AssertionError('reduced-cap refusal modified prior good ELF')
    record('reduced_capability', 'V-03', {
        'pass': True,
        'zero_incompatible_calls': True,
        'av': cap_av,
        'ac_direct': cap_ac,
        'a2r': cap_a2r,
    })

    # V-03d: Wrong arguments (Small3 passed where Trio is required)
    wrong_args_src = agg_base_r.replace('rotate(t, 1.5.to(f32))', 'rotate(s, 1.5.to(f32))', 1)
    wa_av = run_av(wrong_args_src, agg_r_spec, CAPS, neg, 'wrong-args-av')
    wa_ac = run_ac(wrong_args_src, agg_r_spec, CAPS, neg, 'wrong-args-ac', out_elf=good_agg_elf)
    wa_a2r = run_a2r(
        wrong_args_src,
        agg_r_spec,
        CAPS,
        neg,
        'wrong-args-a2r',
        link_dir=fixture_root / 'providers/agg_r/out',
        static_lib_name='agg_r',
    )
    for tag, obs in [('wrong-args/av', wa_av), ('wrong-args/ac', wa_ac), ('wrong-args/a2r', wa_a2r)]:
        assert_refused_before_exec(tag, obs)
    if (
        wa_av.get('diag', {}).get('stage') != 'verify'
        or wa_av.get('diag', {}).get('code') != 'source.type-mismatch'
        or wa_ac.get('stage') != 'diagnosed'
        or 'source.type-mismatch' not in wa_ac.get('detail', '')
        or wa_a2r.get('stage') != 'emit'
        or 'source.type-mismatch' not in wa_a2r.get('detail', '')
    ):
        raise AssertionError(f'wrong-args refusal stage/code unexpected: {wa_av} {wa_ac} {wa_a2r}')
    if sha256(good_agg_elf) != good_agg_sha:
        raise AssertionError('wrong-args refusal modified prior good ELF')
    record('wrong_arguments', 'V-03', {
        'pass': True,
        'zero_incompatible_calls': True,
        'av': wa_av,
        'ac_direct': wa_ac,
        'a2r': wa_a2r,
    })

    # V-03e: Stale / tampered declaration (mismatched stamp + tampered artifact digest)
    stale_root = neg / 'stale_agg_r'
    shutil.copytree(fixture_root / 'providers/agg_r', stale_root)
    (stale_root / 'out/f0-build-stamp.txt').write_text('stale-stamp\n', encoding='utf8')
    stale_spec = {'kind': 'rust', 'provider': 'agg_r', 'artifact_root': str(stale_root)}
    st_av = run_av(agg_base_r, stale_spec, CAPS, neg, 'stale-av')
    st_ac = run_ac(agg_base_r, stale_spec, CAPS, neg, 'stale-ac', out_elf=good_agg_elf)
    st_a2r = run_a2r(
        agg_base_r,
        stale_spec,
        CAPS,
        neg,
        'stale-a2r',
        link_dir=stale_root / 'out',
        static_lib_name='agg_r',
    )
    for tag, obs in [('stale/av', st_av), ('stale/ac', st_ac), ('stale/a2r', st_a2r)]:
        assert_refused_before_exec(tag, obs)
    if (
        st_av.get('diag', {}).get('stage') != 'admit'
        or st_av.get('diag', {}).get('code') != 'foreign.prepared'
        or st_ac.get('code') != 'mn.foreign.prepared'
        or 'foreign.prepared' not in st_ac.get('detail', '')
        or st_a2r.get('stage') != 'emit'
        or 'a2x.foreign-prepared' not in st_a2r.get('detail', '')
    ):
        raise AssertionError(f'stale declaration refusal stage/code unexpected: {st_av} {st_ac} {st_a2r}')
    if sha256(good_agg_elf) != good_agg_sha:
        raise AssertionError('stale declaration refusal modified prior good ELF')
    record('stale_declaration_and_stamp', 'V-03', {
        'pass': True,
        'zero_incompatible_calls': True,
        'av': st_av,
        'ac_direct': st_ac,
        'a2r': st_a2r,
    })

    # V-03f: Fail-closed reopen check on tampered fixture root
    tamper_root = neg / 'tampered_fixture_copy'
    shutil.copytree(fixture_root, tamper_root)
    (tamper_root / 'providers/agg_r/out/libagg_r.a').unlink()
    try:
        verify_fixture_root(tamper_root)
        raise AssertionError('tampered fixture root with missing archive must fail closed')
    except ValueError as err:
        reopen_err = str(err)
    shutil.rmtree(tamper_root)
    record('fixture_reopen_fail_closed', 'V-03', {'pass': True, 'error': reopen_err})

    # V-03g: Clean recovery after all negative controls
    rec_cell = out_dir / 'v03_recovery'
    rec_cell.mkdir()
    rec_av = run_av(agg_base_r, agg_r_spec, CAPS, rec_cell, 'recover-av')
    assert_exec_match('recovery/av', rec_av, 1403, AGG_BASE_STDOUT)
    rec_ac = run_ac(agg_base_r, agg_r_spec, CAPS, rec_cell, 'recover-ac', out_elf=good_agg_elf)
    assert_exec_match('recovery/ac', rec_ac, 1403, AGG_BASE_STDOUT)
    rec_a2r = run_a2r(
        agg_base_r,
        agg_r_spec,
        CAPS,
        rec_cell,
        'recover-a2r',
        link_dir=fixture_root / 'providers/agg_r/out',
        static_lib_name='agg_r',
    )
    assert_exec_match('recovery/a2r', rec_a2r, 1403, AGG_BASE_STDOUT)
    record('clean_recovery', 'V-03', {
        'pass': True,
        'av': rec_av,
        'ac_direct': rec_ac,
        'a2r': rec_a2r,
    })

    # Clean up transient working directories inside negative control cell.
    shutil.rmtree(wrong_root)
    shutil.rmtree(stale_root)

    summary = {
        'schema': 'm6.abi-parity-report/1',
        'target': TARGET,
        'abi': EXPECTED_ABI,
        'fixture_root': str(fixture_root),
        'fixture_manifest_sha256': sha256(fixture_root / 'manifest.json'),
        'fixture_approval_sha256': sha256(fixture_root / 'approval.json'),
        'tools': tool_hashes,
        'total_checks': len(records),
        'passed': sum(1 for r in records if r['pass']),
        'failed': sum(1 for r in records if not r['pass']),
        'total_seconds': round(monotonic() - started, 3),
        'checks': [r['name'] for r in records],
    }
    write(out_dir / 'report.json', summary)
    print(json.dumps(summary, indent=2), flush=True)
    return 0 if summary['failed'] == 0 else 1


if __name__ == '__main__':
    sys.exit(main())
