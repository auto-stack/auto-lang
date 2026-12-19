#!/usr/bin/env python3
"""Admit and run a prepared ACE Linux bundle using only native Linux processes."""

import argparse
import base64
import glob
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
STDLIB_SCHEMA = 'ace-linux-bundle/4'
LEGACY_SCHEMA = 'ace-linux-bundle/1'
SUPPORTED_SCHEMAS = (LEGACY_SCHEMA, SCHEMA, LANGUAGE_SCHEMA, STDLIB_SCHEMA)
NAMESPACE = r'(^|::)linux::'
EXPECTED_HELLO = b'Hello, world!\n'
BINARIES = ('ace-native-linux', 'mn-linux-av-runner', 'elf-linker')
REPL_BINARY = 'av-repl'
AV_WORKER_BINARY = 'av-worker'
AV_WORKER_GNU_BINARY = 'av-worker-gnu'
LANGUAGE_PLAN = 'language-plan.json'
STDLIB_PLAN = 'stdlib-plan.json'
HELLO_FILES = ('hello.at', 'hello.abc', 'av-owner.txt', 'hello-ac.elf')
CONFIG = 'test-groups.toml'
# The probe stage vocabulary (`ac_mn.rs`: the RAW producer stage decides:
# text->parse, bind->resolve, verify->typecheck).
STAGE_MAP = {'text': 'parse', 'bind': 'resolve', 'type': 'typecheck'}
# The direct AC probe vocabulary (`ac_mn.rs`: the RAW producer stage decides:
# text->parse, bind->resolve, verify->typecheck). The AV and A2R oracles keep
# their producers' own stage names.
MN_STAGE_MAP = {**STAGE_MAP, 'verify': 'typecheck'}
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
    identity = {'system': host.system, 'architecture': host.machine, 'kernel': host.release,
                'os_release': Path('/etc/os-release').read_text(encoding='utf-8')}
    current = Path('/run/current-system')
    if current.exists():
        identity['generation'] = str(current.resolve(strict=True))
    return identity


def sha256(path):
    with path.open('rb') as source:
        return hashlib.file_digest(source, 'sha256').hexdigest()


def load_group(path):
    groups = tomllib.loads(path.read_text(encoding='utf-8'))['group']
    group, = (item for item in groups if item['name'] == 'ace-linux')
    if (group['workspace'] != '.'
            or group['args'] != ['-p', 'ace-native', '--test', 'linux']
            or group['expression'] != f'test(/{NAMESPACE}/)'):
        raise ValueError('bundle requires the declared ace-native Linux integration target')
    return group


def local_path(path):
    if not path.is_absolute() or path.resolve() != path:
        raise ValueError(f'expected an absolute path without symlink traversal: {path}')
    return path


def _unique_fields(pairs):
    obj = {}
    for name, value in pairs:
        if name in obj:
            raise ValueError(f'duplicate JSON field {name!r}')
        obj[name] = value
    return obj


def _read_document(path):
    document = json.loads(path.read_text(encoding='utf-8'), object_pairs_hook=_unique_fields)
    if not isinstance(document, dict):
        raise ValueError(f'expected JSON object in {path.name}')
    return document


def _relative_parts(name):
    if (not isinstance(name, str) or '\\' in name or ':' in name or '\0' in name
            or any(part in ('', '.', '..') for part in name.split('/'))):
        raise ValueError(f'invalid bundle file path: {name!r}')
    return name.split('/')


def _check_linux_c_contract(descriptor):
    manual = json.loads(base64.b64decode(descriptor['manifest_b64'], validate=True),
                        object_pairs_hook=_unique_fields)
    header = base64.b64decode(descriptor['source_b64'], validate=True).decode('utf-8')
    if (manual.get('provider') != descriptor['provider']
            or manual.get('target') != 'x86_64-unknown-linux-gnu'
            or manual.get('callconv') != 'sysv64'
            or not re.search(r'^// auto-ffi-c provider parity1093_c/\d+ target=x86_64-unknown-linux-gnu\s*$',
                             header, re.M)):
        raise ValueError('C provider header and manifest must agree on Linux x86-64 SysV')


def _check_provider(bundle, files, provider):
    shared = {'py': 'out/libpy_bridge.so', 'f0_text': 'out/libf0_text_provider.so',
              'parity1093_c': 'libparity1093_c.so'}
    if provider not in shared:
        raise ValueError(f'unsupported Linux provider: {provider!r}')
    root = f'providers/{provider}/'
    descriptor = root + provider + '.descriptor.json'
    library = root + shared[provider]
    required = [AV_WORKER_GNU_BINARY, descriptor, library]
    if provider != 'py':
        required.append(library.removesuffix('.so') + '.a')
    for path in required:
        if path not in files:
            raise ValueError(f'PREPARATION_REQUIRED: missing provider artifact {path}')
    identity = _read_document(bundle / descriptor)
    if (identity.get('provider') != provider or identity.get('dll') != Path(library).name
            or identity.get('artifact_sha256') != files[library]):
        raise ValueError(f'PREPARATION_REQUIRED: provider identity mismatch for {provider}')


def check_elf(path, *, relocatable=False, static=True):
    with path.open('rb') as stream:
        header = stream.read(64)
        if len(header) != 64 or header[:7] != b'\x7fELF\x02\x01\x01':
            raise ValueError(f'not a little-endian ELF64 artifact: {path.name}')
        kind, machine = struct.unpack_from('<HH', header, 16)
        allowed = {1} if relocatable else {2, 3}
        if path.suffix == '.so':
            allowed = {3}
        if machine != 62 or kind not in allowed:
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


def check_gnu_elf(path):
    """Inspect the language GNU 2.38 ABI from loadable segments, even without section headers."""
    import mmap

    check_elf(path, static=False)
    worker = path.name == AV_WORKER_GNU_BINARY
    if not worker and path.suffix != '.so':
        raise ValueError(f'unknown GNU artifact: {path.name}')

    def require(condition, message):
        if not condition:
            raise ValueError(f'GNU ELF {path.name}: {message}')

    # The worker includes debug symbols. Map only the pages the loader inspects.
    with path.open('rb') as stream, mmap.mmap(stream.fileno(), 0, access=mmap.ACCESS_READ) as data:
        entry, phoff = struct.unpack_from('<QQ', data, 24)
        size, count = struct.unpack_from('<HH', data, 54)
        require(size == 56 and 0 < count and 64 <= phoff and phoff + count * size <= len(data),
                'invalid program headers')
        loads, dynamic, interp = [], None, None
        for pos in range(phoff, phoff + count * size, size):
            kind, flags, off, addr, _, length, mem, _ = struct.unpack_from('<II6Q', data, pos)
            require(off + length <= len(data), 'truncated segment')
            if kind == 1:  # PT_LOAD
                require(length <= mem, 'invalid load size')
                loads.append((addr, off, length, flags))
            elif kind == 2:  # PT_DYNAMIC
                require(dynamic is None and length and length % 16 == 0, 'invalid dynamic table')
                dynamic = (addr, off, length)
            elif kind == 3:  # PT_INTERP
                loader = b'/lib64/ld-linux-x86-64.so.2\0'
                require(worker and interp is None and length == len(loader)
                        and data[off:off + length] == loader, 'unexpected interpreter')
                interp = loader[:-1].decode('ascii')
        require(not worker or interp, 'missing interpreter')
        require(not worker or entry and any(a <= entry < a + n and f & 1 for a, _, n, f in loads),
                'invalid worker entry point')

        def mapped(address, length):
            offsets = [o + address - a for a, o, n, _ in loads if a <= address and address + length <= a + n]
            require(len(offsets) == 1, 'unmapped or ambiguous dynamic data')
            return offsets[0]

        require(dynamic, 'missing dynamic table')
        addr, off, length = dynamic
        require(mapped(addr, length) == off, 'invalid dynamic table mapping')
        needed_offsets, tags = [], {}
        verneed, verneednum = 0x6ffffffe, 0x6fffffff
        for pos in range(off, off + length, 16):
            tag, value = struct.unpack_from('<QQ', data, pos)
            if tag == 0:
                break
            if tag == 1:  # DT_NEEDED
                needed_offsets.append(value)
            if tag in (5, 10, verneed, verneednum):
                require(tag not in tags, 'duplicate dynamic tag')
                tags[tag] = value
            require(tag not in (15, 29), 'unexpected RPATH or RUNPATH')
        else:
            raise ValueError(f'GNU ELF {path.name}: unterminated dynamic table')
        require(len(tags) == 4, 'missing string or version table')
        start = mapped(tags[5], tags[10])  # DT_STRTAB and DT_STRSZ

        def string(index):
            require(index < tags[10], 'invalid string offset')
            end = data.find(b'\0', start + index, start + tags[10])
            require(end > start + index, 'empty or unterminated string')
            return data[start + index:end].decode('ascii')

        needed = [string(index) for index in needed_offsets]
        allowed = {'libc.so.6', 'ld-linux-x86-64.so.2'}
        require(len(needed) == len(set(needed)) and 'libc.so.6' in needed
                and set(needed) <= allowed and (not worker or set(needed) == allowed),
                f'unexpected DT_NEEDED {needed}')
        # Walk Elf64_Verneed and Vernaux. Reading arbitrary GLIBC_* strings
        # instead would include unrelated debug data and ignore table corruption.
        base = tags[verneed]
        require(tags[verneednum] == len(needed), 'wrong version dependency count')
        versions, seen = set(), set()
        for i in range(tags[verneednum]):
            version, count, file, first, following = struct.unpack_from('<HHIII', data, mapped(base, 16))
            library = string(file)
            require(version == 1 and count and first >= 16 and library in needed and library not in seen,
                    'invalid version dependency')
            seen.add(library)
            aux = base + first
            for j in range(count):
                name, step = struct.unpack_from('<II', data, mapped(aux, 16) + 8)
                label = string(name)
                require(re.fullmatch(r'GLIBC_[0-9]+\.[0-9]+(?:\.[0-9]+)?', label),
                        f'unsupported version {label!r}')
                number = tuple(map(int, label.removeprefix('GLIBC_').split('.')))
                require(number <= (2, 38, 0), f'{label} exceeds GLIBC_2.38')
                versions.add(label)
                require(step == 0 if j == count - 1 else step >= 16, 'broken version chain')
                aux += step
            require(following == 0 if i == len(needed) - 1 else following >= 16, 'broken dependency chain')
            base += following
    return {'interpreter': interp, 'needed': needed, 'glibc_versions': sorted(versions)}


