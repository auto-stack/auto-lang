"""Exercise the bound resource gate and its independent MIR consumer.

Only accepts a prepared CLI/SDK. --baseline checks and records
the historical failures using the signed 1510 SDK. Use --native for the
separate, explicit positive native build/execute integration checks.
"""
import argparse
import ast
import hashlib
import json
import os
import re
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess
import sys
from time import perf_counter

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import m8_b4_safety_amp_verify as b4
import m8_sdk_package as package

SAFETY = ROOT / "scripts/m8_b4_safety_amp_verify.py"
BORROWS = ROOT / "crates/auto-lang/test/cases/language/12_ownership/borrows-moves.case.ad"
LOCK = {
    "s1338_move_reinit": "16de2cc5a6fb190b0a58573271adef00bf9bf2d5b0ba876e5f6a1e4522e6194d",
    "s1338_try_finally_cleanup": "a6141dff52cf958c54f5ab926012eb025660f6db963f15ef20886e0e6bb13431",
    "s1338_neg_use_after_move": "f575d8dd39ebecd803dbc5b92e282d4276b2a12cc12e10459e5137946a25124c",
    "s1338_neg_immutable_write": "2f73c70ef2be831fa99f5c838003a8d4cd01219d14d508603ddb6b4d2e238135",
    "mut-reborrow": "d6a1703e6f9e136f53197b3c4a5c036cf1630a3bd343a9a69ec624effbadf7de",
    "mut-alias-rejected": "daeb99a19701c68c91d86da8edf5d16e423da5a56bb614a4e25be168255d0f7e",
}
CONCRETE = """type A { n int
 fn value() int { return .n } }
fn get(a A) int { return a.value() }
fn main() int { let a = A { n: 42 }
 let x = get(a)
 return get(a) }
"""


def require(ok, msg):
    if not ok:
        raise ValueError(msg)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def sources():
    node, = [x for x in ast.parse(SAFETY.read_bytes()).body
             if isinstance(x, ast.AnnAssign) and x.target.id == 'FROZEN_SOURCES']
    cases = {k: v['main.at'] for k, v in ast.literal_eval(node.value).items() if k in LOCK}
    for key in ('mut-reborrow', 'mut-alias-rejected'):
        _, tail = BORROWS.read_bytes().split(f'id: "av.parity.1086.{key}"\n'.encode())
        cases[key] = tail.split(b'```auto\n', 1)[1].split(b'```', 1)[0].decode()
    require({k: sha(v.encode()) for k, v in cases.items()} == LOCK, 'source drift')
    for mode in ('view', 'move'):
        text = CONCRETE if mode == 'view' else CONCRETE.replace('get(a A)', 'get(move a A)')
        for n in (1, 2):
            body = text if n == 2 else text.replace(' let x = get(a)\n', '')
            cases[f'{mode}-{n}'] = body
            if mode == 'move':
                cases[f'explicit-{n}'] = body.replace('get(a)', 'get(a.move)')
    return cases


def run_cli(args, base, project, cmd, manifest, shared=None):
    lane = base / cmd
    lane.mkdir()
    cache = shared or lane / 'cache'
    existing = set(cache.rglob('*'))
    output = lane / 'must-not-exist.elf'
    argv = [args.cli, '--ace-impl=auto', '--sdk-root', args.sdk, '--cache-dir',
            cache, cmd, '--project', project]
    if cmd == 'build':
        argv += ['--out', output]
    proc = subprocess.run(argv, cwd=lane, capture_output=True, timeout=10)
    (lane / 'receipt.json').write_bytes(proc.stdout)
    (lane / 'stderr').write_bytes(proc.stderr)
    rec = json.loads(proc.stdout)
    require(rec['schema'] == 'm8.aace-cli-receipt/1' and rec['command'] == cmd and
            rec['ace_impl'] == 'auto' and rec['origin'] == 'cli_flag' and rec['sdk_probed']
            and rec['target_triple'] == manifest['target_triple']
            and rec['sdk_digest'] == manifest['sdk_digest']
            and rec['tool_sha256'] == {k: v['sha256'] for k, v in manifest['tools'].items()}
            and rec['race_invocations'] == rec['project_rs_invocations'] == 0, 'CLI identity')
    require(not output.exists(), f'unexpected output in {lane}')
    report_name = {'check': 'check-report.txt', 'run': 'run-compile.txt', 'build': 'build-compile.txt'}[cmd]
    report, = set(cache.rglob(report_name)) - existing
    abc = set(cache.rglob('*.abc')) - existing
    return proc.returncode, rec, report.read_text(), abc


def stored_records(key, plain, resource, body, resource_body=None, original='return x'):
    # Both callers read the source after wrap. A borrowed resource must
    # fail on the RHS that would create an owner, before the return.
    copy = plain.replace(original, body, 1)
    escape = resource.replace(original, resource_body or body, 1)
    require(copy != plain and escape != resource, key)
    at = escape.encode().index(b'= x;') + 2
    yield 'store-' + key, copy, 42
    yield 'escape-store-' + key, escape, ('verify.ownership-required', at, at + 1)


