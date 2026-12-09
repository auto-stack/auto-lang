use crate::ace_config::{
    AceConfigOutcome, AceConfigRequest, ConfigContext, ConfigEngineChoice, ConfigValue,
};
use crate::eval_config_with_ace;
use crate::AutoResult;
use auto_val::Obj;
use auto_val::{AutoPath, AutoStr, Node, Value};
use std::path::Path;
use std::path::PathBuf;

pub struct AutoConfigReader {
    args: Obj,
}

impl AutoConfigReader {
    pub fn new() -> Self {
        Self { args: Obj::new() }
    }

    pub fn skip_check(self) -> Self {
        // No-op in AutoVM mode (skip_check was an Interpreter feature)
        self
    }

    pub fn args(mut self, args: &Obj) -> Self {
        self.args = args.clone();
        self
    }

    pub fn parse(&mut self, code: impl Into<AutoStr>) -> AutoResult<AutoConfig> {
        AutoConfig::from_code(code.into(), &self.args)
    }

    pub fn read(&mut self, path: impl Into<PathBuf>) -> AutoResult<AutoConfig> {
        let path = path.into();
        let content = std::fs::read_to_string(&path).map_err(|e| {
            format!(
                "Failed to read config file {}: {}",
                path.to_str().unwrap(),
                e
            )
        })?;
        self.parse(content)
    }
}

pub struct AutoConfig {
    pub code: String,
    pub root: Node,
    pub args: Obj,
}

impl AutoConfig {
    pub fn read(path: &Path) -> AutoResult<Self> {
        Self::from_file(path, &Obj::default())
    }

    pub fn from_file(path: &Path, args: &Obj) -> AutoResult<Self> {
        let content = std::fs::read_to_string(path).map_err(|e| {
            format!(
                "Failed to read config file {}: {}",
                path.to_str().unwrap(),
                e
            )
        })?;
        Self::from_code(content, args)
    }

    pub fn new(code: impl Into<String>) -> AutoResult<Self> {
        Self::from_code(code, &Obj::new())
    }

    pub fn save(&mut self, path: &AutoPath) -> AutoResult<()> {
        let contents = self.root.contents();
        std::fs::write(path.path(), contents.join("\n"))
            .map_err(|e| format!("Failed to write file: {}", e))?;
        Ok(())
    }

    pub fn from_code(code: impl Into<String>, args: &Obj) -> AutoResult<Self> {
        let code = code.into();
        if args.iter().all(|(_, v)| is_ace_scalar(v)) {
            let context = config_context_from_args(args)?;
            let request = AceConfigRequest {
                source: code.as_str(),
                virtual_path: "<config>",
                context: &context,
                limits: crate::ace_config::ConfigEvalLimits::default(),
                cancel: None,
            };
            let report = eval_config_with_ace(&request);
            match &report.outcome {
                AceConfigOutcome::HostFailure { code: err_code, .. }
                    if err_code == "ace.host/executor-unregistered" => {}
                _ => return Self::project_ace_report(code, args, report),
            }
        }
        Self::from_code_ast(code, args)
    }

    /// Parse a configuration document with an **explicit** engine choice.
    ///
    /// `LegacyVm` is retired in PLAN-1317 (`ace.config/vm-retired`);
    /// `AceAv` evaluates through the installed ACE executor.
    pub fn from_code_with_engine(
        code: impl Into<String>,
        args: &Obj,
        engine: ConfigEngineChoice,
    ) -> AutoResult<Self> {
        let code = code.into();
        match engine {
            ConfigEngineChoice::LegacyVm => Err(crate::error::AutoError::Msg(
                "ace.config/vm-retired: legacy AutoVM config engine retired by PLAN-1317"
                    .to_string(),
            )),
            ConfigEngineChoice::AceAv => Self::from_code_ace(code, args, "<config>"),
        }
    }

    /// Read and parse a configuration file with an explicit engine choice.
    pub fn from_file_with_engine(
        path: &Path,
        args: &Obj,
        engine: ConfigEngineChoice,
    ) -> AutoResult<Self> {
        match engine {
            ConfigEngineChoice::LegacyVm => Err(crate::error::AutoError::Msg(
                "ace.config/vm-retired: legacy AutoVM config engine retired by PLAN-1317"
                    .to_string(),
            )),
            ConfigEngineChoice::AceAv => {
                let code = std::fs::read_to_string(path).map_err(|e| {
                    format!("Failed to read config file {}: {}", path.display(), e)
                })?;
                Self::from_code_ace(code, args, &path.display().to_string())
            }
        }
    }

