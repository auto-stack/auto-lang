//! PLAN-921 CA-A (T-05): the controlled MSVC C11 compile+run leg.
//!
//! Toolchain resolution follows the repo's frozen order (the PLAN-797
//! `abi::ctool` locator): `AUTOABI_MSVC_CL` env → vswhere → highest
//! MSVC toolset version. A missing tool is an INFRA error, never a skip.
//!
//! The compile/link runs the REAL `cl.exe` with `/std:c11 /TC` under the
//! ac-core contained executor (CREATE_SUSPENDED + Job subtree, single
//! monotonic deadline, 1 MiB stream caps). The CRT header/lib closure
//! (stdio/inttypes/stdbool + the link step) needs the full MSVC+SDK
//! environment, which `vcvars64.bat` provides; the vcvars path is DERIVED
//! from the resolved cl.exe location (BuildTools or Community — no
//! hardcoded edition), overridable via `A2C_VCVARS64`. `vcvars` itself
//! only sets the environment — the compiler process is the same cl.exe
//! resolved above, still contained and deadlined.
//!
//! Error classification (plan §5.1): a failed compile is an INFRA fact
//! carrying the compiler's diagnostics; it can never stand in for an Auto
//! diagnostic or trap.

use ace_core::link::{run_deadlined_captured, CaptureCaps, CapturedRun};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub mod stdlib_probe;

/// Compile deadline (the 852 budget: 120s compile).
pub const C_COMPILE_DEADLINE: Duration = Duration::from_secs(120);
/// Run deadline (the 852 budget: 30s run).
pub const C_RUN_DEADLINE: Duration = Duration::from_secs(30);
/// Stream cap per leg (1 MiB).
pub const C_STREAM_CAP: usize = 1 << 20;

/// The frozen MSVC C11 flags of this channel (part of every tool
/// identity/cert binding).
pub const C_FLAGS: [&str; 7] = ["-nologo", "-std:c11", "-TC", "-W4", "-WX", "-O2", "-MT"];

/// A controlled infra failure (missing tool / compiler error). Never an
/// Auto-level trap.
#[derive(Debug)]
pub struct CToolError(pub String);

impl std::fmt::Display for CToolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "c-tool infra: {}", self.0)
    }
}

/// Resolve the cl.exe path (env → vswhere → highest toolset; the PLAN-797
/// locator, reused verbatim). A missing tool is an infra error.
pub fn cl_exe() -> Result<PathBuf, CToolError> {
    #[cfg(windows)]
    {
        let tool = ace_abi::ctool::find_cl().map_err(|e| CToolError(format!("{e:?}")))?;
        Ok(tool.cl_exe.clone())
    }
    #[cfg(not(windows))]
    {
        Err(CToolError("MSVC cl.exe toolchain requires Windows".into()))
    }
}

/// The full MSVC/SDK toolchain environment for the C channel: cl path +
/// the derived vcvars64 path + the frozen flags. This is the identity the
/// certification binds.
pub struct CToolchain {
    pub cl_exe: PathBuf,
    pub cl_version: String,
    pub cl_hash: String,
    pub vcvars64: PathBuf,
}

