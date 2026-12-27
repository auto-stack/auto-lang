//! The checked-events driver publishes an executable ABC closure and a
//! separate table of global cells. Consume both, as in checked_events.rs.
use std::{env, fs, path::PathBuf, sync::Arc, time::Instant};

use ace_aac_gen1_conformance as gen1;
use ace_aac_syntax_conformance::m4_checked_events::{compile_entry, run_events_project};
use ace_av_core::{
    contract::{self, ExecOutcome, Value},
    function_code::FunctionCode,
    mir::{MirGlobal, MirInstr, MirType, OwnerScope},
    program_snapshot::ProgramSnapshot,
    span_map::SpanSegments,
};
use serde_json::{json, Value as Json};

use super::{elapsed, inventory, Result, Sources};

// PLAN-1430 fixtures. Keep the original spelling and byte offsets, including
// the independent file-local and catalog-wide spans of the second import.
const COUNTER: &str = "node Counter {\n    msg Msg {\n        Add(int)\n        Reset\n    }\n    model {\n        count int = 0\n        last int = 0\n    }\n    on Tick { count = count + 1 }\n    on {\n        .Add(delta) -> {\n            .count += delta\n            .last = delta\n        }\n        .Reset -> {\n            .count = 0\n            .last = 0\n        }\n    }\n    view { text \"c\" {} }\n}\n";
const ALIASED: &str = "use pkg_a.util.val as val_a\nuse pkg_b.util.val as val_b\nfn helper(x int) int {\n    return val_a() + val_b() + x\n}\nnode S {\n    msg Msg {\n        Set(int)\n    }\n    on {\n        .Set(v) -> {\n            .count = helper(v)\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"s\" {}\n    }\n}\n";
const CLASHING: &str = "use pkg_a.util.val\nuse pkg_b.util.val\nfn helper(x int) int {\n    return val() + x\n}\nnode S {\n    msg Msg {\n        Set(int)\n    }\n    on {\n        .Set(v) -> {\n            .count = helper(v)\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"s\" {}\n    }\n}\n";
const A: &str = "pub fn val() int { return 11 }\n";
const B: &str = "pub fn val() int { return 31 }\n";

pub(super) fn run() -> Result<Json> {
    let mode = gen1::expected_mode_from_env()?.ok_or("ACE_GEN1_MODE is required")?;
    let root = PathBuf::from(env::var_os("AAC1053_GEN1_DIR").ok_or("missing AAC1053_GEN1_DIR")?);
    let start = Instant::now();
    let exe = gen1::admit_consumer(&root, Some(mode))?.0;
    let digest = blake3::hash(&fs::read(&exe)?);
    let admission_ns = elapsed(start);
    let changed = ALIASED.replace("val_a()", "val_a(1)");
    let mut samples = Vec::new();
    for (scenario, a, main, expect) in [
        ("cold", A, ALIASED, Some(49)),
        ("reopen", A, ALIASED, Some(49)),
        (
            "body",
            "pub fn val() int { return 12 }\n",
            ALIASED,
            Some(50),
        ),
        (
            "signature",
            "pub fn val(n int) int { return n + 12 }\n",
            changed.as_str(),
            Some(51),
        ),
        ("undo", A, ALIASED, Some(49)),
        ("conflict", A, CLASHING, None),
        ("abc_recovery", A, ALIASED, Some(49)),
    ] {
        let files = [("pkg_a/util", a), ("pkg_b/util", B), ("main", main)];
        let sample = measure(scenario, &files, "", expect)?;
        samples.push(sample);
    }
    for i in [1, 4, 6] {
        assert_eq!(samples[0]["abc_blake3"], samples[i]["abc_blake3"]);
    }
    let p = COUNTER.find("Add(delta)").unwrap() + 4;
    let probe = format!("Add|int|{p},{}|0,0|", p + 5);
    samples.push(measure("counter", &[("main", COUNTER)], &probe, None)?);
    // Both readers re-admit the current directory. Cross-check identities
    // again outside the individual project costs.
    assert_eq!(compile_entry()?, exe);
    assert_eq!(gen1::admit_consumer(&root, Some(mode))?.0, exe);
    assert_eq!(blake3::hash(&fs::read(&exe)?), digest);
    Ok(json!({
        "producer":"prepared Gen1 / run_events_project", "mode":mode.as_str(),
        "compile_fingerprint":gen1::compile_fingerprint().to_string(),
        "gen1_blake3":digest.to_string(), "preflight_ns":admission_ns,
        "admission_scope":"syntax re-admission before each compiler invocation",
        "compile_scope":"child through report publication, nested inside project_io_compile_ns (scratch, writes, admission, child and readback)",
        "run_scope":"AV dispatch and cell assertions; no native project output from Spark Worker",
        "samples":samples
    }))
}

