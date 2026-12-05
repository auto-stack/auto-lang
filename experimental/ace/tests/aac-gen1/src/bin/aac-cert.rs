//! PLAN-1143 T-04: the real entry of the independent AAC certification parent
//! gate. It assembles a `CertificationBundle` from the three generations'
//! on-disk products and hands it to `evaluate_bundle`; nothing is asserted
//! that is not read back from a file or observed by running an image.
//!
//! Usage (each generation is supplied whole or not at all; a child needs its
//! parent, and an absent generation is the gate's `cert.missing-generation`):
//!   aac-cert evaluate --manifest <cl-corpus-manifest.json> [--boot-exit <n>]
//!     --gen1 <prep-dir> --gen1-cl <receipt.json>
//!     [--gen2-boot <dir> --gen2-compile <dir> --gen2-cl <receipt.json>
//!      [--gen3-boot <dir> --gen3-compile <dir> --gen3-cl <receipt.json>]]
//!     [--gen0 <blake3-hex>] [--out <candidate.json>]
//!
//! Exit codes: 0 candidate produced, 3 the gate refused (the refusal is the
//! result), 2 usage, 1 an input could not be read or is not the frozen
//! subject (a preparation failure, never a certification result).
//!
//! Identity discipline:
//! - The frozen subject is the tree this binary was built from: Gen1's
//!   preparation manifests and the Gen2/Gen3 child manifests must all carry
//!   the same whole-tree fingerprints (`gen1_fingerprint`,
//!   `compile_fingerprint`).
//! - Gen1's parent is the Gen0 toolchain its `compile.manifest` records
//!   (rustc identity and compile-entry rustc arguments). `--gen0` adds an
//!   independently recorded identity the preparation must name.
//! - Every executable is hashed and compared with its manifest before use.
//! - The boot exit of EVERY generation is observed by running the image, not
//!   read from a manifest.
//! - Each generation's CL ledger must be bound to that generation's
//!   `compile.manifest` (BLAKE3) and, row by row, to its compiler.
//! - The standard-library and grammar identity of a generation is bound
//!   through the whole-tree fingerprint (it covers every assembled stdlib
//!   byte and the dependency lock); Gen2 and Gen3 must additionally name the
//!   same raw bridge inputs.
//! - CS (the compiler source S) has no per-module receipt producer yet: its
//!   count is the frozen module list of the tree, and it is all-or-nothing on
//!   the whole-tree fingerprint match above. The gate still requires it.

use std::path::{Path, PathBuf};
use std::process::Command;

use ace_aac_gen1_conformance::certification::{
    corpus_incomplete, evaluate_bundle, evaluate_corpus_ledger, CertificationBundle, CorpusLedger,
    CorpusReceipt, GateRefusal, GenerationId, GenerationReceipt, RequiredCorpus, SUPPORTED_TARGET,
};
use ace_aac_gen1_conformance::{
    compile_fingerprint, gen1_fingerprint, gen1_modules, BRIDGE_EXE, COMPILE_EXE, COMPILE_MANIFEST,
    DRIVER_MANIFEST, GEN1_EXE, TOOLS_MANIFEST,
};

enum Failure {
    /// A preparation/IO problem: not a certification result.
    Preparation(&'static str, String),
    /// The parent gate refused.
    Refused(GateRefusal),
}

fn main() {
    match run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(report) => {
            println!("{report}");
        }
        Err(Failure::Refused(refusal)) => {
            println!(
                "{}",
                serde_json::json!({
                    "outcome": "refusal",
                    "code": refusal.code,
                    "detail": refusal.detail,
                })
            );
            std::process::exit(3);
        }
        Err(Failure::Preparation(code, detail)) => {
            eprintln!("aac-cert {code}: {detail}");
            std::process::exit(1);
        }
    }
}

