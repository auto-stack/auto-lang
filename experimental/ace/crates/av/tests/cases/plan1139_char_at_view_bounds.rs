//! PLAN-1139 T-03 (V-03 / AC-03, spec delta SD-01): `char_at` is bounded by
//! the VIEW it is called on, the same domain `slice` validates against and
//! the same domain the native/mn legs already decode over
//! (`ac_runtime::ac_rt_char_at(ptr, view_len, idx)` /
//! `mn_coll_str_char_at`). Debt D-1132-CHARAT-VIEW-BOUND recorded the old
//! rule — index against the STORAGE, so `"A中😀e".slice(1, 3).char_at(2)`
//! returned `e` (storage scalar 3) instead of trapping — and PLAN-1132 kept
//! that result on purpose until it was decided.
//!
//! Two observations are pinned here:
//!   * the instruction itself, on a hand-built MIR module (`StrCharAt` over a
//!     `StrSlice` sub-view), so the runtime rule is proven without the
//!     resolver/lowering in the way;
//!   * the ordinary source entry, on owned text, literals, sub-views, nested
//!     views and empty views, with the legal Unicode scalars still readable
//!     and the storage's own reads unchanged.
#![cfg(all(windows, target_arch = "x86_64"))]

use ace_av_core::abc::{decode_abc, encode_abc};
use ace_av_core::abc_verify::{verify_abc_bytes, LoadedModule};
use ace_av_core::av::{execute, execute_sched, CancelFlag, ExecLimits, ExecTrace};
use ace_av_core::contract::{ExecOutcome, TrapKind, Value, MIR_OWNED_SCHEMA};
use ace_av_core::mir::*;
use ace_av_core::owned_text::reset_scan_walked;
use ace_av_core::{abc_verify, mir_verify};
use ace_core::source::adapter::compile_language_source_with;

/// `"A中😀e"`: A=65, 中=20013, 😀=128512, e=101 — four scalars, ten bytes.
const SAMPLE_LIT: &str = "A中😀e";

// ---- instruction-level fixture ---------------------------------------------

struct F {
    m: MirModule,
    str_ty: u32,
    i32_ty: u32,
    char_ty: u32,
    view_ty: u32,
}

impl F {
    fn new(name: &str) -> Self {
        let mut m = MirModule::new_owned(OwnerScope {
            schema: MIR_OWNED_SCHEMA.to_string(),
            module: name.to_string(),
        });
        let str_ty = m.intern_type(MirType::Str);
        let i32_ty = m.intern_type(MirType::I32);
        let char_ty = m.intern_type(MirType::Char);
        let view_ty = m.intern_type(MirType::StrView);
        F {
            m,
            str_ty,
            i32_ty,
            char_ty,
            view_ty,
        }
    }

    fn s(&mut self, lit: &str) -> u32 {
        self.m
            .intern_const(MirConst::Str(lit.as_bytes().to_vec().into_boxed_slice()))
    }

    fn i(&mut self, v: i32) -> u32 {
        self.m.intern_const(MirConst::I32(v))
    }

    fn main(&mut self, slots: Vec<MirSlot>, blocks: Vec<MirBlock>) {
        let sig = self.m.intern_type(MirType::Fn(FnSig {
            params: vec![],
            result: self.i32_ty,
        }));
        self.m.funcs.push(MirFunction {
            owner: self.m.owner.clone(),
            name: "d_main".into(),
            sig,
            slots,
            blocks,
            entry: 0,
            source_snapshot: 0,
            spans: vec![],
            env: None,
        });
        self.m.entry = (self.m.funcs.len() - 1) as u32;
    }
}

fn local(ty: u32, name: &str) -> MirSlot {
    MirSlot {
        kind: SlotKind::Local,
        ty,
        name: Some(name.into()),
    }
}

fn temp(ty: u32) -> MirSlot {
    MirSlot {
        kind: SlotKind::Temp,
        ty,
        name: Some("t".into()),
    }
}

fn block(instrs: Vec<MirInstr>, term: Terminator) -> MirBlock {
    MirBlock { instrs, term }
}

/// Admit (verify → encode → decode → deep admission) and execute; returns the
/// Success value.
fn admit_exec(m: &MirModule) -> Value {
    mir_verify::verify_mir(m).expect("owned MIR verifies");
    let wire = encode_abc(m).expect("encode");
    let decoded = decode_abc(&wire.to_flat()).expect("decode");
    let loaded = abc_verify::verify_abc(decoded, &m.owner).expect("AVAD v2 admits");
    let (out, _) = execute(&loaded, &ExecLimits::default(), &CancelFlag::new(false));
    let ExecOutcome::Success { value, .. } = out else {
        panic!("expected success, got {out:?}")
    };
    value
}

/// Admit + execute expecting a language trap; returns its kind.
fn admit_trap(m: &MirModule) -> TrapKind {
    mir_verify::verify_mir(m).expect("owned MIR verifies");
    let wire = encode_abc(m).expect("encode");
    let decoded = decode_abc(&wire.to_flat()).expect("decode");
    let loaded = abc_verify::verify_abc(decoded, &m.owner).expect("AVAD v2 admits");
    let (out, _) = execute(&loaded, &ExecLimits::default(), &CancelFlag::new(false));
    let ExecOutcome::Trap { kind, .. } = out else {
        panic!("expected a trap, got {out:?}")
    };
    kind
}

