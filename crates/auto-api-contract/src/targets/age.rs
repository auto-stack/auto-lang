//! Checked AGE client for AutoUI backend contracts. This target emits a
//! typed HTTP call surface. It never evaluates or strips backend function
//! bodies to produce local replacements.
use crate::{ApiContract, ApiModule, ApiType, EndpointContract, ParamSource, ResponseKind};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

pub const PACKAGE: &str = "back";
pub const MODULE: &str = "api";
pub const SCOPED_URL: &str = "auto:back:";
pub const APP_URL: &str = "auto:app:";

#[derive(Clone, Copy)]
pub enum BackendTarget {
    Scoped,
    App,
}

impl BackendTarget {
    fn prefix(self) -> &'static str {
        match self {
            Self::Scoped => SCOPED_URL,
            Self::App => APP_URL,
        }
    }
}

pub fn identifier(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

#[derive(Clone)]
pub enum JsonType {
    Int,
    /// PLAN-1134（T-03，F1134-01）：JSON 数字面。025 的 `Snapshot` 用
    /// `cpu float` / `cores []float`，此前整个端点被拒。
    Float,
    Bool,
    Text,
    Record(String),
    List(Box<JsonType>),
    Optional(Box<JsonType>),
}

impl JsonType {
    pub fn parse(ty: &str, records: &[ApiType]) -> Option<Self> {
        let ty = ty.trim();
        Some(match ty {
            "int" | "i32" => Self::Int,
            "float" | "f32" => Self::Float,
            "bool" => Self::Bool,
            "str" | "Str" | "String" => Self::Text,
            name if identifier(name) && records.iter().any(|record| record.name == name) => {
                Self::Record(name.into())
            }
            _ => {
                if let Some(inner) = ty.strip_prefix('?') {
                    Self::Optional(Box::new(Self::parse(inner, records)?))
                } else {
                    let inner = ty
                        .strip_prefix("[]")
                        .or_else(|| ty.strip_prefix("List<")?.strip_suffix('>'))?;
                    Self::List(Box::new(Self::parse(inner, records)?))
                }
            }
        })
    }

    fn spelling(&self) -> String {
        match self {
            Self::Int => "int".into(),
            Self::Float => "f32".into(),
            Self::Bool => "bool".into(),
            Self::Text => "Str".into(),
            Self::Record(name) => name.clone(),
            Self::List(inner) => format!("List<{}>", inner.spelling()),
            Self::Optional(inner) => format!("?{}", inner.spelling()),
        }
    }

    fn record_names(&self, names: &mut BTreeSet<String>) {
        match self {
            Self::Record(name) => {
                names.insert(name.clone());
            }
            Self::List(inner) | Self::Optional(inner) => inner.record_names(names),
            _ => {}
        }
    }
}

pub fn record_fields<'a>(
    records: &'a [ApiType],
    name: &str,
) -> Result<Vec<(&'a str, JsonType)>, String> {
    let mut matching = records.iter().filter(|record| record.name == name);
    let record = matching
        .next()
        .ok_or_else(|| format!("undeclared backend record `{name}`"))?;
    if matching.next().is_some() || record.alias_of.is_some() || record.fields.is_empty() {
        return Err(format!("unsupported checked backend record `{name}`"));
    }
    record
        .fields
        .iter()
        .map(|field| {
            let ty = JsonType::parse(&field.ty, records)
                .filter(|ty| !matches!(ty, JsonType::Optional(_)));
            match ty {
                Some(ty)
                    if identifier(&field.name) && !field.optional && field.default.is_none() =>
                {
                    Ok((field.name.as_str(), ty))
                }
                _ => Err(format!(
                    "unsupported checked backend field `{name}.{}`",
                    field.name
                )),
            }
        })
        .collect()
}

