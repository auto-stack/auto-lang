"""Attribute completed tool reads to paths within ONE profiled ACE invocation."""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
from urllib.parse import unquote


def aggregate(directory):
    command = json.loads((directory / 'run.command.json').read_bytes())
    job = command['meter']['job_io']['read_bytes']
    reads = directory / 'file-reads'
    if not reads.is_dir():
        raise ValueError('run cargo t with AUTO_TEST_FILE_PROFILE=1 first')
    totals = Counter()
    paths = defaultdict(Counter)
    sites = defaultdict(Counter)
    versions = defaultdict(set)
    shards = sorted(reads.glob('*.tsv'))
    for shard in shards:
        local = set()
        with shard.open(encoding='utf-8') as stream:
            for number, line in enumerate(stream, 1):
                try:
                    site, algorithm, digest, size, read, elapsed, name = line.rstrip('\n').split('\t')
                    size, read, elapsed = int(size), int(read), int(elapsed)
                    if (not line.endswith('\n') or not name or not site or size < 0
                            or not 0 <= read <= elapsed or algorithm not in ('sha256', 'blake3')
                            or not re.fullmatch('[a-f0-9]{64}', digest)):
                        raise ValueError('invalid field')
                except ValueError as error:
                    raise ValueError(f'invalid profile at {shard.name}:{number}') from error
                key = unquote(name), algorithm
                identity = digest, size
                repeated = identity in versions[key]
                within = (key, identity) in local
                versions[key].add(identity)
                local.add((key, identity))
                delta = dict(calls=1, read_bytes=size, read_ns=read, elapsed_ns=elapsed,
                             repeated_bytes=size if repeated else 0,
                             same_process_repeat_bytes=size if within else 0)
                for bucket in (totals, paths[key], sites[site]):
                    bucket.update(delta)
    if totals['read_bytes'] > job:
        raise ValueError('profile exceeds Job reads, check invocation scope')
    rows = [dict(path=name, algorithm=algo, versions=len(versions[name, algo]), **counts)
            for (name, algo), counts in paths.items()]
    rows.sort(key=lambda row: -row['read_bytes'])
    return dict(exit=command['exit'], job_read_bytes=job, shards=len(shards),
                unattributed_bytes=job - totals['read_bytes'], totals=dict(totals),
                paths=rows, sites=dict(sites))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('invocation', type=Path)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    report = aggregate(args.invocation)
    args.out.write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    print({key: value for key, value in report.items() if key not in ('paths', 'sites')})
    for row in report['paths'][:12]:
        print(f"{row['read_bytes'] / 2**20:9.1f} MiB  {row['calls']:5}x  "
              f"{row['elapsed_ns'] / 1e9:8.3f}s  {row['algorithm']}  {row['path']}")
