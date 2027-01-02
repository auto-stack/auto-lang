//! Native standard-library facade for Auto hosts
//!
//! This module provides Rust implementations of AutoLang's standard types
//! so that transpiled code can compile and run.
//!
//! Types implemented:
//! - `List<T>` - Dynamic array with push, pop, len, etc.
//! - `May<T>` - Optional value (alias for Option<T>)
//!
//! Usage in transpiled code:
//! ```rust,ignore
//! use auto_lang::a2r_std::List;
//!
//! fn main() {
//!     let mut list = List::new();
//!     list.push(1);
//! }
//! ```

use std::cell::RefCell;

pub use ::auto_native_std::{json_condition, json_display};
pub use ::auto_native_std::type_of;
pub use ::auto_native_std::{hash, str, uuid, zip};

/// Extension trait to provide stable `as_str()` for String/&str.
/// In Rust 1.93, String::as_str() is stable but str::as_str() is still unstable (E0658).
/// This trait provides a stable alternative that works for both types.
#[allow(unstable_name_collisions)]
pub trait StringAsStr {
    fn as_str(&self) -> &str;
}

impl StringAsStr for String {
    fn as_str(&self) -> &str {
        self
    }
}

impl StringAsStr for str {
    fn as_str(&self) -> &str {
        self
    }
}

/// AutoLang's List<T> - a dynamic array similar to Vec<T>
/// but with AutoLang's method naming conventions.
#[derive(Debug, Clone)]
pub struct List<T> {
    inner: RefCell<Vec<T>>,
}

impl<T> List<T> {
    /// Create a new empty list
    pub fn new() -> Self {
        List {
            inner: RefCell::new(Vec::new()),
        }
    }

    /// Create a list with initial capacity
    pub fn with_capacity(capacity: usize) -> Self {
        List {
            inner: RefCell::new(Vec::with_capacity(capacity)),
        }
    }

    /// Push a value to the end of the list
    pub fn push(&self, value: T) {
        self.inner.borrow_mut().push(value);
    }

    /// Pop a value from the end of the list
    pub fn pop(&self) -> Option<T> {
        self.inner.borrow_mut().pop()
    }

    /// Get the length of the list
    pub fn len(&self) -> usize {
        self.inner.borrow().len()
    }

    /// Check if the list is empty
    pub fn is_empty(&self) -> bool {
        self.inner.borrow().is_empty()
    }

    /// Get a value by index (returns cloned value)
    pub fn get(&self, index: usize) -> Option<T>
    where
        T: Clone,
    {
        self.inner.borrow().get(index).cloned()
    }

    /// Set value at index
    pub fn set(&self, index: usize, value: T) {
        self.inner.borrow_mut()[index] = value;
    }

    /// Clear the list
    pub fn clear(&self) {
        self.inner.borrow_mut().clear();
    }

    /// Get first element
    pub fn first(&self) -> Option<T>
    where
        T: Clone,
    {
        self.inner.borrow().first().cloned()
    }

    /// Get last element
    pub fn last(&self) -> Option<T>
    where
        T: Clone,
    {
        self.inner.borrow().last().cloned()
    }

    /// Insert at index
    pub fn insert(&self, index: usize, value: T) {
        self.inner.borrow_mut().insert(index, value);
    }

    /// Remove at index
    pub fn remove(&self, index: usize) -> T {
        self.inner.borrow_mut().remove(index)
    }

    /// Convert to Vec
    pub fn to_vec(&self) -> Vec<T>
    where
        T: Clone,
    {
        self.inner.borrow().clone()
    }
}

impl<T> Default for List<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone> std::ops::Index<usize> for List<T> {
    type Output = T;
    fn index(&self, i: usize) -> &Self::Output {
        if let Some(val) = self.get(i) {
            Box::leak(Box::new(val))
        } else {
            panic!(
                "index out of bounds: the len is {} but the index is {}",
                self.len(),
                i
            );
        }
    }
}

impl<T: Clone> std::ops::IndexMut<usize> for List<T> {
    fn index_mut(&mut self, i: usize) -> &mut Self::Output {
        self.inner.get_mut().index_mut(i)
    }
}

impl<T: Clone> IntoIterator for List<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.inner.into_inner().into_iter()
    }
}

impl<T: Clone> From<Vec<T>> for List<T> {
    fn from(vec: Vec<T>) -> Self {
        List {
            inner: RefCell::new(vec),
        }
    }
}

/// May<T> - AutoLang's optional type (alias for Option<T>)
pub type May<T> = Option<T>;

// Type aliases for May<T> with specific types (for a2r transpiler)
pub type MayInt = Option<i32>;
pub type MayUint = Option<u32>;
pub type MayFloat = Option<f64>;
pub type MayDouble = Option<f64>;
pub type MayChar = Option<char>;
pub type MayBool = Option<bool>;
pub type MayStr = Option<String>;

// ============================================================================
// StringBuilder — runtime support for the Auto VM `StringBuilder` type.
// ============================================================================
//
// The Auto VM exposes `StringBuilder` as a built-in type with the methods
// `new(capacity)`, `append(str)`, `append_char(code)`, `build()`, `len()`, and
// `clear()`. The a2r transpiler emits references to this type verbatim into
// transpiled Rust (resolved as `a2r_std::StringBuilder` via the glob import the
// transpiler prepends), so this module provides a Rust-native implementation
// with the identical API surface.
//
// Auto's `append_char(code)` accepts a Unicode code point expressed as an `i32`
// (matching the VM's int-based char representation), so `append_char` takes an
// `i32` argument here and converts it to a `char` internally.

/// A growable, owned string builder mirroring the Auto VM `StringBuilder` type.
#[derive(Debug, Clone)]
pub struct StringBuilder {
    buffer: String,
}

impl StringBuilder {
    /// Create a new, empty `StringBuilder` with the given reserved capacity.
    ///
    /// Matches Auto's `StringBuilder.new(capacity)`. The capacity is an `i32`
    /// in Auto; non-positive values are treated as "use default capacity".
    pub fn new(capacity: i32) -> Self {
        let cap = if capacity > 0 { capacity as usize } else { 0 };
        StringBuilder {
            buffer: String::with_capacity(cap),
        }
    }

    /// Append a string slice to the buffer.
    ///
    /// Matches Auto's `sb.append(s)`.
    pub fn append(&mut self, s: &str) {
        self.buffer.push_str(s);
    }

    /// Append a single character given as a Unicode code point (`i32`).
    ///
    /// Matches Auto's `sb.append_char(code)`. Invalid code points or
    /// out-of-range values are replaced with U+FFFD REPLACEMENT CHARACTER,
    /// mirroring the VM's defensive behaviour.
    pub fn append_char(&mut self, code: i32) {
        let c = char::from_u32(code as u32).unwrap_or('\u{FFFD}');
        self.buffer.push(c);
    }

    /// Return the accumulated `String` without consuming the builder.
    ///
    /// Matches Auto's `sb.build()`: the VM StringBuilder is NOT consumed by
    /// build() — the same builder can be built again later. Plan 368 (consumer-
    /// mode parity): take `&self` + clone so the a2r backend mirrors the VM's
    /// non-consuming semantics (taking `self` moves the builder and breaks any
    /// `.at` source that builds more than once or build()s after a conditional
    /// append path). Kept in sync with crates/auto-native-std/src/string_builder.rs.
    pub fn build(&self) -> String {
        self.buffer.clone()
    }

    /// Return the current length of the buffer in bytes.
    ///
    /// Matches Auto's `sb.len()`.
    pub fn len(&self) -> i32 {
        self.buffer.len() as i32
    }

    /// Return whether the buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Clear the buffer, leaving it empty with its capacity retained.
    ///
    /// Matches Auto's `sb.clear()`.
    pub fn clear(&mut self) {
        self.buffer.clear();
    }
}

impl Default for StringBuilder {
    fn default() -> Self {
        StringBuilder {
            buffer: String::new(),
        }
    }
}

/// Nil - AutoLang's nil value type marker
pub struct Nil;

/// Create a Nil value (None)
pub fn nil<T>() -> Option<T> {
    None
}

/// PLAN-710 G-B: catch (e) 绑定形的 panic 载荷消息串——VM shim catch 帧
/// 推入错误消息字符串（vm/codegen.rs Stmt::Try 注记），a2r catch_unwind
/// 臂以同源字符串绑定。未知载荷形退化为 "panic"（字符串化边界）。
pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&'static str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "panic".to_string()
    }
}

/// AutoLang's Json module - thin wrappers around serde_json for transpiled code
#[allow(non_snake_case)]
pub mod json {
    use serde_json::Value;
    pub type JsonValue = Value;

    pub fn encode<T: serde::Serialize>(value: &T) -> String {
        serde_json::to_string(value).unwrap_or_default()
    }

    pub fn is_valid(s: &str) -> bool {
        serde_json::from_str::<Value>(s).is_ok()
    }

