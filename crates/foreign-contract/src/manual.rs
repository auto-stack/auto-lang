//! PLAN-938: untrusted manual source declarations and current host admission.
//!
//! A manifest is never authority. The compilation host supplies an independently
//! reviewed contract digest and CURRENT provider/header identities. No addresses
//! or persisted safety credentials occur in this model.
use crate::{FnForm, InterfaceFacts, LaneKind, PhysicalPlan};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub const MANUAL_SCHEMA: &str = "ace.foreign.manual/1";
/// PLAN-939: the resource-manifest version (carries resource entries via
/// `FnFact::resource`). `/1` bytes decode unchanged; resource entries are
/// legal only in `/2`.
pub const MANUAL_SCHEMA_V2: &str = "ace.foreign.manual/2";
pub const SOURCE_CAP: &str = "foreign.scalar";

/// Process-local host policy at the actual required-page producer. Restoring
/// existing pages does not enter this port. No backend or budget dependency
/// is introduced into the neutral contract.
pub trait PageProduction {
    fn reserve(&mut self, bytes: usize) -> Result<(), String>;
    fn complete(&mut self, bytes: usize) -> Result<(), String>;
}
impl PageProduction for () {
    fn reserve(&mut self, _: usize) -> Result<(), String> {
        Ok(())
    }
    fn complete(&mut self, _: usize) -> Result<(), String> {
        Ok(())
    }
}
fn produce_page(
    value: &(impl Serialize + ?Sized),
    output: &mut dyn PageProduction,
) -> Result<Vec<u8>, String> {
    let bytes = crate::codec::encode_json_admitted(value, crate::codec::MAX_CODEC_BYTES, |size| {
        output.reserve(size).map_err(crate::codec::CodecError)
    })
    .map_err(|e| e.to_string())?;
    output.complete(bytes.len())?;
    Ok(bytes)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManualDecl {
    pub source_name: String,
    pub symbol: String,
    pub context_symbol: Option<String>,
}

/// Untrusted per-declaration facts carried by HIR/MIR. Possession is not a
/// credential: a consumer must compare them with the current admitted host
/// environment. No provider implementation digest enters this signature key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceDecl {
    pub name: String,
    pub provider: String,
    pub logical: String,
    pub content_version: String,
    pub review_id: String,
    pub header_digest: String,
    pub physical_table_digest: String,
    pub context_symbol: Option<String>,
    pub function: crate::FnFact,
    pub effects: Vec<String>,
    pub capabilities: Vec<String>,
}

impl SourceDecl {
    /// Heap allocations owned by this declaration, excluding the inline
    /// SourceDecl itself. Measurement is allocation-free, including malformed
    /// candidates. Containers charge their own inline/boxed storage separately.
    pub fn heap_bytes(&self) -> usize {
        let mut bytes = 0usize;
        let mut add = |n: usize| {
            bytes = bytes.saturating_add(n);
        };
        for text in [
            &self.name,
            &self.provider,
            &self.logical,
            &self.content_version,
            &self.review_id,
            &self.header_digest,
            &self.physical_table_digest,
            &self.function.symbol,
        ] {
            add(text.capacity());
        }
        if let Some(context) = &self.context_symbol {
            add(context.capacity());
        }
        match &self.function.form {
            FnForm::Pure { params, .. } => add(params
                .capacity()
                .saturating_mul(std::mem::size_of::<LaneKind>())),
            FnForm::Fallible { params, outs, .. } => {
                add(params
                    .capacity()
                    .saturating_mul(std::mem::size_of::<LaneKind>()));
                add(outs
                    .capacity()
                    .saturating_mul(std::mem::size_of::<LaneKind>()));
            }
        }
        if let Some(error) = &self.function.error_model {
            add(error.kind.capacity());
            add(error
                .codes
                .capacity()
                .saturating_mul(std::mem::size_of::<(i32, String)>()));
            for (_, reason) in &error.codes {
                add(reason.capacity());
            }
        }
        if let Some((id, version)) = &self.function.semantic_ref {
            add(id.capacity());
            add(version.capacity());
        }
        if let Some(res) = &self.function.resource {
            add(res
                .params
                .capacity()
                .saturating_mul(std::mem::size_of::<crate::resource::ResKind>()));
            for p in &res.params {
                if let crate::resource::ResKind::Rec { rec, fields, .. } = p {
                    add(rec.capacity());
                    add(fields
                        .capacity()
                        .saturating_mul(
                            std::mem::size_of::<(String, crate::resource::FieldKind)>(),
                        ));
                    for (name, _) in fields {
                        add(name.capacity());
                    }
                }
                if let crate::resource::ResKind::Handle { provider }
                | crate::resource::ResKind::TypedHandle {
                    def: crate::resource::OpaqueHandleDef { provider, .. },
                    ..
                } = p
                {
                    add(provider.capacity());
                }
            }
        }
        for values in [&self.effects, &self.capabilities] {
            add(values
                .capacity()
                .saturating_mul(std::mem::size_of::<String>()));
            for value in values {
                add(value.capacity());
            }
        }
        bytes
    }
    pub fn validate(&self) -> Result<(), String> {
        manual_facts(
            std::slice::from_ref(&self.function),
            &self.effects,
            &self.capabilities,
        )?;
        let needs_context = match &self.function.resource {
            Some(res) => {
                matches!(
                    res.form,
                    crate::resource::ResourceForm::Fallible { ctx: Some(_), .. }
                )
            }
            None => matches!(self.function.form, FnForm::Fallible { ctx: Some(_), .. }),
        };
        if needs_context != self.context_symbol.is_some()
            || self.context_symbol.as_ref().is_some_and(|s| !ident(s))
        {
            return Err("foreign.context: invalid target context binding".into());
        }
        if !ident(&self.name)
            || !ident(&self.function.symbol)
            || self.logical.is_empty()
            || self.content_version.is_empty()
            || self.provider.is_empty()
            || self.review_id.is_empty()
            || !digest(&self.header_digest)
            || !digest(&self.physical_table_digest)
        {
            return Err("foreign.declaration: invalid identity/provenance".into());
        }
        if self.function.resource.is_some() {
            // PLAN-939 resource declaration: the resource sig (validated
            // below via validate_functions) is the authoritative form;
            // the source-visible surface keeps the checked-source scalar
            // domain (i32/bool) plus str views, nominal records and
            // handle/callback lanes spelled by the sig.
            if !self
                .capabilities
                .iter()
                .any(|c| c == crate::resource::RESOURCE_CAP)
            {
                return Err(format!(
                    "foreign.resource: declaration '{}' requires the {} capability",
                    self.name,
                    crate::resource::RESOURCE_CAP
                ));
            }
            // Mirror the 938 source discipline: a fallible entry binds
            // exactly ONE value out as the source result (rec Out params
            // carry additional outputs; a second value out is TP-only).
            if let Some(res) = self.resource() {
                if matches!(res.form, crate::resource::ResourceForm::Fallible { .. })
                    && res.structured_error.is_none()
                    && !matches!(
                        res.form,
                        crate::resource::ResourceForm::Fallible { out: Some(_), .. }
                    )
                {
                    return Err(
                        "foreign.signature: fallible resource entry must carry exactly one value out"
                            .into(),
                    );
                }
            }
        } else {
            let scalar = |k: &LaneKind| matches!(k, LaneKind::I32 | LaneKind::Bool);
            let valid = match &self.function.form {
                FnForm::Pure { params, ret } => params.iter().all(scalar) && scalar(ret),
                FnForm::Fallible { params, outs, .. } => {
                    params.iter().all(scalar) && outs.len() == 1 && outs.iter().all(scalar)
                }
            };
            if !valid {
                return Err("foreign.signature: expected finite scalar signature".into());
            }
        }
        if self.logical.trim().is_empty() {
            return Err("logical id must be non-empty".into());
        }
        if self.content_version.trim().is_empty() {
            return Err("content version must be non-empty".into());
        }
        crate::facts::validate_functions(
            std::slice::from_ref(&self.function),
            false,
            &self.effects,
            &self.capabilities,
        )
    }

