"""PLAN-1535 r7, AC-01/03. Receiver aliasing and live field views at call sites.

Use a prepared --cli, --sdk and a fresh --out as for replay.py. Run --native
separately to build and execute the accepted programs through the SDK bridge.
"""
import argparse
import json
import re
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from time import perf_counter

import replay
from replay import require


BUMP = 'type P { n int; mut fn bump(b P) { self.n = self.n + b.n } }\n'
MAIN = 'fn main() int { var p = P(21); let q = P(21); '
SUM = 'type P { n int; fn sum(n int) int { return self.n + n }'
METHODS = SUM + '; mut fn tick() int { self.n = 2; return 40 } }\n'
PROXY = ('type C { n int }\nfn tick(mut c C) int { c.n = 2; return 40 }\n'
         'fn sum(a int,b int) int { return a + b }\n'
         'fn next(b C, a int) int { return b.n + a }\n'
         'fn proxy(c C) C { return c }\nfn main() int { var c = C(0); ')
TEXT = ('type C { s Str }\nfn tick(mut c C) int { c.s = "ok".clone(); return 40 }\n'
        'fn sum(a str,b int) int { return a.len() + b }\n'
        'fn main() int { var c = C("".clone()); ')
TICK = ('tick(c.mut)', [(0, 'c.mut', 'c', 'exclusive')])
MUT_P = (-1, 'p', 'p', 'exclusive')


def conflict(text, call, occurrence):
    # The last occurrence within the original call is the second access.
    start = text.encode().index(call.encode()) + call.rindex(occurrence)
    return 'verify.mut-conflict', start, start + len(occurrence)


def receiver_cases():
    # Each explicit argument keeps its own span, including .view or grouping,
    # excluding the name in a named argument. The receiver has no formal slot.
    for label, pattern in [('plain', '{}'), ('view', '{}.view'), ('group', '({})'), ('named', 'b: {}')]:
        for root in ('p', 'q'):
            arg = pattern.format(root)
            call = f'p.bump({arg})'
            text = BUMP + MAIN + call + '; return p.n }\n'
            expr = arg.removeprefix('b: ')
            if root == 'p':
                yield 'alias-' + label, text, conflict(text, call, expr), []
            else:
                yield 'other-' + label, text, 42, [(call, [MUT_P, (0, expr, 'q', 'shared')])]

    shared = 'type P { n int; fn bump(b P) int { return self.n + b.n } }\n'
    yield 'shared', shared + MAIN + 'return p.bump(p) }\n', 42, [
        ('p.bump(p)', [(-1, 'p', 'p', 'shared'), (0, 'p', 'p', 'shared')])]
    scalar = BUMP.replace('b P', 'b int').replace('b.n', 'b')
    yield 'scalar', scalar + MAIN + 'p.bump(p.n); return p.n }\n', 42, [('p.bump(p.n)', [MUT_P])]
    repeat = BUMP + MAIN.replace('var p = P(21)', 'var p = P(0)')
    yield 'repeat', repeat + 'p.bump(q); p.bump((q)); return p.n }\n', 42, [
        ('p.bump(q)', [MUT_P, (0, 'q', 'q', 'shared')]),
        ('p.bump((q))', [MUT_P, (0, '(q)', 'q', 'shared')])]

    free = 'type P { n int }\nfn bump(mut a P, b P) { a.n = a.n + b.n }\n' + MAIN
    text = free + 'bump(p.mut,p); return p.n }\n'
    yield 'free-alias', text, conflict(text, 'bump(p.mut,p)', 'p'), []
    yield 'free-other', free + 'bump(p.mut,q); return p.n }\n', 42, [
        ('bump(p.mut,q)', [(0, 'p.mut', 'p', 'exclusive'), (1, 'q', 'q', 'shared')])]

    text = METHODS + MAIN + 'return p.sum(p.tick()) }\n'
    yield 'nested-alias', text, conflict(text, 'p.sum(p.tick())', 'p'), []
    yield 'nested-other', text.replace('P(21)', 'P(2)').replace('p.sum', 'q.sum'), 42, [
        ('q.sum(p.tick())', [(-1, 'q', 'q', 'shared')]), ('p.tick()', [MUT_P])]

    # With an explicit argument, the binder emits a mapping for the inner
    # call. Compare both mapping forms with the receiver-only case above.
    both = MAIN.replace('let q', 'var q').replace('P(21)', 'P(2)')
    free_tick = SUM + ' }\nfn tick(mut c P) int { c.n = 2; return 40 }\n'
    for label, declarations, inner, access in [
        ('explicit', METHODS.replace('tick()', 'tick(x int)'), 'p.tick(0)', MUT_P),
        ('free', free_tick, 'tick(p.mut)', (0, 'p.mut', 'p', 'exclusive')),
    ]:
        call = f'p.sum({inner})'
        text = declarations + both + 'return ' + call + ' }\n'
        yield f'nested-{label}-alias', text, conflict(text, call, access[1]), []
        yield f'nested-{label}-other', text.replace('p.sum', 'q.sum'), 42, [
            (f'q.sum({inner})', [(-1, 'q', 'q', 'shared')]), (inner, [access])]

    # A completed read does not keep the receiver borrowed through the RHS.
    yield 'scalar-first', METHODS + MAIN + 'return p.n + p.tick() }\n', 61, [('p.tick()', [MUT_P])]
    yield 'mut-first', METHODS + MAIN + 'return p.tick() + p.sum(0) }\n', 42, [
        ('p.tick()', [MUT_P]), ('p.sum(0)', [(-1, 'p', 'p', 'shared')])]


