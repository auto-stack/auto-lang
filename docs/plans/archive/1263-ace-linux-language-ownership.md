---
plan_id: PLAN-1263
status: archived
feature_name: ACE Linux 借用、移动与资源所有权验收与修复
author: [Codex]
created_at: 2026-12-07
updated_at: 2026-12-07
plan_revision: 1
current_step: 7
total_steps: 7
review_verdict: pass
merged_commit: cca7ff1abcfd897eba8eb7fb9e3152548c5fe3ac
depends_on: [PLAN-1259, PLAN-1260]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md, docs/specs/auto-ac/linux-native-platform.md, docs/specs/auto-test-case/ace-linux-suite.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r]
---

# PLAN-1263 · ACE Linux 借用、移动与资源所有权验收与修复

## 0. 变更摘要

2026-12-07 r1。将本批语言内容纳入 Linux 原生验收。沿用 1181、1251 已交付的 Windows 原生交叉构建、SCP、Aunix 实跑和独立预期判定。用户授权建立剩余各批计划，实施按仓库流程启动。

## 1. 目标

验收 借用、移动与资源所有权 的现行 AutoDown 原源及适用后端。按真实失败阶段修复差异，对照 Windows 原入口与 Aunix 原生行为。为本批具名跳过、缺检查和旧 VM 专项交付逐项结论。

## 2. 架构方案

`language.suite.ad` → `auto-case migration-inventory --schema-version 2` → Windows 准备并认证交付包 → SCP → Aunix 运行 → 按原独立预期判断。AV 以 Linux worker 执行，直接 AC 生成原生 ELF，A2R 发出 Rust 后交叉编译。Windows 保持原三个后端的验收入口。每格记录 Case ID、Check ID、后端、平台、源和预期摘要、构建/运行阶段与回执。

本批重点入口为 `experimental/ace/crates/native/src/linux_lang.rs` 的通用/集合路由、原 `ace-lowering` 生产者和 `case-ace-m1-resource-915`。

## 3. 技术栈和执行位置

Windows x64 专属检出 `D:/autostack/.wt/lang-1263/auto-lang` 与分支 `plan-1263-dev`。复用现有 Rust musl、Zig、Linux ELF 链接器和 Python 工具。Aunix `visus@192.168.29.131` 只接收验证包和有据的目标依赖。暂存目录为 `D:/autostack/plan-artifacts/plan-1263/` 和 `/home/visus/plan-artifacts/plan-1263/`，按修订、工具档、分包分目录留痕。

## 4. 需求分析与背景调查