    pub fn digest(&self) -> String {
        // Hash validation streams the wire identity; it does not materialize
        // or regenerate a persisted artifact during recovery.
        struct Hash(blake3::Hasher);
        impl std::io::Write for Hash {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.update(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut hash = Hash(blake3::Hasher::new());
        serde_json::to_writer(&mut hash, self).expect("serializable declaration");
        hash.0.finalize().to_hex().to_string()
    }

    pub fn params(&self) -> &[LaneKind] {
        match &self.function.form {
            FnForm::Pure { params, .. } | FnForm::Fallible { params, .. } => params,
        }
    }

    pub fn result(&self) -> LaneKind {
        match &self.function.form {
            FnForm::Pure { ret, .. } => *ret,
            FnForm::Fallible { outs, .. } => outs[0],
        }
    }

    /// PLAN-939: the resource sig when this is a resource declaration.
    pub fn resource(&self) -> Option<&crate::resource::ResourceSig> {
        self.function.resource.as_ref()
    }

    /// Source-visible arity (one slot per declared param — view/callback
    /// pairs are PHYSICAL shapes, not two source arguments).
    pub fn arity(&self) -> usize {
        match self.resource() {
            Some(res) => res.params.len(),
            None => self.params().len(),
        }
    }

    /// Fallible-with-value-out (938 shape: exactly one out binding the
    /// source result). Resource fallible entries carry the out in the
    /// resource sig; at most ONE value out is source-expressible.
    pub fn is_fallible(&self) -> bool {
        match self.resource() {
            Some(res) => {
                matches!(res.form, crate::resource::ResourceForm::Fallible { .. })
            }
            None => matches!(self.function.form, FnForm::Fallible { .. }),
        }
    }

    /// Source-result kind: I32/Bool for scalar decls; for resource decls
    /// the resource out lane (checked-converted to the internal i32 where
    /// the physical lane is wide — see the bridge conversion contract).
    /// PLAN-1007 C01: this call starts a provider-completed job whose
    /// result is awaited (the source call yields a deferred value).
    pub fn is_event(&self) -> bool {
        matches!(
            self.function.completion,
            Some(
                crate::Completion::Event
                    | crate::Completion::EventUnit
                    | crate::Completion::EventView
            )
        )
    }

    /// An event job whose awaited value is `unit`. For every event entry
    /// the resource `ret` lane is the START status (i32), never the
    /// awaited value; this says which one `await` yields.
    pub fn is_event_unit(&self) -> bool {
        self.function.completion == Some(crate::Completion::EventUnit)
    }

    /// PLAN-1007 C03: an event job whose awaited value is a `ForeignView`
    /// handle (`ret=view`).
    pub fn is_event_view(&self) -> bool {
        self.function.completion == Some(crate::Completion::EventView)
    }

    pub fn source_result_kind(&self) -> SourceResultKind {
        use crate::resource::{ResOut, ResourceForm, StructuredReturn};
        match self.resource() {
            Some(res) => {
                if let Some(sr) = res.structured_error {
                    return match sr {
                        StructuredReturn::ResultI32 => SourceResultKind::ResultI32,
                        StructuredReturn::Option => SourceResultKind::Option,
                    };
                }
                match &res.form {
                    ResourceForm::Pure { ret } | ResourceForm::Fallible { out: Some(ret), .. } => {
                        match ret {
                            ResOut::OwnedStr if res.owned_bytes => {
                                return SourceResultKind::OwnedStr;
                            }
                            ResOut::OwnedBytes if res.owned_bytes => {
                                return SourceResultKind::OwnedBytes;
                            }
                            ResOut::OwnedStr | ResOut::OwnedBytes => {}
                            ResOut::RecVal(_) => return SourceResultKind::RecVal,
                            ResOut::TypedHandle(_) if res.typed_handles => {
                                return SourceResultKind::TypedHandle;
                            }
                            ResOut::TypedHandle(_) => {}
                            ResOut::CEnum(e) => {
                                return if e.unsigned {
                                    SourceResultKind::U32
                                } else {
                                    SourceResultKind::I32
                                };
                            }
                            _ => {}
                        }
                        if res.wide_scalars {
                            match ret {
                                ResOut::I32 | ResOut::Handle { .. } => SourceResultKind::I32,
                                ResOut::Bool => SourceResultKind::Bool,
                                ResOut::U32 => SourceResultKind::U32,
                                ResOut::I64 => SourceResultKind::I64,
                                ResOut::U64 => SourceResultKind::U64,
                                ResOut::F32 => SourceResultKind::F32,
                                ResOut::F64 => SourceResultKind::F64,
                                ResOut::Char => SourceResultKind::Char,
                                ResOut::Void => SourceResultKind::Void,
                                ResOut::OwnedStr
                                | ResOut::OwnedBytes
                                | ResOut::RecVal(_)
                                | ResOut::CEnum(_)
                                | ResOut::TypedHandle(_) => SourceResultKind::Void,
                            }
                        } else {
                            match ret {
                                ResOut::Bool => SourceResultKind::Bool,
                                _ => SourceResultKind::I32,
                            }
                        }
                    }
                    ResourceForm::Fallible { out: None, .. } => SourceResultKind::UnitStatus,
                }
            }
            None => match self.result() {
                LaneKind::Bool => SourceResultKind::Bool,
                _ => SourceResultKind::I32,
            },
        }
    }
}

/// Source-visible result classification shared by resolve/typecheck.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SourceResultKind {
    I32,
    Bool,
    U32,
    I64,
    U64,
    F32,
    F64,
    Char,
    Void,
    OwnedStr,
    OwnedBytes,
    RecVal,
    TypedHandle,
    ResultI32,
    Option,
    /// Fallible status-only entry: the source call has no result value
    /// (its failure path is the trap/error channel).
    UnitStatus,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManualManifest {
    pub schema: String,
    pub review_id: String,
    pub provider: String,
    pub header_digest: String,
    pub physical_table_digest: String,
    pub target: String,
    pub profile: String,
    pub callconv: String,
    pub direction: String,
    pub facts: InterfaceFacts,
    pub declarations: Vec<ManualDecl>,
}

/// Process-local host input. This must come from the compilation host's current
/// review registry and loaded provider, not from a field beside the manifest.
#[derive(Clone, Debug)]
pub struct HostAuthority {
    pub review_id: String,
    pub contract_digest: String,
    pub provider: String,
    pub provider_digest: String,
    pub header_digest: String,
    pub physical_table_digest: String,
    pub target: String,
    pub capabilities: BTreeSet<String>,
    pub available_symbols: BTreeSet<String>,
    pub binding_generation: u64,
}

/// Intentionally not serializable. Construction requires current host admission.
#[derive(Clone, Debug)]
pub struct AdmittedForeign {
    manifest: Arc<ManualManifest>,
    plan: Arc<PhysicalPlan>,
    contract_digest: Arc<String>,
    provider_digest: Arc<String>,
    generation: u64,
    declarations: Arc<Vec<SourceDecl>>,
    declaration_digests: Arc<BTreeMap<String, String>>,
    pages: ForeignPages,
    allocation_identity: Arc<()>,
}

/// Immutable required content, never a persisted authorization credential.
/// The logical page uses the canonical manual contract bytes; the physical
/// page retains the original 937 plan codec. Provider-only rebinding shares
/// all three interface pages and makes only a new binding record.
#[derive(Clone, Debug)]
pub struct ForeignPages {
    pub logical: Arc<Vec<u8>>,
    pub physical: Arc<Vec<u8>>,
    pub declarations: Arc<Vec<u8>>,
    pub binding: Arc<Vec<u8>>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeclarationPage {
    schema: String,
    declarations: Vec<SourceDecl>,
    digests: BTreeMap<String, String>,
}
#[derive(Serialize)]
struct DeclarationPageRef<'a> {
    schema: &'static str,
    declarations: &'a [SourceDecl],
    digests: &'a BTreeMap<String, String>,
}

/// The projected JSON shape without cloning module-wide fields for each
/// function. Ordering changes bytes, but never the size being admitted here.
#[derive(Serialize)]
struct ProjectedDeclRef<'a> {
    name: &'a str,
    provider: &'a str,
    logical: LogicalName<'a>,
    content_version: &'a str,
    review_id: &'a str,
    header_digest: &'a str,
    physical_table_digest: &'a str,
    context_symbol: &'a Option<String>,
    function: &'a crate::FnFact,
    effects: ProjectedEffects<'a>,
    capabilities: &'a [String],
}
struct LogicalName<'a>(&'a str, &'a str);
impl std::fmt::Display for LogicalName<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.0, self.1)
    }
}
impl Serialize for LogicalName<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}
struct ProjectedEffects<'a>(&'a [String], &'a str);
impl Serialize for ProjectedEffects<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(None)?;
        for effect in self.0 {
            if !effect.starts_with("pure:") || effect.strip_prefix("pure:") == Some(self.1) {
                seq.serialize_element(effect)?;
            }
        }
        seq.end()
    }
}

