//! PLAN-982（B-CONFIG-I，E7 探针）：**真实 pac.at 语料的 ACE 求值覆盖面**。
//!
//! 不是能力声明：这是把 auto-man 仓的真实配置文档喂给 `AutoConfig` 的显式 ACE
//! 引擎，逐份记录"过/不过 + 首个诊断"，用来决定 E7 的切换面与缺口顺序。
//! 通过 `P982_PAC_CORPUS=<auto-man 仓库根>` 指定语料根；缺省时跳过。

use std::path::{Path, PathBuf};

use auto_host_runtime::ace_config::ConfigEngineChoice;
use auto_lang_ace_host::config::AutoConfig;
use auto_val::Obj;

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().and_then(|n| n.to_str()) == Some("target") {
                continue;
            }
            collect(&p, out);
        } else if p.file_name().and_then(|n| n.to_str()) == Some("pac.at") {
            out.push(p);
        }
    }
}

#[test]
fn p982_pac_corpus_ace_coverage() {
    let Ok(root) = std::env::var("P982_PAC_CORPUS") else {
        eprintln!("P982_PAC_CORPUS not set; corpus probe skipped");
        return;
    };
    let _ = auto_lang_ace_host::install();
    let mut files = Vec::new();
    collect(Path::new(&root), &mut files);
    files.sort();
    if let Ok(one) = std::env::var("P982_PAC_ONE") {
        files.retain(|f| f.display().to_string().contains(&one));
    }
    let legacy_err = auto_host_runtime::ace_config::parse_config_engine("legacy-vm")
        .expect_err("legacy-vm config engine is retired");
    assert!(legacy_err.contains("ace.config/vm-retired"), "{legacy_err}");
    let mut ok = 0usize;
    let mut fail: Vec<(String, String)> = Vec::new();
    for path in &files {
        let Ok(src) = std::fs::read_to_string(path) else {
            continue;
        };
        let rel = path
            .strip_prefix(&root)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| path.display().to_string());
        let normalized = rel.replace('\\', "/");
        let injected = {
            let mut args = Obj::new();
            if normalized.contains("templates/") {
                args.set("name", auto_val::Value::from("probe"));
            }
            args
        };
        match AutoConfig::from_code_with_engine(src.as_str(), &injected, ConfigEngineChoice::AceAv) {
            Ok(_) => ok += 1,
            Err(e) => fail.push((rel, format!("{e}"))),
        }
    }
    eprintln!(
        "pac corpus: {} ok, {} failed, {} total",
        ok,
        fail.len(),
        files.len()
    );
    for (file, err) in fail.iter().take(40) {
        eprintln!("FAIL {file}: {err}");
    }
    assert!(!files.is_empty(), "corpus must not be empty");
    assert!(
        fail.is_empty(),
        "{} corpus documents failed ACE evaluation; first: {:?}",
        fail.len(),
        fail.first()
    );
    assert!(
        ok >= 140,
        "the managed corpus must stay at 140+ passing documents, got {ok}"
    );
}
