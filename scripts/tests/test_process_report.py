import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'test-governance'))
from process_profile import test_selector as selector
from process_report import summarize


def event(pid, parent, start, end, image, test=None):
    return dict(pid=pid, parent=parent, image=image, selector=test,
                start_100ns=start * 10000, end_100ns=end * 10000, elapsed_ms=end - start, cpu_ms=1)


def profile(rows):
    counts = dict(observed=len(rows), timed=len(rows), missing=1, job_processes=len(rows) + 1)
    return dict(schema='job-process-profile/1', summary=counts, processes=rows)


class ProcessReport(unittest.TestCase):
    def test_occupancy_uses_only_top_level_tests_and_io_is_not_imputed(self):
        suites = {'suite': {'binary-path': 'case.exe'}}
        rows = [event(1, 0, 1, 99, 'cargo-nextest.exe'),
                event(2, 1, 10, 30, 'case.exe', 'first'),
                event(3, 2, 15, 20, 'worker.exe'),
                event(4, 1, 20, 40, 'case.exe', 'second'),
                event(5, 1, 50, 60, 'case.exe', 'third')]
        rows[1]['io'] = dict(read_ops=2, write_bytes=64)
        rows[2]['io'] = dict(read_ops=1, write_bytes=8)
        report = summarize(profile(rows), suites, [])
        self.assertEqual(report['active_test_seconds'], {0: 0.01, 1: 0.03, 2: 0.01})
        cases = {row['test']: row for row in report['case']}
        self.assertEqual(cases['first']['io'], dict(read_ops=3, write_bytes=72))
        self.assertEqual(cases['first']['io_observed'], 2)
        self.assertIsNone(cases['second']['io'])

    def test_only_keeps_test_name(self):
        self.assertEqual(selector('x.exe --exact "a case" --nocapture private'), 'a case')
        self.assertEqual(selector('x.exe --exact test::a --nocapture'), 'test::a')
        self.assertEqual(selector('x.exe --list --format terse'), '<list>')
        self.assertIsNone(selector('x.exe --arg value'))

    def test_pid_reuse_missing_parents_and_parallel_intervals(self):
        suites = {'case-suite': {'binary-path': r'C:\build\CASE.EXE'}}
        selected = [dict(binary='case-suite', test=name) for name in ('first', 'second', 'missing')]
        rows = [event(1, 0, 1, 99, 'cargo-nextest.exe'),
                event(2, 1, 2, 29, 'case.exe', 'first'),
                event(3, 2, 4, 20, 'rustc.exe'),
                event(4, 3, 8, 10, 'link.exe'),
                event(5, 2, 33, 37, 'cl.exe'),
                event(2, 1, 40, 70, 'case.exe', 'second'),
                event(6, 2, 44, 60, 'rustc.exe'),
                event(7, 2, 45, 55, 'rustc.exe'),
                event(8, 1, 71, 78, 'case.exe', '<list>'),
                event(9, 2, 45, 56, 'case.exe', 'helper')]
        report = summarize(profile(rows), suites, selected)
        self.assertEqual(report['missing_cases'], [('case-suite', 'missing')])
        self.assertEqual(report['extra_cases'], [])
        self.assertEqual(report['summary']['missing'], 1)
        cases = {row['test']: row for row in report['case']}
        self.assertEqual(cases['first']['counts'], dict(libtest_case=1, rustc=1, linker=1))
        self.assertEqual(cases['second']['counts'], dict(libtest_case=1, rustc=2, libtest_nested=1))
        self.assertEqual(cases['']['counts'], dict(driver=1, msvc=1, libtest_list=1))
        rustc = next(row for row in report['category'] if row['category'] == 'rustc')
        self.assertEqual(rustc['lifetime_s'], 0.042)
        self.assertEqual(rustc['covered_s'], 0.032)
        self.assertEqual(rustc['cpu_s'], 0.003)

    def test_ambiguous_binaries_and_truncated_ledger_are_not_accepted(self):
        suites = {'one': {'binary-path': 'test.exe'}, 'two': {'binary-path': 'TEST.exe'}}
        with self.assertRaisesRegex(ValueError, 'ambiguous'):
            summarize(profile([]), suites, [])
        document = profile([])
        document['summary']['observed'] = 1
        with self.assertRaisesRegex(ValueError, 'counts disagree'):
            summarize(document, {}, [])
        duplicate = event(1, 0, 2, 3, 'test.exe')
        with self.assertRaisesRegex(ValueError, 'duplicate process'):
            summarize(profile([duplicate, duplicate]), {}, [])
