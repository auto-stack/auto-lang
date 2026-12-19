---
plan_id: PLAN-1405
status: archived
plan_revision: 3
feature_name: m35-linux-ffi-callback-async
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
supersedes_spec_components: [docs/specs/auto-abi/resource-and-callback-bridge.md, docs/specs/auto-abi/linux-dynamic-scalar-provider.md, docs/specs/auto-abi/ffi-capability-gap-audit.md]
new_spec_components: []
touched_goals: []
affects: [auto-abi, auto-av, auto-native]
current_step: 7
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

初始均待执行，实测见 §9。work 定向，review 独立复核关键反例，merge 冻结受影响并集。先查系统占用，cargo t --list、--select-only。完整 cargo t ace-foreign-contract auto-bindgen，ace-av、ace-abi、ace-native 按 Spark 混合组实际条件选相关 Linux 测试及集成。非本端交接。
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
- [x] T-04 work 接 T-02，§5.2 加载与调用、V-03 集成。
- [x] T-05 work 接 T-03/04，V-04、交叉制备、两端交接与 SD 草案。
- [x] T-06 review 接 T-05，AC-04 逐项审查。
- [x] T-07 merge 接 T-06，AC-05，核最新主线与冻结门后收尾。

## 9. 复审记录

stage: new · PLAN-1405 r1 · outcome: pass · next: work。呈现 r1 后按本会话明确实施授权继续。未取得新增范围授权。

### T-01～03 [✅ 已完成] · 2026-12-20 Spark

授权 r1 基面 1c9f15953。专树与分支同 §8 已关联，起点 063772dd8，auto-down 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9，锁 2a6e07d0255d7e11b685dd6016a8484f3cd8c5f5517281eccac931aee30c6fd6。aarch64-unknown-linux-gnu，rustc 1.100.1。材料独立登记。错开 1404、OS-103，01:47:01 至 01:47:40 边查边等。
- V-01 首开 Linux 同名测试，--exact callback_bridge::tests::win64_mixed_gp_fp_stack_userdata_trampoline exit 101，Win64 required，1 红 140 过滤，18.173s。§6 串行回放 exit 0，5/5，136 过滤，准备 6.59、执行 <0.01、总 6.634s。再加栈上 userdata 与第九浮点后 6/6，136 过滤，总 6.799s。53d5b917e 加串行锁后待冻结重核。
- V-02 提取原端口。cargo test -p ace-collections-runtime --test linux_async 受 no_std panic 限制 exit 101，0.381s。rustc --edition=2021 --test 独立编译 0.242s，执行 0.017s，原超时码 -2147483646，1 红。改由 ace-av --test linux_async 引用同一生产模块。首次路径解析失败 47.401s，修复后准备 0.35、执行 0.03、总 0.412s，1/1，exit 0，等 1404 两轮各 5s。714b406a7 使用锁中 libc 0.2.191。cargo build --locked -p ace-collections-runtime --profile runtime-dev 0.894s exit 101，arena.rs os_reserve、physical.rs 等 7 处平台缺口，交 T-05 按 1404 复核。
- stage: new · r2 · outcome: pass · next: work T-04。核 Rust 导入只填 async_completion，原 generate_shim 未发完成尾参，放开 ARM 会导致错误调用。补实际生产者、负控和 SD-02，仍是已授权 FFI-4A.3，同步完成沿 1374，Win64 与其他任务不变。

### T-04/05 合同复核

stage: new · r3 · outcome: pass · next: work。基于 r2 e20d5477e，SD-03 补现行 L-03 过期记录，V-04 补可独立核的原 SysV 对象。1404 的 11d2b3808 明确 build_direct_ac_linux_for_target 的 ARM 非空 foreign/extra_libs 不支持，运行库链须零 CRT，不能用 pthread 动态宿主代签。ARM 直接 AC 接受外部归档并提供 POSIX 宿主链接条件后由 Native/ABI 负责人复验。计划按用户指示将此项列为待验，原 AV 和 POSIX 义务不变。

### stage: work · r3 · outcome: pass · T-04/05 [✅ 已完成]