def _check_python_abi():
    import sys
    import sysconfig

    soabi = sysconfig.get_config_var('SOABI')
    library = sysconfig.get_config_var('LDLIBRARY')
    directory = sysconfig.get_config_var('LIBDIR')
    if (sys.implementation.name != 'cpython' or sys.version_info[:2] != (3, 14)
            or soabi != 'cpython-314-x86_64-linux-gnu' or library != 'libpython3.14.so'
            or not directory or not (Path(directory) / library).is_file()):
        raise ValueError(f'PREPARATION_REQUIRED: provider requires x86-64 CPython 3.14, '
                         f'found SOABI={soabi!r} LDLIBRARY={library!r}')


def admit_language_plan(bundle, manifest):
    plan_path = local_path(bundle / LANGUAGE_PLAN)
    if not plan_path.is_file():
        raise ValueError(f'PREPARATION_REQUIRED: missing {LANGUAGE_PLAN}')
    plan = _read_document(plan_path)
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
    if len(expected_keys) != len(set(expected_keys)):
        raise ValueError('PREPARATION_REQUIRED: duplicate expected cell in language corpus plan')
    missing = set(expected_keys) - set(actual_keys)
    extra = set(actual_keys) - set(expected_keys)
    if missing or extra:
        raise ValueError(f'PREPARATION_REQUIRED: language corpus grid mismatch: missing={missing} extra={extra}')
    if 'language_corpus' in manifest:
        summary = manifest['language_corpus']
        counts = {'selected_checks': len(rows),
                  'active_checks': sum(r['state'] == 'RUN' for r in rows),
                  'skipped_checks': sum(r['state'] == 'SKIP' for r in rows)}
        if any(type(summary.get(k)) is not int or summary[k] != v for k, v in counts.items()):
            raise ValueError('PREPARATION_REQUIRED: language corpus summary mismatch')
    providers = set()
    files = manifest['files']
    for row in rows:
        if (row['backend'] not in ('av', 'ac-direct', 'a2r')
                or row['state'] not in ('RUN', 'SKIP')
                or (row['state'] == 'SKIP') != (row.get('skip') is not None)):
            raise ValueError('PREPARATION_REQUIRED: invalid language backend, state or skip reason')
        if hashlib.sha256(row['source_text'].encode('utf-8')).hexdigest() != row['source_sha256']:
            raise ValueError(f"PREPARATION_REQUIRED: source SHA-256 drift for {row['case']}/{row['check']}")
        project = row.get('project')
        if project is not None:
            paths = [project['entry_path']]
            for extra in project['files']:
                if hashlib.sha256(extra['text'].encode('utf-8')).hexdigest() != extra['sha256']:
                    raise ValueError(f"PREPARATION_REQUIRED: project file SHA-256 drift for {extra['path']}")
                paths.append(extra['path'])
            for path in paths:
                _relative_parts(path)
            if len(set(paths)) != len(paths):
                raise ValueError(f"PREPARATION_REQUIRED: duplicate project path for {row['case']}/{row['check']}")
        im = row.get('import_module')
        if im is not None:
            if hashlib.sha256(im['text'].encode('utf-8')).hexdigest() != im['sha256']:
                raise ValueError(f"PREPARATION_REQUIRED: import_module SHA-256 drift for {row['case']}/{row['check']}")
        pyref = row.get('python_reference')
        if pyref is not None:
            if hashlib.sha256(pyref['text'].encode('utf-8')).hexdigest() != pyref['sha256']:
                raise ValueError(f"PREPARATION_REQUIRED: python_reference SHA-256 drift for {row['case']}/{row['check']}")
        if row['state'] != 'RUN':
            continue

        if row.get('foreign') is not None:
            providers.add(row['foreign']['provider'])
        prepared = row.get('prepared') or {}
        if row['backend'] in ('ac-direct', 'a2r') and prepared.get('status') == 'ready':
            artifact = prepared.get('artifact')
            if not artifact or artifact not in files:
                raise ValueError(f"PREPARATION_REQUIRED: missing artifact {artifact!r} for {row['case']}/{row['check']}")
            if files[artifact] != prepared.get('artifact_sha256'):
                raise ValueError(f'PREPARATION_REQUIRED: artifact hash drift for {artifact}')
            check_elf(bundle / artifact, static=True)
    for provider in providers:
        _check_provider(bundle, files, provider)
        if provider == 'parity1093_c' and manifest.get('tools', {}).get('host'):
            _check_linux_c_contract(_read_document(bundle / 'providers/parity1093_c/parity1093_c.descriptor.json'))
    return plan


