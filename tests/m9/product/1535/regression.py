"""PLAN-1535, second review: actual evaluation points and atomic resource publication.

Use a prepared CLI and SDK as for replay.py. --native selects the explicit
ELF build/run integration lane. Guarded calls use the prepared Rust AV as an
execution witness because the SDK does not yet support the try/finally box.
"""
import argparse
import json
import re
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from time import perf_counter

import replay
from replay import require


PLAIN = ('type C { n int }\nfn tick(mut c C) int { c.n = 2; return 40 }\n'
         'fn sum(a int,b int) int { return a + b }\nfn main() int { var c = C(0); ')
RECORD = PLAIN.replace('fn main', 'fn next(b C, a int) int { return b.n + a }\nfn main')
INCREMENT = PLAIN.replace('c.n = 2; return 40', 'c.n = c.n + 1; return c.n')
SPEC = ('spec Op { fn value() int }\n'
        'type A as Op { n int; s Str; fn value() int { return .n } }\n'
        'fn wrap(x A) Op { return x }\n'
        'fn main() int { let a=A(21,"ok".clone()); let b=wrap(a); return a.n+b.value() }\n')


def ordered_cases(examples):
    # All reads change from 0 to 2 at the instant the call is evaluated.
    for kind, prefix, read, call in [
        ('plain', PLAIN, 'c.n', 'tick(c.mut)'),
        ('owned', examples['owned-return'], 'c.s.len()', 'tick(c.mut)'),
        ('method', examples['owned-method'], 'parser.s.len()', 'parser.tick()'),
    ]:
        if kind != 'plain':
            prefix = prefix.split('let n =', 1)[0].replace(
                'fn main()', 'fn sum(a int,b int) int { return a + b }\nfn main()')
        for label, body, expected in [
            ('left', 'return sum(X, Y)', 40),
            ('right', 'return sum(Y, X)', 42),
            ('named', 'return sum(b: X, a: Y)', 40),
            ('snapshot', 'let before = X; return sum(before, Y)', 40),
            ('binary', 'return X + Y', 40),
            ('skip-and', 'if false && Y > 0 { return 1 }; return X', 0),
            ('take-and', 'if true && Y > 0 { return X }; return 1', 2),
            ('skip-or', 'if true || Y > 0 { return X }; return 1', 0),
            ('take-or', 'if false || Y > 0 { return X }; return 1', 2),
        ]:
            yield f'{kind}-{label}', prefix + body.replace('X', read).replace('Y', call) + ' }\n', expected

    # A noncommutative consumer distinguishes argument order from slot order.
    yield 'named-slots', PLAIN.replace('a + b', 'a + 2 * b') + 'return sum(b: c.n, a: tick(c.mut)) }\n', 40
    yield 'nested', INCREMENT + 'return sum(c.n, sum(tick(c.mut), c.n)) }\n', 2
    yield 'field', PLAIN + 'var b = C(0); b.n = tick(c.mut); return b.n + c.n }\n', 42
    yield 'indexed', PLAIN + 'var b = [0, 1, 2]; b[c.n] = tick(c.mut); return b[0] + c.n }\n', 42
    yield 'push', PLAIN + 'var b = List<int>.new(); b.push(tick(c.mut)); return b.remove(0) + c.n }\n', 42
    yield 'choose-skip', PLAIN + 'let b = if true { 7 } else { tick(c.mut) }; return b + c.n }\n', 7
    yield 'choose-take', PLAIN + 'let b = if false { 7 } else { tick(c.mut) }; return b + c.n }\n', 42
    yield 'else-if', PLAIN + 'if false { return 1 } else if tick(c.mut) > 0 { return c.n }; return 0 }\n', 2
    yield 'else-skip', PLAIN + 'if true { return c.n } else if tick(c.mut) > 0 { return 1 }; return 3 }\n', 0
    # A record argument may be a temporary or an independently bound root.
    yield 'group-temp', RECORD + 'return next(C(3), tick(c.mut)) }\n', 43
    yield 'earlier-root', RECORD + 'let b = C(3); return next(b, tick(c.mut)) }\n', 43
    yield 'later-view', RECORD + 'return next(a: tick(c.mut), b: c) }\n', 42
    yield 'twice', INCREMENT + 'return tick(c.mut) * 10 + tick(c.mut) }\n', 12
    # Use two different mutating functions, in reverse declaration order.
    both = INCREMENT.replace('fn main', 'fn step(mut c C) int { c.n = c.n + 2; return c.n }\nfn main')
    yield 'two-functions', both + 'return sum(step(c.mut), tick(c.mut)) }\n', 5
    # Even the broken once-only rewrite terminates thanks to the n guard.
    for label, test, expected in [('loop', 'tick(c.mut) < 3 && n < 5', 23),
                                  ('loop-short', 'n < 2 && tick(c.mut) > 0', 22)]:
        yield label, INCREMENT + f'var n = 0; for ({test}) {{ n = n + 1 }}; return n * 10 + c.n }}\n', expected


