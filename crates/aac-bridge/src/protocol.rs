use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::time::Duration;

pub const REQUEST_CAP: usize = ace_av_core::contract::MAX_ABC_INPUT_BYTES;
pub const RESPONSE_CAP: usize = ace_native::config::MAX_REQUEST_OBJECTS_BYTES;
pub const BUILD_BUDGET: Duration = Duration::from_secs(5);
pub const HOSTED_BUILD_BUDGET: Duration = Duration::from_secs(180);
pub const CT_BUDGET: Duration = Duration::from_secs(10);
/// PLAN-1142 T-03: the object-generation ceiling for one ABC, by the ABC's
/// own size. Small inputs keep `BUILD_BUDGET`. The tiers were measured on the
/// bridge stage alone: decoding and AV admission take under 20 ms, and native
/// code generation grows faster than linearly (about n^1.8) —
/// 240 KB: 1.7 s, 510 KB: 5.8 s, 1,020 KB: 19.7 s — so each tier leaves
/// about 2.5x that measured time, and the last one is the hard cap (below
/// the hosted budget). The parent's process wall and the worker's execution
/// budget share this rule, and both stay subject to the caller's remaining
/// deadline. Only AAC object generation is scaled: the linker, CT and hosted
/// budgets keep their own.
pub const BUILD_BUDGET_TIERS: [(usize, Duration); 4] = [
    (300_000, BUILD_BUDGET),
    (600_000, Duration::from_secs(15)),
    (1_250_000, Duration::from_secs(48)),
    (usize::MAX, Duration::from_secs(150)),
];
pub const TARGET: &str = ace_native::config::MN_TARGET;

const HEADER_BYTES: usize = 44;
// ABC and relocatable COFF are binary tails. Metadata has its own independent
// bound so a response-sized document cannot be handed to the JSON decoder
// while accommodating multi-hundred-unit compiler closures (~1,500+ units).
const MAX_METADATA_BYTES: usize = 2 * 1024 * 1024;
pub(crate) const REQUEST_MAGIC: [u8; 4] = *b"AQ01";
pub(crate) const RESPONSE_MAGIC: [u8; 4] = *b"AR01";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    NativeObjects,
    NativeCollections,
    NativeHostedCollections,
    NativeScheduler,
    CompileTime,
}

impl Mode {
    /// The object-generation ceiling of this mode for an ABC of `abc_bytes`.
    pub fn build_budget(self, abc_bytes: usize) -> Duration {
        match self {
            Self::NativeObjects | Self::NativeCollections => BUILD_BUDGET_TIERS
                .iter()
                .find(|(limit, _)| abc_bytes <= *limit)
                .map(|(_, budget)| *budget)
                .unwrap_or(BUILD_BUDGET),
            _ => self.budget(),
        }
    }

