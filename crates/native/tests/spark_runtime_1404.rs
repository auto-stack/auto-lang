//! Explicit S3d integration. See PLAN-1404 §6 for source-bound preparation.
#![cfg(all(target_os = "linux", target_arch = "aarch64"))]
use ace_native::{console, linux_exec::run_aarch64_elf, mn_target::TargetDesc};
use std::{fs, path::PathBuf};
const ARM: TargetDesc = TargetDesc::LINUX_AARCH64;

struct Dir(PathBuf);
impl Dir {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("s3d-{tag}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn check_console(source: &str, caps: &[&str], expected: &[u8], code: i32) {
    let dir = Dir::new("console");
    let mir = console::console_compile(source, "d_main").unwrap();
    console::console_authorize(
        &mir,
        &caps.iter().map(|x| x.to_string()).collect::<Vec<_>>(),
    )
    .unwrap();
    let link = console::console_native_build_elf_for_target(ARM, &mir, "d_main", &dir.0).unwrap();
    let run = run_aarch64_elf(&link, &[] as &[&str]).unwrap();
    assert_eq!(
        (run.exit_code, run.signal, run.stdout, run.stderr),
        (Some(code), None, expected.to_vec(), vec![]),
        "{source}"
    );
}

#[test]
#[ignore = "explicit Spark integration with prepared text runtime and ld.lld"]
fn text_imports() {
    for (expr, expected) in [
        ("s.len()", "2"),
        ("s.clone()", "你好"),
        ("s == \"你好\"", "true"),
        ("s.char_at(1)", "好"),
        ("s.len_bytes()", "6"),
    ] {
        check_console(
            &format!(r#"fn main() int {{ let s = "你好"; print({expr}); return 1 }}"#),
            &["console.stdout"],
            format!("{expected}\n").as_bytes(),
            1,
        );
    }
}

#[test]
#[ignore = "explicit Spark integration with ld.lld"]
fn platform_twin() {
    check_console(
        include_str!("cases/elf03_twin.at"),
        &["platform.io.stdout", "platform.io.write"],
        b"twin\n",
        7,
    );
}

use ace_native::linux_lang::{build_direct_ac_linux_for_target, LinuxAcBuildOutcome};

fn runtime(name: &str) -> PathBuf {
    let root = PathBuf::from(
        std::env::var_os("M35_RUNTIME_DIR").expect("PREPARATION_REQUIRED: M35_RUNTIME_DIR"),
    );
    assert!(root.is_absolute());
    root.join(format!("lib{name}.a"))
}
fn source(src: &str, dir: &Dir, target: TargetDesc, text: &std::path::Path) -> LinuxAcBuildOutcome {
    build_direct_ac_linux_for_target(
        target,
        "ac/mir-native-language-v1",
        src,
        "main.at",
        "d_main",
        &["console.stdout".into()],
        &dir.0,
        &dir.0.join("program.elf"),
        text,
        &runtime("ace_collections_runtime"),
        Some(&runtime("ac_sched_runtime")),
        None,
        &[],
        0x1404,
    )
}

fn execute(outcome: LinuxAcBuildOutcome, lane: &str, code: i32, out: &[u8]) -> String {
    let LinuxAcBuildOutcome::Ready {
        arm,
        link: Some(link),
        target,
        abi,
        elf_path,
        ..
    } = outcome
    else {
        panic!("{outcome:?}")
    };
    assert_eq!(arm, lane);
    assert_eq!(
        (target.as_str(), abi.as_str()),
        (ARM.triple(), ARM.abi_tag())
    );
    assert_eq!(link.exe_path, PathBuf::from(elf_path));
    let receipt = fs::read_to_string(&link.receipt_path).unwrap();
    assert!(
        receipt.contains("runtime blake3=") && !receipt.contains("--allow-multiple-definition")
    );
    if let Some(dir) = std::env::var_os("M35_RUNTIME_OUT") {
        let dir = PathBuf::from(dir);
        fs::create_dir_all(&dir).unwrap();
        fs::copy(
            &link.exe_path,
            dir.join(format!(
                "{}-{lane}-{code}.elf",
                std::thread::current().name().unwrap()
            )),
        )
        .unwrap();
        fs::copy(
            &link.receipt_path,
            dir.join(format!(
                "{}-{lane}-{code}.txt",
                std::thread::current().name().unwrap()
            )),
        )
        .unwrap();
    }
    let run = run_aarch64_elf(&link, &[] as &[&str]).unwrap();
    let err = String::from_utf8(run.stderr).unwrap();
    assert_eq!(
        (run.signal, run.exit_code, run.stdout.as_slice()),
        (None, Some(code), out),
        "{err}"
    );
    err
}
fn language(src: &str, lane: &str, code: i32, out: &[u8]) -> String {
    let dir = Dir::new(lane);
    execute(
        source(src, &dir, ARM, &runtime("ac_text_runtime")),
        lane,
        code,
        out,
    )
}
fn clean(err: &str) {
    let value = |name: &str| {
        err.lines()
            .find_map(|s| s.strip_prefix(&format!("MN-COLL {name}=")))
            .unwrap_or_else(|| panic!("missing {name}: {err}"))
            .parse::<u64>()
            .unwrap()
    };
    for key in [
        "live",
        "bytes",
        "invalid",
        "arena_live",
        "arena_invalid",
        "text_metadata",
    ] {
        assert_eq!(value(key), 0, "{key}: {err}");
    }
    assert_eq!(value("allocs"), value("frees"), "{err}");
    assert_ne!(value("allocs"), 0);
    assert_ne!(value("arena_peak"), 0);
    assert_eq!(value("arena_peak") % rustix::param::page_size() as u64, 0);
}

#[test]
#[ignore = "explicit Spark integration with runtime-dev"]
fn collection_ownership() {
    let err = language(
        r#"fn main() int {
        var xs = List<Str>.new()
        xs.push("你好")
        let n = xs.get(0).len()
        xs.clear()
        return 40+n+xs.len()
    }"#,
        "collections",
        42,
        b"",
    );
    clean(&err);
}
#[test]
#[ignore = "explicit Spark integration with runtime-dev"]
fn collection_error_cleanup() {
    let err = language(
        r#"fn leaf() int { let xs = [1]; return xs[-1] }
fn main() int {
    try { return leaf() } catch e { if e == "IndexError: index -1 out of range" { return 42 }; return 0 }
}"#,
        "collections",
        42,
        b"",
    );
    clean(&err);
}
#[test]
#[ignore = "explicit Spark integration with runtime-dev"]
fn language_error() {
    let err = language(
        r#"fn inner() int { fail("boom") }
fn main() int { return inner() }"#,
        "collections",
        73,
        b"",
    );
    clean(&err);
    assert!(
        err.starts_with("MN-LANG-ERROR: boom\n")
            && err.ends_with("MN-LANG-EXIT 0000000000001404\n"),
        "{err}"
    );
}
#[test]
#[ignore = "explicit Spark integration with runtime-dev"]
fn scheduler_reply_and_drain() {
    let err = language(
        r#"task Q {
    on { n int -> { reply(n + 1) } }
}
fn main() {
    let h = Task.spawn("Q", 4)
    let v = h.ask(41).wait
    print(v)
}"#,
        "sched",
        0,
        b"42\n",
    );
    assert!(err.is_empty(), "{err}");
}

