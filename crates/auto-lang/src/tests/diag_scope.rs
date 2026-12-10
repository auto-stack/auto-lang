//! PLAN-1066 A-NOWRITE test-side entry point (PLAN-1320 Wave 5A: self-contained).

use std::io;
use std::path::PathBuf;

pub(crate) fn write_scoped(mirror_rel: &str, bytes: &[u8]) -> io::Result<Option<PathBuf>> {
    let Ok(scope) = std::env::var("AUTO_TEST_DIAG_SCOPE") else {
        return Ok(None);
    };
    if scope.trim().is_empty() {
        return Ok(None);
    }
    let scope = PathBuf::from(scope);
    if !scope.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            format!(
                "AUTO_TEST_DIAG_SCOPE {:?} is not an existing directory \
                 (author-tree writes are forbidden; create the scope first)",
                scope
            ),
        ));
    }
    let target = scope.join("plan-1066-diag").join(mirror_rel);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&target, bytes)?;
    Ok(Some(target))
}

#[cfg(test)]
mod tests {
    use super::*;

    // One test function on purpose: both halves mutate the same env var, and
    // a bare `cargo test` run shares one process across tests.
    #[test]
    fn diag_write_drops_by_default_and_mirrors_under_scope() {
        // No scope configured: nothing is written anywhere, and the writer
        // still succeeds (the red verdict itself carries the failure).
        std::env::remove_var("AUTO_TEST_DIAG_SCOPE");
        let out = write_scoped("test/vm/xx/yy.wrong.out", b"payload").unwrap();
        assert!(out.is_none(), "default must drop, not write");

        // Scope configured: the payload is mirrored inside it, never into
        // the author tree.
        let scope = tempfile::tempdir().expect("scope dir");
        std::env::set_var("AUTO_TEST_DIAG_SCOPE", scope.path());
        let out = write_scoped("test/vm/01_basics/001_hello/hello.wrong.out", b"abc")
            .expect("scoped write");
        let path = out.expect("scope configured → mirrored target");
        std::env::remove_var("AUTO_TEST_DIAG_SCOPE");
        assert!(path.starts_with(scope.path()), "must stay inside the scope");
        assert_eq!(std::fs::read(&path).unwrap(), b"abc");
    }
}
