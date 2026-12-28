//! PLAN-1428: prepare and run the native project driver for the generated
//! project path (catalog, two-file compile and size/UTF-8 boundaries).
//!
//! Usage: `prepare-m4-project <new-absolute-output-dir>`
//!
//! Builds the closure ONLY from the pinned generated `aac` bundle (five
//! modules + generated adapter + semantic tree) plus the lane-neutral
//! catalog/position modules and `m4_project_driver.at`, through the native
//! A2R + rustc lane. Writes the generated sources, the executable and a
//! manifest, then runs the V-03 size matrix and writes `summary.json`.

use ace_aac_syntax_conformance::m4_profiles::{assemble_profile_files, fixture_profile_files};
use ace_aac_syntax_conformance::{BUDGET, PAGED_FILE_SOURCE};
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const SOURCE_CATALOG: &str = include_str!("../../../../aac/source/source_catalog.at");
const SOURCE_POSITION: &str = include_str!("../../../../aac/source/source_position.at");
const PROJECT_DRIVER: &str = include_str!("../../m4_project_driver.at");

fn generated_modules() -> Result<Vec<(String, String)>, String> {
    let files = fixture_profile_files("aac").map_err(|e| format!("aac fixture: {e}"))?;
    let (_bundle, closure) =
        assemble_profile_files("aac", &files).map_err(|e| format!("aac assemble: {e}"))?;
    let mut mods = closure;
    mods.push(("paged_file.at".into(), PAGED_FILE_SOURCE.to_string()));
    mods.push(("source_catalog.at".into(), SOURCE_CATALOG.to_string()));
    mods.push(("source_position.at".into(), SOURCE_POSITION.to_string()));
    mods.push(("main.at".into(), PROJECT_DRIVER.to_string()));
    Ok(mods)
}

fn build_driver(root: &Path) -> Result<PathBuf, String> {
    let mods = generated_modules()?;
    let (raw_std, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(&mods);
    let mut by_id: std::collections::BTreeMap<String, PackageModuleInput> =
        std::collections::BTreeMap::new();
    for inp in raw_std {
        by_id.insert(inp.id.clone(), inp);
    }
    let collect = |src: &str, out: &mut Vec<String>| {
        for line in src.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("use std.") {
                if let Some(id) = rest.split('.').next() {
                    let id = id.trim();
                    if !id.is_empty() {
                        out.push(id.to_string());
                    }
                }
            }
        }
    };
    let mut queue = Vec::new();
    for (_, src) in &mods {
        collect(src, &mut queue);
    }
    let mut keep = std::collections::BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(inp) = by_id.get(&id) {
            collect(&inp.source, &mut queue);
        }
    }
    let mut inputs: Vec<PackageModuleInput> = by_id
        .into_values()
        .filter(|inp| keep.contains(&inp.id))
        .collect();
    for (name, source) in &mods {
        inputs.push(PackageModuleInput {
            package: "app".into(),
            version: "0.1.0".into(),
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
            "compile product: {} {} {}",
            ds[0].module, ds[0].diagnostic.code, ds[0].diagnostic.message
        )
    })?;
    let store = root.join("store");
    let target = ace_a2x_store::modules::packages::PackageA2xTarget::cold_aggregates(
        &store,
        "m4-1428",
        "app",
        64 << 20,
        ace_a2x_rust::RustTargetProvider::v1(),
        &product,
    )
    .map_err(|e| format!("a2r target: {e:?}"))?;
    let gen = root.join("generated");
    std::fs::create_dir_all(&gen).map_err(|e| e.to_string())?;
    for (path, src) in &target.current.files {
        std::fs::write(gen.join(path), src).map_err(|e| e.to_string())?;
    }
    let exe = root.join(format!(
        "aac1428-project-driver{}",
        std::env::consts::EXE_SUFFIX
    ));
    let mut rustc = Command::new("rustc");
    #[cfg(all(windows, target_env = "msvc"))]
    rustc.args(["-C", "link-arg=/STACK:33554432"]);
    let out = rustc
        .args([
            "--edition",
            "2021",
            "-C",
            "opt-level=1",
            "-C",
            "debug-assertions=yes",
            "-C",
            "overflow-checks=yes",
            "main.rs",
            "-o",
        ])
        .arg(&exe)
        .current_dir(&gen)
        .output()
        .map_err(|e| e.to_string())?;
    std::fs::write(root.join("rustc.log"), &out.stderr).map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("driver rustc failed".into());
    }
    Ok(exe)
}

