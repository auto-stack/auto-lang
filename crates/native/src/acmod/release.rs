//! Windows x64 AGE package compiler. Source preparation is in memory only.
//! The authored source graph stays the primary identity in the receipt.
use super::{sha256_hex, AcmodProduct, MnError};
use ace_core::source::{
    age_component::{line_col_at, RootComponentLocation},
    age_h0::LegacyWidgetAlias,
    packages::{PackageModuleInput, PACKAGES_CAPABILITY},
};
use ace_syntax_runtime::{
    lexer::lex_all,
    snapshot::{PageStore, Snapshot},
};
use cranelift_codegen::isa::OwnedTargetIsa;
use serde::Deserialize;
use serde_json::json;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
    rc::Rc,
};

pub const USAGE: &str = concat!(
    "build-package <src/front> --entry <package::module> --version <version> --release ",
    "--output <dir> --support-lib <text.lib> [--support-lib <in-process-collections.lib>] ",
    "[--theme <themes.at>] [--overlay <generated.json>] [--package name=dir]... ",
    "[--back-api <back/api.at>] [--static]"
);
pub(crate) const STORAGE: [&str; 2] = ["ac_rt_storage_get", "ac_rt_storage_set"];

// AC component generation is synchronous on the calling thread, including
// wrappers and text thunks. Scope one immutable speed ISA to that call. The
// other native targets, their cache keys and the legacy module API stay intact.
thread_local! {
    static PACKAGE_ISA: RefCell<Option<OwnedTargetIsa>> = const {RefCell::new(None)};
}
pub(crate) fn isa() -> Result<OwnedTargetIsa, MnError> {
    PACKAGE_ISA
        .with(|slot| slot.borrow().clone())
        .map_or_else(crate::emit::make_isa, Ok)
}
pub(crate) fn active() -> bool {
    PACKAGE_ISA.with(|slot| slot.borrow().is_some())
}
fn with_speed<T>(static_link: bool, f: impl FnOnce() -> Result<T, MnError>) -> Result<T, MnError> {
    struct Restore(Option<OwnedTargetIsa>);
    impl Drop for Restore {
        fn drop(&mut self) {
            PACKAGE_ISA.with(|slot| slot.replace(self.0.take()));
        }
    }
    let speed = if static_link {
        crate::emit::static_package_isa()?
    } else {
        crate::emit::make_isa_speed()?
    };
    let _restore = Restore(PACKAGE_ISA.with(|slot| slot.replace(Some(speed))));
    f()
}

pub(super) struct BuildInfo {
    pub(super) static_link: bool,
    pub(super) authored: Vec<PackageModuleInput>,
    metadata: serde_json::Value,
}
impl BuildInfo {
    pub(super) fn add_to_receipt(&self, receipt: &mut String, storage: bool) {
        let mut fields = format!("\n  \"build\": {},", self.metadata);
        if storage {
            fields.push_str(&format!("\n  \"storage_exports\": {},", json!(STORAGE)));
        }
        receipt.insert_str(1, &fields);
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Overlay {
    imports: String,
    model: String,
    msg: String,
    on: String,
}

#[derive(Clone, Copy)]
struct Token<'a> {
    text: &'a str,
    start: usize,
    end: usize,
    line: u32,
}
fn tokens(src: &str) -> Result<Vec<Token<'_>>, String> {
    let g = ace_core::source::cst::packages_age_grammar()?;
    let snap = Snapshot::from_text(&Rc::new(PageStore::new()), src);
    let scan =
        lex_all(g.program(), g.scanner(), &snap).map_err(|e| format!("AGE scanner: {e:?}"))?;
    let trivia: BTreeSet<_> = g
        .program()
        .scanner
        .rules
        .iter()
        .filter(|r| r.trivia)
        .map(|r| r.token)
        .collect();
    scan.tokens
        .into_iter()
        .filter(|t| !trivia.contains(&t.token))
        .map(|t| {
            let (start, end) = (t.start as usize, t.end as usize);
            let text = src
                .get(start..end)
                .ok_or_else(|| format!("invalid UTF-8 token on line {}", t.line))?;
            Ok(Token {
                text,
                start,
                end,
                line: t.line,
            })
        })
        .collect()
}
pub(super) fn restore_root(src: &str, root: &mut RootComponentLocation) -> Result<(), MnError> {
    let ts = tokens(src).map_err(MnError::Infra)?;
    let header = ts
        .windows(2)
        .find(|w| matches!(w[0].text, "node" | "widget") && w[1].text == root.name)
        .ok_or_else(|| {
            MnError::Unsupported("component-root", "missing authored widget header".into())
        })?;
    root.span.start = header[0].start;
    root.span.end = header[1].end;
    (root.line, root.col) = line_col_at(src, root.span.start);
    Ok(())
}
fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .enumerate()
            .all(|(i, c)| c == '_' || c.is_ascii_alphabetic() || i > 0 && c.is_ascii_digit())
}
fn inject(src: &str, overlay: &Overlay) -> Result<String, String> {
    let ts = tokens(src)?;
    let mut inserts = Vec::new();
    let mut depth = 0i32;
    let mut wanted = BTreeMap::from([
        ("model", &overlay.model),
        ("msg", &overlay.msg),
        ("on", &overlay.on),
    ]);
    wanted.retain(|_, text| !text.is_empty());
    let mut component = false;
    for w in ts.windows(2) {
        match w[0].text {
            "widget" | "node" if depth == 0 => component = true,
            "{" => depth += 1,
            "}" => {
                depth -= 1;
                if depth == 0 {
                    component = false;
                }
            }
            name if component && depth == 1 && w[1].text == "{" => {
                if let Some(text) = wanted.remove(name) {
                    inserts.push((w[1].end, format!("\n{text}\n")));
                }
            }
            _ => (),
        }
    }
    if !wanted.is_empty() {
        return Err(format!(
            "overlay: missing widget sections {:?}",
            wanted.keys()
        ));
    }
    let mut out = src.to_owned();
    for (pos, text) in inserts.into_iter().rev() {
        out.insert_str(pos, &text);
    }
    if !overlay.imports.is_empty() {
        out.insert_str(0, &format!("{}\n", overlay.imports));
    }
    Ok(out)
}