fn projected_page_size(manifest: &ManualManifest) -> Result<usize, String> {
    let limit = crate::codec::MAX_CODEC_BYTES;
    let empty: BTreeMap<String, String> = BTreeMap::new();
    let mut size = crate::codec::json_size(
        &DeclarationPageRef {
            schema: "ace.foreign.source-declarations/1",
            declarations: &[],
            digests: &empty,
        },
        limit,
    )
    .map_err(|e| format!("foreign.budget: {e}"))?;
    for (index, entry) in manifest.declarations.iter().enumerate() {
        let declaration = ProjectedDeclRef {
            name: &entry.source_name,
            provider: &manifest.provider,
            logical: LogicalName(&manifest.facts.logical, &entry.symbol),
            content_version: &manifest.facts.content_version,
            review_id: &manifest.review_id,
            header_digest: &manifest.header_digest,
            physical_table_digest: &manifest.physical_table_digest,
            context_symbol: &entry.context_symbol,
            function: manifest
                .facts
                .function(&entry.symbol)
                .ok_or("foreign.symbol")?,
            effects: ProjectedEffects(&manifest.facts.effects, &entry.symbol),
            capabilities: &manifest.facts.capabilities,
        };
        let remaining = limit.saturating_sub(size);
        let declaration_size = crate::codec::json_size(&declaration, remaining)
            .map_err(|e| format!("foreign.budget: projected declarations: {e}"))?;
        let name_size = crate::codec::json_size(entry.source_name.as_str(), remaining)
            .map_err(|e| format!("foreign.budget: projected digest name: {e}"))?;
        // Digest map entry: JSON name, colon, and a quoted 64-byte digest.
        // Both the declaration array and digest map need one comma after #0.
        size = size
            .checked_add(declaration_size)
            .and_then(|s| s.checked_add(name_size))
            .and_then(|s| s.checked_add(67 + usize::from(index != 0) * 2))
            .filter(|s| *s <= limit)
            .ok_or("foreign.budget: projected declarations exceed codec budget")?;
    }
    Ok(size)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingPage {
    schema: String,
    contract: String,
    physical: String,
    declarations: String,
    provider: String,
    generation: u64,
}
#[derive(Serialize)]
struct BindingPageRef<'a> {
    schema: &'a str,
    contract: &'a str,
    physical: &'a str,
    declarations: &'a str,
    provider: &'a str,
    generation: u64,
}
impl ForeignPages {
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, &Arc<Vec<u8>>)> {
        [
            ("foreign-logical", &self.logical),
            ("foreign-physical", &self.physical),
            ("foreign-declarations", &self.declarations),
            ("foreign-binding", &self.binding),
        ]
        .into_iter()
    }
    #[cfg(test)]
    fn binding(&self, host: &HostAuthority) -> Result<Arc<Vec<u8>>, String> {
        self.binding_produced(host, |_| Ok(()), &mut ())
    }
    fn binding_produced(
        &self,
        host: &HostAuthority,
        reserve: impl FnOnce(usize) -> Result<(), String>,
        output: &mut dyn PageProduction,
    ) -> Result<Arc<Vec<u8>>, String> {
        crate::work::produce("foreign-binding-encode", || {
            // Digest formatting stays on the stack; borrowed fields preserve
            // the existing wire without temporary String copies.
            let physical = blake3::hash(&self.physical).to_hex();
            let declarations = blake3::hash(&self.declarations).to_hex();
            let record = BindingPageRef {
                schema: "ace.foreign.binding/1",
                contract: &host.contract_digest,
                physical: physical.as_str(),
                declarations: declarations.as_str(),
                provider: &host.provider_digest,
                generation: host.binding_generation,
            };
            let size = crate::codec::json_size(&record, crate::codec::MAX_CODEC_BYTES)
                .map_err(|e| e.to_string())?;
            reserve(size + std::mem::size_of::<Vec<u8>>() + 2 * std::mem::size_of::<usize>())?;
            Ok(Arc::new(produce_page(&record, output)?))
        })
    }
}

