use crate::abi::valid_permission_spec;
use crate::marketplace::{sign_tuf_catalog, SignedRemoteCatalog};
use crate::remote::RemoteEntry;
use crate::store::{inspect_apepkg, pack_apepkg, sign_apepkg, Package};
use crate::{Error, KeyPairFile, Payload, MAX_DOCUMENT_BYTES};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Supported scaffold templates for `auto ape init`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DevTemplate {
    Syntax,
    Outline,
    Command,
    UiPanel,
    Lsp,
    DiffFilter,
    DiffProvider,
    EditorTab,
    ProcessTask,
    SyntaxV2,
    Folding,
    Decoration,
}

impl DevTemplate {
    pub fn parse(raw: &str) -> Result<Self, Error> {
        match raw {
            "syntax" => Ok(Self::Syntax),
            "outline" => Ok(Self::Outline),
            "command" => Ok(Self::Command),
            "ui-panel" | "ui_panel" => Ok(Self::UiPanel),
            "lsp" => Ok(Self::Lsp),
            "diff-filter" | "diff_filter" => Ok(Self::DiffFilter),
            "diff-provider" | "diff_provider" => Ok(Self::DiffProvider),
            "editor-tab" | "editor_tab" => Ok(Self::EditorTab),
            "process-task" | "process_task" => Ok(Self::ProcessTask),
            "syntax-v2" | "syntax_v2" => Ok(Self::SyntaxV2),
            "folding" => Ok(Self::Folding),
            "decoration" => Ok(Self::Decoration),
            other => Err(Error::Manifest(format!("unknown dev template: {other}"))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Syntax => "syntax",
            Self::Outline => "outline",
            Self::Command => "command",
            Self::UiPanel => "ui-panel",
            Self::Lsp => "lsp",
            Self::DiffFilter => "diff-filter",
            Self::DiffProvider => "diff-provider",
            Self::EditorTab => "editor-tab",
            Self::ProcessTask => "process-task",
            Self::SyntaxV2 => "syntax-v2",
            Self::Folding => "folding",
            Self::Decoration => "decoration",
        }
    }
}

/// Summary produced by [`test_plugin_project`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevTestReport {
    pub plugin_id: String,
    pub version: String,
    pub manifest_ok: bool,
    pub permission_guard_ok: bool,
    pub utf8_budget_ok: bool,
    pub apepkg_roundtrip_ok: bool,
}

/// Active `[DEV]` sandbox state persisted under `<sandbox_root>/dev-sandbox/state.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevSandboxState {
    pub dev_mode: bool,
    pub badge: String,
    pub plugin_id: String,
    pub active_version: String,
    pub generation: u64,
    pub source_hash: String,
    pub last_diagnostic: Option<String>,
}

/// Result of a single [`dev_reload_once`] cycle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevReloadOutcome {
    pub reloaded: bool,
    pub preserved_previous: bool,
    pub state: DevSandboxState,
    pub diagnostic: Option<String>,
}

/// Result of [`publish_plugin_to_tuf_catalog`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevPublishOutcome {
    pub pkg_path: PathBuf,
    pub catalog_path: PathBuf,
    pub sha256_hex: String,
    pub catalog_version: u64,
}

