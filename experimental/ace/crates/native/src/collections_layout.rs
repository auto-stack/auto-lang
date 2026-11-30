//! Canonical native collection descriptors. Table indices and source positions
//! never enter identity; an iterative dependency walk handles deep acyclic types.
use crate::MnError;
use ace_av_core::mir::*;
use std::collections::VecDeque;

pub const LAYOUT: &str = "mn.collections.layout/1";
pub const CODEGEN: &str = "mn.collections.codegen/1";
pub const PROFILE: &str = "mn.collections.source/1";
pub const RECIPE: &str = "ac/mir-native-collections-v1";
pub fn codegen_build() -> &'static str {
    static HASH: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HASH.get_or_init(|| {
        let mut h = blake3::Hasher::new();
        h.update(CODEGEN.as_bytes());
        for bytes in [
            include_bytes!("collections_lower.rs").as_slice(),
            include_bytes!("lower_arith.rs").as_slice(),
            include_bytes!("collections_layout.rs").as_slice(),
            include_bytes!("fingerprint.rs").as_slice(),
            include_bytes!("emit.rs").as_slice(),
            include_bytes!("symbols.rs").as_slice(),
            include_bytes!("../../../Cargo.lock").as_slice(),
        ] {
            h.update(&(bytes.len() as u64).to_le_bytes());
            h.update(bytes);
        }
        h.finalize().to_hex().to_string()
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Descriptor {
    pub fingerprint: [u8; 32],
    /// 0 scalar/signature, 1 UTF-8 owner, 2 record, 3 list, 4 variant.
    pub kind: u32,
    /// Record fields, list element-type count (1), or variant arm count.
    pub arity: u32,
    pub borrowed: bool,
}
impl Descriptor {
    pub fn words(&self) -> [u64; 4] {
        std::array::from_fn(|i| {
            u64::from_le_bytes(self.fingerprint[i * 8..i * 8 + 8].try_into().unwrap())
        })
    }
}
fn children(ty: &MirType) -> Vec<TypeIdx> {
    match ty {
        MirType::Record(r) | MirType::RecordView(r) => r.fields.iter().map(|f| f.ty).collect(),
        MirType::List(l) => vec![l.elem],
        MirType::Object { elem } => vec![*elem],
        MirType::Variant(v) => v.arms.iter().filter_map(|a| a.payload).collect(),
        MirType::Fn(s) => s.params.iter().copied().chain([s.result]).collect(),
        _ => vec![],
    }
}
fn text(h: &mut blake3::Hasher, value: &str) {
    h.update(&(value.len() as u64).to_le_bytes());
    h.update(value.as_bytes());
}
pub(crate) fn erased_object_words() -> [u64; 4] {
    let mut identity = blake3::Hasher::new();
    text(&mut identity, LAYOUT);
    text(&mut identity, "boxed-object");
    let hash = identity.finalize();
    std::array::from_fn(|i| {
        u64::from_le_bytes(hash.as_bytes()[i * 8..i * 8 + 8].try_into().unwrap())
    })
}

/// Caller first runs shared verify_mir and the native type whitelist. This also
/// bounds references/cycles defensively for direct descriptor consumers.
pub fn descriptors(m: &MirModule) -> Result<Vec<Descriptor>, MnError> {
    let exact_values = m.profile == ace_av_core::contract::AV_DYNAMIC_PROFILE
        || m.capabilities
            .iter()
            .any(|cap| cap == ace_av_core::contract::LANGUAGE_VALUES_CAPABILITY);
    let n = m.types.len();
    let mut remaining = vec![0usize; n];
    let mut parents = vec![Vec::new(); n];
    for (i, ty) in m.types.iter().enumerate() {
        for child in children(ty) {
            let parent = parents
                .get_mut(child as usize)
                .ok_or_else(|| MnError::Admit("layout", "type reference out of range".into()))?;
            parent.push(i);
            remaining[i] += 1;
        }
    }
    let mut ready: VecDeque<_> = remaining
        .iter()
        .enumerate()
        .filter_map(|(i, &n)| (n == 0).then_some(i))
        .collect();
    let empty = Descriptor {
        fingerprint: [0; 32],
        kind: 0,
        arity: 0,
        borrowed: false,
    };
    let mut result = vec![empty; n];
    let mut completed = 0;
    while let Some(i) = ready.pop_front() {
        let mut h = blake3::Hasher::new();
        text(&mut h, LAYOUT);
        let (kind, arity) = match &m.types[i] {
            MirType::I32 => {
                text(&mut h, "i32");
                (0, 0)
            }
            MirType::Bool => {
                text(&mut h, "bool");
                (0, 0)
            }
            MirType::Unit => {
                text(&mut h, "unit");
                (0, 0)
            }
            // PLAN-972 (T-03): char/numeric scalars are immediate kind-0
            // values (distinct fingerprints; same register/cell-word
            // immediates as i32).
            MirType::Char => {
                text(&mut h, "char");
                (0, 0)
            }
            // PLAN-972 (T-03): a closure value — the signature rides the
            // fingerprint (params/result); the cell word holds the callee
            // address when constructed.
            MirType::Closure(sig) => {
                text(&mut h, "closure");
                h.update(&(sig.params.len() as u64).to_le_bytes());
                for p in &sig.params {
                    h.update(&result[*p as usize].fingerprint);
                }
                h.update(&result[sig.result as usize].fingerprint);
                (0, sig.params.len() as u32)
            }
            MirType::Object { elem } => {
                text(&mut h, "object/cell16");
                h.update(&result[*elem as usize].fingerprint);
                (7, 0)
            }
            MirType::Dyn => {
                text(&mut h, "dynamic/cell16");
                (6, 0)
            }
            MirType::Nil => {
                text(&mut h, "nil");
                (0, 0)
            }
            // PLAN-1163 (T-03): the language lane's Unit value is a kind-0
            // (immediate) zero-representation token; the cell word stays
            // zero. Never a payload or a field.
            MirType::Unit => {
                text(&mut h, "unit");
                (0, 0)
            }
            ty @ (MirType::I64
            | MirType::U64
            | MirType::I8
            | MirType::U8
            | MirType::U32
            | MirType::F32
            | MirType::F64)
                if exact_values =>
            {
                let name = match ty {
                    MirType::I64 => "i64",
                    MirType::U64 => "u64",
                    MirType::I8 => "i8",
                    MirType::U8 => "u8",
                    MirType::U32 => "u32",
                    MirType::F32 => "f32",
                    MirType::F64 => "f64",
                    _ => unreachable!(),
                };
                text(&mut h, name);
                (0, 0)
            }
            MirType::I64
            | MirType::U64
            | MirType::I8
            | MirType::U8
            | MirType::U32
            | MirType::F32
            | MirType::F64 => {
                text(&mut h, "numeric-immediate");
                (0, 0)
            }
            MirType::Str | MirType::StrView => {
                text(&mut h, "utf8");
                (1, 0)
            }
            MirType::Record(r) | MirType::RecordView(r) => {
                text(&mut h, "record/cell16");
                text(&mut h, &r.owner_module);
                text(&mut h, &r.name);
                h.update(&(r.fields.len() as u64).to_le_bytes());
                for f in &r.fields {
                    text(&mut h, &f.name);
                    h.update(&result[f.ty as usize].fingerprint);
                }
                (2, r.fields.len() as u32)
            }
            MirType::List(l) => {
                text(&mut h, "list/cell16");
                h.update(&result[l.elem as usize].fingerprint);
                (3, 1)
            }
            MirType::Place(_) => {
                // PLAN-923: a place is an opaque Copy token (Cell.bits =
                // registry id); the runtime re-validates it per access, so
                // no static type binding rides here.
                text(&mut h, "place/token");
                (0, 0)
            }
            MirType::Variant(v) => {
                text(&mut h, "variant/active-cell16");
                text(&mut h, &v.owner_module);
                text(&mut h, &v.name);
                h.update(&(v.arms.len() as u64).to_le_bytes());
                for a in &v.arms {
                    text(&mut h, &a.name);
                    h.update(&[a.payload.is_some() as u8]);
                    if let Some(t) = a.payload {
                        h.update(&result[t as usize].fingerprint);
                    }
                }
                (4, v.arms.len() as u32)
            }
            MirType::Fn(s) => {
                text(&mut h, "fn/out-cell/2");
                h.update(&(s.params.len() as u64).to_le_bytes());
                for p in &s.params {
                    h.update(&[matches!(
                        m.types[*p as usize],
                        MirType::StrView | MirType::RecordView(_)
                    ) as u8]);
                    h.update(&result[*p as usize].fingerprint);
                }
                h.update(&[matches!(
                    m.types[s.result as usize],
                    MirType::StrView | MirType::RecordView(_)
                ) as u8]);
                h.update(&result[s.result as usize].fingerprint);
                (0, s.params.len() as u32)
            }
            _ => {
                return Err(MnError::Unsupported(
                    "type",
                    "type outside collection layout contract".into(),
                ))
            }
        };
        result[i] = Descriptor {
            fingerprint: *h.finalize().as_bytes(),
            kind,
            arity,
            borrowed: matches!(m.types[i], MirType::StrView | MirType::RecordView(_)),
        };
        completed += 1;
        for &parent in &parents[i] {
            remaining[parent] -= 1;
            if remaining[parent] == 0 {
                ready.push_back(parent);
            }
        }
    }
    if completed != n {
        return Err(MnError::Admit("layout", "cyclic type layout".into()));
    }
    Ok(result)
}

/// Stable type closure identity for persisted native objects/manifests.
pub fn closure_fingerprint(descriptors: &[Descriptor]) -> String {
    let mut shapes: Vec<_> = descriptors
        .iter()
        .map(|d| (d.fingerprint, d.borrowed))
        .collect();
    shapes.sort();
    shapes.dedup();
    let mut h = blake3::Hasher::new();
    text(&mut h, LAYOUT);
    for (shape, borrowed) in shapes {
        h.update(&shape);
        h.update(&[borrowed as u8]);
    }
    h.finalize().to_hex().to_string()
}

// ---- PLAN-1097 T-03c (Design 67 §4): the in-module JSON value services ----

/// The descriptor words of every value shape a parsed JSON value can take.
/// The runtime compares against these; it never reconstructs a fingerprint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JsonWords {
    pub dynamic: [u64; 4],
    pub object: [u64; 4],
    pub list: [u64; 4],
    pub text: [u64; 4],
    pub int: [u64; 4],
    pub float: [u64; 4],
    pub float32: [u64; 4],
    pub boolean: [u64; 4],
    pub nil: [u64; 4],
}

impl JsonWords {
    /// The runtime's `#[repr(C)]` image (nine × four little-endian words).
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(9 * 32);
        for set in [
            self.dynamic,
            self.object,
            self.list,
            self.text,
            self.int,
            self.float,
            self.float32,
            self.boolean,
            self.nil,
        ] {
            for word in set {
                out.extend_from_slice(&word.to_le_bytes());
            }
        }
        out
    }
}

