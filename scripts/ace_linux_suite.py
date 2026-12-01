#!/usr/bin/env python3
"""Admit and run a prepared ACE Linux bundle using only native Linux processes."""

import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import signal
import stat
import struct
import subprocess
import time
import tomllib

TARGET = 'x86_64-unknown-linux-musl'
SCHEMA = 'ace-linux-bundle/2'
LANGUAGE_SCHEMA = 'ace-linux-bundle/3'
LEGACY_SCHEMA = 'ace-linux-bundle/1'
SUPPORTED_SCHEMAS = (LEGACY_SCHEMA, SCHEMA, LANGUAGE_SCHEMA)
NAMESPACE = r'(^|::)linux::'
EXPECTED_HELLO = b'Hello, world!\n'
BINARIES = ('ace-native-linux', 'mn-linux-av-runner', 'elf-linker')
REPL_BINARY = 'av-repl'
AV_WORKER_BINARY = 'av-worker'
LANGUAGE_PLAN = 'language-plan.json'
HELLO_FILES = ('hello.at', 'hello.abc', 'av-owner.txt', 'hello-ac.elf')
CONFIG = 'test-groups.toml'
STAGE_MAP = {'text': 'parse', 'bind': 'resolve', 'type': 'typecheck'}
LANG_ERROR_EXIT_CODE = 73
LANG_ERROR_PREFIX = 'MN-LANG-ERROR: '
LANG_ERROR_TRAILER_PREFIX = 'MN-LANG-EXIT '


def check_platform():
    host = platform.uname()
    if host.system != 'Linux' or host.machine != 'x86_64':
        raise ValueError('ace-linux requires native Linux x86-64; got '
                         f'{host.system} {host.machine}')
    if ('microsoft' in f'{host.release} {host.version}'.lower()
            or any(os.environ.get(name) for name in ('WSL_INTEROP', 'WSL_DISTRO_NAME'))
            or Path('/proc/sys/fs/binfmt_misc/WSLInterop').exists()):
        raise ValueError('ace-linux requires native Linux x86-64; WSL is unsupported')
    return {'system': host.system, 'architecture': host.machine, 'kernel': host.release,
            'os_release': Path('/etc/os-release').read_text(encoding='utf-8')}


def sha256(path):
    with path.open('rb') as source:
        return hashlib.file_digest(source, 'sha256').hexdigest()


def load_group(path):
    groups = tomllib.loads(path.read_text(encoding='utf-8'))['group']
    group, = (item for item in groups if item['name'] == 'ace-linux')
    if (group['workspace'] != 'experimental/ace'
            or group['args'] != ['-p', 'ace-native', '--test', 'linux']
            or group['expression'] != f'test(/{NAMESPACE}/)'):
        raise ValueError('bundle requires the declared ace-native Linux integration target')
    return group


def local_path(path):
    if not path.is_absolute() or path.resolve() != path:
        raise ValueError(f'expected an absolute path without symlink traversal: {path}')
    return path


def check_elf(path, *, relocatable=False, static=True):
    with path.open('rb') as stream:
        header = stream.read(64)
        if len(header) != 64 or header[:7] != b'\x7fELF\x02\x01\x01':
            raise ValueError(f'not a little-endian ELF64 artifact: {path.name}')
        kind, machine = struct.unpack_from('<HH', header, 16)
        if machine != 62 or kind not in ({1} if relocatable else {2, 3}):
            raise ValueError(f'wrong ELF x86-64 type/machine: {path.name}')
        if not relocatable and static:
            offset = struct.unpack_from('<Q', header, 32)[0]
            size, count = struct.unpack_from('<HH', header, 54)
            if not offset or size < 56 or not count or offset + count * size > path.stat().st_size:
                raise ValueError(f'invalid ELF program headers: {path.name}')
            for index in range(count):
                stream.seek(offset + index * size)
                if struct.unpack('<I', stream.read(4))[0] == 3:
                    raise ValueError(f'ELF requires a dynamic interpreter: {path.name}')


