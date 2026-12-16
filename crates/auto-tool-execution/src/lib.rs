//! PLAN-816 T-02:统一 owned 子进程执行设施。
//!
//! 一份设施拥有:argv 数组、显式 cwd/env、stdin/stdout/stderr 策略
//! (继承/管道/null)、退出/错误具名分类、deadline(毫秒)、cancel 与
//! owned 收尸、捕获 reader 线程真终止、子进程树退出(Windows Job
//! Object / Unix 进程组)。分散在 `crates/auto/src/main.rs`
//! (run_command_live)、`auto-man/src/pkg.rs`(run_script_live/
//! ChildGuard)、`git.rs`、`http_service.rs`(serve_rust)的启动/等待
//! 语义在 T-03/T-05/T-06 迁移消费本设施,不建第二套并存 runner。
//!
//! 边界(PLAN-816 §5.2,合同基线 §1 冻结):
//! - 只终止本次拥有的进程(树);legacy run 链的 `kill_process_on_port`
//!   端口清场不在此处,亦不得扩散到新工具/fixture 或 `auto service`。
//! - stdout/stderr 捕获无默认截断预算(与语言 sys.exec 的 64KB 截断
//!   合同相反;截断属调用方策略)。
//! - cancel/超时后在子进程被观察停止(收尸)后才返回;kill 发出不算已停。
//! - deadline 覆盖整次执行:写入(stdin)、等待与资源收尾共用同一绝对
//!   截止(F-816-R1-01);根进程退出后仍持管道的 owned 后代先终止、
//!   reader 有界 join 后才返回(F-816-R1-02)。
//! - [`StdioPolicy::Inherit`] + [`TreeScope::ProcessTree`] 在 Unix 下使
//!   子进程脱离终端前台组(Ctrl+C 不再直达),交互式命令保持
//!   [`TreeScope::DirectChildOnly`]。
//! - reader 的读错/panic 与 writer/终止失败具名传播,不以成功码或空
//!   输出掩盖(F-816-R1-06)。

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub mod file_profile;
#[cfg(unix)]
mod unix_pg;
#[cfg(windows)]
mod win_job;
#[cfg(windows)]
mod win_stdin;

/// 每流 stdio 策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StdioPolicy {
    /// 继承调用方 stdio(交互命令;现行 pkg.rs 语义)。
    #[default]
    Inherit,
    /// 管道:stdout/stderr=捕获或调用方读取;stdin=调用方写入
    /// (spawn 后经 [`OwnedProcess::stdin`]/[`OwnedProcess::stdout`] 取)。
    Piped,
    /// 丢弃。
    Null,
}

impl StdioPolicy {
    fn to_stdio(self) -> Stdio {
        match self {
            StdioPolicy::Inherit => Stdio::inherit(),
            StdioPolicy::Piped => Stdio::piped(),
            StdioPolicy::Null => Stdio::null(),
        }
    }
}

/// owned 终止的树范围。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TreeScope {
    /// 仅直接子进程(std `Child::kill` 语义;终端信号行为与现行一致)。
    #[default]
    DirectChildOnly,
    /// owned 树:Windows=Job Object(KILL_ON_JOB_CLOSE +
    /// TerminateJobObject);Unix=子进程新进程组(取消 = killpg)。
    /// 孙进程一并退出。
    ProcessTree,
}

/// 一次执行的完整请求。
#[derive(Clone, Debug, Default)]
pub struct ExecutionSpec {
    /// argv 首元素为程序,其余为参数;零 shell 解释(空 argv 报
    /// [`ExecutionError::InvalidSpec`])。
    pub argv: Vec<OsString>,
    /// 工作目录(None = 继承调用方)。
    pub cwd: Option<PathBuf>,
    /// 在继承环境之上追加/覆盖(显式对;不提供清空基线——需要环境
    /// 隔离的上层自管)。
    pub env: Vec<(OsString, OsString)>,
    /// 从**继承环境**中先行移除的键(在 `env` 追加之前应用)。用于
    /// 上层"每个子进程只获得本次调用的上下文"的隔离合同——宿主
    /// 进程环境里的陈旧同名变量不漏进子进程(PLAN-815 R4-01)。
    pub env_remove: Vec<OsString>,
    pub stdin: StdioPolicy,
    pub stdout: StdioPolicy,
    pub stderr: StdioPolicy,
    /// run() 便捷写入:Some 要求 stdin == Piped(写入并关闭后等待)。
    pub stdin_data: Option<Vec<u8>>,
    /// 运行时限;到期终止 owned 进程(树)并收尸,分类
    /// [`ExitKind::Timeout`]。spawn() 不消费本字段(由调用方用
    /// [`OwnedProcess::wait_deadline`] 自管)。
    pub deadline: Option<Duration>,
    pub tree_scope: TreeScope,
    /// Windows 专属:经 `cmd /C <argv...>` 解析 .cmd/.bat shim
    /// (镜像现行 run_command_live/pkg.rs;参数原样拼接,/C 后引号
    /// 规则归 cmd.exe)。非 Windows 配置 true 报 InvalidSpec。
    pub windows_cmd_shim: bool,
    /// Windows 专属创建标志(仅 [`spawn_detached`] 消费;PLAN-816 T-06
    /// serve 后台自身 spawn 的 CREATE_NO_WINDOW 等 daemon 语义)。
    /// 与 owned `spawn` 互不相干——后者树归属由 Job 挂起启动保证,混入
    /// 调用方标志会破坏该时序。非 Windows 配置非 0 报 InvalidSpec。
    pub windows_creation_flags: u32,
}

impl ExecutionSpec {
    /// 便捷构造:argv 首元素为程序,其余为参数。
    pub fn new<I, S>(argv: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        ExecutionSpec {
            argv: argv.into_iter().map(Into::into).collect(),
            stdin: StdioPolicy::Null,
            stdout: StdioPolicy::Piped,
            stderr: StdioPolicy::Piped,
            ..Default::default()
        }
    }
}

/// 退出分类(具名;Windows 被强杀的进程 code 由终止方给定,故取消/超时
/// 由调用上下文分类,不误读 code)。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExitKind {
    /// 退出码 0。
    Success,
    /// 正常退出非零(cmd /C shim 透传码同此)。
    Failure(i32),
    /// deadline 到期;owned 进程(树)已被终止并收尸,`after` 为触发时
    /// 已运行时长。
    Timeout { after: Duration },
    /// 调用方 cancel;已终止并收尸。
    Cancelled,
    /// 未经本设施终止而以信号退出(Unix;`signal`=-1 表示平台未提供
    /// 信号编号的兜底)。
    Terminated { signal: i32 },
}

impl ExitKind {
    /// 从原始 [`ExitStatus`] 分类(无调用方上下文;取消/超时分类由
    /// `run`/调用方附加)。
    pub fn from_status(status: &ExitStatus) -> ExitKind {
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            if let Some(sig) = status.signal() {
                return ExitKind::Terminated { signal: sig };
            }
        }
        match status.code() {
            Some(0) => ExitKind::Success,
            Some(c) => ExitKind::Failure(c),
            None => ExitKind::Terminated { signal: -1 },
        }
    }
}

/// 一次性执行结果。
#[derive(Clone, Debug)]
pub struct ExecutionResult {
    pub kind: ExitKind,
    /// stdout 捕获(仅 stdout 策略为 Piped 时)。
    pub stdout: Option<Vec<u8>>,
    /// stderr 捕获(仅 stderr 策略为 Piped 时)。
    pub stderr: Option<Vec<u8>>,
    pub elapsed: Duration,
}

impl ExecutionResult {
    pub fn stdout_lossy(&self) -> Option<std::borrow::Cow<'_, str>> {
        self.stdout.as_ref().map(|b| String::from_utf8_lossy(b))
    }

    pub fn stderr_lossy(&self) -> Option<std::borrow::Cow<'_, str>> {
        self.stderr.as_ref().map(|b| String::from_utf8_lossy(b))
    }
}

/// 具名执行错误(派生失败含程序名,便于诊断)。
#[derive(Debug)]
pub enum ExecutionError {
    Spawn {
        program: OsString,
        source: io::Error,
    },
    InvalidSpec(String),
    Io {
        stage: &'static str,
        source: io::Error,
    },
    /// 捕获 reader 以 I/O 错误(而非干净 EOF)结束——捕获内容可能已被
    /// 截断,不以成功码掩盖(F-816-R1-06)。
    ReaderIo {
        stream: &'static str,
        source: io::Error,
    },
    /// 捕获 reader 线程 panic(join 失败),同上不掩盖。
    ReaderPanicked {
        stream: &'static str,
    },
    /// 根进程已退出且 owned 树已终止,但管道写端仍被**非本次拥有**的
    /// 进程持有:reader 在宽限内收不到 EOF,按具名失败返回而非无限
    /// 等待/谎报成功(F-816-R1-02)。捕获内容不可信,已丢弃。
    PipesHeld {
        after: Duration,
    },
}

impl std::fmt::Display for ExecutionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExecutionError::Spawn { program, source } => write!(
                f,
                "spawn failed for `{}`: {}",
                program.to_string_lossy(),
                source
            ),
            ExecutionError::InvalidSpec(reason) => write!(f, "invalid execution spec: {reason}"),
            ExecutionError::Io { stage, source } => write!(f, "{stage}: {source}"),
            ExecutionError::ReaderIo { stream, source } => write!(
                f,
                "capture reader for {stream} ended with an I/O error (output may be \
                 truncated): {source}"
            ),
            ExecutionError::ReaderPanicked { stream } => write!(
                f,
                "capture reader for {stream} panicked; output may be truncated"
            ),
            ExecutionError::PipesHeld { after } => write!(
                f,
                "output pipes still held by processes outside this execution after \
                 {after:?}; captured output was dropped"
            ),
        }
    }
}

impl std::error::Error for ExecutionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ExecutionError::Spawn { source, .. }
            | ExecutionError::Io { source, .. }
            | ExecutionError::ReaderIo { source, .. } => Some(source),
            ExecutionError::InvalidSpec(_)
            | ExecutionError::ReaderPanicked { .. }
            | ExecutionError::PipesHeld { .. } => None,
        }
    }
}

fn validate(spec: &ExecutionSpec) -> Result<(), ExecutionError> {
    if spec.argv.is_empty() {
        return Err(ExecutionError::InvalidSpec("argv must not be empty".into()));
    }
    if spec.stdin_data.is_some() && spec.stdin != StdioPolicy::Piped {
        return Err(ExecutionError::InvalidSpec(
            "stdin_data requires stdin: Piped".into(),
        ));
    }
    #[cfg(not(windows))]
    if spec.windows_cmd_shim {
        return Err(ExecutionError::InvalidSpec(
            "windows_cmd_shim is Windows-only".into(),
        ));
    }
    #[cfg(not(windows))]
    if spec.windows_creation_flags != 0 {
        return Err(ExecutionError::InvalidSpec(
            "windows_creation_flags is Windows-only".into(),
        ));
    }
    Ok(())
}

fn build_command(spec: &ExecutionSpec) -> Command {
    let mut cmd;
    #[cfg(windows)]
    if spec.windows_cmd_shim {
        cmd = Command::new("cmd");
        cmd.arg("/C");
        cmd.args(&spec.argv);
    } else {
        cmd = Command::new(&spec.argv[0]);
        cmd.args(&spec.argv[1..]);
    }
    #[cfg(not(windows))]
    {
        cmd = Command::new(&spec.argv[0]);
        cmd.args(&spec.argv[1..]);
    }
    if let Some(cwd) = &spec.cwd {
        cmd.current_dir(cwd);
    }
    for key in &spec.env_remove {
        cmd.env_remove(key);
    }
    for (k, v) in &spec.env {
        cmd.env(k, v);
    }
    cmd.stdin(spec.stdin.to_stdio());
    cmd.stdout(spec.stdout.to_stdio());
    cmd.stderr(spec.stderr.to_stdio());
    cmd
}

/// 启动一个 owned 长运行进程。管道句柄经 [`OwnedProcess`] 的
/// stdin/stdout/stderr 访问;寿命(deadline/cancel)由调用方用
/// [`OwnedProcess::wait_deadline`]/[`OwnedProcess::cancel`] 自管。
pub fn spawn(spec: &ExecutionSpec) -> Result<OwnedProcess, ExecutionError> {
    validate(spec)?;
    spawn_prepared(spec, build_command(spec))
}

