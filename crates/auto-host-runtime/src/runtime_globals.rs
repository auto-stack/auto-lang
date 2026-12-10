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

pub fn repo_stdlib_root() -> crate::AutoResult<std::path::PathBuf> {
    use std::path::{Path, PathBuf};

    if let Ok(root) = std::env::var("AUTO_STDLIB_ROOT") {
        let root = PathBuf::from(root);
        return root
            .canonicalize()
            .and_then(|p| {
                if p.is_dir() {
                    Ok(p)
                } else {
                    Err(std::io::Error::new(
                        std::io::ErrorKind::NotADirectory,
                        "not a directory",
                    ))
                }
            })
            .map_err(|e| crate::AutoError::Msg(format!("invalid AUTO_STDLIB_ROOT: {e}")));
    }
    let selected = std::env::var_os("AUTO_DELIVERY_SOURCE_ROOT")
        .or_else(|| std::env::var_os("AUTO_LANG_ROOT"))
        .map(PathBuf::from)
        .or_else(|| {
            let package = PathBuf::from(std::env::var_os("AUTO_LANG_CRATE")?);
            package.parent()?.parent().map(Path::to_path_buf)
        })
        .or_else(|| {
            let exe = std::env::current_exe().ok()?;
            let parent = exe.parent()?;
            let sdk = parent.join("sdk");
            (sdk.exists() || parent.join("install-manifest.json").exists()).then_some(sdk)
        });
    if let Some(selected) = selected {
        let root = selected.join("stdlib/auto");
        if root.is_dir() {
            return Ok(root.canonicalize()?);
        }
        return Err(crate::AutoError::Msg(format!(
            "selected SDK stdlib missing: {}",
            root.display()
        )));
    }
    if let Ok(manifest_dir) = std::env::var("CARGO_MANIFEST_DIR") {
        let root = PathBuf::from(manifest_dir).join("../../stdlib/auto");
        if root.is_dir() {
            return Ok(root.canonicalize().unwrap_or(root));
        }
    }
    let cwd_rel = PathBuf::from("stdlib/auto");
    if cwd_rel.is_dir() {
        return Ok(cwd_rel.canonicalize().unwrap_or(cwd_rel));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let exe_rel = parent.join("stdlib/auto");
            if exe_rel.is_dir() {
                return Ok(exe_rel.canonicalize().unwrap_or(exe_rel));
            }
        }
    }
    if std::env::var_os("AUTO_STDLIB_NO_DEV_FALLBACK").is_none() {
        let bundled = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../stdlib/auto");
        if bundled.is_dir() {
            return Ok(bundled.canonicalize().unwrap_or(bundled));
        }
    }
    let installed = dirs::home_dir()
        .into_iter()
        .map(|home| home.join(".auto/libs/stdlib/auto"))
        .chain([
            PathBuf::from("/usr/local/lib/auto/stdlib/auto"),
            PathBuf::from("/usr/lib/auto/stdlib/auto"),
        ]);
    for root in installed {
        if root.is_dir() {
            return Ok(root.canonicalize()?);
        }
    }
    Err(crate::AutoError::Msg(
        "stdlib/auto not found (CARGO_MANIFEST_DIR or CWD)".to_string(),
    ))
}

fn module_path_candidates(rel: &str) -> Vec<String> {
    const MAX_VARIANTS: usize = 4;
    let mut out = vec![rel.to_string()];
    let segs: Vec<&str> = rel.split(std::path::MAIN_SEPARATOR).collect();
    let eligible: Vec<usize> = (0..segs.len()).filter(|&i| segs[i].contains('_')).collect();
    if eligible.is_empty() || eligible.len() > 16 {
        return out;
    }
    for mask in 1..(1usize << eligible.len()) {
        if out.len() > MAX_VARIANTS {
            break;
        }
        let cand: Vec<String> = segs
            .iter()
            .enumerate()
            .map(|(i, s)| match eligible.iter().position(|&e| e == i) {
                Some(bit) if mask & (1 << bit) != 0 => s.replace('_', "-"),
                _ => s.to_string(),
            })
            .collect();
        out.push(cand.join(std::path::MAIN_SEPARATOR_STR));
    }
    out
}

