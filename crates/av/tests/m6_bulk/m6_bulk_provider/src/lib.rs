use std::sync::atomic::{AtomicI32, Ordering};

static BUSINESS_CALLS: AtomicI32 = AtomicI32::new(0);

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchRecord {
    pub id: i32,
    pub weight: i32,
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchMode {
    Sum = 1,
    Weighted = 2,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchConfig {
    pub scale: i32,
    pub bias: i32,
}

impl BatchConfig {
    pub fn score_records(&self, recs: &[BatchRecord], mode: BatchMode) -> i32 {
        BUSINESS_CALLS.fetch_add(1, Ordering::SeqCst);
        let mut acc: i32 = 0;
        for r in recs {
            let term = match mode {
                BatchMode::Sum => r.id.wrapping_mul(100).wrapping_add(r.weight),
                BatchMode::Weighted => r.id.wrapping_mul(r.weight),
            };
            acc = acc.wrapping_mul(31).wrapping_add(term);
        }
        acc.wrapping_mul(self.scale).wrapping_add(self.bias)
    }

    pub fn inspect_text(&self, text: &str) -> i32 {
        BUSINESS_CALLS.fetch_add(1, Ordering::SeqCst);
        let bytes = text.as_bytes();
        if bytes.is_empty() {
            return 0;
        }
        let mut acc: i32 = 0;
        for (i, &b) in bytes.iter().enumerate() {
            acc = acc.wrapping_add(((i as i32) + 1).wrapping_mul(b as i32));
        }
        ((bytes.len() as i32) * 100_000)
            .wrapping_add((acc % 100_000).wrapping_mul(self.scale))
            .wrapping_add(self.bias)
    }

    pub fn inspect_bytes(&self, data: &[u8]) -> i32 {
        BUSINESS_CALLS.fetch_add(1, Ordering::SeqCst);
        if data.is_empty() {
            return 0;
        }
        let mut acc: i32 = 0;
        for (i, &b) in data.iter().enumerate() {
            acc = acc.wrapping_add(((i as i32) + 1).wrapping_mul(b as i32));
        }
        ((data.len() as i32) * 100_000)
            .wrapping_add((acc % 100_000).wrapping_mul(self.scale))
            .wrapping_add(self.bias)
    }

    pub fn bump_slice(&self, xs: &mut [i32], mode: i32) -> Result<i32, i32> {
        BUSINESS_CALLS.fetch_add(1, Ordering::SeqCst);
        for v in xs.iter_mut() {
            *v = v.wrapping_add(1);
        }
        if mode == -7 {
            return Err(-7);
        }
        if mode == -99 {
            panic!("m6_bulk intentional panic after write");
        }
        let mut sum: i32 = 0;
        for &v in xs.iter() {
            sum = sum.wrapping_add(v);
        }
        Ok(sum.wrapping_mul(self.scale).wrapping_add(self.bias))
    }
}

pub fn reset_counters() {
    BUSINESS_CALLS.store(0, Ordering::SeqCst);
}

pub fn business_calls() -> i32 {
    BUSINESS_CALLS.load(Ordering::SeqCst)
}

pub fn eval_mode(mode: BatchMode, x: i32) -> i32 {
    BUSINESS_CALLS.fetch_add(1, Ordering::SeqCst);
    match mode {
        BatchMode::Sum => x.wrapping_add(10),
        BatchMode::Weighted => x.wrapping_mul(3),
    }
}

pub fn check_i32(x: i32) -> Result<i32, i32> {
    if x == -7 {
        Err(-7)
    } else {
        Ok(x)
    }
}

pub fn opt_i32(x: i32) -> Option<i32> {
    if x < 0 {
        None
    } else {
        Some(x)
    }
}

// Negative controls: rejected by name by rust_auto_import when allow_unsafe == false.
pub fn skipped_generic<T>(x: T) -> T {
    x
}

pub unsafe fn skipped_unsafe(x: i32) -> i32 {
    x
}

pub fn skipped_raw_ptr(p: *const i32) -> i32 {
    p as usize as i32
}

pub fn skipped_tuple(a: i32, b: i32) -> (i32, i32) {
    (a, b)
}