fn spawn_prepared(spec: &ExecutionSpec, mut cmd: Command) -> Result<OwnedProcess, ExecutionError> {
    #[cfg(unix)]
    if spec.tree_scope == TreeScope::ProcessTree {
        use std::os::unix::process::CommandExt;
        // Both spec and prepared-Command callers use the same owned group.
        unsafe {
            cmd.pre_exec(unix_pg::child_setpgid);
        }
    }
    #[cfg(windows)]
    if spec.tree_scope == TreeScope::ProcessTree {
        // 挂起启动(F-816-R1-04):任何用户代码——包括派生后代——只在
        // Job 归属建立并恢复主线程之后运行,后代不可能逃出 owned Job。
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(win_job::suspended_creation_flags());
    }
    let child = cmd.spawn().map_err(|source| ExecutionError::Spawn {
        program: spec.argv[0].clone(),
        source,
    })?;
    let mut proc = OwnedProcess {
        child,
        #[cfg(windows)]
        job: None,
        tree_scope: spec.tree_scope,
        reaped: false,
    };
    if spec.tree_scope == TreeScope::ProcessTree {
        #[cfg(windows)]
        {
            match win_job::assign_suspended_and_resume(&proc.child) {
                Ok(job) => proc.job = Some(job),
                Err(source) => {
                    // 根仍处挂起/未恢复状态,不可能已有后代;终止+收尸即
                    // 完成全部清理。
                    let _ = proc.child.kill();
                    let _ = proc.child.wait();
                    return Err(ExecutionError::Io {
                        stage: "assign job object",
                        source,
                    });
                }
            }
        }
    }
    #[cfg(unix)]
    if spec.stdin == StdioPolicy::Piped {
        use std::os::unix::io::AsRawFd;
        if let Some(stdin) = proc.child.stdin.as_ref() {
            unix_pg::set_nonblocking(stdin.as_raw_fd());
        }
    }
    Ok(proc)
}

/// 长运行循环的终止原语（PLAN-816 T-06：`auto watch`/`auto service` 的
/// Ctrl+C 干净退出——设施提供 cancel 原语,契约基线 §3 watch 行）。
///
/// `install` 安装 OS 处理器（Windows 控制台 ctrl 事件 / Unix SIGINT+
/// SIGTERM）把"操作员终止"落到一个进程级标志；主循环在自身唤醒粒度内
/// 观察该标志并干净退出（watcher/owned 子进程随常规 Drop/收尾回收）。
/// 处理器返回"已处理"（Windows TRUE / Unix 不重设默认）——进程不再被
/// 默认终止,退出责任在本循环。`request` 为同一标志的程序化置位（嵌入
/// 方/测试）。注意:与进程内其它 ctrl 处理器（如 VM serve_async 的
/// tokio ctrl_c）互斥使用——后注册者先收到且短路先注册者,需要既有
/// 优雅关闭的入口（如 `service -s vm`）**不得**安装本原语。
pub mod terminate {
    use std::sync::atomic::{AtomicBool, Ordering};

    static FLAG: AtomicBool = AtomicBool::new(false);
    static INSTALLED: AtomicBool = AtomicBool::new(false);

    /// 安装终止处理器（幂等；返回是否已生效——重复安装或 OS 拒绝都返回
    /// 当前安装态）。
    pub fn install() -> bool {
        if INSTALLED.load(Ordering::Acquire) {
            return true;
        }
        let ok = imp::install();
        INSTALLED.store(ok, Ordering::Release);
        ok
    }

    /// 是否收到过终止请求（OS 信号或程序化 `request`；置位后保持）。
    pub fn requested() -> bool {
        FLAG.load(Ordering::Acquire)
    }

    /// 程序化置位同一标志（嵌入方/测试；不发送 OS 信号）。
    pub fn request() {
        FLAG.store(true, Ordering::Release)
    }

    #[cfg(windows)]
    mod imp {
        use super::Ordering;
        const CTRL_C_EVENT: u32 = 0;
        const CTRL_BREAK_EVENT: u32 = 1;
        const CTRL_CLOSE_EVENT: u32 = 2;
        const CTRL_LOGOFF_EVENT: u32 = 5;
        const CTRL_SHUTDOWN_EVENT: u32 = 6;
        type HandlerFn = extern "system" fn(u32) -> i32;
        extern "system" {
            fn SetConsoleCtrlHandler(handler: Option<HandlerFn>, add: i32) -> i32;
        }
        extern "system" fn on_ctrl(kind: u32) -> i32 {
            if matches!(
                kind,
                CTRL_C_EVENT
                    | CTRL_BREAK_EVENT
                    | CTRL_CLOSE_EVENT
                    | CTRL_LOGOFF_EVENT
                    | CTRL_SHUTDOWN_EVENT
            ) {
                super::FLAG.store(true, Ordering::Release);
                return 1; // TRUE=已处理:退出责任在主循环
            }
            0
        }
        pub fn install() -> bool {
            // SAFETY: handler 为静态 fn;进程生命周期内不注销。经
            // CREATE_NEW_PROCESS_GROUP 创建的进程默认禁用 Ctrl+C——
            // 先以 (NULL, FALSE) 重启用,再挂自定义处理器。
            unsafe {
                SetConsoleCtrlHandler(None, 0);
                SetConsoleCtrlHandler(Some(on_ctrl), 1) != 0
            }
        }
    }

    #[cfg(unix)]
    mod imp {
        use super::Ordering;
        const SIGINT: i32 = 2;
        const SIGTERM: i32 = 15;
        const SIG_ERR: usize = usize::MAX;
        extern "C" {
            fn signal(signum: i32, handler: usize) -> usize;
        }
        extern "C" fn on_signal(_kind: i32) {
            // async-signal-safe:仅原子置位。
            super::FLAG.store(true, Ordering::Release);
        }
        pub fn install() -> bool {
            // SAFETY: handler 为静态 fn;不恢复默认处置。经显式 fn
            // 指针类型中转再做整数转换（fn item 直转触发编译告警）。
            let handler: extern "C" fn(i32) = on_signal;
            unsafe {
                signal(SIGINT, handler as usize) != SIG_ERR
                    && signal(SIGTERM, handler as usize) != SIG_ERR
            }
        }
    }
}

/// 分离(daemon)spawn:启动后**不持有任何归属**——返回 pid,调用方不
/// kill、不收尸,子进程生命周期自立(镜像现行 `auto serve` 后台自身
/// spawn 契约,PLAN-816 T-06;Job/进程组语义不适用,tree_scope 保持
/// DirectChildOnly)。Windows 经 `windows_creation_flags` 透传创建标志
/// (如 CREATE_NO_WINDOW=0x0800_0000)。stdio 按策略设置;Piped 的管道
/// 端在本函数结束时关闭(子进程读到 EOF/写端破裂由其自行处理——daemon
/// 场景应使用 Inherit/Null)。
pub fn spawn_detached(spec: &ExecutionSpec) -> Result<u32, ExecutionError> {
    validate(spec)?;
    let mut cmd = build_command(spec);
    #[cfg(windows)]
    if spec.windows_creation_flags != 0 {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(spec.windows_creation_flags);
    }
    let child = cmd.spawn().map_err(|source| ExecutionError::Spawn {
        program: spec.argv[0].clone(),
        source,
    })?;
    let pid = child.id();
    drop(child); // std Child drop 不终止不收尸——分离语义即此
    Ok(pid)
}

/// reader 结束方式（具名；干净 EOF、I/O 错误与设施主动停止分开——
/// F-816-R1-06/R2-06）。
#[derive(Debug)]
enum ReaderEnd {
    Eof,
    Io(io::Error),
    /// 设施主动停止（stop 标志）：管道写端仍被非拥有方持有时收尾自有
    /// reader 的手段；捕获字节截至停止点，语义由调用方语境决定。
    Stopped,
    /// PLAN-1034 T-02：capped reader 观测到超限（cap+1 事实）——缓冲最多
    /// 保留 cap 字节，观测计数饱和记录；首个溢出通知调度侧立即终止
    /// owned 树（见 [`run_bounded`]），绝无"截断文本当成功"。
    CapExceeded,
}

/// 捕获流的产出：字节 + 结束方式。线程 panic 时通道断开、无消息。
struct Capture {
    bytes: Vec<u8>,
    end: ReaderEnd,
}

/// 轮询切片：stop/owned_closed 的最大生效延迟（公开供客户端复用同一
/// 停止性节奏）。
pub const PIPE_POLL_SLICE: Duration = Duration::from_millis(50);

/// 我方 stdin 写端（平台包装，F-816-R5 写端真停）：
/// - Windows：std 管道端 + 取消句柄——`CancelIoEx` 按文件对象取消
///   挂起的同步写（阻塞写 ~10ms 解除，实测）；
/// - Unix：std 管道端 + `O_NONBLOCK` + poll 轮询（分片间 stop 生效）。
pub struct StdinPipe {
    inner: ChildStdin,
    #[cfg(windows)]
    cancel: win_stdin::CancelHandle,
}

/// `take_stdin` 的具名失败（F-816-R8：凭证创建失败不再静默降级）。
#[derive(Debug)]
pub enum StdinTakeError {
    /// spec 未管道化 stdin。
    Missing,
    /// 取消凭证创建失败（Windows DuplicateHandle;具名 io 错误）。
    Credential(io::Error),
}

impl std::fmt::Display for StdinTakeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StdinTakeError::Missing => write!(f, "stdin pipe missing (not piped by spec)"),
            StdinTakeError::Credential(source) => {
                write!(f, "create stdin cancel credential failed: {source}")
            }
        }
    }
}

impl std::error::Error for StdinTakeError {}

/// Unix 取消凭证占位（`cancel_handle` 的平台中立签名;恒为 None）。
#[cfg(not(windows))]
pub struct CancelCredentialStub;

impl StdinPipe {
    /// 取消写线程挂起的同步写（Windows；Unix 无操作——轮询本身可停）。
    pub fn cancel_blocked_write(&self) {
        #[cfg(windows)]
        self.cancel.cancel();
    }

    /// 取消凭证副本（F-816-R8：复制失败**具名返回**——调用方须在启动
    /// writer 前拒绝并清理，不得静默降级停止能力）。
    #[cfg(windows)]
    pub fn cancel_handle(&self) -> io::Result<win_stdin::CancelHandle> {
        Self::map_credential_clone(self.cancel.try_clone())
    }

    #[cfg(not(windows))]
    pub fn cancel_handle(&self) -> io::Result<CancelCredential> {
        Ok(CancelCredential)
    }

    /// 复制失败的统一映射（负控测试的公共边界）。
    #[cfg(windows)]
    fn map_credential_clone(
        r: io::Result<win_stdin::CancelHandle>,
    ) -> io::Result<win_stdin::CancelHandle> {
        r.map_err(|source| {
            io::Error::new(
                source.kind(),
                format!("clone stdin cancel credential failed: {source}"),
            )
        })
    }
}

#[cfg(windows)]
mod pipe_wait {
    use std::ffi::c_void;
    use std::io;
    use std::os::windows::io::AsRawHandle;

    extern "system" {
        fn PeekNamedPipe(
            hNamedPipe: *mut c_void,
            lpBuffer: *mut c_void,
            nBufferSize: u32,
            lpBytesRead: *mut u32,
            lpTotalBytesAvail: *mut u32,
            lpBytesLeftThisMessage: *mut u32,
        ) -> i32;
    }

    /// 读端就绪 = 管道内已有数据(PeekNamedPipe,零阻塞)。同步匿名管道
    /// 句柄对 WaitForSingleObject 恒 signaled,不可用作读就绪(F-816-R2-06
    /// 实测),EOF 判定改由 `owned_closed` 标志承担(owned 写端全关)。
    pub(super) fn read_ready(handle: *mut c_void) -> io::Result<bool> {
        let mut avail: u32 = 0;
        let ok = unsafe {
            PeekNamedPipe(
                handle,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                &mut avail,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(avail > 0)
        }
    }

    pub(super) fn as_handle<T: AsRawHandle>(t: &T) -> *mut c_void {
        t.as_raw_handle()
    }
}

#[cfg(unix)]
mod pipe_wait {
    use std::os::unix::io::AsRawFd;
    use std::time::Duration;

    #[repr(C)]
    struct PollFd {
        fd: i32,
        events: i16,
        revents: i16,
    }

    extern "C" {
        fn poll(fds: *mut PollFd, nfds: u64, timeout: i32) -> i32;
    }

    const POLLIN: i16 = 0x001;
    const POLLOUT: i16 = 0x004;

    pub(super) fn fd_ready(fd: i32, events: i16, timeout: Duration) -> bool {
        let mut fds = PollFd {
            fd,
            events,
            revents: 0,
        };
        let ms = timeout.as_millis().min(i32::MAX as u128) as i32;
        unsafe { poll(&mut fds, 1, ms) > 0 }
    }

