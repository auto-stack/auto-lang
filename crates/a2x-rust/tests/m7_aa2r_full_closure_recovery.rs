//! PLAN-1505 (M7 C2): Full AACE 4-Component Closure Self-Transpilation &
//! Zero-Auto-Seed Offline Rust Source Recovery Daily Verification Suite.
//!
//! Strict daily test discipline:
//!   - ZERO reachable `rustc` or `cargo` invocations anywhere in this file.
//!   - Reads the explicitly prepared closure artifact directory from
//!     `M7_AA2R_CLOSURE_DIR` or `$AUTO_PLAN_ARTIFACTS/m7-c2-closure`.
//!   - Validates `aa2r-recovery-snapshot.manifest.json` against LIVE source digests
//!     (`aa2r/`, `aav/`, `auto-parser-auto/`, `aac/`, locked frontend fixtures, `Cargo.lock`)
//!     and fails closed immediately if missing, unverified, or stale.
//!   - Every `--exact` test executes real recovered binaries directly and finishes in <= 10.000s.
//!
//! Explicit preparation command:
//!   cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r_closure -- "$AUTO_PLAN_ARTIFACTS/m7-c2-closure"

use ace_core::runtime_contract::sha256_hex;
use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const AA2R_SOURCES: &[&str] = &[
    "aa2r/core/hir_input.at",
    "aa2r/core/ffi_age_emit.at",
    "aa2r/core/rust_emit.at",
    "aa2r/core/project_emit.at",
    "aa2r/driver/aa2r_main.at",
];

const AAV_SOURCES: &[&str] = &[
    "aav/core/abc_decode.at",
    "aav/core/value.at",
    "aav/core/num.at",
    "aav/core/exec.at",
    "aav/host/age_session.at",
    "aav/host/cte_exec.at",
    "aav/driver/aav_main.at",
];

const AUTOPARSER_FILES: &[&str] = &[
    "gx_tpl_rt.at",
    "gx_tpl_lex.at",
    "gx_tpl_par.at",
    "gx_tpl_ast.at",
    "gx_crypto.at",
    "gx_atom.at",
    "gx_emit_tables.at",
    "gx_emit_modules.at",
    "gx_compile.at",
    "grammar_frontend_gen.at",
];

const AACE_FRONTEND_FILES: &[&str] = &[
    "aace_frontend_rt.at",
    "aace_gen_kinds.at",
    "aace_gen_lexer.at",
    "aace_gen_parser.at",
    "aace_gen_ast.at",
];

const AAC_REL_FILES: &[&str] = &[
    "aac/support/paged.at",
    "tests/aac-syntax/aace_generated_frontend.at",
    "aac/semantics/semantic_tree.at",
    "aac/support/digest.at",
    "aac/support/paged_file.at",
    "aac/source/source_position.at",
    "aac/source/source_catalog.at",
    "aac/support/atom_data.at",
    "aac/semantics/binding.at",
    "aac/support/core_index.at",
    "aac/semantics/initializers.at",
    "aac/semantics/declarations.at",
    "aac/semantics/specs.at",
    "aac/semantics/ct_bounds.at",
    "aac/semantics/ct_expand.at",
    "aac/semantics/foreign_contract.at",
    "aac/semantics/foreign_json.at",
    "aac/semantics/types.at",
    "aac/semantics/numeric_literal.at",
    "aac/semantics/float_literal.at",
    "aac/semantics/typecheck.at",
    "aac/hir/core_hir.at",
    "aac/hir/core_ops.at",
    "aac/mir/base_ir.at",
    "aac/mir/lower_base.at",
    "aac/mir/base_abc.at",
    "aac/mir/verify_base.at",
    "aac/host/cte-entry/factory.at",
    "aac/hir/core_globals.at",
    "aac/hir/core_records.at",
    "aac/semantics/patterns.at",
    "aac/semantics/nominal_layout.at",
    "aac/semantics/facts_report.at",
    "aac/semantics/choices.at",
    "aac/semantics/instances/instances_core.at",
    "aac/semantics/instances/instances_solve.at",
    "aac/semantics/instances/instances_expand.at",
    "aac/semantics/instances/instances_types.at",
    "aac/semantics/instances/instances_methods.at",
    "aac/semantics/instances/checked_facts.at",
    "aac/driver/query.at",
    "aac/store/store.at",
    "aac/semantics/meta/meta.at",
    "aac/semantics/cte/cte.at",
    "aac/semantics/control/control.at",
    "aac/semantics/resources/resources.at",
    "aac/semantics/domains/domains.at",
    "aac/semantics/domains/domain_rows.at",
    "aac/hir/checked_event.at",
    "aac/semantics/desugar_gen.at",
    "aac/semantics/desugar_sched.at",
    "aac/semantics/desugar_source.at",
    "aac/hir/core_atom_bound.at",
    "tests/aac-syntax/semantic_driver.at",
];

const CLOSURE_COMPONENTS: &[(&str, &str)] = &[
    ("aa2r_recovered", "aa2r-closure.hir"),
    ("aav_recovered", "aav-closure.hir"),
    ("autoparser_recovered", "autoparser-closure.hir"),
    ("aac_recovered", "aac-closure.hir"),
];