    pub fn parse(s: &str) -> Value {
        serde_json::from_str(s).unwrap_or(Value::Null)
    }

    pub fn get_at(val: &Value, idx: usize) -> &Value {
        static NULL_VALUE: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
        val.get(idx)
            .unwrap_or_else(|| NULL_VALUE.get_or_init(|| Value::Null))
    }

    pub fn get<'a>(val: &'a Value, key: &str) -> &'a Value {
        static NULL_VALUE: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
        val.get(key)
            .unwrap_or_else(|| NULL_VALUE.get_or_init(|| Value::Null))
    }

    pub fn get_owned(val: &Value, key: &str) -> Value {
        val.get(key).cloned().unwrap_or(Value::Null)
    }

    // PLAN-710 G-A: envelope 成员访问投影族（`v.field ?? default` 的
    // a2r 发射形）。语义与 VM 轨同源：路径缺段/字段缺席/类型不符 →
    // ?? 右值缺省（VM 侧缺字段 → Null → coalesce 右值的防御性收敛）。
    // 路径为成员名切片（嵌套链 `v.a.b ?? d` → keys=&["a","b"]）；
    // 索引混合形由生成器以 get_owned/at_owned 逐段组合后落最终投影。

    /// 带缺省的成员路径 str 投影（字面量缺省形）。
    pub fn get_str_or(val: &Value, keys: &[&str], default: &str) -> String {
        get_str_or_with(val, keys, || default.to_string())
    }

    /// 带缺省的成员路径 str 投影（计算缺省形——`t.title ?? file_basename(p)`）。
    pub fn get_str_or_with<F: FnOnce() -> String>(
        val: &Value,
        keys: &[&str],
        default: F,
    ) -> String {
        let mut cur = val;
        for k in keys {
            match cur.get(k) {
                Some(v) => cur = v,
                None => return default(),
            }
        }
        cur.as_str().map(|s| s.to_string()).unwrap_or_else(default)
    }

    /// 带缺省的成员路径 int 投影（.at int = i32 发射位再 `as i32`）。
    pub fn get_int_or(val: &Value, keys: &[&str], default: i64) -> i64 {
        let mut cur = val;
        for k in keys {
            match cur.get(k) {
                Some(v) => cur = v,
                None => return default,
            }
        }
        cur.as_i64().unwrap_or(default)
    }

    /// Computed-default form of the int projection (`v.cursor_col ?? .col`).
    pub fn get_int_or_with<F: FnOnce() -> i64>(
        val: &Value,
        keys: &[&str],
        default: F,
    ) -> i64 {
        let mut cur = val;
        for k in keys {
            match cur.get(k) {
                Some(v) => cur = v,
                None => return default(),
            }
        }
        cur.as_i64().unwrap_or_else(default)
    }

    /// 带缺省的成员路径 bool 投影。
    pub fn get_bool_or(val: &Value, keys: &[&str], default: bool) -> bool {
        let mut cur = val;
        for k in keys {
            match cur.get(k) {
                Some(v) => cur = v,
                None => return default,
            }
        }
        cur.as_bool().unwrap_or(default)
    }

    /// Computed-default form of the bool projection.
    pub fn get_bool_or_with<F: FnOnce() -> bool>(
        val: &Value,
        keys: &[&str],
        default: F,
    ) -> bool {
        let mut cur = val;
        for k in keys {
            match cur.get(k) {
                Some(v) => cur = v,
                None => return default(),
            }
        }
        cur.as_bool().unwrap_or_else(default)
    }

    /// 成员路径 list 投影（`?? []` 缺省 = 空 Vec<Value>）。
    pub fn get_array_or(val: &Value, keys: &[&str]) -> Vec<Value> {
        let mut cur = val;
        for k in keys {
            match cur.get(k) {
                Some(v) => cur = v,
                None => return Vec::new(),
            }
        }
        cur.as_array().cloned().unwrap_or_default()
    }

    /// Computed-default form of the list projection.
    pub fn get_array_or_with<F: FnOnce() -> Vec<Value>>(
        val: &Value,
        keys: &[&str],
        default: F,
    ) -> Vec<Value> {
        let mut cur = val;
        for k in keys {
            match cur.get(k) {
                Some(v) => cur = v,
                None => return default(),
            }
        }
        cur.as_array().cloned().unwrap_or_else(default)
    }

    /// 数组位取值（`rows[i]` 混合链段——越界 → Null，与缺字段同收敛）。
    pub fn at_owned(val: &Value, idx: usize) -> Value {
        val.get(idx).cloned().unwrap_or(Value::Null)
    }

    /// PLAN-710 D-6：条件位 Value 裸读的真值投影——VM 轨 `Value::is_true`
    /// 同源语义（auto_val value.rs:682：Bool 直读 / 数值 >0 / 串非空 /
    /// 其余 false）。view/handler 条件位（`if r.ix_del` 族）的编译轨
    /// 等价形。
    pub fn truthy(val: &Value) -> bool {
        match val {
            Value::Bool(b) => *b,
            Value::Number(n) => n.as_f64().map_or(false, |f| f > 0.0),
            Value::String(s) => !s.is_empty(),
            _ => false,
        }
    }

    pub fn get_str(val: &Value, key: &str) -> String {
        val.get(key)
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_default()
    }

    pub fn as_string(val: &Value) -> String {
        val.as_str().map(|s| s.to_string()).unwrap_or_default()
    }

    pub fn as_string_opt(val: Option<&Value>) -> String {
        val.and_then(|v| v.as_str().map(|s| s.to_string()))
            .unwrap_or_default()
    }

    /// PLAN-714 r3 R3-T1: json.from_value（VM 同语义——struct/map 值序列
    /// 化为 JSON 文本；发射臂经 a2r_std::json! 宏构造 Value 后入此）。
    pub fn from_value(val: Value) -> String {
        val.to_string()
    }
    /// PLAN-714 r3 R3-T2: json.to_value 的 list 语义面（VM json.to_value
    /// 返回 list——corpus 消费形=str 元素清单[路径族]，a2r 轨=Vec<String>
    /// 供 for 直迭代；非 str 元素 as_str 兜空串。int 清单形=242 边界注记）。
    pub fn parse_str_list(text: &str) -> Vec<String> {
        serde_json::from_str::<Vec<Value>>(text)
            .unwrap_or_default()
            .iter()
            .map(|v| v.as_str().map(|s| s.to_string()).unwrap_or_default())
            .collect()
    }

    /// PLAN-006/auto-pacs: old backend source from AutoEdit 2233dac still uses
    /// the former `json.to_value(fs.list_dir(...))` spelling; its checked list
    /// projection is exactly `parse_str_list`. Keep that legacy compat facade
    /// for this fixed source without resurrecting the removed generic API.
    pub fn to_value(text: impl AsRef<str>) -> Vec<String> {
        parse_str_list(text.as_ref())
    }

    pub fn get_u64(val: &Value, key: &str) -> u64 {
        val.get(key).and_then(|v| v.as_u64()).unwrap_or(0)
    }

    pub fn as_int(val: &Value) -> i64 {
        val.as_i64().unwrap_or(0)
    }

    pub fn as_number(val: &Value) -> f64 {
        val.as_f64().unwrap_or(0.0)
    }

    pub fn as_bool(val: &Value) -> bool {
        val.as_bool().unwrap_or(false)
    }

    pub fn is_null(val: &Value) -> bool {
        val.is_null()
    }

    pub fn len(val: &Value) -> usize {
        match val {
            Value::Array(a) => a.len(),
            Value::Object(o) => o.len(),
            _ => 0,
        }
    }

    pub fn len_str(s: &str) -> usize {
        match serde_json::from_str::<Value>(s) {
            Ok(Value::Array(a)) => a.len(),
            Ok(Value::Object(o)) => o.len(),
            _ => 0,
        }
    }

    pub fn has_key(val: &Value, key: &str) -> bool {
        val.get(key).is_some()
    }

    pub fn has_key_str(s: &str, key: &str) -> bool {
        match serde_json::from_str::<Value>(s) {
            Ok(val) => val.get(key).is_some(),
            Err(_) => false,
        }
    }

    pub fn to_string(val: &Value) -> String {
        serde_json::to_string(val).unwrap_or_default()
    }

    pub use ::auto_native_std::json::{get_at_frag_str, get_frag_str, keys_str, stringify, type_of_str};
    pub fn keys(val: &Value) -> Vec<String> {
        match val {
            Value::Object(map) => map.keys().cloned().collect(),
            _ => Vec::new(),
        }
    }
}

// =============================================================================
// String functions for a2r transpiler
// =============================================================================

/// Create a new string with initial capacity
/// In AutoLang: str_new("hello", 10)
pub fn str_new(s: &str, _capacity: usize) -> String {
    s.to_string()
}