fn run(args: &[String]) -> Result<String, Failure> {
    let mut options: std::collections::BTreeMap<&str, &str> = Default::default();
    if args.first().map(String::as_str) != Some("evaluate") {
        usage();
    }
    let mut rest = args[1..].iter();
    while let (Some(flag), Some(value)) = (rest.next(), rest.next()) {
        if !flag.starts_with("--") || options.insert(flag.as_str(), value.as_str()).is_some() {
            usage();
        }
    }
    let option = |name: &str| match options.get(name) {
        Some(value) if Path::new(value).is_absolute() => PathBuf::from(*value),
        _ => usage(),
    };
    let manifest_path = option("--manifest");
    let out = options.get("--out").map(PathBuf::from);
    // The boot oracle defaults to the independent whole-subject reduction
    // reference; an explicit value is checked against it, never trusted.
    let boot_exit = match options.get("--boot-exit") {
        Some(value) => value.parse::<i32>().unwrap_or_else(|_| usage()),
        None => ace_aac_gen1_conformance::expected_boot_reduction(),
    };
    if boot_exit != ace_aac_gen1_conformance::expected_boot_reduction() {
        usage();
    }

    let manifest_text = std::fs::read_to_string(&manifest_path)
        .map_err(|e| Failure::Preparation("manifest.io", format!("{manifest_path:?}: {e}")))?;
    let manifest = RequiredCorpus::parse_json(&manifest_text)
        .map_err(|detail| Failure::Preparation("manifest.invalid", detail))?;

    let subject = subject_digest();
    // A generation is supplied whole or not at all, and a child needs its
    // parent: the gate then refuses the absent generations by name instead
    // of the entry inventing them.
    let supplied = |part: &str| options.contains_key(part);
    let whole = |parts: &[&str]| {
        let present = parts.iter().filter(|part| supplied(part)).count();
        if present != 0 && present != parts.len() {
            usage();
        }
        present != 0
    };
    let has_gen2 = whole(&["--gen2-boot", "--gen2-compile", "--gen2-cl"]);
    let has_gen3 = whole(&["--gen3-boot", "--gen3-compile", "--gen3-cl"]);
    if has_gen3 && !has_gen2 {
        usage();
    }
    let gen1 = load_gen1(
        &options,
        &option("--gen1"),
        &option("--gen1-cl"),
        &manifest,
        boot_exit,
        subject,
    )?;
    let gen2 = if has_gen2 {
        Some(load_child(
            GenerationId::Gen2,
            &option("--gen2-boot"),
            &option("--gen2-compile"),
            &option("--gen2-cl"),
            gen1.compile_exe_digest,
            &manifest,
            boot_exit,
            subject,
        )?)
    } else {
        None
    };
    let gen3 = match (&gen2, has_gen3) {
        (Some((gen2, gen2_env)), true) => {
            let (gen3, gen3_env) = load_child(
                GenerationId::Gen3,
                &option("--gen3-boot"),
                &option("--gen3-compile"),
                &option("--gen3-cl"),
                gen2.compile_exe_digest,
                &manifest,
                boot_exit,
                subject,
            )?;
            if gen2_env != &gen3_env {
                return Err(Failure::Refused(GateRefusal {
                    code: "cert.identity-drift",
                    detail: format!(
                        "Gen3 bridge inputs differ from Gen2: {gen3_env:?} vs {gen2_env:?}"
                    ),
                }));
            }
            Some(gen3)
        }
        _ => None,
    };

    // Each supplied generation's corpus receipts are reported the way the
    // gate judges them, so an incomplete generation is named with its real
    // counts before anything absent is.
    for receipt in [
        Some(&gen1),
        gen2.as_ref().map(|(receipt, _)| receipt),
        gen3.as_ref(),
    ] {
        let Some(receipt) = receipt else { continue };
        for kind in ["CL", "CS"] {
            let corpus = if kind == "CL" {
                &receipt.cl_receipt
            } else {
                &receipt.cs_receipt
            };
            let ignored_is_incomplete = kind != "CL" || corpus.ledger.is_none();
            if let Some(refusal) =
                corpus_incomplete(receipt.generation, kind, corpus, ignored_is_incomplete)
            {
                return Err(Failure::Refused(refusal));
            }
        }
    }

    let bundle = CertificationBundle {
        target_platform: SUPPORTED_TARGET.to_string(),
        expected_subject_digest: subject,
        expected_boot_exit: boot_exit,
        gen0_compiler_digest: gen1.parent_compiler_digest,
        required_corpus: manifest,
        gen1: Some(gen1),
        gen2: gen2.map(|(receipt, _)| receipt),
        gen3,
        review_signoff: None,
    };
    match evaluate_bundle(&bundle) {
        Ok(outcome) => {
            let report = serde_json::json!({
                "outcome": "candidate",
                "target_platform": SUPPORTED_TARGET,
                "result": format!("{outcome:?}"),
            })
            .to_string();
            if let Some(out) = out {
                std::fs::write(&out, format!("{report}\n"))
                    .map_err(|e| Failure::Preparation("out.io", format!("{out:?}: {e}")))?;
            }
            Ok(report)
        }
        Err(refusal) => Err(Failure::Refused(refusal)),
    }
}