const AAC_SAMPLE_CASES: &[(&str, &str, i32)] = &[
    (
        "case_14",
        "fn add(a int, b int) int {\n    return a + b\n}\n\nfn main() int {\n    return add(5, 9)\n}\n",
        14,
    ),
    (
        "case_257",
        "fn step(n int) int {\n    if (n <= 1) { return 1 }\n    return step(n - 1) * 2\n}\n\nfn main() int {\n    return step(9) + 1\n}\n",
        257,
    ),
    (
        "case_43",
        "fn compute(x int) int {\n    var acc = 0\n    var i = 1\n    for (i <= x) {\n        acc = acc + i\n        i = i + 1\n    }\n    return acc\n}\n\nfn main() int {\n    return compute(9) - 2\n}\n",
        43,
    ),
    (
        "case_17",
        "fn choose(flag bool, a int, b int) int {\n    if (flag) { return a + 3 }\n    return b - 1\n}\n\nfn main() int {\n    return choose(true, 10, 99) + choose(false, 99, 5)\n}\n",
        17,
    ),
];

const AAC_NEGATIVE_SAMPLE: &str = "fn main() int {\n    return unknown_symbol_1505 + 1\n}\n";

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let base = env::var_os("TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(env::temp_dir);
        let id = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!("m7_c2_{prefix}_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("mkdir {}: {e}", dir.display()));
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn auto_parser_auto_dir() -> PathBuf {
    if let Ok(p) = env::var("AUTO_PARSER_AUTO_DIR") {
        let pb = PathBuf::from(p);
        assert!(
            pb.is_dir(),
            "AUTO_PARSER_AUTO_DIR missing: {}",
            pb.display()
        );
        return pb;
    }
    let repo = repo_root();
    let candidates = [
        repo.parent()
            .unwrap()
            .join("auto-parser/bootstrap/auto-parser-auto"),
        PathBuf::from("/home/zpm/autostack/auto-parser/bootstrap/auto-parser-auto"),
    ];
    for c in candidates {
        if c.is_dir() {
            return c;
        }
    }
    panic!("cannot locate read-only auto-parser/bootstrap/auto-parser-auto");
}

fn compute_live_combined_source_sha256() -> String {
    let repo = repo_root();
    let ap_dir = auto_parser_auto_dir();
    let mut digests: BTreeMap<String, String> = BTreeMap::new();

    for &rel in AA2R_SOURCES {
        let bytes = fs::read(repo.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        digests.insert(rel.to_string(), sha256_hex(&bytes));
    }
    for &rel in AAV_SOURCES {
        let bytes = fs::read(repo.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        digests.insert(rel.to_string(), sha256_hex(&bytes));
    }
    for &f in AUTOPARSER_FILES {
        let p = ap_dir.join(f);
        let bytes = fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        digests.insert(format!("auto-parser-auto/{f}"), sha256_hex(&bytes));
    }
    for &f in AACE_FRONTEND_FILES {
        let rel = format!("tests/aac-syntax/fixtures/aace-frontend/aac/{f}");
        let bytes = fs::read(repo.join(&rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        digests.insert(rel, sha256_hex(&bytes));
    }
    for &rel in AAC_REL_FILES {
        let bytes = fs::read(repo.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        digests.insert(rel.to_string(), sha256_hex(&bytes));
    }
    let lock_sha = sha256_hex(&fs::read(repo.join("Cargo.lock")).expect("read Cargo.lock"));

    let mut combined = String::new();
    for (k, v) in &digests {
        let _ = writeln!(combined, "{k}:{v}");
    }
    let _ = writeln!(combined, "Cargo.lock:{lock_sha}");
    sha256_hex(combined.as_bytes())
}

fn extract_json_string(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\": \"");
    let pos = raw.find(&needle)?;
    let rest = &raw[pos + needle.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn extract_json_u64(raw: &str, key: &str) -> Option<u64> {
    let needle = format!("\"{key}\": ");
    let pos = raw.find(&needle)?;
    let rest = &raw[pos + needle.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn extract_json_string_map(raw: &str, section: &str) -> BTreeMap<String, String> {
    let needle = format!("\"{section}\": {{");
    let start = raw
        .find(&needle)
        .unwrap_or_else(|| panic!("manifest missing section `{section}`"));
    let body = &raw[start + needle.len()..];
    let end = body
        .find("\n  }")
        .unwrap_or_else(|| panic!("unterminated section `{section}`"));
    let mut out = BTreeMap::new();
    for line in body[..end].lines() {
        let t = line.trim().trim_end_matches(',');
        if t.is_empty() {
            continue;
        }
        if let Some((k, v)) = t.split_once("\": \"") {
            let k = k.trim_start_matches('"').to_string();
            let v = v.trim_end_matches('"').to_string();
            out.insert(k, v);
        }
    }
    out
}

struct PreparedClosure {
    manifest_raw: String,
    audit_binding: PathBuf,
    native_aa2r: PathBuf,
    native_aav: PathBuf,
    native_aac: PathBuf,
    rec_aa2r: PathBuf,
    rec_aav: PathBuf,
    rec_ap: PathBuf,
    rec_aac: PathBuf,
    snapshot_ws: PathBuf,
    hirs_dir: PathBuf,
    fixtures_dir: PathBuf,
}

fn load_verified_closure() -> PreparedClosure {
    let dir = if let Ok(p) = env::var("M7_AA2R_CLOSURE_DIR") {
        let pb = PathBuf::from(p.trim());
        assert!(
            !p.trim().is_empty() && pb.is_dir(),
            "M7_AA2R_CLOSURE_DIR is missing or not a directory: `{}`.\n\
             Prepare explicitly first (daily tests never run implicit builds):\n\
             cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r_closure -- \"$AUTO_PLAN_ARTIFACTS/m7-c2-closure\"",
            pb.display()
        );
        pb
    } else if let Ok(base) = env::var("AUTO_PLAN_ARTIFACTS") {
        let trimmed = base.trim();
        assert!(
            !trimmed.is_empty(),
            "AUTO_PLAN_ARTIFACTS is empty and M7_AA2R_CLOSURE_DIR is unset.\n\
             Fail-closed: set AUTO_PLAN_ARTIFACTS or M7_AA2R_CLOSURE_DIR after running:\n\
             cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r_closure -- <OUT_DIR>"
        );
        let pb = PathBuf::from(trimmed).join("m7-c2-closure");
        assert!(
            pb.is_dir(),
            "Prepared M7 C2 closure directory not found at {}.\n\
             Fail-closed (0 implicit builds). Run:\n\
             cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r_closure -- {}",
            pb.display(),
            pb.display()
        );
        pb
    } else {
        panic!(
            "Neither M7_AA2R_CLOSURE_DIR nor AUTO_PLAN_ARTIFACTS is set.\n\
             Fail-closed (0 implicit builds). Prepare first with:\n\
             cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r_closure -- <OUT_DIR>"
        );
    };

    let manifest_path = dir.join("aa2r-recovery-snapshot.manifest.json");
    let manifest_raw = fs::read_to_string(&manifest_path).unwrap_or_else(|e| {
        panic!(
            "Missing or unreadable {}: {e}\nRe-run prepare_m7_aa2r_closure.",
            manifest_path.display()
        )
    });
    assert_eq!(
        extract_json_string(&manifest_raw, "schema").as_deref(),
        Some("m7.aa2r-recovery-snapshot/1"),
        "unexpected manifest schema in {}",
        manifest_path.display()
    );
    assert_eq!(
        extract_json_string(&manifest_raw, "state").as_deref(),
        Some("verified"),
        "manifest state is not verified in {}",
        manifest_path.display()
    );

    let live_src_sha = compute_live_combined_source_sha256();
    let manifest_src_sha = extract_json_string(&manifest_raw, "combined_source_sha256")
        .expect("manifest missing combined_source_sha256");
    assert_eq!(
        manifest_src_sha,
        live_src_sha,
        "STALE M7 C2 closure manifest at {}: live source digest {} != manifest {}.\n\
         Fail-closed (0 implicit builds). Re-run:\n\
         cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r_closure -- {}",
        manifest_path.display(),
        live_src_sha,
        manifest_src_sha,
        dir.display()
    );

    let native_aa2r = dir.join("native/aa2r");
    let native_aav = dir.join("native/aav");
    let native_aac = dir.join("native/aac");
    let rec_base = dir.join("relocated-zero-seed/target/release");
    let rec_aa2r = rec_base.join("aa2r_recovered");
    let rec_aav = rec_base.join("aav_recovered");
    let rec_ap = rec_base.join("autoparser_recovered");
    let rec_aac = rec_base.join("aac_recovered");
    for p in [
        &native_aa2r,
        &native_aav,
        &native_aac,
        &rec_aa2r,
        &rec_aav,
        &rec_ap,
        &rec_aac,
    ] {
        assert!(p.is_file(), "missing prepared binary: {}", p.display());
    }

    PreparedClosure {
        audit_binding: dir.join("aa2r-elf-auditor.txt"),
        snapshot_ws: dir.join("snapshot-workspace"),
        hirs_dir: dir.join("hirs"),
        fixtures_dir: dir.join("fixtures"),
        manifest_raw,
        native_aa2r,
        native_aav,
        native_aac,
        rec_aa2r,
        rec_aav,
        rec_ap,
        rec_aac,
    }
}

fn collect_tree_hashes(root: &Path) -> BTreeMap<String, String> {
    fn walk(base: &Path, cur: &Path, out: &mut BTreeMap<String, String>) {
        let mut entries: Vec<PathBuf> = fs::read_dir(cur)
            .unwrap_or_else(|e| panic!("read_dir {}: {e}", cur.display()))
            .map(|e| e.expect("dir entry").path())
            .collect();
        entries.sort();
        for p in entries {
            if p.file_name()
                .is_some_and(|n| n == "target" || n == "Cargo.lock")
            {
                continue;
            }
            if p.is_dir() {
                walk(base, &p, out);
            } else if p.is_file() {
                let rel = p
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                out.insert(rel, sha256_hex(&fs::read(&p).expect("read file")));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}

fn parse_emitted_modules(out: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let mut cur_name: Option<String> = None;
    let mut cur_body = String::new();
    for line in out.split_inclusive('\n') {
        if let Some(rest) = line.strip_prefix("=== MODULE ") {
            if let Some(name) = rest.strip_suffix(" ===\n") {
                cur_name = Some(name.to_string());
                cur_body.clear();
                continue;
            }
        }
        if let Some(rest) = line.strip_prefix("=== END MODULE ") {
            if let Some(name) = rest.strip_suffix(" ===\n") {
                assert_eq!(cur_name.as_deref(), Some(name), "mismatched module end");
                map.insert(cur_name.take().unwrap(), cur_body.clone());
                cur_body.clear();
                continue;
            }
        }
        if cur_name.is_some() {
            cur_body.push_str(line);
        }
    }
    map
}

fn run_aav_bin(bin: &Path, args: &[String]) -> (i32, String) {
    let out = Command::new(bin)
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("spawn {}: {e}", bin.display()));
    let stderr = String::from_utf8_lossy(&out.stderr);
    for key in ["live", "bytes", "invalid", "arena_live", "arena_invalid"] {
        let prefix = format!("MN-COLL {key}=");
        if let Some(val) = stderr.lines().find_map(|l| l.strip_prefix(&prefix)) {
            assert_eq!(
                val.trim(),
                "0",
                "native runtime leak `{key}={val}` in {}: stderr={stderr}",
                bin.display()
            );
        }
    }
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).to_string(),
    )
}

// Re-run the producer's static ELF audit on the bytes under test. The
// preparation tool has a separate, verification-only dispatch. Missing or
// stale tools are preparation failures, never requests to rebuild one.
fn audit_prepared_aa2r(prep: &PreparedClosure, bytes: &[u8], image_sha: &str) {
    let binding =
        fs::read_to_string(&prep.audit_binding).expect("prepare M7 C2 with the ELF auditor");
    let mut lines = binding.lines();
    assert_eq!(lines.next(), Some("m7.aa2r-elf-auditor/1"));
    // Select the prebuilt example from the test profile or an explicit
    // installation. Never interpret a receipt field as an executable path.
    let tool = env::var_os("M7_AA2R_CLOSURE_AUDITOR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            env::current_exe()
                .expect("locate M7 verifier")
                .ancestors()
                .nth(2)
                .expect("test profile directory")
                .join("examples/prepare_m7_aa2r_closure_native")
        });
    assert!(
        tool.is_absolute() && tool.is_file(),
        "missing prepared ELF auditor at {}. Set M7_AA2R_CLOSURE_AUDITOR to its absolute path",
        tool.display()
    );
    let checksum = Command::new("sha256sum")
        .stdin(fs::File::open(&tool).expect("open prepared auditor"))
        .output()
        .expect("hash prepared auditor");
    assert!(checksum.status.success());
    let actual = String::from_utf8(checksum.stdout).unwrap();
    let digest = actual
        .split_whitespace()
        .next()
        .expect("ELF auditor SHA256");
    assert_eq!(lines.next(), Some(digest), "stale ELF auditor");
    for source in [
        "crates/av/examples/prepare_m7_aa2r_closure_native.rs",
        "crates/native/src/platform_io_linux.rs",
        "crates/native/src/mn_target.rs",
        "Cargo.lock",
    ] {
        let digest = sha256_hex(&fs::read(repo_root().join(source)).unwrap());
        assert_eq!(lines.next(), Some(digest.as_str()), "stale {source}");
    }
    assert_eq!(lines.next(), None);
    let audit = Command::new(&tool)
        .arg("--audit-static-aa2r")
        .arg(&prep.native_aa2r)
        .output()
        .expect("run prepared ELF auditor");
    assert!(
        audit.status.success(),
        "native/aa2r ELF audit: {}",
        String::from_utf8_lossy(&audit.stderr)
    );
    assert_eq!(
        audit.stdout,
        format!("m7.aa2r-elf/1 {} {image_sha}\n", bytes.len()).into_bytes()
    );

    // Same headers and symbols, but a zero e_entry. The original native
    // auditor must reject this before any application code can be run.
    let scratch = TempDirGuard::new("zero_entry");
    let bad = scratch.path().join("aa2r");
    let mut invalid = bytes.to_vec();
    invalid[24..32].fill(0);
    fs::write(&bad, invalid).unwrap();
    let rejected = Command::new(&tool)
        .arg("--audit-static-aa2r")
        .arg(&bad)
        .output()
        .expect("audit corrupt ELF");
    assert!(!rejected.status.success() && rejected.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&rejected.stderr).contains("invalid page size or entry alignment"),
        "wrong rejection: {}",
        String::from_utf8_lossy(&rejected.stderr)
    );
}

#[test]
fn v01_aa2r_static_elf64_and_large_closure_bounds_negatives() {
    let prep = load_verified_closure();

    // 1. Audit native static ELF64 AArch64 `aa2r` binary: 0 PT_INTERP, 0 PT_DYNAMIC, 0 forbidden symbols.
    let aa2r_bytes = fs::read(&prep.native_aa2r).expect("read native aa2r");
    let image_sha = sha256_hex(&aa2r_bytes);
    assert_eq!(
        image_sha,
        extract_json_string(&prep.manifest_raw, "aa2r_sha256").unwrap(),
        "native/aa2r sha256 mismatch vs manifest"
    );
    assert_eq!(
        aa2r_bytes.len() as u64,
        extract_json_u64(&prep.manifest_raw, "aa2r_bytes").unwrap(),
        "native/aa2r byte size mismatch vs manifest"
    );
    audit_prepared_aa2r(&prep, &aa2r_bytes, &image_sha);

    let ph_out = Command::new("readelf")
        .args(["-l", "-d"])
        .arg(&prep.native_aa2r)
        .output()
        .expect("run readelf -l -d");
    assert!(ph_out.status.success(), "readelf -l -d failed");
    let ph_text = String::from_utf8_lossy(&ph_out.stdout);
    assert!(
        !ph_text.contains("INTERP"),
        "native/aa2r must have 0 PT_INTERP"
    );
    assert!(
        !ph_text.contains("DYNAMIC"),
        "native/aa2r must have 0 PT_DYNAMIC"
    );

    let sym_out = Command::new("readelf")
        .args(["-Ws"])
        .arg(&prep.native_aa2r)
        .output()
        .expect("run readelf -Ws");
    assert!(sym_out.status.success(), "readelf -Ws failed");
    let sym_text = String::from_utf8_lossy(&sym_out.stdout);
    for forbidden in [
        "ace_a2x",
        "a2x_rust",
        "ace_core",
        "ace_av",
        "auto_lang",
        "auto_val",
        "lower_language",
        "assemble_language",
    ] {
        assert!(
            !sym_text.contains(forbidden),
            "forbidden Rust transpiler symbol `{forbidden}` found in native/aa2r!"
        );
    }

    // 2. Verify real `std::process::Command` support in emitted `aa2r_rt.rs` (PLAN-1503 §7.3).
    let rt_path = prep.snapshot_ws.join("aa2r_recovered/src/aa2r_rt.rs");
    let rt_src = fs::read_to_string(&rt_path).expect("read emitted aa2r_rt.rs");
    for required in [
        "struct PfProcSlot",
        "std::process::Command::new",
        "pub fn pf_process_spawn_bytes(",
        "pub fn pf_process_spawn_in_dir_bytes(",
        "pub fn pf_process_spawn_piped_bytes(",
        "pub fn pf_process_wait(",
        "pub fn pf_process_kill(",
    ] {
        assert!(
            rt_src.contains(required),
            "emitted aa2r_rt.rs missing real process support `{required}`"
        );
    }
    assert!(
        !rt_src.contains("pub fn pf_process_spawn_bytes(_cmd: &str, _args: &str) -> i32 { -1 }"),
        "emitted aa2r_rt.rs still contains old pf_process_spawn stub!"
    );

    // 3. Verify fail-closed negative controls on BOTH native `aa2r` AND `aa2r_recovered`:
    //    (a) `op_ffi_call` with a1 >= ffi_fn_count -> `AA2R_REJECT:INVALID_FFI_FN` (PLAN-1503 §7.1)
    //    (b) large out-of-bounds expr indices a1=40000, a2=40001 (> 32768, proves zero bit-packing wrap!)
    //    (c) unchecked HIR -> `AA2R_REJECT:UNCHECKED_HIR`
    let tmp = TempDirGuard::new("v01_neg");
    let neg_ffi = "\
AA2R_HIR\t1
SCHEMA\tauto.hir.checked/1
STATUS\tchecked
PACKAGE\tneg_ffi
ENTRY\t0
MODULE\t0\tmain
TYPE\t0\ti32
TYPE\t1\tfn\t0\t0
DEF\t0\tfn\t0\tmain\t1\t0\t0
BODY\t0\t0\t0\t0\t0\t1\t1\t0
EXPR\t0\t0\tffi_call\t0\t0\t0\t-
BLOCK\t0\t1
STMT\treturn\t0\t0\t0
END\t1\t2
";
    let neg_wide_expr = "\
AA2R_HIR\t1
SCHEMA\tauto.hir.checked/1
STATUS\tchecked
PACKAGE\tneg_wide
ENTRY\t0
MODULE\t0\tmain
TYPE\t0\ti32
TYPE\t1\tfn\t0\t0
DEF\t0\tfn\t0\tmain\t1\t0\t0
BODY\t0\t0\t0\t0\t0\t2\t1\t0
EXPR\t0\t0\tconst_i32\t1\t0\t0\t-
EXPR\t1\t0\tbinary\t40000\t40001\t0\tadd_i32
BLOCK\t0\t1
STMT\treturn\t1\t0\t0
END\t1\t2
";
    let neg_unchecked = "\
AA2R_HIR\t1
SCHEMA\tauto.hir.checked/1
STATUS\tunchecked
PACKAGE\tneg_unchk
ENTRY\t0
MODULE\t0\tmain
TYPE\t0\ti32
TYPE\t1\tfn\t0\t0
DEF\t0\tfn\t0\tmain\t1\t0\t0
BODY\t0\t0\t0\t0\t0\t1\t1\t0
EXPR\t0\t0\tconst_i32\t1\t0\t0\t-
BLOCK\t0\t1
STMT\treturn\t0\t0\t0
END\t1\t2
";

    let cases = [
        ("invalid_ffi_fn", neg_ffi, "AA2R_REJECT:INVALID_FFI_FN"),
        (
            "wide_expr_oob",
            neg_wide_expr,
            "AA2R_REJECT:INVALID_EXPR_REF",
        ),
        ("unchecked_hir", neg_unchecked, "AA2R_REJECT:UNCHECKED_HIR"),
    ];
    for (bin_label, bin) in [
        ("native_aa2r", &prep.native_aa2r),
        ("aa2r_recovered", &prep.rec_aa2r),
    ] {
        for &(cname, hir, want_code) in &cases {
            let hir_p = tmp.path().join(format!("{bin_label}_{cname}.hir"));
            let out_p = tmp.path().join(format!("{bin_label}_{cname}_out"));
            fs::write(&hir_p, hir).expect("write negative hir");
            let res = Command::new(bin)
                .args(["emit"])
                .arg(&hir_p)
                .arg(&out_p)
                .output()
                .unwrap_or_else(|e| panic!("spawn {bin_label} on {cname}: {e}"));
            assert!(
                !res.status.success(),
                "{bin_label} unexpectedly accepted negative case {cname}!"
            );
            let combined = format!(
                "{}\n{}",
                String::from_utf8_lossy(&res.stdout),
                String::from_utf8_lossy(&res.stderr)
            );
            assert!(
                combined.contains(want_code),
                "{bin_label} on {cname}: expected `{want_code}`, got:\n{combined}"
            );
            assert!(
                !out_p.exists(),
                "{bin_label} on {cname}: fail-closed violated, created output dir {}",
                out_p.display()
            );
        }
    }
}

#[test]
fn v02_zero_seed_offline_workspace_has_no_race_and_zero_external_deps() {
    let prep = load_verified_closure();

    // 1. Workspace Cargo.toml lists all 4 member crates and has zero external deps.
    let ws_toml = fs::read_to_string(prep.snapshot_ws.join("Cargo.toml"))
        .expect("read snapshot workspace Cargo.toml");
    for &(pkg, _) in CLOSURE_COMPONENTS {
        assert!(
            ws_toml.contains(&format!("\"{pkg}\"")),
            "workspace Cargo.toml missing member {pkg}"
        );
    }
    assert!(
        !ws_toml.contains("[workspace.dependencies]"),
        "offline snapshot workspace must have zero external dependencies"
    );

    // 2. Every member crate Cargo.toml has a completely empty `[dependencies]` section.
    for &(pkg, _) in CLOSURE_COMPONENTS {
        let member_toml = fs::read_to_string(prep.snapshot_ws.join(pkg).join("Cargo.toml"))
            .unwrap_or_else(|e| panic!("read {pkg}/Cargo.toml: {e}"));
        let deps_pos = member_toml
            .find("[dependencies]")
            .unwrap_or_else(|| panic!("{pkg}/Cargo.toml missing [dependencies]"));
        let after = member_toml[deps_pos + "[dependencies]".len()..].trim();
        assert!(
            after.is_empty(),
            "{pkg}/Cargo.toml must have EMPTY [dependencies], found: `{after}`"
        );
    }

    // 3. Snapshot Cargo.lock matches manifest & has ZERO external crate sources.
    let ws_lock =
        fs::read_to_string(prep.snapshot_ws.join("Cargo.lock")).expect("read snapshot Cargo.lock");
    assert!(
        !ws_lock.contains("source = "),
        "snapshot Cargo.lock contains external crate source!"
    );
    assert_eq!(
        sha256_hex(ws_lock.as_bytes()),
        extract_json_string(&prep.manifest_raw, "snapshot_cargo_lock_sha256").unwrap(),
        "snapshot Cargo.lock sha256 mismatch vs manifest"
    );

    // 4. Zero handwritten RACE code or forbidden Rust transpiler imports anywhere in snapshot-workspace.
    let mut rs_count = 0usize;
    let mut disk_hashes: BTreeMap<String, String> = BTreeMap::new();
    for &(pkg, _) in CLOSURE_COMPONENTS {
        let pkg_dir = prep.snapshot_ws.join(pkg);
        let hmap = collect_tree_hashes(&pkg_dir);
        for (rel, sha) in hmap {
            if rel.ends_with(".rs") {
                rs_count += 1;
                let full_p = pkg_dir.join(&rel);
                let src = fs::read_to_string(&full_p).expect("read emitted .rs");
                for forbidden in [
                    "ace_a2x",
                    "ace_core",
                    "ace_native",
                    "ace_av",
                    "a2x_runtime",
                    "extern crate ",
                ] {
                    assert!(
                        !src.contains(forbidden),
                        "forbidden RACE reference `{forbidden}` in {pkg}/{rel}"
                    );
                }
            }
            disk_hashes.insert(format!("{pkg}/{rel}"), sha);
        }
    }
    assert!(
        rs_count >= 100,
        "expected >= 100 emitted .rs files across 4 closures, got {rs_count}"
    );

    // 5. All emitted file hashes on disk match manifest `emitted_files_sha256` 100%.
    let manifest_files = extract_json_string_map(&prep.manifest_raw, "emitted_files_sha256");
    assert_eq!(
        disk_hashes, manifest_files,
        "snapshot-workspace on disk diverged from manifest emitted_files_sha256!"
    );

    // 6. All 4 recovered binaries in relocated-zero-seed/target/release match manifest SHA-256s.
    let rec_shas = extract_json_string_map(&prep.manifest_raw, "recovered_binaries");
    for (name, path) in [
        ("aa2r_recovered", &prep.rec_aa2r),
        ("aav_recovered", &prep.rec_aav),
        ("autoparser_recovered", &prep.rec_ap),
        ("aac_recovered", &prep.rec_aac),
    ] {
        let got = sha256_hex(&fs::read(path).expect("read recovered binary"));
        assert_eq!(
            rec_shas.get(name).map(String::as_str),
            Some(got.as_str()),
            "recovered binary `{name}` sha256 mismatch vs manifest"
        );
    }
}

#[test]
fn v03_recovered_autoparser_regenerates_5_modules_byte_exact() {
    let prep = load_verified_closure();
    let repo = repo_root();
    let tmp = TempDirGuard::new("v03_ap");

    let grammar_src =
        fs::read_to_string(repo.join("grammars/auto-source.at")).expect("read auto-source.at");
    let req_path = tmp.path().join("aac-live.req");
    let out_path = tmp.path().join("aac-live-emitted.txt");
    fs::write(
        &req_path,
        format!("PROFILE:aac\n---GRAMMAR---\n{grammar_src}"),
    )
    .expect("write live grammar request");

    let run = Command::new(&prep.rec_ap)
        .args(["emit"])
        .arg(&req_path)
        .arg(&out_path)
        .output()
        .expect("spawn autoparser_recovered emit");
    assert!(
        run.status.success(),
        "autoparser_recovered emit failed ({}):\n{}",
        run.status,
        String::from_utf8_lossy(&run.stderr)
    );

    let emitted_raw = fs::read_to_string(&out_path).expect("read emitted frontend modules");
    let emitted = parse_emitted_modules(&emitted_raw);
    assert_eq!(emitted.len(), 5, "expected 5 emitted frontend modules");

    let manifest_fe = extract_json_string_map(&prep.manifest_raw, "frontend_5_modules_sha256");
    for &mname in AACE_FRONTEND_FILES {
        let got = emitted
            .get(mname)
            .unwrap_or_else(|| panic!("missing emitted module {mname}"));
        let locked = fs::read_to_string(
            repo.join("tests/aac-syntax/fixtures/aace-frontend/aac")
                .join(mname),
        )
        .expect("read locked frontend module");
        let got_sha = sha256_hex(got.as_bytes());
        let locked_sha = sha256_hex(locked.as_bytes());
        assert_eq!(
            got_sha, locked_sha,
            "autoparser_recovered module `{mname}` diverged from locked fixture!"
        );
        assert_eq!(
            manifest_fe.get(mname).map(String::as_str),
            Some(got_sha.as_str()),
            "autoparser_recovered module `{mname}` diverged from manifest!"
        );
    }
}

#[test]
fn v04_recovered_aa2r_retranspiles_all_4_closures_byte_exact_gen2() {
    let prep = load_verified_closure();
    let tmp = TempDirGuard::new("v04_gen2");

    // Re-transpile all 4 closures in parallel with ONLY `aa2r_recovered` (zero native tools, zero cargo/rustc).
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for &(pkg, hir_file) in CLOSURE_COMPONENTS {
            let rec_aa2r = &prep.rec_aa2r;
            let hir_path = prep.hirs_dir.join(hir_file);
            let g1_dir = prep.snapshot_ws.join(pkg);
            let g2_dir = tmp.path().join(pkg);
            handles.push(s.spawn(move || {
                let res = Command::new(rec_aa2r)
                    .args(["emit"])
                    .arg(&hir_path)
                    .arg(&g2_dir)
                    .output()
                    .unwrap_or_else(|e| panic!("spawn aa2r_recovered emit {pkg}: {e}"));
                assert!(
                    res.status.success(),
                    "aa2r_recovered emit {pkg} failed ({}):\nstdout:\n{}\nstderr:\n{}",
                    res.status,
                    String::from_utf8_lossy(&res.stdout),
                    String::from_utf8_lossy(&res.stderr)
                );
                let h1 = collect_tree_hashes(&g1_dir);
                let h2 = collect_tree_hashes(&g2_dir);
                assert_eq!(
                    h1, h2,
                    "GEN1 != GEN2 byte-exact mismatch for closure `{pkg}`!"
                );
            }));
        }
        for h in handles {
            h.join().expect("gen2 worker panicked");
        }
    });
}

#[test]
fn v05_recovered_aav_and_aac_execute_with_full_behavior_parity() {
    let prep = load_verified_closure();
    let tmp = TempDirGuard::new("v05_parity");

    // 1. `aac_recovered` frontend identity == `generated-auto-av / auto-source/aac` (zero handwritten syntax!)
    {
        let rec_fid = tmp.path().join("rec_fid.txt");
        let nat_fid = tmp.path().join("nat_fid.txt");
        for (bin, out_p) in [(&prep.rec_aac, &rec_fid), (&prep.native_aac, &nat_fid)] {
            let st = Command::new(bin)
                .env("AAC1047_HIR", "frontend-id")
                .env("AAC1047_OUTPUT", out_p)
                .output()
                .expect("run aac frontend-id");
            assert!(st.status.success(), "{} frontend-id failed", bin.display());
        }
        let rec_text = fs::read_to_string(&rec_fid).unwrap();
        let nat_text = fs::read_to_string(&nat_fid).unwrap();
        assert_eq!(rec_text, "generated-auto-av\nauto-source/aac\n");
        assert_eq!(rec_text, nat_text);
    }

    // 2. `aac_recovered` compiles 4 real Auto programs -> HIR + MIR + ABC matching native `aac` byte-exact,
    //    and `aav_recovered` executes each emitted `.abc` matching native `aav` 100%!
    let mut abc_43: Option<PathBuf> = None;
    for &(name, src, expected_val) in AAC_SAMPLE_CASES {
        let src_p = tmp.path().join(format!("{name}.at"));
        fs::write(&src_p, src).expect("write sample .at");

        let rec_hir = tmp.path().join(format!("{name}.rec.hir"));
        let nat_hir = tmp.path().join(format!("{name}.nat.hir"));
        for (bin, out_p) in [(&prep.rec_aac, &rec_hir), (&prep.native_aac, &nat_hir)] {
            let st = Command::new(bin)
                .env("AAC1047_HIR", "hir")
                .env("AAC1047_INPUT", &src_p)
                .env("AAC1047_OUTPUT", out_p)
                .output()
                .expect("run aac hir");
            assert!(st.status.success(), "{} hir {name} failed", bin.display());
        }
        let rh = fs::read_to_string(&rec_hir).unwrap();
        let nh = fs::read_to_string(&nat_hir).unwrap();
        assert!(rh.starts_with("hir("), "expected valid HIR for {name}");
        assert_eq!(rh, nh, "HIR parity mismatch on {name}");

        let rec_mir = tmp.path().join(format!("{name}.rec.mir"));
        let nat_mir = tmp.path().join(format!("{name}.nat.mir"));
        let rec_abc = tmp.path().join(format!("{name}.rec.abc"));
        let nat_abc = tmp.path().join(format!("{name}.nat.abc"));
        for (bin, mp, ap) in [
            (&prep.rec_aac, &rec_mir, &rec_abc),
            (&prep.native_aac, &nat_mir, &nat_abc),
        ] {
            let st = Command::new(bin)
                .env("AAC1047_HIR", "mir")
                .env("AAC1047_INPUT", &src_p)
                .env("AAC1047_OUTPUT", mp)
                .env("AAC1055_ABC", ap)
                .output()
                .expect("run aac mir");
            assert!(st.status.success(), "{} mir {name} failed", bin.display());
        }
        assert_eq!(
            fs::read_to_string(&rec_mir).unwrap(),
            fs::read_to_string(&nat_mir).unwrap(),
            "MIR parity mismatch on {name}"
        );
        assert_eq!(
            fs::read(&rec_abc).unwrap(),
            fs::read(&nat_abc).unwrap(),
            "ABC bytecode parity mismatch on {name}"
        );

        let args = vec![rec_abc.to_string_lossy().to_string()];
        let (rc_nat, out_nat) = run_aav_bin(&prep.native_aav, &args);
        let (rc_rec, out_rec) = run_aav_bin(&prep.rec_aav, &args);
        assert_eq!(rc_rec, 0, "aav_recovered failed on {name}:\n{out_rec}");
        assert_eq!(rc_rec, rc_nat);
        assert_eq!(out_rec, out_nat);
        assert!(out_rec.contains(&format!("RESULT=i32:{expected_val}\n")));
        assert!(out_rec.contains("LIVE_ALLOCS=0\n"));

        if name == "case_43" {
            abc_43 = Some(rec_abc);
        }
    }

    // 3. `aac_recovered` semantic refusal negative parity.
    {
        let neg_p = tmp.path().join("neg.at");
        fs::write(&neg_p, AAC_NEGATIVE_SAMPLE).expect("write negative sample");
        let rec_neg = tmp.path().join("neg.rec.txt");
        let nat_neg = tmp.path().join("neg.nat.txt");
        for (bin, out_p) in [(&prep.rec_aac, &rec_neg), (&prep.native_aac, &nat_neg)] {
            let st = Command::new(bin)
                .env("AAC1047_HIR", "hir")
                .env("AAC1047_INPUT", &neg_p)
                .env("AAC1047_OUTPUT", out_p)
                .output()
                .expect("run aac negative");
            assert!(st.status.success());
        }
        let rn = fs::read_to_string(&rec_neg).unwrap();
        let nn = fs::read_to_string(&nat_neg).unwrap();
        assert!(
            rn.starts_with("ERROR "),
            "expected ERROR refusal, got: {rn}"
        );
        assert_eq!(rn, nn);
    }

    // 4. `aav_recovered` closure ABC (`42`) parity.
    {
        let clos_abc = prep.fixtures_dir.join("closure_42.abc");
        let args = vec![clos_abc.to_string_lossy().to_string()];
        let (rc_nat, out_nat) = run_aav_bin(&prep.native_aav, &args);
        let (rc_rec, out_rec) = run_aav_bin(&prep.rec_aav, &args);
        assert_eq!(rc_rec, 0);
        assert_eq!(rc_rec, rc_nat);
        assert_eq!(out_rec, out_nat);
        assert!(out_rec.contains("RESULT=i32:42\n"));
        assert!(out_rec.contains("LIVE_ALLOCS=0\n"));
    }

    // 5. `aav_recovered` AGE 2-instance checked-event dispatch + atomic rollback parity.
    {
        let age_abc = prep.fixtures_dir.join("age_counter.abc");
        let age_spec = "init=d_init;cells=0;\
            ev=0:d_bump:10;ev=0:d_bump:5;ev=1:d_bump:7;\
            ev=0:d_bump:not_an_int;\
            ev=0:d_bump:1,2;\
            ev=0:d_nonexistent;\
            ev=5:d_bump:99;\
            ev=0:d_bump:2147483647";
        let args = vec![
            "age-dispatch".to_string(),
            age_abc.to_string_lossy().to_string(),
            "2".to_string(),
            age_spec.to_string(),
        ];
        let (rc_nat, out_nat) = run_aav_bin(&prep.native_aav, &args);
        let (rc_rec, out_rec) = run_aav_bin(&prep.rec_aav, &args);
        assert_eq!(rc_rec, 0);
        assert_eq!(rc_rec, rc_nat);
        assert_eq!(out_rec, out_nat);
        assert!(out_rec.contains("STATUS=OK\n"));
        assert!(out_rec.contains("DISPATCHED=3\n"));
        assert!(out_rec.contains("REJECTED=5\n"));
        assert!(out_rec.contains("INST_0=i32:15\n"));
        assert!(out_rec.contains("INST_1=i32:7\n"));
        assert!(out_rec.contains("LIVE_ALLOCS=0\n"));
    }

    // 6. `aav_recovered` AAC CTE pure eval + `cte.foreign-forbidden` (`EXTERNAL_CALLS=0`) parity.
    {
        let pure_abc = abc_43.expect("case_43 abc");
        let args_ok = vec![
            "cte-eval".to_string(),
            pure_abc.to_string_lossy().to_string(),
            "-".to_string(),
            "strict".to_string(),
        ];
        let (rc_nat, out_nat) = run_aav_bin(&prep.native_aav, &args_ok);
        let (rc_rec, out_rec) = run_aav_bin(&prep.rec_aav, &args_ok);
        assert_eq!(rc_rec, 0);
        assert_eq!(rc_rec, rc_nat);
        assert_eq!(out_rec, out_nat);
        assert!(out_rec.contains("STATUS=OK\n"));
        assert!(out_rec.contains("RESULT=i32:43\n"));
        assert!(out_rec.contains("EXTERNAL_CALLS=0\n"));

        let forbid_abc = prep.fixtures_dir.join("cte_forbidden_import.abc");
        let args_rej = vec![
            "cte-eval".to_string(),
            forbid_abc.to_string_lossy().to_string(),
            "d_main".to_string(),
            "strict".to_string(),
        ];
        let (rc_nat2, out_nat2) = run_aav_bin(&prep.native_aav, &args_rej);
        let (rc_rec2, out_rec2) = run_aav_bin(&prep.rec_aav, &args_rej);
        assert_eq!(rc_rec2, 3);
        assert_eq!(rc_rec2, rc_nat2);
        assert_eq!(out_rec2, out_nat2);
        assert!(out_rec2.contains("STATUS=REJECT\n"));
        assert!(out_rec2.contains("CODE=cte.foreign-forbidden\n"));
        assert!(out_rec2.contains("EXTERNAL_CALLS=0\n"));
        assert!(out_rec2.contains("LIVE_ALLOCS=0\n"));
    }
}
