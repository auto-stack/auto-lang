//! Shared source-owner validation for generated Rust consumers.
use auto_val::AutoResult;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Shared generation/source fingerprint, including an existing empty lock.
/// The API facade re-exports this one implementation; workspace/source rules
/// must not depend back on an HTTP/non-HTTP generation dispatcher.
pub fn fnv1a(bytes: &[u8]) -> u32 {
    let mut h: u32 = 0x811c9dc5;
    for b in bytes {
        h ^= *b as u32;
        h = h.wrapping_mul(0x01000193);
    }
    h
}

/// Resolve the installed SDK by filesystem identity, not the spelling supplied
/// by the caller. This also keeps case-sensitive filesystems distinct.
fn sdk_install_parent(producer_root: &Path) -> Option<PathBuf> {
    let actual = fs::canonicalize(producer_root).ok()?;
    let parent = actual.parent()?;
    let expected = fs::canonicalize(parent.join("sdk")).ok()?;
    (actual == expected).then(|| parent.to_path_buf())
}

/// Verify the actual crate files against a managed UI installation's
/// ownership and content receipt. This is consistency checking, not a signature.
fn installed_crate_source(
    producer_root: &Path,
    name: &str,
    copied_root: Option<&Path>,
    owner: &str,
) -> AutoResult<Option<PathBuf>> {
    use sha2::{Digest, Sha256};
    let Some(install) = sdk_install_parent(producer_root) else {
        return Ok(None);
    };
    let receipt = install.join("install-manifest.json");
    if !receipt.is_file() {
        return Ok(None);
    }
    let doc: serde_json::Value = serde_json::from_slice(&fs::read(&receipt)?)
        .map_err(|e| format!("delivery: producer 安装清单无效: {e}"))?;
    let source_rev = doc["sources"][owner].as_str().unwrap_or("");
    if doc["schema"] != "man-install/1"
        || !is_ui_sdk_profile(&doc["profile"])
        || doc["source_closure"]["sdk_layout"] != "combined-crates"
        || source_rev.len() != 40
        || !source_rev.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("delivery: producer 安装清单版本、profile 或 UI 来源无效".into());
    }
    let packages = doc["source_closure"]["packages"]
        .as_array()
        .ok_or("delivery: producer 安装清单缺 source_closure.packages")?;
    let owners: Vec<_> = packages.iter().filter(|p| p["name"] == name).collect();
    let expected_path = format!("crates/{name}");
    if owners.len() != 1
        || owners[0]["source_repo"] != owner
        || owners[0]["installed_path"] != expected_path
        || owners[0]["source_path"] != expected_path
    {
        return Err(format!("delivery: producer 安装 crate 源所有权无效: {name}").into());
    }
    let files = doc["files"]
        .as_object()
        .ok_or("delivery: producer 安装清单缺 files")?;
    let prefix = format!("sdk/crates/{name}/");
    let expected: std::collections::BTreeMap<_, _> = files
        .iter()
        .filter(|(path, _)| path.starts_with(&prefix))
        .collect();
    if expected.is_empty() {
        return Err(format!("delivery: producer 安装 crate 文件清单为空: {name}").into());
    }
    let root = producer_root.join("crates").join(name);
    let mut seen = std::collections::BTreeSet::new();
    fn visit(
        dir: &Path,
        rel: &str,
        prefix: &str,
        expected: &std::collections::BTreeMap<&String, &serde_json::Value>,
        seen: &mut std::collections::BTreeSet<String>,
    ) -> AutoResult<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let ty = entry.file_type()?;
            let name = entry.file_name().to_string_lossy().to_string();
            let path = entry.path();
            let child = if rel.is_empty() {
                name.clone()
            } else {
                format!("{rel}/{name}")
            };
            if ty.is_symlink() {
                return Err(
                    format!("delivery: producer 安装源包含链接: {}", path.display()).into(),
                );
            }
            if ty.is_dir() {
                if ["target", ".git", "node_modules"].contains(&name.as_str()) {
                    continue;
                }
                visit(&path, &child, prefix, expected, seen)?;
            } else if ty.is_file() {
                let key = format!("{prefix}{child}");
                let record = expected
                    .get(&key)
                    .ok_or_else(|| format!("delivery: producer 安装 crate 文件未登记: {key}"))?;
                let bytes = fs::read(&path)?;
                let hash = format!("{:x}", Sha256::digest(&bytes));
                if record["bytes"].as_u64() != Some(bytes.len() as u64)
                    || record["sha256"].as_str() != Some(hash.as_str())
                {
                    return Err(format!("delivery: producer 安装 crate 文件校验失败: {key}").into());
                }
                seen.insert(key);
            } else {
                return Err(format!(
                    "delivery: producer 安装 crate 源文件类型无效: {}",
                    path.display()
                )
                .into());
            }
        }
        Ok(())
    }
    // Validate the staged copy too: the source may change between the first
    // check and copying, so a preflight-only hash is not output provenance.
    visit(
        copied_root.unwrap_or(&root),
        "",
        &prefix,
        &expected,
        &mut seen,
    )?;
    if seen.len() != expected.len() {
        return Err(format!("delivery: producer 安装 crate 源缺少登记文件: {name}").into());
    }
    Ok(Some(root))
}

/// Verify UI source ownership and bytes against a managed installation.
pub fn installed_ui_source(
    producer_root: &Path,
    name: &str,
    copied_root: Option<&Path>,
) -> AutoResult<Option<PathBuf>> {
    installed_crate_source(producer_root, name, copied_root, "auto-ui")
}

/// The SDK adjacent to this executable remains a managed installation even
/// when its receipt is missing; explicit overrides cannot reclassify it as a
/// free-standing development source.
pub fn is_managed_sdk(producer_root: &Path) -> bool {
    let Some(parent) = sdk_install_parent(producer_root) else {
        return false;
    };
    if parent.join("install-manifest.json").exists()
        || parent
            .join(format!("auto-web{}", std::env::consts::EXE_SUFFIX))
            .is_file()
        || (parent
            .join(format!("auto{}", std::env::consts::EXE_SUFFIX))
            .is_file()
            && parent
                .join(format!("auto-ui-tool{}", std::env::consts::EXE_SUFFIX))
                .is_file())
    {
        return true;
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|p| p.join("sdk")))
        .and_then(|adjacent| {
            Some((
                fs::canonicalize(adjacent).ok()?,
                fs::canonicalize(producer_root).ok()?,
            ))
        })
        .is_some_and(|(adjacent, source)| adjacent == source)
}

