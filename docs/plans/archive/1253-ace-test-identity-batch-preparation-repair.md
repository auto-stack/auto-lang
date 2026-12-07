---
plan_id: PLAN-1253
status: archived
feature_name: ACE 测试身份、批处理与预备执行修复
author: [Codex]
created_at: 2026-12-06
updated_at: 2026-12-06
plan_revision: 1
current_step: 5
total_steps: 5
depends_on: [PLAN-1066, PLAN-1098, PLAN-1108]
supersedes_spec_components: [docs/specs/auto-test-case/module-selection.md, docs/specs/auto-test-case/feature-organized-corpus.md]
new_spec_components: []
touched_goals: []
---

# [PLAN-1253] ACE 测试身份、批处理与预备执行修复

## 0. 变更摘要

按 PLAN-985 r53 委托，先恢复 1066/A 分母完整性，再修批处理与预备发现。985 自己持有 2b75d5d9e7、43eace8995，负责接收和最终签发。

## 1. 目标

保留 1066 的原 key、源字节和 oracle，让实际消费的 canonical VM 检查受冻结约束。恢复 12 项 ace-batch 的实际判决。预备运行由已验证的 case-parent 产物发现输入。按终态、超时和未执行身份解释 ace-workspace 缺口。

## 2. 架构方案

复用现有 legacy VM 解析、TestCase 已解析作者位置、driver 的预备 env 与 terminal 合同。原组时限、原用例和归档计划保留。超时补证从同身份归档按原组表达式分解，不缩原分母。

## 3. 技术栈

Rust、Python、预备 nextest、Windows Job。独立树 D:/autostack/.wt/lang-1253/auto-lang / plan-1253-dev，材料 D:/autostack/plan-artifacts/plan-1253。先检查其他测试/构建。重任务错峰。

## 4. 需求分析与背景调查

基面 df226395df。参见 [985](../985-ace-m2-certification.md)、[1066](1066-autodown-migration-gap-closure.md)、[固定组](../../specs/auto-test-case/module-selection.md)。执行与修复交接已授权。985 冻结 corpus 有两条共同红，8 个旧页由 f7df8080f5 改为 canonical 跳转，旧冻结未跟随。ace-batch 12 执行，7 条旧围栏、2 条库存断言失败。ace-workspace 3541 个终态和 2083 个未执行身份，重验同组时不得计未完成为通过。

## 5. 详细设计

- A 分母读取实际消费的 canonical VM 投影，限定旧 VM 检查范围。逐条对照历史源、路径、入口、oracle 和适用条件后更新绑定，保持别名和源身份可追。关闭 doc bytes、删除映射与改错 oracle 控制。
- 批处理 pilot 用 load_suite 的已解析位置与独立判决，corpus 的同源测试修改真正被读取的载体。legacy inventory 若旧 VM 行缺判决，先定位行和真实消费者。保留已有 oracle，必要时显式登记已有 smoke，而不把实际缺 oracle 的 required 当通过。
- 固定驱动 prepared 路径向库存层传已备 case-parent；原预备选择应覆盖实际调用，缺失拒绝且不触发构建。普通 legacy 前置准备与运行阶段分列。按 r53 固定归档解释 1800 秒的未执行，逐包/组对账且保母集合原失败。

### 规范增量

| ID | 范围 | 交付事实 | 验收 |
|---|---|---|---|
| SD-01 | docs/specs/auto-test-case/feature-organized-corpus.md | 正式 batch 与冻结读取 canonical 作者/旧 VM 适用身份 | AC-01/02 |
| SD-02 | docs/specs/auto-test-case/module-selection.md | 预备库存只消费已校验工具，超时与补测独立记账 | AC-03 |

## 6. 测试设计

V-01 原 plan1066_a_denominator_integrity 与 plan1066_nc_a1_denominator_tamper_rejected 真跑。移除/变异绑定或 canonical VM 预期应判红。V-02 按 D-1098-02 关账条件独立运行完整 ace-batch 两次，保 15 例独立/批处理对照、K1/K3/K10/tail、错误 oracle/截断/撤销等原负控。V-03 预备输入缺件与合法消费者，原 infra-fixed 及 corpus 中真实 VM 包装器的库存重放，缺件零 lazy build。V-04 原 ace-workspace 归档实际终态计数对账与具名补测。

## 7. 验收标准

