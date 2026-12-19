#!/usr/bin/env python3
"""Cross-build the ACE Linux debug/test bundle from a clean Windows x64 or DGX Spark checkout."""

import argparse
import collections
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
import time
import tomllib

import ace_linux_host as host_tools

from ace_linux_suite import (
    _a2r_backend_outcome,
    _check_diagnostic_oracle,
    AV_WORKER_BINARY,
    AV_WORKER_GNU_BINARY,
    CONFIG,
    LANGUAGE_PLAN,
    LANGUAGE_SCHEMA,
    REPL_BINARY,
    SCHEMA,
    STDLIB_PLAN,
    STDLIB_SCHEMA,
    TARGET,
    check_elf,
    check_gnu_elf,
    load_group,
    sha256,
)

ROOT = Path(__file__).resolve().parents[1]
NATIVE = ROOT / 'crates' / 'native'
LANGUAGE_SUITE = ROOT / 'crates' / 'auto-lang' / 'test' / 'cases' / 'language.suite.ad'
ZIG_TARGET = host_tools.ZIG_TARGETS[TARGET]
GNU_TARGET = host_tools.GNU
GNU_ZIG_TARGET = host_tools.ZIG_TARGETS[GNU_TARGET]
LANGUAGE_RECIPES = {
    'ac-av/language-source-run-v1': 'av',
    'ac-av/collections-source-run-v1': 'av',
    'ac/mir-native-scalar-v1': 'ac-direct',
    'ac/mir-native-language-v1': 'ac-direct',
    'ac-a2r/hir-language-run-v1': 'a2r',
}
LANGUAGE_BACKENDS = ('av', 'ac-direct', 'a2r')

BASE_INPUTS = (
    ('workspace manifest', 'Cargo.toml'),
    ('workspace lock', 'Cargo.lock'),
    ('fixed group config', 'scripts/test-groups.toml'),
    ('Linux suite', 'scripts/ace_linux_suite.py'),
    ('language suite', 'crates/auto-lang/test/cases/language.suite.ad'),
    ('native manifest', 'crates/native/Cargo.toml'),
    ('Linux test registry', 'crates/native/tests/linux.rs'),
    ('hello source', 'crates/native/tests/cases/linux_hello.at'),
    ('linux text runtime', 'crates/native/src/linux_text_runtime.rs'),
    ('hello producer', 'crates/native/examples/ace-linux-hello.rs'),
    ('AC language producer', 'crates/native/examples/ace-linux-ac-lang.rs'),
    ('AV worker source', 'crates/av/src/bin/av-worker.rs'),
    ('foreign prep producer', 'crates/av/examples/ace-linux-foreign-prep.rs'),
    ('stdlib prep producer', 'crates/av/examples/ace-linux-stdlib-prep.rs'),
    ('AV runner manifest', 'crates/av-core/Cargo.toml'),
    ('AV runner source', 'crates/av-core/src/bin/mn-linux-av-runner.rs'),
    ('REPL manifest', 'crates/ace-session-host/Cargo.toml'),
    ('REPL source', 'crates/ace-session-host/src/bin/av-repl.rs'),
    ('A2R worker manifest', 'crates/a2x-worker/Cargo.toml'),
    ('A2R worker source', 'crates/a2x-worker/src/bin/a2x-worker.rs'),
    ('language inventory source', 'crates/auto-lang/src/bin/auto-case.rs'),
    ('text runtime manifest', 'crates/text-runtime/Cargo.toml'),
    ('collections runtime manifest', 'crates/collections-runtime/Cargo.toml'),
    ('scheduler runtime manifest', 'crates/sched-runtime/Cargo.toml'),
    ('C provider source', 'crates/foreign-contract/c/parity1093_c/parity1093_c.c'),
    ('C provider implementation', 'crates/foreign-contract/c/parity1093_c/parity1093_c_impl.c'),
    ('C provider header', 'crates/foreign-contract/c/parity1093_c/parity1093_c.h'),
)


def missing_preparation_inputs(root, native, *, stdlib_spec=None):
    """Return the complete source preflight, without building."""
    inputs = [(name, root / relative) for name, relative in BASE_INPUTS]
    inputs.append(('Linux test cases', native / 'tests' / 'cases' / 'linux.rs'))
    if stdlib_spec is not None:
        inputs.append(('stdlib spec', Path(stdlib_spec)))
    return [f'{name}: {path}' for name, path in inputs if not path.is_file()]


class Preparation:
    def __init__(self, work):
        self.work = work
        self.commands = []
        self.archives = {}
        self.provider_locks = {}

    def run(self, argv, *, cwd=ROOT, env=None, payload=None):
        argv = [str(item) for item in argv]
        started = time.monotonic()
        process = subprocess.run(argv, cwd=cwd, env=env, input=payload, text=True,
                                 encoding='utf-8', errors='replace', capture_output=True,
                                 timeout=3600)
        number = len(self.commands)
        (self.work / f'{number:02}.stdout').write_text(process.stdout, encoding='utf-8')
        (self.work / f'{number:02}.stderr').write_text(process.stderr, encoding='utf-8')
        self.commands.append({'argv': argv, 'exit': process.returncode,
                              'wall_seconds': time.monotonic() - started})
        return process

    def checked(self, argv, **kwargs):
        process = self.run(argv, **kwargs)
        if process.returncode:
            raise ValueError(f'preparation command failed with exit {process.returncode}; '
                             f'see {self.work / f"{len(self.commands)-1:02}.stderr"}')
        return process.stdout.strip()

    def cargo(self, args, target_name, *, cwd=ROOT, target_dir=None, env=None):
        args = host_tools.host_features(args, target_name)
        td = target_dir or (ROOT / 'target')
        output = self.checked(
            ['cargo', *args, '--locked', '--target-dir', td, '--message-format=json'],
            cwd=cwd, env=env,
        )
        document = [json.loads(line) for line in output.splitlines()]
        paths = [Path(row['executable']) for row in document
                 if row.get('reason') == 'compiler-artifact' and row.get('executable')
                 and row['target']['name'] == target_name]
        if len(paths) != 1:
            raise ValueError(f'expected one Cargo artifact for {target_name}: {paths}')
        return paths[0]


