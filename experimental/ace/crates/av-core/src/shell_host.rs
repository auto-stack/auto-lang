//! PLAN-1150: checked **Shell host** builtins (`shell.host/1`) — admission
//! and execution of the embedding host's shell callbacks (the auto-shell
//! `system()` / `shell_query()` family).
//!
//! Mirrors `widget.rs` (PLAN-120): a closed catalog maps a source callee to a
//! fixed host symbol; the front end emits a host import (the existing
//! `PlatformCall` instruction); the executor branches to this module BEFORE
//! the platform op table and writes a real `Value` back to the slot — text
//! as an owned `Str`, records as the same `Dyn` the json primitives produce.
//! A host refusal is `HostError::Io(message)` and ends the evaluation as
//! `ExecOutcome::Error { message }`; a budget overrun is `HostError::Resource`
//! and ends it as `ExecOutcome::Resource`.
//!
//! The host is attached per run through a thread-local slot
//! ([`with_host`], [`with_borrowed_host`]): the executor is single-threaded
//! and synchronous, and this keeps the host reachable from every run entry
//! without threading a new parameter through each of them. Both take the
//! runs as a closure, so the attachment always ends with the call — there is
//! no scope object a caller could drop out of order or forget.
//!
//! PLAN-1157 adds the state-carry pair: `state_save(key, value)` hands a
//! value to the host's carry table (scalars typed, everything else as JSON
//! text), and the five `state_load*` builtins read it back — records as the
//! same `Dyn` as `shell_query`, scalars with their static type restored.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::sync::{Arc, Mutex};

use crate::contract::{StrHandle, StrViewSrc, Value};
use crate::host::{AdmissionError, HostError};
use crate::mir::{MirHostImport, MirModule, MirType};

pub const CATEGORY: &str = "shell.host/1";
pub const CAPABILITY: &str = "shell.host/1";
/// Per-call byte budget recorded on the import (the json primitive tuple). It
/// takes part in ABC serialization and admission only; what a call may hand
/// back is bounded by [`MAX_TEXT_BYTES`], checked at the call.
pub const MAX_CALL_BYTES: usize = 65_536;
/// Text budget per call for the captured streams (the json primitive's).
pub const MAX_TEXT_BYTES: usize = 1 << 20;
/// JSON envelope allowance for `shell_exec` so an exact `MAX_TEXT_BYTES` raw
/// stream payload plus its v1 metadata fields still parses cleanly.
pub const MAX_RESULT_JSON_BYTES: usize = MAX_TEXT_BYTES + 16_384;

pub const SYSTEM: &str = "auto.shell.system.v1";
pub const QUERY: &str = "auto.shell.query.v1";
pub const RUN: &str = "auto.shell.run.v1";
pub const EXEC: &str = "auto.shell.exec.v1";
pub const STATUS: &str = "auto.shell.status.v1";
pub const EXPORT: &str = "auto.shell.export.v1";
pub const EXIT: &str = "auto.shell.exit.v1";
pub const SAVE: &str = "auto.shell.save.v1";
pub const LOAD: &str = "auto.shell.load.v1";
pub const LOAD_INT: &str = "auto.shell.load-int.v1";
pub const LOAD_TEXT: &str = "auto.shell.load-text.v1";
pub const LOAD_BOOL: &str = "auto.shell.load-bool.v1";
pub const LOAD_FLOAT: &str = "auto.shell.load-float.v1";

/// Refusal text of the default state-carry methods: a host that carries no
/// state fails by name instead of answering with an empty value.
pub const NO_STATE_CARRY: &str = "state carry is not supported by this host";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Param {
    Text,
    I32,
    /// A value erased at the call site (the json primitive's rule): any
    /// argument type is packed into `Dyn` before the call.
    Dyn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ret {
    Str,
    Dyn,
    I32,
    Bool,
    F32,
    Unit,
}

struct ShellSpec {
    symbol: &'static str,
    params: &'static [Param],
    result: Ret,
}

const P_EMPTY: &[Param] = &[];
const P_TEXT: &[Param] = &[Param::Text];
const P_2TEXT: &[Param] = &[Param::Text, Param::Text];
const P_I32: &[Param] = &[Param::I32];
const P_KEY_VALUE: &[Param] = &[Param::Text, Param::Dyn];

const SPECS: &[ShellSpec] = &[
    ShellSpec {
        symbol: SYSTEM,
        params: P_TEXT,
        result: Ret::Str,
    },
    ShellSpec {
        symbol: QUERY,
        params: P_TEXT,
        result: Ret::Dyn,
    },
    ShellSpec {
        symbol: RUN,
        params: P_TEXT,
        result: Ret::I32,
    },
    ShellSpec {
        symbol: EXEC,
        params: P_TEXT,
        result: Ret::Dyn,
    },
    ShellSpec {
        symbol: STATUS,
        params: P_EMPTY,
        result: Ret::I32,
    },
    ShellSpec {
        symbol: EXPORT,
        params: P_2TEXT,
        result: Ret::I32,
    },
    ShellSpec {
        symbol: EXIT,
        params: P_I32,
        result: Ret::Unit,
    },
    ShellSpec {
        symbol: SAVE,
        params: P_KEY_VALUE,
        result: Ret::Unit,
    },
    ShellSpec {
        symbol: LOAD,
        params: P_TEXT,
        result: Ret::Dyn,
    },
    ShellSpec {
        symbol: LOAD_INT,
        params: P_TEXT,
        result: Ret::I32,
    },
    ShellSpec {
        symbol: LOAD_TEXT,
        params: P_TEXT,
        result: Ret::Str,
    },
    ShellSpec {
        symbol: LOAD_BOOL,
        params: P_TEXT,
        result: Ret::Bool,
    },
    ShellSpec {
        symbol: LOAD_FLOAT,
        params: P_TEXT,
        result: Ret::F32,
    },
];

fn lookup_spec(symbol: &str) -> Option<&'static ShellSpec> {
    SPECS.iter().find(|s| s.symbol == symbol)
}

pub fn is_shell_symbol(symbol: &str) -> bool {
    lookup_spec(symbol).is_some()
}

pub fn is_shell_capability(cap: &str) -> bool {
    cap == CAPABILITY
}

pub fn declaration(symbol: &str, sig: u32) -> Result<MirHostImport, AdmissionError> {
    lookup_spec(symbol).ok_or_else(|| AdmissionError {
        code: "shell.unknown-symbol",
        message: format!("unknown shell host symbol `{symbol}`"),
    })?;
    Ok(MirHostImport {
        category: CATEGORY.into(),
        symbol: symbol.into(),
        sig,
        capability: CAPABILITY.into(),
        max_call_bytes: MAX_CALL_BYTES as u32,
    })
}

