## D-1537-01 · Rust AV 既有检查允许任务内二元运算读取未初始化槽（OPEN，2026-12-30）

- **归属**　Rust AV 验证器。PLAN-1537 仅改纯 Auto AAV 受检等待，未更改既有 Rust 判据。
- **复现**　在 Spark aarch64 的原例 460（ABC SHA-256 `ecd40164fc30f0682dc59394898d7873fbeadb3ed68eff72c0b37d5631c02ba3`）上逐项改写小端 u32，按原格式重算帧。偏移 383 置 0/1/3/4，390 置 0/1/2/4，404 或 408 置 1/4。前两组使任务体原操作数失去定义，后两组直接改变二元运算的源槽。Rust Verify 仍接受全部 12 项，执行返回 36 或 6。例见 `tests/m9/product/1537/replay.py` 的 `task.bin-uninitialized`。AAV 在执行前以 `abc.verify.scheduler-uninitialized` 拒绝，保持严格检查。
- **补充差异**　原 460 在偏移 260 即 BorrowEnd 后插入 StrLen（目标 5、视图 6）并对齐指令数及帧，Rust 仍能返回 42。另一形态为源码重降到 986 B 的同步 Borrow 闭包，覆盖其 Str 来源时 Rust 仅在执行期报告 InvalidHandle。AAV 均提前拒绝。由 Rust AV 负责人同时核定视图末用和捕获期间写入。
- **关闭条件**　Rust AV 独立补齐二元运算的定义使用检查，复验上述 12 例与 460 合法原例、同步借用及分支控制，确认无过度拒绝。禁止将上述实测返回值作为成功期望。

## D-1532-01 · Spark 主检出 `fixed-tests.py all` 3 项既非 PLAN-1532 触面导致的前置失败（OPEN，2026-12-30，PLAN-1532 Station E 登记）

在 `auto-lang@cb0a036d0a5a5a06720e992f0a5eacd1c185b3f2` 上执行 Spark ARM64 主检出单实例 `fixed-tests.py all`（`208.148s`）共 **32/35 组 PASS**（`infra-meter` `NOT_APPLICABLE`），下列 3 项失败均不涉及 `PLAN-1526`/`PLAN-1531`/`PLAN-1532` 改动文件，按诚实边界保留 `OPEN`、未作静默豁免或改绿：

- **`a2r-std`（121/122）**：`fs::plan1413_fs_tests::file_identity_distinguishes_same_bytes_same_mtime_recreate`（`crates/a2r-std/src/fs.rs:1195`）——Linux ext4 在同一毫秒内 unlink+recreate 复用了 inode `1bc4736` 与时间戳 `6b34ab75:ebb1f32`。
- **`auto-test-cases`（32/46）**：两处既有的过期固定 SHA-256 常量——`crates/core/src/source/mod.rs`（`aac_baseline`，9 例：期望 `A1CD2F97B0339B95`，实际 `450b2bad9d37b515...`）与 `docs/specs/ace-migration/m2-metaprogramming.md`（`obligation_ledger`，5 例：期望 `5add4013b1c982ba`，实际 `a74010ab320ef973`）。
- **`web-delivery-controls`（18/19）**：`test_combined_migration_requires_all_current_passes`——Spark 本地 git 对象库缺少历史提交 `e45399a633a1dcf74f70943cf2d2c663791589a6`（Windows 存在）。

owner：`a2r-std` / `auto-test-cases` / Spark 仓历史维护方。关闭条件：修正 ext4 同毫秒 inode 复用测试假设、在对应所属计划刷新或对齐过期摘要常量、将缺失历史提交对象同步至 Spark 后，在 Spark 复跑 `fixed-tests.py all` 达到 35/35。

## D-1532-02 · `ace-abi__test_conformance` 在无 `rustc` 的 Aunix 来宾内仅 1/10 可脱机运行（OPEN，2026-12-30，PLAN-1532 Station D 登记）

`3162a96650` 修复后，`ace-abi --test conformance` 的 Linux x64 交叉编译 0 错误，`ace-abi__lib_ace_abi` 在 VMware Aunix x64 实跑 **3/3 PASS**，`v02_regex_match_a2r` 通过 **1/10**；其余 9/10 在无 `rustc` 的 Aunix 来宾内无法脱机通过：2/10 需调用宿主 `rustc`，7/10 试图写入编译期固化的 `CARGO_MANIFEST_DIR/../../target/p1195_*` 并触发 `PermissionDenied`。

owner：`ace-abi` 测试夹具维护方。关闭条件：将临时输出目录改为可重定位路径（`AUTO_PLAN_ARTIFACTS` / `TEMP`），并为无 `rustc` 来宾二进制清晰门控宿主 `rustc` 用例。

## D-1435-01 · `ace-syntax-grammar` 多子步 `opt`/`many` 静默截断与 `FirstSets` 忽略可空前缀（CLOSED，2026-12-23，PLAN-1436）

`crates/syntax-grammar/src/lib.rs:1062-1071` 在解析多子步 `opt { a b c }` / `many { a b c }` 时仅保留最后一个子节点 `c`；`crates/syntax-runtime/src/parse/mod.rs:274-348` `FirstSets::compute` 未穿透 `opt`/`many` 可空前缀，且零子可空规则在 pending trivia 之后分配 epsilon 节点会触发 `leaf gap/overlap`。Wave VII-C 全部 7 套语法已通过单子步规则抽离、非空辅助规则与显式前缀分支干净规避。owner：`ace-syntax-grammar` / `ace-syntax-runtime`。

- **关闭记录（2026-12-23，PLAN-1436，提交 `d51298ef65` / `e0ed4efab2`）**：`crates/syntax-grammar/src/lib.rs` 改为递归 `parse_steps_node`（单子步保持零合成规则，多子步脱糖为 `__group_{parent}_{idx}` 并受 `check_grammar` 校验）；`crates/syntax-runtime/src/parse/mod.rs` `FirstSets::compute` 穿透 `Repeat::{Optional,ZeroOrMore,ListPlain,ListNewline}` 且 `alloc_node` 空产生式锚定在 `self.pending` 之前。新增 3 条回归单测全绿：`d1435_01_multi_child_opt_and_many_desugar_and_nest`、`d1435_01_first_sets_penetrates_nullable_repeat_prefix`、`d1435_01_empty_production_with_pending_trivia_is_lossless`；`ace-syntax` 187/187、`ace-core --test conformance` 1263/1263、`auto-parser-core` 23/23、`plan005`/`007`/`008`/`023`/`024`/`025` 全绿。

## D-1435-02 · `ace-syntax-runtime` 非终结符声明在 EOF 嫁接时偶发与 fresh 树分叉（CLOSED，2026-12-23，PLAN-1436）

当 `\n` 归入 `ws` trivia 且文件末尾顶层声明以无闭合终结符的开放 `many { ... }` 结尾（如 `return M\n` 或 `var f = 7\n`）时，增量声明嫁接后与 fresh 全量解析 canonical 树不一致。Wave VII-C 中 `lua/grammar.at` 已通过显式 `nl` token（配合 `table-ctor`/`paren-group`）干净规避并通过 `plan025` 全量一致性门禁。owner：`ace-syntax-runtime`。

- **关闭记录（2026-12-23，PLAN-1436，提交 `d51298ef65` / `e0ed4efab2`）**：`crates/syntax-runtime/src/edit/mod.rs` 新增迭代辅助 `last_token_leaf_end`，嫁接相交判定与 `token_span_for` 均使用含前导/尾随 trivia 的 `[cover_start, cover_end)`；`crates/syntax-runtime/src/parse/mod.rs` `end_list_step` EOF 尾随 trivia flush 限定 `self.stack.len() == 1`。新增回归单测 `d1435_02_eof_open_many_decl_graft_matches_fresh`（顶部编辑 + EOF 追加双路径）全绿；`ace-syntax` 187/187、`ace-core --test conformance` 1263/1263、`auto-parser-core` 23/23、`plan005`/`007`/`008`/`023`/`024`/`025` 全绿。

## D-1401-01 · Windows 没有「打包 → 验包 → 从包启动」链路（OPEN，2026-12-22，PLAN-1401 收尾登记）



`emit-aunix-a2r-app` 只有 `aunix-x86_64` 与 `spark-arm64-dev` 两个包目标，`launch-dev` 仅启动后者（plan271 原文：强校验 `linux/aarch64` 宿主，Spark 原生实施）。Windows x64 目前只有开发态入口（`auto run -r av`、`auto-ui-tool run-vm`）。用户 2026-12-22 裁定：`launch-dev` 在 Windows 上无需支持，拒宿主为预期行为，[1401](archive/1401-m35-windows-milestone-signoff.md) 的 `plan271` Windows-native 键据此记通过；本条仅登记缺口，是否立计划由用户决定。owner 为 auto-ui 打包与启动器。



## D-1401-02 · Notes 标题框与搜索框逐字输入只保留末字（OPEN，2026-12-22，PLAN-1401 收尾登记）



合成逐字符输入（`WM_KEYDOWN VK_PACKET` + `WM_CHAR`）下，标题框与搜索框只保留最后一个字符（「中文笔记」→「记」），正文编辑器正常。用户以真实输入法手工验证组合输入通过（`Notes-009` 据此记通过），真实键盘下是否复现待责任仓判断。owner 为 auto-notes / auto-ui。



## D-1401-03 · auto-ui 工具的 web 源随二进制所在分组解析，共用 target 目录会静默串组（OPEN，2026-12-22，PLAN-1401 收尾登记）



`auto-ui-tool.exe` 把 `auto-web` 解析到**工具二进制编译时所在分组**的兄弟仓，而语言源按项目目录向上查找；两者不同组时各带一份 `auto-web-contract`，合并后端 cargo 报 `links` 冲突。显式 `AUTO_LANG_ROOT` / `AUTO_WEB_SOURCE_ROOT` 在真实启动路径上不改变这一结果。复现：以其他分组源码编出的工具（如 `.wt/edit-034`）启动主检出的 Notes，`rust-workspace/Cargo.toml` 的 `auto-web` 指向 `../../.wt/edit-034/auto-web`。关闭条件：web 源与语言源强制同组并在不一致时具名拒绝，或显式环境变量生效。owner 为 auto-ui-tools / auto-generation-core。



## D-1401-04 · plan271 `v04_v06` 断言未按宿主条件化（OPEN，2026-12-22，PLAN-1401 T-05 交办）



`plan271_spark_a2r_package` 的 `v04_v06` 在 Windows 上四例 `launch-dev` 均非零退出且零 spawn，但错架构一例先命中 `host must be linux/aarch64` 宿主门而非 `EM_AARCH64`，使断言红。按宿主条件化断言后关闭。owner 为 auto-ui。

## D-1407-01 · Spark 的文本视图与 Python 帧（CLOSED，2026-12-20，PLAN-1412）

S3e 的 AV 实跑中，1093 Rust 文本视图三键、Python 帧 67 键在 foreign.manifest 被拒，C 两键在生成 manual 时被拒。当前 ARM64 合同只接已核资源签名，不能改标 SysV 绕过。A2R 的三条 1093 Rust 声明在 load_prepared_foreign 只识别 x86 GNU 和 Win64 F0，ARM 描述落入 Win64 目标不匹配。用 scripts/spark_parity.py language 追加 --case av.parity.1093.rust-length-not-strlen --case av.parity.1093.explicit-c-library --case py.float-args.1129.torch-lr-computed 复现。owner 为 ABI、AV 与 A2R。待审定借用视图和帧签名、验证目标准入、真实调用及寿命，再以完整 72 个 AV 与 3 个 A2R 原始业务或诊断预期复核。旧 x86 已验结果不受此 ARM 缺口影响。

- **关闭记录（2026-12-20，PLAN-1412，提交 `c1752a96827a3b0516f83657cec3bc3961f1be27`）**：`crates/foreign-contract/src/resource.rs` 新增 `is_aapcs64_borrowed_text_or_frame()`，`manual.rs` 纳入 AAPCS64 校验（保留 `OutBytes`/`Handle`/`ViewBytes`/异步 `ViewText` 与 `(LINUX_ARM_TARGET, "sysv64")` 拒绝），`a2x-worker.rs` 与 `foreign_source.rs` 补 `LINUX_ARM_TARGET` 映射。Spark 全量 `scripts/spark_parity.py language`（`465.27s`，隔离 venv `numpy==2.2.6` + `torch==2.7.1+cpu`）实测：**A2R 670/670 PASS（0 FAIL，关闭 3/3）**；**AV 747 PASS / 6 FAIL（关闭 66/72）**，余下 6 项（`py.float-args.1129.{order-and-once,negated-operands,sqrt-runtime-negative,sqrt-uncaught,sqrt-nested-first,sqrt-nested-shifted}`）全部仅为宿主 CPython 3.12.3 与 CPython 3.14 的 `math.sqrt` `ValueError` 文案差异（`math domain error` vs `expected a nonnegative input, got -4.0`），全部 Rust/C/Python FFI 与 `torch`/`numpy` 调用均在 ARM64 实际执行无 ABI/运行时故障。

## D-1407-02 · ARM64 静态 AC 的 1093 外部接口（CLOSED，2026-12-20，PLAN-1412）

五个 av.parity.1093.* 的 ac-direct RUN 均在 build_source 触发 mn.foreign.target，尚未到真实调用或源诊断。复现同上，尤其保留 rust-missing-capability 及 c-header-spelling-rejected。owner 为 Native 与 ABI。待审定目标外部库和零 CRT 边界，验错机器、授权与错误码、同源值和旧件恢复后按原五键关闭。与 D-1405-01 的异步端口分列。

- **关闭记录（2026-12-20，PLAN-1412，提交 `c1752a96827a3b0516f83657cec3bc3961f1be27`）**：`crates/text-runtime/src/freestanding_memory.rs` 新增 freestanding `strlen`；`emit.rs::emit_arm_language_unit` 透传 `Option<&AdmittedForeign>`；`link_driver.rs::ArmRuntime::Language` 支持 `extra_libs` 与 `allow_multiple_definition` 并执行成员架构校验、字节预算、暂存清理与旧件回滚；`linux_lang.rs` 移除 ARM64 一刀切拒绝，改为按 `ProviderAbi` 校验目标与归档机器；`scripts/spark_parity.py` 制备 `libparity1093_c.a` 与 `panic=abort` release `libf0_text_provider.a`。Spark 全量 `scripts/spark_parity.py language` 实测：**ac-direct 636/636 PASS（0 FAIL，115 SKIP，关闭全部 5/5 `av.parity.1093.*` 含 `rust-missing-capability` 与 `c-header-spelling-rejected`）**，单测 `arm64_extra_archive_rejects_wrong_machine_and_preserves_previous_elf` 覆盖错机器归档拒绝与旧 ELF 保真。与保持 `OPEN` 的 `D-1405-01` 分列。

## D-1405-01 · Linux 直接 AC 异步端口链接（CLOSED，2026-12-26，PLAN-1479 + PLAN-1480）

[1405](archive/1405-m35-linux-ffi-callback-async.md) 的受检 SysV 对象导入 ace_async_port_wait 等符号。S3d 的 ARM64 直接 AC 静态入口拒绝外部归档，零 CRT 链接没有 pthread 宿主。不能用 AV 或单独端口对照替签。owner 为 Native 与 ABI 负责人。关闭条件为目标核准外部归档及同步原语链接路线后，以受检 AC 程序实链同版运行库和真实 provider，核机器、依赖、等待、拒绝和回收。语言级取消和有限等待沿 L-06 单列。

- **关闭记录（2026-12-26，PLAN-1479 `240ef02597` + PLAN-1480 `bdec3969da`/`fba6c5de99`，独立复审核准 `0c1a11c8fb` [plan-1480.md](../reviews/plan-1480.md)）**：
  - [PLAN-1471](../reports/plan-1471.md) 定位全部三层阻断后，[PLAN-1479](../reports/plan-1479.md)（路线 A）落地零 CRT `crates/collections-runtime/src/async_port/linux_arm64.rs`（裸 `futex` + `CLOCK_MONOTONIC`，`nm -u` 确认零 POSIX/pthread/libc 导入）、ARM64 非返回失败出口 `ace_foreign_fail(i32) -> !`、`linux_lang`/`link_driver` 异步车道与防运行库冒充/拒 `pthread` 归档准入；[PLAN-1480](../reports/plan-1480.md) 将 `CancelScope` 单调截止与取消传播接入 `crates/native/src/lower.rs` 及 64 槽代次受检等待表，并修复提交前并发取消的取消指针与 `abort_submit` 槽位回收。
  - 同版 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）受检直接 AC 零 CRT 静态 ELF（`readelf` 核验零 `PT_INTERP`、零动态段）实链通过 `m6-async-probe run --require-static --scope-cases` 全部项：同步对照 `7`、即时 `twice(18,2.5)=45`/`twice(20,2.5)=50`、可控提交后延迟门闩（`observed_parked=1`、`256->255->999->256`）、有限超时（`-11`）、在途独立取消（`-18`、`cancel_flag 0->1`）、提交前零外调、双完成仅发布 `42`、拒绝提交 `-7` 立即释放、旧 A `999` 不污染复用新槽 B `44`、错机器 `EM_X86_64`/缺能力/换库/冒充/pthread 负控均拒且旧 ELF 复跑 `7` 与恢复 `45`、终态 `free_final=256`/`live_scopes=0`。`L-04`（A2R/A2C `GeneralCallback`）与 `L-06` 剩余面（A2C 及多异步 `select`/调度器）按规范独立维持登记，未随本债务一并关闭。

## D-1398-01 · Spark 的 Small3 按值返回（CLOSED，2026-12-20，S4b / FFI-4A.2）

[1398 归档](archive/1398-m35-linux-ffi-scalar-provider.md) 的基面 6fa63e219 与落地候选同红。Linux AArch64 上运行 `cargo test --locked -p ace-av-core --lib ffi_2a_repr_c_struct_and_enum_dynamic_dispatch_and_boundaries`，三字节结构体期望 [11,22,33]，实际 [0,0,0]。旧路径按 Win64 使用间接传参和隐藏结果指针。新 AAPCS64 provider 在准入时只接同步标量。S4b 按目标核对聚合参数及返回，以原例和同原型 C/Rust 实际调用通过为关闭条件。

[1403 回归](../reports/plan-1403.md) 在 0bedbfe0d 原样复现。156a1e35e 依目标分类，Spark 原例、受检 Auto 源及表调用两库、C↔Rust 独立消费者均返回 [11,22,33]。本条按 ARM64 实测关闭。OS-102 和 W2 的实机验收仍各自独立。

## D-1368-01 — `avrs_l1_full.case.ad` 与 `avrs_stdlib_1114.rs` 对 `clock_ms_lo` 低 32 位时间戳假设有符号正值（CLOSED，2026-12-17，PLAN-1373）

`stdlib/ace/avrs/time.rs.at::clock_ms_lo` 返回 `(ms_since_epoch(clock.born) as u32 as i32)`（Unix 纪元毫秒的低 32 位有符号切片，每 49.7 天周期中有 24.85 天最高位为 1、呈负 `i32` 值；实测 `ms=1797485367640` 时 `lo=-2105929384`）。`crates/auto-lang/test/cases/stdlib/ffi/avrs_l1_full.case.ad:42`（`lo <= 0 || hi <= 0` 返回 `-8`，导致 `ace-stdlib-full` 中 `ace-abi::conformance stdlib_autodown_ffi_1293::stdlib_autodown_ffi_1293_exec` 在该半周期稳定 `I32(-8)` 失败）与 `crates/abi/tests/cases/avrs_stdlib_1114.rs:390`（`if lo > 0`）均假设低 32 位有符号为正。owner：`A08` / `PLAN-1293` AV/Rust FFI 用例维护方。关闭条件：按无符号或 64 位组合非零语义（如仅判 `hi <= 0 || (lo == 0 && hi == 0)` 或单独单调差值）修正上述两处时间窗口断言，并在双半周期复验 `ace-stdlib-full` `23/23 PASS`。来源：PLAN-1368 T-05/§9。
- **关闭记录（2026-12-17，PLAN-1373，提交 `ff30b1d181`）**：两处判断改为只按高字 `hi > 0` 与成功 `clock_close` 校验，低字允许全部位型；`avrs_l1_full.case.ad` 与 `avrs_stdlib_1114.rs` 均从原 Auto 源只替换两处读数做固定输入（`hi=1` 的 `lo`=0、1、2147483647、-2147483648、-1，Rust 按 `((hi as u32 as u64)<<32)|(lo as u32 as u64)` 复原并对照 4294967296/4294967297/6442450943/6442450944/8589934591），负半周期实测 1293/9140；`(0,0)` 和负高字仍拒绝，真实 provider/close/后续逻辑保留。完整组证据见 PLAN-1373 §9。

## D-1375-01 — legacy-map 的 30 条目标不是公共 Case 键，且表含内嵌换行/混合状态列（OPEN，2026-12-18，PLAN-1375 T-02 清点）

`crates/auto-lang/test/cases/language/migration/legacy-map.tsv`（SHA-256 `3a0c303bbc93ab0e5196240e2459765f5e1bef36687c5f1b1cf1070bb283f5e5`，A01/W3/当前基点相同）的 572 条非注释物理行里，4 条记录（首行 102/116/120/123）在旧 oracle/reason 内嵌原始换行，朴素逐行 TSV 只得到 14 个不足 12 列的片段；重拼后是 562 条 12 列逻辑记录。末列有时是 `mapped`/`research-hold` 等分类、有时是 `T-0x/T-0y` 任务戳，真正分类以 `reason` 前缀为准；这不是可直接机器解析的稳定 schema。562 条旧身份键无重复且旧 ID/check 均非空，490 条的 `canonical_case_id` 能直接命中 W3 公共 inventory；**30 条**指向真实 Rust AV conformance 模块（`av.parity.1131.public-types`×14、`av.parity.1121.map-set`×15、`av.parity.1120.generic-list-hof`×1）而非 `language.suite` 的 Case/check 键，另外 42 条是非单目标占位（`-`×30、`av`×1、描述性文案×11）。旧路径 17 条仍在 A01 树内，余 545 中 530 条可在 PLAN-1318 退役前父树 `c5bdd80c9381844874e4d4e36fd7029acb627337` 找到，剩 15 条找不到（8 条 `legacy L-*` 文档标签、7 条早先被改名/退役的路径）。**owner**：AV/A05 测试语料维护者。**关闭条件**：逐条裁定 30 个非公共目标（给公共 Case/check 映射，或明写 Rust-AV-only/人工 lookup 并保旧 ID）；明确 multiline/混合状态列的编码或提供稳定审计入口，确保原始 oracle/旧 ID 不丢。1375 不重写旧 oracle、不把 Rust 测试冒充公共检查；此债仅 traceability，当前不得计 30 行为公共 PASS。证据：`D:/autostack/plan-artifacts/plan-1375/auto-lang/t02-01/legacy-map-audit.json`（合并前折叠）。

## D-1375-02 — Gen1 标量浮点取余的 `fmod/fmodf` 支持库未被链接（CLOSED，2026-12-27，PLAN-1501）

`gen1_cl_matrix_replay` 在最终 A08 候选上首跑：必验 752，PASS 552 / FAIL 50 / named_gap 147 / adapter_error 3 / no_paired_av_check 69。其中 `av.parity.1358.float-nan-signed-zero-and-trunc`、`av.parity.1358.nan-to-int-trap` 两条在 `gen1.link` 报 `undefined symbol: fmod`/`fmodf`；`ACE_AAC_TEXT_LIB` 对应 `ac_text_runtime.lib` 已证实导出 `fmod`/`fmodf`（llvm-nm 显示 T fmod/T fmodf，库 SHA-256 `d8aa16cf…`），但这两例的 bridge 返回标量 `NativeRuntime::None`，`gen1-worker` 的 `native_runtime_libraries(None)` 返回空表，因而没有链接提供该符号的文本运行时；native lowering 仍为标量 float `%` 发 fmod import。第三例 `legacy.99_idiom2.m07_ext_method` 的 compile 8.499s 超时在单文件隔离重放 63/63 PASS 中恢复 PASS，属负载瞬时首败，保留原记录、不计产品缺陷。

- **关闭记录（2026-12-27，PLAN-1501，提交 `87187dbd61` / 复审 `ecca812cbd`）**：`crates/native/src/{emit.rs,linux_lang.rs,lower.rs}` 与 `crates/text-runtime/src/lib.rs` 在 AArch64 原生标量/浮点降层自动检测 `ac_rt_*` / `fmod` / `fmodf` 符号并链接 `NativeRuntime::Text`；Spark ARM64 全量 `gen1_cl_matrix_replay` 独立复跑实证 `float-boundaries.case.ad` **5/5 PASS**、`gen1.link.fmod = 0`（Windows 跨端回签随 M8.5 复核）。

**处置（不是把缺口改绿）**：PLAN-1375 提交 `9615f627ea` 只在 `crates/auto-test-cases/src/ac_gen1.rs` 将该 `gen1.link`/fmod 缺符号分类为有 owner 的 `named_gap`（family `runtime`, code `gen1.link.fmod`, owner `PLAN-1142`），并加单测；它仍是非 PASS 缺口，不修语言实现或运行时。首跑原始 receipt 与 rows 保留在 `D:/autostack/plan-artifacts/plan-1375/auto-lang/t04-01/prefreeze-dabf7/gen1-run-01/current`。**owner**：AAC Gen1 native lane / PLAN-1142、M7 后继。**关闭条件**：为标量 float `%` 的 fmod/fmodf import 链接正确支持库或生成不依赖 fmod 的等价实现，以原 752 必验重放两行取得真实 PASS/FAIL 且不再需要此 named gap，并更新回执与矩阵；不得通过改 oracle 或提升为 PASS 关闭。

## D-1361-01 — `case-a2r-owned-temporaries-931` 的 `a2x-emit` 金样 `a2x_runtime.rs`/`manifest.json` 在主分支既有漂移（OPEN，2026-12-16，PLAN-1361 核实）

在未触碰 `crates/a2x-rust/src/rt.rs` 与 `golden-*-931/` 的提交基线上运行 `cargo t case-a2r-owned-temporaries-931`（5/5 `FAIL` on `a2x-emit`）：5 个用例的 `main.rs` 与 `generated.rs` SHA-256 与 `golden-*-931/manifest.json` 逐字节一致，仅 `a2x_runtime.rs`（7,216 B 扩至 22,975 B，字节 308 起漂移）与 `manifest.json` 失配。`git log` 确认主线 `6c065182ac` / `0dd7f87635`（2026-12-10）向 `rt.rs` 追加 688 行（`auto.http`/`auto.json`/clipboard 等）时未同步刷新 `PLAN-931` `record-text` 黄金包；同期 `cargo t ace-a2x` 中的 `a2r_owned_temporaries_931` Rust 套件（710/710）全绿。owner：A2R `rt.rs` 与 `931` 金样维护方。关闭条件：裁定 `record-text` 是否过滤无关运行时注入或按冻结语义同步更新 `golden-*-931` 并实跑 `case-a2r-owned-temporaries-931` `5/5 PASS`。来源：PLAN-1361 §7/§9。
- **PLAN-1375 T-03 复验（2026-12-18，仍 OPEN；原组仍 5/5 FAIL）**：在 `plan-1375-dev`（source_state `30367a6a…`）准备 `case-a2r-owned-temporaries-931`（prepare 493.899s），`--run-prepared` 退出 1，执行 5 条全部 FAIL，首败与重放同源。逐案核对保留 actual 与五个 `golden-*-931`：5/5 `main.rs` SHA-256 `e5c9df91…` 与各自 `generated.rs` 逐字节等于金样；5/5 `a2x_runtime.rs` actual 22,975 B、SHA-256 `1400e697…` 对 golden 7,216 B、`7ba09969…`，首个差异 byte 308；5/5 `manifest.json` 仅 `files[a2x_runtime.rs].sha256` 一项随运行时实际摘要变（其它字段全同）。故本轮把 D-1361-01 的分界复证到“发射主体未漂、共享附加运行时+其 manifest 登记漂移”，非 931 快照主体或旧编译产物。`ace-a2x` Rust 套件本轮未重跑，不把既往 710/710 充作本轮通过；未改金样、门槛或 `rt.rs`。**决定仍需 A2R `rt.rs`/金样维护方**：选择过滤无关运行时注入或按冻结语义刷新金样并独立实跑 5/5 PASS（若刷新，须记录来源与影响）。证据 `D:/autostack/plan-artifacts/plan-1375/auto-lang/t03-01/run-01/{final,931-replay-summary.json}`（合并前折叠）。

## D-1351-02 — `sys973_v03_process_spawn_capture_timeout_exit` 在进程创建延迟尖峰下间歇报墙钟超预算（OPEN，2026-12-15）

`crates/av/tests/cases/stdlib_sys_973.rs` 的 v03 派生/捕获/超时用例在最新 master `252bb58bfb` 上以驱动方式整组运行 `ace-av`（4 线程）共 7 轮：首跑失败（`stdlib_sys_973.rs:95:18: unexpected outcome Resource { kind: ExecutionWall, message: "platform call exceeded wall budget" }`，用例耗时 4.07 s），其后 6 轮通过（单例 3.46～4.04 s，整组 2554/2554）。首跑时机器上另有 5 个他会话构建/测试进程。失败形态与 D-954-2 同类：真实派生进程撞上本机进程创建延迟尖峰（Defender 实时保护开启时根进程入口 p90 约 116 ms、最大 229 ms），不是断言或产物缺失。与 D-954-2 的区别：这里被测的是 AV 运行时自身的派生墙钟预算，用例直接断言预算，不能靠改夹具计时规避。未改动用例与预算。

owner：ACE AV 平台 IO（`Win32PlatformIo` 进程派生）与 sys973 用例维护方。关闭条件：定位该预算的取值与起算点，给出在进程创建延迟尖峰下仍能区分“预算生效”与“派生过慢”的判据（夹具就绪后计时，或按实测校准预算），并在真实组 4 线程下连续 14 轮 `ace-av` 整组无此失败。来源：PLAN-1351 §9 r3 重测。

## D-1348-01 — 数组字面量不能直接作为 `push` 实参（CLOSED，2026-12-16，PLAN-1359）

`rows.push([1, 2, 3])` 报 `source.array-convert`（定长数组字面量无类型上下文，且作为拥有值传入需 `.move`）。
绕行：先绑定到带类型的局部量再 `rows.push(r.move)`。关闭条件：解析器在实参位置按形参元素类型给字面量定型并接受 `.move`。
- **关闭记录（2026-12-16，PLAN-1359，提交 `93a04c7f51`）**：`crates/core/src/source/resolve.rs` 增加 `push_bracket_lit_arg`/`Task::PushLiteralOut`，按形参定长数组元素定型并要求显式 `.move`，`plan1359_fixed_array_push_literal`（4 passed）与公共语料 `av.parity.1359.*` 实证。

## D-1348-02 — AGE 定长字段上的 `insert`/`remove` 报通用 handler 诊断（CLOSED，2026-12-16，PLAN-1359）

store model 的 `[N]T` 字段上 `.insert(..)`/`.remove(..)` 被拒是对的（不退化），但首诊是
`source.age.widget-runtime-handler`（handler 转移检查先行），而 `push`/`clear` 报 `source.array-size`。
关闭条件：handler 转移检查与 resolve 的数组拒绝面同序，或在转移检查处识别定长接收者。
- **关闭记录（2026-12-16，PLAN-1359，提交 `93a04c7f51`）**：`crates/core/src/source/age_package/widget_runtime.rs` 在通用 handler 检查前按 `TypeRef::FixedArr` 拦截 `.push`/`.insert`/`.remove` 并报 `source.array-size`，`plan1348_age_fixed_model`（1 passed）保留 `.cells.mystery()` 负控。

## D-1348-03 — A2C 出口的定长数组拒绝无专门测试；公共语料未补定长案例（CLOSED，2026-12-16，PLAN-1359）

A2C 未接线数组，但没有用例证明它是具名拒绝而非静默退化。`crates/auto-lang/test/cases/language/07_collections/`
未新增定长案例，四端一致性目前只由各后端测试文件里的同一份源码覆盖。关闭条件：补 A2C 拒绝用例，并把该源码登记进公共语料。
- **关闭记录（2026-12-16，PLAN-1359，提交 `93a04c7f51`）**：`crates/a2x-c/tests/plan1359_fixed_array_reject.rs`（4 passed）锁 `a2x.unsupported-type` 与动态对照，`07_collections/array-type-syntax.case.ad` 及 `array-slice.case.ad` 新增 8 条 `av.parity.1359.*` 公共语料（三端 24/24 全 PASS）。

## D-1348-04 — `ace-a2x-worker` 两例在 lang-1348 专树失败（OPEN，2026-12-14，PLAN-1348）

`resource_budget::performance::mixed_target_warm_within_48mib`（热工作集 51.7MB > 48MiB）在不含 D 期改动的提交 `a6a2f614bb`
上单独重放同样失败，属既有问题；`python_mixed_1133::rejects_the_shared_negative_cases_before_python_emission` 整组并行时首败、
单独重放通过，与数组无关（负例是 Python 域的对象局部量）。关闭条件：内存例在主检出复测定性；负例例查清并发依赖。

## D-1348-05 — 定长数组模型恢复的 store 路径只有代码没有测试（CLOSED，2026-12-16，PLAN-1359）

`crates/av-core/src/program_snapshot/store.rs` 的数组物化与长度核对未单独测试，host 输入与保存格两条路径有单元测试。
关闭条件：补一条“保存后恢复，长度不符拒绝、相符保持定长标记”的 store 级用例。
- **关闭记录（2026-12-16，PLAN-1359，提交 `93a04c7f51`）**：`crates/av-core/src/program_snapshot/store.rs` `program_snapshot::store::tests`（3 passed）与 `crates/av/tests/cases/plan1359_fixed_array_store_recovery.rs`（2 passed）验证跨程序重构索引恢复及错长原子拒绝。

## D-1346-01 — 类型嵌套无显式深度上限（OPEN，2026-12-15 登记，PLAN-1346）

`[]` 与 `List<` 两种拼写在约 3072 至 4096 层之间栈溢出（1024 层正常），既有行为，1346 未动。
关闭条件：解析器对嵌套深度设具名上限并给定位诊断。
- **PLAN-1375 T-03 复核（2026-12-18，仍 OPEN；真实故障不是旧记录）**：生产入口 `SourceProfile::Auto` 的 `parse_program_with` 走统一 CST；`crates/core/src/source/cst/project.rs` 的 `classify_word_at` 对 `[]T` 递归 `classify_storage_word`，`project_generic_ty`→`classify_ty_arg` 对 `List<T>` 递归，没有类型嵌套计数器或共同上限。现有 `FrontBudget.max_parse_depth=1<<20` 是语法栈预算；`type_interner::MAX_TYPE_DEPTH=64` 只限 `PortableType` 编解码/source-query facts，不在该解析链上，均非类型深度答案。隔离有界子进程、每深度一进程、首次非 OK 即停该系列：源绑定探针 `b5f185437c89da43e5c3ab596c01e70f8c0475a9475d33b67cf60012407caaf7`（PE 栈 reserve 32MiB）中 `[]T` 1..8192 与混合 1..8192 均 OK，`[]T`/混合 12288 分别 exit `0xC00000FD`（2.989s/10.237s），`List<T>` 6144 OK、8192 exit `0xC00000FD`（3.756s）；1024 层三写法均 OK。历史“3072～4096 溢出”依赖当时栈头，不是稳定阈值；关闭条件不变。**决定人：语言负责人**（兼容边界、深度单位与适用入口，须另立修复计划）；1375 不自行设阈值。现状证据在 `D:/autostack/plan-artifacts/plan-1375/auto-lang/t03-01/depth-probe-results.json`（合并前折叠入计划）。

## D-1346-02 — 向嵌套列表追加列表字面量需 `.move`（OPEN，2026-12-15 登记，PLAN-1346）

`rows.push([1, 2])` 报 `source.move-required`，须写 `rows.push([1, 2].move)`；`List<List<int>>` 与 `[]T` 拼写一致。与 D-1348-01 相邻（后者是定长数组字面量）。

## D-1346-03 — A2R 对借入的嵌套行传列表形参生成 `&mut &A2xList<i32>`（CLOSED，2026-12-16，PLAN-1360）

rustc 拒绝该生成代码；两种拼写生成代码逐字节相同（`plan1346_a2r_borrowed_row_to_list_parameter_twin_agrees` 钉住）。
- **关闭记录（2026-12-16，PLAN-1360，提交 `96a87a0788`）**：`crates/a2x-rust/src/lower_coll.rs` 在 `shared_list_param` 通过 `a2x_coll_list_alias` 单次求值共享句柄传递 `&mut A2xList<E>`，双拼写实跑 `value:24` 并补 `plan1360_v01_*`（单次求值/越界 `trap:ListIndex`）。

## D-1346-04 — A2R 不拒绝「含列表字段的记录移动后再读」（CLOSED，2026-12-16，PLAN-1360）

A2R 输出 `value:4`，AV/AC 为 `mir.use-after-move`。关闭条件：A2R 对该形给出与 AV 一致的受控失败。
- **关闭记录（2026-12-16，PLAN-1360，提交 `96a87a0788`）**：`lower_coll.rs` 显式 `.move` 必杀资源记录（`use-after-move` -> `a2x.unsupported-expr`）并修分支早退并集与重新初始化，`070` 补 `### Probe a2r` 且 `plan1346_a2r_moved_record_with_list_field_twin_agrees` 与 `plan1360_v03_*` 通过。

## D-1346-05 — Tauri 生成器把 `byte` 映为 `i8`，`contract.rs` 归 Int（OPEN，2026-12-15 登记，PLAN-1346）

Design 80 已记；1348 的定长守卫未改动这一点。

## D-1347-01 — 包闭包对多元素类型 List 形参的既有局限（CLOSED，2026-12-17，PLAN-1366）

被调单元暴露两个不同元素类型的 List 形参函数时不链接；`[]byte` 字面量的元素按 int 列表定型，与 `List<byte>`/`Slice<byte>` 形参互传报 `expected list, found list`。纯 List 代码同样触发，与切片无关。
- **关闭记录（2026-12-17，PLAN-1366）**：分两子项结案——(1) 双暴露复核：`crates/av/tests/cases/plan1347_readonly_slices_runtime.rs::plan1366_d1347_01_repro_dual_int_and_byte_list_exports` 验证同一被调单元同时暴露 `List<int>`/`List<byte>`、`[]int`/`[]byte` 与 `Slice<int>`/`Slice<byte>` 并在同包单调与双调下均正常绑定与执行；(2) `[]byte` 字面量定型与可追查失配：`crates/core/src/source/resolve.rs`（`Stmt::Let` `plain_array` 与 `resolve_array_literal`/`array_push`）改按显式 `List<T>`/`[]T` 注解的元素期望类型定型并校验越界/错类元素（无注解 `[1, 2]` 保持 `List<int>`），同步修正原 `PLAN-1347` 遗留的两处依赖 `[]byte` 误作 `List<int>` 之返回值 `.to(int)`，并在 `crates/core/src/source/typecheck.rs::expect_vt`（`describe_vt`）区分元素类型渲染 `expected list<u8>, found list<i32>`；`crates/core/tests/cases/plan1347_readonly_slices.rs::plan1366_v03_annotated_byte_lists_and_traceable_mismatches` 与 `plan1347_readonly_slices_runtime` 全过。

## D-1347-02 — `av.parity.1124.json-csv-packages` 四端失败 `source.module-private: std::json.JsonEncodable`（CLOSED，2026-12-17，PLAN-1366）

在 1347 之前的纯 master 上复现，属既有问题。
- **关闭记录（2026-12-17，PLAN-1366）**：查明历史根因为 `adca939265`（2026-12-13 18:50）在 `packages/binding.rs` 启用 `d.specs` 可见性检查时 `stdlib/ace/std/json_auto.at` 仍为私有的 `spec JsonEncodable`，随后的 `05755ba025`（2026-12-13 23:03 `fix(std): expose JsonEncodable to importing modules`）已补充 `pub spec JsonEncodable`。本计划移除 `crates/core/src/source/packages/binding.rs` 冗余硬编码 `Target::Spec` 旁路，补足 `crates/av/tests/cases/module_packages_960.rs::packages_1366_v04_v05_json_csv_packages_and_minimal_spec_controls`（单文件、原双文件包、最小公开 `spec` 包、去 `pub` 与用户私有同名 `spec JsonEncodable` 负控），并验证 `av.parity.1124.json-csv-packages` 在 `av`、`ac`、`a2r`、`a2py` 四端（含真实 `rustc`/`collections.exe`/Python/AV）实跑全通。

## D-1347-03 — `for x in s` 不支持迭代切片（OPEN，2026-12-15 登记，PLAN-1347）

具名拒绝；可按 `s.len()` 下标降层后续开放。

## D-1347-04 — 切片逃逸的次生诊断（CLOSED，2026-12-16，PLAN-1360）

`var t = s; t.len()` 首诊 `source.slice-escape`，其后仍跟一条关于 `len` 的连带类型诊断。关闭条件：逃逸后抑制连带诊断。
- **关闭记录（2026-12-16，PLAN-1360，提交 `96a87a0788`）**：`crates/core/src/source/resolve.rs` 在 `var t = s` 报 `source.slice-escape` 后绑定恢复期切片标记，`plan1360_v04_slice_escape_suppresses_secondary_and_keeps_unrelated_errors`（`plan1347_readonly_slices` 24/24）验证单条首诊与独立错误共存。

## D-1348-06 — 四个已入库的数组用例把构建产物写到写死的 `D:/autostack/plan-artifacts/plan-1348/`（CLOSED，2026-12-16，PLAN-1359）

`crates/a2x-rust/tests/plan1348_arrays_a2r.rs`、`crates/a2x-python/tests/plan1348_arrays_a2py.rs`、`crates/native/tests/cases/plan1348_arrays_native.rs` 等以该目录为输出根，每跑一次就重建计划已删除的暂存区
（`a2r_build/`、`a2py_build/`、`native_build/`，约 3.8MB）。计划已归档，这些不再是计划材料。
关闭条件：改用测试专属临时目录并清理，不再引用 `plan-artifacts`。
- **关闭记录（2026-12-16，PLAN-1359，提交 `91909b8f06`）**：三处改为每调用 RAII `ScratchDir`（`drop` 清理）并补并发与 panic unwind 单测；`plan-1348` 目录零再生成，临时目录零残留。

## D-1351-01 — age-examples 画廊校验与单测在更名后的根失败（OPEN，2026-12-13）

age-examples `45a25c7` 起，`python tools/gallery.py validate --all` 报 `2d: example.json missing`（exit 1），`python -m unittest discover -s tests -p test_gallery.py` exit 1（`engine-locks/auto-ui-034.json missing`、g07 验收源漂移等）。主检出与干净工作树结果逐条相同；工具按 `__file__` 解析根、不含目录名依赖，判定为既有的内容状态问题，与 `ag-examples` → `age-examples` 更名无关。owner：age-examples 画廊与 g07/g10 内容维护方。关闭条件：补齐缺失的 `example.json` 与 engine-lock、重新验证 g07 验收源后，在新根上述两条命令 exit 0。来源：PLAN-1351 处理 age-examples PLAN-020 时的差量核对。

## D-1336-01 — Jade Garden 外部服务旧分支阻断源码重建（CLOSED，2026-12-13，PLAN-1351）

- 2026-12-13，AutoDown 84f67df，jade-garden/back/server。默认 axum 发行服务 8192ff314a96 已通过公开 RS 的集合、文章保存及检索。重建服务端退出 101，旧 JADE_GARDEN_SERVER=vm 分支引用已删除的 auto_lang::vm、run_file。
- AutoDown 维护者需处理旧分支，离线构建服务并以同样的业务操作验收。现有发行服务的业务通过不能证明外部服务可重建。
- **关闭记录（2026-12-13，PLAN-1351）**：auto-down `5ecd466` 删除 `jade-garden/back/server` 的 `vm_server.rs`、`vm_dispatch.rs` 与对已删除 `auto_lang::vm`、`run_file` 的依赖，旧选择器 `JADE_GARDEN_SERVER=vm` 改为具名拒绝（退出 2）。`cargo build --locked --offline` 的 debug 与 release 均通过，`cargo test --locked --offline` 47 通过。用 PLAN-1336 A03 的同一驱动与业务脚本（创建集合、建文章、改标题、改正文、保存、检索）对源码重建的 release 服务（SHA-256 `afc50cb095c2f59ea37e19216173855549261acf064d43fc0c1544843529cfd7`）运行：六个动作全部派发，`save_count=1`，正文落盘，无残留进程。产品输入为 PLAN-1336 gap4 的解包工程（冻结的 `auto-down.tar` 已随收尾清理删除，按 gap4 收据的 SHA 追溯）。


## D-1336-02 — Windows 桌面拖动环境（CLOSED，2026-12-13，PLAN-1351）

- 本机默认 SendInput 返回成功但没有光标位移。按用户裁定单列原生命令 SC_MOVE 的真实位移及移动起止事件。保留原测试与失败，AutoUI owner 在可用输入环境按原路径复验后关闭。
- **关闭记录（2026-12-13，PLAN-1351）**：在当前交互会话按原路径复验——auto-ui master `fc25e3f7`，`cargo nextest run -p auto-ui-runtime --lib --ignore-default-filter drag_sim_captions_drags_scratch_window`，未设 `AUTO_UI_DOCK_MOVE_RECEIPT`（即默认 `SendInput` 分支），连续两次通过（1.885 s、1.570 s），scratch 窗有真实位移并收到移动起始事件。原失败记录保留在上文与 PLAN-1336；该用例被 nextest 默认过滤排除，需显式 `--ignore-default-filter` 才会运行。


## D-1336-03 — case-pilot 仍调用两个退役执行器（CLOSED，2026-12-13）

- 2026-12-13，Windows 批次 2e55a572ee9a，21 个源 ID 的 13 个 VM 和 11 个旧 Rust 金样检查均报 1317 退役错误。原文档与判据保留。PLAN-1336 §9 已逐项记录 AV 行为 13、A2R 生成并运行 9，以及两项 use.c 旧 JSON 输入无法重新生成的差距。
- AutoLang 测试与 FFI 维护者需确认旧快照与替代入口的关系。原金样可编译不能证明当前工具可重新生成。用户批准按 1317 退役边界保留旧源、快照和诊断，旧格式重新生成不再属于当前合同。
- PLAN-1336 r5 已交付 91dd49c85d。原 24 份错误在原 runner 保留，独立负控与覆盖完整性检查通过。显式 AV 13 项、A2R 9 项和两份 C ABI 快照的静态及动态链接、真实终端生命周期均已通过。主线全量实测提交 cae97b7a8f1d，见[联合复审](../reviews/1336-windows-joint.md)。

## D-1169-01 — 受检前端不绑定 `#in sys { ... }` 块内的条件 `use`（CLOSED，2026-12-04 PLAN-1169 复审撤销）

- **现象**：`av.parity.1091.assembly-namespace-package` 的 `#in sys { if current == Windows { use auto.math.answer } ... }` 经 ACE 受检前门（`compile_language_source`，A2X 各车道共用）时报 `resolve/source.module-missing: unknown module `auto.math``；该模块是 Case 自带的包文件 `math.at`。AV 行通过，A2PY 行以 `skip-issue: ACE-CORE-FRONTEND-GAP` 具名跳过。
- **owner**：ace-core 受检前端（`experimental/ace/crates/core/src/source`）。不在 PLAN-1169 的 Python 车道范围内。
- **关闭条件**：受检前门绑定编译期条件块内的 `use` 后，移除该行的 `#ignore`，`case-a2py-language-parity` 与 `case-a2r-language-parity` 下该行按 AV 预期 `value:42` 通过。

- **关闭**：PLAN-1169 独立复审 F-01 核实该缺口不存在——通过 TestCase 适配器的完整包闭包，受检前门正常绑定该 `use`；此前的拒绝来自调试探针未带包闭包。该行已取消跳过并在 `case-a2py-language-parity` 实跑通过（`4247768472`）。

## D-1169-02 — A2X 各车道只收 Rust provider，C provider 无接线（OPEN，2026-12-04 PLAN-1169 登记）

- **现象**：`use.c parity1093_c` 的两例（`av.parity.1093.explicit-c-library`、`av.parity.1093.c-header-spelling-rejected`）在 A2PY、A2R 车道均被 worker 具名拒绝：`a2x.foreign-kind: provider kind `c` is outside the A2R support domain (rust only on this lane)`。A2PY 两行以 `skip-issue: A2X-C-PROVIDER-UNSUPPORTED` 具名跳过；A2R 无对应行。
- **owner**：A2X foreign 接线（`a2x-worker` 的 `load_prepared_foreign` 与各目标的 foreign bridge）。
- **关闭条件**：worker 与至少一个目标车道接线 C provider 的准备闭包后，移除两行的 `#ignore` 并按各自 AV 预期（`exit: 5` 与 `resolve/source.use-rs.provider`）通过。

## D-1188-01 — `auto-code-rs/auto` 与 `auto-coder/coder` 原工程依赖 28–50 项旧 `a2r-std` 运行时 API 与 `Map<K,V>`（CLOSED-BY-PLAN-1188，2026-12-04 复验闭合）

- **现象**：PLAN-1188 P1+P2 共用前门合入时，两原工程可达闭包仍直接调用未接入的旧 `a2r-std` 原语与 `Map<K,V>`。
- **解决**：[PLAN-1194](archive/1194-ace-a2r-package-stdlib-data-compat.md)（`6733a45153`）、[PLAN-1195](archive/1195-ace-a2r-controlled-host-streaming-network.md)（`7b17ff2ea2`）与 [PLAN-1188](archive/1188-ace-a2r-coder-project-frontdoor.md) P3 已交付类型化 `std.*` 按需装配与 `Map<K,V>` 合成，并在隔离源集上完成 `auto-code-rs/auto`（T-07，`CLOSURE_SHA256=40ca0a346a1016dc`，17 模块）与 `auto-coder/coder`（T-06，`CLOSURE_SHA256=96162e067b2b942f`，38 模块 + `pac.at`）的公开 CLI 生成（`engine=a2r`, `legacy_dispatches=0`）、独立 `rustc` 冷构建与全量运行验证。`.wt/lang-984` 下两产品的完整业务合同验收继续归 [PLAN-984](archive/984-ace-m2-os-apps.md)（`B-CODER` / `B-CODERS`）。

## D-1188-02 — 两原工程源码接入对齐与剩余 AutoLang 语法/类型缺口（CLOSED-BY-PLAN-1188，2026-12-04 复验闭合）

- **解决**：PLAN-1188 P3 在 `auto-lang` 主线补齐了 `types.at` 借用 `str→Str` 枚举载荷提升、`qual-ty`/`paren-generic-ty`/`var <name> <ty>`/`enum static fn`/空数组推导/`Map` 模板序与 `a2x-rust` 克隆/链接等全量前门与代码生成缺口，两工程 `std.*` 隔离适配集已通过 T-07 与 T-06 冷构建和真跑实测。`.wt/lang-984` 正式产品源切换与业务合同终验继续归 [PLAN-984](archive/984-ace-m2-os-apps.md)。

## D-1153-01 — 011 `--source`：组件入口差四项组件面能力（OPEN，2026-11-28 PLAN-1153 首轮登记，2026-11-29 用户裁定：011 按包面收据结案）

- **现象**：`examples/ui/011-calculator/src/front/app.at` 的组件入口 `--source` 退出 4；视图本身已可解析（含嵌套条件样式），剩下四项都是组件面没有的能力：① 模块级函数体里的 `while`/`break`（文法不收）；② `List<str>`（`element type str is not in the 822 element domain`）；③ `xs.remove(…)` 这类列表变更语句（`AGE expression statements must perform a unit effect`）；④ `math.pow`（组件面只给 `math.round` 铸了 f64 执行体，前门不收 `float`）。包面 `--project` 已装载并取得状态级＋画面收据（PLAN-1153 V-01）。
- **owner**：待定。
- **关闭条件**：011 的 `--source` 装载取得一帧（`ace_node_desktop_window --source <011-calculator>/src/front/app.at --instances 1 --hold-ms 4000 --min-frames 1` 退出 0）。2026-11-29 复核：四项仍未动。

## D-1153-03 — 同一 handler 两次调用同一 helper、以及循环体里读 model 字段，被绑定期拒绝（CLOSED，2026-12-03 PLAN-1206 复验闭合）

- **现象**：同一个 handler 里**两次调用同一个 helper**（`var a str = f(.x)` 之后 `var b str = f(.y)`）在绑定期报 `source.undefined: no local named self in scope`，诊断落在第二次调用所在行；只调一次通过，嵌套调用（`collect_ids(filter_tree(…))`）也通过。另一形：handler 的 `for` 循环体里读 model 字段（`for r in .rows { .shown = .shown + r.title }`）同样报 `no local named self`；改成先累加到局部、循环后再赋给字段则通过。两形都缩出过最小复现（PLAN-1153 第九轮途中），未修。
- **owner**：PLAN-1206。
- **关闭条件**：两形都可编译并执行，各有永久用例。不在 011/018/026/007 的装载路径上，所以 PLAN-1153 未处理。
- **解决**：`PLAN-1206`（`c00a5200cb`，`age_component.rs` `rewrite_view_data_reads_in` 放行 `ExprKind::Index` 基座改写）补齐 `plan1206_os064_frontdoor_and_binding::p1206_d1153_03_loop_reads_and_repeated_helper_calls_compile`（`for`/`while`/重复 helper）与 `plan1206_os064_av_exec::p1206_av_while_view_data_index_and_d1153_03_execute` 永久正反例并通过 `ace-core` / `ace-av` conformance。

## D-1153-04 — 018 另三条路由未通过：`/book/:id`、`/book/:id/chapter/:ch`、`/settings`（OPEN，2026-11-29 PLAN-1153 T-06 复审 R5 登记）

- **现象**：018 `--project`（split 拓扑，`AUTO_UI_BACK_TOPOLOGY=split`）的壳件与路由页 `/`（bookshelf）已通过（标题、三本书的标题/作者/进度读回）；`navigate` 到另三条路由时 `routes.error` 如下，页面不出：
  - `/book/2` → `ace.route.page: module "book_detail" (app::book_detail): source.syntax: expected \`fn\`, found \`widget\``
  - `/book/2/chapter/1` → `ace.route.page: module "reading" (app::reading): source.syntax: expected \`fn\`, found \`widget\``（与 026 的 T-01 原始首错同类：路由页车道的 prep 不完整）
  - `/settings` → `source.age.component-unsupported: module \`app::book_store\`: store \`BooksStore\` has no checked widget consumer`（PLAN-111 的「无消费者的 store 拒绝」规则；路由壳件内联的 store 不参与消费者检查）
  - 复现：`ace_node_desktop_window --project <018-book-reader>/src/front/app.at --evidence <json> --instances 1 --hold-ms 6000 --min-frames 2 --script "1:navigate:/book/2"`，读证据的 `routes.error`（**`errors=[]` 不代表路由页通过**）。
- **owner**：待定。
- **关闭条件**：三条路由各自取得一帧且 `routes.error=None`。PLAN-1153 的 V-02 可观察验收（≥1 帧、`errors=[]`、标题与内容标签读回）由 `/` 满足，故未在本计划内闭合。

## D-1054-CL-INCOMPLETE — AAC Gen1 CL 矩阵仅 31/551 通过，T-14 转后续独立 Plan（OPEN，2026-11-26 PLAN-1054 scoped merge）

- **现象**：PLAN-1054 Phase 1–3 已打通全主体 S（86 模块 Boot / 73 模块 Compiler）`Gen1 → Gen2 → Gen3` 原生自编译固定点与有界 PE 确定性/导入白名单验证（独立判定器在完整合成 CL 回执下产 `UnsignedCandidate`），但在 Phase 4 对规范 `language.suite.ad` 重放 `gen1_cl_matrix_replay`（`551` 校验项，壁钟 `88.24s`）仅得 **`31 PASS`、`248 FAIL`、`106 ERROR`、`128 adapter_error`、`32 unsupported_entry`、`5 unsupported_av_options`、`1 no_paired_av_check`**；`certification::evaluate_bundle` 据实以 `cert.cl-incomplete` 拒绝签发完整 AAC 证书。
- **缺口清单**：
  1. `119` 项（`31 ERROR + 88 FAIL`）在 `experimental/ace/aac/semantics/declarations.at` 直接返回 `aac.pending-work/1`（`pending_templates=1` 模板形参、`pending_compile_time=2` `#if/#is/#for/#macro/in`、`pending_effects=3` `try/catch/finally/await/yield/task/go/reply`、`pending_foreign=4` `use rs/c/py`）；
  2. `128 adapter_error`：`crates/auto-lang-core/src/test_cases/ac_gen1.rs` 尚不适配 `oracle.av_channel`（含带 `stdout` 的 `channel: "unit"`）、`oracle.result`/`artifacts`/`trace`/`nodes`；
  3. ~`235` 项 `FAIL/ERROR`：S 缺失 1080 pipe `.field`/binop、1081 闭包/lambda 语义、1082 数组字面量与切片/下标 lowering、1083 匹配守卫/整型分支、1085 字符串/集合/变体/对象全局量、1086 reborrow/所有权转移、1088–1091 递归与跨模块泛型/trait/spec、1122 `!T`/`?T`/有符号与浮点补全及 `legacy.*` 族。
- **后继 owner（2026-11-26）**：[1141](archive/1141-aac-cl-corpus-oracles-and-replay.md) 补适配器、入口、选项与待配对 oracle，逐行分派。[1142](1142-aac-cl-compiler-implementation-and-hir-verification.md) 分批补值、控制流、所有权、闭包、泛型、编译期语义、效果、异步与 FFI。1068/T-11–T-17 已交或在途的具体范围按现行逐行清单复用，1068 继续负责原 M2 三端验收。
- **关闭条件**：[1143](1143-aac-cl-three-generation-certification.md) 对同源 Gen1/Gen2/Gen3 各跑真实且完整的 CL/CS，所有 required 行符合原契约，独立认证越过 `cert.cl-incomplete` 并取得正式证据。
- **进展（2026-11-26 PLAN-1141 落主）**：适配器/入口/选项接入债务已关闭——历史 `128 adapter_error`、`32 unsupported_entry`、`5 unsupported_av_options` 的对应项全部转为 PASS/FAIL/具名缺口；现行 `language.suite.ad`（37 文件/617 例）在 Gen1 上的 required 分母 599，收据 `aac-cl-receipt/1` 记录 34 PASS / 78 FAIL / 487 named_gap（owner PLAN-1142），0 adapter_error；逐行 `phase`/`code`/`gap_family`/`owner` 台账交 1142 分派、1143 认证。关闭条件不变。

## D-1137-01 — 分派语料用例对 AV 语料运行器只能具名跳过（CLOSED，2026-11-29 PLAN-1148 merge 关闭）

[python-reflected-arithmetic.case.ad](../../crates/auto-lang/test/cases/language/20_script/python-reflected-arithmetic.case.ad)
的 17 个分派用例依赖确定性模块
[pyops_1137.py](../../crates/auto-lang/test/cases/ace-m2/python-1137/pyops_1137.py)，两个语料运行器都无法把模块放进
导入路径。它们的 `### Probe av` 带语料检查级 `#ignore`，`case-av-language-parity` 记为 SKIP——`#ignore` 的文案由语料
固定为 AV 阶段议题 `AV-ONLY-1078-1096`（owner PLAN-1078），会把这些跳过归到那条议题名下；真实原因是本条。
用例本身没有欠账：`ace-abi` 的 `py_binop_1137`（AV）与 `ace-a2x-python` 的 `py_binop_1137`（A2PY）在同一份作者源上
真运行并与手写参考逐值对照（PLAN-1137 复审确认）。owner=TestCase 语料运行器，由 [PLAN-1148](archive/1148-av-corpus-python-fixtures.md) 承接；关闭条件=语料运行器具备夹具导入路径
（或可声明每用例的导入目录），移除这 17 个 `#ignore` 并由运行器直接运行。

- **关闭收据（2026-11-29，PLAN-1148 交付提交 `36c9a3504`）**：关闭条件三项均已满足并经独立复审。① 语料运行器具备夹具导入路径：`### Auto` 的可选属性 `import-module: "<fixture 根相对路径>"`，TestCase 以 sidecar 准入规则读取、哈希并把字节物化到本次运行产物目录，AV worker 在该次运行自己的 provider 会话上把它放到模块搜索路径最前（运行前插入、运行后弹出）；声明与作用域见 [文档式用例](../specs/auto-test-case/document-cases.md) 的"导入夹具"条。② 17 个 `#ignore` 已全部移除（语料 diff 恰为 17 行 `-#ignore` + 17 行 `import-module`，Auto 源与 oracle 未改）。③ 运行器直接运行：`case-av-language-parity` 在交付提交上 17 条逐条真实 PASS（0.85–1.19 s/条，逐条对原 `### Probe av` oracle 判定）；与基线 `c646dbf6c` 的组级结果按名对账为新增 17 PASS、SKIP 178→161、消失 0。`ace-abi` 的 `py_binop_1137` 清单断言改为逐条固定"已启用且声明同一夹具"（8/8 绿）。范围边界（其它适配器不消费该声明）与"同名模块不替代"的覆盖边界记在 PLAN-1148 §5/§11，不构成本条欠账。

## D-1139-AV-WALL-PER-STEP-HEAP — AV 调试解释器的每步墙钟随存活堆增长（OPEN，2026-11-25 PLAN-1139 T-04 实测）

`std.json` 的解析侧在 1,024 / 2,048 / 4,096 个 16 字节值的文档上步数严格线性（1.31M / 2.61M / 5.22M），但墙钟 0.9 / 3.0 / 11 s，每步墙钟从约 0.7 µs 涨到约 2.1 µs。对照实验把它从 JSON 里摘出去：换数字值（2.70M / 5.41M / 10.82M 步，4.6 / 9.8 / 23.4 s）与数字相同增长；同字节量下「1,024 个 64 字节值」（68.6 KB，3.65 s）比「4,096 个 16 字节值」（77.8 KB，6.88 s）更快，说明主导项是**每个值的解释器开销随存活对象增长**（debug 构建的分配/Rc/arena 工作集效应），不是每字节的 JSON 处理。owner=AV 执行器整体性能线（不是 `std.json` 或某个计划）；关闭条件=定位该增长为具体机制（分配器/arena 账本/缓存行为）并给出可复验的改善，或正式裁定长文档的墙钟口径（本条不改变任何生产预算）。测量见 [PLAN-1139](archive/1139-av-stabilization-and-regression-repair.md) §9 T-04 与 `docs/specs/ace-migration/m2-stdlib-data.md` §5。

## D-1139-DYN-NONNIL-MISMATCH — 非 nil 的 `Dyn` 类型不匹配仍是不可捕获 trap（OPEN，2026-11-25 PLAN-1139 T-05b 具名边界）

`.as` 车道的 Python 兼容 TypeError 现覆盖 `nil`（Python `NoneType`）操作数：文案 `TypeError: unsupported operand type(s) for <op>: '<L>' and '<R>'`、可被 `try/catch` 捕获、未捕获时以同文本 `Error` 结束。**非 nil** 的 `Dyn` 不匹配（例如装箱 `str` 落在 `int` 运算位）仍以既有 `av.trap.dyn-type` 结束——要给那类类型名需要运行期 dyn 类型名分支（`DynIs` 多分支或等价机制）。owner=AV 动态错误模型线（与 [D-1129-12] 同一族）；关闭条件=非 nil 的 dyn 不匹配也给出 Python 兼容文案并可捕获，或在规范中正式限定该面只承诺 nil。规范边界已写在 `docs/specs/auto-av/language-parity.md`（PLAN-1087 增量后一段），回归 `plan1139_script_dyn_type_error.rs`。

## D-1139-PARALLEL-SPAWN-WALL — spawn+捕获+超时类用例在同组 20 路并行下偶发 `ExecutionWall`（OPEN，2026-11-25 PLAN-1139 复验）

`stdlib_sys_973::sys973_v03_process_spawn_capture_timeout_exit` 与 `sys_d01_d06_1064::v02_d06_spawn_with_output_av` 在本计划的整组复跑里各失败过一次，报 `av.resource.execution-wall: platform call exceeded wall budget`；隔离重放 4/4 与 3/3 全绿（3.7–6.6 s），说明是并行负载下的墙钟预算而非代码。owner=AV 执行预算/测试分档（与 [D-1129-04] 同族但对象是 spawn 捕获路径）；关闭条件=该族用例的墙钟口径对并行负载有明确裁定（分档、隔离或改预算），或整组复跑在有记录的负载下连续通过。

## D-1139-JSON-ESCAPE-LADDER-DUP — `json_auto` 复刻了 `json.at` 的转义表（OPEN，2026-11-25 PLAN-1139 T-04 观察）

普通 Auto 面的新编码路径在 `json_auto.at` 里有 `__json_escape_token`（引号/反斜杠/`\n`/`\r`/`\t`/`<32` 的 `\u00xx` 表），与 `json.at` 的 `json_escape` 是同一张表的第二份实现。之所以不共用：`json.at` 是 AGE/plain 面的冻结模块（内容即身份），而 `json.at` 的 `json_escape` 本身是逐标量累加的平方实现，不能直接复用。owner=标准库数据域维护（下次 `json.at` 可改时合一，或让 plain 面也走 `__json_quote`）；关闭条件=只有一份转义表且两面行为逐字节一致（`plan1139_v04_encode_canonical_escapes_roundtrip_byte_exactly` 与 `plan1124_json_csv` 全绿）。

## D-1139-SEEN-P116-HANDLER-RETURN — `plan116_handler_return::p116_bare_return_at_handler_top_level_compiles` 在 master 上红（CLOSED，2026-11-25 PLAN-1139 merge 冻结并集发现，不属本计划）

**CLOSED（2026-11-25，fix `a35dfae41`，主检出 ff-only 落成）。** 根因不是 grammar 缺臂（`age-on-return` 已接进 `age-on-stmt` / `age-on-widget-stmt` / `age-on-branch-stmt`），而是 grammar runtime 只对 **规则引用** 实现 `same-line`，对 `pratt(...)` 步忽略该属性：`.Go -> { return` 换行 `.n = 1 }` 时，值 pratt 跨行吃掉 `.n`，随后在 `= 1` 失败，handler 体的 `cut: true` 把失败升级为整条 widget 的 `expected `fn`, found `widget``。守卫臂/循环/try 形之所以绿，是因为它们的 `return` 后面不跟点开头语句；`.n = 1` 在 `return` 之前也绿。修法：三个 Pratt 原子臂（once / optional / repeat-item）在 `same_line` 时设置与规则引用同一个 `same_line_pending`，可选值只在关键字同行的首个 token 上取；`return <value>` 仍解析并按名拒绝（`source.age.handler-return-value`），`return .n` 仍作值解析，分号形 `return; .n = 1` 不变。全 grammar 集里这是唯一一处 `same-line` pratt 步。验证：`ace-core` conformance **978/978**、`ace-source` 固定组 **1092/1092**（含 PLAN-116 grammar-scope 邻居）、12 形探针矩阵（修前 `return` + `.n = 1` 红、修后所有合法形绿且两种带值形仍按名拒绝）、落成后主检出单跑 6/6。证据留档于本次提交与 `KNOWN-DEBT` 本条目；临时探针与日志随 fix 暂存区删除。


- **现象**：`cargo t ace-source` 在 PLAN-1139 的交付候选上 1092 例 1 红，报 `source.syntax: expected `fn`, found `widget` @0..6`。该用例来自 PLAN-116 线（组件 handler 顶层裸 `return`），随 2026-11-25 master 的前置提交进入 `ace-source` 组（组用例数 1035 → 1092）。
- **归属证据**：在**主检出 master**（`e6b2d2dcc`，不含本计划）上单独重放同一用例同样失败（0.073 s，同一诊断），故非 PLAN-1139 引入；本计划的 4 个改文件与 master 的差集经 `git patch-id --stable` 逐文件核对，确认交付内容 = 复审内容 + master 既有改动。
- **owner**：PLAN-116（AutoUI handler 顶层裸 return）；关闭条件=该用例在 master 的 `cargo t ace-source` 下转绿，或该线的语法裁定改写期望；下一次到期批量回归（`cargo t all`）应把它作为已知红或新增红显式列出。

## D-1075-GALLERY-AV-01 — Gallery 50 闭包的受检前门能力边界（OPEN，2026-11-22）

PLAN-1075 普查：age-examples 56 个 generated 闭包中 50 个（g03 层级嵌套、g04 player3d、g05 查询/character2d、g06 角色、g07/g08 相机、g09 solid2d、g10 纹理/动画、g11 触发、g12 服务）超出受检前门现形状（平面行；45 嵌套语法 + 5 元素种类具名诊断，见 PLAN-1075 §9 T-02）。owner=AutoUI 099–102 MAP/ASSET/PBR/CLIP 及后续 AGE 场景扩展计划；关闭条件=对应能力计划交付元素/嵌套/服务面后，其 Gallery 闭包过门并在本台账销项。1075 已交面（g01 全变体+g02）与永久 oracle 见 m2-age §5。

## D-1055-BASE-01 — PLAN-105 交付基面的下游回归（OPEN，2026-11-21）

1055 在 Windows 下游联合验证中，用同一工作树、工具和固定用例 ID 比较候选与父提交 `0b754af59`。49 个持续失败中的 48 个在父提交同样失败。分布为 `ace-av` 5、其 conformance 26、`ace-av-core` 1、`ace-core` conformance 5、`ace-native` conformance 11。覆盖普通 AV 编译时宏与调度、记录所有权及方法、动态对象、资源 oracle、native worker 诊断等现有合同。空记录旧 oracle 沿 D-1088-LAYOUT-01。唯一候选新增的 AGE grammar ID 漂移由 1055 修复并复验。

共有失败由 PLAN-105 的共享前端与 ACE AV、native 各测试 owner 对照基面归因，关闭条件是在 Windows 固定组复跑原样、独立 oracle、失败和合法近邻。具体范围、实际子进程结果和比较 hash 见 [PLAN-1055 §9](archive/1055-aac-early-typed-mir-and-ct-bootstrap.md#9-复审记录)。

PLAN-1092 复核原 AV 公共语料并恢复动态对象解码、具名 actor 消息绑定和字符串池燃料边界。该次固定组中仍有 18 个 D-1055-BASE-01 原失败，另记空记录测试与旧控制台各一项。现存失败和原 owner 见 [PLAN-1092](archive/1092-av-parity-attributes-and-metadata.md)。

## D-1088-LAYOUT-01 — AV 空记录布局的旧断言与当前语义不一致（OPEN，2026-11-21）

PLAN-1088 的 `6f26279ab` 允许空记录布局。原测试 `layout::tests::layout_rejects_non_record_and_empty` 仍要求拒绝，PLAN-1091 冻结组和隔离重放均在 `LayoutDesc { size: 0, align: 1, fields: [], is_copy: true }` 上失败。基面与候选的布局源和测试为同一 Git blob。AV layout owner 需按确认的空记录合同拆分该测试，保留非 record 的拒绝，同时为合法空记录的零尺寸、对齐和 Copy 性建立精确断言。关闭条件为两种控制在固定 AV 组通过。复现见 [PLAN-1091 §9](archive/1091-av-parity-comptime-and-macros.md#9-复审记录)。

## R1047-01 / R1047-02 — AAC 基础 HIR 的早返回与声明原型（CLOSED，2026-11-21）

- PLAN-1047 r6 复审在真实 Windows 阶段入口观察到两处合法源码在 HIR 生成时被拒。无显式 `else` 的终结 `if` 后有后续返回，`hir.unsupported 0 54..62`。签名原型与同模块正文已成功绑定，HIR 仍在原型 0..18 拒绝。归 PLAN-1047 T-04/T-06。756b79850 修复后，原样真/假分支 PE 分别返回 31、0，原型 PE 返回 42，坏槽位在 Auto descriptor 拒绝。39d092c36 的复审和固定组通过。见 [PLAN-1047 §9](archive/1047-aac-binding-types-and-checked-hir.md#9-复审记录)。

## D-1047-AC-NARROW / D-1047-AC-UNIT — 现行 AC 机器覆盖差额（OPEN，2026-11-21）

- 原样 `av.parity.1079.mixed-width-explicit` 通过普通 Auto 前门和 AAC 基础类型检查。AC collections 后端在 `collections_lower.rs` 拒窄整数运算。ACE native 数值 owner 与 PLAN-1068 联验。关闭要求同一源码真 Windows AC 返回 42，并保持现有错宽度、溢出和转换负例。
- 原样 `av.parity.1085.module-global-once` 在 AAC 产全局类型、访问与初值事实，AV 返回 42。1051 现行 `NativeCollections` 在准入阶段拒 `Unit`。ACE native collections ABI owner 与 PLAN-1068 联验。关闭要求同一源码真 Windows AC 返回 42，并见证每次装配初始化一次。两项原源码和原预期留在 canonical 语料，阶段记录见 [PLAN-1047 §9](archive/1047-aac-binding-types-and-checked-hir.md#9-复审记录)。

## R1046-01 / R1046-02 — AAC 符号表导入与临时探针（复审已关闭，2026-11-20）

PLAN-1046 r8 最终复审在真实 A2R `catalog_directory` 确认两种 AGE 符号表导入保留 AST 但缺少模块依赖，导致缺失模块和循环放行。另有两个未登记且只输出诊断的临时 Rust 测试文件。复现、冻结身份和归因见 [PLAN-1046 §9](archive/1046-aac-syntax-source-and-modules.md#9-复审记录)。

- 归 PLAN-1046 T-04/T-05/T-06。关闭条件为两种导入的正反例经正式原生目录入口验证、移出临时探针、受影响证据重绑并通过复审。

## D-1084-BASE-01 — Windows 标量前门深层 `!` 栈溢出（OPEN，2026-11-20）

- 父提交 `384609645cfc092da66e7d005ee1b052e0a547f2` 与 PLAN-1084 候选在 `ace-core::conformance scalar_source::deep_not_chain_reaches_checked_bundle` 的原 20,000 层样本均报 `0xc00000fd`。候选的前门观察在 parse 完成前中止。跑法与收据见 [PLAN-1084](archive/1084-av-parity-dynamic-objects-and-null.md)。
- Owner 为 ACE 共享 CST/标量前门。关闭要求默认 Windows 测试栈通过同一合法深链，并保留原畸形输入和浅层控制。当前归继承红。

## D-1051-BATCH-SELECTION — AAC bridge 与全量组选择断言不一致（OPEN，2026-11-21）

PLAN-1051 的 `a2849cf3d6` 为 `ace-aac-bridge` 设置 `all = true`。在主检出 `b99fc0ff3`，`cargo t all --select-only` 选择该 ACE 组，`infra-fixed::test_all_is_explicit_language_only` 仍断言此入口选择根语言组。真实 batch 中 bridge 自身 8/8 通过，固定组选择断言失败。归 PLAN-1108 测试治理与 PLAN-1051 owner 对齐 `all` 的文档、选择和断言。关闭时复跑选择控制与主检出批量入口，保留 bridge 自身职责组。 [PLAN-1051](archive/1051-aac-native-backend-and-cte-bridges.md) · [批量收据](.last-batch-regression.json)

## DEBT-1098-BATCH-PREPARE — 批量全量门准备路径三处 infra 红（OPEN，2026-11-19）

- **owner/后继**：PLAN-1098 测试治理线（prepare/run 握手与构件 pin）fix-forward 任务；由 PLAN-1080 合入触发的到期批量回归首次在 1098 新握手下运行时发现（receipt run-amzo64ib）。
- **事实（36 组=28 PASS/6 FAIL/2 NA，wall 439s，主检出单实例）**：
  1. aavm/auto-lang/auto-lang-core/auto-playground 四组 "selected Cargo target discovery/build failed"——archive 准备解析 `.config/nextest-full.toml` override `package(ace-aac-support-conformance)`（PLAN-1056 加入）在该组集的包图上无匹配（确定性复现：`python scripts/fixed-tests.py all --prepare-only`）。
  2. infra-meter `test_preparation_rejects_leak_despite_existing_artifact_then_accepts_clean_build`——期望 FIXTURE_WORKER=release 路径，实际指向 prepared 路径（1098 prepared-tool 制度改变了 env，测试期望滞后）。
  3. infra-fixed `test_ordinary_ace_entry_requires_preparation_before_any_run`——期望 PREPARATION_REQUIRED，实际撞 "execution lease held by live pid"（门测试自身隔离不足，与并行槽租约冲突）。
- **影响**：语言代码零回归（本包 ace-source/syntax/semantics/av/case-av-language-parity 在该批全 PASS）；批量门 infra 修复前后续到期跑仍会红这三族。
- **关闭条件**：① archive 准备使 nextest-full override 与所选组包图一致（或把该 override 移入 ace-aac 组专属 config）；② meter 测试期望对齐 prepared 制度；③ 门测试用独立 root/租约隔离。三者修复后 `cargo t all` 单实例复跑全绿。
- **当前处置**：不回滚任何已合入计划；修复走 1098 线 fix-forward（小修可 L0 fix-* worktree）。

## D-ASE-1023-REPLAY — 内部历史重放与验收盲区（**CLOSED**，2026-11-20，[PLAN-1106](archive/1106-ase-incremental-event-sessions-and-replay-audit-repair.md)）

- **关闭证据**：`AceStateEngine` 重接 AV 增量事件会话（`ace_av::component_event_sessions`
  ＋core `compile_component_event_program`）——固定源一次编译、每实例独立全局 cell
  状态根、每个被接纳事件恰一次目标 handler 真实派发（`SessionAudit.entry_seqs`＝
  执行器进程序号）、读取/切换零派发、失败零半态（编译期统一提交＋会话层备份回滚）、
  序号水位去重、卸载释放状态根。原3/7/同app/归零/限额/迟到/20轮及真实窗口
  e2e 不减（ase_m0_sessions 9/9）。执行层负控：同owner隐蔽重放/每事件重建/
  getter派发经真实producer注入道判红（component_event_sessions_1106 UI 4/4＋av 6/6）。
  独立复审三轮 pass（F-1..F-6 全闭）；规范沉淀
  `docs/specs/ace-migration/component-event-sessions.md`（SD-01..04）；M0-SESSION/
  M0-CLOSE 子门按 roadmap 恢复。1023 仍 archived，原收据保留。
- **历史事实（2026-11-19 登记，保留）**：`AceStateEngine::dispatch_impl`追加ops后`refresh`汇总历史并调用场景观察链重新编译/执行；1023对象常驻、外层loads/dispatch_log与最终3/7结果不能证明内部只执行新事件。旧负控主要覆盖外部重装，漏掉同owner内重放。

## GAP-982-CONFIG-ACE — ACE 配置文档求值引擎（CLOSED，2026-12-02 PLAN-982 收口）

- **关闭记录**：[PLAN-982](archive/982-ace-m2-man-gen.md) B-CONFIG-I/V/R（lang `0b6d3198d`、man `39bc016` 及后续 round 96/110/114/127，四轮独立复审 PASS）端到端交付配置文档求值：`SourceProfile::ConfigDocument` 单入口投影、`av-core` 会话化文档构建器、`auto-lang-ace-host` 真桥与 `auto-man-runtime::config_engine` 四读点消费；九行 V-CFG + 145 份真实 `pac.at` 0 分歧 + `plan982_ace_config_b` (`engine=av`, `legacy_dispatch=0`) 通过；规范已沉淀于 `docs/specs/ace-migration/config-document-evaluation.md`。以下保留 2026-11-17 原规划记录供追溯。

| 事实/原义务 | 唯一owner与具体任务 | 关闭条件/执行边界 |
|---|---|---|
| 982 route C已交A仍用SDK指定legacy配置owner；ACE当前无配置文档profile/运行入口/owned文档公开面，不能据969归档推断已迁移。 | [982/B-CONFIG-I/V/R](archive/982-ace-m2-man-gen.md)两仓端到端：语法/全程序投影/AV文档值与累积原语、SDK/Host、Man真实消费；原T-06可先CONFIG phase fold。不新立Plan，不重开969/979，不等待完整1068。 | [设计九Case/四AC](../design/ace-config-document-evaluation.md)及原完整CONFIG分母真实通过→独立R→正式IF-982-CONFIG-ACE，后继consumer闭环；982全包原产品任务/final齐才归档。无fallback、失败不写state/lock、修复下一读/冷身份/精确类型与资源均须实际验证。 |

## D-1070-01 — 9 处 canonical Spec 仍以 `mir_verify.rs` 文件路径指向已目录化模块（2026-11-17 PLAN-1070 复审登记，文档后续）

- 现象：PLAN-1070 把 `av-core/src/mir_verify.rs` 改为目录模块（`mir_verify/mod.rs` + 私有 `mir_verify/init.rs`），但 9 处 Spec 的来源路径仍写 `mir_verify.rs`：`docs/specs/auto-mir/project.md:7`、`core-i32.md:3`、`dynamic-cast-profile.md:3`、`closure-capture-profile.md:3`、`function-incremental.md:4`、`collection-place-profile.md:3`、`docs/specs/ace-migration/m2-control-effects.md:5`、`m2-numbers.md:6`、`m2-stdlib-network.md:15`。
- 结论：只影响“来源指针”准确性；规则/预算/拒绝码/凭证/公共 API 全部不变，故 PLAN-1070 的 SD-00（无规范增量）成立，且不在该 merge 中改动 canonical 文本。
- owner：auto-mir / ace-migration Spec 维护者（下一次触及这些文档的 Plan）。
- 关闭条件：把上述 9 处路径改为目录模块形式（`mir_verify/` 或 `mir_verify/{mod,init}.rs`），语法与相邻条目一致，Spec 内容其余不动；登记后复审路径可解析。
- 状态：open（不阻塞 PLAN-1070；批量回归/后续文档计划具名携带）。
## D-1037-02 — `kv_zip_1064::v03_zip_negative_corrupt_bomb_and_preserve_av` 的 2s wall 余量过窄（2026-11-17 PLAN-1037 merge 登记，非本包代码）

- 现象：合并门 `cargo t ace-av`（交付身份 `b8ab04897`）该例 10.96s 失败于 `Resource { kind: ExecutionWall, message: "platform call exceeded wall budget" }`（`run_av_i32` 用默认 `MAX_AV_WALL`=2s）；隔离重放 3/3 绿（AV exec 2.512/2.557/2.541s）、整组重放 1341/1341 绿，同内容在 PLAN-1037 review 轮亦两次整组绿。
- 结论：环境/并发归因（组内 max_parallel=20，机器上另有他 agent 构建），**非本包回归**；不判代码红、不充「无红 PASS」。
- owner：ace-av / `kv_zip_1064` 线（PLAN-1064 后继或 ace-av owner）。
- 关闭条件：给该负例稳定判据——为其显式设定足够 `wall`（保留原样本/规模/断言），或对该负例串行/独立预算；并在两次独立整组运行中稳定绿后关闭。
- 状态：open（不阻塞 PLAN-1037；批量回归继续具名记录）。
## D-1037-01 — `sema_boundary_case_files_executed_status_honest` 既有红（2026-11-17 PLAN-1037 复审登记，非本包）

- 现象：`cargo t ace-semantics` 295 例中 1 红（0.029s）：`ace-semantics-store::conformance sema_boundary_audit::sema_boundary_case_files_executed_status_honest` 要求 `crates/auto-lang/test/cases/ac-semantics/*.ad`（suite 除外）均带 `status: executed`；PLAN-1062 在 `c8ed52191`（`aeeecc8f3` 恢复）引入的 5 个 `*.document.case.ad`（cache-roundtrip / callee-sig-change / infer-bindings / parse-error / turnaround）不带该状态。
- 归属：PLAN-1062 / PLAN-1066（AutoDown 文档语料）与 944 系审计谓词的交互；非 ACE CT 面，非 PLAN-1037 diff。
- 证据：基面 `e85096628` 的 `git ls-tree` 已含这些 `.document.case.ad`；PLAN-1037 交付 diff（`e85096628..e6973193c`）仅 7 文件、不含该目录或该 crate；该组在 PLAN-1037 冻结并集内为 294/295。
- 关闭条件：由 1062/1066 owner 决定「文档语料是否携带 executed 状态」或「审计谓词是否排除 document 变体」，并在其正式提交中重跑 ace-semantics 全组；PLAN-1037 不代修、不充 PASS。
- 状态：2026-11-21 在 PLAN-1047 专树修复（`b7d0847d5`）。五个原文档通过原 `auto-case` suite，补回执行状态前后每项源码、检查、oracle 身份及结果一致。`6e6181610` 冻结回归的 `ace-semantics` 为 295/295，原条件跳过 10。见 [PLAN-1047 §9](archive/1047-aac-binding-types-and-checked-hir.md#9-复审记录)。

#### D-981-PROOF-AV-SCENE — 混合 UI+2D/3D 的 AV 观察格（2026-11-17 具名；**2026-11-18 关闭（B-W1 AV 余量批）**）

- **关闭证据**：auto-lang `62d34e3df`/`637faa210`——owned 车道 f32 映射 + AGE 端口构造器 Aggregate + 资源全局真实执行 + `observe_age_package` 场景真值（g01 原几何、混合包一次观察状态/文本/场景 f32；`plan981_age_package_av.rs::p981_proof_a_av_scene_package_and_mixed_profile` 精确 oracle）；review-C pass。

- **现象（已具名复现）**：同一包内同时有 UI 文本叶与 2D/3D 场景行时，`observe_age_package` 在
  `av.owned/1` 的 F32 处具名拒（`lower.type-use`）；纯场景包可观察为空状态，纯 UI 包可观察
  状态/文本。证据：`plan981_age_package_av.rs::p981_proof_a_av_scene_package_and_mixed_profile`。
- **归属/关闭条件**：AV 的 2D/3D/混合观察格归 B-AV（980/981 W1 域）；关闭 = 混合包在 AV 下给出
  与场景事实一致的观察（不静默、不假绿）。**A 面口径（R70-1/R71-1 更正）**：A 只在**前门描述面**
  给出 2D/3D 呈现事实（行/位置/缩放/可见性 CPU 值），**未在 AV 下观察** 2D/3D；场景节点带 model
  时 AV **具名拒**（`no text leaves … named rejection`，不静默空行）。证据：
  `plan981_age_package_av.rs::{p981_proof_a_av_scene_package_and_mixed_profile,p981_proof_a_av_scene_model_is_named_rejected}`；
  待 985 确认该 A 子面边界。
#### D-981-GLOBAL-CLONE-GAP — GlobalSet 借用写入的 Clone 分支发射不可验证 MIR（2026-11-18，review-C ①登记，medium/latent；**2026-11-18 关闭（语言侧 AV 残余批 #1）**）

- **现象**：owned lowering 的 `GlobalSet` 调用点在 `arg_ty != cell_ty`（现实形状：record 参数槽经 BorrowView 保留基槽型）时发射 `Clone{dst: Record, src: RecordView}`，mir_verify 以 `mir.clone-type`（精确枚举等价）与 copyable-clone 双规则拒绝——该分支在当前覆盖下**不可达**（AGE 资源写路径的实参槽即 owned record，走直写），一旦到达则具名失败（fail-closed，非静默错值）。
- **边界**：record 全局（尤其含 Str 字段的非 copyable record）无用户源级用例——`tint/material` 是引用事实不是值函数。
- **owner/关闭条件**：语言侧 owned 车道后继（B-W1/W3 触碰全局写时）——按需实现"视图→拥有"的合法拷贝指令（Copy/Clone 按可复制性分流或显式深拷贝 op），补一条 record-全局用户源正反例后关闭；未修期间该分支保持 fail-closed。
- **范围扩展（2026-11-18，IF-981-GFX-AV-SEAM review-D）**：同一缝覆盖 gfx 纯值构造器的 **record 实参**（`frame2d.at` 的 Image2D 经借用视图到达、Aggregate 需 owned 槽）——命中时 `lower.age-gfx-view-arg` 具名拒并引用本债（scalar-only 构造器今天可执行）；关闭条件同上（合法视图→拥有构造指令落地 + frame2d.at 端到端 AV 正例）。
- **关闭记录（2026-11-18，语言侧 AV 残余批 #1，auto-lang `106a0f6ac`）**：CLONE 正式成为**唯一的视图→拥有跨接指令**——mir_verify 放行 `Clone{dst: Record(r), src: RecordView(r)}`（同名 nominal record；COPY 无法跨视图故标量 record 也经此形、深克隆退化为值拷贝），异名仍 `mir.clone-type`；gfx 构造器 record 实参与 GlobalSet 视图写入改为发射 Clone 跨接（不再具名拒）。证据三层：① mir 级单测（资源/标量 record 准入、异名拒）；② av-core 执行级深拷贝独立性（克隆改写自身 Str 字段后原件长度不变——浅别名会红）；③ AGE 源级 `frame2d.at(img,..)` 整包过 verify + `var g Mesh2D` 从视图参数写入过 verify（变异重放：禁用跨接臂两用例精确红）+ 异名端口前门具名拒。`frame2d.at` 的**运行时执行**仍待 UI058 宿主注入 Image2D 身份（image2d.png 保持 host-identity 车道拒）——该边界归 UI058 T-03，不是本债。

#### D-981-AGE-F32-SURFACE — AGE 面的 f32 注解/运算面未交（2026-11-18，UI058 T-02 联冻时具名登记，medium；**2026-11-18 关闭（AV 切片 `be8480cae` + A2R 同源腿 `a4950f0b5`）**）

- **现象（三处，均不是"没测"而是"面不存在"）**：①`ann-ty`/`ret-ty` 无 float/f32 臂（`auto-source.at:1375-1376,1400-1401` 只在 numeric/aggregates/scheduler/packages-aggregates-ct），而 `f32` 在 age-package 是**关键字 token**（L155）⇒ `fn f(x f32)` / `-> f32` / `let x f32` 在 age-package 解析失败；②`model` 字段 f32 能过文法但**具名拒** `source.age.component-unsupported`（两个 AGE 面同码，`plan981_model_field_types.rs:116-123`）；③text-record **atom 面未登记 f32 二元运算/比较**（`plan981_gfx_seam.rs:7-10` 边界声明；typecheck 层已接受同型数值对，`typecheck.rs:489-532`）。
- **已通的部分（不重复实现）**：f32 **值**面——浮点字面量、场景行 `AgeSceneValueFn` 真值、端口字段（`AGE_PORT_FIELDS`）、gfx 服务结果；AV owned 车道已映射 f32（`62d34e3df`）。
- **影响**：UI058 最小俯视链的移动积分（`x = x + vx * dt`、位置/速度 f32 字段）无法用 Auto 表达；981 §9 的 T-02 联冻表因此把 f32 记为"拼写已冻、能力未交"的 981 前置。
- **owner/关闭条件**：981 LANGUAGE＋RUST（B-W1/W3 触面）。关闭 = 三处同词 `f32` 落地（文法注解位 ＋ model 字段域 ＋ atom/lowering），AV 与 A2R 各一条真实执行用例（同型四则/比较、字段持有、改值可见），并同步重基线 age-package 的 grammar id（`plan981_grammar_scope.rs` 同提交更新，13 邻居逐字不变）。
- **状态**：**closed（2026-11-18）**——关闭条件逐项核对：①三处同词 `f32` 落地（`ann-ty`/`ret-ty` 注解位、`field_type` 字段域、`text-record.atom` 11 个 BinOp case + `neg_f32` 与 lowering）；②AV 真值（`plan981_f32_surface.rs` 5/5：`x=x+vx*dt` 1.0/2.0、全算符表、混宽具名拒）；③A2R 真跑（`plan981_age_package_a2r.rs` 真实 rustc：x=3.0/y=1.5→`value:7`，`vx` 变异→`value:0`）。**余项移出本债**：跨仓消费窗口/呈现登记为 `D-981-F32-CONSUMER-WINDOW`；文本叶呈现 f32 与 `f64`/`double` 仍不在本面（具名）。
- **进展（2026-11-18，AV 切片 `be8480cae`，合并树 `6deef24b6`）**：三处里两处已落地——①注解位（`ann-ty`/`ret-ty` age-package f32 臂，grammar id `6c1bb477…`→`2d1e0547…`）；②model 字段（`field_type` → `Float`，两面同码；`ExprKind::TypedLit` 透传是配套真阻塞修复）；③Atom 面补 11 个 f32 BinOp case + `neg_f32`（`x = -vx` 此前在绑定期 `bind.unknown-case`，复审发现后同批修）。AV 证据：`plan981_f32_surface.rs` 5/5（`x = x + vx*dt` 1.0→2.0、全算符表、混宽具名拒），core `plan981_model_field_types` 6/6，981 家族 core 229/AV 28。**仍开**：A2R 腿（用户 2026-11-18 明示"AV 证据可先交 UI058，完整关闭仍按原条件补 A2R 实测"）；`ComponentFieldValue`/auto-ui `AceStateValue`/TS 能力/文本呈现的 F32 跨仓同窗；文本叶呈现 f32；`f64`/`double`。另记录两个已知边界：text-record 描述符的 f32 词汇扩宽为四面共用（非 AGE 面拼写不出 f32，接受）；`uses_f32` 条件发行为启发式（若 f32 经 record/全局进入 text-record 面且行内无 f32 表达式会漏 `t_f32`，今天不可达）。

#### D-981-F32-CONSUMER-WINDOW — F32 状态读与呈现的跨仓同窗（2026-11-18 具名，medium）

- **现状**：f32 状态在 ACE 侧已可执行（AV `execute_component_def` → `Value::F32`；A2R 同源腿 `a4950f0b5`），但**产品消费面**仍只有 int/bool/str：`ace_av::age_component::ComponentFieldValue` 无 F32（`observe_component_states` 对 f32 具名拒并指向宽值出口）；auto-ui `AceStateValue` 无 F32，且 `ace_state_bridge::From<&ComponentFieldValue>` 是**穷尽匹配**——任一侧先加变体都会让另一仓编译红，故必须同窗。
- **同窗改动清单**：①ace_av：`ComponentFieldValue` 增 `F32(f32)`（建议 `PartialEq` 而非 `Eq`，NaN 按 IEEE；若必须 `Eq` 则改按位承载）、`InitialValue` 增 `Float(f32)` + `validate_initials` f32 分支、窄观察通道映射。②auto-ui：`AceStateValue::F32`、`ace_state_bridge` 的 `From`/initial 映射、`ace_native` 种子、`ace_ts_provider` 类型串 `"f32"`、`ace_node_desktop` 读状态/渲染/数值输入四处穷尽匹配。③呈现：f32 → 最短往返十进制（Rust `{}`），不做本地化；**文本叶呈现 f32 单列**（原子编码 i32 面）。④证据：ace_av 枚举/种子单测 + auto-ui 读-显示-种子用例 + 一条真实 AGE f32 状态源（UI058 T-02 先证路径）。
- **owner/关闭条件**：981（ace_av 侧）＋ auto-ui/UI058（或 980 包感知桥 owner，消费侧），**同一 merge window**；关闭 = 上述四处穷尽匹配同窗改完、两侧全绿、一条真实 f32 状态读+显示用例。
- **状态**：open（不阻塞 spawn/f32 语言面；阻塞 UI058 用 **typed 读**消费 f32 状态与 F32 呈现。UI058 今天可用 `execute_component_def` 取 `Value::F32` 先证）。
- **进展（2026-11-18，981 侧 ready）**：981 侧已备在**分支** `plan-981-f32-window` @ `17fafb1d9`（基 master `216a79385`，未合入）：`ComponentFieldValue::F32(f32)`（**按位相等**、保留 `Eq`）、`InitialValue::Float(f32)`（`TypedLit` 按位脱糖；Int 种子不隐式提升）、窄通道 `observe_component_states` 映射 f32；验收用例 6/6（1.25→1.5 源内初值与 props 种子两条路径 + Int 种子具名拒），980/981 家族 av 50/50、core 230/230。**窗口协议**：980 以 `AUTO_LANG_ROOT` 指向该 SHA 联合编译 → 双方同窗合入（981 先、auto-ui 紧随）→ `ace-source ace-av` + auto-ui 固定组 → 失败则双方同窗回滚。**980 回签前该分支不得 fold 到 master**（否则 auto-ui master 穷尽匹配红）。回签须写明所验的**组件桥**；包桥 F32（现只观察整数、无 props/initials）另案。呈现按 Rust `f32` `Display`（可往返、与地区无关），验收显示文本 `1.5`。
- **用户裁定（2026-11-18）**：同意同窗方案与分工（981=`ComponentFieldValue`/`InitialValue`；980=`AceStateValue`/状态桥/TS 类型/呈现）；**由 980 的 `auto-ui-runtime` owner 回签**，UI058 提供真实业务验收用例；两侧先配对提交联合编译验收，再同一窗口合入。呈现拍板=Rust `f32` 默认 `Display`（可往返、与地区无关）。验收=真实 AGE 状态源从 `1.25` 初始化、一次更新到 `1.5`，逐项核种子/状态读回/界面显示。**尚未由两仓 owner 正式回签**；本债状态保持 open。

#### D-981-GFX-PORT-ABI — 端口结果宿主 op 的多字段返回 ABI（2026-11-18 `IF-981-GFX-HOST-PORT` 第一片具名，medium；**2026-11-18 关闭（`5ee4d23c0`）**）

- **现状**：宿主派发已交 13 个**标量结果** op（`input.*`/`tick.dt`/`row.*`/`render2d.*`，`267cbc4b9`）。返回端口的 3 个 op 仍 fail-closed：`query2d.segment`/`query2d.sweep`（Cast2D/Sweep2D）与 `image2d.png`（Image2D）在 lowering 具名拒 `lower.age-gfx-port-result`——MIR 一条指令只写一个结果槽，端口 record 需要多字段宿主返回。
- **两个候选（择一，须与 UI058 联冻）**：①**多字段宿主返回**：新指令/形态（如 `HostCallRecord { dst_fields: Vec<SlotId> }`）把 provider 返回的字段逐槽写入，保持端口=record 的现有类型面；成本=MIR/ABC/verify/lowering 四处 + AV 运行时。②**handle + 0-credit getter**：查询返回不透明 i32 token，`.hit/.t/.point_x` 等字段读降成 0 credit 的宿主 getter（与 021 token 语义同源）；成本=端口表示从 record 改为 handle，影响既有 seam 用例与类型面。
- **owner/关闭条件**：981（LANGUAGE/SESSION，与 UI058 联冻）；关闭 = 选定 ABI 落地，fake provider 下 `query2d.segment/sweep`、`image2d.png` 三条 AV 真跑用例（typed 字段值）+ 端口字段读 0 credit + 价目/预算不变；期间 3 op 保持具名拒（不伪造 record）。
- **状态**：**closed（2026-11-18，`5ee4d23c0`）**——按用户裁定"一次宿主调用返回完整 typed record"，并**实证复用现有面**：`AgeGfxReturn::Record(fields)` 由 provider 按 `AGE_PORT_FIELDS` 声明序返回，AV 在调用点按调用槽的 nominal record 逐字段复核（`age-gfx.result-shape`/`age-gfx.result-type`、零效果）后经 `Value::Record` 一次发布；**未新增 MIR/ABC 形态**（沿用 `MirInstr::Call` + record 槽 + `commit_slot_write`）。证据：`plan981_gfx_host.rs` 7/7——segment `point_x+point_y=3.0`（8 credits）、sweep `start_overlap=false`（16）、`image2d.png` `byte_length=16`（1），每条查询 provider 只收一次调用、端口字段读 0 credit；形状/类型不符具名拒。`execute_without_host` 负控：无 provider 时实际执行即 `age-gfx.host-unavailable`（不伪造）。**未纳入本债**：G1（`shape2d.layer`）与 G2（hook-local `let`/`if`）仍待下一批（裁定已定）。

#### D-981-EVENT-A-REMAINDER（2026-11-16 具名；2026-11-17 A/B 归属确认；**2026-11-17 关闭（B-W1 交付）**）

- **A-required 子集（已交，985 三键）**：具名/匿名 unit 消息、变体/原 span 保真、跨块重复变体拒、
  第二个具名集合拒、未知消息 handler 拒、handler 参数名/span 保留、参数派发**具名拒**、payload
  声明合法但无值派发**具名拒**、#6i 语法身份重基线（语义差记录）。证据：`plan981_event_a.rs`、
  `s2_age_routing.rs`（dispatch 零效果）、review-66/68 pass、绑定 `24b4ba4a7`/`771be6a9`。
- **B 子集（B-W1，2026-11-17 已交）**：载荷/参数的**执行**语义（声明→typed 参数→唯一 verify→
  dispatch）、逐项 arity/type/重复 binder/未绑定名诊断、AV 队列/宿主调度/世代/所有权——
  `IF-981-EVENT-PAYLOAD-B`/`IF-981-MSG-B`/`IF-981-PARAMS-B` 交付（auto-lang master `f4158e499`
  +`7b127afc8`、auto-ui `d5e92deb`；review-B pass；A 期"参数一律不可执行"的 fail-closed 兜底
  被真实语义取代）。**关闭**。980 B-AV/B-WEB 消费与 V-EVT-B-ORIGIN 归 980 原任务，不再是本债。


- **已交（A 子面）**：`IF-981-EVENT-A`（auto-lang `01c90e269` / auto-ui `4e3ab1f7`+`90fdc84c`）——
  具名/匿名 unit 消息、变体/原 span、重复变体拒、参数名保留、带参 handler 与 payload 投递的
  **具名拒 + 零效果**、grammar 身份按 980 #6i 重新基线。
- **仍开（B 侧，不属 A）**：~~参数/载荷的**执行**语义（声明→typed 参数→唯一 verify→dispatch）、
  AV 队列/宿主调度/世代/所有权、980 B-AV/B-WEB 的真实消费~~——**已由 B-W1 关闭**（见上）。
- **不冒充**：A 交接不代表 MIN-A-AGE 全 UI/2D/3D 验收通过，也不代替 985 T-A03/T-A04 的独立复审。
- **下次触碰**：`age_identity()` 首值是逻辑计数器，代码注释里的 "PID" 措辞待统一（review-67 R67-7 / review-68 R68-4，info）。
## D-980-981-EVENT-PHASE — 三消息缺口与整包等待拆分（2026-11-16，仅规划，未关闭）

| 原问题/当前事实 | A承接与关闭条件 | B承接与关闭条件 |
|---|---|---|
| 980 round39/40把M2A-08、UI-W2-AC与事件三缺口列等待；981旧记录按980 executing拒收A正式源，形成阶段混淆。980 NATIVE A早已正式交，#6i具名msg/handler参数语法也已落主；常量体spliced成功不是typed参数执行证明。 | 981 T-01＋LANGUAGE/SESSION/PROOF I/V/R[A]拆V_PENDING_INPUTS，保声明/参数/span，真实unit/最小事件、资源/关闭/恢复；不支持payload具名零效果拒绝。取980正式源/原测试oracle并独立R/fold，985 T-A03/A04拒错版/缺A输入，A全齐才A05。实际最小源用到的载荷须先补，不改业务规避。 | 981 LANGUAGE I/V/R[B-W1]交PAYLOAD/MSG/PARAMS-B，SESSION接typed AV队列/资源，980 B-AV/B-WEB逐组真消费并读参对独立值/DOM，后续1068 W2/980-981 RUST W3沿原合同。payload/type/arity/卫生绑定/来源/错误/资源/完整旧例全验，不以#6i或旧fallback关闭。 |

#6i原债名`D-980-WEB-GRAMMAR-981-FREEZE`（r41收据所报两条冻结身份红）现明确归981 T-01/LANGUAGE[A]核规则/Schema/构造/原span差额、其它profile、冻结期望/SDK/cache与原例/错身份负控，独立phase正式交后985接收；不只换hash，不据规划关闭或挪B。

权威为[980 r15](980-ace-m2-autoui.md)、[981 r17](981-ace-m2-age.md)、[985 r24](985-ace-m2-certification.md) EVENT-SPLIT。前置按批，不取三条件AND；不重开979、不新增计划。本文只登记owner/关闭条件，不声称代码修复/产品PASS，不覆盖既有SESSION-MULTI/EXIT等独立债项。

### D-981-SESSION-MULTI — SESSION 宿主面单组件与双 node 字段撞名（2026-11-16，auto-ui `3e63fa0d`，V 前置）

| 缺口 | 原证据/旧义务 | owner/关闭条件 |
|---|---|---|
| ①（**2026-11-18 关闭**：组件选择器已交 auto-ui `3604f2f2`；`ForNode` 场景扩展 + 宿主 `send_to_component`/`send_args_to_component` + 永久双组件 2:1 用例 s2/AV——lang `62d34e3df`、ui `1775f96d`，review-C pass）宿主 `exits()/request_layout()` 只读首组件，双组件 2:1 事件链不可表达；② 两个 node 同名 model 字段在包级撞 `__age_state_0_<field>`（`source.module-duplicate-declaration`），普通两个 Counter 无法同包 | 981 review-64 R64-3/R64-4；`plan981_*` 双组件用例缺宿主面 | ① 组件选择器/逐组件观察与布局 API 已交（auto-ui `3604f2f2`）；**剩余**：AV 场景 op 是实例级，组件级 2:1 调度需 ACE 场景扩展 + 永久双组件 2:1 用例；② **已关闭**（auto-lang `e36b7ffcd`）：状态函数按节点消歧（node 0 保持 `__age_state_0_count`，其余 `__age_state_n<node>_<inst>_<field>`），包前门/描述读回/AV 观察共用 helper；A2R 单节点合同复跑未变 |
### D-981-MODULE-GLOBAL-A2R — 模块级 const/var 的 A2R 目标合法化（2026-11-16，落主 `1738c2a1c`，具名缺口；**2026-11-18 关闭（auto-lang `694908d8c`）**：路线①的 CheckedModule 层实现——绑定器事实（符号/可变性/init 链）经 `ModuleGlobalsPlan` 钉进 CheckedModule，SemanticView 仅在 plan 在场时放行 `module.global.*` 访问器（无 plan 路径维持旧拒），a2x-rust 生成 `static mut` 读/写 + 生成 main 在入口前执行 init 链；真实 rustc 关闭用例（跨模块 init 40 + set/get 双路径 + const 读 = 5，变异重放红）+ 旧 V-R-FAIL 负控按关闭条件翻正。剩余具名边界：计算面标量以外的全局类型（Str/record/容器）仍具名拒——AGE 资源端口全局的 A2R 面另行联冻）

| 缺口 | 原证据/旧义务 | owner/关闭条件 |
|---|---|---|
| 含模块级 `const`/`var` 的包图在 `SemanticView::from_checked` 被 `module.global.*` intrinsic 拒（V-R-FAIL 负控）；A2R 消费 **HIR**，而全局的 init 值/可变性只在 MIR 降级里出现，HIR 无此事实 | 981 §6.7/§9（R60-8/R59-5 收据旁）、`plan981_age_package_a2r.rs` 头注释、`plan981_rust_public.rs` V-R-FAIL | RUST 批（B-RUST-I 后继）：二选一——① HIR 承载 global 的 init/mutability 事实（`core/src/hir.rs` + `lowering/src/hir_adapter.rs`）后 A2R 生成 `static`/`static mut` 与读写；② A2R 改消费含 globals 表的 MIR。关闭条件=真实 rustc 腿跑通含 const/var 的包图 + 原 V-R-FAIL 负控改为正例/保留对照 |
### D-985-A-FREEZE — A正确性必闭与B研究/载体迁移分账（2026-11-16，仅规划）

权威为[985 r23 A-FREEZE](985-ace-m2-certification.md) F01..35逐项表和[1066 r3](1066-autodown-migration-gap-closure.md) A/B切片。本记录不关闭任何债项：1027/28只复用其正式交付范围；1024审计仍reviewed 4/5、T-05未交。A八个正确性包1029、1031–1037当前均未实施/未交，尤其1035 RES-01/02/03必须实际值/资源/失败后恢复与充分反证/独立来源；不能只补故障标题或把注入Infra强改Resource。F03/05/08/12约束及F14/20守恒由985 T-A03/A04核。

1030历史864外层及1038结构研究B，若实际A消费864则先提升；1066两个缺result/九空H/正常路径零作者写入/真实选择证据属A，原T-12[A]/T-13[A]正式交片。D-1062-CLOSURE其余S/N/P/C载体/v2/proposal/250编译完整迁移在B按原任务关闭，旧根/条件/1170角色/独立oracle不减，原D-1062债表继续有效，不因后移写PASS。所有新负控/adapter/矩阵分类与正式A收据待原owner实施/复核/合入；本轮无实现或产品验证。

### D-981-EXIT-CONTRACT — SOURCE 期"单出口"契约被 r13 AGE-L03 撤销（2026-11-16，落主 `1738c2a1c`；**2026-11-17 核验关闭**：旧 979"恰一出口" oracle 失效，新契约=多直属出口+纯函数选择，永久用例 `plan981_v_harness`（view+view-portrait 并存/方形回退）与 `plan981_proof_a`（View+View2d+View3d 三出口选择）已落主）

| 缺口 | 原证据/旧义务 | owner/关闭条件 |
|---|---|---|
| 979 SOURCE 交付（V-11/detail 行）可能记录"一个 node 恰一个 view 出口、混合出口必拒";r13 AGE-L03 现允许不同键并存（`view`+`view-portrait`、`view-2d`+`view-3d`），同键重复仍拒 | 981 §9 review-59/60/61 收据；`plan981_view_exits.rs` 多出口用例；`61155ce37` | 979（已归档）：按**落主 SHA**（`1738c2a1c`）重跑 V-11/detail 相关行；若其判据依赖"混合必拒"，改判为"不同键合法、同键重复拒"并在 979 归档件补注。关闭条件=复核记录 + 判据一致 |
### D-1062-CLOSURE — AutoDown收口遗漏（2026-11-16，只规划，未修复）

原[1062](archive/1062-remaining-code-cases-to-autodown.md)保持归档/原交付证据；全量收口声明已事后更正，统一owner为[1066](1066-autodown-migration-gap-closure.md) drafting 0/13。以下不因新计划建立而关闭：

| finding / 优先级 | 实际残留 | owner任务与关闭条件 |
|---|---|---|
| F-1062-S / P2 | 第76固定组scheduler 11例/11检查仍旧围栏，已在原1062交付祖先链中 | 1066 T-04/09；逐项v2+真实actual/负控后切include，重扫当前全组 |
| F-1062-N / P2 | 四个公开Test.run_*_dir可达的发现/执行仍依赖旧源码和oracle；五根1050项虽有doc但未全接线 | 1066 T-02/03/08/09；原集合/比较器/条件守恒，doc-only可发现执行，旧文本污染无影响/缺doc硬错 |
| F-1062-P / P2 | 两个a2r工程读main.at；250子项编译门测试体读旧源并调用rustc | 1066 T-05/06；5源/19原断言doc消费，250真实编译/ledger义务保留，日常无隐式编译、专项准备/验证 |
| F-1062-C / P1 | 普通conformance_bootstrap读30旧input.at并覆写仓内expected，错误仅打印；“仅proposal可写”未实现 | 1066 T-07；退出普通生成器注册，显式scope候选/写入保护与子失败，33固定独立验证及原trim不减 |

现状更正见[收口Spec](../specs/auto-test-case/document-migration-closure.md)。禁止用新增文档数、旧快照子集全绿或archived状态代上述实际入口关闭；已迁75组的有效证据保持，不倒填或抹除原历史。

### D-975-MODULE-LOAD / D-973-DEFER — 本轮实际承接（2026-11-16，只规划，未修复）

| 缺口 | 原证据/旧义务 | 实际owner任务 | 关闭条件/边界 |
|---|---|---|---|
| public/private跨profile模块与std装配 | 975 r9 §10，真实json私有helpers/text-record pub冲突；973装配域原泛称未接收 | [1064 r2](1064-ace-stdlib-byte-str-deferred-surfaces.md) T-MODULE-I/V/R/D | canonical原源＋exports/可见性/冷恢复/错误span＋真实consumer/独立oracle，经独立phase复核正式交IF；不能删pub/全pub镜面源/仅parse |
| B1正式来源 | 975已实现TextFromChar/多端源码，不等于主线正式切片 | [975 r10](975-ace-m2-stdlib-data.md) T-B1-V/R/D | 原语各适用端/owner/指纹/错误独立实跑及正式来源；不等MODULE或整包975 |
| byte→Str/D01..09/编码解码/KV/ZIP与AV×C/Rust读出参 | [973归档](archive/973-ace-m2-stdlib-io.md)原D表/967帧边界 | 1064原T-02/03/04＋T-KV/T-FRAME | 原D09真实Option/List、ZIP原required方法/预算、KV重开/失败保旧及各端证据，读帧沿967 owner实现，不再无主等待 |
| AC系统操作真实OS结果 | 973原F1，50符号原stub=-10 | [1065 r2](1065-ace-ac-sys-real-bodies.md) T-01..04/05/06 | Windows W36真body/独立OS/资源，N14具名拒绝，Linux代码/完整用例交1063 NOT_RUN；旧N stub绿不代W |

[985 r19](985-ace-m2-certification.md)按原D/A行及MODULE/B1子行接真实source/测试与剩余；973已归档不重开，后继未实现不冒PASS，也不豁免完整M2-A库/AC/coverage。此表是原问题的当前owner补充，不重复立项、不新增“已关闭”结论；本轮不实施/运行/清理。

### D-M2-GODOT-TARGET-SCOPE — 用户后置Godot目标（2026-11-16，非本版M2阻塞）

- **决定/来源**：用户本轮明确去掉ACE M2的Godot支持；范围权威为[Design55 §5.1](../design/55-ace-m2-complete-language-and-product-replacement.md#51-m2目标范围裁定godot后置ts按生产消费闭包2026-11-16当前优先)、`M2-TARGET-SCOPE-20261116`。这是版本范围变更，不是实现PASS或因缺工具自行豁免。
- **原义务与owner**：[977](977-ace-m2-other-targets.md) r10的GD/SCENE六任务、[982](982-ace-m2-man-gen.md) r7的GODOT三任务及原AC/V转各Plan §9；旧GDScript/TSCN源码、用例、预期和原ID留存。未来Godot目标路线再经用户授权规划，本轮不另建Plan。AGE自有Node/2D/3D/光影不在后置范围；共享旧源的普通Auto语义/其他required后端保留。
- **当前执行去向**：[985](985-ace-m2-certification.md) r17/T-A03版本化继承旧162行矩阵/adapter，按目标腿记`user-deferred/not-required`及决定来源，不计PASS/无理由NA；[986](986-ace-m2-release.md)/[987](987-ace-m2-retirement.md) r9保证发行宣称/真实可达闭包一致，不支持的新ACE Godot请求具名拒绝。旧VM/A2R和生产Vue/Ark旧TS emitter仍须退役。
- **后续条件**：将来明确重纳入某版本时，原owner按保留源/义务重核真实provider、Godot工具链、脚本/场景/工程运行和独立oracle，再独立复核交付；当前不等待Godot安装。本条保持“用户后置、未实现/未验证”，不能冒关闭；当前范围台账落地由985/986/987原任务检查。

### D-1024-AUDIT — ACE静态审计发现承接（2026-11-13，后继风险未修）

来源：[1024当前逐项分配](archive/1024-ace-m2-code-quality-and-refactoring-audit.md)，r2、源码81d8fc03f10f4a7d179b0bc3a917602406ed7b91；只读审计复审通过不等于产品修复/运行通过。以下35项各有主owner/具名关闭case；confirmed只确认所述静态机制，candidate/收益unknown及正向实践单列。F12不计缺陷，F14静态映射部分已闭，F20保原正式验收与分档。各承接Plan按case取得真实反例/邻例、修复及独立review后更新，登记不批准延期或豁免。

2026-11-17 更新：承接 F04/F07/F09/F11/F13/F15 的 [1038 研究包](archive/1038-ace-reuse-candidates-and-cost-decisions.md) r3 已复审并归档（6/6，SD-00 无规范增量）。六项决定：D04 go（先按合同实施首个有界切片，含补 i32 陷阱 oracle）、D13 go（仅 mir_verify init family 一个私有边界）、D15 go（5 处纯文档更正）；D07/D09/D11 为 retain/no-go 并具名重开前置。研究决定不使 F 行进入“已修”：上表状态只表示决定已出，实际实施/更正仍归后继有界 Plan 与各自关闭 case。

| 发现 | 优先级 | 证据分类/边界 | 主owner Plan | 关闭case | 当前状态 |
|---|---|---|---|---|---|
| F01 | P1 | 算法保真缺口；真实PE后果未测 | [1027](1027-ace-native-utf8-edit-fidelity.md) | UTF-01/02 | 技术未知/修复未闭 |
| F02 | P1 | 同类嵌套/unwind恢复缺口 | [1028](1028-ace-scoped-observation-restoration.md) | OBS-01/02 | 技术未知/修复未闭 |
| F03 | P2 | 文案耦合确认；替代方案候选 | [969](969-ace-m2-facade.md) | AUDIT-03 | **已修@969**（结构化SurfaceFact选路，消息文本零参与；native 3 E2E+消息无关单测，2026-11-15） |
| F04 | P2 | 52行机制重复；复用候选 | [1038](archive/1038-ace-reuse-candidates-and-cost-decisions.md) → [1069](archive/1069-ace-1038-d04-i32-arith-and-d15-comments.md) | REUSE-01 | **已修@1069**（i32 机制单一 owner `native/src/lower_arith.rs`；8 个真实 PE 反例覆盖 Div/Rem/Add/Mul；COFF 前后逐字节相同；`cargo t ace-native` 329 绿） |
| F05 | P2 | 职责分散；不可整套删除 | [970](970-ace-m2-sessions.md) | AUDIT-05 | 技术未知/修复未闭 |
| F06 | P1 | 条件性重试缺口；仅历史测试consumer | [1030](1030-ace-av-864-failed-edit-transaction.md) | AVTX-01/02 | 技术未知/修复未闭 |
| F07 | P2 | 转换事实；收益未知 | [1038](archive/1038-ace-reuse-candidates-and-cost-decisions.md) | REUSE-02 | 研究已决 retain@1038（收益 unknown；重开前置：1017 同源归因+授信面证明+G1002） |
| F08 | P2 | profile权威差额；无成功fallback证据 | [969](969-ace-m2-facade.md) | AUDIT-08 | **已修@969**（事实权威表+4守卫；未覆盖域具名保留不强删，2026-11-15） |
| F09 | P2 | 依赖/宿主混合事实；成本未知 | [1038](archive/1038-ace-reuse-candidates-and-cost-decisions.md) | REUSE-02 | 研究已决 retain/no-go@1038（拆crate收益 unknown；保留 core 执行器与 subproc 委托） |
| F10 | P2 | reader有界且差异确认；协议后果待核 | [1034](1034-ace-worker-source-and-parent-bounds.md) | IPC-02 | 技术未知/修复未闭 |
| F11 | P2 | 同源不等同合同；共享候选 | [1038](archive/1038-ace-reuse-candidates-and-cost-decisions.md) | REUSE-02 | 研究已决 no-go@1038（保留双 no_std runtime；重开前置：符号/预算/trace/取消等价表） |
| F12 | 保留约束 | 正向复用基础；非缺陷 | [978](978-ace-m2-build.md) | AUDIT-12 | 非缺陷，长期保留约束 |
| F13 | P2 | 维护热点；拆分候选 | [1038](archive/1038-ace-reuse-candidates-and-cost-decisions.md) → [1070](archive/1070-ace-1038-d13-mir-verify-init-module.md) | REUSE-03 | **已修@1070**（单一边界：`mir_verify/` 目录模块 + 私有 `init.rs`；公共 API/凭证/预算/拒绝码不变；`cargo t ace-av` 1360 绿） |
| F14 | P2 | 静态保留账已闭；迁移/运行覆盖待认证 | [985](985-ace-m2-certification.md) | AUDIT-14 | 静态映射已闭；迁移/认证后继 |
| F15 | P3 | 陈旧注释；非依赖违规 | [1038](archive/1038-ace-reuse-candidates-and-cost-decisions.md) → [1069](archive/1069-ace-1038-d04-i32-arith-and-d15-comments.md) | REUSE-03 | **已修@1069**（core/av-core/native 头注释与 core Cargo description 共 5 处；无依赖/身份变更） |
| F16 | P1 | 内部计数先预留；真实allocator后果未测 | [1029](1029-ace-restored-input-and-lease-bounds.md) | ADM-01 | 技术未知/修复未闭 |
| F17 | P2 | 零租约索引增长；非整树泄漏 | [1029](1029-ace-restored-input-and-lease-bounds.md) | ADM-05 | 技术未知/修复未闭 |
| F18 | P1 | 源与SHA两读；未证明父侧误PASS | [1034](1034-ace-worker-source-and-parent-bounds.md) | IPC-01 | 技术未知/修复未闭 |
| F19 | P2 | 预读无cap事实；合法上限需决定 | [1034](1034-ace-worker-source-and-parent-bounds.md) | IPC-02 | 技术未知/修复未闭 |
| F20 | P2 | 固定选择差额；不否定M1原验收 | [985](985-ace-m2-certification.md) | AUDIT-20 | 技术未知/修复未闭 |
| F21 | P1 | Pratt引用未验；panic未运行 | [1029](1029-ace-restored-input-and-lease-bounds.md) | ADM-02 | 技术未知/修复未闭 |
| F22 | P1 | commit缺负依赖；错误target未执行 | [1031](1031-ace-query-negative-dependency-commit.md) | NEG-01/02 | 技术未知/修复未闭 |
| F23 | P2 | size/tag/EOF缺口；上层仍可能拒 | [1029](1029-ace-restored-input-and-lease-bounds.md) | ADM-03 | 技术未知/修复未闭 |
| F24 | P1 | typed接受态部分改写；未运行 | [1032](archive/1032-ace-native-typed-batch-atomicity.md) | NTX-01/02 | **已交付**（PLAN-1032 r3 @`45fcd50f4`，归档于 `docs/plans/archive/`；NTX-01/02 永久断言 + 冻结组 298/298；A 出口消费见 985 T-A03/A04） |
| F25 | P1 | resident/SHA/anchor缺单一接受点 | [1033](1033-ace-a2x-late-publication-atomicity.md) | AXTX-01/02 | 技术未知/修复未闭 |
| F26 | P2 | AV到达字段错误；非语言假PASS | [1037](1037-ace-cte-named-walk-and-attempt-facts.md) | CT-02 | 技术未知/修复未闭 |
| F27 | P1 | 局部父等待无界；进程树后果未测 | [1034](1034-ace-worker-source-and-parent-bounds.md) | IPC-03 | 技术未知/修复未闭 |
| F28 | P1 | continue绕隐式推进；有限模型区分 | [1036](1036-ace-loop-latch-and-cooperative-poll.md) | LOOP-01 | 技术未知/修复未闭 |
| F29 | P1 | 闭区间MAX后多加一；未运行 | [1036](1036-ace-loop-latch-and-cooperative-poll.md) | LOOP-02 | 技术未知/修复未闭 |
| F30 | P2 | 正常例冒故障标题；真实fault未测 | [1035](1035-ace-aggregate-resource-classification.md) | RES-03 | 技术未知/修复未闭 |
| F31 | P1 | paged条目/跨度准入缺口 | [1029](1029-ace-restored-input-and-lease-bounds.md) | ADM-04 | 技术未知/修复未闭 |
| F32 | P1 | Named CT子树遗漏；真入口未运行 | [1037](1037-ace-cte-named-walk-and-attempt-facts.md) | CT-01 | 技术未知/修复未闭 |
| F33 | P1 | Named字段融合有panic分支；未运行 | [1035](1035-ace-aggregate-resource-classification.md) | RES-02 | 技术未知/修复未闭 |
| F34 | P1 | 资源分类差额；不强求各表示owned相同 | [1035](1035-ace-aggregate-resource-classification.md) | RES-01 | 技术未知/修复未闭 |
| F35 | P1 | continue绕回边poll；运行影响待量化 | [1036](1036-ace-loop-latch-and-cooperative-poll.md) | LOOP-03 | 技术未知/修复未闭 |

### D-1322-A2X-GATE — Windows ACE/A2X 共享回归阻断（2026-12-10，关闭）

- PLAN-1322 r2 先前的 Windows `ace-a2x` 为 661 PASS、9 FAIL、15 SKIP。最终冻结组 670 PASS、0 FAIL、15 SKIP，A2PY catalog、Web Rust 源边界与七项 PLAN-981 原判据均通过。
- A2PY 按实际端口表核对并保留八个外部视图拒绝。Web 守卫区分发射文本和编译器依赖。独立标量入口仅省略未被引用的受检生成视图。
- 修复 `cf00499c3390b7d08878d3170f5c685e01f14cb5` 已合入。重现条件与结果见 [PLAN-1322](archive/1322-a2r-dynamic-list-recovery.md#9-复审记录) 和 [最终复审](../reviews/1322-a2r-dynamic-list-recovery-review.md#最终复审--2026-12-10)。

<a id="d-1015-ui-add--013静态生成addtodo输入未同步2026-11-12m2-autoui修复项开放"></a>

### D-1015-UI-ADD — 013 静态生成 AddTodo 输入未同步（2026-12-12，M2 已关闭）

- [PLAN-1324 r2](archive/1324-m2-windows-app-acceptance.md) 按 [RC-UI-01](reports/split-refactor-recovery-objects.md#rc-ui-01ui独立交付包) 复验。使用正式 Rust 生成及类型化后端。R6 A、缺资源 B 拒绝后的 A、B、恢复 A 四次独立实窗均由 4 增至 5，勾选后读回各自标记。坏包退出 1，活动版本和 A 内容保持，A/B 各核 3150 个文件。保留 1015 旧包失败、M1 边界与 Vue 未验证说明。
- 以下为原排期和历史判据，状态以本次关闭记录为准。

- owner：auto-ui源/生成器域；依据[1015归档§10.5](archive/1015-split-refactor-closeout-supplement-and-contract-alignment.md#10-待澄清事项)所记用户裁定“回owner修复后消费”。1015有限完成/两债关闭不等该生产能力实现。
- 阶段裁定（2026-11-12）：用户同意在不影响M1的前提下移至M2。按1015已接受的具名交付边界，本项**不阻拆分重构M1收口，也不单独阻联合v0.6-M1标签**；M1支持清单明确013静态生成AddTodo未交付，其他领域签章/来源门保持。
- M1收口交接：用户已据上述M2安排确认进入本路线M1收尾；范围/正式源/实际验收/限制与联合待办见[M1收口记录](reports/split-refactor-m1-closeout-2026-11-12.md)。此记录不把本缺口改为已实现，也不新增实施Plan。
- 排期（2026-12-10）：归 [PLAN-1324 T-03](archive/1324-m2-windows-app-acceptance.md#8-执行步骤)，由 AutoUI 源/生成器 owner 处理实际绑定，App owner 以正式交付包执行关闭用例。当前保持开放，等待正式修复与实跑结果。
- 现象：生成Rust中的App.input与TodoStore.input分离，真实type→submit不能使列表增长；scope oninput→store.SetInput方向探针可恢复，但未正式落地。Vue同形分离只是静态观察，未冒交互测试结论。
- 下一步（M2）：先核源显式绑定与生成语义责任，保持组件/Store 隔离，再以候选包复验 AddTodo。
- 关闭条件：正式修复交付与源/工具身份可核，013 Rust交付A/B/恢复A各真实添加唯一marker→列表+1→勾选/可见状态读回；共享触面才选对应VM/Vue验证。代码方向探针/已写债务不代正式交付。
- 边界：按1015记录与本轮阶段裁定，本路线M1不等该修复；M2或其他候选若声明完整AddTodo，先满足上述关闭条件。1006/989/1015归档不重开，不自行扩大标签支持。

### D-989-CLOSE-01 — UI恢复业务/013对象漏验（2026-11-12，本轮复核待闭；**已关闭 2026-11-12，PLAN-1015**）

- owner：[PLAN-1015 r1](archive/1015-split-refactor-closeout-supplement-and-contract-alignment.md)（archived9/9）/ 路线交付核查协调者 / auto-ui delivery。
- 来源：[状态复核F-989-CLOSE-01](reports/split-refactor-closeout-status-audit-2026-11-12.md#f-989-close-01ui恢复业务断言及013对象缺证)、归档989最终review/merge、RC-UI-01原合同。1006/989已正式归档，989已签ready；本项不回退终态。
- 事实：Counter业务值断言未执行、013-todo包对未跑；930窗口/VM协议与Rust uiminimal包对不能代全部原业务断言。已披露限制但本轮未找到对应用户免除/补验关闭证据。
- 关闭合同：1015 AC-01/02/03/06，T-01～03/06及V-01～05/10～13；两对象各旧/新/恢复业务/资源必须齐。当前仅立约，不算关闭。
- 关闭条件：有限补验旧/新/恢复后的受支持Counter/Todo包业务/资源，补013对象；或经明确修约/同步支持声明。不把仅单次Counter断言自动扩大为全部对象闭合，不重做生产路线。
- **关闭记录（2026-11-12，PLAN-1015 T-01/T-03）**：002/013 各自正式源最小 Rust 投影（pac 仅 render vue→rust + themes path 重定位，业务源 byte-identical）经公开 `auto gen --delivery-root` 生成旧A/新B双包（A 7122/7123 文件、B 7130/7131 文件），verify.py PASS + fresh locked 构建双绿；**Counter A/B/恢复A 经 AutoUI MCP 真实用户事件**（press "+" → `count: 0 -> 1` state_changes + 快照可见 `Counter: 1` → Reset 归零）全链 PASS，另含移根重建+业务与故障保全（A 17091 文件 hash 逐字节不变）+恢复A再业务；**013 A/B 渲染种子/单项勾选（active_count 3→4→3）/Active 过滤可见文本**真实业务 PASS；driver 收据 `plan-artifacts/plan-1015/receipts/ui-driver-scratch/driver-receipt.json`（ui 20/20 + controls）。**具名剩余（回 owner 有界修复后消费）**：013 AddTodo（type marker→submit→列表增）在静态生成形态不可达——生成 Rust 把 `App.input` 与 `TodoStore.input` 分离，源 `.at` 依赖 VM 共享状态堆同步；scope 修复方向探针（oninput 桥接 store.SetInput）证可恢复；owner=auto-ui rust 生成器，关闭条件=该修复落地后重验 AddTodo 断言。该具名 owner 项不阻断本债 Counter/013 其余断言关闭。

### D-989-CLOSE-02 — RQ恢复旧包来源与合同不同（2026-11-12，待确认；**已关闭 2026-11-12，PLAN-1015**）

- owner：[PLAN-1015 r1](archive/1015-split-refactor-closeout-supplement-and-contract-alignment.md)（archived9/9）/ OS装配 / 路线交付核查协调者，UI/语言提供协议与版本适用性。
- 来源：[状态复核F-989-CLOSE-02](reports/split-refactor-closeout-status-audit-2026-11-12.md#f-989-close-02rq旧包来源与冻结合同不同需闭合来源适用性)、989最终Spec与RC-RQ-01合同。
- 事实：演练为O-RQ/U-C/L-C/M-BASE合成旧组→N，合同要求O-RQ/U-RQ/L-RQ/M-BASE。已有10/10是真实该组合证据；“差异更大”不能自动证明指定组合已验。
- 关闭合同：1015 AC-01/04/05/06、T-04/05/06及V-01/06～14，优先实测指定旧组→N两Host。当前仅立约，不算关闭。
- 关闭条件：补指定组合的受影响断言，或经正式修约形成组合调整及具体兼容/等价依据、同步清单/支持声明。验收差额不是已证生产故障，归档989不重开。
- **关闭记录（2026-11-12，PLAN-1015 T-04/T-05）**：rc1015-old 组按合同**精确组合**钉扎重建——O-RQ=auto-os `3ea7ead67d2da739a04c771209b1cc18a0a18210`（hash 修正：计划原记录转置误写 `…2091bcc…`，实际对象 `…209b1cc…`）、U-RQ=auto-ui `69104765`（与 N 同源，按 same-source 复用，RQ 演练执行路径不触 UI 工具）、L-RQ=auto-lang `f29f6facc`、M-BASE=auto-man `347c29f`；旧三件套重建 hash auto=`0007114C…`/ui-tool=`96FF896E…`（U-C 树钉，UI 侧身份）/ui-desktop=`95076050…`；正式产品 pin 从 O-RQ 树读回 auto-todo=`0510e0501b…`。**RQ 演练 18/18 PASS**（`plan-artifacts/plan-1015/cohort-rq/rq-drill-receipt.json`，含 exe-identity-old/new 映像 hash）：A 组合真实 POST marker+SQLite schema 落盘 → 停自有进程+一致备份 → N 组合读 A 数据续写 → 坏源故障 exit1 拒绝+A 备份逐字节保全 → 恢复 A 备份+再写+独立 sqlite3 读回（两 marker 行精确）→ 旁观独立实例（自有数据/端口）全程存活+业务可读（隔离成立）。**Host 范围**：演练实测服务 Host（`auto service --server rust` 生成后端）；窗口面（desktop/standalone-RQ attach/帧流）按 068/989 身份绑定复用（OS/UI 源 SHA 同 N、仅 lang 交付附加差，SD-01 §3 披露），不宣称本包重验桌面窗口。

### D-989-DESIGN-R1 — 联合交付核查历史设计问题与收口差额对账（更新2026-11-12）

- 最新事实：989 r8已独立终审pass并归档9/9，原“等待设计复核/尚未实施”为下述历史时点；本轮原恢复合同差额另见D-989-CLOSE-01/02，未因终审/归档自行免除。

- owner：PLAN-989规划/复审；来源：[989 §9草案复核](archive/989-split-refactor-joint-delivery-and-tag-readiness.md#9-复审记录)，r1合同hash `23e165a2fb0d86662a302d90639faf319ee01042cae4ab10ab749cd27a23fbec`。
- F-989-R1-01：942已正式交付conditional、未证明集中workspace增量收益；989仍按原预期生产后继及旧状态/路径描述。补决策分支与实际批准结果的D-WS绑定，不能把研究归档等同生产go，不能自行取消节省目标。
- F-989-R1-02：UI/Web独立消费与必要升级/回退须映射实际渠道/owner/关闭合同；消费D-942-P1/P2适用性证据，区分OS063闭包与986/987的ACE升级发行责任，不把生产实现塞进只核查的989或以“必要”字样漏验。
- r2修订覆盖：§2.1及V-11补研究结果决策门；§5.2.1～2、D-CLOSURE及V-12补渠道/owner/合同、P1/P2适用性与有限升级恢复；§5.2.3补同最终版本配对收益，§5.1补三类证据复用规则。路线/战略已同步v38；本项仍开放，未以修改文档代替定向复审通过。
- r3追加：2026-11-08绑定UI073与最终M1遗留闭环（§2.2/V-13），UI063/OS063同步r4；原两项finding仍需按最新合同定向复核，不因修订自动CLOSED。
- r4追加：UI077/OS066正式合同已绑定，§2.3/V-14明确完整Windows RQ与治理/渠道交付汇合后才进入989联验；仍待独立定向复核，不自行关闭finding。
- 关闭条件：989最新r8的§2/5～8及SD按两项及后续正式交付/恢复合同修订，保原任务/验收义务与未决目标，定向设计复审通过。本轮drafting0/9不变、未实施，审查来自同起草上下文，不冒独立final review。债务登记不豁免任何必需验收，也不重开942或预分配workspace生产Plan。

- r7追加（2026-11-11）：1003/OS068正式交付及明示修约已接收，P1/R7关闭；P2和C-05定义仍阻T-02。保C-01～05独立义务，区分生产前置与989后续验证，E-01～06/V-17/18覆盖修约不扩张与准入无循环。此项仍OPEN，旧finding未倒签独立关闭。

- r8追加（2026-11-11）：用户仅授权立计划/恢复清单。1006 r1认领P2、尚未实施；RC-UI/SDK/RQ/WEB合同r1核定有限对象/旧源规则/支持配方与oracle，实际新源/命令/schema待生产交接及989 T-01/02绑定。E-03实际交付门仍阻，C-05未验；原finding仍OPEN。

### D-942-DESIGN-R1 — 共享生成workspace研究合同复审缺口【已关闭 2026-11-06，PLAN-942 交付】

- **候选/owner**：PLAN-942设计修订/复审者。
- **关闭记录**：r2 定向复审通过（2026-11-06 §9）；研究全链 T-01..05 执行完毕，T-06 独立最终审查
  （独立子代理上下文）pass；结论 conditional（增量空间收益未获证明）。四项 finding 均有合同/控制/实测
  对应，见归档 [942 §9](archive/942-generated-workspace-incremental-sharing.md)。

### D-942-P1 — 交付 bundle 未收 experimental/ace/crates/semantics-contract，消费侧 locked 构建红（2026-11-06 立项；**已关闭 2026-11-11，PLAN-1003 交付 auto-ui 393ea17c**）

- **候选/owner**：auto-lang 交付 vendor 链（PLAN-792 语义）。
- **现象**：producer 921bfa518 下，交付入口生成/主题腿 PASS，但 bundle 缺
  `experimental/ace/crates/semantics-contract`（auto-lang-core 的 path 依赖，产者仓内存在），
  原根与移根 `cargo build --locked` 均 101 红。930 原 oracle fixture 与真实样本（002-counter）同红
  ——预存生产回归，非研究 scope 环境问题。
- **关闭条件**：vendor 该 crate 或重组依赖；重跑 930 driver V01/V02 与候选导出链复绿。
- **证据**：归档 PLAN-942 §9 T-04/T-06（原红日志 hash 摘要在案）。
- **关闭记录（2026-11-11，PLAN-1003）**：交付闭包 vendored `experimental/ace/crates/semantics-contract`（DELIVERY_VENDOR_TREES）；并补该缺口的隐藏第二层——`stdlib/contracts/{operations,compatibility}.toml` 入 DELIVERY_ROOT_INPUTS（auto-lang-core 自 PLAN-943 起 include_str! 越界引用，此前被 metadata 101 挡住未露头）。792/930 driver 二轮 43 项全 PASS（V01 fresh+locked 构建、V02 移根 locked、导出链）。归档 PLAN-1003 §8 T-05。

### D-942-P2 — Web 服务无生产交付导出入口，成员移根被 workspace 继承路径依赖阻断（2026-11-06 立项；**已关闭 2026-11-12，PLAN-1006 交付**）

- **候选/owner**：auto-web / auto-generation-core。
- **现象**：Web back 成员 `workspace=true` 继承的开发根 path 依赖使成员级移根无法独立 locked 构建；
  UI 有 PLAN-792 交付入口、Web 无对应物。
- **关闭条件**：为 Web 定义交付入口（对齐 PLAN-792 UI 交付语义）并实证移根 locked 构建+运行。
- **证据**：归档 PLAN-942 §9 T-04（export-B-web_auto-chat 原红摘要）。
- **r7渠道复核（2026-11-11，仅只读）**：仍OPEN。Web `api_gen.rs`生成workspace继承成员，`rust_workspace.rs`仍指开发依赖根；Web SDK安装/verify及Man `auto service --server rust`不代独立成员包导出。未找到覆盖P2移根构建/HTTP读回的正式生产合同/交付。领域主责auto-web、中立支撑auto-generation-core、Man仅必要薄编排；989只验收，不实施。本项为989 E-03/T-02硬阻，不能以P1关闭或Video移交清账，本轮未取新生产Plan号。
- **正式认领（2026-11-11，未关闭）**：[PLAN-1006 r1](archive/1006-web-generated-member-independent-delivery-and-recovery.md) drafting0/11，Web领域主责、语言中立支撑、Man薄CLI。公开export-only、成员SDK/资源/锁闭包、仓外locked构建/HTTP/持久数据、首版A/B失败保全恢复及正式独立review/merge交付后才关闭P2；本轮仅立约。989 r8依赖已绑定，不能凭新号或恢复定义放行T-02。
- **关闭记录（2026-11-12，PLAN-1006 交付）**：公开入口 `auto service-export`（Man 薄分派）+ `auto_web::delivery::export_rust_service`（Web 主责）+ auto-generation-core 中立 commit/闭包原语落地三仓 master（lang 7296df7d / web c3d126cd / man 8d1976d）。移根独立 locked 构建+真实HTTP+持久数据经 library 6/6 与外部 driver 30/30（receipt 3f72415b…）双证；首版A/B失败保全恢复闭合（RC-WEB-01）；独立终审 pass。规范沉淀 SD-01/02/03；989 交接包见归档计划 §8。P2 关闭；989 E-03/T-02 可凭实际交付与身份断言复用。




> **2026-11-04规划复核纠偏（仍未关闭）**：931–933升r2。[复核证据与窗口](reports/ace-931-933-plan-review-and-m1-distance-2026-11-04.md)发现D-927-2历史归因与914批准存在判面冲突：有效typed策略拒绝是diagnostic verdict（按预期PASS/FAIL），不能一律ERROR；缺失/未知/矛盾typed才ERROR。932先重建合法body与故意签名两原输入，补有效性并最小纠正过时host/911旧句，不放宽签名或改case原success/exit预期。下列原始观察/59-of-60历史保留，不能据其断言914策略错误或合法body一定坏；最终按932 r2及真实重测关闭。931另核片段原modes/短路待清理责任，933逐字段独立来源；均未实施。

> **2026-11-04规划认领（尚未关闭）**：D-925-2由[PLAN-931](931-a2r-owned-temporary-consumer-lifetime.md)补Rust临时消费者生命周期；D-927-2由[PLAN-932](932-native-warm-edit-admission-and-refusal-closure.md)补native暖准入/真实父分类；D-925-1及904缺manifest oracle由[PLAN-933](archive/933-ace-tracked-oracle-and-fresh-checkout-closure.md)补跟踪来源与干净检出验收（**已关闭 2026-11-04，PLAN-933 交付 44d64c4ed**：sema 两测试改读跟踪 spec 冻结权威+突变负控，904 oracle 独立重建核验；904 manifest 文件缺件本身已由 931 于 1d3a21b49 补齐，见 D-931-3）。下列历史发现/归因保留，计划成立不算修复或PASS，均待work/review/交付真实关闭。

### D-927-2 — mn 暖编辑 refused 分类破损（ace-conformance host / ace-performance 唯一红；基座既有）【已关闭 2026-11-04，PLAN-932 交付 `67c7ae61d`】

- **关闭记录**：T-02 逐层重建证实 leg(a)合法body真快路径与 leg(b)冷分离本就通过（历史"合法body被拒"观察为故 意签名控制混记，AC-02 澄清分支）；根因=t11 用例 default 模式仅 untyped `refused` + 宿主门 pre-914 旧断言（Error）与 914 批准的 typed verdict 判面冲突。修复=父侧 `refusal_verdict` 严格化（有效 typed kind=verdict 按 expect 判 PASS/FAIL；untyped/缺/未知/矛盾=ERROR 不降级 FAIL）+ 守卫拆码（slot/owner=SessionOrCandidate 身份族，签名重建 guard 诊断透传为语言事实）+ 宿主门按 914 N3 纠偏（Fail+精确码）+ 新套件 `case-ace-native-warm-admission-932`（7 case）+`refusal_tests` 8 单控 + SD-01..06（含 911 旧句对齐）。**两处 t11 门绿**（ace-host 170/172 中该门 PASS；T3_MILESTONE=1 ace-performance 该门 11.59s PASS）；campaign 61 执行/59 绿，余两红与本债无关且具名（six_scenarios=基座既有见 D-932-1；concurrent_gc_30=锁竞争环境归因，当日批次绿+隔离重放 PASS），按 932 r2 合同"既有唯一红关闭、其他新红具名"关闭本债。

- **发现**：2026-11-04，PLAN-927 T-10 正式采样（`cargo t ace-performance` T3_MILESTONE 档：59/60 绿，唯一红 `mn.t11.refused`）与 ace-host 组的 `mir_native_incremental_formal_runner_gate`（refused 控制期望 Error 得 Fail）。
- **归属**：**基座既有，非 927 引入**——(a) base `2f558fc93` 的 ace-conformance 因 ExpectSpec 缺 `trace` 字段（Plan 891/914 交互）本就编译不过，该门在 base 从未执行（927 的 2 行编译修复才首次暴露）；(b) 在 927 worktree 用 `ZZ927LEGACY` 一行回退到手写 parser 复跑，**同样红**（ Fail≠Error / refused 同现），且 301,387 字节 rev0 工作负载的新旧链 AST 逐字节全等（含全部 span）。
- **现象**：暖编辑被 retained 环境接口门拒绝（`mn.incremental.refused.untyped: non-fast-path: signature change refused`）而该编辑按测试合同应走快路径成功；refused 路径的 Error/Fail 分类也不符合同。
- **owner / 关闭条件**：mn resident（ace-native/av session 增量机）域——建议独立 fix 计划；关闭=两处 t11 门绿 + `cargo t ace-performance` 60/60。

### D-932-1 — ac-run 六场景 body-edit 缓存对象状态断言基座红（发现于 PLAN-932 T-09，非 932 引入）

- **发现**：2026-11-04，PLAN-932 fresh worktree 全量 ace-host 与隔离重放：`native_lifecycle::performance::turnaround_native_six_scenarios_p95_gates` 红——`body-edit 2 must not resume a cached object (left Some("hit") right Some("lowered"))`（native_lifecycle.rs:2212）。
- **归属**：**基座既有**——PLAN-932 用 `git stash` 摘除本包全部 5 个源文件改动后，于基线 `84c894b92` 同测试隔离重放**仍红**（同一断言面）；非并行负载（单实例亦红、时序门全过）。927 T-10 采样（59/60）时该测试绿 → 回归窗口在 927 树与 `84c894b92` 之间的他方落地（928 源码前门/931 等为嫌疑面，未定位）。疑点：`p04_bound_edit` 每 idx 唯一 marker 仅存在于注释、bound 3↔4 交替——若内容身份按 canonical HIR（注释剥离）判，idx2 与 idx0 同体即合法 content hit，与断言冲突。
- **owner / 关闭条件**：ac-run reuse/内容身份线（783/788/828 复用语义）独立定位；关闭=该测试隔离绿 + ace-performance campaign 该腿绿。

### D-932-2 — 源码清单 AP-16 冻结行指向 auto-ui 已迁走路径，fresh worktree 必红（发现于 PLAN-932 T-09）

- **发现**：2026-11-04，PLAN-932 worktree ace-host：`tests::source::av_source_inventory_denominators_replayable` 红——AP-16 行扫 `examples/ui/015-notes/src/front/app.at` 得 scan-error（source.rs:1329 断言 scan 失败必须为零）。
- **归属**：auto-ui PLAN-007 T-02 已把 `examples/ui` 整体迁往 auto-ui 仓（`33c3f60a3` 留指针 README）；AP-16 冻结行（PLAN-896 期）未随之更新。主检出的**未跟踪**残留 `examples/ui/015-notes/` 使其假绿，任何干净 worktree 必红（D-925-1 同形：主检出绿/worktree 红）。主检出该残留目录的处置归其创建会话（2026-11-04 会话起点即具名浮现）。
- **owner / 关闭条件**：清单测试行（896 线）改指迁移后路径（auto-ui 仓）或换小固定夹具并保清单语义；关闭=fresh worktree ace-host 该测试绿且主检出无未跟踪残留依赖。
- **不在 PLAN-927 §6 组清单内**（ace-host/ace-performance 的该腿）；927 的采样收据按 59/60+本条归因记录。

### D-927-1 — 统一 CST 列表机 restore 纪律丢语句分隔换行（无损重建红）【已关闭 2026-11-04】

- **修复**：`Save` 携带 pending trivia **内容**（Vec）而非长度——长度截断在 drain/重填后
  恢复的是过期前缀（`i=18 + pending=[19]` 非法态：换行叶随回退帧丢失、空格叶重复挂载）。
  修复中连带复真差分 harness 的旧列（T-08 切链后 corpus 一直 new-vs-new 自比，曾掩盖
  postfix-tail 键误落 core-ops 块——已归位 wide-ops）与 checkpoint 行号在 T-04 结束行
  约定下的双重计数（EOF 行/未闭合 mid 窗口行）。关闭条件全数达成：
  `case-ace-source-syntax-927` 7/7 PASS（3 skip 已移除）、差分 567/567+70 edge（真
  handwritten oracle）、conformance 300/300、受影响固定组全绿。

- **发现**：2026-11-04，PLAN-927 T-09 文件化 lossless oracle（`case-ace-source-syntax-927`）。
- **现象**：record / entry-unit / host-console 三 profile 的 `reconstruct` 丢语句间换行——最小复现 `"let total = 0
total = total + 1
total + 41
"`（entry-unit）重建出 `... + 1 total + 41`（[31,32) 换行叶丢失、[37,38) 空格叶重复挂载）。core/scalar/text/text-record 四面无损绿。
- **归属**：`ace-syntax-runtime` 列表项 save/restore 与 pending trivia 的交互（失败 alt 回退后 trivia 叶坐标/挂载错位）。**基线 `f827c8e65` 语法同样复现**——T-04/T-05 期既有缺口，非后续会话引入；927 差分（AST/诊断等价）不检查字节重建故未暴露。
- **owner / 关闭条件**：PLAN-927（T-09 收尾）。修复列表机回退的 trivia 纪律后：去 `source-syntax-927.case.ad` 三 case 的 `status.skip` 复验，`cargo t case-ace-source-syntax-927` 全绿 + 全套差分/edge 复跑。
- **复现器**：`cargo t case-ace-source-syntax-927`（3 SKIP 带因）；或 ace-core 内编译 `auto-source@entry-unit` 解析该最小源后 `cst::reconstruct` 对照。

## Plan 931（2026-11-04，work 交付登记）

- **D-931-1（验收 pending，owner=929 恢复接缝）**：V-09（Rust record-text 纯 source-bound restore→首编辑无预热全链）因 Rust 侧无等价恢复锚（`restore_source_bound` 的 record-text family 仍 C-target only，PLAN-925 冻结注释原文）按计划 §10 记 acceptance pending，非豁免；待 PLAN-929 交付真实恢复接缝后在其上联验 AC-05/06。Rust 侧既有 restart/warm-edit 生命周期腿已真实验（坏编辑命名拒绝→修复编辑值正确、未改函数片段字节不变）。
- **D-931-2（一次性较宽 miss 登记，owner=PLAN-931）**：`RUST_PRINT_VERSION` a2x-print/1→2 是全 Rust 家共享轴（scalar/record-text/collections 片段键同字段）：旧版本片段一次性 miss 重产（探针证实第三代全 hit）；collections 打印字节未变（20/20 金样三文件字节核对）但键随轴变化亦重产。按 931 §5.1"明确登记而非删缓存"处置，未删任何 store。
- **D-931-3（预存缺口顺带关闭，owner=904 金样线）**：`a2r-hir-collections-904` 全部 20 个 golden manifest.json 被根 `.gitignore` 母规则 `*.json` 吞掉从未入库 → 任何新鲜检出（含主检出）该组必红。931 以同 daily-emit 通道再生补齐（tracked 三文件 20/20 字节一致后 `git add -f` manifest），组转 PASS，未改任何 904 期望/源。D-925-1（attachments 依赖）仍归 933/其 owner，本包未动。

## Plan 925（2026-11-03，work T-04 门禁登记；非本包合同内阻塞）

- **D-925-2（已关闭 2026-11-04，PLAN-931 work，树 plan-931-dev@b3a6a17c6+，merge 收尾）**：Rust 侧同形缺陷已修——`drain_since(mark)` 作用域机制：pin/语句根消费者锚点后释放、Logical 侧块自责（未执行分支零分配）、view 临时 pin mut、external 片段消费受检 modes、MoveOwn 文本实参按值转移（探针额外暴露的 E0308 一并修复）。红证据：修复前 E0596（pin 不可变+`&mut` free 编译红）+ 两处先 free 后用生成码（plan-artifacts/plan-931/t02-red-evidence.md）；绿证据：worker conformance 13 探针全绿 + 固定组 `case-a2r-owned-temporaries-931`（5 金样 + 独立 reference 实跑 5/22/5/22/43）+ 版本轴 a2x-print/1→2 旧片段永不命中（三代稳定性）。金样兼容：902/921/925/926/894 组原字节全 PASS（Rust 冻结语料无该形状，字节未变）。
- **D-925-1（存量测试依赖 git 忽略文件，owner=796/sema-boundary / ace-semantics-store）**：`cargo t ace-semantics` 在任何**新鲜 worktree** 必红 2 例：`sema_boundary_audit::sema_boundary_description_surface_frozen` 与 `sema_boundary_frozen_versions_have_provenance`（`crates/semantics-store/tests/cases/sema_boundary_audit.rs:278` 读 `docs/plans/attachments/796/contract-decision.md`，Os NotFound）。该路径按 2026-10-31 裁定已整目录去跟踪，仅主检出磁盘残留该文件故主检出绿、worktree 红。925 gate 实测：ace-source 307/307、ace-semantics 104/106（2 红即此）、ace-a2x 119/119；与 925 diff（a2x-c/a2x-store/worker tests）无耦合。修复方向：测试内联所需 token 或改读跟踪文件；本包不代改他方测试，merge 复跑该组时按环境归因记录。
- **D-925-1（已关闭 2026-11-04，PLAN-933 work/review/merge，交付 44d64c4ed）**：两测试改读 `docs/specs/auto-semantics/semantic-contract.md` 的 D2–D8 冻结转写节（SD-01，原忽略附件 sha256 `064adbd1…` 在节内留档），断言强度不变，另加 11 种突变负控（V-02）。新树证据：改前 `sema_boundary` 7 run/2 红（Os NotFound 附件）→改后 8/8 绿；主检出落地后 `cargo t ace-semantics` PASS（run-gfmo7tlz）。同包 904 manifest 独立 oracle（20/20 逐字节）与 20 源 store 四态 sweep 一并交付，929 恢复→首编辑 SYN 腿仍归 929（D-931-1）。


- **D-911-1（环境脆弱性，owner=909 套件/closures-source）**：`case-ace-m1-shared-mutable-909` 的 `av-s02-closures-source-fresh` 断言 fresh=misses/writes，但 `ac_av.rs` 会话 store 根为 `%TEMP%/av798-session-{session_id}`（固定名、无清理代码），任何先前运行遗留即令"fresh"命中 → 首跑红；删除 `%TEMP%/av798-session-av_closures_909_*` 后重放绿（本包实证：2026-11-02 首红→清理→PASS，且该运行又重建了目录）。套件跨运行非幂等；merge 复跑该组前需先清该 %TEMP% 前缀。与本包 diff 无耦合（closures-source session 未触）。
- **D-911-2（既有仓内写入，owner=AV 源码增量性能腿）**：`experimental/ace/crates/av/tests/cases/av_source_incremental.rs` 把 `incremental-raw*.json` 写入仓内 `docs/reports/plan827/`（跟踪文件被改 + 新未跟踪文件，主检出自检同见）。非本包引入；正式收尾对账时需甄别处置，长期应由该测试改写 plan-artifacts/临时目录。
- **D-911-3（具名 gap，owner=828 引擎/mn）**：worker 严格模式 `syntax-not-converged` 逐候选 fallback 门（`serve_incremental_strict_fallback`/rounds materialize gate）无端到端可触发的非收敛合法编辑形状；代码路径与单元逻辑完备（kind 路由不读文本、语言诊断不进 fallback 均有测试），但无真实 fallback 样本。后继发现触发形状时补端到端腿。
- **D-911-4（负载敏感正式计量，owner=native perf / 固定组治理）**：`mn_sd911_source_v1_four_state_p90_30`（`::performance::`，已 `threads-required=num-test-threads`）在多组并集同命令调度或机器残留负载下红（restart-warm P90 3407ms；或 PE 5s run-budget 超限→exit None），安静单实例在交付候选 `ca4848f5d` 4 次绿（435s）。与 D-909-1 六场景、868 rounds-liveness 同类：正式 perf 腿应仅由 `ace-performance` 单实例承接，日常 `ace-native` 组对其并行调度是治理缺口（候选：perf 腿从日常组排除或并集按组串行）。
- **V-13 口径注记（非债务）**：fresh（debug tier 冷编译 115 函数+115 COFF+link+run）按 native tier 818 惯例报告不门（P90 8703ms；default 模式对照 6755ms 同成本级）；门仅约束 restart-warm(1770)/body-edit(1532)/signature-reject(243) ms P90≤2000。若需 fresh 也入 2000 门为用户阈值决定（现无既有门可违）。

### Plan 896（2026-10-31，迁移发现：此前未注册 Cargo 测试目标）

- **F-896-R4-01..04（独立阶段审查，合同内修复，非豁免）**：9464b7263 上输出域审查、5个活跃PS消费者、规范旧规则、同选面对照缺失；已在同树修补并补实跑/反例，b8e2396b0独立phase复核关闭F01..04；新增F05混合HTTP全局串行由4444ea6d4修复并经独立单项phase复核关闭。AC06/10/11剩余完整验收证据限制见两份复核报告，不视作全计划pass。r7新增范围尚待本会话授权核对，当前Plan不作完成或合入声明。见 attachments/896/review-r4.md 与 implementation-summary.md。

- **D-896-BASELINE-01（待修复，owner=各 crate）**：显式固定组 `all` 的一次真实 Cargo 发现暴露四个原 7165 义务目录之外的编译红：`shim-metadata` lib tests 两处 E0061（8 参数接口传 7）；`auto-gen` 集成测试 `v02_compat_golden` / `v03_failure_semantics` E0433（缺 auto_lang 开发依赖）；`auto-macros` 的 `value_macro_tests` 四处 E0308；`auto-cache` lib tests E0063（ShimMethod 初始化缺 trait_name）。本计划未改这些测试/接口源码，不静默删组或豁免为通过；完整 `all` 目前不得声称绿色。原始 command/编译诊断在 896 本地迁移发现收据，范围/哈希见执行摘要。修复这些原有目标另行立项，不影响原受管义务迁移守恒结论。
  - **PLAN-1014（2026-11-12）分项闭账**：`auto-macros` value_macro_tests 四处 E0308 已闭（`value!` 插值对象改走 `Value::obj` 装箱 helper，组 13/13 绿，eb278ca79）；同源 900-N3 就此闭。其余三分项（shim-metadata E0061、auto-gen E0433、auto-cache E0063）保持开放、owner 不变。

### Plan 863（2026-10-30，final review R1，84f1d2054）

- **F-863-M1（P2，merge R1 新发现的合同内阻塞）**：lowering=3 后 ac/run 纯父侧 backend tag mirror 仍=2，`r1_backend_axis_mirror_matches_the_real_worker` 真实失败（worker mir-v3 / parent mir-v2）；其余19个冷构建超时重放通过。见 [merge R1](attachments/863/merge-r1.md)。Plan 回 executing，owner=863 work；定向修复 + affected final review 后重新跑合入门禁，不得作为 cold-build/debt 豁免。原 R1 四 finding 已关闭不重开。
- **2026-10-30 work 修复提交 `486fe3e7e`，待最终复审**：ac/run alias MN admission mirror，stale 消费按行重新计算的 current_row；真实 worker/tag 与真实 native report 缺共享 backend/旧值污染反例先 2 fail 后 2 pass；shared stale 其它三入口 3/3 pass。Plan=execution_done，证据见实施树 `attachments/863/work/repair-m1-summary.md` 与 Plan §9；原合入门禁仍失败未豁免，修复未获新 final pass 前不得合入。
- **2026-10-30 R3 最终复审关闭 F-863-M1**：`486fe3e7e` 上两个真实 worker/report 回归复跑 2/2 pass，tag 与实际 stale consumer 不变量已关闭；[R3](attachments/863/review-r3.md) 为同会话 artifact-based review（无独立模型/会话）。Plan=reviewed，原 R1 四项同样保持关闭；裸 cargo t+tv、prepared 文档 EOF/hash 整理及 landing/ledger/archive/guard 清理仍 pending，成功前不得交付。
- **2026-10-30 最终交付**：delivery `2d5f3d842` 已ff-only落master；最终t **3209/3209**、tv **163/163**、main-input console **15/15**（清理前后同一语料均通过）。Spec/ledger144七项读回、实际归档、三个fresh guard clean后移除tree/临时分支/空组全部完成，Plan archived **8/8**；详见 [merge R2](attachments/863/merge-r2.md) 与[归档计划](archive/863-av-console-host-import-and-print.md)。所有合同内finding均关闭，无待合入门禁；下述peer parity gap继续保留。

- **F-863-R1-01..04（P2，合同内阻塞，非 debt 豁免）**：公开 owned lowering 绕过 console 固定 main；复用 capture 的 memory-only 超限误报 ConsoleOutput；portable reference snapshot 与函数 sidecar 来源不一致仍可 persist/restore；SD-01/02 候选规则两处过度声称。完整复现/值/关闭 oracle 见 [review-r1](attachments/863/review-r1.md)。Plan 已回 executing，修复 owner=863 work；关闭前不得合入。
- **2026-10-30 R2 关闭记录**：上述 F01..04 已由 `3ff90f15e` 修复并经 [final review R2](attachments/863/review-r2.md) 判 pass（同会话 artifact-based review，无独立模型/会话）。公开 API 原反例、逐函数 snapshot/四 artifact 边界、独立 quota 控制已核；无合同内遗留。Plan=reviewed，`cargo t`+`tv` 与沉淀/归档/guard 清理仍归 merge，门禁通过前不得合入。下列跨端 gap 继续保留。
- **D-863-NB-01（覆盖边界，非本计划必需的跨端交付）**：新增 O01–O15 的 AV 真实输出三轴已覆盖；native 明确拒绝 profile8（gap:ac-console-profile）；legacy/a2r 的同一新 profile 精确 parity 未执行（gap:console-profile-parity），owner=各 backend 后续扩面/验证立项，尚无交付承诺。保留 gap，不转 na，不据 AV 行宣称 whole-M1 绿。
### Plan 870（2026-10-28，work T-01..T-04 交接登记）

绑定 plan-870-dev（base 9e847acf7）。三项移交 S owner（862 线）+ 两项本批裁定：

- **上游 S 缺口（移交 862/auto-mir-lower）**：视图 `==`/`!=` 在 `hir_adapter.rs` 走通用 Bin 路径，StrCmp 守卫（lhs `type_of_expr`==StrView）未触发，最小源 `fn main() int { let a str = "A"; if a == "A" { return 1 } return 2 }` 在 verify 即 `mir.bin-type` 红。ACE-M1 T05 行据此具名排除（`gap:upstream-s-eq`）；mn 的 StrCmp/非法码点机器面经 F-870-R1-02 修复关闭（手写 MIR 单元真 emit+link+run：eq/ne 静态视图 0/1/1、非法码点 exit70）；S 修复后 T-05 差分门另补源级行。
- **split_units 指令内嵌类型索引不重映射（移交 S/probe）**：unit 内 `Aggregate.record_ty` 等仍持全模块索引（实证 R01：unit 表长 3、record_ty=3 悬空）。mn 侧以 verify 保证的 dst 槽类型等价解析（`lower.rs::resolve_record_ty`）；建议 S 侧在 split_units 重映射并补 fingerprint 渲染。
- **AV clone 行 exit 内释放序为宿主实现细节（口径裁定）**：探针实证双裸 Str/双独立 record 为 sweep 内降序，clone 派生行（R04）部分释放在宿主 Rc drop 时点混合发火——静态调度不可复现。870 台账差分口径冻结为三级（alloc bytes 序精确 / free 多重集+单次性 / 指令点释放精确；exit 内部序仅非 clone 行逐序），见 freeze §5 与 coverage §4.6；T-05 差分门继承。
- **D-868-DEBT-02 关闭**：Plan 868 登记的 ac-mn 测试夹具预存红（env/source_snapshot 字段、link_and_run 旧签名）本批已机械修复（N 写面内，`cargo check --all-targets` 零警告）。
- **resources_tier `transient_spike_sampler_and_raw_gate` 环境红（归因关闭）**：并发批与隔离复跑同红（ticks=4，assert ≥5），测试 0.07s 即完成——4×~15.6ms≈窗口时长，Windows 默认计时器分辨率把 sampler 的 5ms `thread::sleep` 量化到 ~15.6ms；该断言隐含依赖某外部进程把系统计时器抬到 1ms。该测仅用 resources.rs sampler+mempeek+裸分配（本 diff 零触及），823 后 ac-mn 测试不可编译以来未实际运行过，非本批回归。修复建议（后续 L0）：sampler 改 spin-loop/等待句柄或断言按实测量子归一。

### Plan 862（2026-10-28，T-07 review；范围外债务 + 待决策口径）

绑定 T-07 reviewed_commit `0e9c08189`（plan-862-dev）。两项，均**不在** PLAN-862 合同写面内：

- **D-862-R1-01（P2，预存缺陷）**：`scripts/verify-ace-m1-852.ps1` 的 `Load-Binding` 用 `$line -split "`t", -1`；PowerShell 的 `-split` 第三操作数是 options 而非 limit，pwsh 7.6.9 实测返回 1 段 → 852 的 `contract`/`acceptance` scope 直接红（"binding row has 1 columns"）。本计划未改该脚本（diff 为空），`verify-av-862.ps1` 已用 `.Split([char]9)` 覆盖同一完整性面（12 列/唯一 id/owner 注记/`na` 规则 ID）。852 已归档，修复需独立 L0 worktree；修好前不得把 852 scope 当作可运行的 M1 完整性门。 **→ 已关闭（PLAN-908 T-06，2026-11-01）**：`Load-Binding` 改 `.Split([char]9)`（862 同源规则）并退出 attachments/cases.json 依赖，contract/acceptance 在 plan-908-dev 复跑 exit 0（base97 97/97、infra-ace-m1 治理反控绿）；852 scope 恢复为可运行 M1 完整性门。
- **待决策（P2，口径）**：对等口径决策件的附录把 C01/C02/I01–I11/G02–G08 写成**无规则 ID** 的 `na:m1`，与其 §5 规则 1（无规则 ID 即视为 `diff:pending`）冲突。全表五态词表回填须先裁定这些行的规则归属（候选 NA-5/NA-6）；在此之前 M1 clean 只能以实测口径（PLAN-862 T-06：20/73）记，不得引用 50/103 投影。
### Plan 869（2026-10-28，work 交接；结构性候选待签核 + 防护面限制记录）

- **P869-D1 结构性减法候选待用户签核**：auto-cosmic 五子整族（~1,047 P 行）无 workspace
  消费者，但 specs/auto-cosmic 标 active + 债务簿 509 条目 + 509 裁定报告构成公开承诺面
  （负控第五面不过）→ 按 D-3 四要件备齐证据（subtraction-freeze.md §4），**未实施，待
  用户按批签核**；80 万 A 口径缺口 198,497 的进一步压缩大概率需要此类结构性批次。
- **P869-D2 V-03 类1（cfg 门后消费者）无实际拦截案例**：批 2 实证拦截 2 类（websocket=
  宏/注册面消费者；cosmic=文档承诺面），cfg 门控类无被拦实例（防护=scan4 全文扫描天然
  覆盖门控区域 + rustfmt 全解析兜底语法损伤——cosmic linux.rs 事件实证后者；merge 整档
  含 feature 面为最终兜底）。后续批次若引入 feature-gated 候选，须补该类定向负控。
- **P869-D3 F-7 三入口记载部分过时**：http_server.rs 生产行 843 时点 4,156 → 批 2 后
  实测 186（843 后生产已迁 http_server/* 子模块，入口仅装配壳）；stdlib.rs/trans/rust.rs
  仍超 843 自设限（6,448/7,782）。已在结构立项包 S2 对账；843 残项清单应据此修偏。
- **P869-D4 预存 fmt 漂移未清**（非本批引入）：lang a2r-actor-tests 等（pristine 即漂移）、
  ui ~20 文件、man cmd_ui.rs 1 处；本批仅保证提交内文件 fmt-clean。全仓 fmt 收口建议
  独立轻量计划（纯格式化，零语义）。

### Plan 868（2026-10-28，work 交接时发现的预存问题，非本 diff 引入）

绑定 452320fd5（master 基面实测）+ aaf22f279/89c551ee1（plan-868-dev）。三项：
1. **stale.rs applicable 与 av 族报告轴脱节**（P2）：av core 行报 `av-core-version present but not applicable`（PLAN-821+ 加轴未同步 applicable）；data/owned/collections/dynamic 族与 mn 行落 `_` sema fallback 分支（sema 轴全缺+本族轴"not applicable"）；cte 报告行整体缺 `native.toolchain`。搬前 fresh 报告自检即全红（baseline.md §9）。修复属 stale 机制维护计划；PLAN-868 仅按声明追加 `mir-lowering` 轴（av/cte applicable）。
2. **ac-mir-native `codegen_tier`/`transaction_tier` 预存红**（P2）：PLAN-823/824 给 `MirFunction/MirImport` 加 `env` 字段未同步 mn 测试夹具构造，`cargo check --all-targets` 在 master 同红（本 Plan 验证时发现并归因，未修——不在纯搬移写面）。
3. **`mir_native_rounds_failure_liveness_and_caps` 3 秒墙负载敏感 flake**（P3）：57 测并发批 3 红 vs 45 测同型批三树（本树/基面 experimental/主检出）全绿 + 隔离 2 绿 + 故障路径为协议前 hijack（不经过被搬移代码）。归因=重并行负载下 `AC_MN_ROUNDS_WALL_SECS=3` 超时；merge 裸 `cargo t` 若再现按此归因重跑单项即可。

### Plan 823 r8（2026-10-27，R2 needs_fix；部分原finding关闭）

绑定0d5d58f6b93bbf3f7e687b103f4b19b7ae8fe6ef。F-823-R1-05（当前代码source campaign重放）/06（fmt）CLOSED，T09完成，进度executing3/11；真进程restore单项通过。F01 OPEN：ENV_GET→局部Move→Move capture仍过验/Success29，别名不变量未闭；F02 OPEN：case-serve正式closures recipe仍unknown/exit2，身份映射与父judge调用遗漏；F03资源/旧consumer兼容oracle仍partial；F04 OPEN：新增park30取消仍停在clone前（三alloc），未到env发布。新增F-823-R2-01 P1：未信任EnvGet dst=u32::MAX在新增别名预扫描panic；F-823-R2-02 P2：新增unused_mut警告。25定向通过不抵消反例。全部OPEN为合同内阻塞，不可债务延期后放行；整档/merge仍pending。[R2证据与关闭要求](attachments/823/review-r2/review.md)。
### Plan 823 r8（2026-10-27，R1 needs_fix，合同内阻塞）

F-823-R1-01..06 OPEN，绑定ed69973940839c0c52042dad5fb4e40971215a6d：父env字段经ENV_GET别名再move入子环境并销毁后，父仍可重读，实际受检执行Success(29)；正式AutoDown父侧recipe/新worker进程缺失；128MiB父侧瞬态采样及旧scalar/817/818兼容性能未完成；“提交后取消”实际停在prepare clone，代际/store/frame等必需状态反控不足；V13源基线被上游历史声明替代；实验包fmt check失败。29个现有定向测试全绿不能证明上述合同。均为原合同缺口，不可记债延期后判完成。T02/03/04/05/06/09重开，T11未完成，executing2/11；T01/T10已完成子集保留。规范/最终依赖窗口认证pending，整档仍merge-owned pending，未合入。[R1报告及重放](attachments/823/review-r1/review.md)。
### Plan 848 r3（2026-10-25，原生backlog验证器修复独立pass）

M848-NATIVE-BACKLOG CLOSED，绑定dd7076a7f/r3。合法clock自动暂停后探针误把未接受刺激用于动作/隐藏断言；修复仅原生验证状态机，实际OS Resume/恢复目标、未接受V重投/已接受不重放、原动作数量与phase deadline保持。独立display-gap文本/3D held/wrong-focus及强制重投已接受V变异均具区分性。生产clock/Host/Auto/128/32credits/CPU未改。[独立R4](attachments/848/review-r4-final/review.md)，reviewed9/10，当前冻结merge统一门仍pending，未合入。下方OPEN仅历史。

### Plan 848 r3（2026-10-25，merge原生门阻塞，未合入）

M848-NATIVE-BACKLOG OPEN（合入门阻塞，不是获准延期）：6bc5abc60/r3的producer/fresh consumer完整216各通过；原生用户脚本先后在Patrol phase5和搬迁例phase17记录auto-Pause tick backlog>4，随后输入/隐藏断言失败。单独原样Patrol通过；外部诱因未证实，不宣称848产品回归或全局原生绿。原时钟/credits/暂停及验收不改，reviewed9/10，T10剩余矩阵与收尾pending；未合入/沉淀/归档/清树。[收据及原始归因](attachments/848/merge-r1/receipt.md)。首次consumer链接栈配置遗漏已按既有32MiB配置定向及完整重放关闭，历史失败保留。

### Plan 848 r3（2026-10-25，独立final pass，合入门pending）

F-848-R1-01 CLOSED，绑定6bc5abc6080b2261a43f55a54f127cd779239edb/r3。用户授权的独立子代理/root/review_848_r3复审通过，18个定向测试含60预算子例、6Host及新选128节点混合斜向反例。原128节点/32credits/CPU合同保持，无新阻塞。reviewed9/10，T10统一合入门pending，未合入。[独立报告](attachments/848/review-r3-final/review.md)。下方待确认/OPEN仅为历史。

### Plan 848 r3（2026-10-25，work修复/内部复核通过，独立final pending）

F-848-R1-01 WORK-FIXED / 待独立确认：冻结6bc5abc6080b2261a43f55a54f127cd779239edb，先验证方案再修订r3实施；原R1输入/Host成功，60组128节点、32credits控制与6组Host oracle（含三轴正负/非等比例斜向、X/Y/Z标量写入）通过。shared按脏轴推导+受信紧凑生成区，原CPU/SDK/数值/单槽上限不变，新增4dirty标量后总60B；producer33/consumer12定向检查、4原生+2重开通过。无新增work gap，内部复核pass，当前会话含实现上下文，不冒称最终独立pass。Plan execution_done8/10，独立子代理授权待用户答复，完整统一门仍merge-owned pending，不合入。[工作收据](attachments/848/work-r4/readiness.json.txt)、[内部复核](attachments/848/review-r2-internal/review.md)。下方OPEN是R1历史。

### Plan 848（2026-10-25，R1 needs_fix：128节点预算覆盖缺口）

F-848-R1-01 P1 OPEN（合同内阻塞，非可延期债务）：r2/cef25b5c4，actual Session与正式Host的1group+127真实Cylinder、双group写/2cast+10getter+6AABB恰32credits，在晚Z轴miss或候选ordinal逐个更近时均触发100000累计步上限，Host Faulted/tick0；等深对照正常tick1。nearest剪枝令原均匀box测试通过，但不能证明全部既定128支持。T02/T05/T08重开，executing5/10；保留未变几何/版本/项目/资源证据，work同树修计算路径与永久反例，再受影响复审，完整回归仍merge-owned pending。不得以增预算/减节点/仅留易剪枝fixture关闭。[报告/重放/关闭范围](attachments/848/review-r1/review.md)。未合入或改产品。

### Plan 846（2026-10-25，merge:r1 根性能门阻断，未合入）

## D-846-INCR-PERF — AutoGraphics增量编译性能暂缓（用户授权，2026-10-25）

状态：后续性能议题，当前AutoGraphics交付非阻断。PLAN-846:r3用户明确只验增量编译功能正确性，功能完成、尤其整合真正ACE引擎后再定义性能优化验收。原签名重建P95 1249.3752/1107.9436ms与原1000ms门的真实失败保留于[846 merge:r3](attachments/846/merge-r3/receipt.md)，不宣称性能已达标。功能失效传播、未变单元缓存复用、实际链接/运行、数值/支持/回收及运行时安全预算仍必须通过。命名观测策略及规范增量见[846 r3](attachments/846/revision-r3/spec-delta.md)。后续应在真实ACE整合上下文另定性能基线，不沿用本次豁免当作长期性能承诺。


F-846-M1-ROOT-MN-P95 OPEN：实际SDK根接收44480完整t为879pass/1fail、4488未跑；MN signature-rebuild 30样本P95=1032.8293ms≥1000ms，归因待查，尚未证明846回归或预存。tv163及producer/consumer各178通过；剩余native完整矩阵pending。Plan保持reviewed10/11，WT恢复bf22并保留映射分支/SDK tag；未落地、沉淀、归档或清树。[阻断/恢复收据](attachments/846/merge-r1/receipt.md)。

### Plan 846（2026-10-25，R2 final pass；CLI finding CLOSED，merge门pending）

F-846-R1-01 CLOSED，绑定bf22db346/r2：缺值presence guard+永久CLI3测试（10真实子进程），R1原3命令及独立6兄弟/合法对照共9次复验通过；actual Host版本、345来源/consumer闭包齐。其余R1未变AC/Spec证据保留，reviewed10/11。完整root t+tv、driver178与原AGP/native分母/新空间查询完整矩阵仍merge-owned pending，尚未合入/交付。[R2受影响pass](attachments/846/review-r2/review.md)。下方R1仅为历史。

### Plan 846（2026-10-25，R1 final needs_fix：CLI版本选项缺值）

F-846-R1-01 P2 OPEN（合同内，非可选延期）：末尾`--behavior-api`缺值被当成未提供选项，实际`--inspect <合法scene> --behavior-api`返回0/closure_verified:true，违背§5.5孤立API选项usage error；有v2无--behavior正确2，无选项合法0。绑定655c366a3/r2，重开T03/T06/T08、executing6/11；SDK/空间查询/资源/已闭验收保留。仅修CLI验证与永久对照，刷新受影响来源再复审；完整门merge-owned pending。[复现与验收映射](attachments/846/review-r1/review.md)。

### Plan 839（2026-10-24，已交付archived10/10；P2 CLOSED）

当前独立final R2 pass，完整冻结59入口及delivery身份消费门通过，autographics-dev快进`a239653365a0c3451c85aa9921189fcf011bd8cf`；主分支规范/台账77与归档提交`c14fc97fe8c83a571d6cf7a249cba74a76e218c7`已核。fresh guard后唯一实施树/开发分支已移除，独立消费复现副本保留；batch not-due、搬迁重开smoke通过。无本Plan开放finding/gap/未决决策或待完成项，生产I2/I3维持原非目标。首轮旧Squash预算失败与同冻结完整重跑通过原样保留。[合入pass收据](attachments/839/merge-r1/receipt.md)。下方R1仅为历史。

### Plan 831（2026-10-25，R7 final pass；历史finding全闭，merge门pending）

[R7 pass与范围/路由](attachments/831/review-r7/review.md)绑定lang2a3e2c4d6/UI4250885/downc39ac7f9、Plan r3。R4/R5真实exit1路径控制和R6真实缺wrapper数字路径控制均符合同（共6分类对照），原5矩阵控制全过；F831-09-03 A CLOSED、全部work-owned finding已闭。7材料/4原始终源收据hash与canonical输入匹配；未变兼容/777/测试选择面/净迁移/其他验收证据按范围复用。r3经批准的jet/ark缺环境构建后续门控承接保持（不冒称构建成功）；V06e保持已闭。当前reviewed10/12，仍须T11 merge-owned裸cargo t与必要触面/UI适用门通过、实际落地/读回/ui-release.md，T12 Specs-ledger/索引/归档/guard清理闭环后才算交付；U831未成立、832不放行。未改产品实现/跑整档/合入/清树；当前审查会话上下文限制已记。以下R1..R6记录为历史，以本R7当前结论为准。

### Plan 831（2026-10-25，R6缺环境误红修复回归needs_fix）

[R6真实缺席入口/对照](attachments/831/review-r6/review.md)绑定langc79d34311/UI4250885/downc39ac7f9。R4/R5真实旧假绿均已闭、原5控制全符合同，V06e与其余已闭面保留。仅F831-09-03 A PARTIAL：新re.search仍扫整段error，真实缺wrapper/no build executed的合法r3延期因项目路径exited 1-r6-*被误当实际exit1而RED；同错误只去掉无关路径数字恢复env-gated。当前是允许延期被误红的修复回归，不再称旧真实失败误绿。只修producer原因结构与路径边界、保留真实失败红/获准缺环境绿，执行受影响反例和对照即可；T09重开/executing8/12，revision3/r3延期不变，其他族不重跑。未改产品/跑整档/合入/清树，merge-owned门pending、832等待U831。

### Plan 831（2026-10-25，R5仍仅F03-A分类不变量needs_fix）

[R5真实兄弟输入/对照](attachments/831/review-r5/review.md)绑定lang538e3b8fe/UI4250885/downc39ac7f9。R4真实not found旧例与原5控制均符合同，V06e及其他已闭面保留。仅F831-09-03 A PARTIAL/OPEN：所谓producer具名模板仍以sig in整段error搜索，合法目录Hvigor wrapper not found-r5-*使真实交付tool的已执行wrapper exit1失败report又被env-gated，去掉同错误中的无关路径字串即RED；是旧例已闭而分类不变量未闭，不新增验收/规模要求。下一work仅修原因/附带文本边界、未知错误红，保留r3环境延期；executing8/12、revision3不变。未改产品/跑整档/合入/清树，merge-owned门pending、832等待U831。

### Plan 831（2026-10-25，R4窄残项needs_fix，r3环境延期保留）

[R4真实入口与对照](attachments/831/review-r4/review.md)绑定lang3064b3465/UI4250885/downc39ac7f9。原R3五构建控制全过，endpoint-timeout正确红且独立TCP仍在，F831-09-03 B CLOSED；仅A分类PARTIAL/OPEN：BUILD_ENV_ABSENCE_MARKERS的not found对整个错误文本匹配，真实交付tool执行现有Ark wrapper（写marker后exit1），合法工程路径含not found时实际失败report却被V06c归为env-gated/ok=True；同失败仅移除错误文本里的无关目录字串即红。已核实际producer错误格式，模拟编译消息只作诊断，不将未确认生产路径当缺陷。仅修V06c环境归因不变量及该反例/正控/代表兄弟；r3缺环境延期继续有效、V06e及无关已闭族不重跑。T09重开/executing8/12、revision3不变；未改实现/跑整档/合入/清树，merge-owned门pending、832等待U831。

### Plan 831（2026-10-24，复审R3 needs_fix，Plan r3有界修订保留）

[R3受影响复验与控制](attachments/831/review-r3/review.md)绑定lang2d47e236e/UI4250885/downc39ac7f9。接受用户本轮确认的r3：jet/ark缺环境真实构建转后续环境门控，**该延期本身不再是831阻塞**；六profile生成/required三构建/vm运行及工具链在场真失败红仍保留。R2 progress-only反例现已拒绝，但F831-09-03仍P1 PARTIAL/OPEN：①V06c只聚合required，jet/ark真实编译错被忽略，合法全完成/获准缺环境绿、required/vue错红对照均过，jet/Kotlin与ark/ArkTS错仍假绿；②V06e把HTTP超时当关闭，同一真实listener取消前HTTP200、取消后仍TCP connect成功但HTTP无应答，case仍绿。仅修两个新判据触面，复用未变历史证据，T09重开/executing8/12、revision3不变；merge-owned门pending、未改实现/跑整档/合入/清树，832等待U831。

**经用户r3批准的后续承接项（非831当前阻塞）**：jet/ark在具备gradle/java/Android SDK与Hvigor/DevEco工具链的环境门控渠道完成真实构建验收。来源=Plan831 r3 §4/AC03/V03及handoff/freeze；当前缺环境实测记录保留，不声称构建成功、不退休后端。后续环境门控执行方负责补齐工具链/版本/输入与实测收据；尚无新Plan编号或远端CI入口，不虚构已创建任务/已运行渠道。工具链在场后的真实失败不得按本延期豁免。

### Plan 831（2026-10-24，T-10 R2 repair re-review needs_fix）

[R2定向复验与可重放控制](attachments/831/review-r2/review.md)绑定lang fe8f3090a/UI4250885/downc39ac7f9。F831-09-01 blueprint独立oracle5/5、F831-09-05 tracked dirty拒绝、F831-R1-01终态source/SD/hash刷新已闭，R1三个旧假绿反例均拒绝；原绿证据保留。仅F831-09-03仍P1 PARTIAL/OPEN：jet/ark约定环境面缺证不能转work complete；V06e把任意event当实际运行，合法Progress(resolve backend,1/3)+cancelled完整RunReport+真实descriptor但从未启动VM的真实framed载体仍判绿。是旧例闭合、完整运行接受不变量未闭，非新功能要求；下一work先交覆盖诊断与oracle调整，再做受影响正反控和真实链。T09重开、executing8/12；未改产品/跑整档/合入/清树，merge-owned门pending、832继续等待U831。当前会话独立性限制已记录。

### Plan 831（2026-10-24，T-10 R1 needs_fix）

[完整R1/原样验收器反例/AC-SD覆盖](attachments/831/review-r1/review.md)绑定lang1635835d3/UI464569d/downc39ac7f9。原示例扫描1/1、兼容实编24/24、777真实UI362文件strict0v5gf零警告通过；F02与主要布线修复保留。但F831-09-03(P1)REOPEN：jet/ark构建实际红且部分运行未验，V06e空闲不服务工具也判绿、V06d从未安装立即返回也判绿，不能证明VM/真实安装中取消与寿命；F831-09-05(P2)REOPEN：真Git tracked源码修改同HEAD仍admitted；F831-09-01(P2)原样例闭合但blueprint fallback精确oracle被contains字串弱化；F831-R1-01(P2)OPEN：最终source-audit/SD仍旧状态，三canonical Spec已有840更新需协调。均属合同内未闭，记账不豁免。T09重开、executing8/12，先同组work定向修复后更新终稿再审；merge-owned统一门仍pending，未改实现/跑整档/合入/清树，832仍等待U831。当前会话复审限制已记，不冒称新独立上下文pass。

### Plan 831（2026-10-24，T-09 work核查 needs_fix，非终审）

[最终来源核查及重放](attachments/831/handoff.md)绑定lang eaf1027e5 / UI 461c609 / down c39ac7f9。F831-09-01..06均OPEN、属于本Plan合同内阻塞，记账不构成延期或豁免：01示例/blueprint/宿主CLI根未迁（定向app_registry测试选1败1，实际0/预期≥34）；02兼容实编探针仍无条件pending；03全profile真实构建运行/安装失败恢复与寿命证据未齐；04UI t --lib漏integration、原档过滤/跨仓编排/777实际UI文本根未承接；05历史收据未完整绑定最终三仓来源；06目标无根LICENSE及编译告警需归因收口。841原文件全部迁入、零丢失的源码对账保留，不等于测试与发行闭环。T-09未完成、executing8/12；先同组work修复并定向验证再冻结，T-10独立终审及merge-owned统一门仍pending；832继续等待U831。未改实现/跑整档/合入/清树。

### Plan 839（2026-10-24，R1核验needs_fix历史；Starting取消一P2）

受审`e58828ca64b7e26ce984faf850fb3b1d0887517f`/r1；[完整报告及持久反例](attachments/839/review-r1/review.md)。F-839-R1-01/P2：Starting后失焦/resize-DPI/离窗/遮挡请求被Play::pause状态过滤吞掉，初始化后仍Running且errorNone，后续真实Auto tick均到2；同锁独立客户端3控制过、四边沿同一case失败。Running失焦、Starting Stop/真实owner释放、晚query失败整笔拒绝对照通过；35永久定向/native7/source及来源四反控/owner保留与重传101+101恢复0/check/fmt/diff过，无新增warnings。原合同AC04/05/06内必修，T04/06/07/08重开，executing4/10，T01/02/03/05成果保留；同树修齐后刷新source/SD/handoff并提交。当前为同实施会话internal核验，独立上下文final review仍pending，未据此授最终pass；原完整merge-owned冻结矩阵/实际落地沉淀归档guard仍pending。未修改实现/合入/清树。

### Plan 838（2026-10-24，已交付archived10/10；四finding CLOSED）

当前：独立R2 pass；完整冻结门/最终delivery身份门全过，autographics-dev已快进`37fd1a9cfe22d3d3471202ad4a8dbfe2103f9a5c`，主分支规范/台账75与归档提交`3cad6f34cd16ffce482c34737044102bba665a23`已核。fresh guard clean后实现树/分支已移除，3份独立consumer复现副本保留；batch not-due，无生产I2/I3冒认。无本Plan开放finding/gap/待完成项。[merge pass收据](attachments/838/merge-r1/receipt.md)。以下R1是历史记录：

受审 `8494e06d4056e7f4e0f6dd1925e128bb93a83ea6`、r1；[完整独立报告/可重放反例/冻结Spec](attachments/838/review-r1/review.md)。F-838-R1-01(P1)：Save As保留blob检查在路径规范化前且区分大小写，.GLB/ASSETS/含..三案均覆盖原GLB并Confirmed，原场景无法重开；小写精确路径拒绝正控保持。02(P1)：POSITION/NORMAL accessor语义类型未准入，NORMAL U8经生产Host导入在默认dev的gltf typed reader panic，POSITION U32被按f32 bits误读仍发布。03(P2)：mesh.weights morph声明被忽略；04(P2)：node matrix+TRS互斥声明被接收并静默丢弃TRS；二者实际Host均1asset/1object/1history。资产14/旧32/completion3/AGP1/source正反/owner20轮101+101恢复0均过；native首轮OS点击未入拖拽不冒认透明负控，第二轮完整7案正确oracle通过；check/fmt/diff过，SDK继承146warnings新增0。原合同内必修，不因记债豁免或删Spec降约；当前executing4/10，T03/06/07/08重开，T01/02/04/05不受影响成果保留。同树work一次修齐并补兄弟路径永久正反控，新提交再复审；最终pass后merge-owned完整冻结门/实际autographics-dev落地/规范ledger/归档guard/到期检查仍pending。未改实现/提交/整档/合入/清树，HEAD不变且实施树clean。

### Plan 816（2026-10-24，整体R10代码finding全闭；T08终稿待收口）

受审6d15d25a4a317bb028b160fa74be95ee90d9c788/r2；[完整R10/代码闭合与最终readiness边界](attachments/816/review-overall-r10/review.md)。F-816-B-R9-01/P1独立CLOSED：3原反例绿、真实cancel心跳冻结/组已空、组内handler42且撤回信号修复负控7真红，DirectChildOnly/无关进程保护通过；T02恢复。R8-01/04 reader/07安装已验范围保持，无新增实现finding。9原生定向/独立consumer5/实际服务尾部264ms关闭、Windows execution11+23/client17/CLI7与有效负控/777/fmt/构建/闭包通过。整体最终outcome仍needs_fix仅因既有T08当前身份/交接/验收矩阵与SD终稿未完成，非新增代码修复轮；executing6/14，T08收口后审终稿并按输入等价复用代码证据。最终pass后merge-owned门仍pending，未整档/合入/清树。以下R9的P1 OPEN为历史，当前已关闭。

### Plan 816（2026-10-24，整体R9 needs_fix；R8-01 CLOSED，Unix进程组P1必修）

受审04bb00a460d6c11f375ce9ccb1a95f900067c672/r2；[完整R9/原样Linux测试和真实组信号对照](attachments/816/review-overall-r9/review.md)。R8-01握手/失败清理CLOSED，原04 reader/超时和07安装范围保持；新增F-816-B-R9-01/P1：Unix kill_group与signal_group传正PID，只命中root，三现有树测试心跳仍进且owned后代S态存活。实际cancel后心跳0→300，外部仅向确认owned组发组信号后300→300，根因确定。不是本次diff引入，但为本PlanAC02/T02明确承诺，不能按预存债或平台门控豁免；T02重开，executing5/14，历史A/T12/T14发布事实保留。Windows7/fixture正反/777/fmt/构建/闭包过，不覆盖该Unix生产缺陷。需同树修组终止及SIGINT兄弟方向、永久正反控和实际consumer复验；T08终稿与最终pass后merge-owned门仍pending。以下R8为历史；未实施/整档/合入/清树。

### Plan 816（2026-10-24，整体R8 needs_fix；原04 CLOSED，新增fixture失败清理一P2）

受审abc911befad74bd85234946517f077b57caa1683/r2；[完整R8与可重放证据](attachments/816/review-overall-r8/review.md)。原04超时323ms/reader真停已闭，07保持CLOSED；新增F-816-B-R8-01/P2：永久测试assert失败不kill/wait receiver，Unix新fd-receiver在accept/recvmsg没有握手截止，原样根转交前失败后receiver仍活。真实两正控/实际1ms突变两红已独立复核，原工作NotFound双红排除；无人连接/静默连接实测阻塞。需work补所有失败出口与准备期真实截止/清理，不靠外层探针kill补绿。Windows6/原Unix正控/777/fmt/构建保持；executing6/14，T08终稿及最终pass后merge-owned门仍pending。以下R7为历史，当前以R8范围为准；未实施/整档/合入/清树。

### Plan 816（2026-10-24，整体B-R7 needs_fix；Unix保活已闭，04实际超时真停仍一P2，07保持CLOSED）

受审 `8c69caef752caf0f583aab5f5e0e4670eed7cf00`、r2；[完整R7/原样新driver与原生Linux超时反例](attachments/816/review-overall-r7/review.md)。R6 Unix字节/行泵保活及新告警已闭，两正常正控/根先退SCM_RIGHTS外部持写/Unix watch外部持写均过；Windows run/watch/真实CLI4/内容负控保持。但根实际运行至280ms超时时，run_bounded约288ms返回后仍有reader（1ms后仍在、100ms后自行退），error亦明示残活；剩余1ms停止预算不足50ms poll，RESIDUE保留归属不能算返回前真停。两次实际重放同机制失败，receiver真实持fd且观察时始终仍活，非要求清理外部进程。04沿用原P2，需同树work覆盖真实超时与共享失败出口、补永久回归；07/生产信号/服务/协议/seam及安装范围按未变输入保持。777 strict0v3g141边/fmt/diff/client闭包通过，新driver无新增warnings，基线告警单列。executing6/14，T08终稿仍待当期收据/SD收口，最终pass后merge-owned冻结门pending。以下R6为历史，以R7当前范围为准；未实施/整档/提交/合入/清树。

### Plan 816（2026-10-23，整体B-R6 needs_fix；04 Windows闭合、Unix所有权回归一P2，07保持CLOSED）

受审 `0e50bedd0e3775caf3be5ca172af2e16e125b718`、r2；[完整R6/原样新driver与原生Linux反例](attachments/816/review-overall-r6/review.md)。04 Windows watch实际外部持写5.5ms/OS线程回基线，run约218ms/输出保留/线程回基线，两个Windows范围CLOSED；Unix新字节/行泵只捕获fd而未持有r，函数返回drop读端，正常子进程code120/两流空、ready行通道Disconnected，原外部持写也120/输出丢失；同helper直接执行0/两流完整。无线程残留不能掩盖输入已提前关闭，04沿用同ID/P2 OPEN，新driver告警Win1/Unix4仍未清。真实CLI4、owned后代/旧SFC/20s截止负控、服务三读错出口/JSON保持，777 strict0v3g141边/fmt/diff/闭包过。07安装/来源、服务信号/协议等按未变输入具名保持；不重开既闭安装缺陷。executing6/14，同树work修Unix实际管道所有权及正常/超时/原持写永久回归、warnings；T08终稿仍需当期收据/SD收口，最终pass后merge-owned冻结门pending。以下R5残项为历史，以R6当前范围为准；未实施/整档/提交/合入/清树。

### Plan 816（2026-10-23，整体B-R5 needs_fix；07闭合，04一P2含watch/Unix两残项）

受审 `4b83659882901dae487d3c7e56a0bcbcbc11f1bf`、r2；[完整独立R5/OS快照与安装身份](attachments/816/review-overall-r5/review.md)。07当期独立安装/来源缺陷CLOSED：默认与显式SDK真实delivery均同源安装sdk、双资源verify过，5539源hash复核，当前Core真实构建/唯一hash/脚本过/缺UI具名失败、依赖树424包0禁项；当期产物由受审安装收据绑定，旧work hash仅历史，整份T08/最终SD仍需收口。04 Windows run外部持写原例已闭（约208ms/输出保留/reader回基线），但WatchGuard未接新机制，5.002s返回后reader32492仍活；Unix新模块cancel空函数+阻塞read，305ms返回后任务707仍活，释放外部写端才退。沿用04一个P2，不新增ID；false留在局部Vec字段不等于函数返回后保留归属，不能只写readers stopped。56当前定向测试过、9ignored不充数，777/fmt/diff/依赖围栏过；旧读错聚合/正常-holder/预算/JSON及不变信号/泵/协议范围保持。执行6/14，下一步同树work收口watch/Unix及新增测试warnings后提交复审。最终pass后merge-owned冻结门/Spec-ledger/合入归档guard pending；未实施/整档/提交/合入/清树。以下R4的07 OPEN为历史，当前闭合以本轮范围为准。

### Plan 816（2026-10-23，整体B-R4 needs_fix；04/07原例改善、各余一P2）

受审 `bb6b91ca163b2fba4fe25ad50b9bb9a2d1ef2c3e`、r2；[完整独立R4/OS线程与安装双向控制](attachments/816/review-overall-r4/review.md)。04原owned后代反例已闭（code=-1/部分输出保留/hb4→4/drains true）、watch原23s后代20.07s内收尾及内容负控保持；但新drain仍丢弃未完JoinHandle，测试自己的外部receiver真实持stdout时caller返回后reader线程37208仍活，释放外部写端才退，非要求误杀不归属进程。07服务SDK反例已闭：精确重建5539安装输入，生成path在安装sdk，真实check71.51s/随后locked过；但同安装默认gen --delivery-root的producer.source_root仍为实施树，唯一显式安装SDK env对照才正确，默认工具producer接线遗漏。沿用04/07两P2，不新增产品finding ID。已闭组合构建/读错聚合/原service-holder/JSON/Unix实际SIGINT及777保持；consumer30+真实CLI4过，0选择的api-gen滤串不充数。执行6/14、A/T03/T04历史保持；同树补两残项提交后受影响复审，最终pass后的merge-owned冻结门/Spec-ledger/合入归档guard pending。未实施/整档/提交/合入/清树；以下R3为历史，原例闭合范围以本轮为准。

### Plan 816（2026-10-23，整体B-R3 needs_fix；两项闭合、04/07两P2残留）

受审 `3068be74371628132b158219fab19b0ac49c283e`、r2；[完整独立R3/可重放证据](attachments/816/review-overall-r3/review.md)。B-R1-02 reader错误聚合CLOSED：READY前后及exit0/7真CLI三态具名，正常/owned-holder/非法预算保持。B-R2-01 Unix关闭CLOSED：原生Linux同源service tail子进程真收SIGINT/0.264s优雅退出，故意不退15.249s强杀兜底。仅B-R1-04/B-R1-07 PARTIAL/OPEN（原ID，不增新产品finding）：04原内容与低频噪声样例改善，但run_bounded200ms约274ms返回0空输出时后代心跳4→10、排水线程归属被丢，原样watch测试Guard.join仍拖至23秒；07双exe邻接脚本/Vue17文件/旧codec选项NOT sent零副作用过，但安装版Rust service生成依赖绝对指向实施树SDK，实际安装/资源闭包不在交付输入内。源码fresh构建不能替代安装输入fresh/locked；延期资源至R07未经人类合同修订授权。85当前定向测试通过，777 strict0v3g141边/fmt/diff/依赖围栏过；执行6/14、A/T03/T04历史保持。下一步同树修齐两残项提交受影响复审，最终pass后merge-owned冻结门/Spec-ledger/合入归档guard pending；未实施/整档/提交/合入/清树。以下R2四P2为历史，本轮已闭两项不再按OPEN处理。

### Plan 816（2026-10-23，整体B-R2 needs_fix；原4项闭合，4P2待处理）

受审 `bd50b0abaf61077e2f413d39b93766c8d9fb7ae6`、r2；[独立整体R2/可重放反例与闭合表](attachments/816/review-overall-r2/review.md)。B-R1-01(P1)/03/05/06 CLOSED：locked三包bins/真实tool consumer30、Linux后台配置、JSON new、777当前strict0v3g141边及审计正反控15通过。02 PARTIAL：原owned-holder悬挂关闭，但READY前读错/READY后读错+exit7仍吞reader错误；04 PARTIAL：新内容oracle对旧字节故障正确红，但噪声每行重置20s预算使22s后仍绿，run_bounded200ms遇持管道后代仍join3s。07原合同安装清单/fresh/full/Core/首次启动/升级失败余量OPEN，记账交裁定不授权延期或转移merge。新增B-R2-01/P2：Unix service独立owned组未接父Ctrl+C，15.27s后强杀；同handler继承组合法对照0.032s优雅退出，需保持树归属落实信号送达/排空。44当前定向测试过、fmt/diff/双依赖围栏过，不变输入的旧泵/客户端/设施/协议证据具名复用。executing6/14，A/T03/T04历史保持；同树补齐后新SHA复审。最终pass后merge-owned冻结门、Spec-ledger/合入归档guard pending；未实施/整档/提交/合入/清树。以下R1为历史，不表示本轮四已闭项仍开放。

### Plan 816（2026-10-23，整体R1 needs_fix；1P1+6P2 OPEN）

受审`75dc3c058faa99fe4a52284dc790797c404b7089`、r2；[整体独立报告/AC/原始反例](attachments/816/review-overall-r1/review.md)。B-R1-01工具漏新ExecutionSpec字段E0063不能fresh构建；02service rust根退出后stdout后代使join挂住（8秒心跳仍推，正常对照exit0）；03Unix后台serve原spec必遭Windows flag负控；04同字节watch测试对保留旧SFC的真实故障仍绿，deadline/失败收尾也未闭；05合法JSON new成功混入模板文本；06最终根Cargo变更使777再次stale（exit2/1v3g）；07原合同必需的独立发行/manifest/fresh-locked-重定位与实际Rust链未齐，不能延期R07或转交review来决定是否做。旧R2 Unix/泵早晚取消+残留重试/选项/签名/格式改善保留，74定向正控过不覆盖上述问题。executing6/14，T05..T09/当前T13未闭；A/T03/T04历史结论保留，但不授当前全消费或整Plan通过。先同树work修齐并完成必需验收，最终pass后merge-owned冻结门/Spec-ledger/合入归档guard仍pending。未改实现/提交/合入/规范ledger/清树。下方T05 R1/R2均为历史收据。

### Plan 816（2026-10-23，T05阶段R2 needs_fix；5P2+1P3 OPEN）

受审`3c09bdf5b59d3f1aa4103b50c433a1bad3a327d8`、r2；[独立R2/旧例闭合边界/确定性反例](attachments/816/review-t05-r2/review.md)。原9断言同源码全绿，但R2-01..06：Unix缺libc四E0433、真实重定向2文件却报告0/错误根、早取消后实际reclaim静默丢归属且线程仍活、旧v1 codec吞新选项且同describe放行产生错误副作用、三旧seam注入consumer各五E0050不能编译、两份新改测试格式失败。110不同定向测过/原9断言过不能覆盖这些不变量；tool_process9ignored未冒称通过。R1-02/InputAck、后端覆盖、旧cfg和落点旧例改善保留，完整寿命/报告/升级兼容仍需修。executing6/14，T05/T13未闭，T06不越门；A/T03/T04历史pass保留但新SHA消费证据必须重建。原合同内修复，不能记债豁免；T07的777/发行矩阵/T08规范和最终merge-owned冻结门仍pending。未改实现/提交/合入/规范ledger/归档清树，下方R1为历史。

### Plan 816（2026-10-23，T05阶段R1 needs_fix；5P2+1P3 OPEN）

受审`b6148dd90d716038395ab32d5ce8d1d926267dfe`、r2；[完整独立报告/输入/持久反例](attachments/816/review-t05-r1/review.md)。F-816-T05-R1-01..06：输出/交付根被忽略却成功、InputAck误作run终态、输入泵不可停且shutdown PipesHeld/线程4→5、-r覆盖丢失、strict/argv不跨进程、新feature门控告警。真实CLI落点与严格反例、合法协议交错/held stdin对照均绑定当前源和产物；68定向测试过不能覆盖这些缺口，独立9断言3控制过6功能红。原合同内必修，honest_notes不授权降约。executing6/14，T05未勾/T13当前重开，T06不得越门；A/T03/T04历史pass及A交付不撤销。777开工前绿色已过期，当前1 stale_baseline/3 grandfathered/0新禁边，既定T07重采样；T06全链/T07发行与JSON矩阵/T08规范、最终merge-owned冻结门仍pending。未改实施/提交/合入/规范ledger/归档清树。下方816历史保留，当前以本轮为准。

### Plan 828（2026-10-22，T-10最终PASS；reviewed10/11，T11待merge）

受审5e8e550fa2c68c0e4e7b44187877e8b46469c22f、r3，[最终PASS与等价证据](attachments/828/review-t10-r2-5e8e550fa/review.md)。T10-H01/P3 CLOSED：两文件与审核rustfmt期望逐字节一致；整份改动Rust格式/源码diffcheck exit0，新根scalar6/check-all-targets零告警；519共同输入仅两文件格式变化，47份原证据hash一致，三512/兼容/资源/关闭/正式双门与SD按等价明确复用。AC01..09最终PASS，无work-owned必需残项；状态reviewed10/11，T11/AC10 merge-owned裸t+tv/实际触面consumer/workspace、tf到期主检单实例、Spec-ledger沉淀/合入/归档guard pending；当前不是D828交付。历史战役丢诊断归因未确证限制保留。未改实现/canonical/ledger、未整档/合入/清树。下方828 needs_fix均为历史，不当作当前OPEN。

### Plan 828（2026-10-22，T-10整份验收needs_fix；仅格式收尾）

冻结a030427fe15dc043871d3253101f209653cabd9c、r3，[整份报告与核销](attachments/828/review-t10-a030427fe/review.md)。功能/信任/生命周期/存储/预算/正式双门与SD审查通过；三512 3/3(275.43s)、原close9、core/旧consumer/resources、ac-core111/scalar6本轮独立过；同冻结R5证据518共同输入/137运行物/92证据hash全等可复用。唯一新T10-H01/P3：828新改ac-syntax projection_engine.rs及scalar_projection_.rs未满足rustfmt，属于T09/T10必需健康收尾，不能记债后豁免。仅两文件格式化+scalar6/全改动Rust格式门后新冻结窄复审；纯格式等价可复用重负载，不重做已闭机制。executing8/11，T01..08完成，T09/T10未闭，T11 merge-owned整档/consumer/Spec-ledger/归档guard pending。历史战役丢失诊断不确证负载归因，记录保留。未改实现/canonical/ledger、未根整档/合入/清树。下方828记录均为历史，不再将其已闭finding当当前OPEN。

### Plan 830（2026-10-22，final review R5 PASS；R4-01/02 CLOSED，无开放阻塞finding）

受审`764e87559cff016d9e0d6b2141e5f1f9903398c5`、r3，[完整R5/原反例/新三态组合/新源真实遗漏负控/冻结输入](attachments/830/review-r5/review.md)。三态区分未路由/目标/已取消；原focus-exits6/6、扩展状态9/9，取消/正确revalidate先于pending渲染不再复活焦点，合法恢复/非法拒绝/动作不丢保持，R4-01 CLOSED。新分管线精确与总量守恒/内容精确活控通过；从当前提交重新冻结正式源码，真实持续漏plane记账或content汇总都正式gate红、exit1，合法23/23，R4-02 CLOSED。定向45、原R2四holdout、六surface真实OS/中文IME、829三案、实际重定位29字段本轮均过；check/fmt/release零warning。AC01..09通过，reviewed9/10、T09完成、T10 pending；历史needs_fix/OS失败保留但不再是当前OPEN。尚需merge-owned冻结全套AGP门/真实OS/829及consumer/负控资源门通过后合入autographics-dev、Spec-ledger沉淀/归档guard清树；不是交付完成，未改实现/规范ledger、未根整档或合入清树。已批准的error-scope/Null剪贴板/每帧重绘/未测GPU驻留和AutoShader/CAP/I1–I3边界保持。有效参数24B与实际quad传输160B在沉淀表述中区分。当前结论以本R5为准，下方历史保留。

### Plan 830（2026-10-22，final review R4 needs_fix；F-830-R4-01..02 OPEN）

受审`5cd03b861832b9de49e2f04637a7fce130b1e7dd`、r3，[完整R4/同字节原例/取消组合/真实计数故障/冻结输入](attachments/830/review-r4/review.md)。原R3组合3/3与R2四holdout全过，R3-02非法Surface拒绝与R3-03字段遗漏CLOSED；定向40、六surface真实OS/IME、独立重定位29字段过。829两游戏过，Iced一次OS点击超时后同commit重跑过，两份保留。01(P1)合批pending后取消或正确revalidate卸载再frame，router=None而真实双widget均focused（None被当允许全部，pending重新聚焦）；4合法对照过2出口失败。02(P2)新上传活控在真实省略plane计数或内容汇总时仍19/19 exit0（quad160B顶替plane128B，内容>=允许等于组合）；正式源码/断言同字节，真实写操作保留，故障trace/原始JSON持久化，非当前产品漏计/泄漏。第四次needs_fix，executing4/10、T01..04保持、T05..08重开；同树work补取消时序/恢复和有区分力的计量负控，新提交重新冻结oracle再复审。原合同内必修，记债不允许延期缩面；未改实现/规范ledger、未根整档/合入归档清树，最终review后merge-owned冻结门/合入autographics-dev/沉淀/guard仍pending。历史保留，当前以R4为准。

### Plan 830（2026-10-22，final review R3 needs_fix；F-830-R3-01..03 OPEN）

受审`5aec0a63429d0a4cd3253751b195e8f74ddc2976`、r3，[完整R3/原始报告/独立组合反例/脚本/冻结输入](attachments/830/review-r3/review.md)。R2原四项holdout同字节4/4通过，R2-01/03/04/05/06 CLOSED；定向34、六surface真实OS/IME、829三案、独立重定位29字段均过，新场景源实际9999故障8门红/exit1。仍有01(P1)同帧pending两次正常点击后router=B而真实双widget均focused、blur后A残留；02(P2)公开focus拒绝foreign Surface前先释放当前合法焦点，返回false仍污染状态；03(P2)原V09/R1-F09组合上传量与内存事实/不可用原因缺失（数量守恒已修，不称泄漏；R2审核未单列旧子项，本轮补正）。独立组合探针1合法对照过2失败。连续第三次needs_fix，executing4/10，T01..04保留、T05..08重开；同树work补合批时序/拒绝原子性/完整计量诊断与永久正反控后重新冻结复审。全部既有合同内必修，记债不授权延期/缩面。未改实现/规范ledger、未根整档、未合入归档清树；最终review后merge-owned冻结门/合入autographics-dev/沉淀/guard仍pending。下方历史保持，当前结论以本R3为准。

### Plan 830（2026-10-22，final review R2 needs_fix；F-830-R2-01..06 OPEN）

受审 `dbaea29e122d2fa2a18d18ce3f09444583098efd`、r3，[完整R2/原例重放/新反例/真实坐标故障/冻结SD](attachments/830/review-r2/review.md)。R1结构dirty/超限事务/host相机/递归遮挡/卫生已闭，旧11反例10过（唯一失败为已排除的未revalidate release协议边界）；定向29契约、六surface正控、真实中文IME、829两游戏/spike、本轮独立重定位29字段均过。但01(P1)Iced事件更新未失效Canvas消费者，子蓝父仍红；02(P1)切换两个真实文本框后旧框仍focused且blur未清；03(P2)实际caret未接入，固定锚点与整平面gate代替光标区域；04(P1)第二设备3D内容因None归属绕过入口验证；05(P2)resize旧目标drop漏计，live0但created2/dropped1（计量缺陷，不宣称泄漏）；06(P1)场景命中local实际变异[9999,9999]仍14/14，预设坐标注入绕过真实路由输出。4/4新增holdout红、合法对照过，故障trace/原始JSON持久化。F02/06/07/08/09/10原例关闭与不变量未闭分开记录。连续第二次final needs_fix，下次ready前work须按报告诊断补真实入口覆盖/闭合表；executing3/10，T01/T02/T03保留、T04..08重开。全部合同内必修，不因记债允许缩面/延期。最终merge-owned实验门/合入autographics-dev/沉淀/归档/guard pending，未改实施/规范ledger、未根整档或合入清树。下方为历史。

### Plan 830（2026-10-22，final review R1 needs_fix；F-830-R1-01..11 OPEN）

受审 `dd2788bcc16ce7cff247895346afbbf343352496`、r3，[完整独立审核/反例/原始报告/冻结SD](attachments/830/review-r1/review.md)。01(P1)结构dirty遗漏导致卸载残影/resize空白；02(P1)clean父面反复叠半透明逐帧变色；03(P1)GPU限额坏资源panic且graph已提交；04(P1)多父相机命中丢实际host而随机错映射；05(P2)嵌套非交互遮挡回落父内容；06(P1)真实宿主失焦/取消/键盘IME焦点路由未闭合；07(P1)IME锚点取BFS第一挂载而非活跃路径；08(P1)S01真实UI→3D→UI、S02 reset/文本与游戏焦点、S03共享Squash等合同场景缺失；09(P1)负控未真实注入对应故障、生命周期/资源计量与当前重定位证据未闭；10(P2)SD/交接陈述与代码/OS证据矛盾；11(P2)新增warnings与rustfmt失败。原135测试、六surface正控及真实OS中文IME、829两游戏/spike均过，但独立11项反例=1过10失败（含显式revalidate合法对照；未revalidate直接release仅为协议边界，不单列缺陷）。全部既有合同内必修，不因记债获准延期。T03..08重开，executing2/10，T01/T02保留；同树work一次修齐后新冻结复审。merge-owned实验门/合入autographics-dev/沉淀/归档/guard pending；未改实施、canonical Spec/ledger、未触根整档或合入清树。下方历史保持。

### Plan 828（2026-10-22，85cbebea4 T02生产前端专项核验PASS；第一批包级复审待T03/T04）

受审 `85cbebea47dd8c62baac38879fc386ca67fe0b22`，r3；[专项报告/生产六组合/原样回放/冻结指纹](attachments/828/review-t02-85cbebea4/review.md)。synth桩管线删除，生产session单声明投影→保留CheckedEnv候选文档事务，producer真单body窗绿、同窗额外执行旧管线红；miss校验/lower/admit与hit已验对象复用边界保持。独立6组合、contract21/t01r4、原boundary11/admission2/publisher3/transaction8/关闭9、session17/r1 86/core22、六source兼容目标、精确scalar_projection_6全过，五文件fmt/diff过。无新增阻塞finding，C01..C05/F05b已测闭合保持；初版探针收敛/语法假设及filter只选5的记录保留并纠正，不计实施问题/零选择PASS。完整link失败前来源/历史映射原子性仍C02-04/T05/06已登记必修，未因本次前端拒绝/guard控制通过解除；内存/GC/正式门仍原owner。保留检查期间主Plan新增三批节奏：本收据仅显式T02专项证据，继续T03→T04后第一批统一复审，不据此提前第二批。executing0/11、其他OPEN不变，不授reviewed/merge；后续包级/最终验收与merge-owned门/沉淀/归档/guard pending，未改实施/整档/启动其他任务/合入/清树。下方为历史。

### Plan 816（2026-10-22，T04窄面R2 phase pass；R1-01 CLOSED）

受审 `08195b67e8652029ac66ce2dc0c42dde844a0fbc`，[完整独立R2及原例回放](attachments/816/review-t04-r2/review.md)。F-816-T04-R1-01 CLOSED：同字节原独立宿主坏流/exit1/exit7均TeardownFailed，保留候选路径和实际原因，干净EOF成功；首候选收尾失败无后候选副作用。发现序/身份/版本/能力/缺件控制保持，原回放零失败；从提交源码显式构建fixture默认target/debug宿主后完整22/22，client15/15、client/fixture clippy零告警、fmt/check/777/闭包通过。全新私有包源与提交同字节、默认布局构建及回归通过；新增宿主固定fixture默认target路径，须保留先构建前置，不声称支持任意共享target或依旧副本作新证据。仅T04窄面代码/验收/规范phase pass，executing7/14，T04当期/本次复用T13完成，A/T03历史交付保持。完整UI/profile/bootstrap按M815-B门待做，最终B冻结裸t/实际触面/完整consumer-profile来源与Spec-ledger仍merge-owned pending；未整档/改实施/合入/归档/清树，当前T04状态以本R2为准。

### Plan 816（2026-10-21，T04窄能力R1 needs_fix；一项异常探测收尾传播缺口）

受审 `5d8f6ebab6a2a3a3a04ca881795e94b06791a798`，[独立T04-R1/真实回放](attachments/816/review-t04-r1/review.md)。F-816-T04-R1-01(P2) OPEN：discovery忽略shutdown的Err和Failure退出分类，合法describe后坏前缀/规范exit1/异常exit7均返回已发现Ok；相同宿主底层ToolClient分别报告StreamViolation(TooLarge)/Failure(1)/Failure(7)，干净EOF正控通过。应在discover真实入口传播具名收尾错误/退出码并补正反控，不用静默回落掩盖。env优先、debug→release、邻接安装/默认安装、缺件与身份/版本/能力拒绝、坏前候选不启动后候选等独立控制通过；原fixture21/21/client15/15未覆盖此新组合错误出口。check0error、client clippy0告警、两面fmt/777strict/verify-deps通过。仅本次T04窄面needs_fix，完整UI/profile/bootstrap等M815-B不作新缺项。T03-R4 pass与已发布M816-A保持，原client方法同构/T03实现输入零漂移。executing5/14，T04/当前复用T13重开，T01/T02/T03/T12/T14及历史A/T03pass保留；原树work一次修齐此项提交复审，不推进当前依赖门，最终B冻结门/完整链/Spec-ledger仍merge-owned pending。未整档/改实施/合入/规范ledger/归档/清树。

### Plan 828（2026-10-21，T-01/27aaa34d5受影响面PASS；C05闭合，可进入T02）

受审 `27aaa34d565b11facab37008d42c6e509cc3e13d`，r3；[PASS报告/原样重放/冻结指纹](attachments/828/review-t01-27aaa34d5/review.md)。**T01-C05/P2 CLOSED**：公开recheck成功发布推进generation，与candidate commit统一基面失效；prepare临时swap/失败recheck不发布。publisher3/3（旧失败变generation1/旧commit拒绝/新current保持），事务八行8/8；C01/C02/C03/C04/F05b已测闭合保持，无新增finding。contract18/t01r4、boundary11/admission2/关闭9、session17/r1 86/core22、ac-core六目标94全过，两文件fmt/diff过。当前D01..03接缝/候选最小前置可交work/T02生产session前端热路径换接，完整session原子同点发布/矩阵仍按T02/T06、新代码再复审。按用户保持executing0/11，不自动勾T01、不授整份reviewed或merge；F01/F02/09/10剩余/11剩余/12/14等既有OPEN与owner不变。整份最终验收/merge-owned冻结门/Spec-ledger/归档/guard pending；未整档/改实施/合入/清树。此前连续失败与诊断历史保留，下方均为历史。

### Plan 828（2026-10-21，T-01/0b612fda1受影响面needs_fix；原六失败全闭，仅C05发布代际遗漏）

### Plan 816（2026-10-21，T03-R4阶段pass；R3-01 CLOSED，无开放T03 finding）

受审 `5720a90594b8e5964b82c3772c2f52814597cbb9`，仅测试oracle/注释变化；[独立R4及证据](attachments/816/review-t03-r4/review.md)。F-816-T03-R3-01 CLOSED：从新提交原测试块独立重建晚复位变体，真实VM返回2时新标量断言红（left2/right1），正确入口同测试绿；三份测试块同hash、与R3旧块不同，未重跑冻结旧副本冒充修复。R1五项/R2两项保持CLOSED，依赖/配置/probes/生产实现与R3相同的指纹及前缀证明允许复用其已绿证据。runtime118过+4ignored、fmt/diffcheck过，777 strict重跑pass/0违规/3grandfathered/132边；clippy仍30唯一旧IO错误有既存同构归因、language改动零诊断。仅T03代码/验收/规范当期phase pass，executing6/14，T03/当前复用T13完成；已发布M816-A保持。下一步T04窄能力门已具备，完整UI正控/profile/bootstrap按M815-B门推进。最终B冻结裸t/实际触面档/完整consumer-profile来源与Spec-ledger仍merge-owned pending，当前未整档/合入/归档/清树，不等于整B或整Plan交付；历史needs_fix记录保留，当前T03状态以本R4为准。


受审 `0b612fda1ce004f0565a4f2e1057768f841a0f31`，r3；[报告/原八行适配/单失败及正控/冻结指纹](attachments/828/review-t01-0b612fda1/review.md)。C05候选所有权重设计有效，原八行同输入/同状态oracle适配8/8，上轮六失败全闭；C01/C02/C03/C04/F05b已测闭合保持。**原T01-C05/P2仅窄残项OPEN**：公开recheck_function成功替换当前条目未更新generation，只有candidate.commit更新，实际当前1→prepare2(base0)→公开recheck发布3(gen0)→旧候选commitOk覆盖成2。publisher3控制2pass1fail，新候选间stale拒绝/失败recheck不失效两合法对照过；不新增ID，不称session已发生污染。原boundary11/admission2/关闭9、contract16/t01r4、session17/r1 86/core22、ac-core六目标94全过，四文件fmt/diff过；保留旧API合法原地语义，修复需让所有真实发布统一参与基面失效，纯prepare临时swap/失败/取消不发布。只同树补此遗漏，勿重做已闭候选机制，三联动/八行通过后冻结复审，再T02全面换接。executing0/11、其他OPEN不变；最终验收/merge-owned门/Spec-ledger/归档/guard pending；未改实施/整档/合入/清树，记债不授权缩面延期。下方为历史。

### Plan 828（2026-10-21，T-01/de4cba702受影响面needs_fix；C04已闭、仅原C05残项）

### Plan 816（2026-10-21，T03-R3 needs_fix；两项产品修复与777通过，仅余argv回归oracle）

受审 `d93106fd20a10ca6e4a435b8edbbdfc1518e0e34`（实现 `2f2b54888`），[独立R3与持久回放](attachments/816/review-t03-r3/review.md)。R2-01双槽注入与R2-02入口argv复位产品反例CLOSED，R1五项保持，777 strict pass/0违规/3 grandfathered/132边。仅F-816-T03-R3-01(P2验证缺口) OPEN：新增永久测试执行返回argv长度标量，却按逗号片段数断言n=1，VM正确返回1与泄漏返回2均被接受；晚复位独立真实VM副本保留整个提交测试块不改、测试仍过，观察正确1/变体2且返回后全局表为空。当前生产实现已正确先清空，不表述为仍有产品泄漏；应断言VM标量值并用该负控验证漏检消除，修复后从新提交重生成变体核对测试块。runtime118过+4ignored、122名唯一、集成10/10、管理8/8、check/fmt/零UI闭包/类型单源保持；clippy30唯一旧IO错误有同构归因。executing4/14，T03/本次复用T13重开；已发布M816-A及T01/T02/T12/T14保持。原树仅修oracle与相应负控提交后受影响复审，T04暂不启动；最终B冻结门/完整链/Spec-ledger仍merge-owned pending。未改实施/整档/合入/规范ledger/归档/清树，当前T03状态以本R3为准。


受审 `de4cba7022a2dd9f2d03ee3dea91322a5088674c`，r3；[报告/八项真实事务控制/原样回放/冻结指纹](attachments/828/review-t01-de4cba702/review.md)。**T01-C04/P1 CLOSED**：五profile公开完整凭证受控拒缺body，额外五profile调用/未调用混合十组合拒绝，函数级脚手架合法保持。**T01-C05/P2 PARTIAL/OPEN**（不增ID）：prepare后置verify拒绝恢复有效、顺序取消/继续与closed过；但成功prepare返回当前env已换成候选、drop不恢复，commit只查closed不持候选/不核owner基面，restore只比名/槽。同名foreign restore实际接受并改另一环境9→旧1；双候选取消A再commitB返回Ok却实际1应3，先commitB后迟到取消A亦回1。独立事务8=2pass6fail；当前session未接新env，不报已发生session污染，原F05b foreign/late守卫不重开。原boundary11/contract13/t01r4/关闭9/session17+r1 86/core22及ac-core六目标94过，额外admission2过，五文件fmt/diff过；旧11的D03例只是旧原语示范，永久A/B实际顺序、foreign异名，绿色不覆盖隔离不变量。C01/C02/C03及F05b保持CLOSED，executing0/11、其他OPEN不变。连续失败先对账候选所有权与发布点/owner基面，下一轮同树仅修C05，候选隔离、commit真安装、drop/cancel不改当前，重验后冻结复审，通过后才T02全面换接；记债不授权缩面延期。最终验收/merge-owned门/沉淀/归档/guard pending；未修实施/整档/合入/清树。下方为历史。

### Plan 828（2026-10-21，T-01/23a6b35a0受影响面复审needs_fix，旧三项闭合）

### Plan 816（2026-10-21，T03-R2受影响复审needs_fix；原五例闭合，新增两项修复回归）

受审 `ae6eb14dc063a4896cfebfb40202536caf3ae848`，r2/T-03；[完整独立R2及持久回放](attachments/816/review-t03-r2/review.md)。R1-01..05五项原例CLOSED；新增F-816-T03-R2-01(P2)：compat ctor先占OnceLock，使调用方首次显式provider注入静默失败；相同consumer的runtime-only对照接受，compat真实链接进程拒绝。F-816-T03-R2-02(P2)：新语言adapter绕过历史run_file的参数复位，有效process.args源两入口真VM成功，native argv旧1/新2且前次sentinel泄漏；空参数正控保持，读取失败也旧清空/新残留。配套777 strict因auto-man/Cargo.toml锚定输入变更exit2/stale_baseline，须随修复处理，不复用旧绿；132声明边metadata一致、3既存逐边注记。runtime117过+4ignored、集成7/7、management8/8、121测试名唯一、类型单源与420包零UI闭包保持；check/fmt通过。clippy30唯一旧IO错误在与原基线同构两文件，证据归因保留。executing4/14，T03/当前复用T13重开；已发布M816-A与T01/T02/T12/T14、A历史pass保持。原树work一次修齐两项、777与定向控制提交后受影响复审，T04暂不推进；窄tool门不等M815-B，完整UI正控/profile/bootstrap等M815-B。未改实施/整档/合入/规范ledger/归档/清树；当前T03状态以本R2为准。


受审 `23a6b35a0e94a6c948230df94c0e686129c2e8ae`，r3；[报告/五profile公开准入反例/原样回放/冻结指纹](attachments/828/review-t01-23a6b35a0/review.md)。**T01-C01/C02/C03 CLOSED**：单body实产物1、同窗真旧synth使新生产门红、private_interfaces新增warning清除。**T01-C04/P1 OPEN**：五profile schema放宽body后公开binder产MAX哨兵，完整verify继续依赖旧binder拒绝前提而授信，真实native均越界panic；原descriptor同缺body文本拒绝。**T01-C05/P2 OPEN**：D03允许后置失败候选留当前env，严格隔离列为可选，候选机制/最小事务首例未定；原语已证recheck成功后verify拒绝不自动恢复，session尚未接新env，不报已发生session污染。contract6/收编4/关闭9/session17+r1 86/core22与六ac-core目标过，独立11=6pass5fail（同C04五profile），九文件fmt/diff过；原独立4原样3pass1fail残留旧弱谓词，以真实同窗生产门等价重验关闭C02。D02有界单元派发/真实跨修订身份及copy执行、递归/局部空间/完整trap span、真实坏绑定拒绝过，完整F02仍OPEN。executing0/11，F05b与既有来源闭合保持；其他OPEN不变。当前两项均既有合同内必修，不授权缩面/延期。连续两轮T01失败先对账共享授信边界/候选所有权根因与覆盖调整，同树work一批修齐再冻结复审；暂不T02全面换接。merge-owned冻结门/沉淀/归档/guard pending；未修实施/整档/合入/清树。下方为历史。

### Plan 816 T-03（2026-10-21，T-13受影响复审T03-R1，needs_fix；M816-A已交付保持）

受审 `1629aa60f0bc890c06a6a403aad5e6c07697c35c`，r2/T03；[五项复审/独立consumer及闭合oracle](attachments/816/review-t03-r1/review.md)。F-816-T03-R1-01..05(P2) OPEN：旧库UI入口新增手工install前提；runtime非UI VM服务回调UI provider、Rust workspace缺provider返回空值；旧auto_man::util六路径E0432；Git attached/detached判定反转；四条adapter旧回归被删且一条重复登记。真实consumer反例与已安装/合法API占口/clean-dirty/type identity等对照固定；两被删纯回归在无UI消费方2/2可过，旧测试迁移不能靠总数。runtime静态闭包420包禁项0/类型单源通过，三包check、runtime115次执行（114唯一通过+4ignored）、management8/8及777 strict132边0违规通过；clippy旧30唯一错误在完全同源旧模块，另有重复属性新告警归05，未声称全绿。T03与本次复用T13检查重开，executing4/14；原树修齐再审，当前不推进T04。窄T04只等T03+已发布窄tool，完整UI正控等M815-B，不误加整体815门。A十轮审查/实际发布与T14收据保持；未修实施/整档/合入/规范ledger/归档/清树，B最终冻结门和沉淀仍pending。

### Plan 828（2026-10-21，T-01/3e60af2c8受影响面复审needs_fix）

受审 `3e60af2c8aa2c287633f4700b377714e94c4ff4f`，r3；[复审报告/独立反例/原始输出/冻结指纹](attachments/828/review-t01-3e60af2c8/review.md)。**T01-C01/P2 OPEN**：stub_resolved先深clone拥有式body再清空，scoped emitter仍为全部函数生产body文档，真实三函数单body发射得到3个body，不能按接口目录遍历授PASS。**T01-C02/P2 OPEN**：真实旧synth管线计划2函数后原同gate仍true，固定receipt/局部env计数与gate(None,None)不足以发现额外全量工作。**T01-C03/P2 OPEN**：新CheckedEnv.sigs与私有FnSig可见性不一致，新增private_interfaces warning，须本轮处理。独立frontend4控制2pass2fail，合法冷编对拍/verify和非首位递归正控过；原contract5/5、r23a关闭原样9/9、六文件fmt/diff过。D02无merged方向/旧现状量化可保留，所选局部表/派发机制首例及D03候选环境事务责任仍PARTIAL；T01不通过，不直接进入T02全面换接。全部为在途必修项，登记不授权延期/降级；F05b与既有来源闭合不重开，其他F01/02/09/10其余/11其余/12/14 OPEN及executing0/11保持。下一步同树work修三finding并补前置证据，新冻结根受影响面复审；merge-owned门禁/沉淀/归档/guard仍pending。下方为历史。

### Plan 828（2026-10-21，r23a受影响面复审PASS；F05b-C01关闭拥有引用释放闭合）

受审 `47894c2e6747c8c06032be7a3d40bf00b90a204d`，r2；[r23a报告/Weak原例/所有权组合/冻结证据](attachments/828/review-r23a/review.md)。**F05b-C01/P2 CLOSED**：close清fns并替换轻量vacant根，无外部owner的根/HIR/code在close即死；旧close6/6（两失败转绿），新增3/3覆盖空根普通/分步执行与getters/幂等、外部history-hit候选处置后释放、最后PausedRun完成/实际取消后的Weak死亡。永久86/86、主17/17、core22/22、原62会话62/62和来源矩阵保持，fmt/diff过。F05b已测取消/终态/关闭拥有引用范围CLOSED，无新finding；四既有probe warning及非阻塞注释重复归F14。F01/02/09/10其余/11其余/12/14 OPEN不变，executing0/11，T06/T07未整体完成；继续同树work核心必需项。最终pass后的merge-owned冻结门及Spec/ledger/归档/guard仍pending；本轮未改实施/整档/合入/清树，下方为历史。

### Plan 828（2026-10-21，f1cd60778/F-05b受影响面复审，needs_fix；关闭拥有引用未释放）

受审 `f1cd60778f5438beecc3e35bb4b2afb56a9030fc`，r2；[r22a报告/关闭Weak反例/冻结证据](attachments/828/review-r22a/review.md)。r22a三函数24格矩阵完整收编PASS；取消不安装、兄弟候选提交/迟到取消、跨会话、全部终态守卫/幂等、退役history代码释放和真实PausedRun关闭后完成均PASS。**F05b-C01/P2 OPEN**：close清history/store却保留self.current与FnRecord当前HIR/code；无外部pin的root/HIR/code Weak在close后仍活，drop(session)才死，违反§5.4/V06关闭释放。独立close6控制4pass2fail（同一机制），永久85/85、主17/17、原62会话62/62、原相邻24格及历史来源矩阵过；fmt/diff过。F05b PARTIAL，T06/T07未整体完成；executing0/11。其他F01/02/09/10其余/11其余/12/14及既有来源闭合保持；不能用F10开放替代F05b关闭释放要求。原树work补close拥有引用释放、保活外部pin与PausedRun并收编Weak正反控后复审。最终pass后的merge-owned冻结门及Spec/ledger/归档/guard仍pending；未改实施/整档/合入/清树。

### Plan 828（2026-10-21，r21a受影响面复审PASS；函数/指令身份两项P2闭合）

受审 `3d14a15d613dbd79724c7dd0ac24917dc5169a28`，r2；[r21a报告/原样重放/相邻矩阵/冻结证据](attachments/828/review-r21a/review.md)。**F11-S01/function-id、F10-S02/instruction-id CLOSED**：来源证明同时绑定instr、func和映射后端点，选择与写回共用完整谓词；原binding6/6（四失败转绿），永久82/82，applicability5/5、generation8/8、sidecar6/6、62会话62/62、主17/17保持。新增三函数24格全过，含合法非零func1、错用同snapshot func0/MAX、重复instr及双轴损坏，primary/repair/无repair冷写回和公开执行/二次恢复。无新增finding，四既有probe warning归F14。仅本轮来源适用性/修复不变量关闭；F01/02/05b/09/10其余(A07/依赖/GC)/11其余(changed-only/manifest)/12/14仍OPEN，executing0/11；T02/T07未整体闭合，不授reviewed或交付。最终pass后的merge-owned裸t+tv/必要触面consumer/Spec/ledger/归档/guard仍pending；本轮未改实施/整档/合入/清树，下方r20a为历史。

### Plan 828（2026-10-21，r20a独立修复复审，needs_fix；来源身份/修复准入仍未闭）

受审 `e083f2a28ec4d8df05caf5013d502b0c16c0ce0d`，r2；[r20a报告/四失败反例/冻结证据](attachments/828/review-r20a/review.md)。r19a原applicability5/5（两失败转绿）、generation8/8、sidecar6/6、62会话62/62；永久76/76、主17/17、core22/22及798定向兼容全绿。**F11-S01/P2仍OPEN**：v2只比映射端点不比func，func0→u32::MAX实际准入且位移16格后返回旧23..28/funcMAX，应39..44/func0；坏primary继续遮蔽好repair。**F10-S02/P2仍OPEN**：忽略instr，[0,1,2]→[1,1,2]被弱谓词接受，后置verify回冷；已有好repair未被选、无repair回冷也未修复，第二次仍admitted0应1。新增6控制=2pass4fail，均真实store/执行输入及mutation断言；两项沿用既有完整不变量，不新增产品scope。probe四warning保留F14；其他F01/02/05b/09/10其余/11其余/12/14不变。保持executing0/11，T02/T07未闭；记债不批准延期/缩面。最终pass后的merge-owned裸t+tv/必要consumer触面/Spec/ledger/归档/guard仍pending；本轮未改实施/跑整档/合入/清树。

### Plan 816（2026-10-21，M816-A独立阶段复审R10，phase pass；当前finding全闭，合入门pending）

受审 `2551467776fea8844d43eed44dc3d0b62a7a2817`，r2/M816-A/T13；[独立R10/闭合矩阵及冻结证据](attachments/816/review-r10/review.md)。F-R3-02 CLOSED：写端准入移到所有reader/writer前，原四创建/复制故障入口具名且线程4→4、非owned持有者存活；F-R9-01 CLOSED：正常清槽后暂停组合等待实际结束并join，Done/无活writer/不提前返回。61不同现有Windows测试、全部旧共享回放/健康/闭包/777/CLI-Man及Linux净新增warning0通过。新增validate集测仅覆盖提前InvalidSpec拒绝，真实分配故障清理由持久R9四入口probe和顺序审查证明，不扩大负控声明。当前无开放finding，既往记录保留；仅A阶段pass、executing4/14，T01/T02/T12/T13完成。T14冻结裸t/最终触面/新包fixture闭包与关键回放证据、实际合入/SD01-A+SD05-A/受管ledger-index/来源读回仍pending，门通过前不得合入或称交付；无VM/trans/book/UI生成/AAVM触面，最终并集复核，tf主检出到期批量。本轮未改实施/整档/合入/规范ledger/归档/清树；保留原树继续B，当前状态以R10为准。

### Plan 816（2026-10-21，M816-A独立阶段复审R9，needs_fix；run拒绝收尾未闭，新增正常完成误判）

受审 `89b0b33ef71fd6c5a3f40fd8a7fc726063efcefa`，r2/M816-A/T13；[独立R9/两消费方真实失败入口与完成状态对照](attachments/816/review-r9/review.md)。F-R3-02(P2)仍OPEN：fallible凭证API和具名映射已验、client创建/复制失败线程4→4，但run两错误出口直接?绕过finish_early，错误返回后两reader存活（4→6），非owned持有者结束后才回4；两新增局部负控没到实际消费者/清理。新增F-R9-01(P2修复回归)：writer正常清槽后未返回窗口被is_finished+None检查误报缺凭证并带活writer返回；同一测试/透明调度hook当前失败、R8基线通过。60不同现有Windows测试、旧R1/R2/R5/R6/R7与终止失败回放全过，原取消时序/终止有界化/Linux健康保持，F-R7-01/F-R6-01/F-R5-01 CLOSED。executing1/14，T02/T12重开、T13未过、T01保持；原树一次修齐两出口与正常完成竞态、补真实负控后提交复审。SD05-A对齐、SD01-A全出口真停不能发布；T14冻结门/合入/Spec/ledger/来源pending。未改实施/整档/合入/归档/清树，当前以R9为准、历史保留。

### Plan 816（2026-10-21，M816-A独立阶段复审R8，needs_fix；仅余取消凭证初始化失败残项）

受审 `2d21cff8c3eb813fbce389d5449e0bb0311f1355`，r2/M816-A/T13；[独立R8/故障状态回放及闭合矩阵](attachments/816/review-r8/review.md)。F-R7-01 CLOSED（Linux净新增告警0）；F-R3-02有效凭证时序/客户端终止失败有界化子项CLOSED，仅取消凭证初始化/复制失败仍OPEN(P2)：.ok()/Clone空句柄静默丢能力，重发仍用同一凭证，“非承力冗余”说明不成立。TEMP生产lib原样前缀+追加测试、None/NULL两个生产失败结果边界注入，均3000ms PipesHeld且writer仍活；断言前等有限后代结束并join，未伪称OS实际复制失败。58现有Windows测试及R1/R2/R5/R6/R7旧回放全过；新终止失败注入0ms具名返回/真实收尸通过；健康/闭包/777/CLI-Man check通过。F-R6-01/F-R5-01保持CLOSED，无新增独立finding。executing1/14，T02/T12重开、T13未过、T01保持；原树只补凭证失败前具名拒绝或真实兜底及永久负控，提交后受影响复审。SD05-A对齐、SD01-A全路径真停不能发布；T14冻结门/实际合入/Spec/ledger/来源仍pending。未改实施/整档/合入/归档/清树，当前以R8为准，既往记录保留。

### Plan 816（2026-10-21，M816-A独立阶段复审R7，needs_fix；Linux编译已闭，取消检查后窗口未闭）

受审 `05d3940c6f57254bf74027079d4d00ac70ca8bac`，r2/M816-A/T13；[独立R7/透明调度插入及共享回放](attachments/816/review-r7/review.md)。F-R6-01 CLOSED（Linux两包+consumer check exit0），F-R5-01保持CLOSED。F-R3-02(P2)仍OPEN：旧R6入口前栅栏过，但内层stop检查后、真实write前暂停，取消槽关闭后放行，生产3s收尾后PipesHeld且writer仍活；client timeout/shutdown仍经terminate失败后无界wait，取消凭证失败静默降级未改（失败分支源码证据）。新增F-R7-01(P3)：Linux cancel局部变量/Worker.cancel字段两条净新增warning，三旧warning不计。58不同现有Windows测试及R1/R2/R5/R6旧输入全过；Windows健康/闭包/777与CLI-Man check过，不能代替新时序与净新增告警检查。executing1/14，T02/T12重开、T13未过、T01保持；原树修取消协调设计/失败路径与告警，补永久控制提交后再审。SD05-A对齐，SD01-A真停断言不能发布；T14冻结裸t/触面/新包fixture/实际合入/Spec/ledger/来源仍pending。未改实施/整档/合入/归档/清树；历史记录保留，当前以R7为准。

### Plan 816（2026-10-21，M816-A独立阶段复审R6，needs_fix；R5-01闭合，取消竞态与Unix编译未过）

受审 `a972286fd5f0aa05338ef4ca0c09c54a56de0027`，r2/M816-A/T13；[独立R6及确定性回放](attachments/816/review-r6/review.md)。F-R5-01 CLOSED：原stop读错/半帧三注入全过。F-R3-02(P2)仍OPEN：原writer已挂起取消场景通过，但取消先于真实write时凭证被消费关闭，随后WriteFile仍阻塞，生产3s收尾后PipesHeld且writer仍活；client早退与OwnedProcess Drop仍有未闭错误出口。新增F-R6-01(P1)：Windows专属类型无条件泄漏至Unix签名，真实Linux编译两E0433/exit101，上个6e03原源码同目标exit0；须两crate/consumer整体cfg隔离，不砍Unix支持。58个不同Windows定向测试及R1/R2/R5原回放均绿，不能代替新增取消顺序/跨目标负控；健康/闭包/777通过。executing1/14、T02/T12重开、T13未完成、T01保持；原树一次修齐/永久控制/提交后复审。SD05-A对齐，SD01-A真停/跨平台断言不能发布；冻结合入门/Spec/ledger/来源仍pending。未改实现/整档/合入/归档/清树；当前以R6为准，既往记录保留。

### Plan 816（2026-10-21，M816-A独立阶段复审R5，needs_fix；R4同提交pass已被新证据替代）

受审 `6e03f5f268ee0eb4a3c2b9f64d4924c226977b72`，r2/M816-A/T13；[独立R5/实机及确定性共享输入](attachments/816/review-r5/review.md)。F-R3-02重开(P2)：DirectChildOnly+非owned后代持stdin读端，run/client 250ms超时约3254/3272ms后返回PipesHeld，但own writer线程4→5，释放测试后代才回4；有界具名并不是真停，永久测试接受PipesHeld后再释放keeper的oracle不足。早退stop不drain/忽略join失败亦未闭。F-R5-01新增(P2)：R3 stop排空helpers返回()并吞read错，设施Stopped/stderr Ok、半帧仅Done丢TruncatedEof，三确定性注入全失败。两项均原合同内，不授权真停/错误语义降级。53个不同现有定向测试及R1五原例/R2四控制全部通过，旧常见路径修复保持；健康/闭包/777通过。T02/T12/T13重开、T01保留，executing1/14；原树work诊断两处false oracle/终态传播后修齐、永久回归、提交再审。SD05-A已对齐，SD01-A不能发布；merge-owned冻结门/实际合入/Spec/ledger/来源仍pending。未改实现/整档/合入/归档/清树；下方R4等均历史，以R5为当前结论。

### Plan 814（2026-10-21，R8/T-10 B最终复审就绪核查，needs_fix）

受审 `780415083650ddbfdd34587baf7e6e93af25e9ee`，r3、B work交接；[R8收据/限定核查与冻结输入](attachments/814/review-r8/review.md)。当前三项OPEN：F814-R8-01(P2) V-03仍明示Vue/Playwright双端对照未跑，却全勾T08并列“非本Plan面”，原B合同oracle未获准取消；02(P2) T09声称SD03全文但handoff§5只有提纲，缺可审定B正文及相对A已发布Spec的精确增量/hash/AC映射，仍指A的T14/T15；03(P3) 四包check过，但新runtime根lib.rs:66/72两未用再导出warning与新ui-runtime-consumer格式红未清。明确不把上层3条A旧warning/runtime全部警告判新增。提供的18选择清单经显式路径+R6身份证明+三个根模块源码pin，九档无遗漏/歧义，不报实际丢测；不认证工作脚本唯一叶名泛化，当前HEAD实际列表/完整B运行寿命仍待最终审查。因已知work-owned oracle未完成，本轮不展开完整最终验收，未整档/GUI/修实施/合入/规范ledger/归档。重开T07/T08/T09，保留T04/05/06实施及A已发布历史；原front10与实际12勾不一致，重开3后按真实任务数为executing9/15。next原树work一次补齐三项、提交并更新精确handoff，再进完整T10；记债不授权延期或缩面，最终pass后merge冻结门/来源知识与实际发布收据仍pending。A发布及下游已开放能力不因未合入B核查而撤销。

### Plan 816（2026-10-21，M816-A独立阶段复审R2，needs_fix；三项已闭三项未闭）

受审 `4372d56d90670210e90a5a7a97e672cec1867a3c`，r2/M816-A/T13；[完整R2/闭合表/原例及相邻组合](attachments/816/review-r2/review.md)。F-R1-01阻塞写、02 owned根退出/持管道后代、04 Windows挂起入Job时序独立CLOSED；原五反例5/5通过，双向大流量正控字节完整。F-R1-03(P2)仍OPEN：关闭阶段坏帧已被reader报Violation，却在join_all_bounded中丢弃并返回Success；05(P3)原格式/文档已清，但fixture新增:395 unused_mut；06(P2)正常helper注入过，生产超时拆除仍吞收尾失败、stderr仍吞读错，250ms超时实等6268ms报告elapsed250ms，返回后两own reader仍活（线程4→6，释放测试后代才回4）。属于原不变量残项/修复健康回归，无新增ID、不批准将真退出降低为有界等待；非owned后代继续遵守不清理规则。44个不同现有定向测试通过，不能替代上述两失败控制。SD05-A处置已对齐；executing1/14，重开T02/T12，T01保持；原树work诊断helper与实际收尾的覆盖断层，一次修齐03/05/06、永久控制及提交后复审。merge-owned冻结门/实际发布/Spec/ledger/来源仍pending；未改实现/整档/合入/归档/清树。R1历史保留，当前状态以R2为准。

### Plan 814 M814-A 发布遗留跟进（2026-10-20，T-15 收据）

master `f6e07acee` 发布后两项跟进：①交付投影不感知 .gitignore——master 树
ffi_dual `build_a2r/` 忽略态生成残留（含绝对 path 的生成 Cargo.toml）曾使
792 driver 首轮判红（外部 path 守卫），清理后 25/25 复绿；投影应在 staging
时跳过 ignore 态路径或在守卫前过滤生成物（owner=auto-man 交付域，B 阶段
或独立修复）。②777 master 侧基线重采样被并发会话脏文档阻塞（拒绝脏树
刷新），树静后补（strict 当前 2 violations=stale baseline，非真实违边）。

### Plan 816（2026-10-20，M816-A独立阶段审查R1，needs_fix）

受审 `6b4bf9c2fcf3e872b33f6cc8505cf9fa09aa550f`，r2/M816-A/T-13；[完整报告/冻结SD/可重放反例](attachments/816/review-r1/review.md)。当前六项OPEN：F-816-R1-01(P1) 250ms deadline不覆盖stdin/协议阻塞写，约1800ms断管才返回；02(P1) 根先退出后代持管道导致run/shutdown越过期限约1800ms仍Success；03(P2) 合法响应与坏前缀粘包误报Timeout，拆分正确StreamViolation；04(P1) Windows先spawn后assign Job有早派生逃树窗口（源码证明）；05(P3) 新client/fixture格式未过、execution文档3条新warning；06(P2) reader/read/join/cancel错误被吞（分支核查，未声称内核错误实测）。均为阶段合同内缺口，登记不授权延期/降级。29个不同原定向测试、真实consumer fresh/locked与闭包、777 strict、CLI/Man check及新包clippy通过，不覆盖五个新增失败观察；反例回放exit1含三个对照。executing1/14，保留T01、重开T02/T12，T13未过；原树work修齐并补永久控制后提交再审。B依赖/发行保持原门，SD05-A候选处置需对齐。merge-owned冻结裸t/触面/实际合入/Spec/ledger/来源仍pending；未改实现/整档/合入/归档/清树。

### Plan 828（2026-10-20，修复复审R2，就绪/原例与相邻控制，needs_fix）

受审 `791c62ab251b5d0f36d3d5610fade600760d2f52`，r2；[R2关闭表/11项重放/诊断与AC-V-SD](attachments/828/review-r2/review.md)。**R1-03/07/13 CLOSED**（递归与互递归/旧snapshot、恢复后未改代码Arc、脚本参数/workspace/零选择与错误传播）。**05/06/08/09/14 PARTIAL**：跨会话原例修好但取消/关闭未做；凭证自证原例修好但Scalar凭证仍获Core环境接受；trace启动修好但trace在未改callee时caller合法体编辑被拒；冷启4MiB原例修好但完整资源门未做；fmt修好但文档/SD和新增context_revision dead_code待清。**01/02/04/10/11/12仍OPEN**：真实函数前端/执行payload、未改trap位置、A07/实际依赖及GC、持久全unit重写、正式IPC/双线内存和真实反控缺口。永久修复6/6、原17/17绿；独立原7例6过1失败，新增4控制2过2失败（总11例8过3失败）；不以重复scope凑覆盖。work自己仍列in_progress/必需OPEN，故仅就绪/有界复验，不能授最终pass。executing0/11保持，下一次就绪须先补原树实现及诊断/覆盖调整；记债不批准延期。未改实施/跑整档/合入，merge-owned冻结t+tv/consumer与沉淀/归档/guard仍pending。下方R1为历史，已闭子项不复活。
### Plan 828（2026-10-20，独立送审就绪/有界反例复审R1，needs_fix）

受审 `940445bf57674780bc6ff6c68928c0c7148a0dbf`，r2；[R1报告/AC-V-SD/7项可重放反例](attachments/828/review-r1/review.md)。**F-828-R1-01..12(P1) OPEN**：热前端仍整Program resolve/typecheck/Atom中转；snapshot重建全体执行payload；递归体热更新被unit准入拒绝；未改函数trap来源陈旧；跨会话PreparedEdit错误安装；凭证未核真实环境；restore后未改代码身份切换；旧trace支持丢失；4MiB输入cap绕过；A07/实际依赖及GC释放证据缺失；持久热编辑重编解码/写入全部unit；正式worker/IPC/双线内存和真实反伪造门未交付。**R1-13(P2)/14(P2，fmt子项P3) OPEN**：脚本参数/非成员workspace/零选择保护缺陷，交接及SD与现状不符、新模块fmt红。已有828测试17/17及scalar差分6/6绿，独立7例7失败可复现；记债不批准延期/缩面，正式/内存不得转batch或后继。Plan回executing0/11，所有work任务完成断言重开，现有实现和正控历史保留；原树一次修齐后提交复审。未改实施/跑整档/合入/归档/清树；独立pass后的merge-owned裸t+tv、必要workspace/consumer门及Spec/ledger/guard仍pending。
### Plan 814（2026-10-20，R7/T-14按r3复审，M814-A phase pass；当前finding全闭）

受审 `256613936b6a5e9baea450e5c545899ee7a661dc`，revision3/M814-A；[R7阶段收据/AC-SD矩阵/独立重验及复用边界](attachments/814/review-r7/review.md)。R4-01在r3批准后的具名登记例外与端口归属下CLOSED，r2不通过保留为历史；当前R3-01..06/R4-01全部闭合。原树/依赖/配置未变，R6冻结34输入hash一致；复用strict proof九档逐ID及警告净新增0/减少7，不认证工作脚本唯一叶名泛化。独立重验显式host、直达Parser、frame显式覆盖/VM快照与autodown全操作/错误对照均exit0，无UI源码fresh+locked SDK5/5、compiler外部消费4/4。当前候选§8与SD已冻结绑定r3/256613936，SD03完整runtime留B。T14完成、executing5/15，只给A阶段pass；T15冻结裸t/触面tv·tu·tt及必要docs/schema/book、aavm触发面适用taa、实际A合入/规范ledger/index/版本来源consumer读回收据仍pending，tf主检出到期单实例。门红改代码则影响复审/新冻结门；当前pass不覆盖后续实现。未整档/改实施/合入/实际发布/归档/清树，A未交付，原树留B；下方814记录为历史，无新增阻断或批准延期/缩面。

### Plan 814（2026-10-20，R6三项未闭复验，needs_replan；仅余合同授权）

受审 `256613936b6a5e9baea450e5c545899ee7a661dc`，r2/M814-A；[R6报告/显式九档证明/警告复核/精确合同草案](attachments/814/review-r6/review.md)。R3-05 CLOSED：18件清单持久化，工作验证器原删除盲区已修；review另将四条实际迁移固定为显式映射、禁用叶名推断，九档旧ID全部核销且删除/同名替换负控检出，逐ID证据冻结。工作脚本的唯一叶名泛化不单独获“健全”认证；当前映射通过依据为独立strict proof。当前tu 869描述符/867唯一ID与原重复保持，taa编译/list6270与冻结新集合完全相同，未整档。R3-06 CLOSED：五包check过、完整路径/重复数对照原基线新增0/减少7，Drop两单测及跨crate四控制过、fmt/diff check过；不要求清仓旧warning、不延期B。R4-01事实纠正/提案准备CLOSED，但用户批准及正式合同生效仍OPEN：实现保留inventory和trait迁位、主计划仍r2，本次审核不代批。已备具名r3精确草案（上层启动注册轻表、只登记不执行UI业务/I/O；UiParseContext/UiGrammar入轻端口，SDK零UI与旧API/状态保持），未修改canonical/ledger或实际AC。executing1/15保持，T02/T03/T13未勾；用户决定→new正式修订→受影响验收，维持原合同则继续兼容方案，不推定砍API。阶段pass后的merge-owned冻结门/A实际发布/规范来源收据仍pending。未改实施/整档/合入/归档/清树，下方814旧记录为历史。

### Plan 814（2026-10-20，R5未闭问题与inventory合同对账，needs_fix）

受审 `16cc4f14a732f593244f4b60377dd6f1f01bef35`，r2/M814-A；[R5闭合表/合同逐项对账/验证器实测负控/冻结SD](attachments/814/review-r5/review.md)。R3-02身份升级/晚装配旧条目失效、R3-03 SDK实际输入428项禁止项0/无UI源码fresh+locked5/5均CLOSED；host/autodown行为保持CLOSED。R3-05别名包选择与三个代表项遗漏已修且3/3，完整映射证明余项仍OPEN：迁前原始清单随临时树删除，现存exact checker负控删除同名测试仍八档unmatched=0；不声称又发现实际漏测。R3-06 fmt/cfg子项CLOSED，原master基面新增≈14迁移warning未经批准转B，余项OPEN。R4-01(P2)仍OPEN：显式装配有进展，inventory直达兜底与未变r2 AC-02冲突；锁定inventory0.3.25实际用Windows启动构造器注册，提案“无静态构造器”须纠正；旧host行为关闭未授权机制。UiParseContext归属变更已有具名SD，但需正式合同/规范批准，不由复审默批或要求砍旧API。executing1/15，重开T02/T03/T13、保留T01与已修证据；原树work修健康/完整映射，保留语义变化则先new修订批准。记债不授权延期/缩面；阶段pass后merge-owned冻结门、A实际发布/规范ledger/来源收据仍pending。未整档/改实施/合入/归档/清树。下方814旧条目为历史，按本条认当前闭合状态。

### Plan 814（2026-10-20，R4重点复验六项，needs_fix）

受审 `6418f99efe0af2432a652212e98d39b973515cd9`，r2/M814-A；[R4闭合表/原例与相邻组合/独立源码消费](attachments/814/review-r4/review.md)。原host/cache/autodown三探针全过，无UI源码快照新锁+locked SDK5/5；R3-01/04原行为CLOSED，显式默认/快照及autodown往返/错误正控也通过。R3-02仍OPEN：None占位拒升级、晚装配保存误给旧条目改盖新身份；R3-03清单/源码执行子项CLOSED，SDK实际BUILD_INPUTS含UI/Man余项OPEN(P2)；R3-05的86名称与tt已修，但tb等原档选择漏项未闭；R3-06门面/cfg已修，新修复cache/macro片段fmt仍红。新增F814-R4-01(P2)：inventory隐式装配违反未变r2合同、trait迁位/缓存Spec子集未对账。Plan executing1/15，重开T02/T03/T13、保留T01与已修证据；原树work修齐具名边界提交再审。未整档/修实施/合入，后续阶段pass后的merge-owned冻结门/实际发布/规范/ledger收据仍pending。

### Plan 814（2026-10-20，M814-A独立阶段复审R3，needs_fix）

受审 `abe9c99002fe7bafb49a9f86c5867f68d796d65a`，r2；[R3报告/可回放反例与正控/冻结SD](attachments/814/review-r3/review.md)。SDK独立5/5、compiler独立4/4；早期WIP/空包/默认编译UI文法原例已修，不复活。当前 **F814-R3-01..04(P1) OPEN**：旧VM创建再导出入口不再自动装宿主；缓存load后才注入指纹，生成保存null失去升级失效保护；无UI源码快照仍需macros→旧包dev清单及optional文法清单；旧autodown特性build成功但native永久fallback。**R3-05(P2)/06(P3) OPEN**：tt/tb原inline选择漏SDK、新增门面fmt/迁移无效feature告警。均原A合同内回归/未闭不变量，记债不批准延期B。Plan executing1/15，重开T02/T03/T13、保留T01；原树work一次修齐并回放正反控/相邻组合后提交再审。未整档/修实施/合入；阶段pass后的merge-owned冻结门/实际发布/Spec子集/ledger收据仍pending，A不归档不清树。

### Plan 814（2026-10-20，修复复审R2就绪核查，needs_fix）

受审 `edb78b2efbdcadb1994d4065b9cb341b3d71497f`，r2；[R2报告/原始check/覆盖边界](attachments/814/review-r2/review.md)。独立locked/offline SDK+兼容包check退出0，R1-01不可编译子项CLOSED；**F814-R1-01整体仍OPEN**：auto-vm/frame provider、compiler实际迁移与A候选/consumer/发行未交付，frame无效feature门导致固定0且报unexpected_cfgs。**F814-R1-02仍OPEN**：UI文法normal边和默认装配未改，基线§10.3的解释不能覆盖r2明确禁止边。Plan executing1/15保持，T-01保留；原树work修齐并提交完整候选及根因/覆盖调整后复审。未整档/修实施/合入；后续独立pass后的merge-owned冻结门/沉淀/guard仍pending。

### Plan 814（2026-10-20，独立复审R1就绪核查，needs_fix）

受审 `03d983ae9a654d06963b2ad56a04a3adb3bf8e6e`，r2；[报告/AC矩阵/冻结SD](attachments/814/review-r1/review.md)。**F814-R1-01(P1) OPEN**：当前交接明确不可编译WIP，SDK根项级联未完、compiler/runtime只有文档骨架、auto-vm未切SDK、A候选及消费者/资源验证未交付。**F814-R1-02(P1) OPEN**：SDK无条件normal依赖auto-ui-dialect并直接调用完整UI grammar，违反AC-01/08。均属合同内未完成项，不因记债降格；无需重复整套最终验收。Plan保持executing1/15，T-01保留；原树work完成T-02/T-03/T-13及定向证据并提交后申请具名阶段复审，完整最终审查还需B原任务。未修改实施或跑Cargo/整档/实机/合入；后续pass后的merge-owned冻结门与沉淀/guard仍pending。

### Plan 815（2026-10-20，M815-A独立阶段复审R4，pass；当前finding全闭）

受审 `7045e20fa71ba437bc80075f17d9aace755f5abd`，revision2、scope=M815-A/T-13。[R4阶段报告/限定复审与复用清单](attachments/815/review-r4/review.md)。F-815-R3-01独立CLOSED：正确wire直接解码，两条helper构造路径合法控制须成功，六个负控须命中value/value.t并具名规则；14项wire测试及model all-targets零warning/fmt本轮通过。唯一变更wire_tests.rs，生产代码/依赖/配置/其余测试/Spec输入及真实tool二进制与R3相同，复用已核对的其余81项定向及进程/路径/深度/资源/777/闭包证据。R1六项和R2一项保持CLOSED，无新增或延期/缩面。Plan executing5/14，T01/02/03/12/13完成；仅A阶段pass，不代表整Plan reviewed或实际发布。T14 merge-owned冻结裸t/新包协议consumer门、实际合入/精确A规范/受管ledger/祖先与来源收据仍pending，未整档/合入/归档/清树。下方R1-R3为历史，当前无开放finding。

### Plan 815（2026-10-20，M815-A独立阶段复审R3，needs_fix；旧代码finding全闭）

受审 `bc61501c58d45dde28ee2c739425dbc3c911b38c`，revision2，scope=M815-A/T-13。[R3关闭表/原例与相邻控制](attachments/815/review-r3/review.md)。上轮四项F-R1-02/04/05和F-R2-01已独立CLOSED，F-R1-01/03/06保持；精确wire120/frame122、两reader、7组路径双cwd、三位置坏payload后流继续及诊断双侧准入均通过。唯一OPEN=F-815-R3-01(P2测试缺陷)：wire_tests.rs:469/477将helper已返回的完整wire再包入request，六个负控和raw负控均在unknown request key wire处提前失败，换成合法Value也满足任意Shape拒绝断言；须修fixture构造、同路径合法控制和目标分支断言。95个现有定向测试reported pass、健康/777/闭包通过，不能将这条伪覆盖当完成；无已闭实现问题复活。executing2/14，T01/02完成保留，T03/12只待该测试修复；实现/依赖/配置/输入未变时下轮可复用R3代码/规范证据并限定复审，不重启整档。阶段冻结门/SD/ledger/实际发布来源仍pending；未合入/归档/清树。下方R1/R2为历史，当前只此测试项开放，不授权将它转债延期。

### Plan 815（2026-10-20，M815-A独立阶段复审R2，needs_fix）

受审 `faea8c9d727df1ab2b16d45fed95c0f345c48180`，revision2，scope=M815-A/T-13。[R2关闭表/原例与相邻反控/冻结候选](attachments/815/review-r2/review.md)。F-R1-01/03/06独立CLOSED（诊断payload原例与非Unicode路径具名拒绝、数值/版本/真实分数窗口、fmt/零warning）；02/04/05原例修复但完整不变量仍OPEN：缺Value.t在assets/raw/node-props均panic exit101；Windows C:相对路径input/output/front/dep四臂仍依cwd；深度120限制未含完整协议封装且两reader未接线，wire119可编码/完整信封121写拒而真实读端接受。新增F-815-R2-01(P2修复回归)：重复type-mismatch前缀被trim全部删除而误接受，编码端又成功产出自身解码拒绝的未知field。当前四项均合同内P2，不以登记批准延期/缩面。87个不同现有定向测试、fmt/all-targets健康/777 strict及闭包通过，不能覆盖反例；executing1/14，重开T-01预算部分/T-03/T-12，保留T-02和已闭证据。原树work修齐、提交新SHA后复审；merge-owned冻结门/SD/ledger/实际发布及来源收据仍pending，未整档/合入/归档/清树。下方R1为历史，当前状态以R2关闭表为准。

### Plan 815（2026-10-20，M815-A独立阶段审查R1，needs_fix）

受审 `9f27d54f013119a93ca832a2c43d83413592cb69`，revision2、scope=M815-A/T-13，非整Plan final。[完整R1/冻结规范候选/共享反例](attachments/815/review-r1/review.md)。F-815-R1-01(P2)：wire丢失TypeMismatch.field、Windows不可表示路径被lossy改写；02(P2)：嵌套未知/缺失键仍成功，codec drift被吞；03(P2)：byte256→0、f64→f32溢出→inf→报告null、NaN编码成功但解码失败，版本诊断亦截断；04(P2)：input/output相对路径依tool cwd，普通文件工程根仍ok；05(P2)：同源writer写出的64层合法标签数组仅2233字节，reader默认recursion limit拒绝，实际tool exit2；06(P3)：新增测试两条warning、12个新增Rust文件fmt不通过。均为当前合同内OPEN项，登记不授权延期/缩面。现有76定向测试、777 strict/闭包/资源登记及流错误/输出超限对照通过，不能覆盖新反例；T-01（预算部分）/03/12重开，T-02完成保留，executing1/14。原树work修齐、提交后重放再审；B原依赖/能力仍pending，不把它们再造finding。merge-owned裸t/新包协议门、Spec/ledger/实际发布与来源收据仍pending；未整档/合入/归档/清树。

### Plan 796（2026-10-19，独立最终复审R16，pass；当前finding全闭）

受审 `52aad1fd205e05e28b8e7d0345906c8d1ad19f6a`，revision1；[完整R16/冻结旧键迁移及跨进程反控/AC-SD/最终状态](attachments/796/review-r16/review.md)。F-796-R14-01 CLOSED：FnSig新增hdr-sem语义轴，独立使用R14冻结旧键/同旧artifact保留→当前Miss→新键发布/HIT无Conflict→旧页仍在→独立子进程HIT；body-only/签名编辑/fresh对照正确。R13/R12/R11及更早已闭项保持，无新增阻断/延期/缩面。121个不同定向测试、acceptance13行、selftest12控制全通过；压力165.59s、库P95 6.94ms、完整IPC P95 296ms/30样本；fmt/all-targets check通过，计划命名空间零warning。Plan reviewed8/9，T01..08完成，T09 merge-owned冻结裸t/适用tv·tt/独立sema·788影响套件、tf主检出到期判定、SD/ledger/index/归档/合入/guard清理仍pending；未整档/合入，不宣称交付完成。下方796 R15/R14及更早needs_fix条目保留为历史，当前无开放代码finding；后续代码变化不自动继承pass。
### Plan 796（2026-10-19，R15就绪核查，needs_fix；仍为R14-01）

[核查及原例重放](attachments/796/review-r15/review.md)：原树HEAD仍 `1bab7e15ec7e3494df62a86f4695290bee3caa6d`，源码/脚本/依赖/Spec输入同R14，仅三份验收报告变化，无实际修复提交。重新编译原例仍复现保留合法旧FnSig页后读回拒绝、新正确页同键Conflict；fresh正控正常。F-796-R14-01(P2)保持OPEN，无新增finding；不重复整套最终验收。Plan executing2/9保持，原树work提交版本键隔离与旧页保留/重启反控后再复审。此前已闭项不复活，merge-owned门禁/沉淀/归档guard仍pending，未实施/合入。
### Plan 796（2026-10-19，独立最终复审R14，needs_fix）

受审 `1bab7e15ec7e3494df62a86f4695290bee3caa6d`，revision1；[完整报告/旧页版本切换反例/旧例闭合](attachments/796/review-r14/review.md)。R13索引失效/顶层FnMeta版本准入及body-only两项均独立CLOSED，R12/R11原例保持。新F-796-R14-01(P2，修复回归)：FnSig页头由sig+body改为sig，但查询键版本轴沿用原值；保留上轮合法页（同原artifact）时当前读回拒绝，再发布当前正确页同键Conflict，fresh store则正常。须加受影响页语义版本的键隔离，补保留旧页/新发布/重启及body-only/签名编辑控制；不得改Decl逻辑身份、783冲突策略或以清库替代。executing2/9，保留T01/02、重开T03..07；原树work修复提交后受影响面复审。原finding已闭不重标，当前仅R14-01开放；合同内回归不以debt批准延期/缩面。未改实施/合入，merge-owned冻结门禁/规范归档/guard仍pending，120个不同定向测试/acceptance13行通过，压力313.02s、库P95 10.15ms、完整编辑IPC P95 360ms/30样本，未覆盖该版本切换反例。
### Plan 796（2026-10-19，独立最终复审R13，needs_fix）

受审 `d67901b5bf3585ccd914ffbd90f2e1f1a28a9e2d`，revision1；[完整报告/真实索引编辑及FnSig页读回反例/旧例闭合](attachments/796/review-r13/review.md)。R12方法完整准入、7项warning、矩阵v2三项均独立CLOSED。新F-796-R13-01(P2)：ModuleIndex公开生产路径仅按函数候选名构键，函数签名编辑/新增record后仍HIT旧decl_versions/record_names，再正式发布Conflict，fresh store正确；实际发布字段未全部入键/版本/准入。R13-02(P2)：顶层FnMeta当前key/页头携真实旧签名decl.content仍HIT；签名不变仅body修改又在同key误拒绝（target_content错误含body）。D22其余页“全量等价”复核遗漏，非R12方法修复回归；须补各页payload→key/版本→准入/依赖及正反控映射。保留T01/02，重开T03..07，executing2/9；原树work修复提交后受影响面复审。旧已闭证据保持，当前开放仅R13两项；均合同内缺口，不以debt批准延期/缩面。未改实施/合入；merge-owned冻结门禁/规范归档/guard仍pending，118个不同定向测试/acceptance13行通过，压力337.37s、库P95 7.30ms、完整编辑IPC P95 297ms/30样本，不能覆盖当前新例。
### Plan 796（2026-10-19，独立最终复审R12，needs_fix）

受审 `bb10c99235367d79efbf20f4a2998528055f8537`，revision1；[完整报告/新准入矩阵/警告与schema审计/旧例闭合](attachments/796/review-r12/review.md)。R11方法身份碰撞已独立CLOSED。新F-796-R12-01(P2)：方法ref读侧只验kind/record短名，当前key/shape/group下foreign包、foreign模块、未声明方法和真实旧签名版本四模式仍HIT，错record owner则拒绝；须核验完整包/模块/owner/名字/当前签名版本。R12-02(P3)：计划新增缓存测试两文件7项未用/不可达warning（此前漏检），另依赖shim-metadata旧1警告不计。R12-03(P3)：当前CATEGORY_MATRIX的页载体schema仍v1，实际codec/键已v2，须同步并补一致性控制。117个不同定向测试/acceptance13行/selftest12控制通过，压力225.24s、库P95 7.04ms、完整编辑IPC P95 260ms/30样本，不能覆盖新反例。executing2/9，保留T01/T03，重开T02矩阵、T04及依赖T05..07；原树work修复提交后受影响面复审。旧R11/R10闭合保持，当前仅R12三项开放；合同内缺口不以debt批准延期/缩面。未改实施/合入，merge-owned冻结门禁/规范归档/guard仍pending。
### Plan 796（2026-10-19，独立最终复审R11，needs_fix）

受审 `074464f51f587058d5b3124e5d642ec441a912ae`，revision1；[完整报告/新方法owner反例/旧例闭合/AC-SD](attachments/796/review-r11/review.md)。R10完整窗口及raw准入两项均CLOSED；113项定向测试、acceptance13行与selftest12控制通过，库P95 7.39ms、完整编辑IPC P95 319ms/30样本。新增F-796-R11-01(P2)：发布方法FnMeta的DeclRef只含裸方法名，真实A.get/B.get完整ref相等，logical又与同模块顶层get相等。原合同名义身份覆盖遗漏，此前复审漏检，非计时修复回归；须保留方法owner路径并核对canonical/key/content/producer版本，补同名方法/顶层、重启/顺序、签名与body-only控制。Plan executing2/9，T03/04及依赖T05..07重开；保留R10通过证据按修复影响复用。此为当前合同内阻断，不以debt批准延期/缩面；原树work修复提交后复审。旧796条目为历史，当前开放仅R11-01。未改实施/合入，merge-owned冻结门禁/规范归档/guard仍pending。
### Plan 811（2026-10-19，独立复审R7，needs_fix）

受审 `04f7446fdc1d3aed9c44dba6efcc9f661ea6a31d`，revision1；[完整R7/44项绿与原负控调度反例](attachments/811/review-r7/review.md)。F811-R2-02旧正控造载余量CLOSED：有界补入、原门槛及从满态回收保留，独立44/44、正控3/3、test cfg零warning、fmt通过。当前仅新F811-R7-01(P2，测试修复回归)：新负控8项不能保证8槽未满，resize尚未取首项时可全入通道；仅在自有原单测子进程内延迟media-resize调度8s并恢复，任务正常Ready后在peak_backlog8<8错误断言红，exit101，已恢复并回收。不指控生产新故障；生产前缀/依赖/config等价，R6真实消费者与旧生命周期证据明确复用。须将负控预算降至严格小于容量（如7）或先受控确证首项已取走，不改已通过正控/生产实现。Plan executing5/11，保留T02..T06、重开T01/T07/T08；原树提交后受影响复审。最终pass后冻结裸t+tv/并集发行/知识归档guard仍pending；未整档/实施/合入，合同/revision不变。下方R6及更早为历史。

### Plan 811（2026-10-19，独立复审R6，needs_fix）

受审 `2ffb87755e482fb39f01123d28e3f82fa3e373c1`，revision1；[完整R6/初次红与三次单例绿/旧例闭合](attachments/811/review-r6/review.md)。F811-R4-01占用残留/下溢、F811-R5-01新增warning已CLOSED：原在途三例均backlog0/worker0/registry终态，core test cfg零warning；旧重复关闭/事件/准入/scan/Weak保持。当前仅F811-R2-02(P2)满通道fixture未闭：核心初跑42/43，唯一红peak_running=8，后续单例3/3绿；12次submit尝试只要求accepted≥8，入口容量8的合法调度不能保证所需running≥9/真实8槽满，须有界受控造载与明确前提诊断，不以重跑/降低阈值代替。初跑与本轮其他定向编译/小型探针有重叠，未机器独占；无证据认定生产shutdown失败。plan811 7/7、Man3/3、真实HTTP13/13、七窗口、777 strict/format通过。Plan executing5/11，保留T02..T06、重开T01/T07/T08；原树work仅修oracle后提交复审，不重开已闭实施。merge-owned冻结裸t+tv/并集发行/规范归档guard仍pending；未整档/实施/合入，未变合同或批准缩面。下方R5及更早为历史。

### Plan 811（2026-10-19，独立复审R5，needs_fix）

受审 `53f1111a2923a2bcca0096f973eb714a94147a06`，revision1；[完整R5/生产在途关闭反例/旧例闭合](attachments/811/review-r5/review.md)。R4-02重复shutdown完成等待、R3-02同步/async无timer与loaded回调换图已独立CLOSED，原身份/准入/scan/Weak例保持。F811-R4-01(P2)仅空闲下溢旧例闭：真实解码在途shutdown三次均backlog=1、workers=0、pending=0、registry已关；Stop后已接受Work未结算，预留量含阻塞send不能当8槽实际占用oracle。新F811-R5-01(P3)：新增测试unused Ordering导入；核心42/42但1条新增warning。plan811 7/7、Man3/3、真实HTTP13/13、七窗口、777 strict/format通过；work六收据当前SHA匹配，HTTP现存exe变hash已新跑重绑。Plan executing4/11，保留T02/04/05/06，重开T01/03/07/08；原树work修仪表/满通道oracle及warning后提交复审，不重开已闭事件。merge-owned冻结裸t+tv/并集发行/规范归档guard仍pending；本轮未整档/实施/合入，不批准延期或缩面。下方R4及更早为历史。

### Plan 811（2026-10-19，独立复审R4，needs_fix）

受审 `27d3387af988fd7f88b3cc392e043fb98bb3026e`，revision1；[完整R4/原例闭合/核心与七生产窗口反控](attachments/811/review-r4/review.md)。R3-01同URI多handler/换handler已闭，同步无timer与R2准入竞态/scan/Weak原例过；core40/40串行、两文件格式过。F811-R4-01(P2)：新resize_backlog在空闲shutdown后下溢panic，send后增/recv先增且Stop只扣的仪表不准确；R4-02(P2)：新swap门让二次shutdown0ms返回而registry未关闭，新ticket/状态转换仍受理。R3-02仍OPEN：async with-task无timer挂载Ready后loaded0，loaded回调换到Ready B后B0。SD05已在拟议delta保留809最新canonical；work原五JSON仍记4a，与“全绑27”自述不符需等价说明。Plan executing3/11，原树work修计数/完成状态/双入口及回调后调度，提交复审；不批准延期/缩面。未改实施或合入，merge-owned冻结t/tv/最终并集/知识归档guard仍pending。

### Plan 811（2026-10-19，独立复审R3，needs_fix）

受审 `4a1d8fcf3a72fcb6a524b642669ff0340dabcf5d`，revision1；[完整R3/生产Iced窗口/旧例闭合/准确helper反控](attachments/811/review-r3/review.md)。R2-01关闭竞态CLOSED，原顺序/scan/Weak正控过；core38/38、两修改文件格式过。F811-R3-01(P2)：新typed通知只按src去重，真实同URI不同handler loaded A0/B1、error A1/B0，换handler后B0；R3-02(P2)：新merged无独立媒体唤醒，无应用timer挂载Ready图片2s后loaded0，带timer不同URI正控A1/B1。R2-02仍OPEN：准确当前helper100ms及时红但线程/bytes仍活，running≥9仅可推至少6等待，不构成8槽满证明。新事件路径存在但完整合同未闭；VM/Vue/HTTP work收据commit仍33fc、merged4a，不能整体冒记本轮实跑。Plan executing3/11，原树work补身份/无timer/owner回收及准确阶段矩阵并提交复审；不批准延期/缩面。未改实施、整档或合入，merge-owned冻结t/tv/最终并集/知识归档guard仍pending。

### Plan 811（2026-10-19，独立复审R2，needs_fix）

受审 `33fc23208fb6e7b22f4b57b7101efaa553b4c8f1`，revision1；[完整R2/原例闭合/新交错/截止反控/收据核对](attachments/811/review-r2/review.md)。R1顺序关闭原例、三次扫描Drop后代次静止与格式项已通过；core34/34、十文件格式绿。F811-R2-01(P2)：open通过关闭检查后受控暂停，shutdown完成后恢复仍插入有效session、snapshot有效且close=true；R2-02(P2)：新scoped-thread截止超时panic仍join，100ms反控1500ms后才返回，实际满resize/在途oracle仍未建立。F811-R1-03仍OPEN：merged收据明确排除loaded/error且实际一直loading，静止期绑定等合同内缺口仍移交R04。四形态绿数不等于完整AC04；原收据/脚本已冻结，不冒记本轮UI/792实跑。Plan executing3/11，保留T02/04/05、重开T01/03/06/07/08；第二次final未过，下次work须先补诊断与覆盖/设计调整表，原树修复提交后复审。不批准延期/缩面，未改实施或合入；merge-owned冻结t/tv、最终并集/知识归档guard仍pending。

### Plan 811（2026-10-19，独立复审R1，就绪与生命周期核查，needs_fix）

受审 `0f2ab56a991e5c1ca7ac599ba2ca0bd68bf4f488`，revision1；[完整R1/反例/AC-SD映射](attachments/811/review-r1/review.md)。F811-R1-01(P1)：scan/open丢弃线程句柄，shutdown/drop只join三个解码/缩放线程，三次扫描在Drop后仍继续变更registry；R1-02(P2)：关闭后新票据仍能进入Ready、会话仍准入；R1-03(P2)：必需V05真实三形态/渲染后事件及生成媒体HTTP/流输出未完成，却移交R04；R1-04(P3)：六个新增/门面文件scoped格式红。core30/30过，旧票据关闭拒绝/普通Drop释放像素正控过，不能覆盖新例；已有792 uiminimal25项收据已保存，不冒称本轮实跑或媒体事件验收。均为合同内未闭，不批准延期/缩面。Plan executing3/11，保留T02/04/05、重开T01/03/06/07/08；原树work修复、补受控满resize/scan/open/实际消费者oracle与SD交接，提交后复审。未改实施、整档、合入；merge-owned冻结t/tv、最终并集/规范归档guard仍pending。

### Plan 796（2026-10-19，独立最终复审R10，needs_fix）

受审 `a0945653204cbd31622beebd68a61962cf8f2342`，revision1；[报告/旧例闭合/时间边界与raw变异反控制](attachments/796/review-r10/review.md)。R9返回record与长目标名页预算两项已关闭，49签名/7字段独立组合通过，T03/T04验收关闭。F-796-R10-01(P2)：新session计时在base64/JSON/hash之后开始、父侧准入之前结束，不能证明完整编辑端到端门；冷查询可单列，但不能扣当前编辑请求工作。R10-02(P2)：V07对缺失/null/0/负edit时间都PASS，实际1001ms反控FAIL；真实writer正值断言不替代独立raw准入。112项定向测试通过，压力237.30s、库P95 14.49ms/窄edit397ms/混cold总样本2055.39ms；不据混合total断言编辑必超1s。Plan executing4/9，保留T01..04、重开T05..07；原树补完整计时与raw合法性控制提交后复审。均合同内验收覆盖缺口，不批准延期/阈值缩减；merge-owned冻结门禁/规范/归档/guard仍pending，未改实施或合入。

### Plan 808（2026-10-19，独立最终复审R5，pass；旧findings全部关闭）

受审 `b561796b5750bd2799f835c36235de7efd36d7de`，revision1；[完整报告/闭合证据/AC/SD](attachments/808/review-r5/review.md)。R4-01复活路由、R4-02无淘汰旧值、R4-03三条warning、R4-04与807规范调和均CLOSED；R1/R2/R3原反例持续通过，无新增finding。历史下方808 needs_fix条目保留为原轮记录，不代表当前开放债。当前独立真实DLL24/24、core7/7、UI41/41、生成3/3、仅core fresh/locked4/4、完整792交付25/25（fresh182s/relocated170s及负控）、类型/格式/strict均过；包装源码字节与冻结源一致，起止输入稳定。Plan reviewed8/10，T01..08完成，T09/10 merge-owned pending：冻结合流t/tv、最终组合777/受影响792、Spec/ledger/index/归档/资源/guard清理。未合入，不宣称交付完成或R03整包结束。

### Plan 796（2026-10-19，独立最终复审R9，needs_fix）

受审 `f78491fbe47747264d414bfef23299c9a63a5a5a`，revision1；[完整报告/闭合与覆盖/独立反例](attachments/796/review-r9/review.md)。F-796-R9-01(P2)：方法返回record A改B，fn_sig_canonical仅编码r，热store仍record:A、新store为record:B。R9-02(P2)：前置页预算漏实际manifest目标函数名，600001字符名（source约600KB）零拒绝后codec页超限；未证实该例内存超8MiB，不沿用旧P1定性。原长let内存/页例与int/bool方法例已闭；三层/SCC/GC/CT/来源等继续正确，读回控制未越8MiB。完整定向实测/原始日志见报告。均合同内剩余字段覆盖缺口，不批准延期/缩面；executing2/9，重开T03..07，原树修复并补签名/最终页manifest逐字段映射与反控后复审。merge-owned冻结门禁/规范/归档/guard仍pending，未改实施/合入。

### Plan 796（2026-10-19，独立最终复审R8，needs_fix）

受审 `9b3ddec45701777094f3c3db63a5af45b4b85852`，revision1；[报告/AC-SD/原例与组合反例](attachments/796/review-r8/review.md)。F-796-R8-01(P1)：2000长名let查询新增Rust活堆9,263,561bytes、账本5,570,932零拒绝，超8MiB后才codec错误；原20k/30k短名前置拒绝已闭，预算完整不变式仍open。R8-02(P2)：已发布record方法签名不入record_canonical/KeyEnv，int→bool后旧store返回I32、新store返回Bool、有效版本却相同。原三层字段闭包/SCC与fmt/CloseHandle健康项已闭。统一106个不同定向测试通过，压力216.07s、真实1MiB IPC30样本P95 617.09ms；绿测不覆盖当前反例。均合同内缺口，不批准延期/缩面；Plan executing2/9，重开T03..07，原树修复提交并补全部发布facts/真实分配生命周期覆盖表后复审。merge-owned冻结门禁/Spec/ledger/归档/guard全部pending，未改实施/合入。

### Plan 808（2026-10-19，独立最终复审R4，needs_fix）

受审 `9f02a18dc8364cce12e1b62c84a670eb7d679bea`，revision1；[报告/AC/SD/实际反例与控制](attachments/808/review-r4/review.md)。F808-R4-01 P1：采样0后同VM重新安装A并真实spawn83×27，旧死项仍被按Arc移除，复活重加前owner=false/viewport0×0、VM free后A_live=1；移除前同VM与另一VM正控正常。F808-R4-02 P2：新进程retired FIFO限4096，无授权改变冻结旧值；一条真实94×34会话在第4096个受控其他缓存条目后global=None/未预读VM0×0，early/原service仍94×34。F808-R4-03 P3：修复测试:1702/:1754/:1798三条unused_mut。F808-R4-04 P2：当前canonical807已迁diff四入口，SD-03/残边表仍拟写未迁（并发输入更新，非终端运行回归）。均需收口，不批准延期/缩面。R3/R2/R1原反例全过；core7/真实DLL22/UI41/生成3/fresh独立4、类型/格式/strict均过仍不足。Plan executing1/10，保留T04，重开T01/02/03/05/06/07；新core retired契约/边界必须重核，原lease/OS释放正控保留。原树work更新诊断修复提交后再审；merge-owned t/tv、最终组合/792及知识归档/guard仍pending，未改实施/合入。

### Plan 809（2026-10-19，独立最终复审R10，pass，merge-owned pending）

受审390d02acc40b2141293730be7eee2b2f95113ec1，revision1；[R10完整报告/全部finding闭合/最终规范增量](attachments/809/review-r10.md)。最后F809-R2-06 CLOSED：正式driver24/24含fresh锁解析/真实构建、A→B无target重定位locked、负控及dev保持；24相对25仅少可选CLI编译记录。本轮A/B清除开发覆盖后离线locked重放均exit0，4654源文件/12项pin/相同独立锁/14本地metadata路径/资源正负控及main.rs身份独立核对通过。producer绑定当前clean SHA及根锁。R1..R9已登记finding全部CLOSED、无新阻断，旧红轮条目仅保留历史。reviewed9/11；AC01..05 pass，AC06及T10/11 pending。最终SD在Plan/review附件校准真实函数名/sidecar归属/trait兼容等事实，未改实现或发布canonical/ledger。merge须冻结并集跑裸t+必要包/实际触面档、最终777/792正式并集（主检出后续闭包已扩展，不能套旧收据）、规范/ledger/归档/接口SHA/guard清理及批量到期判定。本轮未整档、合入、归档或宣称交付。

### Plan 809（2026-10-19，独立复审R9，needs_fix）

受审 `390d02acc40b2141293730be7eee2b2f95113ec1`，revision1；[R9报告/普通环境原例及产物收据](attachments/809/review-r9.md)。F809-R8-01已CLOSED：INITIAL_CL_IN_PATH=False，原红例单独新进程1/1过，另一新进程原8项+产物控制9/9，Ninja真编译链接并运行main.exe exit0；无外层vcvars准备。生产源码/依赖/锁/测试档配置未变，限定复用此前规则/请求证据，fmt过，无新增代码finding。**唯一剩余F809-R2-06**：正式独立fresh构建、不带target重定位locked及受影响负控收据，最新work仍承认待执行；9项内容门不能替代。executing6/11，T07/08正式验收/证据收口仍待work，当前不具备最终pass；未整档/正式driver/改实现/合入，792原归档保持，merge-owned冻结门/最终并集/知识归档guard仍pending，不批准延期。

### Plan 809（2026-10-19，独立复审R8，needs_fix）

受审 `2568f92d21468294c21b95089d20bde93ac3c0dc`，revision1；[R8完整报告/红轮-环境正控/实际产物收据](attachments/809/review-r8.md)。原R2-04真实Ninja成功产物已CLOSED：完整MSVC环境下Pac/NinjaBuilder真编译链接、9728字节main.exe实际exit0，原8测试+独立产物控制9/9。新F809-R8-01(P2，测试自举回归)：helper敏感匹配PATH=漏掉实际Path=，SDK三键仍使len>=2/空PathBuf误判可用；普通环境原Ninja用例及产物控制均找不到cl而红（7/9），同一binary父侧大小写无关导入vcvars则9/9。需修键匹配与工具准入，非生产Ninja算法缺陷。R2-06正式独立交付fresh/重定位locked/受影响负控仍未补、用户已澄清待执行；9项内容门不可替代。T06效果验收完成，executing6/11，T07/08待work修新helper并补正式收据；无整档/正式driver/实现修改/合入，merge-owned冻结门/最终并集/知识归档guard仍pending，不批准延期。

### Plan 809（2026-10-19，独立复审R7，needs_fix）

受审 `dca409c94000011016be0fd8c5b5ae9a1baa7ff1`，revision1；[R7报告/内容门与真实交付门范围核对](attachments/809/review-r7.md)。R6-01 unused_mut已关闭，唯一代码差异删除mut、逐字等价/输入哈希及fmt通过；无新代码finding，R6原生产不变量限定复用。R2-04真实Ninja成功仍pending；R2-06仍partial/open：新增t06收据9/9是delivery内容单测，end_to_end走legacy入口、未跑Cargo，不能替代原合同正式CLI fresh build/重定位locked及对应负控；权威Spec和R2已明确两门分开，不是新要求。work“唯一余项Ninja”未授信，实际仍两项，须补绑定实际收据并校准handoff。executing5/11、T06/07/08待work；无本轮Cargo测试/整档/正式发行或实现修改/合入，未批准延期；792原归档保持，merge-owned冻结门/最终并集/知识归档guard仍pending。

### Plan 809（2026-10-19，独立复审R6，needs_fix）

受审 `23e94eb74666479789345c5c1b81f8ec6545824b`，revision1；[R6报告/闭合矩阵/原输入与收据核对](attachments/809/review-r6.md)。F809-R4-02/R5 sidecar完整不变量已CLOSED：对象原例旧新均复制文件、属性Node同名/异名head均保留模块+依赖；节点优先与缺源失败传播正负控一致。R2-04真实Ninja成功、R2-06受影响独立交付收据仍OPEN，本轮管理8/8打印成功pending，最新work仍记两项未补，未定位新证据/充分复用依据（不等同断言从未运行，792保持归档）。新F809-R6-01(P3)：rust_ui.rs:3289移除extend后遗留mut，普通库新增unused_mut，须按AC05清理。生成16/管理8/两文件fmt及原生产例+组合控制过；core46/model38/C输入编译按哈希/差异核对限定复用R5，不冒称本轮实跑。SD-02三形态行为冲突已闭，但整体仍needs_fix，executing5/11、T06/07/08待work补告警/两实际验收收据与交接后再审。未整档/正式发行/改实现/合入；merge-owned冻结门/最终并集/知识归档guard仍pending，登记不批准延期。

### Plan 809（2026-10-19，独立复审R5，needs_fix）

受审 `0fba0b604bd81076b8404ffbb9161432acfc0fe3`，revision1；[R5报告/原例/支持域对照/原始日志](attachments/809/review-r5.md)。R4-01编译及Block、R4-03非法C输入、R3-03本工程gen覆盖接线/R3-04死helper告警已闭。**F809-R4-02(P2)仍OPEN**：未改动R4对象输入旧生成有extra.rs、新没有；属性Node同名head正控保留模块/依赖，异名head原core识别但请求生成全漏。根因是Obj属性包临时root后又挂子节点、Node属性改按head选，未还原到core实际读取的根层；新分支仍缺真实产物断言。SD-02已改但“三形态消费”仍不实；R2-04真实Ninja成功及R2-06受影响独立交付收据仍承认pending，不批准延期。core46/model38/管理8（Ninja成功pending）/生成15及五文件fmt过；T03核心修复验证完成，executing5/11，T06/07/08继续work，原树补原例/属性组合产物oracle、根因及准确SD/绑定证据后再审。未整档/正式792/实施修改/合入；792本身已归档，不重开。merge-owned冻结门/并集/知识归档guard仍pending。

### Plan 809（2026-10-19，独立复审R4，needs_fix）

受审 `6a84a7e28f5579b7c188b54b5ca86a9ae295f3a9`，revision1；[R4完整报告/闭合矩阵/原输入与日志](attachments/809/review-r4.md)。F809-R4-01(P2)：core sidecar移除AutoStr导入，必需lib-test三处E0433，原R3-02 Block仍1模块变0；R4-02(P2)：原支持的Obj sidecar在request路径只还原raw_nodes，真实生成旧extra.rs存在、新静默丢失；R4-03(P2)：新Ninja C fixture字符串内实际LF，cl原输入exit2、转义正控exit0。节点来源反转/custom-front已闭，Ninja身份三态等旧例保持；R3-03有效后端gen入口、R3-04新unused、R2-04真实Ninja成功产物、R2-06准确SD/809受影响独立交付绑定证据继续开放。管理8/8（真Cargo/Vue、Ninja明确pending）、生成15/15、七文件fmt过，不抵消core编译红。Plan792已归档8/8、原正式driver25/25，本轮不重开；未定位新收据不等同断言未执行。登记不批准延期；executing4/11，原树work修复提交并校准oracle/SD/闭合表后再审。未改实现/全档/合入，merge-owned冻结门/并集/规范归档guard仍pending。

### Plan 808（2026-10-19，独立最终复审R3，needs_fix）

受审 `69337f5416e5c54fa12850274cab572b81e2b7ea`，revision1；[完整报告/AC/SD/受控组合反例](attachments/808/review-r3/review.md)。F808-R3-01 P1：剪枝mem::take清空列表，锁外live_count期间真实VM无法解析活owner，viewport80×24变0×0且free后A_live=1；恢复列表也未补做free，现有并发测试只要求至少一次查询成功，漏掉失败窗口。F808-R3-02 P2：per-VM retired只复制释放者/提前读取者，跨VM及直接core free的其他已绑定消费者在后续未知柄free清理后从91×31/92×32变0×0；提前读取正控保留值。均为原合同内缺口，不批准延期。R1旧例、R2四路重入8/8和同VM缓存原例闭合、R2新增warnings已清；core6/真实DLL20/UI41/生成3/fresh独立4、双包/no-ui check、fmt/strict均绿仍不足。Plan executing3/10，保留T02/03/04，重开T01/05/06/07；原树work更新并发调用窗口/共享消费者漏检诊断及oracle，修复提交后再审。merge-owned冻结t/tv、最终组合777/受影响792、规范归档/guard仍pending，未改实施/合入。

### Plan 809（2026-10-19，独立复审R3：R2闭合核查，needs_fix）

受审 `ef6f05cf439389d92ccbd9f1ca5ae4206abac962`，revision1；[完整闭合矩阵/原始反例](attachments/809/review-r3.md)。R2-01 P1身份矩阵CLOSED；Ark run/Vue dep二读/front/中文标题/节点原例、PATHEXT真实执行、786围栏原红均闭。完整不变量未全：F809-R3-01(P2) sidecarhelper未接线，request-only不复制、disk-only却复制，both正控正常；R3-02(P2) 迁入sidecar解析漏旧Value::Block，1模块变0；R3-03(P2) 实际源清单忽略custom/front，gen/成员run上下文仍默认；R3-04(P2) 原root_dir及新增死helper告警。R2-04完整三Builder矩阵仍部分，R2-06 SD/正式792收据自认未完，均不批准延期。core46/model38、管理8（真Cargo/Vue）、生成12+新增parity1及19文件fmt通过；未全档/正式发行全集或修改实现。T05复验完成，executing4/11，T03/06..08继续work；更新闭合表区分原例/完整不变量并提交后再审。最终review pass后的merge-owned冻结门、并集/规范归档guard清理仍pending。
### Plan 796（2026-10-19，独立最终复审 R7，needs_fix）

受审 `2e9955635814a6680ffc531d99aa5339629cb50c`，revision1；[完整报告/AC-SD/旧例闭合/独立反例](attachments/796/review-r7/review.md)。F-796-R7-01(P1)：A→B→C仅C编辑，A复用旧required闭包，单root A的GC后A Hit/当前B Miss；形成SCC后仍先读旧singleton。R7-02(P1)：20k局部声明真实查询新增Rust活堆峰值13.20MB、账本仅2.56MB且成功发布，30k达18.58MB、账本3.84MB零拒绝，最后codec超页；meter接线不能证明8/16MiB实际受管。R7-03(P3)：新建reflect/codec fmt仍红，CloseHandle新增声明冲突警告。均原合同内未闭，不批准延期/缩面。统一acceptance100个不同定向测试通过，压力214.08s完成，真实1MiB IPC30样本P95 665.44ms；R6 containment/stale/parse/必需测试身份原例已闭。Plan executing2/9、重开T03..07；下轮work须补有效依赖artifact/SCC与实际分配存活窗设计及组合反控，再提交复审。merge-owned冻结全档/规范沉淀/归档/guard仍pending；未改实施/合入。

### Plan 809（2026-10-18，独立最终复审R2，needs_fix）

受审 `3b733aa5d667f3fb14a0a2b87855de215797fde6`，revision1；[完整报告/闭合矩阵/原始生产反例](attachments/809/review-r2.md)。R2-01(P1)：Ninja按rename回查顶层对象覆盖先访问依赖副本，旧发override.c新发base.c；R2-02(P2)：Ark run不消费req、Jet/Ark build遗留、Vue主工程pac.at二读；R2-03(P2)：请求丢节点/sidecar/app(front)/调用上下文，双front与仅中文标题旧新输出不同；R2-04(P2)：npm.exe探测让可用工具验证提前return算绿，V05完整矩阵未闭；R2-05(P2)：786 source围栏1红与新增warning；R2-06(P2)：SD零遗留/无丢失失实，fresh/locked/792正式证据未全。均合同内OPEN，不批准延期/缩面。core45/model38/consumer各3/777严格/38文件fmt通过；管理7绿含Vue早退，独立真Vue成功及exit3控制通过；generation11绿1红（运行护栏过）。原R1四项仅部分闭合，实质修复仍有身份回归。executing3/11，重开T03/05..08；第二次final未过，下轮work须根因与完整不变量/oracle调整表后再审。无实现修改/全档/合入；merge-owned冻结门、最终并集/规范归档guard pending。
### Plan 808（2026-10-18，独立最终复审 R2，needs_fix）

受审 `69961e0465a65e1e3fec8607194fede9db739f28`，revision1；[完整报告/AC/SD/独立反例](attachments/808/review-r2/review.md)。F808-R2-01 P1：owner 查询/剪枝/槽替换在锁内调用 provider 或析构，四个可重入路径 3 秒不完成、四个直接正控 exit0；F808-R2-02 P2：实际 DLL + 真实 VM shim，free→replace 和 replace→free 后旧 viewport 从80×24/90×30变0×0，原service缓存仍在，违反已冻结旧值规则；F808-R2-03 P3：修复测试 :1005/:1006 新增 unused_mut 两条。均为合同内缺口，登记不批准延期。R1-01..04 原例独立重放已闭，R1-05原位置闭但health不闭；core6/plan808真实13/UI41/生成3/fresh独立4、双包/no-ui check、fmt/strict均绿仍不足以覆盖新反例。Plan executing3/10，保留T02/03/04、重开T01/05/06/07；第二次完整final未过，原树work须根因/覆盖或设计调整表后再送审。merge-owned冻结t/tv、最终组合777/受影响792、知识归档/guard仍pending，未改实施或合入。

### Plan 809（2026-10-18，独立最终复审R1就绪核查，needs_fix）

受审 `aa1d40e1d90b313b7dd6ba57b79123f5278ed90f`，revision1；[完整报告/AC映射/基线](attachments/809/review-r1.md)。F809-R1-01(P2)：真实三Builder受控工具driver/失败验收未实施，Ninja内存断言接受空输出；F809-R1-02(P2)：run等实际生成仍绕回旧读取器，R04延期无批准；F809-R1-03(P2)：Ninja依赖先建/rename去重与下载合并等纯规划规则仍在旧adapter；F809-R1-04(P2)：work-owned 777/792清单/独立消费证据与最终SD/接口交接未收口。均OPEN，登记不批准延期或缩面。按readiness规则退回executing4/11，重开T05/06/07，T08待完成；未运行Rust测试/完整终审，不授信实施绿数。原树work补齐提交后再审；最终pass后的merge-owned冻结裸t及触面档/并集验收/规范归档guard清理仍pending，未改实现或合入。
### Plan 796（2026-10-18，独立最终复审R6，needs_fix）

受审`97c6b95385b7654e990f4e58cb6c19e3a3dd1a96`；[R6报告/闭合矩阵/重放与诊断要求](attachments/796/review-r6/review.md)。R5范围和CT准入已闭，R4调用/来源/事实归属旧例关闭。R6-01..09：组/外部依赖版本漏失效(P1)、复用页漏project保活GC皆丢(P1)、子孙管道使60s期限61.579s仍PASS(P1)、未变报告STALE(P2)、真实预算未接线(P1)、IPC硬门非1MiB局部编辑(P1)、parse语言负例误归infra(P2)、跳过必需CT测试仍PASS(P2)、新增fmt失败(P3)。173项定向执行通过；V06运行400.814s未完成由复审停止自有进程，driver exit1，不计通过也不冒称断言失败。均为合同内未闭/修复回归，不批准延期；executing2/9重开T03..07。第二次完整final失败，下一work交接须根因与不变式覆盖/设计调整表。报告文件入场已脏且测试重写，三份冻结证据保留，Rust头未漂移。merge-owned全档/规范/归档/guard仍pending，未改实现或合入。

### Plan 796（2026-10-18，R5修复交接就绪复核，needs_fix）

受审 `acfad142ec5b9deb3046d4bacf2f0c21d06f0c53`；[R5报告/基线/交接缺口](attachments/796/review-r5/review.md)。本轮有实质修复，但F-796-R4-06自认部分仍未修却列13全闭，CT嵌套Unknown/结果准入仍OPEN；F07仅DAG保活，合法间接递归组发布被未批准列future，完整不变式未闭；F13闭合/规范声明仍矛盾。新增F-796-R5-01(P2)：81文件修复diff带入auto-cache/auto-atom/a2r-std/auto-bindgen/auto命令及无关示例等范围外排版/重排，须精确收窄或给必需映射，不据此断言功能回归。返回executing2/9，T03..07重开及依赖证据待验；未运行Rust测试或完整最终验收，其他R4修复尚未独立授信。均不批准延期，merge-owned门禁/规范沉淀/归档/guard仍pending，未改实现或合入。

### Plan 808（2026-10-18，独立最终复审 R1，needs_fix）

受审 `c346f107790f86b7d1d045331243b3ad7f6e2c7a`，revision1；[完整报告/AC/SD/可重放反例](attachments/808/review-r1/review.md)。F808-R1-01 P1：双活 service 都从句柄1起，provider切换后真实VM free旧柄误释放新服务；F808-R1-02 P1：两VmBridge组件构造漏terminal adapter，独立入口输入泵0/队列残1；F808-R1-03 P1：并发free同柄两次进入DLL，安全Send+Sync服务缺FFI生命周期保护；F808-R1-04 P1：独立service无Drop释放，实际DLL child在owner丢弃后仍活（显式free正控退出，探针仅回收自建PID）；F808-R1-05 P3：新增测试unused import/unused mut两警告。均为合同内开放项，登记不批准延期；原共享service不要求VM drop杀会话。现有core4/plan80810/UI41/生成3/consumer4/fresh独立4绿不覆盖反例；背压MiB语义核对旧完整函数一致，不列缺陷。Plan executing1/10，T01/02/03/05/06/07重开、T04保留；原树work修复提交后复审，merge-owned t/tv、最终组合/792及规范归档清理pending，未改实施或合入。

### Plan 796（2026-10-18，独立最终复审 R4，needs_fix）

受审 `cf736ee08922ea717278bbda41930607e08e58a4`；[完整报告/AC/SD/重放证据](attachments/796/review-r4/review.md)。D-788解除、原接线/文件缺失旧例关闭；首轮完整验收发现 F-796-R4-01..13：调用实参数量漏检(P1)、真实语言错误假绿(P1)、响应后deadline/回收与资源缺口(P1)、worker退出/版本/过期身份未验(P1)、旧source spans命中(P1)、CT嵌套Unknown/模型结果准入(P2)、record必要页图缺失并被GC回收(P1)、预算账本未接真路径(P1)、缓存事实归属漏验(P1)、实际adapter/IPC周转硬门证据缺失(P1)、零测试选择假绿(P2)、新增fmt/warnings(P3)、SD合同不一致(P2)。208项定向测试绿+1既有ignored不覆盖独立反例；均为原合同内开放项，登记不批准延期。Plan回executing 2/9，T03..07重开，工作原树修复后复审；merge-owned全档/规范沉淀/归档/guard仍pending，未改实现/合入。

### Plan 788（2026-10-17，独立最终复审 R10 —— pass，merge-owned pending）

审面 `0732d135295043b5adecbe145b534e78a6ab430c`，**reviewed 9/10**。[完整R10与闭合汇总](attachments/788/review-r10.md)、[实际入口反控](attachments/788/review-r10-r9-replay.log.txt)、[真实选择→执行正控](attachments/788/review-r10-live-tier.log.txt)。R7-01/R9完整ID残留已闭合：wrong-binary/wrong-module同名拒绝、精确命中过、短名兼容显式、root档位不回退。39selftest通过，真实2项/筛选1项小范围端到端通过。当前无Plan内未处理阻断finding；下方R1～R9条目为历史审查记录，不能读作当前未闭合状态。

Rust/锁/配置/工具/raw未变，绑定复用R8性能528/642/4ms与此前限定验收证据；历史红轮保留，不改记pass。仅code/acceptance/Spec审查通过：裸t、触面tv/tt及相关独立完整套件/closeout仍merge-owned pending，门禁失败须归因、改代码须受影响复审。未发布Specs/ledger，未合入/归档/清树，T-10待merge完成。

### Plan 806（2026-10-17，final review R1 就绪核查，blocked）

R4（2026-10-18）：**pass，reviewed 7/8**，受审 `50644ad43c89f8ada86214a5f4ac2a7998b8b494`，R1～R3 finding全部CLOSED、无新增阻断。[完整R4](attachments/806/review-r4.md)。probe成功/失败双路径合同与旧msg一致，推进/非推进失败及重复调用负控已收编，UI导入测试门控闭合；诊断调整表已独立核验。18语法三方（当前/旧臂/无UI）输出一致，light10/driver48/计划18/定向45/生成4、格式/check/轻闭包/777通过；新SHA正式792完整复验25/25（fresh127s/重定位locked116s）。

交付首轮V02一次早退保留红轮（原stderr缺失，不臆造根因）；原B原锁复放136s成功，另一次完整诊断复验25/25。两fresh锁仅redox_syscall0.9.5→0.9.4，未虚称全部外部依赖相同，完整锁和差异均在R4附件。无UI libtest仍有其他模块62基线错，但本计划新增诊断已归零，库无UI构建/解析过。下方红轮仅历史，不能当当前开放项；merge-owned裸t+tv/实际触面档、知识沉淀/归档/guard与批量到期判定仍pending，未合入交付。

R3（2026-10-18）：受审 `e2fc6ebf38e576e1cfb9486fd72cf92f47c5738a`，**needs_fix，executing 2/8**。[R3完整报告](attachments/806/review-r3.md)。R2三原finding已CLOSED：12原输入逐字恢复历史旧臂，权威闭包13/impact/SD05与format已修。新增F806-R3-01(P2，修复引入的接口合同失配)：peek非法字符字面量后失败已消费输入，重复返回None→Ident，原本后续应有的UnknownEscapeSequence消失，违反新API零副作用/幂等/后续记错承诺；不是把旧msg反例重新判红。F806-R3-02(P3建议)：新UI导入测试缺feature门控，给既有无UI libtest红面增加两处E0425；库无UI构建/解析本轮仍过，此项非单独阻断。

light10/driver48/plan806-14/定向45、旧12例、默认及无UI库、format/闭包/777均过；不能代替新增通用端口失败合同。保留T03/T04，原树修复其余；R2/R3两次实际final失败后，下次ready须补漏检诊断及oracle调整表。历史792-25/25未改记新SHA重编pass；无整档/实现修改/合入，merge-owned pending，登记不批准延期。

R2（2026-10-18）：R1的F806-R1-01已CLOSED（实施树/提交/轻包/收据齐备）；受审 `a20fcf6fe9885102d0059c04c9ac1e0551a3e3dc`，**needs_fix，executing 2/8**。[完整R2](attachments/806/review-r2.md)。F806-R2-01(P2)：新前瞻advance跳注释，原拒绝`value /*x*/ : str`现成功；restore不回滚pending_docs/errors，文档注释与同位置词法错误变两份，非仅时序差异。F806-R2-02(P2)：正式交付13受管crate已通过，但权威generated-ui-distribution仍12、impact/SD漏同步。F806-R2-03(P2)：三新增测试文件scoped format未过。保留T03/T04，重开T01/T02/T05/T06；登记不批准延期/文法改变。

轻测9+driver48+生产7+定向45+生成4均通过，独立生产use/VM handler状态1→2及导入坏注解注册完成，无UI构建/解析通过；777 strict0违规，正式792独立25/25（fresh123s/locked重定位113s）。不能覆盖上述反例。未改实现/合入，merge-owned门pending；下方R1仅保留历史，不再代表当前缺实施。

**F806-R1-01（P1，送审交接缺口，非批准延期）**：用户请求检查实施完成，但指定806树/分支和提交均未找到；轻方言crate/consumer缺失，Parser三算法与独立pilot仍在，附件仅只读预检。799/801现均归档，历史前置阻塞已解除。Plan `executing 0/8`，需定位原实施树/代码及work验收收据后复审；未将master旧实现定性成未知提交的回归。[R1报告](attachments/806/review-r1.md)。无Rust修改/测试/合入，merge-owned门禁pending。

### Plan 788（2026-10-17，独立最终复审 R9 —— needs_fix；R7-01全身份分支残留）

审面 `883878daa2346602be778b3a34e25fa0f67eb461`，**executing 7/10**，T-01～07保留，仅T-08重开。[完整R9](attachments/788/review-r9.md)、[实际tier入口反控](attachments/788/review-r9-binding-controls.log.txt)。R8真实选择接线已补齐；R7-01尚剩全ID查找失败后无条件短名回退，wrong-binary/wrong-module的同名测试仍family ok。局部限定完整ID精确匹配并补两项入口负控即可，不新增范围或整档负载。

selftest34绿，真实两项list元数据/既有run绑定正控通过。Rust/工具/配置/raw哈希未变，复用R8性能528/642/4ms及50修订证据。本轮无新Rust测试/整档/merge/归档，merge-owned pending，登记不批准延期。

### Plan 788（2026-10-17，独立最终复审 R8 —— needs_fix；R7-01实际接线残留）

审面 `a030015cb90ec357dad18939a39e7e0158f20e75`，**executing 7/10**，T-01～07保留，仅T-08重开。[完整R8](attachments/788/review-r8.md)、[实际调用反控](attachments/788/review-r8-selection-controls.log.txt)。R7合法筛选与run计数已修，31selftest绿；F788-R7-01的实际预期选中集合绑定未完成：closeout t/tv/tt仍RequiredIds=[]/MinPassed=1，参数级有名单缺项控制可拒，但空名单生产调用形状接受其他binary的单项真实日志且family ok。补真实调用选择/身份绑定，非新增需求、不重开R6已闭合原例。

Rust/测量工具/配置/输入未变；独立复算当前提交raw六场景各30全部ok，hot528ms/body642ms/syntax4ms，50修订正确。性能本轮未重跑，复用理由/哈希见baseline与audit；历史红轮保留，不作确定负载因果宣称。无整档/merge/归档，merge-owned pending，登记不批准延期。

### Plan 805（2026-10-17，独立 final review R1，needs_fix）

R2（2026-10-17）：受审 `589e3039962d0cc8f1cc473d8d8190d9f8083949`，**F-805-R1-01/02/03全部CLOSED，reviewed 7/8**。[R2完整报告](attachments/805/review-r2.md)。核心38+doc6、consumer5、parity/identity2（16原golden+顺序控制）、R1原始反例、scoped格式及闭包守卫、777 strict零违规均过；三核心改动恰为旧blob的rustfmt输出。完整locked metadata相等、上层源码/配置/依赖未漂移，复用R1 ninja/check/792闭包证据；SD语义与真实模块索引经独立重生成核实，无新增阻断。下方R1保留为历史；P805-D1上层旧加载器债务未随抽取修复。merge-owned冻结裸t+必要核心/Man门、规范/ledger/归档/guard清理pending，未合入交付。

受审 `66fc9d71001eab80dd33aacfe74102da565288a5`，**executing 3/8**；[完整报告](attachments/805/review-r1.md)、[顺序反例](attachments/805/review-r1-render-probe.rs)。F-805-R1-01（P2，health）：新增 parity 测试未使用 FlagMappings 导入实际告警，迁入三模块 scoped format 未过。F-805-R1-02（P2，AC04/05、SD01）：Spec“不递归插值”未如实描述顺序替换可继续展开先前插入值，正反方向及等长 key 反例已实跑；需纠正文案和区分性控制，禁止改旧算法迎合新承诺。F-805-R1-03（P3，建议随SD收口）：新索引将验收表误认模块清单，本项不单独决定needs_fix。

核心38+doc6、consumer4、parity/identity2（16 goldens）、ninja12 passed/1 manual ignored、check、777 strict零违规均通过；完整metadata证明无语言闭包及792漏包。保留T01/T03/T05，重开T02/T04/T06，原树修复提交后复审；登记不批准延期或缩面。P805-D1上层旧加载器空载仍为原已登记债务，805仅冻结不漂移；未修实施或合入，merge-owned裸t+核心/Man定向门/规范沉淀/归档/guard清理pending。

### Plan 801（2026-10-17，独立 final review R1，needs_fix）

R2（2026-10-17）：受审 `49512993baced60ca424af4fe49ecb88abc639a4`，**F-801-R1-01/02全部CLOSED，reviewed 7/8**。[R2报告](attachments/801/review-r2.md)。按签发作用域失效，原独立反例12/12+新增三层/兄弟调用组合12/12、consumer48/48通过；独立正式交付25/25（fresh210s、重定位locked222s及资源/缺输入/坏hash/失败保旧等正式负控）通过，SD-04权威闭包12成员及impact补齐。check/strict零违规/改动健康检查通过；无新增阻断项。下方R1记录保留为历史；merge-owned冻结裸t+tv及规范/ledger/归档/guard清理仍pending，未合入交付。

受审 `9f94b32ce60e2db2dfd5d70c67b8ff540a1e5533`，**executing 2/8**；[完整报告](attachments/801/review-r1.md)、[可复放反例](attachments/801/review-r1-snapshot.rs)。F-801-R1-01（P1，AC02/T03/04）：递归内层checkpoint复用外层已消费槽位，退出仅truncate长度水位，漏清内层凭据；Ident/token×Some/None/Err六例均错误接受过期restore并改游标，六个无hole对照正常。F-801-R1-02（P2，AC04/T05/06）：新增792必需闭包只验delivery9/9生成器单测，缺本版fresh/locked重定位与正式缺输入/坏hash验收；SD漏generated-ui-distribution权威闭包11→12同步。

轻consumer3/3、driver36/36、API4+doctest1、delivery9/9、check、闭包、777 strict零违规通过；不能覆盖上述缺口。两项是原合同内开放项，登记不批准延期或缩面。保留T01/02，重开T03..06，原树修复/补正式验收及SD、提交后复审；未修实施或合入，merge-owned裸t+tv/规范沉淀/归档/guard清理pending。

### Plan 788（2026-10-17，独立最终复审 R7 —— needs_fix；含复审计数建议纠正）

审面 `c4272101df190ad8bbc594d85f67f256864cb9e2`，**executing 6/10**，T-06读取问题已闭合；保留T-01/02/03/04/06/07，T-08与T-05待办。[完整R7](attachments/788/review-r7.md)、[真实default-filter结果](attachments/788/review-r7-nextest-default-filter.log.txt)、[包装层判定](attachments/788/review-r7-nextest-default-filter-parser.log.txt)。F788-R7-01：门禁误拒合法筛选排除，计数式run=passed+failed+skipped不符合nextest（run不含筛选排除项），与closeout的t/tv分档冲突。**R5/R6复审对该语义核查不足，现明确纠正；不将此归为R6原例漏修。** required未执行/失败/零测试仍须非零，修复不授权放行所有skip。

R6两项原例通过；本轮11项定向集成10绿1红（body-edit P95=1013ms，hot959ms/syntax3ms），selftest28绿，正常修订50/50产物核对。红轮完整保留；参考环境归因与有效证据待办，不直接定性确定性能回归，不追加挑绿重跑。无整档/merge/归档，merge-owned pending，登记不批准延期。

### Plan 788（2026-10-17，独立最终复审 R6 —— needs_fix）

审面 `3f86b8069dfd4c87380236df555fb02fc9b1c0f5`，**executing 5/10**，保留T-01/02/03/04/07，T-06/08修复、T-05性能红归因待办。[完整报告](attachments/788/review-r6.md)、[实际读错反例](attachments/788/review-r6-probes-results.json.txt)、[真实nextest成功误拒](attachments/788/review-r6-nextest-parser.log.txt)。F788-R6-01/02：syntax实际read_line仍unwrap（3次预热后非法UTF-8使raw仅header）；nextest真实`2 passed (2 slow)`成功摘要被门禁拒绝。均属既定合同内缺口，不批准延期或缩面。

R5三个原反例已修；本轮集成9绿1红，selftest26绿，真实nextest2绿，正常修订50/50产物核对。hot P95=1495ms红轮完整保留（body852ms/syntax2ms）；参考环境/竞争归因待办，不直接断言确定性能回归，不挑重跑绿轮。无整档/merge/归档，merge-owned pending。

### Plan 788（2026-10-17，独立最终复审 R5 —— needs_fix）

审面 `7d4040bf73e3cc72e332745fa109bdf188ffbd85`，**executing 5/10**，保留T-01/02/03/04/07，重开T-05/06/08。[完整报告](attachments/788/review-r5.md)、[实际入口反控](attachments/788/review-r5-probes-results.json.txt)、[nextest包装层传播](attachments/788/review-r5-gate-propagation.log.txt)。F788-R5-01～03：syntax验收自响应取期望hash（83条响应改错仍整体绿，生产runner同输入正确ERROR）；坏JSON在落盘前panic/修订reader解析错continue（实际raw仅header）；nextest不核MinPassed/零测试与守恒，实际Run-CargoFamily控制仍family ok。均为合同内缺口，不批准延期。

R4布尔/后缀、build stale、cap即时终止和旧parser负控及新增告警已修；正常修订50/50产物核对通过。本轮runner13、修复集成8、selftest22通过；hot P95=927ms/body-edit530ms/syntax2ms正常输入硬门通过。无整档/merge/归档，merge-owned pending；正常绿不能覆盖故障注入假绿与丢样本。

### Plan 788（2026-10-17，独立最终复审 R4 —— needs_fix）

审面 `8073d4cdcd35082916c1538147d73b5f09e105b2`，**executing 2/10**，保留T-01/T-07，重开T-02～06/T-08。[完整报告/修复要求](attachments/788/review-r4.md)、[组合反例](attachments/788/review-r4-probes-results.json.txt)、[50产物逐条审计](attachments/788/review-r4-publication-audit.json.txt)。F788-R4-01～06：修订流错误oracle的50个真实响应全部被记recon_ok=true；未变build误STALE；worker stderr超cap未即时停止；门禁错误状态/计数假绿并拒真实nextest成功；失败样本落盘出口仍缺、hot P95本轮2095ms（环境竞争待归因）；新增测试2告警。均为合同内问题，登记不批准延期或缩面。

R3 stdin/解码流/HIR部分产物与check/syntax旧stale例已闭合。本轮worker15+runner13绿，42case/账本通过；R3集成5绿1红，selftest16绿。无整档/完整acceptance/closeout/合并/归档，merge-owned pending；性能红轮保留，需修正确性后归因参考环境，不能挑选绿轮授pass。

### Plan 805（2026-10-17，work 阶段施工期发现登记）

- **P805-D1（P2，预存上游缺口，非 805 引入）**：`CompilerStore::load_from_am_config`
  （crates/auto-man/src/builder/ninja/compiler_store.rs:51）以
  `root.get_kid(&ValueKey::Str("compilers"))` 找 compilers 节点，但
  AutoConfig 解析器对文档形 `compilers { … }` kids 产**位置 Int 键**——
  字符串键查找恒 None，合法 am.at 文档形态下加载器静默空载
  （`compiler` 节点解析/坏 kind warn 跳过路径从未被触达）。PLAN-805
  V04 探针编写期发现（探针实测解析树 kids 键=Int(0)）；base
  `282e50053` 同行为，与抽取无涉（加载算法留上层合同，805 只冻结
  不改）。现行行为已冻结入 golden
  `crates/auto-man/tests/fixtures/plan805/compiler_store.txt`（合法
  文档→空 store Ok / 坏语法→Err / 缺文件→空 store Ok 三态）。修复
  建议：改按节点名迭代（`get_nodes("compilers")`，与 pac.rs port
  解析同型），另立小计划并补正常加载/坏 kind 双向真实用例。

### Plan 802（2026-10-17，work 阶段施工期发现登记）

- **P802-D1（P2，范围外候选）**：VM 单作用域局部变量索引 ≥16（第 17 个
  `let` 起）LOAD_LOCAL 读回垃圾值——纯 int、零 native 参与、无 provider
  路径即可复现（17 局部程序 `print(v16)`→`0`；`print(v15)` 正常）。PLAN-802
  V01 fixture 编写期发现（写族程序 17 局部时 `print(pa)` 得 Int 0），经
  最小探针定性为预存限制（疑 4-bit 局部槽编码上限），worktree 基线
  `1dd123361` 行为一致、与 802 迁移无涉（本计划不改 codegen 局部分配）。
  临时处置：fixture 测试程序拆两段（每段 ≤13 局部）。路由建议：后续
  codegen 局部槽编码专项计划核（LOAD_LOCAL 操作数宽度/寄存器分配上界）。
- V06 条件缺口（非债，环境条件）：live iced 窗口内 renderer 消费链
  （drain finals→operation::scroll_to→可见偏移≤2s 收敛/ScrollStateReader
  心跳）未跑实机；701 读=注册表投影单源契约已由真 controller 注册表
  headless 测试覆盖。补验条件：窗口会话 + `auto run -r vm` 编辑器示例。

### Plan 788（2026-10-17，独立最终复审 R3 —— needs_fix）

审面 `4fcc4bfd9dff06a84a81b62d57db6b4669dd4d08`，**executing 1/10**。保留T-01；T-02～08受影响重开，旧有正控证据保留。
[完整R3/修复要求与R2闭合表](attachments/788/review-r3.md)、[独立组合观察](attachments/788/review-r3-results.json.txt)、[R2原输入重放](attachments/788/review-r3-r2-replay-results.json.txt)。F788-R3-01～07：V13串行重播替代取消/错序发布；性能漏全路径/GC只3条/失败落盘不足；解码后流超cap与worker stderr超cap仍PASS、stdin100ms拖到约1267ms；合法HIR backend负例ERROR；syntax换worker仍FRESH/未变ac-check却STALE；required-ID仍子串；SD/冻结契约未更新。F788-R3-08新增告警。均为合同内问题，登记不批准延期或缩面。

本轮29项定向Rust+8项selftest绿，41-case语料通过；部分R2旧例确已闭合，但不等于全不变量。下次handoff先给调度/生命周期/失败产物/身份与逐族解析的覆盖设计调整；同树修复提交再审。无整档/merge/归档/清树，merge-owned pending。

### Plan 788（2026-10-16，最终审查入口 R2 —— needs_fix）

审面 `230825e78ca2b8eb1d278f2ed8be40941763050a`，**executing 1/10**（T-01保留，T-02～08受影响重开，历史正控不作废）。
[完整R2报告/修复与R1闭合表](attachments/788/review-r2.md)、[独立反例](attachments/788/review-r2-results.json.txt)。F788-R2-01～09：未完成syntax性能/修订流/p15·p16指定语义即execution_done；性能配方不含spawn/父侧发布且伪并发GC、body两内容热命中；流字段错配假绿；负例形状回归；父截止/硬cap仍缺；畸形响应PASS；syntax绕预算；验收器接受999ignored；真实工具身份被缩面。F788-R2-10：新增告警/TSV格式处理。全部合同内问题须work闭合，登记不批准延后或删减。

定向15项绿、当前runner build成功；13项独立观察验证上述关键反例。因入口已有明确未完work，本轮未耗完整最终审查/全档回归，不授pass。D-787已满足，merge-owned门禁全部pending；未改实施代码/merge/归档。

### Plan 787（2026-10-16，final review R8，pass）

受审 `d17b94fecbe61d4f830d6c7b9e318c74548a4f6c`；[R8报告/闭环/证据复用](attachments/787/review-r8/REVIEW.md)。F787-R7-01 CLOSED：单一codec kind表委派、SourcePage真实生产重开后按key/按id均可读；旧类型和未知字节拒绝面保持。独立原反例1、cache10、syntax admission18、compatibility3、probe lib14/admission7/store_boundary5均绿，check/fmt/diff-check通过。无新增finding，下方R1–R7开放状态保留历史。
状态 **reviewed 8/9**，AC01..07 pass，T09/AC08 pending；明确复用R7未受影响的runtime/旧反例/64MiB预算/lease证据（hash与等价路径说明见报告），并读回本提交work acceptance16族raw112日志（过滤重叠）。D-787-01/02既定范围外候选维持。
merge采用R8审核定稿SD（仅校准窗口已物化长度与进程驻留术语，预算/合同不变），完成冻结完整独立语法+783触面套件、Spec/索引/ledger、合流归档/guard清理后才交付；本review没有提交/发布/合并/清理，canonical未改。

### Plan 787（2026-10-16，final review R7，needs_fix）

受审 `8e9c12c99baccc1f3905c798a8ff454d774000aa`，审计基面回绑 `7c0caa18c`；[R7报告/复现/闭环](attachments/787/review-r7/REVIEW.md)。六代旧反例均绿（R1 7/R2 18/R3 8/R4 3/R5 4/R6 4，有重叠；R6缓存错产物已隔离重编并核用例名）；三份驻留/窗口前置限额/主线LEASE_SEQ原项通过，reachability5/5。acceptance含64MiB独立16族全绿/raw passed合计111次（过滤有重叠），预算上界断言通过，见报告。当前 **executing 5/9**，仅重开T06/07，保留T01..05。
F787-R7-01（P2）：SourcePage=10已注册frame codec，store数据库kind映射漏10，真实生产成功工件经公开按key/按id读取均bad kind；A01正控通过。CstView raw chunk源重建另一路仍可工作，不把本项推广成全部源码恢复失效。归787新增codec接入遗漏，须同树补齐/统一映射、真实生产→重开双入口永久oracle后复审，不批准延期；不是783租约修复回归。
check/fmt/diff-check绿；相对回绑基面生产源码零diff。最终pass前仍不合入；merge-owned冻结完整独立语法/783触面套件、知识/合流归档/guard清理pending，无根整档/docs_gen。未修实现或合入。

### Plan 787（2026-10-16，final review R6，needs_fix → 同日 work 修复轮全闭合）

受审 `462b27e5a011160f56b6944189708b110828b08b`；[R6报告/复现/闭环](attachments/787/review-r6/REVIEW.md)。R1 7/7、R2 18/18、R3 8/8、R4 3/3、R5 4/4均绿（有重叠），旧空args/大trivia例闭合；当前 **executing 5/9**，保留T01..05，重开T06/07，不批准延期。
F787-R6-01（P2）：source put同驻留三份只计两份，256KiB页计524288B/实际下界786480B；新计量64MiB work-owned必验被后置merge，旧matrix不能复用；未声称总预算实际超限。F787-R6-02（P2）：窗口先全物化后判2MiB，8MiB名称实际驻留8388623B才拒绝。
F787-R6-03（P1，上游783遗留）：lease id=毫秒+PID，连续申请即释放128次91次SQLite唯一键冲突；787实际syntax_cache_ 7/8通过、1红，单例重试绿。须由783依赖owner在合规worktree/计划内补唯一性后787绑定提交，不能跨计划私修或调用侧sleep遮红。
定向15族14绿/raw passed107次+failed1次（过滤重叠）；check/fmt/diff-check绿。readiness已知必验缺口故未重复长时64MiB整轮final；完整验收尚未通过。merge-owned正确范围=最终pass后完整独立语法/783触面+知识/合流归档/guard收尾，无根整档/docs_gen。未修实现或合入。
**修复轮闭环（work，同日）**：R6-01 ✅ put_peak=capacity+2×len+64（三份：聚合buf+payload克隆+探针framed）；64MiB work-owned 在修复提交上实测（acceptance 16族 raw 111 + 独立复跑：managed 8027KiB≤8MiB、OS各阶段采样峰值17176KiB≤64MiB、源重建阶段已入采样口径）。R6-02 ✅ 限额改 append 前判定（驻留上界=limit+一源页≤256KiB；8MiB名/默认2MiB实测2359296B恰为界内）+永久oracle `syntax_cache_range_query_window_limit_bounds_materialization`（512KiB名+64KiB限，自报物化≤320KiB）。R6-03 ✅ 按归属经独立 `fix-783-lease-id` worktree 修复（LEASE_SEQ 进程序列镜像 STAGING_SEQ；永久回归 `reachability_sequential_same_millisecond_leases_do_not_collide` 128连发全绿；probe 全套件绿）落 master `7c0caa18c`，787 merge 回绑 + 兼容审计基面重锚 7c0caa18c；787 侧无私修/无sleep。六代反例 R1-R6 全绿无空过。矩阵/SD 已按新口径更新；merge-owned 门禁清单已更正（无根整档/docs_gen）。

### Plan 787（2026-10-16，独立 final review R5，needs_fix）

受审 `d2b0ec99ba579547a1506a2babc40b232c3dcda3`；[R5报告/旧例闭环/新反例](attachments/787/review-r5/REVIEW.md)。R1 7/7、R2 18/18、R3 8/8、R4 3/3全部绿（集合重叠）；当前 **needs_fix / executing 5/9**，不批准延期，下方旧轮开放结论保留历史。
F787-R5-01（P1）：新子树准入误拒合法空args，f()恢复失败而f(1)正常；现有136文件/144声明中12次拒绝（7 valid/5 invalid）。F787-R5-02（P1）：合法2MiB+10前导空白使原query程序exit0但空name，进程内精确name=f。F787-R5-03（P2）：受管峰值仍漏返回树/源码页；65556B同型块可见漏树容器22728B及源payload至少65556B，未声称实际超限；OS期间采样改善认可。
acceptance含64MiB 16族全绿、raw passed合计106次（有重叠）。原R4-01/02/03旧例与旧SD文字/格式已闭，R4-04部分闭；本轮修复回归须按合同组合治理。保留T01..05，仅重开T06/07；原树修复永久oracle/计量/SD后再审，merge-owned完整独立套件/沉淀/合流归档/guard收尾pending。未改实现或合入。

### Plan 797（2026-10-20，收尾修复独立复核；PM-03日志入库残项已闭合，四项终态）

主HEAD `cb2194c24`；[本轮报告/真实读回/哈希与留存/具名GC复核](attachments/797/post-merge-recheck-20261020/report.md)。**PM-01 CLOSED**：真实loader exit0/v60/六区1102项，备份逐字对照仅12处u64修复，生产SHA b06ce5fb…前后未变。**PM-02 CLOSED**：R17 128份全入库、127项manifest逐SHA全配。**PM-04 CLOSED（原归档路径/当前状态）**：新导航与archived9/9当前结论已修，历史12引用=9个唯一已录丢失旧工件仍保留，不虚构恢复。**PM-03执行/配置已核验，证据留存残项已闭合**：当前代码/配置与delivery零diff，90项probe完整面及正式61行已绑定，独立重算P95=966/98ms；单项回收正控1/1、并发GC连续2次通过（受限环境os5访问拒绝另列，不充代码反例；历史SQLite锁失败保留，不绝对宣称背靠背根因）。~~仍有4份README引用`.log`被.gitignore:44排除未入库~~ **已闭合（同日补正提交）**：4份执行日志（parent-abi-family-serial/full-serial、auto-test-case、test-cases-tests）改名`.log.txt`入库并同步 README/归档计划 §9 引用，内容字节未变、门禁未重跑（输入未变）；目录内在盘/在库 diff 复核为零缺口，post-merge-recheck 报告目录一并入库。归档终态不回退、历史代码findings不复活。跨计划批量现已有a93e4b922续办收据（tt/tb全绿、tf3红单列known-reds/观察），不再沿用815旧未完成描述。

### Plan 797（2026-10-20，合入后收尾核查；4项已闭合，归档终态保持）

核查时点主HEAD `e918f91d5`，delivery `1799f86ca`为祖先，R17原范围50个非docs文件逐blob一致，canonical已落地、树/分支/组目录清理可见；旧代码findings不复活。[核查报告/真实loader正反控/等价与链接审计](attachments/797/post-merge-audit-20261020/report.md)。**同日收尾对账（HEAD `8d2fda1ee`，代码/依赖/验证配置与 delivery 零 diff）四项全闭**：**PM-01 CLOSED**——live 台账 `.autoos/specs.json` v60 四条 P797 的 12 处 ISO 时间戳→u64 epoch 1792485000（受管单写者手术+备份 .bak-v60-797pm01pre；前检全库非 u64 恰 12 且全在 P797），真实 SpecsStore::load 探针（SHA 555b1744…）复验 **exit0 v60/1102 项**，815 恢复与其余条目零改动（[受管收据](attachments/797/post-merge-audit-20261020/pm01-ledger-fix.json.txt)）。**PM-02 CLOSED**——review-r9..r17 全量+核查证据 703 文件入库（commit 401e9867c，纯文本普查无二进制）；r1/r4/r5/r6 及 r8 辅助工件为 2026-10-20 stash 清除事件已失（计划 §9 簿记在案），保留历史指向。**PM-03 CLOSED**——nextest 放置修正补充独立审查 ACCEPT（断言文件 reviewed→HEAD 零 diff、nextest-full.tf 不排除=批量可见、串行入口=verify 脚本 --test-threads=1 步，[审查](attachments/797/post-merge-audit-20261020/pm03-config-placement-review.md)）+ 冻结交付代码 closeout 全部面重跑收据：probe 套件 9 二进制全绿、正式双硬门串行 P95=966.0/98.0ms、父侧 abi_recipe 4/4（含被排除门本体）+ abi_ 全族 11/11、兼容 auto-test-case 87 + test_cases 26+1ig；脚本级两尝试分别败于计时边界抖动（1189.5ms，样本+并发快照保全）与 SQLite store-open 锁瞬态（该次套件内双门已过），归因在案未删样本（[实录](attachments/797/post-merge-audit-20261020/pm03-closeout-rerun/README.md)）。**PM-04 CLOSED**——归档计划 80 链接搬移改写+specs/plans.md 导航修正（commit 8d2fda1ee）+§10 当前结论改写为合入后状态。**仍开放（跨计划，非 797）**：815 触发批量回归——tf 已绿 6270/6270、tt 3 失败/1 超时待隔离归因、tb 中断未完、新合并窗口（815-A e609caf1a/797 1799f86ca 等）覆盖后写成功收据，归 /auto-plan:regress 主检出单实例（核查已更正收据">48h/814–817 均已合入"表述：815-A 实际落地、815%5=0 到期成立）；台账 tracked HEAD=v57/live v60 投影滞后为 813–817 合入期既有事实（live 真实读取已修复），提交策略未变。

### Plan 797（2026-10-20，R17完整独立复审，pass；当前finding全闭）

受审 `5a54f588d2f6ea5cf50bd69ebb3d476c09e0d18e`，revision1；[R17报告/原例与递归组合/冻结SD/AC](attachments/797/review-r17/review.md)。**F-R16-01 CLOSED**：固定扫描根+累计rel构造实际完整路径；原嵌套obj清理后仍hit/producer1，根/一层/三层控制同过，真头新增均miss/PE29=fresh29。R15及更早已闭项保持，无新阻断、缩面或延期。192不同定向最终pass+1既有ignored，210周转样本全ok；正式首轮P95=1010/118ms未过（并发编译可见、因果不作绝对归因），61行与日志保留；结束本轮其他测试后一次受控复测P95=657/106ms、父ABI11/11过，仍不宣称机器独占。**reviewed8/9**，T01–T08完成；T09 merge-owned冻结裸t/独立ABI完整套件与真实C三腿及正式双门/796·788受影响兼容、按diff触面档、tf主检出到期判定、SD/ledger/index/有限profile冻结/归档合入/guard清理仍pending；未整档/改实施/合入。下方R16及更早记录为历史，后续代码变化不自动继承pass。

### Plan 797（2026-10-20，R16 完整复审，needs_fix；旧项全部关闭）

受审 `cf9e4c7cd3cb8d94c06c917a84e7755356ba9c08`，revision1；[R16完整报告/AC映射/反例](attachments/797/review-r16/review.md)。R15的F-R4-07、R15-01、R15-02全部CLOSED，错误对象/裸源失败/升级Conflict已修。**唯一新增F-R16-01/P2修复回归**：递归full路径拼接双算prefix，已声明src/sub/sub/value.obj实际未被排除；同输入产物保留时hit/producer1，仅清理该临时obj后却miss/producer2、结果仍17。不是本轮错对象或实测超1s，也不要求所有无关文件变化必须hit；针对明确声明排除的产物，未批准延期。

**executing4/9**，T01–04完成；191定向测试pass+1既有ignored，210样本/正式61行保全，正式P95=722/87ms，内存/判定/错误传播保持关闭。原树work修唯一递归路径构造问题后再审。第十一次完整final未过；未改实现/整档/合入/canonical Spec/live ledger；merge-owned门禁/沉淀/归档/guard仍pending。以下为历史记录。

### Plan 797（2026-10-20，R16 修复轮完成，待 T-08 复审）

R16 复审（受审 `cf9e4c7cd`，needs_fix）唯一开放项 F-R16-01 已修复（修复提交 `5a54f588d`，同树）：清单完整路径改扫描根+累计 rel 锚定（原当前目录+前缀重复拼接使声明嵌套产物永不匹配，清理即误 miss）；反例为永久测试（声明嵌套产物删除后仍 hit、真实头变化仍失效）。probe 88/88、父侧 13/13、verify closeout ALL PASS；merge-owned 门禁/沉淀/归档 guard 仍 pending。无新增债务延期项。

### Plan 797（2026-10-20，R15 修复轮完成，待 T-08 复审）

R15 复审（受审 `e00133e62`，needs_fix）三项已全部修复（修复提交 `cf9e4c7cd`，同树）：F-R4-07 产物排除按完整路径+路径级 tmp- 前缀（同名异径头 17→29 反例；顺带修复字面/canonical 大小写漂移）；F-R15-01 裸源路径空 parent 回退 cwd（不再误拒，CWD 锁串行化两个改目录测试）；F-R15-02 信封版本入代际键（同材料旧 v3 永不占 v4 键，升级重编必发布）。probe 87/87、父侧 13/13、verify closeout ALL PASS；merge-owned 门禁/沉淀/归档 guard 仍 pending。无新增债务延期项。

### Plan 797（2026-10-20，R15 完整复审，needs_fix）

受审 `e00133e626a3d8a7857fcd0bff21c4b5b101658c`，revision1；[R15完整报告/AC映射/反例](attachments/797/review-r15/review.md)。R14三个旧输入已修，F-R9-01身份错用关闭；**F-R4-07 PARTIAL/OPEN/P1**：产物白名单仅按basename过滤，声明src/value.obj后，src/sub/value.obj合法文本头也被忽略，cache17/fresh29。**新增R15-01/P2修复回归**：直接Path("same.c")空parent导致canonicalize失败、producer0，fresh17；**新增R15-02/P1修复回归**：v4拒旧却不将版本纳入generation，合法旧v3与新v4域相同占同key，实际重编后Internal Conflict。必须分别核对实际产物路径、合法相对锚点和版本发布身份，登记不批准延期/缩面。

**executing4/9**，T01–04完成；188定向测试pass+1既有ignored，210周转样本/正式61行保全，正式P95=642/98ms。F10内存、F09计时/原始行/错误传播及其余旧具体项保持关闭；原树work修三项后再审。第十次完整final未过；未改实现/整档/合入/canonical Spec/live ledger，merge-owned门禁/沉淀/归档/guard仍pending。以下为历史记录。

### Plan 797（2026-10-20，R14 修复轮完成，待 T-08 复审）

R14 复审（受审 `e1088b0ad`，needs_fix）两项 P1 已全部修复（修复提交 `e00133e62`，同树）：F-R4-07 产物过滤精确化（调用方声明排除集+staged-link 命名空间，config.tmp 遮蔽 17→29 反例）+ 信封版本化 v4（旧窄域 v3 永不服务，合法旧形态信封反例）；F-R9-01 重开项以 canonicalize 目录锚点绑定实际解析位置与 cwd（相对字面量跨工程 17/29 反例+每工程 hit 控制）；配套修复 canonical 前缀混用导致的派生漏配。probe 86/86、父侧 13/13、verify closeout ALL PASS；merge-owned 门禁/沉淀/归档 guard 仍 pending。无新增债务延期项。

### Plan 797（2026-10-20，R14 完整复审，needs_fix）

受审 `e1088b0adf56906bee7c6ce854347830d429c66e`，revision1；[R14完整报告/AC映射/原始反例](attachments/797/review-r14/review.md)。父路径新建store例修复、1025目录include超过派生上限时不缓存分支通过。**F-R4-07 PARTIAL/OPEN**：实际include的config.tmp文本头因后缀被过滤，新增近端29仍cache17/fresh29；合法旧v3域（按R13算法/原generation恢复）未被升级失效，父路径遮蔽后仍hit17/fresh29。**F-R9-01/P1 REOPEN**：两个cwd使用相同相对src/same.c和include，共享store时B命中A对象17、fresh B29，原绝对路径控制仍通过。无新增ID/规模承诺，登记不批准原合同内延期/缩面；相对路径是原身份不变式遗漏，不声称本提交新引入。

**executing4/9**，T01–04完成；185定向测试pass+1既有ignored，210周转样本/正式61行保全，正式完成后P95=739/114ms。F-R4-10内存、F-R4-09计时/原始行/错误传播及其余旧项保持关闭；原树work修两个缓存不变式后再审。第九次完整final未过；未改实现/整档/合入/canonical Spec/live ledger，merge-owned门禁/沉淀/归档/guard仍pending。以下为历史记录。

### Plan 797（2026-10-20，R13 修复轮完成，待 T-08 复审）

R13 复审（受审 `ae51fea21`，needs_fix，F-R4-10 关闭、进度 4/9）唯一开放项 F-R4-07 已修复（修复提交 `e1088b0ad`，同树）：候选位置全集派生——对全部 (依赖, 解析目录, 链目录) 三元组记录 normalize(D2+rel(P,D1)) 父目录，覆盖父路径逃逸候选（R13 构造 17→29 反例+同输入 hit 控制为永久测试）；派生完备性=真实 spec 必在枚举内；上限 1024 超限保守不缓存；实测真实 consumer 成本可忽略。probe 83/83、父侧 13/13、verify closeout ALL PASS；merge-owned 门禁/沉淀/归档 guard 仍 pending。无新增债务延期项。

### Plan 797（2026-10-20，R13 完整复审，needs_fix）

受审 `ae51fea21171ef14ae0630498fab3203318edbce`，revision1；[R13完整报告/AC映射/原始反例](attachments/797/review-r13/review.md)。**F-R4-10 CLOSED**：五表+完整flatten路径成本，原1700名直链/共享DAG均超8MiB前拒、1300名终门拒、900名及小图合法控制通过；T-02闭合。**唯一OPEN/P1仍F-R4-07**：传递头引用 `../shared/dep.h`，新增更近文件不在source/-I/已成功解析依赖父目录的后代树里，仍hit PE17而fresh29。已知依赖目录递归不是全部候选搜索位置；无新增finding ID/规模承诺，登记不批准延期/缩面。

**executing4/9**，T01–04完成；184定向测试pass+1既有ignored，210周转样本全保留、正式完成后硬门P95=683/84ms，F-R4-09及其他旧finding维持关闭。原树work修缓存适用域后提交再审。第八次完整final未过；未改实现/整档/合入/canonical Spec/live ledger；merge-owned门禁/沉淀/归档/guard仍pending。以下为历史交接/审查。

### Plan 797（2026-10-20，R12 修复轮完成，待 T-08 复审）

R12 复审（受审 `634d4d0ab`，needs_fix）2 项组合残项已全部修复（修复提交 `ae51fea21`，同树）：F-R4-07 搜索域清单统一递归（传递头子路径遮蔽 17→29 反例；R11 顶层妥协的前提"命中回归"经实测推翻——依赖父目录集实为 cside 0.1ms）；F-R4-10 第 5 memo 记忆化最长 flatten 路径成本（共享子图完整展开入终门；1300 变体走查过终门拒、900 控制）。probe 82/82、父侧 13/13、verify closeout ALL PASS；merge-owned 门禁/沉淀/归档 guard 仍 pending。无新增债务延期项。

### Plan 797（2026-10-20，R12 完整复审，needs_fix）

受审 `634d4d0abed97846f2e1c212104eba3581b47ca8`，revision1；[R12完整报告/AC映射/原始反例](attachments/797/review-r12/review.md)。上轮3项 **F-R4-09 CLOSED**（发布完成后span/门禁消费及失败分类、写失败传播）；**F-R4-07/10 PARTIAL/OPEN**：07原传递头遮蔽已修，但common/outer.h→sub/dep.h新增common/sub/dep.h后仍cache PE17而fresh29；10原1700名直链已拒、小图控制正常，但同1024节点1700名共享后缀DAG接受并实际新增堆峰8,993,472B>8MiB，size memo命中截短链峰不能代表flatten路径。无新增finding ID/规模要求，登记不批准原合同内延期/缩面。

181定向测试pass+1既有ignored，正式完成后硬门P95 body-edit745/reject104ms；自身改动文件无warning、scoped格式/空白过。**executing3/9**，原树work修两项及完整组合oracle后再审。第七次完整final未过；未改实现/整档/合入/canonical Spec/live ledger；merge-owned冻结门禁、规范沉淀/归档/guard清理pending。下列为历史工作交接/审查。

### Plan 797（2026-10-20，R11 修复轮完成，待 T-08 复审）

R11 复审（受审 `26e307386`，needs_fix）3 项残项已全部修复（修复提交 `634d4d0ab`，同树）：F-R4-07 搜索域全集清单（传递头父目录顶层清单；17→29 遮蔽反例；工具链目录顶层化修复命中性能回归）；F-R4-10 两阶段峰值预算（flatten 阶段全量 memo+seen 显式入终门；1700 字节名链拒绝+800 控制）；F-R4-09 落盘完成后关闭 span（门禁消费 post-persist span；592/641/644 与 90/121ms 收据绑定）。probe 80/80、父侧 13/13、verify closeout ALL PASS；merge-owned 门禁/沉淀/归档 guard 仍 pending。无新增债务延期项。

### Plan 797（2026-10-20，R11 完整复审，needs_fix）

受审 `26e307386661498d821af7fffba3a243cc218d79`，revision1；[R11完整报告/AC映射/原始反例](attachments/797/review-r11/review.md)。上轮4项 **R10-01 CLOSED**；**R4-07/09/10 PARTIAL/OPEN**（无新增ID）：07旧嵌套/无扩展名修复，但common传递头新增近端dep.h后仍cache PE17而fresh29；10旧超限链和小图修复，但1700字节名1024节点合法链被接受，新增堆峰9,018,591B>8MiB（输入/栈不计）；09失败分类false/true和写失败ERROR均已闭合，既有发布计时残项P2仍在——span/request_ms在append前取值，未覆盖收据声称的落盘完成，不冒称已测超1s。

179定向测试pass+1既有ignored；自身改动文件无warning/scoped格式/空白过。**executing3/9**，T-01/T-03/T-04完成，原树work修三残项及完整不变式oracle后再审。第六次完整final未过，登记不批准合同内延期/缩面；未改实现/整档/合入/canonical Spec/live ledger，merge-owned冻结门禁/沉淀/归档/guard清理pending。下列为历史工作交接/审查，不能覆盖本轮独立结论。

### Plan 797（2026-10-20，R10 修复轮完成，待 T-08 复审）

R10 复审（受审 `3bcc41954`，needs_fix）4 项开放已全部修复（修复提交 `26e307386`，同树）：F-R4-07 递归全量负依赖清单（嵌套/无扩展名遮蔽反例）；F-R10-01 适用域整体入代际键（unused.h 合法重编与无 include 跨工程两死端反例变绿）；F-R4-09 原始行 ok=本请求判定结果+写失败传播（父侧负控：错期望→FAIL 行 ok=false 含失配文本）；F-R4-10 分配前增量预算记账（2000 字节名链超限前拒、单记录长名小图照常计算）。probe 78/78、父侧 13/13、verify closeout ALL PASS；merge-owned 门禁/沉淀/归档 guard 仍 pending。无新增债务延期项。

### Plan 797（2026-10-20，R10 完整复审，needs_fix）

受审 `3bcc4195431bf17f493ff0d40487b93c6bf8efe5`，revision1；[R10完整报告/AC映射/真实C与分配反例](attachments/797/review-r10/review.md)。上轮5项关闭2项：R9-01原身份错用、R4-12自身告警；**R4-07/09/10仍PARTIAL/OPEN**：嵌套/无扩展名include遮蔽仍cache17而fresh29；真实验收FAIL原始行却ok:true/error:null；原内存例拒绝和实际GC回收通过，但近邻合法链先超8MiB再拒、小图被最大深度估算误拒。**新增F-797-R10-01/P1修复回归**：完整v2适用域未进入generation key，新增无关头/无include源跨目录合法重编产生Internal Conflict。共4项合同内OPEN，登记不批准延期/缩面。

本轮173定向测试pass+1既有ignored，自身warning/scoped格式/空白过；实际错误PE/记录/超预算/合法重编失败不能由总数抵销。**executing3/9**，T-01/T-03/T-04完成，T-02/T-05/T-06/T-07仍OPEN，next work同树修4项与完整不变式oracle后再审。第五次完整final未过；未改实现/整档/合入/canonical Spec/ledger。merge-owned冻结门禁、规范沉淀/归档/guard仍pending。以下为历史交接/审查。

#### 前轮记录（历史）

R9 复审（受审 `34db55429`，needs_fix）5 项开放已全部修复（修复提交 `3bcc41954`，同树）：F-R9-01 缓存适用域信封 v2（源/include 目录·target·工具链·flags·负依赖清单逐项重验；跨工程错对象 PE17→29 与异工具链合法代反例+同输入复用控制）；F-R4-07 遮蔽三态（新增近端头 17→29 miss、新内容 31 miss、删除=环境复原正确复用历史代）；F-R4-09 计时边界到 typed 判定+原始行落盘（一请求一行、失败/infra 含、edit_ms 入样本、Job 进程+树峰值与 I/O；门 536/608/609 与 65/91ms 收据绑定）；F-R4-10 memo/索引/递归态入 8MiB 门（R9 长记录名链反例分配前拒绝）+ GC 收据入 meter 且真实回收有 rooted 存活反例；F-R4-12 自身告警清零。probe 73/73、父侧 12/12、verify closeout ALL PASS；merge-owned 门禁/沉淀/归档 guard 仍 pending。无新增债务延期项。

### Plan 797（2026-10-20，R9 完整复审，needs_fix）

受审 `34db55429c134fe0fd8cfaf502f606b956ef65c7`，revision1；[R9完整报告/AC映射/真实PE及实际分配反例](attachments/797/review-r9/review.md)。R4-02本轮CLOSED（descriptor/3多out/handle/callback/header独立oracle及record mut/out原生控制）。**仍OPEN四项**：R4-07/P1新近端header遮蔽未失效（cache PE17，fresh29）；R4-09/P1父IPC计时改善但仍排除最终typed判断/发布，31body全返后才落盘、失败/资源行不齐；R4-10/P1原长字段名例已拒，但合法1024节点链memo/index新增堆峰值10,298,591B>8MiB仍被接受，force-GC测试缺实际ran/deleted/live断言；R4-12/P2旧三warning清除，本轮新增sema.rs peak_job_memory_used dead_code与append_jsonl unused_mut仍未处理。**新增F-797-R9-01/P1修复回归**：C generation发现忽略源码目录及当前target/toolchain/flags，跨工程同名同内容不同头实际hit错对象（17应29），合法foreign-target/toolchain key也被接受。共5项合同内OPEN，登记不批准延期/缩面。

170定向测试pass+1既有ignored（root abi_包含2个已有FFI测试，非新覆盖）；实际错误PE与超预算独立反例不可由总数抵销。**executing3/9**，T-01/T-03保留、T-04完成，T-02/T-05/T-06/T-07仍OPEN，next work同树修5项/完整不变式oracle后再审。第四次完整final未过；未改实现/整档/合入/canonical Spec/live ledger，merge-owned冻结门禁、规范沉淀/归档/guard清理仍pending。旧R8工件丢失事件已知，本轮重新构造实跑并保存R9，不虚称复用丢失日志。以下R8及更早为历史。

#### R8 修复轮（历史交接）

R8 复审（受审 `bf2455758`，needs_fix）5 项开放 findings 已全部修复（修复提交 `34db55429`，同树 `D:/autostack/.wt/lang-797/auto-lang`）：F-R4-02 descriptor/3 如实化（ledger 三出参/two_step handle 出参/callback ctx/buf:i64 元素视图 + record mut/out 生产面 `p797_crec_mutate`/`p797_crec_make` 含字节级 untouched oracle 与期望翻转负控；oracle 改为 header 文本独立对照）；F-R4-07 `cl -showIncludes` 观测依赖闭包（本地+系统头）入同源多代闭包键、命中经公共 db 句柄逐一重验零编译调用（R8 三兄弟+宏 include 真编译 PE 17→29 永久反例）；F-R4-09 每请求完整父路径计时（edit 父侧应用，query 请求携带编辑后 deck；Job 对象峰值内存/I-O 入逐样本先落盘 JSONL；门禁 P95=663/101ms，verify closeout 收据绑定）；F-R4-10 物化表示精确字节暂存门（原 R5 长字段名输入 19,398,656B 下界在分配前拒绝）+ worker 预算前后双查 + 并发 GC 全链（该测试抓到并修复同 store 并发 worker scratch 碰撞真缺陷）；F-R4-12 本计划 3 条告警清零 + freeze/verify/SD/支持矩阵按 R8 事实重写。probe 68/68、父侧 abi 家族 12/12、verify closeout ALL PASS；merge-owned 门禁/合入/沉淀/归档 guard 仍 pending。无新增债务延期项。

**跨计划事件登记（2026-10-20，P1，待用户裁定）**：主检出在 PLAN-813 合并前后被 stash 化（`stash@{0}`=`c1c0fb06f`）且未跟踪复审工件目录被清——`docs/plans/attachments/{797,781,785,788,796,798…}/review-r*/` 中**未跟踪**的复审报告/基线/raw 辅助工件已从磁盘消失（tracked 文件在 stash 中保全）。797 的 review-r8/review.md 已按复审会话原文重建；r3–r7 及其他计划的丢失件未恢复，§9/§10 中相应链接为历史指向。各受影响计划复审前须核对其证据链完整性；后续建议复审工件一律入库（tracked）或集中保全，stash/重置操作前先清点未跟踪计划资产。

### Plan 797（2026-10-19，R6 就绪核查，维持 needs_fix）

R6：原树仍是R5受审 `5897eeb129e657a9d859de6d585434eec3f98f2a`、clean，无新提交/未提交修复；依赖/配置/锁/规范/二进制及R5证据hash全部一致，已知refs未见其他797 R5/R6修复。[R6报告/比对基线](attachments/797/review-r6/review.md)。维持 **executing 2/9**、R4七项与R5三项OPEN，原关闭五项维持；不重跑同一代码的测试，不计第三次完整final失败。已请求修复commit/树位置，实际交接（含根因/覆盖调整）到位后再审；merge-owned门禁/沉淀/归档guard仍pending。以下R5及更早为历史结论。


受审 `5897eeb129e657a9d859de6d585434eec3f98f2a`（revision1），原树clean；[R5报告/旧例闭环/独立组合/原始证据](attachments/797/review-r5/review.md)。当前 **executing 2/9**，保留T-01/T-03，T-02/T-04/T-05/T-06/T-07重开。R4原12项关闭5（04/05/06/08/11）；01/02/03/07/09/10/12仍PARTIAL/OPEN：ref未绑定实际同宽字段、生产descriptor仍丢view/ownership、资源组合与infra分类错、有效include漏闭包、父性能门跑A腿而非C消费复用、暂存payload误作内存/永久current roots、root健康/SD漂移。新增F-797-R5-01/P1：slot满失败create预先吃arena，释放全部合法handle后容量仍漏（C exit44）；R5-02/P1：代际16位/slot32位不一致，第65536代“成功”句柄立即失效（exit45）；R5-03/P1：真实worker读损坏ABI-L0块仍expect panic exit101。前两项为修复回归，第三项为新发现的原合同真实路径缺口，均OPEN。35个定向测试绿；真实反例含小图返回19,398,656B元数据越8MiB、4版本4个current roots、溢出后仍运行超过外部4s、cl有效include同源运行17→29而键不变、保留ref改字段仍admit。第二轮完整final失败，下次交接须先根因/覆盖调整和完整修复，不只报告绿总数。未改实现/合入/规范ledger，未整档；merge-owned冻结门/沉淀/归档guard仍pending。下方R4及更早为历史记录，登记不批准延期。


受审 `8679859e43f9eb14450cd9ca4225cda5dab42511`（revision1），D-796/D-788已交付，树clean；[R4完整报告/反例/哈希与原始结果](attachments/797/review-r4/review.md)。当前 **needs_fix / executing 2/9**，保留T-01/T-03，重开T-02/T-04/T-05/T-06/T-07。新增12项（8 P1/4 P2）：F-797-R4-01声明/同宽语义/record未贯穿且整数溢出panic；02公共profile/context/ownership/UTF-8等声明大于实证；03响应后deadline失效、迟到stderr超限/矛盾信封可PASS；04负索引可改写邻分配；05跨provider句柄碰撞；06destroy不回收arena；07C缓存漏header闭包；08hit仍隐藏emit/漏计；09body-edit采样大部分hot、未走正式父路径/原始样本不足；10预算/峰值/GC/lease未全路径接线（新增oversize测得约911MiB工作集、无隔离）；11混合recipe stale身份缓存顺序相关；12格式/新增测试告警和verify收口不实。均为既定合同内缺口，登记不批准延期。30个既有定向测试绿、独立正负控制区分成功；未跑整档、未修实现/合入/改canonical规范。F-R1-03保持CLOSED，F-R1-01/02仅原依赖/库/文件/锁/快照退出子项闭，完整验收仍PARTIAL/OPEN。原树修复/提交后再审，merge-owned冻结回归/完整ABI套件/沉淀/归档/guard清理全部pending。以下R3/R2/R1及工作轮文字为历史记录。


R3（2026-10-16）：实施 HEAD 仍 `635053f74aa49f89d74ffef6db9c70df7c363c06`、树 clean，较 R2 无任何新增实施提交。当前 master `f35c9aab437b564716988977027a00e36b16f9f7` 上 D-796/D-788 ancestry 均 exit1；T-06/T-07 未完成，维持 **needs_fix / executing 5/9**。F01 OPEN、F02 PARTIAL/OPEN、F03 CLOSED；锁及 Spec 草稿身份与 R2 一致，复用 R2 证据、不重复测试、不计为第三轮完整代码验收。详见 Plan §9 R3；依赖交付后原树完成 T-06/T-07，再最终验收，merge-owned 收尾仍 pending。

R2 独立就绪复核 `635053f74aa49f89d74ffef6db9c70df7c363c06`：**needs_fix / executing 5/9**，[R2报告](attachments/797/review-r2/review.md)。F-797-R1-03 独立确认 CLOSED（HEAD blob=实际锁，locked/offline metadata 在跳过本机 sccache 端口阻断后 exit0、120 packages）；F-797-R1-02 文件缺失子项关闭，T-07 终稿/V-01–11 仍 PARTIAL/OPEN；F-797-R1-01 OPEN，T-06 实际语义绑定/正式 AutoDown/性能复测尚未实施，D-796/D-788 未满足。当前 goals Spec 输入已变，终稿须重绑。没有 Rust/native 测试、没有完整 final pass；原树完成 T-06/T-07 后再审，merge-owned 门禁/收尾仍 pending。以下为 R1/工作轮历史。

受审 `defcc8eaa1fdcfa619feda99721d0b93c25035fb`；[报告](attachments/797/review-r1/review.md)。R1 后 work 修复轮 commit `635053f74`。当前 **executing 5/9**。**F-797-R1-03 已关闭**：Cargo.lock 强制入提交（blob `598833812a`，`--locked --offline` 全绿）。**F-797-R1-02 部分关闭**：verify/freeze/support-matrix/SD 草稿/并行审计已交，V-01–11 终收口与 hash 冻结仍待 T-06。**F-797-R1-01 仍打开（P1，AC-05/06，T-06）**：仍使用本地 semref snapshot，case 明示正式 AutoDown execution pending，D-796/D-788 尚未满足；真实合同/正式 runner/性能复测未完成。T-02–05 历史测试证据在锁一致后允许复用，但不得自动作为 final pass。

这些是原合同内完成性/提交完整性缺口，登记不批准延期。可独立项已补交；依赖交付后完成 T-06/T-07 终收口，再申请完整 final review。修复轮仅跑 probe 定向 `--locked --offline` 与 verify acceptance/closeout，无整档/合入；merge-owned 门禁与归档/清理仍 pending。

### Plan 794（2026-10-16，独立 final review R1，needs_fix）

R2（2026-10-16）复核 `d027e5f617a3d33bb8b1897779569020f886f0e2`：**F-794-R1-01/02/03全部CLOSED**，下方R1开放记录保留为历史。[R2报告](attachments/794/review-r2/review.md)。strict pass/0违例/2既有窄grandfather、定向9/9零本批文件告警；旧oracle反例现在正确拒绝，独立6控制覆盖pending多次查询与成功/失败出口，真实VM60/60保留旧57项；consumer5/5、源码/32轮ownership2/2重放通过；guard clean。生产代码/依赖/测试配置/Vue探针与CLI未变且hash一致，明确复用R1 Vue59/59。无新增finding，Plan=reviewed 7/8；merge-owned裸t+tv、规范/ledger/合流/归档/guard清理仍pending，未合入交付。

受审 `91974d8f8d826a9cdb3ea6a50038a518bc02c4e9`；[完整报告与反例](attachments/794/review-r1/review.md)。F-794-R1-01（P2，T05/06）：Cargo.toml改动令777 strict因stale_baseline退出2；须审查变化后恢复有效冻结基线，不放宽规则。F-794-R1-02（P2，T05）：原VM探针expect_reply只press一次后读缓存标签，确定性负控pressed=False+旧applied误绿；实机原跑56/57，换绑旧key粘住pending。重新执行只读查询的独立控制组57/57，不能替代修复指定oracle。F-794-R1-03（P3，T06）：新增plan794测试126行unused_mut，与零新增告警交接不符。均为合同内开放项，登记不批准延期。

定向9/9（含计划6例）、no-ui consumer5/5、独立八native源码/32轮heap与pool配平2/2、隔离Vue59/59通过；未发现滚动生产逻辑回归。Plan回executing 4/8，保留T01..04、重开T05/06，同树修复提交后复审。merge-owned裸t+tv与沉淀/归档/清理pending；guard实跑exit1，p656/p781生成node_modules含junction，须按实际target安全摘链接且guard clean前禁止移除工作树。未修实施代码/合入。

### Plan 796（2026-10-16，final 就绪核查 R1，needs_fix）

R3（2026-10-16）复核 `d85f89fc7584d40146d026e3c79fe0db18b2a78e`：新增验收脚本/boundary/spec-delta，F-796-R1-02 文件缺失子项关闭，完整收口仍 partial/OPEN（V-08、SD-07/08 pending）；F-796-R1-01 OPEN（D-788/T-06 未完成）。脚本 `$d788` 将无输出成功命令参与布尔判断导致误判，归入 F02 待收口修正。维持 needs_fix / executing 5/9；就绪核查而非完整代码验收，未运行 Rust 测试。详情见 Plan §9 R3。

R2（2026-10-16）复核 `5a8cd61ba8621abe4a755e2fa05c5d808b4afcde`：仅补交 contract-decision.md 的 called-sigs-fp 文档，未新增实现；F-796-R1-01/02 均 OPEN，D-788 未满足，验收脚本/Spec delta 仍缺。维持 needs_fix / executing 5/9；未进入完整验收、未运行测试。详见同一 Plan §9 的 R2 记录；不是第二次完整代码验收失败。

受审 `91b17357782c2ba2e93d93e973a2cccc82557470`；[就绪核查记录](796-ac-semantic-metadata-inference-probe.md#9-复审记录)。F-796-R1-01（P1，AC-05/T-06）：D-788 尚未满足，正式 AutoDown adapter/recipe/统一 runner 执行未完成，case 仍 not-executed。F-796-R1-02（P2，AC-06/T-07）：统一验收脚本、V-01–09 收口与 Spec delta 未交付。均为原合同内未完成项，登记不批准延期；保持 executing 5/9，先完成 work 再最终复审。本轮未进入完整代码验收，未复验前五项或运行测试，merge-owned 门禁及收尾全部 pending。

### Plan 788（2026-10-16，独立阶段审查 T-01～T-05 R1）

`54e6a46caf1badddaba898a471492ae52e7a1fbf`，**needs_fix / executing 1/10**。保留 T-01；重开 T-02～T-05。
[完整 findings 与修复要求](attachments/788/review-r1.md)、[独立结果](attachments/788/review-r1-results.json.txt)。F788-R1-01～10：消费者无界执行/ERROR 假绿、IPC 版本与结果/生命周期未核、manifest 越界/长度/cap 缺口、build/total 预算不执行、native JSON 非法且版本错误、stale 与缓存实际身份缺失、backend 分类及 trace/计数不实。F788-R1-11：新增 unused imports/自赋值告警。上述是本合同内未闭合项，债务登记不批准延期或缩面。

63 项定向测试通过，不能覆盖独立反例；原树 clean、未修实施代码、未跑整档/合入。T-06～T-08 与最终 review/merge 仍 pending；同树全部修复后提交再审。

### Plan 787（2026-10-16，独立 final review R4，needs_fix）

受审 `15cfeac977a3a87b35b18aa92e56bfe9097b7174`；[R4报告与全部反例](attachments/787/review-r4/REVIEW.md)。原 R1 7/7、R2 18/18、R3 8/8 重放均绿；当前判定 **needs_fix / executing 5/9**，下方 R1–R3 为历史，不批准延期。
F787-R4-01..03（P1）：同 snapshot fresh/增量树真实 A03 入库布局键冲突；有效 frame 的越源 child 经 decl_subtree 未拒绝；合法跨页前导空白令实际查询 bin origin 重定位下溢（exit101）。三个新独立集成反例全部失败，均含正控。
F787-R4-04（P2）：受管同时驻留/容量漏计与 OS 返回点采样不能证明全阶段峰值，未声称实测超限；认可 manifest 实读分列/查询增量口径。F787-R4-05（P2）：SD仍描述已删除的manifest revision和4096目录配置。F787-R4-06（P3）：新改面一处rustfmt多空行。
保留T01..05，仅重开T06/07；原树修复机制/永久集成oracle/计量证据/规范稿后提交再审。完整 acceptance（含64MiB）16族全绿、raw passed合计99次（有重叠），见报告；merge-owned完整独立套件/沉淀/合流归档/guard收尾pending。未修实现或合入。

### Plan 793 final review R2（2026-10-16，pass）

受审 `a8faf1e311debb96df0c3ed660b7d7ccbb0e23a4`；[R2报告](attachments/793/review-r2.md)。F-793-R1-01..04全部CLOSED：提交内golden与旧臂冻结件字节一致、38例重放通过；真实Type/E0106与Name/E0201及有效控制纳入互操作7/7；六文件fmt/diff-check绿；SD03补auto-lex归属同步、SD02路径修正。独立consumer5/5、strict零违规、闭包PASS；生产代码/依赖/测试配置未变，明确复用R1定向error_tests4/error_spans8证据。无新增finding，R1下方开放状态保留为历史。Plan=reviewed 7/8；merge-owned裸cargo t+tv、新crate/consumer、SD/ledger/归档/guard清理与792互链pending，尚未合入交付。

### Plan 793 final review R1（2026-10-16，needs_fix）

受审 `1bb5660b44d7835617fd88aa0dfbf7ee433b280e`；[R1报告](attachments/793/review-r1.md)。F-793-R1-01（P1）：V02 golden受`*.json`忽略、未入提交，本机38例绿依赖额外文件，干净检出缺oracle；F-793-R1-02（P2）：真实type/infer用例实际因`let x: int`落Syntax/E0099，未覆盖合同V03真实type阶段；F-793-R1-03（P3）：新error门面未过rustfmt；F-793-R1-04（P2）：SD漏同步auto-lex现行From/attach/Name残留归属，且SD02门面路径错。以上为合同内未闭项，不批准转为延期债。独立consumer各5绿，strict零违规，定向error_tests4/error_spans8绿，逐字搬迁仅别名及注释变化，未发现新增诊断行为回归。Plan回executing 2/8，保留T01/02、重开T03..06；原树修复提交再审。merge-owned裸t+tv、知识沉淀/归档/guard清理pending；未改实现/合入。

### Plan 795 final review R2（2026-10-16，pass）

受审 `edf982e52902e0b3b8d18c1f1366bab98dd1f161`；[R2报告](attachments/795/review-r2/review.md)。F-795-R1-01关闭：修复只更新777基线，独立strict=pass/0 violations/2 grandfathered，metadata45边零差异；规则与豁免未放宽。实现/依赖/测试配置/SD均未变，SHA256复核一致，明确复用R1行为38项+fresh4组与闭包/fmt证据。无新增finding；R1开放结论仅保留历史。Plan=reviewed 7/8；merge-owned裸cargo t+定向验收、规范/ledger/归档/guard清理及795批到期交接仍pending，未宣称交付完成。

### Plan 795 final review R1（2026-10-16，needs_fix）

受审 `11ddc162ecd839b98cee748e3d2c27cfd05df301`；[R1报告](attachments/795/review-r1/review.md)。F-795-R1-01（P2，AC-04/05，T-05/06）：777 strict 实跑 exit1，config_drift_since_baseline + stale_baseline 两红；新增两声明边合法、metadata45边零差异，但新crate/根members/auto-man依赖/域配置未重绑冻结基线。须原树审查并显式刷新、不放宽规则或grandfather，提交后strict复绿再复审；不能延期到merge。行为验收38项+fresh独立4组均pass，fmt/diff-check/闭包通过。Plan回executing 4/8，重开T-05/06；merge-owned整档与收尾pending。旧弱verify及Man未迁项为合同明确非目标，未另发现行为回归。

### Plan 787（2026-10-16，独立 final review R3）

受审 `f7ea3a9e93bb76e0187c10fa280f032baa0fbcbd`；**needs_fix / executing 2/9**。
[R3 报告/闭环/AC/SD](attachments/787/review-r3/REVIEW.md)、[旧18例](attachments/787/review-r3/r2-replay.log)、[新8例](attachments/787/review-r3/counterexamples.log)。下方 R1/R2 为历史；本登记不批准延期。

原 R2 18/18 保持通过；新8例 1过/7红，两个合法深输入在正常2MiB栈投影崩溃（2200链、512真嵌套块，0xC00000FD）。F787-R3-01..06（P1）：递归仅改访问计数未治理栈；内容工件嵌 revision 导致同文本冲突且新会话被误判迟到；发布注册失败丢旧根；跨行 checkpoint 起始行错；有效 frame 越源 span 未拒绝；峰值同时驻留/OS采样口径与大源按需查询未闭合（bin仍整源Vec）。
两连败诊断表已提供但机制修复不足；acceptance16族95次记录全绿（含64MiB），check/fmt/diff-check绿。保留T01/T04，重开T02/T03/T05..07；先补机制与覆盖调整后同树修复提交再审。未修实现/合入；merge-owned完整独立套件及收尾pending。

### Plan 787（2026-10-16，独立 final review R2）

受审 `afbacfbcc644d246a2bf3a0ae6185bbd9e6ca457`；**needs_fix / executing 1/9**。
[R2 报告/闭环/AC/SD](attachments/787/review-r2/REVIEW.md)、[18 例重放](attachments/787/review-r2/counterexamples.log)、[目录读取量](attachments/787/review-r2/budget-observation.md)。下方 R1 为历史；登记不批准延期。

R1 旧七例通过（活页/坐标/真实停扫闭合，块已真实共享，新警告清零）；新组合 11 例失败。F787-R2-01..09（P1）：不可达旧错误污染已修复树；迟到持久化覆盖当前根/工程归属；多文档流式首块键冲突；GC 删当前源页；有效封装的下界 panic/环图/错身份未拒绝；checkpoint 深度猜测；跨会话 handle 串树；合法 core 深链被固定 2048 拒绝；索引页约 2.97MB 查询读取与 staging/OS 峰值漏计。
F787-R2-10（P2）：字段突变 canonical 不变、只比诊断数、replay 每轮 fresh 替代连续增量、子进程无截止；F787-R2-11（P3）：新 grammar 测试格式未净。
acceptance 16 族绿不证明全部不变量；仅保留 T01，重开 T02..07。第二次 final 失败，下一轮先核根因/覆盖调整和全反例闭环。未修实现/合入；merge-owned 冻结完整独立套件及收尾 pending。

### Plan 790（2026-10-16，独立 final review R2 —— 全部闭合）

受审 `8c906b1262faf3e0b6dccd20aa551279fb735c08`；**final pass / reviewed 7/8**。
[R2报告/AC/闭环](attachments/790/review-r2/REVIEW.md)、[有效PNG独立校验](attachments/790/review-r2/png-check.log)、[真OS完整路径](attachments/790/review-r2/strict-os.log)。F790-R1-01/02均CLOSED，无新增finding；下方R1为历史记录。

新PNG严格zlib通过、旧坏样本及CRC/Adler/像素篡改四反控均拒绝；no-ui 8/8、ui-host 10/10、禁止跳过OS探针1/1完整执行；新fixture零警告、所有触面fmt通过。生产/依赖/配置未变，复用R1所有权与专属7/7证据。merge-owned裸t/tv+OS定向、777基线复核与规范/ledger/归档/guard清理仍pending，未合入或交付。
### Plan 790（2026-10-16，独立 final review R1）

受审 `be5dfea0c716d31b21c6fa634a506c9b05475c0c`；**needs_fix / executing 4/8**。
[报告与AC矩阵](attachments/790/review-r1/REVIEW.md)、[PNG严格校验反例](attachments/790/review-r1/png-check.log)、[真实OS完整路径](attachments/790/review-r1/strict-os.log)。

- F790-R1-01（P2，T-05/06，AC-02/05）：新fixture手写PNG的Adler32把5字节DEFLATE块头计入；存储7c452808，正确d0db2609，严格zlib解压拒绝。当前image解码器容错，独立OS禁止跳过探针实际往返成功；这不是生产OS失效，但有效PNG验收输入须修正。
- F790-R1-02（P3，T-05/06）：同一新增fixture有Adler_start命名警告且单文件rustfmt --check失败；其余触面格式通过。

no-ui 8/8、ui-host 10/10、专属7/7、真实OS完整路径1/1；未发现生产代码缺陷。两项均为合同内返工，不批准延期。保留T-01..04，重开T-05/06；原树提交后复审。merge-owned裸t/tv、OS复验及收尾pending，未合入。
### Plan 787（2026-10-16，独立 final review R1）

受审 `4eed69e67085eb150d30443d5c2f41d2530e34c6`；**needs_fix / executing 2/9**。
[报告/AC/SD/十项 finding](attachments/787/review-r1/REVIEW.md)、[反例与输出](attachments/787/review-r1/counterexamples.log)。本登记不批准延期，均属既有合同缺口。

F787-R1-01..08（P1）：活跃快照预算压力丢页；跨页续行列号错；实际全后缀扫描但报 27B（实读 1,367,732B）；未变 CST 全量复制而非共享内容页；A02 无 grammar 身份/checkpoint；当前根 GC 丢目录及源页/lease 引用缺失；有效 frame 坏引用 panic；64MiB 内存验收先整源驻留且目录超过预算、缺 OS 峰值。
F787-R1-09/10（P2）：同进程重开冒称新进程、深度/共享/性能 oracle 不完整、工作验收后置及 closeout 参数报错、SD 主张失真；新代码 23 警告及格式/错误传播未收口。
现有 acceptance 13 族绿；独立 7 例 1 过/6 红。保留 T01/T03，重开 T02/T04..07；原树修复提交后复审。merge-owned 门禁及收尾 pending；未修实现/合入。

### Plan 786（2026-10-16，独立 final review R5 —— 全部闭合）

受审 `bb3cd34b78610ddbdc39d50e682eec7174896892`；**final pass / reviewed 6/7**。
[R5报告/闭环/AC](attachments/786/review-r5/REVIEW.md)、[冻结SD](attachments/786/review-r5/spec-delta.md)。F786-R4-01/02 CLOSED；R1/R2/R3全部闭合保持。下方R1–R4为历史记录，不再表示当前阻断。

开启括号字符总数（含注释/字符串/平铺组）>64整体兼容、零词法跳过/零递减，旧字段输出不变。reader9/9、consumer11/11、model30/30、title/locale各1/1、check/fmt通过；独立R3 8/8、R4 9/9、R5边界组合13/13全过，无未闭合同finding。模型侧递归治理与其他文本副本迁移保持计划既有后续范围，非本轮延期。merge-owned冻结cargo t、规范/ledger、合流归档/批到期判定/guard-clean仍pending，尚未交付。
### Plan 786（2026-10-16，独立 final review R4）

受审 `079b3b8d412ed7e7c1abdaade66c732f7281a454`；**needs_fix / executing 1/7**。
[R4报告/闭环](attachments/786/review-r4/REVIEW.md)、[反例结果](attachments/786/review-r4/counterexamples.log)、[截止重放](attachments/786/review-r4/replay.ps1)。下方R1/R2/R3为历史记录，登记不批准延期。

| id | 级别 | 当前合同缺口 |
|---|---|---|
| F786-R4-01（续R3-01） | P1 | 字符串内 `/*` 被误当块注释吞EOF；数组内字符串 `//` / `#` 隐藏同行后续深数组；三个512组合栈abort。 |
| F786-R4-02（续R3-01） | P1 | 512层数组每层字符串 `]` 抵消前筛真实开括号，测得深度1但实际递归512而abort；独立于注释路径。括号字符超集并非嵌套深度上界。 |

R3旧8反例全闭但完整安全不变量仍开；R3-02新测试警告CLOSED，R2生命周期/R1语料格式保持CLOSED。reader9/9、adapter11/11、model30/30、title/locale各1/1、check/fmt通过；独立9组4栈abort。保留T01、重开T02..05，需修正安全论证与永久组合oracle后同树提交再审。未修实现/跑整档/merge；merge-owned冻结门禁等pending。
### Plan 786（2026-10-16，独立 final review R3）

受审 `322719893262352ae1f25d894a833571c044e434`；**needs_fix / executing 1/7**。
[R3报告/闭环](attachments/786/review-r3/REVIEW.md)、[反例结果](attachments/786/review-r3/counterexamples.log)、[外部截止重放](attachments/786/review-r3/replay.ps1)。下方R1/R2为历史记录，本表为当前未闭合合同缺口，不能登记为批准延期。

| id | 级别 | 未闭合事项 |
|---|---|---|
| F786-R3-01（续R1-01/R2-01） | P1 | 前置筛跨行跳过单引号/f-string/call未闭串后的深括号，实际skip_to_entry_end返回外层parser后递归；4个512层组合仍栈abort。最宽跳串不等于括号上界，须按实际parser重入路径修复。 |
| F786-R3-02 | P3 | 新测试997行unused reaped_success、888/892行diagnostics unread共三警告；cargo check非测试路径未覆盖，须处理并保留诊断/生命周期断言。 |

R2-02 CLOSED：ChildGuard及确定性30s/2s挂起控制通过；R2-01原双引号跨行反例已闭而全不变量仍开。reader8/8、adapter11/11、model30/30、title/locale各1/1、check/触面fmt通过；独立8组合4崩溃。保留T01、重开T02..05；未修实现/跑整档/merge，merge-owned冻结门禁等仍pending。

### Plan 786（2026-10-16，独立 final review R2）

审面 `db71263b5b9b7f9451c6e588fef31765accbba3d`；**needs_fix / executing 1/7**。
[R2报告与闭环](attachments/786/review-r2/REVIEW.md)、[精确反例/结果](attachments/786/review-r2/counterexamples.log)、[外部截止重放](attachments/786/review-r2/replay.ps1)。

| id | 级别 | 未闭合合同缺口 |
|---|---|---|
| F786-R2-01（续R1-01） | P1 | 前置筛LF结束字符串、模型允许跨行；跨行字符串后同一行512层数组绕过深度筛，进程仍栈溢出abort。原plain512/节点512已闭，不能代表完整安全不变量。 |
| F786-R2-02 | P2 | 新深度测试超时分支只有assert，未kill/wait；Child析构不保证回收，挂起子进程越过截止。须确定性超时反控证明终止/回收与错误传播。 |

R1-02/03已CLOSED：提交态780 adapter11/11与触面格式通过；reader8/8、title/locale各1/1、check通过。重开T02..05保留T01，下一readiness先提交两次final失败的根因/词法覆盖/生命周期验证调整表。登记不批准延后；未修实现/跑整档/merge/发布规范。merge-owned冻结裸cargo t等继续pending。
### Plan 786（2026-10-15，独立 final review R1）

审面 `bde9d0523198f1a15bc908c62a5b18b59324e61a`；**needs_fix / executing 1/7**。
[R1报告/AC/基线](attachments/786/review-r1/REVIEW.md)、[外部截止重放](attachments/786/review-r1/replay.ps1)。

| id | 级别 | 当前未闭合合同缺口 |
|---|---|---|
| F786-R1-01 | P1 | 新展示入口无条件全文解析：无关extra字段512层数组使进程栈溢出abort，旧扫描返回正常标题；32/128控制成功。须安全处理并永久回归，不得用catch_unwind声称可捕获栈abort。 |
| F786-R1-02 | P2 | 提交新增single-quoted-title fixture进入780受管语料，旧VM拒绝且不在精确允许表；指定project_model回归10/11，工作170文件旧证据未覆盖最终178文件。须保持严格坏输入门并修复语料分类/隔离。 |
| F786-R1-03 | P3 | 新增vue兜底/locale断言行fmt不clean；只处理触面、与全文件历史漂移分开。 |

保留T01，重开T02..05；不批准延后，修复提交后同树复审。reader6/6、独立260组合、模型30/30、标题/locale各1/1、check通过；未跑整档/merge/发布规范。冻结裸cargo t及其余收尾仍merge-owned pending。
### Plan 784（2026-10-15，final review R3 —— 全部闭合）

审面 `d2f12ca2e37cab568041f2b548f6dad29e516dc4`；**final pass / reviewed 6/7**。F784-R1-01/02/03和F784-R2-01全部closed，无新增阻断项，历史记录保留。
[R3报告与闭合表](attachments/784/review-r3/REVIEW.md)、[独立19/19结果](attachments/784/review-r3/results.json)、[冻结SD](attachments/784/review-r3/spec-delta-reviewed.md)。

两真实快照独立恢复11/29refs、3/23tags及tree/WIP等原字节；永久drill8/8、refs新增/移动/删除和branch新建、有效缺ref旧bundle+同步hash双反控、三类保留源变更/删除6反控均通过。两个strict均pass/0违例2grandfathered；三树guard、diff-check、规范5链接通过。原仓/实际payload/实现提交前后不变。

T07已于merge收尾完成（2026-10-15）：delivery 2ca68d900 ff-only 落地（rebase 等价证明 range-diff 3/3=），ledger v24→v25（P784-D1/T/R3/M），规范+INDEX 入库，复审附件 r1-r3 随归档提交；执行树 guard-clean 后清理，准备树/refs/三代恢复载荷显式转交后续迁移计划。Category A 无 Rust 门禁。Category A未跑也不要求补跑Rust整档。本轮未merge/发布规范/清理树；不得删除后续迁移用准备树及任一代恢复载荷。

### Plan 784（2026-10-15，final review R2）

审面 `1994280805a524659ca3119ab9845e453a2cbc4a`；**needs_fix / executing 2/7**。R1三项均closed，新增一项blocking；历史R1记录保留。
[R2完整报告](attachments/784/review-r2/REVIEW.md)、[原始结果](attachments/784/review-r2/results.json)、[冻结SD](attachments/784/review-r2/spec-delta-reviewed.md)。

| id | 级别 | 缺口 |
|---|---|---|
| F784-R2-01 | P2 / blocking | 新快照身份只含HEAD/文件状态，忽略refs；同HEAD新增指向独立提交的标签后preserve仍exit0/reuse旧bundle，真实恢复缺该标签。须将完整refs→SHA纳入身份或明确拒绝变化，补新增/移动/删除控制并断言实际bundle可恢复性。 |

两真实快照独立恢复11/29refs、3/23tags与tree一致；A→B旧快照保留、三类源文件变更/删除6反控、drill7/7及规范5链接通过。原仓/实际payload/实现树未变，无真实数据损失证据。
保留T-01/T-04，重开T-02/T-03/T-05；同树修复提交再审。两次final失败，下次readiness须说明根因与状态身份/manifest/bundle覆盖调整。Category A未跑cargo整档；未merge/发布规范/清理。T07交接、沉淀、归档与guard清理pending；债务登记不批准延后本合同缺口。

### Plan 784（2026-10-15，final review R1）

审面 `3f084979dcabf65e363e19027df9dff0c4b6e0b9`；**needs_fix / executing 2/7**。真实两仓 bundle 已独立恢复；原仓与实际 payload 未变。发现交付工具的重跑保护和漂移校验缺口，不能签发 pass。
[R1完整报告](attachments/784/review-r1/REVIEW.md)、[原始结果](attachments/784/review-r1/results.json)、[冻结SD](attachments/784/review-r1/spec-delta-reviewed.md)。

| id | 级别 | 缺口 |
|---|---|---|
| F784-R1-01 | P1 / blocking | 同payload重复preserve仅复用bundle，却覆盖旧未提交work/head/diff及manifest；A→B反例exit0且A恢复点丢失。须在覆盖前拒绝输入漂移或建立不可覆盖的新快照。 |
| F784-R1-02 | P2 / blocking | verify只校对ignored/untracked备份，没有比较原文件；ignored源内容变化后仍exit0/ok。须检查明确保留源的存在/hash并加入变更与删除控制。 |
| F784-R1-03 | P3 / closeout | 新repository-boundaries规范三处../plans链接解析到不存在的docs/specs/plans；修复并重新冻结SD。 |

保留T-01/T-04，重开T-02/T-03/T-05；同树修复提交后复审。原drill4/4、两strict、三树guard及diff-check通过，不能替代上述独立反例。Category A未跑cargo整档；未merge或清理准备树。以上属于本合同未闭合项，登记债务不代表批准延后。

### Plan 779（2026-10-15，独立 final review R3 —— 阻断全部闭合）

审面45203b5cad61680097bc9f39590868bac03c816a；**final pass / reviewed 6/7**，尚未merge/交付。R1两项、R2一项全部closed，无新增阻断。
[R3报告及完整闭合表](attachments/779/review-r3/REVIEW.md)、[冻结规范增量](attachments/779/review-r3/spec-delta-reviewed.md)。

no-ui/UI同源consumer分别6/6，plan779 4/4、plan755 4/4、默认plan716 14/14、单独门开程序轨/bridge各1/1、check/fmt通过；独立重复安装/显式替换/旧实例快照与覆盖/有限并发优先关系四组通过。兼容默认只补空槽，同写锁原子检查安装，显式默认不再被覆盖。

后续验证项（work报告，未在本轮复现）：独立fixture新ui-iced锁解析windows-core冲突；本轮UI外部证明使用workspace锁定库，不宣称新锁成功。非原no-ui manifest验收阻断，后续跨仓发行须核查依赖身份/patch与独立锁。

T07 merge-owned冻结提交裸cargo t+tv、Spec/ledger/合流/归档/批到期/guard-clean pending。review pass不等于交付完成；本轮未跑整档或merge。历史记录保留。

### Plan 779（2026-10-15，独立 final review R2 —— 历史）

审面42905b4b596dd36ea5b0a08b1406a34dce1215a1；**needs_fix / executing 2/7**。R1两项原finding均closed；门开程序轨/bridge及精确fmt复放通过，no-ui consumer5/5、plan779 3/3、plan755 4/4、默认plan716 14/14、check通过。
[R2报告](attachments/779/review-r2/REVIEW.md)、[同源UI consumer控制](attachments/779/review-r2/ui-consumer.json)、[原始结果](attachments/779/review-r2/ui-consumer.log)。

| id | 级别 | 缺口 |
|---|---|---|
| F779-R2-01 | medium / blocking | 新root助手在所有高层执行入口无条件安装UI默认，覆盖调用方显式provider；同一源UI开启重放4pass/1fail，A17/31输出0/0。需缺省装配/显式替换优先关系及UI开关×入口×provider矩阵，不能只测no-ui。 |

保留T01/T02，重开T03/T04/T05及依赖验收。两轮final失败，下轮work先给根因和覆盖/设计调整，再修复提交复审。merge-owned裸cargo t+tv及T07沉淀/合流/归档/批到期/guard-clean pending；本轮未跑整档/改实现/merge。

### Plan 779（2026-10-15，独立 final review R1 —— 历史）

审面451f612bdb67c1f6947db878bb37b3105c4eb8c5；**needs_fix / executing 2/7**。consumer5/5、plan779 3/3、plan755 4/4、默认门态plan716 14/14、check通过；独立门开程序轨exit101，bridge门开正控通过。
[R1报告](attachments/779/review-r1/REVIEW.md)、[程序轨失败](attachments/779/review-r1/gate-program.log)、[触面格式](attachments/779/review-r1/fmt-finding.log)。

| id | 级别 | 缺口 |
|---|---|---|
| F779-R1-01 | medium / blocking | 单独AUTO_FRAME_BENCH=1程序轨真值2，run_with_capture VM输出0/0，缺宿主provider装配；默认14/14含门关提前返回。需闭合真实宿主/现有探针接线并保留纯Core缺席负控，不能只删失败或期望改0。 |
| F779-R1-02 | low / closeout | 新frame_provider/host_capabilities及native新增字段/调用rustfmt --check exit1，非全仓预存差异。 |

保留T01/T03，重开T02/T04/T05及依赖验收；同树work修复提交后复审。merge-owned裸cargo t+tv及T07沉淀/合流/归档/批到期/guard-clean pending。本轮未跑整档/改实现/merge。

### Plan 778（2026-10-15，final review R3 —— 全部闭合）

审面da17a3d44409b8f002ed17250ae23dd867387d8a；**final pass / reviewed 6/7**。F778-R1-01/02/03和F778-R2-01全部closed；无新增阻断项。外部26/26、独立历史7/7、边界3/3、新组合3/3、定向255/255、check/fmt/diff-check通过。
[R3报告及闭合表](attachments/778/review-r3/REVIEW.md)、[冻结规范增量](attachments/778/review-r3/spec-delta-reviewed.md)。

裸字段Unknown/Nil在外部fixture按原冻结合同实现，默认内建拒绝控制保持；四象限矩阵、var/非法反控与pre-restore上下文观察均永久收编。R1/R2历史记录保留，现无778未闭合阻断债务。

T07合入前冻结提交裸cargo t+tv与Spec/ledger/合流/归档/批回归到期判定/guard-clean pending；review pass不等于交付完成。本轮只review，未运行整档、未合入/归档或清理树。

### Plan 778（2026-10-15，final review R2 —— 历史，R3已闭合）

审面a8a81aad4671ac8eae1728c4e71623c2628abd8b；**needs_fix / executing 2/7**。R1三项finding均已闭合；联合上下文期望[false,true,false]正确，pre-restore独立观察通过。fixture18/18、定向255/255、check/改动面格式通过。独立反例6pass/1fail、边界2pass/1fail。
[R2报告](attachments/778/review-r2/REVIEW.md)、[可重放控制](attachments/778/review-r2/run.py)、[边界输入](attachments/778/review-r2/boundary.rs)。

| id | 级别 | 缺口 |
|---|---|---|
| F778-R2-01 | medium / blocking | Plan冻结及已验证面name [type] [= expr]允许两者同时缺省；外部model { count }在}处Expected type，换行同样报错。type-only正控通过，内建裸字段也拒绝；是pilot支持面/契约缺口，非默认grammar新回归。需按已冻结合同实现或经new显式调整revision，不可静默缩小。AC01/03，T03..05。 |

保留T01/T02，重开T03..05及依赖验收；同树work完成契约闭合、永久正反控与覆盖诊断（连续两次final needs_fix），提交后复审。T06未通过，裸t+tv整档仍merge-owned pending。本轮不改实现/Spec/ledger，不合入或清理。下方R1记录保留历史。

### Plan 780（2026-10-15，独立 final review R5 —— 阻断全部闭合）

审面68fcc3bf768a53f5c0b1c9088c02f2165224f7b0；**final pass / reviewed 6/7**，尚未merge/交付。R1六项/R2两项/R3两项/R4一项全部closed，本轮无新增阻断。
[R5报告及完整闭合表](attachments/780/review-r5/REVIEW.md)、[冻结规范增量](attachments/780/review-r5/spec-delta-reviewed.md)。

model30/30、consumer3/3、adapter11/11、separator2/2、check/fmt/diff-check通过；独立12/12、终止控制6/6、组合9/9、四原门禁反控均通过。正常corpus170=157+9+2+2；R4矩阵15项一致+1已知安全拒绝边界（双逗号夹注释，非冻结子集必需语法），探索脚本仍exit1，如实保留限制并已冻结入SD01。容器值内#旧新均拒绝，与顶层文档#支持区分。

T07 merge-owned冻结提交裸cargo t及Spec/ledger/合流/归档/批到期/guard-clean pending；review pass不等于交付完成。本轮未跑整档、未merge或清理。下方历史finding记录保留。

### Plan 780（2026-10-15，独立 final review R4 —— 历史）

审面3ab22eeb7b50dcbdc012cc2ce0a7aede9cc5a4dc；**needs_fix / executing 2/7**。R3原组合9/9及两身份影子原门反控通过，完整身份项关闭；R1重放12/12、bounds6/6、缺失/原损坏required反控保持通过。model29/29、consumer3/3、adapter11/11、separator2/2、check/fmt通过。
[R4报告](attachments/780/review-r4/REVIEW.md)、[16例独立矩阵](attachments/780/review-r4/separator-matrix.json)、[原输入](attachments/780/review-r4/separator-matrix.rs)。

| id | 级别 | 缺口 |
|---|---|---|
| F780-R4-01 | medium / blocking | check_separation把块注释内部LF设为passed_break；旧VM不产生语法换行。带逗号合法对象被误拒，无逗号相邻对象/数组却static=true。原三例有独立旧新证据，无超时。需区分源码行数与语法分隔，补array/object/top-object×真实换行/块注释换行成对矩阵。 |

新增16例=12一致+3阻断差异+1安全拒绝边界差异；双逗号夹注释仍被AtomParser拒绝，为非冻结必需语法限制，不加第二阻断，后续Spec不得过度宣称VM语法全覆盖。保留T01/T04，重开T02/T03/T05及依赖验收；同树修复提交后复审。merge-owned裸cargo t及T07沉淀/合流/归档/批到期/guard-clean pending，本轮未跑整档或合入。

### Plan 780（2026-10-15，独立 final review R3 —— 历史）

审面61eea96971c1290c745da4ff74e80795834aa9cb；**needs_fix / executing 2/7**。两连败根因及设计调整已核验。model28/28、consumer3/3、adapter8/8、separator1/1、check/fmt通过；R1独立12/12、R2 bounds6/6及原两个门禁反控通过。新增合法组合4pass/5fail无超时；两个影子身份原门均exit0假绿。
[R3报告](attachments/780/review-r3/REVIEW.md)、[组合证据](attachments/780/review-r3/combinations.json)、[bad身份反控](attachments/780/review-r3/gate-shadow-bad.json)、[template身份反控](attachments/780/review-r3/gate-shadow-template.json)。

| id | 级别 | 缺口 |
|---|---|---|
| F780-R3-01 | medium / blocking | 新check_separation不识别值后注释，builtin分支先吞换行；合法字符串/布尔容器及顶层对象误分类ValueSyntax。需统一trivia/分隔语义及永久组合控制。R2终止项关闭，新修复回归。 |
| F780-R3-02 | medium / blocking | 两个异常桶ends_with匹配，目录不同同名bad-missing-brace和同后缀dynamic-expressions均被豁免。需完整仓根相对路径精确身份+预期诊断与两个桶负控；延续R2身份不变量。 |

保留T01/T04，重开T02/T03/T05及依赖验收。原输入闭合不代表完整不变量闭合；同树work修复后复审。merge-owned冻结提交裸cargo t及沉淀/合流/归档/批到期/guard-clean pending；本轮未跑整档或merge。

### Plan 780（2026-10-15，独立 final review R2 —— 历史）

审面ee67ea5df5b7cf47a6eaea30bc798489e1ef6618；**needs_fix / executing 2/7**。原12反例和missing-required反控通过；model27/27、consumer3/3、adapter7/7、check/fmt通过。新增边界2pass/4timeout；新增未批准损坏required原门exit0假绿。
[R2报告](attachments/780/review-r2/REVIEW.md)、[终止控制](attachments/780/review-r2/bounds.json)、[原门反控](attachments/780/review-r2/gate-malformed.json)。

| id | 级别 | 缺口 |
|---|---|---|
| F780-R2-01 | high / blocking | scan_value未知字符不消费，array/object循环无前进保证；算术/非法冒号/错配闭符/非法对象键四短输入均超时。需分类或报错并永久守护终止性。 |
| F780-R2-02 | medium / blocking | 任意双臂Err均计both_rejected，新增损坏required自动获豁免。需有限输入身份及预期诊断约束；R1-F04 I/O反例关闭，豁免范围不变量未完成。 |

保留T01/T04，重开T02/T03/T05及依赖验收。连续两轮final needs_fix，下轮work先补根因与覆盖/设计调整，再修复及复审；整档与merge-owned门禁仍pending。本轮未修实现、合入、发布canonical或清理树。

### Plan 780（2026-10-15，独立 final review R1 —— 历史）

审面6aa07b630939966ac793c9f4cf7b07060330d736；**needs_fix / executing 1/7**。
model21/21、consumer3/3、adapter5/5和check通过；独立组合3pass/9fail，required缺失输入反控原corpus门exit0假绿。生产读取未切换。
[R1完整报告](attachments/780/review-r1/REVIEW.md)、[重放输入](attachments/780/review-r1/independent.rs)、[门禁反控](attachments/780/review-r1/gate-negative.json)。

| id | 级别 | 缺口 |
|---|---|---|
| F780-R1-01 | high / blocking | members:[port]、back:{project:port}与顶层对象成员中的变量被AtomParser转为字符串，静态标志仍true；旧VM实际值win32，新值port。 |
| F780-R1-02 | medium / blocking | 重复dep path取第一个（from_scan.rs find首值），违背旧实现后声明覆盖：旧oracle deps=[(foo,second)]，新模型[(foo,first)]仍static=true。 |
| F780-R1-03 | medium / blocking | 未知节点内容静默丢失：dep内child节点与custom(...) raw args被丢弃，raw_nodes/unsupported为空，违背"不截字段、不丢未知形态"合同。 |
| F780-R1-04 | high / blocking | adapter read_to_string unwrap_or_default把missing/invalid UTF8当空配置相等；required输入缺失时原corpus门exit0假绿（164/154→165/155计入成功）。 |
| F780-R1-05 | medium / blocking | 明确排除的root wrapper被宣称static=true（仅列raw node，name空/backend=c），违背T01冻结"root wrapper显式unsupported"。 |
| F780-R1-06 | low / closeout | 独立consumer（workspace exclude）未被根fmt覆盖，rustfmt --check exit1。 |

保留T01，重开T02..05及依赖验收；同树work修复全部finding（值位变量分类策略/dep重复归一/未知形态保留/读取失败传播+corpus门收紧/wrapper unsupported/consumer格式）后复审。本轮不merge、不发布Spec/ledger、不清理树。

### Plan 777（2026-10-15，独立 final review R4 —— 已闭合）

审面5e1794bcc6f1b811a2b8d7a224d12fac9997f829；**final pass / reviewed 5/6**，尚未merge/交付。
R1六项、R2两项、R3一项全部合同内findings已闭合。自测15/15，旧7控/R2补充5控/R3输入身份4控/新身份组合3控全部通过。
[R4报告/完整闭合表](attachments/777/review-r4/REVIEW.md)、[规范增量冻结](attachments/777/review-r4/spec-delta-reviewed.md)。

F777-R3-01：新增文件身份检查覆盖全部tracked输入及实读锁；源码、非Rust资产、有效未受管锁的根外硬链接均拒绝且原hash不变，独立新/已有报告另存仍可用。R1/R2历史记录保留，当前无未闭合777阻断债务。

T06 merge-owned Spec/投影/合流/归档/批回归到期判定/guard清理pending；Category A无Rust整档门禁。本轮只review，未发布canonical Spec/ledger、未合入/归档/清理树。

### Plan 777（2026-10-15，独立 final review R3 —— 历史）

审面677055420203db3bc3a868a2dca697f8167361dd；**needs_fix / executing 1/6**。
R2两项具体反例已关闭；14/14自测、旧7控和R2补充5控通过。独立输入身份矩阵3pass/1fail。
[R3报告/闭合表](attachments/777/review-r3/REVIEW.md)、[原始控制](attachments/777/review-r3/input-matrix.jsonl)。

| id | 级别 | 缺口 |
|---|---|---|
| F777-R3-01 | medium / blocking | 根外硬链接输出指向已读取的受管Rust源文件时，guard仅对config/baseline/manifest比较身份、对tracked只查根内路径，exit0且源码被报告覆盖。配置/manifest同类拒绝，独立另存正控通过。原AC01；T01/T03/T04；输入只读不变量剩余路径，非扫描扩面。 |

保留T02，重开T01/03/04，原r1可局部修复，不因第三次失败自动升界。真实实施树输入未改；所有硬链接/变异仅在评审自有临时副本。Category A未跑Rust整档，不发布Spec/ledger、不合入或清理树。

### Plan 777（2026-10-15，独立 final review R2 —— 历史）

审面 aaf70201110ed8afcfbbc6e1ccd99c4e82019982；**needs_fix / executing 0/6**。
旧例7/7、自测12/12、真实扫描/strict正控通过；补充矩阵3通过/2失败。
[R2报告和闭合表](attachments/777/review-r2/REVIEW.md)、[可重放补充矩阵](attachments/777/review-r2/supplemental.py)。

| id | 级别 | 缺口 |
|---|---|---|
| F777-R2-01 | high / blocking | 新生产跨根规则限制 ui 域，但 auto-ui 没有域映射；语言→外置auto-ui必选path实际新增后strict exit0。auto-man禁向与SDK合法对照正常。AC02，T02/T03/T04 |
| F777-R2-02 | high / blocking | --output根外直接放行，可覆盖本次已读取的外部path依赖Cargo.toml，exit0且输入hash变化。R1-03完整不变量未闭合；AC01，T01/T03/T04 |

R1-01/02/04/05本轮关闭；R1-03配置旧例关闭但外部输入只读仍partial；R1-06原误红关闭，修复后的生产目标映射缺口见R2-01。两次final失败，下轮work先补诊断与完整输入/目标、外部域矩阵，再修复提交送审；不把新缺口延期为已完成项。Category A未跑Rust整档；未发布Spec/ledger、未合入或清理树。

### Plan 777（2026-10-15，独立 final review R1 —— 历史）

本轮为合同内阻断，**needs_fix / executing 0/6**；不是允许延期的完成项。
原7项自测和真实仓正常扫描通过，不抵消独立反例。
细节、AC/task、原始输入/结果与修复方向见
[R1复审报告](attachments/777/review-r1/REVIEW.md)，修复继续使用lang-777/plan-777-dev。

| id | 级别 | 缺口 |
|---|---|---|
| F777-R1-01 | high / blocking | 多target依赖表复用最后一个table，Windows禁向边漏报、strict假绿 |
| F777-R1-02 | high / blocking | workspace继承path按member解析，合法UI依赖成unresolved、strict假绿 |
| F777-R1-03 | high / blocking | --output可覆盖本次审计的配置等输入；配置被JSON报告改写且exit 0 |
| F777-R1-04 | medium / blocking | optional合法边改成必选禁向边后，窄豁免按同名包对错误扩大 |
| F777-R1-05 | medium / blocking | AST/parser/Dialect、build调度与CLI迁移责任/退出阶段漏登 |
| F777-R1-06 | medium / blocking | external path一律必须optional的新规则无Design37依据，合法UI→独立SDK误红 |

保留既有稳定扫描/候选分类/豁免控制；修复全部问题、补永久反例与责任覆盖对账，
提交后重新独立review。Category A不跑Rust整档；未写canonical Spec/ledger、未合入归档或清理。

### Plan 773（2026-10-14，独立 final review R1 —— 已闭合）

历史实现已合入，当前独立验收 **needs_fix / executing 1/10**。以下是合同内阻断，
不是允许延期的完成项；正常 pilot 24/24 与协议测试 57/57 不抵消反例。
完整源码锚点、AC/task、原始输入/结果、修复方向见
[独立复审报告](attachments/773/review-r1/REVIEW.md)；修复树为 lang-773/plan-773-dev。

| id | 级别 | 缺口 |
|---|---|---|
| F-773-R1-01 | high / blocking | a2r 成功发射可满足 Error oracle，真实 CLI PASS/0 |
| F-773-R1-02 | high / blocking | 已接受的 adapter 观测和错误出口流断言静默忽略，IMPOSSIBLE 仍 PASS |
| F-773-R1-03 | high / blocking | snapshot FAIL 错误 BLOCKED actual 交接；成功路径消费者未消费实际 bytes |
| F-773-R1-04 | high / blocking | selector 全部执行后改 NOT_RUN；坏 adapter selector 未报合同 ERROR |
| F-773-R1-05 | high / blocking | out/json-out 覆盖 fixture/输入；输出域/父 reparse 链校验遗漏 |
| F-773-R1-06 | high / blocking | oracle sidecar bytes 漂移身份不变；compiler/parser/config/旧 report 核查未接线 |
| F-773-R1-07 | high / blocking | max_expanded_checks_per_run 仅定义，无加载/执行门；字节准入读取边界遗漏 |
| F-773-R1-08 | high / blocking | I/O 被归语言 run；嵌套 MultipleErrors 未完整递归，阶段/基础设施未独立观测 |
| F-773-R1-09 | medium / blocking | lint 缺 expected/ref resolve 仍 exit 0 |
| F-773-R1-10 | medium / blocking | pilot 聚合入口未在计划规定模块；tv filter 不包含 test_cases_tests |
| F-773-R1-11 | medium / blocking | legacy hash/context 对账、proposal 旧新 hash/diff/共享消费者/失败传播未齐 |

修复保留原 21 case/24 check 和既有 fence/strict schema 绿项；在同一树提供闭合表、
永久控制和新提交，再跑 §6 完整 final 门禁。未写 canonical Spec/ledger，未归档或清理。

**2026-10-14 闭合**：修复轮 commit 39e2ecafd（rebase 后 fed5c7842，git range-diff
等价）关闭 F-773-R1-01..11（闭合表见计划 §9）；R2 独立 final review pass，唯一
minor 发现转下表债务。canonical Spec/ledger 已沉淀，plan 归档。

| id | 级别 | 缺口 |
|---|---|---|
| F-773-R2-01 | low / 债务（fail-safe） | a2r project 模式两入口（transpile_rust_project Phase 2、transpile_rust_project_merged）仍把 parse 错误包成无名 AutoError::Msg → classify=Infrastructure→ERROR：方向安全（永不假 PASS）但 project-mode 强错误 oracle 不可满足（pilot 21 case 无 project-mode 负例，AC-04 不变量保持成立）。处置：Design 35 B 阶段或独立 fix；彻底修复需带模块路径上下文的类型化变体，非纯机械删压平。锚点 crates/auto-lang/src/trans/rust.rs；来源 R2 复审（计划 §9）。 |


### Plan 742（2026-10-14，第五次复审）

审面 `2174f0de2`，**needs_fix / executing 0/3**。R4-01具体旧例及20输入hash/值
对拍全部闭合；当前独立S10/Vue13/13通过，但完整实参借用仍有剩余缺口。
[review-r5报告与可重放输入](attachments/742/review-r5/REVIEW.md)。

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| F-742-R5-01 | medium / blocking / P2 | 表达式参数拆分与签名借用 | split_top_level_args对每个<增angles，把repository.choose(1 < 2, s)当一个实参，第二str参数漏&s；generate_api成功但实编E0308。true与2 > 1控制实编运行通过，wrapper include真实生成repository.rs。原AC02/04、T-1/T-2剩余缺口，连带T-3版本证据；区分比较操作符/真实泛型定界，保持位置/嵌套与声明参数类型解析，补永久实编对照。 | crates/auto-man/src/api_gen.rs:2792/3077；attachments/742/review-r5/cases/compare_less/compile.log |

当前矩阵24例23通过/1编译失败。daily5278/5278；tt5648 pass/1 timeout（plan707
在案同款，定向复跑1/1），不称首跑全绿；api_gen48通过。VM交互未验，不新增19场景门禁。
Upload/db候选和D-742-1仍原边界；历史闭合事实不因重开任务抹去。

### Plan 742（2026-10-14，第四次复审，历史）

审面 `2c40e1fe4`，**needs_fix / executing 0/3**。旧17例原样重放通过；
R3-01/02具体旧例闭合，独立S10及Vue13/13补齐前轮证据；完整模块身份仍未闭合。
当前报告与可重放输入/生成物：[review-r4](attachments/742/review-r4/REVIEW.md)。

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| F-742-R4-01 | medium / blocking / P2 | 标准库与companion模块身份 | qualify_a2r_std逐字符starts_with无左token/完整模块边界，把合法custom_a2r_std.ping()发射为crate::custom_auto_lang::a2r_std::ping()，public generate_api成功但实编E0433；同形custom.ping()控制通过。原AC02/04、T-1/T-2剩余缺口，连带T-3修复版本证据；按真实身份限定，补永久实编反例/控制，不采用名字黑名单。 | crates/auto-man/src/api_gen.rs:530；attachments/742/review-r4/cases/namespace_suffix/compile.log |

日常5277/5278（state lock F-762-R2同款99≠100，定向复跑1/1），tt5649/5649、
api_gen48项通过；不将日常首跑称全绿。VM标准驱动45秒未ready，交互未验，
不判产品故障，不新增固定19场景门禁。Upload/db候选与D-742-1保留既有范围。

### Plan 742（2026-10-14，第三次复审，历史）

修复提交 `8c9b2d3d9` 的 r2 十三例已精确重放通过，新增矩阵 oracle47项通过；
完整发射/借用不变量与必要联动仍未闭合，当前 **needs_fix / executing 0/3**。
报告、输入/生成物/实际编译运行与就绪限制见 [review-r3](attachments/742/review-r3/REVIEW.md)。

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| F-742-R3-01 | medium / blocking | placeholder 身份恢复 | qualify_a2r_std 插入marker时已限代码区，恢复时三个plain replace仍将合法str中的__AUTO_A2R_STD_*改成限定名；实际生成/编译/运行值错误。原字面量保持缺口未闭合；恢复须仅作用于真实插入身份/代码区。 | crates/auto-man/src/api_gen.rs:502-507；attachments/742/review-r3/cases/marker_literal/ |
| F-742-R3-02 | medium / blocking | 嵌套借用遍历 | outer(measure(s))的outer签名int、measure签名&str；borrow pass处理outer后跳过整个参数段，漏补内层&s，生成体E0308；直接measure(s)对照实编运行通过。原模块调用/嵌套实参需求剩余缺口，须逐层处理真实调用。 | crates/auto-man/src/api_gen.rs:2962/3022；attachments/742/review-r3/cases/nested_borrow/ |
| F-742-R3-03 | medium / work-owned blocking | T-3就绪与崩溃恢复证据 | work明示Vue/VM未完成却勾T-3、execution_done；S10存档只有setup/GET读回，没有创建、强杀/PID、下线、重启与同存储身份过程，不能签崩溃恢复通过。属于验证/申报缺口，未判Notes产品故障；同修复提交补齐必要oracle及可重放过程。 | docs/plans/742-api-handler-body-parity.md §3/§4.4；attachments/742/review-r3/work-handoff.md；s10-driven-transcript.log |

本轮入口已有承认未完成的必要oracle，因此作定向独立代码调查/重放，未重复完整final门禁周期。
r2旧例闭合事实保留；R2-01完整字面量/借用不变量仍partial，其余已验形态关闭。
work提出的db.rs旧regex候选本轮未独立复现，保留调查身份，不宣称确定故障或已解决。

### Plan 742（2026-10-13，第二次独立 final review，历史）

修复提交 `6d93cfdb7` 的原四字符串例和原 E0308 fixture 已关闭，r1 新增 dead-code
已清偿；但完整不变量未闭合，**本轮仍 needs_fix / executing**，不得作为可延期完成项。
报告、旧例闭合表和第二次失败诊断见 [review-r2](attachments/742/review-r2/REVIEW.md)。

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| F-742-R2-01 | high / blocking | 完整后处理链字面量保持 | qualifier 已有 mask，后续 borrow_string_module_call_args 仍整文件 find(marker)，把字符串 `crate::repository::take(value)` 改为含 `&value`，实编运行值错误。原 R1-01/02 完整不变量仍 partial；须按真实调用处理完整后处理链。 | crates/auto-man/src/api_gen.rs:2821；attachments/742/review-r2/cases/borrow_literal/ |
| F-742-R2-02 | medium / blocking | module binding 作用域 | 子块内 `var repository str` 被收为整个 endpoint 的 local，错误禁止前面外层 repository.ping() 限定化，E0423；去掉子块的对照通过。新修复回归；应按实际 binding/声明范围。 | crates/auto-man/src/api_gen.rs:2787/2713；attachments/742/review-r2/cases/scope_shadow/ |
| F-742-R2-03 | medium / blocking | handler 类型与出口矩阵 | ?Probe endpoint 返回 Option 变量被包装为 JsonResponse<Probe>，E0308；void 分支裸 return 发射 None 未转状态，任意 return 判据漏补 fallthrough，另报 ()≠StatusCode。原普通值 Result 样例已关闭但完整返回要求 partial；须覆盖类型/分支/尾出口矩阵。 | crates/auto-man/src/api_gen.rs:2545/4223；attachments/742/review-r2/cases/option_variable/；cases/void_branch/ |
| F-742-R2-04 | high / blocking | File 体入口遗漏 | 整文件模块限定 pass 移至 JSON 循环后，FileResponse handler 中 repository.path() 漏限定化，E0423；字符串取路径的 File 对照通过。新修复回归；迁移须逐体入口对账，Upload 同类循环尚未实测。 | crates/auto-man/src/api_gen.rs:3926/4226；attachments/742/review-r2/cases/file_module/ |

本轮日常5278/5278、trans5649/5649、api_gen46/46及check/格式均绿，不抵消稳定反例。
T-1/T-2/T-3 重开；Notes 当前联动证据未独立闭合，work 电池摘要 S10 提醒不等同
kill/restart 实录。下一次交接先提供完整链/入口/binding/出口诊断和覆盖调整，保留累计两轮失败。

### Plan 742（2026-10-13，独立 final review r1，历史）

以下 F-742-R1-* 为计划内验收失败，**不是允许延期的完成项**；742 已退回 executing。
当前闭合状态以 r2 表/报告为准：R1-01/02/03 具体旧例已通过，完整不变量 partial；R1-04 closed。
原始反例、实际生成物/实编运行结果及修复方向见 [复审报告](attachments/742/review-r1/REVIEW.md)。

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| F-742-R1-01 | high / blocking | a2r handler 体后处理 | List 构造降级与粘连语句分割扫描裸 Rust 文本：字符串 `List<int>.new([])` 被改成 `vec![]`，` } return` 同形字符串被拆开再包装，生成成功但 Rust 编译失败。按语法处理并以实编/值对拍锁行为；T-1/T-2，连带 T-3。 | crates/auto-lang/src/trans/rust.rs:775/813；attachments/742/review-r1/cases/ |
| F-742-R1-02 | high / blocking | companion module 限定化 | 有 repository companion 时业务字符串 `repository.filename` 被改为 `crate::repository::filename`，实编运行确认返回值变化。只改实际模块调用节点并保留字符串/局部绑定；T-1/T-2，连带 T-3。 | crates/auto-man/src/api_gen.rs:995；attachments/742/review-r1/generated-results.json |
| F-742-R1-03 | medium / blocking | 回归 oracle 与 handler 返回类型 | 现有742测试45项绿但自己的 update_note 返回 `Result<JsonResponse<Vec<_>>, StatusCode>`，体内 `return JsonResponse(docs)` 实编 E0308。修签名/值包装匹配并实际编译；D3 原始错误行/有效归因也待补，`== ==` 文本断言不足。原验收缺口，非全部返回问题的新回归归因。 | crates/auto-man/src/api_gen.rs:5449/4148；attachments/742/review-r1/original-fixture/compile.log |
| F-742-R1-04 | low / work-owned | 742 健康门 | 新增 NL 常量、旧 borrow_string_db_call_args_old 与替换调用后 wrap_inline_return 未使用，编译告警未清。删除废代码或证明必要使用；不扩大到存量告警。 | crates/auto-lang/src/trans/rust.rs:768；crates/auto-man/src/api_gen.rs:2568/2782 |
| D-742-1 | medium / explicit out-of-scope | 跨模块导入类型构造 | `use api: Note` 在 db/repository 模块出现 Note undefined，历史 Notes/742 已明确映射保留在 api.at 绕开并另案处理。本次补齐债务登记，未验证已解决，不得因入债务簿而视作修复完成。 | docs/plans/742-api-handler-body-parity.md §5；Notes NOTES-001 历史 T-04 记录 |

当轮不稳定观察（暂无证据归为742回归）：日常 plan707 wait test 超时，定向复跑通过；
tt 首跑 plan730 target matrix 409≠403，完整5649项复跑与定向复跑均通过。原始失败保留，
不把首跑改称全绿；后续如重复再分诊，不以此掩盖上述稳定反例。

### P762（2026-10-11，图表 Init 批量 flake 分诊——helper 判据遗留面）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| D-762-1 | medium | 测试载体驱动 helper 早退 | **`ui/dynamic.rs::drive_scheduler_to_quiescence` 的 `progressed` 判据不计"续跑片让出未完成"（`cpu.slices_run` 缺位）**——多片 Init 单调用确定性早退（761 tt 批量档 gallery 四路由 flake 在案；确定性复现钉子 plan437 `child_init_multi_slice_early_exit_and_completion_driving` 前半断言）。约 16 个调用点共享该暴露面（plan502 已自带外层完成态循环、plan437 本计划已修，其余裸调用点的多片 Init 在并行负载下理论可复现同类红）。清偿方向（须另行授权，PLAN-762 约定"改生产 helper 先修订确认"）：`progressed` 增计 `cpu.slices_run > 0` 与 `silent_done_transitions > 0`（对齐 `poll_frame_pump` 判据族），I/O 未就绪退出臂保持；修复时同步更新钉子前半断言（其注释已留指引）。生产帧泵不受影响（每帧重入天然推进让出片） | crates/auto-lang/src/ui/dynamic.rs:1556-1578；docs/plans/reports/762-chart-init-attribution.md（PLAN-762 worktree） |

### Plan 744（2026-10-13，fs.dir_names Rust 发射签名 parity）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P742-D9-SIG-01 | low / explicit | `fs.dir_names` 跨端映射 | VM 标准接口 `fs.dir_names` 在 Rust 发射中映射到 `a2r_std::fs::dir_names`。KNOWN-DEBT 396 的既有签名配对比较 `file.rs.at` 与 `a2r-std/fs.rs`，并非该命名空间函数的源码镜像，因此此实现以显式 allowlist 例外记录；AutoDown/Notes 双端应用门覆盖行为。若未来改为生成式 fs 镜像，应移除此例外并加入生成一致性验证。 | `stdlib/auto/fs.at`；`crates/auto-lang/src/trans/rust.rs`；`crates/auto-lang/src/vm/ffi/stdlib.rs`；`crates/a2r-std/src/fs.rs`；`crates/auto-lang/src/tests/a2r_std_signature_parity.rs` |

### P756（2026-10-10，网站文字修复复核：范围外 UI 观察）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P756-D1 | low | website SectionNav 手机目录 | 已有目录 toggle/list 在手机展开时呈 flex 横排，列表高且部分入口受限；本轮仅文字/待拍槽，未改目录。后续改为纵向展开，360/390 检查全部章节可达与标题遮挡 | website/.vitepress/theme/components/SectionNav.vue；reports/756-website-copy-review.md |
| P756-D2 | low | website v05 原图负载与阅读密度 | 已有桌面首图约5.2MB、发布页较长；本轮保留有效原图与内容。后续生成展示派生图并保留完整原图/来源，另复核手机滚动和章节密度 | website/public/desktop-showcase/02-desktop-dark.png；reports/756-website-copy-review.md |

### PG-MEM（2026-10-09，playground 全量示例走查实测登记——走查副产品）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| ~~PG-MEM-1~~ 已销账（PLAN-746，2026-10-09 交付 95c093001：VM 协作式截止+timeout_secs 默认 10s，全量走查 +11MB/挂起清零） | high | auto-playground /api/run 执行管控 | **run 接口无超时/取消——挂起执行永不终止并持续吃内存**（2026-10-09 实测：1343 示例串行走查后服务端 16MB→1434MB，其中 ~740MB 来自 5 个挂起示例各跑满客户端 90s 超时仍在服务端继续；批量结束后挂起任务继续增长到 1.77GB+ 仍不收敛；早前 8 并发批 20GB+ 同因）。挂起源三类：①`print(i, end=" ")` kwargs 形态触发 VM 高速缓冲膨胀（~3MB/s，think-python ch07 块 01/02 两围栏 +210/+348MB）——独立 VM 缺陷；②书摘真死循环（`for true {}`）；③已 #[ignore] 的 plan231 无限循环语料。清偿方向：run_handler 加执行超时（返回错误+丢弃任务），根治需 VM 燃料/取消机制 | crates/auto-playground/src/routes/run.rs:26（spawn_blocking 无超时）；crates/auto-lang/src/lib.rs:471（join unwrap）；scratch/playground-check/results_mem.json（逐示例内存曲线） |
| ~~PG-MEM-2~~ 已销账（PLAN-746：内建族 kwargs/Bina(Asn) 形态编译期拒绝） | low | VM print kwargs 形态 | **`print(x, end=" ")` 不报错反而挂起并以 ~3MB/s 膨胀**（应为编译期拒绝或忽略 kwargs）——块 01 `for i in 0..3 { print(i, end=" ") }` 90s 内 +210MB；块 02 同形态 +348MB。与 PG-MEM-1 的取消机制正交，属 codegen/内建签名校验缺口 | scratch/playground-check/results_mem.json [903][904]；think-python ch07-iteration 块 01/02 |
| ~~PG-MEM-3~~ 已销账（PLAN-746 T-04 归因修正：基线缓涨系挂起旋转窗口误判，挂起源消除后净增 +11MB≈工作集涨落，非泄露） | low | auto-playground 单进程基线 | **逐运行基线缓涨 ~1MB/示例**（148 条 >1MB，多为快成功运行，如 ch14-classes-functions 块 03/04 各 +33/+26MB/0.02s）——Windows 工作集不归还 + 每运行全局状态（惰性 native 注册/类型缓存）叠加；相比 PG-MEM-1 次要，单独 profiling 再定责 | scratch/playground-check/results_mem.json |

### P726（2026-10-02，复审登记的预存发现——非本计划引入）


| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P726-R1 | medium | book_listing 再生成工作流 | **裸 `cargo tb` 经 `generate_book_expected` 无条件改写外部书仓全部 expected 文件**（fs::write 恒写，非仅漂移项）——①破坏性：书仓在途 WIP（如 PLAN-715 期 ch06 编辑）会被当前转译器输出覆盖；②竞态：与对拍族同池跨进程并行，expected.rs 读写互踩致红集非确定（同克隆实测 7 红/16 红两采样，2026-10-02）；③新交互：PLAN-726 T-03 脏态守卫落地后，generate 改写使书仓变 M 脏 → 后续对拍全 skip（消息可归因，非静默）。清偿方向：generate 收编为显式 env 门工作流（如 AUTO_BOOK_REGEN=1）或改仅写漂移项+先备份 | crates/auto-lang/src/tests/book_listing_tests.rs generate_book_expected（fs::write 无条件）；726 §8 T-03 回执预存发现① |
| P726-R2 | low | desktop_protocol FFI 卫生 | **stage3.rs 内同名 Win32 函数双声明签名不一致**——K32GetProcessMemoryInfo（mem_ffi，isize 句柄）与 EnumWindows（两处，签名不同）跨 extern 块重复声明且类型不匹配，编译器持续告警；同 crate 同符号两种签名理论 ABI 风险（现均为 8 字节句柄/x64 实际无害）。PLAN-726 已把自家 OpenProcess 声明对齐 isize 形态规避新增告警；存量两处清偿=统一收敛到单一 FFI 声明模块 | crates/auto-lang/src/ui/desktop_protocol/stage3.rs:146-152（mem_ffi）与 :5418（EnumWindows）；cargo check 告警实录（726 §8 T-05 预存发现②） |
| REG-4 | ~~medium~~ → 已清偿（待 auto-os 合流） | kitchen-sink/schema 金样跨仓脱同步 | **schema_drift_fence / queue_coverage_drift_fence / docs_gen kitchen_sink_page_in_sync 三红族（2026-10-02 批量回归新红）**——根因=跨仓 auto-os commit `73d02b5`（Plan 717 "show all component examples"，2026-10-01 05:05）手改 widgets-gallery/src/front/pages/kitchen-sink.at 未走 `KITCHEN_SINK_UPDATE=1` 再生：时间线 0d5f5bf 重采样（09-30 14:21）→ 09-30 批量回执（10-01 00:20）三绿 → 73d02b5 手改 5h 后破红；auto-lang 窗口 c19b5351a..4614bd9df 零触 docs/components 与 schema 源；非 PLAN-726（stash 对照 pristine@17292c07e 同红，先于其 diff）。**PLAN-759 T-01（2026-10-11）已清偿**：①根因深化——非仅金样手改，Plan 717 四表同步整体欠账（别名/覆盖登记/render 臂皆缺，schema_drift_fence 的 P1 红长期遮蔽 P0 累积漂移）；②aura.at 手工补 12 别名+render_support 补 carousel/command fallback 臂+element_coverage 登记（auto-lang 986cc9392）；③金样经 AUTO_OS_ROOT 锚定 auto-os 独立 worktree 再生并提交（auto-os plan-759-dev 分支 b5a2333）——**待合流**：合回 auto-os main 后主检出/CI 的 kitchen_sink 围栏方绿（worktree 侧兄弟解析已绿） | auto-os worktree .wt/lang-759/auto-os@b5a2333（待合流）；schema_drift_baseline 刷新说明见 PLAN-759 执行记录；docs/plans/.last-batch-regression.json 2026-10-02 回执 |

### P723（2026-10-01，28应用图文介绍素材核查）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P723-D1 | medium | AutoTerm 当前本地 VM 拍摄 | 以现有auto.exe（SHA-256 d23bd5338d27259807eb31f5c3eea7457fbafdf7a0453bcfa692b82db22129de）运行auto-term app源码普通副本，run -r vm --merged，设置实际AUTOTERM_ENGINE_DLL后App.Tick仍报future_all/race: empty or invalid future list，窗口未产生有效会话，空图拒收。当前723使用2026-09-22已留存Rust原生验证图（素材commit6ff3bad0ff0f780e81e7c9c13af2f0b3f8902040）并公开说明日期/形态，AC-03真图成立；未声称当前VM功能通过。后续匹配工具链/真实App.Tick修复后重拍，不在网站任务改终端实现 | docs/reports/p723-capture-catalog.json auto-term；website/apps/demos/terminal/index.md；website/scripts/p723-capture-vm.py |

### P722（2026-10-01，网站 Apps 介绍复审）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P722-D1 | low | 网站应用开发画廊 | 网站已打包 registry 使用旧 ID（如012-stopwatch/025-dashboard），与现势源012-clock/025-sys-monitor不同；不以页面可挂载推断操作/后台覆盖。后续从源再生成画廊并逐项核验，禁止手改bundle。当前新介绍为静态分类且明确运行条件，未影响722必需验收；28候选后续素材/验证是批准设计，不计未完成实现 | Plan722；docs/specs/website/design/application-demos.md §4；docs/reports/p722-source-baseline.json（722 worktree/branch） |

### P716（2026-10-01，供③ 确认复核件降级挂账——plan_revision 2 用户裁定）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P716-D1 | low | auto-edit 矩阵 供③ 多跑复核 | **大文件卡死回归「确认复核件」未完成——多跑×3 环境阻断，018 登记保持**——auto-edit `desktop_mcp.py` 矩阵 6 次启动实录：MCP 端口 TOCTOU 死占×3（9247=ui_desktop.exe PID 2824 [auto-musk 域在跑 UI] LISTENING+孤儿 auto.exe 占 9248/9249；`pick_free_port` connect_ex 探测对 LISTENING 态误判空闲）+boot 瞬态×1+**app 楔死×2**（主进程存活但事件循环楔死：X9-ALIVE 心跳 ~90s 停+SYN_SENT→8018 挂起+MCP 监听套接字消失——18 PASS 后断连）。根因假说=712 r2 T-16 桌面轨 AppTick 泵断链残余族（形态吻合**未证实**——同二进制 01:5x 空闲时段健康推进 T1→T13 20min+，楔死与机器态相关非确定性）。供③ 语义=稳定性确认件（018 v2205 单跑 T17.2/17.3/17.8 已全绿），非新能力；本件（PLAN-716）三组主体交付与其零耦合。**清偿路径**：712 T-16..T-19 修复交付后或共栖负载空闲窗口期，重跑矩阵 ×3（AUTOUI_MCP_PORT 绕开 924x 带）——T17 全绿→018 注记销账；若楔死复现→供③ 转「复现，原诉求恢复」（m1-supply §17 语义）。018 登记位未回写（不假销账） | 主检出 docs/plans/716-m4-upstream-batch.md §10 Q-5+T-12 行实录；auto-edit specs/auto-edit/tests/desktop_mcp.py pick_free_port:47；018-m4-perf-unblock-and-budget-gate.md:341 供③ 定性 |

### P706 r2 收口批（2026-09-30，work 阶段定谳的非本回归缺陷另立记账）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P707-R1 | high | async http 直驱臂（e4） | **e4 `default_headers_reach_wire_on_plain_get` 确定性红（非环境红）**——`spawn_async_http_handle`/`spawn_async_http` 直驱三臂在独占测试进程内恒不到线：曾无限挂死整跑（2026-09-30 双 tf 现行实录，其一卡死 30+ 分钟），fix-test-stability 加 30s `recv_timeout` 定界后 30.0s 恒红实证。同机 plan705 e2e（`Http.post_json` 全链）与 plan707 SSE（真 TCP 分时帧）均绿 ⇒ 机器网络正常，**头号嫌疑=plan707 T-02 `submit_detached_client_job` 消息桥分离**（fire-and-forget 路径疑似不再派发直驱 job）。4f123a50e 曾把 `default_headers` 计入"预存红 4"以环境红定责——**误标**。修复归 plan707 域；修复前日常档带此红 + 30s 长尾在案（slow-timeout 120s 终止兜底，防挂死回归） | stdlib.rs e4 模块（default_headers 三臂）；4f123a50e 定责行；.config/nextest.toml slow-timeout |
| P706-D1 | medium | back-bridge call（merged 直调臂） | **probe_mtime merged 臂 release 载体 `done` 恒 false（挂起）为独立预存缺陷**——探针 widget 零 computed/memo，Init 弧 `probe_cases` back-bridge call 不完成；A/B 定谳：old-carrier c8f86ef92（pre-delta）release **同形红**（`done: false` 超时），修复 exe debug 全案绿 → release 特异的 back-bridge 调用面，非 706/plan047/705 delta 引入。清偿需 release 档 CALL/段驱动时序定位（debug canary 先爆掩蔽同窗） | auto-jade tests/probe_mtime.mjs；`p706-probe-mtime-rel.log` vs `p706-probe-mtime-oldrel.log` vs `p706-probe-mtime-dbg.log`（组目录 .wt/lang-706/） |
| P706-D2 | low | auto-jade e2e harness（消费方仓） | **vue 轨 Playwright e2e `快速打开` menubar 弹层点击预存 flaky**——元素反复 detach → click 重试至 240s 超时；双载体统计同 flaky（old c8f86ef92 2/4 pass / new 载体 1/4 pass，无区分度）⇒ 非本仓 delta 回归；gen/front/vue 为共享陈旧产物（前端非变量）。清偿归属 auto-jade harness 加固（force-click/动画等待/焦点稳定），不在 auto-lang | auto-jade e2e/matrix.spec.ts:632 waitButtonIn click；`e2e-old-run1..3.log`/`e2e-77d05-run*.log`（组目录） |
| P706-D3 | low | widgets-gallery VM 臂侧栏导航 | **sidebar 连按导航偶发失灵（双载体同）**——MCP press 后路由不切（old-carrier 2 连按后滞留 / new 载体同现），press 间页面重挂载期 MCP 响应可 >10s；四页收口经 press→fixture 双通道重试达成。机制未查（疑页面重建期 press 竞态），消费面仅探针脚本 idiomatic 影响向 | `.wt/lang-706/gallery-spot*.log`；widgets-gallery src/front/app.at routes |

| P706-D4 | medium | plan705 e2e 门禁（tf 并行池） | **plan705 e2e 探针裸 `#[test]` 入 tf 全量池→套件挂起风险**——`plan705_e2e_deadline_cancels_parked_and_reclaims` 绑定固定端口 18511/18512+全局 env 变更（AUTO_HTTP_REQUEST_TIMEOUT_MS），tf 并行 run 实测 >62min 挂起（隔离 <3min 绿）；其自家计划 §6 明示真 TCP e2e 应入 `test-http-e2e` 门/th 串行池。706 r2 复审按 `-E` 排除后收口（单测复证在案）。清偿=cfg 门收编 th 串行池（705 域治理，随 705 系后续档） | crates/auto-lang/src/tests/plan705_spike_tests.rs:711；.wt/lang-706/tf-review-full.log vs 隔离复跑记录 |

### P708（2026-09-29，实施方案审查：待核实风险）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P708-R1 | high | outlet memo 失效 | preview/nav 等宿主局部状态未明确纳入 outlet 产物的失效纪律；UI 标脏仍可能命中旧产物。本次仅静态检查，未实机复现。缺省扩大前须验证 memo 开/关行为一致；登记风险不表示验收通过 | aura_view_builder.rs:4387/5292；renderer.rs:17214；reports/708-design-review.md R708-05 |
| P708-R2 | high | UI 连续占用 | CPU handler/resume、computed、冷态模板构建与 layout/draw 仍可同步占用 UI；702 parked 与延迟 Init 不提供 CPU 时间片。10–30s 具体归因待 T-00 分段实测；不得以首帧截图代替加载期间交互验收 | vm/engine.rs:2331/2513；components/filetree.at:39；reports/708-design-review.md R708-01/02/07 |

### P683（2026-09-22，Plan 683 rq-remote-renderer 方案 2 执行登记）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P683-D1 | low | remote wire v2 | **mesh/canvas 原语 v2 词汇面外**（G2 词汇表未列；tiny_skia `layer.primitives` 位图降级承接未实施）——试点三例无 canvas 面，首个 canvas 应用上 remote 时需 Path 序列化或位图降级（T-01 勘定登记） | headless.rs lower_layers_v2 观测臂；设计档 rq-remote-renderer §4 |
| P683-D2 | low | remote 降格 | **Transform 旋转/剪切矩阵元不可达**——iced `Transformation` 未公开矩阵元（仅 scale_factor/translation），v2 降格只产轴对齐 [s,0,0,s,tx,ty]；旋转内容（canvas 旋转动画等）remote 面暂缺 | headless.rs lower_text_v2 近似臂观测 |
| P683-D3 | low | remote 图像 | **svg 图像（tiny_skia Image::Vector）降格省略**——v1/v2 词汇 src 均为位图通道；svg 组件经 lucide 栅格化外的直引形态需 src 词汇扩展或宿主侧 svg 栅格化 | headless.rs lower_image_v2 Vector 臂观测 |
| P683-D4 | low | daemon 重放 | **shadow blur 无 canvas 原语**——v2 wire 携带 ShadowSpec 全参，daemon 重放为偏移半透明垫层（无 blur 扩散；alpha 按有无 blur 稀释）——观感近似，004 卡面 shadow-sm 实测可接受 | broker_surface.rs paint_shadow_scrim |
| P683-D5 | low | remote 环境注记 | **已销号（PLAN-690 T-07 自愈臂落地）**——daemon `WindowResized` 0x0 守卫：零尺寸（最小化路径）不向 app 转发、基线尺寸不动（恢复期假空白根除），真实尺寸恢复 resize 自然同步；管道环 p690 测试③断言绿。原走查恢复臂诉求由守卫替代 | PLAN-690 commit（rqhost.rs 守卫 + p690 测试） |
| P683-D6 | low | remote IME | **大部销号（PLAN-690 G1）**——中文 IME 组合/候选定位实机已验：组合串+候选窗在 daemon 窗内按 App 焦点框定位可见（录证 `docs/plans/reports/p690-ime-walkthrough/`），enable 下行/定位/上屏通道全链在档。**残面**：物理 IME「组合→上屏」连续实机段（commit 串经子类桥入值）在多会话争焦窗下未录成（前台锁拒合成注入；FG-FAIL 留痕），桥→上行→入值段由管道环 p690 测试覆盖（同路径构造性等价），留一键复核（安静窗内 003 remote 走查脚本即验）。**694 T-04 对账注记（PLAN-697 AC-04）**：一键复核在 694 走查期再次因环境竞夺未录成（⛔ 阻塞在案，非状态翻转）；694 复审裁定管道环=协议级等价，残面降级为可选复核——行状态维持"大部销号+残面在案"不变 | PLAN-690 win_ime.rs 子类桥 + 走查录证；plan 690 待澄清②；694 T-04/复审对账（PLAN-697 刷新） |
### P684（2026-09-22，Plan 684 gallery 示例修复批 work 执行登记）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P684-D1 | low | 027 back API | **vue 轨写操作无后端端点**——rev7 只做了读面（fs_list/fs_home/fs_drives）；重命名/粘贴/新建/删除在 vue 轨统一守卫提示「写操作仅在 VM 轨可用」。后端加写端点（fs_rename/fs_mkdir/fs_delete/fs_copy 契约+impl）即可让 gallery 内嵌全功能，形态沿用 thin 契约纪律 | examples/ui/027-file-manager/src/back/api.at；src/front/app.at 写守卫四处 |
| P684-D2 | low | 027 媒体面 | **vue 轨图片缩略图缺失**——image.thumb 为 VM 轨媒体管线专属（256px rendition 渐进浮现），vue 轨条目 thumb_src 恒 ""，网格视图回落 FileIcon。补齐需后端缩略图端点或 media 路由跨轨化 | examples/ui/027-file-manager/src/front/app.at NavTo vue 分支 thumb_src:"" |
### P693（2026-09-23，Plan 693 native-exe-tri-mode work 执行登记）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P693-D1 | low | a2r 生成物存量 | **rust-workspace 既有 member 的生成 Cargo.toml 仍含 `ui-gpui = ["auto-lang/ui-gpui"]` 行**（PLAN-691 移除 feature 前生成）——存量 member 重复 resolve 即败（fresh 生成已被本计划生成器根修）；各 member 下次 `auto build -r rust` 重生成自然收敛，禁手工清（生成物 never-track） | rust_ui.rs generate_cargo_toml（已修）；主检出 examples/rust-workspace/011-calculator 等存量 |
| ~~P693-D2~~ | medium | desktop 接入跨仓配对 | **已销号（PLAN-698 T-04，2026-09-23）**——形态勘定=子进程（库形态被 winit Windows 单事件循环结构性否决，RecreationAttempt 实锤）；`spawn_desktop_daemon` 孵化 `auto rqhost --pipe autodesk-rqhost-desktop-<pid>` + AUTO_DESKTOP_ENDPOINT env 注册表发布（命名裁定定稿）；003 converter.exe 全环录证（adopt→开窗→v2 帧→EOF 回收→末窗自退，reports/p698-batch/T04-desktop-pairing.md）。SD-04 落 ui/overview.md；WM 深度集成仍归 auto-os 侧后续 | renderer.rs run_session Desktop 臂；rqhost.rs spawn_desktop_daemon；desktop.ps1 |
| P693-D3 | low | a2r 测试漂移 | **`merged_api_client_crud_fallback_for_uncovered_endpoints` 预存红勘定新增**（不在既有已知红清单）——测试期望旧 CRUD 兜底形（`static API_DATA` + `-> Vec<Value>`），实发为 PLAN-681 route A `api_impl` 伴随模块形；base rust_ui.rs 外科对照同败（与本计划 diff 零交集）。修 = 测试期望随 route A 形更新，归 PLAN-681 线或独立 L0 | rust_ui.rs:4813 测试 vs generate_merged_api_client route A 臂 |

### PLAN-698（2026-09-23，Plan 698 desktop-substrate-hardening-batch work 执行登记）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P698-D1 | low | submenu 浮动式残余 | **像素级确认被 D5 screenshot 通道阻塞**——任意 menubar 开态 autoui_screenshot 10s 超时（基线零改动同现=通道级预存，与浮动/内联形态无关，判位留痕 T03 工件）；浮动面板截图验证待 D5 清偿后补一轮。交互细节：子面板开态点击=项动作+菜单关闭并存（shadcn 语义可接受但不精细）；hover 换子菜单归 P695-D1 键盘/hover 导航批 | popover.rs Panel::overlay；reports/p698-batch/T03-submenu-floating.md |
| P698-D2 | low | desktop 端点生命周期/接线 | **daemon 子进程与宿主无级联**（Windows Job 对象挂接缺——宿主强杀后 daemon 按末窗语义存活，零窗常驻）；注册表 launch 面尚未消费 AUTO_DESKTOP_ENDPOINT（env 发布就绪，launcher 自动带 `--desktop-endpoint` 拉起 a2r exe 归 auto-os shell 线）；虚拟窗内嵌/键面深集成归 P694-D2 | renderer.rs run_session Desktop 臂；desktop.ps1 |

## PLAN-692 债务候选（2026-09-23，W-2/W-1 走查批）

1. ~~**ui-cache 键缺生成器版本（infra，高优先）**~~：**已销号（PLAN-698 T-01，2026-09-23）**——生成器指纹进缓存键（build.rs hash src/ui_gen/** → AUTO_UI_GEN_FINGERPRINT；UICache.generator_fingerprint 不匹配整缓存失效重签，VERSION 1→2 迁移弃旧）；692 W-1 场景实机回归绿（改生成器→自动失效重生成，免手工清）。入库评估=生成数据注记落 SD-01（runtime/overview.md），入库策略不阻塞。（锚点：ui_cache.rs；build.rs）
2. **popover 选中后不自动关闭**：Combobox 选中候选项后 popover 保持打开（shadcn 官方为选中即关）。需 popover open 状态绑定 + CommandItem @select 联动关闭。
3. **VM(iced) 臂 command 家族未实现**：八 command 元素 `iced: none` 维持——VM 臂渲染降级。接线（含 `size` prop 的 iced scrollable 宽度）另立。
4. **reka sizes 初始测量 18px 下限（观察项）**：本仓环境下 ScrollArea thumb 长度常命中 reka getThumbSize 的 18px 下限（A/B 证实与实现无关；拖拽数学内部自洽，仅视觉比例偏小）。
5. **脚手架 h1-h6 基础 margin 内联隐患**：基础样式给 h1-h6 的 mt/mb 对"内联进 flex 行"的标题同类泄漏（PLAN-692 W-3 实证一处）；其余位置待观察，出现即补 m-0。

### P694（2026-09-23，Plan 694 desktop-dogfood work 执行登记）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| ~~P694-D1~~ | medium | 桌面宿主稳定性 | **已销号（PLAN-697，2026-09-23 外因结案）**——勘定归因档案 `docs/plans/reports/p697-stability/attribution.md`：机器级外因（内核 bugcheck 三日三蓝屏 0x9F/0x1A/0xA + GPU TDR 族；走查窗口 System Event 6008 = 09-23 10:59:12 非正常关机实锤），蓝屏瞬时吞进程 = 无 panic 无错误行无 WER 应用崩溃，与观测签名逐项吻合。嫌疑面 back-proxy lazy-start/media 供给/inproc panic 边界经 13 轮复现矩阵（基线窗口化×5+全屏×2+禁A×2+禁B×2+他App×2 全绿零死亡，嫌疑面点火实证）+ WER 零宿主崩溃记录三重排除。观测加固落地：ui_desktop 宿主 `[ui-desktop] start/alive/exit` 足迹桩 + panic 钩子（死亡判位表在档案；CLI 路径 X9 形制已在）；对照缝 AUTO_NO_BACK_PROXY/AUTO_NO_NATIVE_MEDIA（勘定器械，生产零影响）。残面=机器稳定性本身（GPU 驱动/内核，非本仓代码面） | 归因档案 p697-stability/；examples/ui_desktop.rs 足迹桩；back_provision.rs 对照缝 |
| P694-D2 | low | 桌面 shell 输入面（VM 轨） | **launcher 全量列表导航在 VM 轨不可用**——搜索框键入（物理字符派发为 `key_<char>` VM 事件，input widget 不收 CharTyped）、滚轮滚动、方向键（Named 键不路由至 bind 表）三路实测均不通（028-launcher overlay）；行击直点正常。本计划以 recent 存储夹具绕行完成发现面录证；shell 侧输入路由修复归 auto-os/shell 线（本计划非目标） | 028-launcher overlay；session.rs 键盘路由（key_<char> 派发臂）；walkthrough 走查留痕 docs/plans/reports/p694-dogfood/ |

### P695（2026-09-23，Plan 695 menubar-widgets-batch work 执行登记）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P695-D1 | low | menubar 键盘面 | **方向键/Enter 键盘导航未实现**（T-08 时间盒裁定）——需 iced 焦点基建（逐项 focus 节点 + 键盘订阅 + 索引态进 MENUBAR_OPEN 注册表扩展），Esc 关闭已走 Popover 既有捕获（AC-04 最小集满足）。实施时对齐 shadcn：↑↓ 移项 / → 进 submenu / ← 回父级 / Enter 激活 | convert_menubar_component；menubar-snapshot.md PLAN-695 扩注 |
| ~~P695-D2~~ | medium | VM submenu 浮动式 | **已销号（PLAN-698 T-03，2026-09-23 翻案 T-11）**——真因勘定=iced 0.14 官方嵌套协议（overlay::Nested 递归 Overlay::overlay 钩子）未实现，嵌套 Popover overlay 永不注册；Panel::overlay 收集钩子落地（绝对坐标零平移）+ 视图臂浮动恢复（RightTop），内联降为 AUTO_MENU_SUBMENU_INLINE=1 降级路径。契约单测+快照+全程零死亡佐证；残余（像素截图确认被 D5 通道阻塞+交互细节）转 P698-D1 | popover.rs Panel::overlay；aura_view_builder 浮动臂；reports/p698-batch/T03-submenu-floating.md |
| P695-D3 | low | autoui-verifier × menubar | **MCP 合成指针事件 × hover-switch 干扰**——合成 press 的指针位移穿过被包裹 trigger 触发非预期 toggle，菜单开合状态在 MCP 驱动下呈非确定（真实鼠标语义不受影响）；autoui-verifier 对 menubar 的状态断言须容忍切换抖动或改坐标无关派发（menubar-snapshot.md 扩注已记） | aura_view_builder MouseArea 包裹臂；T-11 走查实录 |
| P695-D4 | low | gallery golden | **已销号（fold 门内完成，25cb53fa7）**——基线重基线落定（理由随提交：auto-os master 演进 + menubar.at 语料定稿），复跑对账绿（1108s exit 0） | crates/auto-lang/tests/fixtures/gallery_vue_golden.txt |
| P695-D5 | low | auto-edit 截图通道 | **auto-edit VM 臂截图与 1s 状态栏 Tick 争用（预存特征）**——无菜单态 screenshot 亦恒超时，AC-06 对照截图不可得；可读性由 token 断言链（bg-popover light=白/popover-foreground=墨）+ 快照结构验证 + probe_menu.py 承载。修复归 041/render 时序线 | tests/probe_menu.py（exit 0 两轮）；T-13 走查实录 |
| P695-D6 | low | gallery Vue 臂活体 | **widgets-gallery Vue 臂活体走查环境受阻**——worktree 无 front workspace/node_modules，`auto run`（vue）宿主窗不自动起 vite（3024 恒 000）。unblock：宿主窗交互启动 web 或主检出跑 692 同款全量再生成流程。SFC 发射面已由 p695 vue 单测 + gallery_properties schema 符合门 + fold 前 gallery_golden 确定性覆盖 | T-11 执行记录；.auto/ui-cache.json（合并后须再生） |

### P696（2026-09-23，Plan 696 HTTP runtime hardening 复审遗漏/延期扫描）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| ~~P696-D1~~ | medium | VM pubsub / publisher SSE | **已销号（PLAN-698 T-02，2026-09-23）**——bus.subscribe 转真运行面（案①进程内 iterator 注册表：EVENT_BUS broadcast::channel(256) 镜像生成 events.rs + 转发线程 + AsyncHttpStream 臂，696 回收语义沿用）；POST publisher 臂 publish_post_broadcast（Typing/New{Type} 对齐 api_gen，has_sse 门控经 record_api_return_type 新侧信道）；017 VM 臂全环录证（SSE 帧与 Axum 形态逐字节一致 + 带外 POST typing UI 渲染 typing 指示）。§8.1 落表+seam 注记划线 | stdlib.rs shim_bus_subscribe/EVENT_BUS；http_server.rs publish_post_broadcast；reports/p698-batch/T02-vm-bus-subscribe.md |
| P696-D2 | low | VM HTTP 生命周期 | **VM `#[api]` listener 尚无 graceful shutdown API**——本文 §7.3 只记录目标行为；本计划落实了 body/SSE producer 与断连连接任务的回收，不包含 Ctrl+C/SIGTERM 停止 accept、排空活跃连接的服务级接口。后续实现时需定义关闭信号、listener 停止和活跃连接排空契约。 | `docs/specs/stdlib/design/http-server.md` §7.3/§8.1；`crates/auto-lang/src/vm/ffi/http_server.rs` |

### P701（2026-09-25，Plan 701 供料包复审遗漏/延期扫描）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P701-D1 | medium | VM i64 算术面 | **.at 层 TAG_I64 操作数的算术解码错位**——`time.now_ms()/1000` 实测归 0（DIV 臂按 i32 解码 TAG_I64 nv；SUB 等同疑）；now_ms 全宽值在 nv 栈/unified print/桥面（nv_to_pub_value 已补臂）正确，唯 .at 内算术不可用。下游 bench「.at 内差值形」的前置清偿件（平台级，另件）；工作期探针 #[ignore] 留档 | tests/plan701_supply_probes.rs `vm_time_now_ms_agrees_with_now_sec_at_level`；specs/auto-lang/vm/design/time-natives.md 桥面节 |
| P701-D2 | low | trans JS 轨 | **JS 轨 print 模块内遮蔽（预存运行期边界）**——javascript.rs 维持裸 `console.log`（JS golden 字面断言，改道已回退 c9901f762）；store `console` 字段模块内在 JS 轨运行期同形遮蔽，无 TS2339 编译面。SD-03 已改口注记；如需清偿随 JS golden 重基线一并 | crates/auto-lang/src/trans/javascript.rs:427；specs/auto-lang/ui/design/vue-use-fn-emission.md strict-TS 节 |

### P702（2026-09-25，Plan 702 ui-handler-async work 执行登记）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P702-D1 | low | busy 标志 .at 查询面 | **`__busy_handlers` 镜像仅宿主读路径可查**——根态运行期追加字段不在声明字段表，MCP read_all_state 不枚举；.at 编译期 GET_FIELD 按静态 field_idx 对运行期字段不可达。".at 原生查询"（如 `.store.__busy_handlers.len()`）需合成期注入保留字段，等真实查询需求立项（重入忽略行为本身不依赖该面） | vm_bridge.rs sync_busy_flag；plan §T-04 口径偏差注 |
| P702-D2 | low | 释放档全量红 | **`cargo test --release -p auto-lang` 非维护门**——base 上即有 2 处 tests/ 编译 rot（本计划顺带修复：headless `()` Renderer 运行期门→编译期门、osconfig_integration photo_root 漏改）+ ~254 档位环境红（全部同名测在 tf debug 全档绿）。release 档红册清点/维护归属后续档位治理 | release_full3.log 分诊；tf_full2.log 5700/5710（10 红全预存在册） |
| P702-D3 | low | CPU-bound handler | **段驱动无抢占**——CPU-bound handler 仍占满一次 update 的 10M 步预算（WARN 后段中止），UI 冻结面在；裁定建议=ui_lint+BudgetExhausted 段切两步走（决策工件 docs/design/34 §Q2，待用户裁定后另立计划） | drive_handler_segment budget 臂；Design 34 |
| P702-D4 | low | musk 人在环走查 | **E7 原始事故端到端（PickFolder 原生对话框滞留>60s 后选择）留人工走查**——机制面已由探针 032 同驱动路径全链证实（park/交互/resume/落账 + 零忙等超时）；musk 腿需 auth/daemon 栈 + 人在环对话框操作。复跑手册 docs/plans/evidence/plan702/README.md | evidence/plan702/README.md musk 节 |

### CLEANUP（2026-09-27，主检出清理：fix-music-slim 弃置裁定登记）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| CL-1 | low | media scan 协议瘦身（P041-D6 残件） | **fix-music-slim 分支整支弃置（复核否决，非合并）**——c60eeaf56（瘦身：base 顶层一发+stream 相对路径，退役 url/audio_url/video_url/name/rel_dir）文本可合但有双臂硬伤：① rust 臂发射器 `auto-man/src/api_gen.rs:1789` 无 base/stream（相对 url 旧形），合入后 020 默认形态（`api:"rust"`）`media_base+stream` 拼空串播放死；② rel_dir 退役破 030-video-player（playlist.at:92 按 rel_dir 分组；共享发射器 back_proxy 服务画廊嵌入臂，"前端零消费实证"只覆盖 020）。其动机（to_value 大体转换上限疑虑）已由 PLAN-042 e7efcaa28 幂等根修+ScanProbe 回归钉实质消解。**复活前置件**（=一个 L1 计划）：双臂发射器同步出 base+stream（rust 臂 base=""同源相对；proxy 臂 base=绝对 origin+apps 前缀）+030 rel_dir 保留或迁移+两臂测试面+spec SD-02 契约行同步（overview.md:867/871）。弃置提交 SHA（gc 前可恢复）：c60eeaf56（瘦身本体）/f0bcd6e42（wip 调试桩+本机 media_root 路径，不具合入价值） | crates/auto-man/src/api_gen.rs:1789；crates/auto-lang/src/back_proxy.rs media_scan；examples/ui/030-video-player/src/front/playlist.at:92；docs/specs/auto-lang/ui/overview.md §SD-02 |


## 首次批量回归（/auto-plan:regress）新发现预存红登记（2026-09-30，PLAN-710 merge 触发首跑）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| REG-1 | low | book listing 档 | **book_ch06_09 / book_ch09_02 预存红**——首次 `cargo tb` 批量腿暴露；基线检出（c80887ab7，710 落地前）单跑复现同红=预存非 710 回归（golden 漂移候选，修复归 book 域另档） | .tb-full.log 首跑；fix-regress-attr-p710 基线复跑 |
| REG-2 | low | ffi_dual 批量档 | **ffi_dual_019_dep_layout_invariants 批量负载 flake**——tf 批量（5921 并行）红、pre/post-710 双基线单跑均绿（3.27s/2.97s）→ 并行负载态 flake 非 710 回归；复现窗口=全档并行期，后续批量跑观察复现率 | .tf-full.log 首跑；双基线隔离复跑在案 |
| REG-3 | low | app_registry 档（scan/launch） | **共享 target 撞名环境态红**——`convention_native_exe` 候选面含仓根共享 `target/<build>/<name>.exe`，examples/ui/041-auto-edit（name=auto-edit）与他会话在主检出 target/debug 建的 a2r 工作区产物 auto-edit.exe（PLAN-021/r3 系 corpus/复验构建，76MB@2026-09-30T20:16）撞名→exe 背书判定翻转→按 PLAN-694 语义退出 C 档策展钉面（scan 19 vs 20 红+launch 改走 exe 臂超时红）。归因实证：artifact 改名隔离后 26/26 全绿、复位后复现；非窗口内任何计划代码回归（7fcf913eb..HEAD 零提交触 app_registry/examples）。脆弱面=测试设计（共享 target 候选过宽+应用/示例同名），修复候选=共享 target 候选剔除或策展测试对 exe 背书噪音隔离——归 ui 域另档； artifact 在场期间批量跑按本条豁免 | 改名隔离复跑收据（2026-09-30 p714-regress，26/26）；convention_native_exe 源码面 app_registry.rs:162-200 |
| REG-1b | low | book listing 档 | **REG-1 同族欠账注记**——ch02_05/ch03_08/ch06_05/ch06_06/ch06_08 五枚与 REG-1（ch06_09/ch09_02）同签名（`aborting due to N previous errors` parse 形）同族：输入 main.at 均为 book 仓已提交态（WIP 仅 expected.rs 再生面）、auto-lang 窗口 7fcf913eb..HEAD 零 parser/lexer/依赖变更（Cargo.lock 零 diff）→ 解析行为不可能新变=covered_commit 时已在案，上批收据 known_reds_seen 欠录 5 枚（tb 腿红清单未全录——本批补全）。修复归 book 域另档同 REG-1 | .tb-full.log 七枚同签名核验；book 仓 git status（WIP=expected.rs only）+Cargo.lock 窗口零 diff 实证 |

## PLAN-715 批量回归登记（2026-09-30，收据 a984834a2）

- **并行负载序敏感 flake ×2（新登记）**：`ffi_dual_019_dep_layout_invariants`（tf 档）、`plan502_m3_layout_geometry_e2e`（tt/tb 档）——批量全档并行跑偶发红，隔离单测与整族隔离均稳定绿（ffi_dual 23/23×2 轮）；与 p053 族已登记的"并行负载序敏感——隔离可绿"同类。无语义归因（窗口内测试文件与被测模块无对应改动）。处置：批量档观察名单，若频率上升再立项查并发交互。
- **book_listing 外部书仓敏感性（登记观察）**：`tests/book_listing_tests::*`（tb 档，ch02_05/ch03_08/ch06_05/ch06_06/ch06_08/ch06_09/ch09_02）输入源为外部兄弟仓 `D:/autostack/book/rust/listings` 的实时内容——该书仓在途编辑（d7a71a7 重生成金样 + ch06 金样未提交 WIP）期间这批测试确定性红，随书仓落定自然收敛。本仓窗口对该路径零改动；book 仓编辑会话应在落定后复跑 `cargo tb book_listing` 确认。
- 既有基线沿用：712 §10② master 14 红族（p053×4/p054×2/plan606/desktop_protocol/iced renderer/e4/plan707/app_registry×2）本轮复现一致（native_gate 本轮未现=成员漂移）；a2vue_desktop 金样=4f123a50e 在案；plan484 streaming=711 §10 在案。

## 批量回归登记（2026-10-20，收据 covered 817，续 815 批）

- **state_file 并发对并行负载 flake ×2（新登记，观察名单）**：`state_file::tests::concurrent_atomic_writes_never_tear` / `lock_serializes_critical_sections`——tf 批量并行池红（0.207s/0.330s），solo 3 轮全绿（0.7-0.9s）；`state_file.rs` 在覆盖窗口 `2772c8012..5594158a4` 零提交（PLAN-044 远古模块，无计划归属）。与 REG-2/THR-D4（ffi_dual_019、plan502_m3）同类并行负载序敏感；处置=批量档观察名单，频率上升再立项。本批 ffi_dual_019 复现一次（同签名：池红 2.98s/solo 绿 3.56s，REG-2 在案）。
- **tt 首 fail-fast 截断注记**：nextest 现行为默认 fail-fast，`cargo tt` 首轮被已知 plan484 charts flake（812 收据 known_reds_seen 同族，solo 3× 绿）在 2237/5685 截断；完整轮须 `--no-fail-fast`（本批 tf/tt 完整轮均带）。后续批量跑建议直接带该旗。


### PLAN-721 批（2026-10-01，用户裁定「app 修改到此为止」余题登记）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P725-R1 | medium | 帧管线单帧单建的自动化回归守卫（PLAN-725 复审 P725-R1） | builds=1 断言与 MCP 快照等价对拍未自动化——现行证据=在仓双态谱 JSONL（56/56 typed 帧 builds=1）+可复跑脚本 ladder.py（AUTO_FRAME_BENCH 门控探针在库）；CI 时态守卫需 headless iced-session+MCP 测试基建（现仓无此 harness——musk/renderer 轨测试均不驱动 view() 全路径）。下游帧档（type_latency）为第二道语义守卫。 | docs/plans/evidence/725/T-00-survey.md §2；plan725 §9 复审记录 |
| P725-R2 | low | 键入载荷退役的计数断言面（PLAN-725 复审 P725-R2） | 1MB clone 计数断言未自动化——MCP 驱动走模型层直写不触发 on_change 闭包（实测约束，s1 探针全程 0）；谓词决策已单测（input_payload_consumed_contract）；真实键盘路径的诊断面=s1 分段探针（在库）。 | plan725 §9 复审记录；SD-01 §3 |
| P721-R1 | high | T-19 读侧机理（暂停回弹根因末环） | **PLAN-725 关联注记（2026-10-02）**：帧管线增量件 T-00④ 读侧一致性核查——MCP 驱动键入谱（[P725-FRAME] 分段，30 键×3 档）未现形相邻构建同 binding 读值漂移证据（编辑路径负载面）；机理定谳入口不变，仍在 T-19。增量缓存正确性纪律遵守=frozen⑤（本件零「跳过重解析」快道引入——T-03 memo 扩面裁定不扩）。 |
下行 epoch 单调门只挡「世代回退」子类；桌面实测回弹写来自 **OnTime 触发的全新构建烤回 paused=false**（handler 两次写均 false、同一 binding 相邻构建读值不稳定）——读侧世界分裂/陈旧 memo 回放机理待定谳。复现即现形：`AUTO_SCHED_DIAG=1` 桌面跑 030 点暂停看 `video_build` 行。 | evidence/721/apptick-verdict.md 结论二；desktop-721g.log |
| P721-R2 | medium | T-11 播控条布局塌缩 | col_right 438↔658 进程级翻转非确定性源未定谳（712-r2 登记态原样移交）。定谳入口=进程内双构建比对 + builder 侧 HashMap 遍历审计（style 层 Vec 面已初查非嫌疑）。 | 归档 712 §10①；layout_tests.rs p712 探针族 |
| P721-R3 | medium | 030 seek 派发被 arity 守卫跳过 | 用户实机取证（030-standalone4.log 07:15）：进度条点击/拖拽 → `[VM-ARITY] Controls.SeekFraction declares 1 param(s) but dispatch supplies 2 — skipping` ×6——seek 完全失效。疑拖拽事件路径多带一参（712 T-12 `$0` 剥离同域）。 | 030 controls.at SeekFraction 绑定；plan-576 D4 守卫 |
| P721-R4 | medium | 验收通道注入静默丢 | desktop-721i 实例 handler inject 排队后零派发（g/h 同代码正常）——registry_id 窗口反查在窗重用/多实例下疑 miss；inject 臂 `let _` 吞错无日志面。验收通道可靠性债。 | renderer.rs apply_desktop_injects Handler 臂 |
| P721-R5 | low | 独立窗 ok=true 自退（seek 后） | 030 独立轨在用户 seek 交互后 `vm interpreter returned ok=true` 优雅退出（无 wgpu 告警，非 712 T-07 press 死因；用户主动关窗不可排除）。复现则按 T-07 同窗定谳。 | 030-standalone4.log 尾段 |
| P721-R6 | medium | T-19 桌面活体 ×10 复验 | epoch 门落地后桌面实机暂停 ×10 无回弹未走查（实例 I 用户占用+R4 注入丢+712 T-07 三重阻塞）。移交用户日常观察；若仍回弹=R1 机理现形入口。 | evidence/721/apptick-verdict.md 未竟段 |

### PLAN-712 r3 批（2026-10-01，归档收据 eed6acf25——未竟/登记项集中挂账）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P712-D1 | high | 桌面轨更新路径家族（PLAN-721 承接中） | **PLAN-725 家族注记（2026-10-02，worktree plan-725-dev）**：编辑路径帧管线分段谱定谳（ui::frame_segments——五段 S1..S4+builds/dirty，AUTO_FRAME_BENCH 同门）：S2 VM 段非瓶颈（0.07-0.33ms/帧）；S3 恒定 ~8ms；S4 曾随文档尺寸线性爆炸（root=iced scrollable 构造期 size_hint→content_height→fresh_fold_map 逐行物化，1MB 95ms/帧——已修，无折叠快道 O(1)）；Element 缓存 put-then-take 死缓存勘定（快道结构性不可能命中，死写移除）。双态谱+勘定=docs/plans/evidence/725/（下游 auto-edit M4 帧两行 FAIL 的上游清偿面）。 |
**推进中（2026-10-01，PLAN-721，worktree plan-721-dev @088b32aa6）**：①**T-16 结案**——r2「桌面内嵌轨 0 trace/Loading 卡死」定谳为伪象或已被 712-r3 治愈（sched_diag 四轴 trace 全绿：sub_parked/到达/恢复 50.9ms/置脏回填，018 内嵌实机复验）；②**T-19 帧级序列捕获**：暂停写全链落盘（mpv 真停+上行回灌）后 ~100-185ms，OnTime 触发的**全新视图构建烤回 paused=false**（同一 binding 相邻构建读值不稳定=读侧世界分裂/陈旧 memo 回放，机理开放；video_build trace 已就位）；③**已落部分修复**=下行世代单调门（VideoContractDown.epoch + contract apply 回退整包拒绝），mpv_contract 13/13 绿（712-r3 双锁零扰动），独立轨真实按钮暂停钉住 7s+ 零回弹；④**T-11 未动**（col_right 438↔658 定谳入口不变）。定谳文档 docs/plans/evidence/721/apptick-verdict.md（worktree 088b32aa6）。另：验收通道 handler inject 在 desktop-721i 实例静默丢（排队零派发，g/h 正常）——验收通道可靠性债，随 PLAN-721 待澄清②复查。 | 归档 plan docs/plans/archive/712-vm-desktop-defects.md §8.5.3/§9/§10①；PLAN-721 plan 文档 |
| P712-D2 | ~~medium~~ | 018 阅读链点验未完成 | **已清偿（2026-10-01，PLAN-721 承接批前置点验）**：独立 VM 单跑走查全绿——书架 3 本 → 点第 2 卡开对书（route /book/2，712-r3 Init 代际修复实机复证）→ 详情页标题/作者/「3 entries」+ 章节目录 3 章（884bcfa67 app 层在位）→ 点 Chapter 2 → route /book/2/chapter/2 + **`router.param("ch").to_int()` 堆化形态实测=2**（712-r3 第二层 materialize_obj_to_heap 修复实机复证）→ reading 页渲染章节标题/正文/「Chapter 2 of 3」/66.0% → Next → 第 3 章 100.0%（路由参数变化 Init 重跑在位）。载具=lang-721 worktree 二进制（master+T-1 门控插桩，行为面零差异）。截图 docs/plans/evidence/721/d2-reading-ch2.png。 | 018 book_detail.at（OpenChapter → /book/:id/chapter/:n）；reading.at:146 |
| P712-D3 | medium | ui_desktop 壁纸克隆 OOM（env 缺陷） | 桌面启动数秒~数分钟死于 `memory allocation of 2660706 bytes failed`——`load_image_bytes`（renderer.rs:6590）**每次视图重建裸 clone 壁纸字节**（purple.png 2.55MB），提交压力尖峰下 OOM 金丝雀。master 构建同崩（A/B desktop-master-ab.log）= 预存非 712 引入。修法候选：壁纸字节/解码结果缓存一次（挂 config 或 handle 缓存，Plan 650 缓存族同源）。本日 4 份崩溃日志存 worktree 组目录（desktop-r3*.log，未入库）。 | 归档 plan §10⑧；renderer.rs:6590/15354 |
| P712-D4 | low | release 档产物陈旧 | release 二进制 + `gen/front/vue/dist` 未随 r3 合并重建（PLAN-092 先例观察项）；桌面实机消费面=worktree debug 二进制形态。 | 归档 plan 合并收据 cleaned 段 |
| P712-D5 | low | 018 vue 轨 json builtin TS 报错 | `auto build`（vue 轨）`useBooksStore.ts` TS2552 `Cannot find name 'json'`——生成器未把 `json.from_value` 等 builtin 映射到 TS 侧（book_store.at:23 遗留；VM 轨不受影响）。018 vue 轨构建失败为存量，非 r3 引入。 | 018 book_store.at:23；ui_gen/vue.rs builtin 映射面 |
| P712-D6 | low | worktree 清理 pending + 僵壳 | `D:/autostack/.wt/lang-712b/auto-lang`（分支 plan-712-dev，已全部 landed @68000a5bd）待删——**阻塞=验收桌面正从该 target 运行（用户复验载具）**；用户复验完成后：杀进程 → `bash D:/autostack/wt-guard.sh` clean → git worktree remove + branch -d。另 lang-712 旧残壳（.tmp-712-app.log + 空目录链被僵进程 PID 35340 锁死）待**重启后**删组目录。 | 归档 plan 合并收据 cleaned 段；§10⑤ |
| P712-D7 | low | 语料过时注释 | viewport.at 头注「`flex-1` 与 `shrink-0` 在 VM 不生效」已不成立（Plan 370 Issue 1 起 flex-1→width=Fill 在位）——误导排查，待语料清理批顺带更正。 | 030 viewport.at:10-12；iced_adapter.rs:1158 |
## PLAN-718 网站执行登记（2026-10-01，T-07 视觉复核发现）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P718-D1 | low | website /playground hero | **Playground 页 hero 大标题 "Playground" 字形顶部被水平裁切**——1440 桌面 dark/light × EN/ZH 四变体一致复现；已核对 715 已入库截图（docs/reports/p715-website-ui/final-playground-en-1440-dark.png）同缺陷=既存，非 718 引入（718 未触 /playground 样式）。疑似 hero 标题 line-height/overflow 裁剪，一处 CSS 可修；不扩围，留独立修复 | docs/reports/p718-website-ui/VISUAL-REVIEW.md；docs/reports/p715-website-ui/final-playground-en-1440-dark.png 对照 |
| P718-D2 | low | website playground i18n | **en 版 /playground 语料树/按钮等组件文本为中文**（搜索标题或标签…/书籍示例/在 IDE 中打开）——auto-playground-vue 包组件级 i18n 未覆盖既存缺口；包源码不在网站计划可编辑范围 | docs/reports/p718-website-ui/VISUAL-REVIEW.md 次要观察；packages/auto-playground-vue |
| P718-D3 | low | website zh docs 侧栏翻译完备度 | **zh docs 侧栏残留英文条目**（Components/Script to ship/Tour/Generics 等）——ZH_TITLE_MAP 未覆盖的目录/文件名回退，内容翻译范畴非视觉缺陷 | docs/reports/p718-website-ui/VISUAL-REVIEW.md 观察项 3；website/scripts/prepare-content.js ZH_TITLE_MAP |

## PLAN-727 复审登记（2026-10-02，复审 @plan-727-dev 1fa1a49a4）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P727-F1 | medium | book 仓 listing 语法脱同步 | book `rust/listings` 的 is 臂仍用旧语法 `0 =>`（book_ch03_08/ch06_05/ch06_08/ch09_02 四例），现行解析器只接受 `0 ->`（语料 test/vm/04_control_flow/006_is_stmt 即新语法）——任何全新 worktree 的 `cargo tb book_ch*` 必红；主检出单跑通过属其 target 增量构建本地假象（`cargo clean -p auto-lang` 后复测仍过，其增量状态未深究；判定依据=基线提交 b34852532 全新 worktree 复现同红，probe worktree 已 guard+清理）。修复归属 book 仓（listing 再生成或语法升级），auto-lang 侧不动他仓。复审实现会话独立性局限已声明（结论由工件重建：HEAD scoped 复测绿 + 大宗门禁红逐名对照零新增）。 | docs/plans/reports/727-transfer-verification.md §3；727 §9 复审记录 |

## PLAN-728 执行登记（2026-10-02，work @plan-728-dev 3bc929ca0/c19fec79f）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P728-D1 | medium | 分页 rope 行查询的页内换行重扫 | `line()`/`line_start_byte()` 每次调用对其所在页做 O(页) 换行扫描（64KB 页 ~千行级重扫/次）——`find_next` 全文档扫描在 50MB 档实测 ~30s（debug）/answer 线 3ms（release 暖缓存后）。优化方向=页级换行偏移索引（PageDesc 增量数组）或行游标缓存；触发条件=下游 1GB E2E 消费件裁定优先级（头窗口内打字/跳转不受影响）。 | rope.rs q_line_start_byte Chunk 臂；SD-01 帧域协同节 |
| P728-D2 | low | 703 对齐行走字节基修正的回归面 | 顺手修复：`range_content_equal`/`collect_prune_spans` 的 leaf 比较从 str 切片改字节切片（对齐切割在对侧内容上可落字符中间位——纯 ASCII 语料 703 期从未踩中，分块树形态分歧后确定性触发 panic）。语义不变（字节精确比较），但 703 既有测试族覆盖的多为 ASCII/对齐友好语料——非 ASCII 分歧对拍面靠本件 dual_track/paged_snapshots 补位。 | rope.rs LeafView::bytes 注记；file_backing::tests |
| P728-D3 | low | >50MB 档交互面窗口化边界 | 头窗口（2MB）外交互体验边界如实登记：find 匹配落点重物化窗口后 published 光标行=窗口相对坐标（模型绑定下游需知悉）；fold 面在 >50MB 档返回空图（折叠发现=全文档扫描，护栏早退）；`code_editor_text` 全量读出在 >50MB 档仍 O(n) 物化（Plan 413 事件面消费——下游适配件改走 doc_snapshot）。三项全部=auto-edit 消费件范围（供料档 §10 回执预告位在列）。 | SD-01 双轨形态节/回执节；auto-edit de6cb95 |

## PLAN-729 执行登记（2026-10-02，work @plan-729-dev，R1 复审修复后）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P729-D1 | low | shutdown drain 专项 wire 演练 | 文件 body 在优雅关停排水窗内的收尾未做专项 wire 测试（scope 收口臂与 SSE FrameStream 共用路径已由共用代码覆盖；drain 窗语义沿 serve_with 现状）。补测需以 test_trigger_shutdown 驱动 + 慢 body fixture。 | http_transport.rs serve_file_seed/serve_with drain；729 lifecycle 报告 §3 |
| P729-D2 | low | legacy stdnet 文件 500 诊断 wire 档 | serve_blocking_stdnet 的文件端点 500 诊断为代码面实现（fn_is_api_file_return 门 + 诊断写回）；legacy 为非默认调用图（plan705 spike 锁单调用点），无独立 wire 档。补测需手工 VM 构建管线。 | http_server.rs legacy 分支；SD-01 §6 矩阵注 |
| P729-D3 | low | 端口可重绑专项 | e2e 服务器线程为 detached（既有基建约束，与 http_e2e 全族一致）；"结束可重新绑定端口"未做专项断言（每测试固定新端口规避）。 | plan729 e2e 基建注 |
| P729-D4 | low | 排队取消的直接观测 | 文件排队项无外部取消 API：客户端 socket 关闭经 scope 级联、或 30s 准备期限到期出队（两者均 e2e 覆盖）；"取消排队即移除"以间接形态保证（lifecycle §3.2 如实记录）。 | http_file_service.rs 排队臂 |
| P729-D5 | low | 权限拒绝 wire 级 | PermissionDenied→403 映射已对齐计划 §5.3（R1 G-10 修正）；Windows ACL 类权限场景的 wire 测试环境不稳（只读文件对读打开不生效等），未设 wire 断言——映射由单元分类与 SD-01 行承载。 | http_file_service.rs OpenError::Escape(permission) |


### P733（2026-10-02，VM fn 调用语义计划复审登记）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P733-R1 | ~~medium~~ → 已清偿 | 测试基础设施 | **plan502_m3_layout_geometry_e2e 并行负载 flake（双树同发预存）**——全量并行档下 `handler_FlowDiagram_Init` 被 CPU-slice Parked(CpuRunnable)（PLAN-711 片预算负载下耗尽→测试驱动轮次内未续完→几何断言落 x=108 旧值）；单跑恒绿（本树 4/4+master 3/3）、全量约 2/4~2/5 闪红（worktree 与 master 3053f1fdf 同发同错，非 PLAN-733 回归——其 diff 零触 diagram/layout/parking 面）。**PLAN-759 T-08（2026-10-11，d5a507db3）已清偿**：run_dir 单轮 drive 改带 10s 截止时间的完成态循环（Init demand/CPU 续体/I-O parked 收敛即出），几何断言原值不放宽；plan502 族 8/8 绿+m3 scoped 两轮绿 | crates/auto-lang/src/tests/plan502_diagram_tests.rs:284（td st/ck 中轴断言）；复审记录 F-1（master 全量对照 5 采样 2 红） |
| P733-R2 | ~~low~~ → 已清偿（③随 PLAN-759） | VM 视图求值器 | **musk_vm_track p053_1/p053_4/p053_6/p054 预存红族=fn 调用语义同族深层腿**（master 3053f1fdf 基线即红，PLAN-733 三腿修复前后零行为变化/同错）——computed 链式 helper 断言面（musk chats 消息列表 computed 形态）残腿指向子件 override 态 `.store.X` 解析链深层；PLAN-733 边界登记于 design/vm-fn-call-semantics.md 已知边界③。**PLAN-749（2026-10-10）甄别：与条件通道异根**；**PLAN-748 T-02 首腿（2026-10-10，2e2164b5e 待合）分解定音**：六红三根——①p053_1×2+p053_6=`.store.X` 泛名展平空快照拒展平（三套 .store 口径不一致）**已翻绿**（musk_vm_track 97/6→100/3）；②p054×2 图标子件渲染面**归 748 T-02 续腿已修**（2026-10-10，3ec6a4914：PLAN-625 T-09(b) `tag.contains("icon")` 粗闸误判 PascalCase lucide 名→占位卡；判别器改 lucide 名集成员资格 `is_icon_component_tag`，AppViewport ∉ 名集保持占位卡意图；musk_vm_track 102/103）；③p053_4 merged `#[api]` CALL_NAT 发射**异根**——**PLAN-759 T-03（2026-10-11，753733205）定谳并清偿**：PLAN-633 守卫语义（实现体在场=直调不发桩）为有意契约而非债务，旧断言陈旧；双臂重锁（直调落账+缺实现 3142→RuntimeError）绿 | crates/auto-lang/src/tests/musk_vm_track_tests.rs:563/628/675；docs/specs/auto-lang/vm/design/vm-fn-call-semantics.md 已知边界节；PLAN-749 §9 T-00 定音报告 |

### P735 批量回归登记（2026-10-03，merge 后到期档 tf/tt/tb@68a6ce919）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P735-R1 | medium | http 上传服务（PLAN-730 域） | **plan730_commit_target_matrix 确定性红（scoped 同红 3/3：tf 全档+tf fail-fast 首跑+单测 scoped）**——30.1s 恒定时长=内部 lease/deadline watchdog 到期形态；本批窗口（6988b1d7f..HEAD）代码面仅 PLAN-735 帧通道四文件（ui::frame_bench/frame_segments/iced::frame_probe+renderer 观测订阅——与 http_upload_service 零交集，无因果路径），同晨批量回执（covered 6988b1d7f 含 730 全码）报零新增确定性红→**环境/时序敏感测试（730 自己的 slow-upload/lease watchdog 族先例 38s 跨期限）在当前机时下翻红**，非 735 回归。清偿归属=PLAN-730 域（其 734 会话在途）：deadline 断言对机时负载的鲁棒化或超时预算放大 | http_upload_service.rs plan730_commit_target_matrix（30s 恒时长）；本仓 .tmp-regress.log 三腿实录（收据 JSON new_reds） |

## PLAN-737 执行登记（2026-10-03，work @lang-737，跨仓缺陷单 jade PLAN-037 T-02）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P737-D1 | medium | MCP HTTP current-thread runtime 结构弱点 | MCP 服务器=`new_current_thread()` 单 tokio 线程；737 已把工具执行下沉 `spawn_blocking`（handler 同步阻塞曾冻结 accept/IO 线程=探针连发 ECONNRESET 放大器），但 `note_activity` 等仍在 runtime 线程持锁；残余偶发连接复位（jade 侧旧 binary 亦两见=非 737 引入；737 修复后全量探针 4 跑 1 见）。疑点=多 app 顺序 runs 的 keep-alive/端口生命周期；需服务器侧 stderr 捕获 + AUTO_SCHED_DIAG 定向排查（复位时 runtime 线程是否存活）。 | mcp_server.rs run()/mcp_http_handler；p737 回执 §5 |
| P737-D2 | low | autodown 编辑壳键域双形态面 | storage key 归一形（`__autodown_editor_*`）与裸键在 MCP 载荷/装配注册两侧并存，靠 `normalize_payload_key` 幂等归一桥接（737 探针 MISS 实录后补）。后续新增 keyed 面应统一走该归一口，避免再分叉。 | autodown_editor/core.rs normalize_payload_key；renderer.rs ade_link_dispatch_message |

## PLAN-739 执行登记（2026-10-03，work @lang-739，跨仓缺陷单 jade PLAN-037 F-037-R1）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P739-F1 | medium | auto-cache 测试目标仓内腐坏 | `cargo check -p auto-cache --tests` E0063：methods_pack.rs:697 测试构造 `ShimMethod` 缺 `trait_name` 字段（PLAN-596 T-03 给 shim-metadata/types.rs 加字段未同步该测试）。**日常档门禁只建 `-p auto-lang` 目标（cargo t 别名 --lib + 三 integration test），auto-cache 自身 lib 测试从不参与编译，腐坏不可见**——master@9fcbdb5de 实证同破，非 739 引入。清偿=补 `trait_name: None`（或 Default 展开）+ 评估是否需要把 workspace 兄弟 crate 的 lib-test 编译纳入某档抽样（防再腐坏）。 | crates/auto-cache/src/methods_pack.rs:697；crates/shim-metadata/src/types.rs:109 |

## PLAN-740 执行登记（2026-10-08，work @lang-740）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P740-D1 | medium | VM app 启动健壮性 | `.am/state.at`（app 侧持久化旁路文件，gitignored）被杀进程写半截时残留 NUL 填充 → 下次 boot lexer panic（parser.rs:404 `lexer should produce first token`）**进程起不来**（2026-10-08 实录，删文件即恢复）。容错面（解析失败→忽略重建）属 app 健壮性域，非 740 范围 | 041 例 `.am/state.at` 23×NUL 实录 + handoff-v3 §3；复现=ladder/复判跑中途 kill 后再 boot |
| P740-D2 | low | 执行环境 | 本机 2026-10-08 实测 app 进程偶发静默退出（无 panic 痕迹，rc=0/1 混合，改前改后二进制均现，手工短复现不复现；同机他方会话重负载嫌疑）——谱采集协议已按「失败档重跑」消化；复判件需同款重试纪律 | handoff-v3 §3；740 执行实录 3/12 跑触发 |

## PLAN-736 复审登记（2026-10-08，review pass @6156c3de3）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P736-R1 | low | auto-man 服务进程托管 | `serve_rust` 父进程不 health 轮询子进程、不消费 ready 身份体做核对（代码注释自标"T-05 接管"未落地；T-05 执行记录"父进程核对同源"为过述）。AC-02 安全结论由 734 strict 门 + 占口 bind 失败非零 + 503-not-ready 探针承载，不受影响；父侧身份体核对列为可选增强（防子进程打印与监听者错位类的纵深防御） | crates/auto-man/src/http_service.rs:245-257；复审记录 R1 |
| P736-R2 | low | http_transport stderr 日志 | 736 新增 eprintln 臂（413/超时等，http_transport.rs:416-432/476/506/556-559）打原始 method+path（可含 query 串）到 stderr——在 JSONL sink 不脱敏合同之外，但与 plan736 §5.4 精神不一致；后续统一脱敏或改道 sink | crates/auto-lang/src/vm/ffi/http_transport.rs 上述行 |
| P736-R3 | low | 生成轨观测/响应头一致性 | 生成轨无显式 "startup" JSONL 事件（仅 state:ready，VM 轨有显式 startup）；生成轨 429 用 lowercase `retry-after`（合法但两轨风格不一）；main.rs:2842 重复 `#[cfg(test)]` 属性（无害） | api_gen.rs SERVICE_RUN_LOOP 模板；crates/auto/src/main.rs:2842 |
| P736-R4 | medium | auto-man 测试目标腐坏（预存，非 736 引入） | `cargo test -p auto-man` 全 targets 编译失败：bin auto-man E0601（空 main）+ tests/plan734_commands_fixture.rs E0255/E0425/E0433（未生成 api 夹具）——master bef73f52f **逐项同破**；日常档门禁不建这些目标故不可见（同 P739-F1 模式）。清偿=退役/修复 bin main + 夹具改可编译桩或移出默认 targets | crates/auto-man/tests/plan734_commands_fixture.rs；master 对照同错（复审实测） |
| P736-R5 | low | 执行环境 | 698 域 SSE 订阅会话首播后 ~1-2s 自然收口（帧竞速观察项，连续流不受影响）；VM resources RSS 单调缓升（59.6MiB，远低于 512 阈值，6/10 样本）——批量回归档复核 | reports/736-http-load.md 观察节；736-http-proxy.md 支持面边界③ |

## PLAN-738 执行登记（2026-10-08，work @lang-738，T-04 裁决遗留 + T-05/T-06 实勘）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P738-D1 | medium | 生产 native 注册面 ID 相撞真冲突（T-04 遗留 b 分诊裁决） | 扫描面动态 id 相撞 13 组（id1607 char×conv、id9930-9933 http×transfer 等）冻结基线（t04 `id_alias_conflict_detection`）。T-06 分诊裁决：`auto stdlib inspect --check` 按模块前缀把冲突组归入受影响模块**如实上报非零**（check_http_reports_frozen_id_conflicts 冻结），不静默、不弱化；重编号=ABI 变更，归 D3b/后续计划 | validate.rs id_alias_conflict_groups；crates/auto/src/cmd_stdlib.rs check_core；plan738 27/27 基线 |
| P738-D2 | medium | 核心模块 id 面分裂（T-04 遗留 c 同族扩展） | json 实勘（T-06 探针）：生产绑定面=catalog canonical 名（`auto.json.get`@1906，register_std_shims 实绑，生产 json 可用）；校验器问的公共扫描名面（`auto.json.json_get`@99xx）无 shim 可调——诚实判 Unverified（check_json_scan_face_unverified_nonzero 冻结）。与 http 扫描前缀名（裁决①）、io 第四绑定面（VmModule 方法表，遗留 a）同族：**公共符号 canonical 面全量重写**为统一清偿路径（下轮） | vm/native_catalog.rs 19xx 段；validate.rs canonical_native_name；cmd_stdlib.rs 实勘注记 |

## PLAN-738 归档后补充复查 R11（2026-10-10）

原计划归档终态保持。下项为实际反例确证的后续必修候选，须另走修复流程；登记不代表批准延期。R9 两项修复已确证闭合，不撤销其闭合记录。

2026-10-10 闭合更新：P738-R11-01 已由 PLAN-751 `226ebfbbb` 修复，归档后独立补充复验原 R11 探针 1/1（1.55s），空文件一次绑定/再生成身份均 `811c9dc5` 且 fresh，读错误与恢复矩阵通过；正式生成服务完整链 1/1（361.01s，测试夹具仅适配缓存路径）。原反例登记保留历史；后续 HTTP 能力缺口见 P751-D1 / [751-review-r2.md](reports/751-review-r2.md)。

| ID | 级别 | 问题 | 证据与修复要求 |
|---|---|---|---|
| P738-R11-01 | medium / P2 | 空 Cargo.lock 生产/消费身份不一致 | 落地 `9ff34ae0d`，api_gen.rs:1076 成功读取空字节写 `811c9dc5`，rust_ui.rs:4030 归 absent；实际生成成功后门判 stale，absent 首次空文件出现也未绑定。仅 NotFound=absent，成功读取统一实际内容身份；补正式生成/消费空文件、漂移/删除及读错误恢复矩阵。AC-06/07，SD-05；[R11](reports/738-review-r11.md)，探针 0/1（1.40s） |

验证尾项：R9 HTTP 全档 45/102、57 项未跑，移交 regress 尚无覆盖此次落地的收据；完成完整串行 th 及逐名分诊后补收据，不外推全档通过。

## PLAN-738 补充复审 R9（2026-10-10，needs_fix @19973b089）——**已全部闭合 @41b4d4be5（R10 pass 核证）**

（历史登记保留）本节曾是本期未满足验收的**必修**；主链 re-merge 回归已修复后以下两项阻塞收口，现均已闭合：R9-01=gate/生成两端 NotFound-only absent + 其它读错误 fail-closed；R9-02=三文件四格式点收敛。证据：[738-review-r9.md](reports/738-review-r9.md) 头部闭合注记 + [738-review-r10.md](reports/738-review-r10.md)。证据与修复合同见 [738-review-r9.md](reports/738-review-r9.md)。

| id | 级别 | 领域 | 必要修复 | 锚点 |
|---|---|---|---|---|
| P738-R9-01 | medium | lock 读取失败 | 未绑定收据 absent + Cargo.lock 读取 PermissionDenied 被实际门误判 fresh；生成/复用两端只允许 NotFound=absent，其他错误传播/判陈旧，补 unbound/bound 读取失败反例，保留一次绑定语义 | rust_ui.rs:4025 / api_gen.rs:1071；AC-06/07/08，T-12/13/14 |
| P738-R9-02 | medium | 格式健康门 | 最终 14 文件默认与 skip_children 检查均 exit1；只处理三文件剩余布局并提交，绑定实际通过的新提交收据 | lib.rs:119 / renderer.rs:24761 / engine.rs:9840、9852；AC-08，T-14 |

## PLAN-738 补充复审 R5（2026-10-10，needs_fix @9c255993b）

本节为 revision 3 **未满足原验收的阻塞项**，不构成批准延期或 D3b 豁免。R4 pass 保留历史，本轮由实际反例回退 executing，详见 [738-review-r5.md](reports/738-review-r5.md)。

| id | 级别 | 领域 | 必要修复 | 锚点 |
|---|---|---|---|---|
| P738-R5-01 | high | 生成依赖失效 | 收据 lock=absent 无结束条件：首次 lock 物化和随后依赖版本变更均被实际新鲜度门接受。首次成功构建后绑定真实 lock/features，后续严格比较；缺失/读取失败闭合拒绝，补完整状态序列反例 | rust_ui.rs:4022-4042；api_gen.rs:1071-1089；R5 正式生成/门反例；AC-06/07，T-12 |
| P738-R5-02 | high | 六核心 receiver strict | 公开 JsonValue.len 的返回类型 int→str 漂移后，实际 CLI actual/check 仍 exit 0，proof 只有 parse。collector 不能对局部 receiver 直接跳过；补实际方法来源/producer/adapter 证明或拒绝，不能以 P738-D2 转 D3b | trans/rust.rs:5561-5586；json.at JsonValue.len；R5 CLI 反例；AC-03/07，T-11 |
| P738-R5-03 | medium | 真实消费者验收 | 三角测试把 CLI manifest clone 当生成消费者并丢弃 Rust 转译 Result，未覆盖普通/persistent VM 与 C。保留局部身份测试，另补真实 CLI/会话/产物/正式生成收据/ready 的共同身份与依赖变更对拍 | plan738_stdlib_assembly_tests.rs:1640-1702；AC-02/06/07，T-12 |

R6 复核（2026-10-10，@`68398d2d6`）：P738-R5-01/R5-03 **闭合确证**（一次绑定状态机+真实三目标三角/生成腿，[738-review-r6.md](reports/738-review-r6.md)）；P738-R5-02 **部分闭合**——len 形态闭合，但 receiver 公共方法面其余 11 方法（keys/is_null/as_int 等，含 is_null 可编译旁路）漂移仍 exit 0 无 proof，续期为 **P738-R6-01**（同锚点，修复要求见 R6 报告 §2.3）。

## PLAN-738 独立复审 R1（2026-10-09，needs_fix @e4425b673）

本节为本期**未满足验收的阻塞项**，不是批准延期。P738-D1/D2 的六核心部分由 R1/R2 收回，不能只登记为 D3b 后勾全。原计划已回 executing；详细修复要求、逐 AC、复现源码及门禁见 [独立复审报告](reports/738-independent-review.md)。

| id | 级别 | 领域 | 必要修复 | 锚点 |
|---|---|---|---|---|
| P738-R1 | high | 生产 strict/冲突 | 校验器未进入 compile/codegen/persistent/trans；双活 body resolve_uses 返回 Ok。生产闭包拒缺失/冲突/未核验/引用 unsupported，注册前防 ID 错绑；收紧 duplicate 测试的成功放行臂 | compile.rs:1245；plan738 测试:1466；review R1 |
| P738-R2 | high | 公共身份/独立签名 | tcp_listener_close 参数1改999仍 Supported+SignatureChecked。补六核心公共→真实callee映射及独立 producer 参数/返回/self/async/feature/stub 元数据；io第四面/json canonical 不得推到全库重写 | validate.rs:135/174；model.rs:128；review R2 |
| P738-R3 | high | epoch/来源缓存 | 同会话改层仍 old_layer；CWD B 同名模块仍用A缓存。先解析来源再查cache，按epoch/来源身份及递归依赖闭包失效 | compile.rs:1245/1284；module_cache.rs:348；review probe |
| P738-R4 | high | 装配指纹/ready | vm层改名rs层指纹不变；缺provider/host内容与环境features；receipt null+null 当fresh。绑定实际闭包与provider实现身份，依赖不可核验必须拒绝 | loader.rs:49；api_gen.rs:1039；rust_ui.rs:4015 |
| P738-R5 | high | 生产目标装配 | Rust/C实际trans无manifest，无共同AssemblyPlan；persistent仍单独根与后缀；Rust net发射不存在模块也Ok。真实消费者接线，共用来源与不可变manifest | lib.rs:5943/6020；autovm_persistent.rs:258；review R5 |
| P738-R6 | high | CLI严格语义 | rust net --check假pass；async公共parse失败假pass；jsonx actual检查无关六核心72违规。修target/env/实际闭包/parse/module归一及便携源ID | cmd_stdlib.rs:212/314；review CLI反例 |
| P738-R7 | medium | 全分母/环境矩阵 | 字段与读失败层缺条目、WalkDir错误被吞；VM矩阵用目标helper分母，Rust/C无两环境格，native绑定不能证明browser adapter | loader.rs:82/225；validate.rs:330；review R7 |
| P738-R8 | medium | 源错误定位 | 只有加目标文件名的Msg，没有source span/行列/双源位置；失败路径再次parse会写共享TypeStore | compile.rs:1650；review SOURCE_ERROR |
| P738-R9 | high / medium | 真入口证据/健康/SD | C支持样例实编与generated API→service→ready未执行，不能用C HTTP缺provider或普通Json.parse witness替代；最终SD未核验。新增model.rs rustfmt三处diff必修 | verification报告；model.rs:106/196/203；review R9 |

门禁完整重跑：t 14红均在已有批回执 known_reds；tt新增观测 back_provision红/dep_fields超时 scoped复跑均绿，归因未充分确认，暂不列本期确定性修复；th两back_proxy红见执行报告基线。本轮未新跑baseline worktree同命令，不过述“零新增红已双树证明”。

### R1 修复进展（2026-10-09，work needs_replan @4fbcfe968→4089b8418）

基础修复与剩余阻塞逐项对账见 [738-repair-round1.md](reports/738-repair-round1.md)；R1..R9 继续作为本期必要验收，**尚未整体清偿**。历史 P738-D1 的动态扫描 ID 冲突当前不再复现（分配避开 catalog 保留 ID，独立别名冲突检测为 0）；不同 callee 争同 ID 的实际生产门仍须补齐。P738-D2 的 json canonical/io VmModule 查询已接线，独立完整签名与最终活 callee snapshot 仍未闭合，不再采用“下轮公共面重写”作为当前延期许可。

本轮特定反例已修：双实现宽松放行、arity 数量自证、同会话源变更、clone 跨 root、深依赖缓存、层改名指纹不变、null/null fresh、Rust net CLI 假绿、actual jsonx 无关六核心假红、读失败丢层和二次 parse 猜源。生产 strict 门/真实 emitter/完整公共矩阵/C 与 generated-service 见证仍未完成。已证伪原 init 三件套等同最终 callee 的设计假设；TCP read 公开 buffer/单返回与 VM size/双输出的 adapter 合同待有界修订，不能伪造 SignatureChecked。计划保持 executing；具体次序和依据见修复报告，不降低验收。

另保留 HTTP 观察：full th 100/102；back_proxy routes 同 R1 断言，plan707 timed frames 在本轮两次定向复跑仍红（撤回新增 callee 排序/首个 producer 选择之后也红）。原 R1 log 该例通过；既有时序族 flake 记录不足以证明本次原因，未做新基线对照，不能宣称零新增红。最终 scoped 54/54 与三 crate check 通过；详细版本绑定见修复收据。

## P747-D1（2026-10-09，PLAN-747 复审登记）：无审计行的静默崩溃族未归因

WER 链中 09-12/09-22/09-29 的 AppCrash（c0000409/FastFail 0x7）当刻 `exit-audit.log`
无对应 panic 行——非 panic 路径，疑栈溢出（fastfail 且无消息）。PLAN-747 已消除
「caught panic → 打印失败 → panic-in-panic → abort」放大链（focus_pending 风暴根修 +
容错打印），但该静默族若无 panic 前导则不受此修覆盖。观察条件：再次出现 auto.exe
fastfail 崩溃且审计无行时，优先按栈溢出排查（重建符号 + RUST_MIN_STACK/主线程栈深，
嫌疑面：大树递归 Drop / vtree 递归转换）。证据锚：`AppCrash_auto.exe_*` 09-12/09-22×2/
09-29×2 五份 ReportArchive；PLAN-747 §需求分析的时间线对照。

## PLAN-748 执行登记（2026-10-10，work @lang-748）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P748-D1 | low | 测试基础设施 | **plan051_p2 模块级图标测试空洞绿**——`locate_corpus` 三候选路径（CARGO_MANIFEST_DIR 相对 / CWD 相对 / ../../ 相对）在 nextest 进程 CWD（crate 根）下全 miss `test/ui/plan051_p2_modules/pac.at`（语料实存仓根 test/ui/），`build_component_from_app` 返回 None → SKIPPED 分支静默 pass——该测试自落地起未真正跑过图标臂（PLAN-748 T-02 续腿定音插桩实证：全程零触 imported 分派臂）。清偿方向：locate_corpus 补仓根锚定（env!("CARGO_MANIFEST_DIR") 上溯两级）或断言 corpus 必达（miss 即 fail），防 SKIPPED 假绿 | crates/auto-lang/src/tests/plan051_p2_tests.rs:22（locate_corpus）/ :60（SKIPPED 分支） |

## PLAN-751 执行登记（2026-10-10，work @lang-751）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P751-D1 | high | HTTP e2e 挂死族 | **plan730 上传 e2e 整族（14 项）+ e2e_a_redirect_302 确定性挂死**——服务端 accept 后不响应（60s×2 read timeout 累计 120s 被 nextest TERMINATING）；隔离单跑确定性复现（vm_plain_endpoint_untouched / e2e_a_redirect_302_with_location 均 TIMEOUT 120.0s）；与负载无关（同条件 plan326 兄弟 39 项 0.6s 全绿）。红移窗口=PLAN-738 系列（plan734 时代 th 99/101 绿 `ae9b7a7e2` → 738 后转红；http_server.rs 最后触碰=R2 `bade1845c`，其后 `19973b089` 触及 http 族契约注册撤销语义；R2 收据自述 th 绿与本轮矛盾）。**根因 bisect + 修复走后续专项计划**；候选锚点 `dd9ffe35b`/`19973b089` | docs/plans/reports/751-th-full-receipt.md；crates/auto-lang/src/tests/plan730_http_upload_tests.rs:254（start_server）/ crates/auto-lang/src/vm/ffi/http_server.rs |
| P751-D2 | medium | auto-man（现 auto-ui-tools）日常档盲区 | **当前（2026-10-22 T09 R2独立复审）：shell_pack分项已CLOSED @0f2858e35；原生清单check/locked均0、freshness1/1，详[终审](attachments/815/review-t09-r2/review.md)。plan593 CSS值金样/merged_api仍为独立开放分项，plan593不是plan734排版族；下述三红与shell根因为历史记录。** **三红预存（T-04 迁移后随 rust_ui/vue 落 auto-ui-tools，2026-10-22 T-07 子批2 复核仍 3 红、stash 基线实证）**：`vue::plan593_index_css_golden_tests::index_css_values_match_p1_baseline`（CSS 金样漂移）、`rust_ui::tests::test_shell_pack_lib_freshness`、`rust_ui::tests::merged_api_client_crud_fallback_for_uncovered_endpoints`。**shell_pack freshness 根因已定位（PLAN-815 T-07 子批2）**；**T09 R1裁定该分项为PLAN-815合同内阻断P2 F-815-T09-01（实际生成消费107个E0433，非仅金样；详末尾记录），不得按预存债豁免；2026-10-22 T-09 R1修复轮已修复关闭@0f2858e35——壳层五处+清单模板canonical化+sanctioned regen，freshness红→绿、原生清单消费exit0，详[fixes](attachments/815/t09-fix/fixes.md)，余项=plan593/merged_api两分项**：`generate_shell_pack_lib_sources` 壳层仍发 legacy `auto_lang::ui` 前缀（rust_ui.rs 3771 一带），而入库 `crates/shell-pack/src/lib.rs` 已被 814 T-05 canonical 化（0 处 legacy）——814-B"模板发射方随策略同步"未完成的同族残项（wrap_example 臂已随 T-07 子批2 修复，shell-pack 再生器臂因 worktree 内 auto-os 镜像解析落主检出、无法在唯一树闭环验证而暂缓）；修复形态=壳层头/再导出 canonical 化后重跑 regen_shell_pack+提交。另有 `auto-api-gen api_gen::tests::test_plan734_tauri_fixture_matches_generator` 基线预存红（TauriGenerator 空白漂移 vs fixture `echo,]`，T-07 子批2 stash 实证非其引入）归 plan734/api-gen 家族。根因：日常档 `cargo t` 只 `-p auto-lang`，工具 crate 面长期脱离例行门禁——清偿方向：修复各红 + 将 scoped 面纳入复审触面清单 | crates/auto-ui-tools/src/rust_ui.rs（freshness/merged_api）、crates/auto-ui-tools/src/vue.rs（plan593 金样）、crates/auto-api-gen/src/api_gen.rs:7209、docs/plans/attachments/815/t07-acceptance/batch2.md §5 |

### PLAN-751 R2 补充分诊更新（2026-10-10）

- **P751-R2-01（high/P1，P751-D1 的实证入口）**：落地树 `d79282eb6` 的原上传与重定向程序，通过实际 `crate::run` 在启动前即返回 `STDASSEMBLY.SIGNATURE_UNVERIFIED`，分别缺 `http.upload_receive #9937` 与 `http.response_redirect #3108` 的独立 producer/adapter 契约（探针 0/1、0.10s；shim 实际存在）。后续需审计最终公共 HTTP provider/ABI 并补真实合同，保留严格门，再验 wire/完整 th；不是 751 lock 修改引入。
- **P751-R2-02（medium/P2，纠正 D1 归因边界）**：D1 上述「accept 后不响应、60s×2」只能保留为执行者假设，尚非确证机制；重定向实际配置 5s read timeout；原两 start_server 均丢弃 run Err。历史表为 plan730 13 timeout + interop fail，另 redirect timeout，不能把 interop 也计为 120s 挂死。需有界保留启动 Err/panic/readiness，再接通原 120 秒等待位置。last-touch 非根因证据；代码引入校验锚点 `d82eb02eb` 是新候选，尚未 good/bad 对拍，不签署精确归因。
- 原 102 项计数保留历史；本轮没有再跑完整 th，不外推全绿。详情与新证据：[751-review-r2.md](reports/751-review-r2.md)。738/751 归档终态保持，修复走后续专用 worktree。
- 原未修改的 `http_e2e_plan730_vm_plain_endpoint_untouched` 本轮独立复跑仍 timeout（120.046s，exit 100）；其长等待与有界诊断快返契约错误的差异尚未接通，不能直接等同。

### PLAN-755 闭合更新（2026-10-10，work @lang-755；**同日 merge 销案定稿**）

- **P751-D1 已销案（delivered @`e586b9113`，R1/R2/R3 三轮复审后合并）**：PLAN-755 已按专项修复并全档复验——①根因实证：契约错误（`SIGNATURE_UNVERIFIED` #9937/#3108，`crate::run` 32ms 快返）被夹具 `let _ =` 吞掉 + 本机拒绝连接 ~2.15s/次 × ready-poll 50 次 + 客户端 60 次重试爬行 = nextest 120s TERMINATING；"accept 后不响应/60s×2 read timeout"旧机制证伪（read 相位从未到达），见 [755-startup-diagnosis.md](reports/755-startup-diagnosis.md)。②修复：HTTP 公共面 41 项缺契约补齐 + 5 项 inventory 契约漂移覆盖 + 走查/merge 存活常驻守卫（[755-contract-inventory.md](reports/755-contract-inventory.md)）；夹具启动诊断有界化。③复验：串行全档 th **102 项 101 过/1 红（仅 back_proxy 在册基线红）/0 超时，186.4s**——14 timeout 清零、interop 转绿、86 绿零回归（[755-th-full-receipt.md](reports/755-th-full-receipt.md)）。bisect 候选锚点（dd9ffe35b/19973b089）随根因实证销案；规范增量 SD-01（公共面契约覆盖完整性）落 assembly-manifest.md。
- P751-D2（auto-man 盲区）不在 PLAN-755 范围，保持开放。

### PLAN-755 独立复审 R2（2026-10-10，needs_fix）

| ID | 级别 | 影响验收 | 证据与修复要求 |
|---|---|---|---|
| P755-R2-01 | medium/P2 | AC-01、T-02 | 三启动助手的 `Err(panic)` 直接 Debug 格式化 boxed Any，父线程消息只得 `Any { .. }`。实际 plan730 助手注入标记 panic，负向验收 0/1（2.153s），标记只在默认子线程 hook，未转发至启动失败载荷；三处提取 &str/String payload 并冻结真实助手反例。 |
| P755-R2-02 | medium/P2 | AC-06、T-06 | clean `4ce645516` 的四改动 Rust 文件 rustfmt check exit 1；此前“fmt 干净”与提交工件不符。格式修复提交后重新绑定门禁证据。 |
| P755-R2-03 | medium/P2，簿记已纠正 | AC-07、T-07 | SD-01 modify 已存在的 assembly-manifest.md，不能因新增节登记为新组件；本复审已修正 spec-impact 分类，规范语义不变，修后重审定稿。 |

契约守卫及上传/重定向原反例独立 2/2 + 2/2 通过，主要 HTTP 修复事实保留；整项退回 executing，P751-D1 保留闭合候选，尚不销案。详细证据：[755-review-r2.md](reports/755-review-r2.md)。

2026-10-11 落地后独立闭合更新（覆盖上述 R2 的历史待修路由）：P755-R2-01/02 已由 `5672e8e2d`（原 `e121debf8`，range-diff 全等）修复，三助手共享字符串 panic 转发核心；本会话在 clean `cee541da7` 隔离树复跑守卫 4/4、四文件格式 exit 0、完整串行 HTTP 102/101/1 在册 back_proxy 红/0 超时（合并守卫共 106 run，265.241s）。P755-R2-03 元数据纠正保留，755 archived 不回退。blueprints 68 文件恢复后逐文件 Git 哈希与 HEAD 一致；恢复前额外日常红不同于原 R2 实现缺陷。P751-D1 已销案结论得到串行复验支持；批量回归仍 DUE（旧收据覆盖 740），另按 regress 补执行。证据：[755-landed-independent-check.md](reports/755-landed-independent-check.md)。

### P753（2026-10-10，README 计划知识投影前置阻塞）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
**P753-D1 注记（2026-10-11）**：753/756 的投影阻塞已经 README §5 手工回退路径清偿（P753-1/2/3、P756-1/2/3 入账，两计划归档/清理完成，收据见各计划 recovery receipt）；债务剩余部分收窄为——store 本体无法加载现有 `.autoos/specs.json`（缺 document metadata，GET /api/specs 500）且无注册写入器可达（758 r2 同期收据复证 blocked by policy）。后续计划投影可继续走回退路径，store 修复为独立事项，本条保留至 store 恢复或裁定退役。

| P753-D1 | medium | runtime Specs store 兼容性 | 既有 `.autoos/specs.json` 无法由当前 AutoMusk store 加载；任务自有 loopback 服务 `GET /api/specs` 返回 500，已停止。原账本 hash 保持不变；不通过手改 JSON 或删除重建修复。README/语言文档可独立复验，但 store-mediated 投影及随后的计划归档/清理必须等待受支持的恢复路径。未将此项视为已完成。 | [验证报告](reports/753-readme-verification.md)；PLAN-753 §9；auto-musk backend/crates/musk/src/specs.rs |

### PLAN-754（2026-10-11，reviewed；低危外观瑕疵）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P754-R1-01 | low | playground-vue 深链 | 无效 `?note=<id>`（manifest 中不存在）时参数残留在 URL——`deeplinkTried` 仅在命中或无参时置位，`history.replaceState` 只在命中时执行。欢迎态不崩已由 e2e ③ 覆盖；后续顺手修：未命中分支同样置位+清参。 | PLAN-754 §9 复审记录；packages/auto-playground-vue/src/components/PlaygroundIDEApp.vue |

### P758 补充（2026-10-11）

- **P758-D1 / publication blocked**：AutoJade 当前规范与网站可合入；derived ledger 的 `P732-1` / `P722-1` 名称和九份规范投影（含 r3 宣传数字/桌面平台口径）须通过 store writer 更新。当前未注册写入工具，检查的既有服务端口无监听；临时 AutoMusk 服务启动/只读探测被自动审批以 `blocked by policy` 拒绝，未给进一步原因。未手改账本。保留 reviewed Plan 与工作树，待 writer 可用后只续做投影/归档/清理；证据与描述见 [p758 复核](../reports/p758-autojade-verification.md)、[待投影描述](../reports/p758-autojade/ledger-projection-pending.json)。延续 P753-D1 的收尾限制，不抹去旧账本内容。
- **P758-OBS1 / asset provenance**：用户给的 P4 tags 文件实际是其他面板，未冒充标签图；SHOT-09 恢复仍依合同留空。六张合格深色原图有完整字节/hash，缺深色专属工具链 manifest，因此只标用户提供准备态。补拍要求见 [截图指南](../reports/website-v05-capture-guide.md)。
- **P758-OBS2 / baseline gate**：注释改名无非注释差异；最后 Rust 日常档 19 红，其中 18 项在原注释基面复现，余一动画项在基线及最终隔离复验均通过；tu 的既有金样红亦在基线复现。不虚报全绿或纳入本次无关修复，逐项日志见 p758 复核附件。

- **P758-OBS3 / concurrent baseline**：同步 PLAN-754 后，静态预览 /playground 主动探测同源 /api/examples 得到 404，fallback 127.0.0.1:3030 未运行产生连接拒绝；原控制台检查隔离复现。两个宿主组件与当前 master 等同，本计划未改变它们或放宽检查。证据：[基面核对](../reports/p758-autojade/concurrent-baseline-check.json)。最终当前网站 61/63，搜索隔离复验通过，余一既有此项；最终 t 5213/5231、18 红（16 已对照、2 flake 隔离绿），tu 857/2 红（原金样 + env 路径用例隔离绿），完整记录在 p758 复核。

### PLAN-757（2026-10-11，r3 用户裁定留空合入；产品缺陷待修）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P757-D1 | high（用户指示需修改） | AutoEdit VM/iced 比较视图布局 | 双文件比较视图正文上方大片空白编辑区、差异挤在下半部（并排与内联均观察到；`h-0 w-0` 隐藏 code_editor 为排查线索，未确证根因）；真实画面不适合宣传（问题图 `docs/reports/p757-capture/media/p757-autoedit-diff-layout.png`，+16/-1 一个 hunk 被压缩）。功能本身已核查可用（保存后自动重比 +17/-1 两个 hunk 在案）。**SHOT-03 宣传图因此留空**，布局修复后按拍摄合同重拍（指南行"待布局修复后重拍"）。 | PLAN-757 §9/§10；[诊断原图](../reports/media/p757-autoedit-diff-layout.png)；[捕获目录](../reports/p757-autoedit-capture-catalog.json)；auto-edit specs/auto-edit/src/front/app.at 比较隐藏编辑器 |
| P757-D2 | high | VM 查找输入与焦点路由 | 原生键入（聚焦查找输入后输入 ws_root）同时落入查找框与活动内置 untitled main.at 正文（样例缓冲区未保存，真实源码未受写入）；合格搜索图改用应用 MCP FindInput handler 规避。需专门复现焦点/键盘路由，不能把 MCP 成功当原生链无缺陷。 | [捕获目录](../reports/p757-autoedit-capture-catalog.json)；vm2.stderr.log；PLAN-757 r2 findings |
| P757-D3 | low | VM 搜索响应 | 跨文件搜索扫描完整工程时同步阻塞原生窗口，完成后真实返回 ws_root=22、fn ws_root=2；未计精确时延不外推通用性能，拍摄须等待完成 | [搜索状态](../reports/p757-autoedit-search-state.txt)；AutoEdit fsys.at search_files_json |
| P757-D4 | low | website 首次搜索索引加载 | VitePress local search 首次加载索引长尾，并行负载下 e2e 偶发超时（新端口单 worker 复跑 19.6s 过） | 同上 |

### PLAN-759 清偿登记（2026-10-11，日常档 12 红族收口）

清偿成员（证据链见 docs/plans/759-daily-red-family-clearance.md 执行步骤）：
musk p053_4（P733-R2③）/ p748_t00 双臂（生而红 harness 边界）/ plan606 test_029（10.2s→0.18s）/
projector_counter（双形态重锁）/ desktop_bus_inbox + desktop_surface_merge（壁纸机器态隔离）/
schema 三围栏（REG-4 四表清偿）/ ash_stream_leak_probe（门禁分层，集成真跑绿）/ plan502_m3
（P733-R1 完成态驱动）。

| 编号 | 优先级 | 域 | 描述 | 锚点 |
|---|---|---|---|---|
| P759-D1 | low | iced 渲染配置 | **硬编码机器壁纸目录探测**——`wallpapers_dir_or_default`（renderer.rs）解析链末端探测 `D:\Down\stella-os\wallpapers`（PLAN-526 T19 机器便利默认），dev 便利进库代码路径：①机器相关行为（测试须显式隔离，规约已入 ui/overview.md PLAN-759 注记）；②他人机器不生效。清偿=挪 env/配置显式开启；涉及产品行为须用户裁定 | crates/auto-lang/src/ui/iced/renderer.rs `wallpapers_dir_or_default`（~:17019）；docs/specs/auto-lang/ui/overview.md PLAN-759 注记 |
| P759-D2 | low | schema 漂移围栏 | **schema_drift 的 rs 扫描器仅认单行 `elements.insert("`**——schema.rs 现存 209 个多行 insert 形态不可见（仅 15 单行被扫到），四表对账长期靠千行级 baseline 白名单吸收。PLAN-759 刷新 baseline 时实证（+249/-301）。清偿=扫描器多行化+随后全维度 baseline 重审裁剪（牵动数百条目，独立计划） | crates/auto-lang/tests/schema_drift.rs:62 `scan_insert_tags`；crates/auto-lang/tests/fixtures/schema_drift_baseline.txt（1075+ 行） |

### PLAN-759 落地后独立核查候选（2026-10-11）

以下候选登记于[落地后审核](reports/759-post-landing-review-20261011.md)（原判定 needs_fix）；D3/D4 已由 `fd55d2d42`（fix-759-review-p2 轻量 worktree 路径）清偿，并于2026-10-11完成独立复审（`35be7f1e0`，两项修正 pass，日常5236/5236、tv162/162、裸libtest三线程4轮均绿；tu唯一余红为既有desktop金样，完整证据见同报告末节），不改变759归档终态。

| 编号 | 优先级 | 域 | 描述 | 锚点 |
|---|---|---|---|---|
| ~~P759-D3 / F-759-R1~~ 已清偿 `fd55d2d42` | ~~medium~~ | 生产渲染诊断 | **已清偿**：render_support 详情查询折叠 schema canonical（kebab/canonical 三围一致）；command/carousel 族按 view_builder 实际转换臂逐子件校准（command_input=partial 与 input 同口径、command_item=partial 仅 value 忽略、command_empty=fallback 恒渲染 Empty、command_group/shortcut=full、carousel_item/previous/next=full 等）；schema/aura.at 12 行同步；别名一致/ignored 不过报/实际 View 对照三回归测试入 render_support::tests | ui/render_support.rs（get_support+详情表+tests）；schema/aura.at backends.iced；报告F-759-R1 |
| ~~P759-D4 / F-759-R2~~ 已清偿 `fd55d2d42` | ~~medium~~ | 测试环境隔离 | **已清偿**：stdlib 新增 `HTTP_BASE_TEST_SERIALIZER`+`lock_http_base_for_test`（镜像 lock_storage_for_test 先例）与 `HttpBaseEnvGuard`（RAII panic-safe 恢复，含未设态）；plan606 photo 测试与 stdlib http_base_url_resolution 均改锁+守卫形态；panic 恢复回归测试入仓。全部原有断言（精确 URL/24 张恰一次/Cover/Contain/stub 收据）保留 | vm/ffi/stdlib.rs（锁+守卫+两测试）；tests/plan606_gallery_tests.rs；报告F-759-R2 |

### PLAN-761 根目录整理的范围外候选（2026-10-11）

| 编号 | 优先级 | 域 | 描述 | 锚点 |
|---|---|---|---|---|
| P761-D1 | medium | CLI test filter | `auto test --filter` 在 `test_file` 执行全部测试之后才过滤显示；a2ts runner 内部已有 FAILED 仍可显示 0 passed/0 failed 并返回0，VM runner即使使用不匹配过滤器也继续执行到超时。原有实现，本次仅迁移runner；不能把过滤后的退出0当套件验证通过。应将过滤条件传入执行层并保留实际失败退出码 | crates/auto/src/main.rs Test 分支（test_file→遍历reports→filter顺序）；reports/761-root-directory-review.md |
| P761-D2 | low | 历史 Plan446 repro | 原字节保留的 b3check 语料在当前引擎报 `Init` 同时匹配 Theme/Modules（multi-store disambiguation）；新路径确已加载且没有SKIP，显式ignored旧复现仍不兼容当前严格规则。保留原始历史导出，不在目录美化中改其业务语义；后续若恢复常规使用，另做版本化修复夹具 | test/fixtures/plan446/b3check/auto；tests/plan446_j1_repro_tests.rs；reports/761-root-directory-review.md |


### PLAN-761 收尾批量回归新观察（2026-10-11）

- P761-R1（未销案）：tt的plan437 gallery_chart_components_render_geometry缺/bar-chart h6且Init仍CpuRunnable；同提交tf/tb通过。当前归因未确定，独立分诊[PLAN-762](762-chart-init-batch-flake.md)，不得仅凭偶发绿降为环境豁免；详见[批量报告](reports/761-batch-regression.md)。原目录整理已交付，未改变上述实现。


### PLAN-763 迁移基线对照登记（2026-10-11，taa 全档 5 红分诊收口）

| 编号 | 优先级 | 域 | 描述 | 锚点 |
|---|---|---|---|---|
| P763-R1 | low | aavm compile 腿 + a2r goldens（master 预存） | **3 枚 AAVM 红为迁移前基线预存债，非 PLAN-763 目录归并致因**——基线 worktree（716ca62db=分支点）同滤串同红同错误形态实证：①`test_aavm2_compile_corpus`/`test_aavm2_compile_use_corpus` 双 E0433（生成 main.rs 引 `auto_lang::a2r_std::fs::read_text_range` 而临时工程 `[dependencies]` 空、harness 无内联 shim；血统=db4e5954b plan687 增补，2026-09-22）；②`test_aavm2_goldens_check` 参考执行 `STDASSEMBLY.INVALID_BYTECODE: 60`（字节码语义红，与路径无关）。清偿归属 aavm/a2r 域另档：compile 腿需给临时 Cargo.toml 接 auto-lang path 依赖或改发射面；goldens 需定位字节码 60 案。与 aavm 无实用面裁定一致（守护=CI+ta，本债不阻塞合入） | docs/reports/763-baseline-taa.{json,log}；763-final-taa.log；db4e5954b |
| P763-R2 | low | aavm 自举入口（master 预存） | **`auto <repo>/aavm.at` 单文件直跑 auto_link_E0401 `Undefined symbol: P.next in module typeinfo`**——master 主检出（迁移前源码+master 二进制）同命令逐字节同错实证=预存；与七删 CI 流最近五次全红的审计结论同向。迁移侧有效冒烟=命名空间 scratch（smoke-final aavm-namespace exit 0）；自举形态冒烟仍应走 aavm_build_smoke.sh（合并装载）而非单文件直跑 | docs/reports/763-smoke-recheck.json；763-ci-audit.md |

### PLAN-765 复审登记（2026-10-12）

| 编号 | 优先级 | 域 | 描述 | 锚点 |
|---|---|---|---|---|
| P765-D1 | low | VM 宿主内存 | idle 相位 ~1MB/min 线性缓漏未归因（1h 实测 +59.3MB/59.7min,AC-1 门 0.1MB/s 的 6× 余量内,线性不平台）。候选=每响应仍余 3 份全文瞬态(body/转义缓冲/VM Value+池)×2 拍/s 的堆记账漂移、消息批全窗重绘路径。后续杠杆:载荷池化复用/`unconditional-rendering` feature 退役评估(PLAN-708 基线启用项)。判定阈值:长寿实例(≥12h)私有内存超 ~1.2GB 再升级优先级 | docs/reports/765-t01-attribution-memos.md 后记⑥;soak tmp/soak-p765-1h.json(musk worktree,临时) |
| P765-D2 | info | 跨仓仪器 | ~~musk soak 仪器 slopeMBPerMin 单位 bug~~ **已修(musk plan-104-dev 9794aa1/0e06161,2026-10-12 核验)**;AC-01 已按真值重判 pass(idle 0.717MB/min 对门 8.4× 余量) | docs/reports/765-t01-attribution-memos.md 后记⑤;musk 104 evidence §T-03 |
| P765-D3 | info | 跨仓仪器 | bigpage-matrix.mjs 收尾击杀假象(try/finally 无 catch:click isError 抛错→finally taskkill→"VM EXITED code=1" 先于错误栈打印,被误读为进程自退;musk T-03 因此曾 blocked on 765-R2)。**765-R2 已定谳为假象非产品缺陷**(纪要后记⑦);修复归 musk 侧(click 补 value+收尾击杀标记,两行修,交接文案在案) | docs/reports/765-t01-attribution-memos.md 后记⑦ |

## v0.6-dev debt and review records

The following unique review and debt sections are carried forward from v0.6-dev. Their historical attachment paths and source commits remain unchanged; Plan 767 is now PLAN-772 in the current ledger.

## PLAN-772 独立复审（2026-10-12，revision 2，修复重审 pass）

以下为合同内阻塞缺陷与修复候选，必须在本计划修复后重新复审；登记不代表允许挂债收口或合入。受审提交 `033642a27d7404dee5797b195a9b7c680fe6ece5`，完整反例与任务路由见 [独立复审报告](attachments/767/review-codex-r2.md)。

**销号收据**：三项均已在 `4cc4645021f029459a3b870c34a23eb16bc4ce59` 修复。原 needs_fix 的独立复审者重放冻结 16 项、新增 48 项不变量检查及 scoped 门禁后确认 closed，无遗留阻塞。保留历史缺陷描述，当前结论见 [独立修复重审](attachments/767/review-codex-repair-4cc464502.md)。Plan 为 reviewed（8/9），T-09 尚未执行。

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P772-R1 | P1 / closed | HIR 身份 | Descriptor::domain 将未知三重身份降为 Core，程序化 bind/verify 与 writer 可接受未知 schema/revision/profile；三维分别复现，共六反例。精确注册身份随行并受控拒绝，不以 CLI registry 正确为豁免。 | experimental/ac-core/src/descriptor.rs:245、2111（受审树）；PLAN-772 T-02/06/07/08，AC-01/05；owner=767 work |
| P772-R2 | P1 / closed | HIR 类型可信门 | 签名 TypeUse 查表失败默认 I32，params/result TypeId(9999) 分别获 Checked 后 native 越界 panic；补所有签名引用验证和永久正反控制。旧默认逻辑不是本合同豁免理由。 | experimental/ac-core/src/verify.rs:226、255；native.rs:91（受审树）；PLAN-772 T-02/06/07/08，AC-04/05/06；owner=767 work |
| P772-R3 | P2 / closed | 设计收据 | design.md 的减法溢出公式写为 MIN-b/MAX-b，实际后端正确为 MIN+b/MAX+b；修收据并重绑证据，不照错误文档改正确实现。 | docs/reports/767-scalar-i32/design.md:112（受审树）；PLAN-772 T-01/07/08，AC-07；owner=767 work |
## PLAN-745 new 取号核查（2026-10-06）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P745-D1 | high | 中央取号 | scripts/new-plan.sh 的 `ls active-glob archive-glob \| grep -q .` 在 `set -o pipefail` 下，某目录无匹配导致 ls 非零，即使另一目录已有同号也漏检；本次 .next-id=744 与既有 744-vm-sqlite-module.md 冲突时误建了同号骨架。已撤回本次未跟踪骨架，再由中央脚本取得745，未覆盖旧744，计数现746。脚本还缺跨写者排他锁；修复应在独立worktree建立统一排他取号与active/archive重复控制，不在主检出顺手改代码。 | scripts/new-plan.sh:33；docs/plans/745-ac-source-checked-hir-native.md §4.3；owner=后续取号机制修复工作，未编号 |
## PLAN-741 复审批（2026-10-04，plan-741-dev @ 4dc4da636 同基线对照裁定——零新增债务，仅归档对照证据）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P741-R1 | info | 日常档红对照 | **PLAN-741 复审 cargo t 26 红裁定为非本回归**——worktree 基线 951b6c70f 上 `cargo t --no-fail-fast` = 4945 绿/26 红/1533 skip；同基线 scoped 对照（主检出 0d7c7f024，crates 与基线一致；PLAN-741 零 crates diff）：14 例同红（musk p053×3/p054×2、plan707 sse、plan502_m3、plan498_area、plan484_024、ffi_dual_017、dep_parity_017、projector_counter、plan606 gallery_029——**全部落入 THR-D3 既有清偿族**）+ 12 例 scoped 串行绿（并行负载 flake，与 THR-D4 同模式）+ 4 例 filter 未命中（schema_drift/docs_gen fence、ash_leak_probe 环境族）。无新增挂账项；本行为跨仓跟进类红的又一同基线实证样点 | PLAN-741 §9 复审记录；docs/reports/741-ac-hir-native/verification.md §4.1（入库后可解析）；THR-D3/THR-D4 |
## 执行吞吐治理第二批挂账（2026-10-02，PLAN-726 立项分批裁定：第一批四项见 726，余量在此）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| THR-D1 | ~~medium~~ **已闭合（PLAN-873，2026-10-29）** | 构建面 | **crate 拆分前置测量——已测+已决：暂不拆**。测量（隔离 target/无 sccache/≥3 样本中位）：冷 check lang 80.0s（其中 ~25s 为根包默认特性拖的 UI 图形闭包 O1）、core 55.5s、ui 84.2s、man 9 成员反最慢 105.9s（O3=成员数非冷成本杠杆）；温态单行函数体改动=4 crate 跨 2 仓 check 6.9s、`test --no-run` 27.4s（lang），man 1.2s/4.9s；mtime 链地板 5.9s 主导（O2）。结论=拆分收益上界 ~0 冷/<2s check/估算 10-15s 测试二进制，不立项；触发条件 T-A..T-D 与"先拆 trans"范围草案见 [build-cost-baseline.md](../specs/repository-boundaries/build-cost-baseline.md)；唯一跟进替代手段 A1（ui-iced 出 auto-lang 默认特性，独立签核小计划）。原始样点（2026-10-02 57s/17G/801 次）为历史对照 | .cargo/config.toml jobs=12；sccache --show-stats；PLAN-873 归档（docs/plans/archive/873-build-cost-and-member-split-decision.md）；.measure/logs 本地证据 |
| THR-D2 | medium | 构建面 | **共享 target/链接缓存评估**——REG-3 已实证共享 target 候选撞名红（auto-edit.exe 撞名翻转策展测试），评估带产物命名空间隔离的跨 worktree 共享方案；未评估不实施 | 本文件 REG-3；clean-autolang-targets.cmd |
| THR-D3 | medium | 验证信号 | **master 14 红族清偿**（musk p053×4/p054×2/plan606/projector/plan707/e4→PLAN-726 承接/app_registry×2/desktop_protocol/iced renderer/a2vue 金样/plan484 streaming）——跨仓跨域，逐族立项；目标=验证信号零噪音、复审零定案税 | 711 §10② 红册；PLAN-715 批收据基线 |
| THR-D4 | low | flake 族 | **ffi_dual_019 / plan502_m3 并行负载序敏感 flake**——批量档观察名单积累复现率，频率上升再立项查并发交互 | 本文件 REG-2；PLAN-715 登记 |
| THR-D5 | low | release 档 | **release 档红册治理**（~254 环境红+tests/ 编译 rot 残余）——非维护门但偶发消费（P712-D4 陈旧产物观察） | P702-D2；release_full3.log 分诊 |
| THR-D6 | low | 走查基建 | **实机走查脚本沉淀**——主检出 `.tmp-vm-*` 一次性脚本族（20+ 件未跟踪）收编入 `.agents/skills/autoui-verifier/scripts/` 标准件（AGENTS.md 既有要求），消除每次走查重写成本 | 主检出 .tmp-vm-*；autoui-verifier 技能 |
| THR-D7 | low | 术语残件 | **725 计划落定后其文档内残存 10 处「谳」→「案」清理**（2026-10-02 出清批遗留——当时该文件由并行起草会话持有未动） | docs/plans/725-typed-frame-incremental-pipeline.md |

### P723（2026-10-01，28应用图文介绍素材核查）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|

### P722（2026-10-01，网站 Apps 介绍复审）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|

### P716（2026-10-01，供③ 确认复核件降级挂账——plan_revision 2 用户裁定）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|

### P706 r2 收口批（2026-09-30，work 阶段定案的非本回归缺陷另立记账）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| ~~P707-R1~~ | high | async http 直驱臂（e4） | **已清偿（2026-10-02，PLAN-724 T-02）**——真因勘定=**测试侧违反 managed 提交协议**（非派发缺陷、非 detached 桥分离）：e4 三臂直接 `spawn_async_http_handle`/`spawn_async_http` 提交 managed job（999_001/999_101/999_102）却未先 `register_live_op`，707 `submit_client_job` 的 cancel-before-install 闭合（still-live 复查）在 spawn→登记窗口内发现令牌缺席 → 立即 abort 刚提交的任务 → 请求恒不到线 → 30s `recv_timeout` 恒红。生产 shim 全部先 register（stdlib.rs 5367/5390/5413/5434 等在案）。修复=测试改走生产协议：register→submit→wire 断言→消费配对（plain 臂增验 managed 完成落表 `Structured{status:200}`）+`cancel_live_op` 幂等清理，并钉住未登记反例（abort 句柄 submit 返回前回收 + 无令牌永无可消费结果）。取消守卫零改动；plan712（2/2）与 plan707_cancel（5/5）复证绿；修复后单跑 0.46s。公开入口覆盖保持：直驱两点即公开 native shim 的唯一 send 汇聚处，默认头/query/body wire 断言原样 | stdlib.rs e4 模块（default_headers 三臂+未登记反例臂）；`cargo t default_headers_reach_wire_on_plain_get` 绿日志（work 阶段在案） |


### P708（2026-09-29，实施方案审查：待核实风险）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|

### P683（2026-09-22，Plan 683 rq-remote-renderer 方案 2 执行登记）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
### P684（2026-09-22，Plan 684 gallery 示例修复批 work 执行登记）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
### P693（2026-09-23，Plan 693 native-exe-tri-mode work 执行登记）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| ~~P693-D2~~ | medium | desktop 接入跨仓配对 | **已销号（PLAN-698 T-04，2026-09-23）**——形态勘定=子进程（库形态被 winit Windows 单事件循环结构性否决，RecreationAttempt 实锤）；`spawn_desktop_daemon` 孵化 `auto rqhost --pipe autodesk-rqhost-desktop-<pid>` + AUTO_DESKTOP_ENDPOINT env 注册表发布（命名裁定定稿）；003 converter.exe 全环录证（adopt→开窗→v2 帧→EOF 回收→末窗自退，reports/p698-batch/T04-desktop-pairing.md）。SD-04 落 ui/overview.md；WM 深度集成仍归 auto-os 侧后续 | renderer.rs run_session Desktop 臂；rqhost.rs spawn_desktop_daemon；desktop.ps1 |

### PLAN-698（2026-09-23，Plan 698 desktop-substrate-hardening-batch work 执行登记）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
## PLAN-741 交付后质量复审（2026-10-04）

复审基线c1ac219e7，结论needs_fix。~~均未清偿~~ **已全部清偿（2026-10-05，PLAN-741 r2 Phase 2）**：
用户裁定不另开合同，激活741以plan_revision 2追加Phase 2修复；独立代理复审pass
（44/44测试、六反例全翻转），交付合入v0.6-dev@52c67d3df。清偿证据：
[741归档](741-ac-hir-native-core.md) §9 Phase 2记录；
原始报告：[复审报告](../reports/741-quality-review-20261004/REVIEW.md)。

| id | 级别 | 问题与实际证据 | 修复方向 |
|---|---|---|---|
| P741-QA-01 | P1 | bool icmp结果i8与local/ABI i32冲突；check绿而build panic101或后端拒绝 | 统一bool表示并补绑定/参数/返回原生测试 |；**已清偿**（r2 T-09 icmp_bool 唯一出口uextend归一+bool原生正例（bool-if exit3/bool-abi exit5））
| P741-QA-02 | P1 | 按eval_args索引校验而非bindings映射；异类型合法调用被拒、非法调用获Checked | 按映射检查类型，保留求值顺序 |；**已清偿**（r2 T-10 bindings映射制类型核对+双射校验（binding-swap原生exit9/swap类型不配check拒绝））
| P741-QA-03 | P1 | 两函数可共享异签名body且check绿；native参数索引panic101 | function/body双向owner及唯一归属检查 |；**已清偿**（r2 T-11 function↔body双向归属（shared-body-owner/same-sig/stolen全verify.owner-mismatch拒绝））
| P741-QA-04 | P1 | receipt写失败exit1，exe已更新、obj仍旧 | 制品准备/发布事务与失败回滚，补发布失败测试 |；**已清偿**（r2 T-12 暂存-备份-发布-回滚事务（发布失败exe/obj哈希不变+旧exe实跑；回滚测试还实抓并修复同stem备份名碰撞））
| P741-QA-05 | P2 | README多传ac-probe且示例无d_entry；真实exit2/entry.not-found，归档链接陈旧 | 统一命令/命名、可运行fixture和链接，复制运行验证 |；**已清偿**（r2 T-13 README真实bin名/带入口fixture/归档链接/schema笔误（三命令逐字复制运行全过））
| P741-QA-06 | P2 | rustc/reg发现直接output无deadline；执行器先等退出再排pipe | 有截止的统一执行器与并发输出读取 |；**已清偿**（r2 T-14 全子进程硬截止+并发管道读（1s截止杀挂起helper、>126KB输出不阻塞单测））
| P741-QA-07 | P3 | tests/common/mod.rs descriptor未使用warning | 清理并覆盖all-targets健康检查 |；**已清偿**（r2 T-15 未用导入清除+verify脚本all-targets零warning门）
## PLAN-741 r2 合入后复核（2026-10-05）

基线965b368a2，needs_fix；旧四项P1常规反例已确认修复，44/44原型测试通过。
~~以下为新增/扩展边界，未清偿~~ **已全部清偿（2026-10-05，PLAN-741 r3 Phase 3）**：
独立代理复审pass（AC-16..20全过、原型52项+60s证据测试、watchdog 60.05s准时拒绝、
cargo t双侧同基线归因零新增），交付合入v0.6-dev@a0b3750c4。清偿证据：
[741计划](741-ac-hir-native-core.md) §9 Phase 3记录；
原报告：[r2复核报告](../reports/741-quality-review-20261005/REVIEW.md)。

| id | 级别 | 观察 | 修复方向 |
|---|---|---|---|
| P741-R2-QA-01 | P1 | 入口块自环check栈溢出0xC00000FD；断开双块循环check0 | 先做完整块图无环/可达性验证，失败后阻止递归走查 |；**已清偿**（r3 T-19 块包含图结构门（显式栈DFS全可达+入边不变量、结构失败阻止走查；复审代理自构3块环/else回边反例全拒、两报告输入定位拒绝））
| P741-R2-QA-02 | P2 | 子进程退出后reader join不受截止约束；持pipe后代反例114.963s仍未返回 | 进程与输出收集共享deadline，补继承pipe反例 |；**已清偿**（r3 T-20 单一单调截止覆盖等待+输出收集（Job Object KILL_ON_JOB_CLOSE 管控子树、reader全出口回收；watchdog实测60.05s准时拒绝 vs r2实测114.96s挂起；read_to_end+lossy修截断成功））
| P741-R2-QA-03 | P2 | 收据暂存写失败遗留已链接.tmp exe；旧exe/obj保持不变 | stage所有权/统一清理覆盖准备/备份/发布失败 |；**已清偿**（r3 T-21 publish暂存所有权全失败出口回收（含已链接exe）+link.restore恢复诊断+占位目录保护；复审helper实测staged_exe_left=false）
| P741-R2-QA-04 | P3 | archive内frontmatter仍reviewed，与merge receipt的archived不一致 | 修正簿记，保留历史与revision |；**已清偿**（r3 T-22 状态/指针簿记（复审方激活+本轮核对一致；最终归档由本merge完成））

2026-10-05 用户明确再激活：[PLAN-741 Phase 3](741-ac-hir-native-core.md)，revision 3、executing。
上述 P741-R2-QA-01..04 由 T-19..T-24 / AC-16..20 跟踪；本次仅合同修订，
未经修复及独立复审不销账；旧 P741-QA-01..07 已修证据与历史记录保留。
## PLAN-743 合入后独立复核（2026-10-05）

基线 fa3abe476，needs_fix；用户授权激活 [PLAN-743 Phase 2](743-acc-bootstrap-hir-contract.md)，
r2/executing。18/18 既有测试通过、旧 F-01/F-03 已修，以下新问题待 T-08..14 / AC-09..14 闭环。
证据：[独立报告](../reports/743-quality-review-20261005/REVIEW.md)，本次不预销账。

| id | 级别 | 观察 | 修复方向 |
|---|---|---|---|
| P743-QA-01 | P2 | 跨行字符串里的 pretend() 被扫为调用；MD-506 认可换行恢复 | 字面量整体屏蔽/行号回归，复核观察和结论 |
| P743-QA-02 | P2 | Meter.len/new、真实 CG.new/Ar.new 被标 native-runtime | 接收者/owner 证据优先，未知保守分类 |
| P743-QA-03 | P2 | 无绑定/缺证据/空决定被 CHECK-OK | provided schema/证据绑定校验+完成态严格门 |
| P743-QA-04 | P2 | 必经路径常量溢出允许变编译期错误，observable/运行 trap 改变 | 保留 runtime trap，澄清编译期语境和 effect 术语 |
| P743-QA-05 | P2 | A2 源码误称 existing，候选①要 A8、候选②缺 A9 前置 | 分 HIR/源码状态，语料与无环能力前置对齐 |
| P743-QA-06 | P2（新鲜度） | 当前8决定/9绑定 stale，漂移拒绝正确 | 逐条语义重核后校准，不 blind hash update/exempt |
| P743-QA-07 | P3 | T-05/T-06 未勾与6/6/已修收据矛盾 | 历史勾选校正，新 Phase 待办/最终归档一致 |
## PLAN-743 r2 合入后复审 / Phase 3（2026-10-05）

基线 5983f8aeedeae2dc5769f9a0820eec4b722d4c6d，needs_fix；[报告](../reports/743-r2-quality-review-20261005/REVIEW.md)。
上节 r1 反例修复已核验（41/41、真实47决定新鲜）；该历史待办描述由本节取代，剩余保证由以下新 ID 跟踪，不把新增缺口抹成已闭环。
用户授权激活 [743 Phase 3](743-acc-bootstrap-hir-contract.md)，r3/executing，T-15..21/AC-15..20；仅合同，本轮不销账。

| ID | 级别 | 观察 | 修复 |
|---|---|---|---|
| P743-R2-QA-01 | P2 | 本地同名 IO/print 仍 native，跨 owner/无 owner 方法升级为 self | 当前 owner/冲突证据优先，unknown 保守 |
| P743-R2-QA-02 | P2 | evidence 未在同条绑定，改变内容严格门仍绿（当前真实决定无此缺口） | 同条证据 hash 覆盖和变化拒绝 |
| P743-R2-QA-03 | P2 | resolved family 删除 decision 仍闭环绿 | 适用决定引用与 open 去向真实校验 |
| P743-R2-QA-04 | P2 | kind/conclusion/bound/evidence 错误类型抛 traceback | 字段/元素类型先验、定位受控拒绝 |
| P743-R2-QA-05 | P2 | canonical R3 旧摘要与新正文冲突，报告 CLI 仍 ac-probe | 新 SD-07 同步摘要/正文，SD-06 工具政策，真实命令对账 |
| P743-R2-QA-06 | P3 | archived 13/14/T-14未勾、模块executing/r2、归档两链接失效/ledger旧指针 | 历史据实勾选，新Phase独立待办，merge核对终态/索引/链接 |
## PLAN-743 r3合入后复审 / Phase4（2026-10-05）

基线8e8f6f19b96516fdbc9d4c893297fa1757a7aad4，needs_fix；[新报告](../reports/743-r3-quality-review-20261005/REVIEW.md)。
上一轮未绑定证据、本地遮蔽/跨owner与canonical摘要/链接等反例已修；63/63和当前真实47决定绿，剩余保证由以下新ID跟踪。
用户授权激活[743 Phase4](743-acc-bootstrap-hir-contract.md)，r4/executing，T-22..27/AC-21..24；本轮仅合同，不修工具，不预销账。

| ID | 级别 | 观察 | 修复 |
|---|---|---|---|
| P743-R3-QA-01 | P2 | 被类型检查淘汰的决定仍入引用索引，evidence=17在族consumer处TypeError | 只消费验证记录/提前受控拒绝，引用组合负例 |
| P743-R3-QA-02 | P2 | subject/hash覆盖可代替evidence覆盖，严格门假绿（真实七族证据完整） | evidence相关性独立且必需，移除OR旁路 |
| P743-R3-QA-03 | P2 | 导入IO/List/File/process和Meter参数IO被标native | qualified宿主准入包含导入/局部绑定冲突，未知保守 |
| P743-R3-QA-04 | P3 | archived20/21、T-21未标完成、P743-3活动指针失效 | 历史补据实完成，新Phase另列；final所有指针/计数统一验收 |
## PLAN-741 r3合入后复审 / Phase4（2026-10-05）

本节新增发现不撤销前两轮已修的具体证据，也不沿用r3“全出口已回收”覆盖新反例。
[报告](../reports/741-r3-quality-review-20261005/REVIEW.md)基线f6a945db8，needs_fix；
依用户授权激活[741 Phase4](archive/741-ac-hir-native-core.md)，r4/executing，T-25..30 / AC-21..24。
~~本轮只复审/合同，不实施、不预销账~~ **已全部清偿（2026-10-05，PLAN-741 r4 Phase 4）**：独立代理复审pass（AC-21..24全过、death-watch反例5/5零泄漏、locked-cleanup全要素、60s生产路径准时拒绝、worktree红集⊂基线零新增），交付合入v0.6-dev@8fdae8c11；canonical SD-07/08已沉淀、live ledger P741-6已投影。清偿证据：[741计划](741-ac-hir-native-core.md) §9 Phase 4记录；原报告：[r3复核报告](../reports/741-r3-quality-review-20261005/REVIEW.md)。

| ID | 级别 | 观察 | 修复/跟踪 |
|---|---|---|---|
| P741-R3-QA-01 | P2 | 公开run_exe约60.106s返回link.deadline后自有后代仍活；时序相关，另次正确回收。先spawn再约束、约束失败静默None/detach有缺口 | 受控启动及失败安全收口/reader回收，T-26，AC-17/21 |；**已清偿**（r4 T-26 受控启动（CREATE_SUSPENDED→入 Job→ToolHelp 恢复，约束前窗口消除）+约束失败受控拒绝（安全收口零泄漏）+reader 全出口回收；death-watch 反例 5/5 零泄漏、public-60s 60.05s 准时拒绝且后代回收）
| P741-R3-QA-02 | P2 | 真实共享锁使owned暂存exe不能remove；收据准备失败只报link.receipt，未列该残留/清理错误，旧三件套不变 | 清理错误/自有路径/准确事务状态汇总，T-27，AC-18/22 |；**已清偿**（r4 T-27 清理错误全量汇总（link.cleanup：原失败+提交状态+残留自有路径+实际 OS 错误；目录=用户占位不删不计）；复审 locked-cleanup 实测 staged_exe_left=true+全保留标志、库内共享锁测试锁定）
| P741-R3-QA-03 | P3 | archived23/24、T-08漏勾与r1/r3收据矛盾 | 根据收据补T-08，重开T-20..24验收，新六任务；最终完成ID计数/链接断言，T-28，AC-23 |；**已清偿**（r4 T-28/merge T-08 据收据补勾、重开 T-20..24 依 r4 任务关闭、最终计数 30/30 与归档断言一致（本轮 merge 收口））

root门禁观察（非新增AC原型缺陷）：daily4971全跑4935通过/35失败/1超时；
超时ffi_dual_018单独2.532s通过。旧THR-D3/D4及阶段报告包含对应族，但本轮未逐个完成35红对照，
不得写成required daily gate绿或“新基线零新增已证实”；正式失败清单已入报告，T-29负责修复后复验/归因。
## PLAN-741 r4合入后复审 / r5 Phase5（2026-10-05，未修复）

绑定HEAD7b9c6948c；[独立报告](../reports/741-r4-quality-review-20261005/REVIEW.md)、[同ID修复合同](741-ac-hir-native-core.md)。r1..r4实施/原债项销账为历史，不删除；本轮54测试/一键13步/公开60s回收通过。

- P741-R4-QA-01 / P2：link_object_staged非零及执行器错误出口吞暂存exe清理失败；真实共享锁OS error32、残留不入诊断，旧成功三件套不变。T32/AC25，SD09兑现SD08，不降为informational。
- P741-R4-QA-02 / P3：archive内4个历史报告链接用active相对路径而失效；T33/AC26，必须最终真实归档门。

尚未实施产品修复。r5 executing/22-of-35，只写证据/合同/导航；canonical/live ledger留pass后merge。P741-3..6旧archive指针激活后暂缺，最终必须全部恢复；不占新号、不碰其它计划工作树。
## PLAN-743 r4合入后复审 → r5 Phase5（复审2026-10-05；2026-10-06补齐落地，未修复）

绑定HEAD c865adf66a75099df07113b053eb9d19e92986a3；[独立报告](../reports/743-r4-quality-review-20261005/REVIEW.md)、[执行合同](743-acc-bootstrap-hir-contract.md)。

- P743-R4-QA-01 / P2：mut/方法及裸调用参数遮蔽漏判，误升级native；T30/AC26。
- P743-R4-QA-02 / P2：合法JSON manifest容器形状错误traceback；T31/AC27。
- P743-R4-QA-03 / P2：非法语义/stale/重复先插入记录仍进入消费者；CLI正确拒绝，无假绿；T29/AC25。
- P743-R4-QA-04 / P3：归档6个报告链接失效，r4断言未检查；T32..33/AC28。

仅复审/合同激活，产品未修复，不宣称销账；83测试、fresh47、旧27/27/ledger真实通过。SD09/canonical/derived ledger留r5独立pass后的merge；激活导致P743-3..6旧archive指针暂缺，最终归档必须全部恢复。

2026-10-06补齐激活文档，当前22/33；原83测试/47fresh为复审基线历史证据，主线另有5条AutoAC Spec过期绑定待T28/T30逐条重审。现有741 r5合同/债项原字节保留，未实施743修复。b'\r\n'  - **已清偿**（r5 T-32 两出口经共享 discard_own_staged + with_staged_cleanup 汇总（link.cleanup：原失败+残留完整路径+OS 错误+NOT committed+恢复办法）；复审 nonzero/timeout 实测 path/cleanup_in_diagnostic=true、os error 32、旧三件套不变、released_cleanup_ok=true）b'\r\n'  - **已清偿**（r5 T-33 计划 7 处链接改 ../../reports（归档终态可解析）+ final_assertions.py 三态门；复审逐条验证 5 目标自 archive 父目录可解析（覆盖原 4 断链超集）；本轮 merge 归档后以 archive 模式复跑 35/35 全勾门收口）
## PLAN-741 r5合入后复审 → r6 Phase6（2026-10-06，待修）

基线6baed9bba84016dd8610221a9a0358195444385e；needs_fix仅P3验收/证据，r5核心P2修复已通过真实当前库nonzero/60s共享锁及58测试/一键13；不重新挂旧核心缺陷。
- P741-R5-QA-01/P3：archive current34/total35但35唯一任务已完成，最终断言不检查metadata，错误/缺数字仍通过。T36/AC28。
- P741-R5-QA-02/P3：active只检查模拟archive，实际父目录7断链仍通过；当前真实archive链接已正确。T36/AC29。
- P741-R5-QA-03/P3：旧反例任意取第一个缓存rlib可选旧库；r5当前摘要54/lib14过期（实际58/lib15）。T37/AC30。明确当前Cargo artifact重放已证实产品修好，旧库结果不得冒充回归。
详见 ../reports/741-r5-quality-review-20261006/REVIEW.md。同741激活r6 current26/total38，未实施修复/未销账；仅最终断言/文档证据范围。canonical/live ledger保持原状态，P741-3..7暂态archive指针留最终归档恢复。
## PLAN-743 r5合入后独立复审 → r6 Phase6（2026-10-06，激活时未修复；现已清偿，见后续复审）

基线9111c21e53ccd9a81554bfd4764c540fdfdcad21；needs_fix，旧110测试/旧四类反例/47fresh/确定性/归档33门实际通过。
- P743-R5-QA-01/P2：额外绑定文件删除后全局stale但记录仍入可信索引；存在/删除/恢复三段式CLI0/1/0，中间族消费者仍21。T35/AC29。
- P743-R5-QA-02/P2：字段类型错误continue绕过去重，同ID坏记录前后两种顺序均保留合法同ID记录供族消费21；字段合法duplicate对照为0。T35/AC29。
- P743-R5-QA-03/P2：已观察普通参数与local type同名，bare仍type-construction、qualified仍type-qualified，违反SD09绑定在类型升级前优先。T36/AC30。
前两CLI受控非零/no traceback，不误报假CHECK-OK；当前真实人工层未因合成反例被宣称失效。全部复现/修复/SD10见../reports/743-r5-quality-review-20261006/REVIEW.md。同ID激活r6 current26/total38，未实施/未销账/未改canonical或live ledger；P743-3..7 archive暂态留最终merge恢复。741/742/ABI及所有历史pass/merge保留。b'\r\n'  - **已清偿**（r6 T-36 final_assertions v2（frontmatter 必需字段/数值解析、current_step==完成唯一数、total_steps==唯一总数合同派生无硬编码、archived=全完成+archive 位置、同 ID 冲突失败）；上线即抓到执行侧 current_step=35≠34 计数错；受控 fixture 8/8 真实退出码）b'\r\n'  - **已清偿**（r6 T-36 active 模式双链接验证（真实父目录 active 形 + 显式转换模拟归档副本，两行输出、任一失败即 exit 1，模拟不冒充实际 active）；复审确认 fixture 复刻缺陷形态正确非零；本轮归档后 archive 模式复跑收口）b'\r\n'  - **已清偿**（r6 T-37 采纳复审 exact-artifact 脚本（Cargo JSON 按 package/target/profile 唯一绑定库+CLI，无 rlib glob，Cargo 输出与哈希落盘）+ 全量重放；计数更正 54→58（lib15+43）带 provenance 入 r5 verification.md 与归档计划）
## PLAN-741 r6合入后复审 → r7 Phase7（2026-10-06，未修复）

基线d1adc03be39d2897f5dfd7090e0909095cf24465；[报告](../reports/741-r6-quality-review-20261006/REVIEW.md)、[同ID合同](741-ac-hir-native-core.md)。核心同源无新故障，17/17独立validator控制通过，不重新打开原型/Rust任务。

| ID | 级别 | 真实缺口 | 修复与验收 |
|---|---|---|---|
| P741-R6-QA-01 | P3 | fixture固定active文件，最终归档后FileNotFoundError；只修输入后T35冲突mutation为零次替换，反例exit0 | T39/AC31，active/archive来源、动态实际翻转、预期诊断与mutation核对 |
| P741-R6-QA-02 | P3 | 两模块741导航仍executing且指向缺失active文件；final_assertions只验Plan/ledger而遗漏README/导航，仍ALL-PASS | T40/41、AC32，最终门明确覆盖README/两模块/全部指针，实际归档后遗漏导航更新负控制非零 |

同741激活r7，current36/total41；未实施/未销账。只重开T36/T38，保留历史pass/merge；不改canonical行为/live ledger，P741-3..8暂态留最终归档恢复。
## PLAN-743 r6合入后独立复审清偿记录（2026-10-06）

reviewed_commit=8b17e4de8851cdf37ccdce76a82f78422cf8bb15，outcome=pass；[独立报告](../reports/743-r6-quality-review-20261006/REVIEW.md)、[归档计划](archive/743-acc-bootstrap-hir-contract.md)。原r5反例/激活时待修文字为历史，本段为三个743债项的当前终态；不修改741或其它计划债项。

| ID | 当前状态 | 独立验证 |
|---|---|---|
| P743-R5-QA-01 | 已清偿（r6 T35） | 绑定文件存在/删除/恢复CLI0/1/0，consumer21/0/21，缺失文件不再入可信消费者 |
| P743-R5-QA-02 | 已清偿（r6 T35） | 错类型/合法duplicate双顺序及缺字段双顺序整组consumer0；错误ID容器类型受控拒绝无traceback |
| P743-R5-QA-03 | 已清偿（r6 T36） | 原参数/local type同名bare/qualified保持unknown；7组普通/mut方法、let/var/use控制通过，无冲突正例维持 |

128/128、真实strict47/146/7、确定性/manual原字节/三方一致及actual archive38/38/all P743指针通过。保持743 archived/r6，不新增修复phase；审查treeguard clean后已清理，Category A未跑Cargo/native/docs_gen。；**已清偿**（r7 T-39 fixture_tests.py 生命周期重写（计划源自动检测 active/git 历史重放归档态；冲突变换按真实行状态翻转恰一行+断言实际修改；状态变换通配 set_fm；全部变异经 assert_modified）；两矩阵 21 用例 + 全 PASS（含 archive 态 git 历史重放与全完成合成控制））；**已清偿**（r7 T-40 final_assertions v3 扩到 prototype README 741 链接与 auto-hir/auto-ac 741 导航行（状态生命周期一致+行号定位+--repo-root 沙盒负控制）；本轮归档后 archive 模式复跑收口）
## PLAN-741 r7合入后复审 → r8 Phase8（2026-10-06，未修复）

基线18beff64b4ceefa1e7f4176296f5e37f77dd6da1；[报告](../reports/741-r7-quality-review-20261006/REVIEW.md)、[同ID合同](741-ac-hir-native-core.md)。实际归档41/41与导航正确，核心同源；原缺文件/零操作已修，不重新挂旧缺陷。

| ID | 级别 | 当前缺口 | 修复与验收 |
|---|---|---|---|
| P741-R7-QA-01 | P3 | 两个导航控制未实际运行，总数固定+2；归档7报9、双源17报21且记录称已验证 | T42/AC33，纳入实际控制列表、失败传播、按执行记录计数，旧日志保留注明过期 |
| P741-R7-QA-02 | P3 | 必需README Plan引用缺失、README/模块/P741 review指向其它存在的归档Plan均仍ALL-PASS | T43/AC34，必需引用存在及规范唯一741目标严格比较，active暂态限定规范archive/741 |

同741激活r8 current38/total44，只重开T39..41，新增T42..44；未实施/未销账，不改Rust/行为Spec/live ledger，P741-3..9归档暂态由最终merge恢复。742/743/ABI及历史收据保留。；**已清偿**（r8 T-42 两矩阵导航控制以 add_external 进入统一 cases 真实执行（各带沙盒 repo root）+ 总数从执行记录派生（固定 +2 删除）；控制性确认 forgotten-nav-update 期望改 0 → fixture 整体非零（失败传播）；--source auto 实测 25 用例全 PASS）；**已清偿**（r8 T-43 final_assertions canonical 目标身份检查（README 必须存在 741 计划引用；README/两模块导航/全部 P741-* review 指针解析后必须恰等于 docs/plans[/archive]/741-ac-hir-native-core.md，错目标失败含 expected/got 与 entry ID；激活期 canonical_archive 尚不存在=显式列暂态）；4 个 identity 沙盒负例 + 反向验证旧版门假通过全部实证）
## PLAN-745 r1 最终独立复审（2026-10-06，待修）

reviewed_commit=b3cd8171966281a42f96187780342ce0ff51c5fb；needs_fix；[最终报告](attachments/745/review-r1/REVIEW.md)、[计划](archive/745-ac-source-checked-hir-native.md)。同一实现树保留，执行中1/9；本轮仅复审/证据/簿记，没有修复、合入或规范沉淀。原92绿/74例/两脚本通过为真实局部证据，不能覆盖本轮反例。

| ID | 级别 | 合同内缺口 | 修复/验收 |
|---|---|---|---|
| P745-R1-QA-01 | P2 | 非括号RHS/callee跨行仍check0 | T02/05、AC02；换行边界正反控制 |
| P745-R1-QA-02 | P2 | 用户ac_start/ExitProcess过Checked却native符号冲突 | T03/04/05、AC02/05/06；隔离native内部/用户名字空间，不静默保留源码名 |
| P745-R1-QA-03 | P2 | 作用域逃逸指return，双分支终结后语句指前面的if | T03/05、AC04；精准出错token/span，纠正N09宽oracle |
| P745-R1-QA-04 | P2 | Auto关键字当名字；!与转义str误分类 | T02/05、AC02/04；保留关键词和识别但排除的诊断 |
| P745-R1-QA-05 | P2 | source测试无截止output/先wait后read堵管道；合法20K trace控制93ms，错误顺序2s仍阻塞 | T05/07、AC05/06/08；有限截止、并发采集、后代/全部出口回收 |
| P745-R1-QA-06 | P2 | HIR trap结构断言、实际Bundle删let/错type/越域变异、source SENTINEL永久门缺失 | T03/05/07、AC01/03/05/06；真实变异/不变量oracle/失败传播；独立source三件保留已通过，不报告产品破坏 |
| P745-R1-QA-07 | P3 | inventory --output误作文件，误称manifest未跟踪而推merge重扫 | T06/07、AC07；正确strict47已过，纠正证据/策略，不自动重hash |
| P745-R1-QA-08 | P3 | source/HIR各复制Checked后构建管线，未兑现共用合同 | T04/05、AC06；同一构建入口，两模式回归 |

这些项未清偿；登记不等于批准延后。SD01/03及盘点策略待修后重新冻结，完整宽度/char保持open；canonical/live ledger保持当前状态。root门禁完整daily29红/tv4红另有原始清单，生产源/config零745 diff且均在历史红集并集；未称门禁绿色或严格同源逐项归因完成。
## PLAN-745 r1 第二轮最终独立复审（2026-10-06，待修）

reviewed_commit=91b37560cffda75cf07cef8620cf524f5d6a3c7c；[第二轮报告](attachments/745/review-r2/REVIEW.md)、[同ID计划](archive/745-ac-source-checked-hir-native.md)。needs_fix/executing/1-of-9；同树保留，未实施本轮修复、合入或规范沉淀。

R1-QA02（native符号）、QA04（关键词/排除）、QA07（盘点误归因）、QA08（共用构建）**已清偿**；QA01/03的具体原反例已修，但新增回归见下；QA05的大输出/普通父进程截止、QA06的trap结构/删let/错type/部分SENTINEL已修，剩余合同项按本轮ID追踪。旧历史段落保留，不撤销具体pass，也不以旧待修文字误称产品毫无修复。

| ID | 级别 | 当前缺口 | 修复/验收 |
|---|---|---|---|
| P745-R2-QA-01 | P2 | 合法多行call/括号闭合后的同行+表达式误拒 | T02/05、AC02/05；括号上下文和真实语句换行边界成对控制，保留C01/C03拒绝 |
| P745-R2-QA-02 | P2 | Rust助手500ms截止实际5016ms仍成功；PS1s实际5044ms；无效UTF8输出被吞 | T05/07、AC05/06/08；执行/采集同deadline，受控子树及全出口回收，字节排空/真实错误传播，两助手均修 |
| P745-R2-QA-03 | P2 | 两Stray分支被提升有效Div，后续死块遮住break/continue目标错误 | T03/05、AC02/04；组合保留Stray诊断可达性，固定实际冒犯token |
| P745-R2-QA-04 | P2 | Bundle第三变异只验异type；publish控制先删旧receipt后仅比较两文件 | T03/05/07、AC03/06；同type越域真实变异、保留三件旧文件的实际publish失败/恢复控制；独立verify.uninitialized-read已证实，不报告产品verifier失效 |
| P745-R2-QA-05 | P2 | 4122字节/4096未闭合括号使编译器栈溢出exit -1073741571 | T02/03/05、AC02/04；深畸形输入受控diagnostic/exit1/无panic，浅合法控制；不偷缩profile或只扩大栈 |

本轮99测试/两脚本/strict47均通过，但不覆盖这些反例；root日常33红/tv4红实录保留、hover隔离1/1通过，未声称严格同源逐项零新增或根门禁绿色。五项未清偿，登记不等于批准延后；SD01/03完整叙述待修后重新冻结，canonical/live ledger保持当前状态。
## PLAN-745 r1 第三轮最终独立复审（2026-10-06，待修）

reviewed_commit=7437eb137a789259f01446da7a170e74031ff7f2；needs_fix；[第三轮报告](attachments/745/review-r3/REVIEW.md)、[计划](archive/745-ac-source-checked-hir-native.md)。原树保留，executing 2/9；没有实施修复/合入/规范沉淀。

| ID | 级别 | 当前合同内缺口 | 修复/验收 |
|---|---|---|---|
| P745-R3-QA-01 | P2 | Rust 505ms 超时返回仍留后代和读线程；PS5.1 415ms 静默窗假成功，后代/输出未收完 | T05/07、AC05/06/08；受控启动子树、实际EOF、统一截止、所有出口回收/错误传播，持管道/延迟写/超时/约束失败控制 |
| P745-R3-QA-02 | P2 | NEST_LIMIT 把合法224字节99层括号当syntax错误；32794字节合法加法链仍栈溢出 | T02/03/05/06/07、AC02/03/07/08；覆盖实际树及后续处理递归，合法与不闭合边界控制；不得静默缩小r1支持集 |

R2-QA01 换行、QA03 Stray 组合、QA04 Bundle同类型越域/三真文件publish oracle已清偿。R2-QA02 字节读取/有界返回局部修复保留，整体转R3-QA01；R2-QA05原不闭合E02已受控，新健壮性/边界问题转R3-QA02。R1其它清偿保持。

本轮104 passed/1 ignored、741 13步/745 12步74例、独立74/74与strict47通过；根日常27失败+1超时，tv4失败未称绿色，新增dep018超时隔离1/1通过。初始PS5.1哈希失败是复审.NET驱动继承PS7模块路径的环境注入，已通过单变量正反控制定位并按计划原命令重跑成功，不记为实施缺陷。
## PLAN-745 r1 第四轮最终独立复审（2026-10-07，待修）

reviewed_commit=dc5e95be757dba647ef758aa283e7e2788015747；needs_fix；[第四轮报告](attachments/745/review-r4/REVIEW.md)、[计划](archive/745-ac-source-checked-hir-native.md)。同树保留，executing 3/9；本轮没有实施修复、合入或canonical/live ledger沉淀。

| ID | 级别 | 当前合同内缺口 | 修复/验收 |
|---|---|---|---|
| P745-R4-QA-01 | P2 | 新PS C#执行器约束失败只杀空Job，挂起子进程仍存活；真实ReadFile错误6被当EOF返回Code0/空输出 | T05/07、AC05/06/08；未入Job进程直接终止+wait，读取/等待等错误传播，有效及真实失败控制、无幸存/无截断成功 |
| P745-R4-QA-02 | P2 | NEST_LIMIT改语法计数仍未批准支持边界；200层完整合法括号426字节被syntax拒绝 | T02/05/06/07、AC02/07/08；保留r1支持或显式new修订边界/诊断/提案/正反验收，不以扩阈值替代合同义务 |

R3-QA01的Rust生命周期与PS静默窗口原反例已清偿；R3-QA02的合法16384链崩溃、99/100层括号误拒已清偿；未完成的边界子项和新PS错误出口按上表追踪。原C/D诊断、符号、换行、Stray和既有oracle没有退化。

本轮112 passed/1 ignored、741 13步/745 12步74例、独立74/74、strict47通过；新增native复杂求值24/baab、trap70空stderr、长链退出300通过。根日常35失败/tv4失败未称绿色；唯一新红名plan643隔离1/1通过。真实Win32失败控制保留原cleanup/result路径，不用全绿banner替代失败传播检查。
## PLAN-745 r1 第五轮最终独立复审（2026-10-07，待修）

reviewed_commit=15fd9263f6f4c400a6ba1d8ec5cb2cae44354d41；needs_fix；[第五轮报告](attachments/745/review-r5/REVIEW.md)、[计划](archive/745-ac-source-checked-hir-native.md)。原同树保留，executing3/9；没有实施修复、合入或canonical/live ledger沉淀。

| ID | 级别 | 当前合同内缺口 | 修复/验收 |
|---|---|---|---|
| P745-R5-QA-01 | P2 | 连续括号塌缩未覆盖1+(1+(…))；4096层完整16410字节与未闭合12314字节均stack overflow，5s仍未返回 | T02/05/07，AC02/04/08；实际非连续及组合路径受控，合法source→Checked通过、畸形诊断无panic，保留优先级/效果/span |
| P745-R5-QA-02 | P2 | 调用/块护栏1000仍未批准入r1/SD；函数体占一层，999可native/1000完整语法已syntax拒绝 | T02/05/06/07，AC02/07/08；保留支持或显式new修订计数/各入口/资源诊断/边界及正反验收，不仅扩大阈值 |

R4-QA01未入Job挂起子泄漏、ReadFile错误6假成功与wrapper传播已清偿（实际native失败控制无幸存）；R4-QA02原200层连续括号误拒已清偿，连续100000层通过，剩余边界转R5-QA02。历轮其它清偿保持；新发现不覆盖掉已经通过的控制。

本轮113 passed/1 ignored、741与745均13步、独立74/74、strict47通过；native300、24/baab、trap70空stderr、混合括号111/5、999call/if通过。root日常33失败/tv4失败未称绿色；唯一新增plan707_cancel隔离1/1通过。完整反例/原始stderr/边界两侧与冻结delta在第五轮报告附件，登记不代表批准延后。
## PLAN-745 r1 第六轮最终独立复审（2026-10-07，待修）

reviewed_commit=522b98a4c27d2064049e188d386f6958721b3a90；needs_fix；[第六轮报告](attachments/745/review-r6/REVIEW.md)、[计划](archive/745-ac-source-checked-hir-native.md)。原同树保留，executing3/9；没有产品修复、合入或canonical/live ledger沉淀。

| ID | 级别 | 当前合同内缺口 | 修复/验收 |
|---|---|---|---|
| P745-R6-QA-01 | P2 | 迭代表达式解析器逗号分支未先归约Bin：f(1+2,3*4)、named/异构bool/嵌套/trace均syntax误拒；同源H09由native111退化为拒绝 | T02/05/07，AC02/05/08；按Call/Paren边界归约当前实参，保留mark/命名映射/求值顺序，补正反永久回归 |
| P745-R6-QA-02 | P2 | 终止分支仅归约前检查顶帧，Bin遮住未闭合Call/Paren，非法源码check/build0；f(1+2缺右括号被丢调用而native3，真SENTINEL三件被覆盖 | T02/05/07，AC02/04/06/08；所有出口归约后检查未闭合帧，准确诊断，无Checked/发布，保留三件 |
| P745-R5-QA-02（块项） | P2 | 调用子项已清偿；块护栏1000仍未批准入r1/SD，999可native/1000完整if已拒，实施侧明确未完成 | T02/05/06/07，AC02/07/08；继续满足原合同，或显式new修订计数/入口/资源诊断/正反验收后获批 |

R5-QA01原4096层非连续括号崩溃清偿；R5-QA02调用边界清偿（20000调用check0、4096混合native4097、未闭合受控），剩余块子项沿用原ID。历轮执行器/来源/Bundle/旧事务清偿保持；额外实参括号只是定位正控制，不能视为批准workaround。

本轮113 passed/1 ignored、741与745均13步、独立74/74、strict47通过；Rust正常与PS9/9真实失败出口无幸存。root日常37失败全部历史共现、tv4失败未称绿色。完整输入/实际PE输出/SENTINEL前后指纹/冻结delta见第六轮附件，登记不代表批准延后。
## PLAN-745 r1 第七轮最终独立复审（2026-10-08，清偿）

reviewed_commit=bb8cb4b4330d505059ea20e7bfe561a93c1051f3；**pass**；[第七轮报告](attachments/745/review-r7/REVIEW.md)、[计划](archive/745-ac-source-checked-hir-native.md)。原同树保留，reviewed 8/9；没有合入、归档或canonical/live ledger沉淀。

| 原ID | 处置 | 独立证据 |
|---|---|---|
| P745-R6-CLOSE-01 | 已清偿 | positional/named二元实参42、嵌套192、异构bool5、trace23/ba、H09恢复111；括号内非法逗号仍拒 |
| P745-R6-CLOSE-02 | 已清偿 | return/let/if/while缺右括号均text/source.syntax准确拒绝；实际M21 check1/build1，exe/obj/receipt三件旧SHA逐件相同 |
| P745-R5-QA-02（剩余块项） | 已清偿，原finding整体关闭 | 无固定嵌套计数护栏；1000if/1500if-else/2048while真实PE、20000if到Checked、深未闭合受控；新增N01..24块流/作用域/循环/trace矩阵全过 |

历轮其它清偿保持；本轮无未清偿合同内finding。114 passed/1 ignored、741/745各13步、独立74/74、strict47新鲜；真实Bundle及执行器失败控制保持。root日常30失败全部历史共现、tv4历史semver失败，不称全绿或严格同源码main对照；生产路径无745 diff。冻结delta与终审HEAD/依赖/Specs/配置无漂移，证据见第七轮附件。T09真实closeout与批回归到期判断仍待执行，既有P745-D1中央取号脚本债务不在本计划修复范围。
## PLAN-745 合入批量回归观察（2026-10-08）

745 的独立源码 profile 合同已通过；以下属于根测试/外部输入的观察，未静默缩减验收或把失败报成全绿。完整原始日志与逐名归因见[合入报告](attachments/745/merge/MERGE.md)。根生产源、配置及依赖清单在落地前后无745变更。

| ID | 观察 | 后续处理边界 |
|---|---|---|
| P745-MERGE-ENV-01 | temp_plan009_t8_transpile_at_app 硬编码外仓 auto-term 输入路径不存在，tt失败 | 后续独立计划修测试环境合同；本次不创建或写外仓路径 |
| P745-MERGE-VERIFY-01 | tb 的55个book金样差异，且未ignore的generate_book_expected在同批成功写外仓金样；并发验证oracle会变化 | 后续独立计划隔离生成与只读验证；无外仓运行前快照，保留现存修改，不重生成/回滚来制造绿色，不等同旧七个parse失败 |

stage3_memory_baseline_n1_3_5 与 plan707_client_sse_poll_close_error_surface 批量失败后，单实例、单job各1/1通过；按负载时序观察记录。tf/tt/tb分别31/34/76失败均保留原始证据，新增未匹配名没有自动归为历史红。
## PLAN-774 状态核查（2026-10-13，规划交接漂移）

| id | 级别 | 领域 | 内容 | 锚点 |
|---|---|---|---|---|
| P774-D1 | medium / closed | 计划交接与取材 | 原共同契约769改为774后，活跃执行指令/意向工作树仍用769，标量前置链接仍指向不存在的旧767文件；770/771仍引用已不存在的769共同契约文件，消费者auto/lib路径亦已迁移。启动实施前校正活跃编号/依赖/取材，历史附件保留来源；这不是已完成实现的缺陷或豁免。774实际drafting 0/8，探针/报告/脚本/共同Spec均未产出。 | docs/plans/774-ac-data-resource-contract.md §4/8、770/771 §0；[状态核查](attachments/774/status-audit-20261013.md)；owner=774 plan handoff |

P774-D1销号（2026-10-13）：770/771确认未改号；774/770/771活跃依赖、执行指令、工作树入口、真实消费者路径及战略/模块导航已同步。历史附件保留来源，当前指纹已刷新；仅引用缺陷关闭，774仍drafting 0/8。证据见[引用更新收据](attachments/774/reference-update-20261013.md)。

## PLAN-770 r2 第二轮最终复审（2026-10-14，待修）

reviewed_commit=`5061c20a9e63b79da0d9bb505f35c40cfb549484`；outcome=needs_fix；
[第二轮报告与重放集](attachments/770/review-r2/REVIEW.md)、[计划](770-ac-text-char-native.md)。
下表为合同内缺口，登记不批准豁免/延期；执行器 gate 13/13 与 ac-core 200 passed/1 ignored、
runtime 20 passed 无法覆盖这些独立 source/HIR/Bundle 反例。原树保留，executing 1/9；
未修改实施源码、合入、归档或 canonical/live ledger。上轮 F-01 marks oracle 已关闭。

| ID | 级别 | 当前缺口 | 修复/验收归属 |
|---|---|---|---|
| P770-R2-QA-01 | P1 blocking | Text Bundle.domain 改 Core/Scalar 后 verify_text 仍发 Checked，native panic | T-02、AC-01/04；精确域前门拒绝，零 native 调用 |
| P770-R2-QA-02 | P1 blocking | 删除 runtime requires 后无 capability、库无 sidecar 仍真实 HIR build0/PE3 | T-02/05、AC-01/04/06；实际运行时需求与 capability/真实库合同闭环 |
| P770-R2-QA-03 | P1 blocking | return/if move 重复释放；短路跳过 move 漏释放 | T-02/05、AC-03/05；完整控制流唯一清理、路径反控 |
| P770-R2-QA-04 | P1 blocking | 默认 view Str 参数可伪转移为拥有返回，caller 双释放 | T-02/04/05、AC-03/04；名义类型与持有权分离 |
| P770-R2-QA-05 | P1 blocking | owned Call/literal 临时借用漏释放；借用 call result 先 FREE 后消费，合法输入 PE70/-7 | T-02/04/05、AC-03/04/05；完整来源与语句尾临时寿命、有效返回控制 |
| P770-R2-QA-06 | P2 blocking | 同源 mut+view、mut 参数借用返回均放行 | T-02/04、AC-03/04；verify.mut-conflict/borrow-escape 前门 |
| P770-R2-QA-07 | P2 blocking | 循环内每轮 fresh owned 首次 move 也 use-after-move 误拒 | T-02/04、AC-03/05；区分 fresh/循环外来源，正反及退出矩阵 |
| P770-R2-QA-08 | P2 blocking | 独立 runtime workspace Cargo.lock 被 ignore、未提交 | T-03/06、AC-06；锁入受审提交，干净输入 --locked 与 fresh gate |
| P770-R2-CLOSE-01 | P2 docs correction | SD len_bytes 单位、marks.obj 共链边界、SD-02 现行来源文字错误 | T-07；按修复行为与现行 canonical 改 SD，禁止缩围 |

本轮为第二次 final needs_fix；第三轮入场前须按 review/work 技能写 diagnosis/coverage/design
调整及 finding closure 表，重放本轮冻结 source/HIR/Bundle 与合法控制，再提交并完整 gate。

## PLAN-774 r3 第一轮独立最终复审（2026-10-13，待修）

reviewed_commit=`f1a26e1be51de2dbb0c0d983b5ec346a86475aed`，outcome=`needs_fix`；原唯一树保留，executing 1/8。详见[完整复审报告](attachments/774/review-r1/REVIEW.md)、[计划](774-ac-data-resource-contract.md)。以下均为合同内缺口，登记不代表批准延后或缩减验收。

| ID | 级别 | 缺口 | 修复/验收 |
|---|---|---|---|
| P774-R1-01 | P1 | 64槽资源账本满后静默丢length；65对象全部释放真实PE exit0但live_bytes=1，预算65再次申请65误拒；预算0隐式当unlimited | T03/04/06，AC03/04；完整准确记账、live_bytes不变量、释放整额回收；裁定预算0语义，补64/65及0控制 |
| P774-R1-02 | P1 | ReturnViewParam不查来源/状态；已free局部可标成参数返回；M4兄弟实际只返回i32；field/container拒绝码仅列名，move参数要求无入口证据 | T02/03/04/06，AC01/03；来源/访问模式的真实模型前门、pointer/length借用返回与调用者使用、逐语境正反/合法兄弟PE |
| P774-R1-03 | P2 | 宣称LIFO但clone/branch按FIFO free；临时/嵌套break/continue/参数转移边界和拥有资源下部分申请失败缺区分断言 | T03/04/06，AC03；有ID/顺序trace的清理oracle、代表性全路径及clone内容/存活控制 |
| P774-R1-04 | P1 | 参数Str统一move与既有双侧默认view冲突；770/771 profile和字符转换未同步；跨行/转义决定及nested record布局缺项；R2失败被泛化为方案不可能 | T02/05，AC01/04；核查定义处访问模式/源拼写，唯一身份及下游修订；冻结literal和递归布局规则；限定候选结论，不自改既有承诺 |
| P774-R1-05 | P2 | frees计调用而非实际释放、忽略HeapFree结果；双free负控读取已释放header，不能保证确定性 | T02/03/04/06，AC03；有效账本先验、成功/尝试/非法分离、OS结果检查；保留成功释放口径，补可靠负控 |
| P774-R1-06 | P2 | 多行warning检测漏报；shim build120s/未locked；V06超时前驱未观测；收据丢case原文/产品与合同hash；SD误称List已冻结、空Goal未解释 | T04/05/06，AC05；真实正反门禁/60s/locked/持久结果与hash，可观察前驱；纠正SD和边界说明 |

原门禁774 6步/probe39、ac-core145 passed/既有1 ignored、741 13步/745 74例/772 45例全部通过；独立7控制3通过4失败，输入和实际输出见报告附件。合法UTF-8边界、多view/mut控制及平面ABI通过面保留；本轮未修实现、合入或发布canonical/live ledger。

## PLAN-774 r3 第二次交付就绪核查（2026-10-13，待修）

reviewed_commit=`773f9a09aeb874845dc0a0cf44d89a07e3b3a87f`；needs_fix，原树保留，executing 1/8。已知work-owned未完事项使本轮不进入完整最终复审；报告见[review-r2](attachments/774/review-r2/REVIEW.md)。保留第一轮发现和旧样例清偿，不把明示遗留当豁免。

| ID | 级别 | 当前缺口 | 修复/验收 |
|---|---|---|---|
| P774-R2-01 | P1 | incoming mutable参数明示未建模；新ParamBorrowed→View→EndView直接panic，2个参数return正反控制通过 | 延续R1-02，T02/03/04/06、AC01/03；来源×模式×区域结束矩阵、合法兄弟PE、非法受控拒绝 |
| P774-R2-02 | P1 | 770/771仍r2旧身份/转换拼写，改齐被推到下次revision；跨行和常驻字面量返回被新附录削减，未见变更授权 | 延续R1-04，T02/05、AC01/04；先实际同步下游，保留合法支持或显式new/revision，冻结表/SD一致 |
| P774-R2-03 | P2 | 新ledger HeapAlloc增长失败及user分配后回滚无注入/执行oracle，metadata请求计数口径未明 | 延续R1-01/05，T03/04/06、AC03；首次/扩表失败+已有owner+回滚，准确保留/释放/计数，不称已实测泄漏 |
| P774-R2-04 | P2 | work收据HEAD仍f1a26e1be，verification §8 raw-134941实际不存在（目录raw-134911）；无blocker/全关闭声明与模型/下游遗留冲突 | 延续R1-06，T06、AC05；区分历史与提交后证据、实际目录/源hash/SD冻结，已知work缺口完成后再execution_done |

本轮原7控制7/7通过，原4失败样例已清偿；来源组合3控制2通过/1panic；warning正反实际通过。work原始55/55核对后复制，未冒称本轮重跑全套或最终pass。两次未通过交付的诊断/覆盖调整表见报告；合入、canonical/live ledger与清树均未执行。

## PLAN-774 第三轮独立最终复审（2026-10-13，待修）

reviewed_commit=`b3bab4278c9f065a5609a57d02d1f2552f640eab`，needs_fix；原树保留，executing 1/8。详见[第三轮报告](attachments/774/review-r3/REVIEW.md)。前轮7/3控制均通过，来源EndView panic、literal恢复、下游同步、释放口径及提交后收据已实际清偿；不重复打开其旧样例。

| ID | 级别 | 缺口 / 建议 | 修复/验收 |
|---|---|---|---|
| P774-R3-01 | P2 | i64预算以as u32保存，4GiB/4GiB+1下仅申请2 bytes误拒；u32最大预算对照通过 | T02/03/04/06，AC03/04；数值域/表示/checked比较一致、不得静默换预算；两个失败控制及既有0/负值/释放额度控制重放 |
| P774-R3-02 | P2 | V05-15在扩表失败后先free，重试len15→16不触发grow，绿色未证明声称的恢复后扩表 | T03/04/06，AC03；保持16owner重试或另加真扩表恢复永久oracle、内容与peak断言；独立真实17项恢复本轮已通过，非实测泄漏 |
| P774-R3-D1 | P3 / nonblocking | SD仍标39与§3.8增补、非法矩阵写15实际16；SD引用整个当前§3/接口可解析有效§3.9，不能因同hash单独判delta失效 | 随预算修复更新当前引用/统计；canonical仅沉淀有效规则，不搬历史作废条款；非独立阻断项 |

本轮重跑774 7步/61 tests、ac-core145 passed/既有1 ignored、741 13步/745 74例/772 45例全绿；旧反例7/7和3/3通过。新增4个真实PE控制2通过2预算失败；完整输入/输出/重放/冻结SD/hash在报告附件。只有前两项阻止验收，登记不授权延后；未实施修复、合入/归档或canonical/live ledger沉淀。

## PLAN-776 债务候选登记（2026-10-13，T-05 执行发现）

| ID | 级别 | 问题 | 证据与修复要求 |
|---|---|---|---|
| P776-D1 | medium | handler 任务栈残留对象 RC 未清 | `remove_task`（engine.rs:845）只移任务与 sqlite 句柄，不清任务栈槽 rc——handler 局部堆对象在任务结束时残留引用（VM 既有模式，PLAN-776 T-05 的凭据 live 计数使其可见；T-05 已修**返回值槽**双点：sync `HandlerEnd::Value`/parked `HResume::Value` 的 `rc_release(nv)`）。通用面=任务栈逐槽释放或 drop 钩子，属 RC 系统改造（PLAN-776 §1 非目标）。1000 闭环凭据面已回基线（776-return-resource-verification.md §4.1） | crates/auto-lang/src/vm/engine.rs:845；crates/auto-lang/src/vm/ffi/http_server.rs（HandlerEnd::Value/HResume::Value 双点） |
| P776-D2 | low | 点链 `http.response.redirect` CALL_SPEC 形态静默 None | 主线预存（plan352 注释在案：triple-dot native 需 CALL_SPEC 链式分派）；真实 wire 契约=下划线 `http.response_redirect`（CALL_NAT，e2e_a_redirect 同款）。PLAN-776 未扩面（资源臂不影响该形态的既有行为） | crates/auto-lang/src/tests/plan352_tests.rs:215；vm/native.rs 契约注册 |
| P776-D3 | medium | 缓存 Internal Future 的 `.await` 组合 sync-await 帧缺陷（归 705 轨） | PLAN-776 R3 分诊（F776-R3-03，2026-10-14）：全局缓存 `~{...}` future 再 `.await`（含跨 handler 重放）→ 500 `execution terminated unexpectedly`、重放恒 0。机制：`execute_future_body` 复用当前帧（只存取 ip 不保 bp/sp）——body RET 弹掉 handler 帧，handler 自身 RET 落 bp==0 → Terminated；结果槽随帧错位，future 被写 Ready(Int(0))。**归属 705 状态机**（Plan 776 §5.2「Future 的展开/等待仍由 705 状态机负责」）：数据体 `~{42}` 同形失败（无资源参与）、776 diff 零触该机制、失败在返回编组之前（base 5e21561d2 即有，engine diff 仅 rc_release 不在数据体失败路径）。776 边界不变量（有界 500/重放数据面/凭据回收）由 `http_e2e_plan776_r3_cached_future_await_triage` 钉住——**705 修复 sync-await 后该测试断言翻转，移交 705 轨**，不得在 776 内静默改判 | 复现：plan776 测试 `http_e2e_r3` 模块（提交 73d4f0ff3）；机理：vm/engine.rs `execute_future_body`（帧复用）+ RET `bp==0` 短路；分诊记录：776-return-resource-verification.md §4.5 |
| P776-D4 | high | rapid SSE 早断连 churn 下 HTTP 服务级死锁（归 plan707 轨） | PLAN-776 R7 分诊（F776-R7-03，2026-10-14）：SSE 流首帧后立即弃连的快速序列（harness read_wire 形态；≥2-10 连发）后服务整体停摆——新连接 accept 后零响应、`/ping` 类普通路由也无响应（服务级死锁，非单流泵死）；观测形态两相：零字节或「200+chunked 头后零 chunk」（R7 报告的 S3 有头无帧）。**base `5e21561d2`（776 之前，老查表 SSE）同款实验 2/6 复现同形**（判别 worktree：同端点 ×10 早断连，探测=None）——预存缺陷，归属 SSE 服务/断连清理/调度域（plan707/hyper serve 族），非 776 diff 引入。776 侧：S3 oracle 带 15s 有界+探测诊断（`http_e2e_plan776_r7_s3_internal_stream_frames_bounded`）；marshal future 驱动的 task try_lock 已加有界重试（防静默跳过）。**修复归 plan707 轨**（断连清理/泵调度机制），776 不扩面接管 | 证据：plan776 R7 修复轮节（判别实验记录）；oracle 失败信息含探测结果 |
| P744-D1 | medium | 纯 VM 后端轨（`--server vm`）三连缺陷：fs 奇偶分裂 + service 链接缺 Type.method 形 + handler 上下文 fs.exists 疑似误报 | PLAN-744 r2 重绑定时发现（2026-10-14，auto-notes main@1391bd7 探测）：①`fs.copy_recursive` 两轨语义分裂——`stdlib/auto/fs.at:58` 声明 `void`+`#[vm]`（失败抛 RuntimeError），a2r 轨返回 bool；依赖 bool 语义的 .at（notes repository.at `fs_copy`）在 VM 后端轨 500（legacy 升级门）。②`auto service --server vm` 链接失败 `Undefined symbol: SqliteDb.exec in module p2probe`——service 每-模块解析缺 Type.method→模块函数映射；run 模式扁平化有（同代码 `db.exec` 建表成功佐证）。③后端 VM handler 上下文 `fs.exists` 疑似对不存在路径误报 true（fresh 目录 meta 恒缺 `upgraded` 行+copy 500 佐证；独立脚本 VM 探针 exists 语义正确——需源级插桩隔离根因）。三项均非 sqlite 模块缺陷（744 的 VM shims 在 run 模式实证执行）；修复属 fs 模块对齐 + VM 符号解析，影响纯 VM 后端轨可用性 | 复现与证据：docs/plans/attachments/744/r2-evidence/（vmserver-probe-boot-tail.log + service-vm-link-failure.log + README）；stdlib/auto/fs.at:58；crates/auto-lang/src/vm/native.rs:12025-12050（copy_recursive raise 点）；notes 仓 src/back/repository.at fs_copy/upgrade_if_legacy |

## PLAN-774 第四轮独立最终复审（2026-10-13，待修）

reviewed_commit=`c5e631bd43d1855ba76e144dfac31be3da487bd1`，needs_fix，原树保留，executing1/8。详见[第四轮报告](attachments/774/review-r4/REVIEW.md)。R3-01旧setter截断、R3-02恢复扩表与D1整理已清偿；历轮通过反例不重新打开。

| ID | 级别 | 单一当前阻断 | 修复/验收 |
|---|---|---|---|
| P774-R4-01 | P2 | 预算已u64，live_bytes/peak仍u32并saturating_add；累计越界后少记，下一比较允许超预算请求。受控host状态probe：expected4294967298、actual4294967295、extra_2_admitted=true | T02/03/04/06、AC03/04；累计表示/保存/加减/比较/观测一致准确，或明确受控表示边界；补跨u32累计、恰等/超一、释放后剩余与再申请额度oracle |

本轮774 7步/63 tests、ac-core145 passed/既有1 ignored、741 13步/745 74例/772 45例均通过；r1/r2/r3控制7/7、3/3、4/4通过。新失败证据是原shim函数体的受控记账状态probe，只申请小块物理内存并注入逻辑账本，**不是4GiB真实native申请实测**；原源码/构建适配/输入/输出/可再生重放已冻结，见报告。未修实现、合入/归档或发布canonical/live ledger；此登记不授权延后预算不变量。

## PLAN-776 第一轮独立最终复审（2026-10-14，needs_fix）

审查提交 `b4183e761199642aa341cfecd6491c1821c9e2e4`；Plan revision=1，executing，T-01..08重开。详见 [R1报告](reports/776-return-resource-review-r1.md) 和可重放附件。本表全部是原合同内必须修复项，登记不授权延后或降低验收。

| ID | 级别 | 当前缺口 | 修复/验收 |
|---|---|---|---|
| F776-R1-01 | P1 | 普通0与活跃iterator同号变SSE；旧Response表与五个服务端sugar producer仍裸id | AC01/02/03/06，T01/02/03/07；全部egress来源迁移、实际backing id碰撞wire、不保留猜测臂 |
| F776-R1-02 | P1 | 新dispatch无条件rc_release把同值普通i32扣到全局凭据RC，跨宽限窗误回收 | AC01/02/05/06，T02/03/05/07；按实际slot stake/identity释放，数字碰撞后drain再重放 |
| F776-R1-03 | P1 | 两VM同号凭据编码相同，A值在B取出B响应 | AC05，T01/02/07；可验证owner/session/代次，双方同时有同号资源反例 |
| F776-R1-04 | P1 | 真Internal async返回/构造后异常，11请求drain后各残留11凭据 | AC03/04/06，T04/05/07；完整HTTP资源终态释放与Future结果持有清理；P776-D1非目标不能豁免此scope内缺口 |
| F776-R1-05 | P2 | 用户alias和空Response声明仍分类ExplicitResponse，来源不是解析绑定 | AC07/08，T01/06/07；共享decl/import/alias身份、三消费者对照 |
| F776-R1-06 | P2 | 新307凭据交真实status shim读到0，旧表控制307 | AC02/07，T02/06/07；producer→访问器/setter新载荷适配与独立契约 |
| F776-R1-07 | P2 | heap id 2^32仍Ok，u32截断后凭据失效/可能取同号项 | AC05，T01/02/07；实际载荷边界前拒绝、边界与活跃同号控制 |
| F776-R1-08 | P2 | derive Clone不加存活计数、Drop无条件减，clone/drop使仍存原件漏计 | AC06/09，T02/05/07/08；Clone/Drop配平或禁clone，owner表和RC佐证oracle |
| F776-R1-09 | P2 | 无await用例冒充三Future形态、生成lib绿冒充真wire；吞startup、固定端口；新增warnings/mod.rs格式红；SD失配 | AC03/04/07/08/09，T01/04/06/07/08；先补实现与真实矩阵、再更新收据/SD和健康检查 |

本轮专项25/25、语料162/162、755守卫4/4、auto-man专项1/1、api_gen46/46通过；完整t=5294/5295、th=108/110，chart/upload/SSE scoped重跑绿保留为间歇红待归因。四个P1反例及五个P2均见冻结输入/输出；没有修实现、合入、归档或写canonical/live ledger。

## PLAN-774 第五轮独立最终复审（2026-10-14，needs_fix）

reviewed_commit=`8e4fb77289ad95eacfa2538f33dd460da2d707cf`，原树executing1/8；详见[第五轮报告](attachments/774/review-r5/REVIEW.md)。R4-01的累计保存/比较/释放恢复已清偿，r4状态控制和永久探针均通过；观测同步链还有下述单一阻断，历轮通过面保留。

| ID | 级别 | 当前缺口 | 修复/验收 |
|---|---|---|---|
| P774-R5-01 | P2 | SUMMARY按attempts/allocs/frees/live/live_bytes/peak排列，summary_of末项仍u32并as u32；合法peak=4294967298被读成2，文档重复错误混合类型；永久状态探针未验证输出→解析 | D06、V08、AC01/03/04/05，T02..06依赖链；按字段统一类型（live对象数u32、live_bytes/peak u64），同步decisions/interface/probe-cases/verification/SD，永久合法上界/跨界观测oracle；重放review-r5/replay.ps1不得改expected为截断值 |

本轮774 8步（63探针+状态1/1）、ac-core145 passed/既有1 ignored、741 13步/745 74例/772 45例全绿；旧r1/r2/r3/r4控制7/7、3/3、4/4、1/1通过。新解析控制1通过1失败（exit101），是合法协议输入对真实已提交parser的检查，**不是4GiB真实native申请实测**。未修实现/合入/归档或更新canonical/live ledger；登记不授权延后现行观测合同。

## PLAN-774 第六轮独立最终复审（2026-10-14，pass／闭合）

reviewed_commit=`c713aaafb5dfe73fd587a2e52f53f83c3f40355d`；原树clean，Plan reviewed7/8、T07完成、T08待授权与merge-owned收口。详见[第六轮报告](attachments/774/review-r6/REVIEW.md)。

P774-R5-01已清偿：summary_of按字段返回(u32,u32,u32,u32,u64,u64)，峰值不窄化；永久V08-7上界/跨界、r5原解析控制2/2通过，decisions §3.12明确勘误及interface/probe-cases/verification同步。新增原shim formatter→实际stderr→原parser三组合控制3/3，区分live对象数/live_bytes/peak，并验证全释放后仍保留宽峰值。该观测链连同r4累计保存/比较/释放恢复闭合，未降低expected或变更支持范围。

R1六项、R2四项、R3两项、R4一项、R5一项共14历史阻断全部闭合，R3-D1整理完成；历史ID/失败证据保留，以上待修条目为历史记录，不再是774当前阻断。五轮重放7/7、3/3、4/4、1/1、2/2全绿；本轮64 probe tests+状态1/1、ac-core145 passed/既有1 ignored、741/745/772旧门禁全绿。无新增债务/未授权延后；全语言/生产ABI/GC/List/ACC自举仍是明确非目标。review未合入/归档/发布canonical/live ledger；T08收口仍pending，不借复审pass预勾。

## PLAN-776 第十轮独立最终复审（2026-10-14，needs_fix）

**R14 闭合补注（2026-10-15，pass）**：冻结提交`e65c01012807ca1fa42235ba2971d245d57b5738`独占格释放前实际比对expect快照，F776-R13-01警告已消除；F776-R11-01关闭保持。776专项66/66（34.328s，0timeout），format/diff-check通过，无新增警告；生产/矩阵验收pass。status=reviewed8/8，merge-owned裸t/tv/HTTP与生成验证、Spec沉淀/归档/wt-guard及到期batch tf仍pending，未合入或交付。原P776-D1..D4分诊保持。详见 [R14报告](reports/776-return-resource-review-r14.md)。以下保留历史记录。


**R13 补注（2026-10-14）**：`367f4b288b515d49938a0b5f3bf47cf9de6f9b33` 已补齐剩余8格与最终回收断言，F776-R11-01关闭；生产/15格矩阵pass保留。新增 **F776-R13-01 / P3**：测试exclusive helper的expect预期参数未使用，实际产生unused variable编译警告；按Mandatory Independent Review Health Check仅重开T08，executing7/8。建议释放前使用expect比对快照（不碰回收后id），提交并定向复审。测试1/1、format/diff-check通过，后置merge门禁pending，不授权延期。详见 [R13报告](reports/776-return-resource-review-r13.md)。


**R12 补注（2026-10-14）**：`d0fa9e5e2d0b50924698a01c591541f6e8744c8c` 已补真实五setter调用及RC2共享/mutation断言，定向测试1/1通过；F776-R11-01部分关闭。四个非status setter仍缺R11已要求的RC1独占/错误receiver共8格，shared settle最后释放后无回收断言。延续同一P2 finding，不新增功能范围、不授权延期；生产修复pass不变。T07/T08重开、executing6/8；后置merge门禁pending。详见 [R12报告](reports/776-return-resource-review-r12.md)。


**R11 闭合补注**：`38ad38abaf7d0fc40adacbb775d3f0258aaa53a7` 五 setter 生产修复通过原 shared Response UAF 重放及15格独立共享/独占/错误 receiver 矩阵，F776-R10-01 运行时缺陷关闭。尚有 **F776-R11-01 / P2**：`plan776_r10_setter_single_release_shared` 声明的五项函数指针表从未调用，实际各段只测 status，另外四项仍占位参数；须在同树提交实际五 setter 回归矩阵、更正覆盖声明（T07/T08，AC02/06回归证据及AC09），不是可延期债务。专项66/66、协议守卫126/126通过，未发现新运行时红；status=executing6/8，后置merge-owned门禁pending。详见 [R11报告](reports/776-return-resource-review-r11.md)。以下保留 R10 历史证据。

reviewed_commit=`dd41d684dc2d8c1321034ed56d4a8cb38eab2894`，revision1，实施树clean。
详见[R10报告](reports/776-return-resource-review-r10.md)及review-r10反例/重放/log/hash。
R9两项原例与record兄弟路径已闭合；前轮遗漏的共享Response setter为原合同内P1，登记不授权延后。

| ID | 级别 | 当前缺口 | 修复/验收 |
|---|---|---|---|
| F776-R10-01 | P1 | status/header/text/html/bytes仍显式rc_release+StakeGuard Drop双消费；shared status RC2→1，释放返回槽后0销毁globals并触发UAF | AC02/06/07/08/09、T01/02/05/07/08：全setter恰一份消费/返回owned份额、RC1/RC2+、丢弃/保存/串联、错误早退、跨reap共享replay；更正SD/decision协议 |

本轮专项65/65、协议守卫针对性126/126、format干净；iterator共享、Future record/赋值/object/array/closure控制通过，shared-response新反例失败。整档后置merge-owned pending。status退executing3/8，T03/T04/T06及历史已证子项保留；未修实现/合入/归档/发布canonical或ledger。

## PLAN-776 第九轮独立最终复审（2026-10-14，needs_fix）

reviewed_commit=`5b8bffdef3889008d1cc84d85cfda35b01c1afa3`，revision1，实施树clean。
详见[R9报告](reports/776-return-resource-review-r9.md)及review-r9/source/重放/log/hash。
R8旧例闭合，但完整不变量失败；以下为原合同内必须修项，登记不授权延后/缩减。

| ID | 级别 | 当前缺口 | 修复/验收 |
|---|---|---|---|
| F776-R9-01 | P1 | iterator共享源RC2经显式release+不retain的StakeGuard Drop减两份到0，globals仍持有而reap后消失 | AC02/05/06/07/08/09、T01/02/05/07/08：每个owned槽只消费一份，独占/共享/早退/派生/next+terminal矩阵；保留清零和旧净零控制 |
| F776-R9-02 | P1 | typed Box.f Future<int>构造/取出仍丢tag，HTTP返回JSON1而非Future终值42 | AC02/03/08/09、T01/02/03/04/07/08：CREATE_OBJ及ObjectData/GenericInstance字段读补完整身份，所有Value往返入口闭合表，普通字段对照 |

本轮专项63/63、触面format干净；数组/数字/closure代表例与独占/slot旧例通过，shared与typed-record新反例失败。整档按后置裁定未跑，合入门禁merge-owned pending。status退executing1/8，T06及历史已证子项保留；未修实现/合入/归档/发布canonical或ledger。

## PLAN-776 第八轮独立最终复审（2026-10-14，needs_fix）

reviewed_commit=`5d4d29ab0fac4cb2b18f7a720d55eb5a18a02213`，revision1，实施树clean。
详见[R8报告](reports/776-return-resource-review-r8.md)及review-r8/source/重放/log/hash。
以下为原合同内P1必须关闭项，登记不授权延后/缩减；旧R7功能例和类型来源进展保留。

| ID | 级别 | 当前缺口 | 修复/验收 |
|---|---|---|---|
| F776-R8-01 | P1 | TAG_FUTURE经Value转普通Int；~int函数普通496仍驱动成42，数组取真实Future则JSON496 | AC02/03/05/08/09、T01/02/03/04/07/08：所有合法载体保逐值来源，撤raw位/声明猜测；同时覆盖~T声明真碰撞数字与容器/捕获真实Future |
| F776-R8-02 | P1 | pop_iterator_receiver rawpop无清零/消费源凭据stake，guard解包iterator id；源消费后RC1，输出释放reap仍存活 | AC02/05/06/07/08/09、T01/02/05/07/08：原始nv读后释放+slot清零，错误早退与派生输出份额正确，next/全adapter/terminal owned矩阵；更正交接与SD清零声明 |

本轮专项60/61（/s0有头无帧，非前条误定位的/s3），该例单跑1/1绿；P776-D4分诊进展保留，不冒61全绿。auto-val NanoValue16/16、触面format干净。整档t/tv/th按2026-10-14后置裁定未跑，merge-owned pending；status退executing1/8，T06及历史已证子项保留。未修实现/合入/归档/发布canonical与ledger。

## PLAN-776 第七轮独立最终复审（2026-10-14，needs_fix）

reviewed_commit=`5fda97cebd952397b41af80f7ea5f076534223f9`，revision1，原实施树clean。
详见[R7报告](reports/776-return-resource-review-r7.md)与review-r7实际source/重放/log/hash。
原R6示例关闭不等于完整不变量闭合，登记不授权延后/缩减验收。

| ID | 级别 | 当前缺口 | 修复/验收 |
|---|---|---|---|
| F776-R7-01 | P1 | fn Debug串Return(AsyncBlock全函数登记；if false里返回Future使普通496被驱动成42，helper实际Future仍变JSON496 | AC02/03/04/05、T01/03/04/07/08：当前终值真实来源，覆盖同函数不同分支/同值数字/helper正例，不再以fn标记冒血缘 |
| F776-R7-02 | P1 | generator无条件产凭据，但enumerate仍pop_i32；同源raw控制=新句柄1，credential=-1 | AC02/07/08、T01/02/07/08：全部native消费者统一凭据解包/owner/ownership及派生身份，保留非HTTP旧调用控制 |
| F776-R7-03 | P2 | plan776两轮/s3 SSE200头后30s无帧；单跑绿，未证明端口/harness归因 | AC03/06/09、T03/04/07/08：归因真实调度/生命周期/锁/读协议，保留完整红收据；本轮未证明新回归，不冒称必为环境 |
| F776-R7-04 | P3 | alias目标改完整形态后bare_type_name无调用，新增dead_code | AC09、T06/08：清旧helper与失效注释；诊断DBG无断言测试建议改oracle或移证据，不计覆盖证明 |

本轮t5308/5308、tv162/162、生成JSON scaffold/bus SSE1/1；专项首次20pass/1fail/37未跑，完整复跑57/58，失败精确单跑1/1绿；th见R7最终报告。旧int/helper/alias反例已闭合，新增Future与native反例失败。status退executing1/8，保留历史通过子项；未修实现/合入/归档/发布canonical或ledger。

## PLAN-776 第六轮独立最终复审（2026-10-14，needs_fix）

reviewed_commit=`5bdca42e49483a79c8a0b69c4758b24986b8238b`；revision1、executing1/8；原树clean。
详见[R6报告](reports/776-return-resource-review-r6.md)及review-r6/source/重放/log/hash。以下均为原合同内必须关闭项，登记不授权延后/缩减。

| ID | 级别 | 当前缺口 | 修复/验收 |
|---|---|---|---|
| F776-R6-01 | P1 | CREATE_GENERATOR包装仍看所在fn声明；int端点/local及int helper产出真实流仍JSON0 | AC02/03/08、T01/02/03/07/08：producer逐值来源跨旧int/helper，保留非HTTP与同值普通数控制 |
| F776-R6-02 | P2 | Download=Future<FileResponse>抹为alias_of Future；合法九alias链因新增深度8静默Json | AC07/08、T01/06/07/08：保留完整alias目标/包装，visited循环检查，不引入未批准合法链深度限制，三消费者一致 |
| F776-R6-03 | P1 | stream声明+活跃fid1时return普通496竟驱动~{42}，wire变42；int声明对照正确496 | AC05/02/03/04/09、T03/04/07/08：Future真实来源守卫，声明/bit/表不能授身份，真实Future正例与活跃同值数字负例 |
| F776-R6-04 | P2 | File/Upload生成wire2/2补齐，但JSON/bus SSE仍仅生成级验证，AC08缺必需oracle | AC08/09、T07/08：可运行fixture/实编/真TCP；依赖前置未满足则显式记录或经用户批准改合同，不冒final pass |

旧R5流声明/限定名原例闭合，新增warnings关闭；本轮54/54、生成2/2，但新行为反例失败。t/tv/th未再跑：交接明确必需oracle未完成，按就绪审计针对性返回work；不拿work总数冒充final验收。未修实现/合入/归档/发布canonical与ledger。

## PLAN-776 第五轮独立最终复审（2026-10-14，needs_fix；推翻R4 pass）

审查提交 `73d4f0ff3a89f507c4192e38304354688ea00b52`，Plan revision=1；原实施树clean。
详见 [R5报告](reports/776-return-resource-review-r5.md) 与 attachments/776/review-r5/实际探针/重放/log/hash。
下列为原合同内必须关闭项，登记不授权延后或范围缩减。旧修复/历史证据保留。

| ID | 级别 | 缺口 | 修复/验收 |
|---|---|---|---|
| F776-R5-01 | P1 | 同一generator直接return为SSE；存local/helper return为JSON0，Internal body return为JSON数字496 | AC02/03/08，T01/02/03/07/08：producer来源身份跨local/helper/Future，保留普通同值数字负控制，不恢复声明/表授身份；扩组合永久oracle |
| F776-R5-02 | P2 | 用户同名遮蔽http.FileResponse限定名；Download=http.FileResponse及alias链均误判Json | AC07/08，T01/06/07/08：按实际绑定解析限定名/alias链/包装与循环，三消费者同源；保留用户同名Json |
| F776-R5-03 | P2 | AC08生成真TCP仍partial却final pass；未见用户批准移除该必需oracle | AC08/09，T07/08：补现行支持面实际生成/实编/wire；确受742阻塞则明确前置或经用户批准修改合同，不能以预存归因冒充验收 |
| F776-R5-04 | P2 | 新增fn_is_generator/handler_declares_stream_return/handler_is_generator/declared_return死代码、codegen block内doc注释warnings及旧表/声明门注释残留 | AC09，T06/08：清触面新增warnings/失效侧道与注释；不扩全仓预存warning整改 |

本轮plan77649/49、t5304/5304、tv162/162、th124/125唯一corpora在册红；api_gen45/1failed/1ignored，742全名定向1/1绿（共享fixture敏感）。基线稳定但新行为反例失败，status退executing2/8；未修实现/合入/归档/沉淀Specs或live ledger。

## PLAN-776 第二轮独立最终复审（2026-10-14，needs_fix）

审查提交 `6494092de6c33875b5e99f81491bb25815852b38`，修复基线b4183e761，Plan revision=1、executing0/8。详见 [R2报告](reports/776-return-resource-review-r2.md) 和冻结source/原始输出。已通过的R1原例不抹去；本表全部为原合同内当前必须关闭项，登记不授权范围缩减/延后。

| ID | 级别 | 当前缺口 | 修复/验收 |
|---|---|---|---|
| F776-R2-01 | P1 | 声明~Iter后普通0仍因活跃iterator表命中变SSE | AC01/02/03，T01/02/03/07；按值producer来源，声明/表不能授身份，保留真实generator正例 |
| F776-R2-02 | P1 | 7位owner按创建次数重复；A=1与129同号，A值在129取129响应 | AC05，T01/02/07；owner/session不复用、耗尽受控拒绝，少量live+历史VM与nv/VmRef控制 |
| F776-R2-03 | P1 | status/header/text/html setter drop stake后raw push，返回RC0；跨窗UAF、owner panic/wire503 | AC02/05/06，T02/05/06/07；owned返回stake转移/重建，全部setter串联/保存/丢弃/跨窗 |
| F776-R2-04 | P1 | remove_task只扫顶层credential；Box.response持有资源的11异常请求drain后live11 | AC02/04/06，T02/04/05/07；实际task-owned容器/捕获子路径收口、保留escaped/shared正控制 |
| F776-R2-05 | P1 | 真http.get上游201/upstream，服务返回200 JSON裸id2；client被悄悄排除身份边界 | AC02/03/06/08，T01/02/03/07；遵守Plan显式client egress范围，按值来源+同值数据控制+生命周期 |
| F776-R2-06 | P2 | response_bytes仍pop_i64+旧表；有效字节列表控制shim Ok但snapshot空、返回失去资源身份 | AC02/07，T01/02/06/07；bytes载荷/owner/ownership接线，语言字节控制和二进制roundtrip |
| F776-R2-07 | P2 | alias只加入空名集，Download=FileResponse及http.FileResponse分类Json | AC07/08，T01/06/07；实际decl/import/alias target来源，stdlib正例/用户同名负例三消费者一致 |
| F776-R2-08 | P2 | External用例仍未await、无完整矩阵/取消资源oracle；生成wire失败；mod.rs fmt红；SD存在未批准缩减 | AC03/04/07/08/09，T01/04/06/07/08；先实现完整不变量和实际oracle/生成wire，再刷新收据/SD |

R1-F02、F07 local边界、F08关闭；直接Internal/Err资源、用户Response=int/空声明、status即时读取、未声明int碰撞旧例绿。但R1-F01/03/04/05/06/09完整不变量仍未闭合，setter引入回归。专项38/38、语料162/162、755 4/4、api_gen46/46绿；完整t5299/5300、th116passed/1failed/1timeout，原始门禁不改写成全绿。没有修实现、合入、归档或canonical/ledger沉淀。

连续第二次最终复审needs_fix。R3入场前work必须交付剩余不变量/漏测原因/路径状态与设计或oracle调整/当前结果的诊断与闭合表；不通过只重放旧例、internal pass或改revision重置失败轮次。

### PLAN-744 R1 完成情况核查（2026-10-14，needs_fix）

以下为计划内未完成项，登记不等于批准延期或允许按完成归档。详见
[R1 核查报告](reports/744-completion-review-r1.md)。P744-D1 的 service/fs 缺陷另行保留。

| ID | 级别 | 验收/任务 | 当前缺口与处理 |
|---|---|---|---|
| F744-R1-01 | medium | AC-01/T-01 | 测试设计承诺 VM 嵌套堆列表逐格断言，实际 roundtrip 仅断言 `shim_sqlite_query_impl` 返回的 Rust `Vec<Vec<String>>`，未覆盖 `shim_sqlite_query` 的字符串池/inner heap/outer VmRef/栈路径。需补真正经过 shim 或 VM 字节码的多行多列 oracle；当前未证明运行错误，不可宣称完整验证。 |
| F744-R1-02 | medium | AC-01/T-01 | scoped sqlite 2 passed 不等于既有 VM 无回归；缺 744 绑定提交/依赖/配置的门禁收据或明确复用依据。补测试提交后在恢复 worktree 跑仓规 `cargo t`+`cargo tv`，逐项归因真实红；本次纯核查未跑这些门禁。 |
| F744-R1-03 | low | review/merge 收尾 | 入场无规范增量/影响元数据解释/最终 review pass。已在 Plan 提出 SD-01/02 与影响路径，仍待最终复审冻结和 merge 沉淀；a2r-std Spec 已有 VM-local/task 寿命约定，不能退回初版进程级连接注册表。 |

## THR-D5 批量回归 2026-10-14（收据 766→774 窗口）

- **REG-2 升格确认（ffi_dual_019 满池竞态）**：本收据窗口内 tf 满池连三轮红
  （6287/6288×3）、定向 1/1 绿（3.5s）——连同前两份收据累计五轮同形复发。
  维持"并行负载序敏感 flake、非语义回归"判定（REG-2 原始双基线实证），
  观察名单不动；若后续收据再发（≥7 轮）应立项查 ffi_dual 测试体的并发
  交互（锁序/临时目录竞争面）。
- **新登记 REG-5（P775 aavm 黄金红，确定性）**：`cargo taa` 两红
  `tests::aavm2_a2r::test_aavm2_goldens_check`（`rust reference run:
  STDASSEMBLY.INVALID_BYTECODE: 60`，定向复跑仍红）与
  `tests::aavm_runner_tests::test_aavm2_compile_corpus`。窗口
  （3ecd375d6..14e387537）内 stdlib_assembly 面唯一改动 = PLAN-775
  b1230e767 新增 `json.encode` 泛型 adapter 规则
  （stdlib_assembly/host.rs ADAPTER_RULES + verify_adapted_reference
  泛型放宽）——黄金语料的 json 调用经新规则发射后 a2r 参考运行报
  bytecode 60 无效。归因 PLAN-775（置信高：唯一触面改动；未做提交级
  二分）。处置：aavm/aa2r 面按 2026-10-02 豁免裁定短期不跑，本红不阻塞
  交付；恢复运行时需先修 adapter 规则的黄金兼容（或按退役裁定一并处置）。
  与 PLAN-744 F744-R1-01/02 同页登记。

## PLAN-770 第四轮最终独立复审（2026-10-14，needs_fix）

受审提交 `92c14fe6cbf1761521fb059bf41f667abeacc214`、revision2；入场/结束原树 clean。详见 [R4报告](attachments/770/review-r4/REVIEW.md) 与冻结 source/HIR/API/本次 raw。R3五项原例闭合有效；以下为原合同内必须关闭项，登记不授权延后/缩围。

| ID | 级别 | 当前缺口 | 修复/验收 |
|---|---|---|---|
| P770-R4-01 | P1 | 内层 owner 释放后 view 仍 Checked，两腿读取已释放字节并 RT-FAIL -7/70 | AC03/04/05，T02/04/05/06；块出口生命周期与 backing 验证闭环，静态/存活 owner 正控制 |
| P770-R4-02 | P2 | 短路 RHS 拥有临时语句尾 FREE 的 SSA 值不支配 join，合法输入双腿 backend.lowering | AC02/03/05，T05/06/07；路径相关清理、跳过无分配/无FREE，执行唯一FREE且语句尾/4096不退化 |
| P770-R4-03 | P2 | 终止 return 臂 dead/backing 合入 continuation，合法后续读取误拒 | AC03/04/05，T02/04/06；真实 incoming 状态合流，嵌套/return/break/continue覆盖 |
| P770-R4-04 | P2 | 分支自身 owned 局部被误算跨臂清理义务，动态单/双臂合法误拒 | AC02/03/04/05，T02/04/06；入口 owner 与子块 own_lets 区分，子块出口收口 |
| P770-R4-05 | P2 | wrapper 两个不同 view 形参实际来自同一 owner，内部 mut/view 仍放行 | AC03/04，T02/04/06；借用使用约束跨调用边界，保持独立双来源合法控制 |

本次完整13/13门禁、ac-core227 passed/1 ignored、runtime20 passed、零warning/fmt clean、741/745/767绿；第一次 receipt missing 原文保留，零代码变化复跑绿，根因未作证明。新15source+15HIR及真实Bundle API、历史r2 17+19/r3 5+7原字节本次重放均持久化。状态退executing2/9，保留T01/T03；未修实现、合入、归档或发布canonical/live ledger。下一轮先核验漏测诊断与组合oracle/模型调整。

**r4 返工处置（2026-10-14，work @42b0ba7da+@1f8027500）**：P770-R4-01..05 全部修复并永久化（tests/text_review_r4.rs 17 测试，含 mark 先于 FREE/循环出口 backing/两层 wrapper 传播三个组合 oracle）；r2 18+r3 9 历史重放保持绿，ac-core 244 passed+1 ignored、runtime 20/20、gate 双收据 13/13（gate-20261014-171125/171634）。诊断表与闭合表见计划 §9.11。本节五项待第五轮 fresh review 核验后随计划归档一并清账；未合入。

**第五轮 final review（2026-10-14，needs_fix @1f8027500）**：上述旧例 fresh 重放闭合有效；完整路径不变量仍未闭合，新增两项原合同内阻断如下。报告与可直接重放原始输入见 [review-r5/REVIEW.md](attachments/770/review-r5/REVIEW.md)。fresh gate 13/13、244+20 测试绿不能豁免；登记仅追踪，不授权延后或缩围。T01/T03保留，其余 work-owned 受影响任务重开，2/9，未合入。

| ID | 级别 | 缺口 | owner / 必须闭合的不变量 |
|---|---|---|---|
| P770-R5-01 | P1 blocking | Logical 在 LHS 前记录 RHS 临时边界，跳过侧把已分配 LHS 指针也替成 null；&&/||/嵌套正常返回漏 FREE | T05/06/07，AC03/05；LHS 已执行临时与 RHS 条件临时分开，语句尾唯一释放、mark顺序/4096保持 |
| P770-R5-02 | P1 blocking | 嵌套 break/continue 在 if join 被整体丢弃，loop 没有目标出口状态；Bundle/双腿放行 FREE 后借用读，70/-7 或偶然3 | T02/04/05/06/07，AC03/04/05；正常 continuation 与终止目标状态分开传递/合流，前门拒绝悬空借用，保留存活 owner/return 正控 |

**r5 返工处置（2026-10-14，work @ebd0d05ee+@a14f1470b）**：P770-R5-01/02 全部修复并永久化（tests/text_review_r5.rs 11 测试，含 mark 先于 FREE 与双臂 break/continue 组合 oracle）；r2 18+r3 9+r4 17 历史重放保持绿，ac-core 255 passed+1 ignored、runtime 20/20、gate 双收据 13/13（gate-20261014-175221/175631）。诊断表与闭合表见计划 §9.13。本节两项待第六轮 fresh review 核验后随计划归档一并清账；未合入。

## PLAN-770 第六轮最终独立复审（2026-10-14，needs_fix）

受审提交 `a14f1470b1d5e1174653e8d499091147b4257fe6`、revision2、实施树始终clean；R5原例已闭合，完整不变量未闭合。报告/可重放source/HIR/API/raw见 [R6报告](attachments/770/review-r6/REVIEW.md)。13/13门禁、255+20测试绿不免除此处缺口；主线771已先合入，独立旧树绿不构成联合验收。

| ID | 级别 | 原合同内缺口 | owner / 纠正义务 |
|---|---|---|---|
| P770-R6-01 | P1 blocking | continue/自然back-edge只并入after-loop，无重入读验证；下一轮读前轮已释放view，Bundle与双腿放行、PE70/-7 | AC03/04/05，T02/04/05/06/07；重入状态/来源安全闭合，fresh局部身份与外层存活owner/静态view/4096正控保持 |
| P770-R6-02 | P2 blocking | false不可达臂无条件发布loop_exits，合法空串在循环后被owned-scope-escape误拒；修复回归 | AC03/04/05，T02/04/06/07；目标出口可达性随状态传播，静态合法性检查保持，不取消真实退出义务 |
| P770-R6-03 | P2 blocking（依赖漂移） | 771先合入后未整合，text gate不跑record；SD现行before仍仅core/scalar | AC06，T02/04/05/06/07；同树整合并按774重放两profile实际门禁，更新SD/最终收据，重新独立review |

**r6 返工处置（2026-10-14，work @7e0b9f712+@643a1b3eb+@e01997dc5）**：P770-R6-01/02/03 全部修复并永久化（tests/text_review_r6.rs 9 测试，含重入后 fresh let 陈旧代际组合 oracle）；master（771）merge 进同一实施树并调和共享热点，联合门禁 14/14 双收据（gate-20261014-193430/194300，record gate 实跑）+record gate 独立 24/24+整合套件 321+1；SD-02/04 before/after 已按合 771 后 canonical 刷新。诊断表与闭合表见计划 §9.15。本节三项待第七轮 fresh review 核验后随计划归档一并清账；未合入。

T01/T03保留历史已完成，其他受影响work任务重开，executing2/9，未合入。登记仅追踪，不能延后为merge-owned债务。R5-01原例+本轮嵌套短路控制通过，R5-02仅post-loop原例闭合；旧发现不抹去，完整路径清偿待新模型证据。

## PLAN-770 第七轮最终独立复审（2026-10-14，needs_fix）

受审HEAD `e01997dc593c1d20b3ccab045b33b167eedf4a23`、revision2，已在同树整合771；R6三项原例/本轮受测控制闭合，联合14/14、record24/24(23 cases)、321+20测试绿。详见 [R7报告](attachments/770/review-r7/REVIEW.md)。新修复回归如下；登记仅追踪，不允许延后为merge债务。

| ID | 级别 | 原合同内缺口 | owner / 纠正义务 |
|---|---|---|---|
| P770-R7-01 | P2 blocking | 直接HIR只有break、无自然/continue回边的循环仍把body_st送回header重走，第一条读取被ghost iteration污染而误拒owned-scope-escape | AC02/03/04/05，T02/06/07；区分自然/continue/break/return出口，只真实回边进fixpoint；m01/m02真实Bundle与source控制、原UAF/fresh-view/4096正反控保持 |

**r7 返工处置（2026-10-14，work @314cbbeb6）**：P770-R7-01 修复并永久化（tests/text_review_r7.rs 10 测试，m01/m02/p01/p02 冻结 atom 字节一致；终止/回边矩阵含 return-only 控制）；联合门禁 14/14 双收据（gate-20261014-202410/203110）、整合套件 331+1。诊断与闭合表见计划 §9.17。待第八轮 fresh review 核验后随计划归档一并清账；未合入。

仅T02/T06/T07重开，其他work任务保持已完成，executing4/9，未合入。m01已清理frontend包装的孤立块/条件表达式且重映射引用，最终拒绝仅资源码；m02同图存活owner合法PE0，c05源码+包装HIR合法PE0。不能限制直接HIR只能使用frontend for包装绕开该契约。

## PLAN-770 第八轮最终独立复审（2026-10-14，needs_fix）

受审HEAD `c717555679451b4c109d308d740777e19d7ce2af`、revision2、同树clean。R7直接break原例已闭合，完整真实退出不变量尚未闭合；详见 [R8报告](attachments/770/review-r8/REVIEW.md)。串行联合14/14、record24/24(23 cases)、331+20测试绿不豁免以下原合同内缺口。

| ID | 级别 | 原合同内缺口 | owner / 纠正义务 |
|---|---|---|---|
| P770-R8-01 | P2 blocking | block_terminates仅认两臂语法终止、不采用const_truth；恒真then break/return、恒假else break仍伪造回边，合法首读source/HIR/Bundle误拒owned-scope-escape | AC02/03/04/05，T02/06/07；可达终止与自然出口分类一致，恒定/嵌套/真实back-edge矩阵永久化，保持原直接HIR和UAF/fresh-view控制 |

**r8 返工处置（2026-10-14，work @7468c553e+@645054332）**：P770-R8-01 修复并永久化（tests/text_review_r8.rs 8 测试，含嵌套恒定条件组合矩阵）；联合门禁 14/14 双收据（gate-20261014-230536/231354）、整合套件 339+1。诊断与闭合表见计划 §9.19。待第九轮 fresh review 核验后随计划归档一并清账；未合入。

仅T02/T06/T07重开，executing4/9，未合入；登记仅追踪，不批准缩围/延后。首跑门禁因审查者并行CLI重放造成exe占用os error5，完整原文保留，停止重放后无代码变化串行重跑全绿；不列为实现发现。

## PLAN-770 第九轮最终独立复审（2026-10-15，needs_fix）

受审HEAD `6450543321bdff0e595c0eb61007fd5bfaadf40b`、revision2、同树clean；R8-01常量终止缺口已验证闭合。串行联合14/14、record24/24(23 cases)、339+20测试绿；另有原合同内遗留预扫描缺口，详见 [R9报告](attachments/770/review-r9/REVIEW.md)。

| ID | 级别 | 原合同内缺口 | owner / 纠正义务 |
|---|---|---|---|
| P770-R9-01 | P2 blocking | for true中直接return consume(x.move)，loop外存活x实际只移交一次；进入body前却被block_definite_moves先判死，source/HIR/Bundle首move误拒use-after-move | AC02/03/04/05，T02/06/07；真实入口/回边/目标退出责任代替一律预杀，确定单次移交合法、真实重复拒，caller/callee唯一清理与fresh-view/常量终止/4096保持 |

**r9 返工处置（2026-10-15，work @e60b6eacc+@7a73cf0b6）**：P770-R9-01 修复并永久化（tests/text_review_r9.rs 11 测试，含恒定 break 终止 move 组合矩阵——顺带抓出并修复循环后责任撤销缺失）；联合门禁 14/14 双收据（gate-20261015-003622/004319）、整合套件 350+1。诊断与闭合表见计划 §9.21。待第十轮 fresh review 核验后随计划归档一并清账；未合入。

c05将构造放至loop内、c06去掉loop均真实PE3，唯一LIT/len/FREE；p04真正重复move仍正确拒，不能通过放行重复移动修p03。仅T02/T06/T07重开，executing4/9，未合入。登记仅追踪，不授权缩围/延后；该项非const-aware helper回归，不撤销R8闭合证据。

## PLAN-770 第十轮最终独立复审（2026-10-15，needs_fix）

受审提交 `7a73cf0b68431073181937e3a6a384ca772101a9`，revision2；[R10报告](attachments/770/review-r10/REVIEW.md)。R9-01首次move旧例已闭合，以下为r9退出责任修复新增回归；登记不授权延后/缩围。

| Finding | 级别 | 缺口 | 修复责任 |
|---|---|---|---|
| P770-R10-01 | P1 blocking | AwaitLoop以dead并集撤销entry-owner caller清理，未核验零迭代/移交前break与移交后break的责任一致性；两个source/HIR/真实Bundle通过，正常PE0只LIT无FREE | PLAN-770 T02/06/07、AC03/04/05；同树work核验真实after-loop incoming责任，保留单次move合法/真实重入拒绝，永久化冻结正反控、提交后重绑证据 |

**r10 返工处置（2026-10-15，work @9033cdb39+@afe45e2d6）**：P770-R10-01 修复并永久化（tests/text_review_r10.rs 11 测试，每个合法 run 附 alloc=free 通用断言）；联合门禁 14/14 双收据（gate-20261015-012600/013331）、整合套件 361+1。诊断与闭合表见计划 §9.23。待第十一轮 fresh review 核验后随计划归档一并清账；未合入。

原合同V04 alloc=free/774D04每分配恰一个责任方；R9纠正要求已明确混合出口责任。if-join现有一致性检查可受控拒绝，不要求额外动态清理。联合14/14、350+1/runtime20与record24/23均通过仍不覆盖该缺口。T02/T06/T07重开，executing4/9；未改实现/合入/发布canonical。

## PLAN-770 第十一轮最终独立复审闭合（2026-10-15，pass）

受审提交 `afe45e2d65332b0cd448f3a2b5edf562903296b6`，revision2；[R11报告](attachments/770/review-r11/REVIEW.md)。**P770-R10-01 closed**：两个冻结漏释放反例source/HIR/真实Bundle受控拒绝ownership-required；其余caller/callee合法控制保留唯一FREE。

89 source+95 HIR历史原字节全重放/hash对账，唯一4项行为变化为R10反例两腿恢复正确拒绝；R2..R10受测阻断集闭合。新9 source+11 HIR嵌套/多owner/终止/Drop组合正反控精确trace通过；联合14/14，core361+1/runtime20，record24/24（23 cases），无新增阻断项。既有历史needs_fix记录保留；本段是当前闭合收据。

Plan **reviewed8/9**，T09实际合入/规范沉淀/导航/ledger/index/归档/批回归到期/guard收尾pending；未修改实现或合入。基线/依赖变化须重绑复审。

## PLAN-770 第三轮最终独立复审（2026-10-14，needs_fix）

受审提交 `41291aa10d22eb2e9a263e7aa574361fb55eafd1`、revision2，原树clean；详见 [R3报告](attachments/770/review-r3/REVIEW.md)。r2原例17 source+19 HIR已恢复预期，旧证据不抹去；full-invariant仍有以下合同内阻断，登记不授权延后/缩围。

| ID | 级别 | 当前缺口 | 修复/验收 |
|---|---|---|---|
| P770-R3-01 | P1 | 嵌套跳过move漏FREE、条件Drop双FREE、false臂move后合法读取误拒 | AC03/04/05，T02/04/05/06；按可达出口真实责任join，move/Drop统一，嵌套/终止/fall-through正反控 |
| P770-R3-02 | P2 | 普通借入参数同源mut/view前门漏拒 | AC03/04，T02/04/06；五类来源身份与派生view闭环，保持独立参数合法控制 |
| P770-R3-03 | P2 | 临时FREE早于同完整语句后续mark，违背774 D04 | AC03/05、SD，T05/06/07；完整语句尾寿命且4096帧有界；不能自行改expected/SD |
| P770-R3-04 | P1 | 纯清理义务runtime派生漏检；无requires/capability/sidecar仍build0 | AC01/04/06，T02/05/06；操作/调用/清理统一实际需求并接三门 |
| P770-R3-05 | P1 | 新runtime需求扫描先于结构验证，Eq.lhs=u32::MAX触发索引panic | AC04，T02/06；非法Bundle受控Err、不得panic，确认变异+合法反控永久化 |

本轮完整13/13门禁、ac-core218 passed/1 ignored、runtime20 passed、零warning/fmt clean、741/745/767均绿；五项有新增source/HIR或程序化API反例与raw输出。状态退executing2/9，保留T01/T03；未修代码、合入、归档或canonical/live ledger沉淀。

### Plan 771（2026-10-14，独立 final review R1，needs_fix）

合同内阻断，非允许延期债务；计划回到 executing 1/9，T-02..07 重开。
受审提交 ecd9530d0086d0bdae35ef09cf229f2fb6f91468（lang-771 / plan-771-dev）。
[报告与永久反例](attachments/771/review-r1/REVIEW.md)含原始输入、结果、AC/task、源码定位与重放命令。

| id | 级别 | 缺口 / 修复归属 |
|---|---|---|
| F-771-R1-01 | P1 / blocking | nested record 自赋值与 p=swap(p) copy-elision/out-slot 覆盖存活输入，两 PE exit12；T-04/05/06/07，证明无重叠或用临时再提交 |
| F-771-R1-02 | P1 / blocking | 位置构造 Q(7) 未实现却在计划/SD 声称支持；T-03/05/06/07，实现 declared-order 构造及源码/HIR/PE 证据 |
| F-771-R1-03 | P1 / blocking | Call binding.arg 越界实际 Bundle 变异在 verify.rs:901 panic；T-02/06/07，前置 bounds 与受控诊断 |
| F-771-R1-04 | P2 / blocking | HIR copy 首个失败分支与成功同 exit1，故坏断言仍通过 native test/gate；T-05/06/07，区分退出码与故意失败控制 |

18步门禁全绿（187/187、record_native 9/9、旧741/745/767）不能抵消反例。
修复后同树提交、重放和独立复审；未发布 canonical/ledger、未合入归档清理。

### Plan 771（2026-10-14，独立 final review R2，needs_fix）

修复提交86f3a91a0cabfafede9b9b69579d368bdf3df522；原F-771-R1-02/03/04闭合，
F-R1-01原例闭合但全值语义不变量尚未闭合。22步门禁与199项测试全过不能抵消反例。

| id | 级别 | 缺口 / 修复归属 |
|---|---|---|
| F-771-R2-01 | P1 / blocking | record constructor前一个record值仅保存指针，后一个字段mut调用改源对象后才复制；命名/位置两PE exit11，显式副本control exit0。T04..07；需按源码序捕获record值，区分value与borrow语境，源/直接HIR永久反例与覆盖调整。 |

[报告/冻结输入/hash/重放](attachments/771/review-r2/REVIEW.md)。计划executing3/9，T04..07重开；
两次final non-pass后下次交接先提供不变量诊断与覆盖调整。canonical/ledger未发布，未合入归档清理。

### Plan 771（2026-10-14，独立 final review R3，pass）

绑定e0ad328d80bfe00ca7563174b3352edeb8e6347b / revision2，reviewed8/9。
F-771-R1-01..04与F-771-R2-01全部闭合：旧反例重放/双向源码序值捕获/HIR故意失败控制/借位冲突/新组合PE均通过。
24步门禁/202项测试/15项native/旧741/745/767全绿。[报告与冻结证据](attachments/771/review-r3/REVIEW.md)。

| id | 级别 | 残余项 / owner |
|---|---|---|
| F-771-R3-01 | low / nonblocking 文档债务 | verification.md §4仍留旧187/9数量与耗时，而当前概述202/15；§4c声称旧行已移除。实际复审收据准确，不阻断实现验收。merge closeout修正当前验证表。 |

本pass不覆盖将来的整合代码；770若先合须新基线联跑并fresh review。未合入/发布canonical/归档/清理。

### Plan 781（2026-10-15，阶段 C 实施期发现，work 侧登记）

#### r3 独立复审（2026-10-15）


**2026-10-16 review-r11最新覆盖：final pass**。R08-C根路径遗漏经独立原反例确认关闭，R08-A/B及原短pane全部保持通过；R01..R08/H-781-01验收缺口全部关闭。当前基线lang **3dca8a39c62596b93de9785b9ac940f904983b32** + Reader **7bb1869aef771e8d02b953f25598361a0516b14d**；Rust定向130/130、签名配对1/1、原生锚点57/57、通道9/9通过。复用未变触面r8/r10证据（含Vue59、Reader66、MD1346章/TXT冷启动1347章/W-03），逐项依据见[最终报告](reports/781-final-review-r11-20261016.md)。C01/C02/C03/E02等既有非阻断边界/观察不冒称解决。**reviewed≠已交付**：merge-owned t/tv/tu/tt/th与Reader门禁pending，未合入/发布规范/归档。下方open/needs_fix均为历史状态，不覆盖本轮版本绑定的关闭结论。


**2026-10-16 review-r10最新覆盖**：R08上轮A/B两遗漏独立重放关闭，但 **R08-C P1 / open，T-19/T-23**：新增`!node.path.is_empty()`排除合法根path=[]，根级无controller pane虽已发布vnode键仍漏链，第6行y333.6越过128高viewport却隐式visible=true；显式根pane、可见首行和仅加controller对照正确，稳定帧复查仍失败。须区分合法根身份与不可用路径；非新增布局能力。Rust13/13、原生57/57、通道9/9通过；本轮MD1346章、TXT冷启动1347章、W-03第900章损坏检出/恢复全部通过，不能豁免根pane假阳性。R05/R06/R07保持关闭，详见[review-r10报告](reports/781-final-review-r10-20261016.md)。下方为各轮历史。


**2026-10-16 review-r9最新覆盖**：F-781-R08保持open（P1总体，T-19/T-23），原短pane/V-10/V-13旧例已闭但完整归属未闭。A/P2：tool_visibility只接受非空结构链，有效空链又几何回退，导致真实可见的非pane兄弟col被误裁掉。B/P1：结构函数只接controller键，跳过无controller内pane，外有controller+内无controller的第6行越过内裁剪仍假visible；显式内pane正确clipped_out。真实窗口初始/2.2秒后稳定查询均复现，探针exit1、实例已回收；Rust12项和原通道三例通过不能豁免消费端缺口。R05/R06/R07保持关闭，见[review-r9报告](reports/781-final-review-r9-20261016.md)。下方状态为历史。


**2026-10-16 review-r8最新覆盖**：R07输入引用泄漏经独立原反例确认关闭，R05/R06/H-781-01保持关闭。新增 **F-781-R08 P1 / open，T-19/T-23，AC-09**：resolve_pane_chain用目标与viewport正面积相交作为归属条件，导致被裁掉的子节点丢失pane链并只按窗口判visible；短pane底177，第6行target y363.8仍在窗口内，隐式visible=true，显式ag-pane正确clipped_out。原V-10/V-13稳定红；须分离归属与裁剪，保留D01多pane/标准controller控制，不以改驱动接受no_pane消红。Rust50/50、Reader66/66、VM57/57、Vue59/59和TXT1347章全扫通过不豁免该假阳性。见[review-r8报告](reports/781-final-review-r8-20261016.md)。下方为各轮历史状态。


**2026-10-16 review-r7最新覆盖**：R05数字准入关闭（0.0/-0.5拒绝，Reader66/66）；R06/H-781-01保持关闭。新增**F-781-R07 P2 / open，T-25/T-23**：shim_type_of使用pop_nv消费参数却未释放输入引用份额，100次调用并清栈+reap_all后残留100堆对象或100动态字符串，正常JSON调用对照回到基线；终态断言exit101。须按VM shim所有权约定消费/释放输入并补对象与字符串回归；非E02推测。见[review-r7报告](reports/781-final-review-r7-20261016.md)。下方状态为各轮历史记录。


**2026-10-16 review-r6最新覆盖**：R05旧-0.5、缺字段及字符串数字反例已修；H-781-01关闭；R06保持关闭。R05尚有P2类型合同缺口（T-25/AC-19，连带T-23）：浮点0.0两种字符串均为"0"，num_domain_ok仍接受，与本轮“仅非负VM整数、全部浮点拒绝”声明不一致。独立parse/serialize确认仍为浮点；未证明越界，数值零本身合法，问题限于类型准入/规范一致性。修复或显式论证合同语义修订后再审；见[review-r6报告](reports/781-final-review-r6-20261016.md)。下方各轮状态为历史记录。

**2026-10-16 review-r5当前状态**（覆盖下方实施交接中的全量关闭声明）：R06独立重启与短排水控制通过，关闭；R05缺字段旧例已闭，但负小数字节长度仍假成功，保持open。详见[本轮报告](reports/781-final-review-r5-20261016.md)。

| id | 当前状态 | 具体缺口 |
|---|---|---|
| F-781-R05 | P2 / reopened，T-25 | `> -1`不能证明非负整数；真实索引仅将首章body_len=19改为-0.5，load_meta仍接受，章读返回原标题、空body、word_count=18；正常/第二章/恢复控制均有证据。应验证完整数字消费域，不作单例修补。 |
| H-781-01 | P3 / 健康收口，T-23 | 本轮重启测试plan781_budget_http_tests.rs:449的dir、:481的dir2产生两个新增unused警告；可改underscore前缀以保留TempDir寿命，不能直接用`_`提前drop。 |

**再次复审状态覆盖（2026-10-15，review-r4）**：R04原CPU反例和R05原畸形JSON反例独立重放通过；下方“已修复”为实施交接记录，R05完整缺字段不变量仍open，新增R06修复回归。报告：[781-final-review-r4-20261015.md](reports/781-final-review-r4-20261015.md)。

| id | 当前级别/状态 | 缺口 / 归属 |
|---|---|---|
| F-781-R05 | P2 / reopened | Reader load_meta的typed数字绑定不构成存在性检查；只删除真实meta第一章body_len，仍接受且返回原标题、空body、word_count=18。原解析崩溃修复有效，不能扩大为全部缺字段拒绝。T-25/AC-19。 |
| F-781-R06 | P2 / new修复回归 | SHUTDOWN_DRAIN_CUTOFF是永久进程全局值；同进程关停后新VM/server的ping正常200，但同一100000次有限循环请求从200变为503 request cancelled，受前实例过期截止污染。T-22/AC-11/12/14/17。 |

报告：[781-final-review-r3-20261015.md](reports/781-final-review-r3-20261015.md)。以下为当前合同内阻断项，记债不代表验收完成。

| id | 级别 | 缺口 / 归属 |
|---|---|---|
| F-781-R04 | ~~P1 / reopened，T-22~~ **已修复（2026-10-15 修复轮，lang c3b09e233）** | parked三路测试通过，但连续CPU请求在200ms期限0.219s返回503后，5.973s仍写出late文件（30s期限同计算200正对照）。LegacyHttp循环未响应scope取消；不能用每次心跳park的fixture证明真实导入无迟到副作用。AC-12/14/17。**修复**：引擎驱动环协作式取消（50k 步安全边界探测绑定 scope 终止/全局排水截止）+ 取消 Err→503 映射 + owner 侧幂等 scope 收口 + 桥竞速 try_recv；CPU/park 两类四+三永久测试（th 9/9），反例 replay 绿。 |
| F-781-R05 | ~~P2 / new，T-25~~ **已修复（2026-10-15 修复轮，E01 根修 lang 33a9a6a94 + reader 97ceba9）** | Reader load_meta首尾形状门禁漏内部畸形JSON；`{"version":1,"source_sha256":"x","total_chapters":1,"chapters":[BAD]}`触发raise/catch后的调用帧毒化，chapter_json报str+NoneType（CLI exit1），未诚实返回索引缺失。F-781-E01底层债不能豁免AC-19。**修复**：走 E01 引擎根修（下条）+ load_meta 条目级五字段探测（缺任一→受控"索引缺失"，原生速）；反例回放绿（corrupt→受控/restore→恢复/exit 0）；错类型标量=动态类型边界成文（SD-11）。 |

| id | 级别 | 缺口 / 归属 |
|---|---|---|
| F-781-C01 | P2 / 新计划候选 | VM HTTP 段派发泵串行——单段无 park 的长忙 handler（10MiB 导入 70-230s）占住泵，共居 split-VM 前端的内部 HTTP（Init `/api/books`）饿死（实测 2/2 负载态 + 1/3 安静态）。781-budget-decision r3（D-1 预见的公平性证据坐实）；修复面 = 段泵并发化或 HTTP CpuSlice 化——D-1 冻结为 v1 非目标，需新计划。 |
| F-781-C02 | P3 / 路由 READER-001 | Reader 前端把 Init 内部调用失败当致命 → 进程退出 → 进行中导入连接中断（consumer 韧性：Init 重试/降级不自杀）。 |
| F-781-C03 | P3 / 预存（非 781 引入） | th 档 `http_e2e_back_proxy_real_routes_corpora_data_face` 在 776/770/771 合入后的 master 基线即红（`:id` 参数模板转发）——stash 基线同红实证；归属近次合入面，781 记录在案未修。 |
| F-781-E01 | ~~P2 / 待用户定路由（新计划候选）~~ **已修复（2026-10-15，781 R05 修复轮，lang 33a9a6a94）** | **VM 跨帧 raise 毒化**（781 阶段 E T-25 实施期发现）：被调函数内部 raise（即使被 catch）返回后，调用方帧的参数/局部槽位损坏为 None——最小复现 `fn maybe_raise(){try{json.parse("{bad")}catch{}}; fn caller(n int){maybe_raise(); return "n="+n.to_string()}` 崩 str+NoneType。**根因**：intercept_error 跨帧弹帧条件 `old_bp >= handler.bp` 把 try 帧自身弹掉（CallFrame.old_bp 全仓语义=帧自身 bp，五压帧点均在 bp 赋值后捕获）→ 同帧 catch 后 RET 弹空 → current_fn_n_args 不恢复 → 调用方 LOAD_LOCAL 参数臂（bp-n_args+param_idx-1）走 null 守卫。**修复**：严格 `>` + 最外被弹帧 old_* 恢复 n_args/n_locals/num_locals；永久回归 `plan781_e01_cross_frame_raise_catch_restores_caller_frame`（同帧 native raise/跨两层 opcode raise/catch 带参）。books_json 等既有 try/catch 消费面同步解雷；tv 163/163 + 帧/catch 族 34/34。 |
| F-781-E02 | P3 / 观察登记（未根因） | **循环上下文 find/池槽混叠**（781 r4 修复轮 t07 S11 实施期发现）：while 循环内 `json.parse`→标题变量→`find(needle)` 断言形态中，标题变量槽被观测读作 check 消息字符串内容（消息自嵌套）；顶层同形断言（S4/S9）稳定通过，最小复现不稳定（直接/嵌套 fn 调用 + 循环各形单独均复现不出）。S11 已改全串相等断言绕开（reader dcd6ca4）；E01 修复（33a9a6a94）不覆盖此面。疑似字符串池/槽分配在循环域的别名缺陷——需独立根因调查。 |

### Plan 782（2026-10-15，T-03 探针发现的基线预存缺陷，work 侧登记）

非 782 引入（master 合入基线即有），782 组合程序已规避，不转交本计划修复；与 §10.6 对应。

| id | 级别 | 缺口 / 归属 |
|---|---|---|
| D-771-A | P3 / 771 交付面 | 命名构造字段值位不支持二元运算表达式：`Pair { left: 1 + 2, ... }` 在纯 record 域报 `source.syntax: expected operator`（771 交付即如此）。需独立修复并回归 771 面；782 组合程序以 let 提升规避。 |
| D-770-B | P3 / 770 前门缺口 | text 域 assign 位 `.move`（`o = x.move`）产生 `source.internal`（adapter 发射 text descriptor 不接受的 `expr.move`）而非受控拒绝。770 该位本就不支持 move 标记，缺前门拒绝；782 组合域 assign 位 move 走 descriptor 接受的包装表示不受影响。 |


### Plan 782 final R1（2026-10-15；合同内阻断，owner=782 work）

受审 `b025a85aa38197700763b944d1b7fec2ecbc4ad0`；证据、原文与合法对照见 [R1 报告](attachments/782/review-r1/REVIEW.md)。下列登记不构成 scope 外延后批准；计划已退回 executing=2/9。

| Finding | 严重度 / AC | 缺口与关闭条件 |
|---|---|---|
| F-782-R1-01 | P1 / AC02/03 | 嵌套资源 FieldGet 在 let/return/ctor 隐式位复制，实际 FREE-INVALID。补完整拥有来源门和 clone/copyable 对照，前门拒绝隐式共享 owner。 |
| F-782-R1-02 | P1 / AC03 | `a = consume(a.move)` 释放同语句已移出的旧 buffer，读取返回值 trap70；按 RHS move 后责任生成 replace_frees，保全返回 owner。 |
| F-782-R1-03 | P1 / AC04 | pending_aggs 未随短路路径合流，循环 take→skip 重复 free；聚合临时按实际创建路径清理并补动态循环控制。 |
| F-782-R1-04 | P2 / AC04 | 文本与聚合局部/临时分开清理，跨类型创建顺序 LIFO 失效；补统一顺序及两个方向精确 trace。 |
| F-782-R1-05 | P1 / AC03/05 | 实际 Bundle Move.inner=u32::MAX 在 verify.rs:936 数组越界 panic；语义前结构界检并补永久 mutation；纠正现有 V08 取证映射。 |
| F-782-R1-06 | P2 / AC04/06 | mandatory V07 未接实际组合故障注入；Rust 模拟 P6/计划形状/runtime 自测不足。核对 status helper/fatal 实际路径，补第N申请/账本/预算/零长 oracle，并纠正已完成声明。 |

### Plan 782 final R2（2026-10-15；合同内阻断，owner=782 work）

受审 `a52a54472728755027078fe712a1de6d2002f905`；[R2报告与可重放反例](attachments/782/review-r2/REVIEW.md)。R1 原文已闭合，F03完整不变式仍未闭合；以下登记不构成延期批准。

| ID | 等级/验收 | 缺口 |
|---|---|---|
| F-782-R2-01 | P1 / AC04 | 外层 LogicalRhs 将内层 Agg.present 覆盖1；嵌套 &&/|| take→skip loop FREE-INVALID；须保留组合存在性并补真实内层跳过控制。 |
| F-782-R2-02 | P1 / AC03/04 | move 整根后仅字段赋值却恢复整个根 live；Str 字段悬空读取 trap70、嵌套record重复free；须拒绝部分重建，同时保持完整根重建/存活字段替换合法。 |

### Plan 782 final R3 闭合（2026-10-15）

受审 `17508b703c84e6f24496ede7b908621a1c05f365`；[R3完整报告](attachments/782/review-r3/REVIEW.md)。F-782-R1-01..06、F-782-R2-01/02 **全部关闭**；保留上方历史记录。90定向测试、22原文控制、9真实API控制与15新增组合控制复验通过；嵌套聚合存在标记与join后回滚、三字段终型×两语句期moved根均有实际oracle。代码/验收/Spec final pass，merge-owned联合收口/归档/清理仍pending。D-771-A/B/C既有独立登记不受此闭合影响。

### Plan 783 探针边界与后续阶段候选（2026-10-15；work 阶段登记，非验收缺口）

以下为 PLAN-783 探针的**已声明边界**与生产化差距（feasibility.md §4 / perf-report.md / spec-delta SD-04），供后续计划取材；不构成本计划的延期批准。

| ID | 等级 | 内容 |
|---|---|---|
| D-783-A | P2 | GC 与查询并发的尾延迟可见（R1 修复后 30 样本：P99 667ms vs 同进程基线 509ms；GC 删除已实证 77 块/22 趟，归因含 liveness 互锁排队+删除 I/O 交错）。生产化需 GC 限速/有界批次让路（Design40 §7.2），探针未实现调度。 |
| D-783-B | P2 | 对象命中路径由 rust-lld 子进程链接支配（~210ms）：增量链接/对象缓存直出 PE 的增量发布（A10 拆阶段）未做。 |
| D-783-C | P1（生产差距） | auto-cache `BlobStore::put` 固定 tmp 名：结构性风险（R1 F-08 反例）；探针以 per-chunk LockFileEx 有界等待（10s）串行化规避并实测重叠双进程同键行为——探针证据不构成生产 BlobStore 原生并发安全的证明；生产修复/上移未做（SD-04 差距清单）。 |
| D-783-D | P2 | 无 pack/compaction：空间归还以 blocks 层字节为证（恢复趟已清 trash，R1 F-06 修复）；SQLite 主文件不收缩（freelist 复用，高水位为声明行为）；NTFS 簇级 slack 未计量（已声明局限）。 |
| D-783-E | P2 | A03 布局人口为确定性造数：证明分页/预算/共享机制，不冒充通用 CST；真实 grammar-driven CST 归 Design39 线后续计划。 |

### Plan 783 final R1 阻断（2026-10-15）

受审 `62d93dae82546e5685f164382345ad4050690fa2`，结论 **needs_fix**；[完整报告与复现](attachments/783/review-r1.md)。以下均为既有 r1 合同内缺口，不能以债务登记替代修复。T-01..07 重开；历史工作收据保留，非当前通过证明。

| ID | 等级 | 未闭合事项 |
|---|---|---|
| F-783-R1-01 | P1 | GC 快照后新 lease+hard root 取得成功，但仍删除产物；实测 lease_live=true/readable=false。 |
| F-783-R1-02 | P1 | perf --root 无 marker 检查即递归删除目录；受控外部哨兵丢失。 |
| F-783-R1-03 | P1 | GC 留 deleted chunk 行，重发布 INSERT OR IGNORE 不复活；put成功/get miss。 |
| F-783-R1-04 | P1 | CAS 读只验自校验不验请求 ChunkId；合法异内容替换被接受。 |
| F-783-R1-05 | P1 | LayoutView 绕过框架/身份门；损坏页返回值，非法偏移触发 panic。 |
| F-783-R1-06 | P2 | conflict 的无 artifact chunk 行永不入回收；recover 不处理 trash。D-783-D 的 recover 释放说法待修正。 |
| F-783-R1-07 | P1 | churn 仅7种源码，gc_runs 是调用次数；perf 未证实际删除，资源计量及尾延迟归因不成立。D-783-A 删除 I/O 归因待重证。 |
| F-783-R1-08 | P2 | 同 chunk 竞争立即 Internal 失败，未有串行/重试协议；所谓跨进程并发测试实际顺序执行。D-783-C 探针串行零复现依据待修正。 |
| F-783-R1-09 | P1 | 聚合器接纳 ignored/无摘要；acceptance 为66 passed+1 ignored，非76/0，perf 合同无env直接返回。 |
| F-783-R1-10 | P2 | probe cargo fmt --check失败；依赖shim warning属未改基线。 |
| F-783-R1-11 | P2 | 诊断render使用空path/source，丢当前工程来源绑定。 |

### Plan 783 R1 修复轮（2026-10-15；work 同树修复,受审基线待 R2 重绑）

**最新R8（2026-10-16，文档受影响复审）**：受审 `46dc5f442851bbcc6d7e7c647d21b0966f1f5a64`，**pass**；[R8报告](attachments/783/review-r8.md)。F-783-R7-01关闭：首行恢复、六场景/GC计数/正文与冻结JSON完整读回及独立逐值校验一致。代码/依赖/脚本/JSON未变，复用R7的93+1白名单验收；未重跑512/30。Plan reviewed8/9，merge收尾的可复用门禁收据核验、文档落地、归档/guard清理pending。下方R7及此前状态为历史快照；D-783-A..E探针外后续候选保留。

**最新R7（2026-10-16，落地后受影响复审）**：受审 `c00f77b526be85e758afaf2187f316eaa01559d8`，**needs_fix**；[R7报告](attachments/783/review-r7.md)。RuntimeInjection适配与18族93项验收通过，R6历史闭合保留。仅F-783-R7-01(P2，AC-05/06，T-06/07)：closeout再生人读报告表头串入旧表格，正文/GC计数与冻结JSON混轮（GC-P99旧774vs当前503等）。需原树docs-only纠错后文档复审，不要求为文案重跑512/30。已落地事实保留，归档清理pending；executing5/9。下方R6及更早状态为历史快照，非当前最终结论。

**最新R6（2026-10-16）**：受审 `aa8c666caa793891c9085efa3f8675ef8f6fe7d1`，final **pass**；[R6复审报告](attachments/783/review-r6.md)。R5三项全部关闭：失败/清理受阻残留消耗配额及恢复后再写控制通过；人读报告与JSON/预留指标一致；新增warning清零（shim旧基线单列）。18族93 passed+1白名单ignored，fmt/diff绿。R1–R5下方开放状态为历史快照，不再表示当前缺口；D-783-A..E实验外后续候选保留。Plan reviewed 8/9，merge-owned完整closeout512+30及知识沉淀/归档合入/guard清理pending，未宣称交付收尾完成。

**最新R5（2026-10-16）**：受审 `4ca6f3a0f6c2415d693a887a6e19b3a760fc128d`，final **needs_fix**；[R5报告/逐项证据](attachments/783/review-r5.md)。91项正常验收通过；R4孤儿回收与报告发布失败传播关闭，普通并发预算原例关闭但完整失败出口未闭。以下仍属合同内修复事项，非延期债务；下方“最新R4/R3”等为历史快照。

| ID | 等级 | R5当前缺口 |
|---|---|---|
| F-783-R5-01 | P1 | CAS rename重试耗尽留下3MiB.tmp，后续预算仅扫staging漏计；失败→再写实测总临时9,437,328>8MiB。F-R4-02完整不变式仍未闭。 |
| F-783-R5-02 | P2 | perf-report GC表格342/509/544与当前JSON227/382/419不符；restart比较方向及预留峰值/实际staging语义未同步。 |
| F-783-R5-03 | P2 | 本轮新增gc.rs:307 unused total_candidates与review_r4_.rs:17 unused Write，health未过。 |

**最新R4（2026-10-16）**：受审 `bb78975db1feff8a5b624e2be7dbcd24739beb16`，final **needs_fix**；[R4报告/闭合表/反例](attachments/783/review-r4.md)。R3主要原例已闭、acceptance88+1白名单ignored绿、无探针新warning；下方R1/R2/R3为历史记录。以下为既有合同内剩余缺口，不能以债务登记替代修复。

| ID | 等级 | R4当前缺口 |
|---|---|---|
| F-783-R4-01 | P1 | GC known集合包含全部状态行，遗漏deleted行+重现CAS及live无artifact块；前者显式recover也不收，后者GC不收。无pin却持续超low。 |
| F-783-R4-02 | P1 | 独占锁仅保staging，CAS.tmp副本未预留；2×3MiB在os32退避期间额外temp合计12,583,104>8MiB。PEAK还把拒绝申请9,437,328称作实际6,291,552驻留。 |
| F-783-R4-03 | P1 | 报告校验成功后Copy-Item目标被占用，IOException未进入failures，closeout最终exit0/PASS且新证据未发布。 |

**最新R3（2026-10-15）**：受审 `e04de7b960e2a6c13ea39a16f42532c23a325ee4`，final **needs_fix**；[R3完整报告/闭合表/反例](attachments/783/review-r3.md)。下方R1/R2表为历史记录：R2原文反例与84项正常验收本轮通过，但完整不变式未闭。以下为合同内修复事项，不构成延期或预算变更批准。

| ID | 等级 | R3当前缺口 |
|---|---|---|
| F-783-R3-01 | P1 | shared liveness不互斥预算预留；4×3MiB实际staging12,583,104>8MiB，4成功且peak仅报3,145,776。 |
| F-783-R3-02 | P1 | GC用DB live行替代物理blocks，crash orphan漏计；真实total3,235,888>low524,288却backoff=None。 |
| F-783-R3-03 | P1 | recover有namespace门但GC没有；staging根junction下旧目录被递归删除，外部自建哨兵丢失。 |
| F-783-R3-04 | P2 | closeout正确exit1拒绝非法perf，但仍无条件覆盖旧报告；失败保留/校验后发布未闭。 |
| F-783-R3-05 | P2 | SD仍写DB不收缩/旧发布协议，perf-report仍旧22趟77块与旧延迟，未跟新JSON及代码同步；缺完整before/after规范增量。 |
| F-783-R3-06 | P2 | 新layout:569、node:193两处unused_mut；非shim基线，health gate未过。 |

**R2 裁定：下文为 work 历史声明，不能作为11项完整闭合证明。** 受审 `90a35f6841f37b40df668275c4ccc338b2233630`，final **needs_fix**；[R2报告/逐项闭合表/原始反例](attachments/783/review-r2.md)。R1 F-04/10/11关闭，其它旧例修复保留；以下合同内缺口不得降级为未来债务。

| ID | 等级 | 当前未闭合事项 |
|---|---|---|
| F-783-R2-01 | P1 | CAS投放先于shared liveness；recover(false)可删在途复用块，随后put成功/get miss。 |
| F-783-R2-02 | P1 | B header常量13/实际15，13/14/21/22字节记录仍panic；A偏移2^48截断后被接受。 |
| F-783-R2-03 | P1 | 同进程staging仅毫秒+PID，4线程成功发布后3份不可读；acceptance及定向重放reader/GC均os32失败。 |
| F-783-R2-04 | P1 | 新trash恢复只检子项reparse，不检namespace根junction；外部自建哨兵被删除。 |
| F-783-R2-05 | P1 | 512总量低水位断言降为高水位+手动全扫；原r1未获修订。快控final4,350,603>low600,000仍判收敛；峰值/资源/overlap证据待补。D-783-A/D不能据此豁免合同。 |
| F-783-R2-06 | P1 | closeout显式512仅验exit：0例churn与无写入perf模拟仍返回PASS，普通acceptance硬化不能代替merge载荷校验。 |

R1 全部 11 项 finding 已修复并以 `tests/review_r1_.rs` 12 项永久回归钉面(逐条镜像反例):F-01 liveness 互锁(发布/注册共享锁 vs GC/恢复独占锁+注册时存活校验);F-02 perf 改为独占 marker 子目录、绝不删给定目录;F-03 chunk 状态 upsert 回 live+级联删行;F-04 读取时 CAS 地址复验(HIR/object 双消费者);F-05 布局读取路径完整准入(框架+地址+字段界,未知布局/短记录/越界偏移受控拒绝);F-06 恢复覆盖已提交孤儿行/trash 残留/tombstone 级联;F-07 churn 512 真异版本+判别 oracle(越限/真删/收敛),perf GC 场景 22 趟/77 块真实删除/0 失败;F-08 有界等待(10s)+失败清理 staging+真实重叠双进程同键竞争;F-09 聚合器清单化(在场/最小通过数/ignored 白名单+已提交 perf 合同实证校验);F-10 cargo fmt 全绿;F-11 诊断绑定当前工程源路径。下列候选条目已按修复后事实制正。闭合由 R2 独立复审确认,本节不构成最终通过声明。

### Plan 785（2026-10-16，T-01/T-05 实施期发现的基线预存缺陷，work 侧登记）

非 785 引入（master@340ab95fd 基线即有）；785 已按登记边界规避（fixture UI 形态改走 workspace 锁定 rlib 重放、触面文件单独 rustfmt），不转交本计划修复。

| id | 级别 | 缺口 / 归属 |
|---|---|---|
| F-785-P01 | P3 / 预存（779 交付面腐烂） | `{ui}` 与 `{ui, ui-clipboard}`（无 iced）feature 组合在当前 master 均不可建（8 错：`ui::iced/session/dynamic` 缺失 + `log::set_boxed_logger` feature 缺）——779 fixture 文档化的 UI 复跑命令 `--features auto-lang/ui` 已烂（可建 UI 形态仅剩 ui-iced 全家桶）。另：779/785 fixture 独立 workspace 解析新 UI 锁时 wgpu-hal 版本漂移编译失败（779 R3 同款），UI 外部证明只能走 workspace 锁定 rlib 直编（覆盖边界=锁身份随主 workspace，不构成新 UI 锁发行验证）。归属：feature 图整备/跨仓发行依赖身份验证，需独立计划。 |
| F-785-P02 | P3 / 预存（仓级 fmt 卫生） | `crates/auto-lang/examples/ui_container.rs:195` 存在未闭合双引号（E0765）使全仓 `cargo fmt -p auto-lang` 直接失败；且仓内大量文件存在 fmt 漂移（本会话 rustfmt 递归波及 ~48 文件后已全部回滚，仅保留 785 触面文件格式化）。归属：独立 fmt 整备清理（修复坏 example + 全仓一次性格式化落单独提交）。 |

### Plan 785 final review R1（2026-10-16，needs_fix）

受审 64c72d20c2e081b563760c1c4fe38761ccc6d00b；以下为合同内返工项，不批准延期。[完整报告](attachments/785/review-r1/review.md)。

| id | 级别 | 缺口 / 归属 |
|---|---|---|
| F-785-R1-01 | P2 | 新 adapter 测试及 bridge 构造测试与 plan785 默认槽测试未共锁；6项 libtest 并行第2次重放在 :55 “缺席=无 provider”失败。须统一相关默认状态测试的隔离并保留恢复，不能仅依赖 nextest 进程隔离。 |
| F-785-R1-02 | P2 | fixture tests/clipboard_vm.rs:498 新 unused shim_clipboard_text 导入，no-ui/UI 编译均警告；删除并验证两形态。 |

### Plan 785 final review R2（2026-10-16，needs_fix）

受审0ac6e2ff5ced743974ce274bb0fa8cf424c14453；[R2完整报告及闭合表](attachments/785/review-r2/review.md)。F-785-R1-02已闭合；F-785-R1-01原6项反例30/30通过，但完整不变式仍未闭：普通plan320 VM高层测试经run_with_capture→installer间接补默认槽，不受新增共享锁约束。20项轻量组合第14轮复现plan785缺席断言:55失败（19/20）。本条为原合同内剩余缺口，不批准延期；T-05/06重开。下次work交接应附连续两轮失败的诊断与完整隔离/永久组合反例调整，不能只扩展具名provider测试锁域。

### Plan 785 final review R3（2026-10-16，pass）

受审c49ca102abb198006ef1737a87522e37292a2c99；[R3报告](attachments/785/review-r3/review.md)。F-785-R1-01完整关闭：共享libtest缺席锚改构造式，公开入口全局缺席合同仍由独立进程no-ui fixture验证；R2混合反例21项×30轮全绿。F-785-R1-02保持关闭。此前R1/R2条目保留为历史，均非当前未解债务。预存F-785-P01/P02及新独立UI锁边界仍保留；merge-owned裸cargo t+tv及收尾尚pending，不宣称已交付。


### Plan 789 final review R1（2026-10-16，needs_fix）

受审 `1c916823376f748cd04a2f736e86f9fbe7f10624`；[完整报告](attachments/789/review-r1/review.md)。以下为原合同内缺口，必须在同一实施树修复后复审，不批准延期；T-05/06重开。

| id | 级别 | 缺口 / 修复要求 |
|---|---|---|
| F-789-R1-01 | P1 | V02测试读取的 `crates/auto-lex/tests/fixtures/v02-golden.json` 被`.gitignore:161 *.json`忽略，HEAD无该blob。本机绿依赖忽略资产，干净检出失败；将旧臂冻结件字节副本纳入提交并验证hash及提交内可读性。 |
| F-789-R1-02 | P2 | 合同T05严格边界门实际fail：config_drift_since_baseline + stale_baseline；不能用observe零违例/metadata一致替代strict。核对现有基线后按777规范刷新，严格正控及禁向负控重放，不加宽豁免。 |
| F-789-R1-03 | P2 | 新lex-consumer在正常cargo test中出现unused imports(LexError/LexerError)及dead_code(tokenize_all/tokenize_all_rest)共3警告；按测试职责隔离并零新增警告复验。 |

修复落点（2026-10-16 work 轮，待 R2 复核闭合判定）：F-01/F-03 提交 `7a76aef57`（golden `git add -f` 入库 blob `a09fa2c`、期望未重生、SHA256 与冻结件一致；consumer 测试代码收 `#[cfg(test)]`，复验零警告 4/4）；F-02 提交 `f3726816d`（锚定路径 7d51845ff..刷新点逐项归因：根 manifest=785+789、auto-lang manifest=781+789、boundaries 配置与 auto-lex manifest=纯 789，均为已复审合入的合法增量；clean 树 `--refresh-baseline` 后 strict 正控 pass 0 violations、负控 `--self-test` 15/15，证据 attachments/789/review-r2/）。

### Plan 791 final review R1（2026-10-16，needs_fix）

受审 `0cd3e3e9f7e448fc95a1ef61b13761ac02d7e65e`；[R1报告](attachments/791/review-r1/review.md)。定向47项及外部consumer4项通过、生产真实委托core与净删成立。以下为合同内返工，不能作为批准延期：F-791-R1-01(P2，AC-02/05，T-01/05/06)：V02/V03没有非空lib_files/lib_paths、use库或缺失库加载顶层错误的旧/新对照；F-791-R1-02(P2，AC-05，T-05/06)：新common helper产生6条dead_code warning、两个crate fmt失败及Cargo.toml EOF空行diff-check失败。计划回executing 3/8，merge-owned门禁pending。

预存后续债候选（本次提取不要求修行为）：D-791-01 AutoFile/AutoCode变量不可见及lib_files作用域错配（库项仍须F-01补实测）；D-791-02 shared-interpreter渲染不消费fstr_note/lib_paths（template.rs仍TODO，具体use行为待F-01冻结）；D-791-03 auto-man exporter/builder与asset模板仍未迁离语言栈。既有autogen_tests.md bool期望已在测试冻结提交对齐true，不再列为开放实现缺陷。这些记录不覆盖或豁免上述两项返工。


F-789-P01 / P3（预存资源缺口，非789新回归）：扩大widget定向筛选遇到`plan051_ext_widget_markdown_renders_from_vm_adapter`于:56因`corpus app.at`缺失失败（123pass/1fail/1ignored）；`test/ui/plan051_ext_widget/src/front/app.at`在受审树不存在、基面e4ac72a62的git tree也无该blob，测试源码本次未变，未进入词法/解析。本计划Parser/桥面定向验收已通过；后续资源补齐/测试基建负责，不能宣称宽筛选全绿。见789 R1报告及原始targeted日志。


### Plan 789 final review R2（2026-10-16，pass）

受审`f3726816db18d38996e3f80ae496d33719edc5e5`；[R2完整报告](attachments/789/review-r2/review.md)。F-789-R1-01/02/03全部关闭：golden受管blob与旧臂冻结件SHA256一致且34例重放通过；严格边界门pass零违例、metadata41边一致及15/15正负控；consumer4/4零警告。R1条目保留历史，不再为开放实现缺口。F-789-P01旧plan051资源缺口继续保留。Plan=reviewed 7/8；merge-owned裸cargo t+tv及规范沉淀/归档清理仍pending，未宣称交付完成。

### Plan 791 final review R2（2026-10-16，needs_fix）

受审 `b54cc4a2a1b95631c9e4726985615d66ba116c7e`；[R2报告](attachments/791/review-r2/review.md)。R1两项均闭合：新增库路径三臂+缺库哨兵覆盖，50项定向/consumer4项通过，fmt/diff-check通过、无新增crate警告。新增F-791-R2-01(P2，AC-04/05，T-05/06)：R1修复删除auto-gen/Cargo.toml末尾空行后未刷新777基线，strict实跑exit2（唯一stale_baseline，grandfathered2）。须原树核对锚定diff并按规约显式刷新、重跑strict后提交，禁止以闭包/observe替代。合同内返工不批准延期；executing 4/8，merge-owned门禁pending。D-791-01/02库预存行为已由本轮fixture补实测，其未来行为修复债与本次元数据缺口分列。

### Plan 787 复审 R1 修复轮（2026-10-16，findings 全闭合送审）

受审修复提交 `afbacfbcc644d246a2bf3a0ae6185bbd9e6ca457`（R1 报告
attachments/787/review-r1/）。F787-R1-01..10 全部闭合：反例重放 7/7（修复前
1/6）、acceptance 16 族 90 项 ALL PASS、783 触面 --lib/admission_/dep_audit_/
identity_/concurrency_/review_r* 全绿。修复轮提取的预存后续债候选（本次不
要求修行为，均非阻断送审）：

- D-787-01 probe put 提交成本随块数超线性（staging 预算锁每次全目录扫描
  CAS tmp）：64MiB 负载 4700 次 put 致构建 204.7s 主要耗于此。783 既定边界
  （GC/提交协议冻结），787 已以源页 256KiB 聚合缓解（4096→256 put）；
  未来大负载语法产品化前需 783 侧批量提交/增量扫描方案。
- D-787-02 debug 构建下增量编辑时延不优于 fresh（227ms vs 200ms，264KiB）：
  增量收益本轮以重扫字节/重解析声明数/内容块复用率为证据面，时延优势
  非主张；release 档复测留待后续语言扩面决策（matrix.md §2/§5 如实声明）。

### Plan 791 final review R3（2026-10-16，pass）

受审 `561a61fc694f6f1a0a493300bf6385c8e11f96dd`；[R3报告](attachments/791/review-r3/review.md)。F-791-R2-01关闭：基线唯一变化为base_revision重绑，41声明边/规则与2项grandfather完全不变，新冻结头strict独立实跑pass/0 violations/2 grandfathered。R1两项保持关闭；实现/fixtures/测试配置/依赖锁未变，明确复用R2独立50项+consumer4项及health证据。此前R1/R2开放结论均为历史，当前无合同内未解finding；D-791-01..03预存行为/未迁债仍保留。计划reviewed 7/8；merge-owned裸cargo t+定向全测及规范/ledger/归档/guard清理pending，未宣称交付完成。

### Plan 787 复审 R2 修复轮（2026-10-16，findings 全闭合送审）

受审修复提交 `f7ea3a9e93bb76e0187c10fa280f032baa0fbcbd`（R2 报告
attachments/787/review-r2/）。F787-R2-01..11 全部闭合：R2 反例 18/18（修复前
7/11）、R1 反例 7/7 保持、acceptance 16 族 95 项 ALL PASS。两连败诊断已入
计划 §9（根因=修复未到不变量级+oracle 强度不足）。预存后续债候选更新：
D-787-01（probe put 提交成本超线性）维持——R2 轮目录页加密到 4096 条/页后
put 次数进一步上升（64MiB 构建 366s，仍为 probe 边界）；D-787-02（debug 档
增量时延非主张面）维持。

### Plan 792 final review R1（2026-10-16，needs_fix）

受审 `8a83e1f39383b43c01b5b159dacef8d2a89fd7c2`；[独立报告/反例/AC/SD冻结](attachments/792/review-r1.md)。F-792-R1-01（P2）：资源校验只在driver比较原fixture，清单hash改零仍True，真实locked构建缺图仍exit0；F-792-R1-02（P1）：再交付准备失败前删除旧app/锁/资源，CLI红时旧产物已丢；F-792-R1-03（P2）：sidecar可成功发行主检出绝对path，破坏独立来源/重定位；F-792-R1-04（P3）：新增rust_ui两处fmt差异。均为合同内开放项，登记不批准延期；Plan回executing 2/8，保留T01/02，重开T03..06。独立fresh build161s、relocated locked131s、delivery单测5/5；首次driver12/14因review scratch在仓内使V04条件不符，按合同仓外独立补跑V04两项全过。新反例仍红；merge-owned全档/规范/ledger/归档/guard均pending，未改实现/合入。

### Plan 787 复审 R3 修复轮（2026-10-16，findings 全闭合送审）

受审修复提交 `15cfeac97`（R3 报告 attachments/787/review-r3/）。F787-R3-01..06
全部闭合：R3 反例 8/8（修复前 1/7）、R2 18/18 + R1 7/7 保持、acceptance
16 族 98 项 ALL PASS。三连败诊断已按轮留档计划 §9（R3 根因=R2 调整仍旧例
级）。D-787-01（probe put 成本超线性）维持——目录页 2048 条后 64MiB 构建
548s；D-787-02 维持。

### Plan 792 final review R2（2026-10-16，needs_fix）

受审 `477e498199ed6302a1e9724e89cbb8d2625bb65b`；[R2报告/闭合矩阵/反例/SD](attachments/792/review-r2.md)。R1-F01正式资源校验与F04格式CLOSED；F02/03原反例已修，完整不变量仍失败：F-792-R2-01（P1，修复回归）固定同级 .<name>.delivery-staging/.delivery-old 无归属检查即递归删除，两个外来sentinel丢失、CLI均exit0；F-792-R2-02（P2，边界未闭）Windows根相对 /autostack/... 绕过两层is_absolute/深度检查，成功发行指向主检出的path；metadata仍是子串包含。资源独立7控、delivery7/7通过，旧包预检失败/生成失败/换出失败均保留。Plan=executing 2/8，T03..06重开；第二次final失败，下一次work交接须根因与覆盖/设计调整表。根Cargo.lock实际gitignore，历史“已提交锁”叙述纠正并冻结实际锁快照/hash。两项为合同内开放项，登记不批准延期。merge-owned全档及收尾pending，未改实现/合入。

### Plan 792 final review R3（2026-10-16，needs_fix）

受审 `dc645528f506f7887be8e4428ade53486cd9b777`；[R3报告/闭合/正式反例](attachments/792/review-r3.md)。根因/覆盖表已核，R2十组旧例按预期通过，R1资源/格式保持CLOSED；完整约束仍失败：F-792-R3-01（P1）备份只看通用manifest存在，CLI成功却删掉另一应用unrelated_app的合法交付包；F-792-R3-02（P2）边界只匹配固定文本path空格/双引号，现行sidecar原始TOML表及源manifest的紧凑单引号path均成功发行，真实cargo metadata确认本地源在包外。两项均延续原合同约束，登记不批准延期或缩小要求。driver23/23（CLI1+验收22）、delivery8/8、资源7控；fresh真实build117s、重定位locked121s。Plan回executing 2/8，T03..06重开；下轮覆盖表须治理操作归属与TOML语义，未修实现/合入，merge-owned全档及收尾pending。

### Plan 792 final review R4（2026-10-16，needs_fix）

受审 `33d45f70879ed5066ffbe9198ba59c83a5fac0f1`；[R4报告/旧例闭合/新增GC反例](attachments/792/review-r4.md)。R3他应用交付与两TOML入口均CLOSED，旧13条语义观察与资源7控按预期；新增F-792-R4-01（P1，修复回归）：生成前GC只看换出标记+清单，未证明已有新包成功替代。正式旧包处于换出后、换入前状态（根缺失），重试先GC删唯一旧备份，再因缺sidecar模块exit1，最终新旧包均不存在。不是新增自动恢复要求，而是本次失败不得主动销毁唯一已有旧包。delivery8/8、fmt/diff-check绿；正常独立构建收尾证据见报告。Plan回executing 2/8，T03..06重开；后续覆盖表需区分事务标记存在与成功提交后可回收。合同内开放项不批准延期；未改实施/合入，merge-owned全档/规范/ledger/归档/guard均pending。

### Plan 792 final review R5（2026-10-16，pass）

受审 `41d95ea95d6d8209d2373336e758729826bc1fbf`；[R5报告/全部闭环/AC/SD](attachments/792/review-r5.md)。R4-F01 CLOSED：正式失败重试保留唯一旧备份/载荷/清单/标记，随后成功重试才回收；R1..R3保持闭合，无新增finding。delivery9/9、独立资源7控、全部先前反例及生命周期控制按预期，fmt/diff-check绿。正常新生成包4621构建输入与R4字节完全一致，依赖/工具链/driver/配置未变，明确复用R4 fresh171s/relocated locked150s/driver25绿的证据；未声称重新跑完整构建。SD LF冻结patch对当前main dry-run通过；并行794 UI新事实/795 Man规范须增量保留。Plan=reviewed 7/8，merge-owned集成冻结裸t/合同触面tu及实际VM触面tv、受集成闭包变化影响的consumer检查、规范/ledger/索引/归档/guard清理pending。下方各轮开放状态为历史；尚未合入/交付。

### Plan 798 readiness / 定向复审 R1（2026-10-16，needs_replan）

受审 `ce860fb244597d7929b5bc911880326cb945fa78`；[报告/反例/AC/SD快照](attachments/798/review-r1/review.md)。F798-R1-01..07开放：T06..08尚未实施、796/788未满足合入门；全表合计65536改每函数65536未升revision（须回规划）；周转gate-ms=0反控body-edit832.4154ms仍exit0；编辑30样本仅1次重算、restart未换进程、GC串行；512churn替换未命中实际零编辑，内存/正确压力store水位证据缺失；MIR缓存仅定义未接线，mir_build计数掩盖整模块lowering；独立锁未跟踪且新增警告/fmt红。重开T01/T04/T05，executing 2/10；保留T02/03原work标记但未授独立验收pass。已知未完成项使本轮止于readiness与定向核查，完整语义/信任矩阵pending。均为合同内开放项，登记不批准延期；先显式修订资源合同，再原树work闭合并补齐实际绑定/runner/证据后送审。未改实现/合入，merge-owned全档和收尾pending。

### Plan 798 readiness / 定向复审 R2（2026-10-16，needs_fix）

受审 `31628c5d7e11e92d92e0d931f89700d8a34eba91`，plan r2；[报告/证据](attachments/798/review-r2.md)。R1预算revision、锁入库及worker阈值旧例有实证进展（0ms反控worker exit5）；R1-F01持续开放，T06..08仍未完成，binding子进程exit3。R1-F03/F05未全闭：F798-R2-01 P2正式脚本在写summary后又用未赋值benchOut覆盖，独立反控29bytes→0；F798-R2-02 P1私有内存仅bench前后端点差，暂存计数在closure重分配前记录，不能证明OS峰值/8+16+8分区上界（未声称实测已超限）。正规化丢失T01/04/05行首的任务表、重开T05，executing4/10；其余work声明保留但未授完整独立pass。已知未交付使本轮仍止于readiness/定向检查，完整最终验收pending；原树先闭合所有finding及必验项。登记不批准延期，未改实施/合入；merge-owned全档与收尾pending。

### Plan 798 R2 修复轮新债务候选：已着陆 scalar 前端瞬态内存峰值（2026-10-16，F798-R2-02 归因；2026-10-20 R12 精确归属更新）

PLAN-798 T-05 峰值采样（worktree 修复轮）实测：`auto_ac_prototype::source::
compile_scalar_source` 在 267 KiB 冻结参考负载上的**单相瞬态峰值 ≈180-211 MB
（peak working set / PrivateUsage）**，稳定复现（隔离归因测量 211.8 MB、
request 子进程 211.6 MB、bench worker 全程 215.7 MB，端点差值仅 ~7 MB）。
后果：PLAN-798 §3 "worker private-bytes 相对空载增量目标≤128 MiB" 在冻结
负载上未达——探针自身 MIR/ABC/AV/cache 各层合计个位数 MB，目标 miss ~98%
由该前端相位贡献。ac-core 为 798 的只读面（并行合同），本计划内不可修。
归属建议：ac-core 前端 owner（PLAN-741/745/767 面）在后续计划中对
compile_scalar_source 的瞬态分配做剖析与收敛（或由 798 后续修订在依赖合入
后重定目标语义）。证据：docs/reports/plan798/turnaround.md（r2.1 内存章节）
+ turnaround-summary.json（frontend_peak_bytes/target_met 字段）+
av_resources_peak_sampler_distinguishes_transient_spike（采样器区分性反控）。

**2026-10-20 R12-04 精确归属（T-01 义务交付，分阶段测量，常驻工具
`experimental/ace/crates/av/src/bin/mem_stage_probe.rs`（PLAN-896 迁移后现址，
原 `experimental/ac-av-probe/probe/src/bin/`；PLAN-899 T-03 修定位），release 独立进程
2ms 采样）**：冻结 273 575 B 负载上，parse+resolve+typecheck（公共 seam 逐段、
值全持有）合计 ≤ ~20 MiB；Emitter 渲染 atom_text 4 719 087 B；
**`descriptor::bind(scalar_descriptor, atom_text)` 单独运行峰值
166 649 856 B ≈ 158.9 MiB——即 ac-core 公开缝 `compile_parts_with` 强制的
"源码→atom 渲染→atom 整体重解析+重绑定"架构内部、单一公共 API 调用内即超
128 MiB**；compile_parts_with 整体 209 444 864 B、完整 driver 请求 ≈207 MiB。
线性缩放（~765 B 峰值/源字节）：49/103/167/209 MiB @ 60/136/197/274 KiB。
798 侧（探针管线全层）个位数 MB，无授权内收敛路径；**2026-10-20 用户裁定方案 C 已落地**：PLAN-798 r5 §5.9 双线预算（A 前端瞬态≤224MiB ac-core owner / B 探针残差≤128MiB，均实测均硬门；T-11 @`06114f431`，当前证据 A=202.1MiB ✓/B≈3.5MiB ✓）——本条目转为改进机会记录：A 线收紧（ac-core 收敛 atom 渲染→重绑定架构）仍属 ac-core owner，非 798 阻塞项。

- 2026-10-16 PLAN-800 review R1：F800-R1-01（SD声称未实现的找包错误映射）、F800-R1-02（新核心格式门失败）为本合同待修候选，**不作可延期债务豁免**；见 [审核收据](attachments/800/review-r1/REVIEW.md)。当前 executing，T06/07待修复复审。

- 2026-10-17 PLAN-800 review R2：F800-R1-01/02 已在 c50e7a1c670c695766dfd81dcd572b446a99a31c 修复并独立验证 closed；[R2收据](attachments/800/review-r2/REVIEW.md)。无遗留延期债，状态 reviewed，merge-owned门仍 pending。

- 2026-10-17 PLAN-799 review R1：F799-R1-01（P2，新增ast::AutoResult破坏旧ast::*+error::*消费编译）为合同内待修候选，**不可延期豁免**；[独立反例与复审](attachments/799/review-r1/REVIEW.md)。状态executing，T02/03/05/06重开，原树修复提交后复审；整档/合入收尾pending。

- 2026-10-17 PLAN-802 review R1：F802-R1-01（P2，AC-03/V06 live iced 滚动消费与≤2s收敛必验缺口）为合同内开放项，不作可延期债务豁免；见 [R1报告](attachments/802/review-r1.md)。executing 4/8，T05/06重开；原树 work 补齐再送审，完整复审及 merge-owned 门禁 pending。

- 2026-10-17 PLAN-803 work T-06：Man 模板资源迁移登记的三项**预存遗留**（随资源层抽取如实入账，未在本轮修复——行为改善须另立计划，见 auto-man-assets/project.md 冻结语义节）：①`Templates::copy` 先创建/截断目标文件再 eval_template 的破坏性失败窗口（eval 错误会留下空/半截文件——基线实测 13 模板全部渲染成功，窗口当前不可由内嵌模板触发，但 panic 链逐字保留）；②模板求值旧 VM 插值怪癖（`app("${name}")`→`app("")`、多行整文件插值等，五族输出已按基线 `1dd123361a` 冻结在 tests/plan803_asset_facade_tests.rs）；③GHS exporter app 级 program.gpj mold 解析级求值失败（`Expected term, got Dep`，flipped 代码只含模板文本与数据无关、模板字节 hash 证明与旧臂相同 ⇒ 预存旧臂行为，default.gpj 生成正常，panic 边界已冻结）。收据：docs/plans/attachments/803/t01-oldarm-probe.txt + t01-newarm-replay-identical.txt；实现 904b5e5e0。

- 2026-10-17 PLAN-799 review R2：F799-R1-01已在4194fccc98f5c945288cceb030afd283726e1a8e修复并独立重放closed；新F799-R2-01（P2，auto-ast根模块导入顺序触发rustfmt --check失败）为强制健康门内待修项，不作延期豁免。ui-dialect-consumer锁定zvariant5.15.1镜像缺失为独立环境阻断（在线/离线均101），未误判代码回归；792交付独立25/25全绿。[R2报告](attachments/799/review-r2/REVIEW.md)。计划executing3/8，原树定向修复后复审，merge-owned门pending。


## PLAN-803 final review R1（2026-10-17，三项已由 R2 验证关闭；以下为历史 needs_fix）

受审 `bbad82a9f9a5b667d33fec28dcf680f6d95a1e7e`，revision=1；[独立报告与反例](attachments/803/review-r1/review.md)。F803-R1-01：三个 RustEmbed::iter 门面 opaque 返回破坏旧 Filenames 具体类型调用，旧正控过、新反例 E0308；F803-R1-02：新增测试 rustfmt 与 diff EOF 检查红；F803-R1-03：纯资源无 IO/内嵌说明缺 debug 读源码与 release 内嵌边界，实际解包 consumer debug 移开资源失败、release 成功，须如实说明而非追加未经批准的跨模式保证。T-02/03/04/06 重开，executing 2/8；T-01/05 完成证据保留。合同/健康/SD 缺口不能以记债代替关闭。原树 work 修复提交后复审，merge-owned 全档、Spec/ledger/归档/清理 pending；未合入。

- 2026-10-17 PLAN-799 review R3：F799-R1-01/F799-R2-01均closed；8069076b7c1b2dcba43bebb794ba9f901be1b6d2根入口格式门及永久回归独立通过，外部UI方言同锁文件26/26通过，R2环境oracle缺口清除，无新增延期债。[R3报告](attachments/799/review-r3/REVIEW.md)。final pass、reviewed7/8；冻结t+tv+tt+tu及合流/Spec-ledger/归档/guard仍merge-owned pending，未合入。


## PLAN-803 final review R2（2026-10-17，已由 R3 验证关闭；以下为历史 needs_fix）

受审 `a9b401421d205fdfea5c9c8b66d195c8589771e5`，revision=1；[报告](attachments/803/review-r2/review.md)。R1三项API/格式/构建模式说明均独立验证关闭，资源6/6、门面9/9、consumer4/4、旧asset1/1、adapter11/11与模式/缺资源反控通过。新 F803-R2-01：asset.rs:80/133/192具体Filenames修复引入三条refining_impl_trait_reachable警告（28→31），健康门未闭；保持具体API类型，以最小范围显式允许有意细化及理由，勿改回opaque/全仓关警告。仅T-03重开，executing5/8；修复提交后复审受影响警告/API正控。merge-owned整档与沉淀/归档/清理pending；记债不批准延期，未合入。


### PLAN-803 R3 闭合收据（2026-10-17）

F803-R2-01于`b455b4ef99210ab7d40e95c4b9e8340ad79e3340`独立验证关闭：三个方法级有意细化声明保留具体API，auto-man警告31→28回预存基线，无新增警告；标准门面9/9与格式检查通过。[R3报告](attachments/803/review-r3/review.md)。R1三项亦已闭合，无开放复审finding；原非目标遗留债仍留存。Plan reviewed7/8；merge-owned冻结门/沉淀/归档/清理pending，未合入。

- 2026-10-17 PLAN-799交付后核查：代码映射/祖先关系/工作树清理确认；F799-CLOSEOUT-01（P2，旧活动draft删除仅为未提交D，HEAD仍双计划）及F799-CLOSEOUT-02（P2，baseline/driver收据被*.json/*.log忽略而未入库）待收尾补正，不重开archived终态、不作延期豁免。[核查报告](attachments/799/post-merge-audit.md)。未改代码/合入/重跑主检出测试。

- 2026-10-17 PLAN-802 review R2：F802-R1-01 partial仍开放；F802-R2-01（P2，V06验收driver错误clamp/Reader失败可exit0）及F802-R2-02（P2，新增Rust格式红）为合同内待修，不作延期豁免。独立consumer7/7、定向27/27绿；见 [R2报告与反控](attachments/802/review-r2.md)。executing1/8、T02..06重开；第二轮non-pass，原树work需诊断/负控/全不变量闭合表再送审，merge门与收尾pending。

- 2026-10-17 PLAN-799交付后续查：a9a1e3943补正经独立git对象核对，F799-CLOSEOUT-01/02 closed（唯一archive终态、基线/driver等已持久入库，25/25及冻结SD hash一致）；新增F799-CLOSEOUT-03 P3仅为归档后7个Markdown相对链接缺../，另R3说明引用无输出format日志与check-6后缀小错，不推翻代码验收或重开终态。[续查报告](attachments/799/post-merge-recheck.md)。未运行主检出测试或修改实现。

- 2026-10-17 PLAN-802 review R3：F802-R2-02格式问题CLOSED，旧错误clamp/缺Reader负控已正确拒绝；F802-R1-01/R2-01完整时序证据仍partial。F802-R3-01（P2，修复oracle放宽≤2s门限，独立2.5s延迟+多拍捕获仍PASS）为合同内待修，不作延期豁免。见 [R3报告/计时反例](attachments/802/review-r3.md)。consumer7/7、定向27/27、fmt绿；executing4/8、T05/06重开，原树work继续；merge-owned门与收尾pending。

- 2026-10-17 PLAN-802 review R4：F802-R3-01仍OPEN（P2，同一≤2s验收缺口）：新零查询耗时2.5s负控已拒，但Reader与press各0.25s时，实际2.2s迟到/2.5s首见仍全部PASS。测量不确定区间跨阈值不得直接认证。见 [R4反例/报告](attachments/802/review-r4.md)。原提交/依赖未变，复用R3定向与格式证据；executing4/8，T05/06重开；合同内待修不作延期豁免，merge-owned门和收尾pending。

### Plan 804 final review R1（2026-10-17，needs_fix）

受审 `315ed5b5f325f8de12f7970981739cdb28ffdbd7`，plan revision 1；[独立报告/证据/AC/SD](attachments/804/review-r1/review.md)。F804-R1-01（P2）无父窗oracle在窗口销毁后读owner=0可误通过，且真save取消未验；独立Win32 parented反控证明旧oracle仍通过。F804-R1-02（P2）五次真DoDragDrop只直接消费DONE队列，没有实际on_dnd_finished送达发起App证据。F804-R1-03（P2）792复制整个auto-lang源码，host_adapters/装配等构建输入实际变化，不能以facade签名不变跳过V06 fresh/locked/重定位/保护控制重放。F804-R1-04（P3）新增fmt/warnings及native_dnd专用STA/受理即返旧说明未纠正。均为合同内开放项，登记不批准延期；未发现这些迁移路径的功能回退不等于必验已闭合。no-ui7/7、provider6、真dialog4/4、dialog-only1/1、真dnd五会话1/1、既有组件18/18、兄弟23/23、adapter8/8、事件目标helper1/1与双check过；owner误通过/实际事件链/792来源边界仍须修复补验。Plan回executing 2/8，T03..06重开，T01/02保留。merge-owned裸t/tv、合流/777/受影响consumer、规范/ledger/归档/guard pending；未修改实施/合入。

- 2026-10-17 PLAN-802 review R5 PASS：F802-R1-01/R2-01/R3-01已闭合，R2-02格式保持CLOSED。原R4输入独立重放有效对照通过、2.2s+查询耗时拒绝，六态自检通过；实机Reader1.713s/端点1.797s均在2s内。见 [R5报告/冻结SD](attachments/802/review-r5.md)。无新增合同内延期债；P802-D1预存局部槽债维持。reviewed7/8，merge-owned冻结t/tv与规范/ledger/归档/guard仍pending，尚未合入。

### Plan 804 final review R2（2026-10-17，needs_fix）

受审 `12e8936281620f660883a30e90beaa846e61af0e`，revision1；[报告/旧例闭合/反控/SD](attachments/804/review-r2/review.md)。R1-F01真owner/双取消与R1-F03交付重放CLOSED：独立dialog4/4、dialog-only1/1双腿、792正式driver25/25（fresh200s/重定位locked215s，producer clean@本树HEAD、根锁/source digest绑定）。R1-F02/F04完整约束仍有缺口：F804-R2-01 P2手工调用锚定/队列/目标/注入，绕过实际宿主dispatch/订阅/事件消费；F804-R2-02 P2修复回归，新增App测试exit0后左键仍按下，250ms后仍未释放，独立子进程反控已复现并恢复输入；F804-R2-03 P3新增renderer测试三组warning未清。no-ui7/7、定向56/56、双check0；五会话首次红、清理测试自身残留后同代码4.31s绿，不能把残留统一归用户按键。Plan回executing4/8，保留T01..04、重开T05/06；第二次final non-pass，下轮交接须先有生产消息入口/驱动join与键态收尾/changed-line warning审计的诊断与覆盖调整表。均为合同内开放项，不批准延期；merge-owned冻结t/tv与合流/777/规范/ledger/归档/guard pending，未改实施/合入。

### Plan 804 R3 readiness与定向复审（2026-10-17，needs_fix）

受审 `21d5f9c018cf64b1c6e7439075819871db7df17a`，revision1；[报告/旧例闭合/反控/SD](attachments/804/review-r3/review.md)。两轮失败诊断表已核，真实宿主方向修正、R2新增warning已清；五会话当前提交1/1（9.75s），退出立即/+250ms left/right/ESC均松开。仍有F804-R3-01 P2：work承认最终形态没有当前完整实机通过，不能用早期18.35s覆盖后改触发/收尾；正常全链本轮因预存Return按下未启动，不记成代码失败。F804-R3-02 P2新回归：新Child在窗口未出现/前台失败/finish断言等出口无回收守卫；受控初始化停滞两次复现测试25s超时exit101后宿主仍活，复审只清理本次跟踪的宿主且不发输入。均为合同内未解项，不批准延期；原树先修child全出口终止/wait并补成功/失败/退出输入反控。Plan回executing4/8，T05/06重开，T01..04保留；前两轮失败计数不重置，本轮止于readiness/定向核查。未改实施或合入；merge-owned整档/合流/规范/ledger/归档/guard pending。

### Plan 804 final review R4（2026-10-18，pass）

受审`1ca36a674e9199985f8bc804d1ac0f61d1bcaa97`，revision1；[独立报告/AC/闭合/SD](attachments/804/review-r4/review.md)。R3-01 CLOSED：当前重新编译、真实生产宿主链独立test exit0/5.15s，started=true、finish=copy且生产CALL_HANDLER达InitiatorApp、干扰方无marker；R3-02 CLOSED：原始外部初始化停滞反例exit101+25s诊断后宿主零遗留，NO_DRAG实际started=true但finish缺失的交付失败同样exit101后零遗留，两个反控均由测试ChildGuard自行kill+wait、外层回收数0。正常/交付失败退出立即/+250ms输入全清，R1/R2既有问题保持关闭，无新增finding。锁/config/manifest及生产/fixture/交付生成器和driver未变，逐路径核对后复用R2独立历史证据，不把历史bundle digest冒充当前整包。Plan reviewed7/8；最终合流冻结t/tv、共享并集/777/受影响consumer及实际producer清单、规范/ledger/归档/guard均merge-owned pending；未改实施/合入或跑整档。此前各轮开放状态为历史，当前合同内findings均已闭合。


### Plan 807（2026-10-18，独立 final review R1，needs_fix）

受审 `1f5e0514181d9c108809487fedd2f1ac27ca40cf`，[报告/AC/反例与修复要求](attachments/807/review-r1/REVIEW.md)。当前 **executing 3/10**，保留 T-02/03/04，重开 T-01/05/06/07；本登记不批准延期。
F807-R1-01（P2）全局默认槽空态假设使 703+807 同进程组合 13绿/1红；F807-R1-02（P2）新身份测试缺 feature 门控，no-feature 新增4处 E0433；F807-R1-03（P2）冻结的 a2r 四条 off panic 不实，旧/新 window-off 均无导出（E0425），需真实签名矩阵/收据对账，非本轮新运行回归；F807-R1-04（P3）触面fmt、新rustdoc私有链接警告及handoff引用/计数未净。
core65、consumer3、相关41、独立core反例5/VM-on3/off组合1、777 strict及自测15、792 driver25均通过（集合重叠）。新1GB谱结构3,033,703B≤12MiB/RSS16.5MiB已实际绑定；无资源未测延期。原树修完整finding集合并提交后复审；merge-owned裸t/tv/tu、必要资源影响面、Spec/ledger/归档/guard收尾仍pending，未修实施或合入。


### Plan 807（2026-10-18，独立 final review R2，needs_fix）

受审`1eb8434f50e104f593914701f30318b9af255a6e`；[R2报告/闭环/反例及下一轮诊断要求](attachments/807/review-r2/REVIEW.md)。当前 **executing 5/10**，保留T-01..05，重开T-06/07；不批准延期。
R1-02/03已闭；R1-01旧单线程15/15闭合，但F807-R2-01（P2）共享默认写者仍污染真实reader：完整703+807并行首跑13/2、另3新进程全exit101，703已有文档却返回“编辑器不存在”，继而poison registry锁；pair-only20/20不能代表完整隔离。R1-04卫生大部已闭，但F807-R2-02（P3）handoff摘要误拼且当前源包身份未正确重绑（新包7文件/229812B/6b7380e5…）。
core65/consumer3/顺序15/fmt/doc/777均绿，1GB结构3,033,703B/RSS16.5MiB本轮重验绑定；关门本模块4编译错误已消除（62旧族另列）。连续第二次final失败，原树修复前先提交根因/覆盖调整，保留实值oracle及完整并发反例；merge-owned整档/Spec/ledger/归档/guard仍pending，未修实施或合入。


### Plan 807（2026-10-19，独立 final review R3，全部关闭）

受审`4e3bde4d6f837821c15e668688bce4dd7c8e84a9`；[R3报告/AC/闭环与证据复用边界](attachments/807/review-r3/REVIEW.md)。**final pass / reviewed 8/10**；R1/R2 findings全部CLOSED，无新增阻塞。
R2-01默认槽写者已隔离进子进程，父进程真实reader无共享污染窗口；703+807在1/8/16线程各2次15过/2子体ignore，更宽组合56过/4显式ignore，实际两体各1/1及helper断言失败传播正反控通过。R2-02当前源包身份7文件/229812B/6b7380e5…已正确绑定，历史与当前证据已区分。唯一改动为测试编排，其余代码/依赖/配置/Spec指纹未变，资源/发行/VM等具体证据按报告有界复用。
T-08完成；merge-owned裸t/tv/tu、必要资源影响面、master共享片段/777、Spec/ledger/归档/wt-guard仍pending，未合入或交付。下方/上方旧轮OPEN记录仅为历史，当前以本轮关闭结论为准。


### PLAN-810（2026-10-19，独立 final review R1，needs_fix）

受审 `ccd024d7208caa14fb2f71d71b8d256d2ba74f82`，revision 1；[完整报告/AC/反例及修复要求](attachments/810/review-r1/REVIEW.md)。当前 **executing 4/11**；重开 T-02/06/07/08，保留单源迁出与接线成果；本登记不批准延期。

F810-R1-01（P2）成功投机快照残留：默认 store/pub style、公开 widget 门面在 1/8/64 项后仍持 1/8/64 槽，builtin widget 和 body 回退对照为 0；F810-R1-02（P2）777 strict 实红 stale_baseline（Cargo.toml），handoff 绿不成立；F810-R1-03（P2）style None/session/store 护栏测试空壳及 V03/V04/V05 工作期 oracle/矩阵缺口；F810-R1-04（P2）scene 两 push 重同步误用 stream 一次推进原语，prev.pos 旧 6/新 0；F810-R1-05（P2）SD 中 computed/完整迁出状态、inner wrapper、端口归属等冲突；F810-R1-06（P3）新文件 fmt 实红及新增 core_parser warning。

本轮 check/build、plan810 13、轻 consumer locked 7、806 18、408 20、051 25 通过（集合不宣称无重叠）；051 初次直接执行 cwd 错误导致语料找不到，按 Cargo 包 cwd 复跑全绿，未归为产品红。未跑整档或修实施，未合入/归档。原树完成全部修复与定向证据后提交复审；merge-owned 裸 t/tv/tu、必要触面、Spec/ledger/归档/guard 仍 pending。

### PLAN-810（2026-10-19，独立 final review R2，needs_fix）

受审 `9226c8af9365389342bbc63d9c91e9ff0b6fee42`，revision1；[R2报告/闭环/第二次失败诊断要求](attachments/810/review-r2/REVIEW.md)。**executing 5/11**，T-02及已有迁出接线通过；T-06/07/08未闭。R1-01/02/04/06 CLOSED，R1-03/05 PARTIAL；上方R1 OPEN为历史，不批准延期。

F810-R2-01（P2）同实例错误oracle仍未齐：fresh Parser成功不能证明失败scope；独立控制中合法handler后arg不可见，缺body错误后arg仍可见（on旗标已恢复false，旧源码同样先`?`后exit_scope，按原合同具名保留而非顺手修复）。新承认fragment EOF缺原基面隔离证明；本轮当前输入`view fn F(x: int) { if x {`在5秒截止未返回，子进程已终止/回收，不冒称旧提交或固定崩溃码。F810-R2-02（P2）792现存25/25属于旧源包，包内无raw_cursor_release/resync，旧/新hash不同，须在最终修复源码重验适用发行门。F810-R2-03（P2）parser-api仍同段声称完整Parser逃逸口“仍使用/已删除”，旧失败边界/基线总结未调和。

新测20/20、轻consumer locked7/7、80618、7784、40820、05125、inline_lambda9（含VM及四生成器）、Rust counter1、CSS7、strict777与self-test15/15、触面fmt2021均过；独立R1快照/prev原例已全部关闭。未修实施或合入/归档，未跑整档。原树work先完成报告的具名根因/覆盖调整表，再修完R2-01..03提交复审；merge-owned裸t/tv/tu及后续沉淀/guard仍pending。


### PLAN-810（2026-10-19，独立 final review R3，仅新增两处告警未闭）

受审 `e49af4d0d253db1ed1a406a2e168f515d98eda1e`，revision1；[R3报告/闭环与证据适用范围](attachments/810/review-r3/REVIEW.md)。**R2-01..03 CLOSED，R1剩余全闭；仅F810-R3-01（P3）OPEN**：新同实例双测737/763行`let mut bridge`产生unused_mut，AC-06要求新增warning清零。当前 **executing 7/11**，只重开T-06；原树移除两处多余mut并提交后定向复验，其余成果保留。

本轮22passed/1显式ignore、fmt2021通过；同实例状态/旧边界、新792生产源25/25适用性和SD单一事实已核实。七crate817个src文件仅cfg(test)排除的新测试文件不同，816个产品输入逐字节相同，发行证据限定普通fresh/locked构建复用；EOF直接测试子进程正常正控1测、零用例负控被拒、准确异常输入5秒截止后已终止/回收。产品源/锁/配置与R2未变，其余777/轻包/VM及四生成器证据有界复用。未修实施、未合入；merge-owned裸t/tv/tu及后续沉淀/guard仍pending。

**P810-R3-D01 / 非阻塞工具复用候选**：一次性`plan810_baseline_identity.py`的类型标注正则会抹掉`TokenKind::Dot =>`枚举项，不能无条件作为未来迁移的等价性validator。本轮未靠该宽松比较替代验收：独立完整函数边界+保留`::`枚举项的比较再次证实10函数同构，并实际检出10/10 guard/call/case变异，当前EOF基面证据已补强。后续复用该工具前应收紧正则并自带变异负控；并非延期当前未满足的行为要求，无当前UI运行代码变更请求。

### PLAN-810（2026-10-19，独立 final review R4，pass）

受审 `6b4963de3ffd99c7f68205fe7e9ffd675e812f14`，revision1；[R4报告](attachments/810/review-r4/REVIEW.md)。**F810-R3-01 CLOSED：两处unused_mut已去除，受影响同实例双测2/2、目标新增诊断0、格式通过。** 全部契约内findings已闭，无新增阻塞项；既有产品代码、锁/配置/输入及Spec提案不变，R3及更早证据按报告有界复用。状态 **reviewed 9/11**，T-10/11仍pending；merge须在最终冻结提交跑裸t/tv/tu并完成沉淀/ledger/归档/guard，尚未合入。P810-R3-D01仍为上条所述非阻塞工具复用候选，不将其伪称已修复，也不以记债替代当前验收。

### PLAN-812 merge 环境风险候选（2026-10-19）

- **P812-D1 / low / 测试基础设施**：fixture 子 Cargo 未隔离父 `CARGO_TARGET_DIR`，但产物按各自 `target/release` 查找；本次缓存复用环境导致 FFI oracle 已编译而找不到文件、构建锁争用和超时。属于非标准构建环境兼容性候选，不修改本次产品修复；标准目录、清除本次无效 `.parity_cache_ok`、预热 AC worker 后相关定向复验通过。后续宜隔离子构建目标目录并校验 marker 对应产物。证据：docs/plans/attachments/812/verification.md；首轮 2 FAIL/13 TIMEOUT 的 raw log 保存在 recovery 收据目录。
- **P812-D2 / resolved / Windows 审计测试 ABI**：PLAN-813 R9 的 `cargo t`、`cargo tb` 与两种隔离 feature 配置均复现 P765 子进程退出异常。入口标记确认 IAT 追踪成功补丁 2 个槽并进入 `traced_exit_process`；根因是 `RtlCaptureStackBackTrace` FFI 漏掉第 4 个可选 `BackTraceHash` 指针，x64 调用属于未定义行为。PLAN-813 Phase 2 补齐四参数签名、匹配 `u16` 返回类型，并在两处调用传 `NULL`；`test-book` 与日常 `ui-iced,test-cases` 配置隔离回归各 1/1 通过，`cargo check -p auto-lang` 通过。完整 `cargo t` / `cargo tv` / `cargo tb` 尚待 R10 复审通过后在最终冻结提交重跑，不以定向通过代替 merge gate。详见 PLAN-813 §9 T-10 与 `attachments/813/p765-ffi-fix-r13.log.txt`。

### PLAN-813 merge gate 候选（2026-10-19）

- **P813-D1 / resolved / Rust 书示例与对拍（PLAN-819 Phase 1）**：PLAN-813 首轮 `cargo tb` 的 `book_ch02_05` 与 `book_ch03_08` 曾因 Auto 源误用 `=>` 而失败。用户明确要求将修复并入 PLAN-819 新 phase，不另立计划；PLAN-819:r5 已修复并合入 Book master `d05218b`。在 PLAN-813 R9 最终组合、`AUTO_BOOK_LISTINGS` 指向隔离 Book worktree 的 `cargo tb` 中，两例分别通过。R9 完整档曾被 P812-D2 的 P765 IAT 测试阻断；该 ABI finding 已由 PLAN-813 Phase 2 修复，这不改变 P813-D1 两个原始失败已关闭的结果。证据：PLAN-813 §9 R9 门禁收据与 `attachments/813/cargo-tb-r9.log.txt`。

### PLAN-819 merge gate residual (2026-10-19)

- **P819-D1 / resolved / Rust 书 ch06 语法与金样对拍（由 PLAN-819:r5 交付关闭）**：PLAN-819 r2 `cargo tb` fail-fast 报 ch06 `book_ch06_01/02/03/04/05/06/08/09/10` 红；r4 干净树定向复现确认 05/06/08/09 为作者 Auto 源误用 `=>`（parser 要求 `->`），修正源后这些 golden 仍需同步当前生成输出（旧标准库导入、类型宽度及借用/分支形状变化）；01/02/03/04/10 为枚举 derive 新增 `Hash` 导致的 golden 漂移，11 输出将 `x.unwrap_or(0)` 改为 `x`。用户于 2026-10-19 授权将问题纳入 PLAN-819 Phase 2，不另立计划。Phase 2 已修复并通过 10 个 ch06 定向对拍，revision 4 最终复审 pass；主书仓 9 个未提交 golden WIP 保留，其中 ch06 六项与计划实际输出哈希一致。revision 5 冻结组合的 `cargo tb` 已通过（5312 passed / 1547 skipped / 1 slow）；Book 已在 `d05218b` fast-forward；PLAN-819 已归档至 `docs/plans/archive/819-rust-book-listing-syntax-fixes.md`，本项关闭。证据见归档计划 §9。
- **P819-D2 / resolved / Rust 书 ch08/ch09 对拍与 Auto 语法（由 PLAN-819:r5 交付关闭）**：revision 4 冻结组合 `cargo tb` exit 100（1150 passed / 4 failed / 1547 skipped，fail-fast），失败为 `book_ch08_01/02/04` 三个旧 golden（实际输出含当前 `a2r_std::value_len` 及新容器索引/克隆形状）和 `book_ch09_02`（作者 Auto 源及 EN/ZH 正文将模式分支写成 Rust `=>`，Auto 要求 `->`）。真实定向复现确认 ch09 源修正后还需把旧 `Option<i32>`/冗余导入 golden 同步为实际 `Option<i64>` 输出。主书仓 ch08 三份未提交 golden WIP 哈希均与隔离实产完全一致且原文件未触碰；门禁只在隔离 PLAN819 书树生成过副作用，已清理。按用户指示，不另立计划，直接纳入 PLAN-819 Phase 3；已提交 ch09 源/EN/ZH 修正与四份实产 golden，四个精确测试均 1/1 pass、无 SKIP，书树 clean。revision 5 独立最终复审 pass，冻结组合 `cargo tb` exit 0（5312 passed / 1547 skipped / 1 slow）；Book 已 fast-forward；PLAN-819 已归档，本项关闭。PLAN-813 R9 的两个早期 Rust listing 目标亦在最终组合通过；P812-D2 曾阻断 R9 门禁，现由 PLAN-813 Phase 2 修复，最终三项门禁待 R10 复审后重跑，见 PLAN-813 §9。证据与门禁日志见归档计划 §9。

### Plan 798 final review R3（2026-10-19，needs_fix）

受审 `b9682967fb177b065ea76e5240048e3321aef8ef`，plan r2；[报告/AC/V/SD/全部独立反例](attachments/798/review-r3/review.md)。D796/D788已满足，旧依赖阻断关闭。开放F798-R3-01..11：owner/越界类型/未知能力及import/Decoded版本信任门漏检；真实manifest profile/sem/签名/logical及当前能力未验、796 ref只分别自检未关联；位置漂移ABC命中丢trap span；根帧预算及始终0的槽高水位/平坦表达式前门预算；父runner对exit9、额外帧和错source_hash均误绿，65.189s响应突破60s会话；正式窗口扣掉父call内IPC，重建冻结worker后30样本编辑P95仍1084.5ms红；156KB wire/24581条目使verifier增量54,239,232bytes后才拒绝，32MiB受管守卫未落实；T08有限代际/native准入仅文本无模型；新增warning/README diff-check和既有语义corpus缺oracle兼容红；native helper仍走无限capture兼容API/事后预算。常规定向35+资源7+合同20+正式正负3通过不覆盖这些不变量，兼容15过1缺件红。全部合同内开放项，登记不批准延期或降格；源自前端的128MiB目标未达归因不替代32MiB硬预算。Plan executing1/10，保留T01最小vertical，重开T02..08；root整档/merge-owned收尾未执行，未改实施或合入。下一轮须不变量闭合与oracle覆盖调整，不只单例补丁。

### Plan 798 修复复审 R7（2026-10-20，needs_fix）

受审`36108624a432d50df65bda0725e66a205f56950b`，plan r2；[报告/旧8项闭合边界/全部反例](attachments/798/review-r7/review.md)。当前F798-R7-01..05：native开始尚未过期时仍不给link剩余截止（本次自身伪钟前耗59秒后helper完整执行12.15秒，非实测71秒）；bool关键字/命名实参冒号仍重置128层计数；可解码空sidecar仍恢复为无来源trap；82字节COFF声明raw data在u32::MAX仍获准；合法if/else双return被lower.unwired-block拒绝，独立native与expected均1、落空对照AV=1。前4项延续R6完整不变量；第5项为原支持面新发现，非本轮修复回归。错键/错型参数/原解码放大/警告与缺oracle行为已修；core20+指定probe57+正式协议4+兼容16+合同20均过，不证明完整矩阵。原预算未批准降格，contract-decision r4(c)不能代替修复；新基线30样本V11本轮pending，不拿旧提交性能授pass。Plan executing3/10，保留T01/03/06、重开T02/04/05/07/08；原树work修复提交。未改实施/规范/ledger或合入；merge-owned全档/沉淀/guard仍pending。R7源码/锁/raw须保留，旧附件缺失不能用work转述当独立证据。

### Plan 798 修复复审 R8（2026-10-20，needs_fix）

受审实际`f9d9821577eefd0ccfb74530b7d1077923ea9c33`，plan r2；[报告/旧5项闭合范围/全部源码与raw](attachments/798/review-r8/review.md)。当前F798-R8-01..03：前门全局操作计数误拒合法128/129/200个浅层命名实参（Checked HIR→真实MIR/ABC/AV均=1）；sidecar只覆盖Bin，MIN一元NegI32在空映射下仍恢复为无来源int-overflow@；新native监督器之前的首次worker构建仍Command.output无deadline/caps/收容，r4(c)旧预算降格文字也未实际撤销。三项分别延续前门、来源、全程有界不变量，不要求新支持面。旧在途linker反例现1013ms即Budget/已回收、双return两端=1、深链/二元空sidecar/COFF节窗口原例均已修。core20+指定probe62+正式协议4+兼容16+合同20均过，fmt/diff-check0；当前提交完整V11本轮pending。Plan executing3/10，保留T01/03/06；原树work修完三项提交，并保留复现资料。未改实施/规范/ledger或合入；merge-owned冻结门禁/沉淀/guard仍pending。

### Plan 798 修复复审 R9（2026-10-20，needs_fix）

受审`e00340842fdca15417c3195041ca909b1fcb8bb1`，plan r2；[报告/闭合范围/源码及原始输出](attachments/798/review-r9/review.md)。当前F798-R9-01/02（均P2，合同内必修）：闭括号时construction全局相加，64条独立`let vI=(1+1)`误拒为129层，同一Checked HIR→MIR→ABC→AV正确=2；新首次准备器不读stdout、stderr超帽不传播失败、仅kill父进程——2MiB stderr仍Ok、128KiB stdout堵塞误超时、1.5s截止返回后后代heartbeat继续15→19，review已清理本次辅助子树。原宽实参例、NegI32诚实来源/空映射拒绝、旧r4(c)降格文字已验证修复；R8-02关闭，T04恢复。core20+probe70+正式协议4+兼容16+contract20均通过，两package fmt/diff-check0；完整新基线V11未跑，不能用work旧摘要授pass。保留T01/03/04/06，T02/05/07/08待完成，executing4/10；原树work需补最大路径组合及双流/超帽/持管后代实际回收oracle与诊断。登记不授权延期/缩围；未改实施/发布规范/ledger/合入。最终pass后的merge-owned冻结门禁/沉淀/guard清理仍pending。

### Plan 798 修复复审 R10（2026-10-20，needs_fix）

受审`f24bd46a6f84286c30c90b156d9b4e7d72ad1358`，plan r2；[报告/精确程序/源码与raw](attachments/798/review-r10/review.md)。当前F798-R10-01 P2开放：不同兄弟实参分别有60层括号与70项加法链，前门把独立最大值相加为131层误拒；源码nesting62，直接Checked HIR→MIR→ABC→AV=1/143步，交换表达式=70/143步。两轴单独均通过；真正同路径60层调用+70项链仍正确拒绝。属于原最大构造路径不变量未闭，非新增规模/语法要求。原连续浅语句16/63/64/65/100均已通过；**R9-02关闭**：双流帽、排空、超时整树清理与非零退出/缺产物均独立通过（后代heartbeat15→15且OS进程不存在）。core20+probe72+正式协议4+兼容16+contract20=132定向测试通过，fmt/diff-check0；完整新基线V11未跑，不据work旧摘要授最终pass。保留T01/03/04/06，T02/05/08待修、T07完整验收pending，executing4/10；原树work补sibling路径关联及异路径/同路径/顺序/语句组合oracle与多轮诊断后提交再审。登记不授权延期/缩围；未改实施/发布规范/ledger/合入，merge-owned门禁和收尾pending。

### Plan 798 修复定向复审及r3 readiness R11（2026-10-20，needs_fix）

受审`5def3af48689487a212b518df276e737cb62d8bd`，当前plan r3；[报告/精确输入/HIR层数/源码与raw](attachments/798/review-r11/review.md)。F798-R11-01 P2：R10修复使同一个命名实参内部嵌套调用与外层左结合链不再组合，真实Checked HIR最长131层仍前门放行且Driver返回70；位置实参同131层却resource。原7组异路径误拒及5档连续浅语句已闭，不等于完整预算成立。F798-R11-02 P2为r3已列明未完成的V-14缺口：单函数完整module含未执行直接自调用、另一分支42；编码前is_unit=false且公开手工DecodedAbc授信后执行42/6步，decode后变true导致mir.unit-callee，实际Driver fresh同拒。非这两文件的新回归，r3要求未被r2 work93测覆盖。三个精确定向测试各1/1、fmt/diff-check0；因readiness未满足未跑完整最终门或整档。T01/03/04维持r3重开、T07/08待完成，重开T02/05，仅T06完成，executing1/10。原树work需补每sibling完整组合路径及kind/版本/缓存/多入口oracle；登记不授权延期/缩围。R9-02关闭记录保留；未改实施/发布canonical规范/ledger/合入，最终pass后merge门禁和收尾pending。

### Plan 798 修复复审及r4 readiness R12（2026-10-20，needs_fix）

受审`bf7e44f8ef18d9f6b9c03467986f5b91cadc58c3`，plan r4；[报告/反例/命令/当前资源数据与raw](attachments/798/review-r12/review.md)。开放四项P2：F798-R12-01真实Checked HIR仅71层的尾操作数深调用被前门估成192层误拒（直接管线=70/262步）；R12-02 raw unit仍获executable凭证并直接执行（零参=7/2步、带参=42/1步，未走闭包装配/完整entry门）；R12-03新增kind位而wire/schema/producer/sem/key未隔离旧语义，旧无kind单元raw误作module且真实store hit1/miss0/emitted0成功7；R12-04冻结273575bytes当前release请求值正确2665，但private-bytes空载761856/峰值211918848/增量211156992（约201.4MiB）>128MiB，r4明确历史前端归因/债务不是豁免。资源若只读ac-core不可行按T01给owner阻断及有界修订回new，不扩大上限/扣前端/抢写依赖。R11原131层漏准入和module42往返具体例已验证修复；四个精确定向测试各1/1、fmt/diff-check0，不证明完整K14/资源。仅T06完成，executing1/10；未跑完整最终门或整档，未改实施/发布canonical规范/ledger/合入。登记不授权延期/缩围；最终pass后merge门禁/归档/guard仍pending。

## D-815-L：派生账本无法按store schema加载（2026-10-20）

PLAN-815 T-14收尾发现：v56备份已有1060条历史item与六section不满足store schema，v57四条815投影亦不完整。JSON/ID校验不等于store成功。原件/备份保留；修后815脚本在schema前检拒写。记录恢复责任在PLAN-815 r3/M815-L（T-15 work→T-16独立审查→T-17受管恢复及815 upsert→关闭T-14），不新增编号、不回滚已合入A代码；R4仅未变代码阶段pass保持。审计与原件SHA、恢复方案见`docs/plans/attachments/815/t14-closeout/`。未完成前不宣称完整阶段发布，不归档不清树。

## D-815-L1：恢复工具失败路径尚未通过审查（2026-10-20）

T-16/L1 needs_fix，feacf79e8：六项F-815-L1-01..06开放，涉及CLI假成功、并发写入/回滚丢失外部内容、原值/ID转换与删除保护、schema负控、双checkpoint/version及命令冻结SHA。均为r3合同内阻断，不能以既有账本缺陷或记录为债务豁免。原候选可被真实store加载/往返的正控不等于安全发布。T-15重开，T-17与T-14继续pending；原树修复并新SHA复审，生产账本未改。反例及完整证据：docs/plans/attachments/815/review-l1/review.md。

## D-815-L2：恢复复审剩余失败不变量（2026-10-20）

T-16/L2 needs_fix @1082bde52：L1-01/04/06已独立闭合，双checkpoint57→58→59/1098项真实往返通过；L1-02部分写失败留下本运行257字节残留、L1-03存在性/legacy删除/section声明保护仍开；L1-05代码闭但当前收据旧版本策略残留P3；新增L2-01最终SHA已不符仍成功退出。T-15重开，production v57原件未动；这些是r3合同内阻断，不能以debt豁免。原树按两轮未闭诊断修复后新SHA复审；证据 docs/plans/attachments/815/review-l2/review.md。

### Plan 798 修复复审及r5 readiness R13（2026-10-20，needs_fix）

受审`06114f4316468030f1b160bb028046b9e5beab71`，plan r5；[报告/原反例闭合/新prefix输入/双线raw与身份](attachments/798/review-r13/review.md)。R12四项在当前范围关闭：71层尾表达式合法、unit不可执行、wire2隔离旧1、内存按用户批准r5方案C双线门（A224/B128）本轮release六场景×1实测A201.6MiB/B3.6MiB且四态门控通过；历史r4单线失败不改写。新F798-R13-01 P2：前缀unary在callee标识符operand时被消费，随后遇'('撤回名字把prefix一起丢掉；20个-/!加110层调用真实HIR131/132仍放行并返回1，同语义仅加括号则正确resource。116/24层合法控制通过。53项不同定向测试绿、fmt/diff-check0，不覆盖此新组合或完整最终验收。T03/04/06/11保留，T02重开，T01/05/07/08完整K14/正式30样本readiness原已pending，executing4/11。原树work补prefix绑定整个调用的状态与-/!/分组/普通operand区别性oracle后提交再审；未修实施/发布canonical规范/ledger/合入，最终pass后merge门禁和收尾pending。登记不授权延期/缩围。

## D-815-L3：恢复审查缺口已闭，实际恢复待T-17（2026-10-20）

T-16/L3阶段pass @0a65ee2a7：D-815-L1/L2涉及的CLI/schema/并发/部分写/前像/终门/收据finding均独立关闭，无新增。真实CLI57→58→59/1098项往返、A/B六种写失败与持续存储失败的准确残留/完整备份已验证。获准身份与映射边界见 docs/plans/attachments/815/review-l3/review.md。该结论只清偿审查缺口，**D-815-L的生产账本恢复尚未完成**：live仍v57原件未动，T-17真实恢复/upsert/sidecar与版本/读回收据及T-14终验仍pending；不得以review pass宣称阶段发布完成。

### Plan 798 修复重放及 readiness R14（2026-10-20，needs_fix）

受审 `c8c598f0aa67f79d8b083346b5c552a655353d1d`，plan r5；[报告/冻结身份/反例/正式门/raw审计](attachments/798/review-r14/review.md)。R13-01 已独立关闭（131/132层门前拒绝、116/24合法控制执行），新增 self-call 正式 runner 末步 hit1/emitted0/execute1/value42，正确性4/4。正式30样本门一次运行 edit P95=1195.8ms/sig540.3ms、exit101；共享CPU启动62%/期间43%且有并行构建，未重跑A/B，不断言无码回归，不反复取绿。新 F798-R14-01 P2 为合同内验收证据缺口：提交两份180行raw无双线内存字段，旧summary不能对应r5；pass raw重算edit P95=897.3352ms（仍过，摘要888.8ms不符）。需找回同轮真实BenchSummary/退出码/raw哈希和提交身份并更正摘要，无法恢复才受控重测；不得手填或混轮。T05重开、T07/08仍开放，保留T01/02/03/04/06/11，executing6/11；登记不构成豁免。未修改实施或canonical规范/ledger、合入或清树，最终pass后的merge门禁与收尾仍pending。


### Plan 798 独立最终验收 R15（2026-10-20，needs_fix）

受审 `79b31f5dcb99b2b95e1c79a5ae58299c0139f8f6`，r5；[完整报告/AC-V-K14-SD/原始反例与输入](attachments/798/review-r15/review.md)。R14-01 CLOSED：同轮180raw/summary/hash齐全，edit P95 414.7482ms、A201.3MiB/B4.2MiB、正式30样本保存日志948.9ms PASS；此前关闭原例保留。新增五项P2合同内遗漏：F798-R15-01 A08/A09缓存命中不对当前grants复核，caps=[]仍Success7+MarkA；02 单元信封接完整module载荷，可信producer-kind冲突仍执行；03 Driver空可解码sidecar被当bound，A08/A09命中trap span=None（正常重推导正控23..28）；04 manifest required边0且生产无lease，只有manifest lease移除scratch项目根后GC删除3块，后续恢复unit missing；05 正式runner locate_worker构建准备器stdout不排空/无Job，原函数提取体300ms加速反控超时后自建后代仍STILL_ACTIVE（已定点清理）。新增P3 F06 core/src/abc.rs:1063 unused import（实验验收实际warning，非根既有566条）。实验101/正式正确性4/共享probe兼容16通过不覆盖新失败；原树work同批修复并补入口/状态闭合矩阵再提交送审。T01/03/04/05/07/08重开，保留T02/06/11，executing3/11；登记不授权延期/缩面，不要求825/826未来优化。未改实施或canonical Spec/live ledger、未跑根整档/合入；最终pass后的merge-owned冻结门禁/沉淀/归档/guard仍pending。


### Plan 798 r7 最终复审 R19收口（2026-10-20）

R15六项、R16多单元lease及R18位置修订manifest/sidecar GC不变量已关闭；当前83086e76f，cache20/resources17/formal7、同轮180计量/双线内存及原独立反例均通过。R17 warm-only时延阻断按用户r7交付裁定关闭（历史失败保留），完整函数增量归优先828；不能把它写成旧失败测试已改绿或新hot架构已实现。新正确性组合反例、修复与覆盖见[诊断](attachments/798/review-r18/diagnosis.md)，最终逐AC/V/K14/SD见[R19](attachments/798/review-r19/review.md)。旧“needs_fix”段落是历史，不代表当前仍开放；merge-owned整档与沉淀/归档/清理仍pending，未借债务登记豁免验收。

## D-815-T04-R1：生成主体提前定向复审六项开放（2026-10-21）

受审 90aed7fc7、r3；[报告/反例/冻结输入](attachments/815/review-t04-r1/review.md)。F-815-T04-R1-01..06：P1 发行包漏 auto-project-model/auto-toolchain-core 与 compiler 单测缺 tempfile；P2 旧公开路径断裂、资产迁移未同步脚本/锚/围栏/viewer lock、plan734 金样格式化新红；P3 根 lib 格式。真实交付生成后 metadata 即失败，诊断副本逐补两来源复绿；旧路径消费失败/新路径正控过；Man seam+811 5/5、777 strict与独立窄工具闭包/4进程通过不覆盖上述失败。登记为合同内未完成项，不授权延期/缩面或恢复重复资产。T-04 重开，executing9/17；原树一次修齐、提交后再审；T-05 等 M814-B 的门保留，历史 A/L 发布保留；未执行整档、改实施或 canonical/live ledger、合入、归档、清树。

### D-815-T04-R1 的 R2 关闭更新（2026-10-21）

受审 dbd295f05/r3；[R2 报告](attachments/815/review-t04-r2/review.md)。R1-01..05 已独立关闭：实际 source 闭包/缺两项负控、compiler 测试依赖、旧公开路径、资产消费和 plan734 金样均通过；本轮51条定向Rust与17布局通过，792 work 冷构建证据经内容身份核准复用。唯一 OPEN 为 R1-06(P3)：原空行已清，但新增根转发行 lib.rs:3479 仍使 rustfmt --check exit1。仅修格式并提交可再次定向核验，其他输入不变无需重跑五项/792冷构建。旧六项全开段落仅历史；本轮无新增功能 finding、不授权延期卫生验收；T-04保持未完成，executing9/17，未整档/合入/归档/清树或写canonical/live ledger。

## D-829-R1：AutoGraphics 原型独立最终复审未通过（2026-10-21）

PLAN-829 r1 @ `f7ea95f3b71459914cc081d70dd62123c1303a6d`，final `needs_fix`；[完整报告/逐AC/SD/反例及raw](attachments/829/review-r1/review.md)。F829-R1-01..11开放：P1为LIVE跳跃键未接、Iced最终合成不画仍PASS；P2涉及按重绘计时、Squash原点瞄准/缺detector及朝向动画、缓存旧key跨代际绑定/64轮释放后allocator live3→67、生命周期20目标故意泄漏仍报恢复且after采样实际在负载前、source/像素oracle缺口、metrics及证据指纹、r1禁复制patch与实际vendor冲突、3D未接共用scene/身份/delta。P3为4条测试warning/格式及提案事实矛盾。独立74测试与6真实probe通过不覆盖这些反例；30hash匹配。均为合同内未完成项，登记不授权延期/缩围/批准vendor；原树work修复并提交后复审。T01/02/04..09重开，仅T03保留，executing1/11，T10/11待完成；未修实施/跑根整档/发布canonical或live ledger/合入/归档/清树，最终pass后的merge-owned门禁及迁移交接仍pending。

### Plan 814 B 最终复审 R9（2026-10-21，needs_fix）

受审6063b7a94、r3；[报告/反例/冻结SD/Spec/输入身份](attachments/814/review-r9/review.md)。R8三项原例独立关闭，新F814-R9-01 P2 比较位强制as_str导致bool/int/反向比较组件E0277；02 P2 旧ui::style::IcedStyle及iced_adapter公开路径丢失；03 P2 新runtime声明的headless形态check失败（Iced适配器/桌面引用未按feature守门，不能只补首错）；04 P3 rust生成器新增格式失败。SDK隔离consumer5、新runtime5、API4、canonical1、provider43/runtime44、双端counter三状态、777与九档无丢ID通过不抵消失败；792旧实际收据24/24限定复用。T04/T05重开，T08/T09开放，T07复勾，executing8/15；原树work同批修齐、更新SD与边界矩阵后提交复审。A发布及既闭R5/R6/R7按边界保留。本登记是合同内未完成项，不授权延期/缩面；最终pass之后merge冻结门/沉淀/交付仍pending，未改实施/canonical/liveledger、合入/归档/清树。

### D-815-T04-R1 的 R3 关闭更新（2026-10-21）

受审 d0b7e6ebd/r3；[R3报告](attachments/815/review-t04-r3/review.md)。唯一剩余R1-06格式不变量独立CLOSED，原01..05保持关闭，无新增finding；单文件/净交付格式/diff-check通过，其他输入与R2证据逐hash未变，按批准范围复用。旧needs_fix段落为历史；T-04提前定向pass、executing10/17，不等于完整B/T-09终审或交付完成，外部门/merge-owned冻结门仍pending，唯一树保留。


### Plan 814 B 最终复审 R10（2026-10-21，needs_fix）

受审236827f1c、r3；[报告/稳定反例/冻结SD与身份](attachments/814/review-r10/review.md)。R9-02/03/04关闭；R9-01仅已知形状旧例闭，未知形状/Value prop负数与浮点五组合仍编译失败。新增F814-R10-01 P2 替换浮层扫描遗失后继position覆盖，absolute relative/fixed两组合误移浮层；02 P2 777 strict因runtime清单log std变化基线过期实际exit2（非新增禁向边）；03 P3 scroll_state_reader遗留serde两导入新warning。四包/六形态、旧路径/比较正控、runtime consumer5/provider43/定向65及t/tu无丢ID通过不抵消失败；其他证据按未变边界复用。executing8/15，T04/T05/T08/T09开放，T07与A发布/既闭R5/R6/R7保留。原树work修齐、同步SD与覆盖后提交，再采777基线送审；登记不授权延期或缩面，最终pass后的merge冻结门/沉淀/交付仍pending，未改实施/canonical/live ledger、合入/归档/清树。


### Plan 814 B 最终复审 R11（2026-10-21，needs_fix）

受审49206c699、r3；[报告/稳定类型组合/冻结SD与身份](attachments/814/review-r11/review.md)。R10-01浮层八组合0差异、02真实777 strict绿、03serde新warning清偿均闭；R9-01原五例虽编译全绿，分组浮点及声明int/bool/float操作数/Value prop七组合仍E0277/E0308，类型不变量继续开放。新F814-R11-01 P3 数字扫描if条件多余括号新增compiler warning，不能与runtime减少相抵掩盖。四包/两feature/正控/65定向通过；其他SDK/provider/选择/双端/发行证据限定复用。T04复勾，executing9/15；T05/T08/T09仍开放，原树work修齐类型环境与透明分组覆盖及告警、同步SD再提交。登记不授权延期或削减支持；A发布与既闭R5/R6/R7保留，最终pass后merge冻结门及实际B交付仍pending，未改实施/canonical/liveledger、合入/归档/清树。


### Plan 814 B 最终复审 R12（2026-10-21，needs_fix）

受审1bbf98620、r3；[报告/36组真实编译与冻结证据](attachments/814/review-r12/review.md)。R11-01新增告警清偿CLOSED；R9-01原27组全绿，但字段自身分组仍误进truthy，声明float算式左位仍按尾token发射f64（右位正确f32），新增9组合1过8个E0308/E0277，原类型保持finding继续OPEN/P2。四包/fmt/777 strict绿，overlay八组合0差异；其余未变证据限定复用。T04保持；重开T05/T08/T09，executing9/15，原树work修齐比较节点/分组/已有表达式类型，不以登记授权延期或削减能力。A发布与既闭R5/R6/R7保持，最终pass后merge冻结门与B实际发布仍pending；未改实施/canonical/liveledger、未整档/合入/归档/清树。


### Plan 814 B 最终复审 R13（2026-10-21，needs_fix）

受审feae28e0f、r3；[报告/57组真实编译与冻结证据](attachments/814/review-r13/review.md)。R12八败与原40检查全绿；替换解析器仍有<=/>=后向消费漏等号回归（loop/prop/分组六例）、bool取反操作数类型丢失（三例），合计57编译48过9败，R9-01仍OPEN/P2，无新增独立finding。已知shape同语法正控均绿，既有类型组合能力不得削减。四包/fmt/777 strict/overlay绿，其他不变证据限定复用。发行Spec新增M816-A节已对账无冲突，后续B增补须保留当前章节。重开T05/T08/T09，executing9/15，原树work收齐比较符与已支持表达式类型传播；登记不授权延期。A发布与既闭项保持，最终pass后merge冻结门与B实际发布pending；未改实施/canonical/liveledger、未整档/合入/归档/清树。


### Plan 814 B 最终复审 R14（2026-10-21，needs_fix）

受审42a4ef792、r3；[报告/96编译/六符双向24组与冻结证据](attachments/814/review-r14/review.md)。R13九败全部关闭、原64检查全绿，独立六比较符×两方向×loop/prop24/24通过。R9-01仍OPEN/P2：比较子表达式本身的bool结果未传播，`p.dirty == (.limit > 3)`及反向/prop/取反/逻辑组合五例E0277；同语法已知shape正控绿，96编译91过5败。四包/fmt/777/overlay绿；未变证据限定复用，R13及更早闭合项不回滚。T04保持、重开T05/T08/T09，executing9/15，原树work修齐既有bool比较节点递归传播；登记不授权延期或削减能力。Spec与R13当前版本对账保持，未跟踪复审证据按用户及仓规保留。A发布保持、最终pass后merge冻结门与B实际发布pending；未改实施/canonical/liveledger，未整档/合入/归档/清树。


### Plan 814 B 最终复审 R15（2026-10-21，pass）

受审6f1cac8cb、r3；[报告/全部受验编译与探索诊断/冻结身份](attachments/814/review-r15/review.md)。R9-01 CLOSED，原R14五败全绿、原99检查全过、六符双向loop/prop24矩阵保持；新增比较子树递归正控通过，Plan受验编译112/112。既闭R11/R10及更早边界保持；四包/fmt/777/overlay绿，其余不变证据限定复用。T10完成，reviewed13/15；T11/T12的master并集复审、冻结裸t+tv+tu+tt及必要触面、实际B合入/受管沉淀发布/归档清理仍pending，未交付冒称。

**D814-R15-01（非阻断债务候选，独立于本Plan类型修复）**：探索性escaped-quote条件三个编译均E0765，known/unknown shape同败；AURA expr_to_string把已解码引号直接拼回字符串。extract.rs与A实际发布f6e07acee整文件blob相同c0f7ab6f1e076308fecce29d143a9ec700025a90，原件/输入/真实失败日志已冻结；未跑旧A完整二进制。归因属另一条未改的字面量再编码能力，本Plan分包保持/合法下形条件类型修复不包含修复全部既有编码缺陷，不能将失败正控当成类型不变量反例或声称该能力已绿。后续调查上游转义并同时核查下游扫描器转义感知，改码后受影响内容另行验证；不授权削减语言输入，也不将任何已约定未完成义务转为债务。原始总矩阵115编译112过3探索败如实保留。

## D-829-R4：原型修复后完整不变量仍未闭合（2026-10-21）

PLAN-829 r1 @ `077de3b6697c69053c24f4067bf73188ca90ab62`，final R4 `needs_fix`；[报告/输入/同源正反控/截图及冻结SD](attachments/829/review-r4/review.md)。F829-R4-01..05：P2 死亡后首个敌人误投影成玩家（canonical1372、retry图可见但门绿）、Space死后无法retry、刚性旋转90°同碰撞几何产生不同死亡结果、snapshot漏新rotation；P1 全透明最终Iced合成仍以draw计数验绿（独立标题正控/反控均exit0、反控计数1→19→22）。90测试/36hash及6正式probe绿不覆盖这些反例。R1-F05/F07/F11的原例关闭不等于完整不变量关闭，source内容金帧实际冻结了死后错误角色；R2/R3历史PASS/替代oracle决定不能使合同内缺口成为非阻断债务。当前重开T01/03/06..10，保留T02/04/05，executing3/11；原树修复并补类型删除/联合方向/输入状态/透明合成诊断后提交复审。登记不授权延期、削减验收或自动批准新oracle；既闭原例与R2接线/consumer修复保留。未改实施/canonical/live ledger、未跑根整档/合入/归档/清树，最终pass后的merge-owned冻结门禁及迁移放行仍pending。

## D-829-R6：源坐标、合成观察与纯提交交付仍未闭合（2026-10-21）

PLAN-829 r1 @ `b84c6d91e83a00d4101e6e42403820127516c061`，final R6 `needs_fix`；[完整报告/原Godot source方法/像素/交付反例及冻结输入](attachments/829/review-r6/review.md)。F829-R6-01 P2 原Main.gd/Mob.gd在Godot4.4.1四次真实生成y0，AGP y1，误把父路径y1作为实际传入局部坐标；02 P2 当前截图分析器仍接受25,600个3D越界padding像素和80px整体视图错位，透明原例则已判红；03 P1 必需golden_frames/manifest.json被*.json忽略未入HEAD，纯git archive交付的committed读取器compare=None，审查fixture补本地ignored文件才Some(0,0,true)。97测试与本地3D probe绿不覆盖源正确性和提交闭包。R4前四项/3563px局部诚实重冻独立关闭保留；当前Iced live90s截止无报告，不虚构环境或产品归因，修复后须正反控。均为既有合同内缺口，登记不授权延期或改oracle自证；保留T02/03/04，T01/05..10开放，executing3/11，原树work补E16三维度诊断、修复完整提交后复审。未改实施/canonical/liveledger、未根整档/合入/归档/清树，merge-owned冻结门与迁移放行仍pending。
## D-815-T05-R1：真实工具生命周期定向复审七项开放（2026-10-21）

Plan 815 r3 @ `31a25f5cf0e40c42617140768cd2488df7b55257`，T-05 phase needs_fix；[报告/原始帧/真实状态反例/冻结SD与身份](attachments/815/review-t05-r1/review.md)。F01..07：P1 为 owned 子孙在 Cancelled+最终结果后仍活/TCP可连、合法大 stdin 卡住控制循环、真实 Iced 取消及 EOF 后不退出；P2 为 worker 输出 fatal 降成 exit0、Rust 取消终态误报 Failed、777 新依赖后基线过期、独立消费者旧能力断言两红。51 定向通过、格式通过不覆盖这些反例；独立消费实为2/4，777 strict fail。首个未到达 run 的缺字段探针已纠正并保留，受控安装/cargo 仅作生命周期负控，不冒充真实 UI 成功。T-05 重开、executing10/17；原树修齐、补真实 Launched/交互/取消/EOF 正控及验收输入并提交复审。此登记是合同内未完成项，不授权延期、缩面或将源码边界注记当许可。A/L 发布及 T-04 历史已闭范围保持；未改实施/canonical/liveledger，未整档/合入/归档/清树，T-09 与 merge-owned 冻结门仍 pending。

## D-829-R8：合成门每视图位置/底边与当前source oracle收口（2026-10-21）

PLAN-829 r1 @ `814f9bf01aa14eadcd9e851bc4cce7ac8caa360b`，final R8 needs_fix；[完整报告/真实图像正反控/可复跑探针/冻结SD与输入](attachments/829/review-r8/review.md)。F829-R8-01 P2：正式analyzer拒原R6反例但仅3D下移80px、底边156800天空色像素越界及正确裁剪的仅3D错位均`position_ok/clip_ok/ok=true`，位置仅盯2D顶行、clip漏底部外围，R6-02完整不变量仍partial。F829-R8-02 P3：当前sample-manifest/result仍写生成y1、feasibility仍death1402，与真实源fixture/driver y0及当前trace death2703冲突；实现/trace修复保留。R6-03纯提交manifest交付闭合，独立git archive→离线build→双游戏headless exit0/bit-exact；Godot原脚本四次y0、R4前四原例、45定向测试通过；required清单实际19项，不沿用R7收据24计数。T02/03/04/06完成，executing4/11；原树work修齐完整门与oracle消费者事实、补E17诊断后提交复审。登记不授权延期/缩面/重冻腐坏画面；未改实施或canonical/live ledger、未根整档/合入/归档/清树，最终pass后merge冻结门与迁移放行pending。

### D-815-T05-R1 的 R2 部分关闭与相邻不变量更新（2026-10-21）

Plan815 r3 @54aadefad（修复5c4dc2773），phase needs_fix；[R2报告/真实反例/冻结SD与身份](attachments/815/review-t05-r2/review.md)。原F02/05/06/07独立CLOSED；F01 owned子树原例已闭，非owned持管道时join超时静默detach、自有reader跨终态仍活，剩余P2；F03原已呈现cancel闭但启动清零吞本次cancel/EOF，四例复现，P1继续开放；F04 EOF后exit1闭，但worker fatal输入仍开放不退出，P2继续开放。新R2-01 P1串行第二个VM请求RecreationAttempt/exit101；R2-02 P3新增launched未读告警+consumer格式红；R2-03 P2为R1已指出的真实Launched/交互quit成功验收缺口编号化，不能以T-06注记延后。777 strict0/3、独立consumer5/5/闭包及生成/兼容正控通过；首次scoped就绪失败与DirectChildOnly LEAK负控原样披露。当前六项均合同内未完成，不授权缩面/延期或转非阻断债务；原唯一树一次修齐并提交复审，T-05未勾、executing10/17，A/L与T-04历史保持。新runtime公开API实际影响补登记SD-07候选/metadata，无新AC或语义降级；未改实施/canonical/live ledger、未整档/合入/归档/清树，完整B/merge-owned门pending。

### D-815-T05-R1 的 R3 五项关闭与三项未闭（2026-10-22）

Plan815 r3 @64ca649ff，T-05 phase needs_fix；[R3报告/原例与新反例/SDK ABI真实来源/MCP State与冻结SD](attachments/815/review-t05-r3/review.md)。R2六项中R1-F03/04与R2-01/02/03独立CLOSED，R1-F01旧reader残活已闭但stop误标自然EOF导致收尾错误漏报继续OPEN/P2；新R3-01 P1为VM隔离只传entry丢父进程外部后端/模块映射，真实SDK ABI装载成功后子进程Undefined greeting，本地同源正控State/快照有预期标记；R3-02 P2为初始化期有效InputAck q被run_session快照吸收，两个有效案例均被忽略，已呈现q正控completed。87定向Rust/777strict0v3g/独立consumer5/闭包/格式通过不覆盖这些反例；初版双方nil及未拿到Ack的探针原件保留且不计缺陷，最终使用合法.Init调用/有效Ack重验。原树一次修齐当前三项并提交复审，T-05未勾、executing10/17；登记不批准缩面/延期，A/L与T-04及已闭范围保持。未改实施/canonical/live ledger，未整档/合入/归档/清树，完整B/T-09及merge-owned冻结收口门仍pending。

## D-829-R10：受影响复审的两轴/内容裁剪、真实resize与截图完成（2026-10-22）

PLAN-829 r1 @ `1fa149873a578dcff44537eb383ee7ef05be6dc8`，affected final R10 needs_fix；[报告/原例关闭/独立截图探针/两次真实窗口/冻结身份](attachments/829/review-r10/review.md)。R8-02 CLOSED，当前文档local y0/death2703对齐，旧例历史有日期。R8-01三原图关闭但不变量OPEN/P2：两视图×左右80px正确裁剪四例仍全绿，25600个实际角色RGB(86,2,10)或地面RGB224越界像素全绿；只观察y extent/clear及sky颜色仍漏。F829-R10-01 P2修复回归：真实resize3D被约束为313高，新门按320误拒（旧/当前真实图片新门红、814旧函数绿，synthetic正控共享错误假设）。F829-R10-02 P2新观察既有路径：两次clean-HEAD真实window case均正常结束exit1，initial截图未收便finalize；第一次也缺resized，第二次采到resize且误拒；phase未绑定CompositeShot完成/窗口id就绪，未插桩具体callback遗漏调度点，不编造环境/GPU原因。48定向/fmt/check--tests/repair diff过，非完整107/10矩阵；R8源高度/提交闭包保持关闭。T01..06完成、executing6/11，T07..10开放；原树work修齐后新SHA再审，登记不授权延期/缩面/重冻腐坏画面。未改实施/canonical/liveledger、未根整档/合入/归档/清树；最终pass后merge冻结门与迁移放行pending。

## D-828-B1：第一批 A07 恢复/真实依赖/新增关闭拥有者缺口（2026-10-22）

PLAN-828 r3，第一批 phase needs_fix；原批6f482efaf，实际同树d93a9e373（后批叠加，运行证据仅绑定实际HEAD），[完整报告/12个独立控制/冻结身份与GLM任务单](attachments/828/review-batch1-d93a9e373/review.md)。B1-C01 P1：错误owner/参数编号等verifier拒的HIR穿过不完整canonical恢复，resident/history复用坏对象；C02 P2：实际span未核；C03 P2：C01-03真实body-fact查询/失效缺项；C04 P2：合法混合intrinsic编辑工件的局部callee编号用冷表误解，实际依赖存成mark_a而非mark_b，恢复仅采纳2/3；C05 P2：新增cold_module深副本在close后仍被session拥有。永久定向与既有边界/事务/关闭控制绿，独立artifact10中5败、合法roundtrip2中1败；ABC结果/trace仍正确，不编造执行错误或内存定量。原闭合不变量按未变/已测范围保持，新owner回归不能由旧Weak门豁免。均为合同内未完成项，登记不授权延期、缩面或债务化放行；原树work一批修齐，executing0/11保持，后批/最终/merge-owned冻结门仍pending。未改实施/canonical/liveledger，未整档/合入/归档/清树。


### D-815 的 T-05 R4 / T-06 / T-08 定向复审（2026-10-22）

Plan815 r3 @02401f77c（T-05修复50a743b7f、T-06 347d09d28），phase needs_fix；[完整报告/十项关闭oracle/真实SDK后端与MCP状态/有效正反控及冻结SD](attachments/815/review-t05-r4/review.md)。R3外部模块、初始化q及Windows持管道错误分类原例关闭；R1-01非Windows阻塞read_until/截止后无界join仍OPEN/P2，R1-07独立consumer能力/不服务负控随本轮扩展过期重开/P2，R2-02新增两warning/冻结格式红重开/P3。新R4-01..07：P1串行VM沿用前一外部后端、新Jet构建子进程绕过owned设施取消/EOF不收口；P2缺后端DLL仍completed、三生成profile输出根不存在、主pac第二真源、exit7仍completed、Multi漏后续目标却回报全部。根定向74/74(1既有负控LEAK)+Man6/6不覆盖这些反例，独立consumer实际3/5。T-08只有索引/源路径缺真实指纹/SD正文，准备稿partial；期间新增9ca1130f9仅T-07测试/fixture及格式WIP，生产零diff，行为证据限原冻结、不授予后加提交pass。Plan保持executing10/17，原树一次修齐十项/补真实矩阵与规范后再审；A/L及T-04与未变关闭范围保留，不授权延期/缩面/转非阻断债务。未改实施/canonical/liveledger、未整档/合入/归档/清树；T-07/09与最终pass后merge冻结/实际发布收口pending。

## D-829-R12：完整背景补集裁剪与冻结live收据（2026-10-22）

PLAN-829 r1 @ `1ff4ee67e06197180d4ab691c2d5764bdb6c5a61`，affected final R12 needs_fix；[报告/完整区域矩阵/旧例闭合/窗口状态与指纹](attachments/829/review-r12/review.md)。R8/R10旧反例全拒、真实resize回归CLOSED，53定向/fmt/check--tests/diff-check通过。F829-R8-01仍OPEN/P2：控件下方/2D上方gap31360px、上侧外围2480px、下角3200px（各sky/model/ground）及顶padding39200个原图实际RGB(24,38,52)，10个腐坏输入仍全绿；另9个已观测区域反例正确拒。ctrl_bot..v2_top漏段、frac内部列和padding视图y范围留角区、纯顶padding误归signature-only控制带，不能以修好旧例宣称完整mask闭合。R10-02代码屏障/就绪单测已验证，完整新SHA live闭合partial：R11两报告实际1fa-dirty且相对目录链接缺；本轮独立debug/fresh release各90秒仅留initial三图无报告，已定点回收自建树、未继续透明负控，不猜阻塞根因/不假称通过。原源高度/文档/纯提交交付关闭保持；executing6/11，T01..06完成/T07..10开放。work补完整背景mask并更正、补绑定live证据后新SHA再审；登记不授权延期/缩面/重冻腐坏图。未改实施/canonical/liveledger、未根整档/合入/归档/清树，最终pass后merge冻结门与迁移放行pending。

## D-828-B1-R2：原例全绿后内容身份与依赖归属仍未闭合（2026-10-22）

PLAN-828 r3，phase R2 needs_fix，冻结14c929a5d（基面d93a9e373、同树clean）；[R2报告/可重放反例/修复任务单及冻结输入](attachments/828/review-b1-r2-14c929a5d/review.md)。原12反例/合法控制全部通过，真实verify、实际span、v2跨表重绑及cold_bundle关闭释放成果保持；C03真实query已建但精确失效仍OPEN。B1-R2-01 P1：内容canonical漏Place.local，合法x=3→y=3增量3/冷编1、旧HIR/code被复用，同根合法但不同写目标工件过verify后误采纳；属上轮漏测既有要求，不是本修复引入。B1-C03 P2残项：consumer名级可覆盖/删除reads使重读刷新旧凭据、B remint清掉历史A依赖，旧对误hit；需每产物依赖冻结归属。B1-R2-02 P2：新query_body_fact漏closed守卫，close后Some且重建依赖/计数0→1。b1 4/session18/contract22/t01r4/r1 86/close6+3/session组合6全绿不覆盖这些反例；新adjacent5中4败、semantic2中1败，初版entry错误前提已校正并保留raw。先修机制与oracle再一批修齐，executing0/11保持；登记不授权缩面/延期/债务化放行，原已闭项不回滚。未改实施/canonical/liveledger，未整档/合入/归档/清树，后批/最终及merge-owned冻结门pending。


### D-815 的 T-05 R5 / T-06 / T-08 定向复审（2026-10-22）

Plan815 r3 @10e4e1cc1（code8a08e84fe），phase needs_fix；[报告/四项关闭oracle/真实ABI与MCP/捕获及PM/旧API正反控/冻结SD](attachments/815/review-t05-r5/review.md)。旧十项七闭：consumer5/5、修复卫生、串行上下文、缺DLL错误、目录、多目标、协议失败原例；三项仍partial/open：R1-01 P2 Unix新poll/有界join代码已补但cfg测试未执行，R4-04 P2包管理器同wire pkg=npm却按磁盘选npm/pnpm，R4-05 P1新ADB capture不检查cancel/stop/deadline（14s无终态、EOF后仍活，私有非owned holder释放后又报completed）。新R5-01 P2严格失败逻辑改变旧公开非托管Jetbuild返回，Ark/VSCode同因需对账。94定向Rust通过不覆盖上述失败/未验平台；14冻结Rust格式通过，bin ab88ccb4与交接一致，原T-08身份/正文缺口闭而保证与实现仍冲突。计划executing10/17，原树修齐四项/补平台与状态字段旧新入口矩阵后再审；A/L与T-04及未变关闭保持，不授权削面/延期或自动改变旧合同。未改实施/canonical/liveledger、未整档/合入/归档/清树，T-07/09与最终pass后merge冻结/实际发布收口pending。

## D-829-R14：冻结动画时钟的截止失效与旧live绑定（2026-10-22）

PLAN-829 r1 @ `36f520c104ad99e2eaed2e22a5a3f0bb93195391`，affected final R14 needs_fix；[报告/同源Tick重放/当前真实正负控/冻结身份](attachments/829/review-r14/review.md)。F829-R8-01完整裁剪CLOSED，19/19反例拒；旧几何/真实resize保持闭合；当前36独立release正控0、透明负控1且三时刻齐全。新F829-R14-01 P2：phase4冻结GRAPHICS.tick，phase5 age取同tick致180截止永不可达，原函数1000 Tick仍phase5/无失败，active对照181超时、实际CompositeShot可到phase6；boot缺窗口id1000 Tick亦无界。新F829-R14-02 P3：R13/E21标1ff的report正文含仅36新增f_top等字段，旧SHA绑定不成立，需dated更正；本轮36正确收据已另采，不推断build.rs/复制根因（两toy Git探索均正确dirty，不列产品bug）。57定向/fmt/check--tests/diff-check过，replacement失败对应旧句实际已改不列finding；executing6/11，T01..06完成/T07..10开放。原树修齐deadline clock/readiness与绑定叙述、保留冻结帧/几何/source正反控后新SHA再审，登记不授权延期/缩面。未改实施/canonical/liveledger、未根整档/合入/归档/清树；最终pass后merge冻结门及迁移放行pending。

## D-829-R16：时钟修复已验，缺窗口ID失败终止与result绑定更正仍未闭（2026-10-22）

PLAN-829 r1 @ `ae40d6052cdb7716c7cabe9e3f7e9edb1fe92d74`，affected final R16 needs_fix；[报告/逐字原函数/原生失败与实际正负控](attachments/829/review-r16/review.md)。F829-R14-01原冻结计时CLOSED：三个截图等待均181Tick具名超时，冻结graphics保持120/合法延迟回调到6；新window-id等待302Tick到99。但该ID缺失终态写报告/verdict1后TaskNone，finished后600Tick仍零退出动作，已知ID sibling有close；扣留Resize事件的同状态原生副本实际超时后Surface::present/Parent device is lost panic、exit101，无正常返回（不称20秒挂死、不推断GPU根因），故R14-01/P2 PARTIAL/OPEN。R14-02/P3 E21已正确CORRECTION，但result.md:113–118仍认证1ff旧live，PARTIAL/OPEN。当前ae40原CLI独立release正控0、transparent负控1且三时刻全绿/全红，57定向/19外围反例及全部旧几何正反控、fmt/check过；首轮探针绑定/编译错误保留但不算产品证据，校正后重验。executing6/11，T01..06保持/T07..10开放；原树补正常错误退出和result dated更正，覆盖到实际run返回后提交受影响复审，不授权延期缩面。未改实施/canonical/liveledger、未根整档/合入/归档/清树；最终pass后merge-owned冻结AGP门/真实consumer及迁移放行仍pending。

## D-828-B1-R3：原三项闭合，can3仍漏一个语义绑定标记（2026-10-22）

PLAN-828 r3，phase R3 needs_fix（仅余1项P2），冻结599cc15af、基面14c929a5d、同树clean；[报告/独立mutation与GLM窄修复单](attachments/828/review-b1-r3-599cc15af/review.md)。R2 P1写目标结果错误、C03历史/重读依赖残项、关闭查询守卫独立7/7 CLOSED；原12控制、b1 9/session18/contract22/t01r4/r1 86/cache20/close6+3/session组合6全绿保持；新增取消候选/迟到依赖正控通过。B1-R3-01 P2：can3未编码现有CallBinding.moved语义字段，false→true使HIR PartialEq不等但canonical相同，真实verify接受、restore3/3采纳、resident标记偏离冷源；实际失败exit101保存。未声称新i32输出错误，不新增Str/.move支持要求；当前内容身份/恢复合同缺口不能债务化放行。原树窄修复并补永久断言、冻结复审，executing0/11保持；不撤销已闭机制/后批提交。未改实施/canonical/liveledger，未整档/合入/归档/清树；后批/最终及merge-owned门pending。

## D-828-B1-R4：第一批窄修复通过与历史finding关闭（2026-10-22）

PLAN-828 r3，phase R4 PASS，冻结a66d9d9e5、基面599cc15af，同树clean；[收据/原反例重放/输入与身份](attachments/828/review-b1-r4-a66d9d9e5/review.md)。B1-R3-01/P2 CLOSED：can4将moved纳入内容身份，原合法mutation不再被当同内容采纳（2/3、resident=false），overflow显式渲染与旧行键隔离保持。R3原2、R2原7、首轮原12控制全绿，b1 11/session18/contract22/t01r4/r1 86/cache20通过；前两轮原B1-C01..05/R2-01/02在已声明标量/query接缝范围闭合，无新增阻断。这里只关闭第一批已审缺陷，不冲销全Plan原F09/10/11/12/14等后续责任；executing0/11保持。下一角色review第二批T05+T06完整受影响面，后批/最终/merge-owned冻结门pending；无整份reviewed/merge许可，未改实施/canonical/liveledger，未整档/合入/归档/清树。

## D-829-R18：剩余R14两项独立关闭，PASS / reviewed（2026-10-22）

PLAN-829 r1 @ `ddbde3e62857e6bbfc8b780c6182ee1bb7d4ef74`，affected final R18 PASS；[报告/原函数与原生正常失败退出/当前真实正负控](attachments/829/review-r18/review.md)。F829-R14-01 CLOSED：missing-ID终态从TaskNone改iced::exit，单测/同源控制器有退出任务，原生扣留Resize反例具名超时→失败report/verdict1→native_loop_returned→exit1，非panic101/kill；已知ID正常close、冻结截图181Tick超时/合法延迟回调保持。R14-02 CLOSED：result与E21一致dated HISTORY/CORRECTED，旧1ff raw非commit-bound，真实36/ae40及当前ddb各自记录有效。58定向/格式/check通过；原CLI正控0三时刻全绿、透明负控重跑1三时刻全红；首轮click未观察到触发901Tick截止、后图缺失，保留raw且不作完整负控，外部原因未定。analyzer逐字未变13414字符、旧输入hash未漂移，19外围/旧几何与真实resize限定复用，无新增阻断或缩面。T01..10完成、reviewed10/11，T11仍pending；旧D-R14/R16为已关闭历史，既有非阻塞文案R5-03在沉淀时写清skipped-draw计数与透明内容门分工。未改实施/canonical/liveledger、未根整档或全AGP/合入/归档/清树；最终冻结AGP门/十probe/真实consumer、迁移写面交接放行与沉淀归档guard收尾尚未完成，reviewed不等于交付。


### D-815 的 T-05 R6 / T-06 / T-08 定向复审（2026-10-22）

Plan815 r3 @bb4f0a1ca（codec6fdaaaf1），phase needs_fix；[报告/当前两项/原例关闭/真实Unix与分类及环境对照/冻结SD](attachments/815/review-t05-r6/review.md)。R5四项三CLOSED：Unix独立冻结源码--locked --offline4/4、PM单源原例、旧公开Jet/Ark返回语义。R4-05取消/EOF原P1例已闭（290ms cancelled、holder释放前EOF0），剩余捕获超时/截断被Jet归false后completed/error=None继续OPEN降P2。新增R6-01 P2新PM矩阵在合法bun回退环境误判来源，exit101；真实工具无pkg/disk npm正确选bun，不能改产品正确规则让坏oracle过关。Windows98不同定向用例继承环境通过+Unix4/4不覆盖两失败输入；格式/指纹通过、tree clean。T-08旧缺口有进展但失败保证仍不符，T-07完整发行/资源/Linux覆盖及T-09后续；executing10/17，原树修齐两项后再审。A/L与T-04及未变关闭保留，不授权缩面/延期/自动接受坏oracle；未改实施/canonical/live ledger、未整档/合入/归档/清树，最终pass后merge冻结/真实发布pending。

## D-828-B2-R1：T-05/T-06第二批复审四项未闭（2026-10-22）

PLAN-828 r3，phase needs_fix，冻结plan-828-dev@a66d9d9e54e4db1de90edc078ed7d23d161e00d5、原批168b6b565/基面6f482efaf，同树clean；[报告与原反例](attachments/828/review-batch2-a66d9d9e5/review.md)、[同批修复单](attachments/828/review-batch2-a66d9d9e5/glm-next-round.md)。OPEN：B2-C01/P1同名异owner误绑定执行43；B2-C02/P1实际未闭合但ABC合法的import在MarkA后才Infra；B2-C03/P2真实编辑的code/maps配对重排后来源64..69误为33..33；B2-C04/P2六步程序连续16次Some(1)仍不进展。属于既定C02/V03/V04要求，登记不等于准许延期或完成。实际commit linkErr完整旧状态保持/good随后可提交、真实payload身份与副本反控、异构六排列值、旧链自递归互递归trace、关闭原6+3通过；第一批已闭不重开。下一责任work同树四项同批修复并永久回归，冻结后复审；r3/executing0/11，后批/整份最终/merge-owned冻结门pending，无merge许可。

D-828-B2-R1最终身份补记：测试期a66树clean；出收据后检测到并发session.rs新增Weak观测API与未跟踪T07测试，最终freeze明确FAIL（matches_baseline=false），HEAD/依赖未变。未修改/撤销该WIP；四项needs_fix只绑定已测冻结a66，不为当前WIP或T07授结论。见同目录concurrent-wip.diff、status、final-state与final-freeze；新冻结须处置/包含全部实际修改再复审。


### D-815 T-06～T-08提前定向R1（2026-10-22，与T-05同轮修复）

Plan815 r3 @bb4f0a1ca（codec6fdaaaf1），用户明确请求扩查，phase needs_fix；[完整报告/六项正反控与关闭oracle/待办及冻结SD](attachments/815/review-t06-t08-r1/review.md)。新T06-01/02(P2)：VM未消费有效非默认front声明、Ark run仅手工准备却completed。新T07-01/02/03(P2)：确定install7时dist成功测试仍PASS、大量正常stderr未排水导致验收阻塞、纯数据闭包门漏判实际UI文法/禁入lang-infra实现；04(P3)fixture格式与新告警未清。纯协议5/5只覆盖现有断言，缺四种服务端回执及深度负控；777现况strict唯一stale_baseline，792/完整fresh/locked/资源/字段矩阵承认未做，不能当新缺陷反复计数或提前勾选。T08指纹正确而真实运行/字段等保证仍冲突，partial；与T05 R6两项关联统一work修复，期间jet/pkg/proc_host并行WIP未获本轮pass。结论限原冻结/相关未变源与c95748c8实际bin，原R6/历史已闭范围保留；executing10/17。登记不授权缩面/延期/坏oracle通过，未改实施/canonical/live ledger、未整档/合入/归档/清树，最终完整review与merge冻结/发布仍pending。

## D-829-MERGE：PLAN-829 收口（delivered to autographics-dev；2026-10-22 用户裁定）

PLAN-829 r1 终收据 pass：R18 PASS 基线 `ddbde3e62857` 上 merge 门禁全绿（117/117+十探针 10/10+consumer 重定位 mismatches=[]，证据 attachments/829/merge-t11/gates.md）；**用户裁定不合 master**——代码落 `autographics-dev` 长期集成分支（merge `ab56c32ec`，AGP 子树与复审提交逐字节一致；830+ 沿用），master 侧仅知识文档（docs/specs/auto-graphics/ + ledger v65）。**遗留（非阻断，随 AG 路线后继计划）**：① `autographics-dev` 合回 master 的时机=814/815/816 系列（及后续）迁移全部完成后裁定（I2 迁移收据同时是裁定前提）；② Godot 角色级引擎画面对比 deferred（R2/R3 裁定，headless 导入限制，golden 以独立 Python 参考+常量+官方引擎轨迹语义为替代 oracle）；③ iced 窗口用例运行手册：同标题僵尸窗口会毒化 FindWindow，重跑前预检/taskkill 残留 graphics-probe/iced_spike 进程（T-11 门禁已内置预检）。计划已归档 docs/plans/archive/829-*。

## D-828-B2-R2：原三项关闭、来源残项与T07两项未闭（2026-10-22）

PLAN-828 r3，phase needs_fix，冻结cfa67eeceb4555e55b978354d3fd7ab508e80664，基面a66d9d9e5；[报告/实际原反例/三个残项控制](attachments/828/review-batch2-r2-cfa67eece/review.md)、[同批修复指示](attachments/828/review-batch2-r2-cfa67eece/glm-next-round.md)。B2-C01/P1、C02/P1、C04/P2本轮受测边界CLOSED；C03/P2原例绿但不同真实函数共享生产槽导致映射覆盖，仍OPEN。新增T07-R2-01/P2 manifest重复掩盖缺函数/未知格式仍matched；T07-R2-02/P2 manifest无required引用，独立soft根退役后实际GC删必需工件，warm0应3。独立projection失败1、T07失败3归2finding；其他原link8/execution4/permanent7目标/close9/core22/lifetime2过。T07内存Weak与计数盘点已测面通过不代表完整F09或存储GC收敛；两512/正式双线/workerIPC等最终门pending。末检发现并发T08 WIP，后跑cache-tier及组件重编不冒作精确cfa证据；未覆盖WIP，新冻结须纳入实际全部修改。登记不准延期或完成，下一责任work同树三项一批修齐；r3/executing0/11，未merge。


### D-815 T-05 R7 / T-06～T-08提前R2（2026-10-22）

冻结e3fdcdc76/code d039f2399 needs_fix：[完整报告与复放](attachments/815/review-t05-r7-t678-r2/review.md)。八历史finding四CLOSED（T05捕获失败/合法bun原例、T07闭包门/卫生），四PARTIAL（Rust front全链接线、Ark JSON5启动ID、dist引用oracle、lifecycle关闭有界），新增F-815-T05-R7-01(P2)新矩阵受legacy OnceLock缓存干扰——Windows/Linux pkg模块均7/8，单测合法bun通过不能外推模块通过。原取消/VM三目录真实呈现与777本分支strict0v/3g已验，不重复重开；当前五项均属合同内缺口，交work修齐，不能降成非阻断债务。完整T07发行/资源/字段/协议矩阵与T08/T09仍pending；Plan executing10/17，最终pass后merge-owned冻结门/实际发布待办。

## D-828-B2-R3：上轮三项关闭，新增manifest身份升级回归（2026-10-22）

PLAN-828 r3，phase needs_fix，冻结3090f2326f3595a69132c80bee3a2891c5f41b76/基面cfa67eece、直接修复基面8be89bf5d已含T08脚手架，入口结束clean/518输入一致；[报告与反例](attachments/828/review-batch2-r3-3090f2326/review.md)、[窄修复指示](attachments/828/review-batch2-r3-3090f2326/glm-next-round.md)。B2-C03/P2、T07-R2-01/P2、T07-R2-02/P2本轮原不变量及区分性GC/帧映射/格式集合控件CLOSED，前序已闭保持。新增OPEN T07-R3-01/P2：manifest required边改变artifact_id却沿用旧format1/bodyfp键；合法旧空边行阻断重开/partial冷自愈，完整旧ABC/sidecarwarm3后同内容编辑persist_error1，新缓存正控正常。迁移控件1pass4fail归一个修复回归，不吞Conflict/覆盖旧行/停持久化掩盖；下一work只修身份兼容，保留已闭机制，一次冻结复审。其他八永久目标/原控件/core/cache/组件全过；T08正式/双线内存/512/完整AC与SD/merge-owned门pending，r3/executing0/11，无merge许可；登记不是延期授权。


### D-815 T-05 R8 / T-06～T-08提前R3（2026-10-22）

冻结c050e718e/code e351cb2a needs_fix：[报告及复放](attachments/815/review-t05-r8-t678-r3/review.md)。前轮五项四CLOSED（Rust front全链、Ark生成ID、lifecycle关闭有界、PM缓存矩阵Win/Linux9/9），仅F-815-T07-R1-01(P2)继续PARTIAL：入口只引用存在CSS、完全不加载JS也通过成功产物oracle；旧缺文件/无引用负控已闭，不能把该残留降为非阻断债务。真实lifecycle3/3、777本分支0v/3g保持；完整T07发行/资源/字段/协议面及T08/T09/merge冻结门仍pending，Plan executing10/17。

## D-828-B2-R4：T07-R3-01原例关闭、不变量仍部分开放（2026-10-22）

PLAN-828 r3，phase needs_fix，冻结b846f45dc10abb580136ff97f0562db7c1f62e41/基面3090f2326，入口结束clean/519输入一致；[报告与有效正反控](attachments/828/review-batch2-r4-b846f45dc/review.md)、[下一窄修复单](attachments/828/review-batch2-r4-b846f45dc/glm-next-round.md)。旧format1→required format2迁移原五控制与永久mig6已过；T07-R3-01/P2完整不变量仍PARTIAL/OPEN，不新增ID：同format2下缺primary、合法位置变化、cold重建primary新ID，body逐字节相同而required目标不同，manifest仍占同format2/bodyfp键，Conflict阻断自愈；同缺块未移动源码正控成功。实际primary重建已证，错误repair键前提单列审核日志。下一work只修实际body+规范化refs的稳定身份，不再仅提高固定版本号；旧行不覆写/不吞Conflict/新根成功再退旧根。其余已闭及永久定向保持，r3/executing0/11，T08正式/双线/512/T09/整份最终/merge-owned门pending，无merge许可；登记不准延期或当完成。


### D-815 dist终项关闭（2026-10-22，受影响范围pass）

冻结c203d9642/test f8c01f76：[独立终核](attachments/815/review-t07-r1-final/review.md)。F-815-T07-R1-01/P2 CLOSED，五控valid/nested通过、缺文件/无引用/CSS-only拒绝，真实lifecycle3/3；前轮Rust front/Ark ID/close界限/PM缓存四项按未变输入继承，联合修复finding已全闭。本项pass不豁免完整T07发行/资源/字段/协议/Linux待办，不代表T08/T09或整Plan通过；Plan executing10/17，merge冻结门/真实发布仍pending。

## D-828-B2-R5：T07-R3-01完整身份不变量关闭（2026-10-22）

PLAN-828 r3，phase PASS，冻结cccb09b1f2b77e14cb410811eb4493247e2ed787/基面b846f45dc，入口结束clean/519输入一致；[R5报告与真实publisher/GC来源/原反例](attachments/828/review-batch2-r5-cccb09b1f/review.md)。T07-R3-01/P2 CLOSED：同规范化required集合既指纹入key又发布，原migration5＋缺块重建2全过；实际publisher3证顺序/重复幂等、目标/RefKind区分、缺目标保旧根；GC精确来源链1证body相同新root/旧row字节不覆盖、退soft根后warm3且trap func0/30..35同冷编。永久mig9与其他受影响定向面全绿，无新增阻断，前序已闭保持。这里只关闭已审finding，不冲销T07完整512/存储预算、F09双线/T08正式workerIPC与性能/T09/整份最终/merge-owned责任；r3/executing0/11、无merge许可。下一work按原Plan进入T08正式测量，见同目录next-step.md。


### D-815 T-07子批1定向通过（2026-10-22）

冻结f6fd0ce7c/code661c0573：[报告](attachments/815/review-t07-batch1-r1/review.md)。四服务端回执/帧122与123边界/real_tree Linux不可移植三条既有待办已独立核验：fixture7/7、原始帧两读入口正反控、Win proc_host9/9、Linux10/10+慢例1/1；无新增finding，旧关闭保持。仅子批1 pass；子批2发行(792/fresh/locked/失败恢复/消费)、资源许可/唯一源、完整字段兼容矩阵尚待work，777 master并集归T10。Plan executing10/17，完整T07/T08/T09与merge冻结发布均pending。

## D-828-T09：shim-metadata既有dead-code告警（2026-10-22登记）

PLAN-828 T-09 告警清理时发现：`crates/shim-metadata`（PLAN-596 面）bin 目标存在 4 个 dead-code 告警（`classify_all_third_party_mono`/`fingerprint`/`fingerprint_parts`/`SelfHandle`）与 98 处既有 rustfmt 漂移，均为 master 既有债、828 分支零触及（本批仅按 R3 复审点名修复 classify.rs:213 的 match 臂 `///` 文档注释告警）。归 shim owner 处置，不属 828 验收面。


### D-815 T-07子批2 R1：三个完整性/审计缺口（2026-10-22）

冻结503c9f67f/code e22fc7592 needs_fix：[独立报告/原始收据](attachments/815/review-t07-batch2-r1/review.md)。work两个实缺陷修复已核验，独立原792 Rust app25/25及Vue字段/删pac、真实lifecycle4/4通过。新增三P2：F-815-T07-B2-R1-01新tool发行/独立消费未被旧app driver覆盖；02资源审计误删实际runtime Inter/OFL并错述源资产随包路径；03完整逐profile字段/适用边界/生产oracle仍缺，Vue静态正例不替代。均属原T07验收范围，不可作为非阻断债务；旧closed与子批1pass保留。T07/T08未勾，Plan executing10/17，777 master并集/T09/merge冻结发布仍pending。


### D-828 第三批复审：五组原合同缺口（2026-10-22）

冻结8a18db450 needs_fix：B3-C01/P2合法A07拒绝恢复后的HIR root泄漏；B3-C02/P1正式judge未绑定当前revision/准确安装目标；B3-C03/P1实际执行副本未触发正式结构门；B3-C04/P2计时提前结束与必需observations/raw缺失；B3-C05/P2后继API/Spec生产路径文字及计数不实。均为T07/08/09原合同阻塞项，不是延期许可；已闭前两批保持。原512正控及30轮数值/预算绿不覆盖这些反例。[独立报告与一次性修复任务单](attachments/828/review-batch3-8a18db450/review.md)。额外性能扩样/专用漂亮报告可后继，原§5.5观测及成功失败raw仍required；最终与merge-owned门均pending。


### D815-T07-B3-R1 — 原字段矩阵P2未闭（2026-10-22）

PLAN-815 / AC02/04 / T07/T08 / reviewed9aee8659d：子批3定向复审needs_fix，原B2-R1-01新tool发行和B2-R1-02资源事实已CLOSED（本轮独立33/33、资源377文件全等）；仅原B2-R1-03 PARTIAL。field-profile-matrix.md将Rust窗口/标题、VM runtime.api、Vue default_classes误列为无生成/运行消费，dep_roots还漏Rust；真实包工具两组窗口/标题生成物与默认class开关对照证实字段生效。回work修矩阵事实/适用列/证据映射，不改变产品来迁就错误文档；合同内验收缺口不能降为非阻断债务。保留全部有效已闭证据，不重跑整档；T08最终身份/SD、T09整体与T10 merge门另待。详[报告与共享回放](attachments/815/review-t07-batch3-r1/review.md)。Plan executing10/17、未合入/归档/清树。


### D-828 第三批R2：原五项收敛为C03/C04两组残项（2026-10-22）

冻结f4d7a9da6 needs_fix：B3-C01/C02/C05原具体错误CLOSED；B3-C03/P1仍缺与真实AV消费绑定的身份/代际/内容证据（run内实际副本、缺main观测误绿；正式worker合法当前内容命中误红），B3-C04/P2仍在失败assert后才落盘且未补阶段wall/IO。是原合同残项与修复回归，不是新增可延期债。原六控制/两root、独立512和正式30轮数值/预算均过，不覆盖上述反例；前两批/F05b保持。[R2报告/两组关闭条件](attachments/828/review-batch3-r2-f4d7a9da6/review.md)。下一责任work同树一批修齐再冻结复审，T10及merge-owned门pending。


### D815-T07-B3-R2 — 原矩阵验收缺口 CLOSED（2026-10-22）

对D815-T07-B3-R1及原B2-R1-03的闭环：冻结afd1a66bf定向复审pass，Rust窗口/标题、VM api、Vue默认class与Rust dep根的实际消费分类已更正，主题/VSCode/sidecar载荷及余携带行映射重核可接受；两枚新增永久钉独立各1/1，原33/33发行/377文件及实际效果对照按未变源/依赖/配置复用。原三P2现均CLOSED，无新增finding；不是把合同缺口降级为债务。T08实际产物身份/SD定稿和T09整计划终审、后续merge门仍pending；不提前勾T08或标全计划reviewed。详[复审报告](attachments/815/review-t07-batch3-r2/review.md)。


### D815-T05-T08-closeout — 联合任务收口通过（2026-10-22）

冻结a67f114fd，T05～08整任务联合复审pass并四项勾选，Plan executing14/17；无新增finding，当期修复均已闭合。T08实际release身份与四组协议/资源probe通过，归档收据与此前快照同字节，旧独立证据未随scratch删除而丢失。原已披露shell_pack/plan734及全库诊断不冒称已清，T09按原合同作整体裁定；777 master并集/冻结整档/实际合入和Spec ledger归档等仍归T10/T11，尚未正式发布M815-B。详[联合报告](attachments/815/review-t05-t08-closeout-r1/review.md)。


### D815-T09-R1 — shell公开再生器合同内阻断（2026-10-22）

冻结a67f114fd，T09独立final review needs_fix：**F-815-T09-01/P2，AC01/04/05，T06/T07/T08重开，Plan executing11/17**。原P751-D2的shell freshness分项经新实证为真实产物问题：公开generate_shell_pack_lib_sources使用当前canonical组件却发仅auto-lang的Cargo，实际原样消费107个E0433；入库canonical库check0、同私有生成源只加两SDK直依赖check0；源/manifest调整仅私有诊断，未修实现。五件声明冻结可重放，无需写auto-os或建第二实现树。原app/dev canonical修复、33/33、377文件与生命周期通过保留；本次不把这些原例重开。plan734 exact fixture仍红，但归一排版相同且上游814提交2aa0529cae引入，仅非阻断卫生债，不能把其报绿或类推shell可忽略。修F01后刷新T08冻结身份并受影响复审；T10/T11收尾门仍pending。详[终审及正反控](attachments/815/review-t09-r1/review.md)。


### D-828 第三批R3：C03关闭，仅C04两处窄残项（2026-10-22）

冻结d5a4f3147 needs_fix：C03/P1已独立关闭，其他旧闭合保持；仅C04/P2剩ready前EOF/坏JSON由`?`提前Err无可保存report，以及store_write_bytes对HIR载荷重复加数（fresh四Ok实际903B、上报1155B，多252B）。原错值失败落盘与阶段wall已交付，不再重开。两处都是原收据/真实IO合同的残项，非延期许可；同树窄修、一批冻结后C04窄复审，通过才T10。[R3报告/两处关闭oracle](attachments/828/review-batch3-r3-d5a4f3147/review.md)。整份及merge-owned门pending。


### D815-T09-R2 — F01独立闭环，Plan reviewed（2026-10-22）

冻结ca9e89b44/code0f2858e35，T09 final pass：F-815-T09-01 CLOSED，无新增finding。五件同hash冻结输入真实生成的库/原生Cargo与入库逐字节等，未补依赖的消费check和locked均0，freshness原样1/1，入库check0；新release a73b117f…及四组消费4/4。T06～08复勾、T09完成，execution_done14/17→reviewed15/17；T10/T11仍pending、未合入/正式发布/归档清树。旧债归类更正：plan593不属于plan734，未沿用work的错误归类；plan593/merged_api独立分项继续留账，不能报作已清偿或全库全绿。详[最终报告及merge-owned待办](attachments/815/review-t09-r2/review.md)。


### D-828 C04窄复审：只剩早退丢已接受字节（2026-10-22）

冻结d16af9cb3 needs_fix：握手收据与成功路径903B原例已闭，C03/其他旧闭合保持；仅C04/P2接受计量失败出口未闭。后续HIR/sidecar put失败时，前面真实Ok的173/425B还在局部变量，随Err丢弃，上报0；首写失败0和manifest失败497正控保持。是前轮“相关失败出口不丢已发生计量”原条件残项，不是延期许可或新增功能。[单项窄复审报告/4出口原始控制](attachments/828/review-c04-r4-d16af9cb3/review.md)。只修共因计量落点，冻结再单项复审，PASS后T10；整份及merge-owned门pending。


### SDK-833-MATH-CONVERSION（候选，非833合同缺口）

- 来源：PLAN-833 r2 T-02 外部公开SDK探针，固定SDK `9576b4dad5ce`。`Math.sqrt` 返回double；探针中的 `as float` 未得到期望f32数值/标签。原始对照/失败与原因在 `attachments/833/work-r2/initial-isolation-probe.rs.txt`、`isolate.txt`、`sdk-driver-decision.md`，正式回执按主Plan §9引用。
- 833的冻结归一化改用有限Auto f32算术并验证初速度位型与完整原golden，无语言/VM修改、无Rust玩法替代或容差放宽。833不声称支持通用double→float/native数学修复。
- 归属：language-sdk / VM owner 后继核实并修复通用转换；非本次输出/玩法未完成项。当前所用标量/容器、边界与数值分母均有实际验收。

### PLAN-833 R1 — 新增文字叠层的归属与上传计量缺口（2026-10-22，R2已关闭）

- 受审r2/`b136129fed9a018f07ea49445868066449eaf5e9`，独立final **needs_fix**；计划回executing 6/10，重开T-07及依赖证据T-08。登记仅用于追踪，属于原AC-06/07合同缺口，不能降格为后继债务或验收豁免。
- **F-833-R1-01/P1**：AGP `SurfaceContent::device_ordinal()`在quad/text不同时用text ordinal覆盖quad；foreign quad+local text初次准入/可变替换后逐帧校验均漏拒绝。矩阵实际GPU路径panic；独立replacement可直接frame=Ok。应逐资源证明一致，在GPU工作之前拒绝并保last-good；补双向foreign/raw与合法控制。
- **F-833-R1-02/P2**：新TextOverlay的camera 64B与glyph 48B/个未进入content/runtime真实上传计量。五glyph正常绘制额外304B，报表仍与无文字同为1 rewrite/64B。应在真实write_buffer点计数、纳入各级汇总并用省略文字计量反控验证，更新受影响V-07与交接/SD。
- [完整报告、原始正反控和可重放输入](attachments/833/review-r1/review.md)。现有16项验收+57项指定兼容独立通过，不能抵消这两项；work在原树一批修复并冻结后再复审，完整merge-owned门仍pending。


### D-828 C04单项复审PASS：已接受字节早退丢失关闭（2026-10-22）

冻结a030427fe：B3-C04/P2 CLOSED，无新增finding；四个真实逐写故障0/173/425/497全部准确，903/no-store与握手/C03代表控保持。第三批已登记finding全闭，旧C04残项记录转历史，不再作为当前OPEN。下一责任review/T10整份最终验收；当前phase PASS不能合入。[PASS收据及原始证据](attachments/828/review-c04-r5-a030427fe/review.md)。历史一次战役失败具体诊断缺失，负载归因未独立确认，T10如实保留证据限制并逐次留存后续raw；整份/merge-owned门仍pending。


PLAN-833 R1两项finding修复进展（非独立复审结论）：F-833-R1-01/02已在6c47b79b1修复，冻结HEAD77302d855；双向设备/raw/可变替换及实际文字计量回归、反控与57兼容通过。实施侧无剩余合同缺口，待独立复审确认；证据见[work-r3 readiness](attachments/833/work-r3/readiness.md)。原R1条目保留审计历史，非延期许可。

PLAN-833 final R2独立结论：**F-833-R1-01/P1与F-833-R1-02/P2 CLOSED**，受审`77302d8552f074ebedd53e757acfcf3db0bde230`、r2，未新增finding。相同原反例逐hash重放：双向foreign/替换提前拒绝；5glyph=3/368B、增量2/304B。6图形与57兼容独立通过，正式计量oracle/负控和完整设备矩阵已核。计划reviewed9/10；旧OPEN/work待审措辞仅为历史，完整merge-owned门与T-10仍pending，未合入/归档/清树。[R2完整报告](attachments/833/review-r2/review.md)。SDK-MATH-CONVERSION独立上游候选保持。

### PLAN-817 final review R1 (2026-10-23)
F-817-R1-01..05 为合同内阻断项，非可延期债务：多callee错误执行、正式编辑路径不保留session、性能路径/负载不符、空样本门禁假绿、Meta→AV组合缺失。证据及关闭oracle：[R1](attachments/817/review-r1/review.md)。返回work，不得以登记债务代替完成。

PLAN-817 R2（2026-10-23）：F-817-R2-01 cold snapshot首bool被误报类型错（真实worker复现）；R2-02未提交/漂移/规范和健康交接未完；R1周转与V-12覆盖仍未完整关闭。均为合同内阻断，不能延期债务化。见[复核](attachments/817/review-r2/review.md)。

PLAN-817 R3（9fe341e61，2026-10-23）合同内阻断F-817-R3-01..04：正式报告638MiB超worker门仍绿、驻留时间实测失败且gate漏判、端到端窗口/负载遗漏、benchmark语义oracle与退化失败传播不完整。冷bool已修。详见[审查与关闭oracle](attachments/817/review-r3/review.md)，不得延期债务化。


### PLAN-836 final R1 — 原生验收未完成成功退出（2026-10-23）

冻结87fb0b051、r1，独立final needs_fix。F-836-R1-01/P2（AC-05/07，V-09/10，T-07/T-08）：`--interaction-check --frames 1`及两种负控均exit0、passed=false、0records；after-run保护仅覆盖旧window-probe。原验证合同内阻断，不能登记后延期豁免。22定向+4独立反例、物理拖动/Undo和新进程reopen保持通过；自动原生普通正门本轮有额外桌面输入干扰，原始失败如实保留，未确诊为产品回归。计划回executing6/10，原树修复并提交/刷新交接后受影响复审，merge整档仍pending。[R1报告、稳定反例和关闭oracle](attachments/836/review-r1/review.md)。


PLAN-836 final R2（2026-10-23）：F-836-R1-01/P2 **CLOSED**，冻结5f3e218ba、r1，无新增finding。原3截断与legacy/观察/启动失败永久控fresh通过，完整native正门phase27/6records通过，原wrong/drop负控、部分phase3截断、组合截断、保存后新进程重开均符合退出/report/内容断言；R1库证据仅在未变输入范围复用。共同完成性守卫先于report，原错误保留，未以降低取消规则过门。Plan reviewed9/10；旧OPEN/needs_fix为历史，完整merge-owned门及T-10仍pending，未合入/归档/清树。[独立R2报告及证据](attachments/836/review-r2/review.md)。

PLAN-817 R4（f2221f50d）：F-817-R4-01..04合同内阻断：worker/tree误采父进程、暖IPC时间不含准备/父判、oracle漏HIR/来源/逐步核查、owner-only删除合法native入口（真实case-serve复现）。驻留P95与退化反控本轮已过。详见[审查](attachments/817/review-r4/review.md)，不可延期债务化。


### PLAN-837 final R1 — 层级原生门缺少移动后的合成像素断言（2026-10-23）

冻结`abe682c5a1144f7e9b72f4ffeb95ece19dd02841`、r1，独立final **needs_fix**。**F-837-R1-01/P2**（AC-05/06/08，V-10，T-07及依赖T-08）：native hierarchy在移动后只核world/pick/GPU命令并记录hash，未将实际终点像素与初始叶色、原位置与背景比较；同错图像的新进程reopen比对可过。审查专用副本不改实施源码，将真实GPU圆形变透明并断言其合成像素已为背景，原探针+完整原聚合脚本仍phase16/204frames/exit0/passed=true，配对reopen也过。普通未变异产品画面与38项定向/check/fmt/source均通过，不能抵扣必需oracle缺口。关闭须让同一门实际断言终点叶色/原位置背景，真实透明/错位绘制反控触发report/exit/script失败，保留原正/错父/漏释放/partial/reopen，并刷新身份/文档/SD-05交接。此为原合同内阻断项，登记不是可延期债务或验收豁免。Plan回executing6/10，保留T-01..06，原树修复提交后受影响复审；完整merge-owned门仍pending。[独立R1、可重放输入及raw证据](attachments/837/review-r1/review.md)。

PLAN-817 R5（eb8f9bc03）：F-817-R5-01..03合同内阻断：tree及spawn内存采样漏、Meta性能负载擅缩、结果oracle/变异证据不完整。owner-native入口与暖IPC计时旧问题已修。见[R5](attachments/817/review-r5/review.md)；不可延期债务化。


PLAN-837 work repair — F-837-R1-01（2026-10-23）：**WORK-FIXED / 待独立复审**，修复2ffc92d34143bc97a98f2684406160b183fd2ff3。真实top终点/原位置像素覆盖7状态，原R1透明GPU反例与永久透明/残影绘制故障均native phase9/report false/非零并传到aggregate；正常/旧负控/重开通过。最初像素主张已纠正，source247及独立consumer与定向检查完成，未扩SDK/AGP/库/产品面。旧R1 needs_fix保留历史，work自查不是独立pass，不作债务延期。计划execution_done8/10，原树等待受影响复审，完整merge-owned门pending。[修复闭环及证据](attachments/837/work-repair-r1/readiness.md)。


PLAN-837 final R2（2026-10-23）：**F-837-R1-01/P2 CLOSED，无新增finding**，冻结`2ffc92d34143bc97a98f2684406160b183fd2ff3`、r1。原R1反例仅重绑HEAD guard后独立重放，真实透明终点与残影GPU永久控也重跑，均phase9实际像素拒绝/native1/reportfalse/aggregate1；正常7状态phase16/204frames、旧parent/release/partial负控与保存后新进程精确重建通过。定向3项/check/fmt/source247/SDK680/closure479/17locals/29edges通过；191项库/测试/样本/AGP输入相对R1未变，原38项独立证据按指纹复用，不复用旧像素主张。当前Plan reviewed9/10，旧OPEN/WORK-FIXED/needs_fix仅为历史；完整merge-owned门和T-10实际合入/知识/归档/清理仍pending，未合入/清树。[R2独立结论、关闭证据与冻结Spec](attachments/837/review-r2/review.md)。

### PLAN-837 F-837-R1-01 — CLOSED / delivered

2026-10-23：独立final R2在2ffc92d34关闭原合成像素门漏检，无新增阻断；冻结完整driver80/AGP162、16官方case、七状态像素、真实透明/残影GPU反控及全新consumer门通过。源码已落autographics-dev cf2e99f50，规范/ledger74及归档、guard清理完成，archived10/10。先前WORK-FIXED待复审记录作为历史保留；本项无后续债务。见[合入收据](attachments/837/merge-r1/receipt.md)。

PLAN-817 R6（c7ec7c076）：R5三P1已关闭；新增原合同资源阻断F-817-R6-01（合法32query=22.2s仍成功，累计10s无门）、R6-02（编码/恢复/IPC解码先分配后预留）。见[R6反例和关闭oracle](attachments/817/review-r6/review.md)，不能债务化延期。

PLAN-817 R7（d640fbce4，2026-10-24）：R6-01原累计deadline反例已闭合；F-817-R7-01仍阻断R6-02完整恢复预算：预留1MiB实际loader返回2MiB（生产接口真存取反例），driver仅在分配后拒绝。见[R7](attachments/817/review-r7/review.md)，不可延期债务化。

PLAN-816 B-R9（2026-10-24）：exec_lifecycle **Linux 面预存红 ×3**（非 B-R9 diff 引入——F-816-B-R8-01 修复使该文件首次在 Linux 可编译实跑而暴露；pre-fix 代码 + 仅一行编译修复复现同样失败，[attrib2 收据](attachments/816/repair-r9/attrib2-result.json)）：early_spawned_descendant_belongs_to_owned_tree / root_exit_terminates_pipe_holding_descendants / cancel_tree_scope_kills_grandchild。历史收据只有 `cargo check`（不含 --tests），T-02 的 Unix 进程组树终止语义（pre_exec setpgid + killpg）从未在 Linux 实测过；Windows 面（Job 对象）恒绿。属 T-02 Unix 树终止真实行为的验证债，处置（修复 Unix 语义/平台门控/声明边界）待裁定；同文件预存 E0308 编译错（creation_flags_are_windows_only，T-06 引入）已在本轮顺带修复。 **R9审查更正**：已独立确认真实Unix树终止实现缺陷F-816-B-R9-01/P1，属于本PlanAC02/T02必修；原“待裁定/预存债”仅保留为工作归因历史，不作为延期或平台豁免授权，当前以整体R9报告为准。 **整体R10独立闭合**：F-816-B-R9-01已在6d15d25a4验证CLOSED，真实Unix树/信号/消费者正反控通过；当前仅T08既有终稿收口待完成，详整体R10报告。

PLAN-817 R8（2552597ff，2026-10-24）：R7完整恢复不变量尚未关闭。R8-01：SQL小长度、损坏CAS文件2MiB时allocator实测读分配2MiB，reserve仅1072B；R8-02：probe吞SQL错误为clean miss。见[R8](attachments/817/review-r8/review.md)，不可延期债务化。

PLAN-816 B-R10 更正（2026-10-24）：上条"exec_lifecycle Linux 面 3 预存红"经 R9 整体复审升级为 **F-816-B-R9-01/P1 必修**（非可豁免债——Unix 树终止属本 Plan AC-02 合同范围）。已在 6d15d25a4 修复：unix_pg signal_group/kill_group 改负 PGID 组信号；Linux 全 lifecycle 26/26（三红测转绿）+组送达永久回归。原条目所记"预存债待裁定"由本修复收口，待 T-09/T-13 复审确认。

PLAN-817 R9（cb0ba5231，2026-10-24）：R8 SQL错误和2MiB旧损坏反例关闭；R9-01仍阻断恢复预算：take限制len不限制Vec capacity，近界1025B文件reserve1072却allocator实际2048，正常frame1024+payload512共存1536亦超1072。见[R9](attachments/817/review-r9/review.md)，不可延期债务化。

PLAN-817 R10（e55b59cae，2026-10-24）：R9精确容量读取/分账预留实质闭合、20项定向绿；原AC-05编解码不变量仍有合同内阻断：R10-01/P1，301146B正确CAS坏信封恢复先留602292B、实际Vec单次3145728B（901146B例达12582912B）而managed_target_met=true；R10-02/P2，正常AV envelope编码预留1163B却实际capacity2048B；R10-03/P2，永久allocator窗口未重置峰值、结束前改基线且8192B容差放过旧错误算法。独立真实driver/allocator重放见[R10](attachments/817/review-r10/review.md)。三项均不可延期债务化；保持executing6/11，回work同树修复。

PLAN-817 R11（b29cb2348，2026-10-24）：R10-02编码容量、R10-03观测器及原空串数组反例已关闭，22项定向绿。R10-01完整解码预算仍有合同内阻断F-817-R11-01/P1：132166B正确CAS坏信封的审计Hot额度268780B，带单次转义的长字符串经scratch与owned String共存，decode峰值393995B；真实driver仍managed_met=true，plain配对正控界内。该例证明decode/Hot预留不足，未声称默认32MiB总量实测超限；应显式覆盖scratch容量/归属/寿命，不能假定复用另一分区frame额度。见[R11证据和关闭oracle](attachments/817/review-r11/review.md)。不可延期债务化；保持executing6/11，同树work修复。

PLAN-816 T-10（2026-10-24）：**master 预存编译破损（cargo test 全目标面）**——`cargo t`/`tf`（nextest 档）结构性不触发、日常门不受影响，但裸 `cargo test`/`cargo check --tests`（全目标）红：①`crates/auto-gen/tests/common/mod.rs:19-20` 引用 `auto_lang::atom::Atom`，而 auto-gen 依赖自 814 T-06（9c7e44855）已切 auto-lang-core、无 auto-lang 依赖（E0433，master 主检出同红，非 816 引入）；②`crates/auto-cache/src/methods_pack.rs:697` ShimMethod 初始化缺 `trait_name`（shim-metadata 结构演进未同步消费者，E0063，master 同红）。两处均为计划合入面外的预存债，修复归后续 fix 计划裁定。

PLAN-818 D828刷新轮（c4819bf58，2026-10-24）：**ac-syntax workspace 跨兄弟消费缺陷（路由 ac-syntax/828 owner）**——828 为 auto-av-probe 新增 `ac-syntax-core-adapter` 路径依赖（该 crate 及 runtime/grammar/artifacts 全部用 `.workspace=true` 继承）后，`experimental/` 内任何兄弟 workspace 经 path 链消费 auto-av-probe 时，cargo 将这些成员的继承解析到 auto-lang 根（差分实测：根临时补 edition 后错误推进到 publish；树外 /tmp workspace 消费同链正常）而根从未定义 workspace.package——跨 workspace path 依赖链在 828 布局下不可构建。PLAN-818 以语义等价修复临时解锁（四成员清单改字面量，值与 ac-syntax [workspace.package] 逐字一致；ac-syntax 自建 `cargo test --workspace` 39/39 全绿零回归）。路由事项：owner 侧要么正式接受字面量形态，要么以不破坏兄弟消费的方式恢复继承（如 [patch] 或 workspace 重组）；在 owner 裁定前该四文件为 818 分支携带的跨面修复，818 合入时随计划一起合入。

PLAN-817 R12（4309f49de，2026-10-24）：F-817-R11-01已关闭，3项受影响定向及独立三档escaped/plain/其他String字段反控通过，T-05完成。剩余F-817-R12-01/P2仅为T-08/T-11交付覆盖缺口：acceptance-matrix.md只有6行（空行+R7..R11历史），缺既定V-01..V-12/AC/task/证据映射。补齐索引优先复用已有证据，无需重跑全局/资源重族。详见[R12](attachments/817/review-r12/review.md)。executing7/11，统一门禁仍merge-owned pending，不能以债务化方式跳过收口。

PLAN-817 R13（97203795b，2026-10-24）：无新运行时缺陷；覆盖矩阵结构/V-12四子落点已恢复，脚本6/7/18列表选择和六组路由/失败传播正反控通过。T-08仍有两项P2收口：F-817-R13-01，closeout将已认可的783追加API误判WRITE VIOLATION（真实exit1）；F-817-R13-02，V-08测试名缺cte前缀、V-09性能摘要与冻结raw不符。见[R13](attachments/817/review-r13/review.md)，仅需只读审计边界正反控及文档证据比对，无需全局测试。T-08重开，保留T-11完成，executing8/11，不能以登记债务代替收口。

PLAN-817 R14（c224a4b0b，2026-10-24）：F-817-R13-01/02均已独立关闭。真实closeout exit0；783单文件+120/-0与授权diff SHA匹配，六项输入边界控制通过；82入口可解析、冻结性能摘要一致。无新增finding，final pass，reviewed10/11，仅T-10开放。统一回归仍merge-owned pending，门禁通过前不得合入/宣称交付完成。见[R14](attachments/817/review-r14/review.md)，本轮无Rust测试/全局回归。


### PLAN-840 review R1（2026-10-24；合约内阻断，非获准延后）

- F-840-R1-01：callback Unit检查未覆盖初始化/一般表达式内return，实际非Unit回调被准入并发布；T03/T05待修。
- F-840-R1-02：immutable常量引用及纯常量FStr/backtick被误拒，违背不缩原支持面的合同；T03待修。
- F-840-R1-03：Spec proposal SD01/02/04与批准Plan稳定编号/目标映射不一致；T08待修。
- 以上均不能通过记债判定完成。当前executing7/12，完整合入门禁仍待最终review pass后执行。复现/关闭oracle/验收映射见[PLAN-840 review R1](attachments/840/review-r1/review.md)。


PLAN-840 R1修复（2026-10-24；work已关闭，复审待定）：F-840-R1-01/02/03修复提交`1f19395254d7e676bd188e43e3d8f734d57aaa12`；共享AST返回策略/合法常量准入/稳定Spec目标映射和原反例/相邻控制均通过。原R1记录保留为旧提交的缺陷事实；当前execution_done10/12，需受影响独立复审后才可执行完整合入门禁，并非已交付。详[修复关闭证据](attachments/840/work-r3-repair/closure.md)。


PLAN-840 R2受影响复审（2026-10-24）：在冻结提交`1f19395254d7e676bd188e43e3d8f734d57aaa12`核验F-840-R1-01/02/03全部关闭，未新增合同内阻塞；原10case、行为12、实际Host/GPU修源恢复1、独立相邻8和Spec5ID/8目标通过。原支持面不减，当前reviewed11/12；完整合入门禁仍merge-owned pending。当前实施会话无独立上下文隔离，限制及未变证据复用边界见[复审报告](attachments/840/review-r2/review.md)。

### PLAN-818 R1 (2026-10-24): needs_fix
F-818-R1-01..04 OPEN，均为合同内必修：增量计时漏编译、历史命中全模块回退、正式recipe未接增量会话、fmt失败。见 [复审证据](attachments/818/review-r1/review.md)。不得记债降约或合入；T08/T11重开，7/11。


PLAN-840 merge（2026-10-24，archived11/12）：R1三finding已复审关闭；冻结1f的完整63入口、root5332/163、producer与fresh consumer各13原生场景及原有16AGP/旧游戏/创作/资源/层级/Play/owner/counter+content全分母通过。源码已快进autographics-dev@8b62db5cb；master仅SDK四文件精确补丁0676dc133，规范/ledger78→79已读回。归档知识提交/fresh guard清理/840到期批量回归仍pending，暂非最终merge pass。AGP2x原输入辅助失败以PID绑定DPIaware真实OS输入夹具完成相同原断言，未改AGP/压断言/缩面；后续自动点击辅助可单独改善，非本计划生产缺陷豁免。失败原记录、真实反控、最终产物重冻回放见[合入收据](attachments/840/merge-r1/receipt.md)。

### PLAN-820 R1 — 2026-10-24，契约内缺口，禁止记债豁免
F820-R1-01/02/03（P1）：全链增量前端重编与退化gate缺失、worker瞬态峰值oracle缺失、同源码native对照被降级。基线 a33538088cd4ce309176d217361edc68a1d2ced8，needs_fix，executing 3/9。详见 [复审报告](attachments/820/review-r1.md)。回原树work修复/必要时显式回规划，merge-owned门禁pending。

### PLAN-818 R2 (2026-10-24): needs_fix
R1历史命中/正式接线/格式已验修复；新F-818-R2-01 trace链接及字节、R2-02语法回退丢前序编辑（202→102）、R2-03新增警告OPEN；原计时仍缺父侧比较边界。均为合同内必修，不降约。见[证据与复现](attachments/818/review-r2/review.md)，T08/T11重开7/11。


### PLAN-840 r8：批量回归修复关闭（2026-10-24）

原840内追加Phase2/3/4，保留全部原支持面：CTE可选feature注册、真实计量边界/运行池前提、测试载体Init及RQHost真实发布、full/t3 FFI共享fixture分组、Windows延迟删除瞬态锁错误有界重试，以及SSE/嵌套generator任务表guard重入死锁均已修复并保留反例。原批量文件锁日志缺errno，不将所有旧失败强归为错误5；新增真实Windows错误5反例及完整池复验关闭已确认机制，生产诊断保留最近系统错误。冻结ba6479da5完整t5345/tv163/tt5717/tb5316通过；落地53298cd27主检出完整tf6291/tt5717/tb5316全绿，失败与诊断历史均保留于840附件。D-762-1生产UI helper未修改、债务未被关闭；同计划修复仅将相关测试改为等待真实完成态。无新增未处理finding，不以隔离绿豁免完整档。

### PLAN-818 R3 (2026-10-24): needs_fix
R2 trace/prefix/warnings独立验闭；新R3-01 rounds deadline阻塞write/wait旁路、R3-02读入后验cap/无界队列/stderr超限未传播OPEN，原R1-01计时独立比较边界partial。合同内必修，不能记债合入。见[完整证据](attachments/818/review-r3/review.md)。T08/T11重开7/11。

### PLAN-820 R2 — 2026-10-24，needs_fix 5/9
受审 baf4d7d49492444cfd8063495a0bbd26af1b1d86。R1-02/03独立关闭，R1-01仍partial（真实事件计量缺口）；F820-R2-01 P1失败编辑已安装坏snapshot；F820-R2-02 P2 required skip脚本假绿；本计划新增Local0编译warning待清。见 [报告/复现](attachments/820/review-r2/review.md)。契约内问题，登记不授权延期；两轮non-pass后work先补根因与覆盖调整表。未合入，merge-owned门禁pending。

### PLAN-820 R3 — 2026-10-24 needs_fix 4/9
受审e8497f2f8d275873f55b4d7c0e9dd6ac1b75e3bf；R2-01失败安装/health独立关闭，R1-01真实操作反控与R2-02聚合必需ID仍partial。新增F820-R3-01 P1布局推导每根重置预算，2100层字段访问至少2206050而verify接受；V04 overflow漏例的不可达依据也被63类型真实反例推翻（实现拒绝正确）。详见 [报告/复现](attachments/820/review-r3/review.md)。契约内问题不授权延期，原树work修复并提交再审；merge-owned门禁pending。

### PLAN-831 r3 — jet/ark 真实构建面转后续环境门控渠道（2026-10-24，用户裁定承接项）
F831-09-03 环境面处置：jet（gradle/java/ANDROID_HOME 全缺席→gradlew 9009）与 ark（hvigorw/DEVECO_SDK_HOME 缺席→无构建执行）的真实构建验证，经用户三选项裁决"正式修订验收合同"（2026-10-24，T-10 R2 后）自 PLAN-831 AC-03/V-03 移出（经用户批准的非阻塞延期，review-r3 确认不再构成本 Plan 阻塞；在场执行后的真实编译/协议失败仍传播红）。承接条件：适用工具链到场（jet=JDK+gradle+Android SDK；ark=DevEco/hvigorw）时以新计划补真实构建实测；PLAN-831 内 V06c 仍五 profile 全尝试逐项记录（缺环境记【环境门控·转后续】，工具链在场失败仍红）。生成面（jet 24/ark 25 文件）与 vue/rust/vscode 构建、vm 运行均已实测绿，不受本项影响。

### PLAN-820 R4 — 2026-10-24 needs_fix 6/9（仅T06）
受审a789a2adc1afdab97025a0c294bb6121c97aa797。共享布局预算、真实overflow回归和真实操作反控已独立关闭；R2-02仍partial：listing和执行同时缺必需项可绿；新增R4-01 P2资源测试新增代码格式失败。见 [报告/控制](attachments/820/review-r4/review.md)。契约内缺口不授权延期，保留已闭证据，merge-owned门禁pending。

### PLAN-818 R4 (2026-10-24): final review pass
R3-01/02及R1-01比较残余独立验闭，R1/R2旧finding均无开放项。reviewed10/11@fec6b0c415fb1d384db1217057430b591ce01e43；[R4证据与复用边界](attachments/818/review-r4/review.md)。signature全请求性能已有同路径绿/负载红历史，merge参考机closeout仍须门控，不能放宽或略过。裸t/触面与独立workspace等merge-owned门pending，未合入/交付。此前R1–R3为历史。

### PLAN-845 final R1 — F-845-R1-01（2026-10-24，needs_fix）

P2原合同缺陷候选，非可延期债务：受审75277a7b7b8d1b43f840c8993721c02833e5657a/r2。已有保存路径的场景绑定全新未保存源码后Run，实际SourceSnapshot/Last Run/app_start错误误标尚不存在的scripts/<hash>.at，违反§5.2明确memory/hash来源；三个合法来源控制通过，反例实际执行至Auto API错误后在来源断言exit101。[完整finding与最小重放](attachments/845/review-r1/review.md)。T-06/T-08重开、executing6/10；AC03/06 fail、AC08 partial，其他pass保留。修复须提交及受影响独立复审；登记不授权缩面/延期，完整门仍merge-owned pending，未合入/归档/清树。

### PLAN-820 R5 — 2026-10-24 needs_fix 6/9（仅T09）
受审affb907bd8657d32a027453268cb209450b6c73b；R4两个P2独立关闭。新增F820-R5-01 P1：apply_caps新增trace授权未同步驻留CheckedEnv，后续合法mark_a热编辑undefined，而同源码同授权冷启动返回1。见 [报告/组合反例](attachments/820/review-r5/review.md)。原合同AC09缺口不授权延期；T06保持完成，merge-owned门禁pending。

### PLAN-845 R2 — F-845-R1-01 独立关闭（2026-10-24）

冻结e518f5fc778cfa6827f7de9eb99b4c0910ef294d/r2，新独立上下文复审pass。原反例与三控制、永久来源生命周期2/2、独立SaveAs/坏Verify/坏Open/解绑Undo兄弟状态通过；SourceSnapshot/Last Run/真实Auto回调错误均正确标记memory/hash或当前root已确认来源。F01关闭，无延期或合同降级；reviewed9/10，T10及全部merge-owned完整门pending，未合入/交付。[独立R2证据](attachments/845/review-r2/review.md)。保留R1历史及其他计划记录。

### PLAN-827 final R1 — 2026-10-25 needs_fix
F-827-R1-01..03 为原合同验收缺口，不可延期债务：汇总门漏资源/忽略case可绿，V13缺实际退化注入及未改对象代际/IO观测，G0仅数量摘要缺逐项库存。受审bd396d732/r3；T01/T06/T09重开，executing4/9。完整反例/最小修复重放见 [R1报告](attachments/827/review-r1/review.md)。统一门禁仍merge-owned pending；未合入。

### PLAN-820 R6 — 2026-10-25 needs_fix5/9（T02/T06）
受审7c93283423f23b52020e7e98c7bd235eeb9bd51a；R5授权环境同步独立关闭；V08有效hash/信封坏内层真实恢复拒且dispatch0。新增F820-R6-01 P1：正式data recipe只传Option<i32>，合法bool success/null丢值，宽标量typed fixture位型父侧比较/wrong-bits门未交付，原contract-decision§10/V10不可降级。见 [报告/原始请求](attachments/820/review-r6/review.md)。登记不授权延期，保留T09完成/既有关闭证据，merge-owned门禁pending。


### PLAN-845 merge — F-845-M1-04（2026-10-25，阻断 / needs_fix）

冻结da43267d4dffe9064d9d95585b7b56416b730d5e，consumer-user Move实际native phase6要求Single Step恰好一tick，但暂停trace54仍54（应55），Paused/error null；生产端同源完整Move通过。尚不能区分原生点击未接收与consumer运行时分发问题，不当作已知flake/可延期债务，不放宽原断言。共享play::Probe phases5/6→native click/post→Host play-step→PlaySession single_step，并影响后续user/project native。原始[失败报告](attachments/845/merge-r1/consumer-user/move/report.json.txt)、[诊断/剩余门](attachments/845/merge-r1/failure-m1-04.json.txt)、[收据](attachments/845/merge-r1/receipt.md)。

producer/consumer完整driver各155、AGP各163和已绿原生门保留身份；消费端user余12/两端project各15与实际UI输出搬迁各2/完整81-call审核未执行。前三次自动修复已独立关闭，默认三轮cap到达；无第四次源修复、未合入/沉淀/归档/清理，保留同一845 clean树。需明确click接收/pending/tick过渡、永久反例控制、同树修复提交与受影响独立复审后补所需完整门。登记不授权合同缩面或豁免。

### PLAN-827 final R2 — 2026-10-25 needs_fix
受审4531ece17/r3；R1-02核心检测缺口定向关闭，R1-01/03仍开（nextest范围外跳过误拒/必需成员未绑定；stdlib及源码身份库存仍缺），新增R2-01三处unused_mut。T01/T06/T09重开executing4/9。见 [R2报告](attachments/827/review-r2/review.md)。原合同缺口不可延期，统一门禁merge-owned pending，未合入。


### PLAN-845 R6 — F-845-M1-04 独立关闭（2026-10-25）

冻结944c1c551b524d7d8c7f69519e465831417d21a8，新独立上下文R6 pass。实际正常/36帧延迟Step均phase27；丢点击在原360帧phase6截止拒绝，重复实际+2拒绝；真实Step矩形down/up与36GPU检查保留。独立Patrol120帧绿、361帧超预算拒绝、原交互/丢释放反控保留；实际cursor裁切与任务栏foreign PID护栏均准确拒绝。仅原生probe工作区放置/每点可达性和严格tick+1有界确认，不改Host/VM/正常App/取消/期限，不重发Step。原历史54→54缺事件记录故不虚构唯一根因；两夹具不变量与可区分反控独立闭合。用户上限6，计数4/6；此前blocking历史保留。完整83项merge门仍pending，无合入/交付。[R6](attachments/845/review-r6-step/review.md)、[第4轮工作/边界](attachments/845/work-r4-step/readiness.md)。


### F-845-M1-05 — closed (Plan845 r2, automatic repair5/6)

Merge on944c1c55 exposed the original native authoring probe silently discarding scroll errors after real node selection. The legacy click path lacked the common physical-pointer/setup contract. Frozen fix ae1a87e15b857329efc1110beb9c76e9c0299baa unifies legacy OS inputs and propagates all five scroll errors without changing product semantics, original target/GPU/Save/Undo/Redo/resize assertions or1400-frame budget. Permanent actual native failure case distinguishes discarded Result (controlled mutation red) from immediate error (restored green); full accepted control phase9/280/accepted3, wrong/partial remain negative. Fresh-context independent R7 pass: [receipt](attachments/845/review-r7-legacy/review.md). This is a closed gate finding, not deferred debt; complete merge/landing remain separately pending until verified.


### F-845-M1-06 — closed (Plan845 r2, repair6/6)

Merge onae1a87e15 exposed hierarchy phase0 scroll before initial focus/pointer preparation; shared assets path had the same ordering. Actual native point hit Terminal PID1932 before run() readiness was reachable. Fix231957020cc855485adfc4b15be75457a94ef2d8 moves initial readiness ahead of auto-scroll in both probes, preserving original240 budget, pixel/state/Save/cancel and PID guards. Two permanent actual-native delayed acceptance/deadline tests reject old-order mutation (both frame12 foreign-hit), restored green; affected hierarchy4/pixel-faults2/assets7 pass. Fresh-context [R8](attachments/845/review-r8-preparation/review.md) independently closes it, no deferred debt. Complete merge/landing remain separate required checkpoints.


### B845-FEATURE-01 — CLOSED / delivered PLAN-847 (2026-10-26)

845 post-cleanup main batch at c9ab21ea69ff70ed8f53bbbef87f9a89ff26b891: tf/tb fail before tests with unresolved optional auto_test_case; tt completes green. Introduced by 818 T-02 commit5bebb0ad02c9807f157968bc6b34bf59f7431d66: inserting ac_mn_probe_tests between the existing cfg and probe_adapter_tests moved the old module's feature gate onto the new one. Both attributes now protect the new module; the old module is unconditional. This is a main Rust regression, independent of 845's autographics-dev source. [Raw three-leg receipt](attachments/845/batch-r1/receipt.json.txt), [delivered847](archive/847-restore-probe-test-feature-boundary.md). No inline source fix, threshold/selection waiver or unmerge. Complete coverage remains anchored at840; due batch retry required after847.


Closure847: independently reviewed60f0bb033; frozen t3181/3181 and main feature-off tb3109/3109 pass, optional/default-off and2177IDs unchanged. [Delivery](attachments/847/merge-r1/receipt.md). Existing847 blocker closed; last complete global green remains840.

### B847-FULL-OWNER-01 / B847-TT-STATE-02 — CLOSED / delivered PLAN-850 (2026-10-26)

Main2ff1286c5 full batch: tf cannot select external auto-ui packages after831 abd34a355 (zero tests); tt3547pass/5fail/1timeout includes4Windows1224 report-output writes, stdout-cap classified wall, FFI018timeout; tb3109pass and prior frozen t3181pass remain valid. Cause beyond observed output/selection failures is not invented. [Full triage](attachments/847/batch-r1/triage.json.txt), [fix-forward850](archive/850-restore-cross-workspace-full-regression.md). Preserve all IDs/limits/inputs, no global green anchor advance; product repair beyond orchestration needs its own concrete contract.

PLAN-850 final closure: independent final pass at7750f8d33, UI fixture-root repair b4fe000; actual frozen main batch-r4 language3218/UI3073/tt3553/tb3109 all passed. Per-feature full/required identity guards and producer-only738/796/818/827 report preservation verified. No test/profile/input/threshold reduction or performance waiver. Earlier failed r1/r2/r3 receipts retained; r2 signature timing cause is not asserted from concurrent-process presence. [Final evidence](attachments/850/batch-r4/receipt.json.txt), [archive](archive/850-restore-cross-workspace-full-regression.md).


### PLAN-845 final closeout — closed findings / optional fixture observation

R8 closes all implementation findings within6/6 repairs; 83 effective calls and both driver158/0/0 pass, source landed autographics-dev, canonical/ledger/archive/guard cleanup verified. Initial Squash negative stopped atphase2 before focus oracle and is explicitly invalid evidence, preserved raw; bounded same-binary original-assertion replay reachesphase9 and rejects expected focus fault. Exact historic timing cause remains unproven; optional fixture reliability observation, no product-contract waiver or pending845 fix. [Classification](attachments/845/merge-r1/game-control-replay/oracle-classification.md). Batch feature regression above stays open under847.

### PLAN-820 R7 — 2026-10-25 needs_fix5/9
受审278b1dce0e94cbe7e5e68a921e5ee569abc88314。typed通道及7反控/corpus正例绿；新增R7-01 P1旧core空i32值附data typed从Fail变Pass（真实parent负控），R7-02 P2冻结f32 NaN被1.0替代（原覆盖余量）。见 [报告/复现](attachments/820/review-r7/review.md)。契约内问题不授权延期，T02/T06回work，其他旧finding关闭保留，merge-owned门禁pending。

### PLAN-827 final R3 — 2026-10-25 needs_fix
受审25c2ac9fb/r3；R1-03库存修复与R2-01警告已独立关闭；R1-01残余P2：必需ID子串匹配，被加_disabled后缀改名测试冒充，AST原函数三对照复现。仅T06重开executing6/9，其余完成保留。见 [R3报告与重放](attachments/827/review-r3/review.md)。剩余原合同缺口不可延期，最终验收及merge-owned门禁pending。

### PLAN-827 final R4 — 2026-10-25 needs_fix
438a700d0/r3：R1-01精确ID残余已独立关闭；续做初审发现F-827-R4-01 P1，必需native工具缺失时AP01/AP23对照测试仍pass/exit0（非本次修复回归）。实际AC741_RUST_LLD不存在文件反例两条复现，恢复工具正控两条通过。T03/T04/T06重开executing4/9。见 [R4报告/最小重放](attachments/827/review-r4/review.md)。原合同缺口不可延期，未合入，剩余最终审查与merge-owned门禁pending。

### PLAN-827 final R5 — 2026-10-25 needs_fix
受审ef924df27/r3，R4缺工具误绿已关闭（实际脚本负控exit1/正常两scope通过）。F-827-R5-01为原合同未闭包的验收覆盖绑定：V06/V08/V09/V13剩余准入/授权/边界故障清理/依赖寿命raw，完整矩阵见 [R5报告](attachments/827/review-r5/review.md)。允许复用未变的D798/D828有限证据，不要求全档重跑。T04/T05/T06/T09重开executing3/9，其他通过保留。不可延期抵扣原合同，最终验收及merge-owned门禁pending。

### PLAN-820 R8 — 2026-10-25 needs_fix6/9（仅T06）
受审7308acad627df367c7a79e43212aec4f9078b790。R7两finding独立关闭；新增R8-01 P2结果协议shape漏检：bool/2、bool/00及有匹配exit时weird/bad都经真实parent报Pass，见 [报告/7组合复现](attachments/820/review-r8/review.md)。T02保留完成，旧关闭不重开，原树work修oracle无关的统一typed准入。既有性能红环境归因未重试也未独立豁免；merge-owned门禁pending。

### PLAN-827 R6 readiness — 2026-10-25 needs_fix
9f7b5dd6e/r3：F-R5-01仍partial，送审矩阵明确承认V09第n次分配故障注入无缝/留后续owner，未获合同缩面批准，不可凭显式缺口登记判完成。依skill就绪门未跑完整复审/测试。仅T04/T06重开executing5/9，其余成果保留。见 [R6记录与冻结矩阵](attachments/827/review-r6/review.md)。先work补控制或new批准合同修订，统一门仍merge-owned pending。

### PLAN-820 R9 — 2026-10-25 needs_fix6/9（仅T06）
受审8e0e0ef337991c1e1726847b8c6c70aaccf26a6c。R8原七组合独立关闭；新R9-01 P1规范i32校验误拒零本身：真实record源码返回0、期望exit0被判协议Error，而-1/1/42通过。见 [真实guest矩阵/报告](attachments/820/review-r9/review.md)。原树work修单字符0合法边界，旧关闭保留，不授权延期；merge-owned门禁pending。

### PLAN-827 R6 work repair — 2026-10-25 frozen for independent T07
4a069ce7f已补齐原V09 nth帧槽位分配失败/真实释放反控（n1/2/3失败/n4正控/零预算attempt0/暂停恢复及取消drop清理）；变异绕过触发exit101、恢复后定向测试通过。原R6 admitted gap的work闭包见 [冻结收据](attachments/827/work-r6/readiness.md)。work7/7、execution_done7/9；当前聊天已实施，独立T07未执行，不能据此宣布final pass/交付。统一门merge-owned pending。

### PLAN-827 final R7 — 2026-10-25 needs_fix5/9
4a069ce7ffeaeb1cdd7491bab65e7838dc3f09ea/r3：R6 nth帧槽位分配/实际释放不变量独立关闭（33定向测试含原文件/cache/增量反控/executor全部通过）。F-827-R7-01 P2为V13 raw的30行未改函数before身份全null及失败前未持久化；F-827-R7-02 P1为资源脚本未构建/未绑定当前release worker，当前旧exe仅辅助实物证据，旧性能raw不能认证R6。仅T06/T09重开，其他完成保留。两项为原合同证据缺口，不授权延期；最小闭包与完整AC/SD审查边界见 [R7报告](attachments/827/review-r7/review.md)。未跑全性能矩阵/整档，统一门merge-owned pending。

### PLAN-820 R10 — 2026-10-25 needs_fix6/9（仅T05）
受审403eb57d0f1b20cb5600d620edc0e1ac465876cd；R9零边界及所有旧finding关闭。V12精确cap、17位型call/store/restore与数据域剩余证据通过；新增F820-R10-01 P1：已交付817的av_driver snapshot/closure两处Value匹配E0004，CTE锁漏新依赖边导致--locked失败。见 [报告/构建原始输出/锁差异](attachments/820/review-r10/review.md)。用户本聊天已明确豁免本轮旧标量1064.5ms性能项（r7 EX820-R10-PERF），该豁免不覆盖编译/锁闭包。仅回work修T05，其他已闭数据矩阵无需重跑；merge-owned门禁pending。

### PLAN-820 R11 — 2026-10-25 final pass（reviewed8/9）
受审18d031102551bc259f7d1307309ffe0ac4eab6d1/r7。F820-R10-01独立关闭：冻结lock完整metadata通过，CTE snapshot/closure及类型边界定向6/6通过；所有旧finding关闭，无活动work-owned缺项。AC/SD收口及证据复用边界见[R11报告](attachments/820/review-r11/review.md)，规范增量已冻结hash。用户批准EX820-R10-PERF仅本轮旧标量1064.5ms性能项，原红值与长期门保持；merge-owned裸cargo t+tv+独立workspace/新基面消费者检查及Spec/归档/清理仍pending，未合入或宣称交付。

### PLAN-831 合并门新可见预存红（2026-10-25，归因在案非本迁移引入）
UI 仓新 t 档（PLAN-831 T-09 创建）首次选中 auto-ui-tools lib 测试面，暴露两个在 lang master 迁移前副本即同样失败的预存潜在红（旧 lang t 档从未选中该面）：rust_ui::tests::merged_api_client_crud_fallback_for_uncovered_endpoints（a2r 生成物形态断言漂移）与 vue::plan593_index_css_golden_tests::index_css_values_match_p1_baseline（金样漂移）。归属证据：lang master 同测试同败（merge 收据）。待后续计划修复或再基线。

### PLAN-827 final R8 — 2026-10-25 needs_fix6/9（仅T06）
ebced8cd5e5f26e609062acdcb08808452af5e20/r3：R7两finding独立关闭，T09恢复pass，R6分配/清理闭包保留；新F-827-R8-01 P1原资源证据残余：当前绑定worker虽正确，但实际bench summary/exit未持久化，raw180行和binding无前端/总峰值、残差硬门字段；仅交接数字不能补峰值真值。见 [R8字段审计与最小补证](attachments/827/review-r8/review.md)。优先恢复现有stdout；无源则修留档后仅补受影响资源测量，不重放无关全验收/性能矩阵。不可由merge统一门豁免；未合入。

## PLAN-820 合入适配（2026-10-25，merge c4afe1281）

- **818 mn 工作区编译适配待 owner 复核**：820 扩展共享 auto-av-core
  （Value/MirType/MirConst/ScalarShape/MirInstr 宽变体）后，818 在途工作区
  `experimental/ac-mir-native` 六处穷尽匹配 E0004。按 F820-R10-01 同型做
  最小受控拒适配（emit.rs 宽/record 参数 Unsupported；fingerprint.rs 形状
  avdata 标签/常量防御渲染/三指令纯格式渲染；lower.rs 宽常量与
  FieldGet/FieldSet/Aggregate 受控 lower 拒）+CTE/mn 双工作区锁补
  windows-sys 0.59.0 实际边。mn 标量语义零变化（语料不触新臂）；master
  日常档 ac_mn 族保持绿。**818 owner 在其合并/下次修复轮复核受控拒绝
  语义并按需替换为真实支持**。
- **818 resources_tier 采样器计数 flaky**：mn 工作区
  mir_native_resources_transient_spike_sampler_and_raw_gate 在并行负载下
  "sampler actually polled (4)" 偶红、隔离绿（主检出同绿）——818 既有
  并行敏感测试，非 820 引入。

### PLAN-827 final R9 — 2026-10-25 needs_fix6/9（仅T06）
cce6139e87629edbb251ded6a714a2c0dd5bdb66/r3：F-R8-01缺峰值/summary主体已关闭，103747直接捕获数据及历史summary原console均独立核实；同finding降为P2有限残余：gate0实际validator接受gate1000+无关fresh失败exit5，实际writer非空-Args输出空串（真实artifact同样）。见 [R9实际函数反例与最小闭包](attachments/827/review-r9/review.md)。仅T06重开；当前性能raw/summary保留可复用，不要求脚本判定/参数修复再跑性能矩阵。R6/R7/T09通过保留，统一门merge-owned pending，未合入。

### PLAN-832 v0.7 环境门控承接（2026-10-25，用户批准延期）

- **jet/ark 真实构建**：r3 用户裁定“暂时不测，等v0.7再考虑”。本 Plan 仅验收六 profile 真实生成、vue/rust/vscode 真实构建和 VM 真实运行；jet/ark 构建转 v0.7 环境门控渠道，未实测不得宣称通过，工具链在场且失败仍须非零。承接时需补 Gradle/Java/ANDROID_HOME 与 hvigorw/DEVECO 的实际构建及产物检查，不扩大其他延期。

### PLAN-827 final R10 — 2026-10-25 reviewed8/9（全部原finding关闭）
9ae7a7a3b6fa118cd94d6ea053ecc7da6d6bab96/r3：F-R8-01有限残余独立关闭，原AST反例false、writer参数逐字保留，8同机制控制+6真实/回收工件判断全符；原103747空args不改写，sidecar保留源码导出/归一化溯源性质。T07 final pass，AC01..07/09完成审查；AC08/T08和冻结merge-owned门仍pending。完整 [R10报告/冻结SD/hash/证据复用边界](attachments/827/review-r10/review.md)。无未解决in-contract finding，不等于已合入/交付；未跑整档/性能矩阵，未改canonical/ledger或清树。

### PLAN-832 final R1 — 2026-10-25 needs_fix（合同内OPEN，非批准延期）

r3 / lang `cd603e418accde3bb85327cc1b6affd49b2ce93f` + Man `356f2c8186d07bc18567b18179c3cad7bda2d483`：[完整审查/可重放反例/AC-SD矩阵](attachments/832/review-r1/review.md)。F832-R1-01(P1)：Core关闭UI特性仍要求UI邻仓manifest，安装无条件读取UI/down，四仓clone测试不能证明无UI独立来源；02(P2)：Windows OpenProcess AccessDenied被判死亡，真实PID4/error5导致合法staging误删，活控/死亡控均已验证；03(P2)：Man ti和跨仓CI未接UI tool/lang te-child owner，清环境真实生成测试1败1，显式固定tool后1/1；04(P2)：目标README/CLAUDE仍指导旧am/根cargo install（virtual manifest exit101），旧release.ps1与fixed sources/profile/恢复入口未承接。全部为原AC内必修，记债不构成延期；jet/ark r3用户批准转v0.7保持有效。185检出hash、Core/full校验、实际脚本、runtime2/2、777 strict0v4gf、29refs/23tags恢复通过事实保留。T05/T07/T08/T09重开，executing5/12；同树work修齐定向反例和合法对照、新SHA/SD/handoff后复审，统一门仍merge-owned pending。未改实现/跑整档/合入/发布Spec-ledger/归档清树。

## PLAN-821 T-09 发现的 782 源域缝（2026-10-25，work 记录、owner=782/ac-core）

- **多参 `.move` 调用标记关联错位**：`fn bump(move u Note, k int)` + 调用
  `bump(a.move, 1)` → `verify.ownership-required: argument is marked .move but
  parameter 1 does not declare move`（标记被关联到参数 1）；`.mut` 双参
  （`bump(mut t Tok, d int)`+`bump(a.mut, 5)`）与静态方法形
  （`Tok.new(fresh.move, 9)`）均正常。实测于 plan-821 T-09（owned 增量签名
  变更形状选型时绕开）；782 owner 复核多参 move 标记的参数关联。
- **已关闭（2026-10-26 R6，原R1修复/R5独立确认）——借入 record 参数的旧占位记录，仅保留历史**：hir_adapter 的
  `ExprKind::BorrowView` owned 臂仍为 `lower.borrow` 占位拒（原注释"land with
  PLAN-821 T-03"，T-03 实测未触达）；782 源域支持借入 record 参数
  （`fn bump(u Note) str { return u.body }` 编译过 verify），但 owned MIR 冻结
  类型表无 record-view 值类型可表达调用侧不 kill 的借入传参——MIR CALL 的
  owned 实参统一 move-in kill。属 MIR 表达力缺口非降层遗漏；如需支持须扩
  record-view 类型（回 new 显式 revision）。T-09 测试以冻结论域内形状（param
  Note→Str 重定型）覆盖同一接口失效轴，并留此债。

### PLAN-832 final R2 — 2026-10-25 needs_fix（F01/F02关闭；F03/F04有限残余）

r3 / lang `87f82d637ecd586c17a01c1c975e1456bc346991` + Man `ebfc88f8e66da05d192c88c11a8a946e8b5bbc7f`：[完整R2/复现/关闭oracle与覆盖诊断](attachments/832/review-r2/review.md)。F832-R1-01独立Core来源/锁/640安装/真实管理语言和F832-R1-02实际AccessDenied/live/dead/unknown保护均独立CLOSED。仅F03(P2) PARTIAL/OPEN：Cargo父测试先解析再给CLI注入tool，原例1/1绿；直接生产CLI清CARGO_MANIFEST_DIR/AUTO后仍exit1只尝试Man邻接target；合法工程仅加tool/manifest/UI根各exit0产App.vue，安装邻接与显式缺tool正反控成立。F04(P2) PARTIAL/OPEN：旧am/虚拟manifest说明及release退役已修，新文档从真实升级backup移回后verify因额外.man-backup.marker返回2，移走唯一标记其余字节不动即640/exit0，备份数据无丢失。原CI/helper定向、Core和owner有效证据保持，文档与默认发现不变量未闭合；记债不批准延期，jet/ark r3裁定继续有效。只重开T08/T09、executing7/12；这是第二次final needs_fix，work下一handoff前须记录真实CLI子环境与真实backup往返的覆盖诊断/oracle调整，提交后仅复审受影响面。未改实现/跑整档/合入/发布Spec-ledger/归档清树，merge-owned统一门仍pending。

## PLAN-821 final R1 — 2026-10-25 needs_fix（原合同内OPEN，不授权延期）

受审 r5 / `7c72d657dd16a0865216258684645f342550a808`；[报告、AC/V/SD映射与可重放输入](attachments/821/review-r1/review.md)。F821-R1-01..09=P1，10..11=P2：RETURN漏Dropped/借用结束绕逃逸；Call返回来源及loan双向门漏传；静态view跨unit错误常量域；Aggregate/FieldSet未kill源、显式Drop延迟释放；8192标量槽验证实配35,176,954B却记4160B；1MiB clone与16B同为14步；owned增量仍测试内整模块前端+手工挑def且强制全算测试PASS；borrow/mut源码仍T03占位；owned缺父侧32/128MiB硬门；新worker/自洽坏内层恢复未验；SD07仍T09执行中且支持/资源现状不实。全部OPEN，属于原AC必修；前文将借入record视为可延后债的记录不构成批准缩减，表达力冲突须按new显式修订。现有40定向测试与scoped check/fmt通过不覆盖这些反例。T02..06/T09重开，executing1/9，保留T01与全部历史。下一步同树work修齐、定向检查/提交后复审；最终pass后merge统一门pending，未改实施/Spec-ledger/合入/归档/清树。

### PLAN-832 final R3 — 2026-10-25 reviewed10/12（全部原finding关闭）

r3 / lang `e320abf4fa1ae2d00d3e2bc91a35eea53345f409` + Man `f52cd93b09401f358a89a19058fbf1fa7673fd16`：[完整R3/冻结SD/实际对照](attachments/832/review-r3/review.md)。F832-R1-01/02保持CLOSED；F03直接CLI在清Cargo/AUTO环境下实际发现同组UI，七格加release布局/平放无回退九格全部符合预期，永久无注入测试1/1通过；F04从真实升级backup实际执行文档PowerShell，marker移出具名保存后640verify0、旧manifest字节相等且旧脚本可运行，陌生extra2/移出复绿0，full永久恢复driver已核。二次失败覆盖诊断与调整有效，当前无open in-contract finding或必需oracle gap；AC01..07/SD pass，T10完成，reviewed10/12。历史R1/R2开放记录保留，当前以R3 closure为准；jet/ark仍属用户r3批准的v0.7环境承接，不冒称构建已实测。T11/T12、merge-owned冻结裸t/适用触面、Man t/tcore/ti及consumer/UI/跨仓发行门、实际合入/Spec-ledger/归档guard仍pending；未改实现/跑整档/合入/发布canonical或ledger/归档清树，不能据此宣称交付完成。

## PLAN-821 final R2 — 2026-10-25 needs_fix（修复就绪性定向审查）

受审`e34a2c99940c0fec8558deffa27447a067a7553a`/r5；[R2报告/closure/独立输入与raw](attachments/821/review-r2/review.md)。7回放+5增量全过，原F01/03/04/05独立关闭；F02旧反例闭、新RecordView完整路径待核。F06字节计步改善但新增128层clone拒绝，5619B合法130类型链准入后Infra；F07仍whole frontend且gate绿，后端lower拒绝候选后revision1→2、删旧callee使旧程序panic（原ID下修复回归）；F08 borrowed record已落地但mut仍受控拒、未授权缩减；F09父侧采样已补但磁盘目录大小不能代32MiB内存分区，同门失败反控未闭；F10本轮独立复核pending；F11 SD/当前完成记录与残项冲突。新增F821-R2-01=P2：core两条、replay测试两条未用变量警告。T02/03/04/06/T09重开，保留T01/T05，executing2/9。第二次final失败，下次ready前须提交整前端/失败安装/深度新分支/受控拒误判完成的覆盖诊断及新oracle，逐项closure而非11/11总数；原合同内不授权延期，统一回归仍merge-owned pending。未改实施/Spec-ledger/合入/归档/清树。

## PLAN-821 final R3 — 2026-10-26 needs_fix

受审`18dee14f9b5a7181a94cc2f48e3431e8a8108898`/r5；[报告/输入/原始输出/关闭oracle](attachments/821/review-r3/review.md)。F06合法130层clone独立Success、F07候选Trap运行失败保revision/production/旧结果7的修复有效；F07全前端仍1→2且gateOk，计量可见不等于原合同零未改前端生产；F08单mut808过，但合法mut+只读record在hir_adapter1643越界panic、双mut第二FieldMove读死wrapper、owned Str返回FieldGet类型误拒；F09 store.space()仍磁盘量，checker又把whole private-bytes当8MiB execution，不能代真实hot/staging/exec内存峰值；F11 SD单方面写入whole前端完成边界与mut全链支持；R2-01旧4警告清但新Production::bump dead_code，health仍OPEN。12定向通过不覆盖上述机制；T02/03/04/06/T09重开，保留T01/T05，executing2/9；F10/V05未独立闭，所有历史有效证据保留。同树work补全共享不变量与第二次失败后的覆盖诊断，或回new明确不可执行方案；不授权缩合同/延期，统一回归仍merge-owned pending。未改实施/Spec-ledger/合入/归档/清树。

## PLAN-821 final R4 — 2026-10-26 needs_fix

受审`5fc1a0aa2d9848a9d6e652cb0798c8c0719fa653`/r5；[报告/独立probe/raw/关闭oracle](attachments/821/review-r4/review.md)。原R3 probe全翻转（含single-body1→1、mut808/810/8917/801）、health R2-01闭；16定向测试通过/0ignored，check无警告。原ID残项：F07成功变长编辑未更新decl坐标，同函数第二次/前方函数变长后编辑后方函数均错误parse拒；F08 moved_fields随新owner未清，合法mut循环及typed整根重建误拒，父字段移出后子字段路径仍获ABC授信至Infra；F09维度与同gate反控改善，但RecordView字段名/Vec等动态堆漏计，3,035,011B合法wire下hot估算3,037,375B而活flat+两份字段名载荷下界9,068,791B>8MiB；F11/V05必需矩阵未闭，F10完整独立验证仍pending。T02/03/04/06/T09重开，保留T01/T05，executing2/9，全部有效历史证据保留。下一work诊断须覆盖连续变长坐标/整根新owner与回边/前缀投影/新类型真实载荷，不能用样例总绿再算全闭；统一门仍merge-owned pending。未改实施/Spec-ledger/合入/归档/清树。

## PLAN-821 R5 — 2026-10-26 R4三P1关闭，V05待决

受审`40f4c594fd6cfdc8d051a980c64f5e57baa67e4a`/r5；[报告/定向关闭证据/合同决策说明](attachments/821/review-r5/review.md)。F07连续变长坐标、F08新owner重置/前缀重叠、F09RecordView/FieldMove载荷漏计均独立CLOSED，原probe所有反例翻转、合法对照保持；21定向检查（7增量/12回放/2新进程恢复）通过、0ignored，check无警告。F10原恢复缺口本轮CLOSED。没有新增P1，不重开这三个修复。整体needs_replan原因仅当前具名V05 runtime oracle与无解引用指令的as-built差异，Plan§10三选一需用户决策后new同步合同；review不能默示豁免，F11最终SD与AC07尚未pass。T03/T04/T06仅保留V05责任，T01/T02/T05/T09完成，executing4/9。旧有效证据保留、未改实施/Spec-ledger/合入/归档/清树；统一门仍merge-owned pending。


## PLAN-821 R6 — 2026-10-26 用户裁定后 final pass / reviewed8/9

受审`40f4c594fd6cfdc8d051a980c64f5e57baa67e4a`/r6；[最终报告与完整AC/V/SD映射](attachments/821/review-r6/review.md)。用户明确选择V-05改为现有静态类型／借用检查、不承诺运行期无效句柄校验；Plan/contract-decision/SD已同步。原runtime旧帧/跨store/generation回绕退役能力未交付，不记为已实现或原oracle通过。F821-R1-01..11和F821-R2-01阻塞残项全部CLOSED，前述R1–R5 OPEN/pending文字仅历史。R5三P1独立关闭与21定向检查保持；本轮8定向测试通过/0ignored，实际脚本选择器7正反控制通过。T03/04/06与T07勾回，reviewed8/9；T08/AC08及merge-owned裸cargo t+tv+独立workspace完整有限合同档/实际触面pending，未合入/归档/清树或发布Spec-ledger。

非阻塞注释勘误（owner=821 experimental AV）：core/src/av.rs中Frame.gens/resolve_view_bytes以及contract.rs中MutRefV的历史注释仍提“generation at use/stale-handle rejection”，实际StrView为Share/Static且MutRef token无解引用消费入口。r6合同和拟Spec明确不承诺该运行期能力；这些注释不作通过证据，后续注释维护应据实际机制纠正。不是运行期已实现保证，也不扩大原本次实施范围。既有782多参move关联错位仍归原owner；borrowed-record旧占位已关闭，不继续列未完成债。

## R849-NATIVE-CLOCK — spatial native probe clock-pause recovery

PLAN-849 merge observed one consumer dash3d-short reopen auto-Pause (tick backlog>4) after8ticks; phase4 waits for80 inputs without resuming clock pauses and timed out. Same frozen binary full14+4 isolated retry passed, no geometry/CPU fault or input interference shown. Preserve original clock guard; candidate follow-up should explicitly resume legitimate clock pauses through OS controls within unchanged deadline and retain counterexamples. [Failure and retry](attachments/849/merge-r1/sweep-clock-diagnostic.json.txt). This is verifier scheduling stability debt, not a waived gate.

- 2026-10-26 PLAN-822 R1: F-822-R1-01 ListSet 预算拒绝发生于写入/drop 后；F-822-R1-02 V-13 集合增量真实入口与依赖/正式反控缺失。均为合同内阻塞，不能以记债豁免；详见 Plan 822 R1。

- 2026-10-26 PLAN-822 R2：R1-01 ListSet 缺陷已闭；R1-02 部分修复。R2-01(P1)拒绝候选先发布、R2-02(P1)Index Place/token 校验缺失、R2-03(P1)列表清理正序、R2-04(P2)汇总遗漏/skip 防线不足。均为合同内待修复，不以记债替代验收；详见 attachments/822/review-r2/report.md。

- 2026-10-26 PLAN-822 R3：受审 bf9e92cb472495037ce73daab5b0c1d2a4f09f7d。R2-01 link/trap拒绝安装、R2-04四坏形状独立关闭；原Place五控和逆序三控绿但不变量未闭。F-822-R3-01(P1)错型Place读写准入与执行均未检查，List<i32>实返Bool(true)；F-822-R3-02(P1)逆序清理修复在Move源kill时清空目标共享buffer，一元素列表移动后len=0。合同内必修，不授权延期；见[报告/反例/日志](attachments/822/review-r3/report.md)。T03/04/06重开，executing4/9；统一门禁仍merge-owned pending。

- 2026-10-26 PLAN-822 R4：受审7239e8f4774bc4f6ea7cc6354bd78f99f780b55a，R3错型Place与共享转移原缺陷/受测同类独立验闭(28语义+2会话绿)。新F-822-R4-01(P1)新增Place.elem未纳入全表验证，unused越界TypeIdx经MIR/ABC授信后真实consumer链接越界panic；合法对照返回7。合同内必修，不批准延期；[报告/重放/关闭oracle](attachments/822/review-r4/report.md)。T03/04/06重开executing4/9，其余历史证据保留、完整AC/V/SD及merge-owned统一门pending。

- 2026-10-26 PLAN-822 R5：受审ad9a69ffa12919ac8812b18b78a0b481b6f319bb，F-R4-01原MIR/ABC/真实consumer反例独立验闭(1+2+8定向绿)。新F-822-R5-01(P1)跨帧PLACE_SET预检caller却提交callee槽，已准入程序在av.rs:2735 panic；F-822-R5-02(P1)Place漏借用provenance/escape与record字段域，内部callee本地根token返回获准、caller使用才InvalidHandle，record{Place}亦获准。新独立5例2绿3红；合同内必修，不批准延期。T03/04/06重开、executing4/9；[完整报告/耐久重放/关闭oracle](attachments/822/review-r5/report.md)，统一门禁仍merge-owned pending。

- 2026-10-26 PLAN-822 R6：受审352cbc5c4e1afe4dd1a515e856d4986503506a22；F-R5-01跨帧提交CLOSED，R5原5控与Place13控绿，F-R5-02仅原同块/字段实例关闭。F-822-R6-01(P1，R5-02残余)：局部Place跨Jump返回时根被live-only合流丢弃，MIR/ABC均授信，caller使用才InvalidHandle。F-822-R6-02(P2，修复回归)：Copy将保留引用意外升为活借，同一ListSet直接mint可返回9、加Copy却mir.list.place-borrowed拒。新独立5例3绿2红，含外部根跨块返回与跨块读正控；合同内必修不批准延期。T03/04/06重开、executing4/9；[R6报告/最小重放/关闭oracle](attachments/822/review-r6/report.md)，merge-owned整档仍pending，未修实现/合入/归档/清树。

- 2026-10-26 PLAN-822 R7：受审3afbcbd3f74ed3d59e562dd901c419678f92f58e；R6-01/02独立关闭（原5控、混合根合流三子形态、Place16控+helper-update1控绿）。F-822-R7-01(P1)保留Place根漏ownership预分配计量：216192B/12000引用输入两门准入，计2340928B，生产分析函数allocator新增live峰21217630B超冻结16MiB；小正控通过。F-822-R7-02(P2)产品is_token_live闲置导致dead_code warning。合同内必修不批准延期；[R7报告/最小重放/关闭oracle](attachments/822/review-r7/report.md)。T03/04/06重开、executing4/9；统一门仍merge-owned pending，未修实现/合入/归档/清树。

- 2026-10-26 PLAN-822 R8：受审952c2b586；R7内存预算/死方法警告两项独立关闭。F-822-R8-01(P1，原集合集成遗漏)：真实MIR/ABC准入的List深CLONE实际上共享Rc，原[7]改[9]后克隆读9而非7；clone_owned_value未扩展List/Variant遍历。原V-03/11要求的clone故障/取消oracle仍未闭，冻结文档称拒集合CLONE也与实现不符。合同内必修、不批准延期；见[报告/重放/关闭oracle](attachments/822/review-r8/report.md)。T03/04/06重开executing4/9；merge-owned统一门pending。


## PLAN-853 independent final R1 — 2026-10-26 needs_fix

冻结760c232f4/r1；F-853-R1-01(P1)根build.rs自动编译输入未列入来源集合、校验/导出仍绿且消费包漏源；F-853-R1-02(P2)v3/v4/v5 API兼容凭据全零hash不拒；F-853-R1-03(P2)新test binary头未完成仍整体接受。均为合同内必修，不是延期豁免；[报告/持久反例/合法对照/最小关闭oracle](attachments/853/review-r1/review.md)。T04/T05重开，executing3/9，统一完整门仍merge-owned pending；原85/每端280ID、50进程/1500tick重放、native14+4/owner6负+恢复和两端实际生成一致证据保留。
- 2026-10-26 PLAN-822 R9：受审7402022b5，R8原浅共享实例独立关闭，clone五控绿；F-822-R9-01(P1)修复访客对List/Variant递归且无中途取消，合法三层Variant证伪一层界；F-822-R9-02(P1)图验证前置Record-only筛选跳过Variant，自环类型两门授信。合同内必修、不批准延期；[报告/反例/关闭oracle](attachments/822/review-r9/report.md)。T03/04/06重开executing4/9，merge-owned统一门pending。

### PLAN-852 review R1 — in-contract repair blockers (2026-10-26)

F-852-R1-01～04: invalid/underbound certification receipt accepted; acceptance/daily test implicit recertification; sequential stdout/stderr deadlock and incomplete cap/identity-tool governance; formatting and durable frozen-contract/Spec delta handoff unfinished. These are **in-contract blockers**, not waived M1 capability debt. Owner: PLAN-852 work T-03～T-06; status: open. Reproducer, expected/actual, targeted closing oracles and frozen baseline: [review R1](attachments/852/review-r1/report.md). Collection/closure/Dyn/native-online gaps retain their original downstream owners and do not block the r2 baseline by themselves.- 2026-10-26 PLAN-822 R10：受审9e65e606d；R9 Variant环准入原反例独立关闭。F-822-R10-01(P1，R9残余) Value::Variant派生Clone递归复制Box载荷，所谓浅快照仍隐式递归；删除CLONE后两个中途取消/墙用例仍绿，未证明生产helper中途退出。F-822-R10-02(P2)原committed语义bin有unused c0警告。合同内必修不批准延期；[报告/反控/关闭oracle](attachments/822/review-r10/report.md)。T03/04/06重开executing4/9，merge-owned统一门pending。


## PLAN-853 final R2 — in-contract pending completion gap

2026-10-26，5e3f5b65f/r1；原R1来源/五API/新header反例独立关闭。F-853-R2-01(P2)块内未完成case在summary或后继case行被吞，真实validate_run假绿；合同内必修、不批准延期。T04/T05重开executing3/9；第二次连续final needs_fix，下次work先诊断状态/覆盖调整再送审。[反例、合法控制、实际消费者与最小关闭oracle](attachments/853/review-r2/review.md)。完整门仍merge-owned pending。

### PLAN-852 review R2 — repair invariant gaps (2026-10-26)

F-852-R1-01 remains partially open: R2-A(P1) runtime RUSTC uses nightly1.90 while certificate stores build stable1.98 (daily snapshot accepts); R2-B(P2) receipt filter_map silently discards wrong-type flags/deps elements and unknown fields are ignored. R1-02 implicit certification removal confirmed. R1-03 deadlock/overflow/wall controls pass, but R2-C(P2) identity-capture error skips scratch cleanup. R1-04 durable contract/SD present, added stale.rs insertion still fails rustfmt. Owner=852 work T-03～06; these are in-contract blockers, not waived downstream M1 capability debt. Full replay/closure scope: [R2 report](attachments/852/review-r2/report.md). Preserve confirmed closures and unchanged source/lifecycle evidence. No whole-tier gates during repair/re-review.

### Plan 841 r1（2026-10-26，独立final needs_fix）

F841-R1-01 P1 / F841-R1-02 P2 / F841-R1-03 P2 **OPEN（合同内阻断，不是获准延期债务）**：冻结lang `acd8d99d2`、UI `f7eeb82d0`、Man `ebfbb3790`。Rust/Vue公开生成接受lower_ui已拒绝的重复widget；合法48层视图4253B编码后decode自身数据触发递归上限；触面rustfmt30文件未过。原codec5/lowering4/cache1与Core/SDK/UI golden/Man CLI等定向检查通过，但未覆盖新反例。重开T-02/T-05/T-06/T-08/T-09，executing4/12；work同树修复全部finding与永久/邻接控制、格式/SD/来源后提交复审，统一门仍merge-owned pending。外部方言fixture本轮磁盘满属环境中止，未冒称绿；无合入/归档/放行。[独立报告与可复现关闭条件](attachments/841/review-r1/review.md)。
- 2026-10-26 PLAN-822 R11：受审b5c226214；R10 unused警告关闭、Rc浅快照子面修复；F-822-R11-01(P1)Clone移除字节fuel，真实双门执行4B/4096B克隆增量均5步；F-822-R11-02(P1)helper把segment累计耗时与剩余墙比导致双扣，fresh helper剩余墙0仍成功。合同内必修不批准延期；[报告/反例/关闭oracle](attachments/822/review-r11/report.md)。T03/04/06重开executing4/9，merge-owned统一门pending。

### PLAN-852 review R3 — daily receipt consumer consistency (2026-10-26)

R2 original counterexamples closed: actual compiler identity, malformed array/root samples, scratch identity-failure cleanup and formatting. F-852-R3-01(P2) remains in-contract: unknown produced_by nested field rejected by Rust but accepted as STRICTLY valid by daily PS5.1 snapshot; typed/key-set consistency needs shared-invariant closure. Owner=852 T-03/T-06; SD-02 old identity paragraph/comments must align. Preserve closed T-04/T-05 and unchanged oracle/lifecycle evidence. Reproducer and minimal scope: [R3 report](attachments/852/review-r3/report.md). Not waived as downstream M1 capability debt; no full-tier replay required during repair.
### PLAN-852 review R4 — strict scalar types (2026-10-26)

R3 produced_by original replay now rejects in both consumers. F-852-R4-01(P2), same typed-schema invariant: case/module single-element arrays rejected by Rust but accepted by daily snapshot as STRICTLY valid; PowerShell -cne collection filtering bypasses missing scalar string guards. Owner852 T-03/T-06; SD-02 resource text and BUILD_TOOLCHAIN_IDENTITY comment still stale despite closure claim. Preserve prior identity/cleanup/stream/oracle closures. [R4 report/replay](attachments/852/review-r4/report.md). In-contract blocker, not downstream M1 capability debt.- 2026-10-26 PLAN-822 R12：受审90074e87f，R11字节fuel/墙坐标两项独立关闭，clone12控绿；F-822-R12-01(P1，原集合集成遗漏) min_buffer_id/drop_owned_reverse对合法嵌套Variant递归，违反§5.1.6清理显式遍历；64层真管线绿证明可达，未声称栈溢出实测。合同内必修非可延期债；[报告/控制/关闭oracle](attachments/822/review-r12/report.md)。T03/04/06重开executing4/9，merge-owned统一门pending。

### Plan 841 r1（2026-10-26，R2受影响final needs_fix）

F841-R1-01 P1 **仍OPEN（旧例关闭、全不变量未闭）**：正式request工程入口Jet/Ark/Rust全部接受重复widget且写盘；compiler/SDK同名backend绿不覆盖tools生产入口。F841-R1-02/03 **CLOSED**：48层codec及181文件格式复证通过。新增F841-R2-01 P2 **OPEN（修复回归）**：手动codec只读合法前缀，追加garbage、{}、旧schema信封均被误收；完整JSON/合法空白对照具区分性。冻结lang a0473d515/UI a056dd601/Man ebfbb3790，重开T-02/T-05/T-06/T-08/T-09，executing4/12。work同树先补两轮final失败后的诊断/入口覆盖与失败出口映射，修全部finding与永久定向对照后提交复审；统一门仍merge-owned pending，无合入/归档/放行。[R2完整报告与复现](attachments/841/review-r2/review.md)。

### PLAN-852 review R5 closure (2026-10-26)

Status: R1～R4 in-contract review blockers CLOSED on reviewed_commit826e3472c04b4e20b5db7fea5e8c109d694eb2db (implementation d3b4fe90e). F-852-R4-01 original replay rejects in both consumers; independent shared production-validator matrix105 malformed controls reject+valid10 accept; Rust schema1pass; full valid snapshot97 checks/10 receipts pass. Prior compiler identity/cleanup/stream/implicit-certification findings retain verified closures. [R5 final report](attachments/852/review-r5/report.md), [frozen SD](attachments/852/review-r5/spec-delta-reviewed.md). Base layer final review pass; bare cargo t/actual surface merge gates and deposits still PENDING. Downstream M1 capability gaps remain open with original owners; this closure does not close M1.- 2026-10-26 PLAN-822 R13：受审5490d6678，R12正常/frame/替换值显式清理子面及深链/逆序/transfer控制绿；F-822-R13-01(P1，R12残余) helper-local部分clone输出/装配临时值在资源退出仍默认递归析构，独立同3072层256KiB/fuel5572触发STATUS_STACK_OVERFLOW；小partial/同深planning早拒/full成功对照绿。合同内必修不批准延期；[报告/反例/关闭oracle](attachments/822/review-r13/report.md)。T03/04/06重开executing4/9，merge-owned统一门pending。

### Plan 841 r1（2026-10-26，R3受影响final needs_fix）

F841-R1-01原无效数据/工具准入、F841-R2-01尾随JSON项 **CLOSED**，R1深度/格式保持CLOSED。新增 **F841-R3-01 P2 OPEN（修复回归，非获准延期债务）**：UI60011b302的共享file预检未建立导入recipe可见性，Vue full/incremental冷态合法named/wildcard样式报undefined variable；同源码原组件入口真实class成功、已装载状态工程成功，本地配方正常。冻结lang6892bad1a/UI60011b302/Manebfbb3790；重开T-05/T-08/T-09，executing6/12。原工具反例1/原compiler-codec-Core probe5/tools永久4/codec9通过，新兼容2测试失败，8触面fmt通过。work同树修正确源文件导入上下文与永久cold控制、保留无效拒绝后提交复审；整档仍merge-owned pending，未合入/归档/放行。[R3报告与输入/关闭oracle](attachments/841/review-r3/review.md)。

- F-822-R14-01 (P1, PLAN-822 r5, fab5f492a): collections restore 未绑定载荷实际 types-fp 与请求缓存身份，合法异类型表可在旧键下执行；AC-06/V-08 合同内必修，非批准延期债。详 attachments/822/review-r14/report.md；T-05/T-06 重开。

- F-822-R15-01 (P1, PLAN-822 r5,14b6a9df2): collections restore 未绑定实际入口名/source_snapshot与请求，两个合法异身份载荷在旧键下执行。AC-06/V-08合同内必修，非批准延期债；见 attachments/822/review-r15/report.md。

### Plan 841 r1（2026-10-27，R4受影响final pass，merge门pending）

F841-R3-01 **CLOSED**，R1/R2 findings保持CLOSED。冻结 lang `ecfa187f7` / UI `eb50ce679` / Man `ebfbb3790`：共享file/module预检在各自目录先prepare imports再parse/lower；cold local/named/wildcard full/incremental实际class、同名stale拒绝和恢复、主/子目录红蓝class控制均通过。独立4/tools6/recipe9/compiler3共22项定向全绿，本轮fmt/diff-check通过；无新增阻断。Plan reviewed10/12，T-10完成；裸cargo t及适用tv/tt/tu、完整发行/777/792与三仓实际交付、Specs-ledger/归档/guard仍merge-owned pending。未合入或放行U841；历史OPEN均以本记录的修订绑定关闭为准。[R4报告与证据适用范围](attachments/841/review-r4/review.md)。

- F-822-R16-01 (P1, PLAN-822 r5,f1d31632b): collections恢复未绑定实际profile/wire，合法core-i32 AVAB在collections封套/键下执行；AC-06/V-08/09合同内必修，非延期债。见 attachments/822/review-r16/report.md。

- F-822-R17-01 (P1,PLAN-822 r5,a26b8e71c): AC-09/V-13子case3的新增集合layout/host授权事实变化正反控缺证，签名与body测试不等于全轴覆盖；合同内必需验收，非批准延期债。T-09/T-06重开，见 attachments/822/review-r17/report.md。

- F-822-R18-01 (P1,PLAN-822 r5,7de289d47): 授权撤销只核submitted，carried受限函数仍随新候选执行/安装；AC-09/V-13合同内必修，R17完整关闭仍partial，非批准延期债。见 attachments/822/review-r18/report.md。


## PLAN-841 R5 — F841-R5-01 (OPEN, P2, acceptance blocker)

The accepted compound props `[[.source]]` and `[{inner: .source}]` keep a borrowed nested VmRef without queue/replayed-container ownership. Real parser/lowering/view build accepts both and queues Child Init; replacing the parent's source field then forces collection of the still-referenced object. Direct-array control passes. This is not accepted deferred debt or approval to narrow nested input support. [Finding and replay](attachments/841/review-r5/finding-F841-R5-01.md); [review](attachments/841/review-r5/review.md). Original G04 graph/direct-ref examples now pass, but shared lifetime invariant remains partial. Plan executing6/12; work must fix full producer/container lifetime then obtain affected review. Unified gates remain merge-owned pending.

### B855-FEATURE-01 — AV corpus optional dependency boundary (2026-10-27)

Main batch7f966bfa3 language listing failed with24 E0432/E0433 in821/827 test modules;822 insertion displaced existing cfg. Zero tests ran; UI/tt/tb not reached. Fix-forward [PLAN-858 Phase 2](858-autographics-m2-game-samples-and-api-gaps.md); evidence [build](attachments/855/batch-r1/language-build.log.txt). Last complete green remains850; retry required. No855 graphics source attribution or rollback.


### PLAN-841 R6 — F841-R5-01 CLOSED（2026-10-27，受影响final pass）

冻结 lang `ecc2f54a7ada58cd5cd015a9f21bea48debb4284` / UI `bfad5149f8f1d1981465d06d759e95cc8127ab75` / Man `6330ce00e594c99a4ef0a931dc85137ac47474fb`。实际递归Array/Object属性由快照逐边持有，重播逐层物化为ListData/ObjectData并配平最后释放；原两败例与直接对照、混合Init/视图读取、Failed后共享别名与所有中间容器回收均通过。18个具名定向行为测试全绿（原producer重播与永久控制有重叠），无新增合同内阻断。历史R5 OPEN保留为旧基线诊断，以本次修订绑定关闭为准；[R6报告与完整边界](attachments/841/review-r6/review.md)。Plan reviewed10/12，三实施树clean；裸t与适用tv/tt/tu、UI/Man自有门、冻结777/792/发行/三仓合入及Specs-ledger/归档/guard仍merge-owned pending，未宣称U841。

### PLAN-824 final review R1 (2026-10-27, in-contract blockers)

F-824-R1-01/02/03: portable叶类型与payload不匹配、恢复未验证完整当前类型/空容器名义依赖、Dyn类型DAG展开绕过工作/临时内存预算。均为合同内阻塞，不可记债豁免。实施基线2093675731fb1fe1b9aaa7291cdbbdee672bf9b5；可重放输入、预期/实际、合法对照和最小修复复验范围见 [R1](attachments/824/review-r1/review.md)。现有25例定向测试绿但漏反例；test target另有unused import警告。责任Plan824 work，修齐提交后受影响面复审；merge-owned整档pending，未合入。


### PLAN-856 final review R1 (2026-10-27, in-contract blockers)

F-856-R1-01/02 (P2)：PixelDelta物理像素未归一到child逻辑像素（DPI2/80px预期zoom1.1、实际1.21）；连续导航在资源拒绝时取消无法恢复起始view/图像（cancel/blur/resize/after-upload同因）。冻结3c39a96d21346e06b5c0ebf93b6e80ec4e5bb7a2，合法控制和实际GPU读回反例见 [R1报告](attachments/856/review-r1/review.md) 与耐久replay。均是合同内待修复项，不是可记债豁免；Plan executing2/10，同树work修齐后受影响面复审，完整merge门pending，未合入。

2026-10-27 work修复提交4150a8bea：原反例与同因路径定向验证通过；合同内finding待独立affected final review确认，完整merge门仍pending。详见 [修复闭合](attachments/856/repair-r1/closure.md)。R1探针exe/PDB被重放脚本覆盖、旧audit二进制哈希失配，原输入/结果及其他证据未变，详见闭合记录。

2026-10-27 independent final R2：F-856-R1-01/02 CLOSED，冻结4150a8bea7b66aff9eca87a319d5cd1c6b4b50a7；[R2报告与受影响检查映射](attachments/856/review-r2/review.md)。原7输入/新独立9控、四个具名永久定向测试、当前OS20阶段与partial负控均通过，覆盖单次逻辑pixel换算、两类资源失败下快照取消/迟到输入/恢复呈现与下一次合法导航。462提交blob及consumer来源、125work/18repair证据hash核实；仅已披露R1 exe/PDB失配不再作原二进制凭证，其余原证据保留；新R2重建runner与输入/结果另存hash。无新增开放合同债；Plan reviewed7/10，完整merge门/规范沉淀/归档/guard清理仍pending，未合入。

### PLAN-858 final review R1 (2026-10-27, follow-on research risks)

受审 `a4812981e72df3d54ecb555dae5f77c3fabbd959`，研究合同 final pass，reviewed5/7；无合同内阻塞finding。后继风险候选：R858-D01，Kenney角色生成2D玩家/敌人帧的可辨识性与3D纹理/动画适配尚未制作验证；R858-D02，真实Auto CPU/managed/128节点与角色运动预算须先有界探针；R858-D03，正式派生manifest/包大小/离线搬迁和损坏恢复尚无产物或实测。责任为各后继功能合同，不预分配Plan号；不得据本研究宣称游戏或新服务交付。源字体附带通知与TTF保留名措辞不同，后继修改字体时保留核对两处原文；MIT在LICENSE、资产CC0在README，未来manifest按真实通知分列。Godot未知许可素材及FLA仍排除。证据与边界见 [R1报告](attachments/858/review-r1/review.md)，T-06/T-07规范沉淀/归档/guard清理仍merge-owned pending。

### PLAN-858 Phase 2 final R1 (2026-10-27)
受审 f098e8d707c4774e0c5a2f7dc459c9065e515488，r2 final pass；无新增阻塞finding/债务。B855-FEATURE-01 的821/827独立feature边界经book无开关编译、14/14实际定向测试及历史逐cfg撤销负控核实恢复；完整批量门尚未执行，覆盖锚仍850，不能标记全局回归已恢复。T-11/AC-11/V-08仍merge-owned pending。详[复审报告](attachments/858/review-phase2-r1/review.md)。


### PLAN-824 final repair review R2 (2026-10-27)

F-824-R1-01/02及unused import已在6a68240e89bdfd141ecfb893f83c7718bf503056关闭。F-824-R1-03仍为合同内P1：节点上限未保护临时类型字节，16011B合法ABC展开至少38796208B仍成功/peak240B；1026类型节点的portable freeze/unfreeze取消回调均0次且成功。[R2报告/重放](attachments/824/review-r2/review.md)。原17层反例已正确拒绝，不等于不变量闭合。责任824 work；补实际诊断/覆盖调整后修齐、提交、受影响面复审，不可作为债务豁免合入。merge-owned整档pending。

### M841-KNOWN-FLAKE-01 — plan492 金丝雀恢复段整档负载 flake（PLAN-841 merge-r2 登记，2026-10-27）

`pkg_canary_undefined_var_kills_bar_init` 的 :460 修复恢复断言（recovered 36 vs healthy 44 MouseArea）在同冻结提交（UI 4903bef）整档 ui-t 下 1/4 频率红（A2/a4/a5 过、A3 红）；隔离与 2 并发（与 plan437 gallery 同跑 6 轮）恒绿。A3 失败运行内三个 parked Init 全部 slice-resumed to completion、无任何 `[VM-INIT] FAILED`/resume FAILED 日志——所有 Init 终态 Done 而 dump 少约一图带面，指向渲染/重播物化面的负载敏感非确定性，无产品失败证据；金丝雀核心负控语义（GATE-04 准入/Init 失败隔离、GATE-05 相位记账）在全部 4 跑与定向一致通过。:482 相位断言 4/4 全绿（GATE-05 修复生效）。证据：docs/plans/attachments/841/merge-r2/preexisting-reds-attribution.md（含 a2-a5 日志）。后续批量回归命中时按本债项路由；根因排查需带仪表整档复现。

### PLAN-824 final repair review R3 closure (2026-10-27)

F-824-R1-03在29b6eeea98d1b75e2ea18ea5f62eea96866e9d60关闭；F01/F02与warning关闭保留。[R3报告/原始重放/独立边界](attachments/824/review-r3/review.md)：长名临时数据分配前拒，1866拒/1867过，默认8MiB拒；类型取消轮询生效，24项受影响定向测试通过。无新的合同内债务；之前R1/R2开放记录保留历史但不再当前开放。Plan reviewed 10/11；merge-owned整档与823实际集成仍pending，本记录不证明已合入。

### Plan 857（2026-10-27，独立R1 needs_fix，合同内阻塞）

F-857-R1-01..05 OPEN，绑定 `ecf9939c5b2e369f9ce7d6ea25b0b66439bb7da6`：合法宽视野实际可见大对象拾取被绝对残差误拒；近/远裁剪外3D组仍暴露可触发手柄；非捕获按键release提前终止中/右键导航；原默认3D像素与856基线对照、855同条件性能/工作集对照尚未完成。前23个定向测试绿不抵消真实Host/GPU反例；原合同内阻塞，不能记债延后后放行。T-03..06重开、executing2/10，完整双端/AGP/native-owner-content门仍属merge pending。[复审报告及可重放反例](attachments/857/review-r1/review.md)。

### Plan 857（2026-10-27，独立R2 needs_fix，比较器合同内阻塞）

绑定 `e20b95e175f9184e13c00c78efa7b63349165276`。R1-01/02/03原反例与正控、R1-05性能证据复核通过；R1-04实际默认/Home正例成立，但新增 F-857-R2-01 OPEN：像素比较器在Home报告缺失或真实partial时仍exit 0，且错runner SHA仍exit 0并称重置相等。必需失败传播/冻结身份未闭合，不可记债延后放行；T-05/06重开、executing4/10。此前R1记录保留为历史。[独立R2报告](attachments/857/review-r2/review.md)；[两次未通过诊断](attachments/857/review-r2/diagnosis-r2.md)。

### Plan 857（2026-10-27，独立R3 needs_fix，身份链合同内阻塞）

绑定 `4d9fa8e8c4ad00f5c88d9d1c5be619f0c592b837`。R2原8负控及真实正控通过；F-857-R3-01/02 OPEN：两侧锁收据同时使用两个非锁文件仍通过且摘要误报；旧提交runner可被当前checkout收据误标为新提交并通过Home像素比较。实际两份Cargo.lock未更改，旧/新Rust源码不变亦不代替无证明的复用。T-05/06重开、executing4/10；完整双端/AGP/native-owner-content仍归merge pending。[独立R3报告](attachments/857/review-r3/review.md)；[三次诊断](attachments/857/review-r3/diagnosis-r3.md)。


### D-824-BATCH-20261027 — 批量回归失败延后处理（已解决 2026-10-28）

用户于 2026-10-27 明确同意将本轮全仓批量回归失败延迟到后续计划处理；当前后续计划编号和 owner 尚未指定。语言完整档 12 项、UI 完整档 9 项基线 ID 缺失，未运行两条完整档；tt 3562/3563（取消测试失败，根因待查），tb 3102/3102。原始输出和 ID 映射线索见 [824 批量报告](attachments/824/batch-r1/review.md)。不得将失败记为通过、删减基线或推定由 824/842 引入；后续需逐项核对迁移及断言、诊断取消失败，并按仓规重跑完整批量回归。最新完整成功覆盖点仍为 850；824 已合入，其独立清理问题另行跟踪。

**解决记录（2026-10-28，PLAN-858 收尾批量）**：三项均闭合。① 基线 ID 缺失——Plan 842 已提交 21 项测试迁移清单（`scripts/full-regression-migrations-841.json.txt`，41b1d5c72），本次批量驱动器守卫消费该清单后选择完整（language 3712 listed/3212 selected 含 4 新增 ID，ui-full 3135/3117 含新增 ID），零缺失零抑制；② 取消失败——`plan707_spike_cancel_gap_active_job_future_not_stopped` 在当日三整轮 tt（3571/3571×3）全绿，未复现，维持既有"偶发时序族"定性；③ 完整批量重跑——认证通过，冻结基线 `60e0105a0` 四腿 0 失败，覆盖锚 850→858。当日另两红为环境红（Hyper-V 动态保留段 3323-3422 吞 back-proxy 默认端口 3358 全回退窗，WSAEACCES），由 auto-ui `fix-back-proxy-port`（7095f53，L0）修复：占用/权限拒均可重试、窗口耗尽回退 OS 临时分配。批量回执见 `docs/plans/.last-batch-regression.json`。
- **P823-D01（低）**：managed-store GC 的锁文件安全清理仅有 Windows 实测；非 Windows 并发/水位行为未闭合（来源 PLAN-823 SD-08，spec: auto-ac/artifact-contract.md；关闭 oracle=非 Windows 平台并发 GC + 水位对照测试）。
- **P823-D02（低，范围外）**：master 根仓存在预存 rustfmt 漂移（auto-cache ~108 处、auto-lang ~29 处含 examples/a2r_step02.rs、auto-atom/auto-bindgen/auto-cosmic 等，2026-10-27 PLAN-823 合并门禁实测；823 触面文件全净）。候选 L0 卫生项统一 `cargo fmt` 收口。

## P843 结构残留与 844 候选（2026-10-28，PLAN-843 T-09 冻结）

来源：[PLAN-843 handoff](attachments/843/handoff.md) §4。全部为具名候选，未经消费者/重复性证明，归 844 处置：

- `crates/auto-lang-core/src/trans/rust/call_emit.rs::call_inner`（7439 行 if 链特型派发）——需逐块
  early-return 审计后方可安全切分；PLAN-843 算法保全约束下未动。
- stdlib.rs/http_server.rs/rust.rs 三入口残留（5679/4156/5960 生产行，注册派发面+次要域+内联测试）超
  T-01 自设 ≤3000/3500 目标，职责实拆成立（见 handoff §4 残留口径）。
- 844 真重复候选：HttpDefaults×server_model 应答构造族、engine 迭代器 7 型构造样板、native shim 与
  stdlib shim 的 str/math 域疑似双实现。

## PLAN-867 登记债（2026-10-28，work 阶段冻结 afc08a870+fix）

### D-867-TH — th 档（test-http-e2e）跨拆分双侧编译红（F-17）

PLAN-814 T-02 大迁移（afe0f9156，2026-10-20）把 vm/ffi/http_server 迁入 auto-lang-core 后，
其 `#[cfg(test)] pub(crate)` 项（spawn_outcome_reporter/stream_is_live 等）跨 crate 不可见，
plan730/781 的 e2e 内联 mod（`#[cfg(feature="test-http-e2e")]` 门内）自该提交起编译红——
钉定提交 464e2316b、见证树 72eb741e8、当前 master 三处同红；th 非任何批量/日常门成员，
红从未被观测。PLAN-867 处置：th 面在最后可编译提交 09a756e84 枚举为参考面
（`scripts/pre-split-universe/reference/`，144 selected），不入分母（拆分前后同态=既存红
非拆分致丢失，无测试 ID 被拆分丢失）；当前侧源码仍在。修复路径（另立 L1）：把 cfg(test)
辅助项改为 feature 门控 pub，或将两个 http e2e 测试文件迁入 auto-lang-core 同 crate。

### D-867-BASELINE-GAP — 批量档间隙内的基线退休脱同步（F-16，已通道化）

844 T-04 R-4/R-5/R-8/R-6（1159f058d，10-28 12:08）退役 850 冻结基线 7 个 language 必选
ID，晚于最后批量收据（860，同日 09:33）——tf 非逐计划门禁，下一次 /auto-plan:regress 将
在 language 腿基线校验红。PLAN-867 已建证据退休通道
`scripts/full-regression-retirements-844.json.txt`（orchestrator/closure 消费，850 文件
不动）并闭包记 RETIRED；后续有意退役必选 ID 一律走该通道（新清单按计划号命名），
避免批量间隙再藏同类脱同步。


### F-867-NEWRED-01 — launcher_pickcat 拆分窗口内确定性新增红（PLAN-867 T-07 阻塞，2026-10-28）

`auto-lang tests::plan503_tests::launcher_rewrite::launcher_pickcat_filters_results` 在冻结
组合（a0cbb1a21 系）三独立环境确定性红（nres=4 vs 断言 1）：lang-867 工作树、主检出
master、隔离全新 probe 组均复现；bisect 首恶提交 **1e4b2b315**「fix(ui): preserve
application identity across product directory renames」（AutoOS PLAN-050 稳定 ID；作者
日期 10-22、经合并落入拆分落盘窗口）；对照实验：钉定旧树 464e2316b 今日同输入 PASS。
机制界域：mock 清单 editor=1、真实 apps.manifest editor=0，实测 4 无合法数据源——尾四
项块匹配形态指向 B12 族字符串列表索引边界缺陷（该族 loader 测试在 1e4b2b315 分支的
solo 检出下静默 SKIP，故其交付时未观测）。修复属产品语义（app_registry 注入路径或 VM
列表读），超出 PLAN-867「仅验证设施」授权——等价出口（新增红=0）在修复+重跑
`tf --batch --frozen-trees` 前保持未达成。证据链：PLAN-867 attachments/867/red-baseline.md
§T-07。

## PLAN-876 指针（2026-10-28）

桌面入口迁 auto-os 后，该域的债与风险按 PLAN-876 裁定的归属登记在 auto-os
`docs/plans/KNOWN-DEBT-AND-RISKS.md`（本文件只留指针）：

- `OS876-APP-EXE`：4 个 app 声明 `desktop_exe` 但 clone 无产物（现降级解释态）。
- `OS876-SUBMODULE`：24 个 app 子模块工作区被清空（已恢复；根因待查）。
- `OS876-TERM-TICK`：auto-term `future_all/race` 复现——与本文件 **P723-D1**（L1224 旧记录）同源。
- `OS876-USE-DIAG`：widgets-gallery `use { package ... }` 解析失败（P-15/plan 664 线转派）。
- `OS876-DOC-SWEEP`：已 closed（2026-10-28，syslog README 为仓内跟踪文件，已改）。

### F-867-NEWRED-01 结案（2026-10-28 晚，PLAN-867 T-12 双侧对照再定性）

上条初判被推翻：双侧同法探针（钉定 464e2316b vs 冻结 7105b0cf3 前身）转储完全一致——
模型状态正确（apps_cats editor 仅 idx11、recent=[]）、ranked 4 行逐行相同（1 editor app
+ 3 quicklinks）。机制=launcher app.at 空查询分支 quicklinks 循环无分类过滤（ql_admit
默认 "1"），PickCat(editor) 忠实执行 nres=4；早期"钉定 PASS"与 bisect(1e4b2b315) 均为
环境态不稳定窗口的误判，以双侧对照为准。**新增红=0，等价出口达成**。oracle 已按声明
意图修正（apps-only 断言，7105b0cf3）。遗留观察（auto-os 产品侧，非本仓）：launcher
分类过滤下 quicklinks 是否应出列——mock ql_admit 默认放行使任意分类都附 3 个链接。

## 批回归环境敏感观察（2026-10-28，PLAN-875 merge 到期批）

- `auto-ui` ui-full leg：`plan811_media_runtime::shims::session_family_through_real_shims` —
  跨线程 populate 轮询（2s 截止，names 非空即断言内容）在并行负载下可观察到部分填充
  （只见 alpha-2x1.png 不见 rgb-1x1.png）。隔离重放 2×绿（单测+族 7/7）；PLAN-876 窗口
  改 session.rs/rqhost.rs 未触该测试。负载敏感竞态，非代码回归；后续批再遇先隔离重放。
- `auto-lang` tt：`plan716_supply::diff_window_census` 墙钟性能 oracle（窗口不得劣于全量）
  在并发 cargo 构建负载下 649ms vs 525ms 翻红；隔离重放 2×绿（单测+族 14/14）。
  墙钟 oracle 的负载敏感，非回归。同批 `ac_mn_probe_tests::mir_native_incremental_series_formal`
  报 ERROR_USER_MAPPED_FILE（跨进程文件映射冲突，temp 目录清理竞态）；族隔离 25/25 绿。

## Batch 2026-10-28 (PLAN-880 regress): language selection floor red — owner 869/870/872

- `run-full-regression.py tf --batch` fails closed at selection-integrity guards on master:
  language selection 3202 < frozen floor 3205 (`scripts/tier-selection-minimums.json.txt`,
  frozen PLAN-869 era) and ids-baseline missing=16/suppressed=16 (migrations map language→ui-full
  from PLAN-841/867-era moves; remaining gaps from the same window).
- Attribution: net -3 tests from the 869/870/872 landing window on master (auto-val value.rs
  retirement 79d26f041/68f6e3435, ace-m1 binding 20ef8bd4a, 872 probe reshuffle f976fe414) —
  PLAN-880's own language diff is docs-only (verified).
- Actual test health measured around the guard, single instance, all green:
  tf-language 3202/3202, tt 3569/3569, tb 3092/3092 (receipt
  `docs/plans/.last-batch-regression.json`, logs `plan-artifacts/plan-880/regress/`).
- Disposition needed (deliberate act, owning plans): either restore 3 test selections or lower the
  floor 3205→3202 with the reason recorded in the owning plan, then re-run
  `python scripts/run-full-regression.py tf --batch` for a fully-green batch receipt.

## PLAN-866（2026-10-29 review pass 时登记，非阻塞）

- **866-N1 (LOW)**：worker `resident-apply` 多候选循环遇 deferred 候选时重复消费队首同一候选至本步迭代耗尽（deferred 回插队首、链未推进恒 defer），后面的可安装候选顺延至下一次 apply 步。无正确性影响（不 commit/不 swap/候选不丢/理由可观察），H 语料不触发。改进方向：deferred 时 break 或 rotate 队列。
- **866-N2 (LOW)**：resident 延迟守卫的名字比较耦合 `d_` def-id 前缀构造约定（`FunctionCode::name` def-id 域 → `strip_prefix("d_")` → 源名域），该构造规则无独立单测锁定；fail-open 方向已有祖先帧负控兜底（退化即红）。

## PLAN-884（2026-10-29 work 冻结时登记，非阻塞）

- **884-N1 (MEDIUM)**：`trans/rust.rs` project/merged 两管线各自嵌套的 `collect_fn_param_types` 为**语义分叉双份**——merged 版额外收集 merge-mut 标志（`merge_mut_map` 臂），project 版以 `process_fn` 闭包重构同体逻辑。T-06 已统一 `collect_fn_spec_params`（逐字同）与 `collect_fn_str_params`（仅注释差）为 ast_scans.rs 单份；param_types 因分叉为载荷保持双份。改进方向：单份签名加 `merge_mut_map: Option<&mut _>` 参数，project 调用点传 None；需 merged 模式金样覆盖先行。
- **884-N2 (LOW)**：`vm/native.rs:1700-1706` PLAN-872 注释（"catalog math shims are overwritten by ffi/stdlib/math.rs"）描述的是**前史**——现行 native_catalog.rs 生成的 catalog 条目已直接绑定与 inventory 相同的纯 shim（fn 身份收敛），装配序 catalog↔inventory 互换实测行为中性（NC-2a/b 反控实录）。注释应更新为 fn 同一性事实，防后来者按旧注释推断序载荷。
- **884-N3 (LOW)**：`vm/ffi/stdlib.rs` 壳仍驻留混合域测试模块 `mod tests`（~600行，storage/http/task/str/ID-range 跨域断言）与 musk extern 注册尾段（~90行，跨模块 extern 族装配，`use crate::vm::ffi::musk_response_ctor::*` 就地）——T-04 有界决策：跨域测试支持与跨模块装配留在组合点，不强行归属单域。
- **884-N4 (INFO)**：`trans/rust/call_emit/` 主题拆分保留三处**审计定死码**逐字不删（B18 Bina 方法翻译实效死——parser 发 Dot 形；B20 Pattern B Dot 形死——B19 无条件终止；B23 module.Type 构造死——同因），按"不可达/尚无 oracle 块不能静默丢失"保持；若未来 call_inner 派发序重构须重新定可达性。

## PLAN-865 (2026-10-29 final review, non-blocking scope edges)

- **865-N1 (INFO)**: PLAN-865 deliberately rejects shared-mutable and recursive captures, and keeps async/cross-thread/persistent closure behavior outside r2. C-19 remains open if existing consumers need shared mutation; K06 records `gap:R5-O` and the capability matrix assigns that decision to R5-O. This does not block r2, whose contract requires named rejection. R5-O must inventory existing consumers and record the support contract or an evidence-based continued exclusion.
- **865-N2 (INFO)**: Collection-method HOF APIs such as `map/filter/reduce` remain outside r2 because they require library/method dispatch; §10 points to a future R3-H/stdlib slice. Defaults, variadics, and named function-item values also remain outside this closure delivery per C-11/C-18. Future planning must define those interfaces and their source-to-runtime acceptance oracles; closure parameter/return support does not imply their delivery.

## PLAN-898（2026-10-31 tm/tier 清退时登记，非阻塞）

- **898-N1 (INFO)**：`scripts/\`（字面反斜杠名目录，未跟踪）与 `docs/specs/\` 是历史退役脚本的本地垃圾堆，含 measure-first-wave/partition_policy/verify-* 等旧副本与对已删 ace-cargo.ps1 的唯一引用；因未跟踪不属本计划 git 面，建议本地维护时整体删除（删除前无 contained 唯一内容需抢救——同名文件在 scripts/ 正式位置均有现行版本或已随 898 删除）。
- **898-N2 (INFO)**：`scripts/test-governance/ace-cargo.ps1` 零静态消费者（唯一引用在 898-N1 垃圾堆），作为 896 过渡期 verify argv 手动适配器保留；若后续两周无手动使用记录可删。
- **898-N3 (INFO)**：主检出存在未跟踪草稿 `docs/plans/893-ace-test-framework-and-slow-case-attribution.md`（未提交，worktree 不可见），其验证面引用已删的 cargo tm；后续若激活 893 须先重基底到 `cargo t` 固定组范式。
- **898-N4 (INFO)**：`scripts/pre-split-universe/`、`split-closure.py`、`split-golden-ledger.py` 等 850/867 拆分账本工具随基线文件删除失去守恒对象，但属 867 归档证据链组成部分，保留不动；其语义记录在归档计划 867。
- **898-N5 (FIX-FORWARD，2026-10-31 复审登记)**：合并门三角化确认的 master 预存红（898 零新增）——编译红：`shim-metadata` lib/bin 测试 E0061（emit_pack 改 8 参、测试调用点 7 参）、`auto-gen` v02/v03 集成测试 E0433（dev-dep 缺 auto_lang、建议改 auto_gen 路径或补 dev-dep）、`auto-macros` value_macro_tests E0308、`auto-cache` lib 测试 E0063（ShimMethod 漏 trait_name 字段）；运行红：plan872_binding_table_json_matches_regeneration、plan884_provider_input_coverage::domain_dir_sources_all_covered、auto-api-gen plan734_tauri_fixture_matches_generator；daily 不覆盖的集成红：vue_capabilities×11、ui_snapshots×3、sys_natives_vm_tests、gallery_vue_golden（UI 测试族与计划 A"auto-lang 去 UI"迁出高度相关，建议随 A 一并处置）、http_e2e_back_proxy（网络 flaky 族，主检出同组两次跑 17↔19 红波动）；python：acc_inventory Qa02 分类。前三编译红为两行级修复，走 L0。
  - **PLAN-1014（2026-11-12）分项闭账**：`sys_natives_vm_tests` 红＝VM `ARRAY_LEN` 对 GET_FIELD 新入池 rc==1 字符串先放后读（清槽后读空→`p0.name.len()`=0），已修为先读后放+两例引擎回归（eb278ca79）；`plan884_provider_input_coverage` 红＝`trans/rust/{byte_lists,res_obs}.rs` 落库未入 Vm provider 指纹闭包，已补登记；`auto-macros` value_macro_tests E0308＝宏展开未随 `Value::Obj(Box<Obj>)` 装箱契约更新，已改走 `Value::obj`。其余分项（shim-metadata/auto-gen/auto-cache 编译红、plan872、auto-api-gen、UI 族、http flaky、acc_inventory）**不在 1014 触面，保持开放**。

## PLAN-900（2026-10-31 work 冻结时登记，非阻塞；均为 master 预存 parity 实证）

- **900-N1 (MEDIUM)**：`cargo t vm`/`cargo t a2r` 单组运行经治理包装器读 `scripts/test-governance/legacy-wrapper-contract.json`——该文件已被 PLAN-898（fa2a8287e）删除但 wrapper_bindings.py:55 仍引用，单组运行即 Errno 红（master 同错实证；组等价 nextest 直跑 vm 905/905、a2r 386/386 绿）。修复归测试治理面（898 后续或专项）。
- **900-N2 (MEDIUM)**：generated-ui-consumer 交付门（driver.py）在 master 与 plan-900 分支同点红：vendored auto-api-gen manifest 的 `../../../auto-web` 相对 path 越出交付根被显式拒绝（PLAN-890 后交付闭包检查收紧后暴露）。交付闭包 crate 的受管形态（path="../crates/<name>"）改造归交付/890 后续。
- **900-N3 (MEDIUM)——已关闭 2026-11-12，PLAN-1014（eb278ca79）**：根因＝宏展开仍生成 `Value::Obj(obj)` 而 Plan 566 Phase B 后变体要求 `Box<Obj>`；改走 `Value::obj` 构造 helper，auto-macros 全组 13/13 绿。
- **900-N4 (LOW)**：`auto-man/crates/auto-man/examples/rust-workspace` 存量样例不可从检出位置构建（成员 015-notes-back/ 目录缺失 + path 形态为交付落位快照）——master 同状；生成工程真实门=generated-ui-consumer driver（见 900-N2）。
- **900-N5 (INFO)**：UI 域已知红族随迁 auto-ui 侧登记：vue_capabilities×11、ui_snapshots×3（insta 快照内嵌 CARGO_MANIFEST_DIR 绝对路径——worktree 环境排除，源文件头注自证）、gallery_vue_golden（898-N5 基线原样）。auto-ui 侧 test 编档归该仓（计划 D 域）。
- **900-N6 (INFO)**：UI-host 独立夹具的 inventory 链接保留在 MSVC linker GC 下不保证（clipboard-provider ui-host 臂首轮实证红）——canonical 宿主范式=显式 `auto_ui_runtime::install_ui_host_capabilities()` bootstrap（auto-man 同款）；夹具与 host-assembly 已改显式式，进程期自注册收集点保留为兜底语义（install 单点内同幂等）。
- **900-N7 (LOW)**：裸 worktree 单仓构建仍需 auto-web 兄弟仓（auto-lang-core→auto-web-contract path 边，预存非 auto-ui）——Design 52 §2.1"无需组内兄弟仓"完整不变量待 auto-web 边收口（另行计划）；本计划已解除 auto-ui 兄弟依赖（bare probe + 仅 auto-web 兄弟实证 check 绿）。

## D-891-A typed 侧显式 I/O 故障注入负例(非阻塞改进)

- owner: auto-lang/ACE;来源 PLAN-891 final review #2 coverage boundary。
- 现状:typed 通道的有界 I/O/树回收/超时行为由 ace-core 执行器既有测试
  (cap/deadline/contain)与 admit_frame_and_exit 的帧-退出一致性共同保证;
  未再上层注入子PE不读输入/部分写等端到端故障样本。
- 关闭条件:当执行器或 typed runner 行为变更时,补 typed 端到端 I/O 故障
  注入负例;无变更则按需补强,不阻塞任何交付。

## D-899-A 三个ACE测试硬读去跟踪的attachments文件（结构性，新worktree必红）

- owner: 测试owner（ace-abi/ace-semantics-store conformance）+ attachments去跟踪
  裁定后续；来源 PLAN-899 final review（T-04 冻结门暴露，同身份归属具名）。
- 现状:`ace-abi` binding.rs:64 读 `docs/plans/attachments/797/semref-retirement-receipt.md`；
  `ace-semantics-store` sema_boundary_audit.rs:208/278 读 `docs/plans/attachments/796/
  contract-decision.md`。两文件随2026-10-31整目录去跟踪仅存主检出磁盘（已核实797/796
  均在主检出），主检出跑绿、任何新worktree/CI检出必红（os error 3）。
- 关闭条件:测试改为读canonical docs/specs 或将冻结常量/收据断言内嵌测试
  （不改历史证据本身）；或attachments裁定给出替代消费合同。关闭前
  `cargo t ace`（ace-workspace组）在新树上预期恰好这3个具名红。
- 附带（同类观察）:reuse_obligations_run_green_via_original_suites 在全workspace
  nextest并行下观察到一次flake（exit 2/25.3s；串行 --test-threads=1 重放绿23.7s），
  环境归因在案；再发则按并发spawn边界立案。

## PLAN-906 登记（2026-11-01）

- **D-906-1 发行分布门既有破损（owner: Web，Plan 901 谱系）**：`auto-web/scripts/web-repository-distribution.py` 的源暂存腿 `web-install.py source` 在 web 解析图含 `vendor/autodown-test-parser`（PLAN-901 起 auto-test-case 常驻→lang 仓 vendor 路径依赖）时报 "unexpected local package layout"——自 901 起未再整跑过该门；另 master web 检出 `cargo metadata --locked` 本身红（锁/清单漂移）。PLAN-906 复核中在 worktree 组内复现（log: plan-artifacts/plan-906/lang/distribution-gate.log，master 复现于 /tmp/p906-dist-master 尝试）。906 自身的发行面改动（web-install.py validate_packages owner 翻转、stage_source 位置派生 owner）为代码级验证，端到端待该门修复后由 Web owner 重验。关闭条件：Web owner 修复 stage_source 的 vendor 树处理与 web 锁漂移后整跑 distribution 门并出收据。
- **D-906-2 ui-full 3 项 iced layout 既有红（owner: UI）**：`auto-ui-runtime::ui::iced::layout_tests::{desktop_surface_z_slot_window_covers_icons,p625_uigallery_sidebar_pills_visible,popover_modal_centers_within_clipped_host}` 在 UI master a3df9e8 同命令确定性复现（PLAN-906 四仓门跑8 与隔离重放双证）。关闭条件：UI owner 修复后四仓门 ui-full 腿恢复 exit 0。
- **D-906-3 modularity-audit strict 既有红（治理）**：master 与 906 分支同判 fail 2 违例（auto-cache→auto-tool-execution 新增禁向边 + stale_baseline）。基线重采样属维护任务。 → **已关闭（PLAN-918 T-03/T-04，2026-11-03，见 PLAN-918 交付记录）**

## PLAN-910 登记（2026-11-02）

- **D-910-1 web-delivery-controls 既有 ERROR（owner: lang test-governance，Plan 890 谱系）**：`scripts/test-governance/web_delivery.py:129` 引用的 `execution_ids` 全仓无定义，`test_four_repository_fixed.FourOwnerControls.test_distribution_consumer_source_and_closure_controls` 走到 reused-execution 分支即 `NameError`；master 主检出 `python -I -m unittest scripts.test_four_repository_fixed.FourOwnerControls.test_distribution_consumer_source_and_closure_controls` 同判复现（PLAN-910 T-06）。本包未触碰该文件，固定组其余 12/13 过。关闭条件：实现 `execution_ids(raw)`（nextest 日志实际执行 ID 集）并与 `web-independent-tests/1` 收据口径核对后固定组绿。 → **已关闭（PLAN-918 T-02，2026-11-03，见 PLAN-918 交付记录）**
- **D-910-2 `auto build -d <dir> -r rust` 派发缺陷（owner: Man CLI）**：build 的 rust 分支以 `std::env::current_dir()` 判定 `src/front` 存在，`-d` 指向他处时静默走 pac/ninja 转译分支（"ninja: no work to do" exit 0），不进 rust_ui 生成（PLAN-910 V-01 实录）。关闭条件：rust 分支改用解析后的项目目录，并补 `-d` 的 UI 工程回归用例。
- **D-906-1 补记**：man-install 腿的同根因（PLAN-901 vendor 快照 crate 进 metadata 图）已由 PLAN-910 d823fdd 精确修复并实证（full --skip-build 安装 + 安装版 SDK 模式构建）；Web 发行门腿（web-repository-distribution / web 锁漂移）维持 Web owner 关闭条件，可复用同一映射/排除做法。



## 2026-11-02 拆分后治理接续（PLAN-918，仅规划）

- **D-910-1**：只读确认直接与reused receipt两路径均汇入未定义`execution_ids`；由[918](918-cross-repository-admission-and-boundary-closure.md)收口日志ID/原分母/源配置哈希准入及原控制。当前未修、未重跑门，不标closed。
- **D-906-3**：`auto-cache`按896规范使用std-only owned设施有据；旧域禁向规则需精确表达。baseline base_revision `9d96d0f7602aad96231b875d812b81683da04d10`本机不可解析（git对象检查exit128），config hash仍与记录相同，旧集合无该设施边。918先核全边/owner决策和窄设施准入，再干净提交重冻；本轮未运行strict/改基线，不把旧“2违例”当当前全量结论。
- Web **D-906-1**仍归Web，Man **D-910-2**仍归Man，UI布局/013-todo及真实OS事件沿各自合同；918控制门的绿不替代外仓产品/发行实际执行。031必要生成输入接线由031负责，双方按正式来源协调，不互等整线。

## PLAN-918 交付记录（2026-11-03）

- **D-910-1 已关闭（PLAN-918 T-02 + R1 修复）**：`scripts/test-governance/web_delivery.py` 恢复并加固
  `execution_ids`（890 谱系公共解析点：冻结 nextest PASS 行 → 唯一 binary+test 身份；重复/FAIL/
  未终态/畸形/ANSI/非法 UTF-8 行与 summary 不符精确拒绝，不 set 去重、不 summary 冒绿；PASS/FAIL
  行 8 空格缩进、Summary 5 空格缩进均容前导空白——独立复审 F-918-01/02 实证修正，真实缩进日志
  正反例入测试）。`cargo t web-delivery-controls` 13/13 PASS（原 12/13 + NameError）；直接与 reused
  两路径均达真实 ID/summary/源/config/log 哈希校验（V-01..V-03，真实格式 217 正例 accepted、
  失败运行正确拒绝）。落地候选 5a40437a5 + cff7e6182。
- **D-906-3 已关闭（PLAN-918 T-03/T-04）**：新增 `[[rules.facility_admission]]` 逐边精确设施
  准入（auto-cache→auto-tool-execution，normal/非 optional/member，require_std_only_closure），
  不是域重分类或 grandfather；旧锚 `9d96d0f7` 不可解析事实保留（git 对象检查 exit128，旧基线
  SHA256 4dccbb93… 记录在案），干净提交树重冻新锚 `87b02e2ea`（66 边，config_sha256 绑定）；
  strict 全绿且设施边具名 admitted，metadata --locked 66/66 无差异、双 observe payload 字节一致、
  提交 manifest 变更→stale_baseline 判红→revert→复绿。self-test 16/16（新增 v13 设施正反控）。
- Web **D-906-1**（vendor 暂存/锁漂移）仍归 Web，Man **D-910-2**（`-d` rust 派发）仍归 Man；
  UI 布局/013-todo 及真实 OS 事件沿各自合同。语言 consumer 与现 Web producer 的 ID 级对账差额
  （`web-independent-tests/1` 收据不携带执行 ID 集）已在 PLAN-918 §5.2/§10 记录，归 Web schema
  决定，本包未擅改 Web schema；031 必要生成输入接线由 031 负责，双方按正式来源协调，不互等整线。

## PLAN-916 final review repair candidates（2026-11-02）

- **R916-F01..F03（owner: plan-916 work）**：旧A2R准入未覆盖嵌套return、Expr::If move/immutable与Closure名称；仓外consumer三类均accepted。关闭条件：共享结构遍历+作用域/分支合并反例及合法控制通过，single/project父证据重绑。
- **R916-F04（owner: plan-916 work）**：任一Use/TaskDef使`allow_external=true`并跳过全部unknown-call检查，import下missing仍accepted。关闭条件：真实import/builtin/task可见域判定，import下missing拒绝且合法Rust/C/module消费者不回归。
- **R916-F05（owner: plan-916 work，第二次final review）**：`return if false { s.to(str) } else { "ok" }`仍accepted，直接Return检查未递归复合返回表达式。关闭条件：完整返回表达式树递归oracle+If/Block/项目路径反例与合法owned/view控制通过；repair commit前落实两次失败诊断检查点。
- 以上均为计划内needs_fix，不以外部债豁免；修复提交与受影响final review pass前不得merge。原始probe/log hash见PLAN-916 §9 round2/4。

## PLAN-916 到期批量回归归因（2026-11-02，run-ffy4jmss）

- **916自身（closed）**：`stream_next`被名称准入误拒，L0仅补`stream_next/stream_is_done/stream_close`，原失败测试与语义控制绿，落地`cf46948803034eefb205025fca23bcf0424c31cf`。
- **PLAN-007（owner: auto-media-core/fix-forward）——已关闭 2026-11-12，PLAN-1014（eb278ca79）**：根因=根 `.gitignore` 的 `*.json` 母规则吞掉了迁移清单（F-793-R1-01/PLAN-892 金样同缺陷类）。补真实七项 manifest（与 auto-ui PLAN-007 源逐字节一致，SHA256 核验 b09a719c…）并加 `.gitignore` 豁免行；`fixture_manifest` 及 auto-media-core 全组 54/54 绿。
- **PLAN-900/901（owner: 测试分组/fix-forward）——已关闭 2026-11-12，PLAN-1014（eb278ca79）**：`auto-lsp`失效注册退役（owner 入口=auto-ui `crates/auto-lsp`，实核存在）；`daily`/`integration`/`auto-lang-core` 三处枚举式 ACE 排除改为族式 `test_cases::(ac|abi::|sema::|ace_)`（与 ace-adapters 正向选择及 run_rust 守卫同构；@1005 收据只见 auto-lang-core 红、daily 因 all=false 未入批、integration 同未入批——1014 实证三处同漏，8 模块 61 例转移守恒：ace-adapters 发现 84 例全含、实跑 84/84 绿）；`infra-pilot-cli` 拆分为纯 Python legacy 组（2/2）+ 新显式 ACE 组 `infra-pilot-ace`（tools=case-parent/batch-av/av-regular source-bound 准备，8/8 零 skip，default-off regular worker 落 `target/test-tools/regular`）。auto-lang-core 1602/1602、infra-fixed 60/60、infra-ace-policy 11/11 复放收据在 PLAN-1014 §9。
- **auto-macros（owner: macros/fix-forward）**：`value_macro_tests.rs`四处`Box<Obj>` vs `Obj`编译错误。关闭条件：修宏展开/调用形态后auto-macros组绿。
- **sys_natives_vm（owner: sys natives/fix-forward）**：`test_sys_natives_vm`在第49行断言失败。关闭条件：定位实际native结果差异并恢复该测试；不归因916（非A2R路径）。
- **D-910-1已知项**：`execution_ids`未定义仍属既有治理债，非本次新增；沿918既定owner。

## PLAN-917 债务候选（2026-11-02 work 复审扫描）

- **同根双 `.mut` 前端未拒绝**：`f(x.mut, x.mut)` 在旧 A2R emit 路径不被前端拒绝，产物为
  `f(&mut x, &mut x)`（rustc E0499，不可编译）。owner=前端借用规则/916 准入缝；PLAN-917
  如实记录于支持矩阵，不在本包范围（不实现第二套准入）。关闭条件：前端对同根并发 `.mut`
  给出 typed 拒绝，或 916 缝认领。
- **T08 Auto trap 认证通道**：a2r 证据仅到「冻结 slice-oob 的 Rust panic 行为观察」，
  Auto trap（av.trap.str-index 级）认证仍缺受控 trap 通道；不得用 Rust panic 冒充。
  owner=M1 认证账。
- **PLAN-919 遗留A（owner: 源前端/fix-forward，探针实证）**：text/owned profile 的多参数函数中 \`move\` 参数核对错位一位——\`fn pick(move s Str, flag int)\` 被判 "parameter 1 does not declare move"（919 R01 源被迫用单参数 move 形）。关闭条件：修正 verify 的 arg/param 索引并加多参数 move 正反例；919 源不因本项改写。
- **PLAN-919 遗留B（owner: mn 复合前端，既有能力边界如实登记）**：collections source profile 不支持 record 字段赋值（\`place.field_path\` 前端拒绝）与 record \`.clone()\`；919 的 ac R01 源按支持域书写，不宣称该面。关闭条件：随 mn 复合前端扩面计划交付。
- **PLAN-919 顺带修复记录**：\`verify-ace-m1-852.ps1\` 构建行引用 901/896 已退役 \`test-cases\` feature（master 即红）与 \`scenario_assets\` 单对象限制——已在 919 修正（feature 移除、资产清单化），contract/source/acceptance 三 scope 复跑 PASS。


## 2026-11-03 PLAN-921 观察项（非本包写面）：904 套件 golden manifest 缺失

- 事实：a2r-hir-collections-904 全部 20 个 case.ad 声明 golden-*/manifest.json
  字节判 artifact，但磁盘与 git 均无这些文件（*.json 母规则吞没，892/902
  有豁免、904 无）。fresh clone 上 cargo t case-a2r-hir-collections-904
  必红（oracle 侧档缺失）。
- 归属：PLAN-904 域（921 侧未动其写面）；PLAN-921 的 921 套件已按同
  缺陷类登记豁免+入库 manifest goldens。
- 关闭条件：904 owner 冻结其 worker 实发 manifest 并补豁免+入库，或修订
  其 case.ad 声明。

## PLAN-924 work-stage records (2026-11-03)

- **M1 claim guard cites the cert axis** (1b789cc28): G-DEC-5's "fully
  green with valid evidence" is now enforced literally — a required cell
  with snapshot-only-cert-gap blocks `can_claim_m1` (16 such cells today).
  Strict strengthening; the R02/R05 ac backfill cannot sign M1. Review
  should confirm no verdict weakened (infra-ace-m1 mutation tests green).
- **923 seam-retry probe was vacuous** (fixed in ec2094c48): the runtime
  probe fixture's default body ended in ExitProcess(42) BEFORE the
  923 seam-retry/closure-state branches (dead code) — the 923 test
  `runtime_seam_snapshot_and_inprocess_retry_keep_atomicity` passed
  vacuously since its landing; also its frame count (1) leaked both place
  tokens' charges. Both repaired and re-verified green on this tree; the
  923 plan's historical receipts for that one test overstate — rerun
  evidence lives in PLAN-924 T-04.
- **mn_coll_abort missed idle text-metadata release** (fixed in f62a2da12):
  a trap after StrLen leaked 288 arena bytes (the normal last
  frame_leave releases it). 919's r06-style tests trapped before any
  StrLen, so the leak was invisible until the 924 V-12 leg.
- **Pre-existing compiler warnings (NOT 924's touch)**: ace-av 3
  (closures_fn_session env_layout/mix_u64, owned_session shell fields —
  913/896 era) and auto-lang-core 2 unused-doc-comments. Owners: their
  originating plans or the next health pass.

## 2026-11-04 生成交付后继（PLAN-930，仅规划）

UI036 archived10/10最终收据保留792-driver V04×2与V05a三项原红。静态确认driver V04仍硬编码dev-run/rust-workspace/dev-run，910真实成员已为basename-id8；由[930](930-generated-delivery-regression-and-source-boundary-closure.md)先实证当前输入/根因、保原main.rs同源/真实A-B tool义务，必要UI投影窄改归实际owner，不复制UI算法。另核当前语言L1/L2/正常审计与新固定控制；本轮未跑测试，不标closed。Tauri R-6、vue-render新渠道、Web D-906-1/ID集合schema、Man D-910-2及其他语法/ACE合同不纳自动关闭。

## PLAN-943 final review R1 (2026-11-05)

- **F-943-R1-01 / P1 / open / in-contract**：stdlib semantic validator对失败层仅可选native证据校验；删除`text.byte_length.native`并改returns int→float后，真实scan无CONTRACT_INVALID且VM fingerprint可用。list.length失败层的逻辑签名/mode也可任改而无逐操作验证等级。Owner：PLAN-943 work/T-02/T-03/T-05；关闭条件与合法控制见[943](archive/943-stdlib-semantic-contract-and-compatibility-inventory.md) §9独立final review R1。不得以记债替代修复/复审；现有6/6不覆盖证据删除组合。不要求修parser或新增泛型支持。

- **F-943-R1-01 / closed by independent final re-review R2 (2026-11-05)**：冻结`f05b28eadc2862cb1a6a0e0c1929bff3fac7bc06`。政策签名/所需native与真实ID核验堵住证据删除降级；候选明确policy_only_signature_unverified。独立合同族7/7及额外原版/合法alias、删除native/组合错返回、候选仅返回/仅mode漂移控制通过，关闭原要求失败；详见PLAN-943 §9 R2。merge-owned冻结stdlib完整并集与收尾仍pending，不由本债务闭环替代。

- **F-943-M1-02 / P1 / open / in-contract**：合入后收尾set对账发现native alias inventory误用每ID一个任意名称的tooltip反向表，实际别名分母随机漏列。Owner PLAN-943 work/T-03/T-05；须完整名称表+三别名/生产全集/排序永久守卫及独立affected review后闭环。见943 §9 merge checkpoint。

- **F-943-M1-02 / closed by independent affected final review R3 (2026-11-05)**：冻结`72ac9e7b341bd53de92cb53c9ecaf0716371a5a3`。完整registered_names替代有损id_to_name盘点；独立单ID三专属别名/生产全集/id/bound/producer/重复序列永久case1/1，加两新production接口集合与严格排序序列全等近邻通过。详见943 §9 R3；最终新冻结stdlib完整并集与归档清理仍pending。

- **PLAN-943 delivery**：两项finding均经独立复审关闭，最终149/149固定stdlib门通过；源码/Spec已落72ac9e7b，归档及清理状态以[归档Plan](archive/943-stdlib-semantic-contract-and-compatibility-inventory.md) §9实际收据为准。

### D-941-1 — HIR Rust certificate JSON序列化无效【已关闭 2026-11-06，PLAN-951交付 fec8a9602】

- **基线/复现**：`91968fd40`，现有`a2x-worker certify`完整actual与独立reference均为`value:42`且进程exit0，自报PASS；但生成的`case.cert.json`经标准JSON parser与941严格reader均拒（line36 column3）。文件SHA256 `63a49eab9a4d8f9a0cf9b1bc3ee7947dcf481a1beaf8f28ac91b51484f52c8ad`。C同行认证证书可解析，排除通用reader问题。
- **根因/触面**：`experimental/ace/crates/a2x-rust/src/cert.rs::CertDraft::to_json`的capabilities数组后缺逗号，末尾execution_config字段带尾逗号；共享scalar/record-text/collections。旧测试只核typed draft与字节稳定，未解析序列化输出。
- **owner/关闭条件**：HIR Rust cert producer独立修复流程（待授权，不预占号）；修正JSON标点，永久解析反例覆盖空/非空execution_config和capabilities，所属完整职责组及必要消费者通过；原worker重新实际完整认证，941 strict reader准入且C正控不退。941不得通过修补child文本/跳过证书关闭此债；旧38格legacy A2R认证仍独立保红。
- **证据/决策**：[PLAN-941 §9/§10](941-ace-m1-expanded-and-architecture-acceptance.md)；在途scope `D:/autostack/plan-artifacts/plan-941/`，finding包hash `4c61f09c3b78edcdf454a04129000e0f3abebb31ea0e21c8d02492885a65c8ca`；已记录最小修复范围，未实施producer修复。

D-941-1关闭补证：PLAN-951独立修复serializer，三schema/8组合真实JSON解析回归修前2红、修后2绿；实际Q4完整Rust/C认证及独立reference各42、严格reader与actual文件hash一致；冻结ace-a2x183/183通过，Spec已主线读回，归档清理6/6。951不改旧38格认证。详[归档951](archive/951-a2r-certificate-json-serialization.md) §9。


### D-950-1 — 旧bare S934地址的重复发布revision冲突（修复已交付PLAN-999，关闭待独立review）

PLAN-950工作实证：同一源body第二次请求仅临时facts.revision改变，旧ManagedStoreSink::put在同不可变S934 key下写不同payload会key conflict；这是旧地址recipe的生命周期字段问题。950模块producer明确使用新版本sq-module-page/1地址（读签名/negative版本摘要，revision规范0），沿原事实codec，不重解释旧键，不代表旧路径已修。owner=source-query旧ManagedStoreSink::put；关闭条件=旧recipe独立重复发布反例+合法读取/恢复对照，保持旧缓存读取合同的版本化修复并review。证据摘要在PLAN-950 §9，原材料按merge全删，无需要持有的原始输出。

PLAN-999（2026-11-09）按原关闭条件交付修复（commit `981c8ea85`，树codex/plan-999-dev）：公开`QueryHost<ManagedStoreSink>`同源连续prepare/commit修前反例实录（`plan-artifacts`证据折入999 §9）；sink现按完整键预读，facts除per-request revision外逐字段相等⇒幂等返回现存artifact id，真异内容仍走store硬Conflict；页codec v1字节不变、bare旧页原样可读、模块`sq-module-page/1`零触。永久回归=source-query `sq98/sq99`（重复发布幂等/同artifact/revision单调/跨进程重读/真Conflict保持；变异回退可复现原冲突串）。999关闭表见其§5.6材料②；**独立review通过前不记closed**。


### D-952-1 / F-952-01：共享子进程采集器owned-close竞态（2026-11-06，closed by PLAN-953）

owner=auto-tool-execution；PLAN-953 r2已交付65db88be2150991b9c3bbe79d527891fd6a7a27f：结束后新peek才可EOF；原始两流最后字节/最后I/O错误永久反例修前红修后绿，完整职责43/43无LEAK/残留，新950基面两个真实ACE消费者各1/1，canonical535cdafa3c393a06ceae0635dce506bb04577c304d7fc09565b699dde7b00fb4。953归档6/6、tree/branch/scope已清理，无hold。952两次历史空输出具体因果未冒确定，952仍须重基D953后重做完整ACE门；941原目标未完成。原确定性源码副本反例与首红记录见952 §9，原源码SHA c177b278f1d805d21c808054a847adde0bc830e1e24ad0db9b811ce8298e4e09。


### D-954-1 — Windows HTTP 路径验证移交 ACE

来源是 11 月 6 日 PLAN-950 触发的批量回归（覆盖 `6b6b191c3`）。
原 plan349/727 夹具直接插入 Windows TEMP 路径，`\runtime-temp` 的 `\r`
被解析为回车，4 项 HTTP 文件用例失败。普通 scratch 路径对照 12+3 通过。
2026-11-26 [PLAN-954](archive/954-batch-fixture-path-and-readiness.md) 授权收尾，移交给 ACE 网络标准库维护方，
以 [ACE HTTP 文件路径接替验收](../specs/stdlib/design/http-file-transfer.md#ace-http-文件路径接替验收)
中的四项真实文件结果关闭。目前待验，PLAN-1140 批次的 auto-lang 组未执行到这些用例。

### D-954-2 — auto-tool-execution 非拥有后代就绪证据（CLOSED，2026-12-13，PLAN-1351）

维护方为 auto-tool-execution。11 月 6 日批量回归中，
`deadline_covers_blocked_stdin_with_unowned_holder` 在原 250 ms 截止后，
等待 2 s 未见后代心跳。原样隔离重放 1/1 通过；11 月 26 日批量回归
auto-tool-execution 50/50 通过，含原例。首红原因仍未知。
同类失败再现时，核对创建、心跳、截止与退出时序。关闭时须实证写阻塞、非拥有后代
已启动且存活、实际退出，保留 250 ms 截止、运行耗时小于 1500 ms、2 s 心跳窗口和
原所有权断言。来源见 [PLAN-954](archive/954-batch-fixture-path-and-readiness.md)。
- **关闭记录（2026-12-13，PLAN-1351）**：根因是夹具前提与截止的竞态，不是生产缺陷。`run()` 的截止自 API 入口起算并覆盖进程创建，而场景要求根进程先派生出持 stdin 的后代；本机进程创建延迟在负载下成簇尖峰（真实组 4 线程探针 420 次：根 main 入口 p50 7 ms、p90 116 ms、最大 229 ms，API 最大 698 ms），截止先于后代存在而到期。生产路径三种情形都正确返回 `Timeout`，只是场景落空，随后 2 s 等不到首心跳。修复前原用例在真实组 4 线程 14 轮中红 2 轮。修复 `43a949a089`：Windows 改为两阶段——先在计时外经真实首心跳确认非拥有后代就绪且不是直接子进程，再对 `run()` 使用的同一组生产原语计时（`wait_deadline` 250 ms → `cancel_within` → 取消凭证）；写必须以 `ERROR_OPERATION_ABORTED`(995) 结束，对端关闭的 109/232 判负，后代在根被终止后必须继续心跳并自退。1 MiB、250 ms、<1500 ms、`DirectChildOnly`、后代 5 s 寿命与 6 s 自退等待不变；经 `run()` 的 `ExitKind::Timeout` 由 `deadline_covers_blocked_stdin_write` 与新增的根因见证覆盖（派生被延迟到截止之后时 `run()` 返回 `Timeout` 且后代永不存在）。两个负控与正例共用同一判据并被正确拒绝；去掉取消的变异使正例失败（写直到后代 5 s 寿命结束才以 109 解除）。修复后真实组 4 线程 74/74 轮全绿。两阶段写法经用户裁定，取代原先“不得把启动成本移出 API 计时”的约束。


### D-944-R1 — assembly batch诊断与取消缓存生命周期（CLOSED，PLAN-944 final re-review r2）

独立final review r1（plan revision2，e8cf62cbc1bda879bfc83e6f459dd4e746471f7f）发现F944-R1-01/P2：新AssemblyHost批路径签名漂移拒绝丢std模块与原byte7，返回合图byte34；F944-R1-02/P2：取消std.unused42→43候选后合法app.main7→8首次prepare重solve未改std并以unexpectedly produced拒绝，solver2而非1。owner=PLAN-944/source-query batch lifecycle；不是批准延期的债务，不可留到merge。最小输入、实际/预期、日志hash与共享原因见[PLAN-944 §9](archive/944-ace-stdlib-binding-assembly-and-cache.md)。关闭须原反例+同签名合法控制、取消/失败后不同owner首编辑零无关生产且下次真实恢复新态，affected independent review；不重复无关全量压力。原材料唯一scope/plan-944，最终摘要折Plan后merge全删，无原始材料hold。
PLAN-944 repair-r1工作修复提交e269f417895ffa09493fd42390d24ef336f503f4：F944-R1-01/02原反例重放绿、共享生命周期永久用例绿，待独立复审确认关闭；不作延期或merge豁免，证据见944 §9。

D-944-R1关闭补证：e269f417895ffa09493fd42390d24ef336f503f4的Arc缓存根事务与bound.locate已独立复审r2 pass；原两个Host反例std/7..13与cancel A→B首次delta1均绿，五失败分支/单体receipt兄弟路径及真实下一恢复8、旧42/7消费者均通过。实际输入/红绿日志hash、共享机制与适用边界见PLAN-944 §9；未批准延期，原r1红保留。当前仅七组merge门及实际交付清理pending，无原始材料hold。


### D-956-1 — auto-ui 既有原生前端/独立交付包检查红项（2026-11-06，未关闭）

- owner=auto-ui 原生前端生成器、交付包投影；与 Reader Vue + Rust API 执行路径不同。PLAN-956 不降低断言，不将这些红项计为PASS。
- 原生UI三个既有红：outlet_multi_route_loud_reject、test_bare_popover_point_anchor_codegen、test_display_family_codegen_arm_fixture。UI eff9ece3 基线与956候选逐项同红，生成码SHA分别0a34bee712c4a4d081ce2249c5b3b4044fb65686c2caa74848c5aa2204f9f9af、9bc95722c392358fcaabab9f0a1ed5daa67bce43b9dedbcea305ae049d964acf、9b13aa98c16899a3f3962e63711b8bab64742d8ff2c850fb894cea360eff596b。候选全compiler库1144PASS/3FAIL/2ignored；基线Rust子集77PASS/同3FAIL/2ignored。
- 独立delivery_crates_path_closure_is_complete：auto-lang-core path依赖experimental未入DELIVERY_CRATES/未投影剥除。956启动器串行58PASS/1FAIL/1ignored；未改UI eff9ece3归档+主线原样manifest副本的单项基线复现同一断言，排除本轮启动器修复引入。首次基线全跑缺组内兄弟路径而报环境红，不用作同因证明；具名manifest对照才有效。
- 另有5项启动器并发首红，串行原断言均PASS（共享进程环境变量干扰），测试隔离待owner处理。关闭条件：对应机制独立修复、原反例/完整owner职责门通过；详PLAN-956最终收据。无本任务功能延期/VM fallback。


### D-956-2 — VM native 嵌入多参数 helper 的参数错位（2026-11-06，未关闭）

- owner=VM call/codegen 与 native wrapper；当前只确定可复现边界，尚未归因到具体层。Reader新增时间时，将time.now_sec()直接作为record_json第11实参，VM导入虽返回ok但持久化book_id错写为source_hash，其余字段左移；Rust正确。改为先let imported_at=time.now_sec()再传入helper，46项VM同源API操作含重启/时钟/ID均通过。
- Reader按已有“实参先绑定局部”约定处理，已记录canonical real-library；不以此宣称修复VM通用嵌套native语义。关闭条件：语言侧最小化零参native嵌套/多参位置/前后表达式组合，独立修复并原始反例与普通函数/直接native正控通过；原始观察在PLAN-956 §9。该债不放宽本次Rust/VM实际业务值对拍。


### D-957-1 — auto-api-gen 发现阶段 rustc 崩溃历史记录

维护方为 Rust 构建与工具链。11 月 6 日 after956 批次中，rustc 1.98.0 编译
auto-lang-core 默认库时以 `0xc0000005 STATUS_ACCESS_VIOLATION` 退出，
auto-api-gen 未执行测试。11 月 8 日同组通过且未见原崩溃，11 月 26 日
现行批次 3/3 通过。根因仍未知。2026-11-26 用户确认
[PLAN-957](archive/957-batch-api-gen-rustc-crash-triage.md) 搁置归档，原始证据具名保留于
`D:/autostack/plan-artifacts/plan-957/`。同类编译器访问冲突复发时开后续调查，
用原 command、stderr、stdout 与 result 对照。

同轮另复现plan707_spike_cancel_gap_active_job_future_not_stopped旧RED705原信息；源码及async_http未改，精确用例已在上方D858解决记录中保有“偶发时序族”历史，不凭旧全绿销掉本轮红。原有媒体夹具、sys_natives、core ACE误选、macros E0308、LSP缺包、pilot legacy域红保持；主线周期收据完整列出，未确认新增产品回归。


### D-938-1 — PLAN-938 T-09 具名残余（2026-11-07，登记未关闭）

owner=auto-lang/auto-abi 资源面；PLAN-938 T-13 merge 时随 SD 沉淀一并核对。①parser scratch 沿原 FrontBudget::WORK_OWNED_64MIB 独立冻结预算（原更严帽，按设计非共享账户）；②SQLite WAL 超 namespace 准入 4096B 余量的极端增长未单测；③manifest 条目/CFn/诊断字符串等小工作元数据按 wire 量级登记、未逐字节准入；④namespace 准入在锁内按 space() 文件系统扫描读取——大库下为性能开口（正确性不受影响），未来可换增量索引；⑤8bw 两个并发变异（锁前陈旧读/锁不横跨 commit）在现有控制下不可观察——既有 staging-budget 排他锁+FS 计账已序块增长，横跨锁边际仅 commit 期 WAL，按保守正确性保留不宣称控制证明。

### D-938-2 — ace-native 固定组 30 分钟 wrapper 截止在高负载下截断（2026-11-07，登记未关闭）

owner=scripts/test-groups runner 预算；PLAN-938 8by 首证：组两跑均 exit124 deadline（首跑含冷编译），已执行 203/203 全绿+直接补跑 23 条全绿=226/226。属吞吐/环境非用例失败；关闭条件=组预算按实际负载校准或分组拆分。

### D-938-3 — plan827 测试向仓内 docs/reports 写副产物（2026-11-07，登记未关闭）

owner=plan827 测试；PLAN-938 8ca ace-av 全组跑后出现 docs/reports/plan827/incremental-raw*.json（跟踪文件被改+两个 PID 副本）。本次按可再生清理恢复；根因是测试输出路径未走 TEMP/统一 scope，关闭条件=plan827 测试输出迁移至受控目录。

### D-938-4 — ctool 测试改进程级 AUTOABI_MSVC_CL 环境变量（2026-11-07，影响收窄未关闭）

owner=auto-abi 测试隔离；ctool.rs:520 在测试中 set/remove 进程 env。PLAN-938 8bz 已为 source_crt/abi 模块加共享 ENV_LOCK（该包 libtest 并发竞态消除、48/48 并行绿）；ctool.rs 自身的 env 变更与其余 crate 读取方仍无锁。关闭条件=ctool 测试改用子进程注入或全仓共享 env 锁。

### D-960-1 — 934 事实页 PortableTy 不覆盖文本/记录类型，包通道无法走增量事实页（2026-11-07，候选）

owner=source-query 事实层（934/935 线）；`PortableTy` 仅 {Unit,I32,Bool}（47 处、`sq-module-page/1` 存储合同）。PLAN-960 包通道（text-record 域）改为直接跑同一 resolver/typecheck/emit/verify（无平行分析），增量证据由绑定账本 `binding_walks` 承担；无整函数事实复用。关闭条件=事实页类型集扩到 str/Str/char/record（含页 schema 版本与恢复核验），包通道回接 `bind_with_facts`。

### D-960-2 — native(mn) 端模块全局 cell 具名拒绝（2026-11-07，候选）

owner=ace-native；`lower.rs` 对 `GlobalGet/GlobalSet` 返回 "module global cells are outside the mn surface first cut"。PLAN-960 四端 Str 函数产品不含全局，V-08 的 store/diamond/回滚三项在 AV 端见证。关闭条件=cranelift 全局数据 + init 调用序接入 mn 驱动。

### D-939-AX-1 — 声明侧 mode/layout/clone/deleter 逐轴失效案例需新受审 provider manifest（2026-11-08，T-13/R-3 登记）

owner=PLAN-939 T-11 边界（§9 round 19）；冻结受审 provider manifest v1（header/table/contract 三钉）使 deck 侧不可编辑声明轴——逐轴独立失效案例（mode 切换/layout 变更/clone hook 增删/deleter 变更）需各自新受审 manifest（指纹周期：三 digest 重算+22 deck 再生成+父侧钉更新）。机制已由 provider 代际轴（bias/digest 互异/binding generation）与 digest 键精确失效（§5.5）佐证；CA-E 若需逐轴案例=新计划承接，939 矩阵按机制证据+具名边界交付。关闭条件=受审 manifest 多版本机制或 CA-E 逐轴计划落地。

### D-939-PERF-1 — ace-performance 全窗 62 测试超 30 分钟截止（2026-11-08，T-13/R-3 登记）

owner=fixed-tests owner（窗规模张力，非 939 引入——本包仅 +153s）；PLAN-939 T-12 冻结并集实证：窗在 30 分钟组截止到 21/62、零测试红（AV 战役单项 497s、`av_resources_32mib_product_random_read_and_churn`）。939/797/938 相关 performance 测试经 ace-abi 组（all()）与串行专项双绿。关闭条件=窗分组/截止预算重排（里程碑档单独时段或分组预算）。

### D-939-CE-1 — S01-CE 文本view源导出被事实签名词表与库装配器双向挡住（2026-11-08，**bridge 臂已关闭**，certify 臂随 D-960-1）

owner=T-11 H 窗口（2026-11-08 round 14 重路由：原 T-05 未覆盖，改由 T-11 的 S01..08 逐方向收口窗承接，复审 T-13 前落地或按复审裁定再路由）+ D-960-1 事实层；PLAN-939 T-03 批2 实证：(a) certify 路径（foreign+导出）在 source-query `produce_fn_sig`/catalog 拒绝 str 参数函数（`NonPortableType Builtin(Str)`——D-960-1 同一边界的导出方向影响面）；(b) bridge 路径（纯 Auto str 参数导出，937 source leg 语义）的库装配器 `ExportSpec` 仅 i32/bool。探针证据：str 参数（NUL 为数据）与 record 参数在 native 产品路径全编译运行绿（`ac-native build-source --source-profile text-record`，exit 99/21）；certify 侧 CE 接线（EntryPlan/ce 腿/独立 caller/reference 场景）已完整实现并驱动到该接缝后按零死码纪律回退。**bridge 臂已关闭（2026-11-08，T-11/goal round 19，commit 见 §9）**：`ExportLane` 词表（i32/bool/ViewText/RecConst/RecMut）+ 公共记录闭包发射（公共字段名/内部 `a2x_rec_*`+`f_` 前缀双表、cast 桥接）+ UTF-8 view 对 `(data,len)`→`a2x_str_view` marshalling + deck 语法 `profile text-record`/`caller <file>` + 资源导出 FnFact 携 ResourceSig（fallible 单 out、mut 车道 §5.3 atomic、noescape）+ 期望侧按资源逻辑形式拼写；S01/S02 CE 案例 `ace-ca-d3.ce-text-view`/`ce-record`（冷出版+暖 P0，手审 caller：NUL 为数据/多字节 scalar 计数跨全字节 span 证明、`_Static_assert` 布局断言、mut 回写、溢出 trap 失败原子性）。**certify 臂保持开放**：导出函数签名事实（source-query 词表）扩展仍属 D-960-1 关闭条件，939 不扩 934 冻结面。

### D-941-1 — plan872 绑定表 fingerprint 漂移未随 native 目录新增 regenerate（2026-11-08，已关闭）

owner=PLAN-941（multi-file dialog 能力线，commit 3920dd95a 2026-11-06 新增 NATIVE_ID_ENTRIES 条目 `auto.dialog.open_files`→9942）；批量回归 995 批（covered 69da2dea8）实证 `plan872_builtin_binding_probes::plan872_binding_table_json_matches_regeneration` 红——`scripts/builtin-binding-table.json` 的 registry_fingerprint（native_id_entries 规模）与再生成不一致。已证非 PLAN-995（红在 pristine b90c17dd1 复现，早于 995 代码；995 diff 零绑定注册面）。**已关闭（2026-11-08，941 第99轮）**：941 树 `ed3ddca7d` 以 `AUTO_LANG_872_EMIT_TABLE=1` 重冻结——diff 仅 `native_id_entries: 882→883`（`auto.dialog.open_files` 新唯一名，dup_name_ids 无变化）；同日经L0轻量路径（`fix-872-bindtable` worktree，cherry-pick后plan872 8/8绿、wt-guard clean、树/分支/组目录已清）以 ff 合入 master **`3d8f3dc64`**，master 侧红终闭；plan-941-dev 内同内容变更（`ed3ddca7d`）待最终merge自然收敛。

### D-992-1 — snapshot G02 观测器祖先链未在 runner PID 截断（2026-11-08，候选）

owner=ace-m1 验证脚本线（PLAN-992 终审 F-992-R1-01，info级）；`scripts/verify-ace-m1-852.ps1` snapshot scope 的 `Get-AncestorNames` 向上走全链不停在 runner：若该 scope 未来自 cargo 进程树内启动（现无此入口——文档入口为 `powershell -NoProfile` 直调，治理测试只跑 contract/acceptance），认证面 rustc 的链会含 cargo.exe 而被误分类 maintenance。关闭条件=祖先链walk到 runner PID 即停；当前不可利用，零gap守卫与can_claim_m1判据不受影响。

### D-993-1 — 嵌套写捕获无 Rc 降级（先存，2026-11-08 PLAN-993 T-01 探针实证）

owner=a2r 逃逸分析（Plan 419 §4.5 域）。事实：写捕获发生在**嵌套**闭包内层（外层闭包体内再定义内层闭包写同一绑定）时，`write_capture_names` 不登记该绑定——`var base` 保持 `let mut base: i64` 直值，外层 `move` 按值拷贝，内层改外层副本：编译过但语义背离 Auto 共享可变环境（探针 P993F：`outer(10)+base` 实跑 22，正确共享 cell 应为 42）。PLAN-993 H-05 只关闭外层写捕获×显式move的双move发射与自引用赋值重叠，嵌套降级缺口未修（超合同范围）。单层写捕获（K06/25_lifecycle 001/003/005/006/007）全部正确。关闭条件：逃逸分析穿透嵌套闭包登记写捕获并 Rc 降级，配套嵌套共享 cell 正反例（预期 outer(10)+base=42 形）。

### D-993-2 — case-ace-m1-a2r-emit-917 三检查先存红：a2r_std 头前导 vs 冻结金样（2026-11-08）【已关闭 2026-11-08，PLAN-994】

owner=PLAN-917 域（a2r_std 发射条件变化 vs 917 T-05 冻结金样）。事实：`case-ace-m1-a2r-emit-917` 组内 `ace.m1.a2r917.t08.single` / `t08.project` / `nb_slice_ok` 三检查红——actual 带 `// a2r Standard Library (from crate)` + `use a2r_std;` 前导而金样无（byte 37 起）。PLAN-993 以 base emitter（`eef2f3f21` 的 `expr_emit.rs`）同参复跑**同三红**，证非 993 引入（993 前已在 master 红；PLAN-814 搬迁时代 a2r_std 发射条件演化）。同组另 8 检查绿。关闭条件：917 owner 重审 a2r_std 前导的合法域并重冻结三金样（走其 G04 等价审阅），或修发射条件回归。993 未触 917 写面。
**关闭（2026-11-08，PLAN-994）**：根因实为 PLAN-956（764f454d1）将 `emit_str_slice_chars` 整体替换为 `a2r_std::str::str_slice` 字节域调用（设 a2r_std_used → 前导 + 发射体漂移）且未重冻 917 金样；994 恢复 917 冻结守卫块字符位形态（接收者 &绑定/双界各一次/越界 assert panic）后三检查回绿，917 金样字节未动（独立复审核验 closure 为真发射修复，见 docs/plans/archive/994-* §9 与 F-994-R1-03）。公共 a2r_std::str_slice 字节 API 对显式调用方不变。

### D-1001-R1 — cargo t daily 在 HEAD 003fa8816 红：auto_lang_core --lib 含 81 个 ACE 前缀测试（2026-11-10，**已关闭 2026-11-12，PLAN-1014**）

- 候选/owner：PLAN-901 feature 拍平/941 落地后继（auto-lang 治理）。
- 现象：PLAN-1001 T-04 重放实测，fixed-tests PLAN-901 legacy 域守卫正确拒绝（`ACE host tests leaked into a legacy group`）；清单在 plan-artifacts 归档前 t04/ntl-daily.json。源状态红，与缓存回收无关（源内测试名，构建缓存无法产生）。
- 关闭条件：test_cases::ac*/abi::/sema::/ace_* 等归位 ACE 域组或守卫白名单更新；daily 复绿并留收据。
- **关闭记录（2026-11-12）**：PLAN-1014 将 daily/integration/auto-lang-core 的枚举排除改为族式 `test_cases::(ac|abi::|sema::|ace_)`（守卫保持不弱化，V-03 注入复控仍拒）；转移义务经 ace-adapters 发现+实跑核守恒（84/84）；daily 在 1014 树复绿（2654 例，仅余 plan702 跨仓路径/plan707 负载时序两项环境归因，隔离重放绿，主检出正式门另行出收据）。收据：PLAN-1014 §9（eb278ca79）。

### D-1001-R2 — ace-workspace 5 持续源域红（golden drift/CRLF 类×3、ABI 合同×1、AV 清单×1）（2026-11-10，部分更新 2026-11-12：1 绿/4 红具名交接）

- 候选/owner：PLAN-1000（ACE M1 证据恢复）域；当前承接=PLAN-1013（facts 来源修复/冻结采证）。
- 现象：PLAN-1001 T-04 干净补跑 2831/2838；隔离重放 2 个预算/并发类转绿（环境归因），5 个持续红：certify_dry_run_b01、a2r_hir_first_case_green（golden drift in a2x_runtime.rs）、a2r_hir_worker_credential_pin、abi_recipe_binding_exclusivity（unknown ABI leg "z"）、av_source_inventory_denominators_replayable（examples/ui/015-notes scan-error）。产物由未变源码确定性再生成+git 跟踪零改动→与缓存治理无关。
- 关闭条件：随 PLAN-1000 的 M1 收口逐项闭红；或具名归档为 M1 已知未观测域。
- **PLAN-1014 T-01 复证更新（2026-11-12，HEAD 1169f1359 树内五项定向重放）**：`certify_dry_run_b01` **当前绿**（ace-a2x 具名复放 PASS——1000 归档后已修而未闭账的分项就此闭）。仍红四项各有当前形状：`a2r_hir_first_case_green`＝a2x-emit 产物字节差（a2x_runtime.rs first_diff@423 trap-enum/impl 区、manifest.json@477；多 case 同形）；`a2r_hir_worker_credential_pin`＝rust_lowering.rs:423 "matching pin passes" 断言失败；`abi_recipe_binding_exclusivity`＝ContractError unknown ABI leg "z" for abi/interop-v1（负例腿不被接受）；`av_source_inventory_denominators_replayable`＝AP-16 `examples/ui/015-notes/src/front/app.at` scan-err——该路径**仅存在于 auto-ui 仓**（两仓主检出+worktree 实核），语言单仓结构性不可能绿，属跨仓清单路径设计债。四项均 M1 required 关联、维持阻断，按 PLAN-1014 §5.4 交 1013（其 facts 准入/来源冻结范围）；1000 归档不代通过。

### D-1001-R3 — fixed-tests 执行租约在 guard 失败/崩溃路径不清理（2026-11-10，**已关闭 2026-11-12，PLAN-1014**）

- 候选/owner：auto-lang scripts/fixed-tests 维护者。
- 现象：PLAN-1001 期间两次 `target/test-groups/active` 陈旧残留（owner pid 已死），人工核死后清除；守卫 ValueError 路径未走清理。
- 关闭条件：runner 异常路径统一 finally 清租约+死 pid 自愈；补失败路径测试。
- **关闭记录（2026-11-12）**：PLAN-1014 重写 `execution_lease`：原子 mkdir 获取、owner 写入入 try 且失败回滚、finally 具名清理失败诊断；存量租约仅在本树归属+pid 确认死亡（tasklist 活性，复用 build_storage.process_alive）时经 rename 互斥+隔离区重验恢复，活/外树/不可读/未知内容一律保守拒绝。build_storage 消费者由"目录存在即拒"改验 pid 活性（死租约只读 inspect 放行）。7/7 生命周期探针（正常/死恢复/活拒/外树拒/不可读闭/未知拒/写失败回滚）+ 消费者活拒/死行探针全绿；收据 PLAN-1014 §9（eb278ca79）。


### D-1014-P988-BUDGET — plan988 compile-farm 测试越过 nextest slow-timeout 预算（2026-11-12 开放，CLOSED 2026-11-27 起失效，2026-12-13 PLAN-1351 结账）

- 候选/owner：测试预算治理 / auto-generation-core。
- 现象：PLAN-1014 正式 `cargo t all`（@82fc90f86，4524 例）中 `auto-generation-core::plan988_byte_consumers::plan988_source_bytes_compile_run_and_preserve_rejected_targets` 于 121.3s 被 slow-timeout（60s 警告/120s 终止）终结；**功能绿**——直跑串行 119.25s 全部子例断言 PASS。@1005 门内同预算下曾通过；本门总负载随 auto-lang-core 1602 例解封而增大，该编译农场测试天然贴预算边。
- 关闭条件：预算裁定（该具名测试的 slow-timeout override 或整体预算审议——属门配置变更，须 owner/用户裁定，不随单计划顺手改）或测试拆分/瘦身（auto-generation-core owner）。PLAN-1014 未改该测试与预算配置。
- **阶段裁定（2026-11-12，用户确认移至M2）**：列入M2公共测试成本/预算治理，owner仍为auto-generation-core/测试预算维护者。目前不是ACE M1/1013前置，不给1013新增修复phase；此项验证旧VM与Rust生成字节消费者，整项120秒测试超时不等同ACE M1自身周转预算失败。若后续证据显示共享路径影响M1 required，按实际影响恢复阻断；M1原required/独立审计/签前来源门不减少。
- **最新复测**：主线`d1ee64099`原配置正式`cargo t all`执行4524项，本测试120.1504676秒被time limit exceeded终止；收据提交`8a0d2101d`，见[回归收据](.last-batch-regression.json)。本轮未单跑、未调超时或改源码；历史119.25秒直跑功能绿不替代本次全量失败。状态仍OPEN，M2须保原样本/字节及拒绝后文件保全断言，以有界成本修复或明确预算裁定闭合，不能以skip/ignore/无依据NA消红。
- **关闭记录（2026-12-13，PLAN-1351）**：预算问题由 `722dfdcd5c`（PLAN-983 r23）把 `plan988_byte_consumers` 拆成五个语义族修复，组墙钟 106–118 s → 50.4 s；归档运行模式缺 rlib 由 `096acdebe2`（PLAN-985）修复。此后该文件验证的旧 VM 字节消费者随旧引擎删除：`7024416e1e`（PLAN-1317 物理删除）移除 `crates/auto-generation-core/tests/plan988_byte_consumers.rs`，现役代码树中已无该测试，预算约束失去对象。两个修复提交都在 master 与 `v0.6-M2` 内。结账依据是“已修复后被测对象退役”，不是放宽预算、skip 或 ignore。


### D-1014-P707-CANCEL — 旧VM HTTP managed job取消断言间歇失败（2026-11-12 开放，CLOSED 2026-12-13，PLAN-1351）

- owner：语言旧VM `async_http`取消/测试维护者。关联新引擎迁移时968/974的取消核验，但本轮不自动扩既有Plan任务/验收，也不以未来ACE替换代替旧producer实际关闭证据。
- 事实：`auto-lang::auto_lang$tests::plan707_spike_tests::plan707_spike_cancel_gap_active_job_future_not_stopped`在主线`d1ee64099`全量复测中2.1243835秒失败，`plan707_spike_tests.rs:66`报告cancel后job future仍被gate唤醒推进；与1014首轮`run-nzdol092`的同名测试/断言/消息一致。858及916批量历史已记录同族现象；历史全绿或“时序族”不豁免本轮红，生产取消竞态与测试时序责任尚未最终判根因。
- **阶段裁定（用户确认）**：列为M2旧VM兼容遗留修复，不单独阻ACE M1/1013。这是旧VM HTTP managed job链，不替代M1的ACE查询/编译候选/资源取消义务，后者仍由1013按原required验收；若共享故障路径实际影响M1，按证据恢复对应阻断。
- 关闭条件：先对齐取消合同和真实entered/cancel/gate/abort/late-result顺序，给区分性正反控；支持域内取消后不再推进、迟到结果丢弃、资源收敛成立，相关完整职责组与正式门验证有效。不得以增加sleep、删断言或忽略测试充修复。M2收口前有界修复交付或另有明确裁定；本轮仅记排期，未新建实施Plan/施工。
- 来源/保留：两项最新结果、源/配置/终态和具名材料持有均在[回归收据](.last-batch-regression.json)及`D:/autostack/plan-artifacts/batch-regression-1014-recheck-20261112-122027/`。全仓结果继续为`known-reds-only / gate_passed=false`，不改PASS/NA，也不改写1014原全绿验收尚未满足的历史。
- **关闭记录（2026-12-13，PLAN-1351）**：`20f1af3a00`（PLAN-983 r24）以 drop 观测把取消缺口用例改成确定性判据后落主。其后 `b37851956c`（PLAN-1277 Wave 3）按 1297 删除门移除 `crates/auto-lang/src/tests/plan707_spike_tests.rs`，`7024416e1e`（PLAN-1317）物理删除旧 VM，被测的旧 VM HTTP managed job 取消路径已不存在；该文件的 SSE 行为迁移为 `legacy_regression_parity_1297::p1297_http_sse_utf8_split_across_tcp_chunks`。修复提交在 master 与 `v0.6-M2` 内。现役引擎的取消语义由 `crates/av/tests/cases/deadline_cancel_1180.rs` 覆盖（`v03`/`v04` 截止与取消，6/6 通过），旧回归迁移面 `legacy_regression_parity_1297` 3/3 通过；实跑收据见 PLAN-1351 §9。


### D-1001-R4 — retention registry 未登记用户持有 fix-cache-governance-20261110（2026-11-10，开放）

- 候选/owner：治理收尾簿记（与 PLAN-1001 §4 陈述差异：registry 实无该条目，owner.json 内 status 仍 in-flight）。
- 现象：目录在盘 4 份审计材料；`.retention/policy.json` 六 scope+holds 均未列。保护行为不受影响（未列≠可删，工具 fail-closed 只认 holds/scopes）。
- 关闭条件：用户确认持有语义后补登记（path+owner+理由+关闭条件）或明确退役。

### D-1001-R5 — PATH 工具陈旧：auto-man target/debug/auto.exe 为 2026-11-05 构建，晚于其后 auto-man/auto-ui-tools/auto-lang 源变更（2026-11-10，开放）

- 候选/owner：auto-man/auto-ui 工具链刷新。
- 现象：旧工具下 013-todo 生成前端 38 个编译错误（E0428/E0425）；当前源重建后绿——工具/源偏斜非生成器缺陷。PLAN-1001 已在 scope 重建冻结工具（auto 6757a12f/auto-ui-tool 1d455b2e）完成研究。
- 关闭条件：PATH 工具按源刷新并回归 013-todo；或工具版本与源联动的刷新机制。

### D-1001-R6 — 本机无任何调试器，V-08 断点/局部变量能力未验证（2026-11-10，开放）

- 候选/owner：环境配置（cdb/windbg/lldb 任一）。
- 现象：PLAN-1001 行号 oracle 以 dbghelp 完成（三臂成员 main.rs:379 均可解析）；断点/变量按计划记"未验证"。用户裁定采用 C 后，依赖帧调试本就让位，此项紧迫性降低。
- 关闭条件：装任一调试器后对生成成员 exe 复测断点/变量并记录（或按裁定明确豁免）。

### D-1001-R7 — 调试策略裁定"采用 C"待落地（2026-11-10 用户裁定；**已关闭 2026-11-11，PLAN-1003 交付 auto-lang 11e1f1fd5 / auto-ui 393ea17c**）

- 候选/owner：[PLAN-1003 r1](archive/1003-generated-debug-policy-c-production.md)（生成器/默认配置、有效身份、迁移/回退；跨 auto-ui-tools/auto-generation-core/真实调用链）。2026-11-10仅认领，drafting0/10，债务保持OPEN，正式交付才关。
- 现象：PLAN-1001 研究实测 C=空间 −51.0%（11.71→5.13 GiB）、冷编 −31%、编辑 −52%、成员行号保留（oracle 证）、依赖帧无行号=裁定已知代价、Web 零差、迁移共存峰 17.01 GiB/回退 16.00 GiB。用户裁定采用 C；PLAN-1001 合同不含实施推广。
- 关闭条件：落地计划交付（生成 ws 默认注入成员 line-tables-only+依赖 debug=false，含迁移/共存处置与回归），并复测 013/002/chat/db 四入口。
- **关闭记录（2026-11-11）**：受管生成 ws 根 manifest 默认注入策略C（成员 line-tables-only + 非成员 debug=false），`AUTO_GENERATED_DEBUG_POLICY=full` 完整恢复、迁移/共存/整根回收与回归齐；002-counter/013-todo/auto-chat/auto-database 四入口复测通过；规范见 `docs/specs/repository-boundaries/generated-debug-policy-production.md`；证据见归档 PLAN-1003 §8/§9。


### PLAN-1003 复审R1登记的候选债（2026-11-11；均非1003引入，未在1003内修复）

- **D-1003-C1 — 792/930 driver V06 腿写入主检出缓存**：随包工具腿不钉 producer，scratch 位于 `D:/autostack` 下时上溯兄弟发现命中主检出，向 `<主检出>/target/generated-consumers/<ctx8>` 写入整闭包（1003 实测 4.642 GiB/9,677 文件）。owner：generated-ui-consumer driver。关闭：V06 腿显式钉 producer 或默认 scratch 移出主检出祖先，并加“主检出根零写入”断言。
- **D-1003-C2 — `shared_generation::backend_diagnostic_tests::reader_dynamic_json_nested_return_and_list_reuse_are_admitted` 负载下偶发红**：裸 `cargo test` 线程模式+并行构建负载下 1/15 复现，temp fixture 生产者发现命中他用例 fixture 的 `auto-lang`（缺 `stdlib/auto`）。owner：auto-generation-core 测试隔离。nextest 进程隔离下未见。
- **D-1003-C3 — auto-ui 基线红**：`rust_ui::tests::test_shell_pack_lib_freshness`（shell-pack 入库物过期，需 `regen_shell_pack`）；auto-ui-compiler `test_bare_popover_point_anchor_codegen`/`test_display_family_codegen_arm_fixture`。owner：auto-ui。
- **D-1003-C4 — rust 编译轨 `-q`/直连的验收可观测性缺口**：`run_native_client` 无 MCP 共位（仅 VM 轨 `run_dynamic_client` 有）；rust 直连臂 MCP `autoui_screenshot` 超时；013-todo `onenter` 经 MCP 键盘 Enter 未触发。owner：auto-ui runtime/验收通道。
- **D-1003-C5 — 桌面 RQ 下 002-counter 第三主题按钮（“切换明暗”）渲染为灰块**：保真观察，归 OS068 RQ 范畴核实。
- **D-1003-C6 — 交付有效调试值无永久控制**：移根包内成员/非成员实际 debuginfo 值仅有 1003 手工 `cargo build -v` 证据；`scripts/tests/test_generated_delivery_controls.py` 未扩展。owner：generated-delivery 控制。
- **D-1003-C7 — 安装 SDK producer 形态未随 1003 实测**：策略块写入与 producer 形态无关（同一 ensure），但 InstalledSdk 上下文（`<ws>/target`）未做真实构建取证。
- **D-1003-C8 — auto-man `Cargo.lock` 相对 auto-lang master 漂移**：组内构建会改写其锁（+38 行），表明主分支锁未随语言仓新增依赖更新。owner：auto-man。

### PLAN-962 复审登记的候选债（2026-11-12；962 交付内具名未闭项，非静默延后）

- **D-962-C1 — 位置式索引读 `xs[i]`（表达式位）**：~~CST stmt/postfix 列表分派按 FIRST 集提交备选，新头 token 的备选提交机制未定（裸 `hold` 同根因）。读面由 `.get(i)` 全覆盖（具名裁定）；写位 `xs[i] = v` 已交付。~~ **已关闭（PLAN-1082 T-01 复核，2026-11-20）**：裸读 `xs[i]`/链式 `m[0][1]` 经 964 postfix 索引步 + PLAN-1082 place/rvalue 面在普通 AV 链真实交付（canonical `av.parity.1082.bracket-read-write`/`nested-index-place` 绿；观察矩阵 O3/O16 实证）。原 FIRST 集机制担忧仅剩裸 `hold` 拼写一条，改为 D-962-C1a（owner 不变：后续 ACE 语法机制计划）。
- **D-962-C2 — 递归 Box 的 collections-unit 车道**：环类型表无法经 unit-split 不动点局部化（`unresolved type closure`）；AV 端执行 ✓、lowering（名称规范化+不透明门控两阶段）✓；native collections 发射车道需环形单元表示。owner：ACE native collections 单元分裂。关闭：unit-local 环表示（或按类型表整体驻留）落地并 emit 验证。
- **D-962-C3 — C provider 的 tuple 调用实参**：cl C2440（record ABI 传 const-rec 指针；ctor 临时需取址）。Rust provider 已过（单元⑥）。owner：a2x-c lower 临时物化。关闭：`sum((20,22))` 形经 cl 执行 42。
- **D-962-C4 — List 局部 use-after-move 不拒**：`k.move` 后 `k.get(1)` 在 collections 族编译通过（冻结既有行为，collections 面逐字节同态）；V-08 非法邻改用视图物化拒（执法中）。owner：collections resolve 所有权失效。关闭：`source.use-after-move`（或等价）落地且冻结面同步裁定。
- **D-962-C5 — 杂项诊断拼写**：grid 混列拒在 bind 层（dangling t_str）而非 `source.type-mismatch`；空数组字面量语法层拒（resolve 检查为纵深）；range 界需空格（affix-num 最长匹配）。owner：SD-01 后继 polish。

### PLAN-963 复审登记的候选债（2026-11-13；963 内具名未闭项，非静默延后）

- **D-963-C1 — 管道算子 `|>` 未实现（L-47「调用语义」含此形态）**：legacy 在 parser 期脱糖（`crates/auto-lang-core/src/parser/expressions.rs:562-590`：`expr |> .m(args)` → `expr.m(args)`、`expr |> .f` → `expr.f`，左结合，优先级在赋值之上比较之下，行首形态为显式续行，语义裁见 `docs/design/pipe-operator.md`）；ACE `grammars/auto-source.at` 与全部 crate 无 `PipeGt`/pipe（全库 grep 零命中）。owner：PLAN-963 T-08 后续（或 965 运算符面接管）。关闭：`x |> .m(y)` 与 `x |> .f` 两形态经四端真实运行各 1 正例 + 1 负控（`|>` 后非 `.` 具名拒）。
- **D-963-C2 — 「可变实参」在 AutoLang 无用户声明位拼写**：L-24 后继列写「默认/命名/可变实参」，但分母无对应行、legacy AST/parser 无 rest/variadic 参数，legacy 唯一「varargs」用例是 builtin `List.new(1,2,3,4,5)`（`crates/auto-lang/test/vm/13_collections/032_list_varargs`、`033_list_varargs_empty`，无类型参数）。ACE collections 的支持矩阵是显式 `List<T>.new()` + `push`（962 交付），故 963 侧无可实现面；963 只交付默认实参 + 命名实参（有真实四端证据）。owner：PLAN-962 collections 支持矩阵裁定者。关闭：962 owner 对 `List.new(a,b,c)` 形给出「支持」或「具名拒」的显式裁定并落控制。
- **D-963-C3 — 泛型约束属性拼写**：PLAN-1092 已关闭普通 AV 的 `#[with(T)]` 和 `#[with(T as Spec)]` 接面，实例化继续校验名义见证。963 窄面保原迁移拒绝。Rust trait 等独立发射合同由各目标 owner 接续。
- **D-963-C4 — 记录类型模块全局的 `.move` 转移**：`pub const ORIGIN Point<int> = Point { x: 40 }` 在 verify 被 `record param 0 requires a borrow argument` 拒——`module.global.set:<sym>` 伪签名只有借用形，owned 跨参转移（`.move` 实参与 MoveOwn 形参）未实现；native mn 亦不支持 module globals。owner：PLAN-960 模块面 follow-up。关闭：owned 记录常量声明与跨模块读取经 AV/mn 各 1 真实运行。
- **D-963-C5 — 默认实参的求值作用域边界（963 自定，legacy 无义务）**：默认值在**空局部作用域**解析（fail-closed 成 `source.undefined`），因此 `fn f(a int, b int = a)` 与引用模块全局的默认值不被接受；补位实参恒 `moved: false`，故 `move` 形参不能靠默认值满足（`parameter N of ... declares move but the argument is not marked .move`，`text_resources.rs:1434`）。legacy 的默认参数是 parser-only（VM 按全元数调用、从不填充），无行为 oracle 可继承。owner：963 T-08 后续（如语言需要前向可见参数默认值，须先定求值序规范）。关闭：规范给出默认值可见集（仅字面量/常量/全局）并补正反例；维持现状则需在 docs/specs 明写该边界。
- **D-963-C6 — ACE workspace 无 rustfmt 门禁，本计划 20 个触碰文件非 fmt-clean**：`cargo fmt --all --check`（`experimental/ace`）在 master 基线上已对 6 个未触碰文件报差异（如 `crates/a2r-actor-tests/tests/actor_parity.rs`、`a2r-std/src/sse.rs`），本计划新增/修改的 20 个文件（含 5 个新增测试文件）同样非 clean；本轮未统一格式化（格式改动会触发四组重跑且 ACE 无 fmt 门禁）。owner：ACE workspace 治理。关闭：`cargo fmt --all --check` 在 `experimental/ace` 全绿并加入组门禁。
- **D-964-C1 — `&&` 链 f-string 条件 lowering 边（PLAN-964，general-4 发现）**：`let ok = cond1 && cond2 && ...` 的 f-string 判断（多条件 `&&` 链）编译通过但 lowering 产出 `mir.uninitialized-read`（borrow-end token 边）；单独 `if` 形为规范语料（av/native 测试与 case 语料均用顺序 if）。owner：ACE lowering/verify 后续（若 `&&` 表达式值面被语言需要）。关闭：`&&` 表达式位 lowering 修复后把 f-string 语料改回链式并保持 42 oracle。
- **D-964-C2 — 冻结 §5 名 `av.dyn.unsupported` 与实际 `portable.unsupported`（PLAN-964 文档级差异）**：活外部值不可 portable freeze 的具名拒在 portable 命名空间以 `PortableError::Unsupported{category}`（code()="portable.unsupported"）落地；§5 冻结措辞写 `av.dyn.unsupported`。语义意图（具名拒、无静默通过）一致，仅码串命名空间不同。owner：PLAN-964 SD-INT-1026 落盘。关闭：docs/specs 落盘以实际码为准（已在 m2-dynamic.md 草稿修正）。
- **D-964-C3 — grid 单行异构列语义澄清（PLAN-964 测试校正暴露）**：`grid (a,b) { [1, "x"] }` 单行时每列一个单元格、列间异构**合法**（每列独立 List，规范 L-14「列内同型」）；962 期测试负控靠非 text 面 Str 字面量的偶然拒绝（dangling t_str）过关，Str 绑定合法化后暴露。负控已改为 `grid (a) { [1]; ["x"] }` 具名 `source.type-mismatch`。owner：PLAN-962 语义裁定者。关闭：如裁定 grid 需列间同型，补跨列统一检查；否则维持现状并保留 m2-dynamic.md 的语义注记。
- **D-963-C7 — 泛型局部类型注解与跨 profile 类型的诊断质量**（2026-11-13 复审实测）：instances lane 接受 `let p = Point<int> { x: 100, y: 200 }`（`crates/auto-lang/test/cases/ace-m2/generics/src/point300.at`），但**带类型实参的局部注解** `let b Box<int> = …` / `var xs List<int> = …` 退化为 `source.unsupported: locals must be initialized at declaration in this source profile`（文案与病因无关）；同一 lane 直接写内置 `List<int>.new()` 得 `source.syntax: expected expression, found 'int'`（`List` 非本 lane 模板，语料以 `source.syntax` 负控钉住）。owner：ACE 语法/投影诊断面。关闭：未知/跨 profile 泛型类型名给出专名诊断（如 `source.unknown-type` / `source.profile-type`），且局部泛型注解给出与病因一致的文案。

## PLAN-1041 债务候选与预存红登记（2026-11-14，final review）

### D-1041-GRAMMAR — 包装配面"比较以裸标识符结尾+`{`"具名构造歧义（P2）

包装配面（packages-modules/packages-ct）里 `if/for` 条件以裸标识符结尾后随 `{`
（如 `if wu >= staged {`）会被 pratt 的具名构造路径吃掉（`Ident { ... }`），整文件
解析失败且回退诊断误导（"`fn` is not part of this source profile"）。PLAN-1041 的
io.at 已把全部条件改写为字面量结尾并在源内注记（工作区
stdlib/auto/platform/io.at "NOTE: the condition deliberately ends in a literal"）。
根因在语法/pratt 消歧，非本包触面；owner 待语法面计划（966/1043 后继）裁定，
关闭case=包装配面 `if a >= b {` 原样解析通过且 io.at 恢复自然拼写。

### D-1041-MASTER-RED — master 既有 text.char-multi mojibake 家族 + 杀上限计时红（登记非本包）

PLAN-1041 组并集期间确认 master@76431e6b9 上多字节字符字面量（如 `'界'`）被逐
字节解码（`ç`/`ð` 首字节）导致 `text.char-multi` 拒绝：av_console_typed_symbols、
av_console_exact_source_bytes、native_console i32/bool/char/say、data_owned、
shadow871、av_closures_909（其中 4 例 git stash 隔离复验仍红；其余同签名归并）。
另有 semantics_protocol::abi_worker_overflow_then_hang 杀上限计时红（stash 复验
仍红）。疑与 967 F0 落地（4c1788a79）词法/CT 面相关；owner=967 跟进。PLAN-1041
交付不依赖这些用例（本包用例全绿）。

### D-1060-AUDIT — ACE 普通测试成本审计的具名发现承接（2026-11-14，PLAN-1060 r7）

来源：[1060 逐模块实测与判决](1060-ace-regular-test-latency-audit.md) §9（r1–r7 收据）与 §10。以下均为本包审计中定位、且**不属于本包 30 个改动文件面**的具名缺陷/风险；登记不等于延期或豁免，需各承接方取得真实反例/邻例、修复并独立 review 后关闭。

| 发现 | 优先级 | 证据分类/边界 | 主owner | 关闭条件 | 当前状态 |
|---|---|---|---|---|---|
| 1060-R1 CST 超线性拒绝 | P1 | `!(`/`-(` 未闭合深嵌套近指数：8/12/16/20/24 层 = 0.7ms/11ms/169ms/3.3s/10.9s（纯 `(`、`f(`、平衡括号、纯 `!` 链均线性 <50ms）；ace-source 单例 197.9–221.5s | 待建（core/CST） | 同探针 depth 24 降到线性量级，且 `source_cst_927::differential_corpus_all_profiles` 567/567 字节全等 | 技术未知/未修 |
| 1060-R2 真 cl 双腿认证面归属 | P1 | `a2c_scalar_semantics::c_full_corpus_true_chain` 55 用例 × 真 cl 双编译双运行 = 144–156s；规范 `a2c-hir-scalar-certification.md` 日常通道=spawn 零 | 待裁定（1060 §10 请求 2） | 认证腿按裁定归位（formal 或独立计划），日常仍由 `case-a2c-hir-scalar-921` 覆盖 | 待用户裁定 |
| 1060-R3 a2r/a2x golden 漂移 | P1 | `rust_lowering::a2r_hir_first_case_green`、`a2r_hir_worker_credential_pin` + `case-a2r-hir-record-text-902` 等 4 个 case 组；`a2x_runtime.rs` 首差 423、`manifest.json` 首差 473 | 待建 | 漂移定位并修复/更新 golden，两组转绿 | 既有红（两次运行逐秒一致） |
| 1060-R4 tr-native 陈旧断言 | P2 | `ace_m1_tr_native_suite_green` 断言 33 行 vs 实际 34 行（881 后 R07/R08 翻面） | 待建 | 断言与套件一致且保反控 | 既有红 |
| 1060-R5 closures suite 绿断言失效 | P2 | `ace_m1_closures_source_suite_green` Fail vs Pass | 待建 | 原因定位并修复/更新 | 既有红 |
| 1060-R6 ABI leg 合同错误 | P2 | `semantics_protocol::abi_recipe_binding_exclusivity`：`ContractError: unknown ABI leg "z"` | 待建 | 合同/测试一致 | 既有红 |
| 1060-R7 examples 陈旧路径 | P2 | `source::av_source_inventory_denominators_replayable` 扫 `examples/ui/015-notes/src/front/app.at`，该路径在当前树已不存在（UI 迁出 PLAN-900） | 待建 | 清单路径更新或迁出后清账 | 既有红 |
| 1060-R8 text-runtime 静态库链接 | P1 | `ace-text-conformance` 19 例 `rust-lld: error: undefined symbol: __CxxFrameHandler3` | 待建 | no_std staticlib 链接链修复 | 既有红 |
### D-967-T05 — PLAN-967 T-05 独立复审 findings 承接（2026-11-14，复审提交 fbe01e178）

来源：T-05 独立上下文复审（needs_fix）；完整 findings 表与逐 AC 证据映射见 [967 计划](967-ace-m2-host.md) §9 round-20 收据。登记不等于豁免；F1/F2/F5 需用户裁定走向（同树实现 vs 修订外移）。

| 发现 | 级别 | 摘要 | 处置 |
|---|---|---|---|
| F1 AC-INT-1026 | MAJOR | kwargs/receiver tag 帧未实现（T-09 冻结字段后 T-11/12 未接），V-INT-1026 无腿 | ✅ 已闭（43f2ecb76：p967.frame/1全链+独立provider+f0_int1026；scoped复审CLOSED@517920443） |
| F2 AC-LOAD | MAJOR | 1043 来源后缀/#in 装配的 FFI provider 消费腿未落（owner 链 T-03→T-12→T-04 断头） | ✅ 已闭（open_assembled_rs_provider_session+f0_load1043；scoped复审CLOSED） |
| F5 AC-ABI-COMPAT | MAJOR | V-ABI-TARGET/IFACE 运行准入矩阵、V-ABI-LIFE v1/v2 并存 leg 未交付；"归978"归因未被 §5 支持（B-06 只给 978 构建/分发） | ✅ 已闭（f0_abi_axes 3案：PE头交叉/冻结target拒/可选增量重准入/required破坏/v1v2并存+跨代具名拒绝；运行依赖轴按B-06正名归978；scoped复审CLOSED） |
| F3 测试卫生 | MAJOR | f0 系测试硬编码 plan-artifacts/plan-967/tests 作用域、无清理：实测 767 目录/7.6GB；merge 全删后下一跑即复活 | ✅ 967 侧已闭（fb1a4c265：Scope guard→OS temp+drop 清理；7.6GB+probe 已清扫）；source_foreign.rs（938 所有）仍写旧路径，归 938 跟进 |
| F4 日常道纪律 | MAJOR | f0/c_import E2E 在日常 ace-abi 组内 spawn rustc/cl/cargo（含 --release），与 2026-11-14 测试纪律的显式构建道要求冲突 | 部分✅：--release→dev、rustc去-O已闭（fb1a4c265，30/30绿）；"编译即被测行为 vs 显式构建道"的组结构裁定仍开放（涉固定组治理，待用户/后续裁定） |
| F6 GrantSet | MINOR | owner/grant 授权轴在 T-13/T-14 间孤儿化（收据具名后无人接） | 台账补名+归 F1 帧工作或独立关闭 |
| F7 fmt | MINOR | abi.rs:824 + f0_rich.rs 漂移 | ✅ 已修（631249d99） |
| F8 deck 证据 | MINOR | deck 组未在冻结提交重跑 | ✅ 已闭（case-ace-m2-f0-rust-967 PASS @631249d99） |
| F10 僵尸 rustc | NOTE | f0_async 测试挂起 rustc 10h | ✅ 已杀；挂起根因待 f0_async 基建侧跟进 |
| F11 cross pending | NOTE | 缺第二工具链时 early-return 记 PASS（仅台账约束） | 可选：改 skipped 语义 |

### D-966-T05 — PLAN-966 T-05 复审 findings 承接（2026-11-14，复审提交 9dc8d42fd）

来源：独立复审 `reviewer-966`（needs_fix，2 MAJOR + 8 MINOR）；findings 表见 [966 计划](archive/966-ace-m2-metaprogramming.md) §9「T-05 复审 findings」。RV-02/03/04/05/06/07/09/10 已同树修复（提交 ca3201da1）；RV-01 按具名缩窄处理。登记不等于豁免。

| 发现 | 级别 | 摘要 | owner | 关闭条件 | 状态 |
|---|---|---|---|---|---|
| RV-01 读取集型装配身份 | MINOR（具名限制） | 平台臂的未选**模块**是普通编译单元，其源进 units sha256 → 该模块 body 改动使本目标 input_hash 失效（"未选平台实现 body 变化不重编"仅对 provider 层成立，1043 ASM-04）。测试已改名 `p966_ct_identical_inputs_reuse_and_selected_change_invalidates` 并如实断言 | 1043（装配身份）/978（target 契约） | 身份改为按目标选择后的读集（未选模块只记存在性/不入 hash），并有真实跨目标复用证据 | 具名登记 |
| RV-08 SD-DENOM 缺失 | MINOR | 分母 L-35/L-36 仍写"平台条件未决、裁定前不得宣称支持"，与已交付 `#if/#is` 目标条件矛盾；SD 表无该行 | 966 merge（T-06） | merge 时按 §5「SD 落地锚点」新增 SD-DENOM 并更新 L-35/L-36 | 待 merge 落地 |
| F-966R2-04 arch/env/ABI 事实来源 | MINOR（记账） | `sys.arch`/`sys.env`/`sys.abi` 无显式目标输入，引用即 `source.cte.in-name` 具名拒（不静默默认）；本包只在 §5/AC-07 文本分账 978/967/979，未改 DAG | 978（target triple/SDK）、967（FFI/ABI）、979（配置面） | 显式 target arch/env/ABI 事实交付后扩面（含负控替换为正例 + Spec 更新） | 具名登记 |


### D-948-M2A — PLAN-948 M2-A 领域迁移差额与发行阻塞候选（2026-11-15，落地提交 18b926cc6）

来源：PLAN-948 T-01..T-05/T-08/T-09 调研及 T-06 独立复审（`874124d4-af56-43ef-ba36-51cc03b7de1e`），见 [948 计划](archive/948-stdlib-domain-migration-and-release-readiness.md) §9。

| 发现 | 级别 | 摘要 | owner | 关闭条件 | 状态 |
|---|---|---|---|---|---|
| D-948-01 开发仓绝对路径与本机耦合 | RELEASE-BLOCKER | `loader.rs:68,78` `CARGO_MANIFEST_DIR` 回退开发仓、`~/.auto/libs/stdlib` junction、`PATH` `auto` 指向陈旧 `auto-man/target/debug/auto.exe`、`auto-lang` 无 release/debug exe | 978 / 986 / OS064 | 洁净 `SCRUB` 仓外 CWD 与 `man-install.py` clean install/relocation/rollback 实跑通过 | 具名登记 |
| D-948-02 项目级 `use.rs`/`use.c` 拒绝 | MAJOR | `binding.rs:890-896` 仍拒项目级 `use.rs`，阻塞 `1041`/`946` `AV/C` 与 `AV/Rust` 路径 | 967 T-09+ | `967` 放行项目级 `use.c`/`use.rs` 并补全 `AV/C`/`AV/Rust` 实跑 | 具名登记 |
| D-948-03 `async.at` 句柄与 `try_recv` 语义 | MINOR | `spawn -> void` 无句柄/取消、`Sender`/`Receiver` 缺 `close`/`drop`、`try_recv` 混淆 `0` 与空 | 968 / 973 AC-08 | 补齐任务/通道生命周期 API 与 `0` vs empty 负控 | 具名登记 |
| D-948-04 `json.at` 命名漂移与 `json.rs.at` 坏 | MINOR | `json.at`（`JsonValue.type`）与 `038_json_encode_parse`（`Json.type_of`）命名漂移、`json.rs.at` `parse` P6 坏、typed `decode[T]` 擦除未实现 | 975 T-01/AC-02 | 冻结公开 JSON API、补全动态/typed 用例与独立 oracle | 具名登记（2026-11-24：动态 JSON 公共 API 已由 PLAN-1124 冻结为 `.kind()`/`.type_of()` 并有独立用例与 oracle；`json.rs.at` P6 与 typed `decode[T]` 反射仍开） |
| D-948-05 `UNEXEC-01..05` 未执行场景 | RELEASE-BLOCKER | 仓外 CWD、`man-install.py`、重定位、`web-install.py` 主题校验与完整 CAP（Design46 Gate A/B 未闭）仍 `pending` | 978 / 986 / 983 / Design46 C1-C3 | 对应后继在洁净环境实跑并记收据 | 具名登记 |

### D-979 — PLAN-979 A 切片已交付后的具名承接项（2026-11-15，非延期豁免；2026-11-16 全部关闭）

**当前交接以979 r11 / 980 r10 / 981 r13为准。** 用户本轮授权修订规划：保留979等待各owner正式交付后完整回验的裁定；960已归档不重开，原模块领域集成改由981/SOURCE原任务实际承接。下表全部开放项仍未实现/未验，本次不关闭债务、恢复目标或启动实施。**2026-11-16 更新**：980/DIALECT 已落主并经 979 核（V-11 UI 半 PASS）；979 已对 981/SOURCE 独立回验（`f94a29293` 轮 51 后）——V-09④/V-10/V-11/V-DETAIL-01 四行均通过（V-11 的 L04/AG-A 为具名范围外登记=AC-08 残留）；981 已于 2026-11-16 落主 `e352e462b` 并完成落主后复核（147/147、AV 3/3、A2R 2/2、678/678），本表四项**全部关闭**；V-11 的 L04/AG-A 为具名范围外登记=AC-08 残留，归 LANGUAGE/980。r10历史收据只证明其已验切片，不替本次新增交接或979整包验收。

来源：[979 A 切片 fold 收据](../plans/979-ace-m2-schema.md)（**2026-11-15 用户裁定：979 等待本表各 owner 交付后再组合收口，不得自行缩范围或以 A 表交付收档**）（master `06b4ab49f`）与 T-05 独立复审 pass（绑定 `50daa4ed1`）。组件面已验切片（typed 投影/场景脱糖/双后端真跑/拒绝面/身份）已合入；下列各项因**跨 plan 语义或产品 owner**未在本切片实现，逐项具名承接，不视为 979 已闭或可豁免：

| 项 | 优先级 | 证据分类/边界 | 主 owner Plan | 关闭条件 | 当前状态 |
|---|---|---|---|---|---|
| V-09④ 多模块 Node 工程 | P1 | 复用[960已交模块基础](archive/960-ace-m2-modules.md)；待模块图×领域前门组合，不是继续实施960 | [981/SOURCE](981-ace-m2-age.md) B-SOURCE-I/V/R生产IF-981-MODULE；979 T-03/T-08/T-04回验 | 逐模块Schema/CST/source map→共享绑定/唯一verify→AV与真实rustc后的A2R；两文件helper/Node、两实例2:1/N Tick独立oracle、私有/缺模块/环拒绝与恢复、正式来源；979补全V-09④ | **已独立回验 PASS（2026-11-16，绑定 981 `291f2b5cb`）**：AV 6/5、helper→16/15、A2R 6/16、模块换序/环/符号面；边界：A2R 仅实例 0 值。**已关闭（2026-11-16）**：落主 `e352e462b` 后 979 复核通过（147/147、AV 3/3、A2R 2/2、conformance 678/678）。 |
| V-10 越权/未声明实例引用 | P1 | 源级实例声明/可见性检查，不能用host下标越界替代 | [981/SOURCE](981-ace-m2-age.md)交IF-981-REF，LANGUAGE继承完整语义；979 T-03/T-08回验 | 同类型合法/未声明/不可见三例可区分，原模块/字段span；非法前无AV/A2R执行或新工件，修复后真跑；979核原V-10剩余项 | **已独立回验 PASS（2026-11-16，`291f2b5cb`）**：undeclared/invisible/not-a-node/ambiguous 四类具名互斥 + 原模块 span + 恢复；拒绝在编译期。**已关闭（2026-11-16）**：落主 `e352e462b` 后 979 复核通过。 |
| V-11 产品字段级覆盖清单 | P2 | 原通用判据已交，完整UI字段与AGE构造仍待可执行清单/适配；role级计数不代字段消费 | [980/DIALECT](980-ace-m2-autoui.md)交IF-980-FIELDS；[981/SOURCE](981-ace-m2-age.md)交IF-981-FIELDS；979 T-08/T-04回验 | 对完整AST/Spec双向对账，实际删必需映射、删清单行均红且合法近邻/恢复绿；原源/span/准入/产品owner与未闭格清楚；979完整V-11不缩 | **UI 字段半已核（2026-11-16）**：IF-980-FIELDS 落主（lang `3de0bea0b`/`46f4ac0ec`、ui `f864f33b`），979 独立审计 115 行/19 AST 字段/删行删映射反控全 PASS；**AGE 半已复核 PASS（2026-11-16，`f94a29293` 轮 51）**：12 行清单（含 `view-2d`/`view-3d`）、`AgeViewExit` 后缀判定、未知后缀 `source.age.view-suffix`、冻结键集+12 行删反控；L04/AG-A 在 `AGE_CONSTRUCTS_OUT_OF_SCOPE` 带 owner（981/LANGUAGE+966；980+981/LANGUAGE）=AC-08 残留。**已关闭（2026-11-16）**：落主 `e352e462b` 后 12 行审计 12/12 PASS；L04/AG-A 残留归 981/LANGUAGE+966 与 980+981/LANGUAGE。 |
| V-DETAIL-01 g01原源CPU投影 | P1 | 原完整模块/资源闭包的四图形/visibility及来源；原要求是CPU读取，不替GPU或完整游戏 | [981/SOURCE](981-ace-m2-age.md)交IF-981-ORIGINAL；979 T-02/T-03/T-08/T-04回验 | 原坐标/尺寸/颜色alpha/order/隐藏项逐项独立断言；改导入资源实际值变，错属性原文件span，恢复后成功；保原完整输入与源hash | **已独立回验 PASS（2026-11-16，`291f2b5cb`）**：四图形 CPU 值/颜色 alpha/声明序/`visible:false`/坏 kind 原 token/资源改值变/恢复；原件 hash 一致。**已关闭（2026-11-16）**：落主 `e352e462b` 后 979 复核通过。 |
| F11 三次解析 | P3 | 仅性能，无正确性影响 | 979 T-03 | 程序项解析一次；投影的 CST 解析是独立一遍 | **已闭（口径更正，N1）**：`7a91ed428` 使程序项只解析一次（隐藏名扫描与脱糖共用），但每次编译仍有「投影 CST 解析 + 程序项解析」两遍；不再声称"单次解析全闭" |
| F12 身份未含 input_hash/compat | P2 | `DomainIdentity{id,version,grammar}`；本切片无投影缓存，接入缓存时须并入 | 979 T-02 | 身份元组含 input_hash + 兼容配置并补负控 | **已闭**（`d74433a59`：元组补全 + 负控用例；缓存接入时可直接作键） |

### D-969 — PLAN-969 交付后的具名开放项（2026-11-15，随969 T-05复审登记）

来源：[969](969-ace-m2-facade.md)（E0切片+T-01..08全M2-A交付，T-05 pass@33eab5086）。非延期豁免，边界已在 §5/§9 冻结：

| 项 | 优先级 | 边界/关闭条件 | owner |
|---|---|---|---|
| AV argv/stdin 输入车道 | P2 | ACE门现具名拒 `ace.args/input-unsupported`；关闭=AV输入面+natives+门接入+正反例 | 后续语言侧Plan/970域 |
| F-E0R-05 撤权×在途run竞态 | P3 | E0同步单线程合同下无影响；关闭=async切片重定义撤销语义 | async/daemon切片 |
| 增量会话（编辑/热更）经公开门 | P2 | 现每run新会话；关闭=会话保持/编辑API经ace_entry且权限重核 | 970域 |
| console×foreign组合车道 | P3 | 现具名拒 `ace.console/foreign-unsupported`；关闭=组合车道+预算并账 | 后续切片 |

## PLAN-978（工程增量多目标构建与预编译SDK，2026-11-16 review 登记）

| 债项/风险 | 优先级 | 现状与关闭条件 | owner |
|---|---|---|---|
| V-ID-RUN 真工件 provider 调用腿 | P3 | run_sdk 对打包 provider 已核 selection/兼容/pin/授权（具名拒绝齐全），但未用 967 真双 rustc cdylib 实际调用取值；结构性规则（rustc 不作准入轴）有专门测试，967 V-ABI-* 身份适用证据按 ID-06 复用。关闭=首个真实 provider 工件经 run_sdk 装配调用对独立值/ABI oracle（985 消费或 967 工件包重放） | 978→985 消费点 |
| ace-semantics 基线红（非978触面） | P2 | sema_boundary_case_files_executed_status_honest：master 上 1062 的 cache-roundtrip.document.case.ad 缺 `status: executed`（commit aeeecc8f3）。978 并集时 282/283。关闭=1062 侧补语料标记或裁定 | PLAN-1062 |
| A2C build-lane clang 变体 | P3 | Windows 腿已经 MSVC cl 真编译关闭（value:14）；clang 不在 PATH，变体具名 pending。关闭=有 clang 环境时补跑或裁定单编译器即可 | 978 记录，按需 |

### PLAN-980 B-DIALECT：4 个 widget 槽位为具名拒绝（非结构投影）— 2026-11-16

- **范围**：AGE 组件面对 `style { raw CSS }`、`setup { … }`、`actions { … }`（含
  menubar/toolbar DSL）、widget 级 `use { fn/component/composable … }` 四个
  WidgetDecl 槽位在成员 span 处**具名拒绝**（不静默略过；永久反例
  `p980_age_face_rejects_unknown_widget_decl_members`）。002/001 及清单 115 行
  分母不受影响（清单行携带 applicability/consumer owner）。
- **原因**：style 需逐字 CSS 捕获（本声明式 grammar 无 verbatim token 面）；
  setup/actions 需完整语句/DSL 面（本切片语句集=点赋值子集）。owner=980 后续
  轮（或 PARITY 批按消费需要接线）。
- **关闭条件**：任一槽位获得真实工程消费需求时，按同批流程（grammar 规则 +
  投影行 + 永久正反例）接线并在 m2-autoui.md 规范更新；在此之前具名拒绝即
  交付面（非静默缺口）。

## PLAN-973（ACE M2 系统库，2026-11-16 T-05 复审登记 @a9eceef38）

| 债项/风险 | 优先级 | 现状与关闭条件 | owner |
|---|---|---|---|
| master 预存红：ace-abi authority 1 例 + ace-runtime text 车道 19 例 | P2 | 主检出同红取证（§9 第 4 轮）：source_foreign authority restore 过渡 1 例；text 车道 rust-lld `__CxxFrameHandler3`/`_fltused` 19 例（疑似 972 f64 五端面后置或工具链变动）。非 973 触面。关闭=批量回归 triage 或独立 fix worktree 修复绿 | 批量回归 triage |
| 基线存量 warning：ACE 侧 ~15 条 + auto-lang-core ~132 条 | P3 | 973 触面已清零（第 4 轮+本轮复核实证）；存量在 mn-linux-av-runner/closures/elf_admission/owned_session/native cache 等+core 主库，均非 973 面。关闭=专项清理计划 | 专项清理（未立） |
| 967 读出参缓冲帧缺口 | P2 | AV×C/AV×Rust 外库腿仅覆盖写路径族 dispatch（读路径出参帧=967 域具名边界，与 972 同源）。关闭=967 域 out-buffer 帧交付后补读路径腿 | 967 域后续计划 |
| F6: Unicode 路径名切片未测 | P3 | sys973 测试 Unicode 仅在内容面；UTF-8→UTF-16 路径转换未受非 ASCII 文件名检验。关闭=1064/后续补 Unicode 文件名往返正例 | 1064 候选 |
| F7: file.at read_text 注记块重复两遍 | P4 | 纯文案冗余（file.at:162-171），随 1064 D-01 落地时清理 | 1064 |
| F8: V-02 sys 能力无授权拒绝专测 | P3 | 越权=0 副作用由 probe01/v04 近邻+1039 泛测+ledger 检查共享覆盖；无 sys973 专属"缺 platform.file grant"负例。关闭=1064/后续补专属负例 | 1064 候选 |

### PLAN-980 B-STATE：f-string 文本叶 AV 执行车道 + 默认链未切 + ace-host 预存红 — 2026-11-16

- **f-string 文本叶不可在 av.owned/1 执行**：组件面视图叶的反引号 f-string
  （`${int}` → HIR `TextDisplay`）仅在 collections/closures profile 可 lowering；
  组件面 AV 观察走 av.owned/1，整模块 lowering 连带失败。STATE 批以
  **states-only 编译**（`compile_component_scenario_states`，不发射文本叶函数）
  承载状态通道；完整文本观察（`observe_compiled`）对 f-string 源保持具名拒绝
  （永久反例 `p980_state_fstring_view_leaf_states_observe_text_lane_refuses` 断
  `text-display`）。关闭=f-string 叶获得 profile/接线（collections 车道接入或
  owned 面内等价展开）后在文本车道转绿并撤本条。owner=组件面后续轮/981。
- **DynamicComponent 默认链未切换**：ACE 状态执行桥（`ui/ace_state_bridge.rs`）
  为并行新路径，产品默认仍是旧 `handler_codegen` bytecode 链；多单元源
  （host/store 内嵌跨引用）接线依赖 981/IF-981-MODULE，全面退役归 PLAN-987。
  在此期间两路并存（plan041 旧 4 case 不动即为对照）。关闭=后续批按面扩展逐
  步切默认并删旧链（987 终验）。
- **emit/child→parent 路由未接线**：B-STATE I 文本的 emit 子项属跨组件路由，
  单组件面内无承载语义，归 981/IF-981-MODULE 多单元接线；computed 以逐字段
  状态函数+字面量/函数文本叶为已验面（f-string 叶见上条）。关闭=981 多单元
  接线后经组件间路由用例验收。owner=981。
- **NATIVE 批边界（2026-11-16）**：①文字选择/复制、IME、媒体、终端的
  **真实交互**实测属仓内既有档（selectable_text 单测族+手工/环境门控——
  t5_smoke/plan804 模式）；本批交付 selectable 属性入叶+宿主适配器安装面，
  交互档不因通道新增而复制。②路由/页面切换的组件面运行语义未交付（001
  无路由；归 981/后续批接线）。③`AUTO_UI_ENGINE=ace` 为显式 opt-in，产品
  默认仍旧 vm 链（沿 STATE 批默认链边界，退役归 987）。owner=后续轮/981。
- **JET/ARK 归 M3（v0.7）——v0.6 移除（2026-11-16 用户裁定，取代同日环境
  阻塞记录）**：B-JET/B-ARK 批整体迁出 v0.6 执行清单（原义务留 980 §9）。
  环境事实仍在案（无 Jet 工具链，driver V06c `gradlew exit 9009`；Ark 同为
  环境门控）。关闭=M3（v0.7）按原任务实施 B-JET-I/V/R、B-ARK-I/V/R 并在
  对应工具链环境真实构建运行。owner=M3/后续轮。
- **RUST 批边界（AXR0 先行，2026-11-16）**：①产品级 `rust_ui.rs` 旧 AST
  emitter 未替换——多文件 store/组件/sidecar 与 props/msg/route 对齐需组件面
  表达真实产品源（981 age-package 面刚落主、UI 接线未建）；关闭=后续轮经
  981 面接线后逐产品切换并删旧发射（AXR0 并行新面已交：组件场景 A2R +
  F0×A2R 链接 + 真窗派生显示）。②文本不可经 A2R 出岛（902 冻结 wrapper 为
  i32 `value:` 协议）——窗口文本腿以"A2R exe 真实 stdout 上窗"实现；关闭=
  A2R 文本输出面扩展后直连。owner=980 后续轮/981。
- **master 预存红：auto-ui `ui_gen::rust` 2 例**：`test_bare_popover_point_anchor_codegen`
  / `test_display_family_codegen_arm_fixture` 在 auto-ui 主检出（未含 980 触面）
  同红复现。非 980 触面（980 未改 auto-ui-compiler）。关闭=批量回归 triage。
  owner=批量回归 triage。
- **master 预存红：ace-abi `source_foreign` 族 ~24 例**：PLAN-980 HELLO 门禁
  实测 272/296；同族在主检出 master `8e0c4d1d6`（975 B1 落主后）复现同红
  （973 台账原记 authority restore 1 例，975 落主后扩大）。非 980 触面
  （980 仅改 rust_provider 构建缓存，2 个 p980_f0_cache case 组内绿）。
  关闭=批量回归 triage 或 975/973 线收敛后修复绿。owner=批量回归 triage。
- **master 预存红：ace-host（ace-conformance）13 例**：STATE 门禁实测 153/166，
  13 红在主检出 master `2cdb28fb3`（无 980 代码）逐一复现同错（`unknown ABI
  leg "z"`、m1 语言面/comptime/rust_lowering/source inventory/governance）；
  与 973 登记的 ace-abi/ace-runtime 预存红同类。非 980 触面。关闭=批量回归
  triage 或独立 fix worktree 修复绿。owner=批量回归 triage。

### PLAN-975 M2-A 收尾候选边界与 master 预存红观察 — 2026-11-16

- **动态 `JsonValue` / 泛型 `encode[T]`（B 阶段边界）— 2026-11-24 由 PLAN-1124 交付**：普通 Auto AV 面（单文件与 packages）交付只读动态 JSON 树（`parse`/`parse_strict`/`is_valid`/`minify`/`prettify`、`.kind()`/`.type_of()`、`.keys`/`.get`/`.get_at`/`.at`/`.as_*`）与 `spec JsonEncodable` 泛型 `encode<T>`/`encode_pretty<T>`（依 `TypeItem.fields` 声明序合成，含跨模块记录与手写覆盖）；合同见 [m2-stdlib-data](../specs/ace-migration/m2-stdlib-data.md) §1–§2 与 [1124 计划](archive/1124-av-stdlib-json-and-csv.md)。仍在的边界：树是只读访问面，`as_array()` 元素按既有列表视图规则使用（如 `remove` 后再访问），合成只覆盖文档化字段域，没有按字段名/类型的运行期反射。owner=M2-B/966 后续轮。
- **`encoding/csv.at` 外部未迁移占位 — 2026-11-24 由 PLAN-1124 关闭**：`stdlib/ace/std/csv.at` 交付纯 Auto RFC-4180 CSV（四个旧公开名 `csv_parse`/`csv_parse_with_delimiter`/`csv_encode`/`csv_encode_with_delimiter`，另加 `csv_parse_rows`/`csv_encode_rows`，`std.csv` 与 `std.encoding.csv` 两个导入面），合同见 [m2-stdlib-data](../specs/ace-migration/m2-stdlib-data.md) §3 与 [1124 计划](archive/1124-av-stdlib-json-and-csv.md)；旧 `stdlib/auto/encoding/csv.at` 的 Vm/A2R 外部清单不在本计划范围（保持原状）。
### PLAN-1124 具名承接项（2026-11-24，merge 收据见 [1124 计划](archive/1124-av-stdlib-json-and-csv.md) §9）

| 发现 | 级别 | 摘要 | owner | 关闭条件 | 状态 |
|---|---|---|---|---|---|
| D-1124-AV-TEXT-01 | MINOR | `ace-av-core` 的 `owned_text::char_at`/`scalar_range_to_bytes` 每次调用把整段文本物化成 `Vec<char>`，逐字符扫描的墙钟是平方级（本计划只让自己的预扫按短片段读取绕开它） | ACE AV 核心文本运行时 | 按标量索引不再随文本总长线性增长；131,071 个标量的逐字符扫描接近线性 | 具名登记 |
| D-1124-DIAG-01 | MINOR | 记录里写 `static fn json_encode()` 得到 `source.duplicate`（span 只有 1 个字符），不是签名不符时的具名诊断 | `json_encode_synth` 的覆写检测 | 得到具名诊断与覆盖整个声明的 span | 具名登记 |
| D-1124-SYNTH-01 | MINOR | `json_encode_synth.rs` 用硬编码的 `p3_stdm4_json_json_str` 探测 packages 模式，与 std 包改名方案耦合 | `json_encode_synth` | 改按模块归属判断，或随 std 包改名方案一并处理 | 具名登记 |
| D-1124-PKG-01 | MINOR | `modules/packages.rs` 对自动插入的 `std::json` 等模块把版本回退成 `"1.0.0"`；今天与 `STDLIB_VERSION` 相同，版本号一变实例的身份哈希不会跟随 | `modules/packages.rs` | 版本取自 `STDLIB_VERSION` | 具名登记 |

- **跨 Plan 外部承接边界（已具名）**：SQLite 宿主文件持久化/崩溃恢复归 `PLAN-973`/`PLAN-1064`；`packages` 跨模块 `p967_*` provider 执行装配归 `PLAN-1043`；schema 迁移策略归 `PLAN-986`；Linux 端实跑 `L-01..L-05` 归 `PLAN-1063`。
- **T-04 并集观察到的 master 预存红（非 Plan 975 引入）**：① `ace-a2x-c::admitted_text::runtime_admission_preserves_bytes_and_the_certification_pin` 与 `ace-abi::source_foreign`（25 例）— `master@82d032c8e`（Plan 972）改 `a2x-c/src/runtime.rs` 后 `CERTIFICATION_C_RUNTIME_SHA256`（`bd260a8b...` vs `0a4f68e3...`）未重钉；② `ace-av::stdlib_list_946::stdlib_list_946_grammar_face` — `master@4ba167930`（Plan 1064）放宽 `if` 条件文法后旧负控断言过时；③ `ace-runtime` `ace-text-conformance` 19 例 Windows `rust-lld` 缺 `__CxxFrameHandler3`/`_fltused`。关闭=批量回归 triage 或各自 owner/fix worktree 修复。owner=批量回归 triage。

## PLAN-976（共享HIR到TS/JS，2026-11-16 T-05 复审登记 @9da498211）

### D-976 — 具名拒绝两族的源级永久负控缺位 — 2026-11-16

- **`a2ts.foreign-unsupported` 与 `a2ts.closure-owned-capture` 永久负控缺位**：两处拒绝
  代码路径已复审核读（`a2x-ts/src/provider.rs` `validate_view` 在任何发射前拒绝首个
  foreign 声明；`a2x-ts/src/lower/mod.rs` 拒绝捕获拥有 `Str` 的闭包创建），但无源级
  永久负控用例——foreign 需 f0-rust-ffi-967 provider deck（packages+provider_source
  专用装配），owned-capture 需闭包语料 fixture；同形 a2py 先例（a2x-python）同样
  只有实现无负控。sched/depth 两族已由 `a2x-ts/tests/ts_named_rejections.rs` 补齐
  （真实 PLAN-968 fixture 双腿 + 80 嵌套拒绝/80 兄弟语句放行）。
  关闭=f0 FFI deck 或闭包语料有廉价仓内 fixture 后补两例负控（或随 987 旧 emitter
  退役的语料迁移一并建立）。owner=PLAN-976 后续轮/987。

### 批量回归新红：infra-fixed `ace` 集治理期望滞后 — 2026-11-16

- **`test_fixed_groups.FixedGroups.test_ace_set_is_explicit_and_separate_from_daily`**：
  `cargo t all`（run-4tyrocgf，covered 5cedb4715）实测 `ace` 集展开为
  [ace-workspace, ace-adapters, ace-batch, **ace-facade**]，治理测试冻结期望缺
  ace-facade。由 PLAN-969 E0 facade 落主 `278b912043`（2026-11-15，前收据之后）
  引入——969 加组未同步 scripts/tests/test_fixed_groups.py 的显式清单；非 976 触面
  （976 仅改 ace-a2x 组 args）。关闭=L0 fix worktree 一行期望更新（或 969 线后续）。
  owner=PLAN-969 线/批量回归 triage。

## PLAN-1032（typed 批量编辑失败原子性，2026-11-16 re-review 登记 @2cf01df05）

### D-1032-RUNTIME-PREP — `typed_runtime::prepare` 仅进程内串行（既有系统性风险，非本包合同）

| 缺口 | 原证据/旧义务 | owner/关闭条件 |
|---|---|---|
**PLAN-1032 交付记录**：F24 技术闭环已交付——`45fcd50f4` 落主（ff-only）、两 Spec 沉淀、`cargo t ace-native` 298/298、归档 `docs/plans/archive/1032-ace-native-typed-batch-atomicity.md`。遗留导航（非本 Plan 权限）：`docs/design/strategy/ace-m2-delivery-roadmap.md`（主检出他人 WIP）、`docs/design/strategy/ace-route-plan-map.md`（未跟踪新件）、`docs/plans/1024-*.md` F24 行（他人 WIP）仍指向活跃路径/交付前状态，owner=对应文档维护者/战略文档收口轮。

| 会话启动路径 `typed_runtime::prepare` 的 `static SERIAL: Mutex<()>` 只串行**同进程**；跨进程存在窗口（`target/<target>/runtime-release/ace_typed_entry_runtime.lib` + `.identity.json` 的 `remove_file`/`file_hash`/`cargo build` 交错）。测试侧的 lib 二进制与两个集成测试二进制会并发启动会话 | PLAN-1032 re-review（2026-11-16，`2cf01df05`）：首轮独立复跑出现 1 次 `tier.rs:317 .expect("session starts")`（0.264s），随后单例复跑 PASS、6 例复跑 10/10 绿、两进程并发 3 轮绿、组级 298/298 绿；基线 `16a58402e` 已有 `typed_entry_tier`/`typed_entry_incremental_tier` 两二进制并发 starter，故窗口为既有风险，1032 的 lib 用例仅边际增加暴露。原始记录见 [1032 §9](archive/1032-ace-native-typed-batch-atomicity.md)（归档前曾位于 `docs/plans/`） | owner = ACE native runtime 准备线（PLAN-891 后继）/ 批量回归 triage。关闭条件=二选一：①跨进程串行化（文件锁/独占 rename 发布，release 二进制与测试共用）；②会话启动测试收敛到单二进制（或 test-group 串行化）并附并发压力复跑绿。边界：不阻塞 PLAN-1032（§5 范围为批编辑接受事务，`start()` 与基线逐字节相同） |

**PLAN-1032 交付记录**：F24 技术闭环已交付——`45fcd50f4` 落主（ff-only）、两 Spec 沉淀、`cargo t ace-native` 298/298、归档 `docs/plans/archive/1032-ace-native-typed-batch-atomicity.md`。遗留导航（非本 Plan 权限）：`docs/design/strategy/ace-m2-delivery-roadmap.md`（主检出他人 WIP）、`docs/design/strategy/ace-route-plan-map.md`（未跟踪新件）、`docs/plans/1024-*.md` F24 行（他人 WIP）仍指向活跃路径/交付前状态，owner=对应文档维护者/战略文档收口轮。
| **A2X会话同族原子性缺口（预存，PLAN-1033 review 登记）**：①`cold_assemble_profile`入口在可失败操作前预置 profile/caps/source_sha256/retained_excl/env——活动会话上失败的冷重装留混合态（绑定/环境=新，居民/锚=旧），后续 ranged rebind 会把 A 锚 origins 嫁接到 B 基（slice hash 重算不比对）；②`restore_source_bound` 验证环内（a2x-store lib.rs resident_ids insert）提前写入居民 id 绑定——失败的 restore 可留 id 半绑；③read-only ranged 编辑提交未持久化居民文本，其后续同片段真编辑经居民复用发布的锚对该片段 restore 按键查 miss（project 软根保活使 GC 腿不可区分） | PLAN-1033 review（2026-11-16，66f3c6bfb，独立agent全量diff审计+主会话核证；三项均 base 64ed621a3 前已存在、不在本 Plan 冻结暖编辑入口内，SD-01 明确 warm 范围无过度声明） | owner = A2X 会话线后继计划。关闭条件=独立 fix：cold 入口 staging 化（或失败回滚）、restore 居民 id 晚装、read-only 居民持久化或锚闭包补齐，各配永久反例（可沿用 audit1033 FaultyAssembleProvider/冲突种子 seam 与 artifact_edges oracle） |

## PLAN-1036（ACE 循环 continue 推进/闭区间终点/协作检查，2026-11-17 merge 登记 @3b734996b）

### D-1036-PYTS-POLL — a2x-python / a2x-ts 的 Collections `continue` 同样绕过回边 poll（AUDIT-1024 F35 同形，非本包范围）

| 缺口 | 原证据/旧义务 | owner/关闭条件 |
|---|---|---|
| `a2x-python/src/lower.rs:620-635` 与 `a2x-ts/src/lower/mod.rs:427-436` 的 Collections emitter 把 `a2x_coll_poll()` 追加在 loop 体尾、`continue` 直接跳循环头——与 F35 在 C/Rust 上的形状相同：continue 驱动的回边不扣 1 WU、不查取消。本计划 §5 把 F35 范围限定为「C/Rust collections 生成」、§2 禁止「因共用文件扩大范围」，故**未修**，且不声称全后端闭合。 | 1036 复审 F-R1-03 期间实核同形；两后端均已持有 `loop_stack`，可直接复用 C/Rust 的「continue 处注入同一 poll」机制 | owner=其后端各自的后续 Plan（a2x-python / a2x-ts 能力线）；关闭条件=同源的 continue 回边 poll/WU/取消用例在各自**真实链**上红→绿，且「每实际回边恰一次」口径在对应 runtime 计费表中具名 |

### D-1036-REGISTRY — `plan-artifacts/.retention/policy.json` 结构损坏（他人写入，非本包改动）

| 缺口 | 原证据 | owner/关闭条件 |
|---|---|---|
| merge 收尾刷新登记表时无法解析：`plans[34].holds[1]`（~L314/315）之后缺 `]`/`}` 直接接入下一对象，尾部同类断裂重复出现。按「不覆盖他人记录」原则本包**未改写**该文件，把 plan-1036 的待插入条目原文留在归档计划§9。 | `ConvertFrom-Json` 报 `After parsing a value an unexpected character was encountered: {. Path 'plans[34].holds[1]', line 314`；mtime 2026-11-17 01:08（他人会话合并 1029/981 期间） | owner=下一次 merge 或批量回归 triage；关闭条件=文件可解析，且 plan-1036 条目按归档计划所载文本插入 |

**PLAN-1036 交付记录**：F28/F29/F35 交付 `3b734996b` 落主（ff-only，reviewed `a628ad594` rebase→`68924c748`，`git range-diff` 两条 `=`）；5 份 canonical spec 沉淀（SD-01a/01b/02/03a/03b：source-collections-variants、collection-place-profile、checked-resource-facts、a2c/a2r collections-hir-backend）；6 个永久用例（audit1036_loop_01/02/03/03_c/03_owned_cleanup/03_c_owned_cleanup，均 ≤5.8s）；重放基线并集 ace-source 821 / ace-lowering 5 / ace-av 1341 / ace-a2x 308 / ace-native 299 全 PASS，`ace-a2c-abi` 8/9（唯一红=runtime pin 预存红，本文件 4588 行条目，非本计划引入）；归档 `docs/plans/archive/1036-ace-loop-latch-and-cooperative-poll.md`。**附带实现缺陷修复**：Rust `a2x_coll_list_free` 非幂等（回边 poll 错误路径重列 → 二次释放 → 0xC0000374 堆损坏），已修为 take + `cap==0` 真 no-op——该缺陷由本计划的 poll 错误路径 oracle 发现，属冻结规则「释放幂等」的原实现违背。
## D-1066-A2TS-GOLDEN — a2ts 85 例金样与当前 emit 漂移（2026-11-17 PLAN-1066 T-03[B] work 登记，非本包引入）

- 现象：`01_basics/001_hello` 起的整族 a2ts 例，transpiler 现产出 `globalThis.console.log(...)`，冻结 `.expected.ts`/文档内联金样仍是 `console.log(...)`；经 `entry::run_a2ts_file_test` 与 a2ts 包装（`tests/a2ts_tests.rs`，全 `#[ignore]`）逐例比较均为 `transpiler output mismatch`（扫描前 40 例全红）。文档内联载荷与冻结 sidecar 逐字节相同（`probes/compare_artifacts.py`），故**非迁移引入**、亦非文档解码差异。
- 归属：a2ts/TypeScript emit 线（`print` lowering 的 `console` → `globalThis.console` 变更，与 831/900 边界重构同期）；本族日常被 `#[ignore]` 掩盖。
- 关闭条件：由 a2ts owner 决定「重生成 85 份金样」或「emit 恢复与冻结金样一致」，并在显式重放中全族真实绿（禁止改期望冒充迁移 PASS —— 依仓库测试期望规则需用户显式许可）。
- 状态：open（PLAN-1066 T-03[B] 只证明 doc-only 镜像不改变该判定，不冒 a2ts PASS）。

## D-1066-STALE-TOOL-RECEIPT — 治理 input inventory 可用「unknown」身份复用陈旧 tool（2026-11-17 PLAN-1066 T-03[B] work 登记）

- 现象：`scripts/test-governance/input_inventory.py::discover_inputs` 调用 `prepare(..., source_state=None)`，tool 收据身份写成 `source_state: "unknown"`；任何一次同身份调用都会命中该收据并复用 `target/debug/auto-case.exe`，即使 `inventory_wrappers.rs` 已改动（实测：15:45 构建的二进制在 15:58 的 `cargo t vm corpus` 中被用于 legacy inventory，造成 `legacy_children` 假红；删除收据并重建后同门 PASS）。
- 归属：PLAN-1066 T-08[B] 治理 v2（source-bound 准备/收据），非用例本体。
- 关闭条件：inventory 路径的准备同样携带真实 `source_state`（或收据身份禁止 "unknown" 复用），并加一条具名负控：改 wrapper 源后不重建必须被拒。
- 状态：open（本轮以删除收据+重建绕过，已记入 §9）。

## D-1066-INFRA-FIXED-ACE-FACADE — `infra-fixed::test_ace_set_is_explicit_and_separate_from_daily` 基面既有红（2026-11-17 PLAN-1066 round 2 登记）

- 现象：断言 `ace` 集合为三组，实际 toml 已含第四个 `ace-facade`（PLAN-969 提交 `278b91204` 加入集合但未更新断言）；基面 `7c131286d` 的测试文本与同提交 toml 已互相矛盾，故非 1066 引入。
- 归属：PLAN-969 / infra-fixed 治理线。
- 关闭条件：更新该断言（或把 `ace-facade` 从集合移除）并在主检出单实例重跑 `cargo t infra-fixed` 真实绿。
- 状态：**closed（2026-11-17 PLAN-1066 T-13 收口，代码提交 6682a6d0a）** —— 断言已与登记的 4 成员集合（`ace-workspace`/`ace-adapters`/`ace-batch`/`ace-facade`）同步；主检出 `cargo t infra-fixed` 72/72 真实绿。属事实同步，未放宽该测试“显式且不进 daily”的意图；PLAN-969 线知悉即可。

## D-1066-NC07-VOCAB — NC-07 只断言当前族词汇、未注入跨族缺陷（2026-11-17 PLAN-1066 终审 R6 记录，info→low）

- 现象：`plan1066_b_family_artifact_vocabulary_is_not_crossed` 以真实语料断言各族 artifact 词汇互不串用（cookbook 的 VM 判据不走 Rust artifact、C 的 `.c/.h` 与 TS 的 `.ts` 各归其族），但**没有构造一个“跨族串用”的文档**来证明该判据会红；其余 26 个负控均有注入或真实数据不变量。
- 归属：本计划的控制线（已归档）；后续任何重开/续作时补一个注入控制：在镜像里给 cookbook 文档挂 Rust artifact 或给 a2c 文档挂 `.ts` artifact，要求判据具名拒绝。
- 关闭条件：该注入控制落地并常驻。
- 状态：open（低；不阻塞归档，归档计划 §9 已记录复审的非阻塞判定）。
- 影响：不削弱当前 26 个注入控与真实语料不变量；仅词汇判据的“能被证伪”证据缺一条。

## D-971-B-01 — 测试发现契约的 helper 假阳性（2026-11-17 PLAN-971 B 复审 F-5 登记）

- 现象：B 期冻结的发现契约=零参 `int` 声明（排除入口 `main`、跳过 `__init`），ACE 源面无 `#[test]` 注解。库模块里合法的零参 `int` helper（如 `fn version() int { return 3 }`）会被当作测试执行，返回非零即整轮失败；已有永久用例 `p971_tool_face.rs` §7 记录该行为，不是静默缺陷。
- owner：语言侧发现面（ACE `#[test]` 属性面或发现收窄）；本工具包只按冻结契约消费。
- 关闭条件：语言侧提供属性面或收窄契约并补正反控（helper 不被执行、真测试仍被发现），本包同步更新 §5 冻结记录与用例。
- 状态：PLAN-1092 关闭显式普通 AV 项目的误发现。971 同一入口读取共享 `#[test]`，只执行标记声明，helper 未执行。冻结 960 窄面的原发现规则及其见证继续有效。

## D-971-B-02 — Notebook 无 console 通道（print 单元格具名拒绝）（2026-11-17 PLAN-971 B 复审 F-3 登记）

- 现象：Playground notebook 会话走 970 `ace_session` 标量车道，无 console 通道：`print("hi")` 单元格得到具名 producer 诊断且 `stdout` 为空（`p971_notebook_console_boundary_is_named` 固定该行为）。旧 legacy REPL 的 stdout 捕获已随接管移除。
- owner：语言侧 console/项目面（970 session 车道扩展）；本包不在消费者伪造 stdout。
- 关闭条件：session 车道提供 console 捕获或明确的 stdout 契约，并补“print 单元格输出可见”的正控；本包同步记录。
- 状态：open（不阻塞 V-04 隔离结论；属行为边界而非回退）。

## D-971-B-03 — Playground 脚本式 run/debug 前门被语言面阻断（2026-11-17 PLAN-971 B 复审§10 登记）

- 现象：包/项目道拒绝表达式语句（`check_ace_project("fn main() int { print(\"hi\")\n return 0 }")` → `stage:text, source.unsupported`），console 仅存在于独立单模块 `host-console` profile；而 Playground demo/前端是脚本式源（顶层 `let`/`print`、尾表达式、冒号导入）。legacy 路由（`code_runner`/`vm_runner`/`agent_debug`/`debugger`）仍在服务它们。
- owner：语言侧（项目/包道的表达式语句＋console/脚本形态）；本包§5 点名义务是 notebook（已交）。
- 关闭条件：语言面扩展落主后，按 WS 载荷/前端契约迁移四条前门并补真实用例；在此之前不记 PASS。
- 状态：open（是否计入本包 B 完成条件见 PLAN-971 §10 待裁定）。

## D-971-B-04 — debug/test 工具面目前只有 fixture 消费者（2026-11-17 PLAN-971 B 复审 AC-03 登记）

- 现象：`start_ace_debug` 与 `run_ace_project_tests` 只在参考宿主与永久 fixture 中被消费；生产 UI（Playground debug 面板、测试面板）仍走 legacy。LSP 诊断与 Playground notebook 已是真实 ACE 消费者。
- owner：PLAN-971 §10 裁定（A：把这些前门计入本包→需语言面计划；B：按§5 命名义务收口并另立后继）。
- 关闭条件：裁定落定后按结论 Either 接入真实消费者并补端到端用例，或在本次修订中把 AC-03 消费者措辞收窄并迁移义务到具名后继。
- 状态：**closed as AC-03 gate（2026-11-17 用户裁定 B 口径 + 计划 r8 收窄）**；义务已迁具名后继（D-971-B-03 语言面 / 后继 consumer 计划），不再阻断 PLAN-971 收口。

## D-971-B-05 — inlay hint 只断言“请求被接受”（2026-11-17 PLAN-971 B 复审 F-11 登记）

- 现象：`lsp_protocol_test.rs` 的 inlayHint 用例断言 `resp.is_ok()`；signatureHelp 已收紧为内容断言（B11 修复），inlay 无内容断言。
- owner：auto-lsp / PLAN-971 T-08 余量；关闭条件：对固定源给出可判别的 inlay 内容断言（或明确该源无 hints 并给出有 hints 的正控）。
- 状态：open（不阻塞当前切片）。

## D-971-B-06 — 编辑器宿主（auto-vscode）端到端未执行（2026-11-17 PLAN-971 B 复审§4 边界登记）

- 现象：auto-vscode 无自动化 editor-host harness，本环境无 VS Code 运行器；仅完成只读接线审计（wrapper spawn/`documentSelector auto`/stdio transport）与服务器真二进制协议面核验。
- owner：auto-vscode 仓；关闭条件：该仓提供可复跑的 editor-host 测试（启动真实扩展+auto-lsp，覆盖诊断/跳转/悬停各一次）。
- 状态：open（外仓，不阻塞本包）。

## D-1066-SHIM-CWD-HANG — runner 全量重放的 CWD 敏感挂起（2026-11-17 PLAN-1066 T-03[B] V-03 登记，非本包引入）

- 现象：以 `auto_lang_core::test_file("test/runners/vm_tests.at")` 从工作区根重放 VM shim（`Test.run_vm_dir`）时，2218 行逐例输出后停在 `99_plan230/001_struct_f64` 之后不再推进（>20 分钟无新行，已 kill）；同批 `99_p588debt/002_str_return_fn`、`003_operand_shapes` 报 `stdout mismatch`。日常 wrapper（`tests::vm_file_tests::test_vm`，cache+`run_with_capture`）同语料全绿、`cargo t vm corpus` PASS。
- 归因：shim 路径走 `entry::run_vm_file_test`（`run_with_capture_and_path`，带模块解析/硬化门控通道）且按 runner 的根相对路径运行（CWD=工作区根），与 wrapper 的 CWD（crate 根）+ 无 path 通道不同；以上差异在 1066 前即存在（旧 shim 读同一 `.at` 字节、同一 path 通道），故属既有环境/CWD 敏感差，不是文档迁移回归。载荷等价已独立证明（1060 源/663 artifact/556 check oracle 与冻结 sidecar 逐字节同）。
- 归属：VM shim/runner 线（sys_env `Test.run_*_dir` 与 runner 运行约定）；1066 只证明文档权威不改变该路由判定（NC-24 路由等价控）。
- 关闭条件：给出 runner 的确定运行约定（固定 CWD 或 path 通道语义）并对 CWD 敏感例给出具名 expect-red/隔离；全量重放可完成且逐例 actual 可归档。
- 状态：open（不阻塞 T-03 文档权威交付；V-03 以镜像/路由等价控 + wrapper 全量绿取证）。

## D-1066-IGNORED-CORPUS-DRIFT — 被 `#[ignore]` 掩盖的 a2r/a2c 逐例 actual 漂移（2026-11-17 PLAN-1066 T-03[B] V-02 登记）

- 现象（文档权威下逐例 actual，载荷已证与冻结 sidecar 逐字节等价）：a2r 351 项（250 a2r + 101 cookbook）中 1 红 `a2r/16_interop/024_nested_async_await: transpiler output mismatch`；a2c 118 项中 8 红（`05_expressions/002_field_access` 类型错、`08_generics/001_const_generics`、`10_collections/008_array_nested`、`012_list_iter`、`10_collections/009_array_zero_size` 编译拒、`23_stdlib/015_hashmap`、`016_hashset`、`25_type_checking/001_type_error` 等）；这些逐例 wrapper 均 `#[ignore]`，日常门不执行。
- 归因：既有 actual 与冻结金样漂移（与 a2ts 同族，见 D-1066-A2TS-GOLDEN），非 1066 引入（同输入同 oracle 下旧路径同样判红）。
- 归属：a2r/a2c 语料 owner（金样或 emit 二选一，改写期望须用户显式许可）。
- 关闭条件：具名处置每一条（修 emit 或授权重生成金样），并在显式重放中该族全绿；不得仅因被忽略而冒充 PASS。
- 状态：open。


## D-1030-01 — CollectionsSourceSession 的 store 查询键不含 body 身份，持久化只对冷准入可用（2026-11-17 PLAN-1030 复审登记，非本包）

- 现象（已具名复现）：给该会话挂 Option<&Path> store 后，任何**重提交已持久化单元**的修订（含仅改 body、或新增一个未用函数导致 d_main 重提交）都在 produce_unit 的 persist 段被拒：
  persist d_main: key conflict on A22/A22[entry=d_main,owner-module=m_src,producer=plan822/av-collections,profile=av.collections/1,source-snapshot=0000000000000000,unit-binding=d_main]: existing artef360f797… vs attempted art2f94460… (uncertainty reported, not overwritten)；清掉注入故障后同一 BODY_EDIT 仍报同一冲突，证明与故障无关。
- 归因：CollectionsUpdateSession::produce_unit 的 QueryKey（layer/producer/owner-module/entry/profile/source-snapshot/unit-binding）不含 body/内容身份——ody_fp 只进 EnvelopeIdentity（信封），不进键；source_snapshot 在该 profile 恒 0，故同名单元换 body 必撞键。既有缺陷，非 PLAN-1030 引入（本包只改外层 fps 换入时机）。
- 归属：ace-av / collections_session（822 会话）+ store 身份线；修它需改公共身份/查询键，属具名设计与合同修约（不许在别的修复里顺带改）。
- 关闭条件：给出 body 身份进键（或等价的内容寻址）的具名设计并落地，使“已持久化单元换 body”能正常 put 且旧件按既有 GC/历史语义退役；用一条真实增量编辑 + 两个不同 body 的 store 断言取证（不得只删冲突检查或只放宽为覆盖写）。
- 状态：open（不阻塞 PLAN-1030：该 Plan 用冷准入取“清故障后同源成功”腿，并以可重放反证 + 合法邻例修约，原 6 项状态义务未减）。

## D-1066-VERIFY-INPUTS-SIDECAR — 未接线的 `verify_inputs` 仍从 sidecar 重算 VM oracle（2026-11-17 PLAN-1066 T-08 work 登记）

- 现象：`scripts/test-governance/input_inventory.py::verify_inputs` 用 `case["source_path"]`（`.at`）与 `.expected.out/.result` sidecar 重算 oracle 再比对；文档权威后该重算对 10 个 doc-only 条目必然失配。当前**无任何调用者**（全仓 grep 仅定义，`fixed-tests.py` 只调 `discover_inputs`/`attach_inputs`），故不是活跃回读路径，不构成本轮红。
- 归属：PLAN-1066 T-08 治理 v2（input_inventory owner）。
- 关闭条件：改为按文档重算（或改为比对 inventory 工具输出的文档 hash 而非 sidecar 字节），并接回一个明确门；或正式退役该函数并在 README 记明理由。
- 状态：**closed（2026-11-17 PLAN-1066 round 9，670f5aa7f）** —— `verify_inputs` 改为按文档重算（`_document_channel` 解码 vm-stdout/vm-result/final-newline 与 error 存在性），并接入 `scripts/fixed-tests.py::source_bindings` 成为每轮 wrapper 组都会跑的**活跃门**；`input_paths` 收敛为「文档=唯一 input edge」。实测 vm 950/0、vm corpus 1138/0、a2r 432/0、corpus 240/0、auto-test-case 151/0 全绿。

## D-1066-BOOK-GENERATOR — 外仓 book 列表的生成器仍在日常组注册（2026-11-17 PLAN-1066 T-07 work 登记）

- 现象：`crates/auto-lang/src/tests/book_listing_tests.rs::generate_book_expected` 未加 `#[ignore]`，每次 `cargo t corpus` 都会重写外仓 `../../../book/rust/listings/**/main.expected.rs`（同文件另有 `main.wrong.rs` 落该外仓）。
- 归属：book listing 线（外仓 book 的作者产物）。PLAN-1066 边界明确「外仓 book/UI/Man/auto-term 不因本计划全转文档」，故本计划不改该生成器语义；其"日常验证不应有作者写入副作用"的义务由该 owner 承接。
- 关闭条件：生成器降为显式作者入口（`#[ignore]`/独立命令）且日常组零写入；或证明 book 仓侧接受该日常覆写并有对应守卫。
- 状态：open（不阻塞 1066；批量回归继续具名记录）。



### D-982-ARGV：ACE 车道 argv 接通阻塞于入口面裁定（PLAN-982 B-EXEC 移交，2026-11-19）

- 事实：legacy `auto <file> [args...]` → `process.args()` List 契约有真实消费者（`examples/a2rs/03_image_scraper.at`）；ACE 宿主具名拒 `ace.args/unsupported`（诚实零回退）；AV 入口合同不收 List 形参（`owned_entry_ok`）且无 argv native。
- 影响：候选腿下带参脚本被具名拒（不丢参数不回退）；argv 属 B-EXEC 必需面但接通为生产者侧刀。
- 归属：入口面＝方案②、车道＝(a) 分两步、装配＝**裁定 B（最小 argv 装配）**（均见 PLAN-982 §10 Q-982-2 段）。**第一步已交付（2026-11-19，round 195）**：`AUTO_ACE_SCRIPT_SYS=1` 显式候选入口走 sys-stdlib 包车道——窄 `process` 冻结面（`stdlib/ace/sys-argv/process.at`，无 sysplat/spawn 拉取）＋syscommon/bytes 编解码；新 op `proc_run_argv_w16`（窄键 `platform.process.argv`；三个 argv 读符号双向接受两键，窄键永不满足 spawn）；stdlib `pf_args` 仅 -10 回退（超限不伪装未设）；门＝最小装配＋超限前置拒＋mem+argv 两授权；真 CLI 验收（无参 argv0/六形/两次隔离/零回退/spawn 不可名负控）＋1064 全 5/5 回归绿。
- 关闭条件（剩余＝第二步）：EXEC 脚本契约兼容门（stdout/stderr、退出码、管道 stdin 与 argv 同用、`same_sdk`、wall/cancel 接入 `run_platform_value`）通过后**统一切 `auto <file.at>` 默认**到 sys 车道；`03_image_scraper.at` 整支迁移另算（其 http/file 模块集不在最小装配——第二步装配扩展或按需并集再收）。
- 状态（round 196 更新）：narrowed——第一步闭；第二步 bounded 部分已落主（`run_platform_value_with`＋门侧 wall/cancel/console 捕获接线＋man 再发），**剩余前置具名**：①console 面生产者切片（包车道 print/eprint/say——5 道门已过、WIP `e9a07fa9e`，卡 collections 族调用点发射）；②包车道入口实参通道（stdin＋argv 同用）；③兼容门后默认切换（A＝产物前裁剪独立评估在 §9 round 196：统一全 sys 线时启用）；`read_line()` 按裁定单列。
- 状态（round 198 更新）：**console 面已闭**（round 197 落主，九门链＋真 CLI 验收腿绿）；**aggregates 文本入口裁定已下达**（2026-11-19 用户，PLAN-982 §10 Q-982-2 aggregates 段）——独立切片、复用 `ac.runtime.text.v1` 谱系、包编译端能力入产物＋运行端单元级 StrView 签名核对＋实参释放/arena 核对、CLI 按受检入口签名读 stdin、授权粒度不变；剩余＝stdin 切片落地＋man wall/cancel（`AUTO_ACE_WALL_MS`＋取消信号）与 same_sdk 见证接线＋完整兼容门（stdin+argv 同脚本）→ 默认切换（缺 stdin 腿可作中间收据）。
- 状态（round 198 落地，同日晚）：**aggregates 文本入口刀已交付并落主**（lang merge `8d3b70341`、man `e0813ea`）——九门生产者链（双前门语法/投影、车道门入口专属纪律＋能力写入受检产物、mir_verify 白名单、`execute_program_text_platform` 入口单元核对＋arena 归零、UnitView 按入口单元回答能力、产品入口形、宿主 `request.input`）＋man 三接线（wall/cancel、stdin 按受检签名、same_sdk 收据〔`legacy_dispatch=0`〕）＋**完整兼容门收据在手**（lang 4/4＋man 4/4：stdin+argv 同脚本对拍/回归族〔零参/六形/隔离/spawn 拒〕/取消/收据核对；主检出复核绿）。
- 状态（round 199，**默认切换收官——argv/stdin 主体闭**）：`auto <file.at>` 的 Windows 默认执行入口已翻转为 ACE sys 车道（man `f5a427c`；切前 legacy 对拍面实证＋`plan982_default_switch_cli` 5/5 字节对拍收据；`AUTO_ACE_CANDIDATE=0` 显式回退钮；UI 面/`--dump-lowered` 为只属默认路径的命名边界）。**本债务主体关闭**（车道接通＋兼容门＋默认切换全链闭环）；**唯一余留＝`03_image_scraper.at` 整支迁移**（http/file 需全 sys 装配 ⇒ A 产物前裁剪先行，round 196 结论维持——归 A 切片排程，不阻塞本债关闭）。

## D-1098-01 — 两例 863 host-console 测试仍按旧入口策略断言，已被 PLAN-982 具名入口裁定废弃（2026-11-19 PLAN-1098 T-01 登记，非本包代码）

- 现象：ce-av::conformance host_console::av_console_entry_selection_cannot_bypass_main_policy（crates/av/tests/cases/host_console.rs:12）与 host_console::av_console_owned_front_door_enforces_console_entry_only（同文件 :23）在基面 d20cf3f87 的**冷 debug 重放**中均红（0.092s / 0.049s）：前者 \.err().unwrap()\ 取到 \Ok\，后者 \.unwrap_err()\ 取到 \Ok\（已降级出 \MirModule{profile:"av.host-console/1", name:"d_helper"}\）。同组其余 19 例绿，整命令 62.7s（准备 61s + 执行 0.280s）。原始日志 D:/autostack/plan-artifacts/plan-1098/t01-av-console-replay/run.log（PLAN-1098 T-01 材料 scope）。
- 结论：**不是产品回归，是陈旧 oracle**。3a9d9c1fb（2026-11-18，PLAN-982）"the console lane admits named entries (d_fn) for the service text routes; the entry shape stays gated by verify" 已把 console 车道入口面从"只许 \d_main\"改为"具名入口 \d_fn\ + \erify\ 守形状"；\crates/lowering/src/hir_adapter.rs:1535-1575\ 现在只在"模块内查无此名"时报 \lower.entry\。两例断言的是 863 时期旧策略。
- 影响：任何含 ce-av 的门禁/预算测量都会带这 2 红；不构成产品功能失败，但**不得** ignore、不得改 expected 充绿、不得用成本绿代功能绿。
- owner：PLAN-982 线（入口面裁定方）或用户裁定；PLAN-1098 仅登记与保留，不单方面改预期。
- 关闭条件：二选一并留证——(a) 按 982 合同把两例改写为独立 oracle（具名入口可降级 + \erify\ 拒非法入口形状/签名，含一条真实错形状负控），不再是"不 panic/不打印即绿"；(b) 若 982 裁定回退为"只许 main"，则恢复产品侧 \lower.entry\ 并保持两例原断言。两种都要在两次独立整组运行中稳定。
- 状态：open（不阻塞 PLAN-1098 T-01；批量回归继续具名记录）。

## D-1098-02 — \atch::batch\ 组仍按旧 fence 解析已迁移为 document 格式的 case（2026-11-19 PLAN-1098 实测登记，非本包代码）

- 现象：\cargo t ace-batch\（prepared run，基面 \d20cf3f87\ + 本包 T-02 改动）12 例中 **8 红**，全部约 0.04–0.06s 即失败，首条为 \atch::batch_real_15_matches_independent_with_k1_k3_k10_and_tail\ panic：\	ests/conformance/tests/batch.rs:171 called Result::unwrap() on an Err value: "case fence missing"\。
- 根因（实证）：\crates/auto-lang/test/cases/ace-m1/closures-source-865.suite.ad\ 在 PLAN-1062（ad3df3e9\ "CF-06/07 full step+oracle authoring; migrate P4 corpus"）后 include 的是 **\closures-source-865.document.case.ad\（document 格式）**，而 \atch.rs\ 仍用 \c_av::test_batch::pilot::load\ 走旧 **fence** 解析 → 读不到围栏即报 "case fence missing"。不是产品行为失败、也不是本包改动引起（本包只改了 worker 定位方式；同组另外 4 例绿）。
- 影响：\ce-batch\ 在任何门禁/预算测量中都带这 8 红；不得 ignore、不得改断言充绿；本包按"外部既有红具名保留"处理，T-09 预算仍可按组测量但不得报该组 PASS。
- owner：PLAN-1062 线（P4 corpus document 迁移）或 \uto-lang-core::test_cases::ac_av::test_batch\ 解析面维护者。
- 关闭条件：\	est_batch::pilot\ 能按 suite 的 include 解析 **document 格式** case（与 un_suite\ 同一格式面），或该 suite 回退到 fence 且 document 迁移记录同步；两种都要在两次独立整组运行中稳定绿，且 15 例 batch 原义务不减。
- 状态：open（不阻塞 PLAN-1098 T-02；批量回归继续具名记录）。

## D-1044-01 — AAC 新增资源未覆盖项（输出字节/整请求期限）未实测（2026-11-19 PLAN-1044 复审登记）

- 现象：T-03 要求"新增未覆盖项用有界代表输入测量后记录批准支持profile，禁止无界默认"；本包冻结了 M2-A 已有五维（front 64MiB/深度 1<<20、semantics 1M 步/5s、CT root 10s）并对 AAC 新增输出字节/整请求期限给出有界约束（源 ≤64MiB 前门、语义 ≤1M 步/5s、CT ≤10s 根预算），但未做实际测量登记。
- 结论：合同冻结不受阻（无界默认已禁止、拒绝分类已冻结于 SD-01 §5）；实际测量与批准 profile 登记由后继包首用前完成。
- owner：1045（host 客户端实测）与 1051/1052（backend/驱动实测），SD-01 §5 已指向。
- 关闭条件：以真实 AAC 有界代表输入（1045/1051 实际模块）测量单编译请求输出字节与整请求期限，记录批准支持 profile（不超已冻结有界约束；超界须回具名需求决策），更新 contract-profile.tsv resource 行与 SD-01 §5。
- 状态：open（不阻塞 PLAN-1044 交付；1051/1052 具名携带）。

## D-983-01 — shell-pack-sync.py 落点陈旧（PLAN-814 迁仓后未随，2026-11-19 PLAN-983 r28 登记，owner=os/ui）

- 现象：uto-os/scripts/shell-pack-sync.py（PACK=shell.at/desktop.at/switcher.at/notification_center.at，单向 auto-os→目标）仍把目标解析为 uto-lang crates/auto-lang/assets/（PLAN-814 退役落点，该目录已不存在）；实际消费 pin 现位于 uto-ui crates/auto-ui-runtime/assets/。
- 证据：983 收口侧已核对本次 pin 与源一致——auto-ui 8dd932b8 的四件与 auto-os 5928a11:shell/* **逐字节一致**（704/761/216/231 行，sha 全同）；auto-lang 旧落点目录已空。
- 影响：同步链断裂——auto-os 后续改 shell 资产不会自动进 auto-ui pin（本次为手工 pin 刷新 8dd932b8/586b3759 补救）；脚本 run 会报"auto-lang root 未解析"。
- owner：OS/UI 线（auto-os 脚本维护方）。
- 关闭条件：shell-pack-sync.py 目标改指 uto-ui/crates/auto-ui-runtime/assets/（同 PACK 四件），同步后与 auto-os 源逐字节一致且打印目标仓 pin 版本注记；auto-lang 旧落点确认无消费方后移除引用；两次独立同步运行稳定一致。
- 状态：open（不阻塞 983 交付；983 收口侧已按单向契约完成本次 pin 与金样同步）。

## D-983-02 — rq/headless 媒体渲染族与 p073 吞吐门在全量并发下的负载假红族（2026-11-19 PLAN-983 r28 登记）

- 现象：r27 门 ui-full 的 p073_t02×2/p063/rq_matrix_t04/rq_repair_fr2/rq_probe_t01（含 0xc0000005 崩溃）与 auto-media-core 排水时限 full_channel_oracle 在**全量套件并发/机器争用**下红，隔离重放全绿（1.7–98.3s；media 三跑 1红2绿）；失败集合逐轮漂移（owner 探针 4→1 红）。
- 处置（已落）：共享门禁口径变更 726ca59bb（rq 族串行化 max-threads=1 + p073 t01/t02/t05 吞吐门 threads-required=num-cpus 独占槽位；输入/断言/预算零变化；治理维护方复核旗标）；用户裁定"负载问题跳过去，默认成成功"（r28）。
- 影响：门在机器被其他会话占用时仍可能抖红；不构成确定性缺陷（隔离绿 + 全量探针 3861/3861）。
- owner：门配置治理维护方（复核 726ca59bb）+ 各时序门 owner（如需更宽预算/串行纪律演进）。
- 关闭条件：治理维护方复核通过 726ca59bb；或时序门按负载预算重定标后在全量并发下稳定。
- 状态：open（用户裁定下不阻塞 983 收口；登记以防后续机器争用复现时误判回归）。

## D-1072-01 — `#6p` 分支内调用形与 `ace_package_sfc` 多分支控制流重放边界（2026-11-19 PLAN-1072 T-04/T-05 登记）

- 现象：组件面内联 lambda 分支体含调用语句时（如 `if .n == 0 { .n += 1; side() }`）在 `ace_ts_provider.rs:1619-1627` 显式保持 `.__evt_onclick_1` 具名缺席不铸值函数（#6p fail-closed）；包面 `ace_package_sfc`（`ace_package_sfc.rs:424-429`）对 `handler_stmts` 含 `if`/`let`（`source.age.sfc-handler-stmt`，F-R21-2）及 `view` 含 `for`（`sfc-view-for`，PLAN-1072 刀 B）仍保持具名拒绝。
- 根因：分支内效果/外部调用重放及包面多分支状态隔离需要包级控制流与外部域协调设计，1072 仅闭环了组件面 `005`/`010` 及顶层通道调用/单层 `on-if`/`lambda-if` 路径。
- owner：AutoUI / ACE WEB 后续包级控制流演进计划（继承自 PLAN-980/1072）。
- 关闭条件：完成 lambda 分支内通道调用与 `ace_package_sfc` 多分支控制流受检重放（附带负控与真实浏览器/Vue 端到端验证），取代 `.__evt_onclick_1` 缺席与 `sfc-handler-stmt`/`sfc-view-for` 拒绝边界。
- 状态：open（fail-closed 已锁定，不阻塞 PLAN-1072 交付；`m2-autoui.md` §15 已建档）。

## D-1072-02 — PLAN-1072 移交的残余 `V-TS-CONSUMER-UI` / `B-WEB` / `PLAN-982` 联合闭环项（2026-11-19 PLAN-1072 T-04/T-05 登记）

- 现象：PLAN-1072 在 `auto-ui-tools --features ace-vue` + `AUTO_UI_ACE_VUE=1` 下接管 `app.at`（`vue.rs:4173, 7684`）与 `components/*.at`（`vue.rs:4495`），且 `generate_widget_with_lane`（`ace_vue_script.rs:796-884`）仍以旧 `VueGenerator` / `ts_adapter::TypeScriptTrans` 生成底稿并仅拼接替换 `on`/`__evt_*` 体。以下四子面尚未切全默认单轨：①默认不带 `--features ace-vue` / 未置 `AUTO_UI_ACE_VUE=1` 的构建仍走旧 emitter；②`front_dir` 兄弟文件（`vue.rs:7398`）、`pages/`（`vue.rs:4350`）、`widgets/`（`vue.rs:7757`）与 `stores/` 尚未接入 ACE lane；③`computed`、`watch`、`setup`、`ext_imports`、`.Init`/`.Destroy` 与 `Widget B`（`setup`+`use{}`，`absent=[".Bump"]`）尚未下沉去 `TypeScriptTrans`；④PLAN-1072 验证夹具止于 Rust `gen_vue_project` / `incremental_compile_changed` + `@vue/compiler-sfc` + `esbuild` + Playwright Node `http`（stub `@/components/ui/*` / `BOOT_EXT_STUB`），公开 CLI（`auto gen`/`auto build`/`auto run --render vue`）派发与完整 `pnpm`/Vite 打包运行循环依 §6 交由 **PLAN-982** 联合门完成（另 `plan980_010_form_short.rs` 浏览器腿仍挂旧 `App.vue`，lane 版 010 已在 `p1072_010_product_browser_mount` 实测）。
- owner：AutoUI Vue / PLAN-982 联合收尾线。
- 关闭条件：①`auto run --render vue` / `auto build` + `pnpm`/Vite 全工程实际运行门在 PLAN-982 联合验证绿；②`pages/`/`widgets/`/`stores/` 与 `watch`/`computed`/`setup` 下沉接管并完成默认开关切换门（取代双轨拼接边界）。
- 状态：open（`m2-autoui.md` §15 已严格按当前代码边界写明，不阻塞 PLAN-1072 交付）。


## D-1079-01 — `legacy-map.tsv` 中 1078 遗留 2 行的 `source_sha16` 列存的是文档整篇哈希（2026-11-19 PLAN-1079 复审登记，非本包行）

- 现象：`crates/auto-lang/test/cases/language/migration/legacy-map.tsv` 表头声明
  `SHA16 = first 16 hex chars of SHA-256 over the original Auto source bytes`，但 PLAN-1078
  写入的两行 `legacy.aavm2.001_smoke` / `legacy.aavm2.002_hello_compile` 该列分别是
  `4a9bf96f8568ad2e` / `b5b508996ecbc910`——经复审按同口径重算，Auto 源代码字节哈希应为
  `ce7731aed91c240e` / `defffe73cc1d5a85`；表中值等于**文档整篇**哈希（设计文档
  `av-autovm-legacy-case-map.md` 的「作者文档SHA16」列口径）。
- 影响：仅影响来源指纹列的口径一致性；两行的 canonical 映射、状态（research-hold）与原
  oracle 文本不受影响。PLAN-1079 的 68 行经逐行重算**全部一致**。
- owner：PLAN-1078 归档后的迁移表维护者（下一 AVP 批次或 1068/985 完整门）。
- 关闭条件：二选一并留证——(a) 按表头口径重算这两行的 Auto 源 SHA16；或 (b) 在表头/行内
  明确区分「文档 SHA16」与「源 SHA16」两种列口径，并同步 PLAN-1078 行（不得只改本包新行）。
- 状态：open（不阻塞 PLAN-1079 的 F-01/F-02 修复与交付）。

## D-1079-02 — 词法器把数字体后的 `.成员` 并入数字 token（2026-11-19 PLAN-1079 修复轮登记，非本包引入）

- 现象：`1.5f32.as(f64)`（类型化字面量后直接点调用、不加括号）被词法器整体当作一个
  affix-num token，报 `source.unsupported`：`suffixed/radix/float numeric literal \`1.5f32.as\`
  is not part of this source profile`；而 `(1.5f32).as(f64)` 与 `let a = 1.5f32` + `a.as(f64)`
  均正常。数值语义本身正确（1.5 加宽无误差，已实测）。
- 归属：ACE 词法/语法面（`crates/core/src/source/cst/lex.rs` 的数字体扫描），该"吞点"行为
  **早于 PLAN-1079**（本包只改 `decode_typed_literal` 的 body 切分，不涉及词法 token 边界）。
- 影响：只影响"字面量后直接 `.方法`"这一书写形；不产生错误数值，不静默接受非法源。
- owner：ACE 词法/syntax 面（下一触及该文件的批次或 1080 调用面计划）。
- 关闭条件：数字体的 token 边界在遇到 `.` 后跟标识符起始字符时终止（`1.5f32.as` 切为数字 +
  `.as`），并补一条正例断言（`1.5f32.as(f64) == 1.5d` 与 `(1.5f32).as(f64) == 1.5d` 同真）；
  修复后在 `ace-syntax` + `case-av-language-parity` 复跑稳定。
- 状态：open（不阻塞 PLAN-1079；规范写法已覆盖，债务具名不静默）。

## D-1045-01 — A2R 端 argv 读取经 host_diag 模块时形状非确定损坏；V-05 argv 子腿具名阻塞（2026-11-19 PLAN-1045 T-09 登记，复审轮加重）

- 现象：argv 数据经含 `host_diag.at` 的程序读取时**内容与长度均会损坏，且随程序形状非确定漂移**：
  复审轮内多个曾全绿的专职 exe 形状（main 直调 `args_tail_ok(args())`、env 读根、wrapper 帧）随后读到 201/205，
  连尾部长度检查（`t4.len() != 7`）也红；而更早的会话内探针曾以完全相同形状记录全量 equal() 绿、
  尾参码点逐位正确（20013,25991,45,49,48,52,53）与 n=6/长度向量 18,5,9,0,3,7 正确。
  复现：`experimental/ace/aac/host/host_diag.at` 的 `args_tail_ok`/`argv_shape` + 专职 main
  （参数 `["αrg 空 格","two words","","a\"b","中文-1045"]`），多形状下红绿漂移。
- 影响：V-05 的"argv 值不变性"子腿**无稳定保留绑定**——按计划纪律（缺来源须具名阻塞该切片，不 fallback），
  该子腿具名阻塞本债务关闭；PLAN-1045 不交付弱化版绿绑（曾试 shape 级 oracle 亦红）。
  会话内探针证据（全绿等值 + 码点逐位）已折叠记录于 PLAN-1045 §9 复审轮收据。
- owner：a2x-rust runtime/降层 owner（argv 区域/字符串驻留在多函数程序下的稳定性）。
- 关闭条件：上述复现形状稳定全绿（内容 equal + 长度 + 码点）；由 owner 修复后把
  `v05_argv_invariance` 用例按 PLAN-1045 §9 复审轮记录的形状接回 ace-aac-host 并复跑全绿。
- 状态：open（阻塞 V-05 argv 子腿；其余 V-05 腿已保留全绿）。

## D-1109-ABI-C-RUNTIME-PIN — ABI 源外调的 C 运行时摘要已漂移

PLAN-1109 冻结 `ace-abi` 运行中 25 条 `source_foreign` 用例失败。以变更前 f8311d8cf 在同一工作区重新准备并执行该名称段，所得 25 个失败 ID 完全相同。纯摘要断言比较出当前 A2C 运行时摘要 `0a4f68e3…` 与签入值 `bd260a8b…` 不一致；其余恢复类用例报 `foreign.authority.runtime-or-emitter`。原测试保持入选，命令和用例清单见 PLAN-1109 §9。

- 主责归 ABI 源外调和 A2C 运行时维护方。关闭条件是按正式信任来源复核摘要变更，同一完整 ABI 目标确认原 25 条测试的真实恢复结果。
- 同次 `ace-facade` 基线重放的 `p969_t02_console_lane_grants_and_capture` 属现有 D-1098-01 控制台具名入口断言问题。它维持失败计数，维护归属和关闭条件沿用该项。
- **同族补充（2026-11-29 PLAN-1148 merge 门观测）**：`ace-adapters` 组的 `test_cases::abi::source_protocol_tests::source_parent_oracle_failure_rejudges_the_same_compiler_root_without_caching_pass` 报同一 `abi worker error restore: foreign.authority.runtime-or-emitter`（118 ok / 1 failed）；基线版本上同一断言同样 FAILED。并入本条族的基线清单，关闭条件同上。

## D-BATCH-01-PINS-STALE — auto-lang-core aac_baseline/obligation_ledger 身份与收据钉过期（OPEN，2026-11-22）

批量回归（last_covered 1109→1114，触发 PLAN-1050）首次完整执行 auto-lang-core（1682 用例）：aac_baseline v01–v06 与 obligation_ledger p985_* 共 11 例红——`docs/specs/ace-migration/m2-certification.md` 身份钉（pin 045340642830E6B0 vs 实际 6eb773b2…）与 `docs/specs/ace-migration/m2-numbers.md` 收据钉（pin 8f10b476C76D8AC4 vs 实际 b776a27d…）过期；两规范分别被 PLAN-985（95c7fbad8）与 PLAN-1096（b8e2edf6e）正式改写但 checker 钉未同步。owner=aac_baseline/obligation_ledger checker 维护方（985/1096 spec as-built 线）；关闭条件=按现行规范 as-built 状态复核并刷新两处钉，同一 auto-lang-core 完整段重跑全绿。非 PLAN-1050 归因（其落地集未触及 checker 与上述规范）。

## D-BATCH-02-PLAN988-ARCHIVE — plan988_byte_consumers 在 prepared archive 运行模式缺 rlib（CLOSED 2026-12-13，PLAN-1351）

批量回归中 auto-generation-core plan988_byte_consumers 5 例红：`newest_rlib` 在 archive 运行模式下从测试二进制解包目录（非 target/debug/deps）找 rlib 失败（expect「Cargo must build the current core dependency before this consumer test」）。owner=批量选择机制（PLAN-1108/D-1051-BATCH-SELECTION 线）与 plan988 字节消费者测试维护方；关闭条件=archive 运行保留 rlib 依赖定位或该组改显式 cargo-parented 上下文，同组复跑全绿。非 PLAN-1050 归因。
- **关闭记录（2026-12-13，PLAN-1351）**：与 D-1014-P988-BUDGET 同一测试文件。归档模式的 rlib 定位由 `096acdebe2`（PLAN-985）修复，文件其后在 `7024416e1e`（PLAN-1317）随旧 VM 删除。


## D-1121-MAP-PARAM-ANNOTATION — 迁移 HashMap/HashSet 类型不可作函数形参注解（CLOSED，2026-11-24）

[PLAN-1131](archive/1131-av-stdlib-public-types-and-legacy-imports.md) 关闭：形参/返回/字段/局部注解在程序未声明同名类型时绑定到构造器回答的同一嫁接记录；跨函数值面语义已明确（各函数自身观察，见 ace-collections PLAN-1131 增量）；`av.parity.1131.public-types` 29 例全绿。下文为原记录。



[PLAN-1121](archive/1121-av-stdlib-map-set.md) 复审探针发现：普通 Auto 面的迁移容器（`__std_HashMap`/`__std_HashSet`，mangled 嫁接名）
**无法被用户书写为函数形参/返回注解**——`fn read(m HashMap) …` 的 `HashMap` 类型引用按
`source.undefined`（rec_index 无此名；grafted 类型名不暴露给用户源）具名拒。变量内联使用
（构造/方法链/作实参传入）全部正常；该边界不在 1121 首批合同（旧 15 用例无跨函数传递面）。
owner=普通面迁移容器下一切片（全泛型切片 963 线或暴露稳定容器类型名）；关闭条件=形参/返回可注解
且跨函数 face 跟踪语义明确，具名用例复跑全绿。非阻塞。

### D-ASE-1111-HTTP-ROUTE

AutoWeb VM/Gallery proxy 的旧 013 路由表会先匹配动态 DELETE /api/todos/:id。 DELETE /api/todos/completed 因而返回 400。基线和本地绑定后的旧 HTTP 样本均复现，仅对照复制件调换注册顺序后返回 true。AutoWeb 路由 owner 可用[PLAN-1111](archive/1111-ase-local-todo-service.md) 的对照重新验证固定段与参数段的重叠。

## D-1123-01 — M2Build 发布收据十六进制嵌入全部工程产物，受 783 暂存预算 8 MiB 限制（OPEN，2026-11-23 PLAN-1123 work 登记）

`experimental/ace/crates/m2-build/src/driver.rs` 把一次构建的全部产物（ABC、provider DLL、manifest）十六进制嵌入一份 `BuildReceipt` 载荷写入 783 托管存储；存储对暂存副本计两份（staged + CAS tmp），上限 `STAGING_BUDGET = 8 MiB`（`experimental/ace/crates/artifacts/src/store/mod.rs` §5.4 合同）。原始产物因此须 < ~4 MiB。

- 观察：AV/Rust 标准库单元带 rustls 依赖时，未优化 dev DLL 3.1–3.4 MiB，工程发布即 `m2build.store: put: ResourceExhausted("transient ... staged 7207764 + CAS tmp 7207764 exceeds budget 8388608")`；选择 `json` 层（serde_json）的工程同样逼近该线。
- PLAN-1123 处置（未改任何预算）：生成的 provider cargo 单元在 dev 档内对依赖闭包取 `opt-level = "s"`（单元本体仍不优化），DLL 降至 1,824,256 B=1.74 MiB（`str`+`tls` 选择）与 1,934,336 B=1.84 MiB（整单元）；工程道以 `str`+`tls` 选择交付分发证据。
- 残余：整单元距上限的余量随 ABC 体积变化（收据≈2×十六进制(DLL+ABC)，再计暂存两份；未做整单元实测发布），依赖增长即可能再次不可发布。结构性修复（收据按引用记录大产物，或提高暂存预算）属 783/978 owner，预算为用户裁定，本计划不代决。
- 关闭条件：M2Build 能发布不小于整单元现尺寸两倍的 provider 产物并有具名用例；或 owner 明文接受现上限并把覆盖矩阵 B-12 写入分发合同。

## PLAN-1054 T-10 具名债务：core_hir verify 阶段每条目表扫描族（1050 年代既有）

- **现象**：dense mir（59,546B/8505 行）`ERROR resource.semantic`@确定性字节；V-G1b 尾段与
  V-G1d（全树 S 单包 mir）同被阻塞。
- **根因**（实测归因，非假设）：verify_binary/verify_call 每表达式全扫 args+find_row(exprs)+
  has_budget 按表尺寸批量扣燃料；verify_blocks 每 block 全扫 statements（真二次方）。
  master 同构；分页解锁规模后暴露。非 T-10 回归。
- **修复设计**：statements 按 row 计数排序桶链 + expr_pos/defs_pos/blocks_pos 直通索引
  （expr_pos/arg_index 已落地先例）+ has_budget 随真实工作量重标；冻结 oracle 安全网=
  ace-aac-syntax 组内 aac1050 mir 全组。
- **关闭条件**：dense mir 全链产出 ABC + gen-next 全树 S 单包编译通过 + 上述组原样绿。
- **登记**：2026-11-23，PLAN-1054 work 阶段，owner=下一会话 work（handoff 轮 60-61 全文）。
- **后继 owner（OPEN，2026-11-26）**：[1142](1142-aac-cl-compiler-implementation-and-hir-verification.md)。现行 `core_hir.at::build_views` 已对实参、表达式、块与语句建索引。先在当前冻结路径复验原 dense 输入、全树单包及 1050 MIR 回归，按结果补残余修复或凭实证关闭。

## D-1129-01 — AV 上程序算出的负 `int` 实参生成畸形帧，派发前失败（CLOSED，2026-11-25 PLAN-1133，原登记：2026-11-24 PLAN-1129 修复轮 1 探针发现，早于本计划）

- **关闭记录**：[PLAN-1133](archive/1133-av-python-mixed-program-compatibility.md) §7/§9。实际位置与命名 payload 按渲染后的字节数入帧，包含 i32 最小值。双端符号用例及 AV 真实派发通过。

- **现象**：AV 上，Python 调用的 `int` 实参只要在运行时为负，运行就以 `foreign.frame: p967.frame/2 rejected: payload not LF-terminated` 结束，Python 未被调用。与由哪种表达式得出负数无关：`var a = 1`、`var b = 2`、`repr(a - b)`，返回负数的函数，先绑定到局部变量，一元负号 `repr(-n)`，结果为 -10 或 i32 最小值，全部相同。非负的运行时整数与负整数字面量（`repr(-3)`）正常。A2PY 传递负数本身。
- **根因**：冻结 helper `__py_dlen`（`experimental/ace/crates/core/src/source/py.rs`）只数非负值的十进制位数；`__py_chunk_i` 用它声明 payload 长度，而 `$n` 渲染出 `-3`（2 字节），声明比实际少一位。1026 的注释假设帧线路只携带非负 i32；1107 放行运行时整数实参后该假设不再成立。PLAN-1129 没有改这两个 helper。
- **PLAN-1129 处置**：未修，本计划的合同是浮点实参。取负实参语料 `python-float-args.case.ad` 的 `negated-operands` 只含浮点形态；整数形态由 `ace-a2x-python` 的 `generated_python_negates_an_int_argument` 只在 A2PY 侧钉住；AV 规范的「已知边界」写明。
- **owner**：AV py 车道（1026 helper）维护方。
- **关闭条件**：`__py_dlen` 对负值计入符号位（含 i32 最小值）；`repr(a - b)`、`repr(-n)`、`round(2.5d, ndigits: -digits)` 在两端通过，整数形态补回上述语料；届时只在 A2PY 侧的钉可以移除。

## D-1129-02 — SDK 运行兼容「`/2` 需求遇 `/1` 供给」只有哈希层用例（OPEN，2026-11-24 PLAN-1129 复审 r2 观察 R-07）

`m2build.compat.symbol-signature` 的这条路径只由构造成立：唯一的需求生产者是 `ConsumerRequirements::native_program`，所有带帧符号的签名哈希（含 `/1` 的）都变了，仓内没有钉值可据以断言一次真实的供需错配。owner=M2Build 运行兼容；关闭条件=一条端到端用例，带 `/2` 帧声明的工件对上只声明 `/1` 的 SDK，得到具名 `m2build.compat.symbol-signature`。非阻塞。

## D-1129-03 — `.as(float)` 收窄溢出时两端失败形态不同（OPEN，2026-11-24 PLAN-1129 复审 r2 观察 R-08，早于本计划）

两端都失败，但 AV 是 `av.trap.float-overflow`，A2PY 以未归类的 `OverflowError` 退出 1。`a2x_cast_f32` 与 AV 的陷阱都早于本计划。owner=A2PY 异常映射；关闭条件=A2PY 把该溢出映射为与 AV 相同的陷阱类别，并有双端用例。非阻塞。

## D-1129-04 — AV 普通语言入口的 2 秒墙钟含第三方包导入，torch 冷缓存必超（OPEN，2026-11-24 PLAN-1129 复审 r2 观察 R-09）

2026-12-19 PLAN-1397 在 Aunix 复现。S 第 12 批第 67 格 `torch-lr-computed` 初跑超时，同代同包同预算重放完整语言阶段通过。保留首次失败，未证明冷缓存稳定。

`torch-lr-computed` 在 torch 冷缓存导入时以 `av.resource.execution-wall` 出错（实测 3055 ms、7770 ms、7960 ms），缓存热后通过。该属性早于本计划，1127 的 torch 用例同样暴露。预算是既有裁定，本计划不改。2026-11-24 修复轮 3 增补：把安静判据放宽到「0 构建/测试进程且 CPU 均值 < 15%」后，3 个安静窗口（CPU 5.2%、13.7%、9.5%）里的重放仍全部越界（2712、3295、8189 ms），安静机器上连跑三次为 7271（冷）、2921、2903 ms；同一轮语料组里 1127 的三个 torch 用例在同一环境下 2308–2861 ms 通过，说明本例的调用量本身就压在 2 秒上，不只是导入冷热。owner=AV 执行预算；关闭条件=预算对导入阶段另有口径，或 owner 明文接受「训练类用例须在空闲且缓存热的环境重放」并写入用例说明，或该用例改到墙钟内（减少训练步数或给语料显式墙钟）。 2026-11-26 PLAN-1137 merge 增补：范围并入 `py.reflected.1137.torch-both-sides`、`py.reflected.1137.torch-runtime-left-values` 与 1136 的 `py.operators.1136.python-object-on-the-right`——同样只做一次 torch 导入加少量运算；空闲机器串行重放 12 次 2 次 `execution-wall`，全并集负载下偶发 ERROR、空闲并集里通过（约 2.0 s）。

## D-1129-05 — 浮点字面量不支持指数记法（OPEN，2026-11-24 PLAN-1129 复审 r2 观察，早于本计划）

`1.0e3` 被判 `source.literal-range`；不带指数的长写法解码与 Python 一致（23 个字面量相对误差全为 0）。owner=语言字面量解析；关闭条件=指数记法按 IEEE 规则解码并有对照用例。非阻塞。

## D-1129-06 — 默认工具档下 `ace-native` 有 22 个 `sched_m2_1067` 用例链接失败（OPEN，2026-11-24 PLAN-1129 work 观察）

默认工具档（不带 `--debug-tools`）下报 `undefined symbol: mn_pio_state_address` 等，由 `ac_sched_runtime.lib` 引用；同一提交换调试工具档后其中 21 个转绿。`ace-sched-runtime` 只依赖 `ace-text-runtime` 与 `windows-sys`，PLAN-1129 未触及。本机其余 `ace-native` 回执均为调试工具档。owner=调度器运行时的工具档准备；关闭条件=默认工具档下该组通过，或默认档正式退役并从文档删除。

## D-1129-07 — A2PY 对象 helper 在 worker 的 `run-py` 身份里没有独立轴（OPEN，2026-11-24 PLAN-1129 work 观察，早于本计划）

`a2x_py_text` 在 `PY_OBJECT_HELPERS`，其内容哈希只在工程入口（m2-build 的 `python-object-runtime` 轴）进入身份；worker 的 `run-py` 身份只含运行时正文哈希（运行时每次重新发射）。对象 helper 单独变化时 worker 一侧没有身份轴。PLAN-1129 两个 helper 同时变化且正文哈希已变，不受影响。owner=A2PY 运行时身份；关闭条件=worker 侧为对象 helper 建立独立身份轴，或 owner 明文接受「worker 每次重新发射运行时，故不需要缓存身份」并写入规范。

## D-1129-08 — 带 `use.py` 的程序里，带闭包实参的列表高阶调用在 bind 阶段失败（CLOSED，2026-11-25 PLAN-1133，原登记：2026-11-24 PLAN-1129 复审 r3 探针发现，早于本计划）

- **关闭记录**：[PLAN-1133](archive/1133-av-python-mixed-program-compatibility.md) §7/§9。闭包局部索引与外层 Python 对象事实隔离，真实捕获按闭包槽重映射。两个后端的 map/filter/find/any/all 与短路用例通过，含 List<int> 对照。

- **现象**：不带 `use.py` 时，`let xs = ["a", "bb"]` 加 `xs.all((s Str) => s.len() > 0)` 在 AV 上正常输出。加上 `use.py builtins: repr` 后同一写法在 bind 阶段失败：`xs.all(…)`、`xs.filter(…)` 报 `source.py-domain: this operator on a Python object is outside the v1 op set (add/sub/mul/truediv)`，接着报「`all`/`filter` expects a callback … returning bool」，也就是闭包体里的比较被当成了对 Python 对象的运算；`xs.map((s Str) => s.len())` 在 A2PY 上报 `verify.type-mismatch: expr e2: param 0 (i32) does not match eval_args[0] (Str)`。AV 对 `all` 给出同样的 bind 诊断。
- **根因**：没有确立。PLAN-1129 没有改解析器里处理闭包与 Python 对象的代码。
- **owner**：py 车道前门与 1120 列表高阶调用的交互。
- **关闭条件**：带 `use.py` 的程序里，`map/filter/find/any/all` 的闭包实参在两端的结果与不带 `use.py` 时相同，或前门给出原因准确的具名拒绝。

## D-1129-09 — 对 Python 对象取负被前门放行并按 i32 处理（CLOSED，2026-11-25 PLAN-1133，原登记：2026-11-24 PLAN-1129 复审 r3 探针发现，早于本计划）

- **关闭记录**：[PLAN-1133](archive/1133-av-python-mixed-program-compatibility.md) §7/§9。两端共享绑定层对对象一元负号报 source.py-domain，指出先提取 Auto 数值。合法转换、原对象输入矩阵、两端源位置，以及负例的 AV 零派发和 A2PY 零发射均有验证。

- **现象**：`var o = complex(0.25d, 0.0d)` 时 `repr(-o.real)` 原生得 `-0.25`；AV 上以 `foreign.frame: p967.frame/2 rejected: payload not LF-terminated` 失败，A2PY 上得 `0`。不跨界的 `print(-r)`（`r = sqrt(0.25d)`）在 AV 上打印句柄的相反数（实测 `-2`），A2PY 报 `a2x.unsupported-expr`。`repr(-o)`（复数）在 A2PY 上以未归类的 `TypeError: int() argument must be … not 'complex'` 退出 1。先提取再取负是对的：`repr(-sqrt(0.25d).to(double))` 得 `-0.5`。
- **根因**：解析器只对数值操作数做带类型的一元负号，其余操作数回退为 i32 且不拒绝（`experimental/ace/crates/core/src/source/resolve.rs` 的 `Task::UnaryOut`，来自 `a505011bd7`）。Python 对象是 i32 形状的句柄，所以 AV 读到的是句柄本身；A2PY 的 `NegI32` 发射 `a2x_neg(对象)`，即 `-int(对象)`。
- **与 PLAN-1129 的关系**：R-01 的修复让 A2PY 在「取负的 Python 对象作 Python 调用实参」时选中一元节点，症状从「传入操作数本身、丢符号」变成「截断为 0 或崩溃」。复审 r3 的 R-11 要求修复轮处理这个回归面；修复轮 2（`3c7aebf5f`）让 A2PY 的查找对这类操作数回到修复前的行为（调用结果与对象局部变量原样传入），并用 29 格矩阵钉住。本条继续覆盖整个形态：AV 一侧读到的是句柄的相反数，A2PY 一侧仍然丢符号（`-sqrt(0.25d)` 传 `+0.5`），属性读取后的取负在 A2PY 上截断为 0。
- **owner**：py 车道前门。
- **关闭条件**：两端对 Python 对象的一元负号给出具名拒绝并提示先 `.to(double)`，或正式支持；AV 不再打印句柄的相反数。关闭时同步更新 `ace-a2x-python` 矩阵里的 10 格 Python 对象预期。

## D-1129-10 — `p967.frame` 的长度与计数字段接受前导零和前导负号（OPEN，2026-11-24 PLAN-1129 复审 r3 探针发现，967/1026 既有行为）

- **现象**：AV 校验器与生成的 shim 解码器逐行相同地接受 `d 05`、`d 0000000000000005`、`d -5`、`d -05`（与 `d 5` 载同一个值），计数 `p 00`、`p -0`、`k 00`，以及 `/1` 的 `i 003`、`i -0`、`i +42`、`o 007`；带 `+` 的长度被拒绝。
- **根因**：`split_decimal`（校验器）与 `__f0_decimal`（解码器）跳过开头的 `-`，不限制前导零；整数与句柄 payload 用 `str::parse`。PLAN-1129 的 `/2` 帧按「布局不变」继承了这套解析。发射端总是写规范形式。
- **说明**：这是 `/1` 布局的既有行为。PLAN-1129 的合同要求 `/1` 行为不变，所以没有在该计划里改；规范里「一个值只有一种编码」一句只应理解为说字三元组 `<w2> <w1> <w0>`。另外，校验器与解码器对四种非浮点的畸形帧给出的原因字符串不同（`n` 带负载、`b` 负载不是 0 或 1、接收者头带尾随文本、接收者长度超过上限），接受与否则一致。
- **owner**：967 tag 帧线路。
- **关闭条件**：长度与计数字段只接受规范十进制（无前导零、无负号），两个实现的原因字符串对同一字节集逐字相同；或 owner 明文接受现行为，并把规范改写为「解码接受这些等价拼写」。

## D-1129-11 — Python → Auto 的 `.to(double)`/`.to(float)` 提取对无穷与 NaN 两端不一致（OPEN，2026-11-24 PLAN-1129 修复轮 2 探针发现，早于本计划）

- **现象**：`var o = float("inf")` 后 `o.to(double)`，AV 以 `PyException ValueError: py.float-boundary: non-finite/subnormal value rejected (v1)` 结束运行，A2PY 打印 `Infinity`；`float("nan")` 配 `.to(float)` 同理，A2PY 打印 `NaN`。有限值（`float(0.5d)` 配 `.to(double)`）两端都得 `0.5`。
- **根因**：AV 的 provider 对非有限与非正规值具名拒绝（`experimental/ace/crates/foreign-contract/py/py_bridge_provider.rs`，PLAN-1026 的出站合同）；A2PY 的提取 lowering 不设这个界。PLAN-1129 没有改两侧的提取路径，它的合同也写明出站合同不变。
- **owner**：py 车道的出站提取合同。
- **关闭条件**：两端对出站的非有限值与非正规值给出一致的结果（都具名拒绝，或都按既定规则保留），并在两份规范的出站合同里写明。

## D-1129-12 — master 侧两条 AV 语料红：`av.parity.1082.empty-array-rejects` 与 `av.parity.1084.boxed-nil-arithmetic-script-catch`（CLOSED，2026-11-24 PLAN-1129 merge 门发现，早于本计划、不属本计划）

**CLOSED（2026-11-25，PLAN-1139 T-05/T-05b 交付 `7400bd255` / `20ce08c49`）。** `empty-array-rejects`：PLAN-117 给 AGE 执行面定的 `List(Dyn)` 默认被 `is_text() || is_collections()` 带到普通 AV 面（PLAN-1078 又把 Auto 面并进 `is_collections()`），现收窄到 checked AGE execution，AV 面恢复具名 `source.array-lit-empty` 拒绝。`boxed-nil-arithmetic-script-catch`：`.as` 车道的 null TypeError 守卫（`guard_boxed_nil` + `script_type_error`）此前被 PLAN-117 的单侧 `Dyn` coerce 抢在前面而永远够不着（只剩不可捕获的 `av.trap.dyn-type`），现把守卫移到 coerce 之前；语料经真实源入口返回 42，文案 `TypeError: unsupported operand type(s) for +: 'NoneType' and 'int'`。新增 `plan1139_script_dyn_type_error.rs`（4 例）固定文案、未捕获文本与 `.at` 边界。语料冻结并集 584 PASS / 0 FAIL / 1 ERROR（唯一 ERROR 是 D-1129-04 的 torch 负载敏感项）。

- **现象**：PLAN-1129 的 merge 门（`c96bd10cb`）跑语料组时，这两条 AV 用例非 PASS。`empty-array-rejects` 期望 `stage: resolve` 的 `source.array-lit-empty` 具名拒绝，实际 success；`boxed-nil-arithmetic-script-catch` 期望捕获类型错误后 exit 42，实际 `av.trap.dyn-type`。
- **主检出对照**：用 master-only 工具（从 `365d38772` 单独准备，清单 `7f9566b2ee9959a9`）重放，失败消息逐字相同；PLAN-1129 的 9 个提交不含这两条用例与其解析/求值路径。原始输出在 `D:/autostack/plan-artifacts/plan-1129/t06/m01-master-baseline-cases.txt`（该目录已随 merge 删除，结论已折入归档计划 §9「merge」）。
- **owner**：PLAN-1068 / PLAN-117 一侧（master 上 `[]` 字面量与 dyn-type 捕获的当前行为），以及语料期望的维护者。
- **关闭条件**：两条用例在 master 上重新通过，或语料期望按已批准的语义变更改写并记录理由；下一次到期批次回归（`cargo t all`）应把它作为已知红或新增红显式列出。

## D-1125-01 — master 的 `stdlib/ace/asm/list.at` 含私有 `fn`，graft `std::list` 的 AV 用例 38 条编译失败（CLOSED，2026-11-24 PLAN-1125 merge 冻结并集发现，早于本计划）

**CLOSED（2026-11-25，PLAN-1139 T-02 交付 `a114487f5`）。** 归因更正：assembled 聚合面接受私有 `fn`，真正越界的是 `join_into` 里的索引读 `xs[i]`（grammar `auto-source.at:3600`；CST 恢复把诊断报在 `fn` 记号上）。改成 `.get(i).clone()` 也救不回来（本面禁止把整只 owned `Str` 元素当值读，`verify.view-escape`），且 `pub fn join` 是冻结 11 名 surface 之外的第 12 名、并会以未 mangle 的自由名与用户同名 `fn join` 冲突——故删除 `6c90a3569` 遗留的两个不可达函数，语言级 `.join(sep)` 仍由 resolver 脱糖承担（`plan118_join` 不变）。关闭证据：38 项装配红全部转绿（`stdlib_asm_972` 13 / `stdlib_sys_973` 11 / `bstr_1064` 5 / `kv_zip_1064` 4 / `sys_d01_d06_1064` 3 / `v10_layers_972` 1 / `probe972` 1），新增 `plan1139_v02_assembled_list_surface_is_the_frozen_eleven` 固定 11 名表面。

- **现象**：`cargo t ace-av` 在 master `38d2b86ce` 上 51 红（继承基线 13 + 本条 38），失败信息一致：`"std::list" … source.unsupported `fn` is not part of this source profile @1526..1528`。涉及 `stdlib_asm_972_*`、`sys973_*`、`bstr_1064_*`、`kv_zip_1064::v03_*`、`v10_layers_972` 等。
- **来源**：提交 `6c90a3569`（PLAN-118）在 `list.at` 新增 `pub fn join` 与非 pub 的 `fn join_into`；asm 标准库 profile 不接受私有 `fn`。
- **owner**：PLAN-118（AV live session 列表读 / list join）。
- **关闭条件**：`list.at` 恢复为该 profile 可编译（`join_into` 改为 profile 允许的形式或移出），`cargo t ace-av` 回到 13 红继承基线。

## D-1125-02 — 被误跟踪的构建副产物 `.c-build-parity1093_c/`（OPEN，2026-11-24 PLAN-1125 work T-01 发现，早于本计划）

- **现象**：`experimental/ace/crates/foreign-contract/c/parity1093_c/.c-build-parity1093_c/` 被跟踪，含 696B `.obj` 与 `.c/.h` 镜像。它是 `open_c_provider` 写在源目录旁的副产物（1094 入库），不是 provider 输入。
- **owner**：ACE foreign-contract。
- **关闭条件**：`git rm -r --cached` 该目录并加入忽略规则；PLAN-1125 的准备器已改为暂存后再编译，不再在源目录生成它。

## D-1125-03 — `ac.source.language.av/v1` 在 AV worker 上不是必需能力（OPEN，2026-11-24 PLAN-1125 复审观察 O-01，早于本计划）

- **现象**：普通链与 foreign 链上，仅给 `['console.stdout']` 甚至空 caps 的 `fn main() int { return 6*7 }` 仍 success；与 `language_source_worker.rs` 中"declared caps enter the source admission axis"的注释读法不符。
- **owner**：AV 语言源 worker。
- **关闭条件**：裁定该能力是否应为必需，并补一条缺该能力被具名拒绝（或明确记录为可选）的用例。非阻塞。

## D-1125-04 — C provider 描述符不记录构建参数与工具链身份，DLL 不可位级复现（OPEN，2026-11-24 PLAN-1125 复审边界）

- **现象**：同一份 `parity1093_c` 源多次准备出的 DLL SHA-256 各不相同（PE 时间戳等），稳定的只有 `provider_digest`（头 blake3）与 `source_sha256`。cl 版本、include 闭包、`-O1` 不进描述符；签名由 manifest 的 `contract_digest` 在 `admit` 内覆盖，未单独绑定。PLAN-1125 §5 的"绑定签名与构建参数"因此只做了输入与输出身份，未做构建参数。
- **owner**：ACE ABI prepare lane。
- **关闭条件**：描述符记录工具链身份与构建参数，且 worker 或准备收据对其重验。非阻塞。

## D-1125-05 — `ace-abi::source_resources` 的 3 条 `source_foreign` 基线红未入继承清单（OPEN，2026-11-24 PLAN-1125 merge 冻结并集核对）

- **现象**：`native_lower_emission_reserves_instruction_and_span_capacity_before_allocation`、`native_lower_container_admission_covers_blocks_stack_slots_and_final_copy`、`native_foreign_call_reserves_declaration_and_arguments_and_releases_evaluation_scratch` 在 master 尖端与带 PLAN-1125 的分支上同为红（同环境基线双向差集为空）。1109 归档的 25 条基线清单不含这 3 条（当时该组执行 314 条，现为 369 条）。
- **owner**：ACE ABI source_foreign（与 D-1109-ABI-C-RUNTIME-PIN 同族，待 owner 确认）。
- **关闭条件**：并入该族的基线清单并给出根因，或修复后在 master 上转绿。
## D-1131-CROSS-FN-FACE — 容器值面的调用点不做静态核对（OPEN，2026-11-24）

[PLAN-1131](archive/1131-av-stdlib-public-types-and-legacy-imports.md) work T-01/T-02 发现。被调函数可向调用者的 map 加入另一值面的条目；值面按各函数自身观察追踪，调用点静态不可判定。运行时面检查兜底：调用者用统一 `get` 读该条目走受检失败通道（ValueError，可 catch，owner 存活），不产生静默错读。owner=普通面迁移容器下一切片；关闭条件=签名可表达值面，或两遍解析后在调用点具名拒。

## D-1131-VAR-LET-ANNOTATION — 普通面的 `var`/`let` 未知类型注解静默通过（OPEN，2026-11-24）

[PLAN-1131](archive/1131-av-stdlib-public-types-and-legacy-imports.md) work T-01 基线探针发现，早于本计划。普通 Auto 面 `var x 未知类型 = …`/`let` 不报类型错，注解只作推断期望、诊断被丢弃（`resolve.rs` 局部声明路径的 discarded diags），接收者按值类型解析。字段/形参/返回注解位会具名拒。关闭条件=未知记录类型在局部注解位具名拒，且既有语料无回归。

## D-1131-PARAM-RETURN — 形参收到的资源记录容器不可直接返回或存入记录（OPEN，2026-11-24）

[PLAN-1131](archive/1131-av-stdlib-public-types-and-legacy-imports.md) 复审 R-1131-05 发现，既有规则。`fn id(m HashMap) HashMap { return m }` 被 `mir.return-type` 拒；`return m.move` 为 `mir.move-type`；`W { m: m }` 为 `mir.aggregate-field-type`。带 `List<int>` 字段的用户记录同样如此，普通无资源记录形参可返回。当前合同：只有被调方局部构造的容器可返回。owner=所有权/借用切片；关闭条件=形参资源记录可经显式移动语义返回或存入，或有具名诊断指向替代写法。

## D-1131-PACKAGES-LANE — 并入冻结装配集的多文件 `packages` 装配线无容器与旧导入嫁接通道（OPEN，范围缩小，2026-11-24）

**范围更新（PLAN-1131 r2，提交 `c7e04b756`）**：普通 AV 的多模块入口是 Auto 包闭包（`bind_packages_auto`），容器公共类型与 `use auto.str`/`use auto.result` 已在其上交付（`plan1131_multi_module.rs` 15 例）。本条只剩并入冻结装配标准库集的 `packages-aggregates-ct` 装配线（无记录类型嫁接通道）；V-01 的“多模块”口径已由用户裁定并兑现。下文为原记录，其中“多文件包面没有做”的表述以本段为准。



[PLAN-1131](archive/1131-av-stdlib-public-types-and-legacy-imports.md)。`HashMap.new()`、`StringBuilder` 与 `use auto.*` 只在单文件普通面交付；多文件包面（`use pkg.module.symbol`）没有嫁接通道。该线另有基线红 [D-1125-01]（`std::list` graft 用例编译失败，owner PLAN-118）；本计划把未准备工作树里 `stdlib_asm_972` 13/15 红归到该条，属按症状推断、未经独立核实。关闭条件=该线自己的容器/导入切片，且 V-01 的“多模块”口径经用户裁定。

## D-1131-RESULT-STR-PAYLOAD — `Result.Ok("y")` 以借用视图作载荷被拒且无跨度（OPEN，2026-11-24）

[PLAN-1131](archive/1131-av-stdlib-public-types-and-legacy-imports.md) 复审 R-1131-06 发现，既有行为：内建 `Ok("y")` 同样被 `mir.type.variant-payload` 拒，`Result.Err(2)` 可用。新限定构造与内建写法一致。关闭条件=字符串字面量作 Ok 载荷可用，或诊断带跨度并说明替代写法。

## D-1131-MASK-NOTES — 旧导入抹空的两处代码备注（CLOSED，2026-11-24）

[PLAN-1131](archive/1131-av-stdlib-public-types-and-legacy-imports.md) r2 T-08 关闭（提交 `c7e04b756`）：扫描失败分支改为返回原源；源不含 `use auto.` 时提前返回、不扫描；各补单测（`legacy_import_mask_changes_nothing_without_an_import`）。r2 复审：提前返回有运行证据；扫描失败分支按代码核对——复审者 11 组破损源均无法让扫描失败，该分支无运行证据。下文为原记录。



[PLAN-1131](archive/1131-av-stdlib-public-types-and-legacy-imports.md) 复审 R-1131-08/09 发现，均非阻塞。R-08：`adapter.rs::mask_legacy_imports` 在 `literal_spans` 返回 `None` 的分支返回空缓冲而非原源（注释与规范称“不改动”）；潜在缺陷，复审 40 个失败路径探针均未触达（扫描器发 error-leaf token 而非 Err），即使触达也是具名诊断 `expected fn, found end of file` 而非数据被改。R-09：每次普通 Auto 编译都无条件运行字面量扫描，无 `use auto.` 预检，并按行 × 字面量比较；未基准测试，复审视为备注。修复循环已达上限，故登记为债务；关闭条件=失败分支返回原源、无 `use auto.` 时提前返回，并有对应单测。同批：修复后单例计时 0.32–0.45s → 0.59s（复审判断含机器负载，未分离）。
## D-1131-PKG-IMPORT-DETECT — 包面旧导入检测是按行文本匹配（OPEN，2026-11-24）

[PLAN-1131](archive/1131-av-stdlib-public-types-and-legacy-imports.md) r2 复审 R2-1131-04 发现，非阻塞。`adapter.rs::legacy_auto_imports` 对每个模块源逐行 `starts_with("use auto.str")`/`("use auto.result")`：多行字符串里的同形行、`use auto.string` 也会命中。后果只是多并入一个无人使用的冻结模块，绑定仍以真实导入为准，目前无害；但它与 r1 单文件面上花了三轮才换掉的文本启发式同类。关闭条件=改用包面导入语法树的解析结果，或有对应负例证明字符串内命中无副作用。

## D-1131-PKG-DIAGNOSTICS — 包面两条诊断的提示质量（OPEN，2026-11-24）

[PLAN-1131](archive/1131-av-stdlib-public-types-and-legacy-imports.md) r2 复审 R2-1131-05 发现，非阻塞。(i) 跨模块类型冲突报 `Verify:source.type-mismatch: expected record, found record`，不给出任一类型名；(ii) `use auto.str`（不带成员）报 `source.module-missing: unknown module 'auto'`，而 `auto::str` 其实已并入。两条都是具名拒绝，合同内；关闭条件=诊断给出类型名/准确的模块路径。

## D-1132-CHARAT-VIEW-BOUND — 视图上的 `char_at` 以存储为界而不是视图末端（CLOSED，2026-11-24）

**CLOSED（2026-11-25，PLAN-1139 T-03 交付 `b1fed3a61`）。** 裁定为收紧：`StrCharAt` 的索引域改为视图自身的标量跨度（与 `slice` 同域，也与 native `ac_rt_char_at` / mn `mn_coll_str_char_at` 既有行为一致），越界即 `StrIndex`，不再读视图末尾之后的存储。原固定用例 `plan1132_v01_out_of_domain_access_keeps_the_str_index_result` 已按新合同改写；新增指令级与源码级矩阵 `plan1139_char_at_view_bounds.rs`（空视图、嵌套视图、字面量、原字符串末字符仍可读、子视图扫描线性）。规范回写 `docs/specs/auto-av/project.md` 的 PLAN-1139 段。

[PLAN-1132](archive/1132-av-unicode-text-scan-performance.md) 复审确认，早于本计划。`"A中😀e".slice(1, 3).char_at(2)` 返回 `e`（存储索引 3），不报 `StrIndex`：执行器把视图起点加上索引后只对底层缓冲做界检查，而 `slice` 的区间按视图末端检查。PLAN-1132 按「保持现行合同」原样保留，并用 `plan1132_v01_out_of_domain_access_keeps_the_str_index_result` 固定该结果。关闭条件=裁定 `char_at` 是否应以视图为界；若收紧，改 `StrCharAt` 并在 lowered 源入口加负例，同时更新上述固定用例。

## D-1132-JSON-LONG-TEXT-COST — `std.json` 对长字符串超线性（CLOSED，2026-11-24）

**CLOSED（2026-11-25，PLAN-1139 T-04 交付 `d68020474`）。** 编码平方源已定位并修掉：`json_escape` 逐标量 `out = out + s.slice(i, i+1)`（每个 `+` 按已拼字节计费）→ 普通 Auto 面改经 `__json_quote`（无转义时两次拼接；需转义时片段列表两两折叠）。同入口同输入 4,096 标量 **19,011,911 → 454,084 步**；规模档 4,096/8,192/16,384 线性且在默认 100 万步预算内（纯 ASCII 395,148 / 722,828 / 1,378,188 步）。解析侧：步数本就线性，墙钟超线性的主因经实测定位为**逐值解释器开销随存活堆增长**（数字值文档同样增长；同字节量下 1,024×64B 比 4,096×16B 更快），不是 JSON 算法热点；未计费的整存储操作数拷贝已去掉（`resolve_view_storage` 借用）。口径写进 `docs/specs/ace-migration/m2-stdlib-data.md` §5；残余的平台级观察见 D-1139-AV-WALL-PER-STEP-HEAP。

[PLAN-1132](archive/1132-av-unicode-text-scan-performance.md) T-01/T-03 测量发现，早于本计划，不在标量扫描路径上。`encode` 对长度 n 的字符串约花 1.1·n² 步（4096→1960 万，8192→7550 万，16384→2.98 亿），默认 100 万步预算下几千字符即耗尽；`parse` 步数线性但墙钟超线性（4096→0.14s，16384→1.85s），根因未定位。入口的文本投影每次调用只做一次，已是 O(n)。关闭条件=定位 `encode` 的平方来源与 `parse` 的墙钟来源并给出线性方案，或在规范中把长字符串的步数口径写成显式限额。

## D-1132-BASELINE-REDS — 文本相关范围内的九个存量红（CLOSED，2026-11-24）

**CLOSED（2026-11-25，PLAN-1139 T-05 交付 `7400bd255`）。** (i) 空记录布局的陈旧 oracle 已按规范（空记录属 JsonEncodable 字段域、`encode(Empty()) == "{}"` 是现行 oracle）改为断言零尺寸布局；(ii) `av_owned_first_case` 的第三次分配来自构造器对 fresh owned 文本的多余 Clone——改为临时槽直接转移后回到 2；(iv) bstr 五例随 D-1125-01 的装配修复转绿；(v) `av_owned_recipe` 同 (ii)。另 (iii) 的 `AC_AV_CASE_WORKER` 是 `cargo t` 准备闭包差异（同轮证实：带上 `av-providers` 与 `cargo t` 入口后不再出现）。同一轮还修了 4 项 `verify.double-move` 假阳（同一 `.move` 实参被包装位与绑定位各记一次），并级联让 `ace-source` 的 5 项 `text_record_source::*` 转绿。

[PLAN-1132](archive/1132-av-unicode-text-scan-performance.md) work 阶段发现，逐一在基线 `27a572afb` 上重跑并以相同报错失败，非本计划引入。(i) `ace-av-core layout::tests::layout_rejects_non_record_and_empty`：空记录布局现在返回 `Ok`；(ii) `av_owned_first_case_whole_path_and_live_zero`：期望 2 次分配实得 3；(iii) `av_owned_r1_worker_memory_hard_gate_parent_sampled`：裸 nextest 下 `AC_AV_CASE_WORKER` 未准备（经 `cargo t` 固定组应已备好，待并集确认）；(iv) `bstr_1064` 五例（`t01_failure_recovery`、`t01_illegal_scalar_neighbor`、`t01_longest_chain_probe`、`v01_decode_utf8_and_region`、`v01_large_64k_a2r`）：`std::list` 模块的 `fn` 被报「不在源 profile」；(v) `av_owned_recipe_fixture_face_matches_hand_audit`。关闭条件=各所有者修复或更新期望后在 `cargo t ace-av` 下转绿。

merge 阶段的冻结并集把范围补全：在交付提交 `cf6a84d70` 与基线 master `e9951b370` 上各跑一次 `ace-av` / `ace-stdlib` / `case-av-language-parity`，按用例名比较新增 0、消失 0。`ace-av` 共 46 个存量红（`stdlib_asm_972` 13、`stdlib_sys_973` 11、`bstr_1064` 5、`kv_zip_1064` 4、`resource_915` 3、`sys_d01_d06_1064` 3、其余 7 个模块各 1），`case-av-language-parity` 的 AV 腿 4 个（`av.parity.1082.empty-array-rejects`、`av.parity.1084.boxed-nil-arithmetic-script-catch` 为 FAIL；`py.slicing.1127.numpy-torch`、`py.float-args.1129.torch-lr-computed` 为 ERROR，报 `av.resource.execution-wall: foreign call exceeded wall budget`，机器负载重时同族的 torch 用例也会跟着 ERROR）。完整清单见 [PLAN-1132](archive/1132-av-unicode-text-scan-performance.md) §9 merge 收据。

## D-1132-ACE-WORKSPACE-CHECK — ACE 工作区全目标类型检查被 no_std 配置挡住（OPEN，2026-11-24）

[PLAN-1132](archive/1132-av-unicode-text-scan-performance.md) 复审发现，早于本计划。在 `experimental/ace` 跑 `cargo check --workspace --all-targets` 在 `ace-text-runtime` 处失败（「unwinding panics are not supported without std」，需 panic=abort 专用 profile），因此没有一条命令能一次覆盖全部下游；本计划改为逐包检查 `av-core` 的 15 个消费者包与 `ase-m0`。关闭条件=工作区级检查在既有 panic-abort profile 下可一次跑通，或在仓规中写明逐包检查的固定清单。

### D-1099-MIXED-AV-01 — 混合 Showcase 的区域组合面（OPEN，2026-11-25 PLAN-1099 merge 登记）
- 现象：原 `age-examples/showcases/ui-2d-3d` 源是 054 作者方言（`view` 树内嵌 `view-2d/view-3d` 区域、区域身份/挂载代次/输入路由/resize）；受检 AGE 前门与 AV 描述面**无 region 概念**（`grep -i region` 于 age_component/age_package/av 零命中），原源不能直接开为 AV 会话。PLAN-1099 按用户裁定 A 交**迁移输入**的可交格，区域面未交。
- owner：AGE 区域/组合能力计划（新建；owner 未指派）。
- 关闭条件：前门 + AV 描述面能表达内嵌区域（区域身份、挂载代次、输入路由、resize），且混合 Showcase **迁移前原源**可直接过门并复跑本计划 oracle。

### D-1099-MIXED-AV-02 — 054 作者方言面（OPEN，2026-11-25）
- 现象：受检前门不接 054 块形 `on { Life.* -> … }`、`var` 模型、冒号参数 `node X(a: int)`、具名文本叶 `text name { text: .x }`、场景词表 `translation/color/x/y/w/h`。已交：指令形 `on <Msg> {…}`/`on Life.Start/Life.Tick {…}`、类型化 model。
- owner：981/AGE 语言线。
- 关闭条件：上述拼写被前门接受，或由该线具名退役并更新规范。

### D-1099-MIXED-AV-03 — 动态场景属性绑定（OPEN，2026-11-25）
- 现象：`shape2d s { x: .off2 }` 在 AV 车道具名拒（`source.age.scene-value`），混合 Showcase 的"UI/状态改动 2D/3D"只能交静态基线 + 状态/文本观察。
- owner：981 B-AV。
- 关闭条件：AV 车道可观察动态场景属性真值并随事件变化，且本计划 oracle 增补对应行。

### D-1099-MIXED-AV-04 — driver SDK 基座与包面 state 发射（OPEN，2026-11-25）
- 现象：auto-ui driver `.sdk-source` 冻结身份 = 681 基座 @ `932ad487` + overlay @ `0a167f611`；该身份不发射包面组件 state 函数（`observe()` 报 `no HIR symbol for source name __age_state_*`），`send/tick/observe/stop` 不可用；overlay 刷新到 `857f48768` 后 driver 因基座过旧（`auto_bindgen::rust_import` unresolved）不可编译。
- owner：978 SDK + AG 冻结线。
- 关闭条件：重冻 SDK 基座（681 文件锁 + `research/source-lock.json` + sdk Cargo.lock）到现代 auto-lang，driver 身份可发射包面 state 函数并可用 `send/tick/observe/stop`；按新身份复跑本计划 driver oracle 与既有基线。

### D-1136-01 — A2PY 不接纳记录的 `float` 字段（OPEN，2026-11-25 PLAN-1136 work 发现，早于本计划）
- 现象：`experimental/ace/crates/a2x-python/src/seed.rs` 的 collections seed（`seed_coll_ty`，`seed.rs:222`；`seed_field_ty` 是 record-text seed，`seed.rs:195`，是另一条路径）只接纳 `I32/Bool/Char/Str/StrOwned/Record` 字段，带 `float`/`double` 字段的记录在装配文件集前以 `a2x.unsupported-type`（`python collections seed does not admit type \`F32\``）拒绝。A2C 的 seed 已有 `F32`。后果：镜像 PyTorch 输入的 `float` `Tensor`（`ops.methods.1136.tensor-forward`）只有 AV 探针，A2PY 一侧只断言按名拒绝；AV 与 A2PY 共跑的是整数 `Tensor`。
- owner：A2PY 目标准备度（`docs/specs/auto-a2x/python-stdlib-readiness.md` 的 owner；owner 未指派）。
- 关闭条件：A2PY seed 接纳浮点字段并有具名正反例；届时给 `tensor-forward` 补 `a2py` 探针，并把 `ace-a2x-python` 的 `the_float_tensor_is_refused_by_the_target_by_name` 改为运行对照。

### D-1136-02 — 运算符绑定失败的诊断覆盖整个二元表达式，不指向运算符 token（OPEN，2026-11-25 PLAN-1136 work）
- 现象：AST 的 `ExprKind::Binary { op, lhs, rhs }` 不携带运算符 token 的范围（`ExprKind::Unary` 有 `operator_span`）。`source.operator-unbound` / `source.operator-ambiguous` 的 span 是 `lhs..rhs` 的整体范围，包含运算符与两个操作数。补该字段需要改约 40 处构造和上百处不带 `..` 的模式。
- owner：共享前门/AST（`experimental/ace/crates/core/src/source/ast.rs`）。
- 关闭条件：`Binary` 携带运算符范围（或诊断在 CST 侧收窄到运算符 token），运算符诊断指向运算符本身，语料里的 `stage/code/message-contains` 探针增补运算符范围断言。

### D-1136-03 — A2R 车道没有 `float` 的 console 打印（OPEN，2026-11-25 PLAN-1136 work 发现，早于本计划）
- 现象：经 `ace_a2x_rust::lower_language_program` 降层含 `print(<float>)` 的普通 Auto 源时，以 `a2x.unsupported-expr`（`console intrinsic auto.console.print.f32.v1 is outside the scheduler surface`）拒绝。与运算符绑定无关：同一源的整数 `Tensor` 在 A2R 原生运行通过。
- owner：A2R 语言车道（PLAN-1115 的 owner；owner 未指派）。
- 关闭条件：A2R 语言通道支持 `float` console 打印并有用例；届时给 `tensor-forward` 增补 `.at` twin 的 `a2r` 探针。

### D-1136-BASELINE-REDS — 本计划基线 `035cffa52` 上的存量红，非本计划引入（OPEN，2026-11-25）
- `ace-source`：`text_record_source::{flagship_combination_compiles_and_verifies, generated_atom_carries_the_combination_surface, move_arguments_transfer_whole_roots_not_views, named_ctor_source_order_is_the_written_order, positional_ctor_and_owning_contexts_promote_literals}` 共 5 条，均为 `verify.double-move`（`local l6 is moved by more than one binding in this statement`）。在同一工作树暂存本计划全部改动后于基线复跑，同样 5 条失败。
- `case-a2r-language-parity`：基线 `run-f9dpku2h`（detached `035cffa52`）185 项选中、34 PASS / 14 FAIL / 137 ERROR（151 项非 PASS）；带本计划 `run-01o3sq03` 185 项选中、35 PASS / 24 FAIL / 126 ERROR（150 项非 PASS）；本计划发现期的冻结门 `run-8c3ebkar`（`a41ae8677`/原 `f4015b371`）186 项选中、29 PASS / 20 FAIL / 137 ERROR（157 项非 PASS）。红集合在 ERROR 与 FAIL 之间大幅漂移（同一批用例跨次翻转），**按用例名比较的差集不为空**（带计划对基线约 20 增 20 减），不能据此判「无新增红」；本计划自己的 `ops.methods.1136.int-tensor-native` 的 `a2r` 探针在冻结门上为 **ERROR**（`a2x worker exit 2`，`link.exe` `LNK1104 无法打开 …a2x_lang_run.exe`），属 D-1129-06 同族的默认档链接环境问题，隔离重放结论见计划 §9。
- `case-av-language-parity`：基线 `run-f9dpku2h` 582 PASS / 2 FAIL / 1 ERROR；带计划 `run-01o3sq03` 593 PASS / 2 FAIL / 2 ERROR；冻结门 596 PASS / 2 FAIL / 0 ERROR。非 PASS 具名为 `av.parity.1082.empty-array-rejects` 与 `av.parity.1084.boxed-nil-arithmetic-script-catch`（已记 D-1129-12），`py.float-args.1129.torch-lr-computed` 的 torch 冷导入预算错误（已记入 1129）。`py.slicing.1127.numpy-torch` 首跑 infra failure、隔离重放 PASS，按环境归因。
- `ace-native`（默认工具档）：27 条，基线 `035cffa52` 与带本计划 `f4015b371` 的失败集合按用例名双向差集为空。其中 22 条 `sched_m2_1067` 是已记的 D-1129-06（默认档链接失败）；另 5 条此前未按名登记：`record_method_tier::mn_method_token_microprogram` 与 `shadow_tier::shadow871_text_record` 是 text-record 面的 `verify.double-move`（与上面 `ace-source` 的 5 条同族），`gap_closure::gap_hp01_text_record_hir_entry_runs` 是 `mir.field-type: field-get of a Str field must land in a StrView slot`，`data_owned_tier::mn_owned_mut_writethrough_wrapper_three_paths` 的分配流计数断言为 `[1, 1]` 对 `[1]`，`collections_source_tier::collections_original_owned_first_cases` 依赖 `ACE_COLLECTIONS_RUNTIME_LIB`。
- `ace-abi`：28 条，基线 369 个用例与带本计划 372 个用例（多出的 3 个是本计划的且通过）的失败集合双向差集为空；即已记的 D-1109-ABI-C-RUNTIME-PIN（`source_foreign`，`foreign.authority.runtime-or-emitter`）与 D-1125-05。
- `ace-av`：46 条（`stdlib_asm_972` 13、`stdlib_sys_973` 11、`bstr_1064` 5、`kv_zip_1064` 4、其余 13），数量与分布同已记的 D-1132-BASELINE-REDS；本计划未单独重跑该组基线。
- `plan116_handler_return::p116_bare_return_at_handler_top_level_compiles`（`ace-source`）：在 master `04391169d` 单独检出后同样失败（`source.syntax: expected `fn`, found `widget``，span 0..6），属 PLAN-116 的 AGE 包入口问题，随 rebase 进入 PLAN-1136 的并集；owner PLAN-116。
- owner：各原 owner；A2R 语言视图的红尚无专门计划。
- 关闭条件：上述用例在各自车道转绿或由原 owner 以具名裁定排除，并更新本条。

### D-1136-04 — A2R 语言视图的语料探针在 rebase 后的基面上不可复现通过（CLOSED，2026-11-29 PLAN-1145）

- 原现象：`ops.methods.1136.int-tensor-native:a2r` 在 `cargo t case-a2r-language-parity` 中先为 `LNK1104`／`could not write output … permission denied`，`TEMP` 指向可写目录后输出 `value:42`（期望 `6/7/2/value:0`）；同一基面整视图 35–37 PASS / 134–137 ERROR / 14–19 FAIL 且按用例名抖动。
- 根因（PLAN-1145 T-02 F1 实测）：`dispatch_check` 把**套件级** `run_dir` 交给 A2R 语言适配器，186 行并行共用同一个 `main.at` 与 `a2x_lang_run.exe`，互相覆盖源与输出（LNK 抢同一 exe、`rcgu.o` 抢同一对象、`source_sha256` 与用例对不上）。`ACE_CASE_PARALLEL=0` 串行对照即得 175 PASS / 3 FAIL / 8 ERROR，ERROR 类整体消失。
- 关闭证据（PLAN-1145 §7 V-01/V-02）：per-case scratch 后 `cargo t case-a2r-language-parity` 默认并行 **195 选中 192 PASS / 3 FAIL / 0 ERROR**；`ops.methods.1136.int-tensor-native:a2r` 隔离重放 PASS（真编真跑，比较 `6
7
2
value:0`）。残留 3 条已具名转 D-1145-01～03。
- 结论：本条（环境不可复现 + 探针不计 PASS）关闭；语义残红由新条跟踪。

### D-1145-01 — A2R 语言车道不支持嵌套索引 place 写（CLOSED，2026-12-01 PLAN-1168）

- 现象：共享语料 `av.parity.1082.nested-index-place`（`m[0][1] = 20`）在 A2R 视图为 `stage=backend`/`a2x.generated-rust`：生成的 `let mut l3___agg_pl_b_2: A2xList<i32> = e25;` 里 `e25` 是 `a2x_coll_list_borrow_elem(&l2_m, 0)` 的 `&A2xList<i32>`（`E0308`）。AV 同源为 exit 42。
- 根因：`experimental/ace/crates/core/src/source/resolve.rs` 的索引 place 前缀读走共享视图（`borrow_elem`）；嵌套写需要独占元素路径（运行期只有 `a2x_coll_list_borrow_elem`，没有 mut 版），或读改写回（clone → set → 回写父列表）。
- owner：A2R 语言车道（PLAN-1115 承接；PLAN-1145 转出）。
- 关闭条件：`av.parity.1082.nested-index-place` 的 A2R 行转绿（真编真跑 `value:42`），且新增一条 `m[0][1] = v` 的正确性行保持绿。
- 关闭记录（2026-12-03 PLAN-1068 T-01 账本同步）：已由已归档 `PLAN-1168`（`bf5da88f3a` T-02/AC-02）以真实运行闭合（语言通道独占元素视图 + 嵌套写回归 `value:42`）。

### D-1145-02 — 同句柄二次 `ask` 的调度单例内建在 a2r 域外（CLOSED，2026-12-01 PLAN-1168）

- 现象：`av.parity.1092.singleton-task-reuses-mailbox` 以 `lowering: a2x.unsupported-expr: scheduler intrinsic \`__sched_singleton_Counter\` is outside the a2r support domain` 拒绝；单次 `ask` 的 `av.parity.1090.ask-reply` 在本轮已补 A2R 行并通过（`value:42`）。
- 根因：任务邮箱复用/单例计数的调度内建未进入 A2R 语言车道的支持域（`sched_rt` 仅覆盖 spawn/ask/stop 的单次面）。
- owner：调度面（PLAN-1092 语料 / PLAN-1116 工程运行时的 owner；PLAN-1145 转出）。
- 关闭条件：该行的 A2R 行转绿，或由调度面 owner 具名裁定该形态不属于 a2r 语言域并把行移出 A2R 选择（附裁定理由）。
- 关闭记录（2026-12-03 PLAN-1068 T-01 账本同步）：已由已归档 `PLAN-1168`（`bf5da88f3a` T-02/AC-02）以 `#[single]` 运行时注册表真实运行闭合。

### D-1145-03 — A2R 闭包的 shared（var-cell 写穿）捕获仍属 closure-env unit（CLOSED，2026-12-01 PLAN-1168）

- 现象：`av.parity.1088.filter-order-calls` 以 `lowering: a2x.unsupported-op: shared (var-cell write-through) captures await the closure-env unit (PLAN-1115 debt)` 拒绝。
- 根因：闭包环境只实现 Copy/str-view 借用与 move 捕获；写穿捕获需要一个可共享的单元（cell）以及对应的读写序列。`filter`/`find` 的脚本体在捕获外部累加器时命中。
- owner：A2R 语言车道（PLAN-1115 closure-env unit 的延续；PLAN-1145 转出）。
- 关闭条件：该行的 A2R 行转绿，并补一条写穿捕获的副作用计数行（读/写各一次）保持绿。
- 关闭记录（2026-12-03 PLAN-1068 T-01 账本同步）：已由已归档 `PLAN-1168`（`bf5da88f3a` T-02/AC-02）以 `&mut` 写穿环境与 `FnMut` 捕获真实运行闭合。

### D-1145-04 — AV 语言通道拒绝记录型 `.move`（`mir.ownership-required`），A2R 执行（CLOSED，2026-11-29 PLAN-1145）

- **2026-12-13 关闭**。PLAN-1337 67570b0d1e 依 PLAN-1035 拒绝复制型记录的显式移动，620、630 均在第一次转移被拒。AV、直接 AC、A2R、A2PY 同源复验通过，资源型正控保留。

- **2026-12-04 后继**：[PLAN-1226](1226-ace-av-and-fixed-gate-closure.md) T-02，AV/A2R 语义复验。

- 现象：共享源 `av.parity.1145.move-transfer-value`（`type Boxed { n int }` + `fn consume(move b Boxed)` + `consume(b.move)`）在 AV 视图报 `diag mir.ownership-required`（`ac-av/language-source-run-v1`），A2R 视图真编真跑 `value:7`；`av.parity.1145.repeat-move-keeps-source-live`（`.move` 后再 `.move`）同形（A2R `value:14`）。两行已改为 A2R-only，AV 视图不含。
- 判断依据：`.move` 的转移语义在 A2R 车道有具名实现（`Move{ReadLocal}`），AV 的 MIR 侧要求显式所有权标注才接纳记录值。
- owner：AV 语言通道（PLAN-1096/1078 的 owner；PLAN-1145 转出）。
- 关闭条件：AV 接纳该形态并给出各自 oracle，或由 AV owner 具名裁定「记录 `.move` 不在 AV 源域」，并同步 `docs/specs/auto-a2r/ordinary-language-and-stdlib.md` 的边界。

### D-1145-05 — 跨帧语言错误下 AV 丢失 `mut` 参数写回（CLOSED，2026-12-18 PLAN-1372）

- **2026-12-04 后继**：[PLAN-1226](1226-ace-av-and-fixed-gate-closure.md) T-02，AV/A2R 语义复验。

- 现象：`av.parity.1145.cross-call-finally-cleanup`（`inner(mut t)`/`middle(mut t)` 两级 `finally` 各写一次，外层 `catch e` 校验 `t.n == 12`）在 AV 视图 `value: 0`（receipt `handled_language_errors: 3`，即 catch 命中但 `t.n` 未写回）；A2R 视图 `value:42`。同文件既有 `010-finally-return-order` 的正常返回路径 AV 为 42，差异只在「错误穿过 `mut` 参数帧」。
- owner：AV 语言通道（PLAN-1096/1078 的 owner；PLAN-1145 转出）。
- 关闭条件：AV 在该形态得到 42 并给各自 oracle，或由 AV owner 具名裁定该写回不在 AV 语义内并更新 spec 边界。
- **关闭记录（2026-12-18，PLAN-1372）**：在 `plan-1372-dev` 的实现上，原始 1145 输入由 AV 返回 42（`handled_language_errors=3`，`last_language_error` 指回原始 `"deep-boom"` span）；内层系数 1→3 的改数近邻跨两层 `finally` 得到 `t.n=32` 并返回 42；正常返回写成 12，仅内层写入的中间帧对照得到 1，catch 后二次调用为 1→11，两帧局部 Str 分配/释放身份相同且 `arena.live()=0`。同源 A2R 实产 exe 实跑 stdout `value:42`；共享作者 `av.parity.1372.cross-call-finally-cleanup` 另行由 AV、直接 AC、A2PY、A2R 评判。修因是 lowering 将 record `.mut` 实参直接绑定调用者槽，并在 `t_MutRet` 的 `wb_p<param-index>` 字段保留参数位；AV 错误展开在驱动帧清理前把最终参数转入调用者实参槽。详见 [PLAN-1372 §9](archive/1372-m3-error-unwind-and-writeback.md#9-复审记录)。

### D-1145-06 — AV 视图 `legacy.cookbook.asynchronous.002_timeout` 存量红（CLOSED，2026-12-17 PLAN-1370 复验）

- **2026-12-04 后继**：[PLAN-1226](1226-ace-av-and-fixed-gate-closure.md) T-02，与 D-1148-01 同例。

- 现象：`case-av-language-parity` 中该行 AV 判定 `diag verify.type-mismatch`，期望 stdout `Result: 89`、`channel: unit`。在 PLAN-1145 的并集与**未改动的主检出**上用同一 AV worker 隔离重放均失败，故非本计划引入。
- 该 Case 的源使用 `fn main() ~void` + `print(f"Result: ${result}")`（1090 async 语料）；`uint` 结果与 `${...}` 插值组合在 AV 语言通道被判 `verify.type-mismatch`。
- owner：AV 语言通道（PLAN-1090 语料 / 1078 视图的 owner；PLAN-1145 转出）。
- 关闭条件：该行在 AV 视图转绿或由 owner 具名裁定源/预期的正确形态；`case-av-language-parity` 届时回到全绿。
- **关闭记录（2026-12-17，PLAN-1370）**：work-stage `case-av-language-parity` 为 `752 PASS / 348 SKIP / 0 FAIL / 0 ERROR`，`legacy.cookbook.asynchronous.002_timeout` 的 `av` 单条 PASS（`1420ms`，receipt 见 [PLAN-1370 §9](archive/1370-m3-async-task-cancellation.md)）。原始 receipt：`outcome=success`、`channel=unit`、`stdout_b64=UmVzdWx0OiA4OQo=`（`Result: 89\n`），源与 oracle 身份保持原值；A2R 仍未声明该行。

## D-1141-01 — 固定组计时敏感门在并发构建负载下抖动（OPEN，2026-11-26 PLAN-1141 merge 登记）

- 2026-12-19 PLAN-1397 在 Windows `ace-av` 的 `stdlib_matrix_audit_1235_v01_bare_metal_zero_os_and_size_gate` 复现。20 路首轮实测 14.839s 超 10s，三项 PE 大小均合格。原归档隔离 5.202s，4 路完整两组复验该项 1.005s。保留首败与原阈值，不据重放关闭并发风险。

- **现象**：ACE 固定组内自带墙钟门的用例在并发构建/测试负载下会偶发红。`cargo t ace-adapters` 中的 `test_cases::ac_a2r_hir::audit1034_ipc_03::hang_hits_exec_deadline_as_error` 在负载下报 `exactly one spawn: 0`（约 1.05 s），同一 prepared manifest 即时重放通过、隔离重放 5/5 通过（0.67–0.71 s）；`ace-aac-gen1` 的 `gen1_corpus_sweep_ac_native_probes` 在并发负载下实测 10.61 s，超过其用例自带 10 s 门（安静环境 6.6–9.1 s）。两者均在 PLAN-1141 的测试/实现触面之外（1141 未改 `ac_a2r_hir`/a2r IPC 与 `gen1.rs` 的固定组用例）。
- **影响**：固定组并集在负载窗口内可能以既有计时门出现假红；计划级验证按"隔离重放/换窗口重放"归因，不据此判被测计划红，也不把抖动项计为 PASS。
- **owner**：固定组与测试 owner（`scripts/test-groups.toml` 对应组；`crates/auto-lang-core/src/test_cases/ac_a2r_hir.rs` 与 `experimental/ace/tests/aac-gen1/tests/gen1.rs` 的墙钟门）。
- **关闭条件**：在并发构建窗口外稳定通过，或把这些墙钟门改为负载无关的截止/重试策略并记录基准（含 1141 的 `ace-adapters` 与 `ace-aac-gen1` 两处）。

## D-1142-01 — Gen1 原生构建预算（5 s）不足以产出大 ABC 的 COFF（OPEN，2026-11-26 PLAN-1142 work 登记）

- **2026-11-28 分档落地（`c929677c8`、`5a4852ae0`，OPEN → 待收口复核）**：按 r5 裁定实现 `Mode::build_budget(abc_bytes)`：≤300 KB 保持 5 s，其后 15 s / 48 s / 硬上限 150 s，档线取自桥内分步计时（解码+AV 准入 <20 ms；原生代码生成 240 KB 1.7 s、510 KB 5.8 s、1,020 KB 19.7 s）。dense-1x（ABC 510,125 B）与 dense-2x（1,020,230 B）在正式档位下跑出真实 PE 16996 / 34001。**未取证**：分档后的取消路径与短外层期限、48 s/150 s 档的实测样本。

- **2026-11-28 复测补充（`3c0186cb6`）**：原先记为「规模墙」的 dense-1x 编译超限，实际主因是 `4aa6e8ab7` 引入的二次方名字扫描（`enum_value` 对每个已解析为局部/字段的 postfix 表达式都按名字扫全源），已修（见 D-1142-04 同日记录）：dense-1x 编译回到 **13 s**（ABC 1,020,070 B 不变）。本项本身仍在：冻结的 5 s 下桥仍在 4.9997 s 处 `bridge.deadline`；把 `BUILD_BUDGET` 临时放宽到 60 s（仅测量、未提交）后整条链在 worker 预算 17 s 内产出真实 PE（exit 16996，链总 19–20 s），即桥阶段需要约 5–7 s。`BUILD_BUDGET` 是冻结的生产上限（`link_driver.rs` 注明测试只能缩短），预算改动按 1142 §0 r5 裁定：AAC 对象生成默认 5 s，小输入保持原档；大输入按验证后的 ABC 体量分档，受生产硬上限和调用者剩余期限约束，父子端统一。link driver 的独立预算按原合同。

- **现象**：59,546 B / 8,505 行的密集样本在修正编译侧预算后产出 1,020,070 B ABC（18–23 s，`MIR aac.base-mir/1`），但 `ace-aac-bridge` 的 `BUILD_BUDGET = 5s`（`experimental/ace/crates/aac-bridge/src/protocol.rs`，`Mode::NativeObjects/Collections/Scheduler`）在该 ABC 的 COFF 产出阶段以 `bridge.deadline: exec deadline exceeded after 4.99s`（`cleanup completed=true`）终止，未产出对象包。
- **与实现的关系**：预算常量是 1051 服务的既有containment 设计，PLAN-1142 未改；本轮只证明「编译 → ABC」段已通，原生段对该体量不足。
- **owner**：`ace-aac-bridge` / 1051 机器后端服务维护方（与 PLAN-1143 三代认证共用该预算）。
- **关闭条件**：按 ABC 体量派生或分档的构建预算落地，且同一 ABC 产出对象包、链成 PE、退出码与独立 AV 一致；届时在 1142 §9 与本条同时记录实测数值。

## D-1142-02 — 自举前端对 119 KB / 17,005 行单源在准入即拒（OPEN，2026-11-26 PLAN-1142 work 登记）

- **2026-11-28 已定因并修复（`ea8d0c2f0`、`fb6f94cd7`）**：2× 的 `resource.source` 是解析器机器的工作字节估算超限，根因为边竞技场的二次方重定位（非平表容量）；改为帧段几何预留后通过。其后又被 ABC 编码器的单函数守卫（≤65,536）拒绝，按「回收可复用槽位」修复：标量临时槽按语句复用、标量读取不再 COPY。2× 已产出 ABC（独立 AV 回读 34001）并跑出真实 PE（34001）。A2X 单 List 65,536 合同未动，未新增分页。**仍开**：4× 样本受解析器 4,000,000 步上限限制（见 D-1142-13 的报码冲突）。

- **2026-11-28 复测补充**：定位到具体上限——自举解析器虚拟机的表容量（`aac/syntax/syntax_parse.at`：帧栈与提示 50,000、值/操作数/操作符栈 60,000 个扁平元素，底层是 A2X 冻结的 65,536 元素上限），119 KB 单文件超过这些上限，`parse_semantic_source` 以 `-2/-3` 拒绝，表现为 `resource.source`。全树 S 能过是因为每个模块都在上限内。解除途径是把这些解析器表改成分页存储（同 1054 T-10 对 src/token/行存储的做法）或调整冻结合同，按 1142 §0 r5 纳入 T-03：先定位实际触发表，优先复用/回收及窄范围分页，保留 65,536 元素及总量等上限，并以 2× 样本到可独立回读的 ABC 验收。

- **现象**：同形 2x 样本（119,052 B / 17,005 行）在 `aac1053-compile` 的 `semantic_driver.at` 准入阶段返回 `ERROR resource.source`，未进入语义阶段；1x（59,546 B）同版本可编。相关门槛：单页上限 `paged_len(page) > 60000`、总量 `67108864 - paged_len(src)`（`semantic_driver.at`）。
- **与实现的关系**：属 1054 分页前端遗留的准入容量，不是 1142 本轮引入；1142 的预算改动只解开编译进程自记账（工作单位/语义步数），不含准入容量。
- **owner**：自举前端规模线（1054 后继）。
- **关闭条件**：≥119 KB 单源经分页准入进入语义阶段并产出 ABC，或在规范与本条明文写明该体量为具名上限。

## D-1142-03 — `print(bool)` 在本 profile 无文本转换（OPEN，2026-11-26 PLAN-1142 work 登记）

- **现象**：`print` 已对 int / char / 文本 / f32 / f64 落地（真实 PE 字节正确），但 `print(bool)` 在定型阶段以 `type.argument` 拒绝：profile 内没有 bool → 文本的转换指令（`TEXT_DISPLAY` 只接受整数/浮点车道，`STR_FROM_CHAR` 只接受 char）。
- **影响**：期望成功且打印布尔的语料行仍不可通过；实现按「具名拒绝」而非静默 0/1 处理，不产生错误取值。
- **owner**：PLAN-1142 T-04 残余（console 面）。
- **关闭条件**：bool 打印产出 `true`/`false` + 单个 LF 的真实字节（新增受检转换或在 HIR 用既有分支+文本常量构造），并有正反控用例。

## D-1142-04 — 编译进程自记账常数偏高（INFO，2026-11-26 PLAN-1142 work 观测）

- **现象**：Gen1 编译进程（A2R collections 车道产物）对同一批源码的计费远高于真实工作量：实测 59,546 B / 8,505 行需 5–10×10^9 工作单位（`A2X_RT_BUDGET`）与 6–10×10^6 语义步（约 1,024–2,048 步/行）；历史 1054 记录的原样密集样本在 2^25 工作预算内完成，两者形状不同（本计划样本为单函数 8,500 条赋值），不构成同预算对照。
- **处置**：`gen1-worker` 已按准入规模线性派生两个预算（`max(1<<25, bytes*1<<17)`、`max(1e6, bytes*512)`），日间 15 s 单例墙钟上限保持默认，可经 `AAC_GEN1_BUDGET_MAX_MS` 显式放宽；常数本身未改。
- **owner**：A2R collections 车道计费（`experimental/ace/crates/a2x-rust/src/coll.rs`）与自举编译器 `build_views` 计费。
- **关闭条件**：计费与真实工作量同阶（例如按索引查表而非表尺寸计费），或规范明文接受当前常数并给出派生公式的边界。

## D-1134-01 — merged 受检桌面的 UI 消息泵间歇停顿（**CLOSED** 2026-11-27，证据 `t04/wm5/r1..r5`；2026-11-26 PLAN-1134 work 登记）

- **现象**：真窗 `ace_node_desktop_window --project 025`（merged，门闩保持 1.2 s）下，跨线程 `SendMessageTimeoutW(hwnd, WM_NULL, …, 250 ms)` 探测在 **5 轮中 2 轮**于采样窗口内超时：一轮 8 次（T+35…3097 ms），一轮 28 次（T+44.5 s 起 UI 线程连续约 8 s 不泵消息）。同一时段输入→绘制 P95 仅 0.12 ms，即建帧本身很快、卡的是消息泵。split 拓扑 3 轮与 merged 无门闩 1 轮窗口内均为 0；间歇性，随后两轮带定位诊断的复现未再现。
- **与实现的关系**：停顿只在 merged + 门闩 seam 组合下观察到，样本不足以判定是 merged 进程内路径（`native_json` → `route_request` → 会话线程）固有、还是验收 seam（`AUTO_UI_CHECKED_LATCH_HOLD_MS`）放大；不是 PLAN-1134 事件语义改动的直接证据。证据 `D:/autostack/plan-artifacts/plan-1134/t04/{ac04f,ac04g}/`。
- **已就位的定位面**：`WM_NULL` 每次超时记录 `(距首个输入偏移, ui_step_in_progress(), ms_since_last_draw())`，可一次复现判定卡在本仓事件步还是 iced/winit/GPU 侧。
- **2026-11-27 线索（未定因）**：实例 owner（D-1134-03 的修法）落地后，单实例 025 真窗两轮的 `WM_NULL` 超时是 5/78、2/56，仍非零。其中一类停顿已查明并修掉——桥侧「等 owner 退出标记」在长 handler 执行期间每拍空等 300 ms（一次 11 超时）；修后余下的超时最大 260–264 ms（只略超阈值），与慢 handler（见 D-1134-05）执行时段重合，但尚无逐次定位数据证明卡点。另注意：此前「2/9 轮」的采样脚本点的正是排序表头，D-1134-05 的 3–4 s handler 是应当优先排除的嫌疑。**同日第二个观察**：025 单实例、20 次点击 2 ms 内突发灌入（owner 队列积压 16 个事件）时，`WM_NULL` 超时 **15/69**，四批呈现之间各隔约 260 ms——owner 连续处理积压时段间只让出 5 ms，UI 线程若在此期间需要该实例锁就会被饿住。这一形态在改动前会整段阻塞（worker 全程持锁），不是回归，但说明「段间释放锁」在积压场景下还不足以保证 UI 不停顿。**同日第三个观察**：按节奏单点采样 20 轮（每轮 1 次门闩期输入）里，`WM_NULL` 共 60/8738 次超时，**采样窗口内 0 次、无一在事件步进行中**，全部落在启动/装载阶段（单次 255–261 ms）。即：窗口内的停顿在这 20 轮里没有出现，剩余超时来自窗口外；关闭条件要求的「每轮 ≥20 次门闩期输入」尚未在这种形态下测过。
- **owner**：AutoUI 受检桌面宿主（`ace_node_desktop` / iced 渲染宿主）。
- **2026-11-27 诊断与复测（仍 OPEN，但停顿时长已降到阈值边缘）**：
  - **原两类根因均已修掉并有数据**：① 排序表头 handler（D-1134-05）从 2.9–4.3 s 降到真窗 220–235 ms（归并排序，见 D-1134-05 条）；② owner 等退出标记的 300 ms 空等（auto-ui `ef852fe4` 链）已改。此前的 8 s 级"UI 线程连续不泵消息"再未复现。
  - **定位面补齐**：`view()` 现在自带计时（`UI_VIEW_*`：次数/合计/最大 + `ui_view_in_progress()`），`WM_NULL` 超时诊断从 `(偏移, in_step, since_draw)` 扩为 `(偏移, in_step, in_view, since_draw)`，`evidence().view_ms` 给出建帧耗时。025 真窗建帧 **3.7–3.8 ms 平均、最大 11.3 ms**。
  - **复测（merged 与 split 各若干轮，每轮 20 次按节奏门闩期输入，`AUTO_UI_CHECKED_LATCH_HOLD_MS=400`）**：窗口内 `WM_NULL` 超时 merged **4 / 3 / 6** 次、split **3 / 2** 次，单次最大 **257–267 ms**（split 一轮 431.8 ms）；诊断全部 `in_step=False`、`in_view=False`，且离上一帧只有 5–28 ms——即卡点既不在事件步也不在建帧。
  - **与步进周期无关（关键读数）**：把 iced 步进周期分别设为 20 / 60 / 200 / 3000 ms 跑同一夹具（无脚本、12 s），`WM_NULL` 发送数 31/30/35/114、超时数恒为 **2**、最大恒为 **255–260 ms**——超时量与"宿主多久走一拍"无关，属探测/呈现侧的固定噪声，不是事件循环的空转或阻塞。
  - **证据**：`D:/autostack/plan-artifacts/plan-1134/t04/d1134-01/`（`m1..m3`、`v4..v6`、`split1..2`、`t20/t60/t200/tick3000`）。
- **关闭条件**：merged 模式 `WM_NULL` 250 ms 探测在采样窗口内连续 ≥5 轮零超时（每轮 ≥20 次门闩期输入），停顿根因有定位数据与修复提交；届时在 PLAN-1134 §9 与本条同时记录。
- **关闭记录（2026-11-27，`t04/wm5/r1..r5`）**：
  - **连续 5 轮窗口内零超时**，每轮 **20/20 门闩期输入**（`latched=True`）、输入→绘制 P95 **0.13–0.40 ms**；每轮探测 ~1450–1500 次、帧数 ~2300。
  - **探测口径补强**：`wm_null_probe` 现记录**每次往返时延**（`latencies_ms`）。5 轮的分布：**中位 3.7 ms、p90 10 ms、p99 13–14 ms**；每轮仅 2 次 >250 ms，且**两次都在采样窗口之前**（`offset=None`，启动阶段），窗口内 0 次。
  - **根因与修复**：① 排序表头 handler 4.3 s → 173–232 ms（D-1134-05，`f69056c8`）；② owner "等退出标记"在长 handler 期间每拍空等 300 ms（`ef852fe4` 链）。定位面：`in_step`/`in_view` 两个标志 + `view()` 计时（平均 3.1–3.8 ms、最大 5.9–11.3 ms）。
  - **保留的限定（重要）**：该探测对**机器负载敏感**——此前在并行编译/测试时跑的批次（`t04/d1134-01/m1..m3`、`v4..v6`）窗口内出现过 2–6 次 257–267 ms 超时、且每轮只发出 180 次探测（每次往返 ~230 ms）。同一构建在静默机器上 p99 为 13 ms。即：残余越界是**争用下的长尾**，不是应用侧停顿（8 s 级连续不泵消息自修复后未再出现）。
- **待裁定**：按上述读数，剩余的 257–267 ms 越界与 `in_view`/`in_step` 都无关、且不随步进周期变化，落在 iced/winit 的呈现路径或探测自身的调度量子一侧。请用户裁定：(a) 另立计划追 iced/wgpu 呈现侧（本计划不再修）；或 (b) 把 AC-04 的 `WM_NULL` 子句改写为"零次 > X ms"（本机实测最大 267 ms，建议 X=300）并具名记录；(c) 继续在本计划内深挖（需新的定位手段，如 present 阶段打点）。

## D-1134-02 — AC-04 余项未实测（OPEN，2026-11-26 PLAN-1134 work 登记）

  - **现象**：PLAN-1134 AC-04 的下列腿尚无实测：① 结束进程的 **UI 对话框流程**（选中行 → 结束任务 → 确认 → 拒绝后对话框收尾）；② 受检 **A2Vue + Chrome** 的 split 客户端运行（取消传播、业务 `false`/拒绝/超时/取消可区分）；③ **输入在门闩释放前被呈现**——2026-11-27 起有**单点**直接证据（025 真窗单实例、4 s 门闩，`SetFast` 派发后 300 ms 结算，同一毫秒派发的 `Tick` 8748 ms 才结算；auto-ui `ef852fe4`，D-1134-03 已关闭），但 **20 次门闩期采样的重测未达标**：20 次点击 2 ms 内突发灌入时 16 次 `Ok`、4 次 `Dropped(Overloaded)`（队列上限），全部在 455–1233 ms 分四批呈现，**都晚于当时在途的那个 `Tick`（194 ms 完成）**。随后按节奏重测（**20 次独立运行、每轮点一次**）：20/20 `latched` + `Ok`，派发→结算中位 70 ms、最大 142 ms，**19/20 早于在途请求（7.8–12.8 s）呈现**，写入 20/20 保持——腿 ③ 有了多点证据；未覆盖的是「每轮 ≥20 次门闩期输入」的突发形态（见 D-1134-01）。旧 VM 兼容对照已于 2026-11-26 完成（刷新/名称排序经 MCP 实测，并修掉迁移引入的名称排序回归，见 D-1134-04）。
- **已关闭的部分（2026-11-26，auto-ui `b485ee51`）**：复审 D8 的门缺口已修——merged 的进程内会话此前因 `file-session-` 键被 `route_request` 整体跳过 `check_sys_kill_policy`，拒绝只落到 VM 门的 `false`；现在进程内请求按 app_id 先过同一张策略表。服务边界上的拒绝/放行在两拓扑各有真实专用进程实测（`plan1134_kill_gate_topologies`）：拒绝 = 403 + `sys.kill.permission_denied`、目标存活；放行 = 目标被结束。
- **owner**：PLAN-1134 T-04 余项。
- **2026-11-27 进展（腿 ③ 与旧 VM 复测已完成，腿 ①② 见下）**：
  - **腿 ③（20 次门闩期输入）达标**：真窗 025、`AUTO_UI_CHECKED_LATCH_HOLD_MS=400`、脚本按节奏在 20 个相距约 100 拍的步上点击不联网控件（`SetFast`）。merged 5 轮、split 2 轮，每轮 **18–20 / 20 次 `latched`**、全部 `Ok`、输入→绘制 **P95 0.16–1.64 ms**（门槛 250 ms）。证据 `t04/d1134-01/{m1..m3,v4..v6,split1..2}.json`。
  - **旧 VM 兼容对照（含本轮排序改动）**：真机 `auto run -r vm`（025，工作树工具），把持久化偏好置为 `name/asc` 后启动——表头显示 `名称 ↑`、行序按名称升序、**预算错误 0**、每 Tick `[VM-CPU] … slice-resumed to completion` ≈ 600k 步（上限 10M）。对照修复前：名称排序撞 1000 万步、其后每个 Tick 都失败。证据 `t04/oldvm/run3.{log,err.log}`；测后已把偏好还原为 `cpu/desc`。
  - **腿 ①（结束进程 UI 对话框流程）已驱动但收尾不成立**：`clickmsg` 脚本步（本轮新增：按消息名定位当前帧动作）走到 `RowCtx` → `RequestKill` → `ConfirmKill`，前两步 `Ok`（对话框开、目标 = 选中 pid），`ConfirmKill` 到达后端并被拒（403 + `sys.kill.permission_denied`），但事件以宿主级错误中止、**`.kill_dialog_open` 留在 true**——被拒后的对话框收尾无法在受检包车道上完成，见 D-1134-08。证据 `t04/killdialog/deny4..deny8.*`。
  - **腿 ②（受检 A2Vue + Chrome）**：未做，被两条产品路径同时挡住（2026-11-27 实测，工作树工具二进制含 slice ④）：
    1. `AUTO_UI_ACE_VUE=1`：`ace.vue-lane-unsupported`——`App[.Pause/.Play/.SelectTab/.SetFast/.SetNormal/.SetSlow/.Tick]` 没有一个 handler 可由 ACE lane 派生（lane 派生不看包面投影；025 的 App 全是 store 委托）。证据 `t04/chrome/run1.err.log`。
    2. 默认 legacy 生成道：前端组件生成成功，**生成的 Rust 后端编译失败**——`025-sys-monitor-990b9706-back/src/sys_info.rs:3` `error[E0432]: unresolved imports crate::types::system_snapshot, crate::types::kill_process`（`api.at` 的函数被写进**类型**导入表），后端进程起不来。证据 `t04/chrome/run2.err.log`。
    3. **受检包面视图的元素表不认识 025 用到的原语**（2026-11-27，本轮新增的浏览器档实测）：`checked_widget_view.js` 的内建元素表只覆盖原生标签与 dialog/table 族，025 用的 `badge`（shadcn 徽标）与内联图表的 `svg`/`path`/`line` 都不在其中、也没有组件注册钩子，视图在 setup 阶段抛 `ace.widget.view: unsupported element 'badge'`。**本轮已补这四个映射**（`badge→span`、`svg/path/line` 直通；与既有 button/table/dialog 族同一手法），补齐后视图**能挂载并渲染 025 的完整外壳**。
    4. **受检 A2Vue 产物对 025 的快照 `double free on Str#1779`**（同一轮，补完元素表后暴露）：快照请求成功返回（桩后端 `snapshot_served=1`）、外壳与表头都在，但应用快照时抛 `pageerror: double free on Str#1779`，进程行不落地。即受检 SFC 里字符串所有权的 lowering 在这条数据形状上有重复释放——比元素表更硬，属生成器的所有权语义面。**复现**：`AUTO_UI_ACE_WEB_E2E=1 cargo nextest run -p auto-ui-runtime --features ace-bridge --test plan1134_a2vue_chrome`（一次约 14 s）。**不是本计划排序改动的回归**：把 025 的 `src/front/*` 回退到 `f69056c8^`（合并排序之前）后，用 `P1134_A2VUE_APP=<那份工程>/src/front/app.at` 重跑同一夹具，仍报同一条 `double free on Str#1779`（外壳与表头同样渲染、进程行同样不落地）。
  **已定位到具体规则（2026-11-27，临时给 `rt_body.js` 的 `explicit_free` 加了 stack dump 后取到）**：
  - 栈：`A2xOwnedStr.explicit_free` ← `a2x_str_free` ← **`a2x_rec_free_t4_backm3_api_SysSummary`** ← `..._runtime_handler_0_0`（`Init` 里执行 `.Refresh` 的那一段）。
  - 生成码形状（`front.extra` 5813/7197 附近）：`l98___agg_effect_1 = snap["summary"]`（**从解码出来的快照里取子记录**）→ 作用域结束时 `a2x_rec_free_t4_backm3_api_SysSummary(l98___agg_effect_1)` 释放这 5 个 `Str` 字段 → 随后父记录 `Snapshot` 的释放又释放同一批字符串（`a2x_rec_free_…Snapshot` 会 `a2x_rec_free_…SysSummary(x["summary"])`，见 3168）⇒ double free。
  - **不是 025 能绕开的**：读**嵌套记录字段**（`.summary.*`）本身就会产生这个"拥有型聚合临时"；试过删掉 `snap.summary == nil` 两道记录态判空，仍报同一条（只是换了个临时）。除非完全不用 `.summary.*`，而那正是 API 的主要形状。
  - **落点**：`a2x-ts` 的聚合临时 lowering——当临时绑定的是"来自 dyn/解码对象的子记录"（借用）时，要么发 `a2x_rec_clone_*`（`front.extra` 3024 已有该函数）让它真正拥有、要么标记为借用并在作用域结束**不**发 `rec_free`。改完用本夹具（`AUTO_UI_ACE_WEB_E2E=1` 的 `plan1134_a2vue_chrome`）与 `plan980_package_sfc`/`plan114_widget_packages` 回归。
  **收敛路径**：用 `P1134_A2VUE_APP` 对 025 做逐单元收敛（先只保留 `sys_store` 的 `Refresh`，再逐个加回消费单元/视图）。  **最小复现不可得（诊断记录）**：试过用一份"只取快照 + 渲染 `for p in .store.procs { text p.name }` + 一个 f-string"的极小工程收敛成因，生成器直接拒：`source.age.sfc-expr: expression shape outside this slice`（该形状不在受检 SFC 的表达式切片内）。所以定位要靠 025 本身 + 上述夹具；下一步可用 `P1134_A2VUE_APP` 对 025 做**逐单元/逐视图**收敛（先只保留 `sys_store` 的 `Refresh`，再逐个加回消费单元）。
    - **owner**：AutoUI 生成/运行时侧（`auto-ui-tools/src/vue.rs` 的后端模板与 lane 派生、`checked_widget_view.js` 的元素表/组件注册、`ace_package_sfc` 的字符串所有权 lowering）。关闭条件：025 能以 `AUTO_UI_ACE_VUE=1` 起前端 + 后端并在 Chrome 里跑通 V-05 的四项判定（新加的 `plan1134_a2vue_chrome` 打开 `AUTO_UI_ACE_WEB_E2E=1` 即绿）。
- **2026-11-27 复审 F-3 更正（口径）**：门闩轮的 `latched` 点击多数在在途事件**结束之后**才结算，不能充当"逐次在门闩释放前呈现"的证据；该性质的真实证据只有 20 轮 paced（每轮一次点击、4 s 门闩），而那 20 轮**全是 merged**（19/20 早于在途 `Tick` 7.8–12.8 s）。本轮补的 split 20 轮 paced（`t04/ac04_split_paced/s1..s20`）是 20/20 `latched`、20/20 `Ok`、派发→结算 109–135 ms，但 **split 下门闩 seam 不扣住请求**（同一夹具里 `Tick` 60–70 ms 就结算，`presented-before-release` = 0/20）。**补充读数（同日再核）**：这些 split 样本的 `backend_ok=true`、`procCount=319`（真实数据流过代理），但一次 20 s 运行只发出 **2 次**快照请求、且每次都带 4 s 扣留——即实例几乎整段运行都处在"有一枚被扣住的请求"窗口里；因此 20/20 次 `latched=True` + 109–135 ms 呈现可以读作"在被扣住的请求释放前呈现"，只是缺"该请求的释放时刻"逐条对照（merged 侧有 19/20 的直接对照）。要把它升级成同强度证据，得让 provider 在 split 路径上也记录请求的开始/释放时刻（下一步的小改动）。
- **关闭条件**：余下各腿各有真窗/真浏览器实测证据入 PLAN-1134 §9。

## D-1134-08 — 受检包车道上「服务拒绝」不能被 `try/catch` 收下（OPEN，2026-11-27 PLAN-1134 work 登记）

- **现象**：025 的 `.ConfirmKill` 用 `kill_process(target).await` 结束进程。授权拒绝是 HTTP 403 + 稳定码 `sys.kill.permission_denied`（§5 约定「服务拒绝走语言错误」）。实测这条拒绝**不会**进 handler 的 `catch`：
  - **store 体 `try { … .await … } catch { … }`**：包能装载、能派发，拒绝时事件以 `widget entry … did not succeed: Error { message: "http.client: HTTP 403: {…sys.kill.permission_denied…}" }` 结算，catch 分支从未执行，事件写入按失败整笔回滚（`.kill_dialog_open` 仍是 true）。`t04/killdialog/deny4/deny5`。
  - **组件层 `try { store.ConfirmKill() } catch { store.KillRefused() }`**：投影直接失败——`source.age.component-unsupported: module app::processes: model has no field 'store'`（try/catch 体内看不见跨单元 store）。`deny6`。
  - **对照**：成功路径（策略放行）在服务边界成立（`plan1134_kill_gate_topologies` 2/2），说明门与拒绝码本身正确，缺的是**语言/宿主的可捕获性**。
- **取证（2026-11-27 补强，口径要点：受限的是"受检后端客户端"这条路径，不是所有 Http）**：
  - **包面 store（025 的路径）**：`try/catch` 编译通过，但被拒的 `kill_process(...).await`（`auto:back:` 受检后端客户端）**不进 `catch`**——事件以 `widget entry … did not succeed: Error { http.client: HTTP 403 … }` 中止并整笔回滚（真窗 `t04/killdialog/deny4/deny5/deny7/deny9`）。**现行钉点也是这个行为**：`plan981_age_package_av`（~L1600）对 `HttpFailure::Rejected` 断言 `with_http_worker(...).unwrap_err()`，即"拒绝 = dispatch 失败"，与 §5 的"服务拒绝走语言错误"冲突。
  - **`node` 声明的组件**：`try/catch` 连编译都过不了（`mir.invoke-profile: invoke requires the closures profile`，catch 被脱糖成闭包调用）。注：`widget` 声明 + `Http.get_json` 的 catch 在 PLAN-117 已有承载与用例，所以这一条**只覆盖 `node` 面**，不推广到组件面全体。
  - 结论：要 AC-04 的"拒绝后对话框收尾"，得让**受检后端客户端的失败**在 await 点可被 `catch` 接住（§5 的原意），落点见下。
- **这不是新回归，而是现行契约**：`plan981_age_package_av` 里已钉住「`HttpFailure::Rejected` → `dispatch` 返回 Err（`http.client: request rejected`）」；即包车道今天把服务拒绝定义成宿主失败而不是语言错误，§5 的终态表与这条钉点冲突。修它要同时改这条既有契约、`av-core`/`ace-av` 的错误传播和 AGE 包面的 `try/catch` 覆盖 await 失败——跨 owner 的契约变更，不是小修。
- **影响**：AC-04 的「授权拒绝时…完成对话框收尾」在 025 上不可达；同类形态（任何句柄在 `.await` 后被拒的可选失败处理）都会让整个事件中止而不是走业务分支。§5 的终态契约（服务拒绝 = 语言错误）在包车道尚未成立。
- **owner**：AutoLang ACE `av-core`/`ace-av` 的 Http 车道错误传播 + AGE 包面 `try/catch` 覆盖 await 失败（可能同时需要 `age_package` 投影允许 `store.*` 出现在 try/catch 体内）。
- **若裁定"改契约"，落点（已核）**：
  1. `ace_av_core` 的 http park/resume：现在把 `HttpFailure` 变成本次 `dispatch`/`resume` 的外层 `Err(String)`（`component_event_sessions.rs` 的 `with_http_worker*` 返回处）。要改成**在 await 点把失败抛进解释器错误通道**，让 `try/catch` 收得到；未捕获时行为仍是事件失败（终态 `Error`/`Timeout`）。
  2. 钉点 `plan981_age_package_av`（`session.with_http_worker(...).unwrap_err()` + `http.client: request rejected`）随之改成"有 catch 时进 catch 分支、无 catch 时事件仍失败"，两种形状各一条。
  3. 025：把 `.ConfirmKill` 的 `try { let killed = kill_process(target).await … } catch { … }` 加回，并在 catch 里交 `store.KillRefused()` 关对话框 + 记 `kill_error`（本轮已试过两种写法，见上）。
  4. 验收：真窗 `AUTO_UI_VM_SYS_KILL_POLICY=deny` 下 `st_kill_dialog_open=false`、目标进程存活、`kill_error` 非空；`allow` 路径仍结束目标。
- **关闭条件**：受检包车道上一次被拒的 `Http`/`back.api` 调用能被 `try/catch` 接住（进程内正反例：403 进 catch、200 走成功分支），且 025 的 `.ConfirmKill` 在拒绝后关闭对话框并留下可见原因；真窗 `deny` 流程里 `st_kill_dialog_open=false`、目标进程存活。

## D-1134-10 — §5 的「终态短派发回实例」未实现（OPEN，2026-11-27 PLAN-1134 T-05 复审登记 F-1）

- **现象**：PLAN-1134 §5 line 195 写"handler 无法继续的终态（`stale`、`conflict`、`cancelled`、`closed`）由宿主以一次短派发把 `{请求键, 终态}` 交给同一实例"。实现只有事件台账（`EventTerminal`）+ `take_conflict()`/`take_stale()` 交给桥/调用方（auto-lang `component_event_sessions.rs`、auto-ui `ace_state_bridge.rs`/`ace_package_bridge.rs`），两仓都没有把终态**作为一次派发送回实例**的路径。
- **影响**：源级 handler 无法对"我的这次意图被并发改写/被取消"做出反应（只能由桥查询台账）。SD-01 若按 §5 沉淀会与实现冲突。
- **owner**：AutoLang ACE 事件会话 + AutoUI 两条车道的桥。
- **关闭条件**：两种车道各有一条路径把 `{请求键, 终态}` 作为一次短派发交给同一实例（正反例：`conflict`/`cancelled` 各一次，且不产生重复提交）；或用户裁定把 §5 该句收窄为"经台账/桥查询"，SD-01 按收窄后措辞沉淀。

## D-1134-11 — 打开期的两个偶发缺口未定因（OPEN，2026-11-27 PLAN-1134 T-05 复审登记 F-4）

- **现象（R4）**：025 真窗打开时 `Init` 的请求偶发 20 s 内没到后端（复审方约 1/6 出现；实现方配对循环 0/140 未复现）。若属"请求未发出"即产品缺陷。加临时打点后连跑两个套件，第 6 轮起连续失败（打点改变时序），样本可取但定因未做。
- **现象（R5）**：同进程内第 35 次 `load_app` 挂起（3/3），0–34 次正常；nextest 每测一进程不会触发。
- **影响**：前者影响真窗验收的稳定性（表现为一次失败样本），后者只影响长进程复用（当前测试与生产入口都不复用 35 次）。
- **owner**：AutoUI 受检桌面宿主（`NodeDesktopBridge::load_app` / provider job 线程启动与 `TcpStream::connect`）。
- **关闭条件**：两者各有定位数据（失败样本上的打点或复现脚本）与修复提交，或用户裁定具名延后并写清影响面。

## D-1142-05 — 控制台车道 PE 审计含 `GetEnvironmentVariableA` 而白名单只有 `W` 变体（OPEN，2026-11-26 PLAN-1142 work 登记，基面既有红）

- **现象**：`ace-native` 的 `console_out_native_1041::out01_ac_windows_pe_import_closure_includes_console_api` 在 `a5eb5836f` 基面即红：`pe.audit.forbidden-symbol: unexpected Win32 import GetEnvironmentVariableA from KERNEL32.dll in the native platform-io lane`。程序本身构建并运行正确（stdout `audit
`），只有导入闭集审计失败。
- **归因**：`ALLOWED_KERNEL32_IMPORTS`（`experimental/ace/crates/native/src/platform_io.rs`）列 `GetEnvironmentVariableW`，而文本运行库的资源诊断探针（`resource_diagnostics_enabled`，PLAN-1054 `1298d46f9` 引入）调用 ANSI 变体；控制台车道链接文本运行库后即出现该导入。
- **与 PLAN-1142 的关系**：本轮在基线 worktree（`a5eb5836f` 独立检出）复跑同一用例，同样失败，与本计划的改动无关；本计划未改该白名单或文本运行库探针。
- **owner**：控制台车道 / 文本运行库（1041 与 1054 后继）。
- **关闭条件**：车道审计转绿（改调 W 变体、或把 ANSI 变体列入具名允许集），并在 1142 §9 记录基线对照。
- **2026-12-01 PLAN-1061 复核**：当前基线同一符号同时阻断 OUT-01 控制台和 1067 的调度 PE 候选导入审计。两项实跑结果和基线回执见 PLAN-1061 §7.4。

## D-985-W1-01 — 015-notes 原样 AV 回放仍不可装载（**已关闭 2026-11-27**，2026-11-26 PLAN-985 W1 对账登记；承接 AutoUI PLAN-105 具名债务）

- **现象**：原样 `auto-ui/examples/ui/015-notes/src/front/app.at` 在 `ace_node_desktop_window.exe` 上四个入口全部退出 4。组件面 `--source`（含 `P105_MEM_BACKEND=1`）：`source.age.component-unsupported: the component slice supports int/i32/bool/str/f32 model fields; field st_notes is []Note`；包面 `--project`（含同开关）：`source.age.back-api: …/src/back/api.at: unsupported checked signature for toggle_pin`（`pub fn toggle_pin(id int) ?Note`）。
- **与 PLAN-105 记录的关系**：105 §9（2026-11-21）记的首个阻断是 `.Init` 体内的 `.SeedVocab()` handler 间调用被场景重放车道具名拒。本轮实测首个阻断已前移到列表 model 字段与可选返回签名；`experimental/ace/crates/core/src/source/age_component.rs` 场景重放车道的通道调用 fail-closed 分支仍在，前两处放行后它仍是墙。105 浏览器腿与 028 Launcher 读回 Notes 启动请求不受影响。
- **owner**：AGE 组件面/包面的列表 model 字段、`?T` 返回签名、回放车道 handler 调用三处能力的 owner（AutoLang）；补证后由 AutoUI 按 105 附录命令复验 015 六 handler 链。**用户裁定（2026-11-26）**：新开 AutoLang 实现刀补证，015 留在 W1 分母，不带债务签发 `UI-W1-AV`。实现刀=[PLAN-1146](archive/1146-age-component-notes-015-av-replay.md)（2026-12-07 归档；015 收据取自包面，墙③按裁定不做）。
- **进展（2026-11-26，PLAN-1146 round 3）**：已过四道墙（详见 1146 §9），`--project` 回放现卡在 `packages/tag-input/tag_input.at`：发 `."changed"(json.stringify({ … }))`（带引号子事件派发、多行 `json.stringify` 记录字面量载荷）解析不过，报 `source.syntax: module tag_input::tag_input: expected fn, found widget`。根因是对象字面量的键名 `tag`（AGE 保留字，不能作裸键）；此前记的「带引号子事件派发」「以局部变量为值的字段」是探针误判（1146 round 5 已更正）。该包之后的 view-escape 是「借来的列表元素存进未定型列表」，同样已修。以上及后续共十处修复已于 2026-11-27 阶段复审 pass 后快进合入两仓 master（auto-lang `4844f0fca` / auto-ui `353b099f`，详见 1146 §9）。**当前阻断**：015 的源码级检查已全部通过，卡在 MIR 校验——`tag_input` 的 handler 内 `for tg in .tags`（handler 里遍历 widget 的列表型输入）报 `mir.use-after-move: read of moved slot __age_p_hidden_input_tags (list source)`；视图里的同一写法已修（auto-lang `a8d49696a`/`274ae8993`），handler 里的 move 点未定位。
- **关闭条件**：015 原样源在 `--source` 或 `--project` 入口装载并回放 Init/新建/编辑/筛选/置顶/删除链，frames≥1、errors=0；收据入 985 §5「W1 AV 收据对账」。
- **证据**：`plan-artifacts/plan-985/w1-reconcile/015-*.log`（按 2026-10-31 裁定随 985 收尾删除，要点已在上文）。
- **关闭记录（2026-11-27，PLAN-1146 阶段二）**：015 原样源经 `--project … --back-origin http://127.0.0.1:8080`（应用真实生成的 Rust 后端）装载并渲染，基准回放 exit 0、`frames_rendered=1`、`errors=[]`；Init/新建/编辑/筛选（文件夹、标签、搜索）/置顶/删除各有一次真实回放，后端落库逐项核对。收据与命令见 1146 §9 round 7，W1 行已入 `m2-autoui.md` §14（auto-lang `339de86a1` / auto-ui `10045cc1`）。

## D-985-W1-02 — W1 原矩阵无 AV 收据的行（**已关闭 2026-11-29**，2026-11-26 PLAN-985 W1 对账登记）

- **现象**：按 1071 冻结分母，下列行在 AutoUI 104–126 归档计划里找不到页级/例级 AV/Iced 收据：①示例 2 例——003-converter、011-calculator（980 §9 记 003 走主题面旧道、011-pdigit 子面未动；1071 U01 行引用的证据只覆盖 001/002）；②Widgets 页 37 页——U02 的 25 页、U03 的 calendar/sidebar/toast/sonner、U01 的 button/label/input（form 与 U02 同页）、未进 1071 冻结表的 aspectratio/textarea/toggle/togglegroup、画廊首页 index。
- **附带的簿记缺口**：1071 冻结表只列了 63 个 Widgets 页（磁盘 70 页），上述 4 页无 owner；`m2-autoui.md` §14 只登记 1071/117/121/122/116/110 的 W1 行，104/105/106/107/108/111–115/118–120/123–125 的 W1 行未沉到 canonical；auto-ui `docs/plans/README.md` 仍写 120「执行中」。
- **边界**：「无收据」不等于「不能跑」——本轮装载级回放 index 仍红（`source.age.structure: expected spacer at the declared bare-tag slot @719`），button、form 两页装载退出 0、errors 为空，但未做交互 oracle。104 的 U02 行里 005/010 输入格与 006/008/009 的 `print` 格按 2026-11-19 用户裁定 B 归 A2Vue，属已裁定边界，不在本债内。
- **owner**：示例与 Widgets 页的 AV 交付归 AutoUI 的 U 组后继计划（104/105 的后继）；§14 沉淀归 985 T-08[B] 签发前；README 归 auto-ui 簿记。**用户裁定（2026-11-26）**：39 行全部留在 W1 分母，由 AutoUI U 组后继计划补收据，不具名移出。后继计划=[AutoUI PLAN-131](../../../auto-ui/docs/plans/archive/131-w1-av-missing-row-receipts.md)（drafting，2026-11-26 立项，auto-ui `5d376833`；用户核实 127–130 为未开工的组件库立项目并同意一并提交后取 131）。
- **关闭条件**：上述 39 行各有归档交付的 AV/Iced 页级或例级收据并入 `m2-autoui.md` §14，或由用户具名裁定移出 W1 分母；在此之前 `UI-W1-AV` 不签发。
- **进展（2026-11-28，AutoUI PLAN-131 归档交付，auto-ui `45d884d6` / auto-lang `91c89c829`）**：36 行有收据并入 §14（003、menubar、button/label/input、U02 的 24 页、calendar、sidebar、aspectratio、textarea、toggle、togglegroup）；025 具名移出。**未闭**：011-calculator、画廊 index、toast/sonner（展示级）三行，语言侧缺口登记在 D-985-W1-05；§14 仍未沉淀 104–126 的既有 W1 行（SD-W1-ROWS 的后半）。
- **进展（2026-11-29，[PLAN-1159](archive/1159-w1-av-final-regressions-and-receipts.md) T-07 复核）**：画廊 `index` 在当前 master（auto-lang `e4fd7fc61` × auto-ui `96e82404`，`P105_MEM_BACKEND=1`，`--source --instances 1 --hold-ms 2000 --min-frames 1`）仍退出 4：`source.age.structure: expected spacer at the declared bare-tag slot @Span { start: 719, end: 720 }`（去/带 `P105_MEM_BACKEND` 同错）。985 r40 记的「1152 收」取自 1152 分支二进制（auto-ui `5852f7b3`）；该提交与更早的 `bb1b3d7c` 在当前 auto-lang 上已不能编译（E0046 漂移），无法在主线复现绿，故本行**不能**按「已收」签发。归属仍为 prep/结构门（1135/1153/1155/1156 的 prep 系列之间，未定位到单一提交）；关闭条件不变：index `--source` 退出 0、`errors=[]`、`frames_rendered≥1`。
- **关闭记录（2026-11-29，PLAN-985 r42 + [PLAN-1162](archive/1162-age-view-text-leaf-attr-literal-body.md)）**：39 行全部闭——最后一行 index 由 1162 的 `age-text-attrs-literal-body` 臂补齐（`--source` 退出 0、`errors=[]`、20/21 帧，两段文案读回）；canonical 台账已在 `m2-autoui.md` §14 落定（35 示例＋70 页）。`UI-W1-AV` 已按此签发。
- **进展（2026-11-29，PLAN-985 r41 对账收尾）**：39 行只剩 **index** 一行未闭——011 由 1153 包面收据（用户裁定结案）、toast/sonner 由 1155 的受检通知通道（V-01/V-02）补上处理器面；canonical 沉淀已完成（`m2-autoui.md` §14 「W1 分母逐行台账」，35 示例＋70 页）。index 的阻断已从上面「prep 系列之间、未定位」收窄为语言侧 AGE view 文法缺口，单列 **D-985-W1-06**（含最小复现）。本债的关闭条件因此等价于：D-985-W1-06 关闭（index 两面装载绿）。

## D-985-W1-06 — AGE view 文法缺「属性括号＋字面量花括号体」的文本叶臂（**已关闭 2026-11-29**，PLAN-1162 交付；r41 登记）

- **现象**：`auto-os/widgets-gallery/src/front/pages/index.at:27`、`:30` 的两处文本元素写成「标签带属性括号、花括号体内只有一个字符串字面量」：

  ```
  text (style: "text-base md:text-lg text-muted-foreground max-w-2xl mx-auto") {
      "A collection of beautifully designed, fully responsive components."
  }
  ```

  组件面 `--source` 装载退出 4：`source.age.structure: expected \`spacer\` at the declared \`bare-tag\` slot`（span 就是那个字面量）；包面 `--project …/front/app.at` 的 `routes.page.error` 为 `ace.route.page: path "/" module "index" (app::index): source.syntax: expected \`fn\`, found \`widget\``（117/123 记的同一条历史首错）。画廊首页因此两面都装不起来。
- **最小复现**（当前 master auto-lang `c646dbf6c` × auto-ui `96e82404`，`P105_MEM_BACKEND=1`，证据 `plan-artifacts/plan-985/w1-reconcile/r41/`）：

  ```
  widget P {
      model { q str = "" }
      view { col (style: "gap") { text (style: "abc") { "hello" } } }
  }
  ```

  该片段与整页报错逐字相同；`span (style: "abc") { "hello" }` 同样触发；包内外、带/不带 `P105_MEM_BACKEND`、`P115_LEGACY_PREP=1` 结果一致。
- **归因更正**：与 prep 和装载入口无关——把页面逐块删减后，hero、搜索栏、9 个分类段与页脚都不是必要条件，最小形就是一个文本叶形状；包内外、带/不带 prep 开关结果一致。旧绿收据的 auto-ui `5852f7b3` 在当前 auto-lang 上已不能编译（E0046），本轮无法重放对照，故不断言「本来就缺」还是「某次文法改动带走」；可断言的是 1153/1154/1156 的三处文法改动各自只放宽 try/catch、`age-if-value`、widget 参数括号，均未触及这条形状。对照既有的两条同义臂：`age-text-literal-body`＝`text { "label" }`、`age-text-literal-props`＝`text "label" (attrs)`；缺的是「属性括号在前、字面量在花括号体内」这一形。70 个 Widgets 页里只有 index 用这个形状（`grep -n '^\s*"' pages/*.at` 只命中 index 两处），所以它是 index 独占的首错。
- **owner**：AutoLang AGE view 文法（`experimental/ace/grammars/auto-source.at` 的 `age-view-element`/`age-element-props-body` 与 `cst/project.rs` 的文本叶投影）。做法参照 `age-text-literal-props`：新增一条「`<text-head> (attrs) { "<literal>" }`」臂并投影为同一个文本叶（label=字面量，items=属性项）；若扩到任意标签，须先有语义裁定，不默认放宽。
- **关闭条件**：index `--source` 与 `--project`（路由 `/`）装载退出 0、`errors=[]`、`frames_rendered≥1`；新臂有永久回归（正例＋「属性行＋字面量混写」的负例），两个 AGE 文法 ID 按既有程序重钉且 12 个邻接 profile 逐字节不变。
- **关闭记录（2026-11-29，[PLAN-1162](archive/1162-age-view-text-leaf-attr-literal-body.md) 交付 `28a636eb5`＋复审补丁 `8610fcff7`，ff-only 落 master）**：新增 `age-text-attrs-literal-body`（两 AGE 面、只认 `text` 头、体恰一字面量），投影并入既有 `text_props`/`text_literal_props` 分支；永久用例 `plan1162_text_attrs_literal_body` 6/6（含与 `text "<label>" (属性)` **发射逐字节相等**、混写负例、非 `text` 头负例、两兄弟臂对照）；文法 ID 重钉 age-component `20f7af84…`→`0ba5be47…`、age-package `77cf35fc…`→`29f47f82…`，`plan981_grammar_scope` 4/4 证明 12 非 AGE 与 age-h0 逐字节不变。收据：index `--source` 两次退出 0、`errors=[]`（20/21 帧）、`sessions[0].labels` 读回两段文案；相邻九页 `errors=[]`；`cargo t ace-av` PASS。包面 `--project` 的后续阻断另记 **D-1162-01**（不属本条关闭条件：W1 行登记入口是 `--source`）；若将来要以包面路由作整包入口，先闭 D-1162-01。

## D-1142-06 — 脚本顶层 `let`/`var`（全局）三层缺口：解析层已闭、HIR 语句层与 MIR 全局层仍开（OPEN，2026-11-26 PLAN-1142 work）

- **第一层（已闭 `ca2ddae55`）**：`collect_global_facts` 把脚本顶层全局使用的 owner（合成 script def，不是声明行）当作错误，任何脚本全局访问都以 `type.global` 拒绝。该检查只服务 facts 报告，真正的守卫是其后的车道一致比较；放行 owner 缺失后，20 行从 `type.global` 前进到下一层，矩阵 36/78/485/0 不变、PASS 零回归。
- **第三层（已闭 `ec7ba6f93`）**：AAC 的 base MIR 现产出 `GLOBAL_GET`/`GLOBAL_SET`（内部指令 id 即 PLAN-960 线码 0x38/0x39）、按 layouts 建 cell 表与 getter/setter 访问表、两个 lowering pass 跳过无 body 的 intrinsic def、`verify_base` 校验 cell 越界与车道一致；`emit_base_mir` 另把 cell 名/车道/可变性/初始化函数顺序写成 transcript（`AAC1055_GLOBALS`，因为 ABC 线格式按 PLAN-960 不带 cell 表），`gen1-worker` 读入后填 bridge request 的 `globals`/`initializers`。矩阵 36→44 PASS（`legacy.03_variables.005_let_binding`、`av.parity.1085.script-import`、`legacy.14_borrow.002/005/006/007/009`），0 回归、0 adapter_error；`aac1050_mir` 66/66。**上述残余已闭（2026-11-27 `8dc47b523`）**：根因是脚本顶层 `var` 解析为**局部声明**（`var-stmt`，不是模块项），因此从未进入 cell layouts，`script_tail` 又把它当未知语句拒绝，模块于是没有脚本入口。修法三处：`script_tail` 接受 `let-stmt`/`var-stmt` 作普通脚本语句；声明预扫把脚本顶层局部声明归到脚本入口 body；脚本 body 按其 kind 降级（模块 cell 走 cell 写、脚本局部 `var` 走本地 assign）。实测 `var a = 1`+`1`→1、`var a = 1`+`a = 2`+`a`→2、`var a = 1`+`var b = 2`+`b`→2、`let x = 42`+`let v = x`+`v`→42；矩阵 44→47 PASS（+`legacy.03_variables.001_var/002_var_assign/003_var_mut`），0 回归、0 adapter_error。
- **第二层（部分）脚本语句尾部**：`script_tail`（`aac/hir/core_hir.at`）只接受「全局声明 + 一个末尾表达式」，顶层赋值语句直接 `hir.unsupported`（`var a = 1` + `a = 2` + `a`、`legacy.03_variables.008_simple_block`、`legacy.14_borrow.001/004/011/016` 等）。此外脚本顶层语句的表达式 `owner` 只在尾表达式上被设为 script（`lower_expressions` 第 940 行），其余顶层语句即使放行也不会被降低——脚本需要一个自己的 body block 逐条降低（全局声明由 initializer def 承担，赋值走 global write）。
- **路线 (b) 的实测否定（2026-11-26）**：原先设想「脚本顶层绑定降为 script def 的局部变量」以绕开 MIR 全局。实测表明该路线对脚本**不成立**——脚本模块的顶层 `let`/`var` 是**独立的模块项（global item）**，`script-item` 只承载尾部语句序列（`let x = 42` 与尾表达式 `x` 是同一模块的两个成员）。因此 `script-item` 的 children 里没有这些绑定（探针里 `first_child(links, script)` 的首个元素就是尾表达式），无法就地降级；即便强行把模块全局排除出 layouts，入口也会失去初始化语句与槽。**结论：脚本程序的顶层绑定必须走真正的 globals（路线 a）**，工作量集中在 AAC 的 MIR 生产侧（见下一条）。
- **第三层（OPEN）MIR 全局面不存在**：`aac/mir/{base_ir,lower_base,verify_base,base_abc}.at` 完全没有 `global` 相关代码（`grep -n global` 零命中）。HIR 侧已把全局建模为 getter/setter intrinsic + initializer def（`core_globals.at`），但 MIR 不会把它们变成 `GlobalGet`/`GlobalSet`，也不产出 av-core `MirModule.globals`/`init`，因此任何脚本全局读写都在 `lower_base` 的 profile 白名单处报 `mir.base-profile`（最小复现 `let x = 42` + `x`）。av-core 的 MIR/ABC 本身支持 globals，缺口纯在 AAC 的 MIR 生产侧。
- **影响**：`legacy.03_variables.*`（5）、`legacy.14_borrow.*`（借用族 20 行新前沿）、`av.parity.1083.script-tail-is-value`、`av.parity.1085.script-import`、`legacy.07_objects.*` 与 `legacy.15_nested_mutation.*`（还需对象字面量）等数十行全部卡在这两层之后。
- **owner**：PLAN-1142 T-04/T-05（脚本入口与全局初始化）。
- **关闭条件**：脚本顶层赋值被 `script_tail` 接受并随脚本 body 降低；MIR 产出 globals 表与 `GlobalGet`/`GlobalSet`（含可变性验证）；`let x = 42` + `x` 与 `var a = 1` + `a = 2` + `a` 有真实 PE 正例，且未标注全局的类型不符仍有负控。

## D-1142-07 — `.view` 落在 owned text 上产生 `mir.type`（OPEN，2026-11-26 PLAN-1142 work）

- **现象**：`let s = "hello"; let v = s.view; return v.len()` 在 MIR 阶段报 `mir.type`：共享借用返回 `StrView` 车道，而相关槽仍是 `Str` 车道，缺少显式视图槽。
- **与实现的关系**：PLAN-1142 T-05 本轮只放行了非文本车道的 `.view`（借用即接收者表达式）；文本借用需要 MIR 侧真正建立 VIEW 槽并在作用域结束释放。
- **owner**：PLAN-1142 T-05（借用与文本视图）。
- **关闭条件**：owned text 的 `.view` 产出可用 `StrView` 绑定（`len`/切片/比较可读），并有借用结束后仍可使用源值的正例与越界使用的反控。

## D-1142-08 — `is` 的聚合臂节点家族（`agg-is-stmt`/`agg-match-arm`）：Result 与 option 已闭、脚本顶层与 `.?` 仍开（PARTIAL，2026-11-27 PLAN-1142 work）

- **根因（实测）**：`experimental/ace/grammars/auto-source.at` 为 `is` 声明了**两套**规则，且两套都进入 `aac` profile 的规范语法数据（`aac/syntax/syntax_grammar_data.at` 的 `aac_parts` 解出 `is-stmt` 3 次、`agg-is-stmt` 1 次、`match-arm` 2 次、`agg-match-arm` 1 次、`agg-arm-rhs` 1 次）：
  - `is-stmt` + `match-arm` + `block(field: "body")`——块臂；
  - `agg-is-stmt` + `agg-match-arm` + `agg-arm-pat{pattern,payload}` + `agg-arm-rhs{block|expr|assign-stmt|return-stmt}`——单语句臂只有这套能解析，scrutinee 被包进 `condition-expr`。
  块臂源码两套都能解析，`is-stmt` 胜出；单语句臂的节点 kind 因此是 `agg-is-stmt`。
- **已闭（Result 面，2026-11-27 `bdd581b3f`）**：`lower_blocks` 放行 `agg-is-stmt`，`lower_result_match` 同时解析两种臂形状（`pattern`/`body` 与 `agg-arm-pat`/`agg-arm-rhs`），scrutinee 经 `scrutinee_row` 取带 use 事实的行；表达式臂降为丢弃效果语句、`return` 臂降为带 `return_exit` 的单语句块。真实 PE：`Ok(n) -> return n` → exit 5，`Ok(n) -> print(n)`/`Err(e) -> print("zero!")` → stdout `zero!
`；矩阵 47→48 PASS（+`av.parity.1083.result-fn-str-error`），PASS 零回归。
- **仍开（同族三处，均实测）**：
  1. ~~option 的聚合臂~~ **已闭（2026-11-27 `40445dafa`）**：`lower_option_match` 两形状解析；真实 PE `None` 腿 → `none\n`、`Some(10)` 腿 → exit 10。
  2. ~~脚本顶层 `is`~~ **已闭（2026-11-27 `cad4aa986`）**：根因不是 `is`，是函数尾表达式里的构造未定型 + 无尾值脚本被拒；脚本 `var r = pick(2)` + `is r { Ok(n) -> print(n) .. }` 真实 PE → `10\n`。顶层 `let` 形态另属 D-1142-10（Result 全局）。
  3. **`.?` 传播**：**函数内局部形态已闭（2026-11-27 `90506359e`）**——`let a = x.?` 真实 PE 两条腿（Ok→3 / Err 传播→7；Some→3 / None→9）。调用接收者 `f(b).?` **已闭（2026-11-27 `ab3d77c7b`）**：链式 `parse(2).?` + `parse(3).?` 真实 PE → exit 5，Err 腿传播 → exit 7。仍开：(b) 脚本位置的传播（无外层函数，语义是错误退出）；(c) 定型侧不校验外层函数族，靠 HIR 具名拒绝。`legacy.16_option_result.007/008/009/010/011/012/020` 因此仍不 PASS（另见 D-1142-10 的 Result 全局）。
- **影响**：`legacy.16_option_result.020_result_propagate`（脚本级 + `.?` + 单语句臂三者叠加）与 `legacy.04_control_flow.008/009`（或模式 + 单语句臂）仍不 PASS。
- **owner**：PLAN-1142 T-05（结果/option 分支与传播）。
- **关闭条件**：`.?` 的脚本位置有真实 PE 正例与错误腿，且不兼容的外层函数在定型阶段即具名拒绝。

## D-1142-10 — 模块全局的初始化器只支持 int/bool 车道（OPEN，2026-11-27 PLAN-1142 work）

- **现象**：顶层 `let r = pick(0)`（`pick` 返回 `!int`/`?int`）在 HIR 报 `hir.unsupported`/`hir.reference`；同一初始化在函数内或脚本局部 `var r = pick(0)` 正常。
- **根因**：带函数的模块里，顶层 `let` 是**模块项（全局 cell）**而不是脚本语句；`lower_global_initializers` 明确只放行 `lane == integer || lane == boolean`，cell transcript 也只写 `int|bool` 车道字。Result/Option/text 车道的 cell 需要 MIR cell 车道表、transcript 与 bridge `WireGlobal{ty}` 一并放行。
- **影响**：`legacy.16_option_result.020_result_propagate`（`let result = chain()`）即便 `.?` 落地也过不了这一层；任何以 option/result/text 全局开头的程序同理。
- **owner**：PLAN-1142 T-05（全局初始化）/ T-06。
- **关闭条件**：`let r = <result/option 调用>` 顶层绑定在真实 PE 上可读（取到 Ok/Some 载荷），text 全局有正例，车道不符仍有负控。

## D-1142-11 — 原生后端校验器拒绝「转换结果进 text_display」且无可读诊断（OPEN，2026-11-27 PLAN-1142 work）

- **现象**：`let x = 3; print(x.as(float).as(int))` 在桥接后由机器后端报 `mn.backend.lowering: Compilation error: Verifier errors`，无细节（错误文本来自外部 mn 工具链）。函数内与脚本内同形均失败；`print(x.as(int))` 与「转换结果作返回值」正常。
- **与实现的关系**：存量原生缺口；`6925a4e56`/`cad4aa986` 让脚本层通过后才首次暴露为无主 `adapter_error`，矩阵适配器已命名为 `gen1.native-backend`（owner PLAN-1142，仍是 gap）。AAC 侧另有 `print(<f32 局部>)` 报 `mir.type`（`n9`/`n10`），是 AAC 自己的缺口。
- **影响**：`legacy.04_control_flow.011_as_float_to_int`。
- **owner**：原生后端（mn）/ PLAN-1142 T-05（数值）。
- **关闭条件**：该 MIR 在原生后端通过校验并有真实 PE 正例（输出 `3`），或后端给出可读诊断使 AAC 能具名拒绝。

## D-1142-09 — Gen1 原生车道入口不能返回 owned 文本，也不能是 Unit（OPEN，2026-11-27 PLAN-1142 work）

- **2026-11-27 扩充（`8e042d409`）**：同一边界也挡住**无尾值程序**。语料对「只打印、无尾值」的程序期望 `unit` 通道；AAC 现在能编译并正确运行它们，但入口只能合成「返回 0」的整数入口（通道 `value`），`legacy.04_control_flow.008/009` 因此从 named_gap 变为 FAIL（`av_channel` 不匹配）。Unit 入口的尝试已撤回：HIR 可放宽，但 av-core 要求返回槽被写过（`mir.uninitialized-read: return of uninitialized slot`），且本车道启动包装只收零参 i32 族入口。


- **现象**：脚本的值是文本时（`if succ { print("I won!") "succ" } else { .. "failed" }`，或纯字面量 `"done"`），编译产出 MIR/ABC 后在桥接处失败：`mir.entry-sig`（collections/closures 家族入口结果必须是标量）或 `bridge.native-entry`（启动包装要求零参 i32 族入口）。
- **与实现的关系**：av-core `mir_verify` 的入口合同只对标量（data 面另放行 owned `Str` 结果，但要求 host 侧接收并单次释放）；Gen1 的 PE 车道以退出码承载入口值，没有文本通道。此前这类源码在更早阶段（`hir.unsupported`）即被拒，边界从未被触及；`6925a4e56` 让脚本值位置 `if` 通过后首次暴露为无主 `adapter_error`，矩阵适配器已把它命名为 `gen1.entry-result`（owner PLAN-1142，仍是 gap）。
- **影响**：`legacy.04_control_flow.004_if_with_bool` 及任何文本值脚本/程序在 Gen1 车道上不可能 PASS。
- **owner**：PLAN-1142 T-05（脚本入口）/ 1143（三代表认证的入口合同）。
- **关闭条件**：入口结果为 owned 文本时有明确的车道合同（host 接收并释放，或具名拒绝在编译侧而非桥接侧），`004_if_with_bool` 要么 PASS 要么成为编译侧具名拒绝，且矩阵保持 0 adapter_error。

## D-1142-12 — 脚本顶层文本绑定是非标量 module cell：原生 cell 层只收 int/bool（OPEN，2026-11-28 PLAN-1142 work）

- **2026-11-28 部分关闭（`9a8b8691f`）**：**文本视图 cell 已端到端打通**（`let s = "hello"` 的字面量直接绑定），真实 PE 上 `print(s)`、`s.len()`、`s.view`、`let t = s` 均正确；矩阵 89 PASS / 0 `adapter_error`。**仍开**：(a) owned 文本 cell（`var title Str = "..".clone()`）需要 owned 车道的 cell 载体；(b) List cell：`var items = [20, 22]` + `fn main` 整个程序解析成一个 `script-item`，数组字面量降低只在语句层，模块级 `auto-var-item` 取不到该路径。

- **现象**：脚本（`entry-mode: program`）顶层的 `let s = "hello"` / `var title Str = "..".clone()` 在 Gen1 编译侧为 `hir.unsupported`，位置是该声明行。受影响语料行（均为 `named_gap hir.unsupported`）：`legacy.14_borrow.{001_view_basic,004_move_basic,011_move_chaining,012_str_sliceview,013_str_slice_multi,014_str_slice_nested,015_str_slice_in_array,016_str_slice_take,018_str_slice_preserves}`（017 为 `FAIL`）与 `av.parity.1085.string-global-replacement`；同族 `av.parity.1085.list-global`（`var items = [20, 22]`）是 list cell，同一堵墙。
- **2026-11-29 再关闭一层（`dd6ea1a48`）**：(b) List cell 已端到端打通——`av.parity.1085.list-global` 在真实 PE 上 exit 42，矩阵 90 PASS。该行的根因不在原生 cell 层而在绑定与脚本检查：无标注模块 `var` 被投影成脚本项下的 `var-stmt`（类别 `local_var_decl`），脚本里的函数入口是 `nested-fn-stmt`；见计划 T-04 记录。**仍开**：(a) owned 文本 cell。
- **2026-11-29 cell 验证项盘点后仍开（`f63d08952`）**：r5 第 4 条的五项里，「释放」没有可观察的验证手段；初始化失败的除零一例（`var b = a - 1`、`var c = 4 / b`）被路由到不支持 cell 的标量车道，得到 `gen1.scalar-trap`「module global cells are outside the mn surface」而非陷阱；list cell 整体重新赋值（`items = [1, 2]`）与复合下标写（`items[1] += 1`）仍 `hir.unsupported`；无控制台效果的文本 cell（`let s = "hello"` + `s.len()`）仍 `hir.unsupported`（文本 cell 只在带 `print` 的 closures wire family 下被接受）。已验证的五项记录见计划 T-04。
- **2026-11-29 验收裁定（PLAN-1142 r6）**：T-05 可继续，T-04 保持进行中。释放须取真实 Gen1 PE 的原生资源事件，验证覆盖时旧 owned 资源恰好释放一次，以及初始化失败的清理。除零按原 oracle 实跑到运行期陷阱。其余未支持的 cell 形态仍归 1142。
- **2026-11-29 r6 收口项全部落地**：list cell 整体赋值与复合下标写（`9d056afb9`，真实 PE exit 3 / 43）；初始化除零在真实 PE 上为陷阱 exit 70（`f1c30d03c`——**更正上面「被路由到不支持 cell 的标量车道」的归因**：PE 本就以陷阱结束，失败的只是 worker 事后取陷阱原因的纯标量探针；陷阱原因 trap 31 由下一条的观测通道给出）；释放的原生运行时证据（`685f888b0`，`lifecycle` 观测面，PLAN-919 事件按资源 ID 对账：覆盖时旧值因 `replaced` 解除持有并恰好 free 一次、早于模块清理；初始化失败后已分配资源回收且无重复释放）；无控制台效果的文本 cell（`6f281116d`，exit 5 / 10 / 40）；`.move` 作用在模块文本 cell 上与顶层 `let` 声明的 list cell（`f6477ec7f`）。**仍开**并转入 D-1142-14：owned 文本 cell（`var title Str = "..".clone()`）、元素为文本视图的数组字面量、脚本尾值为文本或 list 的原生通道、自写探针的独立 oracle。本条的关闭条件（原生 cell 层支持文本与 list 通道、按原 oracle 验收、负控、矩阵零回归、0 adapter_error、`aac1050_mir` 66/66）对已支持的形态均已满足；余项已具名转入 D-1142-14，**建议本条由复审确认为 CLOSED**（未经确认前标题保持 OPEN）。

- **实测链路（2026-11-28，逐环定位，均已回退未提交）**：
  1. 语法：脚本顶层 `let` 是 `age-let-item`（不是函数体里的 `let-stmt`），属 module 全局，`collect_global_facts` 把它排进 `layouts`（cell + initializer）。其字面量行是 `str-lit`，**通道是文本视图（lane id 4 = `text_view_type()`，owned 为 3）**，被 `unary-expr > postfix-expr > atom-expr` 包裹，owner 是该 cell 的 initializer def。
  2. 第一墙：`lower_expressions` 只给 core value 通道的行登记表达式，视图通道的字面量及其包装行拿不到表达式（`value < 0`）。放行后第二墙：
  3. 第二墙：`lower_global_initializers` 只接受 `integer_type()` / `boolean_type()` 通道的 cell（`hir.unsupported`）。放开 `text_view_type()` 后 HIR 通过 `verify`，到桥处失败：
  4. 第三墙（原生）：`gen1-worker` 的 `admit_cells` 只认 cell transcript 的 `bool` / `int` 两种 lane，其它 lane 以 `gen1.abc`「cell has unsupported lane」拒绝；av-core `mir_verify` 对 `GlobalGet` 校验「global read into a slot of another type」（`global.type`）。即 module cell 的原生实现没有文本（`Str` / `StrView`）与 list 存储。
- **与实现的关系**：编译侧 HIR 两处放行只是前置条件，真正缺口在原生 cell 层（`aac-bridge` 的 `globals` / `initializers`、collections 运行时的 cell 存储、av-core 的 cell 类型等价）。保持现状时这些行是干净的编译侧 `hir.unsupported`；若只合入编译侧放行，会变成桥失败（可能计 `adapter_error`），因此未合入。回退版的 diff 留在 `plan-artifacts/plan-1142/logs/wip-script-text-cells-reverted.diff`（计划材料，merge 时删除）。
- **影响**：约 10 行 required 语料；同时是 `D-1142-06`（脚本顶层 `let`/`var` 第三层）在非标量通道上的延伸。
- **owner**：PLAN-1142 T-04/T-05（文本与 List 原生 cell 全链），1143 消费实跑证据。
- **关闭条件**：原生 cell 层支持文本与 list 通道（cell 存储、initializer 调用、`GlobalGet`/`GlobalSet` 类型等价、worker 的 lane 准入），逐项按原 oracle 验收应支持的用例及既有预期拒绝，补初始化、借用与所有权负控。矩阵 PASS 零回归、0 adapter_error、`aac1050_mir` 66/66。

## D-1142-13 — 定义了 `main` 的脚本同时带顶层语句时被拒；`ace-aac-syntax` 的 `aac1046_corpus_text` 整组并行下撞墙钟门（OPEN，2026-11-29 PLAN-1142 work）

- **现象**：(a) `var a = 1` / `var b = 2` / `a = 3` / `fn main() int { return a + b }` 在 Gen1 编译侧为 `hir.unsupported`——`supported_source_item` 因顶层赋值语句把脚本项判为不受支持，`script_tail` 给出「无尾值」，`lower_core` 拒绝「脚本入口与 `main` 并存」。纯粹的模块声明 + `main`（`var a = 1` + `fn main`）已通过（`dd6ea1a48`）。(b) 固定组 `ace-aac-syntax` 为 52/53：`aac1046_corpus_text` 的 parse 阶段 `Timeout { after: ~8.2s }`。
- **实测与归因**：(a) 是未定义形态的干净拒绝（有 `main` 时顶层语句何时执行尚无语言语义），不是回归——矩阵 `cl-res46` 相对 `cl-res45` PASS 丢失 0。(b) 用**改动前**的原生驱动（`prep/native-b18*`，2026-11-28 21:39 备）跑同一整组同样 52/53、同一条、同超时；单跑该用例新旧驱动均 PASS（5.6s / 6.5s）。即既有的整组并行墙钟门问题，与 `dd6ea1a48` 无关；按仓规记为首次红 + 对照归因，不充 PASS。
- **与实现的关系**：(a) 若要支持，需要先定语义（顶层语句并入 `main` 之前？），再让 `promote_module_script` 与脚本入口共存。(b) 需要单测该用例在整组并行下的耗时构成（parse 预算 `FrontBudget::WORK_OWNED_64MIB` 之外的 8s 墙钟来自哪里），再决定是放宽门还是拆用例。
- **owner**：PLAN-1142 T-04（a）；ACE 语法一致性组 owner（b）。
- **关闭条件**：(a) 该形态有明确的语言语义并且真实 PE 结果正确，或语料明确其为拒绝用例；(b) `ace-aac-syntax` 整组 53/53，且对照证明不是靠放宽门得到。

## D-1142-14 — 借用语料行的四个剩余缺口：文本/list 尾值通道、视图数组、owned 文本 cell、真切片语法（OPEN，2026-11-29 PLAN-1142 work）

- **来源与分类**：`legacy.14_borrow.{008,012,013,015,016,018}` 六行此前笼统记为「切片缺口、`hir.unsupported`」。逐行用真实 PE 探针量清（把尾值换成 `print` 以分离降低与通道）后是四个不同问题：
  1. **原生程序车道没有文本/list 尾值通道**（012、013、018，以及其余各行的语料形态本身）。这些行的降低已经能跑——`let s = "hello"; let v = s.view; print(v)` 输出 `hello world`、`f"[$v1, $v2]"` 输出 `[hello, hello]`——但语料期望是 `channel: "text"`、`result: "hello world"`，而 `gen1-worker` 的现行约定是「原生程序车道只承载 int 退出码，文本通道不可观测」（`ChannelKind::Text::detail`），编译侧也因此拒绝非标量脚本尾值（D-1142-09）。**这是可观测契约的决定，不是编译器缺口**：需要裁定原生 PE 如何回传文本/list 结果（走哪个流、如何与 stdout 字节区分），未裁定前不动。
  2. **元素为文本视图的数组字面量**（015：`[s1.view, s2.view]`）。事实链：HIR 文本能正确生成（`list { elem: str }`）；拒绝码来自 `core_records.at` 一处字面量 `-33`（非闭包记录的字段车道不许是文本视图），发生在 HIR 文本回绑时；放开后桥那头的 av-core 校验器接着拒绝 `mir.type.list-elem: uses a borrowed view as an element/payload kind`——**运行时契约禁止元素为借用视图的 list**。正解是语义层面的：字面量持有 owned 拷贝、类型 `list<Str>`。一次实现尝试（定型把元素类型定为 owned 文本 + 降低时逐元素 `owned_text_position` 转 owned）仍停在另一处未定位的类型检查（位置为整个程序范围），九次构建后停手并回退，未提交。下一步应先用「按数值 `-33` 查来源」的办法（覆盖 `core_records.at` / `core_atom_bound.at` 的字面量，而不只是 `core_hir.at` 的 `hir_type_error()`）定位该检查。
  3. **owned 文本 cell**（`var title Str = "..".clone()`，`av.parity.1085.string-global-replacement`）：需要 owned 车道的 cell 载体（原 D-1142-12 (a)）。
  4. **真正的切片语法** `s[0..5]` / `s[6..]`：不在上述语料行里（那些行的名字带 slice 但内容是 `.view` 绑定），定型阶段即 `type.unresolved`，从未实现。
  已闭合的相关形态（`f6477ec7f`）：`.move` 作用在模块文本 cell 上（016 的降低形态，真实 PE 输出 `hello` / 5）；`[x.view, y.view]`（整数接收者，008 的降低形态，长度 2、和 30）；顶层 `let` 声明的 list cell。
- **r5 第 4 条的「独立 oracle 双验」对本会话自写探针未做**：cell、释放、除零、文本各批的自写探针期望值由源码手工推得；语料行有配对的 AV 校验，自写探针没有另跑独立 oracle。
- **另一条既有红**：`aac1050_bridge::auto_text_abc_runs_through_bridge_av` 在 `685f888b0` 之前的提交上同样失败（`bridge.capability: request capabilities differ from the typed closure`）；`semantic_conformance` / `aac1050_mir` / `aac1050_bridge` 三个目标不在任何固定组里（包为 `autotests = false` 且需 `--features aac-semantics`），只能单独串行跑。
- **与实现的关系**：(1) 等契约裁定；(2)(3) 是 1142 的编译器/原生 cell 工作；(4) 需要定型与降低两侧从零实现。**过程教训**：诊断码的来源要按数值查——同一个 `-33` 在三个文件里出现（`core_hir.at` 的 `hir_type_error()`、`core_records.at` 与 `core_atom_bound.at` 的字面量），只给前者打标记会反复扑空。
- **owner**：PLAN-1142 T-04（(2)(3)(4)）；原生程序车道的 owner 与用户（(1) 的契约）。
- **关闭条件**：(1) 契约裁定后相关语料行按原 oracle PASS；(2) `[s1.view, s2.view]` 在真实 PE 上各元素可读且 `list` 元素为 owned；(3) `string-global-replacement` 按原 oracle PASS；(4) 切片语法有定型、降低与边界负控并在真实 PE 上验证；自写探针补独立 oracle。全程矩阵 PASS 零回归、0 adapter_error。

## D-1134-03 — 受检包车道在请求在途时不能提交同实例的其它输入（**CLOSED** 2026-11-27，auto-lang `f87204be4` / auto-ui `ef852fe4`；2026-11-26 PLAN-1134 work 登记）

> **关闭记录（2026-11-27）**：改为**实例 owner**——`uses_http` 实例的事件交给该实例的 owner 线程，在途期间后到的同实例事件入队、在挂起事件的段之间执行并立即出帧；续跑的挂起事件只提交自己的字段增量（并发者胜出 + `Conflict`）。包车道新增事件台账，`Dropped`/`Overloaded`/`Cancelled`/`Closed`/`Conflict` 全部结算。关闭条件逐项：同实例不联网 handler 在在途期间执行并提交可见状态——**025 真窗单实例、4 s 门闩，`SetFast` 台账 `latched=true`/`Ok`、派发后 300 ms 结算，而同一毫秒派发的 `Tick` 8748 ms 才结算**；同键不并发（owner 串行）；`HttpBusy` 不再产生、过载进台账为 `Overloaded`。回归面 31/31、稳定性 20 轮 0 败，详见 PLAN-1134 §9「2026-11-27 work · T-02 切片⑨」。**关闭不覆盖的具名局限**（留在计划里，不冒充已解决）：写入值与挂起前相同的写入按零变更处理；包车道无 `stale` 读依赖判定；字段合并只覆盖根模型；定时器在 owner 存活期间仍跳过。

- **现象**：025 走的受检包车道（`PackageStateEngine`）里，只要某实例有一个 HTTP 事件在途（Tick 刷新），该实例的**任何**其它输入——包括不联网的排序、切页——都只能排队到在途结束后才派发。实测：脚本在刷新在途时点击"名称"，`dispatch_log` 里没有 `SortName`；恢复排队门后同一点击在在途结束时派发（`t04/deferred/`）。
- **与实现的关系**：不是漏接线，是结构使然——`live.update` 在整个更新期间（含 `with_http_worker` 等待 HTTP）持有该实例 widget 的 `Mutex<MountedWidget>`，且 `http_work` 每实例只有一个槽；`025` 的包 `uses_http()`，于是 `dispatch_checked` 把**所有**事件都送进 `start_http_update`。组件车道（`AceStateEngine`）侧"挂起期提交无关事件"成立（`plan1134_conflict`/`plan1134_stale`），但那不是 025 的路径。PLAN-1134 §5 的 AC-01"等待期间可提交独立输入"在 025 的实际路径上**未满足**。
- **连带教训（已撤回）**：`4d0ae810` 曾把 `step_package_lane` 的 `ready` 门放开成"在途期间也取输入"，结果取走后被引擎以 `Dropped(HttpBusy)` **静默丢弃**（不进 `errors`/`dispatch_log`）——比原来的排队更糟。`8082bd49` 已恢复原门。AC-04 的"门闩期样本"因此只量到"注入 → 下一帧"，曾被我误报为达标，已在计划 §9 更正。
- **可观察性缺口**：`Dropped(HttpBusy)` 既不进 `errors` 也不进事件台账，调用方无从得知输入被丢。
- **owner**：AutoUI 受检包车道（`ace_package_bridge` / `ace_package_bridge/live.rs`）。
- **关闭条件**：请求在途期间，同实例不联网的 handler 能执行并**提交可见状态**（真窗 `dispatch_log` 在在途结束前出现该消息且帧更新），同键重入与写按键串行保持；`HttpBusy` 丢弃进事件台账。PLAN-1134 AC-01/AC-04 据此重测。

## D-1134-04 — `char_at` 跨面返回类型不一致，受检面缺文本序比较（OPEN，2026-11-26 PLAN-1134 work 登记）

- **现象**：同一份 AGE 源里 `s.char_at(i)` 在**旧 VM** 直接返回码点 `int`，在**受检 AGE 面**返回 `char`、需再 `.to_codepoint()`；旧 VM 对 int 调 `to_codepoint()` 不报错而是静默得 `None`。受检面既没有 Str 的 `>`/`<`，也没有 char 的 `>`/`<`（AV 的 `StrCmp` 只判相等）。因此**不存在两面通用的文本序比较拼写**。
- **后果（已修的应用侧回归）**：PLAN-1134 的 025 迁移把名称比较写成 `a.char_at(i).to_codepoint()`——在旧 VM 上比较恒假（退化成按长度，语义错误），且每字符循环让排序与其后每个 Tick 撞 1000 万步预算，偏好持久化后连 `Init` 都失败。原版用原生 `>` 无此问题。auto-ui `458d60b4` 改为只用两面语义一致的原子（`split`/`substr`/`==`/`len`）查秩，永久回归 `plan1134_name_order` 在两面以码点字典序为 oracle 验证。
- **残留局限**：应用侧修法前三个字符相同的名字仍逐位比较（正确，旧 VM 上较慢）；同位两个非 ASCII 字符秩相同、视为相等。其它受检源若需要文本排序仍面临同一缺口。
- **owner**：AutoLang——受检 AGE 面（文本序比较或 char 序比较的 HIR/AV 落点），及 `char_at` 两面语义是否对齐的产品决策。
- **关闭条件**：受检 AGE 面提供与旧 VM 同语义的文本序比较（`>`/`<` on Str，或等价原生），025 的 `str_gt` 可回到原生拼写且 `plan1134_name_order` 继续成立；或规范明文写明该差异为具名边界。

## D-1134-05 — 025 `SortName` 在受检包车道上单次点击耗时约 3–4 s（**CLOSED** 2026-11-27，auto-ui `f69056c8`；2026-11-27 PLAN-1134 work 登记）

- **现象**：真窗 `ace_node_desktop_window --project 025`（单实例、merged），点击排序表头后该事件从派发到结算 **2883 ms**；**无任何请求在途**时单独点击是 **4307 ms**（排它后面的 `Tick` 因此等了 5305 ms）。同一窗口里普通的 `Tick`（含一次 HTTP 快照请求）是 65–250 ms。即慢的是 `SortName` handler 自身，与在途/排队无关。
- **与实现的关系**：不是实例 owner（D-1134-03 修法）引入的——handler 执行期间 owner 持有该实例锁，这一点与改动前 worker 持锁相同；改动前后没有可比的耗时数据，**是否一直如此未核实**。handler 是 `.Sort(col)` → 两次 `storage.set` + `.ApplySort()`（约 387 个进程的排序），三段各自占多少未拆分。可疑点：受检面上排序用的比较（D-1134-04 的 `str_gt`/`name_key` 路径）或 `storage.set`。
- **影响**：与 D-1134-01 的 UI 停顿时段重合（handler 执行期间 `WM_NULL` 探针超时），且 AC-04 采样脚本点的就是排序表头。
- **owner**：AutoUI——025 示例（`examples/ui/025-sys-monitor`）或受检包车道的 AV 执行，取决于拆分结果。
- **关闭条件**：拆分出耗时归属并有数据；单次 `SortName` 在真窗台账里的派发→结算 ≤ 250 ms（与 `Tick` 同量级），或具名写明该示例的排序成本为已知边界。
- **关闭记录（2026-11-27，auto-ui `f69056c8`）**：
  - **归属拆分（真窗 025、merged、`AUTO_CHECKED_LATCH_HOLD_MS=0`）**：handler 成本 ≈ 645 ms（`ApplySort` 的选择排序）+ 121 ms（`Sort(col)` 的两次 `storage.set` + 事件开销）。受检 AGE 面每次迭代很贵（调试构建下约 1.5–2 µs/语句），旧的 O(行数 × 120) 选择排序在 387 行 × 120 轮上就是 ~400k 条语句——慢的是**算法形状**，不是 `storage.set`，也不是字符串回落（把 `str_gt` 回落整个去掉反而更慢，说明瓶颈在语句数）。
  - **修复**：`ApplySort` 改为**自底向上稳定归并**（只对行下标排序，键按列预抽取成基本类型；名称列两个 4 字符序键 `nameKey`/`nameKey2` + 8 字符相同时才回落 `str_gt`），记录只在最后复制选中项。稳定归并 ⇒ 同值取先出现者，输出与旧选择排序逐项一致（`plan1134_apply_sort`：从 `sys_store.at` 抽真实循环，130 行 × 6 列 × 升降序对拍 12/12）。
  - **实测**：真窗 025 单实例点击 `SortName` 的派发→结算 **173/210/213/219/220/224/232 ms**（8 轮中 7 轮 ≤250 ms），同一批次的 `Tick` 60–76 ms；**偶发 267–434 ms 的样本与 `Tick` 请求在途重合**（队列等待，不是 handler 成本）。修复前后：4307 ms → 220 ms 量级。
  - **遗留（具名边界）**：点击与一次在途 `Tick` 撞在同一毫秒时，台账里的 `SortName` 含前面的排队等待（最大 434 ms）；纯 handler 成本按无在途样本读为 **173–232 ms**。旧 VM 同源复核见 D-1134-04/PLAN-1134 §9（名称排序每 Tick ~600k 步、0 预算错误）。

## D-1134-06 — 受检包车道的终态契约比 §5 窄：无 `stale`、同值写入不报 `Conflict`（OPEN，2026-11-27 PLAN-1134 T-05 复审登记）

- **现象**：PLAN-1134 §5 的事件终态表对每个事件列出 `stale` 与 `conflict`。受检包车道（实例 owner，auto-ui `ef852fe4`/`e0b0d279`）的挂起续跑 `WidgetSession::resume_parked_event` 只实现了字段级 `conflict`，且「本事件也写了」用运行时判据（续跑后的值 ≠ 挂起前的值）：
  1. **同值写入**：挂起事件写入的值与挂起前相同时按零变更处理——并发者的值保留，但结算为 `Ok` 而不是 `Conflict`（结果状态与冲突路径一致，终态标注偏松）。包车道的 `WidgetProgram` 不携带源级赋值集，接过去是另一笔改动。
  2. **无 `stale`**：挂起事件读了、没写、且挂起期间被改过的字段不触发重发；组件车道（`ComponentEventSession`）有这项。
- **影响**：同一条 AGE 源在两条车道上的终态语义不一致；调用方不能据包车道台账判断「输入意图是否基于过期读」。
- **owner**：AutoLang ACE `age_package::live_session`（`WidgetProgram` 增源级读集/写集）+ AutoUI owner 循环结算。
- **关闭条件**：包车道续跑按源级写集判定冲突（同值写入报 `Conflict`）、按源级读集判定 `stale` 并零提交重发；两面各有正反例，PLAN-1134 §5 的终态表对包车道成立。

## D-1134-07 — 空闲宿主不会因 HTTP 完成被唤醒（**CLOSED** 2026-11-27，auto-ui `8c45615e`；2026-11-27 PLAN-1134 T-05 复审登记）

- **现象**：PLAN-1134 V-01/§5 写了「空闲宿主被完成唤醒」；实际两车道都是宿主每拍 `step()` 轮询 `poll_http_*` 才发现完成，没有任何唤醒原语（事件、条件变量或消息）。复审 R-扫描指出该项既未实现也未登记；规范增量 SD-03 的「唤醒…的已验范围」措辞与之矛盾。
- **影响**：空闲时仍需按帧率空转轮询；完成到呈现的延迟下限 = 宿主的步进周期。功能正确性不受影响（本计划的各项证据都是在轮询宿主上取得的）。
- **owner**：AutoUI 受检桌面宿主（`ace_node_desktop` 的步进循环）+ 两条车道的完成通知。
- **关闭条件**：在途事件完成时宿主被显式唤醒（空闲宿主无空转轮询仍有呈现），真窗或进程内有「空闲 → 完成 → 呈现」且期间零步进空转的证据；SD-03 据实改写。
- **关闭记录（2026-11-27，auto-ui `8c45615e`）**：
  - **实现**：进程级完成信号（`tokio::sync::Notify` + 计数）。组件车道的 provider job 线程在**任何**结局（成功/失败/拒绝）落地时、包车道 owner 每次向 UI 交结果时都调 `notify_backend_completion()`；iced 侧新增 `BackendWake` 订阅与消息臂，收到即走一拍（结算 + 重绘）。另加 `AUTO_UI_TICK_INTERVAL_MS` 验收 seam（默认 20 ms = 生产值），用来把"唤醒"与"计时器步进"分开。
  - **进程内证据（零步进、零 poll）**：`plan1134_wake` 2 例（包车道在途 → 不 step 也收到唤醒，被唤醒的那一拍把应答落账；空闲无事不被唤醒）+ lib 用例 `p1134_provider_completion_wakes_the_idle_host_without_a_poll`（不 poll 也收到唤醒，随后一次 poll 取到 body `11`）。3 轮重复 2/2 全绿。
  - **真窗证据**：025、`AUTO_UI_TICK_INTERVAL_MS=3000`（步进周期 3 s）时，应答仍在派发后 **~60 ms** 结算、`backend_wakes=5`、`frames_rendered=5`——远快于计时器周期且没有按帧空转（`t04/wake/wake3.json`）。
  - **残留**：包车道 owner 在"仍有挂起事件"时依旧每 5 ms 轮询一次自己的队列（UI 线程侧已由唤醒驱动）；这条属 owner 内部节流，不影响"宿主不再空转轮询"的关闭条件。
  - **复审 F-12（observation）**：唤醒源是**单一进程级** `Notify`；`notify_one` 只叫醒一个等待者，双窗口时另一个会退化为 20 ms 计时器（许可会合并，不会漏完成，只会延迟）。多窗口同时收完成的情形未做专门验证。

## D-1146-01 — 控件输入参数槽的只读拷贝规则没有回归用例（**已关闭 2026-11-27**，2026-11-27 PLAN-1146 阶段复审登记）

- **现象**：auto-lang `resolve.rs` 把 `__age_p_hidden_input_*` 与状态快照槽 `__age_s_*` 同等对待（`is_age_state_slot` / `is_age_readonly_slot`：store 位置与 `let` 绑定位置的读取一律拷贝）。这条规则对所有带控件输入参数的 AGE 包程序生效，但没有用例。
- **为什么没补**：`WidgetProgram::prepare` 的单元入口只把无输入参数的子控件视图列入 MIR 校验入口；尝试「根控件 + 带列表输入的子控件（视图里遍历两次）」的用例，加不加事件绑定，在把规则临时关掉后仍然通过，已删除。
- **owner**：PLAN-1146 后续轮（与 ⑩c 一并处理；届时需要能走到带参数子视图片段 MIR 校验的测试入口）。
- **关闭条件**：一条在关掉输入参数槽规则时会红的永久用例进入 ACE 固定组。
- **边界**：当前唯一的判别证据是 015 的实跑推进（`tag_input` 视图片段的 use-after-move 消失）。
- **关闭记录（2026-11-27，PLAN-1146 阶段二）**：AV 用例 `plan1146_stored_list_reads::p1146_a_view_may_iterate_its_list_input_more_than_once`（auto-lang `339de86a1`）从根初始化函数降低可达闭包后直接 `verify_mir`；关掉输入参数槽规则时该例失败，报 `read of moved slot __age_p_hidden_input_tags (move source)`。同文件另 3 例固定「输入参数存入模型字段后可再读」与「局部列表存入模型字段仍是转移」的边界。

## D-1273-01 — 组件面（回放车道）不承载记录列表的所有权读写，顶层函数不能返回/收列表（OPEN，2026-12-07 PLAN-1273 登记）

- **现象**：单源组件面上，带类型化记录列表字段（`var notes []Note`）的组件走 Auto profile，`for n in .notes`、`.notes[i].pinned = …`、把元素的 `tags` 赋给字段等语句报 `source.view-escape` / `source.move-required` / `source.place-elem-field`；顶层 `fn` 的返回值位置与形参位置不接受 `[]T` / `List<T>`（`List<..> is not part of this source profile`）。同样的源在包面车道合法（015 经 `--project` 装载）。
- **与 PLAN-1273 的关系**：PLAN-1273 原打算为组件面生成后端合同方言，实测被这两条挡住，改为把依赖应用后端的 `--source` 源分流到包面 merged 拓扑——015 因此能装载，但组件面自身的缺口没有补。
- **owner**：AutoLang ACE 组件面（`age_component.rs` / `resolve.rs` 的 Auto profile 所有权检查；`parser.rs` 的函数签名类型文法）。属于两条车道的语义对齐，规模未知，需单独立项。
- **关闭条件**：带记录列表字段与后端调用的 store 在组件面上经永久测试可装载并读写；或规范里明确组件面不支持这类形状。

## D-1273-02 — 启动器对被分流的 `--source` 入口仍记 `single_file` 车道（OPEN，2026-12-07 PLAN-1273 复审登记）

- **现象**：`crates/auto-ui-tools/src/run_vm.rs` 的 `record_ace_entry_trace` 对 `--source` 入口固定记 `single_file`；PLAN-1273 之后，依赖应用后端的源在 `NodeDesktopBridge::load_source` 里被分流到包面车道，追踪元数据与实际车道不符。
- **owner**：auto-ui 启动器。影响面仅追踪元数据，不影响装载与收据。
- **关闭条件**：追踪记录能反映实际车道（或在分流点回填）。

## D-1254-01 — 组件面 `--source` 不承载 store handler 体内的后端 API 调用（**已关闭 2026-12-07**，2026-12-07 PLAN-1254 登记）

- **现象**：015 经 `ace_node_desktop_window.exe --source …/app.at`（不带 `--back-origin`）装载退出 4，`source.age.component-unsupported: handler calls require a declared widget message, same-unit store method, or checked list operation`。首错是 `notes_store.at` 的 `St_SelectNote` 体内第一条语句 `update_note(.draft_id, …).await`——对 `use back.api` 后端函数的语句位调用。master 二进制（SHA `210275e9…`）与含 PLAN-1254 的二进制（SHA `b087c6db…`）同入口同参结果相同。
- **与 PLAN-1146 T-04 的关系**：1146 把这条诊断记为墙③「回放车道不展开同组件 handler 调用」。PLAN-1254 实测表明 015 的同组件自调用（`.SeedVocab()` 等）抵达 store 内联时已是 `store.<Msg>()`，本就能展开；真正拦住 015 的是后端 API 调用这一类。PLAN-1254 只交付了单元源上不带限定自调用的展开，没有解锁 015。
- **owner**：AutoLang ACE 回放车道（`age_component.rs` `hook_stmts_lower` 的调用语句位检查）；需要设计裁定——回放车道如何获得后端提供方（接 `--back-origin`/包面 merged 拓扑，或把这类 handler 判为「需真实后端」而整段缺席）。
- **关闭条件**：015 `--source` 装载退出 0、`errors=[]`，且有带后端调用的 store handler 的永久正反例。
- **关闭记录（2026-12-07，PLAN-1273）**：auto-ui `c69d3f02` + auto-lang `506a5c940c`。015 `--source` 退出 0、`frames_rendered=42`、`errors=[]`、merged 拓扑零 TCP。做法是分流到包面 merged 拓扑，不是让组件面承载后端调用——后者撞上的组件面缺口另记 D-1273-01；分流带来的车道标签不符记 D-1273-02。依赖应用后端的源车道统一改变是本计划的预期行为（022 由失败变装载，013 由内存后端改走真实后端）。判定的永久测试：auto-ui `ace_back_api::tests::plan1273_*` 7 例；auto-lang `plan1273_called_fn_http` 12 例覆盖事件车道一侧的放行与边界。

## D-1146-02 — 1146 阶段一 prep 适配的已知窄缺口（OPEN，2026-11-27 PLAN-1146 阶段复审登记）

- **内容**（均不在 015 路径上触发，影响面小）：
  1. `view fn` 内联：实参表达式按出现次数重复内联，无一次性求值；无逗号换行的对象条目不给保留字键加引号。
  2. 字符串字面量拼整数按「字段名并集」匹配，另一记录的同名字符串字段会被误加 `.to_string()`。
  3. 字符串局部量的克隆规则按全单元收集名字，且不覆盖 `var f str = .field` 的声明即初始化写法。
  4. 后端合同绑定（PATCH / 文本列表请求体）与记录同一性共享只有文本级断言，没有端到端编译用例；`Dyn` 列表在 `set`/`insert` 处的拷贝没有用例。
- **owner**：AutoUI prep / auto-lang ACE 的后续计划；遇到实际语料触发时连同用例一并修。
- **关闭条件**：各项有用例覆盖并修正，或在规范中明确为不支持形状。

## D-985-W1-03 — 已登记的 W1 示例收据在默认入口下多数不可复现（**已关闭 2026-11-29**，2026-11-27 PLAN-1146 普查登记）

- **现象**：用含 PLAN-1146 全部修复的 `ace_node_desktop_window.exe`（auto-ui `10045cc1`，SHA256 `8fdcd712…f0510`）对 35 个示例逐个做装载普查，`--project` 与 `--source`（带 `P105_MEM_BACKEND=1`）两个入口结果相同：
  - **6 例装载并渲染**：001、004、014、024、031-image-viewer、038。
  - **7 例编译与 MIR 校验通过、只差真实后端或准备好的 provider**（exit 5）：015（接真实后端后 exit 0）、017、019、021、022、023、041。
  - **22 例装载失败**（exit 4）：002、003、005、006、007、008、009、010、011、012、013、016、018、020、025、026、027、028、029、030、031-paint、032。逐例首错见 1146 §9 round 8 的普查表。
- **与既有收据的关系**：985 r36 的对账把 32 个示例记为「有归档交付的 AV 收据」，依据是各归档计划的文字，没有在当前代码上重放。各计划登记的入口并不相同（`--source`、`--project`、`--back-origin` 加真实后端、或先准备 provider），所以本次默认入口的普查**不能直接判定收据失效**；但其中 4 例已用改动前的 master 二进制（2026-11-26 13:50 构建）对照，首错逐字相同——012、013、018、022 的 105 收据在 PLAN-1146 之前就已不可复现。其余 18 例是否因入口或准备步骤不同而仍可复现，没有逐一核对。
- **owner**：AutoUI PLAN-131（承接 39 行无收据行）一并处理：按各计划登记的入口与准备步骤逐例重放，能复现的补记当前二进制上的结果，不能复现的由原 owner 计划修复或改口径。
- **关闭条件**：35 个示例在当前 master 二进制上各有一行「按登记入口可复现／已修复／具名移出」的结论，985 §5 的示例对账表据此改准。
- **边界**：这是签发 `UI-W1-AV` 的前置——原矩阵不仅缺 39 行，已登记的行里还有待核实的。
- **核实结果（2026-11-28，AutoUI PLAN-131 T-00，已归档）**：9 例按登记入口可复现（002、005、006、008、009、010、016、028、032）；013 已修复并取得两面收据；10 例不能复现（007、012、018、020、025、026、027、029、030、031-paint），其中 025 由用户裁定具名移出，其余 9 例移交 AutoLang（D-985-W1-05）。**更正本债的现象段**：「`--project` 与 `--source` 两个入口结果相同」不成立，两入口首错多数不同；024、038 在组件面退出 4、包面正常。关闭条件改窄为：10 例不可复现的示例各有「已修复／具名移出」的结论。
- **关闭记录（2026-11-29，PLAN-985 r41）**：10 例各有结论——025 具名移出（用户裁定，2026-11-27）；007、018、026 见 [PLAN-1153](archive/1153-age-w1-source-parsing-and-binding.md)；020、027、029、031-paint 见 [PLAN-1154](archive/1154-age-w1-av-types-and-ownership.md) 与 [PLAN-1159](archive/1159-w1-av-final-regressions-and-receipts.md)；012 见 [PLAN-1158](archive/1158-age-tick-moved-str-view-source.md)/1159；030 见 [PLAN-1155](archive/1155-age-w1-checked-host-operations.md) V-06。逐行落点已沉到 `m2-autoui.md` §14「W1 分母逐行台账」。示例分母 35/35 已收（025 不计），本债关闭；剩余 index 页问题属 D-985-W1-06。

## D-985-W1-04 — `auto service --server av` 不接受后端 `api.at` 的 `pub` 项（OPEN，2026-11-27 PLAN-1146 登记）

- **现象**：对 015 执行 `auto service --server av` 失败：`ace.service/source: av service compile: source.syntax: expected statement, found pub`。
- **影响**：受检 AV 后端服务轨道无法直接承载带 `pub fn` / `pub type` 的后端入口；015 的回放改用应用生成的 Rust 后端。
- **owner**：`auto service` 的 AV 轨道（auto-man / ACE 服务编译）owner。
- **关闭条件**：带 `pub` 项的 `api.at` 能在 `--server av` 下编译启动，并有回归用例。


## D-1135-05 — 受检包车道：widget 处理块里的 `try` 块与循环体内不绑定 store 消息（OPEN，2026-11-28 PLAN-1135 work 登记）

- **现象**：页面的处理块里，`try { … } catch` 块内或 `while` 循环体内出现 `store.X()` 时，装载报 `source.age.component-unsupported: model has no field store. Declare the store in the same package unit.`；同一调用放在处理块顶层或普通 `if` 块里正常。循环条件里读 `.store.x` 正常。
- **影响**：作者按自然写法（请求放在 try 里、重试放在循环里）会被一条与真因无关的报错挡住，只能靠改写绕开。
- **复现**：`plan-artifacts/plan-1135/t01/probes/`（原 g3、lp1）：`use gallery_store: GalleryStore` 的页面，处理块 `try { store.Range(1, 2) } catch { }`。
- **owner**：AutoLang ACE 包面（`age_component` 的导入 store 绑定；`frontdoor.rs` 的「处理块引用了 store 而组件没有 store 字段」判定）。
- **关闭条件**：嵌套块内的 store 消息与顶层同样绑定，正反例各一；或把这条限制写成具名的作者面错误（指明位置与改法）。
- **PLAN-1135 的处置**：029 页面把 store 调用移到块外，过期重试改为第二个处理块（auto-ui `ccf3579a`）。这是改写，不是修复。

## D-1135-06 — 受检包车道：记录类型的端点形参过不了 widget 运行时 MIR 校验（OPEN，2026-11-28 PLAN-1135 work 登记）

- **现象**：`api.at` 里 `pub fn f(req SomeRequest) SomeAnswer` 这类记录形参的端点，生成的客户端能通过 `append_contract`，但装载走到 `verify_mir` 被拒：`mir.dyn.whitelist`，`DYN_PACK src type … is outside the erasable closure`，落在生成的绑定函数上。标量形参（含多个）加上带记录列表的应答可以通过。
- **影响**：受检车道上的端点只能逐个传标量；既有的受检示例恰好都是标量形参，所以此前没有暴露。ace_back_api 里钉「记录形参按形参名投递」的用例只覆盖生成面。
- **复现**：`plan-artifacts/plan-1135/t01/probes/`（原 ap2、ap3）。
- **owner**：AutoUI `ace_back_api` 的客户端生成 + AutoLang AV `mir_verify`（请求体打包指令的类型规则）。
- **关闭条件**：记录形参的端点在受检车道装载并运行（一项正例），或在 `append_contract` 处具名拒绝（不再等到 MIR 校验）。
- **PLAN-1135 的处置**：两个窗口端点改成标量形参（auto-ui `ccf3579a`），原生臂同时接受两种请求体形状。

## D-1135-07 — AGE 面解析失败时报出回落面的诊断，掩盖真因（OPEN，2026-11-28 PLAN-1135 work 登记）

- **现象**：AGE 包面的页面只要有语法错误节点（哪怕只是一处括号、一个未声明的写法），装载最后报的往往是 `source.syntax: expected fn, found widget`。它是 AGE 面失败后依次回落到 Auto / Ct 面时由通用投影给出的诊断，与真因无关。
- **影响**：这条报错无法定位。PLAN-1135 为它做了逐层探针才找到五条互不相同的真因（§4 D-1135-4 ②）；此前登记的「029 `--project` 装载停在 `expected fn, found widget`」和门 C 的报错文本都需要按此重新理解。
- **owner**：AutoLang ACE `cst::frontdoor` / `cst::project`（回落链与首错保留）。
- **关闭条件**：AGE 面失败时报 AGE 面的首条诊断（含位置），不再以回落面诊断代替；给「页面含语法错误节点」一例回归。
- **PLAN-1135 的处置**：无（超出本计划授权面）。

## D-1135-08 — 受检包车道：`Env.track()` 只在 store 处理块里被接受（OPEN，2026-11-28 PLAN-1135 work 登记）

- **现象**：widget 处理块里写 `Env.track()`（任何比较形式），装载报 `model has no field store`（同 D-1135-05 的掩盖性报错）；同一调用写在 store 的处理块里正常（013 即如此）。
- **影响**：页面无法自己判断车道；按车道分支的页面必须把判断放进 store。
- **复现**：`plan-artifacts/plan-1135/t01/probes/`（原 rt5、rt6、rt11）。
- **owner**：AutoLang ACE `age_component`（widget 处理块的环境内建面）。
- **关闭条件**：widget 处理块里 `Env.track()` 可用，正例一；或在作者面具名拒绝并指明改法。
- **PLAN-1135 的处置**：store 的 `Init` 读车道（`windowed`），页面读 store（auto-ui `ccf3579a`）。

## D-1135-09 — 受检包车道：对含 `null` 字段的记录做 `json.stringify` 触发不可捕获的陷阱（OPEN，2026-11-28 PLAN-1135 work 登记）

- **现象**：`.await` 得到的记录里某个 `str`/`int` 字段实际是 JSON `null` 时，`json.stringify(answer)` 触发 `Trap { kind: DynTypeMismatch }`，外层 `try/catch` 收不下，整个处理块中止。按声明类型直接读该记录的非空字段正常。
- **影响**：声明的记录类型没有可选字段，宿主端点一旦按 `null` 表示「缺席」，页面侧就没有安全的读法。
- **复现**：`plan1135_gallery_runtime` 的一次中间版本（用不存在的 id 调 `photo_neighbors`，随后 `json.stringify(around)`）。
- **owner**：AutoLang AV（`json.stringify` 对动态值的类型检查）+ 端点应答契约（是否允许 `null`）。
- **关闭条件**：`null` 字段被序列化为 `null`（与 JSON 语义一致），或作者面具名拒绝；原生照片臂的应答形状有回归用例。
- **PLAN-1135 的处置**：原生臂对「没有前驱/后继」「未知照片」应答 `""` 与 `0`，与生成后端自己的应答体一致（auto-ui `ccf3579a`，`plan1135_photo_window` 钉住）。运行时的序列化行为本身未动。

## D-1135-10 — 受检包车道：无类型标注的列表模型字段在处理块里读不到（OPEN，2026-11-28 PLAN-1135 work 登记）

- **现象**：模型里写 `var fav_records = []`（没有类型标注）时，处理块里任何对该字段的读取（取长度、传给辅助函数、落到局部变量）装载都报 `source.undefined: app::app:N:C: no local named self in scope`。同一字段声明成 `var fav_records List = []` 就正常。标量字段有无标注都正常。
- **影响**：这是旧 VM 上很自然的写法；029 在 master 上有 7 个这样的字段（`photos`/`dirs`/`fav_records`/`gal_records`/`gal_folders`/`view_list`/`view_ids`），是 029 整页在受检车道装不进去的**首要真因**（此前只看得到被掩盖的 `expected fn, found widget`）。
- **复现**：`plan-artifacts/plan-1135/t01/mk_page.py` + 探针页面（`decl: untyped, read len` 一组）。
- **owner**：AutoLang ACE `age_component`（模型字段的隐式 `self` 槽位只对带类型标注的字段生成）。
- **关闭条件**：无类型标注的列表字段与带 `List` 标注的行为一致，正例一（读长度、传参各一）。
- **PLAN-1135 的处置**：029 的 7 个字段补上 `List`（auto-ui `b17f47be`）。这是改源，不是修复。

## D-1135-11 — 029 整页在受检车道过不了 AV 所有权分析的冻结预算（OPEN，2026-11-28 PLAN-1135 work 登记）

- **后继计划（草案，2026-11-28）**：[PLAN-1156](archive/1156-age-029-checked-gallery-dual-lane.md)。实测原 029 handler 的预算路由与所有权分析成本，恢复原页装载。

- **现象**：D-1135-10 的字段补上类型、D-1135-05 的两处改写之后，029 页面的源码阶段通过，装载停在 `verify widget runtime MIR: Resource { kind: VerifyMemory, message: "ownership analysis for `d_p3_appm3_app___age_p_hidden_runtime_handler_0_4` needs ~30315984 b" }`。预算是 `av-core/src/ownership.rs` 里冻结的校验预算（"above the frozen … budget"）。
- **影响**：029 整页（视图里挂着 AssetBrowser / ImageViewer 包控件、处理块之间互相调用并被内联）在受检车道装不进去，与真实 CollectionView 的窗口化行为验证（T-04）直接相关：即使 PLAN-131 交付，整页还要过这一关。
- **复现**：`NodeDesktopBridge::load_app` 直接装载 `examples/ui/029-photo-gallery/src/front/app.at`（auto-ui `b17f47be` 之后的树）。
- **owner**：AutoLang AV（`ownership.rs` 的分析预算）+ ACE（处理块内联后的函数规模）。
- **关闭条件**：029 整页在受检车道装载通过；或预算与「页面规模」的契约被明确写下并给出作者面的具名拒绝（指出是哪个处理块、大了多少）。
- **PLAN-1135 的处置**：无（冻结预算，不在本计划授权面内）。页面逻辑层的验证用拼接真实处理块的最小页面完成。
- **PLAN-1156 处置（2026-11-29，关闭，重定因）**：真因不是分析容量，是预算路由——`verify_analysis_budget()` 以语义标记分档，AGE 包面动态线（`av.shared-collection-args/1`）此前落到 16 MiB 基线档；路由到 AGE 档（256 MiB）后原 handler（约 33.7 MB）通过，两档数值未动，`ownership.rs` 零改动。关闭条件「029 整页在受检车道装载通过」已满足（auto-ui `plan1156_gallery_page` 13 例装载原工程）。范围须知：AGE 包面动态线上所有包 handler 都按 256 MiB 档估算（m2-age §12）。

## D-1135-12 — AGE 包面：记录字面量里的非 ASCII 字符串让整个 widget 块解析失败（OPEN，2026-11-28 PLAN-1135 work 登记）

- **后继计划（草案，2026-11-28）**：[PLAN-1156](archive/1156-age-029-checked-gallery-dual-lane.md)。复现并修复原记录字面量的 Unicode 文案，交原页正负控和双端回归。

- **现象**：`tabs.push({id: "all", label: "全部", children: []})` 这一句让 029 整页装载报被掩盖的 `source.syntax: expected fn, found widget`；把 `label` 换成 ASCII 文本就通过。029 的 `GalApply` 里有 3 处这样的写法（`"全部"`、`"❤ 收藏"`、`"📂 "`）。视图与其它处理块里的中文字符串（状态文案等）没有这个问题，只有出现在 `{ … }` 记录字面量里时有。
- **影响**：与 D-1135-07 叠加后完全无法定位。D-1135-11 的预算问题之所以此前没露面，就是因为这一句先把它挡住了。
- **复现**：`plan-artifacts/plan-1135/t01/bisect_stmt.py … GalApply keep=3`，再做 `push without nested list` / `push with ascii label` 两个变体。
- **owner**：AutoLang ACE `cst`（AGE 面记录字面量里的字符串 token）。
- **关闭条件**：记录字面量里含非 ASCII 字符串的页面装载通过，回归一例。
- **PLAN-1135 的处置**：无。029 的这三处文案是产品内容，不在本计划里改。
- **PLAN-1156 处置（2026-11-29，关闭，改归属）**：记录字面量里的非 ASCII 文本在包面本就通过（`p1156_record_literal_keeps_its_unicode_text`）；真因是 AutoUI 宿主 prep `rewrite_package_list_params` 把 `: []` 当作参数表信号而错位改写（owner 是 AutoUI prep，不是 ACE `cst`）。已修（auto-ui `ace_source_prep.rs`，回归例 `plan1156_list_params_paren_follows_the_widget_name`）。遗留另记 D-1156-04。

## D-1135-08 补记（2026-11-28）

- 处理块里的**注释**文本只要拼出 `Env.track()` 这几个字，同样触发车道检查并报 `model has no field store`——检查按文本扫，不排除注释。029 里一条解释性注释因此让整页装不进去，已改写（auto-ui `b17f47be`）。

## D-1135-13 — 029 旧 VM 车道：「选中 → 查看大图」进不了查看区（OPEN，2026-11-28 PLAN-1135 work 登记）

- **现象**：旧 VM 产品门 `verify_asset_picker.py --backend native` 的 029 段里，「V-04 029 选择身份 → 查看器」失败：点卡片得到选择身份（`corner-marked`）后点「查看大图」，快照里没有「返回网格」；其后的「收藏控制不回退」「目录导航不回退」等 3 条腿因此未跑。同一会话里「029 库面消费 AssetBrowser（真实 scan）」通过。
- **归属**：master 既有。对照运行用的是 master 的 029 页面（只把旧 VM 链接不到的 `json_is_valid` 换成就地判断，否则整段 `not_run`），同样 1 败 / 3 未跑，失败的是同一例。在此之前 029 的旧 VM 腿根本跑不起来（链接失败），所以这条从未暴露。
- **复现**：`plan-artifacts/plan-1135/t01/gate-asset-picker-{fix,base}/`（`report.json`、`session-*.log`）。
- **owner**：AutoUI 029 旧 VM 车道（`GalSel` 的选择身份 → `OpenSelected` → `OpenPhoto` 的旧路径，或查看区的包控件挂载）。
- **关闭条件**：该例与被它挡住的 3 条腿在旧 VM 产品门里通过，或具名改判据。
- **PLAN-1135 的处置**：无（不在本计划范围；本计划只解开了它的链接阻塞）。
- **PLAN-1156 补记（2026-11-29，保持 OPEN）**：受检车道（Iced merged 与 Chromium）上「选卡片 → 查看大图 → 下一张 → 返回」通过；旧 VM 产品门未重跑，关闭条件未动。

## D-985-W1-05 — AutoUI PLAN-131 移交的 AutoLang 缺口（**A–F 已闭 2026-11-29；仅 G 四项小项仍在册**，2026-11-28 PLAN-985 r38 登记）

- **来源**：[AutoUI PLAN-131](../../../auto-ui/docs/plans/archive/131-w1-av-missing-row-receipts.md) 归档时把下列语言侧缺口移交 AutoLang（其 §10 的 T-00 移交台账与 T-17/T-19）。用户裁定（2026-11-27）：按首错分类、每类开一个 AutoLang 实现刀，131 只做最小复现与移交。131 的 `plan-artifacts/plan-131/` 已按合并即删删除，最小复现源随之删除，下表的定位点取自归档文本。
- **A｜组件面的列表与 owned clone**：029（`packages/asset-browser/asset_browser.at:103:31`、`collection_view.at:37:74` 的 `owned clone requires the same owned source and result type`）；030（`examples/ui/030-video-player/src/front/player_store.at`，组件面 `field st_playlist is []`）。012 的列表字段与 013 同因，13 已由 131 T-20 放行（master 的组件切片字段门现收 `[]T`/`[N]T`/`List`），012 未按登记入口复验。
- **B｜源级语法与类型拒绝**：018（`app::fmt` 的 `float` 形参，`source.syntax: expected , or ), found float`）；020（`player_store:22:12` `expected str, found Str`）；026（`source.syntax: expected fn, found widget`）；027（`collection_view:37:74` owned clone）；031-paint（`ownership worklist exceeded its defensive visit bound`，疑与体量相关）。007 的参数化 style 调用只在包面 prep 修掉，组件面 `source.age.style-call` 未动。
- **C｜包面**：012（`--project` 报 `storage calls require the owning host`）。
- **D｜011-calculator**：`button … { style: if … { } else { if .dark_mode { } else { } } }` 的嵌套条件值在 `age-if-else` 的 else 位报 `expected expression, found if`；131 试过 alt 与独立子规则两种写法均未生效。另差包面的私有函数 `prog_util.pdigit_val`（`source.module-private`）。触发条件未缩出单文件复现。
- **E｜画廊 index 与 024 的 `no local named self`**：**r39 更正（[PLAN-1151](archive/1151-age-component-self-field-regression.md)，2026-11-28）**——不是 PLAN-120 批次的回退，131 的二分采信了未测的端点。旧配对（auto-ui `a1d65278` + auto-lang `8fd9a357e`）下宿主只把 2 个单元送进编译器，图表组件未被编译；PLAN-1146 阶段一的包闭包组装（auto-ui `05722173`）把图表组件纳入后暴露既有缺口。真因是没有默认值的 `List` 值参数无类型（[PLAN-1151](archive/1151-age-component-self-field-regression.md) 已修，`self` 类诊断清零）。index 现停在 16 条 `verify.view-escape`：`var v = d[f]`，对 `Dyn` 行按字符串键取值进局部——转入 [PLAN-1152](archive/1152-age-dyn-row-field-reads-in-package-handlers.md)。关闭条件改为：index 在当前二进制上装载退出 0。
- **F｜外部 `toast()` 处理器**：toast/sonner 页只有展示级收据；含非宿主裸调用的处理器体被标 `body_foreign` 并从处理器表丢弃（`age_component.rs`），alertdialog 打开后关不上同因。关闭条件是语言侧把 `toast` 收为宿主操作。
- **G｜小项**：对 `double` 字段取负 `-.c` 报内部错误（Atom 的 `UnaryOp` 枚举没有 `neg_f64`，`0.0d - .c` 可用）；`dedupe_type_blocks` 对所有源生效、同名两条不同记录被静默合一条；`MEM_BACKEND_TRACK_GUARD` 会替换字符串与注释里的同文；`math.round(x: 1.0)` 的具名实参原样透传。
- **owner**：AutoLang。A/B/C 各开一个实现刀；D、E 是否并入或单开待用户定。E 是回退，优先。
- **关闭条件**：A–D、F 各例按登记入口取得装载级以上结果，或由用户具名裁定移出 W1 分母；E 的 index 在当前二进制上装载退出 0（024 的登记入口是包面，已收，不在此项）；G 的四项各有用例或规范边界。
- **分类收口（2026-11-29，PLAN-985 r41）**：
  - **A｜已闭**：029 的 `asset_browser.at:103` 直写法由 1154 的标量克隆门修复（`vt_is_coll_owned`），029 真窗收据见 1159；030 的 `st_playlist is []` 组件面经由 1155/1159 的入口复验（030 以包面 V-06 收据结案）。
  - **B｜已闭**：018（`float` 形参、`x as T`）与 007（包面 prep）见 1153；020（`Str`/`str`）与 027（owned clone）见 1154；026（`expected fn, found widget`）见 1153；031-paint（所有权预算）见 1154。
  - **C｜已闭**：012 的 `storage calls require the owning host` 由 1155 的宿主存储接通，1158/1159 收组件入口。
  - **D｜已闭**：011 的嵌套条件值由 1153 的 `age-if-value` 修复，包面真窗收据在案（用户裁定按包面结案，D-1153-01 记 `--source` 四项差）。
  - **E｜转出**：index 的 `no local named self`／`view-escape` 两段已由 1151/1152 关闭；剩余阻断是另一个形状，单列 **D-985-W1-06**（含最小复现）。
  - **F｜已闭**：toast/sonner 由 1155 的受检通知通道（`__toast` 状态桥＋宿主 `checked_toast_step`）接通，V-01 13 处理器全派发、V-02 连发不去重；alertdialog 的 Cancel/Continue 同批收到。
  - **G｜仍在册（本债唯一余项）**：`-.c`（`double` 取负）内部错、`dedupe_type_blocks` 静默并同名记录、`MEM_BACKEND_TRACK_GUARD` 误改字符串/注释同文、`math.round(x: 1.0)` 具名实参透传——四项均无计划承接，遇到语料时连同用例修，或在规范里写成不支持形状。
- **已知关联红**：auto-ui `plan114_widget_packages::p107_chart_builder_uses_types_of_selected_bound_record_fields` 已由 [PLAN-1149](archive/1149-age-dyn-list-values-and-interpolation.md) 承接（已归档），是否转绿未在本登记时复核。

## D-1135-14 — 受检车道：把布尔模型字段直接传给控件的 `disabled` 参数被校验器以 `owned clone` 拒绝（OPEN，2026-11-28 PLAN-1135 work 登记）

- **现象**：`button (disabled: .disabled, …)`（`.disabled` 是布尔模型字段）在两条受检车道上都报 `verify.type-mismatch: … owned clone requires the same owned source and result type`；写成 `disabled: .disabled == true` 即通过。PLAN-131 台账里 B 类的 `collection_view:37:74 owned clone` 就是它。
- **影响**：这是把布尔字段传给控件参数最自然的写法。PLAN-1135 用一处改写绕过之后，`widget:context` 规则的问题（已修）和 A2Vue 的宿主问题（已修）才露出来——此前三层都叠在这一条报错后面。
- **复现**：最小页面挂 `packages/collection-view`，在 auto-ui `daadad37`（对齐 master 后、改写前）上 `load_app` / `generate_package_front_sfc`。
- **owner**：AutoLang AV（`mir_verify` 对布尔字段读取的 owned clone 判定）。
- **关闭条件**：`disabled: .disabled` 直接写法在两条受检车道装载通过；CollectionView 的两处改写还原（auto-ui `fd47d761`）。
- **PLAN-1135 的处置**：CollectionView 视图模式按钮的两处改为 `.disabled == true`（auto-ui `fd47d761`）。这是绕行，不是修复。
- **PLAN-1154 处置（2026-11-29，部分关闭）**：语言根因已修——resolve 声明位的只读槽克隆门收敛到 `vt_is_coll_owned`，标量（bool 字段与 widget 头形参）不再被误包 `OwnedClone`（auto-lang `9616da91c` 线；最小复现 `plan1154_bool_attr_scalar_read` 4/4，含 `disabled: .locked` 头形参形与 `tabindex: .revision`；029 的 `asset_browser.at:103` 直写法在同修复下越过 `expr.owned_clone` 无案例错）。两种拼写现均装载通过。**遗留关闭动作**：auto-ui `fd47d761` 的两处 `.disabled == true` 绕行还原为 `.disabled`（owner：auto-ui，走 L0 fix 工作树＋一次 027 装载复验）；还原后本债关闭。
- **PLAN-1156 处置（2026-11-29，关闭条件补齐）**：CollectionView 的三处绕行（`disabled: .disabled == true`）已还原为直写 `disabled: .disabled`（auto-ui `ea449a89`；接缝与组件包 10/10、auto-ui-tools 4/4 通过）。语言根因见上条 1154 处置。

## D-1135-15 — A2Vue 受检车道：CollectionView 的键盘导航不生效（OPEN，2026-11-28 PLAN-1135 work 登记）

- **现象**：真实 Chromium 里，聚焦一张卡片后按 End / 方向键：按键到达卡片的监听并派发进组件的 `Keyboard` 处理块（宿主侧已追踪确认），组件随后重绘、焦点落回 body，既不移动焦点也不发出区间请求。同一流程在 Iced 车道上断言通过（End → 请求页尾 `(93,100)`，Home → `(0,7)`）。
- **已排除**：不是宿主丢键（派发追踪可见 `onkeydown.end.self.prevent` 命中）；不是组件入口条件（条目数 100、状态 ready、未禁用、配置无错、条目标识在组件内比对通过）；不是聚焦后重绘的时序（聚焦后等 150 ms 再按，结果相同）。
- **影响**：A2Vue 车道上键盘无法在网格里导航，也无法越窗。鼠标滚动与窗口缩放不受影响（已验）。
- **复现**：`plan1135_collection_chrome` 浏览器档的 `end` 步（报告为已报告项）；`plan-artifacts/plan-1135/t01/cvchrome-run/`。
- **owner**：待定。候选：A2Vue 宿主把事件实参交给处理块时的字符串形态（`cv_bound_index` 要把事件带来的标识与重新生成的标识做文本比对）、`.Move` 内 `Env.track() == "vm" || "vue"` 分支里的 `storage.get(...)`（A2Vue 车道的 track 也是 `vue`）。两者都未证实。
- **关闭条件**：A2Vue 浏览器档的 `end` 步改为门槛并通过：End 请求页尾、装载后焦点落在最后一项、视口跟到那里；方向键在已载入范围内移动焦点。
- **PLAN-1135 的处置**：无（超出本计划范围：该组件此前从未在 A2Vue 车道上运行过）。
- **PLAN-1156 补记（2026-11-29，保持 OPEN）**：原 029 页在 Chromium 上 End 仍是「按键到达组件但未动作」（`test_p1156_gallery_chrome.mjs` 的 `end` 报告步，不作门槛），与 1135 一致。

### D-1135-16 · 受检包车道的续跑没有读依赖失效（`stale`），旧应答会落在未冲突字段上

- **登记**：2026-11-28，PLAN-1135（T-05 轮 3）。
- **事实**：`WidgetSession::resume_parked_event`（auto-lang `experimental/ace/crates/av/src/age_package/live_session.rs:1051`）
  只做字段级冲突结算，源码注释具名「不区分读依赖被改的 `stale`」；`ComponentEventSession::take_stale`
  只覆盖会话路径。实测：换查询后放行旧应答，`want_seq` 停留新值、`need` 被旧应答改回 false、窗口是旧的。
- **1135 的处理**：页面把答案的裁决放进独立事件（`WinTake` 只看当前状态），旧应答零发布并按新查询重取；
  正确性不依赖车道。代价是每个窗口请求多一个 20 ms 事件与两个投递字段。
- **归属/关闭条件**：AutoLang ACE（包 owner 路径）。关闭条件：`resume_parked_event` 与会话路径一样快照
  源码级读集并在续跑前比对，新意图（页面字段）变化即零提交并结算 `Stale`；届时 1135 的投递层可以回收为
  直接裁决。参考以 `plan1134::stale` 的会话侧用例为判据。

### D-1135-17 · 有在途 http 时定时器照常派发，守卫的“未答复”计数包含在途时间

- **登记**：2026-11-28，PLAN-1135（T-05 轮 3）。
- **事实**：`ace_package_bridge::dispatch_due_timer` 的 `http_work` 判定不覆盖页面请求线程——请求在途时
  定时器仍派发（实测：扣住的请求期间 16 个 `WinCheck`）；页面因此无法区分「等待中」与「没答复」。
- **1135 的处理**：给尽窗口取 45 tick（1.8 s），比 10,000 项冷读（819 ms）宽；迟到的应答仍会被裁决层
  采纳，所以给尽只会短暂显示 `error`，不会丢数据。给尽时间与慢应答的边界写在 §4。
- **关闭条件**：若要把「在途」从计时里排除，需要宿主或车道给出可读的在途标记（页面无时钟，也没有该状态）。

### D-1135-18 · master 基线红：plan117_viewer_backend × 2、plan124_routes × 1

- **登记**：2026-11-28，PLAN-1135（T-05 轮 3）。
- **事实**：在主检出 `D:/autostack/auto-ui`（master）+ master auto-lang 上，这三例同样红：
  `declared_viewer_api_binds_typed_calls_to_the_private_transport`、
  `original_viewer_emits_the_checked_thumbnail_and_backend_handlers`（装载 `examples/ui/031-image-viewer/src/front/app.at`，
  `no builtin method len/clone on receiver type future`）与
  `routed_blog_contract_uses_the_checked_app_backend`。与本计划无关，未在 1135 内处理。
- **归属/关闭条件**：AutoUI / AutoLang AGE 前端类型推断属主；关闭条件：master 上三例转绿。

## D-1152-01 — widgets-gallery flow-diagram 页：widget「读了再回落」的写法撞上缺键即陷阱的合同（CLOSED 2026-11-29，PLAN-1159 修复）

- **现象**：flow-diagram 页在受检包车道**编译已通过**（1151 修复属性类型后），装载停在运行期具名陷阱 `Trap { ObjectMissing }`（`d_p8_officialm12_flow_diagram___age_p_hidden_widget_view_1_0`，span 7623–7631；`ace_node_desktop_window --source` 退出 5）。组件 `flow_diagram.at:455` 的 `var lbl = nd["label"]` 先读后回落（`lbl = nd["id"]`），而页面数据 `pages/flow-diagram.at:19` 的 `{ id: "run", … }` 节点没有 `label` 键——PLAN-964 动态键读取合同是缺键即陷阱，回落分支永远到不了。
- **影响**：仅 flow-diagram 一页（画廊 index 与 area/bar/line/donut 四图表页已全绿，见 PLAN-1152 §9 V-07 收据）。陷阱本身是具名边界按设计工作，不是基础设施故障。
- **owner**：auto-os（widgets-gallery 源）或 AutoLang 合同——两者取其一：给 "run" 节点数据补 `label` 键（最小改动），或 widget 改用 `json.has-key` 前置判定后再读。PLAN-1152 的原源零改动纪律下不动 auto-os。
- **关闭条件**：flow-diagram 页 `--source` 装载退出 0、`errors=[]`、`frames_rendered≥1`。
- **复现材料**：`plan-artifacts/plan-1152/window/flow-diagram.log`（merge 收尾后整目录删除；重跑用 `ace_node_desktop_window --source <auto-os>/widgets-gallery/src/front/pages/flow-diagram.at --evidence <json> --instances 1 --hold-ms 2000 --min-frames 1`，`P105_MEM_BACKEND=1`）。
- **关闭记录（2026-11-29，[PLAN-1159](archive/1159-w1-av-final-regressions-and-receipts.md) T-03）**：上面的归因有误——页面 `run` 节点**一直有** `label`（auto-os 该页自 2026-10-01 `73d02b5` 起未改）。实测首个缺键读在**边循环**（`e["line"]`/`e["head"]`/`e["tail"]`，先于节点循环执行；span 7623–7631 为 8 字节的 `["line"]` 形态），补该三列后陷阱前移（7623→7726→26137），依次暴露节点 `shape` 与边 `label`。组件内 `json.has_key(nd, …)` 的容错读法在本车道不可用（整元素作值撞 `verify.view-escape`），因此按组件文档补齐作者数据：`run.shape "rect"`、五条边的 `label/line/head/tail`。补齐后又撞第二墙——同页两个 `FlowDiagram` 实例被 `ace.desktop.widget-state-sites` 拒绝（组件带 hover 状态，见新债 **D-1159-02**）；页面按组件头注的「单卡目检口径」只挂一个实例。修复提交 auto-os `6881fb4`（组件注释同时改正「缺字段 = Int 0」的旧说法）。复验：退出 0、`errors=[]`、42 帧；视图 1 svg / 5 rect / 5 path（如 `M 144 100 L 192 100`）/ 标签 `开始/就绪?/执行任务/重试/结束/yes/no`；负控=原页同一命令仍退出 5 `ObjectMissing`。相邻四图表页仍绿（30/33/33/33 帧）。

## D-1154-01 — 029 最终入口：VM store 模块惯用法在无 prep 的 `--source` 道不被绑定（OPEN，2026-11-29 PLAN-1154 移交）

- **现象**：029 `--source`（因 `use back.api` 跳过包面 prep）在 `try` 门与 owned clone 修复（PLAN-1154）后，推进至 `source.age.component-unsupported: model has no field store`（frontdoor 1457 门，PLAN-117 时代既有）：`use gallery_store: GalleryStore`＋`store.Init()` 调用的绑定需要 prep 的 store 别名改写或包绑定器的跨单元 store 导入解析；`--project` 道另停在面路由门 `expected fn, found widget`（1135 已登记）。
- **owner**：AutoLang store 绑定车道（或 auto-ui prep 对 back.api 源补 store 别名改写）。
- **关闭条件**：029 原入口（任一道）装载退出 0、首帧渲染，`store.*` 调用与 `.store.*` 字段读均生效。
- **处置记录**：PLAN-1154 已交付其范围内的两处修复（try CST 臂、标量克隆门，永久回归锁定）；本债承接 029 的最终入口复验。

## D-1154-02 — 020 宿主媒体流：seek 落点后时间推进停滞、FLAC 换曲元数据延迟（CLOSED 2026-11-29，PLAN-1159 复验不复现）

- **现象**：当前 master 真窗（auto-lang `9616da91c` 线 × auto-ui `38a40b7a`）播放/切曲/seek 落点均正确（`SeekFraction 0.5 → 161.61089` 精确），但 seek 后 mpv `OnTime` 在落点与 0 间交替、时间不再推进；`Next` 到 FLAC 后 9s 观察窗内新曲元数据未到达。属宿主媒体流道（back proxy range/元数据请求）行为，与 PLAN-1154 的装载修复无关（该修复为源拼写归一）。
- **owner**：AutoUI 媒体宿主（`back_proxy` 媒体流 / mpv uplink 车道）。
- **关闭条件**：seek 后 `OnTime` 连续推进至曲末；换曲后新曲 `OnDuration` 在 10s 内到达。复现：`ace_node_desktop_window --project <020>/src/front/app.at --media-root E:/Music --app-id checked-desktop --script "300:send:0:SeekFraction:0.5,1200:close"`。
- **关闭记录（2026-11-29，[PLAN-1159](archive/1159-w1-av-final-regressions-and-receipts.md) T-05）**：当前 master 配对（auto-lang `e4fd7fc61` × auto-ui `96e82404`，真窗二进制 SHA256 `11ae9432…`，libmpv `D:/autostack/tools/mpv/libmpv-2.dll`，393 首 `E:/Music`）两项现象**均不复现**：
  - seek：`SeekFraction 0.5` → `st_seek_target 161.61089`（= `323.22177×0.5`，标签 `02:41 / 05:23`、50%），其后 10 个 `OnTime` 样本 `161.61089 → 161.87099 → 162.13098 → 162.391 → 162.65097 → 162.91098 → 163.18098 → 163.44096 → 163.70093 → 163.96097` 严格递增（约 0.26 s/步），无「落点与 0 交替」。
  - FLAC 切曲：`Next` 到「世界が終るまでは…」（flac）后 `OnDuration 316.93332` 紧随到达（与 116 原收据同值），时间 0→2.46 推进。
  - 附带：暂停/恢复 `OnPlayState(false/true)`，暂停期间时间冻结在 0.2500837；三支均 `errors=[]`、关闭 `closed=true`、late 0（切曲支 close 后 stale 1 为迟到宿主事件被正常拒收）。
  - **时序边界**：seek 若在 `OnDuration` 之前发出（首跑 frame 50），页面按时长 0 计算落点 0 且不报错——不是缺陷，但复现脚本必须让元数据先到。

## D-1154-03 — master 既有红：ace-core 两个 lib 测试（疑似 1150 批次 binder 回归）（OPEN，2026-11-29 PLAN-1154 组跑归因登记）

- **现象**：`age_package_legacy_list_default_types_match_their_elements` 与 `packages_reject_private_access_const_assign_store_export_and_templates` 在 master `e0a3c1aa3` 复现红（非 PLAN-1154 引入；1154 的 ace-source 组跑 1168/1170 即含此 2 红）。
- **owner**：PLAN-1150 批次 binder 改动（auto-lang）。
- **关闭条件**：两个测试在 master 转绿且 ace-source 组跑全绿。

## D-1154-04 — 030 `--project`：`dialog_open` 未知符号（OPEN，2026-11-29 PLAN-1154 V-05 登记）

- **现象**：030 原 `--project` 入口停在 `source.module-symbol: unknown function dialog_open`（116 R-23 族 VM 内建的车道覆盖缺口）；`--source` 组件面的 `st_playlist is []` 列表字段门为 D-985-W1-05 既有登记（归 1155/131 车道）。均与 PLAN-1154 三切片不同因。
- **owner**：AutoLang VM 内建车道（`dialog_open`/`file_basename` 族，继 116 R-23）。
- **关闭条件**：030 `--project` 装载推进过 `dialog_open` 绑定（具名拒或内建实现均可，但必须具名）。

## D-1154-05 — 012：`d___age_ev_on_Tick` ownership 工作区 ~28MB 超冻结 16MiB（CLOSED 2026-11-29，PLAN-1155 T-05 修复）

- **现象**：012 `--source` 被 `VerifyMemory: ownership analysis needs ~28077120 bytes, above the frozen 16777216 budget` 具名拒——冻结预算按设计工作的正常资源拒绝（资源反控证据，PLAN-1154 未触碰该口径）。PLAN-114 的 027 同款记录曾以分解视图收敛。
- **owner**：AGE 事件程序的规模收敛（012 应用侧或 lowering 槽位压缩车道，非 1154 范围）。
- **关闭条件**：012 `--source` 装载退出 0 或预算裁定改判（须用户裁定）。
- **关闭记录（2026-11-29，PLAN-1155 T-05）**：W110 预算裁定本就规定 AGE 组件面（携带 `ac.age.elem-view.v1`）走 64MB 档，且点名「012 Tick 形」为该档靶标；缺口的只是组件**事件文档**的 Auto/owned 腿没挂元素视图标记（collections 变体 `lower_checked_collections_age_component` 已挂）。PLAN-1155 在 `component_event_sessions.rs::lower_and_admit` 补挂该标记（auto-lang lang-1155 树），预算拒消失。复跑 012 `--source` 的下一首错改为 `mir.use-after-move`（见 D-1155-01，归 PLAN-1153 在途形状）。

## D-1155-01 — 012 `--source`：`d___age_ev_on_Tick` `mir.use-after-move`（slot#108 view source）（CLOSED 2026-11-29，PLAN-1158 修复）

- **现象**：012 `--source`（`P105_MEM_BACKEND=1`，组件登记入口）在 D-1154-05 关闭后停在 `event program compile failed: admit d___age_ev_on_Tick: Verify(Invalid { code: "mir.use-after-move", message: "read of moved slot slot#108 (view source)" })`（full/states-only 同错）。Tick 巨型 handler 内某视图源的槽在 move 后被再读。四行最小形状（`var shh = f"${.t_set_h}"` → 条件前缀 → 字段赋值 → 拼接复用）**不**复现，需 012 全量 Tick 上下文。
- **owner**：PLAN-1153（在途；其计划 253/291 行已登记同族「move 语句后余下读」`retarget_moved_list_locals` 形状与正/负控，今日第五轮正在 handler 绑定区施工）。1155 按 T-05 路由规则移交，不在本计划扩语言所有权车道。
- **改派（2026-11-29，PLAN-1153 归档时复核）**：上面的 owner 指派由 1155 按「同族形状」路由规则作出；**PLAN-1153 的范围是 011/018/026/007，不含 012**，它的 `retarget_moved_list_locals` 是 AutoUI 包面 prep 里"整行移动的列表局部"这一种形状，与这里的"视图源槽在 Tick 巨型 handler 内被 move 后再读"不是同一条路径。1153 的最终二进制（auto-lang `a368de41a` + auto-ui `d4c7a7af`）按上面的复现命令实跑：**仍退出 4、同一报错**（`slot#108 (view source)`）。owner 因此改为**待定**，需要新计划或并入在途计划；关闭条件不变。
- **关闭条件**：012 `--source` 装载退出 0，闹钟页 `ADnH` 两次字段 `a_h 7→6→5` 真窗读回。复现：`ace_node_desktop_window --source <012-clock>/src/front/app.at --instances 1 --hold-ms 8000 --min-frames 2`（auto-lang ≥ lang-1155 事件文档标记修复后；证据 `D:/autostack/plan-artifacts/plan-1155/t05/`）。
- **关闭记录（2026-11-29，[PLAN-1158](archive/1158-age-tick-moved-str-view-source.md)）**：真因不在 012 语料、也不在 MIR 所有权规则，而在 AutoUI prep 注入的文本谓词 helper：`STR_CONTAINS_HELPER` 以 owned `Str` 声明 `hay`/`needle` 形参，`.fired.contains(cur)` 的调用把 Tick 处理器里的 `cur` 移进 helper，同一 handler 余下的 `.banner = "⏰ 闹钟 " + cur` 再取 `cur` 的视图即 use-after-move（诊断精确指向 view source）。helper 只读 `len`/`slice`/`==`，形参改为借用视图 `str`（与 `__p117_str_split_*` 同纪律，auto-ui `96e82404`）。复验：auto-ui 原例与 `D:/autostack/auto-clock` 原工程两个 `--source` 入口均退出 0、`errors=[]`、43 帧，两次 `ADnH` 后 `dispatch_log` 读回 `a_h 7→6→5`；确定性回归 `plan1158_012_contains_view_args` 2/2（形参借用 + prep 后准入）。auto-lang 零改动，所有权规则未放宽。

## D-1159-02 — 受检桌面车道拒绝同一页的第二个有状态组件实例（OPEN，2026-11-29 PLAN-1159 T-03 实测登记）

- **现象**：`widgets-gallery` 的 flow-diagram 页原本并列两个 `FlowDiagram`（`direction: "lr"` 与默认 td）。补齐记录列后装载停在 `ace.desktop.widget-state-sites: repeated stateful component `FlowDiagram``（退出 4）。规则在 `auto-ui-runtime/src/ui/ace_package_bridge/frame.rs`：组件有 handler 且有字段（或 handler 数与 forward 数不等）时视为有状态，`active_widgets` 以**组件索引**去重，第二个站点即拒；无状态组件可重复（area/bar/line/donut 四页多卡仍绿）。
- **成因**：包面编译把组件实例数固定为 1（`compile_age_package_with_scenario` 的 `instances: 1`），一个组件的状态函数只有一份；宿主无法按站点分配实例。页面的 `preview-card id` 不参与状态键。
- **影响**：任何「同页重复有状态组件」的画廊页/应用页在受检桌面车道不可装载。flow-diagram 页本轮按单实例交付（V-02 绿）；组件头注原本就写「双端观感以单卡目检口径为准」。
- **owner**：AutoUI 受检桌面车道（`widget-state-sites` 的站点键）+ AutoLang 包面实例数（按站点生成 `widget_view_{node}_{instance}`）。
- **关闭条件**：同一页的两个有状态组件实例按站点各自持有状态并挂载（hover 互不串扰）；flow-diagram 页恢复双卡后 `--source` 仍退出 0、`errors=[]`、`frames_rendered≥1`。复现：`P105_MEM_BACKEND=1 ace_node_desktop_window --source <auto-os>/widgets-gallery/src/front/pages/flow-diagram.at --instances 1 --hold-ms 2000 --min-frames 1`（把页面第二个 `preview-card` 恢复即可）。

## D-1156-01 — 029 收藏夹视图在大目录下切换失败；受检桌面子车道上后端 HTTP 失败不进 `catch`（OPEN，2026-11-29 PLAN-1156 review 登记）

- **现象**：10,000 项目录里把分类切到「收藏」：处理器在整目录 scan 处中断（1 个失败事件），页面留在「全部」；1,000 项正常。实测见 PLAN-1156 归档件 T-05 的收藏夹探针（`r2-scale-10000-*.log`）。
- **成因**：收藏夹是整目录的客户端列表（D-1135-1），不走窗口；10,000 项的整份条目超出受检前端的 JSON 值节点上限（65,536），`Http.get_json` 报的是语言层 `Error`，在受检桌面子车道上不进页面的 `catch`，处理器就地中断。同一机制下，窗口／邻居／缩略图读取若被服务拒绝也会中断处理器（PLAN-1156 R13 只让页面不发出会被拒的目录读）。
- **影响**：大相册的收藏夹在受检车道不可用；其它后端拒绝表现为「页面无响应且无提示」。
- **owner**：AutoUI 029 页面 + AutoLang AV（HTTP 失败的可捕获性合同）。
- **关闭条件**：10,000 项目录里收藏夹可用；后端 HTTP 失败在受检车道有可捕获或可看门狗的具名路径，页面进入诚实的错误态。

## D-1156-02 — 官方 CollectionView 的行缓存对「原地修改列表元素」是否重建未验（OPEN，2026-11-29 PLAN-1156 review 登记）

- **现象**：`rows` 从每帧重算的 computed 改为 watch 写入的模型缓存，watch 以语言自身的 `==` 逐字段比较（auto-ui `c6b37020`，PLAN-1156 R6）。对条目的原地修改（如 `.items[i].label = x`）是否触发该 watch 没有验证。
- **影响**：若有调用方原地改条目，网格可能不刷新；029 与 1135 的页面都是换整个列表，未受影响。
- **owner**：AutoUI 官方组件（`packages/collection-view`）。
- **关闭条件**：补一例原地修改元素后帧更新的正控（或证明该写法在包面不可达并记入规范）。

## D-1156-03 — master 存量红：`ace-source` 2 例、`ace-av` 15 例（OPEN，2026-11-29 PLAN-1156 review 登记）

- **现象**：`cargo t ace-source` 在 master `7a5eb7b7e` 上有 2 例红：`packages_reject_private_access_const_assign_store_export_and_templates`（`source.module-missing` ≠ `source.module-path`）、`age_package_legacy_list_default_types_match_their_elements`（`packages.rs:872`）。`cargo t ace-av` 有 15 例红，全在 `c_provider_1125`（8）与 `py_lane_probe_1094`（7）：外部 provider 准备件缺席（`closure missing at …parity1093_c.descriptor.json (run the av-providers prepare lane)`）。另有 auto-ui master `d4c7a7af` 的单元测试 `ui::ace_source_prep::tests::p112_normalizes_the_real_025_store_model` 红（配 auto-lang master `4db8e34ee` 在主检出复现；与 PLAN-1156 的 prep 改动无关，撤掉该改动同样红）。
- **归属**：非 PLAN-1156 引入（主检出上同断言同值复现）。两组固定组当前不能整体判绿。
- **owner**：AutoLang ACE 源码门（前 2 例）；AV provider 准备车道（后 15 例）。
- **关闭条件**：两组固定组与上述 auto-ui 单元测试在 master 上全绿，或各例具名改判据／归入专用环境。
- **2026-11-29 PLAN-1100 merge 追记**：新建 worktree `lang-1100` 上 `cargo t ace-av` 复测为 20 例 `foreign.prepared`（`c_provider_1125`×8、`import_fixture_1148`×5、`py_lane_probe_1094`×7；逐族取样均为 `parity1093_c.descriptor.json`/`py.descriptor.json` 缺失）——比本条所记多出 `import_fixture_1148`×5，同因（`--prepare-only` 不含 foreign provider 准备车道；归入本条 owner）。

## D-1156-04 — 包面 widget 块里属性值位置的语法错误不指出出错位置（OPEN，2026-11-29 PLAN-1156 review 登记）

- **现象**：widget 块内记录字面量的残缺列表（`children: [)`）报 `source.syntax: expected fn, found widget`，跨度 1..7（整个 widget），不是出错的那一行。此前 D-1135-12 的「非 ASCII」记述就是被这层掩盖后误判的。顶层普通函数里的语法错误（如残缺的 `try`）位置正确。
- **影响**：包面 widget 块里的语法错误无法定位，作者只能二分。
- **owner**：AutoLang ACE 源码前端（包面 widget 块的解析恢复／错误定位）。
- **关闭条件**：该例报出出错行与跨度；`plan1156_age_029_checked_page` 的现状断言随之改为位置断言。

## D-1157-01 — `ace-av` 的 `bstr_1064` 模块有两条墙钟断言在机器负载下会红（OPEN，2026-11-29 PLAN-1157 merge 登记）

- **现象**：`bstr_1064_t01_longest_chain_probe`（基面红、分支绿，PLAN-1157 的三轮组跑都是）与 `bstr_1064_v01_large_64k_a2r`（断言「A2R 64KB 测试不超过 10s」：隔离 8/8 过 1.9～2.5s，16 路并发 16/16 过 7.7～9.1s，48 路并发 0/48 过 15～41s）。都不在 PLAN-1157 的 diff 里。
- **owner**：`bstr_1064` 车道的属主（auto-lang）。
- **关闭条件**：两条断言不再依赖墙钟（或阈值按负载校准），`ace-av` 组跑在并发下稳定。

## D-1157-02 — 状态携带：`Dyn` 元素容器里的 `i64` 作为 JSON 数字携带，读回时超出 32 位静默变成双精度（OPEN，2026-11-29 PLAN-1157 merge 登记）

- **现象**：`[1, 5000000000i64]`、`{"n": 7i64}` 的静态类型里没有叶子，调用处的门查不到；保存成 `[1,5000000000]`，读回后 `rows[1] + 0` 得 `run/av.trap/DynTypeMismatch`，变宽本身没有诊断。`u64` 在保存处被拒（`cannot serialize u64`）。规范按实测写明、用例钉住现状（PLAN-1157 第三轮 R-21）。
- **owner**：`json.value/1` 序列化器的属主（保存处的 `I64` 臂，`experimental/ace/crates/av-core/src/json_value.rs`），或状态携带的后续计划（给 64 位整数加类型化读取）。
- **关闭条件**：`i64` 在保存处被具名拒绝，或有等价的类型化读取使其往返不失真；钉住现状的用例随之改写。

## D-1157-03 — 嵌套列表字面量在公开桥缺省 16 MiB 前端栈上 194 层起让进程栈溢出中止（OPEN，2026-11-29 PLAN-1157 merge 登记）

- **现象**：经 `run_shell_script` 保存一个 194 层嵌套的列表字面量，进程以「thread '<unknown>' has overflowed its stack」中止，宿主无法捕捉；2 MiB 上 22 层起、8 MiB 上 96 层起；32 MiB 上 255 层仍能保存。PLAN-1150 登记的前端递归性质，PLAN-1157 只在规范里写明（第五轮 R-34、第六轮 R-38）。
- **owner**：ACE 前端（源级解析与解析器的递归深度）。
- **关闭条件**：超深的嵌套字面量得到具名诊断或 `Resource` 结局而不是进程中止，边界与栈大小的关系有文档。
## D-1156-05 — 受检 Iced 车道：一次查询的首窗到达后，网格间歇地不请求可见区间（OPEN，2026-11-29 PLAN-1156 landing 登记）

- **现象**：029 原页在进程内 Iced 驾驭上搜索（`p1156_the_original_gallery_filters_by_search_text`）：输入、点击、查询、窗口读取各事件都 Ok，答案被采纳（`st_status = ready`、搜索词正确、总数 10），但之后网格不发出可见区间的请求，页面停在查询时预取的首窗（7 项），只剩 Tick；再投同一个视口也不触发（组件按值去重已请求过的区间），要滚动到别的位置才可能恢复。整页套件整跑里该例间歇红（约 9 次整跑红 3 次，机器繁忙时更多）；单例隔离重放多数为绿。
- **已排除**：不是输入丢失（输入事件 Ok，帧上可见搜索词）；不是页面的 1.8 s 放弃阈值（状态是 ready 不是 error）。
- **未证实的推断**：查询变更时网格还有一个未被应答的区间请求在途（页面换代次后丢弃了旧请求），组件等它超时才肯发新请求；与 D-1135-17（续跑与在途请求）同族。未定因。
- **影响**：进程内 Iced 车道上，搜索／换查询后可能只显示首窗，直到用户滚动。Chromium 车道上同一流程未观察到（宿主在页面变化后会重投视口）。
- **owner**：AutoUI 官方组件（`packages/collection-view` 的区间请求在途判定）与 029 页面的查询换代次路径。
- **关闭条件**：该例在受检 Iced 车道连跑 20 次全绿（含机器繁忙时），或定因后给出修复与正反控。

## D-1162-01 — 画廊包面路由：组件包内的 `use components.<mod>` 解析不到（OPEN，2026-11-29 PLAN-1162 登记）

- **现象**：`ace_node_desktop_window --project auto-os/widgets-gallery/src/front/app.at`（路由 `/`）在 index 的解析问题修掉后（PLAN-1162），路由编译推进到 `source.module-missing: module \`official::filetree\`: unknown module components.tree_util @Span { start: 913, end: 921 }`。`components/filetree.at` 写的是 `use components.tree_util: TreeNode, flatten_tree, toggle_id`（同包兄弟单元）。
- **不是本计划引入**：用 **master** 二进制（auto-lang `05fab350d` × auto-ui `96e82404`）把 index 的两处文本叶改写成既有的 `text "<label>" (attrs)` 拼写后重跑 `--project`，同一错误逐字复现（证据 `plan-artifacts/plan-1162/check-master-project.json`）。修好 index 只是让这条更早的错误不再是首错。
- **影响**：画廊的**包面路由**整页起不来（壳件可显示，`routes.page.error` 非空、`routes.page.frames` 为 0）；组件面 `--source` 的逐页收据不受影响（W1 登记的入口就是 `--source`）。`--project` 想作为 gallery 的整包验收入口之前，得先闭这条。
- **owner**：AutoUI prep 的包面单元装配（`ace_source_prep` 的 package source 组装）或 AutoLang 包面模块解析——取决于 `components.` 前缀在哪一层被去掉（`--source` 路径下同包兄弟可用）。
- **关闭条件**：`--project …/front/app.at` 的 `routes.page.error` 为空、`routes.page.frames` 非空，且 index/图表页文本可读回；或把该前缀解析写成具名的作者面规则。

## D-1097-01 — `str` 类型的 model 字段没有原生状态载体（**载体部分已关闭 2026-11-30**，PLAN-1165 交付；2026-11-29 PLAN-1097 T-01 逐页探测登记）

- **现象（r13）**：107 个输入中 73 个在 AC 模块构建期首错为 `acmod.state.unsupported-carrier`（`str` 字段）。
- **处置**：PLAN-1165（Design 65 B-1～B-5）交付 `ac.state/1` 状态根车道——`str` cell（owned 对）与
  record `User` 形 cell 均可持久化/读写/释放，宿主根模式读回；auto-lang `7b2928130`、auto-ui `e35e5eaf`，
  规范 `docs/specs/auto-ac/native-instance-state.md`。
- **重基线（2026-11-30）**：两源根 208 个 `.at` 经 `acmod::build_root` 构建 **81 成功**；其中 40 个
  页面入口文件（`app.at`/`index.at`）**13 成功**、27 失败（`use` 15／slot 5／structure 3／lowering 2／
  其它 2）；`unsupported-carrier` 首错**归零**。
- **剩余归属**：`use` 归 D-1097-03；slot/structure/lowering 由 PLAN-1097 T-03 逐页回填。
- **关闭条件**：剩余首错各自转绿或按页具名延后。

## D-1097-02 — `native/src/workload.rs:128` 的 deny 级 clippy `eq_op` 挡住 `ace-native` 整包 lint（OPEN，2026-11-29 PLAN-1097 复审发现，基面既有）

- **现象**：`cargo clippy -p ace-native --no-deps --lib --bin ac-native --test <target>` 退出 101：`crates/native/src/workload.rs:128` 的 `acc += d - d;` 触发默认 deny 的 `clippy::eq_op`，lib 都过不了，bin 与测试目标从未被 lint。加 `-A clippy::eq_op` 后退出 0。
- **归因**：既有代码，PLAN-1097 未触及 `workload.rs`。另：同一次运行里 `ace-core`/`ace-av`/`ace-native` 的 lib 各有 20/11/75 条 warning，均在未改动文件。
- **影响**："零未处理编译警告／干净 lint"的健康检查在 `ace-native` 上无法按常规命令执行，只能靠过滤；AGENTS §3 的 Health Check 对该包名存实亡。
- **owner**：`ace-native` 包健康（`workload.rs` 的归属计划）。
- **关闭条件**：`cargo clippy -p ace-native --no-deps --all-targets` 不带任何 `-A` 退出 0，或该 lint 被具名豁免并写明理由。

## D-1097-03 — 组件道不受理 `use`（包导入），W1 全量 15/107 页在 AC 模块构建期被拒（**已关闭 2026-11-30**，PLAN-1166 交付）

- **现象**：15 页的首个失败点是 `text source.unsupported: `use` is not part of this source profile`（如 `ui/011-calculator`）。
- **归因**：可加载模块走 `compile_component_event_program` 的组件道能力集（`ac.runtime.text.v1` + `json.value/1`），不受理 `use`；AV 侧这类源由包车道（`ace_package_lane`）先做源准备再编译，AC 侧没有对应的包接线。
- **影响**：带包导入的页面在 AC 模块构建期不可构建。
- **owner**：AC 组件包接线（与 PLAN-1144 的直接语言缺口按"是否组件面"分工：本条是组件面的包接线，不交 1144）。
- **关闭条件**：含 `use` 的组件源能经 AC 包接线构建出模块，这 15 页的首个失败点前移或转绿。
- **关闭记录（2026-11-30，PLAN-1166）**：`compile_component_event_program_package`＋
  `acmod::build_root_package`＋宿主 `load_package` 已落主（auto-lang `23f58a967`、auto-ui `acbd90a0`；
  规范 `docs/specs/auto-ac/component-package-wiring.md`）。产品入口 40 输入 census：`use is not part of
  this source profile` 归零；16 页 AC 阶段首错全部具名（转 D-1166-01/03/05/06/07 与 native HTTP 面），
  003 转绿并有两实例值级读回。

## D-1097-06 — pac 声明的依赖包单元没有进入 AC 包事件单元的 units（**back.api 半边已修 2026-11-30**；components 半边 OPEN）

- **现象**：WAVE2 107 输入里 11 页因此首错：8 页 `unknown module back.api`（015/019/021/022/023/025/029/031-image），3 页 `no record type named FileManagerRow/BoardRow/TabsRow`（027/038/041，`use components.<mod>: <Record>`）。
- **归因**：`ui::ac_page_units`/路由单元链只收集 `front/**` 的直接 `.at`（package `app`）；pac 声明/点分引用指向的兄弟包（`components`、`back`）没有作为 units 交给包绑定器。产品 `load_front_package` 链会补 `append_widget_packages`／`append_contract`，AC 侧的页面单元入口尚未跑同一条链。
- **影响**：带后端或 `components` 子包的真实 W1 页面在 AC 包车道不可构建（AV 同页可跑）。
- **owner**：AC 页面单元解析（`ace_route` 的 `ac_page_units` 接入 `load_front_package` 同级单元链）。
- **关闭条件**：上述 11 页在 WAVE2 oracle 里不再以 `unknown module` / `no record type named` 首错；至少一页的 state 读回进入 oracle 通项。
- **进展（2026-11-30 r30）**：`ui::ac_page_units` 已接 `append_contract`（与 `load_front_package` 同链），
  `unknown module back.api` 8 页归零，8 页首错前移（015 `None` 标注、019 路由宿主、025 文本链接、
  029 owned 元素、031-image `future`）。**components 半边仍开**：`front/components/*.at` 不能作为普通
  模块单元加入（`expected fn, found widget`），须走部件包链（`append_widget_packages`），027/038/041
  的导入记录类型仍在此等待。**2026-11-30 r43**：用户裁定该面作为 PLAN-1097 **T-03b** phase
  （不另开计划）；P-01 页级单元闭包先修 4 图表页的兄弟页串扰，P-02 走 `append_widget_packages`
  的 `LoadedPackage` 链接 `use components.<mod>`。关闭条件不变。
  **r44 进展**：`ac_page_component_modules` 已把 `use components.<mod>` 作为同项目 `components` 包单元
  接入（auto-ui `ace_route.rs`，单测覆盖）。027 首错前移到 `components::native_directory: unknown
  module auto`（`use auto.fs/file/image/path` 原生 provider）；018 路由页 widget、038/041 store 合成
  记录类型仍以 `expected fn, found widget` / `no type named BoardRow|TabsRow` 失败，components 半边
  仍未关闭。

## D-1097-08 — 裸 `[]` store 字段只有宿主 JSON 赋值，无唯一元素类型（OPEN，2026-11-30 PLAN-1097 T-03b 登记）

- **现象**：017-chat 的 `var contacts = []`（只 `.contacts = Http.get_json("/api/contacts")`）、
  020/030 的 `var playlist = []`（只 `data.entries ?? []` 整表赋值）经 store 投影后是 `st_contacts`/
  `st_playlist []`，组件门以 `source.age.component-unsupported: … field `st_contacts` is `[]`` 拒绝。
- **归因**：`normalize_store_model`/`infer_element_type` 只能从列表字面量或 push 点定型；宿主 JSON 整表
  赋值是动态元素，视图里的字段访问（`item.title` 等）尚未做 usage-derived 记录形状推断。按用户
  2026-11-30 裁定，无法唯一推断时不放宽为 `dyn`，保留具名拒绝。
- **影响**：017/020/030 三页停在组件门；不冒充 PASS，不计入已验证的页级通项。
- **owner**：AC store 投影／组件门（PLAN-1097 T-03b）。
- **关闭条件**：由视图字段访问推出唯一元素形状并落到 List cell 读回，或提供可读回的动态列表载体；
  否则维持具名拒绝并在 W2 分母中按用户裁定具名排除。

## D-1097-09 — AC 宿主没有 `auto.*` 原生 provider（fs/file/image/path）（OPEN，2026-11-30 PLAN-1097 T-03b 最小复现）

- **现象**：027-file-manager 的 `components::native_directory` 报 `unknown module auto`；源码为
  `use auto.fs/auto.file/auto.image/auto.path`，而 `stdlib/auto/*.at` 的这些函数是 `#[vm]` 宿主
  原生（无 Auto 体）。
- **归口**：**能力面**——AC 宿主需要对应的 fs/file/image/path host action（或按验收合同具名排除该页）；
  不是包单元装配能补的（组件单元已进 units，缺的是原生实现）。
- **关闭条件**：027 在 AC 包车道构建并在缺失原生面之外完成读回，或该页按合同具名排除并记入 W2 分母说明。

## D-1097-10 — AC 事件车道没有 router navigation 宿主入口（OPEN，2026-11-30 PLAN-1097 T-03b 最小复现）

- **现象**：019-video-app 报 `source.age.handler-navigation: router navigation requires a checked widget host`；
  `ace_ac_guest` 无导航/路由代次提交入口。
- **归口**：**能力面**——AutoUI 路由宿主协议（与 AV 的 checked widget host 导航同语义）。
- **r66 进展（2026-11-30）**：语言侧拒收已解除（auto-lang `53007345bc`）——事件态车道为
  navigation 节点追加隐藏 `List<str>` cell `__age_p_hidden_navigation`，每 handler 提交
  per-dispatch 队列，请求已可从状态读回；019/023 首错前移到 D-1097-11 的 `found future`。
  剩余缺口收窄为**宿主消费该队列并执行路由/代次提交**（019 原页复验仍待）。
- **关闭条件**：AC 臂提供受检导航 action 并有 019 的原页复验证据；否则按合同具名排除。

## D-1097-11 — future/调度面在 AC 事件车道不可承载（OPEN，2026-11-30 PLAN-1097 T-03b 最小复现）

- **AC W2 转出（2026-12-01 r58，用户裁定「全部转出、按现状结项」）**：015/019/022/023 四页自 AC W2 分母转出至本债务的后续计划；§8 已载明为具名边界。不计 PASS、不充红；交付时按原 W1 行在 AC 入口复验后回补。

- **现象**：022-kanban `expected list, found future`；031-image `future.clone` 未实现。
- **r66 追加（2026-11-30）**：019-video-app（7 处 `expected list, found future`）与
  023-realworld（20 处 `expected list/record, found future`）在导航语言面解除后（D-1097-10）
  的首错即落在本条，是当前 AC 事件车道最大的单一面。
- **r67 追加（2026-11-30）**：015-notes 的 owned 文本 push 解除后，32 处
  `expected list, found future` 同落本条——015/019/023 由 future 面共同阻塞。
- **归口**：[1172](archive/1172-ac-host-stateful-services.md) 负责原生宿主请求协议及异步生命周期。[1173](archive/1173-ac-w2-page-await-wiring.md) 负责 015/019/022/023 的页面派生与显式 await；以 1172 落地版本实跑，并核 031-image 的 future 接收者语义。
- **1173 交付（2026-12-01）**：页面派生显式 `.await` 接线、裸语句 `.await` 投影、`resolve.rs` 拒未等待丢弃、`lower.rs` `Str` 辅助函数负状态传播、AutoUI `clone_store_handler_field_reads` 保留 `.await` 与 `BridgeEngine::Ac` 进程内后端会话全部落主（`auto-lang@b25b51df21`、`auto-ui@2e7eecba`）。**031-image-viewer** 越过 `future.clone` 首错并在 AC 入口 `exit=0`（`engine=ac`、`errors=[]`、`applies=23`）；**015/019/022/023** 全部清除 `found future` 首错，推进到各自后续非 await 卡点（见 `D-1173-02`～`04`）。
- **关闭条件**：逐条对照受影响原例的 AC 派发、挂起、恢复及读回，能运行的行满足 AV 同源预期，其他已裁定边界具名记录。1097 T-03 核原页结果。

## D-1097-12 — 016-calendar 需要 AGE 面返回注解推断与 owned 元素所有权（**已关闭 2026-11-30 r59**，PLAN-1097 T-03b）

- **现象**：`app::calendar_util` 的 `pub fn build_month_grid(...)` 缺返回注解，AGE 包面在解析期
  以 `source.unsupported: function return type annotation … is required` 拒绝。
- **诊断**：Auto 包面 parser 无法解析同一单元（`[12]int` 局部拼写被拒），`complete_auto_signatures`
  不可直接复用；临时补 `type CalendarCell`/`[]CalendarCell` 返回与类型化局部后，首错前移到
  `app::calendar_util:114` 的 `move-required`（owned 元素值），说明注解之外还有所有权墙。
- **归口**：AGE 包面签名推断（语言面）＋ owned 元素所有权车道；不是 AC 包入口的单点装配。
- **关闭条件**：AGE 面能对无注解模块 fn 推断返回类型（或作者面显式注解成为语料约定），且
  `calendar_util` 的 owned 元素读通过；016 在 WAVE2 构建并读回。
- **r55 进展**：owned 元素归一部分已交付（auto-lang `9c23315cac`，对象字面量推入 `[]Record` 视为
  fresh 构造、Dyn 字段物化、借用 str 拥有）；临时注解下 `calendar_util:114` 的 move-required 消除，
  首错前移到 `app::app:67` 的 `self` computed view-data 绑定面。剩余：AGE 返回注解推断 + 视图绑定面。
- **r58 进展**：page-only 求值器的跨单元类型可见性已交付（auto-lang `b609498c48` + auto-ui `74aec225`
  的 `ac.source.page-only-type-bridge/1`：未声明且未导入的兄弟记录注入单元本地副本）。016 首错前移到
  `app::app:67:30: no local named self`（computed view-data 叶求值，D-1166-03）。
- **关闭记录（2026-11-30 r59）**：AGE 返回注解推断（`e936f57255`/`0128afb980`）、模块 fn 局部列表推断
  （auto-ui `6b612d4a`）、owned 元素归一（`9c23315cac`）、page-only 类型桥（`b609498c48`/`74aec225`）与
  computed 叶内联＋集合运行时链接（`394bee8509`）全部落地；**016-calendar 在 WAVE2 构建、装载、读回通过**
  （81 → 82/107），D-1097-12 关闭。
- **r57 进展**：模块 fn 局部列表元素类型推断已交付（auto-ui `6b612d4a`：`var cells = []` + 对象字面量
  push → 合成 `CellsRow` 并重写局部；auto-lang `0128afb980` 包级补全固定点）。016 的 `days` 推断错误
  消除，首错前移到 `unknown type CellsRow`（page-only computed evaluator 的跨单元类型可见性）。
- **r56 进展**：AGE 包面返回注解推断已交付（auto-lang `e936f57255`：`Inferred` 标记 + 包级跨单元
  签名种子补全 + 具名 `source.inference`）。16 原始语料现报 `days` 的名称推断错误（`var cells = []`
  局部无元素类型）；含 `CalendarCell` 注解时首错为 `unknown type CalendarCell`——page-only computed
  evaluator 的跨单元记录类型在入口绑定期不可见。剩余：局部列表元素类型推断 + page-only evaluator 的
  跨单元类型可见性。

## D-1097-13 — AC-HOST 服务面：json 值族与宿主态服务（**A 层已落地**，B 层 OPEN；Design 67；2026-11-30 PLAN-1097 T-03b）

- **现象**：重复 `on` handler 合并后，`widgets/code-editor` 首错为
  `mn.unsupported.widget-host: auto.widget.editor.cursor-line.v1 needs the hosted widget-host service (AC-HOST)`。
- **归口**：**能力面**——AC 宿主需要 code-editor 的 widget-host action（cursor line/col 等）。
- **r64 追加（2026-11-30）**：025-sys-monitor 越过 f32 显示/列表 insert 后，首错前移到
  `mn.unsupported.widget-host: auto.json.stringify.v1 needs the hosted widget-host service (AC-HOST)`
  （`api_kill_process`）——同一 AC-HOST 服务面的另一 action，归入本条范围（025 未转绿）。
- **关闭条件**：AC 臂提供对应 host action（cursor line/col、json stringify 等）并有原页复验；否则按合同具名排除。
- **进展（2026-12-01 r73，设计草案）**：[Design 67](../design/67-ac-host-service-face.md) 把 AC-HOST 拆成两层——
  **A 模块内值服务**（`json.parse/stringify/has_key/number_f32` → 集合运行时 `mn_json_*`，与 storage/clock 同纪律，
  不改装载契约；清 028/031 的 json 段与 025 的 json 段）与 **B 宿主态服务**（`back.api` Http、`editor.cursor-*`、
  router/file → 受控回调表；同步取值与 D-1097-11 的 await 桥合并设计）。A 层拟作 PLAN-1097 T-03c，B 层另立计划。
  r1 评审 `needs_revision`（`core` 浮点优先、`stringify` 容量契约），r2 修订后用户裁定保留浮点支持并立即实施 A 层。
- **A 层落地（2026-12-01 r74，PLAN-1097 T-03c，auto-lang `6ae23f27c5`＋`c63f8d13c1`）**：`json.parse/stringify/has_key`
  由集合运行时在模块内服务（`collections-runtime/src/json.rs`），与 storage 同纪律、不改装载契约。`core` 的 `f64`
  `Display`/`FromStr` 实链进 Windows in-process 模块，装载导入审计通过；与 AV 的 `dispatch` **逐字节一致**
  （`acmod_json_lane` 11/11：`-0.0`、`f32`/`f64` 精度差、超 `i32` 整数、极端指数、转义、非 ASCII、重复键；
  原生 `f32`/记录/列表；输出 288 KiB 与 1.15 MiB）。撤掉 lowering 四个服务臂 → 0/11，均为具名 AC-HOST 拒绝。
  顺带补上状态车道 `Copy`（`Dyn`/`List`/`Object` → `mn_coll_share`）与记录/列表节点的描述符绑定。
  **页级实测（WAVE2 p25）**：84/107 持平、无页转红。028 的 `palette_commands` 越过 json 段，首错前移到
  `palette_rank` 的 `FieldGet`（**D-1097-21**）；025 越过 `json.stringify`，停在 `http.client/1`（B 层）；
  031 不动（首错本就是 D-1097-15 缺口 2，在 `json.parse` 之前）。
- **仍 OPEN**：B 层（`back.api` HTTP、`editor.cursor-*`、原页所需 router/file）由 [PLAN-1172](archive/1172-ac-host-stateful-services.md) 独立评审实施，和 D-1097-11 的 await 桥一并交付。1097 复验对应原页。
  **A 层在 handler 里的实际可用性受 D-1097-17 约束**（见该条）。

## D-1097-15 — 031-paint 需要的两处 lowering 前置（**已关闭 2026-12-01 r76：两处均已落地**）

- **缺口 1**：Auto profile 的 owned `str` 局部**值拷贝绑定**。`var up1 str = ch1`（whole-local read）
  在 `hir_adapter.rs` 的 Let/Assign 里走 `Move`，源局部被转移，后续读即
  `mir.use-after-move`（031-paint `paint_color.at:47-51` 最小复现）。实现方向：dst 为 owned `Str`
  且初值是 `ReadLocal` 时发 `Clone`（不再 `Move`）；试做经 WAVE2 107 无回归（84/107）验证。
- **缺口 2**：动态/容器元素的 ListGet 出口。`pxs[i]`（`List` 动态元素）dst 为 `Dyn` 或 owned `Str`
  时 `def_element` 只认标量/宽标量（T-01b2 具名拒）。实现方向：owned `Str` 走
  `mn_coll_str_copy`→`ac_rt_own_from_lit` 并释放 retained Cell；`Dyn`/`List`/`Place` 采纳 Cell 镜像。
- **关闭条件**：上述两处随 D-1097-13（AC-HOST，031 末段为 `auto.json.parse.v1`）同批落地并由
  031-paint 原页复验；单独落地时须有页转绿或其他同族页证据。若最终以合同具名排除 031，
  两条一并按排除关闭并记录理由。
- **进展（2026-11-30 r69，auto-lang `5d1813e11f`）**：缺口 1 **已落地**——Let/Assign 的 dst 为 owned `Str`
  且源是具名局部槽时发 `Clone`（仅 owned profile）。证据：028-launcher 的
  `mir.use-after-move: read of moved slot __age_hl_0_0_51_group` 消除、031-paint 越过 `ch1`；
  两页均未转绿（WAVE2 84/107 无回归），031 现停在缺口 2
  （`PLAN-1167 T-01b2: str/record list elements need the owned-node bridge`）。缺口 2 仍 OPEN。
- **缺口 2 关闭记录（2026-12-01 r76，auto-lang `cbb1b92ad4`）**：`ListGet` 原先把元素的**裸 bits 字**
  交给 `def_element`（只认标量），现改为把 `mn_coll_list_get` 写出的完整
  `Cell { bits, owned }` 交给 `def_element_from_cell`——与 `ListRemove`/`PlaceGet`/`DynTake`/
  `ListFieldGet` 同一条桥：`str` 元素拷成新 owned 缓冲，`List`/`Dyn` 元素采纳已 retain 的引用；
  索引也改用 `index_i32` 与其邻居一致。
  判别性用例 `acmod_package_lane::a_dynamic_list_element_reads_into_an_owned_text_cell` 取**真实形状**：
  包 fn 收裸 `List` 参数、读一个元素到 owned `Str`（031 的 `paint_color.px_node`）。
  注：owned `[]str` 元素走 place 路径、**到不了**该臂，所以必须用裸 `List`（元素型 `Dyn`）钉。
  **双向实测**：撤掉该臂 → 同一用例红在原始 `T-01b2` 拒。
  页级：028 与 031 都越过 `T-01b2`（首错分别前移到 D-1097-24／D-1097-25），WAVE2 84/107 无回归；
  `cargo t ace-native` 438/415/23（红集＝基线）。**缺口 2 关闭**；D-1097-15 的缺口 1 已于 r69 关闭，
  本债务整条关闭（031 的后续首错转由 D-1097-25 承接）。
## D-1097-16 — 记录字面量的嵌套列表字段走 `DynPack/DynTake` 聚合路径（**载体层 r70 落地、构造层 r77 关闭**；(b) 根记录 cell 层仍 OPEN）

- **现象**：treeview/filetree 的 `tvNodes List<TreeNode> = [ { … children: [ … ] } ]` 在模型初值
  取得声明元素型后，`mir.clone-type` 消失，但下一关为
  `mir.dyn.whitelist: DYN_TAKE type operand 7 is outside the erasable closure`——对象字面量转记录时，
  嵌套 `List<Record>` 字段经 `DynPack` + `DynTake` 聚合，非“可擦除闭包”被验据拒。
- **归口**：lowering 的 aggregate/object→record 构造面——嵌套列表字段应直接 `ListNew`+逐元素
  `push`（与 016/038 的记录元素构造同路），而不是 Dyn 值域中转。
- **关闭条件**：上述路径改为直接构造并由 treeview/filetree 原页复验（或按合同具名排除）。
- **备注**：本次探测改动（声明元素型覆盖 + `List<Record>` 初值规范化）已回退，未入库。
- **同族命中（2026-11-30 r69）**：028-launcher 清掉事件车道/Dyn 文本/use-after-move 三层后，停在
  `mn.backend.lowering: slot 19: type 2 (Some(List(ListTypeRef { elem: 0 }))) is outside the mn data/owned surface`
  ——记录字段内嵌套 `List` 过不了 mn 布局面（`native/src/layout.rs` 只认标量/文本/嵌套记录）。即本债务除了
  构造路径，还含**载体/布局**一层：记录内的列表字段需按 collections `Cell` 镜像（16B）入 mn 布局。
  关闭条件追加：028-launcher 原页越过该拒绝。
- **进展（2026-11-30 r70，auto-lang `3e8a710171`）**：**载体/布局层已落地**——`List` 字段按 16B Cell 镜像入 mn 记录布局，
  并以 `list_field_paths` 接入 Str 路径的全部所有权点（清扫/转移/替换/克隆/节点共享）。028 已越过该拒绝（现停在
  D-1097-18 的 `Nil` 元素型；该层已于 r72 关闭）。**仍 OPEN** 的两层：(a) 构造层——treeview/filetree 仍停在更早的 `mir.clone-type`
  （声明元素型），尚未走到布局；(b) 根内**记录 cell**的嵌套列表叶尚无形式（现具名拒，`acmod.state.unsupported-carrier`）。
  关闭条件不变：treeview/filetree 原页复验。
- **构造层关闭记录（2026-12-01 r77，auto-lang `e3a29da70a`）**：根因不是"聚合路径选错"，而是
  **`model_type` 根本认不得 `List<T>` 这个拼写**——它只覆盖 `[]T`/`[N]T`（`field_ann`）、裸 `List`
  （`model_list_type`）与标量/记录名三类；`List<TreeNode>` 三类都不匹配，`field_ann` 返回 `None`，
  于是**字段压根不被当作列表**：初值保持推断出的 `List<Object>`，与全局 cell 声明的
  `List<TreeNode>` 撞在 `mir.clone-type`。修法是新增 `list_generic_ann`（元素位沿用 `field_ann`
  的同一映射），**没有**改聚合路径。
  判别性用例 `ace-core::age_component::a_list_generic_model_field_keeps_its_declared_element`：
  `List<Row>` → List+Record 元素、`List<int>` → I32；负控钉住 `field_ann`/`model_list_type`
  **都不**解析该拼写——撤掉分支则字段变成具名的 `component-unsupported` 拒（双向实测）。
  页级：treeview/filetree 都越过 `mir.clone-type`（WAVE2 84/107 无回归），首错前移到
  **D-1097-26**。`cargo t ace-native` 438/415/23（红集＝基线）。
  (b) 根内记录 cell 的嵌套列表叶仍 OPEN，未在本层触及。

## D-1097-26 — 递归记录（经 `List` 自引用）不在 Dyn 可擦除闭包内（**已关闭 2026-12-01 r55：合同具名排除**）

- **现象**：treeview/filetree 在 D-1097-16 构造层关闭后，首错变为
  `mir.dyn.whitelist: DYN_TAKE type operand 7 is outside the erasable closure`
  （filetree 是 operand 3，同一形状）。
- **源码**：`components/tree_util.at` 的 `type TreeNode { … children List<TreeNode> }`——
  记录**经 List 自引用**。对象字面量转记录时，`record_from_object` 对每个字段发
  `ObjectGet` + `DynTake`，而 `DynTake` 的 `ty` 操作数必须落在 erasable closure 内。
- **为什么不能直接放宽**：`dyn_whitelisted` 用**路径环检测**（`path.contains(&idx)`）拒任何回边；
  运行侧的 `DynType`（`av-core/src/dynamic.rs:197`）是**有限物化树**——`List(Box<DynType>)`
  没有递归形态。递归 `List<Record>` 的值域有限（叶子处是空列表），但要用它必须换一种承载
  （例如按引用/句柄而非物化树表示，或让该字段绕过 Dyn 走直接 `ListNew`+`push` 构造）。
- **归口**：Dyn 承载形态的能力决策（"递归记录经容器的值型"）。与 D-1097-24/25 的 dyn 元素面相邻
  但**不同**——那两条是"dyn 元素没有宿主值型"，本條是"有值型但无法物化"。属 L2 级设计，
  需先出设计文档再立项；当前无已立项计划。
- **根因实测（2026-12-01 r78，`ACE_DUMP_MIR` 取 `d___age_ev_init`）**：**两处**独立边界叠加，
  缺一不可：
  1. **resolver 侧**——对象字面量的值域是 `Object(Dyn)`（`resolve.rs` 自注"AGE 对象字面量仍是
     单元素型，heterogeneous 装载是 S1 后续件"），所以 `children: [ … ]` 在 HIR 里已被 `DynCast`
     成 `Dyn`，lowering 只能照发 `DynPack`。到了 `ObjectNew` 时字段类型已不在，**lowering 无从自救**。
  2. **运行期侧**——`DynType`（`av-core/src/dynamic.rs:197`）是**有限物化树**，递归记录没有
     有限展开。
  MIR 实证链：`ListNew list_ty=40`（`List<TreeNode>`）→ `DynPack src=19` →
  `ObjectNew` → `DynPack src=20` → `DynTake ty=7`（`TreeNode` 递归）→ `Aggregate`；拒在最后一跳。
- **设计已出**：[Design 69](../design/69-age-object-value-domain-and-recursive-records.md)
  （L2 草案 r1，已登记 `00-intro.md`）。三条路线：A 对象值域改声明型（缺口：要把整条构造链
  一起改，碰 026/029 动态行语义）、B `DynType` 引入句柄节点（唯一同时满足递归与既有语义）、
  C 状态根 record-cell 镜像（依赖 D-1097-16 (b) 层，最终仍回到 B）。**建议 B，且另立计划**——
  1097 在收 W2 收据，不宜开新的运行时能力。
- **关键裁定点（需用户）**：`native-instance-state.md` §8 现有边界写的是"`dyn`/`object` 列表元素
  与嵌套 `List`/变体元素仍无宿主值型"，**递归记录不在其射程内**。若要以排除收尾，必须**扩写
  §8** 把"递归记录经容器"写成具名边界（合同变更），不能只援引既有条款。
- **关闭条件**：treeview/filetree 越过该拒并在 WAVE2 转绿（或按合同具名排除并记录理由，
  且 §8 已扩写）；有定向用例（一个经 List 自引用的记录，构造+读取均成立）。
- **关闭记录（2026-12-01 r55，用户裁定「扩写 §8 后排除」）**：`native-instance-state.md` §8 已新增条目「**经容器自引用的递归记录仍无 Dyn 承载**」，写明形状（`TreeNode { … children List<TreeNode> }`）、根因（`DynType` 有限物化树 ＋ `dyn_whitelisted` 路径环检测拒回边）、影响面（treeview/filetree，均在已签发 `UI-W1-AV` 的 70 Widgets 分母内）与排除性质（**AC W2 合同具名排除，不计 PASS**，与 D-1097-14 同族）。三条候选路线与取舍留在 Design 69，后续如需支持按该设计另立计划。treeview/filetree 在 104 分母内转为例外，不再计为未通过；关闭条件以「按合同具名排除并记录理由，且 §8 已扩写」一支满足。

## D-1097-17 — 状态根延迟释放队列的容量估计按槽计数，回收的文本局部会超出（OPEN，2026-11-30 PLAN-1097 T-03b）

- **2026-12-04 后继**：[PLAN-1225](1225-ace-w2-desktop-remaining-receipts.md) T-03，Launcher 与释放队列。

- **现象**：`acmod_state::queue_capacity` 以"文本槽数 + GlobalSet/Take 点数 + 4"估计一次派发的文本释放数。临时槽被
  回收复用时每次写入各释放一次（循环体尤甚），实际释放数无静态上界；溢出即污染 epoch，调用返回 `-31`
  （`ERR_QUEUE_FULL`）并回滚。实测：一个构造两条嵌套列表记录并读一个元素的 handler，首次派发释放 16、第二次 21，
  估计值 18（r70 修正前为 14）。
- **已做**：估计器补记记录槽的 `Str` 路径（原先只数文本槽，记录临时值一律漏计）。
- **归口**：PLAN-1165 的 epoch 队列设计——需要运行期可增长的队列，或"仅对快照仍引用的值延迟、其余立即释放"的判据；
  不能在调用中途盲目冲刷（回滚要靠延迟保活）。
- **关闭条件**：循环内分配 owned 文本的 handler 连续派发不再 `-31`，并有定向用例；在此之前相关单测只做单次派发。
- **进展（2026-12-01 r72）**：仍 OPEN——队列容量是 PLAN-1165 的 epoch 队列设计问题（运行期可增长队列，或"仅对快照仍引用的
  值延迟"判据），不能在调用中途盲目冲刷（回滚靠延迟保活）。
- **优先级上调（2026-12-01 r74，A 层落地后）**：**首次派发即溢出**，不再只是"连续派发"的问题，且已有两条定向用例
  （`acmod_json_lane`）：
  - `a_loop_that_grows_text_still_hits_the_deferred_free_queue`：handler 里循环拼接文本，每轮释放上一份 → `-31`；
  - `a_parsed_document_with_more_strings_than_the_queue_estimate_fails_at_the_sweep`：派发期间**任何**文本缓冲的释放都被
    `owned_free` 推迟进 epoch 队列（`text-runtime/src/epoch.rs`），**包括集合节点内部释放的**。解析出的值里有几个字符串，
    收尾就占几个槽；而 `queue_capacity` 只数模块的静态文本叶（`Dyn`/`List` 槽记 0）。4 个字符串的文档在预算内，
    120 层对象（120 个键）即溢出。
  即：**在 D-1097-17 关闭之前，JSON 较多的 handler 能构建、能解析，但不能实际运行**。这是 A 层（D-1097-13）之后
  剩余页面真正的运行期门槛。两条用例在债务关闭时须转绿（关闭条件里的"定向用例"即指它们）。
  判据提示：集合运行时的 `OBJECT_MISSING` 也是 `-31`；epoch 溢出会打印 `QUEUE-OVERFLOW`。

## D-1097-18 — `Dyn` 局部的 `Nil` 入口占位值在 stateful 车道无槽表示（**已关闭 2026-12-01 r72：定向用例落地**）

- **现象（r71 更正，r70 的"空列表重赋值元素型"归因作废）**：resolver 给 `Dyn` 类型局部生成入口占位值
  （`agg_lower::dummy_expr_for_vt(VT::Dyn)` ＝ nil→Dyn），HIR 为 `Const Nil` ＋ `DynPack`。stateful 车道原无 `Nil` 槽表示，
  整个函数被 `object/dynamic slot type … (Nil) is outside the mn data/owned surface` 拒。028 的命中点是页面
  `command_palette` 包模块的 `palette_commands`（按槽转储确认：该槽只被这两条指令使用）。
- **已做**（r71，auto-lang `950a81c329`）：wide-carrier 车道上 `Nil` 槽＝零 Cell，`Const Nil` 写零，`DynPack` 源为 `Nil` 时以
  空 Cell＋Nil 描述符打包（与动态车道 `collections_lower` 同一零字做法）。028 已越过该槽，首错到 D-1097-13 的
  `auto.json.stringify.v1` 具名边界。
- **关闭记录（2026-12-01 r72，auto-lang `f544af3aca`）**：r70/r71 三次语言内尝试失败是因为没找到真实源形——028 的形状是
  包模块函数里绑 `json.parse(json.stringify(item))`（`Dyn` 局部）。用例
  `acmod_package_lane::a_dyn_local_enters_with_the_nil_placeholder_on_the_package_lane` 照此搭（`palette` 包模块
  `pub fn` 内含该绑定 ＋ 入口 node 调用）。**双向实测**：带 r71 修复时构建停在 AC-HOST 具名边界
  （`auto.json.stringify.v1`，即 028 的首错）；仅回退 `lower.rs` 的 `Nil` 分支时同一用例红在
  `object/dynamic slot type 3 is outside the mn data/owned surface`。`json` 值原语本身属 D-1097-13 服务面，本车道内不可能
  构建成绿模块，"停在具名边界"即本用例的断言形态。关闭条件满足。
- **用例随 A 层增强（2026-12-01 r74）**：`json` 值原语在 T-03c 已被服务，同一 fixture 现在**构建、链接、装载并派发**
  （读回 `Auto`），断言随之改为成功；撤掉 `lower.rs` 的 `Nil` 槽臂仍在同一处变红。
- **余下同族（不在本债务内）**：028/025 的 AC-HOST 服务面仍 OPEN（D-1097-13）；treeview/filetree 的构造层归 D-1097-16。

## D-1097-19 — `ace-av` 的 `p107_chart_empty_model_list_uses_the_handler_record_shape` 在 master 上是红的（OPEN，非 1097 引入，2026-12-01）

- **现象**：`cargo t ace-av` 21 红中的第 21 条（其余 20 条是已登记的外部工具链环境红：`c_provider_1125`×8、
  `py_lane_probe_1094`×7、`import_fixture_1148`×5）。`crates/av/tests/cases/plan981_age_package_av.rs:2306`
  断言 `inconsistent append shapes must fail` 未成立。
- **归属**：在**干净 master**（`bf5da88f3a`，`feat(ace): A2R/AV language corpus parity (Plan 1168)`）上单独复跑同样红——
  master 既有，PLAN-1097 的改动（只在 native lowering 与集合运行时）不触及该路径。
- **归口**：PLAN-981/PLAN-1168 一线核是否为近次落主引入的回归，或断言已过时。未登记过。
- **关闭条件**：该用例转绿，或按合同具名排除并记录理由。
- **2026-12-06 后继（PLAN-1216 收尾门禁）**：同文件姊妹用例 `p107_chart_legacy_chart_label_reads_snapshot_the_list_text`（`plan981_age_package_av.rs:2117`，strict `node` 包中 `var selected List = []` 应以 `source.view-escape` 拒绝却编译通过）同为确定性红，属同一 strict 面放宽；两条在 PLAN-1216 首波之前的 `a4756b8632` 上以同一断言复现，不归 PLAN-1216，归口不变。

## D-1097-20 — 失败路径的回滚把状态根里的隐藏 cell 当文本克隆（**已关闭 2026-12-02：PLAN-1178 复测不可复现并钉为永久回归**）

- **关闭记录（2026-12-02，PLAN-1178）**：PLAN-1172 已把 `ac_rt_epoch_rollback` 改为整表按字节恢复 ＋ ledger 保留集清扫，不再逐叶克隆文本，本条描述的路径随之消失。PLAN-1178 以最小复现实测（`str` 载荷、文本写入与克隆、出站隐藏队列、运行期越界失败）：文本与隐藏队列（长度与行）全部回到快照，`RT-FAIL` 0 条，同根可再派发、另一实例不受影响；挂起路径同律。永久回归：`acmod_state_lane::a_failed_dispatch_restores_text_and_hidden_queue_cells_to_the_snapshot`、`acmod_host_lane::a_suspended_attempt_restores_the_hidden_queue_and_text_then_commits_once`。规则沉淀于 `native-instance-state.md` §6a。合入 auto-lang `c9b84add4d`。
- **遗留观察（不属本条，未立项）**：`ace-native::conformance` 的 `collections_paged_coff_hit_keeps_required_closure_and_bounds_page_reads` 在 1175／1176／1178 三次整组跑中均首跑红、隔离重放均绿（4.8–5.9s），疑为整组并行下的 I/O 时序。

- **现象**：带 `str` 载荷的 handler 失败时，运行时跟踪出现 `RT-FAIL code=-2`（`ERR_LEN_NEGATIVE`）。顺序是：
  回滚先把已提交的文本 cell 从快照 `CLONE` 回来（成功），接着对一个"长度"为负的 cell 再 `ac_rt_own_clone` → 失败。
  事件车道加进状态根的**隐藏 cell**（每派发队列，如 `__age_p_hidden_outbound`）的长度字段是哨兵值，不是文本长度。
- **已知范围**：只在**失败路径**出现（通过的派发 0 次）；状态车道原有的失败用例（`acmod_state_lane`）没有隐藏 cell，
  所以此前没暴露。
- **未核实**：失败后那些隐藏 cell 的值是否被正确回滚——克隆失败后写回的是 `(null, -2)` 还是快照值，尚未查。
- **归口**：[1178](archive/1178-ac-w2-hidden-cell-rollback.md) 接 `acmod_state` 回滚路径；先核 1172 同面的快照修复，再按隐藏 cell 的真实种类和失败前快照判定。
- **关闭条件**：带载荷 handler 失败后隐藏 cell 与快照一致，且无 `RT-FAIL`；有定向用例。

## D-1097-23 — 018/020/030/041 的 `expected fn, found widget`：**三种独立根因，"多组件派生"定性作废**（GAP-A/GAP-B **已于 r56 修复**；两页各自转入下一阻塞；020/030 归 B 层）

- **现象**：018/020/030/041 四页在 WAVE2 里报
  `mn.unsupported.component-frontdoor: text source.syntax: module `app::<id>`: expected `fn`, found `widget``。
- **r75 的定位已作废**。r75 把它归为"包单元只持普通包项，`widget` 声明被语法拒，
  是'一个 AC 模块承载多个组件'的能力面"。**r53/r54 用探针逐层二分证明这不成立**：
  - **文法本就收 `widget`**：`age-node-head` 无条件含 `age-widget-head` 备选，且 profiles 含
    `age-package`（`auto-source.at:314-315, 545-548`）；最小 `widget Detail { … }` 单元经
    `project_age_package_unit` **解析通过**（`components=1`）。
  - **真因在 `widget` 块内部**，四页分三种，**互不相同**：

  | 页 | 根因 | 证据 |
  |---|---|---|
  | **018** | **GAP-A：无类型注解的 model 字段初值不是列表字面量**。`age-model-field`（`auto-source.at:1212`）只有两备选——`var? name 类型 = pratt` 与 `var? name = [ … ]`（仅列表）。`var book = null` 两条都不匹配 → 整块回退。实测 `= null`／`= 0`／`= "s"`／`= true`／`= {…}` **全部失败**，只有 `= […]` 可以。命中文件：`pages/book_detail.at`（`= null`）、`pages/reading.at`（`= {…}`） | 最小用例矩阵 + 全 front `.at` 扫描 |
  | **041** | **GAP-B：对象字面量的键是软关键字**。`let command = {type: operation, …}`（第 318 行）与 `dock_apply(…, {type: "restore", …})`（320–322）。`{type: 1}`／`{fn: 1}`／`{if: 1}`／`{let: 1}` 全崩，`{kind: 1}`／`{id: 1}` 正常，`{a: 1, type: 2}` 非首位也崩。命中文件：`app.at` + `packages/dock-layout/dock_layout.at` | 逐臂（`.ActConsole`）→ 逐语句 → 最小用例 |
  | **020/030** | **`auto.*` 后端命名空间**。首错指向 `media_player::transport_controls`，该单元在外部包 `packages/media-player/`，首行 `use auto.json` —— 与 027 同族，属 **B 层（PLAN-1172）** | 源码直查 |

- **影响面（r54 精确扫描，收紧正则避免把 view 项 `{style: …}` 误判成对象字面量）**：
  GAP-A 仅 2 文件（都在 018）、GAP-B 仅 2 文件（041 + 其 dock-layout 包）。
  **两缺口合计只影响 2 页，各自封闭，不牵连其它 W1 页。**
- **报错文案严重误导**：`expected fn, found widget` 指向"包单元只持普通包项"，真因是块内
  一个字段初值或一个对象键。修文法时应同时给出**具名**诊断（指向块内那一行）。
- **归口与代价**：两处都在 `auto-source.at`——**跨 profile 共享的文法**，改动同时影响
  `age-component`（AV 车道也用）与 `age-package`，须跑全量 grammar 集回归；**不是本计划内的
  接线修复**。GAP-A 除文法外还要**投影决策**（`var book = null` 的声明类型是 `Nil` 还是 `Dyn`？），
  属设计问题。GAP-B 相对干净（键位应与 `ident` 同列），但仍需确认投影层把 `type` 当键名。
- **关闭条件**：018 越过 GAP-A、041 越过 GAP-B（各由原页复验）；020/030 按 B 层归属。
  有定向用例（GAP-A：`var x = null` 等五种非列表初值；GAP-B：软关键字对象键）。
- **现状**：四页在分母内计为未通过，不充 PASS，也未按合同排除——**`UI-W2-AC` 不得签发**。
- **修复记录（2026-12-01 r56，auto-lang `083f8d661d`，用户裁定「立项修文法」）**：
  - **GAP-A**：`age-model-field` 新增第三备选 `var? name = <pratt>`，**排在列表臂之后**
    （`[ … ]` 保持 view-data 投影）。覆盖整个无类型非列表初值族，不只是 `null`。
    附带核实：**AV `--project` 车道不带本修复也能装载 018**——所以这是让 AC 包车道
    与 AV 一致，不是新准入。
  - **GAP-B**：`object-key` 新增 11 个核心声明关键字备选（`type`/`fn`/`let`/`var`/`if`/
    `else`/`while`/`for`/`return`/`true`/`false`）。注释明写**不是穷举**。
  - **判别力（双向实测）**：`syntax-grammar/cases/plan979_age_grammar.rs` 新增 3 例；
    撤 GAP-A 臂 → 2 例红、GAP-B 例仍绿；撤 GAP-B 臂 → 1 例红、GAP-A 两例仍绿。
  - **门禁**：`ace-syntax-grammar` **55/55**（52 基线 + 3）；`ace-core --lib` 129/2（既有
    `source::packages::*` 两条红）；`cargo t ace-native` **438/415/23**（红集＝基线）。
    **跨 profile 文法改动零回归**。
  - **页级（WAVE2 p35）**：**84/107 持平、零回归、零转绿**。两页都越过语法门，
    各自转入真实下一阻塞：**018 → store 裸 `[]`（D-1097-27）**；
    **041 → `packages/dock-layout` 的 `use auto.json`（B 层）**。
    → 修复是**必要的，不是充分的**。
  - **AC W2 转出（2026-12-01 r58，用户裁定「全部转出、按现状结项」）**：四页全部转出——
    018 → D-1097-27（store 投影）；041 → PLAN-1172（`auto.*` B 层，且其 W1 收据因源漂移
    已陈旧，需 985 核对）；020/030 → PLAN-1172。§8 已载明为具名边界。不计 PASS、不充红。

## D-1097-28 — 视图内事件绑定 / view-escape / move-required / `clone` on future（003/005/026/029/031-image；**AC W2 转出 2026-12-01 r58**）

- **现象**（WAVE2 逐页首错）：003/005 = `source.age.widget-view-unsupported: cannot execute this event binding in a widget view`（`oninput: () => { … }` 内联事件 lambda）；026 = `source.view-escape` ＋ `source.move-required`；029 = `source.move-required`×3；031-image = `no builtin method clone on receiver type future`。
- **归口**：[1176](1176-ac-w2-inline-view-events.md) 接 003/005 的视图内事件；[1177](archive/1177-ac-w2-owned-view-elements.md) 接 026/029 的借用视图与 move；[1173](1173-ac-w2-page-await-wiring.md) 的 T-01 负责 031-image 的 future 归因与后续接线。
- **AC W2 转出（2026-12-01 r58，用户裁定「全部转出、按现状结项」）**：五页自 AC W2 分母转出；`native-instance-state.md` §8 已载明为具名边界。不计 PASS、不充红；交付时按原 W1 行在 AC 入口复验后回补。
- **关闭条件**：五页在 AC 入口越过各自首错；有定向用例（视图内 lambda 派发、借用 whole-element 读、future 接收者方法）。
- **1177 交付（2026-12-01）**：显式 owned 拼写已交——AGE 面 `rows[i].clone()` / `row.clone()` 绑成
  `RecordClone`，状态根车道记录元素读按字段解包；`ace-core::plan1177_owned_view_elements` 7/7、
  `acmod_state_lane` 元素视图副本真 PE 正例绿。026/029 原页仍未越过首错：029 = JSON 动态行 →
  裸 `List<Str>` 的 `move-required`（D-1177-01，归 PLAN-1175）；026 = 组件包前门
  `source.syntax: expected fn, found widget`（D-1177-02，先于 1177，未改动主检出同错）。

## D-1097-24 — 状态根不接受 `dyn` 元素的状态 cell（028 当前首错；OPEN，2026-12-01 PLAN-1097 r76）

- **AC W2 转出（2026-12-01 r58）**：028 自 AC W2 分母转出至 dyn 值型后续计划；§8 已载明。不计 PASS、不充红。

- **现象**：028-launcher 在 D-1097-15 缺口 2 关闭后，首错变为
  `state cell `ranked` has `dyn` elements; the host value model carries scalar/str/record list elements only`
  （`acmod_state` 的 state-root 布局拒绝）。
- **源码**：`var ranked = []` 之后按 `.push({i, name, title, icon, category, …})` 逐条填**异构行对象**；
  元素型退化为 `Dyn`。运行期 `mn_coll_*` 本来能存 `Dyn`（列表节点就是 Cell 数组），
  **阻碍在状态根的宿主值模型**：`acmod_state::layout` 只给 scalar/`str`/record 元素建描述符，
  `dyn` 元素没有可发布的 host 值型（与 D-1097-14 的"动态行列表载体"同族）。
- **归口**：[1175](archive/1175-ac-w2-dyn-state-and-text-readback.md)。状态根布局的元素描述符须核能否为 `dyn` 元素给出具名宿主值型（参考 D-1097-14 的相邻边界），
  要么按合同具名排除该页。前者是能力面，需单独排期；当前无已立项计划。
- **1175 交付（2026-12-02）**：`List<Dyn>`/`List<Object>` 状态根 JSON UTF-8 读回（`mn_json_stringify_cell` + `acmod_state.rs` + AutoUI `ace_ac_guest.rs`）与 `Dyn` `TextDisplay`（`mn_json_display` + `lower.rs` reason 34）已落主（`auto-lang@740ef62e2e`、`auto-ui@a77bf137`）。**031-paint** AC 入口 `exit=0`（`engine=ac`、`errors=[]`、`applies=13`、27 槽全读回，D-1097-25 关闭）；**028-launcher** 越过 `dyn` 列表元素拒门，推进至 `PaletteItemsRow.keywords (List<Str>)` 嵌套列表字段（D-1175-01）。
- **关闭条件**：028 越过该拒绝并在 WAVE2 里转绿（或按合同具名排除并记录理由）；有定向用例。

## D-1097-27 — store 的裸 `[]` 与 `?T` model 字段被 store 投影拒（017/021；OPEN，2026-12-01 PLAN-1097 r39，r40 更正归因）

- **AC W2 转出（2026-12-01 r58）**：017/021/018 三页自 AC W2 分母转出至本债务的后续计划；§8 已载明。018 在 r56 GAP-A 修复后转入本条。

- **现象**（完整首错，此前 census 只截到前半句）：
  - **017-chat**：`source.age.component-unsupported: … field `st_contacts` is `[]``
  - **021-blog-viewer**：`… field `st_current` is `?Article``
- **归因更正（r40）**：这两条**不是组件 model 字段**，是 **`store` 的 model 字段**——
  `017-chat/src/front/chat_store.at:14` 的 `var contacts = []`（裸 `[]`，且随后被
  `.contacts = Http.get_json("/api/contacts")` 赋值）与
  `021-blog-viewer/src/front/blog_store.at:8` 的 `var current ?Article = None`。
  前缀 `st_` 是 store 字段注入后的投影名。**r39 把它们记为"组件车道拼写缺口"是不准确的**。
- **真正的根因**：store 投影面（D-1097-03 / PLAN-1166 交付的 store→cell 链）没有覆盖
  ①裸 `[]`（无元素型的可变列表）与 ②`?T`（可选记录）。缺口在 store 投影，不在 `model_type`。
- **017 还叠加 B 层**：`contacts`/`messages` 由 `Http.get_json(...)` 填充——即使 store 投影修好，
  该页仍会停在 `http.client/1`（PLAN-1172 B 层），与 032/025 同族。
- **为什么本轮没有直接修**：裸 `[]` 若归成 `List<dyn>` 会**放宽元素型**，与 T-03b P-03
  "不放宽为 `dyn`"冲突；`?T` 是否进 W2 分母也无依据。属合同边界。
- **归口**：[1174](archive/1174-ac-w2-store-field-projection.md) 承接可选记录和无型列表的 store 投影；017 原页另取 1172 HTTP 正式来源。
- **1174 交付（2026-12-02）**：Store 裸列表唯一元素型推导（`age_component.rs::infer_bare_list_fields` + AutoUI `ace_back_api::project_store_http_lists`）、`?Record` 状态根 `Option<T>` 载体与 0/1 读回（`age_component.rs` + `resolve.rs` + `emit.rs` + `lower.rs` + `acmod_state.rs`）、以及 `DynIs` `uextend(I32)` 修复全部落主（`auto-lang@40269f7374`、`auto-ui@4977f40e`）。017/018 清除 `field st_* is []`（推进至 `try/catch` `mn.invoke`，D-1174-01）；021 清除 `?Article` 并构建出完整 AC PE DLL（推进至 10 字载荷帧上限 `St_AddPost`，D-1174-02）。
- **关闭条件**：017/021 越过该拒并复验（017 还需 B 层），或按合同具名排除并记录理由；有定向用例。

## D-1097-25 — `native text display requires an integer input`（031-paint 当前首错；OPEN，2026-12-01 PLAN-1097 r76）

- **AC W2 转出（2026-12-01 r58）**：031-paint 自 AC W2 分母转出至 dyn 值型后续计划；§8 已载明。不计 PASS、不充红。

- **现象**：031-paint 在 D-1097-15 缺口 2 关闭后，首错变为
  `mn.backend.lowering: d___age_ev_on_PaintHit: native text display requires an integer input`
  （`lower.rs` 的 `TextDisplay` 臂）。
- **定位（r76 实查，更正初判）**：`TextDisplay` **确实有**文本分支（`Str|StrView` → `ac_rt_own_clone`），
  所以不是"缺文本分支"。用 `ACE_DUMP_MIR` 取 `PaintHit` 的 MIR：命中的两条是
  `ListGet { dst: 216, base: 5, index: 28 }` → `TextDisplay { dst: 217, src: 216 }`，
  而 216 的槽型是 **`Dyn`**（`ty=1`）——元素的动态值直接送进文本显示叶。
  其余 4 条 `TextDisplay` 的 src 都是 `ty=5`（文本），本来就能走。
- **归口**：`TextDisplay`（以及同族的 Dyn 消费点）需要"`Dyn` → 文本"的具名物化——
  运行期没有可直接用的帮助函数（`mn_coll_str_to_owned`/`mn_coll_str_copy` 都只认 `TEXT` 节点，
  `mn_coll_dyn_take` 要求精确的 4-word 类型描述符）。这与 **D-1097-24**（状态根 `dyn` 元素没有
  宿主值型）是同一个能力面：**dyn 元素的具名值型/读取桥**。
- **归口（合并）**：与 D-1097-24 一起由 [1175](archive/1175-ac-w2-dyn-state-and-text-readback.md) 处理（**已关闭 2026-12-02**：`mn_json_display` + `lower.rs` `MirType::Dyn` 臂交付，031-paint AC `--source` 实跑 `exit=0`，`engine=ac`、`errors=[]`）。
- **关闭条件**：031 越过该处并复验；有定向用例（dyn 元素读入文本叶）。

## D-1097-21 — 从借用的记录形参取 `str` 字段被 lowering 拒（**已关闭 2026-12-01：PLAN-1170 T-05 已修**）

- **现象**：WAVE2 p25 起 028-launcher 的首错为
  `palette_search.palette_rank: mn.unsupported.instruction: owned field extraction must use FieldMove`
  （`lower.rs` 的 `FieldGet` 臂）。源码是 `fn palette_rank(item PaletteCommand, query str)` 里的
  `let label = palette_ascii_lower(item.label)`——记录**形参**是借用视图，取它的 `str` 叶。
- **归口**：状态车道 `FieldGet` 对 `RecordView` 的 `Str` 叶——应发"借用读＋按值拷贝"（与 r69 给 owned `str` 局部
  补的 `Clone` 同族），而不是要求 `FieldMove`（形参不可移动）。
- **关闭条件**：028 越过该处并由 WAVE2 普查复验；有定向用例。
- **关闭记录（2026-12-01，PLAN-1097 r75 复核）**：**不是本计划修的**——PLAN-1170 T-05（master
  `0072d136d3`）已把该臂改成"读字段对 → `ac_rt_own_clone` → `replace_owned_text`"（代码注释即写
  "a Str field read that lands in an OWNED Str slot … is a fresh owned copy"），拒绝文案也随之改为
  "a Str field read must land in an owned Str or a StrView slot"。本轮把 worktree 合到该 master 后复跑
  WAVE2 107 输入，028 越过 `palette_rank`，首错前移到 `d___age_ev_on_Init` 的
  `PLAN-1167 T-01b2: str/record list elements need the owned-node bridge`（即 **D-1097-15 缺口 2**）。
  复验证据：`plan-artifacts/plan-1097/wave2-p30-107.json`（84/107，与 p25 逐页同一失败集合、无新增红）。
  定向用例由 1170 自己的车道用例承担；本计划不再另建。

## D-1097-22 — `av.text.case/1` 在 AC 状态车道被拒（**已关闭 2026-12-01 r75：PLAN-1097 T-03d 已修**）

- **现象**：D-1097-21 关闭后 028-launcher 的首错变为
  `mn.backend.lowering: d___age_ev_on_Init: av.text.case/1 instructions are outside the native profile`
  ——`.q.lower()` 在 handler 里。原 `StrUpper` 只有 `LowerMode::Language` 一支臂，`StrLower` 无臂，
  且文本运行时只有 `ac_rt_own_upper`、没有小写实现。
- **修法（auto-lang `48c7f5e4d3`）**：
  - 运行时：`ac_rt_own_lower`（与 upper 同 ABI 形状）；`case_table::lower_len`/`lower_into` 走
    `generated/lower_table.inc`（1488 条，按 **AV 自己的参考** `av-core/src/av.rs:6910`
    = `str::to_lowercase` 全 Unicode 扫描生成）；`generated/sigma_tables.inc` 由 **Final_Sigma 规则本身**
    反推 `Cased` / `Case_Ignorable` 两个属性集（不是抄 Unicode dump），因此 `ΟΔΟΣ`→`οδος`、`AΣΣ`→`aσς`。
  - lowering：`StrUpper`/`StrLower` 同时接纳 `LowerMode::Stateful`。
- **判别力**：`plan1170_t05_text::t03d_lowercase_full_unicode_sweep`（逐 scalar ＋ 22 个整串样本对
  `str::to_lowercase`，含畸形 UTF-8／短缓冲拒绝与 ASCII-only 负控）；
  `acmod_state_lane::the_case_instructions_lower_on_the_stateful_lane`（真 PE：`build_root` → 装载 →
  派发 → 读回模型 cell）。**双向实测**：撤掉 lowering 臂，该用例红在原始
  `av.text.case/1 instructions are outside the native profile`。
- **页级**：WAVE2 仍 84/107（无页转红、无页翻转）；028 再前移到 D-1097-15 缺口 2。
- **写实现时抓到的一个真缺陷（留作教训）**：首版只查"前面有 Cased"就判 final sigma，`AΣΣ` 会错成
  `aςς`；补上前向 `cased_follows` 才与 `str::to_lowercase` 对齐。这条是测试先红后修，不是事后推断。

## D-1097-14 — fn 局部列表的元素型未从循环/JSON 元素传播（**已关闭 2026-11-30 r63：合同边界**）

- **现象**：026-database 的 `var sl = []` + `for r in .customers { sl.push(r) }` 被动态空列表规则定成
  `List<Str>`，推送记录元素视图报 `source.view-escape`/`source.move-required`；029-photo-gallery 的
  `dlist.push({ name: d.name, … })`（`d` 来自 JSON `data.dirs`）同样缺元素型，报 `move-required`。
- **归口**：`infer_fn_list_locals`（auto-ui）的扩展——从 `for <v> in <list>` 的源列表元素型、以及
  JSON 行字段投影推断局部列表元素；不是新的运行时载体。
- **r62 试做结论**：循环来源 + 作用域推断可让 `sl.push(r)` 前移，但 026 的同名 `sl` 在 5 个 handler
  承载**不同列形状**，`.resRows` 等字面量列类型也不一致（`ResRow.col1` i32 vs Str）——正确模型是
  **动态/异构行列表（Dyn 元素）**，记录合成会制造新型错误；试验已回退。
- **关闭条件**：提供可读回的动态行列表载体（026/029），或按能力面/合同具名排除这两页。
- **关闭记录（2026-11-30 r63）**：[native-instance-state.md](../specs/auto-ac/native-instance-state.md) §8 已载明
  “`dyn`/`object` 列表元素与嵌套 `List`/变体元素仍无宿主值型（装载期具名拒）”。026/029 所需的是
  动态/异构行列表，正落在该既有边界内；两页登记为 AC W2 的**合同具名排除**（不计 PASS），
  D-1097-14 关闭，后续如需支持应另立动态行载体能力计划。

## D-1097-07 — `component-mir` 事件程序 `global.type`：全局读进异型槽位（**已关闭 2026-11-30**，PLAN-1097 T-03 修复 `470f36fd4`）

- **现象**：014-weather 与 024-charts 在包事件编译的 MIR 校验报 `Invalid { code: "global.type", message: "global read into a slot of another type" }`，无具名前端诊断。
- **归因**：派生项里对某 cell 的全局读与目标槽位类型不一致（疑似 f32/f64 或 record 叶子），属 lowering 侧形状错误而非门放宽面。
- **owner**：包事件 lowering（`acmod_state`/`lower` 的 GlobalGet 类型推导）。
- **关闭条件**：两页构建通过或给出带页面上下文的具名前端诊断；不得以放开校验关闭。
- **关闭记录**：根因是合成记录 `__age_p_hidden_record_App_0` 的两种身份（绑定器符号 vs 源名）导致
  cell 类型 `List<裸名>` 与注入槽位 `List<mangled>` 不等；包事件编译现对合并程序统一映射到绑定器符号
  并丢弃裸声明，`global.type` 2 页归零、014/024 前移到 `List` 载体（D-1166-01），107 输入通项集合不变。

## D-1148-01 — `legacy.cookbook.asynchronous.002_timeout` 的 AV 检查在 master 基线上即红（CLOSED，2026-12-17 PLAN-1370 复验）

- **2026-12-04 后继**：[PLAN-1226](1226-ace-av-and-fixed-gate-closure.md) T-02，与 D-1145-06 同例。

- **现象**：`case-av-language-parity` 中 `legacy.cookbook.asynchronous.002_timeout`（check `av`，`ac-av/language-source-run-v1`）FAIL：`completion[outcome] mismatch: expected "success", actual "diag (diag verify.type-mismatch)"`，stdout 期望 `Result: 89
` 实得空。
- **归因**：基面既有。基线 `c646dbf6c` 的组级运行与单条重放同为该值；PLAN-1148 未触及该用例及其路径（它不声明夹具、无 foreign provider）。该用例是语料 AV 视图在本基线上唯一的非环境 FAIL。
- **影响**：`cargo t case-av-language-parity` 的组横幅在 master 上恒为 FAIL（另有 torch 墙钟的 D-1129-04），只能靠按名对账判定回归。
- **owner**：AV 语言源 verify（类型不匹配）+ `async` cookbook 用例作者。
- **关闭条件**：定位 `verify.type-mismatch` 的具体类型与来源并修复（或确认用例期望需要更新并说明理由），该检查在 `case-av-language-parity` 转绿。
- **关闭记录（2026-12-17，PLAN-1370）**：同 D-1145-06 的原例已随 work-stage `case-av-language-parity`（`752 PASS / 348 SKIP / 0 FAIL / 0 ERROR`）转绿；`legacy.cookbook.asynchronous.002_timeout` 的 `av` 检查 `PASS 1420ms`，`outcome=success`、`channel=unit`、`stdout_b64=UmVzdWx0OiA4OQo=`（`Result: 89\n`）。原始作者期望未改，A2R 仍不声明该行。

## D-1148-02 — `corpus` 固定组的只读输入发现自身 panic，组无法进入执行（OPEN，2026-11-29 PLAN-1148 merge 门观测，基面既有）

- **现象**：`cargo t corpus` 在准备/发现阶段失败（`read-only input discovery failed: vm-cache-inputs`）：`tests::vm_file_tests::inventory_vm_cache_read_only`（`--ignored`）在 `crates/auto-lang/src/tests/vm_file_tests.rs:198` panic `vm entry 17_cffi/001_strlen: canonical VM case legacy.17_cffi.001_strlen.strlen is absent`，组内用例一条未跑。
- **归因**：基面既有。基线提交 `c646dbf6c` 上同一 panic；PLAN-1148 未触及 `17_cffi` 条目、迁移映射或 VM 缓存清单。另：冷 worktree 首次运行时该发现步骤先因测试二进制未构建报 `WinError 2`（`corpus` 组 `tools: []`，不自行准备 `auto-lang` 的 lib 测试二进制）。
- **影响**：`corpus` 组（VM/Cookbook/书稿完整语料）当前无法作为回归门使用。
- **owner**：VM 缓存输入清单（`vm_file_tests` inventory）与语言语料迁移映射的维护者。
- **关闭条件**：`inventory_vm_cache_read_only` 在 master 上通过（缺失条目补齐或从清单移除并说明），`cargo t corpus` 进入执行并给出逐用例结果。
- **用户裁定（2026-12-01）**：补 canonical 用例，保留映射。仓内有原 `crates/auto-lang/test/vm/17_cffi/001_strlen/strlen.case.ad`，映射已登记同一 ID；交语料维护方保留原 VM 检查与适用条件，顺查 `17_cffi` 相邻条目，最后复跑 `corpus` 与 `auto-lang`。

## D-1097-04 — 无 `model` 的静态组件进不了组件前门，AC 桌面缺"原中文函数"一腿（**已关闭 2026-11-29 r13**，PLAN-1097 T-02 登记）

- **现象**：`ace-hello-minimal`（Hello／`你好 Auto`）等无 `model` 字段的组件被 `compile_component_event_program` 以 `text source.age.component-shape: the component slice requires at least one `model` field to observe` 拒绝，`ac-native build-module` 无法为它们产出模块；W1 全量 107 页里 6 页同因。
- **归因**：组件前门要求至少一个可观测的 `model` 字段。AV 侧对这类源走静态面（`engine=None`），本就不执行业务；AC 侧没有对应的模块形态。
- **影响**：V-AC-DESKTOP 的"原 Hello／function 中文"一腿未交，`IF-1068-AC-DESKTOP` 未签（1097 Q-1097-05）。
- **owner**：AC 组件前门／模块构建（与 D-1097-01 可同计划）。
- **关闭条件**：无 `model` 的组件能构建出模块（init＋文本 thunk），在 AC 臂的真实窗口里读回可见文本，1097 T-02 据此签发收据。

**D-1097-04 关闭记录**：组件前门新增 AC 专用准入 `compile_component_event_program_allow_stateless`（同一前门与唯一 verify，只放宽"至少一个 `model`"；strict 入口与 AV 静态面行为不变），`acmod` 走放宽入口；`ac_node_desktop_runs_a_stateless_component_text_leaf` 与 `acmod_stateless_component_builds_and_reads_its_text` 绑定；真实窗口 Hello／`你好 Auto` 由机器码求值（auto-lang `d8f2eec80`／auto-ui `9546befe`）。

## D-1097-05 — AC 宿主臂的留档备注与未单测面（OPEN，2026-11-29 PLAN-1097/1161 复审留档）

- **内容**：① 编译器切片复审备注 R-1097-25..28（发布失败两条文案不准、`exists()` 把元数据错误当"不存在"、对应规范措辞）；② 宿主切片备注 H-1097-16（清扫里"跳过本进程暂存副本"的判断恒为假，无害）、H-09（进程退出不清实例副本，等下次其它进程清扫）、H-10（四条负控由联合断言判别、无故障注入）；③ `Tick` 拒装与循环体文本叶拒装两条只有代码路径、无夹具用例；④ 文本 thunk 的分配失败路径（`i32::MIN + code`）无用例；⑤ OWNER 的借用／owned 输入与权限撤销未在 AC 臂单测；⑥ 视图解析仍借道 AV 前门（`AceStateEngine::new`），类型信息（叶数、字段名、输入类型）取自 AV。
- **另**：文本运行库默认把资源诊断（`LIT id=`／`FREE id=`）打到进程 stdout（`ACE_NATIVE_RESOURCE_DIAGNOSTICS` 未设为 `0` 时）——与 D-1142-05 同一处探针；AC 臂的窗口进程会继承这些输出。
- **r13 追加**：I-1097-02（权限用例的撤权/重新准入是进程级全局状态，panic 在两者之间会污染同二进制后续用例——仓内既有约定，未加 drop 守卫）；I-1097-03（标量载荷只有引擎级驱动面：窗口输入一律铸 `Str` 载荷，尚无 `int` 载荷的产者）；`Str` 载荷与 `Str`/record 状态 cell 仍是具名拒（后者见 D-1097-01）。
- **owner**：AC 宿主臂（1097 T-02 收尾／D-1097-01 的计划）。
- **关闭条件**：①②各条逐条关闭或在规范里改写为已接受的残留；③④⑤各补一条用例；⑥ 做出"纯解析入口"的取舍并写进 `m2-ac-guest-host.md`。

## D-1144-01 — 直接 AC 原生车道的普通语言前端覆盖只有 21/625 行（OPEN，2026-11-29 PLAN-1144 T-02/T-03 实测登记）

- **2026-12-13 复核**。PLAN-1337 恢复 1124 CSV 和 C4 的 1079 溢出。直接 AC 530 项运行通过。34 个 D-1144-01、12 个 C1 仍有具名边界，原输入与诊断见 1337 V-09。另有 67 项为 Python 范围。

- **现象**：共享语料 `--target ac`（recipe `ac/mir-native-scalar-v1`）625 行实测：21 行通过（15 行真实 PE、6 行协议诊断拒绝），443 行在前端 parse/surface 面被拒（`source.syntax`/`source.unsupported`/`source.lex`/`source.fstr-syntax`/`source.entry-order`，`D-1144-C1`，含 collections-source 行实测 `source.syntax`），36 行在 Resolve/Typecheck/Verify/Bind 面或诊断码上 与 AV 参考判定分歧（`D-1144-C2`，含 3 条 `code` 分歧；含 `while`/`for-in` 的 41 例「function return type annotation ... required」、泛型/枚举/`task`/属性族）。
- **归因**：MN 标量事实面（`compile_scalar_source_product`）的前端宽度远窄于 AV 语言车道所用的 CST Auto 前端（`ace_core::source::cst` + packages）；`native/src/driver.rs` 的升级阶梯只对 profile-surface 拒绝（`source.unsupported`@Text）升级，纯语法拒绝在标量面终态。**已试并回退**：把 `incremental.rs::whole_module_units` 接到 `driver::compile_escalating` 阶梯，519 行无一条改变（语法拒绝不升级；828 warm 会话仍走标量门），按"无实测收益的改动不入库"回退。
- **影响**：直接 AC 对普通语言语料的能力即 21 行（15 真实 PE + 6 诊断拒绝）；`case-ac-language-parity` 的门绿灯由 604 条具名 skip 维持，真实覆盖不能据此高估。
- **owner**：PLAN-1068（消费方台账）；根因归属 CST Auto 前端→Typed MIR→原生 的桥接设计（若成立，应另立 L2 设计文档再拆计划）。
- **关闭条件**：要么把普通语言源的 CST 前端产物接到 `ace-native` 的原生链路，要么按语言族（泛型 1088/枚举 1083/异步 1090/属性 1091-1092/所有权 1086/动态 1084）逐族在标量面补齐并由各 owner 交证据；每关闭一族，对应 `D-1144-C1/C2` 行的 `#ignore` 移除、行转 PASS。
- **PARTIAL（2026-11-30 PLAN-1163 T-03）**：CST 语言前端已接到原生链路（`ac/mir-native-language-v1`，规范 [auto-ac/language-native-lane.md](../specs/auto-ac/language-native-lane.md)），直接 AC 从 21 行扩到 **264 PASS**（445 条单文件正例探针 260 条真实 PE exit 对齐，其余族级具名）。剩余具名族清单与两列计数见 PLAN-1163 §8 T-03 结果与规范 §4：`mn.invoke` 错误展开 17 行（owner 后续计划/1068）、调度族 34 行（独立调度臂）、closures List/Variant 17、frontend 78、float 打印/FieldMove/ListFieldView/text.scan 等 instruction 码；FFI/auto-script（PLAN-1164）。本债仍 OPEN，关闭条件收缩为上述具名族逐族清零或按已接受差异记档。
- **生产 owner 补充（2026-11-30）**：1068 为**验收** owner（缺实现时回退生产计划）；原生后端语义族（A 类约 102 行：调度 33、`mn.invoke` 17、closures+容器 21、其余指令/类型 31）由 **PLAN-1170** 承接（`docs/plans/1170-ac-native-semantic-families.md`）；frontend/packages 面（B 类 78 + E 类约 128）待审计立项，保留 **PLAN-1171** 编号；N1/N3/F1（D 类 44）归 PLAN-1164。
- **PARTIAL（2026-12-01 PLAN-1170）**：原生后端语义族已接线——直接 AC 视图 **337 RUN / 286 SKIP**（1163 为 264 / 359，本计划翻转 73 行：调度 21、闭包容器/方法单元/文本/字段/float 28、错误展开 24）。族表见 [language-native-lane.md](../specs/auto-ac/language-native-lane.md) §4，决策见 [Design 68](../design/68-ac-native-scheduler-and-unwind.md)。**交 PLAN-1164（面域）**：N1 auto-script（含 5 条曾被判`mn.unsupported.param` 的行，实为 auto-script 源）、N3 文本返回值观测（`legacy.14_borrow.*` 的 `Dyn entry has no i32 descriptor` 10 行与 `collections-observation`）、F1 FFI 16 行、运行期 trap 观测（8 行 `D-1144-04`，原生 exit 70 对 AV 的 run 阶段 trap 种类）。**交前端面计划（1171，待立）**：`mn.unsupported.frontend` 约 178 行（`source.undefined`、CTE、nested-fn、nil-op 等）与 packages/多文件行。**仍归原生后端（本计划具名边界，规范 `native-scheduler-and-unwind.md` §4）**：future/deferred/detach 15 行、singleton 1、RecordView 形参 1、未回复 ask 1、closures 车道 owned 元素 place 7、`Dyn(List)` 动态下标 5、`mir.profile-type` 1、`D-1163-02` 五行及同类生成器 3 行。

## D-1144-02 — 脚本形态主体在原生面缺尾部返回（OPEN，2026-11-29 PLAN-1144 T-03 实测登记）

- **现象**：`D-1144-C3` 8 行（如 `legacy.03_variables.001_var`＝`var a = 1\na+2`、`legacy.04_control_flow.001_if_true`＝`if true { 1 } else { 2 }`、`plans.add` 断言内嵌 `return` 的 `av.parity.1080.named-args-reordered`）在原生面报 `Verify/verify.no-return-path: body b_main has no return path`。
- **归因**：`check_entry_matrix`（脚本尾→`return`）只在 `is_entry_unit()` 面执行，`normalize_aggregates_bodies`（脚本尾/尾 if）只在 `is_aggregates()` 面执行；标量面两者都不跑，故尾部表达式停留在 `ExprStmt`，HIR 验证器按合同拒绝。同源在 AV 面（CST/aggregates 面）全绿。
- **影响**：脚本式（无 `fn main` 声明）普通源在直接 AC 面全部不可用；声明式 `fn main() int { return ... }` 不受影响（21 行通过里含显式 `return` 例）。
- **owner**：标量事实面入口与 `resolve` 入口矩阵（PLAN-1068 跟踪；若与 D-1144-01 同一桥接一并解决）。
- **关闭条件**：标量面为脚本主体产出与 `is_entry_unit` 同形的尾 `return`（或该面显式拒绝脚本形态并给 `source.*` 具名诊断），8 行转 PASS 或转具名不适用。
- **CLOSED（2026-11-30 PLAN-1163 T-03）**：语言车道由 CST 语言前端归一化脚本形态（`normalize_script_if`/尾 return），该条具名的脚本尾返回形状（`legacy.03_variables.*`、控制流脚本、`av.parity.1080.named-args-reordered` 等）经 `ac/mir-native-language-v1` 真实 PE exit 与 oracle 一致并按行更新 `ac-direct` 块；标量 recipe 保留为独立入口。

## D-1144-03 — 直接 AC 运行期观测与声明 oracle 分歧 5 行（OPEN，2026-11-29 PLAN-1144 T-02 实测登记）

- **现象**：`D-1144-C4` 5 行：`av.parity.1079.overflow-is-not-wrap` 以 `Some(70)`（trap 出口）、`av.parity.1088.local-record-missing`/`spec-default-ambiguity` 以 `Some(42)/Some(1)` 结束而声明为拒绝；`av.parity.1083.nested-is-shadowing` 与 `av.parity.1087.lazy-defaults` 报 `mn.resource.collections-blob: source has 0 bytes`。另有 3 条同批实测的诊断码分歧（`source.undefined`/`source.syntax`）归入 `C2`/D-1144-01。
- **归因**：逐行为候选（trap 出口约定、collections 资源观测的空源事实）；未逐条定根因，仅冻结实测。
- **影响**：这 5 行的 AC 义务暂不可判真伪，行保留且 `#ignore` 具名。
- **owner**：PLAN-1068（trap 出口与资源观测的判定约定）。
- **关闭条件**：逐行复跑给出与声明 oracle 一致的结果（修实现或按 1067/1096 的既有判定更新该行的独立预期并说明理由），`#ignore` 移除。
- **PARTIAL（2026-11-30 PLAN-1163 T-03）**：语言车道下 `av.parity.1083.nested-is-shadowing` 与 `av.parity.1087.lazy-defaults` 已转 PASS（行块更新）；其余 3 行（`1079.overflow-is-not-wrap`、`1088.local-record-missing`、`1088.spec-default-ambiguity`）仍与声明 oracle 分歧，保留 `#ignore` 待后续计划。

## D-1144-04 — 外部 provider 绑定、节点 CPU oracle、文本/对象返回值在标量 AC profile 无观测出口（OPEN，2026-11-29 PLAN-1144 T-02/T-04 登记）

- **现象**：`D-1144-F1` 72 行（FFI 家族，`foreign: { kind, provider }` 的 AV 来源）与 `D-1144-F3` 1 行（`nodes` 视图文本 CPU oracle）在 `ac/mir-native-scalar-v1` 上没有对应观测面：标量 recipe 不链接 prepared provider（两族都**保留**各自 Case 的 AV exit 或 stage+code 预期）。另有 18 行 `D-1144-N3`（`channel: text|object` + `result` 文本返回值）判不适用——文本返回值没有进程出口，行内不声明 oracle，owner PLAN-1144（能力取舍）。
- **归因**：profile 能力边界（PLAN-1093 foreign 绑定与 AV 的 prepared provider 属 AV/ABI 面；文本入口值需 console 出口）。
- **影响**：FFI/节点族按缺口保行（owner PLAN-1068），文本返回值族按不适用保行（owner PLAN-1144），均不影响 AV/ABI 各自的门；如产品需要 AC 侧观测文本返回值/FFI，需先立 profile 能力，再补行。
- **owner**：PLAN-1068（能力取舍）；FFI 面原 owner 为 PLAN-1093/ABI 线。
- **关闭条件**：要么标量 recipe 声明并实现相应能力（foreign provider 链接、文本返回值出口、节点视图观测）后逐行转 PASS；要么在 `docs/specs/auto-ac/` 里把该族记为不带 AC 义务的不适用面，行保留 `#ignore` 但 issue 转为已裁定。

## D-1163-01 — 共享前端 `agg_lower` 在一条语料源上算术溢出 panic（CLOSED，2026-11-30 PLAN-1163 T-03 修复）

- **现象**：`av.parity.1089.close-finally-once`（`crates/auto-lang/test/cases/language/14_generators/yield-close.case.ad`）经语言前端 + `lower_checked_auto_language` 时在 `experimental/ace/crates/core/src/source/agg_lower.rs:1463` panic：`attempt to add with overflow`。探针按计划捕获为 `stop=panic`，未中断矩阵（623 行中 1 行）。
- **归因**：前端/lowering 的某个字节偏移或长度累加在 debug 构建下溢出；不是方言拒绝路径（契约要求诊断而非 panic）。AV 车道走同源代码，若命中同一形状会以 worker panic/捕获形态暴露。
- **影响**：该行的直接 AC 覆盖不可判定；同一族（生成器 finally）其他行不受影响（矩阵其余 622 行正常）。
- **owner**：共享前端 aggregates lowering（`ace-core` 的 `agg_lower`）；PLAN-1163 的 T-03 前置修复。
- **关闭条件**：该源经语言前端得到诊断或成功编译（无 panic），并在 `ace-core` 侧补一条固定溢出形状的负向单测；矩阵该行 stop 转为 `none`/`frontend`。
- **关闭记录（2026-11-30）**：根因是恢复哨兵未在表达式遍历中跳过——`offset_step_locals_expr` 对 `ReadLocal`/`VariantGuardTest`/`VariantProject`/`BorrowMut` 的局部引用无条件加偏移，遇到 `source.undefined` 恢复节点的 `usize::MAX` 溢出。修复按语句遍历同规则跳过哨兵（`experimental/ace/crates/core/src/source/agg_lower.rs`，PLAN-1163 T-03）。实证：该源现于前端返回 `bind/source.nested-fn-no-capture` 诊断（worker 不再 panic）；`source::resolve::agg_lower::tests::error_recovery_sentinel_survives_the_expr_offset_step` 与 `an_ordinary_local_still_shifts` 两条单测固化溢出面与正常偏移。

## D-1170-01 — collections 运行时 `prepare` 只有进程内互斥，冷 target 下多进程 nextest 会竞争（OPEN，2026-12-01 PLAN-1170 T-07 复审发现）

- **现象**：`native/src/collections_runtime.rs::prepare` 用进程内 `Mutex` 串行化「删旧库 → cargo 构建 → 写身份戳」；
  nextest 每个测试各一个进程，冷 target 下多个进程同时走到「身份戳过期」分支，一个在构建、另一个 `remove_file`
  碰到链接器占用的文件，报 `Infra("collections runtime: 拒绝访问。 (os error 5)")`。PLAN-1170 的
  `lang_error_t03_1170::catch_a_callee_fail_delivers_the_message` 冷跑时复现一次，热跑与预置路径
  （`fixed-tests.py --prepare-only`）不受影响。
- **影响**：仅冷构建目录下的 nextest 首轮可能出一条环境红；不影响固定组与真实运行结果。
- **owner**：`ace-native` 的 `collections_runtime.rs`；`sched_runtime.rs::prepare` 已有跨进程锁
  （`CrossProcessLock`，创建-重试-偷陈旧锁）可直接照搬。
- **关闭条件**：`prepare` 持跨进程文件锁后再做哈希/重建/删除，并有测试钉住两个进程并发冷准备。

## D-1163-02 — 原五条正例在语言原生车道以 trap(70) 结束而 AV 车道返回 42（CLOSED，2026-12-18；五行逐条复证，PLAN-1364/1371/1372）

- **现象**：`av.parity.1084.boxed-nil-arithmetic-script-catch`、`av.parity.1089.owned-list-items`、`av.parity.1089.payload-owner-early-stop`、`av.parity.1088.dispatch-owned-multiple-methods`（T-02）以及 `av.parity.1089.cancel-during-suspension`（T-03 新进入可执行面后暴露，分配器路径）经 `ac/mir-native-language-v1` 真实 PE 退出 70（trap），而同源 AV 车道给出 42。五行因此未翻转，保留具名缺口（原 `D-1144-C2`）。
- **归因**：语言 lowering 产出的 MIR 在这四条形状上让原生后端选择 trap 分支（未逐条定根因：空值算术、owned 列表元素、早期停止的 owner、多重方法派发各一）。**不是**前端/食谱问题（同样源在前端通过并以 exit 70 结束），归后端/运行期语义分歧。
- **影响**：5 行覆盖暂不可判真；不影响其余 260 条已转 PASS 行与 AV 车道（AV 视图 620 PASS 与 3 条具名基面红不变）。
- **owner**：`ace-lowering` 的 auto-language 分支与 `ace-native` 的 trap 选择；**PLAN-1170 T-05** 负责 AV 等价判定（修或按已接受差异记档），验收 owner 1068。
- **关闭条件**：五条逐一给出 AV 等价结果（42）或明确记录为已接受的原生语义差异（并更新该行独立预期与原因），`#ignore` 移除或有理由保留。

- **PLAN-1170 T-05 裁定（2026-11-30，记档，仍 OPEN）**：五行都**不是**出口码分歧，而是原生表示缺陷，
  PLAN-1170 的错误展开（失败值 + 显式分支，`Invoke`/`Raise`/`LangFail`）够不到：四行在生成器/变体状态上
  投影已 move 的载荷或判别式不符，collections 运行时以 `MN-COLL-TRAP code=24` 拒绝；
  `boxed-nil-arithmetic-script-catch` 在 boxed 脚本值的 nil 算术上以 code=30 拒绝，先于任何 handler。
  AV 均以 42 完成。五行保留 `#ignore`，`skip-reason` 已改为实测码。修复归属生成器/变体状态表示的 owner
  （`ace-native` collections 车道与 `ace-collections-runtime`），关闭条件不变。

- **PLAN-1364 V-05 复核（2026-12-17，分派行关闭，总债仍 OPEN）**：`av.parity.1088.dispatch-owned-multiple-methods` 在干净基线 `5a6f479f5c` 的 `prepare` manifest 上以 `ac/mir-native-language-v1` 实跑，`mn-probe-receipt.json` 的 `exit_code` 为 42（AV 同源实测 42，A2R `value:42`），不是原记 trap(70)。该行作者检查早已无 `#ignore`，现由真实 PE 复证；本次只关闭 D-1163-02 的多重方法分派这一行，不改其余四行（`1084.boxed-nil-arithmetic-script-catch`、`1089.owned-list-items`、`1089.payload-owner-early-stop`、`1089.cancel-during-suspension`）的 OPEN 状态，也不关闭整笔 D-1144-01。`filter-order-calls`（`mn.unsupported.place: place element must be Copy (i32/bool)`）和 `dispatch-borrowed-implementation`（`mn.admit.runtime-value`）仍按原具名原因 SKIP，无放宽。复核收据见 [PLAN-1364 §9](../plans/archive/1364-m3-generic-constraint-composition.md#9-复审记录）。

- **PLAN-1371 V-02 复核（2026-12-17，关闭三条 1089 行，总债只余 1084 归 1372）**：在 `plan-1371-dev` / `939463bb4a` 的 prepared 语言套件上，`av.parity.1089.owned-list-items`、`av.parity.1089.payload-owner-early-stop`、`av.parity.1089.cancel-during-suspension` 的 AV 均得到 42（AV receipt `step.value=42`），A2R 实产 exe stdout 均为 `value:42`（cancel 例前两行为 `twenty`、`twenty-two`，随后 `value:42`），直接 AC 的 `mn-probe-receipt.json` 原始 PE `exit_code=42`。AC 三例 `MN-COLL` 分别 `live=0 allocs/frees=28/28`、`31/31`、`19/19`，`arena_live=0 invalid=0`；三例契约 oracle 及实际产物身份见 `round-03/probe-summary.json`（清理前保留）。因此关闭这三行，不关闭 `1084.boxed-nil-arithmetic-script-catch`，也不关闭 D-1144-01 整笔；独立复审应重跑或核对上述回执。详细复跑见 [PLAN-1371 §9](../plans/archive/1371-m3-generator-ownership-and-close.md#9-复审记录)。

- **PLAN-1372 V-03 复核（2026-12-18，关闭 1084 脚本行，整笔关闭）**：`av.parity.1084.boxed-nil-arithmetic-script-catch` 的原始脚本在 `plan-1372-dev` 的 `case-ac-language-parity` 工具上以 `ac/mir-native-language-v1` 实跑，原始 PE `exit_code=42`（`mn-probe-receipt.json`；`mir-lowering=7`；`MN-COLL live=0 allocs=12 frees=12 invalid=0`；stderr 无 `MN-LANG-ERROR`）；将 catch 比较中的 `'NoneType'` 改一字符为 `'Nonetype'` 的同源变异程序得原始退出 0，AV、A2PY、A2R 的同源变异对照也各为 0。结合 PLAN-1364 关闭 1088 行、PLAN-1371 关闭三条 1089 行，D-1163-02 五行全部关闭；不关闭整笔 D-1144-01。详见 [PLAN-1372 §9](archive/1372-m3-error-unwind-and-writeback.md#9-复审记录)。

## D-1371-01 — `close-finally-once` 在直接 AC 仍受单文件入口与生成器写全局的双层边界阻挡（OPEN，2026-12-17 PLAN-1371 T-04 复证）

- **现象**：公有行的 `av.parity.1089.close-finally-once` `ac-direct` 保留 `SKIP`（`source.nested-fn-no-capture: nested fn __nested_main_values cannot capture outer local closed`）。在 `plan-artifacts/plan-1371/auto-lang/scratch-close/` 隔离套件把该 `ac-direct` 行从 skip 改为活行 recipe `ac/mir-native-language-v1` 并去掉 `#ignore`/skip 元数据（Auto 源字节不改）后，原全局输入实测 `mn.unsupported.frontend`，而把全局计数器换成显式 `List<int>` 事件表的同形生成器 FINALLY 对照原始 PE 退出 42；`borrow-crosses-yield` 仍在直接 AC 为具名 `source.generator-borrow-param` PASS。
- **归因**：直接 AC 的 `ac_mn` 在单文件且 probe 未声明 `ac.source.modules.packages/v1` 时不发送 `project`，worker 走 `request_language_with` 的单源 `compile_language_source`；该入口把顶层 `var closed = 0` 作为脚本主体起点，其后的 `fn values` 成为脚本内的嵌套函数，不能捕获脚本局部。隔离对照加上包能力后走 `compile_language_project`，绑定层通过，但原生运行以 `mn.trap.global-moved` 结束；因此只改路由仍不足，必须同时处理标量模块全局引用被生成器 finally 重写后的原生表示。
- **影响**：该公共行仍是直接 AC 覆盖缺口，分母不改；三条 `D-1163-02` 生成器正例已独立关闭，不把本行算作那三行回归。扩大直接 AC 全局捕获范围需前端与原生负责人确认（PLAN-1371 §10），现有 AV/A2R/A2PY 行继续运行。
- **owner / 交接**：前端/原生语言入口 owner；`PLAN-1375` 复核该 SKIP 的身份与处置，修实现时先核 `ac_mn.rs` 的 project 选择、单源脚本投影及 `mn.trap.global-moved` 两条路径。
- **关闭条件**：原输入不经改写即可在直接 AC 真实 PE 返回与 AV 相同的 42（或按获准契约给出具名拒绝），显式事件表与借用拒绝对照保持通过，同时更新该行 `SKIP`/分母及复审记录。
- **PLAN-1375 T-03 复核（2026-12-18，仍 OPEN）**：W3 inventory 中该行仍是 `ac/mir-native-scalar-v1` 具名 `source.nested-fn-no-capture` SKIP，属 13 个模块 AC skip 之外的另一条（不计入 69 格），未擅改为批准差异、未重跑改写后的隔离套件；保留 [D-1371-01 的隔离复核](../plans/archive/1371-m3-generator-ownership-and-close.md#9-复审记录) 作为复现入口，待前端/原生负责人修后按原输入重验。

## D-1100-G2-AV-01 — platformer-2d 完整 G2 玩法面在 AGE 受检前门/AV 服务之外（OPEN，2026-11-29 PLAN-1100 merge 登记）

- **现象**：原游戏源（PLAN-032 `components2d` 方言）不能开为 AV 会话：`components2d { audio/cue/hud/trigger/patrol/atlas }` 块、`character2d`/`solid2d`/`camera2d`、带载荷 `Life.Tick(dt)`、`input.snapshot()`、`refs.*.move_and_slide/grounded` 语法拒；动态 `visible`/参数化 `position` 拒 `source.age.scene-value`。PLAN-1100 按用户裁定（DEC-1100-01）只交有界适用集（根回合状态机、HUD 文本、Hero 跳闸/朝向/姿态纯逻辑、场景冻结值）。G2-01 位移/释放停止、G2-02 物理跳、G2-03 碰撞、G2-05 巡逻/触敌、G2-07 相机、G2-09 音频与音画预算、终局 fresh Enter 新 Run 均未交。
- **归因**：受检前门无 `components2d` 块与游戏场景元素；AV 宿主端口仅 `render2d.spawn`/`age.input.space.v1`/`age.query2d.*`/`age.tick.dt.v1` 五个 op，无物理/输入快照/对象/音频服务。非 PLAN-1100 引入。
- **owner**：图形能力线（AutoUI 099–102 后续场景扩展 + AGE 前门）与 UI058/981 宿主端口线后继。
- **关闭条件**：前门接纳上述元素/服务后，以原源（或逐行等价迁移）在 AV 车道逐项过 G2-01..09，且原 `checks/platformer_runtime.rs` 的断言在 AV 车道可派发；届时 PLAN-1100 的 P-01..08 在规范 §13 撤销。

## D-1100-G2-AV-02 — 含 `emit` 的 relay handler 在 AV 场景重放车道不可派发（OPEN，2026-11-29 PLAN-1100 merge 登记）

- **现象**：Shard `Grab`、Gate `Touch`、Brink `Plummet`、Crawler `Wound` 的 handler 体带 `emit`（宿主通道通知）；定向派发被 `source.age.component-unsupported` 拒（场景重放车道无宿主，不得跑部分体/丢通知——正确的 fail-closed）。因此三币一次性收集的状态轨迹与 relay 到根的运行真值在 AV 观察面未交；根状态机以宿主定向事件直接驱动验收。
- **归因**：relay 的执行需要宿主通知车道；PLAN-1106 component event sessions 车道对该形状亦不可达（复审代理实测：带模型字段或视图字面量的 handler 被拒）。
- **owner**：组件事件/宿主通知车道（PLAN-1106 线）。
- **关闭条件**：上述四个 handler 在 AV 宿主车道可派发，且 relay 到根的状态轨迹（coins +1、Won/Failed）可观察并有永久用例。

## D-1100-G2-AV-03 — driver 冻结 SDK 身份早于块形载荷 handler，platformer-2d 闭包不能开为 driver AV 会话（OPEN，2026-11-29 PLAN-1100 merge 登记）

- **现象**：auto-ui driver `.sdk-source` = 681 基座 + 1435 overlay @ auto-lang `0a167f611`（`prepare_sdk --verify-only`/`verify_overlay` PASS）。该身份上 `on { .Msg(ph) -> {…} }` 块形载荷 handler、`emit`、嵌套 `if` handler、括号文本绑定、指令形 `Life.Tick` 内调 helper 全部拒；游戏迁移闭包在 `AgeSession::open_modules` 上报 `source.syntax: expected fn, found node`。故游戏闭包的热更新/坏编辑保旧/关闭回收/保存-SaveAs-搬迁/仓外 AV 冷包均未验证（通用端口纪律按身份复用 PLAN-1075/1099 的用例）。
- **归因**：与 `D-1099-MIXED-AV-04` 同源（基座快照早于 981 B-W1 刀）；另 PLAN-1100 的 `mesh2d.circle` lowering 修复也晚于该 overlay。
- **owner**：978 SDK + AG 冻结线。
- **关闭条件**：driver SDK 刷新到含块形载荷 handler 与 circle lowering 修复的 auto-lang 提交后，platformer-2d 闭包经 `AgeSession::open_modules` 开会话，并通过热更新/坏编辑保旧/未名模块拒/关闭回收用例。
## D-1101-G3-AV-01 — platformer-3d 的 3D 服务调用/组件块/场景元素语义在 AGE 受检前门与 AV 宿主端口之外（OPEN，2026-11-30 PLAN-1101 merge 登记）

- **现象**：原 `games/platformer-3d/src`（PLAN-035 `components-3d-audio-hud` 方言）在受检前门整拒。逐构造（PLAN-1101 §9 T-01 ④）：`input.pressed/held`、`camera3d.forward_x/forward_z/right_x/right_z/yaw`、`refs.body.move3d/grounded/pose`、`sfx.play`、`round.request`、`clips.*`、`events.snapshot/phase/pair/source`、`objects.despawn_batch`、`spawn`/`bind` 全部语法拒；`character3d`/`object3d`/`camera3d`/`objects3d`/`triggers`/`presentation3d { audio/cue/hud }` 块语法拒；`cylinder3d { solid: true }` 拒 `source.age.scene-attr`；`position: (.cx, …)`/`visible: .alive` 动态绑定拒 `source.age.scene-value`；带载荷 `Life.Tick(dt)` 与块形 `Life.*` 拒。AV 宿主端口现有 typed op 仅 5 个 2D op（`render2d.spawn`、`age.input.space.v1`、`age.query2d.sweep/segment.v1`、`age.tick.dt.v1`），无 3D 物理/相机/输入快照/对象生命周期/动画/音频/回合 op。
- **影响**：G3-01 的相机相对位移与真实运动、G3-02 物理跳/落地/平台碰撞、G3-03 平台墙顶地与危险/坑的真实触发、G3-04 触发快照消费/整批销毁/一次性收集、G3-06 跟随相机环绕缩放、G3-08 音效 cue、G3-05 的 Enter 新局与根→Player Tick 连锁，在 AV 车道均未交；§6「断开纹理或误投相机控制必须被捕获」无可达判别面。PLAN-1101 的 22 例只交根状态机、HUD 文本、静态场景行与 Player 纯逻辑（字段替身）。
- **归因**：与 `D-1100-G2-AV-01`（2D 同因）同源；3D 另缺场景元素语义与 Model3D 观察（见 D-1101-G3-AV-04）。
- **owner**：AV 宿主端口线后继（UI058/981）+ 图形能力线（AutoUI 099–102 后续场景扩展）+ ACE 前门组件块（`components3d` 类块无 owner）。
- **关闭条件**：上述服务在 AV 宿主车道可调用、3D 组件块过受检前门、`solid`/动态场景绑定可定型，且 G3-01..03/06/08 的真实行为有永久用例（原 `verify_game3d.py` 的相机/地墙顶反例可区分）。

## D-1101-G3-AV-02 — 父→子实例定向调用在 AV 观察车道不可派发（OPEN，2026-11-30 PLAN-1101 merge 登记）

- **现象**：块形 handler 里的 `hero.Frozen()` / `hero.Ended()`（原根对 Player 的终局冻结）过受检前门，但定向派发该 handler 被 `source.age.component-unsupported` 拒（实例调用使 handler 带出受检脚本域，不跑部分体）；指令形 handler 里同一调用被语法拒。
- **影响**：根的终局冻结只交根状态机；Player 侧 `Frozen`/`Ended` 单独派发验证，二者在 AV 车道不连通；原 `hero.Move(dt)`（根每 tick 先轮询）不可表达。
- **归因**：与 `D-1100-G2-AV-02`（含 `emit` 的 relay handler 不可派发）同属场景重放车道无宿主通知/调用面。
- **owner**：组件事件/宿主通知车道（PLAN-1106 线）。
- **关闭条件**：父→子实例调用在 AV 宿主车道可派发，且「根终局 ⇒ Player `ended=1`、Tick 不再推进」有永久用例。

## D-1101-G3-AV-03 — driver 冻结 SDK 身份未刷新，platformer-3d 闭包的 driver 会话格未验证（OPEN，2026-11-30 PLAN-1101 merge 登记）

- **现象**：PLAN-1101 的迁移闭包在 driver `AgeSession` 上能否开、热更新/坏编辑保旧/Run-Stop 归零/保存-SaveAs-搬迁/仓外 AV 冷包均**未实测**（本计划未建 auto-ui worktree）。auto-ui 主检出 `9546befe` 与 PLAN-1100 记录同一提交，SDK 基座未刷新。
- **归因**：`D-1100-G2-AV-03` / `D-1099-MIXED-AV-04` 同源。不引 1100 的 2D 结论冒认 3D。
- **owner**：978 SDK + AG 冻结线。
- **关闭条件**：driver SDK 刷新后，platformer-3d 迁移闭包经 `AgeSession::open_modules` 开会话，并通过热更新/坏编辑保旧/未名模块拒/关闭回收用例。

## D-1101-G3-AV-04 — Model3D 在 AV 观察车道不可观察；动画/纹理 GLB 构造器未知（OPEN，2026-11-30 PLAN-1101 merge 登记）

- **现象**：任何使用 `model3d.glb("…")` 的闭包编译通过，但 `observe_age_package` 报 `lower.intrinsic: intrinsics are outside the av.owned/1 first cut`；`animated3d.glb` / `textured3d.glb` 被 `source.module-let-inference` 拒（未知资源服务）。
- **影响**：G3-07（低模可识别、外部纹理 URI 闭包、idle/walk/jump 动画）在 AV 车道未交。
- **owner**：ACE 资源服务表 + ace-lowering AV 车道（无 owner）。
- **关闭条件**：静态 `model3d` 叶与动画/纹理 GLB 资源在 AV 车道可观察（身份 = 内容哈希），「断开纹理」有具名拒用例。

## D-1101-G3-AV-05 — AV 观察面的三处小缺口（OPEN，2026-11-30 PLAN-1101 merge 登记，债务候选）

- **绑定字面文本叶不随状态变**：`text "x" (text: .field)` 在 `observe_age_package` 只产出字面量（描述面 `AgePackageText.references == []`），字段变化后 `instance_texts` 不变；`text helper(field) {}` 则随状态变。PLAN-1100/1101 夹具仅以其满足「有 model 字段须有文本叶」的准入。owner：ace-core 文本叶投影 / ace-av 观察面。
- **场景实例行逗号分隔多属性的诊断错位**：`Coin ca { px: 4.0, py: 1.0 }` 被报 `source.age.view-exit: the view exit is declared twice`（真实原因 = 文法只接受换行分隔）。owner：ace-core CST 投影（`cst/project.rs` 场景成员 alt 的错误恢复）。
- **关闭条件**：绑定文本叶随状态变并有永久用例；逗号分隔多属性实例行要么接受、要么给出指向该行的具名诊断。

## D-1165-01 — 宿主未接 record cell 的读回（OPEN，2026-11-30 PLAN-1165 T-05 登记）

- **现象**：根模式引擎的 `read_all` 只把 4/8 标量与 16 的 `str` 映射成 `AceStateValue`；record cell 在
  `load_from` 阶段被拒（`state cell ... has no host read-back in root mode`）。模块车道与探针已支持 record。
- **影响**：带 record model 字段的页面不能在宿主臂上装载；当前 002/001 页无此形状。
- **owner**：AutoUI AC 引擎（`AceStateValue` 需 record 变体或按字段展开）+ AutoLang record 读回契约。
- **关闭条件**：023 真页（D-1097-03 包面）或任一 record 页在宿主臂装载并读回至少一个 record 字段。

## D-1165-02 — 嵌套 record 字段写与 `GlobalTake` 端到端负控（OPEN，2026-11-30 PLAN-1165 T-04/T-07 登记）

- **现象**：`.user.name = …` 被 AGE 视图投影拒（`source.age.structure: expected spacer ...`）；探针改用整
  record 赋值。`GlobalTake` 的唯一产者是包访问器 `.move()`，其 take-then-fail 端到端用例未落地（lowering
  与准入已实现）。
- **影响**：023 类按字段改 record 的页面需换成整值赋值或等包面接线。
- **owner**：AGE 组件前门（嵌套字段写的处理器重写）＋ 包导入面（D-1097-03）。
- **关闭条件**：嵌套字段写能构建；`GlobalTake` 有产者且 take-then-fail 双释放为 0 的用例。

## D-1165-03 — 所有权计数只在非门禁探针轨迹里（OPEN，2026-11-30 PLAN-1165 复审 R2-F5 登记）

- **现象**：`invalid_frees`/`live_bytes` 属模块静态链接的文本运行时，测试进程无法读取；固定组用例只断言
  值与隔离，漏/双释放不会让门禁转红。现有证据是 `examples/acmod_*_probe` 的 stderr `LIT`/`FREE` 配对。
- **影响**：AC-02/AC-05 的"恰释放一次"判据没有自动化门禁。
- **owner**：ace-native 测试面（可加 `acmod.state.summary` 导出或测试专用入口）。
- **关闭条件**：固定组用例能读取并断言 `invalid_frees == 0`、`live` 回到基线。

## D-1165-04 — 单源两实例无法制造"仅一个 init 失败"（OPEN，2026-11-30 复审 R2-m4 登记）

- **现象**：INITFAIL 宿主用例两个实例同时失败，缺"成功兄弟不变"的见证；根模式无按实例的失败注入通道。
- **owner**：ace-native 故障注入（如 `ac_rt_fail_nth_alloc` 的宿主可见入口）或设计一个新的具名注入点。
- **关闭条件**：能构造"i0 init 成功、i1 init 失败"的用例并断言 i0 轨迹不变。

## D-1165-05 — delay-import 符号在装载器的解析面（OPEN，2026-11-30 复审 R2-m5/m11 登记）

- **现象**：`PeImage::delay_import_symbols` 按 PE32+/8 字节 INT 解析并对 VA-based 表 fail-closed；无
  fixture/负控。符号审计已并入 `PeSummary.imports`，但解析面未测试。
- **owner**：ace-native 装载器测试（构造最小 delay-import 表 fixture）。
- **关闭条件**：有 delay-import fixture（含 VA-based 拒绝）与符号审计命中的用例。

## D-1165-06 — 真窗帧证据待交互桌面（OPEN，2026-11-30 PLAN-1165 T-05 登记）

- **现象**：本会话的 `ace_node_desktop_window --source … --evidence` 对 002 派生 Counter 与 001-helloworld
  均装载成功、0 错误，但 `frames` 为空（非交互桌面未渲染），`machine_dispatches` 为 0。
- **owner**：AutoUI 真窗验证（交互桌面会话）。
- **关闭条件**：交互桌面下同一命令产出 ≥2 帧、`dispatch_log` 非空、`machine_dispatches > 0`。

## D-1166-01 — `List` 类型 model 字段在 AC 根车道无载体（**载体已交（PLAN-1167），页级余项 OPEN**，
2026-11-30 PLAN-1166 T-06 登记）

- **现象**：产品入口页级 census 中 5 页因 List model 字段止步：4 页 `component-unsupported: field st_contacts/st_books/st_playlist is []`（**裸 `[]`**，`collection_type=None`，store 的 `var x = []` 由 AV store 准备阶段的 push 点推断，AC 采用点拿不到），1 页 `acmod.state.unsupported-carrier: __age_ev_g_cities`（`List` cell 无根内载体）。
- **归因**：PLAN-1165 的根车道明确只承载 scalars/`str`/record；List 需要 collections 车道的 cell 表示（以及长度/元素所有权语义），不是门放宽能解决的（放宽后必在 lowering 失败）。
- **owner**：AC collections cell 载体（与 collections 车道接线同批）。
- **进展（PLAN-1167）**：根内 List 载体、长度/元素帧、逐元素读回（scalar/str/record，含 `str` 叶）、
  写回与回滚、释放纪律全部落地；W2 四页（012/013/014/024）在宿主 AC 引擎构建并读回。
  `cities` 页（012）已通项。
- **余项**：4 页的裸 `[]`（`var x = []`，元素类型由 store 的 push 点推断）在 AC 停在前门更早处
  （`bind source.undefined/type-ambiguous/component-unsupported` 等），即使过前门，裸 `[]` 也只会
  成为 `List<dyn>` 而被宿主按元素类具名拒——需要**裸 `[]` 的元素类型推断**（AV store 准备阶段的
  推断在 AC 派生里没有对应物）或按 push 点重建 `List<record>`。归包派生（1097）。
- **关闭条件**：`List` model 字段在根内有具名载体、可读回/释放（**已满足**），且上述 4+1 页在宿主
  AC 引擎上构建并读回（1/5；余 4 页待裸 `[]` 元素推断）。

## D-1166-05 — 部件属性注入的隐藏记录类型在入口模块不可见（**修复在 1097 分支 `200105eb0`，待合入**，2026-11-30 PLAN-1166 T-07 登记）

- **现象**：025-sys-monitor 等页面的包事件程序里，部件属性注入产生的字段/局部类型写作
  `__age_p_hidden_record_App_0`；该类型是注入它的模块的私有名，入口模块 `app` 绑定期报
  `no record type named ... in this module`（具名，不 panic）。
- **归因**：注入点把模块私有类型名带进合并程序，而派生项重写只映射入口模块可见声明与唯一同名类型
  （F-01 已加唯一类型兜底）；私有隐藏名不在 `type_origins` 的可见面里，也不该作为程序级类型名出现。
- **owner**：部件包注入（`ace_widget_packages`/`widget_props`）＋ 包事件派生的类型重写。
- **关闭条件**：注入的隐藏类型在合并程序里以程序级唯一名出现（或注入处改为不引入新类型名），
  且 025/026/027/038/041 至少这些页面不再以该诊断首错。

## D-1166-06 — 事件程序里调用的辅助函数含 stdlib 文本方法未链接（OPEN，2026-11-30）

- **现象**：026-database 的 `app::fmt` 辅助函数在事件程序里被调用，绑定期报
  `the stdlib text method is not linked`（随后 `len`/索引按 `unit` 连锁报错）。
- **归因**：包事件编译只在 `needs_text_predicates`/`graft_package_integer_parse` 两个 graft 里接
  文本谓词与整数解析，文本方法的运行时链接面没有随合并程序一起 graft（AV 包车道有独立准备）。
- **owner**：包事件编译的文本能力 graft（与文本运行时链接面同批）。
- **关闭条件**：事件程序可达的辅助函数里的 stdlib 文本方法按能力正确链接或具名拒（不再以 `unit` 连锁报错）。

## D-1166-07 — 视图数据列表字面量的 owned 元素要求 `.move`/新建（OPEN，2026-11-30）

- **现象**：029-photo-gallery 报 `an owned element value must be a whole-local .move or a fresh construction`
  两处（app 534/551），并伴随 `no type named GalleryItem`。
- **归因**：视图数据（列表字面量）在事件车道按常量物化时，元素是局部借用/字段读而非新建，
  与 owned 元素准入冲突；类型名同时不在入口模块可见面（与 D-1166-05 同族）。
- **owner**：事件车道的视图数据物化（D-1166-03 的同一能力面：design/view 绑定与列表字面量物化）。
- **关闭条件**：视图数据列表元素按 owned 规则物化（`.move` 或新建）或给出页面级具名边界，
  029 不再以该诊断首错。

## D-1167-03 — 对象列表构建函数在 native 代码生成期 `CodeTooLarge`（**已关闭 2026-11-30**，PLAN-1167 `3a97091448`）

- **现象**：014-weather 的 `d_p3_appm12_weather_data_hourly_for` 在 cranelift 定义函数时返回
  `Compilation(CodeTooLarge)`；该函数由对象列表构造（`[{…}, …]` 视图数据）生成。
- **量测（2026-11-30，`dd99a20dba` 把 `ACE_DUMP_MIR` 前移到 verify/emit 之前；注意沙箱只透传
  `ACE_*` 环境变量，原名 `AC_DUMP_MIR` 在进程内不可见）**：
  `weather_data_hourly_for` = **1327 条 MIR 指令 / 19 块**，`daily_for` = 897/…；最大 149 条的函数
  对应单个 `__age_state_0_*`。**MIR 体量并不过分**，超限来自本车道每条集合操作的**代码展开系数**
  （元素 Cell 装填、`def_element_from_cell` 的 2–4 个分支块、每次 16B scratch 栈槽、以及每个
  trap/退出点按槽位复制的退出清扫）。⇒ 下一刀是降低展开系数，而不是"函数太大要拆"。
- **根因与修复（2026-11-30，`3a97091448`）**：`CodeTooLarge` 是 regalloc2 的 **2M 虚拟寄存器上限**，
  而 CLIF 膨胀是**每个 guard 站点都内联复制整张退出清扫表**（槽位数 × 检查调用数，二次增长）。
  失败块改为**每函数清扫一次**，guard 直接带状态字跳入；`0014` 函数量测：
  **修复前 values=1,075,598 / insts=3,540,212 / blocks=5,018（超限）→ 修复后 values=26,998 /
  insts=40,513 / blocks=2,519（定义成功，约 40×/87×/2× 降幅）**，栈槽 1541 不变。
  同批修复：元素回读帧按**模块 global 序号**（状态根布局序）导出/记账，原先用 program 字段序号，
  014 因此先报 `undefined symbol: acmod.list.21.elem.v1`；`AcmodCell` 现携带 `ordinal`，
  导出表与 receipt 两处都按它命名。
- **证据**：`ACE_DUMP_MIR=1` 现同时打印每函数 CLIF 体量（values/insts/blocks/stack slots，在
  `define_function` 之前）；ace-native 固定组 359/382，23 个失败与基线逐项一致（22 个
  `sched_m2_1067` 链接缺 `mn_pio_*` + 1 个 platform-io 审计，均已在基线提交复现，属环境/工具链）。
- **残余（非本债）**：014 构建越过代码生成后停在 **record 列表元素的宿主值型**（T-02b），
  已是具名拒绝而非超限；该面由 T-02b 承接。
- **owner**：状态根 × 集合构建的代码生成体量（已收敛为函数级单点清扫）。
- **关闭条件**：该函数能成功定义（或以具名前端诊断拒绝该页），并用门禁用例覆盖"对象列表构造 > N 项"。
  —— 已满足（014 通过代码生成；`acmod_list_cell_lane` 8 例 + 014 页面构建覆盖构建路径）。

## D-1167-04 — AC 模块链不上 CRT：`fmod`/`fmodf` 导入在 DLL 链接期未定义（**已关闭 2026-11-30**，PLAN-1167 `61f58f2b9c`）

- **修复**：text-runtime 以**精确整数长除法**实现 `fmod`/`fmodf`（不使用浮点 `%`、不依赖 libm），
  AC 模块的 `%` 与解释器逐位一致；collections 运行时（嵌入 text-runtime）同时获得定义。
- **门禁**：`acmod_state_lane` **7/7**（新增 `7.5 % 2.0 = 1.5`、除数 0 = NaN，经 double cell 往返）；
  024-charts 由此**构建并装载成功**，首错前移到 Tick 投递（D-1167-05）。



- **现象**：024-charts 的记录元素读回打通后，首错前移到
  `rust-lld: error: undefined symbol: fmodf`（引用者 `d_p3_stdm8_age_math_principal_angle`）。
- **归因**：`lower.rs` 的浮点取余把 `fmod`/`fmodf` 声明为 `Linkage::Import`（exe 车道由 CRT
  解析）；AC 模块 DLL 只链接支撑运行时（text/collections，均 no_std、无 CRT），因此该导入无定义。
- **候选**：①在 collections/text 运行时提供 `fmod`/`fmodf`（需精确 IEEE 语义实现，不能用 Rust `%`
  自引）；②AC 模块链接 ucrt（跨 CRT 风险，且与"进程内无分配穿越"的纪律冲突）；③前端把浮点取余
  改写成可移植序列（引入误差，须与 AV 解释器逐位对齐）。
- **owner**：AC 模块的数学库面（浮点取余为首个，后续可能还有 `pow`/`sqrt`/`floor` 等）。
- **关闭条件**：024-charts 构建通过（或其他含浮点取余的页）且值与 AV 解释器逐位一致，并有负控。

## D-1167-07 — AC 宿主载荷帧只收三字（**已关闭 2026-11-30**，auto-ui `2c1aca54`）

- **现象**：013-todo 的 `St_RequestTodo` 帧为 `(state, i64, i64, i32, i32, i64, i32, i32)`，装载期被
  拒「up to three i32 payload words」。
- **修复**：三字上限原是 fastcall 寄存器预算；Win64 的整数实参一律走 64 位寄存器槽或 8 字节栈槽，
  故超过枚举形状的载荷改用**统一字视图**（`u64` 形参，`i32` 位零扩展；state + 7 字 = 8 机器实参），
  入口按自己的声明宽度读取。
- **证据**：013 的 `St_RequestTodo` 被接纳，首错前移到存储列表元素类型；AC 套件单线程 20/20；
  本分支 WAVE2 69/107（无回归）。

## D-1167-09 — List 写回的"释放恰一次"无宿主可达计数器（OPEN，2026-11-30 PLAN-1167 复核登记）

- **现状**：`acmod_list_cell_lane` 覆盖同调用/跨调用写后读与"写后失败 → 回滚复原"，但"覆盖时旧节点
  恰释放一次"只在运行时内部（epoch 延迟队列 + ledger）保证，宿主侧没有可断言的计数口
  （`ac_rt_check_invariant`/`ac_rt_owned_audit` 是支撑库导出，模块 DLL 不导出、测试也取不到地址）。
- **候选**：①给状态模块加一个受检的审计导出（如 `acmod.state.audit.v1 () -> i32`，转调集合运行时
  invariant），测试在若干次重写后断言仍为 0 且 live 节点数为 1；②用文本运行时的 stderr 轨迹
  （CLONE/FREE 行）做计数断言，成本高且脆。
- **owner**：状态根 × 集合运行时的可观测面。
- **关闭条件**：有门禁用例直接断言"覆盖 N 次后旧节点释放次数 = N、live = 1"（或等价审计导出为 0）。

## D-1167-08 — 包导入的 store 列表在根模型里退化为 `List<Dyn>`（**已关闭 2026-11-30**，PLAN-1167 `34d95567d8`）

- **现象**：013-todo 构建通过后，根 cell `st_todos` 的元素类为 `dyn`（宿主值型具名拒）。
  store 源声明是 `var todos List<Todo> = []`（记录元素），记录类型 `Todo` 在包内兄弟模块。
- **归因**：包派生/类型重写在把 store 字段提升为根模型字段时没有保留 `Todo` 的记录身份，注解退化。
  同一工作树在 1097 分支**更早**就失败（当时连 List 载体都没有），故本项属**包派生面**（1097），
  不是状态根车道的遗漏。
- **候选**：①把 store 字段的类型注解走 `bound.type_origins` 的唯一定位（`rewrite_type_ann` 已实现该
  规则，需确认 `List<Todo>` 的泛型实参在提升路径上被重写）；②提升时按字段声明重建 `List<record>`
  类型；③宿主侧扩展 `dyn` 元素读回（需按元素运行时类型标识分派，代价更高）。
- **根因（两处叠加）**：①`model_type` 的 legacy 动态列表规则对**带元素注解**的空列表也生效，
  `List<Todo> = []` 被降为裸 `List`（动态）；②全局写访问器的类型取自**被赋值的类型**——
  init 写的是动态 `[]`，于是 cell 与访问器都声明成 `List<dyn>`（尽管声明处是 `List<Todo>`）。
- **修复**：①动态规则只对**无注解**列表生效（`collection_type.is_none()`）；②`CallGlobalSet`
  携带全局的**声明类型**（setter 形参类型），adapter 按它记账，不再用赋值值的类型。
- **证据**：013-todo **全项通过**（根 cell `[]Todo` = id/text/done，宿主读回 7 条记录列表）；
  `acmod_package_lane` 新增记录列表用例 **4/4**（**负控**：把 `declared` 换回 `value.vt` 该用例即红）；
  ace-native 固定组 **363/386**（23 个失败与基线一致）；AC 套件单线程 20/20；本分支 WAVE2 **71/107**。
- **关闭条件**：`st_todos` 以 `[]Todo` 进入根模型，013-todo 全项通过并有记录元素读回用例。
  —— 已满足。

## D-1167-06 — 文本扫描族在状态根车道无 lowering（**已关闭 2026-11-30**，PLAN-1167 `e1a4fcbee0`）

- **现象**：012-clock 的 `d___age_ev_on_Tick` 被拒 `av.text.scan/1 instructions are outside the
  native profile`（`StrFind`/`StrTrim` 在 native 车道从未实现）。
- **修复**：text-runtime 新增 `ac_rt_trim_range`（保留字节长度 + 首字节偏移；两端裁
  space/tab/LF/CR）与 `ac_rt_str_find`（**标量索引**、miss = -1、错误只出现在 -2 及以下，故
  命中/未命中/错误三分不撞号）；状态根车道 `StrTrim` 落为 owned 文本（`ac_rt_own_from_lit` 取
  保留段）或裁剪后的标量计数（`ac_rt_text_scalars`），`StrFind` 与解释器同索引。
- **证据**：**012-clock 全项通过**（页级 oracle，状态读回齐全）；ace-native 固定组 **361/384**
  （23 个失败与基线逐项一致）；本分支 WAVE2 **69/107**（本轮唯一变化就是 012）。
- **覆盖说明**：合成组件/包单测无法触达扫描方法面——该面的 source 绑定受 **auto-language profile**
  门控（AGE 组件与包模块 profile 不暴露 `trim`/`find` 方法），真实管线（ui 包单元）可达，故页级
  oracle 是当前证据；若后续要单测该面，需先在组件 profile 开放文本方法或有 MIR 级夹具。

## D-1167-05 — AC 宿主车道不投递 `Tick`（**已关闭 2026-11-30**，PLAN-1167 auto-ui `b46a5f10`）

- **现象**：024-charts 构建/装载通过后，`AcGuestEngine::load_package` 直接拒：
  `acmod.call.rejected: the module has a 'Tick' handler; timer-driven handlers are not delivered by this arm`。
- **归因**：宿主 Tick 泵（`ace_node_desktop::step_component_ticks`，20ms 累加、`interval` 门控、
  250ms 语义）只覆盖 `BridgeEngine::Component`（AV 组件引擎）。AC 车道的引擎没有
  `tick_interval_ms()`，也不在泵的引擎集合里；AC 模块的 `Tick` 入口因此永远收不到调用。
- **候选**：①给 AC 引擎实现 `tick_interval_ms()`（模块含 `Tick` handler 且有 `interval` cell 即 250ms）
  并把 AC 引擎纳入 Tick 泵，`dispatch_event(instance,"Tick",None)` 走 `acmod.call`（payload 0）；
  ②保持拒绝但在页级具名说明（会永久挡住图表类页）。
- **owner**：AC 宿主的时钟面（引擎 API + 泵 + 派发）。
- **修复**：`AcGuestEngine` 增 `tick_interval_ms()`（同一 AV 规则：有 `.Tick` handler 且有
  `interval` cell 即 250ms）与 `live_identities()`；宿主 Tick 泵同时覆盖 AC 引擎，`Tick` 以
  组件载荷（int 0）走 `acmod.call`；装载期的一刀切拒绝删除。
- **证据**：**024-charts 全项通过**（`seed=list:6`、`monthly=list:6`，记录元素逐字段读回；
  `interval=int:400` 等标量齐全）；auto-ui AC 套件单线程 20/20；本分支 WAVE2 **68/107**。
- **残余**：AC Tick 的**真窗帧**尚未产出（V-AC-DESKTOP 需交互式桌面），值级通项已由页级
  oracle 覆盖。
- **关闭条件**：含 `Tick`+`interval` 的 AC 页在宿主中按间隔收到 Tick（值级用例 + 真窗帧），
  024-charts 进入通项。—— 值级与页级已满足；真窗帧由 V-AC-DESKTOP 单独承接。

## D-1167-02 — `list_field_view` 在 native 两车道均无 lowering（**已关闭 2026-11-30**，PLAN-1167 `1a8f37b3c2`）

- **现象**：013-todo 的 `St_ToggleTodo` 在 `ListFieldView` 处被状态根车道具名拒；核对 `collections_lower`
  亦无该指令的 lowering 臂（仅 `av-core` 的解释器/ABC 路径与 `mir_verify` 有）。
- **归因**：`rows[i].<record 字段>` 的零拷贝视图在 native 侧从未实现——属**前端/desugar 或两车道共同**
  的缺口，不是状态根车道单独遗漏。AV 走解释器可运行，故 985 的 W1 收据不受影响。
- **owner**：native 集合面（desugar 或 collections/stateful 两车道任一实现，需先定语义：视图按值物化
  （record 本地聚合）还是按节点视图暴露）。
- **修复**：状态根车道 `ListFieldView` 落地——peek 借用的元素 Cell，按 path 逐段
  `mn_coll_field_get`，末节点经新导出 `mn_coll_str_view` 暴露为 `(data, len)` **零拷贝借用视图**
  （不 retain、不拷贝；节点仍由元素/列表持有，与 `StrView` 同一借用读纪律），中途字段 Cell 逐个 drop。
  **门禁**：`acmod_list_cell_lane` **10/10**（新增 `[]str` 元素视图经 `StrToOwned` 拷出 = "Jing"）；
  013-todo **构建通过**，首错前移到宿主载荷帧。
- **关闭条件**：含 `list[i].field` 视图读的组件在 native 车道构建通过并有值级用例；013 首错前移。
  —— 已满足（页面构建 + 值级用例）；013 的余下阻塞见 D-1167-08（宿主载荷帧已由 D-1167-07 关闭）。

## D-1167-01 — 状态根车道上 list 写入后读回得到 INVALID（**已关闭 2026-11-30**，PLAN-1167 `2995a388f`）

- **现象**：最小页（`rows []int = [1,2]`，handler `.rows[0] = 9`）构造级通过、`mn_coll_list_set` 返回 0，
  随后 `.rows[0]` 读回时 `mn_coll_list_get` 返回 `INVALID=-23`（句柄不被识别为 LIST 节点），
  包裹层映射为 `-1000-14`。
- **归因（待核）**：写入路径（ListSet）或增量重分配改变了节点身份/epoch，而读路径的句柄来自根 cell 的
  借用像；需与集合车道的 place/epoch 纪律核对（单写成功、单读成功的组合未覆盖此序列）。
- **owner**：AC 状态根 × collections 车道接缝（list 写入后读回的组合语义）。
- **关闭条件**：上述序列在状态根车道上 `write=0 且 read=9`，并有门禁用例覆盖"写后读"与"写后跨调用读"。
- **关闭记录**：根因＝place 写回形状（`.rows[0] = 9` 后 MIR 发 `GlobalSet rows ← 同一列表`）在
  GlobalSet 的列表分支先 `mn_coll_drop` 旧像再拷贝，把正要写回的节点释放掉了。修法：拷贝前比较
  新旧 bits，同一节点不 drop；列表写同时按 MOVE 语义清零源像（根 cell 单一所有者）。列表读改为借用像
  （`owned=0`）。门禁：`acmod_list_cell_lane` **8/8**（同调用写后读、跨调用写后读各一例，
  断言 `out=9`/`elem0=9`）；其余 acmod 套件 6/2/13/3 全绿。收尾：`AC_DUMP_MIR` 作为可选诊断钩子保留。

## D-1166-04 — 8 字节整数状态 cell 在 AC 宿主无读回值型（OPEN，2026-11-30 PLAN-1166 T-06 登记）

- **现象**：`cell_readable` 只接受 4 字节整数/`bool`/`float`、8 字节 `double`/`f64` 与 16 字节 `str`；
  carrier 为 `I64`/`U64` 的 model 字段（8 字节、拼写 `i64`/`u64`）在装载阶段被具名拒。
- **归因**：`AceStateValue` 没有 I64 值型，`Int(i32)` 截断读取会是静默错误；W1 40 页的 model 字段
  实测只有 `str`/`int`/`bool`/`float`/`f64`/`double`，故暂按具名拒处理，不放宽。
- **owner**：AutoUI 状态桥（`AceStateValue` 增 I64 变体并贯穿比较/渲染）＋ AC 宿主读回。
- **关闭条件**：`i64`/`u64` model 字段可装载、读回、跨帧派发，且至少一页真实页面用例覆盖。

## D-1166-02 — 包入口的 `Str` 载荷 handler 帧不被 AC 臂接受（**已关闭 2026-11-30**，PLAN-1166 T-06 修复）

- **现象**：3 页报 `handler ... has frame (["i64","i64","i32"]) -> ["i32"]`——带 `Str` 载荷（ptr+len 两词）的 handler，AC 臂只收 i32 载荷词。
- **owner**：AutoUI AC 引擎（扩帧：借用的 `Str` 载荷跨边界的所有权/生命周期规则）。
- **关闭条件**：`Str` 载荷 handler 在根车道可派发且宿主用例覆盖借用/释放。

## D-1166-03 — 事件车道不物化 design/view 绑定，含此类文本叶的页面被具名拒（OPEN，2026-11-30 PLAN-1166 T-06 登记）

- **现象**：011-calculator 的文本叶读 `self.pline`——`pline => pline_calc(.pop, …)` 是 design/view 绑定
  （既非 model 字段，也不在 `view_data` 的列表字面量集合里）。事件车道把叶表达式原样发成隐藏函数，
  `rename_expr` 无法改写，旧表现是 `no local named self`；现以 `source.age.view-data-leaf` 具名拒。
- **归因**：EV 车道只有 model cell 与 `view_data` 列表字面量两种物化面，缺少"绑定表达式按 cell 展开"。
- **owner**：AGE 组件面 / 事件车道（binding materialization）。
- **关闭条件**：该形态的叶能被物化为读 cell 的表达式并构建/读回（011 在宿主 AC 引擎上装载且文本正确）。

## D-1104-G2-AC-01 — platformer-2d 完整 G2 玩法面在 AC 组件通道之外（PARTIALLY CLOSED / PRODUCT LANE CLOSED，2026-12-03 PLAN-1191 更新；规范：`m2-age.md` §15/§22）

- **产品车道已闭（2026-12-03 PLAN-1191，`auto-lang 1f5f5c754d` / `auto-ui 9757f98a25` / `age-examples ff06d1b1ff`）**：未改原 8 单元 Platformer 2D 产品闭包已通过 `ac.generated-world/1` 车道（`world.acmod.dll`，零 AutoVM 回退）完整跑通全部 G2-01..09（物理/输入/碰撞/巡逻/2D 相机/音频与 bit-exact PCM16/场景资源/触发快照与批销毁/Enter 新局/精灵 4 帧与翻转/HUD/32-credit 预算钉/6 项真重生源变异）；同时 8 单元受检包 `fixtures_plan1100` 已通 `ac.mod/1` state-root + F5 回执（`acmod_plan1191_root_receipt`）。
- **残余边界（OPEN，不混淆）**：单文件组件通道（非 `ac.generated-world/1`、非包车道）仍只服务单 `node` 组件；若未来要求直连 `ac.mod/1` 组件车道承载完整 2D 物理/渲染宿主端口，另按组件车道立项。

## D-1104-G2-AC-02 — `acmod` 对 `body_foreign` handler 静默省略，构建期不告警（CLOSED，2026-12-03 PLAN-1191 `1f5f5c754d` 修复）

- **关闭**：`derive_event_items` 将 `retain` 过滤的 `body_foreign`（`emit`/外部调用）、通道调用与纯投影 handler 记录为 `absent_handlers`，`acmod.rs` 在 module 与 state-root 回执统一输出 `"absent_handlers": [{"msg": ..., "reason": ...}]`，`acmod_load.rs` 解析并拒绝畸形行。永久用例：`acmod_plan1191_root_receipt::absent_foreign_handlers_are_listed_in_the_receipt`（覆盖 `shard_emit.at` `Grab` 与 `coin_emit.at` `Hit`）；原有 `p1104_shard_with_emit_has_no_machine_entry` 继续通过。

## D-1104-G2-AC-03 — AC 组件面前门的三处弱诊断/弱拒绝（OPEN，2026-11-30 PLAN-1104 merge 登记，PLAN-1191 保持诚实未关）

- **未赋值的 float cell 出 rc=0 回执**：`vy float = 0.0`（从不赋值/比较）在组件面构建成功，回执 `type: float`、`width: 4`、seed 载体 `i32`——载体与类型不符而不报错；只有被赋值或参与比较时才在 verify 被拒 `source.type-mismatch: expected i32, found f32`。owner：组件前门 model 类型准入（`age-model-ty` 组件面臂）。
- **结构诊断未具名到构造**：`Life.Tick`、指令形带载荷 handler `on Got(ph) {}`、置于 `node` 之前的 `fn`，都只给 `source.age.structure: expected <X> at the declared <slot> slot`。能定位但不能据码判断「该构造只在 age-package 面」。owner：ace-core 组件面 CST 投影。
- **PLAN-1100 Hero 的拒因易被误读**：它的结构诊断来自 `view-2d` 块而非 float（PLAN-1104 T-01 初稿即误记，复审 R1-01 订正）。属上一条的同源，单列以免再误判。
- **关闭条件**：float cell 在类型处即具名拒（或载体与类型一致并有读回）；上述三类构造各给出指明「组件面不支持、见 age-package 面」的具名诊断码，并有永久负控。

## D-1104-G2-AC-04 — G2 根组件真窗口、宿主后端派发与 AC 游戏发行包未验（CLOSED ON PRODUCT PLAYER LANE，2026-12-03 PLAN-1191 `9757f98a25` / `ff06d1b1ff` 交付）

- **已闭（2026-12-03 PLAN-1191，规范 `m2-age.md` §22）**：独立玩家 `age-game-player` 通过 `player.json` `ac_modules` + `Storage::load_project_for_ac` + 启动/逐帧 `backend_name() == "ac"` 硬断言直接运行原生 AC `world.acmod.dll`；AG028 冷便携发行 ZIP（`platformer-2d-windows-x64-20261203-ac-807e958d.zip`，`5e456afe...`）已通过生产者不可见净化环境、中文空格路径、只读根、10/10 篡改拒收（含 AC DLL/回执/缺目录）、资产与 DLL 双修复重启、真窗+真设备音频 `--qa-chain` 与真 60 Hz OS 按键 `--play-win`。
- **说明**：上述交付沿 `age-game-player` + `ac.generated-world/1` 产品路径闭环；`ace_node_desktop_window` / `AcGuestEngine` 单文件组件桌面示例不承担整游戏运行。

## D-1073-01 — 契约调用 handler 无 lane 原生派生（收窄；OPEN，2026-11-30 PLAN-1073 登记，同日按用户裁定部分闭合）

- **已闭（2026-11-30 用户裁定后）**：`use back.api: …` 的契约函数调用被承载判定接受（与 Http 效应族同等），handler 由受检旧道体承载并以具名诊断 `ace.vue-lane-carried` 放行；承载体由旧道基稿发射 `import { … } from '@/lib/api'` 与 `await …`。真窗收据：`p1073_window_ui_handler_calls_the_backend`（点「Add」→ `Last: 3 from-ui`；撤掉 `allow-add-note` 后同一点击不产生记录）、`p1073_generate_ui_tauri_runs_the_ace_vue_lane_with_backend_and_ipc` ②b（`@/lib/api` 导入 + `await add_note(`）。
- **残余（OPEN）**：handler body 仍由旧道受检体承载，**不是 lane 原生派生**；通用的"分支内调用形→通道调用承载"（1072 `#6p` 谱系）与 lane 侧对承载体本身的语义重放仍未交。
- **owner**：ACE Vue lane（1072 残余）/ 982 联合门。
- **关闭条件**：lane 原生派生契约调用 handler body（不再依赖旧道体），且真窗用例在 lane 原生实现上复跑通过。
## D-1073-02 — 983 的 ACE A2R 腿未接入 Tauri 后端面（OPEN，2026-11-30 PLAN-1073 登记，候选）

- **现象**：`AUTO_WEB_A2R_ENGINE=ace` 只作用于 HTTP 服务端生成；Tauri 后端 crate 一律走既有 a2r 转译道。
- **影响**：Tauri 后端函数体不由 ACE A2R 产出；983 子集门（无 `db.at`、仅 int/str/bool）内的工程也未受益。
- **owner**：Tauri 面（后续计划）/ 1074 公共 A2R 工程宿主链。
- **关闭条件**：子集门内的 Tauri 后端经 `ace_a2r_lane::emit_api_module` 产出并过真实窗口档，门外仍具名拒绝。

## D-1073-03 — auto-ui master 默认 feature 构建红（OPEN，2026-11-30 PLAN-1073 登记，基线既有）

- **现象**：`cargo test -p auto-ui-tools`（不带 `--features ace-vue`）在 `auto-ui 9546befe` 基面编译失败：`auto-ui-runtime` `src/ui/ase_gallery.rs` 非测试函数 `todo_closure_files` 与 `src/ui/iced/renderer/devtools.rs` 两处引用 `ace-bridge` 门控模块（5×E0433）。
- **影响**：auto-ui-tools 的默认构建与其全部测试不可用；PLAN-1073 的测试均以 `--features ace-vue` 运行。
- **owner**：auto-ui-runtime（引入处 PLAN-1097/1161）。
- **关闭条件**：`cargo test -p auto-ui-tools` 默认 feature 可编译。

## D-1073-04 — a2r 两处缺口由 Tauri 后端生成的后处理兜底（OPEN，2026-11-30 PLAN-1073 登记）

- **现象**：a2r 把 `[]T` 参数转译为 `&[T]` 却以 `for x in &p` 迭代（`&&[T]` 非迭代器，E0277）；类型提升为公共 `crate::types` 后缺 `PartialEq`（`found != None` 不编译）。Tauri 后端生成以机械后处理兜底（参数改拥有 + 调用处 `.to_vec()`；类型派生加 `PartialEq`）。
- **影响**：同样的源在其它 a2r 消费方（如 HTTP 服务端）仍可能编译失败；后处理是文本规则，非类型推断。
- **owner**：a2r（`auto-lang-core/src/trans/rust.rs`）。
- **关闭条件**：a2r 对被迭代的切片参数直接产出可编译形态，后处理成为空操作并有永久用例。

## D-1073-05 — Tauri 两条未实跑的支路（OPEN，2026-11-30 PLAN-1073 登记）

- **`tauri dev` 的开发服务器支路**：`beforeDevCommand`（Vite @3000）+ `devUrl` 的全新 init 形态未实跑；实跑的是内嵌 dist 形态与 `run_tauri_project` 的其余步骤。
- **生成的 `commands.rs` 带 `use tauri::Manager;` 未使用警告**：位于既有 `generate_registration` 输出，受 auto-man fixture 字节锁约束未改。
- **owner**：Tauri 面。
- **关闭条件**：全新 init 工程经 `run_ui("tauri")` 以开发服务器形态起窗并有收据；`Manager` 未使用警告消除且 fixture 锁同步更新。

## D-1073-06 — Tauri 标量 `int` 返回按 IPC 类型收窄（OPEN，2026-11-30 PLAN-1073 终审登记）

- **现象**：命令签名的 `int` 返回是 `i32`（`tauri_ipc_type`），后端实现返回 `i64`，适配层以 `as i32` 收窄；超过 2^31 的值回绕且无报错。结构体字段保持 `i64`。
- **owner**：Tauri 面 / `TauriGenerator::to_rust_type` 的 `int`→`i32` 映射。
- **关闭条件**：标量 `int` 返回与结构体字段同宽（`i64`），或越界时返回具名错误并有永久用例。

## D-1073-07 — 生成的壳 `build.rs` 覆盖用户内容；接线非事务；进程中断时的旧 crate 位置（OPEN，2026-11-30 PLAN-1073 终审登记）

- **现象**：`wire_tauri_shell` 无条件写入生成的 `build.rs`（用户加的 `Attributes::new().plugin(..)` 丢失；capability 是合并的）；四个接线写入在 I/O 错误时不回滚；`commit_plan` 若在两次 rename 之间进程死亡，旧 crate 留在 `gen/back/rust.old-<pid>` 且不自动回收。
- **owner**：Tauri 面。
- **关闭条件**：`build.rs` 按 marker 重生成、否则保留并具名提示；接线写入先全部落到暂存再换入；启动时回收 `rust.old-*`。

## D-1073-08 — 包面源的文件级契约导入与 store 内联互斥（OPEN，2026-11-30 PLAN-1073 终审 #3 登记）

- **现象**：带包面 use 或**store 单元 use** 的前端源（如 013-todo 的 `use themes.themes: …`、`use mystore: MyStore`）若在文件级再加 `use back.api: <fn>`，组件源 prep 后由包面生成器接管，报 `ace.vue-lane-error: 包面 SFC 生成失败：source.age.component-unsupported: model has no field store`（具名拒绝，非静默）。
- **影响**：此类源不能用契约调用承载（`use back.api` 与 `use { package }`/store 内联并存时）。
- **owner**：ACE Vue lane 包面/组件源 prep（`ace_source_prep` / `ace_package_sfc`）。
- **关闭条件**：包面源可同时声明契约客户端导入并生成（承载 handler 正常），并有永久用例。

## D-1168-01 — A2R 生成器跨挂起捕获 List 视图参数无可观察别名（OPEN，2026-12-01 PLAN-1168 复审 r2 登记）

- **2026-12-04 后继**：[PLAN-1222](1222-ace-a2r-language-parity-closeout.md) T-02，生成器状态表示。

- **现象**：6 条 AV-only 生成器行（`av.parity.1089.*`，如 `drain-finally-once`、`nested-close`）在 generator body 的 `finally` 里 `events.push(…)`，期望关闭后调用方列表可见；A2R 生成器状态字段是 owned 快照，变更对调用方不可见。
- **owner**：PLAN-1116（生成器状态表示）。
- **关闭条件**：跨挂起捕获的 List 视图参数以真共享句柄（或等价借用状态）别名，6 行以独立 oracle 实跑绿；`A2xList` 为 904 冻结拥有式 Vec，需 1116 裁定表示升级。

## D-1168-02 — 跨线程 trap 传播未进 catch 链（OPEN，2026-12-01 PLAN-1168 复审 r2 登记）

- **2026-12-04 后继**：[PLAN-1222](1222-ace-a2r-language-parity-closeout.md) T-03，调度错误传播。

- **现象**：`av.parity.1090.recovery-after-error`（AV 期望 `exit 42`，`try { leaf().await } catch` 捕获 future 失败）在 A2R 中以进程级 sched fail 终止，`catch` 无法接收；该行曾被误作 adopted run-stage 行，本轮已撤下（语料 533 行）。
- **owner**：PLAN-1116（scheduler 运行时）。
- **关闭条件**：future body 的 trap 经 reply/端口通道回传为可捕获 `LangError`，该行按 `value:42` 实跑绿。

## D-1168-03 — 调度器变体消息载荷缺失（OPEN，2026-12-01 PLAN-1168 复审 r2 登记）

- **2026-12-04 后继**：[PLAN-1222](1222-ace-a2r-language-parity-closeout.md) T-03，消息载荷。

- **现象**：`legacy.23_actor.007_named_variants`、`legacy.23_actor.012_external_enum_msg` 以变体作为消息（`Add(3)`/枚举）；`SchedValue` 仅 int32/bool/text，无法承载变体载荷。
- **owner**：PLAN-0968/1116（sched 值域）。
- **关闭条件**：SchedValue 增变体载荷（或指针/句柄形式）并保持既有行字节/行为不变，两行实跑绿。

## D-1168-04 — 调度死锁检测与跨任务执行序（OPEN，2026-12-01 PLAN-1168 复审 r2 登记）

- **2026-12-04 后继**：[PLAN-1222](1222-ace-a2r-language-parity-closeout.md) T-03，调度终态与执行序裁定。

- **现象**：① `av.parity.1090.unreplied`（任务不回复即 await）在 AV 侧报 `lang.error`（调度器检测死锁），A2R 的 await 会挂起；② `av.parity.1090.typed-handle-return` 断言 `one\ntwo` 跨任务打印序，A2R 为 1116 规范的线程并发模型，顺序不保证（实测 flaky），该行已从冻结视图撤下。
- **owner**：PLAN-1116（调度器语义）。
- **关闭条件**：① 无回复等待以具名 `LangError` 收束；② 若需顺序义务，规范须给出跨任务序保证（或行改为顺序无关 oracle）。

- **2026-12-08 补证**：PLAN-1299 在 A2PY 的同一行复现跨任务打印顺序漂移。相同预建 worker 重放 8 次，其中 7 次为 `one\ntwo`，1 次为 `two\none`，两条消息和返回 42 均可观测。原 Case 金样及调度语义保留。

## D-1168-05 — A2R 包车道残余缺口（OPEN，2026-12-01 PLAN-1168 复审 r2 登记）

- **2026-12-04 后继**：[PLAN-1222](1222-ace-a2r-language-parity-closeout.md) T-04，A2R 包入口；共享前门问题交 1171。

- **现象**：`av.parity.1091.assembly-namespace-package`（`#in sys` 两臂条件 + `use auto.math.answer` + `#{answer(40)}`）在包车道报 `source.module-missing: unknown module auto.math`；单臂变体同源可解析并返回 `value:42`，故缺口是**死臂的分支内模块解析**，不是缺工程上下文。`av.parity.1085.list-global` 实际被**标量域类型检查**拒绝（`module global items has type list — only compute-surface scalar globals`），不存在 list-operand 路径。
- **owner**：PLAN-1116（工程入口）/ PLAN-1168 T-04 后续。
- **关闭条件**：`#in sys` 死臂的模块解析补齐（或规范把两臂选择后的模块解析列为具名边界）；列表全局按标量域边界记录，不需额外实现。



## D-1147-03 — 带期限的 I/O 与发布事务取消（CLOSED，2026-12-02 PLAN-1180 交付 `ba3dd8e1e7`）

- **现象**：`-10` 只表示"暂未就绪"（静默窗），文件与网络读没有调用方期限，Auto 层看不到取消（只表现为整次运行终止）；因此 AC-02 要求的"暂未就绪/超时/取消/I/O 错误/不支持"五态里，超时与取消两态不可区分，"发布前取消保住目标并清理 staging、发布成功后迟到取消按已提交处理"也没有实现载体。
- **候选项**（详见计划 §10 T-04 决策记录）：(A) 新增 `platform.cancel.poll.v1` 并给被取消操作一个与旧码不同的具名状态；(B) 新增带调用方期限的读写（超时返回 `-11`），取消维持运行终止语义；(C) 规范裁定取消只在宿主层可观察，Auto 层只需区分暂未就绪/超时/I/O 错误。
- **裁定**：选 B。带期限的读写用单调时钟绝对期限，重试复用同一截止点。暂未就绪仍为 `-10`，期限到期为 `-11`，I/O 错误和不支持沿原码区分。宿主取消仍表现为本次运行的具名终态。历史异步句柄的取消合同沿原规范。
- **owner**：[PLAN-1180 T-03/T-05](archive/1180-m2-ac-network-and-transfer-completion.md) 的流式 I/O 与传输事务交付，按 AV/AC/A2R/A2PY 对应实现接线。宿主或执行器负责运行结束后仍需要完成的 staging 清理。
- **关闭条件**：慢源及分块读写测得暂未就绪、到期和 I/O 错误各自的终态；逾期重试不能刷新截止点。提交前取消保留旧目标，等待在途写结束并清理 staging，清理失败报告可追踪路径。原子发布成功后的迟到取消保留已提交结果。到期与取消均有独立时序用例及资源回收证据。
- **关闭实证（2026-12-02，PLAN-1180 `ba3dd8e1e7`）**：四端（AV/AC 真实 PE/A2R 真 `rustc`/A2PY 真 Python）交付 `file_{read,write}_some_deadline`、`net_tcp_{read_into,write_region}_deadline`、`file_stage_register_w16` 与 `bytestream.copy_stream_deadline`/`http.download_deadline`；`deadline_cancel_1180`（10/10）与 `ac_http_1180` V-03/V-04（2/2）全过，慢 TCP/真命名管道/慢 sink/HTTP 期限 `-11` 与提交前后取消及受控清理失败报路径（AV Win32 err 32、AC/A2R/A2PY `staging.cleanup-failed`）均已验证。

## D-1147-01 — HostConsole 前门拒绝模块 `use`，console 车道两条 TCP 诊断用例红（CLOSED，2026-12-02 PLAN-1180 T-06 交付 `ba3dd8e1e7`）

- **现象**：`io_seam_1147_av_console_lane_tcp_region_roundtrip` 与 `io_seam_1147_ac_console_lane_controls` 在 `ace_av::console_host::compile` 处报 ``source.syntax: expected statement, found `use` ``（stage text），来自前门准入的 Scalar profile 扫描；探针 `tcp_raw_src` 首行是 `use std.time.sleep_ms`（T-05 为非阻塞读重试加的），而 console 前门不接受模块导入。
- **已排除**：把 HTTP 模块临时放回常驻 sys 集后两条仍红；`io_seam_1147.rs` 自 `c0ec7035f4` 起未改动，core 的 `adapter.rs`/`cst/project.rs`/grammar 在同期无提交。故与 T-09/T-10 的改动无关，是 T-05 探针与 console 前门 profile 的既存冲突。
- **owner**：console 车道维护者 / 1147 T-05 探针作者，在 [PLAN-1180 T-06](archive/1180-m2-ac-network-and-transfer-completion.md) 跟踪两例处置。
- **关闭条件**：两条用例按预期通过（AV 侧 exit 6、AC 侧 `native.net-unsupported`），或按裁定把 console TCP 诊断从用例中移除并具名说明。AC 普通车道网络体归 D-1147-04。
- **关闭实证（2026-12-02，PLAN-1180 `ba3dd8e1e7`）**：`tcp_raw_src` 改用内置 `sleep_ms` 平台原语并在 `net_grants()` 补入 `platform.clock`，保留全部 TCP 字节与关闭断言；冻结提交复跑 `io_seam_1147_av_console_lane_tcp_region_roundtrip`（0.246s PASS exit 6）与 `io_seam_1147_ac_console_lane_controls`（1.677s PASS `native.net-unsupported`）双绿。

## D-1147-02 — 传输预算的读侧按“请求量”计费，等于/大于交付字节（OPEN，2026-12-01 PLAN-1147 T-09 登记；2026-12-02 PLAN-1180 T-04 回归已核）

- **现象**：`platform_io.rs::transfer_charge` 在 net 读点按**请求长度**记账，一次 `read` 请求 4096 而只交付 58 字节时，`transfer_stat(2)` 仍记 4096。该次差额为 4038，单次差额受请求窗口约束，多次短读或已计费的重试会累积。
- **判定**：这是保守计费（上限不会低估 I/O 量），T-09 用例据此断言 `net ≥ head+body` 且差额 ≤ 8192，不改为按交付字节计。**PLAN-1180 T-04（`ba3dd8e1e7`）实证复核**：`v05_1180_d1147_02_short_read_and_retry_billing_av` 实测分段短读+`-10` 重试累积 `slack=12529` 字节且收据精确记头/体/载荷，`v05_1180_d1147_02_tight_budget_refuses_dispatch_av` 验证 4096 紧限额在读派发前以 `-9`（91409）拒出；维持现行合同 OPEN，等待精确 wire 计费的另案触发条件。
- **owner**：平台 I/O 账本维护者。[PLAN-1180 T-04](archive/1180-m2-ac-network-and-transfer-completion.md) 已完成现行计费合同回归。
- **关闭条件**：若将来要求 wire 精确账，改为按实际交付记账并同时提供“请求量”指标；关闭前保持现状与现有断言。

## D-1147-04 — AC 普通车道的 WinSock 链接与导入审计（CLOSED，2026-12-02 PLAN-1180 交付 `ba3dd8e1e7`）

- **现象**：同一普通包的授权文件正控已在真实 Windows PE 上通过。网络 shim 未接入该路由，现行 PE 导入审计会拒绝 `ws2_32.dll`。诊断和基面见 [1147 §9](archive/1147-m2-byte-buffers-stream-io-file-transfer.md)。
- **裁定**：选 (a)。只有实际可达且已显式授权的网络平台调用才选择普通 AC 的网络链接与审计策略。由链接后的真实 PE 核定 `ws2_32.dll` 所需的最小实名符号集，按既有审计纪律拒绝额外 DLL、符号和序号导入。默认及仅文件路由继续使用原策略。
- **owner**：[PLAN-1180 T-02/T-05](archive/1180-m2-ac-network-and-transfer-completion.md) 的普通 AC 平台 I/O 生产方。同一普通工程验收文件与网络体，console 归 D-1147-01 的诊断用例。
- **关闭条件**：同一普通包在明确授权下构建并审计真实 PE，先通过 TCP 回环，再验证 1147 的同源 HTTP 下载、续传、上传和提交失败负例。无授权或仅文件授权时在执行前拒绝网络能力，未使用的声明不扩大导入集，额外 WinSock 符号触发审计失败。归档时将实际支持范围写进 stdlib 规范。
- **关闭实证（2026-12-02，PLAN-1180 `ba3dd8e1e7`）**：`ace-collections-runtime/src/{pio_1147,pio_net}.rs` 通过 `raw-dylib` 实名导入 13 个最小客户端 `ws2_32.dll` 符号（无序号导入），`closures_driver.rs` 按可达且受权网络调用自动选 `audit_ordinary_net_pe_imports` / `audit_ordinary_pe_imports`；`ac_net_1180`（2/2）、`ac_http_1180`（5/5）与 `platform_io::plan1180_pe_audit_tests`（实链 `WSASocketW` 禁止符号与 SDK `bind` 序号导入拒测）全过，规范已沉淀至 `ace-byte-stream-io.md`/`m2-stdlib-network.md`/`http-file-transfer.md`。

## D-1180-01 — `ace-native::collections_paged_coff_hit` 在 `runtime-dev` 下 `Partition::Io` 峰值超 8 MiB 上限 165 KiB（OPEN，2026-12-02 PLAN-1180 合并后固定组门禁发现，fix-forward）

- **2026-12-04 后继**：[PLAN-1223](1223-ac-native-runtime-parity-closeout.md) T-04，原 runtime-dev 配置。

- **现象**：主检出跑冻结触面固定组 `cargo t ace-native … --run-prepared` 时，`collections_driver_tier::collections_paged_coff_hit_keeps_required_closure_and_bounds_page_reads` 报 `mn.resource.managed-memory: partition 'io' peak 8554573 > cap 8388608`（超 165 KiB）。
- **归因**：`ace_collections_runtime.lib`（`runtime-dev` 带调试信息）随 PLAN-1180 新增 `pio_1147.rs`/`pio_net.rs` 增至 **8,030,272 B**（7.66 MiB）；该用例同时在 `Partition::Io` 持有 524,301 B 的分页 COFF 缓冲，峰值合计 `8,554,573 B` 略越 8 MiB 冻结上限。
- **owner**：`ace-collections-runtime` / `collections_driver` 维护方（fix-forward）。
- **关闭条件**：通过流式分块哈希/读取 `runtime.library`（不在 `Partition::Io` 一次性持有整份 8 MiB `.lib`）或缩减 `runtime-dev` 静态库体积，使 `collections_paged_coff_hit_keeps_required_closure_and_bounds_page_reads` 与 `ace-native` 对应门禁复绿。

## D-1108-01 — `ace-aac-host` 的 nextest 退出后 `vctip.exe` 仍存活，组横幅 FAIL（OPEN，2026-12-01 PLAN-1108 T-05 登记，基面既有）

- **2026-12-04 后继**：[PLAN-1226](1226-ace-av-and-fixed-gate-closure.md) T-05 会同原测试维护方复验同根因 SDK 门禁。

- **现象**：prepared 路径下 `ace-aac-host` 22 例全部 `ok`、nextest 退出 0，驱动按进程树计量判 FAIL：`descendants live after workload exit`，存活进程为 `C:/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/VC/Tools/MSVC/14.44.35207/bin/Hostx64/x64/vctip.exe`，Job 回收完成（`cleanup_complete=true`、`remaining_active=0`）。
- **归因**：基面 `9ff9c8078c` 既有，与 PLAN-1108 的配置改动无关。同一 archive 重放 6/6 复现：带 `--config-file`（峰值并发 4）3 次、不带（峰值并发 20）3 次，全部出现。PLAN-1142 在其自身分支上记录该组 PASS，差异未定位。
- **影响**：`cargo t ace-aac-host` 的组横幅在这棵树上恒为 FAIL，只能按名对账判定回归。该组既有的 `v05_host_diag_scenario` 本次为 16.68s，一并留档。
- **owner**：`ace-aac-host` 原生腿（PLAN-1045，测试体内链接真实 PE）与进程树计量策略的维护者。
- **用户裁定（2026-12-01）**：由 `ace-aac-host` 原生测试维护方修复 `vctip.exe` 残留，运行段门禁保持，不扩大辅助进程放行。优先确认能否在保留真实 PE 链接验收的前提下把编译移到受控准备阶段；必须在运行段编译的用例，由该步骤负责辅助进程的生命周期。
- **关闭条件**：该组用例与组横幅均绿，nextest 退出后无编译器辅助进程存活。

## D-1108-02 — prepared 输入清单在没有有效收据的树上于运行期触发真实构建（OPEN，2026-12-01 PLAN-1108 work 登记）

- **现象**：包装器族的只读输入清单（`input_inventory.discover_inputs`）开头调用 `prepare(ROOT, ["case-parent"], …, set())`，传入的是全新集合，只在存在有效收据时复用。冷 worktree 的首次普通运行在此处执行了 `cargo build`（本树实测 83.7s）。使用包装器的固定组（`auto-lang`、`corpus` 等）声明 `tools: []`，准备阶段并不准备 `case-parent`。
- **归因**：PLAN-1098 准备/执行分离的遗留：prepared 路径要求运行段零构建，但这条发现路径仍按有界收据懒构建。PLAN-1108 未改这条路径。
- **影响**：prepared 运行在冷树或收据失效时会在执行段编译，墙钟与"零 lazy build"的合同不符；热树上是复用，不触发。
- **owner**：`scripts/fixed-tests.py` 与 `input_inventory.py` 的维护者。
- **关闭条件**：使用包装器的固定组在准备阶段显式准备 `case-parent`，发现路径只消费已备产物；缺件时给出具名准备错误而不是构建。
## D-BATCH-1419-AAC-ROADMAP-PIN — M4 排期文档更新后 `aac-baseline-1044` 路线图摘要钉过期（CLOSED，2026-12-23 PLAN-1419 batch 观测，2026-12-24 PLAN-1445 修复）

- **2026-12-24 PLAN-1445 修复关闭（保留 1419 首败记录）**：复核 `docs/design/strategy/aac-delivery-roadmap.md` 自 `321420831..e20293713` 仅增 M4/M5 文档说明与链接，未改变 AAC 1044 冻结承诺（主体权威、CS 16/CL 46 分母、M2-A 收据 `045340642830E6B0`、Windows x64 初始 profile）。`auto-lang` `dedbfdc69` 将 `contract-profile.tsv:4` 更新为现行 SHA-16 `AD89A6904D953C7A`（全摘要 `ad89a6904d953c7ada4fc6196a7bef98614bfe6571d6a1a6355c35a220f25ac9`），并新增反控 `roadmap_pin_rejects_stale_tampered_or_missing_row_and_restores`（保留旧钉 `788A30D4072F37B0` 作为负控字面量）。终验 `cargo t auto-test-cases case-pilot` → **44/44 PASS**（`run-9qgid7l4/results.json`，Driver `5.930s`）。1419 历史批次收据保持原样。[1420 批量复验](../reports/plan-1420.md)中 `auto-test-cases + case-pilot` 44/44 通过。整批 34/35，唯一失败为独立的 `D-BATCH-1420-WEB-SUBSTR-TEST`。

- **现象**：2026-12-23 PLAN-1419 `cargo t all` 批次（`master@73cafd8f87`）34/35 调用通过，唯一失败组 `auto-test-cases, case-pilot` 37/43（6 项 `aac_baseline::tests::v01..v06` 失败）：
  - `aac_baseline::tests::v01_complete_legal_contract_set_admits`
  - `aac_baseline::tests::v02_missing_identity_missing_cl_row_and_fake_na_are_red`
  - `aac_baseline::tests::v03_subject_authority_flip_and_checked_flag_are_red`
  - `aac_baseline::tests::v04_restore_required_with_real_evidence_admits`
  - `aac_baseline::tests::v05_supply_and_platform_mutations_are_red`
  - `aac_baseline::tests::v06_stage_test_producer_and_evidence_policy_are_red`
  均报同一错误：`profile.identity.roadmap: identity 'docs/design/strategy/aac-delivery-roadmap.md' sha256 mismatch: pinned '788A30D4072F37B0' actual 'ec482bccd7d5ba0dd768d994c3f8260ec5e8c5fb0e6c7b8bcead6cb088fddab9' (stale or forged identity)`。
- **归因**：提交 `7fc2f7dd76`（`docs(m4): schedule early AACE frontend development on aace-dev alongside M3 and M3.5`，2026-12-21）修改了 `docs/design/strategy/aac-delivery-roadmap.md`，未同步刷新 `crates/auto-lang/test/cases/ace-m2/aac-baseline-1044/contract-profile.tsv:4` 的 `sha16` 钉；与 `D-BATCH-03-S07-STDLIB-PIN` 同族，非语言/运行时/产品代码回归。PLAN-1419 保持零代码与零夹具修改，不改测试钉、不冒充全绿。
- **owner**：AAC baseline 1044 / M4 路线图文档钉维护方。
- **关闭条件**：复核 `docs/design/strategy/aac-delivery-roadmap.md` 变更后刷新 `contract-profile.tsv:4` 的 `sha16` 钉，并重跑 `cargo t auto-test-cases case-pilot` 取得 43/43 PASS（以及后续批量回归全绿）。

## D-BATCH-03-S07-STDLIB-PIN — PLAN-1368 规范增量后 S-07 收据钉过期（CLOSED，2026-12-18 PLAN-1370 首败，2026-12-21 PLAN-1400 批量复验）

- **2026-12-19 M3 独立修复**　已核四份规范原义务并修复 18 个引用（`4d39dd56b5`）。组内另有两条 AAC 文档旧摘要，已在 `63068839be` 修复。最终 p985 9/9、auto-test-cases 43/43、ace-adapters 130/130。见[复验记录](../reviews/m3-quality-2026-12-19.md)。保留原首败。

- **2026-12-21 批量复验**　[1400 交付记录](archive/1400-m35-windows-native-abi-acceptance.md)与[批量收据](.last-batch-regression.json)一致。`3d0aafb620` 上 `cargo t all` 35/35 调用、36/36 组、1,674/1,674 执行通过，含 `auto-test-cases + case-pilot` 43/43。`gate_passed=true`，`results.json` SHA-256 `a1a04b54b33e52497e3f7a144a1b7125c6e6e3e6e1591b8627cc14a81749fea9`。

- 现象：2026-12-18 `cargo t all` 批次的 `auto-test-cases` 5/41 红（f9486 快照），全为 `obligation_ledger::tests::p985_*`：`crates/auto-lang/test/cases/ace-m2/m2-cert-985/ab-obligations.tsv:57` 的 `S-07` 钉 `docs/specs/ace-migration/m2-stdlib-data.md` 仍为 `9c71d3d15809c996`，实际 SHA-256 `c909a8acb8f5c92257615b9001c471ee8159d7d95badff969f54eb81c0dc18b8`。
- 归因：该规范在 PLAN-1368 归档提交 `4b08a0e4a7` 追加 §10（+5 行）后未同步收据钉；PLAN-1370 未触及该规范/账本，亦无产品代码改动。
- owner：PLAN-1368（A07c）规范沉淀方 / `obligation_ledger` 钉维护方。关闭条件：按现行 `m2-stdlib-data.md` 内容复核并重钉（或由 owner 决定回滚增量），`auto-test-cases` 完整组与同批重跑转绿；本轮不改测试期望/钉，不将批次计为全绿。



## D-1108-03 — `auto-lang-core` 的 11 个内容 pin 断言红（CLOSED，2026-12-01 PLAN-1108 merge 记录，基面既有）

- **2026-12-13 关闭**。PLAN-1337 bc5b9d67af 保留 985 签收段并重绑经历史逐项复核的内容身份。11 项已迁入 auto-test-cases，正式职责组 38/38，PLAN-1336 主线批次 2e55a572ee9a 的 auto-test-cases 单组通过，批次另有三组失败，详见该计划。

- **现象**：`aac_baseline::tests::v01`–`v06` 与 `obligation_ledger::tests::p985_*` ×5 失败：`docs/specs/ace-migration/m2-certification.md`、`docs/design/59-aac-native-bootstrap-and-compiler-subject.md`、`docs/specs/ace-migration/m2-numbers.md` 的 sha256 与 pin 不符。1162 批次、PLAN-1108 的普通与 prepared 运行身份集合相同。
- **归因**：基面既有。三份文档被改动后未重新钉定；PLAN-1108 未触及这些文档与 pin。
- **影响**：`auto-lang-core` 组横幅恒为 FAIL（1689 执行、11 红），周期批量随之恒红。
- **owner**：`aac_baseline`/`obligation_ledger` 维护方。
- **用户裁定（2026-12-01）**：由维护方统一重钉。先请 985、1096 与 Design 59 的文档维护方确认三份文档的变更，再更新对应 pin。
- **关闭条件**：11 条断言与完整 `auto-lang-core` 复跑通过。

## D-1172-01 — 列表快照的别名去重只覆盖前 64 个列表 cell（OPEN，2026-12-01 PLAN-1172 r3 复审登记）

- **现象**：`mn_coll_epoch_lists_begin` 用栈上 `[u64; 64]` 记每个列表 cell 的原节点位，以同一节点只深克隆一次、其余 `mn_coll_share`。第 65 个及以后的列表 cell 各自克隆。
- **影响**：这些 cell 若与靠前的 cell 指向同一节点，回滚后各自持有一份克隆、别名关系丢失（不会悬垂，也不会重复释放）。当前 W2 原页的根列表 cell 远少于 64。
- **归口**：PLAN-1172 merge 后如出现超过 64 个根列表 cell 的页面，按需把去重改成堆上表或按节点号散列。规范 `auto-ac/native-instance-state.md` §9.4 已写明该上限。

## D-1172-02 — `invalid`／`invalid_frees` 计数在挂起重放路径上会上升（OPEN，2026-12-01 PLAN-1172 r3 复审登记）

- **现象**：回滚时集合节点内**本 epoch 分配**的文本先被文本清扫释放，节点随后释放时对同一缓冲再调一次释放；`GlobalTake` 之后同理。文本运行时对未知指针只计 `invalid_frees` 并忽略，集合运行时对已释放节点只计 `invalid`。
- **影响**：无二次释放、无泄漏，但这两个计数因此上升——**不能**把 `invalid == 0` 当作这些路径的判据。
- **归口**：规范 `auto-ac/native-instance-state.md` §9.5 L7 已具名。若今后要以计数作门禁，需先把清扫与节点释放改为不重叠的记账。

## D-1172-03 — `code-editor` 原页有两个 `CursorMoved` handler，真窗视图投影拒装（OPEN，2026-12-01 PLAN-1172 T-07）

- **2026-12-04 后继**：[PLAN-1225](1225-ace-w2-desktop-remaining-receipts.md) T-05 接页面维护方交付并复验原页。

- **现象**：`examples`/widgets 的 `code-editor.at` 里 `on` 块出现两次 `.CursorMoved`（其一为空体）。组件前门对同一消息只容一个 handler，真窗工具在视图投影处报 `source.age.component-duplicate`。
- **影响**：引擎级装载与该页的游标读回用例不受影响（不经该投影）；真窗只能以去掉重复项的净化副本运行，且游标移动需真实输入、脚本无法合成。
- **归口**：页面自身问题（owner：widgets-gallery 页维护）。去掉那个空的重复 handler 即可让真窗装载通过。

## D-1074-01 — 隐藏 view-model 记录的 free 生成泛型 no-op（CLOSED，2026-12-03 PLAN-1192）

- **现象**：模块 codegen 对未解析的 `T<id>` free 调用生成 `fn a2x_coll_free_T<id><T>(_: &mut T) {}`；038-minesweeper 的 DFS 栈因此通过。隐藏记录不在 `SemanticView` 的公开 record 表中。
- **关闭**：PLAN-1192（`3342814bfe`）为 `Object`/`Dyn` 接入 `a2x_coll_dyn_free` 与幂等 `Drop for A2xStr`，并在 `module.rs` 移除泛型 no-op 兜底改为 `a2r.module.unresolved-free` 失败关闭；`plan1192_hidden_record_free`（5 轮 `live_str_bytes == 0`，2.97s）、`cargo t ace-a2x`（432/432）与 `038-minesweeper` A2R 真窗（`frames=42`, `errors=0`）均通过。

## D-1074-02 — package 页的整页视图/文本/列表仍由 package 引擎承载（CLOSED BY RULING，2026-12-03 PLAN-1068）

- **现象**：`a2r_overlay` 保留 package 引擎的 view/text/list 投影，A2R 模块只接管 state/handlers；文档类页面的子组件和列表数据不在 A2R 内计算。
- **实证与裁定关闭（2026-12-03）**：PLAN-1192 已提交 `038-minesweeper` A2R 真窗实证（`engine=a2r`, `module_sha256=bfd23db3384946356d8b51240a1437270fd8a9c01f682b3ceb3b54be1fed777b`, `frames_rendered=42`, `elements=175`, `states=17`, `dispatch_log=2`, `errors=0`）。2026-12-03 用户正式裁定（PLAN-1068 T-04）：**接受 `a2r_overlay` 对称口径（与 AC `D-1097-05` 一致）满足 W3 静态/标量页 required**；仅当 A2R handler 改写列表/记录且视图依赖读回时另立状态读回项。本条按裁定关闭，规范同步落 `docs/specs/ace-migration/m2-autoui.md` §15。
- **owner**：`auto-ui` A2R 宿主与 A2R List/record 状态面。

## D-1074-03 — `012-clock`/`013-todo` 转出 PLAN-1172 线（OPEN，2026-12-01 用户裁定）

- **现象**：012 需 `auto.widget.storage.get.v1` 宿主 storage；013 需 `ace.desktop.todo-binding` 本地 Todo 服务。A2R 模块本身可构建，卡在 B 层宿主服务。
- **裁定**：2026-12-01 用户裁定按 W2 先例自 W3 分母转出到 **PLAN-1172 线**；W3 以 **80 通 ＋ 2 转出**签收。
- **owner**：PLAN-1172 线（归档计划的历史 owner；按新 host-service 计划接收）。
- **关闭条件**：A2R/宿主接通 storage 与 Todo 服务，两页在原产品入口真窗通过（帧、交互、错误、资源），按 W1/W2 原行回补并更新 W3 收据；在此之前不计 PASS。

## 相关既有债

- **D-1145-04**（AV `verify/mir.ownership-required` vs A2R 真实运行）：`1145.move-transfer-value`、`1145.repeat-move-keeps-source-live` 在 A2R 视图为值运行、AV 视图为拒；本计划未重新裁定，SD-01 需引用。
- **D-1145-06**（AV 自身红）：`legacy.cookbook.asynchronous.002_timeout` 的 AV oracle 以 `verify.type-mismatch` 失败，已从 A2R 义务分母排除（429 → 428 规范分母）。


## D-1068-C-RUNTIME-PIN — A2C scalar C runtime 认证固定值漂移（CLOSED，2026-12-04 PLAN-1068 `a40d5c8002`）

- **现象**：`ace-a2c-abi` 的 `admitted_text::tests::runtime_admission_preserves_bytes_and_the_certification_pin` 冻结组 8/9，阶段前主分支 `b3f3faf9b9` 单项重放同样失败。实际哈希 `0a4f68e30d7c445f2772ba480b4ac828c9dc6e27489e39af27ba40dc5a440299`，认证固定值 `bd260a8b7d62f2b2956488fdeabffcf027605da89608ff81865cf8a8151de12d`。原 scalar runtime、准入测试和 ABI 固定值文件在 T-06 Linux 控制台阶段逐字节一致。
- **owner**：A2C/ABI 认证，供 [PLAN-1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 总体验收追踪。最近 scalar runtime 变更来自 PLAN-972。
- **关闭记录（2026-12-04，PLAN-1068 `a40d5c8002`）**：逐提交核实 `fca54b769a..HEAD -- experimental/ace/crates/a2x-c/src/runtime.rs` 全部变更均来自已复审合入的 `PLAN-972`（`603b14d41a`/`72fa9f73cb`/`82d032c8e7`），同步重钉 `experimental/ace/crates/abi/src/source_foreign.rs`（`CERTIFICATION_C_RUNTIME_SHA256`）与 `experimental/ace/crates/a2x-c/src/admitted_text.rs` 至 `0a4f68e30d7c445f2772ba480b4ac828c9dc6e27489e39af27ba40dc5a440299`。实测 `ace-a2c-abi` **9/9 PASS**（0 fail）。

## D-1177-01 — 029 AC 入口仍卡在动态行列表的 move-required（OPEN，2026-12-01 PLAN-1177 实查）

- **2026-12-04 后继**：[PLAN-1225](1225-ace-w2-desktop-remaining-receipts.md) T-04，Gallery 动态行。

- **现象**：`AUTO_UI_ENGINE=ac … ace_node_desktop_window --project examples/ui/029-photo-gallery/src/front/app.at` 首错
  `bind source.move-required: app::app:534:27 / 551:27 / 1177:22`（另有 `source.type-mismatch … found Str`，`749:51` 等）。
  三个点都是 handler 内 `var dlist/plist/rows = []` ＋ 记录字面量 push，来源是 JSON 动态值（`data.dirs ?? []`）。
- **归因**：AC 事件前门把裸 `List` model 字段按 `model_list_type` 定成 `List<Str>`；029 的 `dirs/photos/gal_records`
  是行列表，行字段来自动态 JSON，落 `List<Str>` 即同时触发元素型与所有权拒。这是**动态元素载体**面
  （D-1097-24/25 同族），不是 PLAN-1177 的显式 owned 拼写面（该面已修复：`rows[i].clone()`）。
- **owner**：[PLAN-1175](1175-ac-w2-dyn-state-and-text-readback.md)（dyn 元素状态根值型与读回）。
- **关闭条件**：029 在 AC 入口越过 `534/551/1177` 三处 `source.move-required`（或按合同具名排除）；有定向用例。
- **重放**：`AUTO_UI_ENGINE=ac ACE_TEXT_RUNTIME_LIB=<prepared>/ac_text_runtime.lib ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB=<prepared>/ace_collections_runtime.lib ace_node_desktop_window --project examples/ui/029-photo-gallery/src/front/app.at --instances 1 --min-frames 1`。

## D-1177-02 — 026 AC 产品入口的组件包前门拒绝（OPEN，2026-12-01 PLAN-1177 实查，先于本计划）

- **现象**：`--project examples/ui/026-database/src/front/app.at`（`AUTO_UI_ENGINE=ac` 与默认引擎同）报
  `source.syntax: expected fn, found widget`；`ac_page_units` 单元闭包车道前移到
  `source.module-symbol module components::browse_data: unknown type Val`。
- **先于本计划**：用 2026-12-01 13:02 由**未改动主检出**建出的 `ace_node_desktop_window.exe`
  （sha256 `a9e73e3534ba5dfc…`）重放同为 `expected fn, found widget`，与本计划改动无关；007/026 的组件包单元素面属
  PLAN-1097 T-03b P-02 之后的包前门工作。
- **owner**：AutoUI/AutoLang 组件包前门（待立项）；985 的 AC W2 026 行保留待交。
- **关闭条件**：026 产品入口越过该结构/单元面到达借用与所有权面（或按合同具名排除）；有定向用例。
- **重放**：同上命令，`--project examples/ui/026-database/src/front/app.at`（如需 `--sqlite-db <path>`）。

## D-1177-03 — 状态根车道的记录列表元素读仍是 Cell 映像（**已关闭 2026-12-01：PLAN-1177 T-02 记录元素读桥**）

- **现象**：`let one Item = .rows[0].clone()` 在 AC 状态根真 PE 上可构建且不报错，但副本是坏的：
  读回 `.rows[0].name` 得 `249`（1 字节垃圾）、`count` 得 0，源元素 `remove` 后副本文本悬空。
  MIR 为 `ListPlace → PlaceGet { dst: Record } → Clone { src: Record }`；`PlaceGet` 的 Stateful
  降级把元素 Cell 映像（bits/owned）直接写进记录槽（`def_element_from_cell` 的 `SlotRep::Agg`
  分支 `copy_cell`），随后的 Record `Clone` 按记录布局深拷贝，复制到的是 Cell 头而非记录字节。
- **归因**：状态根车道缺**类型化记录元素读桥**（与 D-1097-15 的文本元素桥同族）。`mn_coll_field_get`
  已能把记录节点的字段取出成 Cell，但 lowering 尚未按目标记录类型逐字段物化。
- **owner**：AC 状态车道元素读桥（待立项；与 [PLAN-1175](1175-ac-w2-dyn-state-and-text-readback.md) 的
  dyn 值型面相邻但不同：这里是**有类型记录**元素）。
- **关闭条件**：`rows[i].clone()`（及只读字段投影）在状态根真 PE 上得到正确副本；`acmod_state_lane`
  定向正例由当前 `a_record_clone_binds_as_an_independent_copy`（记录值路径，已绿）扩到元素视图路径。
- **重放**：`ace-native` 组内以 `Item { name, count }` + `var rows []Item` 的 `.Dup` 臂
  `let one Item = .rows[0].clone(); .kept = one.name` 构建 `acmod::build_root` 并读回。
- **关闭记录**：`lower.rs::def_record_node` 在 `def_element_from_cell` 的 `SlotRep::Agg` 分支按
  MIR `Record` 类型逐字段解包（`mn_coll_field_get` → 标量直拷／owned 文本 `mn_coll_str_copy`＋
  `ac_rt_own_from_lit`／嵌套记录递归／嵌套列表 `mn_coll_clone`），并释放每个保留的字段 Cell。
  定向用例 `acmod_state_lane::a_whole_element_record_view_clone_is_an_independent_copy` 由红转绿
  （撤掉该分支时副本读到 `249` 垃圾、`count=0`）。

## D-1173-01 — 同一 AC handler 内连续两次 JSON 记录/列表解码重放触发 `-1019`/`-1029`（OPEN，2026-12-01 PLAN-1173 实测）

- **2026-12-04 后继**：[PLAN-1225](1225-ace-w2-desktop-remaining-receipts.md) T-02，Notes 与多段 JSON 重放。

- **现象**：单 handler 内先 `create_card(.draft).await`（POST JSON 解码 `Card`）再 `.cards = all_cards().await`（GET JSON 解码 `[{"id":1,"title":"alpha"}]`）时，第三次尝试（两条都在 journal 命中）在 `all_cards` 的 `DynTake`/`ObjectGet` 返回 `-1019`/`-1029` 并回滚；同一源拆成两个独立 handler（`Create` + `Load`）或 `all_cards` 返回 `[]` 或纯文本两段 await（`acmod_host_lane::a_package_derived_page_suspends_on_explicit_await_and_bare_await_stmt`）均正常通过。
- **owner**：AC JSON/DynTake 多段重放（待立项）。
- **关闭条件**：单 handler 内连续两次带 JSON 记录/列表解码的 `.await` 端到端通过并入 `ace_node_desktop_ac_http`。

## D-1173-02 — 015-notes AC 后续卡点：列表记录元素含嵌套 `List<Str>` 字段 `Note.tags`（OPEN，2026-12-01 PLAN-1173 T-03 实测）

- **现象**：015-notes 清除 `found future` 首错后，AC 入口（`AUTO_UI_ENGINE=ac ace_node_desktop_window --project examples/ui/015-notes/src/front/app.at`）推进到 `mn.unsupported.acmod.state.unsupported-element: field 'tags' of list element record 't_rec_t4_backm3_api_Note' has type List<Str>, which has no host value form`。
- **owner**：AC 状态根嵌套列表值模型（待立项）；985 的 AC W2 015 行保留待交。
- **关闭条件**：状态根 `List<Record>` 元素读回支持嵌套 `List<Str>` 字段或按合同具名排除，015 原页复验通过。

## D-1173-03 — 019-video-app / 023-realworld AC 后续卡点：`Option<T>` native lowering（OPEN，2026-12-01 PLAN-1173 T-03 实测）

- **现象**：019-video-app 与 023-realworld 清除 `found future` 首错后，AC 入口推进到 `mn.backend.lowering: slot 3 type 8 (Variant Option) is outside the mn data/owned surface`。
- **owner**：AC 可选记录 lowering 面（与 [PLAN-1174](1174-ac-w2-store-field-projection.md) 相邻）；985 的 AC W2 019/023 行保留待交。
- **关闭条件**：stateful 车道支持 `Option<T>` 变体槽或原页经受检等价投影落地，019/023 原页复验通过。

## D-1173-04 — 022-kanban AC 后续卡点：路由壳件条件视图 `view-cond-unsupported`（OPEN，2026-12-01 PLAN-1173 T-03 实测）

- **现象**：022-kanban 清除 `found future` 首错后，AC 模块已完成构建、导入审计、装载与 `init`（零泄漏），随后 AutoUI 路由壳件检查报 `ace.desktop.view-cond-unsupported: conditional routed shell at byte 2281`（`app.at` 标题栏 `if .dark_mode { text "🌙" } else { text "☀️" }`）。
- **owner**：AutoUI 路由壳件视图投影（待立项）；985 的 AC W2 022 行保留待交。
- **关闭条件**：路由壳件视图支持条件文本节点，022 原页复验通过。

## D-982-01 — PLAN-982 收口具名残余与环境测试钩子登记（OPEN，2026-12-02 PLAN-982 T-05 登记）

- **现象与边界**：
  1. **桌面窗口自动化验证 env 钩子**：`auto-ui-runtime/src/ui/ace_node_desktop.rs`（`run_node_desktop_window`）在产品二进制内暴露 `AUTO_UI_SCRIPT`、`AUTO_UI_EVIDENCE_PATH`、`AUTO_UI_HOLD_MS`、`AUTO_UI_MIN_FRAMES`、`AUTO_UI_INSTANCES` 供 CLI 真窗自动化测试使用（未设时零行为变化）。
  2. **多单元 Iced CLI 边界**：`auto-ui-tools/src/iced_a2r.rs` 当前服务单入口组件工程（001/002/005/010 等），对 `src/front/` 含兄弟 `.at` 单元的工程前置具名拒绝 `ace.iced/multi-unit-unsupported`（不静默生成不匹配包收据）。
  3. **既有跨计划残余索引**：Web Vue lane 底稿仍复用 `VueGenerator`/`TypeScriptTrans` 且 `pages/`/`widgets/`/`stores/`、`computed`/`watch`/`setup` 沿 `D-1072-02` 追踪；`clib` 模板 materializes 存量红属 P583 线；`auto gen`/`auto build` 对未迁移目标（jet/ark/vscode）在候选态未设统一拒门（A2Ark/A2Jet 按 2026-11-19 裁定记 Demo，IAR/GHS 延期，PY 产品面按 r7 裁定 N/A）；默认发行切换与旧链退役归 PLAN-986/987。
- **owner**：AutoMan / AutoUI 后续演进（PLAN-986/987 与多单元 Iced CLI 切片）。
- **关闭条件**：①桌面测试钩子收归受控 feature/调试开关或写入长期宿主契约；②`iced_a2r` 接入 `build_package_module` 多单元包收据并通过多单元 Iced CLI 验收；③其余跨计划项随 `D-1072-02` 与 PLAN-986/987 关闭。
- **状态**：open（均已 fail-closed 或具名裁定，不阻塞 PLAN-982 交付）。

## D-1174-01 — 017-chat / 018-book-reader AC 后续卡点：`try/catch` 语言错误展开 `mn.invoke`（OPEN，2026-12-02 PLAN-1174 T-03 实测）

- **现象**：017-chat 与 018-book-reader 清除 `field st_contacts/st_books is []` 并通过全部前端绑定/派生/验证后，AC 入口推进到 `mn.backend.lowering: d___age_ev_on_SendMessage / d___age_ev_on_St_AddBook: mn.invoke: language-error unwind is supported by AV`（来自 `try { Http.post(...) } catch { }`）。
- **owner**：AC stateful 车道 `try/catch` / `Invoke` 展开面（待立项）；985 的 AC W2 017/018 行保留待交。
- **关闭条件**：stateful 车道支持 `Invoke` 语言错误捕获或原页改走受检 `back.api` 非 `try` 形态，017/018 原页复验通过。

## D-1174-02 — 021-blog-viewer AC 后续卡点：`St_AddPost` 10 字载荷帧超出 7 字上限（OPEN，2026-12-02 PLAN-1174 T-03 实测）

- **现象**：021-blog-viewer 清除 `found future` 与 `?Article` 并成功构建出完整 AC Windows PE DLL、通过导入审计后，`AcGuestEngine::load_from` 拒绝 `handler 'St_AddPost' has frame (["i64", "i64", "i32", "i64", "i32", "i64", "i32", "i64", "i32", "i64", "i32"]) -> ["i32"]`（5 个 `str` 形参 = 10 载荷字，超过 PLAN-1167 D-1167-07 的 7 载荷字帧上限）。
- **owner**：AutoUI `AcGuestEngine` 载荷帧上限扩展（待立项）；985 的 AC W2 021 行保留待交。
- **关闭条件**：`AcGuestEngine` 统一字视图扩展至支持 ≥10 字载荷帧（或 `AddPost` 改用记录载荷），021 原页复验通过。

## D-1175-01 — 028-launcher AC 后续卡点：列表记录元素含嵌套 `List<Str>` 字段 `PaletteItemsRow.keywords`（OPEN，2026-12-02 PLAN-1175 T-03 实测）

- **现象**：028-launcher 越过 `state cell ranked has dyn elements` 后，AC `--source` 入口推进到 `mn.unsupported.acmod.state.unsupported-element: field 'keywords' of list element record 't_rec_t3_appm3_app_PaletteItemsRow' has type List<Str>, which has no host value form`（与 015-notes `D-1173-02` 同族）。
- **owner**：AC 状态根嵌套列表值模型（与 `D-1173-02` 同族，待立项）；985 的 AC W2 028 行保留待交。
- **关闭条件**：状态根 `List<Record>` 元素读回支持嵌套 `List<Str>` 字段或按合同具名排除，028 原页复验通过。

## D-1176-01 — 003-converter AC 后续卡点：`math.round` 未接线与 `float` 载荷帧（OPEN，2026-12-02 PLAN-1176 T-03 实测）

- **现象**：003-converter 越过视图事件绑定拒绝（`source.age.widget-view-unsupported: cannot execute this event binding`）后，AC `--project` 入口推进到 `source.module-symbol: unknown function std::age_math.round`（`app.at` 两个 `oninput` lambda 体内的 `math.round(...)`）。即使补上该内建，其 `oninput` lambda 绑定的是 `double` 字段，载荷为 `f64`，而 AC 派发帧只载 `i32` 标量与借用 `Str`（PLAN-1167 D-1167-07），派发时将以 `acmod.call.rejected: a F64(..) cannot cross as i32` 具名拒（同一拒绝已在 `ac_node_desktop_dispatches_inline_view_lambdas_from_the_package_face` 以 `F32` 载荷钉住）。
- **先于本计划**：PLAN-1176 之前 003 在更早的视图绑定处即失败，这两道门从未被触达。`age_math` 在 AutoUI `crates/auto-ui-runtime/src/ui/` 中无任何接线（`grep age_math` 零命中）。
- **owner**：① AutoUI prep 的 `math.round` 接线（待立项）；② AC 载荷帧的浮点载荷（与 `D-1173-03` 的 `Option<T>` 同属 native 值面扩展，待立项）。985 的 AC W2 003 行保留待交。
- **关闭条件**：`math.round` 在 AC 包面可解析，且 `double`/`float` 绑定字段的 `oninput` lambda 可从窗口键入派发并读回换算结果；003 原页在 `--project` AC 入口 `exit=0`。

## D-1181-01 — 直接 AC Linux 普通语言车道尚未适配 `closures_lower` 与 `sched-runtime` 臂（CLOSED，2026-12-08 PLAN-1267）

- **现象**：PLAN-1181 在 `native/src/linux_lang.rs` 与 `no_std` Linux 运行时中交付了直接 AC 普通语言的通用臂与集合/动态值臂（覆盖 `01_controls` 与 `02_basics` 全部 21 条活跃直接 AC 检查），但 `closures_lower`（闭包车道）与 `sched-runtime`（调度器语言路由）仍仅实现 Windows COFF/Win32 腿。
- **进展（2026-12-06 PLAN-1251）**：`closures_lower` 部分关闭——直接 AC Linux 车道已按 `closures → collections → generic` 路由闭包车道并安装语言 nonce 与 `DynAuto`；本批 8 条闭包/字符串/映射检查在 Aunix 直接 AC 通过。`sched-runtime` 仍仅 Windows，保持 OPEN。
- **owner**：ACE Linux 后续语言批次（Batch B `05_calls`+`06_functions`+`09_patterns`，51 Case / 152 检查，待立项；`17_async` 独立批次）。- **关闭条件**：`closures_lower` 参数化 `MnOsTarget::LinuxGnu` 且 `sched-runtime` 具备 Linux 静态运行时，对应模块活跃直接 AC 检查在 Aunix 原生通过。
- **关闭记录（2026-12-08 PLAN-1267，合并提交 644d0344c3eabdb469b718d9503de04d9dd59fb0）**：代码提交 `14b9f7b3cf` 交付 `experimental/ace/crates/sched-runtime` Linux x86-64 `no_std` 原始系统调用运行时（`mmap`/`futex`/`clone`/`nanosleep`/`gettid` TLS/`write`/`exit_group`）、`native/src/{emit,sched,linux_lang}.rs` `sched` ELF 臂与 `CallConv::SystemV` 参数化、`prepare_ace_linux.py` 交叉构建链路及 `ace_linux_suite.py` `MN-LANG-EXIT`/`a2x.program-exit` 诊断判定。Aunix `t04/bundle-async` 实跑 `105 PASS / 0 FAIL / 19 SKIP`（`work_leftovers: []`），Windows `case-ac-language-parity` 528/528、`case-a2r-language-parity` 544/544、`case-ace-m2-scheduler-968` 11/11 与 `infra-fixed` 全部通过。

## D-1181-02 — 固定组 `--prepare-only --debug-tools` 与默认档准备共用工具钉住目录导致哈希冲突及 `runtime-dev` 身份戳不符（OPEN，2026-12-02 PLAN-1181 merge 门观测）

- **现象**：同一工作树先后执行默认档与 `--debug-tools` 档 `scripts/fixed-tests.py --prepare-only` 时，两档对 `mn-worker`/`prepare-av-providers` 等工具落入同一 `experimental/ace/target/test-groups/prepared/<key>/tools/<name>` 钉住目录，后一次准备覆盖副本而前一次收据仍保留旧哈希，导致 `verify_prepared` 报 `tool artifact missing or tampered`；此外 `--debug-tools` 档运行 `ace-native` 时，测试进程对 `ace_collections_runtime.lib` 报 `PREPARATION_REQUIRED: missing or stale runtime-dev runtime`（身份戳与测试进程计算值不符）。
- **owner**：固定组准备基础设施（`scripts/test-governance/prepare_tools.py`、`collections_runtime.rs` 身份轴）。
- **关闭条件**：默认档与 `--debug-tools` 档钉住目录按工具档隔离，且 `--debug-tools` 档生成的 `ace_collections_runtime.identity.json` 与测试进程一致，`cargo t ace-native --run-prepared <debug-manifest>` 零 `PREPARATION_REQUIRED`。


## D-1103-01 — 动态 Gallery G05–G12 的 A2R Play 车道（CLOSED，2026-12-02 PLAN-1103 动态相位）

- **关闭记录**：47 个发布变体对账为 14 静态 + 33 动态；33 个动态变体全部经 `a2r.world/1`
  组合源车道在 Play 实跑（`behavior_backend=a2r`、Running、accepted=1，
  `dynamic-matrix.json` SHA256 `bc062f23…`）。G12 HUD 的 `List<List<int>>` 元素 `push`/下标写
  经排他 place 修复：`ListSet/ListPush/ListInsert/ListRemove/ListClear` 走
  `a2x_coll_list_borrow_elem_mut`，模块全局占位发 `&mut AGE_GLOBAL_*`，错误路径空 free schedule。
  逐变体 626 条 oracle 重放移入 D-1103-05。

## D-1103-05（已闭） — 33 个动态变体的逐变体 receipt oracle 重放（CLOSED，2026-12-02 PLAN-1103 T-03）

- **现象**：33 个动态变体已全部通过 A2R Play 启动；G05/2d 三变体的 39 条、G05/3d
  `segment`/`sweep`/`segment-changed` 的 38 条、G06 三变体的 16 条、G07 四变体的 15 条、
  G08 四变体的 22 条、G09 四变体的 18 条、G10 textures 9 条与 animation 7/8 条已按 A2R
  观测重放（G05/3d 38 条中 wrong-kind getter 与 11 点 trace 逐点清单为具名精度缺口；
  overlap token t0/normal 已闭；G10 余 fourclips/callback 见 D-1103-06）。
  G11 四变体已完整重放（2d 59 条、3d 28 条）；G12 audio 8/8 与 hud H01–H12 已完整通过。
  G10 fourclips/callback 见 D-1103-06。
- **owner**：PLAN-1103 T-03（逐变体 oracle 重放与负控）。
- **关闭记录（2026-12-02，具名残余）**：G05–G12 共 33/33 变体已重放；G12 audio 8/8、
  hud H01–H12、G10 fourclips 6/6 均通过。**残余**：G05/3d wrong-kind getter（需组合
  provider）与 11 点 trace 逐点清单以 12-tick moved-target 等价覆盖；G10 callback
  high-water 为 AC VM 专有，A2R 以每 tick 预算重置与资源 union/stale 断言覆盖。故本项是
  “closed with named gaps”，不是 626/626 字面全量。

## D-1103-06（已闭） — G10 animation 的 A2R 控制世界与 callback 指标（CLOSED，2026-12-02 PLAN-1103 T-03）

- **现象**：G10 animation battery 移植到 A2R 后，`original_four_clips_source_gpu` 的控制世界
  在 `app_update` 以 API error 45 失败（node 524289 argument 1）；诊断显示 `ag_visual_pose(1,
  slot,...)` 的 slot 由 `ag_object_spawn(0,2,...)` 创建，而 scene 对象 2 是无动画的 ground
  cylinder，`_ag_vis_refresh` 找不到该 template 的 visual 映射。将模板改成对象 1（hero model）
  后可越过 fault 45，但 `content.instances` 为 13 行而 oracle 期望 12（2*mesh_count），
  A2R 的实例行/文档叶去重语义仍与原控制不一致。该行仍 `#[ignore]`；
  `resource_union_budget` 的 callback high-water 指标在 A2R 直接 lowering 下不发布，其余
  resource-union/stale-identity 断言通过。textures 9/9 与 animation 其余 7 条通过。
- **owner**：PLAN-1103 T-03。
- **关闭记录（2026-12-02）**：fourclips 控制改用 hero model template、控制 scene 去掉静态
  ground（实例行恰为 2*mesh_count），并修正 instance base 为文档叶 0；`g10b_original_four_clips`
  与其余 5 条 animation 测试 6/6 通过（49.76s，auto-ui `7fb9fd9d`）。callback high-water
  确认为 AC VM 专有（A2R 无 callback slices）；receipt 口径记 AC-only，A2R 以每 tick 预算
  重置与资源 union/stale 断言覆盖。

## D-1103-07（已闭） — G11/G12 trigger/collection 事件路径在 A2R 首次交付时失败（CLOSED，2026-12-02 PLAN-1103 T-03）

- **现象**：G11 2d battery 在 walk 中 `_ag_tick` 返回 -1（首次 event/collection 路径）；
  G11 3d 的 main/alt walk 在约 tick 108 触发事件时 fault，后续 `resume requires idle Paused`；
  3d 其余 4/6 测试（import、triple、geometry、generation/stale、budget）通过。阻塞点位于
  `ag_event_next/pair/phase` 与 `ag_object_spawn/despawn`、`ag_trigger_bind` 组合的事件交付。
  G12 audio/hud 四变体同样在首次 collection 事件时 `_ag_tick` 返回 -1（audio main source
  42456729…、hud main `_ag_trg_b4`），因此 G11+G12 共 8 变体均被此缺口阻塞。
- **owner**：PLAN-1103 T-03。
- **关闭记录（2026-12-02）**：根因是 collections 工作预算按 Run 生命周期共享而非每
  callback 重置；`a2x_coll_reset_budget()` 在 `_ag_tick` 入口重置（auto-lang `6640d0b9a5`，
  driver `3d64e249`）。G11 2d 59 条 / 3d 28 条全量通过；G12 audio 核心 cue/PCM 与 hud
  walk 通过。事件交付缺口关闭；G12 完整 receipt oracle 的余量归 D-1103-05。

## D-1103-08（已闭） — A2R 缺少 audio2d checked frame contract（CLOSED，2026-12-02 PLAN-1103 T-03）

- **现象**：G12 audio 的原始 receipt 走 `autographics.audio2d/1` 场景（scene/7 三 cue 共享
  bank）。A2R Play 启动该 API 时返回 `AC playback has no checked frame contract for
  autographics.audio2d/1`；33 变体矩阵中的 audio 产品实际是 `audio-node` 的 hud2d 迁移链
  （scene/8）。因此 G12 audio 原 8 条 receipt oracle 不能在 A2R 直接逐条重放，当前仅以
  audio-node 产品验证 cue packet/PCM 核心（2 条）。
- **owner**：PLAN-1103 T-03。
- **关闭记录（2026-12-02）**：`admitted_api` 加入 `Audio2V1/Audio3V1`（auto-ui `29c8944f`）；
  原始 audio2d scene 注入 behavior 块后在 A2R 启动，g12a 8/8 oracle 全通过（57.37s）；
  g12b hud H01–H12 全通过（124.04s）。

## D-1103-02（已闭） — 混合 Showcase 的 A2R 混合区域宿主（CLOSED，2026-12-02 PLAN-1103）

- **现象**：1099/1102 已交 Showcase 的 AC 混合区域窗口（`mixed_regions_window --ac-load`）与迁移闭包；
  A2R 侧没有混合区域宿主 arm，A2R graphics service 表也未交；显式 Tick、区域挂卸/重挂、2:1 实例与
  组合 GPU 未在 A2R 上运行。
- **owner**：PLAN-1103 T-02 剩余面（AutoUI `mixed_regions_window` 的 A2R arm）。
- **关闭记录（2026-12-02）**：`node_mixed_regions::ac::build_a2r/open_a2r` + NodeUiApp
  `Behavior::A2r` 接通；`mixed_regions_window --a2r-build/--a2r-load` 以 A2R 模块进入同窗。
  实跑 `--frames 518 --report`：`behavior_backend=a2r`、`frames=518`、`callbacks_total=7`、
  active_regions 4（Showcase#layer2d/layer3d + pair/a/b dial）、`passed=true`、failure null
  （auto-ui `43b52618`）。

## D-1103-03（已转） — MAP/ASSET/PBR/CLIP 的 A2R graphics service 车道（DEFERRED → PLAN-1187，2026-12-02 范围裁定）

- **现象**：四能力的 AC 玩家与 A2R 静态资源身份已存在。2026-12-02 进展：a2x-rust 已发射
  `AgeGfxLane::HostAlgorithm` 调用（`RExpr::AgeHost` + `a2x_age_host_call` + 端口 record
  字段 getter），`A2rHostFrame` 扩为 args[8]/results[32] 并由 `a2r_call` 转接 asset/graphics
  表；`query2d.sweep` 最小 CPU 对拍返回 node=42；`assemble_event_program_module_with_hook`
  导出 `a2r.hook.v1`，`A2rAssetGuest` 可 `call_hook`。尚缺 A2R tilemap/scene guest 的
  camera/map_files/tick/state-root 语义、`--a2r-load` 玩家臂与四能力原 oracle。
- **owner**：PLAN-1187（design 71；16 op host lane + component hook/camera/guest + players）。
- **关闭条件**：由 PLAN-1187 完成；四能力经 A2R 真窗口/GPU 通过原检查与负控并交
  `IF-AGE-GFX-A2R/{MAP,ASSET,PBR,CLIP}`。Plan 1103 仅登记延后，不将其冒充完成。

## D-1103-04（已闭） — 独立复审独立性（CLOSED，2026-12-02）

- **现象**：此前 fresh 子代理因账户 5 小时配额中断，未产出判定。
- **关闭记录（2026-12-02）**：独立子代理复审已执行；首轮 FAIL（独立性/转让表述/spec 矛盾/
  预合并/措辞），修正后重审 PASS。记录见 `docs/plans/archive/1103-*.md` §9；AC-03 接受三处
  具名残余（G05/3d wrong-kind、11 点 trace 等价、G10 callback AC-only）。
- **owner**：PLAN-1103 T-04 完整复审（配额恢复后重派独立 reviewer）。
- **关闭条件**：独立 reviewer 对 T-02/T-03 完整分母与阶段代码给出可复核判定并记录。

## D-1182-01 — AC-07 的动态槽优化子句未实现（OPEN，2026-12-02 PLAN-1182 复审）

- **现象**：AC-07 除"性能基线落账"外还要求"可证明冗余的 `Pack → Take` 已消除、循环内容器
  标签只检一次"。本轮只完成前者：三条基线 × 两引擎的首次/热跑/峰值内存已入计划 §9，
  但**没有做任何 Pack→Take 消除或循环标签单次检查的改动**，也没有包/取计数的前后对比。
  `coerce_dynamic` 的首行短路已滤掉全部"同类型/两侧非 Dyn"的恒等转换；剩下会发
  `dyn_cast` 的两类（`Dyn→T` 是必需的 take、`T→Dyn` 是必需的 pack）都不可省，因此这一
  子句需要的是**未做的优化工作**，不是审查能发现的遗漏。
- **owner**：PLAN-1182 后续批次（或 PLAN-984 B-SHELL 承接）。
- **关闭条件**：给出可指认的消除点（源码位置 + 前后 IR/计数对比），并证明动态列表进入循环
  时容器标签只检一次；分配次数需先加引擎侧计数器（外部不可观测，本轮记 NOT_MEASURED）。

## D-1182-02 — 分配次数未测（OPEN，2026-12-02 PLAN-1182 V-PERF）

- **现象**：AC-07 / V-PERF 要求"冷编译/热运行/分配/峰值内存分列"。前三项与峰值内存已测，
  分配次数外部不可观测，需引擎侧计数器钩子；本轮如实记 `NOT_MEASURED`，没有拿间接指标顶替。
- **owner**：PLAN-1182 后续批次。
- **关闭条件**：加计数器并以同一批三条基线取数入计划。

## D-984-01 — 默认引擎 AutoVM 没有实现 `parse_u64`，按 1182 方言改写的示例在默认引擎上数字为 0（OPEN，2026-12-02 PLAN-984 B-SHELL 有内容夹具实测）

- **现象**：PLAN-1182 裁定 7 让脚本用 `"7".parse_u64()` + `is` 匹配取代退役的 `.to_uint()`。
  `av` 上得到 7；默认引擎 AutoVM 的方法表只有 `parse_int`（非 Option），`parse_u64` 静默落到
  `None` 分支。实测 `csvsum sales.csv region amount`：`av` = `west | 17 | 2`，默认引擎 =
  `west | 0 | 1`；`filestats` 的"总计"在默认引擎上由原版 legacy 的 1 变成 0（legacy 的其余聚合
  脚本在默认引擎上本就输出错位或 0）。两引擎没有共同的字符串转整数方法（`av` 不认
  `parse_int`，报 `source.undefined`）。空目录下两边都一致，所以只跑空目录的矩阵看不到。
- **现状**：`examples_av` 的 `contract__csvsum_sums_each_group_on_av` / `…filestats…` 固定了
  `av` 的正确数值，并把默认引擎的 0 写成具名断言；默认切换（PLAN-986）之前默认引擎用户
  跑这些示例拿到的是错数。
- **owner**：语言侧 AutoVM（给 AutoVM 补 `parse_u64`，返回可被 `is` 匹配的 Option 值）；或在
  986 切默认时随切换消失。不是脚本缺陷，不在 B-SHELL 内顺手改。
- **关闭条件**：默认引擎上上述两个 `contract__` 的默认引擎腿给出与 `av` 相同的数值，断言
  改为两引擎同值；或 986 切默认后删除默认引擎腿并把本条记为随切换关闭。

## D-984-02 — `system("find …")` 在 Windows ash 上返回空，git-batch / fmt-check 找不到东西（OPEN，2026-12-02 PLAN-984 B-SHELL 有内容夹具实测）

- **现象**：夹具里放两个真实 git 仓库，`git-batch .` 在两个引擎上都输出"没有找到 git 仓库"
  并 `exit(1)`；`fmt-check` 对含两个 `.rs` 的 `src/` 输出"没有找到 .rs 文件"。`find` 经
  `system()` 并非普遍返回空（`find src -name "*.rs" -type f` 有结果，`examples_parity` 的
  find 用例通过），是两处各自的原因：(a) `fmt-check` 的 `find … 2>/dev/null | sort || true`
  这条链在 ash 上输出为空；(b) ash 内建 `find` 对 `-name ".git"` 返回空（同样的查询换成普通
  目录名能列出）。两引擎行为一致，不是引擎差异，是示例在 ash 上的既有局限（原版脚本的发现行
  未改写，但原版在有内容夹具上的输出本轮未复测）。
- **现状**：`examples_av` 的 `contract__git_batch_finds_no_repository_on_either_engine` 与
  `contract__fmt_check_finds_no_file_on_either_engine` 固定了当前行为。
- **owner**：auto-shell（`find` 经 `system()` 的可达性），或示例改用 `ls … | where type == dir`
  做目录发现。B-SHELL 未改发现逻辑。
- **关闭条件**：`find` 经 `system()` 返回与平台 find 相同的条目，或示例改写后该 `contract__`
  断言两仓库被各报告一次、汇总为 `2 成功`。

## D-984-03 — `ash-gui/ash-server` 脚本引擎选择与安装产物 GUI 复验（PARTIAL-CLOSED / PENDING-986-SMOKE，2026-12-03 PLAN-984 B-CLOSURE-ASHGUI）

- **原现象**：`ash-gui/ash-server/src/worker.rs` 两处都以 `auto_shell::Shell::new()` 建壳，没有
  环境变量或请求字段能把引擎设为 `av`；引擎只能经 `--script-engine`（CLI）或
  `Shell::set_script_engine` 选择。
- **已落地进展（2026-12-03，`B-CLOSURE-ASHGUI`）**：
  - `auto-shell main@bcbada0` + `auto-lang master@ff89f833ab`（`AV_TEXT_HELPERS::__av_text_replace`
    `.move` 修复同步使 `p1157_state_carry_bridge` 恢复 16/16 PASS）：
    - `ash-server` 新增启动环境变量 `AUTO_SHELL_SCRIPT_ENGINE`（未知值 exit 2 fail-closed）与
      `/api/run_command` 请求字段 `script_engine`（未知值 HTTP 400 fail-closed 不派发、请求后恢复默认不泄漏），
      `BootSnapshot` 与全部 `CommandResult` 均暴露可观测 `script_engine` 字段；默认仍保持 `autovm` 至 `PLAN-986`。
    - `auto-shell` 新增 `Shell::emit_av_console`（将 AV 控制台输出路由到 `StreamingOutputHook`）与
      `Shell::execute_script_content_checked`（不吞 `RunOutcome::Failed`/非零退出）。
    - `ash-server` 全量测试 **22/22 PASS**（`lib` 10 + `guard_http` 5 + `script_engine_selection` 7），
      `auto-shell` `av_tool_thread_carries_values_and_applies_the_selected_policy` + `script_session` 19/19 PASS；
      独立只读复审 `719d4186-8186-4393-a06e-38efdee92ede` 判 **PASS**。
- **剩余影响**：默认仍保持 AutoVm，GUI 入口现有行为不变；待 `PLAN-986` 在安装产物上以显式与默认切换后分别跑通 GUI 入口示例收据。
- **owner**：PLAN-986（默认切换与安装产物 GUI smoke）与 auto-shell GUI owner；`designs/041-ace-script-runtime.md`。
- **关闭条件**：`PLAN-986` 在安装产物上留出 `ash-gui/ash-server` GUI 入口跑改写后示例的收据（`ash-server` 引擎选择与可观测标识已满足）。

## D-984-04 — `system()` 不捕获单个外部命令的 stdout；默认引擎把失败的外部命令再经 PowerShell 跑一遍（OPEN，2026-12-02 PLAN-984 B-SHELL 实测，信息）

- **现象**：(a) `system("git version")` 在两个引擎上都把 git 的输出直接写到控制台、返回空串
  （`shell.rs` 的外部命令路径固定 `capture_output = false`）；带管道的命令（`curl … | cat`）
  才能捕回。所以 `finish-worktree` 的 stdout 里夹着 git 自己的报告，测试只断言脚本自己打印的
  行。(b) 默认引擎下，已执行且返回非零的外部命令会再经 PowerShell/CMD 重试：不是 git 仓库时
  `fatal:` 在 stderr 出现两次；`av` 下不重试（PLAN-084 T-03）。(c) `cleanup` 的 `read` 不是本机
  程序：**两个引擎**都会把不存在的命令交给 PowerShell（stderr 上是同一条 PowerShell 报错），
  区别在之后——默认引擎拿到状态继续往下跑（退出 0、"已取消"），`av` 视为
  `shell.failed: program not found` 结束脚本（退出 1）。两引擎都不删文件，
  `contract__cleanup_declines…` 把两边各自的退出码写明。
- **影响**：(a)(b) 是 ash 宿主的既有行为，与引擎无关；"重试可能让副作用发生两次"只在默认
  引擎上存在。(c) 是 084 合同的差异，已作为具名合同固定，不是缺陷。
- **owner**：auto-shell。B-SHELL 未改宿主行为。
- **关闭条件**：(a) `system()` 对单个外部命令的捕获语义有明文规范（捕获或明确不捕获）并有
  对应测试；(b) 默认引擎不再重试已执行过的命令，或随 986/987 删除 AutoVM 路径而消失；
  (c) 不需要关闭（合同）。

## D-1105-G3-AC-01 — platformer-3d 的 G3 运行面：包车道已通，宿主 typed op 未交（PARTIALLY CLOSED / PRODUCT LANE CLOSED，2026-12-03 PLAN-1191 更新；规范：`m2-age.md` §20/§22）

- **产品车道与 8 单元 typed 3D host 已闭（2026-12-03 PLAN-1191，`auto-lang 1f5f5c754d` / `auto-ui 9757f98a25` / `age-examples ff06d1b1ff`）**：
  - 未改原 8 单元 Platformer 3D 产品闭包已通过 `ac.generated-world/1` 车道（`world.acmod.dll`，零 AutoVM 回退）完整跑通全部 G3-01..08（`platformer3d_runtime` 13/13：相机相对移动/单跳轨迹/3 币一次性收集与整批销毁/早到终点不胜/陷阱与坠落败/20 局 Enter 轮换/GLB+外置 `Textures/colormap.png`/音频 bit-exact PCM16/HUD/保存重开另存往返 + 断纹理与误投相机两项显式区分控制 + 6/6 三步真重生源变异）。
  - 包车道（`ac.mod/1`）：交付 F5 `root_component` 回执与验证，扩展 8 单元 G3 受检包实证 `ac.host.table/4`（`age.model3d.glb.v1`）typed 3D host 绑定、`ST_UNBOUND` 负控与机码状态机（`acmod_plan1191_root_receipt::g3_8unit_checked_package_builds_runs_and_verifies_root_component`）。
- **残余边界（OPEN，不混淆）**：单文件组件通道与非 `ac.generated-world/1` 直连包车道的 3D 物理/相机/音频宿主服务仍未在包车道实现，保持诚实登记。

## D-1105-G3-AC-02 — `acmod` 对 `body_foreign` handler 静默省略，构建期不告警（CLOSED，2026-12-03 PLAN-1191 `1f5f5c754d` 修复）

- **关闭**：同 `D-1104-G2-AC-02`。`acmod.rs` 在 module 与 state-root 回执输出 `absent_handlers`（`msg` + `reason`），`acmod_load.rs` 解析校验。永久用例：`acmod_plan1191_root_receipt::absent_foreign_handlers_are_listed_in_the_receipt`（含 `coin_emit.at` `Hit`）。

## D-1105-G3-AC-03 — AC 组件面 `float` 不能作 helper 形参；f32 是对原 f64 状态的精度收窄（OPEN，2026-12-02 PLAN-1105 登记，PLAN-1191 保持诚实未关）

- **现象**：`float` model cell 在 AC 组件面是**真 IEEE f32 载体**（`vy = 8.0` 后位模式读回 `7.6666665`；`p1105_player_tick_jump_gate_and_gravity`）。但 `fn f(vy float)` 形参在 bind 被拒 `bind source.undefined: no record type named float`（`p1105_closure_original_shape_is_refused_by_the_ac_door` 钉住）。原 `player.at` 本无 helper，故迁移保持内联语句、未损失语义；但需要 float 形参的 3D 源在当前前门不可写。
- **精度边界（复审 R2/R3，重要）**：原 VM 的 float **状态**算术在 **f64**（`Value::Float(f64)`，f32 只出现在字面量）。AC 的 f32 cell 复现的是**原源语句序与常量**，**不是**原 VM 的数值宽度：`8 − 20·dt` 自第 1 tick 起即偏离（复测口径 = 每 tick 一次 `f32(20.0)*f32(dt)` 乘积后相减：tick 1 偏离 1.4e-7、tick 10 偏离 1.4e-6、tick 60 偏离 2.0e-6 且反号；绝对偏离量可复核，ulp 倍数随基数敏感）；八向朝向在 f32 下「两次加法 ≠ 一次合并」是真命题，但那是 f32 投影造出的性质（f64 下两者相同）。f32 仍严格优于 1104 的 int 投影，但**必须按「语句序/常量忠实、精度收窄到 f32」表述**，不得写成「原算术」。任何要求 f64 位级一致的验收需另行立项。
- **owner**：ACE 组件前门类型面（`age-model-ty` 组件臂 / bind 记录类型注册）；f64 状态若需支持则属 1160 后继（Design 63）。
- **关闭条件**：float 作为 helper 形参可用（或给具名引导）；若需 f64 状态，另有具名交付并有位级对照 oracle。

## D-1105-G3-AC-04 — G3 根组件真窗口、宿主后端派发与 AC 游戏发行包未验（CLOSED ON PRODUCT PLAYER LANE，2026-12-03 PLAN-1191 `9757f98a25` / `ff06d1b1ff` 交付）

- **已闭（2026-12-03 PLAN-1191，规范 `m2-age.md` §22）**：同 `D-1104-G2-AC-04`。`age-game-player` 直接运行原生 AC 3D `world.acmod.dll`；AG028 冷便携发行 ZIP（`platformer-3d-windows-x64-20261203-ac-807e958d.zip`，`23195cbe...`）已通过生产者不可见净化环境、中文空格路径、只读根、10/10 篡改拒收、资产与 DLL 双修复重启、真窗+真设备音频+轨道拖动/滚轮缩放 `--qa-chain` 与真 60 Hz OS 按键 `--play-win`。

## D-984-05 — ACE 桌面轨 `dialog_save(...)` 暂沿 `dialog_open(...)` 约定改写为空串（OPEN，2026-12-03 PLAN-984 B-EDIT-R 复审登记）

- **现象**：`auto-ui/crates/auto-ui-runtime/src/ui/ace_source_prep.rs` 的 `rewrite_vm_natives` 将独立 `auto-edit` 未命名标签另存为路径里的阻塞原生弹窗 `dialog_save(...)` 改写为 `""`（镜像既有 `dialog_open(...)` 改写）。已绑定路径的保存与 `AUTO_SAVE_PATH` 环境变量旁路正常工作，交互式原生 Save-As 对话框在 ACE 桌面轨下暂为取消态。
- **影响**：不阻塞已打开文件保存、`QuitSaveClose` 及自动化/脚本另存为；仅影响无路径 untitled 标签在未设 `AUTO_SAVE_PATH` 时点击保存的原生文件弹窗体验。
- **owner**：auto-ui（官方 `FileDialog` 保存模式 / 异步受检文件保存对话框接线）。
- **关闭条件**：ACE 桌面受检包接入非阻塞原生或包级 `FileDialog` 保存对话框，移除 `dialog_save` 空串改写并补交互另存为回归用例。

## D-984-06 — `auto-edit` `editor_store.at:1095` `.bom_prefix = w.substr(0, 3)` 在 ACE 标量切片语义下多取 2 字符（OPEN，2026-12-03 PLAN-984 B-EDIT-R 复审登记）

- **现象**：`auto-edit/specs/auto-edit/src/front/editor_store.at:1093` 经 B-EDIT 升级为 `w.len() > 0 && w.char_at(0).to_codepoint() == 65279` 以通过受检 `char` 语义，但既有第 1095 行 `.bom_prefix = w.substr(0, 3)` 原针对 AutoVM 的 UTF-8 字节长度切片（EF BB BF = 3 字节）；在 ACE 标量切片下 `substr(0, 3)` 会取 BOM 及其后 2 个标量字符。
- **影响**：普通无 BOM 文件与大文件不受影响；仅含 UTF-8 BOM 的文件经 ACE 轨探测并保真回写时，`.bom_prefix` 会携带额外 2 字符。
- **owner**：auto-edit（`ProbeByteMeta` BOM 前缀捕获改为 `w.substr(0, 1)` 或按字节/标量显式常量 `"\u{FEFF}"`）。
- **关闭条件**：`editor_store.at` 修正 BOM 前缀捕获并在 ACE 轨补 `tests/fixtures/BOM_UTF8.txt` 读取+修改+保存逐字节保真回归。

## D-984-07 — Auto Coder A2R 迁移保留的产品既有协议缺口与适配遗留差异（OPEN，2026-12-04 PLAN-984 B-CODER-R 复审登记）

- **A. 产品既有缺口（迁移如实保留，`32dca46` 原源即如此；前 3 项会让真实 API 的工具调用流程被拒收）**：
  1. `runtime/agent.at` Anthropic 轨把 `tool_result` 消息排在 assistant `tool_use` 之前（`append_tool_result` 先于循环末的 `append_assistant`）；forge 路径同序。
  2. OpenAI 轨 `arguments` 发的是 JSON 对象而非 JSON 字符串（`build_openai_request_body`）。
  3. `json_helpers.json_escape` 不转义 `
`：读 CRLF 文件后请求体含裸控制字符，成为非法 JSON，并连带使 OpenAI 轨消息翻译得到空历史。
  4. `GET /api/forge/chats/sessions` 与历史消息的序列化是写死的空列表桩。
  5. `delete_forge_session`/`rename_forge_session`/`open_project`/`close_project` 有路由无处理分支（落到 200 兜底）。
- **B. 适配遗留差异（`f0c740f`/`2d33b3c` 相对旧运行时，未修）**：
  1. 流式输出 `write()` → `print`，每个 SSE 分片单独成行——ACE 普通语言面无不换行输出原语（owner: auto-lang std.io）。
  2. `simple_hash` → SHA-256：会话目录名由 ≤16 位十六进制变为 64 位，旧目录被孤立。
  3. relay `list_runs` 去掉 `flow_id`、增 `current_step`/`total_steps`；advance/submit/gate 状态词改为 `execute_step|wait_for_human|completed|failed`。冻结 `.at` 原引用了不存在的字段（编译不过），新形状以实际结构体为准，与原线格式不同，需产品裁定。
  4. `fs_walk` 上限 64 层/262,144 项（旧无上限）。
  5. `fs_is_binary` 现为 `std.fs.is_binary`：前 8 KiB 单 NUL（旧为整文件连续双 NUL），边缘文件分类会翻转。
  6. 预检返回真实 HTTP 204 空体（旧为 200 + `{"status":204}`）。
  7. `--port` 非数字回退 3031；枚举在提示词与 JSON 中渲染为 snake_case。
  8. `test_api_connection` 成功判据仍是非空响应体（原判据），带错误体的 401 仍会判成功。
- **owner**：A 组归 auto-coder 产品；B-1 归 auto-lang；B-3 待产品裁定。
- **关闭条件**：A 组逐项修复并补真实协议形状回归；B 组逐项要么补齐能力/恢复原语义，要么由产品裁定接受并更新规范。

## D-1105-G3-AC-05 — 1101 的 `coin.at` 夹具已被 AC 组件前门准入（信息，2026-12-02 PLAN-1105 登记）

- **现象**：1101 为 AV 车道写的 `coin.at`（无 `use`、无 `view-3d`、无 `model3d`，`on Hit` 指令形）**本来就过 AC 组件前门**并产出 handler 入口（`p1105_closure_original_shape_is_refused_by_the_ac_door` 如实记录）。1105 的 `coin.at` 因此只新增原源的 float `vx = -50.0` 状态与空括号 `.Hit() ->` 形。
- **意义**：这是 1105 相对 1104 的一处实质改善（1104 的 Shard 须去 `emit` 才可承载）。不构成债务，仅登记以免后人误以为 1105 Coin 是「重写」。

## D-1105-G3-AC-06 — 包车道入口组件无选择器（CLOSED，2026-12-02 PLAN-1105 T-06 修复）

- **现象**：`derive_component_event_items_for_package` 按 `module == entry` 取第一个组件当入口。入口模块先声明别的 node 时（PLAN-1101 `main.at` 的 `Platform`/`Marker` 在 `Game` 之前），构建 **exit 0** 并发布 `state_mode: "root"` 模块，但 `cells: []`、`entries: [init, seed]`——根状态机静默消失，无任何诊断。
- **关闭**：`0a3b99047b` + `358830fceb`。入口组件按 (module, name) 选择（`entry_node: Option<&str>`，经 `compile_age_package_event_program_with_node` / `acmod::build_root_package_with_node` 透传）；未指名且入口模块多组件 ⇒ 具名拒并列出全部组件名；指名不存在的组件 ⇒ 列出已声明者；**同名多组件 ⇒ 具名拒**（`declares N components named X; the root must be declared once`）。旧签名以 `None` 委托，单组件调用者零改动。
- **永久负控**：`acmod_plan1105_package::{p1105pkg_an_ambiguous_entry_module_is_a_named_refusal, p1105pkg_naming_a_non_root_component_selects_it_literally, p1105pkg_a_root_name_may_collide_with_an_import_name}`、`ace-core::{a_multi_component_entry_module_must_name_its_root, a_duplicated_root_name_is_refused}`。

## D-1105-G3-AC-07 — 包车道的 `view-3d` 场景行只准入、未渲染/碰撞（PARTIALLY CLOSED / PRODUCT LANE CLOSED，2026-12-03 PLAN-1191 更新；规范：`m2-age.md` §22）

- **分工闭环（2026-12-03 PLAN-1191）**：原 3D 游戏的真实渲染/GLB+纹理/碰撞/相机/触发由 `ac.generated-world/1` 原生 AC 产品车道（`auto-ui 9757f98a25` / `age-examples ff06d1b1ff`）全量承接并经 `platformer3d_runtime` 13/13 与 AG028 真窗冷包实证；直连 `ac.mod/1` 包车道（非 `ac.generated-world/1`）的 `view-3d` 渲染/碰撞仍属后续图形宿主扩展，不混淆。

## D-1190-01 — master `ace-native` 固定组既有 23 红：sched 车道链接缺 `mn_pio_*`、console 导入审计拒 `GetEnvironmentVariableA`（CLOSED，2026-12-04 PLAN-1068 `a40d5c8002`）

- **现象**：`cargo t ace-native`（清单 `bbcb23a0b08b410f`，基 `b13ae9dcaf`）整组 497 例中 24 红，其中 23 例与 PLAN-1190 无关：`sched_m2_1067` 22 例报 `mn.infra: rust-lld: undefined symbol: mn_pio_state_address / mn_pio_local_alloc_slot / mn_pio_local_find_slot`（由 `ac_sched_runtime.lib` 的 `net::own`、`mn_pio_net_accept/connect/close/local_port` 引用）；`conformance::console_out_native_1041::out01_ac_windows_pe_import_closure_includes_console_api` 报 `pe.audit.forbidden-symbol: unexpected Win32 import GetEnvironmentVariableA from KERNEL32.dll in the native platform-io lane`。
- **关闭记录（2026-12-04，PLAN-1068 `a40d5c8002`）**：① 在 `experimental/ace/crates/native/src/platform_io.rs` 新增零 Win32 导入 COFF 存根 `emit_sched_ledger_stub_coff()`（仅导出 `mn_pio_state_address`/`mn_pio_local_find_slot`/`mn_pio_local_alloc_slot`），并在 `sched.rs` 无平台 I/O 时链接该存根、有平台 I/O 时传 `emit_platform_shim_with_net(true)`；② 将 `text-runtime` `ACE_TEXT_DIAG` 所用的 `GetEnvironmentVariableA`（已于 `ALLOWED_ORDINARY_KERNEL32_IMPORTS` 放行）同步加入 `ALLOWED_KERNEL32_IMPORTS` 与 `SCHED_KERNEL32_IMPORTS`。实测 `sched_m2_1067` **28/28 PASS**（含 `scheduler_candidate_runs_out_of_repo_kernel32_only`），`ace-native` 整组 **522/522 PASS**（0 fail，19 skipped）。

## D-1190-02 — 组件语句面没有带绑定的 `catch`，且前门诊断误导（OPEN，2026-12-03 PLAN-1190 T-02 实测）

- **现象**：`try { … } catch (err) { … }` 在 AC 组件前门被拒，诊断是 `mn.unsupported.component-frontdoor: text source.age.structure: expected \`spacer\` at the declared \`bare-tag\` slot`，与真实原因无关。根因：`ComponentStmt::Try`（PLAN-117）只有 `catch: Vec<ComponentStmt>`、无绑定字段，降级恒写 `bind: None`（`age_component.rs` 的 `hook_stmts_lower`）。钉住现状的用例：`acmod_state_lane::a_bound_catch_is_outside_the_component_statement_surface`。
- **影响**：017/018 用的是无绑定 `catch { }`，不受影响。AC Stateful 车道给 `Invoke` 消息槽写的是状态名（受检陷阱 1..=6 用 `typed_entry::trap_label`，宿主字用 `acmod_host::status_name`，其余 `error`），该槽当前无消费者，也不是合同行为。
- **owner**：AGE 组件语句面负责方（PLAN-117 后继）。
- **关闭条件**：带绑定 `catch` 进入组件语句面并有消息措辞合同（与 AV 对齐或具名差异），或明文记录"组件面只支持无绑定 catch"并修正该形态的诊断。

## D-1190-03 — AC 的 `json.parse` 对象/成员动态面：条目统一 `dynamic` 描述符 + 链式索引读（CLOSED，2026-12-04 PLAN-1217 `a68fe28060` + `auto-ui 9b2c1d21f5`）

- **现象**：041-auto-edit 在 AC 包面已可编译（`<inferred-object>` 类型名、`str` 局部 owned 提升、`json.object_i32/object_text`、`json.has_key` 文本操作数、`dynList[i]` 列表索引读均已接通），但原页首个业务派发回滚：`RunValidate`（`dock_validate_layout`）→ `acmod.call.status: … status -31`；随后 `RunLeft/RunApply` → `status -1019`。最小复现已独立成立：`plan-artifacts/plan-1190/probe/dock_probe{2}.at`（`SA=len` 通过；`SB=layout.nodes[0]` 在补列表索引读后通过；`RunValidate` 仍在 `dock_validate_layout` 内取字段处回滚）。
- **根因（已定位到两层）**：① `collections-runtime/src/json.rs` 的解析器给每个对象条目写统一的 `value_type = words.dynamic`，而 `mn_coll_object_get` 只对 `Dyn` 目标放宽（`allow_dyn`），其它目标仍要逐字描述符相等；② AGE 把 `dynList[i]` 建模为「i32 键的 object 读」，运行时已补 LIST 分支，但**链式**（`obj.field[i].field`）的中间值仍以 `Dyn` 盒承载，后续取字段时描述符/键路径还缺一层归一。AV 侧同源已全通（`dyn_materialize_to` + `record_as_object` + 借文本物化）。
- **影响**：仅 AC（原生机器码）道的 041 dock 链；AV 道 041 全流程已通过（`041-av-r13`，`errors=[]`）。不阻塞 W2 其余页与 026/027。
- **owner**：PLAN-1068 T-04（已交由 PLAN-1217 闭合）。
- **关闭记录（2026-12-04，PLAN-1217 `a68fe28060` + `auto-ui 9b2c1d21f5`）**：在 `collections-runtime/src/lib.rs` 实现嵌套 `DYNAMIC` 拆箱（≤256 层，超限 `OBJECT_CYCLE`）与 `mn_coll_object_get` `allow_dyn` 动态装箱；在 `native/src/{lower.rs, acmod.rs, acmod_state.rs, collections_layout.rs}` 补齐 `MirInstr::DynTake` 的 `List<Dyn>` / `List<T>` / `Object<Dyn>` 物化、`Param` `mn_coll_retain_handle` 与 `auto.widget.console.*`；在 `ace-core/src/{resolve.rs, age_component.rs}` 补齐 legacy `.to_int()` 兼容、`__age_store_call_*` 展开与 `[]str`/`json.to_value` 推断；在 `auto-ui` `ace_ac_host.rs` 补齐 `editor.*` / `fs.tree.v1`。实测 `acmod_package_lane` 14/14 PASS（含 `plan1217_dock_probe_and_041_dynamic_surface_run_on_ac` 与 `plan1217_dynamic_negative_controls_keep_strict_status_codes`），`041-auto-edit` 原页 AC 与 AV 均 `errors=[]` 且状态一致。

## D-1190-04 — `ace-native` 固定组 3 项红待基线归因：deferred-free、collections 布局图、closure PE oracle（CLOSED，2026-12-04 PLAN-1068 `a40d5c8002`）

- **现象**（合并态 `167c4ab2a9` + `61d316e127`，`cargo t ace-native` 487/513）：除 `D-1190-01` 的 23 例外，新增 3 红：`acmod_json_lane::a_loop_that_grows_text_still_hits_the_deferred_free_queue`、`conformance::collections_layout_tier::layout_deep_acyclic_walk_and_invalid_graph_controls`、`closures_t04_1170::closures_with_variant_build_a_real_pe_with_the_oracle_exit`。
- **关闭记录（2026-12-04，PLAN-1068 `a40d5c8002`）**：① `collections_layout.rs:345,365` 补回 `"cyclic type layout: recursive edge through a non-record type"` 前缀使 `collections_layout_tier` 通过；② `acmod_json_lane.rs` `grow` 改为线性增长 `LoopRound(256)`（`292 B < 1 MiB`），在 `queue_cap > 19` 后仍诚实命中 `-31` `ERR_QUEUE_FULL` 并回滚至 `"seed"`（`D-1097-17` 本身保持 OPEN）；③ `closures_with_variant` 同源 `D-1164-01` 经 `driver.rs` + `closures_driver.rs` 入口可达剪枝修复。实测 `ace-native` 整组 **522/522 PASS**（0 fail，19 skipped）。

## D-1190-05 — `plan981_grammar_scope` 冻结文法 id 在 master 已漂移（OPEN，2026-12-03 PLAN-1190 实测）

- **现象**：`p981_grammar_ids_match_the_recorded_frozen_values` 与 `p981_age_package_grammar_id_is_frozen` 在 **master `d9f51cce4b`** 上即红（`aggregates` 96383c1a…→21772e88…；age-package 69f5d4fe…→65e09409…），本计划未改这两处文法；合并只叠加双方已记录的规则（1182/1206 与 1190 的 AGE 包面前门项）。合并态计算值与 master 一致，说明漂移早于本计划。
- **处置**：本计划**不重基线**他计划的冻结值（会掩盖 1182/1206 的登记缺口），按既有红登记；本计划不依赖该测试判定文法正确性（文法改动的语义由 026/027/041 真窗与 `ace-source` 其余 1249 例覆盖）。
- **owner**：PLAN-1182/PLAN-1206 的语法冻结基线负责方。
- **关闭条件**：在 master 上一次具名重基线（含全部漂移 profile 与注释来源），或逐 profile 恢复规则后冻结值复原。

## D-1190-06 — A2R collections 通道运行时引用 `A2xDyn` 但该类型只在 language 通道定义，运行时不可编译（CLOSED，2026-12-04 PLAN-1068 `8ef0b657c3`）

- **现象**：`master@73e9777fdb` 上 `ace_a2x_rust::coll::collections_runtime_source(&[])` 的输出无法经 `rustc` 编译：`error[E0425]: cannot find type A2xDyn in this scope`（37,434 B，`A2xDyn` 引用 7 次、定义 0 次）；同提交上 `language_runtime_source(&[])` 可编译（58,358 B，`A2xDyn` 定义于 `DYN_RT`）。最小复现：对两通道运行时字符串各跑一次 `rustc --crate-type lib --emit metadata`（探针日志 `plan-artifacts/plan-1068/t16-t17-fixed-r4/probe.log`，探针不入库）。
- **下游影响**：AAC 阶段驱动（`prepare-native` 的 `aac1046`/`aac1047` 腿与 `prepare-gen1` 的 compile-entry 腿）走 A2R+`rustc` 生成，全部 `driver rustc failed: exit code: 1` / `compile-entry rustc failed`；`ace-aac-gen1` 的 `aac1053-compile.exe` 与 `compile.manifest` 无法产出。`ace-aac-syntax`、`aac1050_mir`、`semantic_conformance` 等依赖驱动的固定组在 master 上无法制备。
- **根因**（已逐行定位，非推断）：PLAN-1190 提交 `65297056b3`（"lower widget storage/clock intrinsics and dyn-text list assignment"）把 `a2x_coll_list_dyn_to_str` / `a2x_coll_list_str_to_dyn` 两个函数追加进 `experimental/ace/crates/a2x-rust/src/coll.rs` 的 **`COLL_REST`**（`1092`–`1791` 行，所有通道共用），而 `pub enum A2xDyn` 定义在同文件 **`DYN_RT`**（`334` 行起），仅由 `language_runtime_source`（`742` 行）作为 `extra` 发出；`collections_runtime_source`（`734` 行）传空 `extra`。`1190` 自身用例走 language 通道或未真实调用 `rustc`，故未暴露。
- **修复与闭环（2026-12-04，`8ef0b657c3`）**：由用户授权 PLAN-1068 顺手修复——将 `a2x_coll_list_dyn_to_str` 与 `a2x_coll_list_str_to_dyn` 从 `COLL_REST` 移入 `DYN_RT` 末尾，保持 904 collections 通道字节身份不变且 language 通道完整保留；同时在 `coll.rs` 新增守卫单测 `collections_and_language_runtime_sources_both_compile_with_rustc`（断言 `collections_runtime_source(&[])` 不含 `A2xDyn` 并真实调用 `rustc --edition 2021 --crate-type lib --emit metadata` 编译两条运行时源码均 exit 0）。实测 `prepare-native`（`aac1046`/`aac1047`）、`prepare-gen1`、`ace-aac-syntax`（53/53）、`semantic_conformance`+`aac1050_mir`（147/147）、`ace-aac-gen1`（24/24，1 skipped）与 `gen-next` Boot 全部恢复。

## D-1068-GEN2-COMPILER-MEM — `gen-next --compiler-entry` 编译完整 Gen2 编译器入口时 `d213962` 所有权校验内存超出 16 MiB 冻结预算（OPEN，2026-12-04 PLAN-1068 T-17 实测）

- **现象**：`master@ae53b35183` 上运行 `gen-next ... 2400 --compiler-entry` 编过前序阶段后，在 `gen-next.bridge` 具名拒绝：`Failure { kind: Resource, code: "av.resource.verify-memory", message: "ownership analysis for d213962 needs ~23449704 bytes, above the frozen 16777216 budget" }`（零 trap；同提交 `gen-next` Boot 入口 `2400`s 预算下 PASS，`boot-exit=177196742`, `abc=667691B`）。
- **owner**：`ace-av` / `PLAN-1143`（评估拆分生成体或按预算政策裁定 `verify-memory` 上限）。
- **关闭条件**：`gen-next --compiler-entry` 在冻结门限内完成对象束产出与 `compiler-smoke` 校验。

## D-1164-01 — `master` 基线既有 5 条 `case-ac-language-parity` 行（及 `D-1190-04` `closures_with_variant`）报 `mn.unsupported.place: place element must be Copy (i32/bool)`（CLOSED，2026-12-04 PLAN-1068 `a40d5c8002`）

- **现象**：在 `master` 基线（与 `plan-1164-dev@4393bf9cde` 一致）运行 `cargo t case-ac-language-parity`，`av.parity.1122.legacy-neighbors`、`av.parity.1082.hof-family-legacy`、`av.parity.1082.shims-int-list`、`legacy.99_plan231.001_nested_mutfn`、`legacy.99_plan231.002_direct_drain` 5 条在 PLAN-1170（`0072d136d3`）已启用的行均返回 `diagnosed mn.unsupported.place: place element must be Copy (i32/bool)`；同因也复现于 `D-1190-04` 记录的 `closures_t04_1170::closures_with_variant_build_a_real_pe_with_the_oracle_exit`。
- **先于 PLAN-1164（A/B 实证）**：直接向主检出未改动的 `D:/autostack/auto-lang/experimental/ace/target/debug/mn-worker.exe`（2026-12-03 构建，位于 `master@0b27422453`）逐条提交这 5 条源码的 `ac/mir-native-language-v1` 请求，全部返回完全相同的 `{"code":"mn.unsupported.place","message":"place element must be Copy (i32/bool)"}`。回归窗口在 PLAN-1170（`0072d136d3`）之后与 PLAN-1164 之前的他方合入（`D-1190-04` 合并后首见同源）。
- **owner**：`PLAN-1068` / `ace-native`（与 `D-1190-04` 合并排查 `closures_lower.rs` / `hir_adapter.rs` 面向 `Option`/非 Copy place 的 lowering 变更）。
- **关闭记录（2026-12-04，PLAN-1068 `a40d5c8002`）**：`driver.rs:1008-1011,1201-1206` 改传 `entry` 并调用 `units_from_checked_with_platform`；`closures_driver.rs:108-124` 在 `platform || (language && !entry.is_empty())` 时先 `prune_units` 剪掉未被调用的接枝辅助函数（如 `__std_text_replace`）再做布局准入（`closures_lower::admit_layouts_impl` 对可达 `Place` 仍严格要求 `I32 | Bool`）。实测 `closures_t04_1170` **3/3 PASS**，`case-ac-language-parity` **408/408 PASS**（0 fail，0 error，396 skip，1225 not_run）。

## D-1142-21 — PLAN-1142 有界收口后的 CL 余量：T-08/T-09 与 T-06/T-07 余量移交后续计划（OPEN，2026-12-05 PLAN-1142 r7/r8 用户裁定）

- **承接计划（2026-12-06）**：[PLAN-1252](1252-aac-cl-completeness.md) 负责逐行归因及语言、效果/异步、FFI 生产批次。native `EnvGet` 与通用对象/Map 的外部义务保留具名责任和复验条件，由 1143 接收适用的实际修复版本。债务继续 OPEN。
- **2026-12-07 PLAN-1252 进展（已归档 [PLAN-1252](archive/1252-aac-cl-completeness.md)，合入 `c642ffb2b361a175d2df7dd48233cce74aca8a7a`）**：CL Gen1 从 208 PASS 提升至 **506 PASS / 8 FAIL / 110 named_gap / 0 adapter_error**（required 624，净增 **+298 PASS**；合并前 41 文件 645 行含 21 `no_paired_av_check`，合并 `master` 后 44 文件 715 行含 91 `no_paired_av_check`，零回归）。`pending-work/effects=0`、`pending-work/foreign=0`、`pending-work/templates=0`，C/Rust FFI（`use.rs`/`use.c`）及 `ext` 运算符正向分派、列表 HOF、`try/catch/finally/rethrow`、`~Iter<T>` 生成器、捕获闭包/`async/await`/`task`/actor/调度器已闭。剩余 OPEN 余量：8 FAIL（7 `objects-null` 1142 r5 BOUNDARY + 1 `legacy.14_borrow.010_borrow_diff_types`）+ 110 `named_gap`（67 `AC-SCOPE-PYTHON` 归 `PLAN-1164`、19 `objects-null` BOUNDARY、8 `json-csv` stdlib、1 `node-values` AGE、15 项 AAC 余量：`imports-globals` 3、`borrows-moves` 2、`catch-finally` 2、`yield-close` 2、`wide-unsigned-conversion` 1、`references-closures` 1、`nested-match` 1、`record-templates` 1、`tasks-actors` 1、`python-mixed` 1）。

- **现状**：AAC Gen1 CL 矩阵（`language.suite.ad`，645 行）在 `cf388cea78` 上 **208 PASS / 17 FAIL / 399 named_gap / 0 adapter_error**。未过行不是 PLAN-1142 的通过项。
- **移交项**（计划内已核实边界，见 PLAN-1142 r8 裁定节与 T-06/T-07/T-08/T-09 条目的「移交边界」）：
  1. 跨调用效果/异常/异步（约 96 行）：`aac/mir/base_ir.at` 与 `base_abc.at` 无 `try`/`catch`/`yield`/调度指令，需线格式与运行时接线。
  2. FFI 入口（约 72 行，其中 67 行 `python-*`）：`gen1-worker.rs` 恒 `external_provider: None`、不路由 `NativeScheduler`。
  3. 泛型 enum 类型；类型上的模板方法（`Math.scale<int,2>(21)` 一族，`pending-work/templates` 约 20 行）；`instance.*` 余量与 `type.unresolved` 约 52 行。
  4. 运算符重载正向调用路径（`tensor-forward` 等三行停 `hir.unsupported`）；列表 HOF 与 `List<T>.new` 的 lowering；`self.xs[i] = v`；lambda 捕获 `self`；`ops.methods.1136.declared-on-a-builtin` 的码对齐；`legacy.14_borrow.017_str_slice_mixed`（脚本顶层 `is` 不命中）。
  5. 捕获闭包在 native 车道的 `EnvGet`（`gen1.native-closure-env`，owner PLAN-972）。
- **关闭条件**：以上各项由后续计划（编号待分配）落地并在矩阵上转为 PASS；PLAN-1143 的完整验收须覆盖 17 条 FAIL 与 399 行 named_gap。

## D-1142-22 — `gen1_corpus_sweep_ac_native_probes` 的 10 s 门在 master 上已超门（OPEN，2026-12-05 PLAN-1142 实测）

- **现象**：`ace-aac-gen1` 固定组的语料扫描门（`experimental/ace/tests/aac-gen1/tests/gen1.rs`，`elapsed <= 10.0`）在空载机器上隔离单跑仍红。PLAN-1142 分支 16.10 / 12.12 s；**master `dd5e064491` + 桥接修复** 以同一方式准备 gen1 树单跑 14.34 / 13.18 / 17.38 s。PLAN-1142 合并 master 之前（12-04 上午）隔离重放为 8.18 s 通过。
- **归因**：master 上已红，非 PLAN-1142 引入。成因未单独证实（推断为语料中 `ac-native` 探针数量随其它计划增长；每条探针都经完整 Gen1 链编译执行）。样本各仅 2–3 次。
- **同族**：`aac1046_corpus_text`（`conformance.rs`，8 s 门）隔离 6.0–6.2 s，固定组并集内 8.2 s 超门——余量薄，并集并行调度下抖动。
- **处置**：门槛未改。需 owner 决定是按探针数重定该门的预算形态，还是把扫描拆成按文件的独立计时；在决定前 `ace-aac-gen1` 固定组在该机器上不能作为绿门。历史记录中把它记为「负载归因」的条目（PLAN-1142 §8 多处）以本条为准。

## D-1142-23 — AAC 实例化实现（片七 `52fd61f6cd`）的复审遗留（OPEN，2026-12-05 PLAN-1142 r8 复审）

- **承接计划（2026-12-06）**：[PLAN-1252](1252-aac-cl-completeness.md) T-02 处理实例化正确性与原诊断，包括别名、跨模块与作用域、状态/越界及相关反例。合法拼写和纯格式事项按原记录。债务继续 OPEN。
- **2026-12-07 PLAN-1252 进展（已归档 [PLAN-1252](archive/1252-aac-cl-completeness.md)，合入 `c642ffb2b361a175d2df7dd48233cce74aca8a7a`）**：泛型 record 别名、泛型与多载荷 enum、类型上的模板方法及 `mut` 接收者写回、跨模块身份与遮蔽保持、负控/约束诊断（`mismatch_list_element` 等）已落地并经 V-02/V-05 及 CL 重放实测，`pending-work/templates=0`；纯风格项（F-15/F-16）仍按原记录，剩余 1 条 `record-templates` 留作具名余量。

- **别名指向泛型 record 实例的变通**：`semantic_driver.at` `expand_instances` 对 `type A = Box<int>` 报 `instance.unsupported`（`alias_of_type_application`）。根因是实例 pass 删除模板声明并物化 `Box_i32`，但不改写别名声明；求解器登记表（`resolve_type_code` 沿别名解析）与重解析后的 nominal 身份不一致（`mir.aggregate-field-type` / `mir.return-type`）。正确修法：类型 pass 一并改写别名声明。
- **F-10**：`instances_expand.at` `concrete_fn_text` 的 `empty_values` 未使用，且以 `paged_new()` 作 `rec_args` 传给 `resolve_type_code`；若此处新驻留应用名，`rec_dir` 会记下已丢弃列表的偏移。现无消费者受影响；修法需改函数签名与调用方。
- **F-11**：`instances_solve.at` `explicit_iargs` 对无法解析的类型实参返回内部码 -100（经 `discover_demands` 原样上抛为 `internal.semantic`），缺具名诊断。
- **F-12**：`instances_core.at` `resolve_type_code` 在 `sub_tpl >= 0` 且 `sub_values` 为空时 `paged_get` 越界读（`arg_parts` 有同形守卫）；现有调用方均填满。
- **F-13**：`instances_solve.at` `local_let_code` 按行序首配、不识别作用域遮蔽与先声明后使用；每个标识符实参扫全表行数，最坏平方级（有 fuel，退化为预算拒绝）。
- **F-14**：`instances_types.at` `run_type_pass` 的跨模块使用点改写只按短模块名后缀匹配，且替换只用短名；模块短名相撞会改错。函数体内的使用点不登记 `use_pairs`，仅在函数体内使用模板的模块其 `use` 行会被空白化而实例文本仍引用具体名。
- **F-15**：实例文本不再做拼写归一（保留 `i32`/`Str` 原样，注释称为有意），金样输出随之变化。
- **F-16**：风格项——`instances_core.at` 七个新函数 `) int  {` 双空格、`call_shape_code` 重复读同一行、`concrete_arg_suffix` 冗余判断、`use_pairs` 收集循环缺 `take_step`。
- **F-17**：F-3（`self = …`）与别名守卫均无仓内回归用例。
- **其它**：T-03 的全树 `gen-next` Boot 仅在显式 4200 s 预算下通过，默认 900 s 下无通过记录（默认预算保持不改，沿 PLAN-1068 r18 待裁项）。r7 复审的债务候选全文见 `docs/plans/reports/1142-review-r7.md` §8。

## D-1223-01 — `MnError::MirVerify` 未在 `aac-bridge::native_failure` 覆盖，master 构建破损（修复随 PLAN-1142 合入，待 PLAN-1223 核对，2026-12-05）

- **现象**：PLAN-1223 提交 `3300c6cb6a` 新增 `MnError::MirVerify { .. }` 后，`experimental/ace/crates/aac-bridge/src/execution.rs` 的 `native_failure` 对 `&MnError` 的匹配不再穷尽（E0004），master 上 `ace-aac-bridge` 及依赖它的 `prepare-gen1` 无法构建。
- **处置**：`24a0dc8c8d`（PLAN-1142 分支）补 `MirVerify { .. } => FailureKind::Admission`，与 `abc_admission_failure` 对同类校验失败的映射一致；七个变体已全覆盖。随 PLAN-1142 合入 master。
- **待核对**：PLAN-1223 自身的收尾记录是否已知该破损；若 1223 在别处另有修法，合并时以一处为准。

## D-984-08 — 桌面 `shell/*.at` 在 A2R 车道（Windows）4/5 模块不可用（CLOSED，2026-12-05 PLAN-984 B-CLOSURE-V 探针实测）

- **现象**（`auto-os main@110e834` + PLAN-064 保留候选 `auto-ui-tool.exe`，隔离复制后 `AUTO_UI_ENGINE=a2r`，与 `test_v_shell_age.py` 同一隔离方式；脚本 `plan-artifacts/plan-984/b-closure/probe_desktop_lanes.py`，输出 `desktop-lane-probe.json`）：
  1. `desktop.at`：`a2r.module: A2xReject { code: "a2x.unsupported-stmt", detail: "in `sf___age_ev_on_MenuRemove`: statement kind `Eval` is outside the compute surface" }`——AGE 事件处理器里的 `Eval` 语句不在 A2X 计算面内。
  2. `switcher.at`：`a2r.module: write D:\ace-node-desktop\a2rmod\.staging-…\app::app.a2rmod.rs: 文件名、目录名或卷标语法不正确 (os error 123)`——暂存文件名含 `::`，Windows 非法。
  3. `notification_center.at` / `dashboard.at`：`a2r.module.mismatch: unit `app::app` was built from another source; rebuild the module`——模块缓存按单元名 `app::app` 识别，不同 App 同名时命中他源产物并被拒（fail-closed，但不可复用）。
- **对照**：同 5 模块 AV 车道（`AUTO_UI_ENGINE=ace`）5/5 存活；普通 AGE Node 根 AV+A2R 均通过（OS-064 `V-SHELL-AGE` 8/8，984 复放同绿）。
- **来源边界**：OS-064 正式收据只承诺 5 个 `shell/*.at` 的 AV 执行与 Node 根的 AV+A2R；A2R 桌面模块车道不在其验收面内，故 OS-064 归档不构成此缺陷的遗漏。984 的 AC-B-CLOSURE 写的是"桌面 `.at` 及 Node 根 AV/A2R"，该项因此未闭。
- **owner**：auto-ui `auto-ui-runtime` 的 `ace_a2r_guest` / `ace_node_desktop`（第 1 项另涉 auto-lang A2X 对 AGE 事件处理器 `Eval` 语句的支持）。
- **2026-12-05 晚更正（PLAN-1249 worktree 内实测，未合入）**：A2R 车道已到 **4/5**（`shell`/`switcher`/`notification_center`/`dashboard`），
  `switcher` 的写入错误由 auto-ui 主干 `170171fa` 修复，`notification_center`/`dashboard` 由缓存名并入包图摘要修复（2/2 单测 + 负控成立）。
  `desktop.at` 仍不可用，且原因不是上面写的白名单缺项：该 `Eval` 语句是预处理把 `hay.contains(needle)` 改写出的 `__ace_text_find(...)` 调用，
  记录/文本 A2R 车道（`a2x-rust/src/lower.rs` 与 `rt.rs`）没有 PLAN-1115 只给集合车道做的文本查找一族（降级分支 + 运行时助手），现报 `a2x.internal: trace intrinsic call carries arguments`。
  准入放行与 `Eval` 降级臂已改但**没有有判别力的永久用例**（两版用例撤掉修复后照样通过，已撤回）。
- **2026-12-05 深夜再更正（以真实对象逐块对照为准）**：上条「记录/文本车道缺文本查找一族」成立；「被拒的 `Eval` 是 `__ace_text_find` 调用」不成立——删除法定位到它是处理器里的 `storage.set(...)` 语句，文本查找是紧随其后的第二处缺口。PLAN-1249 在 `.wt/lang-1249` 内两处均已修，重建工具后桌面 5 模块 A2R 车道 **5/5**（3 轮），AV 5/5 无回退；永久用例 4 条（auto-ui）且负控成立；A2X 回归 51/51 + 50/50。**尚未提交、未合入 master**，本条待 PLAN-1249 落主后关闭。
- **承接计划**：PLAN-1249（2026-12-05 用户裁定 A2R 车道留在 984 闭合范围内）；工作已完成，待用户就合入/提交作出决定。
- **关闭条件**：三项各自有具名修复与回归；`probe_desktop_lanes.py` 的 a2r 车道 5/5 存活；或由用户裁定桌面模块 A2R 车道移出 984 闭合范围并落到具名计划。
- **2026-12-06 关闭（PLAN-984 r18，用户裁定 A2R 车道留在 984 闭合）**：PLAN-1249 已落主归档（auto-lang `a01d7ae5fe` + 归档 `b12cf3770e`，auto-ui `deb0d921`）。用其候选重探桌面五模块，`ace` 5/5、`a2r` 5/5 存活（四轮：并行会话一轮 + 984 会话独立两轮 + 独立复审一轮）；`audit_closure.py --check --controls` rc=0，`CLOSURE_GATE: PASS (0 open blockers)`、负控 7/7。三项各有具名修复：`Eval` 单位效果语句的准入与降级、文本查找一族的降级分支与按需运行时助手（auto-lang PLAN-1249）、缓存名去掉非法字符 `::`（auto-ui 主干 `170171fa`）与缓存名并入包图摘要（auto-ui `deb0d921`，PLAN-1249）。`shell.at` 约 1/10 的既有启动期静默退出另记 `D-984-11`。

## D-984-09 — 桌面 `shell/*.at` 的 AC 波次未执行（OPEN，2026-12-05 PLAN-984 B-CLOSURE-V）

- **现象**：`AUTO_UI_ENGINE=ac` 下 5 模块全部 exit 1：`ace.desktop.ac-module: ACE_TEXT_RUNTIME_LIB is not set`（`AUTO_UI_ACMOD_DIR` 未设时同样落到该错误）。
- **性质**：未执行，不是失败。AC 车道要求与候选同源的 `ac_text_runtime.lib`（`ace-native --profile runtime-dev` 构建）；2026-12-06 更正（984 B-CLOSURE-R 复审指出）：此前写「本机仅有 plan-031 旧版库、OS-064 没有 AC 车道收据」，与 auto-os 已提交证据不符——OS-064 在 **1249 之前**的候选上已有三车道 `V-SHELL-AGE` 21/21（`auto-os` `66661fd`、`313d336`，`DEBTS.md` `OS064-AC-PKG-COLON` 已关），且 `ac_text_runtime.lib` / `ace_collections_runtime.lib` 就在 `test_v_shell_age.py` 的默认路径（`experimental/ace/target{,-runtime-ip}/runtime-release/`，2026-12-05 21:20 构建）。缺口因此收窄为：**1249 之后的候选**没有同源库与 AC 收据；984 的探针只设环境变量再探仍 0/5（模块须经 OS-064 流程的构建步骤）。交接 986 的裁定不变。
- **984 侧影响**：AC-B-CLOSURE 要求"不以旧 AV/A2R 用语豁免 AC"，所以 AC 波次缺证即阻闭合。
- **owner**：PLAN-986（2026-12-05 用户裁定：AC 波次移出 984 闭合范围，随候选装配验证；`auto-ui` AC guest 宿主配合）。2026-12-06 用户裁定 986 接收，已落 986 r17 `V-RELEASE-WAVES`：T-01 冻结与候选同源的 `ac_text_runtime.lib`、T-03 用正式桌面入口实跑五模块 AC 车道、T-04 汇总收据。
- **关闭条件**：以同源运行时库执行 5 模块 AC 车道并留收据（通过，或具名失败转 D-98x 缺陷）；或由用户裁定归入 986/后续计划。

## D-984-10 — 已交付产品内的可选旧引擎入口与旧 crate 路径钉（信息，2026-12-05 PLAN-984 B-CLOSURE-I 登记，交 PLAN-987）

- **A02 `auto-musk`**：`backend/crates/musk/src/main.rs` 在 `MUSK_BACKEND=vm` 时走 `vm_backend::serve` → `auto_lang::run_file` 跑 `auto-src/vm_entry.at`（PLAN-044 的 AutoVM HTTP 后端桥），该代码随 `musk.exe` 一起编译。默认路径是 Rust server（a2r 产物），OS-064 的 `tests/ace_acceptance.py` 不设该变量。即：默认零旧 dispatch，但旧引擎经环境变量 opt-in 仍可达。
- **A04 `auto-term`**：`app/rust-workspace/Cargo.toml` 仍以 path 钉 `auto-lang/crates/a2r-std`、`auto-lang`、`auto-lang-core`（指向活的 auto-lang 检出），在当前 main 上可构建（OS-064 B-A04）。
- **984 侧处置**：两行均为"有具名 owner 的交接"，不计 984 阻塞项；对应 UK-07 判闭的依据是"生成物 producer 身份 = a2r 产物"已查明，而不是旧车道已退役。
- **owner**：PLAN-987（AutoVM 退役）；关闭条件分别是 `MUSK_BACKEND=vm` 车道删除、`auto-term` 去掉对退役 crate 的路径钉。

## D-984-11 — `shell.at` 在重复拉起下约 1/10 启动期静默退出（OPEN，2026-12-05 PLAN-1249 实测，信息）

- **现象**：隔离复制 `auto-os/shell/shell.at` 后以 `auto-ui-tool.exe --internal-vm-exec-ace` 拉起，约 1/10 的进程在 2–4s 内以退出码 0xFFFFFFFF 退出，stdout/stderr 全空（开 `RUST_BACKTRACE=1` 亦无输出），未到 4s 存活判据。与启动间隔（0s/2s）无关。
- **归属**：既有。AV 车道（`AUTO_UI_ENGINE=ace`，新工具 10 次里 1 次）与 A2R 车道（新旧工具各 10 次里 1 次）均出现；OS-064 保留的旧候选同样会抖。不是 PLAN-1249 引入。
- **影响**：以“4s 存活”为判据的单次探针/门（含 OS-064 的 `V-SHELL-AGE`）对 `shell.at` 有偶发失败的可能；多次取多数可区分。
- **owner**：auto-ui（`ace_node_desktop` 启动路径）/ auto-os shell。**关闭条件**：定位该退出码的来源（非 Rust panic 形态），修复或在探针里具名排除并留证。

## D-1216-01 — age-package 子组件的未知参数名与错类型参数被静默接受（OPEN，2026-12-06 PLAN-1216 收尾探针实测）

- **现象**：`compile_age_package_widget_runtime` 对 `widget Badge (label: str = "init", count: int = 0)` 的使用点 `Badge (label: .title, countx: .title)`（未知参数名）与 `Badge (label: .title, count: .title)`（str 传给 int 参数）均返回 `Ok`。

- **归因**：在 PLAN-1216 首波之前的 `a4756b8632` 上同样 `Ok`，早于 PLAN-1216。

- **影响**：拼写错误的子组件参数不产生诊断，参数取默认值，运行期才暴露。

- **owner**：age-package 子组件参数绑定。**关闭条件**：未知参数名与参数类型不符均产生具名诊断，并补正反例。


## D-1216-02 — `p1072_untyped_scalar_field_stays_rejected` 在 master 既有红（OPEN，2026-12-06 PLAN-1216 收尾门禁实测）

- **现象**：`ace-core` `plan1072_component_style::p1072_untyped_scalar_field_stays_rejected`（`plan1072_component_style.rs:1041`）以 "the age view-data expect names the boundary" 断言失败；`ace-core` 全量 conformance 长期按"2 条基线红"口头记录而未具名登记。

- **归因**：在 PLAN-1216 首波之前的 `a4756b8632` 上以同一断言复现，早于 PLAN-1216。

- **owner**：PLAN-1072 / age-component view-data。**关闭条件**：用例恢复绿（修正实现或按实际合同更新期望并留证）。


## D-1216-03 — `p981_age_package_grammar_id_is_frozen` 曾因 PLAN-1216 Wave 5o 漏重冻而红（CLOSED，2026-12-06 PLAN-1216 收尾修复）

- **现象**：Wave 5o（`85796eec81`）改 `auto-source.at` 后未重冻 age-package 哈希；另 Wave 5a/5c/5d/5l 改两面共用规则（`lbrace` `cut: true`、`age-handler-param-name`、`age-var-name`、`age-on-try-body` 等）使 age-component 哈希漂移而未重冻，且被 D-1190-05 的 Closures 首失短路掩盖。

- **关闭记录**：`1764c00db9` 具名重冻 age-package `3077950b…→2277fcd2…` 与 age-component `c94f79d2…→256d235f…`；`1246c3e3b7` 新增独立用例 `p981_age_component_grammar_id_is_frozen`，不再依赖被短路的逐行循环。D-1190-05（Closures/Aggregates/Scheduler）本身仍 OPEN，owner 不变。

## D-1216-04 — ace-av 三条源码负控既有红未具名登记：`plan1079` 混合宽度、`plan1100`/`plan1101` 旧方言诊断类别（OPEN，2026-12-06 PLAN-1216 收尾 `cargo t ace-av` 实测）

- **现象**：`plan1079_language_semantics::conversions_are_checked_and_mixed_widths_are_source_rejections`（`1i64 + 1` 应报源码诊断却 `Ok`）；`plan1100_platformer2d_av::p1100_original_dialect_is_named_rejected` 与 `plan1101_platformer3d_av::p1101_original_dialect_is_named_rejected`（旧式 `var state = 0` 模型仍被拒，但诊断是 `source.undefined` 而非用例要求的 `syntax` 类）。

- **归因**：三条在 PLAN-1216 首波之前的 `a4756b8632` 上同样失败，早于 PLAN-1216。

- **owner**：PLAN-1079（数值转换检查）/ PLAN-1100、PLAN-1101（原方言具名拒）。**关闭条件**：三条用例恢复绿，或按实际合同更新期望并留证。


## D-1216-05 — `io_seam_1147_ac_used_wide_type_still_rejected` 回归：AC 车道上"使用了的 i64 不应构建"现已能构建（OPEN，2026-12-06 PLAN-1216 收尾 `cargo t ace-av` 实测）

- **现象**：`io_seam_1147.rs:1046` 断言 `a used i64 must not build` 失败，观察到 `exit=Some(0)`。

- **归因**：`a4756b8632` 上绿；二分（好 `a4756b8632` / 坏 master `ed301e59e3`，两端均实测）首坏提交 `82cbed399ef`（PLAN-1224 AC native package stdlib / OutBytes / SQLite）。非 PLAN-1216 引入。

- **owner**：PLAN-1224。**关闭条件**：用例恢复绿，或确认 i64 支持属预期合同并更新期望。


## D-1216-06 — `auto-kanban` 在 ACE 入口报 `global.shared-store: field type cannot cross widget programs`（CLOSED，2026-12-06 用户裁定随退役关闭）

- **现象**：`AUTO_UI_ENGINE=ace auto-ui-tool.exe --internal-vm-exec-ace D:/autostack/auto-kanban/src/front/app.at` 打印 topology 行后 `rc=1`，`VM_SESSION_FATAL: ace node desktop app lane: global.shared-store: field type cannot cross widget programs`。

- **背景**：PLAN-1216 的原始阻塞（`assigns undeclared model field meta`）已消失；auto-os PLAN-064 已将该 App 记为"退役核销"。

- **owner**：auto-kanban（已退役）/ auto-ui `global.shared-store` 跨组件字段类型校验。**关闭条件**：随退役处置具名关闭，或修复后入口进入运行期。
- **关闭记录（2026-12-06 用户裁定）**：`auto-kanban` 随退役处置算作关闭——该 App 已退役，不再作为 PLAN-1216 AC-02 的验收对象；原始阻塞 `assigns undeclared model field meta` 已消失并经产品入口实测确认。
## D-1251-01 — 直接 AC Linux 把 lowering 适配器拒绝记成构建错误，与 Windows 父侧诊断不同（CLOSED，2026-12-07 PLAN-1258）

- **现象**：首批（`01_controls`+`02_basics`）兼容交付包 87 条检查中 86 PASS、1 FAIL：`lang.02_basics_200_entry_missing` 在 AV 与 A2R 通过，直接 AC 判 `FAIL`。Windows 父侧对同一源给出 `typecheck / mn.unsupported.adapter` 前端诊断；`linux_lang.rs::build_direct_ac_linux` 的适配器返回拒绝时走构建错误出口，没有产出可绑定阶段与 code 的 `mn.source-diagnostic/1` 信封，判定器读不到预期诊断。本批四模块（`03_numbers`+`04_text`+`22_domain`+`23_stdlib`）不含该形状，88 PASS / 0 FAIL / 3 SKIP 不受影响。

- **owner**：ACE Linux 后续语言批次（与 D-1181-01 同批）。

- **关闭条件**：`build_direct_ac_linux` 对 lowering 适配器拒绝产出带 `stage`/`code` 的源诊断信封（与 `ac_mn.rs` 的映射一致），`lang.02_basics_200_entry_missing` 在 Aunix 直接 AC 通过，首批兼容回放 87 PASS / 0 FAIL。
- **关闭记录（2026-12-07 PLAN-1258，合并提交 ac0afcb9edf2d3d203ce23e9f3883d3381c85d3a）**：提交 `86f8bc441f` 通过 `source_diagnostics::source_diagnostic_for_adapter_error` 使 `linux_lang::adapter_error` 仅对 `lower_checked_auto_language` 适配器拒绝产出绑定源码 SHA-256 的 `mn.source-diagnostic/1` 信封（`verify` → `typecheck / mn.unsupported.adapter`），非源码构建失败仍维持 `Error`（`linux_lang` 3 项单测通过）。冻结修订 `64de99ac81` 在 Aunix 实跑 `t04/bundle-compat`（`01_controls`+`02_basics`）取得 87 PASS / 0 FAIL / 0 SKIP，`lang.02_basics_200_entry_missing` 直接 AC 通过。

## D-1143-01 — ABC 线上输入上限由 4 MiB 上调到 8 MiB（OPEN，2026-12-07 PLAN-1143 work 登记）

- **现象**：S 自编译出的编译器入口 ABC 为 4,195,867 B，超出编码器（`aac/mir/base_abc.at`）与解码器（`av-core/src/contract.rs`）两侧共用的 4 MiB 冻结上限 1,563 B；可达性统计显示 1853/1853 个函数全部可达，没有可裁的死代码。
- **处置**：用户裁定（2026-12-06 方向、2026-12-07 定值 8 MiB）。`4ff9486a81`：S 侧编码器两处与桥客户端请求帧准入改为 8388608；Rust 侧新增 `MAX_ABC_INPUT_BYTES = 8 MiB`，仅用于 ABC 解码与桥 `REQUEST_CAP`。**源码与 HIR 输入仍为 `MAX_INPUT_BYTES = 4 MiB`**，`codec.at` 的 `default_max_payload`（4 MiB 帧默认上限）未动。
- **遗留**：余量只有约 3.9 MiB，S 继续增长会再次触线；上限是常量而非派生值，两侧仍需手工同步。是否把上限改为派生/分档、或缩减 S 体量，由 1252 与 `aac_baseline` 原维护方评估（本计划未重钉 `aac_baseline`）。
- **owner**：`ace-av-core` / `ace-aac-bridge` 维护方与 PLAN-1252。
- **关闭条件**：上限有单一来源或经裁定确立分档，且 `aac_baseline` 由原维护方在 8 MiB 口径下重钉。

## D-1350-01 · PLAN-1350 的 W3 腿（AutoUI 真实路由接入）移交 AutoUI PLAN-216 T-02

- **来源**：PLAN-1350 复审（2026-12-13）。AC-03 要求“最小路由样例实际接入、改真实导出值并重建后点击看到变化”，需改 auto-ui 源码，属 216 T-02；用户裁定（2026-12-13）先合并，W3 由 216 承接。
- **现状**：AutoLang 侧接口（`use.web` 函数形、`AgeWebImports`、`compile_age_package_widget_runtime_lazy_web`、JS 宿主协议）经独立复演；真实路由、浏览器打包与点击验证未做。绑定样例与驱动协议在归档计划 §7。
- **owner**：AutoUI PLAN-216。
- **关闭条件**：216 在真实路由上接入并回签（改导出值重建后点击可见变化；撤去绑定被拒，还原成功）。

## D-1350-02 · `WidgetLazyMode::SingleHandler { target_message: "Load" }` 对 HTTP 与 Web 页都给 `verify.ownership-required`

- **来源**：PLAN-1350 W1 的惰性通道对照（2026-12-13），HTTP 对照页与 Web 页同样出现，各两条；消息名为 `"Move"` 时不发射任何 handler。非 PLAN-1350 引入。
- **影响**：“惰性通道与整体通道一致”不等于“该页形的惰性通道可用”。疑为该模式自带的命名约定问题，未定位根因。
- **owner**：`crates/core/src/source/age_package.rs` 惰性 widget 模式维护方。
- **关闭条件**：定位并修掉，或具名说明该模式的合法页形；补一条正例。

## D-1350-03 · PLAN-1350 三条拒绝只有代码路径保证、没有测试

- **来源**：PLAN-1350 复审（2026-12-13）。
- **范围**：(a) “挂起函数不得用作回调或闭包”的拒绝（HTTP 与 Web 皆无测试，早于本计划）；(b) 带 Web 调用的受检包在 A2R 降级器被拒；(c) `source.use-web.syntax`（坏路径）与同名冲突 `source.use-web.conflict`。
- **owner**：`crates/a2x-core/src/semantic_view.rs` 与 `crates/core/src/source/` 维护方。
- **关闭条件**：各补一条负例。

## D-1350-04 · `ace-av` 整组在 lang-1350 worktree 未取得全绿（2505 例：2315 过 / 31 红 / 362 无终态）（CLOSED，2026-12-13，PLAN-1351，逐例具名关闭）

- **来源**：PLAN-1350 合并前下游验证（2026-12-13，标准工具准备车道，空闲起步，`bbe8c6994b`）。
- **构成**：23 例准备类（provider 闭包 `parity1093_c.descriptor.json`、`ace_std_sqlite.dll`、Python 车道在 worktree 的 `target/debug` 不存在）；8 例墙钟/时限超预算（进程派生、线程、IO 管道）；362 例在 1800 s 组截止无终态。与 AGE 包文法相关的用例定向重放 132/132 通过。
- **保留**：归因只来自错误消息，没有基线对照跑；不排除组本身的准备车道与截止时长问题。
- **owner**：ace-av 固定组维护方。
- **关闭条件**：在带完整 provider 准备产物的环境跑一次整组全绿，或逐例具名说明剩余红。
- **关闭记录（2026-12-13，PLAN-1351）**：成因是 `ace-av` 组的 `tools` 列表不含 `av-providers` 车道，也没有车道构建 `ace_std_sqlite.dll`，测试按 `target/debug` 回退路径找不到产物。手工补齐三族产物（`cargo build -p ace-abi --bin prepare-av-providers` 并设 `ACE_AV_C_PROVIDER_DIR` 运行；`cargo build -p ace-sqlite-provider`）后，本条具名的红项全部取得终态并通过：`c_provider_1125` 8/8、`import_fixture_1148` 6/6、`sqlite_1301` 3/3、`py_lane_probe_1094` 7/7；原 8 例墙钟超预算所在的 `crypto_1229`、`crypto_x509_1245`、`kv_zip_1064`、`httpclient_1184` 也全部通过；`age_package` 家族 107/107。**整组仍未取得一次预算内的全绿**：驱动运行在 1800 s 组截止时只到 1254/2505（1252 通过、2 例 ed25519 校验墙钟超预算）；取消截止的完整重跑被用户叫停于 2161/2506（2157 通过、3 例墙钟类失败：`decompress_archive_1232_v02`、`digest_1186_v01_sha256/crc32`），345 例未轮到。本条按“逐例具名说明”关闭；组预算与墙钟类问题归用户裁定后的测试体系修改与整体回归，不在本条范围。组的 `tools` 列表未改。

## D-1372-01 — `tools=[]` 的 case suite 缺 `case-parent` 绑定，官方合并 manifest 的 `--run-prepared` 审计被拒（CLOSED，2026-12-20 PLAN-1421）

- **来源**：PLAN-1372 最终并集 `final-02`（冻结 `c77f909ff3`）。`scripts/test-groups.toml` 的 `case-ace-m2-control-effects-965` 有 `runner=case`、`suite`，但 `tools=[]`；`prepare-only` 的条目因此 `tool_env={}`、`tools=[]`。`fixed-tests.py` 的 `execute_plan` 从全部 prepared 条目的 suite 项收集 `AUTO_FIXED_CASE_PARENT`，得到 `{None, <case-av-parent>}`，在测试执行前报 `PREPARATION_REQUIRED: missing or ambiguous case-parent`（exit2）。且显式 `--run-prepared` 用 `plan_from_manifest` 重放整份 manifest，不会按命令行组名取子集；去掉 965 条目的命令行尝试仍报同一错误。原始日志为 `final-02/logs/run.log`、`final-02/logs/run-main.log`、`final-02/logs/case965.log`（失败 run 的 stdout 日志保留；当时未另建失败 run 目录元数据）。
- **影响/本次处置**：不能用一份官方 11-entry `prepared.json` 一次 `--run-prepared`。保留原始失败；只对已验证 prepared 条目派生两个只读副本：`prepared-main10.json` 去掉第 11 条后跑 10 组共 **8173 executed 全 PASS**；`prepared-965.json`（单条目）借用同源 `case-av-language-parity` 已验的 `case-parent/av/av-providers` `tools/tool_env/receipts/tool_identity` 后跑 **15/15 PASS**。两个派生 manifest 不改源码、工具字节、config、source_state；证据真实但不是官方一次回放。不把该包装器红算作产品失败，也不因它在本次改 `fixed-tests.py`/`test-groups.toml`。
- **owner**：`scripts/fixed-tests.py` 与 `scripts/test-groups.toml` 维护方（`case` suite `tools=[]` 元数据或 prepared 审计）。
- **关闭条件**：为 `case-ace-m2-control-effects-965` 正确绑定 `case-parent`/AV 工具，或让 `fixed-tests.py` 对 `runner=case` 的 suite 自动绑定并支持官方 manifest 的子集/完整回放；关闭时在干净冻结面用原始 11-entry `prepared.json` 一次 `--run-prepared` 得 15/15、0 wrapper error，不放宽 `missing or ambiguous case-parent` 断言。
- **关闭记录（2026-12-20，PLAN-1421，提交 `77d5fa9883`）**：`prepare_plan` 对 `runner=case` 的整套、`check`、`target` 三种入口都先绑定同一受验 `case-parent`，再按清单 RUN 行求工具；`verify_prepared` 对每个 TestCase 条目要求已绑定父工具，重放时三种视图都把已验条目交给执行。`missing or ambiguous case-parent` 断言未放宽。冻结面 `77d5fa9883` 上用官方 11-entry `prepared.json`（SHA-256 `b30f7de2256f…`）一次 `--run-prepared --timings`：965 **15/15 PASS**、0 wrapper error，条目工具为 `case-parent`/`av`/`av-providers`，五个 TestCase 视图同一父工具。该轮另有 2 例 `py.*.torch*` 墙钟超预算（环境时序，隔离重放 PASS），见 [PLAN-1421](archive/1421-windows-fixed-case-replay-and-timings.md) §9。


## D-1377-01 — Python AV lane missing third-party modules（CLOSED-WORK，2026-12-19，PLAN-1377 T-15，独立T06待核）
- **来源/证据**：x86-64 Aunix 最终候选 9dc 的 language 实跑；t05/language-reconciliation.json 的 67 FAIL 明细，本组 14 行。成员逐条列在 t05/failure-routing.json。
- **实际结果**：以下声明适用格真实 FAIL，不是 PASS、未改预期、未从分母删除。
  - `av.parity.1094.py-dispatch-dual-len` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': "PyException ModuleNotFoundError: No module named 'numpy'"})
  - `py.libraries.1126.numpy-json` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': "PyException ModuleNotFoundError: No module named 'numpy'"})
  - `py.libraries.1126.numpy-shape-error-caught` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': "PyException ModuleNotFoundError: No module named 'numpy'"})
  - `py.slicing.1127.numpy-torch` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': "PyException ModuleNotFoundError: No module named 'numpy'"})
  - `py.slicing.1127.order-compatibility` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': "PyException ModuleNotFoundError: No module named 'numpy'"})
  - `py.slicing.1127.numpy-zero` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': "PyException ModuleNotFoundError: No module named 'numpy'"})
  - `py.slicing.1127.torch-negative` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': "PyException ModuleNotFoundError: No module named 'torch'"})
  - `py.slicing.1127.bound-error` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': "PyException ModuleNotFoundError: No module named 'numpy'"})
  - `py.slicing.1127.bound-error-shifted` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': "PyException ModuleNotFoundError: No module named 'numpy'"})
  - `py.float-args.1129.torch-lr-computed` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': "PyException ModuleNotFoundError: No module named 'torch'"})
  - `py.operators.1136.gradient` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': "PyException ModuleNotFoundError: No module named 'torch'"})
  - `py.operators.1136.python-object-on-the-right` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': "PyException ModuleNotFoundError: No module named 'torch'"})
  - `py.reflected.1137.torch-both-sides` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': "PyException ModuleNotFoundError: No module named 'torch'"})
  - `py.reflected.1137.torch-runtime-left-values` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': "PyException ModuleNotFoundError: No module named 'torch'"})
- **owner（待回签）**：AV Python foreign/import provider 维护方（含 CPython/providers 环境）。
- **关闭条件**：对应 owner 定位并修复/确认既有产品边界；在原样输入或获准修订的 oracle 上复验该组，记录结果并回签；未关闭前保持 OPEN、不得计 PASS。

- **修复复验（2026-12-19，PLAN-1377 T-15 work signoff）**：14 个原 FAIL 全部在最终 HEAD `1d9f153a4a` 的 x86-64 Aunix 实跑转 PASS（0 FAIL，原 PASS 不退化、原 SKIP 不变，见 `phase-b/T15/round01/final-language-reconciliation.json` SHA-256 `5d32ac3786fa6882d39ab392cb5cf05ecd48e3df835dade0e2a512f13e3c6f25`）。environment: matching Aunix Python3.14.7 env (provider PYO3 3.14 ABI), no source commit for the 60 Python rows；修复提交 （无源代码提交，目标解释器环境替换）。责任人/修复实施者按 r5 于本案内复核确认，独立 T06 复审待核。

## D-1377-02 — Python AV worker crash/non-success before language result（CLOSED-WORK，2026-12-19，PLAN-1377 T-15，独立T06待核）
- **来源/证据**：x86-64 Aunix 最终候选 9dc 的 language 实跑；t05/language-reconciliation.json 的 67 FAIL 明细，本组 33 行。成员逐条列在 t05/failure-routing.json。
- **实际结果**：以下声明适用格真实 FAIL，不是 PASS、未改预期、未从分母删除。
  - `py.parity.1110.nested-success` / av / None：av-worker exited -11:
  - `av.parity.1094.context-manager-close` / av / None：av-worker exited -11:
  - `av.parity.1094.with-error-message` / av / None：av-worker exited -11:
  - `av.parity.1094.with-break-exits-once` / av / None：av-worker exited -11:
  - `av.parity.1094.with-nested-exits` / av / None：av-worker exited -11:
  - `py.libraries.1126.json-decode-error-uncaught` / av / None：av-worker exited -11:
  - `py.float-args.1129.runtime-values` / av / None：av-worker exited -11:
  - `py.float-args.1129.types-and-text` / av / None：av-worker exited -11:
  - `py.float-args.1129.order-and-once` / av / None：av-worker exited -11:
  - `py.float-args.1129.rounds-first` / av / None：av-worker exited -11:
  - `py.float-args.1129.boundaries` / av / None：av-worker exited -11:
  - `py.float-args.1129.signed-zero-f32` / av / None：av-worker exited -11:
  - `py.float-args.1129.binop-float` / av / None：av-worker exited -11:
  - `py.float-args.1129.negated-operands` / av / None：av-worker exited -11:
  - `py.float-args.1129.containers-and-binop` / av / None：av-worker exited -11:
  - `py.mixed.1133.signed-int` / av / None：av-worker exited -11:
  - `py.reflected.1137.unrelated-forward` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.reflect-after-refusal` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.subclass-reflected` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.subclass-reflected-refuses` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.same-type-refuses` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.both-refuse` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.method-raises` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.uncaught-type-error` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.uncaught-method-raise` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.nested-left-fails-first` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.left-failure-skips-right` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.evaluation-order-sub` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.evaluation-order-div` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.runtime-left-values` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.shifted-positions` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.method-raises-with-reflected` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
  - `py.reflected.1137.text-left-operand` / av / None：av-worker exited 2: language-source request: foreign.import-fixture: did not succeed: Error { message: "PyException SystemError: null argument to internal routine", span: Some(SpanInfo { func: 10, start: 72, end: 183 })
- **owner（待回签）**：AV Python foreign/import provider 与 av-worker 维护方。
- **关闭条件**：对应 owner 定位并修复/确认既有产品边界；在原样输入或获准修订的 oracle 上复验该组，记录结果并回签；未关闭前保持 OPEN、不得计 PASS。

- **修复复验（2026-12-19，PLAN-1377 T-15 work signoff）**：33 个原 FAIL 全部在最终 HEAD `1d9f153a4a` 的 x86-64 Aunix 实跑转 PASS（0 FAIL，原 PASS 不退化、原 SKIP 不变，见 `phase-b/T15/round01/final-language-reconciliation.json` SHA-256 `5d32ac3786fa6882d39ab392cb5cf05ecd48e3df835dade0e2a512f13e3c6f25`）。environment: matching Aunix Python3.14.7 env (provider PYO3 3.14 ABI), no source commit for the 60 Python rows；修复提交 （无源代码提交，目标解释器环境替换）。责任人/修复实施者按 r5 于本案内复核确认，独立 T06 复审待核。

## D-1377-03 — Python AV runtime diagnostic/output/exit mismatch（CLOSED-WORK，2026-12-19，PLAN-1377 T-15，独立T06待核）
- **来源/证据**：x86-64 Aunix 最终候选 9dc 的 language 实跑；t05/language-reconciliation.json 的 67 FAIL 明细，本组 13 行。成员逐条列在 t05/failure-routing.json。
- **实际结果**：以下声明适用格真实 FAIL，不是 PASS、未改预期、未从分母删除。
  - `av.parity.1094.nested-python-call` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': 'PyException SystemError: null argument to internal routine'})
  - `av.parity.1094.python-error-catch` / av / success：error_kind mismatch: expected 'python.5', actual 'python.10'
  - `av.parity.1094.python-error-uncaught` / av / diag：error_kind mismatch: expected 'python.5', actual 'python.10'
  - `av.parity.1094.python-unicode` / av / success：exit mismatch: expected 42, actual 0
  - `av.parity.1094.error-message-oracle` / av / success：stdout mismatch: expected b"caught: PyException ValueError: invalid literal for int() with base 10: 'abc'\nend\n", actual b'caught: PyException SystemError: null argument to internal routine\nend\n'
  - `av.parity.1094.py-object-not-callable` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': 'PyException SystemError: null argument to internal routine'})
  - `py.slicing.1127.torch-zero` / av / diag：error_kind mismatch: expected 'python.5', actual 'python.1'
  - `py.float-args.1129.sqrt-runtime-negative` / av / diag：outcome mismatch: expected success, actual 'diag' ({'stage': 'run', 'code': 'lang.error', 'message': 'PyException TypeError: bad argument type for built-in operation'})
  - `py.float-args.1129.sqrt-uncaught` / av / diag：error_kind mismatch: expected 'python.5', actual 'python.3'
  - `py.float-args.1129.sqrt-nested-first` / av / success：stdout mismatch: expected b'PyException ValueError: expected a nonnegative input, got -4.0\n1\n', actual b'PyException TypeError: bad argument type for built-in operation\n1\n'
  - `py.float-args.1129.sqrt-nested-shifted` / av / success：stdout mismatch: expected b'PyException ValueError: expected a nonnegative input, got -4.0\n1\n', actual b'PyException TypeError: bad argument type for built-in operation\n1\n'
  - `py.mixed.1133.explicit-extraction` / av / success：stdout mismatch: expected b'-0.25\n-0.25\n3\n', actual b'<NULL>\n<NULL>\n<NULL>\n'
  - `py.mixed.1133.list-mixed` / av / success：stdout mismatch: expected b'1\n2\n2\nany\ntrue\nall\nfalse\nfind\nfind\n2\n-2\n2\n23\n', actual b'1\n2\n2\nany\ntrue\nall\nfalse\nfind\nfind\n2\n-2\n<NULL>\n<NULL>\n'
- **owner（待回签）**：AV Python foreign/import provider 运行时维护方。
- **关闭条件**：对应 owner 定位并修复/确认既有产品边界；在原样输入或获准修订的 oracle 上复验该组，记录结果并回签；未关闭前保持 OPEN、不得计 PASS。

- **修复复验（2026-12-19，PLAN-1377 T-15 work signoff）**：13 个原 FAIL 全部在最终 HEAD `1d9f153a4a` 的 x86-64 Aunix 实跑转 PASS（0 FAIL，原 PASS 不退化、原 SKIP 不变，见 `phase-b/T15/round01/final-language-reconciliation.json` SHA-256 `5d32ac3786fa6882d39ab392cb5cf05ecd48e3df835dade0e2a512f13e3c6f25`）。environment: matching Aunix Python3.14.7 env (provider PYO3 3.14 ABI), no source commit for the 60 Python rows；修复提交 （无源代码提交，目标解释器环境替换）。责任人/修复实施者按 r5 于本案内复核确认，独立 T06 复审待核。

## D-1377-04 — ac-direct native closure capture domain unsupported/divergent（CLOSED-WORK，2026-12-19，PLAN-1377 T-15，独立T06待核）
- **来源/证据**：x86-64 Aunix 最终候选 9dc 的 language 实跑；t05/language-reconciliation.json 的 67 FAIL 明细，本组 4 行。成员逐条列在 t05/failure-routing.json。
- **实际结果**：以下声明适用格真实 FAIL，不是 PASS、未改预期、未从分母删除。
  - `av.parity.1363.closure-borrow-sync` / ac-direct / build_error：build_error (mn.unsupported.capture): capture type Some(StrView) is outside the native closure domain (i32/bool by value, explicit move Str, non-recursive owned records, List \
                 and Variant cells; closure
  - `av.parity.1363.closure-shared-writer-reader` / ac-direct / build_error：build_error (mn.unsupported.capture): Shared captures are outside the native closure domain (explicit move, by-value scalars and typed-only deep clones; the shared/AV contracts keep their own support)
  - `av.parity.1363.closure-shared-bool-toggle` / ac-direct / build_error：build_error (mn.unsupported.capture): Shared captures are outside the native closure domain (explicit move, by-value scalars and typed-only deep clones; the shared/AV contracts keep their own support)
  - `av.parity.1168.closure-shared-capture-counts` / ac-direct / build_error：build_error (mn.unsupported.capture): Shared captures are outside the native closure domain (explicit move, by-value scalars and typed-only deep clones; the shared/AV contracts keep their own support)
- **owner（待回签）**：ace-native direct AC closure/lowering 维护方。
- **关闭条件**：对应 owner 定位并修复/确认既有产品边界；在原样输入或获准修订的 oracle 上复验该组，记录结果并回签；未关闭前保持 OPEN、不得计 PASS。

- **修复复验（2026-12-19，PLAN-1377 T-15 work signoff）**：4 个原 FAIL 全部在最终 HEAD `1d9f153a4a` 的 x86-64 Aunix 实跑转 PASS（0 FAIL，原 PASS 不退化、原 SKIP 不变，见 `phase-b/T15/round01/final-language-reconciliation.json` SHA-256 `5d32ac3786fa6882d39ab392cb5cf05ecd48e3df835dade0e2a512f13e3c6f25`）。source commit(s)；修复提交 e230fec534。责任人/修复实施者按 r5 于本案内复核确认，独立 T06 复审待核。

## D-1377-05 — ac-direct overflow trap rejected as lower.domain adapter（CLOSED-WORK，2026-12-19，PLAN-1377 T-15，独立T06待核）
- **来源/证据**：x86-64 Aunix 最终候选 9dc 的 language 实跑；t05/language-reconciliation.json 的 67 FAIL 明细，本组 1 行。成员逐条列在 t05/failure-routing.json。
- **实际结果**：以下声明适用格真实 FAIL，不是 PASS、未改预期、未从分母删除。
  - `av.parity.1079.overflow-is-not-wrap` / ac-direct / diagnosed：stage mismatch: expected 'run', actual 'typecheck'
- **owner（待回签）**：ace-native direct AC scalar/MIR lowering 维护方。
- **关闭条件**：对应 owner 定位并修复/确认既有产品边界；在原样输入或获准修订的 oracle 上复验该组，记录结果并回签；未关闭前保持 OPEN、不得计 PASS。

- **修复复验（2026-12-19，PLAN-1377 T-15 work signoff）**：1 个原 FAIL 全部在最终 HEAD `1d9f153a4a` 的 x86-64 Aunix 实跑转 PASS（0 FAIL，原 PASS 不退化、原 SKIP 不变，见 `phase-b/T15/round01/final-language-reconciliation.json` SHA-256 `5d32ac3786fa6882d39ab392cb5cf05ecd48e3df835dade0e2a512f13e3c6f25`）。source commit(s)；修复提交 295773a0a6, a1857d7747, 1d9f153a4a。责任人/修复实施者按 r5 于本案内复核确认，独立 T06 复审待核。

## D-1377-06 — ac-direct entry/script coexistence exit value differs（CLOSED-WORK，2026-12-19，PLAN-1377 T-15，独立T06待核）
- **来源/证据**：x86-64 Aunix 最终候选 9dc 的 language 实跑；t05/language-reconciliation.json 的 67 FAIL 明细，本组 1 行。成员逐条列在 t05/failure-routing.json。
- **实际结果**：以下声明适用格真实 FAIL，不是 PASS、未改预期、未从分母删除。
  - `av.parity.1362.entry-script-coexists-main` / ac-direct / None：exit mismatch: expected 42, actual 7
- **owner（待回签）**：ace-native direct AC entry semantics 维护方。
- **关闭条件**：对应 owner 定位并修复/确认既有产品边界；在原样输入或获准修订的 oracle 上复验该组，记录结果并回签；未关闭前保持 OPEN、不得计 PASS。

- **修复复验（2026-12-19，PLAN-1377 T-15 work signoff）**：1 个原 FAIL 全部在最终 HEAD `1d9f153a4a` 的 x86-64 Aunix 实跑转 PASS（0 FAIL，原 PASS 不退化、原 SKIP 不变，见 `phase-b/T15/round01/final-language-reconciliation.json` SHA-256 `5d32ac3786fa6882d39ab392cb5cf05ecd48e3df835dade0e2a512f13e3c6f25`）。source commit(s)；修复提交 295773a0a6。责任人/修复实施者按 r5 于本案内复核确认，独立 T06 复审待核。

## D-1377-07 — av entry-missing diagnostic stage differs（CLOSED-WORK，2026-12-19，PLAN-1377 T-15，独立T06待核）
- **来源/证据**：x86-64 Aunix 最终候选 9dc 的 language 实跑；t05/language-reconciliation.json 的 67 FAIL 明细，本组 1 行。成员逐条列在 t05/failure-routing.json。
- **实际结果**：以下声明适用格真实 FAIL，不是 PASS、未改预期、未从分母删除。
  - `lang.02_basics_200_entry_missing` / av / diag：stage mismatch: expected 'verify', actual 'lower'
- **owner（待回签）**：AV language lower/verify diagnostics 维护方。
- **关闭条件**：对应 owner 定位并修复/确认既有产品边界；在原样输入或获准修订的 oracle 上复验该组，记录结果并回签；未关闭前保持 OPEN、不得计 PASS。

- **修复复验（2026-12-19，PLAN-1377 T-15 work signoff）**：1 个原 FAIL 全部在最终 HEAD `1d9f153a4a` 的 x86-64 Aunix 实跑转 PASS（0 FAIL，原 PASS 不退化、原 SKIP 不变，见 `phase-b/T15/round01/final-language-reconciliation.json` SHA-256 `5d32ac3786fa6882d39ab392cb5cf05ecd48e3df835dade0e2a512f13e3c6f25`）。source commit(s)；修复提交 97dc3becdc。责任人/修复实施者按 r5 于本案内复核确认，独立 T06 复审待核。

## D-1385-01 — Win64 未初始化数据节的 A09 COFF 单元缓存恢复（CLOSED，2026-12-20，PLAN-1417）

[1417 修复和复验](archive/1417-win64-coff-uninitialized-section-restore.md) · `7924b8b470`。仅原始指针为 0 且内容类型位恰为未初始化数据时允许无文件载荷。原 569 B 对象按键和 ID 可重开，带非零指针的越界 `.bss`、混合标志、重定位及后续表仍严格检查，十种损坏件均拒绝。生产 console 路由未改变。以下保留发现时的记录。

`crates/av/src/coff_admission.rs::check_coff_relocatable` 对每个节要求原始数据窗口落在对象内，但不豁免 `SizeOfRawData > 0` 而 `PointerToRawData = 0` 的未初始化数据节。console 车道的单元各带一个 64 KiB 的 `.bss` 暂存，经 `ace_native::cache::put_unit` 存入 A09 后在读取时被拒：`Admit("coff", "section raw-data window overruns the object")`。现网不受影响：console 车道不缓存单元；Windows 驱动实际缓存的语言与标量单元只有 `.text`。ELF 检查器跳过 `SHT_NOBITS`，所以 ELF console 单元可以缓存，两侧不对称。
- **影响**：目前没有消费者。任何今后把 console 单元纳入 A09 的车道都会在读取侧失败：存入成功、恢复被拒，污染留在存储里直到被逐出。
- **关闭条件**：出现需要缓存 console 单元的车道时，按 `IMAGE_SCN_CNT_UNINITIALIZED_DATA` 豁免该类节，并补一条“`.bss` 节原始窗口越界仍然拒绝”的负控。owner 为 S3b / PLAN-1390 或首个受影响车道。
- **来源**：PLAN-1385 用例 `plan1385_v01_windows_unit_lane_still_round_trips_its_product` 的首版误用了 console 单元（`1385-w04`），已改为语言单元；计划归档件 `docs/plans/archive/1385-m35-ac-native-target-identity.md` §9。
- **2026-12-20 Windows 再验**。[1400 r04 bss4](archive/1400-m35-windows-native-abi-acceptance.md) 在 bcaa0f2661 直接写入 569 B 的 AMD64 console 单元，.bss 大小 65536，原始指针 0，flags c0100080。重新打开存储读取仍拒绝原始数据窗口。真实控制台不经过这条单元缓存路径。生产语言单元冷建、重开、变更、恢复均通过。W4 将额外检查记失败，不替代原关闭条件。

## D-1385-02 — 固定组驱动对含 `case-*` 组的并集使用 `--timings` 时在结果写完后以退出码 2 结束（CLOSED，2026-12-20，PLAN-1421）

`scripts/test-governance/fixed_cost.py::summarize` 在汇总检查行时读取 `item['suite']`（第 63 行），而 `run_case` 产出的检查行没有 `suite` 键。`cargo t <含 case-* 组的并集> --run-prepared … --timings` 因此在 `results.json` 与各 `result.json` 已经写完、`gate_passed` 已为 `true` 之后抛 `KeyError: 'suite'`，被顶层处理器转成 `fixed tests: 'suite'` 与退出码 2。只含 nextest 组的并集不受影响。
- **影响**：带 `--timings` 的混合并集无法充当“父进程退出码 0”的门禁，只能去掉 `--timings` 重跑；PLAN-1385 的 `1385-g04/verify` 即因此不计入通过执行。
- **关闭条件**：`summarize` 改用检查行既有字段（例如 `execution_key` 的 suite 段），并补一条含 `case` 组的 `--timings` 回归。owner 为 `scripts/fixed-tests.py` 与 `fixed_cost.py` 的维护者（PLAN-1393 固定组平台审计线）。
- **来源**：PLAN-1385 `1385-g04` 的 `union.err`；本案未改动 `scripts/`。
- **关闭记录（2026-12-20，PLAN-1421，提交 `77d5fa9883`）**：`fixed_cost.summarize` 改以检查行的 `execution_key`（`suite:摘要:case:check`）取 suite，旧行的 `suite/case/check` 仍可读，畸形身份与重复键具名报错；回归为 `test_ace_cost_report.CheckTimingIdentity`（4 例）。冻结面同一份 11-entry 清单带 `--timings` 重放产出 `timings.json`（8219 条逐项复算相等，`complete` 随总门），不再以 `'suite'` 退出 2。`ace-native` + `case-ac-language-parity` 两端均在同一轮内。

## D-1395-01 — Gen1 worker 的非 Windows 构建阻塞（CLOSED，2026-12-20 PLAN-1406）

- 在 Linux ARM64 的 D3 基面运行 `cargo t ace-aac-gen1 --discover-only`，nextest 构建子进程 exit 101。非 Windows 分支在构造提供方前返回，`tests/aac-gen1/src/bin/gen1-worker.rs:617` 的 `foreign_art` 只剩 `None`，到 647 行访问 `art.admitted` 时触发 E0282。单独列出 lib 的两例无法代表该组可运行。
- [D4](archive/1406-m35-spark-aac-native.md) 在 Spark 修复提供方的条件编译，重跑发现和真实编译、链接、执行。C/Python 明确拒绝，无提供方的下一次请求有效。W2 仍须在 Windows x64 MSVC 重验 PE 和原有提供方，完整自举归 M7。D3 覆盖和复现见 [PLAN-1395](archive/1395-m35-aac-portable-development.md) §9。

## D-1400-01 — Windows AV 成功加载 C provider 后，销毁调用表仍占用 DLL（CLOSED，2026-12-20 PLAN-1402）

- Windows x64 MSVC，`404d612487`。用 `prepare-av-providers` 制备 parity1093_c，经 `foreign_source::load_provider` 装载，`dispatch_view(c_strlen, b"a\0b")` 返回 1。销毁声明与最后一张表后，GetModuleHandleW / GetModuleFileNameW 仍查到原路径，非截断写打开报 Windows 32。两次装卸的映射序列为 0/1/1/1/1。旧进程退出后才在同一副本路径装入新版本，返回 11，销毁后再次复现。Rust 对照 0/1/0/1/0，同进程 3→13。C 缺第二个导出的失败分支正确卸载。
- `crates/av/src/foreign_source.rs` 的 `load_prepared_c` 成功返回表时没有像 Rust 路径那样绑定库的所有权。该路径源自 1093。与 `3943fb3a0b` 的相关源文件一致，未定位为本期新引入。交 AV 加载器维护者与 1398 T-05，阻断 1400 V-05。关闭需证明合法调用至最后一名持有者退出、部分绑定失败均准确释放，旧表存续期间合法，释放后可同进程原路径换版，并重跑 [1400 §9](archive/1400-m35-windows-native-abi-acceptance.md) 的原输入与正常邻例。
- [1402 §9](archive/1402-av-prepared-c-dll-lifetime.md) 合入 bf6b2fee0b。已在最后一个持有者退出后卸载，双表、代际和部分绑定失败均已核实。C 映射 0/1/0/1/0，原路径重开 1→11，Rust 3→13。原 7 次失败重放通过，完整 Windows ace-av 2621/2621。

## D-1400-02 — C provider 仅缺 DLL 时失败分类与 AV 规范不一致（CLOSED，2026-12-20 PLAN-1402）

- 在完整 parity1093_c 描述符旁只缺 DLL。`load_provider` 与 `language_source_worker::serve` 均在 admit 阶段给出 `foreign.artifact`，未产生调用值。按 [既有规范](../specs/auto-av/language-parity.md) 应为 `foreign.prepared`。对照缺描述符、Rust 缺 DLL 均为 `foreign.prepared`，确有文件但摘要错误为 `foreign.artifact`，完整闭包重试 `c_strlen("hello")` 返回 5。
- 交 AV 加载器及固定组准备入口维护者，关联 1398 和 [1400 V-05](archive/1400-m35-windows-native-abi-acceptance.md)。`load_prepared_c` 在文件缺失时直接将摘要读取错误映射为 artifact。关闭需按既有合同区分缺件与坏摘要，核 worker 与直接入口、同名库不可替代、拒绝无调用和恢复后成功。
- [1402 §9](archive/1402-av-prepared-c-dll-lifetime.md) 合入 bf6b2fee0b。AV 直接、worker、Native 两个实际消费者均区分 foreign.prepared 和 foreign.artifact，未回退同名文件，恢复成功得 5。原 7 次失败重放通过，完整 Windows ace-av 2621/2621。

## D-1400-03 — AAC 编译期驱动未同步分页输入，无法制备 1055（CLOSED，2026-12-20 PLAN-1414）

- Windows x64 MSVC，`42d9989bf5`。在已制备 Collections 与 Bridge、Gen1、1046 和 1047 均成功的环境中，以 `aac-ct-bootstrap,aac-foreign-semantics` 构建 ace-aac-syntax-conformance 的 prepare-native。传新绝对目录及 `ct`，1.1663467s exit 1。首个实测失败为 `app::client source.module-missing unknown module app.paged @231..263`，发生在编译阶段，未调用 DLL。该版本与修复前的这部分输入相同。
- `tests/aac-syntax/src/native.rs::ct_modules` 只放入 digest、client、invoke。实际导入还需 `paged.at`、`paged_file.at`。静态追溯到 1054 的分页迁移 1298d46f9f。另查 `tests/aac-syntax/ct_driver.at` 的读写仍按扁平字节处理，`crates/aac-bridge/tests/hosted.rs::run_gen0_ct_client` 的模块和实参也需要复核。
- **关闭记录（2026-12-20，[PLAN-1414](archive/1414-aac-ct-driver-paged-sync.md)，修复 `28a43d1622`，合入 `e3d1807ad1`）**：已同步全部三处至 `app.paged` / `app.paged_file`（`List<List<int>>`），`ct_fingerprint()` 涵盖两模块。实测 `prepare-native ct` 4.699s exit 0、`prepare-native semantic` 116.022s exit 0、`semantic_conformance` 4 项 CT 用例 4/4 通过（4.57s）、`ace-aac-bridge --test hosted` 2 项 `gen0_native_auto_client_` 消费者 2/2 通过（3.71s，含 `MN-COLL live=0`、临时文件删除与 SDK 60/2/9 断言）、固定组 `ace-aac-bridge` 12/12 PASS（`results.json` SHA-256 `2b9e4d3e538c2e499cdf5dae94edcfc231c67fec790d909095f08af7b5364403`）。独立复审 pass。

## D-1400-04 — AAC 嵌入语法资料与当前编译结果不一致，Gen1 启动对照失败（CLOSED 2026-12-20 PLAN-1415）

- Windows x64 MSVC，`022a363820`。见 [1400 §9](archive/1400-m35-windows-native-abi-acceptance.md) 的 r03。ace-aac-syntax 53 项中 16 项失败，其中 15 项含语法身份、解析表或 CST 对照差异，条件导入另列下项。aac1046_grammar_data_identity_binding 报 embedded auto grammar hex drifted。嵌入 auto 为 29,800 字节、466 个 64 字节块，按当前 base profile 编译为 29,577 字节、463 块。规则数 265 与 263。corpus_basics 首差节点 n2097176、字段 14 与 n2097174、字段 13。
- Gen1 的 gen1_boot_native_matches_independent_reference 期望 116995691，实际 240623602。gen1_main.at 混合 auto_parts().len()，boot_oracle.rs 重新编译后按 64 字节向上取整。替换该项后尚有 34 次混合，按既有公式加 (FNV32("466")−FNV32("463"))×31^34 再模 2^31，恰得实值。该例无 DLL 请求。
- 交 AAC 语法、Gen1 和 017/018 前端维护者。需先对齐生产 frontdoor.rs 的 file-mode 及配置 overlay 与生成器、独立对照的 profile 约定，核全部 profile 和既有资料生成入口，再更新 aac/syntax/syntax_grammar_data.at 并重建 1046、Gen1、实跑原对照与受影响消费。保留原断言和数量，不修改预期常数放行。
- [1415 §9](archive/1415-aac-windows-grammar-and-contract-parity.md) 已合入 bcaa0f2661。对齐 auto/aac 文件模式与生产入口，保留完整 64 位修订。八套资料逐字节核同，复验 15 项 Syntax 与 Gen1 Boot，16/16。

## D-1400-05 — AAC 条件符号列表与提供方候选未产出目录（CLOSED 2026-12-20 PLAN-1415）

- 同版 `aac1046_symbol_list_imports_keep_provider_and_conditional_candidates` 在 `tests/aac-syntax/tests/conformance.rs` 由 run_native_catalog 输入 alpha.at 的 #in sys is current、两组条件 use 与 pub spec fn x() int 以及提供方 alpha.at.at，实际 MODULE_ERR SYNTAX alpha.at。预期 CATALOG，含同一 guard 下的四条候选和提供方两条候选。该例只解析源码，不执行跨平台程序。
- 与 D-1400-04 分列，当前未证明同因。交 AAC 目录与解析维护者。关闭需核规范、分别隔离条件导入和 spec 声明，复验原样本、无条件列表、缺模块与环路拒绝，并保留候选顺序。

- r03 用同版 1046 驱动追加隔离。`aac` 下单独条件导入无诊断，单独 `pub spec fn x() int` 得 3..19 recovered at malformed spec-item，组合后 84..100 同诊断。packages-ct 两者都接受。先排查声明分派和恢复优先级，不能据此删去条件导入或直接改 profile。
- [1415 §9](archive/1415-aac-windows-grammar-and-contract-parity.md) 已合入 bcaa0f2661。复合 aac 先试无恢复的 spec fn，使命名 spec 恢复不再吞掉要求声明。原条件目录、guard 和顺序通过，无条件、缺模块、环路及两种声明均复验。

## D-1400-06 — AAC 外部声明测试要求旧的 pending 阶段输出（CLOSED 2026-12-20 PLAN-1415）

- Windows 022a363820，r03 的 semantic_foreign 5 例仅 rejects_substituted_physical_layout_and_unknown_provider 通过。checks_c_provider_handle_credentials_and_callback_targets、checks_source_calls_before_whole_hir_admission、compares_c_record_name_field_order_and_lane_types、keeps_credentials_distinct_between_admitted_c_providers 均在首个合法样本收到 hir(...)，断言仍要求 aac.type-report/1，后续负控未执行。
- 1252 已支持准入后产出受检 HIR。核 tests/aac-syntax/src/native.rs 的 verify 请求、semantic_driver.at 的 has_non_foreign_pending 与[现行语义](../specs/auto-ac/aac-complete-semantics.md)。交 AAC 语义负责人区分类型报告与 HIR 阶段，保留授权、回调、布局及错件拒绝，再验完整五项。尚未进入 DLL 运行时装载。
- [1415 §9](archive/1415-aac-windows-grammar-and-contract-parity.md) 已合入 bcaa0f2661。分别核授权页的类型事实和受检 HIR 外部调用偏移，恢复全部负控。原 4/4、完整 5/5。

## D-1400-07 — AAC 两个文本测试的能力及诊断约定不一致（CLOSED 2026-12-20 PLAN-1415）

- 022a363820，aac1050_bridge 的 auto_text_abc_runs_through_bridge_av 以空 capabilities 请求带 ac.runtime.text.v1 的 ABC，bridge.capability 拒绝。见历史 D-1142-14 附注。直接 AV 文本结果 3 和 Bridge 无文本记录例通过。应由 Bridge 测试负责人复核显式授权与缺授权负控，不能放宽准入。
- aac1050_mir 的 aac1068_t17_fresh_text_literals_fill_owned_list_elements_in_av 先得到正确的 42，借用文本写入 List<Str> 也被拒，预期 ERROR type.unresolved，实际 ERROR source.type-mismatch 0 64..85。交 AAC 语义与 MIR 负责人核对 mismatch_list_element 分支和规范，保留借用拒绝与正例，分别重验两例及对照。
- [1415 §9](archive/1415-aac-windows-grammar-and-contract-parity.md) 已合入 bcaa0f2661。保留缺授权拒绝，授文本能力后实得 3。新字面量列表得 42，借用精确拒绝且无 ABC。原 2/2，Bridge 2/2、MIR 103/103。

## D-1400-08 — source publication 的指针原子替换在长路径下失败（CLOSED 2026-12-21 PLAN-1400）

- Windows master `00145dec1b`，1400 r07。`ace-abi::source_foreign::source_foreign_formal_cache_discovery_budget_keeps_pointer_and_repairs_without_production` 在 scratch 根为 `D:\autostack\plan-artifacts\plan-1400\auto-lang\r07\tmp` 时三轮复现：`foreign.publication.replace: 系统找不到指定的路径。 (os error 3)`。首败于 cache-index-baseline，`actual_exit` 未到 42。
- 根因在 `crates/abi/src/source_publication.rs:634` 的 `atomic_replace`：直接以 `MoveFileExW` 替换指针，路径未加 `\\?\` 前缀。Rust 标准库写临时文件可处理长路径，裸调用在路径超过 MAX_PATH 时返回 ERROR_PATH_NOT_FOUND。独立探针 r07/moveprobe.rs（不链接仓库代码）在 284 字符路径下：`std::fs::write` 成功、裸 `MoveFileExW` 失败、加 verbatim 前缀后成功。
- 影响与定位过程：工程或临时目录足够深时，受检 source 的当前指针无法发布，旧指针保留。属真实产品缺陷。首版登记中的“路径长度梯子”一条作废：那次梯子跑在错误的测试二进制上，是零执行记录，不构成证据。
- [1400 §9](archive/1400-m35-windows-native-abi-acceptance.md) 修复阶段，2026-12-20 用户裁定在案内修复。`4ff17c14c0`（专树 `43ec29f518`，仅换基）：`atomic_replace` 先以 `std::path::absolute` 解析，再传 `\\?\` verbatim 宽串（UNC 转 `\\?\UNC\`，已是 verbatim 或 `\\.\` 的保持不变）；标志、错误前缀和非 Windows 桩不变。首版只加前缀，使带正斜杠根的调用方报 os error 123、ace-abi 7 项红，已更正。新增 4 个单测（超 MAX_PATH 指针发布与覆盖、缺临时件拒绝、正斜杠根、前缀规则），`foreign.publication.replace: ` 前缀对解析失败同样成立。独立复审无阻断项。
- 回验：在原失败环境（scratch 根 `…\r07\tmp`）以同 prepared.json 重跑 ace-abi **458/458**，results.json `8d3b9617f91f8cb02e9fdb0811d6a05d593027855cd271309a31d789ad2a1b0c`，prepared.json `eb63aa07…`；连带 ace-native 545/545、ace-av 2624/2624、ace-aac-syntax 56/56、语义集 193/193。已在候选 `3d0aafb620`（`r09/gen1-only-run/results.json` `b705579304f407a80f0c21f63fea87cea3607e084f8ad7b106e1cc66291d51ac`）复验 `ace-abi` **459/459**、`ace-av` **2624/2624**、`ace-native` **545/545**、`ace-aac-host` **22/22** 全绿，随 W4 `delta12` 正式关闭。
- 复审备注（未改）：宿主须 longPathAware，rustc ≥1.85 默认清单已含，自带清单且无该标志的宿主在超长路径上会得到解析失败而非 os error 3；verbatim 下末尾点/空格与 DOS 设备名不再被归一化，调用方名称均为生成名，属理论边界；`crates/collections-runtime/src/pio_1147.rs`、`crates/av-core/src/platform_io.rs` 另有裸 `MoveFileExW`，同样超过 MAX_PATH 时无保护，未在本案范围。

## D-1400-09 — AAC 文本转换往返测试偶发首红（CLOSED 2026-12-21 PLAN-1400）

- Windows master `00145dec1b`，1400 r07 语义集单线程运行 193 项中 `ace-aac-syntax-conformance::aac1050_mir aac1068_t16_text_conversions_round_trip_checked_hir` 首红（5.46s，HIR 文本记录断言不符），其余 192 项通过。1415 在 `bcaa0f2661` 为 193/193。
- 定位（1400 r07，同提交）：首红输出是 descriptor 阶段返回 `ERROR resource.semantic`，而非断言值不同。直接计时 `aac1047-driver.exe`：verify 阶段 184ms，descriptor 阶段 2786ms；驱动的墙钟期限为 `tests/aac-syntax/semantic_driver.at` 的 `started + 5000`（`crates/semantics/src/budget.rs` 的 DEFAULT_WALL，1044 合同 `resource.semantic-wall-ms` 冻结为 5000ms）。语义集两路并发且机器另有编译负载时该用例 5.46s，越过预算，被合同内的 `resource.semantic` 拒绝。
- 单跑回执：串行 12 次全过（用例体 3.12～3.27s），双线程 62 项×4 轮全过（r07/t16/s1–s12.log、p1–p4.log）。修复后的语义集 193/193。
- 结论：不是断言或夹具缺陷，是 descriptor 阶段耗时对 5s 墙钟预算余量仅约 1.8 倍，负载下可越线。改预算属合同变更，不在 1400 授权内，故未在案内处理。交 AAC 语义负责人评估 descriptor 阶段耗时或预算口径。关闭需给出方案并在负载下多轮通过，W2 分项回填。
- **修复与关闭（2026-12-21，提交 `3d0aafb620586d2f24c4eb7a63eec7548a0ddb4c`，未改预算或 `contract-profile.tsv`）**：定位真正热点为 `aac/syntax/syntax_frontend.at::str_to_bytes` 在循环内逐字符调用 `s.char_at(i)`（底层 `utf8_scalar_at` 每次都执行整串 `utf8_check`），对 27,961 字节的 `global_schema()` 形成 $O(N^2)$ 扫描（约 3.91 亿次字节扫描），占去 2.78s。改为分治辅助函数 `str_to_bytes_into`（阈值 64，$O(N \log N)$，返回 `int 0`）。重建 `r09/sem/aac1047-driver.exe` 后复验：`aac1068_t16_text_conversions_round_trip_checked_hir` 串行 10/10 全过（**0.439～0.473s**，原 3.12～3.66s，`d1400-09-t16.log` SHA-256 `71b85750162d89d2…`）；双线程 62 项配对 **15.51s**（原 21.38～21.65s）；完整 `aac-foreign-semantics` 双线程 **249/249 PASS（93.608s，其中 `t16=0.469s`，`d1400-09-sem-t2.log` SHA-256 `f50e5e1e5e263593…`）**；`ace-aac`/`ace-aac-frontend`/`ace-aac-incremental` 全绿。随 W4 `delta12` 关闭。

## D-1400-10 — ace-abi 的 canonical 文本预算用例间歇失败（CLOSED 2026-12-21 PLAN-1400）

- `ace-abi::source_resources::source_foreign::c_cache_canonical_text_admission_precedes_store_publication_and_repairs` 在组内两次首红（r07 的 abi-run-short 与修复后的 fx2-abi-short，均在 33 字符 scratch 根下），断言 "canonical output was not rejected at its admission boundary"，输出 `accepted=true text_allocations=1 published=1 expected_text_bytes=524`；通过时为 `accepted=false … published=0`。
- 间歇性已直接复现：同一 scratch 根连续四次为过、过、过、失败；另一时段同一根下隔离单跑 6/6 失败；在 12 档不同长度的全新根下 12/12 通过；默认根下组内四次均通过。与 scratch 路径长度无关（首版把它并入 D-1400-08 的说法撤回），根因未定。
- 交 abi 缓存与资源准入负责人定位。关闭需给出原因并连续多轮通过。
- **修复与关闭（2026-12-21，提交 `17e965dd5c`）**：在 62 字符 scratch 根下确定性复现（`accepted=false text_allocations=0 published=0`，实际返回 `C cache listing: foreign.resource`，碰撞分配 `align=2`）：根因是 `crates/abi/tests/source_resources.rs` 的 `with_layout_pressure` 只比对 `size`（`5 * size_of::<(String, String)>() == 240`）而忽略 `align`（`8`），因此 120 个 `u16`（240 字节、`align=2`）的 Windows 宽路径缓冲提前触发了内存压力。已将 `LayoutPressure`/`apply_layout_pressure`/`allocated` 改为传递完整 `Layout`（`size` + `align`），新增 `with_exact_layout_pressure` 并在 `c_cache_canonical_text_admission_precedes_store_publication_and_repairs` 两处改用 `Layout::array::<(String, String)>(5)`，另增确定性回归单测 `c_cache_canonical_text_admission_ignores_incidental_path_buffers_matching_key_size`。复验：回归单测 1/1 PASS，跨 scratch 根长度 33/60/61/62(×3)/63/64/66/33(×2) 共 **11/11 PASS**（`d1400-10-verify.log` SHA-256 `27654b4d44e0e21e…`）；候选 `3d0aafb620` 默认长路径根 `ace-abi` **459/459 PASS**（`r09/gen1-only-run/results.json` `b705579304f407a80f0c21f63fea87cea3607e084f8ad7b106e1cc66291d51ac`）。随 W4 `delta12` 关闭。

## D-1399-01 — AAC 1044 合同的五个文件身份已过期（CLOSED 2026-12-20 PLAN-1416）

- W1 原 sha16 两键没有执行真实合同。Windows `bcaa0f2661` 在 1400 r04 补跑 cargo t auto-test-cases，37/43，失败均为 aac_baseline::tests::v01～v06。最小复现用同组 --test-name v01_complete_legal_contract_set_admits。首项在 design59 报摘要不符，未完成后续反控。obligation_ledger 9/9。见 [1399 §9](archive/1399-m35-windows-language-aac-acceptance.md)。
- `crates/auto-lang/test/cases/ace-m2/aac-baseline-1044/contract-profile.tsv` 的 11 个身份中，63068839be 时全部吻合。6be234d5c0 和 350d496cc1 中设计 59、AAC 路线、source/mod.rs、hir.rs、auto-source.at 已失配。原值依次 9C1280042AD15C33、F239FEA5BC83192E、E330ABDF3C36E8BA、3BDDB1926F052063、90596E57B4DD2567。实际 A85FF540C46BF13E、702CDC68452CC9B1、A1CD2F97B0339B95、AC1EF518DA89A610、E4B9350B6E0EF9D3，1415 后最后一项为 F5D5B424D6FB9820。
- 交 1044 与前端维护方按历史变更核原合同。保留 985 冻结收据、完整 16 位匹配、分母和全部反控，确认适用后才可重绑。关闭需同版核 11 项身份、原六项及完整 auto-test-cases，更新 W1 和 W4 分项。
- [1416 §9](archive/1416-aac-baseline-identity-reconciliation.md) · 3167f093cf 已合入。复核全部 11 个身份及 985 冻结段，保留路径、严格长度和原反控。原 43 个键全部通过。W1、W4 已登记。

## D-M35-OS112-LAUNCHER-AV — `028-launcher` AV 调用缺失的 `process.spawn`（CLOSED，2026-12-24，PLAN-1420 登记，OS-113 完成 Spark 复验）

- **现象**：`OS-112` Spark Linux/ARM64 `linux-r2` 实测披露 `028-launcher` AV 回归（涉及 `OS-105` 历史 `已验` 第 72 行退化及第 75 行 `未验`）；stderr 报 `app::app:1861:20` 调用 `process.spawn(...)`（AV 轨无 `process` 宿主绑定）。历史 `plan-105-spark-ledger.json` 保持只读不改写。
- **owner**：`auto-launcher`（`ca9de3b285`）。
- **关闭条件**：移除或替换 `src/front/app.at:1861` 的 AV `process.spawn` 依赖，在 Spark 复验 `028-launcher` AV 独立窗与 RQ（第 72/75 行）。
- **关闭记录**　[OS-113 §3](../../../auto-os/docs/reports/plan-113.md) 在 `auto-launcher@49a4b79d` 限定已安装入口的进程调用分支，并清理隐藏态残留输入。Linux/ARM64 第 72、75 行和 A2R 对照 77、79 均通过。

## D-M35-OS112-CONFIG-A2R-SD03 — `os-config` A2R 校验脚本传入已禁用的 `AUTOTERM_ENGINE_DLL`（CLOSED，2026-12-24，PLAN-1420 登记，OS-113 完成 Spark 复验）

- **现象**：`OS-112` Spark Linux/ARM64 实测披露 `os-config` A2R 第 143/145 行跨仓集成回归：`auto-os-config@ebdc161` 的 `verify_spark_settings.py` 传入 `AUTOTERM_ENGINE_DLL`，被 `PLAN-1445 SD-03` 打包态校验（`engine.rs:906`）拒绝。以 `--native-lib` 密封且去掉该环境变量的正例已在 Linux 探针与 Aunix/ARM64 来宾 `desktop-apps-03` 通过。
- **owner**：`auto-os-config` / 制包链（`ebdc161c34`）。
- **关闭条件**：更新 `verify_spark_settings.py` 与制包调用以使用随包密封 `--native-lib` 且不传 `AUTOTERM_ENGINE_DLL`，在 Spark 复验 `os-config` A2R 第 143/145 行。
- **关闭记录**　[OS-113 §3、§4](../../../auto-os/docs/reports/plan-113.md) 使用 `auto-os@00ffb145` 和 `auto-os-config@30ca3d95`，第 143、145 行、5 项侧车负控及来宾 PTY 均通过。Config 变基后以 `0b9445f5` 交付，补丁等价。两项 Spark 关闭记录均不代签 Win 端的采用版本。

## D-BATCH-1420-WEB-SUBSTR-TEST — `4eac70aa57` 变更 `substr` 发射后 `auto-generation-core` 断言过期（CLOSED，2026-12-24 PLAN-1420 首败与 Windows 回签）

- **现象**：2026-12-24 `PLAN-1420` `T-07` Windows 主检出单实例 `cargo t all`（`master@e12e4d24b8`，`34/35 PASS, 1 FAIL`，`1,681` 执行，`gate_passed=false`）唯一失败组为 `auto-generation-core`（62/63）：`shared_generation::backend_diagnostic_tests::web_legacy_text_uses_end_or_length_and_preserves_log_calls`（`crates/auto-generation-core/src/shared_generation.rs:1068`）仍断言 `str_substr(&(text), start, other)`。
- **归因**：提交 `4eac70aa57`（`fix(plan-041): align a2r web emitter with AV string/time/hash semantics`）有意将 `crates/a2x-rust/src/web_lib.rs:2923-2928` `"substr"` 发射改为 Unicode 标量语义 `({r_str}).chars().skip(({from}).max(0) as usize).take(({len}).max(0) as usize).collect::<String>()`，未同步更新该旧断言（同一提交还漏同步 `Cargo.lock` 中 `a2r-std` 的 `chrono`，已由独立 L0 提交 `9fbe2dd587` 修复）。`PLAN-1420` 保持零代码与零测试修改。
- **owner**：`a2x-rust` web emitter / `plan-041` 维护方。
- **关闭条件**：在独立 worktree 中对齐该测试断言（或发射语义），通过 `cargo t auto-generation-core` 63/63 及下轮批量回归。
- **复验关闭**　1440 r2 修复了断言（当前主线 `6074fe1d29`），Linux 61/61。Windows `36222dac65` 的 [`cargo t all` 收据](.last-batch-regression.json)显示 `auto-generation-core` 63/63 通过，包含上述原失败用例。共 1,681 项，34/35 调用通过，退出 1。唯一失败组为 `auto-test-cases + case-pilot`，按 `D-BATCH-1440-AACE-DESIGN59-PIN` 独立跟踪。

## D-BATCH-1440-PLAN041-SUBSTR-ASSERT — plan-041 改了 `substr` 降级，跨 crate 断言未同步（CLOSED，2026-12-24，PLAN-1440 r2）

- **现象**：2026-12-24 PLAN-1440 到期 `cargo t all` 批次（Spark Linux aarch64，`master@e5ae770c9`）`auto-generation-core` 59/61，失败 `shared_generation::backend_diagnostic_tests::web_legacy_text_uses_end_or_length_and_preserves_log_calls`：断言 `rust.contains("str_substr(&(text), start, other)")` 不成立，实际生成为 `(text).chars().skip((start).max(0) as usize).take((other).max(0) as usize).collect::<String>()`。
- **归因**：提交 `4eac70aa5`（`fix(plan-041): align a2r web emitter with AV string/time/hash semantics`，2026-12-22）把 `crates/a2x-rust/src/web_lib.rs` 中 `substr` 的降级由 `a2r_std::str::str_substr(..)` 改为内联写法，未更新另一 crate 的这条断言。`shared_generation.rs` 自 1419 覆盖提交 `73cafd8f87` 起未改。代码生成与平台无关，1419 批次（Windows）该项为绿，故判为 `master` 上 1419 之后的产品线回归，不是 Linux 平台差异。**未裁定**应改断言还是改发射器：需 plan-041 维护方确认内联写法即预期语义。
- **owner**：plan-041 / `a2x-rust` Web 发射器维护方。
- **关闭条件**：确认 `substr` 预期降级后，同步 `backend_diagnostic_tests` 断言或回退发射器，`cargo t auto-generation-core` 61/61 PASS。
- **关闭**：PLAN-1440 r2（`master@d8c5c19db`）把断言改为 plan-041 之后的标量降级写法，并加 `!contains("str_substr(")`。Linux 批次 `auto-generation-core` 61/61 PASS。

## D-BATCH-1440-A2R727-LINUX-QUEUED-DEADLINE — Linux 上排队 job 到期返回 `Transport` 而非 `Timeout`（OPEN，2026-12-24 PLAN-1440 batch 观测；Linux 侧已由 PLAN-1440 r2 修复，待 Windows 复验）

- **现象**：同批次 `a2r-std` 118/119，失败 `http::client::tests::plan727_execute_queued_deadline_bounded`：期望 `Err(Timeout)`，实际 `Err(Transport("error sending request for url (http://127.0.0.1:…/queued)"))`。隔离重跑 3 次全部失败，不是时序抖动。
- **归因**：`crates/a2r-std/src/http/client.rs` 自 1419 起未改（窗口内 `4eac70aa5` 只动了该 crate 的 `Cargo.toml` 与 `time.rs`），1419 Windows 批次为绿。属 Linux 上既有的行为差异，首次由 Linux 批次暴露；是否为产品缺陷（排队期限的错误分类）**未定论**，未深入传输层。
- **owner**：`a2r-std` HTTP 客户端维护方。
- **关闭条件**：定位 Linux 上排队期限路径的错误映射，修正后 Linux 与 Windows 上该测试均 PASS。
- **进展（2026-12-24，PLAN-1440 r2）**：根因是测试夹具而非产品映射——桩服务器只接受一次连接，job1 到期释放许可后监听已退出，job2 得 `ECONNREFUSED` → `Transport`。夹具改为循环接受并保持连接后，job2 走到自己的期限得 `Timeout`；产品 `client.rs` 未改。Linux PASS（`master@d8c5c19db`）。关闭条件中的 Windows 一侧未执行，故保持 OPEN。

## D-BATCH-1440-WINDOWS-ONLY-TESTS — 七项测试隐含 Windows 假设，在 Linux 上必然失败（OPEN，2026-12-24 PLAN-1440 batch 观测；Linux 侧已由 PLAN-1440 r2 修复，待 Windows 复验）

- **现象**：同批次 7 项，1419 Windows 批次全部为绿，相关 crate 在窗口内无代码变更：
  - `auto-project-model` · `generation_request_tests::t02_v02_paths_resolve_against_root`：断言 `"E:/abs"` 原样透传，Linux 上得到 `proj/ui/E:/abs`（盘符路径不是绝对路径）。
  - `auto-generation-core` · `generated_build::plan910_tests::context_uses_managed_stack_flag_and_respects_user_override`：断言链接参数含 `-Clink-arg=/STACK:268435456`（MSVC 专用），Linux 上为 `None`。
  - `auto-playground` · `notebook::tests::{test_notebook_actor_execute_and_result, test_notebook_actor_functions, p971_notebook_console_boundary_is_named, p971_v04_two_user_notebook_sessions_are_isolated}`：报 `ace.session/host-unregistered`。`crates/auto-playground/src/ace_runtime.rs` 的 `ensure_session_host()` 在 `cfg(not(windows))` 下按设计返回 `false`（ACE 桥仅 Windows 有实现），而这四项假设宿主可用。
  - `auto-api-gen` · `api_gen::tests::plan734_tauri_mock_dispatcher_invokes_generated_command`：mock IPC 报 `echo not allowed. Plugin not found`。tauri mock 在 Linux 上的行为差异，**根因未深挖**。
- **归因**：测试的平台假设，非 `master` 窗口内回归。后果是 Linux 整仓批次无法全绿。
- **owner**：各 crate 测试维护方；是否把 ACE 会话宿主桥接扩到 Linux 属设计决策。
- **关闭条件**：逐项裁定——加 `#[cfg(windows)]`/平台分支、改为平台无关断言，或补齐 Linux 实现；裁定后 Linux 批次中这 7 项不再计红，且 Windows 批次保持为绿。
- **进展（2026-12-24，PLAN-1440 r2，`master@d8c5c19db`）**：逐项裁定并落地——盘符路径、tauri mock 地址改为按平台取值；`/STACK` 测试的期望值随平台取值（产品本就只在 MSVC 注入）；4 项 notebook 测试加 `#[cfg(windows)]`（`ensure_session_host` 在非 Windows 按设计返回 false）。Linux 批次中这 7 项不再计红。关闭条件中的“Windows 批次保持为绿”未执行，故保持 OPEN。tauri mock 在 Linux 上报 `Plugin not found` 的根因仍未深挖（测试已不再依赖它）。

## D-BATCH-1440-AUTO-APE-PYTHON-PATH — `auto-ape` 三项测试以 `python` 名 spawn，Spark 上不存在（CLOSED，2026-12-24，PLAN-1440 r2）

- **现象**：同批次 `auto-ape` 37/40，失败 `tests::{managed_lsp_stdio_jsonrpc_lifecycle_sha256_and_permission_controls, process_task_streaming_truncation_timeout_cancel_and_revoke_reap, lsp_session_manager_deep_bridge_and_revoke_reap}`，均 `Io(Os { code: 2, kind: NotFound })`（`tests.rs:2198`、`:4027`、`:4853`）。
- **归因**：测试以 `Some(&["python"])` 作为托管 LSP 可执行名；Spark 的 PATH 只有 `/usr/bin/python3`。环境配置问题，非代码回归。
- **owner**：`auto-ape` 测试维护方 / Spark 环境配置。
- **关闭条件**：提供 `python`（如 `python-is-python3`）或让测试按平台探测解释器名后，`cargo t auto-ape` 40/40 PASS。
- **关闭**：PLAN-1440 r2（`master@d8c5c19db`）让测试按平台取解释器名（常量 `PY`，11 处）。Linux 批次 `auto-ape` 40/40 PASS；未改 Spark 环境。

## D-BATCH-1440-WEB-MIGRATION-HISTORY-PIN — 治理测试钉住的历史提交不在本克隆（OPEN，2026-12-24 PLAN-1440 batch 观测）

- **现象**：同批次 `web-delivery-controls` 18/19，`test_four_repository_fixed.FourOwnerControls.test_combined_migration_requires_all_current_passes` 报 `git show e45399a633a1dcf74f70943cf2d2c663791589a6:scripts/full-regression-language-ids.txt` 退出码 128。
- **归因**：`scripts/test-governance/test_identity_migrations.py` 按迁移文档的 `source_commit` 读取原始清单并核对 SHA-256；Spark 这份克隆没有该提交（非浅克隆，`git fetch origin` 后仍不可达，本地与远端 `master` 同为 `e5ae770c9`）。同一 `master` 在 Windows 上通过，说明那台仓库持有该对象。检出历史不完整，非代码回归。
- **owner**：测试治理维护方 / Spark 检出。
- **关闭条件**：取回该提交（或由维护方重绑 `source_commit` 为现行历史可达的等价提交）后，`web-delivery-controls` 19/19 PASS。

## D-BATCH-1440-AACE-DESIGN59-PIN — AAC 1044 的 Design 59 与路线图摘要失配（CLOSED，2026-12-25 PLAN-1456 两线落地）

- **2026-12-25 排期**　[1456](archive/1456-m4-aace-baseline-reconciliation.md) 负责两线核准与修复，交 [1454](archive/1454-m4-aace-joint-signoff.md) V-05 签收复验和 [1455](1455-m4-aace-mainline-integration.md) V-05 合流树复核。立案时未关闭。
- **2026-12-25 关闭（[1456 报告](../reports/plan-1456.md)，独立复审 `pass`）**　主线 `master@802916714b`（修复提交 `2a73289e1f`）重绑 Design 59 → `E4FF16CA7A1D0DDE`、AAC 路线 → `31CBADF9B3659172`；研发线 `aace-dev@a6e6c78749` 只重绑 AAC 路线 → `EC482BCCD7D5BA0D`，Design 59 保持 `1345DE82F8F2A4FF`。11 项身份在两线落点逐项复算一致，985 收据前 6217 字节未变，校验器未放宽；两线 `cargo t auto-test-cases case-pilot` 各 45/45。关闭条件中的合同义务、采用版本、冻结段与反控均已核；后续批次与 1454 重冻后的 V-05 复验、1455 合流树复核属各自收尾，不回写本条。

- **现象**：PLAN-1440 r2 合入后的整仓批次（Spark Linux aarch64，`master@d8c5c19db`）`auto-test-cases+case-pilot` 37/44，失败 `aac_baseline::tests::{v01..v06, roadmap_pin_rejects_stale_tampered_or_missing_row_and_restores}` 共 7 项：`profile.identity.design59: identity docs/design/59-aac-native-bootstrap-and-compiler-subject.md sha256 mismatch: pinned 1345DE82F8F2A4FF actual e4ff16ca7a1d…`。
- **归因**：提交 `eac3a827c`（`docs(aace): accept M4-M8 on Spark and gate dual-track product migration on M8.5`，2026-12-24）修改了该设计文档（3 行），未同步基线配置里钉住的 sha16。与 PLAN-1440 r2 的改动无关（r2 只动测试代码，不触及 `auto-test-cases` 与该文档）；上一批（`master@e5ae770c9`）该组为绿。
- **2026-12-24 Windows 复核**　[1420](../reports/plan-1420.md) 冻结版 `e12e4d24b8` 的 11 项身份一致，含 M2-A 收据的 6,217 字节冻结段。签收后 `4b723c63c4`（原记录 `eac3a827c`）调整了两份文件。`master@36222dac65` 的 [1044 合同](../../crates/auto-lang/test/cases/ace-m2/aac-baseline-1044/contract-profile.tsv)第 3、4 行分别为 Design 59 `1345DE82F8F2A4FF` → `E4FF16CA7A1D0DDE`、AAC 路线图 `AD89A6904D953C7A` → `31CBADF9B3659172`。44 项中 37 项通过，7 项都先报 Design 59。第二处由逐文件核对发现。
- **责任与范围**　按用户裁定转交 [AACE 研发线](../design/78-v06-aace-and-product-architecture.md#aace-dev)的 AAC 基线维护方。`aace-dev@3833e43316` 的 Design 59 一致，路线图为 `788A30D4072F37B0` → `EC482BCCD7D5BA0D`。两线分别核对，不直接互抄摘要。主线保留失败，M3/M3.5 按原候选收尾。
- **关闭条件**　逐条核准合同义务及采用版本，保持 985 冻结段和拒绝篡改、缺行、过期值的反控有效。复核 [AAC 校验器](../../crates/auto-test-cases/src/aac_baseline.rs) 的路线图负控，按分支复验 `cargo t auto-test-cases case-pilot`（当前主线 44 项）及后续批次。产品线采纳时另核对应结果。

## D-M4-1454-M4CE-PRODUCER-ADMISSION — `m4-checked-events` 外部入口接纳对照包与旧清单（CLOSED，2026-12-25 PLAN-1454）

- **现象**：真实外部命令 `tests/aac-syntax/examples/m4-checked-events.rs`（M4CE/1）以 `prepare-gen1-baseline` 的 `baseline-a2r` 目录为 `--gen1` 时退出 0 并写出身份，1450 `verify_external.py` 84/84；把 `compile.manifest` 换成旧两行并删收据、工具清单后同样 84/84；UI-290 `m4_aace_checked_events` 与 UI-291 `m4_aace_component_event_arguments` 以该目录连同其身份各 10/10 通过。错身份、禁用生产方、换模式目录均被正确拒绝。
- **归因**：SD-01（1449）规定 `baseline-a2r` 不被正常消费者接纳、`m4_checked_events` 须核 v3 与公开模式。库内 `m4_checked_events::admit_at` 已实现；外部命令的 `load_producer` 只读清单前两行与可执行件摘要，未接共享准入。1449 复审 F-03 仅核了库内读取者。
- **owner**：AACE 研发线，1449/1450 交付面（`m4-checked-events` 外部入口）。
- **关闭条件**：外部入口经共享准入拒绝 `baseline-a2r` 与非 v3 清单并有永久反例；更新组合标识后重放 1450 外部矩阵与 UI-290、291；由 [1454](archive/1454-m4-aace-joint-signoff.md) 复验签收。
- **2026-12-25 处置**　PLAN-1454 在案内修复：`plan-1454-dev@aabbd5ee3e`，外部命令经共享准入拒绝对照包与非 v3 清单，带永久反例；独立聚焦复审确认关闭。已合入 `aace-dev@aabbd5ee3e`，关闭。

## D-M4-1454-LSP-COMPONENT-CONFIG — LSP 生成版诊断对组件源无适用配置（CLOSED，2026-12-25 PLAN-1454 r3）

- **现象**：`m4-project-check` 的 `rules-v1` 遇到节点级箭头处理器形式（1450 组件样本、UI-291 样本）时，5 行文件返回 9 条错位语法诊断并耗时 24.2 s；再加 `view` 即 `M4PC/1 failed check-error`、`av-resource ExecutionWall`（30.6 s），无诊断。AGE Counter 样本（`on {}` 形式）13.1 s，逼近 `auto-lsp` 默认 15 s 预算。真实 LSP 进程因此无法对未保存的事件坏实参给出定位。
- **归因**：诊断后端的配置集不含适用于组件源的配置，也未对不适用的配置快速具名拒绝。最小复现与探针见 1454 §9。
- **owner**：1440/1431（`m4-project-check` 配置集）会同 1429 的配置适用性。
- **关闭条件**：诊断后端提供适用于组件源的配置或对不适用配置快速具名拒绝；真实 LSP 进程重放未保存坏实参定位与修复清空通过；由 [1454](archive/1454-m4-aace-joint-signoff.md) 复验签收。
- **2026-12-25 定性补充**　即使采用后端支持的 `on {}` 处理器形式，错实参数量、未知消息、类型不符的实参也只报参数未解析或撞 30 s 执行墙：`m4-project-check` 的检查止于绑定阶段，不做事件实参类型检查，且锁定的 `aac` 配置不含组件源。
- **2026-12-25 关闭（PLAN-1454 r3，`aace-dev@a62544e3e8`）**　`m4-project-check` 按 `config` 绑定 `rules-v1`/`rules-age-component-v1`/`rules-age-package-v1` 三个 1429 锁定 profile，物化前具名拒绝 `config-unknown`/`config-mismatch`（退出码 2），并接入共享声明审计与逐条发送实参类型检查。`m4-project-check` 22/22（7 条新增 V-06 均 ≤ 10.000 s）、真实 `auto-lsp` `lsp_event_probe_r3.py` 7/7、UI-289/290/291 各 10/10 经独立终审 `pass` 并快进合入 `aace-dev@a62544e3e8`。锁定生成 profile 与手写 `aac` 文法的子集差异另列开放债务 `D-M4-1454-LOCKED-PROFILE-SUBSET`。

## `ace-aac-frontend` 固定组在 `aace-dev` 上依赖未成文的 Gen1 预制（PLAN-1441 发现，2026-12-24）

- **现象**：PLAN-1430 落地后，`aace-dev` 上不带 `AAC1053_GEN1_DIR` 运行固定组 `ace-aac-frontend`，12 例 `m4::checked_events::*` 在 `tests/aac-syntax/tests/m4/checked_events.rs` 以具名准备错误失败（"prepare the Gen1 compile entry … and set AAC1053_GEN1_DIR"）。1430 的报告只写"测试外的显式阶段"，可复跑的命令只留在已删减的材料目录日志里。
- **影响**：后续每个合入 `aace-dev` 的计划在自己的变基复验里都会看到这 12 例红，需要自行找到配方。
- **复跑配方**（PLAN-1441 在 `eef2784946` 上实测，`plan-artifacts/plan-1441/probe/gen1_chain.sh`，配方随材料目录删除）：`cargo build --locked --offline --profile runtime-dev --target aarch64-unknown-linux-gnu -p ace-collections-runtime -p ace-text-runtime -p ace-sched-runtime`；`cargo build --locked --offline -p ace-aac-bridge -p ace-aac-gen1-conformance --bin gen1-worker --bin prepare-gen1 --bin ace-aac-bridge`；`objcopy --strip-debug` 复制 `ace-aac-bridge`、`gen1-worker`；导出 `ACE_AAC1053_BRIDGE`、`ACE_AAC1053_WORKER`、`ACE_AAC_COLLECTIONS_LIB=<target/aarch64-unknown-linux-gnu/runtime-dev/libace_collections_runtime.a>`、`ACE_PREPARE_GEN1_COMPILE_ONLY=1`，`ulimit -s 32768`，`target/debug/prepare-gen1 <新绝对目录>`（约 85 秒）；运行组时导出 `AAC1053_GEN1_DIR=<该目录>`。源码 fingerprint 变化后需重建。
- **建议**：把这段配方写进固定测试驱动的准备阶段或 1430 的规范小节；是否让这 12 例在缺入口时按"裁定排除"而非失败上报，由 1430 负责人裁定。
- **owner**：PLAN-1430 负责人 / `fixed-tests.py` 维护方。
- **关闭条件**：`aace-dev` 上按成文步骤一步准备即可让 `ace-aac-frontend` 全绿，且步骤记录在仓内文档而非材料目录。

## D-M4-1454-LOCKED-PROFILE-SUBSET — 锁定生成 profile 是手写 `aac` 文法的子集（PARTIALLY CLOSED / BOUNDARY VERIFIED，2026-12-27 PLAN-1500）

- **现象**：1450 的 `tests/aac-syntax/examples/m4-checked-events/samples/component-selectday/main.at` 含组件旁 `type Cell { … }` 记录声明、`child { onclick: … }`、`if` 表达式作发送实参等写法。逐个实测 1429/1451 锁定的 8 个生成 profile（含 `age-component`、`age-package`）均拒绝该样本：`age-h0` 13.8 s 返回 4 条语法错误，其余 7 个在错误恢复上撞 30 s 执行墙。
- **进展与诚实边界（2026-12-27，PLAN-1500，提交 `4cdff0a4d1` + `auto-parser@216385f974`）**：经纯 Auto `auto-parser-auto` 重锁全部 8 配置（40 文件）与 6 角色（30 文件）后，`component-selectday/main.at`（完整 7 发送）在生成式默认 **`aac`** 与 **`age-package`** 前端上已实现 **0 语法诊断与逐字节 0-diff CST/10 列 AST**（`m7_generated_frontend_default::v04` 实证）；`age-component` 拒绝 `$event` 系 `grammars/auto-source.at:174` 显式作用域 `child-event-payload(profiles: [age-package])`，生成式与 Rust `ace-syntax-runtime` 保持逐字节一致。

## D-M4-1455-AUTOPARSER-1436-EOF — 冻结 `auto-parser@c72274ca` 未移植 PLAN-1436 根帧 EOF 尾随 trivia flush（CLOSED，2026-12-27 PLAN-1500）

- **现象**：M4 合流树（`master` 含 PLAN-1436 + `aace-dev` 锁定 `auto-parser@c72274ca`）上，`m4::generated_profiles::v01_profile_config_document` 与 `v01_external_reopen_config_document` 在 CST 原始字节比对上仅差 3 行：EOF 尾随换行叶 `n1048576~:[34,35) exp=0 f=[]` 在生成版中归属嵌套帧 `n2097192:[27,34)`（`f=[-1,-1,]`，根 `n2097152` 为 `f=[-1,]`），而在合流后的 Rust `ace-syntax-runtime` 中归属根帧 `n2097152:[0,34)`（`f=[-1,-1,]`，`n2097192` 为 `f=[-1,]`）。其余 7 个生成配置、零诊断、10 列 AST 行、`cfg-pair` 角色行、`n_rules` 与 `n_domain_roles` 均完全一致。
- **关闭记录（2026-12-27，PLAN-1500 + `auto-parser@216385f974`）**：`aace_codegen.rs` 与纯 Auto `auto-parser-auto` 模板均已在 `p_end_list_step` 补齐 `top == 0 &&` 守卫并重锁全部 8 配置 + 6 角色；已彻底移除 `tests/aac-syntax/tests/m4/generated_profiles.rs` 中的 3 行暂行守卫 `assert_config_document_cst_parity_or_1436_eof_trivia`，恢复原始逐字节 `assert_eq!`，经纯 Auto 生成件 AV 实跑（`v04a`）与 `portable_frontend` 全绿验证。

## D-M7-B2-01..05 — Spark ARM64 AAC Gen1 CL 剩余 8 条静态语义/HIR 债务（CLOSED，2026-12-27 PLAN-1509 关闭）

- **范围**：`PLAN-1501 r2`（`ecca812cbd`）在 Spark ARM64 Gen1 单代全量 752 行 CL 实测达 `635 PASS / 31 FAIL / 86 named_gap (67 AC-SCOPE-PYTHON + 19 non-Python) / 0 adapter_error` 后，除 42 条规范/配置/跨计划边界外，剩余 **8 条普通静态 Auto 程序** 具名登记如下：
  - `D-M7-B2-01`（1 条）：`av.parity.1122.legacy-global`（跨模块 `u64` 顶层全局初始化 `hir.unsupported`）。
  - `D-M7-B2-02`（1 条）：`av.parity.1372.cross-call-finally-cleanup`（跨调用 `mut` 记录 `finally` 清理 `resource.semantic`）。
  - `D-M7-B2-03`（2 条）：`av.parity.1089.module-owned-variant-list`、`av.parity.1089.module-generic-record-items`（跨模块 `~Iter` 变体列表载荷与泛型记录元素）。
  - `D-M7-B2-04`（3 条）：`av.parity.1088.cross-module-record-template-method`、`av.parity.1364.multi-bound-nested-record`、`av.parity.1364.inherited-bound-nested-record`（跨模块泛型记录方法与多/继承 spec 约束嵌套记录）。
  - `D-M7-B2-05`（1 条）：`legacy.23_actor.012_external_enum_msg`（actor 外部带载荷枚举消息 `hir.type`）。
- **owner**：M8 静态语言完备度维护方。
- **关闭记录（2026-12-27，PLAN-1509 / `plan-1509-dev`）**：
  - 在 `aac/semantics/{desugar_source.at,semantic_tree.at,typecheck.at}`、`aac/semantics/instances/{instances_core.at,instances_methods.at,instances_types.at}` 与 `aac/hir/core_hir.at` 完整修复全部 5 组根因并同步关闭 `3` 条 `while` 语法用例（不触碰冻结 `aac/syntax/`）。
  - Spark ARM64 冷构建 release Gen1（`frontend_mode=generated-auto-av`，`handwritten_syntax_files=0`，`compiler_digest=645dfa1faf4b52261cae5225ce04919e2ba39d74680edb4056fd7f29bade61a0`）全量 752 行 `gen1_cl_matrix_replay`（`reused=0`，`gen1-cl-receipt.json` SHA-256 `ce230dd0b7810e77fd5ec70f7176d4a948b7ea76f86e686a39f4bc8d82c65725`）实测 **`646 PASS / 4 FAIL / 102 named_gap / 0 adapter_error`**（基线 `635 PASS` → `646 PASS`，`+11` 含 8/8 `D-M7-B2-01..05` + 3/3 `while`，0 回归、0 编译期误接受），且 1338 内存安全 `21/21`、AMP `57/57 + 26/26`、`spark_gen1` `5/5`、`ace-aac-bridge` `23/23`、`m7_aav_full_diff` `9/9`、`m7_aa2r_full_diff` `10/10` 与 `aace-module-dependencies.py --check --check-m8-isolation` 全绿。

## D-1483-01 · M8 主线三代认证制备被生成器输出目录冲突阻断（CLOSED，2026-12-28）

- **归属**　[PLAN-1525 r1](archive/1525-ace-three-gen-preparation-recovery.md) 已交付。影响 Spark ARM64 的 ace-aac-gen1 四个三代认证用例及依赖该固定组的合入。
- **实证**　PLAN-1483 在 master@74f234bb3f 基面用锁定 auto-parser@58dfaa8437 跑 prepare_m7_c1_three_gen，1887.307 s 返回 1。Gen2 与 Gen3 编译器、Boot 及 ABC 完全一致，12 个搬移探针通过。tests/aac-gen1/examples/prepare_m7_c1_three_gen.rs 预建 generator/gen1，随后 gen-next --build-generator 要求独占新建同一目录，报 gen-next.output / os error 17。另以空子目录独立重现，无完整收据。
- **原待核项**　重入分支读取 binary_sha256，M8 生成器写 elf_sha256。V03、V04 固定 M7 的 635/752，1509 已交 M8 Gen1 单代 646/752。未执行到这两项，禁止以预期代替实测。
- **关闭条件**　同版干净制备与安全重入、错件拒绝、三代实跑逐行对账和独立父门通过，四项测试及固定组按原边界复验。保留历史 M7 签收。
- **关闭实证**　[交付报告](../reports/plan-1525.md)，ad4690bd75。Spark 冷制备 2698.234 秒，修复 F-01 后重入 81.514 秒。三代 821 行逐项一致，各代执行 752、复用 0。日常 4/4，真实 646/752 仍由父门以退出码 3 拒绝。1483 在原专树单独重制。

## D-1520-01 · SDK 原生文本工程的能力请求与 ABC 不一致（OPEN，2026-12-29，Spark）

- [1520 §9](1520-aace-native-baseline.md) 的 `text` 对照为 `fn main() int { return "abc".len() + 39 }`。1510 SDK 及独立重建的实验 SDK 均生成 profile 3 ABC，声明 `ac.runtime.text.v1`。CLI 发送的 AQ01 能力列表为空，Bridge 报 `bridge.capability`，未生成 ELF。历史 D-1400-07 涉及测试端的请求，此处是 `m8-aace-cli build` 实际入口。
- **隔离复现**　[1520 §9](1520-aace-native-baseline.md) 追到两个位置。相同 ABC 在 CLI 的 run 下得 42。build 在 `invoke_sdk_bridge` 中构造空能力列表。仅在独立重放请求中声明该样本的纯文本能力后，Bridge 返回 5 个对象并指定 text。按该版 CLI 的链接参数只给 collections 分支附库，缺少 `ac_rt_text_scalars`。同序另加 SDK 的 `libac_text_runtime.a`，静态 ELF 得 42。以上仅为定位证据，原 CLI 仍失败。
- **跟进与关闭**　由 CLI 与 Bridge 负责人复核接管版的能力约定和文本库选择。保留准入拒绝负控，验证合法文本工程按合同路由，独立执行得 42 后才纳入可计时集合。保留拒绝记录，不放宽权限。此项不改变 1526 当前验证清单。

## D-1527-01 · 泛型名义约束错误缺少调用位置（RESOLVED，2026-12-31，PLAN-1534）

- 原记：[1527](1527-m9-spark-constraint-prototype.md) 与 [1528](1528-m9-spark-instance-edits.md) 观测到 SDK 1510 拒绝名义约束时位置为 `0 0..0`，混合例无法区分冲突调用与合法调用。
- **关闭记录（2026-12-31）**　由 [PLAN-1534](archive/1534-m9-bound-callsite-diagnostics.md)（[报告](../reports/plan-1534.md) · [第二轮独审](../reviews/plan-1534.md#round2)，合入 `master@8265cfb869`）解决：函数与类型模板两条路径共享逐出现点来源保留、跨模块声明解析与多轮展开逆映射，四个 CLI 入口（`check`/`run`/`build`/`emit-rust`）一致输出 `resolve/source.instances-bound` 原始模块、调用范围、声明槽与实参范围，拒绝无新产物且不覆盖既有成功输出；`bounds.py` 45/45、双 SDK `replay.py` 32/32（0 差）、三代固定点与固定组 114/114 全通过。

## D-1528-01 · 泛型重复使用同一记录时 AAV 与原生执行分歧（RESOLVED，2026-12-31，PLAN-1533）

- [1528 §9](1528-m9-spark-instance-edits.md) 有最小源码。[1530](1530-m9-spark-fact-handoff.md) 在重建的 1510 SDK 复核了交替实例，同一份 ABC 的原生执行得 42，AAV 第 19 步触发 `av.trap.unsupported`。单类型最小泛型例第 12 步触发异常，改成具体参数后得 42。未定位到具体实现，不能据此断定由单一后端引起。
- 2026-12-30 · E 源重组包复现。单类型最小例的两次调用都传槽 0，泛型形参编码为 Record，具体参数编码为 RecordView。按 [AAV 传参规则](../../aav/core/exec.at#L1467)，首调分别消耗和保留原槽。预算 11/12/15 的两组原始字节与观察见 [1528 §9](1528-m9-spark-instance-edits.md)。先查实例化后的非 `move` 形参如何落到 ABC，再对照显式移动、AAV 与原生行为。仍需查明分歧在何处引入。
- **关闭记录（2026-12-31）**　由 [PLAN-1533](archive/1533-m9-generic-parameter-ownership.md)（[报告](../reports/plan-1533.md) · [第十轮独审](../reviews/plan-1533.md#round10)，合入 `master@4a92bb82f2`）解决：`instances_expand.at::concrete_fn_text` 改为逐槽保留原声明模式（只读形参维持 `RecordView`，显式 `move`/`mut` 恰出现一次），配合共享层展开后受检资源检查与 `m8-aace-cli` 能力转发，Debug/Gen2 双 SDK 143/143 专测（含 1528 最小例、1364 交替调用、编辑恢复、变体与组合回归）、三代固定点及 114/114 固定组全通过。

## D-1529-01 · 借用样本的检查、执行与跨挂起诊断不一致（RESOLVED，2027-01-01，PLAN-1535 / 1536 / 1537 / 1539）

- [1529 §9](1529-m9-spark-borrow-boundaries.md) 记录了 1510 SDK 的真实分支。1086 合法再借用在检查时报 `hir.mutability`，运行得 42。1370 先消费再等待的样本进入 AAV 即报 `abc.decode.opcode`，捕获反例报 `source.closure-capture-unsupported`，未证明目标阶段已正确处理借用。
- 2026-12-30 · E 源重组包复现。五份 ABC 与旧观测一致，18 次 CLI 未发现回落。路径长度影响内存计数，相同长度时已重核，不能据汇总零存活推断逐资源释放。
- 2026-12-31 · **同步借用与移动部分已关闭**：[PLAN-1535](archive/1535-m9-borrow-move-consistency.md)（[报告](../reports/plan-1535.md) · [第十轮独审](../reviews/plan-1535.md#round10)，合入 `master@4a92bb82f2`）统一 `check`/`run`/`build` 按绑定与代次的同步借用、移动、隐式接收者、闭包与变体检查（1086 合法 42、冲突原位 `verify.mut-conflict`、1338 四项合同、双 SDK 10 组、B4 全量、三代固定点与 281/281 固定组全通过）；纯 Auto AAV 对 460 的执行已由 [PLAN-1537](archive/1537-m9-aav-borrowed-task-execution.md) 合入。
- 2027-01-01 · **编译侧跨挂起借用检查与 470 Verify 诊断已交付**：[PLAN-1536](archive/1536-m9-suspension-borrow-checks.md)（[报告](../reports/plan-1536.md) · [第六轮独审](../reviews/plan-1536.md#round6)，合入 `master@2a795be2d5`）落地 `desugar_sched.at` 原始捕获/挂起边分析与 `resources.at` 两阶段原子跨挂起检查（460 产出受检 `794 B` ABC 经 Rust `verify_abc` 与 post-1537 AAV 双端得 42、470 在 `check`/`run`/`build` 原位拒绝 `verify / verify.closure-borrow-escape` 并从 `M8_DIAG_TAXONOMY_RULINGS` 毕业 `27 → 26`，三代 CL 零差推进至 647 PASS）。
- **关闭记录（2027-01-01）**　由 [PLAN-1539](archive/1539-m9-query-and-cte-handoff.md)（[报告](../reports/plan-1539.md) · [第二轮独审](../reviews/plan-1539.md#round2) `pass`，合入 `master@e7dfabd691`）在同一冻结候选上完成 1533～1539 端到端联合验收：1536 产出的真实 460 `794 B` ABC（`ecd40164fc30…`，Debug/Gen2 双 SDK 逐字节一致）直接送入 `tests/m9/product/1537/replay.py --abc`，经同候选纯 Auto AAV（`b06fa4bbb69d…`）执行返回 `42`、真实 park/wake 与零泄漏，470 在 Verify 原位拒绝 `verify.closure-borrow-escape@130..136` 且零产物，三代固定点与三路独立恢复零字节收敛。经第二轮独立复审批准正式关闭本条（通用无栈协程帧生命周期事实仍归 M11 承接）。

## D-1535-01 · 1089 生成器前缀在 AAV 中止，SDK 原生桥拒绝（OPEN，2026-12-30）

- [yield-close.case.ad 的 borrow-mut-prefix](../../crates/auto-lang/test/cases/language/14_generators/yield-close.case.ad#L950) 在 [1535](archive/1535-m9-borrow-move-consistency.md) 发现。Spark 签收 SDK 1510 与 1535 的 it08 独立编译均为 4217 B，ABC SHA-256 `813b5d1f29407e8b14b6b78a0e05e35e27de38e50188245c07ff89aa89a62eca`。同一 ABC 用语料执行器 `abc-av-run` 得 42。两个 SDK 由同一候选 CLI 执行，AAV 都在第 86 步 `av.trap.unsupported`，零存活，静态构建都在桥准入报 `bridge.capability`，未进入链接。此处单列 AAV 与原生差异，不计为产品通过。
- 由 AAV、AAC 原生桥与 CLI 负责人分别核执行指令、声明表和类型闭包推导。关闭需同源 ABC 在 AAV、受检原生、语料执行器三端均得 42，零资源泄漏，保留实际能力不匹配、跨 yield 和借用逃逸拒绝。1535 的同步检查及生成器交接修复不改变本项验收条件。

## D-1535-02 · 借用嵌套资源记录时只读标量的原生投影（OPEN，2026-12-30）

- [1535](archive/1535-m9-borrow-move-consistency.md) 扩查时在 Spark 用 1510 签收 SDK 与 it10 从新缓存分别 check、run、build --verify-run。下列四行原文加空行，check 均 clean，均生成 725 B ABC，SHA-256 `39fb8ac4474f9b889219d5d6ccf43d7c11fd77943844bfe50279f7036b5c9d2d`。AAV 均得 42，零存活。原生桥均在 `77..82` 报 `mir.ownership-required`，将读取路径的中间字段当作按值提取资源。未签原生通过。

```auto
type A { n int; s Str }
type Boxed { item A }
fn wrap(x Boxed) int { return x.item.n }
fn main() int { let a = A { n: 21, s: "text".clone() }; let x = wrap(Boxed(a.move)); return x + 21 }
```

- 归 AAC MIR 投影和原生桥负责人。关闭需原操作保持只读视图、零所有权转移，两端均得 42 且零存活，同时直接返回 `x.item`、经局部转存再返回仍须在前端拒绝。后两项属于 1535 的拥有位置检查，在本案单测。

## D-1535-03 · SSE 解析器两例的产品检查、解释与原生执行缺口（OPEN，2026-12-31）

- [1535](archive/1535-m9-borrow-move-consistency.md) 复核 [嵌套 mut 方法](../../crates/auto-lang/test/cases/language/12_ownership/borrows-moves.case.ad#L3139) 和 [直接 drain](../../crates/auto-lang/test/cases/language/12_ownership/borrows-moves.case.ad#L3255)。同一候选 CLI、不同缓存，分别指定 1510 签收 SDK 和本案 v10 Gen2 SDK。check 均报 `source.array-lit-empty`，位置为 283..285、160..162。run 均生成 ABC，AAV 均 `av.trap.unsupported`，build 均在原生桥准入报 `bridge.capability`。两次三入口探测整命令 2.357/2.436 秒，脚本退出 0 仅表示取到上述收据。新旧产物因写回实现而变化，两个版本的失败现象相同。
- 1510 两份 ABC 依次为 7077/6541 B（SHA-256 `1edc6493b47517fb6ba5bf08698d1163841cbb82e868325c10c6334727e1c94d`、`854557c59e8533f04f68430a4a09feb8be7c99b0a289675f9a6a9a78a92a38ba`），Gen2 为 7830/7106 B（`92fa447688e0d86515772477ee478bc84fef50d4254c4ce9e551cb715ae70f27`、`2d4e334ea98074fb92d539612043f577273de085e60d9be9e551147e47981c6b`）。
- 由 AAC 检查、AAV、CLI 和原生桥负责人核空数组推断、受支持指令及闭包能力推导。关闭需两程序原文 check clean、两端按原语料输出一条事件及对应成功行、无泄漏，保留借用逃逸拒绝及原语料执行器对照。v8 的错误所有权拒绝由 1535 本案修复，不列入本项既有差异。

## D-1533-01 · 普通局部记录放入另一记录后重读原槽时两端行为不同（OPEN，2026-12-31）

[1533](archive/1533-m9-generic-parameter-ownership.md) 的变体对照中，取下所有模板、函数形参和变体仍可单独复现。1510 原包与本案 it17 产生同一 ABC，SHA-256 `8137a3573bfd528ffef4eecd32c35916f7173192e53a289e7c21509b51489fbd`。AAV 第 6 步 TRAP，原生 42。改为读两次 `p.a.n` 或显式构造 `P(A(v.n))` 时两端均为 42。

```auto
type A { n int }
type P { a A }
fn main() int { let v = A { n: 21 }; let p = P(v); return v.n + p.a.n }
```

由 AAC 记录构造与 AV 负责人核普通局部值写入字段时的复制和消费规则。关闭需在同一候选复核原例和两个对照、含资源字段与显式移交，合法输入两端一致，非法复用在执行前拒绝。此项不计入泛型形参修复的通过数。

## D-1535-04 · 异常保护下的可变调用写回在两个 SDK 后端未执行（OPEN，2026-12-31）

[1535](archive/1535-m9-borrow-move-consistency.md) 二审补测。不同于 1338 原清理例，这里需同时支持带返回值的写回与异常清理。[具体源码](../../tests/m9/product/1535/regression.py) 的 `try-left`、`try-right` 仅交换读与写两个实参。1510 原包检查 `hir.mutability`，运行和构建 `hir.unsupported`。二审候选虽通过检查，AAV 均于第 29 步 TRAP，原生均拒绝 `bridge.capability`。it21 调试版同一 ABC 的 Rust AV 已从 42/42 改正为 40/42，AAV 分别第 31、29 步 TRAP，原生桥仍拒绝。不得用 Rust AV 的值为 SDK 签收。

由 AAV 与 SDK 桥负责人复验两种顺序、异常退出、移回与清理。关闭需同源两端 40/42、拒绝无产物，检查异常路径没有重放或重复释放。

## D-1535-05 · 合并运算符的资源查询在改写前报告未解类型（OPEN，2026-12-31）

```auto
type C { n int }
fn tick(mut c C) int { c.n = 2; return 40 }
fn sum(a int,b int) int { return a + b }
fn main() int { var c = C(0); let x = Some(5); let y = x ?? tick(c.mut); return y + c.n }
```

1510 原包与 [1535](archive/1535-m9-borrow-move-consistency.md) 二审版的资源查询都报 `type.unresolved 157..173`。it21 的 check clean，AAV 与原生从 7 修正为 5，资源查询仍拒绝。由 AAC 原文类型与查询负责人核 `Some` 推断和回传。在当前及嵌套形式分别核左右分支、检查成功的原始绑定与代次、改写后失败不签发成功事实后关闭。

## D-1535-06 · 隐式接收者与投影的借用来源丢失（RESOLVED，2026-12-31，PLAN-1535）

- 原记：[1535](archive/1535-m9-borrow-move-consistency.md) 第四轮复审的联合候选 `19380ac9c3` 发现括号基底 `(p).sum(p.tick())`、字段链接收者 `p.item.sum(tick(p.mut))` 与借入 `str` 返回视图冲突漏检。
- **关闭记录（2026-12-31）**　由 [PLAN-1535](archive/1535-m9-borrow-move-consistency.md)（[报告](../reports/plan-1535.md) · [第十轮独审](../reviews/plan-1535.md#round10)，合入 `master@4a92bb82f2`）解决：已补全括号基底与字段链接收者借用来源、词法块级 `str` 视图生存期、同调用兄弟视图/双移、隐式移动与闭包/变体所有权检查，并固化于 `tests/m9/product/1535/{combined,implicit_moves}.py`；第十轮双 SDK 复验与 97 项对抗探针全通过。

## D-1533-02 · 泛型展开后的同步借用检查与多参数写回不一致（RESOLVED，2026-12-31，PLAN-1533 / PLAN-1535）

- 原记：[1533](archive/1533-m9-generic-parameter-ownership.md) 与 [1535](archive/1535-m9-borrow-move-consistency.md) 第四轮复审发现模板展开后缺失 `mut` 写回与实例内同根借用冲突检查。
- **关闭记录（2026-12-31）**　由 [PLAN-1533](archive/1533-m9-generic-parameter-ownership.md) 与 [PLAN-1535](archive/1535-m9-borrow-move-consistency.md)（合入 `master@4a92bb82f2`，第十轮双案独立复审均 `pass`）联合解决：`semantic_driver.at` 在实例展开重解析后强制运行受检资源与写回阶段，并覆盖无关模板共存、真实实例调用、展开后原文、`take-atom` 与改写后参数写入守卫，固化于 `tests/m9/product/1533/replay.py --combined`（44 项）与 `tests/m9/product/1535/combined.py`。