    fn from_code_ast(code: String, args: &Obj) -> AutoResult<Self> {
        let root = config_ast::eval_config_ast(&code, args)?;
        Ok(Self {
            code,
            root,
            args: args.clone(),
        })
    }

    /// The ACE configuration path: explicit request → owned document → the
    /// legacy consumer shape. No legacy evaluation exists on this path.
    fn from_code_ace(code: String, args: &Obj, virtual_path: &str) -> AutoResult<Self> {
        let context = config_context_from_args(args)?;
        let request = AceConfigRequest {
            source: code.as_str(),
            virtual_path,
            context: &context,
            limits: crate::ace_config::ConfigEvalLimits::default(),
            cancel: None,
        };
        let report = eval_config_with_ace(&request);
        Self::project_ace_report(code, args, report)
    }

    fn project_ace_report(
        code: String,
        args: &Obj,
        report: crate::ace_config::AceConfigReport,
    ) -> AutoResult<Self> {
        match report.outcome {
            AceConfigOutcome::Success { document, .. } => {
                let root = document.to_auto_val_node().map_err(|e| {
                    crate::error::AutoError::Msg(format!("configuration projection failed: {e}"))
                })?;
                Ok(Self {
                    code,
                    root,
                    args: args.clone(),
                })
            }
            AceConfigOutcome::Diagnostic {
                stage, code, message, ..
            } => Err(crate::error::AutoError::Msg(format!(
                "ace.diagnostic/{stage}/{code}: {message}"
            ))),
            AceConfigOutcome::Denied { code, message } => Err(crate::error::AutoError::Msg(
                format!("{code}: {message}"),
            )),
            AceConfigOutcome::ResourceDenied { kind, message } => Err(
                crate::error::AutoError::Msg(format!("ace.resource/{kind}: {message}")),
            ),
            AceConfigOutcome::Cancelled => Err(crate::error::AutoError::Msg(
                "ace.config/cancelled: the configuration evaluation observed cancellation"
                    .to_string(),
            )),
            AceConfigOutcome::HostFailure { code, message } => Err(crate::error::AutoError::Msg(
                format!("{code}: {message}"),
            )),
        }
    }
    pub fn name(&self) -> AutoStr {
        self.root.get_prop("name").to_astr()
    }

    pub fn version(&self) -> AutoStr {
        self.root.get_prop("version").to_astr()
    }

    pub fn to_xml(&self) -> AutoStr {
        AutoStr::new()
    }

    // pub fn eval(&mut self, code: impl Into<AutoStr>) -> Value {
    // self.interpreter.eval(code.into().as_str())
    // }
}

/// 后端类型
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BackendType {
    Vue,
    Jet,
    Tauri,
    Gpui,
    Iced,
    Arkts,
    Cangjie,
    Godot,
    Rust,
    Vm,
    Vscode,
}

impl BackendType {
    /// 从字符串解析后端类型
    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "vue" => Some(Self::Vue),
            "jet" => Some(Self::Jet),
            "tauri" => Some(Self::Tauri),
            "gpui" => Some(Self::Gpui),
            "iced" => Some(Self::Iced),
            "arkts" | "ark" => Some(Self::Arkts),
            "cangjie" => Some(Self::Cangjie),
            "godot" => Some(Self::Godot),
            "rust" => Some(Self::Rust),
            "vm" => Some(Self::Vm),
            // PLAN-690 T-04：remote = vm 前端 + remote 帧载荷（headless
            // iced 宿主轨）——main.rs render-queue 臂 RenderMode::Remote
            // 分岔，auto-man 侧按 vm 前端解析（帧模式不属 BackendType）。
            "remote" => Some(Self::Vm),
            "vscode" => Some(Self::Vscode),
            _ => None,
        }
    }

    /// 获取输出目录名
    pub fn output_dir(&self) -> &'static str {
        match self {
            Self::Vue => "vue",
            Self::Jet => "jet",
            Self::Tauri => "tauri",
            Self::Gpui => "gpui",
            Self::Iced => "iced",
            Self::Arkts => "arkts",
            Self::Cangjie => "cangjie",
            Self::Godot => "godot",
            Self::Rust => "back",
            Self::Vm => "vm",
            Self::Vscode => "vscode",
        }
    }

    /// 获取后端类型名称字符串
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Vue => "vue",
            Self::Jet => "jet",
            Self::Tauri => "tauri",
            Self::Gpui => "gpui",
            Self::Iced => "iced",
            Self::Arkts => "arkts",
            Self::Cangjie => "cangjie",
            Self::Godot => "godot",
            Self::Rust => "rust",
            Self::Vm => "vm",
            Self::Vscode => "vscode",
        }
    }

    /// 返回所有可用的后端类型
    pub fn all_variants() -> Vec<BackendType> {
        vec![
            Self::Vue,
            Self::Jet,
            Self::Tauri,
            Self::Gpui,
            Self::Iced,
            Self::Arkts,
            Self::Cangjie,
            Self::Godot,
            Self::Rust,
            Self::Vm,
            Self::Vscode,
        ]
    }
}

