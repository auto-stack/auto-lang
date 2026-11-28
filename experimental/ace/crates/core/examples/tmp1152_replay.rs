// PLAN-1152 T-01 probe (temporary, not for commit): replay the gallery-index
// unit dump through the AGE package front and print every diagnostic.
//
// Usage: cargo run -p ace-core --example tmp1152_replay -- <units-dir>
//   <units-dir> holds NNN-name.at / NNN-name.id.txt / NNN-name.provider.txt
//   plus entry.txt ("pkg::mod|Alias|ncaps").

use ace_core::source::age_component::ComponentScenario;
use ace_core::source::age_h0::LegacyWidgetAlias;
use ace_core::source::age_package::compile_age_package_with_scenario;
use ace_core::source::packages::PackageModuleInput;
use std::fs;
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).expect("units dir"));
    let entry_line = fs::read_to_string(dir.join("entry.txt")).expect("entry.txt");
    let mut parts = entry_line.trim().split('|');
    let entry = parts.next().expect("entry key").to_string();
    let alias = match parts.next() {
        Some("Accept") => LegacyWidgetAlias::Accept,
        other => panic!("unsupported alias {other:?}"),
    };
    let n_caps: usize = parts.next().expect("cap count").parse().unwrap();
    assert!(n_caps == 1, "probe assumes the single packages capability");
    let caps = vec!["ac.source.modules.packages/v1".to_string()];

    let mut inputs = Vec::new();
    for name in fs::read_dir(&dir).expect("read units dir") {
        let path = name.expect("dir entry").path();
        if path.extension().is_some_and(|e| e == "at") {
            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            let id = fs::read_to_string(dir.join(format!("{stem}.id.txt")))
                .expect("id file")
                .trim()
                .to_string();
            let provider_line =
                fs::read_to_string(dir.join(format!("{stem}.provider.txt"))).expect("provider");
            let mut p = provider_line.trim().split('|');
            let _kind = p.next();
            let package = p.next().expect("package").to_string();
            let version = p.next().expect("version").to_string();
            inputs.push(PackageModuleInput {
                package,
                version,
                id,
                source: fs::read_to_string(&path).expect("unit source"),
                provider: None,
            });
        }
    }
    inputs.sort_by(|a, b| a.id.cmp(&b.id));
    println!("{} units, entry {entry}", inputs.len());

    match compile_age_package_with_scenario(
        &inputs,
        &entry,
        alias,
        &caps,
        &ComponentScenario { instances: 0, ops: Vec::new() },
    ) {
        Ok(compiled) => {
            println!("OK: widget_refs={}", compiled.widget_refs.len());
        }
        Err(diags) => {
            println!("{} diagnostics:", diags.len());
            for d in &diags {
                println!("[{}] {}", d.code, d.message);
            }
            std::process::exit(1);
        }
    }
}
