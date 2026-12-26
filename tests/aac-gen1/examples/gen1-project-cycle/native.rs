//! Direct AC project control. No Gen1 or Worker request is involved.
use ace_native::{
    collections_observe::{self, Outcome},
    linux_exec::{open_aarch64_elf, run_aarch64_elf},
    linux_lang::{build_direct_ac_linux_project_for_target, LinuxAcBuildOutcome},
    mn_target::TargetDesc,
    MnError,
};
use serde_json::{json, Value};
use std::{
    env, fs,
    path::{Path, PathBuf},
    time::Instant,
};

use super::{elapsed, inventory, Result, Sources};

const ARM: TargetDesc = TargetDesc::LINUX_AARCH64;
const MAIN: &str = "use lib.answer\nfn main() int { return answer() }";
const LIB: &str = "pub fn answer() int { return 42 }";

const NUMERIC: &str = r#"fn step(n int, i int) int { return n + i }
fn main() int {
    var i = 0
    var n = 0
    for (i < 10000) {
        n = step(n, i)
        i = i + 1
    }
    return n - 49994958
}"#;
const TEXT: &str = r#"fn main() int {
    var xs = List<Str>.new()
    xs.push("你好")
    let n = xs.get(0).len()
    xs.clear()
    return 40+n+xs.len()
}"#;
const TEXT_LOOP: &str = r#"fn main() int {
    var xs = List<Str>.new()
    var i = 0
    var n = 0
    for (i < 128) {
        xs.push("你好")
        n = n + xs.get(0).len()
        xs.clear()
        i = i + 1
    }
    return n - 214 + xs.len()
}"#;
const CLEANUP: &str = r#"fn leaf() int { let xs = [1]; return xs[-1] }
fn main() int {
    try { return leaf() } catch e { if e == "IndexError: index -1 out of range" { return 42 }; return 0 }
}"#;

pub(super) fn run(root: &Path) -> Result<Value> {
    let libs = PathBuf::from(env::var_os("M35_RUNTIME_DIR").ok_or("missing M35_RUNTIME_DIR")?);
    if !libs.is_absolute() {
        return Err("M35_RUNTIME_DIR must be absolute".into());
    }
    let mut samples = Vec::new();
    // Vary the signature and result to expose stale callers and callees.
    for (scenario, main, lib, code) in [
        ("cold", MAIN, LIB, 42),
        ("reopen", MAIN, LIB, 42),
        ("body", MAIN, "pub fn answer() int { return 43 }", 43),
        (
            "signature",
            "use lib.answer\nfn main() int { return answer(1) }",
            "pub fn answer(n int) int { return n + 43 }",
            44,
        ),
        ("undo", MAIN, LIB, 42),
        ("elf_recovery", MAIN, LIB, 42),
    ] {
        let files = [("main.at", main), ("lib.at", lib)];
        samples.push(measure(root, &libs, scenario, &files, code, false)?);
    }
    for (scenario, src, collections) in [
        ("project_entry", "fn main() int { return 42 }", false),
        ("numeric_calls_10000", NUMERIC, false),
        ("collection_ownership", TEXT, true),
        ("collection_error_cleanup", CLEANUP, true),
        ("text_collection_128", TEXT_LOOP, true),
    ] {
        samples.push(measure(
            root,
            &libs,
            scenario,
            &[("main.at", src)],
            42,
            collections,
        )?);
    }
    Ok(json!({
        "mode":null, "producer":"direct AC / build_direct_ac_linux_project_for_target",
        "target":ARM.triple(), "abi":ARM.abi_tag(),
        "compile_scope":"in-memory inventory through ELF link and publication; separate output directory per build",
        "run_scope":"run_aarch64_elf includes validation, sealed snapshot, process startup, execution and capture",
        "objects":"receipt inputs including wrapper, excluding runtime archive; individual object sizes unavailable after link cleanup",
        "samples":samples
    }))
}

// The production decoder checks the process and arena budgets, text and
// collection releases, duplicate counters, and the trap protocol.
fn cleanup(code: i32, stderr: &str) -> Result<Value> {
    let obs = collections_observe::decode(Some(code), stderr.as_bytes())?;
    if obs.outcome != Outcome::Return(code)
        || obs.resources["allocs"] == 0
        || obs.resources["arena_peak"] == 0
        || stderr.lines().any(|s| s.starts_with("MN-LANG-"))
    {
        return Err(format!("unexpected collection result or no allocations: {stderr}").into());
    }
    Ok(json!({"resources":obs.resources,"text":obs.text}))
}