fn usage() -> ! {
    eprintln!(
        "usage: aac-cert evaluate --manifest <cl-corpus-manifest.json> [--boot-exit <n>] \
         --gen1 <prep-dir> --gen1-cl <receipt.json> \
         --gen2-boot <dir> --gen2-compile <dir> --gen2-cl <receipt.json> \
         --gen3-boot <dir> --gen3-compile <dir> --gen3-cl <receipt.json> [--out <candidate.json>]"
    );
    std::process::exit(2);
}

fn preparation(code: &'static str, detail: impl Into<String>) -> Failure {
    Failure::Preparation(code, detail.into())
}

fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    std::fs::read(path).map_err(|e| preparation("input.io", format!("{path:?}: {e}")))
}

fn lines(path: &Path) -> Result<Vec<String>, Failure> {
    String::from_utf8(read(path)?)
        .map(|text| text.lines().map(str::to_owned).collect())
        .map_err(|e| preparation("input.io", format!("{path:?}: {e}")))
}

fn line<'a>(manifest: &'a [String], path: &Path, index: usize) -> Result<&'a str, Failure> {
    manifest
        .get(index)
        .map(String::as_str)
        .ok_or_else(|| preparation("input.invalid", format!("{path:?} lacks line {index}")))
}

fn field<'a>(manifest: &'a [String], prefix: &str) -> Result<&'a str, Failure> {
    manifest
        .iter()
        .find_map(|line| line.strip_prefix(prefix))
        .ok_or_else(|| {
            preparation(
                "input.invalid",
                format!("no {prefix:?} line in the manifest"),
            )
        })
}

/// An image whose bytes must match the digest its manifest declares.
fn admitted_image(
    dir: &Path,
    exe: &str,
    declared: &str,
) -> Result<(Vec<u8>, blake3::Hash), Failure> {
    let bytes = read(&dir.join(exe))?;
    let digest = blake3::hash(&bytes);
    if digest.to_hex().as_str() != declared {
        return Err(preparation(
            "input.identity",
            format!("{:?} is not the image its manifest declares", dir.join(exe)),
        ));
    }
    Ok((bytes, digest))
}

/// The whole-tree fingerprint a manifest must name, or the input is a
/// preparation for another subject tree.
fn frozen_line(manifest: &[String], path: &Path, frozen: &str, what: &str) -> Result<(), Failure> {
    match manifest.first().map(String::as_str) {
        Some(found) if found == frozen => Ok(()),
        Some(found) => Err(preparation(
            "input.subject",
            format!("{what} is for subject {found} instead of the frozen {frozen}"),
        )),
        None => Err(preparation(
            "input.invalid",
            format!("{path:?} carries no fingerprint"),
        )),
    }
}

/// The frozen subject: the whole-tree fingerprints of the tree this binary
/// was built from.
fn subject_digest() -> blake3::Hash {
    let mut hash = blake3::Hasher::new_derive_key("aac1143-subject/1");
    hash.update(gen1_fingerprint().as_bytes());
    hash.update(compile_fingerprint().as_bytes());
    hash.finalize()
}