/// Build `d_main` that takes `SAMPLE_LIT`, slices storage `[1, 3)` into a
/// sub-view and reads scalar `index` from THAT view, returning the codepoint
/// (or trapping at `StrCharAt`).
fn view_char_at(name: &str, index: i32) -> MirModule {
    let mut f = F::new(name);
    let str_ty = f.str_ty;
    let i32_ty = f.i32_ty;
    let char_ty = f.char_ty;
    let view_ty = f.view_ty;
    let c_lit = f.s(SAMPLE_LIT);
    let c_start = f.i(1);
    let c_end = f.i(3);
    let c_index = f.i(index);
    f.main(
        vec![
            local(str_ty, "s"),
            temp(view_ty),
            temp(view_ty),
            temp(i32_ty),
            temp(i32_ty),
            temp(i32_ty),
            temp(char_ty),
            temp(i32_ty),
        ],
        vec![block(
            vec![
                MirInstr::Const {
                    dst: 0,
                    value: c_lit,
                },
                MirInstr::View { dst: 1, src: 0 },
                MirInstr::Const {
                    dst: 3,
                    value: c_start,
                },
                MirInstr::Const {
                    dst: 4,
                    value: c_end,
                },
                MirInstr::StrSlice {
                    dst: 2,
                    view: 1,
                    start: 3,
                    end: 4,
                },
                MirInstr::Const {
                    dst: 5,
                    value: c_index,
                },
                MirInstr::StrCharAt {
                    dst: 6,
                    view: 2,
                    index: 5,
                },
                MirInstr::CharToCodepoint { dst: 7, ch: 6 },
                MirInstr::BorrowEnd { token: 1 },
            ],
            Terminator::Return { value: 7 },
        )],
    );
    f.m
}

/// The instruction-level rule: a sub-view `[1, 3)` (中, 😀) reads its two own
/// scalars and rejects index -1 and index 2 — index 2 is storage scalar 3
/// (`e`), which the view does not cover.
#[test]
fn plan1139_v03_strcharat_is_bounded_by_the_view() {
    assert_eq!(admit_exec(&view_char_at("v03a", 0)), Value::I32(20013));
    assert_eq!(admit_exec(&view_char_at("v03b", 1)), Value::I32(128512));
    assert_eq!(admit_trap(&view_char_at("v03c", 2)), TrapKind::StrIndex);
    assert_eq!(admit_trap(&view_char_at("v03d", -1)), TrapKind::StrIndex);
}

// ---- ordinary source entry --------------------------------------------------

fn lower(source: &str) -> MirModule {
    let caps: Vec<String> = Vec::new();
    let path = "plan1139_char_at.at";
    let checked = match compile_language_source_with(source, path, &caps, |program| {
        ace_source_query::instances::instantiate_auto_program(program, path, &caps)
    }) {
        Ok(c) => c,
        Err(ds) => panic!("compile ordinary source: {ds:?}; SRC={source}"),
    };
    ace_lowering::lower_checked_auto_language(&checked.checked, "d_main", 0).expect("lower to MIR")
}

fn load(mir: &MirModule) -> LoadedModule {
    mir_verify::verify_mir(mir).expect("verify MIR");
    let abc = encode_abc(mir).expect("encode ABC");
    verify_abc_bytes(&abc.to_flat(), &mir.owner).expect("admit ABC")
}

fn run(src: &str) -> (ExecOutcome, ExecTrace) {
    let loaded = load(&lower(src));
    let mut capture = ace_av::console_host::ConsoleCapture::default();
    reset_scan_walked();
    execute_sched(
        &loaded,
        &ExecLimits::default(),
        &CancelFlag::new(false),
        &mut capture,
    )
}

fn run_code(src: &str) -> i32 {
    let (outcome, trace) = run(src);
    assert_eq!(trace.frames_remaining, 0, "frames released");
    if let Some(arena) = trace.arena {
        assert_eq!(arena.live(), 0, "text/list arena released");
    }
    match outcome {
        ExecOutcome::Success {
            value: Value::I32(v), ..
        } => v,
        other => panic!("expected success int, got {other:?}; {src}"),
    }
}

fn assert_str_index(src: &str) {
    let (outcome, trace) = run(src);
    match outcome {
        ExecOutcome::Trap { kind, .. } => assert_eq!(kind, TrapKind::StrIndex, "{src}"),
        other => panic!("expected StrIndex, got {other:?}; {src}"),
    }
    assert_eq!(trace.frames_remaining, 0, "frames released after trap");
    if let Some(arena) = trace.arena {
        assert_eq!(arena.live(), 0, "arena released after trap");
    }
}

