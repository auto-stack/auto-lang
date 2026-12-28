//! PLAN-1053 T-02 conformance: the Gen1 native AAC executable.
//!
//! Daily lane — consumes the prepared executable via `AAC1053_GEN1_DIR`
//! (built by the explicit `prepare-gen1` build/integration lane, never
//! inside these tests).
//!
//! Boot parity oracle: the exit code is the wrap32 FNV-1a reduction of the
//! boot entry's per-subsystem observables. The expected reduction is
//! derived independently in the Rust boot oracle — quoted contract constants, the
//! frozen schema bytes, a SHA-256 reference (sha2), and the documented
//! blake3 identity framing (PLAN-1056 `digest.identity_hex2` /
//! PLAN-1052 `store.axis2` shapes). No expected value is copied from Auto
//! output (aac-support / aac-host precedent). The whole-subject program
//! cannot run on the AV lane within the frozen verify-analysis budget
//! (one lowered subject function needs ~34 MiB > the frozen 16 MiB), so the
//! independent oracle is the contract mirror, exactly as the 1046 lane uses
//! its Rust front door as the same-source oracle.

use std::process::Command;
use std::time::Instant;

use ace_aac_gen1_conformance::{
    expected_boot_reduction, gen1_fingerprint, pe, prepared_bridge, prepared_compile,
    prepared_gen1, prepared_worker, run_compile_case, run_gen1_boot, scratch, DRIVER_MANIFEST,
    GEN1_EXE,
};
#[cfg_attr(
    all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"),
    ignore = "requires the Windows PE boot image, runtime or provider"
)]
#[test]
fn gen1_boot_native_matches_independent_reference() {
    let started = Instant::now();
    let exe = prepared_gen1().expect("prepared Gen1 exe (run prepare-gen1, set AAC1053_GEN1_DIR)");
    let expected = expected_boot_reduction();
    let observed = run_gen1_boot(exe).expect("run Gen1 boot");
    assert_eq!(
        observed, expected,
        "native Gen1 boot reduction must equal the independently derived contract reduction"
    );
    assert_ne!(observed, 0, "boot reduction must not degenerate to zero");
    eprintln!(
        "gen1 boot parity: exit={observed} in {:?} (<=10s gate)",
        started.elapsed()
    );
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "gen1 boot case exceeded the 10-second gate: {:?}",
        started.elapsed()
    );
}

#[cfg_attr(
    all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"),
    ignore = "requires the Windows PE boot image, runtime or provider"
)]
#[test]
fn gen1_exe_is_a_pe_with_manifest_identity() {
    let started = Instant::now();
    let exe = prepared_gen1().expect("prepared Gen1 exe");
    let bytes = std::fs::read(exe).expect("read Gen1 exe");
    assert_eq!(&bytes[..2], b"MZ", "Gen1 executable must be a Windows PE");
    let manifest = std::fs::read_to_string(exe.parent().expect("exe parent").join(DRIVER_MANIFEST))
        .expect("read manifest");
    let mut fields = manifest.lines();
    assert_eq!(
        fields.next().map(|s| s.to_owned()),
        Some(gen1_fingerprint().to_hex().to_string()),
        "manifest fingerprint must bind the current whole-tree source identity"
    );
    assert_eq!(
        fields.next().map(|s| s.to_owned()),
        Some(blake3::hash(&bytes).to_hex().to_string()),
        "manifest executable digest must match the executable bytes"
    );
    let runtime_id = fields.next().expect("manifest runtime identity line");
    assert!(!runtime_id.is_empty());
    let tool = fields.next().expect("manifest tool identity line");
    if ace_aac_gen1_conformance::WINDOWS_MSVC {
        use ace_aac_gen1_conformance::{admit_consumer, expected_mode_from_env};
        assert_eq!(tool, "windows-gen0-ac-boot|target=x86_64-pc-windows-msvc");
        assert_eq!(fields.next(), None, "unexpected boot identity suffix");
        blake3::Hash::from_hex(runtime_id).expect("boot runtime BLAKE3");
        // Boot uses direct AC. Only the release compiler uses rustc.
        let (_, compiler) = admit_consumer(
            exe.parent().expect("prep root"),
            expected_mode_from_env().expect("valid consumer mode"),
        )
        .expect("admit the corresponding Gen1 preparation");
        assert_eq!(runtime_id, compiler.runtime_identity);
        if compiler.mode.as_deref() == Some("release") {
            assert!(compiler.tool_identity.starts_with("rustc "));
        }
    } else {
        assert!(
            tool.contains("rustc"),
            "tool identity must record the linker toolchain"
        );
    }
    eprintln!(
        "gen1 identity: {} bytes, PE ok, manifest ok, {:?}",
        bytes.len(),
        started.elapsed()
    );
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "identity case exceeded the 10-second gate"
    );
}

