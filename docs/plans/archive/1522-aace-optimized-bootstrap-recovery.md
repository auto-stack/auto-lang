---
plan_id: PLAN-1522
status: done
feature_name: aace-optimized-bootstrap-recovery
author: [Codex]
created_at: 2026-12-28
updated_at: 2027-01-02
plan_revision: 1
priority: P1
depends_on: [PLAN-1492]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-certification, auto-ac/aac-service-boundary]
current_step: 6
total_steps: 6
---

# [PLAN-1522] AACE 优化后的三代固定点、净仓工程与恢复

## 0. 变更摘要

**新增，待确认。** 承接 1492 的实际组合，在隔离环境证明当前 AAC 真能重建下一代并被 SDK 使用，重新验证恢复路径。替代原先留给 M7、M8 的未来交接。本案不重开已归档计划，不执行 M8.5 切换。

## 1. 目标

对每个拟采用组合回答四件事。哪些代次实际启用？能否自举到稳定结果？丢失种子后能否重建同一工具链？用这套工具链能否复现工程收益并显式退回原路？

## 2. 架构方案

按同一源、同一目标、同一配置冻结父件、生成器和依赖。原配置与实验配置独立重建，核代际固定点及行为。用上版 ACE、AA2R 离线源码、冻结历史 RACE 分别恢复，核实际产物与隔离 SDK 消费。正式认证与实验报告分别产出。

## 3. 技术栈

仅 auto-lang，Spark Linux ARM64。AAC、AAV、AA2R、已锁定 auto-parser-auto 输入、gen-next、Bridge、离线 Cargo、LLD。外仓只读。冻结 RACE 只在兼容恢复和正式对照中使用。

## 4. 需求分析与背景调查

