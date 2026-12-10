//! PLAN-1240: the public ACE template evaluation bridge ([`eval_template`]).
//!
//! Renders text templates with embedded Auto control flow and interpolations
//! through the ordinary Auto ACE lane (`SourceProfile::Auto` + `ConsoleCapture`
//! + `ace_av_core::av::execute_sched`) with zero legacy `Interpreter` /
//! `AutoInterpreter` fallback.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use ace_av::console_host::ConsoleCapture;
use ace_av_core::av::{execute_sched, CancelFlag, ExecLimits};
use ace_av_core::mir::MirModule;
use auto_host_runtime::{AceOutcome, AceSpan};

/// Engine identifier reported on every successful [`TemplateReport`].
pub const TEMPLATE_ENGINE_ID: &str = "av";

const DEFAULT_WALL: Duration = Duration::from_secs(10);

/// Structured data value bound into an ACE template evaluation environment.
#[derive(Debug, Clone, PartialEq)]
pub enum TemplateValue {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Vec<TemplateValue>),
    Obj(Vec<(String, TemplateValue)>),
}

/// Request to render a text template with ACE.
#[derive(Debug, Clone)]
pub struct TemplateRequest<'a> {
    pub template: &'a str,
    pub note: char,
    pub bindings: Vec<(String, TemplateValue)>,
    pub wall: Option<Duration>,
    pub cancel: Option<Arc<AtomicBool>>,
}

impl<'a> TemplateRequest<'a> {
    pub fn new(template: &'a str) -> Self {
        Self {
            template,
            note: '$',
            bindings: Vec::new(),
            wall: None,
            cancel: None,
        }
    }

    pub fn with_note(mut self, note: char) -> Self {
        self.note = note;
        self
    }

    pub fn with_binding(
        mut self,
        name: impl Into<String>,
        value: TemplateValue,
    ) -> Self {
        self.bindings.push((name.into(), value));
        self
    }

    pub fn with_bindings(
        mut self,
        bindings: impl IntoIterator<Item = (String, TemplateValue)>,
    ) -> Self {
        self.bindings.extend(bindings);
        self
    }

    pub fn with_wall(mut self, wall: Duration) -> Self {
        self.wall = Some(wall);
        self
    }

    pub fn with_cancel(mut self, cancel: Arc<AtomicBool>) -> Self {
        self.cancel = Some(cancel);
        self
    }
}

/// Rendered template output and provenance receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateReport {
    pub output: String,
    pub engine: &'static str,
    pub legacy_dispatches: u64,
}

/// Fail-closed diagnostic returned when binding, flipping, compiling, or
/// running a template fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateError {
    pub stage: String,
    pub code: String,
    pub message: String,
    pub span: Option<AceSpan>,
}

impl TemplateError {
    fn new(
        stage: impl Into<String>,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            stage: stage.into(),
            code: code.into(),
            message: message.into(),
            span: None,
        }
    }
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}:{}] {}", self.stage, self.code, self.message)
    }
}

impl std::error::Error for TemplateError {}

// ---------------------------------------------------------------------------
// Identifier validation & schema-unified prelude generation
// ---------------------------------------------------------------------------

fn is_auto_keyword(ident: &str) -> bool {
    matches!(
        ident,
        "fn" | "let"
            | "var"
            | "mut"
            | "if"
            | "else"
            | "for"
            | "in"
            | "while"
            | "loop"
            | "break"
            | "continue"
            | "return"
            | "type"
            | "enum"
            | "spec"
            | "ext"
            | "use"
            | "pub"
            | "as"
            | "is"
            | "true"
            | "false"
            | "nil"
            | "and"
            | "or"
            | "not"
            | "match"
            | "struct"
    )
}

