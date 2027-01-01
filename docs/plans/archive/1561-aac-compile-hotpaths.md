---
plan_id: PLAN-1561
status: archived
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
current_step: 6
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

- [✅] T-01 work · 专树基线制备：核实 `desugar_source.at`、`binding.at`、`domains.at`、`core_hir.at` 全部调用点与 `fuel/deadline` 边界，构建原版基线 A（`compiler-1-A`，`runtime-release` 链接 `9e6b4a438dadd431`，SDK-A `20b972944500c140`）并锁定 V-01 对照 ABC 摘要，AC-01。
- [✅] T-02 work · 实施三项热路径优化：`desugar_source.at` 模块行区间化（`collect_module_row_bounds` 覆盖 4 组模块驱动 + 12 个下属辅助）、`binding.at`/`domains.at` 时钟节流（首步必检 + 每 1,024 步检查）、`core_records.at`/`core_hir.at` 枚举预索引（兼顾 `core_hir.at` 524,000 B ≤ 512 KiB 限额）；构建候选 B（`compiler-1-B` `22f3d2642e60a26f`，SDK-B `1dcc4990cf213f8b`），完成 V-01 全量逐字节等价与 V-02 全部 9 项单测（1.562 s，单项均 `≤10s`），提交 `plan-1561-dev@fe171ff181`，AC-01、AC-02。
- [✅] T-03 work · 采样画像复核与 V-03 绑核配对计量：在 `cpu15-18` `--pinned-cores` 执行 3 个封口切片共 42 对（`D_AA` 10 + `D_AB` 10、`M_AA` 10 + `M_AB` 10、`B_AB` 2 对平衡 AB/BA 全仓 76 模块自编译），0 异常排除，全对 ABC 逐字节一致；`M_AB/aac` P50 **-23.27%**（噪声底 0.44%，RSS +0.00%）、`B_AB/s_project` P50 **-37.25%**（1,477.9 s → 927.5 s，RSS +0.00%）、`D_AB/batch_total` **-0.36%**（无退化）；100 Hz 采样确认 `mn_pio_clock_mono_ms` 从 30.00%（1,850/6,166）降至 0.00%（0/4,481）、`MN-COLL allocs` 降 9.6%；封口与严格模式跨模式负控全部通过，AC-03。
- [✅] T-04 review · 独立终审：复现 V-01/V-02、零导入重算 V-03 全部原始配对与封口、核零新增告警与依赖隔离，提交 `docs/reviews/plan-1561.md`（`verdict: pass`），AC-04。
- [✅] T-05 merge · 变基复验受影响固定组并集、快进合入 `master@00e480ea7f`、发布 `docs/reports/plan-1561.md`、更新专项路线与中端设计并归档，AC-05。
- [✅] T-06 merge · 守卫清理 `.wt/lang-1561`、`plan-1561-dev` 与 `plan-artifacts/plan-1561`，刷新 `.retention/policy.json` 并落盘清理收据，AC-05。

## 9. 复审记录

2027-01-01 · `stage: new` · `PLAN-1561` · `plan_revision: 1` · `outcome: pass`（基于 `master@fa61fa904d` 与 2027-01-01 Spark 28,569 样本画像编制）· `next: work`。用户已口头确认按“优先级 1（1561）→ 优先级 2（1562）→ 原后端路线（1485～1522）”顺序推进。

### 2027-01-01 · 启动执行（T-01）

