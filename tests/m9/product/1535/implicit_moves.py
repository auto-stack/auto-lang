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

    pair_ctor = (
        'type Pair { a Str; b Str }\n'
        'fn main() int { let s = "x".clone(); let p = Pair(s, s); return p.a.len() + p.b.len() }\n'
    )
    yield 'f10a-pair-ctor-s-s', pair_ctor, conflict(pair_ctor, 'Pair(s, s)', 's'), [], False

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

    # F-11a: Variant (Enum / Option / Result) implicit moves across aggregate/field/list/variant/branch.
    for key, text in [
        ('f11a-enum-pos-ctor',
         'enum E { A int; B }\ntype Box { e E }\nfn main() int { let e = E.A(21); let b = Box(e); is e { E.A(x) -> return x; E.B -> return 0 } }\n'),
        ('f11a-enum-braced-ctor',
         'enum E { A int; B }\ntype Box { e E }\nfn main() int { let e = E.A(21); let b = Box { e: e }; is e { E.A(x) -> return x; E.B -> return 0 } }\n'),
        ('f11a-opt-int-ctor',
         'type Box { o ?int }\nfn main() int { let o ?int = Some(21); let b = Box(o); is o { Some(x) -> return x; None -> return 0 } }\n'),
        ('f11a-enum-field-set',
         'enum E { A int; B }\ntype Box { e E }\nfn main() int { let e = E.A(21); var b = Box(E.B); b.e = e; is e { E.A(x) -> return x; E.B -> return 0 } }\n'),
        ('f11a-enum-list-push',
         'enum E { A int; B }\nfn main() int { let e = E.A(21); var xs = List<E>.new(); xs.push(e); is e { E.A(x) -> return x; E.B -> return 0 } }\n'),
        ('f11a-enum-array-lit',
         'enum E { A int; B }\nfn main() int { let e = E.A(21); let xs = [e]; is e { E.A(x) -> return x; E.B -> return 0 } }\n'),
        ('f11a-enum-variant-pack',
         'enum E { A int; B }\nfn main() int { let e = E.A(21); let o = Some(e); is e { E.A(x) -> return x; E.B -> return 0 } }\n'),
        ('f11a-enum-if-branch',
         'enum E { A int; B }\ntype Box { e E }\nfn main() int { let e = E.A(21); if true { let b = Box(e) }; is e { E.A(x) -> return x; E.B -> return 0 } }\n'),
    ]:
        yield key, text, diag_any('mir.use-after-move'), [], False

    yield 'f11a-ctrl-enum-reinit', (
        'enum E { A int; B }\ntype Box { e E }\n'
        'fn main() int { var e = E.A(1); let b = Box(e); e = E.A(42); is e { E.A(x) -> return x; E.B -> return 0 } }\n'
    ), 42, [], False

    # F-11b: Closure value moves, CallClosure owned args, live-view conflicts, and move-captures.
    for key, text, code in [
        ('f11b-apply-closure-then-call',
         'fn apply(f fn(int) int, x int) int { return f(x) }\nfn main() int { let f = fn(x int) int { return x + 1 }; let a = apply(f, 20); return a + f(20) }\n',
         'mir.use-after-move'),
        ('f11b-apply2-closure-same',
         'fn apply2(f fn(int) int, g fn(int) int) int { return f(1) + g(2) }\nfn main() int { let f = fn(x int) int { return x + 1 }; return apply2(f, f) }\n',
         'mir.use-after-move'),
        ('f11b-closure-call-moves-opt-str',
         'fn main() int { let f = fn(x ?Str) int { is x { Some(s) -> return s.len(); None -> return 0 } }; let o ?Str = Some("hi".clone()); let a = f(o); is o { Some(s) -> return a + s.len(); None -> return a } }\n',
         'mir.use-after-move'),
        ('f11b-closure-call-moves-enum',
         'enum E { A int; B }\nfn main() int { let f = fn(x E) int { is x { E.A(n) -> return n; E.B -> return 0 } }; let e = E.A(21); let a = f(e); is e { E.A(n) -> return a + n; E.B -> return a } }\n',
         'mir.use-after-move'),
        ('f11b-closure-call-moves-list',
         'fn main() int { let f = fn(xs List<int>) int { return xs.len() }; let xs = [1, 2]; let a = f(xs); return a + xs.len() }\n',
         'mir.use-after-move'),
        ('f11b-closure-call-moves-closure',
         'fn main() int { let g = fn(x int) int { return x + 1 }; let f = fn(h fn(int) int) int { return h(20) }; let a = f(g); return a + g(20) }\n',
         'mir.use-after-move'),
        ('f11b-closure-local-live-view',
         'fn main() int { let f = fn(x Str) int { return x.len() }; let s = "hi".clone(); let v str = s.to(str); let n = f(s); return n + v.len() }\n',
         'verify.mut-conflict'),
        ('f11b-closure-param-live-view',
         'fn run(f fn(Str) int) int { let s = "hi".clone(); let v str = s.to(str); let n = f(s); return n + v.len() }\nfn main() int { return run(fn(x Str) int { return x.len() }) }\n',
         'verify.mut-conflict'),
        ('f11b-cap-uam-after-closure',
         'fn main() int { let s = "hi".clone(); let f = fn() int { return s.len() }; return f() + s.len() }\n',
         'mir.use-after-move'),
        ('f11b-cap-branch-uam',
         'fn main() int { let s = "hi".clone(); if true { let f = fn() int { return s.len() } }; return s.len() }\n',
         'mir.use-after-move'),
        ('f11b-cap-live-view',
         'fn main() int { let s = "hi".clone(); let v str = s.to(str); let f = fn() int { return s.len() }; return f() + v.len() }\n',
         'verify.mut-conflict'),
        ('f11b-cap-enum-uam',
         'enum E { A int; B }\nfn main() int { let e = E.A(21); let f = fn() int { is e { E.A(x) -> return x; E.B -> return 0 } }; is e { E.A(y) -> return f() + y; E.B -> return 0 } }\n',
         'mir.use-after-move'),
        ('f11b-cap-in-call-live-view',
         'fn run_with(v str, f fn() int) int { return v.len() + f() }\nfn main() int { let s = "hi".clone(); let v str = s.to(str); return run_with(v, fn() int { return s.len() }) }\n',
         'verify.mut-conflict'),
    ]:
        yield key, text, diag_any(code), [], False

    # Closure positive controls (AAV-only because AA2R does not lower closures natively).
    yield 'f11b-ctrl-apply-once', (
        'fn apply(f fn(int) int, x int) int { return f(x) }\n'
        'fn main() int { let f = fn(x int) int { return x + 21 }; return apply(f, 21) }\n'
    ), ('aav', 42), [], False
    yield 'f11b-ctrl-closure-view-param', (
        'fn main() int { let f = fn(x str) int { return x.len() }; let s = "hi".clone(); let v str = s.to(str); let n = f(s.to(str)); return n + v.len() }\n'
    ), ('aav', 4), [], False
    yield 'f11b-ctrl-cap-twice-body', (
        'fn main() int { let s = "hi".clone(); let f = fn() int { return s.len() + s.len() }; return f() }\n'
    ), ('aav', 4), [], False
    yield 'f11b-ctrl-cap-view', (
        'fn main() int { let s = "hi".clone(); let v str = s.to(str); let f = fn() int { return v.len() }; return f() + s.len() }\n'
    ), ('aav', 4), [], False

    # F-11c: take(p.mut) writeback (void, non-void, paren, resource, and resources-mode trace).
    take_mut_void = (
        'type P { n int }\nfn take(mut p P) { p.n = 42 }\n'
        'fn main() int { var p = P(0); take(p.mut); return p.n }\n'
    )
    yield 'f11c-take-mut-void', take_mut_void, 42, [
        ('take(p.mut)', [(0, 'p.mut', 'p', 'exclusive')])], False

    take_mut_nonvoid = (
        'type P { n int }\nfn take(mut p P) int { p.n = 42; return p.n }\n'
        'fn main() int { var p = P(0); let r = take(p.mut); return r + p.n - 42 }\n'
    )
    yield 'f11c-take-mut-nonvoid', take_mut_nonvoid, 42, [
        ('take(p.mut)', [(0, 'p.mut', 'p', 'exclusive')])], False

    take_mut_paren = (
        'type P { n int }\nfn take(mut p P) { p.n = 42 }\n'
        'fn main() int { var p = P(0); take((p.mut)); return p.n }\n'
    )
    yield 'f11c-take-mut-paren', take_mut_paren, 42, [
        ('take((p.mut))', [(0, '(p.mut)', 'p', 'exclusive')])], False

    take_mut_res = (
        'type C { s Str }\nfn take(mut c C) int { c.s = "abcdef".clone(); return c.s.len() }\n'
        'fn main() int { var c = C("x".clone()); let a = take(c.mut); return a + c.s.len() + 30 }\n'
    )
    yield 'f11c-take-mut-resource', take_mut_res, 42, [
        ('take(c.mut)', [(0, 'c.mut', 'c', 'exclusive')])], False

    # F-11d_07 / F-07b: unrewritten mut record parameter writes must be rejected cleanly.
    yield 'f11d-mut-loop-nonvoid-rejected', (
        'type P { n int }\n'
        'fn bump(mut p P) int { var i = 0; for i < 2 { p.n = p.n + 1; i = i + 1 }; return p.n }\n'
        'fn main() int { var p = P(40); let r = bump(p.mut); return p.n }\n'
    ), diag_any('mir.type'), [], False

    yield 'f11d-mut-ret-rec-rejected', (
        'type P { n int }\n'
        'fn bump(mut p P) P { p.n = p.n + 1; return p }\n'
        'fn main() int { var p = P(41); let q = bump(p.mut); return p.n }\n'
    ), diag_any('mir.type'), [], False

    # F-12a: same-call sibling str view + Str move in closure calls (and positive controls).
    for key, text, has_tpl in [
        ('f12a-view-then-move',
         'fn main() int { let f = fn(a str, b Str) int { return a.len() + b.len() }; let s = "hi".clone(); return f(s.to(str), s) }\n', False),
        ('f12a-move-then-view',
         'fn main() int { let f = fn(a Str, b str) int { return a.len() + b.len() }; let s = "hi".clone(); return f(s, s.to(str)) }\n', False),
        ('f12a-bare-coerced-view-move',
         'fn main() int { let f = fn(a str, b Str) int { return a.len() + b.len() }; let s = "hi".clone(); return f(s, s) }\n', False),
        ('f12a-proxy-view-move',
         'fn proxy(x str) str { return x }\nfn main() int { let f = fn(a str, b Str) int { return a.len() + b.len() }; let s = "hi".clone(); return f(proxy(s.to(str)), s) }\n', False),
        ('f12a-iife-view-move',
         'fn main() int { let s = "hi".clone(); return (fn(a str, b Str) int { return a.len() + b.len() })(s.to(str), s) }\n', False),
        ('f12a-generic-view-move',
         'fn run<T>(x T) int { let f = fn(a str, b Str) int { return a.len() + b.len() }; let s = "hi".clone(); return f(s.to(str), s) }\nfn main() int { return run<int>(1) }\n', True),
        # F-12b: field, nested-field, and list-indexed closure callees with live view or sibling conflict.
        ('f12b-field-live-view',
         'type H { f fn(Str) int }\nfn main() int { let h = H(fn(x Str) int { return x.len() }); let s = "hi".clone(); let v str = s.to(str); let n = h.f(s); return n + v.len() }\n', False),
        ('f12b-nested-field-live-view',
         'type H { f fn(Str) int }\ntype W { h H }\nfn main() int { let w = W(H(fn(x Str) int { return x.len() })); let s = "hi".clone(); let v str = s.to(str); let n = w.h.f(s); return n + v.len() }\n', False),
        ('f12b-list-idx-live-view',
         'fn main() int { let fs = [fn(x Str) int { return x.len() }]; let s = "hi".clone(); let v str = s.to(str); let n = fs[0](s); return n + v.len() }\n', False),
        ('f12b-field-sibling-view',
         'type H { f fn(str, Str) int }\nfn main() int { let h = H(fn(a str, b Str) int { return a.len() + b.len() }); let s = "hi".clone(); return h.f(s.to(str), s) }\n', False),
    ]:
        yield key, text, diag_any('verify.mut-conflict'), [], has_tpl

    yield 'f12a-ctrl-distinct-roots', (
        'fn main() int { let f = fn(a str, b Str) int { return a.len() + b.len() }; let s1 = "hi".clone(); let s2 = "abc".clone(); return f(s1.to(str), s2) }\n'
    ), ('aav', 5), [], False
    yield 'f12b-ctrl-field-view-param', (
        'type H { f fn(str) int }\nfn main() int { let h = H(fn(x str) int { return x.len() }); let s = "hi".clone(); let v str = s.to(str); let n = h.f(s.to(str)); return n + v.len() }\n'
    ), ('aav', 4), [], False

    # F-12c: owned-payload variant_project_instruction double-move (and scalar/reinit controls).
    for key, text in [
        ('f12c-opt-str-twice',
         'fn main() int { let o ?Str = Some("hi".clone()); var a = 0; is o { Some(s) -> { a = s.len() }; None -> {} }; is o { Some(s2) -> return a + s2.len(); None -> return a } }\n'),
        ('f12c-enum-str-twice',
         'enum E { A Str; B }\nfn main() int { let e = E.A("hi".clone()); var a = 0; is e { E.A(s) -> { a = s.len() }; E.B -> {} }; is e { E.A(s2) -> return a + s2.len(); E.B -> return a } }\n'),
        ('f12c-opt-str-loop',
         'fn main() int { let o ?Str = Some("hi".clone()); var a = 0; var i = 0; for i < 2 { is o { Some(s) -> { a = a + s.len() }; None -> {} }; i = i + 1 }; return a }\n'),
        ('f12c-res-ok-str-twice',
         'fn main() int { let r Result<Str, int> = Ok("hi".clone()); var a = 0; is r { Ok(s) -> { a = s.len() }; Err(e) -> {} }; is r { Ok(s2) -> return a + s2.len(); Err(e) -> return a } }\n'),
    ]:
        yield key, text, diag_any('mir.use-after-move'), [], False

    yield 'f12c-ctrl-enum-int-twice', (
        'enum E { A int; B }\nfn main() int { let e = E.A(21); var a = 0; is e { E.A(x) -> { a = x }; E.B -> {} }; is e { E.A(y) -> return a + y; E.B -> return a } }\n'
    ), 42, [], False
    yield 'f12c-ctrl-opt-str-reinit', (
        'fn main() int { var o ?Str = Some("hi".clone()); var a = 0; is o { Some(s) -> { a = s.len() }; None -> {} }; o = Some("ok".clone()); is o { Some(s2) -> return a + s2.len(); None -> return a } }\n'
    ), 4, [], False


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
        want_stages = ('semantic',) if want_code == 'mir.type' else ('verify',)
        require(rc == 1 and diag['stage'] in want_stages and diag['code'] == want_code, (key, cmd, rep))
        if want_lo is not None:
            require(diag['location'] == f'module=0 span={want_lo}..{want_hi}', (key, cmd, diag))
        require(not abc, (key, cmd, abc))
    if not has_tpl and want_code != 'mir.type':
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
        if len(expected) == 2 and expected[0] == 'aav':
            replay.candidate(args, (key, text, expected[1]), manifest)
            trace = (base / 'trace/report.txt').read_text()
            require('CHECKED-RESOURCES 14\n' in trace, (key, trace))
            return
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