fn is_ui_sdk_profile(profile: &serde_json::Value) -> bool {
    matches!(profile.as_str(), Some("full" | "ace-candidate"))
}

/// Frozen consistency receipt for one managed SDK. Hashes are integrity
/// checks against the local receipt; they are not signatures.
pub struct InstalledSdkReceipt {
    path: PathBuf,
    raw: Vec<u8>,
    doc: serde_json::Value,
}

impl InstalledSdkReceipt {
    pub fn open(producer_root: &Path) -> AutoResult<Option<Self>> {
        Self::open_for(producer_root, false)
    }

    /// Service producers can also use a Core or Web installation. UI
    /// producers require a complete renderer SDK.
    pub fn open_service(producer_root: &Path) -> AutoResult<Option<Self>> {
        Self::open_for(producer_root, true)
    }

    fn open_for(producer_root: &Path, service: bool) -> AutoResult<Option<Self>> {
        let Some(parent) = sdk_install_parent(producer_root) else {
            return Ok(None);
        };
        let path = parent.join("install-manifest.json");
        if !path.is_file() {
            return Ok(None);
        }
        let raw = fs::read(&path).map_err(|e| format!("producer 安装清单不可读: {e}"))?;
        let doc: serde_json::Value =
            serde_json::from_slice(&raw).map_err(|e| format!("producer 安装清单无效: {e}"))?;
        let rev = doc["sources"]["auto-lang"].as_str().unwrap_or("");
        let profile_valid = (doc["schema"] == "man-install/1"
            && (is_ui_sdk_profile(&doc["profile"]) || service && doc["profile"] == "core"))
            || service && doc["schema"] == "web-install/1" && doc["profile"] == "web";
        if !profile_valid
            || doc["source_closure"]["sdk_layout"] != "combined-crates"
            || rev.len() != 40
            || !rev.bytes().all(|b| b.is_ascii_hexdigit())
            || !doc["files"].is_object()
            || !doc["source_closure"]["packages"].is_array()
        {
            return Err("producer 安装 SDK 清单版本、来源或闭包无效".into());
        }
        Ok(Some(Self { path, raw, doc }))
    }

    /// Whether this installation carries the checked ACE SDK.
    pub fn is_ace_candidate(&self) -> bool {
        self.doc["profile"] == "ace-candidate"
    }

    /// Source identity from the exact receipt already validated for this run.
    pub fn source_revision(&self, owner: &str) -> Option<String> {
        self.doc["sources"][owner].as_str().map(str::to_owned)
    }

    pub fn verify_bytes(&self, rel: &str, bytes: &[u8]) -> AutoResult<()> {
        use sha2::{Digest, Sha256};
        let key = format!("sdk/{rel}");
        let record = &self.doc["files"][&key];
        let hash = format!("{:x}", Sha256::digest(bytes));
        if record["bytes"].as_u64() != Some(bytes.len() as u64)
            || record["sha256"].as_str() != Some(hash.as_str())
        {
            return Err(format!("producer 安装 SDK 文件未登记或校验失败: {key}").into());
        }
        Ok(())
    }

    pub fn require_package(&self, name: &str, owner: &str, rel: &str) -> AutoResult<()> {
        let matches: Vec<_> = self.doc["source_closure"]["packages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|package| package["name"] == name)
            .collect();
        if matches.len() != 1
            || matches[0]["source_repo"] != owner
            || matches[0]["source_path"] != rel
            || matches[0]["installed_path"] != rel
        {
            return Err(format!("producer 安装 SDK 包所有权无效: {rel}").into());
        }
        Ok(())
    }

    /// Check every recorded file and reject unrecorded files in the selected
    /// source or staged subtree, excluding build caches that are never copied.
    pub fn verify_tree(&self, rel: &str, root: &Path) -> AutoResult<()> {
        let prefix = if rel.is_empty() {
            "sdk/".to_owned()
        } else {
            format!("sdk/{rel}/")
        };
        let expected: std::collections::BTreeSet<String> = self.doc["files"]
            .as_object()
            .unwrap()
            .keys()
            .filter(|path| path.starts_with(&prefix))
            .cloned()
            .collect();
        if expected.is_empty() {
            return Err(format!("producer 安装 SDK 文件清单为空: {prefix}").into());
        }
        let mut seen = std::collections::BTreeSet::new();
        fn walk(
            receipt: &InstalledSdkReceipt,
            path: &Path,
            rel: &str,
            seen: &mut std::collections::BTreeSet<String>,
        ) -> AutoResult<()> {
            let entries = fs::read_dir(path)
                .map_err(|e| format!("producer 安装 SDK 目录缺失 {}: {e}", path.display()))?;
            for entry in entries {
                let entry = entry?;
                let ty = entry.file_type()?;
                let name = entry.file_name().to_string_lossy().to_string();
                let child = if rel.is_empty() {
                    name.clone()
                } else {
                    format!("{rel}/{name}")
                };
                if ty.is_symlink() {
                    return Err(
                        format!("producer 安装 SDK 含链接: {}", entry.path().display()).into(),
                    );
                }
                if ty.is_dir() {
                    if ["target", ".git", "node_modules"].contains(&name.as_str()) {
                        continue;
                    }
                    walk(receipt, &entry.path(), &child, seen)?;
                } else if ty.is_file() {
                    let bytes = fs::read(entry.path())?;
                    receipt.verify_bytes(&child, &bytes)?;
                    seen.insert(format!("sdk/{child}"));
                } else {
                    return Err(format!(
                        "producer 安装 SDK 文件类型无效: {}",
                        entry.path().display()
                    )
                    .into());
                }
            }
            Ok(())
        }
        walk(self, root, rel, &mut seen)?;
        if seen != expected {
            return Err(format!("producer 安装 SDK 文件缺失或额外: {prefix}").into());
        }
        Ok(())
    }

    pub fn ensure_unchanged(&self) -> AutoResult<()> {
        if fs::read(&self.path).ok().as_deref() != Some(self.raw.as_slice()) {
            return Err("producer 安装清单在生成期间发生变化".into());
        }
        Ok(())
    }
}

// Old SDKs had a standalone implementation. A producer that declares
// the split implementation must carry its source and ownership receipt.
pub(crate) fn native_std_package(crates: &Path) -> Option<&'static str> {
    const NAME: &str = "auto-native-std";
    let required = crates.join(NAME).exists() || ["a2r-std", "auto-host-runtime"].iter().any(|name| {
        fs::read_to_string(crates.join(name).join("Cargo.toml"))
            .ok()
            .and_then(|text| text.parse::<toml::Value>().ok())
            .is_some_and(|doc| doc.get("dependencies").and_then(|deps| deps.get(NAME)).is_some())
    });
    required.then_some(NAME)
}