- AC-01（work）八项身份逐项回溯，实际源、虚拟路径、检查、oracle 与适用条件等价。原两条过，篡改负控敏感。
- AC-02（work）原 batch 用例和负控均真实执行。原 15 条义务原状分开判。
- AC-03（work）准备身份法定、缺件失败、无运行体补构建，超时与原未执行数不混入绿。新用例≤10 秒，按原预算报告。
- AC-04（review）独立绑定实际提交和上述收据。
- AC-05（merge）交 985 审核可落主提交、范围和实跑终态，按仓库规则沉淀和归档。

## 8. 执行步骤

- [✅] T-01（work）修分母和真实控制，V-01。
- [✅] T-02（work）修 batch/库存，V-02。
- [✅] T-03（work）修预备发现，解释超时和未执行，V-03/04。
- [✅] T-04（review）独立复核。
- [✅] T-05（merge）按审定状态交付并交 985。

## 9. 复审记录

2026-12-06 stage=new，r1，outcome=pass，next=work T-01。当前范围含 1066 两红、D-1098-02 九红、D-1108-02 与 ace-workspace 超时取证。

### 2026-12-06 实施记录

| 批次 | 可由 985 接收的提交 | 已核实的代码与资料 |
|---|---|---|
| A 分母 | `2d30618c2d` | 旧作者文件冻结值与 `c8ed52191a` 完全一致。PLAN-1140 的 `f7df8080f5` 把 8 个旧作者页替换为跳转。逐例对照源字节、虚拟路径、program 入口、`vm-stdout`、stdout 预期字节及 Rust 包装器注解，八条均等价。更新 8 条别名指纹，并冻结实际解析出的作者页、Case 标识、源和 VM 判决投影。保留原分母和侧车。篡改负控加入保持别名原样、仅改 canonical VM oracle 的变体。 |
| 批处理和库存 | `156f3e6947` | 7 条共享的旧围栏路径改为复用库存的原生文档位置解析。库存敏感性用例改为变更 suite 实际消费的内联源，继续独立核查预期，并增加预期变更控制。另一条库存断言依赖 985 已持有的 `2b75d5d9e7`，原输入证据 1,060 条中有 70 条无 oracle，修复后的库存 1,060 条均有 oracle。 |
| 预备输入 | `b13fc763ea`、`3274284b99` | 固定选择声明 legacy Case 父工具，从预备收据校验路径与 SHA 后传给输入发现。缺件或错件在执行发现前失败。兼容的 legacy Rust 组合仍一次调度，加入父工具后仍禁止引入 ACE 专用工具。 |

八个 VM 旧身份为 `24_generics/{001_list_struct,002_to_array,003_filter}`、`28_enum_methods/005_generic_enum_method`、`99_idiom2/m07_ext_method`、`99_spec_dispatch/{000_spec_basic,20_tool_registry,31_tool_exec_with_perm}`。其中 `m07_ext_method` 原为启用，其余七项原为 `#[ignore]`，历史注解与现有注解逐案一致。逐案哈希和注解在本计划材料 `vm-redirect-equivalence.json`。

用 985 已校验的 `auto-case` 只读对照 15 条 pilot 输入。B01–B07/B09/B10/B12 的 `av` 仍来自 `b-scalar.case.ad` 的原围栏，B08/B11 保留 `binding.tsv` 第 29/32 行与原 Auto 文件。D-arithmetic、D-unary、D-group 的 `av-scalar-control` 已从文档第一行的 `## Case` 获取位置。逐项位置与 oracle 哈希见 `batch-original-bindings.json`。该库存证据独立于完整 batch 执行。

### ace-workspace 超时与漏跑对账

- 原 `ace-workspace` 同一归档运行在 `1,800.013 s` 被父截止终止，退出 `124`。工作 CPU 时间 `10,657.766 s`，Job 内存峰值 `10,569,494,528 B`。选入 5,624 项，3,541 项有终态（3,488 通过、53 失败），2,083 项没有终态（20 项有开始事件、2,063 项无开始事件）。无终态最集中的四包为 `ace-core` 1,172 项、`ace-native` 530 项、`ace-semantics-store` 69 项和 `ace-data-conformance` 64 项。原 `ace-workspace` 为失败。
- 同一归档的 A/B/C 补测按身份与漏跑集合取交集，A 为 1,458 通过、2 失败，B 为 504 通过、26 失败，C 为 74 通过、19 失败。合计 2,036 通过、47 失败，2,083 项全部对上独立终态。证据见本计划材料 `ace-workspace-timeout-attribution.json`，源事件在 985 的 `t04/ace-rest-{A,B,C}.jsonl`。这些补测没有改变原组判决，47 项失败由 985 按既有 owner 继续处理。