/// Resolve the full toolchain (cl via the frozen locator; vcvars64
/// derived from the cl location, or `A2C_VCVARS64`).
pub fn resolve_toolchain() -> Result<CToolchain, CToolError> {
    #[cfg(not(windows))]
    {
        Err(CToolError("MSVC cl.exe toolchain requires Windows".into()))
    }
    #[cfg(windows)]
    {
        let tool = ace_abi::ctool::find_cl().map_err(|e| CToolError(format!("{e:?}")))?;
        let vcvars64 = match std::env::var("A2C_VCVARS64") {
            Ok(p) if !p.is_empty() => PathBuf::from(p),
            _ => {
                // cl = <VS>/VC/Tools/MSVC/<v>/bin/Hostx64/x64/cl.exe
                // ancestors() includes the file itself: nth(4) = the MSVC
                // toolset dir (the abi::ctool convention), nth(7) = <VS>/VC
                let vc = tool
                    .cl_exe
                    .ancestors()
                    .nth(7)
                    .ok_or_else(|| CToolError("cannot derive VC dir from cl path".into()))?
                    .to_path_buf();
                let p = vc.join("Auxiliary").join("Build").join("vcvars64.bat");
                if !p.is_file() {
                    return Err(CToolError(format!(
                        "vcvars64.bat not found at {} (set A2C_VCVARS64 to override)",
                        p.display()
                    )));
                }
                p
            }
        };
        Ok(CToolchain {
            cl_exe: tool.cl_exe.clone(),
            cl_version: tool.version.clone(),
            cl_hash: tool.cl_hash.clone(),
            vcvars64,
        })
    }
}

/// Run `cmd /D /C call vcvars64 >nul && <argv...> 2>&1` under the
/// contained executor. vcvars only seeds INCLUDE/LIB; the spawned
/// compiler is still job-contained and deadlined.
/// PLAN-1060: the vcvars64 environment is a pure preparation step — capture it
/// ONCE per process and drive `cl.exe` directly afterwards. Identity is
/// unchanged (same cl.exe, same frozen flags, same vcvars content: the vcvars
/// path keys the cache); capture failure falls back to the original
/// `call vcvars64.bat && cl ...` line, so a toolchain without a usable vcvars
/// keeps its exact old behaviour.
static VCVARS_ENV: std::sync::OnceLock<(
    std::path::PathBuf,
    std::collections::HashMap<String, String>,
)> = std::sync::OnceLock::new();

fn capture_vcvars_env(
    vcvars: &Path,
) -> Result<std::collections::HashMap<String, String>, CToolError> {
    let line = format!("call \"{}\" >nul && set", vcvars.display());
    let mut cmd = Command::new("cmd.exe");
    cmd.arg("/D").arg("/C");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.raw_arg(&line);
    }
    #[cfg(not(windows))]
    {
        cmd.arg(&line);
    }
    let run = run_deadlined_captured(
        &mut cmd,
        C_COMPILE_DEADLINE,
        CaptureCaps {
            stdout_max: 8 << 20,
            stderr_max: C_STREAM_CAP,
        },
    )
    .map_err(|e| CToolError(format!("vcvars capture: {e:?}")))?;
    if run.exit_code != Some(0) {
        return Err(CToolError(format!(
            "vcvars capture exited {:?}",
            run.exit_code
        )));
    }
    let text = String::from_utf8_lossy(&run.stdout);
    let mut map = std::collections::HashMap::new();
    for raw in text.lines() {
        if let Some((k, v)) = raw.split_once('=') {
            if !k.trim().is_empty() {
                map.insert(k.trim().to_string(), v.to_string());
            }
        }
    }
    if map.is_empty() {
        return Err(CToolError("vcvars produced no environment".into()));
    }
    Ok(map)
}

fn test_msvc_paths(
    vcvars: &Path,
    raw: &str,
    path: &str,
) -> Option<std::collections::HashMap<String, String>> {
    let data: serde_json::Value = serde_json::from_str(raw).ok()?;
    let field = |name: &str| data.get(name)?.as_str().filter(|text| !text.contains('\0'));
    if Path::new(field("script")?) != vcvars
        || field("sha256")? != ace_a2x_core::sha256::sha256_hex(&std::fs::read(vcvars).ok()?)
    {
        return None;
    }
    let mut paths = std::collections::HashMap::new();
    for name in ["INCLUDE", "LIB", "LIBPATH"] {
        let value = field(name)?;
        if value.is_empty() {
            return None;
        }
        paths.insert(name.to_owned(), value.to_owned());
    }
    let joined = format!("{}{}{}", field("prefix")?, path, field("suffix")?);
    paths.insert("PATH".into(), joined);
    Some(paths)
}

