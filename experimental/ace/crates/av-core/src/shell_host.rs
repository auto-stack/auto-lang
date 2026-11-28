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
//! `ExecOutcome::Error { message }`.
//!
//! The provider is attached per run through a thread-local scope
//! ([`attach`]): the executor is single-threaded and synchronous, and this
//! keeps the host reachable from every run entry without threading a new
//! parameter through each of them. The scope restores the previous
//! attachment on drop, so a nested run inside a host callback cannot leak.

use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use crate::contract::{StrHandle, StrViewSrc, Value};
use crate::host::{AdmissionError, HostError};
use crate::mir::{MirHostImport, MirModule, MirType};

pub const CATEGORY: &str = "shell.host/1";
pub const CAPABILITY: &str = "shell.host/1";
/// Per-call byte budget recorded on the import (the json primitive tuple).
pub const MAX_CALL_BYTES: usize = 65_536;
/// Text budget per call for the captured streams (the json primitive's).
pub const MAX_TEXT_BYTES: usize = 1 << 20;

pub const SYSTEM: &str = "auto.shell.system.v1";
pub const QUERY: &str = "auto.shell.query.v1";
pub const RUN: &str = "auto.shell.run.v1";
pub const STATUS: &str = "auto.shell.status.v1";
pub const EXPORT: &str = "auto.shell.export.v1";
pub const EXIT: &str = "auto.shell.exit.v1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Param {
    Text,
    I32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ret {
    Str,
    Dyn,
    I32,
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

const SPECS: &[ShellSpec] = &[
    ShellSpec { symbol: SYSTEM, params: P_TEXT, result: Ret::Str },
    ShellSpec { symbol: QUERY, params: P_TEXT, result: Ret::Dyn },
    ShellSpec { symbol: RUN, params: P_TEXT, result: Ret::I32 },
    ShellSpec { symbol: STATUS, params: P_EMPTY, result: Ret::I32 },
    ShellSpec { symbol: EXPORT, params: P_2TEXT, result: Ret::I32 },
    ShellSpec { symbol: EXIT, params: P_I32, result: Ret::Unit },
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
            }
        });
        let result_ty = module.types.get(sig.result as usize);
        let result_ok = match spec.result {
            Ret::Str => result_ty == Some(&MirType::Str),
            Ret::Dyn => result_ty == Some(&MirType::Dyn),
            // `exit` declares Unit at the source level; its import signature
            // records I32, the convention every Unit-returning host builtin
            // keeps (the call site's statement slot is an I32).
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
            message: format!("shell host signature/capability mismatch for `{}`", h.symbol),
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

/// The embedding host's shell operations behind `shell.host/1`. Every method
/// runs synchronously on the executor's thread; a refusal is `HostError::Io`
/// with the host's own diagnostic text.
pub trait ShellHostProvider: Send {
    /// Run `cmd` through the host shell and capture its output. A non-zero
    /// exit status is a normal result, not an error.
    fn run(&mut self, cmd: &str) -> Result<ShellRun, HostError>;
    /// The exit status of the most recent `run`.
    fn last_status(&mut self) -> i32;
    /// Export an environment variable.
    fn export(&mut self, key: &str, value: &str) -> Result<(), HostError>;
}

type SharedHost = Arc<Mutex<dyn ShellHostProvider>>;

thread_local! {
    static ATTACHED: RefCell<Option<SharedHost>> = RefCell::new(None);
}

/// Restores the previous attachment on drop.
pub struct ShellHostScope(Option<SharedHost>);

impl Drop for ShellHostScope {
    fn drop(&mut self) {
        ATTACHED.with(|slot| *slot.borrow_mut() = self.0.take());
    }
}

/// Attach (or detach, with `None`) a host for the runs started on this
/// thread while the returned scope is alive.
pub fn attach(host: Option<SharedHost>) -> ShellHostScope {
    let previous = ATTACHED.with(|slot| std::mem::replace(&mut *slot.borrow_mut(), host));
    ShellHostScope(previous)
}

/// Whether a host is attached on this thread right now.
pub fn attached() -> bool {
    ATTACHED.with(|slot| slot.borrow().is_some()) || borrowed_ptr().is_some()
}

thread_local! {
    /// A host borrowed for the runs started on this thread while its
    /// [`BorrowedHostScope`] is alive (the in-process form; it shadows the
    /// shared attachment for the scope's duration).
    static BORROWED: std::cell::Cell<Option<*mut dyn ShellHostProvider>> =
        const { std::cell::Cell::new(None) };
}

fn borrowed_ptr() -> Option<*mut dyn ShellHostProvider> {
    BORROWED.with(std::cell::Cell::get)
}

/// Restores the previous borrowed host on drop. It carries the borrow, so the
/// host cannot be used after the borrow ends.
pub struct BorrowedHostScope<'a> {
    previous: Option<*mut dyn ShellHostProvider>,
    borrow: std::marker::PhantomData<&'a mut dyn ShellHostProvider>,
}

