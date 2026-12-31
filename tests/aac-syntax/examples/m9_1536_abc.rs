//! PLAN-1536 V-04. Independent Rust AV admission for the two 1370/460 variants.
use ace_av::console_host::ConsoleCapture;
use ace_av_core::contract::{AV_CLOSURES_PROFILE, MIR_CLOSURES_SCHEMA};
use ace_av_core::mir::{
    BinOp, CalleeRef::Func, CaptureKind, CaptureOperand, MirConst, MirFunction, MirInstr,
    MirInstr::*, MirType, OwnerScope, SlotKind, Terminator,
};
use ace_av_core::{av::execute_sched, verify_abc_bytes, ExecOutcome, MirModule, Value};
use std::path::PathBuf;

// The 460 fixture has straight-line bodies. Follow the actual call and
// closure targets from entry rather than counting opcodes across the module.
fn body(f: &MirFunction) -> Result<(&[MirInstr], u32), &'static str> {
    match f.blocks.as_slice() {
        [b] if f.entry == 0 => match b.term {
            Terminator::Return { value } => Ok((&b.instrs, value)),
            _ => Err("expected a return"),
        },
        _ => Err("expected a single reachable block"),
    }
}

fn check_path(m: &MirModule, expected: i32) -> Result<(), &'static str> {
    let main = &m.funcs[m.entry as usize];
    let (ops, result) = body(main)?;
    let [prefix @ .., CreateClosure {
        dst,
        callee: Func(task),
        captures,
    }, SchedFuture { closure, dst: port }, Copy { src, dst: alias }, SchedAwait {
        future,
        dst: waited,
    }] = ops
    else {
        return Err("missing closure, future or wait in entry");
    };
    if dst != closure || port != src || alias != future || *waited != result {
        return Err("return must consume this task's future");
    }

    let task = &m.funcs[*task as usize];
    let [CaptureOperand {
        kind: CaptureKind::Move,
        src: n,
    }] = captures.as_slice()
    else {
        return Err("task must move one capture");
    };
    let ty = main.slots[*n as usize].ty;
    if m.types[ty as usize] != MirType::I32 || task.env.as_deref() != Some(&[ty]) {
        return Err("expected one i32 environment field");
    }

    let [Const {
        dst: literal,
        value,
    }, StrToOwned {
        view: text,
        dst: owned,
    }, Move { src: from, dst: s }, View {
        src: root,
        dst: view,
    }, Call {
        callee: Func(size),
        args,
        dst: len,
    }, BorrowEnd { token }, Copy {
        src: computed,
        dst: captured,
    }] = prefix
    else {
        return Err("expected synchronous size call before capturing n");
    };
    if !matches!(&m.consts[*value as usize], MirConst::Str(bytes) if &**bytes == b"abcdef")
        || literal != text
        || owned != from
        || s != root
        || args.as_slice() != [*view]
        || token != view
        || len != computed
        || captured != n
    {
        return Err("broken transfer from owned text through view and size to capture");
    }
    let size = &m.funcs[*size as usize];
    let (helper, returned) = body(size)?;
    if !matches!(helper, [StrLen { view, dst }] if size.slots[*view as usize].kind == SlotKind::Param && *dst == returned)
    {
        return Err("expected size to return the borrowed view's length");
    }

    let (ops, returned) = body(task)?;
    let [Const {
        dst: delay,
        value: duration,
    }, SchedSleep { ms }, EnvGet {
        field: 0,
        dst: read,
    }, Const {
        dst: amount,
        value: addend,
    }, Bin {
        op: BinOp::AddI32,
        lhs,
        rhs,
        dst: sum,
    }] = ops
    else {
        return Err("expected sleep then addition to the captured scalar");
    };
    if delay != ms
        || m.consts[*duration as usize] != MirConst::I32(25)
        || read != lhs
        || amount != rhs
        || lhs == rhs
        || *sum != returned
        || m.consts[*addend as usize] != MirConst::I32(expected - 6)
    {
        return Err("wrong sleep, operands or task result");
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let usage = "usage: m9_1536_abc <absolute.abc> <42|41> <owner_module>";
    let mut args = std::env::args();
    let path = PathBuf::from(args.nth(1).ok_or(usage)?);
    let expected = match args.next().as_deref() {
        Some("42") => 42,
        Some("41") => 41,
        _ => return Err(usage.into()),
    };
    // ABC carries no authority. The verifier stamps the caller's envelope
    // owner, which must independently match the configured consumer scope.
    let owner = OwnerScope {
        schema: MIR_CLOSURES_SCHEMA.into(),
        module: args.next().ok_or(usage)?,
    };
    if !path.is_absolute() || args.next().is_some() {
        return Err(usage.into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let loaded = verify_abc_bytes(&bytes, &owner).map_err(|e| e.to_string())?;
    let m = loaded.module();
    if m.owner.schema != MIR_CLOSURES_SCHEMA || m.owner.module != "app.main" {
        return Err(format!("owner mismatch: {:?}", m.owner));
    }
    if !loaded.executable()
        || m.profile != AV_CLOSURES_PROFILE
        || !m.host_imports.is_empty()
        || !m.imports.is_empty()
    {
        return Err("expected an executable, self-contained closure module".into());
    }
    check_path(m, expected)?;
    let mut host = ConsoleCapture::default();
    let (out, trace) = execute_sched(&loaded, &Default::default(), &Default::default(), &mut host);
    let ExecOutcome::Success {
        value: Value::I32(result),
        steps,
    } = out
    else {
        return Err(format!("Rust AV failed: {out:?}"));
    };
    let facts = trace.scheduler.ok_or("no scheduler evidence")?;
    if result != expected
        || (facts.parked_awaits, facts.woken_awaits) != (1, 1)
        || facts.live_text_after_cleanup != 0
        || host.dispatches != 0
    {
        return Err(format!(
            "unexpected Rust AV result {result} or schedule {facts:?}"
        ));
    }
    println!(
        "{}",
        serde_json::json!({
            "module": m.owner.module, "result": result, "steps": steps,
            "parked_awaits": facts.parked_awaits, "woken_awaits": facts.woken_awaits,
            "live_text_after_cleanup": facts.live_text_after_cleanup,
        })
    );
    Ok(())
}
