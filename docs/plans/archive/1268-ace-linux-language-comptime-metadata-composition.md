---
plan_id: PLAN-1268
status: archived
feature_name: ACE Linux 编译期、属性与普通语言组合验收与修复
author: [Codex]
created_at: 2026-12-07
updated_at: 2026-12-08
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1266, PLAN-1267]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r]
---

# PLAN-1268 · ACE Linux 编译期、属性与普通语言组合验收与修复

## 0. 变更摘要

2026-12-07 r1。将本批语言内容纳入 Linux 原生验收。沿用 1181、1251 已交付的 Windows 原生交叉构建、SCP、Aunix 实跑和独立预期判定。用户授权建立剩余各批计划，实施按仓库流程启动。

## 1. 目标

验收 编译期、属性与普通语言组合 的现行 AutoDown 原源及适用后端。按真实失败阶段修复差异，对照 Windows 原入口与 Aunix 原生行为。为本批具名跳过、缺检查和旧 VM 专项交付逐项结论。

## 2. 架构方案

`language.suite.ad` → `auto-case migration-inventory --schema-version 2` → Windows 准备并认证交付包 → SCP → Aunix 运行 → 按原独立预期判断。AV 以 Linux worker 执行，直接 AC 生成原生 ELF，A2R 发出 Rust 后交叉编译。Windows 保持原三个后端的验收入口。每格记录 Case ID、Check ID、后端、平台、源和预期摘要、构建/运行阶段与回执。

本批重点入口为 `ace-comptime` 与 `case-ace-source-cte-936` 的编译期生产者，经 AV/直接 AC/A2R 的真实源入口，从 Aunix 校验组合输出。

## 3. 技术栈和执行位置

Windows x64 专属检出 `D:/autostack/.wt/lang-1268/auto-lang` 与分支 `plan-1268-dev`。复用现有 Rust musl、Zig、Linux ELF 链接器和 Python 工具。Aunix `visus@192.168.29.131` 只接收验证包和有据的目标依赖。暂存目录为 `D:/autostack/plan-artifacts/plan-1268/` 和 `/home/visus/plan-artifacts/plan-1268/`，按修订、工具档、分包分目录留痕。

## 4. 需求分析与背景调查