    pub fn budget(self) -> Duration {
        match self {
            Self::NativeObjects | Self::NativeCollections | Self::NativeScheduler => BUILD_BUDGET,
            Self::NativeHostedCollections => HOSTED_BUILD_BUDGET,
            Self::CompileTime => CT_BUDGET,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Domains {
    pub build: String,
    pub host: String,
    pub target: String,
    pub abi: String,
    pub execution: String,
}

impl Domains {
    /// Native Spark services are local. No cross-target execution or PE runtime.
    pub fn spark(mode: Mode) -> Option<Self> {
        let target = ace_native::mn_target::TargetDesc::LINUX_AARCH64;
        let (abi, execution) = match mode {
            Mode::CompileTime => ("av-value/1", "hosted-av"),
            Mode::NativeObjects => (target.abi_tag(), "native-object"),
            Mode::NativeCollections => (ace_native::collections_lower::ABI, "native-object"),
            Mode::NativeHostedCollections => (
                ace_native::collections_lower::ABI,
                "native-hosted-collections",
            ),
            _ => return None,
        };
        Some(Self {
            build: target.triple().into(),
            host: target.triple().into(),
            target: target.triple().into(),
            abi: abi.into(),
            execution: execution.into(),
        })
    }

    /// The existing native-object service on a local GNU AMD64 host.
    /// Scheduler, collections, CT and hosted requests have no AMD64 route.
    pub fn linux_amd64(mode: Mode) -> Option<Self> {
        let target = ace_native::mn_target::TargetDesc::LINUX_X86_64;
        (mode == Mode::NativeObjects).then(|| Self {
            build: target.triple().into(),
            host: target.triple().into(),
            target: target.triple().into(),
            abi: target.abi_tag().into(),
            execution: "native-object".into(),
        })
    }

    pub fn windows(mode: Mode) -> Self {
        let (abi, execution) = match mode {
            Mode::NativeObjects => (ace_native::config::MN_ABI, "native-object"),
            Mode::NativeCollections => (ace_native::collections_lower::ABI, "native-object"),
            Mode::NativeHostedCollections => (
                ace_native::collections_lower::ABI,
                "native-hosted-collections",
            ),
            Mode::NativeScheduler => ("mn.sched.runtime/1", "native-object"),
            Mode::CompileTime => ("av-value/1", "hosted-av"),
        };
        Self {
            build: TARGET.into(),
            host: TARGET.into(),
            target: TARGET.into(),
            abi: abi.into(),
            execution: execution.into(),
        }
    }
}

pub type RequestId = [u8; 16];

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputIdentity {
    pub source: [u8; 32],
    pub grammar: [u8; 32],
    pub passes: [u8; 32],
    pub stdlib: [u8; 32],
    pub dependencies: [u8; 32],
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireGlobal {
    pub name: String,
    pub ty: u32,
    pub mutable: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub id: RequestId,
    pub mode: Mode,
    pub domains: Domains,
    pub inputs: InputIdentity,
    pub owner: String,
    pub mir_schema: String,
    pub options: Options,
    pub capabilities: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_provider: Option<[u8; 32]>,
    pub globals: Vec<WireGlobal>,
    pub initializers: Vec<u32>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    /// The remaining budget of the caller's existing request (or CT root).
    pub remaining_ms: u32,
    /// PLAN-1142: bake the PLAN-919 observation switch into the entry wrapper
    /// (the native runtime then writes its resource events to stderr). Off by
    /// default and left out of the wire when off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub observe_lifecycle: bool,
    /// Per-request language-lane nonce installed via `mn_coll_set_lang_nonce`
    /// before the entry runs (`0` disables the authenticated result/trap channel).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub lang_nonce: u64,
}

fn is_zero(v: &u64) -> bool {
    *v == 0
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureKind {
    Admission,
    Language,
    Resource,
    Cancelled,
    Tool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Failure {
    pub kind: FailureKind,
    pub code: String,
    pub message: String,
    pub span: Option<SourceSpan>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceSpan {
    pub function: u32,
    pub start: u32,
    pub end: u32,
}

impl From<ace_av_core::SpanInfo> for SourceSpan {
    fn from(span: ace_av_core::SpanInfo) -> Self {
        Self {
            function: span.func,
            start: span.start,
            end: span.end,
        }
    }
}

impl Failure {
    pub(crate) fn new(
        kind: FailureKind,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            code: code.into(),
            message: message.into(),
            span: None,
        }
    }

    pub(crate) fn admission(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(FailureKind::Admission, code, message)
    }

    pub(crate) fn resource(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(FailureKind::Resource, code, message)
    }

    pub(crate) fn tool(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(FailureKind::Tool, code, message)
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for Failure {}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    I32(i32),
    I64(i64),
    U64(u64),
    I8(i8),
    U8(u8),
    U32(u32),
    F32Bits(u32),
    F64Bits(u64),
    Bool(bool),
    Char(char),
    Nil,
    Unit,
    Text { len: u32 },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CtFacts {
    pub steps: u64,
    pub peak_slot_bytes: u64,
    pub root_frames: u64,
    pub live_text: u64,
    pub foreign_calls: u64,
    pub read_set: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Object {
    pub symbol: String,
    pub imports: Vec<(String, String)>,
    pub len: u32,
    pub hash: [u8; 32],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativeRuntime {
    None,
    Text,
    Collections,
    Scheduler,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum Outcome {
    Objects {
        entry: String,
        units: Vec<Object>,
        wrapper: Object,
        runtime: NativeRuntime,
    },
    Value {
        value: Value,
        facts: CtFacts,
    },
    Failure {
        error: Failure,
    },
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Response {
    pub id: RequestId,
    pub request_hash: [u8; 32],
    pub outcome: Outcome,
}

#[derive(Debug)]
pub(crate) struct Frame<T> {
    pub metadata: T,
    pub bytes: Vec<u8>,
    pub hash: [u8; 32],
}

fn lengths(metadata: usize, payload: usize, cap: usize) -> Result<(), Failure> {
    if metadata > MAX_METADATA_BYTES
        || metadata
            .checked_add(payload)
            .and_then(|len| len.checked_add(HEADER_BYTES))
            .is_none_or(|len| len > cap)
    {
        return Err(Failure::resource(
            "bridge.frame-size",
            format!("metadata {metadata} B and payload {payload} B exceed the frame budget"),
        ));
    }
    Ok(())
}

fn read_exact(input: &mut impl Read, bytes: &mut [u8]) -> Result<(), Failure> {
    input.read_exact(bytes).map_err(|error| {
        if error.kind() == io::ErrorKind::UnexpectedEof {
            Failure::admission(
                "bridge.frame-truncated",
                "frame ended before its declared length",
            )
        } else {
            Failure::tool("bridge.read", error.to_string())
        }
    })
}

fn body_hash(metadata: &[u8], payload: &[u8]) -> [u8; 32] {
    let mut hash = blake3::Hasher::new();
    hash.update(&(metadata.len() as u32).to_le_bytes());
    hash.update(&(payload.len() as u32).to_le_bytes());
    hash.update(metadata);
    hash.update(payload);
    *hash.finalize().as_bytes()
}

pub(crate) fn read_frame<T: DeserializeOwned>(
    mut input: impl Read,
    magic: [u8; 4],
    cap: usize,
) -> Result<Frame<T>, Failure> {
    let frame = read_frame_stream(&mut input, magic, cap)?;
    if input
        .read(&mut [0; 1])
        .map_err(|error| Failure::tool("bridge.read", error.to_string()))?
        != 0
    {
        return Err(Failure::admission(
            "bridge.frame-trailing",
            "one exchange permits exactly one frame",
        ));
    }
    Ok(frame)
}

/// Read one exact length-prefixed frame from a persistent multi-frame stream
/// without waiting for EOF after the frame payload.
pub(crate) fn read_frame_stream<T: DeserializeOwned>(
    mut input: impl Read,
    magic: [u8; 4],
    cap: usize,
) -> Result<Frame<T>, Failure> {
    let mut header = [0; HEADER_BYTES];
    read_exact(&mut input, &mut header)?;
    if header[..4] != magic {
        return Err(Failure::admission(
            "bridge.frame-version",
            "unknown service frame kind or version",
        ));
    }
    let metadata_len = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
    let payload_len = u32::from_le_bytes(header[8..12].try_into().unwrap()) as usize;
    lengths(metadata_len, payload_len, cap)?;
    let mut metadata = vec![0; metadata_len];
    let mut bytes = vec![0; payload_len];
    read_exact(&mut input, &mut metadata)?;
    read_exact(&mut input, &mut bytes)?;
    let hash = body_hash(&metadata, &bytes);
    if header[12..] != hash {
        return Err(Failure::admission(
            "bridge.frame-checksum",
            "frame digest differs from content",
        ));
    }
    let metadata = serde_json::from_slice(&metadata)
        .map_err(|error| Failure::admission("bridge.frame-metadata", error.to_string()))?;
    Ok(Frame {
        metadata,
        bytes,
        hash,
    })
}

pub(crate) fn write_frame<T: Serialize>(
    mut output: impl Write,
    magic: [u8; 4],
    cap: usize,
    metadata: &T,
    payload: &[u8],
) -> Result<[u8; 32], Failure> {
    let metadata = serde_json::to_vec(metadata)
        .map_err(|error| Failure::tool("bridge.encode", error.to_string()))?;
    lengths(metadata.len(), payload.len(), cap)?;
    let hash = body_hash(&metadata, payload);
    for part in [
        magic.as_slice(),
        &(metadata.len() as u32).to_le_bytes(),
        &(payload.len() as u32).to_le_bytes(),
        &hash,
        &metadata,
        payload,
    ] {
        output
            .write_all(part)
            .map_err(|error| Failure::tool("bridge.write", error.to_string()))?;
    }
    output
        .flush()
        .map_err(|error| Failure::tool("bridge.write", error.to_string()))?;
    Ok(hash)
}

impl Outcome {
    pub(crate) fn verify_payload(&self, mut payload: &[u8]) -> Result<(), Failure> {
        let valid = match self {
            Self::Objects { units, wrapper, .. } => {
                for object in units.iter().chain([wrapper]) {
                    let len = object.len as usize;
                    let Some((bytes, remaining)) = payload.split_at_checked(len) else {
                        return Err(Failure::admission(
                            "bridge.response-object",
                            "truncated object payload",
                        ));
                    };
                    if len == 0 || hash_bytes(bytes) != object.hash {
                        return Err(Failure::admission(
                            "bridge.response-object",
                            "object digest differs from content",
                        ));
                    }
                    payload = remaining;
                }
                !units.is_empty() && payload.is_empty()
            }
            Self::Value {
                value: Value::Text { len },
                ..
            } => payload.len() == *len as usize && std::str::from_utf8(payload).is_ok(),
            Self::Value { .. } | Self::Failure { .. } => payload.is_empty(),
        };
        if valid {
            Ok(())
        } else {
            Err(Failure::admission(
                "bridge.response-value",
                "payload differs from the response declaration",
            ))
        }
    }
}

pub(crate) fn hash_bytes(bytes: &[u8]) -> [u8; 32] {
    *blake3::hash(bytes).as_bytes()
}

#[cfg(test)]
mod build_budget_tests {
    use super::{Mode, BUILD_BUDGET, BUILD_BUDGET_TIERS};

    /// Small inputs keep the frozen ceiling; each tier is bounded and the
    /// last one is the hard cap. Only AAC object generation is scaled.
    #[test]
    fn build_budget_follows_the_abc_size_tiers() {
        assert_eq!(Mode::NativeCollections.build_budget(0), BUILD_BUDGET);
        assert_eq!(Mode::NativeCollections.build_budget(300_000), BUILD_BUDGET);
        // Measured: a 510,125 B ABC takes 5.8 s on the bridge stage and a
        // 1,020,230 B one 19.7 s: both are above the frozen 5 s.
        assert!(Mode::NativeCollections.build_budget(510_125) > BUILD_BUDGET);
        assert!(Mode::NativeCollections.build_budget(1_020_230) >= super::Duration::from_secs(48));
        let mut previous = BUILD_BUDGET;
        for (limit, budget) in BUILD_BUDGET_TIERS {
            assert!(budget >= previous, "tiers never shrink");
            assert_eq!(Mode::NativeCollections.build_budget(limit), budget);
            previous = budget;
        }
        assert_eq!(
            Mode::NativeCollections.build_budget(usize::MAX),
            Mode::NativeCollections.build_budget(usize::MAX - 1)
        );
        // The linker, CT and hosted budgets keep their own rules.
        assert_eq!(
            Mode::NativeScheduler.build_budget(9_000_000),
            Mode::NativeScheduler.budget()
        );
        assert_eq!(
            Mode::NativeHostedCollections.build_budget(9_000_000),
            Mode::NativeHostedCollections.budget()
        );
        assert_eq!(
            Mode::CompileTime.build_budget(9_000_000),
            Mode::CompileTime.budget()
        );
    }

    #[test]
    fn frame_length_boundaries_and_wire_rejections_v02() {
        use super::{
            lengths, read_frame, write_frame, FailureKind, Object, Outcome, HEADER_BYTES,
            MAX_METADATA_BYTES, REQUEST_CAP, REQUEST_MAGIC, RESPONSE_CAP,
        };
        let started = std::time::Instant::now();

        // 1. Metadata cap boundary: -1 / = / +1 B.
        lengths(MAX_METADATA_BYTES - 1, 0, RESPONSE_CAP).unwrap();
        lengths(MAX_METADATA_BYTES, 0, RESPONSE_CAP).unwrap();
        let err_meta = lengths(MAX_METADATA_BYTES + 1, 0, RESPONSE_CAP).unwrap_err();
        assert_eq!(err_meta.kind, FailureKind::Resource);
        assert_eq!(err_meta.code, "bridge.frame-size");

        // 2. Request & Response total frame cap boundaries: -1 / = / +1 B (including 44 B header).
        for cap in [REQUEST_CAP, RESPONSE_CAP] {
            let meta = 128usize;
            let exact_payload = cap - HEADER_BYTES - meta;
            lengths(meta, exact_payload - 1, cap).unwrap();
            lengths(meta, exact_payload, cap).unwrap();
            let err_over = lengths(meta, exact_payload + 1, cap).unwrap_err();
            assert_eq!(err_over.kind, FailureKind::Resource);
            assert_eq!(err_over.code, "bridge.frame-size");
        }

        // 3. Truncated, trailing byte, and corrupted checksum rejections on read_frame.
        let mut wire = Vec::new();
        write_frame(&mut wire, REQUEST_MAGIC, REQUEST_CAP, &"meta", b"payload").unwrap();
        let truncated = &wire[..wire.len() - 1];
        assert_eq!(
            read_frame::<String>(truncated, REQUEST_MAGIC, REQUEST_CAP)
                .unwrap_err()
                .code,
            "bridge.frame-truncated"
        );
        let mut trailing = wire.clone();
        trailing.push(0x00);
        assert_eq!(
            read_frame::<String>(trailing.as_slice(), REQUEST_MAGIC, REQUEST_CAP)
                .unwrap_err()
                .code,
            "bridge.frame-trailing"
        );
        let mut bad_sum = wire.clone();
        let last = bad_sum.len() - 1;
        bad_sum[last] ^= 0x01;
        assert_eq!(
            read_frame::<String>(bad_sum.as_slice(), REQUEST_MAGIC, REQUEST_CAP)
                .unwrap_err()
                .code,
            "bridge.frame-checksum"
        );

        // 4. Outcome::verify_payload catches tampered object bytes even after valid framing.
        let good_bytes = b"\x7fELFgood";
        let obj = Object {
            symbol: "fn0".into(),
            imports: Vec::new(),
            len: good_bytes.len() as u32,
            hash: super::hash_bytes(good_bytes),
        };
        let outcome = Outcome::Objects {
            entry: "fn0".into(),
            units: vec![obj.clone()],
            wrapper: obj,
            runtime: super::NativeRuntime::Collections,
        };
        let mut valid_payload = Vec::new();
        valid_payload.extend_from_slice(good_bytes);
        valid_payload.extend_from_slice(good_bytes);
        outcome.verify_payload(&valid_payload).unwrap();

        let mut tampered_payload = valid_payload.clone();
        tampered_payload[4] ^= 0x80;
        assert_eq!(
            outcome.verify_payload(&tampered_payload).unwrap_err().code,
            "bridge.response-object"
        );

        eprintln!(
            "frame_length_boundaries_and_wire_rejections_v02 {:?}",
            started.elapsed()
        );
    }
}
