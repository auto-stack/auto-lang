//! PLAN-1460 (M5): neutral ACE implementation selection, passthrough identity,
//! and isolation contract.
//!
//! Ownership split:
//! - THIS module sits in the neutral facade crate (`auto-host-runtime`). It has
//!   ZERO dependency on RACE (`auto-lang-ace-host` / `ace-source-query` /
//!   `ace-av`) or AACE (`ace-aac-syntax-conformance` / generated Auto bundles).
//! - Implementation selection (`--ace-impl=rust|auto`, [`AceImplChoice`]) is
//!   strictly orthogonal to:
//!     * execution engine choice ([`crate::AceEngineChoice`], e.g. `av`),
//!     * Gen1 build mode (`debug` / `release` / `none`, PLAN-1449),
//!     * frontend configuration (`race-packages-v1`, `rules-v1`, etc.).
//! - Default when omitted is [`AceImplChoice::Rust`] (RACE). Selection NEVER
//!   guesses from file or tool existence on disk, and errors NEVER fall back
//!   to the other implementation.

use std::fmt;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::AceEngineChoice;

/// Canonical CLI flag name for ACE implementation selection.
pub const ACE_IMPL_FLAG: &str = "--ace-impl";

/// Canonical environment variable for explicit ACE implementation identity
/// propagation (e.g. parent-to-child cross-check).
pub const ACE_IMPL_ENV: &str = "AUTO_ACE_IMPL";

/// Schema identifier for structured execution/isolation identity records.
pub const ACE_IMPL_IDENTITY_SCHEMA: &str = "ace.impl.identity/1";

/// Which ACE implementation serves a request.
///
/// Strictly orthogonal to [`AceEngineChoice`] (`av`), Gen1 build mode
/// (`debug`/`release`), and frontend configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AceImplChoice {
    /// Hand-written Rust ACE implementation (RACE). Product default when omitted.
    Rust,
    /// Auto-implemented ACE (AACE). Requires explicit selection.
    Auto,
}

impl Default for AceImplChoice {
    fn default() -> Self {
        AceImplChoice::Rust
    }
}

impl AceImplChoice {
    /// Canonical CLI/env spelling accepted by [`parse_ace_impl`].
    pub const fn as_str(self) -> &'static str {
        match self {
            AceImplChoice::Rust => "rust",
            AceImplChoice::Auto => "auto",
        }
    }

    /// Short architectural label used in reports and logs.
    pub const fn label(self) -> &'static str {
        match self {
            AceImplChoice::Rust => "RACE",
            AceImplChoice::Auto => "AACE",
        }
    }

    /// Canonical `--ace-impl=<value>` CLI argument form.
    pub const fn cli_arg(self) -> &'static str {
        match self {
            AceImplChoice::Rust => "--ace-impl=rust",
            AceImplChoice::Auto => "--ace-impl=auto",
        }
    }

    /// Whether this choice is the product default (`Rust` / RACE).
    pub const fn is_default(self) -> bool {
        matches!(self, AceImplChoice::Rust)
    }

    /// The opposite implementation (useful for isolation assertions).
    pub const fn other(self) -> AceImplChoice {
        match self {
            AceImplChoice::Rust => AceImplChoice::Auto,
            AceImplChoice::Auto => AceImplChoice::Rust,
        }
    }
}

impl fmt::Display for AceImplChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How an [`AceImplChoice`] was obtained at the entry point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AceImplOrigin {
    /// Option omitted; resolved to product default [`AceImplChoice::Rust`].
    DefaultOmitted,
    /// Explicitly specified via `--ace-impl`.
    CliFlag,
    /// Explicitly specified via `AUTO_ACE_IMPL` (with CLI omitted).
    EnvVar,
}

/// Parsed implementation selection with its provenance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AceImplSelection {
    pub choice: AceImplChoice,
    pub origin: AceImplOrigin,
}

