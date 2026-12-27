---
plan_id: PLAN-1507
status: archived
feature_name: "M8 A1 · M8 净仓基线、脱 RACE 依赖隔离门禁与三路恢复台账"
author: [Antigravity]
created_at: 2026-12-27
updated_at: 2026-12-27
plan_revision: 1
priority: P0
depends_on: [PLAN-1506]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac, auto-av, auto-a2r]
current_step: 6
total_steps: 6
---

# [PLAN-1507] M8 A1 · M8 净仓基线、脱 RACE 依赖隔离门禁与三路恢复台账

## 0. 变更摘要

承接已推送远端的 `v0.6-M7` 联合签收基线（`auto-lang@ec0e41fe15`、`auto-parser@9387ff8745`、[M7 统一自举签收清单](../guides/m7-bootstrap-signoff-checklist.md)），为联合 M8（脱 RACE 净仓与 AACE Spark 全能力产品候选）建立单点事实台账 [m8-candidate-inventory.md](../guides/m8-candidate-inventory.md)、自动化脱 RACE/脱过渡桥/跨轨缓存隔离审计脚本 `scripts/m8_isolation_audit.py` 及其快速负控自测 `scripts/test_m8_isolation_audit.py`，并扩展 `scripts/aace-module-dependencies.py` 增加 M8 候选净仓规则（`--check-m8-isolation`）。本案已完成 `T-01`～`T-05` 实施、Spark ARM64 全量验证与独立复审（`reviewed`，待 `T-06` 合入 `master` 与归档）。

## 1. 目标

在进入 M8 各产品消费面改造前，将“什么是脱 RACE 净仓候选”变成可机器验证、不可绕过的客观门禁：
1. 冻结 M8 起步跨仓基线与债务台账（`auto-lang`、`auto-parser`、只读 `auto-ui`、`auto-man`、`auto-os` 的确切提交/锁/哈希，以及 M7 移交的 `gen1_modules()`、`gx_crypto.at`、`D-M7-B2-01..05` 8 案、`3` 条 `while`、`ui290_v01` 与 `CS-34..37`）；
2. 落地可重复执行的脱 RACE 净仓审计门禁 `scripts/m8_isolation_audit.py`，逐项核查 AACE 候选闭包与运行路径是否**零依赖、零链接、零回落**于以下 5 类退役目标（仅隔离 AACE 候选构建与运行闭包，盘上源码留待 M8.5-E）：
   - 手写 RACE 核心/语义/AV/A2X-Rust 主体；
   - Rust `crates/auto-lang-ace-host/src/project.rs`；
   - `crates/ace-frontend-autoparser` 过渡桥；
   - Rust 版生成器（`auto-parser` Rust CLI）；
   - 盘上手写语法机（`syntax_{program,lexer,parse,grammar_data,frontend}.at`）；
3. 冻结 M8 候选清单 Schema（`m8.candidate-manifest/1`）与**三路独立恢复收据 Schema**（`m8.three-path-recovery/1`，覆盖上一版 ACE、AA2R 零 Auto 种子 Rust 快照、冻结兼容 RACE）及 RACE/AACE 跨轨缓存身份隔离检查。

## 2. 架构方案

1. **隔离审计驱动 `scripts/m8_isolation_audit.py`**：
   - `--freeze-baseline --out "$P/m8-a1"`：实读当前 `auto-lang`、`auto-parser` 及只读兄弟仓（`auto-ui`、`auto-man`、`auto-os`）Git HEAD、`Cargo.lock` SHA-256、M7 四组件源码闭包（`aac/`、`aav/`、`aa2r/`、`auto-parser-auto/`）与 `tests/aac-gen1/src/lib.rs` 中当前仍残留在 `gen1_modules()`/`gen1_compile_modules()` 的手写文件清单，诚实量化 M8 起点差距（绝不美化）；
   - `--audit-closure <dir-or-manifest> --out "$P/m8-a1"`：审计目标 AACE 候选闭包与构建/运行依赖清单（支持检验 `Cargo.toml`/`cargo metadata`/ELF `readelf`/源码树 `use` 边/缓存键），强制验证：① 0 项被禁用 RACE/过渡桥/手写语法输入；② 允许保留的 M6 原生服务均在显式白名单（`SVC-01..14` 对应项）内；③ 缓存目录键包含 `ace_impl` + `frontend_identity` + `target_triple` 且与 RACE 物理分轨；
   - `--validate-manifest <candidate.json>` & `--validate-recovery <recovery.json>`：执行 `m8.candidate-manifest/1` 与 `m8.three-path-recovery/1` 严格 Schema 与跨路径同摘要校验。