AC-01～03 本端通过，next: review。r3 合同 5f36fa702，专树同 §8，auto-down 同上。锁 SHA-256 940cb44c20a24f98b12b87740ff816140cd76f5d8412f83e4f9ada378ab88d05。首次同步守卫 clean，53d5b917e→76acb220a，714b406a7 合入 9a3fcbca9（清理多余空 test 表和 Win 专用导入），773250596→ba64cdc5e，581287fa2→8a320b082b9876acbaedef86f43db8fcfae2b2e7，非 docs 零差异。规范与路线草案 5b31c26612ef7beaa51bc521d7f14fde29d189e4。未改 1404 的平台逻辑。

- 显式准备器首试多余空 test 表 exit 101，0.015s，已修。初次三例 build 26.794s、1405 制备 0.373s。再制备 2.169+0.336s，集成 4/4，准备 16.22、执行 0.15、总 16.407s。C 直接连 POSIX 后 5/5，2.270s。新增 SysV 对象反控首轮 5/6 缺 storable 能力，3.196s。补齐后 5/6，2.925s。单例 2.711s 确认混用两端声明只报 foreign.authority。改用成对 ARM 输入后错误生成 1720B，2.641s，以上四轮均 exit 101。emit.rs 在原聚合守卫扩查回调及异步，错目标报 foreign.target，匹配对象含 twice 和五个端口符号。6/6，4.181s。关闭中快照与第 65 槽对照后 callback_bridge 7/7，7.397s。
- GNU x64 cargo build --locked -p ace-collections-runtime --profile runtime-dev --target x86_64-unknown-linux-gnu 0.944、重放 0.397s。用 sysroot 的 gcc-ld/ld.lld -static --entry=mn_coll_arena_limit，分别 --gc-sections / --no-gc-sections，0.015/0.017s，两个同步 ELF 均静态，无 pthread 依赖。cargo t --list / cargo t ace-foreign-contract auto-bindgen ace-av ace-abi ace-native --select-only / python3 -B scripts/m35_group_audit.py --out P/audit.json 为 0.251/0.061/5.230s。审计均含 mixed_split_required。沿 1403 前两整组，后三组按本机可用模块，不运行 MSVC、PE、SDK 及未准备 Windows provider。ace-spark-av 的 spark_parity_1383 未覆盖本次 FFI。
- 工作轮（debug/test，exit 0）cargo build --locked -p ace-av --example prepare_1405 --example prepare_1398 --example prepare_1403，10.487s，各 example 传新目录与 aarch64-unknown-linux-gnu，0.436/0.541/0.375s。AV_CALLBACK_FIXTURES、AV_SCALAR_FIXTURES、AV_AGG_FIXTURES 各指对应目录，RUST_MIN_STACK=16777216。cargo test --locked -p ace-av -p ace-av-core -p ace-abi --features ace-av/test-toolchain --lib --test plan1405_callbacks --test linux_async --test plan1398_dynamic_scalar --test plan1403_aggregate --test foreign_resources --test p1007_foreign_views --no-run --message-format=json-render-diagnostics 21.806s。取当次 executable --list 后逐项 --exact --nocapture。ace_av_core 列 143，callback_bridge 7、foreign_exec 24，112 非本模块未选。foreign_resources 11、p1007_foreign_views 7、ace_abi 3、1398/1403 7/4、1405 6、linux_async 1。合计 70/70，发现 0.021613s，含发现与进程清理 3.215s。新用例实耗秒（每项≤10）如下。

| 模块 | 逐例与观察 | 秒 |
|---|---|---|
| callback_bridge::linux::tests | close_during_callback_keeps_exactly_the_inflight_snapshot 关闭时仅在途持有、返回后释放，spilled_userdata_and_ninth_float 栈位置和值 55 | 0.003181、0.001411 |
| callback_bridge::tests | failed_registration、generation_change（含第65次失败）、pool_trampoline、revoked_userdata、win64_mixed 在 Linux 执行原控制 | 0.001672、0.001428、0.001519、0.001320、0.001389 |
| linux_async | terminal_states_and_reuse 见 V-02 | 0.027485 |
| plan1405_callbacks | async_terminals A/B 及最后持有，c_submission_to_posix_port 真实 C 读原子取消、重复与回收，checked_callbacks_and_close 权限、跨线程、撤销、关闭，rust_async_result_and_rejection 成功/失败/拒绝，sysv_async_object 目标与符号，typed_consumers 两个外部程序 | 0.042174、0.032133、0.097469、0.017984、0.076083、0.022399 |

