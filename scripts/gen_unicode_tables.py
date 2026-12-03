#!/usr/bin/env python3
"""Offline generator for stdlib/ace/asm/unicode.at (PLAN-1203).

Pins Unicode version from Python's `unicodedata` (16.0.0) and emits compact,
pure-i32 Auto functions for scalar/UTF-8 boundaries, classification,
case mapping/folding, and UAX #15 NFD/NFC normalization.
"""

from pathlib import Path
import unicodedata as ud


PINNED_VERSION = "16.0.0"


def to_ranges(cps: list[int]) -> list[tuple[int, int]]:
    ranges: list[tuple[int, int]] = []
    for cp in sorted(cps):
        if ranges and ranges[-1][1] + 1 == cp:
            ranges[-1] = (ranges[-1][0], cp)
        else:
            ranges.append((cp, cp))
    return ranges


def emit_range_pred(name: str, ranges: list[tuple[int, int]]) -> list[str]:
    lines = [f"pub fn {name}(cp int) bool {{"]
    for lo, hi in ranges:
        if lo == hi:
            lines.append(f"    if (cp == {lo}) {{ return true }}")
        else:
            lines.append(f"    if (cp >= {lo} && cp <= {hi}) {{ return true }}")
    lines.append("    return false")
    lines.append("}")
    return lines


def emit_case_map(name: str, mapping: dict[int, int]) -> list[str]:
    # Group contiguous codepoints with identical delta
    items = sorted(mapping.items())
    runs: list[tuple[int, int, int]] = []
    for cp, dst in items:
        delta = dst - cp
        if runs and runs[-1][1] + 1 == cp and runs[-1][2] == delta:
            runs[-1] = (runs[-1][0], cp, delta)
        else:
            runs.append((cp, cp, delta))

    lines = [f"pub fn {name}(cp int) int {{"]
    for lo, hi, delta in runs:
        sign = "+" if delta >= 0 else "-"
        abs_d = abs(delta)
        if lo == hi:
            lines.append(f"    if (cp == {lo}) {{ return cp {sign} {abs_d} }}")
        else:
            lines.append(f"    if (cp >= {lo} && cp <= {hi}) {{ return cp {sign} {abs_d} }}")
    lines.append("    return cp")
    lines.append("}")
    return lines


