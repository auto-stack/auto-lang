//! PLAN-1282 (Wave 10-C): Declarative CAP-driven stdlib profile solver
//! aligned with Design 46 (`Context / Profile / Capability`).

use std::collections::BTreeSet;

/// Five declarative stdlib assembly profiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CapProfile {
    Mcu,
    BareMetal,
    Wasm,
    Cli,
    Server,
}

impl CapProfile {
    /// Parse profile name or versioned profile id.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim() {
            "mcu" | "mcu-static@1" => Some(Self::Mcu),
            "bare-metal" | "bare-metal@1" => Some(Self::BareMetal),
            "wasm" | "wasm-sandbox@1" => Some(Self::Wasm),
            "cli" | "cli-tool@1" => Some(Self::Cli),
            "server" | "server@1" | "net-service" => Some(Self::Server),
            _ => None,
        }
    }

    /// Return the declarative constraint contract for this profile.
    pub fn spec(self) -> CapProfileSpec {
        let s = |xs: &[&str]| -> BTreeSet<String> { xs.iter().map(|x| (*x).to_string()).collect() };
        match self {
            Self::Mcu => CapProfileSpec {
                id: "mcu-static@1".into(),
                allowed_caps: s(&["core.scalar", "mcu.noalloc", "mcu.hal"]),
                forbidden_caps: s(&[
                    "pure.auto",
                    "io.fs",
                    "io.process",
                    "io.env",
                    "io.time",
                    "io.rand",
                    "io.tty",
                    "io.signal",
                    "io.net",
                    "io.netpoll",
                    "io.http",
                    "os.thread",
                    "os.atomic",
                    "os.dl",
                    "os.sysx",
                    "os.sqlite",
                ]),
                max_pe_bytes: Some(64 * 1024),
                allows_os_sys: false,
                allows_heap_growth: false,
            },
            Self::BareMetal => CapProfileSpec {
                id: "bare-metal@1".into(),
                allowed_caps: s(&["core.scalar", "mcu.noalloc", "mcu.hal", "pure.auto"]),
                forbidden_caps: s(&[
                    "io.fs",
                    "io.process",
                    "io.env",
                    "io.time",
                    "io.rand",
                    "io.tty",
                    "io.signal",
                    "io.net",
                    "io.netpoll",
                    "io.http",
                    "os.thread",
                    "os.atomic",
                    "os.dl",
                    "os.sysx",
                    "os.sqlite",
                ]),
                max_pe_bytes: Some(512 * 1024),
                allows_os_sys: false,
                allows_heap_growth: true,
            },
            Self::Wasm => CapProfileSpec {
                id: "wasm-sandbox@1".into(),
                allowed_caps: s(&["core.scalar", "mcu.noalloc", "mcu.hal", "pure.auto"]),
                forbidden_caps: s(&[
                    "io.fs",
                    "io.process",
                    "io.env",
                    "io.time",
                    "io.rand",
                    "io.tty",
                    "io.signal",
                    "io.net",
                    "io.netpoll",
                    "io.http",
                    "os.thread",
                    "os.atomic",
                    "os.dl",
                    "os.sysx",
                    "os.sqlite",
                ]),
                max_pe_bytes: None,
                allows_os_sys: false,
                allows_heap_growth: true,
            },
            Self::Cli => CapProfileSpec {
                id: "cli-tool@1".into(),
                allowed_caps: s(&[
                    "core.scalar",
                    "mcu.noalloc",
                    "mcu.hal",
                    "pure.auto",
                    "io.fs",
                    "io.process",
                    "io.env",
                    "io.time",
                    "io.rand",
                    "io.tty",
                    "os.sysx",
                ]),
                forbidden_caps: s(&["io.http", "io.net", "io.netpoll", "io.signal", "os.dl"]),
                max_pe_bytes: None,
                allows_os_sys: true,
                allows_heap_growth: true,
            },
            Self::Server => CapProfileSpec {
                id: "server@1".into(),
                allowed_caps: s(&[
                    "core.scalar",
                    "mcu.noalloc",
                    "mcu.hal",
                    "pure.auto",
                    "io.fs",
                    "io.process",
                    "io.env",
                    "io.time",
                    "io.rand",
                    "io.tty",
                    "io.signal",
                    "io.net",
                    "io.netpoll",
                    "io.http",
                    "os.thread",
                    "os.atomic",
                    "os.dl",
                    "os.sysx",
                    "os.sqlite",
                ]),
                forbidden_caps: BTreeSet::new(),
                max_pe_bytes: None,
                allows_os_sys: true,
                allows_heap_growth: true,
            },
        }
    }
}