    pub(super) fn as_fd<T: AsRawFd>(t: &T) -> i32 {
        t.as_raw_fd()
    }
}

/// 管道端"就绪"轮询(F-816-R2-06):使自有 reader/writer 线程**可被设施
/// 停止**——每个切片检查 stop/owned_closed 标志,收尾路径确认真停后才
/// 返回(完成通知不等于资源停止,也不带活线程返回)。
pub trait PipePoll {
    /// 读端:管道内已有数据(读不会长期阻塞);写端:可尝试写入。
    /// `false` = 空闲,调用方检查停止/EOF 标志后继续轮询。
    fn poll_ready(&self, slice: Duration) -> bool;
}

#[cfg(windows)]
impl<T: std::os::windows::io::AsRawHandle> PipePoll for T {
    fn poll_ready(&self, slice: Duration) -> bool {
        // 读端:peek 有数据才就绪(EOF 由 owned_closed 判定);写端:
        // 同步句柄无就绪查询,恒"可尝试"(阻塞写由 owned 终止解除;
        // 非拥有方持读端的极端情形由 stop_and_join 具名 PipesHeld)。
        match pipe_wait::read_ready(pipe_wait::as_handle(self)) {
            Ok(true) => true,
            Ok(false) => {
                if !slice.is_zero() {
                    std::thread::sleep(slice.min(Duration::from_millis(10)));
                }
                false
            }
            Err(_) => true,
        }
    }
}

#[cfg(unix)]
impl PipePoll for std::process::ChildStdout {
    fn poll_ready(&self, slice: Duration) -> bool {
        pipe_wait::fd_ready(pipe_wait::as_fd(self), 0x001, slice)
    }
}

#[cfg(unix)]
impl PipePoll for std::process::ChildStderr {
    fn poll_ready(&self, slice: Duration) -> bool {
        pipe_wait::fd_ready(pipe_wait::as_fd(self), 0x001, slice)
    }
}

#[cfg(unix)]
impl PipePoll for std::process::ChildStdin {
    fn poll_ready(&self, slice: Duration) -> bool {
        pipe_wait::fd_ready(pipe_wait::as_fd(self), 0x004, slice)
    }
}

#[cfg(unix)]
impl PipePoll for std::io::PipeReader {
    fn poll_ready(&self, slice: Duration) -> bool {
        pipe_wait::fd_ready(pipe_wait::as_fd(self), 0x001, slice)
    }
}

#[cfg(unix)]
impl PipePoll for std::io::PipeWriter {
    fn poll_ready(&self, slice: Duration) -> bool {
        pipe_wait::fd_ready(pipe_wait::as_fd(self), 0x004, slice)
    }
}

/// stop 排空的结构化结束状态（F-816-R5-01：排空不得把流失败抹成正常
/// 停止——EOF/读错按真实终态映射；PLAN-1034：capped 排空的溢出同列）。
#[derive(Debug)]
enum DrainEnd {
    /// 管道空（无更多已到达数据）——真正的"被停止"。
    Empty,
    /// 排空中观察到干净 EOF。
    Eof,
    /// 排空中读错（具名 I/O 失败）。
    Io(io::Error),
    /// PLAN-1034 T-02：排空路径扩容前核帽命中（capped reader 专用）。
    CapExceeded,
}

/// 排空当前已可读的内容（F-816-R3-01：stop/收尾语义=先排空再退出；
/// R5-01：结束状态结构化返回）。有界：管道空即止；DRAIN_CAP 防御仍
/// 活跃的写入方无限供数（stop 仅在 owned 树终止后的收尾语境使用）。
/// PLAN-1034 T-02：带可选 cap——扩容前核帽，溢出即 CapExceeded（缓冲
/// 保 cap 字节、计数饱和 cap+1），read 与 stop-drain 两条路径同一门。
fn drain_readable<R: io::Read + PipePoll>(
    r: &mut R,
    bytes: &mut Vec<u8>,
    chunk: &mut [u8],
    cap: Option<usize>,
    overflow: &AtomicUsize,
) -> DrainEnd {
    let drain_until = Instant::now() + DRAIN_CAP;
    while Instant::now() < drain_until {
        if !r.poll_ready(Duration::from_millis(0)) {
            return DrainEnd::Empty;
        }
        match r.read(chunk) {
            Ok(0) => return DrainEnd::Eof,
            Ok(n) => {
                if let Some(cap) = cap {
                    if cap_before_extend(bytes, &chunk[..n], cap, overflow) {
                        return DrainEnd::CapExceeded;
                    }
                } else {
                    bytes.extend_from_slice(&chunk[..n]);
                }
            }
            Err(e) => return DrainEnd::Io(e),
        }
    }
    DrainEnd::Empty
}

/// 排空上限（防御性;owned 树已终止时数据有限,远用不满）。
const DRAIN_CAP: Duration = Duration::from_millis(500);

/// PLAN-1034 T-02：capped 排空/追加的扩容前核帽——返回 true 表示已记
/// 溢出（调用方以 `CapExceeded` 终止），缓冲最多保留 cap 字节，观测
/// 计数饱和在 cap+1（保"超 1 字节即事实"，不保完整字数）。
fn cap_before_extend(
    bytes: &mut Vec<u8>,
    incoming: &[u8],
    cap: usize,
    overflow: &AtomicUsize,
) -> bool {
    if bytes.len() + incoming.len() <= cap {
        bytes.extend_from_slice(incoming);
        return false;
    }
    let keep = cap.saturating_sub(bytes.len());
    bytes.extend_from_slice(&incoming[..keep]);
    let observed = (bytes.len() + incoming.len()).min(cap + 1);
    overflow.store(observed, Ordering::Release);
    true
}

/// 一条捕获 reader 线程的控制器。
///
/// 两个停止性标志（F-816-R2-06）：
/// - `stop`：设施收尾（超时/取消/关闭）——线程以 `Stopped` 结束，
///   字节截至停止点；
/// - `owned_closed`：owned 写端已全部关闭——Windows 同步管道无 EOF
///   轮询，peek 零数据 + 本标志即判 `Eof`（Unix 由 poll 的 HUP 覆盖，
///   标志仅作加速）。
struct CaptureWorker {
    stream: &'static str,
    stop: Arc<AtomicBool>,
    owned_closed: Arc<AtomicBool>,
    done: Receiver<Capture>,
    join: Option<JoinHandle<()>>,
}

impl CaptureWorker {
    fn spawn<R>(stream: &'static str, r: R) -> Self
    where
        R: io::Read + PipePoll + Send + 'static,
    {
        Self::spawn_inner::<R>(stream, r, None, Arc::new(AtomicUsize::new(0)))
    }

    /// PLAN-1034 T-02：opt-in capped reader——读取与 stop-drain 两条路径
    /// 均在扩容前核 cap；返回共享溢出计数（0=未溢出，否则观测字节饱和
    /// cap+1），调度侧轮询首个溢出即终止 owned 树。
    fn spawn_capped<R>(stream: &'static str, r: R, cap: Option<usize>) -> (Self, Arc<AtomicUsize>)
    where
        R: io::Read + PipePoll + Send + 'static,
    {
        let overflow = Arc::new(AtomicUsize::new(0));
        (
            Self::spawn_inner::<R>(stream, r, cap, Arc::clone(&overflow)),
            overflow,
        )
    }

    fn spawn_inner<R>(
        stream: &'static str,
        r: R,
        cap: Option<usize>,
        overflow: Arc<AtomicUsize>,
    ) -> Self
    where
        R: io::Read + PipePoll + Send + 'static,
    {
        let (tx, done) = std::sync::mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let owned_closed = Arc::new(AtomicBool::new(false));
        let (flag, closed) = (Arc::clone(&stop), Arc::clone(&owned_closed));
        let ovf = Arc::clone(&overflow);
        let join = std::thread::spawn(move || {
            let mut r = r;
            let mut bytes = Vec::new();
            let mut end = ReaderEnd::Eof;
            let mut chunk = [0u8; 16 * 1024];
            loop {
                if flag.load(Ordering::Relaxed) {
                    // F-816-R3-01: stop 不丢弃已到达数据——先排空可读
                    // 内容;R5-01:排空的结束状态按真实终态映射,不把
                    // EOF/读错抹成 Stopped。PLAN-1034:排空同样核 cap。
                    end = match drain_readable(&mut r, &mut bytes, &mut chunk, cap, &ovf) {
                        DrainEnd::Empty => ReaderEnd::Stopped,
                        DrainEnd::Eof => ReaderEnd::Eof,
                        DrainEnd::Io(source) => ReaderEnd::Io(source),
                        DrainEnd::CapExceeded => ReaderEnd::CapExceeded,
                    };
                    break;
                }
                if !r.poll_ready(PIPE_POLL_SLICE) {
                    // The earlier empty peek may predate the final write.
                    // Only a NEW empty peek after observing owned closure can
                    // establish EOF; otherwise continue the normal read path.
                    if closed.load(Ordering::Relaxed) && !r.poll_ready(Duration::ZERO) {
                        break;
                    }
                    continue;
                }
                match r.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(n) => {
                        if let Some(cap) = cap {
                            if cap_before_extend(&mut bytes, &chunk[..n], cap, &overflow) {
                                end = ReaderEnd::CapExceeded;
                                break;
                            }
                        } else {
                            bytes.extend_from_slice(&chunk[..n]);
                        }
                    }
                    Err(e)
                        if e.kind() == io::ErrorKind::WouldBlock
                            || e.kind() == io::ErrorKind::Interrupted =>
                    {
                        continue
                    }
                    Err(e) => {
                        end = ReaderEnd::Io(e);
                        break;
                    }
                }
            }
            let _ = tx.send(Capture { bytes, end });
        });
        Self {
            stream,
            stop,
            owned_closed,
            done,
            join: Some(join),
        }
    }

    /// 请求停止（不等待）。
    fn request_stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// join 句柄是否已被取走（wait/stop_and_join 已收场）——收尾侧
    /// 据此跳过已收集线程，避免二次 recv 的 Disconnected 误报。
    fn join_is_taken(&self) -> bool {
        self.join.is_none()
    }

    /// 标记 owned 写端已全部关闭（EOF 判定依据之一）。
    fn mark_owned_closed(&self) {
        self.owned_closed.store(true, Ordering::Relaxed);
    }

    /// 等待自然完成（EOF/Io/panic），不请求停止；None = 宽限内未完成
    ///（如管道被非拥有方持有）。`Some(Err(()))` = 线程 panic。
    /// PLAN-1034：取 `&mut` 并在 Some 结局收割 join——消息被本方法消费
    /// 后线程已收场，后续收尾侧凭 `join_is_taken` 跳过，杜绝二次 recv
    /// 的 Disconnected 误报 panicked（镜像 WriterWorker::wait）。
    fn wait(&mut self, grace: Duration) -> Option<Result<Capture, ()>> {
        match self.done.recv_timeout(grace) {
            Ok(cap) => {
                let joined = self.join.take().map(|h| h.join());
                match joined {
                    Some(Ok(())) => Some(Ok(cap)),
                    _ => Some(Err(())),
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                let _ = self.join.take().map(|h| h.join());
                Some(Err(()))
            }
            Err(RecvTimeoutError::Timeout) => None,
        }
    }

    /// 请求停止并等待线程**真停**。join 只在收到完成消息（或确认断开）
    /// 后进行——对一个仍阻塞在读里的线程 join 会永久悬挂；宽限内未停
    /// 即 [`ExecutionError::PipesHeld`]（具名而不谎报、不悬挂）。
    fn stop_and_join(&mut self, grace: Duration) -> Result<Capture, ExecutionError> {
        self.request_stop();
        let outcome = self.done.recv_timeout(grace);
        if !matches!(outcome, Err(RecvTimeoutError::Timeout)) {
            let _ = self.join.take().map(|h| h.join());
        }
        match outcome {
            Ok(cap) => Ok(cap),
            Err(RecvTimeoutError::Disconnected) => Err(ExecutionError::ReaderPanicked {
                stream: self.stream,
            }),
            Err(RecvTimeoutError::Timeout) => Err(ExecutionError::PipesHeld { after: grace }),
        }
    }
}

/// 正常路径的捕获收集：EOF 才算成功；I/O 错误/panic 具名传播；宽限内
/// 无 EOF（管道被**非本次拥有**的进程持有）→ 先停止并 join 自有线程
/// 再返回 [`ExecutionError::PipesHeld`]——不带活线程返回（R2-06）。
fn finish_capture(
    worker: &mut Option<CaptureWorker>,
    grace: Duration,
) -> Result<Option<Vec<u8>>, ExecutionError> {
    let Some(w) = worker else {
        return Ok(None);
    };
    match w.wait(grace) {
        Some(Ok(cap)) => match cap.end {
            ReaderEnd::Eof => Ok(Some(cap.bytes)),
            ReaderEnd::Io(source) => Err(ExecutionError::ReaderIo {
                stream: w.stream,
                source,
            }),
            ReaderEnd::Stopped => Err(ExecutionError::PipesHeld { after: grace }),
            // capped reader 只经 run_bounded 收集；走未封顶收尾路径即 API
            // 误用（不可达于现调用图，具名而非吞错）。
            ReaderEnd::CapExceeded => Err(ExecutionError::InvalidSpec(
                "cap-exceeded capture handed to the uncapped finish path".into(),
            )),
        },
        Some(Err(())) => {
            w.stop_and_join(TEARDOWN_GRACE)?;
            Err(ExecutionError::ReaderPanicked { stream: w.stream })
        }
        None => {
            w.stop_and_join(TEARDOWN_GRACE)?;
            Err(ExecutionError::PipesHeld { after: grace })
        }
    }
}

/// stdin 写入结果（具名）：全部写完、写错或被设施停止（部分写入）。
#[derive(Debug)]
struct WriterOutcome {
    /// 已写字节(部分写记录;诊断/debug 断言用)。
    #[allow(dead_code)]
    written: usize,
    end: WriterEnd,
}

#[derive(Debug)]
enum WriterEnd {
    Done,
    Io(io::Error),
    Stopped,
}

/// 可停止的写端（F-816-R5）：`Ok(0)` = stop 取消（部分写语义）；
/// `Err` = 真实写失败（含断管）。Windows 由自建重叠管道实现（stop →
/// `CancelIoEx` 内核保证取消）；Unix 由 `O_NONBLOCK` + poll 实现。
pub trait StoppableWrite: Send {
    fn write_stoppable(&mut self, buf: &[u8], stop: &Arc<AtomicBool>) -> io::Result<usize>;
}

#[cfg(windows)]
impl StoppableWrite for StdinPipe {
    fn write_stoppable(&mut self, buf: &[u8], stop: &Arc<AtomicBool>) -> io::Result<usize> {
        // F-816-R6 三序闭合：①stop 先到且写未入内核——入口即拒（写
        // 永不进入内核,Ok(0)=停止语义）;②写已挂起——停止侧 CancelIoEx
        // 取消（实测 ~10ms,写以错误解除,由 Worker 归类 Stopped）;
        // ③写已完成——正常字节。入口检查与停止侧"先置标志后取消"
        // 的顺序配合:标志先于取消可见,未观察到标志的入核写必已被
        // 随后的取消覆盖（取消按文件对象,晚于其发出的入核写皆可中止）。
        if stop.load(Ordering::SeqCst) {
            return Ok(0);
        }
        use std::io::Write;
        self.inner.write(buf)
    }
}

#[cfg(unix)]
impl StoppableWrite for StdinPipe {
    fn write_stoppable(&mut self, buf: &[u8], stop: &Arc<AtomicBool>) -> io::Result<usize> {
        use std::io::Write;
        use std::os::unix::io::AsRawFd;
        loop {
            if stop.load(Ordering::Relaxed) {
                return Ok(0);
            }
            if !crate::pipe_wait::fd_ready(self.inner.as_raw_fd(), 0x004, PIPE_POLL_SLICE) {
                continue;
            }
            match self.inner.write(buf) {
                Ok(0) => return Ok(0),
                Ok(n) => return Ok(n),
                Err(e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        || e.kind() == io::ErrorKind::Interrupted =>
                {
                    continue
                }
                Err(e) => return Err(e),
            }
        }
    }
}

#[cfg(unix)]
impl StoppableWrite for std::process::ChildStdin {
    fn write_stoppable(&mut self, buf: &[u8], stop: &Arc<AtomicBool>) -> io::Result<usize> {
        use std::io::Write;
        use std::os::unix::io::AsRawFd;
        loop {
            if stop.load(Ordering::Relaxed) {
                return Ok(0);
            }
            if !crate::pipe_wait::fd_ready(self.as_raw_fd(), 0x004, PIPE_POLL_SLICE) {
                continue;
            }
            match self.write(buf) {
                Ok(0) => return Ok(0),
                Ok(n) => return Ok(n),
                Err(e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        || e.kind() == io::ErrorKind::Interrupted =>
                {
                    continue
                }
                Err(e) => return Err(e),
            }
        }
    }
}

/// stdin 写入线程控制器：分块写入 + 就绪轮询，可被设施停止（对端不读
/// 且管道写端读侧被非拥有方持有时，deadline 收尾不悬挂，F-816-R1/R2）。
/// Windows 同步写端无就绪查询：阻塞分片写由 owned 终止解除；非拥有方
/// 持读端的极端情形由 stop_and_join 具名 PipesHeld（不谎报、不悬挂）。
struct WriterWorker {
    stop: Arc<AtomicBool>,
    done: Receiver<()>,
    join: Option<JoinHandle<WriterOutcome>>,
    /// 共享取消槽（Windows）：写线程正常完成时置空（EOF 不被副本
    /// 延迟,实测）;停止侧取出后本地保留并每切片重发取消（R7 窗口
    /// 闭合）。Unix=非阻塞轮询自停,无此状态（R7-01：平台隔离）。
    #[cfg(windows)]
    cancel: Option<CancelSlot>,
}

/// 平台中立取消槽（F-816-R6-01：Windows 类型不得泄漏至 Unix 编译）。
#[cfg(windows)]
pub type CancelSlot = Arc<Mutex<Option<win_stdin::CancelHandle>>>;
#[cfg(not(windows))]
pub type CancelSlot = Arc<Mutex<Option<CancelCredentialStub>>>;

/// 平台中立取消凭证（Windows=CancelHandle 副本;Unix=无操作哨兵）——
/// 客户端停止侧持有并重发取消。
#[cfg(windows)]
pub use win_stdin::CancelHandle as CancelCredential;
#[cfg(not(windows))]
#[derive(Clone)]
pub struct CancelCredential;

#[cfg(not(windows))]
impl CancelCredential {
    pub fn cancel(&self) -> bool {
        false
    }
}

/// 单次阻塞写的分片上限：写阻塞窗口受此约束（对端 draining 时每个
/// 分片很快完成）。
const WRITE_CHUNK: usize = 16 * 1024;

impl WriterWorker {
    fn spawn_with<W>(stdin: W, data: Vec<u8>, cancel_slot: Option<CancelSlot>) -> Self
    where
        W: StoppableWrite + Send + 'static,
    {
        // Unix 下 cancel_slot 仅是签名占位（无取消状态,防未用告警）。
        #[cfg(not(windows))]
        let _ = cancel_slot;
        let (tx, done) = std::sync::mpsc::channel::<()>();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        #[cfg(windows)]
        let shared_cancel = cancel_slot.clone();
        let join = std::thread::spawn(move || {
            let mut stdin = stdin;
            let mut written = 0usize;
            let mut end = WriterEnd::Done;
            loop {
                if written == data.len() {
                    break;
                }
                if flag.load(Ordering::Relaxed) {
                    end = WriterEnd::Stopped;
                    break;
                }
                let upper = (written + WRITE_CHUNK).min(data.len());
                match stdin.write_stoppable(&data[written..upper], &flag) {
                    Ok(0) => {
                        // 停止取消（CancelIoEx/入口拒写）或写零:停止语境
                        // 为 Stopped(部分写);否则写零按 I/O 失败具名。
                        end = if flag.load(Ordering::Relaxed) {
                            WriterEnd::Stopped
                        } else {
                            WriterEnd::Io(io::Error::from(io::ErrorKind::WriteZero))
                        };
                        break;
                    }
                    Ok(n) => written += n,
                    Err(e)
                        if e.kind() == io::ErrorKind::WouldBlock
                            || e.kind() == io::ErrorKind::Interrupted =>
                    {
                        continue
                    }
                    // stop 语境（取消句柄中止/对端关读端）的写失败=
                    // 拆除语义:Stopped(部分写);非 stop 的失败具名 Io。
                    Err(e) => {
                        end = if flag.load(Ordering::Relaxed) {
                            WriterEnd::Stopped
                        } else {
                            WriterEnd::Io(e)
                        };
                        break;
                    }
                }
            }
            // drop(stdin) 关闭管道，子进程 stdin 见 EOF;随后关闭共享
            // 取消凭证（EOF 不被副本延迟——R5 cancel-then-close 实测）。
            drop(stdin);
            #[cfg(windows)]
            if let Some(shared) = &shared_cancel {
                if let Ok(mut slot) = shared.lock() {
                    *slot = None; // drop 关闭
                }
            }
            // done 只承担"完成通知"（每次完成恰一条,可被外部等待方
            // 消费）;outcome 经 JoinHandle 返回——wait/stop_and_join
            // 以 is_finished+join 判定真停与取回,不消费通知。
            let _ = tx.send(());
            WriterOutcome { written, end }
        });
        Self {
            stop,
            done,
            join: Some(join),
            #[cfg(windows)]
            cancel: cancel_slot,
        }
    }

    fn request_stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// join 句柄是否已被取走（wait/stop_and_join 已收场）。
    fn join_is_taken(&self) -> bool {
        self.join.is_none()
    }

    /// 等待自然完成（不停止）：通知驱动,经 join 收割取回 outcome。
    fn wait(&mut self, grace: Duration) -> Option<Result<WriterOutcome, ()>> {
        match self.done.recv_timeout(grace) {
            Ok(()) => match self.join.take().map(|h| h.join()) {
                Some(Ok(outcome)) => Some(Ok(outcome)),
                _ => Some(Err(())),
            },
            Err(RecvTimeoutError::Disconnected) => Some(Err(())),
            Err(RecvTimeoutError::Timeout) => None,
        }
    }

    /// 请求停止并等待线程**真停**（F-816-R6 三序闭合：①stop 先到——
    /// 写侧入口检查即拒,写永不入核;②写已挂起——CancelIoEx 按文件
    /// 对象取消（cancel-then-close 实测仍中止）;③写已完成——正常
    /// 字节）。以 `is_finished` 轮询判定线程结束（join 收割）,不消费
    /// done 通知;宽限内未停即 [`ExecutionError::PipesHeld`]。
    fn stop_and_join(&mut self, grace: Duration) -> Result<WriterOutcome, ExecutionError> {
        // F-816-R7 窗口闭合：入口检查与同步写之间仍可漏取消——凭证从槽中
        // 取出（槽置 None）后**保留在停止侧本地并每轮询切片重发取消**,
        // 直到观察到线程结束（join 收割）才关闭。任意时刻进入内核的写都
        // 会被随后的重发取消中止;线程已死后的关闭不影响 EOF（写者不存在）。
        self.request_stop();
        #[cfg(windows)]
        let mut retained: Option<win_stdin::CancelHandle> = None;
        #[cfg(windows)]
        if let Some(shared) = &self.cancel {
            if let Ok(mut slot) = shared.lock() {
                retained = slot.take();
            }
        }
        let deadline = Instant::now() + grace;
        while self.join.as_ref().is_some_and(|h| !h.is_finished()) {
            if Instant::now() >= deadline {
                return Err(ExecutionError::PipesHeld { after: grace });
            }
            #[cfg(windows)]
            if let Some(h) = &retained {
                h.cancel();
            }
            std::thread::sleep(
                PIPE_POLL_SLICE.min(deadline.saturating_duration_since(Instant::now())),
            );
        }
        match self.join.take().map(|h| h.join()) {
            Some(Ok(outcome)) => Ok(outcome),
            Some(Err(_)) => Err(ExecutionError::ReaderPanicked {
                stream: "stdin writer",
            }),
            None => Err(ExecutionError::ReaderPanicked {
                stream: "stdin writer",
            }),
        }
    }
}

/// 正常路径的 writer 收集：全部写完才算成功；写错具名传播；宽限内
/// 未完成 → 停止+join 后 [`ExecutionError::PipesHeld`]。
fn finish_writer(worker: &mut Option<WriterWorker>, grace: Duration) -> Result<(), ExecutionError> {
    let Some(w) = worker else {
        return Ok(());
    };
    match w.wait(grace) {
        Some(Ok(out)) => match out.end {
            WriterEnd::Done => Ok(()),
            WriterEnd::Io(source) => Err(ExecutionError::Io {
                stage: "write stdin",
                source,
            }),
            WriterEnd::Stopped => Err(ExecutionError::PipesHeld { after: grace }),
        },
        Some(Err(())) => {
            w.stop_and_join(TEARDOWN_GRACE)?;
            Err(ExecutionError::ReaderPanicked {
                stream: "stdin writer",
            })
        }
        None => {
            w.stop_and_join(TEARDOWN_GRACE)?;
            Err(ExecutionError::PipesHeld { after: grace })
        }
    }
}

/// 错误返回前的统一收尾（F-816-R3-02）：先停止自有 reader/writer（有界
/// join，结果不覆盖原始错误），再让调用方传播原错误——任何返回路径都
/// 不带活的自有线程。
fn finish_early(
    err: ExecutionError,
    stdout_w: &mut Option<CaptureWorker>,
    stderr_w: &mut Option<CaptureWorker>,
    writer_w: &mut Option<WriterWorker>,
) -> ExecutionError {
    // 逐个停止并确认真停；任一线程未能停（PipesHeld）即以该失败返回
    //（R5：清理失败具名传播——"带着活线程返回"事实优先于原始错误；
    // 其余清理结果不覆盖原错误）。
    for w in [stdout_w, stderr_w] {
        if let Some(w) = w.as_mut() {
            w.request_stop();
            w.mark_owned_closed();
            if let Err(e @ ExecutionError::PipesHeld { .. }) = w.stop_and_join(TEARDOWN_GRACE) {
                return e;
            }
        }
    }
    if let Some(w) = writer_w.as_mut() {
        w.request_stop();
        if let Err(e @ ExecutionError::PipesHeld { .. }) = w.stop_and_join(TEARDOWN_GRACE) {
            return e;
        }
    }
    err
}

/// 拆分超时路径的捕获结果：I/O 结束具名传播（不被 Timeout 吞掉，
/// F-816-R2-06），其余结束保留字节。
fn take_capture_bytes(
    stream: &'static str,
    cap: Option<Capture>,
) -> Result<Option<Vec<u8>>, ExecutionError> {
    match cap {
        None => Ok(None),
        Some(Capture {
            bytes: _,
            end: ReaderEnd::Io(source),
        }) => Err(ExecutionError::ReaderIo { stream, source }),
        Some(Capture { bytes, end: _ }) => Ok(Some(bytes)),
    }
}

/// 无显式 deadline 时，根退出后等待管道收尾的默认宽限;超时即具名
/// [`ExecutionError::PipesHeld`]——不无限等待(F-816-R1-02)。
const POST_EXIT_COLLECT_GRACE: Duration = Duration::from_secs(10);

/// 停止自有 reader/writer 后等待其真停的宽限(stop 生效延迟 ≤ 轮询切片,
/// 正常远小于本值)。
const TEARDOWN_GRACE: Duration = Duration::from_secs(3);

/// 有界取消：两次终止 + 有界收尸（R5：终止失败时不得无界 wait——
/// `OwnedProcess::cancel` 内的 `wait` 无界）。失败即返回具名错误。
fn bounded_cancel(proc: &mut OwnedProcess, grace: Duration) -> Result<(), io::Error> {
    proc.cancel_within(grace).map(|_| ())
}

/// 一次性执行到终态(含可选 deadline)。deadline 覆盖**整次**执行:
/// stdin 写入、根等待与资源收尾共用同一绝对截止(F-816-R1-01)。
/// 根退出后、reader 收尾前,仍持管道的 owned 后代先被终止
/// (F-816-R1-02);**任何返回路径都不带活的自有线程**:超时/关闭先请求
/// 停止、终止 owned 树、join 确认真停;reader 读错/panic、writer 写错与
/// 终止失败在正常/超时/关闭各路径具名传播(F-816-R1-06/R2-06);
/// `elapsed` 取实际返回时刻(F-816-R2-06)。
pub fn run(spec: &ExecutionSpec) -> Result<ExecutionResult, ExecutionError> {
    run_prepared(spec, None).map(|(result, _)| result)
}

/// Capture an existing Command through the same owned execution lifecycle.
/// argv, cwd and its complete environment policy (including env_clear) stay
/// on the original Command. This output-style entry uses null stdin and
/// captured stdout/stderr; ProcessTree uses the facility's owned creation
/// flags, not caller-supplied Windows flags. No implicit deadline is added.
pub fn run_command_capture(
    command: Command,
    tree_scope: TreeScope,
    deadline: Option<Duration>,
) -> Result<ExecutionResult, ExecutionError> {
    capture_command(command, tree_scope, deadline).map(|(result, _)| result)
}

/// Output-style compiler adapter over the same owned lifecycle. Preserves the
/// original Command environment/argv/cwd and raw ExitStatus, including Unix
/// signal/core bits and Windows high-bit codes. Uses null stdin, captured raw
/// bytes, ProcessTree and no added deadline. Cleanup failures remain errors.
pub fn run_command_output(command: Command) -> io::Result<std::process::Output> {
    let (result, status) =
        capture_command(command, TreeScope::ProcessTree, None).map_err(output_io_error)?;
    Ok(std::process::Output {
        status: status.ok_or_else(|| io::Error::other("missing original process exit status"))?,
        stdout: result
            .stdout
            .ok_or_else(|| io::Error::other("missing owned stdout capture"))?,
        stderr: result
            .stderr
            .ok_or_else(|| io::Error::other("missing owned stderr capture"))?,
    })
}

fn output_io_error(error: ExecutionError) -> io::Error {
    match error {
        ExecutionError::Spawn { source, .. }
        | ExecutionError::Io { source, .. }
        | ExecutionError::ReaderIo { source, .. } => source,
        other => io::Error::other(other.to_string()),
    }
}

// ---- PLAN-1034 T-02：opt-in 有界捕获入口（同 run_prepared/CaptureWorker
// 生命周期，非既有 run/run_command_capture 合同的改动）----

/// PLAN-1034 §5 r4 DEC-IPC-LIMIT 的显式 opt-in 有界执行策略。与既有
/// 入口互不相干：`run`/`run_command_capture`/`run_command_output` 保持
/// 无默认截断合同；本策略仅由显式传入的调用方（A2X 三父 adapter）
/// 生效。
#[derive(Clone, Debug)]
pub struct BoundedPolicy {
    /// owned 交换的绝对期限（入口起）：stdin 写入/关闭、根等待与双流
    /// 收集共用；成功（含收尾收集）必须全部落在其中。
    pub exec_deadline: Duration,
    /// 终止触发后的**单一**收尾期限（触发时刻起）：两轮 kill/reap、
    /// reader/writer 真停与 guard 兜底共用同一剩余量，不每路另加。
    pub cleanup_deadline: Duration,
    /// stdout 字节上限（收集过程中扩容前核帽；cap+1 事实立即终止
    /// owned 树并 `BoundedError::StreamCap`）。None = 不封顶。
    pub stdout_cap: Option<usize>,
    /// stderr 字节上限（同 stdout，父侧即时强制）。
    pub stderr_cap: Option<usize>,
}

/// 终止触发后的单一收尾期限内的清理事实（不写"保证全收敛"）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanupReport {
    /// 全部 owned 等待（reap + 三个线程真停）都在期限内完成。
    pub completed: bool,
    /// 具名残留：未确认 reap 的 PID、未真停的线程（可为空串）。
    pub detail: String,
    pub elapsed: Duration,
}

/// PLAN-1034 opt-in 有界执行的具名失败。cap/超时先保原失败因，清理
/// 结果随行携带；IO/reader panic/writer/kill/reap 失败均为独立 Infra，
/// 不被进程 exit 0 覆盖。
#[derive(Debug)]
pub enum BoundedError {
    /// 每流 cap 命中（cap+1 已观测）：owned 树已终止，绝无截断文本
    /// 成功；`observed` 饱和在 cap+1。
    StreamCap {
        stream: &'static str,
        cap: usize,
        observed: usize,
        cleanup: CleanupReport,
    },
    /// exec 期限命中（根仍在运行）：owned 树已按单一收尾期限终止。
    ExecDeadline {
        after: Duration,
        cleanup: CleanupReport,
    },
    /// 基础设施失败（spawn/io/reader/writer/panic/pipes-held 透传）。
    Infra {
        source: ExecutionError,
        cleanup: Option<CleanupReport>,
    },
}

impl std::fmt::Display for BoundedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BoundedError::StreamCap {
                stream,
                cap,
                observed,
                cleanup,
            } => write!(
                f,
                "{stream} exceeded its {cap}-byte cap (observed {observed}); \
                 owned tree terminated; cleanup completed={} {}",
                cleanup.completed, cleanup.detail
            ),
            BoundedError::ExecDeadline { after, cleanup } => write!(
                f,
                "exec deadline exceeded after {after:?}; owned tree terminated; \
                 cleanup completed={} {}",
                cleanup.completed, cleanup.detail
            ),
            BoundedError::Infra { source, cleanup } => match cleanup {
                Some(c) => write!(
                    f,
                    "bounded execution infra failure: {source}; cleanup: {c:?}"
                ),
                None => write!(f, "bounded execution infra failure: {source}"),
            },
        }
    }
}

impl std::error::Error for BoundedError {}

/// opt-in 有界执行的结果（成功路径：EOF 完整收集、无截断）。
#[derive(Clone, Debug)]
pub struct BoundedResult {
    pub kind: ExitKind,
    pub stdout: Option<Vec<u8>>,
    pub stderr: Option<Vec<u8>>,
    /// exec 阶段（入口到含收集的返回）耗时。
    pub elapsed: Duration,
    /// 终止触发后的单一收尾期限耗时（成功路径为 None 或终态收集若触
    /// 发了期限则 Some——见 §5"成功必须含清理在 exec 期限内"）。
    pub cleanup_elapsed: Option<Duration>,
}

fn bounded_infra(source: ExecutionError) -> BoundedError {
    BoundedError::Infra {
        source,
        cleanup: None,
    }
}

/// 两轮终止+收尸，但全部等待取**同一绝对截止**的剩余量（PLAN-1034
/// §5：单一 cleanup deadline，不每轮各得全额宽限）。失败具名返回。
fn cancel_within_absolute(proc: &mut OwnedProcess, at: Instant) -> Result<(), io::Error> {
    let first = proc.terminate();
    if first.is_ok() {
        let remaining = at.saturating_duration_since(Instant::now());
        if let Ok(Some(_)) = proc.wait_deadline(remaining) {
            return Ok(());
        }
    }
    proc.terminate()?;
    let remaining = at.saturating_duration_since(Instant::now());
    match proc.wait_deadline(remaining)? {
        Some(_) => Ok(()),
        None => Err(io::Error::other(
            "process did not exit within two terminations under the single cleanup deadline",
        )),
    }
}

/// 终止触发后的统一收尾：先停自有 reader/writer（标志生效于轮询切片），
/// 再两轮 kill/reap（根已确认收尸时跳过 reap），随后三线程逐一确认真
/// 停——所有等待共享 `at` 的剩余量；任一失败具名记入 report（不覆盖、
/// 不重写、不谎报收敛）。
fn bounded_cleanup(
    proc: &mut OwnedProcess,
    stdout_w: &mut Option<CaptureWorker>,
    stderr_w: &mut Option<CaptureWorker>,
    writer_w: &mut Option<WriterWorker>,
    cleanup_deadline: Duration,
) -> CleanupReport {
    let t0 = Instant::now();
    let at = t0 + cleanup_deadline;
    let mut residuals: Vec<String> = Vec::new();
    if let Some(w) = stdout_w.as_mut() {
        w.request_stop();
        w.mark_owned_closed();
    }
    if let Some(w) = stderr_w.as_mut() {
        w.request_stop();
        w.mark_owned_closed();
    }
    if let Some(w) = writer_w.as_mut() {
        w.request_stop();
    }
    if !proc.reaped {
        if let Err(e) = cancel_within_absolute(proc, at) {
            residuals.push(format!("reap unconfirmed: pid {} ({e})", proc.id()));
        }
    }
    for w in [stdout_w, stderr_w] {
        if let Some(w) = w.as_mut() {
            // PLAN-1034 修复：wait() 已消费消息并 join 的线程（正常收尾
            // 路径）不重复 stop_and_join——二次 recv 只会得到 Disconnected，
            // 把已干净收场的线程误报成 panicked。
            if w.join_is_taken() {
                continue;
            }
            let remaining = at.saturating_duration_since(Instant::now());
            match w.stop_and_join(remaining) {
                Ok(_) => {}
                Err(e) => residuals.push(format!("{} reader: {e}", w.stream)),
            }
        }
    }
    if let Some(w) = writer_w.as_mut() {
        if w.join_is_taken() {
            return CleanupReport {
                completed: residuals.is_empty(),
                detail: residuals.join("; "),
                elapsed: t0.elapsed(),
            };
        }
        let remaining = at.saturating_duration_since(Instant::now());
        if let Err(e) = w.stop_and_join(remaining) {
            residuals.push(format!("stdin writer: {e}"));
        }
    }
    CleanupReport {
        completed: residuals.is_empty(),
        detail: residuals.join("; "),
        elapsed: t0.elapsed(),
    }
}

/// PLAN-1034 T-02：显式 opt-in 的有界捕获执行——同一 owned 生命周期
/// （Windows Job / Unix 进程组、cancel/reap、pipe-poll reader/writer）
/// 之上叠加 per-stream cap 与双期限：
///
/// * 首个 cap 溢出（cap+1 事实）→ 立即终止 owned 树 + 单一收尾期限 →
///   [`BoundedError::StreamCap`]（不等自然退出，不以截断文本成功）；
/// * exec 期限命中 → 终止 + 单一收尾期限 → [`BoundedError::ExecDeadline`]；
/// * 成功必须含清理在 exec 期限内完成（正常路径的收尾收集共享 exec
///   剩余量；超限只准清理并具名失败）；
/// * reader/writer 的 IO/panic 与 kill/reap 失败独立 [`BoundedError::Infra`]，
///   不被 exit 0 覆盖。
///
/// 既有入口的合同不因本函数存在而改变；默认无 cap 的调用方继续用 `run`。
pub fn run_bounded(
    spec: &ExecutionSpec,
    policy: &BoundedPolicy,
) -> Result<BoundedResult, BoundedError> {
    run_bounded_inner(spec, policy, None)
}

/// Run the same contained exchange with caller-owned cancellation. Successful
/// cancellation discards captured data and reports a reaped process tree.
pub fn run_bounded_cancellable(
    spec: &ExecutionSpec,
    policy: &BoundedPolicy,
    cancel: &AtomicBool,
) -> Result<BoundedResult, BoundedError> {
    run_bounded_inner(spec, policy, Some(cancel))
}

fn cancelled_result(elapsed: Duration, cleanup_elapsed: Duration) -> BoundedResult {
    BoundedResult {
        kind: ExitKind::Cancelled,
        stdout: None,
        stderr: None,
        elapsed,
        cleanup_elapsed: Some(cleanup_elapsed),
    }
}

fn run_bounded_inner(
    spec: &ExecutionSpec,
    policy: &BoundedPolicy,
    cancel: Option<&AtomicBool>,
) -> Result<BoundedResult, BoundedError> {
    if policy.exec_deadline.is_zero() || policy.cleanup_deadline.is_zero() {
        return Err(bounded_infra(ExecutionError::InvalidSpec(
            "bounded policy deadlines must be nonzero".into(),
        )));
    }
    validate(spec).map_err(bounded_infra)?;
    let start = Instant::now();
    let cancelled = || cancel.is_some_and(|flag| flag.load(Ordering::Acquire));
    if cancelled() {
        return Ok(cancelled_result(start.elapsed(), Duration::ZERO));
    }
    let exec_at = start + policy.exec_deadline;
    let mut proc = spawn(spec).map_err(bounded_infra)?;

    // 与 run_prepared 相同的写端准入：失败时无自有线程需收尾。
    let mut stdin_admitted: Option<(StdinPipe, Option<CancelSlot>)> = None;
    if spec.stdin_data.is_some() {
        let stdin = proc.take_stdin().map_err(|e| {
            bounded_infra(match e {
                StdinTakeError::Missing => ExecutionError::InvalidSpec("stdin pipe missing".into()),
                StdinTakeError::Credential(source) => ExecutionError::Io {
                    stage: "create stdin cancel credential",
                    source,
                },
            })
        })?;
        #[cfg(windows)]
        let slot = stdin
            .cancel_handle()
            .map(|h| Some(Arc::new(Mutex::new(Some(h)))) as Option<CancelSlot>)
            .map_err(|source| {
                bounded_infra(ExecutionError::Io {
                    stage: "clone stdin cancel credential",
                    source,
                })
            })?;
        #[cfg(not(windows))]
        let slot: Option<CancelSlot> = stdin.cancel_handle().map(|_| None).map_err(|source| {
            bounded_infra(ExecutionError::Io {
                stage: "clone stdin cancel credential",
                source,
            })
        })?;
        stdin_admitted = Some((stdin, slot));
    }

    let no_overflow = Arc::new(AtomicUsize::new(0));
    let (mut stdout_w, stdout_overflow) = match proc.take_stdout() {
        Some(r) => {
            let (w, o) = CaptureWorker::spawn_capped("stdout", r, policy.stdout_cap);
            (Some(w), o)
        }
        None => (None, Arc::clone(&no_overflow)),
    };
    let (mut stderr_w, stderr_overflow) = match proc.take_stderr() {
        Some(r) => {
            let (w, o) = CaptureWorker::spawn_capped("stderr", r, policy.stderr_cap);
            (Some(w), o)
        }
        None => (None, Arc::clone(&no_overflow)),
    };
    let mut writer_w = stdin_admitted.map(|(stdin, slot)| {
        let data = spec.stdin_data.clone().unwrap_or_default();
        WriterWorker::spawn_with(stdin, data, slot)
    });

    // 等待循环：切片轮询，首个 cap 溢出即时触发终止；exec 期限到期转
    // 清理路径。IO 失败先清理（exec 剩余量内）再具名返回。
    let mut timed_out = false;
    let mut cap_hit: Option<(&'static str, usize, usize)> = None;
    let status = loop {
        if cancelled() {
            let cleanup = bounded_cleanup(
                &mut proc,
                &mut stdout_w,
                &mut stderr_w,
                &mut writer_w,
                policy.cleanup_deadline,
            );
            if !cleanup.completed {
                return Err(BoundedError::Infra {
                    source: ExecutionError::Io {
                        stage: "cancel owned exchange",
                        source: io::Error::other("cancellation left unconfirmed resources"),
                    },
                    cleanup: Some(cleanup),
                });
            }
            return Ok(cancelled_result(start.elapsed(), cleanup.elapsed));
        }
        let remaining = exec_at.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            timed_out = true;
            break None;
        }
        match proc.wait_deadline(remaining.min(PIPE_POLL_SLICE)) {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                // 切片耗在 wait 轮询上；先查 cap 再继续（首个溢出即出循环）。
                for (stream, overflow, cap) in [
                    ("stdout", &stdout_overflow, policy.stdout_cap),
                    ("stderr", &stderr_overflow, policy.stderr_cap),
                ] {
                    if let Some(cap) = cap {
                        let observed = overflow.load(Ordering::Acquire);
                        if observed != 0 {
                            cap_hit = Some((stream, cap, observed));
                            break;
                        }
                    }
                }
                if cap_hit.is_some() {
                    break None;
                }
            }
            Err(source) => {
                let err = ExecutionError::Io {
                    stage: "wait",
                    source,
                };
                let cleanup = bounded_cleanup(
                    &mut proc,
                    &mut stdout_w,
                    &mut stderr_w,
                    &mut writer_w,
                    policy.cleanup_deadline,
                );
                return Err(BoundedError::Infra {
                    source: err,
                    cleanup: Some(cleanup),
                });
            }
        }
    };

