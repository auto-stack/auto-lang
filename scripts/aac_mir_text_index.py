"""Offline evidence for the AAC text ordinal experiment. No compiler mode is added."""

import hashlib
import json
from pathlib import Path
import shutil
import struct
import subprocess

THRESHOLD = 32
LIMIT = 65536
REPO = Path(__file__).resolve().parents[1]


def sha(data):
    return hashlib.sha256(data).hexdigest()


def once(text, old, new):
    if text.count(old) != 1:
        raise ValueError(f"unrecognised source anchor {old!r}")
    return text.replace(old, new)


def observer(source):
    """Instrument a disposable copy. Never use this compiler for timings.

    Record original keys at the point of constant emission and the requested
    keys before resolving them. Neither trace uses the resulting ordinal.
    Only the observer writes a side file, adjacent to the requested ABC.
    """
    text = "use app.paged_file.paged_write_file\nuse std.env.get\n" + source
    for func in ("write_function", "write_instr"):
        text = once(text, f"fn {func}(out List<List<int>>,",
                    f"fn {func}(out List<List<int>>, witness List<List<int>>,")
        text = once(text, f"let status = {func}(out,", f"let status = {func}(out, witness,")
    text = once(text, "    let constants = literals + text_row_count(texts)",
                """    let constants = literals + text_row_count(texts)
    var witness = paged_new()
    word(witness, constants - literals, 4)""")
    text = once(text, "        write_text_const(out, texts, at)",
                """        word(witness, paged_get(texts, at) + 11, 4)
        write_text_const(out, texts, at)""")
    text = once(text, "            let ordinal = ",
                """            word(witness, first + 11, 4)
            let ordinal = """)
    return once(text, "    return checksum(out, fuel, deadline, extra)",
                """    let final_status = checksum(out, fuel, deadline, extra)
    if (final_status != 0) { return final_status }
    word(witness, fuel.get(0), 4)
    return paged_write_file(get("AAC1055_ABC") + ".rows", witness)""")


def counted_observer(source):
    """Diagnostic only. Append (number of key probes * 2 + hit) per request."""
    text = observer(source)
    text = once(text, "fn indexed_text_ordinal(texts List<List<int>>,",
                "fn indexed_text_ordinal(texts List<List<int>>, witness List<List<int>>,")
    text = once(text, "let ordinal = indexed_text_ordinal(texts, first,",
                "let ordinal = indexed_text_ordinal(texts, witness, first,")
    text = once(text, "if (row < 0 || high == 0 || rows.get(0) < 0) { return text_ordinal(texts, row) }",
                """var probes = 0
    if (row < 0 || high == 0 || rows.get(0) < 0) {
        word(witness, 0, 4)
        return text_ordinal(texts, row)
    }""")
    text = once(text, "        if (rows.get(mid) > row) {",
                "        probes = probes + 1\n        if (rows.get(mid) > row) {")
    return once(text,
                "    if (low < rows.len() && rows.get(low) == row) { return ordinals.get(low) }",
                """    if (low < rows.len()) { probes = probes + 1 }
    if (low < rows.len() && rows.get(low) == row) {
        word(witness, probes * 2 + 1, 4)
        return ordinals.get(low)
    }
    word(witness, probes * 2, 4)""")


def missing_key(source):
    """Break the first text Const after independent validation, in a test copy."""
    if "fn indexed_text_ordinal(" in source:
        return once(source, "let ordinal = indexed_text_ordinal(texts, first,",
                    "let ordinal = indexed_text_ordinal(texts, 2000000000,")
    return once(source, "let ordinal = text_ordinal(texts, first)",
                "let ordinal = text_ordinal(texts, 2000000000)")


