//! A prepared Windows tool can be reused only while its original handle
//! excludes writes and replacement. Never accept a digest from the environment.
use super::Algorithm;
use std::ffi::c_void;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

#[derive(Default, PartialEq, Eq)]
#[repr(C)]
struct FileId {
    volume: u64,
    identifier: [u8; 16],
}

fn file_id(file: &File) -> Option<FileId> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileInformationByHandleEx(
            handle: *mut c_void,
            class: i32,
            buffer: *mut FileId,
            length: u32,
        ) -> i32;
    }
    const FILE_ID_INFO: i32 = 18;
    let mut id = FileId::default();
    // SAFETY: the handle is live and the output buffer matches FILE_ID_INFO.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FILE_ID_INFO,
            &mut id,
            std::mem::size_of::<FileId>() as u32,
        )
    };
    (ok != 0 && id.identifier != [0; 16]).then_some(id)
}

struct Entry {
    _lease: File,
    id: FileId,
    path: PathBuf,
    algorithm: Algorithm,
    hash: String,
}

#[derive(Default)]
struct Cache(Mutex<Vec<Entry>>);

impl Cache {
    fn digest(
        &self,
        path: &Path,
        algorithm: Algorithm,
        compute: impl FnOnce(&mut File) -> io::Result<String>,
    ) -> io::Result<String> {
        const FILE_SHARE_READ: u32 = 1;
        let Ok(mut file) = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(path)
        else {
            return compute(&mut File::open(path)?);
        };
        let Some(id) = file_id(&file) else {
            return compute(&mut file);
        };
        let matches =
            |entry: &Entry| entry.id == id && entry.path == path && entry.algorithm == algorithm;
        if let Some(entry) = self.0.lock().unwrap().iter().find(|entry| matches(entry)) {
            return Ok(entry.hash.clone());
        }
        let hash = compute(&mut file)?;
        let mut entries = self.0.lock().unwrap();
        if entries.len() < 16 && !entries.iter().any(matches) {
            entries.push(Entry {
                _lease: file,
                id,
                path: path.to_owned(),
                algorithm,
                hash: hash.clone(),
            });
        }
        Ok(hash)
    }
}

pub(super) fn candidate(path: &Path) -> bool {
    static TOOLS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    let tools = TOOLS.get_or_init(|| {
        if std::env::var("AUTO_TEST_DOMAIN").as_deref() != Ok("ace") {
            return Vec::new();
        }
        std::env::var_os("ACE_TEST_IMMUTABLE_TOOLS")
            .map(|paths| {
                std::env::split_paths(&paths)
                    .filter(|p| p.is_absolute())
                    .collect()
            })
            .unwrap_or_default()
    });
    tools.iter().any(|tool| tool == path)
}

pub(super) fn digest(
    path: &Path,
    algorithm: Algorithm,
    compute: impl FnOnce(&mut File) -> io::Result<String>,
) -> io::Result<String> {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    if candidate(path) {
        return CACHE
            .get_or_init(Cache::default)
            .digest(path, algorithm, compute);
    }
    compute(&mut File::open(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn content(file: &mut File) -> io::Result<String> {
        let mut bytes = String::new();
        file.read_to_string(&mut bytes)?;
        Ok(bytes)
    }

    #[test]
    fn lease_is_required_and_does_not_survive_cache_drop() {
        let path = std::env::temp_dir().join(format!(
            "tool-lease-{}-{}.bin",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut writer = File::create_new(&path).unwrap();
        use std::io::Write;
        writer.write_all(b"abc").unwrap();
        let cache = Cache::default();
        assert_eq!(
            cache.digest(&path, Algorithm::Sha256, content).unwrap(),
            "abc"
        );
        assert!(cache.0.lock().unwrap().is_empty());
        drop(writer);
        std::fs::write(&path, "xyz").unwrap();
        assert!(cache
            .digest(&path, Algorithm::Sha256, |_| Err(io::Error::other(
                "failed"
            )))
            .is_err());
        assert_eq!(
            cache.digest(&path, Algorithm::Sha256, content).unwrap(),
            "xyz"
        );
        assert!(std::fs::write(&path, "xyz").is_err());
        assert!(std::fs::rename(&path, path.with_extension("new")).is_err());
        assert_eq!(
            cache
                .digest(&path, Algorithm::Sha256, |_| panic!("unexpected rehash"))
                .unwrap(),
            "xyz"
        );
        assert_eq!(
            cache
                .digest(&path, Algorithm::Blake3, |_| Ok("other".into()))
                .unwrap(),
            "other"
        );
        drop(cache);
        std::fs::write(&path, "abc").unwrap();
        assert_eq!(
            Cache::default()
                .digest(&path, Algorithm::Sha256, content)
                .unwrap(),
            "abc"
        );
        std::fs::remove_file(path).unwrap();
    }
}
