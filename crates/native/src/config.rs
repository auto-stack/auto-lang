//! Frozen identities, layers and budgets of the MIR-native backend
//! (PLAN-818 T-01 contract-decision.md; r1.1 note: 798's merged ABC wire
//! moved to `auto.abc.av-probe/2` — irrelevant to A09' keys, which bind
//! the MIR schema/semantics that stayed `/1`/`1`).

use ace_artifacts::schema::{LayerCoverage, LayerSpec, Regeneration};
use std::time::Duration;

/// Producer identity of this backend (store envelopes and keys).
pub const PRODUCER_ID: &str = "plan818/mir-native";
/// A09' layer: per-function relocatable COFF objects.
pub const COFF_SCHEMA: &str = "ac818/a09-coff/v1";
/// A10' layer: module link manifests and link receipts.
pub const LINK_SCHEMA: &str = "ac818/a10-link/v1";

/// The ONE admitted target triple — never the host triple silently.
pub const MN_TARGET: &str = "x86_64-pc-windows-msvc";

/// The fixed-test driver warms dev artifacts explicitly, then consumes them read-only.
pub(crate) fn native_runtime_build() -> Result<(&'static str, bool), crate::MnError> {
    match std::env::var("ACE_FIXED_TEST_RUNTIME_MODE").as_deref() {
        Ok("prepare-debug") => Ok(("runtime-dev", true)),
        Ok("run-debug") => Ok(("runtime-dev", false)),
        Err(std::env::VarError::NotPresent) => Ok(("runtime-release", true)),
        _ => Err(crate::MnError::Infra(
            "invalid ACE_FIXED_TEST_RUNTIME_MODE".into(),
        )),
    }
}

/// Private test ABI tag (NOT the PLAN-797 public AutoABI).
pub const MN_ABI: &str = "msvc-x64/priv-i32-bool-v1";
/// Backend identity tag (Cranelift family; the workspace lock pins the
/// exact version — key axis stays coarse on purpose).
pub const MN_BACKEND_TAG: &str = "cranelift/0.126";
/// Codegen flags frozen by the contract (opt_level/is_pic/cpu baseline).
pub const MN_FLAGS: &str = "opt=none,pic=false,cpu=baseline";
/// Runtime policy tag: trace intrinsics + trap exit contract.
pub const MN_RUNTIME_TAG: &str = "trace=hir.test.trace.v1,trapexit=70";

// ---- PLAN-1040: the Linux x86-64 ELF target (identity axes of its own) --

/// The frozen Linux target triple — a second admitted target, never the
/// host triple silently and never shared with the Windows cache axes.
pub const MN_TARGET_LINUX: &str = "x86_64-unknown-linux-gnu";
/// Private Linux ABI tag (System V carriers; same logical value surface
/// as `MN_ABI`, distinct identity axis).
pub const MN_ABI_LINUX: &str = "sysv-x64/priv-i32-bool-v1";
/// Runtime policy tag of the Linux lane: same trace/trap contract, exit
/// via the raw `exit_group` stub (no CRT).
pub const MN_RUNTIME_TAG_LINUX: &str = "trace=hir.test.trace.v1,trapexit=70,exit=exit_group-raw";
/// The raw process entry trampoline symbol of the linux support object
/// (linked as the ELF entry; aligns the stack, reads AT_PAGESZ into
/// `mn_pagesz`, then calls the Cranelift `ac_start` wrapper).
pub const LINUX_START_TRAMPOLINE: &str = "_start";
/// Writable page-size slot the `_start` trampoline fills from this
/// process's auxv (`AT_PAGESZ`); the Linux platform shim reads it.
pub const LINUX_PAGESZ_SYMBOL: &str = "mn_pagesz";
/// Raw-syscall stub symbols defined by the linux support object
/// (`mn_syscall1..6`: System V in, kernel ABI out, rcx/r11 clobbered).
pub const LINUX_SYSCALL_SYMBOLS: [&str; 6] = [
    "mn_syscall1",
    "mn_syscall2",
    "mn_syscall3",
    "mn_syscall4",
    "mn_syscall5",
    "mn_syscall6",
];
/// The Linux exit stub (`exit_group` via `mn_syscall1`; never returns).
pub const LINUX_EXIT_SYMBOL: &str = "mn_exit";
/// A09' ELF layer schema: per-function relocatable ELF64 objects
/// (distinct schema string from the COFF layer — restore can never mix).
pub const ELF_UNIT_SCHEMA: &str = "ac1040/a09-elf/v1";

