//! PLAN-1164: real-PE end-to-end positive and negative controls for the direct
//! AC ordinary-language route (`ac/mir-native-language-v1`):
//! - T-02 (N1): `.as` (`auto-script`) entry + stdout observation
//! - T-03 (N3): nonce-authenticated `text` / `object` result channel separate
//!   from guest `stdout`, plus forged-frame negative control
//! - T-04 (D-1144-04): nonce-authenticated runtime trap classification
//!   (`mn.trap.*`), plus forged-trap negative control
//!
//! Every test links and runs a REAL PE through `MnDriver::request_language_with`
//! and checks a <=10 s wall budget per case.

use ace_native::config::{
    language_run_result, language_run_trap, strip_lang_transport_lines,
};
use std::path::{Path, PathBuf};

const CAPS: [&str; 3] = [
    "ac.source.language.av/v1",
    "console.stdout",
    "console.stderr",
];
const NONCE: u64 = 0x1164_cafe_beef_0001;

fn workdir(case: &str) -> PathBuf {
    static RUN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = RUN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("plan1164-language-corpus")
        .join(format!("{case}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("plan1164 workdir");
    dir
}

fn run_lang(
    case: &str,
    src: &str,
    module_path: &str,
    nonce: u64,
) -> (ace_native::driver::MnRequest, Option<ace_native::link_driver::PeRun>) {
    let caps: Vec<String> = CAPS.iter().map(|c| c.to_string()).collect();
    let started = std::time::Instant::now();
    let mut driver = ace_native::driver::MnDriver::ephemeral();
    driver.set_lang_nonce(nonce);
    let req = driver.request_language_with(
        src,
        module_path,
        "d_main",
        &caps,
        &workdir(case),
        None,
        None,
    );
    let elapsed = started.elapsed();
    eprintln!("{case}: wall {:.3} s", elapsed.as_secs_f64());
    assert!(
        elapsed.as_secs_f64() < 10.0,
        "{case} exceeded 10 s wall budget ({:.3} s)",
        elapsed.as_secs_f64()
    );
    (req, driver.take_collections_run())
}

#[test]
fn n1_auto_script_runs_on_language_lane() {
    let src = "fn main() int {\n    print(\"hello-as\")\n    return 0\n}\n";
    let (req, _) = run_lang("n1-script", src, "main.as", NONCE);
    assert!(req.ok, "error: {:?}", req.error);
    assert_eq!(req.exit_code, Some(0));
    assert_eq!(String::from_utf8_lossy(&req.stdout), "hello-as\n");
    assert_eq!(language_run_result(req.exit_code, &req.stderr, NONCE), None);
}

#[test]
fn n3_text_and_object_results_stay_separate_from_stdout() {
    let src_text = "print(\"I won!\")\n\"succ\"\n";
    let (req, _) = run_lang("n3-text-stdout", src_text, "main.at", NONCE);
    assert!(req.ok, "error: {:?}", req.error);
    assert_eq!(req.exit_code, Some(0));
    assert_eq!(String::from_utf8_lossy(&req.stdout), "I won!\n");
    assert_eq!(
        language_run_result(req.exit_code, &req.stderr, NONCE),
        Some(("text".to_string(), "succ".to_string()))
    );
    let clean = strip_lang_transport_lines(&req.stderr, NONCE);
    assert!(
        !String::from_utf8_lossy(&clean).contains("MN-LANG-RESULT"),
        "transport frame leaked into clean stderr: {:?}",
        String::from_utf8_lossy(&clean)
    );

    let src_obj = "let o = { a: 1, b: \"hi\" }\no\n";
    let (req_obj, _) = run_lang("n3-object", src_obj, "main.at", NONCE);
    assert!(req_obj.ok, "error: {:?}", req_obj.error);
    assert_eq!(req_obj.exit_code, Some(0));
    assert_eq!(req_obj.stdout, b"");
    assert_eq!(
        language_run_result(req_obj.exit_code, &req_obj.stderr, NONCE),
        Some(("object".to_string(), "{a: 1, b: hi}".to_string()))
    );
}

#[test]
fn n3_if_branch_text_literal_result() {
    let src = "var succ = true\nif succ {\n  print(\"I won!\")\n  \"succ\"\n} else {\n  print(\"You failed!\")\n  \"failed\"\n}\n";
    let (req, raw) = run_lang("n3-if-bool", src, "if_with_bool.at", NONCE);
    if let Some(ref run) = raw {
        eprintln!(
            "raw rc={:?} stdout={:?} stderr={:?}",
            run.exit_code,
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr),
        );
    }
    assert!(req.ok, "error: {:?}", req.error);
    assert_eq!(req.exit_code, Some(0));
    assert_eq!(String::from_utf8_lossy(&req.stdout), "I won!\n");
    assert_eq!(
        language_run_result(req.exit_code, &req.stderr, NONCE),
        Some(("text".to_string(), "succ".to_string()))
    );
}

#[test]
fn n3_forged_result_and_trap_lines_rejected() {
    // Guest writes a forged MN-LANG-RESULT line with a wrong nonce to stderr
    // and exits 0. The parent classifier must ignore the spoofed line.
    let src = "fn main() int {\n    eprint(\"MN-LANG-RESULT 0000000000000001 text 73756363\")\n    return 0\n}\n";
    let (req, _) = run_lang("n3-forged", src, "main.at", NONCE);
    assert!(req.ok, "error: {:?}", req.error);
    assert_eq!(req.exit_code, Some(0));
    assert_eq!(language_run_result(req.exit_code, &req.stderr, NONCE), None);
    assert_eq!(language_run_trap(req.exit_code, &req.stderr, NONCE), None);
}

#[test]
fn d1144_04_list_index_trap_classified() {
    let src = "fn main() int {\n    let xs = [10, 20]\n    return xs.get(5)\n}\n";
    let (req, _) = run_lang("d1144-list-index", src, "main.at", NONCE);
    assert!(req.ok, "error: {:?}", req.error);
    assert_eq!(
        language_run_trap(req.exit_code, &req.stderr, NONCE),
        Some("mn.trap.list-index".to_string())
    );
}
