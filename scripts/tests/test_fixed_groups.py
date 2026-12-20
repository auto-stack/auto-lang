"""Controls for fixed native scope, truthful results, and owned cache cleanup."""
import contextlib
import copy
import functools
import hashlib
import importlib.util
import io
import json
import os
import shutil
import subprocess
from pathlib import Path
import re
import sys
import tempfile
import tomllib
from types import SimpleNamespace
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location('fixed_tests', ROOT / 'scripts/fixed-tests.py')
fixed = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fixed)
sys.path.insert(0, str(ROOT / 'scripts/test-governance'))
import build_storage

# The real per-tree lease; PreparedRunGate binds it to a temporary tree.
REAL_LEASE = fixed.execution_lease


class ExtractedBuildTests(unittest.TestCase):
    def test_reuse_only_same_invocation_binaries_and_metadata(self):
        with tempfile.TemporaryDirectory() as extraction:
            target = Path(extraction) / 'target'
            metadata = target / 'nextest'
            metadata.mkdir(parents=True)
            for kind in ('cargo', 'binaries'):
                (metadata / f'{kind}-metadata.json').write_text('{}')
            executable = target / 'fixture.exe'
            executable.touch()
            suite = {'binary-path': str(executable)}
            build = {'target-directory': str(target)}
            document = {'rust-build-meta': build, 'rust-suites': {'fixture': suite}}
            inputs = fixed.extracted_build(extraction, document)
            self.assertEqual(inputs, ['--target-dir-remap', str(target.resolve()),
                                      '--cargo-metadata', str(metadata.resolve() / 'cargo-metadata.json'),
                                      '--binaries-metadata', str(metadata.resolve() / 'binaries-metadata.json')])
            build['target-directory'] = extraction
            with self.assertRaisesRegex(ValueError, 'discovery target'):
                fixed.extracted_build(extraction, document)
            build['target-directory'] = str(target)
            suite['binary-path'] = str(ROOT / 'Cargo.toml')
            with self.assertRaisesRegex(ValueError, 'discovery binary'):
                fixed.extracted_build(extraction, document)
            suite['binary-path'] = str(executable)
            (metadata / 'cargo-metadata.json').unlink()
            with self.assertRaises(FileNotFoundError):
                fixed.extracted_build(extraction, document)


class PureBatchTests(unittest.TestCase):
    def test_individual_terminals_are_authoritative(self):
        expected = {'bin$one': {'test': 'one'}, 'bin$two': {'test': 'two'}}
        summary = b'test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 50 filtered out;'
        lines = b'test one ... ok\ntest two ... ok\n'
        report = fixed.pure_terminals(lines + summary, expected)
        self.assertEqual(set(report['results']), set(expected))
        self.assertFalse(report['errors'])
        self.assertTrue(fixed.pure_terminals(summary, expected)['errors'])
        self.assertTrue(fixed.pure_terminals(lines, expected)['errors'])
        failed = fixed.pure_terminals(lines.replace(b'one ... ok', b'one ... FAILED'), expected)
        self.assertTrue(failed['errors'])
        self.assertEqual(failed['results']['bin$two']['event'], 'ok')
        for bad in (lines + lines, lines.replace(b'one', b'extra'), lines.replace(b'ok', b'ignored')):
            with self.assertRaises(ValueError):
                fixed.pure_terminals(bad + summary, expected)

    def test_pure_batch_is_explicit_and_cannot_escape_the_archive(self):
        binary = 'ace-av::conformance'
        for module, (count, _) in fixed.PURE_MODULES.items():
            selected = {index: dict(binary=binary, ignored=False, test=f'{module}::item{index}')
                        for index in range(count)}
            document = {'rust-suites': {binary: {'binary-path': str(ROOT / 'Cargo.toml')}}}
            with tempfile.TemporaryDirectory() as extraction:
                with self.assertRaisesRegex(ValueError, 'outside'):
                    fixed.pure_command(module, extraction, document, selected)
                selected[0]['ignored'] = True
                with self.assertRaisesRegex(ValueError, 'selection drift'):
                    fixed.pure_command(module, extraction, document, selected)


class RustPathsTests(unittest.TestCase):
    def test_digest_leases_are_limited_to_prepared_bindings_and_seeded_linker(self):
        worker = str(ROOT / 'worker.exe')
        other = str(ROOT / 'unbound.exe')
        custom = str(ROOT / 'custom.exe')
        linker = str(ROOT / 'rust-lld.exe')
        env = dict(AC_AV_CASE_WORKER=worker, AC741_RUST_LLD=custom, AC_CASE_WORKER=custom)
        rows = [dict(path=worker, sha256='a' * 64), dict(path=other, sha256='b' * 64),
                dict(path=custom), dict(tool='warm')]
        self.assertEqual(fixed.immutable_tools(env, rows, None), worker)
        self.assertEqual(set(fixed.immutable_tools(env, rows, linker).split(os.pathsep)), {worker, linker})
        self.assertEqual(fixed.immutable_tools({}, rows, None), '')

    def test_no_new_overrides_for_explicit_tools_or_custom_compiler(self):
        with mock.patch.object(fixed, 'capture') as capture:
            for name in ('RUSTC', 'AC741_RUSTC', 'AC741_RUST_LLD'):
                env = {name: 'explicit'}
                fixed.seed_rust_paths(env, None)
                self.assertEqual(env, {name: 'explicit'})
            with mock.patch.object(os.path, 'samefile', return_value=False):
                fixed.seed_rust_paths({}, None)
            capture.assert_not_called()

    def test_requires_complete_sysroot_and_does_not_override_sdk(self):
        with tempfile.TemporaryDirectory() as temp, mock.patch.object(fixed.shutil, 'which', return_value='proxy'), \
                mock.patch.object(os.path, 'samefile', return_value=True), mock.patch.object(fixed, 'capture') as capture:
            root = Path(temp)
            rustc = root / 'bin/rustc.exe'
            linker = root / 'lib/rustlib/x86_64-pc-windows-msvc/bin/rust-lld.exe'
            capture.return_value = mock.Mock(returncode=0, stdout=temp.encode(), measurement=None)
            env = {}
            rustc.parent.mkdir()
            rustc.touch()
            fixed.seed_rust_paths(env, root)
            self.assertEqual(env, {})
            linker.parent.mkdir(parents=True)
            linker.touch()
            fixed.seed_rust_paths(env, root)
            # RUSTC is part of the prepared native library build keys.
            self.assertEqual(env, {'AC741_RUST_LLD': str(linker)})
            debug = {'ACE_FIXED_TEST_RUNTIME_MODE': 'run-debug'}
            self.assertEqual(fixed.seed_rust_paths(debug, root), str(linker))
            self.assertEqual(debug, {'ACE_FIXED_TEST_RUNTIME_MODE': 'run-debug',
                                     'AC741_RUST_LLD': str(linker)})


class MsvcPathsTests(unittest.TestCase):
    def test_only_compiler_paths_are_shared(self):
        raw = ('INCLUDE=inc\r\nLIB=lib\r\nLIBPATH=libs\r\nPath=vc;old;sdk\r\n'
               'PATHEXT=other\r\nLIB_OTHER=unrelated\r\n').encode('utf-16le')
        self.assertEqual(fixed.msvc_paths(raw, 'old'), {
            'INCLUDE': 'inc', 'LIB': 'lib', 'LIBPATH': 'libs', 'prefix': 'vc;', 'suffix': ';sdk'})
        self.assertIsNone(fixed.msvc_paths(raw, 'missing'))
        self.assertIsNone(fixed.msvc_paths(raw, ';'))
        self.assertIsNone(fixed.msvc_paths(b'', 'old'))

    def test_msvc_overrides_keep_original_setup(self):
        with mock.patch.object(fixed, 'capture') as capture:
            for name in ('AUTOABI_MSVC_CL', 'A2C_VCVARS64', 'VSCMD_VER', 'INCLUDE', 'LIB', 'LIBPATH'):
                fixed.seed_msvc_paths({name: 'explicit'}, None)
            capture.assert_not_called()


def workspace_members(workspace):
    """Package names of a workspace's own graph: manifest reading only
    (`--no-deps` neither resolves the lockfile nor compiles anything)."""
    metadata = subprocess.check_output(
        ['cargo', 'metadata', '--no-deps', '--format-version', '1', '--offline',
         '--manifest-path', str(ROOT / workspace / 'Cargo.toml')], cwd=ROOT)
    return [package['name'] for package in json.loads(metadata)['packages']]


def unmatched_package_operators(document, members):
    """package() operators of a parsed nextest config that match no package.

    nextest rejects the whole listing (exit 96, "operator didn't match any
    packages") for such an operator wherever it stands in the expression."""
    operators = []

    def package_bodies(expression):
        """Slash-delimited regex bodies of the package(...) operators."""
        bodies, index = [], 0
        while True:
            index = expression.find('package(', index)
            if index < 0:
                return bodies
            start = index + len('package(')
            end = start + 1
            while expression[end] != '/' or expression[end - 1] == '\\':
                end += 1
            bodies.append(expression[start + 1:end])
            index = end + 1

    def walk(node):
        if isinstance(node, dict):
            for key, value in node.items():
                if key == 'filter' and isinstance(value, str):
                    operators.extend(package_bodies(value))
                else:
                    walk(value)
        elif isinstance(node, list):
            for value in node:
                walk(value)
    walk(document)
    return [body for body in operators
            if not any(re.search(body, name) for name in members)]