def admit_bundle(bundle, revision, manifest_sha256):
    manifest_path = local_path(bundle / 'manifest.json')
    if not manifest_path.is_file() or sha256(manifest_path) != manifest_sha256:
        raise ValueError('PREPARATION_REQUIRED: missing or changed Linux bundle manifest')
    manifest = _read_document(manifest_path)
    if (manifest['schema'] not in SUPPORTED_SCHEMAS or manifest['revision'] != revision
            or manifest['target'] != TARGET or manifest['profile'] != 'debug/test'):
        raise ValueError('PREPARATION_REQUIRED: Linux bundle revision/ABI/profile mismatch')
    files = manifest['files']
    has_repl = manifest['schema'] in (SCHEMA, LANGUAGE_SCHEMA, STDLIB_SCHEMA)
    has_lang = manifest['schema'] in (LANGUAGE_SCHEMA, STDLIB_SCHEMA)
    has_stdlib = manifest['schema'] == STDLIB_SCHEMA
    runnable = list(BINARIES)
    if has_repl:
        runnable.append(REPL_BINARY)
    if has_lang:
        runnable.append(AV_WORKER_BINARY)
    roots = {*runnable, *HELLO_FILES, 'linux-text.o', CONFIG, 'ace_linux_suite.py'}
    if has_lang and LANGUAGE_PLAN in files:
        roots.add(LANGUAGE_PLAN)
    if has_stdlib:
        roots.add(STDLIB_PLAN)
    for backend, result in manifest['generated'].items():
        if backend in ('a2r', 'a2c') and result['status'] == 'ready':
            roots.add(f'hello-{backend}.elf')
    for name in roots:
        if name not in files:
            raise ValueError(f'PREPARATION_REQUIRED: missing manifest entry for {name}')
    for name, digest in files.items():
        parts = _relative_parts(name)
        if (name == 'manifest.json'
                or (len(parts) > 1 and parts[0] not in ('stdlib', 'providers'))):
            raise ValueError(f'invalid bundle file path: {name}')
        path = local_path(bundle / name)
        if not path.is_file() or path.stat().st_nlink != 1 or sha256(path) != digest:
            raise ValueError(f'PREPARATION_REQUIRED: missing or changed {name}')
    load_group(bundle / CONFIG)
    for name in tuple(runnable) + tuple(name for name in files if name.endswith('.elf')):
        path = bundle / name
        check_elf(path, static=name != 'elf-linker')
    check_elf(bundle / 'linux-text.o', relocatable=True)
    for name in files:
        if name == AV_WORKER_GNU_BINARY or name.endswith('.so'):
            if 'host' in manifest.get('tools', {}):
                check_gnu_elf(bundle / name)
            else:
                check_elf(bundle / name, static=False)
    if has_lang and LANGUAGE_PLAN in files:
        admit_language_plan(bundle, manifest)
    if has_stdlib:
        admit_stdlib_plan(bundle, manifest)
    for path in bundle.rglob('*'):
        if path.is_symlink():
            raise ValueError(f'unexpected bundle link: {path.name}')
        if path != manifest_path and not path.is_dir() and path.relative_to(bundle).as_posix() not in files:
            raise ValueError(f'unlisted bundle file: {path.name}')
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


def discover(bundle, work, env, manifest, output=None):
    code, stdout, stderr, elapsed = invoke(
        [bundle / 'ace-native-linux', '--list', '--format', 'terse'], work, env, 10)
    if output is not None:
        (output / 'discover.stdout').write_bytes(stdout)
        (output / 'discover.stderr').write_bytes(stderr)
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


def _av_corpus_stage(stage):
    """Mirror the AV Windows parent `ac_av.rs::map_diag_stage`.

    The AV worker's source-diagnostic stages have their own vocabulary; it is
    not the shared MIR `STAGE_MAP` used by the direct-AC/A2R oracles.  Unknown
    AV stages (notably `lower`) default to Verify in the Windows parent.
    """
    stage = stage or ''
    if stage in ('admission', 'frontend', 'parse', 'text'):
        return 'parse'
    if stage in ('resolve', 'bind'):
        return 'resolve'
    if stage == 'typecheck':
        return 'typecheck'
    if stage == 'run':
        return 'run'
    return 'verify'


def _mn_corpus_stage(stage, code):
    # `ac_mn.rs` `mapped_stage`: a raw `verify` cause stays Verify when its
    # code is a MIR rejection (`mir.*`); every other verify cause is the
    # probe's typecheck.
    stage = stage or ''
    if stage == 'verify' and (code or '').startswith('mir.'):
        return 'verify'
    return MN_STAGE_MAP.get(stage, stage)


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
        if 'kind' in want_msg:
            if want_msg['kind'] not in ('contains', 'exact') or not isinstance(want_msg.get('text'), str):
                return [*mismatches, 'invalid message oracle']
            want_msg = {want_msg['kind']: want_msg['text']}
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


def _diagnostic_source_bound(row, envelope):
    """The source hash a frontend diagnostic envelope must carry.

    The Windows parent (`ac_mn.rs`) binds the envelope to the file its `path`
    names, falling back to the entry file when the path names no project file;
    a single-file case is always its one source.
    """
    project = row.get('project')
    if project is None:
        return row['source_sha256']
    path = (envelope or {}).get('path') or project['entry_path']
    for extra in project['files']:
        if extra['path'] == path:
            return extra['sha256']
    return row['source_sha256']


LANG_TRAP_PREFIX = 'MN-LANG-TRAP '
LANG_RESULT_PREFIX = 'MN-LANG-RESULT '
LANG_EXIT_PREFIX = 'MN-LANG-EXIT '
LANG_TRAP_KINDS = (
    'mn.trap.list-index', 'mn.trap.int-overflow', 'mn.trap.div-by-zero', 'mn.trap.dyn-type',
    # Scalar TrapProbe reasons from `typed_entry::trap_label` (the Windows
    # parent's `scalar_trap` accepts these six arithmetic trap names).
    'mn.trap.div-overflow', 'mn.trap.add-overflow', 'mn.trap.sub-overflow',
    'mn.trap.mul-overflow', 'mn.trap.neg-overflow',
    'mn.trap.object-missing', 'mn.trap.object-cycle', 'mn.trap.object-duplicate',
    'mn.trap.global-moved', 'mn.trap.variant-arm', 'mn.trap.resource',
)


def _language_transport(exit_code, stderr_bytes, lang_nonce_hex):
    """Port of the native parent's run-stage transport readers
    (`config::language_run_trap`, `language_run_result`,
    `strip_lang_transport_lines`): an authenticated runtime trap line pairs
    with exit 70, a result frame with exit 0; both carry THIS link's nonce so
    guest output cannot forge either, and both are stripped from guest stderr.

    Returns `(trap_code | None, (channel, text) | None, guest_stderr_bytes)`.
    """
    if not lang_nonce_hex:
        return None, None, stderr_bytes
    trap_prefix = f'{LANG_TRAP_PREFIX}{lang_nonce_hex} '
    result_prefix = f'{LANG_RESULT_PREFIX}{lang_nonce_hex} '
    trap = None
    result = None
    # The native readers return "no observation" for the WHOLE stream once a
    # bad line is seen (`return None` / `?`); they never rescan past it.
    trap_broken = False
    result_broken = False
    guest = bytearray()
    # Line framing follows the native reader (split on LF only, keep ends).
    chunks = []
    start = 0
    for index, byte in enumerate(stderr_bytes):
        if byte == 10:
            chunks.append(stderr_bytes[start:index + 1])
            start = index + 1
    chunks.append(stderr_bytes[start:])
    for chunk in chunks:
        try:
            line = chunk.decode('utf-8')
        except UnicodeDecodeError:
            guest.extend(chunk)
            continue
        # `str::trim_ascii_end` in the native readers: every trailing ASCII
        # whitespace byte (space, tab, CR, LF, VT, FF).
        body = line.rstrip(''.join(chr(code) for code in (9, 10, 11, 12, 13, 32)))
        if body.startswith(trap_prefix):
            kind = body[len(trap_prefix):]
            if kind not in LANG_TRAP_KINDS or trap is not None:
                trap_broken = True
            else:
                trap = kind
            continue
        if body.startswith(result_prefix):
            rest = body[len(result_prefix):]
            channel, sep, hex_text = rest.partition(' ')
            # as the native reader: `split_once(' ')`, a `text|object` channel,
            # whole bytes and `to_digit(16)` digits (either case)
            if (not sep or channel not in ('text', 'object') or len(hex_text) % 2
                    or set(hex_text) - set('0123456789abcdefABCDEF')):
                result_broken = True
            elif result is not None or result_broken:
                result_broken = True
            else:
                # the native reader voids the frame when its bytes are not UTF-8
                try:
                    result = (channel, bytes.fromhex(hex_text).decode('utf-8', 'strict'))
                except UnicodeDecodeError:
                    result_broken = True
            continue
        guest.extend(chunk)
    if exit_code == 70 and trap is not None and not trap_broken:
        return trap, None, bytes(guest)
    if exit_code == 0 and result is not None and not result_broken:
        return None, result, bytes(guest)
    return None, None, bytes(guest)