#[test]
fn gen1_compile_entry_runs_pipeline_and_reports_stages() {
    let started = Instant::now();
    let exe = prepared_compile()
        .expect("prepared Gen1 compile exe (run prepare-gen1, set AAC1053_GEN1_DIR)");
    let root = scratch("compile-entry");
    let input = root.join("input.at");
    let output = root.join("report.txt");
    let abc = root.join("closure.abc");
    std::fs::write(&input, "fn main() int { return 2 + 3 * 4 }\n").expect("write input");

    // Positive: the corpus baseline program lowers to typed MIR; the
    // report header is the frozen "MIR aac.base-mir/1 <n>" shape and the
    // ABC byte count must equal the reported length (never emit-as-run).
    let (report, abc) =
        run_compile_case(exe, &input, &output, "mir", Some(&abc)).expect("run Gen1 compile (mir)");
    let header = "MIR aac.base-mir/1 ";
    let reported = report
        .strip_prefix(header)
        .and_then(|rest| rest.trim().parse::<usize>().ok())
        .unwrap_or_else(|| panic!("MIR report header mismatch: {report:?}"));
    let bytes = abc.expect("mir mode must emit ABC bytes");
    assert_eq!(
        bytes.len(),
        reported,
        "reported ABC length must equal the emitted bytes (emit-as-run is a failure)"
    );
    assert!(bytes.len() > 44, "ABC closure must carry its header");

    // Determinism: same input, fresh run, byte-identical closure identity.
    let abc2_path = root.join("closure2.abc");
    let (report2, abc2) = run_compile_case(exe, &input, &output, "mir", Some(&abc2_path))
        .expect("rerun Gen1 compile (mir)");
    assert_eq!(report, report2, "compile report must be deterministic");
    assert_eq!(
        bytes,
        abc2.expect("second ABC"),
        "same source must lower to byte-identical ABC"
    );

    // Negative: an Auto-semantic error is refused at its stage with the
    // contract diagnostic naming (never a silent empty success).
    let bad = root.join("bad.at");
    std::fs::write(&bad, "fn main() int { return missing_name }\n").expect("write bad input");
    let (bad_report, bad_abc) = run_compile_case(exe, &bad, &output, "verify", None)
        .expect("run Gen1 compile (bad source)");
    assert!(
        bad_report.starts_with("ERROR "),
        "invalid source must report ERROR, got {bad_report:?}"
    );
    assert!(
        bad_report.contains("bind.unresolved") || bad_report.contains("type."),
        "diagnostic must name the frozen stage/code, got {bad_report:?}"
    );
    assert!(bad_abc.is_none());
    eprintln!(
        "gen1 compile entry ok in {:?} (<=10s gate)",
        started.elapsed()
    );
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "compile-entry case exceeded the 10-second gate"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[cfg_attr(
    all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"),
    ignore = "requires the Windows PE boot image, runtime or provider"
)]
#[test]
fn gen1_end_to_end_source_to_real_pe_exit() {
    let started = Instant::now();
    let exe = prepared_compile()
        .expect("prepared Gen1 compile exe (run prepare-gen1, set AAC1053_GEN1_DIR)");
    let root = scratch("gen1-e2e");
    let input = root.join("input.at");
    let output = root.join("report.txt");
    let abc_path = root.join("closure.abc");
    std::fs::write(&input, "fn main() int { return 2 + 3 * 4 }\n").expect("write input");

    // 1. The Gen1 compiler (whole-subject Auto exe) lowers the corpus
    //    baseline program to its typed MIR ABC closure.
    let (_report, abc) = run_compile_case(exe, &input, &output, "mir", Some(&abc_path))
        .expect("Gen1 compile to ABC");
    let abc = abc.expect("mir mode must emit ABC");

    // 2. The ABC rides the 1051 bridge service (explicit machine backend,
    //    spawned as its own process) and comes back as a COFF object bundle.
    let decoded = ace_av_core::abc::decode_abc(&abc).expect("decode the Gen1 ABC");
    let module = decoded.module;
    // The bridge admits the request against the schema DERIVED FROM THE ABC
    // PROFILE (the driver's own owner schema is its private artifact id,
    // not the wire schema) — mirror the bridge's expectation exactly.
    use ace_av_core::contract::*;
    let expected_schema: &str = match module.profile.as_str() {
        AV_PROFILE => MIR_SCHEMA,
        AV_DATA_PROFILE => MIR_DATA_SCHEMA,
        AV_OWNED_PROFILE => MIR_OWNED_SCHEMA,
        AV_COLLECTIONS_PROFILE => MIR_COLLECTIONS_SCHEMA,
        AV_CLOSURES_PROFILE => MIR_CLOSURES_SCHEMA,
        AV_DYNAMIC_PROFILE => MIR_DYNAMIC_SCHEMA,
        AV_ENTRY_UNIT_PROFILE => MIR_ENTRY_UNIT_SCHEMA,
        AV_HOST_CONSOLE_PROFILE => MIR_HOST_CONSOLE_SCHEMA,
        other => panic!("unsupported ABC profile family: {other}"),
    };
    let mode = ace_aac_bridge::Mode::NativeObjects;
    let request = ace_aac_bridge::Request {
        id: blake3::hash(b"aac1053-gen1-e2e").as_bytes()[..16]
            .try_into()
            .expect("16-byte request id"),
        mode,
        domains: ace_aac_bridge::Domains::windows(mode),
        inputs: ace_aac_bridge::InputIdentity {
            source: *blake3::hash(&std::fs::read(&input).expect("read input")).as_bytes(),
            grammar: *blake3::hash(expected_schema.as_bytes()).as_bytes(),
            passes: [3; 32],
            stdlib: [4; 32],
            dependencies: [5; 32],
        },
        // The 1047 driver's ABC carries an empty owner module name; the
        // bridge requires a non-empty admitted owner — declare this
        // request's owner identity explicitly.
        owner: if module.owner.module.is_empty() {
            "aac1053.gen1.e2e".to_string()
        } else {
            module.owner.module.clone()
        },
        mir_schema: expected_schema.to_string(),
        options: ace_aac_bridge::Options {
            remaining_ms: 7000,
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
    let bridge = ace_aac_bridge::Client::new(prepared_bridge().expect("prepared bridge tool"))
        .expect("bridge client");
    let (response, bytes) = bridge.run(&request, &abc).expect("bridge exchange");
    let ace_aac_bridge::Outcome::Objects {
        units,
        wrapper,
        runtime,
        ..
    } = response.outcome
    else {
        panic!(
            "expected a linked-program object bundle: {:?}",
            response.outcome
        );
    };
    assert_eq!(
        runtime,
        ace_aac_bridge::NativeRuntime::None,
        "the scalar baseline must not pull a runtime library"
    );

    // 3. Parent-side link of the service-returned objects into a real PE.
    let mut remaining = bytes.as_slice();
    let mut objects = Vec::new();
    for object in units {
        let (unit, rest) = remaining.split_at(object.len as usize);
        objects.push(ace_native::link_driver::ObjectInput {
            name: object.symbol,
            bytes: unit.to_vec(),
        });
        remaining = rest;
    }
    assert_eq!(remaining.len(), wrapper.len as usize);
    let image = ace_native::link_driver::link_only(
        &objects,
        remaining,
        &wrapper.symbol,
        &root.join("link"),
        &[],
        "aac1053-gen1-e2e",
    )
    .expect("link the bridge objects");

    // 4. The real machine product runs with the corpus oracle: exit 14.
    let mut spec = auto_tool_execution::ExecutionSpec::new([std::ffi::OsStr::new(&image.exe_path)]);
    spec.tree_scope = auto_tool_execution::TreeScope::ProcessTree;
    let result = auto_tool_execution::run_bounded(
        &spec,
        &auto_tool_execution::BoundedPolicy {
            exec_deadline: std::time::Duration::from_secs(4),
            cleanup_deadline: std::time::Duration::from_secs(1),
            stdout_cap: Some(4096),
            stderr_cap: Some(4096),
        },
    )
    .expect("run the Gen1-produced PE");
    assert_eq!(
        result.kind,
        auto_tool_execution::ExitKind::Failure(14),
        "the Gen1-compiled corpus baseline must exit 14, stderr={:?}",
        result
            .stderr
            .as_deref()
            .map(|b| String::from_utf8_lossy(b).into_owned())
    );
    eprintln!(
        "gen1 end-to-end (compile->bridge->link->run) ok in {:?} (<=10s gate)",
        started.elapsed()
    );
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "end-to-end case exceeded the 10-second gate"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// Outcome of one Gen1 chain ride for a corpus probe.
enum ChainOutcome {
    /// The real PE ran; carries its exit code.
    Ran(i32),
    /// The Auto pipeline refused BEFORE the backend (a language/lower
    /// diagnostic report, never a silent empty success) or produced no
    /// ABC closure; carries the refusal head for named-gap accounting.
    Refused(String),
}

/// Run one single-file source through the whole Gen1 chain.
fn gen1_chain_exit(
    compile: &std::path::Path,
    source: &[u8],
    tag: &str,
) -> Result<ChainOutcome, String> {
    use auto_tool_execution::{BoundedPolicy, ExecutionSpec, ExitKind, TreeScope};
    let root = scratch(tag);
    let input = root.join("main.at");
    let output = root.join("report.txt");
    let abc_path = root.join("closure.abc");
    std::fs::write(&input, source).map_err(|e| format!("write pilot input: {e}"))?;
    let (report, abc) = run_compile_case(compile, &input, &output, "mir", Some(&abc_path))
        .map_err(|e| format!("Gen1 compile: {e}"))?;
    let Some(abc) = abc else {
        // No ABC closure: classify the refusal from the frozen report
        // (a named stage diagnostic, never a silent empty success).
        return Ok(ChainOutcome::Refused(report.trim_end().to_string()));
    };
    let decoded = ace_av_core::abc::decode_abc(&abc).map_err(|e| format!("decode ABC: {e:?}"))?;
    let module = decoded.module;
    let (expected_schema, mode) = ace_aac_gen1_conformance::native_bridge_route_module(&module)
        .ok_or_else(|| format!("unsupported ABC profile family: {}", module.profile))?;
    let request = ace_aac_bridge::Request {
        id: blake3::hash(tag.as_bytes()).as_bytes()[..16]
            .try_into()
            .expect("16-byte request id"),
        mode,
        domains: ace_aac_bridge::Domains::windows(mode),
        inputs: ace_aac_bridge::InputIdentity {
            source: *blake3::hash(source).as_bytes(),
            grammar: *blake3::hash(expected_schema.as_bytes()).as_bytes(),
            passes: [3; 32],
            stdlib: [4; 32],
            dependencies: [5; 32],
        },
        owner: if module.owner.module.is_empty() {
            tag.to_string()
        } else {
            module.owner.module.clone()
        },
        mir_schema: expected_schema.to_string(),
        options: ace_aac_bridge::Options {
            remaining_ms: 7000,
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
    let bridge = ace_aac_bridge::Client::new(
        prepared_bridge().map_err(|e| format!("prepared bridge: {e}"))?,
    )
    .map_err(|e| format!("bridge client: {e}"))?;
    let (response, bytes) = bridge
        .run(&request, &abc)
        .map_err(|e| format!("bridge exchange: {e}"))?;
    let ace_aac_bridge::Outcome::Objects {
        units,
        wrapper,
        runtime,
        ..
    } = response.outcome
    else {
        return Err(format!("expected an object bundle: {:?}", response.outcome));
    };
    let mut remaining = bytes.as_slice();
    let mut objects = Vec::new();
    for object in units {
        let (unit, rest) = remaining
            .split_at_checked(object.len as usize)
            .ok_or("object bundle truncated")?;
        objects.push(ace_native::link_driver::ObjectInput {
            name: object.symbol,
            bytes: unit.to_vec(),
        });
        remaining = rest;
    }
    let libraries = ace_aac_gen1_conformance::native_runtime_libraries(runtime)
        .map_err(|e| format!("runtime library: {e}"))?;
    let image = ace_native::link_driver::link_only(
        &objects,
        remaining,
        &wrapper.symbol,
        &root.join("link"),
        &libraries,
        tag,
    )
    .map_err(|e| format!("link: {e:?}"))?;
    let mut spec = ExecutionSpec::new([std::ffi::OsStr::new(&image.exe_path)]);
    spec.tree_scope = TreeScope::ProcessTree;
    let result = auto_tool_execution::run_bounded(
        &spec,
        &BoundedPolicy {
            exec_deadline: std::time::Duration::from_secs(4),
            cleanup_deadline: std::time::Duration::from_secs(1),
            stdout_cap: Some(4096),
            stderr_cap: Some(4096),
        },
    )
    .map_err(|e| format!("run PE: {e}"))?;
    let _ = std::fs::remove_dir_all(&root);
    match result.kind {
        ExitKind::Success => Ok(ChainOutcome::Ran(0)),
        ExitKind::Failure(code) => Ok(ChainOutcome::Ran(code)),
        other => Err(format!("unexpected exit kind {other:?}")),
    }
}

#[cfg_attr(
    all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"),
    ignore = "requires the Windows PE boot image, runtime or provider"
)]
#[test]
fn gen1_corpus_sweep_ac_native_probes() {
    let started = Instant::now();
    let compile = prepared_compile()
        .expect("prepared Gen1 compile exe (run prepare-gen1, set AAC1053_GEN1_DIR)");
    // The 1078 shared language corpus: every declared `ac-native` probe
    // (AV-ONLY-1078-1096 #ignore markers) executes through the Gen1 chain
    // and must match the corpus' frozen exit oracle on the SAME source
    // bytes the AV/A2R checks consume. Coverage grows by corpus authoring
    // (new probes are picked up by the sweep automatically).
    let corpus_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/auto-lang/test/cases/language");
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("read corpus dir") {
            let path = entry.expect("corpus entry").path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "ad") {
                out.push(path);
            }
        }
    }
    walk(&corpus_root, &mut files);
    files.sort();
    let limits = auto_test_case::admission::Limits::defaults();
    let mut skipped = 0usize;
    struct SweepProbe {
        file_idx: usize,
        id: String,
        expected: i32,
        bytes: Vec<u8>,
    }
    let mut file_rels: Vec<String> = Vec::with_capacity(files.len());
    let mut probes: Vec<SweepProbe> = Vec::new();
    for (file_idx, case_file) in files.iter().enumerate() {
        let rel = case_file
            .strip_prefix(&corpus_root)
            .expect("corpus-relative path")
            .to_string_lossy()
            .replace('\\', "/");
        file_rels.push(rel.clone());
        let bytes = std::fs::read(case_file).expect("read the corpus case file");
        let doc = auto_test_case::document::CaseDocument::parse(&bytes)
            .unwrap_or_else(|e| panic!("{rel}: the corpus document must parse: {e:?}"));
        let cases = auto_test_case::author::decode_document(&doc, &rel, &limits)
            .unwrap_or_else(|e| panic!("{rel}: the corpus cases must decode: {e}"));
        for authored in &cases {
            // The corpus suite's `fixture_root` is the cases directory
            // (`.../test/cases`), so a case's `import-module` is relative to
            // that, not to the case file's own directory. Using the case
            // directory here made every non-root case file's sidecar
            // unresolvable (a `20_script/…` case asked for
            // `20_script/ace-m2/…`); the corpus loader resolves against
            // `loaded.fixture_base`, and this sweep must agree with it.
            let fixture_base = corpus_root.parent().expect("cases dir");
            let resolved = auto_test_case::ir::resolve_case(
                authored.spec.clone(),
                &doc,
                fixture_base,
                &limits,
            )
            .unwrap_or_else(|e| panic!("{rel}: resolve {}: {e}", authored.spec.id));
            for check in &authored.spec.checks {
                // Both the legacy Gen0 id and the PLAN-1053 Gen1 takeover id
                // declare the same corpus AC obligation.
                if !matches!(
                    check.options.probe_recipe.as_deref(),
                    Some("ac/mir-native-scalar-v1") | Some("ac-aac-gen1/native-run-v1")
                ) {
                    continue;
                }
                let Some(expected) = check.expect.exit else {
                    skipped += 1;
                    continue;
                };
                // A check the corpus marks `#ignore` (a named skip with an
                // owner and a reason) is NOT an obligation of this sweep: the
                // named gap it records is owned elsewhere (`D-1144-01` on the
                // native lane). Running it anyway turned every such case into
                // a sweep panic as soon as the earlier blocker cleared.
                if check.skip.is_some() {
                    skipped += 1;
                    continue;
                }
                if resolved.files.len() != 1 {
                    skipped += 1;
                    continue;
                }
                probes.push(SweepProbe {
                    file_idx,
                    id: authored.spec.id.clone(),
                    expected,
                    bytes: resolved.files[0].bytes.clone(),
                });
            }
        }
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results: Vec<std::sync::Mutex<Option<Result<ChainOutcome, String>>>> = (0..probes.len())
        .map(|_| std::sync::Mutex::new(None))
        .collect();
    let workers = probes.len().clamp(1, 14);
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let idx = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if idx >= probes.len() {
                    break;
                }
                let probe = &probes[idx];
                let outcome = gen1_chain_exit(
                    compile,
                    &probe.bytes,
                    &format!("aac1053-sweep-{}", probe.id),
                );
                *results[idx].lock().expect("result lock") = Some(outcome);
            });
        }
    });
    let mut ran = 0usize;
    let mut file_counts = vec![0usize; file_rels.len()];
    let mut failures: Vec<String> = Vec::new();
    let mut blocked: Vec<(String, String)> = Vec::new();
    for (idx, probe) in probes.iter().enumerate() {
        let outcome = results[idx]
            .lock()
            .expect("result lock")
            .take()
            .expect("worker populated result")
            .unwrap_or_else(|e| panic!("Gen1 chain failed for {}: {e}", probe.id));
        match outcome {
            ChainOutcome::Ran(observed) => {
                ran += 1;
                file_counts[probe.file_idx] += 1;
                if observed != probe.expected {
                    failures.push(format!(
                        "{}: exit {} != corpus oracle {}",
                        probe.id, observed, probe.expected
                    ));
                }
            }
            ChainOutcome::Refused(report) => {
                blocked.push((probe.id.clone(), report.clone()));
                eprintln!("  BLOCKED {}: {}", probe.id, report);
            }
        }
    }
    let per_file: Vec<String> = file_rels
        .iter()
        .zip(file_counts.iter())
        .map(|(rel, count)| format!("{rel}: {count}"))
        .collect();
    eprintln!(
        "gen1 corpus sweep: files={} probes ran={ran} skipped={skipped} failures={} in {:?}\n  {}",
        files.len(),
        failures.len(),
        started.elapsed(),
        per_file.join("\n")
    );
    // Probes the Auto pipeline refuses BEFORE the backend are named gaps,
    // not passes and not silent skips: the frozen list names each known
    // open gap (owner in PLAN-1053 §10/T-04); a NEW blocked probe turns
    // this assertion RED until it is named there.
    let blocked_ids: Vec<String> = blocked.iter().map(|(id, _)| id.clone()).collect();
    // Frozen named-gap register (owners recorded in PLAN-1053 §10):
    // - pipe-method-and-field: closed by PLAN-1142 T-05 (method_decl + leading-dot + pipe).
    // - with-unconstrained-type-parameter: no longer blocked. The case's
    //   `type.unresolved` came from a spec-typed parameter that resolution
    //   could not attribute; PLAN-1142's spec witness work moved it past
    //   that point, so it stopped being a refusal. Re-add it here (with the
    //   report) if it ever regresses to a refusal.
    // - owned-transfer: closed by PLAN-1142 T-05 (`move` parameters reach MIR
    //   and execute to real PE). Re-add here if it ever regresses to a refusal.
    let expected_blocked: Vec<String> = Vec::new();
    assert_eq!(
        blocked_ids, expected_blocked,
        "new blocked corpus probes must be named in PLAN-1053 before they may stay blocked"
    );
    assert!(
        ran >= 1,
        "sweep must execute every runnable ac-native probe (ran={ran})"
    );
    assert!(failures.is_empty(), "exit oracle mismatches: {failures:?}");
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "corpus sweep exceeded the 10-second gate: {:?}",
        started.elapsed()
    );
}

