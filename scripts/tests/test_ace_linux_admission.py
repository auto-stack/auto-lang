"""Linux bundle admission and observable oracle controls, independent of any compiler."""
import hashlib
import json
from pathlib import Path
import socket
import struct
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import ace_linux_suite as suite


class LinuxAdmission(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()

    def test_paths_and_duplicate_manifest_keys(self):
        self.assertEqual(suite._relative_parts('stdlib/a b.elf'), ['stdlib', 'a b.elf'])
        for name in ('/bin', '../app', 'stdlib/./app', 'providers//app', 'd:/bin', r'a\b'):
            with self.subTest(name=name), self.assertRaises(ValueError):
                suite._relative_parts(name)
        doc = self.root / 'manifest.json'
        doc.write_text('{"files":{"dup":"a","dup":"b"}}', encoding='utf-8')
        with self.assertRaisesRegex(ValueError, 'duplicate JSON field'):
            suite.admit_bundle(self.root, 'revision', suite.sha256(doc))

    def test_language_duplicate_expected_cell_and_summary_drift(self):
        plan = {'schema': 'ace-linux-language-plan/1', 'expected_cells': [['one', 'av', 'av']],
                'rows': [{'case': 'one', 'check': 'av', 'backend': 'av', 'state': 'RUN',
                          'source_text': '1', 'source_sha256': hashlib.sha256(b'1').hexdigest()}]}
        summary = {'selected_checks': 1, 'active_checks': 1, 'skipped_checks': 0}

        def check():
            (self.root / suite.LANGUAGE_PLAN).write_text(json.dumps(plan), encoding='utf-8')
            return suite.admit_language_plan(self.root, {'files': {}, 'language_corpus': summary})

        self.assertEqual(check(), plan)
        summary['active_checks'] = True
        with self.assertRaisesRegex(ValueError, 'summary mismatch'):
            check()
        summary['active_checks'] = 1
        plan['expected_cells'] *= 2
        with self.assertRaisesRegex(ValueError, 'duplicate expected cell'):
            check()

    def test_provider_identity_is_bound_to_the_declared_library(self):
        filename = 'providers/py/py.descriptor.json'
        path = self.root / filename
        path.parent.mkdir(parents=True)
        desc = {'provider': 'py', 'dll': 'libpy_bridge.so', 'artifact_sha256': 'a' * 64}
        path.write_text(json.dumps(desc), encoding='utf-8')
        library = 'providers/py/out/libpy_bridge.so'
        files = {filename: suite.sha256(path), library: 'a' * 64, suite.AV_WORKER_GNU_BINARY: 'b' * 64}
        suite._check_provider(self.root, files, 'py')
        files[library] = 'c' * 64
        with self.assertRaisesRegex(ValueError, 'identity mismatch'):
            suite._check_provider(self.root, files, 'py')
        del files[suite.AV_WORKER_GNU_BINARY]
        with self.assertRaisesRegex(ValueError, 'missing provider artifact'):
            suite._check_provider(self.root, files, 'py')

    def test_gnu_loader_dependencies_and_symbol_versions(self):
        worker = self.root / suite.AV_WORKER_GNU_BINARY
        library = self.root / 'libdemo.so'

        def sample(path, *, interp=True, version=b'GLIBC_2.38', libc=b'libc.so.6'):
            # The virtual base deliberately differs from the file offset.
            data = bytearray(1024)
            base = 0x400000
            data[:7] = b'\x7fELF\x02\x01\x01'
            struct.pack_into('<HHIQQ', data, 16, 3, 62, 1, base + 64, 64)
            struct.pack_into('<HH', data, 54, 56, 3 if interp else 2)
            struct.pack_into('<II6Q', data, 64, 1, 5, 0, base, 0, 1024, 1024, 8)
            struct.pack_into('<II6Q', data, 120, 2, 4, 320, base + 320, 0, 112, 112, 8)
            if interp:
                loader = b'/lib64/ld-linux-x86-64.so.2\0'
                struct.pack_into('<II6Q', data, 176, 3, 4, 256, base + 256, 0, len(loader), len(loader), 1)
                data[256:256 + len(loader)] = loader
            table = b'\0' + libc + b'\0ld-linux-x86-64.so.2\0' + version + b'\0'
            data[512:512 + len(table)] = table
            second = len(libc) + 2
            for i, (tag, value) in enumerate([(1, 1), (1, second), (5, base + 512), (10, len(table)),
                                              (0x6ffffffe, base + 768), (0x6fffffff, 2), (0, 0)]):
                struct.pack_into('<QQ', data, 320 + i * 16, tag, value)
            for i, file in enumerate([1, second]):
                struct.pack_into('<HHIII', data, 768 + 16 * i, 1, 1, file, 32, 16 if i == 0 else 0)
                struct.pack_into('<IHHII', data, 800 + 16 * i, 0, 0, i + 2, table.index(version), 0)
            path.write_bytes(data)

        sample(worker)
        self.assertEqual(suite.check_gnu_elf(worker)['interpreter'], '/lib64/ld-linux-x86-64.so.2')
        sample(library, interp=False)
        self.assertEqual(suite.check_gnu_elf(library)['glibc_versions'], ['GLIBC_2.38'])
        for path, options, reason in [(worker, {'interp': False}, 'interpreter'),
                                      (library, {}, 'interpreter'),
                                      (worker, {'libc': b'libwrong.so'}, 'DT_NEEDED'),
                                      (worker, {'version': b'GLIBC_2.42'}, 'exceeds')]:
            with self.subTest(options=options):
                sample(path, **options)
                with self.assertRaisesRegex(ValueError, reason):
                    suite.check_gnu_elf(path)

    def test_python_provider_requires_matching_target_soabi(self):
        cfg = {'LDLIBRARY': 'libpython3.14.so', 'LIBDIR': str(self.root),
               'SOABI': 'cpython-314-x86_64-linux-gnu'}
        with mock.patch('sysconfig.get_config_var', side_effect=cfg.get), mock.patch('sys.version_info', (3, 14)):
            with self.assertRaisesRegex(ValueError, 'CPython 3.14'):
                suite._check_python_abi()
            (self.root / cfg['LDLIBRARY']).touch()
            suite._check_python_abi()
            for soabi in ('cpython-313-x86_64-linux-gnu', 'cpython-314-aarch64-linux-gnu'):
                cfg['SOABI'] = soabi
                with self.assertRaisesRegex(ValueError, 'SOABI'):
                    suite._check_python_abi()

    def test_diagnostic_message_variants(self):
        for message in ({'kind': 'exact', 'text': 'bad'}, {'kind': 'contains', 'text': 'ad'},
                        {'exact': 'bad'}, {'contains': 'ad'}):
            with self.subTest(message=message):
                self.assertFalse(suite._check_diagnostic_oracle({'message': message}, 'run', 'x', 'bad'))
                self.assertTrue(suite._check_diagnostic_oracle({'message': message}, 'run', 'x', 'ok'))

    def test_worker_step_count_trace_payload_and_raw_response(self):
        step = {'outcome': 'success', 'trace': ['a', 'b'], 'channel': 'unit'}
        steps = [step]
        row = {'case': 'one', 'check': 'av', 'source_text': '', 'recipe': 'probe',
               'virtual_path': 'app.at', 'entry': 'entry', 'caps': [],
               'expect': {'exit': None, 'completion': {'kind': 'success'},
                          'av_channel': 'unit', 'trace': {'text': 'ab'}}}

        def worker(*args, input_bytes):
            req = json.loads(input_bytes)
            reply = {'schema': 'avworker/1', 'nonce': req['nonce'], 'request_hash': req['request_hash'],
                     'ok': {'recipe': 'probe', 'av_core_version': 'av.closures/1', 'steps': steps}}
            return 0, json.dumps(reply).encode(), b'', 0

        def run():
            return suite.judge_language_av(row, self.root, self.root, self.root, {}, 'one')

        with mock.patch.object(suite, 'invoke', side_effect=worker):
            good = run()
            self.assertEqual(good['result'], 'PASS')
            self.assertEqual(good['request']['nonce'], good['response']['nonce'])
            steps.append(step)
            self.assertEqual(run()['result'], 'FAIL')
            steps.pop()
            step['value'] = 0
            self.assertEqual(run()['result'], 'FAIL')
            del step['value']
            step['trace'].reverse()
            self.assertEqual(run()['result'], 'FAIL')

    def test_exact_scalar_and_worker_exit(self):
        judge = suite._judge_stdlib_expect
        for backend in ('a2py', 'a2r'):
            with self.subTest(backend=backend):
                self.assertTrue(judge({'value': 42}, backend, 0, b'value:42\n', b'')[0])
                self.assertFalse(judge({'value': 42}, backend, 0, b'value:420\n', b'')[0])
                self.assertFalse(judge({'value': 42}, backend, 1, b'value:42\n', b'')[0])
        av = {'status': 'ok', 'value': 42}
        self.assertFalse(judge({'value': 42}, 'av', -11, b'', b'', av)[0])

    def test_missing_peer_and_silent_client(self):
        source = 'AUTO_TEST_PORT'
        row = {'id': 'demo', 'bucket': 'network', 'status': 'ready', 'backend': 'ac-direct',
               'source_text': source, 'source_sha256': hashlib.sha256(source.encode()).hexdigest(),
               'artifact': 'stdlib/demo.elf', 'expect': {'value': 42}}
        plan = {'schema': 'ace-linux-stdlib-plan/1', 'rows': [row]}
        manifest = {'files': {}, 'stdlib': {'total_rows': 1, 'ready_rows': 1, 'error_rows': 0}}
        (self.root / suite.STDLIB_PLAN).write_text(json.dumps(plan), encoding='utf-8')
        with self.assertRaisesRegex(ValueError, 'missing stdlib peer'):
            suite.admit_stdlib_plan(self.root, manifest)
        row['peer'] = {'kind': 'http_canned'}
        with mock.patch.object(suite, 'admit_stdlib_plan', return_value=plan), \
                mock.patch.object(suite, 'invoke', return_value=(42, b'', b'', 0)):
            result = suite.run_stdlib(self.root, self.root, self.root, {}, manifest)['results'][0]
        self.assertEqual(result['peer']['connections'], 0)
        self.assertEqual(result['result'], 'FAIL')

    def test_http_observation_requires_real_get(self):
        for method in ('POST', 'GET'):
            port, stop = suite._start_loopback_peer({'kind': 'http_canned', 'body': 'ok'})
            line = f'{method} /hello HTTP/1.1'
            try:
                with socket.create_connection(('127.0.0.1', port), timeout=3) as client:
                    client.sendall((line + '\r\nHost: localhost\r\n\r\n').encode())
                    with client.makefile('rb') as reply:
                        self.assertTrue(reply.read().endswith(b'\r\n\r\nok'))
            finally:
                evidence = stop()
            self.assertEqual(evidence['requests'], [{'request_line': line, 'body': 'ok', 'status': '200 OK'}])
            self.assertEqual(suite._peer_failure(evidence) is None, method == 'GET')
