//! Local APE package storage and the editor.syntax/v1 contract.
#[cfg(feature = "av")]
pub mod av;
#[cfg(feature = "av")]
pub mod resident;
pub mod abi;
pub mod dev;
pub mod dialect;
pub mod diff;
pub mod editor_tab;
pub mod editor_view;
pub mod host_sdk;
pub mod lsp;
pub mod marketplace;
pub mod parser_point;
pub mod pkg;
pub mod preview;
#[cfg(not(target_arch = "wasm32"))]
pub mod preview_host;
pub mod remote;
pub mod store;
pub mod task;
pub mod trust;
pub mod ui;
pub use diff::{
    parse_diff_filter_resource, structured_table_to_ui_node, validate_diff_permissions,
    validate_diff_provider_output, DiffFallbackNotice, DiffFilterCodeOutput, DiffFilterDocument,
    DiffFilterRule, DiffProviderConfig, DiffProviderInput, DiffProviderOutput,
    DiffProviderRunOutcome, StructuredTableRow, TableDiffRowStatus,
    DEFAULT_DIFF_PROVIDER_INPUT_BYTES, DIFF_FILTER_POINT, DIFF_FILTER_SCHEMA, DIFF_PROVIDER_POINT,
    MAX_DIFF_FILTER_CODE_INPUT_BYTES, MAX_DIFF_FILTER_REGEX_BYTES,
    MAX_DIFF_FILTER_RESOURCE_BYTES, MAX_DIFF_FILTER_RULES, MAX_DIFF_PROVIDER_INPUT_BYTES,
    MAX_DIFF_PROVIDER_LINES, MAX_DIFF_PROVIDER_LINE_BYTES,
};
#[cfg(feature = "av")]
pub use diff::{DiffFilterCodeRunner, DiffProviderRunner};
pub use editor_tab::{
    validate_editor_tab_permissions, validate_editor_tab_reply, validate_tab_descriptor,
    EditorTabExecConfig, EditorTabInstance, EditorTabManager, EditorTabReply, EditorTabRequest,
    EditorTabViewSnapshot, TabDescriptor, TabInstanceStatus, MAX_OPEN_EDITOR_TABS,
    MAX_TAB_ACTION_BYTES, MAX_TAB_HOST_ACTION_BYTES, MAX_TAB_PAYLOAD_BYTES, MAX_TAB_REQUEST_BYTES,
    MAX_TAB_STATE_BYTES,
};
pub use editor_view::{
    validate_decoration_request, validate_decoration_response, validate_editor_view_permissions,
    validate_folding_request, validate_folding_response, validate_viewport_syntax_request,
    validate_viewport_syntax_response, BlockCommentRule, DecorationItem, DecorationKind,
    DecorationProvider, DecorationRequest, DecorationResponse, DecorationRule, DecorationRules,
    DecorationTone, FoldingKind, FoldingProvider, FoldingRange, FoldingRequest, FoldingResponse,
    FoldingRule, FoldingRules, ViewportSyntaxProvider, ViewportSyntaxRequest,
    ViewportSyntaxResponse, ViewportSyntaxRules, ViewportWordRule, DECORATION_POINT,
    FOLDING_POINT, MAX_CARRY_STATE_BYTES, MAX_DECORATIONS, MAX_DECORATION_HOVER_BYTES,
    MAX_DECORATION_TEXT_BYTES, MAX_FOLDING_RANGES, MAX_FOLD_COLLAPSED_TEXT_BYTES,
    MAX_VIEWPORT_BYTES, MAX_VIEWPORT_LINES, MAX_VIEW_RULES_BYTES, MAX_VIEW_RULE_ENTRIES,
    SYNTAX_V2_POINT,
};
#[cfg(feature = "av")]
pub use editor_tab::EditorTabCodeRunner;
pub use dev::{
    dev_reload_once, init_plugin_project, publish_plugin_to_tuf_catalog, test_plugin_project,
    DevPublishOutcome, DevReloadOutcome, DevSandboxState, DevTemplate, DevTestReport,
};
pub use dialect::{
    parse_compiler_dialect_manifest, sha256_hex, validate_compiler_dialect_permissions,
    CompilerDialectManifest, DialectBundleBytes, COMPILER_DIALECT_POINT, COMPILER_DIALECT_SCHEMA,
    MAX_COMPILER_DIALECT_ASSET_BYTES, MAX_COMPILER_DIALECT_MANIFEST_BYTES, MAX_CTE_FUEL,
    MAX_CTE_MEM_BYTES, MAX_CTE_OUTPUT_NODES,
};
pub use parser_point::{
    parse_editor_parser_manifest, validate_editor_parser_permissions, EditorParserBundleBytes,
    EditorParserManifest, EDITOR_PARSER_POINT, EDITOR_PARSER_SCHEMA,
    MAX_EDITOR_PARSER_ASSET_BYTES, MAX_EDITOR_PARSER_MANIFEST_BYTES,
};
pub use preview::{
    parse_native_cdylib_manifest, require_preview_runtime_capabilities,
    resolve_effective_hosting_mode, validate_preview_permissions, HostingMode, HostingSpec,
    NativeArtifactEntry, NativeCdylibManifest, StateModel, CAP_CODE_NATIVE_CDYLIB,
    CAP_PREVIEW_FILE_READ, DEFAULT_NATIVE_TARGETS, EXPLORER_PREVIEW_POINT,
    MAX_APEPKG_NATIVE_BYTES, MAX_NATIVE_CDYLIB_ARTIFACTS, MAX_NATIVE_CDYLIB_BYTES,
    MAX_NATIVE_CDYLIB_MANIFEST_BYTES, NATIVE_CDYLIB_MANIFEST_SCHEMA,
};
#[cfg(not(target_arch = "wasm32"))]
pub use preview_host::{
    encode_service_response_frame, NativePreviewCdylib, PreviewDispatcher, PreviewRenderRequest,
    PreviewRenderResult, PreviewRequestC, PreviewResponseC, PreviewStatusCode, PreviewSurface,
    ServiceHostRequest, ServiceHostResponseMeta, ServicePreviewClient, APE_PREVIEW_CABI_V1,
    MAX_SERVICE_FRAME_BYTES, MAX_SERVICE_REQUEST_BYTES,
};
pub use host_sdk::{
    ApeHostSdk, HARNESS_TOOL_POINT, HostMetricsSnapshot, HostPluginMetrics, TOOL_COMMAND_POINT,
};
pub use lsp::{
    byte_offset_to_lsp_pos, encode_lsp_frame, lsp_pos_to_byte_offset,
    lsp_text_edits_to_action_batch, parse_lsp_document_symbols, parse_lsp_locations,
    path_to_file_uri, project_lsp_symbols_to_outline, read_lsp_frame_bounded,
    validate_intelligence_response, validate_lsp_server_spec, verify_binary_sha256,
    CompletionItem, HoverInfo, IntelligenceResponse, LspDocumentSymbol, LspLocation, LspPosition,
    LspRange, LspServerSpec, LspSessionManager, ManagedLspProcess, CAP_PROCESS_LSP,
    LANG_INTELLIGENCE_POINT, LANG_LSP_POINT, MAX_COMPLETIONS, MAX_LSP_FRAME_BYTES,
    MAX_LSP_LOCATIONS, MAX_LSP_SKIPPED_NOTIFICATIONS, MAX_LSP_SYMBOLS, MAX_LSP_SYMBOL_DEPTH,
    MAX_LSP_TEXT_EDITS, MAX_MANAGED_LSP_SESSIONS,
};
pub use task::{
    parse_task_problems, parse_task_specs_resource, resolve_task_cwd, validate_extra_task_args,
    validate_process_task_permissions, validate_task_spec, validate_task_specs,
    ManagedTaskProcess, TaskManager, TaskOutputChunk, TaskPollSnapshot, TaskProblem, TaskSpec,
    TaskStatus, TaskStream, CAP_PROCESS_TASK, DEFAULT_TASK_MAX_OUTPUT_BYTES,
    DEFAULT_TASK_TIMEOUT_MS, MAX_CONCURRENT_TASKS, MAX_TASK_ARGS, MAX_TASK_ARG_BYTES,
    MAX_TASK_ENV_ENTRIES, MAX_TASK_OUTPUT_BYTES, MAX_TASK_RESOURCE_BYTES, MAX_TASK_SPECS,
    MAX_TASK_TIMEOUT_MS, PROCESS_TASK_POINT,
};
pub use marketplace::{
    fetch_and_verify_tuf_catalog, fetch_and_verify_tuf_catalog_with_roots,
    install_from_tuf_source_with_roots, sideload_apepkg, sign_tuf_catalog,
    validate_marketplace_url, verify_and_advance_tuf_catalog, RemoteSource, SignedRemoteCatalog,
    SourceRegistry,
};
pub use ui::{
    derive_settings_form, validate_and_persist_setting, validate_panel_descriptor,
    validate_setting_value, validate_status_item, validate_ui_node, validate_ui_view_bytes,
    ImageFit, PanelDescriptor, PanelLocation, SettingsFormField, StatusAlignment,
    StatusItemDescriptor, TableCell, TableColumn, TableRow, UiNode, CAP_UI_RENDER,
    MAX_EDITOR_TAB_VIEW_BYTES, MAX_TABLE_CELL_BYTES, MAX_TABLE_COLUMNS, MAX_TABLE_ROWS,
    MAX_UI_BYTES, MAX_UI_DEPTH, MAX_UI_NODES, UI_EDITOR_TAB_POINT, UI_PANEL_POINT,
    UI_SETTINGS_POINT, UI_STATUS_POINT,
};
pub use abi::{
    apply_action_edits, read_workspace_file_bounded, require_capability, require_http_capability,
    resolve_workspace_read, valid_permission_spec, validate_action_edits,
    validate_command_descriptor, validate_commands, validate_diagnostics, ActionEditBatch,
    CommandDescriptor, DiagnosticItem, DiagnosticSeverity, DocumentEvent, DocumentEventDispatcher,
    DocumentEventKind, DocumentHookOutcome, PluginStorage, TextEdit, ACTION_POINT,
    CAP_EDITOR_EDIT, CAP_EDITOR_READ, CAP_FS_WORKSPACE_READ, CAP_NET_HTTP_PREFIX,
    CAP_STORAGE_PLUGIN, COMMAND_POINT, DIAGNOSTICS_POINT, MAX_COMMANDS, MAX_DIAGNOSTICS,
    MAX_PLUGIN_STORAGE_BYTES, MAX_TEXT_EDITS,
};
pub use pkg::{Contribution, Dependency, SettingKind, SettingSpec, CURRENT_HOST_API};
pub use remote::{RemoteCatalog, RemoteConfig, RemoteEntry, RemotePackageStatus};
pub use store::{Catalog, CatalogPluginSummary, Command, Package, PackageStore, Payload};
pub use trust::{KeyPairFile, TrustConfig};

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;

