---
plan_id: PLAN-1265
status: archived
feature_name: ACE Linux 泛型实例化与模板方法验收与修复
author: [Codex]
created_at: 2026-12-07
updated_at: 2026-12-08
plan_revision: 1
current_step: 7
total_steps: 7
review_verdict: pass
merged_commit: 2a8b6ae456b7734d4e93cb0892b466d68609b607
depends_on: [PLAN-1262, PLAN-1263]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r]
---

# PLAN-1265 · ACE Linux 泛型实例化与模板方法验收与修复

## 0. 变更摘要

2026-12-07 r1。将本批语言内容纳入 Linux 原生验收。沿用 1181、1251 已交付的 Windows 原生交叉构建、SCP、Aunix 实跑和独立预期判定。用户授权建立剩余各批计划，实施按仓库流程启动。

## 1. 目标

验收 泛型实例化与模板方法 的现行 AutoDown 原源及适用后端。按真实失败阶段修复差异，对照 Windows 原入口与 Aunix 原生行为。为本批具名跳过、缺检查和旧 VM 专项交付逐项结论。

## 2. 架构方案

`language.suite.ad` → `auto-case migration-inventory --schema-version 2` → Windows 准备并认证交付包 → SCP → Aunix 运行 → 按原独立预期判断。AV 以 Linux worker 执行，直接 AC 生成原生 ELF，A2R 发出 Rust 后交叉编译。Windows 保持原三个后端的验收入口。每格记录 Case ID、Check ID、后端、平台、源和预期摘要、构建/运行阶段与回执。

本批重点入口为 `ace-semantics` 的实例化/方法解析生产者与 Windows `case-ace-m2-generics-963`，在 `linux_lang.rs` 核对最终 AC 路由。

## 3. 技术栈和执行位置

Windows x64 专属检出 `D:/autostack/.wt/lang-1265/auto-lang` 与分支 `plan-1265-dev`。复用现有 Rust musl、Zig、Linux ELF 链接器和 Python 工具。Aunix `visus@192.168.29.131` 只接收验证包和有据的目标依赖。暂存目录为 `D:/autostack/plan-artifacts/plan-1265/` 和 `/home/visus/plan-artifacts/plan-1265/`，按修订、工具档、分包分目录留痕。

## 4. 需求分析与背景调查