/// Run the compile entry with an extra env flag (the 1047 driver's mode
/// switches) and return the report.
fn run_compile_flagged(
    exe: &std::path::Path,
    input: &std::path::Path,
    output: &std::path::Path,
    hir_mode: &str,
    flag: (&str, &str),
) -> Result<String, String> {
    use auto_tool_execution::{run_command_capture, ExitKind, TreeScope};
    let mut cmd = Command::new(exe);
    cmd.current_dir(input.parent().expect("input parent"))
        .env("A2X_RT_BUDGET", "33554432")
        .env("AAC1047_INPUT", input)
        .env("AAC1047_OUTPUT", output)
        .env("AAC1047_TYPED", "1")
        .env_remove("AAC1047_HIR")
        .env_remove("AAC1047_PROJECT")
        .env_remove("AAC1047_STEPS")
        .env_remove("AAC1047_ARTIFACT")
        .env_remove("AAC1047_STAGED")
        .env_remove("AAC1047_FOREIGN_PATH")
        .env_remove("AAC1047_FOREIGN_AUTHORITY")
        .env_remove("AAC1055_ABC")
        .env_remove("AAC1049_RESOURCES")
        .env(flag.0, flag.1);
    // The driver distinguishes an ABSENT mode var from a present-empty
    // one; an explicit mode is only set when the caller names one.
    if !hir_mode.is_empty() {
        cmd.env("AAC1047_HIR", hir_mode);
    }
    let run = run_command_capture(
        cmd,
        TreeScope::ProcessTree,
        Some(std::time::Duration::from_secs(8)),
    )
    .map_err(|err| format!("run Gen1 compile: {err}"))?;
    if !matches!(run.kind, ExitKind::Success) {
        return Err(format!(
            "Gen1 compile: {:?} {}",
            run.kind,
            run.stderr_lossy().unwrap_or_default()
        ));
    }
    std::fs::read_to_string(output).map_err(|err| format!("read compile report: {err}"))
}