/// Find substring in string, returning -1 if not found (matches Auto
/// semantics, not Rust's Option). Two-argument form `s.find(needle)` —
/// signature aligned with the standalone crate `a2r_std::str_find`
/// (PLAN-885 G3: embedded facade previously required 3 args while the
/// call_dot emitter emitted 2, causing E0061 on generated backends).
/// PLAN-956: returns UTF-8 byte offsets, paired with byte slice/substr (VM parity).
/// In AutoLang: s.find(needle)
pub fn str_find<S: AsRef<str>, P: AsRef<str>>(s: S, needle: P) -> i64 {
    ::auto_native_std::str::str_find(s, needle)
}

pub fn str_find_from<S: AsRef<str>, P: AsRef<str>, I: TryInto<usize>>(
    s: S,
    needle: P,
    start: I,
) -> i64 {
    ::auto_native_std::str::str_find_from(s, needle, start)
}
/// Get substring from position with length.
/// In AutoLang: s.substr(start, length)
pub fn str_substr<S: AsRef<str>, I: TryInto<usize>, N: TryInto<usize>>(
    s: S,
    start: I,
    length: N,
) -> String {
    ::auto_native_std::str::str_substr(s.as_ref(), start, length)
}

/// String contains check.
/// In AutoLang: s.contains(needle)
pub fn str_contains<S: AsRef<str>>(s: S, needle: &str) -> bool {
    s.as_ref().contains(needle)
}

/// String ends with check. Returns bool for Rust compat.
/// In AutoLang: s.ends_with(suffix)
pub fn str_ends_with<S: AsRef<str>>(s: S, suffix: &str) -> bool {
    s.as_ref().ends_with(suffix)
}

/// Get string length
/// In AutoLang: str_len(s)
/// Accepts both String and &str for transpiler convenience
pub fn str_len<S: AsRef<str>>(s: S) -> usize {
    s.as_ref().len()
}

/// Append to string
/// In AutoLang: str_append(s, " world")
pub fn str_append(s: &mut String, other: &str) {
    s.push_str(other);
}

/// Convert a JSON value to i32 (handles both string and number values)
/// Used by to_int() interceptor when the receiver may be Option<Value>
pub fn value_to_int(val: &serde_json::Value) -> i64 {
    if val.is_i64() || val.is_u64() || val.is_f64() {
        val.as_i64()
    } else if let Some(s) = val.as_str() {
        s.parse::<i64>().ok()
    } else {
        None
    }
    .unwrap_or(0)
}

/// Get the length of a JSON value (string length for strings, 0 for other types)
pub fn value_len(val: &serde_json::Value) -> i64 {
    val.as_str()
        .map(|s| s.len())
        .unwrap_or_else(|| ::auto_native_std::json::json_len(val)) as i64
}

// PLAN-714 r3 R3-T1: json! 宏再导出——发射臂发 a2r_std::json!({...})
// 构造 struct-literal 实参（宏与 json 模块分属不同命名空间，无碰撞）。
pub use serde_json::json;

// PLAN-885 G1: time 模块转发——生成代码经 qualify_a2r_std 通用改写为
// `auto_lang_core::a2r_std::time::now_sec()/now_ms()`；独立 a2r-std crate
// 已实现（epoch i64，与 VM 轨 native.rs/sys_env.rs 同源）。内嵌 facade
// 缺该模块导致生成后端 E0433（001 记录的 time 路径缺口）。
pub mod time {
    pub use ::auto_native_std::time::{local_timestamp, now_ms, now_sec, time_now};

    /// Sleep without starving a multi-threaded Tokio worker thread when called
    /// from generated synchronous Axum endpoints.
    pub fn sleep_ms(ms: u64) {
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            if matches!(handle.runtime_flavor(), tokio::runtime::RuntimeFlavor::MultiThread) {
                tokio::task::block_in_place(|| {
                    std::thread::sleep(std::time::Duration::from_millis(ms));
                });
                return;
            }
        }
        ::auto_native_std::time::sleep_ms(ms);
    }

    pub use crate::host_runtime::time_shims::local_clock_json;
}

// PLAN-714 r3 R3-T1: `.at` 裸 `list` 动态型的 a2r 形（Vec<Value>——
// glob 导入下裸名直接解析；VM list 动态语义的 serde 对应面）。
#[allow(non_camel_case_types)]
pub type list = Vec<serde_json::Value>;

// =============================================================================
// IO module for a2r transpiler
// =============================================================================

/// AutoLang's io module — stdin/stdout helpers
#[allow(non_snake_case)]
pub mod io {
    /// Read a line from stdin (blocks until user presses Enter).
    /// Returns the line without trailing newline, or empty string on EOF.
    pub fn read_line() -> String {
        use std::io;
        let mut buf = String::new();
        match io::stdin().read_line(&mut buf) {
            Ok(_) => {
                let trimmed = buf
                    .trim_end_matches('\n')
                    .trim_end_matches('\r')
                    .to_string();
                trimmed
            }
            Err(_) => String::new(),
        }
    }
}

// =============================================================================
// Environment module for a2r transpiler
// =============================================================================

/// AutoLang's env module — thin wrappers around std::env
#[allow(non_snake_case)]
pub mod env {
    pub fn get(key: impl AsRef<str>) -> String {
        std::env::var(key.as_ref()).unwrap_or_default()
    }

    pub fn get_or(key: impl AsRef<str>, default: impl AsRef<str>) -> String {
        std::env::var(key.as_ref()).unwrap_or_else(|_| default.as_ref().to_string())
    }

    pub fn set(key: &str, val: &str) {
        std::env::set_var(key, val);
    }

    /// Returns all command-line arguments as a single space-joined string.
    /// Skips the first argument (program name).
    pub fn args() -> String {
        std::env::args().skip(1).collect::<Vec<_>>().join(" ")
    }

    pub use ::auto_native_std::env::local_data_dir;
}

// =============================================================================
// File system module for a2r transpiler
// =============================================================================

/// Alias: File → fs (AutoLang uses File.xxx() for file operations)
#[allow(non_snake_case)] // AutoLang API uses PascalCase `File`
pub mod File {
    pub use super::fs::*;
}