/// PLAN-1134（T-03）：请求体的记录必须是**有限**的——递归/自引用记录在请求
/// 侧无法安全物化成 JSON 形参（响应侧 `JsonDecoder` 同判，本节在生成前拒绝）。
fn request_record_is_finite(
    records: &[ApiType],
    name: &str,
    stack: &mut Vec<String>,
) -> Result<(), String> {
    if stack.iter().any(|seen| seen == name) {
        return Err(format!("recursive checked backend record `{name}`"));
    }
    stack.push(name.to_string());
    for (_, ty) in record_fields(records, name)? {
        if let JsonType::Record(inner) = ty {
            request_record_is_finite(records, &inner, stack)?;
        }
    }
    stack.pop();
    Ok(())
}

fn write_records(
    source: &mut String,
    records: &[ApiType],
    mut pending: BTreeSet<String>,
) -> Result<BTreeSet<String>, String> {
    let mut written = BTreeSet::new();
    while let Some(name) = pending.pop_first() {
        if !written.insert(name.clone()) {
            continue;
        }
        writeln!(source, "pub type {name} {{").unwrap();
        for (field, ty) in record_fields(records, &name)? {
            writeln!(source, "    {field} {}", ty.spelling()).unwrap();
            ty.record_names(&mut pending);
        }
        writeln!(source, "}}").unwrap();
    }
    Ok(written)
}

/// PLAN-1146（015）：记录类型的**同一性**。消费单元各自带着一份 `type Note { … }`
/// 副本时，`.notes = list_notes()` 两侧是两个同名异身的记录（`expected list,
/// found list`）。后端单元已经导出同名记录：已经从 `back.api` 导入其它名字、且
/// 自己的副本与后端记录**逐字段同构**（字段名同序；类型只差 `str`/`Str`、
/// `[]T`/`List<T>` 这类同义拼写）的单元改为导入它，并去掉副本。不同构的副本、
/// 没有导入后端的单元都不动。
pub fn share_record_declarations<'a>(
    units: impl IntoIterator<Item = &'a mut String>,
    shapes: &BTreeMap<String, Vec<(String, String)>>,
) {
    let prefix = format!("use {PACKAGE}.{MODULE}: ");
    for src in units {
        let mut lines: Vec<String> = src.split_inclusive('\n').map(str::to_string).collect();
        let Some(import_at) = lines.iter().position(|line| line.starts_with(&prefix)) else {
            continue;
        };
        fn bare(line: &str) -> &str {
            line.trim_end_matches(['\r', '\n']).trim_end()
        }
        // PLAN-1134（025 实证）：单元已经**从别的模块**导入同名类型时不动它——
        // 否则"删掉本地副本 + 加进 back.api 导入"会与该 `use` 构成
        // `source.module-duplicate-import`（025 的 `DiskInfo`：`types` 与
        // `back.api` 两侧同名记录）。
        let imported_elsewhere: Vec<String> = lines
            .iter()
            .filter(|line| line.trim_start().starts_with("use ") && !line.starts_with(&prefix))
            .flat_map(|line| {
                line.trim()
                    .split_once(':')
                    .map(|(_, list)| {
                        list.split(',')
                            .map(|name| name.trim().to_string())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
            })
            .collect();
        let mut shared: Vec<String> = Vec::new();
        for (record, shape) in shapes {
            if imported_elsewhere.iter().any(|name| name == record) {
                continue;
            }
            let Some(start) = lines
                .iter()
                .position(|line| bare(line) == format!("type {record} {{"))
            else {
                continue;
            };
            let Some(end) = (start + 1..lines.len()).find(|&k| bare(&lines[k]) == "}") else {
                continue;
            };
            if declared_shape(&lines[start + 1..end]) != *shape {
                continue;
            }
            lines.drain(start..=end);
            shared.push(record.clone());
        }
        if shared.is_empty() {
            continue;
        }
        let import = lines[import_at].clone();
        let tail = if import.ends_with('\n') { "\n" } else { "" };
        let mut names: Vec<String> = import[prefix.len()..]
            .trim_end_matches(['\r', '\n'])
            .split(',')
            .map(|name| name.trim().to_string())
            .filter(|name| !name.is_empty())
            .collect();
        for record in shared {
            if !names.contains(&record) {
                names.push(record);
            }
        }
        lines[import_at] = format!("{prefix}{}{tail}", names.join(", "));
        *src = lines.concat();
    }
}

/// `type R { … }` 体内的 `(字段名, 归一化类型)` 序列；注释与空行不计。
pub fn declared_shape(body: &[String]) -> Vec<(String, String)> {
    body.iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let name = parts.next()?;
            let ty = parts.next().unwrap_or("");
            Some((name.to_string(), normalize_declared_type(ty)))
        })
        .collect()
}

