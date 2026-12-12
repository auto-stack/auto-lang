//! Source-bound Rust provider inputs for the checked Web emitter.
use std::sync::Arc;

use ace_a2x_rust::web_lib::emit_web_provider_bridge;
use ace_foreign_contract::manual::{AdmittedForeign, HostAuthority};
use auto_bindgen::rust_import;
use sha2::{Digest, Sha256};

pub use ace_a2x_rust::web_lib::web_rust_imports;

/// The checked ABI adapter and the matching Rust compilation unit.
pub struct WebRustProvider {
    pub(crate) admitted: Arc<AdmittedForeign>,
    pub native_source: String,
    pub bridge_source: String,
    pub native_name: String,
    pub target: &'static str,
    pub provider_digest: String,
    pub shim_digest: String,
    pub contract_digest: String,
}

impl WebRustProvider {
    pub fn prepare(name: &str, source: &str) -> Result<Self, String> {
        let imported = rust_import::import(source)
            .map_err(|error| format!("{}: {}", error.code, error.message))?;
        if name != imported.provider {
            return Err(format!(
                "web.foreign.identity: declared {name}, Rust source declares {}",
                imported.provider
            ));
        }
        if !cfg!(all(
            target_os = "windows",
            target_arch = "x86_64",
            target_env = "msvc"
        )) {
            return Err(
                "web.foreign.target: checked Web provider requires Windows x64 MSVC".into(),
            );
        }
        if source
            .lines()
            .any(|line| line.trim_start().starts_with("// auto-ffi dep "))
        {
            return Err(
                "web.foreign.dependencies: provider Cargo dependencies are outside this Web target"
                    .into(),
            );
        }
        let target = rust_import::F0_TARGET;
        let shim = rust_import::generate_shim(&imported);
        let provider_digest = rust_import::provider_digest(source);
        let shim_digest = rust_import::shim_digest(&shim);
        let contract = rust_import::to_manual_manifest_for_target(
            &imported,
            "f0-rust-provider/1",
            &provider_digest,
            &shim_digest,
            target,
        )?;
        let contract_digest = contract.contract_digest()?;
        // This host uses the exports generated in the same unit as the declared
        // project source. The native link fails if any required export is absent.
        let authority = HostAuthority {
            review_id: contract.review_id.clone(),
            contract_digest: contract_digest.clone(),
            provider: name.to_owned(),
            provider_digest: provider_digest.clone(),
            header_digest: contract.header_digest.clone(),
            physical_table_digest: contract.physical_table_digest.clone(),
            target: contract.target.clone(),
            capabilities: contract.facts.capabilities.iter().cloned().collect(),
            available_symbols: contract
                .declarations
                .iter()
                .map(|decl| decl.symbol.clone())
                .collect(),
            binding_generation: 1,
        };
        let admitted = Arc::new(contract.admit(&authority)?);
        let bridge_source = emit_web_provider_bridge(&admitted)?;
        let identity = format!("{target}\n{provider_digest}\n{shim_digest}");
        let native_name = format!(
            "auto_web_provider_{:x}",
            Sha256::digest(identity.as_bytes())
        );
        Ok(Self {
            admitted,
            native_source: format!("{source}\n{shim}"),
            bridge_source,
            native_name,
            target,
            provider_digest,
            shim_digest,
            contract_digest,
        })
    }
}
