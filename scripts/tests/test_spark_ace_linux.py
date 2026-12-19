"""Small producer controls. No Cargo invocation or target process."""

import os
from pathlib import Path
import shlex
import struct
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import ace_linux_host as host
import prepare_ace_linux as producer


class HostTests(unittest.TestCase):
    def setUp(self):
        tree = tempfile.TemporaryDirectory(prefix='host tools ')
        self.addCleanup(tree.cleanup)
        self.root = Path(tree.name)
        self.zig = self.root / "zig's path"
        self.zig.touch()
        self.ld = self.root / 'ld'
        self.set_elf()

    def set_elf(self, machine=62, kind=3, interp=b'/lib64/ld-linux-x86-64.so.2\0'):
        data = bytearray(120)
        data[:7] = b'\x7fELF\x02\x01\x01'
        struct.pack_into('<HHIQQ', data, 16, kind, machine, 1, 42, 64)
        struct.pack_into('<HH', data, 54, 56, 1)
        struct.pack_into('<IIQQQQ', data, 64, 3, 0, 120, 0, 0, len(interp))
        self.ld.write_bytes(data + interp)

    def test_guest_linker_is_not_a_host_tool(self):
        self.assertEqual(host.check_linker(self.ld)['interpreter'], '/lib64/ld-linux-x86-64.so.2')
        for mutation in [dict(machine=183), dict(kind=1), dict(interp=b'/lib/ld-linux-aarch64.so.1\0')]:
            self.set_elf(**mutation)
            with self.assertRaises(ValueError):
                host.check_linker(self.ld)

    def test_descriptor_bound_to_spark_before_build(self):
        with patch.object(host, 'host_id', return_value=host.SPARK):
            with self.assertRaisesRegex(ValueError, 'spark-toolchain'):
                host.preflight(self.zig, self.ld, None)
        with patch.object(host, 'host_id', return_value=host.WINDOWS):
            with self.assertRaisesRegex(ValueError, 'spark-toolchain'):
                host.preflight(self.zig, self.ld, self.root / 'X1')

    def test_missing_musl_std(self):
        with patch.object(host, 'command', return_value=str(self.root)):
            (self.root / 'libcore-aa.rlib').touch()
            with self.assertRaisesRegex(ValueError, 'musl std'):
                host.require_std(host.TARGET)
            (self.root / 'libstd-aa.rlib').touch()
            self.assertEqual(host.require_std(host.TARGET), self.root)

    def test_env_not_inherited(self):
        for key in ('RUSTFLAGS', 'CC', 'AR', 'PYO3_CONFIG_FILE', 'CARGO_BUILD_TARGET',
                    'CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER', 'CARGO_ENCODED_RUSTFLAGS'):
            with self.assertRaisesRegex(ValueError, key):
                host.check_environment({key: 'poison'})

    @unittest.skipUnless(os.name == 'posix', 'POSIX wrappers')
    def test_space_and_quote_paths_and_target_identity(self):
        musl, m = producer.cross_env(self.zig, self.root)
        gnu, g = producer.cross_gnu_env(self.zig, self.root)
        for cc, expected, env, target in [(musl, 'x86_64-linux-musl', m, 'musl'),
                                          (gnu, 'x86_64-linux-gnu.2.38', g, 'gnu')]:
            self.assertTrue(os.access(cc, os.X_OK))
            self.assertEqual(shlex.split(cc.read_text().splitlines()[1]),
                             ['exec', str(self.zig), 'cc', '-target', expected, '$@'])
            self.assertTrue(cc.read_text().endswith(' "$@"\n'))
            self.assertEqual(env['CC_x86_64_unknown_linux_' + target], str(cc))
            self.assertNotIn('.2.42', cc.read_text())
        self.assertNotIn('CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS', g)
        self.assertIn('link-self-contained=no', m['CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS'])
        self.assertNotEqual(musl, gnu)
        env = host.host_link_env(self.zig, self.root)
        self.assertEqual(shlex.split(Path(env['ACE_LINUX_ELF_LINKER']).read_text().splitlines()[1]),
                         ['exec', str(self.zig), '-flavor', 'ld', '$@'])

    def test_dirty_source_and_reused_output_stop_before_tools(self):
        out = self.root / 'bundle'
        with patch.object(producer.subprocess, 'check_output', return_value=b' M src'):
            with self.assertRaisesRegex(ValueError, 'clean'):
                producer.prepare(out, self.zig, self.ld)
        self.assertFalse(out.exists())
        work = self.root / 'bundle-preparation'
        work.mkdir()
        (work / 'marker').write_text('old')
        with patch.object(producer.subprocess, 'check_output', return_value=b''):
            with self.assertRaisesRegex(ValueError, 'already exists'):
                producer.prepare(out, self.zig, self.ld)
        self.assertFalse(out.exists())
        self.assertEqual((work / 'marker').read_text(), 'old')

    def test_selector_is_not_ambiguous(self):
        for args in [dict(language_cases=['a'], language_modules=['b']),
                     dict(language_cases=[]), dict(language_modules=['b', 'b'])]:
            with self.assertRaisesRegex(ValueError, 'selection'):
                producer.prepare(self.root / 'out', self.zig, self.ld, **args)

    def test_generated_crate_lock_is_stable_and_output_is_explicit(self):
        from unittest.mock import Mock
        prep = producer.Preparation(self.root)
        prep.checked = Mock()
        lock = self.root / 'Cargo.lock'
        lock.write_text('frozen')
        for target in (host.GNU, host.TARGET):
            producer.build_provider(prep, self.root, target, {})
            args = prep.checked.call_args.args[0]
            self.assertIn('--locked', args)
            self.assertIn('--offline', args)
            self.assertEqual(args[args.index('--target-dir') + 1], self.root / 'target')
        self.assertEqual(prep.checked.call_count, 3)
        lock.write_text('drift')
        with self.assertRaisesRegex(ValueError, 'lock changed'):
            producer.build_provider(prep, self.root, host.TARGET, {})

    def test_locked_python_cache_rejects_wrong_version_and_corruption(self):
        with patch.object(producer, 'ROOT', self.root), patch.dict(os.environ, {'CARGO_HOME': str(self.root)}):
            src = self.root / 'registry' / 'src' / 'mirror' / 'pyo3-0.29.3'
            src.mkdir(parents=True)
            (src / 'Cargo.toml').touch()
            archive = self.root / 'registry' / 'cache' / 'mirror' / (src.name + '.crate')
            archive.parent.mkdir(parents=True)
            archive.write_bytes(b'known')
            digest = host.sha256(archive)
            definition = '[[package]]\nname="pyo3"\nversion="0.29.3"\nchecksum="' + digest + '"'
            lock = self.root / 'Cargo.lock'
            lock.write_text(definition.replace('0.29.3', '0.29.2'))
            with self.assertRaisesRegex(ValueError, '0.29.2'):
                producer.locked_pyo3()
            lock.write_text(definition)
            self.assertEqual(producer.locked_pyo3(), src)
            archive.write_bytes(b'changed')
            with self.assertRaisesRegex(ValueError, 'checksum'):
                producer.locked_pyo3()

    def test_stdlib_reconstruction_and_oracles(self):
        from ace_linux_inputs import build_stdlib_inputs, digest
        data = build_stdlib_inputs()
        self.assertEqual(digest(data), 'cd4ec853d660ba05c689060661f06b64efa758c0c860b205fb700f2c7bc7540a')
        cases = data['cases']
        self.assertEqual(sum(len(case['backends']) for case in cases), 17)
        self.assertEqual(cases[0]['expect'], {'value': 1111511})
        self.assertIn('p/missing/', cases[3]['source'])
        self.assertEqual(cases[4]['peer']['kind'], 'http_canned')

    def test_structured_build_error_cannot_publish_a_successful_case(self):
        check = {'case': 'ac-consumer', 'check': 'ac-direct', 'backend': 'ac-direct',
                 'state': 'RUN', 'expect': {'completion': {'kind': 'success'}},
                 'prepared': {'status': 'build_error', 'code': 'mn.foreign.platform'}}
        with self.assertRaisesRegex(ValueError, 'ac-consumer/ac-direct.*mn.foreign.platform'):
            producer.verify_language_preparation([check])
        check.update(backend='a2r', check='a2r')
        check['prepared'].update(stage='lowering', detail='a2x.lowering')
        check['expect']['completion'] = {'kind': 'error', 'stage': 'backend', 'code': 'a2x.lowering'}
        producer.verify_language_preparation([check])
        check['prepared']['stage'] = 'link'
        with self.assertRaisesRegex(ValueError, 'ac-consumer/a2r'):
            producer.verify_language_preparation([check])

    def test_c_provider_rejects_disagreement_between_header_and_manual(self):
        import base64
        import json
        from ace_linux_suite import _check_linux_c_contract
        target = 'x86_64-unknown-linux-gnu'
        header = f'// auto-ffi-c provider parity1093_c/1 target={target}\n'
        manual = dict(provider='parity1093_c', target=target, callconv='sysv64')

        def verify():
            _check_linux_c_contract(dict(provider='parity1093_c',
                source_b64=base64.b64encode(header.encode()).decode(),
                manifest_b64=base64.b64encode(json.dumps(manual).encode()).decode()))

        verify()
        manual['callconv'] = 'windows-x64'
        with self.assertRaisesRegex(ValueError, 'SysV'):
            verify()
        manual['callconv'] = 'sysv64'
        header = header.replace(target, 'x86_64-pc-windows-msvc')
        with self.assertRaisesRegex(ValueError, 'SysV'):
            verify()


if __name__ == '__main__':
    unittest.main()