    if let Some((stream, cap, observed)) = cap_hit {
        let cleanup = bounded_cleanup(
            &mut proc,
            &mut stdout_w,
            &mut stderr_w,
            &mut writer_w,
            policy.cleanup_deadline,
        );
        return Err(BoundedError::StreamCap {
            stream,
            cap,
            observed,
            cleanup,
        });
    }
    if timed_out {
        let after = start.elapsed();
        let cleanup = bounded_cleanup(
            &mut proc,
            &mut stdout_w,
            &mut stderr_w,
            &mut writer_w,
            policy.cleanup_deadline,
        );
        return Err(BoundedError::ExecDeadline { after, cleanup });
    }

    // 根已退出：终止仍持管道的 owned 后代（同 run_prepared）；随后全部
    // 收尾共享 exec 剩余量——成功含清理在 exec 期限内。
    let Some(status) = status else {
        return Err(bounded_infra(ExecutionError::InvalidSpec(
            "bounded scheduler lost the root status".into(),
        )));
    };
    proc.reaped = true;
    if proc.tree_scope == TreeScope::ProcessTree {
        if let Err(source) = proc.terminate() {
            let err = ExecutionError::Io {
                stage: "terminate after root exit",
                source,
            };
            let cleanup = bounded_cleanup(
                &mut proc,
                &mut stdout_w,
                &mut stderr_w,
                &mut writer_w,
                policy.cleanup_deadline,
            );
            return Err(BoundedError::Infra {
                source: err,
                cleanup: Some(cleanup),
            });
        }
    }
    if let Some(w) = &stdout_w {
        w.mark_owned_closed();
    }
    if let Some(w) = &stderr_w {
        w.mark_owned_closed();
    }
    let grace = exec_at.saturating_duration_since(Instant::now());
    let mut late_cap: Option<(&'static str, usize, usize)> = None;
    let mut infra: Option<ExecutionError> = None;
    // 每流三态：Some(Ok(bytes)) 完成 / Some(Err) 具名失败 / None 宽限内
    // 未完成（ PipesHeld 语境，下方统一停收尾）。
    let stdout: Option<Option<Vec<u8>>> = match stdout_w.as_mut() {
        Some(w) => match w.wait(grace) {
            Some(Ok(cap)) => match cap.end {
                ReaderEnd::Eof => Some(Some(cap.bytes)),
                ReaderEnd::Io(source) => {
                    infra = Some(ExecutionError::ReaderIo {
                        stream: "stdout",
                        source,
                    });
                    Some(None)
                }
                ReaderEnd::CapExceeded => {
                    late_cap = Some((
                        "stdout",
                        policy.stdout_cap.unwrap_or(0),
                        stdout_overflow.load(Ordering::Acquire),
                    ));
                    Some(None)
                }
                ReaderEnd::Stopped => {
                    infra = Some(ExecutionError::PipesHeld { after: grace });
                    Some(None)
                }
            },
            Some(Err(())) => {
                infra = Some(ExecutionError::ReaderPanicked { stream: "stdout" });
                Some(None)
            }
            None => None,
        },
        None => Some(None),
    };
    // stderr 同门（独立记录，不互相覆盖）。
    let stderr: Option<Option<Vec<u8>>> = match stderr_w.as_mut() {
        Some(w) => match w.wait(grace) {
            Some(Ok(cap)) => match cap.end {
                ReaderEnd::Eof => Some(Some(cap.bytes)),
                ReaderEnd::Io(source) => {
                    infra = infra.or(Some(ExecutionError::ReaderIo {
                        stream: "stderr",
                        source,
                    }));
                    Some(None)
                }
                ReaderEnd::CapExceeded => {
                    if late_cap.is_none() {
                        late_cap = Some((
                            "stderr",
                            policy.stderr_cap.unwrap_or(0),
                            stderr_overflow.load(Ordering::Acquire),
                        ));
                    }
                    Some(None)
                }
                ReaderEnd::Stopped => {
                    infra = infra.or(Some(ExecutionError::PipesHeld { after: grace }));
                    Some(None)
                }
            },
            Some(Err(())) => {
                infra = infra.or(Some(ExecutionError::ReaderPanicked { stream: "stderr" }));
                Some(None)
            }
            None => None,
        },
        None => Some(None),
    };
    let writer: Option<Result<(), ExecutionError>> = match writer_w.as_mut() {
        Some(w) => match w.wait(grace) {
            Some(Ok(out)) => Some(match out.end {
                WriterEnd::Done => Ok(()),
                WriterEnd::Io(source) => Err(ExecutionError::Io {
                    stage: "write stdin",
                    source,
                }),
                WriterEnd::Stopped => Err(ExecutionError::PipesHeld { after: grace }),
            }),
            Some(Err(())) => Some(Err(ExecutionError::ReaderPanicked {
                stream: "stdin writer",
            })),
            None => None,
        },
        None => Some(Ok(())),
    };

    if late_cap.is_some()
        || infra.is_some()
        || stdout.is_none()
        || stderr.is_none()
        || writer.is_none()
        || writer.as_ref().is_some_and(|r| r.is_err())
    {
        // 收集期失败/溢出/期限内未完成：单一收尾期限停齐三线程（root 已
        // 收尸，跳过 reap），先保原失败因再记清理结果。
        let cleanup = bounded_cleanup(
            &mut proc,
            &mut stdout_w,
            &mut stderr_w,
            &mut writer_w,
            policy.cleanup_deadline,
        );
        if let Some((stream, cap, observed)) = late_cap {
            return Err(BoundedError::StreamCap {
                stream,
                cap,
                observed,
                cleanup,
            });
        }
        let source = infra
            .or_else(|| writer.and_then(|r| r.err()))
            .unwrap_or_else(|| ExecutionError::PipesHeld { after: grace });
        return Err(BoundedError::Infra {
            source,
            cleanup: Some(cleanup),
        });
    }

    if cancelled() {
        return Ok(cancelled_result(start.elapsed(), Duration::ZERO));
    }
    Ok(BoundedResult {
        kind: ExitKind::from_status(&status),
        stdout: stdout.flatten(),
        stderr: stderr.flatten(),
        elapsed: start.elapsed(),
        cleanup_elapsed: None,
    })
}

#[cfg(test)]
mod command_output_error_tests {
    use super::*;
    #[test]
    fn reader_error_keeps_original_kind_and_raw_os_code() {
        let original = io::Error::from_raw_os_error(5);
        let kind = original.kind();
        let converted = output_io_error(ExecutionError::ReaderIo {
            stream: "stdout",
            source: original,
        });
        assert_eq!(converted.kind(), kind);
        assert_eq!(converted.raw_os_error(), Some(5));
    }
}

fn capture_command(
    mut command: Command,
    tree_scope: TreeScope,
    deadline: Option<Duration>,
) -> Result<(ExecutionResult, Option<ExitStatus>), ExecutionError> {
    let argv = std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(OsString::from);
    let mut spec = ExecutionSpec::new(argv);
    spec.cwd = command.get_current_dir().map(PathBuf::from);
    spec.tree_scope = tree_scope;
    spec.deadline = deadline;
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    run_prepared(&spec, Some(command))
}

fn run_prepared(
    spec: &ExecutionSpec,
    command: Option<Command>,
) -> Result<(ExecutionResult, Option<ExitStatus>), ExecutionError> {
    validate(spec)?;
    let start = Instant::now();
    let deadline_at = spec.deadline.map(|limit| start + limit);
    let mut proc = match command {
        Some(command) => spawn_prepared(spec, command)?,
        None => spawn(spec)?,
    };

    // F-816-R9：写端准入（凭证创建/复制）先于任何自有线程——失败时
    // 无 reader/writer 需要收尾（宿主进程由 OwnedProcess::drop 有界
    // 终止回收），不再出现"已启动 readers 遗漏清理"的出口。
    let mut stdin_admitted: Option<(StdinPipe, Option<CancelSlot>)> = None;
    if spec.stdin_data.is_some() {
        let stdin = proc.take_stdin().map_err(|e| match e {
            StdinTakeError::Missing => ExecutionError::InvalidSpec("stdin pipe missing".into()),
            StdinTakeError::Credential(source) => ExecutionError::Io {
                stage: "create stdin cancel credential",
                source,
            },
        })?;
        #[cfg(windows)]
        let slot = stdin
            .cancel_handle()
            .map(|h| Some(Arc::new(Mutex::new(Some(h)))) as Option<CancelSlot>)
            .map_err(|source| ExecutionError::Io {
                stage: "clone stdin cancel credential",
                source,
            })?;
        #[cfg(not(windows))]
        let slot: Option<CancelSlot> =
            stdin
                .cancel_handle()
                .map(|_| None)
                .map_err(|source| ExecutionError::Io {
                    stage: "clone stdin cancel credential",
                    source,
                })?;
        stdin_admitted = Some((stdin, slot));
    }

    // reader 先于任何写入启动:双向大流量不会因对方先写满而互等。
    let mut stdout_w = proc
        .take_stdout()
        .map(|r| CaptureWorker::spawn("stdout", r));
    let mut stderr_w = proc
        .take_stderr()
        .map(|r| CaptureWorker::spawn("stderr", r));

    let mut writer_w = stdin_admitted.map(|(stdin, slot)| {
        let data = spec.stdin_data.clone().unwrap_or_default();
        WriterWorker::spawn_with(stdin, data, slot)
    });

    let mut timed_out = false;
    let status = match deadline_at {
        Some(at) => {
            let remaining = at.saturating_duration_since(Instant::now());
            match proc.wait_deadline(remaining) {
                Ok(Some(status)) => status,
                Ok(None) => {
                    timed_out = true;
                    // 有界取消（R5：terminate 失败时无界 wait 会在收尾
                    // 前悬挂）；status 在超时路径不用于分类。
                    match bounded_cancel(&mut proc, TEARDOWN_GRACE) {
                        Ok(()) => ExitStatus::default(),
                        Err(source) => {
                            let err = ExecutionError::Io {
                                stage: "cancel after timeout",
                                source,
                            };
                            return Err(finish_early(
                                err,
                                &mut stdout_w,
                                &mut stderr_w,
                                &mut writer_w,
                            ));
                        }
                    }
                }
                Err(source) => {
                    let err = ExecutionError::Io {
                        stage: "wait",
                        source,
                    };
                    return Err(finish_early(
                        err,
                        &mut stdout_w,
                        &mut stderr_w,
                        &mut writer_w,
                    ));
                }
            }
        }
        None => match proc.child.wait() {
            Ok(status) => status,
            Err(source) => {
                let err = ExecutionError::Io {
                    stage: "wait",
                    source,
                };
                return Err(finish_early(
                    err,
                    &mut stdout_w,
                    &mut stderr_w,
                    &mut writer_w,
                ));
            }
        },
    };
    proc.reaped = true;

    if timed_out {
        // 先请求自有线程停止(非拥有方持管道时也不悬挂),再终止 owned 树
        //(管道关闭同时解除任何阻塞),join 确认真停;随后取消失败与
        // reader/writer 的 Io/panic 具名传播,elapsed 取实际时刻。
        if let Some(w) = &stdout_w {
            w.request_stop();
        }
        if let Some(w) = &stderr_w {
            w.request_stop();
        }
        if let Some(w) = &writer_w {
            w.request_stop();
        }
        let cancel_result = bounded_cancel(&mut proc, TEARDOWN_GRACE);
        // owned 写端已全关(树已终止):reader 的 EOF 判定依据(Windows)。
        if let Some(w) = &stdout_w {
            w.mark_owned_closed();
        }
        if let Some(w) = &stderr_w {
            w.mark_owned_closed();
        }
        // 三个线程都确认真停之后才传播任何失败(先清理后报告)。
        let out_r = stdout_w.as_mut().map(|w| w.stop_and_join(TEARDOWN_GRACE));
        let err_r = stderr_w.as_mut().map(|w| w.stop_and_join(TEARDOWN_GRACE));
        let wr_r = writer_w.as_mut().map(|w| w.stop_and_join(TEARDOWN_GRACE));
        let elapsed = start.elapsed();
        if let Err(source) = cancel_result {
            return Err(ExecutionError::Io {
                stage: "cancel after timeout",
                source,
            });
        }
        let out_cap = out_r.transpose()?;
        let err_cap = err_r.transpose()?;
        let wr_out = wr_r.transpose()?;
        let stdout = take_capture_bytes("stdout", out_cap)?;
        let stderr = take_capture_bytes("stderr", err_cap)?;
        if let Some(WriterOutcome {
            end: WriterEnd::Io(source),
            ..
        }) = wr_out
        {
            // owned 终止使阻塞写以 BrokenPipe 解除属拆除噪声(deadline
            // 已先行分类);其余写失败具名传播,不以 Timeout 掩盖。
            let teardown = matches!(
                source.kind(),
                io::ErrorKind::BrokenPipe | io::ErrorKind::WriteZero | io::ErrorKind::NotConnected
            );
            if !teardown {
                return Err(ExecutionError::Io {
                    stage: "write stdin",
                    source,
                });
            }
        }
        return Ok((
            ExecutionResult {
                kind: ExitKind::Timeout { after: elapsed },
                stdout,
                stderr,
                elapsed,
            },
            None,
        ));
    }

    // 根已退出(真实分类保留):先终止仍存活的 owned 后代——它们可能
    // 持有输出管道使 reader 等 EOF(F-816-R1-02);Unix 下组空(ESRCH)
    // 视为无事可做。
    if proc.tree_scope == TreeScope::ProcessTree {
        if let Err(source) = proc.terminate() {
            let err = ExecutionError::Io {
                stage: "terminate after root exit",
                source,
            };
            return Err(finish_early(
                err,
                &mut stdout_w,
                &mut stderr_w,
                &mut writer_w,
            ));
        }
    }
    // 根已退出(+树已终止):owned 写端全部关闭——reader 的 EOF 判定依据。
    if let Some(w) = &stdout_w {
        w.mark_owned_closed();
    }
    if let Some(w) = &stderr_w {
        w.mark_owned_closed();
    }
    let grace = deadline_at
        .map(|at| at.saturating_duration_since(Instant::now()))
        .unwrap_or(POST_EXIT_COLLECT_GRACE);
    // 全部收尾完成后才传播任一失败（各 finish 内部已停自身线程,
    // 顺序化保证错误返回时三线程都不再存活——F-816-R3-02）。
    let stdout = finish_capture(&mut stdout_w, grace);
    let stderr = finish_capture(&mut stderr_w, grace);
    let writer = finish_writer(&mut writer_w, grace);
    let stdout = stdout?;
    let stderr = stderr?;
    writer?;

    Ok((
        ExecutionResult {
            kind: ExitKind::from_status(&status),
            stdout,
            stderr,
            elapsed: start.elapsed(),
        },
        Some(status),
    ))
}

/// owned 进程句柄:终止(直接/树)、收尸、管道访问、带限等待。
pub struct OwnedProcess {
    child: Child,
    #[cfg(windows)]
    job: Option<win_job::JobHandle>,
    #[allow(dead_code)] // Unix DirectChildOnly 路径不读;保留以对称记录归属
    tree_scope: TreeScope,
    reaped: bool,
}

impl OwnedProcess {
    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// 本次执行的 owned 树范围（shutdown/收尾方决定终止策略）。
    pub fn tree_scope(&self) -> TreeScope {
        self.tree_scope
    }