// Theme imports belong to the renderer. Only suppress imports that refer
// to actual public themes from the supplied <package>/<module>.at resource.
struct Theme {
    package: String,
    module: String,
    exports: BTreeSet<String>,
    sha: String,
}
impl Theme {
    fn load(path: &Path) -> Result<Self, String> {
        let src = read(path)?;
        let module = path.file_stem().and_then(|s| s.to_str()).ok_or(USAGE)?;
        let package = path
            .parent()
            .and_then(Path::file_name)
            .and_then(|s| s.to_str())
            .unwrap_or(module);
        let exports: BTreeSet<_> = tokens(&src)?
            .windows(4)
            .filter(|w| {
                w[0].text == "pub"
                    && w[1].text == "theme"
                    && identifier(w[2].text)
                    && w[3].text == "="
            })
            .map(|w| w[2].text.to_owned())
            .collect();
        if exports.is_empty() {
            return Err(format!("no exported theme in {}", path.display()));
        }
        Ok(Self {
            package: package.to_owned(),
            module: module.to_owned(),
            exports,
            sha: sha256_hex(src.as_bytes()),
        })
    }
}

// Compatibility for UI source predating the owned-string spelling: a
// function result and a mutable string local own their values, parameters
// remain borrowed. Only copy simple owned-local assignments. Never rewrite
// explicit transfers, compound expressions, fields, comments or literals.
fn prepare(src: &str, theme: Option<&Theme>) -> Result<String, String> {
    let ts = tokens(src)?;
    let tok = |i: usize| ts.get(i).map_or("", |t| t.text);
    let mut changes = Vec::new();
    // A declaration or import can introduce a user-defined type named
    // list. Never reinterpret such a type, nor an identifier in an expression.
    let named_list = ts.windows(2).any(|w| {
        w[1].text == "list"
            && matches!(
                w[0].text,
                "type" | "enum" | "struct" | "use" | "." | ":" | "," | "as"
            )
    });
    let mut scopes: Vec<BTreeMap<&str, bool>> = vec![BTreeMap::new()];
    let mut signature = false;
    for (i, t) in ts.iter().enumerate() {
        match t.text {
            "is" if i > 0 && ts[i - 1].line < t.line => {
                if let Some(rewrites) = literal_dispatch(&ts, i) {
                    changes.extend(rewrites);
                }
            }
            // AutoUI's legacy bare auto.json import designates AGE's
            // built-in json.value/1 primitives, not the std.json text
            // helpers. Keep aliases, re-exports and selected imports bound
            // to ordinary module admission. Preserve byte positions.
            "use"
                if scopes.len() == 1
                    && (i == 0 || ts[i - 1].text != "pub")
                    && tok(i + 1) == "auto"
                    && tok(i + 2) == "."
                    && tok(i + 3) == "json"
                    && !matches!(tok(i + 4), "." | ":" | "as")
                    && (tok(i + 4) == ";"
                        || ts.get(i + 4).is_none_or(|next| next.line > ts[i + 3].line)) =>
            {
                let end = i + 3 + usize::from(tok(i + 4) == ";");
                for part in &ts[i..=end] {
                    changes.push((part.start, part.end, " ".repeat(part.end - part.start)));
                }
            }
            "use"
                if scopes.len() == 1
                    && theme.is_some_and(|v| tok(i + 1) == v.package && tok(i + 3) == v.module)
                    && tok(i + 2) == "."
                    && tok(i + 4) == ":" =>
            {
                let mut j = i + 5;
                loop {
                    if !theme.unwrap().exports.contains(tok(j)) {
                        return Err(format!("unknown theme '{}' on line {}", tok(j), t.line));
                    }
                    if tok(j + 1) != "," {
                        break;
                    }
                    j += 2;
                }
                if tok(j + 1) == ";" {
                    j += 1;
                }
                for part in &ts[i..=j] {
                    changes.push((part.start, part.end, " ".repeat(part.end - part.start)));
                }
            }
            "fn" => signature = true,
            "{" => {
                scopes.push(BTreeMap::new());
                signature = false;
            }
            "}" => {
                if scopes.len() > 1 {
                    scopes.pop();
                }
            }
            "str" if signature && i > 0 && tok(i - 1) == ")" && tok(i + 1) == "{" => {
                changes.push((t.start, t.end, "Str".into()));
            }
            "var" | "let" if identifier(tok(i + 1)) => {
                let ty = tok(i + 2);
                let legacy = t.text == "var" && ty == "str";
                scopes.last_mut().unwrap().insert(tok(i + 1), legacy);
                if legacy {
                    let ty = &ts[i + 2];
                    changes.push((ty.start, ty.end, "Str".into()));
                } else if !named_list && ty == "list" && tok(i + 3) == "=" && tok(i + 4) == "[" {
                    // The legacy package spelling for a mutable list literal
                    // is AGE's bare List. Keep the initializer and infer its
                    // elements through the checked package front door.
                    let ty = &ts[i + 2];
                    changes.push((ty.start, ty.end, "List".into()));
                }
            }
            "=" if i > 0 && (i < 2 || tok(i - 2) != ".") && identifier(tok(i + 1)) => {
                let owned = |name: &str| {
                    scopes
                        .iter()
                        .rev()
                        .find_map(|scope| scope.get(name))
                        .copied()
                        .unwrap_or(false)
                };
                let right = &ts[i + 1];
                if owned(tok(i - 1))
                    && owned(right.text)
                    && (matches!(tok(i + 2), "" | "}" | ";") || ts[i + 2].line > right.line)
                {
                    changes.push((right.end, right.end, ".clone()".into()));
                }
            }
            _ => (),
        }
    }
    let mut out = src.to_owned();
    changes.sort_by_key(|edit| edit.0);
    for (start, end, replacement) in changes.into_iter().rev() {
        out.replace_range(start..end, &replacement);
    }
    // This is a pure text operation. Compile it with the package so AC
    // needs neither a file service nor a runtime callback. Keep module
    // declarations, aliases, function parameters and imports authoritative.
    let mut basename = false;
    for (i, token) in ts.iter().enumerate() {
        if token.text != "file_basename" {
            continue;
        }
        let prev = i.checked_sub(1).map_or("", |k| tok(k));
        if prev == "." {
            continue;
        }
        if prev == "fn" || tok(i + 1) != "(" {
            basename = false;
            break;
        }
        basename = true;
    }
    if basename {
        out.push_str(BASENAME);
    }
    Ok(out)
}