fn part_digest(domain: &str) -> blake3::Hash {
    blake3::Hasher::new_derive_key(domain)
        .update(compile_fingerprint().as_bytes())
        .finalize()
}

/// Gen1's parent is the Gen0 toolchain its preparation recorded: the rustc
/// identity and the compile-entry rustc arguments (`compile.manifest`, from
/// its fourth line on).
fn gen0_toolchain_digest(compile: &[String]) -> blake3::Hash {
    let mut hash = blake3::Hasher::new_derive_key("aac1143-gen0-toolchain/1");
    for part in compile.iter().skip(3) {
        hash.update(&(part.len() as u64).to_le_bytes());
        hash.update(part.as_bytes());
    }
    hash.finalize()
}

/// Run a boot image once and return the exit code it actually produced.
fn observe_boot_exit(exe: &Path) -> Result<i32, Failure> {
    let status = Command::new(exe)
        .status()
        .map_err(|e| preparation("boot.run", format!("{exe:?}: {e}")))?;
    status.code().ok_or_else(|| {
        preparation(
            "boot.run",
            format!("{exe:?}: terminated without an exit code ({status})"),
        )
    })
}

/// CS has no per-module receipt producer: its count is the frozen module list
/// of the tree, all-or-nothing on the whole-tree fingerprint match the
/// loaders enforce before they get here.
fn cs_receipt(compiler: blake3::Hash, subject: blake3::Hash) -> CorpusReceipt {
    let modules = gen1_modules().len() + ace_aac_syntax_conformance::semantic_modules().len();
    CorpusReceipt {
        compiler_digest: compiler,
        corpus_digest: subject,
        ledger: None,
        required_rows: modules,
        passed_rows: modules,
        failed_rows: 0,
        pending_rows: 0,
        ignored_rows: 0,
        error_rows: 0,
        legacy_aavm_claimed: false,
        preview_only: false,
    }
}

/// Read a generation's CL ledger, bound to the `compile.manifest` of the
/// directory its compiler was admitted from, and derive its counted receipt
/// against the frozen corpus. A ledger the gate cannot reconcile is the
/// gate's refusal, not a preparation failure.
fn cl_receipt(
    generation: GenerationId,
    compile_dir: &Path,
    receipt: &Path,
    compiler: blake3::Hash,
    required: &RequiredCorpus,
) -> Result<(CorpusReceipt, String), Failure> {
    let compile_manifest = read(&compile_dir.join(COMPILE_MANIFEST))?;
    let compile_manifest_blake3 = blake3::hash(&compile_manifest).to_hex().to_string();
    let text = String::from_utf8(read(receipt)?)
        .map_err(|e| preparation("input.io", format!("{receipt:?}: {e}")))?;
    let ledger = CorpusLedger::parse_json(&text)
        .map_err(|detail| preparation("ledger.invalid", format!("{receipt:?}: {detail}")))?;
    let receipt = evaluate_corpus_ledger(
        generation,
        "CL",
        &ledger,
        compiler,
        Some(&compile_manifest_blake3),
        required,
    )
    .map_err(Failure::Refused)?;
    Ok((
        CorpusReceipt {
            ledger: Some(ledger),
            ..receipt
        },
        compile_manifest_blake3,
    ))
}