依赖 PLAN-1262、PLAN-1263。入口、分批与交付去向见 [普通语言路线](../design/testing/ace-feature-organized-autodown-corpus.md#7-linux-普通语言后续批次)、[1181 回执](archive/1181-ace-linux-language-basics-controls.md#8-执行步骤)、[1251 回执](archive/1251-ace-linux-language-numbers-text-data.md#8-执行步骤) 和 [Linux 验收规范](../specs/auto-test-case/ace-linux-suite.md)。

2026-12-07 以现有 `auto-case.exe` 对主检出 `4cfb936063` 的语料做只读 v2 投影，suite SHA-256 为 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`。本批 61 个 Case，183 项启用、0 项具名跳过，另有 0 个只有旧 VM 检查的 Case。启用检查分布为 AV 61、直接 AC 61、A2R 61。冻结现行作者清单、具体检查身份及预期。任何模块中缺少某个后端检查的 Case 须按原生产者合同判定适用性。 工作阶段以当前工具和冻结语料重取，差额须逐行解释。

本批 canonical 作者文件

- `crates/auto-lang/test/cases/language/15_generics/spec-methods.case.ad`

## 5. 详细设计

| 验收包或阶段 | 选择边界 | Case | 启用 / 跳过 | 传输估算 |
| --- | --- | ---: | ---: | --- |
| 泛型实例、边界和实参 | 从 `av.parity.1088.generic-two-types` 到 `av.parity.1088.spaced-const-argument`，含首尾 | 31 | 93 / 0 | 参考 631 MiB |
| 模板方法与泛型枚举 | 从 `av.parity.1088.template-method-mutates` 到 `av.parity.1088.generic-method-result-context`，含首尾 | 30 | 90 / 0 | 参考 624 MiB |

估算以 1251 的约 406 MiB 基础包、每个 A2R ELF 约 6 MiB、每个实际 AC ELF 平均约 1.28 MiB 为参考。密集、需外部运行时或高风险的批次以单包实测修正。独立分包复用 Windows 已构建工具，源和 oracle 身份在各包保持一致。

实例化身份、类型和值实参顺序、模板方法的 receiver 均沿原语义入口。两个固定分包保持共同作者和执行顺序，集合、Spec 分派与 record 模板由后续计划承接。

失败先重放 Windows 同源原预期，再沿 Aunix 的实际执行或预期诊断入口定位。保留非零退出、信号、原始双流、诊断 stage/code 和原检查要求的生命周期观测。已有跳过保留 issue、reason、owner。确认适用的缺检查应从独立语言契约添加并重冻结。确认适用的跳过只能在原预期和双平台验证成立后转为通过。平台或后端边界须有现行合同与原 owner 的结论。环境阻塞、支持义务未完成及结果未执行时，保持本批相应验收项打开。

保留独立分包出口、交叉构建/SCP/运行分项耗时、各包大小和每格终态，供后续计划直接复用。

### 规范增量

| ID | 目标 | 计划交付记录 |
| --- | --- | --- |
| SD-01 | `docs/specs/auto-test-case/feature-organized-corpus.md` | 把本批实际双平台覆盖、执行边界及剩余义务写入当前规范，引用本计划，不提前登记通过。对应 AC-01、AC-04、AC-07 |

若实施改变已有 Linux 路由、包规范或兼容行为，复审前为实际行为追加 Spec delta，关联具体代码路径与验收条款。合入时同步普通语言路线中本批的交付状态及链接。

## 6. 测试设计

| ID | Case ID | 原预期与区分点 |
| --- | --- | --- |
| V-01 | `av.parity.1088.generic-two-types` | 两个实际类型对应不同实例，核对值及原调用目标 |
| V-02 | `av.parity.1088.spec-default-ambiguity` | 歧义在原阶段拒绝，和显式优先邻例对照 |
| V-03 | `av.parity.1088.template-method-module` | 跨模块模板实例实际参与生成与执行 |
| V-04 | `av.parity.1088.generic-enum-owned-payload` | 验证泛型 enum payload 跨调用的所有权和值 |

以上为代表种子，实施尚未运行。除原后端判据外，改动涉及共享验收链时验证包哈希失配在执行前拒绝和独立预期变异使真实选中行失败。涉及包或 Linux runner 时保留 1061/1179 的 `--stage hello` 与 `--stage repl` 实跑。

```text
# 对已有三端检查或实施补齐的适用 Case 使用普通语言包
python -B scripts/prepare_ace_linux.py --out <bundle> --zig <zig> --elf-linker <linker> --language-cases <case-ids>
scp -r <bundle> visus@192.168.29.131:<remote-parent>/
python3 <bundle>/ace_linux_suite.py --bundle <bundle> --revision <rev> --manifest-sha256 <sha256> --out <receipt> --stage language
```

子包由本批冻结的 Case ID 生成，便于按失败阶段复跑。 Windows 取原 `case-av-language-parity`、`case-ac-language-parity`、`case-a2r-language-parity` 的适用行和本批专题组。按改动检查 `case-ace-m2-generics-963`、`case-ace-source-instances-935`、`ace-semantics`。若更改验收链，追加 `infra-fixed` 及相关消费者。Windows 固定组保持其平台隔离。

## 7. 验收标准

- **AC-01**（work）冻结来源、工具、平台及全部 Case/Check 义务。现行行数与缺项逐项对账，前置计划证据可定位。
- **AC-02**（work）第 6 节代表路径从原作者数据到目标执行或预期诊断贯通。正反控制按原检查互相区分。
- **AC-03**（work）明确最小修复和生产者。适用检查双平台通过，受影响的邻例有原生命令和回执。冻结前已知跳过、缺检查和旧 VM 义务均有逐项处置。
- **AC-04**（work）各包结果可复验且无漏选、重选。双平台验收回执绑定源与预期。范围内必验项不得以环境失败或未执行关闭。
- **AC-05**（work）实测各包成本并对账本批的跨批承接义务。给出回执、支持边界和剩余项的关闭条件。
- **AC-06**（review）独立核对原义务守恒、关键控制、修复路径、复跑记录和规范增量，结论绑定冻结修订。
- **AC-07**（merge）执行交付所需固定组，回读落地规范，更新路线并归档、清理已登记材料。

## 8. 执行步骤

- [x] T-01 冻结选择和工具。owner_stage `work`。核对依赖和 v2 投影，写出当前逐行身份、来源和 Windows 首跑。AC-01。
  - `[✅]` 专树 `D:/autostack/.wt/lang-1265/{auto-lang,auto-down,auto-ui}`（`plan-1265-dev` 基面 `master@0579c16da1`）；`language.suite.ad` SHA-256 `4C051302434046D5AE08527CF8D90D4FD0F48AE2BA3512206EC9E348F5447FE1`（2,697 检查）；`15_generics/spec-methods.case.ad` 投影为 **61 Case / 183 三端启用 / 0 具名跳过**（`av` 61、`ac-direct` 61、`a2r` 61，零未声明后端；另有 3 项历史 `vm-stdout` 维持 `AV-ONLY-1078-1096` owner `PLAN-1078`），按作者文件顺序切分为 `part-a`（31 Case）与 `part-b`（30 Case）。Windows 基线（`run-dqn1rdn7`，226.18s）：`case-ac-language-parity` 528/528 PASS（本批 61/61）、`case-a2r-language-parity` 544/544 PASS（本批 61/61）、`case-ace-m2-generics-963` 10/10 PASS、`case-ace-source-instances-935` 12/12 PASS、`case-av-language-parity` 624 PASS / 0 FAIL / 1 既有范围外 `py.float-args.1129.torch-lr-computed` ERROR（本批 61/61 PASS）。
- [x] T-02 跑代表正反例。owner_stage `work`，依赖 T-01。用第 6 节命令和实际声明的路径验证 Aunix 格式、可达行为和独立预期。AC-02。
  - `[✅]` 种子包 `t02/bundle-seed`（V-01～V-04 4 Case / 12 检查；425.87 MiB，准备 190.99s，`tar | ssh` 36.52s，清单 `7bc21c920abba229db3fd24aae71d83367f13bb15b9cf72e41c0f17fe6449108`）Aunix 实跑（0.710s）：**12 PASS / 0 FAIL / 0 SKIP**（`work_leftovers: []`）。负控 1（篡改清单哈希）`exit 2`（`PREPARATION_REQUIRED`）；负控 2（篡改 `language-plan.json` 预期 `exit`）`exit 1`（`11 PASS / 1 FAIL / 0 SKIP`, `passed: false`）。
- [x] T-03 分包全跑及修复。owner_stage `work`，依赖 T-02。每个分包先跑源端与目标端对照，再逐包修复和回放。分包结果按 Case/Check 去重后合并。 跟踪当前适用的跳过、缺检查与旧义务。AC-03。
  - `[✅]` 两份独立分包在冻结基线 `0579c16da1` 上一次性全绿，**零代码修复需求**：
    - `t03/bundle-a`（31 Case / 93 检查；542.02 MiB，准备 63.77s，`tar | ssh` 45.71s，运行 2.389s，清单 `4696e05f7eaea40619b2b4174f1010c2e40d42601bf0c0e1ed6c4c422d621d69`）：**93 PASS / 0 FAIL / 0 SKIP**（`work_leftovers: []`）。
    - `t03/bundle-b`（30 Case / 90 检查；556.36 MiB，准备 64.89s，`tar | ssh` 42.75s，运行 2.371s，清单 `423554a4ac322ccd4ded96a93c1b780f41787e4d47a5d733d4eb7fa1d2e0ec8e`）：**90 PASS / 0 FAIL / 0 SKIP**（`work_leftovers: []`）。
- [x] T-04 双平台冻结复验。owner_stage `work`，依赖 T-03。复跑各包、跨批承接用例和受影响消费方，产出按检查身份合并的对账。AC-04。
  - `[✅]` 因零源码改动，复用冻结修订 `0579c16da1` 的双平台完整回执：Aunix 两包去重并集精确 **183 PASS / 0 FAIL / 0 SKIP**（与 `t01/ledger.json` 183 项 1:1 一致）；`--stage hello` / `--stage repl` / `--stage tests` 全部 `exit 0`；Windows `run-dqn1rdn7` 同修订 5 组覆盖本批全部 183 启用项 PASS。
- [x] T-05 准备交付。owner_stage `work`，依赖 T-04。记录成本、边界、剩余项与下一批输入，更新规范增量草案。AC-05。
  - `[✅]` 规范增量 SD-01 已写入 `docs/specs/auto-test-case/feature-organized-corpus.md` 并于 `plan-1265-dev` 提交；分包成本基线（542.02+556.36 MiB / `tar | ssh` 45.71+42.75s / Aunix 2.39+2.37s）交下一批 `PLAN-1266`（`15_generics` 集合、Spec 分派与记录模板，50 Case / 147 启用 / 2 跳过）。交 T-06 独立复审。
- [x] T-06 独立复审。owner_stage `review`，依赖 T-05。复核源码、预期、实际执行、回执与文档。AC-06。
- [x] T-07 合入与归档。owner_stage `merge`，依赖 T-06 pass。按冻结写面执行固定组和落地主线复读，更新路线和归档。AC-07。

若环境提供任务跟踪器，以 T-01 至 T-07 原编号登记。

## 9. 复审记录

2026-12-07 · stage `new` · PLAN-1265 r1 · outcome `pass` · next `work`。已核对作者范围和分包，工作入口等待列明的依赖与仓库开工流程。
2026-12-08 · stage `review` · PLAN-1265 · verdict `pass` · next `merge`。独立复审冻结修订 `0579c16da1`（零代码修改）与 `plan-1265-dev@7e962c63d1`（SD-01 `feature-organized-corpus.md`），确认 0 workaround、0 新增技术债；Aunix `t03/bundle-a`（93/0/0）+ `t03/bundle-b`（90/0/0）去重并集精确 183 PASS / 0 FAIL / 0 SKIP（与 `t01/ledger.json` 183 项 1:1 一致，保留 3 项历史 `vm-stdout` `AV-ONLY-1078-1096`）；Windows `run-dqn1rdn7` 确认本批 `av` 61/61、`ac-direct` 61/61、`a2r` 61/61、`case-ace-m2-generics-963` 10/10、`case-ace-source-instances-935` 12/12 全绿，且 `case-av-language-parity` 仅有的 1 项 ERROR 经核实为范围外既有的 `py.float-args.1129.torch-lr-computed`；`merge-tree` `1149dab9a0` 无冲突。
2026-12-08 · stage `merge` · PLAN-1265 · outcome `archived`。
- **主干合入**：`2a8b6ae456b7734d4e93cb0892b466d68609b607`（SD-01 `docs/specs/auto-test-case/feature-organized-corpus.md` 已落地主线并回读核对）。
- **路线更新**：`docs/design/testing/ace-feature-organized-autodown-corpus.md` §7 已登记 PLAN-1265 实测与归档链接。
- **路径对账与合入即删**：Windows `D:/autostack/plan-artifacts/plan-1265/`（11,784 文件 / 1,954,912,854 字节）与 Aunix `/home/visus/plan-artifacts/plan-1265`（508 文件 / 1,598,645,946 字节）均已实测计量并删除；全盘零散落 `*1265*` 目录，共享 `D:/autostack/plan-artifacts/plan-1061-replay-20261201/elf-linker` 保持不动；`D:/autostack/plan-artifacts/.retention/policy.json` 已刷新为 `deleted-at-merge`。
- **归档路径**：`docs/plans/archive/1265-ace-linux-language-generic-instances-methods.md`；随后对 `.wt/lang-1265/{auto-lang,auto-down,auto-ui}` 执行 `wt-guard.ps1` 全部 `clean` 并移除工作树与 `plan-1265-dev`。

## 10. 待澄清事项

T-01 负责当前语料增量、既有跳过和缺失后端的适用性核对。T-02 负责本批代表行的真实路径、工具及 fixture 取证。如发现需要变更已有语言语义或平台支持合同，由相应 owner 确认前置条件后继续。
