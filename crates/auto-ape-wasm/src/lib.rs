use ace_av_core::abc::decode_abc_limited;
use ace_av_core::abc_verify::{verify_abc, LoadedModule};
use ace_av_core::av::{execute_entry_text, CancelFlag, ExecLimits};
use ace_av_core::contract::{
    ExecOutcome, Value, ABC_PROFILE_CLOSURES, MIR_CLOSURES_SCHEMA, TEXT_I32_LIST_ENTRY_CAPABILITY,
};
use ace_av_core::mir::{MirType, OwnerScope};
use serde::Serialize;
use std::cell::RefCell;
use std::slice;
use std::time::Duration;

pub const MAX_DOCUMENT_BYTES: usize = 128 * 1024;
pub const MAX_TOKENS: usize = 4096;
pub const BYTECODE_LIMIT: usize = 256 * 1024;
pub const MAX_STEPS: u64 = 250_000;
pub const MAX_FRAMES: usize = 32;
pub const MAX_SLOT_BYTES: usize = 1024 * 1024;
pub const MAX_WALL_MS: u64 = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WasmToken {
    pub start: usize,
    pub end: usize,
    pub category: &'static str,
}

#[derive(Debug, Serialize)]
struct WasmReply {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    tokens: Option<Vec<WasmToken>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn category_name(code: i32) -> Option<&'static str> {
    match code {
        1 => Some("keyword"),
        2 => Some("constant"),
        3 => Some("number"),
        4 => Some("string"),
        5 => Some("comment"),
        _ => None,
    }
}

pub fn load_abc_module(bytes: &[u8]) -> Result<LoadedModule, String> {
    let decoded = decode_abc_limited(bytes, BYTECODE_LIMIT).map_err(|e| format!("ape.code: {}", e.code()))?;
    let module = &decoded.module;
    if decoded.profile != ABC_PROFILE_CLOSURES
        || module.is_unit
        || !module.host_imports.is_empty()
        || !module.imports.is_empty()
        || !module.globals.is_empty()
        || !module.init.is_empty()
        || !module
            .capabilities
            .iter()
            .any(|cap| cap == TEXT_I32_LIST_ENTRY_CAPABILITY)
    {
        return Err("ape.code: unsupported profile, host import or module state".into());
    }
    let Some(function) = module.funcs.get(module.entry as usize) else {
        return Err("ape.code: entry missing".into());
    };
    let Some(signature) = module.sig_of(function.sig) else {
        return Err("ape.code: entry signature missing".into());
    };
    let signature_ok = match signature.params.as_slice() {
        [text] if module.types.get(*text as usize) == Some(&MirType::StrView) => {
            match module.types.get(signature.result as usize) {
                Some(MirType::List(element)) => {
                    module.types.get(element.elem as usize) == Some(&MirType::I32)
                }
                _ => false,
            }
        }
        _ => false,
    };
    if function.name != "d_main" || !module.has_text_entry_capability() || !signature_ok {
        return Err("ape.code: expected main(input str) []int".into());
    }
    let owner = OwnerScope {
        schema: MIR_CLOSURES_SCHEMA.into(),
        module: "packages".into(),
    };
    verify_abc(decoded, &owner).map_err(|err| format!("ape.code: {err:?}"))
}

