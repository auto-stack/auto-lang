---
plan_id: PLAN-1520
status: executing
feature_name: aace-native-baseline
author: [Codex]
created_at: 2026-12-28
updated_at: 2026-12-28
plan_revision: 1
priority: P0
depends_on: [PLAN-1483, PLAN-1490]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary]
current_step: 1
total_steps: 6
---

# [PLAN-1520] AACE 原生工程、自举基线与中端候选复核

## 0. 变更摘要

**r1 已获确认，Spark 执行中。** 把计量入口从 Rust 种子制备移到显式 AAC 编译用户工程和下一代。为中端筛选最多一条规则，同时给共享后端提供逐阶段基线。本案不做优化。

## 1. 目标

回答三个问题。哪一段决定改完函数后多久能看到结果？同一编译器连续处理工程的实际成本是多少？1490 的候选在当前 Auto MIR、真实执行及已启用的机器优化后还剩多少空间？

## 2. 架构方案

用一个外层驱动准备隔离实验、调度真实命令、核产物和汇总计量。分开 SDK 用户工程与父代 AAC 自编译，分开计数、采样和无探针计时。复用现有工具的准入，不在驱动里复刻语言语义或后端。输出可供各案在新树从源码重建的配方。

## 3. 技术栈

仅 auto-lang，Spark Linux ARM64。Auto AAC、生成式前端、Rust gen-next 与 M8 CLI、Bridge、LLD、离线 SDK、Python 3。只读已核的外仓输入。

## 4. 需求分析与背景调查

