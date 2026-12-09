//! PLAN-1056 conformance: the Auto support package (exact digests, framed
//! identity, compiler codec) compiled by the Gen0 (Rust-frontend) assembled
//! `packages-aggregates-ct` lane and executed on the AV executor, compared
//! byte-for-byte against independent references:
//!
//!   * SHA-256 — the independent `sha2` crate (FIPS 180-4);
//!   * BLAKE3 — the independent `blake3` crate (unkeyed 32-byte output);
//!   * framed identity — `ace_artifacts::identity::domain_hash`, the exact
//!     Rust reference the artifact layer uses;
//!   * artifact frame — `ace_artifacts::codec::frame_chunk`, the real chunk
//!     wire format consumers read;
//!   * manifest DTO — an independent Rust encoder of the frozen
//!     `aac.manifest/1` layout written from the profile text.
//!
//! No expected value is copied from Auto output.

use ace_aac_support_conformance::{run_program, str_bytes};
use ace_av_core::contract::Value;
use sha2::{Digest, Sha256};

fn sha256_hex_reference(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    format!("{:x}", h.finalize())
}

fn blake3_hex_reference(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}


fn run_hex(tag: &str, src: &str) -> String {
    let v = run_program(tag, src).unwrap_or_else(|e| panic!("{tag}: {e}"));
    String::from_utf8(str_bytes(&v).unwrap_or_else(|e| panic!("{tag}: {e}"))).unwrap()
}

fn hex_of(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}


fn expect_codes(tag: &str, report_hex: &str, want: &[u8]) {
    let got: Vec<u8> = (0..report_hex.len() / 2)
        .map(|i| u8::from_str_radix(&report_hex[2 * i..2 * i + 2], 16).unwrap())
        .collect();
    assert_eq!(got, want, "{tag}");
}

// ---------------------------------------------------------------------------
// V-01: exact digests
// ---------------------------------------------------------------------------

/// SHA-256 (FIPS padding boundaries, embedded NUL, multi-byte UTF-8) and BLAKE3
/// (block boundaries) byte-exactness. ONE driver program computes every digest,
/// so the case costs one Gen0 compile; the test splits the 64-char digests and
/// compares each against the independent reference implementation.
#[test]
fn v01_digest_vectors() {
    let sha_payloads: Vec<Vec<u8>> = vec![
        b"".to_vec(),
        b"abc".to_vec(),
        b"a\0b".to_vec(),
        "A中😀".as_bytes().to_vec(),
        "α".as_bytes().to_vec(),
        "e\u{0301}".as_bytes().to_vec(),
    ];
    let mut sha_cases = sha_payloads;
    for n in [55usize, 56, 63, 64, 65, 119, 120, 127] {
        sha_cases.push(vec![b'a'; n]);
    }
    let mut b3_cases: Vec<Vec<u8>> = vec![
        b"".to_vec(),
        b"abc".to_vec(),
        b"a\0b".to_vec(),
        "A中😀".as_bytes().to_vec(),
    ];
    for n in [1usize, 64, 65, 128] {
        b3_cases.push(vec![b'a'; n]);
    }
    let mut want = String::new();
    for p in &sha_cases {
        want.push_str(&sha256_hex_reference(p));
    }
    for p in &b3_cases {
        want.push_str(&blake3_hex_reference(p));
    }
    let got = run_hex(
        "v01-digests",
        "use app.driver.digest_report\nfn main() Str { return digest_report() }",
    );
    assert_eq!(got.len(), want.len(), "digest report length");
    for (i, chunk) in got.as_bytes().chunks(64).enumerate() {
        let name = if i < sha_cases.len() { "sha256" } else { "blake3" };
        let want_chunk = &want[i * 64..(i + 1) * 64];
        assert_eq!(chunk, want_chunk.as_bytes(), "{name} case {i}");
    }
}

/// The BLAKE3 tree path: a 2049-byte payload is THREE chunks, so the first
/// chunk CV feeds a parent merge (`b3_merge`'s even-total branch really runs)
/// and the partial last chunk must still produce the ROOT output. BLAKE3 in
/// pure Auto costs ~1M AV steps per KiB, so this is its own case to keep every
/// case's wall time bounded.
#[test]
fn v01_blake3_tree_vectors() {
    let payload = vec![b'a'; 2049];
    let got = run_hex(
        "v01-b3-tree",
        "use app.driver.blake3_tree_report\nfn main() Str { return blake3_tree_report() }",
    );
    assert_eq!(got, blake3_hex_reference(&payload));
}