// ---- PLAN-1385 (M3.5 S3a): the Linux AArch64 target — IDENTIFIED ONLY ---
//
// The three constants below are the IDENTITY of `aarch64-unknown-linux-gnu`.
// They exist so that no cache key, envelope header or manifest of the two
// delivered targets can ever address an AArch64 product and vice versa.
// Nothing is produced under them yet: object emission (S3b / PLAN-1390),
// the startup object and static link (S3c / PLAN-1391) and the runtime
// libraries (S3d) are each refused by name (`mn_target::TargetDesc`) until
// their owning plan delivers them. A delivering plan that freezes a
// different carrier shape bumps the tag it changes — it never reuses an
// identity that was refused.

/// The first admitted ARM target triple. Same OS and environment as the
/// PLAN-1040 target, a different CPU: the two never share a cache axis.
pub const MN_TARGET_LINUX_AARCH64: &str = "aarch64-unknown-linux-gnu";
/// Private ABI tag reserved for the Linux AArch64 lane. The EXTERNAL C ABI
/// (AAPCS64) is listed separately by `mn_target::TargetDesc::external_c_abi`;
/// this tag names the mn-private carrier ABI, whose rules S3b delivers.
pub const MN_ABI_LINUX_AARCH64: &str = "aapcs64/priv-i32-bool-v1";
/// Runtime policy tag reserved for the Linux AArch64 lane — the same
/// trace/trap/raw-`exit_group` contract as the x86-64 Linux lane. The
/// `target` axis keeps the two lanes apart; the runtime itself is S3d's.
pub const MN_RUNTIME_TAG_LINUX_AARCH64: &str =
    "trace=hir.test.trace.v1,trapexit=70,exit=exit_group-raw";

/// Exit code of the frozen experiment trap path (landed contract).
pub const TRAP_EXIT_CODE: i32 = 70;
/// PLAN-1165 B-3: a guard failure inside a stateful function returns
/// `STATUS_TRAP_BASE - reason` instead of ending the process.
pub const STATUS_TRAP_BASE: i32 = -1000;
/// A language-level failure (`LangFail`) inside a stateful function. Far
/// below the trap range so `STATUS_TRAP_BASE - reason` can never collide
/// with it for any bounded reason.
pub const STATUS_LANG_FAIL: i32 = -2000;
/// Startup wrapper symbol (landed experiment contract).
pub const START_SYMBOL: &str = "ac_start";

// ---- PLAN-947 console lane (console/1 on the native backend) -----------

