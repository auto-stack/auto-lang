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
current_step: 0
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

以下均待执行。参照 [SDK 制备](../guides/m8-aace-cli-and-sdk.md)与 [M8 恢复](../guides/m8-candidate-signoff-checklist.md)重建全套工具，显式传 `--aac --bridge --aav --aa2r --auto-parser-auto --runtime-dir` 的本案绝对路径。T-02 提供 baseline 套件和目录检查，T-03 补采样与统计，保留完整命令。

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

- [ ] T-01 work · 接 1483、1490。核 §4 入口、实交结论与源闭包，冻结 V-01～04 表、预算和工具，AC-01～03。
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

## 10. 待澄清事项

T-01 由计量负责人锁定实际种子与输入。若缺少可验证的过渡链、真正的 hosted 样本或稳定窗口，保留缺口并补齐才交付。
