//! PLAN-1054 T-02 probe: the generational build lane.
//!
//! Given a prepared parent-generation toolchain directory (the Gen1
//! preparation layout: compile exe + manifests + bridge service + worker),
//! compile the WHOLE AAC subject tree S in project mode with the parent
//! Auto compiler, lower the typed MIR through the declared machine-backend
//! service (1051 bridge), link the next-generation native PE and validate
//! the selected entry before publishing a source-bound image and manifest.
//! The compiler entry also carries the admitted backend tools so it can
//! serve as the parent compiler of the next invocation.
//!
//! Usage:
//!   gen-next <parent-prep-dir> <child-output-dir> [run-budget-secs [--compiler-entry]]
//! The text and collections link legs use the prepared libraries identified
//! by `ACE_AAC_TEXT_LIB` and `ACE_AAC_COLLECTIONS_LIB`, respectively.
//!
//! Identity discipline: every parent tool is admitted from the preparation
//! manifests (digest-pinned) before use, same contract as `gen1-worker`.
//! The child manifest binds: S fingerprint (same whole-tree hash as the
//! Gen1 contract), child exe blake3, parent compile exe blake3, bridge
//! identity, the linked runtime library digest (if present), and the
//! observed boot exit or compiler-smoke ABC digest. Failures exit non-zero.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ace_aac_gen1_conformance::{
    COMPILE_DRIVER_SOURCE, COMPILE_EXE, COMPILE_MANIFEST, GEN1_MAIN_SOURCE, TOOLS_MANIFEST,
    WORKER_EXE,
};
use auto_tool_execution::{run_command_capture, ExitKind, TreeScope};

#[derive(Clone, Copy)]
enum Entry {
    Boot,
    Compiler,
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    let parent = PathBuf::from(args.next().unwrap_or_default());
    let child = PathBuf::from(args.next().unwrap_or_default());
    let budget_secs: u64 = match args.next() {
        Some(value) => value
            .to_str()
            .and_then(|value| value.parse().ok())
            .unwrap_or_else(|| usage()),
        None => 900,
    };
    let entry = match args.next() {
        None => Entry::Boot,
        Some(flag) if flag == "--compiler-entry" => Entry::Compiler,
        Some(_) => usage(),
    };
    if !parent.is_absolute() || !child.is_absolute() || budget_secs == 0 || args.next().is_some() {
        usage();
    }
    match run(&parent, &child, budget_secs, entry) {
        Ok(summary) => {
            println!("{summary}");
        }
        Err((code, detail)) => {
            eprintln!("gen-next {code}: {detail}");
            std::process::exit(1);
        }
    }
}

fn usage() -> ! {
    eprintln!(
        "usage: gen-next <parent-prep-dir> <child-output-dir> [run-budget-secs [--compiler-entry]]"
    );
    std::process::exit(2);
}