/// Exit code of the console-lane resource rejection (per-call or
/// cumulative console/1 budget exceeded, or provider write failure).
/// Distinct from the frozen trap exit 70; console corpus entry results
/// keep away from both codes by contract.
pub const CONSOLE_REJECT_EXIT_CODE: i32 = 71;
/// PLAN-1170 (T-03 review): exit code of an UNCAUGHT language error on the
/// language routes. Only the language-error report helpers produce it
/// (`mn_lang_error_report`, the cell lanes' pending exit,
/// `mn_sched_lang_report` / `mn_sched_lang_fail`); the guest's own
/// `ExitProcess`-shaped paths never do, so the worker never has to decide
/// `lang.error` from stderr text alone (70 stays the frozen trap exit).
pub const LANG_ERROR_EXIT_CODE: i32 = 73;
/// PLAN-1170 (round-2 review): the prefix of the trailer line every
/// language-error exit helper prints as the LAST stderr line, immediately
/// before `ExitProcess(LANG_ERROR_EXIT_CODE)`. The full line is
/// `MN-LANG-EXIT <nonce>` with the per-request nonce as 16 lowercase hex
/// digits (`lang_error_trailer_line`); the worker classifies `lang.error`
/// only when exit == 73 AND the last non-empty stderr line equals that
/// line for the nonce IT generated for the request. Twin prefix const of
/// the no_std scheduler runtime: `LANG_ERROR_TRAILER_PREFIX` in
/// `ace-sched-runtime/src/lib.rs`.
pub const LANG_ERROR_TRAILER_PREFIX: &[u8] = b"MN-LANG-EXIT ";
/// The trailer line (with its line end) a language-error exit writes for
/// `nonce` — the same bytes for the same nonce on every lane.
pub fn lang_error_trailer_line(nonce: u64) -> String {
    let prefix = std::str::from_utf8(LANG_ERROR_TRAILER_PREFIX).unwrap_or_default();
    format!("{prefix}{nonce:016x}\n")
}

/// PLAN-1170 (T-03, round-2 review): the message of an uncaught language
/// error a native language run reported through the language-error
/// transport, or `None` when the run did not end in it. It lives here (not
/// in the worker binary) so the native crate's real-PE tests drive the very
/// classifier the worker uses.
///
/// The transport is exit 73 AND the trailer line naming `nonce`
/// (`MN-LANG-EXIT <16 lowercase hex digits>`, `lang_error_trailer_line`) as
/// the last non-empty stderr line: every language-error exit helper writes
/// the message line, then the trailer, then leaves through
/// `ExitProcess(73)`, so no guest code runs after the trailer. The nonce is
/// the worker's per-request secret (it exists only in the worker and in the
/// emitted object / runtime) — a guest can forge neither the trailer nor
/// the exit, so a forged message line over a returned 73 stays a plain
/// exit. The message is the NEAREST stderr line before the trailer that
/// carries a transport prefix, with the prefix removed: the cell lanes
/// print the message when the entry returns and then run their own exit
/// audit, whose fixed-format summary lines (`MN-COLL …`, `SUMMARY …`, …)
/// sit between the message and the trailer; no guest code runs there, so
/// the nearest transport line is the helper's. Guest output BEFORE the
/// message is fine; a trailer anywhere but last, a missing or mismatching
/// trailer, any other exit (70 with a trailer included), a zero nonce or no
/// transport line before the trailer is a plain exit.
pub fn language_run_error(exit_code: Option<i32>, stderr: &[u8], nonce: u64) -> Option<String> {
    const TRANSPORTS: [&[u8]; 2] = [b"MN-LANG-ERROR: ", b"sched: "];
    if exit_code != Some(LANG_ERROR_EXIT_CODE) || nonce == 0 {
        return None;
    }
    let trailer = lang_error_trailer_line(nonce);
    let mut lines: Vec<&[u8]> = stderr
        .split(|b| *b == b'\n')
        .map(|line| line.trim_ascii_end())
        .filter(|line| !line.is_empty())
        .collect();
    if lines.pop()? != trailer.trim_ascii_end().as_bytes() {
        return None;
    }
    for line in lines.iter().rev() {
        let Some(prefix) = TRANSPORTS.iter().find(|p| line.starts_with(p)) else {
            continue;
        };
        let body = &line[prefix.len()..];
        return Some(String::from_utf8_lossy(body.trim_ascii_end()).into_owned());
    }
    None
}