def expected_tests():
    cases = NATIVE / 'tests' / 'cases'
    names = []
    namespaces = re.findall(r'^mod (\w+);$', (cases / 'linux.rs').read_text(encoding='utf-8'), re.M)
    for namespace in namespaces:
        rust = (cases / f'{namespace}.rs').read_text(encoding='utf-8')
        tests = re.findall(r'^#\[test\]\r?\nfn (\w+)\(', rust, re.M)
        if not tests:
            raise ValueError(f'Linux test module has no frozen function identities: {namespace}')
        names.extend(f'linux::{namespace}::{name}' for name in tests)
    if not names:
        raise ValueError('Linux test set is empty')
    return sorted(names)


def cross_env(zig, work):
    return host_tools.cross_tools(zig, work, TARGET)


def cross_gnu_env(zig, work):
    return host_tools.cross_tools(zig, work, GNU_TARGET)


def build_provider(prep, crate_dir, target, env):
    manifest = crate_dir / 'Cargo.toml'
    lock = crate_dir / 'Cargo.lock'
    if crate_dir.name not in prep.provider_locks:
        # Start with the workspace versions. A fresh offline resolution alone
        # selects whichever newer compatible crates happen to be cached locally.
        shutil.copyfile(ROOT / 'Cargo.lock', lock)
        prep.checked(['cargo', 'tree', '--offline', '--target', target,
                      '--manifest-path', manifest], cwd=crate_dir, env=env)
        with (ROOT / 'Cargo.lock').open('rb') as stream:
            packages = tomllib.load(stream)['package']
        with lock.open('rb') as stream:
            selected = tomllib.load(stream)['package']
        def identity(pkg):
            return tuple(pkg.get(k) for k in ('name', 'version', 'source', 'checksum'))
        frozen = {identity(pkg) for pkg in packages}
        for pkg in selected:
            if 'source' in pkg and identity(pkg) not in frozen:
                raise ValueError(f'provider dependency drift: {pkg["name"]} {pkg["version"]}')
        prep.provider_locks[crate_dir.name] = sha256(lock)
    prep.checked(['cargo', 'build', '--release', '--offline', '--locked', '--target', target,
                  '--manifest-path', manifest, '--target-dir', crate_dir / 'target'],
                 cwd=crate_dir, env=env)
    if sha256(lock) != prep.provider_locks[crate_dir.name]:
        raise ValueError(f'provider lock changed: {crate_dir.name}')


def locked_pyo3():
    registry = Path(os.environ.get('CARGO_HOME', Path.home() / '.cargo')) / 'registry'
    with (ROOT / 'Cargo.lock').open('rb') as stream:
        package, = (p for p in tomllib.load(stream)['package'] if p['name'] == 'pyo3')
    name = 'pyo3-' + package['version']
    for src in sorted((registry / 'src').glob('*/' + name)):
        crate = registry / 'cache' / src.parent.name / (name + '.crate')
        if (src / 'Cargo.toml').is_file() and crate.is_file() and sha256(crate) == package['checksum']:
            return src
    raise ValueError(f'no checksum-matching cached {name} in {registry}')