### 分批验证边界

在独立工作树的验证快照 `cf81b201cd`，将 985 的 `2b75d5d9e7`、`43eace8995` 原样 cherry-pick 到 `3274284b99` 之后；独立交付分支 `plan-1253-dev` 只包含表中四笔修复。主干和 985 工作树均未改动。`git diff --check` 通过。定向 `test_fixed_groups.py -k inventory` 两项通过，合计 `0.014 s`，覆盖从归档读取、缺件、哈希不符、发现阶段不调用构建。兼容组合与 legacy 工具域各一项通过，用时分别 `0.016 s`、`0.015 s`。新增的错件负控由原测试计时器继续记录单项时间。完整验证按 A 分母两条、`ace-batch`、`infra-fixed`、一条实际消费 VM wrapper 的 prepared corpus 顺序串行执行，运行前确认其他工作树没有测试或构建。

| Windows 固定组 | 终态 | 时间与预算 |
|---|---|---|
| `corpus --test-name denominator`（专名选择） | 2/2 PASS，0 未执行。`plan1066_a_denominator_integrity` PASS，`plan1066_nc_a1_denominator_tamper_rejected` PASS。 | 两项分别 `9.839 s`、`9.857 s`。分开记录预备命令 `160.649 s`，执行命令 `12.455 s`，其中固定组阶段 `11.651 s`，归档发现 `0.885 s`，nextest 实跑 `10.734 s`，CPU `18.656 s`，Job 内存峰值 `76,439,552 B`。 |
| `ace-batch` 首轮 | 12/12 PASS，0 未执行。985 记录的 7 条 fence 失败和 2 条库存失败均转绿。 | 预备命令 `126.066 s`，执行命令 `26.695 s`，固定组阶段 `25.971 s`，nextest 实跑 `25.441 s`，CPU `64.797 s`，Job 内存峰值 `321,310,720 B`。变更源/预期独立性见证 `0.074 s`。原三条超过 10 秒的用例为 `legacy_inventory_uses_real_discovery_and_preserves_distinct_engine_obligations`（`12.158 s`）、`batch_fatal_protocol_and_io_faults_reap_tree_and_preserve_not_run_tail`（`18.334 s`）、`batch_real_15_matches_independent_with_k1_k3_k10_and_tail`（`24.896 s`），保留原断言和预算。 |
| `ace-batch` 独立第二轮 | 12/12 PASS，0 未执行。使用同一已验证归档、独立命令和独立结果目录，达到 D-1098-02 两次整组的实跑条件。 | 执行命令 `29.518 s`，固定组阶段 `28.730 s`，nextest 实跑 `28.134 s`，CPU `71.516 s`、Job 内存峰值 `330,297,344 B`。变更源/预期独立性见证 `0.155 s`，前三条原有慢用例分别为 `13.971 s`、`20.941 s`、`27.627 s`。第二轮开跑前无其他大任务，运行后段检测到另一工作树开始构建。 |
| `infra-fixed` 首轮 | 110 项进入执行，9 条错误均为同一环境故障 `missing config value GIT_CONFIG_VALUE_0`，新错件负控已通过。首轮 FAIL 收据保留。 | 命令 `7.337 s`，测试进程 `6.468 s`，CPU `5.891 s`、Job 内存峰值 `102,277,120 B`。复跑仅在进程内移除本次宿主注入的 Git 配置变量。 |
| `corpus --test-name tests::vm_file_tests::test_99_idiom2_m07_ext_method`（prepared 真实 VM 包装器） | 1/1 PASS，消费的输入和见证子运行对账通过。收据显示 `legacy-inventory` 直接调用钉定的 `auto-case.exe`，VM 缓存发现与原测试均通过 `cargo-nextest` 运行归档。 | 预备命令 `2.175 s`（复用已编译产物），执行命令 `18.433 s`。legacy 发现 `7.493 s`，VM 缓存发现 `4.335 s`，nextest 实跑 `3.824 s`，原用例体 `2.906 s`。测试 Job 的 CPU `3.391 s`、峰值 `45,871,104 B`。 |

原固定分母 `n_rows` 保持 1,060 条，只有 8 条的别名哈希和 canonical 投影变化，原 ID、检查和侧车源哈希保持。实跑收据位于 `denominator-prep/` 与 `denominator-run/`。

