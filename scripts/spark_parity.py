#!/usr/bin/env python3
"""Explicit Linux AArch64 integration (PLAN-1407). Run from a prepared checkout.

This is a local build and execution probe, never a portable bundle receiver.
Use a fresh absolute --out outside the checkout and the preparation in §6.
"""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
from time import monotonic

from ace_linux_inputs import (PILOT, ROOT, SUITE, build_language_inputs,
                              build_stdlib_inputs, digest)
from ace_linux_suite import (invoke, judge_language_ac, judge_language_a2r,
                             judge_language_av, run_stdlib_rows, sha256)
from prepare_ace_linux import _a2r_package_modules, _source_uses, locked_pyo3

TARGET = 'aarch64-unknown-linux-gnu'
BIN = ROOT / 'target/debug'
EXAMPLES = BIN / 'examples'
LIB = ROOT / 'target' / TARGET / 'runtime-dev'


def write(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False, sort_keys=True) + '\n', encoding='utf8')


def check_elf(path, *, static=False):
    with path.open('rb') as stream:
        head = stream.read(64)
    if (len(head) != 64 or head[:7] != b'\x7fELF\x02\x01\x01'
            or head[16:18] not in (b'\x02\0', b'\x03\0') or head[18:20] != b'\xb7\0'):
        raise ValueError(f'expected ELF64 LE AArch64: {path}')
    if static:
        info = subprocess.check_output(['readelf', '-lWd', path], env=dict(os.environ, LC_ALL='C'))
        if b'INTERP' in info or b'NEEDED' in info:
            raise ValueError(f'expected self-contained executable: {path}')
    return sha256(path)


def command(argv, cwd, payload=None, *, allow_error=False, timeout=90, env=None):
    data = None if payload is None else json.dumps(payload).encode()
    code, out, err, seconds = invoke(argv, cwd, os.environ if env is None else env, timeout, input_bytes=data)
    with (cwd / 'commands.jsonl').open('a') as log:
        print(json.dumps(dict(argv=list(map(str, argv)), exit=code, seconds=seconds,
                              stderr=err.decode(errors='replace')[-3000:])), file=log)
    if code and not allow_error:
        raise ValueError(f'{argv[0]} exit {code}: {err[-800:]!r}')
    return code, out, err


def prepare_provider(name, root):
    """Rebuild the descriptor, stamp and actual GNU provider together."""
    tool = EXAMPLES / 'ace-linux-foreign-prep'
    check_elf(tool)
    crate = root / (name + '-crate')
    dest = root / 'providers' / name
    argv = [tool, '--aarch64', '--provider', name, '--crate-dir', crate,
            '--provider-root', dest, '--rustc-identity', subprocess.check_output(['rustc', '-Vv']).decode()]
    if name == 'py':
        argv += ['--pyo3-path', locked_pyo3()]
    info = json.loads(command(argv, root)[1])
    if name == 'parity1093_c':
        so = dest / 'libparity1093_c.so'
        a = dest / 'libparity1093_c.a'
        src = ROOT / 'crates/foreign-contract/c/parity1093_c'
        command(['cc', '-shared', '-fPIC', '-I', src, src / 'parity1093_c.c',
                 src / 'parity1093_c_impl.c', '-o', so], root)
        obj1 = root / 'parity1093_c.o'
        obj2 = root / 'parity1093_c_impl.o'
        command(['cc', '-O2', '-ffunction-sections', '-fdata-sections', '-I', src,
                 '-c', src / 'parity1093_c.c', '-o', obj1], root)
        command(['cc', '-O2', '-ffunction-sections', '-fdata-sections', '-I', src,
                 '-c', src / 'parity1093_c_impl.c', '-o', obj2], root)
        command(['ar', 'rcs', a, obj1, obj2], root)
        fields = dict(kind='c', provider_digest=info['provider_digest'],
                      manifest_b64=info['manifest_b64'], lib=a.name)
    else:
        target = crate / 'target'
        command(['cargo', 'build', '--offline', '--manifest-path', crate / 'Cargo.toml',
                 '--target-dir', target, '--target', TARGET], root)
        stem = 'py_bridge' if name == 'py' else 'f0_text_provider'
        so = dest / 'out' / f'lib{stem}.so'
        shutil.copyfile(target / TARGET / 'debug' / so.name, so)
        fields = dict(kind='rust', rustc_identity=info['rustc_identity'],
                      stamp='py-build-stamp.txt' if name == 'py' else 'f0-build-stamp.txt')
        if name == 'f0_text':
            env_rel = dict(os.environ, CARGO_PROFILE_RELEASE_PANIC='abort')
            command(['cargo', 'build', '--offline', '--release', '--manifest-path', crate / 'Cargo.toml',
                     '--target-dir', target, '--target', TARGET], root, env=env_rel)
            fields['lib'] = f'lib{stem}.a'
            shutil.copyfile(target / TARGET / 'release' / fields['lib'], so.parent / fields['lib'])
    write(dest / f'{name}.descriptor.json',
          dict(schema='plan1093.provider-descriptor/1', provider=name, source_b64=info['source_b64'],
               artifact_sha256=check_elf(so), dll=so.name, **fields))