fn run(
    parent: &Path,
    child: &Path,
    budget_secs: u64,
    entry: Entry,
) -> Result<String, (&'static str, String)> {
    let budget = Duration::from_secs(budget_secs);

    let compile = ace_aac_gen1_conformance::admit_compile_from(parent)
        .map_err(|detail| ("gen-next.preparation", detail))?;
    let bridge_exe = parent.join(ace_aac_gen1_conformance::BRIDGE_EXE);
    // Admit parent identities from the preparation manifests.
    let tools_manifest = parent.join(ace_aac_gen1_conformance::TOOLS_MANIFEST);
    let tools = std::fs::read_to_string(&tools_manifest).map_err(|e| {
        (
            "gen-next.preparation",
            format!("read {tools_manifest:?}: {e}"),
        )
    })?;
    let bridge_digest = digest_file(&bridge_exe)
        .map_err(|e| ("gen-next.preparation", format!("read {bridge_exe:?}: {e}")))?;
    let compile_digest = digest_file(&compile)
        .map_err(|e| ("gen-next.preparation", format!("read {compile:?}: {e}")))?;
    let mut identity = tools.lines();
    if identity.next() != Some("ace-aac-bridge")
        || identity.next() != Some(bridge_digest.to_hex().as_str())
    {
        return Err((
            "gen-next.preparation",
            format!("{bridge_exe:?} identity differs from {tools_manifest:?}"),
        ));
    }

    // Materialize the whole subject S with entry source zero, followed by
    // sorted module stems, including the canonical synthesized sources.
    create_child_output(child).map_err(|e| ("gen-next.output", format!("{child:?}: {e}")))?;
    let project = child.join("s-project");
    std::fs::create_dir(&project).map_err(|e| ("gen-next.io", e.to_string()))?;
    let mut inventory: Vec<String> = Vec::new();
    let (subject, main_source) = match entry {
        Entry::Boot => (ace_aac_gen1_conformance::gen1_modules(), GEN1_MAIN_SOURCE),
        Entry::Compiler => (
            ace_aac_syntax_conformance::semantic_modules(),
            COMPILE_DRIVER_SOURCE,
        ),
    };
    for (stem, source) in subject {
        // The project inventory uses bare module stems.
        let module = stem.strip_suffix(".at").unwrap_or(&stem).to_string();
        std::fs::write(project.join(format!("{module}.at")), source.as_bytes())
            .map_err(|e| ("gen-next.io", e.to_string()))?;
        inventory.push(module);
    }
    // The subject tree imports the frozen standard library (`std.bytes`,
    // `std.text`, `std.conv`, `std.file`, `std.path`, `std.sysplat_win`,
    // `std.syscommon`, ...), so the project lane must carry the same std
    // closure the assembly lanes use. Modules ride the `std/<stem>` prefix
    // (the driver's owner-prefixed inventory form) under `<project>/std/`.
    // The Windows target keeps only the win32 platform family: the lane is
    // pinned to `Domains::windows`, so the linux platform modules are not
    // part of this target's closure.
    let std_dir = project.join("std");
    std::fs::create_dir_all(&std_dir).map_err(|e| ("gen-next.io", e.to_string()))?;
    for (stem, source) in ace_core::source::packages::stdlib_assembled_files()
        .into_iter()
        .chain(ace_core::source::packages::stdlib_sys_files())
    {
        let module = stem.strip_suffix(".at").unwrap_or(&stem).to_string();
        if is_linux_platform_module(&module) {
            continue;
        }
        std::fs::write(std_dir.join(format!("{module}.at")), source.as_bytes())
            .map_err(|e| ("gen-next.io", e.to_string()))?;
        inventory.push(format!("std/{module}"));
    }
    std::fs::write(project.join("main.at"), main_source.as_bytes())
        .map_err(|e| ("gen-next.io", e.to_string()))?;
    inventory.sort();
    inventory.insert(0, "main".to_string());
    let inventory_text = inventory.join("\n");
    let project_inputs = read_project_inputs(&project, &inventory)
        .map_err(|e| ("gen-next.io", format!("hash project inputs: {e}")))?;

    // 1. Parent-generation Auto compiler over the whole S, project mode.
    let (abc, compile_ms) = compile_project(&compile, &project, &inventory_text, child, budget)?;
    if project_inputs
        != read_project_inputs(&project, &inventory)
            .map_err(|e| ("gen-next.io", format!("recheck project inputs: {e}")))?
        || digest_file(&compile).map_err(|e| ("gen-next.io", e.to_string()))? != compile_digest
        || digest_file(&bridge_exe).map_err(|e| ("gen-next.io", e.to_string()))? != bridge_digest
    {
        return Err((
            "gen-next.identity",
            "project or admitted tools changed during compilation".into(),
        ));
    }

    // 2. Bridge exchange — the 1051 machine-backend service.
    let decoded =
        ace_av_core::abc::decode_abc(&abc).map_err(|e| ("gen-next.abc", format!("{e:?}")))?;
    let module = decoded.module;
    let (expected_schema, mode) = ace_aac_gen1_conformance::native_bridge_route_module(&module)
        .ok_or_else(|| ("gen-next.abc", format!("unsupported ABC family: {}", module.profile)))?;
    let domains = ace_aac_bridge::Domains::windows(mode);
    let inputs = ace_aac_bridge::InputIdentity {
        source: *project_inputs.source.as_bytes(),
        grammar: *project_inputs.grammar.as_bytes(),
        passes: digest_parts(
            "aac-gen-next passes v1",
            [
                compile_digest.as_bytes().as_slice(),
                b"project;system=Windows;typed=1;artifact=mir+abc",
                expected_schema.as_bytes(),
            ],
        )
        .into(),
        stdlib: *project_inputs.stdlib.as_bytes(),
        dependencies: digest_parts(
            "aac-gen-next dependencies v1",
            [
                bridge_digest.as_bytes().as_slice(),
                include_bytes!("../../../../Cargo.lock").as_slice(),
                domains.build.as_bytes(),
                domains.host.as_bytes(),
                domains.target.as_bytes(),
                domains.abi.as_bytes(),
                domains.execution.as_bytes(),
            ],
        )
        .into(),
    };
    let request_digest = digest_parts(
        "aac-gen-next request v1",
        [
            inputs.source.as_slice(),
            inputs.grammar.as_slice(),
            inputs.passes.as_slice(),
            inputs.stdlib.as_slice(),
            inputs.dependencies.as_slice(),
            blake3::hash(&abc).as_bytes().as_slice(),
        ],
    );
    let request = ace_aac_bridge::Request {
        id: request_digest.as_bytes()[..16]
            .try_into()
            .expect("16-byte request id"),
        mode,
        domains,
        inputs,
        owner: if module.owner.module.is_empty() {
            "aac1054.gen-next".to_string()
        } else {
            module.owner.module.clone()
        },
        mir_schema: expected_schema.to_string(),
        options: ace_aac_bridge::Options {
            remaining_ms: budget.as_millis().min(u128::from(u32::MAX)) as u32,
            ..Default::default()
        },
        capabilities: module.capabilities.clone(),
        external_provider: None,
        globals: module
            .globals
            .iter()
            .map(|global| ace_aac_bridge::WireGlobal {
                name: global.name.clone(),
                ty: global.ty,
                mutable: global.mutable,
            })
            .collect(),
        initializers: module.init.clone(),
    };
    let bridge =
        ace_aac_bridge::Client::new(&bridge_exe).map_err(|e| ("gen-next.bridge", e.to_string()))?;
    let (response, bytes) = bridge
        .run(&request, &abc)
        .map_err(|e| ("gen-next.bridge", e.to_string()))?;
    let ace_aac_bridge::Outcome::Objects {
        units,
        wrapper,
        runtime,
        ..
    } = response.outcome
    else {
        return Err((
            "gen-next.bridge",
            format!("not an object bundle: {:?}", response.outcome),
        ));
    };
    let mut remaining = bytes.as_slice();
    let mut objects = Vec::new();
    for object in units {
        let Some((unit, rest)) = remaining.split_at_checked(object.len as usize) else {
            return Err(("gen-next.bridge", "truncated object bundle".into()));
        };
        objects.push(ace_native::link_driver::ObjectInput {
            name: object.symbol,
            bytes: unit.to_vec(),
        });
        remaining = rest;
    }

    // 3. Link the child-generation native PE.
    let libraries = ace_aac_gen1_conformance::native_runtime_libraries(runtime)
        .map_err(|detail| ("gen-next.link", detail))?;
    let runtime_identity = match libraries.first() {
        Some(library) => {
            let bytes = std::fs::read(library).map_err(|e| ("gen-next.link", e.to_string()))?;
            blake3::hash(&bytes).to_hex().to_string()
        }
        None => "none".to_owned(),
    };
    let image = ace_native::link_driver::link_only_with_stack(
        &objects,
        remaining,
        &wrapper.symbol,
        &child.join("link"),
        &libraries,
        "aac1054-gen-next",
        ace_native::link_driver::COMPILER_STACK_RESERVE,
    )
    .map_err(|e| ("gen-next.link", format!("{e:?}")))?;
    // Validate the entry before making its image and identity manifest visible.
    let (target_exe, manifest_name, fingerprint, validation) = match entry {
        Entry::Boot => (
            "aac1054-gen2.exe",
            "gen2.manifest",
            ace_aac_gen1_conformance::gen1_fingerprint(),
            format!("boot-exit={}", check_boot_image(&image.exe_path, budget)?),
        ),
        Entry::Compiler => {
            let validation =
                check_compiler_image(&image.exe_path, &child.join("compiler-smoke"), budget)?;
            carry_compiler_tools(parent, child, &tools)?;
            (
                COMPILE_EXE,
                COMPILE_MANIFEST,
                ace_aac_gen1_conformance::compile_fingerprint(),
                format!("compiler-smoke={validation}"),
            )
        }
    };
    let child_exe = child.join(target_exe);
    let child_digest = digest_file(&image.exe_path).map_err(|e| ("gen-next.io", e.to_string()))?;
    let link_digest =
        digest_file(&image.receipt_path).map_err(|e| ("gen-next.io", e.to_string()))?;
    let manifest = format!(
        "{}\n{}\n{}\n{}\n{}\nlink-receipt={}\n{}\nbridge-source={}\nbridge-grammar={}\nbridge-passes={}\nbridge-stdlib={}\nbridge-dependencies={}\nabc={}",
        fingerprint,
        child_digest,
        compile_digest,
        bridge_digest,
        runtime_identity,
        link_digest,
        validation,
        blake3::Hash::from(request.inputs.source),
        blake3::Hash::from(request.inputs.grammar),
        blake3::Hash::from(request.inputs.passes),
        blake3::Hash::from(request.inputs.stdlib),
        blake3::Hash::from(request.inputs.dependencies),
        blake3::hash(&abc),
    );
    let staged_manifest = image.receipt_path.with_extension(manifest_name);
    std::fs::write(&staged_manifest, manifest).map_err(|e| ("gen-next.io", e.to_string()))?;
    let candidate = ace_native::link_driver::PeLink {
        exe_path: image.exe_path,
        receipt_path: staged_manifest,
    };
    ace_native::link_driver::publish_products(&candidate, &child_exe, &child.join(manifest_name))
        .map_err(|e| ("gen-next.publish", format!("{e:?}")))?;

    Ok(format!(
        "gen-next {validation}: compile_ms={compile_ms} abc={}B objects={} child={}",
        abc.len(),
        objects.len(),
        child_exe.display(),
    ))
}

