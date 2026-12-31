"""Single-file Auto programs for the two parameter modes and the edit sequence."""
from dataclasses import dataclass
from hashlib import sha256
from pathlib import Path

LANGUAGE = Path(__file__).resolve().parents[4] / "crates/auto-lang/test/cases/language"
RECORDS = "15_generics/record-templates.case.ad"
METHODS = "15_generics/spec-methods.case.ad"
BORROWS = "12_ownership/borrows-moves.case.ad"
ARRAYS = "07_collections/array-type-syntax.case.ad"

MINIMAL = """type A { n int
 fn value() int { return .n } }
fn get<T>(a T) int { return a.value() }
fn main() int { let a = A { n: 42 }
 let x = get(a)
 return get(a) }
"""


@dataclass(frozen=True)
class Case:
    name: str
    source: str
    expected: int | str
    params: tuple[tuple[str, bool], ...] = ()


def require(ok, message):
    if not ok:
        raise AssertionError(message)


def fixture(path, key):
    text = (LANGUAGE / path).read_bytes()
    marker = f'id: "av.parity.{key}"'.encode()
    require(text.count(marker) == 1, key)
    body = text.split(marker)[1].split(b"## Case:")[0]
    source = body.split(b'```auto\n')[1].split(b'```')[0]
    require(source.endswith(b"\n"), key)
    return source.decode("utf-8")


def modes():
    for kind in ("generic", "concrete"):
        for mode in ("unmarked", "move"):
            for calls in (1, 2):
                generic, move = kind == "generic", mode == "move"
                decl = "get<T>(a T)" if generic else "get(a A)"
                if move:
                    decl = decl.replace("(a ", "(move a ")
                src = MINIMAL.replace("get<T>(a T)", decl)
                if calls == 1:
                    src = src.replace(" let x = get(a)\n", "")
                yield Case(f"{kind}-{mode}-{calls}", src,
                           "verify.ownership-required" if move else 42,
                           (("a", move),) if generic else ())


def edits():
    base = fixture(RECORDS, "1364.multi-bound-alternating-instances")
    require(sha256(base.encode()).hexdigest() ==
            "b06a09cbee3de21eddf2760f2fa9f4173161a8677f54024859fdae2104bc394e",
            "1364 bytes changed")
    yield Case("base", base, 42)
    yield Case("shift", base.replace("    let x", "\n    let x"), 42)
    yield Case("body", base.replace("b.second()", "b.second() + 1"), 0)
    yield Case("signature", base.replace("b U)", "b U, pad int)")
               .replace("choose(a, b)", "choose(a, b, 0)")
               .replace("choose(b, a)", "choose(b, a, 0)"), 42)
    missing = base.replace("type Beta as First, Second", "type Beta as Second")
    yield Case("missing", missing, "source.instances-bound")
    restored = missing.replace("type Beta as Second", "type Beta as First, Second")
    require(restored == base, "restore failed")
    yield Case("restore", restored, 42)
    yield Case("plain", "fn main() int { return 42 }\n", 42)


def boundaries():
    base = next(edits()).source
    for pair, value in (("a, b", 42), ("b, a", 43)):
        src = base.split("    let x")[0] + f"    return choose({pair})\n}}\n"
        yield Case(f"isolated-{value}", src, value)
    for name in ("local-generic-alias-explicit", "generic-record-nested-from-parameter",
                 "generic-record-owner"):
        yield Case(name, fixture(RECORDS, "1088." + name), 42)
    for name, value in (("owned-text-instance", 4), ("typed-list-instance", 42),
                        ("generic-enum-owned-payload", 4)):
        yield Case(name, fixture(METHODS, "1088." + name), value)
    src = fixture(RECORDS, "1088.local-generic-alias-explicit")
    retained = src.replace("value: 42", "value: 21").replace(
        "return b.value", "return v.value + b.value")
    yield Case("retained-copy", retained, 42)
    yield from parameter_writes(retained)
    yield Case("nominal-param", """type A { n int }
fn same<T>(a A, x T) int { return a.n + x }
fn main() int { let a = A { n: 40 }
    let n = same(a, 1)
    return same(a, 2) }
""", 42, (("a", False), ("x", False)))
    for reverse, shadow in ((False, False), (True, False), (False, True)):
        names = (("a", False), ("b", True))
        if reverse:
            names = names[::-1]
        decl = "move b T, a T" if reverse else "a T, move b T"
        args = "y.move, x" if reverse else "x, y.move"
        body = "return a.tags.len() + b.tags.len()"
        if shadow:
            body = """let n = a.tags.len()
    if n == 2 { let a = b.tags.len(); return n + a }
    return 0"""
        source = f"""type Res {{ tags []int }}
fn both<T>({decl}) int {{
    {body}
}}
fn main() int {{
    let x = Res {{ tags: [1, 2] }}
    let y = Res {{ tags: [3] }}
    let n = both<Res>({args})
    return n + x.tags.len()
}}
"""
        name = "mixed-shadow" if shadow else "mixed-reverse" if reverse else "mixed"
        yield Case(name, source, 5, names)


