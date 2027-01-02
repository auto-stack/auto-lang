//! PLAN-1052 T-03 store/restore conformance (V-02 identity binding & the
//! admission taxonomy): the Auto `store` module's six-axis BUILD identity
//! keys, page keys, refs and the controlled restore-admission codes are
//! compared byte-exact against independent Rust references written from the
//! contract text — never copies of the Auto output.

use ace_aac_incremental_conformance as lane;

fn obs(func: &str, call: &str) -> String {
    lane::run_str("store", "store", func, call).expect("Auto store run")
}

fn codes_bytes(report: &str) -> Vec<u8> {
    (0..report.len() / 2)
        .map(|i| u8::from_str_radix(&report[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

/// V-02 identity binding: same inputs re-derive the SAME six-axis key;
/// stdlib/grammar axis moves change it; the page key separates
/// body-only edits (signature readers keep the page); refs separate
/// domains. One Auto report, split by the independent reference.
#[test]
fn v02_identity_binding() {
    let got = obs("identity_report", "identity_report()");
    let base = lane::six_axis_key(
        "aac-build/1",
        "mn-windows-x64/1",
        "stdlib-a/1",
        "grammar-v2/1",
        "pass-lower/1",
        "bridge-ac/1",
    );
    let same = lane::six_axis_key(
        "aac-build/1",
        "mn-windows-x64/1",
        "stdlib-a/1",
        "grammar-v2/1",
        "pass-lower/1",
        "bridge-ac/1",
    );
    let stdlib_b = lane::six_axis_key(
        "aac-build/1",
        "mn-windows-x64/1",
        "stdlib-b/1",
        "grammar-v2/1",
        "pass-lower/1",
        "bridge-ac/1",
    );
    let gram_v3 = lane::six_axis_key(
        "aac-build/1",
        "mn-windows-x64/1",
        "stdlib-a/1",
        "grammar-v3/1",
        "pass-lower/1",
        "bridge-ac/1",
    );
    let p1 = lane::page_key("logical-A", "sig-v5", "body-v7", "caps1");
    let p2 = lane::page_key("logical-A", "sig-v5", "body-v8", "caps1");
    let r1 = lane::ref_key("ac1052/ref/required/v1", &p1, "art0001");
    let r2 = lane::ref_key("ac1052/ref/provenance/v1", &p1, "art0001");
    let want = format!("{base},{same},{stdlib_b},{gram_v3}|{p1},{p2}|{r1},{r2}");
    assert_eq!(got, want, "identity family report");
    assert_ne!(base, stdlib_b, "stdlib axis must change the key");
    assert_ne!(base, gram_v3, "grammar axis must change the key");
    assert_ne!(p1, p2, "body-only edit must change the page key");
    assert_ne!(
        r1, r2,
        "same page+artifact under different domains must differ"
    );
}

/// V-02 admission taxonomy: the seven restore-admission codes and the four
/// publish codes are returned as ONE byte each in a fixed order.
#[test]
fn v02_admission_taxonomy() {
    let got = codes_bytes(&obs("store_codes", "store_codes()"));
    // admit: all ok | unknown-envelope | corrupt | stale | dangling-ref |
    // missing-coverage | with-diagnostics | publish: commit-ok |
    // prepare-failed | commit-failed | native-failed
    let want: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 0, 1, 2, 3];
    assert_eq!(got, want, "store taxonomy");
}

/// A same-identity page checksum is stable (determinism proof within ONE
/// program, one Gen0 compile); the expected value is the independent blake3
/// over the exact payload bytes (content NUL is content).
#[test]
fn v02_page_checksum() {
    let got = obs("checksum_report", "checksum_report()");
    let expect = blake3::hash(b"fn main() int { return 42 }")
        .to_hex()
        .to_string();
    let want = format!("{expect},{expect}");
    assert_eq!(
        got, want,
        "byte-exact blake3 over the payload bytes, deterministic"
    );
}

// ---------------------------------------------------------------------------
// PLAN-1444: generated-frontend parse-cache single-axis counterexamples and
// guarded write-back taxonomy (Auto policy on the real incremental lane).
// Each probe keeps one Auto execution within the AV step budget; the Rust
// test compares the whole refusal report byte-exact.
// ---------------------------------------------------------------------------

const FRONTEND_CACHE_SOURCE: &str = include_str!("../../../aac/store/frontend_cache.at");
const FRONTEND_CACHE_CASES: &str = include_str!("../support/frontend_cache_cases.at");

fn frontend_cache_extra() -> Vec<(String, String)> {
    vec![
        (
            "frontend_cache.at".to_string(),
            FRONTEND_CACHE_SOURCE.to_string(),
        ),
        (
            "frontend_cache_cases.at".to_string(),
            FRONTEND_CACHE_CASES.to_string(),
        ),
    ]
}

fn fc_probe(tag: &str, func: &str) -> String {
    lane::run_files_str(
        tag,
        &frontend_cache_extra(),
        "frontend_cache_cases",
        func,
        &format!("{func}()"),
    )
    .unwrap_or_else(|e| panic!("Auto frontend_cache_cases {func}: {e}"))
}

/// V-02: each of the six generated-frontend axes is mutated alone on a valid
/// record (outer integrity recomputed); the valid control admits and every
/// mismatch is located by its axis code.
#[test]
fn v02_frontend_six_axis_mismatch_located() {
    assert_eq!(
        fc_probe("fc-axes-a", "axes_a_report"),
        "8,1|8,2",
        "schema/profile mismatch location"
    );
    assert_eq!(
        fc_probe("fc-axes-b", "axes_b_report"),
        "8,3|8,4",
        "overlay_order/dialect_map mismatch location"
    );
    assert_eq!(
        fc_probe("fc-axes-c", "axes_c_report"),
        "8,5|8,6",
        "generator/artifact_digest mismatch location"
    );
}

/// V-02: implementation identity, tool and target are separate from the six
/// generated-frontend axes and refuse through the build-bound class.
#[test]
fn v02_build_impl_tool_target_mismatch() {
    assert_eq!(
        fc_probe("fc-build-identity", "build_identity_report"),
        "9,11|9,13|9,8",
        "impl/tool/target mismatch classification"
    );
}

/// V-02: changed input bytes, changed dependency reference and missing
/// current/stored identity are distinct refusals.
#[test]
fn v02_input_deps_and_missing_identity_refusal() {
    assert_eq!(
        fc_probe("fc-input-deps", "input_deps_missing_report"),
        "3,14|4,16|11,18|11,17",
        "input/deps/missing identity taxonomy"
    );
}

/// V-02/V-03: expiry and cancellation are recorded separately from identity
/// drift and preserve the control admission when fresh/uncancelled.
#[test]
fn v03_expiry_and_cancel_distinct_refusals() {
    assert_eq!(
        fc_probe("fc-expiry-cancel", "expiry_cancel_report"),
        "0,0|10,0|7,0",
        "fresh admit, expired refusal, cancelled refusal"
    );
}

/// V-03 (Auto policy half): corrupt payload without integrity, truncated
/// payload with recomputed checksum/length, and a changed node reference all
/// refuse explicitly as corruption; no partial tree is decoded.
#[test]
fn v03_corrupt_truncated_and_changed_reference_refusal() {
    assert_eq!(
        fc_probe("fc-corrupt", "corrupt_payload_report"),
        "2,0|2,0|2,0",
        "corrupt/truncated/ref decode refusal"
    );
}

/// V-03: missing coverage, recorded diagnostics, unknown envelope and a
/// missing stored field are separate refusal classes.
#[test]
fn v03_coverage_diag_and_envelope_refusal() {
    assert_eq!(
        fc_probe("fc-envelope", "coverage_diag_envelope_report"),
        "5,0|6,0|1,0|1,0",
        "coverage/diag/envelope classification"
    );
}

/// V-03: guarded write-back taxonomy (commit-ok, cancelled, stale, restore
/// failed, commit failed, native failed, prepare failed/unusable payload).
#[test]
fn v03_guarded_publish_taxonomy() {
    assert_eq!(
        fc_probe("fc-publish", "publish_report"),
        "0,4,5,6,2,3,1,1",
        "guarded publish taxonomy"
    );
}

/// V-02 counterexample control: keeping the build key unchanged and dropping
/// the generated-frontend comparison would wrongly admit a changed frontend;
/// the real bound admission refuses with 8 (frontend mismatch).
#[test]
fn v02_dropping_frontend_compare_wrongly_admits_negative_control() {
    assert_eq!(
        fc_probe("fc-compare-control", "comparator_report"),
        "8,5|8|0|1",
        "real bound admission refuses; forced no-frontend-compare admits"
    );
}

/// PLAN-1453 V-05: a generation sequence through the real guarded publish
/// policy. Both records prepare; every unsuccessful attempt of the new
/// generation keeps the old one visible, the successful one advances it,
/// and the old generation published afterwards as stale or with a failed
/// restore cannot displace the new one. Codes follow the frozen taxonomy
/// (0 commit-ok, 2 commit-failed, 4 cancelled, 5 stale, 6 restore-failed).
#[test]
fn v05_generation_sequence_publish_never_regresses_visible() {
    assert_eq!(
        fc_probe("fc-generation-sequence", "generation_sequence_report"),
        "1,1|6:old|4:old|5:old|2:old|0:new|5:new|6:new|0:new|",
        "visible generation only advances on a fully successful publish"
    );
}

/// PLAN-1584 V-02: L1 binary relative-AST page key binds frontend, profile,
/// sys_target, meta_mode, build_key, and input_digest; admission returns exact
/// canonical refusal codes (0, 1, 2, 8, 3, 5, 7, 11).
#[test]
fn v06_l1_parse_page_identity_and_admit() {
    assert_eq!(
        fc_probe("fc-l1-parse-page", "l1_parse_page_report"),
        "1|0,1,2,8,3,5,7,11",
        "L1 parse page key drift and refusal codes"
    );
}