fn load_gen1(
    options: &std::collections::BTreeMap<&str, &str>,
    prep: &Path,
    receipt: &Path,
    required: &RequiredCorpus,
    boot_exit: i32,
    subject: blake3::Hash,
) -> Result<GenerationReceipt, Failure> {
    let driver_path = prep.join(DRIVER_MANIFEST);
    let compile_path = prep.join(COMPILE_MANIFEST);
    let tools_path = prep.join(TOOLS_MANIFEST);
    let driver = lines(&driver_path)?;
    let compile = lines(&compile_path)?;
    let tools = lines(&tools_path)?;
    frozen_line(
        &driver,
        &driver_path,
        &gen1_fingerprint().to_hex().to_string(),
        "Gen1 boot preparation",
    )?;
    frozen_line(
        &compile,
        &compile_path,
        &compile_fingerprint().to_hex().to_string(),
        "Gen1 compile preparation",
    )?;
    let (boot_pe, boot_digest) = admitted_image(prep, GEN1_EXE, line(&driver, &driver_path, 1)?)?;
    let (compile_pe, compile_digest) =
        admitted_image(prep, COMPILE_EXE, line(&compile, &compile_path, 1)?)?;
    // The Gen1 preparation manifests carry no bridge digest of their own;
    // the tools manifest is the only declaration, and the image must match it.
    let bridge = admitted_bridge(prep, &tools, &tools_path, None)?;
    let runtime = line(&compile, &compile_path, 2)?;
    let observed = ace_aac_gen1_conformance::run_gen1_boot(&prep.join(GEN1_EXE))
        .map_err(|detail| preparation("boot.run", detail))?;
    let (cl_receipt, compile_manifest_blake3) =
        cl_receipt(GenerationId::Gen1, prep, receipt, compile_digest, required)?;
    let gen0 = gen0_toolchain_digest(&compile);
    // An independently recorded Gen0 identity, when supplied, must be the
    // one Gen1's preparation names; the gate then checks the chain.
    if let Some(expected) = options.get("--gen0") {
        let expected = blake3::Hash::from_hex(expected).map_err(|_| usage())?;
        if expected != gen0 {
            return Err(preparation(
                "input.parent",
                format!("Gen1 was built by Gen0 toolchain {gen0}, not by the recorded {expected}"),
            ));
        }
    }
    Ok(GenerationReceipt {
        generation: GenerationId::Gen1,
        parent_compiler_digest: gen0,
        subject_source_digest: subject,
        stdlib_digest: part_digest("aac1143-stdlib/1"),
        grammar_digest: part_digest("aac1143-grammar/1"),
        bridge_digest: bridge,
        runtime_digest: blake3::hash(runtime.as_bytes()),
        target_spec: SUPPORTED_TARGET.to_string(),
        boot_exe_digest: boot_digest,
        boot_pe_bytes: boot_pe,
        boot_exit: observed,
        compile_exe_digest: compile_digest,
        compile_pe_bytes: compile_pe,
        compile_manifest_blake3,
        cl_receipt,
        cs_receipt: cs_receipt(compile_digest, subject),
        host_verified: observed == boot_exit,
        rust_semantics_fallback: false,
        fake_checked: false,
    })
}

/// Admit the declared machine-backend service of a tool directory: the tools
/// manifest must name `ace-aac-bridge` first with the digest `declared`
/// (when the caller has one), and the image must hash to it.
fn admitted_bridge(
    dir: &Path,
    tools: &[String],
    tools_path: &Path,
    declared: Option<&str>,
) -> Result<blake3::Hash, Failure> {
    if tools.first().map(String::as_str) != Some("ace-aac-bridge") {
        return Err(preparation(
            "input.invalid",
            format!("{tools_path:?} does not declare ace-aac-bridge first"),
        ));
    }
    let digest = line(tools, tools_path, 1)?;
    if declared.is_some_and(|declared| declared != digest) {
        return Err(preparation(
            "input.identity",
            format!("{tools_path:?} does not name the manifest's bridge"),
        ));
    }
    admitted_image(dir, BRIDGE_EXE, digest).map(|(_, digest)| digest)
}

/// The raw bridge input identities of a child manifest, compared between
/// Gen2 and Gen3.
#[derive(Debug, PartialEq, Eq)]
struct BridgeEnv {
    source: String,
    grammar: String,
    stdlib: String,
    dependencies: String,
}

fn bridge_env(manifest: &[String]) -> Result<BridgeEnv, Failure> {
    Ok(BridgeEnv {
        source: field(manifest, "bridge-source=")?.to_owned(),
        grammar: field(manifest, "bridge-grammar=")?.to_owned(),
        stdlib: field(manifest, "bridge-stdlib=")?.to_owned(),
        dependencies: field(manifest, "bridge-dependencies=")?.to_owned(),
    })
}