impl AceImplSelection {
    /// Product default selection when `--ace-impl` is omitted.
    pub const fn default_rust() -> Self {
        AceImplSelection {
            choice: AceImplChoice::Rust,
            origin: AceImplOrigin::DefaultOmitted,
        }
    }
}

/// Named, fail-closed parse or identity-verification error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AceImplError {
    pub code: String,
    pub message: String,
}

impl AceImplError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        AceImplError {
            code: code.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for AceImplError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AceImplError {}

/// Strictly parse an explicit implementation value (`"rust"` or `"auto"`).
///
/// Rejects empty strings, whitespace-padded values, mixed/uppercase forms,
/// architectural aliases (`"race"`, `"aace"`), and legacy engine names.
/// Never guesses or falls back.
pub fn parse_ace_impl(value: &str) -> Result<AceImplChoice, AceImplError> {
    match value {
        "rust" => Ok(AceImplChoice::Rust),
        "auto" => Ok(AceImplChoice::Auto),
        "" => Err(AceImplError::new(
            "ace.impl/empty",
            "empty --ace-impl value; expected `rust` or `auto`",
        )),
        other => Err(AceImplError::new(
            "ace.impl/unknown",
            format!(
                "unknown --ace-impl value `{other}`; expected exact `rust` or `auto` \
                 (no alias or fallback)"
            ),
        )),
    }
}

/// Parse `--ace-impl` once from a CLI argument list, returning the resolved
/// [`AceImplSelection`] and the remaining arguments (with `--ace-impl` stripped).
///
/// Rules:
/// - Omitted -> [`AceImplChoice::Rust`] with [`AceImplOrigin::DefaultOmitted`]
///   (never probes the filesystem or environment to guess).
/// - Accepts `--ace-impl=rust|auto` and two-token `--ace-impl rust|auto`.
/// - Stops scanning options after `--` (the `--` token and everything after it
///   are preserved verbatim in remaining args).
/// - Rejects empty values (`--ace-impl=`), missing values (bare `--ace-impl`
///   at end or followed by another `--...` flag), unknown values, duplicate
///   flags (`ace.impl/duplicate`), and conflicting flags (`ace.impl/conflict`).
pub fn parse_ace_impl_args<I, S>(args: I) -> Result<(AceImplSelection, Vec<String>), AceImplError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let raw: Vec<String> = args.into_iter().map(|s| s.as_ref().to_string()).collect();
    let mut found: Option<AceImplChoice> = None;
    let mut rest = Vec::with_capacity(raw.len());
    let mut i = 0usize;
    let mut after_double_dash = false;

    while i < raw.len() {
        let arg = &raw[i];
        if after_double_dash {
            rest.push(arg.clone());
            i += 1;
            continue;
        }
        if arg == "--" {
            after_double_dash = true;
            rest.push(arg.clone());
            i += 1;
            continue;
        }
        if let Some(val) = arg.strip_prefix("--ace-impl=") {
            let parsed = parse_ace_impl(val)?;
            record_cli_choice(&mut found, parsed)?;
            i += 1;
            continue;
        }
        if arg == ACE_IMPL_FLAG {
            let Some(next) = raw.get(i + 1) else {
                return Err(AceImplError::new(
                    "ace.impl/missing-value",
                    "`--ace-impl` requires an explicit value (`rust` or `auto`)",
                ));
            };
            if next.is_empty() {
                return Err(AceImplError::new(
                    "ace.impl/empty",
                    "empty value after `--ace-impl`; expected `rust` or `auto`",
                ));
            }
            if next.starts_with("--") {
                return Err(AceImplError::new(
                    "ace.impl/missing-value",
                    format!(
                        "`--ace-impl` requires a value (`rust` or `auto`), got option `{next}`"
                    ),
                ));
            }
            let parsed = parse_ace_impl(next)?;
            record_cli_choice(&mut found, parsed)?;
            i += 2;
            continue;
        }
        rest.push(arg.clone());
        i += 1;
    }

