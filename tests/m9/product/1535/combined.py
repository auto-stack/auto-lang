"""PLAN-1535 r8, AC-01/03. Parenthesized/chained receivers, live view returns, and template handoff.

Use a prepared --cli, --sdk and a fresh --out as for replay.py. Run --native
separately to build and execute the accepted programs through the SDK bridge.
"""
import argparse
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from time import perf_counter

import receivers
import replay
from receivers import BUMP, MAIN, METHODS, TEXT, TICK, MUT_P, check_accesses, conflict
from replay import require

CHAIN_HEAD = (
    'type P { n int; fn sum(n int) int { return .n + n } }\n'
    'type Box { item P }\n'
    'fn tick(mut p Box) int { p.item.n = 2; return 40 }\n'
)
CHAIN_MAIN = 'fn main() int { var p=Box(P(0)); let q=Box(P(2)); '
PROXY_STR = (
    'type C { s Str }\n'
    'fn tick(mut c C) int { c.s = "ok".clone(); return 40 }\n'
    'fn sum(a str,b int) int { return a.len() + b }\n'
    'fn proxy(c str) str { return c }\n'
    'fn main() int { var c = C("x".clone()); let d=C("ab".clone()); '
)
UNUSED_TPL = 'fn proxy<T>(x T) T { return x }\n'


def receiver_extension_cases():
    """F-06 cont.: parenthesized bases and field-chain method receivers."""
    for label, recv in [('paren', '(p)'), ('double-paren', '((p))')]:
        call = f'{recv}.sum(p.tick())'
        text = METHODS + MAIN + 'return ' + call + ' }\n'
        yield f'nested-{label}-alias', text, conflict(text, call, 'p'), [], False

    text = METHODS + MAIN.replace('P(21)', 'P(2)') + 'return (q).sum(p.tick()) }\n'
    yield 'nested-paren-other', text, 42, [
        ('(q).sum(p.tick())', [(-1, '(q)', 'q', 'shared')]), ('p.tick()', [MUT_P])], False

    for label, expr in [('paren', '(c).s'), ('double-paren', '((c)).s')]:
        call = f'sum({expr}, tick(c.mut))'
        text = TEXT + 'return ' + call + ' }\n'
        yield f'field-{label}-alias', text, conflict(text, 'tick(c.mut)', 'c.mut'), [], False

    text = TEXT + 'let d=C("ab".clone()); return sum((d).s, tick(c.mut)) }\n'
    yield 'field-paren-other', text, 42, [
        ('sum((d).s, tick(c.mut))', [(0, '(d).s', 'd', 'shared')]), TICK], False

    for label, recv in [('chain', 'p.item'), ('paren-chain', '(p.item)'), ('paren-base-chain', '(p).item')]:
        call = f'{recv}.sum(tick(p.mut))'
        text = CHAIN_HEAD + CHAIN_MAIN + 'return ' + call + ' }\n'
        yield f'receiver-{label}-alias', text, conflict(text, 'tick(p.mut)', 'p.mut'), [], False

    text = CHAIN_HEAD + CHAIN_MAIN + 'return q.item.sum(tick(p.mut)) }\n'
    yield 'receiver-chain-other', text, 42, [
        ('q.item.sum(tick(p.mut))', [(-1, 'q', 'q', 'shared')]),
        ('tick(p.mut)', [(0, 'p.mut', 'p', 'exclusive')])], False

    owned_copy = (
        'type P { n int; fn sum(n int) int { return .n + n } }\n'
        'type Box { item P; fn get() P { return .item } }\n'
        'fn tick(mut p Box) int { p.item.n = 2; return 40 }\n'
        'fn main() int { var p = Box(P(0)); return p.get().sum(tick(p.mut)) }\n'
    )
    yield 'receiver-owned-copy', owned_copy, 40, [
        ('p.get()', [(-1, 'p', 'p', 'shared')]),
        ('tick(p.mut)', [(0, 'p.mut', 'p', 'exclusive')])], False