fn validate_ident(name: &str, kind: &str) -> Result<(), TemplateError> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return Err(TemplateError::new(
            "bind",
            "ace.template/invalid-binding",
            format!("{kind} name cannot be empty"),
        ));
    };
    if !(first.is_ascii_alphabetic() || first == '_')
        || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        || is_auto_keyword(name)
    {
        return Err(TemplateError::new(
            "bind",
            "ace.template/invalid-binding",
            format!("{kind} `{name}` is not a valid Auto identifier"),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TplType {
    Bool,
    Int,
    I64,
    Float,
    Str,
    List(Box<TplType>),
    Record(usize),
}

#[derive(Debug, Clone)]
struct RecordSchema {
    name: String,
    fields: Vec<(String, TplType)>,
}

struct SchemaBuilder {
    records: Vec<RecordSchema>,
    helpers: Vec<String>,
}

impl SchemaBuilder {
    fn new() -> Self {
        Self {
            records: Vec::new(),
            helpers: Vec::new(),
        }
    }

    fn infer_value(&mut self, val: &TemplateValue, ctx: &str) -> Result<TplType, TemplateError> {
        match val {
            TemplateValue::Nil | TemplateValue::Str(_) => Ok(TplType::Str),
            TemplateValue::Bool(_) => Ok(TplType::Bool),
            TemplateValue::Int(n) => {
                if i32::try_from(*n).is_ok() {
                    Ok(TplType::Int)
                } else {
                    Ok(TplType::I64)
                }
            }
            TemplateValue::Float(f) => {
                if !f.is_finite() {
                    return Err(TemplateError::new(
                        "bind",
                        "ace.template/non-finite-float",
                        format!("binding `{ctx}` contains a non-finite float"),
                    ));
                }
                Ok(TplType::Float)
            }
            TemplateValue::List(items) => {
                let refs: Vec<&TemplateValue> = items.iter().collect();
                self.infer_list(&refs, ctx)
            }
            TemplateValue::Obj(entries) => {
                let refs: Vec<&[(String, TemplateValue)]> = vec![entries.as_slice()];
                self.infer_record_group(&refs, ctx)
            }
        }
    }

    fn infer_list(
        &mut self,
        items: &[&TemplateValue],
        ctx: &str,
    ) -> Result<TplType, TemplateError> {
        let non_nil: Vec<&TemplateValue> = items
            .iter()
            .copied()
            .filter(|v| !matches!(v, TemplateValue::Nil))
            .collect();
        if non_nil.is_empty() {
            return Ok(TplType::List(Box::new(TplType::Str)));
        }
        if non_nil
            .iter()
            .all(|v| matches!(v, TemplateValue::Obj(_)))
        {
            let objs: Vec<&[(String, TemplateValue)]> = non_nil
                .iter()
                .map(|v| match v {
                    TemplateValue::Obj(entries) => entries.as_slice(),
                    _ => unreachable!(),
                })
                .collect();
            let rec_ty = self.infer_record_group(&objs, ctx)?;
            return Ok(TplType::List(Box::new(rec_ty)));
        }
        if non_nil.iter().all(|v| matches!(v, TemplateValue::List(_))) {
            let mut flattened: Vec<&TemplateValue> = Vec::new();
            for v in non_nil {
                if let TemplateValue::List(inner) = v {
                    flattened.extend(inner.iter());
                }
            }
            let inner_ty = self.infer_list(&flattened, ctx)?;
            return Ok(TplType::List(Box::new(inner_ty)));
        }
        if non_nil
            .iter()
            .any(|v| matches!(v, TemplateValue::Obj(_) | TemplateValue::List(_)))
        {
            return Err(TemplateError::new(
                "bind",
                "ace.template/heterogeneous-list",
                format!("list `{ctx}` mixes object/list values with scalars"),
            ));
        }

        let mut acc: Option<TplType> = None;
        for v in non_nil {
            let ty = self.infer_value(v, ctx)?;
            acc = Some(match acc {
                None => ty,
                Some(prev) => self.unify_scalar(prev, ty, ctx)?,
            });
        }
        Ok(TplType::List(Box::new(acc.unwrap_or(TplType::Str))))
    }

    fn infer_record_group(
        &mut self,
        objs: &[&[(String, TemplateValue)]],
        ctx: &str,
    ) -> Result<TplType, TemplateError> {
        let mut key_order: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for obj in objs {
            for (k, _) in *obj {
                validate_ident(k, &format!("field in `{ctx}`"))?;
                if seen.insert(k.clone()) {
                    key_order.push(k.clone());
                }
            }
        }

        let mut fields = Vec::with_capacity(key_order.len());
        for key in key_order {
            let mut vals: Vec<&TemplateValue> = Vec::new();
            for obj in objs {
                if let Some((_, v)) = obj.iter().rev().find(|(k, _)| k == &key) {
                    vals.push(v);
                }
            }
            let field_ctx = format!("{ctx}.{key}");
            let ty = self.infer_unified_values(&vals, &field_ctx)?;
            fields.push((key, ty));
        }

        if fields.is_empty() {
            fields.push(("_empty".to_string(), TplType::Bool));
        }
        let id = self.records.len();
        let name = format!("__TplRec{id}");
        self.records.push(RecordSchema { name, fields });
        Ok(TplType::Record(id))
    }

    fn infer_unified_values(
        &mut self,
        vals: &[&TemplateValue],
        ctx: &str,
    ) -> Result<TplType, TemplateError> {
        let non_nil: Vec<&TemplateValue> = vals
            .iter()
            .copied()
            .filter(|v| !matches!(v, TemplateValue::Nil))
            .collect();
        if non_nil.is_empty() {
            return Ok(TplType::Str);
        }
        if non_nil
            .iter()
            .all(|v| matches!(v, TemplateValue::Obj(_)))
        {
            let objs: Vec<&[(String, TemplateValue)]> = non_nil
                .iter()
                .map(|v| match v {
                    TemplateValue::Obj(entries) => entries.as_slice(),
                    _ => unreachable!(),
                })
                .collect();
            return self.infer_record_group(&objs, ctx);
        }
        if non_nil.iter().all(|v| matches!(v, TemplateValue::List(_))) {
            let mut flattened: Vec<&TemplateValue> = Vec::new();
            for v in non_nil {
                if let TemplateValue::List(inner) = v {
                    flattened.extend(inner.iter());
                }
            }
            return self.infer_list(&flattened, ctx);
        }
        if non_nil
            .iter()
            .any(|v| matches!(v, TemplateValue::Obj(_) | TemplateValue::List(_)))
        {
            return Err(TemplateError::new(
                "bind",
                "ace.template/heterogeneous-field",
                format!("field `{ctx}` mixes object/list values with scalars"),
            ));
        }

        let mut acc: Option<TplType> = None;
        for v in non_nil {
            let ty = self.infer_value(v, ctx)?;
            acc = Some(match acc {
                None => ty,
                Some(prev) => self.unify_scalar(prev, ty, ctx)?,
            });
        }
        Ok(acc.unwrap_or(TplType::Str))
    }

    fn unify_scalar(&self, a: TplType, b: TplType, ctx: &str) -> Result<TplType, TemplateError> {
        if a == b {
            return Ok(a);
        }
        match (a, b) {
            (TplType::Int, TplType::I64) | (TplType::I64, TplType::Int) => Ok(TplType::I64),
            (TplType::Int | TplType::I64, TplType::Float)
            | (TplType::Float, TplType::Int | TplType::I64) => Ok(TplType::Float),
            (left, right) => Err(TemplateError::new(
                "bind",
                "ace.template/heterogeneous-type",
                format!("incompatible types in `{ctx}`: {left:?} vs {right:?}"),
            )),
        }
    }

    fn type_name(&self, ty: &TplType) -> String {
        match ty {
            TplType::Bool => "bool".to_string(),
            TplType::Int => "int".to_string(),
            TplType::I64 => "i64".to_string(),
            TplType::Float => "f32".to_string(),
            TplType::Str => "str".to_string(),
            TplType::List(inner) => format!("List<{}>", self.type_name(inner)),
            TplType::Record(id) => self.records[*id].name.clone(),
        }
    }

    fn emit_records(&self) -> String {
        let mut out = String::new();
        for rec in &self.records {
            out.push_str(&format!("type {} {{\n", rec.name));
            for (field, ty) in &rec.fields {
                out.push_str(&format!("    {field} {}\n", self.type_name(ty)));
            }
            out.push_str("}\n");
        }
        out
    }

    fn emit_literal(&mut self, val: &TemplateValue, ty: &TplType) -> String {
        match (val, ty) {
            (TemplateValue::Nil, _) => self.emit_default(ty),
            (TemplateValue::Bool(b), TplType::Bool) => b.to_string(),
            (TemplateValue::Int(n), TplType::Int) => n.to_string(),
            (TemplateValue::Int(n), TplType::I64) => format!("{n}i64"),
            (TemplateValue::Int(n), TplType::Float) => format!("{n}.0"),
            (TemplateValue::Float(f), TplType::Float) => format_float(*f),
            (TemplateValue::Str(s), TplType::Str) => escape_auto_str(s),
            (TemplateValue::List(items), TplType::List(inner)) => {
                if items.is_empty() {
                    format!("List<{}>.new()", self.type_name(inner))
                } else if items.len() > 4
                    || matches!(**inner, TplType::Record(_) | TplType::List(_))
                {
                    let inner_ty = self.type_name(inner);
                    let list_ty = self.type_name(ty);
                    let mut elem_calls = Vec::with_capacity(items.len());
                    for item in items {
                        let expr = self.emit_literal(item, inner);
                        if matches!(**inner, TplType::Record(_) | TplType::List(_)) {
                            let el_id = self.helpers.len();
                            let el_fn = format!("__tpl_el_{el_id}");
                            self.helpers.push(format!(
                                "fn {el_fn}() {inner_ty} {{\n    return {expr}\n}}\n"
                            ));
                            elem_calls.push(format!("{el_fn}()"));
                        } else {
                            elem_calls.push(expr);
                        }
                    }
                    let list_id = self.helpers.len();
                    let list_fn = format!("__tpl_list_{list_id}");
                    let mut body = format!(
                        "fn {list_fn}() {list_ty} {{\n    var xs = List<{inner_ty}>.new()\n"
                    );
                    for call in elem_calls {
                        body.push_str(&format!("    xs.push({call})\n"));
                    }
                    body.push_str("    return xs\n}\n");
                    self.helpers.push(body);
                    format!("{list_fn}()")
                } else {
                    let mut parts = Vec::with_capacity(items.len());
                    for item in items {
                        parts.push(self.emit_literal(item, inner));
                    }
                    format!("[{}]", parts.join(", "))
                }
            }
            (TemplateValue::Obj(entries), TplType::Record(id)) => {
                let rec_name = self.records[*id].name.clone();
                let fields_spec = self.records[*id].fields.clone();
                let map: BTreeMap<&str, &TemplateValue> = entries
                    .iter()
                    .map(|(k, v)| (k.as_str(), v))
                    .collect();
                let mut fields_out = Vec::with_capacity(fields_spec.len());
                for (field, fty) in &fields_spec {
                    let rendered = match map.get(field.as_str()) {
                        Some(v) => self.emit_literal(v, fty),
                        None => self.emit_default(fty),
                    };
                    fields_out.push(rendered);
                }
                format!("{rec_name}({})", fields_out.join(", "))
            }
            _ => self.emit_default(ty),
        }
    }

    fn emit_default(&self, ty: &TplType) -> String {
        match ty {
            TplType::Bool => "false".to_string(),
            TplType::Int => "0".to_string(),
            TplType::I64 => "0i64".to_string(),
            TplType::Float => "0.0".to_string(),
            TplType::Str => "\"\"".to_string(),
            TplType::List(inner) => format!("List<{}>.new()", self.type_name(inner)),
            TplType::Record(id) => {
                let rec = &self.records[*id];
                let fields_out: Vec<String> = rec
                    .fields
                    .iter()
                    .map(|(_, fty)| self.emit_default(fty))
                    .collect();
                format!("{}({})", rec.name, fields_out.join(", "))
            }
        }
    }
}

fn format_float(f: f64) -> String {
    let s = f.to_string();
    if s.contains('.') || s.contains('e') || s.contains('E') {
        s
    } else {
        format!("{s}.0")
    }
}

fn escape_auto_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn build_prelude(
    bindings: &[(String, TemplateValue)],
) -> Result<(String, String, HashSet<String>, HashSet<String>), TemplateError> {
    if bindings.is_empty() {
        return Ok((String::new(), String::new(), HashSet::new(), HashSet::new()));
    }
    let mut builder = SchemaBuilder::new();
    let mut lowered: Vec<(&str, TplType, &TemplateValue)> = Vec::with_capacity(bindings.len());
    let mut bool_bindings = HashSet::new();
    let mut empty_list_bindings = HashSet::new();
    let mut seen = HashSet::new();
    for (name, val) in bindings {
        validate_ident(name, "binding")?;
        if !seen.insert(name.as_str()) {
            return Err(TemplateError::new(
                "bind",
                "ace.template/duplicate-binding",
                format!("duplicate binding `{name}`"),
            ));
        }
        let ty = builder.infer_value(val, name)?;
        if ty == TplType::Bool {
            bool_bindings.insert(name.clone());
        }
        if matches!(val, TemplateValue::List(items) if items.iter().all(|v| matches!(v, TemplateValue::Nil)))
        {
            empty_list_bindings.insert(name.clone());
        }
        lowered.push((name.as_str(), ty, val));
    }

    let mut types_and_helpers = builder.emit_records();
    let mut stmts = String::new();
    for (name, ty, val) in lowered {
        let ty_name = builder.type_name(&ty);
        let lit = builder.emit_literal(val, &ty);
        stmts.push_str(&format!("let {name} {ty_name} = {lit}\n"));
    }
    for helper in &builder.helpers {
        types_and_helpers.push_str(helper);
    }
    Ok((types_and_helpers, stmts, bool_bindings, empty_list_bindings))
}

// ---------------------------------------------------------------------------
// Template flipping (text + control lines -> ordinary Auto print statements)
// ---------------------------------------------------------------------------

enum LinePart {
    Literal(String),
    Expr(String),
}

fn scan_braced_expr(chars: &[char], start: usize) -> Result<(String, usize), TemplateError> {
    let mut depth = 1usize;
    let mut i = start;
    let mut expr = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;

    while i < chars.len() {
        let ch = chars[i];
        if let Some(q) = quote {
            expr.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match ch {
            '"' | '\'' => {
                quote = Some(ch);
                expr.push(ch);
            }
            '{' => {
                depth += 1;
                expr.push(ch);
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    if expr.trim().is_empty() {
                        return Err(TemplateError::new(
                            "flip",
                            "ace.template/empty-expr",
                            "empty template interpolation `${}` / `@{}` is not allowed",
                        ));
                    }
                    return Ok((expr, i + 1));
                }
                expr.push(ch);
            }
            _ => expr.push(ch),
        }
        i += 1;
    }

    Err(TemplateError::new(
        "flip",
        "ace.template/unclosed-expr",
        "unclosed template interpolation `{...`",
    ))
}

fn parse_text_line(line: &str, note: char) -> Result<Vec<LinePart>, TemplateError> {
    let chars: Vec<char> = line.chars().collect();
    let mut parts: Vec<LinePart> = Vec::new();
    let mut lit = String::new();
    let mut i = 0usize;

    while i < chars.len() {
        let ch = chars[i];
        if ch != note {
            lit.push(ch);
            i += 1;
            continue;
        }
        if i + 1 >= chars.len() {
            lit.push(note);
            i += 1;
            continue;
        }
        let next = chars[i + 1];
        if next == note {
            lit.push(note);
            i += 2;
            continue;
        }
        if next == '{' {
            if !lit.is_empty() {
                parts.push(LinePart::Literal(std::mem::take(&mut lit)));
            }
            let (expr, next_i) = scan_braced_expr(&chars, i + 2)?;
            parts.push(LinePart::Expr(expr));
            i = next_i;
            continue;
        }
        if next.is_ascii_alphabetic() || next == '_' {
            if !lit.is_empty() {
                parts.push(LinePart::Literal(std::mem::take(&mut lit)));
            }
            let mut j = i + 1;
            let mut ident = String::new();
            while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                ident.push(chars[j]);
                j += 1;
            }
            while j + 1 < chars.len()
                && chars[j] == '.'
                && (chars[j + 1].is_ascii_alphabetic() || chars[j + 1] == '_')
            {
                ident.push('.');
                j += 1;
                while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                    ident.push(chars[j]);
                    j += 1;
                }
            }
            parts.push(LinePart::Expr(ident));
            i = j;
            continue;
        }
        lit.push(note);
        i += 1;
    }

    if !lit.is_empty() || parts.is_empty() {
        parts.push(LinePart::Literal(lit));
    }
    Ok(parts)
}

fn is_ascii_ident(s: &str) -> bool {
    !s.is_empty()
        && s.bytes().enumerate().all(|(k, b)| {
            if k == 0 {
                b.is_ascii_alphabetic() || b == b'_'
            } else {
                b.is_ascii_alphanumeric() || b == b'_'
            }
        })
}

fn parse_indexed_for_line(code_line: &str) -> Option<(String, String, String)> {
    let trimmed = code_line.trim();
    let rest = trimmed.strip_prefix("for ")?.strip_suffix('{')?.trim();
    let (vars_part, iter_part) = rest.split_once(" in ")?;
    let (idx_raw, val_raw) = vars_part.split_once(',')?;
    let idx = idx_raw.trim();
    let val = val_raw.trim();
    let iter = iter_part.trim();
    if is_ascii_ident(idx) && is_ascii_ident(val) && !iter.is_empty() {
        Some((idx.to_string(), val.to_string(), iter.to_string()))
    } else {
        None
    }
}

fn count_braces_outside_strings(line: &str) -> (usize, usize) {
    let mut opens = 0usize;
    let mut closes = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in line.chars() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '{' => opens += 1,
            '}' => closes += 1,
            _ => {}
        }
    }
    (opens, closes)
}