/// A detected managed SDK is authoritative: validate its workspace manifest
/// and language packages against its receipt before generating any output.
pub fn validate_installed_language_source(producer_root: &Path) -> AutoResult<()> {
    let receipt = InstalledSdkReceipt::open(producer_root)?.ok_or("producer 安装 SDK 清单缺失")?;
    receipt.verify_tree("", producer_root)?;
    let language_crates = ["auto-host-runtime", "a2r-std", "auto-media-core"];
    let legacy = (!receipt.is_ace_candidate()).then_some("auto-lang");
    let native = native_std_package(&producer_root.join("crates"));
    for name in language_crates.into_iter().chain(native).chain(legacy) {
        let source = installed_crate_source(producer_root, name, None, "auto-lang")
            .map_err(|err| format!("producer 安装语言源校验失败 {name}: {err}"))?
            .ok_or("producer 安装 SDK 清单缺失")?;
        if !valid_source_crate(&source, name) {
            return Err(format!("producer 安装语言包无效: crates/{name}").into());
        }
    }
    receipt.ensure_unchanged()
}

/// Validate the entire minimal service SDK, including its one Web producer.
/// UI generation retains its own renderer SDK validation.
pub fn validate_installed_service_source(producer_root: &Path) -> AutoResult<()> {
    let receipt = InstalledSdkReceipt::open_service(producer_root)?
        .ok_or("producer 安装服务 SDK 清单缺失")?;
    receipt.verify_tree("", producer_root)?;
    let native = native_std_package(&producer_root.join("crates")).map(|name| (name, "auto-lang"));
    for (name, owner) in [
        ("auto-host-runtime", "auto-lang"),
        ("a2r-std", "auto-lang"),
        ("auto-media-core", "auto-lang"),
        ("auto-generation-core", "auto-lang"),
        ("auto-web", "auto-web"),
        // PLAN-906: 轻合同单源迁语言仓——receipt owner 随源树翻转。
        ("auto-web-contract", "auto-lang"),
    ].into_iter().chain(native) {
        let revision = receipt.source_revision(owner).unwrap_or_default();
        if revision.len() != 40 || !revision.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("producer 安装服务来源无效: {owner}").into());
        }
        let rel = format!("crates/{name}");
        receipt.require_package(name, owner, &rel)?;
        if !valid_source_crate(&producer_root.join(&rel), name) {
            return Err(format!("producer 安装服务包无效: {rel}").into());
        }
    }
    receipt.ensure_unchanged()
}

// A directory alone is not a usable Cargo package. Validate before callers
// write generated workspaces or stage a delivery, including explicit roots.
#[doc(hidden)]
pub fn valid_source_crate(source: &Path, name: &str) -> bool {
    let Some(manifest) = std::fs::read_to_string(source.join("Cargo.toml"))
        .ok()
        .and_then(|text| text.parse::<toml::Value>().ok())
    else {
        return false;
    };
    if manifest
        .get("package")
        .and_then(|package| package.get("name"))
        .and_then(toml::Value::as_str)
        != Some(name)
    {
        return false;
    }
    let lib_path = manifest
        .get("lib")
        .and_then(|lib| lib.get("path"))
        .and_then(toml::Value::as_str)
        .unwrap_or("src/lib.rs");
    source.join(lib_path).is_file()
}

// ---- 本地 path 依赖图行走（校验与闭包枚举共用，PLAN-1006 T-02 抽出） ----
use std::collections::{BTreeMap, BTreeSet};

fn manifest_workspace(dir: &Path, manifest: &toml::Value) -> Option<(PathBuf, toml::Value)> {
    if let Some(relative) = manifest
        .get("package")
        .and_then(|p| p.get("workspace"))
        .and_then(toml::Value::as_str)
    {
        let root = dir.join(relative);
        let doc = fs::read_to_string(root.join("Cargo.toml"))
            .ok()?
            .parse::<toml::Value>()
            .ok()?;
        return doc.get("workspace").map(|_| (root.clone(), doc.clone()));
    }
    if manifest.get("workspace").is_some() {
        return Some((dir.to_path_buf(), manifest.clone()));
    }
    for parent in dir.ancestors().skip(1) {
        if let Ok(text) = fs::read_to_string(parent.join("Cargo.toml")) {
            if let Ok(doc) = text.parse::<toml::Value>() {
                if doc.get("workspace").is_some() {
                    return Some((parent.to_path_buf(), doc));
                }
            }
        }
    }
    None
}

fn read_package(dir: &Path) -> AutoResult<(PathBuf, toml::Value)> {
    let canonical = fs::canonicalize(dir)
        .map_err(|e| format!("producer 路径依赖缺失 {}: {e}", dir.display()))?;
    let text = fs::read_to_string(canonical.join("Cargo.toml"))
        .map_err(|e| format!("producer 路径依赖缺清单 {}: {e}", canonical.display()))?;
    let doc: toml::Value = text
        .parse()
        .map_err(|e| format!("producer 路径依赖清单无效 {}: {e}", canonical.display()))?;
    let name = doc
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(toml::Value::as_str)
        .ok_or_else(|| format!("producer 路径依赖缺包名: {}", canonical.display()))?;
    if !valid_source_crate(&canonical, name) {
        return Err(format!("producer 路径依赖缺库入口: {}", canonical.display()).into());
    }
    Ok((canonical, doc))
}

fn package_version(dir: &Path, doc: &toml::Value) -> AutoResult<semver::Version> {
    let value = doc.get("package").and_then(|p| p.get("version"));
    let text = match value {
        None => "0.0.0".to_owned(),
        Some(value) if value.as_str().is_some() => value.as_str().unwrap().to_owned(),
        Some(value) if value.get("workspace").and_then(toml::Value::as_bool) == Some(true) => {
            let (_, ws) = manifest_workspace(dir, doc)
                .ok_or_else(|| format!("producer 路径包版本缺工作区: {}", dir.display()))?;
            ws.get("workspace")
                .and_then(|w| w.get("package"))
                .and_then(|p| p.get("version"))
                .and_then(toml::Value::as_str)
                .ok_or("producer 工作区包版本缺失")?
                .to_owned()
        }
        _ => return Err(format!("producer 路径包版本无效: {}", dir.display()).into()),
    };
    semver::Version::parse(&text).map_err(|e| format!("producer 路径包版本无效 {text}: {e}").into())
}