    pub fn stdin(&mut self) -> Option<&mut ChildStdin> {
        self.child.stdin.as_mut()
    }

    pub fn stdout(&mut self) -> Option<&mut ChildStdout> {
        self.child.stdout.as_mut()
    }

    pub fn stderr(&mut self) -> Option<&mut ChildStderr> {
        self.child.stderr.as_mut()
    }

    /// 移交 stdin 写端所有权(取出后 drop 即向子进程发 EOF;shutdown 语义
    /// 由消费方拥有)。T-12 客户端消费:长运行协议宿主的生命期归调用方。
    pub fn take_stdin(&mut self) -> Result<StdinPipe, StdinTakeError> {
        let inner = self.child.stdin.take().ok_or(StdinTakeError::Missing)?;
        #[cfg(windows)]
        let cancel =
            win_stdin::CancelHandle::from_stdin(&inner).map_err(StdinTakeError::Credential)?;
        Ok(StdinPipe {
            inner,
            #[cfg(windows)]
            cancel,
        })
    }

    /// 移交 stdout 管道所有权(消费方自带 reader 线程时;设施 `run` 的
    /// 内置 reader 不会重复存在——spawn 路径不创建线程)。
    pub fn take_stdout(&mut self) -> Option<ChildStdout> {
        self.child.stdout.take()
    }