def _prepare_foreign_providers(output, prep, *, zig, providers):
    host_tools.require_std(GNU_TARGET)
    _, gnu_env = cross_gnu_env(zig, prep.work)
    av_worker_gnu = prep.cargo(
        ['build', '--target', GNU_TARGET, '-p', 'ace-av', '--bin', AV_WORKER_BINARY],
        AV_WORKER_BINARY, env=gnu_env,
    )
    shutil.copyfile(av_worker_gnu, output / AV_WORKER_GNU_BINARY)
    check_elf(output / AV_WORKER_GNU_BINARY, static=False)

    if providers:
        foreign_prep = prep.cargo(
            ['build', '-p', 'ace-av', '--example', 'ace-linux-foreign-prep'],
            'ace-linux-foreign-prep',
        )
        rustc_id = prep.checked(['rustc', '-Vv'])

    if 'py' in providers:
        pyo3 = locked_pyo3()
        crate_dir = prep.work / 'py-bridge-crate'
        provider_root = output / 'providers' / 'py'
        prep_json = json.loads(prep.checked([
            foreign_prep,
            '--provider', 'py',
            '--crate-dir', crate_dir,
            '--provider-root', provider_root,
            '--rustc-identity', rustc_id,
            '--pyo3-path', pyo3,
        ]))
        cfg_path = prep.work / 'pyo3-linux-314.cfg'
        cfg_path.write_text(
            'implementation=CPython\nversion=3.14\nshared=true\nabi3=false\n'
            'lib_name=python3.14\nsuppress_build_script_link_lines=true\n'
            'pointer_width=64\nbuild_flags=\n',
            encoding='ascii',
        )
        py_env = {
            **gnu_env,
            'PYO3_CONFIG_FILE': str(cfg_path),
            'CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS': '-C link-arg=-Wl,--allow-shlib-undefined',
        }
        build_provider(prep, crate_dir, GNU_TARGET, py_env)
        built_so = crate_dir / 'target' / GNU_TARGET / 'release' / 'libpy_bridge.so'
        dest_so = provider_root / 'out' / 'libpy_bridge.so'
        shutil.copyfile(built_so, dest_so)
        check_elf(dest_so, static=False)
        descriptor = {
            'schema': 'plan1093.provider-descriptor/1',
            'kind': 'rust',
            'provider': 'py',
            'dll': 'libpy_bridge.so',
            'stamp': 'py-build-stamp.txt',
            'source_b64': prep_json['source_b64'],
            'rustc_identity': rustc_id,
            'artifact_sha256': sha256(dest_so),
        }
        (provider_root / 'py.descriptor.json').write_text(
            json.dumps(descriptor, indent=2) + '\n', encoding='utf-8'
        )

    if 'f0_text' in providers:
        crate_dir = prep.work / 'f0-text-crate'
        provider_root = output / 'providers' / 'f0_text'
        prep_json = json.loads(prep.checked([
            foreign_prep,
            '--provider', 'f0_text',
            '--crate-dir', crate_dir,
            '--provider-root', provider_root,
            '--rustc-identity', rustc_id,
        ]))
        build_provider(prep, crate_dir, GNU_TARGET, gnu_env)
        _, musl_env = cross_env(zig, prep.work)
        musl_env = dict(musl_env)
        musl_env['CARGO_PROFILE_RELEASE_PANIC'] = 'abort'
        build_provider(prep, crate_dir, TARGET, musl_env)
        built_so = crate_dir / 'target' / GNU_TARGET / 'release' / 'libf0_text_provider.so'
        dest_so = provider_root / 'out' / 'libf0_text_provider.so'
        shutil.copyfile(built_so, dest_so)
        check_elf(dest_so, static=False)
        built_a = crate_dir / 'target' / TARGET / 'release' / 'libf0_text_provider.a'
        dest_a = provider_root / 'out' / 'libf0_text_provider.a'
        shutil.copyfile(built_a, dest_a)
        prep.archives[dest_a.name] = host_tools.archive(dest_a)
        descriptor = {
            'schema': 'plan1093.provider-descriptor/1',
            'kind': 'rust',
            'provider': 'f0_text',
            'dll': 'libf0_text_provider.so',
            'lib': 'libf0_text_provider.a',
            'stamp': 'f0-build-stamp.txt',
            'source_b64': prep_json['source_b64'],
            'rustc_identity': rustc_id,
            'artifact_sha256': sha256(dest_so),
        }
        (provider_root / 'f0_text.descriptor.json').write_text(
            json.dumps(descriptor, indent=2) + '\n', encoding='utf-8'
        )

    if 'parity1093_c' in providers:
        provider_root = output / 'providers' / 'parity1093_c'
        c_dir = ROOT / 'crates' / 'foreign-contract' / 'c' / 'parity1093_c'
        prep_json = json.loads(prep.checked([
            foreign_prep,
            '--provider', 'parity1093_c',
            '--crate-dir', prep.work / 'c-unused',
            '--provider-root', provider_root,
            '--rustc-identity', rustc_id,
        ]))
        _, musl_env = cross_env(zig, prep.work)
        dest_so = provider_root / 'libparity1093_c.so'
        prep.checked([
            zig, 'cc', '-target', GNU_ZIG_TARGET, '-shared', '-fPIC', '-O2',
            '-I', c_dir,
            c_dir / 'parity1093_c.c',
            c_dir / 'parity1093_c_impl.c',
            '-o', dest_so,
        ], env=gnu_env)
        check_elf(dest_so, static=False)
        obj1 = prep.work / 'parity1093_c.o'
        obj2 = prep.work / 'parity1093_c_impl.o'
        prep.checked([zig, 'cc', '-target', ZIG_TARGET, '-O2', '-I', c_dir, '-c', c_dir / 'parity1093_c.c', '-o', obj1], env=musl_env)
        prep.checked([zig, 'cc', '-target', ZIG_TARGET, '-O2', '-I', c_dir, '-c', c_dir / 'parity1093_c_impl.c', '-o', obj2], env=musl_env)
        dest_a = provider_root / 'libparity1093_c.a'
        prep.checked([zig, 'ar', 'rcs', dest_a, obj1, obj2], env=musl_env)
        prep.archives[dest_a.name] = host_tools.archive(dest_a)
        descriptor = {
            'schema': 'plan1093.provider-descriptor/1',
            'kind': 'c',
            'provider': 'parity1093_c',
            'dll': 'libparity1093_c.so',
            'lib': 'libparity1093_c.a',
            'manifest_b64': prep_json['manifest_b64'],
            'provider_digest': prep_json['provider_digest'],
            'source_b64': prep_json['source_b64'],
            'artifact_sha256': sha256(dest_so),
        }
        (provider_root / 'parity1093_c.descriptor.json').write_text(
            json.dumps(descriptor, indent=2) + '\n', encoding='utf-8'
        )


def generate(route, worker, source, bundle, prep, zig, cc, env):
    out = prep.work / route
    request = {'op': 'daily-emit' if route == 'a2r' else 'daily-emit-c', 'profile': 'language',
               'entry': 'main', 'caps': ['ac.source.language.av/v1', 'console.stdout'],
               'source_path': str(source), 'out_dir': str(out)}
    process = prep.run([worker], payload=json.dumps(request))
    receipt = json.loads(process.stdout)
    if process.returncode or receipt.get('status') != 'ok':
        return {'status': 'blocked', 'stage': 'emit',
                'diagnostic': receipt.get('detail', process.stderr)}
    if receipt['source_sha256'] != sha256(source):
        raise ValueError(f'{route} source identity changed across generation')
    product = bundle / f'hello-{route}.elf'
    if route == 'a2r':
        command = ['rustc', '--edition', '2021', '--target', TARGET, '-C', f'linker={cc}',
                   '-C', 'linker-flavor=gcc', '-C', 'link-self-contained=no',
                   '-o', product, out / 'main.rs']
    else:
        command = [zig, 'cc', '-target', ZIG_TARGET, '-std=c11', '-o', product,
                   *sorted(out.glob('*.c'))]
    process = prep.run(command, env=env)
    if process.returncode:
        return {'status': 'blocked', 'stage': 'link', 'diagnostic': process.stderr[-2000:]}
    check_elf(product)
    return {'status': 'ready', 'fileset_sha256': sha256(out / 'manifest.json')}


def _module_of(case_file):
    normalized = case_file.replace('\\', '/')
    match = re.search(r'/language/([^/]+)/', normalized)
    return match.group(1) if match else ''


PACKAGES_CAP = 'ac.source.modules.packages/v1'


def _a2r_package_modules(project_files, uses):
    """Port of `package_closure` (auto-lang-core `ac_a2r_lang.rs`): every
    non-entry module rides the a2x request with the PACKAGE its own `use`
    lines name; the entry module stays in `app`."""
    modules = []
    for file in project_files:
        path = PurePosixPath(file['path'])
        stem, parent = path.stem, path.parent.name
        package = None
        if parent and any(pkg == parent and module == stem for pkg, module in uses):
            package = parent
        if package is None:
            candidates = sorted({pkg for pkg, module in uses if module == stem})
            if len(candidates) == 1:
                package = candidates[0] or 'app'
        modules.append({'path': file['path'], 'text': file['text'],
                        'package': package or 'app'})
    return modules