V-04 临时合测树 42ea73f6285200d42749e98f2dbd9fb3aeef41a1。专树 clean 后仅临时叠加 1404 fd01cdd69e4045cbe6c6b8c340585375ca4df389，核树后已 git merge --abort，无落地。cargo build --locked --profile runtime-dev --target aarch64-unknown-linux-gnu -p ace-text-runtime -p ace-collections-runtime -p ace-sched-runtime 1.128s。该轮 libace_collections_runtime.a SHA-256 9732a1ce80976b46cb45f783558b78d50b77014a3ca638f980206dccd6bf2b0b。cc -pthread -Wl,--gc-sections 直接连库 0.084s、线程驱动 0.022s，A 等 15ms 取消字节 1，B 睡 5ms 后完成 -7/44 再重复，迟到计 2，空闲 256。cargo test --locked -p ace-native --test spark_runtime_1404 --no-run --message-format=json-render-diagnostics 21.684s。探针首次用旧 deps 目录找不到 crate 0.097s，按当轮 JSON 每件目录加 -L dependency 及 --extern 后准备 2.833s，执行 0.024s。用例以 1404 source() 的 ARM 参数传该三库、cb_c 外部描述、sysv_async_object 同源和能力，build_direct_ac_linux_for_target 返回 mn.foreign.target，未产出文件。M35_RUNTIME_DIR 和 ACE_LINUX_ELF_LINKER 指三库及 sysroot ld.lld，--ignored --test-threads=1 collection_ 实跑 2/2，10 过滤，0.343s。D-1405-01 仍待。等待另计，包含 1404、OS-103、Notes 009，轮询累计 15+55+20+5+45+10+10+55+35 秒，部分与文档重叠。

### 里程碑双端交接 · M3.5 · auto-lang/1405-m35-linux-ffi-callback-async.md@r3

revision=8a320b082b9876acbaedef86f43db8fcfae2b2e7，adopted 见 T-07。锁、依赖及 Spark 结果同上，crates/av/tests/plan1405 五件和 examples/prepare_1405.rs 组合 BLAKE3 5b2ecaddc82e561e5ccef6eaa02ace85bb140a255362275967d773184e34fdf0。源码、特性、目标、工具、锁或制备变化须重建。异常隔离整件，记录失败和具体环境，回退 5f36fa702 的 S4b 同步入口并停用新形状。常规集中待验不阻本案，签收前交 W4。
- item=1405-win，owner=W2 Lang-1400，Windows-native MSVC x64 提前与冻结，NOT_RUN。按 Windows 原准备运行 cargo t ace-foreign-contract auto-bindgen ace-av ace-abi ace-native，核 1309、1310、1311、1373/74 Win64 回调、64 槽、SRWLOCK 终态与拒绝释放、PE 和 DLL 旧控制。1402 单独签收。Windows 不跑 Linux/WSL。
- item=1405-gnu，owner=OS-102 V-09，Aunix-x64-CLI 集中，NOT_RUN。按 1398 归档 §9 GNU 步骤用 Zig 0.17.1，X1 指纹 a605934d470ff7bd857a610c0b740f395f6de2e5f99a6e43b0cab7587f53c6c8，目标 x86_64-linux-gnu.2.42。宿主构建 prepare_1405，替换示例名与产物路径，用 --test plan1405_callbacks --test linux_async 取两个当轮 runner，--target x86_64-unknown-linux-gnu --no-run。首制备 43.995s，更新至 6+1 后 16.098s，零执行。B/A 核同版包外清单、两个 runner 与完整目录，uname、readelf -hW -lW -dW -VW、ldd，ELF64 LE 62，解释器 /lib64/ld-linux-x86-64.so.2，两个 runner 最高 GLIBC 2.39，C 2.36，Rust 2.34，消费者按 $ORIGIN 找库。设置独立 TMPDIR、RUST_MIN_STACK=16777216、AV_CALLBACK_FIXTURES 指收件目录，两个 runner 各 --list 后 --test-threads=1 --nocapture。期望 6+1 全过，C→Rust、Rust→C 各三值 6.5/63/45，旧 token 为 i32::MIN，A 999 丢弃、B 44 只发布一次，取消后晚到释放最后持有，端口回 256。SysV 对象不算 AC 实链。
- 工作轮核对两端 13+13 件和 ELF 身份，另核 1398/1403 的 17+13 件。SHA-256 如下。