def _language_wide_exit(exit_code, stderr_bytes, lang_nonce_hex):
    """Extract an authenticated `MN-LANG-EXIT <16-hex-nonce> <8-hex-u32>` line
    from stderr (if present), verify it matches the 8-bit POSIX exit code, and
    strip the transport line from guest stderr.
    Returns `(wide_exit | None, kernel_mismatch | None, guest_stderr_bytes)`.
    """
    if not lang_nonce_hex:
        return None, None, stderr_bytes
    exit_prefix = f'{LANG_EXIT_PREFIX}{lang_nonce_hex} '
    wide_exit = None
    broken = False
    guest = bytearray()
    chunks = []
    start = 0
    for index, byte in enumerate(stderr_bytes):
        if byte == 10:
            chunks.append(stderr_bytes[start:index + 1])
            start = index + 1
    chunks.append(stderr_bytes[start:])
    for chunk in chunks:
        try:
            line = chunk.decode('utf-8')
        except UnicodeDecodeError:
            guest.extend(chunk)
            continue
        body = line.rstrip(''.join(chr(code) for code in (9, 10, 11, 12, 13, 32)))
        if body.startswith(exit_prefix):
            hex_code = body[len(exit_prefix):]
            if (len(hex_code) != 8 or set(hex_code) - set('0123456789abcdef')
                    or wide_exit is not None or broken):
                broken = True
            else:
                wide_exit = int.from_bytes(bytes.fromhex(hex_code), 'big', signed=True)
            continue
        guest.extend(chunk)
    if wide_exit is None or broken:
        return None, None, bytes(guest)
    if (wide_exit & 0xff) != exit_code:
        return None, f'wide-exit mismatch: frame {wide_exit} (low byte {wide_exit & 0xff}) vs posix exit {exit_code}', bytes(guest)
    return wide_exit, None, bytes(guest)


def _check_nodes_oracle(want_nodes, observed):
    """PLAN-1095 node CPU oracle, judged as the Windows parents do: each declared
    `name -> [view texts]` must find the observed node of that name whose view
    text values match exactly (order-sensitive)."""
    mismatches = []
    for want_name, want_texts in want_nodes or []:
        node = next((n for n in observed if n.get('name') == want_name), None)
        texts = [t.get('value') for t in ((node or {}).get('view') or {}).get('texts') or []]
        if node is None or texts != list(want_texts):
            mismatches.append(f'nodes texts mismatch: expected {want_name}: {list(want_texts)!r}, '
                              f'actual {want_name}: '
                              f'{texts if node is not None else ["<missing>"]!r}')
    return mismatches


def _gnu_runtime_env(env, *, preload_py=False):
    import sys
    import sysconfig

    candidates = ['/lib64/ld-linux-x86-64.so.2', *sorted(glob.glob('/nix/store/*glibc*/lib/ld-linux-x86-64.so.2'))]
    ld_so = next((p for p in candidates if os.path.exists(p)), None)
    if not ld_so:
        raise ValueError('cannot locate ld-linux-x86-64.so.2 on Linux host')
    lib_dirs = [str(Path(ld_so).parent)]
    for gdir in sorted(glob.glob('/nix/store/*gcc*-lib/lib')):
        if os.path.isdir(gdir) and gdir not in lib_dirs:
            lib_dirs.append(gdir)
    py_libdir = sysconfig.get_config_var('LIBDIR')
    py_ldlib = sysconfig.get_config_var('LDLIBRARY')
    if py_libdir and os.path.isdir(py_libdir) and py_libdir not in lib_dirs:
        lib_dirs.append(py_libdir)
    run_env = dict(env)
    if preload_py:
        if not py_libdir or not py_ldlib or not (Path(py_libdir) / py_ldlib).is_file():
            raise ValueError('PREPARATION_REQUIRED: missing libpython for the active Python provider')
        run_env['LD_PRELOAD'] = str(Path(py_libdir) / py_ldlib)
        run_env['PYTHONHOME'] = sys.prefix
    return ld_so, ':'.join(lib_dirs), run_env


def _f32_ulp_distance(a_str, b_str):
    import math
    import struct

    try:
        a = float(a_str)
        b = float(b_str)
    except ValueError:
        return None
    if not (math.isfinite(a) and math.isfinite(b)):
        return None
    try:
        ia = struct.unpack('>i', struct.pack('>f', a))[0]
        ib = struct.unpack('>i', struct.pack('>f', b))[0]
    except OverflowError:
        return None
    oa = (0x80000000 - ia) if ia < 0 else ia
    ob = (0x80000000 - ib) if ib < 0 else ib
    return abs(oa - ob)


def _check_python_reference_stdout(raw_stdout, want_out, ref_spec, work, env, tag, observation):
    import sys

    pyref_dir = work / f'pyref-{tag}'
    pyref_dir.mkdir(parents=True, exist_ok=True)
    ref_file = pyref_dir / Path(ref_spec['path']).name
    ref_file.write_text(ref_spec['text'], encoding='utf-8')
    ref_env = {**env, 'TORCHINDUCTOR_CACHE_DIR': str(pyref_dir / 'torchinductor')}
    rc, ref_stdout, ref_stderr, _ = invoke(
        [sys.executable, '-I', '-B', str(ref_file), ref_spec['case_arg']],
        pyref_dir, ref_env, 45,
    )
    observation['python_reference'] = {
        'exit': rc,
        'stdout_b64': base64.b64encode(ref_stdout).decode('ascii'),
        'stderr_b64': base64.b64encode(ref_stderr).decode('ascii'),
    }
    if rc != 0:
        return [f'python reference failed ({rc}): {ref_stderr.decode("utf-8", "replace")[:300]}']
    mismatches = []
    if raw_stdout != ref_stdout:
        mismatches.append(f'stdout mismatch vs live python reference: expected {ref_stdout!r}, actual {raw_stdout!r}')
    ref_lines = ref_stdout.decode('utf-8', 'replace').splitlines()
    want_lines = want_out.decode('utf-8', 'replace').splitlines()
    if len(ref_lines) != len(want_lines):
        mismatches.append(f'oracle line count mismatch vs live python reference: expected {len(want_lines)}, actual {len(ref_lines)}')
    else:
        for idx, (rl, wl) in enumerate(zip(ref_lines, want_lines), 1):
            if rl == wl:
                continue
            ulp = _f32_ulp_distance(rl, wl)
            if ulp is None or ulp > 1:
                mismatches.append(f'oracle drift line {idx} beyond 1-ULP f32 bound: expected {wl!r}, reference {rl!r} (ulp={ulp})')
    return mismatches


