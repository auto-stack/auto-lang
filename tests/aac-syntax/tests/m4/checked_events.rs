//! PLAN-1430: M4 checked event payloads, shared checks and real execution.
//!
//! The compiler under test is the Auto ACE compiled native: the prepared
//! `aac1430-driver` (`m4_checked_events_driver.at` plus the shared AACE
//! semantic modules, Gen0 -> A2R -> rustc) reads each program through the
//! generated catalog, runs the declaration pre-pass, the event program gate,
//! binding, type inference, the dispatch probes and checked HIR, and
//! publishes base MIR/ABC. A test hands it a project directory and asserts
//! the report stage by stage; the published ABC is then decoded,
//! re-verified, linked with the transcript's global cells and executed on
//! the AV executor.
//!
//! Expected rows and spans come from the independent side: every program is
//! also parsed by the real repository grammar (`grammars/auto-source.at`,
//! profile `aac`) in Rust, and no AST row is written by hand.
//!
//! - V-01: the existing AGE session Counter, executed from the ABC AACE
//!   publishes (`count 7 -> 12`, `last 7 -> 5`), sensitive to the handler's
//!   arithmetic, with the same ordinary `add` call on both paths.
//! - V-02: wrong payload type, missing / extra arguments, duplicate variants,
//!   annotation mismatch and a never-dispatched bad handler refused with
//!   exact codes, author argument spans and stages; nothing is published.
//! - V-03: same-name shadowing, multi-payload slots, adjacent unused handler
//!   parameters, same-name different package, real spec constraints,
//!   immutable parameter assignment and borrow escapes in both ordinary and
//!   `age-on-*` handler contexts over real parsed ASTs.

use std::rc::Rc;
use std::sync::OnceLock;

use ace_aac_syntax_conformance::m4_checked_events::run_events_project;
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::mir::{MirGlobal, MirType};
use ace_av_core::ExecLimits;
use ace_syntax_grammar::compile_profile;
use ace_syntax_runtime::cst::{CstTree, FLAG_TRIVIA, NO_FIELD};
use ace_syntax_runtime::lexer::CompiledScanner;
use ace_syntax_runtime::parse::{parse_snapshot_with_ctx, CtxTokenText};
use ace_syntax_runtime::program::{
    Budget as SyntaxBudget, GrammarProgram, RULE_KIND_BASE, TOKEN_KIND_BASE,
};
use ace_syntax_runtime::snapshot::{PageStore, Snapshot};

#[path = "checked_events_camera.rs"]
mod camera;

const AUTO_SOURCE_GRAMMAR: &str = include_str!("../../../../grammars/auto-source.at");

struct SliceTokenText<'a>(&'a [u8]);

impl CtxTokenText for SliceTokenText<'_> {
    fn token_equals(&self, start: u64, end: u64, want: &str) -> bool {
        self.0
            .get(start as usize..end as usize)
            .is_some_and(|b| b == want.as_bytes())
    }
}

fn grammar() -> &'static GrammarProgram {
    static GRAMMAR: OnceLock<GrammarProgram> = OnceLock::new();
    GRAMMAR
        .get_or_init(|| compile_profile(AUTO_SOURCE_GRAMMAR, "aac").expect("compile aac profile"))
}

/// The grammar's own kind names in a fixed order: rules, tokens, then the
/// four parser meta kinds. A row's kind column is the index into this table.
struct KindTable {
    names: Vec<String>,
}

impl KindTable {
    fn get() -> &'static KindTable {
        static TABLE: OnceLock<KindTable> = OnceLock::new();
        TABLE.get_or_init(|| {
            let g = grammar();
            let mut names: Vec<String> = g.rules.iter().map(|r| r.name.clone()).collect();
            names.extend(g.tokens.iter().map(|t| t.name.clone()));
            names.extend(["error", "missing", "call", "postfix"].map(String::from));
            KindTable { names }
        })
    }

    fn index(&self, kind: u32) -> i32 {
        match kind {
            v if v == u32::MAX - 1 => self.names.len() as i32 - 4,
            v if v == u32::MAX - 2 => self.names.len() as i32 - 3,
            v if v == u32::MAX - 3 => self.names.len() as i32 - 2,
            v if v == u32::MAX - 4 => self.names.len() as i32 - 1,
            v if v >= RULE_KIND_BASE => (v - RULE_KIND_BASE) as i32,
            v if v >= TOKEN_KIND_BASE => {
                (grammar().rules.len() + (v - TOKEN_KIND_BASE) as usize) as i32
            }
            other => panic!("unexpected node kind {other}"),
        }
    }
}

/// `(kind name, row, parent row, start, end)` for one parsed row.
type RowSummary = (String, i32, i32, i32, i32);

struct AstRows {
    /// `[parent, field, kind, flags, start, end, source_id, origin, expected, decl]`
    rows: Vec<[i32; 10]>,
    summary: Vec<RowSummary>,
}

impl AstRows {
    /// Rows of `kind` in source order.
    fn rows_of(&self, kind: &str) -> Vec<i32> {
        self.summary
            .iter()
            .filter(|(k, ..)| k == kind)
            .map(|(_, r, ..)| *r)
            .collect()
    }
}

/// Parse `source` with the real repository grammar into semantic AST rows.
fn parse_ast_rows(source: &str, source_id: i32) -> AstRows {
    let grammar = grammar();
    let scanner = CompiledScanner::compile(grammar).expect("compile scanner");
    let snap = Snapshot::from_text(&Rc::new(PageStore::new()), source);
    let ctx = SliceTokenText(source.as_bytes());
    let parsed = parse_snapshot_with_ctx(
        grammar,
        &scanner,
        &snap,
        &SyntaxBudget::default(),
        Some(&ctx),
    )
    .expect("parse source");
    assert!(
        parsed.tree.diags.is_empty(),
        "expected a clean parse, got diagnostics: {:?}\n{source}",
        parsed.tree.diags
    );
    let mut rows: Vec<[i32; 10]> = Vec::new();
    let mut summary: Vec<RowSummary> = Vec::new();
    fn visit(
        tree: &CstTree,
        node: u32,
        field: u32,
        parent: i32,
        source_id: i32,
        rows: &mut Vec<[i32; 10]>,
        summary: &mut Vec<RowSummary>,
    ) {
        let info = tree.node(node);
        if info.flags & FLAG_TRIVIA != 0 {
            return;
        }
        let kind_index = KindTable::get().index(info.kind);
        let field_id = if field == NO_FIELD { -1 } else { field as i32 };
        let (st, en) = tree.abs_range(node);
        let row = rows.len() as i32;
        rows.push([
            parent,
            field_id,
            kind_index,
            info.flags as i32,
            st as i32,
            en as i32,
            source_id,
            0,
            -1,
            -1,
        ]);
        summary.push((
            KindTable::get().names[kind_index as usize].clone(),
            row,
            parent,
            st as i32,
            en as i32,
        ));
        let mut children = Vec::new();
        tree.for_each_child(node, |c, f| children.push((c, f)));
        for (c, f) in children {
            visit(tree, c, f, row, source_id, rows, summary);
        }
    }
    visit(
        &parsed.tree,
        parsed.tree.root,
        NO_FIELD,
        -1,
        source_id,
        &mut rows,
        &mut summary,
    );
    AstRows { rows, summary }
}

