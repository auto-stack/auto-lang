//! Optional fixed-test measurements of completed tool identity reads.
//! One shard per process lifetime. No file contents or command lines.
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

static SINK: OnceLock<Option<Mutex<File>>> = OnceLock::new();

fn shard() -> Option<Mutex<File>> {
    let dir = PathBuf::from(std::env::var_os("AUTO_TEST_FILE_DIR")?);
    if !dir.is_absolute() || std::env::var("AUTO_TEST_FILE_PROFILE").as_deref() != Ok("1") {
        return None;
    }
    let pid = std::process::id();
    for index in 0..1024 {
        let path = dir.join(format!("{pid}-{index}.tsv"));
        match OpenOptions::new().create_new(true).write(true).open(path) {
            Ok(file) => return Some(Mutex::new(file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("open tool read profile: {error}"),
        }
    }
    panic!("tool read profile shard limit reached");
}

#[derive(Default)]
pub struct Measurement {
    start: Option<Instant>,
    read_ns: u128,
    bytes: u64,
}

impl Measurement {
    pub fn start() -> Self {
        Self {
            start: SINK.get_or_init(shard).as_ref().map(|_| Instant::now()),
            ..Self::default()
        }
    }

    pub fn read(&mut self, file: &mut File, buf: &mut [u8]) -> io::Result<usize> {
        let Some(_) = self.start else {
            return file.read(buf);
        };
        let before = Instant::now();
        let size = file.read(buf)?;
        self.read_ns += before.elapsed().as_nanos();
        self.bytes += size as u64;
        Ok(size)
    }

    pub fn finish(self, path: &Path, site: &str, algorithm: &str, digest: &str) {
        let Some(start) = self.start else { return };
        let elapsed = start.elapsed().as_nanos();
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        let path = path
            .to_string_lossy()
            .replace('%', "%25")
            .replace('\t', "%09")
            .replace('\r', "%0D")
            .replace('\n', "%0A");
        let mut file = SINK.get().unwrap().as_ref().unwrap().lock().unwrap();
        writeln!(
            file,
            "{site}\t{algorithm}\t{digest}\t{}\t{}\t{elapsed}\t{path}",
            self.bytes, self.read_ns
        )
        .expect("write tool read profile");
    }
}

pub fn sha256(path: &Path, site: &str, digest: impl FnOnce(&[u8]) -> String) -> io::Result<String> {
    let mut measurement = Measurement::start();
    let bytes = std::fs::read(path)?;
    if let Some(start) = measurement.start {
        measurement.read_ns = start.elapsed().as_nanos();
        measurement.bytes = bytes.len() as u64;
    }
    let hash = digest(&bytes);
    measurement.finish(path, site, "sha256", &hash);
    Ok(hash)
}