/// The incremental SHA-256 path equals the one-shot path for the same payload
/// at five boundary splits (the boundary is block buffering, never a C cut).
#[test]
fn v01_sha256_part_split_invariance() {
    let payload = "AutoLang AAC support: exact digest / codec 中 😀 a\0b".as_bytes().to_vec();
    let want = sha256_hex_reference(&payload);
    let got = run_hex(
        "v01-split",
        "use app.driver.split_report\nfn main() Str { return split_report() }",
    );
    assert_eq!(got.len(), 6 * 64, "one-shot plus five splits");
    for (i, chunk) in got.as_bytes().chunks(64).enumerate() {
        assert_eq!(std::str::from_utf8(chunk).unwrap(), want, "split {i}");
    }
}
// ---------------------------------------------------------------------------
/// The framed-identity family: `domain_hash` agreement for four payloads,
/// `[ab,c]` vs `[a,bc]` separation, cross-family separation, and the exact
/// preimage bytes. ONE program computes the whole family (one Gen0 compile).
#[test]
fn v02_identity_report() {
    let mut want = String::new();
    let payloads: [&[u8]; 4] = [
        b"",
        b"a\0b",
        "A中😀".as_bytes(),
        b"fn main() int { return 0 }",
    ];
    for p in payloads {
        want.push_str(&ace_artifacts::identity::domain_hash("snap/v1", &[p, b"app"]));
    }
    want.push_str(&ace_artifacts::identity::domain_hash("f", &[b"ab", b"c"]));
    want.push_str(&ace_artifacts::identity::domain_hash("f", &[b"a", b"bc"]));
    assert_ne!(
        ace_artifacts::identity::domain_hash("f", &[b"ab", b"c"]),
        ace_artifacts::identity::domain_hash("f", &[b"a", b"bc"]),
        "length framing must separate the concatenations"
    );
    want.push_str(&ace_artifacts::identity::domain_hash("snap/v1", &[b"same"]));
    want.push_str(&ace_artifacts::identity::domain_hash("art/v1", &[b"same"]));
    assert_ne!(
        ace_artifacts::identity::domain_hash("snap/v1", &[b"same"]),
        ace_artifacts::identity::domain_hash("art/v1", &[b"same"]),
        "same payload under different families must not reuse a key"
    );
    let mut frame = Vec::new();
    frame.extend_from_slice(b"blake3-1.5");
    frame.push(0);
    frame.extend_from_slice(b"snap/v1");
    frame.push(0);
    frame.extend_from_slice(&2u64.to_le_bytes());
    frame.extend_from_slice(b"ab");
    frame.extend_from_slice(&1u64.to_le_bytes());
    frame.extend_from_slice(b"c");
    want.push_str(&hex_of(&frame));
    let got = run_hex(
        "v02-identity",
        "use app.driver.identity_report\nfn main() Str { return identity_report() }",
    );
    assert_eq!(got, want, "identity family report");
}
// V-03: artifact frame + manifest DTO
// ---------------------------------------------------------------------------

