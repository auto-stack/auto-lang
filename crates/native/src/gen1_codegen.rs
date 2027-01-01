//! PLAN-1482: the Spark Gen1 function-object contract. The compiler freezes
//! effective settings before cache lookup and checks the ObjectModule's ISA
//! at every emission. This does not depend on optional timing observations.

use crate::{emit, mn_target::TargetDesc, MnError};
use cranelift_codegen::isa::{OwnedTargetIsa, TargetIsa};
use cranelift_codegen::settings::Value;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const TARGET: TargetDesc = TargetDesc::LINUX_AARCH64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub target: String,
    pub abi: String,
    pub external_c_abi: String,
    pub call_conv: String,
    pub cranelift_version: String,
    pub regalloc2_version: String,
    pub opt_level: String,
    pub regalloc_algorithm: String,
    pub flags: BTreeMap<String, String>,
    pub features: BTreeMap<String, String>,
}

fn field(h: &mut blake3::Hasher, text: &str) {
    h.update(&(text.len() as u64).to_le_bytes());
    h.update(text.as_bytes());
}

impl Identity {
    /// Stable across cache locations. Shared and ISA-specific flags occupy
    /// separate, ordered domains even when they share a spelling.
    pub fn digest(&self) -> String {
        let mut h = blake3::Hasher::new();
        h.update(b"gen1-function-isa/1");
        for value in [
            &self.target,
            &self.abi,
            &self.external_c_abi,
            &self.call_conv,
            &self.cranelift_version,
            &self.regalloc2_version,
            &self.opt_level,
            &self.regalloc_algorithm,
        ] {
            field(&mut h, value);
        }
        for settings in [&self.flags, &self.features] {
            h.update(&(settings.len() as u64).to_le_bytes());
            for (name, value) in settings {
                field(&mut h, name);
                field(&mut h, value);
            }
        }
        h.finalize().to_hex().to_string()
    }

    fn check_isa(&self, isa: &dyn TargetIsa) -> Result<(), String> {
        for (name, expected, actual) in [
            ("target", &self.target, isa.triple().to_string()),
            (
                "call_conv",
                &self.call_conv,
                isa.default_call_conv().to_string(),
            ),
            (
                "opt_level",
                &self.opt_level,
                isa.flags().opt_level().to_string(),
            ),
            (
                "regalloc_algorithm",
                &self.regalloc_algorithm,
                isa.flags().regalloc_algorithm().to_string(),
            ),
        ] {
            if *expected != actual {
                return Err(format!("{name}: expected {expected}, actual {actual}"));
            }
        }
        check_flags("flags", &self.flags, isa.flags().iter())?;
        check_flags("features", &self.features, isa.isa_flags())
    }
}

fn check_flags(
    group: &str,
    expected: &BTreeMap<String, String>,
    actual: impl IntoIterator<Item = Value>,
) -> Result<(), String> {
    // Cranelift's generated iterators visit each setting descriptor once.
    let mut count = 0;
    for flag in actual {
        let name = flag.name;
        let Some(want) = expected.get(name) else {
            return Err(format!("unexpected {group}.{name}"));
        };
        let value = flag.value_string();
        if *want != value {
            return Err(format!("{group}.{name}: expected {want}, actual {value}"));
        }
        count += 1;
    }
    if count != expected.len() {
        return Err(format!(
            "{group} count: expected {}, actual {count}",
            expected.len()
        ));
    }
    Ok(())
}