def stage(original, dest, transform):
    """Only base_abc.at may differ. The destination must be a fresh sibling."""
    scope = Path.home() / "autostack/plan-artifacts/plan-1540"
    if (scope not in original.parents or original.resolve(strict=True) != original
            or any(f.is_symlink() for f in original.rglob("*"))
            or original.parent != dest.parent or dest.exists() or dest.is_symlink()):
        raise ValueError("expected fresh sibling")
    source = original / "base_abc.at"
    changed = transform(source.read_text(encoding="utf-8"))
    shutil.copytree(original, dest, symlinks=False)
    (dest / source.name).write_text(changed, encoding="utf-8")
    return sha(changed.encode())


def require(ok, message):
    if not ok:
        raise ValueError(message)


def predict(rows, requests, enabled=True, *, signals=None):
    """Count key probes, not CPU cycles. Model lower_bound independently."""
    first = {}
    for i, key in enumerate(rows):
        first.setdefault(key, i)
    keys = [key for key in rows if key >= 0]
    ordered = all(a >= b for a, b in zip(keys, keys[1:]))
    active = enabled and len(rows) >= THRESHOLD and ordered
    positions, linear, hits, binary, fallback = [], 0, 0, 0, 0
    for number, key in enumerate(requests):
        before = binary
        idx = first.get(key, -1)
        positions.append(idx)
        cost = idx + 1 if idx >= 0 else len(rows)
        linear += cost
        if active and key >= 0:
            lo, hi = 0, len(keys)
            while lo < hi:
                mid = (lo + hi) // 2
                binary += 1
                if keys[mid] > key:
                    lo = mid + 1
                else:
                    hi = mid
            if lo < len(keys):
                binary += 1
                if keys[lo] == key:
                    hits += 1
                    if signals is not None:
                        require(signals[number] == (binary - before) * 2 + 1,
                                f"wrong indexed path or probe count at {number}")
                    continue
        if signals is not None:
            require(signals[number] == (binary - before) * 2, f"wrong fallback at {number}")
        fallback += cost
    return positions, dict(rows=len(rows), negative_rows=len(rows) - len(keys),
                           duplicate_rows=len(rows) - len(first), ordered=ordered,
                           active=active, lookups=len(requests), hits=hits,
                           linear=linear, binary=binary, fallback=fallback)


def audit(census, witness, abc, owner):
    require(census["schema"] == "aac-text-census/1" and census["owner"] == owner
            and census["abc_sha256"] == sha(abc) and census["abc_bytes"] == len(abc),
            "census identity")
    values = [v for v, in struct.iter_unpack("<I", witness)]
    require(len(values) >= 2 and values[0] == len(census["texts"])
            and values[0] + census["scalar_count"] == census["constants"] <= LIMIT,
            "text count")
    n = values[0]
    rows = [v - 11 for v in values[1:n + 1]]
    queries = [v - 11 for v in values[n + 1:-1]]
    require(len(rows) == n and len(values) == n + census["text_refs"] + 2
            and all(x >= 0 or x in (-10, -11) for x in rows + queries), "row stream")
    expected, facts = predict(rows, queries)
    actual = [item for f in census["functions"] for item in f["refs"]]
    require(len(expected) == len(actual), "reference count")
    for i, (idx, ref) in enumerate(zip(expected, actual)):
        require(idx >= 0 and ref["ordinal"] == idx
                and ref["constant"] == census["scalar_count"] + idx,
                f"wrong text reference at {i}")
    require(facts["linear"] == census["linear_comparisons"], "comparison count")
    return dict(**facts, fuel_left=values[-1], abc=sha(abc), witness=sha(witness))


def read_census(reader, digest, path, owner):
    """Run the pinned AV decoder again. Never accept a cached report."""
    require(not reader.is_symlink() and sha(reader.read_bytes()) == digest, "reader identity")
    result = subprocess.run([reader, path, owner], capture_output=True, check=True, timeout=8)
    require(sha(reader.read_bytes()) == digest, "reader changed")
    return json.loads(result.stdout)


