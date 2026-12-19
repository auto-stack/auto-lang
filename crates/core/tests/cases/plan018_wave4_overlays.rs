//! PLAN-018 Wave 4 conformance tests:
//! verifies live `auto-config.at` overlay extraction, `auto-age.at` and
//! `auto-ui-component.at` overlay compilation against `auto-source.at`,
//! `config-document` / `age-h0` / `age-component` projection parity, and
//! Wave 4 generated bundle rules + shadow-diff negative controls.

use ace_core::source::age_component::project_component_candidates;
use ace_core::source::age_h0::{compile_age_h0, LegacyWidgetAlias};
use ace_core::source::config_document::parse_config_document;

const AUTO_SOURCE_GRAMMAR: &str =
    include_str!("../../../../grammars/auto-source.at");
const AUTO_CONFIG_OVERLAY: &str =
    include_str!("../../../../grammars/overlays/auto-config.at");
const AUTO_AGE_OVERLAY: &str =
    include_str!("../../../../grammars/overlays/auto-age.at");
const AUTO_UI_COMPONENT_OVERLAY: &str =
    include_str!("../../../../grammars/overlays/auto-ui-component.at");

#[test]
fn p018_w4_all_three_domain_overlays_compile_cleanly() {
    let cfg = ace_syntax_grammar::compile_profile_overlay(
        AUTO_SOURCE_GRAMMAR,
        Some("config-document"),
        &[AUTO_CONFIG_OVERLAY],
    )
    .expect("auto-config.at overlay must compile cleanly");
    assert!(cfg.rules.iter().any(|r| r.name == "cfg-document-item"));
    assert!(cfg.rules.iter().any(|r| r.name == "cfg-document-slot"));

    let age = ace_syntax_grammar::compile_profile_overlay(
        AUTO_SOURCE_GRAMMAR,
        Some("age-h0"),
        &[AUTO_AGE_OVERLAY],
    )
    .expect("auto-age.at overlay must compile cleanly");
    assert!(age.rules.iter().any(|r| r.name == "age-node-item"));
    assert!(age.rules.iter().any(|r| r.name == "age-overlay-meta"));

    let ui = ace_syntax_grammar::compile_profile_overlay(
        AUTO_SOURCE_GRAMMAR,
        Some("age-component"),
        &[AUTO_UI_COMPONENT_OVERLAY],
    )
    .expect("auto-ui-component.at overlay must compile cleanly");
    assert!(ui.rules.iter().any(|r| r.name == "age-node-c-item"));
    assert!(ui.rules.iter().any(|r| r.name == "age-store-item"));
    assert!(ui.rules.iter().any(|r| r.name == "ui-component-overlay-meta"));
}

#[test]
fn p018_w4_config_document_live_overlay_and_errors() {
    let src = concat!(
        "name: \"demo\"\n",
        "dep bps {\n",
        "    path: \"../core\"\n",
        "}\n",
        "var debug = true\n",
        "if debug == true { mode: \"dev\" }\n",
        "for d in ([\"a\", \"b\"]) { entry: d }\n",
    );
    let doc = parse_config_document(src)
        .expect("config-document must parse through auto-config.at overlay");
    assert_eq!(doc.lines.len(), 5, "got {} lines", doc.lines.len());
    assert!(!doc.grammar_id.is_empty());

    // Empty config document must reject with exact structure diagnostic.
    let err = parse_config_document("   \n")
        .expect_err("empty config document must reject");
    assert_eq!(err[0].code, "source.config-document/empty");
}

#[test]
fn p018_w4_age_h0_and_component_overlay_projection() {
    let h0 = "node Hello {\n    view {\n        text \"hi\" {}\n    }\n}\n";
    let compiled = compile_age_h0(h0, "app", LegacyWidgetAlias::Reject, &[])
        .expect("age-h0 node must compile cleanly");
    assert!(!compiled.description.grammar_id.is_empty());

    let comp = concat!(
        "node Counter {\n",
        "    model {\n",
        "        count int = 0\n",
        "    }\n",
        "    view {\n",
        "        text count {}\n",
        "    }\n",
        "}\n",
    );
    let nodes = project_component_candidates(comp)
        .expect("age-component node must project cleanly");
    assert_eq!(nodes.len(), 1);
}

#[cfg(any(feature = "autoparser-frontend", feature = "autoparser-shadow-diff"))]
#[test]
fn p018_w4_generated_bundle_rules_and_negative_controls() {
    assert_eq!(ace_frontend_autoparser::WAVE4_CONFIG_HOST_DIAG_RULES.len(), 8);
    assert_eq!(ace_frontend_autoparser::WAVE4_AGE_HOST_DIAG_RULES.len(), 3);
    assert_eq!(ace_frontend_autoparser::WAVE4_UI_COMPONENT_HOST_DIAG_RULES.len(), 6);
    assert_eq!(ace_frontend_autoparser::WAVE4_CONFIG_GRAMMAR_ID.len(), 64);
    assert_eq!(ace_frontend_autoparser::WAVE4_AGE_GRAMMAR_ID.len(), 64);
    assert_eq!(ace_frontend_autoparser::WAVE4_UI_COMPONENT_GRAMMAR_ID.len(), 64);
    assert_eq!(ace_frontend_autoparser::WAVE4_CONFIG_SOURCE_HASH.len(), 64);
    assert_eq!(ace_frontend_autoparser::WAVE4_AGE_SOURCE_HASH.len(), 64);
    assert_eq!(ace_frontend_autoparser::WAVE4_UI_COMPONENT_SOURCE_HASH.len(), 64);

    assert_eq!(
        ace_frontend_autoparser::shadow_diff::compare_wave4_u32_vec("ctl", &[1, 2], &[2, 1])
            .unwrap_err()
            .wave,
        "wave4"
    );
    assert_eq!(
        ace_frontend_autoparser::shadow_diff::compare_wave4_kind_tag("ctl", "Pair(1)", "Node(1)")
            .unwrap_err()
            .field,
        "kind_tag"
    );
}
