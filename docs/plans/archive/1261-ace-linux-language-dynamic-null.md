---
plan_id: PLAN-1261
status: archived
feature_name: ACE Linux 动态对象、别名与空值验收与修复
author: [Codex]
created_at: 2026-12-07
updated_at: 2026-12-07
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1259, PLAN-1260]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md, docs/specs/auto-ac/linux-native-platform.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r]
---

# PLAN-1261 · ACE Linux 动态对象、别名与空值验收与修复

## 0. 变更摘要

2026-12-07 r1。将本批语言内容纳入 Linux 原生验收。沿用 1181、1251 已交付的 Windows 原生交叉构建、SCP、Aunix 实跑和独立预期判定。用户授权建立剩余各批计划，实施按仓库流程启动。

## 1. 目标

验收 动态对象、别名与空值 的现行 AutoDown 原源及适用后端。按真实失败阶段修复差异，对照 Windows 原入口与 Aunix 原生行为。为本批具名跳过、缺检查和旧 VM 专项交付逐项结论。

## 2. 架构方案

`language.suite.ad` → `auto-case migration-inventory --schema-version 2` → Windows 准备并认证交付包 → SCP → Aunix 运行 → 按原独立预期判断。AV 以 Linux worker 执行，直接 AC 生成原生 ELF，A2R 发出 Rust 后交叉编译。Windows 保持原三个后端的验收入口。每格记录 Case ID、Check ID、后端、平台、源和预期摘要、构建/运行阶段与回执。

本批重点入口为 `experimental/ace/crates/native/src/linux_lang.rs::build_collections_elf` 的 `DynAuto` 路由及 Windows `case-ace-m2-dynamic-964`。

## 3. 技术栈和执行位置

Windows x64 专属检出 `D:/autostack/.wt/lang-1261/auto-lang` 与分支 `plan-1261-dev`。复用现有 Rust musl、Zig、Linux ELF 链接器和 Python 工具。Aunix `visus@192.168.29.131` 只接收验证包和有据的目标依赖。暂存目录为 `D:/autostack/plan-artifacts/plan-1261/` 和 `/home/visus/plan-artifacts/plan-1261/`，按修订、工具档、分包分目录留痕。

## 4. 需求分析与背景调查

