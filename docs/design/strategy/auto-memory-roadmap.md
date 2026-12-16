# Auto 内存安全与确定性回收长期路线

更新于 2026-12-16 · auto-lang 维护 · [语言设计](../04-memory-ownership.md) · [GOAL-001](../../specs/goals.md) · [v0.6](../../roadmap-v0.6.md) · [远期候选](../../roadmap-future.md)

这份路线跨版本跟踪 Auto 程序的所有权、使用有效期、回收时机和成本。每个阶段在这里维护一条进度记录。设计取舍归 Design 04，当前行为归模块规范，执行记录归对应计划。版本路线只引用本表。

## 当前进度

| 阶段 | 状态及责任 | 交付条件 | 依赖与交接 |
|---|---|---|---|
| 既有机制 | 已验证（Windows x64 固定组 + 定向套件）。共享检查、AV、AC 与 ABI 各自负责已交语义 | 保留合法程序、明确拒绝、实际释放和受限范围四类证据 | [旧引擎 667](../../plans/reports/667-memory-safety-evidence.md)提供要求，ACE 采用独立实现。见下方基线 |
| P0 普通源码验收 | **已覆盖（Windows x64，[PLAN-1338](../../plans/archive/1338-ace-memory-safety-acceptance.md) 已归档）** · AV `v01`–`v04` + AC `v01`–`v04` + 对账 `aggregates_t01_probe.rs` | 跨模块显式 List 移动（`use ...take_sum`）、分支/循环/try-catch-finally 与重初始化、postfix `.mut` 重借/`mut-conflict`、AV/AC 同源正反例 | 已交 [language-parity.md](../../specs/auto-av/language-parity.md)（SD-02）；公共语料基面承接 [PLAN-1352](../../plans/archive/1352-m3-language-feature-matrix.md)/[PLAN-1353](../../plans/archive/1353-m3-aac-corpus-reconciliation.md)；Linux 腿待专用 Linux 环境 |
| P1 确定性回收 | **已覆盖（Windows x64，[PLAN-1338](../../plans/archive/1338-ace-memory-safety-acceptance.md) 已归档）** · AV/AC `v05`–`v07` + 7 项 `hosted.rs` + `ace-perf` `v08` | 非调度 AC 循环 O(1) 活跃上界、查询 0/1/100 纯读与 ON/OFF 等价、宿主代际切换与最后释放、110 次/1,100 轮与 200/1,000 轮持续零残留及观察日志上限具名拒绝 | 已交 [resource-lifecycle-observations.md](../../specs/auto-test-case/resource-lifecycle-observations.md)（SD-01）与 [native-async-scheduler.md](../../specs/auto-ac/native-async-scheduler.md)（SD-03）；持续用例已进 `ace-perf` |
| P2 语言与成本 | 候选，未立项，无版次承诺。语言设计维护者 | 在后续设计评审中选定可解释的来源推导、普通引用成本、受控更新与树形关系规则，明确有意共享边界 | 参考 P0/P1 的合法用法和拒绝原因。另行决定设计与实施，不作为 M3-A 阻塞 |

P0、P1 对接 M3-A 语言稳定化。若影响既有 M2 交付承诺，按原责任项回报并引用此处同一用例。当前范围只覆盖 ACE 共享层、AV、直接 AC 及相连宿主。其他后端和产品仍由各自计划验收，不变更现有发布条件。