#[test]
fn shared_setup_is_script_bound_and_preserves_the_test_path() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let mut data = serde_json::json!({
        "script": script,
        "sha256": ace_a2x_core::sha256::sha256_hex(&std::fs::read(&script).unwrap()),
        "INCLUDE": "inc", "LIB": "lib", "LIBPATH": "libs",
        "prefix": "vc;", "suffix": ";sdk", "CL": "unrelated"
    });
    let paths = test_msvc_paths(&script, &data.to_string(), "test;original").unwrap();
    assert_eq!(paths["PATH"], "vc;test;original;sdk");
    assert_eq!(paths.len(), 4);
    assert!(!paths.contains_key("CL"));
    assert!(test_msvc_paths(Path::new("other"), &data.to_string(), "path").is_none());
    data["sha256"] = "changed".into();
    assert!(test_msvc_paths(&script, &data.to_string(), "path").is_none());
}

fn prepared_test_env(vcvars: &Path) -> Option<std::collections::HashMap<String, String>> {
    let raw = std::env::var("ACE_TEST_MSVC_PATHS").ok()?;
    if std::env::var_os("NEXTEST").is_none()
        || std::env::var("AUTO_TEST_DOMAIN").as_deref() != Ok("ace")
        || [
            "AUTOABI_MSVC_CL",
            "A2C_VCVARS64",
            "VSCMD_VER",
            "INCLUDE",
            "LIB",
            "LIBPATH",
        ]
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))
    {
        return None;
    }
    let paths = test_msvc_paths(vcvars, &raw, &std::env::var("PATH").ok()?)?;
    let mut env = std::collections::HashMap::new();
    for (name, value) in std::env::vars_os() {
        let name = name.into_string().ok()?;
        if !paths.contains_key(&name.to_ascii_uppercase()) && name != "ACE_TEST_MSVC_PATHS" {
            env.insert(name, value.into_string().ok()?);
        }
    }
    env.extend(paths);
    Some(env)
}

fn cached_vcvars_env(vcvars: &Path) -> Option<&'static std::collections::HashMap<String, String>> {
    let entry = VCVARS_ENV.get_or_init(|| {
        let map = prepared_test_env(vcvars)
            .or_else(|| capture_vcvars_env(vcvars).ok())
            .unwrap_or_default();
        (vcvars.to_path_buf(), map)
    });
    if entry.0 == vcvars && !entry.1.is_empty() {
        Some(&entry.1)
    } else {
        None
    }
}

fn run_via_vcvars(
    tc: &CToolchain,
    argv: &[String],
    cwd: &Path,
    deadline: Duration,
) -> Result<CapturedRun, CToolError> {
    // Fast path: captured environment, direct cl.exe launch (no vcvars shell).
    if let Some(env) = cached_vcvars_env(&tc.vcvars64) {
        let mut cmd = Command::new(&tc.cl_exe);
        for a in argv {
            cmd.arg(a);
        }
        cmd.current_dir(cwd);
        cmd.env_clear();
        for (k, v) in env {
            cmd.env(k, v);
        }
        return run_deadlined_captured(
            &mut cmd,
            deadline,
            CaptureCaps {
                stdout_max: C_STREAM_CAP,
                stderr_max: C_STREAM_CAP,
            },
        )
        .map_err(|e| CToolError(format!("contained spawn: {e:?}")));
    }
    let mut line = String::new();
    line.push_str(&format!("call \"{}\" >nul && ", tc.vcvars64.display()));
    line.push_str(&format!("\"{}\"", tc.cl_exe.display()));
    for a in argv {
        line.push(' ');
        // quote args that contain spaces (paths); the frozen flags and
        // plain file names pass through untouched
        if a.contains(' ') {
            line.push_str(&format!("\"{a}\""));
        } else {
            line.push_str(a);
        }
    }
    let mut cmd = Command::new("cmd.exe");
    cmd.arg("/D").arg("/C");
    // the whole `call ... && cl ...` line must reach cmd VERBATIM — the
    // std default quoting would double-wrap it on Windows
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.raw_arg(&line);
    }
    #[cfg(not(windows))]
    {
        cmd.arg(&line);
    }
    cmd.current_dir(cwd);
    run_deadlined_captured(
        &mut cmd,
        deadline,
        CaptureCaps {
            stdout_max: C_STREAM_CAP,
            stderr_max: C_STREAM_CAP,
        },
    )
    .map_err(|e| CToolError(format!("contained spawn: {e:?}")))
}