def _source_uses(sources):
    uses = []
    for text in sources:
        for line in text.splitlines():
            trimmed = line.lstrip()
            if trimmed.startswith('pub '):
                trimmed = trimmed[4:]
            if not trimmed.startswith('use '):
                continue
            rest = trimmed[4:]
            head, sep, _ = rest.partition(':')
            path_part = head.strip() if sep else (rest.split()[0] if rest.split() else '')
            segs = [seg for seg in path_part.split('.') if seg]
            if len(segs) >= 3 or (len(segs) == 2 and sep):
                pkg_module = (segs[0], segs[1])
            elif len(segs) == 2:
                pkg_module = ('', segs[0])
            else:
                pkg_module = None
            if pkg_module:
                uses.append(pkg_module)
    return uses


def verify_language_preparation(rows):
    """A successful builder process may have returned a structured build failure."""
    failures = []
    for row in rows:
        prep = row['prepared']
        status = prep.get('status')
        want = row['expect']['completion']
        if row['state'] == 'SKIP':
            valid = status == 'skipped'
        elif row['backend'] == 'av':
            valid = status == 'native_worker'
        elif status == 'ready':
            valid = True  # Runtime traps also need an executable.
        elif status == 'diagnosed':
            valid = want['kind'] == 'error'
        elif (row['backend'] == 'a2r' and status == 'build_error'
              and want['kind'] == 'error' and prep.get('stage') in ('lowering', 'frontend', 'compile')):
            detail = prep.get('detail', '')
            stage, code = _a2r_backend_outcome(prep['stage'], detail)
            valid = not _check_diagnostic_oracle(want, stage, code, detail)
        else:
            valid = False
        if not valid:
            failures.append(f"{row['case']}/{row['check']}: {status} "
                            f"{prep.get('code', '')} {prep.get('message', prep.get('detail', ''))[:240]}")
    if failures:
        raise ValueError('unprepared language rows: ' + '; '.join(failures))