fn one<'a>(report: &'a str, key: &str) -> Result<&'a str> {
    let mut lines = report.lines().filter_map(|s| s.strip_prefix(key));
    let value = lines.next().ok_or_else(|| format!("missing {key}"))?;
    if lines.next().is_some() {
        return Err(format!("duplicate {key}").into());
    }
    Ok(value)
}

fn check_conflict(report: &str) -> Result<()> {
    let bad = "pkg_b.util.val";
    let p = CLASHING.find(bad).unwrap();
    let q = p + bad.len();
    let offset = A.len() + B.len();
    let diagnostic = format!("-10|use-path {}..{} 2 {p}..{q}", offset + p, offset + q);
    if one(report, "BIND|")? != diagnostic
        || report
            .lines()
            .any(|s| s.starts_with("ABC|") || s.starts_with("HIR|"))
    {
        return Err(format!("incorrect rejection or publication: {report}").into());
    }
    Ok(())
}

fn abc_bytes(hex: &str) -> Result<Vec<u8>> {
    if hex.is_empty() || hex.len() % 2 != 0 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("expected nonempty hex ABC".into());
    }
    Ok((0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
        .collect::<std::result::Result<_, _>>()?)
}

fn measure(scenario: &str, files: Sources<'_>, probes: &str, expect: Option<i32>) -> Result<Json> {
    let start = Instant::now();
    let (raw, seconds) = run_events_project(files, probes)?;
    let project_ns = elapsed(start);
    let child_ns = (seconds * 1e9).round() as u64;
    assert!(child_ns > 0 && child_ns <= project_ns);
    let report = raw.replace("\n|", "|");
    let bytes: usize = files.iter().map(|(_, s)| s.len()).sum();
    let (size, rows) = one(&report, "EVENTS|")?
        .split_once('|')
        .ok_or("bad event header")?;
    assert_eq!(size.parse::<usize>()?, bytes);
    assert!(rows.parse::<usize>()? > 0);
    for (key, expected) in [("DECL|", "0|-"), ("WITH|", "0|-"), ("PGATE|", "0|")] {
        assert_eq!(one(&report, key)?, expected);
    }
    let mut sample = if scenario == "conflict" {
        check_conflict(&report)?;
        json!({"wall_ns":elapsed(start), "diagnostic":one(&report,"BIND|")?,
            "run_ns":null, "abc_bytes":null, "abc_blake3":null})
    } else {
        for key in ["BIND|", "PROMOTE|", "ORDER|", "INFER|", "GLOBALS|"] {
            assert_eq!(one(&report, key)?, "0|-");
        }
        let hir = one(&report, "HIR|")?;
        assert!(hir.starts_with("MIR aac.base-mir/1 ") && hir.ends_with("|-1|-1"));
        if !probes.is_empty() {
            assert_eq!(one(&report, "DISP|")?, "0|0|");
        }
        let mut bytes = abc_bytes(one(&report, "ABC|")?)?;
        let recovery_ns = if scenario == "abc_recovery" {
            let change = Instant::now();
            bytes[0] ^= 0xff;
            assert!(
                ace_av_core::decode_abc(&bytes).is_err(),
                "changed ABC accepted"
            );
            bytes[0] ^= 0xff;
            Some(elapsed(change))
        } else {
            None
        };
        let admit = Instant::now();
        let (snapshot, handler) = link(&report, &bytes)?;
        let link_ns = elapsed(admit);
        let run = Instant::now();
        let expected = if let Some(value) = expect {
            vec![vec![value]]
        } else {
            vec![vec![7, 7], vec![12, 5]]
        };
        assert_eq!(
            snapshot.global_cells(),
            vec![Value::I32(0); expected[0].len()]
        );
        for (state, arg) in expected.iter().zip([7, 5]) {
            let (out, trace) = ace_av_core::execute_program_entry_at(
                &snapshot,
                &handler,
                &ace_av_core::ExecLimits::default(),
                &ace_av_core::CancelFlag::default(),
                &[Value::I32(arg)],
            );
            assert!(
                matches!(out, ExecOutcome::Success { .. }),
                "{scenario}: {out:?}"
            );
            assert_eq!(trace.frames_remaining, 0, "{scenario}");
            assert!(
                trace.arena.as_ref().is_none_or(|arena| arena.live() == 0),
                "{scenario}"
            );
            let want: Vec<_> = state.iter().copied().map(Value::I32).collect();
            assert_eq!(snapshot.global_cells(), want, "{scenario}");
        }
        let run_ns = elapsed(run);
        let wall_ns = elapsed(start);
        json!({"wall_ns":wall_ns, "run_ns":run_ns, "av_admit_link_ns":link_ns, "bad_abc_reject_restore_ns":recovery_ns,
            "cells":expected, "abc_bytes":bytes.len(), "abc_blake3":blake3::hash(&bytes).to_string()})
    };
    sample["case"] = json!(if scenario == "counter" {
        "counter"
    } else {
        "same_name_packages"
    });
    sample["scenario"] = json!(scenario);
    sample["sources"] = inventory(files);
    sample["compile_ns"] = json!(child_ns);
    sample["project_io_compile_ns"] = json!(project_ns);
    sample["report_blake3"] = json!(blake3::hash(raw.as_bytes()).to_string());
    // The original report includes the full ABC hex row. Keep it out of
    // timed output, which already carries both byte counts and digests.
    if env::var("ACE_GEN1_EVENTS_SNAPSHOT").as_deref() == Ok("1") {
        sample["report"] = Json::String(raw);
    }
    Ok(sample)
}

