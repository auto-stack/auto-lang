---
plan_id: PLAN-1584
status: completed
feature_name: aace-incremental-parse-cache
author: [Antigravity]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1
priority: P0
depends_on: [PLAN-1562]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-incremental-driver, auto-ac/aac-service-boundary]
current_step: 6
total_steps: 6
---

# [PLAN-1584] AACE L1 多级缓存接线：文件级持久化解析缓存与 `ManagedStore` 接入

## 0. 变更摘要

**r1 编制完成（2027-01-01，回归 Design 40 多级原子增量体系第 1 层）。** 经源码审计确认：AACE 已具备六轴生成前端解析缓存原语（`aac/store/frontend_cache.at`，PLAN-1444）与增量词法门禁（`aac/syntax/syntax_incremental.at`，PLAN-1426），但生产主路径 `aac/source/source_catalog.at::catalog_project` 与 `catalog_observe_project` 每次仍串行全量调用 `frontend_parse_profile_source` 重解析全部源文件，且 `crates/auto-lang-ace-host/examples/m8-aace-cli.rs:2272` 每次只建 `new_scratch_dir` 临时工作目录。PLAN-1562 后 76 模块纯解析仍需 `343.77 s`（占整编 53%）。本案把持久化受管库（`ManagedStore` + 隔离 `AaceCacheNamespace`）与文件级解析/AST 缓存正式接到 `m8-aace-cli` 和 `catalog_project`，并支持冷建多核文件级并行解析，使单文件编辑时的解析阶段由 `343.8 s` 压降至 **≤2 s**。

## 1. 目标

1. **热编解析近零开销**：76 模块工程仅修改 1 个 `.at` 文件时，其余 75 个模块直接命中持久化文件级解析缓存（`producer_calls = 1` 而非 `76`），解析总耗时由 `343.8 s` 降至 **≤2 s**（冷建等价，生成 `project_ast` 与 `ABC` 100% 逐字节一致）；
2. **受管持久存储接线**：`m8-aace-cli` 真正复用与 RACE 严格隔离的持久化 `ManagedStore`（而非每轮 `new_scratch_dir`），支持 `--no-cache` 强冷建、坏页自动隔离重建与原子可见发布；
3. **无依赖文件并行冷解析（可选扩展，T-04 独立实测）**：冷建时多文件无数据依赖，经有界宿主并发调度加速冷解析。

## 2. 架构方案

严格复用 [Design 40](../design/40-compiler-artifacts-and-cache-lifecycle.md) 与 [aac-incremental-driver.md](../specs/auto-ac/aac-incremental-driver.md) 既有契约，不另造第三套缓存格式：
1. **宿主受管持久库入口（`m8-aace-cli.rs` + `auto-host-runtime`）**：保留 `AaceCacheNamespace` 与 RACE 物理隔离不变，将单次 `scratch` 与受管持久根 `store/` 分离；新增 `--no-cache` 强冷开关（默认允许显式持久化缓存，强冷零读取零写入）。宿主仅承担按内容键物理读写受管库与原子提交，**全部身份派生、准入与写回决策归 Auto 侧**。
2. **单文件解析产物页（扩展 `aac/store/frontend_cache.at`）**：在既有 `ac1444-cst/1` 六轴生成前端身份键（`schema/profile/overlay_order/dialect_map/generator/artifact_digest` + `build_key` + `file_blake3`）下，记录单文件归一化 `ast`（stride 行）与提取出的相对导入行及格式捕获（不含全局 `byte_base`/`row_base` 偏移，使缓存项完全与工程文件顺序及路径解耦！）。
3. **接入 `source_catalog.at::catalog_project` 与 `catalog_observe_project`**：
   - 在 `L566-637` 逐文件循环中，读取文件字节后先算 `blake3` 与六轴记录键，查受管库并经 `frontend_cache_admit_*` 复核六轴身份、构建轴、完整性与覆盖率；
   - **命中**：零调用 `frontend_parse_profile_source`，按当次 `byte_base`/`row_base` 线性重定位后拼入 `project_src`/`project_ast`/`import_rows`；
   - **未命中或被拒**：调用原 `frontend_parse_profile_source`，校验通过且零语法错误时经 `publish_guarded_code` 原子写回受管库；含语法错误/硬失败的文件**零缓存写入**（遵循 PLAN-911 源码拒绝不污染缓存原则）。
   - 记录真实生产者计数（`parse_hits`、`parse_misses`、`parse_rejections`）供独立核验。
4. **冷建有界并行解析**：当单次构建存在多个未命中文件且宿主允许有界并发时，按文件独立解析并按 inventory 原序确定性装配，保证冷建 `project_ast` 与串行 100% 逐字节一致。

## 3. 技术栈

Spark Linux ARM64、Auto `aac/source/source_catalog.at`、`aac/store/frontend_cache.at`、Rust `m8-aace-cli.rs`、`auto-host-runtime`、`ace_artifacts::store::ManagedStore`，禁止引入 RACE 源码前端或跨越 M8 隔离边界。

## 4. 需求分析与背景调查