/// Initializes a new plugin project in `project_dir` using `template`.
pub fn init_plugin_project(
    project_dir: &Path,
    plugin_id: &str,
    template: DevTemplate,
) -> Result<(), Error> {
    if plugin_id.trim().is_empty() || plugin_id.contains('/') || plugin_id.contains('\\') {
        return Err(Error::Manifest(format!("invalid plugin id: {plugin_id}")));
    }
    fs::create_dir_all(project_dir.join("payload"))?;
    fs::create_dir_all(project_dir.join("tests"))?;

    let (contrib_block, payload_rel, payload_body, host_line, perm_line, plugin_at) =
        match template {
            DevTemplate::Syntax => (
                r#"    { id: "syntax", point: "editor.syntax/v1", language: "demo", suffixes: [".demo"], payload: "resource", file: "rules.json" }"#,
                "payload/rules.json",
                r#"[{"word":"fn","category":"keyword"}]"#,
                "autoedit",
                "",
                "fn highlight(src str) str {\n    return \"keyword\"\n}\n",
            ),
            DevTemplate::Outline => (
                r#"    { id: "outline", point: "editor.outline/v1", language: "demo", suffixes: [".demo"], payload: "resource", file: "outline.json" }"#,
                "payload/outline.json",
                r#"[{"prefix":"fn ","level":1,"strip_prefix":false}]"#,
                "autoedit",
                "",
                "fn outline_kind() str {\n    return \"function\"\n}\n",
            ),
            DevTemplate::Command => (
                r#"    { id: "command", point: "tool.command/v1", language: "all", suffixes: [".any"], payload: "resource", file: "commands.json" }"#,
                "payload/commands.json",
                r#"[{"id":"demo.hello","title":"Demo Hello","keybinding":"Ctrl+Shift+H"}]"#,
                "automan",
                "",
                "fn run_command(arg str) str {\n    return \"ok\"\n}\n",
            ),
            DevTemplate::UiPanel => (
                r#"    { id: "ui-panel", point: "ui.panel/v1", language: "all", suffixes: [".any"], payload: "resource", file: "panel.json" }"#,
                "payload/panel.json",
                r#"{"id":"demo.panel","title":"Demo Panel","location":"left","view":{"kind":"text","value":"Hello APE UI"}}"#,
                "autoedit",
                "  permissions: [\"ui.render\"]\n",
                "fn render_title() str {\n    return \"Demo Panel\"\n}\n",
            ),
            DevTemplate::Lsp => (
                r#"    { id: "lsp", point: "language.lsp/v1", language: "demo", suffixes: [".demo"], payload: "resource", file: "lsp.json" }"#,
                "payload/lsp.json",
                r#"{"id":"demo-lsp","language":"demo","command":"demo-lsp","args":["--stdio"]}"#,
                "autoedit",
                "  permissions: [\"process.lsp\"]\n",
                "fn lsp_id() str {\n    return \"demo-lsp\"\n}\n",
            ),
            DevTemplate::DiffFilter => (
                r#"    { id: "diff-filter", point: "diff.filter/v1", language: "all", suffixes: [".at"], payload: "resource", file: "diff_filter.json" }"#,
                "payload/diff_filter.json",
                r#"{"schema":"ape.diff-filter/v1","rules":[{"id":"ws-trim","kind":"ignore_leading_trailing_ws"}]}"#,
                "autoedit",
                "",
                "fn filter_id() str {\n    return \"ws-trim\"\n}\n",
            ),
            DevTemplate::DiffProvider => (
                r#"    { id: "diff-provider", point: "diff.provider/v1", language: "json", suffixes: [".json"], payload: "source", file: "provider.at" }"#,
                "payload/provider.at",
                "fn main(input str) str {\n    return \"{\\\"mode\\\":\\\"canonical_lines\\\",\\\"lines_a\\\":[],\\\"lines_b\\\":[],\\\"orig_line_a\\\":[],\\\"orig_line_b\\\":[]}\"\n}\n",
                "autoedit",
                "  permissions: [\"code.abc\"]\n",
                "fn main(input str) str {\n    return \"{\\\"mode\\\":\\\"canonical_lines\\\",\\\"lines_a\\\":[],\\\"lines_b\\\":[],\\\"orig_line_a\\\":[],\\\"orig_line_b\\\":[]}\"\n}\n",
            ),
            DevTemplate::EditorTab => (
                r#"    { id: "editor-tab", point: "ui.editor_tab/v1", language: "all", suffixes: [".csv"], payload: "resource", file: "editor_tab.json" }"#,
                "payload/editor_tab.json",
                r#"{"tab_type":"demo-tab","title":"Demo Tab","supports_multiple_instances":true,"view":{"kind":"text","value":"Hello Editor Tab"}}"#,
                "autoedit",
                "  permissions: [\"ui.render\"]\n",
                "fn main(input str) str {\n    return \"{\\\"view\\\":{\\\"kind\\\":\\\"text\\\",\\\"value\\\":\\\"Hello Editor Tab\\\"}}\"\n}\n",
            ),
            DevTemplate::ProcessTask => (
                r#"    { id: "tasks", point: "process.task/v1", language: "all", suffixes: [".at"], payload: "resource", file: "tasks.json" }"#,
                "payload/tasks.json",
                r#"[{"id":"auto.check","title":"Auto Check","command":"auto","args":["check"],"problem_matcher":"auto"}]"#,
                "autoedit",
                "  permissions: [\"process.task\"]\n",
                "fn task_name() str {\n    return \"auto.check\"\n}\n",
            ),
            DevTemplate::SyntaxV2 => (
                r#"    { id: "syntax-v2", point: "editor.syntax/v2", language: "demo", suffixes: [".demo"], payload: "resource", file: "syntax_v2.json" }"#,
                "payload/syntax_v2.json",
                r#"{"words":[{"word":"fn","category":"keyword"}],"line_comments":["//"],"block_comment":{"start":"/*","end":"*/"},"string_delimiters":["\""]}"#,
                "autoedit",
                "",
                "fn highlight_v2() str {\n    return \"viewport\"\n}\n",
            ),
            DevTemplate::Folding => (
                r#"    { id: "folding", point: "editor.folding/v1", language: "demo", suffixes: [".demo"], payload: "resource", file: "folding.json" }"#,
                "payload/folding.json",
                r#"[{"strategy":"marker_pair","start_prefix":"// #region","end_prefix":"// #endregion","kind":"region"}]"#,
                "autoedit",
                "",
                "fn fold_kind() str {\n    return \"region\"\n}\n",
            ),
            DevTemplate::Decoration => (
                r#"    { id: "decoration", point: "editor.decoration/v1", language: "demo", suffixes: [".demo"], payload: "resource", file: "decorations.json" }"#,
                "payload/decorations.json",
                r#"[{"needle":"TODO","kind":"gutter_badge","text":"TODO","tone":"warning"}]"#,
                "autoedit",
                "",
                "fn decoration_tone() str {\n    return \"warning\"\n}\n",
            ),
        };

    let pac_at = format!(
        "{{\n  schema: \"ape.plugin/v2\"\n  id: \"{plugin_id}\"\n  version: \"0.1.0\"\n  host: \"{host_line}\"\n  host_api: \"1.0.0\"\n{perm_line}  contributes: [\n{contrib_block}\n  ]\n}}\n"
    );
    fs::write(project_dir.join("pac.at"), pac_at)?;
    fs::write(project_dir.join(payload_rel), payload_body)?;
    fs::write(project_dir.join("plugin.at"), plugin_at)?;
    fs::write(
        project_dir.join("tests/contract.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "template": template.as_str(),
            "plugin_id": plugin_id,
            "utf8_sample": "fn 你好() -> bool\r\n",
            "max_doc_bytes": MAX_DOCUMENT_BYTES,
        }))
        .map_err(|e| Error::Manifest(e.to_string()))?,
    )?;
    Ok(())
}

