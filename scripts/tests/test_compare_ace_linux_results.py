"""Offline comparator controls. Only synthetic local JSON and byte streams."""
import base64
import copy
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import compare_ace_linux_results as compare
from compare_ace_linux_results import inputs, suite


REVISION = 'b' * 40
HASH = 'a' * 64


def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(inputs.canonical(data))
    return suite.sha256(path)


def emit(directory, tag, out, err=b''):
    (directory / f'{tag}.stdout').write_bytes(out)
    (directory / f'{tag}.stderr').write_bytes(err)


class ReceiptControls(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.index = self.root / 'H4.json'
        self.language = self.root / 'inputs.json'
        self.spec = self.root / 'spec.json'
        self.doc = {'schema': inputs.SCHEMA, 'revision': REVISION, 'lock_sha256': HASH,
                    'suite_sha256': HASH, 'semantic_sha256': inputs.SEMANTIC_SHA256}
        self.doc['input_sha256'] = inputs.digest(self.doc)
        write(self.language, self.doc)
        case = {'id': 'count', 'bucket': 'core', 'source': 'fn main() int { return 14 }\n',
                'backends': ['av', 'a2r'], 'expect': {'value': 14}}
        self.spec_sha = write(self.spec, {'cases': [case]})
        self.plan = compare.stdlib_rows({'cases': [case]})
        self.plan[1]['artifact'] = 'stdlib/count.elf'
        self.receipts = [self.producer(p) for p in ('W', 'S')]

    def producer(self, producer):
        folder = self.root / producer
        plan_hash = write(folder / suite.STDLIB_PLAN,
                          {'schema': 'ace-linux-stdlib-plan/1', 'rows': self.plan})
        files = {k: HASH for k in (*suite.BINARIES, suite.REPL_BINARY, *suite.HELLO_FILES,
                                   suite.CONFIG, 'ace_linux_suite.py', 'linux-text.o',
                                   'hello-a2r.elf', 'hello-a2c.elf', self.plan[1]['artifact'])}
        host = 'x86_64-pc-windows-msvc' if producer == 'W' else 'aarch64-unknown-linux-gnu'
        manifest = {'schema': suite.STDLIB_SCHEMA, 'revision': REVISION, 'lock_sha256': HASH,
                    'target': suite.TARGET, 'profile': 'debug/test', 'tests': compare.expected_tests(),
                    'tools': {'host': host, 'elf_linker': {'sha256': HASH}, 'provider_locks': {}},
                    'generated': {r: {'status': 'ready'} for r in compare.ROUTES},
                    'files': {**files, suite.STDLIB_PLAN: plan_hash},
                    'stdlib': {'total_rows': 2, 'ready_rows': 2, 'error_rows': 0, 'spec_sha256': self.spec_sha}}
        mh = write(folder / 'manifest.json', manifest)
        rows = [{**{k: x[k] for k in ('id', 'bucket', 'source_sha256', 'backend')},
                 'result': 'PASS', 'exit': 0} for x in self.plan]
        rows[0]['av_obj'] = {'status': 'ok', 'kind': 'success', 'value': 14}
        result = {'revision': REVISION, 'target': suite.TARGET, 'manifest_sha256': mh,
                  'stage': 'stdlib', 'work_leftovers': [], 'passed': True,
                  'host': {'architecture': 'x86_64', 'system': 'Linux', 'os_release': 'test', 'kernel': '6.18'},
                  'stdlib': {'counts': {'total': 2, 'PASS': 2, 'FAIL': 0}, 'results': rows}}
        rh = write(folder / 'run/result.json', result)
        emit(folder / 'run', 'std-000-count-av', b'')
        emit(folder / 'run', 'std-001-count-a2r', b'value:14\n')
        return {'producer': producer, 'generation': 'vm1', 'batch': 'stdlib', 'stage': 'stdlib',
                'input_sha256': self.spec_sha, 'round': 1, 'exit': 0,
                'manifest': f'{producer}/manifest.json', 'manifest_sha256': mh,
                'result': f'{producer}/run/result.json', 'result_sha256': rh}

    def audit(self, receipts=None, **options):
        write(self.index, {'generation': 'vm1', 'revision': REVISION,
                           'receipts': self.receipts if receipts is None else receipts})
        return compare.audit(self.index, self.language, self.spec, **(options or {'pair': 'stdlib/stdlib'}))

    def test_single_pair_and_full_scope(self):
        self.assertTrue(self.audit()['passed'])
        self.assertEqual(len(self.audit(self.receipts[:1], single='W/stdlib/stdlib')['verified']), 1)
        with self.assertRaisesRegex(ValueError, 'external index'):
            compare.audit(self.index, self.language, self.spec)
        with self.assertRaisesRegex(ValueError, 'missing receipts'):
            compare.audit(self.index, self.language, self.spec, index_sha256=suite.sha256(self.index),
                          language_sha256=suite.sha256(self.language), stdlib_sha256=self.spec_sha)
        with self.assertRaisesRegex(ValueError, 'missing receipts'):
            self.audit(self.receipts[:1])
        with self.assertRaisesRegex(ValueError, 'duplicate round'):
            self.audit(self.receipts + self.receipts[:1])

    def test_full_requires_both_independent_input_digests(self):
        self.audit()
        options = {'index_sha256': suite.sha256(self.index), 'language_sha256': suite.sha256(self.language),
                   'stdlib_sha256': self.spec_sha}
        for key in ('language_sha256', 'stdlib_sha256'):
            for digest in (None, 'c' * 64):
                with self.subTest(key=key, digest=digest), self.assertRaisesRegex(ValueError, 'SHA-256'):
                    compare.audit(self.index, self.language, self.spec, **{**options, key: digest})

    def test_full_checks_the_actual_vm_and_independent_raw_streams(self):
        entry = self.receipts[0]
        path = self.root / entry['result']
        result = compare.read(path)
        generation = '/nix/store/guest-generation'
        entry['generation'] = generation

        def verify():
            entry['result_sha256'] = write(path, result)
            compare.receipt_identity(self.root, entry, self.doc, generation, self.spec_sha, full=True)

        with self.assertRaisesRegex(ValueError, 'actual VM generation'):
            verify()
        result['host']['generation'] = generation
        with self.assertRaisesRegex(ValueError, 'raw streams'):
            verify()
        entry['streams_sha256'] = compare.streams_sha256(path.parent)
        verify()
        (path.parent / 'std-000-count-av.stderr').write_bytes(b'unexpected')
        with self.assertRaisesRegex(ValueError, 'raw streams digest'):
            verify()

    def test_pair_rejects_tool_lock_and_linker_drift(self):
        entry = self.receipts[0]
        mp, rp = self.root / entry['manifest'], self.root / entry['result']
        original, result = compare.read(mp), compare.read(rp)
        for mutation in ('dirty preparation', 'packaged linker', 'VM linker', 'provider locks'):
            manifest = copy.deepcopy(original)
            tools = manifest['tools']
            if mutation == 'dirty preparation':
                tools['allow_dirty'] = True
            elif mutation == 'provider locks':
                tools['provider_locks']['py-bridge-crate'] = HASH
            else:
                tools['elf_linker']['sha256'] = 'c' * 64
                if mutation == 'VM linker':
                    manifest['files']['elf-linker'] = 'c' * 64
            result['manifest_sha256'] = entry['manifest_sha256'] = write(mp, manifest)
            entry['result_sha256'] = write(rp, result)
            with self.subTest(mutation=mutation), self.assertRaisesRegex(ValueError, mutation):
                self.audit()

    def test_public_reuse_is_per_producer_and_includes_stdlib(self):
        baseline = {('W', 'lang-01', stage): stage for stage in compare.COMMON}
        for batch in ('lang-02', 'stdlib'):
            common = {('W', 'lang-01'): HASH, ('W', batch): HASH}
            effective = compare.common_observations(common, baseline)
            self.assertEqual(effective['W', batch, 'hello'], 'hello')
            common['W', batch] = 'c' * 64
            with self.assertRaisesRegex(ValueError, 'common inputs changed'):
                compare.common_observations(common, baseline)
            actual = {('W', batch, stage): stage + '-actual' for stage in compare.COMMON}
            self.assertEqual(compare.common_observations(common, {**baseline, **actual})['W', batch, 'hello'],
                             'hello-actual')

    def test_matching_unexpected_streams_are_still_rejected(self):
        for receipt in self.receipts:
            folder = (self.root / receipt['result']).parent
            emit(folder, 'std-000-count-av', b'bad')
        with self.assertRaisesRegex(ValueError, 'unexpected stdlib stdout'):
            self.audit()

    def test_anchored_inputs_receipts_and_generation(self):
        for key, value in [('input_sha256', HASH), ('result_sha256', HASH), ('manifest_sha256', HASH),
                           ('generation', 'vm2'), ('batch', 'lang-01'), ('exit', False),
                           ('manifest_sha256', None), ('result_sha256', None),
                           ('result', '../result.json'), ('round', 2)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.audit([{**self.receipts[0], key: value}, self.receipts[1]])
        with self.assertRaisesRegex(ValueError, 'SHA-256'):
            self.audit(pair='stdlib/stdlib', index_sha256=HASH)
        write(self.spec, {'cases': []})
        with self.assertRaisesRegex(ValueError, 'input_sha256'):
            self.audit()

    def test_even_identical_bad_receipts_are_refused(self):
        good = [compare.read(self.root / r['result']) for r in self.receipts]
        for mutation in ('zero', 'drop', 'duplicate', 'swap', 'count', 'av', 'leftovers', 'fail'):
            for r, original in zip(self.receipts, good):
                result = copy.deepcopy(original)
                rows = result['stdlib']['results']
                if mutation == 'zero':
                    rows.clear()
                elif mutation == 'drop':
                    rows.pop()
                elif mutation == 'duplicate':
                    rows[1] = rows[0]
                elif mutation == 'swap':
                    rows[0]['id'] = 'unrequested'
                elif mutation == 'count':
                    result['stdlib']['counts']['PASS'] = 1
                elif mutation == 'av':
                    rows[0]['av_obj']['value'] = 15
                elif mutation == 'leftovers':
                    result['work_leftovers'] = ['orphan']
                else:
                    rows[1]['result'] = 'FAIL'
                r['result_sha256'] = write(self.root / r['result'], result)
            with self.subTest(mutation=mutation), self.assertRaises(ValueError):
                self.audit()

    def test_wrong_prefix_raw_output_and_missing_files(self):
        directory = self.root / 'W/run'
        path = directory / 'std-001-count-a2r.stdout'
        digest = compare.streams_sha256(directory)
        path.write_bytes(b'value:140\n')
        with self.assertRaisesRegex(ValueError, 'stdlib stdout'):
            self.audit()
        self.receipts[0]['streams_sha256'] = digest
        with self.assertRaisesRegex(ValueError, 'raw streams digest'):
            self.audit()
        path.unlink()
        del self.receipts[0]['streams_sha256']
        with self.assertRaisesRegex(ValueError, 'stdout'):
            self.audit()

    def test_replay_keeps_the_failed_round_bound(self):
        w, s = self.receipts
        bad = {**compare.read(self.root / w['result']), 'passed': False}
        with self.assertRaisesRegex(ValueError, 'no evidence for failed attempt'):
            compare.verify_replay('stdlib', bad, {'exit': 1}, self.doc, compare.read(self.spec))
        bad['stdlib']['results'][1].update(result='FAIL', exit=1, detail='program exit 1')
        bad['stdlib']['counts'].update(PASS=1, FAIL=1)
        first = {**w, 'exit': 1, 'result': 'W/first/result.json'}
        first['result_sha256'] = write(self.root / first['result'], bad)
        retry = {**w, 'round': 2, 'previous_result_sha256': first['result_sha256'], 'reason': 'warm replay'}
        report = self.audit([retry, s, first])
        self.assertEqual(report['replays'][0]['first'], first['result_sha256'])
        self.assertEqual(report['replays'][0]['failures'][0]['cell'], ('count', 'a2r'))
        inconsistent = copy.deepcopy(bad)
        inconsistent['stdlib']['counts']['FAIL'] = 0
        with self.assertRaisesRegex(ValueError, 'first failure counts'):
            compare.verify_replay('stdlib', inconsistent, first, self.doc, compare.read(self.spec))
        with self.assertRaisesRegex(ValueError, 'predecessor'):
            self.audit([first, {**retry, 'previous_result_sha256': HASH}, s])
        with self.assertRaisesRegex(ValueError, 'reason'):
            self.audit([first, {**retry, 'reason': ''}, s])

    def test_http_peer_requires_real_get(self):
        peer = {'kind': 'http_canned', 'status': '200 OK', 'body': 'hello'}
        case = {**self.plan[0], 'peer': peer}
        request = {'request_line': 'GET / HTTP/1.1', 'body': 'hello', 'status': '200 OK'}
        result = compare.read(self.root / self.receipts[0]['result'])['stdlib']['results'][0]
        result['peer'] = {'connections': 1, 'kind': 'http_canned', 'requests': [request]}
        compare.stdlib_cell(case, result, self.root / 'W/run', 0)
        result['peer']['error'] = 'broken pipe'
        with self.assertRaisesRegex(ValueError, 'peer error'):
            compare.stdlib_cell(case, result, self.root / 'W/run', 0)
        del result['peer']['error']
        request['request_line'] = 'POST / HTTP/1.1'
        with self.assertRaisesRegex(ValueError, 'requests'):
            compare.stdlib_cell(case, result, self.root / 'W/run', 0)


class LanguageObservations(unittest.TestCase):
    def test_a2r_absent_success_output_and_signal(self):
        plan = {'recipe': 'a2r', 'state': 'RUN', 'backend': 'a2r', 'source_sha256': HASH,
                'origin_source_sha256': HASH, 'oracle_sha256': HASH,
                'prepared': {'status': 'ready', 'artifact': 'program.elf'},
                'expect': {'completion': {'kind': 'success'}, 'exit': None, 'stdout': None}}
        obs = {**plan, 'platform': suite.TARGET, 'artifact': 'program.elf', 'result': 'PASS',
               'exit': 0, 'stdout_bytes': 0, 'stderr_bytes': 0, 'mismatches': []}
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            emit(out, 'lang-000-a2r', b'')
            compare.language_cell(plan, obs, out, 0)
            plan['expect']['completion'] = {'kind': 'error', 'stage': 'run', 'code': 'a2x.program-exit'}
            for rc in (-11, True, 256):
                with self.subTest(rc=rc), self.assertRaisesRegex(ValueError, 'A2R program exit'):
                    compare.language_cell(plan, {**obs, 'exit': rc}, out, 0)

    def test_bound_primary_capture_diagnosis(self):
        d = {'schema': 'mn.source-diagnostic/1', 'source_sha256': HASH, 'primary': 0,
             'causes': [{'stage': 'verify', 'code': 'mn.unsupported.capture', 'message': 'captured value'}]}
        row = {'backend': 'ac-direct', 'source_sha256': HASH,
               'expect': {'completion': {'kind': 'error', 'stage': 'typecheck', 'code': 'mn.unsupported.capture',
                                         'message': {'kind': 'contains', 'text': 'value'}}},
               'prepared': {'status': 'diagnosed', 'source_error': d}}
        observed = {'outcome': 'diagnosed'}
        compare.prepared_failure(row, observed)
        for field, value in [('primary', -1), ('source_sha256', '0' * 64)]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                compare.prepared_failure({**row, 'prepared': {'status': 'diagnosed',
                                         'source_error': {**d, field: value}}}, observed)
        d['causes'][0]['stage'] = 'typecheck'
        with self.assertRaisesRegex(ValueError, 'capture stage'):
            compare.prepared_failure(row, observed)
        d['causes'][0].update(stage='verify', message='different')
        with self.assertRaisesRegex(ValueError, 'message'):
            compare.prepared_failure(row, observed)

    def test_native_frames_require_link_nonce_and_exit(self):
        seed = bytes.fromhex(compare.stream_hash(b'plan1181|overflow|0'))
        nonce = f"{int.from_bytes(seed[:8], 'little') | (1 << 63):016x}"
        trap = 'mn.trap.add-overflow'
        plan = {'case': 'overflow', 'prepared': {'lang_nonce_hex': nonce, 'lang_error': False,
                'arm': 'scalar', 'target': 'x86_64-unknown-linux-gnu', 'abi': 'sysv-x64/priv-i32-bool-v1'},
                'expect': {'completion': {'kind': 'error', 'stage': 'run', 'code': trap}}}
        observed = {'posix_exit': 70, 'exit': 70, 'arm': 'scalar', 'trap': trap, 'result_channel': None}
        raw = f'MN-LANG-TRAP {nonce} {trap}\n'.encode()
        compare.native_result(plan, observed, b'', b'', raw, 0)
        for rc, data in [(69, raw), (70, raw + raw), (70, raw.replace(nonce.encode(), b'0' * 16))]:
            with self.subTest(rc=rc), self.assertRaises(ValueError):
                compare.native_result(plan, {**observed, 'posix_exit': rc, 'exit': rc}, b'', b'', data, 0)

    def test_av_observations_are_rechecked(self):
        source = 'fn main() int { return 42 }'
        req = {'source_b64': base64.b64encode(source.encode()).decode(), 'source_path': 'main.at',
               'recipe': 'ac-av/language-source-run-v1', 'nonce': HASH, 'steps': [{'op': 'run'}],
               'entry': 'main', 'caps': []}
        req['request_hash'] = inputs.digest(req)
        console = {'schema': 'av.console-capture/1', 'mir_lowering': '11', 'stdout_present': True,
                   'stderr_present': True, 'stdout_truncated': False, 'stderr_truncated': False,
                   'stdout_b64': '', 'stderr_b64': ''}
        step = {'op': 'run', 'source_hash': '5314a70fc0565072', 'console': console,
                'outcome': 'success', 'value': 42, 'channel': 'value', 'trap': None, 'trace': list('aba')}
        resp = {'schema': 'avworker/1', 'request_hash': req['request_hash'], 'nonce': HASH,
                'ok': {'recipe': req['recipe'], 'av_core_version': 'av.closures/1',
                       'worker_version': 'avworker/1.0', 'steps': [step]}}
        plan = {'virtual_path': 'main.at', 'source_text': source, 'recipe': req['recipe'], 'caps': [],
                'entry': 'main', 'expect': {'completion': {'kind': 'success'}, 'stdout': None,
                                           'stderr': None, 'exit': 42, 'trace': {'text': 'aba'}}}
        result = {**step, 'request': req, 'response': resp, 'exit': 0}
        compare.av_result(plan, result, b'', b'')
        with self.assertRaisesRegex(ValueError, 'console'):
            compare.av_result(plan, result, b'x', b'')
        for obj, field, bad in ((resp['ok'], 'worker_version', 'wrong'), (step, 'op', 'check'),
                                (step, 'source_hash', '0' * 16), (step, 'console', None),
                                (console, 'stdout_present', False), (console, 'stderr_truncated', True),
                                (console, 'stdout_b64', '===='), (console, 'mir_lowering', '10')):
            old = obj[field]
            obj[field] = bad
            with self.subTest(field=field), self.assertRaises(ValueError):
                compare.av_result(plan, result, b'', b'')
            obj[field] = old
        step['trace'] = list('abb')
        with self.assertRaisesRegex(ValueError, 'trace'):
            compare.av_result(plan, result, b'', b'')
        resp['nonce'] = '0' * 64
        with self.assertRaisesRegex(ValueError, 'nonce'):
            compare.av_result(plan, result, b'', b'')


if __name__ == '__main__':
    unittest.main()