/// PLAN-1164 (D-1144-04): authenticate a native runtime trap line on stderr
/// (`MN-LANG-TRAP <16-hex-nonce> <mn.trap.*>`) paired with exit 70.
/// Unauthenticated or mismatched-nonce lines are ignored so guest output
/// cannot forge a runtime trap diagnosis.
pub fn language_run_trap(exit_code: Option<i32>, stderr: &[u8], nonce: u64) -> Option<String> {
    const ALLOWED: &[&str] = &[
        "mn.trap.list-index",
        "mn.trap.int-overflow",
        "mn.trap.div-by-zero",
        "mn.trap.dyn-type",
        "mn.trap.object-missing",
        "mn.trap.object-cycle",
        "mn.trap.object-duplicate",
        "mn.trap.global-moved",
        "mn.trap.variant-arm",
        "mn.trap.resource",
    ];
    if exit_code != Some(TRAP_EXIT_CODE) || nonce == 0 {
        return None;
    }
    let prefix = format!("MN-LANG-TRAP {nonce:016x} ");
    let mut found: Option<String> = None;
    for raw in stderr.split(|b| *b == b'\n') {
        let Ok(line) = std::str::from_utf8(raw.trim_ascii_end()) else {
            continue;
        };
        let Some(kind) = line.strip_prefix(&prefix) else {
            continue;
        };
        if !ALLOWED.contains(&kind) || found.replace(kind.to_string()).is_some() {
            return None;
        }
    }
    found
}

/// PLAN-1164 (T-03): authenticate a language-lane text/object result frame on
/// stderr (`MN-LANG-RESULT <16-hex-nonce> <text|object> <hex-utf8>`) paired
/// with exit 0. Separate from guest `stdout` so `print(...)` and returned
/// values are observed independently.
pub fn language_run_result(
    exit_code: Option<i32>,
    stderr: &[u8],
    nonce: u64,
) -> Option<(String, String)> {
    if exit_code != Some(0) || nonce == 0 {
        return None;
    }
    let prefix = format!("MN-LANG-RESULT {nonce:016x} ");
    let mut found: Option<(String, String)> = None;
    for raw in stderr.split(|b| *b == b'\n') {
        let Ok(line) = std::str::from_utf8(raw.trim_ascii_end()) else {
            continue;
        };
        let Some(rest) = line.strip_prefix(&prefix) else {
            continue;
        };
        let (channel, hex) = rest.split_once(' ')?;
        if !matches!(channel, "text" | "object") || hex.len() % 2 != 0 {
            return None;
        }
        let mut bytes = Vec::with_capacity(hex.len() / 2);
        let raw_hex = hex.as_bytes();
        let mut i = 0;
        while i < raw_hex.len() {
            let hi = (raw_hex[i] as char).to_digit(16)?;
            let lo = (raw_hex[i + 1] as char).to_digit(16)?;
            bytes.push(((hi << 4) | lo) as u8);
            i += 2;
        }
        let text = String::from_utf8(bytes).ok()?;
        if found.replace((channel.to_string(), text)).is_some() {
            return None;
        }
    }
    found
}

/// Strip authenticated internal `MN-LANG-RESULT` / `MN-LANG-TRAP` transport
/// lines from stderr before exposing guest stderr bytes.
pub fn strip_lang_transport_lines(stderr: &[u8], nonce: u64) -> Vec<u8> {
    if nonce == 0 {
        return stderr.to_vec();
    }
    let res_prefix = format!("MN-LANG-RESULT {nonce:016x} ");
    let trap_prefix = format!("MN-LANG-TRAP {nonce:016x} ");
    let mut out = Vec::with_capacity(stderr.len());
    for chunk in stderr.split_inclusive(|b| *b == b'\n') {
        if let Ok(line) = std::str::from_utf8(chunk) {
            if line.starts_with(&res_prefix) || line.starts_with(&trap_prefix) {
                continue;
            }
        }
        out.extend_from_slice(chunk);
    }
    out
}
/// The console shim symbol every console unit's HostCall emission
/// targets; defined once per console link by the shim object (kernel32
/// GetStdHandle/WriteFile + the cumulative run-byte counter).
pub const CONSOLE_WRITE_SYMBOL: &str = "mn_console_write";
/// Cumulative console output counter (writable data symbol in the shim).
pub const CONSOLE_RUN_BYTES_SYMBOL: &str = "mn_console_run_bytes";
/// Unit-local console staging scratch (fill→dispatch window holds no
/// guest call; one private copy per emitted console unit).
pub const CONSOLE_SCRATCH_SYMBOL: &str = "mn_console_scratch";