/// PLAN-1141 T-03: the worker request contract is admitted BEFORE any chain
/// work. A wrong invocation (malformed line, relative path), a wrong project
/// shape (entry order, traversal, duplicate source) and a wrong observation
/// face are named `gen1.request` failures — never a run, never a silent
/// default.
#[cfg_attr(
    all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"),
    ignore = "Spark linker integration, run explicitly"
)]
#[test]
fn gen1_worker_request_admission_refuses_wrong_invocations() {
    use std::io::Write;
    use std::process::Stdio;

    let worker = prepared_worker().expect("prepared pinned worker");
    let root = scratch("worker-request");
    std::fs::write(root.join("main.at"), "fn main() int { return 7 }\n").unwrap();
    std::fs::write(root.join("lib.at"), "fn helper() int { return 1 }\n").unwrap();
    let main = root.join("main.at");
    let respond = |line: &str| -> serde_json::Value {
        let mut child = Command::new(worker)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn the pinned worker");
        child
            .stdin
            .as_mut()
            .expect("worker stdin")
            .write_all(format!("{line}\n").as_bytes())
            .expect("write request");
        let output = child.wait_with_output().expect("worker output");
        assert!(output.status.success(), "the worker must answer, not crash");
        serde_json::from_slice(&output.stdout).expect("a JSON response")
    };
    let request = |extra: serde_json::Value| {
        let mut value = serde_json::json!({
            "schema": "gen1worker/1",
            "nonce": "request-control",
            "prep_dir": std::env::var("AAC1053_GEN1_DIR").unwrap(),
            "source_path": main,
            "entry": "d_main",
        });
        for (key, item) in extra.as_object().expect("object extras") {
            value[key] = item.clone();
        }
        value.to_string()
    };
    let assert_request_failure = |response: &serde_json::Value| {
        assert_eq!(response["schema"], "gen1worker/1");
        assert_eq!(response["outcome"]["kind"], "failure");
        assert_eq!(response["outcome"]["code"], "gen1.request");
    };
    // Malformed line and missing/relative identities.
    assert_request_failure(&respond("{"));
    assert_request_failure(&respond(r#"{"schema":"gen1worker/1"}"#));
    assert_request_failure(&respond(&request(serde_json::json!({
        "source_path": "relative/main.at",
    }))));
    // Unknown and duplicate observation faces are wrong options.
    let unknown = respond(&request(serde_json::json!({"observe": ["exit"]})));
    assert_request_failure(&unknown);
    assert!(unknown["outcome"]["detail"]
        .as_str()
        .unwrap()
        .contains("unknown observation face"));
    let duplicate = respond(&request(
        serde_json::json!({"observe": ["channel", "channel"]}),
    ));
    assert_request_failure(&duplicate);
    // Wrong project shapes: the entry must be first, no traversal, no
    // duplicate sources, every source inside the root.
    for files in [
        serde_json::json!(["lib.at", "main.at"]),
        serde_json::json!(["main.at", "../escape.at"]),
        serde_json::json!(["main.at", "main.at"]),
        serde_json::json!(["main.at", "C:/windows/main.at"]),
    ] {
        let response = respond(&request(serde_json::json!({
            "project": {"root": root, "files": files},
        })));
        assert_request_failure(&response);
    }
    // A well-formed request with no observation faces is admitted and really
    // runs the chain (the source returns 7).
    let admitted = respond(&request(serde_json::json!({})));
    assert_eq!(admitted["schema"], "gen1worker/1");
    assert_eq!(admitted["outcome"]["kind"], "exit", "{admitted}");
    assert_eq!(admitted["outcome"]["code"], 7, "{admitted}");
    assert!(
        admitted["outcome"]["evidence"]["executable_blake3"]
            .as_str()
            .is_some_and(|digest| digest.len() == 64),
        "an admitted run binds its real PE identity: {admitted}"
    );
}

#[test]
fn gen1_negative_controls_stage_codes() {
    let started = Instant::now();
    let exe = prepared_compile()
        .expect("prepared Gen1 compile exe (run prepare-gen1, set AAC1053_GEN1_DIR)");
    let root = scratch("gen1-negatives");
    let input = root.join("input.at");
    let output = root.join("report.txt");
    let abc = root.join("closure.abc");
    // V-02/V-03 negatives: every illegal source is REFUSED at its own stage
    // with the frozen contract diagnostic code (the driver's `diagnostic_name`
    // vocabulary), never a silent empty success, and never a runnable
    // artifact — emit-as-run and wrong-stage acceptance both fail here.
    let negatives: &[(&str, &str)] = &[
        ("bind.unresolved", "fn main() int { return missing_name }\n"),
        (
            "verify.immutable-write",
            "fn main() int { let x = 1\n x = 2\n return x }\n",
        ),
        ("type.return", "fn main() int { return true }\n"),
    ];
    for (frozen_code, source) in negatives {
        std::fs::write(&input, source).expect("write negative input");
        let report = run_compile_flagged(exe, &input, &output, "verify", ("AAC1049_SKIP", "0"))
            .expect("run negative case");
        assert!(
            report.starts_with(&format!("ERROR {frozen_code} "))
                || report == format!("ERROR {frozen_code}\n"),
            "{frozen_code}: report must name the frozen stage code, got {report:?}"
        );
        // The refusal must not produce a linkable closure.
        assert!(
            !abc.is_file(),
            "{frozen_code}: a refused source must not emit an ABC closure (emit-as-run)"
        );
    }
    // V-04 resource leg: the driver's own use-after-move audit (real
    // production point, not a wrapper self-report) names the moved root.
    // Shapes follow the corpus' current move idiom (`move`-declared
    // parameter; the 1049 package's original int-let fixture predates the
    // move-surface tightening and is itself stale — recorded in PLAN-1053
    // §10). The resources dispatch rides the plain typed path (an explicit
    // HIR mode routes around the audit).
    std::fs::write(
        &input,
        concat!(
            "fn f(move x int) int { let y = x.move\n return x }\n",
            "fn main() int { return 7 }\n",
        ),
    )
    .expect("write use-after-move input");
    let report = run_compile_flagged(exe, &input, &output, "", ("AAC1049_RESOURCES", "1"))
        .expect("run resources audit");
    assert!(
        report.starts_with("ERROR resource.use-after-move x "),
        "the resources audit must name the moved root, got {report:?}"
    );
    // Legal neighbour: no transfer at all — the audit finds nothing and
    // the ordinary typed report proceeds (a real observation, not a skip).
    std::fs::write(
        &input,
        concat!(
            "fn f(move x int) int { return x }\n",
            "fn main() int { return 7 }\n"
        ),
    )
    .expect("write legal neighbour input");
    let report = run_compile_flagged(exe, &input, &output, "", ("AAC1049_RESOURCES", "1"))
        .expect("run resources audit (legal neighbour)");
    assert!(
        report.starts_with("aac.type-report/1") && !report.contains("use-after-move"),
        "the legal neighbour must proceed past the audit, got {report:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
    eprintln!("gen1 negative controls ok in {:?}", started.elapsed());
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "negative-controls case exceeded the 10-second gate"
    );
}

#[test]
fn gen1_worker_identity_pin_refuses_tampering() {
    let started = Instant::now();
    // V-03 fake-worker control at the admission layer: the pinned worker
    // copy must match the tools manifest digest; a substituted
    // always-pass worker is a named refusal.
    let _ = prepared_worker().expect("prepared pinned worker");
    let root: std::path::PathBuf = std::env::var_os("AAC1053_GEN1_DIR")
        .expect("AAC1053_GEN1_DIR")
        .into();
    let tampered = scratch("tampered-worker");
    for name in [
        ace_aac_gen1_conformance::WORKER_EXE,
        ace_aac_gen1_conformance::BRIDGE_EXE,
        ace_aac_gen1_conformance::COMPILE_EXE,
        ace_aac_gen1_conformance::GEN1_EXE,
    ] {
        // The Spark compile-only package does not contain a PE boot image.
        if name != GEN1_EXE || !ace_aac_gen1_conformance::SPARK {
            std::fs::copy(root.join(name), tampered.join(name)).expect("copy tool");
        }
    }
    std::fs::copy(
        root.join("driver.manifest"),
        tampered.join("driver.manifest"),
    )
    .ok();
    std::fs::copy(
        root.join("compile.manifest"),
        tampered.join("compile.manifest"),
    )
    .ok();
    std::fs::copy(root.join("tools.manifest"), tampered.join("tools.manifest")).ok();
    std::fs::write(
        tampered.join(ace_aac_gen1_conformance::WORKER_EXE),
        b"fake always-pass",
    )
    .expect("write fake worker");
    let err = prepared_worker_at(&tampered).expect_err("a substituted worker must be refused");
    assert!(
        err.contains("digest differs"),
        "the refusal must name the digest mismatch: {err}"
    );
    eprintln!("gen1 worker pin ok in {:?}", started.elapsed());
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "worker-pin case exceeded the 10-second gate"
    );
}

/// Admission against an explicit preparation directory (the tampered
/// control cannot reuse the process-wide cache).
fn prepared_worker_at(root: &std::path::Path) -> Result<(), String> {
    let text = std::fs::read_to_string(root.join(ace_aac_gen1_conformance::TOOLS_MANIFEST))
        .map_err(|err| format!("read tools manifest: {err}"))?;
    let mut fields = text.lines();
    if fields.next() != Some("ace-aac-bridge") {
        return Err("tools manifest does not declare ace-aac-bridge".into());
    }
    let _ = fields.next();
    let _ = fields.next();
    if fields.next() != Some("gen1-worker") {
        return Err("tools manifest does not declare gen1-worker".into());
    }
    let bytes = std::fs::read(root.join(ace_aac_gen1_conformance::WORKER_EXE))
        .map_err(|err| format!("read worker executable: {err}"))?;
    if fields.next() != Some(blake3::hash(&bytes).to_hex().as_str()) {
        return Err("worker executable digest differs from preparation".into());
    }
    Ok(())
}

#[cfg_attr(
    all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"),
    ignore = "requires the Windows PE boot image, runtime or provider"
)]
#[test]
fn gen1_exe_imports_only_the_declared_runtime_surface() {
    let started = Instant::now();
    // T-09 binary subject window: the Gen1 machine product may link ONLY
    // the declared collections runtime and OS system DLLs — any Rust
    // frontend / compiler-service library in the import table is a hidden
    // source-semantics conduit and fails this control.
    let exe = prepared_gen1().expect("prepared Gen1 exe");
    let bytes = std::fs::read(exe).expect("read Gen1 exe");
    let imports = pe::verify_declared_runtime_imports(&bytes).expect("verify PE import surface");
    eprintln!(
        "gen1 import surface ok: {} dlls, {:?}, in {:?} (<=10s gate)",
        imports.len(),
        imports,
        started.elapsed()
    );
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "import-surface case exceeded the 10-second gate"
    );
}

