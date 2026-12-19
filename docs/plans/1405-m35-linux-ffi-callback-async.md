---
plan_id: PLAN-1405
status: executing
plan_revision: 3
feature_name: m35-linux-ffi-callback-async
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-abi]
current_step: 3
total_steps: 7
---

# [PLAN-1405] S4c · Linux 通用回调与 POSIX 完成端口

## 0. 变更摘要

Spark 主办 M3.5 FFI-4A.3。实施 Linux GNU AAPCS64 与 SysV AMD64 的受检回调和异步提交、等待及回收，分列本机执行与交叉制备。

## 1. 目标

真实 C、Rust 受检互调，证明代际、跨线程、关闭、迟到及重复完成的边界。Win64 旧合同不变。不增 64 槽，不做 macOS、4B/4C、1402 或 M6。

## 2. 架构方案

沿用 AV 租约表、同步调用帧和 CompletionPorts。按目标保留参数原始位与栈位置，先定位 userdata 再查租约。collections-runtime 的 256 槽用 pthread 互斥、条件变量与单调绝对截止。直接 AC 只按 S3d 实际可用入口验。

## 3. 技术栈

Rust、目标汇编、GNU C、POSIX、Cargo dev/test、X1。增量编译，测试前显式制备。

## 4. 需求分析与背景调查

- docs/specs/overview.md，auto-abi/resource-and-callback-bridge.md、linux-dynamic-scalar-provider.md、linux-aggregate.md。docs/design/83-spark-native-linux-and-arm64.md §4、strategy/v06-m35-delivery-roadmap.md §2～3、ace-ffi-completion-roadmap.md 12-17 限定与 FFI-4A.3，docs/guides/m35-spark-execution.md §9。
- 25f6698e0 含 1398 §9 的 bcc7fc6c0 → 04a7dff7b 与 1403 §9 的 3b576f755 → cbe8d459c。同步标量及按值已验。manual.rs 尚限 ARM 同步。foreign_source.rs 的 C 成功绑定后保留后台镜像，Rust 表持有。callback_bridge.rs 仅 Win64 有机器入口。collections-runtime/src/lib.rs 非 Windows 锁为空且 wait 返回 -2147483646。
- 1373 的无效注册、旧 token、代际池回收与时钟计量，1374 的拒绝、取消 A、迟到 999 与 B=44 为对照。用户已指派从立项至实现验证、满足条件后本地合入归档，不推送或外发。1404 专管 S3d，不并写启动、链接或平台适配。两案按最新 master 复核。

## 5. 详细设计

1. crates/av-core/src/callback_bridge.rs 保 Win64，Linux 分 GP/FP、栈、双返回通道。同步回调限本线程本次帧，跨线程仅可发送的可存储快照。撤销及会话关闭使旧 token 失效，无 userdata 地址重用受原 provider 停用约束。
2. crates/foreign-contract/src/manual.rs、resource.rs 与 crates/av-core/src/foreign_exec.rs、foreign_exec/linux_scalar.rs 共用限定准入。异步追加 done/ctx/cancel，拒绝借用。拒绝提交立即清登记，已接受取消标志保留到完成。核 crates/av/src/foreign_source.rs 两条加载路径，未获线程退出保证的后台代码保持进程寿命，失败绑定不发布。
   核 crates/auto-bindgen/src/rust_import.rs 的 Linux async=true 实际导出，受限标量 i32 结果采用协议允许的提交中完成，不能生成错误原型。C 真线程验挂起。
3. collections-runtime 端口同步访问、按代际校验，超时/取消唤醒且不提前重用，迟到释放，重复丢弃。与 1404 按符号分工。若尚无可用直连 AC 的运行库/链接接口，独立实测生产端口，列明待验条件，不替签。
4. 更新两份路线的 S4c 进度、平台边界与交接。

### 规范增量

| ID | 动作 | 路径 | 前后与原因 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-abi/resource-and-callback-bridge.md | 从 Win64 样本扩至 Linux 租约、异步、POSIX 与平台限制 | AC-01～03 |
| SD-02 | modify | docs/specs/auto-abi/linux-dynamic-scalar-provider.md | 补 ARM 受检准入、Linux Rust 完成签名及两类后台镜像寿命 | AC-01、03 |
| SD-03 | modify | docs/specs/auto-abi/ffi-capability-gap-audit.md | L-03 由未实现改为 Linux 分层边界，保留 L-06 | AC-01～03 |

## 6. 测试设计