def judge_language_av(row, bundle, output, work, env, tag, *, native_gnu=False):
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
    foreign = row.get('foreign')
    if foreign is not None:
        req['foreign'] = {
            'kind': foreign['kind'],
            'provider': foreign['provider'],
            'artifact_root': str(bundle / 'providers' / foreign['provider']),
        }
    im = row.get('import_module')
    if im is not None:
        imp_dir = work / f'import-{tag}'
        imp_dir.mkdir(parents=True, exist_ok=True)
        (imp_dir / Path(im['path']).name).write_text(im['text'], encoding='utf-8')
        req['import_module'] = {
            'path': im['path'],
            'dir': str(imp_dir),
        }
    project = row.get('project')
    if project is not None:
        req['project'] = {
            'entry_path': project['entry_path'],
            'files': [{'path': extra['path'],
                       'source_b64': base64.b64encode(extra['text'].encode('utf-8')).decode('ascii')}
                      for extra in project['files']],
        }
    req['request_hash'] = hashlib.sha256(
        json.dumps(req, sort_keys=True, separators=(',', ':')).encode('utf-8')
    ).hexdigest()
    if foreign is not None and not native_gnu:
        ld_so, lib_path, run_env = _gnu_runtime_env(env, preload_py=(foreign.get('provider') == 'py'))
        run_env['TORCHINDUCTOR_CACHE_DIR'] = str(store / 'torchinductor')
        argv = [ld_so, '--library-path', lib_path, str(bundle / AV_WORKER_GNU_BINARY), 'case-serve']
    else:
        run_env = env
        argv = [bundle / AV_WORKER_BINARY, 'case-serve']
    code, stdout, stderr, elapsed = invoke(
        argv, work, run_env, 45 if foreign is not None else 10,
        input_bytes=(json.dumps(req) + '\n').encode('utf-8'),
    )
    observation = {'exit': code, 'request': req}
    (output / f'{tag}.worker.stderr').write_bytes(stderr)
    mismatches = []
    if code != 0:
        (output / f'{tag}.stdout').write_bytes(stdout)
        (output / f'{tag}.stderr').write_bytes(stderr)
        return {**observation, 'result': 'FAIL', 'wall_seconds': elapsed,
                'mismatches': [f'av-worker exited {code}: {stderr.decode("utf-8", "replace")[:300]}']}
    try:
        resp = json.loads(stdout, object_pairs_hook=_unique_fields)
    except ValueError as error:
        (output / f'{tag}.worker.stdout').write_bytes(stdout)
        return {**observation, 'result': 'FAIL', 'wall_seconds': elapsed,
                'mismatches': [f'invalid av-worker response: {error}']}
    observation['response'] = resp
    if (resp.get('schema') != 'avworker/1' or resp.get('nonce') != nonce
            or resp.get('request_hash') != req['request_hash']):
        return {**observation, 'result': 'FAIL', 'wall_seconds': elapsed,
                'mismatches': ['av-worker envelope echo mismatch']}
    ok = resp.get('ok') or {}
    expected_av_ver = (
        'av.collections/1'
        if row['recipe'] == 'ac-av/collections-source-run-v1'
        else 'av.closures/1'
    )
    if ok.get('recipe') != row['recipe'] or ok.get('av_core_version') != expected_av_ver:
        return {**observation, 'result': 'FAIL', 'wall_seconds': elapsed,
                'mismatches': [f'av-worker identity mismatch: {ok.get("recipe")} / {ok.get("av_core_version")}']}
    if not isinstance(ok.get('steps'), list) or len(ok['steps']) != 1:
        return {**observation, 'result': 'FAIL', 'wall_seconds': elapsed,
                'mismatches': ['expected exactly one av-worker step']}
    step = ok['steps'][0]
    console = step.get('console') or {}
    raw_stdout = base64.b64decode(console.get('stdout_b64', ''))
    raw_stderr = base64.b64decode(console.get('stderr_b64', ''))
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
            if expect.get('av_channel') == 'unit' and step.get('value') is not None:
                mismatches.append('unit channel carried a value')
            if expect.get('av_channel') == 'value' and step.get('value') is None:
                mismatches.append('missing value channel payload')
            if expect.get('trace') is not None and ''.join(step.get('trace') or []) != expect['trace']['text']:
                mismatches.append(f'trace mismatch: got {step.get("trace")!r}')
            if expect.get('result') is not None:
                want_res = expect['result']
                want_text = want_res['text'] if isinstance(want_res, dict) else want_res
                if step.get('value_text') != want_text:
                    mismatches.append(f'result mismatch: expected {want_text!r}, actual {step.get("value_text")!r}')
            want_out = (expect['stdout']['text'].encode('utf-8') if expect.get('stdout') else b'')
            want_err = (expect['stderr']['text'].encode('utf-8') if expect.get('stderr') else b'')
            if row.get('python_reference') is not None:
                mismatches.extend(_check_python_reference_stdout(
                    raw_stdout, want_out, row['python_reference'], work, env, tag, observation,
                ))
            elif raw_stdout != want_out:
                mismatches.append(f'stdout mismatch: expected {want_out!r}, actual {raw_stdout!r}')
            if raw_stderr != want_err:
                mismatches.append(f'stderr mismatch: expected {want_err!r}, actual {raw_stderr!r}')
            mismatches.extend(_check_nodes_oracle(expect.get('nodes'), step.get('nodes') or []))
    elif step.get('outcome') == 'trap':
        # The Windows parent judges a runtime trap on the step's own `trap`
        # kind at the run stage (`ac_av.rs` outcome "trap").
        mismatches.extend(_check_diagnostic_oracle(comp, 'run', step.get('trap'), step.get('trap')))
    else:
        if step.get('outcome') != 'diag' or not step.get('diag'):
            mismatches.append(f'expected diagnostic {comp.get("stage")}/{comp.get("code")}, actual outcome={step.get("outcome")!r}')
        else:
            diag = step['diag']
            mismatches.extend(_check_diagnostic_oracle(
                comp, _av_corpus_stage(diag.get('stage')), diag.get('code'), diag.get('message')))
    if comp['kind'] == 'error':
        for stream, actual in [('stdout', raw_stdout), ('stderr', raw_stderr)]:
            if expect.get(stream) is not None and actual != expect[stream]['text'].encode('utf-8'):
                mismatches.append(f'{stream} mismatch on expected error: got {actual!r}')
    if row.get('error_kind'):
        got_kind = (step.get('language_error') or {}).get('kind')
        if got_kind != row['error_kind']:
            mismatches.append(f'error_kind mismatch: expected {row["error_kind"]!r}, actual {got_kind!r}')
    if row.get('error_span'):
        got_span = (step.get('language_error') or {}).get('span') or step.get('source_span')
        want_start, want_end = row['error_span']
        if not got_span or got_span.get('start') != want_start or got_span.get('end') != want_end:
            mismatches.append(f'error_span mismatch: expected {want_start}..{want_end}, actual {got_span!r}')
    return {
        **observation,
        'result': 'PASS' if not mismatches else 'FAIL',
        'wall_seconds': elapsed,
        'outcome': step.get('outcome'),
        'value': step.get('value'),
        'channel': step.get('channel'),
        'trap': step.get('trap') if step.get('outcome') == 'trap' else None,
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
        (output / f'{tag}.raw.stderr').write_bytes(stderr)
        # A real scalar TrapProbe ELF authenticates its reason-bearing
        # `MN-LANG-TRAP` line with this link nonce.  Pass it for every ready
        # AC artifact that has one (not only lang_error/sched arms); the
        # reader remains prefix+nonce authenticated and leaves other streams
        # untouched.
        nonce_hex = prepared.get('lang_nonce_hex')
        lang_err_msg = _language_run_error(
            code, stderr,
            nonce_hex if (prepared.get('lang_error') or prepared.get('arm') == 'sched') else None)
        trap, result_frame, stderr = _language_transport(code, stderr, nonce_hex)
        wide_exit, wide_exit_err, stderr = _language_wide_exit(code, stderr, nonce_hex)
        if wide_exit_err is not None:
            mismatches.append(wide_exit_err)
        observed_nodes = []
        if expect.get('nodes'):
            # the same 979 producer the Windows parent runs on the exact source,
            # served by the bundled worker
            ncode, nstdout, nstderr, _ = invoke(
                [bundle / AV_WORKER_BINARY, 'node-observe'], work, env, 10,
                input_bytes=json.dumps({
                    'source_b64': base64.b64encode(row['source_text'].encode('utf-8')).decode('ascii'),
                    'source_path': row['virtual_path'],
                }).encode('utf-8'))
            observed_nodes = None
            if ncode == 0:
                report = json.loads(nstdout.decode('utf-8'))
                if report.get('schema') == 'avworker/1' and report.get('op') == 'node-observe':
                    observed_nodes = report.get('nodes') or []
            if observed_nodes is None:
                mismatches.append(f'av-worker node-observe gave no node report (exit {ncode}): '
                                  f'{nstderr.decode("utf-8", "replace")[:300]}')
        (output / f'{tag}.stdout').write_bytes(stdout)
        (output / f'{tag}.stderr').write_bytes(stderr)
        observation = {'exit': wide_exit if wide_exit is not None else code,
                       'posix_exit': code,
                       'wall_seconds': elapsed, 'arm': prepared.get('arm'),
                       'artifact': prepared['artifact'], 'trap': trap,
                       'result_channel': result_frame[0] if result_frame else None,
                       'stdout_bytes': len(stdout), 'stderr_bytes': len(stderr),
                       'nodes': observed_nodes or None}
        if lang_err_msg is not None and comp['kind'] == 'error':
            mismatches.extend(_check_diagnostic_oracle(comp, 'run', 'lang.error', lang_err_msg))
        elif lang_err_msg is not None:
            # a success-expecting row that died of an uncaught language error
            # is a failure, never a vacuous PASS
            mismatches.append(f'unexpected lang.error: {lang_err_msg}')
        elif trap is not None and comp['kind'] == 'error':
            # PLAN-1164 (D-1144-04): an authenticated native runtime trap is a
            # run-stage `mn.trap.*` diagnosis, the same verdict as the Windows parent.
            mismatches.extend(_check_diagnostic_oracle(
                comp, 'run', trap, f'native language runtime trap ({trap})'))
        elif trap is not None:
            mismatches.append(f'unexpected runtime trap: {trap}')
        elif comp['kind'] == 'success':
            if expect.get('av_channel') is not None:
                if code != 0:
                    mismatches.append(f'exit mismatch: expected 0, actual {code!r}')
                if (result_frame or (None,))[0] != expect['av_channel']:
                    mismatches.append(f'channel mismatch: expected {expect["av_channel"]!r}, '
                                      f'actual {(result_frame or (None,))[0]!r}')
                if expect.get('result') is not None:
                    want_res = expect['result']
                    want_text = want_res['text'] if isinstance(want_res, dict) else want_res
                    if (result_frame or (None, None))[1] != want_text:
                        mismatches.append(f'result mismatch: expected {want_text!r}, '
                                          f'actual {(result_frame or (None, None))[1]!r}')
            elif expect['exit'] is not None:
                actual_exit = wide_exit if wide_exit is not None else code
                if result_frame is not None:
                    mismatches.append('channel mismatch: expected scalar exit '
                                      '(no text/object result frame), '
                                      f'actual {result_frame[0]}')
                elif actual_exit != expect['exit']:
                    mismatches.append(f'exit mismatch: expected {expect["exit"]!r}, actual {actual_exit!r}')
            if expect.get('stdout') is not None:
                want_out = expect['stdout']['text'].encode('utf-8')
                if stdout != want_out:
                    mismatches.append(f'stdout mismatch: expected {want_out!r}, actual {stdout!r}')
            if expect.get('stderr') is not None:
                want_err = expect['stderr']['text'].encode('utf-8')
                if stderr != want_err:
                    mismatches.append(f'stderr mismatch: expected {want_err!r}, actual {stderr!r}')
            if observed_nodes is not None:
                mismatches.extend(_check_nodes_oracle(expect.get('nodes'), observed_nodes))
        else:
            mismatches.append(f'expected diagnostic {comp.get("stage")}/{comp.get("code")}, actual exit={code}')
        return {**observation, 'result': 'PASS' if not mismatches else 'FAIL',
                'mismatches': mismatches}
    if prepared['status'] == 'diagnosed':
        se = prepared.get('source_error')
        if not se or se.get('schema') != 'mn.source-diagnostic/1':
            mismatches.append(f'missing mn.source-diagnostic/1 envelope: {prepared.get("code")}')
        elif se.get('source_sha256') != _diagnostic_source_bound(row, se):
            mismatches.append('mn.source-diagnostic/1 source_sha256 mismatch')
        elif comp['kind'] != 'error':
            mismatches.append(f'unexpected frontend diagnosis: {prepared.get("message")}')
        else:
            causes = se.get('causes') or []
            primary = causes[se.get('primary', 0)] if causes else {}
            mismatches.extend(_check_diagnostic_oracle(
                comp, _mn_corpus_stage(primary.get('stage'), primary.get('code')),
                primary.get('code'), primary.get('message')))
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


def _a2r_backend_outcome(stage_tag, detail):
    """Mirror `ac_a2r_lang.rs::backend_outcome` for structured lowering/compile refusals."""
    code = None
    idx = (detail or '').find('a2x.')
    if idx != -1:
        rest = detail[idx:]
        end = len(rest)
        for i, ch in enumerate(rest):
            if not (ch.isalnum() or ch in '._-'):
                end = i
                break
        cand = rest[:end].rstrip('.')
        if len(cand) > 4:
            code = cand
    if stage_tag == 'lowering':
        return 'backend', code or 'a2x.lowering'
    if stage_tag == 'compile':
        return 'backend', 'a2x.generated-rust'
    if stage_tag == 'frontend':
        return 'verify', code or 'a2x.frontend'
    return 'backend', 'a2x.tool'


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
        elif comp['kind'] == 'error' and code != 0:
            detail = f'stage=run: exit {code}: stdout={got_out!r} stderr={got_err!r}'
            mismatches.extend(_check_diagnostic_oracle(comp, 'run', 'a2x.program-exit', detail))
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
        elif diag.get('source_sha256') != _diagnostic_source_bound(row, diag):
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
    stage_tag = prepared.get('stage') or ''
    detail = prepared.get('detail') or ''
    if comp.get('kind') == 'error' and stage_tag not in ('link', 'tool'):
        obs_stage, obs_code = _a2r_backend_outcome(stage_tag, detail)
        mismatches = _check_diagnostic_oracle(comp, obs_stage, obs_code, detail)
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
        'mismatches': [f'build_error ({stage_tag}): {detail}'],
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


def admit_stdlib_plan(bundle, manifest):
    plan_path = local_path(bundle / STDLIB_PLAN)
    if not plan_path.is_file():
        raise ValueError(f'PREPARATION_REQUIRED: missing {STDLIB_PLAN}')
    plan = _read_document(plan_path)
    if plan.get('schema') != 'ace-linux-stdlib-plan/1':
        raise ValueError('PREPARATION_REQUIRED: unsupported stdlib plan schema')
    rows = plan.get('rows')
    if not isinstance(rows, list) or not rows:
        raise ValueError('PREPARATION_REQUIRED: empty stdlib plan')
    summary = manifest.get('stdlib')
    if not isinstance(summary, dict):
        raise ValueError('PREPARATION_REQUIRED: missing stdlib preparation summary')
    for field in ('total_rows', 'ready_rows', 'error_rows'):
        if type(summary.get(field)) is not int or summary[field] < 0:
            raise ValueError(f'PREPARATION_REQUIRED: invalid stdlib summary {field}')
    if len(rows) != summary['total_rows']:
        raise ValueError(
            f"PREPARATION_REQUIRED: stdlib plan row count {len(rows)} "
            f"does not match prepared total_rows {summary['total_rows']}")
    keys = [(row.get('id'), row.get('backend')) for row in rows]
    if len(keys) != len(set(keys)):
        raise ValueError('PREPARATION_REQUIRED: duplicate stdlib plan row')
    ready = sum(1 for row in rows if row.get('status') == 'ready')
    errors = sum(1 for row in rows if row.get('status') != 'ready')
    if ready != summary['ready_rows'] or errors != summary['error_rows']:
        raise ValueError(
            'PREPARATION_REQUIRED: stdlib plan ready/error counts do not match '
            'the prepared summary')
    files = manifest['files']
    for row in rows:
        if hashlib.sha256(row['source_text'].encode('utf-8')).hexdigest() != row['source_sha256']:
            raise ValueError(f"PREPARATION_REQUIRED: source SHA-256 drift for {row['id']}/{row['backend']}")
        if (not re.fullmatch(r'[\w.-]+', row['id'])
                or row['backend'] not in ('av', 'ac-direct', 'a2r', 'a2py', 'a2c')):
            raise ValueError('PREPARATION_REQUIRED: invalid stdlib id or backend')
        peer = row.get('peer')
        if peer is not None and (not isinstance(peer, dict) or peer.get('kind') not in
                                 ('http_canned', 'http_chunked', 'tcp_echo', 'sse_stream', 'ws_echo', 'redis_mock')):
            raise ValueError('PREPARATION_REQUIRED: invalid stdlib peer')
        if 'AUTO_TEST_PORT' in row['source_text'] and peer is None:
            raise ValueError('PREPARATION_REQUIRED: missing stdlib peer for AUTO_TEST_PORT')
        if row['status'] != 'ready':
            continue
        artifact = row.get('artifact')
        if row['backend'] in ('ac-direct', 'a2r', 'a2c', 'a2py'):
            if not artifact or artifact not in files:
                raise ValueError(f"PREPARATION_REQUIRED: missing artifact for {row['id']}/{row['backend']}")
            suffix = '.py' if row['backend'] == 'a2py' else '.elf'
            if not artifact.startswith('stdlib/') or not artifact.endswith(suffix):
                raise ValueError(f'PREPARATION_REQUIRED: invalid stdlib artifact {artifact!r}')
            if row['backend'] in ('ac-direct', 'a2r', 'a2c'):
                check_elf(bundle / artifact)
    return plan


def _start_loopback_peer(peer_spec):
    import socket
    import sys
    import threading

    kind = peer_spec.get('kind', '')
    evidence = {'kind': kind, 'connections': 0, 'requests': []}
    srv = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    srv.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    srv.bind(('127.0.0.1', 0))
    srv.listen(8)
    port = srv.getsockname()[1]
    stop_flag = threading.Event()
    srv.settimeout(0.2)

    def serve():
        while not stop_flag.is_set():
            try:
                conn, _ = srv.accept()
            except socket.timeout:
                continue
            except OSError:
                break
            evidence['connections'] += 1
            with conn:
                conn.settimeout(2.0)
                if kind == 'tcp_echo':
                    while True:
                        data = conn.recv(4096)
                        if not data:
                            break
                        conn.sendall(data)
                elif kind == 'http_canned':
                    buf = b''
                    while b'\r\n\r\n' not in buf:
                        chunk = conn.recv(4096)
                        if not chunk:
                            break
                        buf += chunk
                    if b'\r\n\r\n' not in buf:
                        continue
                    body = peer_spec.get('body', 'hello').encode('utf-8')
                    status = peer_spec.get('status', '200 OK')
                    resp = (f'HTTP/1.1 {status}\r\nContent-Length: {len(body)}\r\n'
                            f'Connection: close\r\n\r\n').encode('ascii') + body
                    conn.sendall(resp)
                    evidence['requests'].append({
                        'request_line': buf.split(b'\r\n', 1)[0].decode('latin-1'),
                        'status': status, 'body': body.decode('utf-8'),
                    })
                elif kind == 'http_chunked':
                    buf = b''
                    while b'\r\n\r\n' not in buf:
                        chunk = conn.recv(4096)
                        if not chunk:
                            break
                        buf += chunk
                    resp = (b'HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n'
                            b'5\r\nhello\r\n6\r\n world\r\n0\r\n\r\n')
                    conn.sendall(resp)
                elif kind == 'sse_stream':
                    buf = b''
                    while b'\r\n\r\n' not in buf:
                        chunk = conn.recv(4096)
                        if not chunk:
                            break
                        buf += chunk
                    resp = (b'HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n'
                            b'Connection: close\r\n\r\n'
                            b'event: tick\ndata: one\n\n'
                            b'data: two\n\n')
                    conn.sendall(resp)
                elif kind == 'ws_echo':
                    buf = b''
                    while b'\r\n\r\n' not in buf:
                        chunk = conn.recv(4096)
                        if not chunk:
                            break
                        buf += chunk
                    key = ''
                    for line in buf.decode('latin-1').split('\r\n'):
                        if line.lower().startswith('sec-websocket-key:'):
                            key = line.split(':', 1)[1].strip()
                    accept = base64.b64encode(
                        hashlib.sha1((key + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').encode('ascii')).digest()
                    ).decode('ascii')
                    conn.sendall(
                        f'HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n'
                        f'Connection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n'.encode('ascii')
                    )
                    hdr = conn.recv(2)
                    if len(hdr) == 2:
                        masked = (hdr[1] & 0x80) != 0
                        plen = hdr[1] & 0x7F
                        mask = conn.recv(4) if masked else b''
                        payload = bytearray(conn.recv(plen))
                        if masked:
                            for i in range(len(payload)):
                                payload[i] ^= mask[i % 4]
                        conn.sendall(bytes([0x81, len(payload)]) + bytes(payload))
                elif kind == 'redis_mock':
                    store = {}
                    buf = b''
                    def _read_line():
                        nonlocal buf
                        while b'\r\n' not in buf:
                            c = conn.recv(4096)
                            if not c:
                                return None
                            buf += c
                        idx = buf.index(b'\r\n')
                        line = buf[:idx]
                        buf = buf[idx + 2:]
                        return line
                    def _read_exact(n):
                        nonlocal buf
                        while len(buf) < n:
                            c = conn.recv(4096)
                            if not c:
                                return None
                            buf += c
                        out = buf[:n]
                        buf = buf[n:]
                        return out
                    try:
                        while True:
                            hdr = _read_line()
                            if not hdr or not hdr.startswith(b'*'):
                                break
                            argc = int(hdr[1:])
                            args = []
                            for _ in range(argc):
                                lh = _read_line()
                                if not lh or not lh.startswith(b'$'):
                                    break
                                blen = int(lh[1:])
                                val = _read_exact(blen)
                                _ = _read_exact(2)
                                if val is None:
                                    break
                                args.append(val)
                            if len(args) != argc or not args:
                                break
                            cmd = args[0].upper()
                            if cmd == b'PING':
                                conn.sendall(b'+PONG\r\n')
                            elif cmd == b'SET' and len(args) >= 3:
                                store[args[1]] = args[2]
                                conn.sendall(b'+OK\r\n')
                            elif cmd == b'GET' and len(args) >= 2:
                                v = store.get(args[1])
                                if v is None:
                                    conn.sendall(b'$-1\r\n')
                                else:
                                    conn.sendall(f'${len(v)}\r\n'.encode('ascii') + v + b'\r\n')
                            elif cmd == b'DEL' and len(args) >= 2:
                                n = 1 if args[1] in store else 0
                                store.pop(args[1], None)
                                conn.sendall(f':{n}\r\n'.encode('ascii'))
                            else:
                                conn.sendall(b'-ERR unknown\r\n')
                    except (ConnectionResetError, BrokenPipeError, TimeoutError, OSError):
                        pass

    def run_peer():
        try:
            serve()
        except OSError as error:
            evidence['error'] = str(error)

    t = threading.Thread(target=run_peer, daemon=True)
    t.start()

    def stop():
        stop_flag.set()
        try:
            srv.close()
        except OSError:
            pass
        t.join(timeout=2.5)
        if t.is_alive():
            evidence['error'] = 'peer did not stop'
        return evidence

    return port, stop


def _peer_failure(evidence):
    if 'error' in evidence:
        return f"peer failure: {evidence['error']}"
    if not evidence['connections']:
        return 'loopback peer received no connection'
    if evidence['kind'] == 'http_canned':
        requests = evidence['requests']
        if (len(requests) != evidence['connections']
                or any(not re.fullmatch(r'GET /\S* HTTP/1\.[01]', request['request_line'])
                       for request in requests)):
            return 'loopback peer did not serve a complete HTTP GET'
    return None


def _judge_stdlib_expect(expect, backend, code, stdout, stderr, av_obj=None):
    if 'python_oracle' in expect:
        import sys
        p_code, _, p_err, _ = invoke([sys.executable, '-I', '-B', '-c', expect['python_oracle']],
                                      Path('/tmp'), os.environ.copy(), 15)
        if p_code != 0:
            return False, f'python oracle failed: {p_err.decode("utf-8", "replace")}'
    out_text = stdout.decode('utf-8', 'replace')
    if 'stdout_exact' in expect and out_text != expect['stdout_exact']:
        return False, f'stdout mismatch: got {out_text!r}, expected {expect["stdout_exact"]!r}'
    for sub in expect.get('stdout_contains', []):
        if sub not in out_text:
            return False, f'stdout missing {sub!r}: got {out_text!r}'
    if backend == 'av':
        if code != 0:
            return False, f'av worker exited {code}, stderr={stderr!r}'
        if not av_obj or av_obj.get('status') != 'ok':
            return False, f'av error: {av_obj}'
        if 'value' in expect and av_obj.get('value') != expect['value']:
            return False, f'av value mismatch: got {av_obj.get("value")}, expected {expect["value"]}'
        if 'exit' in expect and av_obj.get('value') != expect['exit']:
            return False, f'av exit mismatch: got {av_obj.get("value")}, expected {expect["exit"]}'
        return True, None
    elif backend == 'ac-direct':
        want = expect.get('exit', expect.get('value', 0))
        if code != want:
            return False, f'ac exit mismatch: got {code}, expected {want}, stderr={stderr!r}'
        return True, None
    elif backend == 'a2r':
        if code != 0:
            return False, f'a2r exit {code}, stderr={stderr!r}'
        want = expect.get('value', expect.get('exit', 0))
        if f'value:{want}' not in out_text.splitlines():
            return False, f'a2r missing value:{want} in {out_text!r}'
        return True, None
    elif backend == 'a2c':
        want = expect.get('exit', expect.get('value', 0))
        if code != want and (code != 0 or f'value:{want}' not in out_text.splitlines()):
            return False, f'a2c mismatch exit={code} out={out_text!r} want={want}'
        return True, None
    elif backend == 'a2py':
        if code != 0:
            return False, f'a2py exit {code}, stderr={stderr!r}'
        want = expect.get('value', expect.get('exit', 0))
        if f'value:{want}' not in out_text.splitlines() and out_text.strip() != str(want):
            return False, f'a2py missing value:{want} in {out_text!r}'
        return True, None
    return False, f'unknown backend {backend}'


def run_stdlib(bundle, output, work, env, manifest, *, case_filter=None, backend_filter=None):
    plan = admit_stdlib_plan(bundle, manifest)
    selected = [
        row for row in plan['rows']
        if (case_filter is None or row['id'] == case_filter or case_filter in row['id'])
        and (backend_filter is None or row['backend'] == backend_filter)
    ]
    if not selected:
        raise ValueError('stdlib filter matched zero rows')
    return run_stdlib_rows(selected, bundle, output, work, env)


def run_stdlib_rows(selected, bundle, output, work, env):
    """Execute already admitted rows. Each target owns its ELF and plan admission."""
    import sys

    results = []
    for idx, row in enumerate(selected):
        tag = f'std-{idx:03d}-{row["id"]}-{row["backend"]}'
        base = {'id': row['id'], 'bucket': row['bucket'], 'backend': row['backend'],
                'source_sha256': row['source_sha256']}
        if row['status'] != 'ready':
            results.append({**base, 'result': 'FAIL', 'detail': row.get('detail', row['status']),
                            'wall_seconds': 0.0})
            continue
        cell_work = work / f'cell-{idx:03d}'
        cell_work.mkdir(parents=True, exist_ok=True)
        cell_env = {**env, 'TMPDIR': str(cell_work), 'AUTO_TEST_WORK': str(cell_work)}
        cell_env.pop('AUTO_TEST_PORT', None)
        stop_peer = None
        if row.get('peer'):
            port, stop_peer = _start_loopback_peer(row['peer'])
            cell_env['AUTO_TEST_PORT'] = str(port)
        try:
            av_obj = None
            if row['backend'] == 'av':
                out_json = cell_work / 'av-out.json'
                req = {'mode': row['mode'], 'source': row['source_text'], 'entry': row['entry'],
                       'caps': row['caps'], 'out_json': str(out_json)}
                code, stdout, stderr, elapsed = invoke(
                    [bundle / AV_WORKER_BINARY, 'stdlib-run'], cell_work, cell_env, 90,
                    input_bytes=json.dumps(req).encode('utf-8'))
                if out_json.is_file():
                    av_obj = json.loads(out_json.read_text(encoding='utf-8'))
            elif row['backend'] in ('ac-direct', 'a2r', 'a2c'):
                code, stdout, stderr, elapsed = invoke(
                    [bundle / row['artifact']], cell_work, cell_env, 30)
            elif row['backend'] == 'a2py':
                code, stdout, stderr, elapsed = invoke(
                    [sys.executable, '-I', '-B', bundle / row['artifact']],
                    cell_work, cell_env, 30)
            else:
                raise ValueError(f'unsupported stdlib backend: {row["backend"]}')
            ok, detail = _judge_stdlib_expect(row['expect'], row['backend'], code, stdout, stderr, av_obj)
            (output / f'{tag}.stdout').write_bytes(stdout)
            (output / f'{tag}.stderr').write_bytes(stderr)
            res = {**base, 'result': 'PASS' if ok else 'FAIL', 'exit': code, 'wall_seconds': elapsed}
            if row['backend'] == 'av':
                res['av_obj'] = av_obj
            if stop_peer is not None:
                res['peer'] = stop_peer()
                stop_peer = None
                peer_error = _peer_failure(res['peer'])
                if peer_error:
                    res['result'] = 'FAIL'
                    detail = f'{detail}; {peer_error}' if detail else peer_error
            if detail:
                res['detail'] = detail
            results.append(res)
        finally:
            if stop_peer is not None:
                stop_peer()
            shutil.rmtree(cell_work, ignore_errors=True)
    counts = {
        'total': len(results),
        'PASS': sum(1 for r in results if r['result'] == 'PASS'),
        'FAIL': sum(1 for r in results if r['result'] == 'FAIL'),
    }
    return {'counts': counts, 'results': results}


def run_bundle(bundle, revision, manifest_sha256, output, *, stage, test_name=None,
               case_filter=None, backend_filter=None):
    started = time.monotonic()
    host = check_platform()
    bundle = local_path(bundle)
    manifest = admit_bundle(bundle, revision, manifest_sha256)
    has_repl = manifest['schema'] in (SCHEMA, LANGUAGE_SCHEMA, STDLIB_SCHEMA)
    has_lang = manifest['schema'] in (LANGUAGE_SCHEMA, STDLIB_SCHEMA)
    has_stdlib = manifest['schema'] == STDLIB_SCHEMA
    if stage == 'repl' and not has_repl:
        raise ValueError('PREPARATION_REQUIRED: REPL requires an ACE Linux bundle version 2 or newer')
    if stage == 'language' and (not has_lang or LANGUAGE_PLAN not in manifest['files']):
        raise ValueError('PREPARATION_REQUIRED: language corpus requires an ACE Linux bundle version 3')
    if stage == 'stdlib' and not has_stdlib:
        raise ValueError('PREPARATION_REQUIRED: stdlib requires an ACE Linux bundle version 4')
    if (stage == 'language' and 'host' in manifest.get('tools', {})
            and 'providers/py/out/libpy_bridge.so' in manifest['files']):
        _check_python_abi()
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
        exec_names.update((AV_WORKER_BINARY, AV_WORKER_GNU_BINARY))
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
        elif stage == 'stdlib':
            std_rep = run_stdlib(bundle, output, work, env, manifest,
                                 case_filter=case_filter, backend_filter=backend_filter)
            receipt['stdlib'] = std_rep
            receipt['passed'] = (std_rep['counts']['FAIL'] == 0 and std_rep['counts']['PASS'] > 0)
        else:
            if stage == 'repl' or (stage == 'tests' and has_repl and test_name is None):
                receipt['repl'] = run_repl(bundle, output, work, env)
            if stage == 'repl':
                receipt['passed'] = all(row['result'] == 'PASS' for row in receipt['repl'])
            elif stage == 'hello':
                receipt['hello'] = run_hello(bundle, output, work, env, manifest)
                receipt['passed'] = all(row['result'] == 'PASS' for row in receipt['hello'])
            else:
                rows, elapsed = discover(bundle, work, env, manifest, output)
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
    except (OSError, ValueError, KeyError, TypeError, IndexError, AttributeError) as error:
        receipt['error'] = str(error)
        raise
    finally:
        for child in list(work.iterdir()):
            if child.is_dir() and (
                child.name.startswith('store-lang-')
                or child.name.startswith('import-')
                or child.name.startswith('pyref-')
            ):
                shutil.rmtree(child, ignore_errors=True)
        receipt['work_leftovers'] = sorted(path.name for path in work.iterdir())
        if receipt['work_leftovers']:
            receipt['passed'] = False
        else:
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
    parser.add_argument('--stage', choices=('hello', 'discover', 'tests', 'repl', 'language', 'stdlib'), default='tests')
    parser.add_argument('--test-name')
    parser.add_argument('--case', dest='case_filter')
    parser.add_argument('--backend', dest='backend_filter', choices=('av', 'ac-direct', 'a2r', 'a2py', 'a2c'))
    args = parser.parse_args()
    try:
        return run_bundle(args.bundle, args.revision, args.manifest_sha256, args.out,
                          stage=args.stage, test_name=args.test_name,
                          case_filter=args.case_filter, backend_filter=args.backend_filter)
    except (OSError, ValueError, KeyError, TypeError, IndexError, AttributeError) as error:
        parser.exit(2, f'ace-linux: {error}\n')


if __name__ == '__main__':
    raise SystemExit(main())