/// AutoLang's fs module — thin wrappers around std::fs
#[allow(non_snake_case)]
pub mod fs {
    pub fn read_to_string(path: &str) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }

    // PLAN-681: tree/basename host in the standalone a2r-std crate (promoted
    // to a real dependency). Re-exported here so both generated spellings —
    // `a2r_std::fs::tree` and the qualify_a2r_std-post-processed
    // `auto_lang::a2r_std::fs::tree` — resolve to the ONE implementation
    // (tests/fs_tree_parity.rs pins the VM byte parity).
    pub use auto_native_std::fs::{basename, tree};
    // PLAN-687: chunked-read envelope re-export (trans File 表映射发射
    // auto_lang::a2r_std::fs::read_text_range —— facade 面)。
    pub use auto_native_std::fs::read_text_range;

    pub fn read_text<S: AsRef<str>>(path: S) -> String {
        std::fs::read_to_string(path.as_ref()).unwrap_or_default()
    }

    /// PLAN-044: versioned source read envelope (see `versioned_save`).
    pub fn versioned_read(path: impl AsRef<str>) -> String {
        crate::versioned_save::read_envelope(path.as_ref())
    }

    /// PLAN-044: versioned atomic save envelope (`mode` = create | replace).
    pub fn versioned_write(
        path: impl AsRef<str>,
        expected_version: impl AsRef<str>,
        content: impl AsRef<str>,
        mode: impl AsRef<str>,
    ) -> String {
        crate::versioned_save::write_envelope(
            path.as_ref(),
            expected_version.as_ref(),
            content.as_ref(),
            mode.as_ref(),
        )
    }

    pub fn write(path: impl AsRef<str>, content: impl AsRef<str>) -> bool {
        std::fs::write(path.as_ref(), content.as_ref()).is_ok()
    }

    pub fn exists(path: impl AsRef<str>) -> bool {
        std::path::Path::new(path.as_ref()).exists()
    }

    pub fn create_dir(path: impl AsRef<str>) -> i64 {
        ::auto_native_std::fs::create_dir(path.as_ref()) as i64
    }

    /// Plan 742 D9: 与独立 a2r-std crate 的 fs::list_dir 对齐（直接子文件名，
    /// 非递归，跳过点文件，排序）。NOTES-001 r4 T-12 收据枚举所需。
    pub fn dir_names(path: impl AsRef<str>) -> Vec<String> {
        let mut names: Vec<String> = match std::fs::read_dir(path.as_ref()) {
            Ok(rd) => rd
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .filter(|n| !n.starts_with('.'))
                .collect(),
            Err(_) => return Vec::new(),
        };
        names.sort();
        names
    }

    /// 与独立 a2r-std crate 的 fs::mkdir_all 同名对齐（NOTES-001 r3 需要）。
    pub fn mkdir_all(path: impl AsRef<str>) -> bool {
        std::fs::create_dir_all(path.as_ref()).is_ok()
    }

    pub fn write_text(path: impl AsRef<str>, content: impl AsRef<str>) -> i64 {
        ::auto_native_std::fs::write_text(path.as_ref(), content.as_ref()) as i64
    }

    pub fn copy(src: impl AsRef<str>, dst: impl AsRef<str>) -> i64 {
        ::auto_native_std::fs::copy(src.as_ref(), dst.as_ref()) as i64
    }

    pub use ::auto_native_std::fs::{
        b64_inspect, canonical, copy_int, copy_recursive, file_identity, join, metadata, mtime,
        parent, read_dir, read_file_b64, read_int_bytes, remove_dir, remove_dir_all, rename, size,
        write_b64_exclusive, write_int_bytes,
    };

    pub fn read_bytes(path: impl AsRef<str>) -> Vec<u8> {
        std::fs::read(path.as_ref()).unwrap_or_default()
    }

    pub fn delete(path: impl AsRef<str>) -> i64 {
        ::auto_native_std::fs::delete(path.as_ref()) as i64
    }

    pub fn is_dir(path: impl AsRef<str>) -> bool {
        std::path::Path::new(path.as_ref()).is_dir()
    }

    /// PLAN-1445: restricted regular-file open via OS default handler (no shell
    /// interpolation, no generic process execution).
    /// Returns: 0 = requested, 1 = invalid/missing/dir/symlink,
    ///          2 = opener missing/spawn failed/unsupported, 3 = no display.
    pub fn open_default(path: impl AsRef<str>) -> i64 {
        let raw_str = path.as_ref();
        if raw_str.is_empty() || raw_str.contains('\0') {
            return 1;
        }
        let raw = std::path::Path::new(raw_str);
        let Ok(meta) = std::fs::symlink_metadata(raw) else {
            return 1;
        };
        if meta.file_type().is_symlink() || !meta.is_file() {
            return 1;
        }
        let Ok(canonical) = std::fs::canonicalize(raw) else {
            return 1;
        };
        let Ok(cmeta) = std::fs::symlink_metadata(&canonical) else {
            return 1;
        };
        if cmeta.file_type().is_symlink() || !cmeta.is_file() {
            return 1;
        }
        open_default_canonical(&canonical)
    }

    #[cfg(target_os = "linux")]
    fn open_default_canonical(canonical: &std::path::Path) -> i64 {
        let has_display = std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty())
            || std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
        if !has_display {
            return 3;
        }
        match std::process::Command::new("xdg-open").arg(canonical).spawn() {
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                0
            }
            Err(_) => 2,
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn open_default_canonical(_canonical: &std::path::Path) -> i64 {
        // Non-Linux hosts wire OS-native openers (e.g. ShellExecuteW) via UI host bridge.
        2
    }

    pub fn is_binary(path: impl AsRef<str>) -> i32 {
        match std::fs::read(path.as_ref()) {
            Ok(bytes) => {
                if bytes.windows(2).any(|w| w == [0, 0]) {
                    1
                } else {
                    0
                }
            }
            Err(_) => 0,
        }
    }

    pub fn file_size(path: impl AsRef<str>) -> i64 {
        match std::fs::metadata(path.as_ref()) {
            Ok(meta) => meta.len() as i64,
            Err(_) => -1,
        }
    }

    /// PLAN-714 r3 R3-T1: File.read_bytes 的 list 形（VM read_bytes→int
    /// list 同源——a2r 轨裸 `list` 动态型=Vec<Value>，元素=Int 值）。
    pub fn read_bytes_list(path: impl AsRef<str>) -> Vec<serde_json::Value> {
        std::fs::read(path.as_ref())
            .unwrap_or_default()
            .into_iter()
            .map(|b| serde_json::Value::from(b as i64))
            .collect()
    }

    /// Keep the concrete list signature: it also constrains untyped empty
    /// lists at generated call sites. All representations share validation.
    pub fn write_bytes_list(path: impl AsRef<str>, data: Vec<serde_json::Value>) -> i64 {
        write_byte_values(path.as_ref(), data.into_iter())
    }

    /// Typed arrays and borrowed language []T parameters need no ownership
    /// transfer. Do not use this generic entry for unconstrained empty lists.
    pub fn write_bytes_slice<T: Clone + Into<serde_json::Value>>(
        path: impl AsRef<str>,
        data: &[T],
    ) -> i64 {
        write_byte_values(path.as_ref(), data.iter().cloned().map(Into::into))
    }

    /// json.parse produces a Value, not a Vec<Value>. Reject non-array input
    /// before any filesystem operation, including null and malformed JSON.
    pub fn write_bytes_json(path: impl AsRef<str>, data: &serde_json::Value) -> i64 {
        match data.as_array() {
            Some(values) => write_byte_values(path.as_ref(), values.iter().cloned()),
            None => -1,
        }
    }

    fn write_byte_values(path: &str, data: impl Iterator<Item = serde_json::Value>) -> i64 {
        let bytes: Option<Vec<u8>> = data.map(|value| value.as_i64().map(|n| n as u8)).collect();
        match bytes {
            Some(bytes) => ::auto_native_std::fs::write_bytes(path, &bytes) as i64,
            None => -1,
        }
    }

    pub fn walk(dir: impl AsRef<str>) -> String {
        fn do_walk(dir: &str, entries: &mut Vec<String>) {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for entry in rd.flatten() {
                    let path = entry.path();
                    let path_str = path.to_string_lossy().replace("\\", "/");
                    entries.push(format!("\"{}\"", path_str));
                    if path.is_dir() {
                        do_walk(path_str.as_str(), entries);
                    }
                }
            }
        }
        let mut entries: Vec<String> = Vec::new();
        do_walk(dir.as_ref(), &mut entries);
        if entries.is_empty() {
            "[]".to_string()
        } else {
            format!("[{}]", entries.join(","))
        }
    }

    /// PLAN-006/auto-pacs: `fs.list_dir` was the old codegen name for the
    /// recursive flat JSON listing now implemented by `walk`.
    pub fn list_dir(dir: impl AsRef<str>) -> String {
        walk(dir)
    }

    pub fn append_text(path: impl AsRef<str>, content: impl AsRef<str>) {
        use std::fs::OpenOptions;
        use std::io::Write;
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path.as_ref())
        {
            let _ = file.write_all(content.as_ref().as_bytes());
        }
    }
}

/// Parse ~/.claude/settings.json into (api_key, base_url, vars HashMap)
/// Returns (None, None, empty_map) if parsing fails

// =============================================================================
// Utility functions for a2r transpiler
// =============================================================================

/// Sleep for the specified number of milliseconds
pub fn sleep_ms(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}

/// AutoLang's http module — async HTTP helpers
///
/// PLAN-724 T-05：网络执行单源化——本模块全部请求改走独立 a2r-std crate
/// 的共享 async 内核（`::auto_native_std::http::client`，reqwest async + 固定
/// runtime + 有界准入 + owned typed 结果）。reqwest::blocking、
/// spawn_blocking 与每请求线程全部退役。历史签名（认证 tuple 形状、
/// last_status 线程局部）逐字节保留；线程局部状态只作同步兼容信息，
/// 异步消费使用调用方 own 的返回值（不依赖 TLS 关联并发请求）。
#[allow(non_snake_case)]
pub mod http {
    use ::auto_native_std::http::client::{self, ClientError, HttpRequest};

    // PLAN-727 T-06：文件传输公共面——本 facade 是**转发壳**，执行全部走
    // 独立 crate 的共享传输核心（a2r_std::http::transfer）；独立转译产物
    // 直发 `a2r_std::http::transfer_*`（同词汇同形）。
    pub use ::auto_native_std::http::{
        cancel_transfer_by_id, transfer_cancel, transfer_download, transfer_error,
        transfer_next_progress, transfer_upload, transfer_wait, transfer_wait_async,
        transfer_wait_typed, FileTransfer, TransferObserver,
    };

    // PLAN-729 T-02：服务端文件响应公共面——同形转发（描述符 + 纯协议
    // 决策在 a2r_std::http::server_file；宿主执行在
    // crate::http_file_service，供 VM 与生成 Rust 两腿共用）。
    pub use ::auto_native_std::http::{
        file_response, FileInitError, FileInitErrorKind, FileProtocolDecision, FileRangePlan,
        FileRequestConditions, FileResponse, FileResponseOptions, RepresentationValidators,
    };

    // PLAN-736 T-02：服务端上传公共面——同形转发（730 上传 glue 生成后经
    // api_gen qualify_a2r_std 落到 auto_lang::a2r_std::http；此前缺此转发
    // 使生成上传后端 E0425——727 transfer/729 file 壳均有、upload 漏网）。
    pub use ::auto_native_std::http::{
        cancel_upload_session, failed_session, install_upload_executor,
        parse_upload_receive_options, upload_commit, upload_error, upload_metadata,
        upload_metadata_json, upload_receive, upload_reject, upload_request_from_parts,
        UploadBodyStream, UploadErrorKind, UploadExecutor, UploadPhase, UploadPhaseHook,
        UploadReceipt, UploadReceiveMode, UploadReceiveOptions, UploadReceivedMeta, UploadRequest,
        UploadServeLimits, UploadSession, UploadSessionState,
    };

