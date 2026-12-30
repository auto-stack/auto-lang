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
            5 => self.put_s(self.s(x).to_owned() + self.s(y)),
            6 => {
                let s = self.s(x);
                let a = y.max(0) as usize;
                let b = z.max(0) as usize;
                let piece = if s.is_ascii() {
                    s.get(a..b.min(s.len())).unwrap_or("").to_owned()
                } else {
                    s.chars().skip(a).take(b.saturating_sub(a)).collect()
                };
                self.put_s(piece)
            }
            7 => self.s(x).chars().count() as i32,
            8 => self.put_s(x.to_string()),
            9 => self.put_s(self.f(x).to_string()),
            10 => self.put_f(self.f(x).floor()),
            11 => self.put_s(storage_get(self.s(x))),
            12 => {
                storage_set(self.s(x), self.s(y));
                0
            }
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
            _ => unreachable!("unknown intrinsic {op}"),
        }
    }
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