// Bind the source snapshot's unique locked backend versions. An ambiguous
// lock requires an explicit dependency selection before running experiments.
fn locked_version(name: &str) -> Result<String, String> {
    let header = format!("name = \"{name}\"");
    let mut matches = include_str!("../../../Cargo.lock")
        .split("[[package]]")
        .filter(|p| p.trim_start().lines().next() == Some(header.as_str()));
    let version = matches
        .next()
        .and_then(|p| p.trim_start().lines().nth(1))
        .and_then(|v| v.strip_prefix("version = \""))
        .and_then(|v| v.strip_suffix('"'))
        .filter(|v| !v.is_empty() && matches.next().is_none())
        .ok_or_else(|| format!("native_config: expected one locked version for {name}"))?;
    Ok(version.into())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MismatchKind {
    DefaultNoneBacktracking,
    OptLevel,
    RegallocAlgorithm,
}

/// Only construction through the real target and flag setters produces a
/// configuration. A receipt's deserialized Identity cannot configure codegen.
#[derive(Clone, Debug)]
pub struct Config {
    identity: Identity,
    mismatch: Option<(usize, MismatchKind)>,
}

impl Config {
    pub fn new(opt: &str, algorithm: &str) -> Result<Self, String> {
        let isa = emit::make_isa_for_settings(TARGET, opt, Some(algorithm))
            .map_err(|e| format!("native_config: {e}"))?;
        let setting = |v: Value| (v.name.to_owned(), v.value_string());
        let identity = Identity {
            target: TARGET.triple().into(),
            abi: TARGET.abi_tag().into(),
            external_c_abi: TARGET.external_c_abi().into(),
            call_conv: TARGET.call_conv().to_string(),
            cranelift_version: locked_version("cranelift-codegen")?,
            regalloc2_version: locked_version("regalloc2")?,
            opt_level: opt.into(),
            regalloc_algorithm: algorithm.into(),
            flags: isa.flags().iter().map(setting).collect(),
            features: isa.isa_flags().into_iter().map(setting).collect(),
        };
        if isa.flags().is_pic() || !isa.flags().enable_verifier() {
            return Err("native_config: requires is_pic=false and enable_verifier=true".into());
        }
        identity
            .check_isa(isa.as_ref())
            .map_err(|e| format!("native_config: {e}"))?;
        Ok(Self {
            identity,
            mismatch: None,
        })
    }

    pub fn identity(&self) -> &Identity {
        &self.identity
    }

    /// Negative control for a forced cold experiment only. The expected
    /// configuration is unchanged. A missed injection must also fail closed.
    #[doc(hidden)]
    pub fn with_mismatch_at(mut self, index: usize) -> Self {
        self.mismatch = Some((index, MismatchKind::DefaultNoneBacktracking));
        self
    }

    /// PLAN-1521 V-01 negative control: alter only `opt_level` on unit `index`.
    #[doc(hidden)]
    pub fn with_opt_mismatch_at(mut self, index: usize) -> Self {
        self.mismatch = Some((index, MismatchKind::OptLevel));
        self
    }

    /// PLAN-1521 V-01 negative control: alter only `regalloc_algorithm` on unit `index`.
    #[doc(hidden)]
    pub fn with_regalloc_mismatch_at(mut self, index: usize) -> Self {
        self.mismatch = Some((index, MismatchKind::RegallocAlgorithm));
        self
    }
}

/// One shared ISA digest for all individually checked, ordered symbols.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Readback {
    pub isa_reads: usize,
    pub identity_blake3: String,
    pub units_blake3: String,
    pub symbols: Vec<String>,
}

fn units_digest(identity: &str, symbols: &[String]) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"gen1-function-readback/1");
    field(&mut h, identity);
    h.update(&(symbols.len() as u64).to_le_bytes());
    for symbol in symbols {
        field(&mut h, symbol);
    }
    h.finalize().to_hex().to_string()
}

impl Readback {
    pub fn verify(&self, identity: &Identity, unit_count: usize) -> Result<(), String> {
        if unit_count == 0 {
            return Err("incomplete function ISA readback".into());
        }
        self.verify_allow_zero(identity, unit_count)
    }