/// The exact-value condition of `descriptors` (one definition, two uses).
fn exact_values(m: &MirModule) -> bool {
    m.profile == ace_av_core::contract::AV_DYNAMIC_PROFILE
        || m.capabilities
            .iter()
            .any(|cap| cap == ace_av_core::contract::LANGUAGE_VALUES_CAPABILITY)
}

/// A leaf descriptor, by the same recipe `descriptors` hashes it with.
fn leaf(name: &str) -> [u64; 4] {
    let mut h = blake3::Hasher::new();
    text(&mut h, LAYOUT);
    text(&mut h, name);
    std::array::from_fn(|i| {
        u64::from_le_bytes(
            h.finalize().as_bytes()[i * 8..i * 8 + 8]
                .try_into()
                .unwrap(),
        )
    })
}

/// The words `descriptors` gives `ty` when the module's type table holds it,
/// else the same fingerprint computed on its own. Both paths must agree: the
/// lookup cross-checks the recipe, so a drift between them surfaces here.
fn words_of(m: &MirModule, descs: &[Descriptor], ty: &MirType, lone: [u64; 4]) -> [u64; 4] {
    match m.types.iter().position(|t| t == ty) {
        Some(i) => {
            let table = descs[i].words();
            debug_assert_eq!(table, lone, "leaf recipe drifted for {ty:?}");
            table
        }
        None => lone,
    }
}

