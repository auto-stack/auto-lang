"""Roll up a profiled nextest run; summed lifetimes are not wall-clock savings."""
from collections import Counter, defaultdict
import argparse
import json
import ntpath
from pathlib import Path


IMAGES = {
    'driver': {'cargo.exe', 'cargo-nextest.exe', 'nextest.exe'},
    'shell': {'cmd.exe', 'powershell.exe', 'pwsh.exe', 'sh.exe', 'bash.exe'},
    'tool_queries': {'reg.exe', 'vswhere.exe'},
    'console': {'conhost.exe', 'openconsole.exe'},
    'rustc': {'rustc.exe'},
    'msvc': {'cl.exe'},
    'linker': {'link.exe', 'lld-link.exe', 'rust-lld.exe', 'ld.exe'},
    'msvc_aux': {'vctip.exe', 'mspdbsrv.exe', 'mspdbcore.exe', 'cvtres.exe'},
    'python': {'python.exe', 'python3.exe', 'py.exe'},
    'node': {'node.exe'},
}


def category(image, binary, selector, parent_image):
    if binary:
        if parent_image not in ('cargo-nextest.exe', 'nextest.exe'):
            return 'libtest_nested' if parent_image else 'libtest_unknown'
        if selector == '<list>':
            return 'libtest_list'
        return 'libtest_case' if selector else 'libtest_unknown'
    if image.endswith('-worker.exe') or image == 'auto-case.exe':
        return 'worker'
    return next((key for key, names in IMAGES.items() if image in names), 'other')


def parents(rows):
    """Resolve a PID only if its lifetime spans the child's birth. Never reuse a stale PID."""
    generations = defaultdict(list)
    for index, row in enumerate(rows):
        if 'end_100ns' in row:
            generations[row['pid']].append(index)
    for row in rows:
        born = row.get('start_100ns', -1)
        matches = [index for index in generations.get(row['parent'], ())
                   if rows[index]['start_100ns'] <= born <= rows[index]['end_100ns']]
        yield matches[0] if len(matches) == 1 else None


def occupancy(rows):
    changes = Counter()
    for row in rows:
        if row['kind'] == 'libtest_case' and 'end_100ns' in row:
            changes[row['start_100ns']] += 1
            changes[row['end_100ns']] -= 1
    elapsed = Counter()
    previous = None
    active = 0
    for now, delta in sorted(changes.items()):
        if previous is not None:
            elapsed[active] += now - previous
        active += delta
        previous = now
    return {count: ticks / 10_000_000 for count, ticks in sorted(elapsed.items())}


def stats(rows):
    intervals = sorted((row['start_100ns'], row['end_100ns']) for row in rows if 'end_100ns' in row)
    covered = last = 0
    for start, end in intervals:
        covered += max(0, end - max(start, last))
        last = max(last, end)
    counters = Counter()
    observed = 0
    for row in rows:
        if 'io' in row:
            counters.update(row['io'])
            observed += 1
    return dict(count=len(rows), timed=len(intervals), io_observed=observed, io=dict(counters) if observed else None,
                cpu_s=round(sum(row.get('cpu_ms', 0) for row in rows) / 1000, 6),
                lifetime_s=round(sum(row.get('elapsed_ms', 0) for row in rows) / 1000, 6),
                covered_s=round(covered / 10_000_000, 6))


