//! Bridge converting `Atom` / `auto_val::Value` data into ACE template
//! bindings and rendering templates via `auto_lang_ace_host::template`.

use auto_gen_core::{GenError, GenResult, SourceLocation};
use auto_lang_ace_host::template::{eval_template, TemplateError, TemplateRequest, TemplateValue};
use auto_lang_core::atom::Atom;
use auto_val::Value;
use std::path::PathBuf;

/// Convert a top-level `Atom` into ACE template variable bindings matching the
/// historical `merge_atom` surface (Node props, Obj entries, Array -> `item_N`).
pub fn atom_to_bindings(atom: &Atom) -> GenResult<Vec<(String, TemplateValue)>> {
    let mut out = Vec::new();
    match atom {
        Atom::Node(node) => {
            for (k, v) in node.props_iter() {
                if let Some(name) = k.name() {
                    out.push((name.to_string(), value_to_template_value(v)?));
                }
            }
        }
        Atom::Obj(obj) => {
            for (k, v) in obj.iter() {
                if let Some(name) = k.name() {
                    out.push((name.to_string(), value_to_template_value(v)?));
                }
            }
        }
        Atom::Array(arr) => {
            for (i, v) in arr.iter().enumerate() {
                out.push((format!("item_{i}"), value_to_template_value(v)?));
            }
        }
        Atom::Empty => {}
    }
    Ok(out)
}

/// Convert a single `auto_val::Value` into `TemplateValue`.
pub fn value_to_template_value(v: &Value) -> GenResult<TemplateValue> {
    Ok(match v {
        Value::Nil | Value::Null | Value::Void => TemplateValue::Nil,
        Value::Bool(b) => TemplateValue::Bool(*b),
        Value::Int(i) => TemplateValue::Int(*i as i64),
        Value::Uint(u) => TemplateValue::Int(*u as i64),
        Value::I8(i) => TemplateValue::Int(*i as i64),
        Value::U8(u) | Value::Byte(u) => TemplateValue::Int(*u as i64),
        Value::I64(i) => TemplateValue::Int(*i),
        Value::USize(u) => TemplateValue::Int(*u as i64),
        Value::Float(f) | Value::Double(f) => TemplateValue::Float(*f),
        Value::Char(c) => TemplateValue::Str(c.to_string()),
        Value::Str(s) => TemplateValue::Str(s.to_string()),
        Value::Array(arr) => {
            let mut items = Vec::with_capacity(arr.len());
            for item in arr.iter() {
                items.push(value_to_template_value(item)?);
            }
            TemplateValue::List(items)
        }
        Value::Obj(obj) => {
            let mut entries = Vec::new();
            for (k, val) in obj.iter() {
                if let Some(name) = k.name() {
                    entries.push((name.to_string(), value_to_template_value(val)?));
                }
            }
            TemplateValue::Obj(entries)
        }
        Value::Node(node) => {
            let mut entries = Vec::new();
            for (k, val) in node.props_iter() {
                if let Some(name) = k.name() {
                    entries.push((name.to_string(), value_to_template_value(val)?));
                }
            }
            TemplateValue::Obj(entries)
        }
        Value::Pair(key, val) => {
            if let Some(name) = key.name() {
                TemplateValue::Obj(vec![(
                    name.to_string(),
                    value_to_template_value(val)?,
                )])
            } else {
                TemplateValue::Str(format!("{key}: {}", val.to_astr()))
            }
        }
        other => TemplateValue::Str(other.to_astr().to_string()),
    })
}

/// Evaluate a template string with ACE `eval_template`.
pub fn render_ace_template(
    template_name: &str,
    template_source: &str,
    note: char,
    bindings: &[(String, TemplateValue)],
) -> GenResult<String> {
    let req = TemplateRequest::new(template_source)
        .with_note(note)
        .with_bindings(bindings.iter().cloned());
    eval_template(&req)
        .map(|report| report.output)
        .map_err(|err| template_error_to_gen_error(template_name, err))
}

fn template_error_to_gen_error(template_name: &str, err: TemplateError) -> GenError {
    GenError::TemplateSyntaxError {
        location: SourceLocation::new(
            PathBuf::from(format!("template:{template_name}")),
            0,
            0,
        ),
        message: format!("[{}:{}] {}", err.stage, err.code, err.message),
    }
}