fn format_tpl_expr(expr: &str, bool_bindings: &HashSet<String>, used_bool: &mut bool) -> String {
    if bool_bindings.contains(expr.trim()) {
        *used_bool = true;
        format!("__tpl_bool({})", expr.trim())
    } else {
        expr.to_string()
    }
}

fn parse_for_iter_name(code_line: &str) -> Option<&str> {
    let rest = code_line.trim().strip_prefix("for ")?.strip_suffix('{')?.trim();
    let (vars_part, iter_part) = rest.split_once(" in ")?;
    let iter = iter_part.trim();
    if vars_part.trim().is_empty() || !is_ascii_ident(iter) {
        return None;
    }
    Some(iter)
}

fn flip_template(
    template: &str,
    note: char,
    bool_bindings: &HashSet<String>,
    empty_list_bindings: &HashSet<String>,
) -> Result<(String, bool), TemplateError> {
    let normalized = template.replace("\r\n", "\n");
    if normalized.is_empty() {
        return Ok((String::new(), false));
    }
    let code_prefix = format!("{note} ");
    let mut out = String::new();
    let mut used_bool = false;
    let mut depth = 0usize;
    let mut indexed_loops: Vec<(usize, String)> = Vec::new();
    let mut skip_depth: Option<usize> = None;

    for line in normalized.lines() {
        let trimmed = line.trim_start();
        if let Some(code_line) = trimmed.strip_prefix(&code_prefix) {
            if let Some(target) = skip_depth {
                let (opens, closes) = count_braces_outside_strings(code_line);
                depth = depth.saturating_add(opens).saturating_sub(closes);
                if depth <= target {
                    skip_depth = None;
                }
                continue;
            }
            if let Some(iter) = parse_for_iter_name(code_line) {
                if empty_list_bindings.contains(iter) {
                    skip_depth = Some(depth);
                    depth += 1;
                    continue;
                }
            }
            if let Some((idx, val, iter)) = parse_indexed_for_line(code_line) {
                indexed_loops.push((depth, idx.clone()));
                out.push_str(&format!("var {idx} = 0\nfor {val} in {iter} {{\n"));
                depth += 1;
                continue;
            }
            let code_trimmed = code_line.trim_start();
            let (opens, closes) = count_braces_outside_strings(code_line);
            if code_trimmed.starts_with('}') && depth > 0 {
                if let Some((loop_depth, _)) = indexed_loops.last() {
                    if *loop_depth == depth - 1 && opens == 0 {
                        let (_, idx) = indexed_loops.pop().unwrap();
                        out.push_str(&format!("{idx} = {idx} + 1\n"));
                    }
                }
            }
            depth = depth.saturating_add(opens).saturating_sub(closes);
            out.push_str(code_line);
            out.push('\n');
            continue;
        }
        if skip_depth.is_some() {
            continue;
        }
        if trimmed == format!("{note}") {
            out.push('\n');
            continue;
        }
        let parts = parse_text_line(line, note)?;
        if parts.len() == 1 {
            match &parts[0] {
                LinePart::Literal(s) => {
                    out.push_str(&format!("print({})\n", escape_auto_str(s)));
                }
                LinePart::Expr(expr) => {
                    let rendered = format_tpl_expr(expr, bool_bindings, &mut used_bool);
                    out.push_str(&format!("print(__fstr({rendered}))\n"));
                }
            }
        } else {
            let args: Vec<String> = parts
                .iter()
                .map(|p| match p {
                    LinePart::Literal(s) => escape_auto_str(s),
                    LinePart::Expr(expr) => format_tpl_expr(expr, bool_bindings, &mut used_bool),
                })
                .collect();
            out.push_str(&format!("print(__fstr({}))\n", args.join(", ")));
        }
    }
    Ok((out, used_bool))
}

