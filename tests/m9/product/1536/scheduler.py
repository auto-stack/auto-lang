"""Check original UTF-8 spans from the separately prepared Auto scheduler observer."""
import argparse
from pathlib import Path
import subprocess
from time import perf_counter

from replay import LANGUAGE, cases, require

READ, SYNC, VALUE, BORROW, SLEEP, WAIT = range(1, 7)


def span(src, text, start=0):
    lo = src.index(text, start)
    return lo, lo + len(text)


def edge(tag, *spans):
    return [str(tag), *(f"0:{s[0]}..{s[1]}" if s else "-" for s in spans)]


def expected(case):
    """Independent byte oracle for the real 1370 source and its T-00 edits."""
    src = case.source

    def line(start):
        return start, src.index(b"\n", start)

    text = line(src.index(b"let "))
    closure = line(src.index(b"let ", text[1]))
    body = line(src.index(b"() =>"))
    task = line(src.index(b"~{"))
    future = line(src.rindex(b"let ", 0, task[0]))
    read, sleep, wait = case.read, case.sleep, case.wait
    rows = [edge(READ, read, (read[0], read[1] - len(b".len()")), text, body, None)]
    scalar = line(src.index(b"let ", closure[1]))
    if scalar != future:
        call = (src.index(b"= ", scalar[0]) + 2, scalar[1])
        rows.append(edge(SYNC, call, (call[0], call[1] - 2), closure, None, text))
    rows.append(edge(SLEEP, sleep, (sleep[0], sleep[0] + 5), None, task, None))
    if case.value is None:
        rows.append(edge(BORROW, case.call, (case.call[0], case.call[1] - 2), closure, task, text))
    else:
        use = (sleep[1] + 2, src.index(b" + ", sleep[1]))
        rows.append(edge(VALUE, use, use, scalar, task, case.call))
    rows.append(edge(WAIT, wait, (wait[0], wait[1] - len(b".wait")), future, None, task))
    return rows


