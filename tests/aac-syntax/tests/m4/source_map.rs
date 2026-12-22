//! PLAN-1424: M4 source map, format-string raw spans, flag separation,
//! diagnostic coordinate parity, and 512 KiB per-module admission across
//! `source_catalog.at`, `source_position.at`, `syntax_fstr.at`, and
//! `semantic_tree.at`.
//!
//! Fast AV unit/integration cases here stay well within <=10.000s each in
//! debug/incremental mode without implicit builds. Full 59999..524289 B
//! `catalog_directory` + `semantic_tree` + `core_hir` + incremental repair
//! execution is performed via the explicitly prepared native ARM64 drivers
//! (`prepare-native` / `prepare-native semantic`).

use std::collections::BTreeMap;
use std::rc::Rc;

use ace_aac_syntax_conformance::{BUDGET, PAGED_SOURCE};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::ExecLimits;
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_core::source::{parse_program_with, SourceProfile};
use ace_syntax_runtime::position::LineIndex;
use ace_syntax_runtime::snapshot::{PageStore, Snapshot};

const SEMANTIC_FRONTEND_HW: &str = include_str!("../../../../aac/semantics/semantic_frontend.at");
const SOURCE_CATALOG: &str = include_str!("../../../../aac/source/source_catalog.at");
const SOURCE_POSITION: &str = include_str!("../../../../aac/source/source_position.at");
const SYNTAX_FSTR: &str = include_str!("../../../../aac/syntax/syntax_fstr.at");
const SYNTAX_CST: &str = include_str!("../../../../aac/syntax/syntax_cst.at");
const SYNTAX_FRONTEND: &str = include_str!("../../../../aac/syntax/syntax_frontend.at");
const SYNTAX_PROGRAM: &str = include_str!("../../../../aac/syntax/syntax_program.at");
const AACE_GENERATED_FRONTEND: &str = include_str!("../../aace_generated_frontend.at");
const SEMANTIC_TREE: &str = include_str!("../../../../aac/semantics/semantic_tree.at");
const GENERATED_FILES: [&str; 5] = [
    "aace_frontend_rt.at",
    "aace_gen_kinds.at",
    "aace_gen_lexer.at",
    "aace_gen_parser.at",
    "aace_gen_ast.at",
];
const AACE_FRONTEND_RT_PIN: &str =
    include_str!("../../fixtures/aace-frontend/scalar/aace_frontend_rt.at");
const AACE_GEN_KINDS_PIN: &str =
    include_str!("../../fixtures/aace-frontend/scalar/aace_gen_kinds.at");
const AACE_GEN_LEXER_PIN: &str =
    include_str!("../../fixtures/aace-frontend/scalar/aace_gen_lexer.at");
const AACE_GEN_PARSER_PIN: &str =
    include_str!("../../fixtures/aace-frontend/scalar/aace_gen_parser.at");
const AACE_GEN_AST_PIN: &str = include_str!("../../fixtures/aace-frontend/scalar/aace_gen_ast.at");

fn run_on_big_stack<F: FnOnce() + Send + 'static>(f: F) {
    let handle = std::thread::Builder::new()
        .name("m4-1424-stack".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(f)
        .expect("spawn big-stack test thread");
    handle.join().expect("big-stack test thread panicked");
}