/// 后端配置（单后端或多后端）
#[derive(Debug, Clone, PartialEq)]
pub enum BackendConfig {
    /// 单后端：整个项目都是同一种类型
    Single(BackendType),
    /// 多前端：多个前端框架（如 vue + tauri）
    Multi(Vec<BackendType>),
    /// 前后端分离
    Split {
        front: Vec<BackendType>,
        back: BackendType,
    },
}

impl BackendConfig {
    /// 从字符串解析
    pub fn parse(s: &str) -> Option<Self> {
        BackendType::from_str(s).map(Self::Single)
    }

    /// 从 Value 解析（支持对象形式和数组形式）
    /// - 字符串: backend: "vue"
    /// - 数组: backend: ["vue", "tauri"] (多个前端框架)
    /// - 对象: backend: { front: "vue", back: "rust" }
    pub fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Str(s) => Self::parse(&s),
            Value::Array(arr) => {
                // 数组形式：backend: ["vue", "tauri"]
                let frontends: Vec<BackendType> = arr
                    .iter()
                    .filter_map(|v| match v {
                        Value::Str(s) => BackendType::from_str(&s),
                        _ => None,
                    })
                    .collect();
                if frontends.len() == 1 {
                    Some(Self::Single(frontends[0].clone()))
                } else if !frontends.is_empty() {
                    Some(Self::Multi(frontends))
                } else {
                    None
                }
            }
            Value::Obj(obj) => {
                let front = obj.get("front").and_then(|v| match v {
                    Value::Str(s) => BackendType::from_str(&s).map(|t| vec![t]),
                    Value::Array(arr) => Some(
                        arr.iter()
                            .filter_map(|v| match v {
                                Value::Str(s) => BackendType::from_str(&s),
                                _ => None,
                            })
                            .collect(),
                    ),
                    _ => None,
                });
                let back = obj.get("back").and_then(|v| match v {
                    Value::Str(s) => BackendType::from_str(&s),
                    _ => None,
                });
                match (front, back) {
                    (Some(f), Some(b)) => Some(Self::Split { front: f, back: b }),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// 获取所有前端后端类型
    pub fn frontends(&self) -> Vec<&BackendType> {
        match self {
            Self::Single(t) => vec![t],
            Self::Multi(types) => types.iter().collect(),
            Self::Split { front, .. } => front.iter().collect(),
        }
    }

    /// 获取后端类型
    pub fn backend(&self) -> Option<&BackendType> {
        match self {
            Self::Single(_) => None,
            Self::Multi(_) => None,
            Self::Split { back, .. } => Some(back),
        }
    }
}

// ── Plan 061:外部后端(契约定位统一帮助函数)─────────────────────────────
// 供 auto-man(gen/server 编排)与 ui_gen(SSE 接线)共用:前端项目无本地
// back/ 目录时,经 pac.at `back: { project }` 解析到外部后端项目的 api.at。

/// 读项目 pac.at 的外部后端目录(pac.at `back: { project: "../x" }` 对象
/// 形式;裸字符串 `back: "../x"` 兼容)。相对路径相对项目根解析。
/// None = 无 pac.at / 无配置 / 解析失败。
pub fn external_backend_dir(project_dir: &Path) -> Option<std::path::PathBuf> {
    let pac = project_dir.join("pac.at");
    if !pac.is_file() {
        return None;
    }
    // 探针参数与 Automan::parse_pac 一致(port=win32 占位,Config 求值用)。
    let mut probe = Obj::new();
    probe.set("port", Value::Str(AutoStr::from("win32")));
    let cfg = AutoConfig::from_file(&pac, &probe).ok()?;
    let dir = match cfg.root.get_prop("back") {
        Value::Obj(obj) => obj
            .get("project")
            .map(|v| v.to_astr().trim().to_string())
            .filter(|s| !s.is_empty())?,
        v => {
            let s = v.to_astr().trim().to_string();
            if s.is_empty() {
                return None;
            }
            s
        }
    };
    let p = project_dir.join(dir);
    Some(p.canonicalize().unwrap_or(p))
}

/// 统一契约文件定位:src/back/api.at → back/api.at → 外部后端 <project>/api.at。
/// 三个读取点(gen 的 generate_api / SSE 的 resolve_stream_endpoints /
/// --server=vm)共用,保证外部后端配置对全部启动/生成形态生效。
pub fn resolve_back_api(project_dir: &Path) -> Option<std::path::PathBuf> {
    let local = [
        project_dir.join("src").join("back").join("api.at"),
        project_dir.join("back").join("api.at"),
    ];
    if let Some(p) = local.iter().find(|p| p.is_file()) {
        return Some(p.clone());
    }
    let api = external_backend_dir(project_dir)?.join("api.at");
    api.is_file().then_some(api)
}

/// PLAN-627: 模块形态 `use back.api`（无符号清单）的函数名枚举——读
/// [`resolve_back_api`] 定位的契约文件，收集 `#[api]` 注解 fn 名。契约
/// 缺席/解析失败返回空（solo 或残缺工程静默降级，宽容读取纪律）。
pub fn api_contract_fn_names(project_dir: &Path) -> Vec<String> {
    let Some(api_path) = resolve_back_api(project_dir) else {
        return Vec::new();
    };
    let Ok(code) = std::fs::read_to_string(&api_path) else {
        return Vec::new();
    };
    let Ok(ast) = crate::Parser::from(code.as_str()).parse() else {
        return Vec::new();
    };
    ast.stmts
        .iter()
        .filter_map(|stmt| match stmt {
            crate::ast::Stmt::Fn(f) if f.api_attrs.is_some() => Some(f.name.to_string()),
            _ => None,
        })
        .collect()
}

/// PLAN-627: 前端 .at 路径形态的 [`api_contract_fn_names`]——兼容两种
/// 布局（`<root>/app.at` 与 `<root>/src/front/*.at`），向上至多三层寻
/// `src/back/api.at` 命中层为工程根（外部后端 `back: { project }` 形态
/// 的模块形态枚举暂不支持——现网消费者均为符号形态，按需再补）。
pub fn api_contract_fn_names_for_front(front_at: &Path) -> Vec<String> {
    let mut ancestor = front_at.parent();
    for _ in 0..3 {
        let Some(dir) = ancestor else { break };
        if dir.join("src").join("back").join("api.at").is_file()
            || dir.join("back").join("api.at").is_file()
        {
            return api_contract_fn_names(dir);
        }
        ancestor = dir.parent();
    }
    Vec::new()
}

/// Build the explicit configuration context from the injected arguments.
///
/// The arguments are the configuration context (`port`, `kernel`, …), not
/// script argv; the environment snapshot, source root, module bundle, schema
/// and grants stay explicitly empty until a caller supplies them.
fn config_context_from_args(args: &Obj) -> AutoResult<ConfigContext> {
    let mut context = ConfigContext::empty();
    for (key, value) in args.iter() {
        let name = key
            .name()
            .map(|n| n.to_string())
            .unwrap_or_else(|| format!("{key:?}"));
        context.args.push((name, config_value_from_auto_val(value)?));
    }
    Ok(context)
}

/// Tag an `auto_val` argument into the owned configuration value model.
/// Variants with no exact configuration representation are refused by name.
fn config_value_from_auto_val(value: &Value) -> AutoResult<ConfigValue> {
    Ok(match value {
        Value::Nil => ConfigValue::Null,
        Value::Bool(v) => ConfigValue::Bool(*v),
        Value::Byte(v) => ConfigValue::U64(*v as u64),
        Value::U8(v) => ConfigValue::U64(*v as u64),
        Value::I8(v) => ConfigValue::I64(*v as i64),
        Value::Int(v) => ConfigValue::I64(*v as i64),
        Value::Uint(v) => ConfigValue::U64(*v as u64),
        Value::USize(v) => ConfigValue::U64(*v as u64),
        Value::I64(v) => ConfigValue::I64(*v),
        Value::Float(v) | Value::Double(v) => ConfigValue::f64(*v),
        Value::Char(c) => ConfigValue::Char(*c),
        Value::Str(s) => ConfigValue::Text(s.as_str().to_string()),
        Value::String(s) => ConfigValue::Text(s.as_str().to_string()),
        Value::Array(items) | Value::Block(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items.iter() {
                out.push(config_value_from_auto_val(item)?);
            }
            ConfigValue::List(out)
        }
        Value::Obj(obj) => {
            let mut entries = Vec::with_capacity(obj.len());
            for (key, item) in obj.iter() {
                let name = key
                    .name()
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| format!("{key:?}"));
                entries.push((name, config_value_from_auto_val(item)?));
            }
            ConfigValue::Object(entries)
        }
        other => {
            return Err(crate::error::AutoError::Msg(format!(
                "config.context/unsupported-argument: {other:?} has no configuration value tag"
            )))
        }
    })
}

fn is_ace_scalar(value: &Value) -> bool {
    matches!(
        value,
        Value::Bool(_)
            | Value::Char(_)
            | Value::Str(_)
            | Value::String(_)
            | Value::Int(_)
            | Value::Uint(_)
            | Value::I8(_)
            | Value::U8(_)
            | Value::Byte(_)
            | Value::I64(_)
            | Value::USize(_)
    )
}

mod config_ast {
    use crate::ast::{Arg, Body, Expr, Key, Node as AstNode, Pair, Stmt};
    use crate::AutoResult;
    use auto_val::{Node as ValNode, Obj, Op, Value};
    use std::collections::{HashMap, HashSet};