pub fn resolve_module_path(base_dir: &std::path::Path, module: &str) -> Option<std::path::PathBuf> {
    if module == "std.json" {
        let path = repo_stdlib_root().ok()?.join("std/json.at");
        return path.is_file().then_some(path);
    }
    if let Some(root) = external_back_root() {
        let mapped = if module == "back" {
            "api".to_string()
        } else if let Some(rest) = module.strip_prefix("back.") {
            rest.replace('.', std::path::MAIN_SEPARATOR_STR)
        } else {
            String::new()
        };
        if !mapped.is_empty() {
            for cand in module_path_candidates(&mapped) {
                let as_file = root.join(format!("{}.at", cand));
                if as_file.exists() {
                    return Some(as_file);
                }
                let as_mod = root.join(&cand).join("mod.at");
                if as_mod.exists() {
                    return Some(as_mod);
                }
            }
        }
    }
    let rel = module.replace('.', std::path::MAIN_SEPARATOR_STR);
    let probe = |dir: &std::path::Path| -> Option<std::path::PathBuf> {
        for cand in module_path_candidates(&rel) {
            let as_file = dir.join(format!("{}.at", cand));
            if as_file.exists() {
                return Some(as_file);
            }
            let as_mod = dir.join(&cand).join("mod.at");
            if as_mod.exists() {
                return Some(as_mod);
            }
        }
        None
    };
    if let Some(p) = probe(base_dir) {
        return Some(p);
    }
    if let Some(parent) = base_dir.parent() {
        if let Some(p) = probe(parent) {
            return Some(p);
        }
    }

    let (dep_name, _) = match module.find('.') {
        Some(dot) => (&module[..dot], &module[dot + 1..]),
        None => (module, ""),
    };
    let probe_pkg = |pkg_root: &std::path::Path| -> Option<std::path::PathBuf> {
        let (_, sub) = match module.find('.') {
            Some(dot) => (&module[..dot], &module[dot + 1..]),
            None => (module, ""),
        };
        if sub.is_empty() {
            let candidates = [
                pkg_root.join("src").join("front").join("app.at"),
                pkg_root.join("src").join("front").join("mod.at"),
                pkg_root.join("src").join("mod.at"),
                pkg_root.join("mod.at"),
                pkg_root.join(format!("{}.at", dep_name)),
            ];
            candidates.into_iter().find(|c| c.exists())
        } else {
            let sub_rel = sub.replace('.', std::path::MAIN_SEPARATOR_STR);
            for cand in module_path_candidates(&sub_rel) {
                let candidates = [
                    pkg_root.join("src").join("front").join(format!("{}.at", cand)),
                    pkg_root.join("src").join("front").join(&cand).join("mod.at"),
                    pkg_root.join("src").join("back").join(format!("{}.at", cand)),
                    pkg_root.join("src").join("back").join(&cand).join("mod.at"),
                    pkg_root.join("src").join(format!("{}.at", cand)),
                    pkg_root.join("src").join(&cand).join("mod.at"),
                    pkg_root.join("front").join(format!("{}.at", cand)),
                    pkg_root.join("front").join(&cand).join("mod.at"),
                    pkg_root.join(format!("{}.at", cand)),
                    pkg_root.join(&cand).join("mod.at"),
                ];
                if let Some(hit) = candidates.into_iter().find(|c| c.exists()) {
                    return Some(hit);
                }
            }
            None
        }
    };
    let mut curr_dir = Some(base_dir);
    for _ in 0..4 {
        let Some(d) = curr_dir else { break };
        let pac_content = std::fs::read_to_string(d.join("pac.at")).ok();
        let dep_declared = pac_content
            .as_deref()
            .is_some_and(|c| pac_declares_dep(c, dep_name));
        let member_entry = pac_content
            .as_deref()
            .and_then(|c| pac_workspace_member_dir(c, dep_name));

        if dep_declared {
            if let Some(pac) = &pac_content {
                if let Some(msg) = pac_dep_version_violation(pac, dep_name) {
                    eprintln!("error: {msg}");
                    return None;
                }
            }
        }

        let deps_candidate = d.join("deps");
        if deps_candidate.is_dir() {
            if dep_declared {
                if let Some(p) = probe_pkg(&deps_candidate.join(dep_name)) {
                    return Some(p);
                }
            } else if !dep_name.is_empty()
                && member_entry.is_none()
                && deps_candidate.join(dep_name).exists()
            {
                eprintln!(
                    "error: dependency '{}' is materialized at {} but not declared in pac.at — declare it (`dep \"{}\" {{ path: ... }}`) or add it to workspace members",
                    dep_name,
                    deps_candidate.display(),
                    dep_name
                );
            }
        }

        if let Some(entry) = &member_entry {
            let member_root = d.join(entry);
            if let Some(p) = probe_pkg(&member_root) {
                return Some(p);
            }
        }

        if let Some(content) = &pac_content {
            if let Some(pos) = content
                .find(&format!("dep \"{}\"", dep_name))
                .or_else(|| content.find(&format!("dep {}", dep_name)))
            {
                let slice = &content[pos..];
                if let Some(path_pos) = slice.find("path:") {
                    let path_slice = &slice[path_pos + 5..];
                    let path_line = path_slice
                        .lines()
                        .next()
                        .unwrap_or("")
                        .trim()
                        .trim_matches(|c| c == '"' || c == '\'');
                    if !path_line.is_empty() {
                        let local_dep_dir = d.join(path_line);
                        if local_dep_dir.is_dir() {
                            if let Some(p) = probe_pkg(&local_dep_dir) {
                                return Some(p);
                            }
                        }
                    }
                }
            }
        }
        curr_dir = d.parent();
    }

    None
}