依赖 PLAN-1259、PLAN-1260。入口、分批与交付去向见 [普通语言路线](../design/testing/ace-feature-organized-autodown-corpus.md#7-linux-普通语言后续批次)、[1181 回执](archive/1181-ace-linux-language-basics-controls.md#8-执行步骤)、[1251 回执](archive/1251-ace-linux-language-numbers-text-data.md#8-执行步骤) 和 [Linux 验收规范](../specs/auto-test-case/ace-linux-suite.md)。

2026-12-07 以现有 `auto-case.exe` 对主检出 `4cfb936063` 的语料做只读 v2 投影，suite SHA-256 为 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`。本批 42 个 Case，122 项启用、4 项具名跳过，另有 0 个只有旧 VM 检查的 Case。启用检查分布为 AV 42、直接 AC 38、A2R 42。冻结现行作者清单、具体检查身份及预期。任何模块中缺少某个后端检查的 Case 须按原生产者合同判定适用性。 工作阶段以当前工具和冻结语料重取，差额须逐行解释。

本批 canonical 作者文件

- `crates/auto-lang/test/cases/language/10_dynamic/objects-null.case.ad`

## 5. 详细设计

| 验收包或阶段 | 选择边界 | Case | 启用 / 跳过 | 传输估算 |
| --- | --- | ---: | ---: | --- |
| 动态对象与 null | `10_dynamic/objects-null.case.ad` | 42 | 122 / 4 | 参考 706 MiB |

估算以 1251 的约 406 MiB 基础包、每个 A2R ELF 约 6 MiB、每个实际 AC ELF 平均约 1.28 MiB 为参考。密集、需外部运行时或高风险的批次以单包实测修正。独立分包复用 Windows 已构建工具，源和 oracle 身份在各包保持一致。

追踪四项直接 AC 跳过的原语言能力，逐条说明对象、键或动态 profile 所属的生产者。集成 `mir.profile-type` 形状还需在组合批原样复验。

失败先重放 Windows 同源原预期，再沿 Aunix 的实际执行或预期诊断入口定位。保留非零退出、信号、原始双流、诊断 stage/code 和原检查要求的生命周期观测。已有跳过保留 issue、reason、owner。确认适用的缺检查应从独立语言契约添加并重冻结。确认适用的跳过只能在原预期和双平台验证成立后转为通过。平台或后端边界须有现行合同与原 owner 的结论。环境阻塞、支持义务未完成及结果未执行时，保持本批相应验收项打开。

保留独立分包出口、交叉构建/SCP/运行分项耗时、各包大小和每格终态，供后续计划直接复用。

### 规范增量

| ID | 目标 | 计划交付记录 |
| --- | --- | --- |
| SD-01 | `docs/specs/auto-test-case/feature-organized-corpus.md` | 把本批实际双平台覆盖、执行边界及剩余义务写入当前规范，引用本计划，不提前登记通过。对应 AC-01、AC-04、AC-07 |
| SD-02 | `docs/specs/auto-ac/linux-native-platform.md` | 记录 `build_direct_ac_linux_with_path` / `ace-linux-ac-lang` / `prepare_ace_linux.py` 透传单文件 `virtual_path`（支持 `.as` 脚本方言）。对应 AC-03、AC-06 |

若实施改变已有 Linux 路由、包规范或兼容行为，复审前为实际行为追加 Spec delta，关联具体代码路径与验收条款。合入时同步普通语言路线中本批的交付状态及链接。

## 6. 测试设计

| ID | Case ID | 原预期与区分点 |
| --- | --- | --- |
| V-01 | `av.parity.1084.nested-object-alias` | 通过别名更新后核对原对象是否可见 |
| V-02 | `av.parity.1084.boxed-nil-arithmetic-script-catch` | 按原脚本 profile 区分 null 的捕获异常与普通数值路径 |
| V-03 | `av.parity.1084.duplicate-int-key` | 用重复键和成功邻例区分拒绝阶段与一般运行失败 |

以上为代表种子，实施尚未运行。除原后端判据外，改动涉及共享验收链时验证包哈希失配在执行前拒绝和独立预期变异使真实选中行失败。涉及包或 Linux runner 时保留 1061/1179 的 `--stage hello` 与 `--stage repl` 实跑。

```text
# 对已有三端检查或实施补齐的适用 Case 使用普通语言包
python -B scripts/prepare_ace_linux.py --out <bundle> --zig <zig> --elf-linker <linker> --language-cases <case-ids>
scp -r <bundle> visus@192.168.29.131:<remote-parent>/
python3 <bundle>/ace_linux_suite.py --bundle <bundle> --revision <rev> --manifest-sha256 <sha256> --out <receipt> --stage language
```

子包由本批冻结的 Case ID 生成，便于按失败阶段复跑。 Windows 取原 `case-av-language-parity`、`case-ac-language-parity`、`case-a2r-language-parity` 的适用行和本批专题组。按改动检查 `case-ace-m2-dynamic-964`、`ace-native`。若更改验收链，追加 `infra-fixed` 及相关消费者。Windows 固定组保持其平台隔离。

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
  - `[✅]` 专树 `D:/autostack/.wt/lang-1261/{auto-lang,auto-down,auto-ui}`（`plan-1261-dev` 基面 `master@83c5c2b05b`）；`language.suite.ad` SHA-256 `4C051302434046D5AE08527CF8D90D4FD0F48AE2BA3512206EC9E348F5447FE1`（2,697 检查）；`10_dynamic/objects-null.case.ad` 投影为 **42 Case / 122 启用 / 4 跳过**（`av` 42、`ac-direct` 38 + 4 跳过、`a2r` 42）。4 项 `ac-direct` 跳过全部保留 `PLAN-1068` 既有合同（`mn.admit.runtime-value: invalid native collection value/layout`）：`legacy.15_nested_mutation.008_obj_array_element`（`D-1144-01`）、`legacy.15_nested_mutation.014_out_of_bounds_error`（`D-1144-C1`）、`av.parity.1084.list-object-nesting`（`D-1144-01`）、`av.parity.1084.list-object-cycle`（`D-1144-C1`）。Windows 基线（`run-v1v8xoo3`）：`case-ac-language-parity` 528/528 PASS（本批 38 PASS）、`case-a2r-language-parity` 544/544 PASS（本批 42/42）、`case-ace-m2-dynamic-964` 8/8 PASS、`case-av-language-parity` 624 PASS / 0 FAIL / 1 既有范围外 torch 冷导入 ERROR（本批 42/42 PASS）。
- [x] T-02 跑代表正反例。owner_stage `work`，依赖 T-01。用第 6 节命令和实际声明的路径验证 Aunix 格式、可达行为和独立预期。AC-02。
  - `[✅]` 种子包 `t02/bundle-seed`（V-01～V-03 3 Case / 9 启用检查；421.9 MiB，准备 219.17s，`tar | ssh` 36.88s，清单 `cf5af077f2954f87907667f740b349ebc03ccdd7209775810d70534f088553d7`）Aunix 实跑（0.43s）：**8 PASS / 1 FAIL**（`av.parity.1084.boxed-nil-arithmetic-script-catch/ac-direct` 预期 `42` 实得 `70` `mn.trap.dyn-type`），暴露单文件 `.as` 方言未透传问题。
- [x] T-03 分包全跑及修复。owner_stage `work`，依赖 T-02。先以代表行确认路径，再执行本批完整选择并修复实际失败。 跟踪当前适用的跳过、缺检查与旧义务。AC-03。
  - `[✅]` 全量首跑 `t03/bundle-full`（688.6 MiB，准备 75.26s，`tar | ssh` 63.53s，Aunix 3.17s）：**116 PASS / 6 FAIL / 4 SKIP**——全部 6 项失败均集中在 `.as`（`syntax: "auto-script"`）单文件直接 AC 用例（`nil-arithmetic-script`、`nil-error-script-catch`、`null-boxed-callee`、`null-iteration-catch`、`null-arithmetic-catch-stream`、`boxed-nil-arithmetic-script-catch`），根因为 `linux_lang::build_direct_ac_linux` 硬编码 `"mn.at"`。
  - `[✅]` 最小修复提交 `b34b14ca9a` `fix(ace-native): preserve module virtual_path (.as auto-script) in Linux direct AC builder (Plan 1261)`：新增 `build_direct_ac_linux_with_path` 并在 `ace-linux-ac-lang.rs` 与 `prepare_ace_linux.py` 透传单文件 `virtual_path`（`ace-native --lib` 39/39 PASS、`test_fixed_groups -k linux_language` 5/5 PASS）。
- [x] T-04 双平台冻结复验。owner_stage `work`，依赖 T-03。复跑各包、跨批承接用例和受影响消费方，产出按检查身份合并的对账。AC-04。
  - `[✅]` 冻结提交 `b34b14ca9a2b25030298c56391a1c0ebc3fdf84d` Aunix `t04/bundle-full`（696.8 MiB，准备 72.84s，`tar | ssh` 60.14s，清单 `f170bf353119bd25e10b521911455d20c5bde7de8f57d991d65619927c50570d`，3.25s，`work_leftovers: []`）：**122 PASS / 0 FAIL / 4 SKIP**（与 `t01/ledger.json` 逐行 1:1 一致；直接 AC 臂 `collections: 35` + 预期诊断 `3` + 跳过 `4`；3 项 `600` 退出码经 `MN-LANG-EXIT` 通过），`--stage hello`/`repl`/`tests` 全部 `exit 0`，负控 1（`.mn-link.txt` 篡改）`exit 2`、负控 2（`boxed-nil-arithmetic-script-catch/ac-direct` `42→99`）`exit 1`。
  - `[✅]` Windows 同冻结提交（`run-7tq7vpti`）：`case-ac-language-parity` **PASS**（528/528，本批 38 PASS）、`case-a2r-language-parity` **PASS**（544/544，本批 42/42）、`case-ace-m2-dynamic-964` **PASS**（8/8）、`infra-fixed` **PASS**、`case-av-language-parity` 本批 42/42 PASS（仅含 1 条范围外既有 torch 冷导入 ERROR）。
- [x] T-05 准备交付。owner_stage `work`，依赖 T-04。记录成本、边界、剩余项与下一批输入，更新规范增量草案。AC-05。
  - `[✅]` 规范增量 SD-01～SD-02 已在 `plan-1261-dev` 提交；单包成本（696.8 MiB / `tar | ssh` 60.14s / Aunix 3.25s）与 `.as` 单文件透传修复交下一批 `PLAN-1262`（`11_modules`，23 Case / 47 启用 / 13 跳过）。交 T-06 独立复审。
- [x] T-06 独立复审。owner_stage `review`，依赖 T-05。复核源码、预期、实际执行、回执与文档。AC-06。
  - `[✅]` 复审 `83c5c2b05b..7ba587116f`（`b34b14ca9a` 修复 3 文件 + `7ba587116f` SD-01/SD-02）与 `git merge-tree`（`667a726052`，零冲突）：AC-01～AC-06 全部满足，`build_direct_ac_linux_with_path` 最小、对称，4 项 `PLAN-1068` 跳过原合同保留，Aunix 122/0/4 + Windows 5 组同提交对账一致。结论：`outcome: pass`。
- [x] T-07 合入与归档。owner_stage `merge`，依赖 T-06 pass。按冻结写面执行固定组和落地主线复读，更新路线和归档。AC-07。
  - `[✅]` `master` 合入 `plan-1261-dev`（`--no-ff` 提交 `2f428add261872be3eea154afe6d7a0bcb140903`），合并后 `test_fixed_groups.py -k linux_language` 5/5 PASS（0.110s），回读主线已落地 SD-01/SD-02；已更新 `ace-feature-organized-autodown-corpus.md` 第 7 节；路径对账确认无散落 `plan1261*` 目录、`plan-1061-replay-20261201/elf-linker` 未触动，已删除 Windows `D:/autostack/plan-artifacts/plan-1261/`（12,205 文件 / 2,332,463,746 B，0 链接）与 Aunix `/home/visus/plan-artifacts/plan-1261/`（715 文件 / 1,895,589,672 B，0 链接）。

若环境提供任务跟踪器，以 T-01 至 T-07 原编号登记。

## 9. 复审记录

2026-12-07 · stage `new` · PLAN-1261 r1 · outcome `pass` · next `work`。已核对作者范围和分包，工作入口等待列明的依赖与仓库开工流程。
2026-12-07 · stage `review` · PLAN-1261 r1 · outcome `pass` · next `merge`。已独立核对 `b34b14ca9a`、`7ba587116f` SD-01/SD-02、`merge-tree` 零冲突、Aunix 122/0/4 + `hello`/`repl`/`tests` 及 Windows 5 组对账。
2026-12-07 · stage `merge` · PLAN-1261 r1 · outcome `pass` · next `archived`。`2f428add26` 合入 `master`，路线已更新、双端暂存已清空并完成 worktree 守卫清理。

## 10. 待澄清事项

T-01 负责当前语料增量、既有跳过和缺失后端的适用性核对。T-02 负责本批代表行的真实路径、工具及 fixture 取证。如发现需要变更已有语言语义或平台支持合同，由相应 owner 确认前置条件后继续。
