"""PLAN-1520. Summarize complete A/A pairs after validating the trial receipts."""

from statistics import median


def _arm(samples):
    if not isinstance(samples, list) or not samples or any(
            type(x) is not int or x <= 0 for x in samples):
        raise ValueError("expected positive integer samples")
    ordered = sorted(samples)
    n = len(ordered)
    center = median(ordered)
    mad = median(abs(x - center) for x in ordered)
    return dict(n=n, p50=center, p90=ordered[n - n // 10 - 1],
                min=ordered[0], max=ordered[-1], worst_pair=samples.index(ordered[-1]) + 1,
                mad=mad, mad_pct=100 * mad / center)


def summarize(values, unit="ns"):
    """Rows in each arm are in pair order. Keep full precision for the noise floor."""
    if unit not in ("ns", "KiB"):
        raise ValueError("expected ns or KiB")
    if not isinstance(values, dict) or values.keys() != {"A", "B"}:
        raise ValueError("expected exactly arms A and B")
    a, b = _arm(values["A"]), _arm(values["B"])
    if a["n"] != b["n"]:
        raise ValueError("unmatched A/A samples")
    result = dict(unit=unit, A=a, B=b,
                  paired_B_minus_A=[y - x for x, y in zip(values["A"], values["B"], strict=True)])
    # Match the signed B-minus-A convention of PLAN-1481. A/A has no candidate.
    for key in ("p50", "p90"):
        delta = b[key] - a[key]
        pct = 100 * delta / a[key]
        result[f"{key}_delta_{unit}"] = delta
        result[f"{key}_delta_pct"] = pct
        result[f"{key}_floor_pct"] = max(abs(pct), a["mad_pct"], b["mad_pct"])
    return result


def paired(rows, count):
    """Accept exactly the registered count in chronological AB, BA, ... order."""
    if type(count) is not int or count <= 0 or not isinstance(rows, list) or len(rows) != 2 * count:
        raise ValueError("wrong A/A pair count")
    values = {"A": [], "B": []}
    for i, row in enumerate(rows):
        pair = i // 2 + 1
        arm = ("AB" if pair % 2 else "BA")[i % 2]
        if (not isinstance(row, dict) or row.keys() != {"pair", "arm", "ns"}
                or type(row["pair"]) is not int or row["pair"] != pair or row["arm"] != arm):
            raise ValueError(f"expected pair {pair} arm {arm}")
        values[arm].append(row["ns"])
    return summarize(values)