def main() -> None:
    if ud.unidata_version != PINNED_VERSION:
        raise RuntimeError(
            f"Expected Unicode {PINNED_VERSION}, got {ud.unidata_version}"
        )

    ws_ranges = to_ranges([cp for cp in range(0x110000) if chr(cp).isspace()])
    nd_ranges = to_ranges(
        [cp for cp in range(0x110000) if ud.category(chr(cp)) == "Nd"]
    )
    mn_ranges = to_ranges(
        [
            cp
            for cp in range(0x0300, 0x0370)
            if ud.category(chr(cp)) == "Mn"
        ]
        + [
            cp
            for cp in range(0x1AB0, 0x1B00)
            if ud.category(chr(cp)) == "Mn"
        ]
        + [
            cp
            for cp in range(0x1DC0, 0x1E00)
            if ud.category(chr(cp)) == "Mn"
        ]
        + [
            cp
            for cp in range(0x20D0, 0x2100)
            if ud.category(chr(cp)) == "Mn"
        ]
        + [
            cp
            for cp in range(0xFE20, 0xFE30)
            if ud.category(chr(cp)) == "Mn"
        ]
    )

    # Letter ranges across ASCII + Latin + Greek + Cyrillic + Hebrew + Arabic
    # + Devanagari + Hiragana/Katakana + Hangul + CJK Unified Ideographs
    letter_cps = [
        cp
        for cp in (
            list(range(0x0041, 0x0250))
            + list(range(0x0370, 0x0530))
            + list(range(0x0590, 0x06FF))
            + list(range(0x0900, 0x0980))
            + list(range(0x1E00, 0x1F00))
            + list(range(0x3040, 0x3100))
        )
        if ud.category(chr(cp)).startswith("L")
    ]
    letter_ranges = to_ranges(letter_cps) + [
        (0x3400, 0x4DBF),
        (0x4E00, 0x9FFF),
        (0xAC00, 0xD7A3),
        (0x20000, 0x2A6DF),
    ]

    # Canonical combining class for 0300..036F + 1AB0..1AFF + 1DC0..1DFF + 20D0..20FF
    ccc_runs: list[tuple[int, int, int]] = []
    for cp in (
        list(range(0x0300, 0x0370))
        + list(range(0x1AB0, 0x1B00))
        + list(range(0x1DC0, 0x1E00))
        + list(range(0x20D0, 0x2100))
    ):
        ccc = ud.combining(chr(cp))
        if ccc > 0:
            if ccc_runs and ccc_runs[-1][1] + 1 == cp and ccc_runs[-1][2] == ccc:
                ccc_runs[-1] = (ccc_runs[-1][0], cp, ccc)
            else:
                ccc_runs.append((cp, cp, ccc))

    # 1:1 simple lowercase / uppercase for ASCII + Latin-1 + Latin Ext-A + Greek + Cyrillic + Latin Ext Additional
    lower_map: dict[int, int] = {}
    upper_map: dict[int, int] = {}
    for cp in list(range(0x0041, 0x0180)) + list(range(0x0370, 0x0530)) + list(range(0x1E00, 0x1F00)):
        ch = chr(cp)
        lo = ch.lower()
        up = ch.upper()
        if len(lo) == 1 and ord(lo) != cp:
            lower_map[cp] = ord(lo)
        if len(up) == 1 and ord(up) != cp:
            upper_map[cp] = ord(up)

    # Canonical decompositions (non-compat) for 00C0..024F + 1E00..1EFF
    decomps: list[tuple[int, int, int]] = []
    comp_pairs: list[tuple[int, int, int]] = []
    for cp in list(range(0x00C0, 0x0250)) + list(range(0x1E00, 0x1F00)):
        dec = ud.decomposition(chr(cp))
        if dec and not dec.startswith("<"):
            parts = [int(x, 16) for x in dec.split()]
            if len(parts) == 2:
                a, b = parts
                decomps.append((cp, a, b))
                # Only include in composition table if NFC(a + b) == chr(cp)
                if ud.normalize("NFC", chr(a) + chr(b)) == chr(cp):
                    comp_pairs.append((a, b, cp))

    out: list[str] = []
    out.append(f"// GENERATED by scripts/gen_unicode_tables.py — DO NOT HAND-EDIT.")
    out.append(f"// Pinned Unicode Standard version: {PINNED_VERSION} (PLAN-1203).")
    out.append("")
    out.append("use std.bytes.byte_of")
    out.append("use std.bytes.utf8_len")
    out.append("use std.bytes.decode_utf8")
    out.append("")
    out.append("pub fn unicode_version() Str {")
    out.append(f'    return "{PINNED_VERSION}"')
    out.append("}")
    out.append("")
    out.append("pub fn is_valid_scalar(cp int) bool {")
    out.append("    if (cp < 0 || cp > 1114111) { return false }")
    out.append("    if (cp >= 55296 && cp <= 57343) { return false }")
    out.append("    return true")
    out.append("}")
    out.append("")
    out.append("pub fn scalar_count(s Str) int {")
    out.append("    return s.len()")
    out.append("}")
    out.append("")
    out.append("pub fn utf8_byte_len(s Str) int {")
    out.append("    let n = s.len()")
    out.append("    var total = 0")
    out.append("    var i = 0")
    out.append("    for (i < n) {")
    out.append("        let cp = s.char_at(i).to_codepoint()")
    out.append("        total = total + utf8_len(cp)")
    out.append("        i = i + 1")
    out.append("    }")
    out.append("    return total")
    out.append("}")
    out.append("")
    out.append("pub fn str_to_codepoints(s Str, out List<int>) int {")
    out.append("    out.clear()")
    out.append("    let n = s.len()")
    out.append("    var i = 0")
    out.append("    for (i < n) {")
    out.append("        out.push(s.char_at(i).to_codepoint())")
    out.append("        i = i + 1")
    out.append("    }")
    out.append("    return 0")
    out.append("}")
    out.append("")
    out.append("pub fn codepoints_to_utf8_bytes(cps List<int>, out List<int>) int {")
    out.append("    out.clear()")
    out.append("    let n = cps.len()")
    out.append("    var i = 0")
    out.append("    for (i < n) {")
    out.append("        let cp = cps.get(i)")
    out.append("        if (!is_valid_scalar(cp)) {")
    out.append("            out.clear()")
    out.append("            return -1")
    out.append("        }")
    out.append("        let bl = utf8_len(cp)")
    out.append("        var k = 0")
    out.append("        for (k < bl) {")
    out.append("            out.push(byte_of(cp, k))")
    out.append("            k = k + 1")
    out.append("        }")
    out.append("        i = i + 1")
    out.append("    }")
    out.append("    return 0")
    out.append("}")
    out.append("")
    out.append("pub fn codepoints_to_str(cps List<int>) Str {")
    out.append("    var bs = List<int>.new()")
    out.append("    if (codepoints_to_utf8_bytes(cps, bs) != 0) {")
    out.append('        return ""')
    out.append("    }")
    out.append("    let dec = decode_utf8(bs.move)")
    out.append("    is dec {")
    out.append("        Some(s) -> { return s.move }")
    out.append("        None -> {}")
    out.append("    }")
    out.append('    return ""')
    out.append("}")
    out.append("")

    # Classification
    out.extend(emit_range_pred("is_unicode_whitespace", ws_ranges))
    out.append("")
    out.extend(emit_range_pred("is_unicode_digit", nd_ranges))
    out.append("")
    out.extend(emit_range_pred("is_unicode_letter", letter_ranges))
    out.append("")
    out.append("pub fn is_unicode_alnum(cp int) bool {")
    out.append("    if (is_unicode_digit(cp)) { return true }")
    out.append("    return is_unicode_letter(cp)")
    out.append("}")
    out.append("")
    out.extend(emit_range_pred("is_unicode_mark", mn_ranges))
    out.append("")
    out.append("pub fn combining_class(cp int) int {")
    out.append("    if (cp < 768) { return 0 }")
    for lo, hi, ccc in ccc_runs:
        if lo == hi:
            out.append(f"    if (cp == {lo}) {{ return {ccc} }}")
        else:
            out.append(f"    if (cp >= {lo} && cp <= {hi}) {{ return {ccc} }}")
    out.append("    return 0")
    out.append("}")
    out.append("")

    # Case mapping & folding
    out.extend(emit_case_map("to_lower_cp", lower_map))
    out.append("")
    out.extend(emit_case_map("to_upper_cp", upper_map))
    out.append("")
    out.append("pub fn case_fold_cp(cp int, out List<int>) int {")
    # Multi-scalar & special case folds
    out.append("    if (cp == 223 || cp == 7838) { out.push(115); out.push(115); return 0 }")  # ß / ẞ -> ss
    out.append("    if (cp == 64256) { out.push(102); out.push(102); return 0 }")  # ﬀ -> ff
    out.append("    if (cp == 64257) { out.push(102); out.push(105); return 0 }")  # ﬁ -> fi
    out.append("    if (cp == 64258) { out.push(102); out.push(108); return 0 }")  # ﬂ -> fl
    out.append("    if (cp == 64259) { out.push(102); out.push(102); out.push(105); return 0 }")  # ﬃ -> ffi
    out.append("    if (cp == 64260) { out.push(102); out.push(102); out.push(108); return 0 }")  # ﬄ -> ffl
    out.append("    if (cp == 304) { out.push(105); out.push(775); return 0 }")  # İ -> i + U+0307
    out.append("    if (cp == 962) { out.push(963); return 0 }")  # ς -> σ
    out.append("    if (cp == 181) { out.push(956); return 0 }")  # µ -> μ
    out.append("    out.push(to_lower_cp(cp))")
    out.append("    return 0")
    out.append("}")
    out.append("")
    out.append("pub fn case_fold_str(s Str) Str {")
    out.append("    let n = s.len()")
    out.append("    var out = List<int>.new()")
    out.append("    var i = 0")
    out.append("    for (i < n) {")
    out.append("        let d = case_fold_cp(s.char_at(i).to_codepoint(), out)")
    out.append("        i = i + 1")
    out.append("    }")
    out.append("    return codepoints_to_str(out)")
    out.append("}")
    out.append("")
    out.append("pub fn case_eq_unicode(a Str, b Str) bool {")
    out.append("    return case_fold_str(a) == case_fold_str(b)")
    out.append("}")
    out.append("")

    # Canonical decomposition & composition (UAX #15), chunked (<= 64 branches per fn)
    # so MIR ownership analysis stays well under the 16 MiB VerifyMemory budget.
    CHUNK = 64
    d_chunks = [decomps[i : i + CHUNK] for i in range(0, len(decomps), CHUNK)]
    for ci, ch in enumerate(d_chunks):
        out.append(f"fn decomp_pair_{ci}(cp int, pair List<int>) bool {{")
        for cp, a, b in ch:
            out.append(f"    if (cp == {cp}) {{ pair.push({a}); pair.push({b}); return true }}")
        out.append("    return false")
        out.append("}")
        out.append("")
    out.append("fn decomp_pair(cp int, pair List<int>) bool {")
    out.append("    pair.clear()")
    for ci, ch in enumerate(d_chunks):
        lo = ch[0][0]
        hi = ch[-1][0]
        out.append(f"    if (cp >= {lo} && cp <= {hi}) {{ return decomp_pair_{ci}(cp, pair) }}")
    out.append("    return false")
    out.append("}")
    out.append("")

    # Group comp_pairs by first codepoint `a` sorted, then chunk <= 64
    comp_pairs_sorted = sorted(comp_pairs)
    c_chunks = [comp_pairs_sorted[i : i + CHUNK] for i in range(0, len(comp_pairs_sorted), CHUNK)]
    for ci, ch in enumerate(c_chunks):
        out.append(f"fn compose_pair_{ci}(a int, b int) int {{")
        for a, b, cp in ch:
            out.append(f"    if (a == {a} && b == {b}) {{ return {cp} }}")
        out.append("    return -1")
        out.append("}")
        out.append("")
    out.append("fn compose_pair(a int, b int) int {")
    for ci, ch in enumerate(c_chunks):
        lo = ch[0][0]
        hi = ch[-1][0]
        out.append(f"    if (a >= {lo} && a <= {hi}) {{")
        out.append(f"        let r_{ci} = compose_pair_{ci}(a, b)")
        out.append(f"        if (r_{ci} >= 0) {{ return r_{ci} }}")
        out.append("    }")
    out.append("    return -1")
    out.append("}")
    out.append("")
    out.append("fn decomp_recursive(cp int, out List<int>) int {")
    out.append("    // Hangul syllables U+AC00..=U+D7A3 (44032..=55203)")
    out.append("    if (cp >= 44032 && cp <= 55203) {")
    out.append("        let s_idx = cp - 44032")
    out.append("        let l = 4352 + s_idx / 588")
    out.append("        let v = 4449 + (s_idx % 588) / 28")
    out.append("        let t_off = s_idx % 28")
    out.append("        out.push(l)")
    out.append("        out.push(v)")
    out.append("        if (t_off > 0) {")
    out.append("            out.push(4519 + t_off)")
    out.append("        }")
    out.append("        return 0")
    out.append("    }")
    out.append("    var pair = List<int>.new()")
    out.append("    if (decomp_pair(cp, pair)) {")
    out.append("        let d1 = decomp_recursive(pair.get(0), out)")
    out.append("        return decomp_recursive(pair.get(1), out)")
    out.append("    }")
    out.append("    out.push(cp)")
    out.append("    return 0")
    out.append("}")
    out.append("")
    out.append("fn canonical_reorder(buf List<int>) int {")
    out.append("    let n = buf.len()")
    out.append("    var i = 1")
    out.append("    for (i < n) {")
    out.append("        let c_cur = combining_class(buf.get(i))")
    out.append("        if (c_cur > 0) {")
    out.append("            var j = i")
    out.append("            var cont = true")
    out.append("            for (j > 0 && cont) {")
    out.append("                let c_prev = combining_class(buf.get(j - 1))")
    out.append("                if (c_prev > c_cur) {")
    out.append("                    let tmp = buf.get(j)")
    out.append("                    buf.set(j, buf.get(j - 1))")
    out.append("                    buf.set(j - 1, tmp)")
    out.append("                    j = j - 1")
    out.append("                } else {")
    out.append("                    cont = false")
    out.append("                }")
    out.append("            }")
    out.append("        }")
    out.append("        i = i + 1")
    out.append("    }")
    out.append("    return 0")
    out.append("}")
    out.append("")
    out.append("pub fn normalize_nfd_cps(cps List<int>, out List<int>) int {")
    out.append("    out.clear()")
    out.append("    let n = cps.len()")
    out.append("    var i = 0")
    out.append("    for (i < n) {")
    out.append("        let cp = cps.get(i)")
    out.append("        if (!is_valid_scalar(cp)) {")
    out.append("            out.clear()")
    out.append("            return -1")
    out.append("        }")
    out.append("        let d = decomp_recursive(cp, out)")
    out.append("        i = i + 1")
    out.append("    }")
    out.append("    return canonical_reorder(out)")
    out.append("}")
    out.append("")
    out.append("pub fn normalize_nfc_cps(cps List<int>, out List<int>) int {")
    out.append("    out.clear()")
    out.append("    var nfd = List<int>.new()")
    out.append("    if (normalize_nfd_cps(cps, nfd) != 0) {")
    out.append("        return -1")
    out.append("    }")
    out.append("    let n = nfd.len()")
    out.append("    if (n == 0) {")
    out.append("        return 0")
    out.append("    }")
    out.append("    var starter_idx = -1")
    out.append("    var last_ccc = 0")
    out.append("    var i = 0")
    out.append("    for (i < n) {")
    out.append("        let ch = nfd.get(i)")
    out.append("        let ccc = combining_class(ch)")
    out.append("        var composed = false")
    out.append("        if (starter_idx >= 0 && (last_ccc < ccc || last_ccc == 0)) {")
    out.append("            let st = out.get(starter_idx)")
    out.append("            // Hangul L + V")
    out.append("            if (st >= 4352 && st <= 4370 && ch >= 4449 && ch <= 4469) {")
    out.append("                let syl = 44032 + ((st - 4352) * 21 + (ch - 4449)) * 28")
    out.append("                out.set(starter_idx, syl)")
    out.append("                composed = true")
    out.append("            } else {")
    out.append("                // Hangul LV + T")
    out.append("                if (st >= 44032 && st <= 55203 && ((st - 44032) % 28 == 0) && ch >= 4520 && ch <= 4546) {")
    out.append("                    out.set(starter_idx, st + (ch - 4519))")
    out.append("                    composed = true")
    out.append("                } else {")
    out.append("                    let comp = compose_pair(st, ch)")
    out.append("                    if (comp >= 0) {")
    out.append("                        out.set(starter_idx, comp)")
    out.append("                        composed = true")
    out.append("                    }")
    out.append("                }")
    out.append("            }")
    out.append("        }")
    out.append("        if (!composed) {")
    out.append("            out.push(ch)")
    out.append("            if (ccc == 0) {")
    out.append("                starter_idx = out.len() - 1")
    out.append("                last_ccc = 0")
    out.append("            } else {")
    out.append("                last_ccc = ccc")
    out.append("            }")
    out.append("        }")
    out.append("        i = i + 1")
    out.append("    }")
    out.append("    return 0")
    out.append("}")
    out.append("")
    out.append("pub fn normalize_nfd(s Str) Str {")
    out.append("    var cps = List<int>.new()")
    out.append("    let d1 = str_to_codepoints(s, cps)")
    out.append("    var out = List<int>.new()")
    out.append("    if (normalize_nfd_cps(cps, out) != 0) { return \"\" }")
    out.append("    return codepoints_to_str(out)")
    out.append("}")
    out.append("")
    out.append("pub fn normalize_nfc(s Str) Str {")
    out.append("    var cps = List<int>.new()")
    out.append("    let d1 = str_to_codepoints(s, cps)")
    out.append("    var out = List<int>.new()")
    out.append("    if (normalize_nfc_cps(cps, out) != 0) { return \"\" }")
    out.append("    return codepoints_to_str(out)")
    out.append("}")
    out.append("")
    out.append("pub fn is_nfd(s Str) bool {")
    out.append("    return normalize_nfd(s.clone()) == s")
    out.append("}")
    out.append("")
    out.append("pub fn is_nfc(s Str) bool {")
    out.append("    return normalize_nfc(s.clone()) == s")
    out.append("}")

    target = Path(__file__).resolve().parent.parent / "stdlib" / "ace" / "asm" / "unicode.at"
    target.write_text("\n".join(out) + "\n", encoding="utf-8")
    print(f"Generated {target} ({len(out)} lines)")


if __name__ == "__main__":
    main()