    pub(super) fn eval_config_ast(code: &str, args: &Obj) -> AutoResult<ValNode> {
        let mut parser = crate::parser::Parser::from(code);
        parser.compile_dest = crate::parser::CompileDest::Config;
        if let Some(port) = args.get_str("port") {
            parser.define_config_globals(port.as_str());
        }
        parser.skip_check = true;
        let ast = parser.parse()?;

        let mut env: HashMap<String, Value> = HashMap::new();
        env.insert("on".to_string(), Value::Bool(true));
        env.insert("off".to_string(), Value::Bool(false));
        let mut injected = HashSet::new();
        for (key, value) in args.iter() {
            let name = key
                .name()
                .map(|n| n.to_string())
                .unwrap_or_else(|| format!("{key:?}"));
            env.insert(name.clone(), value.clone());
            injected.insert(name);
        }

        let mut root = ValNode::new("root");
        for stmt in &ast.stmts {
            apply_stmt_to_node(stmt, &mut root, &mut env, &injected)?;
        }
        Ok(root)
    }

    fn apply_stmt_to_node(
        stmt: &Stmt,
        out: &mut ValNode,
        env: &mut HashMap<String, Value>,
        injected: &HashSet<String>,
    ) -> AutoResult<()> {
        match stmt {
            Stmt::EmptyLine(_) | Stmt::Comment(_) | Stmt::Use(_) => {}
            Stmt::Expr(Expr::Pair(pair)) => {
                let (k, v) = eval_pair(pair, env)?;
                out.set_prop(k.as_str(), v.clone());
                if !injected.contains(&k) {
                    env.insert(k, v);
                }
            }
            Stmt::Store(store) => {
                let v = eval_expr(&store.expr, env)?;
                if !injected.contains(store.name.as_str()) {
                    env.insert(store.name.to_string(), v);
                }
            }
            Stmt::Node(child) | Stmt::Expr(Expr::Node(child)) => {
                out.add_kid(eval_ast_node(child, env, injected)?);
            }
            Stmt::Block(body) => {
                for inner in &body.stmts {
                    apply_stmt_to_node(inner, out, env, injected)?;
                }
            }
            Stmt::If(if_stmt) => {
                for br in &if_stmt.branches {
                    if eval_expr(&br.cond, env)?.to_bool() {
                        for inner in &br.body.stmts {
                            apply_stmt_to_node(inner, out, env, injected)?;
                        }
                        return Ok(());
                    }
                }
                if let Some(body) = &if_stmt.else_ {
                    for inner in &body.stmts {
                        apply_stmt_to_node(inner, out, env, injected)?;
                    }
                }
            }
            Stmt::Expr(expr) => match eval_expr(expr, env)? {
                Value::Node(kid) => out.add_kid(*kid),
                Value::Obj(obj) => {
                    for (k, v) in obj.iter() {
                        if let Some(name) = k.name() {
                            out.set_prop(name, v.clone());
                            let name_s = name.to_string();
                            if !injected.contains(&name_s) {
                                env.insert(name_s, v.clone());
                            }
                        }
                    }
                }
                Value::Pair(k, v) => {
                    out.set_prop(k, *v);
                }
                _ => {}
            },
            _ => {}
        }
        Ok(())
    }

