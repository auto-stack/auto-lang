import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'test-governance'))
from file_report import aggregate


class FileReport(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.reads = self.root / 'file-reads'
        self.reads.mkdir()
        command = dict(exit=0, meter=dict(job_io=dict(read_bytes=600)))
        (self.root / 'run.command.json').write_text(json.dumps(command), encoding='utf-8')
        self.line = 'worker\tsha256\t' + 'a' * 64 + '\t100\t7\t19\tC:/%2509/工具.exe\n'

    def test_same_size_change_and_reused_pid(self):
        line = self.line
        (self.reads / '7-0.tsv').write_text(
            line * 2 + line.replace('a' * 64, 'b' * 64) + line.replace('sha256', 'blake3'),
            encoding='utf-8')
        (self.reads / '7-1.tsv').write_text(line, encoding='utf-8')
        report = aggregate(self.root)
        self.assertEqual(report['totals']['repeated_bytes'], 200)
        self.assertEqual(report['totals']['same_process_repeat_bytes'], 100)
        self.assertEqual(report['unattributed_bytes'], 100)
        self.assertEqual(report['paths'][0]['path'], 'C:/%09/工具.exe')
        self.assertEqual(report['paths'][0]['versions'], 2)
        self.assertEqual(report['sites']['worker']['read_ns'], 35)

    def test_incomplete_or_overcounted_profile(self):
        for text in (self.line[:-1], self.line * 7, self.line.replace('\t7\t', '\t20\t')):
            (self.reads / '7-0.tsv').write_text(text, encoding='utf-8')
            with self.assertRaises(ValueError):
                aggregate(self.root)
