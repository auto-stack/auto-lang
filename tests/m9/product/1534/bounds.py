"""PLAN-1534 T-08. Observe one real AAC instance pass with a prepared driver.

This checks the ordered constraint observations, including the first rejected instance.
No CLI projection, backend, or execution outcome is inferred from the trace.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import subprocess
from time import perf_counter

from fixtures import CASES
from replay import inputs, require, verify_fixture

CONFLICT = -96
UNRESOLVED = -20
BUDGET = -13


def row(call, arg, slot, status=0):
    return (0, *call, 0, *arg, slot, status)


def original_rows(name):
    for call in CASES[name][1]:
        for slot, arg in enumerate(call.args, 1):
            yield row(call.span, arg.span, slot, 0 if arg.satisfied else CONFLICT)
            if not arg.satisfied:
                return


def span(source, text, start=0):
    require(source.count(text, start) == 1, f"ambiguous fixture slice {text!r}")
    lo = source.index(text, start)
    return lo, lo + len(text)


def record_rows(source, annotations, second_status=0):
    # Both the explicit annotation and its inferred constructor are real
    # occurrences. A single checked slot can apply to both after interning.
    for annotation, ident, status in zip(annotations, (b"n", b"b"), (0, second_status), strict=True):
        yield annotation
        prefix = b"Outer { inner: "
        call = span(source, prefix + ident + b" }")
        start = call[0] + len(prefix)
        yield row(call, (start, start + len(ident)), 1, status)


def applications():
    sources, probes = inputs()
    for name, source in sources.items():
        verify_fixture(name, source, probes.get(name))
        rows = list(original_rows(name))
        if name == "inherited-bound-nested-record":
            rows = list(record_rows(source, rows))
        yield name, source, rows

    # Same spelling in two modules. Module-local bytes in helper.at move
    # by six for the changed declaration, independently of main.at's length.
    helper = sources["mixed"].replace(b"fn main()", b"pub fn helper()")
    main = b"use app.helper.helper\nspec First {}\nfn main() int { return helper() }\n"
    shifted = [(1, lo + 6, hi + 6, 1, a + 6, b + 6, slot, result)
               for _, lo, hi, _, a, b, slot, result in original_rows("mixed")]
    yield "other-module", {"main": main, "helper": helper}, shifted

    # Inference follows the formal annotations U,T. Explicit arguments instead
    # contribute their own source spans in declaration order T,U.
    prefix = b"""spec First { fn first() int }