/// The C toolchain identity for certification binding (cl banner + hash
/// + vcvars content hash + frozen flags).
pub fn toolchain_identity() -> Result<ace_a2x_c::cert::CToolchainIdentity, CToolError> {
    let tc = resolve_toolchain()?;
    let vcvars_bytes =
        std::fs::read(&tc.vcvars64).map_err(|e| CToolError(format!("read vcvars: {e}")))?;
    Ok(ace_a2x_c::cert::CToolchainIdentity {
        cl_version: tc.cl_version.clone(),
        cl_hash: tc.cl_hash.clone(),
        vcvars_sha256: ace_a2x_core::sha256::sha256_hex(&vcvars_bytes),
        flags: C_FLAGS.iter().map(|s| s.to_string()).collect(),
    })
}

/// Compile ONE standalone C source (the hand-written certification
/// reference) into an exe with the same frozen flags + contained
/// executor — its own translation unit, no generated inputs.
pub fn compile_c_standalone(src: &Path, exe: &Path) -> Result<(), CToolError> {
    compile_c_standalone_observed(src, exe).map(|_| ())
}

/// Same original compile, retaining the captured bytes for explicit certification.
pub fn compile_c_standalone_observed(src: &Path, exe: &Path) -> Result<CapturedRun, CToolError> {
    let tc = resolve_toolchain()?;
    let mut argv: Vec<String> = C_FLAGS.iter().map(|s| s.to_string()).collect();
    argv.push(format!("-Fe:{}", exe.display()));
    argv.push(src.display().to_string());
    let cwd = src
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let run = run_via_vcvars(&tc, &argv, &cwd, C_COMPILE_DEADLINE)?;
    let out = String::from_utf8_lossy(&run.stdout).into_owned();
    let err = String::from_utf8_lossy(&run.stderr).into_owned();
    if run.exit_code != Some(0) {
        return Err(CToolError(format!(
            "cl exited {:?}:\n{}\n{}",
            run.exit_code,
            out.trim(),
            err.trim()
        )));
    }
    if !exe.is_file() {
        return Err(CToolError(format!(
            "cl reported success but exe missing: {}",
            exe.display()
        )));
    }
    Ok(run)
}

/// Compile the C file set (main.c + generated.c, runtime header beside
/// them) into `exe` with the frozen flags. A nonzero exit is an infra
/// error carrying the diagnostics.
pub fn compile_c_fileset(dir: &Path, exe: &Path) -> Result<(), CToolError> {
    compile_c_fileset_observed(dir, exe).map(|_| ())
}

/// PLAN-981（A2C 宿主面真 cl 腿）：fileset 编译 + **额外宿主源**（如
/// `host_stub.c`——宿主 extern 的链接侧实现，与 `main.c`/`generated.c`
/// 一起进同一次 cl 调用）。冻结的 [`compile_c_fileset`] 是空 extras 的
/// 同一编译。
pub fn compile_c_fileset_with_sources(
    dir: &Path,
    exe: &Path,
    extra_sources: &[&str],
) -> Result<CapturedRun, CToolError> {
    let tc = resolve_toolchain()?;
    let mut argv: Vec<String> = C_FLAGS.iter().map(|s| s.to_string()).collect();
    argv.push(format!("-Fe:{}", exe.display()));
    argv.push("main.c".to_string());
    argv.push("generated.c".to_string());
    for s in extra_sources {
        argv.push((*s).to_string());
    }
    let run = run_via_vcvars(&tc, &argv, dir, C_COMPILE_DEADLINE)?;
    let out = String::from_utf8_lossy(&run.stdout).into_owned();
    let err = String::from_utf8_lossy(&run.stderr).into_owned();
    if run.exit_code != Some(0) {
        return Err(CToolError(format!(
            "cl exited {:?}:\n{}\n{}",
            run.exit_code,
            out.trim(),
            err.trim()
        )));
    }
    if !exe.is_file() {
        return Err(CToolError(format!(
            "cl reported success but exe missing: {}",
            exe.display()
        )));
    }
    Ok(run)
}

