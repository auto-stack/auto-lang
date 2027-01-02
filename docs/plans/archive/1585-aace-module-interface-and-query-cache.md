---
plan_id: PLAN-1585
status: archived
feature_name: aace-module-interface-and-query-cache
author: [Antigravity]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1
priority: P0
depends_on: [PLAN-1584]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-incremental-driver, auto-ac/aac-service-boundary]
current_step: 6
total_steps: 6
---

# [PLAN-1585] AACE L2 多级缓存接线：模块导出接口（A-06）与函数体级原子查询/分片 ABC 缓存

## 0. 变更摘要

**r1 编制完成（2027-01-01，回归 Design 40 多级原子增量体系第 2 层，接 PLAN-1584）。** 即使 L1 解析缓存（PLAN-1584）把 76 模块单文件改动的解析时间压至 `≤2 s`，当前 `aac` 的语义、HIR、MIR 与 ABC 编码仍将全部模块合并为单张全局表批处理（`desugar_source → binding → typecheck → core_hir → lower_base → encode_base_abc`，76 模块合计仍需 `~300 s`）。而 [aac/driver/query.at](../../aac/driver/query.at) 已实现完整的签名/函数体分离（`sig_axis`/`body_axis`）、正依赖读集（`pos_read_key`）、负依赖读集（`neg_read_key`）与邻域失效判定（`neighbour_decision`）。本案将 `aac` 拆分为 **Pass 1 模块导出接口摘要（Design 40 `A-06`）** 与 **Pass 2 函数体/模块原子查询与分片 ABC 编码（`A-07`/`A-08`/`A-09`）**，真正贯通 `query.at` 到生产编译路径，使单函数体编辑的语义+HIR+MIR+ABC 阶段压降至 **≤1 s**，同时与 M10 的 [PLAN-1578](1578-m10-target-cache.md) 共用同一套正负依赖与跨目标隔离底座。

## 1. 目标

1. **打破“全工程单表批处理”**：每个模块独立产出并缓存紧凑导出接口摘要（`sig_axis`），函数体检查、MIR 降级与 ABC 编码按模块/函数原子单位执行与缓存；
2. **精确失效与零级联**：
   - 只改函数体（公开签名未变）→ 下游调用方 **0 重算**，仅重编该改动函数/模块的分片并合成最终 ABC；
   - 改公开签名或新增同名定义（负依赖翻转）→ 仅精确重算 `pos_read_key`/`neg_read_key` 命中的受影响单元；
   - 改回历史内容（`A→B→A`）→ 零重算直接命中历史页；
3. **语义与产物严格等价**：任意编辑序列产出的最终 ABC 语义/诊断/执行结果与独立 `--no-cache` 冷建 100% 一致；76 模块单函数体编辑的语义+HIR+MIR+ABC 总耗时 **≤1 s**。

## 2. 架构方案

对齐 [Design 40 §3.2–3.3](../design/40-compiler-artifacts-and-cache-lifecycle.md) 的四种粒度与 `aac/driver/query.at`：
1. **Pass 1 · 模块导出接口摘要（`A-06` / `sig_axis`）**：
   - 按模块独立执行 `desugar` + 公开声明提取（`pub fn` 签名、类型定义、`enum`/`struct` 布局摘要、导出符号表与候选名集合指纹），计算稳定 `sig_axis`（不含函数体字节与无关注释/行号）；
   - 持久化至受管库；未改动模块零重算，直接加载导出摘要。
2. **Pass 2 · 函数体级原子查询（`A-07`/`A-08`）**：
   - 对每个待编译函数/模块，按 `query.at::fact_key(kind, logical, sig_axis, body_axis, caps)` 查受管库；
   - 绑定求解期真实读取的 `pos_read_key`（被调方 `sig_axis` 列表）、`neg_read_key`（未解析名集合）与布局/目标轴；
   - 调用 `query.at::reuse_decision` 与 `neighbour_decision`：命中（`0`）时跳过 `binding`/`typecheck`/`core_hir`/`lower_base`，直接复用受检函数 MIR 单元；未命中时仅对脏单元执行降级与 `verify_base_with_blame`，校验通过后原子写回受管库。
3. **分片 ABC 合成（`A-09`）**：
   - 为每个函数/模块缓存独立可重定位的 MIR/ABC 片段（保持现行 `ABC` 外部格式不变，仅在最终装配阶段将缓存片段与新编译片段按确定性顺序合并并重映射常量/符号表为标准 `ABC` 交给 `aac-bridge`）；
   - **保留原路对照**：支持 `--no-cache` 与整工程单表冷建路径，作为逐字节/逐语义等价的权威基准。