fn boxed(kind: &str, elem: [u64; 4]) -> [u64; 4] {
    let mut h = blake3::Hasher::new();
    text(&mut h, LAYOUT);
    text(&mut h, kind);
    // `descriptors` hashes the child's 32 fingerprint bytes, which are
    // exactly the child's four words in little-endian order.
    for word in elem {
        h.update(&word.to_le_bytes());
    }
    std::array::from_fn(|i| {
        u64::from_le_bytes(
            h.finalize().as_bytes()[i * 8..i * 8 + 8]
                .try_into()
                .unwrap(),
        )
    })
}

/// The JSON value shapes for one module. Run after the shared verify and the
/// native type whitelist, like `descriptors`.
pub fn json_words(m: &MirModule) -> Result<JsonWords, MnError> {
    let descs = descriptors(m)?;
    let exact = exact_values(m);
    let numeric = leaf(if exact { "f64" } else { "numeric-immediate" });
    let numeric32 = leaf(if exact { "f32" } else { "numeric-immediate" });
    let dynamic = words_of(m, &descs, &MirType::Dyn, leaf("dynamic/cell16"));
    let dyn_index = dyn_index(m);
    Ok(JsonWords {
        dynamic,
        object: words_of(
            m,
            &descs,
            &MirType::Object { elem: dyn_index },
            boxed("object/cell16", dynamic),
        ),
        list: words_of(
            m,
            &descs,
            &MirType::List(ListTypeRef { elem: dyn_index }),
            boxed("list/cell16", dynamic),
        ),
        text: words_of(m, &descs, &MirType::Str, leaf("utf8")),
        int: words_of(m, &descs, &MirType::I32, leaf("i32")),
        float: numeric,
        float32: numeric32,
        boolean: words_of(m, &descs, &MirType::Bool, leaf("bool")),
        nil: words_of(m, &descs, &MirType::Nil, leaf("nil")),
    })
}

