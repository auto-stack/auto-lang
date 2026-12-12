//! PLAN-1336. External Rust consumer of the current desktop provider SDK.
//! Preserve original case IDs and data. The retired bytecode loader and stack
//! are outside this test. Provider invocations go through the public session.
#[path = "../../provider_av.rs"]
mod provider_av;
use auto_host_runtime::host_runtime::desktop::{DesktopSession, Operation, Operation::*, Output};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use auto_host_runtime::host_runtime::host_capabilities::{
    clear_process_default_frame_provider, process_default_frame_provider,
    set_process_default_frame_provider, FrameProvider,
};

// ── 测试序列化（进程默认槽互斥） ─────────────────────────────────────────

fn serialized() -> MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    let m = LOCK.get_or_init(|| Mutex::new(()));
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// 进程默认槽 save/restore RAII（测试结束还原进入前状态）。
struct DefaultGuard(Option<Arc<dyn FrameProvider>>);

impl DefaultGuard {
    fn new() -> Self {
        Self(process_default_frame_provider())
    }
}

impl Drop for DefaultGuard {
    fn drop(&mut self) {
        match self.0.take() {
            Some(p) => set_process_default_frame_provider(p),
            None => clear_process_default_frame_provider(),
        }
    }
}

// ── fake providers ──────────────────────────────────────────────────────

struct FakeFrame {
    begin: i64,
    present: i64,
}

impl FrameProvider for FakeFrame {
    fn begin_ms(&self) -> i64 {
        self.begin
    }
    fn present_ms(&self) -> i64 {
        self.present
    }
}

fn fake(begin: i64, present: i64) -> Arc<dyn FrameProvider> {
    Arc::new(FakeFrame { begin, present })
}

fn frame_program(client: &DesktopSession) -> Result<String, String> {
    provider_av::run(client, &[("Frame", vec![])])
}
fn override_seven(_: &DesktopSession, _: &str) -> Result<Output, String> {
    Ok(Output::Number(7))
}
fn stdout_lines(s: &str) -> Vec<&str> {
    s.lines().collect()
}

// ── V-01 真注入 ─────────────────────────────────────────────────────────

/// V-01(a) 全管线：进程默认 A→控制台输出 17/31；换 B→43/59。AV 控制台 控制台输出
/// 证明 external provider 被真实调用（非两函数默认 0 的伪解耦）。
#[test]
fn v01_process_default_reaches_real_vm_stdout() {
    let _g = serialized();
    let _guard = DefaultGuard::new();

    set_process_default_frame_provider(fake(17, 31));
    let stdout_a = frame_program(&DesktopSession::capture()).expect("run A");
    assert_eq!(
        stdout_lines(&stdout_a),
        vec!["17", "31"],
        "provider A 实值须到达 stdout（got {:?}）",
        stdout_a
    );

    set_process_default_frame_provider(fake(43, 59));
    let stdout_b = frame_program(&DesktopSession::capture()).expect("run B");
    assert_eq!(
        stdout_lines(&stdout_b),
        vec!["43", "59"],
        "provider B 实值须到达 stdout（got {:?}）",
        stdout_b
    );
}

/// V-01(b) 低层双活实例：两个宿主会话同时存活、各持不同 provider，读数互不
/// 串线；构造期快照语义——换进程默认不影响已建实例；实例级覆盖生效。
#[test]
fn v01_two_live_instances_do_not_cross_talk() {
    let _g = serialized();
    let _guard = DefaultGuard::new();

    // client1 在默认 A 下构造（快照 A）……
    set_process_default_frame_provider(fake(17, 31));
    let client1 = DesktopSession::capture();
    // ……随后进程默认换 B：client1 的快照不受影响，client2 取 B。
    set_process_default_frame_provider(fake(43, 59));
    let mut client2 = DesktopSession::capture();

    assert!(client1.frame.is_some(), "client1 应持有构造期快照");
    assert!(client2.frame.is_some());

    let out1 = frame_program(&client1).unwrap();
    let out2 = frame_program(&client2).unwrap();
    assert_eq!(stdout_lines(&out1), vec!["17", "31"], "client1 保持快照 A");
    assert_eq!(stdout_lines(&out2), vec!["43", "59"], "client2 取新默认 B");

    // 实例级覆盖：只影响被覆盖实例，不影响同时存活的 client1。输出缓冲随
    // run 追加——重跑断言取尾部两行（本 run 的读数）。
    client2.frame = Some(fake(7, 11));
    let out2b = frame_program(&client2).unwrap();
    let lines2b = stdout_lines(&out2b);
    assert_eq!(
        &lines2b[lines2b.len() - 2..],
        &["7", "11"],
        "实例级覆盖生效（got {:?}）",
        out2b
    );
    let out1_again = frame_program(&client1).unwrap();
    let lines1 = stdout_lines(&out1_again);
    assert_eq!(
        &lines1[lines1.len() - 2..],
        &["17", "31"],
        "client2 覆盖不影响 client1（不串线；got {:?}）",
        out1_again
    );
}

