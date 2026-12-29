#!/usr/bin/env python3
"""Fixed Cargo packages/Rust namespaces, dispatched to the original runners.

No leaf catalog, source discovery cache, or inferred consumer graph is consumed.
"""
from __future__ import annotations

import argparse
import contextlib
from collections import defaultdict
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import struct
import subprocess
import uuid
import sys
import tempfile
import time
import tomllib

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / 'scripts'))
from ace_linux_suite import NAMESPACE as LINUX_NAMESPACE, check_platform as check_linux_platform, run_bundle
sys.path.insert(0, str(ROOT / 'scripts/test-governance'))
from process_capture import capture
from output_admission import admit_output, audit_suite_outputs


def write(path, value):
    temporary = path.with_name(path.name + '.tmp-' + uuid.uuid4().hex)
    try:
        with temporary.open('x', encoding='utf-8', newline='\n') as stream:
            stream.write(json.dumps(value, ensure_ascii=False, indent=2) + '\n')
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, path)
    finally:
        temporary.unlink(missing_ok=True)


QUICK = {'smoke', 'daily-core'}

# 2026-11-14 ruling: Linux-target legs and WSL cases are not run on Windows.
# These mixed cases stay in their groups; the Windows selection skips exactly
# these test paths (nextest `test(=path)`; 0.9.138 matches the path alone) and
# keeps the Windows twins.
# These Spark M7 integration targets consume ARM64 ELF executables and
# receipts. Keep the other tests in the same Cargo packages on Windows.
WINDOWS_SPARK_TARGETS = {
    'ace-aac-gen1-conformance': ('m7_c1_three_gen_certification',),
    'ace-a2x-rust': ('m7_aa2r_core_diff', 'm7_aa2r_full_diff', 'm7_aa2r_full_closure_recovery'),
}

WINDOWS_TARGET_EXCLUDES = (
    # AV: five Linux/macOS cross-target console/assembly cases (PLAN-1402 §9)
    'console_load_1041::vload_1041_in_axis_with_io_runs_on_a2py_both_targets',
    'console_load_1041::vload_1041_in_axis_selection_negatives',
    'stdlib_assembly_1043::stdlib_assembly_1043_linux_target_ignores_missing_windows_sdk',
    'stdlib_assembly_1043::stdlib_assembly_1043_store_roundtrip_keeps_assembly_identity',
    'mac_sysplat_1257::mac_1257_target_os_macos_assembles_and_compiles_sysplat_mac',
    # Native: thirteen Linux-target generation, admission and ISA-selection cases (PLAN-1400 r04)
    'mn_target::plan1385_tests::plan1385_v01_legacy_isa_doors_and_real_objects_are_unchanged',
    'mn_target::plan1385_tests::plan1385_v02_aarch64_is_identified_and_distinct',
    'mn_target::plan1385_tests::plan1385_v02_arm_runtime_stage_is_now_delivered',
    'mn_target::plan1385_tests::plan1385_v02_arm_stubs_are_distinct_from_legacy_support',
    'mn_target::plan1385_tests::plan1385_v02_linux_build_doors_refuse_aarch64_without_outputs',
    'mn_target::plan1385_tests::plan1385_v02_linux_doors_refuse_the_delivered_windows_target',
    'mn_target::plan1385_tests::plan1385_v02_x86_linux_request_passes_the_gate_into_the_legacy_pipeline',
    'mn_target::plan1385_tests::plan1385_v04_runtime_library_admission_refuses_foreign_machines',
    'mn_target::plan1385_tests::plan1385_v05_target_selection_is_independent_of_the_build_host',
    'mn_target::plan1385_tests::plan1385_v05_backend_availability_is_a_build_fact_not_a_permission',
    'mn_target::plan1385_tests::plan1385_v03_same_source_x86_a_arm_b_x86_a_keeps_a_and_never_shares_b',
    'mn_target::plan1385_tests::plan1385_v04_swapped_copies_are_refused_before_consumption_and_the_original_survives',
    'mn_target::plan1385_tests::plan1385_v04_declared_target_never_overrides_the_actual_file',
)


def configuration(path=None):
    raw = (path or ROOT / 'scripts/test-groups.toml').read_bytes()
    value = tomllib.loads(raw.decode('utf-8'))
    value['_sha256'] = hashlib.sha256(raw).hexdigest()
    groups = value['group']
    names = [g['name'] for g in groups]
    if value['schema'] != 1 or len(names) != len(set(names)) or not names:
        raise ValueError('invalid/duplicate fixed groups')
    for g in groups:
        if g['runner'] not in ('nextest', 'python', 'case') or g['domain'] not in ('legacy', 'ace'):
            raise ValueError('unknown fixed runner/domain')
        if 'timeout_seconds' in g and (type(g['timeout_seconds']) is not int or g['timeout_seconds'] <= 0):
            raise ValueError('invalid fixed group timeout_seconds')
        workspace = (ROOT / g['workspace']).resolve()
        if not workspace.is_relative_to(ROOT):
            raise ValueError('workspace escapes repository')
        if g['domain'] == 'legacy':
            allowed = {'case-parent'} if g['runner'] == 'nextest' else set()
            if g['workspace'].startswith('experimental/') or set(g['tools']) - allowed:
                raise ValueError('ACE tools/workspace in a legacy group')
    for g in groups:
        if g['name'] in QUICK:
            names = list(value['quick']['smoke'])
            if g['name'] == 'daily-core':
                names += value['quick']['daily']
            if not names or len(names) != len(set(names)):
                raise ValueError('missing or duplicate quick test')
            g['required_tests'] = names
            witnesses = ' or '.join(f'test(={name})' for name in names)
            g['expression'] = f'({witnesses}) and not test(/(^|::)performance::/)'
    linux = next((g for g in groups if g['name'] == 'ace-linux'), None)
    if linux is not None and (
            linux['domain'] != 'ace' or linux['runner'] != 'nextest'
            or linux.get('all') is not False or linux['tools']
            or 'ace-linux' in value['default']
            or any('ace-linux' in members for members in value.get('sets', {}).values())):
        raise ValueError('ace-linux must be an explicit-only ACE nextest group without local tool preparation')
    return value, {g['name']: g for g in groups}


def select(names, value, groups):
    if not names:
        names = value['default']
    if 'all' in names:
        if names != ['all']:
            raise ValueError('all cannot be mixed with another group')
        names = [name for name, g in groups.items() if g.get('all', name != 'daily')]
    sets = value.get('sets', {})
    names = [member for name in names for member in sets.get(name, [name])]
    if os.name == 'nt' and 'daily' in names and 'daily-core' in groups:
        names.append('daily-core')
    unknown = set(names) - groups.keys()
    if unknown:
        raise ValueError('unknown fixed group: ' + ', '.join(sorted(unknown)))
    return [groups[n] for n in dict.fromkeys(names)]


def invocations(groups, test_name=None):
    merged = {}
    for g in groups:
        distinct_tools = tuple(g['tools']) if g['domain'] == 'ace' else ()
        key = (g['runner'], g['workspace'], tuple(g['args']), g['domain'], distinct_tools,
               g.get('file'), g.get('suite'), g.get('check'), g.get('target'),
               bool(g.get('respect_default_filter')), g.get('timeout_seconds'), g['name'] == 'ace-linux')
        if key not in merged:
            merged[key] = {**g, 'tools': [], 'groups': [], 'expressions': [], 'config_file': config_file(g)}
        merged[key]['tools'] = list(dict.fromkeys(merged[key]['tools'] + g['tools']))
        merged[key]['groups'].append(g['name'])
        merged[key]['expressions'].append(g['expression'])
    for g in merged.values():
        expression = ' or '.join('(' + e + ')' for e in dict.fromkeys(g['expressions']))
        if g['domain'] == 'ace' and g['runner'] == 'nextest' and g['groups'] != ['ace-linux']:
            expression = '(' + expression + f') and not test(/{LINUX_NAMESPACE}/)'
        if os.environ.get('T3_MILESTONE') != '1':
            expression = '(' + expression + ') and not test(=tests::aavm2_t3::test_aavm2_t3_tower_milestone)'
        if os.name == 'nt' and g['runner'] == 'nextest':
            expression += ''.join(' and not test(=' + name + ')' for name in WINDOWS_TARGET_EXCLUDES)
            for package, binaries in WINDOWS_SPARK_TARGETS.items():
                if package in g['args'] and '--tests' in g['args']:
                    expression += ''.join(' and not binary(=' + b + ')' for b in binaries)
        g['expression'] = expression
    return narrow_tests(list(merged.values()), test_name)


def narrow_tests(plan, test_name):
    if test_name is None:
        return plan
    if not test_name or not all(char.isalnum() or char in '_:-./' for char in test_name):
        raise ValueError('unsupported test-name characters')
    daily_pair = {name for group in plan for name in group['groups']} == {'daily', 'daily-core'}
    for group in plan:
        group.pop('required_tests', None)
        if daily_pair:
            group['daily_navigation'] = True
        group['expression'] = '(' + group['expression'] + ') and test(' + test_name + ')'
    return plan


def owned_target_override():
    value = os.environ.get('CARGO_TARGET_DIR')
    if not value:
        return None
    target = Path(value).resolve()
    if not target.is_relative_to(ROOT):
        raise ValueError('CARGO_TARGET_DIR must stay inside this checkout')
    return target


