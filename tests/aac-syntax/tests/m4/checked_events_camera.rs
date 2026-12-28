//! PLAN-1526. Exercise the M4CE producer on the original UI scene and
//! distinguish scene-exit words from numeric literals in the same grammar.

use super::{has_line, line, parse_ast_rows, report_lines, span_of, AstRows, CLEAN_STAGES};
use ace_aac_syntax_conformance::{m4_checked_events::compile_entry, scratch};
use ace_core::runtime_contract::sha256_hex;
use std::{fs, process::Command};

// auto-ui@05c8068f511bc04f9109745adcf9a6f2451b6116
// crates/autographics-auto-driver/tests/fixtures/plan169/camera.at
const CAMERA: &str = include_str!("../../fixtures/m4-checked-events/camera.at");

// The separate 2D program also supplies the two one-token controls.
const SCENE_2D: &str = r#"node CameraProbe {
    msg {
        MoveCamera
    }
    model {
        var pose int = 0
    }
    on {
        .MoveCamera -> {
            .pose = .pose + 1
        }
    }
    view {
        button "Move camera" onclick: .MoveCamera
    }
    view-2d {
        shape2d marker {
            kind: "quad"
            position: (0.0, 0.0)
            size: (1.0, 1.0)
        }
    }
}"#;

/// Select the real checked_event_export path used by m4-checked-events.
/// The ordinary dispatch probes in this module do not request that export.
fn check(source: &str) -> (AstRows, Vec<String>) {
    let parsed = parse_ast_rows(source, 0);
    let dir = scratch("m4ce-scene");
    let report = dir.join("report.txt");
    fs::write(dir.join("main.at"), source).unwrap();
    let run = Command::new(compile_entry().expect("prepared Gen1 compiler"))
        .current_dir(&dir)
        .env("AAC1047_PROJECT", &dir)
        .env("AAC1047_PACKAGE", "app")
        .env("AAC1047_INVENTORY", "main")
        .env("AAC1047_TYPED", "1")
        .env("AAC1047_HIR", "events")
        .env("AAC1430_PROBES", "")
        .env("AAC1450_COMPONENT", "CameraProbe")
        .env("AAC1450_INSTANCE", "camera-1")
        .env("AAC1047_OUTPUT", &report)
        .env_remove("AAC1047_INPUT")
        .env_remove("AAC1047_HIR_INPUT")
        .env_remove("AAC1047_FOREIGN_PATH")
        .env_remove("AAC1047_FOREIGN_AUTHORITY")
        .output()
        .expect("run the M4CE producer");
    assert!(
        run.status.success()
            && [&run.stdout, &run.stderr]
                .iter()
                .all(|s| !String::from_utf8_lossy(s).contains("trap:")),
        "{run:?}"
    );
    let block = report_lines(&fs::read_to_string(report).expect("M4CE report"));
    assert_eq!(
        line(&block, "EVENTS|"),
        format!("EVENTS|{}|{}", source.len(), parsed.rows.len())
    );
    (parsed, block)
}

fn assert_export(source: &str) {
    let (parsed, block) = check(source);
    assert!(
        block[1..].starts_with(&CLEAN_STAGES.map(String::from)),
        "{block:?}"
    );
    let row = |kind: &str| {
        let rows = parsed.rows_of(kind);
        assert_eq!(rows.len(), 1, "{kind}: {rows:?}");
        rows[0]
    };
    let node = row("age-node-c-item");
    let variant = row("age-msg-variant");
    let handler = row("age-on-widget-handler");
    let [start, end] = span_of(source, "MoveCamera");
    assert_eq!(
        line(&block, "EVENT-EXPORT\t"),
        format!("EVENT-EXPORT\t1\t0\tm4ce-event/1\tCameraProbe\tcamera-1\t{node}\t1")
    );
    assert_eq!(
        line(&block, "EVENT-NODE\t"),
        format!(
            "EVENT-NODE\tCameraProbe\t{node}\tapp.main\t0\t{}\t{}",
            source.len(),
            source.replace('\n', "\\n")
        )
    );
    assert_eq!(
        line(&block, "EVENT-MSG\t"),
        format!("EVENT-MSG\tCameraProbe\tMoveCamera\t{variant}\tapp.main\t{start}\t{end}\t0\tMoveCamera")
    );
    let (_, _, _, start, end) = parsed.summary[handler as usize];
    let body = source[start as usize..end as usize].replace('\n', "\\n");
    assert_eq!(
        line(&block, "EVENT-HANDLER\t"),
        format!("EVENT-HANDLER\tCameraProbe\tMoveCamera\t{handler}\tage-on-widget-handler\tapp.main\t{start}\t{end}\t0\t{body}")
    );
    for key in ["EVENT-DIAG\t", "EVENT-SLOT\t", "EVENT-PARAM\t"] {
        assert!(!has_line(&block, key), "{block:?}");
    }
}

fn assert_literal_error(source: &str, token: &str) {
    let [start, end] = span_of(source, token);
    let (_, block) = check(source);
    let mut expected = CLEAN_STAGES[..6].to_vec();
    let error = format!("INFER|-29|affix-num {start}..{end} 0 {start}..{end}");
    expected.push(&error);
    // The exact terminal record also forbids an event export or executable.
    assert_eq!(&block[1..], expected.as_slice());
}

#[test]
fn original_plan169_camera_exports_move_camera() {
    assert_eq!(
        sha256_hex(CAMERA.as_bytes()),
        "a565628dd6b12142c6ddd8c62579ec16072020a7682d5b84b4b6cf9145d9dc27"
    );
    assert_eq!(span_of(CAMERA, "3d"), [390, 392]);
    assert_export(CAMERA);
}

#[test]
fn view_2d_exports_move_camera() {
    assert_export(SCENE_2D);
}

#[test]
fn bare_event_requires_a_declared_zero_payload_message_in_an_event_property() {
    for (source, binding) in [
        (
            CAMERA.replace("onclick: .MoveCamera", "onclick: .NotDeclared"),
            "onclick: .NotDeclared",
        ),
        (
            CAMERA
                .replacen("MoveCamera\n", "MoveCamera(int)\n", 1)
                .replace(".MoveCamera ->", ".MoveCamera(delta) ->"),
            "onclick: .MoveCamera",
        ),
        (
            CAMERA.replace("onclick:", "caption:"),
            "caption: .MoveCamera",
        ),
    ] {
        let [key, end] = span_of(&source, binding);
        let start = key as usize + binding.find('.').unwrap();
        let (_, block) = check(&source);
        let mut expected = CLEAN_STAGES[..6].to_vec();
        let error = format!("INFER|-27|leading-dot {start}..{end} 0 {start}..{end}");
        expected.push(&error);
        assert_eq!(&block[1..], expected.as_slice());
    }
}

#[test]
fn ordinary_3d_literal_is_rejected_at_the_operand() {
    assert_literal_error(&SCENE_2D.replace("+ 1", "+ 3d"), "3d");
}

#[test]
fn invalid_2x_suffix_is_rejected_at_the_word() {
    assert_literal_error(&SCENE_2D.replace("view-2d", "view-2x"), "2x");
}