def parameter_writes(retained):
    """F-01: the RHS of a write may be a borrowed record parameter."""
    # Keep the IntBox alias from 1088. The caller reads both the original
    # record and the returned copy, including after a branch-local binding.
    require(retained.count("T { return x }") == 1 and "v.value + b.value" in retained,
            "expected 1088 identity and a caller-side read after the call")
    for kind in ("let", "var"):
        yield Case(f"retained-{kind}", retained.replace("return x", f"{kind} y = x; return y"), 42)
    yield Case("retained-branch", retained.replace(
        "return x", "if x.value == 21 { let y = x; return y }; return x"), 42)
    yield Case("retained-read", retained.replace("T { return x }", "int { let y = x; return y.value }")
               .replace("v.value + b.value", "v.value + b"), 42)

    # In both assignment cases y starts with a different value.
    borrowed = (("x", False),)
    yield Case("retained-assign", """type A { n int }
fn identity<T>(x T) T { var y = A { n: 0 }; y = x; return y }
fn main() int { let v = A { n: 21 }; let b = identity<A>(v); return v.n + b.n }
""", 42, borrowed)
    yield Case("retained-field", """type A { n int }
type B { a A }
fn identity<T>(x T) T { var y = B { a: A { n: 0 } }; y.a = x; return y.a }
fn main() int { let v = A { n: 21 }; let b = identity<A>(v); return v.n + b.n }
""", 42, borrowed)

    reject = "verify.ownership-required"
    resource_alias = """type A { tags []int }
fn identity<T>(x T) T { let y = x; return y.move }
fn main() int { let v = A { tags: [42] }; let b = identity<A>(v); return b.tags[0] }
"""
    yield Case("resource-rhs-let", resource_alias, reject, borrowed)
    yield Case("resource-rhs-var", resource_alias.replace("let y", "var y"), reject, borrowed)
    yield Case("resource-rhs-read", """type A { tags []int }
fn identity<T>(x T) int { let y = x; return y.tags.len() }
fn main() int { let v = A { tags: [42] }; let b = identity<A>(v); return b + v.tags.len() }
""", reject, borrowed)
    yield Case("resource-rhs-assign", """type A { tags []int }
fn identity<T>(x T) int { var y = A { tags: [2] }; y = x; return y.tags.len() }
fn main() int { let v = A { tags: [1, 2] }; let b = identity<A>(v); return v.tags.len() + b }
""", reject, borrowed)
    yield Case("resource-rhs-field", """type A { tags []int }
type B { a A }
fn identity<T>(x T) int { var y = B { a: A { tags: [2] } }; y.a = x; return 42 }
fn main() int { let v = A { tags: [1, 2] }; return identity<A>(v) }
""", reject, borrowed)
    yield Case("move-parameter-local", """type A { tags []int }
fn identity<T>(move x T) T { let y = x.move; return y.move }
fn main() int { let v = A { tags: [42] }; let b = identity<A>(v.move); return b.tags[0] }
""", 42, (("x", True),))