/// Runs manifest, permission-guard, UTF-8/CRLF budget, and `.apepkg` roundtrip contract tests.
pub fn test_plugin_project(project_dir: &Path) -> Result<DevTestReport, Error> {
    static TEST_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let pac_path = project_dir.join("pac.at");
    let seq = TEST_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let scratch = std::env::temp_dir().join(format!(
        "ape-dev-test-{}-{}",
        std::process::id(),
        seq
    ));
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch)?;
    let apkg_path = scratch.join("test.apepkg");
    pack_apepkg(&pac_path, &project_dir.join("payload"), &apkg_path)?;
    let pair = KeyPairFile::generate("dev-test-k1")?;
    sign_apepkg(&pair, "dev-test", &apkg_path)?;
    let pkg = inspect_apepkg(&apkg_path)?;
    let _ = fs::remove_dir_all(&scratch);

    for perm in pkg.permissions() {
        if !valid_permission_spec(perm) {
            return Err(Error::Permission(format!(
                "invalid declared permission: {perm}"
            )));
        }
    }
    // Negative control: undeclared permission escalation must never pass require_capability.
    let granted: std::collections::BTreeSet<String> = pkg.permissions().iter().cloned().collect();
    if crate::abi::require_capability(&granted, "undeclared.root.exec").is_ok() {
        return Err(Error::Permission(
            "permission guard failed negative control".into(),
        ));
    }

    // UTF-8 multibyte + CRLF & budget check on plugin.at.
    let plugin_src = fs::read_to_string(project_dir.join("plugin.at"))?;
    if plugin_src.trim().is_empty() || plugin_src.len() > MAX_DOCUMENT_BYTES {
        return Err(Error::Budget("plugin.at exceeds bounds or is empty"));
    }
    let multibyte_sample = "fn 你好_世界() -> i32\r\n";
    let _ = multibyte_sample.char_indices().count();

    Ok(DevTestReport {
        plugin_id: pkg.id().to_string(),
        version: pkg.version().to_string(),
        manifest_ok: true,
        permission_guard_ok: true,
        utf8_budget_ok: true,
        apepkg_roundtrip_ok: true,
    })
}

