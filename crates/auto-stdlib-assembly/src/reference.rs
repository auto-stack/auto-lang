//! Proof for the callee selected at a real target emission/dispatch point.
use auto_diagnostics::error::{AutoError, AutoResult};

use super::model::{NativeContract, VerificationLevel};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ReferenceProof {
    pub module: String,
    pub symbol: String,
    pub declaration: String,
    pub declaration_hash: u64,
    pub producer: String,
    pub native_id: Option<u16>,
    pub callee: String,
    pub verification: VerificationLevel,
    pub public_signature: super::model::LogicalSignature,
    pub selected_adapter: NativeContract,
}

/// Dry compilation inspects the resolved session and performs no business execution.
/// Dependency declarations come from the resolved session, not a catalog scan.
pub fn compile_actual_references(
    session: &super::session::AssemblySession,
    source: &str,
    path: &std::path::Path,
) -> AutoResult<Vec<ReferenceProof>> {
    use super::model::AssemblyTarget;
    let mut references = session.assembly_references.clone();
    match session.assembly.target {
        AssemblyTarget::Vm => {
            return Err(AutoError::Msg(
                "ace.stdlib/vm-retired: legacy VM bytecode assembly retired by PLAN-1317".into(),
            ));
        }
        AssemblyTarget::Rust => {
            let (_, proofs) = super::emission::emit_rust_assembly(session, source, path)?;
            references.extend(proofs);
        }
        AssemblyTarget::C => {
            super::emission::emit_c_assembly(session, source, path)?;
        }
    }
    Ok(references)
}
