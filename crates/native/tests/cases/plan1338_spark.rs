//! Explicit ARM64 replay of the original PLAN-1338 Direct AC tests.
//! Prepare runtime archives and ld.lld first. Run with
//! cargo test -p ace-native --lib spark_1338 -- --ignored --test-threads=1 --nocapture

use super::{
    build_direct_ac_linux_for_target, build_direct_ac_linux_project_for_target, LinuxAcBuildOutcome,
};
use crate::collections_lower::WrapperKnobs;
use crate::collections_observe::{decode, Outcome};
use crate::driver::{LanguageForeignLink, MnRequest};
use crate::linux_exec::run_aarch64_elf;
use crate::mn_target::TargetDesc;
use crate::MnError;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};

macro_rules! plan1338_case {
    ($case:item) => {
        #[ignore = "explicit PLAN-1338 Spark replay with prepared runtime archives and ld.lld"]
        $case
    };
}
#[path = "plan1338_memory_safety.rs"]
mod plan1338_memory_safety;

const ARM: TargetDesc = TargetDesc::LINUX_AARCH64;

// None outside this test's synchronous compilation. Generic text probes
// need their per-op traces even in the collections-observation-off control.
thread_local! {
    static PROBE: Cell<Option<bool>> = const { Cell::new(None) };
}

pub(crate) fn probe() -> Option<bool> {
    PROBE.get()
}

struct ResetProbe;
impl Drop for ResetProbe {
    fn drop(&mut self) {
        PROBE.set(None);
    }
}

// Same surface as the PE tests, with no store or restore. Each request,
// including every V08 step, enters the Direct AC compiler and linker anew.
struct MnDriver {
    resource_knobs: WrapperKnobs,
    text: PathBuf,
    collections: PathBuf,
}

impl MnDriver {
    fn ephemeral() -> Self {
        let root = PathBuf::from(
            std::env::var_os("M35_RUNTIME_DIR").expect("PREPARATION_REQUIRED: M35_RUNTIME_DIR"),
        );
        let text = root.join("libac_text_runtime.a");
        let collections = root.join("libace_collections_runtime.a");
        assert!(
            root.is_absolute() && text.is_file() && collections.is_file(),
            "PREPARATION_REQUIRED: missing Spark archives in {}",
            root.display()
        );
        assert_ne!(
            std::env::var("ACE_NATIVE_RESOURCE_DIAGNOSTICS").as_deref(),
            Ok("0"),
            "PLAN-1338 requires resource diagnostics"
        );
        Self {
            resource_knobs: WrapperKnobs::default(),
            text,
            collections,
        }
    }

    fn request_language(
        &mut self,
        src: &str,
        entry: &str,
        caps: &[String],
        dir: &Path,
        trace_lib: Option<&Path>,
    ) -> MnRequest {
        self.request_language_with(src, "mn.at", entry, caps, dir, trace_lib, None)
    }

    #[allow(clippy::too_many_arguments)]
    fn request_language_with(
        &mut self,
        src: &str,
        path: &str,
        entry: &str,
        caps: &[String],
        dir: &Path,
        trace_lib: Option<&Path>,
        foreign: Option<LanguageForeignLink>,
    ) -> MnRequest {
        assert!(trace_lib.is_none() && foreign.is_none());
        self.run(dir, |elf, nonce| {
            build_direct_ac_linux_for_target(
                ARM,
                "ac/mir-native-language-v1",
                src,
                path,
                entry,
                caps,
                dir,
                elf,
                &self.text,
                &self.collections,
                None,
                None,
                &[],
                nonce,
            )
        })
    }

    fn request_language_project(
        &mut self,
        path: &str,
        files: BTreeMap<String, String>,
        entry: &str,
        caps: &[String],
        dir: &Path,
        trace_lib: Option<&Path>,
    ) -> MnRequest {
        assert!(trace_lib.is_none());
        // V02 names the source-level project entry. The Linux API takes
        // the lowered entry, as in spark_runtime_1404::project_entry.
        assert_eq!(entry, "main");
        self.run(dir, |elf, nonce| {
            build_direct_ac_linux_project_for_target(
                ARM,
                path,
                files,
                "d_main",
                caps,
                dir,
                elf,
                &self.text,
                &self.collections,
                None,
                nonce,
            )
        })
    }