fn measure(
    root: &Path,
    libs: &Path,
    scenario: &str,
    sources: Sources<'_>,
    code: i32,
    collections: bool,
) -> Result<Value> {
    let start = Instant::now();
    let dir = root.join(scenario);
    fs::create_dir(&dir)?;
    let elf = dir.join("program.elf");
    let compile = Instant::now();
    let files = sources
        .iter()
        .map(|&(name, src)| (name.to_owned(), src.to_owned()))
        .collect();
    let outcome = build_direct_ac_linux_project_for_target(
        ARM,
        "main.at",
        files,
        "d_main",
        &[],
        &dir,
        &elf,
        &libs.join("libac_text_runtime.a"),
        &libs.join("libace_collections_runtime.a"),
        None,
        1404,
    );
    let compile_ns = elapsed(compile);
    let LinuxAcBuildOutcome::Ready {
        arm,
        link: Some(mut link),
        target,
        abi,
        elf_path,
        ..
    } = outcome
    else {
        return Err(format!("{scenario}: {outcome:?}").into());
    };
    assert_eq!(
        (target.as_str(), abi.as_str()),
        (ARM.triple(), ARM.abi_tag())
    );
    assert_eq!(
        arm,
        if collections {
            "collections"
        } else {
            "generic"
        }
    );
    assert_eq!(link.exe_path, elf);
    assert_eq!(Path::new(&elf_path), elf);
    let image = fs::read(&elf)?;
    let digest = blake3::hash(&image);
    assert_eq!(link.arm_digest(), Some(digest));
    let receipt = fs::read_to_string(&link.receipt_path)?;
    assert!(receipt.contains(&format!("image blake3={digest}")));
    assert!(
        receipt.contains("runtime blake3=") && !receipt.contains("--allow-multiple-definition")
    );
    let objects = receipt.lines().filter(|s| s.starts_with("input ")).count();
    assert!(objects > 1 && receipt.lines().any(|s| s == format!("objs: {objects}")));
    let recovery_ns = if scenario == "elf_recovery" {
        // Tamper only with EI_PAD in a private copy. A structurally valid
        // image must still be refused by the link-time digest check.
        let change = Instant::now();
        let mut altered = image.clone();
        altered[15] ^= 1;
        let copy = dir.join("altered.elf");
        fs::copy(&elf, &copy)?;
        fs::write(&copy, altered)?;
        link.exe_path = copy;
        assert!(
            matches!(open_aarch64_elf(&link), Err(MnError::Admit("elf",why)) if why=="image changed since link")
        );
        link.exe_path = elf;
        Some(elapsed(change))
    } else {
        None
    };
    let run = Instant::now();
    let output = run_aarch64_elf(&link, &[] as &[&str])?;
    let run_ns = elapsed(run);
    let stderr = String::from_utf8(output.stderr)?;
    assert_eq!(
        (output.signal, output.exit_code),
        (None, Some(code)),
        "{scenario}: {stderr}"
    );
    assert!(output.stdout.is_empty(), "{scenario}: unexpected output");
    let counters = if collections {
        cleanup(code, &stderr)?
    } else {
        assert!(stderr.is_empty(), "{scenario}: {stderr}");
        Value::Null
    };
    let wall_ns = elapsed(start);
    Ok(json!({
        "case":if sources.len()>1 {"cross_module"} else {scenario}, "scenario":scenario,
        "sources":inventory(sources), "arm":arm, "exit_code":code, "collections":counters,
        "wall_ns":wall_ns, "compile_ns":compile_ns, "run_ns":run_ns, "bad_elf_reject_restore_ns":recovery_ns,
        "object_count":objects, "object_bytes":null, "elf_bytes":image.len(), "elf_blake3":digest.to_string(),
        "receipt_blake3":blake3::hash(receipt.as_bytes()).to_string()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_requires_complete_metrics() {
        assert!(cleanup(42, "").is_err());
        assert!(cleanup(42, "MN-COLL live=0\nMN-COLL bytes=0\n").is_err());
    }
}