class FixedGroups(unittest.TestCase):
    def test_cleanup_foreign_compiler_requires_observed_cwd_and_explicit_target(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / 'ours'; root.mkdir()
            foreign = Path(temp) / 'foreign'; foreign.mkdir()
            with mock.patch.object(build_storage, 'ROOT', root):
                scope = build_storage.foreign_compiler_scope(foreign, ['cargo', 'test'], {'CARGO_TARGET_DIR': str(foreign / 'target')})
                self.assertEqual(scope['target_dir'], str(foreign / 'target'))
                with self.assertRaises(ValueError):
                    build_storage.foreign_compiler_scope(foreign, ['cargo', 'test'], {})
                with self.assertRaises(ValueError):
                    build_storage.foreign_compiler_scope(root, ['cargo', 'test'], {'CARGO_TARGET_DIR': str(foreign / 'target')})
                with self.assertRaises(ValueError):
                    build_storage.foreign_compiler_scope(foreign, ['cargo', 'build', str(root / 'source.rs')], {'CARGO_TARGET_DIR': str(foreign / 'target')})

    def test_cleanup_cli_target_override_cannot_hide_an_owned_cache(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / 'ours'; root.mkdir()
            foreign = Path(temp) / 'foreign'; foreign.mkdir()
            with mock.patch.object(build_storage, 'ROOT', root):
                with self.assertRaises(ValueError):
                    build_storage.foreign_compiler_scope(foreign, ['cargo', 'build', '--target-dir', str(root / 'target')], {'CARGO_TARGET_DIR': str(foreign / 'target')})
                with self.assertRaises(ValueError):
                    build_storage.foreign_compiler_scope(foreign, ['cargo', 'build', '--target-dir=../ours/target'], {})
                with self.assertRaises(ValueError):
                    build_storage.foreign_compiler_scope(foreign, ['cargo', 'build', '--target-dir', str(foreign / 'explicit')], {'CARGO_TARGET_DIR': str(root / 'target')})
                scope = build_storage.foreign_compiler_scope(foreign, ['cargo', 'build', '--target-dir', str(foreign / 'explicit')], {'CARGO_TARGET_DIR': str(foreign / 'inherited')})
                self.assertEqual(scope['target_dir'], str(foreign / 'explicit'))

    def test_cleanup_resolves_relative_manifest_source_and_nested_tool_paths(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / 'ours'; root.mkdir()
            foreign = Path(temp) / 'foreign'; foreign.mkdir()
            with mock.patch.object(build_storage, 'ROOT', root):
                for argv in (['cargo','test','--manifest-path','../ours/Cargo.toml'],
                             ['cargo','test','--manifest-path=../ours/Cargo.toml'],
                             ['rustc','../ours/target/generated.rs']):
                    with self.assertRaises(ValueError):
                        build_storage.foreign_compiler_scope(foreign, argv, {'CARGO_TARGET_DIR': str(foreign / 'target')})
                with self.assertRaises(ValueError):
                    build_storage.foreign_compiler_scope(foreign, ['cargo','build'], {'CARGO_TARGET_DIR': str(foreign / 'target'), 'RUSTC_WRAPPER':'../ours/target/wrapper.exe'})

    def test_cleanup_does_not_treat_program_arguments_as_cargo_target_overrides(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / 'ours'; root.mkdir()
            foreign = Path(temp) / 'foreign'; foreign.mkdir()
            with mock.patch.object(build_storage, 'ROOT', root):
                with self.assertRaises(ValueError):
                    build_storage.foreign_compiler_scope(foreign, ['cargo','test','--','--target-dir',str(foreign / 'fake')], {'CARGO_TARGET_DIR':str(root / 'target')})
                with self.assertRaises(ValueError):
                    build_storage.foreign_compiler_scope(foreign, ['cargo','test','--','--target-dir',str(foreign / 'fake')], {})
                scope = build_storage.foreign_compiler_scope(foreign, ['cargo','test','--','--target-dir',str(foreign / 'fake')], {'CARGO_TARGET_DIR':str(foreign / 'actual')})
                self.assertEqual(scope['target_dir'], str(foreign / 'actual'))

    def test_cleanup_rejects_opaque_response_files_without_reading_them(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / 'ours'; root.mkdir()
            foreign = Path(temp) / 'foreign'; foreign.mkdir()
            with mock.patch.object(build_storage, 'ROOT', root):
                for value in ('@../ours/build.rsp', '@foreign.rsp', 'link-arg=@foreign.rsp'):
                    with self.assertRaises(ValueError):
                        build_storage.foreign_compiler_scope(foreign, ['rustc',value], {'CARGO_TARGET_DIR':str(foreign / 'target')})

    def test_cleanup_rejects_opaque_inherited_flags_and_linker_references(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / 'ours'; root.mkdir()
            foreign = Path(temp) / 'foreign'; foreign.mkdir()
            with mock.patch.object(build_storage, 'ROOT', root):
                for name in ('RUSTFLAGS','CARGO_ENCODED_RUSTFLAGS','RUSTDOCFLAGS','CARGO_BUILD_RUSTFLAGS','CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS','CFLAGS','LDFLAGS','CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUNNER'):
                    with self.assertRaises(ValueError):
                        build_storage.foreign_compiler_scope(foreign, ['cargo','build'], {'CARGO_TARGET_DIR':str(foreign / 'target'),name:'-L ../ours/target'})
                with self.assertRaises(ValueError):
                    build_storage.foreign_compiler_scope(foreign, ['cargo','build'], {'CARGO_TARGET_DIR':str(foreign / 'target'),'CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER':'../ours/target/linker.exe'})
                with self.assertRaises(ValueError):
                    build_storage.foreign_compiler_scope(foreign, ['cargo','build'], {'CARGO_TARGET_DIR':str(foreign / 'target'),'CARGO_BUILD_RUSTC_WRAPPER':'../ours/target/wrapper.exe'})

    @unittest.skipUnless(sys.platform == 'win32', 'Windows drive-relative path contract')
    def test_cleanup_rejects_drive_relative_paths(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / 'ours'; root.mkdir()
            foreign = Path(temp) / 'foreign'; foreign.mkdir()
            with mock.patch.object(build_storage, 'ROOT', root):
                with self.assertRaises(ValueError):
                    build_storage.foreign_compiler_scope(foreign, ['cargo','build'], {'CARGO_TARGET_DIR':foreign.drive + 'relative-cache'})

    @unittest.skipUnless(sys.platform == 'win32', 'Windows drive-relative tool contract')
    def test_cleanup_rejects_drive_relative_tool_environment(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / 'ours'; root.mkdir()
            foreign = Path(temp) / 'foreign'; foreign.mkdir()
            with mock.patch.object(build_storage, 'ROOT', root):
                for name in ('RUSTC', 'RUSTDOC', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER',
                             'CC', 'CXX', 'AR', 'LD', 'CARGO_BUILD_RUSTC_WRAPPER',
                             'CARGO_BUILD_RUSTC', 'CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER'):
                    with self.subTest(name=name), self.assertRaisesRegex(ValueError, 'drive-relative'):
                        build_storage.foreign_compiler_scope(foreign, ['cargo', 'build'],
                            {'CARGO_TARGET_DIR': str(foreign / 'target'), name: foreign.drive + 'compiler.exe'})

    @unittest.skipUnless(sys.platform == 'win32', 'Windows drive-relative argv contract')
    def test_cleanup_rejects_drive_relative_extensionless_argv(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / 'ours'; root.mkdir()
            foreign = Path(temp) / 'foreign'; foreign.mkdir()
            with mock.patch.object(build_storage, 'ROOT', root):
                for value in (foreign.drive + 'compiler', 'key=' + foreign.drive + 'resource'):
                    with self.subTest(value=value), self.assertRaisesRegex(ValueError, 'drive-relative'):
                        build_storage.foreign_compiler_scope(foreign, ['cargo', 'build', value],
                            {'CARGO_TARGET_DIR': str(foreign / 'target')})

    def setUp(self):
        self.value, self.groups = fixed.configuration()

    def test_static_list_never_launches_a_process(self):
        with mock.patch.object(fixed, 'capture', side_effect=AssertionError('must not build')), contextlib.redirect_stdout(io.StringIO()) as out:
            self.assertEqual(fixed.main(['--list']), 0)
        self.assertIn('autodown:', out.getvalue())
        self.assertNotIn('\nparser:', out.getvalue())

    def test_case_owner_rejection_precedes_all_final_output_writes(self):
        with tempfile.TemporaryDirectory() as temp,                 mock.patch.object(fixed, 'execution_lease', lambda: contextlib.nullcontext()):
            output = Path(temp) / 'protected-output'
            with mock.patch.object(fixed, 'audit_suite_outputs', side_effect=ValueError('protected source domain')) as audit, \
                    mock.patch.object(fixed.tempfile, 'mkdtemp', return_value=str(Path(temp) / 'diagnostics')) as admission_scope:
                with self.assertRaisesRegex(ValueError, 'protected source domain'):
                    fixed.main(['case-pilot-av', '--discover-only', '--out', str(output)])
                self.assertEqual(audit.call_count, 1)
                self.assertFalse(output.exists())
                requested_home = admission_scope.call_args.kwargs.get('dir') or tempfile.gettempdir()
                self.assertEqual(Path(requested_home).resolve(), Path(tempfile.gettempdir()).resolve())

    def test_case_static_preview_never_writes_without_owner_admission(self):
        with tempfile.TemporaryDirectory() as temp, mock.patch.object(fixed, 'capture', side_effect=AssertionError('static preview must not build')):
            output = Path(temp) / 'output'
            with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                fixed.main(['case-pilot-av', '--select-only', '--out', str(output)])
            self.assertFalse(output.exists())

    def test_receipt_write_failure_preserves_previous_committed_result(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'results.json'
            fixed.write(path, {'first_attempt': 'FAIL'})
            with mock.patch.object(fixed.os, 'replace', side_effect=OSError('disk full')):
                with self.assertRaises(OSError):
                    fixed.write(path, {'later_attempt': 'PASS'})
            self.assertEqual(json.loads(path.read_text()), {'first_attempt': 'FAIL'})
            self.assertEqual(list(Path(tmp).glob('*.tmp-*')), [])

    def test_selection_does_not_use_a_catalog_or_auto_consumers(self):
        with mock.patch.object(fixed, 'capture', side_effect=AssertionError('selection builds nothing')):
            selected = fixed.select(['autodown'], self.value, self.groups)
            self.assertEqual([r['name'] for r in selected], ['autodown'])
            self.assertEqual(fixed.select([], self.value, self.groups)[0]['name'], 'daily')
        with self.assertRaises(ValueError):
            fixed.select(['parse_typo'], self.value, self.groups)

    def test_compatible_native_modules_merge_once_not_by_leaf(self):
        # Exercise the two live module selectors with identical Cargo arguments.
        base = self.groups['autodown']
        left, right = base['expression'].split(' or ')
        modules = {name: dict(base, name=name, expression=expr)
                   for name, expr in [('autodown', left), ('autodown-tests', right)]}
        groups = fixed.select(['autodown', 'autodown-tests', 'autodown'], self.value, modules)
        calls = fixed.invocations(groups)
        self.assertEqual(len(calls), 1)
        self.assertEqual(calls[0]['groups'], ['autodown', 'autodown-tests'])
        self.assertEqual(calls[0]['tools'], [])
        self.assertIn('^autodown::', calls[0]['expression'])
        self.assertIn('^tests::autodown_tests::', calls[0]['expression'])

    def test_parser_http_union_keeps_parallel_scheduler_and_http_resource_limit(self):
        host = self.groups['auto-host-runtime']
        group, = fixed.invocations([host, self.groups['http']])
        self.assertEqual(group['groups'], ['auto-host-runtime', 'http'])
        listing = subprocess.CompletedProcess([], 0, json.dumps(self.enumeration()).encode(), b'')
        terminal = {'type': 'test', 'event': 'ok', 'name': 'p::p$parser::decls::a'}
        execution = subprocess.CompletedProcess([], 0, (json.dumps(terminal) + '\n').encode(), b'')
        with tempfile.TemporaryDirectory() as temp, mock.patch.object(fixed, 'invoke', side_effect=[(listing, {}), (execution, {})]) as invoke:
            self.assertEqual(fixed.run_rust(group, Path(temp), {})['outcome'], 'PASS')
            command = invoke.call_args_list[1].args[0]
            self.assertNotIn('--test-threads', command)
        import tomllib
        for config in ('nextest.toml', 'nextest-full.toml', 'nextest-t3.toml'):
            value = tomllib.loads((ROOT / '.config' / config).read_text())
            self.assertEqual(value['test-groups']['fixed-http']['max-threads'], 1)
            self.assertTrue(any(row.get('test-group') == 'fixed-http' and 'http' in row['filter']
                                for row in value['profile']['default']['overrides']))

    def test_ace_module_groups_exclude_formal_performance(self):
        regular = [g for g in self.groups.values()
                   if g['runner'] == 'nextest' and g['domain'] == 'ace'
                   and g['name'] not in ('ace-perf', 'ace-linux', 'ace-adapters', 'ace-facade', 'ase-m0')]
        self.assertTrue(regular)
        for group in regular:
            with self.subTest(group=group['name']):
                self.assertTrue(group['expression'].endswith('and not test(/(^|::)performance::/)'),
                                group['expression'])

    def test_aac_frontend_selects_only_the_portable_target(self):
        name = 'ace-aac-frontend'
        for selection in ([], ['all'], ['ace'], ['ace-aac-syntax']):
            self.assertNotIn(name, [g['name'] for g in fixed.select(selection, self.value, self.groups)])
        group, = fixed.invocations(fixed.select([name], self.value, self.groups))
        self.assertEqual(group['tools'], [])
        self.assertEqual(group['args'], [
            '-p', 'ace-aac-syntax-conformance', '--features', 'portable-frontend',
            '--test', 'portable_frontend', '--config-file', '.config/nextest-full.toml'])
        manifest = tomllib.loads((ROOT / 'tests/aac-syntax/Cargo.toml').read_text(encoding='utf-8'))
        target, = [t for t in manifest['test'] if t['name'] == 'portable_frontend']
        self.assertEqual(target['required-features'], ['portable-frontend'])
        self.assertNotIn('portable-frontend', manifest['features'].get('default', []))

    def test_linux_is_only_selected_explicitly_and_navigation_keeps_exclusion(self):
        for selection in ([], ['all'], ['ace'], ['ace-native', 'ace-perf']):
            selected = fixed.select(selection, self.value, self.groups)
            self.assertNotIn('ace-linux', [group['name'] for group in selected])
            invocations = fixed.invocations(selected, 'linux::elf01')
            for group in invocations:
                if group['domain'] == 'ace' and group['runner'] == 'nextest':
                    self.assertIn('and not test(/(^|::)linux::/)', group['expression'])
                    self.assertTrue(group['expression'].endswith('and test(linux::elf01)'))
        linux, = fixed.invocations(fixed.select(['ace-linux'], self.value, self.groups))
        self.assertNotIn('not test(/(^|::)linux::/)', linux['expression'])
        self.assertEqual(linux['args'], ['-p', 'ace-native', '--test', 'linux'])

    def test_linux_group_cannot_join_default_all_or_alias(self):
        for axis in ('default', 'all', 'alias'):
            value = copy.deepcopy(self.value)
            if axis == 'default':
                value['default'].append('ace-linux')
            elif axis == 'all':
                next(g for g in value['group'] if g['name'] == 'ace-linux')['all'] = True
            else:
                value['sets']['ace'].append('ace-linux')
            # Mock the parser result, keeping the real configuration validator.
            with mock.patch.object(fixed.tomllib, 'loads', return_value=value):
                with self.assertRaisesRegex(ValueError, 'explicit-only'):
                    fixed.configuration()

    def test_linux_platform_refuses_before_preparation_or_discovery(self):
        base = {'system': 'Linux', 'machine': 'x86_64', 'release': '6.18', 'version': ''}
        rejected = [({**base, 'system': 'Windows'}, {}),
                    ({**base, 'machine': 'aarch64'}, {}),
                    ({**base, 'release': '6.18-microsoft-WSL2'}, {}),
                    (base, {'WSL_INTEROP': '/run/WSL/1_interop'})]
        for host, environment in rejected:
            with (mock.patch('ace_linux_suite.platform.uname', return_value=type('Uname', (), host)()),
                  mock.patch.object(os, 'environ', environment),
                  mock.patch.object(fixed, 'owned_target_override') as target,
                  mock.patch.object(fixed, 'run_bundle') as bundle,
                  mock.patch.object(fixed, 'prepare_plan') as prep,
                  mock.patch.object(fixed, 'execute_plan') as execute):
                for suffix in ([], ['--discover-only'], ['--prepare-only']):
                    with contextlib.redirect_stderr(io.StringIO()) as stderr:
                        with self.assertRaises(SystemExit) as exit:
                            fixed.main(['ace-linux', *suffix])
                    self.assertEqual(exit.exception.code, 2)
                    self.assertIn('requires native Linux x86-64', stderr.getvalue())
                for producer in (target, bundle, prep, execute):
                    producer.assert_not_called()

    def _load_linux_preparer(self):
        spec = importlib.util.spec_from_file_location(
            'prepare_ace_linux_fixed_groups', ROOT / 'scripts/prepare_ace_linux.py')
        producer = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(producer)
        return producer

    def test_linux_prepare_inputs_resolve_in_promoted_workspace_on_windows(self):
        producer = self._load_linux_preparer()
        self.assertEqual(producer.ROOT, ROOT)
        self.assertEqual(producer.NATIVE, ROOT / 'crates' / 'native')
        self.assertEqual(producer.missing_preparation_inputs(producer.ROOT, producer.NATIVE), [])
        inputs = [path for _, path in producer.BASE_INPUTS]
        self.assertNotIn('experimental/ace', '\n'.join(map(str, inputs)))

    def test_linux_prepare_missing_inputs_are_listed_before_bundle_creation(self):
        producer = self._load_linux_preparer()
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp) / 'root'
            native = root / 'crates' / 'native'
            root.mkdir()
            (root / 'Cargo.lock').write_text('lock\n', encoding='utf-8')
            missing_spec = Path(temp) / 'missing-stdlib-spec.json'
            bundle = Path(temp) / 'bundle'
            # Reach the Windows input preflight without changing os.name
            # process-wide (pathlib must still use the host filesystem).
            with (mock.patch.object(producer, 'os', SimpleNamespace(name='nt')),
                  mock.patch.object(producer, 'ROOT', root),
                  mock.patch.object(producer, 'NATIVE', native),
                  mock.patch.object(producer, 'check_elf',
                                    side_effect=AssertionError('preflight must precede ELF/tool checks'))):
                with self.assertRaisesRegex(ValueError, 'missing preparation inputs') as raised:
                    producer.prepare(bundle, Path('zig'), Path('elf-linker'),
                                     stdlib_spec=missing_spec, allow_dirty=True)
            message = str(raised.exception)
            self.assertIn(f'workspace manifest: {root / "Cargo.toml"}', message)
            self.assertNotIn(f'workspace lock: {root / "Cargo.lock"}', message)
            self.assertIn(f'hello source: {native / "tests" / "cases" / "linux_hello.at"}', message)
            self.assertIn(f'C provider source: {root / "crates" / "foreign-contract" / "c" / "parity1093_c" / "parity1093_c.c"}', message)
            self.assertIn(f'stdlib spec: {missing_spec}', message)
            self.assertFalse(bundle.exists(), 'missing inputs must not leave a partial bundle')

    def test_linux_prepare_defaults_run_and_cargo_at_current_workspace(self):
        producer = self._load_linux_preparer()
        with tempfile.TemporaryDirectory() as temp:
            prep = producer.Preparation(Path(temp))
            completed = subprocess.CompletedProcess([], 0, 'checked\n', '')
            with mock.patch.object(producer.subprocess, 'run', return_value=completed) as run:
                self.assertEqual(prep.checked(['tool', 'arg']), 'checked')
                call = run.call_args
                self.assertEqual(Path(call.kwargs['cwd']), ROOT)
                self.assertEqual(call.args[0], ['tool', 'arg'])
            artifact = Path(temp) / 'auto-case.exe'
            rows = [{'reason': 'compiler-artifact', 'executable': str(artifact),
                     'target': {'name': 'auto-case'}}]
            completed = subprocess.CompletedProcess([], 0, '\n'.join(map(json.dumps, rows)), '')
            with mock.patch.object(producer.subprocess, 'run', return_value=completed) as run:
                self.assertEqual(prep.cargo(['build', '-p', 'auto-lang'], 'auto-case'), artifact)
                call = run.call_args
                self.assertEqual(Path(call.kwargs['cwd']), ROOT)
                argv = call.args[0]
                target = Path(argv[argv.index('--target-dir') + 1])
                self.assertEqual(target, ROOT / 'target')
                self.assertIn('--locked', argv)

    def test_ace_formal_suite_is_explicit_and_keeps_original_conditions(self):
        formal = self.groups['ace-perf']
        self.assertEqual(formal['expression'], 'test(/(^|::)performance::/)')
        self.assertFalse(formal['all'])
        for selection in ([], ['all'], ['ace']):
            self.assertNotIn('ace-perf', [g['name'] for g in fixed.select(selection, self.value, self.groups)])
        self.assertIn('--tests', formal['args'])
        self.assertIn('ace-comptime', formal['args'])
        self.assertIn('ace-syntax-artifacts', formal['args'])

    def test_ace_perf_uses_a_serial_profile_and_its_own_parent_deadline(self):
        import tomllib
        formal = self.groups['ace-perf']
        self.assertEqual('ace-perf', formal['args'][formal['args'].index('--profile') + 1])
        config = tomllib.loads((ROOT / '.config/nextest-full.toml').read_text(encoding='utf-8'))
        self.assertEqual(1, config['profile']['ace-perf']['test-threads'])
        self.assertEqual(14400, formal['timeout_seconds'])
        self.assertNotIn('timeout_seconds', self.groups['ace-comptime'])

    def test_invalid_parent_deadline_is_rejected_at_configuration(self):
        raw = (ROOT / 'scripts/test-groups.toml').read_text(encoding='utf-8')
        for invalid in ('0', '-1', 'true', '\"120\"'):
            with self.subTest(invalid=invalid), tempfile.TemporaryDirectory() as temp:
                config = Path(temp) / 'groups.toml'
                config.write_text(raw.replace('timeout_seconds = 14400', 'timeout_seconds = ' + invalid), encoding='utf-8')
                with self.assertRaisesRegex(ValueError, 'invalid fixed group timeout_seconds'):
                    fixed.configuration(config)

    def test_different_parent_deadlines_never_merge_into_one_invocation(self):
        group = self.groups['ace-comptime']
        other = dict(group, name='other', timeout_seconds=60)
        self.assertEqual(2, len(fixed.invocations([group, other])))

    def test_ace_perf_replaces_the_old_cli_name(self):
        with self.assertRaisesRegex(ValueError, 'unknown fixed group'):
            fixed.select(['ace-performance'], self.value, self.groups)
        self.assertEqual(['ace-perf'], [g['name'] for g in fixed.select(['ace-perf'], self.value, self.groups)])

    def test_formal_suite_covers_packages_with_explicit_performance_modules(self):
        import re
        import tomllib
        args = self.groups['ace-perf']['args']
        packages = {args[i + 1] for i, arg in enumerate(args[:-1]) if arg == '-p'}
        owners = set()
        for relative in subprocess.check_output(['git', 'ls-files', 'crates/**/*.rs', 'tests/**/*.rs'], cwd=ROOT, text=True).splitlines():
            source = ROOT / relative
            # Only tracked source; never descend build outputs for ownership.
            if 'target' in source.relative_to(ROOT).parts or 'target-batch' in source.relative_to(ROOT).parts:
                continue
            if not re.search(r'\bmod\s+performance\s*\{', source.read_text(encoding='utf-8')):
                continue
            owner = source.parent
            while owner != ROOT and not (owner / 'Cargo.toml').is_file():
                owner = owner.parent
            manifest = tomllib.loads((owner / 'Cargo.toml').read_text(encoding='utf-8'))
            owners.add(manifest['package']['name'])
        self.assertTrue(owners)
        self.assertFalse(owners - packages, 'formal suite misses: ' + str(owners - packages))

    def test_named_performance_replay_does_not_override_module_exclusion(self):
        name = 'cte_resources_tests::performance::resources_real_watermark_gc_physical_delete_and_converge'
        regular = fixed.invocations([self.groups['ace-comptime']], name)[0]
        formal = fixed.invocations([self.groups['ace-perf']], name)[0]
        self.assertIn('and not test(/(^|::)performance::/)', regular['expression'])
        self.assertIn('and test(' + name + ')', formal['expression'])
        self.assertNotIn('not test(/(^|::)performance::/)', formal['expression'])

    def test_ace_set_is_explicit_and_separate_from_daily(self):
        selected = fixed.select(['ace'], self.value, self.groups)
        # PLAN-1066 T-11 cross-plan correction: PLAN-969 (278b91204) added
        # `ace-facade` to the explicit `ace` set but not to this assertion, so
        # infra-fixed has been red on master since then. The set's intent is
        # unchanged (explicit ACE members, never part of the daily set).
        self.assertEqual(
            [g['name'] for g in selected],
            ['ace-workspace', 'ace-adapters', 'ace-batch', 'ace-facade'],
        )
        self.assertEqual(selected[0]['workspace'], '.')
        batch = fixed.invocations([selected[2]])[0]
        argv = fixed.nextest_args(batch)
        self.assertEqual(Path(argv[argv.index('--target-dir') + 1]), ROOT / 'target/test-tools/batch')
        self.assertIn('test-case-batch', batch['args'])
        self.assertIn('batch-av', batch['tools'])
        self.assertNotIn('daily', [g['name'] for g in selected])
        self.assertNotIn('ace-workspace', [g['name'] for g in fixed.select([], self.value, self.groups)])

    def test_linux_language_plan_rejects_empty_missing_cell_hash_drift_and_wrong_elf(self):
        import hashlib
        import struct
        import ace_linux_suite as suite

        def static_elf64():
            hdr = bytearray(64 + 56)
            hdr[:7] = b'\x7fELF\x02\x01\x01'
            struct.pack_into('<HH', hdr, 16, 2, 62)
            struct.pack_into('<Q', hdr, 32, 64)
            struct.pack_into('<HH', hdr, 54, 56, 1)
            struct.pack_into('<I', hdr, 64, 1)  # PT_LOAD
            return bytes(hdr)

        src = 'fn main() int { return 2 + 3 * 4 }\n'
        src_sha = hashlib.sha256(src.encode('utf-8')).hexdigest()
        with tempfile.TemporaryDirectory() as tmp:
            bundle = Path(tmp).resolve() / 'bundle'
            bundle.mkdir()
            elf_bytes = static_elf64()
            elf_path = bundle / 'lang-000-ac.elf'
            elf_path.write_bytes(elf_bytes)
            elf_sha = hashlib.sha256(elf_bytes).hexdigest()
            base_plan = {
                'schema': 'ace-linux-language-plan/1',
                'suite': 'language',
                'suite_sha256': '0' * 64,
                'modules': ['02_basics'],
                'case_files': {'02_basics': '1' * 64},
                'expected_cells': [['av.parity.1078.baseline-value', 'ac-direct', 'ac-direct']],
                'rows': [{
                    'case': 'av.parity.1078.baseline-value',
                    'check': 'ac-direct',
                    'backend': 'ac-direct',
                    'module': '02_basics',
                    'recipe': 'ac/mir-native-language-v1',
                    'entry': 'd_main',
                    'caps': [],
                    'state': 'RUN',
                    'skip': None,
                    'virtual_path': 'main.at',
                    'source_text': src,
                    'source_sha256': src_sha,
                    'origin_source_sha256': src_sha,
                    'oracle_sha256': '2' * 64,
                    'expect': {'completion': {'kind': 'success'}, 'exit': 14, 'stdout': None, 'stderr': None},
                    'prepared': {'status': 'ready', 'artifact': 'lang-000-ac.elf', 'artifact_sha256': elf_sha},
                }],
            }
            manifest = {'files': {'lang-000-ac.elf': elf_sha}}
            plan_file = bundle / suite.LANGUAGE_PLAN
            # Valid plan passes admission.
            plan_file.write_text(json.dumps(base_plan), encoding='utf-8')
            self.assertEqual(len(suite.admit_language_plan(bundle, manifest)['rows']), 1)

            # Missing expected grid cell fails admission.
            bad_missing = copy.deepcopy(base_plan)
            bad_missing['expected_cells'].append(['av.parity.1078.baseline-value', 'av', 'av'])
            plan_file.write_text(json.dumps(bad_missing), encoding='utf-8')
            with self.assertRaisesRegex(ValueError, 'grid mismatch'):
                suite.admit_language_plan(bundle, manifest)

            # Empty plan fails admission.
            bad_empty = copy.deepcopy(base_plan)
            bad_empty['rows'] = []
            bad_empty['expected_cells'] = []
            plan_file.write_text(json.dumps(bad_empty), encoding='utf-8')
            with self.assertRaisesRegex(ValueError, 'empty language corpus plan'):
                suite.admit_language_plan(bundle, manifest)

            # Source hash drift fails admission.
            bad_src = copy.deepcopy(base_plan)
            bad_src['rows'][0]['source_text'] = src + '// mutated\n'
            plan_file.write_text(json.dumps(bad_src), encoding='utf-8')
            with self.assertRaisesRegex(ValueError, 'source SHA-256 drift'):
                suite.admit_language_plan(bundle, manifest)

            # Artifact hash drift fails admission.
            plan_file.write_text(json.dumps(base_plan), encoding='utf-8')
            with self.assertRaisesRegex(ValueError, 'artifact hash drift'):
                suite.admit_language_plan(bundle, {'files': {'lang-000-ac.elf': 'f' * 64}})

            # Non-ELF (COFF/MZ) or wrong-arch ELF fails admission.
            elf_path.write_bytes(b'MZ' + b'\x00' * 120)
            with self.assertRaisesRegex(ValueError, 'not a little-endian ELF64'):
                suite.admit_language_plan(bundle, manifest)

    def test_linux_language_oracle_rejects_mutated_exit_stdout_and_diagnostic(self):
        import hashlib
        import ace_linux_suite as suite

        src = '1..5\n'
        src_sha = hashlib.sha256(src.encode('utf-8')).hexdigest()
        # Diagnostic check: original passes, mutated code fails.
        ac_diag_row = {
            'case': 'legacy.05_loops.003_range_literal',
            'check': 'ac-direct',
            'backend': 'ac-direct',
            'source_sha256': src_sha,
            'expect': {'completion': {'kind': 'error', 'stage': 'parse', 'code': 'source.syntax', 'message': None}},
            'prepared': {
                'status': 'diagnosed',
                'source_error': {
                    'schema': 'mn.source-diagnostic/1',
                    'source_sha256': src_sha,
                    'primary': 0,
                    'causes': [{'stage': 'parse', 'code': 'source.syntax', 'message': 'bad'}],
                },
            },
        }
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            ok = suite.judge_language_ac(ac_diag_row, out, out, out, {}, 't0')
            self.assertEqual(ok['result'], 'PASS')
            mutated = copy.deepcopy(ac_diag_row)
            mutated['expect']['completion']['code'] = 'source.other'
            bad = suite.judge_language_ac(mutated, out, out, out, {}, 't1')
            self.assertEqual(bad['result'], 'FAIL')
            self.assertTrue(any('code mismatch' in m for m in bad['mismatches']))

            # A2R diagnostic check: maps `text` -> `parse` and rejects mutated code.
            a2r_diag_row = {
                'case': 'legacy.05_loops.003_range_literal',
                'check': 'a2r',
                'backend': 'a2r',
                'source_sha256': src_sha,
                'expect': {'completion': {'kind': 'error', 'stage': 'parse', 'code': 'source.syntax', 'message': None}},
                'prepared': {
                    'status': 'diagnosed',
                    'diagnostics': {
                        'schema': 'a2x.source-diagnostic/1',
                        'source_sha256': src_sha,
                        'primary': 0,
                        'causes': [{'stage': 'text', 'code': 'source.syntax', 'message': 'bad'}],
                    },
                },
            }
            self.assertEqual(suite.judge_language_a2r(a2r_diag_row, out, out, out, {}, 't2')['result'], 'PASS')
            mut_a2r = copy.deepcopy(a2r_diag_row)
            mut_a2r['expect']['completion']['stage'] = 'verify'
            bad_a2r = suite.judge_language_a2r(mut_a2r, out, out, out, {}, 't3')
            self.assertEqual(bad_a2r['result'], 'FAIL')
            self.assertTrue(any('stage mismatch' in m for m in bad_a2r['mismatches']))

            # Runnable AC & A2R: mutated exit / stdout must fail (mock invoke).
            ac_run_row = {
                'case': 'av.parity.1078.baseline-value', 'check': 'ac-direct', 'backend': 'ac-direct',
                'source_sha256': src_sha,
                'expect': {'completion': {'kind': 'success'}, 'exit': 15, 'stdout': None, 'stderr': None},
                'prepared': {'status': 'ready', 'artifact': 'x.elf', 'arm': 'generic', 'lang_error': False},
            }
            with mock.patch.object(suite, 'invoke', return_value=(14, b'', b'', 0.01)):
                res = suite.judge_language_ac(ac_run_row, out, out, out, {}, 't4')
                self.assertEqual(res['result'], 'FAIL')
                self.assertTrue(any('exit mismatch' in m for m in res['mismatches']))
            a2r_run_row = {
                'case': 'av.parity.1078.baseline-value', 'check': 'a2r', 'backend': 'a2r',
                'source_sha256': src_sha,
                'expect': {'completion': {'kind': 'success'}, 'exit': 0, 'stdout': {'text': 'value:15\n'}, 'stderr': None},
                'prepared': {'status': 'ready', 'artifact': 'y.elf'},
            }
            with mock.patch.object(suite, 'invoke', return_value=(0, b'value:14\n', b'', 0.01)):
                res = suite.judge_language_a2r(a2r_run_row, out, out, out, {}, 't5')
                self.assertEqual(res['result'], 'FAIL')
                self.assertTrue(any('stdout mismatch' in m for m in res['mismatches']))

            # AV text-channel result object ({format, text}) passes on match and fails on mutation.
            import base64
            av_src = 'print("I won!")\n"succ"\n'
            av_sha = hashlib.sha256(av_src.encode('utf-8')).hexdigest()
            av_row = {
                'case': 'legacy.04_control_flow.004_if_with_bool', 'check': 'av', 'backend': 'av',
                'recipe': 'ac-av/language-source-run-v1', 'virtual_path': 'if_with_bool.at',
                'entry': 'd_main', 'caps': ['ac.source.language.av/v1', 'console.stdout', 'console.stderr'],
                'source_text': av_src, 'source_sha256': av_sha,
                'expect': {
                    'completion': {'kind': 'success'}, 'exit': None, 'av_channel': 'text',
                    'result': {'format': 'legacy-display', 'text': 'succ'},
                    'stdout': {'text': 'I won!\n'}, 'stderr': {'text': ''},
                },
            }
            def fake_av(argv, cwd, env, timeout, *, input_bytes=None):
                req = json.loads(input_bytes.decode('utf-8'))
                resp = {
                    'schema': 'avworker/1', 'nonce': req['nonce'], 'request_hash': req['request_hash'],
                    'ok': {
                        'recipe': req['recipe'], 'av_core_version': 'av.closures/1',
                        'steps': [{
                            'outcome': 'success', 'channel': 'text', 'value_text': 'succ',
                            'console': {
                                'stdout_b64': base64.b64encode(b'I won!\n').decode('ascii'),
                                'stderr_b64': '',
                            },
                        }],
                    },
                }
                return (0, (json.dumps(resp) + '\n').encode('utf-8'), b'', 0.01)
            with mock.patch.object(suite, 'invoke', side_effect=fake_av):
                self.assertEqual(suite.judge_language_av(av_row, out, out, out, {}, 't6')['result'], 'PASS')
                mut_av = copy.deepcopy(av_row)
                mut_av['expect']['result']['text'] = 'failed'
                bad_av = suite.judge_language_av(mut_av, out, out, out, {}, 't7')
                self.assertEqual(bad_av['result'], 'FAIL')
                self.assertTrue(any('result mismatch' in m for m in bad_av['mismatches']))

    def test_linux_language_multifile_project_rides_all_three_backends(self):
        """PLAN-1251: a case with sibling modules reaches the workers as the
        same `project` the Windows parents send; a drifting or duplicated
        sibling is rejected before execution and a sibling-bound diagnostic
        is judged against the sibling's own source hash."""
        import base64
        import hashlib
        import importlib
        import ace_linux_suite as suite

        spec = importlib.util.spec_from_file_location('prepare_ace_linux', ROOT / 'scripts' / 'prepare_ace_linux.py')
        prep = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(prep)
        entry = 'use model.Item\nuse std.json: encode\nuse pkg.util.run\nfn main() int { return 42 }\n'
        model = 'pub type Item { code Str }\n'
        util = 'pub fn run() int { return 1 }\n'
        sha = lambda text: hashlib.sha256(text.encode('utf-8')).hexdigest()  # noqa: E731
        files = [{'path': 'model.at', 'text': model, 'sha256': sha(model)},
                 {'path': 'util.at', 'text': util, 'sha256': sha(util)},
                 {'path': 'pkg/lib.at', 'text': util, 'sha256': sha(util)},
                 {'path': 'other/leaf.at', 'text': util, 'sha256': sha(util)}]
        uses = prep._source_uses([entry, *(f['text'] for f in files)])
        modules = prep._a2r_package_modules(files, uses)
        # `use model.Item` names the entry package; `use std.json:` a foreign
        # package; `use pkg.util.run` package `pkg`; an unimported sibling stays `app`.
        self.assertEqual([(m['path'], m['package']) for m in modules],
                         [('model.at', 'app'), ('util.at', 'pkg'), ('pkg/lib.at', 'app'), ('other/leaf.at', 'app')])
        self.assertEqual(sorted(set(uses)), [('', 'model'), ('pkg', 'util'), ('std', 'json')])

        project = {'entry_path': 'main.at', 'files': files}
        src_sha = sha(entry)
        row = {
            'case': 'av.parity.1124.json-csv-packages', 'check': 'av', 'backend': 'av',
            'recipe': 'ac-av/language-source-run-v1', 'entry': 'd_main',
            'caps': ['ac.source.language.av/v1'], 'state': 'RUN', 'skip': None,
            'virtual_path': 'main.at', 'source_text': entry, 'source_sha256': src_sha,
            'expect': {'completion': {'kind': 'success'}, 'exit': 42, 'stdout': {'text': ''}, 'stderr': {'text': ''}},
            'project': project,
        }
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            seen = {}

            def fake_av(argv, cwd, env, timeout, *, input_bytes=None):
                req = json.loads(input_bytes.decode('utf-8'))
                seen['project'] = req.get('project')
                resp = {'schema': 'avworker/1', 'nonce': req['nonce'], 'request_hash': req['request_hash'],
                        'ok': {'recipe': req['recipe'], 'av_core_version': 'av.closures/1',
                               'steps': [{'outcome': 'exit', 'value': 42,
                                          'console': {'stdout_b64': '', 'stderr_b64': ''}}]}}
                return (0, (json.dumps(resp) + '\n').encode('utf-8'), b'', 0.01)
            with mock.patch.object(suite, 'invoke', side_effect=fake_av):
                self.assertEqual(suite.judge_language_av(row, out, out, out, {}, 'p0')['result'], 'PASS')
            self.assertEqual(seen['project'], {
                'entry_path': 'main.at',
                'files': [{'path': f['path'], 'source_b64': base64.b64encode(f['text'].encode('utf-8')).decode('ascii')}
                          for f in files]})
            single = copy.deepcopy(row)
            single.pop('project')
            with mock.patch.object(suite, 'invoke', side_effect=fake_av):
                suite.judge_language_av(single, out, out, out, {}, 'p1')
            self.assertIsNone(seen['project'])

            # A diagnostic bound to the FAILING sibling file is the same verdict
            # as one bound to the entry; an unrelated hash is not.
            ac_row = copy.deepcopy(row)
            ac_row['backend'] = ac_row['check'] = 'ac-direct'
            ac_row['expect'] = {'completion': {'kind': 'error', 'stage': 'typecheck', 'code': 'source.type'}}
            ac_row['prepared'] = {'status': 'diagnosed', 'source_error': {
                'schema': 'mn.source-diagnostic/1', 'path': 'model.at',
                'source_sha256': sha(model), 'primary': 0,
                'causes': [{'stage': 'typecheck', 'code': 'source.type', 'message': 'bad'}]}}
            self.assertEqual(suite.judge_language_ac(ac_row, out, out, out, {}, 'p2')['result'], 'PASS')
            ac_row['prepared']['source_error']['source_sha256'] = sha('unrelated')
            self.assertTrue(any('source_sha256 mismatch' in m for m in
                                suite.judge_language_ac(ac_row, out, out, out, {}, 'p3')['mismatches']))
            # the envelope is bound to the file its path NAMES (as the Windows
            # parent binds it): the sibling's hash under another path, or under
            # the entry path, is a mismatch
            ac_row['prepared']['source_error']['source_sha256'] = sha(model)
            for named in ('util.at', 'main.at'):
                ac_row['prepared']['source_error']['path'] = named
                self.assertTrue(any('source_sha256 mismatch' in m for m in
                                    suite.judge_language_ac(ac_row, out, out, out, {}, f'p-{named}')['mismatches']))

            # Admission: the intact project passes; a drifting sibling hash and
            # a duplicate sibling path are refused before any execution.
            bundle = out / 'bundle'
            bundle.mkdir()
            plan = {'schema': 'ace-linux-language-plan/1', 'rows': [row],
                    'expected_cells': [[row['case'], row['check'], row['backend']]]}
            plan_file = bundle / suite.LANGUAGE_PLAN
            plan_file.write_text(json.dumps(plan), encoding='utf-8')
            self.assertEqual(len(suite.admit_language_plan(bundle, {'files': {}})['rows']), 1)
            drift = copy.deepcopy(plan)
            drift['rows'][0]['project']['files'][0]['text'] = model + '// drift\n'
            plan_file.write_text(json.dumps(drift), encoding='utf-8')
            with self.assertRaisesRegex(ValueError, 'project file SHA-256 drift'):
                suite.admit_language_plan(bundle, {'files': {}})
            dup = copy.deepcopy(plan)
            dup['rows'][0]['project']['files'].append(dict(files[0]))
            plan_file.write_text(json.dumps(dup), encoding='utf-8')
            with self.assertRaisesRegex(ValueError, 'duplicate project path'):
                suite.admit_language_plan(bundle, {'files': {}})

    def test_linux_language_judges_authenticated_trap_and_result_frames(self):
        """PLAN-1251: the Linux AC judge reads the language lane's run-stage
        transport the way the Windows parent does — an authenticated trap
        line is a run-stage `mn.trap.*` diagnosis, a result frame is the
        text/object channel, guest stderr never carries either, and a line
        without THIS link's nonce (or the wrong exit) is no observation."""
        import hashlib
        import ace_linux_suite as suite

        nonce = '0123456789abcdef'
        trap_line = f'MN-LANG-TRAP {nonce} mn.trap.int-overflow\n'
        result_line = f'MN-LANG-RESULT {nonce} text ' + b'42'.hex() + '\n'
        # trap + exit 70 -> the trap code; the line is stripped from guest stderr
        self.assertEqual(suite._language_transport(70, b'guest\n' + trap_line.encode(), nonce),
                         ('mn.trap.int-overflow', None, b'guest\n'))
        # Linux scalar TrapProbe uses the six typed_entry::trap_label reasons;
        # these are authenticated exactly like the existing collection traps.
        for kind in ('mn.trap.div-overflow', 'mn.trap.add-overflow', 'mn.trap.sub-overflow',
                     'mn.trap.mul-overflow', 'mn.trap.neg-overflow'):
            self.assertEqual(
                suite._language_transport(70, f'MN-LANG-TRAP {nonce} {kind}\n'.encode(), nonce)[0],
                kind)
        # result frame + exit 0 -> the channel pair
        self.assertEqual(suite._language_transport(0, result_line.encode(), nonce),
                         (None, ('text', '42'), b''))
        # wrong exit for the line, a foreign nonce, an unknown kind, a forged
        # duplicate and a malformed frame are all "no observation"
        self.assertEqual(suite._language_transport(0, trap_line.encode(), nonce)[0], None)
        self.assertEqual(suite._language_transport(70, trap_line.encode(), 'f' * 16)[0], None)
        forged = f'MN-LANG-TRAP {nonce} mn.trap.bogus\n'.encode()
        self.assertEqual(suite._language_transport(70, forged, nonce)[0], None)
        twice = (trap_line + trap_line).encode()
        self.assertEqual(suite._language_transport(70, twice, nonce)[0], None)
        bad_frame = f'MN-LANG-RESULT {nonce} text zz\n'.encode()
        self.assertEqual(suite._language_transport(0, bad_frame, nonce)[1], None)
        # as the native readers: one bad line voids the whole observation,
        # whatever valid line precedes or follows it
        bad_then_good = bad_frame + result_line.encode()
        self.assertEqual(suite._language_transport(0, bad_then_good, nonce)[1], None)
        good_then_bad = result_line.encode() + bad_frame
        self.assertEqual(suite._language_transport(0, good_then_bad, nonce)[1], None)
        bogus_then_good = forged + trap_line.encode()
        self.assertEqual(suite._language_transport(70, bogus_then_good, nonce)[0], None)
        not_hex = (f'MN-LANG-RESULT {nonce} text 4x\n').encode()
        self.assertEqual(suite._language_transport(0, not_hex, nonce)[1], None)
        # well-formed hex whose bytes are not UTF-8 voids the frame instead of
        # raising (the native reader's `String::from_utf8(...).ok()?`)
        not_utf8 = (f'MN-LANG-RESULT {nonce} text ff\n').encode()
        self.assertEqual(suite._language_transport(0, not_utf8, nonce)[1], None)
        # trailing ASCII whitespace is trimmed before a line is matched
        padded = (trap_line.rstrip('\n') + ' \t ').encode()
        self.assertEqual(suite._language_transport(70, padded, nonce),
                         ('mn.trap.int-overflow', None, b''))
        # a lone CR inside guest bytes is not a line break for the native reader
        cr_guest = b'a\rb\n' + trap_line.encode()
        self.assertEqual(suite._language_transport(70, cr_guest, nonce)[2], b'a\rb\n')

        # PLAN-1258: authenticated 32-bit wide exit frame (MN-LANG-EXIT)
        wide_603 = f'MN-LANG-EXIT {nonce} 0000025b\n'.encode()
        wide_neg1 = f'MN-LANG-EXIT {nonce} ffffffff\n'.encode()
        self.assertEqual(suite._language_wide_exit(91, b'g\n' + wide_603, nonce), (603, None, b'g\n'))
        self.assertEqual(suite._language_wide_exit(255, wide_neg1, nonce), (-1, None, b''))
        # kernel exit mismatch is rejected
        val, err, _ = suite._language_wide_exit(92, wide_603, nonce)
        self.assertIsNone(val)
        self.assertIn('wide-exit mismatch', err)
        # forged wrong nonce is ignored (no wide_exit)
        self.assertEqual(suite._language_wide_exit(91, wide_603, 'f' * 16)[0], None)

        # PLAN-1263: A2R lowering refusal maps to backend / a2x.* matching ac_a2r_lang.rs
        a2r_row = {
            'case': 'uam', 'check': 'a2r', 'backend': 'a2r', 'source_sha256': 'a' * 64,
            'prepared': {'status': 'build_error', 'stage': 'lowering',
                         'detail': 'lowering: a2x.unsupported-expr: use-after-move: read at 65..66'},
            'expect': {'completion': {'kind': 'error', 'stage': 'backend',
                                      'code': 'a2x.unsupported-expr',
                                      'message': {'kind': 'contains', 'text': 'use-after-move'}}},
        }
        with tempfile.TemporaryDirectory() as tmp2:
            out2 = Path(tmp2)
            res = suite.judge_language_a2r(a2r_row, out2, out2, out2, {}, 'k')
            self.assertEqual(res['result'], 'PASS')
            self.assertEqual(res['outcome'], 'diagnosed')

        src_sha = hashlib.sha256(b'x').hexdigest()
        base = {'case': 'c', 'check': 'ac-direct', 'backend': 'ac-direct', 'source_sha256': src_sha,
                'prepared': {'status': 'ready', 'artifact': 'a.elf', 'arm': 'collections',
                             'lang_error': False, 'lang_nonce_hex': nonce}}
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)

            def run(row, code, stderr):
                with mock.patch.object(suite, 'invoke', return_value=(code, b'', stderr, 0.01)):
                    return suite.judge_language_ac(row, out, out, out, {}, 'k')

            trap_row = {**copy.deepcopy(base),
                        'expect': {'completion': {'kind': 'error', 'stage': 'run', 'code': 'mn.trap.int-overflow'},
                                   'exit': None, 'stdout': None, 'stderr': {'text': 'guest\n'}}}
            good = run(trap_row, 70, b'guest\n' + trap_line.encode())
            self.assertEqual((good['result'], good['trap']), ('PASS', 'mn.trap.int-overflow'))
            # the bare exit 70 without the authenticated line stays unobserved
            self.assertEqual(run(trap_row, 70, b'guest\n')['result'], 'FAIL')
            other = copy.deepcopy(trap_row)
            other['expect']['completion']['code'] = 'mn.trap.div-by-zero'
            self.assertTrue(any('code mismatch' in m for m in run(other, 70, trap_line.encode())['mismatches']))
            # a success oracle rejects a program that trapped
            success_trap = {**copy.deepcopy(base),
                            'expect': {'completion': {'kind': 'success'}, 'exit': 42, 'stdout': None, 'stderr': None}}
            self.assertEqual(run(success_trap, 70, trap_line.encode())['result'], 'FAIL')
            # the result frame serves the channel oracle; a scalar-exit oracle refuses it
            channel_row = {**copy.deepcopy(base),
                           'expect': {'completion': {'kind': 'success'}, 'exit': None, 'av_channel': 'text',
                                      'result': '42', 'stdout': None, 'stderr': None}}
            self.assertEqual(run(channel_row, 0, result_line.encode())['result'], 'PASS')
            scalar = {**copy.deepcopy(base),
                      'expect': {'completion': {'kind': 'success'}, 'exit': 42, 'stdout': None, 'stderr': None}}
            self.assertTrue(any('no text/object result frame' in m
                                for m in run(scalar, 0, result_line.encode())['mismatches']))
            # an uncaught language error (exit 73 + authenticated trailer) is the
            # run-stage `lang.error` diagnosis for an error oracle, and a FAILURE
            # for a success oracle — never a vacuous pass
            lang_err_row = {**copy.deepcopy(base), 'prepared': {**base['prepared'], 'lang_error': True}}
            uncaught = f'MN-LANG-ERROR: uncaught lang failure\nMN-LANG-EXIT {nonce}\n'.encode()
            lang_err_row['expect'] = {'completion': {'kind': 'error', 'stage': 'run', 'code': 'lang.error',
                                                     'message': {'contains': 'uncaught'}}}
            self.assertEqual(run(lang_err_row, 73, uncaught)['result'], 'PASS')
            lang_err_row['expect'] = {'completion': {'kind': 'success'}, 'exit': 42, 'stdout': None, 'stderr': None}
            died = run(lang_err_row, 73, uncaught)
            self.assertEqual(died['result'], 'FAIL')
            self.assertTrue(any('unexpected lang.error' in m for m in died['mismatches']))

        # the native `verify` producer stage is the direct AC probe `typecheck`
        # stage (a `mir.*` cause keeps Verify); the AV/A2R oracles keep the
        # producer's own name
        self.assertEqual(suite._mn_corpus_stage('verify', 'source.type-mismatch'), 'typecheck')
        self.assertEqual(suite._mn_corpus_stage('verify', 'mir.profile-type'), 'verify')
        self.assertEqual(suite._mn_corpus_stage('text', 'source.syntax'), 'parse')
        self.assertEqual(suite._corpus_stage('verify'), 'verify')
        # AV has its own Windows-parent vocabulary: unknown stages default to
        # verify, while the shared direct-AC/A2R STAGE_MAP stays untouched.
        self.assertEqual(suite._av_corpus_stage('lower'), 'verify')
        self.assertEqual(suite._av_corpus_stage('admission'), 'parse')
        self.assertEqual(suite._av_corpus_stage('frontend'), 'parse')
        self.assertEqual(suite._av_corpus_stage('parse'), 'parse')
        self.assertEqual(suite._av_corpus_stage('text'), 'parse')
        self.assertEqual(suite._av_corpus_stage('resolve'), 'resolve')
        self.assertEqual(suite._av_corpus_stage('bind'), 'resolve')
        self.assertEqual(suite._av_corpus_stage('typecheck'), 'typecheck')
        self.assertEqual(suite._av_corpus_stage('run'), 'run')
        self.assertEqual(suite._corpus_stage('lower'), 'lower')
        with tempfile.TemporaryDirectory() as tmp2:
            mn_diag = {'case': 'c', 'check': 'ac-direct', 'backend': 'ac-direct',
                       'source_sha256': src_sha,
                       'expect': {'completion': {'kind': 'error', 'stage': 'typecheck',
                                                 'code': 'source.type-mismatch'}},
                       'prepared': {'status': 'diagnosed', 'source_error': {
                           'schema': 'mn.source-diagnostic/1', 'source_sha256': src_sha, 'primary': 0,
                           'causes': [{'stage': 'verify', 'code': 'source.type-mismatch',
                                       'message': 'bad'}]}}}
            self.assertEqual(suite.judge_language_ac(mn_diag, Path(tmp2), Path(tmp2), Path(tmp2), {},
                                                     'k9')['result'], 'PASS')
        av_src_sha = hashlib.sha256(b'y').hexdigest()
        av_row = {'case': 'c', 'check': 'av', 'backend': 'av', 'recipe': 'ac-av/language-source-run-v1',
                  'virtual_path': 'main.at', 'entry': 'd_main', 'caps': [], 'source_text': 'y',
                  'source_sha256': av_src_sha,
                  'expect': {'completion': {'kind': 'error', 'stage': 'run', 'code': 'av.trap.int-overflow'}}}

        def fake_trap(argv, cwd, env, timeout, *, input_bytes=None):
            req = json.loads(input_bytes.decode('utf-8'))
            resp = {'schema': 'avworker/1', 'nonce': req['nonce'], 'request_hash': req['request_hash'],
                    'ok': {'recipe': req['recipe'], 'av_core_version': 'av.closures/1',
                           'steps': [{'outcome': 'trap', 'trap': 'av.trap.int-overflow',
                                      'console': {'stdout_b64': '', 'stderr_b64': ''}}]}}
            return (0, (json.dumps(resp) + '\n').encode('utf-8'), b'', 0.01)
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(suite, 'invoke', side_effect=fake_trap):
            out = Path(tmp)
            judged = suite.judge_language_av(av_row, out, out, out, {}, 'a0')
            self.assertEqual((judged['result'], judged['trap']), ('PASS', 'av.trap.int-overflow'))
            av_row['expect']['completion']['code'] = 'av.trap.div-by-zero'
            self.assertTrue(any('code mismatch' in m for m in
                                suite.judge_language_av(av_row, out, out, out, {}, 'a1')['mismatches']))

    def test_linux_language_judges_the_node_cpu_oracle_on_av_and_direct_ac(self):
        """PLAN-1251: the PLAN-1095 `nodes` oracle — the AV step's own node
        report and, on direct AC, the shipped 979 observer run on the exact
        source, served by `av-worker node-observe` — is judged by exact,
        order-sensitive view texts per node name."""
        import base64
        import hashlib
        import ace_linux_suite as suite

        nodes = [{'name': 'Hello', 'head_role': 'leaf', 'view': {'role': 'view',
                                                                'texts': [{'role': 'text', 'value': '你好'}]}}]
        self.assertEqual(suite._check_nodes_oracle([['Hello', ['你好']]], nodes), [])
        self.assertTrue(any('expected Hello' in m for m in
                            suite._check_nodes_oracle([['Hello', ['你好', 'x']]], nodes)))
        self.assertTrue(any('<missing>' in m for m in
                            suite._check_nodes_oracle([['Other', ['你好']]], nodes)))
        self.assertEqual(suite._check_nodes_oracle(None, []), [])

        src_sha = hashlib.sha256(b'n').hexdigest()
        common = {'case': 'av.parity.1095.node-ordinary-coexist', 'source_sha256': src_sha, 'source_text': 'n',
                  'virtual_path': 'main.at', 'state': 'RUN', 'skip': None, 'project': None, 'expect': {'completion': {'kind': 'success'}, 'exit': 42,
                                                        'stdout': {'text': ''}, 'stderr': {'text': ''},
                                                        'nodes': [['Hello', ['你好']]]}}
        av_row = {**common, 'check': 'av', 'backend': 'av', 'recipe': 'ac-av/language-source-run-v1',
                  'entry': 'd_main', 'caps': []}
        ac_row = {**common, 'check': 'ac-direct', 'backend': 'ac-direct',
                  'prepared': {'status': 'ready', 'artifact': 'n.elf', 'arm': 'generic',
                               'lang_error': False, 'lang_nonce_hex': '0011223344556677'}}

        def fake(argv, cwd, env, timeout, *, input_bytes=None):
            if argv[0].name == 'n.elf':
                return (42, b'', b'', 0.01)
            if argv[1:] == ['node-observe']:
                req = json.loads(input_bytes.decode('utf-8'))
                self.assertEqual((base64.b64decode(req['source_b64']), req['source_path']), (b'n', 'main.at'))
                return (0, json.dumps({'schema': 'avworker/1', 'op': 'node-observe',
                                          'nodes': nodes if observer_ok[0] else None}).encode('utf-8') + b'\n',
                        b'', 0.01)
            req = json.loads(input_bytes.decode('utf-8'))
            resp = {'schema': 'avworker/1', 'nonce': req['nonce'], 'request_hash': req['request_hash'],
                    'ok': {'recipe': req['recipe'], 'av_core_version': 'av.closures/1',
                           'steps': [{'outcome': 'exit', 'value': 42, 'nodes': nodes if av_nodes[0] else [],
                                      'console': {'stdout_b64': '', 'stderr_b64': ''}}]}}
            return (0, (json.dumps(resp) + '\n').encode('utf-8'), b'', 0.01)

        observer_ok, av_nodes = [True], [True]
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(suite, 'invoke', side_effect=fake):
            out = Path(tmp)
            self.assertEqual(suite.judge_language_av(av_row, out, out, out, {}, 'n0')['result'], 'PASS')
            judged = suite.judge_language_ac(ac_row, out, out, out, {}, 'n1')
            self.assertEqual((judged['result'], judged['nodes']), ('PASS', nodes))
            # an AV step without the node report, or an observer that saw nothing, fails the row
            av_nodes[0] = False
            self.assertTrue(any('nodes texts mismatch' in m for m in
                                suite.judge_language_av(av_row, out, out, out, {}, 'n2')['mismatches']))
            av_nodes[0] = True
            observer_ok[0] = False
            self.assertTrue(any('nodes texts mismatch' in m for m in
                                suite.judge_language_ac(ac_row, out, out, out, {}, 'n3')['mismatches']))
            # a worker without the operation (an older bundle) is a named failure
            with mock.patch.object(suite, 'invoke', side_effect=[
                    (42, b'', b'', 0.01), (2, b'', b'unknown request', 0.01)]):
                stale = suite.judge_language_ac(ac_row, out, out, out, {}, 'n4')
            self.assertEqual(stale['result'], 'FAIL')
            self.assertTrue(any('no node report' in m for m in stale['mismatches']))

    def test_linux_language_a2r_judges_nonzero_runtime_exit_as_program_exit(self):
        import ace_linux_suite as suite
        row = {
            'case': 'av.parity.1090.closed-send',
            'check': 'a2r',
            'backend': 'a2r',
            'prepared': {'status': 'ready', 'artifact': 'lang-000-a2r.elf'},
            'expect': {
                'completion': {'kind': 'error', 'stage': 'run', 'code': 'a2x.program-exit', 'message': {'contains': 'closed'}},
                'exit': None,
                'stdout': None,
                'stderr': None,
            },
        }
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            with mock.patch.object(suite, 'invoke', return_value=(70, b'', b'send on closed task\n', 0.01)):
                ok = suite.judge_language_a2r(row, out, out, out, {}, 'r0')
            self.assertEqual(ok['result'], 'PASS', ok)
            with mock.patch.object(suite, 'invoke', return_value=(0, b'', b'closed\n', 0.01)):
                zero_exit = suite.judge_language_a2r(row, out, out, out, {}, 'r1')
            self.assertEqual(zero_exit['result'], 'FAIL')
            with mock.patch.object(suite, 'invoke', return_value=(70, b'', b'other failure\n', 0.01)):
                wrong_msg = suite.judge_language_a2r(row, out, out, out, {}, 'r2')
            self.assertEqual(wrong_msg['result'], 'FAIL')

    def test_linux_language_admits_providers_and_rejects_bad_so_elf(self):
        import ace_linux_suite as suite
        with tempfile.TemporaryDirectory() as tmp:
            bundle = Path(tmp)
            # Dynamic ELF64 ET_DYN header (e_type=3, e_machine=62)
            dyn_elf = bytearray(64)
            dyn_elf[:7] = b'\x7fELF\x02\x01\x01'
            dyn_elf[16:18] = (3).to_bytes(2, 'little')
            dyn_elf[18:20] = (62).to_bytes(2, 'little')
            so_path = bundle / 'providers' / 'py' / 'out' / 'libpy_bridge.so'
            so_path.parent.mkdir(parents=True, exist_ok=True)
            so_path.write_bytes(bytes(dyn_elf))
            suite.check_elf(so_path, static=False)
            bad_so = bundle / 'providers' / 'py' / 'out' / 'bad.so'
            bad_so.write_bytes(b'MZ' + b'\x00' * 62)
            with self.assertRaisesRegex(ValueError, 'not a little-endian ELF64 artifact'):
                suite.check_elf(bad_so, static=False)

    def test_linux_language_admits_and_rejects_drifted_import_module(self):
        import ace_linux_suite as suite
        with tempfile.TemporaryDirectory() as tmp:
            bundle = Path(tmp)
            mod_text = 'x = 42\n'
            mod_sha = hashlib.sha256(mod_text.encode('utf-8')).hexdigest()
            src_text = 'fn main() int { return 0 }\n'
            src_sha = hashlib.sha256(src_text.encode('utf-8')).hexdigest()
            row = {
                'case': 'c1', 'check': 'av', 'backend': 'av', 'state': 'RUN',
                'source_text': src_text, 'source_sha256': src_sha,
                'import_module': {'path': 'm/mod.py', 'text': mod_text, 'sha256': mod_sha},
            }
            plan = {'schema': 'ace-linux-language-plan/1', 'expected_cells': [['c1', 'av', 'av']], 'rows': [row]}
            (bundle / suite.LANGUAGE_PLAN).write_text(json.dumps(plan), encoding='utf-8')
            admitted = suite.admit_language_plan(bundle, {'files': {}})
            self.assertEqual(admitted['rows'][0]['import_module']['sha256'], mod_sha)
            row['import_module']['text'] = 'x = 99\n'
            (bundle / suite.LANGUAGE_PLAN).write_text(json.dumps(plan), encoding='utf-8')
            with self.assertRaisesRegex(ValueError, 'import_module SHA-256 drift'):
                suite.admit_language_plan(bundle, {'files': {}})

    def test_linux_language_python_reference_checks_drift_and_1ulp_bound(self):
        import ace_linux_suite as suite
        self.assertEqual(suite._f32_ulp_distance('0.2370201', '0.23702012'), 1)
        self.assertGreater(suite._f32_ulp_distance('0.2370201', '0.2370205'), 1)
        self.assertIsNone(suite._f32_ulp_distance('torch.Size([4, 1])', 'torch.Size([4, 1])'))
        with tempfile.TemporaryDirectory() as tmp:
            bundle = Path(tmp)
            ref_text = 'print("ok")\n'
            ref_sha = hashlib.sha256(ref_text.encode('utf-8')).hexdigest()
            src_text = 'fn main() int { return 0 }\n'
            src_sha = hashlib.sha256(src_text.encode('utf-8')).hexdigest()
            row = {
                'case': 'c1', 'check': 'av', 'backend': 'av', 'state': 'RUN',
                'source_text': src_text, 'source_sha256': src_sha,
                'python_reference': {'path': 'ref.py', 'case_arg': 'x', 'text': ref_text, 'sha256': ref_sha},
            }
            plan = {'schema': 'ace-linux-language-plan/1', 'expected_cells': [['c1', 'av', 'av']], 'rows': [row]}
            (bundle / suite.LANGUAGE_PLAN).write_text(json.dumps(plan), encoding='utf-8')
            admitted = suite.admit_language_plan(bundle, {'files': {}})
            self.assertEqual(admitted['rows'][0]['python_reference']['sha256'], ref_sha)
            row['python_reference']['text'] = 'print("tampered")\n'
            (bundle / suite.LANGUAGE_PLAN).write_text(json.dumps(plan), encoding='utf-8')
            with self.assertRaisesRegex(ValueError, 'python_reference SHA-256 drift'):
                suite.admit_language_plan(bundle, {'files': {}})


    def test_incompatible_packages_remain_separate(self):
        self.assertEqual(len(fixed.invocations(fixed.select(['http', 'autodown'], self.value, self.groups))), 2)

    def test_shared_nextest_config_package_operators_match_every_workspace_that_loads_it(self):
        # PLAN-1108 G-01: the AAC selectors added by PLAN-1056/1045 matched no
        # package of the root workspace, so aavm/auto-lang/auto-lang-core (and
        # with them the batch gate) failed at `nextest list` before any test ran.
        loading = {}
        for group in self.groups.values():
            config = fixed.config_file(group)
            if group['runner'] == 'nextest' and config:
                loading.setdefault((group['workspace'], config), []).append(group['name'])
        self.assertIn(('experimental/ase-m0', '../../.config/nextest-full.toml'), loading)
        members = {workspace: workspace_members(workspace) for workspace, _ in loading}
        for (workspace, config), names in loading.items():
            # The oracle sees the graph nextest sees: each group's own packages are in it.
            for name in names:
                args = self.groups[name]['args']
                for package in [args[i + 1] for i, arg in enumerate(args[:-1]) if arg == '-p']:
                    self.assertIn(package, members[workspace], (workspace, name, package))
            document = tomllib.loads((ROOT / workspace / config).read_text(encoding='utf-8'))
            with self.subTest(workspace=workspace, config=config):
                self.assertEqual(unmatched_package_operators(document, members[workspace]), [], names)
        # A selector is valid per workspace: what it needs is one match for each
        # of its operators in that graph, whichever workspace it is.
        original = {'profile': {'default': {'overrides': [
            {'filter': 'package(/^(ace-aac-support-conformance)$/) and not package(/^(auto-lang)$/)',
             'test-group': 'ace-aac'}]}}}
        # The pre-PLAN-1119 selectors: neither the package nor the member exists
        # in the standalone ase-m0 workspace, and the package exists in neither
        # the root nor... the ACE workspace has the package but lacks the member.
        self.assertEqual(unmatched_package_operators(original, members['experimental/ase-m0']),
                         ['^(ace-aac-support-conformance)$', '^(auto-lang)$'])
        self.assertEqual(unmatched_package_operators(original, members['.']), [])

    def test_aac_groups_keep_their_bounded_group_and_its_binding(self):
        # PLAN-1108 V-02: each AAC family runs at most four cases at once; the
        # limit lives in the shared full config as a group plus one binding
        # override. Both halves are required for the limit to take effect.
        config = tomllib.loads((ROOT / '.config/nextest-full.toml').read_text(encoding='utf-8'))

        def bound(document, name, package):
            limits = document['test-groups']
            return (limits[name]['max-threads'] if name in limits else None,
                    len([row for row in document['profile']['default']['overrides']
                         if row.get('test-group') == name and package in row['filter']]))
        for name in ('ace-aac', 'ace-aac-host', 'ace-aac-incremental', 'ace-aac-gen1'):
            args = self.groups[name]['args']
            package = args[args.index('-p') + 1]
            with self.subTest(group=name):
                self.assertEqual(self.groups[name]['workspace'], '.')
                self.assertEqual(fixed.config_file(self.groups[name]), '.config/nextest-full.toml')
                self.assertEqual(bound(config, name, package), (4, 1))
                without_limit = copy.deepcopy(config)
                del without_limit['test-groups'][name]
                self.assertEqual(bound(without_limit, name, package), (None, 1))
                without_binding = copy.deepcopy(config)
                without_binding['profile']['default']['overrides'] = [
                    row for row in without_binding['profile']['default']['overrides']
                    if row.get('test-group') != name]
                self.assertEqual(bound(without_binding, name, package), (4, 0))

    def test_all_is_explicit_language_only(self):
        names = {r['name'] for r in fixed.select(['all'], self.value, self.groups)}
        self.assertIn('auto-lang', names)
        self.assertIn('auto-host-runtime', names)
        self.assertFalse(names.intersection({'auto-lang-core', 'auto-lex', 'parser', 'infer', 'lexer'}))
        # PLAN-898 user ruling: `all` is the language-side union only; ACE
        # domain groups (incl. ace-host) run explicitly via `cargo t ace`.
        self.assertNotIn('ace-host', names)
        self.assertFalse(any(n.startswith('ace-') or n.startswith('case-ace-')
                             for n in names) or any(
            self.groups[n].get('domain') == 'ace' for n in names))
        self.assertIn('case-pilot', names)
        for target in ('av', 'a2r'):
            name = 'case-pilot-' + target
            self.assertNotIn(name, names)
            self.assertEqual(self.groups[name]['domain'], 'ace')
            self.assertEqual(self.groups[name]['target'], target)
        self.assertNotIn('daily', names)
        self.assertNotIn('autodown', names)  # covered by full package; avoid repeated execution
        with self.assertRaises(ValueError):
            fixed.select(['all', 'autodown'], self.value, self.groups)

    def test_namespace_descendants_not_only_tests_submodule(self):
        expression = self.groups['autodown']['expression']
        self.assertIn('^autodown::', expression)
        self.assertNotIn('^autodown::tests::', expression)

    def test_shared_target_does_not_redirect_nested_shim_builds(self):
        group = fixed.invocations([self.groups['ace-native']])[0]
        args = fixed.nextest_args(group)
        self.assertEqual(args[args.index('--target-dir') + 1], str(ROOT / 'target'))
        self.assertFalse((ROOT / 'crates/native/.cargo/config.toml').exists())

    def test_outer_target_override_does_not_leak_to_private_build_consumers(self):
        import os
        target = ROOT / 'target/isolated-outer-control'
        group = fixed.invocations([self.groups['autodown']])[0]
        listing = subprocess.CompletedProcess([], 0, json.dumps(self.enumeration()).encode(), b'')
        terminal = {'type': 'test', 'event': 'ok', 'name': 'p::p$parser::decls::a'}
        execution = subprocess.CompletedProcess([], 0, (json.dumps(terminal) + '\n').encode(), b'')
        with mock.patch.object(os, 'environ', {**os.environ, 'CARGO_TARGET_DIR': str(target)}), tempfile.TemporaryDirectory() as temp:
            with mock.patch.object(fixed, 'invoke', side_effect=[(listing, {}), (execution, {})]) as invoke:
                self.assertEqual(fixed.run_rust(group, Path(temp), dict(os.environ))['outcome'], 'PASS')
                for call in invoke.call_args_list:
                    argv, _, env = call.args[:3]
                    self.assertEqual(argv[argv.index('--target-dir') + 1], str(target.resolve()))
                    self.assertNotIn('CARGO_TARGET_DIR', env)
            for name, directory in [('ace-native', 'target'), ('ace-batch', 'target/test-tools/batch')]:
                argv = fixed.nextest_args(fixed.invocations([self.groups[name]])[0])
                self.assertEqual(argv.count('--target-dir'), 1)
                self.assertEqual(argv[argv.index('--target-dir') + 1], str(ROOT / directory))

    def test_ace_declaration_in_legacy_group_fails_before_execution(self):
        doc = self.enumeration()
        suite = doc['rust-suites']['p']
        suite['testcases'] = {'test_cases::ac_mn::collections::controls::unexpected': {
            'ignored': False, 'filter-match': {'status': 'matches'}}}
        listing = subprocess.CompletedProcess([], 0, json.dumps(doc).encode(), b'')
        group = fixed.invocations([self.groups['daily']])[0]
        with tempfile.TemporaryDirectory() as temp, mock.patch.object(fixed, 'invoke', return_value=(listing, {})) as invoke:
            with self.assertRaisesRegex(ValueError, 'leaked into a legacy group'):
                fixed.run_rust(group, Path(temp), {})
            self.assertEqual(invoke.call_count, 1)  # native list only, no run/tool preparation

    def test_external_native_cwd_is_rejected(self):
        doc = self.enumeration()
        doc['rust-suites']['p']['cwd'] = str(ROOT.parent / 'foreign')
        with self.assertRaisesRegex(ValueError, 'cwd escapes'):
            fixed.enumerate_rust(doc)

    def test_daily_and_default_keep_smoke_and_the_original_lib(self):
        def selected(names):
            return fixed.select(names, self.value, self.groups)

        self.assertEqual(selected([]), selected(['daily']))
        self.assertEqual(selected([])[0]['args'], ['-p', 'auto-lang', '--lib'])
        if os.name == 'nt':
            self.assertEqual(selected([])[1]['name'], 'daily-core')
        smoke = set(selected(['smoke'])[0]['required_tests'])
        daily = set(self.groups['daily-core']['required_tests'])
        self.assertTrue(smoke < daily)
        self.assertIn('stdlib_contract_975::json975_packages_coverage_av_mn_a2r', daily)
        self.assertNotIn('daily-core', {g['name'] for g in selected(['all'])})

    def test_embedded_inputs_and_conformance_are_part_of_run_identity(self):
        with mock.patch.object(subprocess, 'check_output', return_value=b'') as git:
            fixed.checkout_state()
        for invocation in git.call_args_list[1:]:
            self.assertTrue({'tests', 'stdlib', 'grammars'} <= set(invocation.args[0]))

    def test_daily_navigation_keeps_empty_sibling_out_of_the_verdict(self):
        pair = [self.groups[name] for name in ('daily', 'daily-core')]
        self.assertTrue(all(g.get('daily_navigation') for g in fixed.invocations(pair, 'slices')))
        self.assertFalse(any(g.get('daily_navigation') for g in fixed.invocations(pair)))
        self.assertFalse(fixed.invocations([pair[0]], 'missing')[0].get('daily_navigation'))

    def test_missing_quick_witness_fails_before_execution(self):
        group = fixed.invocations([self.groups['smoke']])[0]
        listing = subprocess.CompletedProcess([], 0, b'{"rust-suites": {}}', b'')
        with tempfile.TemporaryDirectory() as temp, mock.patch.object(
                fixed, 'invoke', return_value=(listing, {})) as invoke:
            with self.assertRaisesRegex(ValueError, 'quick coverage drift'):
                fixed.run_rust(group, Path(temp), {})
            self.assertEqual(invoke.call_count, 1)

    def test_daily_keeps_original_filter_but_named_modules_are_complete(self):
        daily = fixed.invocations([self.groups['daily']])[0]
        named = fixed.invocations([self.groups['autodown']])[0]
        self.assertNotIn('--ignore-default-filter', fixed.nextest_args(daily))
        self.assertIn('--ignore-default-filter', fixed.nextest_args(named))

    def test_non_ace_scope_has_no_experimental_target_or_tools(self):
        for name, tools in {'daily': [], 'integration': [], 'http': [],
                            'autodown': [], 'auto-lang': ['case-parent']}.items():
            group = self.groups[name]
            self.assertEqual(group['domain'], 'legacy')
            self.assertEqual(group['tools'], tools)
            self.assertNotIn('test-ace', ','.join(group['args']))

    @staticmethod
    def enumeration():
        return {'rust-suites': {'p': {'package-name': 'p', 'binary-name': 'p', 'status': 'listed', 'testcases': {
            'parser::decls::a': {'ignored': False, 'filter-match': {'status': 'matches'}},
            'parser::tests::manual': {'ignored': True, 'filter-match': {'status': 'matches'}},
            'vm::b': {'ignored': False, 'filter-match': {'status': 'mismatch'}},
        }}}}

    def test_native_identity_and_ignore_are_not_confused_with_passing(self):
        active, excluded = fixed.enumerate_rust(self.enumeration())
        self.assertEqual(list(active), ['p::p$parser::decls::a'])
        self.assertEqual(len(excluded), 1)
        active, excluded = fixed.enumerate_rust(self.enumeration(), ignored=True)
        self.assertEqual(list(active), ['p::p$parser::tests::manual'])
        self.assertEqual(len(excluded), 1)

    def test_results_require_real_unique_terminal_per_selected_identity(self):
        expected = {'p::p$a': {}, 'p::p$b': {}}
        def raw(*rows):
            return ('\n'.join(json.dumps(r) for r in rows)).encode()
        good = {'type': 'test', 'event': 'ok', 'name': 'p::p$a'}
        self.assertTrue(fixed.terminal_results(raw(good), expected)['errors'])
        with self.assertRaises(ValueError):
            fixed.terminal_results(raw(good, good), expected)
        with self.assertRaises(ValueError):
            fixed.terminal_results(raw(dict(good, name='extra')), expected)
        red = dict(good, name='p::p$b', event='failed')
        self.assertTrue(fixed.terminal_results(raw(good, red), expected)['errors'])
        self.assertFalse(fixed.terminal_results(raw(good, dict(red, event='ok')), expected)['errors'])
        excluded = dict(good, name='p::p$filtered', event='ignored')
        complete = raw(dict(excluded, event='started'), good, dict(red, event='ok'), excluded)
        self.assertFalse(fixed.terminal_results(complete, expected, {'p::p$filtered'})['errors'])
        with self.assertRaises(ValueError):
            fixed.terminal_results(raw(dict(excluded, event='ok')), expected, {'p::p$filtered'})

    def test_legacy_compat_groups_are_retired(self):
        # PLAN-898: tm/tier compat groups and aliases are deleted entirely.
        # PLAN-1277 Wave 3: legacy VM/Trans/corpus/aavm/a2r-actor-tests groups retired.
        retired = {
            'legacy-tv', 'legacy-tt', 'legacy-tb', 'legacy-th',
            'vm', 'a2r', 'a2r-compile', 'a2c', 'a2py', 'a2ts',
            'a2js', 'a2gd', 'corpus', 'aavm', 'a2r-actor-tests',
        }
        self.assertFalse(retired & set(self.groups))

    def test_invalid_navigation_cannot_inject_a_filter(self):
        with self.assertRaises(ValueError):
            fixed.invocations([self.groups['autodown']], 'x) or all()')

    def test_milestone_not_implicitly_enabled_even_for_ignored_replay(self):
        with mock.patch.object(os, 'environ', {}):
            expression = fixed.invocations([self.groups['autodown']])[0]['expression']
        self.assertIn('not test(=tests::aavm2_t3::', expression)

    def test_explicit_ignored_replay_cannot_disable_unrelated_defaults(self):
        with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
            fixed.main(['autodown', '--ignored', '--select-only'])

    def test_self_hosting_legacy_tests_are_retired(self):
        self.assertEqual(list((ROOT / 'crates/auto-lang/src/tests').glob('aavm*.rs')), [])


class CacheOwnership(unittest.TestCase):
    def test_process_and_partial_delete_failures_never_report_success(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            cache = root / 'experimental/fixture/target'
            cache.mkdir(parents=True)
            (cache.parent / 'Cargo.toml').write_text('[workspace]\n')
            item = cache / 'object.o'
            item.write_bytes(b'cache')
            with mock.patch.object(build_storage, 'ROOT', root):
                with mock.patch.object(build_storage, 'refuse_active_processes', side_effect=ValueError('live process')):
                    with contextlib.redirect_stdout(io.StringIO()), self.assertRaisesRegex(ValueError, 'live process'):
                        build_storage.main([str(cache), '--apply', '--idle-confirmed'])
                self.assertTrue(item.exists())
                def partial_failure(path):
                    item.unlink()
                    raise OSError('injected mid-delete failure')
                with mock.patch.object(build_storage, 'refuse_active_processes'), mock.patch.object(build_storage.shutil, 'rmtree', side_effect=partial_failure):
                    with contextlib.redirect_stdout(io.StringIO()) as output, self.assertRaises(OSError):
                        build_storage.main([str(cache), '--apply', '--idle-confirmed'])
                    self.assertNotIn('file_data_bytes_reclaimed', output.getvalue())
                self.assertTrue(cache.exists())

    def test_shared_inode_bytes_are_not_claimed_as_reclaimed(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            cache = root / 'target/test-tools/regular'
            cache.mkdir(parents=True)
            original = root / 'protected-original'
            original.write_bytes(b'protected')
            import os
            os.link(original, cache / 'one')
            os.link(original, cache / 'two')
            with mock.patch.object(build_storage, 'ROOT', root):
                summary = build_storage.inspect(cache)
                self.assertEqual(summary['unique_file_bytes'], 9)
                self.assertEqual(summary['reclaimable_file_data_bytes'], 0)
                with mock.patch.object(build_storage, 'reparse', side_effect=lambda p: p == cache.parent):
                    with self.assertRaisesRegex(ValueError, 'reparse point/ancestor'):
                        build_storage.inspect(cache)
            self.assertEqual(original.read_bytes(), b'protected')

    def test_generated_consumer_root_admits_verbatim_producer_record(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp).resolve()
            ctx_root = root / 'target' / 'generated-consumers' / 'abcd1234'
            ctx_root.mkdir(parents=True)
            record = ctx_root / 'context.json'

            def write(producer):
                record.write_text(json.dumps({
                    'schema': 'generated-build-context/v1', 'context_id': 'abcd1234',
                    'producer_root': producer}), encoding='utf-8')

            # The generator records this checkout's producer root verbatim.
            write('\\\\?\\' + str(root))
            with mock.patch.object(build_storage, 'ROOT', root):
                self.assertIn('unique_file_bytes', build_storage.inspect(ctx_root))
            # A genuinely foreign producer stays refused, verbatim or plain.
            for producer in ('\\\\?\\' + str(root / 'other-checkout'), str(root / 'other-checkout')):
                write(producer)
                with mock.patch.object(build_storage, 'ROOT', root), \
                        self.assertRaisesRegex(ValueError, 'belongs to another producer'):
                    build_storage.inspect(ctx_root)

    def test_owned_preview_apply_and_protected_states(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            cache = root / 'experimental/fixture/target'
            cache.mkdir(parents=True)
            (cache.parent / 'Cargo.toml').write_text('[workspace]\n')
            (cache / 'object.o').write_bytes(b'abcd')
            with mock.patch.object(build_storage, 'ROOT', root):
                self.assertEqual(build_storage.inspect(cache)['unique_file_bytes'], 4)
                with self.assertRaises(ValueError):
                    build_storage.inspect(root)
                (cache / 'report.json').write_text('{}')
                with self.assertRaises(ValueError):
                    build_storage.inspect(cache)
                (cache / 'report.json').unlink()
                (root / 'target/test-groups/active').mkdir(parents=True)
                with self.assertRaises(ValueError):
                    build_storage.inspect(cache)
                (root / 'target/test-groups/active').rmdir()
                with mock.patch.object(build_storage, 'refuse_active_processes'), contextlib.redirect_stdout(io.StringIO()):
                    self.assertEqual(build_storage.main([str(cache), '--apply', '--idle-confirmed']), 0)
                self.assertFalse(cache.exists())

    def test_retired_cache_requires_ancestor_manifest_ownership(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            def git(*argv, input=None):
                return subprocess.check_output(
                    ['git', '-C', str(root), '-c', 'user.name=Cache control',
                     '-c', 'user.email=cache@example.invalid', *argv],
                    input=input, text=True, stderr=subprocess.PIPE).strip()
            git('init', '-q')
            member = root / 'experimental/retired'
            member.mkdir(parents=True)
            manifest = member / 'Cargo.toml'
            manifest.write_text('[workspace]\n')
            git('add', 'experimental/retired/Cargo.toml')
            git('commit', '-qm', 'owned historical workspace')
            owner = git('rev-parse', 'HEAD')
            manifest.unlink()
            cache = member / 'target'
            cache.mkdir()
            (cache / 'rebuildable.o').write_bytes(b'owned')
            unrelated = git('commit-tree', git('mktree', input=''), '-m', 'unrelated root')
            with mock.patch.object(build_storage, 'ROOT', root):
                with self.assertRaises(ValueError):
                    build_storage.inspect(cache)
                self.assertEqual(build_storage.inspect(cache, owner)['unique_file_bytes'], 5)
                with self.assertRaises(subprocess.CalledProcessError):
                    build_storage.inspect(cache, unrelated)
            self.assertEqual((cache / 'rebuildable.o').read_bytes(), b'owned')


class IncrementalGovernance(unittest.TestCase):
    """PLAN-1001 V-01..V-05: inventory / preview / apply-manifest controls."""

    def setUp(self):
        self._temp = tempfile.TemporaryDirectory()
        self.base = Path(self._temp.name)
        self.root = self.base / 'ours'
        (self.root / 'target').mkdir(parents=True)
        # Fail-closed retention registry for the mocked ROOT.
        registry = self.root / '.retention'
        registry.mkdir()
        (registry / 'policy.json').write_text(json.dumps({'policy': 'test', 'scopes': [], 'holds': []}), encoding='utf-8')

    def tearDown(self):
        self._temp.cleanup()

    # -- fixtures ----------------------------------------------------

    @staticmethod
    def make_unit(path, files=3, content=b'x' * 4096):
        path.mkdir(parents=True)
        for index in range(files):
            (path / ('sess%d-1a2b3c4d5e6f' % index)).write_bytes(content)
        (path.parent / '.cargo-lock').write_bytes(b'')
        return path

    def write_policy(self, owners, watermarks=None):
        path = self.base / 'policy.json'
        path.write_text(json.dumps({
            'schema': 'incremental-cache-policy/v1',
            'owners': [{'owner': owner, 'root': str(root), 'rationale': 'test',
                        'foreign': foreign} for owner, root, foreign in owners],
            'watermarks': watermarks or {},
        }, indent=1), encoding='utf-8')
        return path

    def preview(self, policy, output=None):
        output = output or (self.base / 'preview.json')
        code = build_storage.main(['--incremental', '--preview', '--policy', str(policy),
                                   '--output', str(output)])
        self.assertEqual(code, 0)
        return json.loads(output.read_text(encoding='utf-8')), output

    def apply(self, manifest, policy, output=None):
        output = output or (self.base / 'apply.json')
        code = build_storage.main(['--incremental', '--apply-manifest', str(manifest),
                                   '--policy', str(policy), '--idle-confirmed',
                                   '--output', str(output)])
        return code, json.loads(output.read_text(encoding='utf-8'))

    @staticmethod
    def tree_state(path):
        state = {}
        for folder, _dirs, names in os.walk(path):
            for name in names:
                child = Path(folder) / name
                state[str(child)] = child.stat().st_size
        return state

    # -- V-01 preview is read-only; admission and manifest honesty ----

    def test_incremental_preview_is_read_only_with_positive_control(self):
        unit = self.make_unit(self.root / 'target' / 'debug' / 'incremental')
        before = self.tree_state(self.root / 'target')
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root), \
                mock.patch.object(build_storage, 'refuse_active_processes'):
            manifest, _ = self.preview(policy)
        self.assertEqual(len(manifest['units']), 1)
        self.assertEqual(manifest['units'][0]['status'], 'eligible-idle')
        self.assertEqual(manifest['units'][0]['files'], 3)
        self.assertTrue(manifest['zero_deletion'])
        self.assertEqual(self.tree_state(self.root / 'target'), before)
        self.assertTrue(unit.is_dir())

    def test_incremental_refuses_unregistered_foreign_root(self):
        foreign = self.base / 'foreign'
        foreign.mkdir()
        (foreign / 'Cargo.toml').write_text('[workspace]\n', encoding='utf-8')
        self.make_unit(foreign / 'target' / 'debug' / 'incremental')
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            with self.assertRaises(ValueError) as ctx:
                build_storage.main(['--incremental', '--inventory', str(foreign / 'target'),
                                    '--output', str(self.base / 'inv.json')])
        self.assertIn('not a registered incremental-cache owner root', str(ctx.exception))

    def test_incremental_foreign_root_needs_dual_proof(self):
        foreign = self.base / 'foreign'
        foreign.mkdir()
        (foreign / 'Cargo.toml').write_text('[workspace]\n', encoding='utf-8')
        self.make_unit(foreign / 'target' / 'debug' / 'incremental')
        with_repo = self.write_policy([('man', foreign / 'target', True)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, _ = self.preview(with_repo)
        self.assertEqual([u['status'] for u in manifest['units']], ['eligible-idle'])
        self.assertEqual(manifest['units'][0]['owner'], 'man')
        # Registration without a workspace manifest is refused.
        (foreign / 'Cargo.toml').unlink()
        policy = self.write_policy([('man', foreign / 'target', True)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, _ = self.preview(policy)
        self.assertEqual(manifest['units'], [])
        self.assertIn('not a registered incremental-cache owner root',
                      manifest['refused'][0]['reason'])

    def test_incremental_apply_rejects_hand_written_manifest_paths(self):
        self.make_unit(self.root / 'target' / 'debug' / 'incremental')
        victim = self.make_unit(self.base / 'victim' / 'target' / 'debug' / 'incremental')
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, path = self.preview(policy)
        manifest['units'].append({'path': str(victim), 'status': 'eligible-idle',
                                  'tree_digest': '0' * 64, 'files': 3})
        tampered = self.base / 'tampered.json'
        tampered.write_text(json.dumps(manifest), encoding='utf-8')
        before = self.tree_state(self.root / 'target')
        with mock.patch.object(build_storage, 'ROOT', self.root), \
                mock.patch.object(build_storage, 'refuse_active_processes'):
            with self.assertRaises(ValueError) as ctx:
                self.apply(tampered, policy)
        self.assertIn('no longer an eligible unit', str(ctx.exception))
        self.assertEqual(self.tree_state(self.root / 'target'), before)
        self.assertTrue(victim.is_dir())

    def test_incremental_policy_digest_binding(self):
        self.make_unit(self.root / 'target' / 'debug' / 'incremental')
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, path = self.preview(policy)
        policy2 = self.write_policy([('ours-renamed', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root), \
                mock.patch.object(build_storage, 'refuse_active_processes'):
            with self.assertRaises(ValueError) as ctx:
                self.apply(path, policy2)
        self.assertIn('policy does not match the snapshot policy', str(ctx.exception))

    # -- V-02 protections refuse; protected trees unchanged ----------

    def test_incremental_live_lease_refused_dead_lease_stale(self):
        ctx_root = self.root / 'target' / 'generated-consumers' / 'abcd1234'
        ctx_root.mkdir(parents=True)
        (ctx_root / 'context.json').write_text(json.dumps({
            'schema': 'generated-build-context/v1', 'context_id': 'abcd1234',
            'producer_root': str(self.root.resolve())}), encoding='utf-8')
        unit = self.make_unit(ctx_root / 'debug' / 'incremental')
        lease = ctx_root / '.lease'
        lease.mkdir()
        (lease / 'run.json').write_text(json.dumps({'pid': 424242, 'purpose': 'test'}), encoding='utf-8')
        policy = self.write_policy([('gen', ctx_root, False)])
        with mock.patch.object(build_storage, 'ROOT', self.root), \
                mock.patch.object(build_storage, 'process_alive', return_value=True):
            manifest, _ = self.preview(policy)
        self.assertEqual(manifest['units'], [])
        self.assertIn('live build/run lease', manifest['refused'][0]['reason'])
        with mock.patch.object(build_storage, 'ROOT', self.root), \
                mock.patch.object(build_storage, 'process_alive', return_value=False):
            manifest, _ = self.preview(policy)
        self.assertEqual(manifest['units'][0]['status'], 'eligible-idle')
        self.assertEqual(manifest['units'][0]['stale_leases_ignored'], [str(lease / 'run.json')])
        self.assertTrue(unit.is_dir())

    def test_incremental_evidence_and_reparse_refused(self):
        unit = self.make_unit(self.root / 'target' / 'debug' / 'incremental')
        (unit / 'results.json').write_text('{}', encoding='utf-8')
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, _ = self.preview(policy)
        self.assertEqual(manifest['units'][0]['status'], 'protected')
        self.assertIn('evidence mixed into incremental unit', manifest['units'][0]['refusal_reason'])
        (unit / 'results.json').unlink()
        with mock.patch.object(build_storage, 'ROOT', self.root), \
                mock.patch.object(build_storage, 'reparse', side_effect=lambda p: p.name == 'sess0-1a2b3c4d5e6f'):
            manifest, _ = self.preview(policy)
        self.assertIn('reparse point inside incremental unit', manifest['units'][0]['refusal_reason'])
        self.assertTrue(unit.is_dir())

    def test_incremental_retention_hold_blocks_apply(self):
        unit = self.make_unit(self.root / 'target' / 'debug' / 'incremental')
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, path = self.preview(policy)
        registry = self.root / '.retention' / 'policy.json'
        registry.write_text(json.dumps({'policy': 'test', 'scopes': [], 'holds': [
            {'path': str(unit), 'owner': 'user', 'reason': 'audit'}]}), encoding='utf-8')
        before = self.tree_state(unit)
        with mock.patch.object(build_storage, 'ROOT', self.root), \
                mock.patch.object(build_storage, 'refuse_active_processes'):
            with self.assertRaises(ValueError) as ctx:
                self.apply(path, policy)
        self.assertIn('retention hold covers this unit', str(ctx.exception))
        self.assertEqual(self.tree_state(unit), before)
        registry.unlink()
        with mock.patch.object(build_storage, 'ROOT', self.root):
            with self.assertRaises(ValueError) as ctx:
                build_storage.retention_hold_paths()
        self.assertIn('retention registry missing', str(ctx.exception))

    def test_incremental_missing_registry_fails_closed(self):
        (self.root / '.retention' / 'policy.json').unlink()
        self.make_unit(self.root / 'target' / 'debug' / 'incremental')
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, path = self.preview(policy)
        with mock.patch.object(build_storage, 'ROOT', self.root), \
                mock.patch.object(build_storage, 'refuse_active_processes'):
            with self.assertRaises(ValueError) as ctx:
                self.apply(path, policy)
        self.assertIn('retention registry missing', str(ctx.exception))

    def test_incremental_apply_refuses_without_idle_confirmation(self):
        self.make_unit(self.root / 'target' / 'debug' / 'incremental')
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, path = self.preview(policy)
        with mock.patch.object(build_storage, 'ROOT', self.root):
            with self.assertRaises(SystemExit):
                build_storage.main(['--incremental', '--apply-manifest', str(path),
                                    '--policy', str(policy), '--output', str(self.base / 'a.json')])

    # -- V-03 real mutex, identity change, failure receipts ----------

    def test_incremental_apply_blocks_when_cargo_lock_held(self):
        unit = self.make_unit(self.root / 'target' / 'debug' / 'incremental')
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, path = self.preview(policy)
        lock = self.root / 'target' / 'debug' / '.cargo-lock'
        if os.name == 'nt':
            import msvcrt
            held = os.open(str(lock), os.O_RDWR)
            os.lseek(held, 0, os.SEEK_SET)
            msvcrt.locking(held, msvcrt.LK_NBLCK, 1)
        else:
            import fcntl
            held = os.open(str(lock), os.O_RDWR)
            fcntl.flock(held, fcntl.LOCK_EX | fcntl.LOCK_NB)
        try:
            with mock.patch.object(build_storage, 'ROOT', self.root), \
                    mock.patch.object(build_storage, 'refuse_active_processes'):
                with self.assertRaises(ValueError) as ctx:
                    self.apply(path, policy)
            self.assertIn('cargo lock held by another producer', str(ctx.exception))
        finally:
            if os.name == 'nt':
                import msvcrt
                os.lseek(held, 0, os.SEEK_SET)
                msvcrt.locking(held, msvcrt.LK_UNLCK, 1)
            else:
                import fcntl
                fcntl.flock(held, fcntl.LOCK_UN)
            os.close(held)
        self.assertTrue(unit.is_dir())

    def test_incremental_apply_identity_change_refused(self):
        unit = self.make_unit(self.root / 'target' / 'debug' / 'incremental')
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, path = self.preview(policy)
        (unit / 'late-arrival').write_bytes(b'new')
        with mock.patch.object(build_storage, 'ROOT', self.root), \
                mock.patch.object(build_storage, 'refuse_active_processes'):
            with self.assertRaises(ValueError) as ctx:
                self.apply(path, policy)
        self.assertIn('identity changed since the preview', str(ctx.exception))
        self.assertTrue(unit.is_dir())

    def test_incremental_apply_partial_failure_receipts(self):
        first = self.make_unit(self.root / 'target' / 'debug' / 'incremental')
        second = self.make_unit(self.root / 'target' / 'release' / 'incremental', files=2)
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, path = self.preview(policy)
        self.assertEqual(len(manifest['units']), 2)
        real_rmtree = shutil.rmtree

        def flaky_rmtree(target, *args, **kwargs):
            if str(second) in str(target):
                raise OSError('simulated mid-delete failure')
            return real_rmtree(target, *args, **kwargs)

        with mock.patch.object(build_storage, 'ROOT', self.root), \
                mock.patch.object(build_storage, 'refuse_active_processes'), \
                mock.patch.object(build_storage.shutil, 'rmtree', side_effect=flaky_rmtree):
            code, receipt = self.apply(path, policy)
        self.assertEqual(code, 3)
        self.assertEqual([d['path'] for d in receipt['deleted']], [str(first)])
        self.assertEqual([f['path'] for f in receipt['failed']], [str(second)])
        self.assertFalse(first.exists())
        self.assertTrue(second.is_dir())

    def test_incremental_apply_happy_path_deletes_only_units(self):
        unit = self.make_unit(self.root / 'target' / 'debug' / 'incremental')
        deps = self.root / 'target' / 'debug' / 'deps'
        deps.mkdir()
        (deps / 'libkeep.rlib').write_bytes(b'keep me')
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, path = self.preview(policy)
        with mock.patch.object(build_storage, 'ROOT', self.root), \
                mock.patch.object(build_storage, 'refuse_active_processes'):
            code, receipt = self.apply(path, policy)
        self.assertEqual(code, 0)
        self.assertFalse(unit.exists())
        self.assertTrue(deps.is_dir())
        self.assertEqual((deps / 'libkeep.rlib').read_bytes(), b'keep me')
        self.assertTrue((self.root / 'target' / 'debug' / '.cargo-lock').is_file())
        # Lock released: a second exclusive lock can be taken again.
        fd = os.open(str(self.root / 'target' / 'debug' / '.cargo-lock'), os.O_RDWR)
        build_storage._lock_byte(fd)
        build_storage._unlock_byte(fd)
        os.close(fd)

    # -- V-04 nesting, hard links, unknowns, shapes -------------------

    def test_incremental_nested_roots_and_hardlink_dedup(self):
        main_unit = self.make_unit(self.root / 'target' / 'debug' / 'incremental')
        ctx_root = self.root / 'target' / 'generated-consumers' / 'abcd1234'
        ctx_root.mkdir(parents=True)
        (ctx_root / 'context.json').write_text(json.dumps({
            'schema': 'generated-build-context/v1', 'context_id': 'abcd1234',
            'producer_root': str(self.root.resolve())}), encoding='utf-8')
        gen_unit = self.make_unit(ctx_root / 'debug' / 'incremental', files=2)
        os.link(main_unit / 'sess0-1a2b3c4d5e6f', gen_unit / 'shared-with-main')
        (self.root / 'target' / 'test-tools' / 'regular').mkdir(parents=True)
        (self.root / 'target' / 'test-tools' / 'regular' / 'marker').write_bytes(b't')
        policy = self.write_policy([('ours', self.root / 'target', False), ('gen', ctx_root, False)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, _ = self.preview(policy)
        by_root = {u['root']: u for u in manifest['units']}
        self.assertEqual({str(self.root / 'target'), str(ctx_root)}, set(by_root))
        # The nested generated-consumers root is not double-counted under
        # the main root, and test-tools is pruned from the walk.
        self.assertEqual(sum(1 for u in manifest['units'] if u['root'] == str(self.root / 'target')), 1)
        self.assertEqual(manifest['shared_file_ids_across_units'], 1)
        gen_row = by_root[str(ctx_root)]
        # The shared file is not reclaimable by deleting the generated unit.
        self.assertLess(gen_row['reclaimable_allocated_upper_bound'], gen_row['allocated_bytes'])

    def test_incremental_unknown_allocation_demotes_unit(self):
        self.make_unit(self.root / 'target' / 'debug' / 'incremental')
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root), \
                mock.patch.object(build_storage, 'allocated_bytes', return_value=None):
            manifest, _ = self.preview(policy)
        self.assertEqual(manifest['units'][0]['status'], 'unknown')
        self.assertGreater(manifest['units'][0]['unknown_alloc_files'], 0)
        self.assertNotEqual(manifest['units'][0]['logical_bytes'], manifest['units'][0]['allocated_bytes'])

    def test_incremental_foreign_generated_context_admission(self):
        # A registered foreign workspace's generated-consumer context is
        # admitted through its context.json producer proof (dual proof),
        # from a checkout other than the producer's own.
        foreign_repo = self.base / 'langmain'
        foreign_repo.mkdir()
        (foreign_repo / 'Cargo.toml').write_text('[workspace]\n', encoding='utf-8')
        ctx_root = foreign_repo / 'target' / 'generated-consumers' / 'abcd1234'
        ctx_root.mkdir(parents=True)
        (ctx_root / 'context.json').write_text(json.dumps({
            'schema': 'generated-build-context/v1', 'context_id': 'abcd1234',
            'producer_root': str(foreign_repo.resolve())}), encoding='utf-8')
        self.make_unit(foreign_repo / 'target' / 'debug' / 'incremental')
        self.make_unit(ctx_root / 'debug' / 'incremental')
        policy = self.write_policy([('lang-main', foreign_repo / 'target', True),
                                    ('gen-ctx', ctx_root, True)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, _ = self.preview(policy)
        by_root = {u['root']: u for u in manifest['units']}
        self.assertIn(str(foreign_repo / 'target'), by_root)
        self.assertIn(str(ctx_root), by_root)
        self.assertEqual(by_root[str(ctx_root)]['kind'], 'foreign-generated:lang-main')
        # Generator-written context.json records producer roots verbatim
        # (\\?\-prefixed); normalization must strip the prefix.
        (ctx_root / 'context.json').write_text(json.dumps({
            'schema': 'generated-build-context/v1', 'context_id': 'abcd1234',
            'producer_root': '\\\\?\\' + str(foreign_repo.resolve())}), encoding='utf-8')
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, _ = self.preview(policy)
        by_root = {u['root']: u for u in manifest['units']}
        self.assertIn(str(ctx_root), by_root)
        # A context.json lying about its producer is refused.
        (ctx_root / 'context.json').write_text(json.dumps({
            'schema': 'generated-build-context/v1', 'context_id': 'abcd1234',
            'producer_root': str(self.base / 'someone-else')}), encoding='utf-8')
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, _ = self.preview(policy)
        self.assertNotIn(str(ctx_root), {u['root'] for u in manifest['units']})
        self.assertIn('does not prove its producer',
                      next(r['reason'] for r in manifest['refused'] if r['root'] == str(ctx_root)))

    def test_incremental_triple_profile_unit_shape(self):
        self.make_unit(self.root / 'target' / 'x86_64-pc-windows-msvc' / 'runtime-release' / 'incremental')
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, _ = self.preview(policy)
        unit = manifest['units'][0]
        self.assertEqual(unit['profile'], 'runtime-release')
        self.assertEqual(unit['triple'], 'x86_64-pc-windows-msvc')

    # -- V-05 idempotence, watermarks, legacy CLI ---------------------

    def test_incremental_consumed_manifest_cannot_reapply(self):
        self.make_unit(self.root / 'target' / 'debug' / 'incremental')
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, path = self.preview(policy)
        with mock.patch.object(build_storage, 'ROOT', self.root), \
                mock.patch.object(build_storage, 'refuse_active_processes'):
            code, _ = self.apply(path, policy)
        self.assertEqual(code, 0)
        with mock.patch.object(build_storage, 'ROOT', self.root), \
                mock.patch.object(build_storage, 'refuse_active_processes'):
            with self.assertRaises(ValueError) as ctx:
                self.apply(path, policy)
        self.assertIn('no longer an eligible unit', str(ctx.exception))

    def test_incremental_watermark_shortfall_reported(self):
        # Shortfall is only real when protected bytes alone already exceed
        # the ceiling: eligible reclamation alone cannot cross protection.
        eligible_row = self.make_unit(self.root / 'target' / 'debug' / 'incremental', files=2, content=b'y' * 8192)
        protected_unit = self.make_unit(self.root / 'target' / 'release' / 'incremental', files=2, content=b'y' * 8192)
        (protected_unit / 'results.json').write_text('{}', encoding='utf-8')
        policy = self.write_policy([('ours', self.root / 'target', False)],
                                   {'ours': {'high_bytes': 1, 'low_bytes': None,
                                             'rationale': 'test ceiling'}})
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, _ = self.preview(policy)
        mark = manifest['watermarks']['ours']
        self.assertTrue(mark['above_high_watermark'])
        self.assertGreater(mark['shortfall_bytes'], 0)
        self.assertEqual(mark['shortfall_bytes'],
                         mark['non_eligible_allocated_bytes'] - mark['high_bytes'])
        self.assertEqual(mark['eligible_idle_allocated_bytes'],
                         sum(u['allocated_bytes'] for u in manifest['units']
                             if u['status'] == 'eligible-idle'))
        self.assertTrue(protected_unit.is_dir())

    def test_incremental_zero_candidates_are_legal(self):
        (self.root / 'target' / 'debug').mkdir(parents=True)
        policy = self.write_policy([('ours', self.root / 'target', False)])
        with mock.patch.object(build_storage, 'ROOT', self.root):
            manifest, path = self.preview(policy)
        self.assertEqual(manifest['units'], [])
        with mock.patch.object(build_storage, 'ROOT', self.root), \
                mock.patch.object(build_storage, 'refuse_active_processes'):
            code, receipt = self.apply(path, policy)
        self.assertEqual(code, 0)
        self.assertTrue(receipt['zero_delete'])

    def test_legacy_cli_unchanged(self):
        cache = self.root / 'target'
        (cache / 'debug' / 'incremental').mkdir(parents=True)
        (cache / 'debug' / 'incremental' / 's').write_bytes(b'z')
        with mock.patch.object(build_storage, 'ROOT', self.root):
            with contextlib.redirect_stdout(io.StringIO()) as captured:
                self.assertEqual(build_storage.main([str(cache)]), 0)
        payload = json.loads(captured.getvalue())
        self.assertEqual(payload['mode'], 'preview')
        self.assertEqual(payload['caches'][0]['files'], 1)


class ActiveDocumentCaseEntries(unittest.TestCase):
    """PLAN-1066 T-09/NC-09: active suite entries are document author files.

    A legacy `test-case` fence may stay on disk as frozen history, but an
    INCLUDED fence file is an unmigrated active entry; a file that is neither
    form is a poisoned include. The scan locates group / suite / case. Each
    control mutates a throwaway tree, never the repository.
    """

    def setUp(self):
        sys.path.insert(0, str(ROOT / 'scripts/test-governance'))
        import document_case_active_scan
        self.scan = document_case_active_scan

    def mirror(self, label, case_text, include):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        (root / 'scripts').mkdir(parents=True)
        (root / 'cases/mirror').mkdir(parents=True)
        (root / 'cases/mirror/a.at').write_text('fn main() {}\n', encoding='utf-8')
        (root / 'cases/mirror/case.case.ad').write_text(case_text, encoding='utf-8', newline='\n')
        (root / 'cases/mirror/suite.ad').write_text(
            '```test-suite\nsuite { schema: "autolang.suite/2", id: "mirror", include: [\n'
            '  "%s",\n] }\n```\n' % include, encoding='utf-8', newline='\n')
        (root / 'scripts/test-groups.toml').write_text(
            '[[group]]\nname = "case-%s"\nrunner = "case"\ndomain = "ace"\n'
            'suite = "cases/mirror/suite.ad"\nall = false\n' % label,
            encoding='utf-8', newline='\n')
        return root

    def test_every_included_case_file_is_a_document(self):
        result = self.scan.scan(ROOT)
        self.assertEqual(result['formats']['fence'], 0, self.scan.report(result))
        self.assertEqual(result['formats']['unknown'], 0, self.scan.report(result))
        self.assertEqual(result['offenders'], [], self.scan.report(result))
        self.assertEqual(result['missing'], [], self.scan.report(result))
        # The scan really walked the fixed groups (not an empty/unread config).
        self.assertGreaterEqual(result['groups'], 76)
        self.assertGreaterEqual(result['files'], 183)

    def test_scan_accepts_document_entries_and_rejects_legacy_or_poisoned(self):
        document = ('## Case: control-doc\nid: "control.doc"\n### Auto\npath: "main.at"\n'
                    '```auto\nfn main() {}\n```\n')
        fence = ('```test-case\ncase { schema: "autolang.case/2", id: "control.old", '
                 'source: { file: "a.at", syntax: "auto", path: "main.at" } }\n```\n')
        clean = self.scan.scan(self.mirror('clean', document, 'case.case.ad'))
        self.assertEqual(clean['offenders'], [])
        self.assertEqual(clean['formats'], {'document': 1, 'fence': 0, 'unknown': 0})
        stale = self.scan.scan(self.mirror('stale', fence, 'case.case.ad'))
        self.assertEqual(len(stale['offenders']), 1, self.scan.report(stale))
        self.assertEqual(stale['offenders'][0]['format'], 'fence')
        self.assertEqual(stale['offenders'][0]['group'], 'case-stale')
        self.assertEqual(stale['offenders'][0]['suite'], 'cases/mirror/suite.ad')
        self.assertEqual(stale['offenders'][0]['case'], 'cases/mirror/case.case.ad')
        poisoned = self.scan.scan(self.mirror('poisoned', '# empty\n', 'case.case.ad'))
        self.assertEqual([row['format'] for row in poisoned['offenders']], ['unknown'])
        missing = self.scan.scan(self.mirror('missing', document, 'absent.case.ad'))
        self.assertEqual(missing['offenders'], [])
        self.assertEqual([row['reason'] for row in missing['missing']], ['include missing'])


class PreparedRunGate(unittest.TestCase):
    """PLAN-1098 T-02: ordinary ACE entries consume only a verified preparation."""

    PAYLOAD = b'prepared-archive-placeholder'

    def _manifest(self, temp, **overrides):
        from prepare_tools import toolchain_marker
        archive = Path(temp) / 'archive-0.tar.zst'
        archive.write_bytes(self.PAYLOAD)
        manifest = {
            'schema': fixed.PREPARED_SCHEMA,
            'driver': 'scripts/fixed-tests.py',
            'config_sha256': fixed.configuration()[0]['_sha256'],
            'source_state': fixed.checkout_state(),
            'toolchain': toolchain_marker(),
            'invocations': [{
                'index': 0, 'groups': ['ace-lowering'], 'runner': 'nextest',
                'workspace': '.', 'domain': 'ace',
                'expression': 'all()', 'expressions': ['all()'],
                'tools': [], 'tool_env': {}, 'receipts': [],
                'config_file': '.config/nextest-full.toml',
                'nextest_config': fixed.nextest_config_identity(
                    fixed.invocations([fixed.configuration()[1]['ace-lowering']])[0]),
                'archive': {'path': str(archive),
                            'sha256': hashlib.sha256(self.PAYLOAD).hexdigest(),
                            'bytes': len(self.PAYLOAD)},
            }],
        }
        manifest.update(overrides)
        return manifest

    def test_prepared_segments_load_the_ordinary_nextest_configuration(self):
        # PLAN-1108 G-01: a nextest archive carries binaries and metadata but
        # not the config file, so a prepared run without --config-file silently
        # lost every resource rule of the ordinary run (the AAC bounds first).
        _, groups = fixed.configuration()
        document = {'rust-suites': {'p': {'package-name': 'p', 'binary-name': 'p', 'status': 'listed', 'testcases': {
            'a': {'ignored': False, 'filter-match': {'status': 'matches'}}}}}}
        terminal = {'type': 'test', 'event': 'ok', 'name': 'p::p$a'}

        def segments(group):
            listing = subprocess.CompletedProcess([], 0, json.dumps(document).encode(), b'')
            execution = subprocess.CompletedProcess([], 0, (json.dumps(terminal) + '\n').encode(), b'')
            with tempfile.TemporaryDirectory() as temp, mock.patch.object(
                    fixed, 'invoke', side_effect=[(listing, {}), (execution, {})]) as invoke:
                result = fixed.run_rust(group, Path(temp), {}, archive={'path': 'prepared-0.tar.zst'})
            self.assertEqual(result['outcome'], 'PASS', result['errors'])
            return [call.args[0] for call in invoke.call_args_list]
        bounded = fixed.invocations([groups['ace-aac']])[0]
        ordinary = fixed.nextest_args(bounded)
        self.assertEqual(bounded['config_file'], ordinary[ordinary.index('--config-file') + 1])
        argvs = segments(bounded)
        self.assertEqual(len(argvs), 2)
        for argv in argvs:
            self.assertIn('--archive-file', argv)
            self.assertEqual(argv[argv.index('--config-file') + 1], bounded['config_file'])
            self.assertLess(argv.index('--config-file'), argv.index('-E'))
        plain = fixed.invocations([groups['auto-playground']])[0]
        self.assertIsNone(plain['config_file'])
        self.assertNotIn('--config-file', fixed.nextest_args(plain))
        for argv in segments(plain):
            self.assertIn('--archive-file', argv)
            self.assertNotIn('--config-file', argv)

    def test_prepared_manifest_binds_the_nextest_configuration(self):
        path = (fixed.ROOT / '.config/nextest-full.toml').resolve()
        with tempfile.TemporaryDirectory() as temp:
            manifest = self._manifest(temp)
            entry = manifest['invocations'][0]
            self.assertEqual(entry['nextest_config'],
                             {'path': str(path), 'sha256': hashlib.sha256(path.read_bytes()).hexdigest()})
            fixed.verify_prepared(manifest)
            # A group that uses nextest defaults declares no configuration: legitimate.
            plain = self._manifest(temp)
            plain['invocations'][0].update({'config_file': None, 'nextest_config': None})
            fixed.verify_prepared(plain)
            # An entry written before the binding existed names none: refused.
            stale = self._manifest(temp)
            del stale['invocations'][0]['config_file']
            with self.assertRaisesRegex(ValueError, 'PREPARATION_REQUIRED: prepared entry predates'):
                fixed.verify_prepared(stale)
            for overrides, reason in (
                    ({'nextest_config': None}, 'missing nextest configuration identity'),
                    ({'nextest_config': dict(entry['nextest_config'], path=str(path) + '.other')},
                     'missing nextest configuration identity'),
                    ({'nextest_config': dict(entry['nextest_config'], sha256='0' * 64)},
                     'nextest configuration changed since preparation')):
                with self.subTest(overrides=overrides):
                    bad = self._manifest(temp)
                    bad['invocations'][0].update(overrides)
                    with self.assertRaisesRegex(ValueError, 'PREPARATION_REQUIRED: ' + reason):
                        fixed.verify_prepared(bad)

    def test_prepared_input_inventory_runs_out_of_the_archive_not_the_extraction_dir(self):
        # PLAN-1108: a prepared listing names the lib test binary inside
        # nextest's short-lived archive extraction. Running that path failed
        # every wrapper group (auto-lang, corpus, ...) before any test ran.
        import input_inventory
        import prepare_tools
        import process_capture
        extracted = ('C:/runner/AppData/Local/Temp/nextest-archive-tVCaAr/target/debug/deps/'
                     'auto_lang-448df51db6d204e4.exe')
        language = {'rust-suites': {'auto-lang': {'binary-path': extracted}}}
        legacy = {'schema': 'test-legacy-inventory/1', 'scope': 'discovery', 'executed': 0}
        cache = {'schema': 'test-vm-cache-inventory/1', 'scope': 'discovery', 'executed': 0}
        seen = {}

        def capture(command, **kwargs):
            name = 'legacy' if 'legacy-inventory' in command else 'vm'
            seen[name] = (command, kwargs['cwd'])
            stdout = json.dumps(legacy).encode()
            if name == 'vm':
                # The inventory test writes its own file and prints nothing.
                Path(kwargs['env']['AUTO_TEST_INVENTORY_OUT']).write_bytes(json.dumps(cache).encode())
                stdout = b''
            return mock.Mock(stdout=stdout, stderr=b'', returncode=0, measurement=None)
        runner = (['cargo', 'nextest', 'run', '--archive-file', 'prepared-0.tar.zst',
                   '--run-ignored', 'only', '-E', 'test(=tests::vm_file_tests::inventory_vm_cache_read_only)'],
                  ROOT)
        with tempfile.TemporaryDirectory() as temp, \
                mock.patch.object(prepare_tools, 'prepare', side_effect=AssertionError('inventory must not build')), \
                mock.patch.object(process_capture, 'capture', side_effect=capture):
            parent = Path(temp) / 'prepared-auto-case.exe'
            with self.assertRaisesRegex(ValueError, 'PREPARATION_REQUIRED.*case-parent'):
                input_inventory.discover_inputs(Path(temp), language, runner, case_parent=parent)
            self.assertFalse(seen, 'missing prepared input must launch no discovery process')
            parent.write_bytes(b'fixture executable')
            for case, directory in ((runner, 'prepared'), (None, 'ordinary')):
                output = Path(temp) / directory
                output.mkdir()
                records = input_inventory.discover_inputs(output, language, case, case_parent=parent)
                self.assertEqual([r['name'] for r in records], ['legacy-inputs', 'vm-cache-inputs'])
                self.assertEqual({r['path'] for r in records}, {p.name for p in output.glob('*.json')})
                command, cwd = seen['vm']
                self.assertEqual(command[0:1] == [extracted], case is None)
                self.assertEqual(cwd, ROOT)
                if case is not None:
                    self.assertEqual(command, runner[0])
                self.assertEqual(seen['legacy'][1], ROOT)
                self.assertEqual(seen['legacy'][0][0], str(parent))

    def test_wrapper_inventory_rejects_unbound_case_parent_before_discovery(self):
        import input_inventory
        selected = {'wrapper': {'binary': 'auto-lang', 'test': 'tests::vm_file_tests::example'}}
        with tempfile.TemporaryDirectory() as temp, \
                mock.patch.object(fixed, 'ROOT', Path(temp)), \
                mock.patch.object(input_inventory, 'discover_inputs') as discover:
            root = Path(temp)
            name = 'auto-case.exe' if os.name == 'nt' else 'auto-case'
            parent = root / 'target/test-groups/prepared/key/tools/case-parent' / name
            parent.parent.mkdir(parents=True)
            parent.write_bytes(b'tampered')
            output = root / 'out'
            with self.assertRaisesRegex(ValueError, 'PREPARATION_REQUIRED.*one case-parent receipt'):
                fixed.source_bindings({}, selected, output)
            stale = {'tool': 'case-parent', 'path': str(parent), 'sha256': hashlib.sha256(b'original').hexdigest()}
            with self.assertRaisesRegex(ValueError, 'PREPARATION_REQUIRED.*missing or changed'):
                fixed.source_bindings({}, selected, output, tool_receipts=[stale])
            discover.assert_not_called()
            self.assertFalse(output.exists())

    def test_vm_cache_oracle_is_scoped_to_its_mapped_check(self):
        from input_inventory import _document_oracle

        text = '\n'.join([
            '## Case: first',
            '### VM result', 'check-id: "vm-result"', 'final-newline: false',
            '```text', 'first', '```',
            '### VM diagnostic', 'check-id: "vm-error"',
            '## Case: second',
            '### VM result', 'check-id: "vm-result"', 'final-newline: false',
            '```text', 'second', '```',
            '### VM diagnostic', 'check-id: "vm-error"',
        ])
        mapped = {'heading_line': 10, 'end_line': 19,
                  'check_lines': {'vm-result': 11}}
        self.assertEqual(_document_oracle(text, mapped),
                         {'stdout': None, 'result': 'second', 'error_presence': False})
        with self.assertRaisesRegex(ValueError, 'check span differs: vm-result'):
            _document_oracle(text, dict(mapped, check_lines={'vm-result': 2}))
        with self.assertRaisesRegex(ValueError, 'check declaration differs: vm-result'):
            _document_oracle(text, dict(mapped, check_lines={'vm-result': 17}))

        no_result = '\n'.join([
            '## Case: fence-free',
            '### VM result', 'check-id: "vm-result"',
            '### VM result', 'check-id: "vm-stdout"',
            '````text', '```', '#### part of the output', '````',
        ])
        self.assertEqual(_document_oracle(no_result, {
            'heading_line': 1, 'end_line': 10,
            'check_lines': {'vm-result': 2, 'vm-stdout': 4},
        }), {'stdout': '```\n#### part of the output\n', 'result': None, 'error_presence': False})
        stream_only = '\n'.join([
            '## Case: stream-only',
            '### VM result', 'check-id: "vm-result"',
            '#### stdout', '```text', 'stream', '```',
        ])
        self.assertEqual(_document_oracle(stream_only, {
            'heading_line': 1, 'end_line': 8, 'check_lines': {'vm-result': 2},
        }), {'stdout': None, 'result': None, 'error_presence': False})

    def test_verified_manifest_passes(self):
        with tempfile.TemporaryDirectory() as temp:
            fixed.verify_prepared(self._manifest(temp))

    def test_debug_manifest_checks_prepared_only_runtime_and_worker_binding(self):
        from prepare_tools import configured_tools, tool_identity
        with tempfile.TemporaryDirectory() as temp:
            manifest = self._manifest(temp, debug_tools=True)
            entry = manifest['invocations'][0]
            worker = Path(temp) / 'a2x-worker.exe'
            worker.write_bytes(b'debug-worker')
            config = configured_tools(fixed.ROOT, True)['a2x']
            entry['tools'] = ['a2x']
            entry['tool_identity'] = {'a2x': tool_identity(
                config, (fixed.ROOT / config['target']).resolve(), manifest['source_state'])}
            entry['receipts'] = [{'tool': 'a2x', 'path': str(worker),
                                  'sha256': hashlib.sha256(worker.read_bytes()).hexdigest()}]
            entry['tool_env'] = {'ACE_FIXED_TEST_RUNTIME_MODE': 'run-debug',
                                 'AC_A2X_HIR_WORKER': str(worker)}
            fixed.verify_prepared(manifest)
            archive = entry.pop('archive')
            with self.assertRaisesRegex(ValueError, 'requires an archive for each nextest invocation'):
                fixed.verify_prepared(manifest)
            entry['archive'] = archive
            entry['index'] = 1
            with self.assertRaisesRegex(ValueError, 'requires an archive for each nextest invocation'):
                fixed.verify_prepared(manifest)
            entry['index'] = 0
            entry['tool_env']['AC_A2X_HIR_WORKER'] += '.other'
            with self.assertRaisesRegex(ValueError, 'unbound debug tool'):
                fixed.verify_prepared(manifest)
            entry['tool_env']['ACE_FIXED_TEST_RUNTIME_MODE'] = 'prepare-debug'
            with self.assertRaisesRegex(ValueError, 'prepared-only runtime mode'):
                fixed.verify_prepared(manifest)

    def test_config_source_and_toolchain_drift_are_named_failures(self):
        from prepare_tools import toolchain_marker
        with tempfile.TemporaryDirectory() as temp:
            for overrides in ({'config_sha256': '0' * 64},
                              {'source_state': '0' * 64},
                              {'toolchain': 'not-' + toolchain_marker()}):
                with self.subTest(overrides=list(overrides)):
                    manifest = self._manifest(temp, **overrides)
                    with self.assertRaises(ValueError) as caught:
                        fixed.verify_prepared(manifest)
                    self.assertIn('PREPARATION_REQUIRED', str(caught.exception))

    def test_archive_tamper_and_missing_are_named_failures(self):
        with tempfile.TemporaryDirectory() as temp:
            manifest = self._manifest(temp)
            row = manifest['invocations'][0]['archive']
            Path(row['path']).write_bytes(b'tampered')
            with self.assertRaises(ValueError) as caught:
                fixed.verify_prepared(manifest)
            self.assertIn('archive changed since preparation', str(caught.exception))
            Path(row['path']).unlink()
            with self.assertRaises(ValueError) as caught:
                fixed.verify_prepared(manifest)
            self.assertIn('archive missing', str(caught.exception))

    def test_find_matching_manifest_skips_invalid_and_requires_full_cover(self):
        with tempfile.TemporaryDirectory() as temp:
            home = Path(temp)
            stale = home / 'stale'; stale.mkdir()
            (stale / 'prepared.json').write_text(
                json.dumps(self._manifest(temp, config_sha256='0' * 64)), encoding='utf-8')
            good = home / 'good'; good.mkdir()
            (good / 'prepared.json').write_text(json.dumps(self._manifest(temp)), encoding='utf-8')
            with mock.patch.object(fixed, 'PREPARED_ROOT', home):
                path, manifest = fixed.find_matching_manifest(['ace-lowering'])
                self.assertEqual(path, good / 'prepared.json')
                self.assertEqual(manifest, json.loads(path.read_text(encoding='utf-8')))
                self.assertIsNone(fixed.find_matching_manifest(['ace-lowering', 'ace-source']))

    def test_ordinary_ace_selection_excludes_extra_prepared_groups(self):
        import fixed_cost
        expected = fixed_cost.ACE_GROUPS
        prepared = [*expected, 'ace-artifacts']
        manifest = {'source_state': 'frozen',
                    'invocations': [{'groups': [name]} for name in prepared]}
        with tempfile.TemporaryDirectory() as temp, \
                mock.patch.object(fixed, 'execution_lease', functools.partial(REAL_LEASE, Path(temp))), \
                mock.patch.object(fixed, 'find_matching_manifest',
                                  return_value=(Path(temp) / 'prepared.json', manifest)), \
                mock.patch.object(fixed, 'execute_plan', return_value=0) as execute:
            self.assertEqual(fixed.main(['ace', '--out', str(Path(temp) / 'run')]), 0)
            plan, _, summary, _, entries = execute.call_args.args
            self.assertEqual(summary['selected_groups'], expected)
            self.assertEqual([g['groups'][0] for g in plan], expected)
            self.assertEqual([e['groups'][0] for e in entries.values()], expected)

    def test_ordinary_ace_entry_requires_preparation_before_any_run(self):
        # PLAN-1108 G-03: the missing-preparation branch must be reached through
        # the real lease mechanism on an isolated tree. The production lease of
        # this checkout may be held by the batch that runs this very file, and
        # sharing it turned this branch into a lease-collision error.
        with tempfile.TemporaryDirectory() as temp, \
                mock.patch.object(fixed, 'execution_lease', functools.partial(REAL_LEASE, Path(temp))), \
                mock.patch.object(fixed, 'find_matching_manifest', return_value=None), \
                mock.patch.object(fixed, 'execute_plan') as execute:
            with self.assertRaises(ValueError) as caught:
                fixed.main(['ace-lowering'])
            self.assertIn('PREPARATION_REQUIRED', str(caught.exception))
            self.assertIn('--prepare-only', str(caught.exception))
            execute.assert_not_called()
            self.assertFalse((Path(temp) / 'target/test-groups/active').exists(),
                             'a named failure must release its lease')

    def test_same_root_lease_collision_is_refused_and_keeps_the_holder_intact(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp).resolve()
            active = root / 'target/test-groups/active'
            with fixed.execution_lease(root):
                owner = json.loads((active / 'owner.json').read_text())
                self.assertEqual(owner, {'pid': os.getpid(), 'root': str(root)})
                with self.assertRaisesRegex(ValueError, 'lease held by live pid %d' % os.getpid()):
                    with fixed.execution_lease(root):
                        self.fail('a second holder must never enter')
                self.assertEqual(json.loads((active / 'owner.json').read_text()), owner,
                                 'the refusal leaves the holder document untouched')
                self.assertEqual([p.name for p in active.iterdir()], ['owner.json'])
            self.assertFalse(active.exists(), 'the holder releases its lease on exit')

    def test_verified_preparation_enters_execution_and_releases_the_lease(self):
        with tempfile.TemporaryDirectory() as temp, \
                mock.patch.object(fixed, 'execution_lease', functools.partial(REAL_LEASE, Path(temp))), \
                mock.patch.object(fixed, 'execute_plan', return_value=0) as execute:
            home = Path(temp) / 'prepared'
            home.mkdir()
            path = home / 'prepared.json'
            path.write_text(json.dumps(self._manifest(temp)), encoding='utf-8')
            with mock.patch.object(fixed, 'PREPARED_ROOT', Path(temp)), \
                    mock.patch.object(fixed, 'verify_prepared', wraps=fixed.verify_prepared) as verify:
                self.assertEqual(fixed.main(['ace-lowering']), 0)
                verify.assert_called_once()
            execute.assert_called_once()
            summary = execute.call_args.args[2]
            self.assertEqual(summary['prepared_from'], str(path))
            self.assertEqual([g['groups'] for g in execute.call_args.args[0]], [['ace-lowering']])
            self.assertTrue(execute.call_args.args[4][0]['archive'])
            self.assertFalse((Path(temp) / 'target/test-groups/active').exists(),
                             'a consumed preparation must release its lease')

    def test_named_prepared_replay_intersects_manifest_filter(self):
        with tempfile.TemporaryDirectory() as temp, \
                mock.patch.object(fixed, 'execution_lease', functools.partial(REAL_LEASE, Path(temp))), \
                mock.patch.object(fixed, 'execute_plan', return_value=0) as execute:
            path = Path(temp) / 'prepared.json'
            manifest = self._manifest(temp)
            expression = 'all() and not test(/performance::/)'
            manifest['invocations'][0].update(expression=expression, required_tests=['other'])
            path.write_text(json.dumps(manifest), encoding='utf-8')
            args = ['ace-lowering', '--run-prepared', str(path), '--out', str(Path(temp) / 'run')]
            self.assertEqual(fixed.main(args + ['--test-name', 'just_one', '--ignored']), 0)
            plan, _, summary, options, entries = execute.call_args.args
            self.assertTrue(options.ignored)
            self.assertEqual(summary['selected_groups'], ['ace-lowering'])
            self.assertEqual(plan[0]['expression'], '(' + expression + ') and test(just_one)')
            self.assertEqual(summary['invocations'], plan)
            self.assertNotIn('required_tests', plan[0])
            self.assertEqual(entries[0]['expression'], expression)
            self.assertEqual(fixed.main(args), 0)
            self.assertEqual(execute.call_args.args[0][0]['expression'], expression)
            self.assertEqual(execute.call_args.args[0][0]['required_tests'], ['other'])

    def test_prepared_source_change_after_selection_fails_before_execution(self):
        with mock.patch.object(fixed, 'checkout_state', return_value='changed'):
            with self.assertRaisesRegex(ValueError, 'checkout changed after verification'):
                fixed.execute_plan([], None, {'prepared_source_state': 'original'}, None, {})


class PreparedCaseViews(unittest.TestCase):
    """PLAN-1421: every TestCase view replays through its own bound parent."""

    VIEWS = ['case-ace-m2-control-effects-965', 'case-av-language-parity', 'case-ac-language-parity',
             'case-a2py-language-parity', 'case-ace-m1-a2r-semantics-916']
    RUN = {'state': 'RUN', 'adapter': 'probe', 'action': 'run', 'recipe': 'ac-av/typed-av-v1',
           'suite': 'language', 'case': 'c', 'check': 'run', 'source_sha256': 's', 'oracle_sha256': 'o'}
    INVENTORY = {
        'case-ace-m2-control-effects-965': [RUN],
        'case-av-language-parity': [RUN],
        'case-ac-language-parity': [dict(RUN, recipe='ac/mir-native-language-v1')],
        'case-a2py-language-parity': [dict(RUN, recipe='ac-a2py/hir-language-run-v1')],
        'case-ace-m1-a2r-semantics-916': [dict(RUN, recipe='legacy-avm', adapter='avm')],
    }
    OPTIONS = SimpleNamespace(discover_only=False, ignored=False, test_name=None, pure_batch=False, timings=False)

    def setUp(self):
        import prepare_tools
        self.tools = prepare_tools.configured_tools(fixed.ROOT)
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.home = Path(self.temp.name)
        self.prepare = self.enterContext(mock.patch.object(
            prepare_tools, 'prepare', side_effect=self.fake_prepare))
        self.enterContext(mock.patch.object(fixed, 'checkout_state', return_value='frozen'))
        self.inventory = copy.deepcopy(self.INVENTORY)

        def inventory(group, output, env):
            return env['AUTO_FIXED_CASE_PARENT'], 'suite.ad', copy.deepcopy(self.inventory[group['groups'][0]])
        self.enterContext(mock.patch.object(fixed, 'case_inventory', side_effect=inventory))

    def fake_prepare(self, root, names, output, prepared, source_state=None, *, tools=None):
        env, receipts = {}, []
        for name in names:
            # The real preparation pins one artifact per identity under the tree.
            path = self.home / 'pinned' / name / (name + '.exe')
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(('artifact of ' + name).encode())
            receipts.append({'tool': name, 'path': str(path),
                             'sha256': hashlib.sha256(path.read_bytes()).hexdigest()})
            if tools[name].get('env'):
                env[tools[name]['env']] = str(path)
        return env, receipts

    def prepare_views(self, names):
        _, groups = fixed.configuration()
        plan = fixed.invocations([groups[name] for name in names])
        summary = {'config_sha256': fixed.configuration()[0]['_sha256'], 'selected_groups': names}
        output = self.home / ('prep-%d' % len(list(self.home.iterdir())))
        fixed.prepare_plan(plan, output, summary, SimpleNamespace(debug_tools=False, timings=False))
        self.prepare.reset_mock()
        return json.loads((output / 'prepared.json').read_text(encoding='utf-8'))

    def test_every_view_binds_the_same_parent_and_its_selected_tools(self):
        self.bound_manifest()

    def bound_manifest(self):
        manifest = self.prepare_views(self.VIEWS)
        entries = {e['groups'][0]: e for e in manifest['invocations']}
        parents = {e['tool_env']['AUTO_FIXED_CASE_PARENT'] for e in entries.values()}
        self.assertEqual(len(parents), 1, 'one verified parent serves every view')
        for entry in entries.values():
            self.assertEqual(entry['tools'][0], 'case-parent')
            self.assertEqual({row['tool'] for row in entry['receipts'] if row.get('path')}, set(entry['tools']))
            self.assertEqual(set(entry['tool_identity']), set(entry['tools']))
            self.assertEqual(entry['tool_env']['AUTO_FIXED_CASE_PARENT'],
                             next(row['path'] for row in entry['receipts'] if row['tool'] == 'case-parent'))
        self.assertEqual(entries['case-ace-m2-control-effects-965']['tools'], ['case-parent', 'av', 'av-providers'])
        self.assertEqual(entries['case-av-language-parity']['tools'], ['case-parent', 'av', 'av-providers'])
        self.assertEqual(entries['case-ac-language-parity']['tools'], ['case-parent', 'av-providers', 'mn'])
        # A declared dependency survives; the inventory selection only adds.
        self.assertEqual(entries['case-a2py-language-parity']['tools'],
                         ['case-parent', 'a2x-python-debug', 'av-providers'])
        self.assertEqual(entries['case-ace-m1-a2r-semantics-916']['tools'], ['case-parent'])
        fixed.verify_prepared(manifest)
        return manifest

    def test_replay_hands_the_verified_entry_to_every_case_view(self):
        import case_artifacts
        manifest = self.bound_manifest()
        plan = fixed.plan_from_manifest(manifest)
        by_index = {entry['index']: entry for entry in manifest['invocations']}
        summary = {'config_sha256': manifest['config_sha256'], 'prepared_source_state': 'frozen',
                   'selected_groups': [], 'results': [], 'invocations': plan}
        report = {'results': [{'case': 'c', 'check': 'run', 'status': 'PASS',
                               'identity': {'source': 's', 'oracle': 'o'}}],
                  'load_errors': [], 'coverage_gaps': []}

        def invoke(argv, cwd, env, output, label, *args, **kwargs):
            if '--target' in argv:
                report['selected_target'] = argv[argv.index('--target') + 1]
            (Path(argv[argv.index('--out') + 1]) / 'report.json').write_text(json.dumps(report), encoding='utf-8')
            return SimpleNamespace(returncode=0, stdout=b'', stderr=b'', measurement=None), {}

        with mock.patch.object(case_artifacts, 'create_runtime', return_value=SimpleNamespace(path=self.home / 'rt')), \
                mock.patch.object(case_artifacts, 'archive_runtime', return_value={'root': str(self.home / 'rt')}), \
                mock.patch.object(fixed, 'audit_suite_outputs', return_value=None), \
                mock.patch.object(fixed, 'invoke', side_effect=invoke) as run:
            (self.home / 'rt').mkdir()
            code = fixed.execute_plan(plan, self.home / 'run', summary, self.OPTIONS, by_index)
        self.assertEqual(code, 0, summary['results'])
        self.assertEqual([r['outcome'] for r in summary['results']], ['PASS'] * len(plan))
        self.assertEqual([r['executed'] for r in summary['results']], [1] * len(plan))
        self.assertTrue(summary['gate_passed'])
        self.assertTrue(all(r.get('prepared') for r in summary['results']))
        self.assertEqual(run.call_count, len(plan))
        for call in run.call_args_list:
            self.assertEqual(Path(call.args[0][0]), Path(by_index[0]['tool_env']['AUTO_FIXED_CASE_PARENT']))
        self.prepare.assert_not_called()

    def test_unbound_or_tampered_entries_are_refused_by_name(self):
        manifest = self.bound_manifest()
        parent_row = manifest['invocations'][0]['receipts'][0]
        other = self.home / 'neighbour' / 'auto-case.exe'
        other.parent.mkdir()
        other.write_bytes(b'neighbour parent')

        def without_parent(entry):
            entry['tools'] = [name for name in entry['tools'] if name != 'case-parent']

        def borrowed_parent(entry):
            entry['tool_env']['AUTO_FIXED_CASE_PARENT'] = str(other)

        def no_parent_env(entry):
            entry['tool_env'].pop('AUTO_FIXED_CASE_PARENT')

        def tampered_tool(entry):
            Path(parent_row['path']).write_bytes(b'tampered')

        for change, reason in ((without_parent, 'TestCase entry without a bound case-parent'),
                               (borrowed_parent, 'unbound case-parent'),
                               (no_parent_env, 'unbound case-parent'),
                               (tampered_tool, 'tool artifact missing or tampered')):
            bad = copy.deepcopy(manifest)
            change(bad['invocations'][0])
            with self.subTest(reason=reason), self.assertRaisesRegex(ValueError, 'PREPARATION_REQUIRED: ' + reason):
                fixed.verify_prepared(bad)
            Path(parent_row['path']).write_bytes(b'artifact of case-parent')
        stale = copy.deepcopy(manifest)
        stale['config_sha256'] = '0' * 64
        with self.assertRaisesRegex(ValueError, 'PREPARATION_REQUIRED: fixed configuration changed since preparation'):
            fixed.verify_prepared(stale)
        # The untouched original is accepted again after every refusal.
        fixed.verify_prepared(manifest)

    def test_legacy_view_refuses_ace_tools_at_preparation(self):
        self.inventory['case-ace-m1-a2r-semantics-916'] = [self.RUN]
        with self.assertRaisesRegex(ValueError, 'legacy suite requested ACE tools'):
            self.prepare_views(['case-ace-m1-a2r-semantics-916'])

    def test_replay_refuses_unselected_or_unbound_tools_without_building(self):
        import case_artifacts
        manifest = self.prepare_views(['case-av-language-parity'])
        group = fixed.plan_from_manifest(manifest)[0]
        for drop, reason in ((('av',), 'selected TestCase tool set was not prepared'),
                             (('AUTO_FIXED_CASE_PARENT',), 'unbound case-parent in the prepared entry'),
                             (('AC_AV_CASE_WORKER',), 'unbound prepared tool environment')):
            entry = copy.deepcopy(manifest['invocations'][0])
            if drop[0] in entry['tools']:
                entry['tools'].remove(drop[0])
            else:
                entry['tool_env'].pop(drop[0])
            with mock.patch.object(case_artifacts, 'create_runtime') as runtime, \
                    mock.patch.object(fixed, 'invoke') as invoke, self.subTest(reason=reason):
                with self.assertRaisesRegex(ValueError, 'PREPARATION_REQUIRED: ' + reason):
                    fixed.run_case(group, self.home, {**os.environ, **entry['tool_env']}, set(), False,
                                   'frozen', entry)
                runtime.assert_not_called()
                invoke.assert_not_called()
            self.prepare.assert_not_called()

    def test_ambiguous_parents_stop_before_any_output(self):
        manifest = self.prepare_views(self.VIEWS[:2])
        plan = fixed.plan_from_manifest(manifest)
        by_index = {entry['index']: entry for entry in manifest['invocations']}
        by_index[1]['tool_env']['AUTO_FIXED_CASE_PARENT'] = str(self.home / 'other' / 'auto-case.exe')
        summary = {'config_sha256': manifest['config_sha256'], 'prepared_source_state': 'frozen',
                   'results': [], 'invocations': plan}
        with mock.patch.object(fixed, 'run_case') as run_case, \
                self.assertRaisesRegex(ValueError, 'PREPARATION_REQUIRED: missing or ambiguous case-parent'):
            fixed.execute_plan(plan, self.home / 'ambiguity', summary, self.OPTIONS, by_index)
        run_case.assert_not_called()
        self.assertFalse((self.home / 'ambiguity').exists())


class WindowsTargetExcludes(unittest.TestCase):
    """PLAN-1421: the ruled Linux/WSL legs leave the Windows selection by full name."""

    TWINS = ('plan1385_v01_legacy_targets_keep_their_frozen_fields_and_map_exactly',
             'plan1385_v01_windows_unit_lane_still_round_trips_its_product',
             'plan1385_v02_unknown_or_malformed_requests_are_refused_by_name',
             'elf03_windows_twin_real_pe')
    SOURCES = {'ace-av': ROOT / 'crates/av/tests', 'ace-native': ROOT / 'crates/native'}

    def plan(self, host):
        _, groups = fixed.configuration()
        with mock.patch.object(fixed.os, 'name', host):
            return fixed.invocations([groups[name] for name in ('ace-av', 'ace-native', 'ace-lowering')])

    def test_windows_nextest_groups_skip_exactly_the_named_cases(self):
        clause = ''.join(' and not test(=' + name + ')' for name in fixed.WINDOWS_TARGET_EXCLUDES)
        for group in self.plan('nt'):
            self.assertTrue(group['expression'].endswith(clause), group['groups'])
        for group in self.plan('posix'):
            self.assertNotIn('vload_1041_in_axis', group['expression'])
        # Exactly the ruled AV five and Native thirteen, all distinct.
        self.assertEqual(len(set(fixed.WINDOWS_TARGET_EXCLUDES)), 18)
        self.assertEqual(sum(name.startswith(('console_load_1041::', 'stdlib_assembly_1043::', 'mac_sysplat_1257::'))
                             for name in fixed.WINDOWS_TARGET_EXCLUDES), 5)
        self.assertEqual(sum(name.startswith('mn_target::plan1385_tests::') for name in fixed.WINDOWS_TARGET_EXCLUDES), 13)
        # nextest matches the bare test path: no package or binary prefix.
        for name in fixed.WINDOWS_TARGET_EXCLUDES:
            self.assertIn(len(name.split('::')), (2, 3), name)

    def test_excluded_names_and_kept_twins_exist_in_source(self):
        leaves = set()
        for name in fixed.WINDOWS_TARGET_EXCLUDES:
            module, path = name.split('::', 1)
            package = 'ace-av' if not module.startswith('mn_target') else 'ace-native'
            leaf = path.rsplit('::', 1)[-1]
            files = [p for p in self.SOURCES[package].rglob('*.rs')
                     if ('fn ' + leaf + '(') in p.read_text(encoding='utf-8')]
            self.assertTrue(files, name)
            leaves.add(leaf)
        for twin in self.TWINS:
            self.assertTrue(any(('fn ' + twin + '(') in p.read_text(encoding='utf-8')
                                for source in self.SOURCES.values() for p in source.rglob('*.rs')), twin)
            self.assertNotIn(twin, leaves, 'the Windows twin must stay selected')


class Plan1381NativeHostControls(unittest.TestCase):
    """PLAN-1381: native ARM64 Linux host binding, ELF arch guard, and platform isolation."""

    @staticmethod
    def _minimal_elf64(machine):
        import struct
        ehdr = bytearray(64)
        ehdr[:7] = b'\x7fELF\x02\x01\x01'
        struct.pack_into('<HH', ehdr, 16, 3, machine)  # ET_DYN
        return bytes(ehdr)

    def test_plan1381_host_identity_binding_and_mismatch_rejection(self):
        gate = PreparedRunGate()
        with tempfile.TemporaryDirectory() as temp:
            manifest = gate._manifest(temp, host=fixed.host_identity())
            fixed.verify_prepared(manifest)
            bad = copy.deepcopy(manifest)
            bad['host']['machine'] = 'x86_64' if bad['host']['machine'] != 'x86_64' else 'aarch64'
            with self.assertRaisesRegex(ValueError, 'PREPARATION_REQUIRED: prepared host mismatch'):
                fixed.verify_prepared(bad)

    def test_plan1381_linux_elf_arch_gate_rejects_foreign_elf_and_pe(self):
        with tempfile.TemporaryDirectory() as temp:
            elf_arm64 = Path(temp) / 'tool-arm64'
            elf_x86 = Path(temp) / 'tool-x86'
            pe_win = Path(temp) / 'tool.exe'
            elf_arm64.write_bytes(self._minimal_elf64(183))
            elf_x86.write_bytes(self._minimal_elf64(62))
            pe_win.write_bytes(b'MZ' + b'\x00' * 64)
            with mock.patch.object(fixed.os, 'name', 'posix'), \
                    mock.patch.object(fixed.platform, 'system', return_value='Linux'), \
                    mock.patch.object(fixed.platform, 'machine', return_value='aarch64'):
                fixed.verify_native_artifact_arch(elf_arm64)
                with self.assertRaisesRegex(ValueError, 'ELF architecture mismatch'):
                    fixed.verify_native_artifact_arch(elf_x86)
                with self.assertRaisesRegex(ValueError, 'PE/COFF, not native ELF'):
                    fixed.verify_native_artifact_arch(pe_win)

    def test_plan1381_ace_linux_rejects_aarch64_before_execution_while_select_only_works(self):
        suite_spec = importlib.util.spec_from_file_location('ace_linux_suite', ROOT / 'scripts/ace_linux_suite.py')
        suite = importlib.util.module_from_spec(suite_spec)
        suite_spec.loader.exec_module(suite)
        fake_uname = mock.Mock(system='Linux', machine='aarch64', release='6.11.0-1014-nvidia', version='#14')
        with mock.patch.object(suite.platform, 'uname', return_value=fake_uname):
            with self.assertRaisesRegex(ValueError, 'native Linux x86-64; got Linux aarch64'):
                suite.check_platform()
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            rc = fixed.main(['ace-linux', '--select-only'])
        self.assertEqual(rc, 0)
        selected = json.loads(buf.getvalue())
        self.assertEqual(selected['selected_groups'], ['ace-linux'])

    def test_plan1381_zero_match_is_rejected_and_releases_lease(self):
        document = {'rust-suites': {'p': {'package-name': 'p', 'binary-name': 'p', 'status': 'listed', 'testcases': {
            'real_test': {'ignored': False, 'filter-match': {'status': 'not-matches'}}}}}}
        listing = subprocess.CompletedProcess([], 0, json.dumps(document).encode(), b'')
        with tempfile.TemporaryDirectory() as temp:
            group = {'groups': ['ace-syntax'], 'workspace': '.', 'domain': 'ace',
                     'expression': 'test(nonexistent_plan1381)', 'expressions': ['test(nonexistent_plan1381)'],
                     'args': ['-p', 'ace-syntax-runtime', '--lib'], 'config_file': None}
            with mock.patch.object(fixed, 'invoke', return_value=(listing, {})):
                with self.assertRaisesRegex(ValueError, 'zero actual tests'):
                    fixed.run_rust(group, Path(temp), {})

    def test_plan1381_windows_and_explicit_ace_linux_boundaries_preserved(self):
        value, groups = fixed.configuration()
        self.assertEqual(value['default'], ['daily'])
        self.assertFalse(groups['ace-linux']['all'])
        self.assertEqual(groups['ace-linux']['tools'], [])
        with mock.patch.object(fixed.os, 'name', 'nt'):
            nt_daily = [g['name'] for g in fixed.select([], value, groups)]
            self.assertEqual(nt_daily, ['daily', 'daily-core'])
        with mock.patch.object(fixed.os, 'name', 'posix'):
            posix_daily = [g['name'] for g in fixed.select([], value, groups)]
            self.assertEqual(posix_daily, ['daily'])
        all_names = {g['name'] for g in fixed.select(['all'], value, groups)}
        self.assertNotIn('ace-linux', all_names)
        self.assertNotIn('ace-perf', all_names)


class PerformanceSelection(unittest.TestCase):
    """PLAN-1098 T-03: formal timing cases are selected by ace-perf only."""

    def test_syntax_perf_cases_live_under_the_performance_module(self):
        source = (ROOT / 'crates/syntax-core/tests/cases/perf.rs').read_text(encoding='utf-8')
        self.assertIn('mod performance {', source)
        self.assertNotIn('mod perf {', source)

    def test_six_scenario_bench_smoke_stays_under_performance(self):
        # PLAN-1098 T-06 (Q row): the bench smoke is one multi-axis run with the
        # original 3 samples; it lives under performance:: so the daily group
        # never pays its wall time.
        source = (ROOT / 'crates/av/tests/cases/resources_tier.rs').read_text(encoding='utf-8')
        module = source.find('mod performance {')
        case = source.find('fn av_turnaround_six_scenarios_smoke(')
        self.assertGreater(module, 0)
        self.assertGreater(case, module, 'the bench smoke must sit inside mod performance')

    def test_ace_perf_is_the_only_positive_performance_selector(self):
        value, groups = fixed.configuration()
        positive = [g['name'] for g in groups.values()
                    if g['expression'].strip() == 'test(/(^|::)performance::/)']
        self.assertEqual(positive, ['ace-perf'])
        for group in groups.values():
            # Facade/adapter/ase-m0 groups own no formal performance cases;
            # promoted ACE crate groups must exclude performance:: from daily entry.
            if (group['domain'] == 'ace' and group['runner'] == 'nextest'
                    and group['name'] not in ('ace-perf', 'ace-linux', 'ace-adapters', 'ace-facade', 'ase-m0')):
                self.assertIn('not test(/(^|::)performance::/)', group['expression'], group['name'])


class ToolchainSplit(unittest.TestCase):
    """PLAN-1098 T-06: certified toolchain cases have one explicit home."""

    def test_toolchain_group_is_explicit_and_never_implied(self):
        value, groups = fixed.configuration()
        group = groups['ace-toolchain']
        self.assertFalse(group['all'])
        self.assertEqual('ace-toolchain', group['name'])
        self.assertIn('test-toolchain', group['args'])
        for selection in ([], ['all'], ['ace']):
            self.assertNotIn('ace-toolchain', [g['name'] for g in fixed.select(selection, value, groups)])

    def test_toolchain_cases_are_feature_gated_in_source(self):
        harness = (ROOT / 'crates/a2x-worker/tests/conformance.rs').read_text(encoding='utf-8')
        # The modules stay compiled (daily tests consume their data tables);
        # only the certification test bodies are gated.
        self.assertIn('mod a2c_rt_cert;', harness)
        for name in ('a2c_cert', 'a2c_coll_cert', 'a2c_rt_cert', 'cert_coll_904', 'cert_rt_902',
                     'worker_ct_frontdoor_958'):
            source = (ROOT / ('crates/a2x-worker/tests/cases/%s.rs' % name)).read_text(encoding='utf-8')
            self.assertIn('#[cfg(feature = "test-toolchain")]', source, name)
            self.assertEqual(source.count('#[cfg(feature = "test-toolchain")]'),
                             source.count('#[test]'), name + ' has an ungated test')
        host = (ROOT / 'tests/conformance/tests/host/rust_lowering.rs').read_text(encoding='utf-8')
        for case in ('a2r_hir_certify_leg_all_cases_pass', 'a2r_hir_certify_negative_controls_reject'):
            self.assertIn('#[cfg(feature = "test-toolchain")]\n#[test]\nfn ' + case, host)


    AV_TOOLCHAIN_CASES = {
        'bstr_1064': ['bstr_1064_v_d09_file_read_bytes_cross_end', 'bstr_1064_v_codec_five_ends'],
        'stdlib_asm_972': ['stdlib_asm_972_cross_end_gaps_and_a2r_math'],
        'kv_zip_1064': ['v03_kv_a2r_roundtrip_and_budget_4096', 'v03_zip_a2r_roundtrip_and_budget',
                        'v03_zip_a2py_roundtrip_and_budget', 'v03_kv_a2py_roundtrip_and_budget_4096'],
        'stdlib_sys_973': ['sys973_a2r_real_rustc_leg', 'sys973_a2py_real_python_leg'],
        'sys_d01_d06_1064': ['v02_d01_d06_a2r_cross_end', 'v02_d01_d06_a2py_cross_end'],
        'v08_surface_972': ['v08_surface_manifest_and_five_end_exercise'],
        'json_975': ['json975_char_to_str_a2x_ends'],
        'module_packages_960': ['packages_960_four_ends_run_public_str_and_recover'],
        'stdlib_core_945': ['stdlib_core_945_four_ends_run_math_and_text_slices'],
        'plan966_ct_product': ['p966_ct_generated_declarations_change_end_results',
                               'p966_ct_statements_and_macro_run_on_av_native_rust_c_py'],
        'stdlib_assembly_1043': ['stdlib_assembly_1043_selection_runs_on_av_native_rust_and_c'],
        'console_coverage_1041': ['vcoverage_1041_same_source_runs_on_a2r_c_and_a2py_with_provider_identity'],
    }

    def test_av_toolchain_cases_are_gated_and_named_in_the_group(self):
        value, groups = fixed.configuration()
        expression = groups['ace-toolchain']['expression']
        self.assertIn('ace-av', groups['ace-toolchain']['args'])
        for module, cases in self.AV_TOOLCHAIN_CASES.items():
            source = (ROOT / ('crates/av/tests/cases/%s.rs' % module)).read_text(encoding='utf-8')
            for case in cases:
                with self.subTest(case=case):
                    self.assertIn('#[cfg(feature = "test-toolchain")]\n#[test]\nfn ' + case + '(', source)
                    self.assertIn('test(%s::%s)' % (module, case), expression)
        # Daily ace-av never selects them: gated tests do not exist without the
        # feature (discovery: 1428 -> 1411, the 19 rows above minus 2 added).

    def test_ace_av_declares_the_toolchain_feature(self):
        manifest = (ROOT / 'crates/av/Cargo.toml').read_text(encoding='utf-8')
        self.assertIn('test-toolchain = []', manifest)


class AceArchiveArgs(unittest.TestCase):
    """PLAN-1098 T-09: `cargo nextest archive` rejects positional filters.

    A group that filters with a positional token builds fine under the old
    "run" path but breaks explicit preparation (the archive command exits with
    `unexpected argument`). Such groups must express the filter in the -E
    expression instead, or they cannot be prepared at all.
    """

    VALUED_OPTIONS = {
        '-p', '--package', '--test', '--bin', '--config-file', '--features',
        '-E', '--filter-expr', '--profile', '--target', '--exclude',
        '--archive-file', '--archive-format', '--workspace-remap',
        '-j', '--test-threads',
    }

    def positional_args(self, args):
        positional, index = [], 0
        while index < len(args):
            token = args[index]
            if token in self.VALUED_OPTIONS:
                index += 2
                continue
            if token.startswith('-'):
                index += 1
                continue
            positional.append(token)
            index += 1
        return positional

    def test_ace_nextest_groups_carry_no_positional_filters(self):
        value, groups = fixed.configuration()
        offenders = {}
        for group in groups.values():
            if group.get('domain') != 'ace' or group.get('runner') != 'nextest':
                continue
            positional = self.positional_args(group.get('args') or [])
            if positional:
                offenders[group['name']] = positional
        self.assertEqual(offenders, {}, 'move positional filters into the expression')


class RowLedgerConservation(unittest.TestCase):
    """PLAN-1098 V-01: the 47-row freeze is conserved, not just asserted.

    A missing row, a drifted class/condition, or a duplicated obligation must
    each turn this red; the plan's own table is not machine-checkable, so the
    frozen ledger is a repo artifact validated here.
    """

    LEDGER = ROOT / 'scripts/test-governance/ace-row-ledger.json'
    CLASSES = {'C', 'D', 'R', 'Q', 'L'}

    def document(self):
        return json.loads(self.LEDGER.read_text(encoding='utf-8'))

    def problems(self, document):
        problems = []
        if document.get('schema') != 'ace-row-ledger/1':
            problems.append('schema')
        rows = document.get('rows') or []
        expected = document.get('expected') or {}
        if len(rows) != expected.get('rows'):
            problems.append('row count %d != frozen %s' % (len(rows), expected.get('rows')))
        ids = [row.get('id') for row in rows]
        names = [row.get('name') for row in rows]
        if len(set(ids)) != len(ids):
            problems.append('duplicate id')
        if len(set(names)) != len(names):
            problems.append('duplicate name')
        counts = {}
        for row in rows:
            klass = row.get('class')
            if klass not in self.CLASSES:
                problems.append('unknown class %r on %s' % (klass, row.get('id')))
                continue
            counts[klass] = counts.get(klass, 0) + 1
            if not row.get('destination'):
                problems.append('no destination on %s' % row.get('id'))
            if not isinstance(row.get('historical_seconds'), (int, float)):
                problems.append('no historical time on %s' % row.get('id'))
        if counts != expected.get('classes'):
            problems.append('class distribution %s != frozen %s'
                            % (dict(sorted(counts.items())), expected.get('classes')))
        return problems

    def test_frozen_ledger_is_conserved(self):
        self.assertEqual(self.problems(self.document()), [])

    def test_missing_row_is_red(self):
        document = self.document()
        document['rows'] = document['rows'][:-1]
        self.assertIn('row count', ' '.join(self.problems(document)))

    def test_duplicate_row_is_red(self):
        document = self.document()
        document['rows'].append(dict(document['rows'][0]))
        problems = self.problems(document)
        self.assertTrue(any('duplicate' in item for item in problems), problems)

    def test_drifted_class_is_red(self):
        document = self.document()
        document['rows'][0]['class'] = 'D'
        problems = self.problems(document)
        self.assertTrue(any('class distribution' in item for item in problems), problems)

    def test_unknown_class_is_red(self):
        document = self.document()
        document['rows'][0]['class'] = 'X'
        problems = self.problems(document)
        self.assertTrue(any('unknown class' in item for item in problems), problems)

    def test_destinations_match_the_frozen_groups(self):
        value, groups = fixed.configuration()
        document = self.document()
        for row in document['rows']:
            with self.subTest(row=row['id']):
                self.assertIn(row['destination'], groups)


class AceLinuxBundleAdmissionControls(unittest.TestCase):
    """Negative-control tests for ace-linux-bundle/4 admission and stdlib oracle judging."""

    @classmethod
    def setUpClass(cls):
        suite_spec = importlib.util.spec_from_file_location('ace_linux_suite', ROOT / 'scripts/ace_linux_suite.py')
        cls.suite = importlib.util.module_from_spec(suite_spec)
        suite_spec.loader.exec_module(cls.suite)

    @staticmethod
    def _minimal_elf64_exec():
        import struct
        ehdr = bytearray(64)
        ehdr[:7] = b'\x7fELF\x02\x01\x01'
        struct.pack_into('<HH', ehdr, 16, 2, 62)   # ET_EXEC, EM_X86_64
        struct.pack_into('<Q', ehdr, 32, 64)       # e_phoff
        struct.pack_into('<HH', ehdr, 54, 56, 1)   # e_phentsize, e_phnum
        phdr = bytearray(56)
        struct.pack_into('<I', phdr, 0, 1)         # PT_LOAD (not PT_INTERP=3)
        return bytes(ehdr + phdr)

    @staticmethod
    def _minimal_elf64_rel():
        import struct
        ehdr = bytearray(64)
        ehdr[:7] = b'\x7fELF\x02\x01\x01'
        struct.pack_into('<HH', ehdr, 16, 1, 62)   # ET_REL, EM_X86_64
        return bytes(ehdr)

    def _write_stdlib_bundle(self, root: Path):
        elf_exec = self._minimal_elf64_exec()
        elf_rel = self._minimal_elf64_rel()
        src_text = 'fn main() int { 0 }\n'
        src_sha = hashlib.sha256(src_text.encode('utf-8')).hexdigest()
        files_bytes = {
            'ace-native-linux': elf_exec,
            'mn-linux-av-runner': elf_exec,
            'elf-linker': elf_exec,
            'av-repl': elf_exec,
            'av-worker': elf_exec,
            'hello.at': b'fn main() int { 0 }\n',
            'hello.abc': b'ABC0',
            'av-owner.txt': b'ace',
            'hello-ac.elf': elf_exec,
            'linux-text.o': elf_rel,
            'test-groups.toml': (ROOT / 'scripts/test-groups.toml').read_bytes(),
            'ace_linux_suite.py': (ROOT / 'scripts/ace_linux_suite.py').read_bytes(),
            'stdlib/case1-ac.elf': elf_exec,
            'stdlib-plan.json': json.dumps({
                'schema': 'ace-linux-stdlib-plan/1',
                'rows': [{
                    'id': 'case1',
                    'backend': 'ac-direct',
                    'status': 'ready',
                    'artifact': 'stdlib/case1-ac.elf',
                    'source_text': src_text,
                    'source_sha256': src_sha,
                    'expect': {'value': 0},
                }],
            }).encode('utf-8'),
        }
        manifest_files = {}
        for rel, content in files_bytes.items():
            target = root / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(content)
            manifest_files[rel] = hashlib.sha256(content).hexdigest()
        manifest = {
            'schema': self.suite.STDLIB_SCHEMA,
            'revision': 'deadbeef',
            'target': self.suite.TARGET,
            'profile': 'debug/test',
            'generated': {'a2r': {'status': 'not_run'}, 'a2c': {'status': 'not_run'}},
            'stdlib': {
                'spec_sha256': '0' * 64,
                'total_rows': 1,
                'ready_rows': 1,
                'error_rows': 0,
            },
            'files': manifest_files,
        }
        mpath = root / 'manifest.json'
        mbytes = json.dumps(manifest).encode('utf-8')
        mpath.write_bytes(mbytes)
        return mpath, hashlib.sha256(mbytes).hexdigest(), manifest

    def test_admit_bundle_accepts_valid_and_rejects_manifest_hash_drift(self):
        with tempfile.TemporaryDirectory() as td:
            bundle = Path(td)
            mpath, msha, _ = self._write_stdlib_bundle(bundle)
            admitted = self.suite.admit_bundle(bundle, 'deadbeef', msha)
            self.assertEqual(admitted['schema'], self.suite.STDLIB_SCHEMA)
            # (a) manifest SHA256 drift
            mpath.write_bytes(mpath.read_bytes() + b' ')
            with self.assertRaisesRegex(ValueError, 'manifest'):
                self.suite.admit_bundle(bundle, 'deadbeef', msha)

    def test_admit_bundle_rejects_missing_stdlib_artifact(self):
        with tempfile.TemporaryDirectory() as td:
            bundle = Path(td)
            mpath, _, manifest = self._write_stdlib_bundle(bundle)
            del manifest['files']['stdlib/case1-ac.elf']
            mbytes = json.dumps(manifest).encode('utf-8')
            mpath.write_bytes(mbytes)
            msha = hashlib.sha256(mbytes).hexdigest()
            with self.assertRaisesRegex(ValueError, 'missing artifact'):
                self.suite.admit_bundle(bundle, 'deadbeef', msha)

    def test_admit_bundle_rejects_wrong_target_and_non_elf_bytes(self):
        with tempfile.TemporaryDirectory() as td:
            bundle = Path(td)
            mpath, _, manifest = self._write_stdlib_bundle(bundle)
            # (c1) wrong target
            bad_target = copy.deepcopy(manifest)
            bad_target['target'] = 'x86_64-pc-windows-msvc'
            mbytes = json.dumps(bad_target).encode('utf-8')
            mpath.write_bytes(mbytes)
            with self.assertRaisesRegex(ValueError, 'revision/ABI/profile mismatch'):
                self.suite.admit_bundle(bundle, 'deadbeef', hashlib.sha256(mbytes).hexdigest())
            # (c2) non-ELF COFF/MZ bytes in stdlib ELF artifact
            coff_bytes = b'MZ' + b'\x00' * 128
            (bundle / 'stdlib/case1-ac.elf').write_bytes(coff_bytes)
            manifest['files']['stdlib/case1-ac.elf'] = hashlib.sha256(coff_bytes).hexdigest()
            mbytes = json.dumps(manifest).encode('utf-8')
            mpath.write_bytes(mbytes)
            with self.assertRaisesRegex(ValueError, 'not a little-endian ELF64 artifact'):
                self.suite.admit_bundle(bundle, 'deadbeef', hashlib.sha256(mbytes).hexdigest())

    def test_judge_stdlib_expect_rejects_mutated_oracle(self):
        # (d) mutated oracle expected value mismatch across AV, AC-Direct, A2R, A2PY
        ok, err = self.suite._judge_stdlib_expect({'value': 42}, 'av', 0, b'', b'', av_obj={'status': 'ok', 'value': 42})
        self.assertTrue(ok, err)
        ok, err = self.suite._judge_stdlib_expect({'value': 99}, 'av', 0, b'', b'', av_obj={'status': 'ok', 'value': 42})
        self.assertFalse(ok)
        self.assertIn('av value mismatch', err)
        ok, err = self.suite._judge_stdlib_expect({'value': 99}, 'ac-direct', 42, b'', b'')
        self.assertFalse(ok)
        self.assertIn('ac exit mismatch', err)
        ok, err = self.suite._judge_stdlib_expect({'value': 99}, 'a2r', 0, b'value:42\n', b'')
        self.assertFalse(ok)
        self.assertIn('a2r missing value:99', err)
        ok, err = self.suite._judge_stdlib_expect({'value': 99}, 'a2py', 0, b'value:42\n', b'')
        self.assertFalse(ok)
        self.assertIn('a2py', err)

    def test_admit_stdlib_plan_rejects_count_duplicate_status_and_summary_drift(self):
        with tempfile.TemporaryDirectory() as td:
            bundle = Path(td)
            _, _, manifest = self._write_stdlib_bundle(bundle)
            plan_path = bundle / 'stdlib-plan.json'
            original = json.loads(plan_path.read_text(encoding='utf-8'))

            with mock.patch.dict(manifest['stdlib'], {'total_rows': 2}):
                with self.assertRaisesRegex(ValueError, 'plan row count 1 .*total_rows 2'):
                    self.suite.admit_stdlib_plan(bundle, manifest)

            duplicated = copy.deepcopy(original)
            duplicated['rows'].append(copy.deepcopy(original['rows'][0]))
            plan_path.write_text(json.dumps(duplicated), encoding='utf-8')
            with mock.patch.dict(manifest['stdlib'], {'total_rows': 2}):
                with self.assertRaisesRegex(ValueError, 'duplicate stdlib plan row'):
                    self.suite.admit_stdlib_plan(bundle, manifest)

            status_drift = copy.deepcopy(original)
            status_drift['rows'][0]['status'] = 'error'
            plan_path.write_text(json.dumps(status_drift), encoding='utf-8')
            with self.assertRaisesRegex(ValueError, 'ready/error counts do not match'):
                self.suite.admit_stdlib_plan(bundle, manifest)

            plan_path.write_text(json.dumps(original), encoding='utf-8')
            without_summary = copy.deepcopy(manifest)
            del without_summary['stdlib']
            with self.assertRaisesRegex(ValueError, 'missing stdlib preparation summary'):
                self.suite.admit_stdlib_plan(bundle, without_summary)


if __name__ == '__main__':
    unittest.main()