2. **依赖图治理扩展 `scripts/aace-module-dependencies.py`**：
   - 保持既有 L01–L04 及 M7 `aav/`/`aa2r/` 零回落守卫完全兼容；
   - 新增 `--check-m8-isolation` 检查项，核验中性宿主层（`auto-host-runtime`）与纯 Auto 净仓资产（`aav/`、`aa2r/`、生成的 5 模块前端）零引用 `ace-frontend-autoparser`、`auto-lang-ace-host::project` 与手写 `syntax_{program,lexer,parse,grammar_data,frontend}`。
3. **单点事实台账 `docs/guides/m8-candidate-inventory.md`**：
   - 记录 M8 冻结起点、5 类退役隔离边界（构建输入 vs 盘上保留）、允许保留的 M6 原生服务白名单、产品消费者清单（CLI/SDK/IDE-LSP/AGE-UI/代表应用/安装/1338/AMP）、两份新 Schema 定义与 M8 三批依赖图。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Python 3、既有 `scripts/aace-module-dependencies.py`、`scripts/m7_baseline_audit.py` 及 `git`/`readelf` 只读查询。保持默认 RACE、AACE 显式启用、`aace-dev` 只读，绝不修改 `crates/auto-host-runtime/src/host_runtime/time_shims.rs`、`auto-ui` 分支或 `PLAN-1483`～`1492`。

## 4. 需求分析与背景调查

