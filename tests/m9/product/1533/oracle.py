"""Assertions over compiler output, independent of the evaluator's return code."""
import re

from cases import require


def worksheet(case, report, sheet):
    if case.name == "missing":
        require(report.startswith("ERROR source.instances-bound ") and
                "resolve" in report and "Beta" in report and "First" in report,
                "wrong missing bound")
        require(sheet is None, "stale worksheet on rejection")
        return None
    require(report.startswith("aac.type-report/1\nTYPE "), "typed report")
    if case.name == "plain":
        require(sheet is None, "worksheet without a template")
        return None
    require(sheet is not None, "missing worksheet")
    head, template, one, two, *calls = sheet.splitlines()
    tag, logical, module, fn, sig, body = template.split()
    require(head == "aac.instance-report/1" and (tag, module, fn) ==
            ("TEMPLATE", "app.main", "choose"), "wrong template")
    keys = {}
    for line in (one, two):
        kind, key, owner, name, params, concrete = line.split()
        require((kind, owner, name, concrete) == ("INSTANCE", logical, fn,
                                                 fn + "_" + params.replace(",", "_")),
                "wrong owner or specialization")
        keys[params] = key
    require(set(keys) == {"Alpha,Beta", "Beta,Alpha"}, "wrong arguments")
    ids = {logical, sig, body, *keys.values()}
    require(len(ids) == 5 and all(re.fullmatch("[0-9a-f]{64}", i) for i in ids), "identity")
    refs = list(re.finditer(rb"choose\([ab], [ab](?:, 0)?\)", case.source.encode()))
    require(len(calls) == len(refs) == 3, "wrong number of call sites")
    for call, site, pair in zip(calls, refs, ("Alpha,Beta", "Beta,Alpha", "Alpha,Beta")):
        require(call == f"CALL {keys[pair]} {module} {site.start()}..{site.end()}",
                "wrong call key or range")
    return dict(logical=logical, sig=sig, body=body, keys=keys, starts=[r.start() for r in refs])


def versions(results):
    base = results["base"]
    require(results["restore"] == base, "restored state")
    require(results["shift"] == dict(base, starts=[i + 1 for i in base["starts"]]),
            "position-only edit changed a version")
    for name, changed in (("body", "body"), ("signature", "sig")):
        row = results[name]
        for part in ("logical", "sig", "body"):
            require((row[part] != base[part]) == (part == changed), "wrong version: " + part)
    require(len({key for name in ("base", "body", "signature")
                 for key in results[name]["keys"].values()}) == 6, "reused old key")


def trace_rows(path):
    return [line.split(" ", 5) for line in path.read_text().splitlines()]


def parameter_uses(rows, source, instance, name, shadow=False):
    # Each traced fixture reads each parameter once. In mixed-shadow the
    # second read of "a" must instead refer to the inner let declaration.
    lo = source.index(instance)
    declarations, reads = [], []
    for row in rows:
        parent, begin, end, _, kind, role = row
        if kind != "ident" or not (lo <= int(begin) < int(end) <= lo + len(instance)):
            continue
        if source[int(begin):int(end)] != name.encode():
            continue
        if role == "name":
            declarations.append(int(parent))
        elif rows[int(parent)][4] in ("atom-expr", "condition-atom"):
            reads.append(row)
    kinds = ["param", "let-stmt"] if shadow else ["param"]
    require([rows[d][4] for d in declarations] == kinds, f"wrong declarations for {name}")
    targets = [int(row[3]) for row in reads]
    require(targets == declarations, f"wrong binding for {name}: {targets} != {declarations}")
    return reads