#[test]
#[ignore = "explicit Spark integration with ld.lld"]
fn pages_file_io_and_errno() {
    let dir = Dir::new("io");
    let path = dir.0.join("中文.txt");
    let src = format!(
        r#"fn main() int {{
    let ps = mem_page_size()
    if ps != {} {{ return 1 }}
    let h = mem_alloc(ps + 1)
    if h <= 0 {{ return 2 }}
    if mem_mapped_len(h) != 2 * ps {{ return 3 }}
    if mem_write_u8(h,ps,90) != 0 {{ return 4 }}
    if mem_read_u8(h,ps) != 90 {{ return 5 }}
    if mem_read_u8(h,ps+1) != -4 {{ return 6 }}
    if mem_borrow(h) != 1 {{ return 7 }}
    if mem_free(h) != -5 {{ return 8 }}
    if mem_unborrow(h) != 0 {{ return 9 }}
    if mem_free(h) != 0 {{ return 10 }}
    if mem_free(h) != -6 {{ return 11 }}
    let fd=probe_openat(-100,"{}",577,384)
    if fd < 0 {{ return 12 }}
    if probe_write_fd(fd,"你") != 3 {{ return 13 }}
    if probe_close(fd) != 0 {{ return 14 }}
    if probe_close(fd) != -9 {{ return 15 }}
    if probe_openat(-100,"{}.missing",1,0) != -2 {{ return 16 }}
    return 42
}}"#,
        rustix::param::page_size(),
        path.display(),
        path.display()
    );
    check_console(&src, &["platform.mem", "platform.probe"], b"", 42);
    assert_eq!(fs::read(path).unwrap(), "你".as_bytes());
}

