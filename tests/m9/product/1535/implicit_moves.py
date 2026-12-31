"""PLAN-1535 r11, AC-01/02/03. Same-call double implicit Str moves, non-OP_MOVE MIR use-after-move, and take-atom calls.

Use a prepared --cli, --sdk and a fresh --out as for replay.py. Run --native
separately to build and execute the accepted programs through the SDK bridge.
"""
import argparse
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from time import perf_counter

import replay
from receivers import check_accesses, conflict
from replay import require


def diag_any(code):
    return (code, None, None)


def implicit_move_cases():
    """F-10a, F-10b, F-10c regressions and positive controls."""
    # F-10a: same-call double implicit Str moves and same-aggregate double moves.
    foo2 = (
        'fn foo2(a Str, b Str) int { return a.len() + b.len() }\n'
        'fn main() int { let s = "x".clone(); return foo2(s, s) }\n'
    )
    yield 'f10a-foo2-s-s', foo2, conflict(foo2, 'foo2(s, s)', 's'), [], False

    foo2_paren = foo2.replace('foo2(s, s)', 'foo2((s), (s))')
    yield 'f10a-foo2-paren-s', foo2_paren, conflict(foo2_paren, 'foo2((s), (s))', '(s)'), [], False

    foo2_named = foo2.replace('foo2(s, s)', 'foo2(b: s, a: s)')
    yield 'f10a-foo2-named-s', foo2_named, conflict(foo2_named, 'foo2(b: s, a: s)', 's'), [], False

    foo3 = (
        'fn foo3(a Str, m Str, b Str) int { return a.len() + m.len() + b.len() }\n'
        'fn main() int { let s = "x".clone(); return foo3(s, "ab".clone(), s) }\n'
    )
    yield 'f10a-foo3-s-mid-s', foo3, conflict(foo3, 'foo3(s, "ab".clone(), s)', 's'), [], False

    foo2_gen = (
        'fn foo2(a Str, b Str) int { return a.len() + b.len() }\n'
        'fn run<T>(x T) int { let s = "x".clone(); return foo2(s, s) }\n'
        'fn main() int { return run<int>(1) }\n'
    )
    yield 'f10a-generic-foo2-s-s', foo2_gen, diag_any('verify.mut-conflict'), [], True

    yield 'f10a-pair-ctor-s-s', (
        'type Pair { a Str; b Str }\n'
        'fn main() int { let s = "x".clone(); let p = Pair(s, s); return p.a.len() + p.b.len() }\n'
    ), diag_any('mir.use-after-move'), [], False

    yield 'f10a-pair-braced-s-s', (
        'type Pair { a Str; b Str }\n'
        'fn main() int { let s = "x".clone(); let p = Pair { a: s, b: s }; return p.a.len() + p.b.len() }\n'
    ), diag_any('mir.use-after-move'), [], False

    yield 'f10a-array-s-s', (
        'fn main() int { let s = "x".clone(); let xs = [s, s]; return xs.len() }\n'
    ), diag_any('mir.use-after-move'), [], False

    foo2_ok = (
        'fn foo2(a Str, b Str) int { return a.len() + b.len() }\n'
        'fn main() int { let s1 = "x".clone(); let s2 = "ab".clone(); return foo2(s1, s2) }\n'
    )
    yield 'f10a-ctrl-foo2-distinct', foo2_ok, 3, [
        ('foo2(s1, s2)', [(0, 's1', 's1', 'shared'), (1, 's2', 's2', 'shared')])], False

    # F-10b: non-OP_MOVE implicit use-after-move across CALL, AGGREGATE, VARIANT_PACK, FIELD_SET, LIST_*.
    for key, text in [
        ('f10b-call-then-len',
         'fn foo(x Str) int { return x.len() }\nfn main() int { let s = "x".clone(); let n = foo(s); return n + s.len() }\n'),
        ('f10b-call-in-if-then-len',
         'fn foo(x Str) int { return x.len() }\nfn main() int { let s = "x".clone(); if true { let _n = foo(s) }; return s.len() }\n'),
        ('f10b-call-in-loop',
         'fn foo(x Str) int { return x.len() }\nfn main() int { let s = "x".clone(); var acc = 0; var i = 0; for i < 2 { acc = acc + foo(s); i = i + 1 }; return acc }\n'),
        ('f10b-sum-foo-s-and-s',
         'fn foo(x Str) int { return x.len() }\nfn sum(a int, b str) int { return a + b.len() }\nfn main() int { let s = "x".clone(); return sum(foo(s), s) }\n'),
        ('f10b-sum-foo-s-and-foo-s',
         'fn foo(x Str) int { return x.len() }\nfn sum(a int, b int) int { return a + b }\nfn main() int { let s = "x".clone(); return sum(foo(s), foo(s)) }\n'),
        ('f10b-foo-s-plus-s-len',
         'fn foo(x Str) int { return x.len() }\nfn main() int { let s = "x".clone(); return foo(s) + s.len() }\n'),
        ('f10b-braced-ctor-W-s',
         'type W { s Str }\nfn main() int { let s = "x".clone(); let w = W { s: s }; return w.s.len() + s.len() }\n'),
        ('f10b-pos-ctor-W-s',
         'type W { s Str }\nfn main() int { let s = "x".clone(); let w = W(s); return w.s.len() + s.len() }\n'),
        ('f10b-braced-ctor-B-c',
         'type C { s Str }\ntype B { c C }\nfn main() int { let c = C("x".clone()); let b = B { c: c }; return b.c.s.len() + c.s.len() }\n'),
        ('f10b-some-c',
         'type C { s Str }\nfn main() int { let c = C("x".clone()); let o = Some(c); return c.s.len() }\n'),
        ('f10b-ok-c',
         'type C { s Str }\nfn main() int { let c = C("x".clone()); let r Result<C, int> = Ok(c); return c.s.len() }\n'),
        ('f10b-err-s',
         'fn main() int { let s = "x".clone(); let r Result<int, Str> = Err(s); return s.len() }\n'),
        ('f10b-enum-box-full-c',
         'type C { s Str }\nenum Box { Empty, Full(C) }\nfn main() int { let c = C("x".clone()); let b = Box.Full(c); return c.s.len() }\n'),
        ('f10b-field-set-b-c',
         'type C { s Str }\ntype B { c C }\nfn main() int { let c = C("x".clone()); var b = B(C("a".clone())); b.c = c; return b.c.s.len() + c.s.len() }\n'),
        ('f10b-field-set-w-s',
         'type W { s Str }\nfn main() int { let s = "x".clone(); var w = W("a".clone()); w.s = s; return w.s.len() + s.len() }\n'),
        ('f10b-array-lit-s',
         'fn main() int { let s = "x".clone(); let xs = [s]; return xs.len() + s.len() }\n'),
        ('f10b-list-push-s',
         'fn main() int { let s = "x".clone(); var xs = List<Str>.new(); xs.push(s); return xs.len() + s.len() }\n'),
        ('f10b-list-set-s',
         'fn main() int { let s = "x".clone(); var xs = ["a".clone()]; xs.set(0, s); return xs.len() + s.len() }\n'),
        ('f10b-index-assign-s',
         'fn main() int { let s = "x".clone(); var xs = ["a".clone()]; xs[0] = s; return xs.len() + s.len() }\n'),
        ('f10b-list-insert-s',
         'fn main() int { let s = "x".clone(); var xs = ["a".clone()]; xs.insert(0, s); return xs.len() + s.len() }\n'),
    ]:
        yield key, text, diag_any('mir.use-after-move'), [], False

    reinit_ok = (
        'fn id(x Str) Str { return x }\n'
        'fn main() int { var s = "ab".clone(); s = id(s); return s.len() }\n'
    )
    yield 'f10b-ctrl-reinit-after-call', reinit_ok, 2, [
        ('id(s)', [(0, 's', 's', 'shared')])], False

    loop_reinit_ok = (
        'fn foo(x Str) int { return x.len() }\n'
        'fn main() int { var s = "x".clone(); var acc = 0; var i = 0; for i < 2 { acc = acc + foo(s); s = "ok".clone(); i = i + 1 }; return acc }\n'
    )
    yield 'f10b-ctrl-loop-reinit-var', loop_reinit_ok, 3, [
        ('foo(s)', [(0, 's', 's', 'shared')])], False

    borrow_rec_ok = (
        'type C { s Str }\nfn read(c C) int { return c.s.len() }\n'
        'fn main() int { let c = C("ab".clone()); return read(c) + read(c) }\n'
    )
    yield 'f10b-ctrl-borrowed-rec-twice', borrow_rec_ok, 4, [], False

    # F-10c: take(...) parsed as take-atom must participate in binding/resources.
    take_bare = (
        'type C { s Str }\nfn take(move c C) int { return c.s.len() }\n'
        'fn main() int { let c = C("x".clone()); return take(c) }\n'
    )
    yield 'f10c-take-bare-move-param', take_bare, diag_any('verify.ownership-required'), [], False

    take_local_view = (
        'fn take(x Str) int { return x.len() }\n'
        'fn main() int { let s = "x".clone(); let v = s.to(str); let n = take(s); return v.len() + n }\n'
    )
    yield 'f10c-take-local-view-live', take_local_view, conflict(take_local_view, 'take(s)', 's'), [], False

    take_outer_s = (
        'fn take(x Str) int { return x.len() }\nfn sum(a str, b int) int { return a.len() + b }\n'
        'fn main() int { let s = "x".clone(); return sum(s, take(s)) }\n'
    )
    yield 'f10c-sum-s-take-s', take_outer_s, conflict(take_outer_s, 'take(s)', 's'), [], False

    take_outer_proxy = (
        'fn proxy(s str) str { return s }\nfn take(x Str) int { return x.len() }\n'
        'fn sum(a str, b int) int { return a.len() + b }\n'
        'fn main() int { let s = "x".clone(); return sum(proxy(s), take(s)) }\n'
    )
    yield 'f10c-sum-proxy-take-s', take_outer_proxy, conflict(take_outer_proxy, 'take(s)', 's'), [], False

    take_ret_view = (
        'type C { s Str }\nfn take(s str) str { return s }\n'
        'fn tick(mut c C) int { c.s = "ok".clone(); return 40 }\n'
        'fn sum(a str, b int) int { return a.len() + b }\n'
        'fn main() int { var c = C("x".clone()); return sum(take(c.s), tick(c.mut)) }\n'
    )
    yield 'f10c-take-returning-view-conflict', take_ret_view, conflict(take_ret_view, 'tick(c.mut)', 'c.mut'), [], False

    take_move_ok = (
        'type C { s Str }\nfn take(move c C) int { return c.s.len() }\n'
        'fn main() int { let c = C("ab".clone()); return take(c.move) }\n'
    )
    yield 'f10c-ctrl-take-explicit-move', take_move_ok, 2, [
        ('take(c.move)', [(0, 'c.move', 'c', 'move')])], False

    take_str_ok = (
        'fn take(x Str) int { return x.len() }\n'
        'fn main() int { let s = "ab".clone(); return take(s) }\n'
    )
    yield 'f10c-ctrl-take-str-clean', take_str_ok, 2, [
        ('take(s)', [(0, 's', 's', 'shared')])], False