    let selection = match found {
        Some(choice) => AceImplSelection {
            choice,
            origin: AceImplOrigin::CliFlag,
        },
        None => AceImplSelection::default_rust(),
    };
    Ok((selection, rest))
}

fn record_cli_choice(
    slot: &mut Option<AceImplChoice>,
    parsed: AceImplChoice,
) -> Result<(), AceImplError> {
    match *slot {
        None => {
            *slot = Some(parsed);
            Ok(())
        }
        Some(prev) if prev == parsed => Err(AceImplError::new(
            "ace.impl/duplicate",
            format!(
                "duplicate `{ACE_IMPL_FLAG}` option (`{}`); specify at most once",
                parsed.as_str()
            ),
        )),
        Some(prev) => Err(AceImplError::new(
            "ace.impl/conflict",
            format!(
                "conflicting `{ACE_IMPL_FLAG}` options: `{}` vs `{}`",
                prev.as_str(),
                parsed.as_str()
            ),
        )),
    }
}

/// Parse `--ace-impl` from CLI arguments together with an optional explicit
/// `AUTO_ACE_IMPL` environment value.
///
/// - If both CLI and env are absent -> default [`AceImplChoice::Rust`].
/// - If env is present, it is strictly parsed (empty or unknown is rejected).
/// - If both CLI and env are present and disagree -> named `ace.impl/conflict`.
/// - If both CLI and env are present and agree -> [`AceImplOrigin::CliFlag`].
pub fn parse_ace_impl_with_env<I, S>(
    args: I,
    env_value: Option<&str>,
) -> Result<(AceImplSelection, Vec<String>), AceImplError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let (cli_sel, rest) = parse_ace_impl_args(args)?;
    let env_choice = match env_value {
        Some(raw) => Some(parse_ace_impl(raw)?),
        None => None,
    };
    match (cli_sel.origin, env_choice) {
        (AceImplOrigin::CliFlag, Some(env_c)) if env_c != cli_sel.choice => Err(AceImplError::new(
            "ace.impl/conflict",
            format!(
                "CLI `{ACE_IMPL_FLAG}={}` conflicts with `{ACE_IMPL_ENV}={}`",
                cli_sel.choice.as_str(),
                env_c.as_str()
            ),
        )),
        (AceImplOrigin::CliFlag, _) => Ok((cli_sel, rest)),
        (AceImplOrigin::DefaultOmitted, Some(env_c)) => Ok((
            AceImplSelection {
                choice: env_c,
                origin: AceImplOrigin::EnvVar,
            },
            rest,
        )),
        (AceImplOrigin::DefaultOmitted, None) => Ok((cli_sel, rest)),
        (AceImplOrigin::EnvVar, _) => unreachable!("parse_ace_impl_args never emits EnvVar"),
    }
}

/// Validate explicit implementation identity received by a child process.
///
/// Unlike top-level host parsing, child processes MUST NOT fall back to a
/// default when identity is missing:
/// - Both `cli_value` and `env_value` absent -> `ace.impl/missing-identity`.
/// - Either invalid or empty -> `ace.impl/empty` / `ace.impl/unknown`.
/// - Both present and unequal -> `ace.impl/conflict`.
/// - If `expected` is provided and differs -> `ace.impl/identity-mismatch`.
pub fn verify_child_ace_impl(
    cli_value: Option<&str>,
    env_value: Option<&str>,
    expected: Option<AceImplChoice>,
) -> Result<AceImplChoice, AceImplError> {
    let parsed_cli = match cli_value {
        Some(v) => Some(parse_ace_impl(v)?),
        None => None,
    };
    let parsed_env = match env_value {
        Some(v) => Some(parse_ace_impl(v)?),
        None => None,
    };
    let actual = match (parsed_cli, parsed_env) {
        (None, None) => {
            return Err(AceImplError::new(
                "ace.impl/missing-identity",
                "child process requires explicit ACE implementation identity \
                 (`--ace-impl` and/or `AUTO_ACE_IMPL`); default omission is forbidden",
            ));
        }
        (Some(c), Some(e)) if c != e => {
            return Err(AceImplError::new(
                "ace.impl/conflict",
                format!(
                    "child process received conflicting implementation identities: \
                     argv=`{}` vs env=`{}`",
                    c.as_str(),
                    e.as_str()
                ),
            ));
        }
        (Some(c), _) => c,
        (None, Some(e)) => e,
    };
    if let Some(want) = expected {
        if actual != want {
            return Err(AceImplError::new(
                "ace.impl/identity-mismatch",
                format!(
                    "child process serves `{}` ({}) but received explicit identity `{}` ({})",
                    want.as_str(),
                    want.label(),
                    actual.as_str(),
                    actual.label()
                ),
            ));
        }
    }
    Ok(actual)
}

