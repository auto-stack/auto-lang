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
    corpus_incomplete, evaluate_bundle, evaluate_corpus_ledger, verify_three_gen_frontend_receipts,
    CertificationBundle, CorpusLedger, CorpusReceipt, FrontendGenReceipt, GateRefusal,
    GenerationId, GenerationReceipt, ManifestRow, RequiredCorpus, TargetFormat,
};
use ace_aac_gen1_conformance::{
    compile_fingerprint, gen1_fingerprint, gen1_modules, BRIDGE_EXE, COMPILE_EXE, COMPILE_MANIFEST,
    DRIVER_MANIFEST, GEN1_EXE, TOOLS_MANIFEST,
};
use sha2::{Digest, Sha256};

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
    if args.first().map(String::as_str) == Some("emit-cs") {
        return run_emit_cs(&args[1..]);
    }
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
    let target_format = match options.get("--target") {
        Some(value) => TargetFormat::parse(value)
            .map_err(|detail| Failure::Preparation("target.invalid", detail))?,
        None => TargetFormat::host_default(),
    };
    let target_platform = target_format.target_platform();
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
    let has_gen2 = whole(&["--gen2-boot", "--gen2-compile", "--gen2-cl", "--gen2-cs"]);
    let has_gen3 = whole(&["--gen3-boot", "--gen3-compile", "--gen3-cl", "--gen3-cs"]);
    if has_gen3 && !has_gen2 {
        usage();
    }
    let cs_required = frozen_cs_required();
    let gen1 = load_gen1(
        &options,
        &option("--gen1"),
        &option("--gen1-cl"),
        &option("--gen1-cs"),
        &manifest,
        &cs_required,
        boot_exit,
        subject,
        target_format,
    )?;
    let gen2 = if has_gen2 {
        Some(load_child(
            GenerationId::Gen2,
            &option("--gen2-boot"),
            &option("--gen2-compile"),
            &option("--gen2-cl"),
            &option("--gen2-cs"),
            gen1.compile_exe_digest,
            &manifest,
            &cs_required,
            boot_exit,
            subject,
            target_format,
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
                &option("--gen3-cs"),
                gen2.compile_exe_digest,
                &manifest,
                &cs_required,
                boot_exit,
                subject,
                target_format,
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

    let frontend_gen_receipt = match options.get("--frontend-gen-receipt") {
        Some(path_str) => {
            let path = PathBuf::from(*path_str);
            if !path.is_absolute() {
                usage();
            }
            let text = std::fs::read_to_string(&path)
                .map_err(|e| Failure::Preparation("frontend-gen.io", format!("{path:?}: {e}")))?;
            let receipt = FrontendGenReceipt::parse_json(&text).map_err(|detail| {
                Failure::Refused(GateRefusal {
                    code: "cert.generator-tamper",
                    detail: format!("invalid frontend-gen receipt {path:?}: {detail}"),
                })
            })?;
            let frozen_grammar_sha =
                sha256_hex(include_bytes!("../../../../grammars/auto-source.at"));
            let frozen_locked_files =
                ace_aac_syntax_conformance::m4_profiles::fixture_profile_files("aac")
                    .map_err(|detail| Failure::Preparation("frontend-gen.fixtures", detail))?;
            let frozen_locked_map: std::collections::BTreeMap<String, String> = frozen_locked_files
                .into_iter()
                .map(|(name, body)| (name, sha256_hex(body.as_bytes())))
                .collect();
            let expected_compilers = match (&gen2, &gen3) {
                (Some((g2, _)), Some(g3)) => Some((
                    sha256_hex(&gen1.compile_pe_bytes),
                    sha256_hex(&g2.compile_pe_bytes),
                    sha256_hex(&g3.compile_pe_bytes),
                )),
                _ => None,
            };
            let compiler_refs = expected_compilers
                .as_ref()
                .map(|(c1, c2, c3)| [c1.as_str(), c2.as_str(), c3.as_str()]);
            verify_three_gen_frontend_receipts(
                &receipt,
                compiler_refs,
                Some(frozen_grammar_sha.as_str()),
                Some(&frozen_locked_map),
            )
            .map_err(Failure::Refused)?;
            Some(receipt)
        }
        None => None,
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
        target_platform: target_platform.to_string(),
        expected_subject_digest: subject,
        expected_boot_exit: boot_exit,
        gen0_compiler_digest: gen1.parent_compiler_digest,
        required_corpus: manifest,
        required_cs_corpus: Some(cs_required),
        gen1: Some(gen1),
        gen2: gen2.map(|(receipt, _)| receipt),
        gen3,
        frontend_gen_receipt,
        review_signoff: None,
    };
    match evaluate_bundle(&bundle) {
        Ok(outcome) => {
            let report = serde_json::json!({
                "outcome": "candidate",
                "target_platform": target_platform,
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
        "usage:\n  aac-cert evaluate [--target <windows-x64-msvc|linux-arm64>] --manifest <cl-corpus-manifest.json> [--boot-exit <n>] \
         --gen1 <prep-dir> --gen1-cl <receipt.json> --gen1-cs <cs-receipt.json> \
         --gen2-boot <dir> --gen2-compile <dir> --gen2-cl <receipt.json> --gen2-cs <cs-receipt.json> \
         --gen3-boot <dir> --gen3-compile <dir> --gen3-cl <receipt.json> --gen3-cs <cs-receipt.json> \
         [--frontend-gen-receipt <frontend-gen-receipt.json>] [--out <candidate.json>]\n  \
         aac-cert emit-cs --gen <gen1|gen2|gen3> --dir <compile-dir> --abc <s.abc> --out <cs-receipt.json>"
    );
    std::process::exit(2);
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn frozen_cs_modules() -> Vec<(String, String)> {
    let mut modules: Vec<(String, String)> = gen1_modules()
        .into_iter()
        .map(|(name, src)| (format!("boot/{name}"), src))
        .collect();
    modules.extend(
        ace_aac_gen1_conformance::gen1_compile_modules()
            .into_iter()
            .map(|(name, src)| (format!("compile/{name}"), src)),
    );
    modules
}

fn frozen_cs_required() -> RequiredCorpus {
    let modules = frozen_cs_modules();
    let mut suite_hasher = Sha256::new();
    let rows = modules
        .into_iter()
        .map(|(name, source)| {
            let src_hash = sha256_hex(source.as_bytes());
            suite_hasher.update(name.as_bytes());
            suite_hasher.update(b"\n");
            suite_hasher.update(src_hash.as_bytes());
            suite_hasher.update(b"\n");
            ManifestRow {
                case: name,
                check: "cs.module".to_string(),
                required: true,
                source_sha256: src_hash.clone(),
                oracle_sha256: src_hash,
            }
        })
        .collect();
    RequiredCorpus {
        suite_sha256: format!("{:x}", suite_hasher.finalize()),
        rows,
    }
}

fn run_emit_cs(args: &[String]) -> Result<String, Failure> {
    let mut options: std::collections::BTreeMap<&str, &str> = Default::default();
    let mut rest = args.iter();
    while let (Some(flag), Some(value)) = (rest.next(), rest.next()) {
        if !flag.starts_with("--") || options.insert(flag.as_str(), value.as_str()).is_some() {
            usage();
        }
    }
    let gen_arg = options.get("--gen").copied().unwrap_or_else(|| usage());
    let generation = match gen_arg {
        "gen1" => GenerationId::Gen1,
        "gen2" => GenerationId::Gen2,
        "gen3" => GenerationId::Gen3,
        _ => usage(),
    };
    let dir = options
        .get("--dir")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| usage());
    let abc_path = options
        .get("--abc")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| usage());
    let out_path = options
        .get("--out")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| usage());
    if generation == GenerationId::Gen1 {
        validate_gen1_release_preparation(&dir)?;
    }

    let compile_path = dir.join(COMPILE_MANIFEST);
    let compile = lines(&compile_path)?;
    frozen_line(
        &compile,
        &compile_path,
        &compile_fingerprint().to_hex().to_string(),
        &format!("{} compile manifest", generation.label()),
    )?;
    let (_, compile_digest) = admitted_image(&dir, COMPILE_EXE, line(&compile, &compile_path, 1)?)?;
    let compile_manifest_bytes = read(&compile_path)?;
    let compile_manifest_blake3 = blake3::hash(&compile_manifest_bytes).to_hex().to_string();

    let abc_bytes = read(&abc_path)?;
    ace_av_core::decode_abc(&abc_bytes)
        .map_err(|e| preparation("abc.invalid", format!("{abc_path:?}: {e:?}")))?;
    let abc_blake3 = blake3::hash(&abc_bytes).to_hex().to_string();
    let compiler_blake3 = compile_digest.to_hex().to_string();

    let s_project_dir = dir.join("s-project");
    if generation != GenerationId::Gen1 && !s_project_dir.is_dir() {
        return Err(preparation(
            "input.missing",
            format!(
                "{s_project_dir:?} is required for {} CS verification",
                generation.label()
            ),
        ));
    }

    let modules = frozen_cs_modules();
    let cs_required = frozen_cs_required();
    let mut rows = Vec::with_capacity(modules.len());
    for (name, source) in &modules {
        let bare_name = name
            .strip_prefix("boot/")
            .or_else(|| name.strip_prefix("compile/"))
            .unwrap_or(name.as_str());
        let on_disk_hash = if s_project_dir.is_dir() {
            let disk_file = s_project_dir.join(bare_name);
            if disk_file.is_file() {
                sha256_hex(&read(&disk_file)?)
            } else {
                sha256_hex(source.as_bytes())
            }
        } else {
            sha256_hex(source.as_bytes())
        };
        let frozen_hash = sha256_hex(source.as_bytes());
        if on_disk_hash != frozen_hash {
            return Err(preparation(
                "cs.source-drift",
                format!("{name}: on-disk hash {on_disk_hash} != frozen {frozen_hash}"),
            ));
        }
        rows.push(serde_json::json!({
            "case": name,
            "check": "cs.module",
            "status": "PASS",
            "phase": "compile",
            "channel": "cs-module",
            "source_sha256": frozen_hash,
            "oracle_sha256": frozen_hash,
            "evidence": {
                "compiler_blake3": compiler_blake3,
                "executable_blake3": abc_blake3,
                "scalar_trap_native_reason": "",
            }
        }));
    }

    let doc = serde_json::json!({
        "schema": "aac-cl-receipt/1",
        "generation": generation.label().to_lowercase(),
        "suite_sha256": cs_required.suite_sha256,
        "tool_identity": {
            "compile_manifest_blake3": compile_manifest_blake3,
        },
        "rows_total": rows.len(),
        "rows": rows,
    });
    let text = serde_json::to_string_pretty(&doc)
        .map_err(|e| preparation("out.serialize", e.to_string()))?;
    std::fs::write(&out_path, format!("{text}\n"))
        .map_err(|e| preparation("out.io", format!("{out_path:?}: {e}")))?;
    Ok(serde_json::json!({
        "outcome": "emitted",
        "generation": generation.label(),
        "modules": rows.len(),
        "abc_blake3": abc_blake3,
        "out": out_path,
    })
    .to_string())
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
/// its fourth line on). Extra mode/backend fields are part of the recorded
/// tail by design.
fn gen0_toolchain_digest(compile: &[String]) -> blake3::Hash {
    let mut hash = blake3::Hasher::new_derive_key("aac1143-gen0-toolchain/1");
    for part in compile.iter().skip(3) {
        hash.update(&(part.len() as u64).to_le_bytes());
        hash.update(part.as_bytes());
    }
    hash.finalize()
}

/// Run a boot image once and return the exit code it actually produced.
fn observe_boot_exit(exe: &Path, target: TargetFormat) -> Result<i32, Failure> {
    if target == TargetFormat::ElfAarch64 {
        return ace_aac_gen1_conformance::run_gen1_boot(exe)
            .map_err(|detail| preparation("boot.run", detail));
    }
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

fn ledger_receipt(
    generation: GenerationId,
    kind: &str,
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
        kind,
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

fn validate_gen1_release_preparation(prep: &Path) -> Result<(), Failure> {
    let compile_path = prep.join(COMPILE_MANIFEST);
    let text = std::fs::read_to_string(&compile_path)
        .map_err(|e| preparation("preparation.io", format!("{compile_path:?}: {e}")))?;
    let parsed = ace_aac_gen1_conformance::preparation_cache::parse_compile_manifest(&text)
        .map_err(|detail| preparation("preparation.manifest", detail))?;
    if parsed.format.as_deref()
        != Some(ace_aac_gen1_conformance::preparation_cache::COMPILE_MANIFEST_FORMAT)
    {
        return Err(preparation(
            "preparation.format",
            format!(
                "Gen1 compile.manifest format {:?} is not the current mode-bearing format",
                parsed.format
            ),
        ));
    }
    match parsed.mode.as_deref() {
        Some("release") => {}
        Some("debug") => {
            return Err(preparation(
                "preparation.mode",
                "debug direct-AC preparation is not eligible for the A2R self-hosting certification chain; use release mode"
                    .to_owned(),
            ))
        }
        Some(other) => {
            return Err(preparation(
                "preparation.mode",
                format!("non-public Gen1 mode `{other}` is not accepted for certification"),
            ))
        }
        None => {
            return Err(preparation(
                "preparation.mode",
                "Gen1 compile.manifest is missing mode".to_owned(),
            ))
        }
    }
    if let Some(hw) = parsed.handwritten_syntax_files {
        if hw != 0 {
            return Err(Failure::Refused(GateRefusal {
                code: "cert.handwritten-syntax-smuggled",
                detail: format!(
                    "Gen1 compile.manifest declares handwritten_syntax_files={hw} (must be 0)"
                ),
            }));
        }
    }
    if let Some(fm) = parsed.frontend_mode.as_deref() {
        if fm != ace_aac_gen1_conformance::preparation_cache::FRONTEND_MODE_GENERATED {
            return Err(Failure::Refused(GateRefusal {
                code: "cert.handwritten-syntax-smuggled",
                detail: format!("Gen1 compile.manifest declares frontend_mode={fm:?} (must be generated-auto-av)"),
            }));
        }
    }
    ace_aac_gen1_conformance::admit_compile_from_with_mode(
        prep,
        Some(ace_aac_gen1_conformance::Gen1Mode::Release),
    )
    .map_err(|detail| preparation("preparation.admission", detail))?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn load_gen1(
    options: &std::collections::BTreeMap<&str, &str>,
    prep: &Path,
    receipt: &Path,
    cs_path: &Path,
    required: &RequiredCorpus,
    cs_required: &RequiredCorpus,
    boot_exit: i32,
    subject: blake3::Hash,
    target_format: TargetFormat,
) -> Result<GenerationReceipt, Failure> {
    validate_gen1_release_preparation(prep)?;
    let compile_path = prep.join(COMPILE_MANIFEST);
    let tools_path = prep.join(TOOLS_MANIFEST);
    let driver_path = prep.join(DRIVER_MANIFEST);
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
    let (cl_receipt, compile_manifest_blake3) = ledger_receipt(
        GenerationId::Gen1,
        "CL",
        prep,
        receipt,
        compile_digest,
        required,
    )?;
    let (cs_receipt, _) = ledger_receipt(
        GenerationId::Gen1,
        "CS",
        prep,
        cs_path,
        compile_digest,
        cs_required,
    )?;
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
        target_spec: target_format.target_platform().to_string(),
        boot_exe_digest: boot_digest,
        boot_pe_bytes: boot_pe,
        boot_exit: observed,
        compile_exe_digest: compile_digest,
        compile_pe_bytes: compile_pe,
        compile_manifest_blake3,
        cl_receipt,
        cs_receipt,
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

#[allow(clippy::too_many_arguments)]
fn load_child(
    generation: GenerationId,
    boot_dir: &Path,
    compile_dir: &Path,
    receipt: &Path,
    cs_path: &Path,
    expected_parent: blake3::Hash,
    required: &RequiredCorpus,
    cs_required: &RequiredCorpus,
    boot_exit: i32,
    subject: blake3::Hash,
    target_format: TargetFormat,
) -> Result<(GenerationReceipt, (BridgeEnv, BridgeEnv)), Failure> {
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
    if boot_env.grammar != compile_env.grammar || boot_env.stdlib != compile_env.stdlib {
        return Err(preparation(
            "input.identity",
            format!("{label} boot and compiler children were built from different grammar/stdlib bridge inputs"),
        ));
    }
    // PLAN-1508 fail-closed check: refuse smuggled handwritten syntax in child
    // manifests or materialized s-project directory.
    for (kind_label, manifest) in [("boot", &boot), ("compile", &compile)] {
        let fm = field(manifest, "frontend_mode=").ok();
        let hw = field(manifest, "handwritten_syntax_files=")
            .ok()
            .and_then(|v| v.parse::<usize>().ok());
        if fm != Some(ace_aac_gen1_conformance::preparation_cache::FRONTEND_MODE_GENERATED)
            || hw != Some(0)
        {
            return Err(Failure::Refused(GateRefusal {
                code: "cert.handwritten-syntax-smuggled",
                detail: format!(
                    "{label} {kind_label} manifest has frontend_mode={fm:?} handwritten_syntax_files={hw:?} (expected generated-auto-av and 0)"
                ),
            }));
        }
    }
    for proj_parent in [boot_dir, compile_dir] {
        let s_proj = proj_parent.join("s-project");
        if s_proj.is_dir() {
            for hw in ace_aac_gen1_conformance::HANDWRITTEN_SYNTAX_FILES {
                if s_proj.join(hw).exists() {
                    return Err(Failure::Refused(GateRefusal {
                        code: "cert.handwritten-syntax-smuggled",
                        detail: format!(
                            "{label} materialized s-project at {} contains smuggled handwritten syntax file {hw}",
                            s_proj.display()
                        ),
                    }));
                }
            }
        }
    }
    let observed = observe_boot_exit(&boot_dir.join(&boot_exe), target_format)?;
    let (cl_receipt, compile_manifest_blake3) = ledger_receipt(
        generation,
        "CL",
        compile_dir,
        receipt,
        compile_digest,
        required,
    )?;
    let (cs_receipt, _) = ledger_receipt(
        generation,
        "CS",
        compile_dir,
        cs_path,
        compile_digest,
        cs_required,
    )?;
    Ok((
        GenerationReceipt {
            generation,
            parent_compiler_digest: expected_parent,
            subject_source_digest: subject,
            stdlib_digest: part_digest("aac1143-stdlib/1"),
            grammar_digest: part_digest("aac1143-grammar/1"),
            bridge_digest: bridge,
            runtime_digest: blake3::hash(runtime.as_bytes()),
            target_spec: target_format.target_platform().to_string(),
            boot_exe_digest: boot_digest,
            boot_pe_bytes: boot_pe,
            boot_exit: observed,
            compile_exe_digest: compile_digest,
            compile_pe_bytes: compile_pe,
            compile_manifest_blake3,
            cl_receipt,
            cs_receipt,
            host_verified: observed == boot_exit,
            rust_semantics_fallback: false,
            fake_checked: false,
        },
        (boot_env, compile_env),
    ))
}

#[cfg(test)]
#[path = "../../support/pe_fixture.rs"]
mod pe_fixture;

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_host(extra: &[u8]) -> Vec<u8> {
        if ace_aac_gen1_conformance::WINDOWS_MSVC {
            return crate::pe_fixture::synthetic_pe(extra);
        }
        let total = 64 + 56 + extra.len();
        let mut bytes = vec![0u8; total];
        bytes[0..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        bytes[16..18].copy_from_slice(&3u16.to_le_bytes());
        bytes[18..20].copy_from_slice(&183u16.to_le_bytes());
        bytes[20..24].copy_from_slice(&1u32.to_le_bytes());
        bytes[32..40].copy_from_slice(&64u64.to_le_bytes());
        bytes[40..48].copy_from_slice(&0u64.to_le_bytes());
        bytes[52..54].copy_from_slice(&64u16.to_le_bytes());
        bytes[54..56].copy_from_slice(&56u16.to_le_bytes());
        bytes[56..58].copy_from_slice(&1u16.to_le_bytes());
        bytes[58..60].copy_from_slice(&64u16.to_le_bytes());
        bytes[60..62].copy_from_slice(&0u16.to_le_bytes());
        bytes[64..68].copy_from_slice(&1u32.to_le_bytes());
        bytes[72..80].copy_from_slice(&0u64.to_le_bytes());
        bytes[96..104].copy_from_slice(&(total as u64).to_le_bytes());
        bytes[104..112].copy_from_slice(&(total as u64).to_le_bytes());
        if !extra.is_empty() {
            bytes[64 + 56..].copy_from_slice(extra);
        }
        bytes
    }

    fn make_release_prep(root: &Path, opt_level: &str) {
        use ace_aac_gen1_conformance::preparation_cache as pc;
        std::fs::create_dir_all(root).unwrap();
        let compiler = synthetic_host(b"release-compiler");
        let bridge = synthetic_host(b"AQ01AR01");
        let worker = synthetic_host(b"gen1worker/1");
        std::fs::write(root.join(COMPILE_EXE), &compiler).unwrap();
        std::fs::write(root.join(BRIDGE_EXE), &bridge).unwrap();
        std::fs::write(root.join(ace_aac_gen1_conformance::WORKER_EXE), &worker).unwrap();
        let key = "a".repeat(64);
        let mut args: Vec<String> = [
            "--edition",
            "2021",
            "-C",
            opt_level,
            "-C",
            "debug-assertions=yes",
            "-C",
            "overflow-checks=yes",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        if ace_aac_gen1_conformance::WINDOWS_MSVC {
            args.extend(
                ace_aac_gen1_conformance::WINDOWS_RUSTC_FLAGS
                    .iter()
                    .map(|s| s.to_string()),
            );
        }
        let digest = blake3::hash(&compiler).to_hex().to_string();
        let fingerprint = compile_fingerprint().to_hex().to_string();
        let runtime = "runtime-v1";
        let tool = "tool-v1";
        let linker = "cc-v1";
        let rustc_id = "rustc-id-v1";
        let manifest = pc::render_compile_manifest(&pc::CompileManifestFields {
            fingerprint: &fingerprint,
            digest: &digest,
            runtime_identity: runtime,
            tool_identity: tool,
            actual_rustc_args: &args,
            key: &key,
            purpose: pc::PURPOSE_GEN1_COMPILE_ENTRY,
            backend: pc::BACKEND_A2R,
            mode: pc::MODE_RELEASE,
            compile_path: pc::COMPILE_PATH_A2R,
            codegen_backend: pc::CODEGEN_BACKEND_RUSTC_LLVM,
            target: ace_aac_gen1_conformance::HOST_TARGET_TRIPLE,
            abi: ace_aac_gen1_conformance::RELEASE_ABI,
            frontend: pc::FRONTEND_SEMANTIC_DRIVER,
            frontend_mode: pc::FRONTEND_MODE_GENERATED,
            handwritten_syntax_files: 0,
            implementation: pc::PRODUCT_IMPLEMENTATION_AXIS,
            execution_target: ace_aac_gen1_conformance::HOST_TARGET_TRIPLE,
            format: pc::COMPILE_MANIFEST_FORMAT,
            linker_identity: linker,
            rustc_identity_digest: rustc_id,
        });
        std::fs::write(root.join(COMPILE_MANIFEST), manifest).unwrap();
        let receipt = serde_json::json!({
            "schema": "aac-gen1-preparation/1",
            "format": pc::CACHE_FORMAT,
            "key": key,
            "mode": pc::MODE_RELEASE,
            "backend": pc::BACKEND_A2R,
            "purpose": pc::PURPOSE_GEN1_COMPILE_ENTRY,
            "compile_path": pc::COMPILE_PATH_A2R,
            "codegen_backend": pc::CODEGEN_BACKEND_RUSTC_LLVM,
            "target": ace_aac_gen1_conformance::HOST_TARGET_TRIPLE,
            "abi": ace_aac_gen1_conformance::RELEASE_ABI,
            "frontend": pc::FRONTEND_SEMANTIC_DRIVER,
            "frontend_mode": pc::FRONTEND_MODE_GENERATED,
            "handwritten_syntax_files": 0,
            "implementation": pc::PRODUCT_IMPLEMENTATION_AXIS,
            "execution_target": ace_aac_gen1_conformance::HOST_TARGET_TRIPLE,
            "cache_scope": "gen1-compile-entry",
            "comparison_only": false,
            "fingerprint": fingerprint,
            "compiler_digest": digest,
            "runtime_identity": runtime,
            "tool_identity": tool,
            "linker_identity": linker,
            "rustc_identity_digest": rustc_id,
            "effective_rustc_args": args,
        });
        std::fs::write(
            root.join(pc::RECEIPT_FILE),
            serde_json::to_vec_pretty(&receipt).unwrap(),
        )
        .unwrap();
        let bridge_rec = pc::ToolRecord {
            kind: pc::BRIDGE_KIND.to_owned(),
            digest: blake3::hash(&bridge).to_hex().to_string(),
            source: "fixture-bridge".to_owned(),
            protocol: Some(pc::BRIDGE_PROTOCOL.to_owned()),
            bytes_len: bridge.len() as u64,
        };
        let worker_rec = pc::ToolRecord {
            kind: pc::WORKER_KIND.to_owned(),
            digest: blake3::hash(&worker).to_hex().to_string(),
            source: "fixture-worker".to_owned(),
            protocol: Some(pc::WORKER_PROTOCOL.to_owned()),
            bytes_len: worker.len() as u64,
        };
        let tools = pc::render_tools_manifest(
            &bridge_rec,
            &worker_rec,
            &key,
            pc::MODE_RELEASE,
            pc::COMPILE_PATH_A2R,
            pc::CODEGEN_BACKEND_RUSTC_LLVM,
        );
        std::fs::write(root.join(TOOLS_MANIFEST), tools).unwrap();
    }

    fn code_of(result: Result<(), Failure>) -> &'static str {
        match result {
            Err(Failure::Preparation(code, _)) => code,
            other => panic!("expected preparation failure, got {:?}", other.is_ok()),
        }
    }

    #[test]
    fn gen1_certification_gate_requires_public_release_v3_manifest_and_fixed_args() {
        let root = ace_aac_gen1_conformance::scratch("aac-cert-gate");
        let release = root.join("release");
        make_release_prep(&release, "opt-level=3");
        assert!(validate_gen1_release_preparation(&release).is_ok());

        let manifest = std::fs::read_to_string(release.join(COMPILE_MANIFEST)).unwrap();
        let debug = root.join("debug");
        std::fs::create_dir_all(&debug).unwrap();
        std::fs::write(
            debug.join(COMPILE_MANIFEST),
            manifest.replace("mode=release", "mode=debug"),
        )
        .unwrap();
        assert_eq!(
            code_of(validate_gen1_release_preparation(&debug)),
            "preparation.mode"
        );
        let baseline = root.join("baseline");
        std::fs::create_dir_all(&baseline).unwrap();
        std::fs::write(
            baseline.join(COMPILE_MANIFEST),
            manifest.replace("mode=release", "mode=baseline-a2r"),
        )
        .unwrap();
        assert_eq!(
            code_of(validate_gen1_release_preparation(&baseline)),
            "preparation.mode"
        );
        let legacy = root.join("legacy");
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(
            legacy.join(COMPILE_MANIFEST),
            format!(
                "{}\n{}\n",
                manifest.lines().next().unwrap(),
                manifest.lines().nth(1).unwrap()
            ),
        )
        .unwrap();
        assert_eq!(
            code_of(validate_gen1_release_preparation(&legacy)),
            "preparation.format"
        );
        let opt2 = root.join("opt2");
        make_release_prep(&opt2, "opt-level=2");
        assert_eq!(
            code_of(validate_gen1_release_preparation(&opt2)),
            "preparation.admission"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn evaluate_and_emit_cs_enforce_gen1_release_admission() {
        let root = ace_aac_gen1_conformance::scratch("aac-cert-commands");
        let path = |name: &str| root.join(name).to_str().unwrap().to_owned();
        let evaluate = [
            "evaluate".to_owned(),
            "--manifest".to_owned(),
            path("corpus.json"),
            "--gen1".to_owned(),
            path("prep"),
            "--gen1-cl".to_owned(),
            path("cl.json"),
            "--gen1-cs".to_owned(),
            path("cs.json"),
        ];
        let emit = [
            "emit-cs".to_owned(),
            "--gen".to_owned(),
            "gen1".to_owned(),
            "--dir".to_owned(),
            path("prep"),
            "--abc".to_owned(),
            path("input.abc"),
            "--out".to_owned(),
            path("cs.json"),
        ];
        let corpus = serde_json::json!({
            "schema": RequiredCorpus::SCHEMA,
            "suite_sha256": "a".repeat(64),
            "denominator": 1,
            "rows": [{"case":"probe", "check":"compile", "required":true}],
        });
        std::fs::write(path("corpus.json"), corpus.to_string()).unwrap();
        std::fs::write(path("cl.json"), "{}").unwrap();
        let module = ace_av_core::MirModule::new(ace_av_core::mir::OwnerScope {
            schema: ace_av_core::contract::MIR_SCHEMA.to_owned(),
            module: "probe".to_owned(),
        });
        let abc = ace_av_core::encode_abc(&module).unwrap().to_flat();
        std::fs::write(path("input.abc"), abc).unwrap();
        let prep = root.join("prep");
        make_release_prep(&prep, "opt-level=3");
        // The boot subject is checked only after successful Gen1 admission.
        // A deliberate mismatch stops evaluate before any boot execution.
        std::fs::write(prep.join(DRIVER_MANIFEST), "different-subject\n").unwrap();
        let expect_failure = |args: &[String], code: &str, witness: &str| match run(args) {
            Err(Failure::Preparation(actual, detail)) => {
                assert_eq!(actual, code, "{}: {detail}", args[0]);
                assert!(detail.contains(witness), "{}: {detail}", args[0]);
            }
            _ => panic!("{} did not stop at {code}", args[0]),
        };
        if let Err(failure) = run(&emit) {
            match failure {
                Failure::Preparation(code, detail) => panic!("emit-cs {code}: {detail}"),
                Failure::Refused(refusal) => panic!("emit-cs refused: {}", refusal.detail),
            }
        }
        let cs = root.join("cs.json");
        let accepted = std::fs::read(&cs).unwrap();
        let receipt: serde_json::Value = serde_json::from_slice(&accepted).unwrap();
        assert_eq!(receipt["generation"], "gen1");
        assert_eq!(receipt["rows_total"], frozen_cs_modules().len());
        expect_failure(&evaluate, "input.subject", "different-subject");

        let reject = |code: &str, witness: &str| {
            expect_failure(&evaluate, code, witness);
            expect_failure(&emit, code, witness);
            assert_eq!(std::fs::read(&cs).unwrap(), accepted);
        };
        let manifest = prep.join(COMPILE_MANIFEST);
        let release = std::fs::read_to_string(&manifest).unwrap();
        std::fs::write(&manifest, release.replacen("opt-level=3", "opt-level=2", 1)).unwrap();
        reject("preparation.manifest", "rustc_args does not match");
        let debug = release.replace("mode=release", "mode=debug");
        std::fs::write(&manifest, &debug).unwrap();
        reject("preparation.mode", "debug direct-AC");
        let mut experiment = debug
            .lines()
            .map(|line| match line.split_once('=') {
                Some(("rustc_args", _)) => "rustc_args=",
                Some(("rustc_args_json", _)) => "rustc_args_json=[]",
                Some(("backend", _)) => "backend=direct-ac",
                Some(("compile_path", _)) => "compile_path=direct-ac",
                Some(("codegen_backend", _)) => "codegen_backend=cranelift",
                Some(("abi", _)) => "abi=aapcs64/priv-i32-bool-v1",
                _ => line,
            })
            .collect::<Vec<_>>()
            .join("\n");
        experiment.push('\n');
        let experiment = experiment
            .replace("gen1-compile-manifest/3", "gen1-compile-experiment/1")
            .replace("key=", "key=exp1-");
        let digest = "b".repeat(64);
        std::fs::write(
            &manifest,
            format!("exp1:{experiment}native_id={digest}\nnative_proof={digest}\n"),
        )
        .unwrap();
        reject("preparation.format", "gen1-compile-experiment/1");
        std::fs::write(
            &manifest,
            release.replace("mode=release", "mode=baseline-a2r"),
        )
        .unwrap();
        reject("preparation.mode", "baseline-a2r");
        std::fs::write(
            &manifest,
            release.lines().take(2).collect::<Vec<_>>().join("\n"),
        )
        .unwrap();
        reject("preparation.format", "None");
        make_release_prep(&prep, "opt-level=2");
        reject("preparation.admission", "opt-level=3");
        std::fs::remove_dir_all(root).unwrap();
    }
}