/// Walk the local path-dependency graph from `dir`. `include_dev=false`
/// stops at dev-dependencies (delivery consumers never build them);
/// validation still covers every visited package.
fn walk_path_deps(
    dir: &Path,
    include_dev: bool,
    graph: &mut BTreeMap<PathBuf, Vec<PathBuf>>,
) -> AutoResult<()> {
    let (canonical, doc) = read_package(dir)?;
    // Cargo validates package versions even when every incoming edge is path-only.
    package_version(&canonical, &doc)?;
    if graph.contains_key(&canonical) {
        return Ok(());
    }
    let ws = manifest_workspace(&canonical, &doc);
    let mut owners = vec![&doc];
    if let Some(targets) = doc.get("target").and_then(toml::Value::as_table) {
        owners.extend(targets.values());
    }
    let mut all = Vec::new();
    let mut normal = Vec::new();
    for owner in owners {
        for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
            if section == "dev-dependencies" && !include_dev {
                continue;
            }
            let Some(deps) = owner.get(section).and_then(toml::Value::as_table) else {
                continue;
            };
            for (key, spec) in deps {
                let (base, resolved) =
                    if spec.get("workspace").and_then(toml::Value::as_bool) == Some(true) {
                        let (root, ws_doc) = ws
                            .as_ref()
                            .ok_or_else(|| format!("producer 路径依赖缺工作区: {key}"))?;
                        let value = ws_doc
                            .get("workspace")
                            .and_then(|w| w.get("dependencies"))
                            .and_then(|d| d.get(key))
                            .ok_or_else(|| format!("producer 工作区依赖缺声明: {key}"))?;
                        (root.as_path(), value)
                    } else {
                        (canonical.as_path(), spec)
                    };
                let Some(path) = resolved.get("path").and_then(toml::Value::as_str) else {
                    continue;
                };
                let (target, target_doc) = read_package(&base.join(path))?;
                let actual = target_doc["package"]["name"].as_str().unwrap();
                let expected = resolved
                    .get("package")
                    .and_then(toml::Value::as_str)
                    .unwrap_or(key);
                if actual != expected {
                    return Err(format!(
                        "producer 路径依赖 {key} 包身份不符：期望 {expected}，实际 {actual}"
                    )
                    .into());
                }
                if let Some(version) = resolved.get("version").and_then(toml::Value::as_str) {
                    let req = semver::VersionReq::parse(version)
                        .map_err(|e| format!("producer 依赖 {key} 版本约束无效: {e}"))?;
                    let actual = package_version(&target, &target_doc)?;
                    if !req.matches(&actual) {
                        return Err(format!(
                            "producer 路径依赖 {key} 版本不符：{version} / {actual}"
                        )
                        .into());
                    }
                }
                if section != "dev-dependencies" {
                    normal.push(target.clone());
                }
                all.push(target);
            }
        }
    }
    graph.insert(canonical, normal);
    for target in all {
        walk_path_deps(&target, include_dev, graph)?;
    }
    Ok(())
}

fn assert_acyclic(graph: &BTreeMap<PathBuf, Vec<PathBuf>>) -> AutoResult<()> {
    fn visit(
        node: &PathBuf,
        graph: &BTreeMap<PathBuf, Vec<PathBuf>>,
        active: &mut BTreeSet<PathBuf>,
        done: &mut BTreeSet<PathBuf>,
    ) -> AutoResult<()> {
        if done.contains(node) {
            return Ok(());
        }
        if !active.insert(node.clone()) {
            return Err(format!("producer 普通/构建路径依赖存在循环: {}", node.display()).into());
        }
        if let Some(edges) = graph.get(node) {
            for edge in edges {
                visit(edge, graph, active, done)?;
            }
        }
        active.remove(node);
        done.insert(node.clone());
        Ok(())
    }
    let mut done = BTreeSet::new();
    for node in graph.keys() {
        visit(node, graph, &mut BTreeSet::new(), &mut done)?;
    }
    Ok(())
}

/// Validate local Cargo path dependencies for an unmanaged development
/// source before generating a workspace. Cargo resolves local paths even when
/// optional; registry dependencies and ordinary source edits remain allowed.
pub fn validate_development_dependencies(source: &Path) -> AutoResult<()> {
    let mut graph = BTreeMap::new();
    walk_path_deps(source, true, &mut graph)?;
    assert_acyclic(&graph)
}

/// PLAN-1006: enumerate the local build closure of the given producer
/// crates — every reachable normal/build path dependency (workspace-aware,
/// identity- and version-validated, cycle-checked). dev-dependencies are
/// excluded: delivery consumers build the runtime graph only. Returns
/// package name → canonical crate directory (deterministic, sorted).
pub fn local_build_closure(roots: &[&Path]) -> AutoResult<BTreeMap<String, PathBuf>> {
    let mut graph = BTreeMap::new();
    for root in roots {
        walk_path_deps(root, false, &mut graph)?;
    }
    assert_acyclic(&graph)?;
    let mut closure = BTreeMap::new();
    for dir in graph.keys() {
        let (_, doc) = read_package(dir)?;
        let name = doc
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(toml::Value::as_str)
            .ok_or_else(|| format!("producer 路径包缺包名: {}", dir.display()))?;
        if closure.insert(name.to_string(), dir.clone()).is_some() {
            return Err(format!("producer 闭包包名重复: {name}").into());
        }
    }
    Ok(closure)
}

/// OS068 R-03 保守卫（纯函数，可单测）：auto-web 的 Cargo.toml 经
/// `../../../auto-lang` 回链其兄弟 auto-lang。web_root 与 producer_root
/// 不同组时，工作区将同时拉入两组 auto-lang crates → auto-web-contract
/// 双副本链接冲突（066 组树构建实证）。返回具名错误，不静默混根。
fn check_web_group_consistency(web_root: &Path, producer_root: &Path) -> AutoResult<()> {
    let web_sibling_lang = web_root
        .parent()
        .ok_or("web 源根无父目录")?
        .join("auto-lang");
    let producer_canon = producer_root
        .canonicalize()
        .unwrap_or_else(|_| producer_root.to_path_buf());
    let web_lang_canon = web_sibling_lang
        .canonicalize()
        .unwrap_or_else(|_| web_sibling_lang.clone());
    if web_lang_canon != producer_canon {
        return Err(format!(
            "delivery: AUTO_WEB_SOURCE_ROOT 与语言 producer 不同组（web 兄弟 auto-lang={}，producer={}）——auto-web-contract 将双副本冲突；请指向同组兄弟树或清掉该 env",
            web_sibling_lang.display(),
            producer_root.display()
        )
        .into());
    }
    Ok(())
}