#[test]
#[ignore = "explicit Spark integration with prepared collections archive"]
fn stdlib_round_trip() {
    use ace_core::source::{
        cst::FrontBudget,
        packages::{AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs},
    };
    use ace_source_query::modules::packages::{
        assemble_stdlib_sys_inputs, compile_assembled_aggregates_inputs,
    };
    let dir = Dir::new("stdlib");
    let file = dir.0.join("文件.txt");
    let src = format!(
        r#"use std.file.write_text
use std.file.read_text
use std.file.size
use std.file.exists
fn main() int {{
    let path Str = "{}"
    if exists(path.clone()) {{ return 1 }}
    if write_text(path.clone(),"A中\0Z") != 0 {{ return 2 }}
    if size(path.clone()) != 6i64 {{ return 3 }}
    if read_text(path.clone()) != "A中\0Z" {{ return 4 }}
    return 42
}}"#,
        file.display()
    );
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, TargetOs::Linux);
    let inputs =
        assemble_stdlib_sys_inputs(&[("main.at".into(), src)], "app::main", &mut ctx).unwrap();
    let product = compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        FrontBudget::WORK_OWNED_64MIB,
        &ctx,
    )
    .unwrap();
    let build = |target, lib: &std::path::Path, caps: &[String]| {
        ace_native::linux_lang::build_stdlib_ac_linux_for_target(
            target,
            &product.compiled.checked,
            "main",
            caps,
            &dir.0,
            &dir.0.join("stdlib.elf"),
            lib,
            1404,
            1404,
        )
    };
    let arm_lib = runtime("ace_collections_runtime");
    let x86_lib = PathBuf::from(std::env::var_os("M35_X86_RUNTIME_DIR").unwrap())
        .join("libace_collections_runtime.a");
    for (target, lib) in [(ARM, &x86_lib), (TargetDesc::LINUX_X86_64, &arm_lib)] {
        let wrong = build(target, lib, &[]);
        assert!(
            matches!(&wrong,LinuxAcBuildOutcome::Error{code,message} if code=="mn.unsupported.target-runtime" && message.contains(target.triple())),
            "{wrong:?}"
        );
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
    }
    let denied = build(ARM, &arm_lib, &[]);
    assert!(
        matches!(&denied,LinuxAcBuildOutcome::Error{message,..} if message.contains("platform.")),
        "{denied:?}"
    );
    assert!(!file.exists() && !dir.0.join("stdlib.elf").exists());
    let outcome = build(
        ARM,
        &arm_lib,
        &[
            "platform.mem".into(),
            "platform.file".into(),
            "platform.file.path".into(),
        ],
    );
    let err = execute(outcome, "closures-platform-linux", 42, b"");
    clean(&err);
    assert_eq!(fs::read(file).unwrap(), "A中\0Z".as_bytes());
}

#[test]
#[ignore = "explicit Spark integration with runtime-dev"]
fn scheduler_error_thread() {
    let err = language(
        r#"fn worker(n int) int { fail("task boom") }
fn main() { go worker(42) }"#,
        "sched",
        73,
        b"",
    );
    assert_eq!(err, "sched: task boom\nMN-LANG-EXIT 0000000000001404\n");
}

