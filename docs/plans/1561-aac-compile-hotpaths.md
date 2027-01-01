---
plan_id: PLAN-1561
status: executing
feature_name: aac-compile-hotpaths
author: [Antigravity]
created_at: 2027-01-01
updated_at: 2027-01-01
plan_revision: 1
priority: P0
depends_on: [PLAN-1520, PLAN-1521]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary]
current_step: 1
total_steps: 6
---

# [PLAN-1561] AAC 自编译热路径优化：脱糖行区间化、时钟节流与枚举预索引

## 0. 变更摘要

**r1 编制完成（2027-01-01，优先级 1，纯 `auto-lang` 仓）。** 基于 2027-01-01 Spark 完整 76 模块 AAC 自编译 100 Hz 采样画像（301.13 s、28,569 样本；另含原生 Cranelift 80 ms 小工程对照），直接消除 AAC Auto 源码中三处已定位的大占比算法/系统调用瓶颈：
1. `aac/semantics/desugar_source.at`（占总耗时 **35.22%**）：将 4 个按模块驱动及其下属 `*_mod` 全树扫描 `0..row_count(ast)` 改为先一次线性计算各模块边界 `[mod_start[sid], mod_end[sid])`，每模块仅扫自身区间；
2. `aac/semantics/binding.at::take_step` 与 `aac/semantics/domains/domains.at::take_step`（`clock_gettime` 占总耗时 **11.11%**，原生 Cranelift 小工程占 **29.0%**）：将每 1 步调用 `mono_ms()` 改为每 1,024 步（`remaining % 1024 == 0`）检查一次 `mono_ms() >= deadline`，保留零剩余步与超时硬拒绝；
3. `aac/hir/core_hir.at::enum_item_named`（占总耗时 **4.75%**，占 `core_hir` 近半）：在 `lower_core` 入口一次性收集全工程 `enum-item` 行号列表，替代每次枚举查名对全树 ~50 万行 AST 的线性扫描。

全部三项均为纯内部实现优化，**严格保持诊断、源码位置、受检 HIR、受检 MIR 与输出 ABC 逐字节一致**（零公开协议、零语言语义、零 RACE 改动）。

## 1. 目标

在保证全部语言语义、诊断位置、超时/燃料预算语义与输出 ABC 逐字节一致的前提下，将 Spark 上 AAC 全仓自编译与生成器/多模块工程编译时间显著压缩（预登记主指标：全仓自编译冷建或生成器编译墙钟 P50 下降 **≥15%** 且超 A/A 噪声底，进程树峰值 RSS 增幅 **≤+5%**，D 日常无退化）。

## 2. 架构方案

仅修改 AACE 的 Auto 编译器源码（`aac/semantics/desugar_source.at`、`aac/semantics/binding.at`、`aac/semantics/domains/domains.at`、`aac/hir/core_hir.at`），不改语法、不改 `auto-parser`、不改 Bridge/AR01/AQ01、不改 RACE。