    /// 移交 stderr 管道所有权(同 [`OwnedProcess::take_stdout`])。
    pub fn take_stderr(&mut self) -> Option<ChildStderr> {
        self.child.stderr.take()
    }

    /// 受控关闭信号（F-816-B-R2-01）：Unix=向 owned 进程组发 SIGINT
    ///（ProcessTree 子进程经 setpgid 移出父前台组——终端 Ctrl+C 不再
    /// 直达；父进程收到终止意图后须**显式转发**给 owned 组，子进程才能
    /// 汇入自身优雅关闭，随后再排空/强杀兜底）；Windows=控制台事件本就
    /// 独立送达同控制台子进程，无需转发，成功 no-op。
    pub fn interrupt(&mut self) -> io::Result<()> {
        #[cfg(unix)]
        if self.tree_scope == TreeScope::ProcessTree {
            return unix_pg::signal_group(self.child.id(), 2 /* SIGINT */);
        }
        Ok(())
    }

    /// 终止 owned 进程(树):Windows job 树 / Unix 进程组 / 直接 kill。
    /// 只发出终止,不收尸(收尸见 [`OwnedProcess::wait`])。
    pub fn terminate(&mut self) -> io::Result<()> {
        #[cfg(windows)]
        {
            if let Some(job) = &self.job {
                return job.terminate();
            }
        }
        #[cfg(unix)]
        if self.tree_scope == TreeScope::ProcessTree {
            return unix_pg::kill_group(self.child.id());
        }
        self.child.kill()
    }