/// Structural admission: the category/capability/budget/signature tuple is
/// checked item by item, never by symbol prefix alone.
pub fn validate_import(module: &MirModule, h: &MirHostImport) -> Result<(), AdmissionError> {
    let Some(spec) = lookup_spec(&h.symbol) else {
        return Err(AdmissionError {
            code: "shell.unknown-symbol",
            message: format!("unknown shell host symbol `{}`", h.symbol),
        });
    };
    let sig_ok = module.sig_of(h.sig).is_some_and(|sig| {
        if sig.params.len() != spec.params.len() {
            return false;
        }
        let params_ok = sig.params.iter().zip(spec.params).all(|(&ti, kind)| {
            let ty = module.types.get(ti as usize);
            match kind {
                Param::Text => matches!(ty, Some(MirType::Str | MirType::StrView)),
                Param::I32 => ty == Some(&MirType::I32),
                Param::Dyn => ty == Some(&MirType::Dyn),
            }
        });
        let result_ty = module.types.get(sig.result as usize);
        let result_ok = match spec.result {
            Ret::Str => result_ty == Some(&MirType::Str),
            Ret::Dyn => result_ty == Some(&MirType::Dyn),
            Ret::Bool => result_ty == Some(&MirType::Bool),
            Ret::F32 => result_ty == Some(&MirType::F32),
            // `exit` and `state_save` declare Unit at the source level; their
            // import signature records I32, the convention every
            // Unit-returning host builtin keeps (the call site's statement
            // slot is an I32).
            Ret::Unit => result_ty == Some(&MirType::I32),
            Ret::I32 => result_ty == Some(&MirType::I32),
        };
        params_ok && result_ok
    });
    if h.category != CATEGORY
        || h.capability != CAPABILITY
        || h.max_call_bytes != MAX_CALL_BYTES as u32
        || !sig_ok
    {
        return Err(AdmissionError {
            code: "shell.signature",
            message: format!(
                "shell host signature/capability mismatch for `{}`",
                h.symbol
            ),
        });
    }
    if !module.capabilities.iter().any(|c| c == CAPABILITY) {
        return Err(AdmissionError {
            code: "shell.unauthorized",
            message: "shell host capability `shell.host/1` is missing".into(),
        });
    }
    Ok(())
}

/// One shell run as the host reports it: exit status plus the captured streams.
pub struct ShellRun {
    pub status: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// One value handed to the host by `state_save` (PLAN-1157): scalars keep
/// their type, anything else crosses as JSON text — the json primitive's
/// serialization of the value.
#[derive(Clone, Debug, PartialEq)]
pub enum StateValue {
    Text(String),
    Int(i32),
    Bool(bool),
    Float(f64),
    Records(String),
}

/// The embedding host's shell operations behind `shell.host/1`. Every method
/// runs synchronously on the executor's thread; a refusal is `HostError::Io`
/// with the host's own diagnostic text.
pub trait ShellHostProvider: Send {
    /// Run `cmd` through the host shell and capture its output. A non-zero
    /// exit status is a normal result, not an error. Nothing is printed here:
    /// `system()` returns the captured stdout, `shell_run` hands both
    /// streams to the run's console.
    fn run(&mut self, cmd: &str) -> Result<ShellRun, HostError>;
    /// `shell_query`: the pipeline's records as a JSON array of objects. A
    /// provider whose shell has a structured query path overrides this; the
    /// default serves the call from the captured stdout of [`Self::run`].
    fn query(&mut self, cmd: &str) -> Result<String, HostError> {
        let run = self.run(cmd)?;
        String::from_utf8(run.stdout)
            .map_err(|_| HostError::Io("shell.host: query records are not valid UTF-8".into()))
    }
    /// PLAN-087: `shell_exec(cmd)` structured single-command result as JSON v1.
    fn exec(&mut self, cmd: &str) -> Result<String, HostError> {
        let _ = cmd;
        Err(HostError::Io(
            "shell.host: shell_exec is not supported by this host".into(),
        ))
    }
    /// The exit status of the most recent `run`.
    fn last_status(&mut self) -> i32;
    /// Export an environment variable.
    fn export(&mut self, key: &str, value: &str) -> Result<(), HostError>;
    /// `state_save`: keep `value` under `key` in the host's carry table. The
    /// default refuses by name — a host that carries no state must not
    /// answer with a success the next run cannot read back.
    fn save(&mut self, key: &str, value: StateValue) -> Result<(), HostError> {
        let _ = (key, value);
        Err(HostError::Io(NO_STATE_CARRY.into()))
    }
    /// `state_load*`: the JSON text stored under `key`. The default refuses
    /// by name, like [`Self::save`].
    fn load(&mut self, key: &str) -> Result<String, HostError> {
        let _ = key;
        Err(HostError::Io(NO_STATE_CARRY.into()))
    }
}

type SharedHost = Arc<Mutex<dyn ShellHostProvider>>;

thread_local! {
    static ATTACHED: RefCell<Option<SharedHost>> = RefCell::new(None);
    /// A host lent to the runs started on this thread while the body of
    /// [`with_borrowed_host`] runs (the in-process form; it shadows the
    /// shared attachment for that time).
    static BORROWED: Cell<Option<*mut dyn ShellHostProvider>> = const { Cell::new(None) };
    /// True while a shell host call is in flight on this thread.
    static IN_HOST: Cell<bool> = const { Cell::new(false) };
}

fn borrowed_ptr() -> Option<*mut dyn ShellHostProvider> {
    BORROWED.with(Cell::get)
}

/// Puts a previous attachment back when dropped, unwind included. Local to
/// the `with_*` functions: callers never hold one.
struct RestoreShared(Option<SharedHost>);

impl Drop for RestoreShared {
    fn drop(&mut self) {
        ATTACHED.with(|slot| *slot.borrow_mut() = self.0.take());
    }
}

/// The borrowed counterpart of [`RestoreShared`].
struct RestoreBorrowed(Option<*mut dyn ShellHostProvider>);

impl Drop for RestoreBorrowed {
    fn drop(&mut self) {
        BORROWED.with(|slot| slot.set(self.0.take()));
    }
}

/// Lend a shared host (or none) to the runs started on this thread while
/// `body` runs. The previous attachment is back when `body` returns.
pub fn with_host<R>(host: Option<SharedHost>, body: impl FnOnce() -> R) -> R {
    let previous = ATTACHED.with(|slot| std::mem::replace(&mut *slot.borrow_mut(), host));
    let _restore = RestoreShared(previous);
    body()
}

/// Lend a host to the runs started on this thread while `body` runs. The
/// host is only called on this thread, from inside those runs, and the
/// attachment ends when `body` returns or unwinds — while the borrow is
/// still alive.
pub fn with_borrowed_host<R>(host: &mut dyn ShellHostProvider, body: impl FnOnce() -> R) -> R {
    // The slot is `'static`, but the pointer is only read back inside `body`,
    // and the borrow outlives that call: it cannot be used elsewhere until
    // this function returns, after the slot has been restored.
    let pointer: *mut dyn ShellHostProvider =
        unsafe { std::mem::transmute(host as *mut dyn ShellHostProvider) };
    let previous = BORROWED.with(|slot| slot.replace(Some(pointer)));
    let _restore = RestoreBorrowed(previous);
    body()
}

/// Whether a host is attached on this thread right now.
pub fn attached() -> bool {
    ATTACHED.with(|slot| slot.borrow().is_some()) || borrowed_ptr().is_some()
}

/// Whether a shell host call is in flight on this thread — a run started
/// from inside a host callback sees this and can refuse by name before it
/// starts.
pub fn inside_host_call() -> bool {
    IN_HOST.with(Cell::get)
}

/// Call the attached host for `symbol`. Reentry is refused by name: a run
/// started from inside a shell host callback cannot reach the host again,
/// so a late callback cannot recurse into the shell.
fn call_host<R>(
    symbol: &str,
    call: impl FnOnce(&mut dyn ShellHostProvider) -> R,
) -> Result<R, HostError> {
    if IN_HOST.with(Cell::get) {
        return Err(HostError::Io(format!(
            "host.reentry: reentrant shell host call for `{symbol}`"
        )));
    }
    IN_HOST.with(|flag| flag.set(true));
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            IN_HOST.with(|flag| flag.set(false));
        }
    }
    let _reset = Reset;
    if let Some(borrowed) = borrowed_ptr() {
        // SAFETY: set by `with_borrowed_host`, whose `body` keeps the borrow
        // alive and has not returned yet.
        return Ok(call(unsafe { &mut *borrowed }));
    }
    let host = ATTACHED
        .with(|slot| slot.borrow().clone())
        .ok_or_else(|| HostError::Io(format!("shell.host: no host attached for `{symbol}`")))?;
    let mut host = host
        .lock()
        .map_err(|_| HostError::Io("shell.host: host lock poisoned".into()))?;
    Ok(call(&mut *host))
}

