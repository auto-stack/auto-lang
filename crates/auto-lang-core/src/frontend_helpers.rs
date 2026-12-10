//! Frontend parser/resolver helpers; neutral runtime globals re-exported from `auto-host-runtime` (PLAN-1319).

use crate::{ast, error, parser::Parser, AutoResult};
pub use auto_host_runtime::runtime_globals::*;
use std::cell::RefCell;
use std::rc::Rc;

pub fn parse(code: &str) -> AutoResult<ast::Code> {
    let _scope = Rc::new(RefCell::new(crate::scope_manager::ScopeManager::new()));
    let mut parser = Parser::from(code);
    parser.parse().map_err(|e| e.to_string().into())
}

/// Parse code and return proper `AutoError` (used by LSP for detailed diagnostics).
pub fn parse_preserve_error(code: &str) -> Result<ast::Code, error::AutoError> {
    let _scope = Rc::new(RefCell::new(crate::scope_manager::ScopeManager::new()));
    let mut parser = Parser::from(code);
    parser.parse()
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
        let path = crate::stdlib_assembly::loader::repo_stdlib_root()
            .ok()?
            .join("std/json.at");
        return path.is_file().then_some(path);
    }
    if let Some(root) = auto_host_runtime::external_back_root() {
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
