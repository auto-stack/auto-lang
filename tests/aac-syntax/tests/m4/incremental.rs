//! PLAN-1426: M4 generated-frontend incremental parity, axis-switch isolation,
//! 1424/1425 sample replay, overlay identity verification, and error-source
//! detection under `ace-aac-frontend`.
//!
//! Each test runs fast (`<= 10.000s` in debug/test profile) with zero implicit
//! builds. The standalone full generated-bundle replay (100-step scalar +
//! 100-step JSON on the `auto-parser@2f7175c` generated Auto frontend, all 4
//! overlays, and all 8 demo grammars with cold/incremental/RSS measurements) is
//! executed explicitly in `~/autostack/plan-artifacts/plan-1426/`.

use std::collections::BTreeSet;
use std::rc::Rc;

use ace_aac_syntax_conformance::{BUDGET, DIGEST_SOURCE, PAGED_SOURCE};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::ExecLimits;
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_syntax_grammar::{compile_profile, compile_profile_overlay};
use ace_syntax_runtime::cst::CstTree;
use ace_syntax_runtime::edit::incremental_reparse;
use ace_syntax_runtime::lexer::CompiledScanner;
use ace_syntax_runtime::parse::{parse_snapshot_with_ctx, CtxTokenText, ParseOutput};
use ace_syntax_runtime::program::{Budget as SyntaxBudget, GrammarProgram};
use ace_syntax_runtime::snapshot::{Edit, EditRequest, PageStore, Snapshot};
use auto_test_case::sha256::{hex as sha256_hex, sha256};

const AUTO_SOURCE_GRAMMAR: &str = include_str!("../../../../grammars/auto-source.at");
const OVERLAY_AGE: &str = include_str!("../../../../grammars/overlays/auto-age.at");
const OVERLAY_CONFIG: &str = include_str!("../../../../grammars/overlays/auto-config.at");
const OVERLAY_FILE_MODE: &str = include_str!("../../../../grammars/overlays/auto-file-mode.at");
const OVERLAY_UI_COMPONENT: &str =
    include_str!("../../../../grammars/overlays/auto-ui-component.at");
const STORE_AT: &str = include_str!("../../../../aac/store/store.at");
const QUERY_AT: &str = include_str!("../../../../aac/driver/query.at");
const SYNTAX_INCREMENTAL_AT: &str = include_str!("../../../../aac/syntax/syntax_incremental.at");

fn run_on_big_stack<F: FnOnce() + Send + 'static>(f: F) {
    let handle = std::thread::Builder::new()
        .name("m4-1426-stack".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(f)
        .expect("spawn big-stack test thread");
    handle.join().expect("big-stack test thread panicked");
}

fn canonical_cst(tree: &CstTree, snap: &Snapshot) -> String {
    let bytes = snap.read_bytes(0, snap.len()).expect("read snapshot bytes");
    let src_hash = sha256_hex(&sha256(&bytes));
    let mut s = format!("SRC_SHA256={src_hash}\n{}", tree.canonical());
    s.push_str(&format!("\nDIAGS={}\n", tree.diags.len()));
    for d in &tree.diags {
        s.push_str(&format!("D {} {} {}\n", d.start, d.end, d.message));
    }
    s
}

struct LocalSnapText<'a>(&'a Snapshot);

impl CtxTokenText for LocalSnapText<'_> {
    fn token_equals(&self, start: u64, end: u64, want: &str) -> bool {
        self.0
            .read_bytes(start, end)
            .map(|b| b.as_slice() == want.as_bytes())
            .unwrap_or(false)
    }
}

fn parse_cold(program: &GrammarProgram, scanner: &CompiledScanner, snap: &Snapshot) -> ParseOutput {
    let ctx = LocalSnapText(snap);
    parse_snapshot_with_ctx(program, scanner, snap, &SyntaxBudget::default(), Some(&ctx))
        .expect("cold parse must succeed")
}