fn big_program(bytes: usize, tail_non_ascii: bool) -> String {
    // Comment filler FIRST, declaration LAST: the `fn main` item is the
    // trailing declaration at EOF, so `catalog_locate` proving its file
    // range proves the whole file was catalogued (V-03 "last declaration and
    // position"). With `tail_non_ascii` the single CJK scalar sits at EOF
    // (after a trailing comment) for the 32,768/65,536 B chunk-decode sample.
    let decl = "fn main() int { return 1 }\n";
    if !tail_non_ascii {
        let filler = bytes - 2 - 1 - decl.len();
        let s = format!("//{}\n{}", "a".repeat(filler), decl);
        assert_eq!(s.len(), bytes);
        s
    } else {
        let cjk = "中";
        let filler = bytes - 2 - 1 - decl.len() - 2 - cjk.len();
        let s = format!("//{}\n{}//{}", "a".repeat(filler), decl, cjk);
        assert_eq!(s.len(), bytes);
        s
    }
}

/// Byte offset of the trailing `fn main` declaration in `big_program`.
fn big_program_decl_start(src: &str) -> usize {
    src.find("fn main()")
        .expect("trailing fn main in big_program")
}

fn run_driver(
    exe: &Path,
    dir: &Path,
    mode: &str,
    file: &Path,
    name: &str,
    inv: &str,
) -> Result<(String, f64), String> {
    let (out, elapsed, _peak_kb) = run_driver_measured(exe, dir, mode, file, name, inv)?;
    Ok((out, elapsed))
}

/// Run the prepared native driver, capturing wall seconds and (when
/// `/usr/bin/time` is available) the child's peak RSS in KiB.
fn run_driver_measured(
    exe: &Path,
    dir: &Path,
    mode: &str,
    file: &Path,
    name: &str,
    inv: &str,
) -> Result<(String, f64, Option<u64>), String> {
    let out = dir.join(format!("out-{mode}-{name}.txt"));
    let rss_path = dir.join(format!("rss-{mode}-{name}.txt"));
    let proj_dir = file.parent().unwrap_or(dir);
    let started = Instant::now();
    let time_bin = Path::new("/usr/bin/time");
    let mut cmd = if cfg!(unix) && time_bin.is_file() {
        let mut c = Command::new(time_bin);
        c.args(["-f", "%M", "-o"]).arg(&rss_path).arg(exe);
        c
    } else {
        Command::new(exe)
    };
    let status = cmd
        .env("A2X_RT_BUDGET", "536870912")
        .env("AAC1428_MODE", mode)
        .env("AAC1428_FILE", file)
        .env("AAC1428_NAME", name)
        .env("AAC1428_DIR", proj_dir)
        .env("AAC1428_INVENTORY", inv)
        .env("AAC1428_OUT", &out)
        .status()
        .map_err(|e| e.to_string())?;
    let elapsed = started.elapsed().as_secs_f64();
    let peak_kb = std::fs::read_to_string(&rss_path)
        .ok()
        .and_then(|t| t.trim().parse::<u64>().ok());
    if status.code() != Some(0) {
        return Err(format!("driver exit {status:?} for {mode} {name}"));
    }
    let text = std::fs::read_to_string(&out).map_err(|e| e.to_string())?;
    Ok((text, elapsed, peak_kb))
}

const FULL_DRIVER: &str = include_str!("../../m4_project_full_driver.at");
const CORE_DEPS: &[(&str, &str)] = &[
    (
        "atom_data.at",
        include_str!("../../../../aac/support/atom_data.at"),
    ),
    (
        "core_index.at",
        include_str!("../../../../aac/support/core_index.at"),
    ),
    (
        "digest.at",
        include_str!("../../../../aac/support/digest.at"),
    ),
    (
        "binding.at",
        include_str!("../../../../aac/semantics/binding.at"),
    ),
    (
        "choices.at",
        include_str!("../../../../aac/semantics/choices.at"),
    ),
    (
        "domains.at",
        include_str!("../../../../aac/semantics/domains/domains.at"),
    ),
    (
        "float_literal.at",
        include_str!("../../../../aac/semantics/float_literal.at"),
    ),
    (
        "foreign_contract.at",
        include_str!("../../../../aac/semantics/foreign_contract.at"),
    ),
    (
        "foreign_json.at",
        include_str!("../../../../aac/semantics/foreign_json.at"),
    ),
    (
        "initializers.at",
        include_str!("../../../../aac/semantics/initializers.at"),
    ),
    (
        "nominal_layout.at",
        include_str!("../../../../aac/semantics/nominal_layout.at"),
    ),
    (
        "numeric_literal.at",
        include_str!("../../../../aac/semantics/numeric_literal.at"),
    ),
    (
        "patterns.at",
        include_str!("../../../../aac/semantics/patterns.at"),
    ),
    (
        "specs.at",
        include_str!("../../../../aac/semantics/specs.at"),
    ),
    (
        "typecheck.at",
        include_str!("../../../../aac/semantics/typecheck.at"),
    ),
    (
        "types.at",
        include_str!("../../../../aac/semantics/types.at"),
    ),
    (
        "checked_event.at",
        include_str!("../../../../aac/hir/checked_event.at"),
    ),
    (
        "core_atom_bound.at",
        include_str!("../../../../aac/hir/core_atom_bound.at"),
    ),
    (
        "core_globals.at",
        include_str!("../../../../aac/hir/core_globals.at"),
    ),
    (
        "core_hir.at",
        include_str!("../../../../aac/hir/core_hir.at"),
    ),
    (
        "core_ops.at",
        include_str!("../../../../aac/hir/core_ops.at"),
    ),
    (
        "core_records.at",
        include_str!("../../../../aac/hir/core_records.at"),
    ),
    (
        "base_abc.at",
        include_str!("../../../../aac/mir/base_abc.at"),
    ),
    ("base_ir.at", include_str!("../../../../aac/mir/base_ir.at")),
    (
        "lower_base.at",
        include_str!("../../../../aac/mir/lower_base.at"),
    ),
    (
        "verify_base.at",
        include_str!("../../../../aac/mir/verify_base.at"),
    ),
];