def rustc(src, product, cwd, extra=()):
    command(['rustc', '--edition', '2021', '--target', TARGET, '-o', product, src, *extra], cwd)


def prepare_language(row, src, cell, root, tag):
    project = row.get('project')
    foreign = row.get('foreign')
    if foreign:
        foreign = dict(foreign, artifact_root=str(root / 'providers' / foreign['provider']))
    common = dict(source_path=str(src), entry=row['entry'], caps=row['caps'])
    product = root / (tag + '.elf')
    if row['backend'] == 'ac-direct':
        nonce = int.from_bytes(hashlib.sha256(row['case'].encode()).digest()[:8], 'little') | 1 << 63
        req = dict(common, recipe=row['recipe'], virtual_path=row['virtual_path'], project=project,
                   foreign=foreign, workdir=str(cell / 'link'), out_elf=str(product), lang_nonce=nonce,
                   text_lib_linux=str(LIB / 'libac_text_runtime.a'),
                   collections_lib_linux=str(LIB / 'libace_collections_runtime.a'),
                   sched_lib_linux=str(LIB / 'libac_sched_runtime.a'))
        res = json.loads(command([EXAMPLES / 'ace-linux-ac-lang', '--aarch64'], cell, req)[1])
        if res['status'] != 'ready':
            return res
        if (res['target'] != TARGET or res['abi'] != 'aapcs64/priv-i32-bool-v1'
                or int(res['lang_nonce_hex'], 16) != nonce):
            raise ValueError(f'wrong AC target or nonce: {res}')
        res['artifact_sha256'] = check_elf(product, static=True)
    else:
        emit = cell / 'emit'
        req = dict(common, op='daily-emit', profile='language', out_dir=str(emit))
        req['caps'] = list(dict.fromkeys(['ac.source.language.av/v1', *row['caps']]))
        if project:
            req['package'] = 'app'
            uses = _source_uses([row['source_text'], *(f['text'] for f in project['files'])])
            if project['files']:
                req['files'] = _a2r_package_modules(project['files'], uses)
        if foreign:
            req['foreign'] = foreign
        rc, out, err = command([BIN / 'a2x-worker'], cell, req, allow_error=True)
        if not out:
            raise ValueError(f'a2x-worker exit {rc}: {err[-500:]!r}')
        reply = json.loads(out)
        if rc:
            diag = reply.get('diagnostics') or reply
            if diag.get('schema') == 'a2x.source-diagnostic/1':
                return dict(status='diagnosed', diagnostics=diag, detail=reply.get('detail'))
            return dict(status='build_error', stage=reply.get('stage'), detail=reply.get('detail', str(reply)))
        if reply['source_sha256'] != row['source_sha256']:
            raise ValueError('wrong A2R source')
        extra = []
        if foreign:
            if foreign['provider'] != 'f0_text':
                raise ValueError('unsupported A2R provider')
            extra = ['-L', 'native=' + foreign['artifact_root'] + '/out', '-l', 'static=f0_text_provider']
        rustc(emit / 'main.rs', product, cell, extra)
        res = dict(status='ready', artifact_sha256=check_elf(product),
                   fileset_sha256=sha256(emit / 'manifest.json'))
    return dict(res, artifact=product.name)