def config_file(group):
    """The nextest configuration a nextest group loads (None: nextest defaults)."""
    args = group['args']
    return args[args.index('--config-file') + 1] if '--config-file' in args else None


def nextest_config_identity(group):
    """Path and bytes of the configuration the prepared segments must load."""
    if group['runner'] != 'nextest' or not group.get('config_file'):
        return None
    path = (ROOT / group['workspace'] / group['config_file']).resolve()
    return {'path': str(path), 'sha256': hashlib.sha256(path.read_bytes()).hexdigest()}


def nextest_args(group, ignored=False):
    args = [*group['args'], '--ignore-default-filter', '-E', group['expression']]
    if group['groups'] == ['ace-batch']:
        # Batch preserves a distinct target-dir for ace-av/test-case-batch features.
        args += ['--target-dir', str(ROOT / 'target/test-tools/batch')]
    elif group['workspace'].startswith('experimental/'):
        # Keep standalone experimental workspaces (e.g. experimental/ase-m0) isolated.
        args += ['--target-dir', str(ROOT / group['workspace'] / 'target')]
    elif group['domain'] == 'ace' and not any(g in ('ace-adapters', 'ace-facade') for g in group['groups']):
        # Promoted ACE groups share root target instead of inheriting outer CARGO_TARGET_DIR.
        args += ['--target-dir', str(ROOT / 'target')]
    elif owned_target_override():
        args += ['--target-dir', str(owned_target_override())]
    if 'aavm' in group['groups'] and os.environ.get('T3_MILESTONE') == '1':
        args[args.index('--config-file') + 1] = '.config/nextest-t3.toml'
    # Daily retains nextest's original default-filter and original applicability.
    if group['groups'] == ['daily'] or group.get('respect_default_filter'):
        args.remove('--ignore-default-filter')
    if ignored:
        args += ['--run-ignored', 'only']
    if os.name == 'nt' and len(subprocess.list2cmdline(args).encode('utf-16-le')) > 48000:
        raise ValueError('fixed group exceeds Windows argv budget; split Cargo targets explicitly')
    return args


def enumerate_rust(document, ignored=False, root=None):
    root = ROOT if root is None else Path(root).resolve()
    active, excluded = {}, []
    for binary, suite in document['rust-suites'].items():
        if suite.get('status') == 'skipped':
            continue
        if suite.get('cwd') and not Path(suite['cwd']).resolve().is_relative_to(root):
            raise ValueError('native test cwd escapes selected checkout')
        for name, case in suite['testcases'].items():
            if case['filter-match']['status'] != 'matches':
                continue
            row = {'binary': binary, 'test': name, 'ignored': case['ignored']}
            if bool(case['ignored']) != bool(ignored):
                excluded.append(row)
                continue
            event_name = suite['package-name'] + '::' + suite['binary-name'] + '$' + name
            if event_name in active:
                raise ValueError('duplicate actual nextest identity')
            active[event_name] = row
    return active, excluded


def terminal_results(raw, expected, allowed_skips=()):
    actual = {}
    skipped = []
    running = set()
    max_parallel = 0
    overlaps = []
    for line in raw.decode('utf-8', errors='replace').splitlines():
        try:
            row = json.loads(line)
        except ValueError:
            continue
        if row.get('type') != 'test' or row.get('event') not in ('started', 'ok', 'failed', 'ignored'):
            continue
        name = row['name']
        if row['event'] == 'started':
            # libtest compatibility includes synthetic started -> ignored
            # pairs for tests filtered out before process execution.
            if name in allowed_skips and name not in expected:
                continue
            if name not in expected or name in running or name in actual:
                raise ValueError('unexpected/duplicate test start: ' + name)
            if running and len(overlaps) < 8:
                overlaps.append([sorted(running)[0], name])
            running.add(name)
            max_parallel = max(max_parallel, len(running))
            continue
        if row['event'] == 'ignored' and name in allowed_skips and name not in expected:
            if name in skipped:
                raise ValueError('duplicate unselected terminal: ' + name)
            skipped.append(name)
            continue
        if name not in expected or name in actual:
            raise ValueError('extra/duplicate terminal test result: ' + name)
        actual[name] = row
        running.discard(name)
    missing = set(expected) - actual.keys()
    errors = []
    if missing:
        errors.append('missing actual test terminals: ' + ', '.join(sorted(missing)))
    if any(r['event'] != 'ok' for r in actual.values()):
        errors.append('failed or unexpectedly skipped test')
    return {'results': actual, 'not_run': sorted(missing), 'native_unselected': skipped,
            'max_parallel_tests_observed': max_parallel, 'overlapping_tests': overlaps, 'errors': errors}


def invoke(argv, cwd, env, output, label, timeout=1800, preparation=False):
    profile = {}
    if label == 'run' and env.get('AUTO_TEST_PROCESS_PROFILE') == '1':
        if os.name != 'nt':
            raise ValueError('process profiling requires Windows Job accounting')
        profile['process_profile'] = output / 'run.processes.json'
    result = capture(argv, cwd=cwd, env=env, timeout=timeout,
                     compiler_auxiliary_cleanup=preparation, **profile)
    (output / (label + '.stdout')).write_bytes(result.stdout)
    (output / (label + '.stderr')).write_bytes(result.stderr)
    record = {'argv': [str(a) for a in argv], 'cwd': str(cwd), 'exit': result.returncode,
              'meter': result.measurement, 'stdout': label + '.stdout', 'stderr': label + '.stderr',
              'effective_env_sha256': hashlib.sha256(json.dumps(sorted(env.items())).encode()).hexdigest()}
    write(output / (label + '.command.json'), record)
    if result.returncode:
        sys.stderr.write(result.stderr.decode('utf-8', errors='replace')[-5000:])
    return result, record


def source_bindings(document, expected, output, inventory_runner=None, *, tool_receipts=()):
    """Current selected wrappers' original input/check contract, shared by admission."""
    bound = [dict(r, recipe='language') for r in expected.values()]
    wrapper_names = ('tests::vm_file_tests::', 'tests::a2r_tests::', 'tests::a2c_tests::',
                     'tests::a2ts_tests::', 'tests::cookbook_vm_tests::')
    needs_bindings = any(r['binary'] == 'auto-lang' and r['test'].startswith(wrapper_names) for r in bound)
    if needs_bindings:
        from input_inventory import discover_inputs, attach_inputs, verify_inputs
        executable = 'auto-case.exe' if os.name == 'nt' else 'auto-case'
        parents = [row for row in tool_receipts if row.get('tool') == 'case-parent'
                   and row.get('path') and Path(row['path']).name == executable]
        if len(parents) != 1:
            raise ValueError('PREPARATION_REQUIRED: legacy wrapper selection needs one case-parent receipt')
        parent = Path(parents[0]['path'])
        if (not parent.is_absolute()
                or not parent.resolve().is_relative_to((ROOT / 'target/test-groups/prepared').resolve())
                or parent.parent.name != 'case-parent' or not parent.is_file()
                or hashlib.sha256(parent.read_bytes()).hexdigest() != parents[0].get('sha256')):
            raise ValueError('PREPARATION_REQUIRED: legacy input inventory case-parent artifact missing or changed')
        inventories = output / 'inputs'; inventories.mkdir(parents=True)
        records = discover_inputs(inventories, document, inventory_runner, case_parent=parent)
        binding_set = {'obligations': bound}
        attach_inputs(binding_set, {'inputs': records}, inventories)
        # PLAN-1066 T-08: the document-identity cross-check is an ACTIVE gate
        # (it used to be an uncalled helper that re-derived oracles from the
        # retired sidecars).
        verify_inputs(binding_set)
        bound = binding_set['obligations']
    return bound


def msvc_paths(raw, original_path):
    values = {}
    for line in raw.decode('utf-16le').splitlines():
        name, _, value = line.partition('=')
        if name.upper() in ('INCLUDE', 'LIB', 'LIBPATH', 'PATH') and value:
            values[name.upper()] = value
    if len(values) != 4 or not original_path or values['PATH'].count(original_path) != 1:
        return None
    values['prefix'], values['suffix'] = values.pop('PATH').split(original_path)
    return values


def seed_rust_paths(env, output):
    if any(name in env for name in ('RUSTC', 'AC741_RUSTC', 'AC741_RUST_LLD')):
        return
    compiler = shutil.which('rustc', path=env.get('PATH'))
    rustup = shutil.which('rustup', path=env.get('PATH'))
    try:
        if not compiler or not rustup or not os.path.samefile(compiler, rustup):
            return
        result = capture([compiler, '--print', 'sysroot'], cwd=ROOT, env=env,
                         timeout=30, output_cap=128 << 10, error_cap=1 << 20)
        if result.measurement:
            write(output / 'rust-sysroot.meter.json', result.measurement)
        if result.returncode:
            return
        root = Path(result.stdout.decode('utf-8').strip())
        rustc = root / 'bin/rustc.exe'
        linker = root / 'lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe'
        if root.is_absolute() and rustc.is_file() and linker.is_file():
            # Changing RUSTC here would invalidate the native runtime build keys
            # recorded during preparation, including build-free debug runs.
            env['AC741_RUST_LLD'] = str(linker)
            return str(linker)
    except (OSError, UnicodeError):
        return


def immutable_tools(env, receipts, linker):
    """Offer only verified worker paths and the default sysroot linker, never digests."""
    workers = {value for name, value in env.items() if name.endswith('_WORKER')}
    paths = {row['path'] for row in receipts
             if row.get('path') in workers and row.get('sha256') and row['path'].endswith('.exe')}
    if linker:
        paths.add(linker)
    return os.pathsep.join(sorted(path for path in paths
                                  if Path(path).is_absolute() and os.pathsep not in path and '"' not in path))


