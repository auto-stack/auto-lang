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


def predict(rows, requests, enabled=True):
    """Count key probes, not CPU cycles. Model lower_bound independently."""
    first = {}
    for i, key in enumerate(rows):
        first.setdefault(key, i)
    keys = [key for key in rows if key >= 0]
    ordered = all(a >= b for a, b in zip(keys, keys[1:]))
    active = enabled and len(rows) >= THRESHOLD and ordered
    positions, linear, hits, binary, fallback = [], 0, 0, 0, 0
    for key in requests:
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
                    continue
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


def controls(root, digest):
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
    result = {}
    for sample in bound["samples"]:
        name = sample["name"]
        require(name and name not in result, "duplicate sample")
        arms = sample["arms"]
        require(set(arms) in ({"old", "observer"}, {"old", "observer", "on", "off"}),
                "arm set")
        require(len(set(arms.values())) == len(arms), "aliased arm")
        base = read(arms["old"])
        for rel in arms.values():
            require(read(rel) == base, "ABC mismatch")
        census = read_census(reader, bound["reader"], root / arms["old"], sample["owner"])
        facts = audit(census, read(arms["observer"] + ".rows"), base, sample["owner"])
        if "candidate_observer" in sample:
            rel = sample["candidate_observer"]
            require("on" in arms and rel not in arms.values() and read(rel) == base,
                    "candidate trace source")
            other = audit(census, read(rel + ".rows"), base, sample["owner"])
            require(other == facts, "row, query or fuel drift")
        result[name] = facts
    require(bool(result), "empty controls")
    return result


def main():
    import argparse
    import time

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--suite", choices=["controls"], required=True)
    parser.add_argument("--sha256", required=True, help="independent digest of controls.json")
    args = parser.parse_args()
    start = time.monotonic_ns()
    result = controls(args.root, args.sha256)
    elapsed = time.monotonic_ns() - start
    require(elapsed <= 10_000_000_000, "controls over 10 seconds")
    print(json.dumps(dict(samples=result, elapsed_ns=elapsed)))


if __name__ == "__main__":
    main()