// ---------------------------------------------------------------------------
// ACE compilation & execution
// ---------------------------------------------------------------------------

enum Compiled {
    Module(MirModule),
    Source(Vec<ace_core::atom_text::Diagnostic>),
    Lower { code: String, detail: String },
    Verify(String),
}

fn compile_frontend(source: String) -> Compiled {
    let path = "template.at";
    let caps: Vec<String> = Vec::new();
    let checked = match ace_core::source::adapter::compile_language_source_with(
        &source,
        path,
        &caps,
        |program| ace_source_query::instances::instantiate_auto_program(program, path, &caps),
    ) {
        Ok(checked) => checked,
        Err(diags) => return Compiled::Source(diags),
    };
    let entry = ace_core::source::adapter::auto_language_entry_def_id(&checked.checked);
    let mir = match ace_lowering::lower_checked_auto_language(&checked.checked, entry, 0) {
        Ok(mir) => mir,
        Err(e) => {
            return Compiled::Lower {
                code: e.code().to_string(),
                detail: format!("{e:?}"),
            }
        }
    };
    match ace_av_core::verify_mir(&mir) {
        Ok(_) => Compiled::Module(mir),
        Err(e) => Compiled::Verify(format!("{e:?}")),
    }
}

fn compile_on_vm_stack(source: &str) -> Result<MirModule, TemplateError> {
    let source = source.to_string();
    let spawned = std::thread::Builder::new()
        .stack_size(auto_host_runtime::compiler_thread_stack_size())
        .spawn(move || compile_frontend(source));
    let joined = spawned
        .map_err(|e| {
            TemplateError::new(
                "host",
                "ace.executor/infra",
                format!("cannot start template front-end thread: {e}"),
            )
        })?
        .join()
        .map_err(|_| {
            TemplateError::new(
                "host",
                "ace.executor/infra",
                "template front-end panicked on its worker thread",
            )
        })?;

    match joined {
        Compiled::Module(mir) => Ok(mir),
        Compiled::Source(diags) => {
            if let Some(primary) = diags.first() {
                Err(TemplateError {
                    stage: primary.stage.as_str().to_string(),
                    code: primary.code.clone(),
                    message: primary.message.clone(),
                    span: Some(AceSpan {
                        start: primary.span.start as u64,
                        end: primary.span.end as u64,
                    }),
                })
            } else {
                Err(TemplateError::new(
                    "source",
                    "ace.host/empty-diagnostics",
                    "compile failed without a diagnostic",
                ))
            }
        }
        Compiled::Lower { code, detail } => Err(TemplateError::new("lower", code, detail)),
        Compiled::Verify(msg) => Err(TemplateError::new(
            "verify",
            "ace.mir/verify-failed",
            msg,
        )),
    }
}

