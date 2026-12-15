#!/usr/bin/env python3
"""Measure a *normal* Cargo call including launcher startup, builds and teardown."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'scripts/test-governance'))
import fixed_cost
from output_admission import admit_output


def classify(elapsed, state, limit):
    if state != 'warm':
        return 'OBSERVED'
    return 'OVER' if elapsed > limit else 'WARN' if elapsed >= 0.8 * limit else 'OK'


def validate_coverage(entry, cost):
    if entry == 'ace':
        expected = fixed_cost.ACE_GROUPS
        environment = cost.get('environment') or {}
        if (not environment.get('prepared') or environment.get('debug_tools')
                or [group['group'] for group in cost['groups']] != expected):
            raise ValueError('requires all four prepared ACE groups with normal tools')
    else:
        expected = ['smoke'] if entry == 'smoke' else ['daily']
        if entry != 'smoke' and os.name == 'nt':
            expected.append('daily-core')
    if not cost['complete'] or cost['selection'] != expected or any(
            group['outcome'] != 'PASS' or not group['executed'] for group in cost['groups']):
        raise ValueError(f'missing required {entry} coverage')


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('entry', choices=fixed_cost.QUICK_LIMITS)
    cli.add_argument('--out', type=Path, required=True, help='fresh output directory')
    cli.add_argument('--state', choices=['cold', 'incremental', 'warm'], required=True,
                     help='caller-declared state; only warm enforces the limit')
    cli.add_argument('--baseline', type=Path, help='prior comparable warm budget.json')
    args = cli.parse_args()
    output = admit_output(args.out.resolve())
    groups = [] if args.entry == 'default' else [args.entry]
    argv = ['cargo', 't', *groups, '--out', str(output)]
    started = time.monotonic()
    code = subprocess.run(argv, cwd=ROOT).returncode
    elapsed = time.monotonic() - started
    print(f'{args.entry} ({args.state}): {elapsed:.3f}s, exit {code}')
    if code:
        return code
    cost = fixed_cost.summarize(json.loads((output / 'results.json').read_text(encoding='utf-8')))
    validate_coverage(args.entry, cost)
    record = {**cost, 'command_seconds': elapsed, 'state': args.state,
              'limit_seconds': fixed_cost.QUICK_LIMITS[args.entry]}
    status = classify(elapsed, args.state, record['limit_seconds'])
    record['budget'] = status
    if args.entry == 'ace':
        record['over_seconds'] = max(0, elapsed - record['limit_seconds'])
        print(fixed_cost.render(record))
        print(f"ACE command over target: {record['over_seconds']:.3f}s")
    if args.baseline:
        old = json.loads(args.baseline.read_text(encoding='utf-8'))
        if (args.state != 'warm' or old.get('state') != 'warm'
                or not fixed_cost.valid_seconds(old.get('command_seconds'))
                or old.get('limit_seconds') != record['limit_seconds']):
            raise ValueError('compare like warm runs only')
        if args.entry == 'ace':
            validate_coverage('ace', old)
        delta = fixed_cost.compare(record, old)
        delta['command_delta_seconds'] = elapsed - old['command_seconds']
        delta['regression'] = elapsed > 1.2 * old['command_seconds'] and delta['command_delta_seconds'] > 3
        record['comparison'] = delta
        print(json.dumps(delta, indent=2))
    with (output / 'budget.json').open('x', encoding='utf-8') as stream:
        json.dump(record, stream, indent=2)
    print('Budget:', status, output / 'budget.json')
    return int(status == 'OVER')


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (KeyError, OSError, TypeError, ValueError) as error:
        sys.exit(f'Budget unavailable: {error}')