/// What one shell builtin produces for the executor.
#[derive(Debug)]
pub enum ShellOutcome {
    /// A guest value for the call's destination slot.
    Value(Value),
    /// The script asked to terminate: the requested exit code.
    Exit(i32),
    /// `shell_run`: the command's exit status, with its captured streams as
    /// the run's console output. The executor writes them; the host does not
    /// print them itself.
    Through {
        status: i32,
        stdout: String,
        stderr: String,
    },
}

fn text_str<'a>(val: &'a Value, op: &str) -> Result<Cow<'a, str>, HostError> {
    let bytes = match val {
        Value::Str(h) => Cow::Borrowed(h.bytes()),
        Value::StrView(view) => {
            let range = |buf: &[u8]| {
                crate::owned_text::scalar_range_to_bytes(buf, view.start as i32, view.end as i32)
                    .map(|(s, e)| s..e)
                    .map_err(|_| HostError::Io(format!("{op}: invalid text range")))
            };
            match &view.src {
                StrViewSrc::Static { buf } => Cow::Borrowed(&buf[range(buf)?]),
                StrViewSrc::Share(_) => {
                    let resolved = crate::place::resolve_share_view(view)
                        .ok_or_else(|| HostError::Io(format!("{op}: stale text view")))?;
                    let b = resolved.handle.bytes();
                    Cow::Owned(b[range(b)?].to_vec())
                }
            }
        }
        other => {
            return Err(HostError::Io(format!(
                "{op}: expected text argument, got {}",
                other.type_name()
            )));
        }
    };
    match bytes {
        Cow::Borrowed(b) => std::str::from_utf8(b)
            .map(Cow::Borrowed)
            .map_err(|_| HostError::Io(format!("{op}: invalid UTF-8 text"))),
        Cow::Owned(v) => String::from_utf8(v)
            .map(Cow::Owned)
            .map_err(|_| HostError::Io(format!("{op}: invalid UTF-8 text"))),
    }
}

fn int_arg(val: &Value, op: &str) -> Result<i32, HostError> {
    match val {
        Value::I32(n) => Ok(*n),
        other => Err(HostError::Io(format!(
            "{op}: expected int argument, got {}",
            other.type_name()
        ))),
    }
}

fn owned_str(s: String) -> Value {
    Value::Str(StrHandle::detached(s.into_bytes().into_boxed_slice()))
}

/// A captured stream crosses as UTF-8 text under the text budget. Over
/// budget is a resource denial; invalid UTF-8 is a named host failure —
/// neither is truncated into a success.
fn stream_text(bytes: &[u8], op: &str, stream: &str) -> Result<String, HostError> {
    if bytes.len() > MAX_TEXT_BYTES {
        return Err(HostError::Resource);
    }
    String::from_utf8(bytes.to_vec())
        .map_err(|_| HostError::Io(format!("{op}: {stream} is not valid UTF-8")))
}

fn cmd_arg(symbol: &str, args: &[Value]) -> Result<String, HostError> {
    text_str(
        args.first()
            .ok_or_else(|| HostError::Io("missing command".into()))?,
        symbol,
    )
    .map(Cow::into_owned)
}

/// `system()` returns stdout without its trailing line terminators.
fn trim_trailing_newlines(mut bytes: &[u8]) -> &[u8] {
    while let Some(last) = bytes.last() {
        if *last == b'\n' || *last == b'\r' {
            bytes = &bytes[..bytes.len() - 1];
        } else {
            break;
        }
    }
    bytes
}

