//! PLAN-1464: Standalone assembly and AV verification for Layer F
//! (`semantic_frontend`) and Layer T (`semantic_tree`) boundaries.
//!
//! Usage:
//! ```text
//! m5-semantic-modules --frontend <aac-assembled-dir> --plain <auto-plain-assembled-dir>
//!     [--scratch <dir>] [--json-out <file>]
//! ```
//!
//! Strictly reopens both assembled directories through the public
//! `m4_profiles::reopen_assembled_profile` entrypoint, extracts Layer F (7
//! modules, 0 external std deps) and Layer T (8 modules + explicit `std.bytes`
//! and `std.text`) purely from the approved in-memory closure, runs fresh AV
//! execution against both hand-written oracles and full 9-module assembly, and
//! verifies disk-level (V-01) and module-level (V-04) negative controls.

#[path = "m5-semantic-modules/fixtures.rs"]
mod fixtures;
#[path = "m5-semantic-modules/harness.rs"]
mod harness;

use std::path::PathBuf;
use std::time::Instant;

use serde_json::json;

const USAGE: &str = "usage: m5-semantic-modules --frontend <absolute-aac-dir> --plain <absolute-auto-plain-dir> [--scratch <absolute-dir>] [--json-out <file>]";

struct CliArgs {
    frontend_dir: PathBuf,
    plain_dir: PathBuf,
    scratch_dir: Option<PathBuf>,
    json_out: Option<PathBuf>,
}

fn parse_args() -> Result<CliArgs, String> {
    let mut frontend_dir: Option<PathBuf> = None;
    let mut plain_dir: Option<PathBuf> = None;
    let mut scratch_dir: Option<PathBuf> = None;
    let mut json_out: Option<PathBuf> = None;
    let mut args = std::env::args_os().skip(1);

    let take_path = |flag: &str,
                     iter: &mut std::iter::Skip<std::env::ArgsOs>,
                     must_abs: bool|
     -> Result<PathBuf, String> {
        let raw = iter
            .next()
            .ok_or_else(|| format!("missing path after `{flag}`; {USAGE}"))?;
        let s = raw
            .into_string()
            .map_err(|_| format!("non-UTF-8 value for `{flag}`; {USAGE}"))?;
        if s.starts_with('-') {
            return Err(format!("expected path after `{flag}`, got `{s}`; {USAGE}"));
        }
        let p = PathBuf::from(s);
        if must_abs && !p.is_absolute() {
            return Err(format!("`{flag}` path must be absolute: {}", p.display()));
        }
        Ok(p)
    };

    while let Some(raw) = args.next() {
        let s = raw
            .into_string()
            .map_err(|_| format!("non-UTF-8 argument; {USAGE}"))?;
        match s.as_str() {
            "--frontend" => {
                if frontend_dir.is_some() {
                    return Err(format!("duplicate `--frontend`; {USAGE}"));
                }
                frontend_dir = Some(take_path("--frontend", &mut args, true)?);
            }
            "--plain" => {
                if plain_dir.is_some() {
                    return Err(format!("duplicate `--plain`; {USAGE}"));
                }
                plain_dir = Some(take_path("--plain", &mut args, true)?);
            }
            "--scratch" => {
                if scratch_dir.is_some() {
                    return Err(format!("duplicate `--scratch`; {USAGE}"));
                }
                scratch_dir = Some(take_path("--scratch", &mut args, true)?);
            }
            "--json-out" => {
                if json_out.is_some() {
                    return Err(format!("duplicate `--json-out`; {USAGE}"));
                }
                json_out = Some(take_path("--json-out", &mut args, false)?);
            }
            other => return Err(format!("unknown argument `{other}`; {USAGE}")),
        }
    }

    Ok(CliArgs {
        frontend_dir: frontend_dir.ok_or_else(|| format!("missing `--frontend`; {USAGE}"))?,
        plain_dir: plain_dir.ok_or_else(|| format!("missing `--plain`; {USAGE}"))?,
        scratch_dir,
        json_out,
    })
}