- **机制 A（模块 AST 行区间索引）**：在 `desugar_source.at` 新增 O(N) 辅助 `collect_module_row_bounds(ast, mod_start, mod_end)`，单遍扫描 `0..row_count(ast)` 记录每个 `sid` 的最小行号 `mod_start[sid]` 与最大行号+1 `mod_end[sid]`（同时兼容假设非连续 `source_id`，因为各 `*_mod` 在 `[row_lo, row_hi)` 内仍保留 `source_id(ast, r) == sid` 守卫，保证访问的 AST 行集合与次序与原版 100% 相同）。覆盖 `desugar_array_and_slice`（含 `module_has_fixed_arr_violation`、`collect_slice_info`、`validate_slices_in_mod`、`desugar_arr_move_parens`、`desugar_arr_lits_and_types`、`rewrite_slice_*`）、`desugar_int_maps`（含 `module_has_dynamic_map_key` 及 `desugar_int_maps_mod` 内全部循环）、`desugar_null_sugar`（`collect_null_context`、`rewrite_null_exprs_mod`）、`desugar_default_args`（`desugar_default_args_mod`）以及 `desugar_b5b_sugar` 等按模块循环。
- **机制 B（时钟检查节流）**：在 `binding.at::take_step(fuel, deadline)` 与 `domains.at::take_step(fuel, deadline)` 中保持 `if (remaining <= 0) { return false }`，仅在 `(remaining % 1024) == 0`（或初始首步/每 1,024 步）调用 `mono_ms() >= deadline`；当调用方传入已过期 `deadline <= 0` 或 `deadline <= now` 时，需确保首个检查（如通过 `remaining % 1024 == 0` 或在 `deadline <= 0` 时立拒，或每 1024 步必检且初始 `fuel` 入口即触发一次）仍能及时触发预算超时，不破坏燃料/超时负控。
- **机制 C（枚举声明预索引）**：在 `core_hir.at::lower_core` 入口单遍扫描 `0..row_count(ast)` 收集全部 `kind_is(pg, ast, row, "enum-item")` 的行号到 `enum_rows: List<int>`，传入 `lower_expressions` → `enum_value` → `enum_member_named` → `enum_item_named`，改为仅遍历 `enum_rows`（几十项而非 50 万行）。

## 3. 技术栈

仅 `auto-lang` 仓，Spark Linux ARM64，Auto（`.at`）编译器源码、Rust 测试与既有 Python 绑核计量框架（复用 1520/1540/1521 的 `meter.py`、`aace_aa_window.py`、`aace_aa_stats.py`）。禁止改动 RACE。

## 4. 需求分析与背景调查

