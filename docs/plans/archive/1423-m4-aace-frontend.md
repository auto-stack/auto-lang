---
plan_id: PLAN-1423
status: archived
feature_name: "M4 · 生成式 Auto 前端模块装配与共享语义入口"
author: [Codex]
created_at: 2026-12-21
updated_at: 2026-12-21
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-ac/aac-source-frontend.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1423] M4 · 生成式 Auto 前端模块装配与共享语义入口

## 0. 变更摘要

[首批路线 L2](../../design/strategy/v06-m4-delivery-roadmap.md#spark-first) · [Parser-021](../../../../auto-parser/docs/plans/021-aace-frontend-integration-and-m4-m5-parity.md) · 同批 [1422](1422-m4-aace-corpus.md) · [1424](../1424-m4-aace-source-map.md) · [1425](../1425-m4-aace-domain-semantics.md) · [1426](../1426-m4-aace-incremental-parity.md) · [报告](../../reports/plan-1423.md) · [复审](../../reviews/plan-1423.md)

让由 AutoParser 生成的五个模块在 AACE 的真实调用路径产生可验证的 Checked HIR。手写路径继续作对照。

## 1. 目标

交 1424、1425 和 1426 固定接口、版本与明确拒绝条件。 交付只在 AACE 研发线生效，保持 M3/M3.5 候选与生产入口不变。

## 2. 架构方案

在 `aac/semantics/semantic_tree.at` 的 `parse_semantic_source` 之下适配，连同 `tests/aac-syntax/` 真实模块装配与选路测试实施。核 `tests/aac-gen1/src/lib.rs` 的实际模块清单。只接收指定版本生成结果，生成器修改由 Parser-021 负责。

## 3. 技术栈

Spark Linux ARM64，Auto 与 Rust 测试宿主。按[独立研发规则](../../design/78-v06-aace-and-product-architecture.md#aace-dev)在 `aace-dev` 的指定提交上建 `plan-1423-dev`，专树 `~/.codex/worktrees/lang-1423/auto-lang`。同组按依赖配真实的 auto-parser、auto-down 只读检出。按[执行指南](../../guides/m35-spark-execution.md)登记 `~/autostack/plan-artifacts/plan-1423/`。簿记留 Spark `master`。

## 4. 需求分析与背景调查

依据 [Design 78 §2.1](../../design/78-v06-aace-and-product-architecture.md#generated-frontend)、[规范入口](../../specs/overview.md)、[现行合同](../../specs/auto-ac/aac-source-frontend.md) 和 [M3 矩阵](../../specs/auto-test-case/language-feature-matrix.md)。设计基面 `7fc2f7dd7`，生成器调查基面 `bd54c6a`。接 1422 的语料入口与 Parser-021 T-02 的固定接口和输出，不等全案归档。对照 Parser-020 时 32 个列名函数中 12 个参数数量不同。现有生成验证会拼接文件，尚缺对独立模块的证明。

## 5. 详细设计

核对参数类型和语义、profile、规则与字段 ID、错误码、预算、捕获及原文件。用统一访问接口或边界转换保护 `aac/support/paged.at` 每页 32768 项与生成版每页 256 项的差异。按模块导入四个 `aace_gen_*.at` 与 `aace_frontend_rt.at`。记录实际调用来源，手写与生成显式选择，共享绑定与受检层。禁止根据输入失败换轨。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-source-frontend.md` | 手写语法机与内嵌表提供普通入口 → 登记双路的模块身份、调用、跨页、拒绝和对照边界 | 让下游能复建 L2 的已验证范围 | AC-01、AC-02 |

复审时按实际交付核定影响。研发线仅记录该线支持范围和提交，主线采用时才更新生产行为。路线进度单独回填。

## 6. 测试设计

均待执行。按 [固定组](../../../scripts/test-groups.toml) 运行 `cargo t ace-aac ace-aac-frontend ace-aac-incremental ace-semantics ace-lowering ace-spark-av ace-spark-a2r`。先跑对应反例与受影响组，最终冻结后合并阶段核完整受影响并集。触及原生链按 [1406](../../reports/plan-1406.md) 预制后追加 `cargo t ace-aac-host ace-aac-bridge ace-aac-gen1`，核实际生成的 ARM64 产物。新增用例须在对应组中实际发现并执行。Windows 专属组及 Aunix x64 实跑交 [M4-W、M4-A](../../design/strategy/v06-m4-m13-platforms.md#m4)。

| 检查 | 输入和动作 | 独立判断 |
|---|---|---|
| V-01 | 对五文件做真实编译，逐签名核 32 个入口，再在副本移除模块或改参数 | 合法模块组可载入。坏组合在装配或调用前拒绝，未调用手写替身 |
| V-02 | 对两个入口输入 `fn main() int { return 2 + 3 * 4 }`，再删除右括号 | 同源 AST、绑定与受检 HIR 对照，执行结果 14。坏源有原始诊断，不能发布 Checked HIR |
| V-03 | 用跨 256 与 32768 项的输入及失配版本重复装配 | 跨页长度、字节、父子关系及位置一致。版本或存储布局不兼容受控失败。通过 1406 适用 Gen1 路径核下游产物 |

## 7. 验收标准

- AC-01 · work · V-01、V-02 有真实入口、逐项结果和独立预期，保留首次失败和复验。
- AC-02 · work · V-03 通过，错误副本可识别，未验和排除各自具名，原候选未被替换。
- AC-03 · review · 独立核实写入边界、覆盖、无隐藏回退、格式、告警与 SD-01。
- AC-04 · merge · 冻结并集通过，提交、版本、复建命令、两端影响和交接可追溯。

## 8. 执行步骤

- [x] T-01 · work · 按 §4 核输入及依赖，登记专树、版本和用例身份。未具备的输入按案归责。V-01，AC-01。
- [x] T-02 · work · 接 T-01，按 §2 在指定路径实施并验证「对五文件做真实编译，逐签名核 32 个入口，再在副本移除模块或改参数」。V-01，AC-01。
- [x] T-03 · work · 接 T-02，按 §5 补齐「对两个入口输入 `fn main() int { return 2 + 3 * 4 }`，再删除右括号」，记录观测值。V-02，AC-01。
- [x] T-04 · work · 接 T-03，完成「用跨 256 与 32768 项的输入及失配版本重复装配」和 §6 受影响组，记录发现、执行、排除及耗时。V-03，AC-02。
- [x] T-05 · review · 独立从输入到消费方复核 V-01～03、差异与 SD-01。AC-03。
- [x] T-06 · merge · 在冻结提交复验，合入 `aace-dev`。交 1424、1425 和 1426 固定接口、版本与明确拒绝条件。 折叠证据，更新路线、规范与归档，守卫通过后清理。AC-04。

## 9. 复审记录

2026-12-21 · stage: new · PLAN-1423 r1 · outcome: pass · next: work（确认本案并满足 §4 对应依赖后）。用户已确认 M4 提前开展、独立研发线和 Spark 统一取号。本次仅起草，0/6，未实施或实测。

2026-12-21 · stage: work · PLAN-1423 r1 · outcome: execution_done · branch: `plan-1423-dev`（专树 `~/.codex/worktrees/lang-1423/auto-lang`，基面 `aace-dev@d82213dfd`，依赖 `auto-parser@2f7175c` / `auto-down@48cd962` 只读，`Cargo.lock` 零改动）· commit: `421c5abda1a241997f645877123ea503cf0b4fca`（含 5 个未改 `scalar` 生成模块及强添 `manifest.json`、`aac/semantics/semantic_frontend.at`、`tests/aac-syntax/aace_generated_frontend.at`、`semantic_tree.at` 委托、6 个共享下游模块 1–3 行 `use` 路径切换、`tests/aac-syntax/src/native.rs` 与 `tests/aac-gen1/src/lib.rs` 登记、`tests/aac-syntax/tests/m4/frontend.rs`、SD-01 `docs/specs/auto-ac/aac-source-frontend.md`）。首败与复验：`r01` 4 处测试 import/API 拼写错 → `r02` 暴露 `auto-parser@2f7175c` 生成模块用 `for (cond)`/`else if`/非入口借用 `str` 参数而被 `SourceProfile::Aggregates` 拒绝（已沉淀为 V-01 负控）→ `r03` 切 `compile_package_product_auto` 全部业务断言绿，`v01`/`v02-gen-cst` 因 `execute_entry_text` 缺能力报 `text arena imbalance` 且 `v02`/`v03` 超 10s → 拆分用例并切 `execute_entry` → `r04` `ext` 关键字冲突与 `resolve` 错误文本 → `r05` AST 30 行及 `DIAG 2 0 32 2` 逐字一致，补 `platform.clock` 等 `sysplat_lnx` 最小能力集 → `r08` `v02_generated_shared_binding` 报 `P=30 OK=1 B=0 D=90 U=30 M=0 E=0` → `r10` `v02_handwritten_shared_binding_parity` 为 `10.055s`（>10s）→ 改为内存 `split_units` + `ProgramSnapshot::link` + `assemble_stdlib_sys_inputs` → `r14` 18/18 全绿且全部 `<= 8.019s`。冻结并集 `r15-union`（`source_state == prepared_source_state == b4cca32f…008c`，机器空闲等待 0s，prep `174.406s`，driver `107.234s`）：7/7 组 410/410 PASS（`ace-aac` 28/28 `5.809s`、`ace-aac-frontend` 18/18 `9.052s`、10 个新增 `m4::frontend::*` 最长 `8.178s`、`ace-aac-incremental` 22/22 `3.840s`、`ace-semantics` 307/307 `4.948s`、`ace-lowering` 12/12 `0.430s`、`ace-spark-av` 4/4 `49.509s`、`ace-spark-a2r` 19/19 `32.705s`）。`r16-gen1`（1406 compile-only 制备 + ARM64 ELF `2 + 3 * 4 -> 14` 实跑，`source_blake3=de5ad5ca…b79f`、`compiler_source_blake3=179294d9…7aee6`、`compiler_blake3=048bc2e0…3778`、`abc_blake3=110ecfaf…6ebb`、`executable_blake3=50499572…8f42`；prep `28.332s`，driver `8.449s`）：`ace-aac-host` 15/15 `3.054s`、`ace-aac-bridge` 11/11 `1.082s`、`ace-aac-gen1` 22/22（排除 13 项 Windows/PE 原条件项）`4.271s`。局限：`32767/32768/32769` 单块 `ListPush` 在 AV debug 下触及 `deep_size_capped` 二次开销（`>60s`），已引用 Parser-021 Spark `--release` 证据（`47.84s`）单列；`rustfmt --check` 对新增 `frontend.rs`/`mod.rs` 零差异；`ace-aac-syntax-conformance` 零新增告警；Windows/Aunix 交 `M4-W`/`M4-A`。

2026-12-21 · stage: review · PLAN-1423 r1 · round 1 (`421c5abda`) `needs_fix`（F-01 阻塞：缺生成前端到 Checked HIR/`14` 全链证明；F-02：`gen1-probe.json` 未落盘；F-03：`mode` 守卫、非空输出缓冲 `-9`、原始绑定表内容摘要）→ 修复 `438773056`（新增 `prepare-m4-generated` + `m4_generated_driver.at`、`mode != 0 -> -10`、`BAD_MODE=-10 BAD_OUT=-9`、`digest_paged` `D=90:2097589 U=30:3091598 M=0:7`、更新 SD-01）→ `r21-union` 暴露 `v02_generated_shared_binding` 18 路并发抖动 `10.226s` → 修复 `2ff93402e`（`retain_reachable_std_inputs` 传递闭包裁剪，`r22-timing` `1.774s`/最高 `4.598s`，`r23-union` `1.754s`/最高 `4.869s`）→ round 2 focused re-review (`2ff93402e`, 独立子代理 `34925f55-ce01-4c28-aae8-48fc3d2ef9aa`) **`pass`**（[复审](../../reviews/plan-1423.md)）。更正上文 draft 中 `executable_blake3` 为落盘 `r16-gen1/gen1-probe.json` 实值 `0691a5be5624878854941dd36d256fee3c1afbd0439f16335a4111436cedd255`（SHA-256 `1fc8658b…67fe7`）。

2026-12-21 · stage: merge · PLAN-1423 r1 · outcome: **pass**（6/6，已归档）· `auto-lang/aace-dev` fast-forward `d82213dfda6722d20a15af7b9fd68f1f6d364862` → `2ff93402ebd406aea83bd4bdea8b65cab72b4d7c`（`master` 仅簿记，代码/M3/M3.5/`Cargo.lock` 零改动）· 依赖 `auto-parser@2f7175c` / `auto-down@48cd962` 只读未改 · 冻结并集 `r23-union`（`source_state == prepared_source_state == 91bb3d375a78ef890dc329a29292997a940e49ccdb71dfcab743beffb18819c5`，prep `7.134s`，driver `103.383s`，410/410 PASS：`ace-aac` 28 `5.883s`、`ace-aac-frontend` 18 `7.650s`（10 个 `m4::frontend::*` `0.098s`–`4.869s`）、`ace-aac-incremental` 22 `3.668s`、`ace-semantics` 307 `4.512s`、`ace-lowering` 12 `0.462s`、`ace-spark-av` 4 `48.337s`、`ace-spark-a2r` 19 `31.929s`）· 显式全链 `r21-f01`（`438773056`，输入至 `2ff93402e` 未变，wall `44.509s`）：35 模块纯生成闭包 `ok.hir` `ecb7cb2d…5548`、`ok.abc` `862944cb…e57`（`280 B`，`abc_blake3=110ecfaf…6ebb`）、`bad.out` `ba3a5a5b…7e6a` 与 `r16-gen1/hir-probe/` 逐字节一致，`exec_result=14` · `r16-gen1`（`421c5abda..2ff93402e` 未触及 Gen1 输入）：`ace-aac-host` 15 `3.054s`、`ace-aac-bridge` 11 `1.082s`、`ace-aac-gen1` 22 `4.271s`（13 Windows/PE 排除）· SD-01 `docs/specs/auto-ac/aac-source-frontend.md`（SHA-256 `7dfebdeb…1860`）· 锁定 `scalar` 5 文件 `manifest.json`（`f9045b58…df26`）· 详见 [报告](../../reports/plan-1423.md)。非 10 倍数或里程碑收口，不触发 `cargo t all`。待提交簿记并执行专树与 `plan-artifacts/plan-1423` 守卫清理。

## 10. 待澄清事项

当前无独立待裁决项。若原合同和参考输出矛盾，由本案负责人保留最小反例，交对应语义或生成器负责人裁定后再验该项。