/// One event program handed to the driver: modules as `(module name,
/// source)`, plus dispatch calls to replay through `checked_event_dispatch`
/// once bound and typed.
struct Program<'a> {
    modules: &'a [(&'a str, &'a str)],
    probes: Vec<Probe>,
}

struct Probe {
    /// Domain node row the dispatch targets (`None` = the first node).
    node: Option<i32>,
    msg: &'static str,
    /// Shared lane word per argument.
    lanes: Vec<&'static str>,
    /// Flat author argument spans `[start0, end0, start1, end1, ...]`.
    spans: Vec<i32>,
    /// The authored dispatch site, used as the author span when the call has
    /// no argument (`None` = `0..0`).
    site: Option<[i32; 2]>,
}

fn probe(msg: &'static str, lanes: &[&'static str], spans: &[i32]) -> Probe {
    Probe {
        node: None,
        msg,
        lanes: lanes.to_vec(),
        spans: spans.to_vec(),
        site: None,
    }
}

fn handler_row(parsed: &AstRows, source: &str, msg: &str) -> i32 {
    parsed
        .summary
        .iter()
        .find(|(kind, row, ..)| {
            kind == "age-on-widget-handler"
                && parsed.summary.iter().any(|(_, _r, parent, start, end)| {
                    *parent == *row && source[*start as usize..*end as usize] == *msg
                })
        })
        .map(|(_, row, ..)| *row)
        .unwrap_or_else(|| panic!("handler for `{msg}`"))
}

/// Row of the `fn-tail` that names the function `name` (the row AACE uses
/// as the function's definition id).
fn fn_row(parsed: &AstRows, source: &str, name: &str) -> i32 {
    parsed
        .rows_of("fn-tail")
        .into_iter()
        .find(|row| {
            parsed.summary.iter().any(|(_, _r, parent, start, end)| {
                *parent == *row && source[*start as usize..*end as usize] == *name
            })
        })
        .unwrap_or_else(|| panic!("fn `{name}`"))
}

/// Byte span of the first `needle` in `source`, shifted by `base` (the
/// modules loaded before it in the shared tree).
fn span_at(base: i32, source: &str, needle: &str) -> [i32; 2] {
    let start = source
        .find(needle)
        .unwrap_or_else(|| panic!("`{needle}` in source"));
    [base + start as i32, base + (start + needle.len()) as i32]
}

/// Byte span of the first `needle` in a single-module source.
fn span_of(source: &str, needle: &str) -> [i32; 2] {
    span_at(0, source, needle)
}

/// Byte span of the first `needle` in `source` at or after `from`.
fn span_after(source: &str, from: usize, needle: &str) -> [i32; 2] {
    let start = from
        + source[from..]
            .find(needle)
            .unwrap_or_else(|| panic!("`{needle}`"));
    [start as i32, (start + needle.len()) as i32]
}

/// The first `len` bytes of `span`.
fn head(span: [i32; 2], len: i32) -> [i32; 2] {
    [span[0], span[0] + len]
}

/// Hand each program to the prepared Gen1 compile entry and return its
/// report block. A module is written at its inventory entry (`module` or
/// `package/module`) plus `.at`, and the inventory lists the modules in
/// order; every probe is one record
/// `msg|lane,...|start,end,...|site_start,site_end|node` (an empty node field
/// addresses the first `node` declaration of the program).
fn analyze(programs: &[Program<'_>]) -> Vec<Vec<String>> {
    let mut reports = Vec::with_capacity(programs.len());
    for (index, program) in programs.iter().enumerate() {
        let probes: Vec<String> = program
            .probes
            .iter()
            .map(|probe| {
                let site = probe.site.unwrap_or([0, 0]);
                let spans: Vec<String> = probe.spans.iter().map(|v| v.to_string()).collect();
                format!(
                    "{}|{}|{}|{},{}|{}",
                    probe.msg,
                    probe.lanes.join(","),
                    spans.join(","),
                    site[0],
                    site[1],
                    probe.node.map(|v| v.to_string()).unwrap_or_default()
                )
            })
            .collect();
        let (report, _seconds) = run_events_project(program.modules, &probes.join("\n"))
            .unwrap_or_else(|e| panic!("checked event driver, program {index}: {e}"));
        reports.push(report_lines(&report));
    }
    reports
}

/// The driver's report as lines; a line that starts with `|` continues the
/// HIR document line before it, and the blank lines of the globals
/// transcript are dropped.
fn report_lines(report: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in report.lines() {
        if line.is_empty() {
            continue;
        }
        if line.starts_with('|') {
            lines
                .last_mut()
                .expect("continuation before any line")
                .push_str(line);
        } else {
            lines.push(line.to_string());
        }
    }
    lines
}

fn line<'a>(block: &'a [String], key: &str) -> &'a str {
    block
        .iter()
        .find(|l| l.starts_with(key))
        .unwrap_or_else(|| panic!("missing `{key}` line in {block:?}"))
        .as_str()
}

fn has_line(block: &[String], key: &str) -> bool {
    block.iter().any(|l| l.starts_with(key))
}

struct LinkedEvents {
    snapshot: ace_av_core::program_snapshot::ProgramSnapshot,
}

