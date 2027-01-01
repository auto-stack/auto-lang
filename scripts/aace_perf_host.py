"""Add per-thread accounting to the generated application runtime.

Call app::perf_reset() and app::perf_totals() on the thread executing a
segment, outside its invoke() frames. Allocation counts are successful Arena
insertions, not system allocator calls. Generated payload excludes arguments
and model copies entering the Arena. A float payload occupies eight bytes.
"""


_HOST = "fn host(op:i32,x:i32,y:i32,z:i32) -> i32 {"
_VM = "pub fn run_abc(module: usize, entry: i32, args: &[i32]) -> i32 {"


def _once(text: str, anchor: str, replacement: str) -> str:
    if text.count(anchor) != 1:
        raise ValueError(f"expected one application runtime site: {anchor}")
    return text.replace(anchor, replacement, 1)


def instrument(runtime: str) -> str:
    """Return a Rust module body, including all original backend code."""
    if "pub fn perf_reset(" in runtime:
        raise ValueError("runtime already instrumented")
    # Keep the original public argument conversions in bin zero. Only put_s
    # and put_f calls inside apply() carry a host opcode. This attribution
    # does not depend on which host call ran last, even across nested calls.
    before, sep, after = runtime.partition("fn compare<T: PartialOrd>")
    s_calls = before.count("self.put_s(") + before.count("self.put_s_meta(")
    if not sep or s_calls != 10 or before.count("self.put_f(") != 10:
        raise ValueError(f"unexpected Arena allocation sites: s_calls={s_calls} put_f={before.count('self.put_f(')}")
    before = _once(before, "struct Arena {", """struct Arena {
    perf_string_bytes: usize,
    perf_capacity: usize,""")
    before = before.replace("self.put_s_meta(", "self.put_s_meta_from(op, ")
    before = before.replace("self.put_s(", "self.put_s_from(op, ")
    before = _once(before, "fn put_s(&mut self, value: String) -> i32 {", """fn put_s(&mut self, value: String) -> i32 {
        self.put_s_from(0, value)
    }
    fn put_s_from(&mut self, origin: i32, value: String) -> i32 {""")
    before = _once(before, "self.put_s_meta_from(op, value, meta)", "self.put_s_meta_from(origin, value, meta)")
    before = _once(before, "fn put_s_meta(&mut self, value: String, meta: i32) -> i32 {", """fn put_s_meta(&mut self, value: String, meta: i32) -> i32 {
        self.put_s_meta_from(0, value, meta)
    }
    fn put_s_meta_from(&mut self, origin: i32, value: String, meta: i32) -> i32 {""")
    before = before.replace("self.put_f(", "self.put_f_from(op, ")
    before = _once(before, "fn put_f(&mut self, value: f64) -> i32 {", """fn put_f(&mut self, value: f64) -> i32 {
        self.put_f_from(0, value)
    }
    fn put_f_from(&mut self, origin: i32, value: f64) -> i32 {""")
    before = _once(before, "self.strings.push(value);", """self.perf_string_bytes += value.len();
        self.perf_capacity += value.capacity();
        app_perf::string(origin, value.len(), value.capacity());
        self.strings.push(value);""")
    before = _once(before, "self.floats.push(value);", """app_perf::float(origin);
        self.floats.push(value);""")
    # The swap moves the completed Arena into the frame; snapshot it before
    # the vectors are dropped. No counter or heap borrow spans a callback.
    swap = "heap(|v| std::mem::swap(v, &mut self.0));"
    result = _once(before + sep + after, swap, swap + "\n            app_perf::finish(&self.0);")
    result = _once(result, _HOST, _HOST + "\n        app_perf::call(op);")
    if "vm::run_abc(" in result or _VM in result:
        result = _once(result, _VM, _VM + "\n    super::app_perf::vm_entry();")
    return result + "\n" + _COUNTERS