**与 AMP 的关系。** [Design 79](../79-amp-unified-meta-programming.md#内存安全如何接入)讨论如何表达借用来源和回收义务。[AMP 验证试点](amp-roadmap.md)先检查纯函数，P0/P1 继续独立验收。P2 的规则及立项仍由本路线跟踪。

## 可复查基线

- **2026-11-19** · `b067fc0603`。嵌套 List 的已移动源读取在聚合入口受到拒绝。AC 调度循环两轮文本输出正确但退出 72，AV 同源退出 0。保留单轮文本和两轮整数对照。
- **2026-12-13** · `068b7251d8`，Windows x64。定向 296 项通过，其中包含上次 37 项。共享层 51、AV 177、AC 53、ABI 8、AAC 桥 7。原样重放两次，调度循环的 AC 退出码均恢复为 0，AV 两轮分配与释放各 4，最终存活 0。历史修复见 [1051](../../plans/archive/1051-aac-native-backend-and-cte-bridges.md)，[1086](../../plans/archive/1086-av-parity-borrows-moves-and-storage.md)已交付 AV 指定范围。该快照没有跑正式压力或 Linux，不能代替 1338 的新验收。
- **2026-12-16** · **PLAN-1338 专项验收**（基面 `62070b7b`，Windows x64，Linux/WSL 裁定排除）。AV `plan1338_memory_safety` 7/7、AC `plan1338_memory_safety` 6/6、`audit1035_res_01_move_then_read_rejects` 1/1、7 项现存定向套件（`sched_m2_1067` 30/30、`text_replacement` 14/14、`av_owned_r1_replay` 12/12、`plan1086_ownership` 10/10、`plan1087_errors` 6/6、`p1007_foreign_views` 7/7、`ffi_3a_general_callback_1309` 5/5）、`aac-bridge` `hosted.rs` 7/7、持续压力 `ace-perf` 2/2（AV 10 批全为 1,450 allocs；AC 10 批全为 970 events/峰值 4、200/1,000 轮峰值同为 1,303B 且零残留）及受影响固定组（8/9 首次全绿 + `ace-av` 2 项并行超时负载在隔离重放通过）全部验证完成。
- **对账已闭合（PLAN-1338）** · [D-962-C4](../../plans/KNOWN-DEBT-AND-RISKS.md) 已复验：`k.get(0)` 与 `k.get(1)` 均在 `aggregates`/普通入口报 `mir.use-after-move`，窄集合 `compile_collections_source` 对 `List<List<int>>.new()` 报 `source.list-value-context`，[aggregates_t01_probe.rs](../../../crates/av/tests/cases/aggregates_t01_probe.rs#L596) 已收紧为 `mir.use-after-move`；[1067 旧注释](../../../crates/native/tests/sched_m2_1067.rs#L457-L461) 已按 1051 收正；原生运行库告警已定位并在计划 §9 留档（`data-runtime/src/lib.rs:1175` 无用 `unsafe`、`collections-runtime/src/pio_sysx.rs:65` vs `pio_1147.rs:230` `GetSystemInfo` 重声明、`pio_1147.rs:24` `KIND_DIR` 未使用，均为零行为告警）。另发现 `scripts/fixed-tests.py:716` vs `1021` 对无 `target` 的 `case` 组缺 `AUTO_FIXED_CASE_PARENT` 及 `resource-915` 父侧缺 `clean_ledger_closes` 白名单两个既有测试工装问题，交各自 owner。

## 持续维护规则

1. 修改借用、移动、闭包、容器位置、退出清理、跨任务交接或宿主所有权的计划，在设计阶段标明受影响的行和已有保证。新增行为复用已有输入或增加最小可判别的用例。
2. 每次相关计划合入、复审结论变化或版本验收时更新受影响行。保留日期、代码提交、平台、入口、用例与证据出处、结论、责任方和下一步。计划归档时更新链接。旧快照保留原范围。
3. 结论分为**已覆盖、明确拒绝、确认缺陷、待验证**。明确拒绝需给出边界和诊断，缺陷需有预期、实际与复验条件。跳过、环境失败和缺少观察均保留待验证。已支持行为发生回退时，在对应行记录回退并链接修复计划，修复后用原输入和合法对照重新验证。
4. 分开报告活跃所有者、存活字节、分配器保留、进程峰值及最后持有者。RC 使用率、处理成本和无需手写生命周期的覆盖范围需独立测量。未作出的语言选择只在 [Design 04](../04-memory-ownership.md) 维护，不从历史比例估计推算承诺。