    /// cancel = terminate + wait 收尸;返回最终状态。
    /// Windows 下树终止码为 1(job)/std kill 码——分类请用调用方上下文
    /// ([`ExitKind::Cancelled`]),不要读 code 判成功失败。
    pub fn cancel(&mut self) -> io::Result<ExitStatus> {
        let terminate_result = self.terminate();
        let status = self.child.wait()?;
        self.reaped = true;
        terminate_result?;
        Ok(status)
    }

    /// 阻塞收尸。
    pub fn wait(&mut self) -> io::Result<ExitStatus> {
        let status = self.child.wait()?;
        self.reaped = true;
        Ok(status)
    }

    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        let status = self.child.try_wait()?;
        if status.is_some() {
            self.reaped = true;
        }
        Ok(status)
    }

    /// 有界取消（F-816-R7：终止失败路径不得无界 `wait`——两轮终止+
    /// 有界收尸;失败返回具名 io 错误）。run/client 的超时与关闭路径
    /// 统一使用本方法。
    pub fn cancel_within(&mut self, grace: Duration) -> io::Result<ExitStatus> {
        let first = self.terminate();
        if first.is_ok() {
            if let Ok(Some(status)) = self.wait_deadline(grace) {
                return Ok(status);
            }
        }
        // 第二轮终止:失败即为具名错误(第一轮失败也在此传播)。
        self.terminate()?;
        match self.wait_deadline(grace)? {
            Some(status) => Ok(status),
            None => Err(io::Error::other(
                "process did not exit within two terminations",
            )),
        }
    }

    /// 带限等待:Ok(None) = 限期已到仍在运行(未终止、未收尸,调用方
    /// 决定 cancel 或续等)。轮询粒度 ≤25ms。
    pub fn wait_deadline(&mut self, limit: Duration) -> io::Result<Option<ExitStatus>> {
        let deadline = Instant::now() + limit;
        loop {
            if let Some(status) = self.child.try_wait()? {
                self.reaped = true;
                return Ok(Some(status));
            }
            let now = Instant::now();
            if now >= deadline {
                return Ok(None);
            }
            let poll = (deadline - now).min(Duration::from_millis(25));
            #[cfg(windows)]
            win_job::wait_slice(&self.child, poll)?;
            #[cfg(not(windows))]
            std::thread::sleep(poll.max(Duration::from_millis(1)));
        }
    }
}

