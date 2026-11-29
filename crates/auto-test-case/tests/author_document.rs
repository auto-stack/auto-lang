//! PLAN-1002 document-style authoring decode battery (V-01): the committed
//! four-case pilot decodes to the exact legacy identities (ids, recipes,
//! check order, byte-identical sources and goldens), new-writing defaults
//! are computable, and every malformed shape is a LOCATED error.

use std::path::Path;

use auto_test_case::admission::Limits;
use auto_test_case::author::{decode_document, is_document_case, AuthorError};
use auto_test_case::contract::{Adapter, Completion, EntryMode, PayloadSpec, Stage};
use auto_test_case::discovery::{load_suite, CaseFileFormat};
use auto_test_case::document::CaseDocument;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn corpus(rel: &str) -> Vec<u8> {
    std::fs::read(Path::new(ROOT).join("../auto-lang/test/cases").join(rel))
        .expect("repo corpus file present")
}

fn pilot_doc() -> CaseDocument {
    CaseDocument::parse(&corpus("ace-m2/document-pilot-1002/pilot.case.ad")).unwrap()
}

fn decode(src: &str, rel: &str) -> Result<Vec<auto_test_case::author::AuthorCase>, AuthorError> {
    let doc = CaseDocument::parse(src.as_bytes()).unwrap();
    decode_document(&doc, rel, &Limits::defaults())
}

const AUTO_SECTION: &str = "### Auto\n\n```auto\nfn main() int { return 1 }\n```\n";

fn case_doc(body: &str) -> String {
    format!("## Case: a\n\n{AUTO_SECTION}{body}")
}