METHOD = ('type C { n int\n'
          '    mut fn tick() int { self.n = 2; return 40 } }\n'
          'fn sum(b C,a int) int { return b.n+a }\n'
          'fn main() int { var c=C(0); let b=C(2); return sum(b,c.tick()) }\n')


def witness_cases():
    yield 'method-split', METHOD, 42
    # A fresh receiver can be packed. A borrowed receiver carrying a
    # resource must not become owned by packaging it as a spec witness.
    yield 'spec-plain', SPEC.replace('; s Str', '').replace(',"ok".clone()', ''), 42
    yield 'spec-ok', SPEC.replace('return x', 'return A(21, "ok".clone())'), 42


def rejection_cases(mixed):
    yield 'method-same', METHOD.replace('sum(b,c.tick()', 'sum(c,c.tick()'), ('verify.mut-conflict', 157, 158)
    same = ('type C { n int }\nfn tick(mut c C) int { c.n = 2; return 40 }\n'
            'fn sum(b C,a int) int { return b.n+a }\n'
            'fn main() int { var c=C(0); let b=C(2); return sum(c,tick(c.mut)) }\n')
    yield 'rec-same', same, ('verify.mut-conflict', 158, 163)
    yield 'spec', SPEC, ('verify.ownership-required', 112, 113)
    yield 'spec-recv', SPEC.replace('wrap(x A)', 'wrap(x Op)'), ('verify.ownership-required', 113, 114)
    # An outer shared borrow spans the evaluation of later arguments.
    # Reversing the source order is legal, as exercised by later-view.
    for label, first in [('borrowed', 'c'), ('view', 'c.view'), ('grouped', '(c)')]:
        text = RECORD + 'return next(' + first + ', tick(c.mut)) }\n'
        at = text.index('c.mut')
        yield 'outer-' + label, text, ('verify.mut-conflict', at, at + len('c.mut'))
    yield 'computed', mixed.replace('p.mut, q', 'p.mut, P(2)'), ('verify.resource-unknown', 104, 121)
    for name, text in [
        ('return-value', mixed.replace('b P) {', 'b P) int {').replace('+ b.n }', '+ b.n; return p.n }')),
        ('return-end', mixed.replace('+ b.n }', '+ b.n; return }')),
        ('group-try', mixed.replace('p.n = p.n + b.n', 'try { p.n = p.n + b.n } catch e { p.n = 0 }')),
        ('return-early', mixed.replace('{ p.n =', '{ if p.n < 0 { return }; p.n =')),
    ]:
        yield name, text, ('verify.resource-unknown', text.index('bump('), text.index('\nfn main'))


def check_source(key, text, trace):
    replay.check_trace(key, trace, text)
    require('CHECKED-RESOURCES 14\n' in trace, key)
    # The query describes the unmodified source even for a skipped RHS.
    if 'tick(c.mut)' in text:
        root = re.search(r'^DECL (\d+) 4 c ', trace, re.M)[1]
        actual = re.findall(r'^ACCESS 0 (\d+)\.\.(\d+) def=(\d+) slot=0 arg=0 (\d+)\.\.(\d+) '
                            rf'root={root} gen=1 exclusive ', trace, re.M)
        expected = []
        for call in re.finditer(r'(tick|step)\((c\.mut)\)', text):
            target = re.search(rf'^DECL (\d+) 1 {call[1]} ', trace, re.M)[1]
            expected.append(tuple(map(str, (*call.span(), target, *call.span(2)))))
        require(actual == expected, (key, trace))
    if key.startswith('spec-'):
        root = re.search(r'^DECL (\d+) 3 a ', trace, re.M)[1]
        wrap = re.search(r'^DECL (\d+) 1 wrap ', trace, re.M)[1]
        require(re.search(rf'^ACCESS 0 .* def={wrap} slot=0 .* root={root} gen=1 shared ', trace, re.M), trace)
    if key.startswith('method-'):
        method = re.search(r'^DECL (\d+) 9 tick ', trace, re.M)[1]
        start = text.index('.tick()') + 1
        require(f'USE {method} tick 0 {start}..{start + 4}\n' in trace, (key, trace))
    if 'sum(b: ' in text:
        call = text.index('sum(b: ')
        require(re.findall(rf'^ARG 0 {call}\.\.\d+ (\d+) 0 ', trace, re.M) == ['1', '0'], trace)


def run_one(args, manifest, item):
    start = perf_counter()
    key, text, expected = item
    base = args.out / key
    if args.native:
        replay.native_case(args, item, manifest)
        abc, = (base / 'cache').rglob('s.abc')
        receipt = json.loads((base / 'receipt.json').read_bytes())
        require(receipt['abc_sha256'] == replay.sha(abc.read_bytes()), key)
    else:
        replay.candidate(args, item, manifest)
        trace = (base / 'trace/report.txt').read_text()
        if isinstance(expected, int):
            check_source(key, text, trace)
        else:
            require('aac.semantic-facts/' not in trace, trace)
    return key, perf_counter() - start