def seed_msvc_paths(env, output):
    if any(env.get(key) for key in ('AUTOABI_MSVC_CL', 'A2C_VCVARS64', 'VSCMD_VER', 'INCLUDE', 'LIB', 'LIBPATH')):
        return
    locator = Path(r'C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe')
    if not locator.is_file():
        return

    def probe(name, argv):
        result = capture(argv, cwd=ROOT, env=env, timeout=30, output_cap=128 << 10, error_cap=1 << 20)
        if result.measurement:
            write(output / (name + '.meter.json'), result.measurement)
        return result.stdout if result.returncode == 0 else b''

    try:
        location = probe('msvc-locator', [locator, '-latest', '-products', '*', '-requires',
                                         'Microsoft.VisualStudio.Component.VC.Tools.x86.x64',
                                         '-property', 'installationPath', '-utf8']).decode('utf-8-sig').strip()
        if not Path(location).is_absolute() or any(char in location for char in '"&|<>^%!\r\n'):
            return
        script = Path(location) / 'VC/Auxiliary/Build/vcvars64.bat'
        digest = hashlib.sha256(script.read_bytes()).hexdigest()
        raw = probe('msvc-setup', ['cmd.exe', '/d', '/u', '/c', 'call', script, '>nul',
                                   '&&', 'set', 'INCLUDE', '&&', 'set', 'LIB', '&&', 'set', 'PATH'])
        paths = msvc_paths(raw, env.get('PATH'))
        if paths and hashlib.sha256(script.read_bytes()).hexdigest() == digest:
            env['ACE_TEST_MSVC_PATHS'] = json.dumps(dict(paths, script=str(script), sha256=digest))
    except (OSError, UnicodeError):
        return


PURE_MODULES = {
    'av_owned_semantics': (25, 'b8f4512beab39dde7de0f3b70364ffc412213eb5d51afbb84ae7e2aec68c134f'),
    'av_closures_semantics': (33, 'a289e20e4ae85c876b79befcc3f3b43ed434317c9f1fa3d8d4494d5753e3f88e'),
}


def pure_command(module, extraction, document, expected):
    count, digest = PURE_MODULES[module]
    source = ROOT / 'crates/av/tests/cases' / (module + '.rs')
    if hashlib.sha256(source.read_bytes().replace(b'\r\n', b'\n')).hexdigest() != digest:
        raise ValueError('pure module changed; review isolation before batching')
    binary = 'ace-av::conformance'
    if len(expected) != count or any(row['binary'] != binary or row['ignored']
                                     or not row['test'].startswith(module + '::') for row in expected.values()):
        raise ValueError('pure batch selection drift')
    suite = document['rust-suites'][binary]
    executable = Path(suite['binary-path']).resolve(strict=True)
    if not executable.is_relative_to(Path(extraction).resolve() / 'target'):
        raise ValueError('pure batch binary outside the prepared extraction')
    return [str(executable), '--test-threads=1', '--format', 'pretty', '--color', 'never',
            '--exact', *sorted(row['test'] for row in expected.values())], Path(suite['cwd'])


def pure_terminals(raw, expected):
    names = {row['test']: key for key, row in expected.items()}
    events = []
    lines = raw.decode('utf-8', errors='replace').splitlines()
    for line in lines:
        if not line.startswith('test '):
            continue
        name, separator, status = line[5:].partition(' ... ')
        if not separator:
            continue
        if name not in names or status not in ('ok', 'FAILED'):
            raise ValueError('unexpected pure batch terminal: ' + line[:200])
        events.append(json.dumps(dict(type='test', name=names[name], event='ok' if status == 'ok' else 'failed')))
    result = terminal_results('\n'.join(events).encode(), expected)
    summary = f'test result: ok. {len(expected)} passed; 0 failed; 0 ignored; 0 measured; '
    if not any(line.startswith(summary) for line in lines):
        result['errors'].append('missing successful libtest batch summary')
    result['max_parallel_tests_observed'] = int(bool(events))
    result['pure_batch'] = True
    return result


def extracted_build(extraction, document):
    target = (Path(extraction) / 'target').resolve(strict=True)
    if target.parent != Path(extraction).resolve(strict=True):
        raise ValueError('archive target escapes temporary extraction')
    listed = Path(document['rust-build-meta']['target-directory']).resolve(strict=True)
    if listed != target:
        raise ValueError('discovery target differs from prepared extraction')
    for suite in document['rust-suites'].values():
        binary = Path(suite['binary-path']).resolve(strict=True)
        if not binary.is_relative_to(target) or not binary.is_file():
            raise ValueError('discovery binary outside prepared extraction')
    inputs = ['--target-dir-remap', str(target)]
    for kind in ('cargo', 'binaries'):
        path = (target / 'nextest' / f'{kind}-metadata.json').resolve(strict=True)
        if not path.is_relative_to(target) or not path.is_file():
            raise ValueError('missing or external prepared metadata')
        inputs.extend([f'--{kind}-metadata', str(path)])
    return inputs


def run_rust(group, output, env, ignored=False, discover_only=False, archive=None, *, tool_receipts=(),
             pure_batch=None, extraction=None):
    env = dict(env)
    env.pop('CARGO_TARGET_DIR', None)
    cwd = ROOT / group['workspace']
    # A Rustup Cargo shim inserts RUSTUP_TOOLCHAIN before invoking nextest.
    # In debug prepared mode, keep the same compiler environment used by the
    # runtime warm-up, which also runs directly without a Cargo parent.
    nextest = ['cargo', 'nextest']
    if archive is not None and env.get('ACE_FIXED_TEST_RUNTIME_MODE') == 'run-debug':
        nextest = ['cargo-nextest', 'nextest']
    if archive is not None:
        # A nextest archive carries binaries and metadata, never the config file:
        # without it a prepared run silently drops every resource rule (group
        # bounds, memory tiers, slow-timeout) that the ordinary run applies.
        config = ['--config-file', group['config_file']] if group.get('config_file') else []
        filters = [] if group.get('respect_default_filter') or group['groups'] == ['daily'] else ['--ignore-default-filter']
        # The read-only input inventory runs one lib test binary. A prepared
        # listing names it inside nextest's short-lived archive extraction, so
        # the inventory runs the same source-bound binary out of the archive.
        inventory_runner = ([*nextest, 'run', '--archive-file', archive['path'],
                             '--workspace-remap', str(cwd), *config,
                             '--run-ignored', 'only', '-E',
                             'test(=tests::vm_file_tests::inventory_vm_cache_read_only)'], cwd)
        listing_argv = [*nextest, 'list', '--archive-file', archive['path'],
                        '--workspace-remap', str(cwd), *config, *filters,
                        '-E', group['expression'], '--run-ignored', 'all', '--message-format', 'json']
    else:
        args = nextest_args(group, ignored)
        # One real enumeration per compatible Cargo configuration, not per leaf.
        listing_args = args[:-2] if ignored else args
        listing_argv = ['cargo', 'nextest', 'list', *listing_args, '--run-ignored', 'all', '--message-format', 'json']
        inventory_runner = None
    if pure_batch:
        module, extraction = pure_batch
    if extraction is not None:
        listing_argv += ['--extract-to', str(extraction)]
    listing, prep = invoke(listing_argv, cwd, env, output, 'discovery', preparation=True)
    if listing.returncode:
        raise ValueError('selected Cargo target discovery/build failed')
    document = json.loads(listing.stdout)
    expected, excluded = enumerate_rust(document, ignored)
    required = group.get('required_tests')
    if required:
        names = sorted(row['test'] for row in expected.values())
        if names != sorted(required):
            raise ValueError('quick coverage drift: ' + str(sorted(set(names) ^ set(required))))
    if group['domain'] == 'legacy':
        ace_prefixes = ('test_cases::ac', 'test_cases::abi::', 'test_cases::sema::', 'test_cases::ace_',
                        'tests::ac_', 'tests::ace_', 'tests::av_', 'tests::probe_adapter', 'tests::a2r_hir_892')
        if any(row['test'].startswith(ace_prefixes) for row in expected.values()):
            raise ValueError('ACE host tests leaked into a legacy group; fix feature/target ownership before execution')
    if discover_only:
        return {'outcome': 'DISCOVERED', 'executed': 0, 'selected': list(expected.values()),
                'excluded': excluded, 'preparation': prep}
    if not expected:
        if group.get('daily_navigation') or excluded or (group['expressions'] == ['all()'] and not any(s.get('testcases') for s in document['rust-suites'].values())):
            return {'outcome': 'NOT_APPLICABLE', 'executed': 0, 'excluded': excluded, 'preparation': prep}
        raise ValueError('fixed group selected zero actual tests')
    # Preserve original wrapper child identities using their existing read-only
    # inventories, only when selected tests actually consume those wrappers.
    bound = source_bindings(document, expected, output, inventory_runner, tool_receipts=tool_receipts)
    trace = output / 'trace'; trace.mkdir()
    trace_id = 'fixed-invocation'
    env = {**env, 'AUTO_TEST_TRACE_DIR': str(trace.resolve()), 'AUTO_TEST_TRACE_MODULE': trace_id}
    env = {**env, 'NEXTEST_EXPERIMENTAL_LIBTEST_JSON': '1'}
    if archive is not None:
        inputs = (extracted_build(extraction, document) if extraction is not None and not pure_batch
                  else ['--archive-file', archive['path'], '--archive-format', 'tar-zst'])
        argv = [*nextest, 'run', *inputs, '--workspace-remap', str(cwd), *config,
                *filters, '-E', group['expression'],
                '--no-fail-fast', '--no-tests', 'fail',
                '--message-format', 'libtest-json-plus', '--message-format-version', '0.1']
        if ignored:
            argv += ['--run-ignored', 'only']
    else:
        argv = ['cargo', 'nextest', 'run', *args, '--no-fail-fast', '--no-tests', 'fail',
                '--message-format', 'libtest-json-plus', '--message-format-version', '0.1']
    # Native resources/nextest isolation remain in the original configuration.
    env.pop('ACE_TEST_MSVC_PATHS', None)
    env.pop('ACE_TEST_IMMUTABLE_TOOLS', None)
    linker = None
    env.pop('AUTO_TEST_FILE_DIR', None)
    env.pop('ACE_TEST_STAGE_DIR', None)
    if env.get('ACE_TEST_STAGE_PROFILE') == '1' and env.get('AUTO_TEST_DOMAIN') == 'ace':
        stage_dir = output / 'stages'
        stage_dir.mkdir()
        env['ACE_TEST_STAGE_DIR'] = str(stage_dir.resolve())
    if env.get('AUTO_TEST_FILE_PROFILE') == '1' and env.get('AUTO_TEST_DOMAIN') == 'ace':
        file_dir = output / 'file-reads'
        file_dir.mkdir()
        env['AUTO_TEST_FILE_DIR'] = str(file_dir.resolve())
    if pure_batch:
        argv, cwd = pure_command(module, extraction, document, expected)
    elif (os.name == 'nt' and archive is not None and not ignored and len(expected) > 1
            and group['groups'] in (['ace-workspace'], ['ace-a2x'], ['ace-av'])):
        linker = seed_rust_paths(env, output)
        seed_msvc_paths(env, output)
    if (os.name == 'nt' and archive is not None and not ignored and not pure_batch
            and group['groups'] in (['ace-workspace'], ['ace-adapters'], ['ace-batch'])
            and env.get('ACE_TEST_REHASH') != '1'):
        paths = immutable_tools(env, tool_receipts, linker)
        if paths:
            env['ACE_TEST_IMMUTABLE_TOOLS'] = paths
    result, execution = invoke(argv, cwd, env, output, 'run', timeout=group.get('timeout_seconds') or (14400 if os.environ.get('T3_MILESTONE') == '1' else 1800))
    known = {suite['package-name'] + '::' + suite['binary-name'] + '$' + name
             for suite in document['rust-suites'].values() for name in suite.get('testcases', {})}
    terminals = (pure_terminals(result.stdout, expected) if pure_batch
                 else terminal_results(result.stdout, expected, known - expected.keys()))
    from execution_trace import collect, validate_bindings
    children = collect(trace, trace_id)
    child_validation = validate_bindings(bound, children)
    if not child_validation['valid']:
        terminals['errors'].extend(child_validation['errors'])
    return {'outcome': 'PASS' if result.returncode == 0 and not terminals['errors'] else 'FAIL',
            'executed': len(terminals['results']), 'selected': list(expected.values()),
            'excluded': excluded, 'preparation': prep, 'execution': execution,
            'bound_inputs': bound, 'child_observations': children, 'child_validation': child_validation, **terminals}