/// Dispatch one shell host builtin on the executor's thread.
pub fn dispatch(symbol: &str, args: &[Value]) -> Result<ShellOutcome, HostError> {
    let spec = lookup_spec(symbol)
        .ok_or_else(|| HostError::Io(format!("shell.host: unknown symbol `{symbol}`")))?;
    if args.len() != spec.params.len() {
        return Err(HostError::Io(format!(
            "shell.host: `{symbol}` takes {} argument(s), got {}",
            spec.params.len(),
            args.len()
        )));
    }
    match symbol {
        EXIT => Ok(ShellOutcome::Exit(int_arg(&args[0], symbol)?)),
        SYSTEM => {
            let cmd = cmd_arg(symbol, args)?;
            let run = call_host(symbol, |host| host.run(&cmd))??;
            let text = stream_text(&run.stdout, symbol, "stdout")?;
            Ok(ShellOutcome::Value(owned_str(
                String::from_utf8_lossy(trim_trailing_newlines(text.as_bytes())).into_owned(),
            )))
        }
        QUERY => {
            let cmd = cmd_arg(symbol, args)?;
            let records = call_host(symbol, |host| host.query(&cmd))??;
            // The records cross as JSON under the text budget; an empty or
            // blank answer is an empty list. Whatever JSON arrives becomes the
            // same Dyn the json primitive produces (an array of objects is
            // what `shell_query` is for; anything else is the host's choice).
            if records.len() > MAX_TEXT_BYTES {
                return Err(HostError::Resource);
            }
            let json = if records.trim().is_empty() {
                "[]"
            } else {
                records.as_str()
            };
            // The json primitive's own node/depth budget is a resource
            // denial too: it propagates as `Resource`, never as a text error.
            crate::json_value::dispatch("auto.json.parse.v1", &[owned_str(json.to_string())])
                .map_err(|error| match error {
                    HostError::Io(message) => {
                        HostError::Io(format!("{symbol}: records are not valid JSON: {message}"))
                    }
                    other => other,
                })
                .map(ShellOutcome::Value)
        }
        RUN => {
            let cmd = cmd_arg(symbol, args)?;
            let run = call_host(symbol, |host| host.run(&cmd))??;
            let stdout = stream_text(&run.stdout, symbol, "stdout")?;
            let stderr = stream_text(&run.stderr, symbol, "stderr")?;
            Ok(ShellOutcome::Through {
                status: run.status,
                stdout,
                stderr,
            })
        }
        EXEC => {
            let cmd = cmd_arg(symbol, args)?;
            let json = call_host(symbol, |host| host.exec(&cmd))??;
            if json.len() > MAX_RESULT_JSON_BYTES {
                return Err(HostError::Resource);
            }
            crate::json_value::dispatch("auto.json.parse.v1", &[owned_str(json)])
                .map_err(|error| match error {
                    HostError::Io(message) => {
                        HostError::Io(format!("{symbol}: command result is not valid JSON: {message}"))
                    }
                    other => other,
                })
                .map(ShellOutcome::Value)
        }
        STATUS => Ok(ShellOutcome::Value(Value::I32(call_host(
            symbol,
            |host| host.last_status(),
        )?))),
        EXPORT => {
            let key = text_str(&args[0], symbol)?.into_owned();
            let value = text_str(&args[1], symbol)?.into_owned();
            call_host(symbol, |host| host.export(&key, &value))??;
            Ok(ShellOutcome::Value(Value::I32(0)))
        }
        SAVE => {
            let key = text_str(&args[0], symbol)?.into_owned();
            let value = state_value(&args[1], symbol)?;
            call_host(symbol, |host| host.save(&key, value))??;
            Ok(ShellOutcome::Value(Value::I32(0)))
        }
        LOAD | LOAD_INT | LOAD_TEXT | LOAD_BOOL | LOAD_FLOAT => {
            let key = text_str(&args[0], symbol)?.into_owned();
            let state = call_host(symbol, |host| host.load(&key))??;
            load_value(symbol, &key, state).map(ShellOutcome::Value)
        }
        _ => Err(HostError::Io(format!(
            "shell.host: unknown symbol `{symbol}`"
        ))),
    }
}

/// Split one saved value for the host: a scalar keeps its type, anything
/// else crosses as the json primitive's serialization of it. The decision is
/// the value's runtime shape — a packed value keeps it inside the share, so
/// a scalar read out of a dynamic value is a scalar here too. Text crosses
/// under the text budget on both paths. A number that is not finite has no
/// JSON spelling (`NaN`, `inf`): bare or inside a container it is refused
/// by name, and the host is not reached — it would otherwise come back as
/// text the reads refuse.
fn state_value(val: &Value, op: &str) -> Result<StateValue, HostError> {
    let inner = match val {
        Value::Dyn(dyn_value) => dyn_value.as_value(),
        other => other,
    };
    let not_finite = || {
        HostError::Io(format!(
            "{op}: value cannot be serialized: a number that is not finite has no JSON spelling"
        ))
    };
    Ok(match inner {
        Value::I32(n) => StateValue::Int(*n),
        Value::Bool(b) => StateValue::Bool(*b),
        Value::F32(f) if f.is_finite() => StateValue::Float(*f as f64),
        Value::F64(f) if f.is_finite() => StateValue::Float(*f),
        Value::F32(_) | Value::F64(_) => return Err(not_finite()),
        Value::Str(_) | Value::StrView(_) => {
            let text = text_str(inner, op)?;
            if text.len() > MAX_TEXT_BYTES {
                return Err(HostError::Resource);
            }
            StateValue::Text(text.into_owned())
        }
        _ => {
            let json = stringify(val, op)?;
            if holds_not_finite_number(&json) {
                return Err(not_finite());
            }
            StateValue::Records(json)
        }
    })
}

/// Whether a JSON text holds a number token that is not JSON — `NaN`,
/// `inf` or `-inf` outside every string literal — which is how the json
/// primitive's serializer spells a float that is not finite.
fn holds_not_finite_number(json: &str) -> bool {
    let bytes = json.as_bytes();
    let mut in_string = false;
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        if in_string {
            if byte == b'\\' {
                index += 2;
                continue;
            }
            if byte == b'"' {
                in_string = false;
            }
        } else if byte == b'"' {
            in_string = true;
        } else {
            let rest = &bytes[index..];
            let negative_infinity = byte == b'-' && rest[1..].starts_with(b"inf");
            if rest.starts_with(b"NaN") || rest.starts_with(b"inf") || negative_infinity {
                return true;
            }
        }
        index += 1;
    }
    false
}