/// Versioned constraint contract for a `CapProfile`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapProfileSpec {
    pub id: String,
    pub allowed_caps: BTreeSet<String>,
    pub forbidden_caps: BTreeSet<String>,
    pub max_pe_bytes: Option<usize>,
    pub allows_os_sys: bool,
    pub allows_heap_growth: bool,
}

/// Design 46 §2 constraint intersection: allowed = (A ∩ B) \ (forbid(A) ∪ forbid(B)),
/// forbidden = forbid(A) ∪ forbid(B), limits = tighter bound.
pub fn compose_profiles(a: &CapProfileSpec, b: &CapProfileSpec) -> CapProfileSpec {
    let mut forbidden: BTreeSet<String> = a.forbidden_caps.union(&b.forbidden_caps).cloned().collect();
    let allowed: BTreeSet<String> = a
        .allowed_caps
        .intersection(&b.allowed_caps)
        .filter(|c| !forbidden.contains(*c))
        .cloned()
        .collect();
    for c in &a.allowed_caps {
        if !allowed.contains(c) {
            forbidden.insert(c.clone());
        }
    }
    let max_pe_bytes = match (a.max_pe_bytes, b.max_pe_bytes) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    };
    CapProfileSpec {
        id: format!("{}+{}", a.id, b.id),
        allowed_caps: allowed,
        forbidden_caps: forbidden,
        max_pe_bytes,
        allows_os_sys: a.allows_os_sys && b.allows_os_sys,
        allows_heap_growth: a.allows_heap_growth && b.allows_heap_growth,
    }
}

/// Map a `std.<mod>` id to its capability atom.
pub fn module_required_cap(mod_id: &str) -> &'static str {
    match mod_id {
        "mcu" | "noalloc" | "crc" | "cobs" | "slip" | "bits" | "math" | "mathx" | "char"
        | "hash" | "bytes" | "memstorage" => "mcu.noalloc",
        "hal_specs" => "mcu.hal",
        "syscommon" | "sysplat_win" | "sysplat_lnx" | "sysplat_mac" | "path" | "file" | "fs"
        | "storage" | "zip" | "filedigest" | "gzipfile" | "buffer" => "io.fs",
        "io" | "bytestream" | "tty" => "io.tty",
        "env" => "io.env",
        "process" | "sysplat_win_proc" | "sysplat_lnx_proc" | "sysplat_mac_proc" => "io.process",
        "time" => "io.time",
        "rand" => "io.rand",
        "httpwire" | "httpfile" | "httpclient" | "httpserver" | "http" => "io.http",
        "sysplat_sig" | "signal" => "io.signal",
        "sysplat_netpoll" | "netpoll" => "io.netpoll",
        "sysplat_thread" | "thread" => "os.thread",
        "sysplat_atomic" | "atomic" => "os.atomic",
        "sysplat_netx" | "udp" | "ipc" | "dns" => "io.net",
        "sysplat_fsx" | "fsx" | "sysplat_info" | "info" => "os.sysx",
        "sysplat_dl" | "dl" => "os.dl",
        "sysplat_sqlite" | "sqlite" => "os.sqlite",
        _ => "pure.auto",
    }
}

fn module_opt_in_set(mod_id: &str) -> &'static str {
    match mod_id {
        "httpwire" | "httpfile" | "httpclient" | "httpserver" | "http" => "http",
        "sysplat_sig" | "signal" => "signal",
        "sysplat_netpoll" | "netpoll" => "netpoll",
        "sysplat_thread" | "sysplat_atomic" | "thread" | "atomic" => "thread",
        "sysplat_netx" | "udp" | "ipc" | "dns" => "netx",
        "sysplat_fsx" | "sysplat_info" | "fsx" | "info" => "sysx",
        "sysplat_dl" | "dl" => "dl",
        "sysplat_sqlite" | "sqlite" => "sqlite",
        "syscommon" | "sysplat_win" | "sysplat_lnx" | "sysplat_mac" | "sysplat_win_proc"
        | "sysplat_lnx_proc" | "sysplat_mac_proc" | "path" | "file" | "io" | "env" | "process"
        | "time" | "rand" | "storage" | "zip" | "fs" | "filedigest" | "gzipfile" | "buffer"
        | "bytestream" | "tty" => "sys",
        _ => "asm",
    }
}

/// Solved stdlib assembly plan for a `CapProfile`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapSolveOutcome {
    pub profile_id: String,
    pub requested_modules: Vec<String>,
    pub required_caps: Vec<String>,
    pub selected_sets: Vec<String>,
}

