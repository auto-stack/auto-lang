//! ac-mn — the MIR-native backend (PLAN-818; the sole native lowering path
//! since PLAN-871 retired the old HIR→Cranelift/`native.rs` reference).
//!
//! Consumes the shared front door read-only (Checked HIR, HIR→MIR adapter,
//! `verify_mir`, per-function unit split/cache helpers), the ManagedStore and
//! the ac-core link facilities. Owns `CheckedMir → CLIF → per-function COFF →
//! multi-object PE`, its A09'/A10' unit cache and the parity/golden loops.
//! `ac-native` (this crate's build face, Spec §1) is consumed by the case
//! worker, m2-build, abi, comptime and av. The private typed profile ABI is
//! NOT the public AutoABI of PLAN-797.

pub mod acmod;
pub mod acmod_host;
pub mod acmod_load;
pub mod acmod_publish;
pub mod acmod_state;
pub mod acmod_thunk;
pub mod backend;
pub mod cache;
pub mod closures_frontend;
pub mod closures_incremental;
pub mod closures_layout;
pub mod closures_lower;
pub mod collections_artifacts;
pub mod collections_frontend;
pub mod collections_incremental;
pub mod collections_layout;
pub mod collections_lower;
pub mod collections_memory;
pub mod collections_observe;
pub mod collections_runtime;
pub mod collections_workload;
pub mod config;
pub mod console;
pub mod driver;
pub mod emit;
pub mod entry;
pub mod fingerprint;
pub mod foreign_lower;
pub mod incremental;
pub mod layout;
pub mod link_driver;
#[cfg(target_os = "linux")]
pub mod linux_exec;
pub mod linux_lang;
pub mod linux_support;
pub mod lower;

/// PLAN-1355: a module carrying a fixed-length array (`MirType::Array` /
/// `ARRAY_NEW`) is rejected by name at every native admission until the
/// backend lowers it (PLAN-1357). No native lane may treat an array as a
/// List.
pub(crate) fn reject_fixed_arrays(m: &ace_av_core::mir::MirModule) -> Result<(), MnError> {
    if ace_av_core::abc::module_uses_arrays(m) {
        return Err(MnError::Unsupported(
            "array.backend",
            "fixed-length arrays are not lowered by the native backend yet".into(),
        ));
    }
    Ok(())
}
mod lower_arith;
pub mod mn_target;
pub mod observe;
pub mod owned_source_incremental;
pub mod platform_io;
pub mod platform_io_linux;
pub mod platform_io_sys973;
pub mod resources;
pub mod sched;
pub mod sched_runtime;
pub mod service_object;
pub mod source_diagnostics;
pub mod symbols;
pub mod typed_entry;
pub mod typed_fixture;
pub mod typed_pipeline;
pub mod typed_runtime;
pub mod typed_session;
pub mod worker;
pub mod workload;

/// Error taxonomy of the MIR-native backend (contract-decision §7.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MnError {
    /// Out-of-surface content: unknown MIR version/instruction/profile/
    /// capability/import. Rejected with codegen count 0.
    Unsupported(&'static str, String),
    /// Controlled restore-admission rejection (bad owner/target/profile/
    /// abi/callee-sig/address/manifest) — never a miss, never a rebuild.
    Admit(&'static str, String),
    /// Cranelift emission/verifier failure — a backend error class.
    Backend(String),
    /// Frozen native-side budget breach (`mn.resource.<kind>`).
    Resource(&'static str, String),
    /// Toolchain/executor failures (missing tools, link infra, crashes).
    Infra(String),
    /// PLAN-911: a REAL shared-frontend/verify rejection, carried as the
    /// operation's immutable typed snapshot. Its `code()`/`message()` are
    /// the exact legacy `mn.unsupported.frontend` projection, so default
    /// consumers see no change; `source-v1` consumers read the fact.
    Source(Box<source_diagnostics::SourceDiagnosticSnapshot>),
    /// PLAN-1223: shared `verify_mir` `MirVerifyError::Invalid` on `Arm::Language`,
    /// converted to `MnError::Source` (`stage: "verify"`) at the source entry.
    MirVerify {
        code: String,
        message: String,
        span: Option<(usize, usize)>,
    },
}

impl MnError {
    pub fn code(&self) -> String {
        match self {
            MnError::Unsupported(k, _) => format!("mn.unsupported.{k}"),
            MnError::Admit(k, _) => format!("mn.admit.{k}"),
            MnError::Backend(_) => "mn.backend.lowering".to_string(),
            MnError::Resource(k, _) => format!("mn.resource.{k}"),
            MnError::Infra(_) => "mn.infra".to_string(),
            MnError::Source(_) => "mn.unsupported.frontend".to_string(),
            MnError::MirVerify { .. } => "mn.unsupported.mir".to_string(),
        }
    }

    pub fn message(&self) -> String {
        match self {
            MnError::Unsupported(_, m) | MnError::Admit(_, m) => m.clone(),
            MnError::Backend(m) | MnError::Infra(m) => m.clone(),
            MnError::Resource(_, m) => m.clone(),
            MnError::Source(s) => s.legacy_message(),
            MnError::MirVerify { code, message, .. } => format!("{code}: {message}"),
        }
    }

    /// The typed source-diagnostic fact when this error IS one (PLAN-911).
    pub fn source_diagnostic(&self) -> Option<&source_diagnostics::SourceDiagnosticSnapshot> {
        match self {
            MnError::Source(s) => Some(s),
            _ => None,
        }
    }
}

impl std::fmt::Display for MnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code(), self.message())
    }
}

impl std::error::Error for MnError {}