def run_python(group, output, env, discover_only=False):
    path = ROOT / group['file']
    if not path.resolve().is_relative_to(ROOT):
        raise ValueError('Python target escapes repository')
    base = [sys.executable, str(ROOT / 'scripts/test-governance/python_tests.py'), '--file', str(path)]
    listing, discovery = invoke([*base, '--list'], ROOT, env, output, 'discovery')
    if listing.returncode:
        raise ValueError('Python target discovery failed')
    declared = json.loads(listing.stdout)['tests']
    if discover_only:
        return {'outcome': 'DISCOVERED', 'executed': 0, 'selected': declared}
    active = [r['id'] for r in declared if not r['ignored']]
    if not active:
        return {'outcome': 'NOT_APPLICABLE', 'executed': 0, 'excluded': declared}
    argv = [*base]
    for name in active:
        argv += ['--case', name]
    # Windows argv relief: hand the exact case list via a file when the
    # inline form would cross the OS command-line limit (PLAN-1000: the
    # arch acceptance suite outgrew the 32K ceiling).
    import subprocess as _sp
    if os.name == 'nt' and len(_sp.list2cmdline(argv).encode('utf-16-le')) > 30000:
        case_file = output / 'python-cases.txt'
        case_file.write_text(chr(10).join(active), encoding='utf-8')
        argv = [*base, '--case-file', str(case_file)]
    result, execution = invoke(argv, ROOT, env, output, 'run')
    reports = [json.loads(line) for line in result.stdout.decode().splitlines() if line.startswith('{')]
    if len(reports) != 1 or reports[0].get('selected') != active or reports[0].get('executed') != len(active):
        raise ValueError('Python execution incomplete or missing original result')
    report = reports[0]
    valid = result.returncode == 0 and not any(report[k] for k in ('skipped', 'failures', 'errors'))
    return {'outcome': 'PASS' if valid else 'FAIL', 'execution': execution, 'executed': len(active),
            'report': report, 'preparation': discovery, 'excluded': [r for r in declared if r['ignored']]}


def case_inventory(group, output, env):
    binary = env.get('AUTO_FIXED_CASE_PARENT') or str(ROOT / 'target/debug' / ('auto-case.exe' if os.name == 'nt' else 'auto-case'))
    suite = str(ROOT / group['suite'])
    inventory, _ = invoke([binary, 'inventory', '--suite', suite], ROOT, env, output, 'inventory')
    if inventory.returncode:
        raise ValueError('TestCase inventory failed')
    inventory_document = json.loads(inventory.stdout)
    if inventory_document.get('schema') != 'test-case-inventory/1' or not inventory_document.get('checks'):
        raise ValueError('unsupported or empty TestCase inventory')
    checks = inventory_document['checks']
    # PLAN-1078: an optional per-group `check` selector narrows the view to
    # the named check ids (e.g. the public corpus AV view runs `--check av`
    # only; legacy-reference rows stay with the explicit avm comparison).
    check_filter = group.get('check')
    target_filter = group.get('target')
    if check_filter:
        checks = [c for c in checks if c['check'] == check_filter]
    if target_filter == 'av':
        checks = [c for c in checks if c['adapter'] == 'probe' and c['action'] == 'run'
                  and (c['recipe'] or '').startswith('ac-av/')]
        if not any(c['state'] == 'RUN' for c in checks):
            raise ValueError('AV target selection has no active check')
    # PLAN-1115: the public language corpus A2R view — exactly the
    # language-run recipe's probe/run checks (not the 892 golden suites).
    if target_filter == 'a2r':
        checks = [c for c in checks if c['adapter'] == 'probe' and c['action'] == 'run'
                  and (c['recipe'] or '') == 'ac-a2r/hir-language-run-v1']
        if not any(c['state'] == 'RUN' for c in checks):
            raise ValueError('A2R target selection has no active check')
    if target_filter == 'gen1':
        checks = [c for c in checks if c['adapter'] == 'probe' and c['action'] == 'run'
                  and c['recipe'] == 'ac-aac-gen1/native-run-v1']
        if not any(c['state'] == 'RUN' for c in checks):
            raise ValueError('Gen1 target selection has no active check')
    # PLAN-1144: the direct AC view — the scalar MIR-native recipe's rows
    # (the shared Auto source through the checked frontend and Typed MIR to
    # the native backend). Gen1 rows keep their own view.
    if target_filter == 'ac':
        checks = [c for c in checks if c['adapter'] == 'probe' and c['action'] == 'run'
                  and c['recipe'] in ('ac/mir-native-scalar-v1',
                                      'ac/mir-native-language-v1')]
        if not any(c['state'] == 'RUN' for c in checks):
            raise ValueError('direct AC target selection has no active check')
    return binary, suite, checks


