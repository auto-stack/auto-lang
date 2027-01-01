//! PLAN-1521: Isolated trusted-host experimental codegen configuration and
//! independent execution witness for Spark Linux ARM64 collections emission.
//!
//! Public AQ01/AR01 wire framing and default worker behavior remain untouched.
//! Only processes explicitly started via `--worker-experiment` read this config,
//! and only Spark collections function units receive experimental ISA settings.

use crate::fn_cache::{FnCacheConfig, FnCacheWitness};
use crate::parallel::ParallelWitness;
use crate::{
    Domains, Failure, InputIdentity, Mode, NativeRuntime, Outcome, Request, RequestId, Response,
};
use ace_native::gen1_codegen::{Config as NativeConfig, Identity as NativeIdentity, Readback};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;

pub const EXPERIMENT_CONFIG_SCHEMA: &str = "aace.bridge-codegen-experiment/1";
pub const EXPERIMENT_WITNESS_SCHEMA: &str = "aace.bridge-codegen-witness/1";
pub const SPARK_TARGET: &str = "aarch64-unknown-linux-gnu";
pub const COLLECTIONS_ABI: &str = "mn.collections.cell/3";
pub const MIR_RULES_OFF: &str = "off";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaultKind {
    OptLevel,
    RegallocAlgorithm,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaultInject {
    pub unit_index: usize,
    pub kind: FaultKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExperimentConfig {
    pub schema: String,
    pub purpose: String,
    pub target: String,
    pub abi: String,
    pub mode: Mode,
    pub opt_level: String,
    pub regalloc_algorithm: String,
    pub mir_rules_version: String,
    pub bridge_blake3: String,
    pub tool_digest: String,
    pub runtime_blake3: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fault_inject: Option<FaultInject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fn_cache: Option<FnCacheConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parallel_threads: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectWitness {
    pub symbol: String,
    pub len: u32,
    pub blake3: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_hit: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NonApplicableObjectWitness {
    pub symbol: String,
    pub role: String,
    pub len: u32,
    pub blake3: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExperimentWitness {
    pub schema: String,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_message: Option<String>,
    pub config_blake3: String,
    pub purpose: String,
    pub request_id: RequestId,
    pub request_hash: [u8; 32],
    pub abc_blake3: String,
    pub mode: Mode,
    pub domains: Domains,
    pub mir_schema: String,
    pub capabilities: Vec<String>,
    pub inputs: InputIdentity,
    pub mir_rules_version: String,
    pub bridge_blake3: String,
    pub tool_digest: String,
    pub runtime_blake3: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isa_identity: Option<NativeIdentity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isa_identity_blake3: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub readback: Option<Readback>,
    pub collection_units: Vec<ObjectWitness>,
    pub non_applicable_objects: Vec<NonApplicableObjectWitness>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrapper: Option<ObjectWitness>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<NativeRuntime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fn_cache: Option<FnCacheWitness>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parallel: Option<ParallelWitness>,
}

pub struct AdmittedExperiment {
    pub config: ExperimentConfig,
    pub config_hash: [u8; 32],
    pub native: NativeConfig,
}

pub fn is_valid_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub fn blake3_file_hex(path: &Path) -> Result<String, Failure> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|e| Failure::tool("bridge.experiment-io", format!("{}: {e}", path.display())))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(Failure::admission(
            "bridge.experiment-path",
            format!("expected regular non-symlink file: {}", path.display()),
        ));
    }
    let bytes = std::fs::read(path)
        .map_err(|e| Failure::tool("bridge.experiment-io", format!("{}: {e}", path.display())))?;
    Ok(blake3::hash(&bytes).to_hex().to_string())
}

impl ExperimentConfig {
    pub fn validate(&self) -> Result<NativeConfig, Failure> {
        if self.schema != EXPERIMENT_CONFIG_SCHEMA {
            return Err(Failure::admission(
                "bridge.experiment-config",
                format!("unexpected experiment config schema: {}", self.schema),
            ));
        }
        if self.purpose.is_empty() || self.tool_digest.is_empty() || self.runtime_blake3.is_empty()
        {
            return Err(Failure::admission(
                "bridge.experiment-config",
                "experiment config requires non-empty purpose, tool_digest, and runtime_blake3",
            ));
        }
        if !is_valid_hex64(&self.bridge_blake3) {
            return Err(Failure::admission(
                "bridge.experiment-config",
                "bridge_blake3 must be a 64-char lowercase hex blake3 digest",
            ));
        }
        if self.target != SPARK_TARGET || self.abi != COLLECTIONS_ABI {
            return Err(Failure::admission(
                "bridge.experiment-config",
                "experimental codegen is restricted to Spark Linux ARM64 collections ABI",
            ));
        }
        if !matches!(
            self.mode,
            Mode::NativeHostedCollections | Mode::NativeCollections
        ) {
            return Err(Failure::admission(
                "bridge.experiment-config",
                "experimental codegen only applies to collections modes",
            ));
        }
        if !matches!(self.opt_level.as_str(), "none" | "speed") {
            return Err(Failure::admission(
                "bridge.experiment-config",
                format!(
                    "opt_level `{}` is not in allowlist {{none, speed}}",
                    self.opt_level
                ),
            ));
        }
        if !matches!(
            self.regalloc_algorithm.as_str(),
            "backtracking" | "single_pass"
        ) {
            return Err(Failure::admission(
                "bridge.experiment-config",
                format!(
                    "regalloc_algorithm `{}` is not in allowlist {{backtracking, single_pass}}",
                    self.regalloc_algorithm
                ),
            ));
        }
        if self.mir_rules_version != MIR_RULES_OFF {
            return Err(Failure::admission(
                "bridge.experiment-config",
                format!(
                    "mir_rules_version must be `{MIR_RULES_OFF}`, got `{}`",
                    self.mir_rules_version
                ),
            ));
        }
        if let Some(fc) = &self.fn_cache {
            fc.validate()?;
        }
        if let Some(threads) = self.parallel_threads {
            if !matches!(threads, 1 | 2 | 4) {
                return Err(Failure::admission(
                    "bridge.experiment-config",
                    format!("parallel_threads `{threads}` is not in allowlist {{1, 2, 4}}"),
                ));
            }
        }
        let mut native = NativeConfig::new(&self.opt_level, &self.regalloc_algorithm)
            .map_err(|e| Failure::admission("bridge.experiment-config", e))?;
        if let Some(fault) = &self.fault_inject {
            native = match fault.kind {
                FaultKind::OptLevel => native.with_opt_mismatch_at(fault.unit_index),
                FaultKind::RegallocAlgorithm => native.with_regalloc_mismatch_at(fault.unit_index),
            };
        }
        Ok(native)
    }

    pub fn write_noclobber(&self, path: &Path) -> Result<[u8; 32], Failure> {
        let _ = self.validate()?;
        if !path.is_absolute() {
            return Err(Failure::admission(
                "bridge.experiment-path",
                "experiment config path must be absolute",
            ));
        }
        if path
            .try_exists()
            .map_err(|e| Failure::tool("bridge.experiment-io", e.to_string()))?
        {
            return Err(Failure::admission(
                "bridge.experiment-path",
                "experiment config path already exists",
            ));
        }
        let parent = path.parent().ok_or_else(|| {
            Failure::admission("bridge.experiment-path", "config path has no parent")
        })?;
        let raw = serde_json::to_vec_pretty(self)
            .map_err(|e| Failure::tool("bridge.experiment-encode", e.to_string()))?;
        let hash = *blake3::hash(&raw).as_bytes();
        let mut staged = tempfile::NamedTempFile::new_in(parent)
            .map_err(|e| Failure::tool("bridge.experiment-io", e.to_string()))?;
        staged
            .as_file_mut()
            .write_all(&raw)
            .map_err(|e| Failure::tool("bridge.experiment-io", e.to_string()))?;
        staged
            .persist_noclobber(path)
            .map_err(|e| Failure::tool("bridge.experiment-io", e.error.to_string()))?;
        Ok(hash)
    }

    pub fn read(path: &Path, expected_hash: [u8; 32]) -> Result<AdmittedExperiment, Failure> {
        if !path.is_absolute() {
            return Err(Failure::admission(
                "bridge.experiment-path",
                "experiment config path must be absolute",
            ));
        }
        let meta = std::fs::symlink_metadata(path).map_err(|e| {
            Failure::admission(
                "bridge.experiment-config",
                format!("{}: {e}", path.display()),
            )
        })?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(Failure::admission(
                "bridge.experiment-path",
                "experiment config must be a regular non-symlink file",
            ));
        }
        let raw = std::fs::read(path).map_err(|e| {
            Failure::tool("bridge.experiment-io", format!("{}: {e}", path.display()))
        })?;
        let actual_hash = *blake3::hash(&raw).as_bytes();
        if actual_hash != expected_hash {
            return Err(Failure::admission(
                "bridge.experiment-config-digest",
                "experiment config digest mismatch",
            ));
        }
        let config: Self = serde_json::from_slice(&raw)
            .map_err(|e| Failure::admission("bridge.experiment-config", e.to_string()))?;
        let native = config.validate()?;
        Ok(AdmittedExperiment {
            config,
            config_hash: actual_hash,
            native,
        })
    }
}

pub fn write_witness_noclobber(path: &Path, witness: &ExperimentWitness) -> Result<(), Failure> {
    if !path.is_absolute() {
        return Err(Failure::admission(
            "bridge.experiment-witness",
            "experiment witness path must be absolute",
        ));
    }
    if path
        .try_exists()
        .map_err(|e| Failure::tool("bridge.experiment-io", e.to_string()))?
    {
        return Err(Failure::admission(
            "bridge.experiment-witness",
            "experiment witness path already exists",
        ));
    }
    let parent = path.parent().ok_or_else(|| {
        Failure::admission("bridge.experiment-witness", "witness path has no parent")
    })?;
    let raw = serde_json::to_vec_pretty(witness)
        .map_err(|e| Failure::tool("bridge.experiment-encode", e.to_string()))?;
    let mut staged = tempfile::NamedTempFile::new_in(parent)
        .map_err(|e| Failure::tool("bridge.experiment-io", e.to_string()))?;
    staged
        .as_file_mut()
        .write_all(&raw)
        .map_err(|e| Failure::tool("bridge.experiment-io", e.to_string()))?;
    staged
        .persist_noclobber(path)
        .map_err(|e| Failure::tool("bridge.experiment-io", e.error.to_string()))?;
    Ok(())
}

pub fn read_witness(path: &Path) -> Result<ExperimentWitness, Failure> {
    if !path.is_absolute() {
        return Err(Failure::admission(
            "bridge.experiment-witness",
            "experiment witness path must be absolute",
        ));
    }
    let meta = std::fs::symlink_metadata(path).map_err(|e| {
        Failure::admission(
            "bridge.experiment-witness",
            format!("{}: {e}", path.display()),
        )
    })?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(Failure::admission(
            "bridge.experiment-witness",
            "experiment witness must be a regular non-symlink file",
        ));
    }
    let raw = std::fs::read(path)
        .map_err(|e| Failure::tool("bridge.experiment-io", format!("{}: {e}", path.display())))?;
    serde_json::from_slice(&raw)
        .map_err(|e| Failure::admission("bridge.experiment-witness", e.to_string()))
}