    fn auth_request_json(url: &str, body: &str, api_key: &str, bearer: bool) -> HttpRequest {
        let mut req = HttpRequest::new("POST", url);
        req.headers
            .push(("content-type".into(), "application/json".into()));
        if bearer {
            req.headers
                .push(("Authorization".into(), format!("Bearer {}", api_key)));
        } else {
            req.headers.push(("x-api-key".into(), api_key.to_string()));
            req.headers
                .push(("anthropic-version".into(), "2023-06-01".into()));
        }
        req.body = Some(body.as_bytes().to_vec());
        req
    }

    fn error_message(e: &ClientError) -> String {
        match e {
            ClientError::Transport(m) => m.clone(),
            other => format!("{other}"),
        }
    }

    pub use ::auto_native_std::http::{delete, get, post_json_reply, put, Response};

    /// Two-argument synchronous POST returning a full `Response`.
    /// Kept separate from 3-arg `async fn post` and 3-arg `fn post_sync`.
    pub fn post_response(url: &str, body: &str) -> Response {
        ::auto_native_std::http::post(url, body)
    }

    /// Send a JSON POST from a synchronous source-level API handler.
    pub fn post_json(url: &str, body: &str) -> String {
        let mut request = HttpRequest::new("POST", url);
        request
            .headers
            .push(("Content-Type".into(), "application/json".into()));
        request.body = Some(body.as_bytes().to_vec());
        client::execute_sync_facade(request)
            .map(|response| String::from_utf8_lossy(&response.body).into_owned())
            .unwrap_or_default()
    }

    /// Async HTTP POST with Anthropic API headers.
    /// Returns (status, body, error, kind) for constructing a local HttpResponse.
    /// 内核 async 执行：排队/建立/读体全程让出执行线程；丢弃 future 即取消。
    pub async fn post(url: &str, body: &str, api_key: &str) -> (i32, String, String, String) {
        let req = auth_request_json(url, body, api_key, false);
        match client::execute(req).await {
            Ok(resp) => {
                let status = resp.status as i32;
                let resp_body = String::from_utf8_lossy(&resp.body).into_owned();
                if (200..300).contains(&status) {
                    (status, resp_body, String::new(), "ok".to_string())
                } else {
                    (
                        status,
                        resp_body,
                        format!("HTTP {}", status),
                        "error".to_string(),
                    )
                }
            }
            Err(e) => (0, String::new(), error_message(&e), "error".to_string()),
        }
    }

    /// Synchronous HTTP POST — blocking version for use in non-async contexts.
    /// Used by Auto's http.post_sync() when transpiled via a2r.
    /// 同步桥接边界：仅在允许阻塞的边界调用；async 上下文请用 [`post`]。
    pub fn post_sync(
        url: impl AsRef<str>,
        body: impl AsRef<str>,
        api_key: impl AsRef<str>,
    ) -> (i32, String) {
        let req = auth_request_json(url.as_ref(), body.as_ref(), api_key.as_ref(), false);
        match client::execute_blocking(req) {
            Ok(resp) => (
                resp.status as i32,
                String::from_utf8_lossy(&resp.body).into_owned(),
            ),
            Err(e) => (0, error_message(&e)),
        }
    }

    /// Async HTTP POST with Bearer token auth (for OpenAI-compatible APIs).
    /// Returns (status, body).
    pub async fn post_bearer(
        url: impl AsRef<str>,
        body: impl AsRef<str>,
        api_key: impl AsRef<str>,
    ) -> (i32, String) {
        let req = auth_request_json(url.as_ref(), body.as_ref(), api_key.as_ref(), true);
        match client::execute(req).await {
            Ok(resp) => (
                resp.status as i32,
                String::from_utf8_lossy(&resp.body).into_owned(),
            ),
            Err(e) => (0, format!("HTTP error: {}", error_message(&e))),
        }
    }

    thread_local! {
        static LAST_HTTP_STATUS: std::cell::Cell<i32> = std::cell::Cell::new(0);
    }

    pub fn set_last_status(status: i32) {
        LAST_HTTP_STATUS.with(|s| s.set(status));
    }

    pub fn last_status() -> i32 {
        LAST_HTTP_STATUS.with(|s| s.get())
    }

    /// Synchronous HTTP POST with Bearer token auth.
    pub fn post_bearer_sync(
        url: impl AsRef<str>,
        body: impl AsRef<str>,
        api_key: impl AsRef<str>,
    ) -> (i32, String) {
        let req = auth_request_json(url.as_ref(), body.as_ref(), api_key.as_ref(), true);
        match client::execute_sync_facade(req) {
            Ok(resp) => (
                resp.status as i32,
                String::from_utf8_lossy(&resp.body).into_owned(),
            ),
            Err(e) => (0, format!("HTTP error: {}", error_message(&e))),
        }
    }
}

/// Backward-compat: delegates to http::post
pub async fn http_post(url: &str, body: &str, api_key: &str) -> (i32, String, String, String) {
    http::post(url, body, api_key).await
}

/// Simple DJB2 hash for string → directory-safe name
pub fn simple_hash(s: &str) -> String {
    let mut hash: u64 = 5381;
    for b in s.bytes() {
        hash = hash.wrapping_mul(33).wrapping_add(b as u64);
    }
    format!("{:x}", hash)
}

/// Current timestamp as seconds since epoch (for session file naming)
pub fn time_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}", duration.as_secs())
}

// =============================================================================
// Shell module for a2r transpiler
// =============================================================================

#[allow(non_snake_case)]
pub mod shell {
    fn json_escape(s: &str) -> String {
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "")
    }

    pub fn exec(cmd: impl AsRef<str>, timeout_ms: i32) -> String {
        use std::process::{Command, Stdio};
        use std::time::{Duration, Instant};

        fn make_cmd(c: &str) -> Command {
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                let mut cmd = Command::new("cmd");
                cmd.args(["/C", c]).creation_flags(0x08000000);
                cmd
            }
            #[cfg(not(target_os = "windows"))]
            {
                let mut cmd = Command::new("sh");
                cmd.arg("-c").arg(c);
                cmd
            }
        }

        let result = if timeout_ms > 0 {
            let mut child = make_cmd(cmd.as_ref())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn();
            match child {
                Ok(ref mut child) => {
                    let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64);
                    loop {
                        match child.try_wait() {
                            Ok(Some(status)) => {
                                let mut stdout_buf = Vec::new();
                                let mut stderr_buf = Vec::new();
                                if let Some(mut out) = child.stdout.take() {
                                    let _ = std::io::Read::read_to_end(&mut out, &mut stdout_buf);
                                }
                                if let Some(mut err) = child.stderr.take() {
                                    let _ = std::io::Read::read_to_end(&mut err, &mut stderr_buf);
                                }
                                let stdout = String::from_utf8_lossy(&stdout_buf);
                                let stderr = String::from_utf8_lossy(&stderr_buf);
                                let code = status.code().unwrap_or(-1);
                                return format!(
                                    r#"{{"exit_code":{},"stdout":"{}","stderr":"{}"}}"#,
                                    code,
                                    json_escape(&stdout),
                                    json_escape(&stderr)
                                );
                            }
                            Ok(None) => {
                                if Instant::now() >= deadline {
                                    let _ = child.kill();
                                    return r#"{"exit_code":-1,"stdout":"","stderr":"timeout"}"#
                                        .to_string();
                                }
                                std::thread::sleep(Duration::from_millis(50));
                            }
                            Err(e) => {
                                return format!(
                                    r#"{{"exit_code":-1,"stdout":"","stderr":"{}"}}"#,
                                    json_escape(&e.to_string())
                                );
                            }
                        }
                    }
                }
                Err(e) => format!(
                    r#"{{"exit_code":-1,"stdout":"","stderr":"{}"}}"#,
                    json_escape(&e.to_string())
                ),
            }
        } else {
            let output = make_cmd(cmd.as_ref()).output();
            match output {
                Ok(o) => {
                    let stdout = String::from_utf8_lossy(&o.stdout);
                    let stderr = String::from_utf8_lossy(&o.stderr);
                    let code = o.status.code().unwrap_or(-1);
                    format!(
                        r#"{{"exit_code":{},"stdout":"{}","stderr":"{}"}}"#,
                        code,
                        json_escape(&stdout),
                        json_escape(&stderr)
                    )
                }
                Err(e) => format!(
                    r#"{{"exit_code":-1,"stdout":"","stderr":"{}"}}"#,
                    json_escape(&e.to_string())
                ),
            }
        };
        result
    }
}

// =============================================================================
// Regex module for a2r transpiler
// =============================================================================