def record_consumers(plain, resource):
    # These operations transfer a record into an owning slot even when
    # their HIR path does not pass through let or a normal return.
    for key, body, at in (
        ('arm', 'let opt = Some(1); is opt { Some(v) -> return x; None -> return x }', 109),
        ('push', 'var xs = List<A>.new(); xs.push(x); return xs.remove(0)', 95),
        ('insert', 'var xs = List<A>.new(); xs.insert(0,x); return xs.remove(0)', 99),
        ('set', 'var xs = List<A>.new(); xs.push(A(0)); xs.set(0, x); return xs.remove(0)', 125),
        ('literal', 'var xs = [x]; return xs.remove(0)', 73),
    ):
        yield 'store-' + key, plain.replace('return x', body, 1), 42
        source = resource.replace('return x', body.replace('A(0)', 'A(0, "s".clone())'), 1)
        require(source.encode()[at:at + 1] == b'x', key)
        yield 'escape-store-' + key, source, ('verify.ownership-required', at, at + 1)
    for key, body, at in (('local', 'let y = x.item; return y', 75), ('ret', 'return x.item', 74)):
        source = resource.replace('wrap(x A)', 'wrap(x Boxed)').replace('return x', body, 1)
        source = source.replace('wrap(a)', 'wrap(Boxed(a.move))').replace('x.n + a.n', 'x.n + 21')
        require(source.encode()[at:at + 6] == b'x.item', key)
        yield 'escape-child-' + key, source, ('verify.ownership-required', at, at + 6)