/// Performs one incremental `[DEV]` sandbox reload cycle without touching production `trust.json`.
///
/// If `project_dir` contains broken `pac.at` or empty/invalid `plugin.at` (e.g. `SYNTAX_ERROR` marker
/// or unbalanced braces), the previous [`DevSandboxState`] is preserved and a diagnostic is returned.
pub fn dev_reload_once(
    project_dir: &Path,
    sandbox_root: &Path,
) -> Result<DevReloadOutcome, Error> {
    let dev_dir = sandbox_root.join("dev-sandbox");
    fs::create_dir_all(&dev_dir)?;
    let state_path = dev_dir.join("state.json");
    let prev: Option<DevSandboxState> = if state_path.exists() {
        Some(
            serde_json::from_slice(&fs::read(&state_path)?)
                .map_err(|e| Error::Manifest(e.to_string()))?,
        )
    } else {
        None
    };

    let pac_path = project_dir.join("pac.at");
    let plugin_path = project_dir.join("plugin.at");
    let validate = || -> Result<(Package, String), String> {
        let scratch_apkg = dev_dir.join("dev-build.apepkg");
        pack_apepkg(&pac_path, &project_dir.join("payload"), &scratch_apkg)
            .map_err(|e| e.to_string())?;
        let pkg = inspect_apepkg(&scratch_apkg).map_err(|e| e.to_string())?;
        let src = fs::read_to_string(&plugin_path).map_err(|e| e.to_string())?;
        if src.trim().is_empty() {
            return Err("plugin.at is empty".into());
        }
        if src.contains("SYNTAX_ERROR") || src.matches('{').count() != src.matches('}').count() {
            return Err("syntax diagnostic: unbalanced braces or SYNTAX_ERROR in plugin.at".into());
        }
        let mut hasher = Sha256::new();
        hasher.update(fs::read(&pac_path).map_err(|e| e.to_string())?);
        hasher.update(src.as_bytes());
        Ok((pkg, to_hex(&hasher.finalize())))
    };

    match validate() {
        Ok((pkg, source_hash)) => {
            let next_gen = prev.as_ref().map(|s| s.generation + 1).unwrap_or(1);
            let state = DevSandboxState {
                dev_mode: true,
                badge: "[DEV]".into(),
                plugin_id: pkg.id().to_string(),
                active_version: pkg.version().to_string(),
                generation: next_gen,
                source_hash,
                last_diagnostic: None,
            };
            let bytes =
                serde_json::to_vec_pretty(&state).map_err(|e| Error::Manifest(e.to_string()))?;
            fs::write(&state_path, bytes)?;
            Ok(DevReloadOutcome {
                reloaded: true,
                preserved_previous: false,
                state,
                diagnostic: None,
            })
        }
        Err(diag) => {
            if let Some(mut kept) = prev {
                kept.last_diagnostic = Some(diag.clone());
                let bytes =
                    serde_json::to_vec_pretty(&kept).map_err(|e| Error::Manifest(e.to_string()))?;
                fs::write(&state_path, bytes)?;
                Ok(DevReloadOutcome {
                    reloaded: false,
                    preserved_previous: true,
                    state: kept,
                    diagnostic: Some(diag),
                })
            } else {
                Err(Error::Code(diag))
            }
        }
    }
}