#[allow(non_snake_case)]
pub mod re {
    pub fn r#match(pattern: &str, text: &str) -> i32 {
        match ::regex::Regex::new(pattern) {
            Ok(re) => {
                if re.is_match(text) {
                    1
                } else {
                    0
                }
            }
            Err(_) => 0,
        }
    }

    /// PLAN-714 r3 R3-T1: Regex.test→bool（VM 实参序 (text, pattern)
    /// 同源——stdlib.rs P-053-6 Regex.test(text, pat)）。
    pub fn test(text: &str, pattern: &str) -> bool {
        match ::regex::Regex::new(pattern) {
            Ok(re) => re.is_match(text),
            Err(_) => false,
        }
    }

    /// PLAN-714 r3 R3-T1: Regex.replace（VM shim_regex_replace 同语义——
    /// flags 含 g=replace_all 否则首替；replacement 直传 as_str 同 $ 语义）。
    pub fn replace(text: &str, pattern: &str, replacement: &str, flags: &str) -> String {
        match ::regex::Regex::new(pattern) {
            Ok(re) => {
                if flags.contains('g') {
                    re.replace_all(text, replacement).into_owned()
                } else {
                    re.replace(text, replacement).into_owned()
                }
            }
            Err(_) => text.to_string(),
        }
    }

    pub fn find_all(pattern: &str, text: &str) -> String {
        match ::regex::Regex::new(pattern) {
            Ok(re) => {
                let matches: Vec<String> = re
                    .find_iter(text)
                    .map(|m| format!("\"{}\"", m.as_str()))
                    .collect();
                if matches.is_empty() {
                    "[]".to_string()
                } else {
                    format!("[{}]", matches.join(","))
                }
            }
            Err(_) => "[]".to_string(),
        }
    }
}

// =============================================================================
// Frame module for a2r transpiler（PLAN-716 组B——供②帧时间戳观测通道，
// VM native 9918/9919 同源；AUTO_FRAME_BENCH 门控在通道层，双轨同源读）
// =============================================================================

/// AutoLang's frame module — 帧时间戳只读观测（单调毫秒；未捕获=0）。
pub mod frame {
    /// PLAN-725 T-06 供⑬：a2r 臂值域收窄 i64→i32（saturating——SD-B §3b
    /// 口径：毫秒值域 <2^31≈24.8 天，进程起点起算单调时源在值域内）。
    /// 此前 i64 直赋 .at `int`（i32）字段 → E0308 mismatched types（下游
    /// a2r regen 实录）；VM 轨 9918/9919 lane 不受影响（i64 内部态）。
    pub(crate) fn narrow_i32(ms: i64) -> i32 {
        ms.clamp(i32::MIN as i64, i32::MAX as i64) as i32
    }

    /// 帧开始时间戳（桌面 update 入口到达时刻）。
    ///
    /// PLAN-814 frame 清边：SDK 不含 UI 实现，经 PLAN-779 进程默认
    /// FrameProvider 端口单源供值（VM native 9918/9919 同端口同源）——
    /// 桌面帧泵由上层 UI 宿主安装 FrameBenchProvider
    /// （auto-lang ui::frame_provider，优先级合同见其文档）。缺 provider
    /// （无泵进程/纯 SDK）按通道语义"未捕获=0"。
    pub fn begin_ms() -> i32 {
        narrow_i32(
            crate::host_runtime::host_capabilities::process_default_frame_provider()
                .map(|p| p.begin_ms())
                .unwrap_or(0),
        )
    }

    /// 呈现完成时间戳（711 帧泵消费时刻，≥ present 返回）。
    ///
    /// 供值端口同 [`begin_ms`]（PLAN-814 frame 清边后单源）。
    pub fn present_ms() -> i32 {
        narrow_i32(
            crate::host_runtime::host_capabilities::process_default_frame_provider()
                .map(|p| p.present_ms())
                .unwrap_or(0),
        )
    }
}

// =============================================================================
// Diff module for a2r transpiler（PLAN-714 r3 R3-T1——703 imara 引擎包络，
// VM native 9915/9916/9917/9921 同源；code-editor 门双轨——feature 关=panic
// 同 shim fallback 形[native.rs 非门控段同文案]。
// PLAN-807：直调 auto-text-core 单源（零 crate::ui 引用）——diff_snapshots
// 经 EditorSnapshotProvider 进程默认端口供值（UI 宿主安装 adapter；缺
// provider = 无法找到相应 editor → 既有 err envelope，missing=key_a）。
// =============================================================================

/// AutoLang's diff module — envelope JSON wrappers over the diff engine.
#[allow(non_snake_case)]
pub mod diff {
    #[cfg(feature = "code-editor")]
    pub fn diff_files(path_a: &str, path_b: &str, ctx: i64) -> String {
        auto_text_core::diff::envelope::diff_files_envelope_from_paths(
            path_a,
            path_b,
            ctx.max(0) as usize,
        )
    }

    #[cfg(not(feature = "code-editor"))]
    pub fn diff_files(_path_a: &str, _path_b: &str, _ctx: i64) -> String {
        panic!("diff_files: the `code-editor` feature is disabled")
    }

    /// 窗口投影形（PLAN-716 组C——rows_total+truncated 激活；offset/limit
    /// 钳非负）。
    #[cfg(feature = "code-editor")]
    pub fn diff_files_window(
        path_a: &str,
        path_b: &str,
        ctx: i64,
        rows_offset: i64,
        rows_limit: i64,
    ) -> String {
        auto_text_core::diff::envelope::diff_files_envelope_from_paths_window(
            path_a,
            path_b,
            ctx.max(0) as usize,
            rows_offset.max(0) as usize,
            rows_limit.max(0) as usize,
        )
    }

    #[cfg(feature = "code-editor")]
    pub fn diff_dirs(path_a: &str, path_b: &str) -> String {
        auto_text_core::diff::envelope::diff_dirs_envelope(path_a, path_b)
    }

    #[cfg(not(feature = "code-editor"))]
    pub fn diff_dirs(_path_a: &str, _path_b: &str) -> String {
        panic!("diff_dirs: the `code-editor` feature is disabled")
    }

    #[cfg(feature = "code-editor")]
    pub fn diff_snapshots(key_a: &str, key_b: &str) -> String {
        use auto_text_core::diff::envelope::DiffSnapshotsPair;
        // 进程默认端口（a2r 编译轨无 VM 实例句柄；UI 宿主经
        // install_ui_host_capabilities 安装 adapter）。判错优先 key_a 先
        //（冻结序）；缺 provider = 无法找到相应 editor。
        let pair = match crate::host_runtime::host_capabilities::process_default_editor_snapshot_provider() {
            Some(provider) => match (provider.snapshot(key_a), provider.snapshot(key_b)) {
                (Some(sa), Some(sb)) => DiffSnapshotsPair::Both(sa, sb),
                (None, _) => DiffSnapshotsPair::Missing(key_a.to_string()),
                (Some(_), None) => DiffSnapshotsPair::Missing(key_b.to_string()),
            },
            None => DiffSnapshotsPair::Missing(key_a.to_string()),
        };
        auto_text_core::diff::envelope::diff_snapshots_envelope_snapshots(pair)
    }

    #[cfg(not(feature = "code-editor"))]
    pub fn diff_snapshots(_key_a: &str, _key_b: &str) -> String {
        panic!("diff_snapshots: the `code-editor` feature is disabled")
    }

    /// PLAN-1239: query authorized `diff.provider/v1` and `diff.filter/v1` catalog JSON.
    pub fn code_editor_ape_diff_catalog() -> String {
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => provider.ape_diff_catalog(),
            None => "{\"providers\":[],\"filters\":[],\"err\":\"\"}".to_string(),
        }
    }

    /// PLAN-1239: execute APE extended diff with automatic fallback to native text diff.
    pub fn code_editor_ape_diff(
        path_a: &str,
        path_b: &str,
        ctx: i64,
        provider_id: &str,
        filter_id: &str,
        hide_unimportant: bool,
    ) -> String {
        let ctx_u = ctx.max(0) as usize;
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => {
                provider.ape_diff(path_a, path_b, ctx_u, provider_id, filter_id, hide_unimportant)
            }
            None => crate::host_runtime::host_capabilities::fallback_native_ape_diff(
                path_a,
                path_b,
                ctx_u,
                hide_unimportant,
            ),
        }
    }
}