/// UI crates are selected from their UI owner or a receipt-validated
/// installation. Web crates (PLAN-901 r2/§5.5 谱系；PLAN-906 起 auto-web-contract
/// 单源迁语言仓、web 类别仅 auto-web) resolve from the web owner root
/// or group sibling. Other crates must come from the language producer itself.
pub fn ui_crate_source(producer_root: &Path, name: &str) -> AutoResult<PathBuf> {
    let ui = matches!(
        name,
        "auto-ui-dialect" | "auto-ui-compiler" | "auto-ui-runtime" | "auto-ui-tools" | "shell-pack"
    );
    // PLAN-906: auto-web-contract 单源已迁语言仓（语言 producer 源解析，
    // 默认分支 crates/auto-web-contract）；web 类别仅剩 auto-web 实现 crate。
    let web = matches!(name, "auto-web");
    if !ui && !web {
        let source = producer_root.join("crates").join(name);
        return source
            .is_dir()
            .then_some(source)
            .ok_or_else(|| format!("delivery: producer 语言源缺失: crates/{name}").into());
    }
    if web {
        if let Some(value) = std::env::var_os("AUTO_WEB_SOURCE_ROOT") {
            let root = PathBuf::from(value);
            let source = root.join("crates").join(name);
            if !valid_source_crate(&source, name) {
                return Err(format!(
                    "delivery: producer 显式 AUTO_WEB_SOURCE_ROOT 无效或缺少 crates/{name}: {}",
                    root.display()
                )
                .into());
            }
            // OS068 R-03 保守卫：auto-web 的 Cargo.toml 经 `../../../auto-lang`
            // 回链其兄弟 auto-lang（auto-web-contract/auto-lang-core 单源）。
            // 若 AUTO_WEB_SOURCE_ROOT 指向与 producer 不同组的树，工作区将同时
            // 拉入两组 auto-lang crates → auto-web-contract 双副本链接冲突
            // （066 组树构建实证）。此处具名拒绝，不静默混根。
            check_web_group_consistency(&root, producer_root)?;
            if is_managed_sdk(&root) {
                installed_crate_source(&root, name, None, "auto-web")?.ok_or_else(|| {
                    format!("delivery: 显式 AUTO_WEB_SOURCE_ROOT 安装清单缺少 crates/{name}")
                })?;
            } else {
                validate_development_dependencies(&source).map_err(|err| {
                    format!("delivery: producer 显式 AUTO_WEB_SOURCE_ROOT 的本地依赖无效: {err}")
                })?;
            }
            return Ok(source);
        }
        if is_managed_sdk(producer_root) {
            validate_installed_service_source(producer_root)?;
            return Ok(producer_root.join("crates").join(name));
        }
        if let Some(parent) = producer_root.parent() {
            let source = parent.join("auto-web/crates").join(name);
            if source.is_dir() {
                if valid_source_crate(&source, name) {
                    validate_development_dependencies(&source)
                        .map_err(|err| format!("delivery: producer 组内 web 包依赖无效: {err}"))?;
                    return Ok(source);
                }
                return Err(format!("delivery: producer 组内 web 包无效: crates/{name}").into());
            }
        }
        return Err(format!(
            "delivery: producer web owner 源缺失: crates/{name}（AUTO_WEB_SOURCE_ROOT / 组内 auto-web）"
        )
        .into());
    }
    if let Some(value) = std::env::var_os("AUTO_UI_SOURCE_ROOT") {
        let root = PathBuf::from(value);
        let source = root.join("crates").join(name);
        if !valid_source_crate(&source, name) {
            return Err(format!(
                "delivery: producer 显式 AUTO_UI_SOURCE_ROOT 无效或缺少 crates/{name}: {}",
                root.display()
            )
            .into());
        }
        if is_managed_sdk(&root) {
            validate_installed_language_source(&root)?;
            installed_ui_source(&root, name, None)?.ok_or("producer 显式 UI 安装清单缺失")?;
        } else {
            validate_development_dependencies(&source).map_err(|err| {
                format!("producer 显式 AUTO_UI_SOURCE_ROOT 的本地依赖无效: {err}")
            })?;
        }
        return Ok(source);
    }
    if let Some(source) = installed_ui_source(producer_root, name, None)? {
        if valid_source_crate(&source, name) {
            return Ok(source);
        }
        return Err(format!("delivery: producer 安装 UI 包无效: crates/{name}").into());
    }
    if let Some(parent) = producer_root.parent() {
        let source = parent.join("auto-ui/crates").join(name);
        if source.is_dir() {
            if valid_source_crate(&source, name) {
                validate_development_dependencies(&source)
                    .map_err(|err| format!("producer 组内 UI 包依赖无效: {err}"))?;
                return Ok(source);
            }
            return Err(format!("delivery: producer 组内 UI 包无效: crates/{name}").into());
        }
    }
    Err(format!(
        "delivery: producer UI owner 源缺失: crates/{name}（AUTO_UI_SOURCE_ROOT / 组内 auto-ui）"
    )
    .into())
}