- [M8 专项路线图](../design/strategy/v06-m8-delivery-roadmap.md) · [Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover) · [平台分工 M8/M8.5](../design/strategy/v06-m4-m13-platforms.md#m8) · [M7 统一自举签收清单](../guides/m7-bootstrap-signoff-checklist.md) · [Parser-022 T-05](../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md)
- 实盘起点核查（`auto-lang@ec0e41fe15`）：
  - `tests/aac-gen1/src/lib.rs:416-453,762-764` 的 `gen1_modules()` 与 `gen1_compile_modules()` 仍引用手写 `aac/syntax/syntax_{program,lexer,parse,grammar_data,frontend}.at`（交 `PLAN-1508` 切入生成式前端）；
  - `crates/ace-frontend-autoparser` 仍被 `crates/core/Cargo.toml` 默认 feature 引用（属 RACE 路径，必须在 AACE 候选闭包中隔离）；
  - `crates/auto-lang-ace-host/src/project.rs` 仍承担 RACE 工程检查，必须在显式 AACE CLI/SDK/LSP 路径中排除（交 `PLAN-1510` 及 Batch 2）；
  - 既有 `scripts/aace-module-dependencies.py` 仅校验 L01–L04 与 M7 `aav/`/`aa2r/`，尚无 M8 净仓候选的统一五类隔离检查与三路恢复 Schema。

## 5. 详细设计

1. **`scripts/m8_isolation_audit.py`**（新增文件）：
   - `freeze_baseline(out_dir)`：采集跨仓提交、`Cargo.lock` SHA-256、四组件源码统计及当前残留手写边计数，输出 `baseline.json`；
   - `audit_clean_closure(target_dir, manifest_path)`：验证闭包含零符号链接、0 项手写语法文件、0 处 `use app.syntax_*`、0 条指向禁用 Rust crate/文件（`ace-frontend-autoparser`、`auto-lang-ace-host/src/project.rs`、RACE `ace-core`/`ace-av`/`ace-a2x-rust` 语义主体、`auto-parser` Rust CLI）的声明或运行边，并验证跨轨缓存键隔离；
   - `validate_candidate_manifest(data)`（`schema = "m8.candidate-manifest/1"`）：强校验跨仓提交/锁、三组件 + 生成器摘要、保留原生服务白名单、`default_product_impl == "RACE"`、`handwritten_sources_preserved_on_disk == true`、`isolation_passed == true`；
   - `validate_three_path_recovery(data)`（`schema = "m8.three-path-recovery/1"`）：强校验 `previous_ace`、`aa2r_zero_seed_rust_snapshot`、`frozen_compatible_race` 三路各自独立输入/工具/阶段，并强制三路收敛的 `target_candidate_digest` 逐字节相等且各自附带产品/1338/AMP 重放收据。
2. **`scripts/test_m8_isolation_audit.py`**（新增文件，`<= 10.000s`，零隐式构建）：
   - 正控：校验 `baseline.json`、`m8.candidate-manifest/1`、`m8.three-path-recovery/1` 及合法零 RACE 净仓目录；
   - 5 类独立注入负控：分别注入 ① `syntax_parse.at` / `use app.syntax_lexer`；② `ace-frontend-autoparser` 边；③ `auto-lang-ace-host/src/project.rs` 边；④ RACE/AACE 共享缓存键；⑤ 三路恢复中任一路目标摘要失配或漏缺恢复路径 —— 全部必须返回非零并输出具名错误码。
3. **`scripts/aace-module-dependencies.py`**（增量扩展）：新增 `--check-m8-isolation` 模式，保持原 `--check` 输出与退出码 100% 向后兼容。
4. **`docs/guides/m8-candidate-inventory.md`**（新增文件）：记录完整 M8 起点台账、五类隔离清单、保留原生服务白名单、Schema 合同与复验命令。

### 规范增量

本案为 M8 净仓基线、隔离审计工具与清单 Schema 基建，不改变既有已交付语言/运行时/ABI 契约；无 current-state Spec 增量（后续随 `1508`～`1510` 及 Batch 2/3 按实交付登记 `SD-*`）。

## 6. 测试设计

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1507"
mkdir -p "$P/tmp" "$P/m8-a1"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER=""

python3 -B scripts/m8_isolation_audit.py --freeze-baseline --out "$P/m8-a1"
python3 -B scripts/test_m8_isolation_audit.py
python3 -B scripts/aace-module-dependencies.py --check
python3 -B scripts/aace-module-dependencies.py --check-m8-isolation
python3 -B scripts/test_m7_baseline_audit.py
python3 -B scripts/test_m7_c3_joint_verify.py
```

- V-01 / AC-01：`--freeze-baseline` 真实采集跨仓提交/锁与当前 `gen1_modules()` 残留手写边计数，零编造。✅ **PASS**（产出 `$P/m8-a1/baseline.json` SHA-256 `a03e481d80a3431f…`：`auto-lang@ef20f55029` / `Cargo.lock` `5cc066a37f65…`、`auto-parser@9387ff8745`、`aac=83` / `aav=7` / `aa2r=5` / `auto-parser-auto(plan022)=10` 7,033 行、`gen1_modules=5/5`、`gen1_compile_modules=True`、`ace-frontend-autoparser=10 文件 184 处`、`project.rs=631 行 4 文件 5 处`、盘上手写语法机 `5/5` 完好保留）。
- V-02 / AC-02：`test_m8_isolation_audit.py` 全正例与全部 5 类注入负控（手写语法、`ace-frontend-autoparser`、`project.rs`、跨轨缓存串扰、三路恢复摘要漂移）精准通过且总耗时 `<= 10.000s`。✅ **PASS**（`12/12 OK`，`wall=3.323s <= 10.000s`，零隐式构建；`--verify-inventory docs/guides/m8-candidate-inventory.md` PASS）。
- V-03 / AC-03：`aace-module-dependencies.py --check` 与 `--check-m8-isolation` 均退出 0，M7 既有门禁（`test_m7_baseline_audit.py`、`test_m7_c3_joint_verify.py`）零回归。✅ **PASS**（`--check` PASS 100% 向后兼容；`--check-m8-isolation` PASS：`auto-host-runtime=66 .rs (0 forbidden), aav=7 .at (0 forbidden), aa2r=5 .at (0 forbidden), generated-frontend=41 .at (0 forbidden), violations=0`；`test_m7_baseline_audit.py` `TestM7ModuleGuard` 在专树 2/2 PASS，同级主仓只读复跑 `13/13 PASS` `0.086s` + `test_m7_c3_joint_verify.py` `6/6 PASS` `1.440s`）。
- 状态：`reviewed`（`T-01`～`T-05` 全部完成，独立复审 `pass`，见 [plan-1507.md](../reviews/plan-1507.md)，待 `T-06` 合并收口）。

## 7. 验收标准

- AC-01 · work：产出实测冻结的 `docs/guides/m8-candidate-inventory.md` 与 `$P/m8-a1/baseline.json`，精确列出 M8 跨仓起点、5 类隔离边界与 M7 移交债务。
- AC-02 · work：交付 `scripts/m8_isolation_audit.py` 与 `scripts/test_m8_isolation_audit.py`，完整覆盖 `m8.candidate-manifest/1`、`m8.three-path-recovery/1` 及全部 5 类隔离/篡改注入负控，测试 `<= 10.000s` 全绿且零隐式构建。
- AC-03 · work：`scripts/aace-module-dependencies.py --check` 与 `--check-m8-isolation` 全绿，且不破坏既有 M7 脚本与单测。
- AC-04 · review / merge：独立复审验证全部实测基线、5 类负控区分性与文档一致性，合入 `master`、发布报告并归档清理。

## 8. 执行步骤

- [x] T-01 · work · 实盘核查跨仓提交/锁、`tests/aac-gen1` 残留手写边、`ace-frontend-autoparser` 与 `project.rs` 边及 M6 保留服务白名单，锁定 `m8.candidate-manifest/1` 与 `m8.three-path-recovery/1` 字段定义。
- [x] T-02 · work · 实现 `scripts/m8_isolation_audit.py`（基线冻结、净仓五类隔离审计、双 Schema 校验）并扩展 `scripts/aace-module-dependencies.py --check-m8-isolation`（写面：`scripts/`）。
- [x] T-03 · work · 编写 `scripts/test_m8_isolation_audit.py`（正例 + 5 类注入负控，`<= 10.000s`）并在 Spark ARM64 实跑全部检查。
- [x] T-04 · work · 编写 `docs/guides/m8-candidate-inventory.md`，同步全部实测哈希、差距表与复验命令，提交至专树 `plan-1507-dev`（worktree `~/.codex/worktrees/plan-1507`）。
- [x] T-05 · review · 独立复审复跑基线冻结、5 类负控与依赖门禁，记录 `docs/reviews/plan-1507.md`。
- [x] T-06 · merge · 合入 `master`、更新 [M8 专项路线图](../design/strategy/v06-m8-delivery-roadmap.md)、发布报告、归档并清理专树。（已合入 `master`，报告 [plan-1507.md](../reports/plan-1507.md)）

## 9. 复审记录

- 2026-12-27 · stage: new · PLAN-1507 r1 · outcome: pass · next: 等待用户确认 M8 首批四案后进入 work（semantic baseline: `auto-lang@ec0e41fe15` / `v0.6-M7`, [M8 专项路线图](../design/strategy/v06-m8-delivery-roadmap.md#batch1)）。
- 2026-12-27 · stage: work · PLAN-1507 r1 · outcome: execution_done · impl_commit: `ffdec0f1e2`（专树 `plan-1507-dev` @ `~/.codex/worktrees/plan-1507`，基线 `ef20f55029`）：完成 `scripts/m8_isolation_audit.py`、`scripts/test_m8_isolation_audit.py`、`scripts/aace-module-dependencies.py --check-m8-isolation` 与 `docs/guides/m8-candidate-inventory.md`。实测证据：`$P/m8-a1/baseline.json`（SHA-256 `a03e481d80a3431fb00088ccb0c87c08210e39b63e0e1b1cb4406e1bb1582142`）、`test_m8_isolation_audit.py` `12/12 PASS`（`3.323s <= 10.000s`）、`aace-module-dependencies.py --check` PASS、`--check-m8-isolation` PASS（`violations=0`）、`--verify-inventory` PASS、M7 既有单测零回归（同级仓 `13/13` `0.086s` + `6/6` `1.440s`）。next: 进入 `T-05` 独立复审。
- 2026-12-27 · stage: review · PLAN-1507 r1 · outcome: pass · reviewed_commit: `421f67c420`（impl `ffdec0f1e2`，基线 `ef20f55029`）· affected: `AC-01`～`AC-04`, `T-05` · 独立复审落盘 `$P/review-r1/baseline.json`（`dc7f39c7a91ffbce…`），36/36 台账数据吻合，`test_m8_isolation_audit.py` `12/12 PASS`（`3.340s <= 10.000s`），`--check` 与基线输出逐字节一致、`--check-m8-isolation` `violations=0`，独立对抗探针与 M7 单测零回归全通过，严格写面 5 文件零越界。详见 [plan-1507.md](../reviews/plan-1507.md)。next: merge（`T-06`）。

## 10. 待澄清事项

- 无阻断性未决设计问题；待用户确认 M8 首批四案（`PLAN-1507`～`1510`）授权进入实施。