def disabled(source):
    """Freeze the only experimental difference, in an isolated compiler subject."""
    return once(source, "fn text_index_enabled() bool { return true }",
                "fn text_index_enabled() bool { return false }")


def observed_queries(witness, counts):
    """Check every branch and key probe against the original, including misses."""
    values = [v for v, in struct.iter_unpack("<I", witness)]
    counted = [v for v, in struct.iter_unpack("<I", counts)]
    start = 1 + values[0]
    queries = values[start:-1]
    require(len(counted) == start + 2 * len(queries) + 1
            and counted[:start] == values[:start] and counted[-1] == values[-1]
            and counted[start:-1:2] == queries, "counted observation mismatch")
    keys = [v - 11 for v in values[1:start]]
    signals = counted[start + 1:-1:2]
    predict(keys, [v - 11 for v in queries], signals=signals)
    return dict(hits=sum(v % 2 for v in signals),
                binary=sum(v // 2 for v in signals),
                fallback=sum(v % 2 == 0 for v in signals))


SAMPLES = {"generator", "scalar", "single", "empty", "escaped", "unicode", "duplicate",
           "before", "at", "after", "raw", "collection", "wrong-ordinal"}
ROLES = {"old": ("compiler", "old"), "observer": ("observer", "diag0"),
         "on": ("on", "eon"), "off": ("off", "eoff"),
         "candidate_observer": ("observer1", "diag1"), "counted": ("counter", "diag2")}


def check_bindings(sample, baseline):
    name, arms = sample["name"], sample["arms"]
    require(set(arms) == ({"old", "observer"} if baseline else set(ROLES)), "arm set")
    require(len(set(arms.values())) == len(arms), "aliased arm")
    if name == "generator":
        expected = {role: f"t01/g-{suffix}/out.abc" for role, suffix in
                    (("old", "old"), ("observer", "diag0"), ("off", "off"), ("on", "on"),
                     ("candidate_observer", "diag1"), ("counted", "diag2"))}
        owner = "aac1508.auto-parser-auto"
    else:
        expected = {
            "old": f"t02/a0/{name}/original/0/module.abc",
            "observer": f"t02/trace-old/{name}/out.abc",
            "off": f"t02/ao/{name}/candidate/0/module.abc",
            "on": f"t02/ab/{name}/candidate/0/module.abc",
            "candidate_observer": f"t02/trace-on/{name}/out.abc",
            "counted": f"t02/trace-count/{name}/out.abc",
        }
        owner = "app.main"
    require(name in SAMPLES and sample["owner"] == owner
            and all(expected[role] == rel for role, rel in arms.items()), "switched evidence")


def check_subjects(root, read):
    """Bind current product, all alternate inputs, compiler ABCs and tool bytes."""
    current = (REPO / "aac/mir/base_abc.at").read_text()
    old = read("t01/compiler/base_abc.at").decode()
    require(sha(old.encode()) == "70500bb85ed70acd8197182104f78ef597668428e059ace56886939c280bf8d1",
            "not the approved original")
    on = read("t01/on/base_abc.at").decode()
    require(sha(on.encode()) != sha(old.encode()), "candidate matches original")
    require(sha(current.encode()) in (sha(old.encode()), sha(on.encode())),
            "repo base_abc.at matches neither original nor evaluated candidate")
    versions = dict(old=old, observer=observer(old), on=on, off=disabled(on),
                    candidate_observer=observer(on), counted=counted_observer(on))
    shared, tools = None, set()
    for role, (src, label) in ROLES.items():
        d = root / "t01" / src
        files = {p.relative_to(d).as_posix(): sha(read(p.relative_to(root).as_posix()))
                 for p in d.rglob("*.at")}
        require(files.pop("base_abc.at") == sha(versions[role].encode()), "compiler arm mismatch")
        if shared is None:
            shared = files
        require(len(files) == 75 and shared == files, "different compiler closure")
        read(f"t01/{label}/out.abc")
        image = f"t01/{label}-link/image.elf"
        digest = sha(read(image))
        result = json.loads(read(f"t01/{label}-link/result.json"))
        require(result["elf_sha256"] == digest and result["elf_path"] == str(root / image)
                and digest not in tools, "wrong compiler image")
        tools.add(digest)
    generator = root / "t01/generator"
    sources = [read(p.relative_to(root).as_posix()) for p in generator.rglob("*.at")]
    require(len(sources) == 15, "generator closure")


def controls(root, digest, *, baseline=False):
    """Reread the pre-built evidence in a sealed input directory.

    The caller pins controls.json independently. 'observer' is an instrumented
    copy of original. All other entries are untouched products of the same
    project, with a separate trace for each observed compilation.
    """
    require(root.is_absolute() and root.resolve(strict=True) == root, "controls root")
    raw = (root / "controls.json").read_bytes()
    require(sha(raw) == digest, "changed controls")
    bound = json.loads(raw)
    require(bound["schema"] == "aac-text-controls/1", "controls schema")

    def read(rel):
        path = root / rel
        require(not Path(rel).is_absolute() and root in path.parents
                and path.resolve(strict=True) == path, "controls path")
        b = path.read_bytes()
        require(sha(b) == bound["files"][rel], f"changed input {rel}")
        return b

    reader = REPO / "target/debug/examples/aac-text-census"
    if not baseline:
        check_subjects(root, read)
    result = {}
    for sample in bound["samples"]:
        name = sample["name"]
        require(name and name not in result, "duplicate sample")
        arms = sample["arms"]
        check_bindings(sample, baseline)
        base = read(arms["old"])
        for rel in arms.values():
            require(read(rel) == base, "ABC mismatch")
        census = read_census(reader, bound["reader"], root / arms["old"], sample["owner"])
        witness = read(arms["observer"] + ".rows")
        facts = audit(census, witness, base, sample["owner"])
        row = {"predicted": facts}
        if not baseline:
            require(read(arms["candidate_observer"] + ".rows") == witness, "row, query or fuel drift")
            row["observed"] = observed_queries(witness, read(arms["counted"] + ".rows"))
        result[name] = row
    require(set(result) == SAMPLES, "incomplete samples")
    gen = result["generator"]["predicted"]
    require(gen["lookups"] > 0 and gen["hits"] == gen["lookups"], "no generator hits")
    for key, size in (("before", 31), ("at", 32), ("after", 33), ("raw", 32)):
        facts = result[key]["predicted"]
        require(facts["rows"] == facts["lookups"] == size, "wrong threshold input")
    require(result["at"]["predicted"]["abc"] == result["raw"]["predicted"]["abc"],
            "mir-raw diverged")
    return result


def main():
    import argparse
    import time

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--suite", choices=["baseline", "controls", "measure"], required=True)
    parser.add_argument("--sha256", help="independent digest of controls.json")
    parser.add_argument("--pin", help="freeze.json SHA-256 for --suite measure")
    parser.add_argument("--seal", help="complete.json SHA-256 for --suite measure")
    parser.add_argument("--pinned-cores", action="store_true")
    args = parser.parse_args()
    if args.suite == "measure":
        import aac_mir_text_measure as measure
        argv = ["verify", "--root", str(args.root), "--pin", args.pin or "", "--seal", args.seal or ""]
        if args.pinned_cores:
            argv.append("--pinned-cores")
        measure.main(argv)
        return
    require(bool(args.sha256), "missing --sha256")
    start = time.monotonic_ns()
    result = controls(args.root, args.sha256, baseline=args.suite == "baseline")
    elapsed = time.monotonic_ns() - start
    require(elapsed <= 10_000_000_000, "controls over 10 seconds")
    print(json.dumps(dict(samples=result, elapsed_ns=elapsed)))


if __name__ == "__main__":
    main()