// ---- PLAN-891 typed-data ABI / transport identities (freeze T-02) -------
//
// An INDEPENDENT, versioned mn-private typed ABI — deliberately NOT the
// scalar `MN_ABI` above and NOT the PLAN-797 public AutoABI. Six logical
// scalars (i32/bool/i64/u64/f32/f64) cross as integer bit carriers:
// I32/Bool/F32 ride I32 (low 32 bits, 4-byte frame/storage width), I64/
// U64/F64 ride I64 (8 bytes). F32/F64 are OPAQUE bit patterns end to end
// — no float arithmetic, formatting or widening anywhere in the channel.

/// Private typed-data ABI tag (PLAN-891 §2 freeze).
pub const TYPED_ABI: &str = "msvc-x64/priv-typed-data-v1";
/// Runtime policy tag of the typed wrapper/helper channel.
pub const TYPED_RUNTIME_TAG: &str =
    "typed-frames=mn891.typed.frames/v1,helper=ace-typed-entry-runtime";
/// Store schema of the cached typed wrapper object.
pub const TYPED_WRAPPER_SCHEMA: &str = "ac891/typed-wrapper/v1";
/// Typed export symbol domain (isolated from the scalar `ac8.` domain).
pub const TYPED_SYMBOL_PREFIX: &str = "ac9";
/// One-shot stdin request frame cap (header + payload + hash).
pub const TYPED_MAX_FRAME_BYTES: usize = 256 * 1024;
/// Typed argument payload cap (checked BEFORE any allocation).
pub const TYPED_MAX_ARGS_BYTES: usize = 64 * 1024;

/// Logical MIR schema/semantics axes consumed from the 798 surface.
pub const MIR_SCHEMA_AXIS: &str = "auto.mir.av-probe/1";
pub const MIR_SEMANTICS_AXIS: &str = "1";

// ---- frozen native-side budgets (contract-decision §7.2) ----------------

pub const MAX_INPUT_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_COFF_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_REQUEST_OBJECTS_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_LINK_INPUT_BYTES: usize = 128 * 1024 * 1024;
pub const STREAM_CAP: usize = 1024 * 1024;
pub const METADATA_CAP: usize = 4 * 1024 * 1024;
pub const PAGE_BYTES: usize = 256 * 1024;
pub const BUILD_BUDGET: Duration = Duration::from_secs(60);
pub const RUN_BUDGET: Duration = Duration::from_secs(5);
pub const REQUEST_BUDGET: Duration = Duration::from_secs(70);

// ---- store layers (independent producer namespace) -----------------------

pub const COFF_LAYER: LayerSpec = LayerSpec {
    id: "A09",
    name: "backend-object (plan818 per-function COFF units)",
    schema_id: COFF_SCHEMA,
    producer: PRODUCER_ID,
    consumers: &["plan818 link driver", "plan818 worker restore"],
    key_inputs: &[
        "producer",
        "owner-module",
        "unit",
        "profile",
        "unit-semantic-fp",
        "mir-schema",
        "mir-semantics",
        "backend",
        "target",
        "flags",
        "abi",
        "runtime",
    ],
    ref_kinds: &["required-data", "provenance"],
    storage: "one relocatable COFF per function unit, paged <=256KiB (LayoutData carrier)",
    residency: "restored objects are structurally admitted (COFF + sha/len bind) before link",
    regeneration: Regeneration::FromUpstreamRecipe,
    coverage: LayerCoverage::Codec,
};

