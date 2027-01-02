---
plan_id: PLAN-1586
status: archived
feature_name: aace-resident-session-2s-turnaround
author: [Antigravity]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1
priority: P0
depends_on: [PLAN-1583, PLAN-1584, PLAN-1585, PLAN-1486]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-incremental-driver, auto-ac/mir-native-cache, auto-ac/aac-service-boundary]
current_step: 6
total_steps: 6
---

# [PLAN-1586] AACE 常驻编辑会话与四级缓存端到端贯通（恢复 `P90 ≤ 2000ms` 周转硬门）

## 0. 变更摘要

**r1 编制完成（2027-01-01，回归 Design 40 / PLAN-858 1～2 秒开发周转终极闭环）。** 在冷编减桩（PLAN-1583）、L1 文件级解析缓存（PLAN-1584）、L2 模块导出接口与函数体分片 ABC 缓存（PLAN-1585）与 L3 Bridge 函数级 ELF `.o` 缓存（PLAN-1486）全部就位后，单次编辑的剩余固定延迟来自进程冷启、重复反序列化生成前端/SDK 与跨进程重开初始化。本案将 [aac/driver/project_session.at](../../aac/driver/project_session.at)（PLAN-1458）与受管持久 `ManagedStore` 接入 `m8-aace-cli` / 宿主常驻编辑会话，贯通 **L1（文件 CST）→ L2（模块导出+函数 MIR/ABC）→ L3（Bridge 函数 `.o`）→ L4（LLD 链接与执行）** 全链路，在 Spark Linux ARM64 正式恢复并实证 [Design 40](../design/40-compiler-artifacts-and-cache-lifecycle.md) / [PLAN-858](../specs/auto-ac/mir-native-cache.md) 的 **`P90 ≤ 2000ms`**（1～2 秒出结果）开发周转硬门，并接入水位自动 GC 实现长期免手动 clean。

## 1. 目标

1. **端到端 1～2 秒周转硬门**：在 Spark Linux ARM64 真实多模块工程与大工程（含 76 模块规模）的常驻会话下，单函数体编辑（写入源码 → 增量编译 → Bridge 仅重发 1 函数 → LLD 链接 → 新 ELF 运行断言）**端到端 `P90 ≤ 2000ms`**；
2. **四级缓存统一可观测与事务一致性**：单次请求端到端输出真实分层计数（`L1 parse_hits/misses`、`L2 sig/body_hits/misses`、`L3 codegen_emit_units/obj_hits`、`L4 link_ms/run_ms`）；任何编译拒绝/取消/坏页均遵循单事务语义，零缓存污染、保留上一有效可运行快照；
3. **自动健康治理**：集成 `ManagedStore` 水位 GC 与 lease 保活（遵循 Design 40 §1），长期多轮编辑与 churn 后自动回收过期无根页，用户无需手动清理工程缓存目录。

## 2. 架构方案

1. **常驻编译会话宿主（`m8-aace-cli` 守护/会话模式 + `project_session.at`）**：
   - 在 `m8-aace-cli` 增加显式长驻会话入口（兼容既有单次 CLI 命令，不破坏任何脚本调用方）；
   - 会话启动时预加载已准入的锁定生成前端、受管库索引与常驻 `aac-bridge` worker，维护 `project_session.at` 的文档版本/打开纪元/代次提交与 hold 生命周期；
   - 跨进程重启后通过 `ManagedStore` 持久根零生产者冷恢复（仅读索引，不重编译）。
2. **L1 → L2 → L3 → L4 单事务贯通**：
   - 编辑到达 → `project_session.at` 核快照代次 → L1 仅重析改动文件（`PLAN-1584`）→ L2 判定导出签名未变则仅重算改动函数体并合成 ABC（`PLAN-1585`）→ L3 `aac-bridge` 仅对变动的 1 个函数运行 Cranelift 发射（`PLAN-1486`，未变函数直接复用已验 ELF `.o`）→ L4 LLD 原子链接并发布到独立输出副本 → 返回结果与真实分层账本；
   - 撤销回历史版本（`A→B→A`）：L1/L2/L3 全命中（`parse_misses=0, body_misses=0, codegen_emit_units=0`），仅执行 L4 链接与真实运行断言。
3. **统一水位 GC 与预算守卫**：
   - 遵循 [mir-native-cache.md](../specs/auto-ac/mir-native-cache.md) 资源口径与 Design 40 生命周期规则：活会话与当前交付物受 lease 保护，后台/空闲水位 GC 仅物理回收无根冷页，不删除用户交付物或破坏在途事务；内存峰值受控（配合 `PLAN-1488`）。

