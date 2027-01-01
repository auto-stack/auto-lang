// Per-invocation storage. Handles are valid only until the outermost user
// function returns. The scalar ABI is shared by all three targets.
#[derive(Default)]
struct Arena {
    model: Vec<i32>,
    failed: bool,
    spent: usize,
    more: [i32; 8],
    strings: Vec<String>,
    string_meta: Vec<i32>,
    floats: Vec<f64>,
    lists: Vec<Vec<i32>>,
}
impl Arena {
    // Limit live temporaries per call. Capacity includes bytes not yet used
    // by the string. Reserve two entries for growable vector capacity.
    fn reserve(&mut self, bytes: usize) -> bool {
        self.spent = self.spent.saturating_add(bytes);
        self.failed |= self.spent > 64 * 1024 * 1024;
        !self.failed
    }
    fn put_s(&mut self, value: String) -> i32 {
        let meta = if value.is_ascii() {
            value.len() as i32
        } else {
            -(value.chars().count() as i32)
        };
        self.put_s_meta(value, meta)
    }
    #[inline]
    fn put_s_meta(&mut self, value: String, meta: i32) -> i32 {
        if self.failed || value.is_empty() {
            return 0;
        }
        if meta == 1 {
            let key = ASCII_KEYS[value.as_bytes()[0] as usize];
            if key <= 0 { return key; }
        }
        if !self.reserve(value.capacity() + 2 * size_of::<String>()) {
            return 0;
        }
        self.string_meta.push(meta);
        self.strings.push(value);
        self.strings.len() as i32
    }
    fn put_f(&mut self, value: f64) -> i32 {
        if !self.reserve(2 * size_of::<f64>()) {
            return 0;
        }
        self.floats.push(value);
        self.floats.len() as i32
    }
    fn s(&self, key: i32) -> &str {
        if key <= 0 {
            STRINGS[(-key) as usize]
        } else {
            &self.strings[key as usize - 1]
        }
    }
    #[inline]
    fn s_meta(&self, key: i32) -> (&str, i32) {
        if key <= 0 {
            let idx = (-key) as usize;
            (STRINGS[idx], STRINGS_META[idx])
        } else {
            let idx = key as usize - 1;
            (&self.strings[idx], self.string_meta[idx])
        }
    }
    fn f(&self, key: i32) -> f64 {
        if key <= 0 {
            FLOATS[(-key) as usize]
        } else {
            self.floats[key as usize - 1]
        }
    }
    // A list is owned by the current invocation. Copies passed to a helper
    // refer to the same mutable vector until the outermost frame returns.
    fn put_list(&mut self, values: Vec<i32>) -> i32 {
        if !self.reserve(2 * size_of::<Vec<i32>>() + values.capacity() * size_of::<i32>()) {
            return 0;
        }
        self.lists.push(values);
        self.lists.len() as i32
    }
    fn list(&self, handle: i32) -> &[i32] {
        self.lists[(handle - 1) as usize].as_slice()
    }
    fn list_op(&mut self, op: i32, x: i32, y: i32, z: i32) -> i32 {
        let index = x.wrapping_sub(1) as usize;
        if op == 71 && !self.reserve(4 * size_of::<i32>()) {
            return 0;
        }
        let Some(values) = self.lists.get_mut(index) else {
            self.failed = true;
            return 0;
        };
        let result = match op {
            71 => { values.push(y); Some(0) }
            72 => values.pop(),
            73 => Some(values.len() as i32),
            74 => values.get(y as usize).copied(),
            75 => values.get_mut(y as usize).map(|slot| { *slot = z; 0 }),
            76 if (y as usize) < values.len() => Some(values.remove(y as usize)),
            _ => None,
        };
        result.unwrap_or_else(|| { self.failed = true; 0 })
    }
    fn apply(&mut self, op: i32, x: i32, y: i32, z: i32) -> i32 {
        if op == 51 {
            return self.failed as i32;
        }
        if self.failed {
            return 0;
        }
        match op {
            1 => self.model[x as usize],
            2 => {
                self.model[x as usize] = y;
                0
            }
            3 | 4 => -x,
            5 => {
                if x == 0 { return y; }
                if y == 0 { return x; }
                let (left, mx) = self.s_meta(x);
                let (right, my) = self.s_meta(y);
                let mut joined = String::with_capacity(left.len() + right.len());
                joined.push_str(left);
                joined.push_str(right);
                let meta = if mx >= 0 && my >= 0 { mx + my } else { -(mx.abs() + my.abs()) };
                self.put_s_meta(joined, meta)
            }
            6 => {
                let (s, meta) = self.s_meta(x);
                let a = y.max(0) as usize;
                let b = z.max(0) as usize;
                if a >= b { return 0; }
                if meta >= 0 {
                    let len = meta as usize;
                    if a >= len { return 0; }
                    let end = b.min(len);
                    if a == 0 && end == len { return x; }
                    if end - a == 1 {
                        let key = ASCII_KEYS[s.as_bytes()[a] as usize];
                        if key <= 0 { return key; }
                    }
                    let piece = &s[a..end];
                    return self.put_s_meta(piece.to_owned(), (end - a) as i32);
                }
                if a >= s.len() { return 0; }
                // Indices are Unicode scalar positions, never byte offsets.
                let mut chars = s.char_indices();
                let Some((start, _)) = chars.nth(a) else { return 0; };
                let end = chars.nth(b - a - 1).map_or(s.len(), |(idx, _)| idx);
                let piece = &s[start..end];
                if piece.len() == s.len() { return x; }
                if let Some(key) = intern_ascii(piece) { return key; }
                self.put_s(piece.to_owned())
            }
            7 => self.s_meta(x).1.unsigned_abs() as i32,
            8 if (0..=9).contains(&x) => ASCII_KEYS[b'0' as usize + x as usize],
            8 => {
                let s = x.to_string();
                let len = s.len() as i32;
                self.put_s_meta(s, len)
            }
            9 => {
                let s = self.f(x).to_string();
                let len = s.len() as i32;
                self.put_s_meta(s, len)
            }
            10 => self.put_f(self.f(x).floor()),
            11 => self.put_s(storage_get(self.s(x))),
            12 => {
                storage_set(self.s(x), self.s(y));
                0
            }
            13 => self.put_f(self.f(x).round()),
            14 => {
                println!("{}", self.s(x));
                0
            }
            15 => self.put_f(self.f(x).powf(self.f(y))),
            17 => matches!(self.s(x).as_bytes(), [b'0'..=b'9']) as i32,
            18 => {
                let Ok(number) = self.s(x).parse::<f64>() else {
                    self.failed = true;
                    return 0;
                };
                self.put_f(number)
            }
            20 | 21 if x == y || (x <= 0 && y <= 0) => compare(op - 20, x, y),
            20..=25 => compare(op - 20, self.s(x), self.s(y)),
            30..=35 => compare(op - 30, self.f(x), self.f(y)),
            40 => self.put_f(self.f(x) + self.f(y)),
            41 => self.put_f(self.f(x) - self.f(y)),
            42 => self.put_f(self.f(x) * self.f(y)),
            43 => self.put_f(self.f(x) / self.f(y)),
            44 => self.put_f(self.f(x) % self.f(y)),
            45 => self.put_f(-self.f(x)),
            50 => {
                self.more[x as usize] = y;
                0
            }
            52 => {
                self.failed = true;
                0
            }
            60..=64 => {
                let valid = match op {
                    60 => x.checked_add(y),
                    61 => x.checked_sub(y),
                    62 => x.checked_mul(y),
                    63 => x.checked_div(y),
                    _ => x.checked_rem(y),
                }
                .is_some();
                self.failed = !valid;
                valid as i32
            }
            70 => self.put_list(Vec::new()),
            71..=76 => self.list_op(op, x, y, z),
            77 => std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH).ok()
                .and_then(|elapsed| i32::try_from(elapsed.as_secs()).ok())
                .unwrap_or_else(|| { self.failed = true; 0 }),
            78 => i32::from(self.s(x).contains(self.s(y))),
            83 => {
                if y < 0 { return 0; }
                let idx = y as usize;
                let (s, meta) = self.s_meta(x);
                if meta >= 0 {
                    let Some(&byte) = s.as_bytes().get(idx) else { return 0; };
                    let key = ASCII_KEYS[byte as usize];
                    if key <= 0 { return key; }
                    if meta == 1 { return x; }
                    self.put_s_meta(String::from(byte as char), 1)
                } else {
                    let Some(ch) = s.chars().nth(idx) else { return 0; };
                    if ch.is_ascii() {
                        let key = ASCII_KEYS[ch as usize];
                        if key <= 0 { return key; }
                    }
                    self.put_s_meta(ch.to_string(), if ch.is_ascii() { 1 } else { -1 })
                }
            }
            84 => {
                if x == 0 && y == 0 { return z; }
                if x == 0 && z == 0 { return y; }
                if y == 0 && z == 0 { return x; }
                let (a, ma) = self.s_meta(x);
                let (b, mb) = self.s_meta(y);
                let (c, mc) = self.s_meta(z);
                let mut joined = String::with_capacity(a.len() + b.len() + c.len());
                joined.push_str(a);
                joined.push_str(b);
                joined.push_str(c);
                let meta = if ma >= 0 && mb >= 0 && mc >= 0 {
                    ma + mb + mc
                } else {
                    -(ma.abs() + mb.abs() + mc.abs())
                };
                self.put_s_meta(joined, meta)
            }
            _ => unreachable!("unknown intrinsic {op}"),
        }
    }
}