4. **与 M10 `PLAN-1578` 协同分工**：本案负责普通函数/类型/模块语义、HIR、MIR 与分片 ABC 的增量主路径接线；M10 `PLAN-1578` 在同一 `query.at` + `ManagedStore` 底座上扩展编译期冻结复合值、实例反射与生成项的增量缓存与跨目标 ABI 隔离。

## 3. 技术栈

Spark Linux ARM64、Auto `aac/driver/query.at`、`aac/store/store.at`、`aac/semantics/{desugar_source,binding,typecheck}.at`、`aac/hir/core_hir.at`、`aac/mir/{lower_base,base_abc}.at`，禁止引入 RACE 源码前端。

## 4. 需求分析与背景调查

[Design 40 §3.2–3.3](../design/40-compiler-artifacts-and-cache-lifecycle.md) · [Design 85 §2](../design/85-aace-native-optimization.md#mir) · [aac-incremental-driver.md](../specs/auto-ac/aac-incremental-driver.md) · [PLAN-1578](1578-m10-target-cache.md) · [PLAN-1584](1584-aace-incremental-parse-cache.md)。

- **现有基线**：
  - `aac/driver/query.at` 已交付 `fact_key`、`pos_read_key`、`neg_read_key`、`reuse_decision`、`neighbour_decision`、`counter_report`（`solver_runs,body_hits,body_misses,rejections`），并在 `tests/incremental/tests/real_flow.rs` 验证了 `main → a → b` 的单函数体改动仅重算 `b`（1 次求解、2 次命中）。
  - 真实 `aac/hir/core_hir.at:9184`（`checked_core_atom_with_foreign`）与 `aac/mir/base_abc.at:1193`（`encode_base_abc_with_foreign`）目前按整工程一次输出，尚未消费 `query.at` 的模块导出摘要与函数分片。
  - PLAN-1561 已在 `desugar_source.at` 建立了按模块 `[row_lo, row_hi)` 区间隔离，为本案按模块提取导出摘要扫清了第一道障碍。

## 5. 详细设计

1. **导出摘要最小闭包与稳定性**：
   - `sig_axis` 仅由模块公开声明的规范化结构（名称、参数类型、返回类型、字段/变体布局、可见性与泛型边界）派生；修改函数体或移动注释/空行不得改变 `sig_axis`；
   - 任何跨模块私有访问、导出名增删或布局变化必改变 `sig_axis` 或候选指纹，保证零漏失效。
2. **正负依赖真实采集**：
   - 在 `binding.at` / `typecheck.at` 解析标识符与调用目标时，由编译器真实记录每个 owner 实际读取的 `(callee, sig_axis)` 对（正依赖）和未解析查找名（负依赖），严禁手填或事后猜测依赖表；
   - 序列化后的函数 MIR 片段**不携带信任标记**，装载进入最终 ABC 合成前仍核对校验和、六轴身份、正负依赖与当前目标/能力集。
3. **错误隔离与冷建等价**：
   - 含绑定/类型/借用/HIR 验证错误的单元**零缓存写入**，错误诊断与精确源位置按原文完整输出，历史有效缓存不受破坏；
   - 合成出的最终 `ABC` 经 `aac-bridge` 校验与执行，结果与 `--no-cache` 冷建 100% 一致。
4. **冷建模块级并行扩展点**：Pass 1 汇总全部模块导出摘要后，Pass 2 各模块间只读导出摘要、彼此无写冲突，为后续多核并行冷编译预留天然切分点。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/aac-incremental-driver.md | 明确生产多模块编译采用 Pass 1 模块导出摘要（`A-06`）+ Pass 2 函数体正负依赖查询与分片 ABC 合成，绑定真实 `solver_runs/body_hits/body_misses` 计数 | 打通 `query.at` 从原语到生产多模块编译器的闭环 | AC-01、AC-02 |

## 6. 测试设计

全部待执行（在专树 `.wt/lang-1585/auto-lang` 冻结命令）。新单测 `≤10 s`。

| 用例 | 入口与反控 | 判定 |
|---|---|---|
| V-01 单函数体编辑、签名扩散与负依赖翻转 | 多模块工程（`main → a → b` + 独立旁支 `c`）及 76 模块 `s-project`：(1) 冷建；(2) 只改 `b` 函数体常量（42→43）；(3) 改回 42（`A→B→A`）；(4) 改 `b` 公开签名并同步改 `a`；(5) 新增曾触发负依赖的同名定义 | (2) 仅 `b` 重算（`body_misses=1`，`a`/`main`/`c` 命中）；(3) `body_misses=0` 全命中；(4) `b` 与 `a` 精确失效、`c` 仍命中；(5) 负依赖调用方精确失效；每步产出与 `--no-cache` 冷建行为与诊断 100% 一致 |
| V-02 错件、撤权、非法编辑与损坏负控 | (1) 投递类型/借用/未绑定错误；(2) 篡改磁盘导出摘要页或 MIR 分片页；(3) 切换 target/capability | (1) 零缓存写入、诊断首错精确、修复后恢复热命中；(2) 具名拒绝并隔离重建、下轮恢复命中；(3) 0 跨目标/跨权限误命中 |
| V-03 Spark `cpu15-18` 绑核计量 | Spark `cpu15-18` `--pinned-cores` 实测 76 模块单函数体编辑（含 L1+L2）与独立冷建对比 | 单函数体编辑的语义+HIR+MIR+ABC 总耗时 **≤1 s**；冷建无明显退化（`≤+5%` 额外元数据开销）；RSS `≤+5%` |

```bash
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
cargo test --offline --locked -p ace-aac-syntax-conformance -p ace-aac-gen1-conformance --lib
```

## 7. 验收标准

- **AC-01 · work**：完成 Pass 1 导出摘要 + Pass 2 函数体正负依赖查询与分片 ABC 合成，V-01 真实生产者计数与冷建等价 100% 通过。
- **AC-02 · work**：V-02 全部负控（错误零写入、坏页隔离、跨目标/权限拒绝）与 M8 隔离门禁（0 违规）通过。
- **AC-03 · work**：V-03 Spark `cpu15-18` 实测 76 模块单函数体编辑语义+HIR+MIR+ABC **≤1 s**，冷建与 RSS 受控。
- **AC-04 · review**：独立终审（核正负依赖完备性、防漏失效反例、合成 ABC 校验与原始计量密封），产出 `docs/reviews/plan-1585.md`（`verdict: pass`）。
- **AC-05 · merge**：合入 `master`，落 SD-01、发布报告、更新路线并完成守卫清理。

## 8. 执行步骤

确认后在 PLAN-1584 合入的 `master` 上建专树 `.wt/lang-1585/auto-lang`（分支 `plan-1585-dev`），唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1585`。

- [x] T-01 work · 审计 `desugar_source`/`binding`/`typecheck`/`core_hir`/`base_abc` 模块跨界状态，冻结 `A-06` 导出摘要格式与分片 ABC 合成协议，AC-01。
- [x] T-02 work · 实现 Pass 1 按模块导出摘要提取、持久缓存与 `sig_axis` 计算，AC-01。
- [x] T-03 work · 在 `binding`/`typecheck` 采集真实正负依赖读集，实现 Pass 2 函数体原子查询、分片 ABC 编码与合成，通过 V-01/V-02，AC-01/02。
- [x] T-04 work · 在 Spark `cpu15-18` 执行 V-03 绑核计量与 76 模块全量等价复验，AC-03。
- [x] T-05 review · 独立终审并提交 `docs/reviews/plan-1585.md`，AC-04。
- [x] T-06 merge · 合入 `master`、落 SD-01、发布报告、归档并守卫清理，AC-05。

## 9. 复审记录

- 2027-01-01 · `stage: new` · `PLAN-1585` · `plan_revision: 1` · `outcome: pass`（基于 Design 40、`aac/driver/query.at`、`core_hir.at`、`base_abc.at` 与 `PLAN-1578` 对齐关系编制）· `next: work`（待 PLAN-1584 完成并获用户授权启动）。
- 2027-01-02 · `stage: work` · `PLAN-1585 r1` · `executing` · T-01。承接 PLAN-1584 合入（`2fe4c3768d`），在 `master` 建立专树 `/home/zpm/autostack/.wt/lang-1585/auto-lang`（分支 `plan-1585-dev`）与唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1585`，开展 L2 模块导出接口（A-06）与函数体级原子查询/分片 ABC 缓存审计与设计。
- 2027-01-02 · `stage: review` · `PLAN-1585 r1` · Round 1 `needs_fix`（F-01/F-02/F-03 + N-01）→ 专树修复并重封 Spark `cpu15-18` 计量 → Round 2 **`verdict: pass`**（`reviewed_commit: fa8c2599266ac6d8b467d57fae031c0748679016`，`docs/reviews/plan-1585.md`）。
- 2027-01-02 · `stage: merge` · `PLAN-1585 r1` · `archived`（`master@0fe5032d96` ff-merge，落 `SD-01` 至 `docs/specs/auto-ac/aac-incremental-driver.md`，发布 `docs/reports/plan-1585.md`，更新路线并完成专树与材料守卫清理）。

## 10. 待澄清事项

T-01 须确认 `core_hir.at` 中全局字符串/记录常量序号的确定性重映射策略：分片 ABC 合成时，需确保不同增量编辑历史合成出的最终 ABC 逻辑语义完全等价，并核实常量序变更是否会引起下游 `PLAN-1486` 函数对象键的额外失效（目标：未改函数体对应的逻辑常量值不变时，函数对象键保持稳定）。
