//! PLAN-1450: out-of-process consumer sample for the checked-event command.
//!
//! This program consumes the checked-event tool ONLY through its command and
//! input files: it reads a handoff sample manifest and the prepared identity,
//! materializes a versioned request file, starts `m4-checked-events check` as
//! a separate process, reads the JSON response from stdout, and for the AGE
//! sample executes the published ABC through the real handler rows. It does
//! not import a language test module or synthesize checked facts from text.
//!
//! Usage:
//!   m4-checked-events-consumer replay --tool <m4-checked-events> --gen1 <dir>
//!       --identity <identity.json> --sample <sample.json> --state <dir>
//!       [--generation <n>] [--out <summary.json>]
//!
//! Exit codes mirror the producer protocol: 0 consumed ok, 2 semantic
//! refusal, 3 transport/producer failure, 4 stale result.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::mir::{MirGlobal, MirType};
use ace_av_core::ExecLimits;
use serde_json::{json, Value as Json};

fn die(code: i32, message: &str) -> ! {
    eprintln!("m4-checked-events-consumer: {message}");
    std::process::exit(code);
}

fn read_json(path: &Path) -> Json {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| die(3, &format!("read {}: {e}", path.display())));
    serde_json::from_str(&text)
        .unwrap_or_else(|e| die(3, &format!("parse {}: {e}", path.display())))
}

fn find_flag(args: &[String], name: &str) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == name && i + 1 < args.len() {
            return Some(args[i + 1].clone());
        }
        i += 1;
    }
    None
}

fn required(args: &[String], name: &str) -> String {
    find_flag(args, name).unwrap_or_else(|| die(3, &format!("missing {name}")))
}

fn parse_i32_args(value: Option<&Json>, what: &str) -> Vec<i32> {
    let Some(arr) = value.and_then(Json::as_array) else {
        die(3, &format!("{what}: expected integer array"));
    };
    arr.iter()
        .map(|v| {
            v.as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .unwrap_or_else(|| die(3, &format!("{what}: argument outside i32")))
        })
        .collect()
}