def transfers():
    for path, name, result in (
        (BORROWS, "1145.move-transfer-value", "mir.ownership-required"),
        (BORROWS, "1145.repeat-move-keeps-source-live", "mir.ownership-required"),
        (ARRAYS, "1346.move-resource-record-ok", 2),
        (ARRAYS, "1346.move-then-read-rejected", "mir.use-after-move"),
    ):
        src = fixture(path, name)
        yield Case(name, src, result)
        fn, arg, ty = ("sink", "r", "Res") if path == ARRAYS else ("consume", "b", "Boxed")
        generic = src.replace(f"{fn}(move {arg} {ty})", f"{fn}<T>(move {arg} T)")
        generic = generic.replace(f"{fn}({arg}.move)", f"{fn}<{ty}>({arg}.move)")
        yield Case(name + "-generic", generic, result, ((arg, True),))


def variants():
    """F-02: the payload must own its record before constructing the variant."""
    for name, ty, ctor, other in (
        ("option", "?A", "Some", "None"),
        ("enum", "Box", "Box.Full", "Box.Empty"),
        ("ok", "!A", "Ok", "Err(e)"),
        # Use the concrete declaration for Err. A Result<int,A> annotation
        # inside the template currently stops at type.unresolved.
        ("err", "Result<int,A>", "Err", "Ok(e)"),
    ):
        for resource in (False, True):
            field, value, read = (("tags []int", "tags: [1,2]", "tags.len()") if resource
                                  else ("n int", "n: 21", "n"))
            expected = "verify.ownership-required" if resource else 42
            kind = "resource" if resource else "plain"
            head = f"type A {{ {field} }}\n"
            if name == "enum":
                head += "enum Box { Full A; Empty }\n"
            annotation = f" {ty}" if name in ("ok", "err") else ""
            match = f"{ctor}(y) -> return y.{read}; {other} -> return 0"
            body = f"let q{annotation} = {ctor}(x); is q {{ {match} }}"
            for generic in ((False,) if name == "err" else (False, True)):
                decl = "fn wrap<T>(x T)" if generic else "fn wrap(x A)"
                call = "wrap<A>(v)" if generic else "wrap(v)"
                params = (("x", False),) if generic else ()
                key = f"variant-{name}-{'generic' if generic else 'concrete'}"
                main = f"fn main() int {{ let v = A {{ {value} }}; let b = {call}; "
                local = f"{head}{decl} int {{ {body} }}\n{main}return v.{read} + b }}\n"
                yield Case(f"{key}-local-{kind}", local, expected, params)
                both = match.replace("return y.", f"return v.{read} + y.")
                direct = f"{head}{decl} {ty} {{ return {ctor}(x) }}\n{main}is b {{ {both} }} }}\n"
                yield Case(f"{key}-return-{kind}", direct, expected, params)
                if not generic and name != "err":
                    continue

                if resource:
                    moved = local.replace("(x ", "(move x ").replace("(v)", "(v.move)")
                    moved = moved.replace(f"{ctor}(x)", f"{ctor}(x.move)").replace(
                        "return v.tags.len() + b", "return b + 40")
                    yield Case(f"{key}-explicit", moved, 42, (("x", True),) if generic else ())
                else:
                    copied = local.replace("let q ", "let temp = x; let q ").replace(
                        f"{ctor}(x)", f"{ctor}(temp)")
                    yield Case(f"{key}-copied", copied, 42, params)

                if name != "option":
                    continue
                for form, expr in (("parens", "(x)"), ("view", "x.view")):
                    yield Case(f"{key}-{form}-{kind}", local.replace("Some(x)", f"Some({expr})"),
                               expected, params)
                forwarded = local.replace("let q = Some(x);",
                                          "return unpack(Some(x)) }\nfn unpack(q ?A) int {")
                yield Case(f"{key}-forward-{kind}", forwarded, expected, params)
                nested = local.replace("fn wrap", "type P { a A }\nfn wrap").replace(
                    "Some(x)", "Some(x.a)").replace("let b = wrap<A>(v)",
                                                   "let p = P(v); let b = wrap<P>(p)")
                yield Case(f"{key}-field-{kind}", nested.replace("return v.", "return p.a."),
                           expected, params)


