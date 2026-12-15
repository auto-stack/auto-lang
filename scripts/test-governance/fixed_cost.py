"""Cost observations. Keep pass/fail and the regular ACE budget independent."""
import json
import math
from collections import Counter


def valid_seconds(value):
    return type(value) in (int, float) and math.isfinite(value) and value >= 0


QUICK_LIMITS = {'smoke': 10, 'daily': 60, 'default': 60, 'ace': 300}
ACE_GROUPS = ['ace-workspace', 'ace-adapters', 'ace-batch', 'ace-facade']


def quick_warning(selection, seconds):
    if selection not in (['smoke'], ['daily'], ['daily', 'daily-core'], ACE_GROUPS):
        return None
    limit = QUICK_LIMITS['ace' if selection == ACE_GROUPS else selection[0]]
    if seconds >= 0.8 * limit:
        return (f"Time warning: driver alone took {seconds:.3f}s. "
                f"Check the {limit}s warm command budget using scripts/test-budget.py.")
    return None


def _command_seconds(command):
    ms = ((command or {}).get('meter') or {}).get('wall_ms')
    return ms / 1000 if valid_seconds(ms) else None


def summarize(summary):
    groups, cases = [], {}
    modules = Counter()
    tools = []
    for result in summary['results']:
        names = '+'.join(result['groups'])
        stages = {'discovery': _command_seconds(result.get('preparation')),
                  'execution': _command_seconds(result.get('execution'))}
        for receipt in result.get('tools', []):
            # A prepared manifest can carry timings from a different command.
            seconds = receipt.get('build_seconds', receipt.get('warm_seconds'))
            if valid_seconds(seconds) or receipt.get('reused'):
                tools.append(dict(group=names, tool=receipt['tool'], seconds=seconds,
                                  reused=bool(receipt.get('reused')),
                                  separate_preparation=bool(result.get('prepared'))))
        rows = result.get('results')
        if isinstance(rows, dict):
            for name, row in rows.items():
                if not isinstance(row, dict) or not valid_seconds(row.get('exec_time')):
                    continue
                # exec_time is a test duration, NOT additive wall time.
                cases[names + '/' + name] = row['exec_time']
                binary, _, test = name.partition('$')
                modules[binary + '$' + test.split('::')[0]] += row['exec_time']
        for name, seconds in result.get('report', {}).get('seconds', {}).items():
            if valid_seconds(seconds):
                cases[names + '/' + name] = seconds
                modules[name.rpartition('.')[0]] += seconds
        for item in result.get('checks', []):
            if item['status'] in ('NOT_RUN', 'SKIP') or not valid_seconds(item.get('duration_ms')):
                continue
            seconds = item['duration_ms'] / 1000
            name = '/'.join((names, item['suite'], item['case'], item['check']))
            cases[name] = seconds
            modules[item['suite']] += seconds
        groups.append(dict(group=names, outcome=result['outcome'],
                           executed=result.get('executed'), excluded=len(result.get('excluded') or []),
                           seconds=result.get('invocation_seconds'), **stages))
    return {'schema': 'fixed-cost/1', 'groups': groups, 'cases': cases, 'tools': tools,
            'module_seconds': dict(modules), 'source': summary.get('source_state'),
            'selection': summary['selected_groups'], 'config': summary['config_sha256'],
            'environment': summary.get('timing_environment'),
            'driver_seconds': summary.get('wall_seconds'),
            'complete': bool(summary.get('gate_passed') and groups
                             and valid_seconds(summary.get('wall_seconds'))
                             and len(groups) == len(summary['invocations'])
                             and all(g['outcome'] in ('PASS', 'NOT_APPLICABLE') for g in groups)
                             and any(g['outcome'] == 'PASS' for g in groups))}


def compare(current, old):
    if (old.get('schema') != 'fixed-cost/1' or not old.get('complete')
            or not current['complete'] or not current.get('environment')
            or any(current.get(k) != old.get(k) for k in ('selection', 'environment', 'config'))):
        raise ValueError('incomplete or incomparable baseline (selection, configuration or environment)')
    a, b = old['cases'], current['cases']
    if (not isinstance(a, dict) or not all(map(valid_seconds, a.values()))
            or not valid_seconds(old.get('driver_seconds'))):
        raise ValueError('invalid baseline times')
    delta = {k: b[k] - a[k] for k in sorted(b.keys() & a.keys())}
    return {'baseline_source': old.get('source'), 'added': sorted(b.keys() - a.keys()),
            'removed': sorted(a.keys() - b.keys()),
            'new_over_5s': sorted(k for k in b.keys() - a.keys() if b[k] > 5),
            'increases': {k: d for k, d in delta.items() if d > 3 and b[k] > 1.2 * a[k]},
            'common_delta_seconds': sum(delta.values()),
            'driver_delta_seconds': current['driver_seconds'] - old['driver_seconds']}


def _duration(value):
    return f'{value:.3f}s' if valid_seconds(value) else 'unobserved'


def render(record):
    lines = ['Driver wall: ' + _duration(record['driver_seconds']) +
             ' (excludes Cargo startup and separate preparation)']
    for g in sorted(record['groups'], key=lambda g: g['seconds'] or 0, reverse=True):
        lines.append(f"{g['group']} {g['outcome']} {g['executed']} executed / {g['excluded']} excluded"
                     f" | wall {_duration(g['seconds'])} | build/list {_duration(g['discovery'])}"
                     f" | run {_duration(g['execution'])}")
    for tool in record.get('tools', []):
        scope = 'separate preparation' if tool['separate_preparation'] else 'in command'
        timing = 'reused' if tool['reused'] else _duration(tool['seconds'])
        lines.append(f"Tool {tool['tool']} ({tool['group']}, {scope}): {timing}")
    for key in ('module_seconds', 'cases'):
        if record[key]:
            lines.append('Top 20 ' + key + ' (cumulative, may overlap)')
            lines.extend(f'{seconds:9.3f}s  {name}' for name, seconds in
                         Counter(record[key]).most_common(20))
    if 'comparison' in record:
        lines.append(json.dumps(record['comparison'], ensure_ascii=False, indent=2))
    return '\n'.join(lines) + '\n'


def report(args):
    if len(args.run) != 1 or args.cold_run:
        raise ValueError('timings requires one --run')
    data = json.loads((args.run[0] / 'results.json').read_text(encoding='utf-8'))
    record = summarize(data)
    if args.baseline:
        record['comparison'] = compare(record, json.loads(args.baseline.read_text(encoding='utf-8')))
    outputs = [(args.out, render(record))]
    if args.json_out:
        outputs.append((args.json_out, json.dumps(record, indent=2)))
    if args.baseline_out:
        if not record['complete'] or not record['environment']:
            raise ValueError('only complete, identified runs can establish a baseline')
        outputs.append((args.baseline_out, json.dumps(record, indent=2)))
    if len({p.resolve() for p, _ in outputs}) != len(outputs) or any(p.exists() for p, _ in outputs):
        raise ValueError('timings output paths must be distinct and fresh')
    for path, body in outputs:
        with path.open('x', encoding='utf-8') as stream:
            stream.write(body)
    return 0 if record['complete'] else 1