fn ident(s: &str) -> bool {
    let mut bytes = s.bytes();
    matches!(bytes.next(), Some(b) if b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
fn manual_facts(
    functions: &[crate::FnFact],
    effects: &[String],
    capabilities: &[String],
) -> Result<(), String> {
    if functions.iter().any(|f| match &f.form {
        FnForm::Pure { params, .. } | FnForm::Fallible { params, .. } => {
            params.len() > u8::MAX as usize
        }
    }) {
        return Err(
            "foreign.signature: manual source calls support at most 255 logical arguments".into(),
        );
    }
    if !capabilities.iter().any(|c| c == SOURCE_CAP) {
        return Err(
            "foreign.capability: explicit source capability is required in the declaration".into(),
        );
    }
    if functions.iter().any(|f| f.semantic_ref.is_some()) {
        return Err("foreign.semantic-ref: this manual lane has no semantic-service authority; unresolved or persisted refs are not callable".into());
    }
    if effects
        .iter()
        .any(|e| e != "checked" && !functions.iter().any(|f| e == &format!("pure:{}", f.symbol)))
    {
        return Err(
            "foreign.effect: unknown/ownership effects are outside the manual scalar lane".into(),
        );
    }
    for f in functions {
        let required = match f.resource.as_ref().map(|r| &r.form) {
            Some(crate::resource::ResourceForm::Pure { .. }) => format!("pure:{}", f.symbol),
            Some(crate::resource::ResourceForm::Fallible { .. }) => "checked".into(),
            None => match f.form {
                FnForm::Pure { .. } => format!("pure:{}", f.symbol),
                FnForm::Fallible { .. } => "checked".into(),
            },
        };
        // A reviewed mixed interface can carry the module's `checked`
        // effects while each total C form remains explicitly Pure. This is
        // the existing bool/order/fallible fixture's admitted contract.
        let is_pure = match f.resource.as_ref().map(|r| &r.form) {
            Some(crate::resource::ResourceForm::Pure { .. }) => true,
            Some(crate::resource::ResourceForm::Fallible { .. }) => false,
            None => matches!(f.form, FnForm::Pure { .. }),
        };
        if !effects.contains(&required) && !(is_pure && effects.iter().any(|e| e == "checked")) {
            return Err("foreign.effect: missing explicit totality/error evidence".into());
        }
    }
    Ok(())
}

impl ManualManifest {
    pub fn validate(&self) -> Result<(), String> {
        // PLAN-939: /2 adds resource entries (FnFact::resource); a /1
        // manifest decodes exactly as before — the two versions never
        // settle each other's identity (schema string is the version).
        let has_resource = self.facts.functions.iter().any(|f| f.is_resource());
        if self.schema != MANUAL_SCHEMA && self.schema != MANUAL_SCHEMA_V2 {
            return Err("foreign.schema: unknown manual declaration version".into());
        }
        if has_resource && self.schema != MANUAL_SCHEMA_V2 {
            return Err(
                "foreign.schema: resource entries require manifest schema ace.foreign.manual/2"
                    .into(),
            );
        }
        let abi = crate::plan::ProviderAbi::for_target(&self.target)
            .ok_or("foreign.abi: unsupported target/profile/callconv/direction")?;
        if self.callconv != abi.callconv()
            || self.profile != crate::plan::PROFILE
            || self.direction != "source-import"
        {
            return Err("foreign.abi: unsupported target/profile/callconv/direction".into());
        }
        for f in &self.facts.functions {
            let sig = f.resource.as_ref();
            let aggregate = sig
                .map(|s| crate::aggregate::LinuxCall::plan(abi, s))
                .transpose()?
                .flatten();
            if abi == crate::plan::ProviderAbi::Aapcs64
                && aggregate.is_none()
                && !sig.is_some_and(|s| {
                    s.is_sync_scalar()
                        || s.is_linux_callback_or_async()
                        || s.is_aapcs64_borrowed_text_or_frame()
                        || s.is_aapcs64_sync_bulk_or_resource()
                })
            {
                return Err("foreign.abi: AAPCS64 requires supported scalar, callback, async, borrowed-text/frame, sync bulk/resource, or by-value resource signatures".into());
            }
        }
        if self.review_id.is_empty()
            || self.provider.is_empty()
            || !digest(&self.header_digest)
            || !digest(&self.physical_table_digest)
        {
            return Err("foreign.source: missing reviewed provenance".into());
        }
        self.facts.validate()?;
        if !matches!(&self.facts.source,crate::FactsSource::Typed{id} if !id.is_empty()) {
            return Err("foreign.source: manual imports require an explicitly reviewed typed source, never a self-claimed checked-source credential".into());
        }
        manual_facts(
            &self.facts.functions,
            &self.facts.effects,
            &self.facts.capabilities,
        )?;
        if self.declarations.is_empty() || self.declarations.len() != self.facts.functions.len() {
            return Err(
                "foreign.selection: declarations must cover every function exactly once".into(),
            );
        }
        let mut names = BTreeSet::new();
        let mut symbols = BTreeSet::new();
        for d in &self.declarations {
            if !ident(&d.source_name)
                || !ident(&d.symbol)
                || !names.insert(&d.source_name)
                || !symbols.insert(&d.symbol)
            {
                return Err("foreign.name: invalid or duplicate name/symbol".into());
            }
            let f = self
                .facts
                .function(&d.symbol)
                .ok_or("foreign.symbol: declaration has no logical facts")?;
            if let Some(res) = &f.resource {
                // Resource entry: sig discipline + handle providers must
                // name THIS manifest's provider (cross-provider handles
                // are describable and rejected, descriptor3 rule).
                res.validate()
                    .map_err(|e| format!("foreign.resource: {e}"))?;
                let check_provider = |p: &str| -> Result<(), String> {
                    if p != self.provider {
                        return Err(format!(
                            "foreign.resource: handle provider '{p}' does not name the manifest provider '{}'",
                            self.provider
                        ));
                    }
                    Ok(())
                };
                for p in &res.params {
                    if let crate::resource::ResKind::Handle { provider }
                    | crate::resource::ResKind::TypedHandle {
                        def: crate::resource::OpaqueHandleDef { provider, .. },
                        ..
                    } = p
                    {
                        check_provider(provider)?;
                    }
                }
                match &res.form {
                    crate::resource::ResourceForm::Pure { ret }
                    | crate::resource::ResourceForm::Fallible {
                        out: Some(ret), ..
                    } => {
                        if let crate::resource::ResOut::Handle { provider }
                        | crate::resource::ResOut::TypedHandle(
                            crate::resource::OpaqueHandleDef { provider, .. },
                        ) = ret
                        {
                            check_provider(provider)?;
                        }
                    }
                    crate::resource::ResourceForm::Fallible { out: None, .. } => {
                        if res.structured_error
                            != Some(crate::resource::StructuredReturn::ResultI32)
                        {
                            return Err("foreign.signature: resource fallible entry requires exactly one value out".into());
                        }
                    }
                }
                let needs_context = matches!(
                    res.form,
                    crate::resource::ResourceForm::Fallible { ctx: Some(_), .. }
                );
                if needs_context != d.context_symbol.is_some()
                    || d.context_symbol.as_ref().is_some_and(|s| !ident(s))
                {
                    return Err("foreign.context: explicit target context symbol required exactly for ctx forms".into());
                }
                continue;
            }
            let scalar = |k: &LaneKind| matches!(k, LaneKind::I32 | LaneKind::Bool);
            let supported = match &f.form {
                FnForm::Pure { params, ret } => params.iter().all(scalar) && scalar(ret),
                FnForm::Fallible { params, outs, .. } => {
                    params.iter().all(scalar) && outs.len() == 1 && outs.iter().all(scalar)
                }
            };
            if !supported {
                return Err("foreign.signature: source requires i32/bool and one result".into());
            }
            let needs_context = matches!(f.form, FnForm::Fallible { ctx: Some(_), .. });
            if needs_context != d.context_symbol.is_some()
                || d.context_symbol.as_ref().is_some_and(|s| !ident(s))
            {
                return Err("foreign.context: explicit target context symbol required exactly for ctx forms".into());
            }
        }
        Ok(())
    }

    /// Contract identity excludes provider implementation bytes. A body-only
    /// provider edit changes the link/binding root, never the caller signature.
    pub fn contract_digest(&self) -> Result<String, String> {
        Ok(crate::blake3_hex(&self.canonical_bytes()?))
    }
    fn canonical_bytes(&self) -> Result<Vec<u8>, String> {
        self.canonical_bytes_produced(&mut ())
    }
    fn canonical_bytes_produced(&self, output: &mut dyn PageProduction) -> Result<Vec<u8>, String> {
        crate::work::observe("foreign-logical-encode", false);
        // Canonicalization only reorders fields, so this checks the exact
        // output size before cloning/sorting the owned input.
        crate::codec::json_size(self, crate::codec::MAX_CODEC_BYTES)
            .map_err(|e| format!("foreign.budget: manual manifest: {e}"))?;
        self.validate()?;
        let mut canonical = self.clone();
        canonical
            .declarations
            .sort_by(|a, b| a.source_name.cmp(&b.source_name));
        canonical.facts =
            serde_json::from_str(&self.facts.canonical()?).map_err(|e| e.to_string())?;
        let bytes = produce_page(&canonical, output)?;
        crate::work::observe("foreign-logical-encode", true);
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > crate::codec::MAX_CODEC_BYTES {
            return Err("foreign.budget: manual manifest exceeds decode budget".into());
        }
        let manifest: Self =
            serde_json::from_slice(bytes).map_err(|e| format!("foreign.decode: {e}"))?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn admit(self, host: &HostAuthority) -> Result<AdmittedForeign, String> {
        self.admit_produced(host, &mut ())
    }
    pub fn admit_produced(
        self,
        host: &HostAuthority,
        output: &mut dyn PageProduction,
    ) -> Result<AdmittedForeign, String> {
        self.admit_produced_with_memory(host, output, &mut |_| Ok(()))
    }
    /// Cold interface production with the WHOLE working/resident set
    /// admitted BEFORE any of it allocates (PLAN-938): one conservative
    /// bound covers the canonical manifest clone + facts re-parse, the
    /// physical plan model, the expanded declarations model and digest map,
    /// the four required pages with their Arc headers, and the binding
    /// page/digest. The host holds the ticket across production and retains
    /// it on the admitted environment's allocation identity.
    pub fn admit_produced_with_memory(
        self,
        host: &HostAuthority,
        output: &mut dyn PageProduction,
        memory: &mut dyn FnMut(usize) -> Result<(), String>,
    ) -> Result<AdmittedForeign, String> {
        memory(self.cold_interface_memory_bound()?)?;
        self.admit_produced_inner(host, output)
    }
    fn cold_interface_memory_bound(&self) -> Result<usize, String> {
        // Zero-allocation derivation: every component is either an exact
        // pre-computed wire size (counting serializer, declaration page
        // preflight) or a conservative per-element bound of the models the
        // stages below materialize.
        let wire = crate::codec::json_size(self, crate::codec::MAX_CODEC_BYTES)
            .map_err(|e| format!("foreign.budget: manual manifest: {e}"))?;
        let declaration_page = projected_page_size(self)?;
        // The canonical stage clones the manifest, renders its canonical
        // wire once, and re-parses the facts model: each pass stays within
        // the wire's scale, plus Vec/String-header slack.
        let canonical = wire
            .saturating_mul(3)
            .saturating_add(std::mem::size_of::<ManualManifest>())
            .saturating_add(64 << 10);
        // The physical plan model (per-function symbol + physical param
        // vecs) and its page encode.
        let functions = self.facts.functions.len();
        let plan = functions
            .saturating_mul(std::mem::size_of::<crate::plan::PhysFn>() + 512)
            .saturating_add(16 << 10);
        // The expanded declarations model and digest map: every declaration
        // clones the manifest-level strings and the WHOLE capability list,
        // keeps its filtered effects, embeds its symbol in the logical name,
        // and adds one BTreeMap node with a cloned name and 64-hex digest.
        let caps: usize = self.facts.capabilities.iter().map(|c| c.len() + 24).sum();
        let per_decl_base = std::mem::size_of::<SourceDecl>()
            .saturating_add(self.provider.len() + 24)
            .saturating_add(self.facts.logical.len() + 24)
            .saturating_add(self.facts.content_version.len() + 24)
            .saturating_add(self.review_id.len() + 24)
            .saturating_add(self.header_digest.len() + 24)
            .saturating_add(self.physical_table_digest.len() + 24)
            .saturating_add(caps)
            .saturating_add(216);
        let mut declarations =
            24usize.saturating_add(per_decl_base.saturating_mul(self.declarations.len()));
        for d in &self.declarations {
            declarations = declarations
                .saturating_add(d.source_name.len() + 24)
                .saturating_add(d.symbol.len().saturating_mul(2) + 24)
                .saturating_add(d.context_symbol.as_ref().map_or(0, |s| s.len() + 24));
            for e in &self.facts.effects {
                if !e.starts_with("pure:") || e.strip_prefix("pure:") == Some(d.symbol.as_str()) {
                    declarations = declarations.saturating_add(e.len() + 24);
                }
            }
        }
        // The four produced pages stay resident with their Arc/Vec headers,
        // and the admitted wrapper owns its own Arc set.
        let pages = wire
            .saturating_add(plan)
            .saturating_add(declaration_page)
            .saturating_add(8 << 10)
            .saturating_add(4 * 40)
            .saturating_add(2 << 10);
        [canonical, plan, declarations, pages]
            .into_iter()
            .try_fold(0usize, |total, n| {
                total.checked_add(n).ok_or_else(|| {
                    "foreign.resource.interface-size: cold interface bound overflow".to_string()
                })
            })
    }
    fn admit_produced_inner(
        self,
        host: &HostAuthority,
        output: &mut dyn PageProduction,
    ) -> Result<AdmittedForeign, String> {
        let logical = Arc::new(self.canonical_bytes_produced(output)?);
        let contract_digest = crate::blake3_hex(&logical);
        qualify_host(&self, &contract_digest, host)?;
        projected_page_size(&self)?;
        let plan = PhysicalPlan::project(&self.facts)?;
        crate::work::observe("foreign-source-project", false);
        let declarations = project_source_declarations(&self);
        let declaration_digests: BTreeMap<_, _> = declarations
            .iter()
            .map(|d| (d.name.clone(), d.digest()))
            .collect();
        crate::work::observe("foreign-source-project", true);
        let mut pages = ForeignPages {
            logical,
            physical: Arc::new(crate::work::produce("foreign-plan-encode", || {
                plan.validate()?;
                produce_page(&plan, output)
            })?),
            declarations: Arc::new(crate::work::produce("foreign-declarations-encode", || {
                produce_page(
                    &DeclarationPageRef {
                        schema: "ace.foreign.source-declarations/1",
                        declarations: &declarations,
                        digests: &declaration_digests,
                    },
                    output,
                )
            })?),
            binding: Arc::default(),
        };
        pages.binding = pages.binding_produced(host, |_| Ok(()), output)?;
        Ok(AdmittedForeign {
            declarations: Arc::new(declarations),
            declaration_digests: Arc::new(declaration_digests),
            manifest: Arc::new(self),
            plan: Arc::new(plan),
            contract_digest: Arc::new(contract_digest),
            provider_digest: Arc::new(host.provider_digest.clone()),
            generation: host.binding_generation,
            pages,
            allocation_identity: Arc::new(()),
        })
    }
}

impl AdmittedForeign {
    pub fn source_declarations_ref(&self) -> &[SourceDecl] {
        &self.declarations
    }
    pub fn source_declarations(&self) -> Vec<SourceDecl> {
        self.declarations.as_ref().clone()
    }
    pub fn pages(&self) -> &ForeignPages {
        &self.pages
    }
    pub fn allocation_identity(&self) -> &Arc<()> {
        &self.allocation_identity
    }

    /// Admit required decoded content under NEW current authority. No parser,
    /// interface extraction, physical projection or artifact encoder runs.
    /// The enclosing host reserves decode/index coexistence before this call.
    pub fn restore_pages(pages: ForeignPages, host: &HostAuthority) -> Result<Self, String> {
        if pages
            .iter()
            .any(|(_, p)| p.len() > crate::codec::MAX_CODEC_BYTES)
        {
            return Err("foreign.restore.interface-budget".into());
        }
        let contract_digest = crate::blake3_hex(&pages.logical);
        let manifest = ManualManifest::decode(&pages.logical)?;
        qualify_host(&manifest, &contract_digest, host)?;
        let plan = crate::codec::plan_codec::decode(&pages.physical).map_err(|e| e.to_string())?;
        plan.validate_against(&manifest.facts)?;
        let declared: DeclarationPage = serde_json::from_slice(&pages.declarations)
            .map_err(|e| format!("foreign.restore.declarations: {e}"))?;
        if declared.schema != "ace.foreign.source-declarations/1"
            || declared.declarations.len() != manifest.declarations.len()
            || declared.digests.len() != declared.declarations.len()
            || declared
                .declarations
                .windows(2)
                .any(|p| p[0].name >= p[1].name)
        {
            return Err("foreign.restore.declaration-coverage".into());
        }
        for declaration in &declared.declarations {
            validate_source_declaration(&manifest, declaration)?;
            if declared.digests.get(&declaration.name) != Some(&declaration.digest()) {
                return Err("foreign.restore.declaration-digest".into());
            }
        }
        let binding: BindingPage = serde_json::from_slice(&pages.binding)
            .map_err(|e| format!("foreign.restore.binding: {e}"))?;
        if binding.schema != "ace.foreign.binding/1"
            || binding.contract != contract_digest
            || binding.physical != crate::blake3_hex(&pages.physical)
            || binding.declarations != crate::blake3_hex(&pages.declarations)
            || binding.provider != host.provider_digest
            || binding.generation != host.binding_generation
        {
            return Err("foreign.restore.binding-identity".into());
        }
        Ok(Self {
            manifest: Arc::new(manifest),
            plan: Arc::new(plan),
            contract_digest: Arc::new(contract_digest),
            provider_digest: Arc::new(host.provider_digest.clone()),
            generation: host.binding_generation,
            declarations: Arc::new(declared.declarations),
            declaration_digests: Arc::new(declared.digests),
            pages,
            allocation_identity: Arc::new(()),
        })
    }

    /// The admitted interface is immutable; a provider body edit changes only
    /// process-local authority and its untrusted binding-dependency page.
    pub fn rebind(&self, host: &HostAuthority) -> Result<Self, String> {
        self.rebind_reserved(host, |_, _| Ok(()))
    }
    /// The composition reserves both the new required page and its separately
    /// owned binding digest before either allocation. Immutable interface data
    /// and existing digest allocations remain shared across aliases.
    pub fn rebind_reserved(
        &self,
        host: &HostAuthority,
        reserve: impl FnOnce(usize, usize) -> Result<(), String>,
    ) -> Result<Self, String> {
        self.rebind_produced(host, reserve, &mut ())
    }
    pub fn rebind_produced(
        &self,
        host: &HostAuthority,
        reserve: impl FnOnce(usize, usize) -> Result<(), String>,
        output: &mut dyn PageProduction,
    ) -> Result<Self, String> {
        qualify_host(&self.manifest, &self.contract_digest, host)?;
        let binding = self.pages.binding_produced(
            host,
            |bytes| {
                reserve(
                    bytes,
                    host.provider_digest.len()
                        + std::mem::size_of::<String>()
                        + 2 * std::mem::size_of::<usize>(),
                )
            },
            output,
        )?;
        let mut result = self.clone();
        result.provider_digest = Arc::new(host.provider_digest.clone());
        result.generation = host.binding_generation;
        result.pages.binding = binding;
        Ok(result)
    }
    /// Allocation identity of immutable per-binding metadata. Page aliases can
    /// outlive an environment independently and have their own byte ownership.
    pub fn binding_metadata_identity(&self) -> &Arc<String> {
        &self.provider_digest
    }

    /// Validate persisted required pages against an already current admitted
    /// environment without manufacturing authority from those pages.
    pub fn restore_required(&self, pages: ForeignPages) -> Result<Self, String> {
        for ((_, current), (_, persisted)) in self.pages.iter().zip(pages.iter()) {
            if current.as_slice() != persisted.as_slice() {
                return Err("foreign.restore.current-interface".into());
            }
        }
        // The current environment already owns deeply admitted typed data.
        // Matching byte identities reuse it; no producer or encoder is entered.
        let mut result = self.clone();
        result.pages = pages;
        Ok(result)
    }
    pub fn declaration_digest(&self, name: &str) -> Option<&str> {
        self.declaration_digests.get(name).map(String::as_str)
    }
    pub fn admits_declaration(&self, declaration: &SourceDecl) -> bool {
        self.declarations
            .binary_search_by(|d| d.name.cmp(&declaration.name))
            .ok()
            .is_some_and(|index| self.declarations[index] == *declaration)
    }
    /// Revalidate current permission/registry/binding metadata. The already
    /// admitted immutable physical plan is neither reconstructed nor encoded.
    pub fn requalify(&self, host: &HostAuthority) -> Result<(), String> {
        qualify_host(&self.manifest, &self.contract_digest, host)?;
        if host.provider_digest != *self.provider_digest
            || host.binding_generation != self.generation
        {
            return Err("foreign.authority.binding-changed".into());
        }
        Ok(())
    }
    pub fn manifest(&self) -> &ManualManifest {
        &self.manifest
    }
    pub fn plan(&self) -> &PhysicalPlan {
        &self.plan
    }
    pub fn contract_digest(&self) -> &str {
        &self.contract_digest
    }
    pub fn provider_digest(&self) -> &str {
        &self.provider_digest
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn declarations(&self) -> BTreeMap<&str, &crate::FnFact> {
        self.manifest
            .declarations
            .iter()
            .map(|d| {
                (
                    d.source_name.as_str(),
                    self.manifest
                        .facts
                        .function(&d.symbol)
                        .expect("admitted symbol"),
                )
            })
            .collect()
    }
}

fn validate_source_declaration(
    manifest: &ManualManifest,
    declaration: &SourceDecl,
) -> Result<(), String> {
    declaration.validate()?;
    let entry = manifest
        .declarations
        .iter()
        .find(|d| d.source_name == declaration.name)
        .ok_or("foreign.restore.unknown-declaration")?;
    let function = manifest
        .facts
        .function(&entry.symbol)
        .ok_or("foreign.restore.logical-symbol")?;
    let logical_symbol = declaration
        .logical
        .strip_prefix(&manifest.facts.logical)
        .and_then(|s| s.strip_prefix('/'));
    let expected_effects = manifest.facts.effects.iter().filter(|e| {
        !e.starts_with("pure:") || e.strip_prefix("pure:") == Some(entry.symbol.as_str())
    });
    let valid_set = |actual: &[String], expected: &[String]| {
        actual.len() == expected.len()
            && actual.windows(2).all(|w| w[0] <= w[1])
            && actual.iter().all(|a| {
                actual.iter().filter(|x| *x == a).count()
                    == expected.iter().filter(|x| *x == a).count()
            })
    };
    if declaration.provider != manifest.provider
        || logical_symbol != Some(entry.symbol.as_str())
        || declaration.content_version != manifest.facts.content_version
        || declaration.review_id != manifest.review_id
        || declaration.header_digest != manifest.header_digest
        || declaration.physical_table_digest != manifest.physical_table_digest
        || declaration.context_symbol != entry.context_symbol
        || &declaration.function != function
        || declaration.effects.len() != expected_effects.clone().count()
        || !declaration.effects.windows(2).all(|w| w[0] <= w[1])
        || !declaration.effects.iter().all(|e| {
            declaration.effects.iter().filter(|a| *a == e).count()
                == expected_effects.clone().filter(|a| *a == e).count()
        })
        || !valid_set(&declaration.capabilities, &manifest.facts.capabilities)
    {
        return Err("foreign.restore.declaration-logical-mismatch".into());
    }
    Ok(())
}

fn project_source_declarations(manifest: &ManualManifest) -> Vec<SourceDecl> {
    let mut declarations: Vec<_> = manifest
        .declarations
        .iter()
        .map(|d| {
            let mut effects: Vec<_> = manifest
                .facts
                .effects
                .iter()
                .filter(|e| {
                    !e.starts_with("pure:") || e.strip_prefix("pure:") == Some(d.symbol.as_str())
                })
                .cloned()
                .collect();
            effects.sort();
            let mut capabilities = manifest.facts.capabilities.clone();
            capabilities.sort();
            SourceDecl {
                name: d.source_name.clone(),
                provider: manifest.provider.clone(),
                logical: format!("{}/{}", manifest.facts.logical, d.symbol),
                content_version: manifest.facts.content_version.clone(),
                review_id: manifest.review_id.clone(),
                header_digest: manifest.header_digest.clone(),
                physical_table_digest: manifest.physical_table_digest.clone(),
                context_symbol: d.context_symbol.clone(),
                function: manifest
                    .facts
                    .function(&d.symbol)
                    .expect("admitted symbol")
                    .clone(),
                effects,
                capabilities,
            }
        })
        .collect();
    declarations.sort_by(|a, b| a.name.cmp(&b.name));
    declarations
}
fn qualify_host(
    manifest: &ManualManifest,
    contract_digest: &str,
    host: &HostAuthority,
) -> Result<(), String> {
    if !host.capabilities.contains(SOURCE_CAP)
        || manifest
            .facts
            .capabilities
            .iter()
            .any(|c| !host.capabilities.contains(c))
    {
        return Err("foreign.capability: current host denies source FFI".into());
    }
    if host.review_id != manifest.review_id
        || host.contract_digest != contract_digest
        || host.provider != manifest.provider
        || host.header_digest != manifest.header_digest
        || host.physical_table_digest != manifest.physical_table_digest
        || host.target != manifest.target
        || !digest(&host.provider_digest)
    {
        return Err("foreign.authority: current review/provider binding does not match".into());
    }
    if manifest.declarations.iter().any(|d| {
        !host.available_symbols.contains(&d.symbol)
            || d.context_symbol
                .as_ref()
                .is_some_and(|s| !host.available_symbols.contains(s))
    }) {
        return Err("foreign.symbol: provider lacks a reviewed symbol".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FactsSource, FnFact, FACTS_FORMAT};

    fn fixture() -> (ManualManifest, HostAuthority) {
        let m = ManualManifest {
            schema: MANUAL_SCHEMA.into(),
            review_id: "review/c-provider-v1".into(),
            provider: "independent-c".into(),
            header_digest: "a".repeat(64),
            physical_table_digest: "b".repeat(64),
            target: crate::plan::TARGET.into(),
            profile: crate::plan::PROFILE.into(),
            callconv: "windows-x64".into(),
            direction: "source-import".into(),
            facts: InterfaceFacts {
                format: FACTS_FORMAT.into(),
                logical: "c/provider".into(),
                content_version: "v1".into(),
                source: FactsSource::Typed {
                    id: "manual/review/c-provider-v1".into(),
                },
                functions: vec![FnFact {
                    completion: None,
                    symbol: "c_add".into(),
                    form: FnForm::Pure {
                        params: vec![LaneKind::I32, LaneKind::I32],
                        ret: LaneKind::I32,
                    },
                    error_model: None,
                    semantic_ref: None,
                    resource: None,
                }],
                effects: vec!["pure:c_add".into()],
                capabilities: vec![SOURCE_CAP.into()],
            },
            declarations: vec![ManualDecl {
                context_symbol: None,
                source_name: "foreign_add".into(),
                symbol: "c_add".into(),
            }],
        };
        let host = HostAuthority {
            review_id: m.review_id.clone(),
            contract_digest: m.contract_digest().unwrap(),
            provider: m.provider.clone(),
            provider_digest: "c".repeat(64),
            header_digest: m.header_digest.clone(),
            physical_table_digest: m.physical_table_digest.clone(),
            target: m.target.clone(),
            capabilities: [SOURCE_CAP.into()].into_iter().collect(),
            available_symbols: ["c_add".into()].into_iter().collect(),
            binding_generation: 7,
        };
        (m, host)
    }

    #[test]
    fn resource_manifest_admits_projects_and_restores() {
        use crate::resource::{
            ResKind, ResOut, ResourceForm, ResourceSig, RESOURCE_CAP,
            RESOURCE_SIG_FORMAT,
        };
        let mut m = fixture().0;
        m.schema = MANUAL_SCHEMA_V2.into();
        m.provider = "r939".into();
        m.facts.capabilities = vec![SOURCE_CAP.into(), RESOURCE_CAP.into()];
        m.facts.effects = vec!["pure:t939_byte_length".into()];
        m.facts.functions = vec![FnFact {
            completion: None,
            symbol: "t939_byte_length".into(),
            // Authoritative form is the resource sig; the scalar form is
            // ignored for resource entries.
            form: FnForm::Pure {
                params: vec![],
                ret: LaneKind::I32,
            },
            error_model: None,
            semantic_ref: None,
            resource: Some(ResourceSig {
                format: RESOURCE_SIG_FORMAT.into(),
                params: vec![ResKind::ViewText],
                form: ResourceForm::Pure { ret: ResOut::U64 },
                atomic: false,
                noescape: false,
                typed_peer: false,
                wide_scalars: false,
                owned_bytes: false,
                repr_c: false,
                typed_handles: false,
                structured_error: None,
                general_callbacks: false,
                typed_slices: false,
                async_completion: false,
            }),
        }];
        m.declarations = vec![ManualDecl {
            context_symbol: None,
            source_name: "t939_byte_length".into(),
            symbol: "t939_byte_length".into(),
        }];
        let host = HostAuthority {
            review_id: m.review_id.clone(),
            contract_digest: m.contract_digest().unwrap(),
            provider: m.provider.clone(),
            provider_digest: "c".repeat(64),
            header_digest: m.header_digest.clone(),
            physical_table_digest: m.physical_table_digest.clone(),
            target: m.target.clone(),
            capabilities: [SOURCE_CAP.into(), RESOURCE_CAP.into()]
                .into_iter()
                .collect(),
            available_symbols: ["t939_byte_length".into()].into_iter().collect(),
            binding_generation: 1,
        };
        assert!(m.validate().is_ok());
        let admitted = m.clone().admit(&host).expect("resource manifest admits");
        let decl = admitted.source_declarations_ref()[0].clone();
        assert!(decl.resource().is_some());
        assert_eq!(decl.arity(), 1);
        assert_eq!(
            decl.source_result_kind(),
            crate::manual::SourceResultKind::I32
        );
        assert_eq!(decl.resource().unwrap().phys_param_count(), 2);
        // pages restore fail-closed against the same authority
        let pages = admitted.pages().clone();
        let restored = AdmittedForeign::restore_pages(pages, &host).expect("restore");
        assert!(restored.admits_declaration(&decl));
        // resource entries in a /1 manifest are a version mismatch
        let mut v1 = m.clone();
        v1.schema = MANUAL_SCHEMA.into();
        assert!(v1.validate().unwrap_err().contains("ace.foreign.manual/2"));
        // missing foreign.resource capability is named-rejected
        let mut nocap = m.clone();
        nocap.facts.capabilities = vec![SOURCE_CAP.into()];
        let mut host_nc = host.clone();
        host_nc.capabilities.remove(RESOURCE_CAP);
        assert!(nocap.validate().unwrap_err().contains("foreign.resource"));
    }

    #[test]
    fn declaration_expansion_is_admitted_before_any_projection() {
        for oversized in [false, true] {
            let (mut manifest, mut host) = fixture();
            // Escapes exercise the JSON byte count, rather than a string-length
            // estimate. Shared fields are repeated in every projected function.
            manifest.provider = "provider\"\\\n中文".repeat(if oversized { 4_000 } else { 4 });
            manifest.facts.effects = vec!["checked".into(), "checked".into()];
            manifest.facts.capabilities.push(SOURCE_CAP.into());
            let function = manifest.facts.functions[0].clone();
            manifest.facts.functions.clear();
            manifest.declarations.clear();
            host.available_symbols.clear();
            for i in 0..32 {
                let mut function = function.clone();
                function.symbol = format!("c_function_{i}");
                host.available_symbols.insert(function.symbol.clone());
                manifest.declarations.push(ManualDecl {
                    source_name: format!("foreign_function_{i}"),
                    symbol: function.symbol.clone(),
                    context_symbol: None,
                });
                manifest.facts.functions.push(function);
            }
            host.provider = manifest.provider.clone();
            host.contract_digest = manifest.contract_digest().unwrap();
            assert!(manifest.canonical_bytes().unwrap().len() < crate::codec::MAX_CODEC_BYTES);
            if oversized {
                let rejected = crate::work::with_observer(
                    Arc::new(|stage, _| {
                        assert!(
                            stage == "foreign-logical-encode",
                            "oversized projection entered producer {stage}"
                        );
                    }),
                    || manifest.admit(&host),
                )
                .unwrap_err();
                assert!(rejected.contains("foreign.budget"), "{rejected}");
            } else {
                let expected = projected_page_size(&manifest).unwrap();
                let admitted = manifest.admit(&host).unwrap();
                assert_eq!(expected, admitted.pages.declarations.len());
                AdmittedForeign::restore_pages(admitted.pages.clone(), &host).unwrap();
            }
        }
    }

    #[test]
    fn required_interface_recovers_without_any_producer_and_rebind_shares_interface() {
        use std::sync::Mutex;
        let (manifest, host) = fixture();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let captured = seen.clone();
        let environment = crate::work::with_observer(
            Arc::new(move |stage, produced| {
                captured.lock().unwrap().push((stage, produced));
            }),
            || manifest.admit(&host),
        )
        .unwrap();
        for stage in [
            "foreign-logical-encode",
            "foreign-plan-project",
            "foreign-source-project",
            "foreign-plan-encode",
            "foreign-declarations-encode",
            "foreign-binding-encode",
        ] {
            assert!(
                seen.lock().unwrap().contains(&(stage, false)),
                "{stage} missing attempt"
            );
            assert!(
                seen.lock().unwrap().contains(&(stage, true)),
                "{stage} missing output"
            );
        }
        let pages = environment.pages().clone();
        drop(environment);
        let restored = crate::work::with_observer(
            Arc::new(|stage, _| {
                panic!("recovery entered producer {stage}");
            }),
            || AdmittedForeign::restore_pages(pages.clone(), &host),
        )
        .unwrap();
        assert_eq!(
            restored.declaration_digest("foreign_add"),
            Some(restored.source_declarations()[0].digest().as_str())
        );
        let mut changed = host.clone();
        changed.provider_digest = "d".repeat(64);
        changed.binding_generation += 1;
        seen.lock().unwrap().clear();
        let captured = seen.clone();
        let rebound = crate::work::with_observer(
            Arc::new(move |stage, produced| {
                captured.lock().unwrap().push((stage, produced));
            }),
            || restored.rebind(&changed),
        )
        .unwrap();
        assert_eq!(
            *seen.lock().unwrap(),
            vec![
                ("foreign-binding-encode", false),
                ("foreign-binding-encode", true)
            ]
        );
        assert!(Arc::ptr_eq(&restored.plan, &rebound.plan));
        assert!(Arc::ptr_eq(&restored.manifest, &rebound.manifest));
        for (which, before) in pages.iter().take(3) {
            let after = rebound
                .pages()
                .iter()
                .find(|(name, _)| *name == which)
                .unwrap()
                .1;
            assert!(Arc::ptr_eq(before, after));
        }
        assert!(!Arc::ptr_eq(
            &restored.pages.binding,
            &rebound.pages.binding
        ));
        assert!(AdmittedForeign::restore_pages(rebound.pages.clone(), &changed).is_ok());
        assert!(AdmittedForeign::restore_pages(pages, &changed).is_err());
        changed.capabilities.clear();
        assert!(restored.rebind(&changed).is_err());
        assert!(AdmittedForeign::restore_pages(rebound.pages.clone(), &changed).is_err());
    }

    #[test]
    fn required_interface_rejects_rehashed_slot_declaration_and_binding_forgery() {
        let (manifest, host) = fixture();
        let environment = manifest.admit(&host).unwrap();
        for axis in 0..10 {
            let mut pages = environment.pages.clone();
            let mut plan = environment.plan.as_ref().clone();
            if axis < 6 {
                let crate::PhysForm::Pure { params, ret } = &mut plan.functions[0].form else {
                    unreachable!()
                };
                match axis {
                    0 => params[0].lane = crate::PhysLane::BoolU8,
                    1 => params[0].slot = crate::SlotClass::GpRegister { index: 1 },
                    2 => params[0].stack_bank = Some(crate::lane::SlotBank::Gp),
                    3 => params[0].name = "p1".into(),
                    4 => *ret = crate::PhysRet::RaxBoolU8,
                    5 => {
                        params.pop();
                    }
                    _ => unreachable!(),
                }
                pages.physical = Arc::new(crate::codec::plan_codec::encode(&plan).unwrap());
                pages.binding = pages.binding(&host).unwrap();
            } else if axis < 9 {
                let mut declared: DeclarationPage =
                    serde_json::from_slice(&pages.declarations).unwrap();
                match axis {
                    6 => declared.declarations[0].header_digest = "e".repeat(64),
                    7 => declared.declarations[0].effects.clear(),
                    8 => declared.declarations[0].logical = "different/c_add".into(),
                    _ => unreachable!(),
                }
                declared.digests.insert(
                    declared.declarations[0].name.clone(),
                    declared.declarations[0].digest(),
                );
                pages.declarations = Arc::new(serde_json::to_vec(&declared).unwrap());
                pages.binding = pages.binding(&host).unwrap();
            } else {
                let mut binding: BindingPage = serde_json::from_slice(&pages.binding).unwrap();
                binding.generation += 1;
                pages.binding = Arc::new(serde_json::to_vec(&binding).unwrap());
            }
            assert!(
                AdmittedForeign::restore_pages(pages, &host).is_err(),
                "axis {axis}"
            );
        }
        for stage in ["logical", "physical", "declarations", "binding"] {
            let mut pages = environment.pages.clone();
            let page = match stage {
                "logical" => &mut pages.logical,
                "physical" => &mut pages.physical,
                "declarations" => &mut pages.declarations,
                _ => &mut pages.binding,
            };
            let mut wire: serde_json::Value = serde_json::from_slice(page).unwrap();
            wire["safe"] = true.into();
            *page = Arc::new(serde_json::to_vec(&wire).unwrap());
            assert!(
                AdmittedForeign::restore_pages(pages, &host).is_err(),
                "{stage}"
            );
        }
    }

    #[test]
    fn requalification_uses_admitted_plan_and_current_registry_metadata() {
        let (m, host) = fixture();
        let environment = m.admit(&host).unwrap();
        for declaration in environment.source_declarations() {
            assert_eq!(
                environment.declaration_digest(&declaration.name),
                Some(declaration.digest().as_str())
            );
        }
        environment.requalify(&host).unwrap();
        let mut denied = host.clone();
        denied.capabilities.clear();
        assert!(environment
            .requalify(&denied)
            .unwrap_err()
            .starts_with("foreign.capability"));
        let mut changed = host.clone();
        changed.binding_generation += 1;
        assert_eq!(
            environment.requalify(&changed).unwrap_err(),
            "foreign.authority.binding-changed"
        );
        changed = host.clone();
        changed.provider_digest = "d".repeat(64);
        assert_eq!(
            environment.requalify(&changed).unwrap_err(),
            "foreign.authority.binding-changed"
        );
        changed = host.clone();
        changed.contract_digest = "e".repeat(64);
        assert!(environment.requalify(&changed).is_err());
        changed = host.clone();
        changed.available_symbols.clear();
        assert!(environment
            .requalify(&changed)
            .unwrap_err()
            .starts_with("foreign.symbol"));
    }

    #[test]
    fn source_wire_arity_is_rejected_before_physical_projection() {
        let (mut manifest, host) = fixture();
        let FnForm::Pure { params, .. } = &mut manifest.facts.functions[0].form else {
            unreachable!()
        };
        *params = vec![LaneKind::I32; 255];
        manifest.validate().unwrap(); // candidate-shape control, not a C-call authorization
        let FnForm::Pure { params, .. } = &mut manifest.facts.functions[0].form else {
            unreachable!()
        };
        params.push(LaneKind::I32);
        assert!(manifest
            .validate()
            .unwrap_err()
            .starts_with("foreign.signature"));
        let failure = crate::work::with_observer(
            Arc::new(|stage, _| {
                assert_ne!(
                    stage, "foreign-plan-project",
                    "unsupported arity reached the plan producer"
                );
            }),
            || manifest.admit(&host),
        );
        assert!(failure.unwrap_err().starts_with("foreign.signature"));
        let (manifest, host) = fixture();
        let mut declaration = manifest
            .admit(&host)
            .unwrap()
            .source_declarations()
            .remove(0);
        let FnForm::Pure { params, .. } = &mut declaration.function.form else {
            unreachable!()
        };
        *params = vec![LaneKind::I32; 256];
        assert!(declaration
            .validate()
            .unwrap_err()
            .starts_with("foreign.signature"));
    }

    #[test]
    fn current_authority_is_required_and_cannot_be_restored_from_json() {
        let (m, host) = fixture();
        let bytes = serde_json::to_vec(&m).unwrap();
        let decoded = ManualManifest::decode(&bytes).unwrap();
        assert_eq!(decoded.clone().admit(&host).unwrap().generation(), 7);
        let mut revoked = host.clone();
        revoked.capabilities.clear();
        assert!(decoded
            .admit(&revoked)
            .unwrap_err()
            .contains("foreign.capability"));
        let mut forged: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        forged["safe"] = true.into();
        assert!(ManualManifest::decode(&serde_json::to_vec(&forged).unwrap()).is_err());
    }

    #[test]
    fn provider_body_changes_binding_not_contract() {
        let (m, host) = fixture();
        let old = m.clone().admit(&host).unwrap();
        let mut edited = host.clone();
        edited.provider_digest = "d".repeat(64);
        edited.binding_generation += 1;
        let new = m.admit(&edited).unwrap();
        assert_eq!(old.contract_digest(), new.contract_digest());
        assert_eq!(old.plan(), new.plan());
        assert_ne!(old.provider_digest(), new.provider_digest());
        assert_ne!(old.generation(), new.generation());
    }

    #[test]
    fn rejects_wrong_review_provenance_target_and_missing_symbol() {
        let (m, host) = fixture();
        for axis in 0..7 {
            let mut h = host.clone();
            match axis {
                0 => h.review_id.push('x'),
                1 => h.contract_digest = "0".repeat(64),
                2 => h.header_digest = "0".repeat(64),
                3 => h.physical_table_digest = "0".repeat(64),
                4 => h.target = "other".into(),
                5 => h.provider.push('x'),
                _ => h.available_symbols.clear(),
            }
            assert!(m.clone().admit(&h).is_err(), "axis {axis}");
        }
        assert!(m.admit(&host).is_ok());
    }

    #[test]
    fn selection_and_source_type_boundary_are_not_typed_bridge_support() {
        let (m, _) = fixture();
        let mut empty = m.clone();
        empty.declarations.clear();
        assert!(empty.validate().unwrap_err().contains("foreign.selection"));
        let mut wide = m.clone();
        wide.facts.functions[0].form = FnForm::Pure {
            params: vec![LaneKind::I64],
            ret: LaneKind::Bool,
        };
        assert!(wide.validate().unwrap_err().contains("foreign.signature"));
        let mut bad_ident = m.clone();
        bad_ident.declarations[0].source_name = "3bad".into();
        assert!(bad_ident.validate().unwrap_err().contains("foreign.name"));
        assert!(m.validate().is_ok());
    }

    #[test]
    fn strict_decode_budget_version_and_contract_tampering() {
        let (m, h) = fixture();
        let mut other = m.clone();
        other.schema = "ace.foreign.manual/0".into();
        assert!(ManualManifest::decode(&serde_json::to_vec(&other).unwrap()).is_err());
        assert!(ManualManifest::decode(&vec![b' '; crate::codec::MAX_CODEC_BYTES + 1]).is_err());
        other = m;
        other.facts.functions[0].form = FnForm::Pure {
            params: vec![LaneKind::Bool, LaneKind::I32],
            ret: LaneKind::I32,
        };
        assert!(other.admit(&h).unwrap_err().contains("foreign.authority"));
    }
    #[test]
    fn manual_source_never_admits_unknown_effects_or_unqualified_semantic_services() {
        let (m, h) = fixture();
        let mut candidates = Vec::new();
        let mut x = m.clone();
        x.facts.effects.push("owns:raw-pointer".into());
        candidates.push(x);
        let mut x = m.clone();
        x.facts.effects.clear();
        candidates.push(x);
        let mut x = m.clone();
        x.facts.capabilities.clear();
        candidates.push(x);
        let mut x = m.clone();
        x.facts.functions[0].semantic_ref = Some(("wrong-service".into(), "stale-version".into()));
        candidates.push(x);
        let mut x = m.clone();
        x.facts.source = FactsSource::CheckedSource {
            module: "forged-safe".into(),
            source_sha256: "0".repeat(64),
        };
        candidates.push(x);
        for candidate in candidates {
            assert!(candidate.clone().admit(&h).is_err());
            assert!(ManualManifest::decode(&serde_json::to_vec(&candidate).unwrap()).is_err());
        }
        assert!(m.admit(&h).is_ok());
    }

    #[test]
    fn linux_target_and_sysv64_callconv_validate_and_reject_mismatches() {
        let (mut linux, mut host) = fixture();
        linux.target = crate::plan::LINUX_TARGET.into();
        linux.callconv = crate::plan::LINUX_CALLCONV.into();
        host.target = crate::plan::LINUX_TARGET.into();
        host.contract_digest = linux.contract_digest().unwrap();
        assert!(linux.validate().is_ok());
        assert!(linux.clone().admit(&host).is_ok());

        // Mismatched (target, callconv) pairs or unknown Linux targets stay rejected.
        for (target, callconv) in [
            (crate::plan::LINUX_TARGET, "windows-x64"),
            (crate::plan::TARGET, crate::plan::LINUX_CALLCONV),
            ("x86_64-unknown-linux-musl", crate::plan::LINUX_CALLCONV),
            ("aarch64-unknown-linux-gnu", crate::plan::LINUX_CALLCONV),
        ] {
            let mut bad = linux.clone();
            bad.target = target.into();
            bad.callconv = callconv.into();
            assert_eq!(
                bad.validate().unwrap_err(),
                "foreign.abi: unsupported target/profile/callconv/direction",
                "pair ({target}, {callconv}) must be rejected"
            );
        }
    }

    #[test]
    fn aapcs64_admits_borrowed_text_and_frame_but_rejects_other_non_scalar_shapes() {
        use crate::resource::{
            ResKind, ResOut, ResourceForm, ResourceSig,
        };
        let make_arm = |sig: ResourceSig| {
            let (mut m, mut h) = fixture();
            m.schema = MANUAL_SCHEMA_V2.into();
            m.target = crate::plan::LINUX_ARM_TARGET.into();
            m.callconv = crate::plan::ProviderAbi::Aapcs64.callconv().into();
            m.facts.capabilities = vec![
                SOURCE_CAP.into(),
                crate::resource::RESOURCE_CAP.into(),
            ];
            if matches!(sig.form, ResourceForm::Fallible { .. }) {
                m.facts.effects = vec!["checked".into()];
                m.facts.functions[0].error_model = Some(crate::facts::ErrorModel {
                    kind: "status-i32".into(),
                    codes: vec![(-1, "empty-input".into())],
                });
            }
            m.facts.functions[0].resource = Some(sig);
            h.target = m.target.clone();
            h.capabilities = m.facts.capabilities.iter().cloned().collect();
            h.contract_digest = m.contract_digest().unwrap_or_default();
            (m, h)
        };
        let make_sig = |params, form, async_completion| ResourceSig {
            format: crate::resource::RESOURCE_SIG_FORMAT.into(),
            params,
            form,
            atomic: false,
            noescape: false,
            typed_peer: false,
            wide_scalars: false,
            owned_bytes: false,
            repr_c: false,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion,
        };
        // Admitted: [ViewText] -> Pure{I32|Bool}, Fallible{ctx:None, out:Some(I32)}
        for form in [
            ResourceForm::Pure { ret: ResOut::I32 },
            ResourceForm::Pure { ret: ResOut::Bool },
            ResourceForm::Fallible {
                ctx: None,
                out: Some(ResOut::I32),
            },
        ] {
            let sig = make_sig(vec![ResKind::ViewText], form, false);
            let (m, h) = make_arm(sig);
            if let Err(e) = m.validate() {
                panic!(
                    "expected AAPCS64 admit for {:?}, got: {e}",
                    m.facts.functions[0].resource
                );
            }
            assert!(m.admit(&h).is_ok());
        }
        // Still rejected: OutBytes, Handle, ViewBytes, async ViewText
        for (params, async_completion) in [
            (vec![ResKind::OutBytes], false),
            (vec![ResKind::ViewBytes], false),
            (vec![ResKind::Handle { provider: "p".into() }], false),
            (vec![ResKind::ViewText], true),
        ] {
            let sig = make_sig(
                params,
                ResourceForm::Pure { ret: ResOut::I32 },
                async_completion,
            );
            let (m, _) = make_arm(sig);
            assert!(
                m.validate().is_err(),
                "expected AAPCS64 reject for {:?}",
                m.facts.functions[0].resource
            );
        }
    }
}