impl LinkedEvents {
    fn link(block: &[String]) -> Result<Self, String> {
        let abc_line = block
            .iter()
            .find(|l| l.starts_with("ABC|"))
            .ok_or("no ABC line")?;
        let hex = &abc_line["ABC|".len()..];
        assert!(hex.len() % 2 == 0, "hex ABC: {hex}");
        let bytes: Vec<u8> = (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).expect("hex byte"))
            .collect();
        if bytes.is_empty() {
            return Err("empty ABC".into());
        }
        let decoded = ace_av_core::decode_abc(&bytes).map_err(|e| format!("decode: {e:?}"))?;
        // The MIR owner schema follows the wire's own profile: the data wire
        // `auto.abc.av-data/1` (1423/1428 precedent) or the collections wire
        // a program with witness enums is emitted on (PLAN-1446).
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
            ace_av_core::verify_abc(decoded, &owner).map_err(|e| format!("verify: {e:?}"))?;
        let int_type = loaded
            .module()
            .types
            .iter()
            .position(|t| *t == MirType::I32)
            .ok_or("I32 type")?;
        let mut globals: Vec<MirGlobal> = Vec::new();
        let mut init_names: Vec<String> = Vec::new();
        for line in block {
            if let Some(rest) = line.strip_prefix("G|global ") {
                let mut words = rest.split(' ');
                let name_cell = words.next().ok_or("global name")?;
                let lane = words.next().ok_or("global lane")?;
                let mutable = words.next() == Some("mut");
                let (name, cell) = name_cell
                    .rsplit_once('#')
                    .ok_or_else(|| format!("cell index in `{name_cell}`"))?;
                let cell: usize = cell.parse().map_err(|e| format!("cell `{cell}`: {e}"))?;
                if lane != "int" {
                    return Err(format!("unsupported test cell lane `{lane}`"));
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
            }
            if let Some(rest) = line.strip_prefix("G|init ") {
                let index: usize = rest.parse().map_err(|e| format!("init index: {e}"))?;
                init_names.push(
                    loaded
                        .module()
                        .funcs
                        .get(index)
                        .ok_or("init function index")?
                        .name
                        .clone(),
                );
            }
        }
        if init_names.is_empty() {
            return Err("no init function in transcript".into());
        }
        // The wire carries one executable closure. Admission follows the
        // production lane: split the re-verified MIR into per-function units,
        // verify each, encode, decode, verify again, and admit the unit.
        let mut mir = loaded.module().clone();
        mir.globals = globals.clone();
        let units = ace_av::cache::split_units(&mir).map_err(|e| format!("split: {e}"))?;
        let mut codes = Vec::with_capacity(units.len());
        for unit in units {
            let verified =
                ace_av_core::verify_mir(&unit).map_err(|e| format!("verify_mir: {e:?}"))?;
            let abc =
                ace_av_core::encode_abc(verified.module()).map_err(|e| format!("encode: {e:?}"))?;
            let decoded =
                ace_av_core::decode_abc(&abc.to_flat()).map_err(|e| format!("decode: {e:?}"))?;
            let unit_loaded = ace_av_core::verify_abc(decoded, &verified.module().owner)
                .map_err(|e| format!("verify: {e:?}"))?;
            codes.push(std::sync::Arc::new(
                ace_av_core::function_code::FunctionCode::admit_unit(unit_loaded, 1)
                    .map_err(|e| format!("admit: {e}"))?,
            ));
        }
        let entry = init_names[0].clone();
        let spans = ace_av_core::span_map::SpanSegments::default();
        let snapshot = ace_av_core::program_snapshot::ProgramSnapshot::link_with_globals(
            codes.clone(),
            &entry,
            1,
            vec![spans; codes.len()],
            globals,
            &init_names,
        )
        .map_err(|e| format!("link: {e}"))?;
        Ok(LinkedEvents { snapshot })
    }

    /// Dispatch one message to the handler lowered from `handler_row` and
    /// return the model cells after the checked execution.
    fn send(&self, handler_row: i32, args: &[i32]) -> Vec<i32> {
        let values: Vec<Value> = args.iter().map(|v| Value::I32(*v)).collect();
        let (out, _) = ace_av_core::execute_program_entry_at(
            &self.snapshot,
            &format!("d{handler_row}"),
            &ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
            &values,
        );
        assert!(
            matches!(out, ExecOutcome::Success { .. }),
            "handler `d{handler_row}` with {args:?}: {out:?}"
        );
        self.cells()
    }

    /// Run one argumentless ordinary function lowered from `fn_row`.
    fn call_i32(&self, fn_row: i32) -> i32 {
        let (out, _) = ace_av_core::execute_program_entry_at(
            &self.snapshot,
            &format!("d{fn_row}"),
            &ExecLimits::default(),
            &ace_av_core::CancelFlag::default(),
            &[],
        );
        match out {
            ExecOutcome::Success {
                value: Value::I32(v),
                ..
            } => v,
            other => panic!("function `d{fn_row}`: {other:?}"),
        }
    }