fn full_modules() -> Result<Vec<(String, String)>, String> {
    let files = fixture_profile_files("aac").map_err(|e| format!("aac fixture: {e}"))?;
    let (_bundle, mut mods) =
        assemble_profile_files("aac", &files).map_err(|e| format!("aac assemble: {e}"))?;
    mods.push(("paged_file.at".into(), PAGED_FILE_SOURCE.to_string()));
    mods.push(("source_catalog.at".into(), SOURCE_CATALOG.to_string()));
    mods.push(("source_position.at".into(), SOURCE_POSITION.to_string()));
    for (name, src) in CORE_DEPS {
        mods.push(((*name).to_string(), (*src).to_string()));
    }
    mods.push((
        "platform_data.at".into(),
        ace_aac_syntax_conformance::platform_signatures_source(),
    ));
    mods.push((
        "hir_schema_data.at".into(),
        ace_aac_syntax_conformance::hir_schema_source(),
    ));
    mods.push(("main.at".into(), FULL_DRIVER.to_string()));
    Ok(mods)
}

fn run_full(root: &Path) -> Result<(), String> {
    let mods = full_modules()?;
    let (raw_std, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(&mods);
    let mut by_id: std::collections::BTreeMap<
        String,
        ace_core::source::packages::PackageModuleInput,
    > = std::collections::BTreeMap::new();
    for inp in raw_std {
        by_id.insert(inp.id.clone(), inp);
    }
    let collect = |src: &str, out: &mut Vec<String>| {
        for line in src.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("use std.") {
                if let Some(id) = rest.split('.').next() {
                    let id = id.trim();
                    if !id.is_empty() {
                        out.push(id.to_string());
                    }
                }
            }
        }
    };
    let mut queue = Vec::new();
    for (_, src) in &mods {
        collect(src, &mut queue);
    }
    let mut keep = std::collections::BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(inp) = by_id.get(&id) {
            collect(&inp.source, &mut queue);
        }
    }
    let mut inputs: Vec<ace_core::source::packages::PackageModuleInput> = by_id
        .into_values()
        .filter(|inp| keep.contains(&inp.id))
        .collect();
    for (name, source) in &mods {
        inputs.push(ace_core::source::packages::PackageModuleInput {
            package: "app".into(),
            version: "0.1.0".into(),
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
    let ctx = ace_core::source::packages::PackageAssemblyContext::new(
        ace_core::source::packages::AssemblyBackend::Av,
        ace_core::source::packages::ProviderChoice::Auto,
        if cfg!(windows) {
            ace_core::source::packages::TargetOs::Windows
        } else {
            ace_core::source::packages::TargetOs::Linux
        },
    );
    let product =
        ace_source_query::modules::packages::compile_package_product_auto_prepared_with_context(
            &inputs,
            "app::main",
            &caps,
            BUDGET,
            Some(&ctx),
            |_| Ok(()),
        )
        .map_err(|ds| {
            format!(
                "full compile: {} {} {}",
                ds[0].module, ds[0].diagnostic.code, ds[0].diagnostic.message
            )
        })?;
    let init_names: Vec<String> = product
        .bound
        .module_init_order
        .iter()
        .filter_map(|k| product.bound.module_init_fns.get(k).cloned())
        .collect();
    let mut mir = ace_lowering::lower_checked_ac_auto_package_with_init(
        &product.compiled.checked,
        "d_main",
        1,
        &init_names,
    )
    .map_err(|e| format!("full lower: {e:?}"))?;
    if !mir
        .capabilities
        .iter()
        .any(|c| c == RUNTIME_TEXT_CAPABILITY)
    {
        mir.capabilities.push(RUNTIME_TEXT_CAPABILITY.to_string());
    }
    let units = ace_av::cache::split_units(&mir).map_err(|e| format!("full split: {e}"))?;
    let mut codes = Vec::new();
    for unit in units {
        let verified =
            ace_av_core::verify_mir(&unit).map_err(|e| format!("full verify_mir: {e:?}"))?;
        let abc = ace_av_core::encode_abc(verified.module())
            .map_err(|e| format!("full encode: {e:?}"))?;
        let decoded =
            ace_av_core::decode_abc(&abc.to_flat()).map_err(|e| format!("full decode: {e:?}"))?;
        let loaded = ace_av_core::verify_abc(decoded, &verified.module().owner)
            .map_err(|e| format!("full verify_abc: {e:?}"))?;
        codes.push(std::sync::Arc::new(
            ace_av_core::function_code::FunctionCode::admit_unit(loaded, 1)
                .map_err(|e| format!("full admit: {e:?}"))?,
        ));
    }
    let snap = ace_av_core::program_snapshot::ProgramSnapshot::link(codes, "d_main", 1)
        .map_err(|e| format!("full link: {e}"))?;
    let exec_env = |dir: &str, inv: &str, extra: &[(&str, &str)]| -> Result<String, String> {
        let limits = ace_av_core::ExecLimits {
            max_steps: 4_000_000_000,
            wall: std::time::Duration::from_secs(120),
            max_slot_bytes: 512 * 1024 * 1024,
            ..ace_av_core::ExecLimits::default()
        };
        let grants: Vec<String> = [
            "platform.clock",
            "platform.mem",
            "platform.io.write",
            "platform.io.stdout",
            "platform.io.stderr",
            "platform.io.stdin",
            "platform.file",
            "platform.file.path",
            "platform.env",
            "platform.entropy",
            "platform.process",
            "platform.process.argv",
        ]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
        let mut env = std::collections::BTreeMap::from([
            ("AAC1428_DIR".to_string(), dir.to_string()),
            ("AAC1428_INVENTORY".to_string(), inv.to_string()),
        ]);
        for (key, value) in extra {
            env.insert(key.to_string(), value.to_string());
        }
        #[cfg(windows)]
        let _env = ace_aac_syntax_conformance::windows_driver_env::scoped_environment(&env)?;
        #[cfg(windows)]
        let mut backend = ace_av_core::platform_io::Win32PlatformIo::default();
        #[cfg(not(windows))]
        let mut backend = ace_av_core::platform_io::LinuxPlatformIo::default();
        #[cfg(not(windows))]
        for (key, value) in &env {
            backend
                .env_overrides
                .insert(key.as_bytes().to_vec(), Some(value.as_bytes().to_vec()));
        }
        let (out, _trace, _) = ace_av_core::av::execute_program_platform(
            &snap,
            &limits,
            &ace_av_core::CancelFlag::default(),
            &grants,
            None,
            &mut backend,
        )
        .map_err(|e| format!("full platform: {}: {}", e.code, e.message))?;
        match out {
            ace_av_core::contract::ExecOutcome::Success {
                value: ace_av_core::contract::Value::Str(h),
                ..
            } => String::from_utf8(h.bytes().to_vec()).map_err(|e| e.to_string()),
            other => Err(format!("full outcome: {other:?}")),
        }
    };
    let exec_i32 = |bytes: &[u8]| -> i32 {
        let decoded = ace_av_core::decode_abc(bytes).expect("decode abc");
        let owner = ace_av_core::mir::OwnerScope {
            schema: "auto.mir.av-data/1".into(),
            module: decoded.module.owner.module.clone(),
        };
        let loaded = ace_av_core::verify_abc(decoded, &owner).expect("verify abc");
        let (out, _) = ace_av_core::av::execute_entry(
            &loaded,
            &ace_av_core::ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
            &[],
        );
        match out {
            ace_av_core::contract::ExecOutcome::Success {
                value: ace_av_core::contract::Value::I32(v),
                ..
            } => v,
            other => panic!("unexpected abc outcome: {other:?}"),
        }
    };
    let exec = |dir: &str, inv: &str| -> Result<String, String> { exec_env(dir, inv, &[]) };
    let mut rows = Vec::new();
    let samples = root.join("samples");
    std::fs::create_dir_all(&samples).map_err(|e| e.to_string())?;
    for (tag, util) in [
        ("cold", "pub fn hello() int { return 1 }\n"),
        ("nine", "pub fn hello() int { return 9 }\n"),
        ("bad", "pub fn hello() int { return nosuch }\n"),
        ("repaired", "pub fn hello() int { return 1 }\n"),
    ] {
        let sub = samples.join(format!("v01-{tag}"));
        std::fs::create_dir_all(&sub).map_err(|e| e.to_string())?;
        std::fs::write(
            sub.join("main.at"),
            "use ws.util.hello\nfn main() int { return hello() }\n",
        )
        .map_err(|e| e.to_string())?;
        let util_src = util.to_string();
        std::fs::write(sub.join("util.at"), &util_src).map_err(|e| e.to_string())?;
        let started = Instant::now();
        let report = exec(sub.to_str().unwrap(), "main.at\nutil.at")?;
        let elapsed = started.elapsed().as_secs_f64();
        let abc = report
            .lines()
            .find_map(|l| l.strip_prefix("ABC "))
            .and_then(|rest| rest.split_whitespace().nth(1))
            .map(|hex| {
                (0..hex.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
                    .collect::<Vec<u8>>()
            })
            .unwrap_or_default();
        let exec_val = if abc.is_empty() {
            None
        } else {
            Some(exec_i32(&abc))
        };
        rows.push(format!(
            r#"{{"kind":"v01_full_{tag}","s":{elapsed:.4},"abc_bytes":{abc_len},"exec":{exec_v},"report":{report:?}}}"#,
            tag = tag,
            elapsed = elapsed,
            abc_len = abc.len(),
            exec_v = exec_val.map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
            report = report,
        ));
        let cold_ok = if tag == "cold" {
            exec_val == Some(1)
        } else {
            true
        };
        if !cold_ok {
            return Err(format!("v01 cold exec failed: {report}"));
        }
        if tag == "nine" && exec_val != Some(9) {
            return Err(format!("v01 nine exec failed: {report}"));
        }
        if tag == "bad"
            && !(report.contains("ERROR bind.unresolved 1 util.at 28..34") && abc.is_empty())
        {
            return Err(format!("v01 bad not rejected correctly: {report}"));
        }
        if tag == "repaired" && exec_val != Some(1) {
            return Err(format!("v01 repair exec failed: {report}"));
        }
    }
    // V-02: real interpolation through the full generated two-file project
    // pipeline. `fstr-proj` has a second module with the V-02 format sample
    // (CJK + emoji + handwritten `__fstr`); `fstr-bad` is the malformed
    // delimiter case, which must be rejected at catalog/parse with no HIR/ABC;
    // `fstr-repaired` is the repaired source. `AAC1428_HIR=1` returns the HIR
    // text so the handwritten `__fstr` call is observable in the checked HIR.
    // Second file uses CRLF line endings as required by V-02.
    let fstr_util_ok = "fn __fstr(a Str) Str { return a }\r\npub fn hello() int {\r\n    let name = \"hi\"\r\n    let explicit = __fstr(\"手写\")\r\n    let s = f\"中文😀${name}尾\"\r\n    return 1\r\n}\r\n";
    let fstr_util_bad = "fn __fstr(a Str) Str { return a }\r\npub fn hello() int {\r\n    let name = \"hi\"\r\n    let s = f\"abc ${name\"\r\n    return 1\r\n}\r\n";
    let fstr_util_rep = "fn __fstr(a Str) Str { return a }\r\npub fn hello() int {\r\n    let name = \"hi\"\r\n    let s = f\"abc ${name}\"\r\n    return 1\r\n}\r\n";
    let fstr_main = "use ws.util.hello\nfn main() int { return hello() }\n";
    for (tag, util, inv, env) in [
        (
            "fstr_hir",
            fstr_util_ok,
            "main.at\nutil.at",
            Some(("AAC1428_HIR", "1")),
        ),
        ("fstr_bad", fstr_util_bad, "main.at\nutil.at", None),
        ("fstr_rep", fstr_util_rep, "main.at\nutil.at", None),
    ] {
        let sub = samples.join(format!("v02-{tag}"));
        std::fs::create_dir_all(&sub).map_err(|e| e.to_string())?;
        let main_src = fstr_main.to_string();
        std::fs::write(sub.join("main.at"), &main_src).map_err(|e| e.to_string())?;
        std::fs::write(sub.join("util.at"), util).map_err(|e| e.to_string())?;
        let started = Instant::now();
        let extra: Vec<(&str, &str)> = match env {
            Some((k, v)) => vec![(k, v)],
            None => Vec::new(),
        };
        let report = exec_env(sub.to_str().unwrap(), inv, &extra)?;
        let elapsed = started.elapsed().as_secs_f64();
        rows.push(format!(
            r#"{{"kind":"v02_full_{tag}","s":{elapsed:.4},"report":{report:?}}}"#,
            elapsed = elapsed,
            report = report,
        ));
        match tag {
            "fstr_hir" => {
                // Handwritten `__fstr("手写")` survives as a real call to its
                // declared function; the f-string lowers to text concatenation
                // over the authored CJK/emoji fragments.
                // The handwritten `__fstr` is declared as a real function
                // (`name: "ws.util.__fstr"`) and the call binds to its
                // function id (`callee: "d40"`).
                let hw_decl = report.contains("name: \"ws.util.__fstr\"");
                let hw_call = report
                    .lines()
                    .any(|l| l.contains("call {") && l.contains("callee: \"d40\""));
                let hw_lit = report.contains("\"手写\"");
                let has_add = report.contains("op: add_str");
                let has_prefix = report.contains("\"中文😀\"");
                let has_suffix = report.contains("\"尾\"");
                if !report.contains("hir(")
                    || !hw_decl
                    || !hw_call
                    || !hw_lit
                    || !has_add
                    || !has_prefix
                    || !has_suffix
                {
                    return Err(format!("fstr HIR missing expected content: {report}"));
                }
            }
            "fstr_bad" => {
                // Malformed interpolation is rejected at the catalog stage
                // naming the original file, and publishes no HIR/ABC bytes.
                if !report.starts_with("CATALOG_ERR MODULE_ERR SYNTAX util.at")
                    || report.contains("ABC ")
                {
                    return Err(format!("fstr_bad should be refused: {report}"));
                }
            }
            "fstr_rep" => {
                if !report.starts_with("MIR aac.base-mir/1 ") || !report.contains("ABC 5") {
                    return Err(format!("fstr_rep should compile: {report}"));
                }
            }
            _ => {}
        }
    }
    let summary = format!(
        "{{\"schema\":\"plan-1428-full/1\",\"rows\":[{}]}}",
        rows.join(",")
    );
    std::fs::write(root.join("summary.json"), &summary).map_err(|e| e.to_string())?;
    println!("{summary}");
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(args.next().ok_or("pass a new absolute output dir")?);
    let mode = args.next().and_then(|s| s.into_string().ok());
    if !root.is_absolute() {
        return Err("expected one absolute output directory".into());
    }
    if mode.as_deref() == Some("full") {
        std::fs::create_dir_all(&root)?;
        run_full(&root).map_err(|e| e.to_string())?;
        println!("FULL_OK");
        return Ok(());
    }
    if mode.is_some() {
        return Err("expected one absolute output directory and optional `full`".into());
    }
    std::fs::create_dir_all(&root)?;
    let t_build = Instant::now();
    let exe = build_driver(&root)?;
    let build_s = t_build.elapsed().as_secs_f64();

    let mut rows = Vec::new();
    let samples_dir = root.join("samples");
    std::fs::create_dir_all(&samples_dir)?;

    for (size, kind) in [
        (59999usize, "valid"),
        (60000, "valid"),
        (60001, "valid"),
        (204800, "valid"),
        (524288, "valid"),
    ] {
        let sub = samples_dir.join(format!("s{size}"));
        std::fs::create_dir_all(&sub)?;
        let file = sub.join("entry.at");
        let src = big_program(size, false);
        let decl_start = big_program_decl_start(&src);
        let decl_end = decl_start + "fn main() int { return 1 }".len();
        assert!(
            decl_start > size - 40,
            "trailing declaration must sit at EOF for {size}"
        );
        std::fs::write(&file, &src)?;
        let (parsed, t_parse, peak_kb) =
            run_driver_measured(&exe, &root, "parse", &file, "entry.at", "entry.at")?;
        let (pos, t_pos) = run_driver(&exe, &root, "position", &file, "entry.at", "entry.at")?;
        // The trailing declaration is the only `fn-item` and sits at EOF;
        // its `name` ident is at decl_start+3..decl_start+7 and the item
        // range is decl_start..decl_end. Proves full-file cataloguing.
        let ok = parsed.starts_with("PARSE rows=")
            && parsed.contains(&format!("bytes={size}"))
            && parsed.contains(&format!(
                " 0 entry.at {}..{}",
                decl_start + 3,
                decl_start + 7
            ))
            && parsed.contains(&format!("decl=2 0 entry.at {}..{}", decl_start, decl_end));
        rows.push(format!(
            "{{\"kind\":\"{kind}\",\"bytes\":{size},\"parse_ok\":{ok},\"parse_s\":{t_parse:.4},\"peer_rss_kb\":{},\"position_s\":{t_pos:.4},\"parse\":{parsed:?},\"position\":{pos:?}}}",
            peak_kb.map(|v| v.to_string()).unwrap_or_else(|| "null".into()),
        ));
        if !ok {
            return Err(format!("parse failed for {size}: {parsed}").into());
        }
    }
    // 524289 -> RESOURCE
    {
        let sub = samples_dir.join("s524289");
        std::fs::create_dir_all(&sub)?;
        let file = sub.join("entry.at");
        std::fs::write(&file, big_program(524289, false))?;
        let (out, t) = run_driver(&exe, &root, "catalog", &file, "entry.at", "entry.at")?;
        let ok = out.trim() == "MODULE_ERR RESOURCE entry.at";
        rows.push(format!(
            "{{\"kind\":\"over512k\",\"bytes\":524289,\"rejected\":{ok},\"s\":{t:.4},\"out\":{out:?}}}"
        ));
        if !ok {
            return Err(format!("over-512k sample not rejected as RESOURCE: {out}").into());
        }
    }
    // page-edge bad UTF-8 -> UTF8
    {
        let sub = samples_dir.join("badutf8");
        std::fs::create_dir_all(&sub)?;
        let file = sub.join("entry.at");
        let mut raw = big_program(32767, false).into_bytes();
        raw.push(0xff);
        std::fs::write(&file, &raw)?;
        let (out, t) = run_driver(&exe, &root, "catalog", &file, "entry.at", "entry.at")?;
        let ok = out.trim() == "MODULE_ERR UTF8 entry.at";
        rows.push(format!(
            "{{\"kind\":\"bad_utf8_page_edge\",\"bytes\":32768,\"rejected\":{ok},\"s\":{t:.4},\"out\":{out:?}}}"
        ));
        if !ok {
            return Err(format!("page-edge bad UTF-8 not rejected: {out}").into());
        }
    }
    // exact EOF chunk decode 32768 / 65536 with CJK at EOF + cross-page parse
    for size in [32768usize, 65536] {
        let sub = samples_dir.join(format!("d{size}"));
        std::fs::create_dir_all(&sub)?;
        let file = sub.join("entry.at");
        let src = big_program(size, true);
        std::fs::write(&file, &src)?;
        let (decode, t_dec) = run_driver(&exe, &root, "decode", &file, "entry.at", "entry.at")?;
        let (span, t_span) = run_driver(&exe, &root, "span", &file, "entry.at", "entry.at")?;
        let (parsed, t_parse) = run_driver(&exe, &root, "parse", &file, "entry.at", "entry.at")?;
        let ok = decode.starts_with(&format!("DECODE bytes={size} "))
            && decode.contains(&format!("chars={}", size - 2))
            && decode.contains("tail=20013")
            && span.starts_with(&format!("SPAN bytes={size} "))
            && span.contains(&format!("chars={}", size - 2))
            && span.contains("tail=20013")
            && parsed.contains(&format!("bytes={size}"));
        rows.push(format!(
            "{{\"kind\":\"eof_chunk\",\"bytes\":{size},\"ok\":{ok},\"decode_s\":{t_dec:.4},\"span_s\":{t_span:.4},\"parse_s\":{t_parse:.4},\"decode\":{decode:?},\"span\":{span:?},\"parse\":{parsed:?}}}"
        ));
        if !ok {
            return Err(format!(
                "eof chunk sample {size} failed: decode={decode} span={span} parse={parsed}"
            )
            .into());
        }
    }

    // >64 KiB module containing a real f-string: the generated bundle pins
    // a flat 65,536 cap until Parser-021 T-04b is re-locked, so record the
    // actual outcome meanwhile; once the pinned runtime has no flat cap
    // (re-lock), the generated path must accept it with real captures.
    {
        let sub = samples_dir.join("fstr66000");
        std::fs::create_dir_all(&sub)?;
        let file = sub.join("entry.at");
        let mut s = String::from("// ");
        s.push_str(&"x".repeat(65950));
        s.push_str("\nfn main() int {\n    let name = \"hi\"\n    let s = f\"前缀${name}后缀\"\n    return 1\n}\n");
        assert!(s.len() > 65536);
        std::fs::write(&file, &s)?;
        let (out, t) = run_driver(&exe, &root, "fstr", &file, "entry.at", "entry.at")?;
        let fixture = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("fixtures/aace-frontend/aac/aace_frontend_rt.at"),
        )
        .map_err(|e| e.to_string())?;
        let capped = fixture.contains("bytes <= 65536 - paged_len(out)")
            || fixture.contains("paged_len(marks) > 65532");
        rows.push(format!(
            "{{\"kind\":\"fstr_over_64k\",\"bytes\":{},\"capped\":{capped},\"s\":{t:.4},\"out\":{out:?}}}",
            s.len()
        ));
        if !capped {
            let ok = out.contains("FSTR rc=")
                && !out.contains("rc=-3")
                && out.contains("caps=2")
                && out.contains("diags=0");
            if !ok {
                return Err(format!(
                    "fstr_over_64k must parse with real captures after re-lock: {out}"
                )
                .into());
            }
        }
    }
    // Maximum-size (512 KiB) module carrying a real f-string past the page
    // boundary: after re-lock the generated path must parse and capture it
    // without a false RESOURCE refusal.
    {
        let sub = samples_dir.join("fstr512k");
        std::fs::create_dir_all(&sub)?;
        let file = sub.join("entry.at");
        let tail = "\nfn main() int {\n    let name = \"hi\"\n    let s = f\"前缀${name}后缀\"\n    return 1\n}\n";
        let head_len = 3; // "// "
        let cjk_len = "中".len();
        let pad = 524288usize
            .checked_sub(head_len + cjk_len + tail.len())
            .ok_or("512k sample too small")?;
        let mut s = String::from("// ");
        s.push_str(&"x".repeat(pad));
        s.push('中');
        s.push_str(tail);
        assert_eq!(s.len(), 524288);
        std::fs::write(&file, &s)?;
        let (out, t) = run_driver(&exe, &root, "fstr", &file, "entry.at", "entry.at")?;
        let fixture = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("fixtures/aace-frontend/aac/aace_frontend_rt.at"),
        )
        .map_err(|e| e.to_string())?;
        let capped = fixture.contains("bytes <= 65536 - paged_len(out)")
            || fixture.contains("paged_len(marks) > 65532");
        rows.push(format!(
            "{{\"kind\":\"fstr_512k\",\"bytes\":{},\"capped\":{capped},\"s\":{t:.4},\"out\":{out:?}}}",
            s.len()
        ));
        if !capped {
            let ok = out.contains("FSTR rc=")
                && !out.contains("rc=-3")
                && out.contains("caps=2")
                && out.contains("diags=0");
            if !ok {
                return Err(format!(
                    "fstr_512k must parse with real captures after re-lock: {out}"
                )
                .into());
            }
        }
    }
    {
        let sub = samples_dir.join("fstr190");
        std::fs::create_dir_all(&sub)?;
        let file = sub.join("entry.at");
        let s = "fn main() int {\n    let name = \"hi\"\n    let s = f\"中文😀${name}尾\"\n    return 1\n}\n";
        std::fs::write(&file, s)?;
        let (out, t) = run_driver(&exe, &root, "fstr", &file, "entry.at", "entry.at")?;
        rows.push(format!(
            "{{\"kind\":\"fstr_small\",\"bytes\":{},\"s\":{t:.4},\"out\":{out:?}}}",
            s.len()
        ));
    }
    // Cross-32,768 B page interpolation: >32768 B source (below the pinned
    // 65,536 flat cap) with a real f-string; the generated path must still
    // produce two real captures with no diagnostics.
    {
        let sub = samples_dir.join("fstr33000");
        std::fs::create_dir_all(&sub)?;
        let file = sub.join("entry.at");
        // Put the f-string itself past the 32,768 B boundary: the format
        // normalization and capture must cross the host page.
        let mut s = String::from("// ");
        s.push_str(&"z".repeat(33000));
        s.push_str("\nfn main() int {\n    let name = \"hi\"\n    let s = f\"中文😀${name}尾\"\n    return 1\n}\n");
        assert!(s.len() > 32768 && s.len() < 65536);
        std::fs::write(&file, &s)?;
        let (out, t) = run_driver(&exe, &root, "fstr", &file, "entry.at", "entry.at")?;
        let ok = out.contains("FSTR rc=") && out.contains("caps=2 diags=0");
        rows.push(format!(
            "{{\"kind\":\"fstr_cross_page\",\"bytes\":{},\"ok\":{ok},\"s\":{t:.4},\"out\":{out:?}}}",
            s.len()
        ));
        if !ok {
            return Err(format!("fstr_cross_page failed: {out}").into());
        }
    }

    let exe_bytes = std::fs::read(&exe)?;
    let summary = format!(
        "{{\"schema\":\"plan-1428-native/1\",\"driver_blake3\":\"{}\",\"build_s\":{build_s:.4},\"samples\":[{}]}}",
        blake3::hash(&exe_bytes),
        rows.join(",")
    );
    std::fs::write(root.join("summary.json"), &summary)?;
    println!("{summary}");
    Ok(())
}