pub fn verify_experiment_response(
    request: &Request,
    request_hash: [u8; 32],
    abc: &[u8],
    response: &Response,
    payload: &[u8],
    expected_config: &ExperimentConfig,
    expected_config_hash: [u8; 32],
    witness_path: &Path,
) -> Result<ExperimentWitness, Failure> {
    let expected_native = expected_config.validate()?;
    let expected_isa = expected_native.identity();
    if response.id != request.id || response.request_hash != request_hash {
        return Err(Failure::admission(
            "bridge.response-identity",
            "AR01 response id or request_hash does not match AQ01 request",
        ));
    }
    let witness = read_witness(witness_path)?;
    if witness.schema != EXPERIMENT_WITNESS_SCHEMA {
        return Err(Failure::admission(
            "bridge.experiment-witness",
            "unexpected witness schema",
        ));
    }
    if witness.status != "ok" {
        return Err(Failure::admission(
            witness
                .failure_code
                .as_deref()
                .unwrap_or("bridge.experiment-failed"),
            witness
                .failure_message
                .as_deref()
                .unwrap_or("experiment witness recorded failure"),
        ));
    }
    let expected_cfg_hex = blake3::Hash::from(expected_config_hash)
        .to_hex()
        .to_string();
    let expected_abc_hex = blake3::hash(abc).to_hex().to_string();
    if witness.config_blake3 != expected_cfg_hex
        || witness.purpose != expected_config.purpose
        || witness.bridge_blake3 != expected_config.bridge_blake3
        || witness.tool_digest != expected_config.tool_digest
        || witness.runtime_blake3 != expected_config.runtime_blake3
        || witness.mir_rules_version != MIR_RULES_OFF
    {
        return Err(Failure::admission(
            "bridge.experiment-witness-identity",
            "witness tool, purpose, runtime, or config binding mismatch",
        ));
    }
    if witness.request_id != request.id
        || witness.request_hash != request_hash
        || witness.abc_blake3 != expected_abc_hex
        || witness.mode != request.mode
        || witness.domains != request.domains
        || witness.mir_schema != request.mir_schema
        || witness.capabilities != request.capabilities
        || witness.inputs != request.inputs
    {
        return Err(Failure::admission(
            "bridge.experiment-witness-request",
            "witness request, ABC, domains, capabilities, or inputs mismatch",
        ));
    }
    let Some(ref actual_isa) = witness.isa_identity else {
        return Err(Failure::admission(
            "bridge.experiment-witness-isa",
            "witness missing isa_identity",
        ));
    };
    if actual_isa != expected_isa
        || witness.isa_identity_blake3.as_deref() != Some(expected_isa.digest().as_str())
    {
        return Err(Failure::admission(
            "bridge.experiment-witness-isa",
            "witness ISA identity differs from frozen experimental config",
        ));
    }
    let Some(ref readback) = witness.readback else {
        return Err(Failure::admission(
            "bridge.experiment-witness-readback",
            "witness missing per-unit ISA readback",
        ));
    };
    let expected_emitted_units = if let Some(ref fc_cfg) = expected_config.fn_cache {
        let Some(ref fc_wit) = witness.fn_cache else {
            return Err(Failure::admission(
                "bridge.experiment-witness-fn-cache",
                "witness missing fn_cache accounting",
            ));
        };
        if fc_wit.cache_dir != fc_cfg.cache_dir
            || fc_wit.max_bytes != fc_cfg.max_bytes
            || fc_wit.forbid_emit != fc_cfg.forbid_emit
            || fc_wit.total_units != witness.collection_units.len()
            || fc_wit.eligible_units != witness.collection_units.len()
            || fc_wit.lookups != fc_wit.eligible_units
            || fc_wit.hits + fc_wit.misses != fc_wit.eligible_units
            || fc_wit.emitted_units != fc_wit.misses
        {
            return Err(Failure::admission(
                "bridge.experiment-witness-fn-cache",
                "witness fn_cache counters inconsistent with unit set",
            ));
        }
        readback
            .verify_allow_zero(expected_isa, fc_wit.emitted_units)
            .map_err(|e| Failure::admission("bridge.experiment-witness-readback", e))?;
        fc_wit.emitted_units
    } else {
        if witness.fn_cache.is_some() {
            return Err(Failure::admission(
                "bridge.experiment-witness-fn-cache",
                "unexpected fn_cache witness when fn_cache was disabled",
            ));
        }
        readback
            .verify(expected_isa, witness.collection_units.len())
            .map_err(|e| Failure::admission("bridge.experiment-witness-readback", e))?;
        witness.collection_units.len()
    };
    if let Some(expected_threads) = expected_config.parallel_threads {
        let Some(ref pw) = witness.parallel else {
            return Err(Failure::admission(
                "bridge.experiment-witness-parallel",
                "witness missing parallel execution accounting",
            ));
        };
        if pw.threads != expected_threads
            || pw.dispatched_units != expected_emitted_units
            || pw.dispatched_units + pw.skipped_cache_hits != witness.collection_units.len()
            || pw.peak_in_flight_units > pw.max_in_flight_units
        {
            return Err(Failure::admission(
                "bridge.experiment-witness-parallel",
                "witness parallel counters inconsistent with unit set or quota",
            ));
        }
    } else if witness.parallel.is_some() {
        return Err(Failure::admission(
            "bridge.experiment-witness-parallel",
            "unexpected parallel witness when parallel_threads was disabled",
        ));
    }

    let Outcome::Objects {
        units,
        wrapper,
        runtime,
        ..
    } = &response.outcome
    else {
        return Err(Failure::admission(
            "bridge.experiment-outcome",
            "expected Objects outcome for collections experiment",
        ));
    };
    if witness.runtime != Some(*runtime) {
        return Err(Failure::admission(
            "bridge.experiment-witness-runtime",
            "witness runtime kind differs from AR01 outcome",
        ));
    }
    let expected_total = witness.collection_units.len() + witness.non_applicable_objects.len();
    if units.len() != expected_total {
        return Err(Failure::admission(
            "bridge.experiment-witness-units",
            format!(
                "AR01 unit count {} differs from witness count {expected_total}",
                units.len()
            ),
        ));
    }
    let mut rem = payload;
    let mut emitted_readback_idx = 0usize;
    for (idx, obj) in units.iter().enumerate() {
        let Some((slice, rest)) = rem.split_at_checked(obj.len as usize) else {
            return Err(Failure::admission(
                "bridge.experiment-payload",
                "truncated AR01 unit payload",
            ));
        };
        let actual_b3 = *blake3::hash(slice).as_bytes();
        if actual_b3 != obj.hash {
            return Err(Failure::admission(
                "bridge.experiment-payload",
                format!("AR01 unit `{}` payload digest mismatch", obj.symbol),
            ));
        }
        let actual_hex = blake3::Hash::from(actual_b3).to_hex().to_string();
        if idx < witness.collection_units.len() {
            let w = &witness.collection_units[idx];
            let was_hit = w.cache_hit.unwrap_or(false);
            if w.symbol != obj.symbol || w.len != obj.len || w.blake3 != actual_hex {
                return Err(Failure::admission(
                    "bridge.experiment-witness-units",
                    format!(
                        "collection unit #{idx} (`{}`) does not match witness",
                        obj.symbol
                    ),
                ));
            }
            if !was_hit {
                if readback.symbols.get(emitted_readback_idx) != Some(&obj.symbol) {
                    return Err(Failure::admission(
                        "bridge.experiment-witness-units",
                        format!(
                            "emitted collection unit #{idx} (`{}`) does not match ISA readback",
                            obj.symbol
                        ),
                    ));
                }
                emitted_readback_idx += 1;
            }
        } else {
            let w = &witness.non_applicable_objects[idx - witness.collection_units.len()];
            if w.symbol != obj.symbol || w.len != obj.len || w.blake3 != actual_hex {
                return Err(Failure::admission(
                    "bridge.experiment-witness-units",
                    format!(
                        "non-applicable object #{idx} (`{}`) does not match witness",
                        obj.symbol
                    ),
                ));
            }
        }
        rem = rest;
    }
    if emitted_readback_idx != expected_emitted_units {
        return Err(Failure::admission(
            "bridge.experiment-witness-readback",
            "emitted unit count differs from ISA readback count",
        ));
    }
    let Some(ref w_wrap) = witness.wrapper else {
        return Err(Failure::admission(
            "bridge.experiment-witness-wrapper",
            "witness missing wrapper object",
        ));
    };
    if rem.len() != wrapper.len as usize {
        return Err(Failure::admission(
            "bridge.experiment-payload",
            "wrapper payload length mismatch",
        ));
    }
    let wrap_b3 = *blake3::hash(rem).as_bytes();
    let wrap_hex = blake3::Hash::from(wrap_b3).to_hex().to_string();
    if wrap_b3 != wrapper.hash
        || w_wrap.symbol != wrapper.symbol
        || w_wrap.len != wrapper.len
        || w_wrap.blake3 != wrap_hex
    {
        return Err(Failure::admission(
            "bridge.experiment-witness-wrapper",
            "wrapper symbol, length, or digest does not match witness",
        ));
    }
    Ok(witness)
}