[Design 85](../design/85-aace-native-optimization.md) · [专项顺序](../design/strategy/v06-ace-performance-roadmap.md#order) · [计量与取舍](../design/strategy/v06-ace-performance-roadmap.md#gates) · [总览](../specs/overview.md) · [AAC 服务](../specs/auto-ac/aac-service-boundary.md) · [代际认证](../specs/auto-ac/aac-certification.md)。基面 `master@2753f8ddfe`，实施前在当前已验主线复核。

- [1492](1492-ace-gen1-combined-evaluation.md) 交付配方、拒绝清单与回退方式。没有保留项时只验原配置、否决依据和恢复。实验件始终不能冒充正式 Gen1。
- [M7 证据](../guides/m7-bootstrap-signoff-checklist.md)与 [M8 验收](../guides/m8-candidate-signoff-checklist.md)覆盖不同提交。`tests/aac-gen1/src/bin/gen-next.rs` 分 Compiler、Boot、生成器。`scripts/m8_c1_three_path_recovery.py` 已核三路目标、SDK 和重放摘要，但有历史模板、工具目录和快速选项。`scripts/m8_sdk_package.py` 从仓内装配前端，不能仅凭工具文件名判定候选。
- [M8.5](../design/strategy/v06-m85-delivery-roadmap.md) 另有冻结基面和切换授权。保持正式选项、M8 资源上限、签收要求、跨端节奏和失败门禁。实验验收不得修改既有验收脚本的成功标准。

## 5. 详细设计

1. **独立重建。** 在本案根按 1520 指南准备原路和每个 1492 推荐组合，核真实 Git 提交、依赖锁、标准库、前端、工具、C/Rust 运行库、目标、能力与预算。按 gen1_modules / gen1_compile_modules 和实际新源重新装配，拒绝漏掉优化模块或复用他案预制件。独立目录、无符号链接。对每条路径保存从验过的种子到首个含新实现的试验 Gen1 的全链身份。
2. **代际。** 按 [Design 85 §4](../design/85-aace-native-optimization.md#generations) 冷建；禁 seed 与全部缓存，核编译器、Boot、实际前端输入与生成器。每组 Gen2/Gen3 的 Compiler、Boot 和各自 ABC 原始字节一致，复验五模块与原有多配置语法生成。各代完整 CL、CS、AMP 和 1338 分组判定，差异逐条对照同版关态和独立预期。不能以三代同错充当通过。任何既有失败与具名缺口须单列，禁止减少样本。
3. **先核输入及清理。** 复用 1515 三路机制前先核原脚本 run_path3_frozen_compatible_race。其 cleanup_worktree 有强删、递归兜底和全仓 prune，不能直接用于本案。T-03 先在脚本内按 AGENTS 补逐树守卫和归属核对，限定全新专用根，拒绝预存路径、链接及他案目录。挂载前和 finally 都不得盲删，禁全仓 prune，守卫非 clean 或不可用保留现场并报阻塞。用模拟守卫拒绝和陌生目录反控，核零移除。真实第三路仅由冻结兼容版本恢复历史 AAC 再跨代，禁止改动冻结 RACE。
4. **恢复。** 1515 只消费离线快照。先核 `crates/a2x-rust/examples/prepare_m7_aa2r_closure.rs` 的独立模块清单，逐项对账当前 AAC、AAV、AA2R 和生成器。核四套 HIR、AA2R 实际发射和新增 Auto 模块，旧制备器依赖单列。将已验 snapshot-workspace 内容核对后物化为本案 seed 根下的 workspace，复算文件与摘要。零手改、零外部依赖，在无 Auto 二进制环境离线重建及四组件自证。逐路核产物生成者，要求同组目标、SDK、重放摘要收敛。实验路径另加对真实规则和有效 ISA 的检查，原脚本只调用默认后端时须显式扩展实验调度。不得把默认恢复结果复制给实验组合。保留原始验证和负控，不用 --skip-gen3。
5. **真实消费与关闭。** 按 [M8 SDK 指南](../guides/m8-aace-cli-and-sdk.md) 显式传入各组新件，核重定位后的实际进程、ABC、对象与 ELF。显式 AACE 路径要求零 RACE 前端调用。原脚本省略实现选项的默认 RACE 对照单独运行和记账，不计入 AACE 测量。跑产品五命令、1520 工程与 1492 场景，核关闭、损坏恢复及下一次重开。用 1492 的原样本和统计门复核推荐项。出现退化则撤销该推荐并复验原路，不能据此降低正确性门槛。
6. **交接。** 在 `docs/reports/plan-1522.md`、路线与 1520 指南交付同源重建命令、采用边界、实测和拒绝项，列出相对 M8.5 冻结输入的变化、各站需复验项与负责人。若涉及变动则保留既有冻结件，等待对应站点重验。禁止重写历史标签、签收清单、生产默认或凭 Spark 结果签收 Windows/Aunix。

### 规范增量

无。沿用既有认证、恢复与产品隔离合同。若需变更认证资格、平台或正式格式，另列决策，不并入实验验收。

## 6. 测试设计

以下均待执行。T-02～04 在 1520 的驱动中拟增 bootstrap 套件。由它为每组传递本案新制备工具与输入，依次驱动下列实测。显式设置绝对路径 `AUTO_PLAN_ARTIFACTS="$P"` 和 `TMPDIR="$P/tmp"`。

```bash
cargo run --offline --locked -p ace-a2x-rust --example prepare_m7_aa2r_closure -- "$P/closure"
python3 -B scripts/test_m8_c1_three_path_recovery.py
python3 -B scripts/test_m8_sdk_package.py
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
python3 -B scripts/aace_native_cycle.py --suite bootstrap --root "$P"
cargo t ace-aac-gen1 ace-aac-frontend ace-aac-bridge ace-facade ace-spark-av ace-spark-a2r
```

| 用例 | 路径及关键判据 | 关联 |
|---|---|---|
| V-01 | `gen-next --target linux-arm64 --no-cache` 分别有无 --compiler-entry，另跑 --build-generator。实验组按 1520 显式选父件。核编译器实编 42、Boot 独立 expected_boot_reduction()、全量逐代语料和固定点。篡改一字节、漏模块、错 ISA 或伪造上一代命中均须检出 | AC-01 |
| V-02 | `scripts/m8_c1_three_path_recovery.py --run --sequential --out "$R"`，驱动逐项追加 --previous-ace、--seed-snapshot、--bridge、--lld、--runtime-release-lib、--runtime-dev-dir、--prepare-aav、--prepare-aa2r、--cli、--template-s-project、--template-boot-project、--auto-parser-root 的实际路径。核守卫反控后再运行。按原合同 --validate-receipt，核六件及三路重放。故意缺种子、换快照、漏服务、混用另一组 SDK 应拒绝，不发合格收据 | AC-02 |
| V-03 | `scripts/m8_sdk_package.py --verify-relocated --sdk "$SDK" --workdir "$WORK" --cli "$CLI"`。另以组合显式重跑 build 的 42→43→42、集合和拒绝；核 run 的 i32:42 与零存活、emit-rust 的 value:42、check 首错与 gen-frontend 五模块。普通认证拒实验父件与后代。坏件回退后真实新进程仍消费旧良品 | AC-02、AC-03 |
| V-04 | 对推荐项重放 1492 的 D/B/M 适用分母。逐项切回原路并核来自当前组，原路已变时重新测同版基线。M8.5 报告必须识别实际工具或源码摘要变化 | AC-03 |

不得依赖 1508、1510、1515 等历史材料仍在。第三路若需挂载历史树，保留隔离及逐树守卫，未核守卫不得删除。其他共享修改补对应完整组与消费者。

## 7. 验收标准

- AC-01 · work　V-01 同配置固定点零原始差异，所有代次来源可追溯，无新增失败、误接受或未解释的诊断、资源与执行差异。
- AC-02 · work　V-02/03 三路独立、同组收敛、恢复负控有效，真实 CLI 通过，实验与正式资格零串用，失败及回退无残留。
- AC-03 · work　V-03/04 交付采用或否决的逐场景证据、回退操作、M8.5 差异与未验平台清单。缺测保持待验。
- AC-04 · review　独立复算摘要、重放关键输入、坏件和恢复，核完整分母、告警、遗漏及规范影响。
- AC-05 · merge　复验冻结影响组并集及实际消费者，记录用例、排除、时长、版本、清理及交接。

## 8. 执行步骤

确认后在 Spark 从已验 `master` 建 `$HOME/autostack/.wt/lang-1522/auto-lang`、`plan-1522-dev`。登记唯一材料根 `P="$HOME/autostack/plan-artifacts/plan-1522"` 的 owner、用途、路径和在途状态，核实际依赖与任务跟踪。同树实施与独立复审，主检出仅记进度。

- [x] T-01 work · 接 1492。核 §4 基面、冻结候选、独立恢复与回退表，V-01～04，AC-01～03。
- [x] T-02 work · 接 T-01。在共用驱动实现逐代实编、生成器和行为核对，V-01，AC-01。
- [x] T-03 work · 接 T-02。先核清理守卫与拒绝反控，再制备快照、接入三路与实验收据，重定位新 SDK 并重放负控，V-02/03，AC-02。
- [x] T-04 work · 接 T-03。复验工程、原路和固定组，交 M8.5 差异清单，V-03/04，AC-03。
- [x] T-05 review · 接 T-04。独立审查并写 `docs/reviews/plan-1522.md`，AC-04。
- [x] T-06 merge · 接独立通过。执行 AC-05、合入、报告、更新路线、归档、核里程碑回归及守卫清理。

## 9. 复审记录

2026-12-28 · `stage: new` · `PLAN-1522` · `plan_revision: 1` · `outcome: pass`（仅编制）· `next: work`（须先确认本版，再核 1492 配方与关闭记录）。当前授权限设计与计划。尚未实施、实测或独立复审。
2027-01-02 · `stage: work` · `PLAN-1522 r1` · `executing` · T-01。承接 PLAN-1492 归档（`master@25b4d3f637`），建立专树 `/home/zpm/autostack/.wt/lang-1522/auto-lang`（分支 `plan-1522-dev`）与唯一材料根 `P=/home/zpm/autostack/plan-artifacts/plan-1522`，开展三代固定点、清理守卫加固、三路恢复、重定位 SDK 与 M8.5 差异交接。
2027-01-02 · `stage: review` · `PLAN-1522 r1` · `verdict: pass`（Round 1，审查提交 `2846d21eac`，报告 [plan-1522.md](../reviews/plan-1522.md)）。独立磁盘复算 `Gen2 == Gen3` 零字节固定点与全链父哈希、实跑 `boot-1/2/3`、`--validate-receipt`、`--validate-sdk`、§5.3 逐树守卫清理（18/18）、SDK 单测（11/11）、驱动单测（25/25）、M8 隔离与 4 套 Rust 套件全部通过，0 P0/P1 阻塞，Spec 影响为无。
2027-01-02 · `stage: merge` · `PLAN-1522 r1` · `done`（合入 `60eb83629c`，报告 [plan-1522.md](../reports/plan-1522.md)）。已更新路线与指南 §12、归档至 `docs/plans/archive/1522-aace-optimized-bootstrap-recovery.md` 并完成专树/分支/材料根守卫清理，AACE 性能与四级缓存 10 案专项全线收官。

## 10. 待澄清事项

T-01 由恢复负责人按当前主线确定工具和可恢复提交。任一路无法复建、出现同错或所需站点尚未验收时，具名区分本案阻塞与后续平台待验。