def _prepare_language_corpus(output, prep, *, modules, cases, zig, host_lld, worker, cc, env):
    t_start = time.monotonic()
    auto_case = prep.cargo(
        ['build', '-p', 'auto-lang', '--bin', 'auto-case'],
        'auto-case', cwd=ROOT, target_dir=ROOT / 'target',
    )
    inv_text = prep.checked(
        [auto_case, 'migration-inventory', '--schema-version', '2', '--suite', LANGUAGE_SUITE],
        cwd=ROOT,
    )
    inv = json.loads(inv_text)
    selected_raw = []
    # per-step counters for a named, diagnosable empty selection
    seen = {'checks': len(inv['checks']), 'backend': collections.Counter(),
            'in_modules': collections.Counter(), 'first_case_file': None}
    for row in inv['checks']:
        check_id = row['semantic']['check']['id']
        if check_id not in LANGUAGE_BACKENDS:
            continue
        seen['backend'][check_id] += 1
        mod = _module_of(row['origin']['case_file'])
        if seen['first_case_file'] is None:
            seen['first_case_file'] = row['origin']['case_file']
        cid = row['semantic']['case']['id']
        if modules and mod not in modules:
            continue
        seen['in_modules'][mod] += 1
        if cases and cid not in cases:
            continue
        selected_raw.append((mod, row))
    if modules or cases:
        chosen = {m if modules else r['semantic']['case']['id'] for m, r in selected_raw}
        absent = set(modules or cases) - chosen
        if absent:
            raise ValueError(f'unknown language selection: {sorted(absent)}')
    if not selected_raw:
        raise ValueError('language corpus selection matched zero checks: '
                         f'{seen["checks"]} checks, by backend {dict(seen["backend"])}, '
                         f'in selected modules {dict(seen["in_modules"])}, '
                         f'filter modules={modules!r} cases={cases!r}, '
                         f'first backend row file={seen["first_case_file"]!r}')

    av_worker = prep.cargo(
        ['build', '--target', TARGET, '-p', 'ace-av', '--bin', AV_WORKER_BINARY],
        AV_WORKER_BINARY, env=env,
    )
    shutil.copyfile(av_worker, output / AV_WORKER_BINARY)
    check_elf(output / AV_WORKER_BINARY)
    prep.checked(
        ['cargo', 'build', '--locked', '--target', TARGET, '--profile', 'runtime-dev',
         '-p', 'ace-text-runtime', '-p', 'ace-collections-runtime', '-p', 'ace-sched-runtime',
         '--target-dir', ROOT / 'target'], env=env,
    )
    rt_dir = ROOT / 'target' / TARGET / 'runtime-dev'
    text_lib_linux = rt_dir / 'libac_text_runtime.a'
    coll_lib_linux = rt_dir / 'libace_collections_runtime.a'
    sched_lib_linux = rt_dir / 'libac_sched_runtime.a'
    if not text_lib_linux.is_file() or not coll_lib_linux.is_file() or not sched_lib_linux.is_file():
        raise ValueError('missing prepared Linux no_std runtime staticlibs')

    for path in (text_lib_linux, coll_lib_linux, sched_lib_linux):
        prep.archives[path.name] = host_tools.archive(path)
    ac_lang_builder = prep.cargo(
        ['build', '-p', 'ace-native', '--example', 'ace-linux-ac-lang'],
        'ace-linux-ac-lang',
    )

    lang_work = prep.work / 'language-corpus'
    lang_work.mkdir(parents=True, exist_ok=True)
    ac_env = host_tools.host_link_env(host_lld, prep.work)

    foreign_providers = set()
    for _, raw in selected_raw:
        sem = raw['semantic']
        if sem['check']['skip'] is not None:
            continue
        bindings = sem['options']['probe_bindings']
        for lane_key in ('av', 'native', 'a2x_hir'):
            fb = (bindings.get(lane_key) or {}).get('foreign')
            if fb and fb.get('provider'):
                foreign_providers.add(fb['provider'])
    if foreign_providers - {'py', 'f0_text', 'parity1093_c'}:
        raise ValueError(f'unknown providers: {foreign_providers}')
    if foreign_providers:
        _prepare_foreign_providers(output, prep, zig=zig, providers=sorted(foreign_providers))

    plan_rows = []
    expected_cells = []
    case_files = {}
    phase_timings = {'av_prep_seconds': 0.0, 'ac_build_seconds': 0.0,
                     'a2r_emit_seconds': 0.0, 'a2r_compile_seconds': 0.0}

    for idx, (mod, raw) in enumerate(selected_raw):
        sem = raw['semantic']
        origin = raw['origin']
        case = sem['case']
        check = sem['check']
        recipe = sem['options'].get('probe_recipe') or ''
        backend = LANGUAGE_RECIPES[recipe]
        bindings = sem['options']['probe_bindings']
        av_b = bindings.get('av') or {}
        nat_b = bindings.get('native') or {}
        a2x_b = bindings.get('a2x_hir') or {}
        entry_name = av_b.get('entry') or nat_b.get('entry') or a2x_b.get('entry') or 'd_main'
        caps = av_b.get('caps') or nat_b.get('caps') or a2x_b.get('caps') or []
        state = 'SKIP' if check['skip'] is not None else 'RUN'
        case_files[mod] = origin['case_file_sha256']
        expected_cells.append([case['id'], check['id'], backend])

        row_entry = {
            'case': case['id'],
            'check': check['id'],
            'backend': backend,
            'module': mod,
            'recipe': recipe,
            'entry': entry_name,
            'caps': caps,
            'state': state,
            'skip': check['skip'],
            'virtual_path': case['source']['virtual_path'],
            'source_text': case['source']['text'],
            'source_sha256': case['source']['sha256'],
            'origin_source_sha256': origin['source_sha256'],
            'oracle_sha256': origin['oracle_sha256'],
            'expect': sem['expect'],
        }
        foreign_binding = av_b.get('foreign') or nat_b.get('foreign') or a2x_b.get('foreign')
        if foreign_binding is not None:
            row_entry['foreign'] = foreign_binding
        if av_b.get('error_kind') is not None:
            row_entry['error_kind'] = av_b['error_kind']
        if av_b.get('error_span') is not None:
            row_entry['error_span'] = av_b['error_span']
        im = case.get('import_module')
        if im is not None:
            row_entry['import_module'] = {
                'path': im['virtual_path'],
                'text': im['text'],
                'sha256': im['sha256'],
            }
        python_ref_cases = {
            'py.float-args.1129.torch-lr-computed': (
                'crates/auto-lang/test/cases/ace-m2/python-1129/float_args_ref.py',
                '340-torch-lr-computed',
            ),
        }
        if case['id'] in python_ref_cases and backend == 'av':
            ref_rel, ref_arg = python_ref_cases[case['id']]
            ref_text = (ROOT / ref_rel).read_text(encoding='utf-8')
            row_entry['python_reference'] = {
                'path': ref_rel,
                'case_arg': ref_arg,
                'text': ref_text,
                'sha256': hashlib.sha256(ref_text.encode('utf-8')).hexdigest(),
            }
        if state == 'SKIP':
            row_entry['prepared'] = {'status': 'skipped'}
            plan_rows.append(row_entry)
            continue

        cdir = lang_work / f'{idx:03d}-{backend}'
        cdir.mkdir(parents=True, exist_ok=True)
        entry_path = case['source']['virtual_path']
        src_path = cdir / entry_path
        src_path.write_bytes(case['source']['text'].encode('utf-8'))
        # PLAN-1251: a multi-file case keeps its sibling modules. The Windows
        # parents hand them to every worker as the case `project`
        # (`ac_av.rs`/`ac_mn.rs` `project`, `ac_a2r_lang.rs` `package_closure`).
        extra_files = [f for f in case.get('files') or [] if f['virtual_path'] != entry_path]
        project = None
        if extra_files or PACKAGES_CAP in caps:
            project_files = []
            for extra in extra_files:
                extra_path = cdir / extra['virtual_path']
                extra_path.parent.mkdir(parents=True, exist_ok=True)
                extra_path.write_bytes(extra['text'].encode('utf-8'))
                project_files.append({'path': extra['virtual_path'], 'text': extra['text'],
                                      'sha256': extra['sha256']})
            project = {'entry_path': entry_path, 'files': project_files}
            row_entry['project'] = project

        if backend == 'av':
            row_entry['prepared'] = {'status': 'native_worker', 'worker': AV_WORKER_BINARY}
        elif backend == 'ac-direct':
            t0 = time.monotonic()
            artifact_name = f'lang-{idx:03d}-ac.elf'
            out_elf = output / artifact_name
            nonce_int = int.from_bytes(
                hashlib.sha256(f'plan1181|{case["id"]}|{idx}'.encode('utf-8')).digest()[:8],
                'little',
            ) | (1 << 63)
            ac_req = {
                'recipe': recipe,
                'source_path': str(src_path),
                'virtual_path': entry_path,
                'entry': entry_name,
                'caps': caps,
                'workdir': str(cdir / 'work'),
                'out_elf': str(out_elf),
                'text_lib_linux': str(text_lib_linux),
                'collections_lib_linux': str(coll_lib_linux),
                'sched_lib_linux': str(sched_lib_linux),
                'lang_nonce': nonce_int,
            }
            if project is not None:
                ac_req['project'] = {'entry_path': project['entry_path'],
                                     'files': [{'path': f['path'], 'text': f['text']}
                                               for f in project['files']]}
            if row_entry.get('foreign') is not None:
                f_spec = row_entry['foreign']
                ac_req['foreign'] = {
                    'kind': f_spec['kind'],
                    'provider': f_spec['provider'],
                    'artifact_root': str(output / 'providers' / f_spec['provider']),
                }
                sysroot = prep.checked(['rustc', '--print', 'sysroot']).strip()
                sc_dir = Path(sysroot) / 'lib' / 'rustlib' / TARGET / 'lib' / 'self-contained'
                extra_libs = [str(p) for p in (sc_dir / 'libc.a', sc_dir / 'libunwind.a') if p.is_file()]
                if extra_libs:
                    ac_req['extra_libs'] = extra_libs
            proc = prep.run([ac_lang_builder], env=ac_env, payload=json.dumps(ac_req))
            dt = time.monotonic() - t0
            phase_timings['ac_build_seconds'] += dt
            if proc.returncode:
                row_entry['prepared'] = {
                    'status': 'build_error', 'code': 'ac.builder-exit',
                    'message': proc.stderr[-1500:] or f'exit {proc.returncode}',
                    'build_seconds': dt,
                }
            else:
                res = json.loads(proc.stdout.strip().splitlines()[-1])
                if res['status'] == 'ready':
                    check_elf(out_elf)
                    row_entry['prepared'] = {
                        'status': 'ready',
                        'arm': res['arm'],
                        'artifact': artifact_name,
                        'artifact_sha256': sha256(out_elf),
                        'artifact_bytes': out_elf.stat().st_size,
                        'lang_error': res['lang_error'],
                        'lang_nonce_hex': res['lang_nonce_hex'],
                        'target': res['target'],
                        'abi': res['abi'],
                        'build_seconds': dt,
                    }
                elif res['status'] == 'diagnosed':
                    row_entry['prepared'] = {
                        'status': 'diagnosed',
                        'code': res['code'],
                        'message': res['message'],
                        'source_error': res['source_error'],
                        'build_seconds': dt,
                    }
                else:
                    row_entry['prepared'] = {
                        'status': 'build_error',
                        'code': res.get('code'),
                        'message': res.get('message'),
                        'build_seconds': dt,
                    }
        elif backend == 'a2r':
            t0 = time.monotonic()
            emit_dir = cdir / 'emit'
            req = {
                'op': 'daily-emit',
                'profile': 'language',
                'entry': entry_name,
                'caps': list(dict.fromkeys(['ac.source.language.av/v1', *caps])),
                'source_path': str(src_path),
                'out_dir': str(emit_dir),
            }
            if project is not None:
                uses = _source_uses([case['source']['text'], *(f['text'] for f in project['files'])])
                # as `package_closure`: `files` rides the request only when
                # sibling modules exist; the entry stays in `app`
                package_modules = _a2r_package_modules(project['files'], uses)
                if package_modules:
                    req['files'] = package_modules
                req['package'] = 'app'
            if row_entry.get('foreign') is not None:
                f_spec = row_entry['foreign']
                req['foreign'] = {
                    'kind': f_spec['kind'],
                    'provider': f_spec['provider'],
                    'artifact_root': str(output / 'providers' / f_spec['provider']),
                }
            proc = prep.run([worker], payload=json.dumps(req))
            t_emit = time.monotonic() - t0
            phase_timings['a2r_emit_seconds'] += t_emit
            parsed = None
            try:
                parsed = json.loads(proc.stdout.strip())
            except ValueError:
                parsed = None
            if proc.returncode != 0:
                diag = None
                if isinstance(parsed, dict):
                    if isinstance(parsed.get('diagnostics'), dict) and parsed['diagnostics'].get('schema') == 'a2x.source-diagnostic/1':
                        diag = parsed['diagnostics']
                    elif parsed.get('schema') == 'a2x.source-diagnostic/1':
                        diag = parsed
                if diag is not None:
                    row_entry['prepared'] = {
                        'status': 'diagnosed',
                        'diagnostics': diag,
                        'detail': parsed.get('detail', ''),
                        'emit_seconds': t_emit,
                    }
                else:
                    row_entry['prepared'] = {
                        'status': 'build_error',
                        'stage': (parsed or {}).get('stage', 'emit'),
                        'detail': (parsed or {}).get('detail', proc.stderr[-1500:]),
                        'emit_seconds': t_emit,
                    }
            else:
                if parsed['source_sha256'] != case['source']['sha256']:
                    raise ValueError(f"a2r source SHA-256 drift for {case['id']}")
                t1 = time.monotonic()
                artifact_name = f'lang-{idx:03d}-a2r.elf'
                out_elf = output / artifact_name
                rustc_cmd = [
                    'rustc', '--edition', '2021', '--target', TARGET,
                    '-C', f'linker={cc}', '-C', 'linker-flavor=gcc', '-C', 'link-self-contained=no',
                    '-o', out_elf, emit_dir / 'main.rs',
                ]
                if row_entry.get('foreign') is not None:
                    f_prov = row_entry['foreign']['provider']
                    if f_prov == 'f0_text':
                        rustc_cmd.extend(['-L', f'native={output / "providers" / f_prov / "out"}', '-l', 'static=f0_text_provider'])
                    elif f_prov == 'parity1093_c':
                        rustc_cmd.extend(['-L', f'native={output / "providers" / f_prov}', '-l', 'static=parity1093_c'])
                cproc = prep.run(rustc_cmd, env=env)
                t_comp = time.monotonic() - t1
                phase_timings['a2r_compile_seconds'] += t_comp
                if cproc.returncode != 0:
                    row_entry['prepared'] = {
                        'status': 'build_error', 'stage': 'compile',
                        'detail': cproc.stderr[-1500:],
                        'emit_seconds': t_emit, 'compile_seconds': t_comp,
                    }
                else:
                    check_elf(out_elf)
                    row_entry['prepared'] = {
                        'status': 'ready',
                        'artifact': artifact_name,
                        'artifact_sha256': sha256(out_elf),
                        'artifact_bytes': out_elf.stat().st_size,
                        'fileset_sha256': sha256(emit_dir / 'manifest.json'),
                        'emit_seconds': t_emit,
                        'compile_seconds': t_comp,
                    }
        plan_rows.append(row_entry)

    plan_doc = {
        'schema': 'ace-linux-language-plan/1',
        'suite': inv['suite'],
        'suite_sha256': inv['suite_sha256'],
        'modules': sorted(set(modules) if modules else set(case_files)),
        'cases_filter': list(cases or []),
        'case_files': case_files,
        'expected_cells': expected_cells,
        'timings': {**phase_timings, 'total_prep_seconds': time.monotonic() - t_start},
        'rows': plan_rows,
    }
    (output / LANGUAGE_PLAN).write_text(json.dumps(plan_doc, indent=2, ensure_ascii=False) + '\n', encoding='utf-8')
    verify_language_preparation(plan_rows)
    return {
        'modules': plan_doc['modules'],
        'cases_filter': plan_doc['cases_filter'],
        'selected_checks': len(plan_rows),
        'active_checks': sum(1 for r in plan_rows if r['state'] == 'RUN'),
        'skipped_checks': sum(1 for r in plan_rows if r['state'] == 'SKIP'),
        'timings': plan_doc['timings'],
    }