fn link(report: &str, bytes: &[u8]) -> Result<(ProgramSnapshot, String)> {
    let decoded = ace_av_core::decode_abc(bytes).map_err(|e| format!("decode: {e:?}"))?;
    let schema = match decoded.profile {
        contract::ABC_PROFILE_DATA => contract::MIR_DATA_SCHEMA,
        contract::ABC_PROFILE_COLLECTIONS => contract::MIR_COLLECTIONS_SCHEMA,
        other => return Err(format!("unexpected ABC profile {other}").into()),
    };
    let owner = OwnerScope {
        schema: schema.into(),
        module: decoded.module.owner.module.clone(),
    };
    let loaded = ace_av_core::verify_abc(decoded, &owner).map_err(|e| format!("verify: {e:?}"))?;
    let mut mir = loaded.module().clone();
    let ty = mir
        .types
        .iter()
        .position(|t| *t == MirType::I32)
        .ok_or("no I32 type")? as u32;
    let mut globals = Vec::new();
    let mut init = Vec::new();
    for line in report.lines() {
        if let Some(global) = line.strip_prefix("G|global ") {
            let entry = global
                .strip_suffix(" int mut")
                .ok_or("expected mutable i32 cell")?;
            let (name, index) = entry.rsplit_once('#').ok_or("missing global index")?;
            assert_eq!(index.parse::<usize>()?, globals.len());
            globals.push(MirGlobal {
                name: name.into(),
                ty,
                mutable: true,
            });
        }
        if let Some(index) = line.strip_prefix("G|init ") {
            init.push(
                mir.funcs
                    .get(index.parse::<usize>()?)
                    .ok_or("bad init index")?
                    .name
                    .clone(),
            );
        }
    }
    // These fixtures each have exactly one single-i32 handler writing a
    // global. Do not guess its row from the inventory or call a helper.
    let mut handlers = mir.funcs.iter().filter(|f| {
        mir.sig_of(f.sig)
            .is_some_and(|sig| sig.params.as_slice() == [ty])
            && f.blocks
                .iter()
                .flat_map(|b| &b.instrs)
                .any(|i| matches!(i, MirInstr::GlobalSet { .. }))
    });
    let handler = handlers.next().ok_or("missing handler")?.name.clone();
    assert!(handlers.next().is_none(), "ambiguous handler");
    mir.globals = globals.clone();
    let mut codes = Vec::new();
    for unit in ace_av::cache::split_units(&mir)? {
        let checked = ace_av_core::verify_mir(&unit).map_err(|e| format!("unit MIR: {e:?}"))?;
        let abc =
            ace_av_core::encode_abc(checked.module()).map_err(|e| format!("unit encode: {e:?}"))?;
        let decoded =
            ace_av_core::decode_abc(&abc.to_flat()).map_err(|e| format!("unit decode: {e:?}"))?;
        let loaded = ace_av_core::verify_abc(decoded, &checked.module().owner)
            .map_err(|e| format!("unit verify: {e:?}"))?;
        codes.push(Arc::new(FunctionCode::admit_unit(loaded, 1)?));
    }
    let spans = vec![SpanSegments::default(); codes.len()];
    let snap = ProgramSnapshot::link_with_globals(
        codes,
        init.first().ok_or("missing init")?,
        1,
        spans,
        globals,
        &init,
    )?;
    Ok((snap, handler))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_bad_wire_or_ambiguous_rows() {
        for bad in ["", "A", "0!", "+1", "é"] {
            assert!(abc_bytes(bad).is_err());
        }
        assert_eq!(abc_bytes("001fA0").unwrap(), [0, 31, 160]);
        assert!(one("ABC|01\nABC|02", "ABC|").is_err());
    }

    #[test]
    fn require_both_import_spans_and_no_publication() {
        let good = "BIND|-10|use-path 85..99 2 23..37";
        check_conflict(good).unwrap();
        for wrong in [
            good.replace("85", "84"),
            good.replace("37", "36"),
            format!("{good}\nABC|00"),
        ] {
            assert!(check_conflict(&wrong).is_err());
        }
    }
}
