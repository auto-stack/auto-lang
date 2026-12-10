//! Neutral process globals, runtime handles, and `pac.at` text helpers
//! split out of `auto-lang-core::frontend_helpers` (PLAN-1319).

use std::cell::RefCell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

static GLOBAL_RT: OnceLock<Arc<tokio::runtime::Runtime>> = OnceLock::new();

pub fn get_global_runtime() -> Arc<tokio::runtime::Runtime> {
    GLOBAL_RT
        .get_or_init(|| {
            Arc::new(
                tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(1)
                    .enable_all()
                    .build()
                    .expect("Failed to create tokio runtime"),
            )
        })
        .clone()
}

/// Thread stack size for compiler/execution threads (`RUST_MIN_STACK` >= 4 MiB override, default 16 MiB).
pub fn compiler_thread_stack_size() -> usize {
    std::env::var("RUST_MIN_STACK")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n >= 4 * 1024 * 1024)
        .unwrap_or(16 * 1024 * 1024)
}

static ERROR_LIMIT: AtomicUsize = AtomicUsize::new(20);
static SCRIPT_ARGS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Set the CLI pass-through script args (consumed by `process.args()`).
pub fn set_script_args(args: Vec<String>) {
    match SCRIPT_ARGS.lock() {
        Ok(mut g) => *g = args,
        Err(poisoned) => {
            *poisoned.into_inner() = args;
        }
    }
}

/// Current CLI pass-through script args (empty = run without passthrough).
pub fn script_args() -> Vec<String> {
    match SCRIPT_ARGS.lock() {
        Ok(g) => g.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    }
}

/// Set the global error limit for parser error recovery (default 20).
pub fn set_error_limit(limit: usize) {
    ERROR_LIMIT.store(limit, Ordering::SeqCst);
}

/// Get the current global error limit.
pub fn get_error_limit() -> usize {
    ERROR_LIMIT.load(Ordering::SeqCst)
}

static EXTERNAL_BACK_ROOT: OnceLock<std::path::PathBuf> = OnceLock::new();

/// Set external backend root for `back.*` module resolution.
pub fn set_external_back_root(root: std::path::PathBuf) {
    let _ = EXTERNAL_BACK_ROOT.set(root);
}

pub fn external_back_root() -> Option<&'static std::path::PathBuf> {
    EXTERNAL_BACK_ROOT.get()
}

pub fn pac_declares_dep(content: &str, dep_name: &str) -> bool {
    for form in [format!("dep \"{}\"", dep_name), format!("dep {}", dep_name)] {
        if let Some(pos) = content.find(&form) {
            let after = content[pos + form.len()..].chars().next();
            let boundary = after.is_some_and(|c| !(c.is_alphanumeric() || c == '_' || c == '.'));
            if boundary {
                return true;
            }
        }
    }
    false
}

pub fn pac_workspace_member_dir(content: &str, dep_name: &str) -> Option<String> {
    let members_pos = content.find("members")?;
    let list_start = content[members_pos..].find('[')? + members_pos;
    let list_end = content.find(']').filter(|e| *e > list_start)?;
    let list = &content[list_start + 1..list_end];
    for entry in list.split(',') {
        let entry = entry.trim().trim_matches(|c| c == '"' || c == '\'');
        if entry.is_empty() {
            continue;
        }
        let last = entry.rsplit(['/']).next().unwrap_or(entry);
        if last == dep_name {
            return Some(entry.to_string());
        }
    }
    None
}

pub fn pac_dep_version_violation(content: &str, dep_name: &str) -> Option<String> {
    const VERSION_KEYS: [&str; 6] = ["version", "pin", "rev", "tag", "branch", "commit"];
    for form in [format!("dep \"{dep_name}\""), format!("dep {dep_name}")] {
        let Some(pos) = content.find(&form) else {
            continue;
        };
        let after = content[pos + form.len()..].chars().next();
        if !after.is_some_and(|c| !(c.is_alphanumeric() || c == '_' || c == '.')) {
            continue;
        }
        let Some(brace) = content[pos..].find('{') else {
            continue;
        };
        let brace = pos + brace;
        let Some(block_len) = content[brace..].find('}') else {
            continue;
        };
        let block = &content[brace..brace + block_len];
        for key in VERSION_KEYS {
            for prefix in [format!("{key}:"), format!("{key} =")] {
                let Some(kpos) = block.find(&prefix) else {
                    continue;
                };
                let before = block[..kpos].chars().last();
                if !before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    return Some(format!(
                        "pac.at dep `{dep_name}` declares `{key}` — the version plane is \
                         not enabled (single-source ruling: docs/specs/blueprint/contract.md \
                         Q5); declare `path` only, cross-repo alignment is carried by git"
                    ));
                }
            }
        }
    }
    None
}

