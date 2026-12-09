use crate::Error;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

pub const COMMAND_POINT: &str = "editor.command/v1";
pub const DIAGNOSTICS_POINT: &str = "editor.diagnostics/v1";
pub const ACTION_POINT: &str = "editor.action/v1";

pub const CAP_EDITOR_READ: &str = "editor.read";
pub const CAP_EDITOR_EDIT: &str = "editor.edit";
pub const CAP_STORAGE_PLUGIN: &str = "storage.plugin";
pub const CAP_FS_WORKSPACE_READ: &str = "fs.workspace.read";
pub const CAP_NET_HTTP_PREFIX: &str = "net.http:";

pub const MAX_COMMANDS: usize = 64;
pub const MAX_DIAGNOSTICS: usize = 256;
pub const MAX_DIAGNOSTIC_MESSAGE_BYTES: usize = 512;
pub const MAX_TEXT_EDITS: usize = 256;
pub const MAX_PLUGIN_STORAGE_BYTES: usize = 64 * 1024;
pub const MAX_WORKSPACE_READ_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CommandDescriptor {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keybinding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
}

pub fn validate_command_descriptor(cmd: &CommandDescriptor) -> Result<(), Error> {
    if cmd.id.is_empty()
        || cmd.id.len() > 96
        || !cmd
            .id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
    {
        return Err(Error::Manifest(format!("invalid command id {}", cmd.id)));
    }
    if cmd.title.trim().is_empty() || cmd.title.len() > 128 {
        return Err(Error::Manifest(format!("invalid command title for {}", cmd.id)));
    }
    if let Some(kb) = &cmd.keybinding {
        if kb.trim().is_empty() || kb.len() > 48 {
            return Err(Error::Manifest(format!("invalid keybinding for {}", cmd.id)));
        }
    }
    if let Some(when) = &cmd.when {
        if when.trim().is_empty() || when.len() > 128 {
            return Err(Error::Manifest(format!("invalid when clause for {}", cmd.id)));
        }
    }
    Ok(())
}