fn retain_reachable_std_inputs(
    std_inputs: Vec<PackageModuleInput>,
    app_files: &[(String, String)],
) -> Vec<PackageModuleInput> {
    let mut by_id = std::collections::BTreeMap::new();
    for inp in std_inputs {
        by_id.insert(inp.id.clone(), inp);
    }
    let collect_std_refs = |src: &str, out: &mut Vec<String>| {
        for line in src.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("use std.") {
                if let Some(id) = rest.split('.').next() {
                    let clean = id.trim();
                    if !clean.is_empty() {
                        out.push(clean.to_string());
                    }
                }
            }
        }
    };
    let mut queue = Vec::new();
    for (_, src) in app_files {
        collect_std_refs(src, &mut queue);
    }
    let mut keep = BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(inp) = by_id.get(&id) {
            collect_std_refs(&inp.source, &mut queue);
        }
    }
    by_id
        .into_iter()
        .filter(|(id, _)| keep.contains(id))
        .map(|(_, inp)| inp)
        .collect()
}

fn run_av_auto_str(tag: &str, files: &[(String, String)]) -> String {
    let (raw_std_inputs, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(files);
    let mut inputs = retain_reachable_std_inputs(raw_std_inputs, files);
    for (name, source) in files {
        inputs.push(PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: name.strip_suffix(".at").unwrap_or(name).to_string(),
            source: source.clone(),
            provider: None,
        });
    }
    let mut caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    if needs_in {
        caps.push(ace_core::source::packages::IN_CAPABILITY.to_string());
    }
    let product = ace_source_query::modules::packages::compile_package_product_auto(
        &inputs,
        "app::main",
        &caps,
        BUDGET,
    )
    .unwrap_or_else(|ds| {
        panic!(
            "{tag} compile: {} {} {} @{}..{}",
            ds[0].module,
            ds[0].diagnostic.code,
            ds[0].diagnostic.message,
            ds[0].diagnostic.span.start,
            ds[0].diagnostic.span.end
        )
    });
    let dir = ace_aac_syntax_conformance::scratch(&format!("av-{tag}"));
    let av = ace_av::modules::packages::PackageAvTarget::cold(&dir, &product)
        .unwrap_or_else(|e| panic!("{tag} av cold: {e}"));
    let limits = ExecLimits {
        max_steps: 200_000_000,
        wall: std::time::Duration::from_secs(30),
        ..ExecLimits::default()
    };
    let (out, _trace) =
        ace_av_core::execute_program(&av.current, &limits, &ace_av_core::CancelFlag::default());
    drop(av);
    let _ = std::fs::remove_dir_all(&dir);
    match out {
        ExecOutcome::Success {
            value: Value::Str(h),
            ..
        } => String::from_utf8(h.bytes().to_vec()).expect("utf8 output"),
        other => panic!("{tag} unexpected AV outcome: {other:?}"),
    }
}