pub fn find_project_root(from: &std::path::Path) -> Option<std::path::PathBuf> {
    let mut dir = from;
    loop {
        if dir.join("Cargo.toml").is_file() {
            return Some(dir.to_path_buf());
        }
        dir = dir.parent()?;
    }
}

static UI_HOST_INSTALL_HOOK: OnceLock<fn()> = OnceLock::new();

pub fn set_ui_host_install_hook(install: fn()) {
    let _ = UI_HOST_INSTALL_HOOK.set(install);
}

static EXTERNAL_IDENT_CHECKER: OnceLock<fn(&str) -> bool> = OnceLock::new();

pub fn set_external_ident_checker(check: fn(&str) -> bool) {
    let _ = EXTERNAL_IDENT_CHECKER.set(check);
}

pub fn external_ident_checker() -> Option<fn(&str) -> bool> {
    EXTERNAL_IDENT_CHECKER.get().copied()
}

pub struct UiCompatInstaller(pub fn());

pub fn install_ui_host_capabilities() {
    if let Some(install) = UI_HOST_INSTALL_HOOK.get() {
        install();
        return;
    }
    for installer in inventory::iter::<UiCompatInstaller> {
        (installer.0)();
    }
}

static I18N_LOOKUP_HOOK: OnceLock<fn(&str) -> Option<String>> = OnceLock::new();

pub fn set_i18n_lookup_hook(lookup: fn(&str) -> Option<String>) {
    let _ = I18N_LOOKUP_HOOK.set(lookup);
}

pub fn i18n_lookup(key: &str) -> Option<String> {
    I18N_LOOKUP_HOOK.get().and_then(|f| f(key))
}

pub fn store_name_snake(name: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = name.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                let prev = chars[i - 1];
                let next_lower = chars.get(i + 1).is_some_and(|n| n.is_ascii_lowercase());
                if prev.is_ascii_lowercase() || prev.is_ascii_digit() || next_lower {
                    out.push('_');
                }
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

thread_local! {
    pub static STORE_EXTRA_FILES: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    static USE_DIAGS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub fn drain_store_extra_files() -> Vec<(String, String)> {
    STORE_EXTRA_FILES.with(|cell| std::mem::take(&mut *cell.borrow_mut()))
}

pub fn use_diag(msg: String) {
    USE_DIAGS.with(|cell| cell.borrow_mut().push(msg.clone()));
    eprintln!("{}", msg);
}

pub fn take_use_diags() -> Vec<String> {
    USE_DIAGS.with(|cell| std::mem::take(&mut *cell.borrow_mut()))
}

/// Canonical list of AutoLang built-in function names (`libs::builtin::builtins` keys).
pub const BUILTIN_FN_NAMES: &[&str] = &[
    "as_slice",
    "cstr_as_ptr",
    "cstr_len",
    "cstr_new",
    "cstr_to_str",
    "file_read_all",
    "file_write_lines",
    "getpid",
    "May_empty",
    "May_error",
    "May_is_empty",
    "May_is_error",
    "May_is_value",
    "May_unwrap",
    "May_unwrap_error",
    "May_unwrap_error_or",
    "May_unwrap_or",
    "May_unwrap_or_null",
    "May_value",
    "Option_is_none",
    "Option_is_some",
    "Option_none",
    "Option_some",
    "Option_unwrap",
    "Option_unwrap_or",
    "Option_unwrap_or_null",
    "print",
    "Result_err",
    "Result_is_err",
    "Result_is_ok",
    "Result_ok",
    "Result_unwrap",
    "Result_unwrap_err",
    "Result_unwrap_err_or",
    "Result_unwrap_or",
    "slice_get",
    "slice_len",
    "str_append",
    "str_char_at",
    "str_compare",
    "str_contains",
    "str_ends_with",
    "str_eq_ignore_case",
    "str_find",
    "str_join",
    "str_len",
    "str_lines",
    "str_lower",
    "str_new",
    "str_repeat",
    "str_replace",
    "str_split",
    "str_starts_with",
    "str_sub",
    "str_trim",
    "str_trim_left",
    "str_trim_right",
    "str_upper",
    "str_words",
    "to_cstr",
];

/// PLAN-675: Strip `//` line comments and `/* */` block comments while preserving newlines and strings.
pub fn strip_line_block_comments(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let mut chars = code.chars().peekable();
    let mut in_str = false;
    let mut str_escape = false;
    while let Some(c) = chars.next() {
        if in_str {
            out.push(c);
            if str_escape {
                str_escape = false;
            } else if c == '\\' {
                str_escape = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                out.push(c);
            }
            '/' if chars.peek() == Some(&'/') => {
                chars.next();
                for n in chars.by_ref() {
                    if n == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                while let Some(n) = chars.next() {
                    if n == '*' && chars.peek() == Some(&'/') {
                        chars.next();
                        break;
                    }
                    if n == '\n' {
                        out.push('\n');
                    }
                }
            }
            _ => out.push(c),
        }
    }
    out
}
