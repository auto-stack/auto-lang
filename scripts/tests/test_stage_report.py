import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'test-governance'))
from stage_report import aggregate


class StageReport(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.stages = self.root / 'stages'
        self.stages.mkdir()
        result = dict(executed=2, outcome='PASS', execution=dict(meter=dict(wall_ms=2500)))
        (self.root / 'result.json').write_text(json.dumps(result), encoding='utf-8')

    def test_nested_series_and_recycled_pid_do_not_inflate_run(self):
        (self.stages / '80-0.tsv').write_text(
            'a2x.c\topen\t1000000000\na2x.c\tcompile.run\t2000000000\n'
            'a2x.c.tool\tcl\t1900000000\n', encoding='utf-8')
        (self.stages / '80-1.tsv').write_text('a2x.c\topen\t500000000\n', encoding='utf-8')
        report = aggregate(self.root)
        self.assertEqual(report['run_seconds'], 2.5)
        self.assertEqual(report['shards'], 2)
        self.assertEqual(report['series']['a2x.c'][1]['calls'], 2)
        self.assertEqual(report['series']['a2x.c'][1]['total_s'], 1.5)
        self.assertEqual(report['series']['a2x.c.tool'][0]['share'], 1)

    def test_store_aggregates_count_operations_without_multiplying_elapsed(self):
        (self.stages / '9-0.tsv').write_text(
            'store.exclusive\tlookup\t400000000\t20\nstore.exclusive\tlookup\t600000000\t30\n',
            encoding='utf-8')
        row, = aggregate(self.root)['series']['store.exclusive']
        self.assertEqual((row['calls'], row['total_s']), (50, 1))

    def test_empty_and_truncated(self):
        self.assertFalse(aggregate(self.root)['series'])
        for row in ('av.1286\tac\t12', 'av.1286\tac\t-10\n', 'bad\n'):
            (self.stages / '9-0.tsv').write_text(row, encoding='utf-8')
            with self.assertRaises(ValueError):
                aggregate(self.root)