def _prepare_stdlib(output, prep, *, spec_path, host_lld, zig, cc, env):
    t_start = time.monotonic()
    av_worker = prep.cargo(
        ['build', '--release', '--target', TARGET, '-p', 'ace-av', '--bin', AV_WORKER_BINARY],
        AV_WORKER_BINARY, env=env,
    )
    shutil.copyfile(av_worker, output / AV_WORKER_BINARY)
    check_elf(output / AV_WORKER_BINARY)

    prep.checked(
        ['cargo', 'build', '--locked', '--target', TARGET, '--profile', 'runtime-dev',
         '-p', 'ace-text-runtime', '-p', 'ace-collections-runtime', '--target-dir', ROOT / 'target'], env=env,
    )
    coll_lib_linux = ROOT / 'target' / TARGET / 'runtime-dev' / 'libace_collections_runtime.a'
    if not coll_lib_linux.is_file():
        raise ValueError('missing prepared Linux no_std collections staticlib')

    prep.archives[coll_lib_linux.name] = host_tools.archive(coll_lib_linux)
    prep_bin = prep.cargo(
        ['build', '--release', '-p', 'ace-av', '--example', 'ace-linux-stdlib-prep'],
        'ace-linux-stdlib-prep',
    )
    std_work = prep.work / 'stdlib-prep'
    std_work.mkdir(parents=True, exist_ok=True)
    prep.checked([
        prep_bin,
        '--spec', spec_path.resolve(strict=True),
        '--out', output,
        '--collections-lib', coll_lib_linux,
        '--work', std_work,
    ], env=host_tools.host_link_env(host_lld, prep.work))
    raw_manifest = json.loads((std_work / 'stdlib-prep-manifest.json').read_text(encoding='utf-8'))
    rows = []
    for row in raw_manifest['rows']:
        if row['status'] == 'emit_ready':
            emit_dir = Path(row['emit_dir'])
            out_elf = output / row['artifact']
            out_elf.parent.mkdir(parents=True, exist_ok=True)
            if row['backend'] == 'a2r':
                proc = prep.run([
                    'rustc', '--edition', '2021', '--target', TARGET,
                    '-C', f'linker={cc}', '-C', 'linker-flavor=gcc', '-C', 'link-self-contained=no',
                    '-o', out_elf, emit_dir / 'main.rs',
                ], env=env)
                if proc.returncode:
                    row['status'] = 'error'
                    row['detail'] = f'rustc link failed: {proc.stderr[-1500:]}'
                else:
                    check_elf(out_elf)
                    row['status'] = 'ready'
            elif row['backend'] == 'a2c':
                c_files = sorted(emit_dir.glob('*.c'))
                proc = prep.run([zig, 'cc', '-target', ZIG_TARGET, '-std=c11', '-o', out_elf, *c_files], env=env)
                if proc.returncode:
                    row['status'] = 'error'
                    row['detail'] = f'zig cc failed: {proc.stderr[-1500:]}'
                else:
                    check_elf(out_elf)
                    row['status'] = 'ready'
        row.pop('emit_dir', None)
        rows.append(row)

    plan_doc = {'schema': 'ace-linux-stdlib-plan/1', 'rows': rows}
    (output / STDLIB_PLAN).write_text(json.dumps(plan_doc, indent=2) + '\n', encoding='utf-8')
    return {
        'spec_sha256': sha256(spec_path),
        'total_rows': len(rows),
        'ready_rows': sum(1 for r in rows if r['status'] == 'ready'),
        'error_rows': sum(1 for r in rows if r['status'] != 'ready'),
        'wall_seconds': time.monotonic() - t_start,
    }