impl Drop for OwnedProcess {
    fn drop(&mut self) {
        // 未收尸 ⇒ 兜底终止+有界收尸(镜像 pkg.rs ChildGuard 语义;Windows
        // job 句柄关闭本身即杀全树,这里仍显式收尸观察停止)。R6:终止
        // 失败路径的无界 child.wait 会使析构悬挂——以有界等待收尾,超时
        // 交 OS 回收(句柄关闭即进程可被系统清理),不以悬挂换取收尸确认。
        if !self.reaped {
            let _ = self.terminate();
            if self.wait_deadline(TEARDOWN_GRACE).is_err() {
                // 有界等待本身失败:不再无限等;泄漏风险已由先前调用方
                // 的具名错误承载(如 bounded_cancel/PipesHeld)。
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- F-816-R1-06 故障注入面:reader 读错/panic/管道被持有 ----

    struct Scripted {
        chunks: Vec<Vec<u8>>,
        tail: Tail,
    }

    enum Tail {
        Eof,
        Err(&'static str),
        /// 永不结束(模拟管道写端被非拥有进程持有)。
        Block,
    }

    impl io::Read for Scripted {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if let Some(chunk) = self.chunks.first() {
                // 测试分块恒小于一次读取窗口,整块交付。
                let n = chunk.len().min(buf.len());
                buf[..n].copy_from_slice(&chunk[..n]);
                self.chunks.remove(0);
                return Ok(n);
            }
            match self.tail {
                Tail::Eof => Ok(0),
                Tail::Err(msg) => Err(io::Error::other(msg)),
                // 模拟管道写端被非拥有进程持有:读永不返回(测试线程
                // 随进程终结;collect 侧以小宽限判 PipesHeld)。
                Tail::Block => loop {
                    std::thread::sleep(Duration::from_secs(3600));
                },
            }
        }
    }

    // 假读端即刻"就绪"(真管道的就绪等待由平台 impl 承担;注入面只
    // 关心 read 语义)。
    impl PipePoll for Scripted {
        fn poll_ready(&self, _slice: Duration) -> bool {
            true
        }
    }

    /// reader 读错 → ReaderIo 具名传播(不是静默 EOF/Success)。
    #[test]
    fn capture_reader_io_error_is_named() {
        let mut w = Some(CaptureWorker::spawn(
            "stdout",
            Scripted {
                chunks: vec![b"partial".to_vec()],
                tail: Tail::Err("kernel read gone"),
            },
        ));
        let err = finish_capture(&mut w, Duration::from_secs(2)).unwrap_err();
        match err {
            ExecutionError::ReaderIo { stream, source } => {
                assert_eq!(stream, "stdout");
                assert!(source.to_string().contains("kernel read gone"));
            }
            other => panic!("expected ReaderIo, got {other:?}"),
        }
    }

    /// reader panic(通道断开、无消息)→ 停止回收后 ReaderPanicked 具名传播。
    #[test]
    fn capture_reader_panic_is_named() {
        struct Panic;
        impl io::Read for Panic {
            fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
                panic!("injected reader panic");
            }
        }
        impl PipePoll for Panic {
            fn poll_ready(&self, _slice: Duration) -> bool {
                true
            }
        }
        let mut w = Some(CaptureWorker::spawn("stdout", Panic));
        let err = finish_capture(&mut w, Duration::from_secs(2)).unwrap_err();
        assert!(
            matches!(err, ExecutionError::ReaderPanicked { stream: "stdout" }),
            "{err:?}"
        );
    }

    /// 管道写端被非拥有进程持有(reader 无 EOF)→ 停止自有线程后具名
    /// PipesHeld,不无限等待、不谎报成功、不带活线程返回。
    #[test]
    fn pipes_held_is_named_after_grace() {
        let mut w = Some(CaptureWorker::spawn(
            "stdout",
            Scripted {
                chunks: vec![],
                tail: Tail::Block,
            },
        ));
        let err = finish_capture(&mut w, Duration::from_millis(150)).unwrap_err();
        assert!(matches!(err, ExecutionError::PipesHeld { .. }), "{err:?}");
    }

    /// F-816-R3-01/R5-01：stop 语义=先排空已可读内容，且结束状态按
    /// 真实终态映射——预置数据+Eof 尾：字节保留、终态为 Eof（排空中
    /// 观察到干净 EOF，不冒充 Stopped）。
    #[test]
    fn stop_drains_readable_bytes_before_stopping() {
        let payload = b"arrived-before-stop".to_vec();
        let mut w = Some(CaptureWorker::spawn(
            "stdout",
            Scripted {
                chunks: vec![payload.clone()],
                tail: Tail::Eof,
            },
        ));
        let cap = w
            .as_mut()
            .unwrap()
            .stop_and_join(Duration::from_secs(2))
            .expect("worker stops");
        assert!(matches!(cap.end, ReaderEnd::Eof), "{:?}", cap.end);
        assert_eq!(
            cap.bytes, payload,
            "arrived bytes must not be dropped on stop"
        );
    }

    /// 干净 EOF 对照:字节完整保留。
    #[test]
    fn capture_clean_eof_keeps_bytes() {
        let mut w = Some(CaptureWorker::spawn(
            "stdout",
            Scripted {
                chunks: vec![b"hello".to_vec(), b" world".to_vec()],
                tail: Tail::Eof,
            },
        ));
        let out = finish_capture(&mut w, Duration::from_secs(2))
            .unwrap()
            .unwrap();
        assert_eq!(out, b"hello world");
    }

    /// F-816-R2-06 核心:**真实管道**、写端被持有(不关)——stop_and_join
    /// 在宽限内使自有 reader 真停(Stopped,字节截至停止点),不悬挂。
    #[test]
    fn stop_and_join_stops_reader_on_held_real_pipe() {
        let (reader, keeper) = std::io::pipe().expect("pipe");
        let mut w = CaptureWorker::spawn("stdout", reader);
        assert!(
            w.wait(Duration::from_millis(150)).is_none(),
            "no EOF while the write end is held"
        );
        let cap = w
            .stop_and_join(Duration::from_secs(2))
            .expect("reader must stop after the stop flag");
        assert!(matches!(cap.end, ReaderEnd::Stopped), "{:?}", cap.end);
        drop(keeper); // 释放持有的写端,管道资源随作用域回收。
    }

    /// F-816-R5-01 矩阵——stop 排空的读错具名：直接驱动**生产**
    /// `drain_readable`（stop 路径的唯一数据面），预置字节后读错 →
    /// `DrainEnd::Io` 且已读字节保留（确定性，无栅栏/无 sleep）。
    /// F-816-R5-01 矩阵——stop 排空的读错具名：直接驱动**生产**
    /// `drain_readable`（stop 路径的唯一数据面），预置字节后读错 →
    /// `DrainEnd::Io` 且已读字节保留（确定性，无栅栏/无 sleep）。
    #[test]
    fn stop_drain_read_error_is_named_io() {
        let mut fake = Scripted {
            chunks: vec![b"arrived".to_vec()],
            tail: Tail::Err("kernel read gone during stop-drain"),
        };
        let mut bytes = Vec::new();
        let mut chunk = [0u8; 16 * 1024];
        match drain_readable(
            &mut fake,
            &mut bytes,
            &mut chunk,
            None,
            &AtomicUsize::new(0),
        ) {
            DrainEnd::Io(ref e) => assert!(e.to_string().contains("stop-drain"), "{e}"),
            other => panic!("expected Io from stop-drain, got {other:?}"),
        }
        assert_eq!(bytes, b"arrived", "bytes before the error must be kept");
    }

    /// F-816-R5 写端真停（Windows 生产路径）：自建 stdin 管道、读端被
    /// 持有且不读、写入量超缓冲——空间探测使写永不阻塞，stop 在分片间
    /// 生效：线程真停（Stopped、部分写入、有界）。Unix 用 std 管道端
    /// （poll POLLOUT 同样可停）。
    #[cfg(windows)]
    #[test]
    #[cfg(unix)]
    #[test]
    fn writer_stop_aborts_blocked_write_for_real() {
        use std::io::Write;
        use std::os::unix::io::AsRawFd;
        // 真实管道 + O_NONBLOCK（生产同构:写满后 EAGAIN,stop 生效）。
        struct NonblockPipe(std::io::PipeWriter);
        impl StoppableWrite for NonblockPipe {
            fn write_stoppable(&mut self, buf: &[u8], stop: &Arc<AtomicBool>) -> io::Result<usize> {
                loop {
                    if stop.load(Ordering::Relaxed) {
                        return Ok(0);
                    }
                    if !crate::pipe_wait::fd_ready(self.0.as_raw_fd(), 0x004, PIPE_POLL_SLICE) {
                        continue;
                    }
                    match self.0.write(buf) {
                        Ok(0) => return Ok(0),
                        Ok(n) => return Ok(n),
                        Err(e)
                            if e.kind() == io::ErrorKind::WouldBlock
                                || e.kind() == io::ErrorKind::Interrupted =>
                        {
                            continue
                        }
                        Err(e) => return Err(e),
                    }
                }
            }
        }
        let (keeper, writer_end) = std::io::pipe().expect("pipe");
        unix_pg::set_nonblocking(writer_end.as_raw_fd());
        let data = vec![b'w'; 1024 * 1024];
        let mut w = WriterWorker::spawn(NonblockPipe(writer_end), data.clone());
        assert!(w.wait(Duration::from_millis(200)).is_none());
        let out = w.stop_and_join(Duration::from_secs(2)).expect("stop");
        assert!(matches!(out.end, WriterEnd::Stopped));
        assert!(out.written < data.len());
        drop(keeper);
    }

    /// F-816-R8 负控①（创建失败状态）：`StdinTakeError::Credential`
    /// 的具名传播——take_stdin 的公开失败出口,run/client 均映射为
    /// Io{stage:"create stdin cancel credential"} 后拒绝（真实
    /// DuplicateHandle 失败不可物理诱发——与 R8 注入同为边界级）。
    #[test]
    fn credential_creation_failure_is_named_rejection() {
        let e = io::Error::other("injected DuplicateHandle failure");
        let take_err = StdinTakeError::Credential(e);
        assert!(
            take_err.to_string().contains("cancel credential"),
            "{take_err}"
        );
        assert!(matches!(take_err, StdinTakeError::Credential(_)));
    }

    /// F-816-R8 负控②（复制失败状态）：try_clone 失败经统一映射具名
    /// 返回——不再产生 NULL 凭证（Clone 静默兜底已删除,类型层不存在
    /// NULL 构造路径）。
    #[cfg(windows)]
    #[test]
    fn credential_clone_failure_maps_named_error() {
        let r: io::Result<win_stdin::CancelHandle> =
            Err(io::Error::other("injected DuplicateHandle failure"));
        let mapped = StdinPipe::map_credential_clone(r);
        match mapped {
            Err(e) => assert!(
                e.to_string().contains("clone stdin cancel credential"),
                "{e}"
            ),
            Ok(_) => panic!("clone failure must not yield a credential"),
        }
    }

    #[test]
    fn empty_argv_rejected() {
        let err = run(&ExecutionSpec::default()).unwrap_err();
        assert!(matches!(err, ExecutionError::InvalidSpec(_)), "{err}");
    }

    #[test]
    fn stdin_data_requires_piped_stdin() {
        let mut spec = ExecutionSpec::new(["definitely-missing-te"]);
        spec.stdin_data = Some(vec![1]);
        spec.stdin = StdioPolicy::Null;
        let err = run(&spec).unwrap_err();
        assert!(matches!(err, ExecutionError::InvalidSpec(_)), "{err}");
    }

    #[cfg(not(windows))]
    #[test]
    fn cmd_shim_rejected_off_windows() {
        let mut spec = ExecutionSpec::new(["sh"]);
        spec.windows_cmd_shim = true;
        let err = run(&spec).unwrap_err();
        assert!(matches!(err, ExecutionError::InvalidSpec(_)), "{err}");
    }
}

#[cfg(test)]
mod owned_close_953 {
    use super::*;
    use std::sync::{atomic::AtomicUsize, Mutex};

    /// Legal interleaving: an empty peek completes; final bytes and owned
    /// termination arrive before the reader examines its closed flag.
    struct LastWrite {
        closed: Arc<Mutex<Option<Arc<AtomicBool>>>>,
        polls: AtomicUsize,
        consumed: AtomicBool,
        payload: &'static [u8],
        read_error: bool,
    }
    impl PipePoll for LastWrite {
        fn poll_ready(&self, _: Duration) -> bool {
            if self.polls.fetch_add(1, Ordering::SeqCst) == 0 {
                let deadline = Instant::now() + Duration::from_secs(2);
                let closed = loop {
                    if let Some(flag) = self.closed.lock().unwrap().clone() {
                        break flag;
                    }
                    assert!(
                        Instant::now() < deadline,
                        "test closed-flag handoff bounded"
                    );
                    std::thread::yield_now();
                };
                closed.store(true, Ordering::SeqCst);
                // This is the earlier peek's result, not a fresh peek.
                return false;
            }
            self.read_error || (!self.payload.is_empty() && !self.consumed.load(Ordering::SeqCst))
        }
    }
    impl io::Read for LastWrite {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            if !self.payload.is_empty() && !self.consumed.swap(true, Ordering::SeqCst) {
                out[..self.payload.len()].copy_from_slice(self.payload);
                return Ok(self.payload.len());
            }
            if self.read_error {
                return Err(io::Error::other("last-write read failed"));
            }
            Ok(0)
        }
    }
    fn worker(
        stream: &'static str,
        payload: &'static [u8],
        read_error: bool,
    ) -> Option<CaptureWorker> {
        let closed = Arc::new(Mutex::new(None));
        let worker = CaptureWorker::spawn(
            stream,
            LastWrite {
                closed: closed.clone(),
                polls: AtomicUsize::new(0),
                consumed: AtomicBool::new(false),
                payload,
                read_error,
            },
        );
        *closed.lock().unwrap() = Some(worker.owned_closed.clone());
        Some(worker)
    }
    fn join(worker: &mut Option<CaptureWorker>) {
        // PLAN-1034: wait() 已在 Some 结局收割 join——此处仅兜底（宽限
        // 内未完成等 None 情形），不再要求句柄仍存在。
        if let Some(h) = worker.as_mut().unwrap().join.take() {
            h.join().unwrap();
        }
    }
    #[test]
    fn last_bytes_after_empty_peek_preserved_on_both_streams() {
        for stream in ["stdout", "stderr"] {
            let payload = b"last\x00\xff\n";
            let mut worker = worker(stream, payload, false);
            let result = finish_capture(&mut worker, Duration::from_secs(2));
            join(&mut worker);
            assert_eq!(
                result.unwrap().unwrap(),
                payload,
                "{stream}: must retain final original bytes"
            );
        }
    }
    #[test]
    fn late_read_error_is_named_on_both_streams() {
        for stream in ["stdout", "stderr"] {
            let mut worker = worker(stream, b"last", true);
            let result = finish_capture(&mut worker, Duration::from_secs(2));
            join(&mut worker);
            assert!(
                matches!(result, Err(ExecutionError::ReaderIo { stream: s, .. }) if s == stream),
                "{stream}: a final read error is never clean EOF: {result:?}"
            );
        }
    }
    #[test]
    fn new_empty_poll_can_finish_cleanly() {
        let mut worker = worker("stdout", b"", false);
        let result = finish_capture(&mut worker, Duration::from_secs(2));
        join(&mut worker);
        assert_eq!(result.unwrap(), Some(Vec::new()));
    }
}
