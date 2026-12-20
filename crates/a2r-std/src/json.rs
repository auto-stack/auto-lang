/// JSON module - JSON encoding, decoding, and querying
/// Transpiled from auto-lang/stdlib/auto/json.at + json.rs.at
use serde_json::Value;
pub type JsonValue = Value;

// ═══════════════════════════════════════════════════════════
// Encoding
// ═══════════════════════════════════════════════════════════

pub fn encode<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

pub fn encode_pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

// ═══════════════════════════════════════════════════════════
// Decoding
// ═══════════════════════════════════════════════════════════

pub fn parse(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

/// Parse a JSON string, returning None on failure (Plan 013 G6).
/// Mirrors Auto's `json.parse(s) -> ?JsonValue` (Option) semantics, used by the
/// transpiled client's `is json.parse(...) { Some(v) => ... None => ... }`.
pub fn parse_opt(s: &str) -> Option<Value> {
    serde_json::from_str(s).ok()
}

pub fn is_valid(s: &str) -> bool {
    serde_json::from_str::<Value>(s).is_ok()
}

// ═══════════════════════════════════════════════════════════
// JsonValue Operations
// ═══════════════════════════════════════════════════════════

pub fn value_type(val: &Value) -> String {
    match val {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
    .to_string()
}

pub fn is_null(val: &Value) -> bool {
    val.is_null()
}

pub fn as_string(val: &Value) -> String {
    val.as_str().unwrap_or("").to_string()
}

/// Parse a JSON-encoded string and extract the string value.
/// Used by a2r when `json.get()` returns a serialized String, not a Value.
pub fn as_string_str(s: &str) -> String {
    let val: Value = serde_json::from_str(s).unwrap_or_default();
    val.as_str().unwrap_or("").to_string()
}

pub fn as_number(val: &Value) -> f64 {
    val.as_f64().unwrap_or(0.0)
}

pub fn as_int(val: &Value) -> i64 {
    val.as_i64().unwrap_or(0)
}

/// Parse a JSON-encoded string and extract the integer value.
pub fn as_int_str(s: &str) -> i64 {
    let val: Value = serde_json::from_str(s).unwrap_or_default();
    val.as_i64().unwrap_or(0)
}

pub fn as_bool(val: &Value) -> bool {
    val.as_bool().unwrap_or(false)
}

/// Parse a JSON-encoded string and extract the boolean value.
pub fn as_bool_str(s: &str) -> bool {
    let val: Value = serde_json::from_str(s).unwrap_or_default();
    val.as_bool().unwrap_or(false)
}

pub fn json_get(val: &Value, key: &str) -> Option<Value> {
    val.get(key).cloned()
}

pub fn get_at(val: &Value, idx: usize) -> Value {
    val.get(idx).cloned().unwrap_or(Value::Null)
}

pub fn json_len(val: &Value) -> usize {
    match val {
        Value::Array(a) => a.len(),
        Value::Object(o) => o.len(),
        _ => 0,
    }
}

pub fn has_key(val: &Value, key: &str) -> bool {
    val.get(key).is_some()
}

pub fn keys(val: &Value) -> Vec<String> {
    val.as_object()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default()
}

pub fn as_array(val: &Value) -> Vec<Value> {
    val.as_array().cloned().unwrap_or_default()
}

// ═══════════════════════════════════════════════════════════
// Aliases for transpiler convenience
// ═══════════════════════════════════════════════════════════

/// Alias for json_get — transpiler generates json::get(...)
/// Returns Value::Null if not found (transpiler doesn't handle Option)
pub fn get(val: &Value, key: &str) -> Value {
    val.get(key).cloned().unwrap_or(Value::Null)
}

/// Alias for json_len — transpiler generates json::len(...)
pub fn len(val: &Value) -> usize {
    json_len(val)
}

/// Parse a JSON string and return its array/object length.
pub fn len_str(s: &str) -> usize {
    let val: Value = serde_json::from_str(s).unwrap_or_default();
    json_len(&val)
}

/// Convert a Value to its JSON string representation.
pub fn to_string(val: &Value) -> String {
    serde_json::to_string(val).unwrap_or_default()
}

/// Get a string value directly from a JSON object key.
/// Returns empty string if not found (transpiler doesn't handle Option)
pub fn get_str(val: &Value, key: &str) -> String {
    val.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

/// JSON type name for a raw JSON text fragment (`"null"|"bool"|"number"|"string"|"array"|"object"`,
/// or `""` on invalid JSON).
pub fn type_of_str(s: &str) -> String {
    match serde_json::from_str::<Value>(s) {
        Ok(val) => value_type(&val),
        Err(_) => String::new(),
    }
}

/// Serialized JSON fragment for `obj[key]` from raw JSON text, or `""` if missing/invalid.
pub fn get_frag_str(s: &str, key: &str) -> String {
    let Ok(val) = serde_json::from_str::<Value>(s) else {
        return String::new();
    };
    match val.get(key) {
        Some(child) => serde_json::to_string(child).unwrap_or_default(),
        None => String::new(),
    }
}

/// Serialized JSON fragment for `arr[idx]` from raw JSON text, or `""` if missing/invalid.
pub fn get_at_frag_str(s: &str, idx: i64) -> String {
    if idx < 0 {
        return String::new();
    }
    let Ok(val) = serde_json::from_str::<Value>(s) else {
        return String::new();
    };
    match val.get(idx as usize) {
        Some(child) => serde_json::to_string(child).unwrap_or_default(),
        None => String::new(),
    }
}

/// Object keys from raw JSON text, or empty Vec if invalid/non-object.
pub fn keys_str(s: &str) -> Vec<String> {
    let Ok(val) = serde_json::from_str::<Value>(s) else {
        return Vec::new();
    };
    keys(&val)
}

/// Alias of `encode` for `json.stringify(...)`.
pub fn stringify<T: serde::Serialize>(value: &T) -> String {
    encode(value)
}

// ═══════════════════════════════════════════════════════════
// Utility
// ═══════════════════════════════════════════════════════════

pub fn prettify(s: &str) -> String {
    serde_json::from_str::<Value>(s)
        .ok()
        .map(|v| serde_json::to_string_pretty(&v).unwrap_or(s.to_string()))
        .unwrap_or_else(|| s.to_string())
}

pub fn minify(s: &str) -> String {
    serde_json::from_str::<Value>(s)
        .ok()
        .map(|v| serde_json::to_string(&v).unwrap_or(s.to_string()))
        .unwrap_or_else(|| s.to_string())
}