#[cfg_attr(
    all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"),
    ignore = "requires the Windows PE boot image, runtime or provider"
)]
#[test]
fn gen1_stale_preparation_is_refused() {
    let started = Instant::now();
    let exe = prepared_gen1().expect("prepared Gen1 exe");
    let root = exe.parent().expect("exe parent").to_path_buf();
    let tampered = scratch("tampered-manifest");
    std::fs::copy(&root.join(GEN1_EXE), tampered.join(GEN1_EXE)).expect("copy exe");
    let manifest = std::fs::read_to_string(root.join(DRIVER_MANIFEST)).expect("read manifest");
    let mut lines: Vec<String> = manifest.lines().map(str::to_owned).collect();
    lines[0] = "0".repeat(64);
    std::fs::write(tampered.join(DRIVER_MANIFEST), lines.join("\n")).expect("write tampered");
    // A child process with the tampered directory must fail admission.
    let output = Command::new(std::env::current_exe().expect("current test exe"))
        .arg("--exact")
        .arg("gen1_boot_native_matches_independent_reference")
        .arg("--nocapture")
        .env("AAC1053_GEN1_DIR", &tampered)
        .output()
        .expect("spawn child with tampered preparation");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "tampered preparation must fail admission, child exited {:?}",
        output.status
    );
    assert!(
        stderr.contains("stale") || stderr.contains("fingerprint"),
        "child refusal must name the stale fingerprint, got: {stderr}"
    );
    eprintln!("gen1 stale refusal ok in {:?}", started.elapsed());
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "stale-refusal case exceeded the 10-second gate"
    );
}