/// V-01: Parser-020's exact 100-step scalar edit sequence (including syntax
/// error injection at `step % 10 == 4` and recovery at `step % 10 == 5`).
/// Every step asserts byte-exact CST + diagnostic + lossless parity against a
/// clean cold parse and confirms non-zero declaration reuse.
#[test]
fn v01_scalar_100_step_edits_and_reuse() {
    run_on_big_stack(|| {
        let program = compile_profile(AUTO_SOURCE_GRAMMAR, "scalar")
            .expect("compile auto-source scalar profile");
        let scanner = CompiledScanner::compile(&program).expect("compile scanner");
        let store = Rc::new(PageStore::new());

        let mut base = String::new();
        for i in 0..8 {
            base.push_str(&format!("fn f{i}() int {{ return {i} }}\n"));
        }
        let mut cur = base;
        let mut old_snap = Snapshot::from_text(&store, &cur);
        let mut old_out = parse_cold(&program, &scanner, &old_snap);
        let mut total_reused = 0usize;
        let mut error_steps = 0usize;
        let mut recovery_steps = 0usize;

        for step in 0..100usize {
            let (e_start, e_end, ins) = if step % 10 == 4 {
                error_steps += 1;
                let pos = cur.find("return 3").expect("return 3 marker");
                (pos, pos + "return 3".len(), "return".to_string())
            } else if step % 10 == 5 {
                recovery_steps += 1;
                let needle = "fn f3() int { return }";
                let at = cur.find(needle).expect("broken f3 marker");
                (
                    at,
                    at + needle.len(),
                    "fn f3() int { return 3 }".to_string(),
                )
            } else {
                let marker = "fn f3() int { return ";
                let pos = cur.find(marker).expect("f3 marker") + marker.len();
                let close = cur[pos..].find(' ').expect("space after return value") + pos;
                let new_val = if step % 2 == 0 {
                    format!("{}", 100 + step)
                } else {
                    "3".to_string()
                };
                (pos, close, new_val)
            };

            let edit = Edit {
                start: e_start as u64,
                end: e_end as u64,
                insert: ins.as_bytes().to_vec(),
            };
            let new_snap = old_snap
                .edit(&EditRequest {
                    base_revision: old_snap.revision(),
                    edits: vec![edit.clone()],
                })
                .expect("snapshot edit");
            let next_cur = format!("{}{ins}{}", &cur[..e_start], &cur[e_end..]);
            assert_eq!(
                new_snap.read_bytes(0, new_snap.len()).unwrap(),
                next_cur.as_bytes()
            );

            let inc = incremental_reparse(
                &program,
                &scanner,
                &old_out,
                &old_snap,
                &new_snap,
                &[edit],
                &SyntaxBudget::default(),
            )
            .expect("incremental reparse");
            let cold = parse_cold(&program, &scanner, &new_snap);
            inc.tree.assert_lossless(&new_snap).expect("inc lossless");
            cold.tree.assert_lossless(&new_snap).expect("cold lossless");

            assert_eq!(
                canonical_cst(&inc.tree, &new_snap),
                canonical_cst(&cold.tree, &new_snap),
                "step {step} incremental CST/diags diverged from clean cold parse"
            );
            if step % 10 == 4 {
                assert!(
                    !cold.tree.diags.is_empty(),
                    "step {step} injected syntax error must emit diagnostics"
                );
            } else if step % 10 == 5 {
                assert!(
                    cold.tree.diags.is_empty(),
                    "step {step} recovery must restore zero diagnostics"
                );
            }
            total_reused += inc.reused_decls;

            cur = next_cur;
            old_snap = new_snap;
            old_out = cold;
        }
        assert_eq!(error_steps, 10);
        assert_eq!(recovery_steps, 10);
        assert!(
            total_reused > 0,
            "100-step scalar sequence must reuse untouched declarations"
        );
    });
}

