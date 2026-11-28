//! PLAN-1150: checked **Shell host** builtin catalog (`shell.host/1`).
//!
//! Single source of truth for source resolution, HIR intrinsic declarations
//! and AV MIR lowering/admission of the embedding host's shell callbacks
//! (auto-shell's `system()` / `shell_query()` family). Mirrors
//! `widget_host_ops.rs` (PLAN-120).
//!
//! Unlike the widget builtins, the catalog takes part in resolution only
//! when the embedder requested `shell.host/1`: the callees are bare,
//! ordinary-looking names (`system`, `export`, ...), so a script that never
//! asked for a shell host keeps resolving them its own way. A script's own
//! function of the same name always wins over the builtin.

use super::resolve::VT;

/// Capability key of the shell host builtins.
pub const SHELL_HOST_CAPABILITY: &str = "shell.host/1";

/// One checked shell host builtin.
#[derive(Clone, Copy, Debug)]
pub struct ShellHostOp {
    /// Source-level bare callee (`system`, `shell_query`, ...).
    pub callee: &'static str,
    /// Fixed host symbol (`auto.shell.<verb>.v1`).
    pub symbol: &'static str,
    pub params: &'static [VT],
    pub result: VT,
    pub capability: &'static str,
}

const P_EMPTY: &[VT] = &[];
const P_STR: &[VT] = &[VT::Str];
const P_2STR: &[VT] = &[VT::Str, VT::Str];
const P_I32: &[VT] = &[VT::I32];

/// Closed catalog of the shell host builtins.
pub const SHELL_HOST_OPS: &[ShellHostOp] = &[
    // Run a command and return its stdout without the trailing newline.
    ShellHostOp {
        callee: "system",
        symbol: "auto.shell.system.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: SHELL_HOST_CAPABILITY,
    },
    // Run a pipeline and return its records as a dynamic value (a JSON
    // array of objects): `rows[0].name` reads like it does on AutoVM.
    ShellHostOp {
        callee: "shell_query",
        symbol: "auto.shell.query.v1",
        params: P_STR,
        result: VT::Dyn,
        capability: SHELL_HOST_CAPABILITY,
    },
    // Run through the shell's own output path; the exit status comes back.
    ShellHostOp {
        callee: "shell_run",
        symbol: "auto.shell.run.v1",
        params: P_STR,
        result: VT::I32,
        capability: SHELL_HOST_CAPABILITY,
    },
    ShellHostOp {
        callee: "system_status",
        symbol: "auto.shell.status.v1",
        params: P_EMPTY,
        result: VT::I32,
        capability: SHELL_HOST_CAPABILITY,
    },
    ShellHostOp {
        callee: "export",
        symbol: "auto.shell.export.v1",
        params: P_2STR,
        result: VT::I32,
        capability: SHELL_HOST_CAPABILITY,
    },
    // End the evaluation with the requested exit code.
    ShellHostOp {
        callee: "exit",
        symbol: "auto.shell.exit.v1",
        params: P_I32,
        result: VT::Unit,
        capability: SHELL_HOST_CAPABILITY,
    },
];

pub fn is_callee(name: &str) -> bool {
    SHELL_HOST_OPS.iter().any(|op| op.callee == name)
}

/// Every shell builtin is a bare name.
pub fn is_bare_callee(name: &str) -> bool {
    !name.contains('.') && is_callee(name)
}

fn vt_admits(expected: VT, actual: VT) -> bool {
    // A text parameter takes both text values (borrowed and owned).
    match expected {
        VT::Str => matches!(actual, VT::Str | VT::StrOwned),
        other => other == actual,
    }
}

/// Pick the overload by full callee spelling plus argument `VT`s.
pub fn lookup_callee(name: &str, args: &[VT]) -> Option<&'static ShellHostOp> {
    SHELL_HOST_OPS.iter().find(|op| {
        op.callee == name
            && op.params.len() == args.len()
            && op
                .params
                .iter()
                .zip(args.iter())
                .all(|(p, a)| vt_admits(*p, *a))
    })
}

pub fn by_symbol(sym: &str) -> Option<&'static ShellHostOp> {
    SHELL_HOST_OPS.iter().find(|op| op.symbol == sym)
}

pub fn capability_of(sym: &str) -> Option<&'static str> {
    by_symbol(sym).map(|op| op.capability)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The catalog carries exactly the six shell builtins under fixed
    /// `auto.shell.<verb>.v1` symbols (the executor's table names the same).
    #[test]
    fn catalog_lists_six_fixed_symbols() {
        let symbols: Vec<&str> = SHELL_HOST_OPS.iter().map(|op| op.symbol).collect();
        assert_eq!(
            symbols,
            vec![
                "auto.shell.system.v1",
                "auto.shell.query.v1",
                "auto.shell.run.v1",
                "auto.shell.status.v1",
                "auto.shell.export.v1",
                "auto.shell.exit.v1",
            ]
        );
        assert!(SHELL_HOST_OPS
            .iter()
            .all(|op| op.capability == SHELL_HOST_CAPABILITY));
    }

    /// The bare names stay out of resolution when nothing asked for them:
    /// the catalog only answers its own names.
    #[test]
    fn bare_names_are_exactly_the_catalog() {
        for name in [
            "system",
            "shell_query",
            "shell_run",
            "system_status",
            "export",
            "exit",
        ] {
            assert!(is_bare_callee(name), "{name}");
        }
        for name in ["", "systemx", "File.read_text", "shell.system", "print"] {
            assert!(!is_bare_callee(name), "{name}");
        }
    }

    /// A text parameter admits both text values; arity and other types are exact.
    #[test]
    fn overload_selection_admits_both_text_values() {
        let system = SHELL_HOST_OPS[0].symbol;
        assert_eq!(lookup_callee("system", &[VT::Str]).unwrap().symbol, system);
        assert_eq!(
            lookup_callee("system", &[VT::StrOwned]).unwrap().symbol,
            system
        );
        assert!(lookup_callee("system", &[]).is_none());
        assert!(lookup_callee("system", &[VT::I32]).is_none());
        assert!(lookup_callee("exit", &[VT::I32]).is_some());
        assert!(lookup_callee("exit", &[VT::Str]).is_none());
    }
}