#[test]
fn pilot_decodes_four_cases_seven_checks_with_legacy_identities() {
    let doc = pilot_doc();
    assert!(is_document_case(&doc));
    let cases = decode_document(
        &doc,
        "ace-m2/document-pilot-1002/pilot.case.ad",
        &Limits::defaults(),
    )
    .unwrap();
    assert_eq!(cases.len(), 4);

    let ids: Vec<&str> = cases.iter().map(|c| c.spec.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "ace.m1.b01",
            "ace.m1.o03",
            "ace.m1.ia920.b18",
            "ace.m1.ia920.nb18"
        ]
    );

    // B01: file tags + case tags merge in order, links survive.
    let b01 = &cases[0];
    assert_eq!(b01.spec.tags, vec!["ace-m1", "four-path", "scalar"]);
    assert_eq!(b01.spec.links, vec!["PLAN-852"]);
    assert_eq!(b01.spec.source.path, "main.at");
    assert_eq!(
        b01.spec.source.payload,
        PayloadSpec::Text(String::from_utf8(corpus("ace-m1/src/B01.at").to_vec()).unwrap()),
        "inline source bytes must equal the old src/B01.at"
    );

    // B01 checks keep the legacy order and wiring.
    let checks: Vec<(&str, Adapter)> = b01
        .spec
        .checks
        .iter()
        .map(|c| (c.id.as_str(), c.adapter))
        .collect();
    assert_eq!(
        checks,
        vec![
            ("ac-native", Adapter::Probe),
            ("av", Adapter::Probe),
            ("autovm", Adapter::Avm),
            ("a2r-snapshot", Adapter::A2r),
        ]
    );
    let ac = &b01.spec.checks[0];
    assert_eq!(
        ac.options.probe_recipe.as_deref(),
        Some("ac/mir-native-scalar-v1")
    );
    assert_eq!(ac.options.probe_mn.as_ref().unwrap().entry, "d_main");
    assert_eq!(ac.expect.exit, Some(14));
    let av = &b01.spec.checks[1];
    assert_eq!(
        av.options.probe_recipe.as_deref(),
        Some("ac-av/core-run-v1")
    );
    assert_eq!(av.options.probe_av.as_ref().unwrap().entry, "d_main");
    assert_eq!(av.expect.exit, Some(14));
    // module-name rides ONLY the a2r emit check.
    assert!(b01.spec.checks[0].options.module_name.is_none());
    assert!(b01.spec.checks[1].options.module_name.is_none());
    assert!(b01.spec.checks[2].options.module_name.is_none());
    assert_eq!(
        b01.spec.checks[3].options.module_name.as_deref(),
        Some("m1_b01")
    );
    // VM result text is exactly "14" (final-newline stripped).
    assert_eq!(
        b01.spec.checks[2].expect.result.as_ref().unwrap().text,
        "14"
    );
    // Inline golden bytes equal the old oracle file byte-for-byte.
    let golden = &b01.spec.checks[3].expect.artifacts[0];
    assert_eq!(golden.path, "m1_b01.rs");
    match &golden.payload {
        auto_test_case::contract::ArtifactPayload::Inline {
            bytes, open_line, ..
        } => {
            assert_eq!(bytes, &corpus("ace-m1/oracle/m1_b01.rs"));
            assert!(*open_line > 0, "golden carries its fence origin");
        }
        other => panic!("document golden must be inline, got {:?}", other),
    }

    // O03: one console probe, dual streams, exact UTF-8 bytes.
    let o03 = &cases[1];
    assert_eq!(o03.spec.checks.len(), 1);
    let console = &o03.spec.checks[0];
    assert_eq!(console.id, "av-console");
    assert_eq!(
        console.options.probe_recipe.as_deref(),
        Some("ac-av/console-run-v1")
    );
    let avb = console.options.probe_av.as_ref().unwrap();
    assert_eq!(avb.entry, "d_main");
    assert_eq!(avb.caps, vec!["console.stdout", "console.stderr"]);
    assert_eq!(console.expect.exit, Some(0));
    assert_eq!(
        console.expect.stdout.as_ref().unwrap().text.as_bytes(),
        "你好\n\n".as_bytes()
    );
    assert_eq!(
        console.expect.stderr.as_ref().unwrap().text.as_bytes(),
        "é\n".as_bytes()
    );
    assert_eq!(
        o03.spec.source.payload,
        PayloadSpec::Text(
            String::from_utf8(corpus("ace-m1/console-863/src/O03.at").to_vec()).unwrap()
        )
    );

    // B18: staged typed diagnostic; NB18: success result 2.
    let b18 = &cases[2];
    assert_eq!(b18.spec.checks.len(), 1);
    match &b18.spec.checks[0].expect.completion {
        Completion::Error { stage, code, .. } => {
            assert_eq!(*stage, Stage::Type);
            assert_eq!(code.as_deref(), Some("auto_name_E0203"));
        }
        other => panic!("B18 must be a typed error, got {:?}", other),
    }
    let nb18 = &cases[3];
    assert_eq!(
        nb18.spec.checks[0].expect.result.as_ref().unwrap().text,
        "2"
    );
    assert_eq!(
        nb18.spec.source.payload,
        PayloadSpec::Text(String::from_utf8(corpus("ace-m1/src/NB18.at").to_vec()).unwrap())
    );

    // Document spans: per-check section positions exist and are ascending.
    for c in &cases {
        assert!(c.heading_line >= 1);
        assert_eq!(c.check_spans.len(), c.spec.checks.len());
        let mut lines: Vec<usize> = c.check_spans.iter().map(|s| s.section_line).collect();
        lines.dedup();
        assert!(
            lines.windows(2).all(|w| w[0] < w[1]),
            "section lines ascend"
        );
    }
}

#[test]
fn pilot_loads_through_the_suite_pipeline() {
    let suite =
        Path::new(ROOT).join("../auto-lang/test/cases/ace-m2/document-pilot-1002/pilot.suite.ad");
    let loaded = load_suite(&suite, &Limits::defaults()).unwrap();
    assert!(loaded.errors.is_empty());
    assert_eq!(loaded.cases.len(), 1);
    assert_eq!(loaded.cases[0].format, CaseFileFormat::Document);
    assert_eq!(loaded.cases[0].specs.len(), 4);
    assert_eq!(loaded.cases[0].doc_spans.len(), 4);
    let total_checks: usize = loaded.cases.iter().map(|c| c.specs.len()).sum::<usize>();
    assert_eq!(total_checks, 4);
    let checks: usize = loaded
        .cases
        .iter()
        .flat_map(|c| c.specs.iter().map(|s| s.checks.len()))
        .sum();
    assert_eq!(checks, 7, "the pilot is exactly 4 cases / 7 checks");
}