/// V-01: verify `aac/syntax/syntax_incremental.at`'s new identity-bound gate
/// `incremental_lex_bound` rejects empty identity, mismatched identity, and
/// cancelled edits on real AV (leaving `toks_out` empty), while allowing an
/// identical non-empty identity to enter `incremental_lex`.
#[test]
fn v01_auto_incremental_lex_bound_gate() {
    run_on_big_stack(|| {
        let mut files = ace_aac_syntax_conformance::syntax_av_modules();
        files.retain(|(name, _)| {
            name != "paged_file.at"
                && name != "source_catalog.at"
                && name != "syntax_incremental.at"
        });
        files.push((
            "syntax_incremental.at".to_string(),
            SYNTAX_INCREMENTAL_AT.to_string(),
        ));
        files.push((
            "main.at".to_string(),
            "\
use app.paged.paged_new
use app.paged.paged_get
use app.paged.paged_len
use app.syntax_incremental.incremental_lex_bound
use std.conv.from_int
fn check(old_id Str, new_id Str, cancelled int) Str {
    var pg = List<int>.new()
    var pi = 0
    for (pi < 4) {
        pg.push(0)
        pi = pi + 1
    }
    var cs = List<int>.new()
    var ci = 0
    for (ci < 257) {
        cs.push(0)
        ci = ci + 1
    }
    cs.set(256, 257)
    let old_toks = paged_new()
    let srcb = paged_new()
    let toks_out = paged_new()
    let out = paged_new()
    let rc = incremental_lex_bound(pg, cs, old_toks, srcb, 0, 0, 0, 0, old_id, new_id, cancelled, toks_out, out)
    return from_int(rc) + \":\" + from_int(paged_get(out, 1)) + \":\" + from_int(paged_len(toks_out))
}
fn main() Str {
    let a = check(\"fe-a\", \"fe-b\", 0)
    let b = check(\"\", \"fe-a\", 0)
    let c = check(\"fe-a\", \"\", 0)
    let d = check(\"fe-a\", \"fe-a\", 1)
    let e = check(\"fe-a\", \"fe-a\", 0)
    return a + \"|\" + b + \"|\" + c + \"|\" + d + \"|\" + e
}
"
            .to_string(),
        ));
        let out = run_av_auto_str("v01-lex-bound", &files);
        // Mismatch/empty -> rc=0, fb=5 (fb_frontend_mismatch), toks_out len=0.
        // Cancelled -> rc=0, fb=6 (fb_cancelled), toks_out len=0.
        // Same non-empty id -> passes gate into incremental_lex on empty input -> rc=0, fb=2 (fb_no_convergence), toks_out len=0.
        assert_eq!(out, "0:5:0|0:5:0|0:5:0|0:6:0|0:2:0");
    });
}

/// V-01: replay representative PLAN-1424 (CRLF/CJK/emoji + format string
/// interpolation & broken-delimiter recovery) and PLAN-1425 (ordinary fn +
/// AGE component event + config pair) samples through incremental edit and
/// assert exact parity with clean cold parse.
#[test]
fn v01_replay_1424_and_1425_samples() {
    run_on_big_stack(|| {
        let store = Rc::new(PageStore::new());

        // 1424 samples on auto-source (`auto` profile).
        let base_prog = compile_profile(AUTO_SOURCE_GRAMMAR, "auto").expect("auto-source program");
        let base_scan = CompiledScanner::compile(&base_prog).expect("auto-source scanner");

        let s1424_cjk_old =
            "fn helper() int { return 1 }\nfn main() int {\r\n    // 中文注释 😀\r\n    return 1\r\n}\r\n";
        let s1424_cjk_new =
            "fn helper() int { return 1 }\nfn main() int {\r\n    // 中文注释 😀\r\n    return 2\r\n}\r\n";
        let p_old = s1424_cjk_old.find("return 1\r\n").unwrap();
        let edit_cjk = Edit {
            start: p_old as u64,
            end: (p_old + "return 1".len()) as u64,
            insert: b"return 2".to_vec(),
        };
        let sn0 = Snapshot::from_text(&store, s1424_cjk_old);
        let sn1 = sn0
            .edit(&EditRequest {
                base_revision: 0,
                edits: vec![edit_cjk.clone()],
            })
            .unwrap();
        assert_eq!(
            sn1.read_bytes(0, sn1.len()).unwrap(),
            s1424_cjk_new.as_bytes()
        );
        let o0 = parse_cold(&base_prog, &base_scan, &sn0);
        let inc_cjk = incremental_reparse(
            &base_prog,
            &base_scan,
            &o0,
            &sn0,
            &sn1,
            &[edit_cjk],
            &SyntaxBudget::default(),
        )
        .unwrap();
        let cold_cjk = parse_cold(&base_prog, &base_scan, &sn1);
        inc_cjk.tree.assert_lossless(&sn1).unwrap();
        assert_eq!(
            canonical_cst(&inc_cjk.tree, &sn1),
            canonical_cst(&cold_cjk.tree, &sn1)
        );
        assert!(cold_cjk.tree.diags.is_empty());

        // 1424 normalized format call (`__fstr(...)` after `syntax_fstr`) break -> repair.
        let s1424_fstr_ok =
            "// first line\r\nfn main() int { let s = __fstr(\"😀\", 1 + 2)\r\n return 1 }";
        let s1424_fstr_bad =
            "// first line\r\nfn main() int { let s = __fstr(\"😀\", 1 + 2\r\n return 1 }";
        let fx_at = s1424_fstr_ok.find("1 + 2)").unwrap();
        let e_break = Edit {
            start: fx_at as u64,
            end: (fx_at + "1 + 2)".len()) as u64,
            insert: b"1 + 2".to_vec(),
        };
        let fs0 = Snapshot::from_text(&store, s1424_fstr_ok);
        let fs_bad = fs0
            .edit(&EditRequest {
                base_revision: 0,
                edits: vec![e_break.clone()],
            })
            .unwrap();
        assert_eq!(
            fs_bad.read_bytes(0, fs_bad.len()).unwrap(),
            s1424_fstr_bad.as_bytes()
        );
        let fo0 = parse_cold(&base_prog, &base_scan, &fs0);
        let finc_bad = incremental_reparse(
            &base_prog,
            &base_scan,
            &fo0,
            &fs0,
            &fs_bad,
            &[e_break],
            &SyntaxBudget::default(),
        )
        .unwrap();
        let fcold_bad = parse_cold(&base_prog, &base_scan, &fs_bad);
        assert_eq!(
            canonical_cst(&finc_bad.tree, &fs_bad),
            canonical_cst(&fcold_bad.tree, &fs_bad)
        );
        assert!(
            !fcold_bad.tree.diags.is_empty(),
            "broken __fstr call must diagnose"
        );

        let e_fix = Edit {
            start: fx_at as u64,
            end: (fx_at + "1 + 2".len()) as u64,
            insert: b"1 + 2)".to_vec(),
        };
        let fs_fix = fs_bad
            .edit(&EditRequest {
                base_revision: fs_bad.revision(),
                edits: vec![e_fix.clone()],
            })
            .unwrap();
        let finc_fix = incremental_reparse(
            &base_prog,
            &base_scan,
            &fcold_bad,
            &fs_bad,
            &fs_fix,
            &[e_fix],
            &SyntaxBudget::default(),
        )
        .unwrap();
        let fcold_fix = parse_cold(&base_prog, &base_scan, &fs_fix);
        assert_eq!(
            canonical_cst(&finc_fix.tree, &fs_fix),
            canonical_cst(&fcold_fix.tree, &fs_fix)
        );
        assert!(
            fcold_fix.tree.diags.is_empty(),
            "repaired f-string must be clean: {:?}",
            fcold_fix.tree.diags
        );

        // 1425 AGE event sample on auto-age overlay (`age-component` profile).
        let age_prog =
            compile_profile_overlay(AUTO_SOURCE_GRAMMAR, Some("age-component"), &[OVERLAY_AGE])
                .expect("auto-age overlay program");
        let age_scan = CompiledScanner::compile(&age_prog).expect("auto-age scanner");
        let s1425_age_old = "node M {\n    msg Msg {\n        Add(int)\n    }\n    on {\n        .Add(delta) -> {\n            .count += delta\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"t\" {}\n    }\n}\n";
        let age_pos = s1425_age_old.find(".count += delta").unwrap();
        let e_age = Edit {
            start: age_pos as u64,
            end: (age_pos + ".count += delta".len()) as u64,
            insert: b".count += 7".to_vec(),
        };
        let a0 = Snapshot::from_text(&store, s1425_age_old);
        let a1 = a0
            .edit(&EditRequest {
                base_revision: 0,
                edits: vec![e_age.clone()],
            })
            .unwrap();
        let ao0 = parse_cold(&age_prog, &age_scan, &a0);
        let ainc = incremental_reparse(
            &age_prog,
            &age_scan,
            &ao0,
            &a0,
            &a1,
            &[e_age],
            &SyntaxBudget::default(),
        )
        .unwrap();
        let acold = parse_cold(&age_prog, &age_scan, &a1);
        ainc.tree.assert_lossless(&a1).unwrap();
        assert_eq!(
            canonical_cst(&ainc.tree, &a1),
            canonical_cst(&acold.tree, &a1)
        );
        assert!(acold.tree.diags.is_empty());

        // 1425 config-document sample on auto-config overlay.
        let cfg_prog = compile_profile_overlay(
            AUTO_SOURCE_GRAMMAR,
            Some("config-document"),
            &[OVERLAY_CONFIG],
        )
        .expect("auto-config overlay program");
        let cfg_scan = CompiledScanner::compile(&cfg_prog).expect("auto-config scanner");
        let s1425_cfg_old = "name: \"demo\"\nport: 8080\n";
        let cfg_pos = s1425_cfg_old.find("8080").unwrap();
        let e_cfg = Edit {
            start: cfg_pos as u64,
            end: (cfg_pos + 4) as u64,
            insert: b"9090".to_vec(),
        };
        let c0 = Snapshot::from_text(&store, s1425_cfg_old);
        let c1 = c0
            .edit(&EditRequest {
                base_revision: 0,
                edits: vec![e_cfg.clone()],
            })
            .unwrap();
        let co0 = parse_cold(&cfg_prog, &cfg_scan, &c0);
        let cinc = incremental_reparse(
            &cfg_prog,
            &cfg_scan,
            &co0,
            &c0,
            &c1,
            &[e_cfg],
            &SyntaxBudget::default(),
        )
        .unwrap();
        let ccold = parse_cold(&cfg_prog, &cfg_scan, &c1);
        cinc.tree.assert_lossless(&c1).unwrap();
        assert_eq!(
            canonical_cst(&cinc.tree, &c1),
            canonical_cst(&ccold.tree, &c1)
        );
        assert!(ccold.tree.diags.is_empty());
    });
}

/// V-03: compile `auto-source.at` with all four frozen overlays, assert
/// distinct grammar identities, verify incremental == clean cold parity for
/// each overlay, and confirm an injected wrong-source copy is caught.
#[test]
fn v03_four_overlays_parity_and_error_source_injection() {
    run_on_big_stack(|| {
        let store = Rc::new(PageStore::new());
        let cases: [(&str, Option<&str>, &str, &str, &str, &str); 4] = [
            (
                "auto-age.at",
                Some("age-component"),
                OVERLAY_AGE,
                "node A {\n    model {\n        count int = 0\n    }\n    view {\n        text \"a\" {}\n    }\n}\n",
                "0",
                "1",
            ),
            (
                "auto-config.at",
                Some("config-document"),
                OVERLAY_CONFIG,
                "title: \"app\"\nretries: 3\n",
                "3",
                "5",
            ),
            (
                "auto-file-mode.at",
                Some("auto"),
                OVERLAY_FILE_MODE,
                "#[script]\nfn main() int { return 1 }\n",
                "1",
                "2",
            ),
            (
                "auto-ui-component.at",
                Some("age-component"),
                OVERLAY_UI_COMPONENT,
                "node Card { view { text \"hi\" {} } }\n",
                "hi",
                "yo",
            ),
        ];

        let mut seen_hashes = BTreeSet::new();
        for (name, profile, ov_src, src, needle, repl) in cases {
            let ov_sha = sha256_hex(&sha256(ov_src.as_bytes()));
            assert!(
                seen_hashes.insert(ov_sha),
                "overlay {name} must have unique digest"
            );
            let prog = compile_profile_overlay(AUTO_SOURCE_GRAMMAR, profile, &[ov_src])
                .unwrap_or_else(|e| panic!("compile overlay {name}: {e:?}"));
            let scan = CompiledScanner::compile(&prog)
                .unwrap_or_else(|e| panic!("compile scanner {name}: {e:?}"));
            let pos = src.find(needle).unwrap();
            let edit = Edit {
                start: pos as u64,
                end: (pos + needle.len()) as u64,
                insert: repl.as_bytes().to_vec(),
            };
            let s0 = Snapshot::from_text(&store, src);
            let s1 = s0
                .edit(&EditRequest {
                    base_revision: 0,
                    edits: vec![edit.clone()],
                })
                .unwrap();
            let o0 = parse_cold(&prog, &scan, &s0);
            let inc = incremental_reparse(
                &prog,
                &scan,
                &o0,
                &s0,
                &s1,
                &[edit],
                &SyntaxBudget::default(),
            )
            .unwrap();
            let cold = parse_cold(&prog, &scan, &s1);
            inc.tree.assert_lossless(&s1).unwrap();
            let inc_dump = canonical_cst(&inc.tree, &s1);
            let cold_dump = canonical_cst(&cold.tree, &s1);
            assert_eq!(
                inc_dump, cold_dump,
                "overlay {name}: incremental must equal clean cold parse"
            );
            assert!(
                cold.tree.diags.is_empty(),
                "overlay {name} unexpected diags"
            );

            // Negative control: inject wrong source (even same-length literal swap)
            // and verify comparator catches it via source-hash-bound CST dump.
            let tampered = format!("{}{repl}{}", &src[..pos], &src[pos + needle.len()..])
                .replacen(repl, "99", 1);
            let s_wrong = Snapshot::from_text(&store, &tampered);
            let wrong_dump = canonical_cst(&parse_cold(&prog, &scan, &s_wrong).tree, &s_wrong);
            assert_ne!(
                inc_dump, wrong_dump,
                "overlay {name}: comparator must detect injected wrong source"
            );
        }
        assert_eq!(seen_hashes.len(), 4);
    });
}

/// V-02: verify Auto `store.at` and `query.at` compile cleanly under the
/// `ace-aac-frontend` lane and reject cross-axis reuse on real AV.
#[test]
fn v02_store_and_query_frontend_identity_on_av() {
    run_on_big_stack(|| {
        let files = vec![
            ("paged.at".to_string(), PAGED_SOURCE.to_string()),
            ("digest.at".to_string(), DIGEST_SOURCE.to_string()),
            ("store.at".to_string(), STORE_AT.to_string()),
            (
                "identity_report.at".to_string(),
                include_str!("../../../../tests/incremental/support/frontend_identity_report.at").to_string(),
            ),
            ("query.at".to_string(), QUERY_AT.to_string()),
            (
                "main.at".to_string(),
                "\
use app.identity_report.frontend_identity_report
use app.identity_report.bound_identity_report
use app.store.frontend_store_codes
use app.query.frontend_query_codes
fn main() Str {
    return frontend_store_codes() + \"|\" + frontend_query_codes() + \"|\" + frontend_identity_report() + \"|\" + bound_identity_report()
}
"
                .to_string(),
            ),
        ];
        let out = run_av_auto_str("v02-store-query-av", &files);
        let mut parts = out.split('|');
        assert_eq!(parts.next(), Some("00010203040506070800010203040506"));
        assert_eq!(parts.next(), Some("00010203040506"));
        let ids: Vec<&str> = parts.next().unwrap().split(',').collect();
        assert_eq!(ids.len(), 9);
        assert_eq!(ids[0], ids[7], "switch-back must restore baseline key");
        for i in 1..7 {
            assert_ne!(ids[0], ids[i], "axis switch #{i} must invalidate key");
        }
        // PLAN-1431 (1426 gap ③): the report re-digests the SAME overlay list
        // after the baseline derivation — equal only if `overlay_order_digest`
        // left the caller's list intact (the old `remove(0)` loop drained it).
        assert_eq!(ids[8].len(), 64, "the overlay digest itself: {ids:?}");
        assert!(ids[8].bytes().all(|b| b.is_ascii_hexdigit()));
        // PLAN-1431: bound-restore taxonomy 0 admit / 1 no record / 2 corrupt /
        // 8 frontend switched / 7 cancelled / 8 empty current frontend /
        // 1 both empty; bound-reuse 0 / 1 / 5 / 5 / 6; every empty axis fails
        // closed; `"" == ""` never matches.
        assert_eq!(parts.next(), Some("00010208070801"));
        assert_eq!(parts.next(), Some("0001050506"));
        assert_eq!(parts.next(), Some("same"));
        assert_eq!(parts.next(), Some("11111111111111"));
        assert_eq!(parts.next(), Some("0,1,0,0"));
        assert_eq!(parts.next(), None);
    });
}