_COUNTERS = r"""
pub fn perf_reset() { app_perf::reset(); }
pub fn perf_totals() -> serde_json::Value { app_perf::totals() }

mod app_perf {
    use std::cell::RefCell;
    use std::mem::size_of;
    use serde_json::{json, Value};

    // 0 is data marshalled into the Arena. Opcodes >= 100 call another
    // compilation unit. Group the remaining opcodes only at report time.
    const LINK: usize = 100;
    #[derive(Default, Clone, Copy)]
    struct Bin {
        calls: u64,
        strings: u64,
        floats: u64,
        bytes: u64,
        capacity: u64,
    }
    impl Bin {
        fn add(&mut self, b: &Bin) {
            self.calls += b.calls;
            self.strings += b.strings;
            self.floats += b.floats;
            self.bytes += b.bytes;
            self.capacity += b.capacity;
        }
        fn payload(&self) -> u64 { self.bytes + self.floats * size_of::<f64>() as u64 }
        fn report(&self) -> Value {
            json!({"calls": self.calls, "generated_bytes": self.payload(),
                   "string_allocs": self.strings, "float_allocs": self.floats,
                   "string_bytes": self.bytes, "string_capacity_bytes": self.capacity})
        }
    }
    #[derive(Default)]
    struct Frames {
        invocations: u64,
        failed_invocations: u64,
        run_abc: u64,
        charged_bytes: u64,
        capacity_bytes: u64,
        peak_charged_bytes: usize,
        peak_capacity_bytes: usize,
        peak_strings: usize,
        peak_floats: usize,
        peak_string_bytes: usize,
    }
    struct Stats {
        bins: [Bin; LINK + 1],
        frames: Frames,
    }
    impl Default for Stats {
        fn default() -> Self {
            Self { bins: [Bin::default(); LINK + 1], frames: Frames::default() }
        }
    }
    thread_local! {
        static STATS: RefCell<Stats> = RefCell::new(Stats::default());
    }
    pub(super) fn reset() {
        STATS.with(|s| *s.borrow_mut() = Stats::default());
    }
    #[inline]
    pub(super) fn call(op: i32) {
        STATS.with(|s| s.borrow_mut().bins[(op as usize).min(LINK)].calls += 1);
    }
    #[inline]
    pub(super) fn string(origin: i32, len: usize, capacity: usize) {
        STATS.with(|s| {
            let mut stats = s.borrow_mut();
            let b = &mut stats.bins[origin as usize];
            b.strings += 1;
            b.bytes += len as u64;
            b.capacity += capacity as u64;
        });
    }
    #[inline]
    pub(super) fn float(origin: i32) {
        STATS.with(|s| s.borrow_mut().bins[origin as usize].floats += 1);
    }
    #[allow(dead_code)]
    #[inline]
    pub(super) fn vm_entry() {
        STATS.with(|s| s.borrow_mut().frames.run_abc += 1);
    }
    pub(super) fn finish(a: &super::Arena) {
        // Values are append-only within one invocation. Capacity is the
        // retained String buffers plus their vector and the f64 vector.
        // spent is the application's own budget, including rejected charges.
        let capacity = a.perf_capacity + a.strings.capacity() * size_of::<String>()
            + a.floats.capacity() * size_of::<f64>()
            + a.lists.capacity() * size_of::<Vec<i32>>()
            + a.lists.iter().map(|list| list.capacity() * size_of::<i32>()).sum::<usize>();
        STATS.with(|s| {
            let mut stats = s.borrow_mut();
            let f = &mut stats.frames;
            f.invocations += 1;
            f.failed_invocations += a.failed as u64;
            f.charged_bytes += a.spent as u64;
            f.capacity_bytes += capacity as u64;
            f.peak_charged_bytes = f.peak_charged_bytes.max(a.spent);
            f.peak_capacity_bytes = f.peak_capacity_bytes.max(capacity);
            f.peak_strings = f.peak_strings.max(a.strings.len());
            f.peak_floats = f.peak_floats.max(a.floats.len());
            f.peak_string_bytes = f.peak_string_bytes.max(a.perf_string_bytes);
        });
    }
    fn category(op: usize) -> &'static str {
        match op {
            1 => "model_read", 2 => "model_write",
            3 => "string_literal", 4 => "float_literal",
            5 | 84 => "string_concat", 6 | 83 => "string_slice", 7 => "string_length",
            8 => "int_to_string", 9 => "float_to_string", 10 => "float_floor",
            11 => "storage_read", 12 => "storage_write", 13 => "float_round", 14 => "print",
            15 => "float_pow", 16 => "clipboard_copy", 17 => "is_digit", 18 => "str_to_float",
            70..=76 => "list",
            20..=25 => "string_compare", 30..=35 => "float_compare",
            40..=45 => "float_math", 50 => "cross_module_arg", 51 => "status",
            52 | 60..=64 => "integer_check", LINK => "cross_module", _ => "other",
        }
    }
    pub(super) fn totals() -> Value {
        STATS.with(|s| {
            let stats = s.borrow();
            let f = &stats.frames;
            let input = &stats.bins[0];
            let mut host = Bin::default();
            let mut groups = std::collections::BTreeMap::<&str, Bin>::new();
            for (i, b) in stats.bins.iter().enumerate().skip(1) {
                groups.entry(category(i)).or_default().add(b);
                host.add(b);
            }
            let mut by_category = serde_json::Map::new();
            for (name, b) in groups { by_category.insert(name.to_owned(), b.report()); }
            let mut all = host;
            all.add(input);
            json!({
                "host_calls": host.calls, "generated_bytes": host.payload(),
                "by_category": by_category, "run_abc": f.run_abc,
                "invocations": f.invocations, "failed_invocations": f.failed_invocations,
                "input": {"string_allocs": input.strings, "float_allocs": input.floats,
                          "string_bytes": input.bytes, "payload_bytes": input.payload()},
                "arena": {
                    "total_allocs": all.strings + all.floats,
                    "string_allocs": all.strings, "float_allocs": all.floats,
                    "string_bytes": all.bytes, "string_capacity_bytes": all.capacity,
                    "payload_bytes": all.payload(), "capacity_bytes": f.capacity_bytes,
                    "charged_bytes": f.charged_bytes, "peak_charged_bytes": f.peak_charged_bytes,
                    "peak_capacity_bytes": f.peak_capacity_bytes,
                    "peak_strings": f.peak_strings, "peak_floats": f.peak_floats,
                    "peak_string_bytes": f.peak_string_bytes
                }
            })
        })
    }
}
"""