def trace_modes(case, root):
    # inst_meta gives byte offsets in inst_texts. Inspect the actual reparsed
    # parameter AST under the concrete declaration, never words in a comment.
    texts = (root / "instances").read_bytes()
    spans = [tuple(map(int, s.split())) for s in (root / "index").read_text().splitlines()]
    require(len(spans) == 1 and spans[0] == (0, len(texts)), "wrong instance metadata")
    expanded = (root / "expanded").read_bytes()
    require(expanded.count(texts) == 1, "wrong expanded text")
    lo = expanded.index(texts)
    rows = trace_rows(root / "reparsed")
    params = []
    for i, (_, begin, end, _, kind, _) in enumerate(rows):
        if kind != "param" or not (lo <= int(begin) < int(end) <= lo + len(texts)):
            continue
        children = [r for r in rows if int(r[0]) == i]
        name, = [expanded[int(r[1]):int(r[2])].decode() for r in children if r[5] == "name"]
        modes = [r[4] for r in children if r[5] == "mode"]
        require(modes in ([], ["r-move"]), "unexpected or duplicate parameter mode")
        params.append((name, bool(modes)))
    require(tuple(params) == case.params, f"reparsed modes {params}, source {case.params}")
    src = (root / "bound-source").read_bytes()
    bound = trace_rows(root / "bindings")
    rebound = trace_rows(root / "rebound")
    # The single-round fixtures must reach bind_source with the same bytes
    # and AST. Only the target column comes from the compiler's uses table.
    require((root / "rebound-source").read_bytes() == expanded and len(rows) == len(rebound)
            and all(a[:3] == b[:3] and a[4:] == b[4:] for a, b in zip(rows, rebound)),
            "bound tree differs from reparsed instance")
    for name, _ in case.params:
        ident, = [i for i, r in enumerate(bound) if r[5] == "name" and
                  bound[int(r[0])][4] == "param" and src[int(r[1]):int(r[2])] == name.encode()]
        uses = [r for r in bound if int(r[3]) == ident]
        require(len(uses) == 1, f"wrong binding or shadow captured: {name}")
        parameter_uses(rebound, expanded, texts, name, case.name == "mixed-shadow" and name == "a")
    return params


def argument_modes(case, data):
    functions, types = data["functions"], data["types"]
    entry = functions[data["entry"]]
    calls = [(i, op[2], op[3]) for i, op in enumerate(entry["ops"]) if op[0] == "call"]

    def check_call(call, modes):
        pos, func, args = call
        target = functions[func]
        require(len(args) == len(target["params"]) >= len(modes), "arity")
        for k, mode in enumerate(modes):
            slot = args[k]
            actual = types[entry["slots"][slot]]
            param = target["params"][k]
            require(param == target["slots"][k], "formal slot disagrees with signature")
            require(actual[0] == "record" and types[param] == [mode, *actual[1:]],
                    f"expected {mode} of {actual}, got {types[param]}")
            if mode == "record":
                require(any(op[:2] == ["move", slot] for op in entry["ops"][:pos]),
                        "explicit transfer lost")
        return target

    if "unmarked-" in case.name:
        require(len(calls) == int(case.name[-1]), "missing get call")
        require(len({(f, *args) for _, f, args in calls}) == 1, "changed caller slot")
        for call in calls:
            check_call(call, ["view"])
        if len(calls) == 2:
            first, last = calls
            slot, = first[2]
            between = entry["ops"][first[0] + 1:last[0]]
            require(all(op[0] == "copy" and op[1] != slot for op in between),
                    "caller record reconstructed between get calls")
    elif case.name in ("base", "body", "shift", "signature", "restore"):
        # The signature edit adds a literal 0. Its scalar temporary may be
        # allocated afresh, while the two records must retain their slots.
        arity = 3 if case.name == "signature" else 2
        require(len(calls) == 3 and all(len(c[2]) == arity for c in calls)
                and calls[0][1] == calls[2][1] != calls[1][1]
                and calls[0][2][:2] == calls[2][2][:2] == calls[1][2][1::-1],
                "instance or caller slot reuse")
        for call in calls:
            target = check_call(call, ["view", "view"])
            if arity == 3:
                pad = entry["slots"][call[2][2]]
                require(types[pad] == ["other"] and target["params"][2] == pad,
                        "wrong scalar pad slot")
    elif case.name.startswith("mixed"):
        call, = calls
        check_call(call, ["record" if move else "view" for _, move in case.params])
    elif (case.name.startswith("1346.move-resource-record-ok") or case.name == "move-parameter-local"
          or (case.name.startswith("variant-") and case.name.endswith("-explicit"))):
        call, = calls
        check_call(call, ["record"])
    elif case.name == "nominal-param":
        require(len(calls) == 2 and calls[0][2][0] == calls[1][2][0], "nominal record slot")
        for call in calls:
            check_call(call, ["view"])
    elif case.name.startswith(("retained-", "variant-")):
        call, = calls
        target = check_call(call, ["view"])
        pos, _, (slot,) = call
        require(not any(op[0] == "move" and op[2] == slot for op in entry["ops"]),
                "caller lost its borrowed record")
        require(not any(op[0] != "other" and op[1] == slot for op in entry["ops"][pos:]),
                "caller record overwritten after borrowing")
        require(not any(op[0] in ("copy", "move") and op[2] == 0 and
                        types[target["slots"][op[1]]][0] == "record" for op in target["ops"]),
                "record view transferred directly into an owning slot")
    elif case.name in ("local-generic-alias-explicit", "generic-record-owner"):
        call, = calls
        check_call(call, ["view"])
    elif case.name == "generic-record-nested-from-parameter":
        require(len(calls) == 3, "nested record call chain")
        check_call(calls[1], ["view"])
        check_call(calls[2], ["view"])