/// Orthogonal Gen1 build mode axis (PLAN-1449), recorded independently of
/// [`AceImplChoice`], [`AceEngineChoice`], and frontend configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AceGen1BuildMode {
    /// Not applicable (e.g. default RACE or non-Gen1 frontend check).
    None,
    /// PLAN-1449 direct AC -> Cranelift debug mode.
    Debug,
    /// PLAN-1449 A2R -> rustc/LLVM release mode.
    Release,
}

impl AceGen1BuildMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            AceGen1BuildMode::None => "none",
            AceGen1BuildMode::Debug => "debug",
            AceGen1BuildMode::Release => "release",
        }
    }
}

/// Strictly parse an orthogonal Gen1 build mode (`none`, `debug`, `release`).
pub fn parse_gen1_build_mode(value: &str) -> Result<AceGen1BuildMode, AceImplError> {
    match value {
        "none" => Ok(AceGen1BuildMode::None),
        "debug" => Ok(AceGen1BuildMode::Debug),
        "release" => Ok(AceGen1BuildMode::Release),
        "" => Err(AceImplError::new(
            "ace.gen1-mode/empty",
            "empty Gen1 build mode; expected `none`, `debug`, or `release`",
        )),
        other => Err(AceImplError::new(
            "ace.gen1-mode/unknown",
            format!("unknown Gen1 build mode `{other}`; expected `none`, `debug`, or `release`"),
        )),
    }
}

/// Full execution and isolation identity binding every independent axis:
/// implementation, execution engine, Gen1 build mode, frontend configuration,
/// tool identity/source/version, package, profile, generation, target, and ABI.
///
/// Sessions, caches, and restored artifacts MUST match every non-path axis
/// before reuse.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AceImplExecutionIdentity {
    pub schema: String,
    pub ace_impl: AceImplChoice,
    pub engine: String,
    pub gen1_build_mode: AceGen1BuildMode,
    pub frontend_config: String,
    pub tool_name: String,
    pub tool_source: String,
    pub tool_version: String,
    pub package_id: String,
    pub profile: String,
    pub generation: String,
    pub target: String,
    pub abi: String,
}