| 文件 | Spark | GNU x64 |
|---|---|---|
| plan1405_callbacks | be98047b7f96f757248ad5bcf00d09541820305e66f3c25dff393e4745fd18e9 | 94f09069c4fc19782ec3e7816cbc892cf32f6fa7b45cb08e24ca682555c2e629 |
| linux_async | f08d3460a789f87ce1cdaab71b016f1865e3c56a966338437c66045c5dadd6ed | 1d33d3322b954f0cf28e6a1d085724fe7de2db251330a1d871dce42bffb7513f |
| fixture.json | 11114c4a134e93ddd98a69355eaff07c24ee5fce264650f5a71e06a71f228c2a | 94c4224d1e2e1b5d212026e7699ffebdb47c1ee0fda038c9b6be174844bf5bc4 |
| libcb_c.so | a6a1ccdb91e2d200f63aecc130c33012f9dec8c3419e6fbecd6e36c210f0d421 | 4c6bd80ecc06f6bcdac26c4e776221e980c85060ac7db267669b18b1e1262724 |
| out/libcb_r.so | 5dd1e59fe4f0481f0adb356ec9cf3eab5106afaf63a50b1b2163b9e88756a2b2 | 6dd034102419b88f00f26a97db75a86e6bda85a6971e784568277ba676bfd13f |
| from_rust | c50c38b163c269897838d356e79afef439ed36e18985a0c6d435af720e83e473 | 49e008a9322c7d8b7451440afd8b71851b23d23317cbe8749f4447ed702b9891 |
| out/from_c | 0a14154c37d008aef3aaf925197e4d73bb6393f0e3cca4165518bf919428f764 | 30d939b0ccfa58948964127527975c0c35984f9e380b40d6bfd69e37fa0d6a93 |

### stage: review · r3 · outcome: pass · T-06 [✅ 已完成]

review_scope: final · AC-04 · next: merge。见[复审](../../reviews/plan-1405.md)，文档 b04d66b2c。专树同步 52e8a622d 前后守卫 clean，range-diff 5/5 等价，8a320b082 → 5d8b3978a，5b31c2661 → e0e8442f3，无非 docs 差异。复核 14/14、错件反控、关键路径及交接，0.608s，nm 0.120s。冻结门待 T-07。

### stage: merge · r3 · AC-05 · 2026-12-20

主检出 995184c03 已 reviewed。实施专树两次同步至 995184c03、83b481318，均前后 clean、range-diff 6/6 等价，5d8b3978a → f79dddd91 → b9d9984ab41727337b38da9ecac9d4a9cbc3635e，e0e8442f3 → 1d5e5fb01 → 251b614dd，b04d66b2c → 8fc91a24b → e41242277ee96a5297e13829713b84663fca33bf。两次同步仅主线 1404/1406 计划簿记，8a320b082 至最终所有非 docs、依赖、锁、配置、工具、用例及特性不变。短锁内 git merge --ff-only 采用 e41242277。SD-01/02/03 与复审 SHA-256 前缀 ec807df65e6a、02db48c587d1、b883b6c438ec、38546a85f236，逐字节一致。两端用该采用提交按 §9 同源复建。见[报告](../../reports/plan-1405.md)，未推送。另核 1404 修复 79af3e31e → 510efadfe 只改标准库包准入与对应控制，不改合测的运行库和 build_direct_ac_linux_for_target 外部声明拒绝路径。该案在途，合入后由后落地方核组合。