spec Second { fn second() int }
type A as First { n int; fn first() int { return .n } }
type B as Second { n int; fn second() int { return .n } }
type Plain { n int }
fn choose<T has First, U has Second>(a U, b T) int { return b.first() + a.second() }
fn main() int { return """
    for name, expr, slots in (
        ("infer-reversed", b"choose(B(2), A(40))", [(b"A(40)", 0), (b"B(2)", 0)]),
        ("named", b"choose(b: A(40), a: B(2))", [(b"A(40)", 0), (b"B(2)", 0)]),
        ("named-bad", b"choose(b: B(2), a: A(40))", [(b"B(2)", CONFLICT)]),
        ("infer-reversed-bad", b"choose(B(2), Plain(40))", [(b"Plain(40)", CONFLICT)]),
        ("explicit", b"choose<A, B>(B(2), A(40))", [(b"A", 0), (b"B", 0)]),
        ("explicit-bad", b"choose<A, Plain>(Plain(2), A(40))", [(b"A", 0), (b"Plain", CONFLICT)]),
    ):
        source = prefix + expr + b" }\n"
        call = span(source, expr)
        arguments = expr.split(b">", 1)[0] if b"<" in expr else expr
        expected = []
        for slot, (text, status) in enumerate(slots, 1):
            lo, hi = span(arguments, text)
            expected.append(row(call, (call[0] + lo, call[0] + hi), slot, status))
        yield name, source, expected

    # The inferred type of make() is supplied by the caller's annotation.
    context = b"""spec Base { fn value() int { return 42 } }
type Num as Base {}
fn make<T has Base>() T { return Num() }
fn main() int { let n Num = make(); return n.value() }
"""
    yield "result-context", context, [
        row(span(context, b"make()"), span(context, b"Num", context.index(b"let n")), 1)]

    # Distinguish the declaration of Box's method from its nominal claim.
    nested = sources["inherited-bound-nested-record"].replace(
        b"as Derived { inner T }", b"as Derived { inner T; fn extra() int { return 2 } }")
    for name, source, status in (
        ("record-claimed", nested, 0),
        ("record-missing", nested.replace(b"Box<T> as Derived", b"Box<T>"), CONFLICT),
    ):
        expected = []
        for text, arg, result in ((b"Outer<Num>", b"Num", 0), (b"Outer<Box<int>>", b"Box<int>", status)):
            call = span(source, text)
            expected.append(row(call, (call[0] + 6, call[0] + 6 + len(arg)), 1, result))
        rows = list(record_rows(source, expected, status))
        yield name, source, rows
        if status == CONFLICT:
            # An unrelated nominal type must not lend its witness to Box<int>.
            other = b"\ntype Box_i32 as Derived { replacement int }\n"
            yield "record-collision", source + other, rows

    # A second identical type application must not disappear on interning.
    repeated = b"""spec Base {}
type Num as Base { n int }
type Outer<T has Base> { inner T }
fn main() int {
    let n = Num { n: 40 }
    let b = Num { n: 2 }
    let left Outer<Num> = Outer { inner: n }
    let right Outer<Num> = Outer { inner: b }
    return left.inner.n + right.inner.n
}
"""
    sites = [repeated.index(b"Outer<Num>"), repeated.rindex(b"Outer<Num>")]
    require(sites[0] != sites[1], "second type use")
    annotations = [row((lo, lo + 10), (lo + 6, lo + 9), 1) for lo in sites]
    yield "record-repeated", repeated, list(record_rows(repeated, annotations))

    # A single specialization creates two Outer<T> sites. Each site must
    # retain both contributing calls, even when its obligation fails.
    wrapped = repeated.split(b"fn main")[0] + (
        b"fn wrap<T>(v T) int { let x Outer<T> = Outer { inner: v }; return 21 }\n"
        b"fn main() int { return wrap(Num(40)) + wrap(Num(2)) }\n")
    for name, source, status in (
        ("wrapped", wrapped, 0),
        ("wrapped-missing", wrapped.replace(b" as Base", b""), CONFLICT),
    ):
        yield name, source, [
            row(span(source, site), span(source, arg), 1, status)
            for site in (b"Outer<T>", b"Outer { inner: v }")
            for arg in (b"Num(40)", b"Num(2)")
        ]

    # F-01 regressions: cross-module deduplicated type template instances must
    # check bounds at every occurrence using that occurrence's argument module.
    f2_defs = (
        b"pub spec First { fn first() int }\n"
        b"pub type Tag<T has First> { v int }\n"
    )
    f2_main_dedup = (
        b"use app.defs.First\n"
        b"use app.defs.Tag\n"
        b"use app.helper.helper\n"
        b"type Item as First { n int; fn first() int { return .n } }\n"
        b"fn main() int {\n"
        b"    let o Tag<Item> = Tag<Item> { v: 40 }\n"
        b"    return o.v + helper()\n"
        b"}\n"
    )
    f2_main_ctrl = (
        b"use app.helper.helper\n"
        b"fn main() int { return helper() }\n"
    )
    f2_helper = (
        b"use app.defs.Tag\n"
        b"type Item { n int }\n"
        b"pub fn helper() int {\n"
        b"    let o Tag<Item> = Tag<Item> { v: 2 }\n"
        b"    return o.v\n"
        b"}\n"
    )
    m_lo1 = f2_main_dedup.index(b"Tag<Item>")
    m_lo2 = f2_main_dedup.rindex(b"Tag<Item>")
    h_lo1 = f2_helper.index(b"Tag<Item>")
    h_lo2 = f2_helper.rindex(b"Tag<Item>")
    f2d_rows = [
        (2, h_lo1, h_lo1 + 9, 2, h_lo1 + 4, h_lo1 + 8, 1, CONFLICT),
        (2, h_lo2, h_lo2 + 9, 2, h_lo2 + 4, h_lo2 + 8, 1, CONFLICT),
    ]
    f2c_rows = [
        (0, m_lo1, m_lo1 + 9, 0, m_lo1 + 4, m_lo1 + 8, 1, 0),
        (0, m_lo2, m_lo2 + 9, 0, m_lo2 + 4, m_lo2 + 8, 1, 0),
        *f2d_rows,
    ]
    yield "f2c-cross-mod-record-dedup", {"main": f2_main_dedup, "defs": f2_defs, "helper": f2_helper}, f2c_rows
    yield "f2d-cross-mod-record-control", {"main": f2_main_ctrl, "defs": f2_defs, "helper": f2_helper}, f2d_rows

    f2f_defs = f2_defs + b"pub fn wrap<T>() int { let o Tag<T> = Tag<T> { v: 21 }; return o.v }\n"
    f2f_main_dedup = (
        b"use app.defs.First\n"
        b"use app.defs.wrap\n"
        b"use app.helper.helper\n"
        b"type Item as First { n int; fn first() int { return .n } }\n"
        b"fn main() int { return wrap<Item>() + helper() }\n"
    )
    f2f_helper = (
        b"use app.defs.wrap\n"
        b"type Item { n int }\n"
        b"pub fn helper() int { return wrap<Item>() }\n"
    )
    d_lo1 = f2f_defs.index(b"Tag<T>")
    d_lo2 = f2f_defs.rindex(b"Tag<T>")
    mw_arg = span(f2f_main_dedup, b"wrap<Item>()")
    mw_a = (mw_arg[0] + 5, mw_arg[0] + 9)
    hw_arg = span(f2f_helper, b"wrap<Item>()")
    hw_a = (hw_arg[0] + 5, hw_arg[0] + 9)
    f2g_rows = [
        (1, d_lo1, d_lo1 + 6, 2, *hw_a, 1, CONFLICT),
        (1, d_lo2, d_lo2 + 6, 2, *hw_a, 1, CONFLICT),
    ]
    f2f_rows = [
        (1, d_lo1, d_lo1 + 6, 0, *mw_a, 1, 0),
        (1, d_lo1, d_lo1 + 6, 2, *hw_a, 1, CONFLICT),
        (1, d_lo2, d_lo2 + 6, 0, *mw_a, 1, 0),
        (1, d_lo2, d_lo2 + 6, 2, *hw_a, 1, CONFLICT),
    ]
    yield "f2f-cross-mod-wrap-dedup", {"main": f2f_main_dedup, "defs": f2f_defs, "helper": f2f_helper}, f2f_rows
    yield "f2g-cross-mod-wrap-control", {"main": f2_main_ctrl, "defs": f2f_defs, "helper": f2f_helper}, f2g_rows


def inheritance():
    # 1527 @ 3b8c7c3649: Num -> Derived -> Base -> Derived is unresolved,
    # even though the requested bound is reached before the back-edge.
    graphs = [
        ("inherits", "Base", "Derived: Base", 0),
        ("missing-edge", "Base", "Derived", CONFLICT),
        ("missing-parent", "Base", "Derived: Missing", UNRESOLVED),
        ("cycle", "Base", "First: Derived {}\nspec Derived: First", UNRESOLVED),
        ("cycle-at-bound", "Base: Derived", "Derived: Base", UNRESOLVED),
        ("diamond", "Base", "Left: Base {}\nspec Right: Base {}\nspec Derived: Left + Right", 0),
    ]
    for edges, status in ((8, 0), (9, BUDGET)):
        chain = ["Derived", *(f"Parent{i}" for i in range(1, edges)), "Base"]
        derived = " {}\nspec ".join(f"{a}: {b}" for a, b in zip(chain, chain[1:]))
        graphs.append((f"depth-{edges}", "Base", derived, status))
    for name, base, derived, status in graphs:
        source = (f"spec {base} {{ fn value() int {{ return 42 }} }}\nspec {derived} {{}}\n"
                  "type Num as Derived {}\nfn get<T has Base>(x T) int { return x.value() }\n"
                  "fn main() int { return get(Num()) }\n").encode()
        yield name, source, [row(span(source, b"get(Num())"), span(source, b"Num()"), 1, status)]
        if name == "inherits":
            base, body = source.split(b"\n", 1)
            for imported in (False, True):
                main = (b"use app.common.Base\n" if imported else b"") + body
                modules = {"main": main, "common": b"pub " + base + b"\n"}
                yield ("imported" if imported else "not-imported", modules,
                       [row(span(main, b"get(Num())"), span(main, b"Num()"), 1, 0 if imported else UNRESOLVED)])

    unknown = (b"type Num {}\nfn get<T has Missing>(x T) int { return 42 }\n"
               b"fn main() int { return get(Num()) }\n")
    yield "unknown-spec", unknown, [row(span(unknown, b"get(Num())"), span(unknown, b"Num()"), 1, UNRESOLVED)]
    integer = (b"spec Base {}\nfn get<T has Base>(x T) int { return 0 }\n"
               b"fn main() int { return get(42) }\n")
    yield "builtin-int", integer, [row(span(integer, b"get(42)"), span(integer, b"42"), 1, CONFLICT)]


def verify_worksheet(name, lines, expected):
    # Record-only worksheets consist of TYPE rows. Function templates also
    # publish the instance table and one CALL per use, even after deduplication.
    if name in ("record-repeated", "record-claimed", "inherited-bound-nested-record"):
        types = ["TYPE Outer_Num"]
        if name != "record-repeated":
            types.extend(["TYPE Box_i32", "TYPE Outer_Box_i32"])
        require(lines == types, ("record worksheet", lines))
        return
    require(lines[0] == "aac.instance-report/1", ("worksheet header", lines))
    instances = [line.split()[1] for line in lines if line.startswith("INSTANCE ")]
    calls = [line.split() for line in lines if line.startswith("CALL ")]
    positions = [f"{lo}..{hi}" for _, lo, hi, _, _, _, slot, _ in expected if slot == 1]
    if name == "wrapped":
        positions = [f"{lo - len(b'wrap(')}..{hi + 1}" for _, _, _, _, lo, hi, _, _ in expected[:2]]
        require(len(instances) == 1 and lines[-1] == "TYPE Outer_Num", lines)
    require([c[2:] for c in calls] == [["app.main", pos] for pos in positions], ("CALL positions", calls))
    keys = [c[1] for c in calls]
    require(instances == list(dict.fromkeys(keys)), ("instance keys", instances, keys))
    if name in ("multi-bound-alternating-instances", "restored"):
        require(len(instances) == 2 and keys[0] == keys[2] != keys[1], "alternating instance identity")


def verify_evidence(folder, expected):
    proofs = (folder / "trace.edges").read_text().splitlines()
    require(len(proofs) == len(expected), ("missing slot proofs", proofs))
    for proof, observation in zip(proofs, expected, strict=True):
        param, bound, decl, spec, count, *data = map(int, proof.split())
        require(param >= 0 and bound >= 0 and count == len(data) and count % 3 == 0, proof)
        owners, refs, targets = data[::3], data[1::3], data[2::3]
        for i, owner in enumerate(owners):
            require(refs[i] >= 0 and (owner == decl or owner in targets[:i]), proof)
        status = observation[-1]
        if status == 0:
            require(decl >= 0 and spec >= 0 and spec in targets and min(targets) >= 0, proof)
        if status == CONFLICT:
            require(spec >= 0 and spec not in targets and all(t >= 0 for t in targets), proof)
        name = folder.name
        if name in ("cycle", "cycle-at-bound"):
            require(len(targets) == 3 and targets[0] == targets[2] and owners[1:] == targets[:2], proof)
            require((spec in targets) == (name == "cycle-at-bound"), proof)
        if name == "diamond":
            require(len(targets) == 5 and targets.count(spec) == 2 and targets[1] != targets[3], proof)
        if name == "missing-parent":
            require(len(targets) == 2 and targets[1] == -1, proof)
        if name in ("unknown-spec", "not-imported"):
            require(spec < 0 and not targets, proof)
        if name in ("depth-8", "depth-9"):
            require(len(targets) == int(name.split("-")[1]) + 1 and targets[-1] == spec, proof)


def run(driver, folder, source, expected, budget=None):
    folder.mkdir()
    modules = source if isinstance(source, dict) else {"main": source}
    for module, data in modules.items():
        (folder / f"{module}.at").write_bytes(data)
    worksheet, abc = folder / "worksheet", folder / "s.abc"
    report, trace = folder / "report", folder / "trace"
    env = dict(A2X_RT_BUDGET="2199023255552", AAC1047_STEPS="200000000",
               AAC1047_SYS_TARGET="Linux", AAC1047_TYPED="1", AAC1055_ABC=str(abc),
               AAC1047_PROJECT=str(folder), AAC1047_PACKAGE="app", AAC1047_INVENTORY="\n".join(modules),
               AAC1047_OUTPUT=str(report), AAC1534_TRACE=str(trace),
               AAC1048_INSTANCES="1", AAC1048_WORKSHEET=str(worksheet))
    if budget is not None:
        env["AAC1534_FUEL"] = str(budget)
    proc = subprocess.run([driver], env=env, cwd=folder, capture_output=True, timeout=8)
    require(proc.returncode == 0, (proc.returncode, proc.stderr, proc.stdout))
    for module, data in modules.items():
        require((folder / f"{module}.at").read_bytes() == data, "driver modified input")
    if not trace.is_file():
        detail = report.read_bytes()[:512] if report.is_file() else (proc.stdout, proc.stderr)
        raise AssertionError(f"missing constraint trace: {detail!r}")
    status, *lines = trace.read_text().splitlines()
    actual = [tuple(map(int, line.split(" "))) for line in lines]
    want = next((r[-1] for r in expected if r[-1] != 0), 0) if expected else BUDGET
    require(int(status) == want and actual == expected, f"expected {want} {expected}, observed {status} {actual}")
    verify_evidence(folder, expected)
    used = int((folder / "trace.fuel").read_text())
    require(used > 0 and (budget is None or used <= budget), ("fuel consumption", used, budget))
    if budget is not None and want == CONFLICT:
        require(used == budget, ("expected exact fuel", used, budget))
    require(not abc.exists(), "unexpected ABC in worksheet mode")
    report_lines = report.read_text().splitlines()
    require(bool(report_lines), "empty AAC report")
    if want == 0:
        require(report_lines[0] == "aac.type-report/1" and len(report_lines) > 1
                and not any(line.startswith("ERROR ") for line in report_lines), report_lines[:2])
        verify_worksheet(folder.name, worksheet.read_text().splitlines(), expected)
    else:
        code = {CONFLICT: "source.instances-bound", UNRESOLVED: "type.unresolved", BUDGET: "resource.semantic"}
        require(report_lines[0].split()[:2] == ["ERROR", code[want]], ("rejection class", report_lines[0]))
        require(not worksheet.exists(), "worksheet published on rejection")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--driver", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    start = perf_counter()
    driver = args.driver.resolve(strict=True)
    require(driver.is_file() and args.out.is_absolute(), "prepared driver and absolute output required")
    args.out.mkdir()
    cases = [*applications(), *inheritance()]
    require(len({case[0] for case in cases}) == len(cases), "duplicate case")
    print(f"prepare {perf_counter() - start:.9f}s")

    def check(case, budget=None):
        name, source, expected = case
        then = perf_counter()
        try:
            run(driver, args.out / name, source, expected, budget)
        except (AssertionError, OSError, ValueError, subprocess.TimeoutExpired) as exc:
            return name, perf_counter() - then, str(exc)
        return name, perf_counter() - then, None

    failed = []
    with ThreadPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(check, cases))
    # W is the measured cost of this exact source and driver, not a frozen
    # fuel constant. One step short must withhold even the conflict evidence.
    if any(name == "missing-edge" and err is None for name, _, err in results):
        _, source, expected = next(case for case in cases if case[0] == "missing-edge")
        cost = int((args.out / "missing-edge/trace.fuel").read_text())
        require(cost > 1, "invalid missing-edge budget")
        print(f"missing-edge W={cost}, W-1={cost - 1}")
        results.append(check(("fuel-exact", source, expected), cost))
        results.append(check(("fuel-short", source, []), cost - 1))
        results.append(check(("fuel-discovery", source, []), cost * 3 // 5))
    for name, elapsed, error in results:
        print(f"{name} {elapsed:.9f}s", "PASS" if error is None else f"FAIL {error}")
        if error is not None or elapsed > 10:
            failed.append(name)
    elapsed = perf_counter() - start
    print(f"{len(results)} instance-pass cases, {len(failed)} failed, total {elapsed:.9f}s")
    require(not failed and elapsed <= 10, (failed, elapsed))


if __name__ == "__main__":
    main()
