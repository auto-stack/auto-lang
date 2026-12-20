//! PLAN-1181: Linux target builder for direct AC ordinary-language Linux ELF cases.
//! Reads one JSON request on stdin and emits one JSON outcome on stdout.

use ace_native::linux_lang::{
    build_direct_ac_linux_for_target, build_direct_ac_linux_project_for_target,
    build_direct_ac_linux_project_with_sched, build_direct_ac_linux_with_foreign,
};
use ace_native::mn_target::TargetDesc;
use serde::Deserialize;
use std::io::Read as _;
use std::path::PathBuf;

#[derive(Deserialize)]
struct Request {
    recipe: String,
    source_path: PathBuf,
    entry: String,
    #[serde(default)]
    caps: Vec<String>,
    workdir: PathBuf,
    out_elf: PathBuf,
    text_lib_linux: PathBuf,
    collections_lib_linux: PathBuf,
    #[serde(default)]
    sched_lib_linux: Option<PathBuf>,
    #[serde(default = "default_nonce")]
    lang_nonce: u64,
    /// PLAN-1251: a multi-file case — `{"entry_path", "files": [{"path", "text"}]}`.
    #[serde(default)]
    project: Option<Project>,
    /// PLAN-1261: preserve `.as` (auto-script) vs `.at` module path on single-file cases.
    #[serde(default)]
    virtual_path: Option<String>,
    /// PLAN-1272: optional foreign provider binding and extra static libraries.
    #[serde(default)]
    foreign: Option<ace_av::foreign_source::ForeignSpec>,
    #[serde(default)]
    extra_libs: Vec<PathBuf>,
}

#[derive(Deserialize)]
struct Project {
    entry_path: String,
    #[serde(default)]
    files: Vec<ProjectFile>,
}

#[derive(Deserialize)]
struct ProjectFile {
    path: String,
    text: String,
}

fn default_nonce() -> u64 {
    0x1181_a55a_c33c_9669
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let arm = args == ["--aarch64"];
    assert!(arm || args.is_empty(), "expected optional --aarch64");
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .expect("read request JSON from stdin");
    let req: Request = serde_json::from_str(&input).expect("parse request JSON");
    let src = std::fs::read_to_string(&req.source_path).expect("read Auto source");
    let nonce = req.lang_nonce;
    let outcome = match &req.project {
        Some(project) => {
            if arm {
                assert!(
                    req.foreign.is_none() && req.extra_libs.is_empty(),
                    "foreign project unsupported"
                );
            }
            let mut files = std::collections::BTreeMap::new();
            files.insert(project.entry_path.clone(), src);
            for file in &project.files {
                files.insert(file.path.clone(), file.text.clone());
            }
            if arm {
                build_direct_ac_linux_project_for_target(
                    TargetDesc::LINUX_AARCH64,
                    &project.entry_path,
                    files,
                    &req.entry,
                    &req.caps,
                    &req.workdir,
                    &req.out_elf,
                    &req.text_lib_linux,
                    &req.collections_lib_linux,
                    req.sched_lib_linux.as_deref(),
                    nonce,
                )
            } else {
                build_direct_ac_linux_project_with_sched(
                    &project.entry_path,
                    files,
                    &req.entry,
                    &req.caps,
                    &req.workdir,
                    &req.out_elf,
                    &req.text_lib_linux,
                    &req.collections_lib_linux,
                    req.sched_lib_linux.as_deref(),
                    nonce,
                )
            }
        }
        None => {
            let module_path = req
                .virtual_path
                .as_deref()
                .or_else(|| req.source_path.file_name().and_then(|s| s.to_str()))
                .unwrap_or("mn.at");
            if arm {
                build_direct_ac_linux_for_target(
                    TargetDesc::LINUX_AARCH64,
                    &req.recipe,
                    &src,
                    module_path,
                    &req.entry,
                    &req.caps,
                    &req.workdir,
                    &req.out_elf,
                    &req.text_lib_linux,
                    &req.collections_lib_linux,
                    req.sched_lib_linux.as_deref(),
                    req.foreign.as_ref(),
                    &req.extra_libs,
                    nonce,
                )
            } else {
                build_direct_ac_linux_with_foreign(
                    &req.recipe,
                    &src,
                    module_path,
                    &req.entry,
                    &req.caps,
                    &req.workdir,
                    &req.out_elf,
                    &req.text_lib_linux,
                    &req.collections_lib_linux,
                    req.sched_lib_linux.as_deref(),
                    req.foreign.as_ref(),
                    &req.extra_libs,
                    nonce,
                )
            }
        }
    };
    println!(
        "{}",
        serde_json::to_string(&outcome).expect("serialize LinuxAcBuildOutcome")
    );
}
