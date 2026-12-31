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

    # F-08a: for (cond) and for (true) loop-carried live str view conflicts.
    for_cond_proxy = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn tick(mut c C) int { c.s = "changed".clone(); return c.s.len() }\n'
        'fn main() int { var c = C("hello".clone()); let v = proxy(c.s); var acc = 0; var i = 0; '
        'for i < 2 { acc = acc + v.len(); let n = tick(c.mut); i = i + 1 }; return acc }\n'
    )
    yield 'view-for-cond-proxy', for_cond_proxy, conflict(for_cond_proxy, 'tick(c.mut)', 'c.mut'), [], False

    for_true_proxy = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn tick(mut c C) int { c.s = "changed".clone(); return c.s.len() }\n'
        'fn main() int { var c = C("hello".clone()); let v = proxy(c.s); var i = 0; '
        'for (true) { let k = v.len(); let n = tick(c.mut); i = i + 1; if i >= 2 { break } }; return i }\n'
    )
    yield 'view-for-true-proxy', for_true_proxy, conflict(for_true_proxy, 'tick(c.mut)', 'c.mut'), [], False

    for_cond_var = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn tick(mut c C) int { c.s = "changed".clone(); return c.s.len() }\n'
        'fn main() int { var c = C("hello".clone()); let d = C("ok".clone()); var v = d.s.to(str); '
        'var i = 0; var acc = 0; for i < 2 { acc = acc + v.len(); let n = tick(c.mut); v = proxy(c.s); i = i + 1 }; return acc }\n'
    )
    yield 'view-for-cond-var-reassign', for_cond_var, conflict(for_cond_var, 'tick(c.mut)', 'c.mut'), [], False

    for_cond_ok = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn tick(mut c C) int { c.s = "changed".clone(); return c.s.len() }\n'
        'fn main() int { var c = C("hello".clone()); var i = 0; var acc = 0; '
        'for i < 2 { let n = tick(c.mut); let v = proxy(c.s); acc = acc + v.len() + n; i = i + 1 }; return acc }\n'
    )
    yield 'view-for-cond-after-mut-ok', for_cond_ok, 28, [
        TICK, ('proxy(c.s)', [(0, 'c.s', 'c', 'shared')])], False

    straight_var_ok = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn tick(mut c C) int { c.s = "changed".clone(); return c.s.len() }\n'
        'fn main() int { var c = C("hello".clone()); let d = C("ok".clone()); var v = d.s.to(str); '
        'let n = tick(c.mut); v = proxy(c.s); return n + v.len() }\n'
    )
    yield 'view-straight-var-reassign-ok', straight_var_ok, 14, [
        TICK, ('proxy(c.s)', [(0, 'c.s', 'c', 'shared')])], False

    # F-08c: lexical-block lifetime for same-block dead str views (matches MIR).
    dead_to_str = (
        'type C { s Str }\nfn tick(mut c C) int { c.s = "changed".clone(); return c.s.len() }\n'
        'fn main() int { var c = C("hello".clone()); let v = c.s.to(str); let k = v.len(); let n = tick(c.mut); return k + n }\n'
    )
    yield 'view-dead-same-block-to-str', dead_to_str, conflict(dead_to_str, 'tick(c.mut)', 'c.mut'), [], False

    dead_proxy = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn tick(mut c C) int { c.s = "changed".clone(); return c.s.len() }\n'
        'fn main() int { var c = C("hello".clone()); let v = proxy(c.s); let k = v.len(); let n = tick(c.mut); return k + n }\n'
    )
    yield 'view-dead-same-block-proxy', dead_proxy, conflict(dead_proxy, 'tick(c.mut)', 'c.mut'), [], False

    # F-08b: explicit/implicit move and direct field/root writes while str view is live.
    move_outer_field = (
        'type C { s Str }\nfn sum(a str, b int) int { return a.len() + b }\n'
        'fn drop_c(move x C) int { return x.s.len() }\n'
        'fn main() int { var c = C("x".clone()); return sum(c.s, drop_c(c.move)) }\n'
    )
    yield 'move-outer-field-live', move_outer_field, conflict(move_outer_field, 'drop_c(c.move)', 'c.move'), [], False

    move_outer_proxy = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn sum(a str, b int) int { return a.len() + b }\n'
        'fn drop_c(move x C) int { return x.s.len() }\n'
        'fn main() int { var c = C("x".clone()); return sum(proxy(c.s), drop_c(c.move)) }\n'
    )
    yield 'move-outer-proxy-live', move_outer_proxy, conflict(move_outer_proxy, 'drop_c(c.move)', 'c.move'), [], False

    move_local_proxy = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn drop_c(move x C) int { return x.s.len() }\n'
        'fn main() int { var c = C("x".clone()); let v = proxy(c.s); let n = drop_c(c.move); return v.len() + n }\n'
    )
    yield 'move-local-proxy-live', move_local_proxy, conflict(move_local_proxy, 'drop_c(c.move)', 'c.move'), [], False

    move_local_to_str = (
        'type C { s Str }\nfn drop_c(move x C) int { return x.s.len() }\n'
        'fn main() int { var c = C("x".clone()); let v = c.s.to(str); let n = drop_c(c.move); return v.len() + n }\n'
    )
    yield 'move-local-to-str-live', move_local_to_str, conflict(move_local_to_str, 'drop_c(c.move)', 'c.move'), [], False

    move_implicit_let = (
        'fn proxy(s str) str { return s }\n'
        'fn main() int { let s = "x".clone(); let v = proxy(s); let t = s; return v.len() + t.len() }\n'
    )
    yield 'move-local-implicit-str', move_implicit_let, conflict(move_implicit_let, 'let t = s', 'let t = s'), [], False

    move_same_call = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn take_both(a str, move x C) int { return a.len() + x.s.len() }\n'
        'fn main() int { var c = C("x".clone()); let v = proxy(c.s); return take_both(v, c.move) }\n'
    )
    yield 'move-same-call-view', move_same_call, conflict(move_same_call, 'take_both(v, c.move)', 'c.move'), [], False

    move_str_call = (
        'fn proxy(s str) str { return s }\nfn eat(x Str) int { return x.len() }\n'
        'fn main() int { let s = "x".clone(); let v = proxy(s); let n = eat(s); return v.len() + n }\n'
    )
    yield 'move-local-str-call', move_str_call, conflict(move_str_call, 'eat(s)', 's'), [], False

    move_str_ctor = (
        'type W { s Str }\nfn proxy(s str) str { return s }\n'
        'fn main() int { let s = "x".clone(); let v = proxy(s); let w = W(s); return v.len() + w.s.len() }\n'
    )
    yield 'move-local-str-ctor', move_str_ctor, conflict(move_str_ctor, 'W(s)', 's'), [], False

    move_let_explicit = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn main() int { var c = C("x".clone()); let v = proxy(c.s); let t = c.move; return v.len() + t.s.len() }\n'
    )
    yield 'move-local-let-explicit', move_let_explicit, conflict(move_let_explicit, 'let t = c.move', 'c.move'), [], False

    move_list_push = (
        'fn proxy(s str) str { return s }\n'
        'fn main() int { let s = "x".clone(); var xs = List<Str>.new(); let v = proxy(s); xs.push(s); return v.len() + xs.len() }\n'
    )
    yield 'move-local-list-push', move_list_push, conflict(move_list_push, 'xs.push(s)', 's'), [], False

    write_field_live = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn main() int { var c = C("x".clone()); let v = proxy(c.s); c.s = "ok".clone(); return v.len() + c.s.len() }\n'
    )
    yield 'write-field-while-view-live', write_field_live, conflict(write_field_live, 'c.s =', 'c'), [], False

    write_root_live = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn main() int { var c = C("x".clone()); let v = proxy(c.s); c = C("ok".clone()); return v.len() + c.s.len() }\n'
    )
    yield 'write-root-while-view-live', write_root_live, conflict(write_root_live, '; c = C', 'c'), [], False

    move_other_ctrl = (
        'type C { s Str }\nfn sum(a str, b int) int { return a.len() + b }\n'
        'fn drop_c(move x C) int { return x.s.len() }\n'
        'fn main() int { var c = C("x".clone()); let d = C("ab".clone()); return sum(d.s, drop_c(c.move)) }\n'
    )
    yield 'move-outer-other-root-ok', move_other_ctrl, 3, [
        ('drop_c(c.move)', [(0, 'c.move', 'c', 'move')]),
        ('sum(d.s, drop_c(c.move))', [(0, 'd.s', 'd', 'shared')])], False

    write_inner_block_ctrl = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn main() int { var c = C("x".clone()); var k = 0; if true { let v = proxy(c.s); k = v.len() }; c.s = "ok".clone(); return k + c.s.len() }\n'
    )
    yield 'write-field-after-block-ok', write_inner_block_ctrl, 3, [
        ('proxy(c.s)', [(0, 'c.s', 'c', 'shared')])], False

    # F-09a: return x.move while str view is live.
    ret_c_move = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn make() C { var c = C("x".clone()); let v = proxy(c.s); let _k = v.len(); return c.move }\n'
        'fn main() int { let r = make(); return r.s.len() }\n'
    )
    yield 'move-return-c-while-view-live', ret_c_move, conflict(ret_c_move, 'return c.move', 'c.move'), [], False

    ret_s_move = (
        'fn proxy(s str) str { return s }\n'
        'fn make() Str { let s = "x".clone(); let v = proxy(s); let _k = v.len(); return s.move }\n'
        'fn main() int { let r = make(); return r.len() }\n'
    )
    yield 'move-return-s-while-view-live', ret_s_move, conflict(ret_s_move, 'return s.move', 's.move'), [], False

    # F-09b: same-call str view + implicit Str move on same root (both orders).
    both_str_Str = (
        'fn both(a str, x Str) int { return a.len() + x.len() }\n'
        'fn main() int { let s = "x".clone(); return both(s, s) }\n'
    )
    yield 'move-same-call-str-Str', both_str_Str, conflict(both_str_Str, 'both(s, s)', 's'), [], False

    both_Str_str = (
        'fn both(x Str, a str) int { return a.len() + x.len() }\n'
        'fn main() int { let s = "x".clone(); return both(s, s) }\n'
    )
    yield 'move-same-call-Str-str', both_Str_str, conflict(both_Str_str, 'both(s, s)', 's'), [], False

    both_proxy_s = (
        'fn proxy(s str) str { return s }\nfn both(a str, x Str) int { return a.len() + x.len() }\n'
        'fn main() int { let s = "x".clone(); return both(proxy(s), s) }\n'
    )
    yield 'move-same-call-proxy-Str', both_proxy_s, conflict(both_proxy_s, 'both(proxy(s), s)', 's'), [], False

    # F-09c: braced ctor, named-arg positional ctor, and list literal moving Str.
    braced_str = (
        'type W { s Str }\nfn proxy(s str) str { return s }\n'
        'fn main() int { let s = "x".clone(); let v = proxy(s); let w = W { s: s }; return v.len() + w.s.len() }\n'
    )
    yield 'move-braced-ctor-str', braced_str, conflict(braced_str, 'W { s: s }', 's'), [], False

    named_pos_str = (
        'type W { s Str }\nfn proxy(s str) str { return s }\n'
        'fn main() int { let s = "x".clone(); let v = proxy(s); let w = W(s: s); return v.len() + w.s.len() }\n'
    )
    yield 'move-named-pos-ctor-str', named_pos_str, conflict(named_pos_str, 'W(s: s)', 's'), [], False

    array_lit_str = (
        'fn proxy(s str) str { return s }\n'
        'fn main() int { let s = "x".clone(); let v = proxy(s); let xs = [s]; return v.len() + xs.len() }\n'
    )
    yield 'move-array-lit-str', array_lit_str, conflict(array_lit_str, '[s]', 's'), [], False

    # F-09d: implicit move of owning record C { s Str } across let/assign/ctor/variant/list.
    rec_let = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn main() int { let c = C("x".clone()); let v = proxy(c.s); let t = c; return v.len() + t.s.len() }\n'
    )
    yield 'move-rec-let-live', rec_let, conflict(rec_let, 'let t = c', 'let t = c'), [], False

    rec_braced = (
        'type C { s Str }\ntype B { c C }\nfn proxy(s str) str { return s }\n'
        'fn main() int { let c = C("x".clone()); let v = proxy(c.s); let b = B { c: c }; return v.len() + b.c.s.len() }\n'
    )
    yield 'move-rec-braced-ctor-live', rec_braced, conflict(rec_braced, 'B { c: c }', 'c'), [], False

    rec_some = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn main() int { let c = C("x".clone()); let v = proxy(c.s); let o = Some(c); return v.len() }\n'
    )
    yield 'move-rec-some-live', rec_some, conflict(rec_some, 'Some(c)', 'c'), [], False

    rec_array = (
        'type C { s Str }\nfn proxy(s str) str { return s }\n'
        'fn main() int { let c = C("x".clone()); let v = proxy(c.s); let xs = [c]; return v.len() + xs.len() }\n'
    )
    yield 'move-rec-array-lit-live', rec_array, conflict(rec_array, '[c]', 'c'), [], False

    plain_copy_ctrl = (
        'type P { n int }\nfn proxy(p P) str { return "aa" }\n'
        'fn main() int { let p = P(40); let v = proxy(p); let q = p; return v.len() + q.n }\n'
    )
    yield 'copy-plain-rec-with-view-ok', plain_copy_ctrl, 42, [
        ('proxy(p)', [(0, 'p', 'p', 'shared')])], False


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
