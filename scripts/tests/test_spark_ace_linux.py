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


if __name__ == '__main__':
    unittest.main()