def summarize(profile, suites, selected):
    if profile.get('schema') != 'job-process-profile/1':
        raise ValueError('unsupported profile')
    rows = [dict(row) for row in profile['processes']]
    summary = profile['summary']
    if summary['observed'] != len(rows) or summary['job_processes'] != len(rows) + summary['missing']:
        raise ValueError('profile process counts disagree')
    timed = [row for row in rows if 'cpu_ms' in row]
    identities = {(row['pid'], row['start_100ns']) for row in timed}
    if len(identities) != len(timed) or len(timed) != summary['timed']:
        raise ValueError('duplicate process lifetime or inconsistent timed count')
    binaries = {ntpath.basename(suite['binary-path']).lower(): key for key, suite in suites.items()}
    if len(binaries) != len(suites):
        raise ValueError('ambiguous binary names in discovery')
    parent = list(parents(rows))
    owners = {}
    edges = Counter()
    expected = Counter((item['binary'], item['test']) for item in selected)
    seen = Counter()
    groups = {name: defaultdict(list) for name in ('category', 'image', 'binary', 'case')}
    for index, row in enumerate(rows):
        image, selector = row['image'], row['selector']
        binary = binaries.get(image)
        parent_image = rows[parent[index]]['image'] if parent[index] is not None else None
        kind = category(image, binary, selector, parent_image)
        row['kind'] = kind
        edges[parent_image, image] += 1
        if kind == 'libtest_case':
            owners[index] = (binary, selector)
            seen[binary, selector] += 1
        groups['category'][kind].append(row)
        groups['image'][image].append(row)
    for index, row in enumerate(rows):
        visited = set()
        current = index
        while current is not None and current not in visited and current not in owners:
            visited.add(current)
            current = parent[current]
        binary, selector = owners.get(current, ('<unattributed>', ''))
        groups['binary'][binary].append(row)
        groups['case'][(binary, selector)].append(row)
    report = dict(summary=summary, expected=sum(expected.values()), observed_cases=sum(seen.values()),
                  active_test_seconds=occupancy(rows),
                  missing_cases=list((expected - seen).elements()), extra_cases=list((seen - expected).elements()))
    report['edges'] = [dict(parent=source, image=image, count=count)
                       for (source, image), count in edges.most_common()]
    for name, buckets in groups.items():
        items = []
        for key, members in buckets.items():
            item = stats(members)
            if name == 'case':
                item.update(binary=key[0], test=key[1])
            else:
                item[name] = key
            if name in ('case', 'binary'):
                item['counts'] = dict(Counter(row['kind'] for row in members))
                cpu = Counter()
                for row in members:
                    cpu[row['kind']] += row.get('cpu_ms', 0)
                item['cpu_by_category_s'] = {kind: round(total / 1000, 6) for kind, total in cpu.items()}
                item['test_s'] = stats([row for row in members if row['kind'] == 'libtest_case'])['lifetime_s']
            items.append(item)
        report[name] = sorted(items, key=lambda item: -item['cpu_s'])
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path, help='invocation directory such as <out>/0')
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    profile = json.loads((args.run / 'run.processes.json').read_bytes())
    result = json.loads((args.run / 'result.json').read_bytes())
    if result['execution']['meter']['process_profile'] != profile['summary']:
        raise ValueError('profile does not match run receipt')
    suites = json.loads((args.run / 'discovery.stdout').read_bytes())['rust-suites']
    report = summarize(profile, suites, result['selected'])
    report['outcome'] = result['outcome']
    with args.out.open('x', encoding='utf-8') as output:
        json.dump(report, output, ensure_ascii=False, indent=2)
    print(json.dumps(report['summary']))
    print('seconds by active test count:', report['active_test_seconds'])
    for row in report['category']:
        print(f"{row['category']:20s} {row['count']:6d}  CPU {row['cpu_s']:10.3f}s  "
              f"lifetime {row['lifetime_s']:10.3f}s  covered {row['covered_s']:10.3f}s")
    print(f"cases: {report['observed_cases']}/{report['expected']}, "
          f"missing {len(report['missing_cases'])}, extra {len(report['extra_cases'])}")
    summary = report['summary']
    if (summary['profile_error'] or summary['missing'] or summary['observed'] != summary['timed']
            or report['missing_cases'] or report['extra_cases'] or report['outcome'] != 'PASS'):
        raise SystemExit('incomplete profile or failed run; diagnostic report only')


if __name__ == '__main__':
    main()