[Design 39](../design/39-ac-incremental-syntax-and-language-platform.md) · [Design 40 §3.2-3.3](../design/40-compiler-artifacts-and-cache-lifecycle.md) · [Design 85](../design/85-aace-native-optimization.md) · [aac-incremental-driver.md](../specs/auto-ac/aac-incremental-driver.md) · [专项路线](../design/strategy/v06-ace-performance-roadmap.md#order)。

- **现有断口实证**：
  - `aac/store/frontend_cache.at` 已完整实现 `ac1444-cst/1` 键派生、11 类具名拒绝码与写回守卫，并在 `tests/aac-syntax/examples/m5-frontend-cache.rs` 通过 V-01～V-03，但**从未被 `source_catalog.at::catalog_project` 调用**。
  - `aac/source/source_catalog.at:578-636` 逐文件解析后仅依赖单文件自身字节 `src` 和 `profile`/`pg`，`append_project_source` 才加上全局 `byte_base`/`row_base`——天然具备零耦合文件级可缓存边界。
  - `m8-aace-cli.rs:2272` 当前对每个命令调用 `new_scratch_dir(&cache_ns.cache_dir, ...)`，跨请求未持久复用任何解析产物。
- **并发与边界**：不改动 RACE 默认缓存；与 M10 `PLAN-1578` 共享同一套 `store.at` 身份与损坏恢复规则，不产生写入冲突。

## 5. 详细设计

1. **零偏移污染的文件页格式**：单文件缓存载荷仅存文件相对 `ast` 行与导入表，重定位（加 `byte_base`、`row_base`、赋予当次 `source_id`）在装载进入 `project_ast` 时执行。修改工程中其他文件或调整 inventory 顺序时，未改动文件的缓存页依然 100% 命中。
2. **Fail-closed 准入与坏件恢复**：
   - 切换生成前端六轴、升级 `aace_gen_parser.at`（如 1562）、切换 `profile`/`target`/工具版本或文件改动任意 1 字节，必产生不同键或具名拒绝（码 `3/8/9`），绝不复用旧 AST；
   - 磁盘页截断/篡改触发 `ChunkAddressMismatch` 或校验和拒绝（码 `2`），自动隔离坏页并冷析重建，下次重开恢复热命中；
   - 语法错误文件（`status == -7` 或 `diag_count > 0`）**零写入**，旧良品不受影响。
3. **跨进程并发安全与有界容量**：沿用 `ManagedStore` 临时文件 + 原子 `rename` 与同键异载荷 `Conflict` 拒覆盖；配置受管库磁盘水位上限与过期回收，避免长期开发无限膨胀。
4. **M8 隔离约束**：所有新增受管库读写桥接均须通过 `scripts/aace-module-dependencies.py --check --check-m8-isolation`（0 违规，不引入 `ace-source-query` / `ace-core` 等 RACE 依赖）。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/aac-incremental-driver.md | 记录 `catalog_project` 正式接入文件级持久解析/AST 缓存（相对偏移载荷、真实 `parse_hits/misses` 计数与 `--no-cache` 强冷合同） | 将 PLAN-1444 隔离解析缓存升级为生产多模块入口契约 | AC-01、AC-02 |

## 6. 测试设计

全部待执行（在专树 `.wt/lang-1584/auto-lang` 冻结命令）。新单测 `≤10 s`。

| 用例 | 入口与反控 | 判定 |
|---|---|---|
| V-01 热命中、单文件编辑与跨进程重开 | 真实 `m8-aace-cli --ace-impl=auto build` 编多模块工程与 76 模块 `s-project`：冷建 → 跨进程无编辑重开 → 仅改 1 文件 1 处函数体 → 改回原文（`A→B→A`）→ `--no-cache` 强冷 | 冷建 `parse_hits=0, parse_misses=N`；无编辑重开 `parse_hits=N, parse_misses=0`；改 1 文件 `parse_hits=N-1, parse_misses=1`；撤销 `parse_hits=N, parse_misses=0`；强冷 `parse_hits=0`；全部 `project_ast` 与 ABC 与强冷 100% 逐字节一致 |
| V-02 身份漂移与坏件隔离负控 | 篡改磁盘 CST/AST 页字节、替换不同 `profile`/`frontend_digest` 的缓存页、投递含语法错误的编辑 | 损坏页触发具名拒绝并自动冷析重建且下轮恢复命中；跨前端/跨 profile 0 误命中；语法错误零缓存写入且错误诊断位置与冷建完全一致 |
| V-03 绑核计量与并行冷解析 | Spark `cpu15-18` `--pinned-cores` 实测 76 模块单文件编辑解析耗时与冷建对比 | 单文件编辑解析阶段由 `343.8 s` 降至 **≤2 s**；并行冷解析（若启用）`project_ast` 逐字节等于串行且冷建解析显著加速；RSS 增幅 `≤+5%` |

```bash
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
cargo test --offline --locked -p ace-aac-syntax-conformance -p ace-aac-gen1-conformance --lib
```

## 7. 验收标准

- **AC-01 · work**：`catalog_project` 与 `m8-aace-cli` 接通持久化 `ManagedStore` 文件级解析缓存，V-01 真实计数与 100% 逐字节冷建等价通过。
- **AC-02 · work**：V-02 全部身份漂移、磁盘损坏与语法错误零写入负控通过，`aace-module-dependencies --check --check-m8-isolation` 0 违规。
- **AC-03 · work**：V-03 Spark `cpu15-18` 实测 76 模块单文件编辑解析耗时 **≤2 s**，RSS 与磁盘受控。
- **AC-04 · review**：独立终审（核相对偏移重定位正确性、零假命中与原始计量密封），产出 `docs/reviews/plan-1584.md`（`verdict: pass`）。
- **AC-05 · merge**：合入 `master`，复验受影响固定组，更新 Spec/路线、发布报告并完成守卫清理。

## 8. 执行步骤

确认后从 Spark `master` 建专树 `.wt/lang-1584/auto-lang`（分支 `plan-1584-dev`），唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1584`。

- [x] T-01 work · 审计 `source_catalog.at`、`frontend_cache.at` 与 `auto-host-runtime` 受管库桥接能力，冻结单文件相对 AST 载荷编码与重定位协议，AC-01。
- [x] T-02 work · 扩展 `frontend_cache.at` 与宿主受管库桥接，在 `m8-aace-cli.rs` 接入持久 `ManagedStore` 与 `--no-cache` 合同，AC-01/02。
- [x] T-03 work · 在 `catalog_project`/`catalog_observe_project` 接线缓存查取、重定位、守卫写回与真实计数，跑通 V-01/V-02，AC-01/02。
- [x] T-04 work · 评估并实施冷建有界并行解析，在 Spark `cpu15-18` 完成 V-03 绑核计量与密封验证，AC-03。
- [x] T-05 review · 独立终审并提交 `docs/reviews/plan-1584.md`，AC-04。
- [x] T-06 merge · 合入 `master`、落 SD-01、发布报告、归档并守卫清理，AC-05。

## 9. 复审记录

- 2027-01-01 · `stage: new` · `PLAN-1584` · `plan_revision: 1` · `outcome: pass`（基于 Design 40、`source_catalog.at:551-648`、`frontend_cache.at` 与 `m8-aace-cli.rs:2272` 源码审计编制）· `next: work`（待用户授权启动执行）。
- 2027-01-02 · `stage: work` · `PLAN-1584 r1` · `executing` · T-01。承接后端线 1485～1489 与 1562/1583 归档结论，启动 L1 文件级持久化解析缓存与 `ManagedStore` 接入；从 `master` 建立专树 `/home/zpm/autostack/.wt/lang-1584/auto-lang`（分支 `plan-1584-dev`）与唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1584`。
- 2027-01-02 · `stage: work` · `PLAN-1584 r1` · `execution_done` · T-01～T-04 全部完成（主生产入口 `semantic_driver.at::load_source` + `parse_page_cache.at` + `frontend_cache.at` + `m8-aace-cli.rs` 持久受管库 `store/l1-parse/` 与 `--no-cache`/`--parse-cache-forbid-parse`/`--parse-jobs`）。Spark `cpu15-18` 实测 81 模块 `s-project` 单文件编辑解析中位 `1,580 ms`（vs `109,452 ms` 冷解析 `69.27×`，`<=2000 ms` 达标，RSS `-2.95%` vs `--no-cache`），跨进程 `forbid-parse` 重开 `1,409 ms`（81/81 命中），4 路并行冷解析 `35.60 s`（`3.07×`），全部 `s.abc` 逐字节一致（`9e0bd03ebe30...`）；多模块 CLI 篡改/截断隔离重建与语法错误零写入负控全通过；M8 隔离 0 违规。交独立终审（T-05）。
- 2027-01-02 · `stage: review` · `PLAN-1584 r1` · Round 1 `needs_fix`（发现并实证复现精确 32 KiB 尾块弹出边界缺陷 F-01 与 2 处注释 N-02）→ 修复提交 `0ec048a264` 并增补两类精确 32 KiB 边界回归重封后，Round 2 独立终审 `verdict: pass`（`docs/reviews/plan-1584.md`，复审提交 `a11a715d83`）。
- 2027-01-02 · `stage: merge` · `PLAN-1584 r1` · `completed`。变基快进合入 `master`（`2944569dd5`），落盘 SD-01（`docs/specs/auto-ac/aac-incremental-driver.md`）、路线更新（`v06-ace-performance-roadmap.md`）与交付报告（`docs/reports/plan-1584.md`），归档至 `docs/plans/archive/1584-aace-incremental-parse-cache.md`，完成专树/分支/材料根守卫清理。

## 10. 待澄清事项

T-01 须确认 `aac` 进程访问宿主 `ManagedStore` 的最小受管 I/O 接口形式（是通过既有 `auto-host-runtime` 环境变量/文件槽还是轻量受管键值服务），确保不引入任何 RACE 依赖且支持净仓 SDK 离线运行。