    fn eval_body(body: &Body, env: &mut HashMap<String, Value>) -> AutoResult<Value> {
        let mut last = Value::Nil;
        for stmt in &body.stmts {
            last = match stmt {
                Stmt::EmptyLine(_) | Stmt::Comment(_) | Stmt::Use(_) => Value::Nil,
                Stmt::Expr(Expr::Pair(pair)) => {
                    let (k, v) = eval_pair(pair, env)?;
                    Value::pair(k, v)
                }
                Stmt::Expr(expr) => eval_expr(expr, env)?,
                Stmt::Node(node) => Value::node(eval_ast_node(node, env, &HashSet::new())?),
                Stmt::Store(store) => {
                    let v = eval_expr(&store.expr, env)?;
                    env.insert(store.name.to_string(), v);
                    Value::Nil
                }
                Stmt::Block(inner) => eval_body(inner, env)?,
                Stmt::If(if_stmt) => {
                    let mut out = Value::Nil;
                    let mut matched = false;
                    for br in &if_stmt.branches {
                        if eval_expr(&br.cond, env)?.to_bool() {
                            out = eval_body(&br.body, env)?;
                            matched = true;
                            break;
                        }
                    }
                    if !matched {
                        if let Some(el) = &if_stmt.else_ {
                            out = eval_body(el, env)?;
                        }
                    }
                    out
                }
                _ => Value::Nil,
            };
        }
        Ok(last)
    }