/// PLAN-1241: APE `ui.editor_tab/v1` native bridge (`9943..=9946`).
pub mod ape {
    pub fn code_editor_ape_tab_open(
        plugin_id: impl AsRef<str>,
        tab_type: impl AsRef<str>,
        init_json: impl AsRef<str>,
    ) -> String {
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => {
                provider.ape_tab_open(plugin_id.as_ref(), tab_type.as_ref(), init_json.as_ref())
            }
            None => "{\"ok\":false,\"tab_id\":\"\",\"plugin_id\":\"\",\"tab_type\":\"\",\"title\":\"\",\"status\":\"closed\",\"request_gen\":0,\"view\":null,\"host_action\":null,\"err\":\"ape host disabled\"}".to_string(),
        }
    }

    pub fn code_editor_ape_tab_event(
        tab_id: impl AsRef<str>,
        action: impl AsRef<str>,
        payload_json: impl AsRef<str>,
    ) -> String {
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => {
                provider.ape_tab_event(tab_id.as_ref(), action.as_ref(), payload_json.as_ref())
            }
            None => format!(
                "{{\"ok\":false,\"tab_id\":{},\"plugin_id\":\"\",\"tab_type\":\"\",\"title\":\"\",\"status\":\"closed\",\"request_gen\":0,\"view\":null,\"host_action\":null,\"err\":\"ape host disabled\"}}",
                serde_json::to_string(tab_id.as_ref()).unwrap_or_else(|_| "\"\"".into())
            ),
        }
    }

    pub fn code_editor_ape_tab_close(tab_id: impl AsRef<str>) -> String {
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => provider.ape_tab_close(tab_id.as_ref()),
            None => format!(
                "{{\"ok\":false,\"tab_id\":{},\"closed\":false,\"err\":\"ape host disabled\"}}",
                serde_json::to_string(tab_id.as_ref()).unwrap_or_else(|_| "\"\"".into())
            ),
        }
    }

    pub fn code_editor_ape_tab_view(tab_id: impl AsRef<str>) -> String {
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => provider.ape_tab_view(tab_id.as_ref()),
            None => format!(
                "{{\"ok\":false,\"tab_id\":{},\"plugin_id\":\"\",\"tab_type\":\"\",\"title\":\"\",\"status\":\"closed\",\"request_gen\":0,\"view\":null,\"host_action\":null,\"err\":\"ape host disabled\"}}",
                serde_json::to_string(tab_id.as_ref()).unwrap_or_else(|_| "\"\"".into())
            ),
        }
    }

    /// PLAN-1244: query authorized `process.task/v1` task catalog JSON.
    pub fn code_editor_ape_task_catalog() -> String {
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => provider.ape_task_catalog(),
            None => "{\"tasks\":[],\"err\":\"\"}".to_string(),
        }
    }

    /// PLAN-1244: run a controlled `process.task/v1` task.
    pub fn code_editor_ape_task_run(
        plugin_id: impl AsRef<str>,
        task_id: impl AsRef<str>,
        args_json: impl AsRef<str>,
        workspace_root: impl AsRef<str>,
    ) -> String {
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => provider.ape_task_run(
                plugin_id.as_ref(),
                task_id.as_ref(),
                args_json.as_ref(),
                workspace_root.as_ref(),
            ),
            None => serde_json::json!({
                "ok": false,
                "run_id": "",
                "plugin_id": plugin_id.as_ref(),
                "task_id": task_id.as_ref(),
                "status": "failed",
                "exit_code": serde_json::Value::Null,
                "chunks": [],
                "next_seq": 0,
                "output_truncated": false,
                "elapsed_ms": 0,
                "problems": [],
                "err": "ape host disabled",
            })
            .to_string(),
        }
    }

    /// PLAN-1244: incrementally poll a `process.task/v1` run.
    pub fn code_editor_ape_task_poll(run_id: impl AsRef<str>, since_seq: i64) -> String {
        let seq = since_seq.max(0) as u64;
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => provider.ape_task_poll(run_id.as_ref(), seq),
            None => serde_json::json!({
                "ok": false,
                "run_id": run_id.as_ref(),
                "plugin_id": "",
                "task_id": "",
                "status": "failed",
                "exit_code": serde_json::Value::Null,
                "chunks": [],
                "next_seq": 0,
                "output_truncated": false,
                "elapsed_ms": 0,
                "problems": [],
                "err": "ape host disabled",
            })
            .to_string(),
        }
    }

    /// PLAN-1244: cancel and reap a running `process.task/v1` task.
    pub fn code_editor_ape_task_cancel(run_id: impl AsRef<str>) -> String {
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => provider.ape_task_cancel(run_id.as_ref()),
            None => serde_json::json!({
                "ok": false,
                "run_id": run_id.as_ref(),
                "cancelled": false,
                "err": "ape host disabled",
            })
            .to_string(),
        }
    }

    /// PLAN-1295: viewport incremental syntax highlighting (`editor.syntax/v2`).
    pub fn code_editor_ape_syntax_viewport(
        key: impl AsRef<str>,
        start_line: i64,
        end_line: i64,
        carry_state: impl AsRef<str>,
    ) -> String {
        let start = start_line.max(0) as usize;
        let end = end_line.max(0) as usize;
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => {
                provider.ape_syntax_viewport(key.as_ref(), start, end, carry_state.as_ref())
            }
            None => serde_json::json!({
                "ok": false,
                "key": key.as_ref(),
                "plugin_id": "",
                "generation": 0,
                "revision": 0,
                "start_line": start,
                "tokens": [],
                "next_state": serde_json::Value::Null,
                "err": "ape host disabled",
            })
            .to_string(),
        }
    }

    /// PLAN-1295: custom folding ranges (`editor.folding/v1`).
    pub fn code_editor_ape_folding(
        key: impl AsRef<str>,
        start_line: i64,
        end_line: i64,
    ) -> String {
        let start = start_line.max(0) as usize;
        let end = end_line.max(0) as usize;
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => provider.ape_folding(key.as_ref(), start, end),
            None => serde_json::json!({
                "ok": false,
                "key": key.as_ref(),
                "plugin_id": "",
                "generation": 0,
                "revision": 0,
                "ranges": [],
                "err": "ape host disabled",
            })
            .to_string(),
        }
    }

    /// PLAN-1295: readonly editor decorations (`editor.decoration/v1`).
    pub fn code_editor_ape_decorations(
        key: impl AsRef<str>,
        start_line: i64,
        end_line: i64,
    ) -> String {
        let start = start_line.max(0) as usize;
        let end = end_line.max(0) as usize;
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => provider.ape_decorations(key.as_ref(), start, end),
            None => serde_json::json!({
                "ok": false,
                "key": key.as_ref(),
                "plugin_id": "",
                "generation": 0,
                "revision": 0,
                "items": [],
                "err": "ape host disabled",
            })
            .to_string(),
        }
    }

    /// PLAN-1296: dual-track LSP documentSymbol + syntax outline fallback.
    pub fn code_editor_ape_lsp_symbols(
        key: impl AsRef<str>,
        file_path: impl AsRef<str>,
    ) -> String {
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => provider.ape_lsp_symbols(key.as_ref(), file_path.as_ref()),
            None => serde_json::json!({
                "ok": false,
                "key": key.as_ref(),
                "file_path": file_path.as_ref(),
                "source": "none",
                "symbols": [],
                "outline": [],
                "err": "ape host disabled",
            })
            .to_string(),
        }
    }

    /// PLAN-1296: LSP definition / references navigation.
    pub fn code_editor_ape_lsp_navigate(
        key: impl AsRef<str>,
        file_path: impl AsRef<str>,
        mode: impl AsRef<str>,
        line: i64,
        col: i64,
    ) -> String {
        let l = line.max(0) as usize;
        let c = col.max(0) as usize;
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => {
                provider.ape_lsp_navigate(key.as_ref(), file_path.as_ref(), mode.as_ref(), l, c)
            }
            None => serde_json::json!({
                "ok": false,
                "key": key.as_ref(),
                "file_path": file_path.as_ref(),
                "mode": mode.as_ref(),
                "locations": [],
                "err": "ape host disabled",
            })
            .to_string(),
        }
    }

    /// PLAN-1296: LSP document formatting.
    pub fn code_editor_ape_lsp_format(
        key: impl AsRef<str>,
        file_path: impl AsRef<str>,
        tab_size: i64,
        insert_spaces: bool,
    ) -> String {
        let ts = tab_size.max(1) as u32;
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => {
                provider.ape_lsp_format(key.as_ref(), file_path.as_ref(), ts, insert_spaces)
            }
            None => serde_json::json!({
                "ok": false,
                "key": key.as_ref(),
                "file_path": file_path.as_ref(),
                "revision": 0,
                "edits": [],
                "err": "ape host disabled",
            })
            .to_string(),
        }
    }

    /// PLAN-1296: document lifecycle event hook (`did_open|did_change|did_save|did_close`).
    pub fn code_editor_ape_doc_event(
        key: impl AsRef<str>,
        kind: impl AsRef<str>,
        file_path: impl AsRef<str>,
    ) -> String {
        match crate::host_runtime::host_capabilities::process_default_code_editor_host_provider() {
            Some(provider) => {
                provider.ape_doc_event(key.as_ref(), kind.as_ref(), file_path.as_ref())
            }
            None => serde_json::json!({
                "ok": false,
                "key": key.as_ref(),
                "kind": kind.as_ref(),
                "file_path": file_path.as_ref(),
                "revision": 0,
                "dispatched_plugins": [],
                "lsp_notified": false,
                "stale_skipped": false,
                "debounced": false,
                "err": "ape host disabled",
            })
            .to_string(),
        }
    }

    /// PLAN-1605 (9958): query installed `explorer.preview/v1` plugin catalog JSON.
    pub fn explorer_ape_preview_catalog() -> String {
        match crate::host_runtime::host_capabilities::process_default_explorer_preview_host_provider()
        {
            Some(provider) => provider.preview_catalog(),
            None => r#"{"ok":false,"status":"unavailable","plugins":[]}"#.to_string(),
        }
    }

    /// PLAN-1605 (9959): render preview for `path` via `explorer.preview/v1` host provider.
    pub fn explorer_ape_preview_render(
        path: impl AsRef<str>,
        surface: impl AsRef<str>,
        max_w: i32,
        max_h: i32,
        seq: i32,
    ) -> String {
        match crate::host_runtime::host_capabilities::process_default_explorer_preview_host_provider()
        {
            Some(provider) => {
                provider.preview_render(path.as_ref(), surface.as_ref(), max_w, max_h, seq)
            }
            None => r#"{"ok":false,"status":"unavailable","err":"preview host unavailable"}"#
                .to_string(),
        }
    }

    /// PLAN-1605 (9960): cancel an in-flight preview render by `seq` (`seq <= 0` cancels all).
    pub fn explorer_ape_preview_cancel(seq: i32) -> bool {
        match crate::host_runtime::host_capabilities::process_default_explorer_preview_host_provider()
        {
            Some(provider) => provider.preview_cancel(seq),
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_string_concat_unquotes_strings_and_null_is_catchable() {
        assert_eq!(json_display(&serde_json::json!("中文😀")), "中文😀");
        assert_eq!(json_display(&serde_json::json!(false)), "false");
        assert_eq!(json_display(&serde_json::json!(-3)), "-3");
        assert!(std::panic::catch_unwind(|| json_display(&serde_json::Value::Null)).is_err());
    }

    #[test]
    fn test_list_basic() {
        let list = List::new();
        assert!(list.is_empty());
        assert_eq!(list.len(), 0);

        list.push(1);
        list.push(2);
        list.push(3);

        assert_eq!(list.len(), 3);
        assert_eq!(list.get(0), Some(1));
        assert_eq!(list.get(1), Some(2));
        assert_eq!(list.get(2), Some(3));
    }

    #[test]
    fn test_list_pop() {
        let list: List<i32> = List::new();
        list.push(1);
        list.push(2);

        assert_eq!(list.pop(), Some(2));
        assert_eq!(list.pop(), Some(1));
        assert_eq!(list.pop(), None);
    }

    #[test]
    fn test_may() {
        let some: May<i32> = Some(42);
        let none: May<i32> = None;

        assert_eq!(some.unwrap_or(0), 42);
        assert_eq!(none.unwrap_or(0), 0);
    }
}

#[cfg(test)]
mod plan988_byte_tests {
    #[test]
    fn generated_typed_and_json_byte_lists_match() {
        let dir = tempfile::tempdir().unwrap();
        let typed = dir.path().join("typed.bin");
        let dynamic = dir.path().join("dynamic.bin");
        assert_eq!(
            super::fs::write_bytes_slice(
                typed.to_str().unwrap(),
                &(0i64..=255).collect::<Vec<_>>()
            ),
            0
        );
        assert_eq!(
            super::fs::write_bytes_list(
                dynamic.to_str().unwrap(),
                (0..=255).map(serde_json::Value::from).collect()
            ),
            0
        );
        assert_eq!(
            std::fs::read(typed).unwrap(),
            (0..=255).collect::<Vec<u8>>()
        );
        assert_eq!(
            std::fs::read(dynamic).unwrap(),
            (0..=255).collect::<Vec<u8>>()
        );
    }
    #[test]
    fn generated_bad_bytes_leave_target_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preserved.bin");
        std::fs::write(&path, [42, 128, 255]).unwrap();
        for value in [
            serde_json::json!(true),
            serde_json::json!(1.5),
            serde_json::json!("3"),
            serde_json::json!(null),
        ] {
            assert_eq!(
                super::fs::write_bytes_list(
                    path.to_str().unwrap(),
                    vec![serde_json::json!(0), value]
                ),
                -1
            );
            assert_eq!(std::fs::read(&path).unwrap(), [42, 128, 255]);
        }
        // Preserve the existing Rust i64-to-u8 truncation for integer inputs.
        assert_eq!(
            super::fs::write_bytes_slice(path.to_str().unwrap(), &[i64::MIN, i64::MAX, 256]),
            0
        );
        assert_eq!(std::fs::read(&path).unwrap(), [0, 255, 0]);
    }

    #[test]
    fn plan1295_ape_editor_view_defaults() {
        let syn: serde_json::Value =
            serde_json::from_str(&super::ape::code_editor_ape_syntax_viewport("ed", 0, 50, ""))
                .unwrap();
        assert_eq!(syn["ok"], false);
        assert_eq!(syn["tokens"].as_array().unwrap().len(), 0);

        let fold: serde_json::Value =
            serde_json::from_str(&super::ape::code_editor_ape_folding("ed", 0, 50)).unwrap();
        assert_eq!(fold["ok"], false);
        assert_eq!(fold["ranges"].as_array().unwrap().len(), 0);

        let dec: serde_json::Value =
            serde_json::from_str(&super::ape::code_editor_ape_decorations("ed", 0, 50)).unwrap();
        assert_eq!(dec["ok"], false);
        assert_eq!(dec["items"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn plan1296_ape_lsp_and_doc_event_defaults() {
        let syms: serde_json::Value =
            serde_json::from_str(&super::ape::code_editor_ape_lsp_symbols("ed", "a.at")).unwrap();
        assert_eq!(syms["ok"], false);
        assert_eq!(syms["source"], "none");

        let nav: serde_json::Value = serde_json::from_str(
            &super::ape::code_editor_ape_lsp_navigate("ed", "a.at", "definition", 0, 0),
        )
        .unwrap();
        assert_eq!(nav["ok"], false);
        assert_eq!(nav["mode"], "definition");

        let fmt: serde_json::Value =
            serde_json::from_str(&super::ape::code_editor_ape_lsp_format("ed", "a.at", 4, true))
                .unwrap();
        assert_eq!(fmt["ok"], false);
        assert_eq!(fmt["edits"].as_array().unwrap().len(), 0);

        let ev: serde_json::Value =
            serde_json::from_str(&super::ape::code_editor_ape_doc_event("ed", "did_save", "a.at"))
                .unwrap();
        assert_eq!(ev["ok"], false);
        assert_eq!(ev["kind"], "did_save");
    }

    #[test]
    fn plan1605_explorer_preview_defaults_and_mock_provider() {
        use crate::host_runtime::host_capabilities::{
            clear_process_default_explorer_preview_host_provider,
            set_process_default_explorer_preview_host_provider, ExplorerPreviewHostProvider,
        };
        use std::sync::Arc;

        struct MockPreview;
        impl ExplorerPreviewHostProvider for MockPreview {
            fn preview_catalog(&self) -> String {
                r#"{"ok":true,"status":"ok","plugins":["auto.image.preview"]}"#.to_string()
            }
            fn preview_render(
                &self,
                path: &str,
                surface: &str,
                max_w: i32,
                max_h: i32,
                seq: i32,
            ) -> String {
                serde_json::json!({
                    "ok": true,
                    "path": path,
                    "surface": surface,
                    "max_w": max_w,
                    "max_h": max_h,
                    "seq": seq,
                })
                .to_string()
            }
            fn preview_cancel(&self, seq: i32) -> bool {
                seq == 42
            }
        }

        clear_process_default_explorer_preview_host_provider();
        let cat0: serde_json::Value =
            serde_json::from_str(&super::ape::explorer_ape_preview_catalog()).unwrap();
        assert_eq!(cat0["ok"], false);
        assert_eq!(cat0["status"], "unavailable");
        let ren0: serde_json::Value = serde_json::from_str(
            &super::ape::explorer_ape_preview_render("a.png", "panel", 640, 480, 1),
        )
        .unwrap();
        assert_eq!(ren0["ok"], false);
        assert_eq!(ren0["status"], "unavailable");
        assert!(!super::ape::explorer_ape_preview_cancel(42));

        set_process_default_explorer_preview_host_provider(Arc::new(MockPreview));
        let cat1: serde_json::Value =
            serde_json::from_str(&super::ape::explorer_ape_preview_catalog()).unwrap();
        assert_eq!(cat1["ok"], true);
        let ren1: serde_json::Value = serde_json::from_str(
            &super::ape::explorer_ape_preview_render("photo.jpg", "quick_view", 1280, 960, 7),
        )
        .unwrap();
        assert_eq!(ren1["path"], "photo.jpg");
        assert_eq!(ren1["surface"], "quick_view");
        assert_eq!(ren1["max_w"], 1280);
        assert_eq!(ren1["max_h"], 960);
        assert_eq!(ren1["seq"], 7);
        assert!(super::ape::explorer_ape_preview_cancel(42));
        assert!(!super::ape::explorer_ape_preview_cancel(9));
        clear_process_default_explorer_preview_host_provider();
    }
}