/// Same original fileset compile with its original captured process terminal.
pub fn compile_c_fileset_observed(dir: &Path, exe: &Path) -> Result<CapturedRun, CToolError> {
    let tc = resolve_toolchain()?;
    let mut argv: Vec<String> = C_FLAGS.iter().map(|s| s.to_string()).collect();
    argv.push(format!("-Fe:{}", exe.display()));
    argv.push("main.c".to_string());
    argv.push("generated.c".to_string());
    let run = run_via_vcvars(&tc, &argv, dir, C_COMPILE_DEADLINE)?;
    let out = String::from_utf8_lossy(&run.stdout).into_owned();
    let err = String::from_utf8_lossy(&run.stderr).into_owned();
    if run.exit_code != Some(0) {
        return Err(CToolError(format!(
            "cl exited {:?}:\n{}\n{}",
            run.exit_code,
            out.trim(),
            err.trim()
        )));
    }
    if !exe.is_file() {
        return Err(CToolError(format!(
            "cl reported success but exe missing: {}",
            exe.display()
        )));
    }
    Ok(run)
}

/// Run a produced exe under the contained executor (30s deadline).
pub fn run_exe(exe: &Path) -> Result<CapturedRun, CToolError> {
    let mut cmd = Command::new(exe);
    run_deadlined_captured(
        &mut cmd,
        C_RUN_DEADLINE,
        CaptureCaps {
            stdout_max: C_STREAM_CAP,
            stderr_max: C_STREAM_CAP,
        },
    )
    .map_err(|e| CToolError(format!("contained run: {e:?}")))
}

/// Compile AND run the file set already materialized in `dir`; returns
/// (stdout, stderr) of the run. Used by the corpus leg and certification
/// (actual and reference compile the same way, independently).
pub fn compile_and_run_c(dir: &Path, exe_name: &str) -> Result<(String, String), CToolError> {
    let (_, run) = compile_and_run_c_observed(dir, exe_name)?;
    Ok((
        String::from_utf8_lossy(&run.stdout).into_owned(),
        String::from_utf8_lossy(&run.stderr).into_owned(),
    ))
}

/// Certification's original two process observations; no second execution.
pub fn compile_and_run_c_observed(
    dir: &Path,
    exe_name: &str,
) -> Result<(CapturedRun, CapturedRun), CToolError> {
    let mut stages = ace_artifacts::stages::Stages::new("a2x.c.tool");
    let exe = dir.join(exe_name);
    let compile = compile_c_fileset_observed(dir, &exe)?;
    stages.mark("cl");
    let run = run_exe(&exe)?;
    stages.mark("run");
    if run.exit_code != Some(0) {
        return Err(CToolError(format!(
            "program exited {:?}: {}",
            run.exit_code,
            String::from_utf8_lossy(&run.stderr)
        )));
    }
    Ok((compile, run))
}

/// Byte-exact original sub-process observation. Contains no PASS/FAIL field.
pub fn captured_observation(run: &CapturedRun) -> serde_json::Value {
    let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    serde_json::json!({
        "exit_code": run.exit_code,
        "stdout_hex": hex(&run.stdout),
        "stderr_hex": hex(&run.stderr),
    })
}