#[cfg(test)]
mod plan842_receipt_tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn developer_source_checks_inherited_target_paths_and_cycles() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::write(
            root.join("Cargo.toml"),
            "[workspace]\n[workspace.dependencies]\nshared = { path = \"crates/shared\" }\n",
        )
        .unwrap();
        let make = |name: &str, extra: &str| {
            let path = root.join("crates").join(name);
            fs::create_dir_all(path.join("src")).unwrap();
            fs::write(path.join("src/lib.rs"), "").unwrap();
            fs::write(
                path.join("Cargo.toml"),
                format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n{extra}"),
            )
            .unwrap();
        };
        make("app", "[dependencies]\nshared.workspace = true\n[target.'cfg(windows)'.dependencies]\nextra = { path = \"../extra\" }\n");
        make("shared", "[dependencies]\napp = { path = \"../app\" }\n");
        assert!(
            validate_development_dependencies(&root.join("crates/app")).is_err(),
            "missing target path"
        );
        make("extra", "");
        assert!(
            validate_development_dependencies(&root.join("crates/app")).is_err(),
            "ordinary cycle must be rejected"
        );
        make(
            "shared",
            "[dev-dependencies]\napp = { path = \"../app\" }\n",
        );
        validate_development_dependencies(&root.join("crates/app")).unwrap();
    }

    /// PLAN-901 r2/§5.5：交付闭包 web crate（auto-web-contract/auto-web）
    /// 解析——组内 auto-web 兄弟为默认源；AUTO_WEB_SOURCE_ROOT 显式覆盖；
    /// 两 web crate 不得回落到语言 producer 语言源（fail-closed 显式报错）。
    #[test]
    fn web_crate_source_group_sibling_and_explicit_root() {
        struct EnvGuard(Option<std::ffi::OsString>);
        impl Drop for EnvGuard {
            fn drop(&mut self) {
                match &self.0 {
                    Some(v) => std::env::set_var("AUTO_WEB_SOURCE_ROOT", v),
                    None => std::env::remove_var("AUTO_WEB_SOURCE_ROOT"),
                }
            }
        }
        let _guard = EnvGuard(std::env::var_os("AUTO_WEB_SOURCE_ROOT"));
        std::env::remove_var("AUTO_WEB_SOURCE_ROOT");

        let tmp = tempfile::tempdir().unwrap();
        let lang = tmp.path().join("auto-lang");
        let web = tmp.path().join("auto-web");
        for root in [&lang, &web] {
            fs::create_dir_all(root.join("crates/auto-lang/src")).unwrap();
            fs::write(
                root.join("Cargo.toml"),
                "[workspace]\nmembers = [\"crates/auto-lang\"]\n",
            )
            .unwrap();
            fs::write(
                root.join("crates/auto-lang/Cargo.toml"),
                "[package]\nname = \"auto-lang\"\nversion = \"0.1.0\"\n",
            )
            .unwrap();
            fs::write(root.join("crates/auto-lang/src/lib.rs"), "").unwrap();
        }
        ui_crate_source(&lang, "auto-lang").unwrap();

        // 组内 auto-web 兄弟缺失 → web owner 显式报错（不误报语言源缺失）。
        let err = ui_crate_source(&lang, "auto-web").unwrap_err().to_string();
        assert!(err.contains("AUTO_WEB_SOURCE_ROOT"), "{err}");
        // PLAN-906：合同包迁语言仓——缺失时按语言源缺失报错（不再走 web 类）。
        let err = ui_crate_source(&lang, "auto-web-contract")
            .unwrap_err()
            .to_string();
        assert!(err.contains("producer 语言源缺失"), "{err}");

        // 建立组内兄弟后解析成功，且指向 web 仓兄弟而非语言 producer。
        for name in ["auto-web"] {
            fs::create_dir_all(web.join("crates").join(name).join("src")).unwrap();
            fs::write(
                web.join("crates").join(name).join("Cargo.toml"),
                format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n"),
            )
            .unwrap();
            fs::write(web.join("crates").join(name).join("src/lib.rs"), "").unwrap();
            let got = ui_crate_source(&lang, name).unwrap();
            assert_eq!(got, web.join("crates").join(name), "{name} 组内兄弟解析");
        }

        // 显式 AUTO_WEB_SOURCE_ROOT 覆盖优先于组内兄弟。
        let other = tmp.path().join("web-alt");
        fs::create_dir_all(other.join("crates/auto-web/src")).unwrap();
        fs::write(
            other.join("crates/auto-web/Cargo.toml"),
            "[package]\nname = \"auto-web\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        fs::write(other.join("crates/auto-web/src/lib.rs"), "").unwrap();
        std::env::set_var("AUTO_WEB_SOURCE_ROOT", &other);
        let got = ui_crate_source(&lang, "auto-web").unwrap();
        assert_eq!(got, other.join("crates/auto-web"), "显式覆盖生效");

        // 显式根缺 crate → 显式报错（web-empty 无 crates/auto-web）。
        // PLAN-906：合同包已非 web 类——缺源负控改用 auto-web 本身。
        let empty = tmp.path().join("web-empty");
        fs::create_dir_all(empty.join("crates/other/src")).unwrap();
        fs::write(
            empty.join("crates/other/Cargo.toml"),
            "[package]
name = \"other\"
version = \"0.1.0\"
",
        )
        .unwrap();
        fs::write(empty.join("crates/other/src/lib.rs"), "").unwrap();
        std::env::set_var("AUTO_WEB_SOURCE_ROOT", &empty);
        let err = ui_crate_source(&lang, "auto-web").unwrap_err().to_string();
        assert!(err.contains("AUTO_WEB_SOURCE_ROOT"), "{err}");
    }

    /// OS068 R-03 永久反例：AUTO_WEB_SOURCE_ROOT 指向与语言 producer 不同组的
    /// 树（其兄弟 auto-lang ≠ producer）时，auto-web 的 `../../../auto-lang`
    /// 回链将引入第二份 auto-web-contract → 工作区双副本链接冲突（066 组树
    /// 构建实证）。保守卫必须具名拒绝，不静默混根（纯函数直测，不碰 env）。
    #[test]
    fn os068_web_root_foreign_group_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let lang = tmp.path().join("auto-lang");
        // 组内兄弟 web 在 tmp/auto-web（与 lang 同组）→ 通过。
        let web = tmp.path().join("auto-web");
        fs::create_dir_all(&web).unwrap();
        check_web_group_consistency(&web, &lang).expect("同组兄弟必须通过");

        // 异组显式根（foreign/web-alt，兄弟 auto-lang 在 foreign/ 下）→ 拒绝。
        let alt = tmp.path().join("foreign").join("web-alt");
        fs::create_dir_all(&alt).unwrap();
        let err = check_web_group_consistency(&alt, &lang)
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("双副本") || err.contains("AUTO_WEB_SOURCE_ROOT"),
            "异组 web 根必须具名拒绝：{err}"
        );
    }

    #[test]
    fn developer_source_checks_package_identity_alias_and_version() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::write(root.join("Cargo.toml"), "[workspace]\n[workspace.package]\nversion = \"1.2.3\"\n[workspace.dependencies]\nrenamed = { package = \"shared\", path = \"crates/shared\", version = \"^1.2\" }\n").unwrap();
        for name in ["app", "shared", "other"] {
            let path = root.join("crates").join(name);
            fs::create_dir_all(path.join("src")).unwrap();
            fs::write(path.join("src/lib.rs"), "").unwrap();
            fs::write(
                path.join("Cargo.toml"),
                format!("[package]\nname = \"{name}\"\nversion.workspace = true\n"),
            )
            .unwrap();
        }
        let app = root.join("crates/app/Cargo.toml");
        let header = "[package]\nname = \"app\"\nversion.workspace = true\n[dependencies]\n";
        fs::write(&app, format!("{header}renamed.workspace = true\n")).unwrap();
        validate_development_dependencies(&root.join("crates/app")).unwrap();
        fs::write(
            &app,
            format!("{header}renamed = {{ package = \"shared\", path = \"../other\" }}\n"),
        )
        .unwrap();
        assert!(
            validate_development_dependencies(&root.join("crates/app")).is_err(),
            "wrong package identity"
        );
        fs::write(&app, format!("{header}renamed = {{ package = \"shared\", path = \"../shared\", version = \"=9.9.9\" }}\n")).unwrap();
        assert!(
            validate_development_dependencies(&root.join("crates/app")).is_err(),
            "wrong package version"
        );
    }

    #[test]
    fn developer_path_only_package_version_must_be_valid() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        for name in ["app", "dep"] {
            let path = root.join(name);
            fs::create_dir_all(path.join("src")).unwrap();
            fs::write(path.join("src/lib.rs"), "").unwrap();
        }
        fs::write(
            root.join("app/Cargo.toml"),
            "[package]\nname = \"app\"\n[dependencies]\ndep = { path = \"../dep\" }\n",
        )
        .unwrap();
        fs::write(
            root.join("dep/Cargo.toml"),
            "[package]\nname = \"dep\"\nversion = \"bogus\"\n",
        )
        .unwrap();
        assert!(
            validate_development_dependencies(&root.join("app")).is_err(),
            "invalid version without an edge version requirement"
        );
        fs::write(root.join("dep/Cargo.toml"), "[package]\nname = \"dep\"\n").unwrap();
        validate_development_dependencies(&root.join("app")).unwrap();
        // A package may itself be the workspace root and inherit its version.
        fs::write(root.join("app/Cargo.toml"), "[package]\nname = \"app\"\nversion.workspace = true\n[workspace]\n[workspace.package]\nversion = \"1.2.3\"\n[dependencies]\ndep = { path = \"../dep\" }\n").unwrap();
        validate_development_dependencies(&root.join("app")).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn windows_sdk_path_alias_is_managed() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("sdk")).unwrap();
        fs::write(tmp.path().join("install-manifest.json"), b"invalid receipt").unwrap();
        let alias = tmp.path().join("SDK");
        assert!(
            is_managed_sdk(&alias),
            "same SDK with a different spelling is still managed"
        );
        assert!(
            InstalledSdkReceipt::open(&alias).is_err(),
            "invalid receipt must not be skipped"
        );
        assert!(
            installed_ui_source(&alias, "auto-ui-runtime", None).is_err(),
            "UI receipt must not be skipped"
        );
    }

    #[test]
    fn detached_full_install_sdk_is_managed_even_without_receipt() {
        let tmp = tempfile::tempdir().unwrap();
        let sdk = tmp.path().join("sdk");
        fs::create_dir_all(&sdk).unwrap();
        assert!(
            !is_managed_sdk(&sdk),
            "standalone development source remains supported"
        );
        fs::write(
            tmp.path()
                .join(format!("auto{}", std::env::consts::EXE_SUFFIX)),
            "",
        )
        .unwrap();
        fs::write(
            tmp.path()
                .join(format!("auto-ui-tool{}", std::env::consts::EXE_SUFFIX)),
            "",
        )
        .unwrap();
        assert!(
            is_managed_sdk(&sdk),
            "a Full install remains managed when its receipt is missing"
        );
        assert!(validate_installed_language_source(&sdk).is_err());
    }

    #[test]
    fn split_runtime_requires_an_sdk_source_even_when_missing_from_disk() {
        let dir = tempfile::tempdir().unwrap();
        let compat = dir.path().join("a2r-std");
        fs::create_dir_all(&compat).unwrap();
        let file = compat.join("Cargo.toml");
        fs::write(&file, "[dependencies]\nserde = '1'").unwrap();
        assert_eq!(native_std_package(dir.path()), None);
        fs::write(&file, "[dependencies]\nauto-native-std = {path='../auto-native-std'}").unwrap();
        assert_eq!(native_std_package(dir.path()), Some("auto-native-std"));
    }

    #[test]
    fn service_sdk_profiles_require_web_owner_hashes_and_ace_admits_ui() {
        let tmp = tempfile::tempdir().unwrap();
        let sdk = tmp.path().join("sdk");
        fs::create_dir_all(&sdk).unwrap();
        fs::write(sdk.join("Cargo.toml"), "[workspace]\n").unwrap();
        let mut packages = Vec::new();
        let mut files = serde_json::Map::new();
        let mut add = |relative: &str, bytes: &[u8]| {
            let path = sdk.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
            files.insert(
                format!("sdk/{relative}"),
                serde_json::json!({
                "bytes":bytes.len(), "sha256":format!("{:x}", Sha256::digest(bytes))}),
            );
        };
        add("Cargo.toml", b"[workspace]\n");
        for name in [
            "auto-host-runtime",
            "a2r-std",
            "auto-media-core",
            "auto-generation-core",
            "auto-web",
            "auto-web-contract",
            "auto-native-std",
        ] {
            let relative = format!("crates/{name}");
            add(
                &format!("{relative}/Cargo.toml"),
                format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n").as_bytes(),
            );
            add(&format!("{relative}/src/lib.rs"), b"// source\n");
            // PLAN-906：合同包 receipt owner=auto-lang（单源迁语言仓）。
            let owner = if name == "auto-web" {
                "auto-web"
            } else {
                "auto-lang"
            };
            packages.push(serde_json::json!({"name":name,"source_repo":owner,"source_path":relative,"installed_path":relative}));
        }
        let receipt = tmp.path().join("install-manifest.json");
        let base = serde_json::json!({"schema":"web-install/1", "profile":"web",
            "sources":{"auto-lang":"0123456789abcdef0123456789abcdef01234567","auto-web":"0123456789abcdef0123456789abcdef01234567"},
            "source_closure":{"sdk_layout":"combined-crates","packages":packages},"files":files});
        for (schema, profile) in [
            ("web-install/1", "web"),
            ("man-install/1", "core"),
            ("man-install/1", "full"),
            ("man-install/1", "ace-candidate"),
        ] {
            let mut doc = base.clone();
            doc["schema"] = schema.into();
            doc["profile"] = profile.into();
            fs::write(&receipt, serde_json::to_vec(&doc).unwrap()).unwrap();
            validate_installed_service_source(&sdk).unwrap();
            assert_eq!(
                validate_installed_language_source(&sdk).is_ok(),
                profile == "ace-candidate",
                "UI must accept the complete ACE profile and reject service-only inputs"
            );
        }
        for mutation in [
            "owner",
            "hash",
            "revision",
            "missing-package",
            "missing-native-std",
            "future-profile",
        ] {
            let mut doc = base.clone();
            match mutation {
                "owner" => doc["source_closure"]["packages"][4]["source_repo"] = "auto-lang".into(),
                "hash" => doc["files"]["sdk/crates/auto-web/src/lib.rs"]["sha256"] = "wrong".into(),
                "revision" => doc["sources"]["auto-web"] = serde_json::Value::Null,
                "missing-package" | "missing-native-std" => {
                    let missing = if mutation == "missing-package" {
                        "auto-web-contract"
                    } else {
                        "auto-native-std"
                    };
                    doc["source_closure"]["packages"].as_array_mut().unwrap()
                        .retain(|package| package["name"] != missing);
                }
                _ => doc["profile"] = "future".into(),
            }
            fs::write(&receipt, serde_json::to_vec(&doc).unwrap()).unwrap();
            assert!(
                validate_installed_service_source(&sdk).is_err(),
                "{mutation} must fail"
            );
        }
        fs::remove_file(receipt).unwrap();
        fs::write(
            tmp.path()
                .join(format!("auto-web{}", std::env::consts::EXE_SUFFIX)),
            b"tool",
        )
        .unwrap();
        assert!(is_managed_sdk(&sdk));
        assert!(validate_installed_service_source(&sdk).is_err());
    }

    #[test]
    fn installed_sdk_rejects_transitive_changes_missing_and_extra() {
        let tmp = tempfile::tempdir().unwrap();
        let sdk = tmp.path().join("sdk");
        fs::create_dir_all(&sdk).unwrap();
        fs::write(sdk.join("Cargo.toml"), "[workspace]\n").unwrap();
        let mut packages = Vec::new();
        for name in [
            "auto-lang",
            "auto-host-runtime",
            "a2r-std",
            "auto-native-std",
            "auto-media-core",
            "auto-val",
        ] {
            let dir = sdk.join("crates").join(name);
            fs::create_dir_all(dir.join("src")).unwrap();
            fs::write(
                dir.join("Cargo.toml"),
                format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n"),
            )
            .unwrap();
            fs::write(dir.join("src/lib.rs"), "// initial\n").unwrap();
            let path = format!("crates/{name}");
            packages.push(serde_json::json!({"name":name, "source_repo":"auto-lang", "source_path":path, "installed_path":path}));
        }
        let mut files = serde_json::Map::new();
        fn add(dir: &Path, install: &Path, files: &mut serde_json::Map<String, serde_json::Value>) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    add(&path, install, files);
                } else {
                    let bytes = fs::read(&path).unwrap();
                    let rel = path
                        .strip_prefix(install)
                        .unwrap()
                        .to_string_lossy()
                        .replace(char::from(92), "/");
                    files.insert(rel, serde_json::json!({"bytes":bytes.len(), "sha256":format!("{:x}", Sha256::digest(&bytes))}));
                }
            }
        }
        add(&sdk, tmp.path(), &mut files);
        let receipt = serde_json::json!({"schema":"man-install/1", "profile":"full", "sources":{"auto-lang":"0123456789abcdef0123456789abcdef01234567"}, "source_closure":{"sdk_layout":"combined-crates", "packages":packages}, "files":files});
        fs::write(
            tmp.path().join("install-manifest.json"),
            serde_json::to_vec(&receipt).unwrap(),
        )
        .unwrap();
        validate_installed_language_source(&sdk).unwrap();
        let frozen = InstalledSdkReceipt::open(&sdk).unwrap().unwrap();
        let staged = tmp.path().join("staged-auto-val");
        fs::create_dir_all(staged.join("src")).unwrap();
        fs::copy(
            sdk.join("crates/auto-val/Cargo.toml"),
            staged.join("Cargo.toml"),
        )
        .unwrap();
        fs::copy(
            sdk.join("crates/auto-val/src/lib.rs"),
            staged.join("src/lib.rs"),
        )
        .unwrap();
        frozen.verify_tree("crates/auto-val", &staged).unwrap();
        fs::write(staged.join("src/lib.rs"), b"changed after preflight").unwrap();
        assert!(
            frozen.verify_tree("crates/auto-val", &staged).is_err(),
            "staged drift"
        );
        fs::copy(
            sdk.join("crates/auto-val/src/lib.rs"),
            staged.join("src/lib.rs"),
        )
        .unwrap();
        fs::write(staged.join("src/unlisted.rs"), b"extra").unwrap();
        assert!(
            frozen.verify_tree("crates/auto-val", &staged).is_err(),
            "staged extra"
        );
        fs::remove_file(staged.join("src/unlisted.rs")).unwrap();
        fs::remove_file(staged.join("src/lib.rs")).unwrap();
        assert!(
            frozen.verify_tree("crates/auto-val", &staged).is_err(),
            "staged missing"
        );
        frozen.ensure_unchanged().unwrap();
        fs::write(tmp.path().join("install-manifest.json"), b"changed").unwrap();
        assert!(frozen.ensure_unchanged().is_err(), "receipt drift");
        fs::write(
            tmp.path().join("install-manifest.json"),
            serde_json::to_vec(&receipt).unwrap(),
        )
        .unwrap();
        let file = sdk.join("crates/auto-val/src/lib.rs");
        let original = fs::read(&file).unwrap();
        fs::write(&file, b"// tampered\n").unwrap();
        assert!(
            validate_installed_language_source(&sdk).is_err(),
            "transitive source changed"
        );
        fs::write(&file, &original).unwrap();
        fs::remove_file(&file).unwrap();
        assert!(
            validate_installed_language_source(&sdk).is_err(),
            "transitive source missing"
        );
        fs::write(&file, &original).unwrap();
        let extra = sdk.join("crates/auto-val/src/unlisted.rs");
        fs::write(&extra, b"unlisted").unwrap();
        assert!(
            validate_installed_language_source(&sdk).is_err(),
            "transitive source extra"
        );
        fs::remove_file(extra).unwrap();
        validate_installed_language_source(&sdk).unwrap();
    }
}