[Design 85](../design/85-aace-native-optimization.md) · [专项路线](../design/strategy/v06-ace-performance-roadmap.md#order) · [中端优化设计](../design/strategy/ace-middle-end-optimization.md#aac-hotpaths-2027) · [1520 报告](../reports/plan-1520.md) · [1540 报告](../reports/plan-1540.md) · [1521 报告](../reports/plan-1521.md)。

- **实测基面（`master@fa61fa904d`）**：2027-01-01 Spark 采样 `previous-ace.exe` 编译 76 模块 `s-project`（301.13 s、28,569 个 100 Hz 样本）及原生 Cranelift `aac1053-compile.exe` 编译 2 模块工程（80 ms）给出确凿归因：
  - `desugar_source.at` 含 128 处 `row_count(ast)` 循环与 52 处 `source_id(ast, ...)` 过滤，在 76 模块自编译上消耗 **35.22%（~106 s）**；
  - `binding.at:212` `mono_ms()` 系统调用消耗 **11.11%（~33.5 s）**（原生 Cranelift 小工程达 **29.0%**）；
  - `core_hir.at:5076` `enum_item_named` 全树扫消耗 **4.75%（~14.3 s）**。
- **并发归属核查**：主检出保留用户未提交 WIP（`crates/auto-ape/src/*`、`crates/auto-host-runtime/src/host_runtime/time_shims.rs`），本案不触碰任何上述文件；实施须在专树 `.wt/lang-1561/auto-lang`（分支 `plan-1561-dev`）进行。

## 5. 详细设计

1. **严格语义等价与燃料边界**：
   - `desugar_source.at` 的模块区间化只缩小遍历边界到 `[mod_start[sid], mod_end[sid])`；对 `take_step(fuel, deadline)` 原本在跳过非本模块行时消耗的无效 fuel，缩减后合法编译消耗更少 fuel（绝不比原版更早耗尽），而对真正触发 `fuel=1` 或极小燃料的测试仍按步扣减并准确返回 `bind_budget()`。
   - `take_step` 时钟节流：为确保极小 `deadline`（如 `deadline <= 0` 或测试传入过去时间戳）在首步即拦截而非等 1,024 步，采用 `if (deadline <= 0 || (remaining % 1024) == 0) { if (mono_ms() >= deadline) { return false } }`，且在每次 `take_step` 入口当步数计数器归零/整除 1,024 时（含首步若设偏移或 `remaining == initial_fuel`）必查一次；确保 1540/1520 既有燃料与超时负控全部 100% 通过。
   - `core_hir.at` 枚举预索引：`enum_rows` 严格按升序 `row = 0..row_count(ast)` 收集，与原 `enum_item_named` 返回首个匹配 `enum-item` 行号的语义 100% 等价；对无枚举工程 `enum_rows` 为空直接返回 `-1`。
2. **双代次真实验证（A = 未改 `master` 基线编译出的 `compiler-1`，B = 含 1561 修改经同种子编译出的 `compiler-1`）**：
   - 必须分别测量：(a) 用 **1561 改进后的原生 `compiler-1`（B）** 对比 **未改原生 `compiler-1`（A）** 编译多模块工程（D 日常 10 例）、生成器工程（M：`auto-parser-auto`）及全仓自举（B：`compiler-1` 编译 `compiler-2` / `boot-2`，或 1515 seed 对比经 A2R/直接 AC 同源编译出的 A vs B 编译器编译 `s-project`），证明生成的 **下一代 AACE 编译器本身** 真正大幅提速！
   - 校验所有上述负载下 **A 与 B 产出的 `s.abc` / 用户 ABC / 前端五件 / ELF 全部逐字节 SHA-256 一致**！
3. **不保留隐式开关，失败或未达标即回退**：若任一子项破坏逐字节 ABC 等价或未过主门槛，按 1540 纪律定位修复或剔除对应子项。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| — | none | — | 无公开规范变更；仅优化 AAC 内部编译算法，保持诊断、燃料/超时合同、ABC 与 ELF 逐字节等价 | 内部性能优化，不改变任何外部契约 | AC-01～AC-03 |

*(交付时更新 `docs/design/strategy/v06-ace-performance-roadmap.md`、`docs/design/strategy/ace-middle-end-optimization.md` 并产出 `docs/reports/plan-1561.md`。)*

## 6. 测试设计

全项待执行。所有新增单元测试单用例耗时须 `≤10.000 s` 且零隐式构建。

```bash
cargo test --offline --locked -p ace-aac-syntax-conformance --lib
cargo test --offline --locked -p ace-aac-gen1-conformance --lib
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
python3 -B scripts/test_aac_hotpaths.py
```

| 用例 | 判别方式 | 关联 |
|---|---|---|
| V-01 逐字节等价 | 用 A（原版 `compiler-1`）与 B（1561 `compiler-1`）分别编译：(1) D 10 例工程（含 array/slice、int-map、null-sugar、default-args、enum-value 正反例）；(2) `auto-parser-auto` 生成器工程；(3) 全仓 76 模块 `s-project`（Boot + Compiler）。要求全部 ABC SHA-256、前端五件、诊断阶段/代码/精确字节区间、退出码与零泄漏 **100% 逐字节一致** | AC-01 |
| V-02 边界与负控 | (1) 跨模块同名函数/数组/切片/int-map/null-sugar/default-args 混合项目，核模块区间隔离不串模块且不漏末行；(2) `enum_item_named` 含 0 个、1 个、多模块重名枚举的首匹配一致性与未知枚举回退 `-1`；(3) `take_step` 零燃料、`fuel=1`、已过期 `deadline`（`deadline <= 0` 与过去时间）均及时拒入返回 `bind_budget()`；(4) 故意损坏区间上界减 1 的负控测试须被单测捕获 | AC-01、AC-02 |
| V-03 绑核配对计量 | Spark `taskset -c 15-18`、`--pinned-cores`（保留默认严格模式，记录 `external_observations`），同提交同工具构建 A vs B 原生 `compiler-1` 并执行交错 AB/BA 配对：`M_AA` 10 + `M_AB` 10（`auto-parser-auto` 生成器编译，主指标）、`D_AA` 10 + `D_AB` 10（10 例日常编辑-构建-运行）、`B_AB` 6 对（原生 `compiler-1` 编译 `boot-2` 或全仓自举，实测冷建耗时及是否落入 900 s 内）。另跑无侵入采样画像复核三项热点占比确实大幅下降 | AC-03 |

## 7. 验收标准

- AC-01 · work　V-01 全部正反例（含脱糖语法专项、生成器与全仓 `s-project`）ABC、诊断位置与运行结果 100% 逐字节一致，零语义回归。
- AC-02 · work　V-02 全部边界与负控（跨模块边界、枚举首匹配、燃料/超时硬拒绝、越界负控）全部通过，模块依赖与 M8 隔离 0 违规。
- AC-03 · work　V-03 绑核配对 0 异常排除，主指标（`M_AB/aac` 与/或全仓自编译）P50 下降 **≥15%** 且显著超 A/A 噪声底，进程树峰值 RSS 增幅 **≤+5%**，D 日常无退化；采样画像确认三热点占比实降。
- AC-04 · review　独立终审复核代码等价性、边界负控、零导入重算全部配对事件链、零新增告警，产出 `docs/reviews/plan-1561.md`（`verdict: pass`）。
- AC-05 · merge　变基合入后复验受影响固定组并集，落地 `docs/reports/plan-1561.md`、更新路线与设计、归档并完成守卫清理。

## 8. 执行步骤

在 Spark 从已验 `master` 建 `/home/zpm/autostack/.wt/lang-1561/auto-lang`（分支 `plan-1561-dev`）及唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1561`（登记 `.retention/policy.json`）。

- [ ] T-01 work · 专树基线制备：核实 `desugar_source.at`、`binding.at`、`domains.at`、`core_hir.at` 全部调用点与 `fuel/deadline` 边界，构建原版基线 A（`compiler-1-A`）并锁定 V-01 对照 ABC 摘要，AC-01。
- [ ] T-02 work · 实施三项热路径优化：`desugar_source.at` 模块行区间化、`binding.at`/`domains.at` 时钟节流、`core_hir.at` 枚举预索引；构建候选 B（`compiler-1-B`），完成 V-01 逐字节等价与 V-02 边界负控（新增 `scripts/test_aac_hotpaths.py` 等单测 `≤10s`），AC-01、AC-02。
- [ ] T-03 work · 采样画像复核与 V-03 绑核配对计量：在 `cpu15-18` 执行 `M_AA`/`M_AB`、`D_AA`/`D_AB` 与全仓自举 `B_AB` 交错配对，验证封口与负控，补跑 100 Hz 采样对照三热点降幅，AC-03。
- [ ] T-04 review · 独立终审：复现 V-01/V-02、零导入重算 V-03 全部原始配对与封口、核零新增告警与依赖隔离，提交 `docs/reviews/plan-1561.md`，AC-04。
- [ ] T-05 merge · 变基复验受影响固定组并集、快进合入 `master`、发布 `docs/reports/plan-1561.md`、更新专项路线与中端设计并归档，AC-05。
- [ ] T-06 merge · 守卫清理 `.wt/lang-1561`、`plan-1561-dev` 与 `plan-artifacts/plan-1561`，刷新 `.retention/policy.json` 并落盘清理收据，AC-05。

## 9. 复审记录

2027-01-01 · `stage: new` · `PLAN-1561` · `plan_revision: 1` · `outcome: pass`（基于 `master@fa61fa904d` 与 2027-01-01 Spark 28,569 样本画像编制）· `next: work`。用户已口头确认按“优先级 1（1561）→ 优先级 2（1562）→ 原后端路线（1485～1522）”顺序推进。

### 2027-01-01 · 启动执行（T-01）

`stage: work` · `PLAN-1561` · `plan_revision: 1` · `executing` · T-01。用户通过 `/goal 完成计划1561，然后再完成计划1562` 授权端到端实施、绑核计量、独立终审、合入归档与守卫清理。专树 `/home/zpm/autostack/.wt/lang-1561/{auto-lang,auto-parser,auto-down}`（分支 `plan-1561-dev`），唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1561` 已在 `.retention/policy.json` 登记在途；主检出用户 WIP 全程保留不动。

## 10. 待澄清事项

无阻断项；若 T-01 核查发现 `desugar_source.at` 除 4 个外层按模块循环外还有 `desugar_b5b_sugar` 等同构 $O(M \cdot N)$ 循环，可在同一模块行区间索引机制内一并收口并经 V-01 逐字节验证。
