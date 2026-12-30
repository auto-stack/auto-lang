// Per-invocation storage. Handles are valid only until the outermost user
// function returns. The scalar ABI is shared by all three targets.
#[derive(Default)]
struct Arena {
    model: Vec<i32>,
    failed: bool,
    spent: usize,
    more: [i32; 8],
    strings: Vec<String>,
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
        if self.failed || value.is_empty() {
            return 0;
        }
        if let Some(key) = intern_ascii(&value) {
            return key;
        }
        if !self.reserve(value.capacity() + 2 * size_of::<String>()) {
            return 0;
        }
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
                let (left, right) = (self.s(x), self.s(y));
                let mut joined = String::with_capacity(left.len() + right.len());
                joined.push_str(left);
                joined.push_str(right);
                self.put_s(joined)
            }
            6 => {
                let s = self.s(x);
                let a = y.max(0) as usize;
                let b = z.max(0) as usize;
                if a >= b || a >= s.len() { return 0; }
                if a == 0 && b >= s.len() { return x; }
                let piece = if s.is_ascii() {
                    &s[a..b.min(s.len())]
                } else {
                    // Indices are Unicode scalar positions, never byte offsets.
                    let mut chars = s.char_indices();
                    let Some((start, _)) = chars.nth(a) else { return 0; };
                    let end = chars.nth(b - a - 1).map_or(s.len(), |(idx, _)| idx);
                    &s[start..end]
                };
                if piece.len() == s.len() { return x; }
                if let Some(key) = intern_ascii(piece) { return key; }
                self.put_s(piece.to_owned())
            }
            7 => {
                let s = self.s(x);
                if s.is_ascii() { s.len() as i32 } else { s.chars().count() as i32 }
            }
            8 if (0..=9).contains(&x) => ASCII_KEYS[b'0' as usize + x as usize],
            8 => self.put_s(x.to_string()),
            9 => self.put_s(self.f(x).to_string()),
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