def view_return_cases():
    """F-04 cont.: live borrowed str views across calls, locals, and .to(str)."""
    text = PROXY_STR + 'return sum(proxy(c.s), tick(c.mut)) }\n'
    yield 'view-proxy-alias', text, conflict(text, 'tick(c.mut)', 'c.mut'), [], False

    text = PROXY_STR + 'return sum(proxy(proxy(c.s)), tick(c.mut)) }\n'
    yield 'view-proxy-nested-alias', text, conflict(text, 'tick(c.mut)', 'c.mut'), [], False

    text = PROXY_STR + 'let b = proxy(c.s); return sum(b, tick(c.mut)) }\n'
    yield 'view-proxy-local-alias', text, conflict(text, 'tick(c.mut)', 'c.mut'), [], False

    text = PROXY_STR + 'let b = proxy(c.s); let n = tick(c.mut); return b.len() + n }\n'
    yield 'view-proxy-cross-stmt-alias', text, conflict(text, 'tick(c.mut)', 'c.mut'), [], False

    text = PROXY_STR + 'var b str = d.s.to(str); b = proxy(c.s); return sum(b, tick(c.mut)) }\n'
    yield 'view-proxy-var-alias', text, conflict(text, 'tick(c.mut)', 'c.mut'), [], False

    text = PROXY_STR + 'return sum(proxy(d.s), tick(c.mut)) }\n'
    yield 'view-proxy-other', text, 42, [
        ('proxy(d.s)', [(0, 'd.s', 'd', 'shared')]),
        TICK,
        ('sum(proxy(d.s), tick(c.mut))', [(0, 'proxy(d.s)', 'd', 'shared')])], False

    text = PROXY_STR + 'let b = proxy(d.s); return sum(b, tick(c.mut)) }\n'
    yield 'view-proxy-local-other', text, 42, [
        ('proxy(d.s)', [(0, 'd.s', 'd', 'shared')]),
        TICK,
        ('sum(b, tick(c.mut))', [(0, 'b', 'b', 'shared')])], False

    text = TEXT + 'let d=C("ab".clone()); return sum(c.s.to(str), tick(c.mut)) }\n'
    yield 'view-to-str-alias', text, conflict(text, 'tick(c.mut)', 'c.mut'), [], False

    text = TEXT + 'let d=C("ab".clone()); return sum(d.s.to(str), tick(c.mut)) }\n'
    yield 'view-to-str-other', text, 42, [
        ('sum(d.s.to(str), tick(c.mut))', [(0, 'd.s.to(str)', 'd', 'shared')]), TICK], False

    owned_ret = (
        'type C { s Str }\n'
        'fn tick(mut c C) int { c.s = "ok".clone(); return 40 }\n'
        'fn sum(a str,b int) int { return a.len() + b }\n'
        'fn proxy(c C) Str { return c.s.clone() }\n'
        'fn main() int { var c = C("x".clone()); return sum(proxy(c), tick(c.mut)) }\n'
    )
    yield 'view-owned-clone', owned_ret, 41, [
        ('proxy(c)', [(0, 'c', 'c', 'shared')]), TICK], False

    len_read = (
        'type C { s Str }\n'
        'fn tick(mut c C) int { c.s = "ok".clone(); return 40 }\n'
        'fn sum(a int,b int) int { return a + b }\n'
        'fn proxy(c str) str { return c }\n'
        'fn main() int { var c = C("x".clone()); return sum(proxy(c.s).len(), tick(c.mut)) }\n'
    )
    yield 'view-completed-len', len_read, 41, [
        ('proxy(c.s)', [(0, 'c.s', 'c', 'shared')]), TICK], False

    static_src = (
        'type C { s Str }\n'
        'fn tick(mut c C) int { c.s = "ok".clone(); return 40 }\n'
        'fn sum(a str,b int) int { return a.len() + b }\n'
        'fn tag() str { return "ab" }\n'
        'fn main() int { var c = C("x".clone()); return sum(tag(), tick(c.mut)) }\n'
    )
    yield 'view-static-tag', static_src, 42, [TICK], False

    block_end = (
        'type C { s Str }\n'
        'fn tick(mut c C) int { c.s = "ok".clone(); return 40 }\n'
        'fn proxy(c str) str { return c }\n'
        'fn main() int { var c = C("x".clone()); if true { let b = proxy(c.s); let k = b.len() }; return tick(c.mut) + c.s.len() }\n'
    )
    yield 'view-inner-block-ended', block_end, 42, [
        ('proxy(c.s)', [(0, 'c.s', 'c', 'shared')]), TICK], False

    const_body_sig = PROXY_STR.replace('return c', 'return "aa"') + 'return sum(proxy(c.s), tick(c.mut)) }\n'
    yield 'view-sig-bound-alias', const_body_sig, conflict(const_body_sig, 'tick(c.mut)', 'c.mut'), [], False