## 3. 技术栈

Spark Linux ARM64、Auto `aac/driver/{project_session,check_session,query}.at`、`aac/store/{store,frontend_cache}.at`、Rust `m8-aace-cli.rs`、`aac-bridge`、`ace-native`、`ManagedStore`、LLD，严禁回退 RACE。

## 4. 需求分析与背景调查

[Design 39](../design/39-ac-incremental-syntax-and-language-platform.md) · [Design 40](../design/40-compiler-artifacts-and-cache-lifecycle.md) · [mir-native-cache.md](../specs/auto-ac/mir-native-cache.md) · [aac-incremental-driver.md](../specs/auto-ac/aac-incremental-driver.md) · [专项路线](../design/strategy/v06-ace-performance-roadmap.md#order)。

- **历史参照与现状对照**：
  - 既有 RACE / Rust ACE 体系通过 `D828 + PLAN-818/858/1032/1390` 在 `crates/av` 与 `crates/native` 上实证了单函数体编辑 `P90 ≤ 2000ms` 硬门与 `A→B→A` `codegen_emit_units=0`。
  - AACE 在完成 `PLAN-1583`（冷编减桩）、`PLAN-1584`（L1 解析缓存）、`PLAN-1585`（L2 模块接口与函数体缓存）和 `PLAN-1486`（L3 Bridge 函数 `.o` 缓存）后，四层能力各自就位，唯缺常驻会话编排与端到端周转门禁收口。
- **前置依赖**：必须等待 `PLAN-1583`、`PLAN-1584`、`PLAN-1585` 与 `PLAN-1486` 全部合入 `master` 后启动；若 `PLAN-1488`/`1489` 已合入则一并验证。

## 5. 详细设计

1. **会话生命周期与取消/并发安全**：
   - 使用 `project_session.at` 现有 `open/submit/complete/cancel/hold/release/reset/close` 状态机，确保旧请求晚到、取消请求与错误编辑绝不覆盖当前已发布的良品快照；
   - 同进程多轮编辑间不泄露临时句柄或孤儿 worker 子进程。
2. **周转计时口径（对齐 PLAN-858）**：
   - 按 `N - floor(N/10)` 计算 P90，至少 10 轮连续真实编辑（不扣除解析、查询、Bridge、LLD 链接、父侧执行断言与 IPC 耗时）；
   - 分列报告五类真实操作：(a) 单函数体编辑（主门 `P90 ≤ 2000ms`）、(b) 撤销回历史 `A→B→A`（`codegen_emit_units=0`）、(c) 公开签名变更扩散、(d) 语法/类型错误拒绝（零缓存写入 + 精确首错）、(e) 跨进程重开首编与 `--no-cache` 强冷建。
3. **自动水位 GC 合同**：设定高/低水位阈值，512 轮 churn 压测下证明磁盘占用收敛至低水位且当前良品与历史可达热页完整无损。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/mir-native-cache.md | 将 `P90 ≤ 2000ms` 开发周转硬门与四级分层账本正式扩展至 AACE 常驻编辑会话路径 | 确认 AACE 端到端恢复 Design 40 / PLAN-858 周转能力 | AC-01、AC-03 |

## 6. 测试设计

全部待执行（在专树 `.wt/lang-1586/auto-lang` 冻结命令）。

| 用例 | 入口与反控 | 判定 |
|---|---|---|
| V-01 四级缓存贯通与真实账本 | 常驻会话编多模块用户工程与 76 模块 `s-project` 样本：冷建 → 单函数体编辑（42→43）→ 撤销（43→42）→ 跨进程重开 → 签名修改 → 强冷 | 编辑步 `parse_misses=1, body_misses=1, codegen_emit_units=1`；撤销步 `0/0/0`；重开步 `0/0/0`；所有步骤与独立 `--no-cache` 强冷运行结果 100% 一致；加禁调探针反控确认命中时真未调用解析器与 Cranelift |
| V-02 故障、拒绝、取消与水位 GC | (1) 连续注入语法/借用错误与中途取消；(2) 篡改 L1/L2/L3 任意一层磁盘页；(3) 512 轮编辑 churn 触发水位 GC | (1) 零缓存写入，旧良品仍可运行，修复后恢复秒级命中；(2) 损坏层具名拒绝并隔离重建，不误用坏件；(3) 磁盘收敛至低水位，活交付物与后续热命中完好 |
| V-03 Spark `cpu15-18` `P90 ≤ 2000ms` 正式门禁 | Spark `cpu15-18` `--pinned-cores` 执行 ≥10 轮交错编辑（含 D 日常多模块工程与 76 模块局部编辑） | 单函数体编辑端到端（写入→断言）**`P90 ≤ 2000ms`**，0 剔除，分层时间与内存峰值完整落盘密封 |

```bash
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
cargo test --offline --locked -p ace-aac-bridge -p ace-aac-gen1-conformance --lib
```

## 7. 验收标准

- **AC-01 · work**：常驻会话贯通 L1～L4，V-01 真实四级计数与禁调探针反控 100% 通过。
- **AC-02 · work**：V-02 拒绝零写入、跨层坏件恢复、取消隔离与 512 轮水位 GC 全绿，M8 隔离 0 违规。
- **AC-03 · work**：V-03 Spark `cpu15-18` 实证单函数体编辑端到端 **`P90 ≤ 2000ms`**（0 剔除、密封校验通过）。
- **AC-04 · review**：独立终审（零导入复算 P90 与全部四级命中计数、核坏件/GC 负控），产出 `docs/reviews/plan-1586.md`（`verdict: pass`）。
- **AC-05 · merge**：合入 `master`，落 SD-01、发布报告、更新 Design 85 与专项路线、归档并守卫清理。

## 8. 执行步骤

待 `PLAN-1583`、`1584`、`1585` 与 `1486` 全部合入后，从 `master` 建专树 `.wt/lang-1586/auto-lang`（分支 `plan-1586-dev`），唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1586`。

- [x] T-01 work · 审计常驻会话延迟分解（进程/IPC/L1/L2/L3/LLD/run），冻结会话协议与水位 GC 阈值，AC-01/03。
- [x] T-02 work · 实现 `m8-aace-cli` 常驻编辑会话与 `project_session.at` 接缝，贯通 L1→L2→L3→L4 单事务流与分层账本，AC-01。
- [x] T-03 work · 实现 `ManagedStore` 水位 GC 与跨层坏件隔离恢复，跑通 V-01/V-02，AC-01/02。
- [x] T-04 work · 在 Spark `cpu15-18` 执行 V-03 正式 `P90 ≤ 2000ms` 密封周转计量，AC-03。
- [x] T-05 review · 独立终审并提交 `docs/reviews/plan-1586.md`，AC-04。
- [x] T-06 merge · 合入 `master`、落 SD-01、发布报告、归档并守卫清理，AC-05。

## 9. 复审记录

- 2027-01-01 · `stage: new` · `PLAN-1586` · `plan_revision: 1` · `outcome: pass`（基于 Design 40、PLAN-858 周转口径与 `project_session.at`/`m8-aace-cli.rs` 审计编制）· `next: work`（待 `1583`/`1584`/`1585`/`1486` 全部合入并获用户授权启动）。
- 2027-01-02 · `stage: work` · `PLAN-1586 r1` · `executing` · T-01。承接 PLAN-1585 合入（`f893476286`），在 `master` 建立专树 `/home/zpm/autostack/.wt/lang-1586/auto-lang`（分支 `plan-1586-dev`）与唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1586`，开展常驻编辑会话延迟分解与四级缓存贯通设计。
- 2027-01-02 · `stage: review` · `PLAN-1586 r1` · Round 1 **`verdict: pass`**（`reviewed_commit: 83e1dd782ed618a641e48ce726e43d9c5111ca4f`，`docs/reviews/plan-1586.md`；独立复算 4 模块 `P90=46.99 ms` 与 81 模块 `s-project` `P90=1,469.70 ms ≤ 2000 ms` 并实测 10 组对抗探针全绿）。
- 2027-01-02 · `stage: merge` · `PLAN-1586 r1` · `archived`（`master@5a6803c52b` ff-merge，落 `SD-01` 至 `docs/specs/auto-ac/mir-native-cache.md`，更新 Design 85 与专项路线，发布 `docs/reports/plan-1586.md` 并完成专树与材料守卫清理）。

## 10. 待澄清事项

T-01 须实测 76 模块规模下 LLD 全量静态链接耗时：若 L4 链接本身在 76 模块大工程下超过 `800 ms` 导致挤压 `P90 ≤ 2000ms` 预算，须在 T-01 评估预归档未变模块静态库（`.a` 分组）或局部重链策略并修订 §5。