impl AceImplExecutionIdentity {
    /// Construct a new identity record with the frozen schema version and an
    /// explicit [`AceEngineChoice`].
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        ace_impl: AceImplChoice,
        engine: AceEngineChoice,
        gen1_build_mode: AceGen1BuildMode,
        frontend_config: impl Into<String>,
        tool_name: impl Into<String>,
        tool_source: impl Into<String>,
        tool_version: impl Into<String>,
        package_id: impl Into<String>,
        profile: impl Into<String>,
        generation: impl Into<String>,
        target: impl Into<String>,
        abi: impl Into<String>,
    ) -> Self {
        AceImplExecutionIdentity {
            schema: ACE_IMPL_IDENTITY_SCHEMA.to_string(),
            ace_impl,
            engine: engine.as_str().to_string(),
            gen1_build_mode,
            frontend_config: frontend_config.into(),
            tool_name: tool_name.into(),
            tool_source: tool_source.into(),
            tool_version: tool_version.into(),
            package_id: package_id.into(),
            profile: profile.into(),
            generation: generation.into(),
            target: target.into(),
            abi: abi.into(),
        }
    }

    /// Reject incomplete or malformed identity records before any lookup or write.
    pub fn validate(&self) -> Result<(), AceImplError> {
        if self.schema != ACE_IMPL_IDENTITY_SCHEMA {
            return Err(AceImplError::new(
                "ace.identity/schema",
                format!(
                    "unsupported identity schema `{}`; expected `{ACE_IMPL_IDENTITY_SCHEMA}`",
                    self.schema
                ),
            ));
        }
        let required: [(&str, &str); 10] = [
            ("engine", &self.engine),
            ("frontend_config", &self.frontend_config),
            ("tool_name", &self.tool_name),
            ("tool_source", &self.tool_source),
            ("tool_version", &self.tool_version),
            ("package_id", &self.package_id),
            ("profile", &self.profile),
            ("generation", &self.generation),
            ("target", &self.target),
            ("abi", &self.abi),
        ];
        for (axis, val) in required {
            if val.trim().is_empty() {
                return Err(AceImplError::new(
                    format!("ace.identity/missing-{axis}"),
                    format!("required identity axis `{axis}` is empty"),
                ));
            }
        }
        Ok(())
    }

    /// Verify that `self` (an observed artifact, cache entry, session handle,
    /// or child report) is strictly compatible with `expected` across every
    /// isolation axis.
    ///
    /// Returns a named axis-specific error code (`<prefix>/mismatch-<axis>`)
    /// on the first diverging axis.
    pub fn verify_compatible(
        &self,
        expected: &AceImplExecutionIdentity,
        prefix: &str,
    ) -> Result<(), AceImplError> {
        self.validate()?;
        expected.validate()?;

        if self.ace_impl != expected.ace_impl {
            return Err(AceImplError::new(
                format!("{prefix}/mismatch-ace_impl"),
                format!(
                    "implementation mismatch: expected `{}` ({}), found `{}` ({})",
                    expected.ace_impl.as_str(),
                    expected.ace_impl.label(),
                    self.ace_impl.as_str(),
                    self.ace_impl.label()
                ),
            ));
        }
        if self.gen1_build_mode != expected.gen1_build_mode {
            return Err(AceImplError::new(
                format!("{prefix}/mismatch-gen1_build_mode"),
                format!(
                    "Gen1 build mode mismatch: expected `{}`, found `{}`",
                    expected.gen1_build_mode.as_str(),
                    self.gen1_build_mode.as_str()
                ),
            ));
        }
        let axes: [(&str, &str, &str); 9] = [
            ("engine", &expected.engine, &self.engine),
            (
                "frontend_config",
                &expected.frontend_config,
                &self.frontend_config,
            ),
            ("tool_name", &expected.tool_name, &self.tool_name),
            ("tool_version", &expected.tool_version, &self.tool_version),
            ("package_id", &expected.package_id, &self.package_id),
            ("profile", &expected.profile, &self.profile),
            ("generation", &expected.generation, &self.generation),
            ("target", &expected.target, &self.target),
            ("abi", &expected.abi, &self.abi),
        ];
        for (axis, want, got) in axes {
            if want != got {
                return Err(AceImplError::new(
                    format!("{prefix}/mismatch-{axis}"),
                    format!("axis `{axis}` mismatch: expected `{want}`, found `{got}`"),
                ));
            }
        }
        Ok(())
    }

    /// Deterministic SHA-256 hex isolation key over all binding axes
    /// (excluding filesystem path `tool_source` so moved/rebuilt identical tools
    /// remain keyed by tool_version/digest while differing tools diverge).
    pub fn isolation_key(&self) -> String {
        let mut hasher = Sha256::new();
        for (k, v) in [
            ("schema", self.schema.as_str()),
            ("ace_impl", self.ace_impl.as_str()),
            ("engine", self.engine.as_str()),
            ("gen1_build_mode", self.gen1_build_mode.as_str()),
            ("frontend_config", self.frontend_config.as_str()),
            ("tool_name", self.tool_name.as_str()),
            ("tool_version", self.tool_version.as_str()),
            ("package_id", self.package_id.as_str()),
            ("profile", self.profile.as_str()),
            ("generation", self.generation.as_str()),
            ("target", self.target.as_str()),
            ("abi", self.abi.as_str()),
        ] {
            hasher.update(k.as_bytes());
            hasher.update(b"=");
            hasher.update((v.len() as u64).to_le_bytes());
            hasher.update(v.as_bytes());
            hasher.update(b"\n");
        }
        let digest = hasher.finalize();
        let mut hex = String::with_capacity(64);
        for b in digest {
            use std::fmt::Write as _;
            let _ = write!(&mut hex, "{b:02x}");
        }
        hex
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_ace_engine;

    fn sample_identity(choice: AceImplChoice) -> AceImplExecutionIdentity {
        AceImplExecutionIdentity::new(
            choice,
            AceEngineChoice::AceAV,
            AceGen1BuildMode::Debug,
            "rules-v1",
            "m5-ace-impl",
            "/abs/path/tool",
            "0.1.0+abc123",
            "pkg-deadbeef",
            "aac",
            "gen1",
            "aarch64-unknown-linux-gnu",
            "av-value/1",
        )
    }

    #[test]
    fn p1460_parse_ace_impl_omitted_defaults_to_rust() {
        let (sel, rest) = parse_ace_impl_args(["check", "--sample", "valid"]).expect("default");
        assert_eq!(sel.choice, AceImplChoice::Rust);
        assert_eq!(sel.origin, AceImplOrigin::DefaultOmitted);
        assert!(sel.choice.is_default());
        assert_eq!(sel.choice.as_str(), "rust");
        assert_eq!(sel.choice.label(), "RACE");
        assert_eq!(sel.choice.cli_arg(), "--ace-impl=rust");
        assert_eq!(rest, vec!["check", "--sample", "valid"]);
    }

    #[test]
    fn p1460_parse_ace_impl_valid_forms() {
        let (s1, r1) = parse_ace_impl_args(["--ace-impl=rust", "check"]).expect("=rust");
        assert_eq!(s1.choice, AceImplChoice::Rust);
        assert_eq!(s1.origin, AceImplOrigin::CliFlag);
        assert_eq!(r1, vec!["check"]);

        let (s2, r2) = parse_ace_impl_args(["check", "--ace-impl=auto"]).expect("=auto");
        assert_eq!(s2.choice, AceImplChoice::Auto);
        assert_eq!(s2.origin, AceImplOrigin::CliFlag);
        assert_eq!(s2.choice.label(), "AACE");
        assert_eq!(s2.choice.cli_arg(), "--ace-impl=auto");
        assert!(!s2.choice.is_default());
        assert_eq!(r2, vec!["check"]);

        let (s3, r3) = parse_ace_impl_args(["--ace-impl", "auto", "check"]).expect("two-token");
        assert_eq!(s3.choice, AceImplChoice::Auto);
        assert_eq!(s3.origin, AceImplOrigin::CliFlag);
        assert_eq!(r3, vec!["check"]);

        // `--` ends option parsing so literal `--ace-impl=auto` after `--` stays untouched.
        let (s4, r4) =
            parse_ace_impl_args(["check", "--", "--ace-impl=auto"]).expect("double-dash");
        assert_eq!(s4.choice, AceImplChoice::Rust);
        assert_eq!(s4.origin, AceImplOrigin::DefaultOmitted);
        assert_eq!(r4, vec!["check", "--", "--ace-impl=auto"]);
    }

    #[test]
    fn p1460_parse_ace_impl_rejects_unknown_empty_and_missing() {
        for bad in [
            "RUST", "AUTO", "Rust", "Auto", "race", "aace", "av", "autovm", " rust", "auto ",
            "both", "default",
        ] {
            let err = parse_ace_impl(bad).expect_err("must reject unknown");
            assert_eq!(err.code, "ace.impl/unknown", "for `{bad}`: {err:?}");
            assert!(err.message.contains(bad));
        }

        assert_eq!(parse_ace_impl("").unwrap_err().code, "ace.impl/empty");
        assert_eq!(
            parse_ace_impl_args(["--ace-impl="]).unwrap_err().code,
            "ace.impl/empty"
        );
        assert_eq!(
            parse_ace_impl_args(["--ace-impl", ""]).unwrap_err().code,
            "ace.impl/empty"
        );
        assert_eq!(
            parse_ace_impl_args(["--ace-impl"]).unwrap_err().code,
            "ace.impl/missing-value"
        );
        assert_eq!(
            parse_ace_impl_args(["--ace-impl", "--engine", "av"])
                .unwrap_err()
                .code,
            "ace.impl/missing-value"
        );
    }

    #[test]
    fn p1460_parse_ace_impl_rejects_duplicate_and_conflicting_flags() {
        let dup_rust = parse_ace_impl_args(["--ace-impl=rust", "--ace-impl=rust"]).unwrap_err();
        assert_eq!(dup_rust.code, "ace.impl/duplicate");

        let dup_auto = parse_ace_impl_args(["--ace-impl", "auto", "--ace-impl=auto"]).unwrap_err();
        assert_eq!(dup_auto.code, "ace.impl/duplicate");

        let conflict = parse_ace_impl_args(["--ace-impl=rust", "--ace-impl=auto"]).unwrap_err();
        assert_eq!(conflict.code, "ace.impl/conflict");

        let env_conflict = parse_ace_impl_with_env(["--ace-impl=rust"], Some("auto")).unwrap_err();
        assert_eq!(env_conflict.code, "ace.impl/conflict");

        let env_empty = parse_ace_impl_with_env(["check"], Some("")).unwrap_err();
        assert_eq!(env_empty.code, "ace.impl/empty");

        let env_unknown = parse_ace_impl_with_env(["check"], Some("aace")).unwrap_err();
        assert_eq!(env_unknown.code, "ace.impl/unknown");

        // Matching CLI + env succeeds and keeps CliFlag provenance.
        let (matched, _) =
            parse_ace_impl_with_env(["--ace-impl=auto"], Some("auto")).expect("matching");
        assert_eq!(matched.choice, AceImplChoice::Auto);
        assert_eq!(matched.origin, AceImplOrigin::CliFlag);

        // Env-only explicit selection succeeds with EnvVar provenance.
        let (env_only, _) = parse_ace_impl_with_env(["check"], Some("auto")).expect("env only");
        assert_eq!(env_only.choice, AceImplChoice::Auto);
        assert_eq!(env_only.origin, AceImplOrigin::EnvVar);
    }

    #[test]
    fn p1460_verify_child_ace_impl_rejects_missing_conflict_and_mismatch() {
        assert_eq!(
            verify_child_ace_impl(None, None, Some(AceImplChoice::Rust))
                .unwrap_err()
                .code,
            "ace.impl/missing-identity"
        );
        assert_eq!(
            verify_child_ace_impl(Some("rust"), Some("auto"), Some(AceImplChoice::Rust))
                .unwrap_err()
                .code,
            "ace.impl/conflict"
        );
        assert_eq!(
            verify_child_ace_impl(Some("auto"), Some("auto"), Some(AceImplChoice::Rust))
                .unwrap_err()
                .code,
            "ace.impl/identity-mismatch"
        );
        assert_eq!(
            verify_child_ace_impl(Some("rust"), Some("rust"), Some(AceImplChoice::Auto))
                .unwrap_err()
                .code,
            "ace.impl/identity-mismatch"
        );
        assert_eq!(
            verify_child_ace_impl(Some("rust"), Some("rust"), Some(AceImplChoice::Rust)),
            Ok(AceImplChoice::Rust)
        );
        assert_eq!(
            verify_child_ace_impl(Some("auto"), None, Some(AceImplChoice::Auto)),
            Ok(AceImplChoice::Auto)
        );
    }

    #[test]
    fn p1460_orthogonality_with_engine_gen1_mode_and_isolation_axes() {
        // Engine parsing stays backward compatible and refuses impl names.
        assert_eq!(parse_ace_engine("av"), Ok(AceEngineChoice::AceAV));
        assert_eq!(parse_ace_engine("ace-av"), Ok(AceEngineChoice::AceAV));
        assert!(parse_ace_engine("rust").is_err());
        assert!(parse_ace_engine("auto").is_err());

        // Gen1 build mode parsing is strictly orthogonal.
        assert_eq!(parse_gen1_build_mode("none"), Ok(AceGen1BuildMode::None));
        assert_eq!(parse_gen1_build_mode("debug"), Ok(AceGen1BuildMode::Debug));
        assert_eq!(
            parse_gen1_build_mode("release"),
            Ok(AceGen1BuildMode::Release)
        );
        assert_eq!(
            parse_gen1_build_mode("fast").unwrap_err().code,
            "ace.gen1-mode/unknown"
        );

        let rust_id = sample_identity(AceImplChoice::Rust);
        let auto_id = sample_identity(AceImplChoice::Auto);
        assert_ne!(rust_id.isolation_key(), auto_id.isolation_key());
        assert_eq!(
            auto_id
                .verify_compatible(&rust_id, "ace.cache")
                .unwrap_err()
                .code,
            "ace.cache/mismatch-ace_impl"
        );

        // Single-axis mutation on every isolation axis produces a distinct key and named error.
        let mut wrong_gen = rust_id.clone();
        wrong_gen.generation = "gen2".into();
        assert_ne!(rust_id.isolation_key(), wrong_gen.isolation_key());
        assert_eq!(
            wrong_gen
                .verify_compatible(&rust_id, "ace.cache")
                .unwrap_err()
                .code,
            "ace.cache/mismatch-generation"
        );

        let mut wrong_target = rust_id.clone();
        wrong_target.target = "x86_64-pc-windows-msvc".into();
        assert_ne!(rust_id.isolation_key(), wrong_target.isolation_key());
        assert_eq!(
            wrong_target
                .verify_compatible(&rust_id, "ace.cache")
                .unwrap_err()
                .code,
            "ace.cache/mismatch-target"
        );

        let mut wrong_abi = rust_id.clone();
        wrong_abi.abi = "win64/coff".into();
        assert_ne!(rust_id.isolation_key(), wrong_abi.isolation_key());
        assert_eq!(
            wrong_abi
                .verify_compatible(&rust_id, "ace.cache")
                .unwrap_err()
                .code,
            "ace.cache/mismatch-abi"
        );

        let mut wrong_mode = rust_id.clone();
        wrong_mode.gen1_build_mode = AceGen1BuildMode::Release;
        assert_ne!(rust_id.isolation_key(), wrong_mode.isolation_key());
        assert_eq!(
            wrong_mode
                .verify_compatible(&rust_id, "ace.cache")
                .unwrap_err()
                .code,
            "ace.cache/mismatch-gen1_build_mode"
        );

        let mut wrong_cfg = rust_id.clone();
        wrong_cfg.frontend_config = "rules-age-component-v1".into();
        assert_ne!(rust_id.isolation_key(), wrong_cfg.isolation_key());
        assert_eq!(
            wrong_cfg
                .verify_compatible(&rust_id, "ace.cache")
                .unwrap_err()
                .code,
            "ace.cache/mismatch-frontend_config"
        );

        // Identical axes (even with a relocated tool_source path) verify compatible.
        let mut relocated = rust_id.clone();
        relocated.tool_source = "/other/location/tool".into();
        assert_eq!(rust_id.isolation_key(), relocated.isolation_key());
        assert!(relocated.verify_compatible(&rust_id, "ace.cache").is_ok());
    }
}