均待执行。work 定向，review 独立复核关键反例，merge 冻结受影响并集。先查系统占用，cargo t --list、--select-only。完整 cargo t ace-foreign-contract auto-bindgen，ace-av、ace-abi、ace-native 按 Spark 混合组实际条件选相关 Linux 测试及集成。非本端交接。
- V-01 / AC-01：cargo test --locked -p ace-av-core --lib callback_bridge 与 foreign_exec::，真实混合寄存器、溢出、旧代、64 槽、失败不发布。新旧体计数和返回值分开核。
- V-02 / AC-02：独立驱动实际 ace_async_port_*，线程完成、失败值、15ms 单调限时、取消、迟到、重复、拒绝、复用及计数。核取消码 -2147483641、无早回收、旧结果不覆盖、恢复 256。
- V-03 / AC-03：新 crates/av/tests/plan1405_callbacks.rs 和对应显式准备器，cargo test --locked -p ace-av --features test-toolchain --test plan1405_callbacks，真实 C/Rust 双向和 Auto 受检调用，权限或声明拒绝，跨线程及关闭后寿命。复跑 1398/1403。X1 制备同源 x64 并核 ELF，不在 Spark 运行。
- V-04 / AC-03：复核 1404 实际入口，核原 SysV 受检 AC 异步对象及 ARM 错目标拒绝，具备条件后核受检 AC → 目标代码 → 端口及输出，未具备则交具体依赖。W2 和 OS-102 分列输入、命令、回退与差额。

## 7. 验收标准

- AC-01 work：V-01 正反例与 Win64 兼容边界清楚。
- AC-02 work：V-02 终态、释放和线程可见性成立。
- AC-03 work：V-03、04 真实消费者、目标与待验边界可追溯。
- AC-04 review：独立核代码、增量、遗漏、反例和时耗。
- AC-05 merge：冻结门、落地、归档、登记及守卫清理。

## 8. 执行步骤

专树 ~/.codex/worktrees/lang-1405/auto-lang，plan-1405-dev，同组 auto-down。材料 ~/autostack/plan-artifacts/plan-1405/auto-lang。
- [x] T-01 work 按 §4 核身份、登记、原有失效边界与 V-01～02 基线。
- [x] T-02 work 接 T-01，§5.1 实现并验 V-01。
- [x] T-03 work 接 T-01，§5.3 实现并验 V-02。
- [ ] T-04 work 接 T-02，§5.2 加载与调用、V-03 集成。
- [ ] T-05 work 接 T-03/04，V-04、交叉制备、两端交接与 SD 草案。
- [ ] T-06 review 接 T-05，AC-04 逐项审查。
- [ ] T-07 merge 接 T-06，AC-05，核最新主线与冻结门后收尾。

## 9. 复审记录

stage: new · PLAN-1405 r1 · outcome: pass · next: work。呈现 r1 后按本会话明确实施授权继续。未取得新增范围授权。

### T-01～03 [✅ 已完成] · 2026-12-20 Spark

授权 r1 基面 1c9f15953。专树与分支同 §8 已关联，起点 063772dd8，auto-down 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9，锁 2a6e07d0255d7e11b685dd6016a8484f3cd8c5f5517281eccac931aee30c6fd6。aarch64-unknown-linux-gnu，rustc 1.100.1。材料独立登记。错开 1404、OS-103，01:47:01 至 01:47:40 边查边等。
- V-01 首开 Linux 同名测试，--exact callback_bridge::tests::win64_mixed_gp_fp_stack_userdata_trampoline exit 101，Win64 required，1 红 140 过滤，18.173s。§6 串行回放 exit 0，5/5，136 过滤，准备 6.59、执行 <0.01、总 6.634s。再加栈上 userdata 与第九浮点后 6/6，136 过滤，总 6.799s。53d5b917e 加串行锁后待冻结重核。
- V-02 提取原端口。cargo test -p ace-collections-runtime --test linux_async 受 no_std panic 限制 exit 101，0.381s。rustc --edition=2021 --test 独立编译 0.242s，执行 0.017s，原超时码 -2147483646，1 红。改由 ace-av --test linux_async 引用同一生产模块。首次路径解析失败 47.401s，修复后准备 0.35、执行 0.03、总 0.412s，1/1，exit 0，等 1404 两轮各 5s。714b406a7 使用锁中 libc 0.2.191。cargo build --locked -p ace-collections-runtime --profile runtime-dev 0.894s exit 101，arena.rs os_reserve、physical.rs 等 7 处平台缺口，交 T-05 按 1404 复核。
- stage: new · r2 · outcome: pass · next: work T-04。核 Rust 导入只填 async_completion，原 generate_shim 未发完成尾参，放开 ARM 会导致错误调用。补实际生产者、负控和 SD-02，仍是已授权 FFI-4A.3，同步完成沿 1374，Win64 与其他任务不变。

### T-04/05 进行中

stage: new · r3 · outcome: pass · next: work。基于 r2 e20d5477e，SD-03 补现行 L-03 过期记录，V-04 补可独立核的原 SysV 对象。1404 的 11d2b3808 明确 build_direct_ac_linux_for_target 的 ARM 非空 foreign/extra_libs 不支持，运行库链须零 CRT，不能用 pthread 动态宿主代签。ARM 直接 AC 接受外部归档并提供 POSIX 宿主链接条件后由 Native/ABI 负责人复验。计划按用户指示将此项列为待验，原 AV 和 POSIX 义务不变。

## 10. 待澄清事项

1404 交付前不假定 AC 可用。改变线程、ABI 或 provider 停用承诺须另议。