// ASCII_KEYS contains an immutable handle (<= 0) or the sentinel 1. The
// compiler only uses handle equality for literals guaranteed canonical here.
#[inline]
fn intern_ascii(s: &str) -> Option<i32> {
    if let [byte] = s.as_bytes() {
        if byte.is_ascii() {
            let key = ASCII_KEYS[*byte as usize];
            if key <= 0 { return Some(key); }
        }
    }
    None
}

fn compare<T: PartialOrd>(op: i32, a: T, b: T) -> i32 {
    (match op {
        0 => a == b,
        1 => a != b,
        2 => a > b,
        3 => a >= b,
        4 => a < b,
        5 => a <= b,
        _ => unreachable!(),
    }) as i32
}

thread_local! {
    static HEAP: std::cell::RefCell<Arena> = std::cell::RefCell::new(Arena::default());
}
fn heap<T>(f: impl FnOnce(&mut Arena) -> T) -> T {
    HEAP.with(|v| f(&mut v.borrow_mut()))
}
fn invoke<T>(f: impl FnOnce() -> T) -> T {
    struct Frame(Arena);
    impl Drop for Frame {
        fn drop(&mut self) {
            heap(|v| std::mem::swap(v, &mut self.0));
        }
    }
    let _frame = Frame(heap(std::mem::take));
    f()
}