#[cfg_attr(
    all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"),
    ignore = "requires the Windows PE boot image, runtime or provider"
)]
#[test]
fn gen1_relocated_package_runs_and_refuses_missing_helper() {
    use auto_tool_execution::{
        run_bounded, BoundedPolicy, ExecutionSpec, ExitKind, StdioPolicy, TreeScope,
    };

    let started = Instant::now();
    let compile = prepared_compile().expect("prepared Gen1 compile exe");
    let src_root = compile.parent().expect("prep root");
    let sandbox = scratch("relocated pkg 工具");
    let pkg = sandbox.join("pkg 目录");
    let work_cwd = sandbox.join("outside cwd");
    std::fs::create_dir_all(&pkg).expect("create relocated pkg");
    std::fs::create_dir_all(&work_cwd).expect("create outside cwd");

    for name in [
        GEN1_EXE,
        ace_aac_gen1_conformance::COMPILE_EXE,
        ace_aac_gen1_conformance::BRIDGE_EXE,
        ace_aac_gen1_conformance::WORKER_EXE,
        DRIVER_MANIFEST,
        ace_aac_gen1_conformance::COMPILE_MANIFEST,
        ace_aac_gen1_conformance::TOOLS_MANIFEST,
    ] {
        std::fs::copy(src_root.join(name), pkg.join(name)).expect("copy relocated tool");
    }

    let source = work_cwd.join("program.at");
    std::fs::write(&source, "fn main() int { return 2 + 3 * 4 }\n").expect("write source");
    let run_worker = |prep_dir: &std::path::Path| -> serde_json::Value {
        let req = serde_json::json!({
            "schema": "gen1worker/1",
            "nonce": "v03-relocated",
            "prep_dir": prep_dir,
            "source_path": &source,
            "entry": "d_main",
            "budget_ms": 8000,
        });
        let worker = prep_dir.join(ace_aac_gen1_conformance::WORKER_EXE);
        let mut spec = ExecutionSpec::new([worker.as_os_str()]);
        spec.cwd = Some(work_cwd.clone());
        spec.tree_scope = TreeScope::ProcessTree;
        spec.stdin = StdioPolicy::Piped;
        spec.stdin_data = Some(format!("{req}\n").into_bytes());
        let out = run_bounded(
            &spec,
            &BoundedPolicy {
                exec_deadline: std::time::Duration::from_secs(8),
                cleanup_deadline: std::time::Duration::from_secs(1),
                stdout_cap: Some(65536),
                stderr_cap: Some(4096),
            },
        )
        .expect("run relocated worker");
        assert_eq!(out.kind, ExitKind::Success, "worker failed: {:?}", out.kind);
        serde_json::from_slice(out.stdout.as_deref().unwrap_or_default().trim_ascii())
            .expect("parse worker JSON")
    };

    if ace_aac_gen1_conformance::WINDOWS_MSVC {
        use ace_aac_gen1_conformance::{scalar_trap::prepared_runtime, RECEIPT_FILE};
        // The original seven files alone cannot admit a v3 consumer.
        let stale = run_worker(&pkg);
        assert_eq!(stale["outcome"]["kind"], "failure", "{stale}");
        assert_eq!(stale["outcome"]["code"], "gen1.preparation", "{stale}");
        assert!(stale["outcome"]["detail"]
            .as_str()
            .is_some_and(|s| s.contains("read Gen1 preparation receipt")));
        for name in [
            RECEIPT_FILE,
            "scalar-trap.manifest",
            "ace_typed_entry_runtime.lib",
        ] {
            std::fs::copy(src_root.join(name), pkg.join(name)).expect("copy Win64 support");
        }
        let digest = |dir: &std::path::Path| {
            prepared_runtime(dir)
                .expect("validate typed archive")
                .expect("require typed archive")
                .1
        };
        assert_eq!(digest(&pkg), digest(src_root));
    }

    // Positive: complete relocated package runs outside the dev tree and exits 14.
    let ok_resp = run_worker(&pkg);
    assert_eq!(
        ok_resp["outcome"]["kind"], "exit",
        "unexpected relocated outcome: {ok_resp}"
    );
    assert_eq!(
        ok_resp["outcome"]["code"], 14,
        "unexpected exit code: {ok_resp}"
    );

    // Negative (V-03): remove declared bridge helper -> named preparation refusal.
    std::fs::remove_file(pkg.join(ace_aac_gen1_conformance::BRIDGE_EXE))
        .expect("remove declared bridge helper");
    let err_resp = run_worker(&pkg);
    assert_eq!(
        err_resp["outcome"]["kind"], "failure",
        "missing helper must fail: {err_resp}"
    );
    assert_eq!(
        err_resp["outcome"]["code"], "gen1.preparation",
        "missing helper must emit gen1.preparation: {err_resp}"
    );
    if ace_aac_gen1_conformance::WINDOWS_MSVC {
        assert!(err_resp["outcome"]["detail"]
            .as_str()
            .is_some_and(|s| s.contains("read bridge executable")));
    }

    let _ = std::fs::remove_dir_all(&sandbox);
    eprintln!("gen1 relocated V-03 ok in {:?}", started.elapsed());
    assert!(
        started.elapsed().as_secs_f64() <= 10.0,
        "relocated V-03 case exceeded the 10-second gate"
    );
}

/// PLAN-1142 T-04 (r6): drive the worker on one source and return the
/// response with the `lifecycle` observation requested.
fn lifecycle_run(tag: &str, source: &str, faces: &[&str]) -> serde_json::Value {
    use std::io::Write as _;
    let compile = prepared_compile().expect("prepared Gen1 compile exe");
    let prep = compile.parent().expect("prep root").to_path_buf();
    let root = scratch(&format!("lifecycle-{tag}"));
    let input = root.join("program.at");
    std::fs::write(&input, source).expect("write source");
    let request = serde_json::json!({
        "schema": "gen1worker/1",
        "nonce": tag,
        "prep_dir": prep,
        "source_path": input,
        "entry": "d_main",
        "budget_ms": 8000,
        "observe": faces,
    });
    let mut child = std::process::Command::new(prep.join(ace_aac_gen1_conformance::WORKER_EXE))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("spawn the worker");
    child
        .stdin
        .take()
        .expect("worker stdin")
        .write_all(format!("{request}\n").as_bytes())
        .expect("write the request");
    let output = child.wait_with_output().expect("worker exits");
    serde_json::from_slice(&output.stdout).expect("worker response")
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn gen1_win64_scalar_float_remainders_link_and_preserve_the_trap_frame() {
    prepared_worker().expect("prepared pinned worker");
    let compile = prepared_compile().expect("prepared compiler");
    let support = compile
        .parent()
        .unwrap()
        .join("ace_typed_entry_runtime.lib");
    let digest = blake3::hash(&std::fs::read(support).expect("read prepared math support"));
    for (tag, source, code) in [
        (
            "float-remainders",
            "fn main() int {\n    if 5.5d % 2.0d != 1.5d { return 1 }\n    if 7.25f32 % 4.0f32 != 3.25f32 { return 2 }\n    return 42\n}\n",
            42,
        ),
        (
            "float-remainder-trap",
            "fn main() int { let n = 5.0d % 0.0d; return n.as(int) }\n",
            70,
        ),
    ] {
        let response = lifecycle_run(tag, source, &["channel"]);
        assert_eq!(response["nonce"], tag, "{response}");
        let outcome = &response["outcome"];
        assert_eq!(outcome["kind"], "exit", "{response}");
        assert_eq!(outcome["code"], code, "{response}");
        let evidence = &outcome["evidence"];
        assert_eq!(evidence["runtime"], "none");
        assert_eq!(
            evidence["runtime_libraries_blake3"],
            serde_json::json!([digest.to_hex().as_str()])
        );
        if code == 42 {
            assert_eq!(outcome["channel"]["payload"], 42);
            assert!(evidence.get("scalar_trap").is_none());
        } else {
            let trap = &evidence["scalar_trap"];
            assert_eq!(trap["native_reason"], "mn.trap.float-to-int", "{response}");
            assert_eq!(trap["runtime_blake3"], digest.to_hex().as_str());
            assert!(!trap["frame"].as_array().expect("trap frame").is_empty());
        }
    }
}

fn events_of<'a>(
    response: &'a serde_json::Value,
    act: &str,
    id: u64,
) -> Vec<&'a serde_json::Value> {
    let events = response["outcome"]["evidence"]["lifecycle"]["events"]
        .as_array()
        .expect("decoded lifecycle events");
    events
        .iter()
        .filter(|event| event["act"] == act && event["id"].as_u64() == Some(id))
        .collect()
}