依赖 PLAN-1266、PLAN-1267。入口、分批与交付去向见 [普通语言路线](../design/testing/ace-feature-organized-autodown-corpus.md#7-linux-普通语言后续批次)、[1181 回执](archive/1181-ace-linux-language-basics-controls.md#8-执行步骤)、[1251 回执](archive/1251-ace-linux-language-numbers-text-data.md#8-执行步骤) 和 [Linux 验收规范](../specs/auto-test-case/ace-linux-suite.md)。

2026-12-07 以现有 `auto-case.exe` 对主检出 `4cfb936063` 的语料做只读 v2 投影，suite SHA-256 为 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`。本批 45 个 Case，124 项启用、5 项具名跳过，另有 2 个只有旧 VM 检查的 Case。启用检查分布为 AV 43、直接 AC 38、A2R 43。两条旧权限用例通过旧 VM 出口归属单独验收。普通语言组合须消费调度器和泛型批的已交付路径。 工作阶段以当前工具和冻结语料重取，差额须逐行解释。

本批 canonical 作者文件

- `crates/auto-lang/test/cases/language/16_comptime/evaluation-macros.case.ad`
- `crates/auto-lang/test/cases/language/18_metadata/attributes.case.ad`
- `crates/auto-lang/test/cases/language/18_metadata/legacy-permission-values.case.ad`
- `crates/auto-lang/test/cases/language/21_composition/ordinary-projects.case.ad`
- `crates/auto-lang/test/cases/language/21_composition/control-effects.case.ad`

## 5. 详细设计

| 验收包或阶段 | 选择边界 | Case | 启用 / 跳过 | 传输估算 |
| --- | --- | ---: | ---: | --- |
| CTFE 与属性 | `16_comptime/evaluation-macros.case.ad`、`18_metadata/attributes.case.ad`、`18_metadata/legacy-permission-values.case.ad` | 41 | 114 / 3 | 参考 685 MiB |
| 普通语言组合及签章 | `21_composition/ordinary-projects.case.ad`、`21_composition/control-effects.case.ad` | 4 | 10 / 2 | 参考 432 MiB |

估算以 1251 的约 406 MiB 基础包、每个 A2R ELF 约 6 MiB、每个实际 AC ELF 平均约 1.28 MiB 为参考。密集、需外部运行时或高风险的批次以单包实测修正。独立分包复用 Windows 已构建工具，源和 oracle 身份在各包保持一致。

两条 `legacy-permission-values.case.ad` 仅有旧 VM stdout，映射原权限值语义与实际兼容入口，适用义务按原输出验收。为普通语言完成全范围对账，汇总 1181、1251 和本系列核心计划的双平台结果，再开放 FFI 专项。

失败先重放 Windows 同源原预期，再沿 Aunix 的实际执行或预期诊断入口定位。保留非零退出、信号、原始双流、诊断 stage/code 和原检查要求的生命周期观测。已有跳过保留 issue、reason、owner。确认适用的缺检查应从独立语言契约添加并重冻结。确认适用的跳过只能在原预期和双平台验证成立后转为通过。平台或后端边界须有现行合同与原 owner 的结论。环境阻塞、支持义务未完成及结果未执行时，保持本批相应验收项打开。

合并普通语言已交付回执，对账源身份、检查状态和仍由旧标准库/Python/FFI 计划承接的项目。组合 Case 的输出需在当前冻结版本原生重跑。

### 规范增量

| ID | 目标 | 计划交付记录 |
| --- | --- | --- |
| SD-01 | `docs/specs/auto-test-case/feature-organized-corpus.md` | 把本批实际双平台覆盖、执行边界及剩余义务写入当前规范，引用本计划，不提前登记通过。对应 AC-01、AC-04、AC-07 |

若实施改变已有 Linux 路由、包规范或兼容行为，复审前为实际行为追加 Spec delta，关联具体代码路径与验收条款。合入时同步普通语言路线中本批的交付状态及链接。

## 6. 测试设计

| ID | Case ID | 原预期与区分点 |
| --- | --- | --- |
| V-01 | `av.parity.1091.real-cte-call` | 核对编译期求值产物与运行结果，非法宏/折叠诊断以原阶段拒绝 |
| V-02 | `av.parity.1092.async-attribute-keeps-future-effect` | 属性后保留 Future effect，消费调度器批交付 |
| V-03 | `av.parity.1095.task-language-composition` | 模块、任务与最终原输出组合实跑 |
| V-04 | `av.parity.1096.combined-acceptance` | 调用、动态记录与 finally 同源组合，用原独立预期验证 |

以上为代表种子，实施尚未运行。除原后端判据外，改动涉及共享验收链时验证包哈希失配在执行前拒绝和独立预期变异使真实选中行失败。涉及包或 Linux runner 时保留 1061/1179 的 `--stage hello` 与 `--stage repl` 实跑。

```text
# 对已有三端检查或实施补齐的适用 Case 使用普通语言包
python -B scripts/prepare_ace_linux.py --out <bundle> --zig <zig> --elf-linker <linker> --language-cases <case-ids>
scp -r <bundle> visus@192.168.29.131:<remote-parent>/
python3 <bundle>/ace_linux_suite.py --bundle <bundle> --revision <rev> --manifest-sha256 <sha256> --out <receipt> --stage language
```

子包由本批冻结的 Case ID 生成，便于按失败阶段复跑。 Windows 取原 `case-av-language-parity`、`case-ac-language-parity`、`case-a2r-language-parity` 的适用行和本批专题组。按改动检查 `ace-comptime`、`case-ace-source-cte-936`、`case-ace-m2-control-effects-965`。若更改验收链，追加 `infra-fixed` 及相关消费者。Windows 固定组保持其平台隔离。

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
  - `[✅]` 依赖 `PLAN-1266`、`PLAN-1267` 均已归档；以 `e10e196edb` 对冻结语料 `language.suite.ad`（SHA-256 `4C051302434046D5AE08527CF8D90D4FD0F48AE2BA3512206EC9E348F5447FE1`）投影 `migration-inventory --schema-version 2` 生成 `t01/ledger.json`：精确 **45 Case / 124 三端启用（`av` 43、`ac-direct` 38、`a2r` 43）/ 5 具名跳过 / 2 仅旧 VM**（另有 46 项历史 `vm-result`/`vm-stdout` 维持 `AV-ONLY-1078-1096`）。写出 `seeds.txt`（4）、`ctfe-meta.txt`（39）、`composition.txt`（4）、`legacy-perm.txt`（2）。
  - `[✅]` Windows 基线固定组（`242.56s`）：`case-ac-language-parity` 528/528 PASS（本批 38 PASS / 8 SKIP）、`case-a2r-language-parity` 544/544 PASS（本批 43 PASS / 8 SKIP）、`ace-comptime` 136 PASS、`case-ace-source-cte-936` 14/14 PASS、`case-ace-m2-control-effects-965` 15/15 PASS、`case-av-language-parity` 本批 **43/43 PASS**（整组 623 PASS / 8 SKIP / 2 范围外既有 torch ERROR：`py.float-args.1129.torch-lr-computed`、`py.reflected.1137.torch-both-sides`）。
  - `[✅]` 两条仅旧 VM 用例 `legacy.20_permission.{001_scalar_mode,002_ext_policy}` 仅声明 `vm-stdout`（`AV-ONLY-1078-1096`），Linux ACE 三端验证器不含旧 `avm` 阶段；Windows `cargo test -p auto-lang --lib tests::vm_file_tests::test_20_permission_ -- --ignored` 实跑 **2/2 PASS**（2.93s）。
- [x] T-02 跑代表正反例。owner_stage `work`，依赖 T-01。用第 6 节命令和实际声明的路径验证 Aunix 格式、可达行为和独立预期。AC-02。
  - `[✅]` 种子包 `t02/bundle-seeds`（V-01～V-04 4 Case / 12 检查；430.96 MiB / 451,893,783 B，准备 183.73s，`tar | ssh` 29.22s，清单 `86b33939afc6017cef0cb770ed37a5a77efb9456617e21fa0b3db364b2e19615`）Aunix 实跑（0.511s，`work_leftovers: []`）：**9 PASS / 0 FAIL / 3 SKIP**（`POS_EXIT=0`，`passed: true`）。
  - `[✅]` 负控 1（错误 `--manifest-sha256`）`exit 2`（`PREPARATION_REQUIRED`）；负控 2（篡改 `av.parity.1091.real-cte-call` `av` `expect.exit=99` 并重算清单 `a3c818f6...`）`exit 1`（8 PASS / 1 FAIL / 3 SKIP，`passed: false`，`exit mismatch: expected 99, actual 42`）。
- [x] T-03 分包全跑及修复。owner_stage `work`，依赖 T-02。每个分包先跑源端与目标端对照，再逐包修复和回放。分包结果按 Case/Check 去重后合并。 跟踪当前适用的跳过、缺检查与旧义务。AC-03。
  - `[✅]` 分两包在 Aunix 一次实跑全部通过（**零代码修改**）：
    - `t03/bundle-ctfe-meta`（39 Case / 117 检查；553.54 MiB / 580,423,543 B，准备 56.66s，`tar | ssh` 36.03s，运行 3.086s，清单 `3bc032369e3696345cdc353ae8c49c62d9840415d14b23467a3b18029c372c60`）：**114 PASS / 0 FAIL / 3 SKIP**（`work_leftovers: []`）。
    - `t03/bundle-composition`（4 Case / 12 检查；434.09 MiB / 455,173,729 B，准备 46.68s，`tar | ssh` 29.14s，运行 0.614s，清单 `e622a1d2c29d9915ea25efc645bcec9abd31b7c55c285b97f30627045b1357f1`）：**10 PASS / 0 FAIL / 2 SKIP**（`work_leftovers: []`）。
- [x] T-04 双平台冻结复验。owner_stage `work`，依赖 T-03。复跑各包、跨批承接用例和受影响消费方，产出按检查身份合并的对账。AC-04。
  - `[✅]` 冻结修订 `e10e196edb` 两包去重并集校验：`UNION_VERIFIED=OK`（129 项三端检查与 `t01/ledger.json` 1:1 完全一致：**124 PASS / 0 FAIL / 5 SKIP**，0 漏选、0 重复）；`--stage hello` / `--stage repl` / `--stage tests` 全部 `exit 0`。
  - `[✅]` 5 项跳过全部保持原 `PLAN-1068` 合同（`D-1144-C1` 1 项 + `D-1144-01` 4 项）；2 项仅旧 VM 用例按 `AV-ONLY-1078-1096` 在 Windows 实跑 2/2 PASS。普通语言核心批次（`PLAN-1181`、`PLAN-1251`、`PLAN-1258..1268`）至此在 Windows 与 Aunix 双平台全部收口。
- [x] T-05 准备交付。owner_stage `work`，依赖 T-04。记录成本、边界、剩余项与下一批输入，更新规范增量草案。AC-05。
  - `[✅]` SD-01 已写入 `docs/specs/auto-test-case/feature-organized-corpus.md` 并于 `plan-1268-dev` 提交（`be85f90af23cbd09791d0db7092b1fc0dece41b7`）。下一批 `PLAN-1269` 承接旧标准库 54 仅旧 VM 用例，后续 `PLAN-1270`/`1271` 承接 Python 专项，`PLAN-1272` 承接 `19_ffi` 与总收口。交 T-06 独立复审。
- [x] T-06 独立复审。owner_stage `review`，依赖 T-05。复核源码、预期、实际执行、回执与文档。AC-06。
  - `[✅]` 独立核对冻结修订 `e10e196edb`、规范提交 `be85f90af2`（零代码修改）与 `master` 无冲突 `merge-tree`（`4a0413ab9c`）；核对 45 Case / 124 三端启用 / 5 跳过 / 2 仅旧 VM 1:1 守恒、Aunix 124 PASS / 0 FAIL / 5 SKIP、正反控 `--stage hello`/`repl`/`tests` 全过、Windows 固定组与 `20_permission` 2/2 PASS。结论：PASS。
- [x] T-07 合入与归档。owner_stage `merge`，依赖 T-06 pass。按冻结写面执行固定组和落地主线复读，更新路线和归档。AC-07。
  - `[✅]` 已通过 `git merge --no-ff plan-1268-dev` 合入 `master`（合并提交 `209a6625bb97c8b73c94aacbffde5659d310c178`）；SD-01 已落地 `master`；已更新路线文档、删除双端暂存并归档。

若环境提供任务跟踪器，以 T-01 至 T-07 原编号登记。

## 9. 复审记录

2026-12-07 · stage `new` · PLAN-1268 r1 · outcome `pass` · next `work`。已核对作者范围和分包，工作入口等待列明的依赖与仓库开工流程。

2026-12-08 · stage `review` · 绑定修订 `e10e196edb80d8858b243a9e8168d459a6b39085` / `be85f90af23cbd09791d0db7092b1fc0dece41b7` · outcome `pass` · next `merge`。零代码修改；独立复审核验 `16_comptime` + `18_metadata` + `21_composition` 129 项三端检查 1:1 并集（124 PASS / 0 FAIL / 5 SKIP）、2 项 `20_permission` 旧 VM 实跑（2/2 PASS）、正反控与 `--stage hello`/`repl`/`tests` 全过及 SD-01 规范增量。

2026-12-08 · stage `merge` · 合并提交 `209a6625bb97c8b73c94aacbffde5659d310c178` · outcome `archived`。
- 落地复验：SD-01 已落地 `docs/specs/auto-test-case/feature-organized-corpus.md`。
- merge-time 清理与路径对账：Windows `D:/autostack/plan-artifacts/plan-1268/`（17,956 文件，2,620,920,644 B）与 Aunix `/home/visus/plan-artifacts/plan-1268/`（363 文件，1,487,731,768 B）已整目录删除，无任何遗留 `*1268*` 散落路径。

## 10. 待澄清事项

T-01 负责当前语料增量、既有跳过和缺失后端的适用性核对。T-02 负责本批代表行的真实路径、工具及 fixture 取证。如发现需要变更已有语言语义或平台支持合同，由相应 owner 确认前置条件后继续。