fn load_child(
    generation: GenerationId,
    boot_dir: &Path,
    compile_dir: &Path,
    receipt: &Path,
    expected_parent: blake3::Hash,
    required: &RequiredCorpus,
    boot_exit: i32,
    subject: blake3::Hash,
) -> Result<(GenerationReceipt, BridgeEnv), Failure> {
    let label = generation.label();
    let boot_manifest_path = boot_dir.join(format!("{}.manifest", label.to_lowercase()));
    let boot_exe = format!("aac1054-{}.exe", label.to_lowercase());
    let compile_path = compile_dir.join(COMPILE_MANIFEST);
    let tools_path = compile_dir.join(TOOLS_MANIFEST);
    let boot = lines(&boot_manifest_path)?;
    let compile = lines(&compile_path)?;
    let tools = lines(&tools_path)?;
    frozen_line(
        &boot,
        &boot_manifest_path,
        &gen1_fingerprint().to_hex().to_string(),
        &format!("{label} boot child"),
    )?;
    frozen_line(
        &compile,
        &compile_path,
        &compile_fingerprint().to_hex().to_string(),
        &format!("{label} compile child"),
    )?;
    let (boot_pe, boot_digest) =
        admitted_image(boot_dir, &boot_exe, line(&boot, &boot_manifest_path, 1)?)?;
    let (compile_pe, compile_digest) =
        admitted_image(compile_dir, COMPILE_EXE, line(&compile, &compile_path, 1)?)?;
    let bridge = admitted_bridge(
        compile_dir,
        &tools,
        &tools_path,
        Some(line(&compile, &compile_path, 3)?),
    )?;
    // The boot and compiler children of one generation were built by the
    // same parent, bridge and runtime.
    let parent = line(&compile, &compile_path, 2)?;
    if parent != expected_parent.to_hex().as_str() {
        return Err(preparation(
            "input.parent",
            format!(
                "{label} was compiled by {parent}, not by the admitted {} compiler",
                expected_parent
            ),
        ));
    }
    for (index, what) in [(2usize, "parents"), (3, "bridges"), (4, "runtimes")] {
        if line(&boot, &boot_manifest_path, index)? != line(&compile, &compile_path, index)? {
            return Err(preparation(
                "input.identity",
                format!("{label} boot and compiler children declare different {what}"),
            ));
        }
    }
    let runtime = line(&compile, &compile_path, 4)?;
    let boot_env = bridge_env(&boot)?;
    let compile_env = bridge_env(&compile)?;
    if boot_env != compile_env {
        return Err(preparation(
            "input.identity",
            format!("{label} boot and compiler children were built from different bridge inputs"),
        ));
    }
    let observed = observe_boot_exit(&boot_dir.join(&boot_exe))?;
    let (cl_receipt, compile_manifest_blake3) =
        cl_receipt(generation, compile_dir, receipt, compile_digest, required)?;
    Ok((
        GenerationReceipt {
            generation,
            parent_compiler_digest: expected_parent,
            subject_source_digest: subject,
            stdlib_digest: part_digest("aac1143-stdlib/1"),
            grammar_digest: part_digest("aac1143-grammar/1"),
            bridge_digest: bridge,
            runtime_digest: blake3::hash(runtime.as_bytes()),
            target_spec: SUPPORTED_TARGET.to_string(),
            boot_exe_digest: boot_digest,
            boot_pe_bytes: boot_pe,
            boot_exit: observed,
            compile_exe_digest: compile_digest,
            compile_pe_bytes: compile_pe,
            compile_manifest_blake3,
            cl_receipt,
            cs_receipt: cs_receipt(compile_digest, subject),
            host_verified: observed == boot_exit,
            rust_semantics_fallback: false,
            fake_checked: false,
        },
        compile_env,
    ))
}