    pub fn verify_allow_zero(&self, identity: &Identity, unit_count: usize) -> Result<(), String> {
        if self.isa_reads != unit_count || self.symbols.len() != unit_count {
            return Err("incomplete function ISA readback".into());
        }
        if self.identity_blake3 != identity.digest()
            || self.units_blake3 != units_digest(&self.identity_blake3, &self.symbols)
        {
            return Err("function ISA readback digest mismatch".into());
        }
        let mut seen = BTreeSet::new();
        if self.symbols.iter().any(|s| s.is_empty() || !seen.insert(s)) {
            return Err("empty or duplicate function ISA readback symbol".into());
        }
        Ok(())
    }
}

pub struct VerifiedUnitIsa {
    symbol: String,
}

pub struct Audit<'a> {
    config: &'a Config,
    offset: usize,
    symbols: Vec<String>,
}

impl<'a> Audit<'a> {
    pub fn new(config: &'a Config) -> Self {
        Self {
            config,
            offset: 0,
            symbols: Vec::new(),
        }
    }

    /// PLAN-1489: single-unit isolated ISA audit for bounded parallel emission.
    /// Preserves exact `unit_index` fault injection and ObjectModule ISA readback.
    pub fn for_unit(config: &'a Config, unit_index: usize) -> Self {
        Self {
            config,
            offset: unit_index,
            symbols: Vec::with_capacity(1),
        }
    }

    pub fn into_verified_unit(mut self) -> Result<VerifiedUnitIsa, MnError> {
        if self.symbols.len() != 1 {
            return Err(MnError::Admit(
                "isa",
                format!(
                    "unit index={}: expected 1 ISA readback, found {}",
                    self.offset,
                    self.symbols.len()
                ),
            ));
        }
        Ok(VerifiedUnitIsa {
            symbol: self.symbols.pop().expect("len == 1"),
        })
    }

    pub fn record_verified_unit(&mut self, verified: VerifiedUnitIsa) {
        self.symbols.push(verified.symbol);
    }

    pub fn make_isa(&self, target: TargetDesc) -> Result<OwnedTargetIsa, MnError> {
        let expected = self.config.identity();
        if let Some((index, kind)) = self.config.mismatch {
            if index == self.offset + self.symbols.len() {
                let (opt, algo) = match kind {
                    MismatchKind::DefaultNoneBacktracking => ("none", "backtracking"),
                    MismatchKind::OptLevel => {
                        let flipped = if expected.opt_level == "speed" {
                            "none"
                        } else {
                            "speed"
                        };
                        (flipped, expected.regalloc_algorithm.as_str())
                    }
                    MismatchKind::RegallocAlgorithm => {
                        let flipped = if expected.regalloc_algorithm == "backtracking" {
                            "single_pass"
                        } else {
                            "backtracking"
                        };
                        (expected.opt_level.as_str(), flipped)
                    }
                };
                return emit::make_isa_for_settings(target, opt, Some(algo));
            }
        }
        emit::make_isa_for_settings(
            target,
            &expected.opt_level,
            Some(&expected.regalloc_algorithm),
        )
    }

    pub fn record(&mut self, isa: &dyn TargetIsa, symbol: &str) -> Result<(), MnError> {
        self.config.identity.check_isa(isa).map_err(|e| {
            MnError::Admit(
                "isa",
                format!("index={} {e}", self.offset + self.symbols.len()),
            )
        })?;
        self.symbols.push(symbol.to_owned());
        Ok(())
    }

    pub fn finish(self, count: usize) -> Result<Readback, MnError> {
        if count == 0 {
            return Err(MnError::Admit(
                "isa",
                "incomplete function ISA readback".into(),
            ));
        }
        self.finish_allow_zero(count)
    }

    pub fn finish_allow_zero(self, count: usize) -> Result<Readback, MnError> {
        if let Some((index, _)) = self.config.mismatch {
            return Err(MnError::Admit(
                "isa",
                format!("unit index={index}: mismatch injection ineffective"),
            ));
        }
        // Every symbol entered this list through an exact ISA comparison.
        // Hash the common identity once instead of serializing it per unit.
        let identity_blake3 = self.config.identity.digest();
        let readback = Readback {
            isa_reads: self.symbols.len(),
            units_blake3: units_digest(&identity_blake3, &self.symbols),
            identity_blake3,
            symbols: self.symbols,
        };
        readback
            .verify_allow_zero(self.config.identity(), count)
            .map_err(|e| MnError::Admit("isa", e))?;
        Ok(readback)
    }
}