fn run_cli(cli: CliArgs) -> Result<serde_json::Value, String> {
    let total_start = Instant::now();
    let scratch_root = cli
        .scratch_dir
        .unwrap_or_else(|| std::env::temp_dir().join("m5-semantic-modules-cli"));
    std::fs::create_dir_all(&scratch_root)
        .map_err(|e| format!("create scratch {}: {e}", scratch_root.display()))?;

    let pairs = [
        (
            "aac",
            cli.frontend_dir.as_path(),
            "auto-plain",
            cli.plain_dir.as_path(),
        ),
        (
            "auto-plain",
            cli.plain_dir.as_path(),
            "aac",
            cli.frontend_dir.as_path(),
        ),
    ];

    let mut profile_reports = Vec::new();
    for (config, dir, other_cfg, other_dir) in pairs {
        let (approved, v01) = harness::run_v01(config, dir, other_cfg, other_dir, &scratch_root)?;
        let v02 = harness::run_v02(&approved)?;
        let v03 = harness::run_v03(&approved)?;
        let v04 = harness::run_v04(&approved, true)?;

        println!(
            "PROFILE {} PASS (V-01 {:.3}s, V-02 {:.3}s, V-03 {:.3}s, V-04 {:.3}s)",
            config, v01.elapsed_secs, v02.elapsed_secs, v03.elapsed_secs, v04.elapsed_secs
        );
        println!(
            "  V-01: grammar_id={} files={} disk_refusals={}",
            v01.grammar_id,
            v01.files.len(),
            v01.disk_refusals.len()
        );
        println!(
            "  V-02 (F): app={} std={} reachable_syms={} empty_rows={} role_rows={}/{} illegal_rc={} full_parity={}",
            v02.graph.app_units.len(),
            v02.graph.std_units.len(),
            v02.graph.reachable_symbols.len(),
            v02.empty_roles_rows,
            v02.with_roles_rows,
            v02.with_roles_count,
            v02.illegal_rc,
            v02.full_parity_matched
        );
        println!(
            "  V-03 (T): app={} std={:?} reachable_syms={} single={} pair_ab={} pair_ab2={} pair_ba={} bad_rc={} full_parity={}",
            v03.graph.app_units.len(),
            v03.graph.std_units,
            v03.graph.reachable_symbols.len(),
            v03.single_rows,
            v03.pair_ab_rows,
            v03.pair_ab2_rows,
            v03.pair_ba_rows,
            v03.bad_rc,
            v03.full_parity_matched
        );
        println!(
            "  V-04: negatives={} restored_f={} restored_t={} full_closure={}",
            v04.negatives.len(),
            v04.restored_f_ok,
            v04.restored_t_ok,
            v04.full_closure_ok
        );

        profile_reports.push(json!({
            "config": config,
            "dir": dir.display().to_string(),
            "v01": {
                "grammar_id": v01.grammar_id,
                "modules_digest": v01.modules_digest,
                "files": v01.files.iter().map(|f| json!({
                    "name": f.name, "origin": f.origin, "bytes": f.bytes, "sha256": f.sha256
                })).collect::<Vec<_>>(),
                "disk_refusals": v01.disk_refusals.iter().map(|r| json!({
                    "case": r.case, "error": r.error
                })).collect::<Vec<_>>(),
                "elapsed_secs": v01.elapsed_secs,
            },
            "v02": {
                "graph": harness::graph_to_json(&v02.graph),
                "full_parity_matched": v02.full_parity_matched,
                "empty_roles_rows": v02.empty_roles_rows,
                "with_roles_rows": v02.with_roles_rows,
                "with_roles_count": v02.with_roles_count,
                "illegal_rc": v02.illegal_rc,
                "elapsed_secs": v02.elapsed_secs,
            },
            "v03": {
                "graph": harness::graph_to_json(&v03.graph),
                "full_parity_matched": v03.full_parity_matched,
                "single_rows": v03.single_rows,
                "pair_ab_rows": v03.pair_ab_rows,
                "pair_ab2_rows": v03.pair_ab2_rows,
                "pair_ba_rows": v03.pair_ba_rows,
                "bad_rc": v03.bad_rc,
                "elapsed_secs": v03.elapsed_secs,
            },
            "v04": {
                "negatives": v04.negatives.iter().map(|n| json!({
                    "case": n.case, "stage": n.stage, "caller": n.caller, "target": n.target, "detail": n.detail
                })).collect::<Vec<_>>(),
                "restored_f_ok": v04.restored_f_ok,
                "restored_t_ok": v04.restored_t_ok,
                "full_closure_ok": v04.full_closure_ok,
                "elapsed_secs": v04.elapsed_secs,
            },
        }));
    }

    let total_secs = total_start.elapsed().as_secs_f64();
    println!("M5-SEMANTIC-MODULES ALL PASS total={total_secs:.3}s");

    let summary = json!({
        "schema": "m5-semantic-modules/1",
        "status": "pass",
        "total_secs": total_secs,
        "profiles": profile_reports,
    });
    if let Some(path) = cli.json_out {
        let text = serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?;
        std::fs::write(&path, text.as_bytes())
            .map_err(|e| format!("write {}: {e}", path.display()))?;
    }
    Ok(summary)
}