def language_row(row, root, idx, env):
    tag = f'{idx:04d}-{row["backend"]}'
    cell = root / tag
    cell.mkdir()
    work = cell / 'work'
    work.mkdir()
    started = monotonic()
    record = {k: row[k] for k in ('module', 'case', 'check', 'source_sha256', 'oracle_sha256')}
    record.update(index=idx, declaration=digest(row))
    try:
        if row['state'] == 'SKIP':
            record.update(result='SKIP', skip=row['skip'])
        elif row['backend'] == 'av':
            record.update(judge_language_av(row, root, cell, work, env, tag, native_gnu=True))
        else:
            src = cell / row['virtual_path']
            src.parent.mkdir(parents=True, exist_ok=True)
            src.write_bytes(row['source_text'].encode())
            if sha256(src) != row['source_sha256']:
                raise ValueError('wrong source')
            prep = prepare_language(row, src, cell, root, tag)
            record.update(prepared=prep, prepare_seconds=monotonic() - started)
            if prep['status'] == 'ready':
                if sha256(root / prep['artifact']) != prep['artifact_sha256']:
                    raise ValueError('changed executable')
            judge = judge_language_ac if row['backend'] == 'ac-direct' else judge_language_a2r
            record.update(judge(dict(row, prepared=prep), root, cell, work, env, tag))
    except (ValueError, OSError, KeyError) as error:
        record.update(result='FAIL', error=str(error))
    shutil.rmtree(work)
    record['total_seconds'] = monotonic() - started
    return record


def language(root, mode, cases):
    inv = json.loads(command([BIN / 'auto-case', 'migration-inventory', '--schema-version', '2',
                              '--suite', SUITE.resolve()], root)[1])
    inputs = build_language_inputs(inv)
    write(root / 'inputs.json', inputs)
    wanted = set(PILOT if mode in ('pilot', 'controls') else cases)
    rows = [(i, row) for i, row in enumerate(inputs['rows']) if not wanted or row['case'] in wanted]
    if not rows or wanted - {r['case'] for _, r in rows}:
        raise ValueError('empty or unknown selection')
    env = dict(os.environ)
    providers = {r['foreign']['provider'] for _, r in rows if r.get('foreign') and r['state'] == 'RUN'}
    unavailable = {}
    for name in sorted(providers):
        try:
            prepare_provider(name, root)
        except (ValueError, OSError) as error:
            # The freestanding AC door rejects foreign imports before it
            # reads the provider. Let AC see the request even in this case.
            unavailable[name] = str(error)
    write(root / 'provider-errors.json', unavailable)
    if 'py' in providers:
        import sysconfig
        env['PYTHONPATH'] = sysconfig.get_path('purelib')
        env['TORCHINDUCTOR_CACHE_DIR'] = str(root / 'torch')
    if mode == 'controls':
        return controls(rows, root, env)
    counts = Counter()
    with (root / 'results.jsonl').open('x') as log:
        for idx, row in rows:
            provider = row.get('foreign', {}).get('provider')
            if provider in unavailable and row['backend'] != 'ac-direct' and row['state'] == 'RUN':
                record = {k: row[k] for k in ('module', 'case', 'check', 'source_sha256', 'oracle_sha256')}
                record.update(index=idx, declaration=digest(row), result='FAIL', outcome='not_prepared',
                              error=unavailable[provider], total_seconds=0.0)
            else:
                record = language_row(row, root, idx, env)
            counts[row['backend'], record['result']] += 1
            print(json.dumps(record), file=log, flush=True)
            if record['result'] == 'FAIL':
                print(idx, row['case'], row['backend'], str(record.get('error') or record.get('mismatches'))[:250], flush=True)
    print(counts)
    return any(key[1] == 'FAIL' for key in counts)


def controls(rows, root, env):
    """Rebuild actual mutants with the old expectation, then restore the originals."""
    for i, original in rows:
        row = dict(original)
        if row['case'] == PILOT[0]:
            source = row['source_text'].replace('3 * 4', '3 * 5')
            if source == original['source_text']:
                raise ValueError('1078 mutation no longer applies')
            row.update(source_text=source, source_sha256=hashlib.sha256(source.encode()).hexdigest())
            actual = '17'
        else:
            project = row['project']
            sibling, = project['files']
            text = sibling['text'].replace('return 42', 'return 43')
            if text == sibling['text']:
                raise ValueError('1085 mutation no longer applies')
            row['project'] = dict(project, files=[dict(sibling, text=text,
                                                      sha256=hashlib.sha256(text.encode()).hexdigest())])
            actual = '43'
        mutant = language_row(row, root, i, env)
        restored = language_row(original, root, i + len(rows) + 10000, env)
        write(root / f'{i}.json', dict(mutant=mutant, restored=restored))
        if (mutant['result'] != 'FAIL' or len(mutant.get('mismatches', [])) != 1
                or actual not in mutant['mismatches'][0] or restored['result'] != 'PASS'):
            raise ValueError(f'failed mutation or recovery: {i}')
        print(i, row['backend'], mutant['mismatches'], 'restored')
    return False