/// The json primitive's serialization, under the text budget.
fn stringify(val: &Value, op: &str) -> Result<String, HostError> {
    let json = crate::json_value::dispatch("auto.json.stringify.v1", std::slice::from_ref(val))
        .map_err(|error| match error {
            HostError::Io(message) => {
                HostError::Io(format!("{op}: value cannot be serialized: {message}"))
            }
            other => other,
        })?;
    let text = text_str(&json, op)?.into_owned();
    if text.len() > MAX_TEXT_BYTES {
        return Err(HostError::Resource);
    }
    Ok(text)
}

/// Read one stored value back. The host's text is parsed with the json
/// primitive (`state_load` answers with that `Dyn`); the typed loads take
/// their scalar off the parsed value and refuse another shape by name.
fn load_value(symbol: &str, key: &str, state: String) -> Result<Value, HostError> {
    if state.len() > MAX_TEXT_BYTES {
        return Err(HostError::Resource);
    }
    let parsed = crate::json_value::dispatch("auto.json.parse.v1", &[owned_str(state)]).map_err(
        |error| match error {
            HostError::Io(message) => HostError::Io(format!(
                "{symbol}: state for `{key}` is not valid JSON: {message}"
            )),
            other => other,
        },
    )?;
    let inner = match &parsed {
        Value::Dyn(dyn_value) => dyn_value.as_value().clone(),
        other => other.clone(),
    };
    let not = |shape: &str| HostError::Io(format!("{symbol}: state for `{key}` is not {shape}"));
    Ok(match symbol {
        LOAD_INT => match inner {
            Value::I32(n) => Value::I32(n),
            _ => return Err(not("an integer")),
        },
        LOAD_TEXT => match inner {
            Value::Str(_) => inner,
            _ => return Err(not("text")),
        },
        LOAD_BOOL => match inner {
            Value::Bool(b) => Value::Bool(b),
            _ => return Err(not("a bool")),
        },
        LOAD_FLOAT => {
            let float = match inner {
                Value::F32(f) => f,
                Value::F64(f) => f as f32,
                Value::I32(n) => n as f32,
                _ => return Err(not("a number")),
            };
            // A number the `float` type cannot hold (past its range) is
            // refused by name, never handed over as an infinity.
            if !float.is_finite() {
                return Err(not("a finite number"));
            }
            Value::F32(float)
        }
        _ => parsed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// A host that reaches for the shell again from inside its own callback,
    /// which is what a run started by a host that bypasses the public bridge
    /// would do. It counts its runs and keeps the nested call's result.
    struct ReenteringHost {
        runs: Cell<u32>,
        nested: RefCell<Option<Result<Result<(), HostError>, HostError>>>,
    }

    impl ShellHostProvider for ReenteringHost {
        fn run(&mut self, _cmd: &str) -> Result<ShellRun, HostError> {
            self.runs.set(self.runs.get() + 1);
            let nested = call_host(SYSTEM, |host| host.run("echo inner").map(|_| ()));
            *self.nested.borrow_mut() = Some(nested);
            Ok(ShellRun {
                status: 0,
                stdout: Vec::new(),
                stderr: Vec::new(),
            })
        }

        fn last_status(&mut self) -> i32 {
            0
        }

        fn export(&mut self, _key: &str, _value: &str) -> Result<(), HostError> {
            Ok(())
        }
    }

    /// The lane-level reentry guard holds without the public bridge: a shell
    /// host call that starts while another is in flight on this thread is
    /// refused by name before the host is reached again, the outer call is
    /// unaffected, and the in-flight flag is cleared when it ends.
    #[test]
    fn a_shell_host_call_from_inside_a_host_callback_is_refused_by_name() {
        let mut host = ReenteringHost {
            runs: Cell::new(0),
            nested: RefCell::new(None),
        };
        let outer = with_borrowed_host(&mut host, || {
            assert!(!inside_host_call(), "idle before the first call");
            dispatch(SYSTEM, &[owned_str("echo outer".into())])
        });
        assert!(
            matches!(outer, Ok(ShellOutcome::Value(Value::Str(_)))),
            "the outer call is unaffected"
        );
        assert!(!inside_host_call(), "cleared after the outer call");
        assert!(!attached(), "the attachment ends with the call");
        assert_eq!(host.runs.get(), 1, "the host ran exactly once");
        assert_eq!(
            *host.nested.borrow(),
            Some(Err(HostError::Io(format!(
                "host.reentry: reentrant shell host call for `{SYSTEM}`"
            ))))
        );
    }

    /// A host that answers every command with fixed bytes and records what it
    /// was asked. It does not override `query`.
    struct BytesHost {
        stdout: &'static [u8],
        calls: Cell<u32>,
        status: i32,
    }

    impl ShellHostProvider for BytesHost {
        fn run(&mut self, _cmd: &str) -> Result<ShellRun, HostError> {
            self.calls.set(self.calls.get() + 1);
            Ok(ShellRun {
                status: self.status,
                stdout: self.stdout.to_vec(),
                stderr: Vec::new(),
            })
        }

        fn last_status(&mut self) -> i32 {
            self.status
        }

        fn export(&mut self, _key: &str, _value: &str) -> Result<(), HostError> {
            Ok(())
        }
    }

    fn text(s: &str) -> Value {
        owned_str(s.to_string())
    }

    /// The default `query` is served from `run`'s captured stdout: a host
    /// whose query output is already JSON needs no override, and one query
    /// is one `run`.
    #[test]
    fn the_default_query_is_served_from_captured_stdout() {
        let mut host = BytesHost {
            stdout: b"[{\"name\":\"a.txt\"}]",
            calls: Cell::new(0),
            status: 0,
        };
        let outcome = with_borrowed_host(&mut host, || dispatch(QUERY, &[text("ls")])).unwrap();
        assert!(matches!(outcome, ShellOutcome::Value(Value::Dyn(_))));
        assert_eq!(host.calls.get(), 1, "one `run`, no second call");
    }

    /// The default `query` runs its command through the provider's own `run`,
    /// so the exit status of that command is what `system_status()` reads
    /// afterwards.
    #[test]
    fn the_default_query_keeps_the_last_status_true() {
        let mut host = BytesHost {
            stdout: b"[]",
            calls: Cell::new(0),
            status: 3,
        };
        let outcome = with_borrowed_host(&mut host, || dispatch(QUERY, &[text("fail")])).unwrap();
        assert!(matches!(outcome, ShellOutcome::Value(Value::Dyn(_))));
        let status = with_borrowed_host(&mut host, || dispatch(STATUS, &[])).unwrap();
        assert!(matches!(status, ShellOutcome::Value(Value::I32(3))));
        assert_eq!(host.calls.get(), 1);
    }

    /// The default `query` refuses bytes that are not UTF-8 by name rather
    /// than replacing them.
    #[test]
    fn the_default_query_refuses_invalid_utf8() {
        let mut host = BytesHost {
            stdout: b"[\xff]",
            calls: Cell::new(0),
            status: 0,
        };
        let refused = with_borrowed_host(&mut host, || dispatch(QUERY, &[text("ls")])).unwrap_err();
        assert_eq!(
            refused,
            HostError::Io("shell.host: query records are not valid UTF-8".into())
        );
    }

    /// `shell_run` hands the executor both captured streams and the status;
    /// nothing is trimmed or joined here.
    #[test]
    fn shell_run_hands_its_streams_to_the_executor() {
        let mut host = BytesHost {
            stdout: b"out\n",
            calls: Cell::new(0),
            status: 0,
        };
        let outcome = with_borrowed_host(&mut host, || dispatch(RUN, &[text("noisy")])).unwrap();
        assert!(matches!(
            outcome,
            ShellOutcome::Through {
                status: 0,
                ref stdout,
                ref stderr
            } if stdout == "out\n" && stderr.is_empty()
        ));
    }

    /// A host whose `query` is its own structured path answers with any text.
    struct QueryHost {
        records: String,
        runs: Cell<u32>,
    }

    impl ShellHostProvider for QueryHost {
        fn run(&mut self, _cmd: &str) -> Result<ShellRun, HostError> {
            self.runs.set(self.runs.get() + 1);
            Ok(ShellRun {
                status: 0,
                stdout: Vec::new(),
                stderr: Vec::new(),
            })
        }

        fn query(&mut self, _cmd: &str) -> Result<String, HostError> {
            Ok(self.records.clone())
        }

        fn last_status(&mut self) -> i32 {
            0
        }

        fn export(&mut self, _key: &str, _value: &str) -> Result<(), HostError> {
            Ok(())
        }
    }

    /// A `query` override is what serves `shell_query`: the host's plain
    /// `run` is not called for it.
    #[test]
    fn a_query_override_serves_shell_query_without_calling_run() {
        let mut host = QueryHost {
            records: "[{\"name\":\"q.txt\"}]".into(),
            runs: Cell::new(0),
        };
        let outcome = with_borrowed_host(&mut host, || dispatch(QUERY, &[text("ls")])).unwrap();
        assert!(matches!(outcome, ShellOutcome::Value(Value::Dyn(_))));
        assert_eq!(host.runs.get(), 0, "`run` stays the capture path");
    }

    /// Records over the json node budget are a resource denial, not a text
    /// error (PLAN-1150 §5.3), and a blank answer is an empty list.
    #[test]
    fn records_over_the_json_budget_are_a_resource_denial() {
        let oversized = format!("[{}]", vec!["0"; 70_000].join(","));
        let mut host = QueryHost {
            records: oversized,
            runs: Cell::new(0),
        };
        let refused =
            with_borrowed_host(&mut host, || dispatch(QUERY, &[text("big")])).unwrap_err();
        assert_eq!(refused, HostError::Resource);

        // The JSON text itself is under the same 1 MiB budget.
        host.records = "x".repeat(MAX_TEXT_BYTES + 1);
        let refused =
            with_borrowed_host(&mut host, || dispatch(QUERY, &[text("wide")])).unwrap_err();
        assert_eq!(refused, HostError::Resource);

        host.records = String::new();
        let blank = with_borrowed_host(&mut host, || dispatch(QUERY, &[text("blank")])).unwrap();
        assert!(matches!(blank, ShellOutcome::Value(Value::Dyn(_))));
    }

    /// Records that are not JSON are a named failure carrying the symbol.
    #[test]
    fn records_that_are_not_json_are_a_named_failure() {
        let mut host = QueryHost {
            records: "not json".into(),
            runs: Cell::new(0),
        };
        let refused =
            with_borrowed_host(&mut host, || dispatch(QUERY, &[text("bad")])).unwrap_err();
        match refused {
            HostError::Io(message) => {
                assert!(
                    message.starts_with(&format!("{QUERY}: records are not valid JSON: ")),
                    "{message}"
                );
            }
            other => panic!("expected a named failure, got {other:?}"),
        }
    }

    /// A host whose callback panics.
    struct PanickingHost;

    impl ShellHostProvider for PanickingHost {
        fn run(&mut self, _cmd: &str) -> Result<ShellRun, HostError> {
            panic!("host callback panicked")
        }

        fn last_status(&mut self) -> i32 {
            0
        }

        fn export(&mut self, _key: &str, _value: &str) -> Result<(), HostError> {
            Ok(())
        }
    }

    /// A callback that panics leaves nothing behind: when the closure
    /// unwinds, the in-flight flag and the attachment are both gone, and the
    /// thread's next dispatch fails closed by name.
    #[test]
    fn a_panicking_callback_leaves_no_flag_or_attachment_behind() {
        let mut host = PanickingHost;
        let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_borrowed_host(&mut host, || {
                let _ = dispatch(SYSTEM, &[text("boom")]);
            })
        }));
        assert!(unwound.is_err(), "the panic propagates to the caller");
        assert!(!inside_host_call(), "the in-flight flag is reset");
        assert!(!attached(), "the attachment ended with the call");
        match dispatch(SYSTEM, &[text("later")]) {
            Err(HostError::Io(message)) => {
                assert!(message.contains("no host attached"), "{message}")
            }
            other => panic!("expected a named failure, got {other:?}"),
        }
    }

    /// A host with a carry table: every saved value is kept as JSON text,
    /// which is what `load` hands back, and both calls are logged.
    struct CarryHost {
        table: RefCell<std::collections::HashMap<String, String>>,
        log: RefCell<Vec<String>>,
    }

    impl CarryHost {
        fn new() -> Self {
            CarryHost {
                table: RefCell::new(std::collections::HashMap::new()),
                log: RefCell::new(Vec::new()),
            }
        }

        fn stored(texts: &[(&str, &str)]) -> Self {
            let host = Self::new();
            for (key, json) in texts {
                host.table
                    .borrow_mut()
                    .insert((*key).to_string(), (*json).to_string());
            }
            host
        }

        fn log(&self) -> Vec<String> {
            self.log.borrow().clone()
        }
    }

    impl ShellHostProvider for CarryHost {
        fn run(&mut self, _cmd: &str) -> Result<ShellRun, HostError> {
            Ok(ShellRun {
                status: 0,
                stdout: Vec::new(),
                stderr: Vec::new(),
            })
        }

        fn last_status(&mut self) -> i32 {
            0
        }

        fn export(&mut self, _key: &str, _value: &str) -> Result<(), HostError> {
            Ok(())
        }

        fn save(&mut self, key: &str, value: StateValue) -> Result<(), HostError> {
            self.log.borrow_mut().push(format!("save {key} {value:?}"));
            Ok(())
        }

        fn load(&mut self, key: &str) -> Result<String, HostError> {
            self.log.borrow_mut().push(format!("load {key}"));
            self.table
                .borrow()
                .get(key)
                .cloned()
                .ok_or_else(|| HostError::Io(format!("nothing saved under `{key}`")))
        }
    }

    /// The PLAN-1150 surface only: `save` and `load` keep their defaults.
    struct PlainHost;

    impl ShellHostProvider for PlainHost {
        fn run(&mut self, _cmd: &str) -> Result<ShellRun, HostError> {
            Ok(ShellRun {
                status: 0,
                stdout: Vec::new(),
                stderr: Vec::new(),
            })
        }

        fn last_status(&mut self) -> i32 {
            0
        }

        fn export(&mut self, _key: &str, _value: &str) -> Result<(), HostError> {
            Ok(())
        }
    }

    /// `state_save` hands a scalar over typed; text over the budget is a
    /// resource denial, as it is for the json path.
    #[test]
    fn state_save_hands_scalars_over_typed_under_the_text_budget() {
        let mut host = CarryHost::new();
        let mut saved = |args: &[Value]| with_borrowed_host(&mut host, || dispatch(SAVE, args));
        assert!(saved(&[text("k"), Value::I32(5)]).is_ok());
        assert!(saved(&[text("k"), Value::Bool(true)]).is_ok());
        assert!(saved(&[text("k"), Value::F32(1.5)]).is_ok());
        assert!(saved(&[text("k"), text("你好")]).is_ok());

        let oversized = Value::Str(StrHandle::detached(
            vec![b'x'; MAX_TEXT_BYTES + 1].into_boxed_slice(),
        ));
        assert_eq!(
            saved(&[text("wide"), oversized]).unwrap_err(),
            HostError::Resource
        );
        assert_eq!(
            host.log(),
            vec![
                "save k Int(5)",
                "save k Bool(true)",
                "save k Float(1.5)",
                "save k Text(\"你好\")",
            ],
            "the over-budget save never reached the host"
        );
    }

    /// The default `save` and `load` refuse by name, for every state builtin.
    #[test]
    fn the_default_state_methods_refuse_by_name() {
        let mut host = PlainHost;
        let mut call =
            |args: &[Value]| with_borrowed_host(&mut host, || dispatch(SAVE, args)).unwrap_err();
        assert_eq!(
            call(&[text("k"), Value::I32(1)]),
            HostError::Io(NO_STATE_CARRY.into())
        );
        for (symbol, args) in [
            (LOAD, vec![text("k")]),
            (LOAD_INT, vec![text("k")]),
            (LOAD_TEXT, vec![text("k")]),
            (LOAD_BOOL, vec![text("k")]),
            (LOAD_FLOAT, vec![text("k")]),
        ] {
            let refused = with_borrowed_host(&mut host, || dispatch(symbol, &args)).unwrap_err();
            assert_eq!(refused, HostError::Io(NO_STATE_CARRY.into()), "{symbol}");
        }
    }

    /// The typed loads take their scalar off the parsed value — a whole
    /// number still reads as a float — and refuse another shape by name.
    #[test]
    fn typed_loads_take_their_scalar_and_refuse_another_shape() {
        let mut host = CarryHost::stored(&[
            ("n", "5"),
            ("neg", "-2"),
            ("f", "1.5"),
            ("whole", "2"),
            ("s", "\"你好\""),
            ("b", "true"),
            ("rows", "[{\"name\":\"a.txt\"}]"),
        ]);
        let mut load = |symbol: &str, key: &str| {
            with_borrowed_host(&mut host, || dispatch(symbol, &[text(key)])).unwrap()
        };
        assert!(matches!(
            load(LOAD_INT, "n"),
            ShellOutcome::Value(Value::I32(5))
        ));
        assert!(matches!(
            load(LOAD_INT, "neg"),
            ShellOutcome::Value(Value::I32(-2))
        ));
        assert!(matches!(load(LOAD_FLOAT, "f"), ShellOutcome::Value(Value::F32(f)) if f == 1.5));
        assert!(
            matches!(load(LOAD_FLOAT, "whole"), ShellOutcome::Value(Value::F32(f)) if f == 2.0)
        );
        assert!(matches!(
            load(LOAD_BOOL, "b"),
            ShellOutcome::Value(Value::Bool(true))
        ));
        match load(LOAD_TEXT, "s") {
            ShellOutcome::Value(Value::Str(handle)) => {
                assert_eq!(handle.bytes(), "你好".as_bytes());
            }
            other => panic!("expected an owned text, got {other:?}"),
        }
        assert!(matches!(
            load(LOAD, "rows"),
            ShellOutcome::Value(Value::Dyn(_))
        ));

        let mut refused = |symbol: &str, key: &str, shape: &str| {
            let refused =
                with_borrowed_host(&mut host, || dispatch(symbol, &[text(key)])).unwrap_err();
            assert_eq!(
                refused,
                HostError::Io(format!("{symbol}: state for `{key}` is not {shape}")),
                "{symbol} {key}"
            );
        };
        refused(LOAD_INT, "f", "an integer");
        refused(LOAD_INT, "rows", "an integer");
        refused(LOAD_TEXT, "n", "text");
        refused(LOAD_BOOL, "n", "a bool");
        refused(LOAD_FLOAT, "s", "a number");
    }

    /// State that is not JSON is a named failure carrying the symbol and
    /// the key; over the text budget it is a resource denial.
    #[test]
    fn state_that_is_not_json_is_a_named_failure() {
        for stored in ["", "  ", "not json"] {
            let mut host = CarryHost::stored(&[("k", stored)]);
            let refused =
                with_borrowed_host(&mut host, || dispatch(LOAD, &[text("k")])).unwrap_err();
            match refused {
                HostError::Io(message) => assert!(
                    message.starts_with(&format!("{LOAD}: state for `k` is not valid JSON: ")),
                    "{message}"
                ),
                other => panic!("expected a named failure, got {other:?}"),
            }
        }
        let mut host = CarryHost::stored(&[("wide", &"x".repeat(MAX_TEXT_BYTES + 1))]);
        let refused =
            with_borrowed_host(&mut host, || dispatch(LOAD, &[text("wide")])).unwrap_err();
        assert_eq!(refused, HostError::Resource);

        let mut host = CarryHost::new();
        let refused =
            with_borrowed_host(&mut host, || dispatch(LOAD_INT, &[text("nope")])).unwrap_err();
        assert_eq!(refused, HostError::Io("nothing saved under `nope`".into()));
    }

    /// A host that reaches for the carry table again from inside `save`.
    struct ReenteringSaveHost {
        nested: Cell<Option<Result<Result<String, HostError>, HostError>>>,
    }

    impl ShellHostProvider for ReenteringSaveHost {
        fn run(&mut self, _cmd: &str) -> Result<ShellRun, HostError> {
            Ok(ShellRun {
                status: 0,
                stdout: Vec::new(),
                stderr: Vec::new(),
            })
        }

        fn last_status(&mut self) -> i32 {
            0
        }

        fn export(&mut self, _key: &str, _value: &str) -> Result<(), HostError> {
            Ok(())
        }

        fn save(&mut self, _key: &str, _value: StateValue) -> Result<(), HostError> {
            let nested = call_host(LOAD, |host| host.load("inner"));
            self.nested.set(Some(nested));
            Ok(())
        }
    }

    /// The reentry guard covers the state builtins: a `load` started from
    /// inside `save` is refused by name and the outer `save` completes.
    #[test]
    fn a_state_load_from_inside_a_save_is_refused_by_name() {
        let mut host = ReenteringSaveHost {
            nested: Cell::new(None),
        };
        let outer =
            with_borrowed_host(&mut host, || dispatch(SAVE, &[text("k"), Value::I32(1)])).unwrap();
        assert!(matches!(outer, ShellOutcome::Value(Value::I32(0))));
        assert_eq!(
            host.nested.take(),
            Some(Err(HostError::Io(format!(
                "host.reentry: reentrant shell host call for `{LOAD}`"
            ))))
        );
        assert!(!inside_host_call(), "cleared after the outer call");
    }

    /// A number past the range of `float` is refused by name — never handed
    /// over as an infinity.
    #[test]
    fn a_float_read_past_the_float_range_is_refused_by_name() {
        let mut host = CarryHost::stored(&[
            ("huge", "1e39"),
            ("negative", "-1e39"),
            ("edge", "3.4028235e38"),
        ]);
        for key in ["huge", "negative"] {
            let refused =
                with_borrowed_host(&mut host, || dispatch(LOAD_FLOAT, &[text(key)])).unwrap_err();
            assert_eq!(
                refused,
                HostError::Io(format!(
                    "{LOAD_FLOAT}: state for `{key}` is not a finite number"
                )),
                "{key}"
            );
        }
        // The largest finite `float` still reads.
        let edge = with_borrowed_host(&mut host, || dispatch(LOAD_FLOAT, &[text("edge")])).unwrap();
        assert!(matches!(edge, ShellOutcome::Value(Value::F32(f)) if f.is_finite()));
    }

    /// The JSON path of a save is under the text budget too (the check after
    /// serialization, which no other unit reaches with a container).
    #[test]
    fn a_serialization_over_the_text_budget_is_a_resource_denial() {
        let at_limit = Value::Str(StrHandle::detached(
            vec![b'x'; MAX_TEXT_BYTES - 2].into_boxed_slice(),
        ));
        let json = stringify(&at_limit, SAVE).expect("the quotes make it exactly 1 MiB");
        assert_eq!(json.len(), MAX_TEXT_BYTES);
        let over = Value::Str(StrHandle::detached(
            vec![b'x'; MAX_TEXT_BYTES - 1].into_boxed_slice(),
        ));
        assert_eq!(stringify(&over, SAVE).unwrap_err(), HostError::Resource);
    }

    /// The save's JSON check sees a non-finite number by its spelling, only
    /// outside string literals — the json primitive writes `NaN`, `inf` and
    /// `-inf` where a number should be, and nothing else produces them.
    #[test]
    fn a_non_finite_number_is_found_only_outside_strings() {
        for json in ["[NaN]", "{\"x\":inf}", "[-inf, 1]", "{\"a\":[{\"b\":NaN}]}"] {
            assert!(holds_not_finite_number(json), "{json}");
        }
        for json in [
            "[1, 2.5, -3]",
            "\"NaN\"",
            "[\"NaN\", \"inf\", \"-inf\"]",
            "{\"k\": \"a\\\"inf\", \"v\": \"x\\\\-infy\"}",
            "{\"NaN\": 1}",
        ] {
            assert!(!holds_not_finite_number(json), "{json}");
        }
    }

    /// A host whose `save` and `load` panic.
    struct PanickingStateHost;

    impl ShellHostProvider for PanickingStateHost {
        fn run(&mut self, _cmd: &str) -> Result<ShellRun, HostError> {
            Ok(ShellRun {
                status: 0,
                stdout: Vec::new(),
                stderr: Vec::new(),
            })
        }

        fn last_status(&mut self) -> i32 {
            0
        }

        fn export(&mut self, _key: &str, _value: &str) -> Result<(), HostError> {
            Ok(())
        }

        fn save(&mut self, _key: &str, _value: StateValue) -> Result<(), HostError> {
            panic!("save panicked")
        }

        fn load(&mut self, _key: &str) -> Result<String, HostError> {
            panic!("load panicked")
        }
    }

    /// A state callback that panics leaves nothing behind, like a shell
    /// callback that does: the in-flight flag and the attachment are gone
    /// when the closure unwinds, and the thread's next dispatch works.
    #[test]
    fn a_panicking_state_callback_leaves_no_flag_or_attachment_behind() {
        let mut host = PanickingStateHost;
        for args in [vec![text("k"), Value::I32(1)], vec![text("k")]] {
            let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let _ = with_borrowed_host(&mut host, || {
                    if args.len() == 2 {
                        dispatch(SAVE, &args)
                    } else {
                        dispatch(LOAD, &args)
                    }
                });
            }));
            assert!(unwound.is_err(), "the panic propagates to the caller");
            assert!(!inside_host_call(), "the in-flight flag is reset");
            assert!(!attached(), "the attachment ended with the call");
        }
        let mut host = CarryHost::stored(&[("n", "5")]);
        let read = with_borrowed_host(&mut host, || dispatch(LOAD_INT, &[text("n")])).unwrap();
        assert!(matches!(read, ShellOutcome::Value(Value::I32(5))));
    }
}