/// 声明文本的类型名归一：`str`/`Str`/`String` → `str`，`int`/`i32` → `int`，
/// `float`/`f32`/`f64` → `float`，`[]T`/`List<T>` → `list<T>`，`?T` → `opt<T>`；
/// 其余原样。
pub fn normalize_declared_type(ty: &str) -> String {
    let ty = ty.trim();
    if let Some(inner) = ty.strip_prefix('?') {
        return format!("opt<{}>", normalize_declared_type(inner));
    }
    if let Some(inner) = ty.strip_prefix("[]") {
        return format!("list<{}>", normalize_declared_type(inner));
    }
    if let Some(inner) = ty
        .strip_prefix("List<")
        .and_then(|rest| rest.strip_suffix('>'))
    {
        return format!("list<{}>", normalize_declared_type(inner));
    }
    match ty {
        "str" | "Str" | "String" => "str".to_string(),
        "int" | "i32" => "int".to_string(),
        "float" | "f32" | "f64" => "float".to_string(),
        other => other.to_string(),
    }
}

fn normalize_json_type(ty: &JsonType) -> String {
    match ty {
        JsonType::Int => "int".to_string(),
        JsonType::Float => "float".to_string(),
        JsonType::Bool => "bool".to_string(),
        JsonType::Text => "str".to_string(),
        JsonType::Record(name) => name.clone(),
        JsonType::List(inner) => format!("list<{}>", normalize_json_type(inner)),
        JsonType::Optional(inner) => format!("opt<{}>", normalize_json_type(inner)),
    }
}

/// 后端写出的各记录的 `(字段名, 归一化类型)` 序列。
fn backend_record_shapes(
    api: &[ApiType],
    written: &BTreeSet<String>,
) -> Result<BTreeMap<String, Vec<(String, String)>>, String> {
    let mut shapes = BTreeMap::new();
    for name in written {
        let shape = record_fields(api, name)?
            .into_iter()
            .map(|(field, ty)| (field.to_string(), normalize_json_type(&ty)))
            .collect();
        shapes.insert(name.clone(), shape);
    }
    Ok(shapes)
}

struct JsonDecoder<'a> {
    records: &'a [ApiType],
    next_local: usize,
}

impl JsonDecoder<'_> {
    fn decode(
        &mut self,
        source: &mut String,
        ty: &JsonType,
        wire: &str,
        indent: &str,
        record_stack: &mut Vec<String>,
    ) -> Result<String, String> {
        let local = format!("decoded{}", self.next_local);
        self.next_local += 1;
        match ty {
            JsonType::Record(name) => {
                if record_stack.contains(name) {
                    return Err(format!("recursive checked backend record `{name}`"));
                }
                record_stack.push(name.clone());
                let mut fields = Vec::new();
                for (field, ty) in record_fields(self.records, name)? {
                    let value = self.decode(
                        source,
                        &ty,
                        &format!("{wire}.{field}"),
                        indent,
                        record_stack,
                    )?;
                    fields.push(format!("{field}: {value}"));
                }
                record_stack.pop();
                writeln!(
                    source,
                    "{indent}let {local} {name} = {name} {{ {} }}",
                    fields.join(", ")
                )
                .unwrap();
            }
            JsonType::List(inner) => {
                let rows = format!("{local}_rows");
                let row = format!("{local}_row");
                writeln!(source, "{indent}let {rows} List = {wire}").unwrap();
                writeln!(source, "{indent}var {local} {} = []", ty.spelling()).unwrap();
                writeln!(source, "{indent}for {row} in {rows} {{").unwrap();
                let nested = format!("{indent}    ");
                let value = self.decode(source, inner, &row, &nested, record_stack)?;
                writeln!(source, "{nested}{local}.push({value})\n{indent}}}").unwrap();
            }
            JsonType::Optional(_) => return Err("nested optional checked backend response".into()),
            _ => {
                writeln!(source, "{indent}let {local} {} = {wire}", ty.spelling()).unwrap();
            }
        }
        Ok(local)
    }
}