def stdlib(root):
    spec = build_stdlib_inputs()
    for case in spec['cases']:
        case['backends'] = [b for b in case['backends'] if b in ('av', 'ac-direct', 'a2r')]
    write(root / 'spec.json', spec)
    work = root / 'work'
    work.mkdir()
    (root / 'stdlib').mkdir()
    command([EXAMPLES / 'ace-linux-stdlib-prep', '--aarch64', '--spec', root / 'spec.json',
             '--out', root, '--work', work, '--collections-lib', LIB / 'libace_collections_runtime.a'], root)
    rows = json.loads((work / 'stdlib-prep-manifest.json').read_bytes())['rows']
    expected = [(c, b) for c in spec['cases'] for b in c['backends']]
    for row, (case, backend) in zip(rows, expected, strict=True):
        entry = case['entry'] if backend == 'ac-direct' else 'd_main'
        if (row['source_text'] != case['source'] or row['backend'] != backend or row['entry'] != entry
                or row['source_sha256'] != hashlib.sha256(case['source'].encode()).hexdigest()
                or any(row.get(k) != case[k] for k in ('id', 'bucket', 'mode', 'caps', 'expect', 'peer'))):
            raise ValueError(f"wrong stdlib input: {case['id']} {backend}")
        if backend != 'av' and row['status'] in ('ready', 'emit_ready'):
            suffix = 'ac' if backend == 'ac-direct' else backend
            if row['artifact'] != f"stdlib/{case['id']}-{suffix}.elf":
                raise ValueError('wrong stdlib artifact')
            product = root / row['artifact']
            if row['status'] == 'emit_ready':
                rustc(Path(row['emit_dir']) / 'main.rs', product, root)
                row['status'] = 'ready'
            row['artifact_sha256'] = check_elf(product, static=backend == 'ac-direct')
    write(root / 'prepared.json', rows)
    result = run_stdlib_rows(rows, root, root, work, os.environ)
    write(root / 'results.json', result)
    print(result['counts'])
    return bool(result['counts']['FAIL'])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('mode', choices=['pilot', 'language', 'controls', 'stdlib'])
    parser.add_argument('--case', action='append', default=[])
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    if (platform.system(), platform.machine(), Path.cwd()) != ('Linux', 'aarch64', ROOT):
        parser.error('run in the Spark ARM64 checkout root')
    root = args.out.resolve()
    if not args.out.is_absolute() or root.is_relative_to(ROOT) or root.exists():
        parser.error('use a new absolute --out outside the checkout')
    if args.case and args.mode != 'language':
        parser.error('--case requires language')
    start = monotonic()
    tools = [BIN / 'av-worker']
    if args.mode == 'stdlib':
        tools.append(EXAMPLES / 'ace-linux-stdlib-prep')
    else:
        tools.extend([BIN / 'auto-case', BIN / 'a2x-worker', EXAMPLES / 'ace-linux-ac-lang'])
    hashes = {str(t.relative_to(ROOT)): check_elf(t) for t in tools}
    for lib in ('libace_collections_runtime.a', 'libac_text_runtime.a', 'libac_sched_runtime.a'):
        hashes[lib] = sha256(LIB / lib)
    root.mkdir(parents=True)
    shutil.copy2(BIN / 'av-worker', root / 'av-worker')
    write(root / 'host.json', dict(host=platform.uname(), tools=hashes, lock=sha256(ROOT / 'Cargo.lock'),
                                   revision=subprocess.check_output(['git', 'rev-parse', 'HEAD']).decode().strip()))
    failed = stdlib(root) if args.mode == 'stdlib' else language(root, args.mode, args.case)
    print('total seconds', monotonic() - start)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