pub fn validate_commands(commands: &[CommandDescriptor]) -> Result<(), Error> {
    if commands.len() > MAX_COMMANDS {
        return Err(Error::Budget("commands"));
    }
    let mut seen = BTreeSet::new();
    for cmd in commands {
        validate_command_descriptor(cmd)?;
        if !seen.insert(cmd.id.as_str()) {
            return Err(Error::Manifest(format!("duplicate command id {}", cmd.id)));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Info,
    Hint,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DiagnosticItem {
    pub start: usize,
    pub end: usize,
    pub severity: DiagnosticSeverity,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    pub message: String,
}

pub fn validate_diagnostics(text: &str, items: &[DiagnosticItem]) -> Result<(), Error> {
    if items.len() > MAX_DIAGNOSTICS {
        return Err(Error::Budget("diagnostics"));
    }
    for item in items {
        if item.start > item.end
            || item.end > text.len()
            || !text.is_char_boundary(item.start)
            || !text.is_char_boundary(item.end)
        {
            return Err(Error::Result);
        }
        if item.message.trim().is_empty() || item.message.len() > MAX_DIAGNOSTIC_MESSAGE_BYTES {
            return Err(Error::Result);
        }
        if let Some(code) = &item.code {
            if code.is_empty() || code.len() > 48 {
                return Err(Error::Result);
            }
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TextEdit {
    pub start: usize,
    pub end: usize,
    pub new_text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ActionEditBatch {
    pub base_revision: u64,
    pub edits: Vec<TextEdit>,
}

pub fn validate_action_edits(
    text: &str,
    current_revision: u64,
    batch: &ActionEditBatch,
) -> Result<(), Error> {
    if batch.base_revision != current_revision {
        return Err(Error::Conflict(format!(
            "stale base_revision {} != current {}",
            batch.base_revision, current_revision
        )));
    }
    if batch.edits.len() > MAX_TEXT_EDITS {
        return Err(Error::Budget("text edits"));
    }
    let mut prev_end = 0usize;
    for (idx, edit) in batch.edits.iter().enumerate() {
        if edit.start > edit.end
            || edit.end > text.len()
            || !text.is_char_boundary(edit.start)
            || !text.is_char_boundary(edit.end)
        {
            return Err(Error::Result);
        }
        if idx > 0 && edit.start < prev_end {
            return Err(Error::Result);
        }
        prev_end = edit.end;
    }
    Ok(())
}

pub fn apply_action_edits(
    text: &str,
    current_revision: u64,
    batch: &ActionEditBatch,
) -> Result<String, Error> {
    validate_action_edits(text, current_revision, batch)?;
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    for edit in &batch.edits {
        out.push_str(&text[cursor..edit.start]);
        out.push_str(&edit.new_text);
        cursor = edit.end;
    }
    out.push_str(&text[cursor..]);
    Ok(out)
}

pub fn valid_permission_spec(perm: &str) -> bool {
    if let Some(origin) = perm.strip_prefix(CAP_NET_HTTP_PREFIX) {
        return valid_http_origin_prefix(origin);
    }
    !perm.is_empty()
        && perm.len() <= 64
        && perm
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

fn valid_http_origin_prefix(origin: &str) -> bool {
    if origin.len() > 160 || origin.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace()) {
        return false;
    }
    let rest = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"));
    let Some(host_and_path) = rest else {
        return false;
    };
    let host = host_and_path.split('/').next().unwrap_or("");
    !host.is_empty() && !host.contains('@')
}

pub fn require_capability(granted: &BTreeSet<String>, cap: &str) -> Result<(), Error> {
    if granted.contains(cap) {
        return Ok(());
    }
    Err(Error::Permission(format!("missing capability {cap}")))
}

pub fn require_http_capability(granted: &BTreeSet<String>, url: &str) -> Result<(), Error> {
    if !valid_http_origin_prefix(url) {
        return Err(Error::Permission(format!("invalid http url {url}")));
    }
    let allowed = granted.iter().any(|perm| {
        let Some(prefix) = perm.strip_prefix(CAP_NET_HTTP_PREFIX) else {
            return false;
        };
        if !url.starts_with(prefix) {
            return false;
        }
        let remainder = &url[prefix.len()..];
        remainder.is_empty()
            || prefix.ends_with('/')
            || remainder.starts_with('/')
            || remainder.starts_with('?')
    });
    if allowed {
        Ok(())
    } else {
        Err(Error::Permission(format!("missing capability net.http:{url}")))
    }
}

pub fn resolve_workspace_read(
    granted: &BTreeSet<String>,
    workspace_root: &Path,
    rel_path: &str,
) -> Result<PathBuf, Error> {
    require_capability(granted, CAP_FS_WORKSPACE_READ)?;
    if rel_path.is_empty()
        || rel_path.starts_with('/')
        || rel_path.starts_with('\\')
        || rel_path.contains('\0')
        || rel_path.contains(':')
    {
        return Err(Error::Permission("workspace read path escapes root".into()));
    }
    let rel = Path::new(rel_path);
    if rel.is_absolute()
        || rel
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
    {
        return Err(Error::Permission("workspace read path escapes root".into()));
    }
    let canonical_root = workspace_root
        .canonicalize()
        .map_err(|err| Error::Io(err))?;
    let candidate = canonical_root.join(rel);
    if candidate.exists() {
        let canonical_target = candidate.canonicalize()?;
        if !canonical_target.starts_with(&canonical_root) {
            return Err(Error::Permission("workspace read symlink escapes root".into()));
        }
        return Ok(canonical_target);
    }
    Ok(candidate)
}

pub fn read_workspace_file_bounded(
    granted: &BTreeSet<String>,
    workspace_root: &Path,
    rel_path: &str,
) -> Result<Vec<u8>, Error> {
    let target = resolve_workspace_read(granted, workspace_root, rel_path)?;
    let meta = fs::metadata(&target)?;
    if meta.len() as usize > MAX_WORKSPACE_READ_BYTES {
        return Err(Error::Budget("workspace file"));
    }
    Ok(fs::read(target)?)
}

#[derive(Clone, Debug)]
pub struct PluginStorage {
    path: PathBuf,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StorageFile {
    schema: String,
    entries: BTreeMap<String, String>,
}

impl PluginStorage {
    pub(crate) fn open(
        host_dir: &Path,
        plugin_id: &str,
        granted: &BTreeSet<String>,
    ) -> Result<Self, Error> {
        require_capability(granted, CAP_STORAGE_PLUGIN)?;
        if plugin_id.is_empty()
            || plugin_id.len() > 64
            || !plugin_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        {
            return Err(Error::Manifest(format!("invalid plugin id {plugin_id}")));
        }
        let dir = host_dir.join("storage");
        fs::create_dir_all(&dir)?;
        Ok(Self {
            path: dir.join(format!("{plugin_id}.json")),
        })
    }

    fn load_entries(&self) -> Result<BTreeMap<String, String>, Error> {
        if !self.path.exists() {
            return Ok(BTreeMap::new());
        }
        let bytes = fs::read(&self.path)?;
        if bytes.len() > MAX_PLUGIN_STORAGE_BYTES {
            return Err(Error::Budget("plugin storage"));
        }
        let parsed: StorageFile =
            serde_json::from_slice(&bytes).map_err(|err| Error::Resource(err.to_string()))?;
        if parsed.schema != "ape.storage/v1" {
            return Err(Error::Compatibility(parsed.schema));
        }
        Ok(parsed.entries)
    }

    fn save_entries(&self, entries: &BTreeMap<String, String>) -> Result<(), Error> {
        let doc = StorageFile {
            schema: "ape.storage/v1".into(),
            entries: entries.clone(),
        };
        let bytes =
            serde_json::to_vec_pretty(&doc).map_err(|err| Error::Resource(err.to_string()))?;
        if bytes.len() > MAX_PLUGIN_STORAGE_BYTES {
            return Err(Error::Budget("plugin storage"));
        }
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, &bytes)?;
        if self.path.exists() {
            fs::remove_file(&self.path)?;
        }
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }

    pub fn get(&self, key: &str) -> Result<Option<String>, Error> {
        let entries = self.load_entries()?;
        Ok(entries.get(key).cloned())
    }

    pub fn set(&self, key: &str, value: &str) -> Result<(), Error> {
        if key.is_empty() || key.len() > 128 {
            return Err(Error::Resource("invalid storage key".into()));
        }
        let mut entries = self.load_entries()?;
        entries.insert(key.to_string(), value.to_string());
        self.save_entries(&entries)
    }

    pub fn remove(&self, key: &str) -> Result<bool, Error> {
        let mut entries = self.load_entries()?;
        let removed = entries.remove(key).is_some();
        if removed {
            self.save_entries(&entries)?;
        }
        Ok(removed)
    }

    pub fn list_keys(&self) -> Result<Vec<String>, Error> {
        let entries = self.load_entries()?;
        Ok(entries.keys().cloned().collect())
    }
}

// ── Document Lifecycle Event Hooks (PLAN-1296 Wave VI Base D) ───────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentEventKind {
    DidOpen,
    DidChange,
    DidSave,
    DidClose,
}

impl DocumentEventKind {
    pub fn parse(raw: &str) -> Result<Self, Error> {
        match raw {
            "did_open" | "open" => Ok(Self::DidOpen),
            "did_change" | "change" => Ok(Self::DidChange),
            "did_save" | "save" => Ok(Self::DidSave),
            "did_close" | "close" => Ok(Self::DidClose),
            other => Err(Error::Manifest(format!("unknown document event kind: {other}"))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::DidOpen => "did_open",
            Self::DidChange => "did_change",
            Self::DidSave => "did_save",
            Self::DidClose => "did_close",
        }
    }

    pub fn activation_prefix(self) -> &'static str {
        match self {
            Self::DidOpen => "on_did_open",
            Self::DidChange => "on_did_change",
            Self::DidSave => "on_did_save",
            Self::DidClose => "on_did_close",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct DocumentEvent {
    pub kind: DocumentEventKind,
    pub uri: String,
    pub language: String,
    pub suffix: String,
    pub revision: u64,
    pub text_bytes: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DocumentHookOutcome {
    pub dispatched_plugins: Vec<String>,
    pub stale_skipped: bool,
    pub debounced: bool,
}

pub struct DocumentEventDispatcher {
    change_debounce: std::time::Duration,
    last_revision: BTreeMap<String, u64>,
    last_change_at: BTreeMap<String, std::time::Instant>,
}

impl Default for DocumentEventDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl DocumentEventDispatcher {
    pub fn new() -> Self {
        Self::with_debounce(std::time::Duration::from_millis(150))
    }

    pub fn with_debounce(change_debounce: std::time::Duration) -> Self {
        Self {
            change_debounce,
            last_revision: BTreeMap::new(),
            last_change_at: BTreeMap::new(),
        }
    }

    pub fn dispatch(
        &mut self,
        catalog: &crate::store::Catalog,
        event: &DocumentEvent,
    ) -> DocumentHookOutcome {
        let now = std::time::Instant::now();
        match event.kind {
            DocumentEventKind::DidChange => {
                if self
                    .last_revision
                    .get(&event.uri)
                    .is_some_and(|&prev| event.revision <= prev)
                {
                    return DocumentHookOutcome {
                        dispatched_plugins: Vec::new(),
                        stale_skipped: true,
                        debounced: false,
                    };
                }
                if !self.change_debounce.is_zero()
                    && self
                        .last_change_at
                        .get(&event.uri)
                        .is_some_and(|prev| now.duration_since(*prev) < self.change_debounce)
                {
                    return DocumentHookOutcome {
                        dispatched_plugins: Vec::new(),
                        stale_skipped: false,
                        debounced: true,
                    };
                }
                self.last_revision.insert(event.uri.clone(), event.revision);
                self.last_change_at.insert(event.uri.clone(), now);
            }
            DocumentEventKind::DidOpen | DocumentEventKind::DidSave => {
                self.last_revision.insert(event.uri.clone(), event.revision);
            }
            DocumentEventKind::DidClose => {
                self.last_revision.remove(&event.uri);
                self.last_change_at.remove(&event.uri);
            }
        }
        let dispatched_plugins = catalog.matching_document_event(
            event.kind.activation_prefix(),
            &event.language,
            &event.suffix,
        );
        DocumentHookOutcome {
            dispatched_plugins,
            stale_skipped: false,
            debounced: false,
        }
    }
}