// ── V-02 表示/缺席 ──────────────────────────────────────────────────────

/// 高层入口缺席（F779-R2-01 覆盖矩阵补格）：无显式默认时经
/// run_with_capture 全管线读 0。**模式不变断言**——no-ui 构建无装配=0；
/// ui 构建下兼容默认补缺 frame_bench adapter，门关无泵同读 0（两构建
/// 同一期望；"补缺且门开供真值"由 in-crate 计划面与 plan716 程序轨
/// 探针承担）。
#[test]
fn v02_high_level_absent_default_yields_zero() {
    let _g = serialized();
    let _guard = DefaultGuard::new();

    clear_process_default_frame_provider();
    let stdout = frame_program(&DesktopSession::capture()).expect("run absent");
    assert_eq!(
        stdout_lines(&stdout),
        vec!["0", "0"],
        "高层入口缺席默认=未捕获 0（no-ui 无装配 / ui 兼容默认无泵，两形同 0）"
    );
}

/// 无 provider（缺席）→ 未捕获语义 0（与 core 现状 no-ui/未捕获一致）。
#[test]
fn v02_absent_provider_yields_zero() {
    let _g = serialized();
    let _guard = DefaultGuard::new();

    clear_process_default_frame_provider();
    let client = DesktopSession::capture();
    assert!(client.frame.is_none(), "缺席=无 provider");
    let out = frame_program(&client).unwrap();
    assert_eq!(stdout_lines(&out), vec!["0", "0"], "未捕获=0");
}

/// 大值 i32::MAX+1（及更宽 i64）→ saturating 收窄 i32::MAX，int lane
/// 单槽出口（十进制 i32 形，非 i64 双槽）。
#[test]
fn v02_large_values_clamp_to_i32_max() {
    let _g = serialized();
    let _guard = DefaultGuard::new();

    let mut client = DesktopSession::capture();
    client.frame = Some(fake(i32::MAX as i64 + 1, i64::MAX / 2));
    let out = frame_program(&client).unwrap();
    assert_eq!(
        stdout_lines(&out),
        vec!["2147483647", "2147483647"],
        "i32::MAX+1 与宽 i64 均 saturating 到 i32::MAX（int lane）"
    );
}

// ── V-03 identity/contract 规则 ─────────────────────────────────────────

/// canonical 名→ID 钉扎解析；族间不撞；provider 注入不 bump revision；
/// register/merge 重注册的既有失效规则保持。
#[test]
fn v03_identity_and_contract_rules_preserved() {
    let _g = serialized();
    let _guard = DefaultGuard::new();

    // 名/ID 查找（production 接口，CALL_SPEC 同源表）。
    let mut ni = DesktopSession::capture();
    assert_eq!(
        Operation::resolve("auto.frame.begin_ms"),
        Some(FrameBegin),
        "canonical begin_ms 解析到钉扎 ID（期望 9918）"
    );
    assert_eq!(
        Operation::resolve("auto.frame.present_ms"),
        Some(FramePresent),
        "canonical present_ms 解析到钉扎 ID（期望 9919）"
    );
    assert_eq!(FrameBegin as u16, 9918);
    assert_eq!(FramePresent as u16, 9919);
    // 族间不撞（邻段 9915-9921 实锚）。
    assert_ne!(FrameBegin as u16, 9917);
    assert_ne!(FramePresent as u16, 9921);

    // provider 注入不 bump binding_revision（绑定身份不变，proof 保持）。
    let rev0 = ni.binding_revision();
    ni.frame = Some(fake(1, 2));
    assert_eq!(
        ni.binding_revision(),
        rev0,
        "provider 注入不得撤销绑定身份/失效 proof"
    );

    // 既有规则保持：register 重注册 bump revision。
    let mut ni2 = DesktopSession::capture();
    let rev2 = ni2.binding_revision();
    ni2.register(FrameBegin, override_seven);
    assert!(ni2.binding_revision() > rev2, "重注册须 bump revision");

    // 既有规则保持：merge 携带同 ID 覆盖亦 bump（proof 按 revision 失效）。
    let mut carrier = DesktopSession::default();
    carrier.register(FramePresent, override_seven);
    let mut ni3 = DesktopSession::capture();
    let rev_before = ni3.binding_revision();
    ni3.merge(&carrier);
    assert!(
        ni3.binding_revision() > rev_before,
        "merge 须 bump revision"
    );

    // 端到端：重注册覆盖派发——会话合并 后程序读覆盖值（7）。
    let mut client = DesktopSession::capture();
    client.merge(&carrier);
    let out = frame_program(&client).unwrap();
    assert_eq!(
        stdout_lines(&out),
        vec!["0", "7"],
        "9919 被覆盖 shim 供值 7；9918 未覆盖仍缺席 0"
    );
}