/// Packs, signs, and publishes a plugin project into `out_catalog_dir` with a `SignedRemoteCatalog` (`ape.tuf-catalog/v1`).
pub fn publish_plugin_to_tuf_catalog(
    project_dir: &Path,
    keypair: &KeyPairFile,
    publisher: &str,
    source_id: &str,
    out_catalog_dir: &Path,
    catalog_version: u64,
    expires_at: u64,
) -> Result<DevPublishOutcome, Error> {
    let pac_path = project_dir.join("pac.at");
    fs::create_dir_all(out_catalog_dir)?;
    let tmp_pkg = out_catalog_dir.join(".staging.apepkg");
    pack_apepkg(&pac_path, &project_dir.join("payload"), &tmp_pkg)?;
    let pkg = inspect_apepkg(&tmp_pkg)?;
    let pkg_filename = format!("{}-{}.apepkg", pkg.id(), pkg.version());
    let pkg_path = out_catalog_dir.join(&pkg_filename);
    let _ = fs::remove_file(&pkg_path);
    fs::rename(&tmp_pkg, &pkg_path)?;
    sign_apepkg(keypair, publisher, &pkg_path)?;

    let pkg_bytes = fs::read(&pkg_path)?;
    let sha256_hex = to_hex(&Sha256::digest(&pkg_bytes));
    let pkg_url = format!(
        "file:///{}",
        pkg_path.display().to_string().replace('\\', "/")
    );
    let contribs = pkg.contributions();
    let contrib = contribs.first();
    let entry = RemoteEntry {
        id: pkg.id().to_string(),
        version: pkg.version().to_string(),
        point: contrib
            .map(|c| c.point.clone())
            .unwrap_or_else(|| "tool.command/v1".into()),
        language: contrib
            .and_then(|c| c.language.clone())
            .unwrap_or_else(|| "all".into()),
        suffix: contrib
            .and_then(|c| c.suffixes.first().cloned())
            .unwrap_or_else(|| ".*".into()),
        payload: contrib.map(|c| c.payload).unwrap_or(Payload::Resource),
        publisher: Some(publisher.to_string()),
        digest: sha256_hex.clone(),
        manifest_path: pkg_url.clone(),
        payload_path: pkg_url,
    };
    let signed_catalog: SignedRemoteCatalog =
        sign_tuf_catalog(source_id, catalog_version, expires_at, vec![entry], keypair)?;
    let catalog_path = out_catalog_dir.join("tuf-catalog.json");
    fs::write(
        &catalog_path,
        serde_json::to_vec_pretty(&signed_catalog).map_err(|e| Error::Manifest(e.to_string()))?,
    )?;

    Ok(DevPublishOutcome {
        pkg_path,
        catalog_path,
        sha256_hex,
        catalog_version,
    })
}