fn dyn_index(m: &MirModule) -> TypeIdx {
    m.types
        .iter()
        .position(|t| matches!(t, MirType::Dyn))
        .map_or(0, |i| i as TypeIdx)
}

const JSON_TABLE_MAGIC: u32 = 0x6A54_4231; // "jTB1"
const JSON_TABLE_RECORD: u64 = 1;
const JSON_TABLE_LIST: u64 = 2;

/// The type table the runtime's `stringify` reads: every record type of the
/// module with its field names and field descriptors, and every list type
/// with its element descriptor, each keyed by the type's own descriptor.
/// Record and list nodes store cells in order — the names live only here.
pub fn json_type_table(m: &MirModule) -> Result<Vec<u8>, MnError> {
    let descs = descriptors(m)?;
    let mut rows: Vec<(&MirType, [u64; 4], Vec<[u64; 4]>, Vec<u8>)> = Vec::new();
    for (i, ty) in m.types.iter().enumerate() {
        let words = descs[i].words();
        match ty {
            MirType::Record(r) | MirType::RecordView(r) => {
                let fields: Vec<[u64; 4]> = r
                    .fields
                    .iter()
                    .map(|f| descs[f.ty as usize].words())
                    .collect();
                let names: Vec<u8> = r
                    .fields
                    .iter()
                    .flat_map(|f| f.name.bytes().chain([0]))
                    .collect();
                rows.push((ty, words, fields, names));
            }
            MirType::List(l) => {
                rows.push((ty, words, vec![descs[l.elem as usize].words()], Vec::new()));
            }
            _ => {}
        }
    }
    // Record and record-view share a descriptor; keep one row per descriptor.
    rows.sort_by(|a, b| a.1.cmp(&b.1));
    rows.dedup_by(|a, b| a.1 == b.1);
    let mut out = Vec::new();
    out.extend_from_slice(&JSON_TABLE_MAGIC.to_le_bytes());
    out.extend_from_slice(&(rows.len() as u32).to_le_bytes());
    for (ty, words, field_words, names) in rows {
        let kind = if matches!(ty, MirType::List(_)) {
            JSON_TABLE_LIST
        } else {
            JSON_TABLE_RECORD
        };
        for word in words {
            out.extend_from_slice(&word.to_le_bytes());
        }
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&(field_words.len() as u64).to_le_bytes());
        out.extend_from_slice(&(names.len() as u64).to_le_bytes());
        // Entry head is 64 bytes: words, kind, count, names length, the
        // length of the per-field (or element) descriptors — in that order,
        // and nothing after them (`json.rs` reads the same layout).
        out.extend_from_slice(&((field_words.len() * 32) as u64).to_le_bytes());
        out.extend_from_slice(&names);
        for set in field_words {
            for word in set {
                out.extend_from_slice(&word.to_le_bytes());
            }
        }
    }
    Ok(out)
}