/// Render a template with ACE AV and return the captured output + receipt.
pub fn eval_template(request: &TemplateRequest<'_>) -> Result<TemplateReport, TemplateError> {
    let (mut types, stmts, bool_bindings, empty_list_bindings) = build_prelude(&request.bindings)?;
    let (body, used_bool) = flip_template(
        request.template,
        request.note,
        &bool_bindings,
        &empty_list_bindings,
    )?;

    if used_bool {
        types.push_str(
            "fn __tpl_bool(b bool) str {\n    if b {\n        return \"true\"\n    }\n    return \"false\"\n}\n",
        );
    }

    if body.is_empty() && types.is_empty() && stmts.is_empty() {
        return Ok(TemplateReport {
            output: String::new(),
            engine: TEMPLATE_ENGINE_ID,
            legacy_dispatches: 0,
        });
    }

    let mut source = String::with_capacity(types.len() + stmts.len() + body.len() + 32);
    source.push_str(&types);
    source.push_str("fn main() {\n");
    source.push_str(&stmts);
    source.push_str(&body);
    source.push_str("}\n");

    let mir = compile_on_vm_stack(&source)?;
    let loaded = crate::wire_admit(&mir, None).map_err(|report| match report.outcome {
        AceOutcome::Diagnostic {
            stage,
            code,
            message,
            span,
        } => TemplateError {
            stage,
            code,
            message,
            span,
        },
        other => TemplateError::new("wire", "ace.wire/admit-failed", format!("{other:?}")),
    })?;

    let mut limits = ExecLimits::default();
    limits.wall = request.wall.unwrap_or(DEFAULT_WALL);
    let fallback = CancelFlag::new(false);
    let cancel = request.cancel.as_deref().unwrap_or(&fallback);
    let mut cap = ConsoleCapture::default();

    let (outcome, _trace) = execute_sched(&loaded, &limits, cancel, &mut cap);
    let report = crate::map_outcome(outcome, None, None);
    match report.outcome {
        AceOutcome::Success { .. } => {
            let output = String::from_utf8(cap.stdout).map_err(|_| {
                TemplateError::new(
                    "run",
                    "ace.template/non-utf8-output",
                    "template stdout was not valid UTF-8",
                )
            })?;
            Ok(TemplateReport {
                output,
                engine: TEMPLATE_ENGINE_ID,
                legacy_dispatches: 0,
            })
        }
        AceOutcome::Diagnostic {
            stage,
            code,
            message,
            span,
        } => Err(TemplateError {
            stage,
            code,
            message,
            span,
        }),
        AceOutcome::Denied { code, message } | AceOutcome::HostFailure { code, message } => {
            Err(TemplateError::new("run", code, message))
        }
        AceOutcome::ResourceDenied { kind, message } => Err(TemplateError::new(
            "run",
            format!("ace.resource/{kind}"),
            message,
        )),
        AceOutcome::Cancelled => Err(TemplateError::new(
            "run",
            "ace.cancelled",
            "template execution cancelled",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_empty_and_plain_text_unicode() {
        let empty = eval_template(&TemplateRequest::new("")).expect("empty");
        assert_eq!(empty.output, "");
        assert_eq!(empty.engine, TEMPLATE_ENGINE_ID);
        assert_eq!(empty.legacy_dispatches, 0);

        let plain = eval_template(&TemplateRequest::new("hello 世界\nline 2 😀"))
            .expect("plain unicode");
        assert_eq!(plain.output, "hello 世界\nline 2 😀\n");
        assert_eq!(plain.engine, "av");
        assert_eq!(plain.legacy_dispatches, 0);
    }

    #[test]
    fn renders_scalars_and_custom_at_note() {
        let tpl = "cost: $100 email: user@@host @@escaped\nname=@name\nsum=@{count + 1}\n";
        let req = TemplateRequest::new(tpl)
            .with_note('@')
            .with_binding("name", TemplateValue::Str("CanIf".into()))
            .with_binding("count", TemplateValue::Int(41));
        let rep = eval_template(&req).expect("at note");
        assert_eq!(
            rep.output,
            "cost: $100 email: user@host @escaped\nname=CanIf\nsum=42\n"
        );
        assert_eq!(rep.legacy_dispatches, 0);
    }

    #[test]
    fn renders_control_flow_and_sparse_nested_objects() {
        let tpl = "\
$ for msg in msgs {
$ if msg.is_tx {
TX $msg.name ($msg.canid) cyc=${msg.cycle_time}
$ for sig in msg.signals {
  SIG $sig.name start=$sig.start
$ }
$ } else {
RX $msg.name ($msg.canid)
$ }
$ }";
        let sig1 = TemplateValue::Obj(vec![
            ("name".into(), TemplateValue::Str("Speed".into())),
            ("start".into(), TemplateValue::Int(8)),
        ]);
        let msg_tx = TemplateValue::Obj(vec![
            ("name".into(), TemplateValue::Str("VehInfo".into())),
            ("canid".into(), TemplateValue::Str("0x100".into())),
            ("is_tx".into(), TemplateValue::Bool(true)),
            ("cycle_time".into(), TemplateValue::Int(20)),
            ("signals".into(), TemplateValue::List(vec![sig1])),
        ]);
        // Intentionally omit `cycle_time` and `signals` on RX to exercise schema unification.
        let msg_rx = TemplateValue::Obj(vec![
            ("name".into(), TemplateValue::Str("DiagReq".into())),
            ("canid".into(), TemplateValue::Str("0x7DF".into())),
            ("is_tx".into(), TemplateValue::Bool(false)),
        ]);

        let req = TemplateRequest::new(tpl)
            .with_binding("msgs", TemplateValue::List(vec![msg_tx, msg_rx]));
        let rep = eval_template(&req).expect("control flow");
        assert_eq!(
            rep.output,
            "TX VehInfo (0x100) cyc=20\n  SIG Speed start=8\nRX DiagReq (0x7DF)\n"
        );
        assert_eq!(rep.engine, "av");
        assert_eq!(rep.legacy_dispatches, 0);
    }

    #[test]
    fn negative_controls_fail_closed() {
        let unclosed = eval_template(&TemplateRequest::new("bad ${x")).unwrap_err();
        assert_eq!(unclosed.code, "ace.template/unclosed-expr");

        let bad_bind = eval_template(
            &TemplateRequest::new("ok").with_binding("fn", TemplateValue::Int(1)),
        )
        .unwrap_err();
        assert_eq!(bad_bind.code, "ace.template/invalid-binding");

        let undef = eval_template(&TemplateRequest::new("val=$missing")).unwrap_err();
        assert_ne!(undef.code, "");

        let bad_syntax = eval_template(&TemplateRequest::new("$ for ( {")).unwrap_err();
        assert_ne!(bad_syntax.code, "");
    }

    #[test]
    fn renders_bool_interpolation_and_indexed_for() {
        let req = TemplateRequest::new(
            "ready=$is_ready\n$ if is_ready {\nON\n$ }\n$ for i, v in values {\n[$i]=$v\n$ }",
        )
        .with_binding("is_ready", TemplateValue::Bool(true))
        .with_binding(
            "values",
            TemplateValue::List(vec![TemplateValue::Int(10), TemplateValue::Int(20)]),
        );
        let rep = eval_template(&req).expect("bool and indexed for");
        assert_eq!(rep.output, "ready=true\nON\n[0]=10\n[1]=20\n");
        assert_eq!(rep.legacy_dispatches, 0);
    }

    #[test]
    fn skips_empty_list_for_loop_referencing_object_fields() {
        let tpl = "header\n@ for dev in devices {\n@ if dev.icf {\nicf=@dev.icf\n@ }\n@ }\nfooter: @project\n";
        let req = TemplateRequest::new(tpl)
            .with_note('@')
            .with_binding("project", TemplateValue::Str("demo".into()))
            .with_binding("devices", TemplateValue::List(vec![]));
        let rep = eval_template(&req).expect("empty list loop");
        assert_eq!(rep.output, "header\nfooter: demo\n");
        assert_eq!(rep.legacy_dispatches, 0);
    }
}