def controls(cases, out):
    """Prove mutations of observed results actually fail their assertions."""
    from copy import deepcopy
    import json
    from time import monotonic

    times = {}

    def rejected(name, check):
        start = monotonic()
        try:
            check()
        except AssertionError:
            times[name] = monotonic() - start
            return
        raise AssertionError(f"mutation escaped: {name}")

    base = out / "clean/base/typed"
    report = (base / "report").read_text()
    sheet = (base / "sheet").read_text()
    lines = sheet.splitlines()
    first, middle, last = (line.split()[1] for line in lines[-3:])
    require(first == last != middle, "inapplicable control")
    lines[-1] = lines[-1].replace(last, middle)
    by_name = {c.name: c for c in cases}
    rejected("wrong-final-key", lambda: worksheet(by_name["base"], report, "\n".join(lines)))
    failure = (out / "reopen/missing/typed/report").read_text()
    rejected("stale-after-rejection", lambda: worksheet(by_name["missing"], failure, sheet))
    shadow = out / "boundaries/mixed-shadow/trace"
    rows = trace_rows(shadow / "rebound")
    src = (shadow / "rebound-source").read_bytes()
    instance = (shadow / "instances").read_bytes()
    # Preserve both names and use counts, but exchange the declaration IDs.
    first, last = parameter_uses(rows, src, instance, "a", shadow=True)
    first[3], last[3] = last[3], first[3]
    rejected("swapped-shadow-targets", lambda: parameter_uses(rows, src, instance, "a", shadow=True))
    minimal = by_name["generic-unmarked-2"]
    actual = json.loads((out / "modes" / minimal.name / "wire.out").read_bytes())
    for mutation in ("view-slot-only", "old-owning-signature"):
        wire = deepcopy(actual)
        entry = wire["functions"][wire["entry"]]
        call = next(op for op in entry["ops"] if op[0] == "call")
        callee = wire["functions"][call[2]]
        owner = entry["slots"][call[3][0]]
        callee["slots"][0] = owner
        if mutation == "old-owning-signature":
            callee["params"][0] = owner
        rejected(mutation, lambda: argument_modes(minimal, wire))
    return times


def payload_span(source):
    """Select the exact payload read within its constructor."""
    match, = re.finditer(rb"(?:Some|Box\.Full|Ok|Err)\(\(?(x)(\.a)?(?:\.view)?\)", source)
    # The field read is represented by the postfix step, including the dot.
    start, end = match.span(2 if match[2] else 1)
    return f"{start}..{end}"
