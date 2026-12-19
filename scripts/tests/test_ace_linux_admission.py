"""Linux bundle admission and observable oracle controls, independent of any compiler."""
import hashlib
import json
from pathlib import Path
import socket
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