/// A module list cell overwritten in the program: the old list is disowned
/// for the `replaced` reason and freed exactly once while the program still
/// runs, before the module's own cleanup, and the new list stays readable.
#[cfg_attr(
    all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"),
    ignore = "requires the Windows PE boot image, runtime or provider"
)]
#[test]
fn gen1_lifecycle_releases_a_replaced_cell_value_exactly_once() {
    let response = lifecycle_run(
        "replaced",
        "var items = [20, 22]\nfn main() int { items = [1, 2]; return items[0] + items[1] }\n",
        &["channel", "lifecycle"],
    );
    assert_eq!(response["outcome"]["kind"], "exit", "{response}");
    assert_eq!(response["outcome"]["code"], 3, "{response}");
    let lifecycle = &response["outcome"]["evidence"]["lifecycle"];
    assert_eq!(lifecycle["observable"], true, "{lifecycle}");
    // Two lists exist: the initializer's and the replacement, in that order.
    let all = lifecycle["events"]
        .as_array()
        .expect("decoded lifecycle events");
    let created: Vec<u64> = all
        .iter()
        .filter(|event| event["act"] == "own" && event["via"] == "created")
        .map(|event| event["id"].as_u64().unwrap())
        .collect();
    assert_eq!(created.len(), 2, "{lifecycle}");
    // The old list is disowned for the `replaced` reason once, in the cell.
    let old = created[0];
    let replaced: Vec<&serde_json::Value> = events_of(&response, "disown", old)
        .into_iter()
        .filter(|event| event["via"] == "replaced")
        .collect();
    assert_eq!(replaced.len(), 1, "{lifecycle}");
    assert_eq!(replaced[0]["frame"], 1, "{lifecycle}");
    assert_eq!(replaced[0]["slot"], 0, "{lifecycle}");
    // ... and freed exactly once, before the module cleanup releases the
    // new list (which is the cell's value by then).
    let events = lifecycle["events"].as_array().unwrap();
    let position = |act: &str, id: u64| {
        events
            .iter()
            .position(|event| event["act"] == act && event["id"] == id)
            .unwrap_or(usize::MAX)
    };
    assert_eq!(events_of(&response, "free", old).len(), 1, "{lifecycle}");
    assert!(
        position("free", old) < position("disown", created[1]),
        "{lifecycle}"
    );
    assert!(events.iter().any(|event| {
        event["act"] == "own"
            && event["id"] == created[1]
            && event["via"] == "received"
            && event["frame"] == 1
            && event["slot"] == 0
    }));
    let frees = |id: u64| {
        events
            .iter()
            .filter(|e| e["act"] == "free" && e["id"] == id)
            .count()
    };
    assert_eq!(
        (frees(created[0]), frees(created[1])),
        (1, 1),
        "{lifecycle}"
    );
}

/// A failed initializer that already allocated: the list is reclaimed once,
/// nothing stays live and nothing is freed twice.
#[cfg_attr(
    all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"),
    ignore = "requires the Windows PE boot image, runtime or provider"
)]
#[test]
fn gen1_lifecycle_reclaims_what_a_failed_initializer_allocated() {
    for (tag, failure, trap) in [
        ("index", "var bad = items[9]\n", 21),
        ("div", "var zero = 0\nvar bad = 4 / zero\n", 31),
    ] {
        let response = lifecycle_run(
            tag,
            &format!("var items = [20, 22]\n{failure}fn main() int {{ return 0 }}\n"),
            &["channel", "lifecycle"],
        );
        assert_eq!(response["outcome"]["kind"], "exit", "{response}");
        assert_eq!(response["outcome"]["code"], 70, "{response}");
        let lifecycle = &response["outcome"]["evidence"]["lifecycle"];
        assert_eq!(lifecycle["outcome"]["trap"], trap, "{lifecycle}");
        assert_eq!(lifecycle["resources"]["allocs"], 1, "{lifecycle}");
        assert_eq!(lifecycle["resources"]["frees"], 1, "{lifecycle}");
        assert_eq!(lifecycle["resources"]["live"], 0, "{lifecycle}");
        assert_eq!(events_of(&response, "free", 1).len(), 1, "{lifecycle}");
    }
}

/// Without the face nothing changes: no event channel, the program's console
/// bytes stay clean.
#[cfg_attr(
    all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"),
    ignore = "requires the Windows PE boot image, runtime or provider"
)]
#[test]
fn gen1_lifecycle_is_observed_only_when_requested() {
    let response = lifecycle_run(
        "plain",
        "var items = [20, 22]\nfn main() int { return items[0] + items[1] }\n",
        &["channel"],
    );
    let outcome = &response["outcome"];
    assert_eq!(outcome["code"], 42, "{outcome}");
    assert_eq!(
        outcome["stderr"].as_array().map(Vec::len),
        Some(0),
        "{outcome}"
    );
    assert!(outcome.get("lifecycle").is_none(), "{outcome}");
    assert!(outcome["evidence"].get("lifecycle").is_none(), "{outcome}");
}