/// PLAN-1040: A09-ELF layer — per-function relocatable ELF64 objects of
/// the Linux x86-64 target (its own layer id/schema, so a COFF artifact
/// can never be addressed by an ELF key or the reverse).
pub const ELF_UNIT_LAYER: LayerSpec = LayerSpec {
    id: "A09E",
    name: "backend-object (plan1040 per-function ELF64 units)",
    schema_id: ELF_UNIT_SCHEMA,
    producer: PRODUCER_ID,
    consumers: &["plan1040 linux console lane", "plan1040 elf restore"],
    key_inputs: &[
        "producer",
        "owner-module",
        "unit",
        "unit-semantic-fp",
        "mir-schema",
        "mir-semantics",
        "backend",
        "target",
        "flags",
        "abi",
        "runtime",
    ],
    ref_kinds: &["required-data", "provenance"],
    storage: "one relocatable ELF64 per function unit, paged <=256KiB (LayoutData carrier)",
    residency: "restored objects are structurally admitted (ELF + sha/len bind) before link",
    regeneration: Regeneration::FromUpstreamRecipe,
    coverage: LayerCoverage::Codec,
};

pub const LINK_LAYER: LayerSpec = LayerSpec {
    id: "A10",
    name: "link manifest (plan818 module closures)",
    schema_id: LINK_SCHEMA,
    producer: PRODUCER_ID,
    consumers: &["plan818 link driver", "plan818 worker restore"],
    key_inputs: &[
        "producer",
        "owner-module",
        "entry",
        "unit-fps",
        "link-inputs",
        "abi",
        "entry-symbol",
    ],
    ref_kinds: &["required-data"],
    storage: "one manifest per closure composition (LayoutData carrier)",
    residency: "manifest binds unit artifact ids + tool identities; restore admits before link",
    regeneration: Regeneration::FromUpstreamRecipe,
    coverage: LayerCoverage::Codec,
};

/// PLAN-891 typed wrapper layer: the signature-shaped startup wrapper is a
/// RESIDENT product cached by (abi, entry symbol, signature id, target,
/// flags, transport, helper library identity) — never by argument values
/// or nonces (a same-signature rerun produces nothing).
pub const TYPED_WRAPPER_LAYER: LayerSpec = LayerSpec {
    id: "A16",
    name: "backend-object (plan891 typed startup wrappers)",
    schema_id: TYPED_WRAPPER_SCHEMA,
    producer: PRODUCER_ID,
    consumers: &["plan891 typed pipeline", "plan891 worker restore"],
    key_inputs: &[
        "producer",
        "schema",
        "abi",
        "entry-symbol",
        "sig-id",
        "target",
        "flags",
        "transport",
        "helper-library",
    ],
    ref_kinds: &["required-data"],
    storage: "one relocatable COFF wrapper per typed signature (LayoutData carrier)",
    residency: "restored wrappers are structurally admitted (COFF + sha/len bind) before link",
    regeneration: Regeneration::FromUpstreamRecipe,
    coverage: LayerCoverage::Codec,
};

/// PLAN-1017: the source-memo schema — a content-addressed
/// source→link-manifest pointer keyed by the FULL compile-request identity
/// (source sha256 + entry + capabilities + the pipeline identity axes).
pub const SOURCE_MEMO_SCHEMA: &str = "ac818/a17-source-memo/v1";