/// Fail-closed CAP violation diagnostic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapSolveError {
    pub code: &'static str,
    pub profile_id: String,
    pub module: String,
    pub required_cap: String,
    pub message: String,
}

fn extract_std_module_refs(app_files: &[(String, String)]) -> BTreeSet<String> {
    let mut mods = BTreeSet::new();
    for (_, src) in app_files {
        let mut rest = src.as_str();
        while let Some(idx) = rest.find("std.") {
            let after = &rest[idx + 4..];
            let mod_len = after
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                .count();
            if mod_len > 0 {
                mods.insert(after[..mod_len].to_string());
            }
            rest = &after[mod_len..];
        }
    }
    mods
}

/// Solve stdlib capabilities and opt-in assembly sets for a `CapProfile`, failing closed
/// with `cap.profile-forbidden` if any referenced `std.*` module exceeds the profile.
pub fn solve_stdlib_for_profile(
    profile: CapProfile,
    app_files: &[(String, String)],
) -> Result<CapSolveOutcome, CapSolveError> {
    let spec = profile.spec();
    let mods = extract_std_module_refs(app_files);
    let mut caps = BTreeSet::new();
    let mut sets = BTreeSet::new();
    sets.insert("asm".to_string());

    for m in &mods {
        let req = module_required_cap(m);
        if spec.forbidden_caps.contains(req) || !spec.allowed_caps.contains(req) {
            return Err(CapSolveError {
                code: "cap.profile-forbidden",
                profile_id: spec.id.clone(),
                module: format!("std.{m}"),
                required_cap: req.to_string(),
                message: format!(
                    "module `std.{m}` requires capability `{req}`, which is forbidden by profile `{}`",
                    spec.id
                ),
            });
        }
        caps.insert(req.to_string());
        sets.insert(module_opt_in_set(m).to_string());
    }

    Ok(CapSolveOutcome {
        profile_id: spec.id,
        requested_modules: mods.into_iter().collect(),
        required_caps: caps.into_iter().collect(),
        selected_sets: sets.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_profile_allows_and_forbids_cleanly() {
        let mcu_ok = solve_stdlib_for_profile(
            CapProfile::Mcu,
            &[("main.at".into(), "use std.mcu.mcu_mask_alloc\nuse std.crc.crc8_smbus\n".into())],
        )
        .expect("mcu allows std.mcu + std.crc");
        assert_eq!(mcu_ok.profile_id, "mcu-static@1");
        assert_eq!(mcu_ok.selected_sets, vec!["asm"]);

        let mcu_bad = solve_stdlib_for_profile(
            CapProfile::Mcu,
            &[("main.at".into(), "use std.yaml.yaml_parse\n".into())],
        )
        .expect_err("mcu forbids pure.auto std.yaml");
        assert_eq!(mcu_bad.code, "cap.profile-forbidden");
        assert_eq!(mcu_bad.required_cap, "pure.auto");

        let cli_bad = solve_stdlib_for_profile(
            CapProfile::Cli,
            &[("main.at".into(), "use std.httpserver.http_serve\n".into())],
        )
        .expect_err("cli forbids io.http");
        assert_eq!(cli_bad.code, "cap.profile-forbidden");
        assert_eq!(cli_bad.required_cap, "io.http");

        let srv_ok = solve_stdlib_for_profile(
            CapProfile::Server,
            &[(
                "main.at".into(),
                "use std.httpclient.http_get\nuse std.netpoll.POLL_READ\nuse std.thread.thread_spawn\n"
                    .into(),
            )],
        )
        .expect("server allows http + netpoll + thread");
        assert!(srv_ok.selected_sets.contains(&"http".to_string()));
        assert!(srv_ok.selected_sets.contains(&"netpoll".to_string()));
        assert!(srv_ok.selected_sets.contains(&"thread".to_string()));
    }

    #[test]
    fn cap_profile_composition_intersects_to_stricter_contract() {
        let composed = compose_profiles(&CapProfile::Server.spec(), &CapProfile::Mcu.spec());
        assert!(!composed.allows_os_sys);
        assert!(!composed.allows_heap_growth);
        assert_eq!(composed.max_pe_bytes, Some(64 * 1024));
        assert!(composed.forbidden_caps.contains("io.fs"));
        assert!(composed.forbidden_caps.contains("pure.auto"));
        assert!(composed.allowed_caps.contains("mcu.noalloc"));
    }
}
