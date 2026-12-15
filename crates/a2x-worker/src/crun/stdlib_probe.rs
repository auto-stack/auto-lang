use super::{
    resolve_toolchain, run_via_vcvars, CToolError, CToolchain, C_COMPILE_DEADLINE, C_FLAGS,
};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

fn fingerprint(tc: &CToolchain, dir: &Path) -> std::io::Result<[u8; 32]> {
    let mut digest = Sha256::new();
    digest.update(b"ace-stdlib-generated-obj/1");
    digest.update(C_FLAGS.join(" "));
    digest.update(tc.cl_exe.as_os_str().as_encoded_bytes());
    for file in [
        tc.cl_exe.clone(),
        tc.cl_exe.with_file_name("c1.dll"),
        tc.cl_exe.with_file_name("c2.dll"),
        tc.vcvars64.clone(),
        dir.join("generated.c"),
        dir.join("generated.i"),
    ] {
        digest.update(Sha256::digest(fs::read(file)?));
    }
    Ok(digest.finalize().into())
}

fn read_object<'data>(data: &'data [u8], key: &[u8; 32]) -> Option<&'data [u8]> {
    let record = data.strip_prefix(key)?;
    if record.len() <= 32 {
        return None;
    }
    let (expected, object) = record.split_at(32);
    (expected == &Sha256::digest(object)[..]).then_some(object)
}

fn publish(path: &Path, key: &[u8; 32], object: &[u8]) -> std::io::Result<()> {
    let mut staged = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    staged.write_all(key)?;
    staged.write_all(&Sha256::digest(object))?;
    staged.write_all(object)?;
    staged.persist(path)?;
    Ok(())
}

pub fn compile(dir: &Path, exe: &Path) -> Result<(), CToolError> {
    let source = dir.join("generated.c");
    let slot = dir
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.rsplit_once('-'))
        .map(|(tag, _)| tag);
    let Some(tag) = slot.filter(|_| {
        std::env::var_os("NEXTEST").is_some()
            && std::env::var("AUTO_TEST_DOMAIN").as_deref() == Ok("ace")
            && ["CL", "_CL_", "ACE_TEST_FORCE_C_REBUILD"]
                .iter()
                .all(|name| std::env::var_os(name).is_none())
            && source.metadata().is_ok_and(|meta| meta.len() >= 256 * 1024)
    }) else {
        return super::compile_c_fileset(dir, exe);
    };
    let start = Instant::now();
    let tc = resolve_toolchain()?;
    let run = |args: &[String]| {
        let mut options: Vec<String> = C_FLAGS.iter().map(|flag| flag.to_string()).collect();
        options.extend_from_slice(args);
        let remaining = C_COMPILE_DEADLINE
            .checked_sub(start.elapsed())
            .ok_or_else(|| CToolError("stdlib cl deadline".into()))?;
        let result = run_via_vcvars(&tc, &options, dir, remaining)?;
        if result.exit_code != Some(0) {
            return Err(CToolError(format!(
                "stdlib cl exited {:?}: {} {}",
                result.exit_code,
                String::from_utf8_lossy(&result.stdout),
                String::from_utf8_lossy(&result.stderr)
            )));
        }
        Ok(())
    };
    run(&["-P".into(), "-EP".into(), "generated.c".into()])?;
    let key = fingerprint(&tc, dir).map_err(|err| CToolError(format!("stdlib inputs: {err}")))?;
    let cache = dir.parent().unwrap().join(format!("{tag}.obj-cache"));
    let cached = fs::read(&cache).unwrap_or_default();
    let object = read_object(&cached, &key);
    let mut args = vec![format!("-Fe:{}", exe.display()), "main.c".into()];
    if let Some(bytes) = object {
        fs::write(dir.join("generated.obj"), bytes)
            .map_err(|err| CToolError(format!("restore generated.obj: {err}")))?;
        args.extend(["-link".into(), "generated.obj".into()]);
    } else {
        args.push("generated.c".into());
    }
    run(&args)?;
    if !exe.is_file() {
        return Err(CToolError("stdlib cl produced no executable".into()));
    }
    if object.is_none() {
        let result =
            fs::read(dir.join("generated.obj")).and_then(|bytes| publish(&cache, &key, &bytes));
        if let Err(err) = result {
            eprintln!("stdlib object not cached: {err}");
        }
    }
    if std::env::var("ACE_CASE_TIMINGS").as_deref() == Ok("1") {
        eprintln!("ACE_C_OBJECT\t{tag}\thit={}", object.is_some());
    }
    Ok(())
}

#[test]
fn cache_requires_matching_input_and_intact_object() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("entry");
    let key = [1; 32];
    publish(&path, &key, b"object").unwrap();
    let mut bytes = fs::read(&path).unwrap();
    assert_eq!(read_object(&bytes, &key), Some(&b"object"[..]));
    assert!(read_object(&bytes, &[2; 32]).is_none());
    assert!(read_object(&bytes[..58], &key).is_none());
    bytes[64] ^= 1;
    assert!(read_object(&bytes, &key).is_none());
}