    fn eval_ast_node(
        ast_node: &AstNode,
        env: &mut HashMap<String, Value>,
        injected: &HashSet<String>,
    ) -> AutoResult<ValNode> {
        let mut out = ValNode::new(ast_node.name.as_str());
        let mut identity: Option<String> = if !ast_node.id.is_empty() {
            Some(ast_node.id.to_string())
        } else {
            None
        };

        let mut next_arg = 0usize;
        for arg in &ast_node.args.args {
            match arg {
                Arg::Pos(expr) => {
                    let v = eval_expr(expr, env)?;
                    if next_arg == 0 {
                        if let Value::Str(ref s) = v {
                            identity.get_or_insert_with(|| s.as_str().to_string());
                        }
                    }
                    out.set_prop(format!("_arg{next_arg}"), v);
                    next_arg += 1;
                }
                Arg::Pair(k, expr) => {
                    let v = eval_expr(expr, env)?;
                    out.set_prop(k.as_str(), v);
                }
                Arg::Name(name) => {
                    let s = name.to_string();
                    if next_arg == 0 {
                        identity.get_or_insert_with(|| s.clone());
                    }
                    out.set_prop(format!("_arg{next_arg}"), Value::str(s));
                    next_arg += 1;
                }
            }
        }
        if let Some(id) = identity {
            out.id = id.into();
        }

        for stmt in &ast_node.body.stmts {
            apply_stmt_to_node(stmt, &mut out, env, injected)?;
        }
        Ok(out)
    }

    fn eval_pair(pair: &Pair, env: &mut HashMap<String, Value>) -> AutoResult<(String, Value)> {
        let val = eval_expr(&pair.value, env)?;
        let key = match &pair.key {
            Key::NamedKey(name) => name.to_string(),
            Key::StrKey(s) => s.to_string(),
            Key::IntKey(i) => i.to_string(),
            Key::BoolKey(b) => b.to_string(),
        };
        Ok((key, val))
    }

    fn val_to_f64(v: &Value) -> f64 {
        match v {
            Value::Int(i) => *i as f64,
            Value::Uint(u) => *u as f64,
            Value::I64(i) => *i as f64,
            Value::I8(i) => *i as f64,
            Value::U8(u) | Value::Byte(u) => *u as f64,
            Value::USize(u) => *u as f64,
            Value::Float(f) => *f,
            Value::Double(d) => *d,
            Value::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            _ => 0.0,
        }
    }