#[test]
#[ignore = "explicit ARM64 and x86-64 runtime-dev archives"]
fn machine_mismatch_and_recovery() {
    let d = Dir::new("machines");
    let src = r#"fn main() int { return 42 }"#;
    let text = runtime("ac_text_runtime");
    let other = PathBuf::from(std::env::var_os("M35_X86_RUNTIME_DIR").unwrap());
    let x86 = TargetDesc::LINUX_X86_64;
    let good = source(src, &d, ARM, &text);
    let LinuxAcBuildOutcome::Ready {
        link: Some(link), ..
    } = good
    else {
        panic!("{good:?}")
    };
    let old = fs::read(&link.receipt_path).unwrap();
    for (target, path) in [
        (ARM, other.join("libac_text_runtime.a")),
        (x86, text.clone()),
    ] {
        let bad = source(src, &d, target, &path);
        assert!(
            matches!(&bad,LinuxAcBuildOutcome::Error{code,message} if code=="mn.unsupported.target-runtime" && message.contains(target.triple())),
            "{bad:?}"
        );
        assert_eq!(old, fs::read(&link.receipt_path).unwrap());
    }
    let src = "fn main() int { var xs = List<int>.new()\n xs.push(42)\n return xs.get(0) }";
    let wrong = build_direct_ac_linux_for_target(
        ARM,
        "ac/mir-native-language-v1",
        src,
        "main.at",
        "d_main",
        &[],
        &d.0,
        &link.exe_path,
        &text,
        &text,
        None,
        None,
        &[],
        1404,
    );
    assert!(
        matches!(&wrong,LinuxAcBuildOutcome::Error{code,message} if code=="mn.unsupported.target-runtime" && message.contains("mn_coll_")),
        "{wrong:?}"
    );
    assert_eq!(old, fs::read(&link.receipt_path).unwrap());
    let run = run_aarch64_elf(&link, &[] as &[&str]).unwrap();
    assert_eq!((run.signal, run.exit_code), (None, Some(42)));
    let legacy = build_direct_ac_linux_for_target(
        x86,
        "ac/mir-native-language-v1",
        src,
        "main.at",
        "d_main",
        &[],
        &d.0,
        &d.0.join("x86.elf"),
        &other.join("libac_text_runtime.a"),
        &other.join("libace_collections_runtime.a"),
        Some(&other.join("libac_sched_runtime.a")),
        None,
        &[],
        1404,
    );
    assert!(
        matches!(&legacy,LinuxAcBuildOutcome::Ready{link:None,target,..} if target==x86.triple()),
        "{legacy:?}"
    );
    let bytes = fs::read(d.0.join("x86.elf")).unwrap();
    ace_native::platform_io_linux::audit_elf_for_target(x86, &bytes, 4096).unwrap();
    assert!(ace_native::platform_io_linux::audit_elf_for_target(ARM, &bytes, 4096).is_err());
    if let Some(dir) = std::env::var_os("M35_RUNTIME_OUT") {
        fs::create_dir_all(&dir).unwrap();
        fs::write(PathBuf::from(dir).join("x86.elf"), bytes).unwrap();
    }
}

#[test]
#[ignore = "explicit Spark integration with runtime-dev"]
fn scheduler_owned_state() {
    let err = language(
        r#"task Counter {
    label = "default"
    on { n int -> { print(label) } }
}
fn main() {
    let h = Task.spawn("Counter", 4, "你好")
    h.send(1)
}"#,
        "sched",
        0,
        "你好\n".as_bytes(),
    );
    assert!(err.is_empty(), "{err}");
}

#[test]
#[ignore = "explicit Spark integration with runtime-dev"]
fn project_entry() {
    let dir = Dir::new("project");
    let src = "fn main() int { return 42 }";
    let files = std::collections::BTreeMap::from([("main.at".to_owned(), src.to_owned())]);
    let outcome = ace_native::linux_lang::build_direct_ac_linux_project_for_target(
        ARM,
        "main.at",
        files,
        "d_main",
        &[],
        &dir.0,
        &dir.0.join("project.elf"),
        &runtime("ac_text_runtime"),
        &runtime("ace_collections_runtime"),
        None,
        1404,
    );
    let err = execute(outcome, "generic", 42, b"");
    assert!(err.is_empty(), "{err}");
}