/// Decode a named request object into the declared argument types in source
/// order, using the same record and collection representation as the client.
pub fn decode_backend_args(
    source: &mut String,
    endpoint: &EndpointContract,
    types: &[ApiType],
) -> Result<Vec<String>, String> {
    let indent = "            ";
    let mut decoder = JsonDecoder {
        records: types,
        next_local: 0,
    };
    endpoint
        .params
        .iter()
        .enumerate()
        .map(|(index, parameter)| {
            let ty = JsonType::parse(&parameter.declared_ty, types).ok_or_else(|| {
                format!(
                    "ACE/AV backend {}: unsupported type `{}` for `{}`",
                    endpoint.path, parameter.declared_ty, parameter.name
                )
            })?;
            let wire = format!("input.{}", parameter.name);
            if let JsonType::Optional(inner) = ty {
                let local = format!("optional{index}");
                writeln!(source, "{indent}var {local} ?{} = None", inner.spelling()).unwrap();
                writeln!(source, "{indent}if {wire} != nil {{").unwrap();
                let value =
                    decoder.decode(source, &inner, &wire, "                ", &mut Vec::new())?;
                writeln!(source, "{indent}    {local} = Some({value})\n{indent}}}").unwrap();
                Ok(local)
            } else {
                decoder.decode(source, &ty, &wire, indent, &mut Vec::new())
            }
        })
        .collect()
}

fn response_payload(endpoint: &EndpointContract) -> &str {
    let trimmed_resp = endpoint.response_decl.trim();
    if let Some(rest) = trimmed_resp.strip_prefix('~') {
        rest.trim()
    } else if let Some(inner) = trimmed_resp
        .strip_prefix("Future<")
        .and_then(|rest| rest.strip_suffix('>'))
    {
        inner.trim()
    } else {
        trimmed_resp
    }
}

pub fn optional_response_fields(
    route: &EndpointContract,
    types: &[ApiType],
) -> Result<Option<String>, String> {
    let Some(JsonType::Optional(inner)) = JsonType::parse(response_payload(route), types) else {
        return Ok(None);
    };
    let JsonType::Record(name) = *inner else {
        return Ok(None);
    };
    let fields = record_fields(types, &name)?
        .into_iter()
        .map(|(key, _)| format!("{key}: optional_result.{key}"))
        .collect::<Vec<_>>();
    Ok(Some(fields.join(", ")))
}

