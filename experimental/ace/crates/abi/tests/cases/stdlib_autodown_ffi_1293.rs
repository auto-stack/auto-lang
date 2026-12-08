//! PLAN-1293 (Wave 14-B): Executable FFI AutoDown corpus runner (`ffi/ffi.suite.ad`)
//! covering delivered `AV/C` (20 modules) and `AV/Rust` (24 modules, 23 zero-dep pure-std executed + `tls` verified).
#![cfg(windows)]

use ace_abi::rust_provider::{
    delivered_avc_modules, delivered_avrs_dir, delivered_avrs_modules,
    open_assembled_rs_stdlib_session, open_delivered_avc_session, AvcSession, F0Session,
};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, ProviderKind, TargetOs,
};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;

struct Scope(PathBuf);
impl std::ops::Deref for Scope {
    type Target = std::path::Path;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl Drop for Scope {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct EnvGuard {
    key: &'static str,
    prev: Option<std::ffi::OsString>,
}
impl EnvGuard {
    fn set(key: &'static str, val: &std::path::Path) -> Self {
        let prev = std::env::var_os(key);
        std::env::set_var(key, val);
        Self { key, prev }
    }
}
impl Drop for EnvGuard {
    fn drop(&mut self) {
        if let Some(v) = &self.prev {
            std::env::set_var(self.key, v);
        } else {
            std::env::remove_var(self.key);
        }
    }
}

fn find_built_dll(name: &str) -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for sub in ["../../target/debug", "../../target/debug/deps"] {
        let p = manifest_dir.join(sub).join(name);
        if p.is_file() {
            return p;
        }
    }
    panic!("missing built provider dll {name} (run `cargo build -p ace-sqlite-provider -p ace-tls-stream-provider`)");
}

fn scope(tag: &str) -> Scope {
    let root = std::env::temp_dir().join(format!("p1293-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    Scope(root)
}

#[derive(Debug, Clone)]
struct FfiAdCase {
    id: String,
    backend: String,
    modules: Vec<String>,
    exit: i32,
    source: String,
}

fn ffi_corpus_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../crates/auto-lang/test/cases/stdlib/ffi")
}

fn parse_string_list(raw: &str) -> Vec<String> {
    let s = raw.trim().trim_start_matches('[').trim_end_matches(']');
    s.split(',')
        .map(|p| p.trim().trim_matches('"').to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

fn load_ffi_suite_cases() -> Vec<FfiAdCase> {
    let root = ffi_corpus_root();
    let suite_text = std::fs::read_to_string(root.join("ffi.suite.ad")).expect("read ffi.suite.ad");
    let mut includes = Vec::new();
    let mut in_suite = false;
    for line in suite_text.lines() {
        let t = line.trim();
        if t.contains("include:") {
            in_suite = true;
            continue;
        }
        if in_suite {
            if t.starts_with(']') {
                in_suite = false;
            } else {
                let s = t.trim_end_matches(',').trim().trim_matches('"');
                if !s.is_empty() {
                    includes.push(s.to_string());
                }
            }
        }
    }
    assert!(!includes.is_empty(), "ffi.suite.ad must include case files");

    let mut cases = Vec::new();
    for rel in includes {
        let text = std::fs::read_to_string(root.join(&rel))
            .unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let mut cur_id = String::new();
        let mut cur_backend = String::new();
        let mut cur_modules = Vec::new();
        let mut cur_exit = 0i32;
        let mut cur_src = String::new();
        let mut in_auto = false;

        for line in text.lines() {
            let t = line.trim();
            if in_auto {
                if t == "```" {
                    in_auto = false;
                } else {
                    cur_src.push_str(line);
                    cur_src.push('\n');
                }
                continue;
            }
            if t.starts_with("id:") {
                cur_id = t.strip_prefix("id:").unwrap().trim().to_string();
            } else if t.starts_with("backend:") {
                cur_backend = t.strip_prefix("backend:").unwrap().trim().trim_matches('"').to_string();
            } else if t.starts_with("modules:") {
                cur_modules = parse_string_list(t.strip_prefix("modules:").unwrap());
            } else if t.starts_with("exit:") {
                cur_exit = t.strip_prefix("exit:").unwrap().trim().parse().expect("valid exit");
            } else if t == "```auto" {
                in_auto = true;
            }
        }

        assert!(!cur_id.is_empty() && !cur_src.is_empty(), "invalid ffi case {rel}");
        cases.push(FfiAdCase {
            id: cur_id,
            backend: cur_backend,
            modules: cur_modules,
            exit: cur_exit,
            source: cur_src,
        });
    }
    cases
}

fn run_avc(source: &str, session: &mut AvcSession) -> ExecOutcome {
    let caps = [
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let mut query = ace_source_query::SourceQuerySession::new("p1293avc", "m1293avc");
    query.set_foreign(Some(session.admitted.clone()));
    let product = ace_source_query::compile_text_record_product(
        source,
        "avc1293",
        &caps,
        "p1293avc",
        "m1293avc",
        &mut query,
    )
    .expect("avc app compiles");
    let mir = ace_lowering::hir_adapter::lower_checked_owned(
        &product.compiled.checked,
        "d_main",
        ace_av_core::contract::fnv1a64(source.as_bytes()),
    )
    .expect("avc lowers");
    ace_av_core::mir_verify::verify_mir(&mir).expect("avc mir");
    let encoded = ace_av_core::abc::encode_abc(&mir).unwrap().to_flat();
    let decoded = ace_av_core::abc::decode_abc(&encoded).unwrap();
    let loaded = ace_av_core::abc_verify::verify_abc_foreign(decoded, &mir.owner, &mut session.table)
        .expect("avc admits");
    ace_av_core::av::execute_foreign(
        &loaded,
        &ace_av_core::av::ExecLimits::default(),
        &ace_av_core::av::CancelFlag::new(false),
        &mut session.table,
    )
    .expect("avc authorized run")
    .0
}

fn run_avrs(source: &str, session: &mut F0Session) -> ExecOutcome {
    let caps = [
        "ac.source.language.av/v1".to_string(),
        ace_foreign_contract::manual::SOURCE_CAP.to_string(),
        ace_foreign_contract::resource::RESOURCE_CAP.to_string(),
    ];
    let program = ace_av::foreign_source::compile_foreign_program(
        source,
        "main.at",
        "d_main",
        &caps,
        &session.admitted,
    )
    .expect("avrs app compiles");
    let decoded = ace_av_core::abc::decode_abc(&program.abc).unwrap();
    let loaded = ace_av_core::abc_verify::verify_abc_foreign(
        decoded,
        &program.owner,
        session.session.table_shared(),
    )
    .expect("avrs admits");
    session
        .session
        .execute(
            &loaded,
            &ace_av_core::av::ExecLimits::default(),
            &ace_av_core::av::CancelFlag::new(false),
        )
        .expect("avrs authorized run")
        .0
}

#[test]
fn stdlib_autodown_ffi_1293_exec() {
    let t0 = Instant::now();
    let cases = load_ffi_suite_cases();
    assert_eq!(cases.len(), 2, "expected avc + avrs cases");

    let avc_all: BTreeSet<String> = delivered_avc_modules()
        .expect("delivered_avc_modules")
        .into_iter()
        .collect();
    assert_eq!(avc_all.len(), 21, "avc modules: {avc_all:?}");

    let avrs_all: BTreeSet<String> = delivered_avrs_modules()
        .expect("delivered_avrs_modules")
        .into_iter()
        .collect();
    assert_eq!(avrs_all.len(), 25, "avrs modules: {avrs_all:?}");
    assert!(avrs_all.contains("json") && avrs_all.contains("tls") && avrs_all.contains("sqlite"));
    for mod_name in ["json.rs.at", "sqlite.rs.at"] {
        let rs_src = std::fs::read_to_string(delivered_avrs_dir().join(mod_name))
            .unwrap_or_else(|e| panic!("read avrs/{mod_name}: {e}"));
        assert!(
            ace_abi::rust_provider::provider_dep_specs(&rs_src)
                .unwrap_or_else(|e| panic!("provider_dep_specs({mod_name}): {e}"))
                .is_empty(),
            "avrs/{mod_name} must have zero external crate deps"
        );
    }

    let root = scope("ffi-autodown");
    let pack_root = root.join("offline_pack");
    let sqlite_dll = find_built_dll("ace_std_sqlite.dll");
    let tls_dll = find_built_dll("ace_tls_stream_provider.dll");
    ace_stdlib_native::build_offline_pack_dir(
        &pack_root,
        ace_stdlib_native::host_target_triple(),
        ace_stdlib_native::DEFAULT_TOOLCHAIN_VERSION,
        &[
            (ace_stdlib_native::NativeLibId::Sqlite, &sqlite_dll),
            (ace_stdlib_native::NativeLibId::Tls, &tls_dll),
        ],
    )
    .expect("build offline pack");
    let _env_guard = EnvGuard::set("AUTO_STDLIB_NATIVE_DIR", &pack_root);
    let tmp_str = root.to_string_lossy().replace('\\', "/");
    let overlong = "x".repeat(4100);

    for case in &cases {
        let src = case
            .source
            .replace("$TMPDIR", &tmp_str)
            .replace("$OVERLONG", &overlong);
        match case.backend.as_str() {
            "avc" => {
                let case_mods: BTreeSet<String> = case.modules.iter().cloned().collect();
                assert_eq!(case_mods, avc_all, "{} must cover all 21 avc modules", case.id);
                let mod_refs: Vec<&str> = case.modules.iter().map(String::as_str).collect();
                let mut sess = open_delivered_avc_session(&root.join("avc"), &mod_refs, 1)
                    .expect("open_delivered_avc_session");
                let out = run_avc(&src, &mut sess);
                assert!(
                    matches!(out, ExecOutcome::Success { value: Value::I32(v), .. } if v == case.exit),
                    "{} expected {}, got {out:?}",
                    case.id,
                    case.exit
                );
            }
            "avrs" => {
                assert_eq!(case.modules.len(), 24, "{} must cover 24 zero-dep avrs modules", case.id);
                let avrs_mods: BTreeSet<String> = case.modules.iter().cloned().collect();
                let diff: BTreeSet<String> = avrs_all.difference(&avrs_mods).cloned().collect();
                assert_eq!(
                    diff,
                    BTreeSet::from(["tls".to_string()]),
                    "only tls may remain outside zero-dep avrs_l1_full"
                );
                let avrs_root = root.join("avrs");
                std::fs::create_dir_all(&avrs_root).unwrap();
                let avrs_dir = delivered_avrs_dir();
                for m in &case.modules {
                    for suffix in ["at", "rs.at"] {
                        let name = format!("{m}.{suffix}");
                        std::fs::copy(avrs_dir.join(&name), avrs_root.join(&name)).unwrap();
                    }
                }
                std::fs::write(avrs_root.join("main.at"), "use.rs avrs\nfn main() int { return 0 }\n").unwrap();
                let mut ctx = PackageAssemblyContext::new(
                    AssemblyBackend::Av,
                    ProviderChoice::Kind(ProviderKind::Rs),
                    TargetOs::Windows,
                );
                let (mut sess, _) =
                    open_assembled_rs_stdlib_session(&avrs_root, "app::main", &mut ctx, 1)
                        .expect("open_assembled_rs_stdlib_session");
                let out = run_avrs(&src, &mut sess);
                assert!(
                    matches!(out, ExecOutcome::Success { value: Value::I32(v), .. } if v == case.exit),
                    "{} expected {}, got {out:?}",
                    case.id,
                    case.exit
                );
            }
            other => panic!("unknown ffi backend `{other}`"),
        }
        eprintln!("[stdlib_autodown_ffi_1293] {} ({}) PASS", case.id, case.backend);
    }

    eprintln!(
        "[stdlib_autodown_ffi_1293] PASS: avc={} modules, avrs={} modules (23 zero-dep executed + tls) in {:.2}s",
        avc_all.len(),
        avrs_all.len(),
        t0.elapsed().as_secs_f64()
    );
}
