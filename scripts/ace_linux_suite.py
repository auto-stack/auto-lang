#!/usr/bin/env python3
"""Admit and run a prepared ACE Linux bundle using only native Linux processes."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import signal
import stat
import struct
import subprocess
import time
import tomllib

TARGET = 'x86_64-unknown-linux-musl'
SCHEMA = 'ace-linux-bundle/2'
LEGACY_SCHEMA = 'ace-linux-bundle/1'
NAMESPACE = r'(^|::)linux::'
EXPECTED_HELLO = b'Hello, world!\n'
BINARIES = ('ace-native-linux', 'mn-linux-av-runner', 'elf-linker')
REPL_BINARY = 'av-repl'
HELLO_FILES = ('hello.at', 'hello.abc', 'av-owner.txt', 'hello-ac.elf')
CONFIG = 'test-groups.toml'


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


def admit_bundle(bundle, revision, manifest_sha256):
    manifest_path = local_path(bundle / 'manifest.json')
    if not manifest_path.is_file() or sha256(manifest_path) != manifest_sha256:
        raise ValueError('PREPARATION_REQUIRED: missing or changed Linux bundle manifest')
    manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
    if (manifest['schema'] not in (SCHEMA, LEGACY_SCHEMA) or manifest['revision'] != revision
            or manifest['target'] != TARGET or manifest['profile'] != 'debug/test'):
        raise ValueError('PREPARATION_REQUIRED: Linux bundle revision/ABI/profile mismatch')
    files = manifest['files']
    runnable = (*BINARIES, REPL_BINARY) if manifest['schema'] == SCHEMA else BINARIES
    roots = {*runnable, *HELLO_FILES, 'linux-text.o', CONFIG, 'ace_linux_suite.py'}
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
    for name in runnable + tuple(name for name in roots if name.endswith('.elf')):
        path = bundle / name
        check_elf(path, static=name != 'elf-linker')
    check_elf(bundle / 'linux-text.o', relocatable=True)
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


def run_bundle(bundle, revision, manifest_sha256, output, *, stage, test_name=None):
    started = time.monotonic()
    host = check_platform()
    bundle = local_path(bundle)
    manifest = admit_bundle(bundle, revision, manifest_sha256)
    has_repl = manifest['schema'] == SCHEMA
    if stage == 'repl' and not has_repl:
        raise ValueError('PREPARATION_REQUIRED: REPL requires an ACE Linux bundle version 2')
    output = local_path(output)
    if not output.is_relative_to(bundle.parent) or output.is_relative_to(bundle) or output.exists():
        raise ValueError('output must be a fresh path in the bundle parent scope, outside the bundle')
    output.mkdir(parents=True)
    work = output / 'work'
    work.mkdir()
    for name in manifest['files']:
        if name in BINARIES or (has_repl and name == REPL_BINARY) or name.endswith('.elf'):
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
    parser.add_argument('--stage', choices=('hello', 'discover', 'tests', 'repl'), default='tests')
    parser.add_argument('--test-name')
    args = parser.parse_args()
    try:
        return run_bundle(args.bundle, args.revision, args.manifest_sha256, args.out,
                          stage=args.stage, test_name=args.test_name)
    except (OSError, ValueError, KeyError, TypeError) as error:
        parser.exit(2, f'ace-linux: {error}\n')


if __name__ == '__main__':
    raise SystemExit(main())
