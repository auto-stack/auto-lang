"""Summarize one ACE run with ACE_TEST_STAGE_PROFILE=1.

Series can nest and threads can overlap. Never sum series into command time.
"""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import re


def aggregate(directory):
    result = json.loads((directory / 'result.json').read_bytes())
    folder = directory / 'stages'
    if not folder.is_dir():
        raise ValueError('missing ACE_TEST_STAGE_PROFILE=1 measurements')
    shards = sorted(folder.glob('*.tsv'))
    values = defaultdict(lambda: defaultdict(list))
    for shard in shards:
        with shard.open(encoding='utf-8') as stream:
            for line_number, line in enumerate(stream, 1):
                match = re.fullmatch(r'([\w.-]+)\t([\w.-]+)\t([0-9]+)(?:\t([1-9][0-9]*))?\n', line)
                if not match:
                    raise ValueError(f'invalid stage record {shard.name}:{line_number}')
                series, stage, elapsed, calls = match.groups()
                values[series][stage].append((int(elapsed), int(calls or 1)))
    rows = {}
    for series, stages in sorted(values.items()):
        total = sum(elapsed for samples in stages.values() for elapsed, _ in samples)
        rows[series] = [
            dict(stage=stage, calls=sum(count for _, count in samples),
                 total_s=sum(elapsed for elapsed, _ in samples) / 1e9,
                 share=sum(elapsed for elapsed, _ in samples) / total if total else None)
            for stage, samples in stages.items()
        ]
        rows[series].sort(key=lambda row: -row['total_s'])
    return dict(outcome=result['outcome'], executed=result['executed'],
                run_seconds=result['execution']['meter']['wall_ms'] / 1000,
                shards=len(shards), series=rows)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('invocation', type=Path)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    report = aggregate(args.invocation)
    args.out.write_text(json.dumps(report, indent=2) + '\n', encoding='utf-8')
    print(report['outcome'], report['executed'], 'tests', report['run_seconds'], 's')
    for series, stages in report['series'].items():
        for row in stages:
            print(f"{series:18} {row['stage']:20} {row['calls']:5d}x "
                  f"{row['total_s']:9.3f}s")
    if not report['series'] or report['outcome'] != 'PASS':
        raise SystemExit('empty profile or failed run, diagnostic only')