    fn run(&self, dir: &Path, build: impl FnOnce(&Path, u64) -> LinuxAcBuildOutcome) -> MnRequest {
        let tag = dir.file_name().unwrap().to_string_lossy();
        let elf = dir.join("program.elf");
        assert!(dir.is_absolute() && dir.is_dir() && !elf.try_exists().unwrap());
        let nonce = RandomState::new().hash_one(()).max(1);
        let observe = self.resource_knobs.observe;
        let result = {
            assert_eq!(probe(), None);
            PROBE.set(Some(observe));
            let _reset = ResetProbe;
            build(&elf, nonce)
        };
        let mut req = MnRequest {
            ok: false,
            error: None,
            exit_code: None,
            stdout: vec![],
            stderr: vec![],
            obs: Default::default(),
            manifest_fp: None,
            manifest_artifact_id: None,
            workdir: Some(dir.to_path_buf()),
        };
        let (arm, link) = match result {
            LinuxAcBuildOutcome::Diagnosed {
                source_error: Some(snapshot),
                ..
            } => {
                assert!(
                    !elf.try_exists().unwrap(),
                    "source rejection emitted an ELF"
                );
                let cause = snapshot.primary_cause();
                eprintln!(
                    "SPARK1338 {tag} source-reject {} {}",
                    cause.stage, cause.code
                );
                req.error = Some(MnError::Source(Box::new(snapshot)));
                return req;
            }
            LinuxAcBuildOutcome::Ready {
                link: Some(link),
                arm,
                elf_path,
                target,
                abi,
                lang_nonce_hex,
                ..
            } => {
                assert_eq!(target, ARM.triple());
                assert_eq!(abi, ARM.abi_tag());
                assert_eq!(lang_nonce_hex, format!("{nonce:016x}"));
                assert_eq!(Path::new(&elf_path), elf);
                assert_eq!(link.exe_path, elf);
                (arm, link)
            }
            other => panic!("Spark Direct AC build failed: {other:?}"),
        };
        let run = run_aarch64_elf(&link, &[] as &[&str]).expect("run admitted Spark ELF");
        assert_eq!(run.signal, None);
        let status = run.exit_code.expect("missing Spark exit status");
        let (code, stderr) = decode_exit(status, &run.stderr, nonce);
        let mut events = 0;
        match arm.as_str() {
            "collections" | "closures" => match decode(Some(code), &stderr) {
                Ok(obs) => {
                    assert_eq!(obs.outcome, Outcome::Return(code));
                    events = obs.events.len();
                    assert_eq!(events != 0, observe, "unexpected MN-EVT presence");
                }
                Err(e @ MnError::Resource("collections-observation-events", _)) => {
                    assert!(observe);
                    let lines = std::str::from_utf8(&stderr).unwrap();
                    assert_eq!(
                        lines.lines().filter(|l| l.starts_with("MN-EVT ")).count(),
                        8192
                    );
                    assert_eq!(
                        lines
                            .lines()
                            .filter(|l| *l == "MN-COLL-EVT cap=8192")
                            .count(),
                        1
                    );
                    eprintln!("SPARK1338 {tag} elf observation-reject cap=8192");
                    req.error = Some(e);
                    return req;
                }
                Err(e) => panic!("Spark {tag} collections decode: {e:?}"),
            },
            "generic" => {}
            other => panic!("unexpected Spark lane {other}"),
        }
        eprintln!(
            "SPARK1338 {tag} elf return arm={arm} status={status} code={code} events={events}"
        );
        req.ok = true;
        req.exit_code = Some(code);
        req.stdout = run.stdout;
        req.stderr = stderr;
        req
    }
}

// Restore a full language i32 only from one canonical, nonce-bound report
// consistent with the actual Linux status. Keep all other bytes for the oracle.
fn decode_exit(status: i32, stderr: &[u8], nonce: u64) -> (i32, Vec<u8>) {
    let mut wide = None;
    let mut clean = Vec::with_capacity(stderr.len());
    let prefix = format!("MN-LANG-EXIT {nonce:016x} ");
    for line in stderr.split_inclusive(|b| *b == b'\n') {
        if line.starts_with(b"MN-LANG-EXIT ") {
            let hex = std::str::from_utf8(line)
                .unwrap()
                .strip_prefix(&prefix)
                .and_then(|s| s.strip_suffix('\n'))
                .expect("invalid Spark exit transport");
            let bits = u32::from_str_radix(hex, 16).unwrap();
            assert_eq!(hex, format!("{bits:08x}"));
            assert!(bits > 255 && bits as u8 as i32 == status);
            assert!(wide.replace(bits as i32).is_none(), "duplicate wide exit");
        } else {
            clean.extend_from_slice(line);
        }
    }
    (wide.unwrap_or(status), clean)
}