fn main() {
    if std::env::args_os()
        .skip(1)
        .any(|a| a == "--help" || a == "-h")
    {
        eprintln!("{USAGE}");
        std::process::exit(2);
    }
    let cli = match parse_args() {
        Ok(c) => c,
        Err(err) => {
            eprintln!("m5-semantic-modules: {err}");
            std::process::exit(2);
        }
    };
    match harness::run_on_big_stack("m5-semantic-modules", move || run_cli(cli)) {
        Ok(_) => {}
        Err(err) => {
            eprintln!("m5-semantic-modules FAILED: {err}");
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::harness;
    use ace_aac_syntax_conformance::m4_profiles::publish_assembled_profile;
    use ace_aac_syntax_conformance::scratch;
    use std::path::PathBuf;
    use std::sync::OnceLock;

    struct TestDirs {
        root: PathBuf,
        aac: PathBuf,
        plain: PathBuf,
        owned: bool,
    }

    impl Drop for TestDirs {
        fn drop(&mut self) {
            if self.owned {
                let _ = std::fs::remove_dir_all(&self.root);
            }
        }
    }

    fn prepared_dirs() -> &'static TestDirs {
        static DIRS: OnceLock<TestDirs> = OnceLock::new();
        DIRS.get_or_init(|| {
            if let (Some(a), Some(p)) = (
                std::env::var_os("M5_SEMANTIC_MODULES_AAC_DIR"),
                std::env::var_os("M5_SEMANTIC_MODULES_PLAIN_DIR"),
            ) {
                return TestDirs {
                    root: scratch("m5-semantic-modules-env"),
                    aac: PathBuf::from(a),
                    plain: PathBuf::from(p),
                    owned: true,
                };
            }
            let root = scratch("m5-semantic-modules-test");
            let aac = root.join("aac");
            let plain = root.join("auto-plain");
            publish_assembled_profile("aac", None, &aac).expect("publish aac");
            publish_assembled_profile("auto-plain", None, &plain).expect("publish auto-plain");
            TestDirs {
                root,
                aac,
                plain,
                owned: true,
            }
        })
    }

    #[test]
    fn v01_strict_reopen_and_disk_refusals_aac() {
        let dirs = prepared_dirs();
        let (_, report) = harness::run_v01("aac", &dirs.aac, "auto-plain", &dirs.plain, &dirs.root)
            .expect("v01 aac");
        assert_eq!(report.files.len(), 9);
        assert_eq!(report.disk_refusals.len(), 8);
    }

    #[test]
    fn v01_strict_reopen_and_disk_refusals_auto_plain() {
        let dirs = prepared_dirs();
        let (_, report) = harness::run_v01("auto-plain", &dirs.plain, "aac", &dirs.aac, &dirs.root)
            .expect("v01 auto-plain");
        assert_eq!(report.files.len(), 9);
        assert_eq!(report.disk_refusals.len(), 8);
    }

    #[test]
    fn v02_frontend_standalone_and_oracle_aac() {
        let dirs = prepared_dirs();
        let aac = dirs.aac.clone();
        harness::run_on_big_stack("v02-f-aac", move || {
            let approved = harness::approve_assembled_profile("aac", &aac)?;
            let (graph, _out, (empty_r, with_r, roles_n, bad_rc)) =
                harness::run_v02_standalone(&approved)?;
            assert_eq!(graph.app_units.len(), 8);
            assert!(graph.std_units.is_empty());
            assert!(empty_r > 0 && with_r > 0 && roles_n >= 3 && bad_rc == -7);
            Ok(())
        })
        .expect("v02 standalone aac");
    }

    #[test]
    fn v02_frontend_standalone_and_oracle_auto_plain() {
        let dirs = prepared_dirs();
        let plain = dirs.plain.clone();
        harness::run_on_big_stack("v02-f-plain", move || {
            let approved = harness::approve_assembled_profile("auto-plain", &plain)?;
            let (graph, _out, (empty_r, with_r, roles_n, bad_rc)) =
                harness::run_v02_standalone(&approved)?;
            assert_eq!(graph.app_units.len(), 8);
            assert!(graph.std_units.is_empty());
            assert!(empty_r > 0 && with_r > 0 && roles_n >= 3 && bad_rc == -7);
            Ok(())
        })
        .expect("v02 standalone auto-plain");
    }

    #[test]
    fn v02_frontend_vs_full_closure_parity_aac() {
        let dirs = prepared_dirs();
        let aac = dirs.aac.clone();
        harness::run_on_big_stack("v02-parity-aac", move || {
            let approved = harness::approve_assembled_profile("aac", &aac)?;
            let report = harness::run_v02(&approved)?;
            assert!(report.full_parity_matched);
            Ok(())
        })
        .expect("v02 full parity aac");
    }

    #[test]
    fn v02_frontend_vs_full_closure_parity_auto_plain() {
        let dirs = prepared_dirs();
        let plain = dirs.plain.clone();
        harness::run_on_big_stack("v02-parity-plain", move || {
            let approved = harness::approve_assembled_profile("auto-plain", &plain)?;
            let report = harness::run_v02(&approved)?;
            assert!(report.full_parity_matched);
            Ok(())
        })
        .expect("v02 full parity auto-plain");
    }

    #[test]
    fn v03_tree_standalone_and_multifile_aac() {
        let dirs = prepared_dirs();
        let aac = dirs.aac.clone();
        harness::run_on_big_stack("v03-t-aac", move || {
            let approved = harness::approve_assembled_profile("aac", &aac)?;
            let (graph, _out, (s, ab, ab2, ba, bad_rc)) = harness::run_v03_standalone(&approved)?;
            assert_eq!(graph.app_units.len(), 9);
            assert_eq!(graph.std_units, vec!["std::bytes", "std::text"]);
            assert!(s > 0 && ab > 0 && ab2 > 0 && ba == ab && bad_rc == -7);
            Ok(())
        })
        .expect("v03 standalone aac");
    }

    #[test]
    fn v03_tree_standalone_and_multifile_auto_plain() {
        let dirs = prepared_dirs();
        let plain = dirs.plain.clone();
        harness::run_on_big_stack("v03-t-plain", move || {
            let approved = harness::approve_assembled_profile("auto-plain", &plain)?;
            let (graph, _out, (s, ab, ab2, ba, bad_rc)) = harness::run_v03_standalone(&approved)?;
            assert_eq!(graph.app_units.len(), 9);
            assert_eq!(graph.std_units, vec!["std::bytes", "std::text"]);
            assert!(s > 0 && ab > 0 && ab2 > 0 && ba == ab && bad_rc == -7);
            Ok(())
        })
        .expect("v03 standalone auto-plain");
    }

    #[test]
    fn v03_tree_vs_full_closure_parity_aac() {
        let dirs = prepared_dirs();
        let aac = dirs.aac.clone();
        harness::run_on_big_stack("v03-parity-aac", move || {
            let approved = harness::approve_assembled_profile("aac", &aac)?;
            let report = harness::run_v03(&approved)?;
            assert!(report.full_parity_matched);
            Ok(())
        })
        .expect("v03 full parity aac");
    }

    #[test]
    fn v03_tree_vs_full_closure_parity_auto_plain() {
        let dirs = prepared_dirs();
        let plain = dirs.plain.clone();
        harness::run_on_big_stack("v03-parity-plain", move || {
            let approved = harness::approve_assembled_profile("auto-plain", &plain)?;
            let report = harness::run_v03(&approved)?;
            assert!(report.full_parity_matched);
            Ok(())
        })
        .expect("v03 full parity auto-plain");
    }

    #[test]
    fn v04_drop_required_module_aac() {
        let dirs = prepared_dirs();
        let aac = dirs.aac.clone();
        harness::run_on_big_stack("v04-drop-aac", move || {
            let approved = harness::approve_assembled_profile("aac", &aac)?;
            let negatives = harness::run_v04_drop_required_modules(&approved)?;
            assert_eq!(negatives.len(), 3);
            Ok(())
        })
        .expect("v04 drop aac");
    }

    #[test]
    fn v04_drop_required_module_auto_plain() {
        let dirs = prepared_dirs();
        let plain = dirs.plain.clone();
        harness::run_on_big_stack("v04-drop-plain", move || {
            let approved = harness::approve_assembled_profile("auto-plain", &plain)?;
            let negatives = harness::run_v04_drop_required_modules(&approved)?;
            assert_eq!(negatives.len(), 3);
            Ok(())
        })
        .expect("v04 drop auto-plain");
    }

    #[test]
    fn v04_hide_used_symbol_aac() {
        let dirs = prepared_dirs();
        let aac = dirs.aac.clone();
        harness::run_on_big_stack("v04-hide-aac", move || {
            let approved = harness::approve_assembled_profile("aac", &aac)?;
            let negatives = harness::run_v04_hide_used_symbols(&approved)?;
            assert_eq!(negatives.len(), 2);
            Ok(())
        })
        .expect("v04 hide aac");
    }

    #[test]
    fn v04_hide_used_symbol_auto_plain() {
        let dirs = prepared_dirs();
        let plain = dirs.plain.clone();
        harness::run_on_big_stack("v04-hide-plain", move || {
            let approved = harness::approve_assembled_profile("auto-plain", &plain)?;
            let negatives = harness::run_v04_hide_used_symbols(&approved)?;
            assert_eq!(negatives.len(), 2);
            Ok(())
        })
        .expect("v04 hide auto-plain");
    }

    #[test]
    fn v04_reverse_import_and_external_deps_aac() {
        let dirs = prepared_dirs();
        let aac = dirs.aac.clone();
        harness::run_on_big_stack("v04-rev-aac", move || {
            let approved = harness::approve_assembled_profile("aac", &aac)?;
            let negatives = harness::run_v04_reverse_and_external_deps(&approved)?;
            assert_eq!(negatives.len(), 6);
            Ok(())
        })
        .expect("v04 rev+std aac");
    }

    #[test]
    fn v04_reverse_import_and_external_deps_auto_plain() {
        let dirs = prepared_dirs();
        let plain = dirs.plain.clone();
        harness::run_on_big_stack("v04-rev-plain", move || {
            let approved = harness::approve_assembled_profile("auto-plain", &plain)?;
            let negatives = harness::run_v04_reverse_and_external_deps(&approved)?;
            assert_eq!(negatives.len(), 6);
            Ok(())
        })
        .expect("v04 rev+std auto-plain");
    }

    #[test]
    fn v04_restore_after_faults_aac() {
        let dirs = prepared_dirs();
        let aac = dirs.aac.clone();
        harness::run_on_big_stack("v04-restore-aac", move || {
            let approved = harness::approve_assembled_profile("aac", &aac)?;
            let (f_ok, t_ok, full_ok) = harness::run_v04_restore_after_faults(&approved, false)?;
            assert!(f_ok && t_ok && full_ok);
            Ok(())
        })
        .expect("v04 restore aac");
    }

    #[test]
    fn v04_restore_after_faults_auto_plain() {
        let dirs = prepared_dirs();
        let plain = dirs.plain.clone();
        harness::run_on_big_stack("v04-restore-plain", move || {
            let approved = harness::approve_assembled_profile("auto-plain", &plain)?;
            let (f_ok, t_ok, full_ok) = harness::run_v04_restore_after_faults(&approved, false)?;
            assert!(f_ok && t_ok && full_ok);
            Ok(())
        })
        .expect("v04 restore auto-plain");
    }
}