fn compile_project(
    exe: &Path,
    project: &Path,
    inventory: &str,
    output: &Path,
    budget: Duration,
) -> Result<(Vec<u8>, u128), (&'static str, String)> {
    let started = std::time::Instant::now();
    let report = output.join("compile-report.txt");
    let abc = output.join("s.abc");
    let mut cmd = Command::new(exe);
    // The stage driver also exposes CT, replay and fault controls. Give
    // this invocation only its selected project compiler environment.
    cmd.env_clear();
    if let Some(system_root) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", system_root);
    }
    cmd.current_dir(project)
        // These are RUNNER budgets for the parent compiler's own execution
        // (the A2X runtime meters the driver's list/call work in work units,
        // and the semantic lane meters its own fuel in steps). Measured
        // 2026-11-24 on the paged S (1,619,040B in 67 modules): 64 MiB WU
        // exhausts in ~1s, and the project load reaches the per-module
        // admission refusal after 316s at 2 GiB steps / 2 TiB WU. The frozen
        // 1044 contract budgets still govern the programs the driver
        // COMPILES; these knobs only size the driver's own observation
        // window (plan §5/r57-r58 already record that distinction).
        .env("A2X_RT_BUDGET", "2199023255552")
        .env("AAC1047_STEPS", "2000000000")
        .env("AAC1047_PROJECT", project)
        .env("AAC1047_PACKAGE", "app")
        .env("AAC1047_SYS_TARGET", "Windows")
        .env("AAC1047_INVENTORY", inventory)
        .env("AAC1047_OUTPUT", &report)
        .env("AAC1047_TYPED", "1")
        .env("AAC1047_HIR", "mir")
        .env("AAC1055_ABC", &abc);
    let run = run_command_capture(cmd, TreeScope::ProcessTree, Some(budget))
        .map_err(|e| ("gen-next.compile", e.to_string()))?;
    let compile_ms = started.elapsed().as_millis();
    if !matches!(run.kind, ExitKind::Success) {
        return Err((
            "gen-next.compile",
            format!(
                "compiler exited {:?} after {compile_ms}ms: {}",
                run.kind,
                run.stderr_lossy().unwrap_or_default()
            ),
        ));
    }
    let report = std::fs::read_to_string(report).map_err(|error| {
        let stdout = run.stdout_lossy().unwrap_or_default();
        let stderr = run.stderr_lossy().unwrap_or_default();
        let code = match (error.kind(), stdout.trim()) {
            (std::io::ErrorKind::NotFound, "trap:Budget") => "gen-next.resource",
            (std::io::ErrorKind::NotFound, _) => "gen-next.compile",
            _ => "gen-next.io",
        };
        (
            code,
            format!(
                "read compile report after {compile_ms}ms: {error}; stdout={:?}; stderr={:?}",
                stdout.trim(),
                stderr.trim()
            ),
        )
    })?;
    let bytes = match std::fs::read(abc) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err((
                "gen-next.refused",
                format!("no ABC produced; report head: {}", report.trim_end()),
            ));
        }
        Err(e) => return Err(("gen-next.io", format!("read ABC: {e}"))),
    };
    if report.trim_end() != format!("MIR aac.base-mir/1 {}", bytes.len()) {
        return Err((
            "gen-next.report",
            "compile report does not bind the produced ABC length".into(),
        ));
    }
    Ok((bytes, compile_ms))
}