[Design 85](../design/85-aace-native-optimization.md) · [专项顺序](../design/strategy/v06-ace-performance-roadmap.md#order) · [计量与取舍](../design/strategy/v06-ace-performance-roadmap.md#gates) · [总览](../specs/overview.md) · [AAC 服务](../specs/auto-ac/aac-service-boundary.md) · [代际认证](../specs/auto-ac/aac-certification.md)。基面 `master@2753f8ddfe`，实施前在当前已验主线复核。

- [1483](archive/1483-ace-cranelift-config-trials.md) 和 [1490](archive/1490-ace-mir-hotspots.md) 均已交付。1490 交零条规则，保留求长反例。沿用 1481 的同源控制、1482 的身份负控、1483 的配置事实与 1490 的原始候选，不迁移其绝对时间、噪声和排名。
- [M8 指南](../guides/m8-aace-cli-and-sdk.md)的用户入口是 `crates/auto-lang-ace-host/examples/m8-aace-cli.rs`，build 和 run 同取 MIR，仅前者进原生 Bridge。`scripts/m8_sdk_package.py` 的工具默认值引用历史材料，必须显式指定新件。
- `tests/aac-gen1/src/bin/gen-next.rs` 的 admit_parent_compile 核同源指纹，run_for_target 可从 seed、stage1 或 stage2 命中。跨版本旧编译器不能直接冒充当前父件。`scripts/m8_c1_three_path_recovery.py` 已有历史种子、装配与静态链接入口。
- AAC 在 `aac/hir/core_hir.at` 按条件选可达定义，再由 `aac/mir/lower_base.at` 和 `verify_base.at` 降级、验证。实测扫描和复制时只归因于实际调用。1484、1487 的 Rust 专用工作不进入此案。

## 5. 详细设计

1. **固定输入。** 拟新增 `scripts/aace_native_cycle.py`、`scripts/test_aace_native_cycle.py` 与小规模 Auto 工程夹具。以绝对 `$P` 和本案独立输出目录启动，锁源码、模块清单、上一代工具、SDK、生成器、前端、ABI、能力、预算、CPU、运行库、链接器、依赖与缓存初态；拒绝缺项、目录混用和不可重建的旧件。
2. **建立实验父代。** 复用 1515 的 admit_seed_binary、materialize_target_m8_subject、compile_auto_project 和 bridge_and_link_static_elf64 机制。历史模板只作参考，从当前 gen1_compile_modules() 和 gen1_modules() 独立装配 Compiler / Boot 全部模块，逐字节核 SDK 前端和生成式五模块，新增源必须入包。历史工具按原清单准入，在隔离目录显式编译新源码。拟为 gen-next 增加显式内部参数 `--experiment-parent "$RECEIPT"`。实验父件及所有后代使用独立清单格式、命名空间与代际收据，普通入口不可识别为合规子代。逐项重算源、过渡代、工具和输出摘要，验证真实启动和 42 探针。禁止给旧件改签、修改普通认证或把实验路径写进正式 v3。工具不可得时从已验版本或 AA2R 恢复并记录，不在待测段调 RACE。
3. **两套分母。** 工程基于 SDK 双模块和新增集合工程，另加算术、文本、准确拒绝和 1490 的可移植样本。分开单函数编辑、合法签名变更、拒绝、撤销、无变重开、坏件恢复。自举以当前源码产 Compiler 和 Boot，再运行子编译器探针。先测完整代际冷建；批量从重建被测编译器计至固定工程集最后一次独立断言，一批与连续四批分报，暖批另列。记录工具制备、实际父子代号，禁止复用历史测量件。
4. **重判热点。** 在 AAC 原始 MIR 与最终对象间对照 1490 的函数、槽、块、别名和调用，比较真实动态次数、内存及边际可省成本。另查 AAC 内的扫描、分配、帧和拷贝；记录运行库及未归因占比，不能把含子调用样本相加。采样缺失须改用校准计数或列阻塞。只有候选可证明安全、后端仍有剩余工作且有真实命中才交 1491。1490 已否决、当前已消除或无法满足等价条件时交具名不适用依据；超出候选的新机会单列。
5. **冻结再计时。** 按路线 §3～4 做两组同版本 A/A，核分母、全机占用和采样误差，冻结 D/B/M 的次数、权重、独立预期、绝对预算、上界和反例。分报 AAC、Bridge、发射、链接、运行与首个断言，避免父子耗时相加。输出重建指南、样本定义与汇总，更新路线 §2 和 §4。后案须重建本案定义，禁止依赖此处暂存物。

### 规范增量

无公开合同变化。测试专用入口与普通父件双向隔离，不新增认证种类。若必须改变正式父件准入，另提修订。

## 6. 测试设计

以下完整验证待执行，T-01 的输入核验见 §9。参照 [SDK 制备](../guides/m8-aace-cli-and-sdk.md)与 [M8 恢复](../guides/m8-candidate-signoff-checklist.md)重建全套工具，显式传 `--aac --bridge --aav --aa2r --auto-parser-auto --runtime-dir` 的本案绝对路径。T-02 提供 baseline 套件和目录检查，T-03 补采样与统计，保留完整命令。

```bash
cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli
cargo build --offline --locked -p ace-aac-gen1-conformance --bin gen-next
python3 -B scripts/test_aace_native_cycle.py
python3 -B scripts/aace_native_cycle.py --suite baseline --root "$P"
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
cargo t ace-aac-gen1 ace-aac-bridge ace-aac-frontend ace-facade
```

| 用例 | 输入与真实判据 | 关联 |
|---|---|---|
| V-01 | `m8-aace-cli --ace-impl=auto --sdk-root "$SDK" --cache-dir "$CACHE" build --project "$PROJ" --out "$ELF" --verify-run`。将 util.compute 的返回加一再撤销，独立执行 42→43→42。合法改签名及调用者保持 42，错签名、no_such_ident 核首诊与无新 ELF。新增集合调用用独立预期 42，核 profile 4/6 及实际 hosted 路由 | AC-01 |
| V-02 | `gen-next --experiment-parent "$RECEIPT" --target linux-arm64 --no-cache --compiler-entry "$PARENT" "$CHILD"`，另以新目录不加 --compiler-entry 跑 Boot 并对照 `expected_boot_reduction()`。冷建预置旧缓存仍实编；替换旧父件、过渡来源、Bridge、ABC 或新 ELF，必须定位拒绝。普通准入拒绝实验父、子、孙件；仅交 --no-cache 仍须拒。逐个追进程、工具、响应、LLD 和子代执行 | AC-01 |
| V-03 | 复跑 1490 的命中、无模板、借用结束、写入、投影与已知次数样本，关联真实负载；若表示已变，记录失配并重找真实调用。错 PID、缺符号、同型错值与插桩扰动不得产生有效排名 | AC-02 |
| V-04 | 核每臂 D 各类≥10 次、B 6 次独立重建、候选 M 预登记与完整 A/A。删慢行、重复轮次、置换 SDK、混入并发作业、伪造命中均触发失败或整对重放。复算 P90 和噪声 | AC-03 |

## 7. 验收标准

- AC-01 · work　V-01/02 两条通路的原始输入、生产者与消费者全部匹配，真实运行值及失败位置符合独立预期，待测段 RACE 与旧 project.rs 调用均为零。无误接纳、假冷建或错代发布。
- AC-02 · work　V-03 逐类列出命中、拒绝与未归因。交付零或一条规则的合法性、成本、反例与拒绝依据，证据缺失不计零。明确每个后端阶段的成本上界。
- AC-03 · work　V-04 完整分母、排除和重放可复算。交接重建命令与本轮噪声，不认领优化收益。
- AC-04 · review　独立在新目录重建两条代表路径，复核身份与统计反控、告警、遗漏及 Spec 影响。
- AC-05 · merge　冻结影响组并集与真实消费者复核，登记执行和排除、用时及批量回归到期责任，归档、清理对账。

## 8. 执行步骤

在 Spark 从已验 `master` 建 `$HOME/autostack/.wt/lang-1520/auto-lang`、`plan-1520-dev`。登记唯一材料根 `P="$HOME/autostack/plan-artifacts/plan-1520"` 的 owner、用途、路径和在途状态，核实际依赖与任务跟踪。同树实施与独立复审，主检出仅记进度。

- [✅] T-01 work · 接 1483、1490。核 §4 入口、实交结论与源闭包，冻结 V-01～04 表、预算和工具，AC-01～03。
- [ ] T-02 work · 接 T-01。在 gen-next 与拟建驱动实现隔离父代、SDK 消费、两类工程和身份反控，V-01/02，AC-01。
- [ ] T-03 work · 接 T-02。对照 AAC 降级与 Bridge 真实生产记录，补计数、反例及候选处置，V-03，AC-02。
- [ ] T-04 work · 接 T-03。跑 §6 并复核 V-04，形成 `docs/guides/aace-native-cycle.md`（拟新增），AC-01～03。
- [ ] T-05 review · 接 T-04。独立核验，写 `docs/reviews/plan-1520.md`，AC-04。
- [ ] T-06 merge · 接独立通过。执行 AC-05，合回、更新专项与报告、归档，核 `covered_commit` 和十倍数回归，按守卫清理。

## 9. 复审记录

2026-12-28 · `stage: new` · `PLAN-1520` · `plan_revision: 1` · `outcome: pass`（仅编制）· `next: work`（须先确认本版，再核 1483、1490 交付）。当前授权限设计与计划。尚未实施、实测或独立复审。

### 2026-12-28 · 启动记录

`stage: work` · PLAN-1520 r1 · executing。用户授权先启动 1520，保持 Windows 验证独立。批准文本为 `0a8f688635:docs/plans/1520-aace-native-baseline.md` §1～8（blob `33301bc56f34327800bdeb67d3252ca8802a4d9d`）。后续性能案未随本案批准。

- Codex 在 `~/autostack/.wt/lang-1520/auto-lang` 独占 `plan-1520-dev`，基面 `0a8f6886351e2247674a61d8e59348957aa14a27`。组内只读 `auto-down@ec81459e1b`、`auto-parser@58dfaa8437`。后者由 `prepare_m7_c1_three_gen` 按 `AUTO_PARSER_COMMIT` 精确核对，和 `d167ed8917` 差异仅为计划簿记。材料已登记至 `~/autostack/plan-artifacts/plan-1520`。本案按 §8 追踪。
- 与已验 `9ac32d0e9e` 对照，Cargo.toml、Cargo.lock、tests、crates、aac、aav、aa2r、stdlib、grammars 和 scripts 无差异。主检出未提交的 time_shims.rs 未带入。与 Windows [1526](1526-m85-windows-station-c-repair-and-revalidation.md) 的 `fee692ff36` 比较，gen-next、CLI、SDK 制备和恢复脚本均有交集。实验分支不回写 1526、冻结包、认证或 C/D 收据。1526 复验优先，合入前在独立候选上核双方差异，重验受影响入口。
- T-01 首验在本案树执行。离线锁定 `cargo metadata --format-version 1 --locked --offline` 0.71 s。§6 依赖与 M8 隔离命令另带 `--summary-out "$P/t01/summary.json" --graph-out "$P/t01/graph.json"`，3.17 s，退出 0，40/40 仓内边一致，37 处调用，宿主 67、AAV 7、AA2R 5、生成前端 41 份文件，违规与缺项均 0。仅依赖和隔离检查，尚未开展正式计量。

### T-01 · 已冻结的输入与验证设计

用户授权范围内启动本案，`stage: work`，r1 完成 T-01，`next: T-02`。本轮没有产品代码变更。真实 SDK、实验父代交接、V-01～04 的端到端验证和正式性能结论仍待执行。

| 范围 | 已核条件与后续固定判据 |
|---|---|
| 宿主、工具 | Spark AArch64，20 逻辑 CPU，AAPCS64，Rust/Cargo 1.100.1、Cranelift 0.126.2、Python 3.12.3、Rust sysroot 的 `lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld` 23.1.5（PATH 未提供，显式传入）。Cargo.lock SHA-256 `95d3482696657d4b1765097b9acde232acb82606bac400c739f704a893d90cf1`。制备设 `CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0 RUSTC_WRAPPER=`，target 在本案专树。临时目录和证据在 P。|
| V-01 | 取 [SDK 双模块与缺名输入](../../scripts/m8_sdk_package.py)，加 `List<int>.new()`、push(40)、get(0)+2 的集合工程；算术 19+23、文本 `"abc".len()+39`、1490 原例及无模板对照按实际支持分类。两模块改体、改签名、准确拒绝、恢复按 §6。以 ABC 偏移 6 的小端 u16 和实际 Bridge 请求核 4/6 的 hosted 路由，单看 CLI 字段不够。逐次重开不推定编译器命中。SDK 所有工具、库、前端按 T-02 新装配摘要单独绑定。|
| V-02 | 起点为 [1515 已验种子](../guides/m8-three-path-recovery.md) `d0322cf68e806fb04f0b744d579da8e97b8b13cbf4900db6144b6c83c3478124`。本轮从 `plan-1508/gen1-release/aac1053-compile.exe` 只读领取，按 1515 的独立摘要核验，仅作首个历史输入，缺失时走 §5 的恢复并重新核验。Compiler、Boot 分开走 `gen1_compile_modules()`、`gen1_modules()`，分别用 semantic_driver 和 gen1_main 为 main，Linux 去 ct_domains_win，按原函数取可达 std，main 第一。只准实验通道接过渡件，普通 `admit_parent_compile` 继续拒绝实验链，`--no-cache` 只控制缓存。子代须验证编译结果 42、Boot 宽退出 1123076701。|
| 预算 | `A2X_RT_BUDGET=2199023255552`，CLI / gen-next 的 AAC1047_STEPS 为 200000000 / 2000000000。gen-next 运行参数 900 s，CLI Bridge 剩余 30000 ms。按现行 Bridge 规则取请求剩余与相应上限较小者，hosted 上限 180 s。ABC、响应对象、元数据各 8、64、2 MiB，不放宽。 |
| V-03 | 1483 保留 none + backtracking 仅作旧臂事实。1490 原 656 处求长、同块同视图重复 0、F14 17/103 及无模板 0/0 只作对照。新轮先验借用结束、写入、投影和计数校准，再查最终对象与实测，旧排名不沿用。无合格候选不交 1491。|
| V-04 | 沿用[专项 §3～4](../design/strategy/v06-ace-performance-roadmap.md#measure)。两组同版 A/A 自对照，交错顺序。D 各类每臂至少 10 次，B 各臂 6 轮独立制备，单批与连续四批分列，单批各入选负载一次。M 有合格候选才按预登记主指标每臂至少 10 次。拒绝独列，缺失、超时、并发干扰与重放不删行。计时前再核全机、实际输入摘要、内存和冷暖条件，原门槛不改。|

**专树实测。** 观察到 live-preview 先后构建 auto-ui-tools 和 ui-desktop（PID 2944952、2964275），错开约两分钟并继续源核查，无统一测试并集。各时间为整命令墙钟，未另测发现与清理。阶段结果如下。

- `cargo build --offline --locked` 使用 §6 两入口，gen-next 加 `-vv`，37.81 s，CLI 53.40 s。另建 `-p ace-aac-bridge --bin ace-aac-bridge` 9.90 s、`--profile runtime-dev -p ace-collections-runtime -p ace-text-runtime` 1.18 s。均退出 0。SHA-256 前缀依次为 `a5938d7c67c4`、`08c74dfab0c2`、`f0076f3b3fe0`、`28bf1e69fd5b`、`6e2731ea0927`。保留原有 ace-native、ace-av 等依赖告警，不宣称无告警。
- `$P/t01/closure.py` 读取本次 Cargo 的 extern 参数，复用 gen-next 中的项目装配段和 `read_project_inputs`，不调编译入口。首轮仓外探针未解析相对 Cargo.lock（0.25 s 失败），改用本案专树同一锁的绝对路径，探针编译 2.42 s、运行 1.57 s。Compiler 76、Boot 92 个输入，各含 std 16，前端各 5/5 与 SDK 源一致。两路 **分别** 拒绝附加 syntax_lexer。source 前缀 `62e58c55c10b` / `5bb2bfb4479d`，共用 grammar `b516d90de189`、stdlib `932f90f1e475`，完整编译指纹 `85d30b1bf0e8` / `60070e1b765c`。保留 P/t01 下装配清单，不能据此认定已自举。
- `admit_seed_binary` 首轮额外假定历史种子为静态文件，0.14 s 断言失败。核实该 10,696,120 B ARM64 Gen1 为动态 PIE，1515 按架构和固定摘要准入。只读领取并校验本案副本 0.023 s，错摘要触发 `m8.recovery/tampered-seed` 0.006 s，整命令 0.09 s。SDK 的纯 Auto 工具仍必须是静态 ELF。
- `python3 -B "$P/t01/smoke.py" hosted1` 0.20 s，集合探针本体 0.113 s。该种子以 CLI 同等步数编译到 373 B ABC、profile 4（11 ms），本树 Bridge 2 单元（25 ms），LLD 链接（20 ms），静态 ARM64 ELF 817896 B，独立运行退出 42，分配和释放各 1，live=0。此处恢复脚本 `bridge_and_link_static_elf64` 显式指定 hosted、180000 ms 与 nonce 0。只证明 hosted 样本可行，尚未核产品 CLI 自动路由、30000 ms 与实验 SDK，也未证明过渡链已独立复建。无新增日常用例。

## 10. 待澄清事项

T-01 已核历史起点、入口和 hosted 样本。T-02 由实验父代负责人核完整过渡链与独立 SDK，T-04 再核独占计时窗口。缺失时保持待验。