def oracle_cases(seed):
    # Numeric values and diagnostic positions are independent of the compiler.
    # All offsets are UTF-8 byte offsets in the original module.
    expected = {
        'mut-reborrow': 42, 'mut-alias-rejected': ('verify.mut-conflict', 121, 126),
        's1338_move_reinit': 12, 's1338_try_finally_cleanup': 20,
        's1338_neg_use_after_move': ('mir.use-after-move', 132, 141),
        's1338_neg_immutable_write': ('verify.immutable-write', 35, 36),
        'view-1': 42, 'view-2': 42,
        'move-1': ('verify.ownership-required', 137, 138),
        'move-2': ('verify.ownership-required', 138, 139),
        'explicit-1': ('mir.ownership-required', 138, 143),
        'explicit-2': ('mir.ownership-required', 139, 144),
    }
    for key in seed:
        yield key, seed[key], expected[key]
    mut = seed['mut-reborrow']
    alias = seed['mut-alias-rejected']
    yield 'immutable-parameter', mut.replace('mut p P', 'p P').replace('p.mut', 'p'), (
        'verify.immutable-write', 32, 33)
    yield 'immutable-argument', mut.replace('var p', 'let p'), ('verify.immutable-write', 88, 93)
    yield 'missing-mut', mut.replace('p.mut', 'p'), ('verify.resource-unknown', 88, 89)
    yield 'shared-while-exclusive', alias.replace('mut b P', 'b P').replace(
        '; b.n = b.n + 2', '').replace('p.mut, p.mut', 'p.mut, p'), ('verify.mut-conflict', 102, 103)
    yield 'named-conflict', alias.replace('p.mut, p.mut', 'b: p.mut, a: p.mut'), (
        'verify.mut-conflict', 127, 132)
    distinct = alias.replace('bump(p.mut, p.mut)', 'var q = P(1); bump(p.mut, q.mut)').replace(
        'return p.n', 'return p.n + q.n')
    yield 'distinct', distinct, 45
    yield 'named', distinct.replace('p.mut, q.mut', 'b: q.mut, a: p.mut'), 45
    mixed = ('type P { n int }\nfn bump(mut p P, b P) { p.n = p.n + b.n }\n'
             'fn main() int { var p = P(40); let q = P(2); bump(p.mut, q); return p.n }\n')
    yield 'mixed', mixed, 42
    collision = mixed.replace('b P', '__in_0 P').replace('b.n', '__in_0.n')
    yield 'mixed-in-0', collision, 42
    yield 'mixed-in-1', collision.replace('__in_0', '__in_1'), 42
    yield 'mixed-in-alias', collision.replace('p.mut, q', 'p.mut, p'), ('verify.mut-conflict', 126, 127)
    readback = mixed.replace('return p.n', 'return p.n + 10 * q.n')
    # The original mixed call and declaration are rows 113 and 16.
    # User bindings with both generated spellings must remain distinct.
    yield 'mixed-result-names', readback.replace('q', '__mut_result_113') + 'type __MutResult_16 { n int }\n', 62
    first = readback.replace('mut p P, b P', 'b P, mut p P')
    yield 'mixed-read-first', first.replace('p.mut, q', 'q, p.mut'), 62
    yield 'mixed-named', readback.replace('p.mut, q', 'b: (q), p: (p.mut)'), 62
    yield 'mixed-named-mut-first', first.replace('p.mut, q', 'p: p.mut, b: q'), 62
    yield 'mixed-alias', mixed.replace('p.mut, q', 'p.mut, p'), ('verify.mut-conflict', 116, 117)
    yield 'mixed-read-alias', first.replace('p.mut, q', 'p, p.mut'), ('verify.mut-conflict', 112, 117)
    yield 'mixed-named-alias', mixed.replace('p.mut, q', 'b: p, p: (p.mut)'), ('verify.mut-conflict', 118, 125)
    yield 'mixed-readonly-write', mixed.replace('p.n = p.n + b.n', 'b.n = b.n + p.n'), (
        'verify.immutable-write', 41, 42)
    yield 'single-named', mut.replace('p.mut', 'p: p.mut'), 42
    yield 'single-group', mut.replace('p.mut', '(p.mut)'), 42
    disambiguate = mut.replace('bump(p.mut); return p.n',
        'var q = P(1); bump(p: ((q.mut))); return p.n + 10 * q.n')
    yield 'single-named-group', disambiguate, 70
    yield 'immutable-group', mut.replace('var p', 'let p').replace(
        'p.mut', 'p: ((p.mut))'), ('verify.immutable-write', 91, 100)
    yield 'missing-group', mut.replace('p.mut', 'p: (p)'), ('verify.resource-unknown', 91, 94)
    yield 'paired-group', distinct.replace('p.mut, q.mut', '(p.mut), q.mut'), 45
    reversed_slots = distinct.replace('p.mut, q.mut', 'b: (q.mut), a: ((p.mut))').replace(
        'b.n + 2', 'b.n + 5').replace('return p.n + q.n', 'return p.n + 10 * q.n')
    yield 'paired-named-group', reversed_slots, 102
    yield 'paired-group-conflict', alias.replace(
        'p.mut, p.mut', 'b: (p.mut), a: ((p.mut))'), ('verify.mut-conflict', 129, 138)
    yield 'retry', distinct.replace('; return p.n', '; bump(q.mut, p.mut); return p.n'), 49
    generation = ('type P { n int }\nfn copy(p P) P { return p }\nfn get(p P) int { return p.n }\n'
                  'fn main() int { var p = P(42); p = copy(p); return get(p) }')
    yield 'copy-before-reset', generation, 42
    yield 'repeat-reset', generation.replace('return get(p)', 'p = copy(p); return get(p)'), 42
    escape = mut.replace('fn main()', 'type A { s Str }\nfn wrap(x A) A { return x }\nfn main()')
    yield 'mut-escape', escape, ('verify.ownership-required', 93, 94)
    yield 'utf8-mut-escape', '// 中文\n' + escape, ('verify.ownership-required', 103, 104)
    yield 'implicit-transfer', 'fn main() int { let x = "abc".clone(); let y = x; return x.len() }\n', (
        'mir.use-after-move', 57, 64)
    after_move = seed['s1338_neg_use_after_move']
    # The writeback pass changes the size of the function and call. A later
    # transfer diagnostic still belongs to the original source.
    single = mut.split("fn main()", 1)[0] + after_move.replace(
        'fn main() int {', 'fn main() int { var p = P(40); bump(p.mut); ')
    yield 'mut-then-move', single, ('mir.use-after-move', 213, 222)
    yield 'mut-then-reset', single.replace('return a + msg.len()',
        'msg = "ok".clone()\n    return a + msg.len() + p.n'), 49
    group = '// 中文\n' + distinct.split("fn main()", 1)[0] + after_move.replace(
        'fn main() int {', 'fn main() int { var p = P(40); var q = P(1); bump(p.mut, q.mut);')
    yield 'utf8-group-then-move', group, ('mir.use-after-move', 269, 278)
    yield 'utf8-group-then-reset', group.replace('return a + msg.len()',
        'msg = "ok".clone()\n    return a + msg.len() + p.n + q.n'), 52
    branch = after_move.replace('return a', 'if a > 0 { msg = "hello".clone() }\n    return a')
    yield 'reset-one', branch, ('mir.use-after-move', 171, 180)
    yield 'reset-both', branch.replace(' }\n    return a', ' } else { msg = "abcd".clone() }\n    return a'), 10
    for key in ('mut-alias-rejected', 's1338_neg_use_after_move', 's1338_neg_immutable_write'):
        prefix = '// 中文\n'
        shift = len(prefix.encode())
        code, lo, hi = expected[key]
        yield 'utf8-' + key, prefix + seed[key], (code, lo + shift, hi + shift)
    yield 'wrapped', seed['move-2'].replace('get(a)', 'get((a))'), ('verify.ownership-required', 138, 141)
    same = ('type A { n int }\nfn sum(a A, b A) int { return a.n + b.n }\n'
            'fn main() int { let x = A(21); return sum(x, x) }\n')
    # Mirror both ways of consuming a mutating method's return from the
    # two original SSE parser cases. The updated Str field stays readable.
    tick = ('type C { s Str\n    mut fn tick() int { self.s = "ok".clone(); return 40 } }\n'
            'fn main() int { var parser = C("".clone()); let n = parser.tick(); return n + parser.s.len() }\n')
    yield 'owned-method', tick, 42
    yield 'owned-method-discard', tick.replace('let n = parser.tick(); return n',
                                              'parser.tick(); return 40'), 42
    yield 'owned-method-names', tick.replace('self.s =', 'let __s = 40; self.s =').replace(
        'return 40', 'return __s'), 42
    yield 'owned-return', ('type C { s Str }\nfn tick(mut c C) int { c.s = "ok".clone(); return 40 }\n'
                           'fn main() int { var c = C("".clone()); let n = tick(c.mut); return n + c.s.len() }\n'), 42
    yield 'single-local-name', ('type P { n int }\n'
        'fn bump(mut p P) { let __mp_bump = 2; p.n = p.n + __mp_bump }\n'
        'fn main() int { var p = P(40); bump(p.mut); return p.n }\n'), 42
    yield 'mut-owned-child', ('type Child { s Str }\ntype P { n int; child Child }\ntype Q { n int }\n'
        'fn bump(mut p P, b Q) { p.n = p.n + b.n }\n'
        'fn main() int { var p = P(40, Child("hi".clone())); let q = Q(2); bump(p.mut, q); return p.n }\n'), (
        'verify.resource-unknown', 76, 83)
    yield 'shared-pair', same, 42
    pair = ('type A { s Str }\nfn duplicate(a A, move b A) int { return a.s.len() + b.s.len() }\n'
            'fn main() int { let x = A("abc".clone()); return duplicate(x, x.move) }\n')
    yield 'share-then-transfer', pair, ('verify.mut-conflict', 144, 150)
    yield 'transfer-then-share', pair.replace('a A, move b A', 'move a A, b A').replace(
        'x, x.move', 'x.move, x'), ('verify.mut-conflict', 149, 150)
    transfer = ('type P { text Str }\nfn consume(move p P) int { if p.text == "ok" { return 42 }; return 0 }\n'
                'fn main() int { let p = P("ok".clone()); return consume(p.move) }\n')
    yield 'resource-move', transfer, 42
    yield 'resource-fresh', transfer.replace('p.move', 'P("ok".clone())'), 42
    yield 'resource-bare', transfer.replace('p.move', 'p'), ('verify.ownership-required', 147, 148)
    yield 'resource-twice', transfer.replace('return consume(p.move)',
        'let prev = consume(p.move); return consume(p.move)'), ('mir.use-after-move', 176, 181)
    yield 'escape-local-transfer', transfer.replace('fn main',
        'fn take(x P) int { let y = x; return consume(y.move) }\nfn main').replace(
        'return consume(p.move)', 'let x = take(p); return p.text.len()'), ('verify.ownership-required', 118, 119)
    borrowed = ('type P { text Str }\nfn eat(move p P) int { return p.text.len() }\n'
                'fn forward(x P) int { return eat(x.move) }\n'
                'fn main() int { let p = P("hi".clone()); return forward(p) }\n')
    yield 'moved-parameter', borrowed, ('verify.ownership-required', 99, 104)
    for op, decl, result in [('aggregate', 'Boxed { return Boxed { item: x } }', 'x.item'),
                             ('identity', 'A { return x }', 'x')]:
        src = ('type A { n int }\ntype Boxed { item A }\nfn wrap(x A) ' + decl + '\n'
               'fn main() int { let a = A { n: 21 }; let x = wrap(a); return ' + result + '.n + a.n }\n')
        yield op, src, 42
        nested = src.replace('type A { n int }',
            'type Child { n int }\ntype A { child Child; extra int }').replace(
            'A { n: 21 }', 'A { child: Child(21), extra: 4 }').replace('.n + a.n', '.child.n + a.child.n')
        yield 'nested-' + op, nested, 42
        escape = src.replace('n int', 'n int; s Str').replace('n: 21', 'n: 21, s: "text".clone()')
        at = 88 if op == 'aggregate' else 70
        yield 'escape-' + op, escape, ('verify.ownership-required', at, at + 1)
        nested_escape = nested.replace('n int', 'n int; s Str').replace('Child(21)', 'Child(21, "text".clone())')
        at = 126 if op == 'aggregate' else 108
        yield 'nested-escape-' + op, nested_escape, ('verify.ownership-required', at, at + 1)
        if op == 'aggregate':
            yield from stored_records('aggregate', src, escape, 'let y = x; return Boxed { item: y }',
                                      original='return Boxed { item: x }')
            continue
        yield from record_consumers(src, escape)
        yield from stored_records('let', src, escape, 'let y = x; return y')
        yield from stored_records('var', src, escape, 'var y = x; return y')
        yield from stored_records('nested', nested, nested_escape, 'let y = x; return y')
        yield from stored_records('assign', src, escape, 'var y = A(1); y = x; return y',
                                  'var y = A(1, "abc".clone()); y = x; return y')
        yield from stored_records('field', src, escape, 'var b = Boxed(A(0)); b.item = x; return b.item',
                                  'var b = Boxed(A(0, "s".clone())); b.item = x; return b.item')


