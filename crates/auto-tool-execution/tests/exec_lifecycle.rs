//! PLAN-816 T-02 正反例(AC-02 当期面):具名测试子进程 `te-child`
//! (`CARGO_BIN_EXE_te-child`)驱动的 argv/cwd/env/stdio/退出分类/
//! deadline/cancel/树退出。全部等待自带截止(观察循环有界),不依赖
//! 外部无界睡眠。

use auto_tool_execution::{
    run, spawn, ExecutionError, ExecutionSpec, ExitKind, StdioPolicy, TreeScope,
};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const TE_CHILD: &str = env!("CARGO_BIN_EXE_te-child");
const MODE: &str = "TE_CHILD_MODE";
const ARG1: &str = "TE_CHILD_ARG1";
const ARG2: &str = "TE_CHILD_ARG2";

#[test]
fn prepared_command_keeps_environment_clear_argv_and_cwd() {
    use auto_tool_execution::run_command_capture;
    let temp = TempDir::new("prepared-command");
    let mut command = std::process::Command::new(TE_CHILD);
    command
        .env_clear()
        .env(MODE, "probe")
        .env(ARG1, "PREPARED_COMMAND_MARKER")
        .env("PREPARED_COMMAND_MARKER", "actual-value")
        .current_dir(temp.path());
    let result = run_command_capture(
        command,
        TreeScope::ProcessTree,
        Some(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(result.kind, ExitKind::Success);
    let stderr = result.stderr_lossy().unwrap();
    assert!(stderr.contains("PREPARED_COMMAND_MARKER=actual-value"));
    assert!(stderr.contains(temp.path().to_str().unwrap()));

    let key = "AUTO_TOOL_EXEC_PREPARED_PARENT_ONLY";
    let previous = std::env::var_os(key);
    std::env::set_var(key, "must-not-inherit");
    let mut command = std::process::Command::new(TE_CHILD);
    command.env_clear().env(MODE, "env").env(ARG1, key);
    let result = run_command_capture(
        command,
        TreeScope::ProcessTree,
        Some(Duration::from_secs(5)),
    );
    match previous {
        Some(value) => std::env::set_var(key, value),
        None => std::env::remove_var(key),
    }
    assert_eq!(
        result.unwrap().kind,
        ExitKind::Failure(3),
        "env_clear must survive the adapter"
    );

    let mut command = std::process::Command::new(TE_CHILD);
    command
        .env(MODE, "echo-args")
        .args(["with spaces", "", "literal;$value"]);
    let result = run_command_capture(
        command,
        TreeScope::ProcessTree,
        Some(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(result.kind, ExitKind::Success);
    assert_eq!(
        result.stdout_lossy().unwrap(),
        "with spaces\n\nliteral;$value\n"
    );
}

/// 超时路径保留已捕获字节（F-816 R2-06）。截止取本文件"子进程须先
/// 动作"用例的统一 5s：`run()` 的截止覆盖进程创建，本机进程创建延迟
/// 在负载下成簇尖峰（实测最大约 0.7s），原 500ms 会让子进程在写出
/// 任何字节前即被终止（PLAN-1351 复现 2/40），场景落空。
#[test]
fn prepared_command_timeout_keeps_partial_capture() {
    let mut command = std::process::Command::new(TE_CHILD);
    command
        .env(MODE, "stdout-kib")
        .env(ARG1, "1")
        .env(ARG2, "30");
    let result = auto_tool_execution::run_command_capture(
        command,
        TreeScope::ProcessTree,
        Some(Duration::from_secs(5)),
    )
    .unwrap();
    assert!(matches!(result.kind, ExitKind::Timeout { .. }));
    assert_eq!(result.stdout.as_ref().unwrap(), &vec![b'x'; 1024]);
}

#[test]
fn prepared_command_preserves_invalid_utf8_as_raw_capture() {
    let mut command = std::process::Command::new(TE_CHILD);
    command.env(MODE, "stdout-invalid-utf8");
    let result = auto_tool_execution::run_command_capture(
        command,
        TreeScope::ProcessTree,
        Some(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(result.kind, ExitKind::Success);
    assert_eq!(
        result.stdout.as_deref(),
        Some(b"{\"value\":\"\xff\"}".as_slice())
    );
}

#[test]
fn prepared_command_reaps_the_exited_parents_descendants() {
    let temp = TempDir::new("prepared-tree");
    let heartbeat = temp.path().join("heartbeat");
    let mut command = std::process::Command::new(TE_CHILD);
    command
        .env(MODE, "grandchild")
        .env(ARG1, "1")
        .env(ARG2, &heartbeat);
    let result = auto_tool_execution::run_command_capture(
        command,
        TreeScope::ProcessTree,
        Some(Duration::from_secs(5)),
    )
    .unwrap();
    assert_eq!(result.kind, ExitKind::Success);
    let before = last_tick_millis(&heartbeat).expect("the real descendant ran");
    std::thread::sleep(Duration::from_millis(350));
    assert_eq!(
        last_tick_millis(&heartbeat),
        Some(before),
        "no owned descendant after return"
    );
}

/// te-child + 模式环境(argv 保持纯负载,协议不占 argv)。
fn child_spec(mode: &str) -> ExecutionSpec {
    let mut spec = ExecutionSpec::new([TE_CHILD]);
    spec.env.push((MODE.into(), mode.into()));
    spec
}

fn with_args(mut spec: ExecutionSpec, a1: &str, a2: Option<&str>) -> ExecutionSpec {
    spec.env.push((ARG1.into(), a1.into()));
    if let Some(a2) = a2 {
        spec.env.push((ARG2.into(), a2.into()));
    }
    spec
}

/// 每测试独立的临时目录(std-only;结尾尽力清理)。
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!(
            "auto-tool-exec-{}-{}-{}",
            tag,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        TempDir(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 规范化比较路径(剥 Windows 扩展前缀)。
fn canon(p: &Path) -> PathBuf {
    let c = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = c.to_string_lossy().to_string();
    PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s))
}

fn last_tick_millis(hb: &Path) -> Option<u128> {
    let content = std::fs::read_to_string(hb).ok()?;
    content
        .lines()
        .filter_map(|l| l.strip_prefix("tick "))
        .next_back()
        .and_then(|n| n.parse().ok())
}

/// 等到 heartbeat 出现首 tick(有界)。
fn wait_first_tick(hb: &Path, limit: Duration) {
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline {
        if last_tick_millis(hb).is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("grandchild heartbeat never started within {limit:?}");
}

// A fixture may deliberately outlive the execution API, but must not outlive
// its test. Waiting happens AFTER the measured API interval; no deadline or
// ownership assertion is relaxed and no unowned child is killed early.
fn wait_fixture_exit(pid: u32, limit: Duration) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut std::ffi::c_void;
            fn WaitForSingleObject(handle: *mut std::ffi::c_void, ms: u32) -> u32;
            fn CloseHandle(handle: *mut std::ffi::c_void) -> i32;
        }
        let handle = unsafe { OpenProcess(0x0010_0000, 0, pid) }; // SYNCHRONIZE
        if handle.is_null() {
            let error = std::io::Error::last_os_error();
            if error.raw_os_error() == Some(87) {
                return Ok(());
            } // already exited
            return Err(error);
        }
        let status = unsafe { WaitForSingleObject(handle, limit.as_millis() as u32) };
        let wait_error = (status == u32::MAX).then(std::io::Error::last_os_error);
        unsafe {
            CloseHandle(handle);
        }
        if status == 0 {
            return Ok(());
        }
        if let Some(error) = wait_error {
            return Err(error);
        }
        return Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            format!("fixture {pid} did not reach its own exit (wait={status})"),
        ));
    }
    #[cfg(unix)]
    {
        unsafe extern "C" {
            fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
            fn kill(pid: i32, sig: i32) -> i32;
        }
        let deadline = Instant::now() + limit;
        loop {
            let mut status = 0;
            let reaped = unsafe { waitpid(pid as i32, &mut status, 1) }; // WNOHANG
            if reaped == pid as i32 {
                return Ok(());
            }
            if reaped < 0 && unsafe { kill(pid as i32, 0) } != 0 {
                let error = std::io::Error::last_os_error();
                if error.raw_os_error() == Some(3) {
                    return Ok(());
                } // ESRCH
                return Err(error);
            }
            if Instant::now() >= deadline {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    "fixture still live",
                ));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn wait_heartbeat_fixture_exit(hb: &Path) {
    wait_first_tick(hb, Duration::from_secs(2));
    let pid: u32 = std::fs::read_to_string(format!("{}.pid", hb.display()))
        .expect("fixture PID published before first tick")
        .parse()
        .expect("fixture PID");
    wait_fixture_exit(pid, Duration::from_secs(6)).expect("fixture self-exit, no workload leak");
}

// ---------------------------------------------------------------------------
// argv / cwd / env
// ---------------------------------------------------------------------------

#[test]
fn argv_exact_passthrough_spaces_unicode_empty() {
    let payload = ["--flag with spaces", "参数 含空格/Unicode", "", "plain-arg"];
    let mut spec = ExecutionSpec::new(std::iter::once(TE_CHILD).chain(payload.iter().copied()));
    spec.env.push((MODE.into(), "echo-args".into()));
    let result = run(&spec).expect("run echo-args");
    assert_eq!(
        result.kind,
        ExitKind::Success,
        "{:?} {:?}",
        result.kind,
        result.stderr_lossy()
    );
    let stdout = result.stdout_lossy().expect("captured stdout");
    let lines: Vec<&str> = stdout.trim_end_matches('\n').split('\n').collect();
    // 空参数在 te-child 里输出为空行:逐值断言(长度即身份)。
    assert_eq!(lines, payload, "argv must round-trip exactly");
}

#[test]
fn cwd_honored() {
    let tmp = TempDir::new("cwd");
    let spec = with_args(child_spec("pwd"), "", None);
    let mut spec = spec;
    spec.cwd = Some(tmp.path().to_path_buf());
    let result = run(&spec).expect("run pwd");
    assert_eq!(result.kind, ExitKind::Success);
    let printed = PathBuf::from(result.stdout_lossy().unwrap().trim().to_string());
    assert_eq!(
        canon(&printed),
        canon(tmp.path()),
        "child cwd must be the explicit spec.cwd"
    );
}

#[test]
fn env_additive_and_override() {
    // 覆盖:显式 env 值可见。
    let mut spec = with_args(child_spec("env"), "TE816_VAR", None);
    spec.env
        .push(("TE816_VAR".into(), "child-value-816".into()));
    let result = run(&spec).expect("run env override");
    assert_eq!(result.kind, ExitKind::Success);
    assert_eq!(result.stdout_lossy().unwrap().trim(), "child-value-816");

    // 增量:未声明的继承变量(PATH)仍可见,证明不是清空基线。
    let spec = with_args(child_spec("env"), "PATH", None);
    let result = run(&spec).expect("run env inherit");
    assert_eq!(result.kind, ExitKind::Success);
    assert!(
        !result.stdout_lossy().unwrap().trim().is_empty(),
        "inherited PATH must remain visible"
    );
}

/// PLAN-815 R4-01（F-815-T05-R4-01）：`env_remove` 先于 `env` 应用——
/// 宿主进程环境里的陈旧同名变量不漏进子进程（"每个子进程只获得本次
/// 调用的上下文"隔离合同）。正控=显式对在场；负控=继承值被移除。
#[test]
fn env_remove_strips_inherited_key_before_env_adds() {
    const PROBE: &str = "TE816_REMOVE_PROBE";
    // SAFETY: nextest 单测单进程;测试尾恢复。
    unsafe {
        std::env::set_var(PROBE, "stale-host-value");
    }

    // 正控:显式 env 对(移除同名继承值后)在场。
    let mut spec = with_args(child_spec("env"), PROBE, None);
    spec.env_remove.push(PROBE.into());
    spec.env.push((PROBE.into(), "per-request".into()));
    let result = run(&spec).expect("run env remove+add");
    assert_eq!(result.kind, ExitKind::Success);
    assert_eq!(result.stdout_lossy().unwrap().trim(), "per-request");

    // 负控:仅移除——子进程看不到宿主继承值(te-child env 模式缺失=exit 3)。
    let mut spec = with_args(child_spec("env"), PROBE, None);
    spec.env_remove.push(PROBE.into());
    let result = run(&spec).expect("run env remove-only");
    assert!(
        matches!(result.kind, ExitKind::Failure(3)),
        "inherited value must be stripped, got {:?}",
        result.kind
    );

    // SAFETY: 恢复测试进程环境。
    unsafe {
        std::env::remove_var(PROBE);
    }
}

// ---------------------------------------------------------------------------
// 退出 / 错误分类
// ---------------------------------------------------------------------------

#[test]
fn exit_classification_zero_and_nonzero() {
    let zero = run(&with_args(child_spec("exit"), "0", None)).expect("exit 0");
    assert_eq!(zero.kind, ExitKind::Success);

    let seven = run(&with_args(child_spec("exit"), "7", None)).expect("exit 7");
    assert_eq!(seven.kind, ExitKind::Failure(7));
}

#[test]
fn spawn_error_named_for_missing_program() {
    let spec = ExecutionSpec::new(["definitely-missing-te-child-816"]);
    let err = run(&spec).unwrap_err();
    match &err {
        ExecutionError::Spawn { program, .. } => {
            assert_eq!(program.to_string_lossy(), "definitely-missing-te-child-816");
        }
        other => panic!("expected Spawn error, got {other:?}"),
    }
    assert!(
        err.to_string().contains("definitely-missing-te-child-816"),
        "diagnostic must name the program: {err}"
    );
}

// ---------------------------------------------------------------------------
// stdio
// ---------------------------------------------------------------------------

#[test]
fn stdout_stderr_separated_capture() {
    // stderr-line 模式只写 stderr;stdout 必须为空且分开捕获。
    let spec = with_args(child_spec("stderr-line"), "err-payload-816", None);
    let result = run(&spec).expect("stderr-line");
    assert_eq!(result.kind, ExitKind::Success);
    assert_eq!(result.stdout_lossy().unwrap().trim(), "");
    assert_eq!(result.stderr_lossy().unwrap().trim(), "err-payload-816");
}

#[test]
fn big_output_no_deadlock() {
    // 512 KiB:朴素"先 wait 后读"会在管道缓冲(约 64KiB)处死锁;
    // reader 线程并发读取必须全量捕获。
    let spec = with_args(child_spec("stdout-kib"), "512", None);
    let result = run(&spec).expect("stdout-kib 512");
    assert_eq!(
        result.kind,
        ExitKind::Success,
        "{:?}",
        result.stderr_lossy()
    );
    assert_eq!(result.stdout.expect("captured").len(), 512 * 1024);
}

#[test]
fn stdin_pipe_roundtrip() {
    let payload = b"hello-stdin-816\nline-two".to_vec();
    let mut spec = with_args(child_spec("stdin-echo"), "", None);
    spec.stdin = StdioPolicy::Piped;
    spec.stdin_data = Some(payload.clone());
    let result = run(&spec).expect("stdin-echo");
    assert_eq!(result.kind, ExitKind::Success);
    assert_eq!(result.stdout.expect("captured"), payload);
}

#[test]
fn inherit_smoke_success() {
    let mut spec = with_args(child_spec("exit"), "0", None);
    spec.stdin = StdioPolicy::Inherit;
    spec.stdout = StdioPolicy::Inherit;
    spec.stderr = StdioPolicy::Inherit;
    let result = run(&spec).expect("inherit exit 0");
    assert_eq!(result.kind, ExitKind::Success);
    assert!(result.stdout.is_none() && result.stderr.is_none());
}

// ---------------------------------------------------------------------------
// deadline / cancel / 树退出
// ---------------------------------------------------------------------------

#[test]
fn deadline_timeout_kills_and_reaps() {
    let spec = with_args(child_spec("sleep"), "30", None);
    let mut spec = spec;
    spec.deadline = Some(Duration::from_millis(400));
    let result = run(&spec).expect("deadline run");
    match result.kind {
        ExitKind::Timeout { after } => {
            assert!(after >= Duration::from_millis(400), "after={after:?}");
            // cancel 收尸后 run 才返回;30s 睡眠绝不能跑完。
            assert!(
                result.elapsed < Duration::from_secs(5),
                "elapsed={:?}",
                result.elapsed
            );
        }
        other => panic!("expected Timeout, got {other:?}"),
    }
}

#[test]
fn cancel_tree_scope_kills_grandchild() {
    let tmp = TempDir::new("tree");
    let hb = tmp.path().join("hb.txt");
    // 孙进程寿命 30s(靠 cancel 树终止);先观察到它真在跑,再取消——
    // 同时确定性关闭 job assign 与孙进程 spawn 的竞态窗口。
    let mut spec = with_args(child_spec("grandchild"), "30", Some(hb.to_str().unwrap()));
    spec.tree_scope = TreeScope::ProcessTree;
    let mut proc = spawn(&spec).expect("spawn grandchild runner");

    wait_first_tick(&hb, Duration::from_secs(10));
    let m_before = last_tick_millis(&hb).expect("first tick");

    proc.cancel().expect("cancel tree");

    // kill 发出 ≠ 已停:观察 heartbeat 停止推进才判孙进程真死。
    std::thread::sleep(Duration::from_millis(600));
    let m1 = last_tick_millis(&hb).expect("ticks after cancel");
    std::thread::sleep(Duration::from_millis(600));
    let m2 = last_tick_millis(&hb).expect("ticks stable");
    assert_eq!(m1, m2, "grandchild heartbeat must stop after tree cancel");
    assert!(m1 >= m_before);
}

#[test]
fn direct_child_only_cancel_leaves_grandchild_until_own_deadline() {
    // 树语义的反证:DirectChildOnly 只杀直接子进程,孙进程按自身寿命
    // 继续推进并自停(有限 3s,无泄漏)。
    let tmp = TempDir::new("direct");
    let hb = tmp.path().join("hb.txt");
    let mut spec = with_args(child_spec("grandchild"), "3", Some(hb.to_str().unwrap()));
    spec.tree_scope = TreeScope::DirectChildOnly;
    let mut proc = spawn(&spec).expect("spawn");

    wait_first_tick(&hb, Duration::from_secs(10));

    proc.cancel().expect("cancel direct child");

    // 孙进程仍存活:heartbeat 继续推进。
    std::thread::sleep(Duration::from_millis(700));
    let m1 = last_tick_millis(&hb).expect("tick after child cancel");
    std::thread::sleep(Duration::from_millis(500));
    let m2 = last_tick_millis(&hb).expect("tick advancing");
    assert!(
        m2 > m1,
        "grandchild must survive direct-only cancel (m1={m1}, m2={m2})"
    );

    // 自停观察:孙进程 3s 寿命到后 heartbeat 不再推进(有界等待;
    // 400ms 无新 tick ≫ 100ms tick 周期,即判真停)。
    let started = Instant::now();
    let mut last = last_tick_millis(&hb).unwrap_or(0);
    let mut stopped = false;
    while started.elapsed() < Duration::from_secs(8) {
        std::thread::sleep(Duration::from_millis(400));
        let m = last_tick_millis(&hb).unwrap_or(0);
        if m == last {
            stopped = true;
            break;
        }
        last = m;
    }
    assert!(
        stopped,
        "grandchild must self-terminate within its own deadline"
    );
}

// ---------------------------------------------------------------------------
// Windows cmd shim
// ---------------------------------------------------------------------------

#[cfg(windows)]
#[test]
fn windows_cmd_shim_routes_builtin() {
    // cmd /C echo shim-ok(现行 run_command_live 形态)。
    let mut spec = ExecutionSpec::new(["echo", "shim-ok-816"]);
    spec.windows_cmd_shim = true;
    let result = run(&spec).expect("cmd /C echo");
    assert_eq!(
        result.kind,
        ExitKind::Success,
        "{:?}",
        result.stderr_lossy()
    );
    let out = result.stdout_lossy().unwrap();
    assert!(out.contains("shim-ok-816"), "stdout={out:?}");
}

// ---------------------------------------------------------------------------
// F-816-R1 复审反例的永久回归(deadline 覆盖写入/持管道后代/早派生归属/
// writer 失败具名)
// ---------------------------------------------------------------------------

/// F-816-R1-01：对端不读 stdin 时,大 stdin_data 的管道写阻塞不越过
/// deadline——250ms 截止按 Timeout 分类返回,而非等到对端 2s 自停后才以
/// BrokenPipe 冒出。
#[test]
fn deadline_covers_blocked_stdin_write() {
    let mut spec = with_args(child_spec("sleep"), "2", None);
    spec.stdin = StdioPolicy::Piped;
    spec.tree_scope = TreeScope::ProcessTree;
    spec.stdin_data = Some(vec![b'x'; 1024 * 1024]); // 远超管道缓冲
    spec.deadline = Some(Duration::from_millis(250));
    let started = Instant::now();
    let result = run(&spec).expect("run with deadline");
    let elapsed = started.elapsed();
    assert!(
        matches!(result.kind, ExitKind::Timeout { .. }),
        "{:?}",
        result.kind
    );
    assert!(
        elapsed < Duration::from_millis(1200),
        "deadline must bound the blocked write (elapsed={elapsed:?})"
    );
}

/// F-816-R1-02：根派生**继承 stdio** 的持管道后代后立即退出——run 在根
/// 真实退出分类(Success)下及时返回:owned 后代随根退出被终止,管道
/// 关闭使 reader 收到 EOF;不得等后代自停(反例实测 1818ms/Success 谎报)。
#[test]
fn root_exit_terminates_pipe_holding_descendants() {
    let dir = TempDir::new("f02-hold");
    let hb = dir.path().join("hb.log");
    let mut spec = with_args(child_spec("orphan"), "3", Some(hb.to_str().unwrap()));
    spec.tree_scope = TreeScope::ProcessTree; // 持管道后代属 owned 树
    spec.deadline = Some(Duration::from_secs(5)); // 根秒退,不会触超时
    let started = Instant::now();
    let result = run(&spec).expect("run");
    let elapsed = started.elapsed();
    assert_eq!(result.kind, ExitKind::Success, "{:?}", result.kind);
    assert!(
        elapsed < Duration::from_millis(1500),
        "root exit must bound the run (elapsed={elapsed:?})"
    );
    // 持管道后代确已被 owned 树终止:heartbeat 停止推进。
    wait_first_tick(&hb, Duration::from_secs(2));
    let stopped_at = std::fs::metadata(&hb).map(|m| m.len()).unwrap_or(0);
    std::thread::sleep(Duration::from_millis(600));
    let after = std::fs::metadata(&hb).map(|m| m.len()).unwrap_or(0);
    assert_eq!(stopped_at, after, "pipe-holding descendant must be dead");
}

/// F-816-R1-04:spawn 返回前即已存在的后代属于 owned 树——挂起入 Job
/// 机制下,根的任何用户代码(含派生)都在归属建立之后运行,早派生的
/// 后代不可能逃出 Job;cancel 后 heartbeat 停止(确定性,不靠等待时长)。
#[test]
fn early_spawned_descendant_belongs_to_owned_tree() {
    let dir = TempDir::new("f04-early");
    let hb = dir.path().join("hb.log");
    let mut spec = with_args(child_spec("orphan"), "8", Some(hb.to_str().unwrap()));
    spec.tree_scope = TreeScope::ProcessTree; // 早派生后代必须入 owned 树
    let mut proc = spawn(&spec).expect("spawn");
    wait_first_tick(&hb, Duration::from_secs(2)); // 后代已存在
    proc.cancel().expect("cancel owned tree");
    let stopped_at = std::fs::metadata(&hb).map(|m| m.len()).unwrap_or(0);
    std::thread::sleep(Duration::from_millis(600));
    let after = std::fs::metadata(&hb).map(|m| m.len()).unwrap_or(0);
    assert_eq!(stopped_at, after, "early descendant must die with the tree");
}

/// F-816-R1-06(正常路径 writer 面):子进程不读 stdin 即退出,大
/// stdin_data 的写失败具名传播(write stdin),不以 Success/空输出掩盖。
#[test]
fn stdin_writer_failure_is_named() {
    let mut spec = with_args(child_spec("exit"), "0", None);
    spec.stdin = StdioPolicy::Piped;
    spec.stdin_data = Some(vec![b'x'; 1024 * 1024]); // 子进程即退,写必断管
    let err = run(&spec).expect_err("writer must fail on broken pipe");
    match &err {
        ExecutionError::Io { stage, .. } => assert_eq!(*stage, "write stdin"),
        other => panic!("expected named write-stdin failure, got {other:?}"),
    }
}

/// F-816-R5 写端真停（Windows 实机,生产生命周期原语）：根存活 +
/// 非拥有持读者（stdin-holder 后代继承 stdin 且不读）——1MiB 写入在
/// 管道上真实挂起;deadline 到期只终止直接子进程（DirectChildOnly
/// 合同）,后代保留读端使写仍挂起;写端经取消凭证（CancelIoEx）真停
/// （ERROR_OPERATION_ABORTED,而非对端关闭的 BrokenPipe）,后代心跳
/// 继续推进并按自身寿命退出。
///
/// 就绪先于计时（PLAN-1351,D-954-2 根因修复）：`run()` 的 deadline 自
/// API 入口起算并覆盖进程创建,而本场景要求根进程先派生出后代。实测
/// 进程创建延迟成簇尖峰（根 main 入口 p90=116ms,最大 229ms;派生调用
/// 本身亦可超过 250ms）,截止会先于后代存在而到期——场景落空,随后
/// 2s 等不到首心跳。故经公开 `spawn()` 先用真实首心跳确认后代已就绪
/// （计时外）,再对 run() 同一组生产原语计时：`wait_deadline` →
/// `cancel_within` → 取消凭证。1MiB、250ms、<1500ms、DirectChildOnly、
/// 后代 5s 寿命与 6s 自退等待全部保留;run() 组合面的 `ExitKind::Timeout`
/// 分类由 `deadline_covers_blocked_stdin_write` 与下方根因见证继续覆盖。
#[cfg(windows)]
#[test]
fn deadline_covers_blocked_stdin_with_unowned_holder() {
    let dir = TempDir::new("r5-writer");
    let hb = dir.path().join("hb.log");
    let mut spec = with_args(child_spec("stdin-holder"), "5", Some(hb.to_str().unwrap()));
    spec.stdin = StdioPolicy::Piped;
    spec.tree_scope = TreeScope::DirectChildOnly; // 非拥有后代保留(scope 合同)
    let witness = witness_blocked_stdin(&spec, Some(&hb), vec![b'x'; 1024 * 1024]);
    wait_heartbeat_fixture_exit(&hb);
    assert_eq!(witness.end, WriteEnd::Cancelled, "{witness:?}");
    assert_eq!(witness.raw, Some(995), "cancelled write: {witness:?}");
    assert!(
        witness.holder_tick_after_kill,
        "unowned holder must outlive the direct child: {witness:?}"
    );
    assert!(
        witness.elapsed < Duration::from_millis(1500),
        "writer must truly stop via cancel (elapsed={:?})",
        witness.elapsed
    );
}

/// F-816-R5 写端真停（Unix,生产路径）：根存活 + 非拥有持读者——
/// 1MiB stdin_data 超缓冲阻塞写;250ms deadline 后 run 以 Timeout 分类
/// 有界返回,非 owned 后代保留,heartbeat 继续推进。
#[cfg(not(windows))]
#[test]
fn deadline_covers_blocked_stdin_with_unowned_holder() {
    let dir = TempDir::new("r5-writer");
    let hb = dir.path().join("hb.log");
    let mut spec = with_args(child_spec("stdin-holder"), "5", Some(hb.to_str().unwrap()));
    spec.stdin = StdioPolicy::Piped;
    spec.tree_scope = TreeScope::DirectChildOnly; // 非拥有后代保留(scope 合同)
    spec.stdin_data = Some(vec![b'x'; 1024 * 1024]);
    spec.deadline = Some(Duration::from_millis(250));
    let started = Instant::now();
    let result = run(&spec);
    let elapsed = started.elapsed();
    wait_heartbeat_fixture_exit(&hb);
    let result = result.expect("run with deadline");
    assert!(
        matches!(result.kind, ExitKind::Timeout { .. }),
        "{:?}",
        result.kind
    );
    assert!(
        elapsed < Duration::from_millis(1500),
        "writer must truly stop via cancel (elapsed={elapsed:?})"
    );
}

/// D-954-2 根因见证（确定性,生产路径 run）：截止先于非拥有后代存在。
/// 根被派生前的 400ms 延迟挡住,250ms 到期即被终止并收尸——后代永远
/// 不会出现。run 仍以 Timeout 有界返回（分类正确）,但"非拥有持读者
/// 使写挂起"的场景并未发生：写端是被对端关闭解除,而非取消。
#[test]
fn deadline_before_unowned_holder_exists_times_out_without_blocked_write() {
    let dir = TempDir::new("r5-vacuous");
    let hb = dir.path().join("hb.log");
    let mut spec = with_args(child_spec("stdin-holder"), "1", Some(hb.to_str().unwrap()));
    spec.stdin = StdioPolicy::Piped;
    spec.tree_scope = TreeScope::DirectChildOnly;
    spec.stdin_data = Some(vec![b'x'; 1024 * 1024]);
    spec.deadline = Some(Duration::from_millis(250));
    spec.env
        .push(("TE_CHILD_HOLDER_DELAY_MS".into(), "400".into()));
    let started = Instant::now();
    let result = run(&spec).expect("run with deadline");
    let elapsed = started.elapsed();
    assert!(
        matches!(result.kind, ExitKind::Timeout { .. }),
        "{:?}",
        result.kind
    );
    assert!(elapsed < Duration::from_millis(1500), "{elapsed:?}");
    // 根已收尸:没有进程能在稍后派生持读者。
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !hb.exists() && !PathBuf::from(format!("{}.pid", hb.display())).exists(),
        "holder must never exist when the deadline precedes its creation"
    );
}

/// 1MiB 写入在 deadline 到期前后的结束方式。
#[cfg(windows)]
#[derive(Debug, PartialEq, Eq)]
enum WriteEnd {
    /// 挂起写被取消凭证中止（ERROR_OPERATION_ABORTED）。
    Cancelled,
    /// 未经取消即结束：对端读端全部关闭（BrokenPipe/NoData）或写完。
    NotCancelled,
}

#[cfg(windows)]
#[derive(Debug)]
struct BlockedWriteWitness {
    end: WriteEnd,
    /// 自 `wait_deadline` 起到写线程 join 的耗时。
    elapsed: Duration,
    /// 直接子进程被终止后,非拥有后代的心跳仍在推进。
    holder_tick_after_kill: bool,
    /// 写调用的原始 OS 错误码（Ok 为 None）。
    raw: Option<i32>,
}

/// 阻塞写见证（Windows）：对 `spec` 走 run() 超时路径的同一组生产
/// 原语——`spawn` → [`OwnedProcess::wait_deadline`]（250ms）→
/// [`OwnedProcess::cancel_within`]（只终止直接子进程）→ 取消凭证。
/// `holder` 给出心跳文件时,先在计时外等到后代首心跳并确认它不是
/// 直接子进程;写线程的 stop 标志永不置位,故写只可能因取消或对端
/// 关闭而结束。返回见证而不自行断言,供正例与负控共用同一判据。
#[cfg(windows)]
fn witness_blocked_stdin(
    spec: &ExecutionSpec,
    holder: Option<&Path>,
    data: Vec<u8>,
) -> BlockedWriteWitness {
    use auto_tool_execution::{spawn, StoppableWrite};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    assert_eq!(spec.tree_scope, TreeScope::DirectChildOnly);
    let deadline = Duration::from_millis(250);
    // run() 超时路径的收尾宽限同值（库内 TEARDOWN_GRACE 未导出）。
    let cancel_grace = Duration::from_secs(3);

    let mut proc = spawn(spec).expect("spawn");
    if let Some(hb) = holder {
        wait_first_tick(hb, Duration::from_secs(2)); // 后代已存在（计时外）
        let pid: u32 = std::fs::read_to_string(format!("{}.pid", hb.display()))
            .expect("fixture PID published before first tick")
            .parse()
            .expect("fixture PID");
        assert_ne!(pid, proc.id(), "holder must not be the direct child");
    }
    let mut stdin = proc
        .take_stdin()
        .expect("piped stdin with its cancel credential");
    let cancel = stdin
        .cancel_handle()
        .expect("clone stdin cancel credential");
    let stop = Arc::new(AtomicBool::new(false));
    let entered = Arc::new(AtomicBool::new(false));
    let writer = {
        let stop = Arc::clone(&stop);
        let entered = Arc::clone(&entered);
        std::thread::spawn(move || {
            entered.store(true, Ordering::SeqCst);
            stdin.write_stoppable(&data, &stop)
        })
    };
    let enter_by = Instant::now() + Duration::from_secs(2);
    while !entered.load(Ordering::SeqCst) {
        assert!(Instant::now() < enter_by, "writer never entered the write");
        std::thread::sleep(Duration::from_millis(5));
    }

    let started = Instant::now();
    assert!(
        proc.wait_deadline(deadline)
            .expect("wait_deadline")
            .is_none(),
        "direct child must still be alive at the deadline"
    );
    let tick_before = holder.and_then(last_tick_millis);
    proc.cancel_within(cancel_grace)
        .expect("cancel direct child");
    let mut holder_tick_after_kill = false;
    if let (Some(hb), Some(before)) = (holder, tick_before) {
        let tick_by = Instant::now() + Duration::from_secs(2);
        while Instant::now() < tick_by {
            match last_tick_millis(hb) {
                Some(now) if now > before => {
                    holder_tick_after_kill = true;
                    break;
                }
                _ => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    }
    cancel.cancel();
    let result = writer.join().expect("writer thread");
    let elapsed = started.elapsed();
    // 挂起写被取消 = ERROR_OPERATION_ABORTED(995);对端读端全关 =
    // ERROR_BROKEN_PIPE(109)/ERROR_NO_DATA(232);完整写入 = Ok。
    let raw = result.as_ref().err().and_then(|e| e.raw_os_error());
    let end = match raw {
        Some(995) => WriteEnd::Cancelled,
        _ => WriteEnd::NotCancelled,
    };
    BlockedWriteWitness {
        end,
        elapsed,
        holder_tick_after_kill,
        raw,
    }
}

/// D-954-2 负控一：持读者缺席——直接子进程自己持有读端,被终止后读端
/// 全关,写以对端关闭解除。同一判据必须判"未经取消",证明正例的
/// `WriteEnd::Cancelled` 不是任何停止方式都能满足的恒真断言。
#[cfg(windows)]
#[test]
fn blocked_stdin_witness_rejects_missing_unowned_holder() {
    let mut spec = with_args(child_spec("sleep"), "5", None);
    spec.stdin = StdioPolicy::Piped;
    spec.tree_scope = TreeScope::DirectChildOnly;
    let witness = witness_blocked_stdin(&spec, None, vec![b'x'; 1024 * 1024]);
    assert_eq!(
        witness.end,
        WriteEnd::NotCancelled,
        "no unowned holder: {witness:?}"
    );
    assert!(
        matches!(witness.raw, Some(109 | 232)),
        "writer must be released by the closed reader, not by cancellation: {witness:?}"
    );
}

/// D-954-2 负控二：持读者在到期前已自行退出（寿命 0,根仍存活 5s）——
/// 首心跳成立不能替代"到期时仍在"。读端随直接子进程终止而全关,写以
/// 对端关闭解除,且终止后心跳不再推进。
#[cfg(windows)]
#[test]
fn blocked_stdin_witness_rejects_holder_gone_before_deadline() {
    let dir = TempDir::new("r5-gone");
    let hb = dir.path().join("hb.log");
    let mut spec = with_args(child_spec("stdin-holder"), "5", Some(hb.to_str().unwrap()));
    spec.stdin = StdioPolicy::Piped;
    spec.tree_scope = TreeScope::DirectChildOnly;
    spec.env.push(("TE_CHILD_HOLDER_SECS".into(), "0".into()));
    let witness = witness_blocked_stdin(&spec, Some(&hb), vec![b'x'; 1024 * 1024]);
    assert_eq!(
        witness.end,
        WriteEnd::NotCancelled,
        "holder exited before the deadline: {witness:?}"
    );
    assert!(
        matches!(witness.raw, Some(109 | 232)),
        "writer must be released by the closed reader, not by cancellation: {witness:?}"
    );
    assert!(
        !witness.holder_tick_after_kill,
        "exited holder cannot keep ticking: {witness:?}"
    );
}

/// F-816-R9 负控（真实消费入口）：run 的准入失败家族——stdin_data 存在
/// 而 stdin 未管道化 → validate 即具名拒绝（早于任何线程/进程创建）。
/// 创建/复制失败分支的同等出口由准入顺序修复保证（R9 方向②：先准入
/// 后建线程——失败时无 reader/writer 存在,宿主由 OwnedProcess::drop
/// 回收）;R9 admission 回放（分配边界注入）验证线程 4→4。
#[test]
fn run_admission_failure_is_named_and_threadless() {
    let mut spec = with_args(child_spec("sleep"), "2", None);
    spec.stdin = StdioPolicy::Inherit;
    spec.stdin_data = Some(vec![b'x'; 16]);
    spec.stdout = StdioPolicy::Null;
    spec.stderr = StdioPolicy::Null;
    let started = Instant::now();
    let err = run(&spec).expect_err("admission must reject");
    assert!(
        matches!(
            err,
            ExecutionError::InvalidSpec(ref m) if m.contains("stdin_data requires stdin")
        ),
        "{err:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(2));
}

// ---- PLAN-816 T-06：spawn_detached（daemon 分离）与 terminate 原语 ----

/// 分离 spawn 后子进程**不被本端持有**：句柄即弃，心跳子进程在无任何
/// 归属的情况下继续推进（daemon 语义；bounded 自退出 2s）。
#[test]
fn detached_child_outlives_spawn_caller_handle() {
    let scratch = TempDir::new("detach");
    let beat = scratch.path().join("beat.txt");
    let spec = with_args(child_spec("heartbeat"), "2", Some(&beat.to_string_lossy()));
    #[cfg(windows)]
    let mut spec = spec;
    #[cfg(windows)]
    {
        spec.windows_creation_flags = 0x0800_0000; // CREATE_NO_WINDOW（serve 形态）
    }
    let pid = auto_tool_execution::spawn_detached(&spec).expect("detached spawn");
    assert!(pid > 0);
    // 观察窗口：本端已无句柄；心跳推进=子进程自立存活。
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut ticks = 0u32;
    while Instant::now() < deadline {
        if let Ok(content) = std::fs::read_to_string(&beat) {
            ticks = content.lines().filter(|l| !l.is_empty()).count() as u32;
            if ticks >= 3 {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    wait_fixture_exit(pid, Duration::from_secs(4)).expect("detached fixture self-exit");
    assert!(
        ticks >= 3,
        "detached child must keep living (ticks={ticks})"
    );
}

/// 非零 creation flags 在非 Windows 拒绝（InvalidSpec；Windows 本机恒可
/// 配置，负控走 cfg 分支编译面）。
#[cfg(not(windows))]
#[test]
fn creation_flags_are_windows_only() {
    let mut spec = with_args(child_spec("exit"), "0", None);
    spec.windows_creation_flags = 1;
    let err = auto_tool_execution::spawn_detached(&spec).unwrap_err();
    assert!(matches!(err, ExecutionError::InvalidSpec(_)), "{err:?}");
}

/// 终止原语：安装后 OS 真实信号（Windows 控制台 CTRL_C / Unix SIGINT）
/// 投递到子进程组 → 子进程观察到标志干净退出码 42（不是被强杀）。
#[test]
fn terminate_flag_observes_real_os_signal() {
    let mut cmd = std::process::Command::new(TE_CHILD);
    cmd.env(MODE, "terminate-wait");
    cmd.stdin(std::process::Stdio::null());
    cmd.stdout(std::process::Stdio::null());
    cmd.stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
        cmd.creation_flags(CREATE_NEW_PROCESS_GROUP);
    }
    let mut child = cmd.spawn().expect("spawn terminate-wait child");
    // 稍等安装完成（信号早到=子进程未装处理器=默认终止,测试红即线索）。
    std::thread::sleep(Duration::from_millis(300));
    #[cfg(windows)]
    {
        const CTRL_C_EVENT: u32 = 0;
        extern "system" {
            fn GenerateConsoleCtrlEvent(event: u32, pgid: u32) -> i32;
        }
        let sent = unsafe { GenerateConsoleCtrlEvent(CTRL_C_EVENT, child.id()) };
        assert_ne!(sent, 0, "GenerateConsoleCtrlEvent failed");
    }
    #[cfg(unix)]
    {
        extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        let sent = unsafe {
            kill(child.id() as i32, 2 /* SIGINT */)
        };
        assert_eq!(sent, 0, "kill(SIGINT) failed");
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match child.try_wait().expect("try_wait") {
            Some(st) => {
                assert_eq!(st.code(), Some(42), "clean observe-and-exit, not a kill");
                break;
            }
            None => {
                assert!(Instant::now() < deadline, "child did not exit in 5s");
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

/// 终止原语程序化面：request 置位 requested 观察（同一标志;嵌入方路径）。
#[test]
fn terminate_programmatic_request_sets_flag() {
    assert!(!auto_tool_execution::terminate::requested());
    auto_tool_execution::terminate::request();
    assert!(auto_tool_execution::terminate::requested());
}

/// F-816-B-R8-01 永久回归（fd-receiver 握手截止）：无人连接时 receiver
/// 不再无限阻塞在 accept——握手截止（TE_CHILD_HANDSHAKE_SECS=1）到期
/// **自退** exit 4 具名，marker 不存在（未收到写 fd）。
#[cfg(unix)]
#[test]
fn fd_receiver_self_exits_without_peer() {
    let dir = TempDir::new("r801-npeer");
    let socket = dir.path().join("h.sock");
    let marker = dir.path().join("h.marker");
    let mut child = std::process::Command::new(TE_CHILD)
        .env(MODE, "fd-receiver")
        .env(ARG1, socket.to_str().unwrap())
        .env(ARG2, marker.to_str().unwrap())
        .env("TE_CHILD_ARG3", "1")
        .env("TE_CHILD_HANDSHAKE_SECS", "1")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("spawn fd-receiver");
    let ready_by = Instant::now() + Duration::from_secs(2);
    while !socket.exists() && Instant::now() < ready_by {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(socket.exists(), "receiver must bind socket");
    // socket 就绪后无人连接——握手截止自退（非测试 kill）。
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        match child.try_wait().expect("try_wait") {
            Some(st) => {
                assert_eq!(st.code(), Some(4), "handshake-deadline self-exit is named");
                break;
            }
            None => {
                assert!(Instant::now() < deadline, "no-peer receiver must self-exit");
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
    assert!(!marker.exists(), "no write fd was ever received");
}

/// F-816-B-R8-01 永久回归（静默连接）：对端 connect 后不发送任何字节
/// ——recvmsg 同受握手截止约束，到期具名自退 exit 4，marker 不存在。
/// 连接全程保持打开（真实静默语义，非 EOF 竞态）。
#[cfg(unix)]
#[test]
fn fd_receiver_self_exits_on_silent_peer() {
    let dir = TempDir::new("r801-speer");
    let socket = dir.path().join("h.sock");
    let marker = dir.path().join("h.marker");
    let mut child = std::process::Command::new(TE_CHILD)
        .env(MODE, "fd-receiver")
        .env(ARG1, socket.to_str().unwrap())
        .env(ARG2, marker.to_str().unwrap())
        .env("TE_CHILD_ARG3", "1")
        .env("TE_CHILD_HANDSHAKE_SECS", "1")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("spawn fd-receiver");
    let ready_by = Instant::now() + Duration::from_secs(2);
    while !socket.exists() && Instant::now() < ready_by {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(socket.exists(), "receiver must bind socket");
    let peer = std::os::unix::net::UnixStream::connect(&socket).expect("connect silent peer");
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        match child.try_wait().expect("try_wait") {
            Some(st) => {
                assert_eq!(st.code(), Some(4), "handshake-deadline self-exit is named");
                break;
            }
            None => {
                assert!(
                    Instant::now() < deadline,
                    "silent-peer receiver must self-exit"
                );
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
    drop(peer);
    assert!(!marker.exists(), "silent peer sent nothing");
}

/// F-816-B-R9-01 永久回归（signal_group 组内活后代受控送达）：
/// interrupt() 的 SIGINT 必须到达 owned 组内活后代——terminate-wait 后代
/// 的受控 handler 观察到信号并干净退 42（非默认致死、非根独吞）；根同
/// 在组内靠自身 handler 存活传播后代退出码。旧实现（正 PGID）只命中
/// 根：根 handler 吞掉信号、后代收不到，10s 截止退 7——42/7 双态区分
/// 送达与未送达。
#[cfg(unix)]
#[test]
fn interrupt_signal_reaches_group_descendants() {
    let dir = TempDir::new("r901-sigtree");
    let marker = dir.path().join("ready.marker");
    let mut spec = with_args(child_spec("signal-tree"), marker.to_str().unwrap(), None);
    spec.tree_scope = TreeScope::ProcessTree;
    let mut proc = spawn(&spec).expect("spawn signal-tree (owned group)");
    // 双端 handler 安装就绪（根在后代 handler 就绪后才写 marker——
    // 消除安装/送达竞态，无固定睡眠）。
    let ready_by = Instant::now() + Duration::from_secs(10);
    while !marker.exists() && Instant::now() < ready_by {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(marker.exists(), "both handlers must install within 10s");
    proc.interrupt().expect("interrupt owned group");
    // 根退出码=后代退出码：42=组 SIGINT 送达受控 handler；7=未送达
    //（后代 10s 截止自守）——有界等待覆盖两态。
    let deadline = Instant::now() + Duration::from_secs(13);
    loop {
        match proc
            .wait_deadline(Duration::from_millis(200))
            .expect("wait")
        {
            Some(status) => {
                assert_eq!(
                    status.code(),
                    Some(42),
                    "group SIGINT must reach the descendant handler"
                );
                break;
            }
            None => {
                assert!(Instant::now() < deadline, "signal tree did not exit in 13s");
            }
        }
    }
}

#[test]
fn output_adapter_preserves_original_status_and_raw_invalid_utf8() {
    let mut command = std::process::Command::new(TE_CHILD);
    command.env(MODE, "stdout-invalid-utf8");
    let output = auto_tool_execution::run_command_output(command).unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, b"{\"value\":\"\xff\"}");
    let mut command = std::process::Command::new(TE_CHILD);
    command.env(MODE, "exit").env(ARG1, "-1");
    let output = auto_tool_execution::run_command_output(command).unwrap();
    #[cfg(windows)]
    assert_eq!(output.status.code(), Some(-1));
    #[cfg(unix)]
    assert_eq!(output.status.code(), Some(255));
    assert!(!output.status.success());
}

#[cfg(unix)]
#[test]
fn output_adapter_retains_original_unix_signal_status() {
    use std::os::unix::process::ExitStatusExt;
    let mut command = std::process::Command::new("sh");
    command.args(["-c", "ulimit -c 0; kill -ABRT $$"]);
    let output = auto_tool_execution::run_command_output(command).unwrap();
    assert_eq!(output.status.signal(), Some(6));
    assert_eq!(output.status.code(), None);
}

// ---- PLAN-1034 T-02/T-03（IPC-03 设施面）：opt-in 有界捕获入口 run_bounded ----
// 小 cap/短 deadline 仅测试配置；生产默认（70s/3s/4MiB/1MiB）由
// A2X 父 adapter 侧持有（auto-lang-core a2x_exchange）。每例自带计时。

use auto_tool_execution::{run_bounded, run_bounded_cancellable, BoundedError, BoundedPolicy};

/// Cancel only after the real grandchild has emitted a heartbeat. The
/// bounded exchange must terminate and reap its tree and discard output.
#[test]
fn aac_cancel_bounded_exchange_stops_owned_descendant() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let started = Instant::now();
    let stage = TempDir::new("p1051-bounded-cancel");
    let heartbeat = stage.path().join("heartbeat");
    let mut spec = with_args(
        bounded_child("grandchild"),
        "30",
        Some(&heartbeat.to_string_lossy()),
    );
    spec.tree_scope = TreeScope::ProcessTree;
    let cancel = AtomicBool::new(false);
    let policy = small_policy(5_000, 1_000, Some(1 << 16), Some(1 << 16));
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            wait_first_tick(&heartbeat, Duration::from_secs(3));
            cancel.store(true, Ordering::Release);
        });
        run_bounded_cancellable(&spec, &policy, &cancel).expect("clean cancellation")
    });
    assert_eq!(result.kind, ExitKind::Cancelled);
    assert!(result.stdout.is_none() && result.stderr.is_none());
    assert!(result
        .cleanup_elapsed
        .is_some_and(|elapsed| elapsed <= policy.cleanup_deadline));
    let before = last_tick_millis(&heartbeat).expect("descendant ran");
    std::thread::sleep(Duration::from_millis(250));
    assert_eq!(last_tick_millis(&heartbeat), Some(before));
    let next = with_args(bounded_child("exit"), "7", None);
    assert_eq!(
        run_bounded(&next, &policy).unwrap().kind,
        ExitKind::Failure(7)
    );
    drop(stage);
    eprintln!(
        "aac_cancel_bounded_exchange_stops_owned_descendant {:?}",
        started.elapsed()
    );
}

fn bounded_child(mode: &str) -> ExecutionSpec {
    child_spec(mode)
}

fn small_policy(
    exec_ms: u64,
    cleanup_ms: u64,
    stdout_cap: Option<usize>,
    stderr_cap: Option<usize>,
) -> BoundedPolicy {
    BoundedPolicy {
        exec_deadline: Duration::from_millis(exec_ms),
        cleanup_deadline: Duration::from_millis(cleanup_ms),
        stdout_cap,
        stderr_cap,
    }
}

/// 正常路径：stdout 完整收集、无截断、不触发 cap/期限（含 stdin_data
/// 经 owned 写入全量到达并被回读——A2X 父请求送 stdin 的设施面）。
#[test]
fn audit1034_run_bounded_ipc03_normal_exchange_and_stdin_request() {
    let started = Instant::now();
    let mut spec = bounded_child("stdin-echo");
    spec.stdin = StdioPolicy::Piped;
    spec.stdin_data = Some(b"{\"op\":\"daily-emit\"}".to_vec());
    spec.tree_scope = TreeScope::ProcessTree;
    let result = run_bounded(
        &spec,
        &small_policy(5_000, 1_000, Some(4 << 20), Some(1 << 20)),
    )
    .expect("normal bounded exchange");
    assert_eq!(result.kind, ExitKind::Success);
    assert_eq!(
        result.stdout.as_deref(),
        Some(&b"{\"op\":\"daily-emit\"}"[..])
    );
    assert_eq!(result.stderr.as_deref(), Some(&b""[..]));
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
}

/// stdout cap 命中：cap+1 观测、owned 树立即终止、单一收尾期限内完
/// 成清理，绝无截断文本成功。
#[test]
fn audit1034_run_bounded_ipc03_stdout_cap_terminates_tree() {
    let started = Instant::now();
    let spec = with_args(bounded_child("stdout-kib"), "8", Some("30"));
    let err = run_bounded(&spec, &small_policy(5_000, 1_000, Some(128), Some(64)))
        .expect_err("stdout flood must hit the cap");
    match &err {
        BoundedError::StreamCap {
            stream,
            cap,
            observed,
            cleanup,
        } => {
            assert_eq!(*stream, "stdout");
            assert_eq!(*cap, 128);
            assert_eq!(*observed, 129, "observed saturates at cap+1");
            assert!(cleanup.completed, "cleanup residuals: {}", cleanup.detail);
        }
        other => panic!("expected StreamCap, got {other:?}"),
    }
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "cap must fire immediately, not wait for natural exit: {:?}",
        started.elapsed()
    );
}

/// stderr cap 命中（父侧即时强制，独立于 stdout）。
#[test]
fn audit1034_run_bounded_ipc03_stderr_cap_terminates_tree() {
    let spec = with_args(bounded_child("stderr-kib"), "8", Some("30"));
    let err = run_bounded(&spec, &small_policy(5_000, 1_000, Some(4 << 20), Some(64)))
        .expect_err("stderr flood must hit the cap");
    match &err {
        BoundedError::StreamCap {
            stream,
            cap,
            observed,
            cleanup,
        } => {
            assert_eq!(*stream, "stderr");
            assert_eq!(*cap, 64);
            assert_eq!(*observed, 65);
            assert!(cleanup.completed, "cleanup residuals: {}", cleanup.detail);
        }
        other => panic!("expected StreamCap(stderr), got {other:?}"),
    }
}

/// exec 期限命中：owned 树终止并收尸于单一收尾期限内；返回 ExecDeadline
/// 而非悬挂或成功。
#[test]
fn audit1034_run_bounded_ipc03_exec_deadline_terminates_and_reaps() {
    let started = Instant::now();
    let spec = with_args(bounded_child("sleep"), "30", None);
    let err = run_bounded(
        &spec,
        &small_policy(300, 2_000, Some(4 << 20), Some(1 << 20)),
    )
    .expect_err("hanging child must hit the exec deadline");
    match &err {
        BoundedError::ExecDeadline { after, cleanup } => {
            assert!(*after >= Duration::from_millis(280), "{after:?}");
            assert!(cleanup.completed, "cleanup residuals: {}", cleanup.detail);
            assert!(
                cleanup.elapsed <= Duration::from_millis(2_000) + Duration::from_millis(300),
                "single cleanup deadline honored: {:?}",
                cleanup.elapsed
            );
        }
        other => panic!("expected ExecDeadline, got {other:?}"),
    }
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "deadline path must be bounded: {:?}",
        started.elapsed()
    );
}

/// 父退出而孙进程持管道：owned 树终止（Job/组杀）后 EOF 抵达，成功收
/// 集完整输出，不悬挂、不谎报 PipesHeld。
#[test]
fn audit1034_run_bounded_ipc03_grandchild_holding_pipe_is_reaped() {
    let scratch = TempDir::new("p1034-orphan");
    let hb = scratch.path().join("beat.txt");
    let mut spec = with_args(bounded_child("orphan"), "10", Some(&hb.to_string_lossy()));
    spec.tree_scope = TreeScope::ProcessTree;
    let started = Instant::now();
    let result = run_bounded(
        &spec,
        &small_policy(5_000, 2_000, Some(4 << 20), Some(1 << 20)),
    )
    .expect("orphan exchange must complete after tree termination");
    assert_eq!(result.kind, ExitKind::Success);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "descendant-held pipe must not hang the exchange: {:?}",
        started.elapsed()
    );
}

/// 零期限策略拒绝（InvalidSpec 透传，不 spawn）。
#[test]
fn audit1034_run_bounded_ipc03_zero_deadline_policy_rejected() {
    let err = run_bounded(&bounded_child("exit"), &small_policy(0, 0, None, None))
        .expect_err("zero policy must be rejected");
    match err {
        BoundedError::Infra { source, .. } => {
            assert!(
                matches!(source, ExecutionError::InvalidSpec(_)),
                "{source:?}"
            );
        }
        other => panic!("expected Infra(InvalidSpec), got {other:?}"),
    }
}