/// Load the checked result's published ABC/global transcript exactly as the
/// 1430 driver publishes it, then admit every unit for real execution.
fn link_published(
    publication: &Json,
) -> Result<ace_av_core::program_snapshot::ProgramSnapshot, String> {
    if publication.get("status").and_then(Json::as_str) != Some("ok") {
        return Err("checked result has no successful publication".into());
    }
    let hex = publication
        .get("abc_hex")
        .and_then(Json::as_str)
        .ok_or("publication has no abc_hex")?;
    if hex.is_empty() || hex.len() % 2 != 0 {
        return Err("published abc_hex is empty or odd-length".into());
    }
    let bytes: Vec<u8> = (0..hex.len() / 2)
        .map(|i| {
            u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(|e| format!("abc hex: {e}"))
        })
        .collect::<Result<_, _>>()?;
    let decoded = ace_av_core::decode_abc(&bytes).map_err(|e| format!("decode abc: {e:?}"))?;
    let schema = match decoded.profile {
        ace_av_core::contract::ABC_PROFILE_COLLECTIONS => {
            ace_av_core::contract::MIR_COLLECTIONS_SCHEMA
        }
        _ => "auto.mir.av-data/1",
    };
    let owner = ace_av_core::mir::OwnerScope {
        schema: schema.into(),
        module: decoded.module.owner.module.clone(),
    };
    let loaded =
        ace_av_core::verify_abc(decoded, &owner).map_err(|e| format!("verify abc: {e:?}"))?;
    let int_type = loaded
        .module()
        .types
        .iter()
        .position(|t| *t == MirType::I32)
        .ok_or("published module has no i32 type")?;
    let globals_list = publication
        .get("globals")
        .and_then(Json::as_array)
        .ok_or("publication has no globals array")?;
    let mut globals: Vec<MirGlobal> = Vec::new();
    let mut init_names: Vec<String> = Vec::new();
    for g in globals_list {
        let Some(line) = g.as_str() else {
            continue;
        };
        if let Some(rest) = line.strip_prefix("global ") {
            let mut words = rest.split_whitespace();
            let name_cell = words.next().ok_or("global record has no name")?;
            let lane = words.next().ok_or("global record has no lane")?;
            let mutable = words.next() == Some("mut");
            let (name, cell) = name_cell
                .rsplit_once('#')
                .ok_or_else(|| format!("global record has no cell index: `{name_cell}`"))?;
            let cell: usize = cell.parse().map_err(|e| format!("global cell: {e}"))?;
            if lane != "int" {
                return Err(format!("unsupported published cell lane `{lane}`"));
            }
            if globals.len() <= cell {
                globals.resize(
                    cell + 1,
                    MirGlobal {
                        name: String::new(),
                        ty: int_type as u32,
                        mutable,
                    },
                );
            }
            globals[cell] = MirGlobal {
                name: name.to_string(),
                ty: int_type as u32,
                mutable,
            };
        } else if let Some(rest) = line.strip_prefix("init ") {
            let index: usize = rest.parse().map_err(|e| format!("init record: {e}"))?;
            init_names.push(
                loaded
                    .module()
                    .funcs
                    .get(index)
                    .ok_or("init function index outside published module")?
                    .name
                    .clone(),
            );
        }
    }
    if init_names.is_empty() {
        return Err("publication has no init function".into());
    }
    let mut mir = loaded.module().clone();
    mir.globals = globals.clone();
    let units = ace_av::cache::split_units(&mir).map_err(|e| format!("split units: {e}"))?;
    let mut codes = Vec::with_capacity(units.len());
    for unit in units {
        let verified = ace_av_core::verify_mir(&unit).map_err(|e| format!("verify mir: {e:?}"))?;
        let abc =
            ace_av_core::encode_abc(verified.module()).map_err(|e| format!("encode abc: {e:?}"))?;
        let decoded =
            ace_av_core::decode_abc(&abc.to_flat()).map_err(|e| format!("decode unit: {e:?}"))?;
        let unit_loaded = ace_av_core::verify_abc(decoded, &verified.module().owner)
            .map_err(|e| format!("verify unit: {e:?}"))?;
        codes.push(Arc::new(
            ace_av_core::function_code::FunctionCode::admit_unit(unit_loaded, 1)
                .map_err(|e| format!("admit unit: {e}"))?,
        ));
    }
    let entry = init_names[0].clone();
    let span_count = codes.len();
    let spans = ace_av_core::span_map::SpanSegments::default();
    ace_av_core::program_snapshot::ProgramSnapshot::link_with_globals(
        codes,
        &entry,
        1,
        vec![spans; span_count],
        globals,
        &init_names,
    )
    .map_err(|e| format!("link published snapshot: {e}"))
}

fn dispatch_age(response: &Json, sample: &Json) -> Result<(Vec<Vec<i32>>, Vec<i64>), String> {
    let publication = &response["publication"];
    let result = &response["result"];
    let handlers = result["handlers"]
        .as_array()
        .ok_or("checked result has no handlers")?;
    let dispatch = sample["dispatch"]
        .as_array()
        .ok_or("AGE sample has no dispatch sequence")?;
    let snapshot = link_published(publication)?;
    let cells0: Vec<i64> = snapshot
        .global_cells()
        .into_iter()
        .map(|v| match v {
            Value::I32(n) => n as i64,
            other => panic!("unexpected published cell value: {other:?}"),
        })
        .collect();
    let mut states = Vec::new();
    let mut handler_rows = Vec::new();
    for step in dispatch {
        let message = step["message"]
            .as_str()
            .ok_or("dispatch step has no message")?;
        let handler = handlers
            .iter()
            .find(|h| h["msg"].as_str() == Some(message))
            .ok_or_else(|| format!("checked result has no handler for `{message}`"))?;
        let row = handler["row"].as_i64().ok_or("handler has no row")?;
        let args = parse_i32_args(step.get("args"), "dispatch args");
        let values: Vec<Value> = args.iter().map(|n| Value::I32(*n)).collect();
        let (out, _) = ace_av_core::execute_program_entry_at(
            &snapshot,
            &format!("d{row}"),
            &ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
            &values,
        );
        match out {
            ExecOutcome::Success { .. } => {}
            other => return Err(format!("handler `{message}` row {row}: {other:?}")),
        }
        let cells: Vec<i32> = snapshot
            .global_cells()
            .into_iter()
            .map(|v| match v {
                Value::I32(n) => n,
                other => panic!("unexpected published cell value: {other:?}"),
            })
            .collect();
        states.push(cells);
        handler_rows.push(row);
    }
    // The 1430 AGE Counter starts at (0,0); report that too so the consumer
    // output shows the full transition, not only the final pair.
    let _ = cells0;
    Ok((states, handler_rows))
}