组合候选另用本树已预备且哈希匹配的 `auto-case legacy-inventory` 读取实际语料，`8.183 s` 返回 1,060 项、0 个空 oracle，执行用例计数保持 0。输出见 `candidate-legacy-inventory.json`。

在清除进程内宿主 Git 配置后，先定向验证所有 `PreparedRunGate` 控制，13/13 PASS，`6.588 s`，覆盖首轮的全部环境错误所在测试及新增负控。源代码和主机全局 Git 配置保持原值；完整 `infra-fixed` 用独立结果目录复跑。

另取真实 prepared `corpus` 的 nextest 发现清单和工具收据，分别删去内存中的父工具记录、把记录的哈希改坏，直接调用实际输入绑定入口。两次均在创建输入目录前给出具名 `PREPARATION_REQUIRED`，用时 `0.005 s` 和 `0.069 s`。取证见 `inventory-direct-negatives.log`。

### 交 PLAN-985 核对

本轮可接收分支为 `plan-1253-dev`，按 `2d30618c2d` → `156f3e6947` → `b13fc763ea` → `3274284b99` 取提交。实跑身份为同树验证快照 `cf81b201cd`，含上述提交及 985 自有两笔修复。`git range-diff` 核实 985 两笔变更按原内容进入快照。985 负责组合复验与签发，`ace-workspace` 原组失败和补测的 47 条失败仍按 985 原清单归属。

截至 `11:38`，D-1108-02 的真实 prepared VM 包装器及真实发现清单的两项输入绑定负控已验证。清理环境后的 `infra-fixed` 整组及对预备清单直接调用 CLI 的扩展负控仍待执行。PLAN-1143 的 Gen2 编译于 `11:36:55` 起跑，预算为 4,200 秒，此前同一步有两次 4,200 秒超时。本树的后续验证脚本保持排队，收据写入 `followup-sequence.log`，T-03 暂不关闭。

2026-12-06 T-03 后续收据补记。验证快照 `cf81b201cdfd09b71a9b39a8687ad38a9eebbcfa` 含交付提交 `3274284b99` 与 985 两笔前置修复。`infra-fixed-clean-env` 110/110，退出 0，命令 13.610 秒；原绑定缺 artifact、错 SHA、缺收据三负控分别退出 2、2、1，均具名 `PREPARATION_REQUIRED`，合计 2.538 秒。原 VM 包装消费者 1/1，原 `ace-workspace` 的 2,083 个未执行身份逐项与补测一致（2,036 通过、47 失败）；正式原组仍记录 FAIL，47 项由 985 按既有分工继续处理。独立核对结果见 `D:/autostack/plan-artifacts/plan-985/current-fix-forward/1253-intake/1253-independent-receipts.json`。T-03 工作验证闭合，T-04 复审和 T-05 交付仍分别执行。

2026-12-06 stage: review，review_scope: final，outcome: pass。独立复审绑定 `3274284b99` 与含 985 两项前置修复的执行快照 `cf81b201cd`，核完 V-01～V-04 实跑、八条身份、三条预备负控与 2,083 条漏跑对账。完整记录见 [1253 独立复审](../reports/1253-independent-review.md)。T-05 待对接 985 前置与交付版合成候选收据。

2026-12-06 stage: merge，outcome: pass（代码与规范已落主）。正式验证快照 c1531c306628e1fec2fb9d9a13a819e4234dbf4e，默认分支源头 c23343d702c4e4e848c690691fe3a2fb97906765，实际落主 733e0d61c2ff190162a5a707bbffacb989bdbc8a。准备 50.447 秒，corpus 240/240、ace-batch 12/12，正式 prepared 阶段 64.638 秒；infra-fixed 113/113，独立 Python 组 16.400 秒。Windows 原适用条件保留。原生结果 SHA-256 700f0f821bd569e9b6d0a1f90c7411a7f9fc2d08aebd146387e4bab0261dd122，Python 结果 SHA-256 b8b1c8a52e27e55a0190a552baf9cff81a54759b10551fbfc13afe983bad30e5。[交付报告](../reports/1253-delivery.md)。985 保留其自身必验缺口。专树已通过 wt-guard 并删除，两个已合并分支已退役；自动审批拦截了计划材料目录删除（blocked by policy），记录暂存 1,068 个文件、190,283,767 字节，后续清理须在允许删除该目录时执行。

## 10. 待澄清事项

无额外产品决策。未取得实跑终态的职责保持待验。