def raw_probe(args, project, lane, mode, steps=200000000, inventory='main', expect_abc=False):
    lane.mkdir()
    report, abc = lane / 'report.txt', lane / 'program.abc'
    env = dict(A2X_RT_BUDGET='2199023255552', AAC1047_STEPS=str(steps),
               AAC1047_PROJECT=str(project), AAC1047_PACKAGE='main',
               AAC1047_SYS_TARGET='Linux', AAC1047_INVENTORY=inventory,
               AAC1047_OUTPUT=str(report), AAC1047_TYPED='1', AAC1047_HIR=mode,
               AAC1055_ABC=str(abc))
    proc = subprocess.run([args.sdk / 'bin/aac1053-compile.exe'], cwd=lane,
                          capture_output=True, env=env, timeout=10)
    require(proc.returncode == 0 and abc.exists() == expect_abc, (lane, proc.stderr[:200]))
    return report.read_text()


def check_trace(key, trace, text):
    require(trace.startswith('aac.semantic-facts/1\n') and
            f'SOURCE {len(text.encode())} {b4.blake3_hash(text.encode()).hex()}\n' in trace and
            f'MODULE 0 main.main 0..{len(text.encode())}\n' in trace and
            'CHECKED-RESOURCES ' in trace and 'aac.binding-report/1' in trace, (key, trace))
    if key == 'mut-reborrow':
        root = re.search(r'DECL (\d+) 4 p 0 72\.\.73', trace)[1]
        require(re.search(rf'ACCESS 0 83\.\.94 def=\d+ slot=0 arg=0 88\.\.93 root={root} '
                          r'gen=1 exclusive last=\d+ owner=\d+', trace)
                and f'USE {root} p 0 103..104' in trace, trace)
    if key == 's1338_move_reinit':
        root = re.search(r'DECL (\d+) 4 msg 0 65\.\.68', trace)[1]
        require('CHECKED-RESOURCES 14' in trace and
                f'arg=0 107..115 root={root} gen=1 move ' in trace and
                f'RESET 0 121..124 root={root} gen=2' in trace and
                f'arg=0 165..173 root={root} gen=2 move ' in trace, trace)
    if key == 's1338_try_finally_cleanup':
        for name, span, edge in [('g', '55..56', 'try'), ('e', '158..159', 'catch'),
                                 ('tail', '218..222', 'finally')]:
            root = re.search(rf'DECL (\d+) 3 {name} 0 {re.escape(span)}', trace)[1]
            require(re.search(rf'CLEANUP 0 {re.escape(span)} root={root} scope=\d+ edge={edge}', trace), trace)
    if key in ('copy-before-reset', 'repeat-reset'):
        root = re.search(r'DECL (\d+) 4 p 0 96\.\.97', trace)[1]
        copy = re.search(r'DECL (\d+) 1 copy ', trace)[1]
        get = re.search(r'DECL (\d+) 1 get ', trace)[1]
        events = re.findall(rf'^(ACCESS|RESET) .*?(?:def=(\d+) .*?)?root={root} gen=(\d+)', trace, re.M)
        expected = [('ACCESS', copy, '1'), ('RESET', '', '2')]
        if key == 'repeat-reset':
            expected.extend([('ACCESS', copy, '2'), ('RESET', '', '3')])
        expected.append(('ACCESS', get, '2' if key == 'copy-before-reset' else '3'))
        require(events == expected and trace.count(' shared ') == len(expected) // 2 + 1, trace)
    if key.startswith('mixed'):
        p = re.search(r'^DECL (\d+) 4 p ', trace, re.M)[1]
        name = '__mut_result_113' if key == 'mixed-result-names' else 'q'
        q = re.search(rf'^DECL (\d+) 3 {name} ', trace, re.M)[1]
        actual = re.findall(r'^ACCESS .*?slot=(\d+) .*?root=(\d+) gen=1 (shared|exclusive) ', trace, re.M)
        slot = 1 if key in ('mixed-read-first', 'mixed-named-mut-first') else 0
        ordered = [(str(slot), p, 'exclusive'), (str(1 - slot), q, 'shared')]
        require(actual == (ordered[::-1] if key in ('mixed-read-first', 'mixed-named') else ordered), trace)
    if key == 'single-named-group':
        root = re.search(r'DECL (\d+) 4 q ', trace)[1]
        require(f'root={root} gen=1 exclusive' in trace, trace)
    if key in ('distinct', 'named', 'paired-group', 'paired-named-group'):
        roots = re.findall(r'^DECL (\d+) 4 [pq] ', trace, re.M)
        require(len(set(roots)) == 2, trace)
        assignments = re.findall(r'^ACCESS .*?slot=(\d+) arg=0 .*?root=(\d+) gen=1 exclusive ', trace, re.M)
        ordered = [('0', roots[0]), ('1', roots[1])]
        require(assignments == (ordered if key in ('distinct', 'paired-group') else ordered[::-1]), trace)
    if key == 'utf8-group-then-reset':
        root = re.search(r'DECL (\d+) 4 msg 0 202\.\.205', trace)[1]
        require('CHECKED-RESOURCES 14' in trace and
                trace.count('ACCESS 0 174..192 ') == 2 and
                f'arg=0 244..252 root={root} gen=1 move ' in trace and
                f'RESET 0 258..261 root={root} gen=2' in trace, trace)
    if key == 'view-2':
        method = re.search(r'^DECL (\d+) 9 value ', trace, re.M)[1]
        receiver = re.search(r'^DECL (\d+) 2 a ', trace, re.M)[1]
        local = re.search(r'^DECL (\d+) 3 a ', trace, re.M)[1]
        callee = re.search(r'^DECL (\d+) 1 get ', trace, re.M)[1]
        accesses = re.findall(r'^ACCESS 0 (\S+) def=(\d+) slot=(-?\d+) arg=0 (\S+) '
                              r'root=(\d+) gen=1 shared ', trace, re.M)
        require(trace.count('\nACCESS ') == 3 and accesses == [
            ('72..81', method, '-1', '72..73', receiver),
            ('129..135', callee, '0', '133..134', local),
            ('144..150', callee, '0', '148..149', local),
        ] and receiver != local, trace)
    if key == 'shared-pair':
        roots = re.findall(r'root=(\d+) gen=1 shared', trace)
        require(len(roots) == 2 and len(set(roots)) == 1, trace)
    if key.startswith('store-'):
        wrap = re.search(r'^DECL (\d+) 1 wrap ', trace, re.M)[1]
        root = re.search(r'^DECL (\d+) 3 a ', trace, re.M)[1]
        require(re.search(rf'^ACCESS .* def={wrap} slot=0 arg=0 \d+\.\.\d+ root={root} gen=1 shared ',
                          trace, re.M), trace)


def check_baseline(key, cmd, rc, rec, expected):
    # Keep evidence of historical divergence separate from the candidate gate.
    if key == 'move-2' and cmd == 'run':
        require(rc == 3 and rec['error']['code'] == 'aace.aav/exec-failed' and
                'av.trap.unsupported' in rec['error']['message'], rec)
        return
    old = {
        ('mut-reborrow', 'check'): ('semantic', 'hir.mutability', 36, 49),
        ('s1338_neg_use_after_move', 'run'): ('semantic', 'mir.use-after-move', 44, 143),
        ('explicit-1', 'run'): ('semantic', 'mir.ownership-required', 0, 58),
        ('explicit-2', 'run'): ('semantic', 'mir.ownership-required', 0, 79),
    }
    if key in ('mut-alias-rejected', 's1338_neg_immutable_write'):
        old[key, cmd] = ('verify', *expected)
    if (key, cmd) in old:
        stage, code, lo, hi = old[key, cmd]
        diag, = rec['diagnostics']
        require(rc == 1 and (diag['stage'], diag['code'], diag['location']) ==
                (stage, code, f'module=0 span={lo}..{hi}'), rec)
    elif cmd == 'check':
        require(rc == 0 and rec['verdict'] == 'clean', rec)
    else:
        value = 42 if key == 'move-1' else expected
        require(rc == 0 and rec['aav_result'] == f'i32:{value}' and rec['aav_live_allocs'] == 0, rec)


def generator_cases():
    # Generator lowering owns the prefix up to the first yield and the
    # iterator carrier. Pin the original corpus, including the final LF.
    corpus = (BORROWS.parents[1] / '14_generators/yield-close.case.ad').read_bytes()
    texts = {}
    for key, digest in {
        'borrow-mut-prefix': '7fdf4673f6b476cbf74453c228478b3fdf023431c6c227ab934b2a05ef95bc1e',
        'branch-forwarded-iterator': '31ea8a5b04ab286101b1b9bce54b826264ac3bbfbd8a2c3354a35d8928fff1a1',
        'borrow-crosses-yield': '1916b5bdd486bc8f73f8741611df90ce4e077bf67ce3297e236738ca69659cce',
        'borrow-escapes-frame': '17ee942bc84e6ce4ca5fb6f9915589717739dbad65ea02a0be8bfb92168fe4e0',
    }.items():
        _, tail = corpus.split(f'id: "av.parity.1089.{key}"\n'.encode())
        text = tail.split(b'```auto\n', 1)[1].split(b'```', 1)[0]
        require(sha(text) == digest, key)
        texts[key] = text.decode()
    yield 'borrow-mut-prefix', texts['borrow-mut-prefix'], 42
    yield 'branch-forwarded-iterator', texts['branch-forwarded-iterator'], 42
    yield 'frozen-prefix', texts['borrow-mut-prefix'].replace('var tally =', 'let tally ='), (
        'verify.immutable-write', 242, 251)
    yield 'without-transfer', texts['branch-forwarded-iterator'].replace('first.move', 'first'), (
        'verify.ownership-required', 264, 269)
    forwarded = texts['branch-forwarded-iterator']
    # Like resource-twice the failed transfer is the .move operator.
    # The read is the Option fallback expression containing next().
    yield 'iter-twice', forwarded.replace('return var_it.next()',
        'var z = choose(first.move, true)\n    return z.next()'), ('mir.use-after-move', 306, 311)
    read = forwarded.replace('let first', 'var first').replace('return var_it.next()', 'return first.next()')
    yield 'iter-read', read, ('mir.use-after-move', 293, 310)
    yield 'iter-reset', read.replace('return first', 'first = seq(19)\n    return first'), 19
    # Only the true branch runs. Static admission still requires both
    # predecessors to have initialized the binding after the transfer.
    branch = read.replace('return first', 'if (var_it.next() ?? 0) > 0 { first = seq(19) }\n    return first')
    yield 'iter-reset-one', branch, ('mir.use-after-move', 345, 362)
    yield 'iter-reset-both', branch.replace(' }\n    return first', ' } else { first = seq(7) }\n    return first'), 19
    yield 'borrow-crosses-yield', texts['borrow-crosses-yield'], ('source.generator-borrow-param', 0, 0)
    yield 'borrow-escapes-frame', texts['borrow-escapes-frame'], ('source.generator-borrow-escape', 0, 0)


def check_generator_av(args, project, lane, expected):
    # The CL contract uses the prepared Rust AV, independently of AAV.
    av = Path(os.getenv('CARGO_TARGET_DIR', ROOT / 'target')) / 'release/abc-av-run'
    require(av.is_absolute() and av.is_file(), f'prepare abc-av-run first: {av}')
    report = raw_probe(args, project, lane, 'mir', expect_abc=True)
    abc = lane / 'program.abc'
    require(report == f'MIR aac.base-mir/1 {abc.stat().st_size}\n', report)
    run = subprocess.run([av, abc], cwd=lane, capture_output=True, timeout=10)
    (lane / 'av.json').write_bytes(run.stdout)
    require(run.returncode == 0, run.stderr)
    result = json.loads(run.stdout)
    require(int(result['value']) == expected and int(result['abc_bytes']) == abc.stat().st_size, result)


def candidate(args, item, manifest, generator=False):
    start = perf_counter()
    key, text, expected = item
    base = args.out / key
    project = base / 'project'
    project.mkdir(parents=True)
    (project / 'main.at').write_bytes(text.encode())
    # The two original suspension errors belong to the generator
    # desugaring pass. Exercise it via both compilation consumers.
    resolve = generator and isinstance(expected, tuple) and expected[0].startswith('source.')
    commands = ['run'] if resolve else ['check', 'run']
    if generator and key == 'borrow-mut-prefix':
        # AAV's pre-existing step-86 trap is tracked separately. Exercise
        # the original CL consumer below, never count the trap as success.
        commands = ['check']
    if not args.baseline and isinstance(expected, tuple):
        commands.append('build')
    for cmd in commands:
        rc, rec, raw, abc = run_cli(args, base, project, cmd, manifest)
        if args.baseline:
            check_baseline(key, cmd, rc, rec, expected)
            print(key, cmd, rc, rec.get('verdict'), rec.get('aav_result'),
                  rec.get('diagnostics') or rec.get('error') or '')
        elif isinstance(expected, tuple):
            code, lo, hi = expected
            stage = 'resolve' if resolve else 'verify'
            diag, = rec['diagnostics']
            require(rc == 1 and rec['verdict'] == 'diagnostics' and not rec['ok']
                    and not abc and rec['aace_invocations'] == 1
                    and not any(k.startswith(('abc_', 'aav_')) for k in rec)
                    and (diag['stage'], diag['code'], diag['location']) ==
                    (stage, code, f'module=0 span={lo}..{hi}')
                    and raw.startswith(f'ERROR {code} 0 {lo}..{hi} {stage} '), (key, cmd, rec, raw))
        elif cmd == 'check':
            require(rc == 0 and rec['verdict'] == 'clean' and rec['ok'] and not abc
                    and rec['aace_invocations'] == 1 and raw.startswith('hir('), (key, rec))
        else:
            artifact, = abc
            require(rc == 0 and rec['verdict'] == 'ok' and rec['ok']
                    and rec['aace_invocations'] == 2 and rec['aav_status'] == 'OK'
                    and rec['aav_steps'] > 0 and rec['aav_result'] == f'i32:{expected}'
                    and rec['aav_live_allocs'] == 0 and raw.startswith('MIR ')
                    and rec['abc_bytes'] == artifact.stat().st_size
                    and rec['abc_sha256'] == sha(artifact.read_bytes()), (key, rec))
    if generator and isinstance(expected, int):
        check_generator_av(args, project, base / 'cl', expected)
    # The raw resource trace precedes generator desugaring and does
    # not contain the iterator carrier or its prefix.
    if not args.baseline and not generator:
        trace = raw_probe(args, project, base / 'trace', 'resources')
        if isinstance(expected, tuple):
            code, lo, hi = expected
            require(trace.startswith(f'ERROR {code} 0 {lo}..{hi} verify ')
                    and 'ACCESS ' not in trace and 'CHECKED-RESOURCES' not in trace, (key, trace))
        else:
            check_trace(key, trace, text)
    return key, perf_counter() - start


def controls(args, seed, manifest):
    start = perf_counter()
    base = args.out / 'controls'
    project = base / 'project'
    project.mkdir(parents=True)
    original = seed['mut-reborrow']
    (project / 'main.at').write_text(original)
    results = raw_probe(args, project, base / 'atomic', 'resource-controls')
    require(results == ''.join(f'REJECT {code} UNCHANGED RETRY\n' for code in (-231, -116, -116, -13)),
            results)
    low = raw_probe(args, project, base / 'low', 'resources', 1)
    require(low.startswith('ERROR resource.semantic ') and 'ACCESS ' not in low, low)
    # PLAN-1050 V02. This mutation follows HIR verification and synthesizes
    # a read from a slot initialized only in a sibling block.
    (project / 'main.at').write_text(
        'fn f(value int, enabled bool) int { if enabled { return value }\n return 0 }\n'
        'fn main() int { return f(enabled: true, value: 7) }')
    invalid = raw_probe(args, project, base / 'mutation', 'mir-uninitialized')
    require(invalid.startswith('ERROR mir.uninitialized 0 '), invalid)
    # A library without main can be checked but must not acquire an entry point.
    (project / 'main.at').write_text('type P { text Str }\nfn size(move p P) int { return p.text.len() }\n')
    require(raw_probe(args, project, base / 'lib', 'verify').startswith('hir('), 'library check')
    require(raw_probe(args, project, base / 'no-entry', 'mir').startswith('ERROR mir.base-profile '),
            'library MIR admission')
    # Same path and cache namespace. Never treat retained artifacts as newly
    # authorized. A rejected edit cannot alter the previous good artifact.
    examples = {k: (text, expected) for k, text, expected in oracle_cases(seed)}
    pairs = [('mut-reborrow', 'mut-alias-rejected'),
             ('utf8-group-then-reset', 'utf8-group-then-move')]
    for good, bad in pairs:
        replay_edit(args, base, project, manifest, examples, good, bad)
    # A transfer in a non-entry module has its own byte coordinates, even
    # with non-ASCII comments in both files and multiple writebacks.
    (project / 'extra.at').write_text('// 中文\nfn main() int { return 30 }\n')
    mixed = examples['utf8-group-then-move'][0].replace('fn main(', 'fn step(')
    (project / 'main.at').write_bytes(mixed.encode())
    for mode in ('verify', 'mir', 'resources'):
        trace = raw_probe(args, project, base / ('second-' + mode), mode, inventory='extra\nmain')
        require(trace.startswith('ERROR mir.use-after-move 1 269..278 verify '), trace)
    return 'controls', perf_counter() - start


def replay_edit(args, base, project, manifest, examples, good, bad):
    prior = None
    for index, key in enumerate((good, bad, good)):
        text, expected = examples[key]
        (project / 'main.at').write_bytes(text.encode())
        lane = base / f'{good}-{index}'
        lane.mkdir()
        rc, rec, _, abc = run_cli(args, lane, project, 'run', manifest, base / 'cache')
        trace = raw_probe(args, project, lane / 'facts', 'resources')
        if index == 1:
            code, lo, hi = expected
            diag, = rec['diagnostics']
            require(rc == 1 and not abc and rec['aace_invocations'] == 1 and
                    (diag['stage'], diag['code'], diag['location']) ==
                    ('verify', code, f'module=0 span={lo}..{hi}') and
                    trace.startswith(f'ERROR {code} 0 {lo}..{hi} verify ') and
                    'ACCESS ' not in trace and 'aav_status' not in rec, rec)
        else:
            artifact, = abc
            current = (sha(artifact.read_bytes()), trace)
            check_trace(key, trace, text)
            require(rc == 0 and rec['aav_result'] == f'i32:{expected}' and rec['aav_live_allocs'] == 0
                    and rec['aace_invocations'] == 2 and current[0] == rec['abc_sha256'], rec)
            if prior is None:
                prior, first = current, artifact
            else:
                require(prior == current and sha(first.read_bytes()) == prior[0], 'restore mismatch')


def native_case(args, item, manifest):
    start = perf_counter()
    key, text, expected = item
    base = args.out / key
    project = base / 'project'
    project.mkdir(parents=True)
    (project / 'main.at').write_bytes(text.encode())
    if key in ('resource-move', 'resource-fresh'):
        # Check the independent B4 bridge on the run artifact, then require
        # the product CLI to build and execute exactly the same ABC.
        rc, rec, _, binaries = run_cli(args, base, project, 'run', manifest)
        abc, = binaries
        data = abc.read_bytes()
        require(rc == 0 and rec['aav_result'] == f'i32:{expected}' and rec['aav_live_allocs'] == 0
                and sha(data) == rec['abc_sha256'], rec)
        result = b4.build_and_run_aac_static_elf(args.sdk, manifest, data, base / 'native')
        (base / 'native.json').write_text(json.dumps(result, indent=2))
        require(result['passed'] and result['value'] == result['exit_code'] == expected and
                result['live_allocs'] == 0 and result['capabilities'] == ['ac.runtime.text.v1']
                and result['elf_static_aarch64'], result)
    artifact = base / 'app.elf'
    argv = [args.cli, '--ace-impl=auto', '--sdk-root', args.sdk, '--cache-dir', base / 'cache',
            'build', '--project', project, '--out', artifact, '--verify-run']
    proc = subprocess.run(argv, cwd=base, capture_output=True, timeout=10)
    (base / 'receipt.json').write_bytes(proc.stdout)
    rec = json.loads(proc.stdout)
    require(proc.returncode == 0 and artifact.is_file() and rec['ok'] and rec['ace_impl'] == 'auto'
            and rec['sdk_digest'] == manifest['sdk_digest'] and rec['aace_invocations'] > 0
            and rec['race_invocations'] == rec['project_rs_invocations'] == 0
            and rec['elf_static_aarch64'] and rec['elf_sha256'] == sha(artifact.read_bytes())
            and rec['verify_run_result'] == rec['verify_run_exit_code'] == expected, (key, rec))
    if key in ('resource-move', 'resource-fresh'):
        native_abc, = (base / 'cache').rglob('s.abc')
        require(native_abc.read_bytes() == data and rec['abc_sha256'] == sha(data), key)
    return key, perf_counter() - start


def main():
    start = perf_counter()
    parser = argparse.ArgumentParser()
    for option in ('cli', 'sdk', 'out'):
        parser.add_argument('--' + option, type=Path, required=True)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--baseline', action='store_true')
    mode.add_argument('--native', action='store_true')
    args = parser.parse_args()
    require(all(x.is_absolute() for x in (args.cli, args.sdk, args.out)), 'absolute paths')
    manifest = json.loads((args.sdk / 'sdk-manifest.json').read_bytes())
    require(manifest['schema'] == 'm8.aace-sdk/1' and manifest['frontend_mode'] == 'generated-auto-av'
            and manifest['handwritten_syntax_files'] == manifest['race_crates_count'] == 0, manifest)
    identity = package.validate_sdk_dir(args.sdk)
    require(identity['valid'], identity)
    args.out.mkdir()
    seed = sources()
    cases = list(oracle_cases(seed))
    if args.baseline:
        require(manifest['sdk_digest'] == '2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7',
                'expected M8.5-E reference package')
        cases = [x for x in cases if x[0] in seed]
    if args.native:
        native = {'aggregate', 'identity', 'nested-aggregate', 'nested-identity', 'distinct', 'named', 'retry',
                  'resource-move', 'resource-fresh', 'copy-before-reset', 'single-named-group', 'paired-named-group',
                  'mixed', 'mixed-read-first', 'mixed-named', 'mixed-named-mut-first',
                  'mixed-in-0', 'mixed-in-1', 'mixed-result-names',
                  'store-aggregate', 'store-let', 'store-var', 'store-nested', 'store-assign', 'store-field',
                  'owned-method', 'owned-method-discard', 'owned-method-names', 'owned-return',
                  'single-local-name', 'store-arm', 'store-push', 'store-insert', 'store-set', 'store-literal',
                  'branch-forwarded-iterator', 'iter-reset', 'iter-reset-both'}
        cases = [x for x in cases + list(generator_cases()) if x[0] in native]
        require({key for key, _, _ in cases} == native, 'missing native case')
    generators = [] if args.native or args.baseline else list(generator_cases())
    keys = [key for key, _, _ in cases + generators]
    require(len(set(keys)) == len(keys), 'duplicate case')
    # Independent projects each have private check/run/build caches.
    # Keep each project's edits and resource probes strictly ordered.
    workers = 6 if args.baseline or args.native else min(15, os.cpu_count() or 1)
    with ThreadPoolExecutor(max_workers=workers) as pool:
        futures = []
        if not args.native and not args.baseline:
            futures.append(pool.submit(controls, args, seed, manifest))
        futures.extend(pool.submit(candidate, args, item, manifest, True) for item in generators)
        action = native_case if args.native else candidate
        futures.extend(pool.submit(action, args, item, manifest) for item in cases)
        times = dict(future.result() for future in futures)
    times['total'] = perf_counter() - start
    (args.out / 'times.json').write_text(json.dumps(times, indent=2))
    print(json.dumps(times))
    require(max(times.values()) <= 10, 'time budget exceeded')


if __name__ == '__main__':
    main()