pub fn write_binding(
    source: &mut String,
    endpoint: &EndpointContract,
    types: &[ApiType],
    records: &mut BTreeSet<String>,
    target: BackendTarget,
) -> Result<(), String> {
    let name = &endpoint.fn_name;
    let unsupported = || format!("unsupported checked signature for `{name}`");
    let method = endpoint.method.as_str();
    let void_post = method == "POST" && endpoint.response == ResponseKind::Void;
    // PLAN-1134（T-02/T-03）：服务端声明 `T`、`~T` 或 `Future<T>` 都生成
    // **同一个单层 `~T`** UI 客户端（调用方 `.wait`；旧 parser 把 `~T` 记成
    // `Future<T>` 拼写）。
    let response_decl = response_payload(endpoint);
    if !identifier(name)
        || !matches!(method, "GET" | "POST" | "PUT" | "DELETE" | "PATCH")
        || (endpoint.response != ResponseKind::Json && !void_post)
    {
        return Err(unsupported());
    }
    let mut params = Vec::new();
    let mut fields = Vec::new();
    // GET/DELETE carry their non-path parameters as a query string, unless one
    // of them cannot be spelt there (see `payload_form` below).
    let query_only = matches!(method, "GET" | "DELETE");
    let mut as_query = query_only;
    let mut query: Vec<(String, String)> = Vec::new();
    for (index, param) in endpoint.params.iter().enumerate() {
        // PLAN-1134（T-03）：结构化请求体——记录形参按**它自己的类型**进客户端
        // 签名，JSON 体按服务端绑定器的既约形状 `{ <param>: <record> }` 投递
        // （后端 `bind_api_args_by_name` 按形参名取值，不认"整个体就是记录"）。
        // 递归/自引用记录在生成前具名拒；GET/DELETE 上的记录退回 payload 形。
        if let Some(JsonType::Record(record)) = JsonType::parse(&param.declared_ty, types)
            .filter(|_| param.source == ParamSource::Body && param.required)
        {
            request_record_is_finite(types, &record, &mut Vec::new()).map_err(|_| unsupported())?;
            params.push(format!("arg{index} {record}"));
            records.insert(record.clone());
            if !identifier(&param.name) {
                return Err(unsupported());
            }
            fields.push(format!("{}: arg{index}", param.name));
            if query_only {
                as_query = false;
            }
            continue;
        }
        // A `meta str` argument is the request-metadata convention the server
        // injects. The original Vue client sends it as a query key or body
        // field and never as a header, so the checked binding carries it the
        // same way and leaves its interpretation to the endpoint. A `str` path
        // parameter (`/api/articles/:slug`) is spelt into the URL.
        let ty = match (param.declared_ty.as_str(), param.required, param.source) {
            ("int" | "i32", true, ParamSource::Path | ParamSource::Query | ParamSource::Body) => {
                "int"
            }
            (
                "str" | "String",
                true,
                ParamSource::Path | ParamSource::Query | ParamSource::Body | ParamSource::Meta,
            ) => "str",
            ("bool", true, ParamSource::Query | ParamSource::Body) => "bool",
            // A required text-list body field (`tags []str`) is carried as a
            // checked text list and serialised as one JSON array field.
            ("[]str" | "List<str>", true, ParamSource::Body) => "List<Str>",
            _ => return Err(unsupported()),
        };
        // The checked profile can only spell `int` and text in a query string. A
        // bool or list parameter on GET/DELETE keeps the earlier JSON-payload
        // form instead, so an app that referenced such an endpoint still loads
        // (013's `remove_completed(done bool)`); that request is no more broken
        // than it was.
        if query_only && param.source != ParamSource::Path && matches!(ty, "bool" | "List<Str>") {
            as_query = false;
        }
        params.push(format!("arg{index} {ty}"));
        if param.source != ParamSource::Path {
            if !identifier(&param.name) {
                return Err(unsupported());
            }
            fields.push(format!("{}: arg{index}", param.name));
            let value = if ty == "int" {
                format!("arg{index}.to_string()")
            } else {
                format!("arg{index}")
            };
            query.push((param.name.clone(), value));
        }
    }
    let mut literal = format!("{}/api", target.prefix());
    let mut path = Vec::new();
    let segments = endpoint
        .path
        .strip_prefix("/api/")
        .ok_or_else(unsupported)?;
    let mut path_parameters = BTreeSet::new();
    for segment in segments.split('/') {
        if let Some(key) = segment
            .strip_prefix(':')
            .or_else(|| segment.strip_prefix('{')?.strip_suffix('}'))
        {
            let index = endpoint
                .params
                .iter()
                .position(|param| param.source == ParamSource::Path && param.name == key)
                .ok_or_else(unsupported)?;
            path_parameters.insert(index);
            literal.push('/');
            path.push(format!("{literal:?}"));
            // A text parameter is already URL text; an int is spelt.
            let declared = endpoint.params[index].declared_ty.trim();
            path.push(if matches!(declared, "int" | "i32") {
                format!("arg{index}.to_string()")
            } else {
                format!("arg{index}")
            });
            literal.clear();
        } else {
            if segment.is_empty()
                || !segment
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            {
                return Err(unsupported());
            }
            literal.push('/');
            literal.push_str(segment);
        }
    }
    if endpoint.params.iter().enumerate().any(|(index, param)| {
        param.source == ParamSource::Path && !path_parameters.contains(&index)
    }) {
        return Err(unsupported());
    }
    let result = if void_post {
        None
    } else {
        let result = JsonType::parse(response_decl, types).ok_or_else(unsupported)?;
        result.record_names(records);
        Some(result)
    };
    // PLAN-1146 (015 `search_notes(query str)`): a parameterised GET used to
    // append its JSON payload after `?`, which no real backend parses. The
    // parameters now travel as `?name=value&name=value`. The checked profile
    // has no URL encoding, so values are spelt as they are.
    if query_only && (query.is_empty() || !as_query) {
        literal.push('?');
    }
    if !literal.is_empty() {
        path.push(format!("{literal:?}"));
    }
    for (position, (key, value)) in query.iter().enumerate() {
        if !as_query {
            break;
        }
        let separator = if position == 0 { '?' } else { '&' };
        path.push(format!("{:?} + {value}", format!("{separator}{key}=")));
    }
    let path = path.join(" + ");
    let params = params.join(", ");
    let fields = fields.join(", ");
    // PLAN-1134（T-02）：UI 客户端声明 `~T`——调用方显式 `.wait`，服务内部
    // 用原始声明类型。运行时值仍在客户端体内由 `Http` 车道挂起/续跑产出。
    if let Some(result) = &result {
        writeln!(source, "pub fn {name}({params}) ~{} {{", result.spelling()).unwrap();
    } else {
        writeln!(source, "pub fn {name}({params}) Str {{").unwrap();
    }
    writeln!(source, "    let url = {path}").unwrap();
    if !as_query {
        if fields.is_empty() {
            writeln!(source, "    let payload = \"{{}}\"").unwrap();
        } else {
            writeln!(source, "    let payload = json.stringify({{{fields}}})").unwrap();
        }
    }
    let Some(result) = result else {
        // An action endpoint can acknowledge an empty body. Its caller only
        // needs to observe the HTTP operation and any transport failure.
        // The widget MIR profile excludes Unit. Keep the transport's raw
        // string (possibly empty) without inventing a JSON response type.
        writeln!(source, "    return Http.post_json(url, payload)\n}}").unwrap();
        return Ok(());
    };
    let url = if as_query { "url" } else { "url + payload" };
    match method {
        "GET" => writeln!(source, "    let wire = Http.get_json({url})").unwrap(),
        "POST" => writeln!(
            source,
            "    let wire = json.parse(Http.post_json(url, payload))"
        )
        .unwrap(),
        "PUT" => writeln!(
            source,
            "    let wire = json.parse(Http.put_json(url, payload))"
        )
        .unwrap(),
        "PATCH" => writeln!(
            source,
            "    let wire = json.parse(Http.patch_json(url, payload))"
        )
        .unwrap(),
        "DELETE" => writeln!(source, "    let wire = json.parse(Http.delete({url}))").unwrap(),
        _ => unreachable!(),
    };
    let mut decoder = JsonDecoder {
        records: types,
        next_local: 0,
    };
    if let JsonType::Optional(inner) = result {
        // PLAN-1097 T-03b: the generated contract returns `~?T` (a future of
        // the optional), so a bare `None` has no expected type and the binder
        // rejects it. Bind the annotated optional first; the async return
        // wrapper takes it like the `Some(decoded)` return below.
        writeln!(source, "    let none_value ?{} = None", inner.spelling()).unwrap();
        writeln!(source, "    if wire == nil {{ return none_value }}").unwrap();
        let value = decoder.decode(source, &inner, "wire", "    ", &mut Vec::new())?;
        writeln!(source, "    return Some({value})\n}}").unwrap();
    } else {
        let value = decoder.decode(source, &result, "wire", "    ", &mut Vec::new())?;
        writeln!(source, "    return {value}\n}}").unwrap();
    }
    Ok(())
}