fn check_boot_image(image: &Path, budget: Duration) -> Result<i32, (&'static str, String)> {
    let mut spec = auto_tool_execution::ExecutionSpec::new([std::ffi::OsStr::new(image)]);
    spec.tree_scope = TreeScope::ProcessTree;
    let result = auto_tool_execution::run_bounded(
        &spec,
        &auto_tool_execution::BoundedPolicy {
            exec_deadline: budget,
            cleanup_deadline: std::time::Duration::from_secs(5),
            stdout_cap: Some(4096),
            stderr_cap: Some(4096),
        },
    )
    .map_err(|e| ("gen-next.run", e.to_string()))?;
    let exit_code = match result.kind {
        ExitKind::Success => 0,
        ExitKind::Failure(code) => code,
        other => return Err(("gen-next.run", format!("unexpected exit kind {other:?}"))),
    };
    check_boot_exit(exit_code)?;
    Ok(exit_code)
}

fn check_compiler_image(
    image: &Path,
    smoke: &Path,
    budget: Duration,
) -> Result<blake3::Hash, (&'static str, String)> {
    use ace_av_core::contract::{ExecOutcome, Value, MIR_DATA_SCHEMA};
    use ace_av_core::mir::OwnerScope;

    std::fs::create_dir(smoke).map_err(|e| ("gen-next.compiler-smoke", e.to_string()))?;
    std::fs::write(smoke.join("main.at"), "fn main() int { return 42 }\n")
        .map_err(|e| ("gen-next.compiler-smoke", e.to_string()))?;
    let bytes = compile_project(image, smoke, "main", smoke, budget)?.0;
    let decoded = ace_av_core::decode_abc(&bytes)
        .map_err(|error| ("gen-next.compiler-smoke", format!("{error:?}")))?;
    let owner = OwnerScope {
        schema: MIR_DATA_SCHEMA.into(),
        module: "app.main".into(),
    };
    let checked = ace_av_core::verify_abc(decoded, &owner)
        .map_err(|error| ("gen-next.compiler-smoke", format!("{error:?}")))?;
    let (outcome, _) = ace_av_core::execute(&checked, &Default::default(), &Default::default());
    if !matches!(
        outcome,
        ExecOutcome::Success {
            value: Value::I32(42),
            ..
        }
    ) {
        return Err((
            "gen-next.compiler-smoke",
            format!("expected 42, observed {outcome:?}"),
        ));
    }
    Ok(blake3::hash(&bytes))
}