def admit_language_plan(bundle, manifest):
    plan_path = local_path(bundle / LANGUAGE_PLAN)
    if not plan_path.is_file():
        raise ValueError(f'PREPARATION_REQUIRED: missing {LANGUAGE_PLAN}')
    plan = json.loads(plan_path.read_text(encoding='utf-8'))
    if plan.get('schema') != 'ace-linux-language-plan/1':
        raise ValueError('PREPARATION_REQUIRED: unsupported language plan schema')
    rows = plan.get('rows')
    expected_cells = plan.get('expected_cells')
    if not isinstance(rows, list) or not rows or not isinstance(expected_cells, list) or not expected_cells:
        raise ValueError('PREPARATION_REQUIRED: empty language corpus plan')
    expected_keys = [tuple(cell) for cell in expected_cells]
    actual_keys = [(r['case'], r['check'], r['backend']) for r in rows]
    if len(actual_keys) != len(set(actual_keys)):
        raise ValueError('PREPARATION_REQUIRED: duplicate cell in language corpus plan')
    missing = [key for key in expected_keys if key not in set(actual_keys)]
    extra = [key for key in actual_keys if key not in set(expected_keys)]
    if missing or extra:
        raise ValueError(f'PREPARATION_REQUIRED: language corpus grid mismatch: missing={missing} extra={extra}')
    files = manifest['files']
    for row in rows:
        if hashlib.sha256(row['source_text'].encode('utf-8')).hexdigest() != row['source_sha256']:
            raise ValueError(f"PREPARATION_REQUIRED: source SHA-256 drift for {row['case']}/{row['check']}")
        if row['state'] != 'RUN':
            continue
        prepared = row.get('prepared') or {}
        if row['backend'] in ('ac-direct', 'a2r') and prepared.get('status') == 'ready':
            artifact = prepared.get('artifact')
            if not artifact or artifact not in files:
                raise ValueError(f"PREPARATION_REQUIRED: missing artifact {artifact!r} for {row['case']}/{row['check']}")
            if files[artifact] != prepared.get('artifact_sha256'):
                raise ValueError(f'PREPARATION_REQUIRED: artifact hash drift for {artifact}')
            check_elf(bundle / artifact, static=True)
    return plan


def admit_bundle(bundle, revision, manifest_sha256):
    manifest_path = local_path(bundle / 'manifest.json')
    if not manifest_path.is_file() or sha256(manifest_path) != manifest_sha256:
        raise ValueError('PREPARATION_REQUIRED: missing or changed Linux bundle manifest')
    manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
    if (manifest['schema'] not in SUPPORTED_SCHEMAS or manifest['revision'] != revision
            or manifest['target'] != TARGET or manifest['profile'] != 'debug/test'):
        raise ValueError('PREPARATION_REQUIRED: Linux bundle revision/ABI/profile mismatch')
    files = manifest['files']
    has_repl = manifest['schema'] in (SCHEMA, LANGUAGE_SCHEMA)
    has_lang = manifest['schema'] == LANGUAGE_SCHEMA
    runnable = list(BINARIES)
    if has_repl:
        runnable.append(REPL_BINARY)
    if has_lang:
        runnable.append(AV_WORKER_BINARY)
    roots = {*runnable, *HELLO_FILES, 'linux-text.o', CONFIG, 'ace_linux_suite.py'}
    if has_lang:
        roots.add(LANGUAGE_PLAN)
    for backend, result in manifest['generated'].items():
        if backend in ('a2r', 'a2c') and result['status'] == 'ready':
            roots.add(f'hello-{backend}.elf')
    for name in roots:
        if name not in files:
            raise ValueError(f'PREPARATION_REQUIRED: missing manifest entry for {name}')
    for name, digest in files.items():
        if name in ('.', '..') or '/' in name or '\\' in name:
            raise ValueError(f'invalid bundle file path: {name}')
        path = local_path(bundle / name)
        if not path.is_file() or sha256(path) != digest:
            raise ValueError(f'PREPARATION_REQUIRED: missing or changed {name}')
    load_group(bundle / CONFIG)
    for name in tuple(runnable) + tuple(name for name in files if name.endswith('.elf')):
        path = bundle / name
        check_elf(path, static=name != 'elf-linker')
    check_elf(bundle / 'linux-text.o', relocatable=True)
    if has_lang:
        admit_language_plan(bundle, manifest)
    return manifest