def check_rejected(args, manifest, key, text, expected, has_tpl):
    base = args.out / key
    proj = base / 'project'
    proj.mkdir(parents=True)
    (proj / 'main.at').write_text(text)
    want_code, want_lo, want_hi = expected
    cmds = ('run', 'build') if has_tpl else ('check', 'run', 'build')
    for cmd in cmds:
        rc, rep, _, abc = replay.run_cli(args, base, proj, cmd, manifest)
        diag, = rep['diagnostics']
        require(rc == 1 and diag['stage'] == 'verify' and diag['code'] == want_code, (key, cmd, rep))
        if want_lo is not None:
            require(diag['location'] == f'module=0 span={want_lo}..{want_hi}', (key, cmd, diag))
        require(not abc, (key, cmd, abc))
    if not has_tpl:
        trace = replay.raw_probe(args, proj, base / 'trace', 'resources')
        require(trace.startswith(f'ERROR {want_code} ') and 'CHECKED-RESOURCES' not in trace and 'aac.semantic-facts/' not in trace,
                (key, trace))


def exercise(args, manifest, cases, key):
    text, expected, groups, has_tpl = cases[key]
    base = args.out / key
    if args.native:
        replay.native_case(args, (key, text, expected), manifest)
        abc, = (base / 'cache').rglob('s.abc')
        receipt = json.loads((base / 'receipt.json').read_bytes())
        require(receipt['abc_sha256'] == replay.sha(abc.read_bytes()), key)
        return
    if not isinstance(expected, int):
        check_rejected(args, manifest, key, text, expected, has_tpl)
        return
    replay.candidate(args, (key, text, expected), manifest)
    trace = (base / 'trace/report.txt').read_text()
    if groups:
        check_accesses(key, text, trace, groups)
    else:
        require('CHECKED-RESOURCES 14\n' in trace, (key, trace))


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
    items = list(implicit_move_cases())
    cases = {key: (text, result, groups, has_tpl) for key, text, result, groups, has_tpl in items}
    require(len(cases) == len(items), 'duplicate test id')
    jobs = [(key, exercise, key) for key, (_, result, _, _) in cases.items()
            if not args.native or isinstance(result, int)]

    def run_one(job):
        key, fn, *rest = job
        t = perf_counter()
        try:
            fn(args, manifest, cases, *rest)
            return key, perf_counter() - t, None
        except Exception as err:
            return key, perf_counter() - t, repr(err)

    with ThreadPoolExecutor(max_workers=16) as pool:
        results = list(pool.map(run_one, jobs))
    times = {key: elapsed for key, elapsed, _ in results}
    failures = {key: err for key, _, err in results if err}
    times['total'] = perf_counter() - start
    (args.out / 'times.json').write_text(json.dumps(times, indent=2) + '\n')
    print(json.dumps(times))
    require(not failures, failures)
    require(max(times.values()) <= 10, 'time budget exceeded')


if __name__ == '__main__':
    main()
