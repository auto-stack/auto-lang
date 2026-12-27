//! One fresh, source-bound consumer per PLAN-1481 measurement. The parent
//! times the whole process. This binary never prepares or recompiles tools.
//!
//! gen1-observe fingerprint
//! gen1-observe compile CASE
//! gen1-observe worker CASE [--trace]
//! gen1-observe snapshot CASE       (pinned Spark experiment only)
//! gen1-observe compare FILE_A FILE_X
#[path = "gen1-cycle/semantic.rs"]
mod semantic;
use ace_aac_gen1_conformance::{self as gen1, mode_diff, preparation_cache as cache};
use ace_av_core::contract::{self, ExecOutcome, TrapKind, Value as AvValue};
use auto_tool_execution::{
    run_bounded, run_command_capture, BoundedPolicy, ExecutionSpec, ExitKind, StdioPolicy,
    TreeScope,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    hash::{BuildHasher, RandomState},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Debug, PartialEq)]
enum Expected {
    Value(i32, &'static str),
    Refused(&'static str),
    Trap(TrapKind, &'static str),
}

// 1449 spark_gen1 goldens, plus the two remaining batch cases frozen
// using the uninstrumented 1481 compiler. Values are checked independently.
fn fixture(case: &str) -> Result<(String, Expected)> {
    use Expected::*;
    let (expression, expected) = match case {
        "14" => (
            "2 + 3 * 4",
            Value(
                14,
                "862944cb1d884015e40603b4a0263e493196c6ccdfc3218e054942a623be0e57",
            ),
        ),
        "257" => (
            "257",
            Value(
                257,
                "1f922985464257d6397dfcce5c6f441c302e6b1471b70e2cf1877a07117f4a14",
            ),
        ),
        "43" => (
            "81 - 38",
            Value(
                43,
                "a299d41821d638911846d958d801b81dcd5947ad86ba89e5b3a4b89309926532",
            ),
        ),
        "17" => (
            "2 + 3 * 5",
            Value(
                17,
                "68ba81488cb4795d1c3016e187614cd50a82739cab30b79fd4aa8482ec586b9e",
            ),
        ),
        "42" => (
            "21 * 2",
            Value(
                42,
                "585f4752cf130e427465cc7c77d2dac380d6cb21c9f94a884b8ffec6a8df0205",
            ),
        ),
        "missing_name" => ("missing_name", Refused("ERROR bind.unresolved 0 23..35")),
        "marker" => (
            "missing_name",
            Refused("ERROR bind.unresolved.marker 0 23..35"),
        ),
        "trap" => ("42 / 0", Trap(TrapKind::DivByZero, "mn.trap.div-zero")),
        "overflow" => (
            "2147483647 + 1",
            Trap(TrapKind::IntOverflow, "mn.trap.add-overflow"),
        ),
        _ => return Err(format!("unknown case {case}").into()),
    };
    Ok((
        format!("fn main() int {{ return {expression} }}\n"),
        expected,
    ))
}

fn check_report(report: &str, expected: &Expected, abc: Option<u64>) -> Result<()> {
    match (expected, abc) {
        (Expected::Refused(want), None)
            if report == *want && mode_diff::extract_positions(report) == [(23, 35)] =>
        {
            Ok(())
        }
        (Expected::Value(..) | Expected::Trap(..), Some(n))
            if n > 0 && report == format!("MIR aac.base-mir/1 {n}") =>
        {
            Ok(())
        }
        _ => Err(
            format!("unexpected report {report:?}, ABC bytes {abc:?}, expected {expected:?}")
                .into(),
        ),
    }
}

fn verify_av(bytes: &[u8], expected: &Expected) -> Result<(ExecOutcome, ace_av_core::ExecTrace)> {
    let decoded = ace_av_core::decode_abc(bytes).map_err(|e| format!("decode: {e:?}"))?;
    let schema = match decoded.module.profile.as_str() {
        contract::AV_DATA_PROFILE => contract::MIR_DATA_SCHEMA,
        contract::AV_OWNED_PROFILE => contract::MIR_OWNED_SCHEMA,
        contract::AV_COLLECTIONS_PROFILE => contract::MIR_COLLECTIONS_SCHEMA,
        contract::AV_CLOSURES_PROFILE => contract::MIR_CLOSURES_SCHEMA,
        other => return Err(format!("unexpected profile {other}").into()),
    };
    let scope = ace_av_core::mir::OwnerScope {
        schema: schema.into(),
        module: "app.main".into(),
    };
    let checked = ace_av_core::verify_abc(decoded, &scope).map_err(|e| format!("verify: {e:?}"))?;
    let (outcome, trace) = ace_av_core::execute(&checked, &Default::default(), &Default::default());
    if trace.frames_remaining != 0 || trace.arena.as_ref().is_some_and(|a| a.live() != 0) {
        return Err("AV execution leaked frames or owned buffers".into());
    }
    match (&outcome, expected) {
        (
            ExecOutcome::Success {
                value: AvValue::I32(value),
                ..
            },
            Expected::Value(want, _),
        ) if value == want => Ok((outcome, trace)),
        (ExecOutcome::Trap { kind, .. }, Expected::Trap(want, _)) if kind == want => {
            Ok((outcome, trace))
        }
        _ => Err(format!("AV returned {outcome:?}, expected {expected:?}").into()),
    }
}

fn ns(start: Instant) -> u64 {
    start.elapsed().as_nanos() as u64
}

// Same environment and budget as run_compile_case. Bracket only the bounded
// compiler call so that reading its output and executing AV are charged apart.
fn compile(exe: &Path, input: &Path, expected: &Expected) -> Result<Value> {
    let dir = input.parent().ok_or("missing scratch parent")?;
    let report = dir.join("report.txt");
    let abc = dir.join("out.abc");
    let mut cmd = Command::new(exe);
    cmd.current_dir(dir)
        .env("A2X_RT_BUDGET", "33554432")
        .env("AAC1047_INPUT", input)
        .env("AAC1047_OUTPUT", &report)
        .env("AAC1047_TYPED", "1")
        .env("AAC1047_HIR", "mir")
        .env("AAC1055_ABC", &abc)
        .env_remove("AAC1047_PROJECT")
        .env_remove("AAC1047_STEPS")
        .env_remove("AAC1047_ARTIFACT")
        .env_remove("AAC1047_STAGED")
        .env_remove("AAC1047_FOREIGN_PATH")
        .env_remove("AAC1047_FOREIGN_AUTHORITY");
    let start = Instant::now();
    let child = run_command_capture(cmd, TreeScope::ProcessTree, Some(Duration::from_secs(8)))?;
    let compile_ns = ns(start);
    if !matches!(child.kind, ExitKind::Success) || compile_ns > 8_000_000_000 {
        return Err(format!("Gen1: {:?} {:?}", child.kind, child.stderr_lossy()).into());
    }
    let report = fs::read_to_string(report)?.trim_end().to_owned();
    let bytes = match fs::read(abc) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let length = bytes.as_ref().map(|b| b.len() as u64);
    check_report(&report, expected, length)?;
    let mut row = json!({
        "stages_ns": {"compile": compile_ns, "av": null},
        "bytes": {"abc": length, "objects": null, "elf": null},
        "report": report, "positions": mode_diff::extract_positions(&report),
        "abc_blake3": null, "value": null, "outcome": "refused",
    });
    if let Some(bytes) = bytes {
        let hash = format!("{:x}", Sha256::digest(&bytes));
        if let Expected::Value(_, want) = expected {
            if hash != *want {
                return Err(format!("unexpected ABC SHA256 {hash}, expected {want}").into());
            }
        }
        let start = Instant::now();
        let value = match verify_av(&bytes, expected)?.0 {
            ExecOutcome::Success {
                value: AvValue::I32(n),
                ..
            } => Some(n),
            _ => None,
        };
        row["stages_ns"]["av"] = json!(ns(start));
        row["value"] = json!(value);
        row["outcome"] = json!(if value.is_some() { "exit" } else { "trap" });
        row["abc_blake3"] = json!(blake3::hash(&bytes).to_hex().as_str());
        row["abc_sha256"] = json!(hash);
    }
    Ok(row)
}

fn checked_stages(trace: &Value, expected: &Expected, wall: u64) -> Result<Value> {
    let mut stages = trace["stages_ns"].clone();
    let elapsed = trace["elapsed_ns"]
        .as_u64()
        .ok_or("missing worker interval")?;
    let mut rest = elapsed;
    let refused = matches!(expected, Expected::Refused(_));
    let keys = ["admission", "compile", "bridge", "link", "run"];
    if elapsed > wall || stages.as_object().is_none_or(|map| map.len() != keys.len()) {
        return Err("invalid worker interval or unexpected stages".into());
    }
    for key in keys {
        let field = stages.get(key).ok_or_else(|| format!("missing {key}"))?;
        if refused && !matches!(key, "admission" | "compile") {
            if !field.is_null() {
                return Err(format!("unexpected {key} on refusal").into());
            }
        } else {
            let n = field
                .as_u64()
                .filter(|&n| n > 0)
                .ok_or_else(|| format!("invalid {key}"))?;
            rest = rest.checked_sub(n).ok_or("overlapping worker stages")?;
        }
    }
    for key in ["abc", "objects", "elf"] {
        let field = trace["bytes"].get(key).ok_or("missing byte count")?;
        if !(if refused {
            field.is_null()
        } else {
            field.as_u64().is_some_and(|n| n > 0)
        }) {
            return Err(format!("invalid bytes for {key}").into());
        }
    }
    check_report(
        trace["report"].as_str().ok_or("missing report")?,
        expected,
        trace["bytes"]["abc"].as_u64(),
    )?;
    stages["residual"] = json!(rest);
    stages["worker_io"] = json!(wall - elapsed);
    Ok(stages)
}

#[derive(PartialEq)]
enum WorkerTrace {
    Off,
    Timing,
    Snapshot,
}

fn worker(
    exe: &Path,
    input: &Path,
    expected: &Expected,
    mode: gen1::Gen1Mode,
    compiler: &cache::CompileManifest,
    tools: &cache::ToolsManifest,
    probe: WorkerTrace,
) -> Result<Value> {
    let trace = probe != WorkerTrace::Off;
    let dir = input.parent().ok_or("missing scratch parent")?;
    let nonce = format!("{:016x}", RandomState::new().hash_one(dir));
    let req = json!({"schema":"gen1worker/1","nonce":nonce, "mode":mode.as_str(),
        "prep_dir":exe.parent(), "source_path":input,"budget_ms":5000,"observe":["channel"]});
    let mut spec = ExecutionSpec::new([exe.as_os_str()]);
    spec.tree_scope = TreeScope::ProcessTree;
    spec.stdin = StdioPolicy::Piped;
    spec.stdin_data = Some(format!("{req}\n").into_bytes());
    spec.env.push(("TMPDIR".into(), dir.as_os_str().into()));
    spec.env_remove.push("ACE_GEN1_CYCLE_NONCE".into());
    spec.env_remove.push("ACE_GEN1_CYCLE_SNAPSHOT".into());
    if probe == WorkerTrace::Snapshot {
        spec.env
            .push(("ACE_GEN1_CYCLE_SNAPSHOT".into(), "1".into()));
    }
    if trace {
        spec.env
            .push(("ACE_GEN1_CYCLE_NONCE".into(), nonce.as_str().into()));
    }
    let start = Instant::now();
    let child = run_bounded(
        &spec,
        &BoundedPolicy {
            exec_deadline: Duration::from_secs(6),
            cleanup_deadline: Duration::from_secs(1),
            stdout_cap: Some(65536),
            stderr_cap: Some(65536),
        },
    )?;
    let wall = ns(start);
    if child.kind != ExitKind::Success || child.cleanup_elapsed.is_some() {
        return Err(format!(
            "worker: {:?} cleanup {:?}",
            child.kind, child.cleanup_elapsed
        )
        .into());
    }
    if fs::read_dir(dir)?.count() != 1 || !input.is_file() {
        return Err("worker leaked a workspace or lost the input".into());
    }
    let message: Value = serde_json::from_slice(&child.stdout.ok_or("missing stdout")?)?;
    if message["schema"] != "gen1worker/1" || message["nonce"] != nonce {
        return Err("wrong worker schema or nonce".into());
    }
    let outcome = &message["outcome"];
    let evidence = &outcome["evidence"];
    let terminal = match expected {
        Expected::Value(..) | Expected::Trap(..) => {
            let (code, trap, terminal) = match expected {
                Expected::Value(want, _) => (*want, Value::Null, "exit"),
                Expected::Trap(_, reason) => (70, json!({"native_reason":reason}), "trap"),
                Expected::Refused(_) => unreachable!(),
            };
            if outcome["kind"] != "exit"
                || outcome["code"] != code
                || evidence["scalar_trap"] != trap
                || outcome["channel"]["kind"] != "value"
                || outcome["channel"]["payload"] != code
                || outcome["channel"]["observable"] != true
                || outcome["stdout"] != json!([])
                || outcome["stderr"] != json!([])
                || evidence["compiler_source_blake3"] != compiler.fingerprint
                || evidence["compiler_blake3"] != compiler.digest
                || evidence["bridge_blake3"] != tools.bridge.digest
                || evidence["source_blake3"] != blake3::hash(&fs::read(input)?).to_hex().as_str()
                || evidence["preparation_mode"] != mode.as_str()
                || evidence["compile_path"] != mode.compile_path()
                || evidence["codegen_backend"] != mode.codegen_backend()
                || evidence["target"] != gen1::SPARK_TARGET_TRIPLE
                || evidence["runtime"] != "none"
            {
                return Err(format!("unexpected worker outcome {outcome}").into());
            }
            for key in [
                "abc_blake3",
                "object_bundle_blake3",
                "executable_blake3",
                "link_receipt_blake3",
            ] {
                blake3::Hash::from_hex(
                    evidence[key]
                        .as_str()
                        .ok_or_else(|| format!("missing {key}"))?,
                )?;
            }
            terminal
        }
        Expected::Refused(_) if outcome["kind"] == "refused" => {
            check_report(
                outcome["report_head"].as_str().ok_or("missing refusal")?,
                expected,
                None,
            )?;
            "refused"
        }
        _ => return Err(format!("unexpected worker outcome {outcome}").into()),
    };
    let stderr = child.stderr.ok_or("missing stderr")?;
    let mut row = json!({
        "stages_ns": {"worker":wall}, "bytes": {"abc":null,"objects":null,"elf":null},
        "value":outcome["channel"]["payload"], "report":outcome["report_head"],
        "abc_blake3":evidence["abc_blake3"], "outcome":terminal, "evidence":evidence,
    });
    if trace {
        let detail: Value = serde_json::from_slice(&stderr)?;
        if detail["schema"] != "gen1-cycle-worker/1" || detail["nonce"] != nonce {
            return Err("wrong worker observation schema or nonce".into());
        }
        row["stages_ns"] = checked_stages(&detail, expected, wall)?;
        row["bytes"] = detail["bytes"].clone();
        row["report"] = detail["report"].clone();
        if probe == WorkerTrace::Snapshot {
            semantic::capture(&mut row, expected, &nonce, outcome, detail)?;
        }
    } else if !stderr.is_empty() {
        return Err(format!(
            "unexpected worker stderr: {}",
            String::from_utf8_lossy(&stderr)
        )
        .into());
    }
    Ok(row)
}

fn sample(kind: &str, case: &str, trace: bool, dir: &Path) -> Result<Value> {
    let start = Instant::now();
    let (src, expected) = fixture(case)?;
    let input = dir.join("main.at");
    fs::write(&input, src)?;
    let mode = gen1::expected_mode_from_env()?.ok_or("set ACE_GEN1_MODE")?;
    let snapshot = kind == "snapshot";
    let worker_run = kind == "worker" || snapshot;
    let exe = if worker_run {
        gen1::prepared_worker()?
    } else {
        gen1::prepared_compile()?
    };
    let root = exe.parent().ok_or("prep directory missing")?;
    let compiler =
        cache::parse_compile_manifest(&fs::read_to_string(root.join(gen1::COMPILE_MANIFEST))?)?;
    let tools = cache::parse_tools_manifest(&fs::read_to_string(root.join(gen1::TOOLS_MANIFEST))?)?;
    let fingerprint = gen1::compile_fingerprint().to_hex().to_string();
    if compiler.fingerprint != fingerprint || compiler.mode.as_deref() != Some(mode.as_str()) {
        return Err("stale preparation identity".into());
    }
    let setup_ns = ns(start);
    let mut row = if worker_run {
        let probe = if snapshot {
            if compiler.format.as_deref() != Some(gen1::native_identity::EXP_FORMAT) {
                return Err("snapshot requires a pinned Gen1 experiment".into());
            }
            WorkerTrace::Snapshot
        } else if trace {
            WorkerTrace::Timing
        } else {
            WorkerTrace::Off
        };
        worker(exe, &input, &expected, mode, &compiler, &tools, probe)?
    } else {
        compile(exe, &input, &expected)?
    };
    row["stages_ns"]["setup"] = json!(setup_ns);
    row["kind"] = json!(kind);
    row["case"] = json!(case);
    row["trace"] = json!(trace || snapshot);
    row["mode"] = json!(mode.as_str());
    row["fingerprint"] = json!(fingerprint);
    row["compiler_blake3"] = json!(compiler.digest);
    row["worker_blake3"] = json!(tools.worker.digest);
    row["bridge_blake3"] = json!(tools.bridge.digest);
    if snapshot {
        row["preparation_key"] = json!(compiler.key);
        semantic::observation(&row, case)?;
    }
    Ok(row)
}

fn run() -> Result<Value> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    if args == ["fingerprint"] {
        return Ok(json!({"fingerprint": gen1::compile_fingerprint().to_hex().as_str()}));
    }
    if args.len() == 3 && args[0] == "compare" {
        return semantic::compare(&args[1], &args[2]);
    }
    let trace = args.len() == 3 && args[0] == "worker" && args[2] == "--trace";
    if !gen1::SPARK
        || (!trace && args.len() != 2)
        || !matches!(args[0].as_str(), "worker" | "compile" | "snapshot")
        || (args[0] == "snapshot" && !semantic::CASES.contains(&args[1].as_str()))
    {
        return Err(
            "expected Spark: gen1-observe fingerprint | compile CASE | worker CASE [--trace] | snapshot CASE | compare FILE_A FILE_X"
                .into(),
        );
    }
    let start = Instant::now();
    let root = PathBuf::from(env::var_os("AUTO_PLAN_ARTIFACTS").ok_or("set AUTO_PLAN_ARTIFACTS")?);
    if !root.is_absolute() || !root.is_dir() {
        return Err("absolute existing artifact root required".into());
    }
    let dir = root.join(format!(
        "observe-{}-{:016x}",
        std::process::id(),
        RandomState::new().hash_one(())
    ));
    fs::create_dir(&dir)?;
    let result = sample(&args[0], &args[1], trace, &dir);
    fs::remove_dir_all(&dir)?;
    let mut row = result?;
    let elapsed = ns(start);
    let own = row["stages_ns"]
        .as_object()
        .ok_or("missing stages")?
        .values()
        .try_fold(elapsed, |left, n| {
            left.checked_sub(n.as_u64().unwrap_or(0))
                .ok_or("overlapping sample stages")
        })?;
    row["elapsed_ns"] = json!(elapsed);
    row["stages_ns"]["parent"] = json!(own);
    Ok(row)
}

fn main() {
    match run() {
        Ok(row) => println!("{row}"),
        Err(e) => {
            println!("{}", json!({"error":e.to_string()}));
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_duplicate_and_overlapping_stage_accounting() {
        let (_, expected) = fixture("43").unwrap();
        let mut trace = json!({
            "elapsed_ns":20,
            "stages_ns":{"admission":1,"compile":2,"bridge":3,"link":4,"run":5},
            "bytes":{"abc":210,"objects":100,"elf":300},
            "report":"MIR aac.base-mir/1 210",
        });
        let stages = checked_stages(&trace, &expected, 25).unwrap();
        assert_eq!(stages["residual"], 5);
        assert_eq!(stages["worker_io"], 5);
        assert!(checked_stages(&trace, &expected, 19).is_err());
        trace["stages_ns"]["worker"] = json!(20);
        assert!(checked_stages(&trace, &expected, 25).is_err());
        trace["stages_ns"].as_object_mut().unwrap().remove("worker");
        trace["stages_ns"]["link"] = json!(16);
        assert!(checked_stages(&trace, &expected, 25).is_err());
        trace["stages_ns"].as_object_mut().unwrap().remove("link");
        assert!(checked_stages(&trace, &expected, 25).is_err());
    }

    #[test]
    fn refusal_has_exact_location_and_no_artifact_or_codegen() {
        let (_, expected) = fixture("missing_name").unwrap();
        let mut trace = json!({
            "elapsed_ns":8,
            "stages_ns":{"admission":1,"compile":4,"bridge":null,"link":null,"run":null},
            "bytes":{"abc":null,"objects":null,"elf":null},
            "report":"ERROR bind.unresolved 0 23..35",
        });
        checked_stages(&trace, &expected, 10).unwrap();
        assert!(checked_stages(&trace, &fixture("marker").unwrap().1, 10).is_err());
        trace["stages_ns"]["bridge"] = json!(1);
        assert!(checked_stages(&trace, &expected, 10).is_err());
        trace["stages_ns"]["bridge"] = Value::Null;
        trace["bytes"]["abc"] = json!(1);
        assert!(checked_stages(&trace, &expected, 10).is_err());
        trace["bytes"]["abc"] = Value::Null;
        trace["report"] = json!("ERROR bind.unresolved 0 22..35");
        assert!(checked_stages(&trace, &expected, 10).is_err());
    }
}