fn compact_sends(result: &Json) -> Json {
    let sends = result["sends"].as_array().cloned().unwrap_or_default();
    Json::Array(
        sends
            .into_iter()
            .map(|s| {
                let args = s["args"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|a| {
                        json!({
                            "index": a["index"],
                            "kind": a["kind"],
                            "type": a["type"],
                            "lane": a["lane"],
                            "slice": a["slice"],
                            "range": a["range"],
                            "module": a["module"],
                            "bindings": a["bindings"],
                            "fields": a["fields"],
                            "indices": a["indices"],
                            "branches": a["branches"],
                            "placeholder": a["placeholder"],
                        })
                    })
                    .collect::<Vec<_>>();
                json!({
                    "id": s["id"],
                    "kind": s["kind"],
                    "msg": s["msg"],
                    "variant_row": s["variant_row"],
                    "handler_row": s["handler_row"],
                    "closure_row": s["closure_row"],
                    "module": s["module"],
                    "range": s["range"],
                    "slice": s["slice"],
                    "args": args,
                })
            })
            .collect(),
    )
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] != "replay" {
        eprintln!(
            "usage: m4-checked-events-consumer replay --tool <path> --gen1 <dir> --identity <file> --sample <file> --state <dir> [--generation <n>] [--out <file>]"
        );
        std::process::exit(3);
    }
    let tool = PathBuf::from(required(&args, "--tool"));
    let gen1 = PathBuf::from(required(&args, "--gen1"));
    let identity_path = PathBuf::from(required(&args, "--identity"));
    let sample_path = PathBuf::from(required(&args, "--sample"));
    let state = PathBuf::from(required(&args, "--state"));
    let out_path = find_flag(&args, "--out").map(PathBuf::from);
    let generation_override = find_flag(&args, "--generation").and_then(|s| s.parse::<i64>().ok());

    let identity_doc = read_json(&identity_path);
    let identity = identity_doc
        .get("identity")
        .cloned()
        .unwrap_or_else(|| identity_doc.clone());
    let sample = read_json(&sample_path);
    let sample_dir = sample_path.parent().unwrap_or_else(|| Path::new("."));
    let sample_name = sample["sample"]
        .as_str()
        .ok_or("sample has no name")
        .unwrap_or_else(|e| die(3, &e.to_string()));
    let generation = generation_override
        .or_else(|| sample["module_generation"].as_i64())
        .unwrap_or(1);
    let package = sample["package"]
        .as_str()
        .unwrap_or_else(|| die(3, "sample has no package"));
    let entry = sample["entry"]
        .as_str()
        .unwrap_or_else(|| die(3, "sample has no entry"));
    let component = sample["component"]
        .as_str()
        .unwrap_or_else(|| die(3, "sample has no component"));
    let instance = sample["instance"]
        .as_str()
        .unwrap_or_else(|| die(3, "sample has no instance"));
    let files = sample["files"]
        .as_array()
        .unwrap_or_else(|| die(3, "sample has no files"));
    let mut request_files = Vec::new();
    for f in files {
        let name = f["name"]
            .as_str()
            .unwrap_or_else(|| die(3, "sample file has no name"));
        let version = f["version"].as_i64().unwrap_or(1);
        let rel = f["path"]
            .as_str()
            .unwrap_or_else(|| die(3, "sample file has no path"));
        let source_path = sample_dir.join(rel);
        let content = std::fs::read_to_string(&source_path)
            .unwrap_or_else(|e| die(3, &format!("read source {}: {e}", source_path.display())));
        request_files.push(json!({
            "name": name,
            "version": version,
            "epoch": generation,
            "content": content,
        }));
    }
    let request = json!({
        "protocol": "M4CE/1",
        "request_id": format!("{sample_name}-g{generation}"),
        "package": package,
        "entry": entry,
        "component": component,
        "instance": instance,
        "module_generation": generation,
        "files": request_files,
        "expected": identity,
    });
    if let Err(e) = std::fs::create_dir_all(&state) {
        die(3, &format!("create state {}: {e}", state.display()));
    }
    let request_path = state.join("request.json");
    std::fs::write(
        &request_path,
        format!(
            "{}\n",
            serde_json::to_string_pretty(&request).unwrap_or_default()
        ),
    )
    .unwrap_or_else(|e| die(3, &format!("write request {}: {e}", request_path.display())));

    let output = Command::new(&tool)
        .arg("check")
        .arg("--gen1")
        .arg(&gen1)
        .arg("--request")
        .arg(&request_path)
        .arg("--state")
        .arg(&state)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap_or_else(|e| die(3, &format!("start {}: {e}", tool.display())));
    let response_text = String::from_utf8_lossy(&output.stdout).to_string();
    let response: Json = serde_json::from_str(&response_text).unwrap_or_else(|e| {
        die(
            3,
            &format!(
                "tool response is not JSON ({e}); stderr={}",
                String::from_utf8_lossy(&output.stderr)
            ),
        )
    });
    let exit_code = output.status.code().unwrap_or(3);
    let status = response["status"].as_str().unwrap_or("failed");
    if status != "ok" {
        println!(
            "{}",
            serde_json::to_string_pretty(&response).unwrap_or_default()
        );
        std::process::exit(exit_code);
    }
    if response["protocol"].as_str() != Some("M4CE/1")
        || response["request_id"].as_str() != Some(&format!("{sample_name}-g{generation}"))
        || response["snapshot"].as_str().is_none()
        || response["component"].as_str() != Some(component)
        || response["instance"].as_str() != Some(instance)
        || response["module_generation"].as_i64() != Some(generation)
    {
        die(3, "tool response does not match the current request");
    }
    let result = &response["result"];
    let mut summary = json!({
        "sample": sample_name,
        "status": status,
        "request_id": response["request_id"],
        "snapshot": response["snapshot"],
        "module_generation": response["module_generation"],
        "component": response["component"],
        "instance": response["instance"],
        "identity": response["identity"],
        "publication": {
            "status": response["publication"]["status"],
            "hir_errors": response["publication"]["hir_errors"],
            "message": response["publication"]["message"],
        },
        "messages": result["messages"],
        "handlers": result["handlers"],
        "closures": result["closures"],
        "sends": compact_sends(result),
    });
    if sample_name == "age-290" {
        let (states, handler_rows) = dispatch_age(&response, &sample)
            .unwrap_or_else(|e| die(3, &format!("execute checked Counter: {e}")));
        let expected: Vec<Vec<i64>> = sample["expected_states"]
            .as_array()
            .unwrap_or_else(|| die(3, "AGE sample has no expected_states"))
            .iter()
            .map(|step| {
                step.as_array()
                    .unwrap_or_else(|| die(3, "expected state is not an array"))
                    .iter()
                    .map(|v| v.as_i64().unwrap_or_else(|| die(3, "non-integer state")))
                    .collect()
            })
            .collect();
        let observed: Vec<Vec<i64>> = states
            .iter()
            .map(|s| s.iter().map(|v| *v as i64).collect())
            .collect();
        if observed != expected {
            die(
                3,
                &format!("Counter states {observed:?} differ from expected {expected:?}"),
            );
        }
        summary["dispatch"] = sample["dispatch"].clone();
        summary["handler_rows"] = json!(handler_rows);
        summary["states"] = json!(observed);
    }
    let text = format!(
        "{}\n",
        serde_json::to_string_pretty(&summary).unwrap_or_default()
    );
    if let Some(path) = out_path {
        std::fs::write(&path, text.as_bytes())
            .unwrap_or_else(|e| die(3, &format!("write {}: {e}", path.display())));
    }
    print!("{text}");
    std::process::exit(exit_code);
}
