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
struct Measurement {
    start: Option<Instant>,
    read_ns: u128,
    bytes: u64,
}

impl Measurement {
    fn start() -> Self {
        Self {
            start: SINK.get_or_init(shard).as_ref().map(|_| Instant::now()),
            ..Self::default()
        }
    }

    fn read(&mut self, file: &mut File, buf: &mut [u8]) -> io::Result<usize> {
        let Some(_) = self.start else {
            return file.read(buf);
        };
        let before = Instant::now();
        let size = file.read(buf)?;
        self.read_ns += before.elapsed().as_nanos();
        self.bytes += size as u64;
        Ok(size)
    }

    fn finish(self, path: &Path, site: &str, algorithm: &str, digest: &str) {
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    Blake3,
    Sha256,
}

/// Bind the digest to the bytes read from one handle. Only fixed ACE tests
/// may retain a Windows read lease on a small list of prepared executables.
pub fn digest<State>(
    path: &Path,
    site: &str,
    algorithm: Algorithm,
    mut state: State,
    mut update: impl FnMut(&mut State, &[u8]),
    finalize: impl FnOnce(State) -> String,
) -> io::Result<String> {
    let compute = |file: &mut File| {
        let mut measurement = Measurement::start();
        let mut buffer = [0u8; 64 * 1024];
        loop {
            match measurement.read(file, &mut buffer) {
                Ok(0) => break,
                Ok(size) => update(&mut state, &buffer[..size]),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
        let hash = finalize(state);
        let name = match algorithm {
            Algorithm::Blake3 => "blake3",
            Algorithm::Sha256 => "sha256",
        };
        measurement.finish(path, site, name, &hash);
        Ok(hash)
    };
    #[cfg(windows)]
    return lease::digest(path, algorithm, compute);
    #[cfg(not(windows))]
    compute(&mut File::open(path)?)
}

/// Route eligible tools past legacy metadata memos. A candidate still has
/// to acquire a lease and match the open file identity on every lookup.
pub fn lease_candidate(path: &Path) -> bool {
    #[cfg(windows)]
    return lease::candidate(path);
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

#[cfg(windows)]
mod lease;