/// V-03 matrix through the ordinary source entry: `"A中😀e".slice(1, 3)`
/// keeps its two legal scalars (中, 😀), rejects indexes -1 / 2 and -1 on the
/// empty view, and a nested view is bounded by its own range. The original
/// storage stays readable: its last scalar `e` is still index 3.
#[test]
fn plan1139_v03_source_entry_view_wide_matrix() {
    let head = format!("    let text Str = \"{SAMPLE_LIT}\"\n    let part = text.slice(1, 3)\n");
    // Legal scalars of the sub-view: keep the exact codepoints.
    let src = format!(
        "fn main() int {{\n{head}    var acc int = 0\n    acc = acc + part.char_at(0).to_codepoint() - 20013\n    acc = acc + part.char_at(1).to_codepoint() - 128512\n    acc = acc + part.len() - 2\n    acc = acc + part.len_bytes() - 7\n    return acc\n}}\n"
    );
    assert_eq!(run_code(&src), 0);

    // Both illegal indexes trap `StrIndex`: -1 and the view's own end.
    assert_str_index(&format!(
        "fn main() int {{\n{head}    return part.char_at(2).to_codepoint()\n}}\n"
    ));
    assert_str_index(&format!(
        "fn main() int {{\n{head}    return part.char_at(-1).to_codepoint()\n}}\n"
    ));

    // An empty view has no scalar at all.
    assert_str_index(&format!(
        "fn main() int {{\n{head}    return text.slice(2, 2).char_at(0).to_codepoint()\n}}\n"
    ));

    // A nested view is bounded by its own range, not its parent's.
    let nested = format!("{head}    let inner = part.slice(1, 2)\n");
    let src = format!(
        "fn main() int {{\n{nested}    var acc int = 0\n    acc = acc + inner.char_at(0).to_codepoint() - 128512\n    acc = acc + inner.len() - 1\n    return acc\n}}\n"
    );
    assert_eq!(run_code(&src), 0);
    assert_str_index(&format!(
        "fn main() int {{\n{nested}    return inner.char_at(1).to_codepoint()\n}}\n"
    ));

    // The storage's own domain is unchanged: `e` is still its scalar 3, and
    // scalar 4 is still out of it.
    let src = format!(
        "fn main() int {{\n{head}    return text.char_at(3).to_codepoint() - 101\n}}\n"
    );
    assert_eq!(run_code(&src), 0);
    assert_str_index(&format!(
        "fn main() int {{\n{head}    return text.char_at(4).to_codepoint()\n}}\n"
    ));

    // A literal goes through the same instruction path as owned text.
    assert_str_index(&format!(
        "fn main() int {{\n    let part = \"{SAMPLE_LIT}\".slice(1, 3)\n    return part.char_at(2).to_codepoint()\n}}\n"
    ));
    let src = format!(
        "fn main() int {{\n    let part = \"{SAMPLE_LIT}\".slice(1, 3)\n    return part.char_at(1).to_codepoint() - 128512\n}}\n"
    );
    assert_eq!(run_code(&src), 0);
}

/// The scan path is untouched by the boundary check: reading every scalar of
/// a sub-view in order still walks roughly one UTF-8 byte per scalar, and a
/// reverse read stays within the same per-byte budget (PLAN-1132's rule).
#[test]
fn plan1139_v03_subview_scan_stays_linear() {
    let src = format!(
        "fn main() int {{\n    var text Str = \"{SAMPLE_LIT}\"\n    for k in 0..11 {{ text = text + text }}\n    let part = text.slice(4, 8192)\n    var acc int = 0\n    for i in 0..8188 {{\n        acc = (acc + part.char_at(i).to_codepoint() * (i % 7 + 1)) % 1000003\n    }}\n    var rev int = 0\n    for j in 0..8188 {{\n        let back = 8187 - j\n        rev = (rev + part.char_at(back).to_codepoint()) % 1000003\n    }}\n    return (acc + rev) % 1000003\n}}\n"
    );
    let bytes = {
        // the model: the sample repeated 2048 times, scalars [4, 8192)
        let mut model = String::new();
        for _ in 0..(1usize << 11) {
            model.push_str(SAMPLE_LIT);
        }
        model.chars().skip(4).take(8188).map(char::len_utf8).sum::<usize>()
    };
    let mut limits = ExecLimits::default();
    limits.max_steps = 200_000_000;
    let loaded = load(&lower(&src));
    let mut capture = ace_av::console_host::ConsoleCapture::default();
    reset_scan_walked();
    let (outcome, trace) = execute_sched(&loaded, &limits, &CancelFlag::new(false), &mut capture);
    assert_eq!(trace.frames_remaining, 0);
    let walked = ace_av_core::owned_text::scan_bytes_walked();
    match outcome {
        ExecOutcome::Success { .. } => {}
        other => panic!("expected success, got {other:?}"),
    }
    // Two passes over the view (forward then backward); the backward pass
    // may re-walk from the nearest boundary but never the whole storage per
    // read. 8 bytes per scalar is far above one scalar's own width.
    assert!(
        walked <= 8 * bytes as u64,
        "{walked} seek bytes > 8 * {bytes}"
    );
}