def controls(src):
    """Extra parser inputs isolate lexical identity and capture, without running user code."""
    for name, edit in [
        ("inner-shadow", b"let size = () => { return 9 }; size()"),
        ("member", b"obj.size()"),
        ("string", b'print("size()"); 9'),
    ]:
        yield name, src.replace(b"size()", edit), (READ, SLEEP, WAIT), None

    shadowed = src.replace(b"sleep(25)", b"let sleep = () => { return 25 }; sleep()")
    yield "local-sleep", shadowed, (READ, BORROW, WAIT), None
    grouped = src.replace(b"f.wait", b"(f).wait")
    owner = grouped.index(b"~{"), grouped.index(b"\n", grouped.index(b"~{"))
    wait = span(grouped, b"(f).wait")
    yield ("grouped-wait", grouped, (READ, SLEEP, BORROW, WAIT),
           edge(WAIT, wait, span(grouped, b"f", wait[0]), (grouped.index(b"let f"), owner[1]), None, owner))
    yield "argument-not-receiver", src.replace(b"f.wait", b"other(f).wait"), (READ, SLEEP, BORROW), None

    # Synchronous 1363 stays outside the cross-task checks, even on escape.
    corpus = (LANGUAGE / "06_functions/references-closures.case.ad").read_bytes()
    for name, tags in [("sync", (READ, SYNC)), ("escape-rejects", (READ,))]:
        key = f'id: "av.parity.1363.closure-borrow-{name}"'.encode()
        source = corpus.split(key)[1].split(b"```auto\n")[1].split(b"```")[0]
        yield "1363-" + name, source, tags, None

    mir = Path(__file__).resolve().parents[3] / "aac-syntax/tests/aac1050_mir.rs"
    _, negative = mir.read_bytes().split(b'let neg_cap = r#"')
    direct = negative.split(b'"#;', 1)[0]
    sync = direct.replace(b"~int", b"int")
    yield "str-sync", sync, (), None
    for name, program, block in [
        ("str-parameter", direct, b"{ print(text); return 42 }"),
        ("str-attribute", b"#[async] " + sync, b"{ print(text); return 42 }"),
        ("str-block", b"fn main(text str) int { let f = ~{ print(text); 42 }; return 0 }",
         b"~{ print(text); 42 }"),
    ]:
        use = span(program, b"text", program.index(block))
        yield name, program, (VALUE,), edge(VALUE, use, use, span(program, b"text str"),
                                            span(program, block), None)

    alias = src.replace(b"let f =", b"let work = size\n    let f =").replace(b"size()", b"work()")
    other = alias.replace(b"work = size", b"work = () => { return 9 }")
    sibling = src.replace(b"let f =", b"if true { let size = () => { return 9 } }\n    let f =")
    for name, source, site in [
        ("equal-width", other, b"work"),
        ("alias", alias, b"work()"),
        ("sibling-shadow", sibling, b"size()"),
        ("inferred", src.replace(b"s Str", b"s"), b"size()"),
        ("no-sleep", src.replace(b"sleep(25); ", b""), b"size()"),
        ("grouped", src.replace(b"size()", b"(size)()"), b"(size)()"),
        ("argument", src.replace(b"size()", b"consume(size)"), b"size"),
        ("nested", src.replace(b"size()", b"let inner = () => { return size() }; inner()"), b"size()"),
    ]:
        task = source.index(b"~{")
        owner = task, source.index(b"\n", task)
        expression = span(source, site, task)
        ident = span(source, b"work" if site.startswith(b"work") else b"size", task)
        decl = source.index(b"let work" if site.startswith(b"work") else b"let size")
        declaration = decl, source.index(b"\n", decl)
        if name == "equal-width":
            origin = source.index(b"() =>", decl), declaration[1]
            yield name, source, (READ, SLEEP, VALUE, WAIT), edge(VALUE, expression, ident, declaration, owner, origin)
        else:
            origin = source.index(b"let s "), source.index(b"\n", source.index(b"let s "))
            tags = (READ, BORROW, WAIT) if name == "no-sleep" else (READ, SLEEP, BORROW, WAIT)
            yield name, source, tags, edge(BORROW, expression, ident, declaration, owner, origin)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("observer", type=Path, help="absolute path printed by m9_1536_sched")
    observer = parser.parse_args().observer
    require(observer.is_absolute() and observer.is_file(), "prepare the observer explicitly")
    started = perf_counter()
    timings = {}

    def run(name, src, steps=10_000, status=0):
        before = perf_counter()
        proc = subprocess.run([observer], check=True, capture_output=True, timeout=3,
                              env={"SCHED_SOURCE": src.decode(), "SCHED_STEPS": str(steps)})
        timings[name] = perf_counter() - before
        header, *rows = proc.stdout.decode().splitlines()
        frontend, result, remaining = header.split()
        require(not proc.stderr and frontend == "value:generated-auto-av"
                and int(result) == status and 0 <= int(remaining) < steps, (name, header, proc.stderr))
        return [row.split() for row in rows], steps - int(remaining)

    fixtures = cases()
    for name, case in fixtures.items():
        rows, used = run(name, case.source)
        require(rows == expected(case), (name, rows, expected(case)))
        if name == "470":
            require(run("exact-budget", case.source, used) == (rows, used), "budget boundary")
            require(run("exhausted", case.source, used - 1, -13) == ([], used - 1), "partial output")

    for name, source, tags, capture in controls(fixtures["470"].source):
        rows, _ = run(name, source)
        require(tuple(int(r[0]) for r in rows) == tags and (not capture or capture in rows), (name, rows))

    for name, seconds in timings.items():
        print(f"{name} {seconds:.6f}s")
    print(f"{len(timings)} passed in {perf_counter() - started:.6f}s")


if __name__ == "__main__":
    main()
