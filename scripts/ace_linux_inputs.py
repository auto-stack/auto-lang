#!/usr/bin/env python3
"""Rebuild the Aunix language selectors and expected /3 rows from migration inventory v2.

Run from the checkout that supplied the inventory. Keep this document outside
the bundle and transmit its SHA-256 independently. It contains data, not commands.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import subprocess

from ace_linux_suite import sha256
from prepare_ace_linux import LANGUAGE_BACKENDS, LANGUAGE_RECIPES, PACKAGES_CAP, _module_of


ROOT = Path(__file__).resolve().parents[1]
SUITE = Path('crates/auto-lang/test/cases/language.suite.ad')
SCHEMA = 'ace-linux-language-inputs/1'
PILOT = ['av.parity.1078.baseline-value', 'av.parity.1085.multifile-call']
BINDING = {'av': 'av', 'ac-direct': 'native', 'a2r': 'a2x_hir'}
# PLAN-1377 section 9, T-03/T-04. None marks a case-only generics slice.
MODULE_BATCHES = (
    ('01_controls', '02_basics', '03_numbers'), ('04_text', '05_calls', '06_functions'),
    ('07_collections',), ('08_types', '13_errors'), ('09_patterns', '10_dynamic'),
    ('11_modules', '12_ownership'), ('14_generators', '16_comptime', '19_ffi'),
    None, ('17_async', '18_metadata'), None, None,
    ('20_script', '21_composition', '22_domain', '23_stdlib'),
)
# Equivalent split preserving historical batch sizes, skips and regression keys.
# The original ID lists were retired. Sort IDs within each file, never by locale.
GENERIC_FILES = ('list-methods', 'record-templates', 'spec-methods', 'spec-dispatch')
# Full v2 semantics verified on the Spark source tree, including the skip triples.
# New corpus versions require an explicit key and expectation reconciliation.
SEMANTIC_SHA256 = '2f559ee118efa3b0fa407606101f5768e8179d399598987e528564fe0c185335'


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, allow_nan=False,
                      separators=(',', ':')).encode('utf-8')


def digest(value):
    return hashlib.sha256(canonical(value)).hexdigest()


def _key(row):
    return row['module'], row['case'], row['check']


def _index(rows):
    indexed = {}
    for row in rows:
        key = _key(row)
        if key in indexed:
            raise ValueError(f'duplicate language key {key}')
        indexed[key] = row
    if not indexed:
        raise ValueError('empty language selection')
    return indexed


def compare_rows(expected, actual):
    """Compare declared inputs only. The result checker validates prepared artifacts."""
    want, got = _index(expected), _index(actual)
    if want.keys() != got.keys():
        missing = sorted(want.keys() - got.keys())
        extra = sorted(got.keys() - want.keys())
        raise ValueError(f'language key mismatch: missing={missing} extra={extra}')
    for key, reference in want.items():
        row = {k: v for k, v in got[key].items() if k != 'prepared'}
        if canonical(reference) != canonical(row):
            changed = sorted(k for k in row.keys() | reference.keys()
                             if k not in row or k not in reference
                             or canonical(row[k]) != canonical(reference[k]))
            raise ValueError(f'language input mismatch {key}: {changed}')


def _payload(item):
    path = item['virtual_path']
    name = PurePosixPath(path)
    if (not name.parts or name.is_absolute() or '..' in name.parts
            or name.as_posix() != path or '\\' in path or ':' in path):
        raise ValueError(f'unsafe language virtual path {path!r}')
    data = item['text'].encode('utf-8')
    if len(data) != item['bytes'] or hashlib.sha256(data).hexdigest() != item['sha256']:
        raise ValueError(f'language source digest mismatch: {path}')
    return {'path': path, 'text': item['text'], 'sha256': item['sha256']}


def _language_row(raw, module, root):
    """Independent view of the declared inputs consumed by the /3 producer."""
    sem, origin = raw['semantic'], raw['origin']
    case, check, options = sem['case'], sem['check'], sem['options']
    backend = check['id']
    recipe = options['probe_recipe']
    if LANGUAGE_RECIPES.get(recipe) != backend:
        raise ValueError(f"recipe mismatch for {case['id']}/{backend}: {recipe}")
    binding = options['probe_bindings'][BINDING[backend]]
    skip = check['skip']
    if skip is not None and (not isinstance(skip, dict) or set(skip) != {'issue', 'owner', 'reason'}
                             or not all(isinstance(x, str) and x.strip() for x in skip.values())):
        raise ValueError(f"invalid SKIP for {case['id']}/{backend}")
    entry = _payload(case['source'])
    siblings = [_payload(f) for f in case['files']]
    if len({f['path'] for f in [entry, *siblings]}) != len(siblings) + 1:
        raise ValueError(f"duplicate project path for {case['id']}")
    row = {
        'module': module, 'case': case['id'], 'check': backend, 'backend': backend,
        'recipe': recipe, 'entry': binding.get('entry') or 'd_main', 'caps': binding.get('caps') or [],
        'state': 'SKIP' if skip is not None else 'RUN', 'skip': skip,
        'virtual_path': entry['path'], 'source_text': entry['text'], 'source_sha256': entry['sha256'],
        'origin_source_sha256': origin['source_sha256'], 'oracle_sha256': origin['oracle_sha256'],
        'expect': sem['expect'],
    }
    for field in ('foreign', 'error_kind', 'error_span'):
        if binding.get(field) is not None:
            row[field] = binding[field]
    # The /3 producer omits project on skipped rows. Preserve every sibling in
    # the source index and full semantic digest, including those skipped rows.
    if skip is None and (siblings or PACKAGES_CAP in row['caps']):
        row['project'] = {'entry_path': entry['path'], 'files': siblings}
    if case.get('import_module') is not None:
        fixture = _payload(case['import_module'])
        if sha256(root / SUITE.parent / fixture['path']) != fixture['sha256']:
            raise ValueError(f"import fixture changed for {case['id']}")
        row['import_module'] = fixture
    if backend == 'av' and case['id'] == 'py.float-args.1129.torch-lr-computed':
        ref = SUITE.parent / 'ace-m2/python-1129/float_args_ref.py'
        text = (root / ref).read_text(encoding='utf-8')
        row['python_reference'] = {
            'path': ref.as_posix(), 'text': text, 'case_arg': '340-torch-lr-computed',
            'sha256': hashlib.sha256(text.encode('utf-8')).hexdigest(),
        }
    return row


def _selectors(sources):
    yield 'pilot', '--language-cases', PILOT
    generics = {cid: info['file'] for cid, info in sources.items() if info['module'] == '15_generics'}
    ids = [cid for stem in GENERIC_FILES for cid, path in sorted(generics.items())
           if path.endswith('/' + stem + '.case.ad')]
    if len(ids) != 120 or set(ids) != generics.keys():
        raise ValueError('15_generics no longer matches the audited three 40-case slices')
    offset = 0
    for index, modules in enumerate(MODULE_BATCHES, 1):
        name = f'lang-{index:02d}'
        if modules:
            yield name, '--language-modules', list(modules)
        else:
            yield name, '--language-cases', ids[offset:offset + 40]
            offset += 40


def _select(rows, selector, args):
    field = {'--language-modules': 'module', '--language-cases': 'case'}[selector]
    wanted = set(args)
    if not wanted or len(args) != len(wanted):
        raise ValueError(f'empty or duplicate selector: {selector}')
    chosen = [row for row in rows if row[field] in wanted]
    missing = wanted - {row[field] for row in chosen}
    if missing:
        raise ValueError(f'{selector} matched no declarations for {sorted(missing)}')
    return chosen


def _history(root, sources, indexed):
    text = (root / 'docs/plans/KNOWN-DEBT-AND-RISKS.md').read_text(encoding='utf-8')
    sections = {part.split()[0]: part for part in re.split(r'^## ', text, flags=re.M)
                if part.startswith('D-1377-')}
    seen = {}
    for n, size in enumerate((14, 33, 13, 4, 1, 1, 1), 1):
        issue = f'D-1377-{n:02d}'
        entries = re.findall(r'^  - \x60([^\x60]+)\x60 / (av|ac-direct) /', sections.get(issue, ''), re.M)
        if len(entries) != size:
            raise ValueError(f'historical source mismatch {issue}: {len(entries)} != {size}')
        for cid, backend in entries:
            key = sources[cid]['module'], cid, backend
            if key in seen or indexed.get(key, {}).get('state') != 'RUN':
                raise ValueError(f'bad historical key {issue}: {key}')
            seen[key] = issue
    return [[*key, seen[key]] for key in sorted(seen)]


def _batch_digest(document, name, metadata, rows):
    return digest([document['revision'], document['lock_sha256'], document['suite_sha256'],
                   name, metadata, rows])


def batch_rows(document, name):
    """Resolve a frozen selector again, in producer order (also the AC nonce order)."""
    if document['schema'] != SCHEMA:
        raise ValueError('unsupported language input schema')
    metadata = dict(document['batches'][name])
    expected = metadata.pop('input_sha256')
    chosen = _select(document['rows'], metadata['selector'], metadata['args'])
    if (metadata['keys'] != [list(key) for key in _index(chosen)]
            or _batch_digest(document, name, metadata, chosen) != expected):
        raise ValueError(f'language input digest mismatch for {name}')
    return chosen


def build_language_inputs(inventory, *, root=ROOT, against=None):
    """Project one complete local inventory. Never synthesize undeclared checks."""
    if (inventory['schema'] != 'autolang.case-migration/2' or inventory['suite'] != 'language'
            or inventory['suite_sha256'] != sha256(root / SUITE)):
        raise ValueError('language inventory or suite identity mismatch')
    sources, authors, semantics = {}, {}, {}
    checks = set()
    rows = []
    for raw in inventory['checks']:
        origin, sem = raw['origin'], raw['semantic']
        case = sem['case']
        module = _module_of(origin['case_file'])
        file = origin['case_file'].replace('\\', '/').split('/language/')[-1]
        if (not re.fullmatch(r'[0-9]{2}_[a-z]+/[a-z0-9-]+\.case\.ad', file)
                or PurePosixPath(file).parent.name != module):
            raise ValueError(f'invalid language file {file}')
        if file not in authors:
            authors[file] = sha256(root / SUITE.parent / 'language' / file)
        if authors[file] != origin['case_file_sha256'] or origin['suite_sha256'] != inventory['suite_sha256']:
            raise ValueError(f'stale inventory for {file}')
        cid, backend = case['id'], sem['check']['id']
        key = module, cid, backend
        if key in checks:
            raise ValueError(f'duplicate inventory key {key}')
        checks.add(key)
        info = {'module': module, 'file': file, 'source_sha256': case['source']['sha256'],
                'siblings': [[f['virtual_path'], f['sha256']] for f in case['files']]}
        if sources.setdefault(cid, info) != info:
            raise ValueError(f'conflicting case source for {cid}')
        if backend in LANGUAGE_BACKENDS:
            rows.append(_language_row(raw, module, root))
            semantics[key] = sem
    indexed = _index(rows)
    if against is not None:
        compare_rows(against['rows'], rows)
    semantic_sha = digest([[*key, semantics[key]] for key in sorted(semantics)])
    if semantic_sha != SEMANTIC_SHA256 or (len(checks), len(sources), len(authors)) != (3104, 821, 47):
        raise ValueError('corpus drift: compare --against the previous language inputs before approval '
                         f'({len(checks)} checks, {len(rows)} selected, semantic SHA-256 {semantic_sha})')
    document = {
        'schema': SCHEMA,
        'revision': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=root, text=True).strip(),
        'suite_sha256': inventory['suite_sha256'], 'lock_sha256': sha256(root / 'Cargo.lock'),
        'semantic_sha256': semantic_sha, 'keys_sha256': digest(sorted(indexed)),
        'sources': sources, 'authors': authors, 'rows': rows, 'batches': {},
        'historical_failures': _history(root, sources, indexed),
        'undeclared': {b: sorted(sources.keys() - {r['case'] for r in rows if r['backend'] == b})
                       for b in LANGUAGE_BACKENDS},
    }
    covered = set()
    for name, selector, args in _selectors(sources):
        chosen = _select(rows, selector, args)
        keys = list(_index(chosen))
        if name != 'pilot':
            if covered.intersection(keys):
                raise ValueError(f'overlapping language batch {name}')
            covered.update(keys)
        metadata = {
            'selector': selector, 'args': args, 'keys': [list(k) for k in keys],
            'semantic_sha256': digest([[*k, semantics[k]] for k in sorted(keys)]),
            'counts': dict(Counter(r['state'] for r in chosen)),
            'by_backend': dict(Counter(r['backend'] for r in chosen)),
        }
        metadata['input_sha256'] = _batch_digest(document, name, metadata, chosen)
        document['batches'][name] = metadata
    if covered != indexed.keys():
        raise ValueError(f'uncovered language declarations: {sorted(indexed.keys() - covered)}')
    document['input_sha256'] = digest(document)
    return document



def build_stdlib_inputs(root=ROOT):
    """SpecDoc for the five documented Linux probes, independent of execution results."""
    tests = root / 'crates' / 'av' / 'tests' / 'cases'
    asm = (tests / 'stdlib_asm_972.rs').read_text(encoding='utf-8')

    def fixture(key):
        body, = re.findall(r'const ' + key + r': &str = r#"(.*?)"#;', asm, re.S)
        return body

    def grants(file, function):
        code = (tests / file).read_text(encoding='utf-8')
        body = code.split('fn ' + function + '()', 1)[1].split('\n}', 1)[0]
        capabilities = re.findall(r'"(platform\.[a-z.]+)"\.into\(\)', body)
        if not capabilities or len(capabilities) != len(set(capabilities)):
            raise ValueError(f'invalid capability list in {function}')
        return capabilities

    def spec(name, source, *, caps=None, peer=None, expect=None):
        return dict(id=name, entry='main', source=source, caps=caps or [], peer=peer,
                    expect=expect or {'exit': 0}, mode='sys' if caps else 'aggregates',
                    bucket='T-04-net' if peer else 'T-03-sys' if caps else 'T-02-core-asm',
                    backends=['av', 'ac-direct', 'a2r', 'a2py'] if caps else ['av', 'a2r', 'a2py'])

    text = fixture('TEXT_MAIN')
    if text.count('return code') != 1:
        raise ValueError('TEXT_MAIN no longer exposes its integer check')
    text = text.replace('return code', 'if (code == 83343165) { return 0 }\n    return 1')
    cases = [
        spec('core_conv_972', fixture('FROM_INT_MAIN'), expect={'value': 1111511}),
        spec('core_math_i32', """use std.math.square