def invoke(argv, cwd, env, timeout, *, input_bytes=None):
    started = time.monotonic()
    with subprocess.Popen(argv, cwd=cwd, env=env, start_new_session=True,
                          stdin=subprocess.PIPE if input_bytes is not None else subprocess.DEVNULL,
                          stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE) as child:
        try:
            stdout, stderr = child.communicate(input=input_bytes, timeout=timeout)
        except subprocess.TimeoutExpired as error:
            try:
                os.killpg(child.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            try:
                child.communicate(timeout=2)
            except subprocess.TimeoutExpired as cleanup:
                raise ValueError(f'{Path(argv[0]).name} exceeded the {timeout}s deadline; '
                                 'owned process-group cleanup did not drain the output') from cleanup
            raise ValueError(f'{Path(argv[0]).name} exceeded the {timeout}s deadline') from error
    return child.returncode, stdout, stderr, time.monotonic() - started


def discover(bundle, work, env, manifest):
    code, stdout, stderr, elapsed = invoke(
        [bundle / 'ace-native-linux', '--list', '--format', 'terse'], work, env, 10)
    if code or stderr:
        raise ValueError(f'Linux libtest discovery failed with exit {code}: {stderr!r}')
    rows = [line.removesuffix(': test') for line in stdout.decode('utf-8').splitlines()
            if line.endswith(': test')]
    if (not rows or len(rows) != len(set(rows)) or sorted(rows) != manifest['tests']
            or any(not re.search(NAMESPACE, name) for name in rows)):
        raise ValueError(f'Linux discovery differs from the prepared fixed test set: {rows}')
    return rows, elapsed


def run_hello(bundle, output, work, env, manifest):
    rows = []
    summary = output / 'av-summary.json'
    owner = (bundle / 'av-owner.txt').read_text(encoding='utf-8')
    for route in ('av', 'ac', 'a2r', 'a2c'):
        prepared = manifest['generated'][route]
        if prepared['status'] != 'ready':
            rows.append({'route': route, 'result': 'NOT_RUN', 'diagnostic': prepared['diagnostic']})
            continue
        argv = ([bundle / 'mn-linux-av-runner', bundle / 'hello.abc', owner, 'd_main',
                 'console.stdout', summary] if route == 'av' else [bundle / f'hello-{route}.elf'])
        code, stdout, stderr, elapsed = invoke(argv, work, env, 10)
        (output / f'{route}.stdout').write_bytes(stdout)
        (output / f'{route}.stderr').write_bytes(stderr)
        guest_ok = True
        if route == 'av':
            guest = json.loads(summary.read_text(encoding='utf-8')) if summary.is_file() else {}
            guest_ok = guest.get('outcome') == 'success' and guest.get('entry_value') == 0
        passed = code == 0 and stdout == EXPECTED_HELLO and not stderr and guest_ok
        rows.append({'route': route, 'exit': code, 'wall_seconds': elapsed,
                     'result': 'PASS' if passed else 'FAIL'})
    return rows


def run_repl(bundle, output, work, env):
    cases = (
        ('state-and-recovery',
         b'2 + 3 * 4\nvar n = 41\nn + 1\nn == 41\nmissing_name + 1\nn + 1\n'
         b':vars\n:reset\n:vars\n2 + 2\n:quit\n999\n',
         b'14\n42\ntrue\n42\nn = 41\nsession reset\n4\n', b'bind/source.undefined'),
        ('eof', b'var n = 1\nn + 4\n', b'5\n', b''),
    )
    rows = []
    for name, source, expected_stdout, diagnostic in cases:
        code, stdout, stderr, elapsed = invoke(
            [bundle / REPL_BINARY], work, env, 10, input_bytes=source)
        (output / f'repl-{name}.stdout').write_bytes(stdout)
        (output / f'repl-{name}.stderr').write_bytes(stderr)
        expected_diagnostic = diagnostic in stderr if diagnostic else not stderr
        rows.append({'name': name, 'exit': code, 'wall_seconds': elapsed,
                     'result': 'PASS' if code == 0 and stdout == expected_stdout
                     and expected_diagnostic else 'FAIL'})
    return rows


def _corpus_stage(stage):
    return STAGE_MAP.get(stage or '', stage or '')


def _check_diagnostic_oracle(expect_completion, obs_stage, obs_code, obs_message):
    mismatches = []
    want_stage = expect_completion.get('stage')
    want_code = expect_completion.get('code')
    want_msg = expect_completion.get('message')
    if want_stage and obs_stage != want_stage:
        mismatches.append(f'stage mismatch: expected {want_stage!r}, actual {obs_stage!r}')
    if want_code and obs_code != want_code:
        mismatches.append(f'code mismatch: expected {want_code!r}, actual {obs_code!r}')
    if isinstance(want_msg, dict):
        if 'exact' in want_msg and obs_message != want_msg['exact']:
            mismatches.append(f'message mismatch: expected exact {want_msg["exact"]!r}, actual {obs_message!r}')
        if 'contains' in want_msg and want_msg['contains'] not in (obs_message or ''):
            mismatches.append(f'message mismatch: expected contains {want_msg["contains"]!r}, actual {obs_message!r}')
    return mismatches


def _language_run_error(exit_code, stderr_bytes, lang_nonce_hex):
    if exit_code != LANG_ERROR_EXIT_CODE or not lang_nonce_hex:
        return None
    trailer = f'{LANG_ERROR_TRAILER_PREFIX}{lang_nonce_hex}'
    lines = [line for line in stderr_bytes.decode('utf-8', 'replace').splitlines() if line.strip()]
    if len(lines) < 2 or lines[-1].strip() != trailer:
        return None
    msg_line = lines[-2]
    if msg_line.startswith(LANG_ERROR_PREFIX):
        return msg_line[len(LANG_ERROR_PREFIX):]
    return msg_line


def judge_language_av(row, bundle, output, work, env, tag):
    store = work / f'store-{tag}'
    store.mkdir(parents=True, exist_ok=True)
    nonce = hashlib.sha256(f'{os.getpid()}|{row["case"]}|{row["check"]}|av'.encode('utf-8')).hexdigest()
    req = {
        'recipe': row['recipe'],
        'nonce': nonce,
        'source_b64': base64.b64encode(row['source_text'].encode('utf-8')).decode('ascii'),
        'source_path': row['virtual_path'],
        'entry': row['entry'],
        'steps': [{'op': 'run'}],
        'caps': row['caps'],
        'store_root': str(store),
    }
    req['request_hash'] = hashlib.sha256(
        json.dumps(req, sort_keys=True, separators=(',', ':')).encode('utf-8')
    ).hexdigest()
    code, stdout, stderr, elapsed = invoke(
        [bundle / AV_WORKER_BINARY, 'case-serve'], work, env, 10,
        input_bytes=(json.dumps(req) + '\n').encode('utf-8'),
    )
    mismatches = []
    if code != 0:
        (output / f'{tag}.stdout').write_bytes(stdout)
        (output / f'{tag}.stderr').write_bytes(stderr)
        return {'result': 'FAIL', 'exit': code, 'wall_seconds': elapsed,
                'mismatches': [f'av-worker exited {code}: {stderr.decode("utf-8", "replace")[:300]}']}
    resp = json.loads(stdout.decode('utf-8').splitlines()[0])
    if (resp.get('schema') != 'avworker/1' or resp.get('nonce') != nonce
            or resp.get('request_hash') != req['request_hash']):
        return {'result': 'FAIL', 'exit': code, 'wall_seconds': elapsed,
                'mismatches': ['av-worker envelope echo mismatch']}
    ok = resp.get('ok') or {}
    if ok.get('recipe') != row['recipe'] or ok.get('av_core_version') != 'av.closures/1':
        return {'result': 'FAIL', 'exit': code, 'wall_seconds': elapsed,
                'mismatches': [f'av-worker identity mismatch: {ok.get("recipe")} / {ok.get("av_core_version")}']}
    step = ok['steps'][0]
    raw_stdout = base64.b64decode(step['console']['stdout_b64'])
    raw_stderr = base64.b64decode(step['console']['stderr_b64'])
    (output / f'{tag}.stdout').write_bytes(raw_stdout)
    (output / f'{tag}.stderr').write_bytes(raw_stderr)
    expect = row['expect']
    comp = expect['completion']
    if comp['kind'] == 'success':
        if step.get('outcome') not in ('success', 'exit'):
            mismatches.append(f'outcome mismatch: expected success, actual {step.get("outcome")!r} ({step.get("diag")})')
        else:
            if expect['exit'] is not None and step.get('value') != expect['exit']:
                mismatches.append(f'exit mismatch: expected {expect["exit"]!r}, actual {step.get("value")!r}')
            if expect.get('av_channel') is not None and step.get('channel') != expect['av_channel']:
                mismatches.append(f'channel mismatch: expected {expect["av_channel"]!r}, actual {step.get("channel")!r}')
            if expect.get('result') is not None:
                want_res = expect['result']
                want_text = want_res['text'] if isinstance(want_res, dict) else want_res
                if step.get('value_text') != want_text:
                    mismatches.append(f'result mismatch: expected {want_text!r}, actual {step.get("value_text")!r}')
            want_out = (expect['stdout']['text'].encode('utf-8') if expect.get('stdout') else b'')
            want_err = (expect['stderr']['text'].encode('utf-8') if expect.get('stderr') else b'')
            if raw_stdout != want_out:
                mismatches.append(f'stdout mismatch: expected {want_out!r}, actual {raw_stdout!r}')
            if raw_stderr != want_err:
                mismatches.append(f'stderr mismatch: expected {want_err!r}, actual {raw_stderr!r}')
    else:
        if step.get('outcome') != 'diag' or not step.get('diag'):
            mismatches.append(f'expected diagnostic {comp.get("stage")}/{comp.get("code")}, actual outcome={step.get("outcome")!r}')
        else:
            diag = step['diag']
            mismatches.extend(_check_diagnostic_oracle(
                comp, _corpus_stage(diag.get('stage')), diag.get('code'), diag.get('message')))
    return {
        'result': 'PASS' if not mismatches else 'FAIL',
        'wall_seconds': elapsed,
        'outcome': step.get('outcome'),
        'value': step.get('value'),
        'channel': step.get('channel'),
        'stdout_bytes': len(raw_stdout),
        'stderr_bytes': len(raw_stderr),
        'mismatches': mismatches,
    }


def judge_language_ac(row, bundle, output, work, env, tag):
    prepared = row['prepared']
    expect = row['expect']
    comp = expect['completion']
    mismatches = []
    if prepared['status'] == 'ready':
        elf = bundle / prepared['artifact']
        code, stdout, stderr, elapsed = invoke([elf], work, env, 10)
        (output / f'{tag}.stdout').write_bytes(stdout)
        (output / f'{tag}.stderr').write_bytes(stderr)
        lang_err_msg = _language_run_error(
            code, stderr, prepared.get('lang_nonce_hex') if prepared.get('lang_error') else None)
        if comp['kind'] == 'success':
            if lang_err_msg is not None:
                mismatches.append(f'unexpected lang.error: {lang_err_msg}')
            elif code != expect['exit']:
                mismatches.append(f'exit mismatch: expected {expect["exit"]!r}, actual {code!r}')
            if expect.get('stdout') is not None:
                want_out = expect['stdout']['text'].encode('utf-8')
                if stdout != want_out:
                    mismatches.append(f'stdout mismatch: expected {want_out!r}, actual {stdout!r}')
            if expect.get('stderr') is not None:
                want_err = expect['stderr']['text'].encode('utf-8')
                if stderr != want_err:
                    mismatches.append(f'stderr mismatch: expected {want_err!r}, actual {stderr!r}')
        else:
            if lang_err_msg is not None:
                mismatches.extend(_check_diagnostic_oracle(comp, 'run', 'lang.error', lang_err_msg))
            else:
                mismatches.append(f'expected diagnostic {comp.get("stage")}/{comp.get("code")}, actual exit={code}')
        return {
            'result': 'PASS' if not mismatches else 'FAIL',
            'exit': code,
            'wall_seconds': elapsed,
            'arm': prepared.get('arm'),
            'artifact': prepared['artifact'],
            'stdout_bytes': len(stdout),
            'stderr_bytes': len(stderr),
            'mismatches': mismatches,
        }
    if prepared['status'] == 'diagnosed':
        se = prepared.get('source_error')
        if not se or se.get('schema') != 'mn.source-diagnostic/1':
            mismatches.append(f'missing mn.source-diagnostic/1 envelope: {prepared.get("code")}')
        elif se.get('source_sha256') != row['source_sha256']:
            mismatches.append('mn.source-diagnostic/1 source_sha256 mismatch')
        elif comp['kind'] != 'error':
            mismatches.append(f'unexpected frontend diagnosis: {prepared.get("message")}')
        else:
            causes = se.get('causes') or []
            primary = causes[se.get('primary', 0)] if causes else {}
            mismatches.extend(_check_diagnostic_oracle(
                comp, _corpus_stage(primary.get('stage')), primary.get('code'), primary.get('message')))
        return {
            'result': 'PASS' if not mismatches else 'FAIL',
            'wall_seconds': 0.0,
            'outcome': 'diagnosed',
            'mismatches': mismatches,
        }
    return {
        'result': 'FAIL',
        'wall_seconds': 0.0,
        'outcome': 'build_error',
        'mismatches': [f'build_error ({prepared.get("code")}): {prepared.get("message")}'],
    }


def judge_language_a2r(row, bundle, output, work, env, tag):
    prepared = row['prepared']
    expect = row['expect']
    comp = expect['completion']
    mismatches = []
    if prepared['status'] == 'ready':
        elf = bundle / prepared['artifact']
        code, stdout, stderr, elapsed = invoke([elf], work, env, 10)
        (output / f'{tag}.stdout').write_bytes(stdout)
        (output / f'{tag}.stderr').write_bytes(stderr)
        got_out = stdout.decode('utf-8', 'replace')
        got_err = stderr.decode('utf-8', 'replace')
        if comp['kind'] == 'success':
            want_exit = 0 if expect['exit'] is None else expect['exit']
            if code != want_exit:
                mismatches.append(f'exit mismatch: expected {want_exit!r}, actual {code!r}')
            if expect.get('stdout') is not None:
                want_out = expect['stdout']['text']
                if got_out != want_out:
                    mismatches.append(f'stdout mismatch: expected {want_out!r}, actual {got_out!r}')
            elif got_out.strip():
                mismatches.append(f'stdout mismatch: expected empty, actual {got_out!r}')
            if expect.get('stderr') is not None:
                want_err = expect['stderr']['text'].rstrip()
                if got_err.rstrip() != want_err:
                    mismatches.append(f'stderr mismatch: expected {want_err!r}, actual {got_err!r}')
            elif got_err.strip():
                mismatches.append(f'stderr mismatch: expected empty, actual {got_err!r}')
        else:
            mismatches.append(f'expected diagnostic {comp.get("stage")}/{comp.get("code")}, actual exit={code}')
        return {
            'result': 'PASS' if not mismatches else 'FAIL',
            'exit': code,
            'wall_seconds': elapsed,
            'artifact': prepared['artifact'],
            'stdout_bytes': len(stdout),
            'stderr_bytes': len(stderr),
            'mismatches': mismatches,
        }
    if prepared['status'] == 'diagnosed':
        diag = prepared.get('diagnostics')
        if not diag or diag.get('schema') != 'a2x.source-diagnostic/1':
            mismatches.append(f'missing a2x.source-diagnostic/1 envelope: {prepared.get("detail")}')
        elif diag.get('source_sha256') != row['source_sha256']:
            mismatches.append('a2x.source-diagnostic/1 source_sha256 mismatch')
        elif comp['kind'] != 'error':
            mismatches.append(f'unexpected frontend diagnosis: {prepared.get("detail")}')
        else:
            causes = diag.get('causes') or []
            primary = causes[diag.get('primary', 0)] if causes else {}
            mismatches.extend(_check_diagnostic_oracle(
                comp, _corpus_stage(primary.get('stage')), primary.get('code'), primary.get('message')))
        return {
            'result': 'PASS' if not mismatches else 'FAIL',
            'wall_seconds': 0.0,
            'outcome': 'diagnosed',
            'mismatches': mismatches,
        }
    return {
        'result': 'FAIL',
        'wall_seconds': 0.0,
        'outcome': 'build_error',
        'mismatches': [f'build_error ({prepared.get("stage")}): {prepared.get("detail")}'],
    }


def run_language(bundle, output, work, env, manifest, *, case_filter=None, backend_filter=None):
    plan = admit_language_plan(bundle, manifest)
    selected = []
    for row in plan['rows']:
        if case_filter is not None and row['case'] != case_filter:
            continue
        if backend_filter is not None and row['backend'] != backend_filter:
            continue
        selected.append(row)
    if not selected:
        raise ValueError('the Linux language filter selected zero checks')
    results = []
    for idx, row in enumerate(selected):
        tag = f'lang-{idx:03d}-{row["backend"]}'
        base = {
            'case': row['case'],
            'check': row['check'],
            'backend': row['backend'],
            'platform': TARGET,
            'module': row['module'],
            'recipe': row['recipe'],
            'source_sha256': row['source_sha256'],
            'origin_source_sha256': row['origin_source_sha256'],
            'oracle_sha256': row['oracle_sha256'],
        }
        if row['state'] == 'SKIP':
            results.append({**base, 'result': 'SKIP', 'skip': row['skip'], 'wall_seconds': 0.0})
            continue
        if row['backend'] == 'av':
            obs = judge_language_av(row, bundle, output, work, env, tag)
        elif row['backend'] == 'ac-direct':
            obs = judge_language_ac(row, bundle, output, work, env, tag)
        elif row['backend'] == 'a2r':
            obs = judge_language_a2r(row, bundle, output, work, env, tag)
        else:
            raise ValueError(f'unsupported language backend: {row["backend"]}')
        results.append({**base, **obs})
    if len(results) != len(selected):
        raise ValueError('language execution result count differs from selected grid')
    counts = {
        'total': len(results),
        'PASS': sum(1 for r in results if r['result'] == 'PASS'),
        'FAIL': sum(1 for r in results if r['result'] == 'FAIL'),
        'SKIP': sum(1 for r in results if r['result'] == 'SKIP'),
    }
    return {'suite_sha256': plan['suite_sha256'], 'modules': plan['modules'],
            'counts': counts, 'results': results}


def run_bundle(bundle, revision, manifest_sha256, output, *, stage, test_name=None,
               case_filter=None, backend_filter=None):
    started = time.monotonic()
    host = check_platform()
    bundle = local_path(bundle)
    manifest = admit_bundle(bundle, revision, manifest_sha256)
    has_repl = manifest['schema'] in (SCHEMA, LANGUAGE_SCHEMA)
    has_lang = manifest['schema'] == LANGUAGE_SCHEMA
    if stage == 'repl' and not has_repl:
        raise ValueError('PREPARATION_REQUIRED: REPL requires an ACE Linux bundle version 2 or newer')
    if stage == 'language' and not has_lang:
        raise ValueError('PREPARATION_REQUIRED: language corpus requires an ACE Linux bundle version 3')
    output = local_path(output)
    if not output.is_relative_to(bundle.parent) or output.is_relative_to(bundle) or output.exists():
        raise ValueError('output must be a fresh path in the bundle parent scope, outside the bundle')
    output.mkdir(parents=True)
    work = output / 'work'
    work.mkdir()
    exec_names = set(BINARIES)
    if has_repl:
        exec_names.add(REPL_BINARY)
    if has_lang:
        exec_names.add(AV_WORKER_BINARY)
    for name in manifest['files']:
        if name in exec_names or name.endswith('.elf'):
            path = bundle / name
            path.chmod(path.stat().st_mode | stat.S_IXUSR)
    env = {**os.environ, 'TMPDIR': str(work), 'RUST_MIN_STACK': '16777216',
           'ACE_LINUX_AV_RUNNER': str(bundle / 'mn-linux-av-runner'),
           'ACE_LINUX_TEXT_OBJECT': str(bundle / 'linux-text.o'),
           'ACE_LINUX_ELF_LINKER': str(bundle / 'elf-linker')}
    receipt = {'revision': revision, 'target': TARGET, 'host': host,
               'manifest_sha256': manifest_sha256, 'stage': stage,
               'resources': 'UNOBSERVED', 'passed': False}
    try:
        code, stdout, stderr, elapsed = invoke([bundle / 'elf-linker', '--version'], work, env, 10)
        if code or not stdout or stderr:
            raise ValueError(f'PREPARATION_REQUIRED: staged ELF linker is unusable ({code}): {stderr!r}')
        receipt['elf_linker'] = stdout.decode('utf-8', 'replace').splitlines()[0]
        receipt['tool_admission_seconds'] = elapsed
        if stage == 'language':
            lang = run_language(bundle, output, work, env, manifest,
                                case_filter=case_filter, backend_filter=backend_filter)
            receipt['language'] = lang
            receipt['passed'] = (lang['counts']['FAIL'] == 0 and lang['counts']['PASS'] > 0)
        else:
            if stage == 'repl' or (stage == 'tests' and has_repl and test_name is None):
                receipt['repl'] = run_repl(bundle, output, work, env)
            if stage == 'repl':
                receipt['passed'] = all(row['result'] == 'PASS' for row in receipt['repl'])
            elif stage == 'hello':
                receipt['hello'] = run_hello(bundle, output, work, env, manifest)
                receipt['passed'] = all(row['result'] == 'PASS' for row in receipt['hello'])
            else:
                rows, elapsed = discover(bundle, work, env, manifest)
                selected = [name for name in rows if test_name is None or test_name in name]
                if not selected:
                    raise ValueError('the Linux test filter selected no cases')
                receipt.update(discovery_seconds=elapsed, discovered=rows, selected=selected, tests=[])
                if stage == 'tests':
                    for index, name in enumerate(selected):
                        code, stdout, stderr, elapsed = invoke(
                            [bundle / 'ace-native-linux', '--exact', name, '--nocapture'], work, env, 90)
                        (output / f'{index:02}.stdout').write_bytes(stdout)
                        (output / f'{index:02}.stderr').write_bytes(stderr)
                        passed = code == 0 and b'1 passed; 0 failed; 0 ignored;' in stdout
                        receipt['tests'].append({'name': name, 'exit': code, 'wall_seconds': elapsed,
                                                 'result': 'PASS' if passed else 'FAIL'})
                receipt['passed'] = all(row['result'] == 'PASS'
                                        for row in receipt['tests'] + receipt.get('repl', []))
    finally:
        for child in list(work.iterdir()):
            if child.is_dir() and child.name.startswith('store-lang-'):
                shutil.rmtree(child, ignore_errors=True)
        receipt['work_leftovers'] = sorted(path.name for path in work.iterdir())
        if not receipt['work_leftovers']:
            work.rmdir()
        receipt['wall_seconds'] = time.monotonic() - started
        (output / 'result.json').write_text(json.dumps(receipt, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(receipt, indent=2))
    return 0 if receipt['passed'] else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--bundle', required=True, type=Path)
    parser.add_argument('--revision', required=True)
    parser.add_argument('--manifest-sha256', required=True)
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--stage', choices=('hello', 'discover', 'tests', 'repl', 'language'), default='tests')
    parser.add_argument('--test-name')
    parser.add_argument('--case', dest='case_filter')
    parser.add_argument('--backend', dest='backend_filter', choices=('av', 'ac-direct', 'a2r'))
    args = parser.parse_args()
    try:
        return run_bundle(args.bundle, args.revision, args.manifest_sha256, args.out,
                          stage=args.stage, test_name=args.test_name,
                          case_filter=args.case_filter, backend_filter=args.backend_filter)
    except (OSError, ValueError, KeyError, TypeError) as error:
        parser.exit(2, f'ace-linux: {error}\n')


if __name__ == '__main__':
    raise SystemExit(main())
