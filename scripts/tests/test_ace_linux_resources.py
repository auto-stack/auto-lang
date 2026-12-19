"""Offline AC resource and diagnostic controls, no guest executable."""
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import ace_linux_resources as resources
import compare_ace_linux_results as compare


def sample(base=8192, end=12288):
    values = [base, end, max(base, end), max(0, end - base), 1] + [0] * 14
    lines = [f'MN-COLL {key}={value}' for key, value in zip(resources.FIELDS, values, strict=True)]
    return ('\n'.join(lines) + '\n'
            'SUMMARY attempts=0 allocs=0 frees=0 live=0 live_bytes=0 peak=0\n'
            'FREESTAT free_attempts=0 frees_ok=0 invalid=0\nEPOCH calls=0 rollbacks=0\n').encode()


class NativeAudit(unittest.TestCase):
    def test_only_authenticated_measurements_vary(self):
        check = resources.checked_stderr
        valid = sample()
        self.assertEqual(check(valid), check(sample(16384, 12288)))
        self.assertNotEqual(check(valid), check(b'guest\n' + valid))
        self.assertNotEqual(check(valid), check(valid.replace(b'calls=0', b'calls=1')))
        for before, after in ((b'delta=4096', b'delta=0'), (b'end=12288', b'end=4096'),
                              (b'sample_ok=1', b'sample_ok=0'), (b'allocs=0', b'allocs=1'),
                              (b'invalid=0', b'invalid=1'), (b'bytes=0', b'bytes=1'),
                              (b'peak=0', b'peak=18446744073709551616')):
            with self.subTest(before=before), self.assertRaises(ValueError):
                check(valid.replace(before, after))
        for bad in (valid + valid, valid[:-1], b'', sample(0), sample(end=129 << 20),
                    valid.replace(b'process_private_end', b'process_private_base')):
            with self.assertRaises(ValueError):
                check(bad, required=True)
        with self.assertRaises(ValueError):
            check(valid, case='net_http_loopback')

    def test_error_is_not_the_last_resource_counter(self):
        nonce = 'ba0c471845098765'
        trailer = f'MN-LANG-EXIT {nonce}\n'.encode()
        raw = b'sched: older\nMN-LANG-ERROR: parity\n' + sample() + trailer
        self.assertEqual(compare.native_error(73, raw, nonce), 'parity')
        self.assertIsNone(compare.native_error(70, raw, nonce))
        self.assertIsNone(compare.native_error(73, raw, 'f' * 16))
        with self.assertRaises(ValueError):
            compare.native_error(73, sample() + trailer, nonce)

    def test_file_trace_checks_order_and_content(self):
        events = []
        for idx, ch in enumerate('oldnew', 1):
            events.extend([f'FROM-CP cp={ord(ch)}', 'FROMCHAR len=1', f'FROMCHAR id={idx}', f'FREE id={idx}'])
        for word in ('old', 'old', 'new', 'new'):
            events.extend(f'CHAR-AT i={i} v={ord(ch)}' for i, ch in enumerate(word))
        trace = '\n'.join(events) + '\n'
        norm = resources.normalized_trace
        self.assertEqual(norm('core_file_ops', trace, 6, 6), trace)
        for bad in (trace.replace('FREE id=1', 'FREE id=2'), trace.replace('v=111', 'v=112'),
                    trace + 'panic\n', trace.replace('i=0', 'i=1')):
            with self.assertRaises(ValueError):
                norm('core_file_ops', bad, 6, 6)
        with self.assertRaises(ValueError):
            norm('net_http_loopback', trace, 6, 6)

    def test_only_named_scheduler_events_are_unordered(self):
        plan = {'module': '17_async', 'case': 'av.parity.1090.typed-handle-return',
                'check': 'ac-direct', 'backend': 'ac-direct', 'expect': {'stdout': None, 'exit': 42},
                'source_sha256': '6c4653d23c319a1e0dd7cfddbb69f3a3c21cb6e3517032e8dea04dee758be479'}
        row = {'arm': 'sched', 'exit': 42}
        ordered, reverse = b'one\ntwo\n', b'two\none\n'
        check = compare.native_stdout
        self.assertEqual(check(plan, row, ordered), check(plan, row, reverse))
        self.assertEqual(check({**plan, 'case': 'other'}, row, reverse), reverse)
        for bad in (b'one\n', b'one\none\n', ordered + b'two\n', b'two\none'):
            with self.assertRaises(ValueError):
                check(plan, row, bad)
        for changed in ({'source_sha256': '0' * 64}, {'backend': 'av'}, {'expect': {'stdout': 'one'}}):
            with self.assertRaises(ValueError):
                check({**plan, **changed}, row, reverse)
        with self.assertRaises(ValueError):
            check(plan, {**row, 'exit': 0}, reverse)