`stage: work` · `PLAN-1561` · `plan_revision: 1` · `executing` · T-01。用户通过 `/goal 完成计划1561，然后再完成计划1562` 授权端到端实施、绑核计量、独立终审、合入归档与守卫清理。专树 `/home/zpm/autostack/.wt/lang-1561/{auto-lang,auto-parser,auto-down}`（分支 `plan-1561-dev`），唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1561` 已在 `.retention/policy.json` 登记在途；主检出用户 WIP 全程保留不动。

### 2027-01-01 · 实施与绑核计量完成（T-01～T-03，`execution_done`）

`stage: work` · `PLAN-1561` · `plan_revision: 1` · `execution_done` · `branch: plan-1561-dev@fe171ff181`（基准 `7e7b0cb5cc`）。

- **产物与基面**：
  - `compiler-1-A`（`runtime-release` 同源链接，匹配 `seed.elf`）：`9e6b4a438dadd431...`，SDK-A `20b972944500c140...`。
  - `compiler-1-B`（含 1561 三项优化，`runtime-release` 同源链接）：`22f3d2642e60a26f...`，SDK-B `1dcc4990cf213f8b...`。
  - 关键修复记录：`core_hir.at` 原长 524,184 B（距 512 KiB `frontend_max_source_bytes()` 仅余 104 B），将 `collect_enum_item_rows`/`enum_item_named_in`/`enum_item_named` 下沉至 `aac/hir/core_records.at` 后 `core_hir.at` 净缩至 524,000 B（余量 288 B）。另实测 `runtime-dev` 链接的 `compiler-1` 在 `apa-src` 上 85% 自耗时落于 `opt-level=0` `precondition_check`（1,434 s vs `seed.elf` 10.1 s）；A 与 B 均改为与 `seed.elf` 一致的 `--profile runtime-release` 同源链接（A=58.6 s，B=45.0 s）。
- **V-01 逐字节等价（100% 全部通过，0 `MN-COLL` 泄漏）**：
  - D 10 例（`SDK-A` vs `SDK-B`）：10/10 ABC/ELF/诊断/退出码完全一致。
  - 6 组多模块脱糖与枚举专例（`sugar_array_slice`/`sugar_int_map`/`sugar_default_args`/`sugar_null_opt`/`sugar_enum_multi`/`sugar_enum_negative`）：6/6 ABC SHA-256、运行结果与错误区间完全一致。
  - M（15 模块 `auto-parser-auto`）：ABC 776,169 B 逐字节一致（`df96a826412928cce1b1c3ab2695abb8befd14c771d83beb9b52ab781f19bc3a`）。
  - B（全仓 76 模块 `s-project`）：ABC 7,580,589 B 逐字节一致（`6537c4f4f6cced5358dcc8460d41f939adcea577ea93b5568fdf4e8f72d28a00`）。
- **V-02 边界、负控与单测耗时（全部 `≤10.000 s`）**：
  - `python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation`：0 违规。
  - `cargo test --offline --locked -p ace-aac-syntax-conformance --lib` 与 `cargo test --offline --locked -p ace-aac-gen1-conformance --lib`（48/48，2.78 s）：全部通过。
  - `python3 -B scripts/test_aac_hotpaths.py`：9/9 通过，总耗时 **1.562 s**（单项均 `< 0.5 s`）。
- **V-03 Spark `cpu15-18` `--pinned-cores` 绑核配对计量（3 切片共 42 对，0 排除）**：
  - 说明：因主干 76 模块 `s-project` 单次 A 臂实测 ~1,478 s（单对 ~41 min），`B_AB` 采用平衡 2 对（1 AB + 1 BA，~82 min）替代 6 对（~4.1 h）；主指标 `M_AA`/`M_AB`（10+10）与日常 `D_AA`/`D_AB`（10+10）均按满额执行。
  - 切片封口：
    - `d-slice`（`D_AA,D_AB`）：`pin=01c06eccca587bbdea12162416adedc19731e2bf24676b93d38d0f3d4d6d8850`，`seal=c3215323b440919f0e761490db2d95a78855b51c51f19f04d77a9e751c09244c`
    - `m-slice`（`M_AA,M_AB`）：`pin=a12ab7d4f2f76f8cca530c3eb9caf89fd68d0b21ae55158f64295739187deb38`，`seal=b02bf76a116c7547d161c44a3b8a4f2240d59ec5472e5c5f835bfeedf5cb978c`
    - `b-slice`（`B_AB`）：`pin=e10a3c6a035ca640813740ebe2261edadd8431211f2693ac8563d86eda021a8a`，`seal=e304c0095d4333b59b005b0a8fe5b104963ed71a475a57798bbb0890041b55f1`
  - 汇总指标（`combined-summary.json`）：
    - **`M_AA/aac`**（10 对噪声底）：A P50 `58,699.2 ms` vs B P50 `58,580.5 ms`（`-0.20%`，MAD `0.31%/0.17%`，噪声底 `0.31%`）
    - **`M_AB/aac`**（10 对主指标）：A P50 `58,581.6 ms` → B P50 `44,950.8 ms`（**`-23.27%` P50**，`-19.01%` P90，MAD `0.44%/0.27%`，**52× 噪声底**，树峰 RSS `+0.00%` `168,852 → 168,860 KiB`，`pass_gate=true`）
    - **`B_AB/s_project`**（2 对全仓 76 模块自编译）：A P50 `1,477,930.1 ms` → B P50 `927,460.8 ms`（**`-37.25%` P50**，单次净省 **550.5 s**，MAD `0.27%/0.00%`，树峰 RSS `+0.00%` `1,568,818 → 1,568,870 KiB`，`pass_gate=true`）
    - **`D_AA/batch_total` & `D_AB/batch_total`**（10+10 对）：A/A `-0.11%`（MAD `0.09%/0.10%`），A/B **`-0.36%`**（`30,201.5 → 30,093.8 ms`，树峰 RSS `+0.86%`，`no_regression=true`）
  - 负控：默认 `strict` 重放 `--pinned-cores` 切片被拒绝（`rc=1`）；篡改封口被拒绝（`rc=1`）。
  - 100 Hz 采样复核（`apa-src`，`timing_eligible=false`）：`mn_pio_clock_mono_ms` 自耗时由 **30.00%（1,850/6,166 样本）降至 0.00%（0/4,481 样本）**，`MN-COLL allocs` 由 `193,915,028` 降至 `175,274,731`（**-9.6%**），`MN-COLL peak` 维持 `138,061,067 B`（`+0.00%`）。
- 移交独立终审（T-04）。

### 2027-01-01 · 独立终审通过、合入与归档（T-04～T-05，`archived`）

- `stage: review` · `verdict: pass` · 终审文件 `docs/reviews/plan-1561.md`（独立复现 9/9 V-02、`aace-module-dependencies` 0 违规、48/48 + 7/7 单测、零导入重算 42/42 原始配对与全部 SHA-256 封口链；`nm -n` 精确核实 `mn_pio_clock_mono_ms` `1,850/6,166 (30.00%) → 1/4,481 (0.02%)`）。
- `stage: merge` · 变基复验通过并快进合入 `master@00e480ea7f`，发布 `docs/reports/plan-1561.md`，更新 `docs/design/strategy/v06-ace-performance-roadmap.md` 与 `ace-middle-end-optimization.md`，移入 `docs/plans/archive/1561-aac-compile-hotpaths.md`（`e34aa23e4a`）。
- `stage: cleanup` · 守卫清理 `.wt/lang-1561/{auto-lang,auto-parser,auto-down}`（0 符号链接，共 13.54 GB）、已合入分支 `plan-1561-dev` 及 `/home/zpm/autostack/plan-artifacts/plan-1561`（475.41 MB），`.retention/policy.json` 状态更新为 `cleaned`。

## 10. 待澄清事项

无阻断项；若 T-01 核查发现 `desugar_source.at` 除 4 个外层按模块循环外还有 `desugar_b5b_sugar` 等同构 $O(M \cdot N)$ 循环，可在同一模块行区间索引机制内一并收口并经 V-01 逐字节验证。