依赖 PLAN-1259、PLAN-1260。入口、分批与交付去向见 [普通语言路线](../design/testing/ace-feature-organized-autodown-corpus.md#7-linux-普通语言后续批次)、[1181 回执](archive/1181-ace-linux-language-basics-controls.md#8-执行步骤)、[1251 回执](archive/1251-ace-linux-language-numbers-text-data.md#8-执行步骤) 和 [Linux 验收规范](../specs/auto-test-case/ace-linux-suite.md)。

2026-12-07 以现有 `auto-case.exe` 对主检出 `4cfb936063` 的语料做只读 v2 投影，suite SHA-256 为 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`。本批 64 个 Case，190 项启用、1 项具名跳过，另有 0 个只有旧 VM 检查的 Case。启用检查分布为 AV 64、直接 AC 63、A2R 63。冻结现行作者清单、具体检查身份及预期。任何模块中缺少某个后端检查的 Case 须按原生产者合同判定适用性。 工作阶段以当前工具和冻结语料重取，差额须逐行解释。

本批 canonical 作者文件

- `crates/auto-lang/test/cases/language/12_ownership/borrows-moves.case.ad`

## 5. 详细设计

| 验收包或阶段 | 选择边界 | Case | 启用 / 跳过 | 传输估算 |
| --- | --- | ---: | ---: | --- |
| 基础借用与所有权传递 | 从 `av.parity.1086.mut-reborrow` 到 `legacy.99_plan231.010_mutfn_int_no_fstr`，含首尾 | 32 | 95 / 0 | 参考 632 MiB |
| 视图返回及容器生命周期 | 从 `av.parity.1086.return-external-view` 到 `av.parity.1145.immutable-write-named-rejection`，含首尾 | 32 | 95 / 1 | 参考 637 MiB |

估算以 1251 的约 406 MiB 基础包、每个 A2R ELF 约 6 MiB、每个实际 AC ELF 平均约 1.28 MiB 为参考。密集、需外部运行时或高风险的批次以单包实测修正。独立分包复用 Windows 已构建工具，源和 oracle 身份在各包保持一致。

同一作者文件保留单一负责人。两个固定分包各自接受成功、拒绝与资源释放观测，出现资源争议时以原 trace/事件或生产者真实观测核验。

失败先重放 Windows 同源原预期，再沿 Aunix 的实际执行或预期诊断入口定位。保留非零退出、信号、原始双流、诊断 stage/code 和原检查要求的生命周期观测。已有跳过保留 issue、reason、owner。确认适用的缺检查应从独立语言契约添加并重冻结。确认适用的跳过只能在原预期和双平台验证成立后转为通过。平台或后端边界须有现行合同与原 owner 的结论。环境阻塞、支持义务未完成及结果未执行时，保持本批相应验收项打开。

保留独立分包出口、交叉构建/SCP/运行分项耗时、各包大小和每格终态，供后续计划直接复用。

### 规范增量

| ID | 目标 | 计划交付记录 |
| --- | --- | --- |
| SD-01 | `docs/specs/auto-test-case/feature-organized-corpus.md` | 把本批实际双平台覆盖、执行边界及剩余义务写入当前规范，引用本计划，不提前登记通过。对应 AC-01、AC-04、AC-07 |
| SD-02 | `docs/specs/auto-ac/linux-native-platform.md` | 记录 `linux_lang::build_module_elf` 的 `verify_mir` 源诊断转发与 `ac/mir-native-scalar-v1` `Arm::Owned` lowering。对应 AC-03、AC-06 |
| SD-03 | `docs/specs/auto-test-case/ace-linux-suite.md` | 记录 `ac-av/collections-source-run-v1` 配方及 `ace_linux_suite.py::_a2r_backend_outcome` 对齐。对应 AC-03、AC-06 |

若实施改变已有 Linux 路由、包规范或兼容行为，复审前为实际行为追加 Spec delta，关联具体代码路径与验收条款。合入时同步普通语言路线中本批的交付状态及链接。

## 6. 测试设计

| ID | Case ID | 原预期与区分点 |
| --- | --- | --- |
| V-01 | `av.parity.1086.mut-reborrow` | 合法重借用写回，核对所有者和后续读取 |
| V-02 | `av.parity.1086.use-after-move` | 移动后的非法重用在原阶段拒绝 |
| V-03 | `av.parity.1086.return-external-view` | 外部视图可返回，与 return-local-view 拒绝成对 |
| V-04 | `av.parity.1145.immutable-write-named-rejection` | 核对具名拒绝及真实执行边界 |

以上为代表种子，实施尚未运行。除原后端判据外，改动涉及共享验收链时验证包哈希失配在执行前拒绝和独立预期变异使真实选中行失败。涉及包或 Linux runner 时保留 1061/1179 的 `--stage hello` 与 `--stage repl` 实跑。

```text
# 对已有三端检查或实施补齐的适用 Case 使用普通语言包
python -B scripts/prepare_ace_linux.py --out <bundle> --zig <zig> --elf-linker <linker> --language-cases <case-ids>
scp -r <bundle> visus@192.168.29.131:<remote-parent>/
python3 <bundle>/ace_linux_suite.py --bundle <bundle> --revision <rev> --manifest-sha256 <sha256> --out <receipt> --stage language
```

子包由本批冻结的 Case ID 生成，便于按失败阶段复跑。 Windows 取原 `case-av-language-parity`、`case-ac-language-parity`、`case-a2r-language-parity` 的适用行和本批专题组。按改动检查 `case-ace-m1-resource-915`、`case-ace-m1-native-resource-923`、`ace-lowering`。若更改验收链，追加 `infra-fixed` 及相关消费者。Windows 固定组保持其平台隔离。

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
  - `[✅]` 专树 `D:/autostack/.wt/lang-1263/{auto-lang,auto-down,auto-ui}`（`plan-1263-dev` 基面 `master@49a74f740a`）；`language.suite.ad` SHA-256 `4C051302434046D5AE08527CF8D90D4FD0F48AE2BA3512206EC9E348F5447FE1`（2,697 检查）；`12_ownership/borrows-moves.case.ad` 投影为 **64 Case / 190 启用 / 1 跳过**（`av` 64、`ac-direct` 63 + 1 跳过、`a2r` 63 + 1 未声明），并按计划切分为 `part-a`（32 Case）与 `part-b`（32 Case）。1 项跳过保留 `PLAN-1068` 合同：`legacy.08_strings.016_heaprc_string_pool`（`D-1144-01`）；1 项未声明 `a2r` 为 `legacy.14_borrow.017_str_slice_mixed`（借用冲突反例）。Windows 基线（`run-k38ioesb`）：`case-ac-language-parity` 528/528 PASS（本批 63 PASS）、`case-a2r-language-parity` 544/544 PASS（本批 63 PASS）、`case-ace-m1-native-resource-923` 9/9 PASS、`case-av-language-parity` 623 PASS / 0 FAIL / 2 既有 torch ERROR（本批 64/64 PASS）；`case-ace-m1-resource-915` 24 PASS / 5 既有 `av/resource-run-v1 infra failure` ERROR。
- [x] T-02 跑代表正反例。owner_stage `work`，依赖 T-01。用第 6 节命令和实际声明的路径验证 Aunix 格式、可达行为和独立预期。AC-02。
  - `[✅]` 种子包 `t02/bundle-seed`（V-01～V-04 4 Case / 12 检查；421.2 MiB，准备 240.19s，`tar | ssh` 37.40s，清单 `6a537e9d...`）Aunix 实跑（0.50s）：**10 PASS / 2 FAIL**，暴露 `av.parity.1086.use-after-move` 在 `ac-direct`（`mn.admit.mir` 未转源诊断）与 `a2r`（`lowering: a2x.unsupported-expr` 未按 `backend` 结构化诊断判定）的差距；两项负控通过（`exit 2`、`exit 1`）。
- [x] T-03 分包全跑及修复。owner_stage `work`，依赖 T-02。每个分包先跑源端与目标端对照，再逐包修复和回放。分包结果按 Case/Check 去重后合并。 跟踪当前适用的跳过、缺检查与旧义务。AC-03。
  - `[✅]` 发现并根因修复 4 项 Linux 对等缺口，统一提交为 `2ea4fc3be6` `fix(ace-linux): verify_mir diagnostics, A2R lowering outcome, scalar Arm::Owned, and collections-source AV recipe (Plan 1263)`：
    1. `linux_lang::build_module_elf` 在三臂分发前调用 `verify_mir(&module)` 并转换 `MirVerifyError::Invalid` / `MnError::MirVerify` / `MnError::Source` 为 `mn.source-diagnostic/1`。
    2. `driver.rs` 开放 `pub(crate) Arm` / `arm_of_domain`，`ac/mir-native-scalar-v1` 在 `Arm::Owned`（`Text` / `TextRecord`）时改走 `lower_checked_owned`（修复 `av.parity.1086.owned-transfer`）。
    3. `prepare_ace_linux.py` 与 `ace_linux_suite.py::judge_language_av` 支持 `ac-av/collections-source-run-v1`（`av.collections/1` 及无 `step.console` 负载，修复 `av.parity.1086.collections-str`）。
    4. `ace_linux_suite.py::_a2r_backend_outcome` 对齐 Windows `ac_a2r_lang.rs::backend_outcome`。
  - `[✅]` `ace-native --lib` **41/41 PASS**、`ace-linux-ac-lang` 编译通过、`test_fixed_groups.py -k linux_language` **5/5 PASS**（0.107s）。
- [x] T-04 双平台冻结复验。owner_stage `work`，依赖 T-03。复跑各包、跨批承接用例和受影响消费方，产出按检查身份合并的对账。AC-04。
  - `[✅]` 冻结提交 `2ea4fc3be6a012ffe56f689e02e2483817e98cdb` Aunix 实跑（`work_leftovers: []`）：
    - `t04/bundle-a`（32 Case / 95 检查；605.0 MiB，准备 68.93s，`tar | ssh` 44.73s，运行 2.44s，清单 `cb423138...`）：**95 PASS / 0 FAIL / 0 SKIP**（AC 臂 `collections: 18`、`generic: 10`、预期诊断 `4`）。
    - `t04/bundle-b`（32 Case / 96 检查；611.0 MiB，准备 62.23s，`tar | ssh` 45.08s，运行 3.50s，清单 `d316164f...`）：**95 PASS / 0 FAIL / 1 SKIP**（AC 臂 `collections: 17`、`generic: 4`、`closures: 4`、预期诊断 `6`、跳过 `legacy.08_strings.016_heaprc_string_pool`）。
    - 两包去重并集 = 精确 **190 PASS / 0 FAIL / 1 SKIP**（与 `t01/ledger.json` 191 项逐行 1:1 一致）；`t04-a` `--stage hello`/`repl`/`tests` 全部 `exit 0`，负控 1 `exit 2`、负控 2 `exit 1`。
  - `[✅]` Windows 同冻结提交（`run-t7a5v7fl`）：`case-ac-language-parity` **PASS**（528/528，本批 63 PASS）、`case-a2r-language-parity` **PASS**（544/544，本批 63 PASS）、`case-ace-m1-native-resource-923` **PASS**（9/9）、`infra-fixed` **PASS**、`case-av-language-parity` 本批 64/64 PASS（仅含 1 条范围外 torch 冷导入 ERROR）。
- [x] T-05 准备交付。owner_stage `work`，依赖 T-04。记录成本、边界、剩余项与下一批输入，更新规范增量草案。AC-05。
  - `[✅]` 规范增量 SD-01～SD-03 已在 `plan-1263-dev` 提交；分包成本基线（605.0+611.0 MiB / `tar | ssh` 44.73+45.08s / Aunix 2.44+3.50s）交下一批 `PLAN-1264`（`13_errors`+`14_generators`，53 Case / 158 启用 / 1 跳过）。交 T-06 独立复审。
- [x] T-06 独立复审。owner_stage `review`，依赖 T-05。复核源码、预期、实际执行、回执与文档。AC-06。
- [x] T-07 合入与归档。owner_stage `merge`，依赖 T-06 pass。按冻结写面执行固定组和落地主线复读，更新路线和归档。AC-07。

若环境提供任务跟踪器，以 T-01 至 T-07 原编号登记。

## 9. 复审记录

2026-12-07 · stage `new` · PLAN-1263 r1 · outcome `pass` · next `work`。已核对作者范围和分包，工作入口等待列明的依赖与仓库开工流程。
2026-12-07 · stage `review` · PLAN-1263 · verdict `pass` · next `merge`。独立复审冻结代码提交 `2ea4fc3be6a012ffe56f689e02e2483817e98cdb`（5 文件 +191/-7）与 SD-01～SD-03 规范增量，确认 0 workaround、0 新增技术债、`ace-native --lib` 41/41 PASS、`test_fixed_groups.py -k linux_language` 5/5 PASS、`t04/bundle-a`+`t04/bundle-b` 去重并集精确 190 PASS / 0 FAIL / 1 SKIP（与 `t01/ledger.json` 191 行 1:1 一致，保留 1 个既有 `D-1144-01` owner `PLAN-1068` 跳过与 1 个未声明 `a2r`）、Windows 同冻结提交复验通过，`merge-tree` 对 `master@f1610c0564` 无冲突。
2026-12-07 · stage `merge` · PLAN-1263 · outcome `archived`。
- **Spec 提交**：`14f297ebcc1b085c506dd4a814e58f83a0593b5d`（SD-01 `docs/specs/auto-test-case/feature-organized-corpus.md`、SD-02 `docs/specs/auto-ac/linux-native-platform.md`、SD-03 `docs/specs/auto-test-case/ace-linux-suite.md`）。
- **主干合入**：`cca7ff1abcfd897eba8eb7fb9e3152548c5fe3ac`（`master` 上 `python -B -m unittest scripts/tests/test_fixed_groups.py -k linux_language` 5/5 PASS，并已回读落地 SD-01～SD-03）。
- **路线更新**：`docs/design/testing/ace-feature-organized-autodown-corpus.md` §7 已登记 PLAN-1263 实测与归档链接。
- **路径对账与合入即删**：Windows `D:/autostack/plan-artifacts/plan-1263/`（15,563 文件 / 2,668,783,601 字节）与 Aunix `/home/visus/plan-artifacts/plan-1263`（574 文件 / 1,717,123,794 字节）均已实测计量并删除；全盘零散落 `*1263*` 目录，共享 `D:/autostack/plan-artifacts/plan-1061-replay-20261201/elf-linker` 保持不动；`D:/autostack/plan-artifacts/.retention/policy.json` 已刷新为 `deleted-at-merge`。
- **归档路径**：`docs/plans/archive/1263-ace-linux-language-ownership.md`；随后对 `.wt/lang-1263/{auto-lang,auto-down,auto-ui}` 执行 `wt-guard.ps1` 全部 `clean` 并移除工作树与 `plan-1263-dev`。

## 10. 待澄清事项

T-01 负责当前语料增量、既有跳过和缺失后端的适用性核对。T-02 负责本批代表行的真实路径、工具及 fixture 取证。如发现需要变更已有语言语义或平台支持合同，由相应 owner 确认前置条件后继续。