def projection_cases():
    # proxy returns a value. Its argument is no longer live in next.
    yield 'proxy-other', PROXY + 'let b=C(2); return next(proxy(b), tick(c.mut)) }\n', 42, [
        ('proxy(b)', [(0, 'b', 'b', 'shared')]), TICK]
    borrow = ('proxy(c)', [(0, 'c', 'c', 'shared')])
    yield 'proxy-same', PROXY + 'return next(proxy(c), tick(c.mut)) }\n', 40, [borrow, TICK]
    yield 'proxy-local', PROXY + 'let b=proxy(c); return next(b, tick(c.mut)) }\n', 40, [
        borrow, ('next(b, tick(c.mut))', [(0, 'b', 'b', 'shared')]), TICK]

    field = (0, 'd.s', 'd', 'shared')
    other = TEXT + 'let d=C("ab".clone()); '
    yield 'field-other', other + 'return sum(d.s, tick(c.mut)) }\n', 42, [
        ('sum(d.s, tick(c.mut))', [field]), TICK]
    yield 'field-local', other + 'let n=tick(c.mut); return sum(d.s, n) }\n', 42, [
        TICK, ('sum(d.s, n)', [field, (1, 'n', 'n', 'shared')])]
    text = TEXT + 'return sum(c.s, tick(c.mut)) }\n'
    yield 'field-alias', text, conflict(text, 'tick(c.mut)', 'c.mut'), []
    yield 'field-copy', TEXT + 'return sum(c.s.clone(), tick(c.mut)) }\n', 40, [TICK]


def check_accesses(key, text, trace, groups):
    # The declarations are assigned by the binder. Match their actual IDs,
    # plus the exact original call, receiver/argument and local use sites.
    def decl(kind, name):
        row, = re.findall(rf'^DECL (\d+) {kind} {name} 0 ', trace, re.M)
        return row

    owner = decl('1', 'main')
    source = text.encode()
    require('CHECKED-RESOURCES 14\n' in trace, (key, trace))
    require(trace.count('\nACCESS ') == sum(len(rows) for _, rows in groups), (key, trace))
    for call, expected in groups:
        start = source.index(call.encode())
        span = f'0 {start}..{start + len(call)}'
        depth = 0
        split_at = -1
        for idx, ch in enumerate(call):
            if ch == '(':
                if depth == 0 and idx > 0:
                    split_at = idx
                    break
                depth += 1
            elif ch == ')':
                depth -= 1
        callee = call[:split_at]
        name = callee.split('.')[-1]
        target = decl('9' if '.' in callee else '1', name)
        at = start + len(callee) - len(name)
        require(f'USE {target} {name} 0 {at}..{at + len(name)}\n' in trace, (key, trace))
        actual = [row for row in trace.splitlines() if row.startswith(f'ACCESS {span} ')]
        require(len(actual) == len(expected), (key, call, trace))
        for row, (slot, expr, root, action) in zip(actual, expected):
            lo = start if slot == -1 else start + call.index(expr, split_at + 1)
            arg = f'0 {lo}..{lo + len(expr)}'
            binding = decl('[34]', root)
            use = lo + expr.index(root)
            require(f'USE {binding} {root} 0 {use}..{use + len(root)}\n' in trace, (key, trace))
            if slot >= 0:
                require(f'ARG {span} {slot} {arg}\n' in trace, (key, trace))
            prefix = f'ACCESS {span} def={target} slot={slot} arg={arg} root={binding} gen=1 {action}'
            expected_owner = '-1' if action == 'move' else owner
            require(re.fullmatch(re.escape(prefix) + rf' last=\d+ owner={expected_owner}', row), (key, prefix, row))


def exercise(args, manifest, cases, key):
    text, expected, groups = cases[key]
    item = key, text, expected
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
            check_accesses(key, text, trace, groups)
        else:
            require('aac.semantic-facts/' not in trace, trace)


def recover(args, manifest, cases, good, bad):
    base = args.out / ('restore-' + good)
    project = base / 'project'
    project.mkdir(parents=True)
    examples = {key: cases[key][:2] for key in (good, bad)}
    replay.replay_edit(args, base, project, manifest, examples, good, bad)
    rejected = (base / f'{good}-1/facts/report.txt').read_text()
    require('CHECKED-RESOURCES' not in rejected and 'aac.semantic-facts/' not in rejected, rejected)
    restored = (base / f'{good}-2/facts/report.txt').read_text()
    check_accesses(good, cases[good][0], restored, cases[good][2])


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
    items = [*receiver_cases(), *projection_cases()]
    cases = {key: (text, result, groups) for key, text, result, groups in items}
    require(len(cases) == len(items), 'duplicate test id')
    jobs = [(key, exercise, key) for key, (_, result, _) in cases.items()
            if not args.native or isinstance(result, int)]
    if not args.native:
        jobs += [('restore-' + good, recover, good, bad) for good, bad in [
            ('other-plain', 'alias-plain'), ('nested-other', 'nested-alias'), ('field-other', 'field-alias')]]

    def timed(job):
        key, action, *params = job
        before = perf_counter()
        try:
            action(args, manifest, cases, *params)
        except Exception as error:
            return key, perf_counter() - before, repr(error)
        return key, perf_counter() - before, None

    with ThreadPoolExecutor(max_workers=6 if args.native else 10) as pool:
        results = list(pool.map(timed, jobs))
    times = {key: elapsed for key, elapsed, _ in results}
    failures = {key: reason for key, _, reason in results if reason is not None}
    times['total'] = perf_counter() - start
    (args.out / 'times.json').write_text(json.dumps(times, indent=2))
    print(json.dumps(times))
    require(not failures, failures)
    require(max(times.values()) <= 10, 'time budget exceeded')


if __name__ == '__main__':
    main()