pub type RecordShapes = BTreeMap<String, Vec<(String, String)>>;

/// Generate only the selected API names, retaining transitive record shapes.
/// Unsupported services must be rejected before the host can dispatch them.
pub fn render_client(
    api: &ApiModule,
    contract: &ApiContract,
    names: BTreeSet<String>,
    target: BackendTarget,
) -> Result<(String, RecordShapes), String> {
    let mut bindings = String::new();
    let mut records = BTreeSet::new();
    for name in names {
        if api.types.iter().any(|record| record.name == name) {
            records.insert(name);
            continue;
        }
        let mut matches = contract
            .endpoints
            .iter()
            .filter(|endpoint| endpoint.fn_name == name);
        let endpoint = matches
            .next()
            .ok_or_else(|| format!("undeclared endpoint `{name}`"))?;
        if matches.next().is_some() {
            return Err(format!("ambiguous endpoint `{name}`"));
        }
        if api
            .endpoints
            .iter()
            .filter(|decl| decl.fn_name == name)
            .any(|decl| decl.params.iter().any(|param| param.default.is_some()))
        {
            return Err(format!("unsupported checked signature for `{name}`"));
        }
        write_binding(&mut bindings, endpoint, &api.types, &mut records, target)?;
    }
    let written = write_records(&mut bindings, &api.types, records)?;
    let shapes = backend_record_shapes(&api.types, &written)?;
    Ok((bindings, shapes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ApiExtractor;

    fn client(
        source: &str,
        name: &str,
        target: BackendTarget,
    ) -> Result<(String, RecordShapes), String> {
        let api = ApiExtractor::new().extract_from_source(MODULE, source)?;
        render_client(
            &api,
            &ApiContract::build(&api),
            BTreeSet::from([name.to_string()]),
            target,
        )
    }

    #[test]
    fn scoped_action_and_app_record_call_real_transport() {
        let api = r#"pub type Month = { year: int }
#[api(method = "GET", path = "/api/month")]
pub fn current() Month {
    return backend_calendar()
}
#[api(method = "POST", path = "/api/cancel")]
pub fn cancel() {}
"#;
        let (scoped, _) = client(api, "cancel", BackendTarget::Scoped).unwrap();
        assert_eq!(scoped, "pub fn cancel() Str {\n    let url = \"auto:back:/api/cancel\"\n    let payload = \"{}\"\n    return Http.post_json(url, payload)\n}\n");
        let (app, shapes) = client(api, "current", BackendTarget::App).unwrap();
        assert!(app.contains("\"auto:app:/api/month?\"") && app.contains("Http.get_json("));
        assert!(!app.contains("backend_calendar") && !app.contains("/api/cancel"));
        assert_eq!(shapes["Month"], vec![("year".into(), "int".into())]);
    }

    #[test]
    fn reject_unknown_endpoint_and_unrepresentable_wire_signature() {
        let api = r#"#[api(method = "GET", path = "/api/show")]
pub fn show(meta List<int>) int { return 0 }
"#;
        assert!(client(api, "missing", BackendTarget::App)
            .unwrap_err()
            .contains("undeclared"));
        assert!(client(api, "show", BackendTarget::App).is_err());
    }
}