/// Framed bytes are identical to `ace_artifacts::codec::frame_chunk` for every
/// registered chunk kind over a payload family that includes the empty
/// payload, an embedded NUL and multi-byte UTF-8. One driver program frames
/// all (payload, kind) pairs and returns one concatenated report; the test
/// splits it by the reference frame lengths, so a single compile exercises
/// every vector.
#[test]
fn v03_frame_bytes_match_reference() {
    use ace_artifacts::codec::ChunkKind;
    let payloads: Vec<Vec<u8>> = vec![
        b"".to_vec(),
        b"a\0b".to_vec(),
        "A中😀".as_bytes().to_vec(),
        b"fn main() int { return 0 }".to_vec(),
        vec![b'a'; 100],
    ];
    let kinds = [
        ChunkKind::Hir,
        ChunkKind::DeclSummary,
        ChunkKind::Object,
        ChunkKind::SnapshotRecord,
        ChunkKind::ObjectManifest,
        ChunkKind::LayoutData,
        ChunkKind::SyntaxGrammar,
        ChunkKind::TokenStream,
        ChunkKind::CstPage,
        ChunkKind::CstManifest,
        ChunkKind::SourcePage,
    ];
    let mut want = Vec::new();
    for payload in &payloads {
        for kind in &kinds {
            want.extend_from_slice(&ace_artifacts::codec::frame_chunk(*kind, payload));
        }
    }
    let got = run_hex(
        "v03-frame-report",
        "use app.driver.frame_report\nfn main() Str { return frame_report() }",
    );
    assert_eq!(got, hex_of(&want), "framed wire bytes vs reference");
}
/// The decoder taxonomy: acceptance plus every named rejection class.
#[test]
fn v03_frame_decode_taxonomy() {
    let got = run_hex(
        "v03-frame-codes",
        "use app.driver.frame_case_codes\nfn main() Str { return frame_case_codes() }",
    );
    let want: &[u8] = &[0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
    expect_codes("frame taxonomy", &got, want);
}

/// An independent Rust encoder of the frozen `aac.manifest/1` layout — the
/// oracle for the Auto encoder/decoder (it is written from the profile text,
/// not from the Auto output).
fn manifest_oracle(
    layer: &str,
    anchor: i64,
    pairs: &[(&str, &str)],
    edges: &[(&str, &str)],
) -> Vec<u8> {
    let mut out = vec![1u8, 0, 1, 0];
    out.extend_from_slice(&(layer.len() as u32).to_le_bytes());
    out.extend_from_slice(layer.as_bytes());
    out.extend_from_slice(&anchor.to_le_bytes());
    let mut ps = pairs.to_vec();
    ps.sort();
    out.extend_from_slice(&(ps.len() as u32).to_le_bytes());
    for (k, v) in &ps {
        out.extend_from_slice(&(k.len() as u32).to_le_bytes());
        out.extend_from_slice(k.as_bytes());
        out.extend_from_slice(&(v.len() as u32).to_le_bytes());
        out.extend_from_slice(v.as_bytes());
    }
    let mut es = edges.to_vec();
    es.sort();
    out.extend_from_slice(&(es.len() as u32).to_le_bytes());
    for (i, k) in &es {
        out.extend_from_slice(&(i.len() as u32).to_le_bytes());
        out.extend_from_slice(i.as_bytes());
        out.extend_from_slice(&(k.len() as u32).to_le_bytes());
        out.extend_from_slice(k.as_bytes());
    }
    out
}

/// The manifest family in ONE program: caller-order independence, canonical
/// re-encode after decode, and the i64 anchor boundaries. The oracle is an
/// independent Rust encoder written from the profile text (it sorts pairs and
/// edges itself), never a copy of the Auto output.
#[test]
fn v03_manifest_report() {
    let pairs = [
        ("profile", "core-i32-draft"),
        ("capabilities", "io.read"),
        ("snapshot", "snap0000"),
    ];
    let edges = [("art0002", "provenance"), ("art0001", "required")];
    let a07 = manifest_oracle("A07", 0, &pairs, &edges);
    let amin = manifest_oracle("A00", i64::MIN, &pairs, &edges);
    let amax = manifest_oracle("A00", i64::MAX, &pairs, &edges);
    let mut want = String::new();
    want.push_str(&hex_of(&a07)); // encode-unsorted
    want.push_str(&hex_of(&a07)); // encode-sorted
    want.push_str(&hex_of(&a07)); // reencode-decoded
    want.push_str(&hex_of(&amin)); // anchor-min
    want.push_str(&hex_of(&amax)); // anchor-max
    want.push_str(&hex_of(&amin)); // anchor-min-roundtrip
    let got = run_hex(
        "v03-manifest",
        "use app.driver.manifest_report\nfn main() Str { return manifest_report() }",
    );
    assert_eq!(got, want, "manifest family report");
}
#[test]
fn v03_manifest_taxonomy() {
    let got = run_hex(
        "v03-manifest-codes",
        "use app.driver.manifest_codes\nfn main() Str { return manifest_codes() }",
    );
    // duplicate-key 12 | non-canonical-order 13 | trailing 7 |
    // unsupported-version 10 | unknown-schema 11 | non-ascii 14 | empty 15 |
    // F5b: encoder refuses an IDENTICAL pair with the decoder's own 12, and the
    // same-key/different-value pair (a,1),(a,2) encodes (0) AND decodes (0) --
    // the encoder can no longer emit bytes its own decoder rejects.
    let want: &[u8] = &[12, 13, 7, 10, 11, 14, 15, 12, 0, 0];
    expect_codes("manifest taxonomy", &got, want);
}

// ---------------------------------------------------------------------------
// V-04: resource admission before allocation
// ---------------------------------------------------------------------------

#[test]
fn v04_admission_before_allocation() {
    let got = run_hex(
        "v04-admission",
        "use app.driver.admission_case_codes\nfn main() Str { return admission_case_codes() }",
    );
    let want: &[u8] = &[5, 6, 0, 5, 9, 0];
    expect_codes("admission", &got, want);
}

// ---------------------------------------------------------------------------
// PLAN-1143 T-02A: paged_set on a mid-directory chunk
// ---------------------------------------------------------------------------

/// A set away from the tail chunk brings the target to the tail of the
/// directory, changes it in place, and puts the chunks above it back in
/// order. The case drives `paged_set` on nine-chunk directories of two
/// elements: the tail, the chunk just below it, three below it, the exact
/// middle, the chunk just above the front, the front, rewrites through
/// different depths, and every untouched cell. ONE program builds a
/// directory per row and returns all the cells in one list, compared
/// against a model computed here (a support-package compile is the cost of
/// a case).
#[test]
fn v05_paged_set_mid_directory() {
    let program_head = "use app.paged.paged_new
use app.paged.paged_push
use app.paged.paged_set
fn dir() List<List<int>> {
    var p = paged_new()
    var i = 0
    for (i < 18) {
        paged_push(p, 10 + i)
        i = i + 1
    }
    return p.move
}
fn main() List<int> {
    var cells = List<int>.new()
    var sum = 0
    var k = 1
";
    // cells: index, weight; the read packs value * weight into one sum per
    // directory (a list cannot hold both the cells and their row).
    let drain = "    sum = 0
    k = 1
    for ({p}.len() > 0) {
        var chunk = {p}.remove(0)
        for (chunk.len() > 0) {
            sum = sum + chunk.remove(0) * k
            k = k + 1
        }
    }
    cells.push(sum)
";
    // Built 10..27; a write lands in its own cell and every other cell is
    // untouched. Each row: writes as (cell, value).
    let built: Vec<i32> = (0..18).map(|i| 10 + i).collect();
    let mut program = String::from(program_head);
    let mut want: Vec<i32> = Vec::new();
    for (row_id, writes) in [
        vec![],
        vec![(17, 7)],
        vec![(16, 7)],
        vec![(15, 7)],
        vec![(9, 7)],
        vec![(1, 7)],
        vec![(0, 7)],
        vec![(17, 7), (16, 8), (15, 9), (9, 5), (1, 4), (0, 3)],
        vec![(0, 3), (9, 5), (16, 8), (16, 9), (17, 7), (0, 6)],
        vec![(8, 1), (12, 2), (12, 3), (13, 4), (4, 5), (4, 6), (7, 7)],
    ]
    .into_iter()
    .enumerate()
    {
        let p = format!("p{row_id}");
        program.push_str(&format!("    var {p} = dir()\n"));
        let mut row = built.clone();
        for &(cell, value) in &writes {
            program.push_str(&format!("    paged_set({p}, {cell}, {value})\n"));
            row[cell as usize] = value;
        }
        program.push_str(&drain.replace("{p}", &p));
        want.push(row.iter().enumerate().map(|(k, v)| v * (k as i32 + 1)).sum());
    }
    program.push_str("    return cells.move\n}\n");
    let got = run_program("v05-paged-set", &program).unwrap_or_else(|e| panic!("paged_set: {e}"));
    let Value::List(cells) = got else {
        panic!("expected the directory sums, got {got:?}")
    };
    let cells: Vec<i32> = cells
        .rc
        .borrow()
        .elems
        .iter()
        .map(|e| match e {
            Value::I32(n) => *n,
            other => panic!("non-i32 cell {other:?}"),
        })
        .collect();
    assert_eq!(
        cells, want,
        "a mid-directory set must write its own cell and keep the directory order"
    );
}

#[test]
fn v06_paged_map_sparse_and_grow() {
    let program = "use app.paged.paged_new
use app.paged.paged_map_get
use app.paged.paged_map_set
use app.paged.paged_map_max_key
fn main() List<int> {
    var out = List<int>.new()
    var m = paged_new()
    out.push(paged_map_get(m, 0))
    out.push(paged_map_get(m, -5))
    out.push(paged_map_max_key(m))
    var i = 0
    for (i < 160) {
        paged_map_set(m, i * 17 + 3, i * 100 + 7)
        i = i + 1
    }
    paged_map_set(m, 100000000, 111)
    paged_map_set(m, 1500000000, 222)
    paged_map_set(m, 2000000000, 333)
    paged_map_set(m, 3, 9999)
    paged_map_set(m, 1500000000, 444)
    out.push(paged_map_get(m, 3))
    out.push(paged_map_get(m, 159 * 17 + 3))
    out.push(paged_map_get(m, 100000000))
    out.push(paged_map_get(m, 1500000000))
    out.push(paged_map_get(m, 2000000000))
    out.push(paged_map_get(m, 999999))
    out.push(paged_map_max_key(m))
    return out.move
}
";
    let got = run_program("v06-paged-map", program).unwrap_or_else(|e| panic!("paged_map: {e}"));
    let Value::List(cells) = got else {
        panic!("expected list, got {got:?}")
    };
    let cells: Vec<i32> = cells
        .rc
        .borrow()
        .elems
        .iter()
        .map(|e| match e {
            Value::I32(n) => *n,
            other => panic!("non-i32 cell {other:?}"),
        })
        .collect();
    assert_eq!(
        cells,
        vec![-1, -1, -1, 9999, 15907, 111, 444, 333, -1, 2000000000],
        "paged_map must handle misses, grow past 256, overwrite, and large sparse keys"
    );
}
