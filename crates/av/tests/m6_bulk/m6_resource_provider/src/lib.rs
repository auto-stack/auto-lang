use std::sync::atomic::{AtomicI32, Ordering};

static SESSION_CREATED: AtomicI32 = AtomicI32::new(0);
static SESSION_LIVE: AtomicI32 = AtomicI32::new(0);
static SESSION_DROPS: AtomicI32 = AtomicI32::new(0);

pub struct BatchSession {
    seed: i32,
}

impl Drop for BatchSession {
    fn drop(&mut self) {
        SESSION_LIVE.fetch_sub(1, Ordering::SeqCst);
        SESSION_DROPS.fetch_add(1, Ordering::SeqCst);
    }
}

impl BatchSession {
    pub fn open(seed: i32) -> Self {
        SESSION_CREATED.fetch_add(1, Ordering::SeqCst);
        SESSION_LIVE.fetch_add(1, Ordering::SeqCst);
        Self { seed }
    }

    pub fn try_open(seed: i32) -> Option<Self> {
        if seed < 0 {
            return None;
        }
        SESSION_CREATED.fetch_add(1, Ordering::SeqCst);
        SESSION_LIVE.fetch_add(1, Ordering::SeqCst);
        Some(Self { seed })
    }

    pub fn open_checked(seed: i32) -> Result<Self, i32> {
        if seed < 0 {
            return Err(-7);
        }
        SESSION_CREATED.fetch_add(1, Ordering::SeqCst);
        SESSION_LIVE.fetch_add(1, Ordering::SeqCst);
        Ok(Self { seed })
    }

    pub fn read_seed(&self) -> i32 {
        self.seed
    }

    pub fn consume_seed(self) -> i32 {
        self.seed.wrapping_mul(5)
    }
}

pub struct AuxTag {
    tag: i32,
}

impl AuxTag {
    pub fn create(tag: i32) -> Self {
        Self { tag }
    }

    pub fn value(&self) -> i32 {
        self.tag
    }
}

pub fn reset_counters() {
    SESSION_CREATED.store(0, Ordering::SeqCst);
    SESSION_LIVE.store(0, Ordering::SeqCst);
    SESSION_DROPS.store(0, Ordering::SeqCst);
}

pub fn session_created() -> i32 {
    SESSION_CREATED.load(Ordering::SeqCst)
}

pub fn session_live() -> i32 {
    SESSION_LIVE.load(Ordering::SeqCst)
}

pub fn session_drops() -> i32 {
    SESSION_DROPS.load(Ordering::SeqCst)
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

pub fn format_owned_tag(seed: i32) -> Result<String, i32> {
    if seed < 0 {
        Err(-7)
    } else {
        Ok(format!("tag:{seed}"))
    }
}