#[cfg(all(test, target_os = "linux", target_arch = "aarch64"))]
mod tests {
    use super::*;
    use crate::closures_lower::emit_unit_elf_audited;

    #[test]
    fn frozen_isa_covers_effective_flags_and_rejects_unknown_values() {
        let config = Config::new("none", "backtracking").unwrap();
        let identity = config.identity();
        assert_eq!(identity.cranelift_version, "0.126.2");
        assert_eq!(identity.regalloc2_version, "0.13.5");
        assert_eq!(identity.flags["is_pic"], "false");
        assert_eq!(identity.flags["enable_verifier"], "true");
        assert_eq!(identity.features["has_lse"], "false");
        let original = emit::make_isa_for_target(TARGET).unwrap();
        identity.check_isa(original.as_ref()).unwrap();
        let hosted_default = emit::make_isa_for_target_speed(TARGET).unwrap();
        let hosted_cfg = Config::new("speed", "backtracking").unwrap();
        hosted_cfg
            .identity()
            .check_isa(hosted_default.as_ref())
            .unwrap();
        for (opt, algorithm) in [("speed", "backtracking"), ("none", "single_pass")] {
            let other = Config::new(opt, algorithm).unwrap();
            assert_ne!(identity.digest(), other.identity().digest());
            assert!(other.identity().check_isa(original.as_ref()).is_err());
        }
        let mut cpu = identity.clone();
        cpu.features.insert("has_lse".into(), "true".into());
        assert_ne!(identity.digest(), cpu.digest());
        assert!(cpu
            .check_isa(original.as_ref())
            .unwrap_err()
            .contains("has_lse"));
        let err = Config::new("none", "unknown").unwrap_err();
        assert!(
            err.contains("regalloc_algorithm") && err.contains("unknown"),
            "{err}"
        );
        assert!(Config::new("bogus", "backtracking").is_err());
    }

    #[test]
    fn module_isa_is_checked_on_each_function_without_a_sidecar() {
        let source = "fn helper() int { return 14 }\nfn main() int { return helper() }";
        let compiled = ace_core::source::compile_aggregates_source(source, "mn.at", &[]).unwrap();
        let units = crate::driver::closures::units_from_checked(&compiled.checked, 7).unwrap();
        assert_eq!(units.len(), 2);
        let config = Config::new("speed", "backtracking").unwrap();
        let mut audit = Audit::new(&config);
        let mut symbols = Vec::new();
        for unit in &units {
            let obj = emit_unit_elf_audited(TARGET, unit, false, true, Some(&mut audit)).unwrap();
            assert!(obj.bytes.starts_with(b"\x7fELF"));
            assert_eq!(obj.bytes[18..20], 183u16.to_le_bytes());
            symbols.push(obj.symbol);
        }
        let mut readback = audit.finish(2).unwrap();
        assert_eq!(readback.symbols, symbols);
        readback.verify(config.identity(), 2).unwrap();
        assert!(readback.verify(config.identity(), 1).is_err());
        readback.symbols.reverse();
        assert!(readback.verify(config.identity(), 2).is_err());

        let fault = config.with_mismatch_at(1);
        let mut audit = Audit::new(&fault);
        emit_unit_elf_audited(TARGET, &units[0], false, false, Some(&mut audit)).unwrap();
        let err =
            emit_unit_elf_audited(TARGET, &units[1], false, false, Some(&mut audit)).unwrap_err();
        assert_eq!(err.code(), "mn.admit.isa");
        assert!(
            err.message()
                .contains("index=1 opt_level: expected speed, actual none"),
            "{err}"
        );
        assert!(audit.finish(2).is_err());
    }
}