    fn cells(&self) -> Vec<i32> {
        self.snapshot
            .global_cells()
            .into_iter()
            .map(|v| match v {
                Value::I32(n) => n,
                other => panic!("cell {other:?}"),
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------
// V-01: the existing AGE session Counter, driven by the published ABC
// ---------------------------------------------------------------------------

/// The Counter source of the existing AGE session
/// (`auto-ui/crates/age-ace-session/tests/legacy_ui_events_and_lifecycle_1297.rs`).
const COUNTER_SRC: &str = "node Counter {\n    msg Msg {\n        Add(int)\n        Reset\n    }\n    model {\n        count int = 0\n        last int = 0\n    }\n    on Tick { count = count + 1 }\n    on {\n        .Add(delta) -> {\n            .count += delta\n            .last = delta\n        }\n        .Reset -> {\n            .count = 0\n            .last = 0\n        }\n    }\n    view { text \"c\" {} }\n}\n";

#[test]
fn v01_counter_original_receives_7_then_5_through_checked_execution() {
    let parsed = parse_ast_rows(COUNTER_SRC, 0);
    let add_row = handler_row(&parsed, COUNTER_SRC, "Add");
    let reset_row = handler_row(&parsed, COUNTER_SRC, "Reset");
    let delta = span_of(COUNTER_SRC, "Add(delta)");
    let delta_span = [delta[0] + 4, delta[1] - 1];
    let reports = analyze(&[Program {
        modules: &[("main", COUNTER_SRC)],
        probes: vec![probe("Add", &["int"], &delta_span)],
    }]);
    let block = &reports[0];
    assert_eq!(line(block, "PGATE|"), "PGATE|0|");
    assert_eq!(line(block, "BIND|"), "BIND|0|-");
    // The handler parameter is typed by its declared payload: no unknown
    // type remains (`age-handler-param-name` used to report TRC=-20).
    assert_eq!(line(block, "INFER|"), "INFER|0|-");
    // An `int` payload is admitted for slot 0 by the shared lane rule.
    assert_eq!(line(block, "DISP|"), "DISP|0|0|");
    assert_eq!(line(block, "ORDER|"), "ORDER|0|-");
    assert_eq!(line(block, "GLOBALS|"), "GLOBALS|0|-");
    let hir = line(block, "HIR|");
    assert!(
        hir.starts_with("HIR|MIR aac.base-mir/1 ") && hir.ends_with("|-1|-1"),
        "{hir}"
    );
    assert_eq!(
        block.iter().filter(|l| l.starts_with("G|global ")).count(),
        2,
        "count and last are the two model cells: {block:?}"
    );
    let events = LinkedEvents::link(block).unwrap_or_else(|e| panic!("link: {e}"));
    assert_eq!(events.cells(), vec![0, 0]);
    assert_eq!(events.send(add_row, &[7]), vec![7, 7]);
    assert_eq!(events.send(add_row, &[5]), vec![12, 5]);
    assert_eq!(events.send(reset_row, &[]), vec![0, 0]);
}

/// `add` is one ordinary function. `scene` calls it with 7; the `Ticker`
/// handler calls the same function with its `Add` payload.
fn ticker_source(handler_add: &str) -> String {
    format!(
        "fn add(n int) int {{\n    return n\n}}\nfn scene() int {{\n    return add(7)\n}}\nnode Ticker {{\n    msg Msg {{\n        Add(int)\n    }}\n    model {{\n        count int = 0\n        last int = 0\n    }}\n    on {{\n        .Add(delta) -> {{\n            .count += {handler_add}\n            .last = add(delta)\n        }}\n    }}\n    view {{ text \"t\" {{}} }}\n}}\n"
    )
}

/// Link the `Ticker` program built from `handler_add`, run its ordinary
/// `scene()` and return `(events, Add handler row)`.
fn link_ticker(handler_add: &str) -> (String, LinkedEvents, i32) {
    let source = ticker_source(handler_add);
    let reports = analyze(&[Program {
        modules: &[("main", source.as_str())],
        probes: vec![],
    }]);
    let block = &reports[0];
    assert_eq!(line(block, "PGATE|"), "PGATE|0|");
    assert_eq!(line(block, "BIND|"), "BIND|0|-");
    assert_eq!(line(block, "INFER|"), "INFER|0|-");
    let hir = line(block, "HIR|");
    assert!(
        hir.starts_with("HIR|MIR aac.base-mir/1 ") && hir.ends_with("|-1|-1"),
        "{hir}"
    );
    let parsed = parse_ast_rows(&source, 0);
    let events = LinkedEvents::link(block).unwrap_or_else(|e| panic!("link: {e}"));
    let add = handler_row(&parsed, &source, "Add");
    (source, events, add)
}

#[test]
fn v01_same_call_in_ordinary_function_and_handler() {
    // `.count += add(delta)`: the handler calls the same `add` as `scene`.
    let (source, events, add) = link_ticker("add(delta)");
    // The ordinary call: add(7) is 7.
    let parsed = parse_ast_rows(&source, 0);
    assert_eq!(events.call_i32(fn_row(&parsed, &source, "scene")), 7);
    // The payload arrives as the `int` parameter and feeds the same call.
    assert_eq!(events.cells(), vec![0, 0]);
    assert_eq!(events.send(add, &[7]), vec![7, 7]);
    assert_eq!(events.send(add, &[5]), vec![12, 5]);
}

#[test]
fn v01_handler_arithmetic_change_moves_the_state() {
    // Only the handler differs from `v01_same_call...`: `+ 1` per event.
    let (source, events, add) = link_ticker("add(delta) + 1");
    let parsed = parse_ast_rows(&source, 0);
    assert_eq!(events.call_i32(fn_row(&parsed, &source, "scene")), 7);
    assert_eq!(events.cells(), vec![0, 0]);
    assert_eq!(events.send(add, &[7]), vec![8, 7]);
    assert_eq!(events.send(add, &[5]), vec![14, 5]);
}

// ---------------------------------------------------------------------------
// V-02: refused inputs never become an executable result
// ---------------------------------------------------------------------------

/// Counter with the `Add(int)` variant declared twice.
const DUPLICATE_VARIANT_SRC: &str = "node Counter {\n    msg Msg {\n        Add(int)\n        Add(int)\n        Reset\n    }\n    model {\n        count int = 0\n        last int = 0\n    }\n    on {\n        .Add(delta) -> {\n            .count += delta\n            .last = delta\n        }\n        .Reset -> {\n            .count = 0\n            .last = 0\n        }\n    }\n    view { text \"c\" {} }\n}\n";

/// Counter whose `Add` handler annotates the payload slot as `str`.
const ANNOTATION_MISMATCH_SRC: &str = "node Counter {\n    msg Msg {\n        Add(int)\n        Reset\n    }\n    model {\n        count int = 0\n        last int = 0\n    }\n    on {\n        .Add(v str) -> {\n            .count = 1\n            .last = 1\n        }\n        .Reset -> {\n            .count = 0\n            .last = 0\n        }\n    }\n    view { text \"c\" {} }\n}\n";

/// Counter whose `Reset` handler (never dispatched below) stores text in an
/// `int` local; `Add` itself is well-formed.
const NEVER_DISPATCHED_BAD_HANDLER_SRC: &str = "node Counter {\n    msg Msg {\n        Add(int)\n        Reset\n    }\n    model {\n        count int = 0\n        last int = 0\n    }\n    on Tick { count = count + 1 }\n    on {\n        .Add(delta) -> {\n            .count += delta\n            .last = delta\n        }\n        .Reset -> {\n            let t int = \"x\"\n            .count = t\n            .last = 0\n        }\n    }\n    view { text \"c\" {} }\n}\n";

/// The row whose source span is exactly `span`.
fn row_at(parsed: &AstRows, span: [i32; 2]) -> i32 {
    *parsed
        .summary
        .iter()
        .find(|(_, _, _, start, end)| [*start, *end] == span)
        .map(|(_, row, ..)| row)
        .unwrap_or_else(|| panic!("row at {span:?}"))
}

#[test]
fn v02_declaration_refusals_publish_no_executable_result() {
    let first_add = span_of(DUPLICATE_VARIANT_SRC, "Add(int)");
    let second_add = span_after(DUPLICATE_VARIANT_SRC, first_add[1] as usize, "Add(int)");
    let dup = parse_ast_rows(DUPLICATE_VARIANT_SRC, 0);
    let annotation = span_of(ANNOTATION_MISMATCH_SRC, "str");
    let ann = parse_ast_rows(ANNOTATION_MISMATCH_SRC, 0);
    let reports = analyze(&[
        Program {
            modules: &[("main", DUPLICATE_VARIANT_SRC)],
            probes: vec![],
        },
        Program {
            modules: &[("main", ANNOTATION_MISMATCH_SRC)],
            probes: vec![],
        },
    ]);
    // Duplicate variant: the domain audit refuses the declaration before
    // anything is lowered; the refusal names the second declaration.
    let block = &reports[0];
    assert_eq!(line(block, "DECL|"), "DECL|0|-");
    assert_eq!(
        line(block, "PGATE|"),
        format!(
            "PGATE|-4|EVENT-DIAG source.age.msg-duplicate {}..{} domain Add",
            second_add[0], second_add[1]
        )
    );
    assert_eq!(
        line(block, "HIR|"),
        format!("HIR||{}|-4", row_at(&dup, second_add))
    );
    // No byte of ABC and no model cell or initializer is published.
    assert_eq!(line(block, "ABC|"), "ABC|");
    assert!(!has_line(block, "G|"), "{block:?}");

    // Declaration/annotation disagreement: refused at the annotation.
    let block = &reports[1];
    assert_eq!(
        line(block, "PGATE|"),
        format!(
            "PGATE|-85|EVENT-DIAG source.age.handler-parameter-type {}..{} typecheck v",
            annotation[0], annotation[1]
        )
    );
    assert_eq!(
        line(block, "HIR|"),
        format!("HIR||{}|-85", row_at(&ann, annotation))
    );
    assert_eq!(line(block, "ABC|"), "ABC|");
    assert!(!has_line(block, "G|"), "{block:?}");
}

#[test]
fn v02_never_dispatched_bad_handler_publishes_nothing() {
    // `Add` is well-formed and is the only message ever dispatched; the
    // bad `Reset` handler is still checked by the shared type rules and
    // the whole program publishes nothing.
    let bad_literal = span_of(NEVER_DISPATCHED_BAD_HANDLER_SRC, "\"x\"");
    let reports = analyze(&[Program {
        modules: &[("main", NEVER_DISPATCHED_BAD_HANDLER_SRC)],
        probes: vec![],
    }]);
    let block = &reports[0];
    assert_eq!(line(block, "PGATE|"), "PGATE|0|");
    assert_eq!(line(block, "BIND|"), "BIND|0|-");
    assert_eq!(
        line(block, "INFER|"),
        format!(
            "INFER|-22|unary-expr {}..{} 0 {}..{}",
            bad_literal[0], bad_literal[1], bad_literal[0], bad_literal[1]
        )
    );
    assert!(
        !has_line(block, "HIR|") && !has_line(block, "ABC|"),
        "{block:?}"
    );
}

/// The author call sites whose argument spans the dispatch probes replay.
const SITE_TRUE_SRC: &str =
    "fn add(n int) int {\n    return n\n}\nfn site() int {\n    return add(true)\n}\n";
const SITE_MISSING_SRC: &str = "fn site() int {\n    return add()\n}\n";
const SITE_EXTRA_SRC: &str = "fn site() int {\n    return add(1, 2)\n}\n";

#[test]
fn v02_dispatch_refuses_at_the_author_argument_span() {
    let true_span = span_of(SITE_TRUE_SRC, "true");
    let missing_span = span_of(SITE_MISSING_SRC, "add()");
    let one = span_of(SITE_EXTRA_SRC, "1");
    let two = span_of(SITE_EXTRA_SRC, "2");
    let extra_span = [one[0], one[1], two[0], two[1]];
    let counter = parse_ast_rows(COUNTER_SRC, 0);
    let field_row = counter.rows_of("age-model-field")[0];
    let past_end = counter.rows.len() as i32 + 7;
    let add_declaration = span_of(COUNTER_SRC, "Add(int)");
    let reset_declaration = span_of(COUNTER_SRC, "Reset");
    let delta_declaration = [
        span_of(COUNTER_SRC, "Add(delta)")[0] + 4,
        span_of(COUNTER_SRC, "Add(delta)")[1] - 1,
    ];
    let reports = analyze(&[
        Program {
            modules: &[("main", COUNTER_SRC)],
            probes: vec![
                probe("Add", &["bool"], &true_span),
                Probe {
                    node: None,
                    msg: "Add",
                    lanes: vec![],
                    spans: vec![],
                    site: Some(missing_span),
                },
                probe("Add", &["int", "int"], &extra_span),
                probe("Reset", &["int"], &true_span),
                Probe {
                    node: Some(field_row),
                    msg: "Add",
                    lanes: vec!["int"],
                    spans: true_span.to_vec(),
                    site: None,
                },
                Probe {
                    node: Some(past_end),
                    msg: "Add",
                    lanes: vec!["int"],
                    spans: true_span.to_vec(),
                    site: None,
                },
                probe("Add", &["int"], &true_span),
            ],
        },
        Program {
            modules: &[("main", SITE_TRUE_SRC)],
            probes: vec![],
        },
    ]);
    let block = &reports[0];
    assert_eq!(line(block, "BIND|"), "BIND|0|-");
    assert_eq!(line(block, "INFER|"), "INFER|0|-");
    let dispatches: Vec<&str> = block
        .iter()
        .map(String::as_str)
        .filter(|l| l.starts_with("DISP|"))
        .collect();
    let type_mismatch = format!(
        "DISP|-85|0|EVENT-DIAG source.type-mismatch {}..{} typecheck event payload argument 0 of message Add disagrees with slot 0 at declaration {}..{}",
        true_span[0], true_span[1], delta_declaration[0], delta_declaration[1]
    );
    assert_eq!(
        dispatches,
        vec![
            // `Add(true)`: a value type error, refused by the shared check
            // at the author's `true` span; the declaration stays named.
            type_mismatch.as_str(),
            // Missing and extra arguments, and a payload on a payload-less
            // message: the domain gate refuses at the author argument
            // span and names the declaration.
            format!(
                "DISP|-1|0|EVENT-DIAG source.age.component-event {}..{} domain message Add declares 1 payload slot(s), got 0 at declaration {}..{}",
                missing_span[0], missing_span[1], add_declaration[0], add_declaration[1]
            ).as_str(),
            format!(
                "DISP|-1|0|EVENT-DIAG source.age.component-event {}..{} domain message Add declares 1 payload slot(s), got 2 at declaration {}..{}",
                extra_span[0], extra_span[3], add_declaration[0], add_declaration[1]
            ).as_str(),
            format!(
                "DISP|-1|0|EVENT-DIAG source.age.component-event {}..{} domain message Reset declares 0 payload slot(s), got 1 at declaration {}..{}",
                true_span[0], true_span[1], reset_declaration[0], reset_declaration[1]
            ).as_str(),
            // A dispatch target must be a declared domain node.
            format!(
                "DISP|-1|0|EVENT-DIAG source.age.component-event {}..{} domain dispatch target is not a declared domain node",
                true_span[0], true_span[1]
            ).as_str(),
            format!(
                "DISP|-1|0|EVENT-DIAG source.age.component-event {}..{} domain dispatch target is not a declared domain node",
                true_span[0], true_span[1]
            ).as_str(),
            // `Add(7)`: admitted, no effect is armed by the gate itself.
            "DISP|0|0|",
        ],
        "{block:?}"
    );
    // The ordinary call with the same argument is refused by the shared
    // argument rule at the same author span.
    let site = &reports[1];
    assert_eq!(line(site, "PGATE|"), "PGATE|0|");
    assert_eq!(line(site, "BIND|"), "BIND|0|-");
    assert_eq!(
        line(site, "INFER|"),
        format!(
            "INFER|-24|expr {}..{} 0 {}..{}",
            true_span[0], true_span[1], true_span[0], true_span[1]
        )
    );
}

// ---------------------------------------------------------------------------
// V-03: real handler nodes go through the same checks as ordinary functions
// ---------------------------------------------------------------------------

/// A node with one `Set(int)` message, a `count int` model field and the
/// given `Set` handler body.
fn node_with_handler(body: &str) -> String {
    format!(
        "node S {{\n    msg Msg {{\n        Set(int)\n    }}\n    model {{\n        count int = 0\n    }}\n    on {{\n        .Set(delta) -> {{\n{body}        }}\n    }}\n    view {{\n        text \"s\" {{}}\n    }}\n}}\n"
    )
}

/// Leaks a `Program` backed by an owned source (kept alive for the test).
fn owned_program(source: String, extra: Vec<(&'static str, &'static str)>) -> Program<'static> {
    let leaked: &'static str = Box::leak(source.into_boxed_str());
    let modules = Box::leak(
        {
            let mut modules = extra;
            modules.push(("main", leaked));
            modules
        }
        .into_boxed_slice(),
    );
    Program {
        modules,
        probes: vec![],
    }
}

/// The report of a program that passes every shared check: the catalog read,
/// then one clean line per stage, up to the publication entry.
const CLEAN_STAGES: [&str; 8] = [
    "DECL|0|-",
    "WITH|0|-",
    "PGATE|0|",
    "BIND|0|-",
    "PROMOTE|0|-",
    "ORDER|0|-",
    "INFER|0|-",
    "GLOBALS|0|-",
];

/// The stage lines of a report: everything between the catalog read and
/// the publication entry.
fn stages(block: &[String]) -> &[String] {
    let end = block
        .iter()
        .position(|l| l.starts_with("HIR|"))
        .expect("HIR line");
    &block[1..end]
}

/// Assert that a program passed every shared check. The catalog line states
/// the module byte total and the AST row count, which must equal the
/// independent Rust parse of the same modules.
fn assert_clean_stages(block: &[String], modules: &[(&str, &str)]) {
    let bytes: usize = modules.iter().map(|(_, source)| source.len()).sum();
    let rows: usize = modules
        .iter()
        .map(|(_, source)| parse_ast_rows(source, 0).rows.len())
        .sum();
    assert_eq!(
        line(block, "EVENTS|"),
        format!("EVENTS|{bytes}|{rows}"),
        "{block:?}"
    );
    assert_eq!(stages(block), CLEAN_STAGES, "{block:?}");
}

/// Assert a clean program that also published an executable result.
fn assert_clean(block: &[String], modules: &[(&str, &str)]) {
    assert_clean_stages(block, modules);
    let hir = line(block, "HIR|");
    assert!(
        hir.starts_with("HIR|MIR aac.base-mir/1 ") && hir.ends_with("|-1|-1"),
        "{hir}"
    );
    assert!(has_line(block, "G|init "), "{block:?}");
    assert_ne!(line(block, "ABC|"), "ABC|", "no ABC byte: {block:?}");
}

#[test]
fn v03_shadowing_multi_payload_and_unused_handler_parameter() {
    // The parameter is named like the model field: the bare name is the
    // parameter, `.count` the model field.
    let shadow = node_with_handler("            .count = count\n");
    // Two payload slots of different types bind in declaration order.
    let multi = "node W {\n    msg Msg {\n        Resize(str, int)\n    }\n    model {\n        label str = \"\"\n        width int = 0\n    }\n    on {\n        .Resize(count, n) -> {\n            .label = count\n            .width = n\n        }\n    }\n    view {\n        text \"w\" {}\n    }\n}\n";
    // An adjacent handler parameter that is never read is still typed.
    let unused = node_with_handler("            .count = 1\n");
    // `let`/`var` hook locals: the mutable one is assigned.
    let letvar = node_with_handler("            let v int = delta\n            var w int = v\n            w = w + 1\n            .count = w\n");
    // A view of a local that does not outlive its owner is legal.
    let legal_borrow = node_with_handler("            let s = \"abcd\".clone()\n            let v = s.view\n            .count = v.len()\n");
    let names = ["shadow", "multi", "unused", "letvar", "legal_borrow"];
    let programs = [
        owned_program(shadow, vec![]),
        owned_program(multi.to_string(), vec![]),
        owned_program(unused, vec![]),
        owned_program(letvar, vec![]),
        owned_program(legal_borrow, vec![]),
    ];
    // Each program is one module; `owned_program` leaks its source, so the
    // slice the driver compiled is also the one parsed independently here.
    let sources: Vec<&str> = programs
        .iter()
        .map(|program| program.modules[0].1)
        .collect();
    let reports = analyze(&programs);
    for (name, (block, source)) in names.iter().zip(reports.iter().zip(&sources)) {
        let bytes = source.len();
        let rows = parse_ast_rows(source, 0).rows.len();
        assert_eq!(
            line(block, "EVENTS|"),
            format!("EVENTS|{bytes}|{rows}"),
            "{name}"
        );
        assert_eq!(stages(block), CLEAN_STAGES, "{name}: {block:?}");
    }
    // The handler local declarations (`let` and `var`) also publish.
    for (name, block) in names.iter().zip(&reports) {
        let hir = line(block, "HIR|");
        assert!(
            hir.starts_with("HIR|MIR aac.base-mir/1 ") && hir.ends_with("|-1|-1"),
            "{name}: {block:?}"
        );
        assert_ne!(line(block, "ABC|"), "ABC|", "{name}: {block:?}");
    }
}

#[test]
fn v01_handler_local_declarations_feed_the_state() {
    // `let` and `var` locals of the handler carry the payload into the
    // model cell: `total = delta + delta + 1`.
    let source = node_with_handler(
        "            let doubled int = delta + delta\n            var total int = doubled\n            total = total + 1\n            .count = total\n",
    );
    let parsed = parse_ast_rows(&source, 0);
    let set = handler_row(&parsed, &source, "Set");
    let reports = analyze(&[owned_program(source.clone(), vec![])]);
    let block = &reports[0];
    assert_eq!(stages(block), CLEAN_STAGES, "{block:?}");
    assert!(
        line(block, "HIR|").starts_with("HIR|MIR aac.base-mir/1 "),
        "{block:?}"
    );
    let events = LinkedEvents::link(block).unwrap_or_else(|e| panic!("link: {e}"));
    assert_eq!(events.cells(), vec![0]);
    // `.count = total` stores, it does not accumulate: each dispatch writes
    // the payload's own value.
    assert_eq!(events.send(set, &[7]), vec![15]);
    assert_eq!(events.send(set, &[5]), vec![11]);
}

#[test]
fn v03_immutable_assignment_and_borrow_escape_parity() {
    // Immutable handler parameter / ordinary parameter.
    let immut_param = node_with_handler("            delta = 3\n            .count = delta\n");
    let immut_ordinary = "fn set(delta int) int {\n    delta = 3\n    return delta\n}\nfn main() int {\n    return set(1)\n}\n";
    // Immutable hook local / ordinary local.
    let immut_local = node_with_handler(
        "            let v int = delta\n            v = 3\n            .count = v\n",
    );
    let immut_local_ordinary = "fn set(delta int) int {\n    let v int = delta\n    v = 3\n    return v\n}\nfn main() int {\n    return set(1)\n}\n";
    // A view of a local escaping through `return`.
    let escape_handler = "node S {\n    msg Msg {\n        Leak\n    }\n    on {\n        .Leak -> {\n            let s = \"abcd\".clone()\n            let v = s.view\n            return v\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"s\" {}\n    }\n}\n";
    let escape_ordinary = "fn leak() str {\n    let s = \"abcd\".clone()\n    let v = s.view\n    return v\n}\nfn main() int {\n    return leak().len()\n}\n";
    let sources = [
        immut_param,
        immut_local,
        escape_handler.to_string(),
        escape_ordinary.to_string(),
        immut_ordinary.to_string(),
        immut_local_ordinary.to_string(),
    ];
    let programs: Vec<Program<'_>> = sources
        .iter()
        .map(|source| owned_program(source.clone(), vec![]))
        .collect();
    let reports = analyze(&programs);
    let bind = |block: &[String]| line(block, "BIND|").to_string();
    let infer = |block: &[String]| line(block, "INFER|").to_string();
    // A refused row is reported as `kind span` followed by the catalog's
    // original location of the row: module index, file and file span.
    let located = |kind: &str, span: [i32; 2]| {
        format!("{kind} {}..{} 0 {}..{}", span[0], span[1], span[0], span[1])
    };

    // Assignment to an immutable parameter: the shared binder refuses at
    // the author's target, in the handler and in the ordinary function.
    let param = head(span_of(&sources[0], "delta = 3"), 5);
    assert_eq!(line(&reports[0], "PGATE|"), "PGATE|0|");
    assert_eq!(bind(&reports[0]), located("BIND|-12|ident", param));
    let param = head(span_of(&sources[4], "delta = 3"), 5);
    assert_eq!(line(&reports[4], "PGATE|"), "PGATE|0|");
    assert_eq!(bind(&reports[4]), located("BIND|-12|ident", param));

    // Assignment to an immutable local, both contexts.
    let local = head(span_of(&sources[1], "v = 3"), 1);
    assert_eq!(line(&reports[1], "PGATE|"), "PGATE|0|");
    assert_eq!(bind(&reports[1]), located("BIND|-12|ident", local));
    let local = head(span_of(&sources[5], "v = 3"), 1);
    assert_eq!(line(&reports[5], "PGATE|"), "PGATE|0|");
    assert_eq!(bind(&reports[5]), located("BIND|-12|ident", local));

    // A borrowed view escaping its owner's frame: the shared borrow rule
    // refuses the returned view, both contexts.
    for index in [2, 3] {
        assert_eq!(line(&reports[index], "PGATE|"), "PGATE|0|");
        assert_eq!(bind(&reports[index]), "BIND|0|-");
        let view = span_of(&sources[index], "return v");
        assert_eq!(
            infer(&reports[index]),
            located(
                &format!(
                    "INFER|-118|{}",
                    if index == 2 { "unary-expr" } else { "expr" }
                ),
                [view[0] + 7, view[1]]
            ),
            "{}",
            &sources[index]
        );
    }
}

#[test]
fn v03_same_name_different_package_in_handler_and_ordinary() {
    // Two packages export the same name; distinct aliases keep both
    // reachable from the ordinary function and from the handler.
    let aliased = "use pkg_a.util.val as val_a\nuse pkg_b.util.val as val_b\nfn helper(x int) int {\n    return val_a() + val_b() + x\n}\nnode S {\n    msg Msg {\n        Set(int)\n    }\n    on {\n        .Set(v) -> {\n            .count = helper(v)\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"s\" {}\n    }\n}\n";
    // The same two imports without aliases name one slot twice.
    let clashing = "use pkg_a.util.val\nuse pkg_b.util.val\nfn helper(x int) int {\n    return val() + x\n}\nnode S {\n    msg Msg {\n        Set(int)\n    }\n    on {\n        .Set(v) -> {\n            .count = helper(v)\n        }\n    }\n    model {\n        count int = 0\n    }\n    view {\n        text \"s\" {}\n    }\n}\n";
    let a = "pub fn val() int { return 11 }\n";
    let b = "pub fn val() int { return 31 }\n";
    let programs = [
        owned_program(
            aliased.to_string(),
            vec![("pkg_a/util", a), ("pkg_b/util", b)],
        ),
        owned_program(
            clashing.to_string(),
            vec![("pkg_a/util", a), ("pkg_b/util", b)],
        ),
    ];
    let reports = analyze(&programs);
    assert_clean(
        &reports[0],
        &[("pkg_a/util", a), ("pkg_b/util", b), ("main", aliased)],
    );
    // Spans are offsets in the shared tree, after the two modules; the
    // location restates the second import inside its own file.
    let second = span_at((a.len() + b.len()) as i32, clashing, "pkg_b.util.val");
    assert_eq!(line(&reports[1], "PGATE|"), "PGATE|0|");
    let local = span_of(clashing, "pkg_b.util.val");
    assert_eq!(
        line(&reports[1], "BIND|"),
        format!(
            "BIND|-10|use-path {}..{} 2 {}..{}",
            second[0], second[1], local[0], local[1]
        )
    );
}

/// `node S` with the given `Set` handler call appended to `specs`.
fn node_calling(specs: &str, call: &str) -> String {
    format!(
        "{specs}node S {{\n    msg Msg {{\n        Set(int)\n    }}\n    on {{\n        .Set(v) -> {{\n            .count = {call}\n        }}\n    }}\n    model {{\n        count int = 0\n    }}\n    view {{\n        text \"s\" {{}}\n    }}\n}}\n"
    )
}

#[test]
fn v03_spec_parameter_constraint_in_handler_and_ordinary() {
    // `Tag` is a spec: only the type that declares `as Tag` satisfies a
    // `Tag` parameter; `Bad` declares no spec.
    let specs = "spec Tag {\n    fn tag() int\n}\ntype Good as Tag {\n    n int\n    fn tag() int {\n        return self.n\n    }\n}\ntype Bad {\n    n int\n    fn tag() int {\n        return self.n\n    }\n}\nfn read(x Tag) int {\n    return x.tag()\n}\n";
    let ok = node_calling(specs, "read(Good(n: v))");
    let bad = node_calling(specs, "read(Bad(n: v))");
    let bad_ordinary = format!("{specs}fn caller() int {{\n    return read(Bad(n: 1))\n}}\n");
    let sources = [ok, bad, bad_ordinary];
    let programs: Vec<Program<'_>> = sources
        .iter()
        .map(|source| owned_program(source.clone(), vec![]))
        .collect();
    let reports = analyze(&programs);
    // A satisfying type argument passes every shared check. The parameter
    // typed by a spec is lowered as a closed witness of the spec (PLAN-1446),
    // so the program publishes and its ABC executes: `read(Good(n: 7))`
    // calls `Good.tag()`, which answers `n`.
    let parsed = parse_ast_rows(&sources[0], 0);
    let set = handler_row(&parsed, &sources[0], "Set");
    let block = &reports[0];
    assert_eq!(stages(block), CLEAN_STAGES, "{block:?}");
    assert!(
        line(block, "HIR|").starts_with("HIR|MIR aac.base-mir/1 "),
        "{block:?}"
    );
    assert_ne!(line(block, "ABC|"), "ABC|", "{block:?}");
    let events = LinkedEvents::link(block).unwrap_or_else(|e| panic!("link: {e}"));
    assert_eq!(events.cells(), vec![0]);
    assert_eq!(events.send(set, &[7]), vec![7]);
    // An argument whose type does not declare the spec is refused by the
    // shared spec check at the author argument span, in a handler and in an
    // ordinary function alike, and publishes nothing.
    for (index, argument) in [(1, "Bad(n: v)"), (2, "Bad(n: 1)")] {
        let argument = span_of(&sources[index], argument);
        assert_eq!(line(&reports[index], "BIND|"), "BIND|0|-");
        assert_eq!(
            line(&reports[index], "INFER|"),
            format!(
                "INFER|-97|expr {}..{} 0 {}..{}",
                argument[0], argument[1], argument[0], argument[1]
            )
        );
    }
}

#[test]
fn v03_with_clause_constraint_in_handler() {
    // `#[with(T as Summable)]` demands the spec of the type argument at
    // every call, before binding.
    let specs = "spec Summable {\n    fn sum() int\n}\ntype Number as Summable {\n    n int\n    fn sum() int {\n        return self.n\n    }\n}\ntype Bad {\n    n int\n    fn sum() int {\n        return self.n\n    }\n}\n#[with(T as Summable)]\nfn total<T>(x T) int {\n    return 1\n}\n";
    let with_ok = node_calling(specs, "total(Number(n: v))");
    let with_bad = node_calling(specs, "total(Bad(n: v))");
    let sources = [with_ok, with_bad];
    let programs: Vec<Program<'_>> = sources
        .iter()
        .map(|source| owned_program(source.clone(), vec![]))
        .collect();
    let reports = analyze(&programs);
    assert_eq!(line(&reports[0], "DECL|"), "DECL|0|-");
    assert_eq!(line(&reports[0], "WITH|"), "WITH|0|-");
    // The refusal names the whole call whose type argument lacks the spec.
    let call = span_of(&sources[1], "total(Bad(n: v))");
    assert_eq!(line(&reports[1], "DECL|"), "DECL|0|-");
    assert_eq!(
        line(&reports[1], "WITH|"),
        format!(
            "WITH|-96|call {}..{} 0 {}..{}",
            call[0], call[1], call[0], call[1]
        )
    );
}

/// PLAN-1432: the AGE family's real entry for the consumer replay sheet.
/// Drives the same checked-event driver as the Counter tests and returns
/// `(message, arguments, model cells)` after each dispatch, starting from
/// the linked initial state.
pub(crate) fn counter_dispatch_trace() -> Vec<(&'static str, Vec<i32>, Vec<i32>)> {
    let parsed = parse_ast_rows(COUNTER_SRC, 0);
    let add_row = handler_row(&parsed, COUNTER_SRC, "Add");
    let reset_row = handler_row(&parsed, COUNTER_SRC, "Reset");
    let delta = span_of(COUNTER_SRC, "Add(delta)");
    let delta_span = [delta[0] + 4, delta[1] - 1];
    let reports = analyze(&[Program {
        modules: &[("main", COUNTER_SRC)],
        probes: vec![probe("Add", &["int"], &delta_span)],
    }]);
    let events = LinkedEvents::link(&reports[0]).unwrap_or_else(|e| panic!("link: {e}"));
    vec![
        ("init", vec![], events.cells()),
        ("Add", vec![7], events.send(add_row, &[7])),
        ("Add", vec![5], events.send(add_row, &[5])),
        ("Reset", vec![], events.send(reset_row, &[])),
    ]
}