#[test]
fn hello_defaults_without_any_pairs() {
    let src = concat!(
        "## Case: hello\n",
        "\n",
        "### Auto\n",
        "\n",
        "```auto\n",
        "print(\"hello, world!\")\n",
        "```\n",
        "\n",
        "### Rust\n",
        "\n",
        "```rust\n",
        "// Auto-generated by a2r transpiler\n",
        "\n",
        "fn main() {\n",
        "    println!(\"hello, world!\");\n",
        "}\n",
        "```\n",
    );
    let cases = decode(src, "basics/printing.case.ad").unwrap();
    assert_eq!(cases.len(), 1);
    let spec = &cases[0].spec;
    assert_eq!(
        spec.id, "basics/printing#hello",
        "default ID is rel-path#key"
    );
    assert_eq!(spec.source.path, "hello.at", "default virtual source name");
    assert!(spec.tags.is_empty() && spec.links.is_empty());
    assert_eq!(spec.checks.len(), 1);
    assert_eq!(spec.checks[0].id, "rust", "default Rust check id");
    assert!(spec.checks[0].options.module_name.is_none());
    let art = &spec.checks[0].expect.artifacts[0];
    assert_eq!(art.path, "hello.rs", "default single-artifact logical name");
}

#[test]
fn located_rejection_battery() {
    // Case-sensitive heading vocabulary.
    let lower = "## Case: a\n\n### auto\n\n```auto\nx\n```\n";
    assert!(
        decode(lower, "x.case.ad").is_err(),
        "### auto (lowercase) is unknown"
    );
    // Unwired target vocabulary is a located error, never a skip.
    let e = decode(&case_doc("\n### VM\n\n```text\n1\n```\n"), "x.case.ad").unwrap_err();
    assert!(e.message.contains("未在本批接通"), "{e:?}");
    // Wrong fence language under Rust.
    let c_fence = case_doc("\n### Rust\n\n```c\nint main() {}\n```\n");
    assert!(
        decode(&c_fence, "x.case.ad").is_err(),
        "c fence under Rust is rejected"
    );
    // Duplicate case key.
    let dup = format!("## Case: a\n\n{AUTO_SECTION}\n## Case: a\n\n{AUTO_SECTION}");
    assert!(decode(&dup, "x.case.ad").is_err(), "duplicate key rejected");
    // Duplicate check id.
    let dupcheck = case_doc(
        "\n### Probe p\nrecipe: \"ac-av/core-run-v1\"\nentry: \"d_main\"\n\n### Probe p\nrecipe: \"ac-av/core-run-v1\"\nentry: \"d_main\"\n",
    );
    assert!(
        decode(&dupcheck, "x.case.ad").is_err(),
        "duplicate Probe id rejected"
    );
    // Success and failure on one VM action.
    let conflict = case_doc(
        "\n### VM result\n\n```text\n1\n```\n\n### VM diagnostic\nstage: \"type\"\ncode: \"c1\"\n",
    );
    assert!(
        decode(&conflict, "x.case.ad").is_err(),
        "success+failure conflict"
    );
    // Missing stage.
    let nostage = case_doc("\n### VM diagnostic\ncode: \"c1\"\n");
    assert!(decode(&nostage, "x.case.ad").is_err(), "stage required");
    // Unknown attribute key.
    let badattr = format!("## Case: a\nadaptor: \"x\"\n\n{AUTO_SECTION}");
    assert!(
        decode(&badattr, "x.case.ad").is_err(),
        "unknown case attribute"
    );
    // Attributes after prose are not silently swallowed.
    let afterprose = format!("## Case: a\n\nintro line\n\nid: \"x.y\"\n\n{AUTO_SECTION}");
    assert!(
        decode(&afterprose, "x.case.ad").is_err(),
        "attrs after prose rejected"
    );
    // PLAN-1078 (user ruling): the console family defaults an OMITTED
    // stdout/stderr to a zero-byte expectation at load time — omission is
    // no longer an error (explicit streams still compare as written).
    let nostream =
        case_doc("\n### Probe c\nrecipe: \"ac-av/console-run-v1\"\nentry: \"d_main\"\nexit: 0\n");
    let cases = decode(&nostream, "x.case.ad").expect("omitted streams default to zero bytes");
    let check = &cases[0].spec.checks[0];
    assert_eq!(check.expect.stdout.as_ref().unwrap().text, "");
    assert_eq!(check.expect.stderr.as_ref().unwrap().text, "");
    // Console entry must be d_main.
    let badentry = case_doc(
        "\n### Probe c\nrecipe: \"ac-av/console-run-v1\"\nentry: \"main\"\nexit: 0\n\n#### stdout\n\n```text\n1\n```\n\n#### stderr\n\n```text\n```\n",
    );
    assert!(
        decode(&badentry, "x.case.ad").is_err(),
        "console entry is d_main"
    );
    // Unregistered recipe is a located error (PLAN-1062 T-04: every
    // REGISTERED_PROBE_RECIPES id — e.g. resident-run-v1 — is authorable;
    // only ids outside the registry are rejected).
    let recipe = case_doc("\n### Probe r\nrecipe: \"ac-av/resident-run-v99\"\nentry: \"d_main\"\n");
    let e = decode(&recipe, "x.case.ad").unwrap_err();
    assert!(e.message.contains("未注册"), "{e:?}");
    let registered =
        case_doc("\n### Probe r\nrecipe: \"ac-av/resident-run-v1\"\nentry: \"d_main\"\n");
    assert!(
        decode(&registered, "x.case.ad").is_ok(),
        "registered recipes are authorable since T-04"
    );
    // Empty Auto section (no fence) is rejected.
    let nofence = "## Case: a\n\n### Auto\n";
    assert!(decode(nofence, "x.case.ad").is_err(), "Auto needs a fence");
    // PLAN-1062 T-15: a fence-less Rust section is the legacy smoke face
    // (success, no golden) — it must decode now.
    let bare = case_doc("
### Rust
check-id: \"rust\"
");
    assert!(decode(&bare, "x.case.ad").is_ok(), "Rust smoke face decodes");
}
#[test]
fn final_newline_and_empty_stream_rules() {
    // Empty stream fence = zero bytes; console success may ride exit only.
    let doc = case_doc(
        "\n### Probe c\nrecipe: \"ac-av/console-run-v1\"\nentry: \"d_main\"\nexit: 0\n\n#### stdout\n\n```text\n```\n\n#### stderr\n\n```text\n```\n",
    );
    let cases = decode(&doc, "x.case.ad").unwrap();
    let p = &cases[0].spec.checks[0];
    assert_eq!(p.expect.stdout.as_ref().unwrap().text, "");
    assert_eq!(p.expect.stderr.as_ref().unwrap().text, "");
    // final-newline: false removes exactly one logical newline.
    let vm = case_doc("\n### VM result\nfinal-newline: false\n\n```text\n14\n```\n");
    let cases = decode(&vm, "x.case.ad").unwrap();
    assert_eq!(
        cases[0].spec.checks[0].expect.result.as_ref().unwrap().text,
        "14"
    );
    let vm_keep = case_doc("\n### VM result\n\n```text\n14\n```\n");
    let cases = decode(&vm_keep, "x.case.ad").unwrap();
    assert_eq!(
        cases[0].spec.checks[0].expect.result.as_ref().unwrap().text,
        "14\n"
    );
}

#[test]
fn mixed_format_file_is_rejected_at_discovery() {
    let root = std::env::temp_dir().join(format!("atc-mixed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("s.suite.ad"),
        "# s\n\n```test-suite\nsuite { schema: \"autolang.suite/1\", id: \"s\", include: [\"m.case.ad\"] }\n```\n",
    )
    .unwrap();
    std::fs::write(
        root.join("m.case.ad"),
        concat!(
            "## Case: a\n",
            "\n### Auto\n",
            "\n```auto\n",
            "1\n",
            "```\n",
            "\n### VM result\n",
            "\n```text\n1\n```\n",
            "\n```test-case\n",
            "case { schema: \"autolang.case/1\", id: \"old.x\", source: { text: \"1\", syntax: \"auto\", path: \"m.at\" }, checks: [{ id: \"vm\", adapter: \"avm\", action: \"run\", expect: { completion: \"success\" } }] }\n",
            "```\n"
        ),
    )
    .unwrap();
    let err = load_suite(&root.join("s.suite.ad"), &Limits::defaults())
        .expect_err("mixed formats reject the whole load");
    assert!(err.detail.contains("mixed formats"), "{:?}", err);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn legacy_files_without_any_entry_still_report_clearly() {
    let root = std::env::temp_dir().join(format!("atc-empty-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("s.suite.ad"),
        "# s\n\n```test-suite\nsuite { schema: \"autolang.suite/1\", id: \"s\", include: [\"n.case.ad\"] }\n```\n",
    )
    .unwrap();
    std::fs::write(root.join("n.case.ad"), "# nothing here\nprose only\n").unwrap();
    let err = load_suite(&root.join("s.suite.ad"), &Limits::defaults())
        .expect_err("zero discovered cases is a hard load error");
    assert!(
        err.detail
            .contains("no `test-case` fence and no `## Case:` heading"),
        "{:?}",
        err
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn heading_shaped_payload_lines_are_payload() {
    // Fences containing heading/attr-shaped lines must not confuse the walk.
    let doc = concat!(
        "## Case: a\n",
        "\n### Auto\n",
        "\n````auto\n",
        "## not a case\n",
        "### not a section\n",
        "tags: [\"x\"]\n",
        "````\n",
        "\n### VM result\n",
        "\n```text\n1\n```\n",
    );
    let cases = decode(doc, "x.case.ad").unwrap();
    assert_eq!(cases.len(), 1);
    assert!(cases[0].spec.tags.is_empty(), "payload attr line is data");
}

#[test]
fn crlf_documents_normalize_to_logical_lf_payloads() {
    let doc = "## Case: a\r\n\r\n### Auto\r\n\r\n```auto\r\nfn main() int { return 1 }\r\n```\r\n\r\n### VM result\r\n\r\n```text\r\n7\r\n```\r\n";
    let cases = decode(doc, "x.case.ad").unwrap();
    assert_eq!(
        cases[0].spec.source.payload,
        PayloadSpec::Text("fn main() int { return 1 }\n".to_string()),
        "CRLF source normalizes to logical LF"
    );
    assert_eq!(
        cases[0].spec.checks[0].expect.result.as_ref().unwrap().text,
        "7\n",
        "default keeps the final logical newline"
    );
}

#[test]
fn entry_mode_script_and_non_inheritance() {
    let doc = concat!(
        "## Case: script-top\n",
        "id: \"t.script\"\n",
        "entry-mode: \"script\"\n",
        "\n### Auto\n\n```auto\nlet x int = 1\nx = 2\n```\n",
        "\n### VM diagnostic\nstage: \"type\"\ncode: \"auto_name_E0203\"\n",
        "\n## Case: default-program\n",
        "id: \"t.prog\"\n",
        "\n### Auto\n\n```auto\nfn main() int { return 2 }\n```\n",
        "\n### VM result\nfinal-newline: false\n\n```text\n2\n```\n",
    );
    let cases = decode(doc, "x.case.ad").unwrap();
    assert_eq!(cases[0].spec.entry, EntryMode::Script);
    assert_eq!(
        cases[1].spec.entry,
        EntryMode::Program,
        "entry-mode never inherits across cases"
    );
}

#[test]
fn console_probe_channel_and_error_stage_code_rules() {
    let doc = concat!(
        "## Case: unit-entry\n",
        "id: \"c.o07\"\n",
        "\n### Auto\n\n```auto\nfn main() { print(7) }\n```\n",
        "\n### Probe av-console\n",
        "recipe: \"ac-av/console-run-v1\"\n",
        "entry: \"d_main\"\n",
        "caps: [\"console.stdout\", \"console.stderr\"]\n",
        "channel: \"unit\"\n",
        "\n#### stdout\n\n```text\n7\n```\n",
        "\n#### stderr\n\n```text\nunit\n```\n",
        "\n## Case: script-value\n",
        "id: \"c.o08\"\n",
        "\n### Auto\n\n```auto\nprint(1)\n```\n",
        "\n### Probe av-console\n",
        "recipe: \"ac-av/console-run-v1\"\n",
        "entry: \"d_main\"\n",
        "caps: [\"console.stdout\", \"console.stderr\"]\n",
        "channel: \"value\"\n",
        "exit: 42\n",
        "\n#### stdout\n\n```text\n1\n```\n",
        "\n#### stderr\n\n```text\n2\n```\n",
        "\n## Case: trap-error\n",
        "id: \"c.o10\"\n",
        "\n### Auto\n\n```auto\nfn main() int { return 1 / 0 }\n```\n",
        "\n### Probe av-console\n",
        "recipe: \"ac-av/console-run-v1\"\n",
        "entry: \"d_main\"\n",
        "caps: [\"console.stdout\", \"console.stderr\"]\n",
        "stage: \"run\"\n",
        "code: \"av.trap.div-by-zero\"\n",
        "\n#### stdout\n\n```text\n```\n",
        "\n#### stderr\n\n```text\n```\n",
    );
    let cases = decode(doc, "c.case.ad").unwrap();
    assert_eq!(
        cases[0].spec.checks[0].expect.av_channel.as_deref(),
        Some("unit")
    );
    assert_eq!(cases[0].spec.checks[0].expect.exit, None);
    assert_eq!(
        cases[0].spec.checks[0].expect.completion,
        Completion::Success
    );

    assert_eq!(
        cases[1].spec.checks[0].expect.av_channel.as_deref(),
        Some("value")
    );
    assert_eq!(cases[1].spec.checks[0].expect.exit, Some(42));

    assert_eq!(
        cases[2].spec.checks[0].expect.completion,
        Completion::Error {
            stage: Stage::Run,
            code: Some("av.trap.div-by-zero".into()),
            message: None,
        }
    );
    assert_eq!(cases[2].spec.checks[0].expect.av_channel, None);
    assert_eq!(cases[2].spec.checks[0].expect.exit, None);
}

#[test]
fn author_rejects_invalid_entry_mode_channel_and_stage_code_combos() {
    // PLAN-1062 T-05: program/script/expression/module are all legal entry
    // modes now; only unknown values are rejected.
    let bad_entry = concat!(
        "## Case: bad\n",
        "entry-mode: \"wat\"\n",
        "\n### Auto\n\n```auto\n1\n```\n",
        "\n### VM result\n\n```text\n1\n```\n",
    );
    assert_eq!(decode(bad_entry, "e.case.ad").unwrap_err().line, 2);
    for mode in ["program", "script", "expression", "module"] {
        let doc = concat!(
            "## Case: ok\n",
            "entry-mode: \"REPLACED\"\n",
            "\n### Auto\n\n```auto\n1\n```\n",
            "\n### VM result\n\n```text\n1\n```\n",
        )
        .replace("REPLACED", mode);
        assert!(decode(&doc, "e.case.ad").is_ok(), "entry-mode {mode} decodes");
    }

    let unit_plus_exit = case_doc(
        "\n### Probe av-console\nrecipe: \"ac-av/console-run-v1\"\nentry: \"d_main\"\nchannel: \"unit\"\nexit: 0\n\n#### stdout\n\n```text\n```\n\n#### stderr\n\n```text\n```\n",
    );
    assert!(decode(&unit_plus_exit, "e.case.ad").is_err());

    let bogus_channel = case_doc(
        "\n### Probe av-console\nrecipe: \"ac-av/console-run-v1\"\nentry: \"d_main\"\nchannel: \"bogus\"\nexit: 0\n\n#### stdout\n\n```text\n```\n\n#### stderr\n\n```text\n```\n",
    );
    assert!(decode(&bogus_channel, "e.case.ad").is_err());

    let err_plus_exit = case_doc(
        "\n### Probe av-console\nrecipe: \"ac-av/console-run-v1\"\nentry: \"d_main\"\nstage: \"run\"\ncode: \"av.trap.div-by-zero\"\nexit: 0\n\n#### stdout\n\n```text\n```\n\n#### stderr\n\n```text\n```\n",
    );
    assert!(decode(&err_plus_exit, "e.case.ad").is_err());

    let err_plus_channel = case_doc(
        "\n### Probe av-console\nrecipe: \"ac-av/console-run-v1\"\nentry: \"d_main\"\nstage: \"parse\"\ncode: \"host.unauthorized\"\nchannel: \"value\"\n\n#### stdout\n\n```text\n```\n\n#### stderr\n\n```text\n```\n",
    );
    assert!(decode(&err_plus_channel, "e.case.ad").is_err());

    let stage_without_code = case_doc(
        "\n### Probe av-console\nrecipe: \"ac-av/console-run-v1\"\nentry: \"d_main\"\nstage: \"resolve\"\n\n#### stdout\n\n```text\n```\n\n#### stderr\n\n```text\n```\n",
    );
    assert!(decode(&stage_without_code, "e.case.ad").is_err());

    let code_without_stage = case_doc(
        "\n### Probe av-console\nrecipe: \"ac-av/console-run-v1\"\nentry: \"d_main\"\ncode: \"source.console-argument\"\n\n#### stdout\n\n```text\n```\n\n#### stderr\n\n```text\n```\n",
    );
    assert!(decode(&code_without_stage, "e.case.ad").is_err());

    // PLAN-1062 T-05: the value/unit result channel is legal on av recipes
    // generally (7 P1 pairs use it on core-run-v1); non-av families reject.
    let av_channel = case_doc(
        "\n### Probe av\nrecipe: \"ac-av/core-run-v1\"\nentry: \"d_main\"\nchannel: \"value\"\nexit: 1\n",
    );
    assert!(decode(&av_channel, "e.case.ad").is_ok());
    let mn_channel = case_doc(
        "\n### Probe mn\nrecipe: \"ac/mir-native-scalar-v1\"\nentry: \"main\"\nchannel: \"value\"\nexit: 1\n",
    );
    assert!(decode(&mn_channel, "e.case.ad").is_err());
}

// ---------------------------------------------------------------- PLAN-1144 --
// The named check-level skip rides the `#ignore` marker: a backend gap keeps
// its row, its oracle and a traceable issue/owner instead of the AV-phase
// phase skip. Attributes without the marker are a located error (a skip that
// would silently swallow a row nobody asked to skip).

const AC_DIRECT_SECTION: &str = "### Probe ac-direct\n{marker}recipe: \"ac/mir-native-scalar-v1\"\nentry: \"d_main\"\nexit: 3\n";

#[test]
fn named_skip_rides_the_ignore_marker() {
    let doc = case_doc(&AC_DIRECT_SECTION.replace(
        "{marker}",
        "#ignore\nskip-issue: \"D-1144-01\"\nskip-reason: \"verify.no-return-path\"\nskip-owner: \"PLAN-1144\"\n",
    ));
    let cases = decode(&doc, "language/99_test/gap.case.ad").unwrap();
    let skip = cases[0].spec.checks[0]
        .skip
        .as_ref()
        .expect("named skip carried");
    assert_eq!(skip.issue, "D-1144-01");
    assert_eq!(skip.reason, "verify.no-return-path");
    assert_eq!(skip.owner.as_deref(), Some("PLAN-1144"));
    // The oracle is preserved: the skipped row still declares its expectation.
    assert_eq!(cases[0].spec.checks[0].expect.exit, Some(3));
}

#[test]
fn bare_ignore_keeps_the_av_phase_skip() {
    let doc = case_doc(&AC_DIRECT_SECTION.replace("{marker}", "#ignore\n"));
    let cases = decode(&doc, "language/99_test/bare.case.ad").unwrap();
    let skip = cases[0].spec.checks[0].skip.as_ref().expect("phase skip");
    assert_eq!(skip.issue, "AV-ONLY-1078-1096");
}

#[test]
fn skip_attributes_without_the_marker_are_a_located_error() {
    let doc = case_doc(&AC_DIRECT_SECTION.replace(
        "{marker}",
        "skip-issue: \"D-1144-01\"\n",
    ));
    let error = decode(&doc, "language/99_test/bad.case.ad").unwrap_err();
    assert!(
        error.message.contains("#ignore"),
        "located error names the marker: {}",
        error.message
    );
}

#[test]
fn skip_owner_without_issue_is_a_located_error() {
    // PLAN-1144 (review F-07): a named skip must name its gap; a partial
    // declaration would otherwise inherit the AV phase issue silently.
    let doc = case_doc(&AC_DIRECT_SECTION.replace(
        "{marker}",
        "#ignore\nskip-owner: \"PLAN-1144\"\n",
    ));
    let error = decode(&doc, "language/99_test/partial.case.ad").unwrap_err();
    assert!(
        error.message.contains("skip-issue"),
        "located error names the missing attribute: {}",
        error.message
    );
}