def prepare(output, zig, elf_linker, *, language_modules=None, language_cases=None,
            stdlib_spec=None, allow_dirty=False, spark_toolchain=None):
    if spark_toolchain is not None and allow_dirty:
        raise ValueError('Spark requires a clean, frozen source checkout')
    if sum(x is not None for x in (language_modules, language_cases, stdlib_spec)) > 1:
        raise ValueError('use one selection per language or stdlib bundle')
    for items in (language_modules, language_cases):
        if items is not None and (not items or len(set(items)) != len(items) or not all(items)):
            raise ValueError('empty or duplicate language selection')
    if output.is_symlink():
        raise ValueError('bundle output must not be a symlink')
    if not output.is_absolute() or output.resolve().is_relative_to(ROOT):
        raise ValueError('bundle output must be an absolute path outside the checkout')
    output = output.resolve()
    if not output.parent.is_dir():
        raise ValueError('bundle parent must be an existing plan material scope')
    if not allow_dirty and subprocess.check_output(['git', 'status', '--porcelain'], cwd=ROOT).strip():
        raise ValueError('bundle preparation needs a clean, frozen source checkout')
    missing_inputs = missing_preparation_inputs(ROOT, NATIVE, stdlib_spec=stdlib_spec)
    if missing_inputs:
        raise ValueError('missing preparation inputs: ' + '; '.join(missing_inputs))
    work = output.parent / (output.name + '-preparation')
    if any(p.exists() or p.is_symlink() for p in (output, work)):
        raise ValueError(f'bundle or preparation directory already exists: {output}')
    host_lld, identities = host_tools.preflight(zig, elf_linker, spark_toolchain,
                                               need_gnu=bool(spark_toolchain and (language_modules or language_cases)))
    config = ROOT / 'scripts' / CONFIG
    group = load_group(config)
    work.mkdir()
    output.mkdir()
    prep = Preparation(work)
    cc, env = cross_env(zig, work)
    try:
        revision = prep.checked(['git', 'rev-parse', 'HEAD'])
        source = NATIVE / 'tests' / 'cases' / 'linux_hello.at'
        shutil.copyfile(source, output / 'hello.at')
        shutil.copyfile(ROOT / 'scripts' / 'ace_linux_suite.py', output / 'ace_linux_suite.py')
        shutil.copyfile(config, output / CONFIG)
        shutil.copyfile(elf_linker, output / 'elf-linker')
        versions = {'allow_dirty': allow_dirty, 'rustc': prep.checked(['rustc', '-Vv']), 'cargo': prep.checked(['cargo', '-V']),
                    'zig': prep.checked([zig, 'version']), 'zig_sha256': sha256(zig),
                    **identities}
        text_object = output / 'linux-text.o'
        prep.checked(['rustc', '--edition', '2021', '--crate-type', 'lib', '--emit', 'obj',
                      '--target', TARGET, '-C', 'opt-level=2', '-C', 'debug-assertions=off',
                      '-C', 'overflow-checks=off', '-C', 'panic=abort', '-o', text_object,
                      NATIVE / 'src' / 'linux_text_runtime.rs'])
        host = prep.cargo(['build', '-p', 'ace-native', '--example', 'ace-linux-hello'],
                          'ace-linux-hello')
        prep.checked([host, source, output],
                     env={**host_tools.host_link_env(host_lld, work),
                          'ACE_LINUX_TEXT_OBJECT': str(text_object)})
        av = prep.cargo(['build', '--target', TARGET, '-p', 'ace-av-core', '--bin',
                         'mn-linux-av-runner'], 'mn-linux-av-runner', env=env)
        shutil.copyfile(av, output / 'mn-linux-av-runner')
        repl = prep.cargo(['build', '--target', TARGET, '-p', 'ace-session-host', '--bin', REPL_BINARY],
                          REPL_BINARY, env=env)
        shutil.copyfile(repl, output / REPL_BINARY)
        worker = prep.cargo(['build', '-p', 'ace-a2x-worker', '--bin', 'a2x-worker'], 'a2x-worker')
        generated = {'av': {'status': 'ready'}, 'ac': {'status': 'ready'}}
        for route in ('a2r', 'a2c'):
            generated[route] = generate(route, worker, source, output, prep, zig, cc, env)
        for name, item in generated.items():
            if item['status'] != 'ready':
                raise ValueError(f'failed to generate {name}: {item}')
        tests = prep.cargo(['test', '--target', TARGET, '--no-run', *group['args']],
                           'linux', env=env)
        shutil.copyfile(tests, output / 'ace-native-linux')

        language_summary = None
        stdlib_summary = None
        schema = SCHEMA
        if language_modules or language_cases:
            language_summary = _prepare_language_corpus(
                output, prep,
                modules=language_modules, cases=language_cases,
                zig=zig, host_lld=host_lld, worker=worker, cc=cc, env=env,
            )
            schema = LANGUAGE_SCHEMA
        if stdlib_spec is not None:
            stdlib_summary = _prepare_stdlib(
                output, prep, spec_path=stdlib_spec, host_lld=host_lld, zig=zig, cc=cc, env=env,
            )
            schema = STDLIB_SCHEMA

        if (output / AV_WORKER_GNU_BINARY).is_file():
            for shared in [output / AV_WORKER_GNU_BINARY, *(output / 'providers').rglob('*.so')]:
                check_gnu_elf(shared)
        versions['runtime_archives'] = prep.archives
        versions['provider_locks'] = prep.provider_locks
        if stdlib_summary is not None and (not stdlib_summary['total_rows'] or stdlib_summary['error_rows']):
            raise ValueError('unprepared standard-library rows; inspect stdlib-plan.json')
        for path in output.glob('*.elf'):
            check_elf(path)
        for path in (output / 'stdlib').glob('*.elf') if (output / 'stdlib').is_dir() else ():
            check_elf(path)
        for name in ('ace-native-linux', 'mn-linux-av-runner', REPL_BINARY):
            check_elf(output / name)
        check_elf(text_object, relocatable=True)
        if not allow_dirty and (prep.checked(['git', 'rev-parse', 'HEAD']) != revision
                                or prep.checked(['git', 'status', '--porcelain'])):
            raise ValueError('source changed during bundle preparation')
        if sha256(output / 'elf-linker') != identities['elf_linker']['sha256']:
            raise ValueError('guest linker changed during preparation')
        file_hashes = {}
        for path in sorted(output.rglob('*')):
            if path.is_file():
                rel = path.relative_to(output).as_posix()
                file_hashes[rel] = sha256(path)
        manifest = {'schema': schema, 'revision': revision, 'target': TARGET,
                    'profile': 'debug/test', 'lock_sha256': sha256(ROOT / 'Cargo.lock'),
                    'tools': versions, 'generated': generated, 'tests': expected_tests(),
                    'commands': prep.commands,
                    'files': file_hashes}
        if language_summary is not None:
            manifest['language_corpus'] = language_summary
        if stdlib_summary is not None:
            manifest['stdlib'] = stdlib_summary
        receipt = output / 'manifest.json'
        receipt.write_text(json.dumps(manifest, indent=2) + '\n', encoding='utf-8')
        print(f'bundle {output}\nrevision {revision}\nmanifest SHA-256 {sha256(receipt)}')
    finally:
        (work / 'commands.json').write_text(json.dumps(prep.commands, indent=2) + '\n', encoding='utf-8')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--spark-toolchain', type=Path, help='verified X1 descriptor on Linux AArch64')
    parser.add_argument('--zig', required=True, type=Path)
    parser.add_argument('--elf-linker', required=True, type=Path, help='native Linux ELF linker staged for the VM')
    parser.add_argument('--language-modules', nargs='+', help='canonical language corpus module dirs (e.g. 01_controls 02_basics)')
    parser.add_argument('--language-cases', nargs='+', help='specific canonical language corpus case IDs')
    parser.add_argument('--stdlib-spec', type=Path, help='PLAN-1063 stdlib test spec JSON (produces ace-linux-bundle/4)')
    parser.add_argument('--allow-dirty', action='store_true', help='allow uncommitted changes during dev iteration')
    args = parser.parse_args()
    try:
        prepare(args.out, args.zig.resolve(strict=True), args.elf_linker.resolve(strict=True),
                language_modules=args.language_modules, language_cases=args.language_cases,
                stdlib_spec=args.stdlib_spec, allow_dirty=args.allow_dirty,
                spark_toolchain=args.spark_toolchain)
    except (OSError, ValueError, subprocess.SubprocessError, host_tools.x1.CrossToolchainError) as error:
        parser.exit(2, f'ace-linux prepare: {error}\n')


if __name__ == '__main__':
    raise SystemExit(main())
