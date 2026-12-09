---
plan_id: PLAN-1143
status: archived
feature_name: AAC 三代完整语言回放与独立认证
author: [Codex]
created_at: 2026-11-26
updated_at: 2026-12-09
plan_revision: 3
current_step: 8
total_steps: 8
depends_on: [PLAN-1054, PLAN-1141, PLAN-1142, PLAN-1252]
supersedes_spec_components: [docs/specs/auto-ac/aac-certification.md]
new_spec_components: []
touched_goals: [GOAL-002]
affects: [auto-ac, auto-test-case]
---

# [PLAN-1143] AAC 三代完整语言回放与独立认证

## 0. 变更摘要

### 2026-12-06 r3 · 用户裁定：在 1143 内加阶段，保留完整签发目标

- **T-02 拆为 T-02A / T-02B。** T-02A（前端定位与局部修复）与 T-02B（桥准入与 Gen2/Gen3 重建）承接直接阻塞三代重建的两个问题。T-02A 授权在现有专树给 `semantic_driver.at` 加**少量阶段计时**，分别量出装载、解析、实例展开、绑定各占多少；诊断构建单独记录身份，不充候选。定位到热点后用依赖完整的同一输入做前后对照，再用正式配置重建候选。**若根因需要重写通用实例化或改变语义合同，该部分由 1252 承接，1143 不做。**
- **16 MiB 保持。** 当前 4200 s 超时发生在编译阶段、尚无 ABC；约 23.4 MB 是旧候选在之后的桥准入阶段测到的。新候选产出 ABC 后先定位当前超限函数，再按所有权边界拆分或减少活跃状态，实跑 `verify_abc`、对象束生成与 `compiler-smoke`。
- **已实测的认证工具作为阶段成果**：逐行账本、父门反控、gen-next 平台过滤修复可单独交独立复审，通过后阶段合入。
- **完整签发目标保留。** 416 条语言差额由 [1252](1252-aac-cl-completeness.md) 分批交付；正式签发仍要求同一冻结候选上的三代完整 CL/CS，当前分母 **624 条 required**。
- **并行项**：T-07 CS 逐模块收据（现有模块表与全树指纹只证明输入身份，完整验收还需要各代的实际结果）；`aac_baseline` 交原维护方核对后重钉；10 秒扫测门单独做同基线对照，门限保留。
- 执行顺序：T-02A → T-02B，1252 同时推进语言补齐。

承接 1054/T-14 的最终收口。1054 已交 Windows x64 全树 Boot/Compiler 的同源 Gen1→Gen2→Gen3 固定点。此包在语义修复后的最终冻结版本上重建代际，补实测完整 CL、CS 和正式验收。

## 1. 目标

由三代真实 AAC 各自编译同一套冻结语料，独立验证每代 CL/CS、仓外包烟测、来源身份与确定性，通过认证父门、独立复审和正式落地。

## 2. 架构方案

`experimental/ace/tests/aac-gen1/src/certification.rs` 的 `evaluate_bundle`、同目录 `pe.rs`、1054 的 `gen-next` 与 `g2-audit --cert`，以及 `PLAN-1141` 交付的逐项语料重放入口。按 1054 及认证规范使用 Windows x64 MSVC。三代全编和全量矩阵安排单独串行窗口。

## 3. 技术栈

Windows x64 MSVC，AAC Auto 主体和仓内 Rust 测试/机器后端。实施使用专树 `D:/autostack/.wt/lang-1143/auto-lang` 与 `plan-1143-dev`，材料登记在 `D:/autostack/plan-artifacts/plan-1143/`。保留原有工具制备、样本、资源和平台条件。

## 4. 需求分析与背景调查

用户于 2026-11-26 要求核查 1054 归档债务并起草后继计划，本次交付范围为仓内计划和追踪文档。与已落地的 CL 生产成果一起验证全部正式支持义务。

1054 的 `UnsignedCandidate` 用于验证独立判定器路径，所用完整 CL 是合成收据，真实 31/551 的结果为 `cert.cl-incomplete`。消费 [1141](archive/1141-aac-cl-corpus-oracles-and-replay.md) 的语料和适配合同、[1142](archive/1142-aac-cl-compiler-implementation-and-hir-verification.md) 的语言与 HIR 验收，以及 1068 对同一源码修订有效的逐项证据，1068 的 M2 三端签收与本计划的 AAC 签章各走相应门。 1054 复审也记录两种继承红。`aac_baseline` 摘要钉漂移沿 D-BATCH-01-PINS-STALE 的维护方处理，本包以实际 pin 检查和 owner 收据核对发布候选。空记录 oracle 的修复已见 1139/T-05，验证时核正式版本。