#[cfg_attr(
    all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"),
    ignore = "requires the Windows PE boot image, runtime or provider"
)]
#[test]
fn plan1252_t06_foreign_providers_and_controls() {
    use auto_tool_execution::{
        run_bounded, BoundedPolicy, ExecutionSpec, ExitKind, StdioPolicy, TreeScope,
    };

    let worker = prepared_worker().expect("prepared worker");
    let prep_dir = worker.parent().expect("prep dir").to_path_buf();
    let prov_root = std::env::var("ACE_AV_PROVIDER_ROOT").expect("ACE_AV_PROVIDER_ROOT");

    let run_case =
        |tag: &str, src: &str, caps: &[&str], foreign: serde_json::Value| -> serde_json::Value {
            let dir = scratch(&format!("t06-ffi-{tag}"));
            let src_path = dir.join("main.at");
            std::fs::write(&src_path, src).expect("write source");
            let req = serde_json::json!({
                "schema": "gen1worker/1",
                "nonce": format!("t06-{tag}"),
                "prep_dir": prep_dir,
                "source_path": src_path,
                "entry": "d_main",
                "budget_ms": 8000,
                "observe": ["channel"],
                "caps": caps,
                "foreign": foreign,
            });
            let mut spec = ExecutionSpec::new([worker.as_os_str()]);
            spec.tree_scope = TreeScope::ProcessTree;
            spec.stdin = StdioPolicy::Piped;
            spec.stdin_data = Some(format!("{req}\n").into_bytes());
            let out = run_bounded(
                &spec,
                &BoundedPolicy {
                    exec_deadline: std::time::Duration::from_secs(10),
                    cleanup_deadline: std::time::Duration::from_secs(1),
                    stdout_cap: Some(65536),
                    stderr_cap: Some(4096),
                },
            )
            .expect("run gen1-worker");
            assert_eq!(
                out.kind,
                ExitKind::Success,
                "{tag} worker exited {:?}",
                out.kind
            );
            let stdout = out.stdout.expect("stdout");
            serde_json::from_slice(stdout.as_slice().trim_ascii()).expect("worker json")
        };

    let base_caps = [
        "ac.source.language.av/v1",
        "foreign.scalar",
        "foreign.resource",
    ];
    // 1. Positive Rust f0_text
    let r1 = run_case(
        "rust-len",
        "use.rs f0_text\nfn main() int { return text_byte_len(\"A中😀\\0\") }\n",
        &base_caps,
        serde_json::json!({"kind": "rust", "provider": "f0_text", "artifact_root": prov_root}),
    );
    assert_eq!(r1["outcome"]["kind"], "exit", "{r1}");
    assert_eq!(r1["outcome"]["code"], 9, "{r1}");

    let r2 = run_case(
        "rust-empty",
        "use.rs f0_text\nfn main() int { return text_byte_len(\"\") }\n",
        &base_caps,
        serde_json::json!({"kind": "rust", "provider": "f0_text", "artifact_root": prov_root}),
    );
    assert_eq!(r2["outcome"]["kind"], "exit", "{r2}");
    assert_eq!(r2["outcome"]["code"], 0, "{r2}");

    // 2. Positive C parity1093_c
    let c1 = run_case(
        "c-strlen",
        "use.c parity1093_c\nfn main() int { return c_strlen(\"hello\") }\n",
        &base_caps,
        serde_json::json!({"kind": "c", "provider": "parity1093_c", "artifact_root": prov_root}),
    );
    assert_eq!(c1["outcome"]["kind"], "exit", "{c1}");
    assert_eq!(c1["outcome"]["code"], 5, "{c1}");

    // 3. Negative: missing foreign.scalar capability
    let n_cap = run_case(
        "missing-cap",
        "use.rs f0_text\nfn main() int { return text_byte_len(\"hi\") }\n",
        &["ac.source.language.av/v1"],
        serde_json::json!({"kind": "rust", "provider": "f0_text", "artifact_root": prov_root}),
    );
    assert_eq!(n_cap["outcome"]["kind"], "refused", "{n_cap}");
    assert!(
        n_cap["outcome"]["report_head"]
            .as_str()
            .unwrap_or("")
            .contains("source.foreign-capability"),
        "{n_cap}"
    );

    // 4. Negative: unadmitted header spelling use.c <string.h>
    let n_hdr = run_case(
        "c-header",
        "use.c <string.h>\nfn main() int { return c_strlen(\"hello\") }\n",
        &base_caps,
        serde_json::json!({"kind": "c", "provider": "parity1093_c", "artifact_root": prov_root}),
    );
    assert_eq!(n_hdr["outcome"]["kind"], "refused", "{n_hdr}");
    assert!(
        n_hdr["outcome"]["report_head"]
            .as_str()
            .unwrap_or("")
            .contains("source.use-rs.provider"),
        "{n_hdr}"
    );

    // 5. Negative: missing provider root
    let missing_root = scratch("t06-missing-prov");
    let n_miss = run_case(
        "missing-prov",
        "use.rs f0_text\nfn main() int { return text_byte_len(\"hi\") }\n",
        &base_caps,
        serde_json::json!({"kind": "rust", "provider": "f0_text", "artifact_root": missing_root}),
    );
    assert_eq!(n_miss["outcome"]["kind"], "failure", "{n_miss}");
    assert_eq!(n_miss["outcome"]["code"], "gen1.foreign", "{n_miss}");

    // 6. Negative: tampered provider DLL digest
    let tampered_prov = scratch("t06-tampered-prov");
    std::fs::copy(
        std::path::Path::new(&prov_root).join("parity1093_c.descriptor.json"),
        tampered_prov.join("parity1093_c.descriptor.json"),
    )
    .expect("copy descriptor");
    std::fs::write(
        tampered_prov.join("parity1093_c.dll"),
        b"tampered dll bytes",
    )
    .expect("write tampered dll");
    let n_tamper = run_case(
        "tamper-dll",
        "use.c parity1093_c\nfn main() int { return c_strlen(\"hello\") }\n",
        &base_caps,
        serde_json::json!({"kind": "c", "provider": "parity1093_c", "artifact_root": tampered_prov}),
    );
    assert_eq!(n_tamper["outcome"]["kind"], "failure", "{n_tamper}");
    assert_eq!(n_tamper["outcome"]["code"], "gen1.foreign", "{n_tamper}");
}

#[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
#[test]
fn spark_refuses_foreign_machine_even_with_matching_digest() {
    use ace_aac_gen1_conformance::{
        admit_compile_from, compile_fingerprint, BRIDGE_EXE, COMPILE_EXE, COMPILE_MANIFEST,
        RECEIPT_FILE, TOOLS_MANIFEST, WORKER_EXE,
    };
    let original =
        std::path::PathBuf::from(std::env::var_os("AAC1053_GEN1_DIR").expect("AAC1053_GEN1_DIR"));
    let root = scratch("wrong-machine");
    for name in [
        COMPILE_EXE,
        COMPILE_MANIFEST,
        RECEIPT_FILE,
        TOOLS_MANIFEST,
        BRIDGE_EXE,
        WORKER_EXE,
    ] {
        std::fs::copy(original.join(name), root.join(name)).expect("copy preparation file");
    }
    let mut manifest_lines: Vec<String> = std::fs::read_to_string(root.join(COMPILE_MANIFEST))
        .expect("read manifest")
        .lines()
        .map(str::to_owned)
        .collect();
    let original_bytes = std::fs::read(root.join(COMPILE_EXE)).expect("read compiler");
    let mut bytes = original_bytes.clone();
    assert_eq!(&bytes[18..20], &183u16.to_le_bytes());
    // Wrong machine with a digest line matching the tampered bytes: the
    // host-image gate must refuse before anything is executed.
    bytes[18..20].copy_from_slice(&62u16.to_le_bytes());
    std::fs::write(root.join(COMPILE_EXE), &bytes).unwrap();
    manifest_lines[1] = blake3::hash(&bytes).to_hex().to_string();
    std::fs::write(
        root.join(COMPILE_MANIFEST),
        manifest_lines.join("\n") + "\n",
    )
    .unwrap();
    assert!(admit_compile_from(&root)
        .unwrap_err()
        .contains("ARM64 Linux ELF"));
    // Restore bytes, tamper the source fingerprint: stale refusal.
    std::fs::write(root.join(COMPILE_EXE), &original_bytes).unwrap();
    manifest_lines[1] = blake3::hash(&original_bytes).to_hex().to_string();
    manifest_lines[0] = blake3::hash(b"old").to_hex().to_string();
    std::fs::write(
        root.join(COMPILE_MANIFEST),
        manifest_lines.join("\n") + "\n",
    )
    .unwrap();
    assert!(admit_compile_from(&root).unwrap_err().contains("stale"));
    // With the current fingerprint restored and the real accompanying receipt
    // and tools, admission succeeds. An old two-line manifest must not.
    manifest_lines[0] = compile_fingerprint().to_hex().to_string();
    std::fs::write(
        root.join(COMPILE_MANIFEST),
        manifest_lines.join("\n") + "\n",
    )
    .unwrap();
    assert_eq!(admit_compile_from(&root).unwrap(), root.join(COMPILE_EXE));
    std::fs::write(
        root.join(COMPILE_MANIFEST),
        format!("{}\n{}\n", manifest_lines[0], manifest_lines[1]),
    )
    .unwrap();
    assert!(admit_compile_from(&root)
        .unwrap_err()
        .contains("unsupported Gen1 manifest format"));
    std::fs::remove_dir_all(root).unwrap();
}