use std.math.cube
fn main() int {
    if (square(7) != 49) { return 1 }
    if (cube(3) != 27) { return 2 }
    return 0
}
"""),
        spec('core_text_i32', text),
        # sys973_dirs_and_replace, plus a missing source that must leave the old bytes intact.
        spec('core_file_ops', """use std.file.create_dir
use std.file.is_dir
use std.file.write_text
use std.file.read_bytes_len
use std.file.read_text
use std.file.replace_atomic
use std.file.delete
use std.file.exists
use std.file.remove_dir
fn main() int {
    if (create_dir("p") != 0) { return 1 }
    if (create_dir("p/sub") != 0) { return 2 }
    if (!is_dir("p/sub")) { return 3 }
    if (write_text("p/sub/a.txt", "old") != 0) { return 4 }
    if (write_text("p/missing/b.txt", "new") == 0 || exists("p/missing/b.txt")) { return 5 }
    if (replace_atomic("p/missing/b.txt", "p/sub/a.txt") == 0) { return 6 }
    if (read_text("p/sub/a.txt") != "old") { return 7 }
    if (write_text("p/sub/b.txt", "new") != 0) { return 8 }
    if (replace_atomic("p/sub/b.txt", "p/sub/a.txt") != 0) { return 9 }
    if (read_bytes_len("p/sub/a.txt") != 3 || read_text("p/sub/a.txt") != "new" || exists("p/sub/b.txt")) { return 10 }
    if (delete("p/sub/a.txt") != 0) { return 11 }
    if (remove_dir("p/sub") != 0) { return 12 }
    if (exists("p/sub")) { return 13 }
    if (remove_dir("p") != 0) { return 14 }
    return 0
}
""", caps=grants('stdlib_sys_973.rs', 'sys_grants')),
        # Use the public request API to keep the original three-second GET timeout.
        spec('net_http_loopback', """use std.env.get