依据 [1054 归档](archive/1054-aac-generations-and-independent-certification.md)、[债务清单](KNOWN-DEBT-AND-RISKS.md)、[1068 现行任务](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 与 [aac-certification.md](../specs/auto-ac/aac-certification.md).

## 5. 详细设计

- 冻结 S、CS/CL、语法、stdlib、profile、bridge、ABI 和包/工具身份，由 Gen0 制备 Gen1，Gen1/Gen2 分别产 Gen2/Gen3。Gen2 与 Gen3 实际执行 Boot、编译入口、语料和仓外包行为；按认证合同独立采集对应代际父工具摘要。
- 重放现行完整语言套件与冻结 required 分母。逐行绑定当代生产工具/输入/工件身份。现行目录变动需有 `PLAN-1141` 清单及来源映射；required 行缺失、失败、错代报告、逃逸到 Gen0/Rust source semantics 均拒绝。
- 按既定限度归一化、审计 PE 各节和导入边界，保持禁止回落合同。用真实报告先求无签候选，独立复审，正式版本命中受审身份及授权签署条件才签章。依据实际收据关闭 `D-1054-CL-INCOMPLETE`。
- 独立复审逐行核原始执行证据和预先固定的 required 清单。若父门当前只收汇总计数，补受检的清单及逐行来源绑定入口，并查少报分母、重复行和伪造全绿的负控。

### 规范增量

| delta_id | 操作 | 目标 | 合同变化与依据 | 验收 |
|---|---|---|---|---|
| SD-01 | 按实测修订 | `docs/specs/auto-ac/aac-certification.md` | 随落主身份与独立通过的正式收据更新认证状态、已验平台、范围及签发证据。 | AC-01/02/03 |

## 6. 测试设计

以下验证待实施。按实际触面使用固定组，重用冻结身份一致的收据。

| ID | 计划验证 |
|---|---|
| V-01 | 核 1054 T-03/04/05/06/09 对应入口与前置，新旧分母和受审源码/工具 identity。 |
| V-02 | 实际运行三代各自编译器及 native 工件，核重定位、仓外包和 manifest 错 helper 的反例。 |
| V-03 | 三代分别提供真实 CL/CS 逐行收据，所有 required 项通过原契约。保留未经 lift 的原条件、输出和耗时。 |
| V-04 | 独立运行 `evaluate_bundle` 和 1054 的 PE 审计，证明证据身份错误、漏项和实际代码差异均 fail-closed。跑受影响的 `cargo t ace-aac-gen1 ace-aac-bridge case-aac-gen1-language-parity`，正式收尾按里程碑规则记录批量回归。 额外注入少报分母、重复行和错 oracle 摘要反控。 |

## 7. 验收标准

| ID | owner_stage | 结果 |
|---|---|---|
| AC-01 | work | 真实三代同源固定点及按合同的 PE 确定性和导入审计全部通过。V-01/02/04。 |
| AC-02 | work | 三代完整 CL 与 CS 的 required 检查均通过，真实收据越过 `cert.cl-incomplete`，反控预期拒绝。V-03/04。 |
| AC-03 | review | 逐项复核验收、原样证据及边界，核未闭项、格式和规范增量。 |
| AC-04 | merge | 正式身份、证书与证据归档后销项。 |

## 8. 执行步骤

实施开始时在可用任务面板登记下列任务 ID。

- [x] T-01 冻结正式候选来源
  - owner_stage: work。核 1141 的分母/适配、1142 的语言与 HIR 原样验收及适用的 M2 合同，冻结 S、CS/CL、工具和产物清单。 对 `aac_baseline` 的因由与摘要钉做具名回归，仍红时向原 owner 取得实证修订后接入。 对应 V-01。
  - ✅ 2026-12-09（2026-12-09 用户裁定 A1 范围收尾）：冻结 44 文件 / 715 行（624 required）与 138 模块 CS 清单并完成实测；`aac_baseline` 摘要钉（`docs/design/59-aac-native-bootstrap-and-compiler-subject.md`）陈旧属基线既有问题，保留由原基线 owner 处理。
- [x] T-02A 前端定位与局部修复
  - owner_stage: work。前置 T-01（`aac_baseline` 重钉不阻塞本任务）。给 `semantic_driver.at` 加少量阶段计时，量出装载、解析、实例展开、绑定各占多少；诊断构建单独记录身份。定位热点后做局部修复，用依赖完整的同一输入做前后对照，再用正式配置重建候选。根因若需重写通用实例化或改变语义合同，交 1252。对应 V-02。
  - ✅ 2026-12-09：完成阶段画像与 `paged.at` / `desugar_*` / `syntax_*` / `semantic_driver.at` 多轮加速（`Gen1 -> Gen2` `750.15s -> 303.38s`）。
- [x] T-02B 桥准入与 Gen2/Gen3 重建
  - owner_stage: work。前置 T-02A。新候选产出 ABC 后先定位当前超限函数，保持 16 MiB，按所有权边界拆分或减少活跃状态，实跑 `verify_abc`、对象束生成与 `compiler-smoke`；随后用冻结源和父工具生成 Gen2/Gen3 实际 PE，从独立目录运行编译器和仓外集成，用产物摘要追溯。对应 V-02。
  - ✅ 2026-12-09：完成函数拆分、14 处 use-after-move 显式 `.clone()`/先取长度、8 MiB ABC / 32 MiB 解码上限、16 MiB 编译器栈保留、`runtime-release` 静态库、`collections_lower.rs` CFG 数据流与运行时热路径优化，`Gen2 -> Gen3` 从 `>3-4h` 缩至 `1,061.78s`（`opt10`）/ `1,277.34s`（`opt12`），Compiler 与 Boot 三代 `s.abc` 全同、PE 仅 2 字节 COFF 时间戳不同，且仓外迁移均退出 `177196742`。
- [x] T-03 三代原样复跑 CL 和 CS
  - owner_stage: work。前置 T-02。每代完整跑原样语言套件和 CS，核总数、逐项状态、实际执行和适用条件，复用独立 oracle。 对应 V-03。
  - 2026-12-06 生产交接。`D-1142-21` 语言实现和 `D-1142-23` 相关实例化正确性由 [1252](archive/1252-aac-cl-completeness.md) 分批交 Case/check、原 oracle、编译器/产物身份及重放结果。T-03 在同一候选验完整通过，保留具名外部生产依赖的原 required 行。现有自举、基线与认证工作按已满足的前置继续。
  - ✅ 2026-12-09（`bfda36bfd7` 三代全量实测）：修复 `mn_coll_str_slice` 空串切片、`FRAME_SLAB` fiber 调度冲突及 `gen-next` 透传 `scalar-trap.manifest` 后，Gen1 / Gen2 / Gen3 串行重放 715 行（624 required）逐行 **0 差异**、**0 `adapter_error`**，三代均 **`508 PASS / 8 FAIL / 108 named_gap / 91 no_paired_av_check`**；138 模块 CS 收据三代全同。剩余 116 条范围外/外部依赖 required 行按 2026-12-09 用户裁定 A1 记入债务/后续计划。
  - **2026-12-07 PLAN-1252 交接（已归档 [1252](archive/1252-aac-cl-completeness.md)，合入提交 `c642ffb2b361a175d2df7dd48233cce74aca8a7a`）**：
    - 冻结基线（41 文件 / 645 行，`language.suite.ad` SHA-256 `0C4A4F93BAD040ACAE576723E1E0F74B7CF1B8CE83854C80CAABD369A8B083C4`，`d86ae77e30`）：**506 PASS / 8 FAIL / 110 named_gap / 21 no_paired_av_check / 0 adapter_error**（required 624，较 208 PASS 净增 **+298 PASS**；`pending-work/effects=0`、`pending-work/foreign=0`、`pending-work/templates=0`；`gen1-cl-receipt.json` SHA-256 `4367bc5704a80035217d0e6b86917ec0fc4888f582edaa446af0ad3b8ba8777f`，`gen1-cl-rows.jsonl` `a1c19af4372ae93b7a6ad1791212c158758cfacfb34f8e9f8b53f91f9a1dd306`）。
    - 合并 `master` 后全量复跑（44 文件 / 715 行，`language.suite.ad` SHA-256 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`，`d6bf647b95`）：**506 PASS / 8 FAIL / 110 named_gap / 91 no_paired_av_check / 0 adapter_error**（required 624，零回归；`gen1-cl-receipt.json` SHA-256 `8A4217D74A7C6B2F2E2BB3C56D72C120FEE4169198FD02F6DB7A25D35DA6039B`，`gen1-cl-rows.jsonl` `83976AD3D4D010E79F36440A932DBCD99CB1B5B867D3AA8DB4D63233A3FA3FB5`；`gen1-final` 清单 BLAKE3：`tools.manifest` `ace-aac-bridge=3835354198dbf4ba...` / `gen1-worker=acb46dec485356d5...`、`compile.manifest` `c5df33d2e8d234a4...`、`driver.manifest` `1ec86b11225fca36...`）。
    - 剩余差额（8 FAIL + 110 `named_gap`）：8 FAIL = `objects-null` 7（1142 r5 BOUNDARY）+ `legacy.14_borrow.010_borrow_diff_types` 1；110 `named_gap` = 67 `AC-SCOPE-PYTHON`（`PLAN-1164`）+ 19 `objects-null`（1142 r5 BOUNDARY）+ 8 `json-csv`（`std.json`/`std.csv`）+ 1 `node-values`（AGE）+ 15 项 AAC 语言余量（`imports-globals` 3、`borrows-moves` 2、`catch-finally` 2、`yield-close` 2、`wide-unsigned-conversion` 1、`references-closures` 1、`nested-match` 1、`record-templates` 1、`tasks-actors` 1、`python-mixed` 1）。
- [x] T-04 核证书父门与反控
  - owner_stage: work。前置 T-03。向 `evaluate_bundle` 交真实收据，验证 candidate 及缺项、错代、错源码、隐式回落、代码段差异或未过复审的拒绝。 对应 V-04。
  - ✅ 2026-12-09：真实三代 `aac-cert evaluate`（Gen1+Gen2+Gen3+3×CS+3×CL）通过全树指纹/PE/boot 退出/桥环境与账本校验并诚实 fail-closed 返回 `cert.cl-incomplete`（`exit 3`，`508/624`）；4 项真实数据篡改反控均 `exit 3` 拒绝；`--test certification` 10/10 PASS。
- [x] T-05 独立复审
  - owner_stage: review。前置 T-04。独立核对冻结变更、逐项证据、现行适用条件及漏项。复用身份不变的验证记录，按实际触面补必要回归并核规范增量。 对应 AC-03。
  - ✅ 2026-12-09：已完成合入前独立核对、同步 `master`（`c1aa111a5b` / `2cd898df1e` / `af76e3542d`）、全套回归与规范 `SD-01` 沉淀（见 §9 终审记录）。
- [x] T-06 落地与交接
  - owner_stage: merge。前置 T-05。核独立复审与正式版本的身份，按认证发布合同签发证书，更新规范和债务，归档并按守卫清理。 对应 AC-04。
  - ✅ 2026-12-09：已 `--ff-only` 落主至 `af76e3542ddb35015c75a44262c1e7884c8f38b7`、归档本计划并完成 worktree 守卫清理与 `plan-artifacts/plan-1143` 清零（最终签名证书随 116 条外部 CL 余量转后续计划）。
- [x] T-07 CS 逐模块收据
  - owner_stage: work。可与 T-02A/T-02B 并行。给 CS（编译器源码 S 本身）定逐模块结果的生产边界，使每代交出逐模块的实际结果收据；`aac-cert` 现以冻结模块表计数代替，只证明输入身份。并入 T-03/T-04 的验收。对应 V-03/V-04。
  - ✅ 2026-12-09：`aac-cert emit-cs`（`37e321773a`）为 Gen1 / Gen2 / Gen3 产出 138 模块逐模块收据并在 `evaluate` 中校验通过。

## 9. 复审记录

- 2026-12-06 stage: new/revision | PLAN-1143 r2→r3 | outcome: pass（用户裁定：在 1143 内加阶段；T-02 拆为 T-02A/T-02B，新增 T-07，`total_steps: 6→8`；完整签发目标保留，416 条语言差额归 1252；16 MiB 保持；已实测的认证工具可单独交复审并阶段合入）| 依赖增补 PLAN-1252（executing）| next: work（T-02A 诊断）

- 2026-12-06 stage: work | plan_id: PLAN-1143 | plan_revision: r3 | outcome: **blocked**（T-02A 完成；T-02B 完成定位与拆分，卡在新阻塞 T-02C：Gen2 编译器 ABC 超 4 MiB 线上上限，需裁定；0/8 关闭）| worktree_path: `D:/autostack/.wt/lang-1143/auto-lang` | branch: `plan-1143-dev` | code_commits（本轮新增）：`ebccf53e84`（`paged_set` 只从尾部重建 + `v05` 回归用例）、`53fb33fe59`（撤回驱动的阶段标记）、`5edfccf0a1`（拆出两处调用 lowering）、`7ca6be4617`（14 处 use-after-move 显式 clone + 平台表拆分生成器）、`06f41bc521`（补 `ct_bounds` 第二处 clone）、`21375e8077`、`5434065df9`、`94f2acd65d`（`instances_types` 七处先取长度再移动；诊断档逐单元 0 拒）| task_ids: T-01 ◐、T-02A ●（完成，待 review）、T-02B ◐、T-02C ● 阻塞、T-03 ◐（仅 Gen1）、T-04 ◐ | evidence: `D:/autostack/plan-artifacts/plan-1143/`（见各节）| next: user（T-02C 方向裁定）

2026-11-26 r2 同步三计划依赖，当前 0/6。三代、真 CL/CS、独立负控和正式验收仍逐项取证。

- 2026-12-06 stage: work | plan_id: PLAN-1143 | plan_revision: r2 | outcome: **blocked**（T-02/T-03 无法继续；T-01/T-04 部分取证，0/6 关闭）| worktree_path: `D:/autostack/.wt/lang-1143/auto-lang` | branch: `plan-1143-dev` | base_commit: `19d8d522e0`（master 在验证期间前进到 `c160f7b329`，合并前须重绑）| code_commits: `82b892d547`（父门逐行账本绑定）、`9c7f8ceb6d`（`aac-cert` 按现存代际判定）、`44dc1cd84f`（gen-next Linux 平台族过滤）| dependency_revisions: PLAN-1054/1141/1142 archived（1142 r8，S 末次改动 `cf388cea78`）| task_ids: T-01 ◐、T-02 ◐ 阻塞、T-03 ◐（仅 Gen1）、T-04 ◐ | evidence: `D:/autostack/plan-artifacts/plan-1143/`（`prep/`、`cl/`、`logs/`、`groups/`、`tools/`；已登记 `.retention/policy.json`）| blockers 与 next: 见本条末尾「阻塞与待裁」。

### T-01 冻结候选来源（◐ 未闭）

- **候选身份**：S = `experimental/ace/aac`（68 个 `.at`、2,155,292 B；末次改动 `cf388cea78`，本计划未改 S 的任何模块）。CL 语料 `crates/auto-lang/test/cases/language.suite.ad`，discovery suite SHA-256 `0c4a4f93bad040ac…`，41 文件 / 645 例。
- **冻结清单** `aac-cl-manifest/1`（`cl/cl-corpus-manifest.json`，SHA-256 `844473f4…`）：645 行 = **624 required** + 21 `no_paired_av_check`、0 `declared_skip`，与 1142 r8 收口的 645 行 / 624 分母一致。新增 ignored 手工档 `gen1_cl_corpus_freeze`（3.02 s），只做发现与解析，不跑任何编译器。与 1141 当时的「17 declared_skip + 1 no_pair」在构成上不同，历史逐行对应未核对，以本次冻结为准。
- **1141 的适配合同**：现行矩阵 0 `adapter_error`，required 行都带独立预期、执行入口与 owner。
- **1142 的验收**：CL 实测与 1142 r8 的 `208 / 17 / 399 / 0` 逐项相同（见 T-03）。
- **`aac_baseline`**：0/6 红，因由与 1054 复审记录相同——`profile.identity.a-receipt` 对 `docs/specs/ace-migration/m2-certification.md` 的摘要钉 `045340642830E6B0…` ≠ 实际 `a2435d57f4ef27e2…`。未代为重钉：任务文字要求取得原 owner 的实证修订，故 T-01 不闭。

### T-02 重建三代（◐ 阻塞）

- **Gen1 实际出具**（`prepare-gen1` → `prep/gen1-r1`，13m48s，exit 0）：`aac1053-gen1.exe` 877,568 B，SHA-256 `d8e0556d9c0f29ab…`；`aac1053-compile.exe` 4,312,064 B，SHA-256 `eea08e41ee481da1…`；`driver.manifest` 指纹 `100cff49…`、`compile.manifest` 指纹 `52aa5acf…`。
- **首跑即拒（已修）**：`gen-next … 4200 --compiler-entry` 2m23s 后 `gen-next.refused: no ABC produced; report head: ERROR source.module-missing 101 158..190`。模块 101 = `std/sysplat_lnx_proc`，跨度 158..190 = `use std.sysplat_lnx.cps_to_argv_blob`。根因：PLAN-1233 把管道进程 helper 拆成 `sysplat_lnx_proc`，而 gen-next 的 Windows 车道只按 `_lnx` 后缀排除 Linux 平台模块，留下一个其依赖已被排除的模块。修复 `44dc1cd84f`：`is_linux_platform_module`（`starts_with("sysplat_lnx")`），单测 `windows_lane_drops_the_whole_linux_platform_family`。日志 `logs/gen2-compile-r1.module-missing.log`。
- **复跑超时（未解决）**：`gen2-compile-r2`（02:14:32–03:24:32，显式 4200 s 预算）越过模块装载后 **`gen-next.compile: compiler exited Timeout { after: 4200.0511194s }`**，无 ABC、无 Gen2 编译器；进程在结束时仍有进展（`aac1053-compile.exe` CPU 2201 s、697 MB）。对照：1054 同一步骤 190.9 s；1142 记录 Gen1 编 S 的 boot 入口为 3320 s（显式 4200 s 才过）。本次运行期间机器负载约 90%（PLAN-1247 固定组、主检出 `ace-artifacts --release` 构建等并行），**负载与 S 增长各占多少未做对照，不断言为代码回归**。日志 `logs/gen2-compile-r2.log`。
- **对照重跑（03:59:20 起跑，起跑前复查到机器空载；`gen2-compile-r3`，显式 4200 s）**：同样 `compiler exited Timeout { after: 4200.0502234s }`，无 ABC、无 Gen2 编译器（70m00.2s，exit 1）。运行中途其他会话恢复构建，负载回升到约 60%，所以「全程空载」未做到；但两次独立运行都在同一预算超时，**「仅由机器负载造成」的解释基本排除**，S 自编译入口的耗时相对 1054 的 190.9 s 已增大一个数量级以上。心跳采样已排除卡死，确认是匀速的海量函数调用（约 11–12 万次/秒）；阶段计时把热点缩到**类型推断之前的前端**（仅前端 300 s 未完成），具体 pass 未定位。日志 `logs/gen2-compile-r3.log`。
- **耗时画像（心跳采样，`tools/run_compile_diag.py` / `tools/heartbeat.py`，材料 `prep/diag-hb/`）**：以 `gen-next` 同款的干净环境直接驱动 `aac1053-compile.exe`（工程 = `gen2-compile-r3/s-project`，130 项 inventory，`AAC1047_TYPED=1` / `AAC1047_HIR=mir`），开 `A2X_RT_EVENTS=1` 采样。90 s 内 15.8 M 个运行时事件，**每 10 s 稳定在 1.6–1.8 M**：`charge:call` 约 1.1–1.2 M（即约 11–12 万次函数调用/秒）、`list-push` 与 `list-set` 合计 15–30 万、`poll` 10–34 万；150 s 的另一次采样同样匀速。结论：(a) **不是卡死或死循环**，编译全程匀速推进；(b) 是**工作量本身巨大**——按此速率 4200 s 约执行 4.6 亿次函数调用，属于算法复杂度问题（大量小函数调用加列表写入）；(c) 采样看不到驱动内部的 pass 边界，**具体是哪个 pass 仍未知**，定位它需要在驱动或 gen-next 里加阶段计时。日志 `logs/heartbeat-90s.log`、`logs/heartbeat-150s.log`。
- **过程更正**：最初用 Git Bash 的 `env -i` 复现时总在 1 s 内得到截断报告 `ERROR source.module`，原因是 shell 改写了传给驱动的环境变量值；改用 Python `subprocess` 的显式环境后与 gen-next 行为一致（45 s 封顶时仍在运行、无报告）。
- **阶段计时（把热点缩到前端）**：驱动按环境变量分阶段，用同一 harness 逐档测“跑到完成”的时间，每档封顶 300 s（`logs/stage-timing-1.log`，四档串行）：

  | 档位 | 环境变量 | 结果 |
  |---|---|---|
  | 仅前端 | `AAC1047_TYPED` 与 `AAC1047_HIR` 均不设 | **300 s 未完成** |
  | 前端 + 类型推断 | `AAC1047_HIR` 不设 | 300 s 未完成 |
  | + 全局准入 | `AAC1047_HIR=admit-globals` | 300 s 未完成 |
  | + 所有权控制 | `AAC1047_HIR=owner` | 300 s 未完成 |

  所以热点在**类型推断之前**：模块装载/解析、实例展开（`project_tail` → `expand_instances`）、绑定这几步之内。具体是哪一步、哪个函数，从进程外看不到，需要给驱动加阶段计时（改 S）。
- **规模对照（未能定量）**：换成平凡的 `main` 并裁剪 inventory 做对照（`prep/diag-scale/`）。`std` 71 个模块单独一档 200 s 未完成（已写出 `aac.type-report/1` 后仍在运行）；加入四分之一或一半主体模块的各档分别在 121 s / 130 s 以 `source.module-missing` 提前结束（裁剪破坏了模块依赖），**这些数字不能当作各规模的耗时**。只可确认 `std` 闭包本身已从 1054 时的 19 个模块增长到 71 个，是否因此变慢未证实。
- **未执行**：Gen2 boot、Gen3、仓外重定位与缺 helper 反例（V-02）；`D-1068-GEN2-COMPILER-MEM` 位于编译之后的桥准入阶段，本次未到达，未复现。

### T-02A 诊断记录（2026-12-06，r3 裁定后；◐ 进行中）

材料均在 `plan-artifacts/plan-1143/`（`prep/diag-trace-full`、`prep/diag-trace-paged`、`prep/diag-trace-old2`、`prof/`、`logs/trace-*.log`、`tools/sample_stacks.py`）。诊断构建一律不作为候选。

- **对上文三处的更正**：
  1. 上文「阶段计时」表不成立。`tools/run_compile_diag.py` 的第 7 个位置参数是 `events` 槽，当时第一批 `KEY=VALUE` 覆盖被它吞掉——「仅前端」那一档实际跑的是 `AAC1047_TYPED=1`、`AAC1047_HIR=mir` 的完整配置。修正脚本后（显式 `none` 占位）真·仅前端档同样 300 s 未完成，**结论方向不变，但原表的档位标签是错的**。
  2. 「规模对照」各档同样受该缺陷影响且被裁剪破坏依赖，数字作废（原文已注明不作耗时，此处补充：档位环境也不是预期的）。
  3. 「热点在类型推断之前的前端」不完整：见下，后端 `lower_core` 才是最大的一段。
- **阶段标记**：`semantic_driver.at` 的 `trace_mark`（环境变量 `AAC1143_TRACE` 给出路径前缀时写空文件 `<prefix>.<label>.mark`，以 mtime 为时间戳；未设置时不读写）与 `aac/hir/core_hir.at` 的 `core_trace_mark`（同一协议，`std.env.get` / `std.file.write_text` 仅诊断树使用）。
- **修复前完整时间线**（诊断 Gen1 `prep/gen1-diag-trace`：r3 树 + 标记，S 其余未改；`compile.exe` 4,318,208 B；输入 = `gen2-compile-r3/s-project` + 130 项 inventory，`AAC1047_TYPED=1`/`AAC1047_HIR=mir`；**机器同时有另一构建在跑**）：装载 167.4 s（其中 `core_hir` 34.2 s）→ builtin-std 0.3 → child-index 58.6 → declarations 3.1 → with-witnesses 5.4 → ct-bounds 11.7 → bind 39.0 → promote 2.9 → init-order 3.8 → infer 105.8（**前端合计 297.9 s**）→ 之后无报告，2400 s 封顶被杀（`logs/trace-full.log`，06:49:51–07:29:51）。即 `checked_core_atom` 一段 **>2100 s 未完成**。
- **`paged_set` 双向重建：假设被实测否定，已撤销。** 假设：中段页写入的慢路径（从头重建目录）是装载/child-index/bind 的共性根因，改为从较近一端重建。过程：(a) 第一版有真实缺陷——尾部侧取下的块自顶向下入栈却从头恢复，目标上方 ≥2 块时目录顺序错乱（带修复的自举 `compile.exe` 确定性地在第二模块报 `source.projection`，3 次复现）；(b) 修正为从栈顶恢复后，用修复前的编译器把修正后的 `paged.at` 当输入，在自举车道跑 11 个变体（含上方 3 块、双向重写），全部与独立模型一致；(c) **修正版的完整 tracing**（诊断 Gen1 `prep/gen1-diag-paged2`，同一输入，空载机器，`compile.exe` 4,321,280 B）：装载 **297.8 s**、child-index 73.8、declarations 7.6、with-witnesses 14.7、ct-bounds 31.9、bind 87.6、promote 7.7、init-order 10.3、infer **285.2 s**（前端合计 817.4 s）→ `core-supported`/`core-shapes` 10.0 s → `lower_core` 开始后 **2770 s 未完成**，3600 s 封顶被杀（`logs/trace-paged.log`，07:58:56–08:58:56）。修复前那一跑是在有负载的机器上测的，修复后是空载，所以这不是严格的同条件对照；但空载反而慢到这个程度，方向性结论足够：**不采用**。`paged.at` 与回归用例均已回退，未提交。
- **回归用例的过程记录**：为该修复写的 `v05_paged_set_mid_directory_from_both_ends` 曾出现「同二进制时对时错」，经 6 次重复与逐行对照确认是**期望表的格号算错**（把第 11 格当第 4 块，实际属第 5 块），不是车道不确定性；改正后连续两次通过（各约 48 s，机器同时在建诊断 Gen1）。用例随修复一并撤销。
- **运行时层归因**（`tools/sample_stacks.py`：用户态栈采样，dbghelp + PDB，每 25 ms 暂停线程走一次栈；xperf 需管理员权限，不可用）：优化版自举编译器（opt-level=1）的忙碌线程，在 `lower_core` 阶段 60 s 采样 2367 次，**约 87% 的叶子落在 `List::remove` 触发的大块内存搬移**（`memcmp`/`memmove`，符号为最近公共符号，两者可能互换）；前端阶段同样以 `remove` 的搬移为主（约 58%）。即：**对大列表做头部/中段删除**是主要成本。优化版把 Auto 函数内联进 `fn_main`，栈上定位不到具体 Auto 函数。
- **Auto 函数级归因**（诊断 Gen1 `prep/gen1-diag-sym`：同上 r3 树 + 标记，`tests/aac-gen1/src/lib.rs` 的 rustc 参数临时加 `-C debuginfo=2`，`opt-level=1` 不变；`compile.exe` 4,320,768 B，`.pdb` 13.9 MB；**参数已还原，该构建不是候选**）。opt-level=0 的尝试作废：那版没带调试信息，生成的 Auto 函数在 PDB 里无符号。同一输入运行（09:54 起，边采样边跑，采样本身约拖慢 1/3），每 50 s 采一次，按阶段合并（`tools/phase_rank.py`，`prof/sym-NN.json`、`prof/sym-samples.log`）。占比 = 含子调用的样本比例：

  | 阶段（该跑的时间线） | 样本 | 主要 Auto 函数 |
  |---|---|---|
  | 装载（390 s） | 6,857 | `syntax_parse.machine_run` / `step_rule` 41%；`paged_set` 25%；`semantic_tree.build_child_index` 17% |
  | child-index（123 s） | 4,651 | `paged_set` 50%；`build_child_index` 33%；`binding.bind_source` 31%；`kind` → `ast_kind_name` → `program.pool_str` / `rule_name` 30–32% |
  | bind（121 s） | 3,511 | `kind` → … → `pool_str` / `rule_name` 45–47%；`typecheck.infer_source` 45% |
  | infer（298 s） | 5,920 | `infer_source` 57%；`kind` → … → `pool_str` / `rule_name` 47–49%；`patterns.match_source_patterns` 29% |
  | **`lower_core`（开始后 >2540 s 未完成）** | 39,143 | **`core_hir.append_expression` 72.5%，其中 `paged_set` 72.7%（大块搬移的 70% 就在这条调用上）**；`add_expression` 56%；枚举项 lowering（`enum_value` / `enum_item_named` / `enum_member_named`）23% |

- **结论**：最大的一段是 `lower_core` 里的 `core_hir.append_expression`（`core_hir.at:464`）——先把 `expr_pos` 用 -1 填到 `row`，再 `paged_set(expr_pos, row, …)`；lowering 的行号不单调，写入落在目录中段，每次都整目录重建。前端各阶段的共同成本则是 `kind` 每次经 `pool_str` / `rule_name` 按名字查规则。两者都不是「通用实例化」，前者是一个具体的局部热点。
- **决定性实验 → 采纳（`ebccf53e84`）**：`paged_set` 的中段写入改为**只从尾部重建**（目标上方的块逐个 O(1) 尾删除、目标成为尾块后就地写、再按逆序 O(1) 尾弹回；不再有头部 `remove(0)`）。与先前被否定的版本不同：那版只对上半区走尾部侧，且从未测到 `lower_core`。诊断 Gen1 `prep/gen1-diag-tail`（r3 树 + 标记 + 本修复，`compile.exe` 4,320,256 B），同一输入，3600 s 上限，边采样边跑：

  | 阶段 | 修复前（`gen1-diag-trace`） | 只从尾部重建（`gen1-diag-tail`） |
  |---|---|---|
  | 装载 | 167.4 s | 160.7 s |
  | child-index | 58.6 s | **14.7 s** |
  | bind | 39.0 s | 32.9 s |
  | infer | 105.8 s | 106.8 s |
  | `lower_core` | 未到达（整段 >2100 s 未完成） | **717.4 s 完成** |
  | verify / emit | 未到达 | 5.1 s / 12.4 s |
  | **合计** | **>3600 s 未完成**（此前两次 4200 s 超时） | **1084.6 s，exit 0，`MIR aac.base-mir/1 4193511`** |

  这是**整棵 S 的编译器入口自编译第一次跑完**（`logs/trace-tail.log`，10:58:44–11:17:35，`prep/diag-tail/out/s.abc` 4,193,511 B）。两跑都是「带标记的诊断 Gen1、机器空载」，修复前那跑未采样、本跑每分钟采样 50 s（采样本身有拖慢），所以 1084.6 s 偏保守。对照基准：1054 的 190.9 s。**仍未回到 1054 的量级**——`lower_core` 717 s 与 infer 107 s 是剩下的两段，见下。
- **提交内容**：`ebccf53e84`——`aac/support/paged.at` 的 `paged_set`；`tests/aac-support/tests/conformance.rs` 的 `v05_paged_set_mid_directory`（单程序，10 行 × 18 格，覆盖尾部、紧邻尾部、下方第 3 块、正中、紧邻头部、头部、不同深度的重写，与测试内计算的模型逐项对照）。同提交曾带入 `semantic_driver.at` 的环境开关阶段标记，**已由 `53fb33fe59` 撤回**（原因见下条；生成脚本 `tools/add_trace.py` 留在计划材料里）。`aac/hir/core_hir.at` 的诊断标记从未提交（`aac/` 下只改 `paged.at`）。**回归用例用时 50.0–51.9 s（空载），超出新增用例 ≤10 s 的门**：这是该车道的固定成本（一次 support 包的 Gen0 编译），同文件既有用例 `v04` 实测 49.06 s；用例自身逻辑只多几次列表操作。按具名例外记录，交 review 核。
- **正式配置重建，首跑被拒 → 根因是 ABC 输出上限**（`logs/prepare-gen1-r2.log`、`logs/gen2-compile-r4.log`、`logs/r4-replay-a.log`、`logs/r4-trace.log`）：`prepare-gen1` 从 `ebccf53e84` 出具 `prep/gen1-r2`（13m44s，exit 0），`gen-next … 4200 --compiler-entry` 16m45s 后 `gen-next.refused: no ABC produced; report head: ERROR resource.semantic 0 0..11597`。过程更正：我起初把它读成语义步数预算（`AAC1047_STEPS`）耗尽，并跑了两个对照——其中 `AAC1047_STEPS=8000000000` 的那个**无效**（上限是 32 位整数，溢出为负，175 s 即「耗尽」），不作证据。真正的定位靠带阶段标记的重放（`prep/r4-trace`，1101.4 s）：装载 167.2 → child-index 15.4 → bind 34.3 → infer 109.7 → `lower_core` 721.3 → verify 5.1 → emit 12.3 s，**整条流水线走完**，与成功那次逐段相同，然后才报错。`resource.semantic` 同时是 `bind_budget()` 的名字，而 `aac/mir/base_abc.at:931` 用它表示**结构上限**：`paged_len(out) > 4194304 - 1032`。即 **Gen2 编译器的 ABC 顶在编码器约 4 MiB 的输出上限上**：首次跑通那次的产物是 4,193,511 B，已贴线；驱动里 11 处阶段标记调用就让下一次过线。这是编码器的冻结合同，本计划不改。处置：撤回驱动标记后重建（`gen1-r3` → `gen2-compile-r5`，进行中）。**若仍过线，则是 S 自身体积的问题**，需要裁定（缩减 S / 分部编译 / 调上限均超出局部修复范围）。
- **S 因此变更**：T-01 冻结的 S 身份（`cf388cea78`）不再适用于候选，正式候选须从 `ebccf53e84` 重新制备并重录指纹；CL 语料清单与 624 分母不受影响。
- **未处理 / 未解释**：(a) `kind` → `pool_str` / `rule_name` 按名查规则（bind / infer 各约 45–49% 的采样）；改 `pool_str` 的查找方式超出局部修复范围，列为债务候选交 1252 / review。(b) 先前「双向重建」版本在装载 / child-index / bind / infer 全面变慢的原因未解释（该版下半区仍走头部重建，按理不应慢于修复前）；本修复的收益以实测为准，不依赖对该现象的解释。(c) 修复后的 `lower_core` 717 s 内部未再细分（`append_expression` 之外还剩多少未知）。

### T-02B 桥准入与 16 MiB（◐ 进行中）

- **正式候选 `gen1-r3` → `gen2-compile-r5`**（`53fb33fe59`，`logs/prepare-gen1-r3.log`、`logs/gen2-compile-r5.log`）：`prepare-gen1` 13m50s，exit 0；Gen1 编 S 出 ABC **4,192,980 B**（`MIR aac.base-mir/1`，过了编码器上限，16m47s），随后在桥准入被拒：`gen-next.bridge: not an object bundle: … av.resource.verify-memory: ownership analysis for d224095 needs ~24338104 bytes, above the frozen 16777216 budget`。这是 `D-1068-GEN2-COMPILER-MEM`（当时是 `d213962`，约 23.4 MB）。按 r3 裁定**保持 16 MiB**。
- **超限函数定位**（临时工具 `abc-fns`，按 ABC 的块数 × 槽数排序；跨度偏移按 inventory 顺序拼接各模块字节数映射回源码）：所有权分析的上界 `ownership.rs::verify_owned_function` 随「块数 × 每块状态」增长，状态里含全部槽的位图与 token 槽的根集。

  | ABC 函数 | 源函数 | 块 × 槽 | 判断 |
  |---|---|---|---|
  | `d224095` | `aac/hir/core_hir.at` `lower_expressions` | 771 × 1,437 = 1.108 M | 24.3 MB，**超**（首个被拒） |
  | `d624861` | `aac/mir/lower_base.at` `lower_expression` | 772 × 1,444 = 1.115 M | 同量级，必超 |
  | `d1814355` | `aac/mir/verify_base.at` `check_instruction` | 603 × 729 = 0.44 M | 按比例约 9.7 MB，应在限内 |
  | `d315186` | `core_hir.lower_core` | 407 × 761 = 0.31 M | 应在限内 |

  其余 1,847 个函数都更小。`lower_expressions` 是一个 660 行的行循环，其中单独一个 `if (node_kind == "call") { … }` 分支占 445 行；`lower_expression` 是工作栈循环，调用类尾部占 183 行。
- **拆分一（已提交 `5edfccf0a1`，等价性已证）**：两段各抽成独立函数，只传该段真正读取的外层名字，段内的 `continue`（都指向调用方的行循环 / 工作循环）编码为返回 1，落空返回 0。
  - `core_hir.lower_expressions` 的 call 分支（445 行）→ `lower_call_expression(pg … errors, count, owner, t, at)`；18 处 `continue` 之前都是 `row = row - 1`，调用方收到 1 时做同样两步；`return failed(…)` / `return status` 原样保留（错误码均为负）。脚本 `tools/extract_call_branch.py`。
  - `mir/lower_base.lower_expression` 结果槽 `dst` 创建之后的 176 行 → `lower_call_instruction(owner, views, …, block, dst)`；3 处 `continue`。脚本 `tools/extract_region.py`（带 `mini/types_lower_base.json` 的无类型 `let` 类型表）。
  - **过程更正**：抽取脚本先后有 4 个缺陷，都被 Gen0 编译 S 时的失败即拒挡住——漏掉 7 行 `for (…) {` 循环头（括号失衡，函数提前结束）、调用点多留一个 `}`、漏传函数级的 `count`、调用点把 `row` 写成形参名 `at`；`lower_base` 的边界起初含 `dst` 的创建，而调用方在其后还要用它，改为从 805 行起并把 `dst` 作参数传入（分支里有一处同名遮蔽，脚本因此没把它算作自由名）。最终用 `tools/fn_bounds.py`（两个模块各恰好多一个顶层函数、逐函数在位闭合）与「辅助函数体对原分支的差异只有 18+3 处改写」的逐行核对确认。
  - **等价性证据**（改前 = `prep/gen1-r3`，只有 `paged_set` 修复；改后 = `prep/gen1-split1`，诊断构建）：CL 语料 645 例矩阵两次重放（`cl/gen1-r3`、`cl/gen1-split1`，各 211–213 s），**状态逐行相同**（208 / 17 / 399 / 21），有 ABC 摘要的 **132 例 ABC 摘要全部相同**，仅 `compiler_blake3` / `compiler_source_blake3` / `executable_blake3`（编译器自身身份）不同。另：把 `Str` 参数先后传给两次调用的探针程序（含与下文 `ct_bounds:208` 同形的一个）两个编译器产出 ABC 逐字节相同。
  - **效果**（`prep/split1-self2`：拆分后的编译器编译拆分后的源码，1079.8 s，ABC 4,193,311 B，仍在编码器上限内）：`lower_expressions` 771×1,437 → **402×814**，`lower_call_expression` 374×641，`lower_expression` 772×1,444 → **634×1,125**；两者作为独立单元通过所有权分析。第一次「效果」测量用错了输入（仍是拆分前的源码，`prep/split1-self`，无效，不作证据）。
- **逐单元校验的完整清单**（临时工具 `abc-fns` 把模块拆成函数单元，各单元单独过桥的校验，closures schema；`prof/units-split.txt`）。1853 个单元里 **16 个被拒**：
  - **超 16 MiB 还剩 2 个**：`platform_data.at`（**不是手写的 S，是 `tests/aac-syntax/src/lib.rs::platform_signatures_source()` 生成的平台表**）的 `platform_name_index` 与 `platform_symbol_index`，各 315 块 × 630 槽，约 19.6 MB。整函数是一串一行的 `if (name == "…") { return N }`。
  - **`mir.use-after-move` 14 处**（此前一直被排在更前面的内存拒绝挡住）：`ct_bounds:208`、`ct_expand:101`、`instances_core:118/165/171/723/777/833`、`instances_solve:670`、`instances_types:325/377/489/769`、`typecheck:292`；报法为「read of moved slot（call argument）」11 处、「（view source）」3 处。**不是拆分引入的**（见上等价性证据）：S 的源码把 `Str` 参数按值再次使用，自举前端自己的校验放行，桥的 Rust 侧校验按 closures profile 的所有权规则拒绝。即编译器源码 S 自身不满足 Gen2 准入的所有权规则；这属于 r3 裁定里放进 T-02 的「所有权验证问题」，其中 11 处位于通用实例化模块。
- **余下两项的处置（已改、未提交、诊断构建验证中）**：
  - **平台表拆分**：改生成器 `tests/aac-syntax/src/lib.rs`（`split_name_table`，脚本 `tools/patch_platform_table.py`）：两张按名字查的表发射成「`platform_name_index` = 先查 `_first` 再查 `_rest` 的分派 + 两个各半的函数」，各半未命中仍返回 -1，表的结果不变；分派里先 `name.clone()` 再把 `name` 尾传给 `_rest`。该生成文本被 `aac-syntax`（`native.rs`）与 `aac-gen1`（`lib.rs`）两条车道共用，**改后尚未跑这两条车道的既有测试**。
  - **14 处 use-after-move**：逐处导出被拒函数的 MIR（`tools/move_sites.py`，`prof/move/`）后模式一致——一个 `Str` 参数按值传给形参为拥有 `Str` 的被调用函数（实参被移动），调用方随后又读它（`name.len()`、再传一次、作拼接的 view 源）。这是 S 源码里真实的 use-after-move，自举前端自己的校验没有诊断；桥的 Rust 侧校验器拒绝。修法 = 在取走所有权的那次调用处显式 `.clone()`（同文件已有此写法，如 `instances_solve:643`）：`ct_bounds:191`、`ct_expand:100`、`instances_core:116/161/169/716/773/777/833`、`instances_solve:652/670`、`instances_types:321/366/377/488/767`、`typecheck:288`，共 17 个调用点 / 14 个函数，脚本 `tools/clone_moves.py`。**未改实例化逻辑本身**；但其中 14 个调用点位于通用实例化模块。**债务候选**：自举前端的校验放行 use-after-move（与桥校验器不一致），归 1252 / review 核。
  - **已证（`7ca6be4617`）**：等价性——`cl/gen1-split2` 对 `cl/gen1-split1`，CL 矩阵 645 行状态 / phase / code 逐行相同，132 个 ABC 摘要全部相同（214.4 s）；注意 CL 语料对这 14 个函数的覆盖有限（399 行 named_gap），clone 与拆分「语义不变」主要靠构造保证。**未证**：16 个单元拒绝是否归零——被下一条的 ABC 上限挡住，没能产出可校验的 ABC。

### T-02C 新阻塞：Gen2 编译器的 ABC 超出 4 MiB 线上上限（● 阻塞；方向已裁定 2026-12-06，未实施）

**用户裁定（2026-12-06）**：「上调 ABC 上限——编码器两处和解码器一起改，1143 可以继续走完三代签发。」即冻结合同的 ABC 输出/输入上限由 4 MiB 上调（新值未指定；建议 8 MiB，留一倍余量）。**尚未实施**：会话目标处于暂停状态。实施前的范围核对（只读）——上限不止三处：S 侧除编码器 `aac/mir/base_abc.at:931/1275` 外，桥客户端 `aac/host/bridge/client.at:202` 的请求帧准入、`aac/support/codec.at:224` 的 `default_max_payload` 与 `support/driver.at` 的帧编解码上限也写死 4194304；Rust 侧 `av-core/src/contract.rs:259` 的 `MAX_INPUT_BYTES` 经 `aac-bridge/src/protocol.rs:5` 的 `REQUEST_CAP` 进入 `worker.rs` 的帧读写，`compact_abc.rs`/`abc.rs` 及 `contract.rs`、`foreign_resources.rs`、`av` 用例带拒绝断言。`verify_base.at:718` 与 `digest.at:107` 的 4194304 不是大小上限，不在范围内。上调须两侧与断言同步，并记入债务表。

**实施（2026-12-07，用户裁定新值 8 MiB 并指示继续）**：`4ff9486a81` —— S 侧 `aac/mir/base_abc.at:931/1275` 与桥客户端 `aac/host/bridge/client.at:202` 的 4194304 改为 8388608；Rust 侧新增 `MAX_ABC_INPUT_BYTES = 8 MiB`（`av-core/src/contract.rs`），只用于 `abc.rs` 的两处解码计数与 `compact_abc.rs` 的两处长度准入，以及 `aac-bridge/src/protocol.rs` 的 `REQUEST_CAP`；**源码与 HIR 输入仍受原 `MAX_INPUT_BYTES = 4 MiB` 约束**，未连带放宽。`codec.at:224` 的 `default_max_payload`（调用方可传的帧默认上限，见 digest-codec-profile 规格）未动。`compact_abc.rs` 的超限单测改用新常量。规格同步 `7018431bf9`（`aac-service-boundary.md`、`compact-abc-format.md`）。`cargo check -p ace-av-core -p ace-aac-bridge` 无错误。正式配置 `prepare-gen1` → `prep/gen1-cap8`：exit 0，05:02–05:11（`logs/prepare-gen1-cap8.log`）。

**正式 Gen2 签发（2026-12-07，成功）**：首轮 `gen-next … 4200 --compiler-entry`（05:11–05:22，exit 1）在产出 ABC 后报 `gen-next.bridge: bridge.worker: bounded execution infra failure: write stdin: 管道正在被关闭 (os error 232)`。根因不是代码：准备目录里的 `ace-aac-bridge.exe` 是 12-06 03:42 的旧构建（`prepare-gen1` 从 target 复制桥 exe，而该 exe 是独立 bin，上限提交后没有被重建），worker 仍按 4 MiB 拒收帧后退出。`cargo build -p ace-aac-bridge --bin ace-aac-bridge` 后重跑 `prepare-gen1`（05:24–05:33，exit 0，`logs/prepare-gen1-cap8b.log`），再跑 `gen-next … 4200 --compiler-entry`：**exit 0，05:33–05:47**，`compile_ms=741908`，ABC **4,195,867 B**，`objects=1858`，compiler-smoke 通过（`logs/gen2-cap8b.log`，`prep/gen2-cap8/s.abc` SHA-256 `22d21594…`，Gen2 `aac1053-compile.exe` `9f34fb95…`）。桥 `REQUEST_CAP` 与解码上限在正式配置下接受了该 ABC。

**正式 Gen3（2026-12-07，未成）**：`gen-next prep/gen2-cap8 prep/gen3-cap8 4200 --compiler-entry`（05:47–06:57，exit 1）报 `gen-next.compile: compiler exited Timeout { after: 4200.0s }`——**Gen2 编译器自编译 S 超过 4200 s 未完成**，而 Gen1（rustc 构建）编译同一输入只用 742 s。手工复跑（`tools/run-compile.sh`，`probe/gen2-self/`）：CPU 时间线性增长、工作集 4.5 分钟内 14→43 MB，到 **10,555 s CPU / 242 MB 仍无报告**（进程随会话中断被结束，未得到完成时间）。即不是挂死，而是 Gen2（Gen1 编译出的原生代码）执行 S 比 rustc 构建的 Gen1 慢 **14 倍以上**。Gen2 原生映像不产生 A2X 运行时事件（`heartbeat.py` 90 s 采到 0 个事件，对照 Gen1 同期每 10 s 5–13 万次 `charge:call`），PE 无符号表，心跳法不可用；改用驱动分档环境变量做阶段计时（见下）。

**更正与定位（2026-12-07 10:50–13:20）**：

- **「14 倍」这个数字撤回**：手工 harness 的对照不可用。三路并行（Gen1 全量 + Gen1/Gen2「仅前端」）在 1200 s 内三路都没跑完；随后机器空载单独跑 Gen1 全量（同一 `prep/gen1-cap8` 编译器、同一 `s-project`、inventory 与 gen-next 逐项一致，130 项）**1500 s 封顶仍未完成**（CPU 约 340 s 到 697 MB 平台后一直停在平台，`logs/full-gen1-cap8.log`），而 gen-next 里同一 exe 是 742 s。原因未定位（并行会话的其他 `aac1053-compile` 进程、采样器、调用方式三者未分离）。所以只能引用**正式调用方式**的数字。
- **正式方式重跑 Gen3**：`gen-next prep/gen2-cap8 prep/gen3-cap8 21600 --compiler-entry`，11:38 起跑（起跑时机器负载约 37%，有其他会话的编译进程），脱离会话运行，5 s 采样 `probe/ws-gen3c.txt`。Gen2 编译器自编译的 pace：CPU 42 s → 15 MB、548 s → 55 MB、1118 s → 61 MB、3391 s → 109 MB、5096 s → 191 MB（约 11–12 s/MB）；对照同一采样器下 Gen1 为 194 s → 153 MB、337 s → 487 MB（约 1 s/MB）。**同一调用方式下约 10 倍慢**，匀速推进、无卡死。
- **指令指针采样定位（`tools/ippoll.py`，1500 次，`prof/ip-gen3c.txt`）**：全部样本落在 `.text` 末尾约 48 KB（偏移 `0xbc4940`–`0xbce060`），`dumpbin /disasm` 反汇编（`prof/hot-a.txt`、`prof/hot-b.txt`）显示这是标准库的内存访问支撑例程——每个基本读取/写入先 `call` 一个按位做 2 的幂对齐检查的例程（`0x140BCEF60`，乘法求余 + 逐位与），失败走 `trap`。即**没有单一算法热点**：原生后端以未优化形态生成这些被到处调用的例程（每次访问多层调用 + 对齐检查），整体均匀变慢。这是 AV 原生后端的代码生成质量特性，不是本计划改动引入的回归，也不是死循环。
- **含义**：Gen2 编译器编 S 预计需约 2–3 小时（Gen1 742 s × 约 10），4200 s 的旧预算不够，21600 s 内应能完成；结果见下条。三代自举在当前后端下**可行但慢**，是否优化后端属另一个计划（债务候选）。
- **正式 Gen3 第一次重跑失败——栈溢出（14:54:08，CPU 11,757 s）**：`gen-next.compile: compiler exited Failure(-1073741819) after 11757197ms`。Windows 应用日志的崩溃记录：异常 `0xc0000005`，故障偏移 `0x9b455f`，故障模块即 `aac1053-compile.exe` 自身。反汇编该地址是 `mov qword ptr [rsp+28h], r11`——**一次栈写入**。PE 头对照：Gen2 `aac1053-compile.exe` 的 `SizeOfStackReserve` 是 **1,048,576**（链接器默认），而 rustc 构建的 Gen1 编译器是 **16,777,216**（`tests/aac-gen1/src/lib.rs` 显式 `/STACK:16777216`）。原生链接入口 `crates/native/src/link_driver.rs::link_only_with_net` 的链接线没有 `/stack`。即 S 编译器自编译到后段时递归深度超过 1 MiB 栈；Gen1 靠 16 MiB 栈过，Gen2 不行。崩溃前 pace：CPU 3536 s → 122 MB、8046 s → 348 MB、8885–9785 s 停在 97–117 MB（崩溃点）。
- **修复**（`3b22ba679f`）：`link_driver.rs` 新增 `COMPILER_STACK_RESERVE = 16 MiB` 与 `link_only_with_stack`（在原 `link_only_with_net` 主体上抽出 `link_only_impl`，多一个 `stack_reserve: Option<u64>`，有值时链接线加 `/stack:<bytes>`，收据追加 `stack-reserve-bytes:`）；**`gen-next.rs` 链接下一代编译器映像的那一处**改用它。**范围**：只改 `gen-next` 链出的映像；`link_only` / `link_only_with_net` 及其余调用方的链接线与 PE 头不变。`cargo check -p ace-aac-gen1-conformance --bins` 通过（`ace-native --tests` 有一条与本改动无关的既有失败：`acmod_package_lane` 找不到 auto-ui 的 `layout_model.at`）。**过程更正**：第一版（`f8050523e8`，已 amend 掉）改的是 `gen1-worker.rs`，那一轮链式重建签出的 `prep/gen2-stack` 栈保留仍是 1 MiB（收据 `aac1054-gen-next` 表明下一代编译器映像由 `gen-next` 自己链接），随后的 Gen3 在 8 分钟处手动终止，没有采信其结果；`gen2-stack` 的 ABC（`22d21594…`）与 compiler-smoke 摘要和 `gen2-cap8` 相同，仅作旁证。该轮 Gen1 编译 `compile_ms=1384807`（上一轮 741,908；期间有其他会话的编译进程，负载 15–26%），说明编译墙钟受机器占用影响约一倍。
- **链式重建**（`tools/chain-gen.sh <tag>`，15:59 起，tag `stack2`，`logs/chain-stack2.out`）：`prepare-gen1` → `prep/gen1-stack2` → `gen-next … 4200` → `prep/gen2-stack2`（核对其 PE 头栈保留）→ `gen-next … 21600` → `prep/gen3-stack2`。结果见下条。

- **现象**：`gen1-split2` 编译 `split2-project`（拆分一 + 平台表拆分 + clone），1059.0 s 后 `ERROR resource.semantic 0 0..11172`（`logs/split2-self.log`），与 r4 那次上限拒绝同签名。此前余量只有几百字节：`gen1-r3` 产物 4,192,980 B、拆分一之后 4,193,311 B，都贴线通过。
- **实际大小（仅取数的诊断构建，不是候选）**：`aac/mir/base_abc.at` 第 931 行与第 1275 行两处 `4194304` **临时**改为 `16777216`（只改第一处仍被第二处拒），出具 `prep/gen1-diag-cap2`，自编译同一输入：1050.0 s，**`MIR aac.base-mir/1 4195576`**（`prep/cap2-self/out/s.abc`）。**`base_abc.at` 已还原，未进入任何提交。**
- **上限是两侧的冻结合同**：编码器 `base_abc.at:931`（`4194304 - 1032`）与 `:1275`（`4194304 - paged_len(sidecar) - 12`）；Rust 侧解码器同样拒绝——对这个 4,195,576 B 的产物跑逐单元校验直接报 `Resource { kind: InputTooLarge, message: "ABC input 4195576 exceeds 4194304" }`。即超出 **1,272 B**（对 4,194,304），相对编码器的检查点超出更多。
- **这意味着**：S 自编译出的编译器入口 ABC 已顶到线上上限。三个修复（函数拆分 +331 B、平台表分派、17 处 clone）本身是对的，但把它们都放进去就越界；不放，则 16 MiB 与 use-after-move 两类拒绝仍在。**本计划不改这个上限。**
- **需要裁定（都超出局部修复范围）**：
  1. 上调 ABC 线上上限（编码器两处 + 解码器 + 相关合同/规范），或
  2. 缩减编译器入口的 ABC：把 S / stdlib 里编译器入口不需要但被可达的东西移出、精简内嵌的描述符文本等（需 ≥ 约 1.3–2.3 KB，且要保语义等价），或
  3. 编译器入口分多个 ABC 模块发射（驱动与桥的合同变更），或
  4. 调整本计划的三代定义（例如 Gen2 以 boot 入口而非编译器入口为准）——这改变认证目标，需用户明示。
- **对方向 2 的先期核查（裁定前可做的部分）**：在可解码的 `split1-self2` 产物上从入口沿 `Call` / 闭包引用做可达性统计——**1853 个函数全部可达**（97,792 条指令），没有被白白发射的死代码可裁。增量来源：拆分一 +331 B，平台表拆分 + 18 处 clone 合计 +2,265 B。所以方向 2 需要的是对 S / stdlib 的真实精简（≥ 约 1.3–2.3 KB），没有现成的廉价余量；每试一轮约 35 分钟，且没有把握。**我的建议**：如果可以动合同，方向 1（上调上限）最直接——这个上限是编码器与解码器两侧的同一常量；否则由 1252 / 原维护方评估方向 2。
- **补一处漏改（`06f41bc521`）**：复核 14 个函数的全部使用点时发现 `ct_bounds` 的 `text` 用了三次（191、208、209 行），只在 191 行 clone 仍会在 209 行前留下一次移动后读取；208 行也已 clone。其余 13 个函数逐个核过：每个被移动的槽在 clone 之后只剩尾部的最后一次使用或纯读取。**仍未证**：逐单元校验归零（被上限挡住）。

- **逐单元校验（诊断档，编码器 `base_abc.at` 931/1275 两处上限与解码器 `contract.rs:259` 临时调高取数，取数后全部 `git checkout` 还原）**：对 `cap2-self` 的 ABC（`7ca6be4617` 时产物）逐函数跑桥所有权验证，1857 个单元**4 拒**（拆分前 16）：`ct_bounds:209`、`instances_types:383/509/751`。四处都是同一形态——`push_bytes(…)` 取走文本后，下一行又读 `x.len()`（`mir.use-after-move`）。
- **先取长度再移动，共七处**（`21375e8077` 四处、`5434065df9` 两处、`94f2acd65d` 一处，均在 `instances_types.at`）：把 `push_bytes(…)` 取走文本之后的 `x.len()` 改为在此之前 `let x_len = x.len()`（不增指令，结果不变；位置 372/373、382/383、508/509、595/596、696/697、750/751，以及 `run_type_pass` 内 612/616 的 `name`；`ct_bounds:209` 由 `06f41bc521` 覆盖）。第一轮只改了拒绝清单点到的 4 处，逐单元校验仍 1 拒——同一函数的单元只报第一个拒绝，修掉一处才冒出下一处；595/596、696/697 由全 S 形态扫描补出，612/616 由通读 `run_type_pass` 补出。
- **逐单元拒绝归零（诊断档，同上的临时调高，取数后全部还原；工具 `tools/abc-fns.rs` 只存在于 plan-artifacts）**：三轮诊断自编译（`gen1-diag-cap2` 编译 `prep/len-project`，1071.5 s / 1054.2 s / 1061.5 s，均 exit 0）：ABC 4,195,777 B 时 1857 单元 **1 拒**（`instances_types:697`）→ 4,195,837 B 时 **1 拒**（`instances_types:616`）→ **4,195,867 B 时 0 拒**，整模块 `verify_abc`（closures schema）**OK**（`logs/len-self.log`、`len2-self.log`、`len3-self.log`、`prof/units-len3.txt` 空、`prof/fns-len3.txt`）。**口径**：这是上限调高后的取数，证明的是 16 MiB 所有权预算这一侧已清；正式链路仍被 T-02C 挡住，未产出可校验的正式 Gen2 ABC。三轮起跑时机器负载分别 60% / 30% / 16%（有他人构建并行），本档无墙钟门。**T-02C 超额随之变为 1,563 B**（4,195,867 − 4,194,304；原 1,272 B）。
- **clone 与平台表拆分之后的 CL 行为等价（诊断 Gen1，手工档 `gen1_cl_matrix_replay`）**：用 `prep/gen1-diag-cap2`（含 `7ca6be4617` 的 15 处 clone 与平台表拆分、不含其后提交）重放 645 行，**208 PASS / 17 FAIL / 399 named_gap / 21 no_paired_av_check / 0 adapter_error**，与 `gen1-split2` 逐行对照：645 行状态全同、非证据字段零差异、132 个带证据行的 ABC 全同。exit 0，239.57 s（`cl/gen1-len3`，收据 SHA-256 `91dfd439…`，行账本 `9f007729…`）。调用须设 `AAC1053_GEN1_DIR`、`AAC1054_CL_OUT`（目录须先建）以及 `ACE_AAC_COLLECTIONS_LIB` / `ACE_AAC_TEXT_LIB`：漏设后两者时 56 行在 link 阶段报 `adapter_error`（`… must name an absolute runtime library`），属调用缺环境，不是代码回归。- **最终 S（`94f2acd65d`）之后的 CL 行为等价（诊断 Gen1）**：临时调高同样三处上限出具 `prep/gen1-diag-len3`（`prepare-gen1`，exit 0，构建后工作树 0 个脏文件，上限未进任何提交），重放 645 行：**208 / 17 / 399 / 21，0 adapter_error**，与 `gen1-split2` 逐行对照状态全同、非证据字段零差异、132 个 ABC 全同；exit 0，218.53 s（`cl/gen1-len3f`，收据 `44e5e544…`，行账本 `66e9891f…`）。即本计划 T-02 的全部分支提交（`paged_set` 修复、两处调用 lowering 拆分、15 处 clone、平台表拆分、七处先取长度）相对拆分前的 `gen1-r3` 基线，CL 645 行无行为变化。
**仍未证**：正式配置下的同一结论——正式 Gen1/Gen2/Gen3 的重建均被 T-02C 挡住。
- **受影响固定组**：`ace-aac-syntax`（S 源码与平台表生成器所在车道）**44 PASS / 9 FAIL**，失败的是「固定组」一节列出的同一组 9 条基线既有红（未改动 master 上同样复现），无新增红（`logs/groups-len-run.log`、`groups/len/results.json`）。**对最终提交（`94f2acd65d`）重跑**：重建 `prep/native-len3` 后同一组仍 **44 PASS / 9 FAIL**，失败的是同一组 9 条，无新增红（`logs/groups-len3-run.log`、`groups/len3/results.json`，10.4 s）。其余组未重跑：这三次改动只在 `instances_types.at` 一个文件内，不改控制流。

### T-03 CL 与 CS 原样复跑（◐ 仅 Gen1）

- **Gen1 真实 CL**（`gen1_cl_matrix_replay`，ignored 手工档）：645 行，**208 PASS / 17 FAIL / 399 named_gap / 21 no_paired_av_check / 0 adapter_error**，required 624，wall 214.2 s，exit 0。收据 `cl/gen1-r1/gen1-cl-receipt.json` SHA-256 `d0f4368d…`，行账本 `gen1-cl-rows.jsonl` `acd066c0…`；工具身份：`compile.manifest` blake3 `1ee519ce…`、`driver.manifest` `574d577e…`、`tools.manifest` `c2982b9b…`。新增断言通过：重放判定的行集合等于冻结清单，每个 PASS 行的源码与 oracle 摘要等于语料自身。
- **未过 416 行的分布**（交接用）：named_gap 399 = `pending-work/effects` 96、`typecheck` 80、`pending-work/foreign` 72、`hir` 53、`resolve` 30、`pending-work/templates` 27、`compile` 19、`instances` 9、`parse` 5、`mir` 4、`native` 2、`entry` 1、`pending-work/compile-time` 1。FAIL 17：`1084` 六行、`1085` 两行、`1086`/`1087`/`1088`/`1096` 各一行、`legacy` 三行、`ops.methods.1136` 一行。owner 字段 414 行为 PLAN-1142、2 行为 PLAN-972——1142 已归档，且其 r7/r8 裁定把这些行移交「后续计划（编号待分配）」（`D-1142-21`），当时尚未分配承接计划。
- **CS**：没有逐模块收据的生产者。`aac-cert` 以树的冻结模块表计数（全树指纹匹配即全过），父门仍要求该收据；它不是逐行证据，具名为缺口。
- **Gen2 / Gen3**：依赖 T-02，未跑。

### T-04 证书父门与反控（◐）

- **父门改动**（`82b892d547`）：`evaluate_bundle` 的 CL 收据必须带 `aac-cl-receipt/1` 行账本，并与冻结清单 `aac-cl-manifest/1` 逐行对账。计数一律从行重算；以下各项分别具名拒绝：无账本 `cert.ledger-missing`、行总数不符 `cert.ledger-inconsistent`、重复行 `cert.duplicate-row`、清单之外的行 `cert.unexpected-row`、required 行被改标成语料排除、闭集之外的状态 `cert.adapter-error`、账本与工具制备身份不符 `cert.identity-drift`、错代 `cert.stale-generation-report`、错套件 `cert.corpus-mismatch`、PASS 行的源码/oracle 摘要不是语料自身 `cert.source-mismatch` / `cert.oracle-mismatch`、执行过的 PASS 行未绑定本代编译者或原生产物。候选摘要同时绑定冻结清单与各代账本。
- **`aac-cert`**（`9c7f8ceb6d`，1054 记录的 `g2-audit --cert` 已不在树中）：从三代磁盘产物组装 bundle——核对 manifest 的全树指纹与镜像摘要、**实际运行每一代的 boot 镜像**取退出码、把账本绑到该代的 `compile.manifest` 与编译者；缺的代际由父门报 `cert.missing-generation`，不代为生成。
- **单测**：`--test certification` 9/9（0.01 s）。新增 3 例覆盖上列拒绝类；原 V-02/V-04/V-05/T-09 负控保留。V-05 的「篡改 Gen3 机器码」负控改为连账本一起重绑的伪造者，仍被 `cert.determinism-code-diff` 拦下。`ac_gen1_receipt` 新增清单单测 3 例。
- **真实收据入父门**：`aac-cert evaluate --manifest cl/cl-corpus-manifest.json --gen1 prep/gen1-r1 --gen1-cl …/gen1-cl-receipt.json` → `{"outcome":"refusal","code":"cert.cl-incomplete","detail":"Gen1 CL incomplete: passed=208/624 failed=17 pending=399 ignored=21 errors=0"}`（exit 3，0.70 s）。该次运行实际执行了 Gen1 两份 manifest 的全树指纹核对、三个镜像的摘要核对、Gen1 boot 镜像的运行、账本与 `compile.manifest` 的绑定、208 条 PASS 行与该代编译者摘要的逐行绑定，以及与冻结清单的对账。
- **真实数据篡改负控**（`tools/tamper_receipt.py` 生成副本，日志 `logs/aac-cert-controls-gen1.log`）：删去全部非 PASS 行伪造全绿 → `cert.cl-incomplete`（"208/624 required rows present, 416 absent"）；重复一行 PASS → `cert.duplicate-row`；`named_gap` 改标 `declared_skip` → `cert.cl-incomplete`（re-labelled）；PASS 行换成别的 oracle 摘要 → `cert.oracle-mismatch`。四项均 exit 3。
- **未验证**：candidate 路径只在合成完整账本的单测里走过（`UnsignedCandidate` / `ReviewedCandidate`）；真实三代账本不可得。

### 本会话实际运行的测试

| 模块 / 实际范围 | 结果与执行/排除数 | 准备/构建 | 发现 | 测试 | 清理 | 总墙钟 |
|---|---|---|---|---|---|---|
| `ace-aac-gen1-conformance --test certification` | 9/9 PASS | 冷 `cargo check --all-targets` 36.9 s；增量 1.2–1.3 s | 未单计 | 0.01 s | 未单计 | 增量 1.29 s |
| `ace-aac-gen1-conformance --bin gen-next` 单测 | 3/3 PASS，1 ignored | 增量 | 未单计 | 0.12 s | 未单计 | 未单计 |
| `auto-lang-core --lib test_cases::ac_gen1` | 26 PASS / 0 FAIL / 2 ignored（手工档） | 含于总墙钟（冷） | 未单计 | 0.01 s | 未单计 | 1m08.8s |
| `auto-lang-core --lib test_cases::aac_baseline` | **0/6**（既有摘要钉陈旧） | 复用 | 未单计 | 0.01 s | 未单计 | 0.74 s |
| `gen1_cl_corpus_freeze`（ignored 手工档） | 1/1 | 复用 | 未单计 | 3.02 s | 未单计 | 18.4 s |
| `gen1_cl_matrix_replay`（ignored 手工档，Gen1） | 1/1；矩阵 208/17/399/21 | `prepare-gen1` 13m48s | 未单计 | 217.0 s | 未单计 | 3m39.4s |
| `aac-cert`（真实 Gen1 + 4 个篡改副本） | 5 次均为预期拒绝 | 复用 | — | 每次 ≤0.70 s | — | — |
| `cargo t ace-aac-gen1 ace-aac-bridge case-aac-gen1-language-parity`（`--run-prepared`） | r1 与 r2 见「固定组」一节；并集两次均 `gate_passed=false` | `--prepare-only` 1m33s | 未单计 | 见下 | 未单计 | 1m01.9s / 1m07.1s |
| `--test gen1 gen1_corpus_sweep_ac_native_probes --exact`（隔离） | 2 次均 FAIL | 复用 | 未单计 | 23.99 s / 27.81 s | 未单计 | 33.3 s / 29.0 s |
| `gen-next --compiler-entry`（4200 s，两次） | 首跑 2m23s 拒 `source.module-missing`；复跑 70m00s 超时 | 复用 | — | — | — | 2m23.7s / 70m0.1s |
| `ace-aac-support-conformance --test conformance v05_paged_set_mid_directory`（新） | 1/1，连跑两次通过 | 增量 2.1 s | 未单计 | 50.00 s / 51.88 s（空载；同文件既有 `v04` 49.06 s） | 未单计 | ≈53 s |
| `gen1_cl_matrix_replay`（手工档；`gen1-r3` / `gen1-split1` / `gen1-split2`） | 各 1/1；三次矩阵均 208/17/399/21 | 诊断 `prepare-gen1` 各 15–17 min | 未单计 | 211.09 s / 212.79 s / 214.40 s | 未单计 | — |
| 固定组 r3 并集 `ace-aac ace-aac-syntax ace-aac-gen1 ace-aac-bridge case-aac-gen1-language-parity`（`--run-prepared`，`AAC1053_GEN1_DIR=prep/gen1-split2`，起跑前负载 2%） | 见下 | `--prepare-only` 1m20s；`prepare-native` → `prep/native-split2` | 未单计 | 6m07s（整命令） | 未单计 | — |
| `cargo t ace-aac-syntax`（`--run-prepared`，`21375e8077` 之后，`prepare-native` → `prep/native-len`） | 44 PASS / 9 FAIL（同一组 9 条基线既有红） | `--prepare-only` + `prepare-native`，未单计 | 未单计 | 10.0 s | 未单计 | 未单计 |
| `cargo t ace-aac-syntax`（`--run-prepared`，`94f2acd65d`，`prepare-native` → `prep/native-len3`） | 44 PASS / 9 FAIL（同一组 9 条基线既有红） | `--prepare-only` + `prepare-native`，未单计 | 未单计 | 10.4 s | 未单计 | 未单计 |
| 诊断自编译三轮（`gen1-diag-cap2`，仅取数）+ 逐单元校验 | 0 / 1 / 1 → 最终 0 拒（1857 单元） | 复用 | 未单计 | 1071.5 s / 1054.2 s / 1061.5 s | 未单计 | — |
| `gen1_cl_matrix_replay`（手工档；诊断 `gen1-diag-cap2` 对 `gen1-split2`） | 1/1；矩阵 208/17/399/21，645 行全同、132 个 ABC 全同 | 复用 | 未单计 | 239.57 s | 未单计 | 未单计 |
| `prepare-gen1` → `gen1-diag-len3`（最终 S，诊断档，仅取数）+ `gen1_cl_matrix_replay` | 1/1；矩阵 208/17/399/21，645 行全同、132 个 ABC 全同 | 约 16 min（`logs/prepare-gen1-diag-len3.log`） | 未单计 | 218.53 s | 未单计 | — |

固定组 r3 并集的逐组结果（`logs/groups-r3-run.log`、`groups-r3c-run.log`、`groups-r3-base.log`）：

| 组 | 结果 |
|---|---|
| `ace-aac` | PASS（含新增 `v05_paged_set_mid_directory`） |
| `ace-aac-bridge` | PASS |
| `case-aac-gen1-language-parity` | PASS |
| `ace-aac-gen1` | 27 PASS / 1 FAIL：`gen1_corpus_sweep_ac_native_probes`（17.07 s，同「固定组」一节的既有红） |
| `ace-aac-syntax` | **44 PASS / 9 FAIL**。首次并入时该组整组红，原因是缺前置（未 `prepare-native`、未设 `AAC1046_NATIVE_DIR`），补做后得到此结果。**对照**：用未改生成器（`HEAD~1` 的 `tests/aac-syntax/src/lib.rs`）另行制备 `prep/native-base` 跑同一组，**同样这 9 条红**：`aac1046_adjacent_numeric_slice_bounds_match_shared_lexer`、`aac1046_corpus_text`（`Timeout { after: 8.02s }`）、`aac1046_decode_all_profiles`、`aac1046_grammar_data_identity_binding`、`aac1046_typed_age_and_scheduler_profile_parity`、`aac1055_conditional_for_consumes_one_condition`、`aac_mixed_pipe_roles_match_the_rust_cst`、`aac_pipe_role_edits_match_cold_parse`、`explicit_type_arguments_require_an_adjacent_angle_token`。这是在本计划分支上（含本计划前三个提交）的对照，且已在未改动的 master 上对照（见下），**同样这 9 条红**： |

本节新提交（`ebccf53e84`、`53fb33fe59`、`5edfccf0a1`、`7ca6be4617`、`06f41bc521`）之后的 `gen-next` 正式重跑未做：已知会被 T-02C 的 ABC 上限挡住。

**未改动 master 上的对照**（主检出 `master@ebc4d50fdf`，代码无本地改动；产物全部在 `prep/native-master`、`prep/gen1-master`，日志 `logs/prepare-native-master.log`、`syntax-master.log`、`prepare-gen1-master.log`、`sweep-master3.log`）：

- `ace-aac-syntax-conformance --test conformance`：**44 通过 / 9 失败，失败的正是同一组 9 条**（`decode_all_profiles`、`grammar_data_identity_binding`、`adjacent_numeric_slice_bounds_match_shared_lexer`、`corpus_text`、`conditional_for_consumes_one_condition`、`mixed_pipe_roles_match_the_rust_cst`、`pipe_role_edits_match_cold_parse`、`typed_age_and_scheduler_profile_parity`、`explicit_type_arguments_require_an_adjacent_angle_token`）。结论：**基线既有，与本计划的改动无关**。
- `gen1_corpus_sweep_ac_native_probes`（`--test gen1 --exact`，用 master 制备的 `prep/gen1-master`）：**同样红**，`probes ran=28 failures=0 in 16.06s`，`corpus sweep exceeded the 10-second gate: 16.0642965s`。即 master 上只超墙钟门、探针功能零失败（与 `D-1142-22` 的记录一致）；本计划分支上在固定组并跑时额外出现的 PE 运行截止（「固定组」一节）仍是**未定性的新症状**，归 (a)。
- 过程记录：第一次对照只把 `experimental/ace` 换成 master 内容，因 master 新代码依赖根目录 `stdlib/ace/asm/specs.at` 而编译失败（已还原，无残留）；主检出原先没有 `runtime-dev` 运行库与相关 bin，本次在主检出补建（`target/runtime-dev/*.lib`、`prepare-native` / `prepare-gen1` 等），属可重建的构建中间产物。

新增用例（均 ≤10 s）：`cert_v04_ledger_rejects_under_reported_denominator_duplicates_and_forged_green`、`cert_v04_ledger_rejects_wrong_generation_wrong_compiler_and_drifted_tool_identity`、`cert_manifest_and_ledger_parse_the_file_schemas_fail_closed`、`windows_lane_drops_the_whole_linux_platform_family`、`manifest_freezes_the_required_denominator`、`manifest_refuses_an_under_reported_denominator_and_duplicates`、`manifest_refuses_an_empty_denominator_and_an_unexplained_exclusion`——各例未单独计时，所在测试二进制整体分别为 0.01 s / 0.12 s / 0.01 s。手工档 `gen1_cl_corpus_freeze` 3.02 s。

**机器占用**：开工时 PLAN-1247 在跑 `cargo t ace-stdlib ace-abi ace-a2x`（01:13–01:29 之后仍在构建），等待约 15 分钟未等到完全空载，随后只做了开发迭代的轻量 `cargo check`；统一并集与真实制备均先复查占用。PLAN-985 的 `cargo t ace --run-prepared`（03:08–03:41）期间未启动并集，等其结束后于 03:41:41 空载起跑。`gen-next` 的两次长跑在他人构建并行期间进行（负载约 90%），其超时归因见 T-02。

### 固定组（受影响并集，`cargo t ace-aac-gen1 ace-aac-bridge case-aac-gen1-language-parity`，`--run-prepared`）

`--prepare-only` 1m33s（`target/test-groups/prepared/5e8954e7cb569eeb`，3 个 invocation）。两次执行均在起跑前复查到机器空载：

| 组 | r1（03:44，1m01.9s） | r2（03:49，1m07.1s） |
|---|---|---|
| `ace-aac-gen1` | 27 PASS / 1 FAIL / 1 skipped（28 例） | 27 PASS / 1 FAIL / 1 skipped |
| `ace-aac-bridge` | PASS（11/11） | PASS（11/11） |
| `case-aac-gen1-language-parity` | FAIL：28 PASS / 1 ERROR | **PASS**：29 PASS / 0 ERROR |

- **`gen1_corpus_sweep_ac_native_probes`**（`ace-aac-gen1`，`D-1142-22` 所指的同一条）：r1 16.08 s、r2 22.74 s，均超 10 s 门；另有功能性失败——`Gen1 chain failed for …: run PE: exec deadline exceeded after 5.76 s / 6.60 s`。**隔离单跑两次仍红**（`--exact`，23.99 s 与 27.81 s，exit 101），失败探针在变：`av.parity.1078.baseline-value` 三次、`av.parity.1079.mixed-width-explicit` 一次，截止 4.40–9.38 s。同一用例在串行的 CL 矩阵里是 PASS（`1078.baseline-value`：phase `run`、`channel=value`）。扫描最多 14 个 worker 并发、每个都跑完整 Gen1 链，PE 运行阶段拿到的剩余截止被挤占。
- **归属判断的依据与限制**：本计划三个提交没有改链路源码（`gen1-worker.rs`、`ace-aac-bridge`、`ace-native`、`lib.rs` 均未动，Gen1 制备全树指纹只覆盖 S / stdlib / lock / `prepare-gen1.rs`）。**未在未改动的 `master@19d8d522e0` 上做对照制备与重放**，所以「基线既有」是依据 diff 范围的推断，不是实测结论。`D-1142-22` 记录的现象是「仅墙钟超门、探针功能零失败」，本次多出的 PE 截止症状相对该记录是新的 → 债务候选，交 review 核。
- **`av.parity.1080.fn-named-args` 的 ERROR**（r1）：`gen1.preparation: "…/gen1-r1\ace-aac-bridge.exe" digest differs from "…/tools.manifest"`。制备目录里的 bridge 自 01:49 起未变（`aac-cert` 与同一并集里另外 28 行都通过了同一校验），r2 原样重放该行 PASS、29/29。按「首次红 / 重放绿」分别记录，不充 PASS：根因未定位。

### 阻塞与待裁（next: user）

1. **T-02 / AC-01**：自编译耗时已定位并修复一处局部热点（`ebccf53e84`：整棵 S 的编译器入口自编译从「>3600 s 未完成」到约 1085 s 完成）。现在的阻塞是 **Gen2 编译器的 ABC 顶到 4 MiB 线上上限**（T-02C）：拆分与 clone 修复都放进 S 后产物 4,195,576 B，超上限 1,272 B；不放则 16 MiB 与 use-after-move 的拒绝仍在。需要裁定取哪一个方向（见 T-02C 的四项）。附带仍未回到 1054 的 190.9 s 量级（`lower_core` 717 s、infer 107 s）。原待裁项：(a) `D-1068-GEN2-COMPILER-MEM` 的 16 MiB 保持（已按此执行）；(c) 1142 r7 的「gen-next 默认 900 s 预算是否上调」（本计划用显式 4200 s，未改默认）。
2. **T-03 / AC-02**：当次复跑有 416 条必验行未过。现由 [1252](1252-aac-cl-completeness.md) 承接 1142 移交的泛型与 lowering、效果/异常/异步及 FFI 生产，并按同一原清单回交原生 `EnvGet` 和通用对象/Map 等外部责任项。收到经验证的生产结果后以同版三代实际重放验 AC-02。
3. **T-01**：`aac_baseline` 的摘要钉需原 owner 实证修订。
4. **CS 逐行收据**没有生产者，现为模块表计数；若认证要求逐模块证据，需要先定生产边界。
5. **债务候选（交 review 核）**：(a) `D-1142-22` 的新症状——`gen1_corpus_sweep_ac_native_probes` 隔离单跑也出现 PE 运行截止被挤占（见「固定组」），需在未改动的 master 上对照定性；(b) `aac-cert` 的 CS 收据是模块表计数而非逐行账本；(c) 自举前端的校验放行 use-after-move（`Str` 参数被取走所有权后再读），桥的 Rust 侧校验器才拒绝——S 里 14 个函数靠显式 `.clone()` 修正（`7ca6be4617`），前端应诊断或自动借用，其中 14 个调用点位于通用实例化模块，归 1252 范围；(d) `kind` → `pool_str` / `rule_name` 按名查规则占 bind / infer 采样约 45–49%；(e) `ace-aac-syntax` 组 9 条基线红（见 r3 并集表）；(f) 回归用例 `v05_paged_set_mid_directory` 50 s（车道固定成本，同 `v04` 49 s）超出新增用例 ≤10 s 的门；(g) `D-1068-GEN2-COMPILER-MEM`：本计划已把 `lower_expressions` / `lower_expression` / 两张平台表降到限内，债务条目的关闭条件（`gen-next --compiler-entry` 在冻结门限内完成）仍未达成，卡在 T-02C。

本计划保持 `executing`、0/6 关闭。上面 1–3 都不是认证工作自身能闭合的：1 需要对照实测与两项预算裁定，2 等待 1252 及适用外部生产方交付逐行证据，3 需要基线 owner 的修订。

## 10. 待澄清事项

发布签署所需身份与介质按现行认证规范在 T-01 核对，未签候选和正式收据分别记录。

---

## Phase P-OPT: 运行时优化、管道忙等修复与内容寻址阶段缓存（2026-12-07）

### 背景与定位

1. **Gen2 链接了未优化的 `runtime-dev` 静态库（~10 倍变慢根因）**：`chain-gen.sh` 链接 `target/runtime-dev/{ac_text_runtime,ace_collections_runtime}.lib`（继承 `dev` profile：`opt-level = 0` + `debug-assertions = true`），导致 `prof/ip-gen3c.txt` 与 `prof/hot-a.txt` 中 100% 采样热点落在 Rust debug 版 `core::ptr::read` 对齐检查例程（`0x140BCEF60`），把原本 Gen1（`rustc -C opt-level=1`）12–19 分钟的编译拉长到 3.5–4 小时（约 11–12 s/MB）。
2. **`auto-tool-execution` Windows 管道读线程忙等**：`crates/auto-tool-execution/src/lib.rs` 中 `#[cfg(windows)] PipePoll::poll_ready` 忽略 `_slice` 参数，在 `PeekNamedPipe` 返回 `avail == 0` 时零休眠返回 `false`，导致 `CaptureWorker` 死循环空转，`gen-next.exe` 等待期间白烧 2 颗 CPU 核心（125 分钟墙钟烧掉 `14,811s` CPU）。
3. **外层流水线无内容寻址缓存**：`chain-gen.sh` 每轮 `rm -rf` 从头重跑 `prepare-gen1` + `Gen1 -> Gen2`，即使 `s.abc`（`22d21594…`）和桥 `.obj` 未变，每次调链接参数或运行时库都要重复耗时约 1 小时。

### 任务清单

- [x] `T-OPT-1` · 修复 `crates/auto-tool-execution/src/lib.rs` Windows `PipePoll::poll_ready` 忙等（`Ok(false)` 且 `!slice.is_zero()` 时休眠 `slice.min(10ms)`），`cargo test --offline -p auto-tool-execution` 50/50 PASS（15 unit + 35 integration），`gen-next.exe` 等待期 CPU 从 `14,811.9s`（~2 核）降至 `~3.5s`（<0.1% CPU）。提交 `25d5537c0d`。
- [x] `T-OPT-2` · 使用 `--profile runtime-release` 编译 `ace-text-runtime`（`6,165,572` B，SHA-256 `A2E9255868A4770BB9AAB62D6C0D3DB81DE78CEAF58BAB729D588BDFCE052AE9`）与 `ace-collections-runtime`（`6,482,344` B，SHA-256 `570F550AA04639E87B53F5C7D1C79A772FC5A3C5083B61904464D2686C3120FC`）。
- [x] `T-OPT-3` · 为 `gen-next.rs` 增加 opt-in 内容寻址阶段缓存（由 `ACE_GEN_NEXT_CACHE_DIR` 启用，Stage 1 缓存 `s.abc` 且支持五重密码学校验的 `ACE_GEN_NEXT_SEED_DIR`，Stage 2 缓存 `bridge.run` `.obj` 包，附 `--blake3` 工具与 2 项防篡改单测，`gen-next` 单测 5/5 PASS），`Gen1 -> Gen2` 重建从 ~57 分钟降至 **28 秒**（`compile_ms=0`）。提交 `25d5537c0d`。
- [x] `T-OPT-4` · 复用 `prep/gen1-stack2` 生成 `runtime-release` 版 `prep/gen2-rtrel`（16 MiB 栈保留 + `compiler-smoke=7e6838c6…` PASS）并真跑完整 Gen3：初期推进速度从 `11–12 s/MB` 提速至 **`~0.84 s/MB`**（~13–20×），越过原 `11,757s` 栈溢出点，并于 **`3,093,849 ms`（~51.5 分钟）** 暴露出 `MN-COLL-TRAP code=22`（`peak=1,610,665,616 B`，`allocs=frees=2,472,222,314`）。
- [x] `T-OPT-5` · **已定位并彻底修复（Gen2 `MN-COLL-TRAP code=22` 根因消除，`Gen2 == Gen3` 不动点实跑通过）**：
  - **诊断定位**（`state().frame` 引导 `rbp` 链回溯 + `/lldmap`，`logs/gen3-diag2.log` + `logs/gen2-diag2.map`）：`1024/1280/1536 MiB`、precheck 与 abort 调用栈完全锁定在 `mn_coll_list_insert` ← `paged_push`（`d670541`）← `core_hir::lower_expressions`（`d239177+0x1994e`）← `core_hir::lower_core`（`d315628`）← `core_hir::checked_core_atom`（`d409532`）← `main_observe`（`d12304`）← `main_project_tail`（`d31766`）← `main_project`（`d26392`）← `main`（`d34203`）。根因为 `experimental/ace/aac/hir/core_hir.at:1774` 预填充 `expr_pos_fill = row_count(ast) * 64 + 8`（`~140M` 个 `-1` 元素）：Gen1（Rust A2R `Vec<i32>`，4 B/元素）仅占 `~560 MB`，而 Gen2（`collections-runtime` 24 B/Cell）需 **`3.3+ GiB`**，直接击穿 `1.5 GiB` 默认上限及 `3.0 GiB` 实验上限；连带 `mark_lazy_nodes`、`order_lazy_expressions`（`3× paged_len(expr_pos)`）与 `emit_base_mir`（`arg_fill = row_count(ast) * 6 + 4`）均存在同源膨胀。
  - **修复落地**（提交 `ecc049d5e4` on `plan-1143-dev`）：在 `experimental/ace/aac/support/paged.at` 新增开放寻址稀疏页表 `paged_map`（`paged_map_get` / `paged_map_set` / `paged_map_max_key`，32 位无溢出哈希，50% 负载翻倍扩容），将 `core_hir.at` 与 `mir/lower_base.at` 中的 `expr_pos` 改为稀疏 `paged_map`，并将 `mark_lazy_nodes`、`order_lazy_expressions` 与 `arg_index` 改为基于 `paged_len(exprs) / 5` 的紧凑索引；在 `experimental/ace/tests/aac-support/tests/conformance.rs` 新增 `v06_paged_map_sparse_and_grow` 回归测试。
  - **验证结果**：
    - 单测与一致门：`ace-aac-support-conformance`（`v06_paged_map_sparse_and_grow`、`v05_paged_set_mid_directory`）**2/2 PASS**（40.56 s）；`ace-aac-gen1-conformance --bin gen-next` **5/5 PASS**（1 pre-existing ignored，0.12 s）；`ace-aac-host-conformance --test host_diag` **2/2 PASS**（97.08 s）。
    - 全链三代自举实跑（`opt5`，`--profile runtime-release` + `--release` 工具链）：
      - `prepare-gen1-opt5`：exit 0（约 5 分钟）。
      - `gen2-opt5`（`Gen1 -> Gen2`）：exit 0，`compile_ms=617724`（**10.3 分钟**，较此前 19.3 分钟提速约 2×），`s.abc` = `4,208,767` B，`objects=1867`（`15,754,216` B），`compiler-smoke=7e6838c6...` PASS。
      - `gen3-opt5`（`Gen2 -> Gen3`）：exit 0（**无 `MN-COLL-TRAP code=22`**），`compile_ms=4278535`（**71.3 分钟**），`s.abc` = `4,208,767` B，`objects=1867`（`15,754,216` B），`compiler-smoke=7e6838c6...` PASS，编译期私有内存约 `955.8 MB`（稳定低于 `1.5 GiB`）。
      - **不动点一致性**：`gen2-opt5/s.abc` 与 `gen3-opt5/s.abc` 字节完全一致（SHA-256 `df1989795da166e172551256adf66655158a38ae5f28fd228f8ce6533903b3f8`）；`aac1053-compile.exe`（`13,168,640` B）仅 PE 头 COFF `TimeDateStamp` 2 字节（`0x80..0x81`）随链接时刻不同，其余 `13,168,638` 字节全同。

---

## 最终复审、三代真实 CL/CS 取证与归档收口（2026-12-09，用户裁定 A1）

- **结论**：`status: archived` | **合入提交**：`af76e3542ddb35015c75a44262c1e7884c8f38b7`（`plan-1143-dev` `--ff-only` 落主 `master`）| **规范增量**：[aac-certification.md](../specs/auto-ac/aac-certification.md)（`SD-01`，SHA-256 `9A3852FFAF348A8734396F5D03257EB06815DC8E618D245658DB99CF2A64922E`）
- **关键研发提交（`plan-1143-dev`）**：
  - `37e321773a`：新增 `aac-cert emit-cs` 逐模块 CS 收据生产者与校验；
  - `2af4e11bed` / `3cdf3997b1` / `0dd0664dbf` / `fa6b62696b`：打通 `Gen1 -> Gen2` 自举、消除 `desugar_source.at` / `syntax_*` / `semantic_driver.at` 热路径（`750.15s -> 303.38s`），并新增串行断点续跑 CL（`AAC1054_CL_RESUME` / `AAC1054_CL_START_CASE` / `AAC1054_CL_STOP_ON_FAIL`）；
  - `4bfba26256`：`text-runtime` 与 `collections-runtime` 底层优化（`rep movsb/stosb/stosq`、`node_bitmap`、`FRAME_SLAB` 4 MiB、64 节点池）及 `collections_lower.rs` 前向 CFG 数据流剔除冗余 `mn_coll_type`（Stage 2 对象束 `-38.6%`，`Gen2 -> Gen3` 缩至 `1,061.78s`）；
  - `2a45b676dc`：修复真实 Gen2 CL 回放暴露的三处缺陷（`mn_coll_str_slice` 允许空串切片返回 `(null, 0)` 消除 27 例生成器 `code=23`、`mn_coll_frame_open` 在 fiber 调度激活时绕过 `FRAME_SLAB` 消除 2 例 actor `code=70`、`gen-next` 透传 `scalar-trap.manifest` + `ace_typed_entry_runtime.lib`）；
  - `3fd7b8be1e`：支持 `gen2`/`gen3` CL 收据读取子代 boot manifest；
  - `bfda36bfd7`：修正 `aac-cert` 同代共享 `grammar/stdlib` 与跨代 `BridgeEnv` 校验；
  - `c1aa111a5b` / `2cd898df1e` / `0c73fb5f0e` / `af76e3542d`：同步 `master`（整合 `.wait`、`RtGuard`、`PLAN-1311`/`1312`）与沉淀规范 `SD-01`。
- **三代真实固定点与认证父门实测（`bfda36bfd7`）**：
  - **Compiler 固定点**：`gen2-opt12` → `gen3-opt12`（`compile_ms=1272660`，wall `1,277.34s`），`s.abc = 5,823,912 B` 全同（SHA-256 `88437013ed1516a13eb39c674d044014907334cfb6bebaf4ecab27dd70569df4`），`2,216` objects，`compiler-smoke=7e6838c6...`；`gen2` vs `gen3` `aac1053-compile.exe`（`11,212,288 B`）仅 `0x80..0x81` 2 字节 COFF 时间戳不同。
  - **Boot 固定点与仓外迁移**：`gen2-opt12-boot`（`365.99s`）与 `gen3-opt12-boot`（`1,120.43s`）均产出全同 `s.abc = 739,114 B`（SHA-256 `be53d212dc5f5c72e151bbdc5b97c0177b845b2f9c714e60257f5299d268f610`），`158` objects，`boot-exit=177196742`；PE（`618,496 B`）仅 `0x80..0x81` 2 字节不同，迁至仓外 `reloc/` 独立运行均退出 `177196742`。
  - **三代 CS + 串行 CL 逐行对账**：三代 138 模块 CS 收据均 `emitted`（`abc_blake3 = 05b22043...`）；串行重放 `language.suite.ad`（44 文件 / 715 行 / required 624），Gen1 / Gen2 / Gen3 逐行 **0 差异**、**0 `adapter_error`**，均得 **`508 PASS / 8 FAIL / 108 named_gap / 91 no_paired_av_check`**（Gen2 `218.08s`、Gen3 `216.30s`）。
  - **真实 `aac-cert evaluate` 与 4 项篡改反控**：全三代链实测返回 `exit 3` `cert.cl-incomplete`（`passed=508/624`）；4 项真实收据篡改（`forged-green` → `cert.cl-incomplete`、`duplicate-row` → `cert.duplicate-row`、`wrong-oracle` → `cert.oracle-mismatch`、`stale-gen` → `cert.stale-generation-report`）全部 `exit 3` 拒绝。
- **合入与最终同步后全量回归**：
  - `c1aa111a5b` 后 12 组 Cargo 套件全绿：`ace-av-core --lib` 131/131、`foreign_resources` 11/11、`ace-text-conformance` 20/20、`ace-data-conformance` 64/64、`ace-native --lib` 34/34、`collections_layout_tier` 3/3、`sched_m2_1067` 30/30、`ace-aac-bridge --lib` 3/3、`gen-next` 6/6 (+1 ignored)、`certification` 10/10、`ac_gen1` 29/29 (+2 ignored)、`auto-tool-execution` 50/50（15+35）；
  - `2cd898df1e` 后重编并实跑 `prepare-gen1`（`331.79s`）与固定组 `ace-aac-bridge`（**12/12 PASS**）、`case-aac-gen1-language-parity`（**29/29 PASS**，`348 SKIP`）；
  - 最终同步 `master@68bce0fdf3`（`af76e3542d`）后 `ace-native --test sched_m2_1067` **30/30 PASS**（`3.22s`）、`ace-aac-gen1-conformance --test certification` **10/10 PASS**（`0.01s`）。
- **遗留与交接（`D-1054-CL-INCOMPLETE` 阶段性关闭，余量转后续计划）**：
  - 116 条范围外/外部依赖 required CL（67 `AC-SCOPE-PYTHON`/`PLAN-1164`、26 `objects-null`/`1142 r5 BOUNDARY`、8 `json-csv`、1 AGE `node-values`、13 AAC 语言余量、1 `legacy.14_borrow.010_borrow_diff_types`）及最终签发证书交后续计划承接；`aac_baseline` 陈旧 `design59` 摘要钉保留归原基线维护方。
- **工作树与暂存清理**：`wt-guard.ps1` 检查 clean，已移除 `D:/autostack/.wt/lang-1143/auto-lang` 与 `plan-1143-dev` 分支，并删除 `D:/autostack/plan-artifacts/plan-1143/`（`794,791` 文件 / `4,876,716,202 B`），已登记 `.retention/policy.json`（`deleted-at-merge`）。


