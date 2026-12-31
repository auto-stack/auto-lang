---
plan_id: PLAN-1520
status: archived
feature_name: aace-native-baseline
author: [Codex]
created_at: 2026-12-28
updated_at: 2026-12-31
plan_revision: 3
priority: P0
depends_on: [PLAN-1483, PLAN-1490]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary]
current_step: 6
total_steps: 6
---

# [PLAN-1520] AACE 原生工程、自举基线与中端候选复核

## 0. 变更摘要

**r3 已交付归档。** 把计量入口从 Rust 种子制备移到显式 AAC 编译用户工程和下一代，冻结 Spark 真实路径 D/Boot/B 基线与噪声下限，向 1491 交零条规则。本案不做优化。保留 900 s 基线和三次超时，单列 3600 s 独立三代制备与 `D-1520-01` 文本缺口。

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

### r2 · V-02 独立制备

沿用 [Design 85 §4](../design/85-aace-native-optimization.md#generations)，参考 [1525](archive/1525-ace-three-gen-preparation-recovery.md) 的 Gen3 制备窗口。在本案新根从 1515 已验种子重新制备。沿用 r1 诊断中单独优化两包的 runtime-dev 配置，保留旧摘要作对照。核实同源成员后用本次新归档的原始摘要准入，差异见 §9。仅显式 `--preparation` → gen-next `--experiment-preparation`、独立目录 `preparation-3600` 和对应收据同时成立时允许接力。首代父编译仍为 900 s，后代父编译 3600 s。原普通入口、Bridge、探针、WU、步数、工程与 RACE 默认不变。保持实验冷建，禁止使用 1525 或上轮后代。每代可同时制备 Compiler 和 Boot，均通过才继续下一代，外部保留各次 stdout。仅三代制备查验，不能当作 900 s 成功、A/A 样本或正式认证。两个实验分支的产物互不代签。

### r3 · V-04 绑核 A/A 窗口

按 2026-12-31 用户裁定（Spark 为 20 核 / 121 GiB 内存，含 10 颗 Cortex-X925 大核，忽略无关后台干扰并直接使用空闲性能核完成计量），为 `scripts/aace_aa.py` 与 `scripts/aace_aa_window.py` 增加显式 `--pinned-cores` 模式（`occupancy_mode: "pinned-cores"`），继续经 `taskset -c 15-18` 绑定 4 颗同构 Cortex-X925 `performance` 核。原默认 `strict` 模式（单进程 ≥0.8 核、外部合计 ≥2 核、竞争作业/租约即整对排除）保持不变且不得与 `pinned-cores` 交叉核验或混拼样本。`pinned-cores` 模式下仍强制 `$P/cycle.lock` 单实例锁、500 ms 全程 `Observer` 采样（如实记录外部进程/作业/CPU 峰值至 `external_observations`，不隐瞒不删除）、采样间隙 ≤2 s 与样本完整性检查，并以同版交错 A/A 实测噪声检验结果可信度。保留 r2 `aa01`（`strict` 下 D 10/10 与 3 对受扰 Boot）、r1 三次 900 s 超时及 r2 3600 s 独立制备证据；在新根 `aa02` 于单一冻结提交上跑完整 D（10 对）、Boot（1 对）与 B（6 对）并完成 `--seal` 核验。

### 规范增量

无公开合同变化。测试专用入口与普通父件双向隔离，不新增认证种类。若必须改变正式父件准入，另提修订。

## 6. 测试设计

T-01 和 T-02 的输入与功能核验见 §9。以下固定组并集及 T-04 正式计量待执行。参照 [SDK 制备](../guides/m8-aace-cli-and-sdk.md)与 [M8 恢复](../guides/m8-candidate-signoff-checklist.md)重建全套工具，显式传 `--aac --bridge --aav --aa2r --auto-parser-auto --runtime-dir` 的本案绝对路径。T-02 提供 baseline 套件和目录检查，T-03 补采样与统计，保留完整命令。

```bash
cargo build --offline --locked -p auto-lang-ace-host --example m8-aace-cli
cargo build --offline --locked -p ace-aac-gen1-conformance --bin gen-next
python3 -B scripts/test_aace_native_cycle.py
python3 -B scripts/test_aace_preparation_check.py
# B 和 B_SHA 见专树 docs/guides/aace-native-cycle.md §9。只读汇总。
python3 -B scripts/aace_native_cycle.py --suite baseline --root "$P" --control "$B" --control-sha256 "$B_SHA"
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
cargo t ace-aac-gen1 ace-aac-bridge ace-aac-frontend ace-facade
```

| 用例 | 输入与真实判据 | 关联 |
|---|---|---|
| V-01 | `m8-aace-cli --ace-impl=auto --sdk-root "$SDK" --cache-dir "$CACHE" build --project "$PROJ" --out "$ELF" --verify-run`。将 util.compute 的返回加一再撤销，独立执行 42→43→42。合法改签名及调用者保持 42，错签名、no_such_ident 核首诊与无新 ELF。新增集合调用用独立预期 42，核 profile 4/6 及实际 hosted 路由 | AC-01 |
| V-02 | `gen-next --experiment-parent "$RECEIPT" --target linux-arm64 --no-cache --compiler-entry "$PARENT" "$CHILD"`，另以新目录不加 --compiler-entry 跑 Boot 并对照 `expected_boot_reduction()`。冷建预置旧缓存仍实编；替换旧父件、过渡来源、Bridge、ABC 或新 ELF，必须定位拒绝。普通准入拒绝实验父、子、孙件；仅交 --no-cache 仍须拒。逐个追进程、工具、响应、LLD 和子代执行 | AC-01 |
| V-03 | 复跑 1490 的命中、无模板、借用结束、写入、投影与已知次数样本，关联真实负载；若表示已变，记录失配并重找真实调用。错 PID、缺符号、同型错值与插桩扰动不得产生有效排名 | AC-02 |
| V-04 | 核每臂 D 各类≥10 次、B 6 次独立重建、候选 M 预登记与完整 A/A。删慢行、重复轮次、置换 SDK、混入并发作业、伪造命中均触发失败或整对重放。复算 P90 和噪声 | AC-03 |

V-02 r2 功能核验已完成。用 `python3 -B scripts/aace_native_cycle.py --preparation --suite prepare --root "$G" --seed "$SEED" --runtime "$ARCHIVE" --runtime-sha256 "$HASH"`，依次 `--preparation --suite generation --root "$G" --kind compiler|boot --number 1|2|3`，后代另附前一代 Compiler 的外部 `--parent-sha256`。专树指南补重建与 `scripts/aace_preparation_check.py` 核验命令。交叉模式、缺参、普通准入、任意改秒数和错代须拒绝。核 42 与宽退出值，直接比较 Gen2/3 同类 ABC 和 ELF 字节，另核对象原字节对应的有序名称、摘要与对象总长，分别登记父编译、后端、链接、探针与总时长。

## 7. 验收标准

- AC-01 · work　V-01/02 两条通路的原始输入、生产者与消费者全部匹配，真实运行值及失败位置符合独立预期，待测段 RACE 与旧 project.rs 调用均为零。无误接纳、假冷建或错代发布。r2 分开报告后代可复建性和 900 s 基线结果。不得将独立制备计作基线通过。
- AC-02 · work　V-03 逐类列出命中、拒绝与未归因。交付零或一条规则的合法性、成本、反例与拒绝依据，证据缺失不计零。明确每个后端阶段的成本上界。
- AC-03 · work　V-04 完整分母、排除和重放可复算。交接重建命令与本轮噪声，不认领优化收益。
- AC-04 · review　独立在新目录重建两条代表路径，复核身份与统计反控、告警、遗漏及 Spec 影响。
- AC-05 · merge　冻结影响组并集与真实消费者复核，登记执行和排除、用时及批量回归到期责任，归档、清理对账。

## 8. 执行步骤

在 Spark 从已验 `master` 建 `$HOME/autostack/.wt/lang-1520/auto-lang`、`plan-1520-dev`。登记唯一材料根 `P="$HOME/autostack/plan-artifacts/plan-1520"` 的 owner、用途、路径和在途状态，核实际依赖与任务跟踪。同树实施与独立复审，主检出仅记进度。

- [✅] T-01 work · 接 1483、1490。核 §4 入口、实交结论与源闭包，冻结 V-01～04 表、预算和工具，AC-01～03。
- [✅] T-02 work · 接 T-01。在 gen-next 与驱动实现隔离父代、SDK 消费、两类工程和身份反控，按 r2 单独核三代制备与固定点，V-01/02，AC-01。
- [✅] T-03 work · 接 T-02。对照 AAC 降级与 Bridge 真实生产记录，补计数、反例及候选处置，V-03，AC-02。
- [✅] T-04 work · 接 T-03。跑 §6 并复核 V-04，形成 `docs/guides/aace-native-cycle.md`（拟新增），AC-01～03。
- [✅] T-05 review · 接 T-04。独立核验，写 `docs/reviews/plan-1520.md`，AC-04。
- [✅] T-06 merge · 接独立通过。执行 AC-05，合回、更新专项与报告、归档，核 `covered_commit` 和十倍数回归，按守卫清理。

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

### 2026-12-29 · T-02 进行中 · 实验冷建及用户工程对照

`stage: work` · r1 · 同一专树、基面及材料根。仅功能验真。T-02 未签收，不能据此给出优化收益。同期另有 `regress-1490` 全量制备和回归，未开统一验证或正式计量。未读取、修改 Windows 的候选、工具或 C/D 证据。

**V-02 第一段。** `scripts/aace_native_cycle.py --suite prepare --root "$P/t02/cold1" --seed "$P/t01/seed.elf"`。历史 Gen1 只按 1515 定版摘要准入。实验目录内的 gen-next、Bridge、集合库、种子执行件均独立复制。LLD 及其 rust-lld、工作树锁文件按摘要绑定。实验链使用 `experiment.json`，不写普通 compile、tools、generation 或认证 v3 清单。

- 专树执行 §6 gen-next 的 dev 构建，初建 5.76 s。按本仓日常 SHA2 单包优化重编，`cargo --config 'profile.dev.package.sha2.opt-level=2' build --offline --locked -p ace-aac-gen1-conformance --bin gen-next` 用时 33.62 s，`CARGO_PROFILE_DEV_DEBUG=0`。实验执行件 SHA-256 `191514a9555b834f5adc8d2868aa9623235a77cf19531740d140d252f9c7a903`。单目标 `cargo check --offline --locked -p ace-aac-gen1-conformance --bin gen-next` 46.83 s。均退出 0，保留依赖原有告警。
- 设 `Q="$P/t02/cold1"`，`ACE_AAC_COLLECTIONS_LIB="$Q/seed/collections.a"`。设置旧缓存和种子目录指向含无效 ABC 的 `$Q/stale`。栈、运行时和 LLD 沿用 T-01。在 Q 执行 `nice -n 19 strace -f -e trace=execve -s 300 -o cold1.trace ./gen-next --experiment-parent "$Q/seed/experiment.json" --target linux-arm64 --no-cache --compiler-entry "$Q/seed" "$Q/compiler-1"`。退出 0，318.53 s。实际种子编译 250923 ms，Bridge 63340 ms，链接 1656 ms，产生 7128066 B ABC，SHA-256 `1c73d6d13d0823398fd81e334019ee6fe0492cd4ed97f633db27962f362f830a`。新 ELF `11ce7b5c029020997d324a4272e3f5ff47df776b872767276802b3a8a254775e`，真实启动子编译器编译 42，独立解码验证后执行为 42。源码、语法、标准库指纹与 T-01 一致。进程链见种子、Bridge、两次 LLD 驱动及新镜像，无 Cargo、RACE 或旧 project.rs 入口。
- 对 seed、compiler-1 去掉实验参数仅保留普通 `--no-cache`，均在读普通准备清单时退出 1，0.002059 / 0.001191 s。向 compiler-1 错交 seed 收据，实验准入退出 1，0.002584 s。三次均无子目录。尚须核完整代际、Boot、置换与重建，不作为正式认证。

**V-01 历史工具对照。** 用已核 1510 v1 的工具与库，七项逐一复制、核 SHA，显式指定本案 `$P/prep/inputs`、重装并验证 `$P/prep/sdk`（0.50 / 0.09 s）。仅作对照。CLI 按上述 SHA2 选项在本树 dev 重编，19.88 s，摘要 `02a04a1b9c63de6228f6b63e328a43a000efe52e701cd0074db9ae8b3cd64e1a`。重放命令为 `python3 -B scripts/aace_native_cycle.py --suite control --root "$P/t02/control5" --sdk "$P/prep/sdk" --sdk-digest 2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`，每轮使用新根。

- 首轮 5.25 s 因 strace 拆行中断，按 PID 合并未完成的系统调用。第二轮 5.77 s 发现文本工程被拒，第三轮 5.58 s 发现 Bridge 准入拒绝的 CLI 退出码为 3。保留文本预期 42，单列能力差距并核 ABC 与请求实值。第四轮 6.04 s，补齐能力对照后第五轮 5.60 s。总计 11 轮输入，8 份可执行结果、2 个符合预期的编译拒绝、1 个不能计为通过的文本缺口。所有轮次显式 AACE，逐条核对进程、工具、ABC、CLI 回执，RACE / project.rs 计数均为 0。
- 实测秒数含子进程。clean、body、undo 为 0.505351、0.537797、0.480953，独立运行 42→43→42。signature 0.589281 得 42。arity 0.431408 在 resolve 报 source.argument 0 66..82，missing 0.331146 在 semantic 报 bind.unresolved 1 29..42，均无新 ABC 或 ELF。restore / reopen 0.607901 / 0.640029 均得 42。hosted 0.480704 得 42，实查 AQ01 的 profile 4、native_hosted_collections、mn.collections.cell/3、30000 ms 与非零奇数 nonce。arithmetic 0.342326 得 42。text 0.359319 产出 profile 3 的 ABC，声明 `ac.runtime.text.v1`，CLI 的请求能力列表为空，被 `bridge.capability` 拒绝，无 ELF。主线入口留待专项归因及 E 后重验。
- `python3 -B scripts/test_aace_native_cycle.py` 共 5 项，0.08 s，退出 0。first_error、generation、hosted、interleaved、isolation 分别 0.000083152、0.000090208、0.000066832、0.000056112、0.000107952 s。制备另计，发现未分计，材料留存待复核。

**发布前复核。** 追加独立静态检查发现，探针到写收据之间若输入改变，末次读取的值可能与已验值不同。已把编译时项目指纹、已审 ELF 和链接凭证 SHA-256、已执行的探针摘要带入最终比较。采用独立 `aace-native-generation/2` 收据，保留初验记录，不回填旧件。输出、SDK 与临时目录不得相等或嵌套。未修改产品路径或普通认证标准。

- 首次目标测试 `cargo test --offline --locked -p ace-aac-gen1-conformance --bin gen-next -- --test-threads=1` 用时 118.33 s 含编译，7/8，执行 0.13 s。加固后同命令 2.57 s 含编译，8/9，执行 0.14 s。两次各有原条件忽略 1，`compiler_image_must_emit_and_run_the_independent_probe` 要求普通认证准备目录，未以实验件代替。新用例 `receipt_requires_the_audited_inputs_and_executed_image` 单独运行含进程起停 0.003916670 s，正确记录可读，逐项改动 8 个字段均拒绝。增量 check 0.35 s。新增 Rust 文件 rustfmt 通过，原文件在未改的生成器和标准库段存量四处格式差异保留，修改行无空白错误。
- Python 单测加固后 6/6，0.08 s。first_error、generation、hosted、interleaved、isolation、outputs 分别 0.000093619、0.000081347、0.000067842、0.000058498、0.000106068、0.000105603 s。另以 P/t02/negative.py 在各自新根准备同版 seed，分别篡改种子、Bridge、集合库副本末字节，0.312177、0.499040、0.532921 s 均准确拒绝且无子目录。

**从源码准备 SDK 工具。** 只在 P/t02 设探针，不从 1526 或 M9 领取工具。首轮用 cold1 子编译器编生成器约 394 s 未结束，主动终止该探索（退出 143，不计成功）。改按 1515 的路径一，由上述已准入的起始种子单独制备工具。所有制备在待测段外。

- P/t02/seed-tools.py 使用 `materialize_auto_parser_auto_project` 和 `compile_auto_project`、`bridge_and_link_static_elf64`。以组内 auto-parser 十模块重建生成器并运行 `run_auto_parser_auto_emit_aac`，45.620435 s，新生成五模块与当前源码字节相同。AAV 使用 aav 七份源码加可达 std，driver 映为 main，22.638647 s，静态 ELF `05b066500ad52267734e5cff40c8930494c2eeac5235f5583ae2d763b6c1ee90`。
- AA2R 五模块加可达 std 的同路直编 15.137247 s，无 ABC，报 `ERROR resource.semantic 0 1..1257`。保留该失败。按 1515 的制备边界，另在 P/t02/native-prepare.py 取当前 `prepare_m7_aa2r.rs` 中的五模块、能力和原生装配段，到 ELF 审计与版本断言止。复用 T-01 的 dev Rust 依赖和 runtime-dev，未运行 AA2R 自译 release 固定点。14.50 s，得 `aa2r/1 pure-auto-full`、`0b2b75f29953b4af53d7411ad100c23aa0469dd9c0dd733e5b09c27ab3aa9728`。此处使用 Rust 宿主制备，不能据此声称 AA2R 可由新 AAC 自编译。

**最终复验。** 进度提交 `741b545aaa1522ed14bb79ab3ad29ae4bc0f091b` 在 `plan-1520-dev`，仅含两份脚本及 gen-next 的内部实验入口与子模块。常规产品与 Windows 验收维持原路径。专树 `git diff --check` 通过，已核 gen-next 修改段格式及未改段与基面相同。

- 重新编译工具 3.22 s，SHA-256 `54be44ab03eaac12a518cc038588d9d8b6d06ce9fddf2b413b02078dac940102`。按上述固定入口在 `Q=$P/t02/cold2` 全新制备并冷建，318.68 s，实际编译 251199 ms、Bridge 63240 ms、链接 1517 ms，42 探针通过。对两轮全部项目源码、清单、ABC、ELF、探针 ABC 做逐字节比较，差异为零。`python3 -B scripts/aace_native_cycle.py --suite inspect --root "$Q"` 0.23 s。第二轮不读取第一轮制备件。
- 单独用实验副本做过渡代反控。P/t02/transition-check.py 在原件封存后按原路径使用副本，分别改 main.at、s.abc、compiler.elf、compiler-smoke/s.abc、experiment-link.txt 末字节，再向实验入口申请 compiler-2。依次命中 source、abc_sha256、image_sha256、probe、link_sha256，0.353356、0.358489、0.365209、0.353940、0.330115 s，各退出 1，未创建子目录。总时 2.01 s，还原后 85 个文件全部同摘要。未用这些负控替代成功建立下一代。
- 本树 `m8_sdk_package.py --build-sdk` 在 `W=$P/t02` 下用 `--out "$W/sdk2" --aac "$Q/compiler-1/compiler.elf" --bridge "$Q/seed/bridge" --aav "$W/seed-tools/aav/aav" --aa2r "$W/native-aa2r/aa2r" --auto-parser-auto "$W/seed-tools/auto-parser-auto.elf/auto-parser-auto.elf" --runtime-dir "$PWD/target/runtime-dev"`。组装和 `--validate-sdk` 分别 0.55、0.12 s，摘要 `409d7720dc7a5d9c3f3af848db49648dc18fb95022b440137e18c6c86b5de5b1`。5 工具、5 前端模块、58 标准库文件、2 个库，隔离检查 73 文件、0 链接。SDK 内 AA2R version 正确，159 次分配 / 159 次释放。以上只作实验，未发布。
- 按 V-01 对照命令改用 `--sdk "$W/sdk2"` 和本轮摘要。整组首轮 `consumer2` 14.66 s，行为正确但新包装超过 10 s。改用 strace 的 `--seccomp-bpf` 只跟踪指定调用，`consumer3` 7.64 s 首败，原因是线程退出中出现未分类的 `???(`。仅对 execve 和 write 按 PID 合并，保留这两种操作的完整性检查。将独立的单模块工程和顺序编辑的双模块工程分开目录并行，编辑、撤销、拒绝、恢复、重开仍是同一顺序和缓存。没有删除断言。
- 终轮 `--root "$W/consumer4"` 8.97 s。11 项依前表顺序分别 1.184271、1.209278、1.198809、1.276563、0.861044、0.508819、1.202071、1.184194、0.780462、0.441541、0.512479 s。逐项核除命令路径和时间外的全记录与首轮一致，包括原生结果与文本拒绝。另用本版 AAV 对 8 份成功 ABC 按摘要定位后执行，0.076236 s，结果与各自独立预期一致，步骤依次为 52、54、52、54、52、52、9、4，存活分配均 0。最终版重放 1510 对照 2.16 s。最后一次 Python 单测 6/6，0.06 s，依上表次序为 0.000169827、0.000078946、0.000067457、0.000058209、0.000102546、0.000104786 s。显式制备和集成未加入日常用例。

**Boot 冷建。** 进度提交 `741b545aaa` 在同一 `Q=$P/t02/cold2` 的新目录执行 `nice -n 19 strace -f -e trace=execve -s 300 -o "$Q/boot.trace" python3 -B scripts/aace_native_cycle.py --suite generation --kind boot --number 1 --root "$Q"`，沿用无效旧缓存与种子目录负控。退出 0，275.50 s，编译 270354 ms、Bridge 1709 ms、链接 378 ms。来自准入种子的第一代 Boot 实际宽退出 `1123076701`，与独立 oracle 相同。92 个输入及清单同 T-01 逐字节一致，ABC 388928 B，SHA-256 `07013a775c364f536e0fdde88a20a4c13cac2a11dc68b8f9c4a59031bf6287d6`，ELF `a8298fc79ba829e75febb04dd0f8dcf40096be2b8666e64dc37c37dd172b047f`。进程记录包含真实种子、Bridge、LLD 和已链接镜像。普通入口仅加 `--no-cache` 分别尝试用该版 compiler-1 与 boot-1 作父件，0.001628093、0.002908327 s，均准备失败。实验入口错交 boot-1 作编译器父件，0.002044832 s，也在建子目录前拒绝。

**后续。** 已验的 Compiler 和 Boot 分别由同一历史种子冷建。仍需由实验 Compiler 接力建立后代，核代际重放、完整工具制备配方、坏件恢复及完整 V-01/02。T-03 热点、T-04 独占 A/A 及后续固定组、复审和归档均未完成。T-02 保持执行中。

### 2026-12-29 · 批次核验与 1520 整十回归登记

- 1490 到期批次已补跑，收据见 `b8cc0da515`，覆盖 `d8acc9065748f264f2e5c94513337a155bdeb5b7`。1694 项实际执行，35 个调用中 31 通过、3 首败、1 不适用。短路径重放解决其中的 socket 路径问题，余两项为已知红。主检出 `time_shims.rs` 已恢复，SHA-256 `e2296f0b75ba8aa3f7619a760de2620842728597727dcd47dc12445094fda2c8`，原 stash 保留。
- **1520 交付触发的 `cargo t all` 待跑（NOT_RUN）。** 核验时尚未合入。用户明确保留本地修改，无再次 stash 授权。交付时按提交窗口核到期，由 Spark 主检出批量回归负责人在工作区满足条件后补跑。不得用本案定向组抵扣，亦不推进 `covered_commit`。本条只登记批次，不改变计划步骤、验收结论或 1526 的验证边界。

### 2026-12-29 · T-02 实验父代、SDK 复建及坏件恢复

`stage: work`，r1，`executing`。用户同意继续集中推进本案。原会话接管同一专树中的在途改动、`probeNext` 和 `cold` 两个诊断，另一会话转为只读核验。承接点 `741b545aaa`，仍用 T-01 的专树、两个同组只读依赖和材料根。M9 四案保留独立分支，等 M8.5-E 后复验。未改 1526、产品默认、Windows 包与收据，未推送。非独占诊断与制备交错进行，本节时间均不可计入 A/A。

**专树变更。** `5dfcdbc275` 在 Rust 父件准入、发布和 Python 消费核对整套源码、生成式前端、探针、Bridge 对象、运行库与链接输入。独立保留已验收据摘要，发布或断言失败不写下一轮父件 pin。`4d57898f29` 提供可复建的 SDK 配方。`4715abb0ac` 增加热点探针和 `docs/guides/aace-native-cycle.md` 的准备步骤。`ff25511216` 核对工程各子进程区间。原样保留普通认证和默认 900 s 的实验运行限制。新增代码均为专用工具或测试，未改 AAC、CLI、Bridge、运行库或普通 SDK 实现。

**V-02 同源首代。** 按指南 §1～2 从 T-01 的种子独立执行。取 `G=$P/verified`，本轮 gen-next 不加单包优化，dev 增量核验 0.187 s，SHA-256 `596b3abec3b37adf4ecd581743d337b31749de2b6335fe9ddb7f7e30bd12688c`，种子准备 0.348 s。两条 generation 命令在单独空目录串行执行，均返回 0。

| 被测项目 | 编译 / Bridge / 链接 / 探针 ms | 对象包 / ABC / ELF B | 总墙秒 | 实际值 |
|---|---|---|---:|---:|
| compiler-1 | 252864 / 65975 / 2566 / 551 | 22142760 / 7128066 / 13906768 | 332.986 | 42 |
| boot-1 | 270027 / 1728 / 431 / 751 | 545808 / 388928 / 1190480 | 283.021 | 1123076701 |

两套输入各 76 / 92 个模块，独立按 T-01 清单逐文件计算，聚合 SHA-256 为 `36cadadde7432210c7c918db2dde4cb865063db8e1a395b538faa187540628d5` / `ad3328da86530fdb988268d61e2859008fe9bbdcceaf15db42d13da2601d1a18`。ABC、ELF 与上一轮 cold2 分别字节相同。实际种子、Bridge worker、LLD 版本探测与链接、子代均已启动。长参数的 strace 输出有截断，逐对象采用 Rust 侧 Bridge 返回与 LLD 完整输入收据核对。两份独立收据 SHA-256 为 `9d298ce2b27b6755488cf1db60e91291413fcea6e9e7fa41a87f73df431d5390` 和 `c24df1eeb06e67eb425b986bc0c74fadd19980a7bff0ee357716cc3d7ea1b3f1`。阶段区间包含子工作，不另加进墙钟。

- `--suite inspect` 0.277 s。用 P/control-checks/parent.py 从原始 stdout 重新检查发布读回和新旧实件。普通 gen-next 带 / 不带 --no-cache 均拒绝 seed、compiler-1、boot-1。向实验入口错交全零父 pin、缺 pin、指定 910 s，分别报 independent parent、missing ACE_EXPERIMENT_PARENT_SHA256 和 default budget，退出 1、1、2，均无子目录。两轮含读回和反例 5.401 / 5.532 s，最慢的单例为 5.106690 s。
- 前一驱动 `54be44ab…` 在 P/t02/cold2/ 用首代作父件执行 `./gen-next --experiment-parent "$PWD/compiler-1/experiment.json" --target linux-arm64 --no-cache --compiler-entry "$PWD/compiler-1" "$PWD/compiler-2"`。两代 76 文件逐字节相同，共 3,787,975 B。父编译 900.025372377 s 超时，整命令 901.318 s，退出 1，进程被收回。只有 s-project，无 ABC、Bridge、链接、后代收据。PID 3820475 的 rchar 由 198690 增至 450426，差值恰等于第四个输入 aace_gen_kinds.at 的 251736 B，直到超时无写入。此为冷建失败，不能签收 AC-01。

**V-01 新配方。** dev CLI、Bridge、runtime-dev 用 T-01 与上轮 CLI 配置。专树 `cargo --config 'profile.dev.package.sha2.opt-level=2' build --offline --locked -p ace-aac-gen1-conformance --example aace-prepare-aa2r` 3.49 s。驱动 SHA-256 `83791ab5c97f60f733f18a9e4d211e74d2803051eaf2879371f4ecbfe719e4a4`。按指南 §3，`W=$P/sdk-rebuild`、`TMPDIR=$W/tmp`，执行 `python3 -B scripts/aace_cycle_sdk.py --generation "$G/compiler-1" --root "$W/one"` 82.17 s，AA2R / AAV / 生成器及前端 / 打包校验 12.224309 / 22.738122 / 46.088758 / 0.791550 s，另含输入核验。AA2R 使用本树 Direct AC 宿主，不再从日志抽取编译命令，保留上轮 AAC 直编的失败。AAV 实跑探针 42，2 步，存活分配 0。SDK 摘要 `409d7720dc7a5d9c3f3af848db49648dc18fb95022b440137e18c6c86b5de5b1`，全部 73 文件与前版同内容，0 链接。复交已有输出根及其 SDK 两次均在覆盖前拒绝，0.153970 / 0.150029 s，含复查总计 0.81 s。

- 新 SDK `--suite control` 首轮 8.801 s，`--suite recovery` 3.088 s。对照旧 SDK 实验副本另跑恢复 3.425 s。独立私有副本先执行得 42，再破坏旧 ABC 和 SDK 内 AAC 末字节，同一命令返回 2、`aace.sdk/digest-mismatch`，未启动工具、未改原 ELF 和缓存。修复副本后同缓存路径重开，实际重新编译得到同一 ABC、ELF 和 42，损坏的旧 ABC 保持原状。
- 加时间戳后执行 `D=$P/control-checks`，按指南 §3 在 D/intervals 与 D/intervals-repair 分别重放。最终 control 8.927 s，恢复 3.212 s，控制记录 SHA-256 `51ad246fafab42c38228c4e45643c28f86508947104e6c5aed8b994fff1d0441`。输入、输出摘要、Bridge 双向帧、对象字节数、工具、错误及独立断言与原轮逐项相同。8 次成功、2 次准确拒绝、1 次 D-1520-01 文本能力缺口。按 CASES 次序各 1.175074277、1.195347612、1.183927647、1.284280041、0.862322241、0.512700186、1.182483152、1.180581834、0.765013276、0.456038462、0.487786688 s。CLI 内实测 RACE / project.rs 调用均为 0。
- `body` 从 CLI exec 到退出 1172546 µs。AAC 952658、Bridge 9879、链接 6930、验证运行 180、其余 202899 µs。hosted 同顺序为 742603 / 500513 / 16532 / 14047 / 4952 / 206559 µs。后端内部单阶段的宽松上界为所在 Bridge 区间，不据此认领纯发射耗时。所有区间显式验 PID、起止和串行性，rust-lld 原地替换只算一次，拒绝未到阶段不填零。

**定向验证。** 专树 `cargo check --offline --locked` 针对 gen-next、aace-prepare-aa2r、aace-mir-census，0.412 / 10.133 / 0.292 s。两个示例使用上述 sha2 单包选项。gen-next 按上轮 test 命令列 11、执行通过 10、需普通准入件的原条件忽略 1，制备 3.04 s、执行 3.51 s、合计 6.588 s。新增 link_receipt、parent_check、receipt 三项单独含进程启动 0.002034 / 3.381872 / 0.001968 s。新 Rust 文件 rustfmt 检查通过，gen-next 的格式差异与基面相同。保留已有依赖告警，本次入口无新告警。未单计发现与清理，仍在途。
- `python3 -B scripts/test_aace_native_cycle.py` 原 11 项 0.104 s，补发布前拒绝 12 项 0.111 s，最终 13/13，无跳过，执行 0.025 s、总 0.121 s。按 unittest 顺序每项 0.000118736 / 0.011310863 / 0.010766652 / 0.000047808 / 0.000082992 / 0.000704980 / 0.000082497 / 0.000512147 / 0.000105216 / 0.000450115 / 0.000129985 / 0.000086768 / 0.000074736 s。
- `python3 -B scripts/test_aace_cycle_sdk.py` 3/3，0.055076041 / 0.001749504 / 0.000181392 s，执行 0.057 s、总 0.14 s。无跳过。

### 2026-12-29 · V-03 先行诊断与过渡代核查

以下仅复用已验首代，T-02 仍在执行，不提前签收 T-03。按专树指南 §5，`T=$P/t03/handoff/suite`，分别预制备及执行。控制输入为 P/control-checks/one/control.json，固定 SHA-256 `f31fd56d1d748aecfc7cdda0457fd5ca7cf89021ad6d14f31206879c142a6f6b`。示例用 dev + sha2 单包选项，构建 2.612 s、补诊断 2.541 s、最终 LinuxPlatformIo 版 2.516 s。census 在首代尚未发布时 0.256 s 准确拒绝，发布后首次通过 2.479 s，最终 reader SHA 前缀 `6502532ced3e`。

- `micro-build / micro / census / f14 / no-template / clean / hosted / platform` 八段依次 1.728 / 0.766 / 2.237 / 4.704 / 2.470 / 6.998 / 4.748 / 4.783 s。原 1490 七微例各执行两次 ac_rt_text_scalars。空、ASCII、中文、非 BMP 返回 0/63/46/24，各有一处结构命中。借用结束、写入、投影返回 22/21/22，各无命中。
- 6 份 census.json 同摘要前缀 `c897cb1ef32f`。3,825 个 MIR 函数逐个核对实际链接对象摘要、ELF 符号和地址。84,088 槽、56,429 临时、75,890 块、190,264 条指令，MIR 堆估算 26,623,545 B，函数机器码 12,108,716 B。8 函数源码名未解，未猜测。206 函数中 656 处 StrLen 与 656 个实际间接调用一致。同块同视图重复 0，相邻重复 0。F14 的 use_matches_suffix 在类型工作表上的 17 次入口对应七处 17/17/17/17/17/9/9 次调用，合计 103。无模板为 0/0。后补逐点顺序检查及同总数交换负控，F14 / 无模板重放 4.803 / 2.517 s。两者均仅走类型路径。该同视图规则可消除次数上界 0，当前未向 1491 推荐变换。其他潜在开销不能由此判为零。
- clean / hosted 均实际走 lower 与 verify，可达性两个观察点均为 0。1068 T-17 三定义的正控经裁剪实际剩 2，reachable_definitions 和 reachable_def_slot 分别 1、2 次，4 个 platform.mem 导入。首次用 CapturePlatformIo 遇 Linux 占位返回 I32(1)，3.455 s 失败。改为 LinuxPlatformIo 实测无权拒绝，给权后返回 42。对另一个编译成功的 body ABC 强制期待 42，0.002 s 准确拒绝 I32(43)。
- 首次比较 clean 发现因样本输出路径长一字符产生 145512 与 145508 的分配差，已改用各观察臂相同路径，分开保存输出，未放宽断言。最终 clean / hosted 每臂分配与释放均各 145536 / 97735，峰 341061 / 232167 B，live 与 invalid 为零。无探针、计数、首现场、采样依次 0.957184 / 1.001814 / 1.029534 / 1.620749 s 和 0.529757 / 0.563748 / 0.576555 / 0.760607 s。每臂独立 AV 校验及与 CLI 产物比较，结果均为 42，报告、ABC 和分配同源一致。
- 按中断 PC 互斥计数，clean 共 648（Auto 12、运行库 518、支持函数 118、未知 0），hosted 共 321（4、267、50、0）。24 帧截断分别 76 / 41，最近 Auto 未解均 0。memcpy 自身 115 / 48，含子调用 401 / 207，两个口径不相加。首个 main.main 帧 26 格共 416 B，ac_rt_own_clone 与 from_lit 首次成功各 13 B。求长采样未命中，首现场仍确认两路真实调用。未知边际耗时保留待验。
- `python3 -B scripts/test_aace_cycle_hotspots.py` 加严后 7/7，0.001 s 执行，合计 0.118 s。按 unittest 顺序 0.000114801 / 0.000052752 / 0.000071329 / 0.000083824 / 0.000031952 / 0.000063361 / 0.000217969 s。无计划外跳过。

**后代诊断。** 另在 P/dev-runtime 下登记可删除的独立 target，保持 runtime-dev、panic=abort 和 debug-assertions=on。按 `cargo --config 'profile.runtime-dev.package.ace-collections-runtime.opt-level=3' --config 'profile.runtime-dev.package.ace-text-runtime.opt-level=3' build -vv --offline --locked --profile runtime-dev -p ace-collections-runtime -p ace-text-runtime` 制备 2.005 s。只把该目录的 Collections 静态库交独立实验根，用 `--runtime "$P/dev-runtime/target/runtime-dev/libace_collections_runtime.a" --runtime-sha256 364bdc93e542aad7a4f33e8613bd1763d4e34fbfdd6fcadec439dc9c2e22555c`。未改默认库。新根 prepare 0.375 s，在 CPU 15～19 以 nice 19 跑带 execve 追踪的诊断，首代 347.841 s，编译 269696 ms、Bridge 总区间 63600 ms、链接 2283 ms、探针区间 347 ms，42 通过。与主对照 ABC 字节相同，ELF SHA-256 `e5fffc5d4373a1b56bb541d0a2c618a1b029d09375509e6ab951c327fa410c14`，未交给基线 SDK。

- 另用 P/source-probe/observe.py fourth dev 4 在以上首代上重放全量源码装载起始区间。仅由 GDB 启动专用进程，在第 4 次进入 main.load_source 时开始，复用 1490 的采样与符号定位，640 个样本后结束专用进程。用时 20.825 s，未产代际结果。rchar 增量 251736 B。互斥叶 PC 中 mn_coll_frame_leave / mn_coll_share / mn_coll_frame_open 占 145 / 95 / 79，未知 0。最近 Auto 调用者另计，aace_frontend_rt.paged_get 为 210。此处只定位第 4 次装载的局部工作，不能换算全程占比或优化收益。
- `81911fe093` 修正交接时的两处核对范围。启动后代还要显式提交前次发布时在代际目录外保存的 receipt_sha256，预检成功后再次核对冻结完成的运行库。此前已启动的两次后代诊断均不能代替新入口全链验证。对 G 的上次 stdout 和原件进行正向核对。缺失、错误父摘要和错误运行库分别在 0.163511 / 0.157042 / 0.116146 s 内被拒，无新子件。有效运行库 0.339451 s 在新根完成 prepare，含 5 组 Bash 语法、2 个文档链接核对的命令总 0.872 s。最终 `python3 -B scripts/test_aace_native_cycle.py` 15/15，0.027 s 执行、合计 0.124 s。逐项 0.000118144 / 0.000875668 / 0.011807445 / 0.010521759 / 0.000889316 / 0.000053008 / 0.000068480 / 0.000724804 / 0.000086384 / 0.000462818 / 0.000104753 / 0.000500274 / 0.000130448 / 0.000087025 / 0.000076448 s。

### 2026-12-29 · 阶段验证对账

- 专树 `plan-1520-dev@81911fe0930a07abd206c1ec9f76fa3b4b27ce0d` 再跑 §6 的模块依赖及 M8 隔离命令，summary 与 graph 输出在 P/control-checks。3.118 s 退出 0。仓内边 40/40，调用 37，宿主 67、AAV 7、AA2R 5、生成前端 41，违规和缺项均 0。专树 `git diff --check 741b545aaa..HEAD` 通过。
- 另用 P/control-checks/no-trace.py 直接调用 SDK CLI，无 strace，输入与 intervals 同源，独立执行新 ELF。逐项核对判据、报告、ABC、ELF 及诊断。11 项逐个正确，串行包装总 10.350 s 超过 10 s，未作达标。按原 control 的并行方式用 parallel-no-trace.py 完整重放，单模块项目和双模块编辑链各自独立，同链顺序和断言不变。整命令 8.654 s，按 CASES 原顺序计 1.156481600 / 1.167882932 / 1.141585756 / 1.255120266 / 0.859236491 / 0.502513889 / 1.149758694 / 1.141143808 / 0.741276647 / 0.433252156 / 0.466680391 s。所有结果与追踪版相同，文本仍然只确认缺口。以上整组与单项为正确性对照，无正式计时结论。
- 工具制备、冷建、SDK 打包和局部取样均在日常测试外。主检出仅作计划簿记，保留 time_shims.rs 原修改和原有 stash。未执行固定组并集、正式 A/A、压力或批量回归。未复审、合并、推送或清理在途材料。

**隔离运行库的 Compiler-2 结果。** 在 dev-runtime/generations 以上述 Compiler-1 接力，`--number 2 --kind compiler`，不读缓存，原 900 s 上限。11:00:34 起，父编译 900.102276609 s 超时，整命令 906.254 s，退出 1。两代 76 份源码逐字节相同，父进程回收子进程，无编译报告、ABC、后端调用、子件或新 pin。PID 3859648 曾读到 rchar=3911677，11:15:11 的 `/proc/3859648/schedstat` 第三项 39754593，实测存在大量切换。进程追踪及非独占环境有扰动，不能据绝对时间估算运行库收益。此尝试保留为第二个失败样本。当前脚本版本和这次运行开始时不同，回溯行号不作证据，终态取 gen-next 子进程原始退出、系统追踪和实件。

**重放入口。** `21309ad4a2` 将无追踪正确性对照纳入 `--suite replay`。使用指南 §3 完整 11 项和原工具摘要，control 位于 P/control-checks/bound/control.json，SHA-256 `776b6a20de6d5ae9050e84cce554bca77d4d981d671561ae050bf633ba469500`。要求传入独立控制摘要，检查顺序与工具输入、准确拒绝、无旧件、ABC / ELF 和独立值。control / replay / recovery 三轮分别 8.896 / 8.733 / 3.084 s，保持原输出和原缺口。逐项不列为 A/A。
- control 按原序各 1.171321065 / 1.191350558 / 1.177023760 / 1.278736831 / 0.860368494 / 0.512531433 / 1.175750894 / 1.177300479 / 0.752112388 / 0.458697974 / 0.483658366 s。
- replay 按原序各 1.146172264 / 1.165785068 / 1.150210765 / 1.252755287 / 0.856925615 / 0.504995365 / 1.152304661 / 1.154226294 / 0.734761764 / 0.432652944 / 0.478121472 s。
- 驱动离线测试 17/17 通过，执行 0.027 s，总计 0.119 s。逐项 0.000151408 / 0.000978147 / 0.011663792 / 0.010538205 / 0.000863043 / 0.000054880 / 0.000070928 / 0.000704690 / 0.000092368 / 0.000450705 / 0.000102769 / 0.000518273 / 0.000130032 / 0.000087281 / 0.000074688 / 0.000169824 / 0.000149697 s。

### 2026-12-29 · V-01 的 Bridge 复核与文本工程定位

**集合请求。** 专树 `12932e5776` 新增 `scripts/aace_bridge_witness.py`。按专树重建指南 §6，以 intervals 与 bound 的独立控制摘要分别重放原始 AQ01。原 worker 3911346 / 3930757，GDB 自启子进程 3941206 / 3941778。调试、普通两路均与各自原 AR01 逐字节相同。两份控制来源不同，SDK、ABC、21 个符号的调用次数和四个对象相同。入口、支持、退出垫片、包装对象各 1880 / 1336 / 1288 / 1368 B。P/bridge-witness/check5 和 check6 的 witness.json 摘要前缀分别为 `f6c6b7a2fe51` 和 `76c03a92d1d1`，命令各 0.751 / 0.750 s。

- 两轮各 78 个停点、39 次调用、3 个 builder 组合区间。布局准入在 admit 和 emit 里各一次。三个 compile 都进入 optimize。各区间从子进程 schedstat 读取 CPU 时间，减去直接子区间后合计 14.699632 / 8.571152 ms，与 execute 相等。普通 worker 墙时 8.589635 / 8.721139 ms，调试器全程 265.192606 / 264.430894 ms。断点开销显著，`timing_eligible=false`。仅对这一集合请求核实调用路径，不能换算未插桩性能或自举成本。
- 对真实收据移除返回、交叉区间、换 PID、改变响应对象、改变对象后只更新帧校验，五次分别在 0.000019744 / 0.000021168 / 0.000009600 / 0.000001040 / 0.006182237 s 拒绝。错误外部控制摘要在 0.096 s 拒绝，无输出目录。

**D-1520-01 仍开放。** 专树 `e8aa0b1cc01ca91ba6bcc52d3c491e249baf7525`。以 bound 的同源文本工程、SDK 和 CLI 执行 `--ace-impl=auto --sdk-root "$SDK" --cache-dir "$CACHE" run --project "$PROJ"`，再执行同工程 `build --project "$PROJ" --out "$OUT" --verify-run`。P/text-gap/cli 下独立缓存。run 0.503 s 返回 i32:42，5 步，live=0。build 0.489 s，退出 3，`bridge.capability`，无 ELF。两份 271 B ABC 逐字节相同，SHA-256 `ed7981ec2ce54008b9f5830267c57f470b12f04354ff0640518d1d77306d07f1`，均无 RACE 或 project.rs 调用。

- P/text-gap/isolate.py 首轮用相对 Cargo.lock 被路径检查拒绝，0.110 s。改用专树绝对路径，整轮 0.265 s。直接 AAV 执行同 ABC 得 42，0.007634702 s。原样重放拒绝 0.001993859 s。仅按这个样本显式请求纯文本能力 `ac.runtime.text.v1`，0.007919006 s 得 text 的 5 个对象共 7904 B。照原 CLI 顺序链接缺少 `ac_rt_text_scalars`，0.021295782 s 退出 1。只加同 SDK 已登记的 `libac_text_runtime.a`，0.012250838 s 链接成功，独立执行 0.001379954 s 得 42。这个对照没有改写原 CLI 的结果或能力策略。
- 按指南 §7 的 `--text-gap` 固化以上两个反控。首轮 0.381 s，终轮 0.390 s，诊断收据字节一致。静态 ARM64 ELF 671648 B，SHA-256 `c45edca1e23d6d316080bb5f9f8fcaa9d00b3bdd902df85b88641f75f1994377`，与独立试验相同。终版集合对照另跑 0.739 s，仍为 39 次调用、42 个区间、4 个原对象。原 SDK 文本构建仍不得计作成功。
- `python3 -B scripts/test_aace_bridge_witness.py` 初版 6/6，0.097 s。终版 7/7，0.015 s 执行、整命令 0.114 s，逐项为 0.000267920 / 0.000175457 / 0.000089216 / 0.000113920 / 0.001449443 / 0.012633573 / 0.000149920 s。附加能力、已声明请求、其他 profile 与截断数据均拒绝。7 段 Bash 语法和 3 个相对链接通过，`git diff --check 741b545aaa..HEAD` 通过。
- `python3 -B scripts/fixed-tests.py ace-aac-gen1 ace-aac-bridge ace-aac-frontend ace-facade --select-only` 0.073 s 仅选中 4 组，results 为空、gate_passed=false，未运行固定组。以上验证未单计发现和清理。证据、可删除缓存仍由本案持有。

### 2026-12-29 · 无追踪 Boot-2 终态及待决条件

`stage: work` · PLAN-1520 r1 · `outcome: needs_replan`（V-02 后代制备条件）· `status: archived`。仍在 T-02 / AC-01，当前完成 1/6。专树 `plan-1520-dev@e8aa0b1cc01ca91ba6bcc52d3c491e249baf7525`，基面及两个只读依赖同启动记录。等待确认期间未改预算，未签发后代或正式基线收据。

- 用独立运行库那一轮的 Compiler-1，在 `81911fe093` 启动 `nice -n 19 taskset -c 15-19 python3 -B scripts/aace_native_cycle.py --suite generation --number 2 --kind boot --root "$P/dev-runtime/generations" --parent-sha256 69d94e31b7734b9c226f762ebae527f112b27180d57a03c0bb31b68001a3fd8b`。不带 strace，与 Compiler-2 使用相同父件。外部摘要与首代发布 stdout、experiment.json 一致。Gen-next 使用 linux-arm64、--no-cache，运行预算与步数不变。
- 11:16:06～11:31:12。gen-next 报 `gen-next.compile: compiler exited Timeout { after: 900.15173533s }`，整命令 906.189 s，退出 1。与 P/verified/boot-1 的 92 份项目源码共 3842322 B 逐字节一致。PID 3926252 结束前最后观察 rchar=4003372、wchar=0，结束后无残留进程。仅有 s-project，无编译报告、ABC、ELF、新收据或 pin。无追踪不据此宣称观察到后端调用次数。期间另有仅针对 SDK 重放的脚本提交，终态据子进程原始错误、退出码和目录核实，不以 Python 回溯行号判定。
- 两次 Compiler-2 与此次 Boot-2 均在原上限超时。样本的工具和追踪条件不全相同，不能相互换算，不能用一次失败否定固定点，也不能以历史固定点替代本案验收。对照 [1525 §9](archive/1525-ace-three-gen-preparation-recovery.md)，其 Gen3 两轮 Compiler / Boot 依次 1460.87 / 1515.70 s 和 1441.14 / 1495.85 s，制备窗口为 3600 s，见 `tests/aac-gen1/examples/prepare_m7_c1_three_gen.rs`。此处仅说明原 900 s 可能截断制备，未证明 1520 能在 3600 s 完成。
- 尚未运行完整代际和 baseline 套件。T-03 的独立诊断不替代其整项验收。T-04 两组正式 A/A、D/B/M、影响组并集、T-05 独立复审、T-06 交付与批量回归均待办。保留在途专树及登记材料，不合并或推送。1526 和 Windows 验证独立，M9 四案维持各自分支，M8.5-E 签收后才复验。

### 2026-12-29 · r2 后代制备获批

`stage: new` · PLAN-1520 r2 · `outcome: pass` · `next: work`。用户明确同意 `10eaee131f` §9～10 所提独立制备方案。取消上一节等待确认的状态。保留 r1 的三次失败原文、T-01 及独立 SDK/热点证据，既有生成件不得充当 r2 重建。仅在原 Spark 专树 `plan-1520-dev@e8aa0b1cc0` 继续。M8.5 验证不变，M9 四案保留原分支。

### 2026-12-29 · r2 制备入口及验证

`stage: work` · PLAN-1520 r2 · `361e091a9b` §5～8 · T-02 / V-02 / AC-01。专树和兄弟依赖同启动记录。P/r2 在本案在途 scope 内，r2/owner 另记可删除的专属 target。冻结 r1 失败材料，P/probeNext.log、dev-runtime/compile-2.log、dev-runtime/boot-2.log 的 SHA-256 前缀为 `8984b6567042`、`cd72797f4d9c`、`9c4aa08b3574`。保留 900.025372377 / 900.102276609 / 900.15173533 s 三项，均未生成 ABC。

- `6923fc7eb2` 新增独立制备开关，仅在 Linux ARM64、显式目标、--no-cache、已验实验父件和专用目录同时满足时接力。种子和代际收据分别为 aace-preparation-seed/1 和 aace-preparation-generation/1。预算按真实深度重算。仅第二、三代 compile_project 父编译采用 3600 s。首代 900 s，Bridge 请求和运行探针沿用原预算。每代和汇总均注明 timing_eligible=false。
- 按前轮两库的 runtime-dev 选项加 `--target-dir "$P/r2/target"` 重新构建 2.041 s。核实际 opt-level=3、panic=abort、debug-assertions=on。新库 SHA-256 `c7450289f026fa08619487381ef6feb18c42105675745a578b4046b8e25a49f0`，与上次二进制比较首次退出 1。P/r2/archive-compare/compare.py 0.380137 s，453/453 普通成员载荷和符号表逐字节相同，四条 rustc 命令仅 target 路径不同。236 个差异字节全在长文件名表，旧库的 20 个 1tmerex、16 个 00bbwwj 后缀分别换成 00wp0gm、0805v12 后整库字节一致，0.036497 s。仅在内存做对照，未改档，准入钉住新库原始摘要。
- 同 r1 的 sha2 单包选项 `cargo --config 'profile.dev.package.sha2.opt-level=2' build --offline --locked -p ace-aac-gen1-conformance --bin gen-next` 4.261 s，SHA-256 `ff7bed482db187173becc61cb4ad7b1ab4946a8abc0ccf508a8155911eeaea91`。单目标 cargo check 0.713 s。单目标 cargo test --offline --locked，--test-threads=1，12 项，11 通过，仍忽略 1 项需普通认证件，制备 5.50 s、执行 3.52 s、总 9.067 s。新增预算分流用例单测含进程 0.014 s。原依赖告警仍在，无新增目标告警。模块 rustfmt 与 git diff --check 通过。
- `1f985200d2` 加强新根检查，缺子目录但残留 pin 或阶段 JSON 也提前拒绝。此前首代已在全空根启动。终版 `python3 -B scripts/test_aace_native_cycle.py` 20/20，执行 0.017 s，总 0.098 s，新增隔离、预算和残件用例分别 0.000236177 / 0.000078960 / 0.000200849 s。`python3 -B scripts/test_aace_preparation_check.py` 4/4，执行 0.021 s，总 0.116 s，四例按序 0.011375186 / 0.000259713 / 0.002796377 / 0.006071170 s。这些为离线模型检查，不代表真实代际验收。既有两实验根均在读回入口被拒。另核既有 3 份链接清单，3828 / 163 / 3828 个输入，0.699 s。
- P/r2/run1 下的独立制备和 P/r2/baseline 下普通实验的 prepare 分别 0.361 / 0.359 s。制备 seed.stdout 与种子收据逐字节相同，SHA-256 `52372112aa3e071a7c156469c42872d838377923210a766ec947be899d2e1ec7`。P/r2/preflight.py 0.120 s，20 次负控全部拒绝且无子目录，最长 0.005734255 s。包括两向模式错配、重复标记、生成器或摘要工具混用、仅传位置预算 3600 或 910、未禁缓存及有无 --no-cache 的普通准入。未计独立发现和清理。

**r2 首代真件。** 16:19:39 同时启动。按重建指南独立根 P/r2/run1，`bash "$P/r2/pair.sh" 1`，脚本 SHA-256 `98d1eeea2742a5f6578c3c1966859c9735d11f1d87ce612230d4aa8a538901e8`。nice 15，Compiler 用 CPU 15～19，Boot 用 5～9，独立 TMPDIR、时间及输出。取 `strace --seccomp-bpf -f -qq -s 640 -e trace=execve` 追踪。Spark 在运行期间出现负载突增，16:30:24 的一分钟平均为 206.34。16:31:07 进程 334889 / 334904 累计等待调度 522.540 / 522.158 s。未改他人作业或时限。下表墙时包括争用，不作性能对照。

| 首代 | 父编译 / Bridge / 链接 / 探针 ms | 整命令 s | 结果及发布摘要 |
|---|---|---:|---|
| Compiler | 845736 / 63287 / 1197 / 302 | 914.091 | 探针 42，`5b7da7a1e62c580e64d41982d1ae3901ed7e301447490b3d12b0826d172f9339` |
| Boot | 860701 / 1772 / 300 / 554 | 866.621 | 宽退出 1123076701，`a094fbae36bf0fbb72bc5918f2ec9f3337af135f0c73caeb4437efbfd487d4e7` |

首代父编译均在 900 s 内。两份 ABC 7128066 / 388928 B，分别与 P/verified 的既有首代逐字节相同。Compiler ELF 与前一轮独立运行库版相同。原 SDK 未换件。P/r2/negative.py 1 在二代启动前跑 12 个反例，用时 1.239 s，最长 0.809633052 s。普通入口带与不带 --no-cache、SDK 制备、错模式、缺或错父件摘要、误用 Boot、位置传入 3600 以及 Python 入口错 pin 均在输出前拒绝。两件通过后于 16:35:01 执行同脚本第 2 对，外部父件摘要取自 compiler-1.stdout。

**r2 二代真件。** `bash "$P/r2/pair.sh" 2` 由独立发布的 Compiler-1 同时生成。16:50:21 观察两进程已运行 918 s，均无 ABC，未改变 r1 失败记录。两路随后正常完成，独立制备退出 0。

| 二代 | 父编译 / Bridge / 链接 / 探针 ms | 整命令 s | 结果及发布摘要 |
|---|---|---:|---|
| Compiler | 1518931 / 63688 / 1185 / 316 | 1588.041 | 探针 42，`875a8227e56545dc14e53fcd8bd487ec54ba8bab0d4356ee1a42c41e8d0ce9e2` |
| Boot | 1569532 / 1719 / 272 / 549 | 1575.895 | 宽退出 1123076701，`ce1bb46318786db5e7e77bd39f1f441141513960ca6884a58007f26d846913ff` |

- `cmp` 分别比较本轮一、二代同类两 ABC 与两 ELF，全部相同。P/r2/negative.py 2 在第三代前 12/12 反控拒绝，1.777 s，最慢的错误父摘要 1.326393380 s。`bash "$P/r2/pair.sh" 3` 于 17:01:39 只以 Compiler-2 为父件接力。
- 专树 `64c4d864848a474a7c178ed555f496b10c878170` 补指南 §8 和进程核验。读取 execve、子进程退出、实际路径及参数，检查每次 ld.lld → rust-lld 同 PID 和 Boot 低字节 93。结合原始探针核完整宽退出。Compiler 的 3828 个链接输入可能超出追踪前 640 个参数，按实际可见前缀核，完整有序输入另核链接收据。P/r2/raw_controls.py 对首两代实记录各做 13 / 15 次内存变异，全部拒绝，0.090 / 0.082 s。最慢 0.001296500 / 0.001314350 s。终版 `python3 -B scripts/test_aace_preparation_check.py` 5/5，执行 0.013 s、总 0.111 s，逐项 0.001838645 / 0.000258737 / 0.002736057 / 0.007590327 / 0.000539441 s。指南 9 个 Bash 块语法、3 个文内链接及 diff 检查通过。
- **旧路径复核。** `python3 -B scripts/test_aace_cycle_sdk.py` 3/3，总 0.167 s，逐项 0.088314868 / 0.001654664 / 0.000179206 s。调用 snapshot 及 check_generation 读回 P/verified 首代两件，0.753 s，普通实验身份保持。§6 模块依赖及 M8 隔离命令指定 P/r2 下 summary、graph，7.795 s 退出 0。宿主 67、AAV 7、AA2R 5、生成前端 41，违规 0。
- 用指南 §3 的 `--suite replay`、P/sdk-rebuild/one/sdk 和 bound 的原独立摘要执行 8.804 s，11 个场景完整，8 成功、2 准确拒绝、D-1520-01 仍只列缺口。各项 1.148542895 / 1.162646359 / 1.141621585 / 1.250723802 / 0.851774669 / 0.500556855 / 1.147220141 / 1.147337956 / 0.742024119 / 0.431490371 / 0.464940288 s。P/r2/r1-replay/replay.json SHA-256 `307bf0797d9fa9cd774bf9c22b446a0e6f04cb3fc847bef57120c495d8f314a7`。制备与 SDK 不交换输入。这些数据只作正确性核对。

### 2026-12-29 · r2 三代独立制备结果与 T-02 交接

| 三代 | 父编译 / Bridge / 链接 / 探针 ms | 整命令 s | 结果及发布摘要 |
|---|---|---:|---|
| Compiler | 1507613 / 63671 / 1189 / 299 | 1577.817 | 探针 42，`01193a51b4cb35bd32354ab549b6694846897127d833b37f144d9104d78176d5` |
| Boot | 1568026 / 1723 / 279 / 553 | 1575.561 | 宽退出 1123076701，`c99bd20773c013c5a7f58f647e30a8b7feb2a0611c53f27dbffca658610b7584` |

- 第三代完成于 17:27:57。父进程 371292 / 371294 均为 Compiler-2，新件的探针进程、退出码和各交接摘要均核实。P/r2/raw_controls.py 3 对原始轨迹 15 项变异全部拒绝，0.081 s，最长 0.001308077 s。negative.py 3 对普通准入、SDK 误用和越界第四代 7 次全部拒绝，0.299 s，最长 0.110516831 s。三代的实迹变异共 43 次，入口反例另有 20 + 12 + 12 + 7 次，均未误接纳。
- `--preparation --suite inspect` 单独读回 Compiler-3 / Boot-3 用时 0.311 / 0.291 s。按专树指南 §8 的 `python3 -B scripts/aace_preparation_check.py --root "$G"` 1.625 s，退出 0。G 为 P/r2/run1/preparation-3600。P/r2/run1/fixed-point.json SHA-256 `475304bb240281217506d0c6aa5a4c5d902c31864390932d7dbd6b384439f443`。PID 和目录随代变化。每类三代源码、语法、标准库、清单一致。两两 `cmp` 已核一二及二三代的 ABC、静态 ELF 字节一致。Compiler 的 ABC 7128066 B / ELF 13728752 B，SHA-256 前缀 `1c73d6d13d08` / `e5fffc5d4373`。Boot 的 ABC 388928 B / ELF 1031896 B，摘要前缀 `07013a775c36` / `af930c79e3e0`。
- 每代在产生时以 Bridge 返回的对象字节逐个核链接收据。Gen2 与 Gen3 重核完整有序输入名及 BLAKE3 清单字节相同，Compiler 3828 项 / 22142760 B，Boot 163 项 / 545808 B，清单 SHA-256 分别为 `caa70de516a836ecb47102c5faf1559af44aa0495fc0a7039a539ed6d8b063ef` / `f579c50eb3b29ba37af0b336f917f12edc15252bed163f0c3d63c8d2d9863d16`。原始临时 .o 已由链接器正常回收，未声称在代际间直接 cmp .o。
- **发布后再执行。** P/r2/post/direct/replay.py 的 SHA-256 为 `2ff800505ccdb3397c8cb6c27e6511ae9d0a1fac06a8275861bc35cd9e1c1082`。按 `timeout -k 0.2s 9.75s python3 -B "$P/r2/post/direct/replay.py" "$kind" "$n"` 各跑一次。三份 Compiler 以 compile_auto_project 独立在空工程编译 42，分别 0.016332599 / 0.033884539 / 0.034725939 s。三份 140 B ABC 与对应 smoke 逐字节相同（SHA-256 `fa0cd8d0ccde06d7b81373c16375fc4165e3b56134c1bfdc7797224917f79cca`）。用 aace-mir-census --project 独立执行均为 42，0.005481107 / 0.002091843 / 0.002273349 s，整命令 0.137 / 0.157 / 0.153 s。三份 Boot 直接执行分别 0.035154119 / 0.023705420 / 0.037413611 s，整命令 0.117 / 0.089 / 0.103 s。均为单条 `MN-LANG-EXIT eeaf5c761b0e0761 42f0ca5d`、进程退出 93、分配释放 6031/6031、live 和 invalid 为 0。只读核验，镜像摘要未变。
- **功能基线汇总。** `0e033eccce` 补 §6 的只读 baseline 入口。B 为 P/r2/baseline-inputs.json，独立 B_SHA 为 `599809a5ec4b33ada5263370b014394bee8806fc788490bf2712145eacbd6090`。绑定 P 下 sdk-rebuild/one/prepare-sdk.json、control-checks/bound/control.json、r2/r1-replay/replay.json、control-checks/bound-repair/recovery.json、r2/run1/fixed-point.json 和 r1 三份原始超时日志。按指南 §9 读回 2.072 / 2.011 / 2.062 s，三次功能报告字节相同，P/r2/functional-final.json SHA-256 `1ccf73d0f9ce35504ac9f5ef46061542411a06318222de510b5d918aff65c2d6`。首次置换固定点报告因缺相邻材料提前拒绝，补独立标记检查后，终版 7 项负控明确拒绝摘要不符、删行、重复、置换重放、错误计时资格、错误根、混用开关，总计 1.239 s，各 0.101671331 / 0.102468105 / 0.114221039 / 0.102822923 / 0.561240758 / 0.102821595 / 0.117011220 s。驱动测试 22/22，0.033 s 执行，0.135 s 整命令，新增 2 项 0.014176371 / 0.002157076 s。10 段 Bash 语法、清单示例 Python 语法及 3 个链接通过。
- **判定。** `stage: work` · PLAN-1520 r2 · T-02 / AC-01 的功能核验完成 · `next: T-03`。本轮三代在独立条件下收敛。4 次后代父编译均超过 900 s。原 900 s 基线仍为三次超时，未改写，独立制备不得用作正式性能样本、发布件或认证。V-01 必验项及坏件恢复通过，额外文本诊断 D-1520-01 保持开放并排除计时。专树 `plan-1520-dev@0e033eccced30102be28ef447197b1abf091742d`，T-01 依赖与授权边界不变。T-03 继续对账候选与成本上界。未跑 T-04 正式 A/A、影响组并集或整十批次，未进入 T-05 独立复审和 T-06 合并。原有材料继续保留，未推送，未触碰 Windows 验证与 M9 分支。

### 2026-12-29 · T-03 · V-03 与 AC-02 对账

**范围。** 在 `plan-1520-dev@0e033eccce` 按专树指南 §5 重跑，以 P/verified/compiler-1 和 P/control-checks/bound/control.json（独立摘要 `776b6a20de6d5ae9050e84cce554bca77d4d981d671561ae050bf633ba469500`）为输入，T=P/r2/hotspots。保留原 SDK 资格边界。仅离线比较新的制备产物，不向原入口提交实验制备件。

- micro-build / micro / census / f14 / no-template / clean / hosted / platform 全部退出 0。各命令 1.756 / 0.753 / 2.176 / 4.683 / 2.511 / 6.631 / 4.630 / 4.768 s，准备单列，发现与清理未单计。重跑 `python3 -B scripts/test_aace_cycle_hotspots.py`、`python3 -B scripts/test_aace_bridge_witness.py` 分别 7/7、7/7，无跳过，测试 0.001 / 0.015 s，整命令 0.116 / 0.095 s。含 PID、符号、值、计数顺序、同型错件、重复观测和探针扰动反控。
- 6 份 census 与先行诊断的 `c897cb1ef32fdda1a20b4385ef341c84c3fd5163ae8be199cbfcfdcb8c87b219` 一致。专树内 `python3 -B "$P/r2/post/compare.py"` 0.213 s 退出 0，脚本 SHA-256 `8c3a9c1eaeec879108aa378edfa96368dc1321de231f891496a961b642778349`。按上一节摘要核固定点，分别以 P/verified 下同类首代为对照，逐代比较 s.abc 字节与 experiment-link.txt 中全部 input 行。Compiler 3828 项、Boot 163 项均相同。运行库配置有别，不要求两套 ELF 相同。三份制备 Compiler 镜像同摘要，在第三代独立读取 ELF 的 .text 和符号表，按 `arm_lengths` 解析跳至本镜像 mn_coll_str_len 的调用。3825 个函数尺寸、206 个函数中 656 处调用的函数内偏移与原对照逐项一致。
- 七个微例各见两次真实求长。前四项校准得到 0、63、46、24，借用结束、写入和投影得到 22、21、22。后三者不能仅凭名称或类型相同跨失效点复用。F14 七处依次 17/17/17/17/17/9/9，17 次入口、103 次求长。无模板、clean、hosted 该函数均为 0/0。clean 与 hosted 的 lower_body 各 2 / 1 次，verify 各 1 次，可达扫描两点均无命中。platform 正控为 1 / 2 次。
- clean / hosted 在各自四臂的报告、ABC 和分配结果一致。每臂分配与释放各 145500 / 97699，峰 341055 / 232161 B，live 与 invalid 为零。材料根与先行轮长度不同，不跨目录合并计数。两次首帧均为 416 B，from_lit、own_clone 首次均各 13 B。按中断 PC 互斥归因，clean 582 个样本中 Auto / 运行库 / 支持 / 未知为 6 / 475 / 101 / 0，hosted 306 个中为 6 / 258 / 42 / 0。运行库各占 81.6% / 84.3%，栈深截断 67 / 34。memcpy 自身 97 / 41，含子调用 373 / 195，两数不相加。两路均有求长首现场，采样均未捕获其自身 PC，单次成本未知。帧、复制、运行库分配可另查，不能换算为可省时间。

**阶段成本。** 仅对本批记录给上界。SDK 对每行重算 CLI 等于各串行子区间加余项。按成功 8 行分别取子进程最大跨度并补 1 µs 显示精度。制备两类各取三代最大值补 1 ms，gen-next 用 elapsed().as_millis() 截断。不同列的极值不一定来自同一行。

| 来源 | Bridge 整段 | 链接 | 验证运行或探针 |
|---|---:|---:|---:|
| SDK 成功命令，µs | 10721 | 14893 | 5095 |
| 独立制备 Compiler，ms | 63689 | 1198 | 317 |
| 独立制备 Boot，ms | 1773 | 301 | 555 |

SDK 成功行 AAC 的相同口径上界 1035675 µs。arity 与 missing 止于 AAC，text 止于 Bridge，未到阶段不计零。每次请求中布局、编译、优化、发射各自受所在 Bridge 总区间约束。制备 Bridge 段还含解码、装配与拆分，探针段含指纹，保留各行原值，不当作纯发射或纯运行时间。

另从 P/bridge-witness/check5 和 check6 的 witness.json 按 stage 分组，每轮先汇总同名区间的 total_cpu_ns，再取两轮较大值。以下仅为这两个带断点的集合请求内各阶段含子调用的 CPU 上界，单位 ns，禁止横向相加。builder 是组合区间。按 self_cpu_ns 互斥求和则分别为 14699632 / 8571152 ns，等于各自 execute。

| 阶段 | ns | 阶段 | ns |
|---|---:|---|---:|
| execute | 14699632 | decode | 145472 |
| verify | 241104 | hosted | 14221088 |
| split | 43312 | admit | 171072 |
| layout | 227008 | emit | 7854288 |
| isa | 122144 | emit_admitted | 7596016 |
| builder | 976496 | builder_new | 94272 |
| builder_finalize | 203328 | define | 10734112 |
| compile | 10535120 | optimize | 4581008 |
| append | 437056 | finish | 200640 |
| object_emit | 325424 | support | 178352 |
| exit_shim | 3075344 | wrapper | 2205808 |

**结论。** `stage: work` · r2 · T-03 完成 · `next: T-04`。同块内以视图槽追踪求长，重定义或 BorrowEnd 即清除，跨块、别名、投影不外推。全部生产 MIR 同块同视图重复 0，相邻重复 0。该规则即使免费实施，在此编译器也没有可消除的调用。1491 交零条规则，M 无入围项，不记性能通过。该结论不覆盖其他变换、文本缺口或未知的边际耗时。8 个不能解析到源码名的函数仍纳入 MIR 与机器码核对。未启动正式 A/A，所有制备、计数、断点和追踪结果继续排除在正式分母之外。

### 2026-12-30 · T-04 · 正式 A/A 预登记

用户同意 Spark 独占计量。r2，`stage: work`，V-04 / AC-03。专树 `plan-1520-dev@f993ad14617390bc9acb75d0c0f40d7ab8182583`，基面、组内依赖同 T-01。P/t04 为在途材料，正式根 R=P/t04/aa01，01:30:00 按 `taskset -c 15-18 python3 -B scripts/aace_aa.py freeze --root "$R"` 冻结，0.456 s。外存 SHA-256 `d976e5554511fbb9483068e10ca719cfef60e78b6d612f74020f0aa0fd8a76bc`。相同环境及命令前缀执行 `run --root "$R" --pin "$PIN"`，结束后用标准输出 complete 摘要另作 `verify --root "$R" --pin "$PIN" --seal "$SEAL"`。失败、干扰、等待与完整重放单列。

- **预备。** 仅 Spark 本案，未动 master 的 time_shims.rs、Windows、M9 或 SDK 发布物。01:19 初检 live-preview/auto-ui 的 Cargo 767105 及 ToDesk_Session 761889 活跃，后续又见 shell-pack 和 ui-desktop 构建。专树按指南 §1～3 的已验 dev 工具、原 seed 与默认 runtime-dev 另起 P/t04/tools。01:21:44 等待 2.048899 s 后开始，不带跟踪，prepare 0.365 s，普通实验 compiler-1 319.971 s，42 通过。SDK 从源码重装 81.118 s，AA2R / AAV / 生成器 / 装包分别 11.708 / 22.486 / 45.713 / 0.811 s。新 prepare-sdk.json 摘要 `bc3d5fec30ea005e6a9d96469fccaad065b89f2ff0d65bc2866c6f8651169a6a`，SDK 摘要仍为 `409d7720dc7a5d9c3f3af848db49648dc18fb95022b440137e18c6c86b5de5b1`，73 文件、0 链接。期间另有 777609、797232 构建及 auto-os 153 的 QEMU，制备时间全部排除。P/t04/sanity.py 无探针串行实路校准 9.846 s，8 成功 2 准确拒绝，各次 1.169303892 / 1.159923668 / 1.135422613 / 1.249533371 / 0.842035552 / 0.494261905 / 1.148515600 / 1.126731564 / 0.723177567 / 0.433253999 s。仅核实现与回读。
- **D。** A、B 同版本，AB/BA 逐对交错。10 对，每臂每次新工程和缓存，clean、body、undo、signature、arity、missing、restore、reopen、hosted、arithmetic 各 1 次。每次从写源前到独立断言，拒绝、恢复、重开分报。重开保留命名空间，每次均须产生新的 CLI 工作目录。无持久跳过层，命中不适用。额外坏件恢复沿用 T-02 功能证据，不给时间。D-1520-01 单列，M 无合格项。
- **冷建与 B。** 另取首代 Boot 一对作宽退出冷建观察，不推断尾部。B 每臂 6 次新根，从同一 1515 种子重建首代 Compiler，每次独立准入、禁缓存、核 42、重装 SDK，再顺序执行四批。辅助工具只取本轮重制的 AAV、AA2R、生成器。每批同 D 的十例等权，每项一次，保留失败位置和独立执行。首批与四批从本次重建前到对应批最后断言，前者为实际前缀。暖批按各批自身首例至末例。原 900 s、三次失败与 3600 s 制备保持隔离，本轮不将超时后代或制备镜像纳入计时。
- **预算与干扰。** 绑定普通父编译 900 s、CLI 8 s、独立执行 1 s、既有 WU 和步数。固定 15～18 核 performance，未改系统设置。P/cycle.lock 单实例，开跑前需连续 2 s 空闲。每 500 ms 采样全机已识别构建、测试、租约及外部负载，间隙超 2 s、竞争作业、约 2 s 窗单进程 ≥0.8 核或合计 ≥2 核，任一即整对排除。最多连续三次受扰后退出待续。进程树 RSS 初始 1 ms 后 10 ms，列共享页重复、短进程漏采和内核单进程高水位。P50 用中位，P90 取第 N−floor(N/10) 项。每指标噪声取 |B−A|/A 与两臂各自 MAD/中位的最大值。日常 body P90 或峰值中位改善至少 15%，批量中位至少 10%，均需超噪声，保护项退化上限 5%。无候选、不认领收益。
- **离线反控。** `python3 -B scripts/test_aace_aa{,_projects,_stats,_window}.py` 逐文件运行。4/4、4/4、5/5、5/5，零跳过。执行 0.016 / 0.052 / <0.001 / 0.022 s，整命令 0.110 / 0.140 / 0.033 / 0.087 s，准备、发现、清理未单计。按 unittest 顺序逐项秒数为 0.000109778 / 0.010219490 / 0.000051521 / 0.005389903，0.011285832 / 0.013659289 / 0.015136649 / 0.011546382，0.000068370 / 0.000067345 / 0.000052673 / 0.000014080 / 0.000050145，0.000059473 / 0.000053937 / 0.000020065 / 0.022267001 / 0.000046705。覆盖删慢行、重复、顺序、换件、假命中、并发、嵌套时钟、错误资格。固定组并集、独立复审与合入尚未进行。

### 2026-12-30 · T-04 · D 已核，Boot 三对受扰，B 待独占窗口

**状态。** `stage: work` · PLAN-1520 r2 · T-04 / V-04 / AC-03 部分完成 · `outcome: blocked`。01:30:47～02:12:58，Spark AArch64，专树仍为 `f993ad1461`，沿用上节冻结的输入、程序、阈值与同组依赖。01:31:00 进入第一对。运行日志 P/t04/aa01.{main,resume1,resume2,resume3,resume4}.log。前三次续跑分别在前一轮检测到的竞争作业退出或负载变化后启动。5 次 run 命令分别 250.920、26.386、133.635、281.973、1780.403 s，均正常退出但没有 complete。各次重启复查已有摘要链。559 条等待记录含 27 次就绪及 2 次完整的 60 秒忙等待，按各段末值累计 343.716024 s。计时段仅本案持锁，未停用任何其他服务。主树只提交计划记录，既有 time_shims.rs 改动保留，未触碰 Windows M8.5、发布物或 M9 四案。

**D 组。** 24 个完整尝试，墙钟观察区间合计 463.875788 s。按原顺序保留 10 对，共 193.243208 s、200 个 CLI 观测，两臂各 80 成功、20 准确拒绝。另 14 对整对排除，含外部作业 6 对、仅 CPU 干扰 8 对，280 个观测均未入统计。没有删最慢行或挑单臂。入选尝试依次为 D01-002、D02-006、D03-003、D04-001、D05-001、D06-002、D07-004、D08-001、D09-001、D10-003。全机记录共 390 个采样，最大间隔 516.955 ms，外部单进程和合计峰值为 0.7691 / 1.3460 核。下表每臂每项 N=10，墙钟单位 ms。噪声列按未舍入值求得。RSS 列为进程树峰值的中位数，单位 KiB。

| 场景 | A P50 / P90 | B P50 / P90 | B−A P90 | P90 噪声下限 | A / B RSS |
|---|---:|---:|---:|---:|---:|
| clean | 1146.789 / 1149.561 | 1146.611 / 1152.229 | +0.232% | 0.394% | 37020 / 37294 |
| body | 1162.646 / 1168.274 | 1164.768 / 1168.023 | −0.022% | 0.468% | 38202 / 38170 |
| undo | 1145.657 / 1152.779 | 1148.636 / 1152.510 | −0.023% | 0.285% | 37402 / 37398 |
| signature | 1252.151 / 1254.075 | 1250.431 / 1251.529 | −0.203% | 0.203% | 37436 / 37402 |
| arity 拒绝 | 852.805 / 855.793 | 854.790 / 856.388 | +0.069% | 0.197% | 33524 / 34774 |
| missing 拒绝 | 501.407 / 503.457 | 500.999 / 503.647 | +0.038% | 0.357% | 32888 / 33896 |
| restore | 1146.251 / 1151.253 | 1144.961 / 1149.654 | −0.139% | 0.235% | 39230 / 37256 |
| reopen | 1147.960 / 1152.403 | 1145.769 / 1149.153 | −0.282% | 0.374% | 37334 / 37288 |
| hosted | 731.462 / 734.558 | 730.990 / 735.937 | +0.188% | 0.529% | 61996 / 44194 |
| arithmetic | 440.462 / 444.673 | 442.594 / 447.018 | +0.527% | 1.027% | 38724 / 37246 |

- body 的 B−A P90 为 −0.251899 ms，A、B 各自相对 MAD 为 0.468034% / 0.303225%，最慢样本为 A 第 6 对 1169.913 ms、B 第 9 对 1168.576 ms。噪声下限大于该差值。无优化收益结论。两臂确实执行原生编译与运行，命中数不适用，实际跳过阶段 0。阶段细分沿用 T-03 单独的追踪上界，不把分段诊断时间并入 A/A。
- 200 条有效 CLI 的 wait4 user / sys 共 177.220399 / 11.020644 s，输入 / 输出块 8 / 45920。进程树 20570 个采样，读取竞争 2，最大间隔 13.772058 ms，最多同时见 2 个进程。短子进程可能漏采、共享页可重复，树峰最大 64276 KiB，内核单进程高水位最大 100664 KiB，后者含 exec 前进程映像。body 的 RSS 中位噪声 8.0744%，hosted 28.7148%，均高于 5% 保护线，不能据此认定内存改善。
- **实记录反控。** P/t04/real_controls.py 对 D01-002 实路正控 0.146616382 s。删最慢 signature、重复、换成同摘要异目录 SDK、错 SDK 身份、虚报命中、错值、对臂摘要冒用、轮次调换、掺入受扰窗口、空分母分别以 0.129069569 / 0.129952156 / 0.202895597 / 0.119513736 / 0.123406793 / 0.127795441 / 0.000031264 / 0.000002512 / 0.000042721 / 0.000006768 s 拒绝。总 1.076 s，无跳过。静态脚本摘要 `7c127ab3cdb09964e180215d251a2c781e3df259cca80a7ccb899934adad36e0`。
- **D 独立复算。** 最后一对摘要 `f9ba81992751fe20c0cd1b29fa1da081599a6bb79833f25d61f863795913daa9` 取自独立运行日志。配对全部停止后执行 `taskset -c 15-18 python3 -B "$P/t04/report_d.py" "$D_HEAD"`，7.058 s。重读 24 对全部原始收据、PID 关联目录、源、对象、输出摘要、诊断与计时边界。第二种算法直接排序取第 9 项，复核中位、MAD、P90 和噪声，十项相符。P/t04/D-verified.json 摘要 `1a42d79838d25ea34fcf7045eee4b380b051d07b4f1d5d1a59fb9057cbc960a1`，明确 `complete_campaign=false`。

**Boot 记录。** 六次独立首代实编全部通过宽退出 1123076701 与同源产物检查，未触发 900 s 超时。下表的时间只解释排除成本，三对均无计时资格。

| 尝试 | 整命令 A / B，s | 父编译 A / B，s | 全机样本 / 最大间隔 ms | 外部 CPU 冲突数 |
|---|---:|---:|---:|---:|
| Boot01-001 | 271.941 / 271.954 | 266.431 / 266.436 | 1067 / 513.516 | 9 |
| Boot01-002 | 272.142 / 273.260 | 266.646 / 267.710 | 1070 / 512.162 | 8 |
| Boot01-003 | 271.976 / 272.285 | 266.461 / 266.724 | 1068 / 512.346 | 8 |

- 三对观察区间合计 1633.616080 s。共同干扰为外部 Python 和桌面进程，间歇性占用超过 0.8 核。只读核对另一账户的 RAGFlow 服务进程。01:35～01:47 观察到 server 依次在 01:35:44、01:37:58、01:40:12、01:42:26、01:44:40、01:46:55 重新出现，executor 在 01:35:16、01:37:40、01:40:03、01:42:27、01:44:55、01:47:19 重新出现。该周期内反复有满核负载。02:13:32 用同一 Observer 独立探测下一长窗口，11.219210 s 即见 PID 869864 的 executor 约 1.035 核，退出 75。没有因负载周期短而修改阈值或去除进程。
- **续跑。** 完整调用 replay(R, PIN, False) 回读 27 对共 7.774 s，确认 10 对有效、17 对排除，D 全部统计与独立复算逐值一致。外存最后事件摘要 `2c20bec406918d26412a15811dd4a551b8eb3a422a3892c5525b47a0e63f80c4`。P/t04/continuation.json 摘要 `33808721653c28e7ab28d111f390c47abae597a766adc6e4a75989fa49edf7e1`。同一开机、冻结提交、工具和依赖未变时，用原 R、PIN 与新日志续跑，下一对 Boot01-004。重启或身份变化须重新核定输入并另开整轮，不跨环境拼接。
- **尚缺。** Boot 有效 0/1 对，B 尚未执行，每臂 0/6。未产生 complete.json 或全案 verify 通过记录。另用新制备的工具仅演练一次 B 的 SDK 装配，0.593607676 s，摘要一致，未计入 B。为保持冻结，指南 §10 草稿放在 P/t04/guide-section.md，2 个 Bash 块和 1 个链接检查 0.003052939 s，连同装配整命令 0.675 s。上述各校验均未单计发现、清理。待计量完成再提交指南与路线。需协调约 90 分钟无其他构建、测试和高负载重启的 Spark 窗口。保持 T-04 开放、T-05/06 未启动、统一组与整十回归未跑，M8.5-E 验收与本案互不依赖。

### 2026-12-30 · M8.5-E 后独占预检

`stage: work` · r2 · T-04 / V-04 / AC-03 · `outcome: skipped`（本次正式计量）。主检出快进核对至 `v0.6-M8.5`（`8fa5460e5f`）。本案仍在原专树 `f993ad14617390bc9acb75d0c0f40d7ab8182583`，未换用 E 版输入。用户确认无法独占时先跳过，继续其他工作。

- 16:41:07 +08:00，专树执行 `taskset -c 15-18 python3 -B "$P/t04/check_long_window.py"`，15.831314 s 后退出 75。32 次采样，最大间隔 512.059226 ms。末次外部 Python 进程 PID 2039562 占 0.970 核，超过单进程 0.8 核门槛，外部合计 1.675 核。`P/t04/post-e-availability.json` SHA-256 `48a871a1a4d8fcc32d1cc46ce852f8112cd0b2b003c8f7c8dcb1142234f9e167`。
- 预检未启动正式 A/A，不新增排除对。D 仍为 10/10 对、200 次观测，Boot 0/1，B 每臂 0/6。未更改 900 s 基线、三次超时记录、3600 s 独立制备或三对受扰记录。复核 `continuation.json` 摘要与上节相同，待独占且身份重核通过后从 Boot01-004 续跑。M9 制备在预检释放窗口后开始。

### 2026-12-30 · 晚间 T-04 独占复核

`stage: work` · r2 · T-04 / V-04 / AC-03 · `outcome: skipped`（正式计量）。21:17:03 +08:00 核原专树 `f993ad1461` 无修改，`continuation.json` SHA-256 仍为 `33808721653c28e7ab28d111f390c47abae597a766adc6e4a75989fa49edf7e1`。在该树以 `taskset -c 15-18 python3 -B "$P/t04/check_long_window.py"` 取得并释放原锁，首样本 0.017493637 s 即退出 75。1535 的 gen-next PID 2954709/2954710 与 1533 的 2960434/2960435 正在制备，另见 cargo、rustc、cc1。预检文件 `P/t04/middle-availability-20261230-211703.json` SHA-256 `549bb397a7cac40c9b0bac156d8670c6471a4aed4c7df490389e61e0a39483bd`。未启动正式配对，未新增排除。仍从 Boot01-004 续跑，D 10/10、Boot 0/1、B 每臂 0/6，预算及输入不变。

### 2026-12-30 · 中端 1540 同期的独占预检

`stage: work` · r2 · T-04 / AC-03 · 正式计量 skipped。只在本案原树 `f993ad1461` 无修改时按原锁执行 `taskset -c 15-18 python3 -B "$P/t04/check_long_window.py"`。本地 +08:00 22:55:11（0.019582039 s）、23:13:27（0.020216750 s）、23:33:05（0.022517771 s） 三次均首样本退出 75，预检记录在 P/t04/readiness1540{a,b,c}。首轮 auto-ui-tool 3438112、3468905，末轮 3438112、3548688 和 M9 的 gen-next 3556609、3556610、3561227、3561228。没有终止其他进程，无新轮次、无新排除对。continuation.json 仍为 `33808721653c28e7ab28d111f390c47abae597a766adc6e4a75989fa49edf7e1`，仍需同开机和冻结身份核验。下一对 Boot01-004，D 10 对、Boot 0/1、B 0/6 每臂。未改变认证条件或资源上限。

### 2026-12-31 · M9 首波第四轮复审后的独占预检

`stage: work` · r2 · T-04 / AC-03 · 正式计量 skipped。03:16:45 +08:00 在未修改的原树 `f993ad1461` 执行 `taskset -c 15-18 python3 -B "$P/t04/check_long_window.py"`。首样本发现 auto-ui-tool（PID 3823001），0.024624271 s 退出 75，未打断该进程。预检文件 `P/t04/m9-review4-availability-20261231-031645.json` SHA-256 `9f860b4177e13d396d18a4f107d2e12eaa4e50139e4cd61a942e1a9d48c3727d`。continuation.json 仍为 `33808721653c28e7ab28d111f390c47abae597a766adc6e4a75989fa49edf7e1`，未启动正式配对、未新增排除，续跑点 Boot01-004。

### 2026-12-31 · /goal 续跑预检与持续阻塞确认

`stage: work` · r2 · T-04 / V-04 / AC-03 · `outcome: blocked`。08:06:17 +08:00 核实原专树 `plan-1520-dev@f993ad1461` 干净、同组依赖与 `aa01/freeze.json` 身份差异为零，`continuation.json` SHA-256 仍为 `33808721653c28e7ab28d111f390c47abae597a766adc6e4a75989fa49edf7e1`。在专树按原锁执行 `taskset -c 15-18 python3 -B "$P/t04/check_long_window.py"`，0.010750710 s 退出 75，首样本见外部并发作业 `qemu-system-aar`（PID 838564）、`cargo`（PID 842163）、`rustc`（PID 845707），预检文件 `P/t04/goal-availability-20261231-080617.json` SHA-256 `70c0df196ef5bb9c91eab176661f391a1ab7d91c45b07202443dbc9dd591e11f`。同期只读观测确认三类外部占用并存：（1）`ToDesk_Session`（PID 757213）持续约 4.52～4.78 核；（2）其他构建/测试作业活跃；（3）另一账户 `soutek` 的 `systemd --user`（PID 2057）下 `ragflow_server.py` 与 `task_executor.py` 仍在约 2 分钟周期内反复重启（08:03:01/03 → 08:05:18/28 更换 PID 839381/840709，启动期冲核超过单进程 0.8 核门槛，与 12-30 01:35 以来连续观测一致）。按既有冻结门槛，9 分钟 Boot 对与 12 分钟 B 对在持续约 2 分钟冲核环境下无法通过，且不得终止无关进程或擅自放宽冻结门槛。未启动正式配对、未新增排除，续跑点保持 `Boot01-004`（D 10/10、Boot 0/1、B 0/6）。另经只读 `git merge-tree` 确认 `plan-1520-dev` 与当前 `master` 仅在 `tests/aac-gen1/src/bin/gen-next.rs` 存在合入冲突（1526 已合入主线），待 T-04 完成后在 T-06 按规范变基并复验；为保全已冻结 `aa01` 身份，暂不动专树。

### 2026-12-31 · r3 绑核 A/A 窗口获批

`stage: new` · `PLAN-1520` · `plan_revision: 3` · `outcome: pass` · `next: work`。用户明确裁定本机具 20 核与充裕内存，忽略无关外部干扰，直接使用空闲性能核执行 T-04 正式 A/A。本修订仅增加显式 `--pinned-cores` 观测模式并在新根 `aa02` 重跑同源完整 D/Boot/B 配对；保留原有 `strict` 模式默认行为、r1/r2 全部已验证据（含 `aa01` 严格模式 D 10/10 及 3 对受扰 Boot、r1 900 s 超时与 r2 3600 s 制备），不放宽编译/执行预算、身份核验或 A/A 噪声统计口径。

### 2026-12-31 · T-04 完成 · r3 绑核正式 A/A（aa02）与交接复审

`stage: work` · `PLAN-1520` · `plan_revision: 3` · `outcome: pass` · `status: archived` · `next: review`（T-05）。专树 `~/autostack/.wt/lang-1520/auto-lang`，分支 `plan-1520-dev`，基面 `0a8f6886351e2247674a61d8e59348957aa14a27`，计量冻结提交 `0b9cc3f8da1239f783df144cfa283d4bad9db6f6`，指南文档提交 `eb24cf848b2523ac370305105f2f18f661a575ad`（纯文档后继）。同组只读依赖保持 `auto-parser@58dfaa8437e86ce0dab69cc2ab81883684975d03`、`auto-down@ec81459e1beb996235032d3f077124276cb858ab`。

- **r3 绑核模式落地。** `0b9cc3f8da` 在 `scripts/aace_aa_window.py`、`scripts/aace_aa.py` 增加显式 `--pinned-cores` 模式（`occupancy_mode: "pinned-cores"`），保留 `strict` 默认模式及跨模式拒绝。离线单测 `test_aace_aa.py` 5/5（新增 `test_pinned_cores_pair_rejects_cross_mode` 0.000023 s，总 0.08 s）、`test_aace_aa_window.py` 6/6（新增 `test_pinned_cores_mode_records_external_and_blocks_cross_mode` 0.000054 s，总 0.06 s）、`test_aace_aa_projects.py` 4/4（0.13 s）、`test_aace_aa_stats.py` 5/5（0.02 s）全部通过。
- **完整 `aa02` 计量与 `--seal` 核验。** 复用 `P/t04/tools` 同源工具与 `bound/control.json`（SHA-256 `776b6a20…`）。`taskset -c 15-18 python3 -B scripts/aace_aa.py freeze --pinned-cores --root "$P/t04/aa02"` 冻结 `PIN=b96ef3b51c65ea43de871a236b5892f8eeba0e7d0c89be5c83724ccace159379`；以 `strict` 模式运行 `aa02` 立即触发 `different preflight identity` 拒绝。08:14:12～09:39:07（整命令 5097.62 s，退出 0）完成全部 17 对（D 10 对、Boot 1 对、B 6 对，均第 1 次尝试即通过，排除 0 对），输出 `SEAL=d1e3afef43f9e0c2ba1aa7c86518e3354b03f92836f39fae21ea2c3978a2616d`。在 `0b9cc3f8da` 执行 `verify --pinned-cores --pin "$PIN" --seal "$SEAL"` 14.49 s 通过，`aa02.verified.json` SHA-256 `e98e31c1e0fa5dd338e059e27a799f440be172ec738daba48016260d411358bd`。以 `strict` 调 `verify`、传全零 `seal` 及 6 项实记录内存反控（跨模式、错前链、互换臂、伪造采样间隙、缺外部观测、删慢对）均准确拒绝。
- **观测器与外部负载透明记录。** 全程 17 对共 9,904 次 500 ms 采样，最大采样间隔 545.862 ms（≤2000 ms），`conflicts=[]`，如实记录外部单进程峰 11.988 核、外部合计峰 14.915 核、外部观测条目 4,775 条。独立 Python 复算全部 18 项指标与 `aa02.verified.json` 逐值一致（同版 A/A，不认领优化收益；墙钟单位 ms，RSS 为进程树 / 内核高水位中位数 KiB）：

| 指标 | N/臂 | A P50 / P90 ms | B P50 / P90 ms | B−A P50 / P90 | 噪声下限 P50 / P90 | 树峰 / 内核峰中位 KiB (A/B) |
|---|---:|---:|---:|---:|---:|---:|
| D/clean | 10 | 1149.914 / 1173.010 | 1141.710 / 1169.138 | −0.713% / −0.330% | 0.810% / 0.810% | 40964,38210 / 100132,100132 |
| D/body | 10 | 1167.643 / 1177.744 | 1159.762 / 1190.726 | −0.675% / +1.102% | 0.675% / 1.102% | 39252,39176 / 100132,100132 |
| D/undo | 10 | 1141.632 / 1162.526 | 1148.277 / 1170.668 | +0.582% / +0.700% | 0.582% / 0.700% | 40294,42788 / 100132,100132 |
| D/signature | 10 | 1249.469 / 1302.558 | 1254.165 / 1277.295 | +0.376% / −1.939% | 0.936% / 1.939% | 39090,39168 / 100132,100132 |
| D/arity 拒绝 | 10 | 854.406 / 887.099 | 854.105 / 879.482 | −0.035% / −0.859% | 0.316% / 0.859% | 37574,38772 / 100132,100132 |
| D/missing 拒绝 | 10 | 502.404 / 519.121 | 502.632 / 512.171 | +0.045% / −1.339% | 0.340% / 1.339% | 38436,39654 / 100132,100132 |
| D/restore | 10 | 1144.752 / 1183.260 | 1150.041 / 1177.056 | +0.462% / −0.524% | 0.763% / 0.763% | 37274,41104 / 100132,100132 |
| D/reopen | 10 | 1145.268 / 1172.553 | 1150.352 / 1170.785 | +0.444% / −0.151% | 0.605% / 0.605% | 37338,37344 / 100132,100132 |
| D/hosted | 10 | 727.141 / 748.480 | 733.197 / 760.151 | +0.833% / +1.559% | 1.483% / 1.559% | 49252,56330 / 100132,100132 |
| D/arithmetic | 10 | 435.185 / 459.227 | 442.105 / 449.236 | +1.590% / −2.176% | 1.590% / 2.176% | 37372,40456 / 100132,100132 |
| Boot/cold | 1 | 271375.054 / 271375.054 | 270842.706 / 270842.706 | −0.196% / −0.196% | 0.196% / 0.196% | 291624,291900 / 229104,229216 |
| B/cold | 6 | 320449.393 / 322833.511 | 320419.077 / 322726.566 | −0.009% / −0.033% | 0.172% / 0.172% | 316752,316690 / 254696,254692 |
| B/cold_plus_1 | 6 | 330137.157 / 332540.218 | 330198.085 / 332444.085 | +0.018% / −0.029% | 0.189% / 0.189% | 316752,316690 / 254696,254692 |
| B/cold_plus_4 | 6 | 359248.990 / 361577.915 | 359454.378 / 361574.465 | +0.057% / −0.001% | 0.194% / 0.194% | 316752,316690 / 254696,254692 |
| B/warm_1 | 6 | 9579.407 / 9598.746 | 9579.055 / 9692.451 | −0.004% / +0.976% | 0.220% / 0.976% | 46090,52688 / 101176,101176 |
| B/warm_2 | 6 | 9560.701 / 9598.307 | 9551.907 / 9587.548 | −0.092% / −0.112% | 0.247% / 0.247% | 48950,58622 / 101176,101176 |
| B/warm_3 | 6 | 9555.991 / 9599.206 | 9574.671 / 9693.450 | +0.195% / +0.982% | 0.380% / 0.982% | 47504,60486 / 101176,101182 |
| B/warm_4 | 6 | 9562.726 / 9591.254 | 9556.204 / 9760.933 | −0.068% / +1.769% | 0.336% / 1.769% | 46468,48768 / 101176,101182 |

- **冷建阶段拆分与资源。** Boot（n=2）：`compile_ms` 中位 265614.5（265357..265872）、`bridge_ms` 1704.5、`link_ms` 300.5、`probe_ms` 745.5；user / sys CPU 541.189 / 1.604 s，I/O 读 808 / 写 488048 块。B 冷建（n=12）：`compile_ms` 中位 251799.0（251202..254484，占冷建约 78.6%）、`bridge_ms` 63351.5（63130..63885，约 19.8%）、`link_ms` 1215.0、`probe_ms` 492.0、`sdk_ms` 599.3；B 全程（cold_plus_4，n=12）user / sys CPU 4261.397 / 44.097 s，I/O 读 42616 / 写 6218368 块，树峰 / 内核峰最大 316872 / 254772 KiB（噪声 0.021% / 0.013%）。D 200 次 CLI user / sys 177.683 / 11.313 s，I/O 读 0 / 写 45920 块，`D/body` 树峰噪声 4.632%，`D/hosted` 23.841%。`aa02` D/body P50（1167.6 ms）与 `aa01` 严格模式（1162.6 ms）相差 0.43%，验证 20 核绑核口径稳定可靠。
- **文档与 §6 复核（`eb24cf848b`）。** 补全 `docs/guides/aace-native-cycle.md` §10（12 段 Bash 语法与 5 个相对链接全通过）。全部 9 套 Python 离线单测 **64/64** 通过（`test_aace_native_cycle.py` 22/22 0.11 s、`test_aace_preparation_check.py` 5/5 0.10 s、`test_aace_cycle_sdk.py` 3/3 0.16 s、`test_aace_cycle_hotspots.py` 7/7 0.11 s、`test_aace_bridge_witness.py` 7/7 0.11 s、`test_aace_aa.py` 5/5 0.08 s、`test_aace_aa_projects.py` 4/4 0.15 s、`test_aace_aa_stats.py` 5/5 0.04 s、`test_aace_aa_window.py` 6/6 0.06 s；所有单测均 <0.08 s ≤10 s）。`--suite baseline` 只读汇总 2.85 s 产出与 T-02 字节一致的报告（`1ccf73d0…`）；`aace-module-dependencies.py --check --check-m8-isolation` 3.82 s 通过（40/40 边、37 调用、0 违规）。Rust `gen-next` 与 `aace-prepare-aa2r`/`aace-mir-census` 自 `6923fc7eb2` 起无源码变动，复用 T-02 已验 11/12 通过（原条件忽略 1）。待 T-05 独立复审及 T-06 变基合入主线后统一执行冻结影响组并集 `cargo t ace-aac-gen1 ace-aac-bridge ace-aac-frontend ace-facade`（AC-05，当前检测到 `.wt/lang-1533` 占用测试槽，未抢跑）。

### 2026-12-31 · T-05 独立终审通过

`stage: review` · `PLAN-1520` · `plan_revision: 3` · `review_scope: final` · `outcome: pass` · `status: archived` · `next: merge`（T-06）。独立复审报告见 [plan-1520.md](../reviews/plan-1520.md)（专树纯文档提交 `2e009aeed608d35374061db53ba903f9f3429a64`），冻结基线 `base=0a8f688635`、`impl_commit=0b9cc3f8da1239f783df144cfa283d4bad9db6f6`、`reviewed_commit=eb24cf848b2523ac370305105f2f18f661a575ad`，同组只读依赖 `auto-parser@58dfaa8437`、`auto-down@ec81459e1b`。已在 `$P/review` 独立重建 V-01（`replay` 8.896 s、`recovery` 3.199 s）与 V-02（`prepare` 0.332 s + 11 项子进程负控、`aace_preparation_check` 1.639 s、`baseline` 2.159 s，产物逐字节一致），复核 V-03 热点清点（`c897cb1ef32f…`，同块同视图重复 0，交 1491 零条规则）与阶段上界，并独立遍历 `aa02` 全部 17 对 / 34 臂盘上收据（`check_arm` 11.667 s）、重算 18 项指标（0 偏差，0 排除，9,904 次采样与 4,775 条外部观测完整保留）及通过 10 项身份/统计负控。9 份 Python 单测 64/64（最慢 0.054 s）与 Rust `gen-next` 单测 11/12（1 原条件忽略，新增最慢 3.311 s）均满足 ≤10 s 与零隐式构建纪律；依赖与 M8 隔离检查 2.782 s 零违规。确认无公开规范变更（`supersedes_spec_components: []`、`new_spec_components: []`、`touched_goals: []`），`D-1520-01` 维持开放。移交 T-06 执行变基（解 `gen-next.rs` 与 1526 冲突）、冻结影响组并集 `cargo t ace-aac-gen1 ace-aac-bridge ace-aac-frontend ace-facade`、周期全量回归到期核对、路线/报告更新及归档清理。

### 2026-12-31 · T-06 交付合入、报告与归档对账

`stage: merge` · `PLAN-1520` · `plan_revision: 3` · `outcome: pass` · `status: archived`。

- **变基与快进落地（`landed`）：** 专树 `plan-1520-dev`（原 T-05 终审头 `2e009aeed6`，实现冻结 `0b9cc3f8da`，文档头 `eb24cf848b`）变基至 `master@e665cbe74c` 得 `39061d2155`（解 `tests/aac-gen1/src/bin/gen-next.rs` 与 1526 `--recovery-seed` 并存冲突并增互斥校验，`range-diff` 等价）；随后仅顺过纯文档提交 `bf110fcb6d`（1533/1535 计划簿记）变基至 `8f984d6805`（相对 `39061d2155` 代码零差异），以 `git merge --ff-only` 落地 `master@8f984d6805`。变基前后 `.wt/lang-1520` 符号链接检查均为 0。
- **合并门禁与冻结影响组并集（`39061d2155`）：** 等待 `.wt/lang-1533` 约 180 s 后见其持续多轮单线程矩阵回放（无固定组锁），按 20 核用户裁定在独立核 `cpu15-18`（随后不限 4 核补跑前置制备及前端全组）执行全部合并检查，保留全部首败与制备阶段用时：
  - `m8-aace-cli` + `gen-next` + `aace-prepare-aa2r` + `aace-mir-census` 构建与 `gen-next` 单测（50.25 s 含编译，测试执行 3.40 s）：**12/13 通过**（1 原条件忽略，含 1526 恢复负控与 1520 全部 5 项实验用例）；`aace-module-dependencies.py --check --check-m8-isolation` **通过**（2.81 s，lock `4b2c13cc23f5`，40/40 边、0 违规）；9 套本案 Python 单测 **64/64 通过**（单项 <0.07 s）；`--suite baseline` 对变基后新 `Cargo.lock` 正确触发漂移拒绝。
  - 四组联备（152.89 s）在 `ace-facade` 的 `collections-runtime` 处因 `toolchains.json` 要求 Windows `ace_collections_runtime.lib` 返回 exit 2（保留原记录，不充 pass）；以 Linux `libace_collections_runtime.a` 直接回放已归档 `archive-3.tar.zst`（19.09 s / 12.738 s）：**136/142 通过**、5 跳过、6 失败均为宿主机 Win32/node/python 缺项，0 回归。
  - 显式制备 `prepare-gen1`（Spark compile-only，152.31 s）与全部 8 份 `m4-generated-replay` 回放包（68.20 + 25.35 + 28.67 s）后执行 `cargo t`：`ace-aac-bridge` **13/13 通过**、`ace-aac-frontend` **167/167 通过**（3 原条件未选，两组合计 47.05 s 驱动 / 47.39 s 墙钟，全部 100% 绿）；`ace-aac-gen1` **84/88 通过**（13 原条件跳过，10.77 s），仅 4 项 `m7_c1_three_gen_certification` 按 fail-closed 要求独立 `$P/m7-c1` M7 三代目录（不借用外案目录，原样登记）。
- **规范、报告、路线与归档（`canonical_verified` / `archived`）：** 无公开规范增量（`supersedes_spec_components: []`、`new_spec_components: []`、`touched_goals: []`），未写 `specs.json`。已落盘 [交付报告](../../reports/plan-1520.md)、更新 [专项路线 §2/§4](../../design/strategy/v06-ace-performance-roadmap.md) 及指南归档链接，将本计划 `git mv` 归档至 `docs/plans/archive/1520-aace-native-baseline.md`。
- **整十批量回归到期核对：** `docs/plans/.last-batch-regression.json` 当前 `covered_commit=d8acc90657`（1490 批次已覆）。本案（1520）交付触发整十 `cargo t all` 到期条件；因主检出存在用户明确保留的未提交本地修改（`crates/auto-ape/*` 与 `time_shims.rs`，无 stash 授权），本案整十 `cargo t all` 维持 `NOT_RUN` 待主检出满足干净条件后由批量回归负责人单实例补跑，不得用本案定向组抵扣，亦不推进 `covered_commit`。
- **守卫清理（`cleaned`）：** 核查 `.wt/lang-1520/{auto-lang,auto-parser,auto-down}` 与 `~/autostack/plan-artifacts/plan-1520` 符号链接均为 0、无活动进程引用、全部提交已并入 `master@8f984d6805`（归档提交 `af8602274f`）后，已安全移除三仓工作树、删除分支 `plan-1520-dev`、移除空组目录 `.wt/lang-1520`，并整目录回收 `~/autostack/plan-artifacts/plan-1520`（23,097 文件、8.2 GiB，无遗漏散落目录），刷新 `.retention/policy.json`（SHA-256 `78a0621fc6b6…`）。定版文档 SHA-256：`docs/reports/plan-1520.md` `feb1b5d13c0a…`、`docs/reviews/plan-1520.md` `c126f81e36c9…`、`docs/guides/aace-native-cycle.md` `d9188102fc5d…`。

## 10. 待澄清事项

**V-02 后代制备条件（r2）与 V-04 绑核 A/A 窗口（r3）均已确认。** 保留 r1 900 s 三次超时与 r2 3600 s 独立制备边界，不将独立制备计作 900 s 通路。额外文本工程 D-1520-01 的产品修复归 CLI、Bridge 负责人，维持开放。
