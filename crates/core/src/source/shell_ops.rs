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
//!
//! PLAN-1157 adds the state-carry builtins: `state_save` hands a value to
//! the embedding host's carry table and the `state_load*` family reads it
//! back in a later run.

use super::resolve::VT;

/// Capability key of the shell host builtins.
pub const SHELL_HOST_CAPABILITY: &str = "shell.host/1";

/// Capability key of the explicit **script dialect** (PLAN-1182): the
/// source profile ordinary shell scripts are written in. A host that
/// compiles shell scripts requests it and gets the forms the legacy VM
/// accepts for them (starting with text-and-number concatenation); ordinary
/// Auto source keeps its static rules.
pub const SCRIPT_DIALECT_CAPABILITY: &str = "shell.script-dialect/1";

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
const P_KEY_VALUE: &[VT] = &[VT::Str, VT::Dyn];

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
    // PLAN-087: execute one foreground command and return its structured
    // CommandResult v1 object (`version`, `outcome`, `exit_code`, `stdout`,
    // `stderr`, `diagnostic`).
    ShellHostOp {
        callee: "shell_exec",
        symbol: "auto.shell.exec.v1",
        params: P_STR,
        result: VT::Dyn,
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
    // PLAN-1157: hand a value to the host's carry table. The value
    // parameter takes any argument type, packed at the call site (the json
    // primitive's rule), so a host-generated save never fails to resolve.
    ShellHostOp {
        callee: "state_save",
        symbol: "auto.shell.save.v1",
        params: P_KEY_VALUE,
        result: VT::Unit,
        capability: SHELL_HOST_CAPABILITY,
    },
    // Read a stored container back as the same `Dyn` as `shell_query`.
    ShellHostOp {
        callee: "state_load",
        symbol: "auto.shell.load.v1",
        params: P_STR,
        result: VT::Dyn,
        capability: SHELL_HOST_CAPABILITY,
    },
    // Read a stored scalar back with its static type: a dynamic scalar
    // cannot be printed, so plain `state_load` would not do.
    ShellHostOp {
        callee: "state_load_int",
        symbol: "auto.shell.load-int.v1",
        params: P_STR,
        result: VT::I32,
        capability: SHELL_HOST_CAPABILITY,
    },
    ShellHostOp {
        callee: "state_load_text",
        symbol: "auto.shell.load-text.v1",
        params: P_STR,
        result: VT::StrOwned,
        capability: SHELL_HOST_CAPABILITY,
    },
    ShellHostOp {
        callee: "state_load_bool",
        symbol: "auto.shell.load-bool.v1",
        params: P_STR,
        result: VT::Bool,
        capability: SHELL_HOST_CAPABILITY,
    },
    ShellHostOp {
        callee: "state_load_float",
        symbol: "auto.shell.load-float.v1",
        params: P_STR,
        result: VT::F32,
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
    // A text parameter takes both text values (borrowed and owned); a `Dyn`
    // parameter takes every value type, packed at the call site. `Unit` is
    // never a value type, so it is not packed either.
    match expected {
        VT::Str => matches!(actual, VT::Str | VT::StrOwned),
        VT::Dyn => actual != VT::Unit,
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

    /// The catalog carries exactly the twelve shell builtins under fixed
    /// `auto.shell.<verb>.v1` symbols (the executor's table names the same).
    #[test]
    fn catalog_lists_thirteen_fixed_symbols() {
        let symbols: Vec<&str> = SHELL_HOST_OPS.iter().map(|op| op.symbol).collect();
        assert_eq!(
            symbols,
            vec![
                "auto.shell.system.v1",
                "auto.shell.query.v1",
                "auto.shell.run.v1",
                "auto.shell.exec.v1",
                "auto.shell.status.v1",
                "auto.shell.export.v1",
                "auto.shell.exit.v1",
                "auto.shell.save.v1",
                "auto.shell.load.v1",
                "auto.shell.load-int.v1",
                "auto.shell.load-text.v1",
                "auto.shell.load-bool.v1",
                "auto.shell.load-float.v1",
            ]
        );
        assert!(SHELL_HOST_OPS
            .iter()
            .all(|op| op.capability == SHELL_HOST_CAPABILITY));
        for op in SHELL_HOST_OPS {
            assert_eq!(
                by_symbol(op.symbol).map(|found| found.callee),
                Some(op.callee),
                "{} has one entry",
                op.symbol
            );
        }
    }

    /// The bare names stay out of resolution when nothing asked for them:
    /// the catalog only answers its own names.
    #[test]
    fn bare_names_are_exactly_the_catalog() {
        for name in [
            "system",
            "shell_query",
            "shell_run",
            "shell_exec",
            "system_status",
            "export",
            "exit",
            "state_save",
            "state_load",
            "state_load_int",
            "state_load_text",
            "state_load_bool",
            "state_load_float",
        ] {
            assert!(is_bare_callee(name), "{name}");
        }
        for name in [
            "",
            "systemx",
            "File.read_text",
            "shell.system",
            "print",
            "state",
            "state_load_x",
        ] {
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

    /// `state_save`'s value parameter takes every value type (PLAN-1157):
    /// a host-generated save resolves for a scalar, a container and a
    /// dynamic value alike. The key is still text, and `Unit` is not a value.
    #[test]
    fn state_save_takes_any_value_type_under_a_text_key() {
        let save = "auto.shell.save.v1";
        for value in [
            VT::I32,
            VT::Bool,
            VT::F32,
            VT::F64,
            VT::Str,
            VT::StrOwned,
            VT::Char,
            VT::Dyn,
            VT::Nil,
            VT::List(3),
            VT::Rec(1),
        ] {
            assert_eq!(
                lookup_callee("state_save", &[VT::Str, value]).map(|op| op.symbol),
                Some(save),
                "{value:?}"
            );
        }
        assert!(lookup_callee("state_save", &[VT::Str, VT::Unit]).is_none());
        assert!(lookup_callee("state_save", &[VT::I32, VT::I32]).is_none());
        assert!(lookup_callee("state_save", &[VT::Str]).is_none());
        assert_eq!(
            lookup_callee("state_save", &[VT::Str, VT::I32])
                .unwrap()
                .result,
            VT::Unit
        );
    }

    /// The reads answer with their static types: `state_load` is the
    /// dynamic container, the four typed reads are scalars that `print` takes.
    #[test]
    fn state_loads_answer_with_their_static_types() {
        let expected = [
            ("state_load", "auto.shell.load.v1", VT::Dyn),
            ("state_load_int", "auto.shell.load-int.v1", VT::I32),
            ("state_load_text", "auto.shell.load-text.v1", VT::StrOwned),
            ("state_load_bool", "auto.shell.load-bool.v1", VT::Bool),
            ("state_load_float", "auto.shell.load-float.v1", VT::F32),
        ];
        for (callee, symbol, result) in expected {
            let op = lookup_callee(callee, &[VT::Str]).unwrap();
            assert_eq!((op.symbol, op.result), (symbol, result), "{callee}");
            assert!(lookup_callee(callee, &[VT::StrOwned]).is_some(), "{callee}");
            assert!(lookup_callee(callee, &[]).is_none(), "{callee}");
            assert!(lookup_callee(callee, &[VT::I32]).is_none(), "{callee}");
        }
    }
}