def template_interaction_cases():
    """F-07: template declarations must never bypass pre-rewrite borrow checks."""
    base_cases = {k: (t, e, g) for k, t, e, g in [*receivers.receiver_cases(), *receivers.projection_cases()]}
    for key in ('alias-plain', 'alias-named', 'nested-alias', 'field-alias'):
        text, expected, _ = base_cases[key]
        yield f'tpl-unused-{key}', text + UNUSED_TPL, expected, [], True

    text, _, _ = base_cases['other-plain']
    yield 'tpl-unused-other-plain', text + UNUSED_TPL, 42, [], True

    used_before = (
        BUMP + UNUSED_TPL
        + 'fn main() int { var p = P(21); let q = P(21); let k = proxy<int>(3); p.bump(p); return p.n + k }\n'
    )
    yield 'tpl-used-before-alias', used_before, ('verify.mut-conflict', None, None), [], True

    inside_alias = (
        BUMP
        + 'fn f<T>(x T) int { var p=x; let q=P(21); p.bump(p); return p.n }\n'
        + 'fn main() int { let r=P(21); return f<P>(r) }\n'
    )
    yield 'tpl-inside-alias', inside_alias, ('verify.mut-conflict', None, None), [], True
    yield 'tpl-inside-other', inside_alias.replace('p.bump(p)', 'p.bump(q)'), 42, [], True


def check_template_case(args, manifest, key, text, expected):
    base = args.out / key
    proj = base / 'project'
    proj.mkdir(parents=True)
    (proj / 'main.at').write_text(text)
    if isinstance(expected, int):
        rc_r, rep_r, _, _ = replay.run_cli(args, base, proj, 'run', manifest)
        require(rc_r == 0 and rep_r['aav_result'] == f'i32:{expected}' and rep_r['aav_live_allocs'] == 0, (key, rep_r))
        trace = replay.raw_probe(args, proj, base / 'trace', 'resources')
        require('aac.pending-work/1' in trace and 'CHECKED-RESOURCES' not in trace, (key, trace))
        return
    want_code, want_lo, want_hi = expected
    for cmd in ('check', 'run', 'build'):
        rc, rep, _, abc = replay.run_cli(args, base, proj, cmd, manifest)
        diag, = rep['diagnostics']
        require(rc == 1 and diag['stage'] == 'verify' and diag['code'] == want_code, (key, cmd, rep))
        if want_lo is not None:
            require(diag['location'] == f'module=0 span={want_lo}..{want_hi}', (key, cmd, diag))
        require(not abc, (key, cmd, abc))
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
    if has_tpl:
        check_template_case(args, manifest, key, text, expected)
        return
    replay.candidate(args, (key, text, expected), manifest)
    trace = (base / 'trace/report.txt').read_text()
    if isinstance(expected, int):
        check_accesses(key, text, trace, groups)
    else:
        require('aac.semantic-facts/' not in trace and 'CHECKED-RESOURCES' not in trace, (key, trace))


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
    items = [*receiver_extension_cases(), *view_return_cases(), *template_interaction_cases()]
    cases = {key: (text, result, groups, has_tpl) for key, text, result, groups, has_tpl in items}
    require(len(cases) == len(items), 'duplicate test id')
    jobs = [(key, exercise, key) for key, (_, result, _, _) in cases.items()
            if not args.native or isinstance(result, int)]
    if not args.native:
        jobs += [('restore-' + good, recover, good, bad) for good, bad in [
            ('nested-paren-other', 'nested-paren-alias'),
            ('field-paren-other', 'field-paren-alias'),
            ('receiver-chain-other', 'receiver-chain-alias'),
            ('view-proxy-other', 'view-proxy-alias'),
        ]]

    def timed(job):
        key, action, *params = job
        before = perf_counter()
        try:
            action(args, manifest, cases, *params)
        except Exception as error:
            return key, perf_counter() - before, repr(error)
        return key, perf_counter() - before, None

    with ThreadPoolExecutor(max_workers=6 if args.native else 12) as pool:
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