def run_case(group, output, env, prepared, discover_only=False, source_state=None, prepared_entry=None):
    from prepare_tools import prepare, case_tools
    from case_artifacts import create_runtime, archive_runtime
    if prepared_entry is None:
        extra, _ = prepare(ROOT, ['case-parent'], output / 'tools', prepared, source_state)
        env.update(extra)
    if prepared_entry is not None:
        # Replay: the bound parent and every selected tool come from the entry.
        if not env.get('AUTO_FIXED_CASE_PARENT'):
            raise ValueError('PREPARATION_REQUIRED: unbound case-parent in the prepared entry')
    binary, suite, checks = case_inventory(group, output, env)
    check_filter, target_filter = group.get('check'), group.get('target')
    if discover_only:
        return {'outcome': 'DISCOVERED', 'executed': 0, 'selected': checks}
    if not any(row['state'] == 'RUN' for row in checks):
        return {'outcome': 'NOT_APPLICABLE', 'executed': 0, 'excluded': checks}
    tools = case_tools([{'adapter': r['adapter'], 'case_recipe': r['recipe']} for r in checks if r['state'] == 'RUN'])
    if group['domain'] != 'ace' and set(tools) - {'case-parent'}:
        raise ValueError('legacy suite requested ACE tools; correct its explicit group')
    receipts = []
    if prepared_entry is None:
        extra, receipts = prepare(ROOT, tools, output / 'tools', prepared, source_state)
        env.update(extra)
    elif not set(tools).issubset(prepared_entry['tools']):
        raise ValueError('PREPARATION_REQUIRED: selected TestCase tool set was not prepared')
    elif prepared_entry is not None:
        from prepare_tools import configured_tools
        bindings = configured_tools(ROOT)
        for name in tools:
            binding = bindings[name].get('env')
            if binding and not env.get(binding):
                raise ValueError('PREPARATION_REQUIRED: unbound prepared tool environment: ' + name)
    runtime = create_runtime()
    run_argv = [binary, 'run', '--suite', suite, '--out', str(runtime.path)]
    if check_filter:
        run_argv += ['--check', check_filter]
    if target_filter:
        run_argv += ['--target', target_filter]
    result, execution = invoke(run_argv, ROOT, env, output, 'run')
    report = json.loads((runtime.path / 'report.json').read_text(encoding='utf-8'))
    overrides = json.loads((ROOT / 'scripts/test-governance/case-control-oracles.json').read_text())['overrides']
    expectations = {(c['case'], c['check']): 'PASS' for c in checks if c['state'] == 'RUN'}
    for row in overrides:
        if any(c['suite'] == row['suite'] for c in checks) and (row['case'], row['check']) in expectations:
            expectations[(row['case'], row['check'])] = row['expected_status']
    selected_report_rows = [r for r in report['results'] if r['status'] not in ('NOT_RUN', 'SKIP')]
    actual = {(r['case'], r['check']): r for r in selected_report_rows}
    valid = len(actual) == len(selected_report_rows) and actual.keys() == expectations.keys()
    valid = valid and not report['load_errors'] and not report['coverage_gaps']
    if target_filter:
        valid = valid and report.get('selected_target') == target_filter
    for key, status in expectations.items():
        row = actual.get(key, {})
        valid = valid and row.get('status') == status and (status != 'FAIL' or bool(row.get('mismatches')))
        original = next(c for c in checks if (c['case'], c['check']) == key)
        valid = valid and row.get('identity', {}).get('source') == original['source_sha256']
        valid = valid and row.get('identity', {}).get('oracle') == original['oracle_sha256']
    expected_exit = 1 if 'FAIL' in expectations.values() else 0
    if check_filter:
        # Explicit per-check selection: the suite report's exit code is 1
        # whenever NOT_RUN rows exist (the F-04 partial-run gate), so the
        # view gate judges only the selected rows' status — a selected FAIL
        # is still red through the per-row check above.
        valid = valid and not any(row.get('status') == 'FAIL' for row in actual.values())
    else:
        valid = valid and result.returncode == expected_exit
    artifacts = archive_runtime(runtime, output, 0)
    artifacts['report'] = str(Path(artifacts['root']) / 'report.json')
    return {'outcome': 'PASS' if valid else 'FAIL', 'execution': execution,
            'executed': len(actual), 'checks': report['results'], 'artifacts': artifacts, 'tools': receipts}


def checkout_state():
    """Run provenance and a write-during-test guard, not a discovery/cache identity."""
    # Root-workspace conformance targets and embedded language inputs
    # can change without a commit or any change under crates/.
    scope = ['crates', 'test', 'tests', 'stdlib', 'grammars', 'experimental', 'scripts',
             '.cargo', '.config', 'Cargo.toml', 'Cargo.lock']
    head = subprocess.check_output(['git', '-C', str(ROOT), 'rev-parse', 'HEAD']).strip()
    diff = subprocess.check_output(['git', '-C', str(ROOT), 'diff', 'HEAD', '--binary', '--', *scope])
    paths = subprocess.check_output(['git', '-C', str(ROOT), 'ls-files', '--others', '--exclude-standard', '--', *scope]).decode().splitlines()
    pending = [(p, hashlib.sha256((ROOT / p).read_bytes()).hexdigest()) for p in paths if (ROOT / p).is_file()]
    return hashlib.sha256(head + diff + json.dumps(pending).encode()).hexdigest()


@contextlib.contextmanager
def execution_lease(root=None):
    """One execution lease per tree; `root` defaults to this checkout (ROOT)."""
    root = ROOT if root is None else Path(root).resolve()
    active = root / 'target/test-groups/active'
    # PLAN-1014 T-05（B-07，D-1001-R3）：获取=原子独占 mkdir；遇存量租约先验
    # 证归属/身份，仅本树+确认死亡才在互斥重验下恢复；活/未知/外树一律拒绝。
    while True:
        try:
            active.mkdir(parents=True, exist_ok=False)
            break
        except FileExistsError:
            _reclaim_dead_lease(active, root)
    try:
        (active / 'owner.json').write_text(json.dumps({'pid': os.getpid(), 'root': str(root)}))
    except BaseException:
        with contextlib.suppress(OSError):
            active.rmdir()
        raise
    try:
        yield
    finally:
        try:
            (active / 'owner.json').unlink()
            active.rmdir()
        except OSError as error:
            raise ValueError(f'fixed-test lease cleanup failed for {active}: {error}') from error


def _lease_owner(path):
    """Read a lease owner document; anything unreadable fails closed."""
    try:
        data = json.loads(path.read_text(encoding='utf-8'))
        return int(data['pid']), str(data['root'])
    except (ValueError, TypeError, KeyError, OSError) as error:
        raise ValueError(
            f'existing execution lease is unreadable/invalid (fail closed; verify no '
            f'runner is active, then remove manually): {path}') from error


def _reclaim_dead_lease(active, root):
    """Validate an existing lease and recover it only when it belongs to `root`
    and its owner pid is confirmed dead (mutual exclusion via the atomic
    rename itself, re-validated inside the quarantine)."""
    from build_storage import process_alive
    pid, owner_root = _lease_owner(active / 'owner.json')
    if Path(owner_root).resolve() != root:
        raise ValueError(
            f'existing execution lease belongs to another tree ({owner_root}); refusing to touch it')
    if process_alive(pid):
        raise ValueError(
            f'fixed-test execution lease held by live pid {pid} (root {root}); not reclaiming')
    entries = sorted(entry.name for entry in active.iterdir())
    if entries != ['owner.json']:
        raise ValueError(
            f'existing execution lease carries unknown content {entries}; refusing to recover')
    quarantine = active.with_name(f'active.dead-{pid}')
    if quarantine.exists():
        raise ValueError(
            f'dead-lease quarantine already exists; inspect and remove manually: {quarantine}')
    try:
        os.rename(active, quarantine)
    except FileNotFoundError:
        return  # a concurrent session reclaimed it first; retry the mkdir
    try:
        # A racing new owner may have taken the directory between the read and
        # the rename; restore it untouched and let the retry loop re-validate.
        reclaimed_pid, reclaimed_root = _lease_owner(quarantine / 'owner.json')
        if (reclaimed_pid, Path(reclaimed_root).resolve()) != (pid, root):
            os.rename(quarantine, active)
            return
    except BaseException:
        with contextlib.suppress(OSError):
            os.rename(quarantine, active)
        raise
    import shutil
    shutil.rmtree(quarantine)


PREPARED_SCHEMA = 'fixed-test-prepared/1'
PREPARED_ROOT = ROOT / 'target/test-groups/prepared'
_HOST_IDENTITY = None


def host_identity():
    """Host OS, CPU architecture, and rustc host triple for prepared manifests."""
    global _HOST_IDENTITY
    if _HOST_IDENTITY is None:
        rustc_host = 'unknown'
        try:
            out = subprocess.check_output(['rustc', '-vV'], text=True, stderr=subprocess.DEVNULL)
            for line in out.splitlines():
                if line.startswith('host:'):
                    rustc_host = line.split(':', 1)[1].strip()
                    break
        except (OSError, subprocess.SubprocessError):
            pass
        _HOST_IDENTITY = {
            'system': platform.system(),
            'machine': platform.machine(),
            'rustc_host': rustc_host,
        }
    return dict(_HOST_IDENTITY)


def verify_native_artifact_arch(path):
    """On Linux, reject foreign-architecture ELF or PE/COFF tool artifacts pre-spawn."""
    if os.name == 'nt' or platform.system() != 'Linux':
        return
    expected_machine = {'aarch64': 183, 'arm64': 183, 'x86_64': 62, 'amd64': 62}.get(platform.machine().lower())
    with path.open('rb') as stream:
        header = stream.read(20)
    if header[:2] == b'MZ':
        raise ValueError('PREPARATION_REQUIRED: prepared tool artifact is PE/COFF, not native ELF: ' + str(path))
    if header[:4] == b'\x7fELF':
        if len(header) < 20 or header[4] != 2 or header[5] != 1:
            raise ValueError('PREPARATION_REQUIRED: prepared tool artifact is not little-endian ELF64: ' + str(path))
        machine = struct.unpack_from('<H', header, 18)[0]
        if expected_machine is not None and machine != expected_machine:
            raise ValueError(
                f'PREPARATION_REQUIRED: prepared tool ELF architecture mismatch '
                f'(expected e_machine={expected_machine}, got {machine}): {path}')