// Same result as a2r_std::fs::basename, including an empty last
// component after a trailing separator. Use Unicode scalar indices.
const BASENAME: &str = r#"
fn file_basename(path str) Str {
    var n int = path.len()
    var start int = n
    while start > 0 {
        var c Str = path.substr(start - 1, 1)
        if c == "/" || c == "\\" {
            return path.substr(start, n - start)
        }
        start = start - 1
    }
    return path
}
"#;

// The legacy UI surface also accepts a statement-level literal dispatch
// over one local variable. Restrict the lowering to simple string labels
// with block bodies and a final else. Leave all other forms to AGE.
fn literal_dispatch(ts: &[Token<'_>], start: usize) -> Option<Vec<(usize, usize, String)>> {
    let key = ts.get(start + 1)?.text;
    if !identifier(key) || ts.get(start + 2)?.text != "{" {
        return None;
    }
    let mut i = start + 3;
    let mut edits = vec![(ts[start].start, ts[start + 2].end, String::new())];
    loop {
        let label = ts.get(i)?.text;
        let last = label == "else";
        if ts.get(i + 1)?.text != "->" || ts.get(i + 2)?.text != "{" {
            return None;
        }
        let prefix = if last {
            if i == start + 3 {
                return None;
            }
            "else".to_owned()
        } else {
            if !label.starts_with('"') || !label.ends_with('"') {
                return None;
            }
            let more = if i == start + 3 { "" } else { "else " };
            format!("{more}if {key} == {label}")
        };
        edits.push((ts[i].start, ts[i + 1].end, prefix));
        let mut depth = 1;
        i += 3;
        while depth > 0 {
            match ts.get(i)?.text {
                "{" => depth += 1,
                "}" => depth -= 1,
                _ => (),
            }
            i += 1;
        }
        if last {
            if ts.get(i)?.text != "}" {
                return None;
            }
            edits.push((ts[i].start, ts[i].end, String::new()));
            return Some(edits);
        }
    }
}

// AutoUI PLAN-118 exposes top-level fn/type declarations from legacy
// component packages. Ordinary source units retain their AGE visibility.
fn component_exports(source: &str) -> Result<String, String> {
    let mut depth = 0;
    let mut starts = Vec::new();
    for t in tokens(source)? {
        match t.text {
            "{" => depth += 1,
            "}" => depth -= 1,
            "fn" | "type"
                if depth == 0 && (t.start == 0 || source.as_bytes()[t.start - 1] == b'\n') =>
            {
                starts.push(t.start)
            }
            _ => (),
        }
    }
    let mut out = source.to_owned();
    for at in starts.into_iter().rev() {
        out.insert_str(at, "pub ");
    }
    Ok(out)
}
fn read(path: &Path) -> Result<String, String> {
    let mut src = String::new();
    fs::File::open(path)
        .and_then(|f| {
            f.take(crate::config::MAX_INPUT_BYTES as u64 + 1)
                .read_to_string(&mut src)
        })
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if src.len() > crate::config::MAX_INPUT_BYTES {
        return Err(format!("{} exceeds source limit", path.display()));
    }
    Ok(src)
}

// Direct widget package declarations can refer to folders inside the source
// root. A dependency outside that tree needs an explicit --package binding;
// source text must not grant arbitrary access to the build machine.
fn declared_components(src: &str) -> Result<Vec<(String, String)>, String> {
    let ts = tokens(src)?;
    let mut result = Vec::new();
    for slice in ts.windows(8) {
        let [a, b, c, d, name, e, path, f] = slice else {
            continue;
        };
        if (a.text, b.text, c.text, d.text, e.text, f.text)
            != ("use", "{", "package", ":", "from", "}")
        {
            continue;
        }
        if !identifier(name.text) {
            return Err(format!("bad component package {}", name.text));
        }
        let path: String = serde_json::from_str(path.text)
            .map_err(|_| format!("bad component path {}", path.text))?;
        result.push((name.text.to_owned(), path));
    }
    Ok(result)
}

fn package_sources(
    src: &Path,
    main: &str,
    version: &str,
    explicit: &BTreeMap<String, PathBuf>,
    components: &mut BTreeSet<String>,
) -> Result<Vec<PackageModuleInput>, String> {
    let root = src
        .canonicalize()
        .map_err(|e| format!("{}: {e}", src.display()))?;
    let mut dirs = explicit.clone();
    if dirs.insert(main.to_string(), root.clone()).is_some() {
        return Err(format!("duplicate entry package {main}"));
    }
    let mut seen = BTreeSet::new();
    let mut result = vec![];
    while let Some((package, dir)) = dirs
        .iter()
        .find(|(name, _)| !seen.contains(*name))
        .map(|(k, v)| (k.clone(), v.clone()))
    {
        seen.insert(package.clone());
        if package != main && dir.join("package.at").is_file() {
            components.insert(package.clone());
        }
        let mut paths = fs::read_dir(&dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .map(|p| p.map(|entry| entry.path()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        paths.sort();
        let mut pkg_version = version.to_string();
        if package != main {
            for metadata in ["package.at", "pac.at"] {
                let path = dir.join(metadata);
                if path.is_file() {
                    let text = read(&path)?;
                    if let Some(v) = text.lines().find_map(|l| l.trim().strip_prefix("version:")) {
                        pkg_version = v.trim().trim_matches('"').to_owned();
                        break;
                    }
                }
            }
        }
        let begin = result.len();
        for path in paths
            .into_iter()
            .filter(|p| p.extension().is_some_and(|s| s == "at"))
        {
            let id = path
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| identifier(s))
                .ok_or_else(|| format!("invalid module name {}", path.display()))?;
            if matches!(id, "package" | "pac") {
                continue;
            }
            let source = read(&path)?;
            for (name, raw) in declared_components(&source)? {
                if explicit.contains_key(&name) {
                    continue;
                }
                let sub = Path::new(&raw);
                if sub.components().any(|c| {
                    !matches!(
                        c,
                        std::path::Component::Normal(_) | std::path::Component::CurDir
                    )
                }) {
                    return Err(format!("bind external component {name} with --package {name}=<directory> (declared {raw})"));
                }
                let path = dir
                    .join(sub)
                    .canonicalize()
                    .map_err(|e| format!("component package {name}: {e}"))?;
                if !path.starts_with(&root) {
                    return Err(format!("bind external component {name} with --package"));
                }
                if dirs.get(&name).is_some_and(|p| p != &path) {
                    return Err(format!("conflicting source directories for {name}"));
                }
                dirs.insert(name, path);
            }
            let (owner, id) = if let Some((owner, prefix)) = package.split_once('.') {
                (owner.to_string(), format!("{prefix}.{id}"))
            } else {
                (package.clone(), id.to_string())
            };
            result.push(PackageModuleInput {
                package: owner,
                id,
                version: pkg_version.clone(),
                source,
                provider: None,
            });
        }
        if result.len() == begin {
            return Err(format!("no source modules for {package}"));
        }
    }
    Ok(result)
}

/// Build a checked, typed client using the same application-host transport
/// as AutoUI. The original API document, not the generated client, remains
/// the authored unit for the receipt. Only declared services can be linked.
fn attach_api(
    source: String,
    authored: &mut Vec<PackageModuleInput>,
    units: &mut Vec<PackageModuleInput>,
) -> Result<(), String> {
    use auto_api_contract::{targets::age, ApiContract, ApiExtractor};
    let api = ApiExtractor::new().extract_from_source(age::MODULE, &source)?;
    let contract = ApiContract::build(&api);
    let mut names = BTreeSet::new();
    for unit in units.iter() {
        if unit.package == age::PACKAGE && unit.id == age::MODULE {
            return Err("duplicate back::api, pass either --back-api or package modules".into());
        }
        if !unit.source.contains("back.api") {
            continue;
        }
        let key = format!("{}::{}", unit.package, unit.id);
        let tree = ace_core::source::item_tree::scan_module_item_tree(&key, &unit.source)
            .map_err(|_| format!("cannot scan backend imports of {key}"))?;
        let ts = tokens(&unit.source)?;
        for import in tree.uses {
            match import.module_path.as_slice() {
                [package, module] if package == age::PACKAGE && module == age::MODULE => {
                    if import.symbols.is_empty() {
                        let alias = import.alias.as_deref().unwrap_or(age::MODULE);
                        for w in ts.windows(4) {
                            if w[0].text == alias && w[1].text == "." && w[3].text == "(" {
                                names.insert(w[2].text.to_owned());
                            }
                        }
                    } else {
                        names.extend(import.symbols.iter().cloned());
                    }
                }
                [package, module, name] if package == age::PACKAGE && module == age::MODULE => {
                    names.insert(name.clone());
                }
                _ => (),
            }
        }
    }
    if names.is_empty() {
        return Err("no imports resolved for --back-api".into());
    }
    let (bindings, shapes) = age::render_client(&api, &contract, names, age::BackendTarget::App)?;
    age::share_record_declarations(
        units
            .iter_mut()
            .filter(|u| u.package != age::PACKAGE)
            .map(|u| &mut u.source),
        &shapes,
    );
    let input = PackageModuleInput {
        package: age::PACKAGE.to_string(),
        id: age::MODULE.to_string(),
        version: "1.0.0".into(),
        source,
        provider: None,
    };
    units.push(PackageModuleInput {
        source: bindings,
        ..input.clone()
    });
    authored.push(input);
    Ok(())
}

pub fn build(args: &[String]) -> Result<AcmodProduct, String> {
    let Some((src, args)) = args.split_first() else {
        return Err(USAGE.into());
    };
    let mut opts = BTreeMap::new();
    let mut libs = Vec::new();
    let mut dependencies = BTreeMap::new();
    let mut args = args.iter();
    while let Some(key) = args.next() {
        let value = match key.as_str() {
            "--release" | "--static" => "",
            "--package" => {
                let (name, dir) = args.next().ok_or(USAGE)?.split_once('=').ok_or(USAGE)?;
                if !name.split('.').all(identifier)
                    || dir.is_empty()
                    || dependencies
                        .insert(name.to_owned(), PathBuf::from(dir))
                        .is_some()
                {
                    return Err(format!("invalid or duplicate package {name}"));
                }
                continue;
            }
            "--support-lib" => {
                libs.push(PathBuf::from(args.next().ok_or(USAGE)?));
                continue;
            }
            "--entry" | "--version" | "--output" | "--overlay" | "--theme" | "--back-api" => {
                args.next().ok_or(USAGE)?.as_str()
            }
            _ => return Err(format!("unknown option {key}")),
        };
        if opts.insert(key.as_str(), value).is_some() {
            return Err(format!("duplicate option {key}"));
        }
    }
    if !opts.contains_key("--release") || !(1..=2).contains(&libs.len()) {
        return Err(USAGE.into());
    }
    let entry = *opts.get("--entry").ok_or(USAGE)?;
    let (package, root) = entry.split_once("::").ok_or(USAGE)?;
    let version = *opts.get("--version").ok_or(USAGE)?;
    if !identifier(package) || !identifier(root) || version.is_empty() {
        return Err(USAGE.into());
    }
    let out = Path::new(opts.get("--output").ok_or(USAGE)?);
    let theme = opts
        .get("--theme")
        .map(|p| Theme::load(Path::new(p)))
        .transpose()?;
    let overlay_src = opts
        .get("--overlay")
        .map(|p| read(Path::new(p)))
        .transpose()?;
    let overlay: Option<Overlay> = overlay_src
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|e| format!("overlay: {e}"))?;
    let mut components = BTreeSet::new();
    let mut authored = package_sources(
        Path::new(src),
        package,
        version,
        &dependencies,
        &mut components,
    )?;
    let mut units = Vec::new();
    let mut prepared = BTreeMap::new();
    for input in &authored {
        let mut unit = input.clone();
        if input.package != package && components.contains(&input.package) {
            unit.source = component_exports(&unit.source)?;
        }
        if input.package == package && input.id == root {
            if let Some(overlay) = &overlay {
                unit.source = inject(&unit.source, overlay)?;
            }
        }
        unit.source = prepare(&unit.source, theme.as_ref())?;
        units.push(unit);
    }
    if let Some(path) = opts.get("--back-api") {
        attach_api(read(Path::new(path))?, &mut authored, &mut units)
            .map_err(|e| format!("source.age.back-api: {path}: {e}"))?;
    }
    for unit in &units {
        if prepared
            .insert(
                format!("{}::{}", unit.package, unit.id),
                sha256_hex(unit.source.as_bytes()),
            )
            .is_some()
        {
            return Err(format!("duplicate module {}::{}", unit.package, unit.id));
        }
    }
    if !prepared.contains_key(entry) {
        return Err(format!("missing {entry}"));
    }
    let caps = [
        "ac.runtime.text.v1",
        "json.value/1",
        "ac.source.page-only-type-bridge/1",
        "http.client/1",
        "widget.editor/1",
        "widget.host/1",
        PACKAGES_CAPABILITY,
    ]
    .map(String::from);
    let support = libs
        .iter()
        .map(|lib| {
            fs::read(lib)
                .map(|b| sha256_hex(&b))
                .map_err(|e| format!("{}: {e}", lib.display()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let metadata = json!({
        "profile": "release", "target": "x86_64-pc-windows-msvc", "backend": "cranelift",
        "opt_level": "speed", "version": version, "support_sha256": support,
        "prepared_sha256": prepared, "theme_sha256": theme.map(|t| t.sha),
        "overlay_sha256": overlay_src.map(|s| sha256_hex(s.as_bytes()))
    });
    let info = BuildInfo {
        authored,
        metadata,
        static_link: opts.contains_key("--static"),
    };
    with_speed(info.static_link, || {
        super::build_package_inner(
            &units,
            entry,
            None,
            LegacyWidgetAlias::Accept,
            &caps,
            out,
            &libs,
            None,
            Some(&info),
        )
    })
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basename_is_private_and_respects_explicit_bindings() {
        let call = "fn leaf(p str) Str { return file_basename(p) }";
        let lowered = prepare(call, None).unwrap();
        assert_eq!(lowered, format!("{call}{BASENAME}"));
        assert_eq!(prepare(&lowered, None).unwrap(), lowered);
        for before in ["use custom: file_basename", "fn file_basename(p str) Str { return p }"] {
            let source = format!("{before}\n{call}");
            assert_eq!(prepare(&source, None).unwrap(), source);
        }
        for source in [
            "fn f(x str) Str { return utils.file_basename(x) }",
            "// file_basename(x)\nfn f() Str { return \"file_basename(x)\" }",
        ] {
            assert_eq!(prepare(source, None).unwrap(), source);
        }
    }

    #[test]
    fn lower_case_list_is_limited_to_unshadowed_list_literal_annotations() {
        let src = "var rows list = []\nlet names list = [\"x\"]\nvar list = []\nvar value list = load()\n";
        assert_eq!(prepare(src, None).unwrap(),
            "var rows List = []\nlet names List = [\"x\"]\nvar list = []\nvar value list = load()\n");
        for decl in [
            "use other: list",
            "type list { x int }",
            "use other.rows as list",
        ] {
            let source = format!("{decl}\n{src}");
            assert_eq!(prepare(&source, None).unwrap(), source);
        }
    }

    #[test]
    fn legacy_json_namespace_only_normalizes_bare_imports() {
        let rest = "fn t(x str) { let obj = json.parse(x) }\n// use auto.json\n";
        let source = format!("use auto.json\r\n{rest}");
        let normalized = prepare(&source, None).unwrap();
        assert_eq!(source.len(), normalized.len());
        assert_eq!(normalized, format!("             \r\n{rest}"));
        for import in [
            "pub use auto.json",
            "use auto.json as j",
            "use auto.json: parse",
            "use auto.json.parser",
            "use std.json",
        ] {
            assert_eq!(prepare(import, None).unwrap(), import);
        }
    }

    #[test]
    fn backend_authored_source_and_typed_client_are_distinct() {
        let api =
            "#[api(method = \"POST\", path = \"/api/cancel\")]\npub fn cancel() { server_cancel() }";
        let front = PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: "use back.api: cancel\nfn stop() Str { return cancel() }\n".into(),
            provider: None,
        };
        let mut authored = vec![front.clone()];
        let mut units = authored.clone();
        attach_api(api.into(), &mut authored, &mut units).unwrap();
        assert_eq!(authored[1].source, api);
        assert_eq!(units[1].package, "back");
        assert_eq!(units[1].id, "api");
        assert!(units[1].source.contains("auto:app:/api/cancel"));
        assert!(units[1].source.contains("Http.post_json("));
        assert!(!units[1].source.contains("server_cancel"));
        assert!(attach_api(api.into(), &mut authored, &mut units)
            .unwrap_err()
            .contains("duplicate"));
        let mut bad = vec![front];
        bad[0].source = "use back.api: absent\nfn stop() Str { return absent() }\n".into();
        assert!(attach_api(api.into(), &mut authored, &mut bad)
            .unwrap_err()
            .contains("undeclared"));
    }

    #[test]
    fn adapts_legacy_owned_locals_only() {
        let src = r#"fn copy(input str) str {
    // var ignore str = input
    var left str = "var ignore str"
    var right str = "你好"
    left = right
    if true {
        let right = input
        left = right
    }
    .left = right
    left = right.clone()
    var explicit Str = ""
    explicit = right
    return left
}"#;
        let expected = src
            .replace(") str {", ") Str {")
            .replace("var left str", "var left Str")
            .replace("var right str", "var right Str")
            .replacen("left = right\n", "left = right.clone()\n", 1);
        assert_eq!(prepare(src, None).unwrap(), expected);
    }

    #[test]
    fn keeps_unrelated_imports_and_rejects_unknown_theme() {
        let theme = Theme {
            package: "vendor".into(),
            module: "palettes".into(),
            exports: BTreeSet::from(["Sand".into(), "Sky".into()]),
            sha: String::new(),
        };
        let src = "use vendor.palettes: Sand, Sky // comment\nuse another.palettes: Sky\n";
        let got = prepare(src, Some(&theme)).unwrap();
        assert_eq!(got.len(), src.len());
        assert_eq!(got.trim_start(), "// comment\nuse another.palettes: Sky\n");
        assert_eq!(prepare(src, None).unwrap(), src);
        assert!(prepare("use vendor.palettes: Clay", Some(&theme)).is_err());
    }

    #[test]
    fn inserts_overlay_only_into_component_sections() {
        let source = "// msg { }\nwidget Example { model {} msg {} on {} }";
        let overlay = Overlay {
            model: "result int = 0".into(),
            msg: "Compute".into(),
            on: "Compute => { .result = 3 }".into(),
            ..Overlay::default()
        };
        let actual = inject(source, &overlay).unwrap();
        assert!(actual.starts_with("// msg { }\nwidget Example { model {\nresult int"));
        assert!(actual.contains("msg {\nCompute\n} on {\nCompute => { .result = 3 }"));
        assert!(inject("widget Empty {}", &overlay).is_err());
        assert!(serde_json::from_str::<Overlay>(r#"{"unexpected":1}"#).is_err());
    }

    #[test]
    fn package_speed_is_scoped_even_on_failure() {
        use cranelift_codegen::settings::OptLevel;
        assert!(!active());
        let result: Result<(), MnError> = with_speed(false, || {
            assert!(active());
            assert_eq!(isa()?.flags().opt_level(), OptLevel::Speed);
            Err(MnError::Infra("simulated failure".into()))
        });
        assert!(result.is_err());
        assert!(!active());
        assert_eq!(isa().unwrap().flags().opt_level(), OptLevel::None);
    }

    #[test]
    fn component_dependencies_and_dispatch_respect_scope() {
        let src="fn helper() int { return 1 }\ntype Exported {}\npub fn shown() {}\nwidget W {\nfn inner() {}\n}";
        assert_eq!(
            component_exports(src).unwrap(),
            format!(
                "pub {}",
                src.replacen("type Exported", "pub type Exported", 1)
            )
        );
        let deps = declared_components("widget Root { use { package: child from \"./widgets\" } }")
            .unwrap();
        assert_eq!(deps, vec![("child".to_string(), "./widgets".to_string())]);
        let original="fn f(m str) {\n is m {\n \"a\" -> { var text str = \"ok\" }\n \"b\" -> {}\n else -> {}\n }\n}";
        let adapted = prepare(original, None).unwrap();
        assert!(adapted.contains("if m == \"a\" { var text Str"));
        assert!(adapted.contains("else if m == \"b\" {}"));
        let unsupported = "fn f(m str) {\n is call(m) { \"a\" -> {} else -> {} }\n}";
        assert_eq!(prepare(unsupported, None).unwrap(), unsupported);
    }

    #[test]
    fn static_windows_packages_probe_every_stack_page() {
        use cranelift_codegen::settings::{OptLevel, ProbestackStrategy};
        with_speed(true, || {
            let target = isa()?;
            let flags = target.flags();
            assert_eq!(flags.opt_level(), OptLevel::Speed);
            assert!(flags.enable_probestack());
            assert_eq!(flags.probestack_strategy(), ProbestackStrategy::Inline);
            assert_eq!(flags.probestack_size_log2(), 12);
            Ok(())
        })
        .unwrap();
        assert!(!active());
    }

    #[test]
    fn package_rejects_missing_release_and_ambiguous_flags() {
        let args = [
            "front",
            "--support-lib",
            "a.lib",
            "--entry",
            "app::app",
            "--version",
            "1.0.0",
            "--output",
            "unused",
        ]
        .map(String::from);
        assert!(matches!(build(&args), Err(e) if e == USAGE));
        let mut duplicate = args.to_vec();
        duplicate.extend(["--release".into(), "--release".into()]);
        assert!(matches!(build(&duplicate), Err(e) if e.contains("duplicate option")));
    }
}