use std.httpclient.http_request
use std.httpclient.http_req_timeout
use std.httpclient.http_send
use std.httpclient.http_body_read_text
use std.httpclient.http_body_close
fn main() int {
    let port = get("AUTO_TEST_PORT")
    if (port == "") { return 10 }
    let url = "http://127.0.0.1:" + port + "/"
    let r = http_send(http_req_timeout(http_request("GET", url), 3000))
    if (!r.ok) { return 10 }
    if (r.status != 200) {
        let _c = http_body_close(r.body_handle)
        return 11
    }
    let b = http_body_read_text(r.body_handle, 4096)
    if (!b.ok || b.text != "hello") { return 12 }
    return 0
}
""", caps=grants('httpclient_1184.rs', 'full_grants'),
             peer={'kind': 'http_canned', 'body': 'hello', 'status': '200 OK'}),
    ]
    return {'cases': cases}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument('--inventory', type=Path)
    source.add_argument('--stdlib', action='store_true', help='write the five-case SpecDoc instead')
    parser.add_argument('--against', type=Path, help='previous language inputs for per-key drift checks')
    parser.add_argument('--out', required=True, type=Path, help='new JSON file outside the bundle')
    args = parser.parse_args()
    try:
        if args.out.resolve().is_relative_to(ROOT):
            raise ValueError('choose a new material path outside the checkout')
        if args.stdlib:
            data = build_stdlib_inputs()
            if args.against and data != json.loads(args.against.read_bytes()):
                raise ValueError('stdlib input drift')
            with args.out.open('xb') as output:
                output.write(canonical(data) + b'\n')
            print(json.dumps({'file_sha256': sha256(args.out), 'cases': len(data['cases']),
                              'rows': sum(len(c['backends']) for c in data['cases'])}))
            return
        reference = json.loads(args.against.read_bytes()) if args.against else None
        document = build_language_inputs(json.loads(args.inventory.read_bytes()), against=reference)
        with args.out.open('xb') as output:
            output.write(canonical(document) + b'\n')
        print(json.dumps({'input_sha256': document['input_sha256'], 'file_sha256': sha256(args.out),
                          'semantic_sha256': document['semantic_sha256'], 'rows': len(document['rows'])}))
    except (ValueError, KeyError, TypeError, OSError, subprocess.CalledProcessError) as error:
        parser.error(str(error))


if __name__ == '__main__':
    main()