/// Lend a host to the runs started on this thread while the returned scope is
/// alive. The host is only called on this thread, from inside those runs.
pub fn attach_borrowed(host: &mut dyn ShellHostProvider) -> BorrowedHostScope<'_> {
    // The attachment slot is `'static`, but the pointer is only ever read
    // back while the returned scope — which holds the borrow — is alive.
    let pointer: *mut dyn ShellHostProvider =
        unsafe { std::mem::transmute(host as *mut dyn ShellHostProvider) };
    let previous = BORROWED.with(|slot| slot.replace(Some(pointer)));
    BorrowedHostScope { previous, borrow: std::marker::PhantomData }
}

impl Drop for BorrowedHostScope<'_> {
    fn drop(&mut self) {
        BORROWED.with(|slot| slot.set(self.previous));
    }
}

thread_local! {
    /// True while a shell host call is in flight on this thread.
    static IN_HOST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a shell host call is in flight on this thread — a run started
/// from inside a host callback sees this and can refuse by name before it
/// starts.
pub fn inside_host_call() -> bool {
    IN_HOST.with(std::cell::Cell::get)
}

/// Call the attached host for `symbol`. Reentry is refused by name: a run
/// started from inside a shell host callback cannot reach the host again,
/// so a late callback cannot recurse into the shell.
fn with_host<R>(symbol: &str, call: impl FnOnce(&mut dyn ShellHostProvider) -> R) -> Result<R, HostError> {
    if IN_HOST.with(std::cell::Cell::get) {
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
        // SAFETY: set by `attach_borrowed`, whose scope keeps the borrow
        // alive and restores the previous pointer before the borrow ends.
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
pub enum ShellOutcome {
    /// A guest value for the call's destination slot.
    Value(Value),
    /// The script asked to terminate: the requested exit code.
    Exit(i32),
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

/// `system()` returns stdout without its trailing line terminators — the
/// contract auto-shell's AutoVM `system()` already keeps.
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

fn run_arg(symbol: &str, args: &[Value]) -> Result<ShellRun, HostError> {
    let cmd = text_str(args.first().ok_or_else(|| HostError::Io("missing command".into()))?, symbol)?
        .into_owned();
    with_host(symbol, |host| host.run(&cmd))?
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
            let run = run_arg(symbol, args)?;
            let text = stream_text(&run.stdout, symbol, "stdout")?;
            Ok(ShellOutcome::Value(owned_str(
                String::from_utf8_lossy(trim_trailing_newlines(text.as_bytes())).into_owned(),
            )))
        }
        QUERY => {
            let run = run_arg(symbol, args)?;
            let text = stream_text(&run.stdout, symbol, "stdout")?;
            // The host reports records as a JSON array; an empty query is an
            // empty list. The json primitive's parser does the conversion, so
            // records are the same Dyn the AGE lane already indexes.
            let json = if text.trim().is_empty() { "[]" } else { text.as_str() };
            let value = crate::json_value::dispatch(
                "auto.json.parse.v1",
                &[owned_str(json.to_string())],
            )
            .map_err(|error| match error {
                HostError::Resource => HostError::Io(format!(
                    "{symbol}: records exceed the json value budget"
                )),
                other => other,
            })?;
            Ok(ShellOutcome::Value(value))
        }
        RUN => {
            let run = run_arg(symbol, args)?;
            stream_text(&run.stdout, symbol, "stdout")?;
            stream_text(&run.stderr, symbol, "stderr")?;
            Ok(ShellOutcome::Value(Value::I32(run.status)))
        }
        STATUS => Ok(ShellOutcome::Value(Value::I32(with_host(symbol, |host| host.last_status())?))),
        EXPORT => {
            let key = text_str(&args[0], symbol)?.into_owned();
            let value = text_str(&args[1], symbol)?.into_owned();
            with_host(symbol, |host| host.export(&key, &value))??;
            Ok(ShellOutcome::Value(Value::I32(0)))
        }
        _ => Err(HostError::Io(format!("shell.host: unknown symbol `{symbol}`"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host that reaches for the shell again from inside its own callback,
    /// which is what a run started by a host that bypasses the public bridge
    /// would do. It counts its runs and keeps the nested call's result.
    struct ReenteringHost {
        runs: std::cell::Cell<u32>,
        nested: std::cell::RefCell<Option<Result<Result<(), HostError>, HostError>>>,
    }

    impl ShellHostProvider for ReenteringHost {
        fn run(&mut self, _cmd: &str) -> Result<ShellRun, HostError> {
            self.runs.set(self.runs.get() + 1);
            let nested = with_host(SYSTEM, |host| host.run("echo inner").map(|_| ()));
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
            runs: std::cell::Cell::new(0),
            nested: std::cell::RefCell::new(None),
        };
        let scope = attach_borrowed(&mut host);
        assert!(!inside_host_call(), "idle before the first call");

        let outer = dispatch(SYSTEM, &[owned_str("echo outer".into())]);

        assert!(
            matches!(outer, Ok(ShellOutcome::Value(Value::Str(_)))),
            "the outer call is unaffected"
        );
        assert!(!inside_host_call(), "cleared after the outer call");
        drop(scope);
        assert_eq!(host.runs.get(), 1, "the host ran exactly once");
        assert_eq!(
            *host.nested.borrow(),
            Some(Err(HostError::Io(format!(
                "host.reentry: reentrant shell host call for `{SYSTEM}`"
            ))))
        );
    }
}