fn retain_reachable_std_inputs(
    std_inputs: Vec<PackageModuleInput>,
    app_files: &[(String, String)],
) -> Vec<PackageModuleInput> {
    let mut by_id: BTreeMap<String, PackageModuleInput> = BTreeMap::new();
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
    let mut keep = std::collections::BTreeSet::new();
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

fn run_av_auto(tag: &str, files: &[(String, String)]) -> Result<String, String> {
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
    .map_err(|ds| {
        format!(
            "{tag} compile: {} {} {} @{}..{}",
            ds[0].module,
            ds[0].diagnostic.code,
            ds[0].diagnostic.message,
            ds[0].diagnostic.span.start,
            ds[0].diagnostic.span.end
        )
    })?;
    let init_names: Vec<String> = product
        .bound
        .module_init_order
        .iter()
        .filter_map(|k| product.bound.module_init_fns.get(k).cloned())
        .collect();
    let entry = "d_main";
    let mut mir = ace_lowering::lower_checked_ac_auto_package_with_init(
        &product.compiled.checked,
        entry,
        1,
        &init_names,
    )
    .map_err(|e| format!("lower {tag}: {e:?}"))?;
    if !mir
        .capabilities
        .iter()
        .any(|c| c == RUNTIME_TEXT_CAPABILITY)
    {
        mir.capabilities.push(RUNTIME_TEXT_CAPABILITY.to_string());
    }
    let units = ace_av::cache::split_units(&mir).map_err(|e| format!("split {tag}: {e}"))?;
    let mut codes = Vec::with_capacity(units.len());
    for unit in units {
        let verified =
            ace_av_core::verify_mir(&unit).map_err(|e| format!("verify_mir {tag}: {e:?}"))?;
        let abc = ace_av_core::encode_abc(verified.module())
            .map_err(|e| format!("encode_abc {tag}: {e:?}"))?;
        let decoded = ace_av_core::decode_abc(&abc.to_flat())
            .map_err(|e| format!("decode_abc {tag}: {e:?}"))?;
        let loaded = ace_av_core::verify_abc(decoded, &verified.module().owner)
            .map_err(|e| format!("verify_abc {tag}: {e:?}"))?;
        codes.push(std::sync::Arc::new(
            ace_av_core::function_code::FunctionCode::admit_unit(loaded, 1)
                .map_err(|e| format!("admit_unit {tag}: {e:?}"))?,
        ));
    }
    let snap = ace_av_core::program_snapshot::ProgramSnapshot::link(codes, entry, 1)
        .map_err(|e| format!("link {tag}: {e:?}"))?;
    let limits = ExecLimits {
        max_steps: 200_000_000,
        wall: std::time::Duration::from_secs(30),
        ..ExecLimits::default()
    };
    let (out, _trace) =
        ace_av_core::execute_program(&snap, &limits, &ace_av_core::CancelFlag::default());
    match out {
        ExecOutcome::Success {
            value: Value::Str(h),
            ..
        } => String::from_utf8(h.bytes().to_vec()).map_err(|e| format!("utf8 {tag}: {e}")),
        other => Err(format!("av run {tag}: {other:?}")),
    }
}

fn fstr_closure(main_src: &str) -> Vec<(String, String)> {
    vec![
        ("paged.at".to_string(), PAGED_SOURCE.to_string()),
        ("syntax_program.at".to_string(), SYNTAX_PROGRAM.to_string()),
        ("syntax_cst.at".to_string(), SYNTAX_CST.to_string()),
        ("syntax_fstr.at".to_string(), SYNTAX_FSTR.to_string()),
        ("main.at".to_string(), main_src.to_string()),
    ]
}

#[test]
fn v01_catalog_and_semantic_admission_contract() {
    // Structural drift guard (paired with persisted Spark ARM64 native receipts
    // in `plan-artifacts/plan-1424/native-checks/` for behavioral 59999..524289 B
    // and bad-UTF-8 runs): ensures source_catalog.at has no legacy 60000 B
    // threshold or whole-file flat copy, and aligns with semantic_frontend.at.
    assert!(!SOURCE_CATALOG.contains("60000"));
    assert!(!SOURCE_CATALOG.contains("paged_read_range"));
    assert!(!SOURCE_CATALOG.contains("read_bytes("));
    assert!(SOURCE_CATALOG.contains("paged_utf8_valid(src)"));
    assert!(SOURCE_CATALOG.contains("paged_read_file_capped("));
    assert!(SOURCE_CATALOG.contains("524288"));
    assert!(SOURCE_CATALOG.contains("67108864"));
    assert!(SOURCE_CATALOG.contains("MODULE_ERR RESOURCE "));
    assert!(SOURCE_CATALOG.contains("MODULE_ERR UTF8 "));
    // PLAN-1428: the catalog must be lane-neutral — it routes directory
    // parsing/projection/rendering through the `app.semantic_frontend`
    // adapter and never imports the handwritten syntax/source_ast modules
    // directly (so the generated five-module closure can consume it).
    assert!(!SOURCE_CATALOG.contains("app.syntax_"));
    assert!(!SOURCE_CATALOG.contains("app.source_ast"));
    assert!(SOURCE_CATALOG.contains("app.semantic_frontend."));
    assert!(SOURCE_CATALOG.contains("frontend_parse_profile_source("));
    assert!(SOURCE_CATALOG.contains("frontend_ast_report as ast_report"));
    assert!(SOURCE_CATALOG.contains("frontend_catalog_program("));
    assert!(!SOURCE_CATALOG.contains("60000"));

    assert!(SEMANTIC_FRONTEND_HW.contains("paged_len(src) > 67108864 || paged_len(src) > 524288"));
    assert!(SEMANTIC_FRONTEND_HW.contains("!paged_utf8_valid(src)"));
    assert!(SEMANTIC_FRONTEND_HW.contains("root == -4 || root == -5"));
    assert!(SEMANTIC_FRONTEND_HW.contains("project_format_text("));
    assert!(SEMANTIC_FRONTEND_HW.contains("paged_check_layout(src, 32768)"));
    assert!(SEMANTIC_FRONTEND_HW.contains("rows.len() != 0 || diagnostic.len() != 0"));
    assert!(SEMANTIC_FRONTEND_HW.contains("frontend_parse_profile_source("));
    assert!(SYNTAX_FRONTEND.contains("normalize_semantic_formats("));
    assert!(SYNTAX_FRONTEND.contains("remap_format_nodes("));
}

#[test]
fn v01_paged_utf8_streaming_and_malformed_sequences_on_av() {
    run_on_big_stack(|| {
        let main_src = r#"use app.paged.paged_from_flat
use app.paged.paged_utf8_valid
use std.conv.from_int

fn check_ok(bs List<int>) Str {
    if (paged_utf8_valid(paged_from_flat(bs))) { return "1" }
    return "0"
}

fn main() Str {
    // Valid ASCII + CJK '中' (E4 B8 AD) + emoji '😀' (F0 9F 98 80) + CRLF
    var ok = List<int>.new()
    ok.push(97); ok.push(13); ok.push(10)
    ok.push(228); ok.push(184); ok.push(173)
    ok.push(240); ok.push(159); ok.push(152); ok.push(128)
    // Truncated 3-byte CJK
    var trunc3 = List<int>.new()
    trunc3.push(228); trunc3.push(184)
    // Truncated 4-byte emoji
    var trunc4 = List<int>.new()
    trunc4.push(240); trunc4.push(159); trunc4.push(152)
    // Surrogate U+D800 (ED A0 80)
    var surr = List<int>.new()
    surr.push(237); surr.push(160); surr.push(128)
    // Overlong 2-byte '/' (C0 AF)
    var over2 = List<int>.new()
    over2.push(192); over2.push(175)
    // Overlong 3-byte (E0 80 AF)
    var over3 = List<int>.new()
    over3.push(224); over3.push(128); over3.push(175)
    // Above U+10FFFF (F4 90 80 80)
    var hi = List<int>.new()
    hi.push(244); hi.push(144); hi.push(128); hi.push(128)
    // Lone continuation byte (80)
    var cont = List<int>.new()
    cont.push(128)
    // Invalid byte 0xFF
    var ff = List<int>.new()
    ff.push(255)
    return "OK=" + check_ok(ok) + " T3=" + check_ok(trunc3) + " T4=" + check_ok(trunc4) + " SURR=" + check_ok(surr) + " OV2=" + check_ok(over2) + " OV3=" + check_ok(over3) + " HI=" + check_ok(hi) + " CONT=" + check_ok(cont) + " FF=" + check_ok(ff)
}
"#;
        let files = vec![
            ("paged.at".to_string(), PAGED_SOURCE.to_string()),
            ("main.at".to_string(), main_src.to_string()),
        ];
        let out = run_av_auto("v01-utf8-cases", &files).expect("paged_utf8_valid on AV");
        assert_eq!(out, "OK=1 T3=0 T4=0 SURR=0 OV2=0 OV3=0 HI=0 CONT=0 FF=0");
    });
}

#[test]
fn v02_source_position_cjk_emoji_crlf_and_guards_on_av() {
    run_on_big_stack(|| {
        let sample = "a😀中\r\nb😀c\n";
        let bytes = sample.as_bytes();
        let pages = Rc::new(PageStore::new());
        let snap = Snapshot::from_text(&pages, sample);
        let idx = LineIndex::build(&snap);
        let probes = [
            (0usize, 1u64),  // 'a'
            (1usize, 2u64),  // start of '😀'
            (5usize, 3u64),  // midpoint of '😀' -> floors to byte 1
            (8usize, 4u64),  // '中'
            (10usize, 2u64), // line 2 'b'
            (11usize, 3u64), // line 2 '😀' start / midpoint
            (15usize, 4u64), // line 2 'c'
        ];
        let expected_lines: Vec<String> = probes
            .iter()
            .map(|&(off, rev)| {
                let (l, c8) = idx.line_col_utf8(&snap, off as u64);
                let (_, c16) = idx.line_col_utf16(&snap, off as u64);
                let b8 = idx.offset_of_utf8(l, rev);
                let b16 = idx.offset_of_utf16(&snap, l, rev);
                format!("{l} {c8} {c16} {b8} {b16}")
            })
            .collect();

        let mut push_bytes = String::new();
        for b in bytes {
            push_bytes.push_str(&format!("    raw.push({b})\n"));
        }
        let main_src = format!(
            r#"use app.paged.paged_from_flat
use app.paged.paged_len
use app.paged.paged_new
use app.paged.paged_push
use app.source_position.diagnostic_positions
use app.source_position.position_report

fn main() Str {{
    var raw = List<int>.new()
{push_bytes}    let bs = paged_from_flat(raw)
    let len = paged_len(bs)
    var out = ""
    out = out + position_report(bs, len, 0, 1) + "\n"
    out = out + position_report(bs, len, 1, 2) + "\n"
    out = out + position_report(bs, len, 5, 3) + "\n"
    out = out + position_report(bs, len, 8, 4) + "\n"
    out = out + position_report(bs, len, 10, 2) + "\n"
    out = out + position_report(bs, len, 11, 3) + "\n"
    out = out + position_report(bs, len, 15, 4) + "\n"
    var odd = paged_new()
    paged_push(odd, 10)
    paged_push(odd, 0)
    out = out + "ODD=" + diagnostic_positions(bs, len, odd) + "\n"
    var ok_d = paged_new()
    paged_push(ok_d, 10)
    paged_push(ok_d, 1)
    paged_push(ok_d, 5)
    paged_push(ok_d, 0)
    out = out + "OKD=" + diagnostic_positions(bs, len, ok_d)
    out = out + "BADLEN=" + diagnostic_positions(bs, len + 1, ok_d) + "\n"
    return out
}}
"#
        );
        let files = vec![
            ("paged.at".to_string(), PAGED_SOURCE.to_string()),
            (
                "source_position.at".to_string(),
                SOURCE_POSITION.to_string(),
            ),
            ("main.at".to_string(), main_src),
        ];
        let out = run_av_auto("v02-pos", &files).expect("source_position on AV");
        let (exp_l, exp_s8) = idx.line_col_utf8(&snap, 1);
        let (_, exp_s16) = idx.line_col_utf16(&snap, 1);
        let (_, exp_e8) = idx.line_col_utf8(&snap, 5);
        let (_, exp_e16) = idx.line_col_utf16(&snap, 5);
        let mut expected = expected_lines.join("\n");
        expected.push_str(&format!(
            "\nODD=POSITION_ERR\nOKD=DIAGPOS\n10 1..5 {exp_l} {exp_s8} {exp_s16} {exp_l} {exp_e8} {exp_e16}\nBADLEN=POSITION_ERR\n"
        ));
        assert_eq!(out, expected);
    });
}

#[test]
fn v02_format_normalization_captures_and_distinct_flags_on_av() {
    run_on_big_stack(|| {
        let sample = "let e = __fstr(\"手写\")\nlet s = f\"中文😀${name}尾\"\n";
        let bytes = sample.as_bytes();
        let mut push_bytes = String::new();
        for b in bytes {
            push_bytes.push_str(&format!("    raw.push({b})\n"));
        }
        let prefix_lo = sample.find("中文😀$").unwrap();
        let prefix_hi = prefix_lo + "中文😀".len();
        let suffix_lo = sample.find("尾\"").unwrap();
        let suffix_hi = suffix_lo + "尾".len();
        let fstr_raw_lo = sample.find("f\"").unwrap();
        let fstr_raw_hi = sample.find("尾\"").unwrap() + "尾\"".len();

        let main_src = format!(
            r#"use app.paged.paged_from_flat
use app.paged.paged_get
use app.paged.paged_len
use app.paged.paged_new
use app.paged.paged_push
use app.syntax_cst.flag_generated
use app.syntax_fstr.format_text_flag
use app.syntax_fstr.fstr_default
use app.syntax_fstr.normalize_semantic_formats
use app.syntax_fstr.project_format_text
use app.syntax_fstr.raw_offset
use std.conv.from_int

fn main() Str {{
    var raw = List<int>.new()
{push_bytes}    let src = paged_from_flat(raw)
    var out = paged_new()
    var map = paged_new()
    var marks = paged_new()
    var frags = paged_new()
    let rc = normalize_semantic_formats(src, paged_len(src), fstr_default(), 65536, out, map, marks, frags)
    // Verify handwritten __fstr stayed untouched in virtual output (only 1 mark for f"...")
    let mark_n = paged_len(marks) / 4
    let m_rs = paged_get(marks, 2)
    let m_re = paged_get(marks, 3)
    // Verify 2 authored fragments captured with exact raw byte ranges
    let frag_n = paged_len(frags) / 4
    let f0_lo = paged_get(frags, 2)
    let f0_hi = paged_get(frags, 3)
    let f1_lo = paged_get(frags, 6)
    let f1_hi = paged_get(frags, 7)
    // Verify project_format_text remaps relative to decl_origin and ORs flag 16 without clearing flag 8
    var decls = paged_new()
    paged_push(decls, 10)
    paged_push(decls, 0)
    paged_push(decls, 0)
    var nodes = paged_new()
    paged_push(nodes, 0); paged_push(nodes, 0); paged_push(nodes, 1); paged_push(nodes, 0)
    paged_push(nodes, 0); paged_push(nodes, 0); paged_push(nodes, flag_generated()); paged_push(nodes, 1)
    var caps = paged_new()
    paged_push(caps, 0); paged_push(caps, f0_lo); paged_push(caps, f0_hi)
    project_format_text(nodes, decls, caps)
    let mapped_start = raw_offset(map, paged_get(marks, 0))
    return "RC=" + from_int(rc) + " GEN=" + from_int(flag_generated()) + " FMT=" + from_int(format_text_flag()) + " MN=" + from_int(mark_n) + " M=" + from_int(m_rs) + ".." + from_int(m_re) + " FN=" + from_int(frag_n) + " F0=" + from_int(f0_lo) + ".." + from_int(f0_hi) + " F1=" + from_int(f1_lo) + ".." + from_int(f1_hi) + " P=" + from_int(paged_get(nodes, 1)) + ":" + from_int(paged_get(nodes, 2)) + ":" + from_int(paged_get(nodes, 6)) + " RAW=" + from_int(mapped_start)
}}
"#
        );
        let out = run_av_auto("v02-fstr-norm", &fstr_closure(&main_src))
            .expect("normalize_semantic_formats on AV");
        let expected_flags = 8 | 16;
        assert_eq!(
            out,
            format!(
                "RC=1 GEN=8 FMT=16 MN=1 M={fstr_raw_lo}..{fstr_raw_hi} FN=2 F0={prefix_lo}..{prefix_hi} F1={suffix_lo}..{suffix_hi} P={}:{} :{expected_flags} RAW={fstr_raw_lo}",
                prefix_lo - 10,
                prefix_hi - prefix_lo
            )
            .replace(" :", ":")
        );
    });
}

#[test]
fn v03_delimiter_mismatch_raw_span_and_swapped_flags_on_av() {
    run_on_big_stack(|| {
        let good = "// first line\r\nfn main() int { let s = f\"😀 ${1 + 2}\"\r\n return 1 }";
        let close_brace = good.find("}\"").unwrap();
        let mut no_brace = good.to_owned();
        no_brace.remove(close_brace);
        let no_quote = &good[..close_brace + 1];

        for (tag, src, expected_pos) in [
            ("no-brace", no_brace.as_str(), close_brace),
            ("no-quote", no_quote, no_quote.len()),
        ] {
            let rust_err = parse_program_with(src, SourceProfile::Auto).unwrap_err();
            assert_eq!(rust_err.code, "source.fstr-syntax");
            let mut push_bytes = String::new();
            for b in src.as_bytes() {
                push_bytes.push_str(&format!("    raw.push({b})\n"));
            }
            let main_src = format!(
                r#"use app.paged.paged_from_flat
use app.paged.paged_len
use app.paged.paged_new
use app.syntax_fstr.fstr_default
use app.syntax_fstr.normalize_semantic_formats
use std.conv.from_int

fn main() Str {{
    var raw = List<int>.new()
{push_bytes}    let src = paged_from_flat(raw)
    var out = paged_new()
    var map = paged_new()
    var marks = paged_new()
    var frags = paged_new()
    let rc = normalize_semantic_formats(src, paged_len(src), fstr_default(), 65536, out, map, marks, frags)
    return "RC=" + from_int(rc)
}}
"#
            );
            let out = run_av_auto(&format!("v03-{tag}"), &fstr_closure(&main_src))
                .expect("delimiter mismatch on AV");
            assert_eq!(out, format!("RC={}", -(expected_pos as isize + 1)));
        }

        // Negative control 1: swapping flag_generated (8) and format_text_flag (16)
        // in the real 5-module generated frontend must cause the real
        // `aace_generated_frontend.at` (`app.semantic_tree::parse_semantic_source`)
        // guard to refuse with `RC=-10 ROWS=0` before parsing.
        assert!(SYNTAX_CST.contains("pub fn flag_generated() int { return 8 }"));
        assert!(SYNTAX_FSTR.contains("pub fn format_text_flag() int { return 16 }"));
        let swapped_rt = AACE_FRONTEND_RT_PIN
            .replace(
                "pub fn flag_generated() int { return 8 }",
                "pub fn flag_generated() int { return 16 }",
            )
            .replace(
                "pub fn format_text_flag() int { return 16 }",
                "pub fn format_text_flag() int { return 8 }",
            );
        assert_ne!(swapped_rt, AACE_FRONTEND_RT_PIN);
        let gen_sources = [
            swapped_rt.as_str(),
            AACE_GEN_KINDS_PIN,
            AACE_GEN_LEXER_PIN,
            AACE_GEN_PARSER_PIN,
            AACE_GEN_AST_PIN,
        ];
        let mut swapped_files = vec![("paged.at".to_string(), PAGED_SOURCE.to_string())];
        for (name, src) in GENERATED_FILES.iter().zip(gen_sources.iter()) {
            swapped_files.push(((*name).to_string(), (*src).to_string()));
        }
        swapped_files.push((
            "semantic_frontend.at".to_string(),
            AACE_GENERATED_FRONTEND.to_string(),
        ));
        swapped_files.push(("semantic_tree.at".to_string(), SEMANTIC_TREE.to_string()));
        let contract_driver = r#"use app.aace_frontend_rt.rt_int_to_str
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.paged.paged_len
use app.paged.paged_new
use app.semantic_tree.parse_semantic_source

fn main() Str {
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    var src256 = rt_str_to_paged_bytes("fn main() int { return 14 }")
    var src_host = paged_new()
    let _c = paged_to_host_checked(src256, src_host)
    var rows = paged_new()
    var diag = paged_new()
    let rc = parse_semantic_source(pg, 0, src_host, 0, 0, rows, diag, firsts, nullable)
    return "RC=" + rt_int_to_str(rc) + " ROWS=" + rt_int_to_str(paged_len(rows))
}"#;
        swapped_files.push(("main.at".to_string(), contract_driver.to_string()));
        let swap_out = run_av_auto("v03-swap-flags-real-gen", &swapped_files)
            .expect("swapped flags must be refused by real generated frontend adapter");
        assert_eq!(swap_out, "RC=-10 ROWS=0");

        // Negative control 2: swapping flag_generated (8) and format_text_flag (16)
        // inside a copy of handwritten `syntax_cst.at`/`syntax_fstr.at` fed into
        // real `project_format_text` must change the projected flag bits and fail
        // comparison against the canonical oracle (`8 | 16` with `gen=8, fmt=16`).
        let swapped_cst = SYNTAX_CST.replace(
            "pub fn flag_generated() int { return 8 }",
            "pub fn flag_generated() int { return 16 }",
        );
        let swapped_fstr = SYNTAX_FSTR.replace(
            "pub fn format_text_flag() int { return 16 }",
            "pub fn format_text_flag() int { return 8 }",
        );
        assert_ne!(swapped_cst, SYNTAX_CST);
        assert_ne!(swapped_fstr, SYNTAX_FSTR);
        let proj_driver = r#"use app.paged.paged_get
use app.paged.paged_new
use app.paged.paged_push
use app.syntax_cst.flag_generated
use app.syntax_fstr.format_text_flag
use app.syntax_fstr.project_format_text
use std.conv.from_int

fn main() Str {
    var decls = paged_new()
    paged_push(decls, 0); paged_push(decls, 0); paged_push(decls, 0)
    var nodes = paged_new()
    paged_push(nodes, 0); paged_push(nodes, 0); paged_push(nodes, 1); paged_push(nodes, 0)
    paged_push(nodes, 0); paged_push(nodes, 0); paged_push(nodes, 0); paged_push(nodes, 1)
    var caps = paged_new()
    paged_push(caps, 0); paged_push(caps, 2); paged_push(caps, 6)
    project_format_text(nodes, decls, caps)
    return "GEN=" + from_int(flag_generated()) + " FMT=" + from_int(format_text_flag()) + " NODE_FLAG=" + from_int(paged_get(nodes, 6))
}"#;
        let proj_files = vec![
            ("paged.at".to_string(), PAGED_SOURCE.to_string()),
            ("syntax_program.at".to_string(), SYNTAX_PROGRAM.to_string()),
            ("syntax_cst.at".to_string(), swapped_cst),
            ("syntax_fstr.at".to_string(), swapped_fstr),
            ("main.at".to_string(), proj_driver.to_string()),
        ];
        let proj_out =
            run_av_auto("v03-swap-flags-proj", &proj_files).expect("swapped project_format_text");
        assert_eq!(proj_out, "GEN=16 FMT=8 NODE_FLAG=8");
        assert_ne!(proj_out, "GEN=8 FMT=16 NODE_FLAG=16");
    });
}