/// PLAN-1017: the A17 source memo. A hit does NOT recompile the source:
/// it restores the recorded link manifest and re-admits every unit from
/// its bytes through the SAME admission discipline the worker restore
/// uses (identity axes + sha/len binding), then re-links and runs. The
/// memo never re-trusts a "verified" flag and never bypasses admission;
/// a missing unit, toolchain drift (manifest link axes vs the current
/// identities) or a foreign/corrupt carrier is a clean miss back to the
/// full pipeline. The pipeline identity axes in the key mean a semantic
/// frontend/lowering change MUST bump one of the axes constants — the
/// same re-keying discipline the CTE engine identity carries.
pub const SOURCE_MEMO_LAYER: LayerSpec = LayerSpec {
    id: "A17",
    name: "source-memo (plan1017 source→manifest pointer)",
    schema_id: SOURCE_MEMO_SCHEMA,
    producer: PRODUCER_ID,
    consumers: &["plan1017 mn driver hot path", "plan818 mn-worker case-run"],
    key_inputs: &[
        "producer",
        "schema",
        "src-sha256",
        "entry",
        "caps",
        "pipeline",
    ],
    ref_kinds: &["required-data"],
    storage: "one memo per compile-request identity (LayoutData carrier)",
    residency: "memo binds one link-manifest artifact id; restore admits before link",
    regeneration: Regeneration::FromUpstreamRecipe,
    coverage: LayerCoverage::Codec,
};

#[cfg(test)]
mod status_word_tests {
    use super::{
        language_run_result, language_run_trap, strip_lang_transport_lines, STATUS_LANG_FAIL,
        STATUS_TRAP_BASE, TRAP_EXIT_CODE,
    };

    #[test]
    fn the_lang_fail_word_never_collides_with_a_guard_status() {
        assert_eq!(STATUS_LANG_FAIL, -2000);
        for reason in 0..=200u32 {
            let guard = STATUS_TRAP_BASE - reason as i32;
            assert_ne!(guard, STATUS_LANG_FAIL, "reason {reason} collides");
            assert!(guard < 0);
        }
    }

    #[test]
    fn language_run_result_authenticates_nonce_and_strips_transport() {
        let nonce = 0x1234_5678_9abc_def0_u64;
        // "hello" = 68656c6c6f
        let stderr = format!("guest err\nMN-LANG-RESULT {nonce:016x} text 68656c6c6f\nMN-COLL live=0\n");
        assert_eq!(
            language_run_result(Some(0), stderr.as_bytes(), nonce),
            Some(("text".into(), "hello".into()))
        );
        // Wrong nonce, zero nonce, or non-zero exit must never authenticate.
        assert_eq!(language_run_result(Some(0), stderr.as_bytes(), nonce ^ 1), None);
        assert_eq!(language_run_result(Some(0), stderr.as_bytes(), 0), None);
        assert_eq!(language_run_result(Some(1), stderr.as_bytes(), nonce), None);
        // Object channel round-trips UTF-8.
        let obj_hex = "7b613a20312c20623a20327d"; // {a: 1, b: 2}
        let obj_stderr = format!("MN-LANG-RESULT {nonce:016x} object {obj_hex}\n");
        assert_eq!(
            language_run_result(Some(0), obj_stderr.as_bytes(), nonce),
            Some(("object".into(), "{a: 1, b: 2}".into()))
        );
        // Transport stripping removes only the authenticated line.
        let stripped = strip_lang_transport_lines(stderr.as_bytes(), nonce);
        assert_eq!(String::from_utf8(stripped).unwrap(), "guest err\nMN-COLL live=0\n");
    }

    #[test]
    fn language_run_trap_authenticates_nonce_and_rejects_unknown_or_forged() {
        let nonce = 0xfedc_ba98_7654_3210_u64;
        let stderr = format!("MN-COLL-TRAP code=21\nMN-LANG-TRAP {nonce:016x} mn.trap.list-index\n");
        assert_eq!(
            language_run_trap(Some(TRAP_EXIT_CODE), stderr.as_bytes(), nonce),
            Some("mn.trap.list-index".into())
        );
        assert_eq!(language_run_trap(Some(0), stderr.as_bytes(), nonce), None);
        assert_eq!(language_run_trap(Some(TRAP_EXIT_CODE), stderr.as_bytes(), nonce ^ 1), None);
        let bogus = format!("MN-LANG-TRAP {nonce:016x} mn.trap.bogus\n");
        assert_eq!(language_run_trap(Some(TRAP_EXIT_CODE), bogus.as_bytes(), nonce), None);
    }
}