def combined():
    """F-03 & F-04: generic multi-parameter writeback and template-present alias checks."""
    # F-03: generic multi-param mut writeback, slot order, named args, and boundaries.
    yield Case("writeback-generic-other", """type P { n int }
fn bump<T>(mut a T,b T) { a.n = a.n + b.n }
fn main() int { var p=P(21); let q=P(21); bump<P>(p.mut,q); return p.n }
""", 42)
    yield Case("writeback-generic-alias", """type P { n int }
fn bump<T>(mut a T,b T) { a.n = a.n + b.n }
fn main() int { var p=P(21); let q=P(21); bump<P>(p.mut,p); return p.n }
""", "verify.mut-conflict")
    yield Case("writeback-generic-mut-concrete", """type P { n int }
fn bump<T>(mut a P,b T) { a.n = a.n + b.n }
fn main() int { var p=P(21); let q=P(21); bump<P>(p.mut,q); return p.n }
""", 42)
    yield Case("writeback-generic-read-concrete", """type P { n int }
fn bump<T>(mut a T,b P) { a.n = a.n + b.n }
fn main() int { var p=P(21); let q=P(21); bump<P>(p.mut,q); return p.n }
""", 42)
    yield Case("writeback-generic-reverse", """type P { n int }
fn bump<T>(b T,mut a T) { a.n = a.n + b.n }
fn main() int { var p=P(21); let q=P(21); bump<P>(q,p.mut); return p.n }
""", 42)
    yield Case("writeback-generic-named", """type P { n int }
fn bump<T>(mut a T,b T) { a.n = a.n + b.n }
fn main() int { var p=P(21); let q=P(21); bump<P>(b:q,a:p.mut); return p.n }
""", 42)
    yield Case("writeback-generic-solo", """type P { n int }
fn bump<T>(mut a T) { a.n = a.n + 21 }
fn main() int { var p=P(21); bump<P>(p.mut); return p.n }
""", 42)
    yield Case("writeback-generic-readonly-write", """type P { n int }
fn bump<T>(a T,b T) { a.n = a.n + b.n }
fn main() int { var p=P(21); let q=P(21); bump<P>(p,q); return p.n }
""", "verify.immutable-write")
    yield Case("writeback-generic-computed-rejected", """type P { n int }
fn proxy<T>(x T) T { return x }
fn bump<T>(mut a T,b T) { a.n = a.n + b.n }
fn main() int { var p=P(21); bump<P>(p.mut,proxy<P>(p)); return p.n }
""", "verify.resource-unknown")
    yield Case("writeback-generic-resource-rejected", """type R { tags []int }
fn bump<T>(mut a T,b T) { }
fn main() int { var p=R([1]); let q=R([2]); bump<R>(p.mut,q); return p.tags.len() }
""", "verify.resource-unknown")
    yield Case("writeback-inferred-other", """type P { n int }
fn bump<T>(mut a T,b T) { a.n = a.n + b.n }
fn main() int { var p=P(21); let q=P(21); bump(p.mut,q); return p.n }
""", 42)
    yield Case("writeback-inferred-alias", """type P { n int }
fn bump<T>(mut a T,b T) { a.n = a.n + b.n }
fn main() int { var p=P(21); let q=P(21); bump(p.mut,p); return p.n }
""", "verify.mut-conflict")

    # F-04: receiver/field alias checks inside instances and alongside templates.
    inside = """type P { n int; mut fn bump(b P) { self.n = self.n + b.n } }
fn f<T>(x T) int { var p=x; let q=P(21); p.bump(p); return p.n }
fn main() int { let r=P(21); return f<P>(r) }
"""
    yield Case("inside-alias-plain", inside, "verify.mut-conflict")
    yield Case("inside-alias-view", inside.replace("p.bump(p)", "p.bump(p.view)"), "verify.mut-conflict")
    yield Case("inside-alias-named", inside.replace("p.bump(p)", "p.bump(b: p)"), "verify.mut-conflict")
    yield Case("inside-alias-local-ctor", inside.replace("var p=x;", "var p=P(x.n);"), "verify.mut-conflict")
    yield Case("inside-other-plain", inside.replace("p.bump(p)", "p.bump(q)"), 42)
    yield Case("inside-other-view", inside.replace("p.bump(p)", "p.bump(q.view)"), 42)

    field_tpl = """type C { s Str }
fn tick(mut c C) int { c.s = "ok".clone(); return 40 }
fn sum(a str,b int) int { return a.len() + b }
fn get<T>(x T) T { return x }
fn main() int { var c = C("".clone()); return sum(c.s, tick(c.mut)) }
"""
    yield Case("tpl-field-unused-alias", field_tpl, "verify.mut-conflict")
    yield Case("tpl-field-used-alias", field_tpl.replace("return sum(", "return get<int>(sum(").replace(")) }", "))) }"), "verify.mut-conflict")
    yield Case("tpl-field-clone-control", field_tpl.replace("c.s,", "c.s.clone(),"), 40)
    yield Case("tpl-field-other-control", field_tpl.replace("return sum(c.s,", 'let d = C("ab".clone()); return sum(d.s,'), 42)

    concrete_tpl = """type P { n int; mut fn bump(b P) { self.n = self.n + b.n } }
fn get<T>(a T) int { return a.n }
fn main() int { var p = P(21); let q = P(21); p.bump(p); return p.n }
"""
    yield Case("tpl-concrete-unused-alias", concrete_tpl, "verify.mut-conflict")
    yield Case("tpl-concrete-used-alias", concrete_tpl.replace("p.bump(p);", "let k = get<P>(q); p.bump(p);"), "verify.mut-conflict")
    yield Case("tpl-concrete-other-control", concrete_tpl.replace("p.bump(p);", "p.bump(q);"), 42)

    # F-05a: generic for (cond) and for (true) loop-carried live str view conflicts.
    yield Case("f05a-generic-for-cond-dangling", """type C { s Str }
fn proxy<T>(c T) str { return c.s.to(str) }
fn touch<T>(mut c T) { c.s = "changed".clone() }
fn main() int { var c = C("hello".clone()); let v = proxy<C>(c); var acc = 0; var i = 0; for (i < 2) { acc = acc + v.len(); touch<C>(c.mut); i = i + 1 }; return acc }
""", "verify.mut-conflict")
    yield Case("f05a-generic-instance-for-cond-dangling", """type C { s Str }
fn proxy<T>(c T) str { return c.s.to(str) }
fn touch<T>(mut c T) { c.s = "changed".clone() }
fn run<T>(mut c T) int { let v = proxy<T>(c); var acc = 0; var i = 0; for (i < 2) { acc = acc + v.len(); touch<T>(c.mut); i = i + 1 }; return acc }
fn main() int { var c = C("hello".clone()); return run<C>(c.mut) }
""", "verify.mut-conflict")
    yield Case("f05a-generic-for-true-dangling", """type C { s Str }
fn proxy<T>(c T) str { return c.s.to(str) }
fn touch<T>(mut c T) { c.s = "changed".clone() }
fn main() int { var c = C("hello".clone()); let v = proxy<C>(c); var i = 0; for (true) { let k = v.len(); touch<C>(c.mut); i = i + 1; if i >= 2 { break } }; return i }
""", "verify.mut-conflict")
    yield Case("f05a-generic-for-cond-after-mut-ok", """type C { s Str }
fn proxy<T>(c T) str { return c.s.to(str) }
fn touch<T>(mut c T) { c.s = "changed".clone() }
fn main() int { var c = C("hello".clone()); var acc = 0; var i = 0; for (i < 2) { touch<C>(c.mut); let v = proxy<C>(c); acc = acc + v.len(); i = i + 1 }; return acc + 28 }
""", 42)

    # F-05b: lexical-block lifetime for same-block dead str view in generic calls.
    yield Case("f05b-generic-same-block-dead-view", """type C { s Str }
fn touch<T>(mut c T) { c.s = "changed".clone() }
fn main() int { var c = C("hello".clone()); let v str = c.s.to(str); let k = v.len(); touch<C>(c.mut); return k + c.s.len() + 30 }
""", "verify.mut-conflict")
    yield Case("f05b-generic-inner-block-view-ok", """type C { s Str }
fn touch<T>(mut c T) { c.s = "changed".clone() }
fn main() int { var c = C("hello".clone()); var k = 0; if true { let v str = c.s.to(str); k = v.len() }; touch<C>(c.mut); return k + c.s.len() + 30 }
""", 42)

    # F-06a/b/c: generic return x.move, braced record ctor, and list literal with live str view.
    yield Case("f06a-generic-return-move-with-view", """type C { s Str }
fn pass<T>(move x T) T { let v str = x.s.to(str); let k = v.len(); return x.move }
fn main() int { let c = C("hello".clone()); let r = pass<C>(c.move); return r.s.len() + 37 }
""", "verify.mut-conflict")
    yield Case("f06a-generic-return-move-inner-block-ok", """type C { s Str }
fn pass<T>(move x T) T { var k = 0; if true { let v str = x.s.to(str); k = v.len() }; return x.move }
fn main() int { let c = C("hello".clone()); let r = pass<C>(c.move); return r.s.len() + 37 }
""", 42)
    yield Case("f06b-generic-braced-ctor-str-move", """type Box<T> { s T }
fn main() int { let s = "hello".clone(); let v str = s.to(str); let b = Box<Str> { s: s }; return v.len() + b.s.len() + 32 }
""", "verify.mut-conflict")
    yield Case("f06c-generic-array-lit-str-move", """fn id<T>(x T) int { return x }
fn main() int { let s = "hello".clone(); let v str = s.to(str); let xs = [s]; return v.len() + xs.len() + id<int>(36) }
""", "verify.mut-conflict")
    yield Case("f06d-generic-braced-ctor-clone-ok", """type Box<T> { s T }
fn main() int { let s = "hello".clone(); let v str = s.to(str); let b = Box<Str> { s: s.clone() }; return v.len() + b.s.len() + 32 }
""", 42)
    yield Case("f10-generic-double-implicit-str-move", """fn foo2(a Str, b Str) int { return a.len() + b.len() }
fn run<T>(x T) int { let s = "x".clone(); return foo2(s, s) }
fn main() int { return run<int>(1) }
""", "verify.mut-conflict")
    yield Case("f10-generic-implicit-uam-call", """fn foo(x Str) int { return x.len() }
fn run<T>(x T) int { let s = "x".clone(); let n = foo(s); return n + s.len() }
fn main() int { return run<int>(1) }
""", "mir.use-after-move")

    # F-07a: take(a.mut) writeback through generic caller (void and non-void).
    yield Case("f07a-generic-take-mut-void", """type P { n int }
fn take(mut p P) { p.n = 42 }
fn run<T>(mut x T) int { take(x.mut); return x.n }
fn main() int { var p = P(0); let r = run<P>(p.mut); return p.n }
""", 42)
    yield Case("f07a-generic-take-mut-nonvoid", """type P { n int }
fn take(mut p P) int { p.n = 21; return p.n }
fn run<T>(mut x T) int { let r = take(x.mut); return r + x.n }
fn main() int { var p = P(0); return run<P>(p.mut) }
""", 42)

    # F-07b: unrewritten generic mut record parameter (loop in non-void / returning T) rejected cleanly.
    yield Case("f07b-generic-mut-loop-nonvoid", """type P { n int }
fn bump<T>(mut x T) int { var i = 0; for i < 2 { x.n = x.n + 1; i = i + 1 }; return x.n }
fn main() int { var p = P(40); let r = bump<P>(p.mut); return p.n }
""", "mir.type")
    yield Case("f07b-generic-mut-ret-rec", """type P { n int }
fn bump<T>(mut x T) T { x.n = x.n + 1; return x }
fn main() int { var p = P(41); let q = bump<P>(p.mut); return p.n }
""", "mir.type")

    # F-11a: generic variant (enum) implicit move rejected cleanly.
    yield Case("f11a-generic-enum-ctor-uam", """enum E { A int; B }
type Box { v E }
fn run<T>(x T) int { let e = E.A(21); let b = Box(e); is e { E.A(n) -> return n; E.B -> return 0 } }
fn main() int { return run<int>(1) }
""", "mir.use-after-move")
    yield Case("f11a-generic-enum-reinit-ok", """enum E { A int; B }
type Box { v E }
fn run<T>(x T) int { var e = E.A(1); let b = Box(e); e = E.A(42); is e { E.A(n) -> return n; E.B -> return 0 } }
fn main() int { return run<int>(1) }
""", 42)