pub const SYNTAX_POINT: &str = "editor.syntax/v1";
pub const OUTLINE_POINT: &str = "editor.outline/v1";
pub const MAX_DOCUMENT_BYTES: usize = 128 * 1024;
pub const MAX_RULES: usize = 64;
pub const MAX_TOKENS: usize = 4096;
pub const MAX_QUERY_BYTES: usize = 64 * 1024;
pub const MAX_QUERY_DEPTH: usize = 64;
pub const MAX_OUTLINE_ITEMS: usize = 256;
pub const MAX_OUTLINE_TITLE_BYTES: usize = 256;
pub const MAX_OUTLINE_RULES: usize = 32;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("ape.io: {0}")]
    Io(#[from] io::Error),
    #[error("ape.manifest: {0}")]
    Manifest(String),
    #[error("ape.compatibility: {0}")]
    Compatibility(String),
    #[error("ape.integrity: payload digest mismatch")]
    Integrity,
    #[error("ape.resource: {0}")]
    Resource(String),
    #[error("ape.budget: {0}")]
    Budget(&'static str),
    #[error("ape.code: {0}")]
    Code(String),
    #[error("ape.result: invalid token sequence")]
    Result,
    #[error("ape.conflict: {0}")]
    Conflict(String),
    #[error("ape.permission: {0}")]
    Permission(String),
    #[error("ape.trust: {0}")]
    Trust(String),
    #[error("ape.cancelled")]
    Cancelled,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Keyword,
    Constant,
    Number,
    String,
    Comment,
    Function,
    Type,
    Variable,
    Punctuation,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Token {
    pub start: usize,
    pub end: usize,
    pub category: Category,
}

pub fn validate_tokens(text: &str, tokens: &[Token]) -> Result<(), Error> {
    if tokens.len() > MAX_TOKENS {
        return Err(Error::Budget("tokens"));
    }
    let mut previous_end = 0;
    for token in tokens {
        if previous_end > token.start
            || token.start >= token.end
            || !text.is_char_boundary(token.start)
            || !text.is_char_boundary(token.end)
        {
            return Err(Error::Result);
        }
        previous_end = token.end;
    }
    Ok(())
}

/// Validate a Tree-sitter highlight query payload before host compilation.
pub fn validate_query_source(bytes: &[u8]) -> Result<&str, Error> {
    if bytes.is_empty() {
        return Err(Error::Resource("empty query".into()));
    }
    if bytes.len() > MAX_QUERY_BYTES {
        return Err(Error::Budget("query bytes"));
    }
    if bytes.contains(&0) {
        return Err(Error::Resource("nul byte in query".into()));
    }
    let text = std::str::from_utf8(bytes).map_err(|err| Error::Resource(err.to_string()))?;
    let mut stack = Vec::new();
    let mut in_string = false;
    let mut escape = false;
    let mut in_comment = false;
    for &byte in bytes {
        if in_comment {
            if byte == b'\n' {
                in_comment = false;
            }
            continue;
        }
        if in_string {
            if escape {
                escape = false;
            } else if byte == b'\\' {
                escape = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b';' => in_comment = true,
            b'"' => in_string = true,
            b'(' | b'[' => {
                stack.push(byte);
                if stack.len() > MAX_QUERY_DEPTH {
                    return Err(Error::Budget("query depth"));
                }
            }
            b')' => {
                if stack.pop() != Some(b'(') {
                    return Err(Error::Resource("malformed query".into()));
                }
            }
            b']' => {
                if stack.pop() != Some(b'[') {
                    return Err(Error::Resource("malformed query".into()));
                }
            }
            _ => {}
        }
    }
    if in_string || !stack.is_empty() {
        return Err(Error::Resource("malformed query".into()));
    }
    Ok(text)
}

/// Whole-word literal rules. Work is bounded by the number of input bytes
/// and logarithmic lookup in a capped table.
pub struct Rules(BTreeMap<String, Category>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    word: String,
    category: Category,
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

impl Rules {
    pub const MAX_BYTES: usize = 8192;

    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > Self::MAX_BYTES {
            return Err(Error::Budget("rule bytes"));
        }
        let rules: Vec<Rule> =
            serde_json::from_slice(bytes).map_err(|err| Error::Resource(err.to_string()))?;
        if rules.len() > MAX_RULES {
            return Err(Error::Budget("rules"));
        }
        let mut result = BTreeMap::new();
        for Rule { word, category } in rules {
            if word.is_empty() || word.len() > 64 || !word.chars().all(word_char) {
                return Err(Error::Resource("invalid literal".into()));
            }
            if result.insert(word, category).is_some() {
                return Err(Error::Resource("duplicate literal".into()));
            }
        }
        Ok(Self(result))
    }

    pub fn highlight(&self, text: &str) -> Result<Vec<Token>, Error> {
        if text.len() > MAX_DOCUMENT_BYTES {
            return Err(Error::Budget("document bytes"));
        }
        let mut tokens = Vec::new();
        let mut start = None;
        for (end, ch) in text.char_indices().chain([(text.len(), '\0')]) {
            if word_char(ch) {
                start.get_or_insert(end);
                continue;
            }
            if let Some(start) = start.take() {
                if let Some(&category) = self.0.get(&text[start..end]) {
                    if tokens.len() == MAX_TOKENS {
                        return Err(Error::Budget("tokens"));
                    }
                    tokens.push(Token {
                        start,
                        end,
                        category,
                    });
                }
            }
        }
        validate_tokens(text, &tokens)?;
        Ok(tokens)
    }
}

/// An admitted implementation owned by the syntax worker.
pub struct Provider(ProviderImpl);

enum ProviderImpl {
    Resource(Rules),
    #[cfg(feature = "av")]
    Code(av::CodeProvider),
}

impl Provider {
    pub fn prepare(payload: Payload, bytes: &[u8]) -> Result<Self, Error> {
        let provider = match payload {
            Payload::Resource => ProviderImpl::Resource(Rules::parse(bytes)?),
            #[cfg(feature = "av")]
            Payload::Source => {
                ProviderImpl::Code(av::CodeProvider::load(&av::compile_abc(bytes)?)?)
            }
            #[cfg(feature = "av")]
            Payload::Abc => ProviderImpl::Code(av::CodeProvider::load(bytes)?),
            #[cfg(not(feature = "av"))]
            Payload::Source | Payload::Abc => {
                return Err(Error::Compatibility("AV provider not enabled".into()));
            }
            Payload::TreesitterQuery => {
                return Err(Error::Compatibility(
                    "host tree-sitter parser adapter required".into(),
                ));
            }
            Payload::NativeCdylib => {
                return Err(Error::Compatibility(
                    "native_cdylib payload requires a native host adapter".into(),
                ));
            }
        };
        Ok(Self(provider))
    }

    pub fn highlight(&self, text: &str) -> Result<Vec<Token>, Error> {
        self.highlight_with_cancel(text, &std::sync::atomic::AtomicBool::new(false))
    }

    pub fn highlight_with_cancel(
        &self,
        text: &str,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<Vec<Token>, Error> {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        if text.len() > MAX_DOCUMENT_BYTES {
            return Err(Error::Budget("document bytes"));
        }
        let result = match &self.0 {
            ProviderImpl::Resource(rules) => rules.highlight(text),
            #[cfg(feature = "av")]
            ProviderImpl::Code(code) => code.highlight_with_cancel(text, cancel),
        };
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        result
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutlineItem {
    pub title: String,
    pub level: u8,
    pub start: usize,
    pub end: usize,
}

pub fn validate_outline(text: &str, items: &[OutlineItem]) -> Result<(), Error> {
    if items.len() > MAX_OUTLINE_ITEMS {
        return Err(Error::Budget("outline items"));
    }
    let mut previous_start: Option<usize> = None;
    for item in items {
        if item.title.len() > MAX_OUTLINE_TITLE_BYTES {
            return Err(Error::Budget("outline title"));
        }
        if item.title.trim().is_empty()
            || !(1..=6).contains(&item.level)
            || item.start >= item.end
            || item.end > text.len()
            || !text.is_char_boundary(item.start)
            || !text.is_char_boundary(item.end)
            || previous_start.is_some_and(|prev| prev >= item.start)
        {
            return Err(Error::Result);
        }
        previous_start = Some(item.start);
    }
    Ok(())
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct OutlineRule {
    prefix: String,
    level: u8,
    #[serde(default = "default_strip_prefix")]
    strip_prefix: bool,
}

fn default_strip_prefix() -> bool {
    true
}

/// Declarative line-prefix outline rules for `editor.outline/v1`.
pub struct OutlineRules(Vec<OutlineRule>);

impl OutlineRules {
    pub const MAX_BYTES: usize = 8192;

    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > Self::MAX_BYTES {
            return Err(Error::Budget("outline rule bytes"));
        }
        let mut rules: Vec<OutlineRule> =
            serde_json::from_slice(bytes).map_err(|err| Error::Resource(err.to_string()))?;
        if rules.is_empty() {
            return Err(Error::Resource("empty outline rules".into()));
        }
        if rules.len() > MAX_OUTLINE_RULES {
            return Err(Error::Budget("outline rules"));
        }
        for rule in &rules {
            if rule.prefix.is_empty() || rule.prefix.len() > 32 || !(1..=6).contains(&rule.level) {
                return Err(Error::Resource("invalid outline rule".into()));
            }
        }
        rules.sort_by(|a, b| b.prefix.len().cmp(&a.prefix.len()));
        Ok(Self(rules))
    }

    pub fn outline(&self, text: &str) -> Result<Vec<OutlineItem>, Error> {
        if text.len() > MAX_DOCUMENT_BYTES {
            return Err(Error::Budget("document bytes"));
        }
        let mut items = Vec::new();
        let mut offset = 0usize;
        for segment in text.split_inclusive('\n') {
            let line = segment.strip_suffix('\n').unwrap_or(segment);
            let line = line.strip_suffix('\r').unwrap_or(line);
            let line_start = offset;
            let line_end = offset + line.len();
            offset += segment.len();

            if let Some(rule) = self.0.iter().find(|r| line.starts_with(&r.prefix)) {
                let raw_title = if rule.strip_prefix {
                    &line[rule.prefix.len()..]
                } else {
                    line
                };
                let title = raw_title.trim();
                if title.is_empty() {
                    continue;
                }
                if title.len() > MAX_OUTLINE_TITLE_BYTES {
                    return Err(Error::Budget("outline title"));
                }
                if items.len() >= MAX_OUTLINE_ITEMS {
                    return Err(Error::Budget("outline items"));
                }
                items.push(OutlineItem {
                    title: title.to_string(),
                    level: rule.level,
                    start: line_start,
                    end: line_end,
                });
            }
        }
        validate_outline(text, &items)?;
        Ok(items)
    }
}

/// An admitted outline implementation owned by a host worker or service.
pub struct OutlineProvider(OutlineRules);

impl OutlineProvider {
    pub fn prepare(payload: Payload, bytes: &[u8]) -> Result<Self, Error> {
        match payload {
            Payload::Resource => Ok(Self(OutlineRules::parse(bytes)?)),
            _ => Err(Error::Compatibility(
                "editor.outline/v1 supports resource payload".into(),
            )),
        }
    }

    pub fn outline(&self, text: &str) -> Result<Vec<OutlineItem>, Error> {
        self.0.outline(text)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtensionPointDescriptor {
    pub id: String,
    pub host_id: String,
    pub allowed_payloads: Vec<Payload>,
}

/// Explicit per-host extension-point descriptor registry.
#[derive(Clone, Debug, Default)]
pub struct ExtensionRegistry {
    points: BTreeMap<String, ExtensionPointDescriptor>,
}

impl ExtensionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn autoedit_default() -> Self {
        let mut reg = Self::new();
        let _ = reg.register(ExtensionPointDescriptor {
            id: SYNTAX_POINT.into(),
            host_id: "autoedit".into(),
            allowed_payloads: vec![
                Payload::Resource,
                Payload::Source,
                Payload::Abc,
                Payload::TreesitterQuery,
            ],
        });
        let _ = reg.register(ExtensionPointDescriptor {
            id: OUTLINE_POINT.into(),
            host_id: "autoedit".into(),
            allowed_payloads: vec![Payload::Resource],
        });
        for point in [
            COMMAND_POINT,
            DIAGNOSTICS_POINT,
            ACTION_POINT,
            UI_PANEL_POINT,
            UI_STATUS_POINT,
            UI_SETTINGS_POINT,
            UI_EDITOR_TAB_POINT,
            LANG_INTELLIGENCE_POINT,
        ] {
            let _ = reg.register(ExtensionPointDescriptor {
                id: point.into(),
                host_id: "autoedit".into(),
                allowed_payloads: vec![Payload::Resource, Payload::Source, Payload::Abc],
            });
        }
        let _ = reg.register(ExtensionPointDescriptor {
            id: LANG_LSP_POINT.into(),
            host_id: "autoedit".into(),
            allowed_payloads: vec![Payload::Resource],
        });
        let _ = reg.register(ExtensionPointDescriptor {
            id: PROCESS_TASK_POINT.into(),
            host_id: "autoedit".into(),
            allowed_payloads: vec![Payload::Resource],
        });
        let _ = reg.register(ExtensionPointDescriptor {
            id: DIFF_FILTER_POINT.into(),
            host_id: "autoedit".into(),
            allowed_payloads: vec![Payload::Resource, Payload::Source, Payload::Abc],
        });
        let _ = reg.register(ExtensionPointDescriptor {
            id: DIFF_PROVIDER_POINT.into(),
            host_id: "autoedit".into(),
            allowed_payloads: vec![Payload::Source, Payload::Abc],
        });
        for point in [
            crate::editor_view::SYNTAX_V2_POINT,
            crate::editor_view::FOLDING_POINT,
            crate::editor_view::DECORATION_POINT,
        ] {
            let _ = reg.register(ExtensionPointDescriptor {
                id: point.into(),
                host_id: "autoedit".into(),
                allowed_payloads: vec![Payload::Resource, Payload::Source, Payload::Abc],
            });
        }
        let _ = reg.register(ExtensionPointDescriptor {
            id: crate::parser_point::EDITOR_PARSER_POINT.into(),
            host_id: "autoedit".into(),
            allowed_payloads: vec![Payload::Resource],
        });
        reg
    }

    pub fn autoscape_default() -> Self {
        let mut reg = Self::new();
        for point in [
            COMMAND_POINT,
            UI_PANEL_POINT,
            UI_STATUS_POINT,
            UI_SETTINGS_POINT,
            UI_EDITOR_TAB_POINT,
        ] {
            let _ = reg.register(ExtensionPointDescriptor {
                id: point.into(),
                host_id: "autoscape".into(),
                allowed_payloads: vec![Payload::Resource, Payload::Source, Payload::Abc],
            });
        }
        let _ = reg.register(ExtensionPointDescriptor {
            id: crate::parser_point::EDITOR_PARSER_POINT.into(),
            host_id: "autoscape".into(),
            allowed_payloads: vec![Payload::Resource],
        });
        reg
    }

    pub fn autodown_default() -> Self {
        let mut reg = Self::new();
        let _ = reg.register(ExtensionPointDescriptor {
            id: OUTLINE_POINT.into(),
            host_id: "autodown".into(),
            allowed_payloads: vec![Payload::Resource],
        });
        for point in [
            crate::editor_view::SYNTAX_V2_POINT,
            crate::editor_view::FOLDING_POINT,
        ] {
            let _ = reg.register(ExtensionPointDescriptor {
                id: point.into(),
                host_id: "autodown".into(),
                allowed_payloads: vec![Payload::Resource, Payload::Source, Payload::Abc],
            });
        }
        let _ = reg.register(ExtensionPointDescriptor {
            id: crate::parser_point::EDITOR_PARSER_POINT.into(),
            host_id: "autodown".into(),
            allowed_payloads: vec![Payload::Resource],
        });
        reg
    }

    pub fn register(&mut self, descriptor: ExtensionPointDescriptor) -> Result<(), Error> {
        let valid_point = descriptor
            .id
            .split_once("/v")
            .is_some_and(|(ns, ver)| !ns.is_empty() && !ver.is_empty() && ver.bytes().all(|b| b.is_ascii_digit()));
        if !valid_point || descriptor.host_id.is_empty() {
            return Err(Error::Manifest("invalid extension point descriptor".into()));
        }
        if self.points.contains_key(&descriptor.id) {
            return Err(Error::Conflict(format!(
                "duplicate extension point {}",
                descriptor.id
            )));
        }
        self.points.insert(descriptor.id.clone(), descriptor);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&ExtensionPointDescriptor> {
        self.points.get(id)
    }

    pub fn verify_package(&self, host_id: &str, package: &Package) -> Result<(), Error> {
        if let Some(target_host) = package.host() {
            if target_host != host_id {
                return Err(Error::Compatibility(format!(
                    "package targets host {target_host}, not {host_id}"
                )));
            }
        }
        for contrib in package.contributions() {
            let Some(desc) = self.points.get(&contrib.point) else {
                return Err(Error::Compatibility(format!(
                    "unregistered extension point {}",
                    contrib.point
                )));
            };
            if desc.host_id != host_id {
                return Err(Error::Compatibility(format!(
                    "extension point {} belongs to host {}, not {}",
                    contrib.point, desc.host_id, host_id
                )));
            }
            if !desc.allowed_payloads.contains(&contrib.payload) {
                return Err(Error::Compatibility(format!(
                    "payload {:?} not allowed for {}",
                    contrib.payload, contrib.point
                )));
            }
            crate::diff::validate_diff_permissions(
                &contrib.point,
                contrib.payload,
                package.permissions(),
            )?;
            crate::editor_tab::validate_editor_tab_permissions(
                &contrib.point,
                contrib.payload,
                package.permissions(),
            )?;
            crate::task::validate_process_task_permissions(
                &contrib.point,
                contrib.payload,
                package.permissions(),
            )?;
            crate::editor_view::validate_editor_view_permissions(
                &contrib.point,
                contrib.payload,
                package.permissions(),
            )?;
            crate::preview::validate_preview_permissions(
                &contrib.point,
                contrib.payload,
                package.permissions(),
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