pub fn run_abc_syntax(abc_bytes: &[u8], text: &str) -> Result<Vec<WasmToken>, String> {
    if text.len() > MAX_DOCUMENT_BYTES {
        return Err("ape.budget: document bytes".into());
    }
    let loaded = load_abc_module(abc_bytes)?;
    let limits = ExecLimits {
        max_steps: MAX_STEPS,
        max_frames: MAX_FRAMES,
        max_slot_bytes: MAX_SLOT_BYTES,
        max_trace_bytes: 0,
        wall: Duration::from_millis(MAX_WALL_MS),
        ..ExecLimits::default()
    };
    let cancel = CancelFlag::new(false);
    let (outcome, _) = execute_entry_text(&loaded, &limits, &cancel, &[text.as_bytes()]);
    match outcome {
        ExecOutcome::Success {
            value: Value::List(list),
            ..
        } => {
            let list = list.rc.borrow();
            let ints = list
                .elems
                .iter()
                .map(|v| match v {
                    Value::I32(n) => Ok(*n),
                    _ => Err("ape.result: non-integer list element".to_string()),
                })
                .collect::<Result<Vec<_>, _>>()?;
            if ints.len() % 3 != 0 || ints.len() / 3 > MAX_TOKENS {
                return Err("ape.result: invalid token tuple count".into());
            }
            let mut tokens = Vec::with_capacity(ints.len() / 3);
            let mut prev_end = 0usize;
            for chunk in ints.chunks_exact(3) {
                let Ok(start) = usize::try_from(chunk[0]) else {
                    return Err("ape.result: negative start".into());
                };
                let Ok(end) = usize::try_from(chunk[1]) else {
                    return Err("ape.result: negative end".into());
                };
                let Some(category) = category_name(chunk[2]) else {
                    return Err("ape.result: unknown category".into());
                };
                if start >= end
                    || end > text.len()
                    || start < prev_end
                    || !text.is_char_boundary(start)
                    || !text.is_char_boundary(end)
                {
                    return Err("ape.result: invalid token range".into());
                }
                prev_end = end;
                tokens.push(WasmToken {
                    start,
                    end,
                    category,
                });
            }
            Ok(tokens)
        }
        ExecOutcome::Cancelled => Err("ape.cancelled".into()),
        ExecOutcome::Resource { .. } => Err("ape.budget: AV execution".into()),
        other => Err(format!("ape.code: {other:?}")),
    }
}

pub fn run_abc_syntax_json(abc_bytes: &[u8], text: &str) -> String {
    let reply = match run_abc_syntax(abc_bytes, text) {
        Ok(tokens) => WasmReply {
            ok: true,
            tokens: Some(tokens),
            error: None,
        },
        Err(err) => WasmReply {
            ok: false,
            tokens: None,
            error: Some(err),
        },
    };
    serde_json::to_string(&reply).unwrap_or_else(|e| format!("{{\"ok\":false,\"error\":\"{e}\"}}"))
}

thread_local! {
    static LAST_RESULT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[no_mangle]
pub extern "C" fn ape_alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

#[no_mangle]
pub unsafe extern "C" fn ape_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(Vec::from_raw_parts(ptr, 0, len));
    }
}

/// Executes an ABC `editor.syntax/v1` module in WASM linear memory and returns
/// `(ptr << 32) | len` pointing to the UTF-8 JSON `WasmReply`.
#[no_mangle]
pub unsafe extern "C" fn ape_run_abc_syntax(
    abc_ptr: *const u8,
    abc_len: usize,
    text_ptr: *const u8,
    text_len: usize,
) -> u64 {
    let abc = if abc_ptr.is_null() || abc_len == 0 {
        &[]
    } else {
        slice::from_raw_parts(abc_ptr, abc_len)
    };
    let text_bytes = if text_ptr.is_null() || text_len == 0 {
        &[]
    } else {
        slice::from_raw_parts(text_ptr, text_len)
    };
    let json = match std::str::from_utf8(text_bytes) {
        Ok(text) => run_abc_syntax_json(abc, text),
        Err(_) => "{\"ok\":false,\"error\":\"ape.resource: invalid utf-8\"}".to_string(),
    };
    LAST_RESULT.with(|cell| {
        let mut slot = cell.borrow_mut();
        *slot = json.into_bytes();
        let ptr = slot.as_ptr() as u64;
        let len = slot.len() as u64;
        (ptr << 32) | len
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_malformed_abc_and_invalid_utf8_bounds() {
        assert!(load_abc_module(b"not-abc").is_err());
        let json = run_abc_syntax_json(b"not-abc", "hello");
        assert!(json.contains("\"ok\":false"));
    }
}