def find_matching_manifest(names):
    """Newest verified in-tree preparation that covers every requested ACE group."""
    if not PREPARED_ROOT.is_dir():
        return None
    wanted = set(names)
    candidates = sorted(PREPARED_ROOT.glob('*/prepared.json'),
                        key=lambda path: path.stat().st_mtime, reverse=True)
    for path in candidates:
        try:
            manifest = json.loads(path.read_text(encoding='utf-8'))
            if manifest.get('debug_tools'):
                continue
            covered = {name for entry in manifest.get('invocations', []) for name in entry.get('groups', [])}
            if not wanted <= covered:
                continue
            verify_prepared(manifest)
        except (ValueError, OSError):
            continue
        return path, manifest
    return None


def archive_args(group):
    """Group args with run-only options removed (archive builds, it never runs)."""
    out, skip = [], False
    for value in group['args']:
        if skip:
            skip = False
            continue
        if value == '-E':
            skip = True
            continue
        out.append(value)
    return out


def file_sha256(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def build_archive(group, output, env, index):
    cwd = ROOT / group['workspace']
    target = (output / ('archive-%d.tar.zst' % index)).resolve()
    result, record = invoke(['cargo', 'nextest', 'archive', *archive_args(group),
                             '--archive-file', str(target)],
                            cwd, env, output, 'archive-%d' % index, preparation=True)
    if result.returncode:
        raise ValueError('selected Cargo target archive preparation failed')
    return {'path': str(target), 'sha256': file_sha256(target),
            'bytes': target.stat().st_size, 'argv': record['argv']}


def prepare_plan(plan, output, summary, args):
    """Explicit preparation: build every selected configuration once, run nothing."""
    from prepare_tools import case_tools, configured_tools, prepare, tool_identity, toolchain_marker
    before = checkout_state()
    summary['source_state'] = before
    output.mkdir(parents=True, exist_ok=True)
    write(output / 'selection.json', summary)
    tools = configured_tools(ROOT, args.debug_tools)
    prepared = set()
    manifest = {'schema': PREPARED_SCHEMA, 'driver': 'scripts/fixed-tests.py',
                'config_sha256': summary['config_sha256'], 'source_state': before,
                'toolchain': toolchain_marker(), 'host': host_identity(),
                'created_at': time.strftime('%Y-%m-%dT%H:%M:%S'),
                'debug_tools': args.debug_tools, 'invocations': []}
    started = time.monotonic()
    entries = []
    # Phase 1 — archives. `cargo nextest archive` builds with nextest's `test`
    # profile into the same target dir, which REBUILDS (and rewrites) any
    # binary a tool preparation just produced. Build every archive first, then
    # prepare tools, so tool artifact hashes describe the final bytes.
    for index, group in enumerate(plan):
        destination = output / str(index)
        destination.mkdir(exist_ok=True)
        env = {**os.environ, 'AUTO_TEST_DOMAIN': group['domain']}
        env.pop('CARGO_TARGET_DIR', None)
        entry = {'index': index, 'groups': group['groups'], 'runner': group['runner'],
                 'workspace': group['workspace'], 'domain': group['domain'],
                 'expression': group['expression'],
                 'config_file': group.get('config_file'),
                 'nextest_config': nextest_config_identity(group),
                 'expressions': group.get('expressions') or [group['expression']],
                 'tools': group['tools'], 'tool_env': {},
                 'file': group.get('file'), 'suite': group.get('suite'),
                 'check': group.get('check'), 'target': group.get('target'),
                 'respect_default_filter': group.get('respect_default_filter') or group['groups'] == ['daily'],
                 'required_tests': group.get('required_tests'),
                 'daily_navigation': group.get('daily_navigation', False),
                 'timeout_seconds': group.get('timeout_seconds')}
        if group['runner'] == 'nextest':
            entry['archive'] = build_archive(group, destination, env, index)
        entries.append(entry)
    # Phase 2 — tools (and their content-bound warm-up), after every archive.
    for entry in entries:
        destination = output / str(entry['index'])
        extra, receipts = {}, []
        remaining = entry['tools']
        if entry['runner'] == 'case':
            # Every TestCase view (whole suite, --check, --target) binds the same
            # verified parent first, then the tools its RUN rows actually select.
            # A view that only names tools=[] used to replay with no parent.
            parent_env, parent_receipts = prepare(ROOT, ['case-parent'], destination / 'tools', prepared, before, tools=tools)
            extra.update(parent_env)
            receipts.extend(parent_receipts)
            env = {**os.environ, **extra, 'AUTO_TEST_DOMAIN': entry['domain']}
            _, _, checks = case_inventory(entry, destination, env)
            selected = case_tools([{'adapter': r['adapter'], 'case_recipe': r['recipe']}
                                   for r in checks if r['state'] == 'RUN'])
            if entry['domain'] != 'ace' and set(selected) - {'case-parent'}:
                raise ValueError('legacy suite requested ACE tools; correct its explicit group: '
                                 + ', '.join(entry['groups']))
            # Declared dependencies stay; the selected set only ever adds.
            entry['tools'] = ['case-parent'] + sorted((set(entry['tools']) | set(selected)) - {'case-parent'})
            remaining = entry['tools'][1:]
        tool_env, tool_receipts = prepare(ROOT, remaining, destination / 'tools', prepared, before, tools=tools)
        extra.update(tool_env)
        if args.debug_tools:
            extra['ACE_FIXED_TEST_RUNTIME_MODE'] = 'run-debug'
        receipts.extend(tool_receipts)
        entry['tool_env'] = extra
        entry['receipts'] = receipts
        entry['tool_identity'] = {name: tool_identity(tools[name], (ROOT / tools[name]['target']).resolve(), before)
                                  for name in entry['tools']}
        manifest['invocations'].append(entry)
        write(destination / 'prepared.json', entry)
    manifest['prepared_seconds'] = time.monotonic() - started
    write(output / 'prepared.json', manifest)
    print(f"Preparation: {manifest['prepared_seconds']:.3f}s")
    if args.timings:
        for entry in entries:
            for receipt in entry['receipts']:
                if 'build_seconds' in receipt or 'warm_seconds' in receipt:
                    seconds = receipt.get('build_seconds', receipt.get('warm_seconds'))
                    print(f"{seconds:9.3f}s  {receipt['tool']}")
                elif receipt.get('reused'):
                    print('   reused  ' + receipt['tool'])
    print('PREPARED: ' + str(len(manifest['invocations'])) + ' invocation(s) -> ' + str(output / 'prepared.json'))
    return 0


def verify_prepared(manifest):
    if any('ace-linux' in segment.get('groups', ()) for segment in manifest.get('invocations', ())):
        raise ValueError('ace-linux uses a Windows-prepared bundle')
    """Fail closed with a named preparation error; never rebuild or fall back."""
    from prepare_tools import configured_tools, tool_identity, toolchain_marker
    value, _groups = configuration()
    if manifest.get('schema') != PREPARED_SCHEMA:
        raise ValueError('PREPARATION_REQUIRED: unsupported prepared manifest schema')
    if manifest.get('config_sha256') != value['_sha256']:
        raise ValueError('PREPARATION_REQUIRED: fixed configuration changed since preparation')
    current = checkout_state()
    if manifest.get('source_state') != current:
        raise ValueError('PREPARATION_REQUIRED: source/input state changed since preparation')
    if manifest.get('toolchain') != toolchain_marker():
        raise ValueError('PREPARATION_REQUIRED: rustc toolchain changed since preparation')
    if 'host' in manifest and manifest['host'] != host_identity():
        raise ValueError('PREPARATION_REQUIRED: prepared host mismatch: '
                         + json.dumps(manifest['host'], sort_keys=True))
    debug_tools = manifest.get('debug_tools', False)
    if not isinstance(debug_tools, bool):
        raise ValueError('PREPARATION_REQUIRED: invalid prepared tool mode')
    tools = configured_tools(ROOT, debug_tools)
    verified = {}
    def check_hash(path, digest):
        if path not in verified and path.is_file():
            verified[path] = file_sha256(path)
        return path in verified and verified[path] == digest

    for index, entry in enumerate(manifest.get('invocations', [])):
        archive = entry.get('archive')
        if debug_tools:
            if entry.get('runner') != 'nextest' or entry.get('index') != index or not archive:
                raise ValueError('PREPARATION_REQUIRED: debug run requires an archive for each nextest invocation')
            if entry.get('tool_env', {}).get('ACE_FIXED_TEST_RUNTIME_MODE') != 'run-debug':
                raise ValueError('PREPARATION_REQUIRED: debug run requires prepared-only runtime mode')
        identities = entry.get('tool_identity') or {}
        for name in entry.get('tools', []):
            expected = identities.get(name)
            if expected is None:
                raise ValueError('PREPARATION_REQUIRED: missing tool identity for ' + name)
            target = (ROOT / tools[name]['target']).resolve()
            if tool_identity(tools[name], target, current) != expected:
                raise ValueError('PREPARATION_REQUIRED: tool configuration changed: ' + name)
        artifacts = {}
        for row in entry.get('receipts', []):
            if not row.get('path'):
                # warm-up receipts carry no artifact path; the builder's own
                # content-bound stamp validates the library at run time.
                continue
            path = Path(row['path'])
            if not check_hash(path, row['sha256']):
                raise ValueError('PREPARATION_REQUIRED: tool artifact missing or tampered: ' + str(path))
            verify_native_artifact_arch(path)
            artifacts.setdefault(row.get('tool'), row['path'])
        if entry.get('runner') == 'case' and not entry.get('suite'):
            raise ValueError('PREPARATION_REQUIRED: TestCase entry without a suite: '
                             + ','.join(entry.get('groups', ())))
        if entry.get('runner') == 'case' or (entry.get('suite') and 'case-parent' in entry.get('tools', [])):
            # A TestCase entry replays only through its own bound parent: an
            # unbound view may neither borrow a neighbour's receipt nor fall
            # back to target/debug.
            if 'case-parent' not in entry.get('tools', []):
                raise ValueError('PREPARATION_REQUIRED: TestCase entry without a bound case-parent: '
                                 + ','.join(entry.get('groups', ())))
            parent = entry.get('tool_env', {}).get('AUTO_FIXED_CASE_PARENT')
            if not parent or parent != artifacts.get('case-parent'):
                raise ValueError('PREPARATION_REQUIRED: unbound case-parent')
        if debug_tools:
            for name in entry['tools']:
                binding = tools[name].get('env')
                if binding and (name not in artifacts or entry['tool_env'].get(binding) != artifacts[name]):
                    raise ValueError('PREPARATION_REQUIRED: unbound debug tool environment: ' + name)
        if archive:
            # The prepared segments load this configuration; it must be the one
            # the preparation was bound to, byte for byte.
            if 'config_file' not in entry:
                raise ValueError('PREPARATION_REQUIRED: prepared entry predates the nextest configuration binding')
            config = entry['config_file']
            if config:
                path = (ROOT / entry['workspace'] / config).resolve()
                bound = entry.get('nextest_config') or {}
                if bound.get('path') != str(path):
                    raise ValueError('PREPARATION_REQUIRED: missing nextest configuration identity: ' + str(path))
                if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != bound.get('sha256'):
                    raise ValueError('PREPARATION_REQUIRED: nextest configuration changed since preparation: ' + str(path))
            path = Path(archive['path'])
            if not path.is_file():
                raise ValueError('PREPARATION_REQUIRED: archive missing: ' + str(path))
            if not check_hash(path, archive['sha256']):
                raise ValueError('PREPARATION_REQUIRED: archive changed since preparation: ' + str(path))


def plan_from_manifest(manifest):
    """Rebuild the invocation list from a verified manifest (run-only input)."""
    plan = []
    for entry in manifest['invocations']:
        group = {'groups': entry['groups'], 'runner': entry['runner'],
                 'workspace': entry['workspace'], 'domain': entry['domain'],
                 'expression': entry['expression'],
                 'expressions': entry.get('expressions') or [entry['expression']],
                 'tools': entry.get('tools', []), 'file': entry.get('file'),
                 'suite': entry.get('suite'), 'check': entry.get('check'), 'target': entry.get('target'),
                 'respect_default_filter': entry.get('respect_default_filter') or entry['groups'] == ['daily'],
                 'required_tests': entry.get('required_tests'),
                 'daily_navigation': entry.get('daily_navigation', False),
                 'config_file': entry.get('config_file')}
        if entry.get('timeout_seconds'):
            group['timeout_seconds'] = entry['timeout_seconds']
        plan.append(group)
    return plan


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--timings', action='store_true', help='show phase costs and slowest modules/tests')
    ap.add_argument('groups', nargs='*')
    ap.add_argument('--list', action='store_true', help='read fixed names only; never build')
    ap.add_argument('--select-only', '--list-only', action='store_true', help='print static invocation plan; never build')
    ap.add_argument('--discover-only', action='store_true', help='explicit migration audit: build/list selected native targets, execute no bodies')
    ap.add_argument('--out', type=Path)
    ap.add_argument('--ignored', action='store_true', help='explicit ignored-only manual replay')
    ap.add_argument('--test-name', help='optional native test navigation inside the selected groups')
    ap.add_argument('--pure-batch', action='store_true', help='opt-in single-process replay of a reviewed AV module')
    ap.add_argument('--prepare-only', action='store_true',
                    help='build the selected configurations/tools into a prepared manifest; execute no bodies')
    ap.add_argument('--debug-tools', action='store_true',
                    help='prepare debug workers and runtime-dev static libraries for explicit --run-prepared')
    ap.add_argument('--run-prepared', type=Path,
                    help='execute only, consuming a prepared manifest; never builds (named failure on drift)')
    ap.add_argument('--linux-bundle', type=Path, help='cross-built bundle for ace-linux')
    ap.add_argument('--linux-revision', help='expected Git revision of the Linux bundle')
    ap.add_argument('--linux-manifest-sha256', help='expected SHA-256 from Windows preparation')
    args = ap.parse_args(argv)
    if args.pure_batch and (os.name != 'nt' or args.groups != ['ace-workspace']
                            or args.test_name not in {module + '::' for module in PURE_MODULES}
                            or args.ignored or args.prepare_only or args.run_prepared or args.discover_only
                            or args.timings or os.environ.get('AUTO_TEST_PROCESS_PROFILE') == '1'
                            or os.environ.get('AUTO_TEST_FILE_PROFILE') == '1'
                            or os.environ.get('ACE_TEST_STAGE_PROFILE') == '1'):
        ap.error('--pure-batch requires Windows ace-workspace --test-name <reviewed AV module>:: without profiling')
    if args.debug_tools and not args.prepare_only:
        ap.error('--debug-tools requires --prepare-only')
    if args.prepare_only and args.run_prepared:
        ap.error('--prepare-only and --run-prepared are mutually exclusive')
    if args.prepare_only or args.run_prepared:
        if args.select_only or args.discover_only:
            ap.error('--prepare-only/--run-prepared cannot be combined with --select-only/--discover-only')
        if args.run_prepared and not args.out:
            ap.error('--run-prepared requires --out')
    value, groups = configuration()
    if args.list:
        if args.groups:
            ap.error('--list takes no groups')
        for name in value.get('sets', {}):
            print(name + ': ACE常规自动测试（独立workspace及语言私有协议桥接）')
        for name, g in groups.items():
            print(name + ': ' + g['title'])
        return 0
    selected = select(args.groups, value, groups)
    linux_selected = any(g['name'] == 'ace-linux' for g in selected)
    if linux_selected and not args.select_only:
        try:
            check_linux_platform()
        except (OSError, ValueError) as error:
            ap.error(str(error))
        if args.groups != ['ace-linux']:
            ap.error('ace-linux must be invoked separately')
    linux_arguments = (args.linux_bundle, args.linux_revision, args.linux_manifest_sha256)
    if not linux_selected and any(linux_arguments):
        ap.error('Linux bundle arguments require ace-linux')
    if linux_selected and not args.select_only:
        if args.prepare_only or args.run_prepared or args.debug_tools or args.ignored:
            ap.error('ace-linux uses a Windows-prepared bundle')
        if not all(linux_arguments) or args.out is None:
            ap.error('ace-linux requires --linux-bundle, --linux-revision, --linux-manifest-sha256 and --out')
        if args.test_name and not all(c.isalnum() or c in '_:-./' for c in args.test_name):
            ap.error('unsupported test-name characters')
        try:
            return run_bundle(*linux_arguments, args.out,
                              stage='discover' if args.discover_only else 'tests',
                              test_name=args.test_name)
        except (OSError, ValueError, KeyError, TypeError) as error:
            ap.error(str(error))
    try:
        owned_target_override()
    except ValueError as error:
        ap.error(str(error))
    # 2026-10-31 ruling: bulk ignored-only replay is the aavm discipline's
    # explicit manual entry. PLAN-1000 I10: a NAMED single-test ignored
    # replay (--test-name) is the same explicit-manual-entry discipline for
    # stress legs that live inside other groups — never a bulk run.
    if args.ignored and any(g['name'] != 'aavm' for g in selected) and not args.test_name:
        ap.error('ignored-only replay must explicitly name aavm or a single test (--test-name)')
    plan = invocations(selected, args.test_name)
    if args.debug_tools and any(group['runner'] != 'nextest' for group in plan):
        ap.error('--debug-tools requires nextest fixed groups')
    summary = {'schema': 'fixed-test-run/1', 'selected_groups': [g['name'] for g in selected],
               'config_sha256': value['_sha256'],
               'invocations': plan, 'results': [], 'gate_passed': False}
    if args.select_only:
        if args.out and any(g['runner'] == 'case' for g in plan):
            ap.error('Case select-only prints to stdout; --out needs authoritative Case admission and is execution-only')
        print(json.dumps(summary, ensure_ascii=False, indent=2))
        if args.out:
            output = admit_output(args.out); output.mkdir(parents=True, exist_ok=False)
            write(output / 'selection.json', summary)
        return 0
    (ROOT / 'target/test-groups').mkdir(parents=True, exist_ok=True)
    if args.prepare_only and not args.out:
        # Canonical per-tree preparation home, so the ordinary entry can find it.
        suffix = '-debug' if args.debug_tools else ''
        prepared_home = PREPARED_ROOT / (checkout_state()[:16] + suffix)
        prepared_home.mkdir(parents=True, exist_ok=True)
        output = prepared_home
    else:
        output = admit_output(args.out) if args.out else Path(tempfile.mkdtemp(prefix='run-', dir=ROOT / 'target/test-groups'))
    with execution_lease():
        if args.prepare_only:
            return prepare_plan(plan, output, summary, args)
        prepared_by_index = None
        manifest_path = args.run_prepared
        manifest = None
        if manifest_path is not None:
            if not manifest_path.is_file():
                raise ValueError('PREPARATION_REQUIRED: prepared manifest not found: ' + str(manifest_path))
            manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
            verify_prepared(manifest)
            plan = plan_from_manifest(manifest)
            if args.test_name:
                if any(group['runner'] != 'nextest' for group in plan):
                    ap.error('prepared --test-name requires nextest groups')
                if args.groups and {name for group in plan for name in group['groups']} != set(summary['selected_groups']):
                    ap.error('prepared --test-name requires matching groups')
                narrow_tests(plan, args.test_name)
            prepared_by_index = {entry['index']: entry for entry in manifest['invocations']}
            summary['invocations'] = plan
        else:
            # Ordinary ACE entry: only a verified in-tree preparation may build-free run.
            ace_names = [name for group in plan for name in group['groups']
                         if group['domain'] == 'ace' and name not in QUICK]
            # Explicit ignored-only manual replay keeps its own entry discipline.
            if ace_names and not args.discover_only and not args.ignored:
                match = find_matching_manifest(ace_names)
                if match is None:
                    raise ValueError(
                        'PREPARATION_REQUIRED: no verified prepared manifest covers ' +
                        ', '.join(ace_names) + '; run: python scripts/fixed-tests.py ' +
                        ' '.join(ace_names) + ' --prepare-only')
                manifest_path, manifest = match
                by_groups = {tuple(entry['groups']): entry for entry in manifest['invocations']}
                prepared_by_index = {}
                missing = []
                for index, group in enumerate(plan):
                    entry = by_groups.get(tuple(group['groups']))
                    if entry is not None:
                        prepared_by_index[index] = entry
                    elif group['domain'] == 'ace' and not set(group['groups']) <= QUICK:
                        missing.append(group['groups'])
                if missing:
                    raise ValueError('PREPARATION_REQUIRED: prepared manifest lacks ' +
                                     ', '.join(','.join(names) for names in missing))
        if manifest is not None:
            summary['prepared_from'] = str(manifest_path)
            summary['prepared_source_state'] = manifest['source_state']
            summary['debug_tools'] = manifest.get('debug_tools', False)
            # Ordinary requests can use a superset preparation. Only an explicit
            # manifest replay replaces the requested plan with the archived one.
            if args.run_prepared:
                summary['selected_groups'] = [name for group in plan for name in group['groups']]
        return execute_plan(plan, output, summary, args, prepared_by_index)



def execute_plan(plan, output, summary, args, prepared_by_index=None):
    prepared = {tool for entry in (prepared_by_index or {}).values() for tool in entry['tools']}
    before = checkout_state()
    if prepared_by_index is not None and summary.get('prepared_source_state') != before:
        raise ValueError('PREPARATION_REQUIRED: checkout changed after verification')
    summary['source_state'] = before
    from prepare_tools import toolchain_marker
    summary['timing_environment'] = {
        'rustc': toolchain_marker(),
        'python': sys.version.split()[0],
        'parallelism': {k: os.environ.get(k) for k in (
            'OMP_NUM_THREADS', 'MKL_NUM_THREADS', 'OPENBLAS_NUM_THREADS', 'RAYON_NUM_THREADS')},
        'platform': sys.platform, 'cpu_count': os.cpu_count(),
        'machine': os.environ.get('COMPUTERNAME') or os.environ.get('HOSTNAME'),
        'threads': os.environ.get('NEXTEST_TEST_THREADS', 'default'),
        'debug_tools': summary.get('debug_tools', False),
        'prepared': prepared_by_index is not None,
        'expressions': [g['expression'] for g in plan],
        'configs': [nextest_config_identity(g) for g in plan],
    }
    if hashlib.sha256((ROOT / 'scripts/test-groups.toml').read_bytes()).hexdigest() != summary['config_sha256']:
        raise ValueError('fixed configuration changed after selection')
    started = time.monotonic()
    cpu_started = time.process_time()
    suites = sorted({g['suite'] for g in plan if g['runner'] == 'case'})
    if suites:
        diagnostics = Path(tempfile.mkdtemp(prefix='fixed-admission-'))
        parents = {entry.get('tool_env', {}).get('AUTO_FIXED_CASE_PARENT')
                   for entry in (prepared_by_index or {}).values() if entry.get('suite')}
        if parents and (None in parents or len(parents) != 1):
            raise ValueError('PREPARATION_REQUIRED: missing or ambiguous case-parent')
        summary['output_admission'] = audit_suite_outputs(
            ROOT, suites, output, diagnostics, prepared, before, next(iter(parents), None))
    output.mkdir(parents=True, exist_ok=True)
    write(output / 'selection.json', summary)
    write(output / 'results.json', summary)
    for index, group in enumerate(plan):
        invocation_start = time.monotonic()
        destination = output / str(index); destination.mkdir()
        env = {**os.environ, 'AUTO_TEST_DOMAIN': group['domain']}
        env.pop('CARGO_TARGET_DIR', None)
        entry = prepared_by_index.get(index) if prepared_by_index is not None else None
        try:
            from prepare_tools import prepare
            if entry is not None:
                # Prepared run: consume the verified tools/archives only.
                extra, receipts = entry.get('tool_env', {}), list(entry.get('receipts', []))
            else:
                extra, receipts = prepare(ROOT, [] if args.discover_only else group['tools'], destination / 'tools', prepared, before)
            env.update(extra)
            print('Running ' + ', '.join(group['groups']), flush=True)
            archive = (entry or {}).get('archive')
            if getattr(args, 'pure_batch', False):
                if not archive:
                    raise ValueError('pure batch requires a verified archive')
                with tempfile.TemporaryDirectory(prefix='ace-batch-') as extraction:
                    result = run_rust(group, destination, env, archive=archive, tool_receipts=receipts,
                                      pure_batch=(args.test_name[:-2], extraction))
            elif (os.name == 'nt' and archive and not args.ignored and not args.discover_only
                  and group['groups'] in (['ace-workspace'], ['ace-facade'])
                  and not summary.get('debug_tools') and not env.get('ACE_TEST_REEXTRACT')):
                with tempfile.TemporaryDirectory(prefix='ace-run-') as extraction:
                    result = run_rust(group, destination, env, archive=archive,
                                      tool_receipts=receipts, extraction=extraction)
            elif group['runner'] == 'nextest':
                result = run_rust(group, destination, env, args.ignored, args.discover_only,
                                  archive=archive, tool_receipts=receipts)
            elif group['runner'] == 'python':
                result = run_python(group, destination, env, args.discover_only)
            else:
                # Whole-suite, --check and --target views all replay their verified entry.
                result = run_case(group, destination, env, prepared, args.discover_only, before, entry)
            result['tools'] = receipts + result.get('tools', [])
            if entry is not None:
                result['prepared'] = True
        except (ValueError, KeyError, OSError, subprocess.SubprocessError) as error:
            result = {'outcome': 'FAIL', 'error': str(error)}
        result['invocation_seconds'] = time.monotonic() - invocation_start
        result['groups'] = group['groups']
        write(destination / 'result.json', result)
        summary['results'].append(result)
        write(output / 'results.json', summary)
        print(result['outcome'] + ': ' + ', '.join(group['groups']), flush=True)
    summary['wall_seconds'] = time.monotonic() - started
    summary['discovery_complete'] = args.discover_only and len(summary['results']) == len(plan) and all(r['outcome'] == 'DISCOVERED' for r in summary['results'])
    summary['gate_passed'] = bool(summary['results']) and all(r['outcome'] in ('PASS', 'NOT_APPLICABLE') for r in summary['results']) and any(r['outcome'] == 'PASS' for r in summary['results'])
    if checkout_state() != before:
        summary['gate_passed'] = False
        summary['discovery_complete'] = False
        summary['error'] = 'code/config/inputs changed during execution'
    commands = []
    for path in output.rglob('*.command.json'):
        meter = json.loads(path.read_text()).get('meter')
        if meter:
            commands.append(meter)
    for path in output.rglob('*.meter.json'):
        commands.append(json.loads(path.read_text()))
    admission = summary.get('output_admission')
    if admission:
        for path in Path(admission['diagnostics']).rglob('*meter.json'):
            commands.append(json.loads(path.read_text()))
    summary['resources'] = {
        'measured_descendant_cpu_ms': sum(m['workload_cpu_ms'] for m in commands),
        'runner_cpu_ms': (time.process_time() - cpu_started) * 1000,
        'total_cpu_ms': sum(m['workload_cpu_ms'] for m in commands) + (time.process_time() - cpu_started) * 1000,
        'meter_cpu_ms': sum(m['meter_cpu_ms'] for m in commands),
        'peak_job_bytes': max((m['peak_job_bytes'] for m in commands), default=None),
        'scope': 'distinct sequential native workloads plus runner CPU (meter CPU already inside runner, not added twice); peak is max Job peak and excludes Python runner memory',
    }
    write(output / 'results.json', summary)
    print('Results: ' + str(output / 'results.json'))
    if not args.timings:
        print(f"Driver: {summary['wall_seconds']:.3f}s (excludes Cargo startup and separate preparation)")
    import fixed_cost
    if not (args.discover_only or args.test_name or args.ignored):
        warning = fixed_cost.quick_warning(summary['selected_groups'], summary['wall_seconds'])
        if warning:
            print(warning, file=sys.stderr)
    if args.timings:
        cost = fixed_cost.summarize(summary)
        write(output / 'timings.json', cost)
        print(fixed_cost.render(cost), end='')
    return 0 if summary['gate_passed'] or summary['discovery_complete'] else 1


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (ValueError, KeyError, OSError) as error:
        print('fixed tests: ' + str(error), file=sys.stderr)
        sys.exit(2)