fn carry_compiler_tools(
    parent: &Path,
    output: &Path,
    manifest: &str,
) -> Result<(), (&'static str, String)> {
    use ace_aac_gen1_conformance::BRIDGE_EXE;

    let mut entries = manifest.lines();
    for (label, file) in [("ace-aac-bridge", BRIDGE_EXE), ("gen1-worker", WORKER_EXE)] {
        let kind = entries.next();
        let digest = entries.next();
        if kind != Some(label) || entries.next().is_none() {
            return Err((
                "gen-next.preparation",
                format!("missing prepared {label} identity"),
            ));
        }
        let bytes = std::fs::read(parent.join(file))
            .map_err(|e| ("gen-next.preparation", e.to_string()))?;
        if digest != Some(blake3::hash(&bytes).to_hex().as_str()) {
            return Err((
                "gen-next.preparation",
                format!("prepared {label} digest differs"),
            ));
        }
        std::fs::write(output.join(file), bytes).map_err(|e| ("gen-next.io", e.to_string()))?;
    }
    std::fs::write(output.join(TOOLS_MANIFEST), manifest)
        .map_err(|e| ("gen-next.io", e.to_string()))
}

fn create_child_output(child: &Path) -> std::io::Result<()> {
    if let Some(parent) = child.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::create_dir(child)
}

fn digest_file(path: &Path) -> std::io::Result<blake3::Hash> {
    Ok(blake3::hash(&std::fs::read(path)?))
}