    fn eval_expr(expr: &Expr, env: &mut HashMap<String, Value>) -> AutoResult<Value> {
        match expr {
            Expr::Nil | Expr::Null | Expr::None => Ok(Value::Nil),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Int(i) => Ok(Value::Int(*i)),
            Expr::I8(i) => Ok(Value::Int(*i as i32)),
            Expr::U8(u) | Expr::Byte(u) => Ok(Value::Int(*u as i32)),
            Expr::Uint(u) => Ok(Value::Uint(*u)),
            Expr::I64(i) => Ok(Value::I64(*i)),
            Expr::U64(u) => Ok(Value::I64(*u as i64)),
            Expr::Float(f, _) => Ok(Value::Float(*f)),
            Expr::Double(d, _) => Ok(Value::Double(*d)),
            Expr::Char(c) => Ok(Value::Char(*c)),
            Expr::Str(s) | Expr::CStr(s) => Ok(Value::Str(s.clone())),
            Expr::Ident(name) | Expr::GenName(name) => Ok(env
                .get(name.as_str())
                .cloned()
                .unwrap_or_else(|| Value::Str(name.clone()))),
            Expr::Dot(object, field) => {
                let base = eval_expr(object, env)?;
                let key = field.as_str();
                Ok(match base {
                    Value::Obj(obj) => obj.get(key).unwrap_or(Value::Nil),
                    Value::Node(node) => node.get_prop(key),
                    Value::Array(arr) if key == "len" => Value::Int(arr.len() as i32),
                    Value::Str(s) if key == "len" => Value::Int(s.len() as i32),
                    Value::String(s) if key == "len" => Value::Int(s.len() as i32),
                    _ => Value::Nil,
                })
            }
            Expr::FStr(fstr) => {
                let mut rendered = String::new();
                for part in &fstr.parts {
                    let val = eval_expr(part, env)?;
                    match val {
                        Value::Str(s) => rendered.push_str(s.as_str()),
                        Value::String(s) => rendered.push_str(s.as_str()),
                        Value::Nil => {}
                        other => rendered.push_str(other.to_astr().as_str()),
                    }
                }
                Ok(Value::str(rendered))
            }
            Expr::Array(items) => {
                let mut arr = auto_val::Array::new();
                for item in items {
                    arr.push(eval_expr(item, env)?);
                }
                Ok(Value::Array(arr))
            }
            Expr::Object(pairs) => {
                let mut obj = Obj::new();
                for p in pairs {
                    let (k, v) = eval_pair(p, env)?;
                    obj.set(k, v);
                }
                Ok(Value::obj(obj))
            }
            Expr::Pair(pair) => {
                let (k, v) = eval_pair(pair, env)?;
                Ok(Value::pair(k, v))
            }
            Expr::Node(node) => Ok(Value::node(eval_ast_node(node, env, &HashSet::new())?)),
            Expr::Block(body) => eval_body(body, env),
            Expr::Unary(op, inner) => {
                let v = eval_expr(inner, env)?;
                match op {
                    Op::Sub => Ok(match v {
                        Value::Int(i) => Value::Int(-i),
                        Value::I64(i) => Value::I64(-i),
                        Value::Float(f) => Value::Float(-f),
                        Value::Double(d) => Value::Double(-d),
                        other => auto_val::sub(Value::Int(0), other),
                    }),
                    Op::Not | Op::Bang => Ok(Value::Bool(!v.to_bool())),
                    other => Err(crate::error::AutoError::Msg(format!(
                        "Unsupported unary op {other:?} in AutoConfig"
                    ))),
                }
            }
            Expr::Bina(lhs, op, rhs) => {
                let l = eval_expr(lhs, env)?;
                let r = eval_expr(rhs, env)?;
                Ok(match op {
                    Op::Add => auto_val::add(l, r),
                    Op::Sub => auto_val::sub(l, r),
                    Op::Mul => auto_val::mul(l, r),
                    Op::Div => {
                        if val_to_f64(&r) == 0.0 {
                            return Err(crate::error::AutoError::Msg("division by zero".into()));
                        }
                        auto_val::div(l, r)
                    }
                    Op::Mod => {
                        if val_to_f64(&r) == 0.0 {
                            return Err(crate::error::AutoError::Msg("division by zero".into()));
                        }
                        auto_val::mod_(l, r)
                    }
                    Op::Eq => Value::Bool(l == r),
                    Op::Neq => Value::Bool(l != r),
                    Op::Lt => Value::Bool(val_to_f64(&l) < val_to_f64(&r)),
                    Op::Le => Value::Bool(val_to_f64(&l) <= val_to_f64(&r)),
                    Op::Gt => Value::Bool(val_to_f64(&l) > val_to_f64(&r)),
                    Op::Ge => Value::Bool(val_to_f64(&l) >= val_to_f64(&r)),
                    Op::And => Value::Bool(l.to_bool() && r.to_bool()),
                    Op::Or => Value::Bool(l.to_bool() || r.to_bool()),
                    other => {
                        return Err(crate::error::AutoError::Msg(format!(
                            "Unsupported binary op {other:?} in AutoConfig"
                        )))
                    }
                })
            }
            Expr::If(if_stmt) => {
                for br in &if_stmt.branches {
                    if eval_expr(&br.cond, env)?.to_bool() {
                        return eval_body(&br.body, env);
                    }
                }
                match &if_stmt.else_ {
                    Some(body) => eval_body(body, env),
                    None => Ok(Value::Nil),
                }
            }
            other => Err(crate::error::AutoError::Msg(format!(
                "Unsupported expression in AutoConfig: {other}"
            ))),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use auto_val::{Obj, Value};

    // Plan 375: an Object arg injected via `from_code` must be readable inside
    // the config via `${obj.field}`. Reproduces SCU001's `dep osal { kernel:
    // kernel_config }` → osal's `dep("kernel") { port: `${kernel.port}` }` chain.
    #[test]
    fn test_injected_object_arg_field_access() {
        let mut args = Obj::new();
        let mut kobj = Obj::new();
        kobj.set("port", Value::str("IAR/ARM_CM4F"));
        kobj.set("heap", Value::str("heap_4"));
        args.set("kernel", Value::Obj(Box::new(kobj)));

        // Child config: a default `kernel` Pair (must NOT override the injected
        // arg), then a dep node whose prop reads `${kernel.port}`.
        let code = r#"
kernel: { port: "msvc/x64", heap: "heap_5" }
dep("kernel") {
    port: `${kernel.port}`
    heap: `${kernel.heap}`
}
"#;
        let cfg = AutoConfig::from_code(code, &args).unwrap();
        // Find the dep("kernel") kid and read its `port` prop.
        let mut got = String::new();
        for (_, kid) in cfg.root.kids_iter() {
            if let auto_val::Kid::Node(n) = kid {
                got = n.get_prop("port").to_astr().as_str().to_string();
            }
        }
        assert_eq!(
            got, "IAR/ARM_CM4F",
            "injected kernel.port must override the default; got {:?}",
            got
        );
    }

    #[test]
    fn test_injected_bool_arg() {
        let mut args = Obj::new();
        args.set("use_rtt", Value::Bool(true));
        let code = r#"
use_rtt: false
dep("log") {
    use_rtt: use_rtt
}
"#;
        let cfg = AutoConfig::from_code(code, &args).unwrap();
        let mut got = Value::Nil;
        for (_, kid) in cfg.root.kids_iter() {
            if let auto_val::Kid::Node(n) = kid {
                got = n.get_prop("use_rtt");
            }
        }
        assert_eq!(got, Value::Bool(true), "injected bool must propagate");
    }

    // Plan 013: `on`/`off` are built-in config globals (true/false) so manifest
    // toggles like pac.at `shadcn: off` evaluate instead of aborting the whole
    // config with "Undefined variable".
    #[test]
    fn test_on_off_builtin_config_globals() {
        let cfg = AutoConfig::from_code("shadcn: off\nfeature_x: on\n", &Obj::new()).unwrap();
        assert_eq!(cfg.root.get_prop("shadcn"), Value::Bool(false));
        assert_eq!(cfg.root.get_prop("feature_x"), Value::Bool(true));

        // Absent toggle → no prop (caller applies its own default).
        let cfg = AutoConfig::from_code("name: \"x\"\n", &Obj::new()).unwrap();
        assert!(!cfg.root.has_prop("shadcn"));

        // Quoted strings and real booleans still work as before.
        let cfg = AutoConfig::from_code("shadcn: \"off\"\n", &Obj::new()).unwrap();
        assert_eq!(cfg.root.get_prop("shadcn").to_astr().as_str(), "off");
        let cfg = AutoConfig::from_code("shadcn: false\n", &Obj::new()).unwrap();
        assert_eq!(cfg.root.get_prop("shadcn"), Value::Bool(false));
    }

    // Plan 014: pac.at `default_classes: off` evaluates through the same
    // built-in on/off globals as `shadcn` (Bool(false) / Str("off")).
    #[test]
    fn test_default_classes_config_toggle() {
        let cfg = AutoConfig::from_code("default_classes: off\n", &Obj::new()).unwrap();
        assert_eq!(cfg.root.get_prop("default_classes"), Value::Bool(false));

        let cfg = AutoConfig::from_code("default_classes: \"off\"\n", &Obj::new()).unwrap();
        assert_eq!(
            cfg.root.get_prop("default_classes").to_astr().as_str(),
            "off"
        );

        let cfg = AutoConfig::from_code("name: \"x\"\n", &Obj::new()).unwrap();
        assert!(!cfg.root.has_prop("default_classes"));
    }
}
