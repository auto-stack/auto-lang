//! Opt-in elapsed time for consecutive stages of a single ACE operation.
//! Each series has its own time axis. Nested series and threads may overlap.
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

fn sink() -> Option<&'static Mutex<File>> {
    static FILE: OnceLock<Option<Mutex<File>>> = OnceLock::new();
    FILE.get_or_init(|| {
        let dir = PathBuf::from(std::env::var_os("ACE_TEST_STAGE_DIR")?);
        if !dir.is_absolute() || std::env::var("ACE_TEST_STAGE_PROFILE").as_deref() != Ok("1") {
            return None;
        }
        let pid = std::process::id();
        for index in 0..1024 {
            let path = dir.join(format!("{pid}-{index}.tsv"));
            match OpenOptions::new().create_new(true).write(true).open(path) {
                Ok(file) => return Some(Mutex::new(file)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("ACE stage profile: {error}"),
            }
        }
        panic!("ACE stage profile shard limit reached")
    })
    .as_ref()
}

pub(crate) fn enabled() -> bool {
    sink().is_some()
}

pub(crate) fn store_total(stage: &str, calls: u64, elapsed: std::time::Duration) {
    if let Some(output) = sink() {
        let mut file = output.lock().unwrap();
        writeln!(
            file,
            "store.exclusive\t{stage}\t{}\t{calls}",
            elapsed.as_nanos()
        )
        .expect("write ACE store total");
    }
}

pub struct Stages {
    series: &'static str,
    last: Option<Instant>,
    tail: Option<&'static str>,
}

impl Stages {
    pub fn new(series: &'static str) -> Self {
        Self {
            series,
            last: sink().map(|_| Instant::now()),
            tail: None,
        }
    }

    pub fn with_tail(series: &'static str, tail: &'static str) -> Self {
        Self {
            tail: Some(tail),
            ..Self::new(series)
        }
    }

    pub fn mark(&mut self, phase: &str) {
        if let Some(start) = &mut self.last {
            let ns = start.elapsed().as_nanos();
            let mut file = sink().unwrap().lock().unwrap();
            writeln!(file, "{}\t{phase}\t{ns}", self.series).expect("write ACE stage");
            *start = Instant::now();
        }
    }
}

impl Drop for Stages {
    fn drop(&mut self) {
        if let Some(tail) = self.tail {
            self.mark(tail);
        }
    }
}