| 冻结门，去重 247 过 | 选择、执行与排除 | 准备 / 发现 / 执行 / 总秒 |
|---|---|---|
| cargo t ace-foreign-contract auto-bindgen --prepare-only --out P/prep-g1，随后 --run-prepared P/prep-g1/prepared.json --out P/res-g1 | 69/69、48/48，源指纹相同，逐例 event=ok，child_validation.valid，空 excluded、not_run、native_unselected、errors，gate_passed。results SHA-256 a7ac65390da6be16d66348455cd71ac397da411329c706c8517cb725aa98661a | 8.295 含发现 / 0.794（调用 0.310、0.225） / 9.089 |
| §9 工作轮 AV、ABI、1398/1403、1405 | 同输入 70/70，重用逐例及制备，原 112 项非模块过滤。复审重放不重计。GNU 交叉制备不算执行 | 11.839+21.806 / 0.021613 / 含发现 3.215 / 36.860 |
| cargo test --locked -p ace-native --lib --test spark_object_1390 --no-run --message-format=json-render-diagnostics | 当轮 profile.test=true，--list 后 --test-threads=3 --skip closures_incremental::tests::audit1027_utf_02。对象 5/5、lib 列 57 过 54、1 Windows SDK 未选、2 ignore。再以 sysroot ld.lld 跑 --ignored plan1385_v04_real_linked_elf_audit_and_publish_explicit 1/1。余 PLAN1385_LEGACY_STORE 专项未跑 | 14.463 / 0.006986 / 0.98、0.37、0.14 / 16.001 |

测试清理含进程内，其余随 T-07。等待 1406、Notes、1404 另计 20+55+55+33s，部分与簿记重叠。Native 辅助脚本首轮把非测试目标 runtime-warm 当作可列测试的程序，--list 误触其默认 runtime-release Windows 准备，0.724s exit 1，MSVC 目标缺 core，三库未产出。这轮不计通过，未复用该缓存。限定 profile.test 和两个 target 名后按上表完成，测试均 debug/test。归档时 6/7，待实际清理。

批量台账 covered_commit=f9486f37，1380/1390 已交 Windows 主检出，1400 尚未交付。1405 非十号，无新增里程碑触发，未跑全批、未推移收据。W2、OS-102、D-1405-01 继续按原分工。

### T-07 [✅ 已完成] · outcome: pass · 7/7

归档 38566b9d6，前后 19 个相关链接与锚点通过（0.033、0.052s）。归档及删除前核分支祖先、两树注册与清洁、材料登记、所有者、父链与实际路径。Spark 无 Windows D 盘及 pwsh，沿 1398/1403 本机等价守卫 scripts/check-junctions.sh、全深度链接扫描、findmnt 及 /proc 的 cwd/exe/fd/maps。预演查到本案等待中的 bash PID 3947299，未删除。进程结束后两次 clean，无链接、子挂载或可见占用。受保护进程为 systemd、sshd、ssh-agent、(sd-pam)、sd_espeak-ng-mb。

- /home/zpm/.codex/worktrees/lang-1405/auto-lang 含默认 target、runtime-dev、两 GNU 目标、误选工具留下的 runtime-release / x86_64-pc-windows-msvc 失败缓存、固定组与驱动缓存。40061 文件、17075558555 字节，3.0059s。
- 同组 /home/zpm/.codex/worktrees/lang-1405/auto-down 为只读 detached，1376 文件、27489546 字节，0.0419s。均 git worktree remove，已删 plan-1405-dev 和空组目录。
- /home/zpm/autostack/plan-artifacts/plan-1405 含 auto-lang 下 tmp、arm/arm2/arm3、ag-arm3、sc-arm3、stale、x1 与缓存、sysv1/2、prep-g1、res-g1、探针、静态 ELF、收据和脚本。1133 文件、278889028 字节，0.0763s。归属对账后已移除，登记 deleted、无持有。无额外外置 target、安装、消费或投放。未动 1404、1406、OS-100 及 Notes 的树和登记。批量触发条件不变。

## 10. 待澄清事项

1404 交付前不假定 AC 可用。改变线程、ABI 或 provider 停用承诺须另议。