def guarded_call(args, manifest, key, operands, expected):
    start = perf_counter()
    base = args.out / key
    project = base / 'project'
    project.mkdir(parents=True)
    text = (PLAIN + 'var result = 0; try { result = sum(' + operands +
            ') } catch e { result = 1 }; return result }\n')
    (project / 'main.at').write_text(text)
    rc, rec, raw, abc = replay.run_cli(args, base, project, 'check', manifest)
    require(rc == 0 and rec['verdict'] == 'clean' and rec['ok'] and not abc and raw.startswith('hir('), rec)
    check_source(key, text, replay.raw_probe(args, project, base / 'trace', 'resources'))
    replay.check_generator_av(args, project, base / 'cl', expected)
    return key, perf_counter() - start


def edit_sequence(args, manifest, examples, bad):
    start = perf_counter()
    base = args.out / ('edit-' + bad)
    project = base / 'project'
    project.mkdir(parents=True)
    replay.replay_edit(args, base, project, manifest, examples, 'mixed', bad)
    trace = (base / 'mixed-1/facts/report.txt').read_text()
    require('CHECKED-RESOURCES' not in trace and 'aac.semantic-facts/' not in trace, trace)
    return base.name, perf_counter() - start


def module_controls(args, computed):
    start = perf_counter()
    base = args.out / 'module'
    project = base / 'project'
    project.mkdir(parents=True)
    (project / 'extra.at').write_text('// 中文\nfn main() int { return 30 }\n')
    text = '// 原文\n' + computed.replace('fn main(', 'fn step(')
    (project / 'main.at').write_text(text)
    lo = text.encode().index(b'bump(p.mut')
    hi = lo + len(b'bump(p.mut, P(2))')
    for mode in ('verify', 'mir', 'resources'):
        report = replay.raw_probe(args, project, base / mode, mode, inventory='extra\nmain')
        require(report.startswith(f'ERROR verify.resource-unknown 1 {lo}..{hi} verify ') and
                'ACCESS ' not in report and 'CHECKED-RESOURCES' not in report, report)
    low = replay.raw_probe(args, project, base / 'low', 'resources', 1, inventory='extra\nmain')
    require(low.startswith('ERROR resource.semantic ') and 'ACCESS ' not in low and
            'CHECKED-RESOURCES' not in low, low)
    return 'module', perf_counter() - start


def main():
    start = perf_counter()
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('cli', 'sdk', 'out'):
        parser.add_argument('--' + name, type=Path, required=True)
    parser.add_argument('--native', action='store_true')
    parser.set_defaults(baseline=False)
    args = parser.parse_args()
    require(all(x.is_absolute() for x in (args.cli, args.sdk, args.out)), 'absolute paths')
    manifest = json.loads((args.sdk / 'sdk-manifest.json').read_bytes())
    require(manifest['schema'] == 'm8.aace-sdk/1' and manifest['frontend_mode'] == 'generated-auto-av'
            and manifest['handwritten_syntax_files'] == manifest['race_crates_count'] == 0, manifest)
    identity = replay.package.validate_sdk_dir(args.sdk)
    require(identity['valid'], identity)
    args.out.mkdir()
    examples = {key: text for key, text, _ in replay.oracle_cases(replay.sources())}
    mixed = examples['mixed']
    items = [*ordered_cases(examples), *witness_cases(), ('mixed', mixed, 42)]
    edits = {'mixed': (mixed, 42)}
    if not args.native:
        for key, text, expected in rejection_cases(mixed):
            edits[key] = text, expected
            items.append((key, text, expected))
    with ThreadPoolExecutor(max_workers=6 if args.native else 12) as pool:
        checks = []
        if not args.native:
            checks += [pool.submit(edit_sequence, args, manifest, edits, bad)
                       for bad in ('computed', 'return-value')]
            checks += [pool.submit(guarded_call, args, manifest, 'try-left', 'c.n, tick(c.mut)', 40),
                       pool.submit(guarded_call, args, manifest, 'try-right', 'tick(c.mut), c.n', 42),
                       pool.submit(module_controls, args, edits['computed'][0])]
        checks += [pool.submit(run_one, args, manifest, item) for item in items]
        times = dict(check.result() for check in checks)
    require(len(times) == len(checks), 'duplicate test id')
    times['total'] = perf_counter() - start
    (args.out / 'times.json').write_text(json.dumps(times, indent=2))
    print(json.dumps(times))
    require(max(times.values()) <= 10, 'time budget exceeded')


if __name__ == '__main__':
    main()