fn framed_part(hash: &mut blake3::Hasher, bytes: &[u8]) {
    hash.update(&(bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
}

fn digest_parts<'a>(domain: &str, parts: impl IntoIterator<Item = &'a [u8]>) -> blake3::Hash {
    let mut hash = blake3::Hasher::new_derive_key(domain);
    for part in parts {
        framed_part(&mut hash, part);
    }
    hash.finalize()
}

#[derive(PartialEq, Eq)]
struct ProjectInputs {
    source: blake3::Hash,
    grammar: blake3::Hash,
    stdlib: blake3::Hash,
}

fn read_project_inputs(project: &Path, inventory: &[String]) -> std::io::Result<ProjectInputs> {
    let mut source = blake3::Hasher::new_derive_key("aac-gen-next project v1");
    let mut stdlib = blake3::Hasher::new_derive_key("aac-gen-next stdlib v1");
    let mut grammar = None;
    for module in inventory {
        let bytes = std::fs::read(project.join(format!("{module}.at")))?;
        let hash = if module.starts_with("std/") {
            &mut stdlib
        } else {
            &mut source
        };
        framed_part(hash, module.as_bytes());
        framed_part(hash, &bytes);
        if module == "syntax_grammar_data" {
            grammar = Some(digest_parts("aac-gen-next grammar v1", [bytes.as_slice()]));
        }
    }
    let grammar = grammar.ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidData, "missing grammar module")
    })?;
    Ok(ProjectInputs {
        source: source.finalize(),
        grammar,
        stdlib: stdlib.finalize(),
    })
}

/// A module of the Linux platform family (`std.sysplat_lnx`,
/// `std.sysplat_lnx_proc`, ...). The public sys modules select the Windows
/// or the Linux family with `#in sys is current { ... }`, so a Windows-lane
/// project must drop the WHOLE Linux family: keeping one of its members
/// while dropping the one it imports is a `source.module-missing` refusal.
/// (PLAN-1233 split the piped-process helper into `sysplat_lnx_proc`, which
/// the earlier `_lnx` suffix test did not match.)
fn is_linux_platform_module(module: &str) -> bool {
    module.starts_with("sysplat_lnx")
}

fn check_boot_exit(observed: i32) -> Result<(), (&'static str, String)> {
    let expected = ace_aac_gen1_conformance::expected_boot_reduction();
    if observed != expected {
        return Err((
            "gen-next.boot",
            format!("boot exit {observed} differs from independent reference {expected}"),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn bridge_identity_distinguishes_module_boundaries_and_component_roles() {
        use super::digest_parts;

        let input = digest_parts("aac-gen-next project v1", [&b"abc"[..], &b"d"[..]]);
        let shifted = digest_parts("aac-gen-next project v1", [&b"ab"[..], &b"cd"[..]]);
        let stdlib = digest_parts("aac-gen-next stdlib v1", [&b"abc"[..], &b"d"[..]]);
        assert_ne!(input, shifted);
        assert_ne!(input, stdlib);
    }

    #[test]
    fn windows_lane_drops_the_whole_linux_platform_family() {
        use super::is_linux_platform_module;

        for linux in ["sysplat_lnx", "sysplat_lnx_proc", "sysplat_lnx_anything"] {
            assert!(is_linux_platform_module(linux), "{linux} is a Linux platform module");
        }
        for windows in [
            "sysplat_win",
            "sysplat_win_proc",
            "process",
            "tty",
            "signal",
            "syscommon",
            "lnx_helper",
        ] {
            assert!(
                !is_linux_platform_module(windows),
                "{windows} is not a Linux platform module"
            );
        }
    }

    #[test]
    #[ignore = "requires an admitted compiler preparation"]
    fn compiler_image_must_emit_and_run_the_independent_probe() {
        let root = std::path::PathBuf::from(
            std::env::var_os("AAC1053_GEN1_DIR").expect("Gen1 preparation"),
        );
        let compiler =
            ace_aac_gen1_conformance::admit_compile_from(&root).expect("admitted compiler");
        let output = ace_aac_gen1_conformance::scratch("gen-next-compiler-image");
        let budget = std::time::Duration::from_secs(5);
        let accepted = super::check_compiler_image(&compiler, &output.join("good"), budget)
            .expect("the compiler image must produce independently verified ABC");
        assert_eq!(
            accepted,
            super::digest_file(&output.join("good/s.abc")).unwrap()
        );
        let boot = root.join(ace_aac_gen1_conformance::GEN1_EXE);
        let failure = super::check_compiler_image(&boot, &output.join("boot"), budget).unwrap_err();
        assert_eq!(failure.0, "gen-next.compile");
    }

    #[test]
    fn changed_boot_result_refuses_before_publication() {
        let expected = ace_aac_gen1_conformance::expected_boot_reduction();
        assert!(super::check_boot_exit(expected).is_ok());
        let failure = super::check_boot_exit(expected ^ 1).unwrap_err();
        assert_eq!(failure.0, "gen-next.boot");
    }
}
