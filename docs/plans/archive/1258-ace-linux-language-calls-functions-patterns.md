---
plan_id: PLAN-1258
status: archived
feature_name: ACE Linux 调用、函数与模式匹配验收与修复
author: [Codex]
created_at: 2026-12-07
updated_at: 2026-12-07
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1251]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md, docs/specs/auto-test-case/ace-linux-suite.md, docs/specs/auto-ac/linux-native-platform.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r]
---

# PLAN-1258 · ACE Linux 调用、函数与模式匹配验收与修复

## 0. 变更摘要

2026-12-07 r1。将本批语言内容纳入 Linux 原生验收。沿用 1181、1251 已交付的 Windows 原生交叉构建、SCP、Aunix 实跑和独立预期判定。用户授权建立剩余各批计划，实施按仓库流程启动。

## 1. 目标

验收 调用、函数与模式匹配 的现行 AutoDown 原源及适用后端。按真实失败阶段修复差异，对照 Windows 原入口与 Aunix 原生行为。为本批具名跳过、缺检查和旧 VM 专项交付逐项结论。

## 2. 架构方案

`language.suite.ad` → `auto-case migration-inventory --schema-version 2` → Windows 准备并认证交付包 → SCP → Aunix 运行 → 按原独立预期判断。AV 以 Linux worker 执行，直接 AC 生成原生 ELF，A2R 发出 Rust 后交叉编译。Windows 保持原三个后端的验收入口。每格记录 Case ID、Check ID、后端、平台、源和预期摘要、构建/运行阶段与回执。

本批重点入口为 `experimental/ace/crates/native/src/linux_lang.rs` 的 `adapter_error` / `build_closures_elf`，与 Windows `crates/auto-lang-core/src/test_cases/ac_mn.rs` 的源诊断映射。

## 3. 技术栈和执行位置

Windows x64 专属检出 `D:/autostack/.wt/lang-1258/auto-lang` 与分支 `plan-1258-dev`。复用现有 Rust musl、Zig、Linux ELF 链接器和 Python 工具。Aunix `visus@192.168.29.131` 只接收验证包和有据的目标依赖。暂存目录为 `D:/autostack/plan-artifacts/plan-1258/` 和 `/home/visus/plan-artifacts/plan-1258/`，按修订、工具档、分包分目录留痕。

## 4. 需求分析与背景调查

依赖 PLAN-1251。入口、分批与交付去向见 [普通语言路线](../design/testing/ace-feature-organized-autodown-corpus.md#7-linux-普通语言后续批次)、[1181 回执](archive/1181-ace-linux-language-basics-controls.md#8-执行步骤)、[1251 回执](archive/1251-ace-linux-language-numbers-text-data.md#8-执行步骤) 和 [Linux 验收规范](../specs/auto-test-case/ace-linux-suite.md)。

2026-12-07 以现有 `auto-case.exe` 对主检出 `4cfb936063` 的语料做只读 v2 投影，suite SHA-256 为 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`。本批 51 个 Case，151 项启用、0 项具名跳过，另有 0 个只有旧 VM 检查的 Case。启用检查分布为 AV 50、直接 AC 51、A2R 50。本批统计以当前投影为准。1251 的候选表曾列 152 项，现行清单为 151 项启用、零跳过。兼容回放与跨批旧跳过单列。 工作阶段以当前工具和冻结语料重取，差额须逐行解释。

本批 canonical 作者文件

- `crates/auto-lang/test/cases/language/05_calls/binding-pipeline.case.ad`
- `crates/auto-lang/test/cases/language/05_calls/named-arguments.case.ad`
- `crates/auto-lang/test/cases/language/06_functions/references-closures.case.ad`
- `crates/auto-lang/test/cases/language/06_functions/source-change.case.ad`
- `crates/auto-lang/test/cases/language/09_patterns/nested-match.case.ad`

## 5. 详细设计

| 验收包或阶段 | 选择边界 | Case | 启用 / 跳过 | 传输估算 |
| --- | --- | ---: | ---: | --- |
| 调用绑定与模式 | `05_calls/binding-pipeline.case.ad`、`05_calls/named-arguments.case.ad`、`09_patterns/nested-match.case.ad` | 38 | 112 / 0 | 参考 676 MiB |
| 函数值与闭包 | `06_functions/references-closures.case.ad`、`06_functions/source-change.case.ad` | 13 | 39 / 0 | 参考 500 MiB |

估算以 1251 的约 406 MiB 基础包、每个 A2R ELF 约 6 MiB、每个实际 AC ELF 平均约 1.28 MiB 为参考。密集、需外部运行时或高风险的批次以单包实测修正。独立分包复用 Windows 已构建工具，源和 oracle 身份在各包保持一致。

另回跑 `01_controls`、`02_basics` 的 87 项当前检查，关闭 `D-1251-01`。`lang.02_basics_200_entry_missing` 的直接 AC 必须返回可校验的 `typecheck / mn.unsupported.adapter` 信封。用成功邻例与无源诊断的构建失败对照，避免把任意工具错误当成诊断。另复核 `av.parity.1079.overflow-is-not-wrap`（`D-1144-C4`），分别验语义拒绝与运行期陷阱。调度器的 Linux 实现由调度器计划接手。

失败先重放 Windows 同源原预期，再沿 Aunix 的实际执行或预期诊断入口定位。保留非零退出、信号、原始双流、诊断 stage/code 和原检查要求的生命周期观测。已有跳过保留 issue、reason、owner。确认适用的缺检查应从独立语言契约添加并重冻结。确认适用的跳过只能在原预期和双平台验证成立后转为通过。平台或后端边界须有现行合同与原 owner 的结论。环境阻塞、支持义务未完成及结果未执行时，保持本批相应验收项打开。

保留独立分包出口、交叉构建/SCP/运行分项耗时、各包大小和每格终态，供后续计划直接复用。

### 规范增量

| ID | 目标 | 计划交付记录 |
| --- | --- | --- |
| SD-01 | `docs/specs/auto-test-case/feature-organized-corpus.md` | 把本批实际双平台覆盖、执行边界及剩余义务写入当前规范，引用本计划，不提前登记通过。对应 AC-01、AC-04、AC-07 |
| SD-02 | `docs/specs/auto-test-case/ace-linux-suite.md` | 记录 32 位宽退出码认证帧 `MN-LANG-EXIT <16-hex-nonce> <8-hex-u32>` 与低 8 位内核码交叉核对。对应 AC-03、AC-06 |
| SD-03 | `docs/specs/auto-ac/linux-native-platform.md` | 记录 `linux_lang::adapter_error` 的 `mn.source-diagnostic/1` 信封（关闭 `D-1251-01`）与 `mn_lang_exit_report` 垫片。对应 AC-03、AC-06 |

若实施改变已有 Linux 路由、包规范或兼容行为，复审前为实际行为追加 Spec delta，关联具体代码路径与验收条款。合入时同步普通语言路线中本批的交付状态及链接。

## 6. 测试设计

| ID | Case ID | 原预期与区分点 |
| --- | --- | --- |
| V-01 | `av.parity.1080.named-binding` | 按原绑定与求值顺序核对真实输出，和缺参数拒绝进行对照 |
| V-02 | `av.parity.1081.closure-hof-capture` | 捕获经高阶调用保值，记录直接 AC 实际 ELF 路由 |
| V-03 | `av.parity.1083.nested-result-option` | 核对嵌套 payload 命中和原分支返回 |
| V-04 | `av.parity.1096.source-mutation-sensitive` | 源变异触发预期变化，证明执行消费当前源 |

以上为代表种子，实施尚未运行。除原后端判据外，改动涉及共享验收链时验证包哈希失配在执行前拒绝和独立预期变异使真实选中行失败。涉及包或 Linux runner 时保留 1061/1179 的 `--stage hello` 与 `--stage repl` 实跑。

```text
# 对已有三端检查或实施补齐的适用 Case 使用普通语言包
python -B scripts/prepare_ace_linux.py --out <bundle> --zig <zig> --elf-linker <linker> --language-cases <case-ids>
scp -r <bundle> visus@192.168.29.131:<remote-parent>/
python3 <bundle>/ace_linux_suite.py --bundle <bundle> --revision <rev> --manifest-sha256 <sha256> --out <receipt> --stage language
```

另以 `--language-modules 01_controls 02_basics` 单独准备兼容包。旧溢出诊断按 Case ID 加入独立小包复验。 Windows 取原 `case-av-language-parity`、`case-ac-language-parity`、`case-a2r-language-parity` 的适用行和本批专题组。按改动检查 `ace-native`、`case-ace-m1-closures-fn-912`，按实际变更核定。若更改验收链，追加 `infra-fixed` 及相关消费者。Windows 固定组保持其平台隔离。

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
  - `[✅]` 专树 `D:/autostack/.wt/lang-1258/{auto-lang,auto-down,auto-ui}`（`plan-1258-dev` 基面 `master@8bf89424e6`）；`language.suite.ad` SHA-256 `4C051302434046D5AE08527CF8D90D4FD0F48AE2BA3512206EC9E348F5447FE1`（2,697 检查）；本批 **51 Case / 151 启用 / 0 跳过**（`av` 50、`ac-direct` 51、`a2r` 50），兼容批 `01_controls`+`02_basics` **39 Case / 87 启用 / 0 跳过**；Windows 基线（`run-u11xhcpw`）：本批 `av` 50/50 PASS、`ac-direct` 51/51 PASS、`a2r` 受主线既有 `a2x_runtime.rs:1636 E0119 (A2xCollElem for f64)` 影响 11 PASS / 39 FAIL（`compat` 24/24 AV、39/39 AC、3 PASS / 21 FAIL A2R）。
- [x] T-02 跑代表正反例。owner_stage `work`，依赖 T-01。用第 6 节命令和实际声明的路径验证 Aunix 格式、可达行为和独立预期。AC-02。
  - `[✅]` 种子包 `bundle-seed`（V-01～V-04 4 Case / 12 检查；403.9 MiB，准备 206.21s，SCP 10.24s，Aunix 0.51s）：`av` 4/4 PASS、`ac-direct` 4/4 PASS（含 `closure-hof-capture` 走 `closures` 臂）、`a2r` 因主线 `coll.rs:1856` 重复 `impl A2xCollElem` 报错 0/4。两项负控通过：篡改 `.mn-link.txt` 哈希 `exit 2` 未执行；重封清单篡改单行预期 `exit 99` 恰 `av.parity.1080.named-binding/ac-direct` FAIL、`exit 1`。
- [x] T-03 分包全跑及修复。owner_stage `work`，依赖 T-02。每个分包先跑源端与目标端对照，再逐包修复和回放。分包结果按 Case/Check 去重后合并。 跟踪当前适用的跳过、缺检查与旧义务。AC-03。
  - `[✅]` 根因修复 3 项并各自提交于 `plan-1258-dev`：
    1. `5bd0a710ce` `fix(a2x-rust): remove duplicate A2xCollElem primitive impls from coll.rs (Plan 1258)` — 移除已归档 PLAN-1278 合入的重复 `impl A2xCollElem`（`coll.rs:1856-1895`），解除双端全量 A2R 编译阻塞（`ace-a2x-rust` 6/6 PASS）。
    2. `86f8bc441f` `fix(ace-native): emit verifiable source-diagnostic envelope for Linux AC adapter errors (Plan 1258, closes D-1251-01)` — `linux_lang::adapter_error` 发射 `mn.source-diagnostic/1`（`typecheck / mn.unsupported.adapter`），非源码/缺失库仍保持 `Error`（`linux_lang` 3/3 PASS）。
    3. `64de99ac81` `feat(ace-native): emit authenticated 32-bit MN-LANG-EXIT frame for Linux wide exit codes (Plan 1258)` — 修复 `av.parity.1080.pipe-neighbor-binop/ac-direct` 在 POSIX 8 位截断下 `603 → 91` 的观测失真，三臂均支持 `mn_lang_exit_report` 认证帧（`linux_lang` 4/4 PASS、`test_fixed_groups -k linux_language` 5/5 PASS）。
  - `[✅]` `av.parity.1079.overflow-is-not-wrap`（`D-1144-C4`）：`t03/bundle-c4` 实测 `av` PASS、`a2r` PASS、`ac-direct` 维持 `#ignore`（`SKIP` 2/0/1，owner `PLAN-1068`）。
- [x] T-04 双平台冻结复验。owner_stage `work`，依赖 T-03。复跑各包、跨批承接用例和受影响消费方，产出按检查身份合并的对账。AC-04。
  - `[✅]` 冻结提交 `64de99ac816225a6e0ee4a8ad26a07301f4d48f8` Aunix 实跑（`tar | ssh` 传输，`0` 残留 `work_leftovers=[]`）：
    - `t04/bundle-a`（`05_calls`+`09_patterns`，579.4 MiB，准备 51.12s，传输 88.19s，运行 2.86s，清单 `9cafd7d6...`）：**112 PASS / 0 FAIL / 0 SKIP**（含 `pipe-neighbor-binop/ac-direct` `exit: 603, posix_exit: 91`）。
    - `t04/bundle-b`（`06_functions`，483.6 MiB，准备 71.50s，传输 47.52s，运行 1.14s，清单 `d9b1b5b6...`）：**39 PASS / 0 FAIL / 0 SKIP**。
    - `t04/bundle-compat`（`01_controls`+`02_basics`，539.1 MiB，准备 75.89s，传输 45.02s，运行 1.89s，清单 `10085e72...`）：**87 PASS / 0 FAIL / 0 SKIP**（`lang.02_basics_200_entry_missing` PASS，关闭 `D-1251-01`）。
    - A+B 去重并集 = 精确 **151/151 PASS**（与 `t01/ledger.json` 逐行一致）。
    - `t04/bundle-a` `--stage hello`/`repl`/`tests` 全部 `exit 0`；负控 1（`.mn-link.txt` 哈希篡改）`exit 2`、负控 2（单行预期 `603→604` 篡改）`exit 1`。
  - `[✅]` Windows 冻结组（`64de99ac81`，`run-n3ltiob6`）：
    - `case-ac-language-parity` **PASS**（528/528；本批 51/51、compat 39/39）。
    - `case-a2r-language-parity` **PASS**（544/544；本批 50/50、compat 24/24）。
    - `case-av-language-parity` 623 PASS / 2 ERROR / 0 FAIL（本批 50/50、compat 24/24 全部 PASS；2 条 ERROR 为范围外既有的 torch 冷导入环境项）。
    - `case-ace-m1-closures-fn-912` **PASS**；`infra-fixed` **PASS**；`ace-native --lib` **38/38 PASS**（5.10s；注：`ace-native` 完整固定组因主线 `collections-runtime/src/lib.rs:4529` 的 `--features inprocess` 缺少 `ExitProcess` 导入而未制备 `inprocess` 工具）。
- [x] T-05 准备交付。owner_stage `work`，依赖 T-04。记录成本、边界、剩余项与下一批输入，更新规范增量草案。AC-05。
  - `[✅]` 规范增量 SD-01～SD-03 已在 `plan-1258-dev` 提交；下一批 `PLAN-1259`（`07_collections`）可复用 `MN-LANG-EXIT`、`D-1251-01` 已闭边界及分包成本基线（~500–600 MiB/包，`tar | ssh` 45–88s，Aunix 1–3s）。交 T-06 独立复审。
- [x] T-06 独立复审。owner_stage `review`，依赖 T-05。复核源码、预期、实际执行、回执与文档。AC-06。
  - `[✅]` 复审 `8bf89424e6..6f1ab6a7b1`（11 文件，+511 / -54）与 `git merge-tree`（`8c9efe735a`，与 `master@b4ed61582a` 零冲突）：AC-01～AC-06 全部满足，零临时调试打印或弱化预期；`5bd0a710ce` 移除 `coll.rs` 重复 impl、`86f8bc441f` 为 `adapter_error` 发射源码绑定的 `mn.source-diagnostic/1`、`64de99ac81` 实现非伪造 `MN-LANG-EXIT` 32 位认证帧（Rust 7 项 + Python 5 项单测）、`6f1ab6a7b1` 沉积 SD-01～SD-03。结论：`outcome: pass`。
- [x] T-07 合入与归档。owner_stage `merge`，依赖 T-06 pass。按冻结写面执行固定组和落地主线复读，更新路线和归档。AC-07。
  - `[✅]` `master` 合入 `plan-1258-dev`（`--no-ff` 提交 `ac0afcb9edf2d3d203ce23e9f3883d3381c85d3a`），合并后 `python -B -m unittest scripts/tests/test_fixed_groups.py -k linux_language` 5/5 PASS（0.100s），回读主线已落地 SD-01～SD-03；关闭 `KNOWN-DEBT-AND-RISKS.md` 中 `D-1251-01` 并更新 `ace-feature-organized-autodown-corpus.md` 第 7 节；路径对账确认无散落 `plan1258*` 目录、`plan-1061-replay-20261201/elf-linker` 未触动，已删除 Windows `D:/autostack/plan-artifacts/plan-1258/`（31,565 文件 / 5,096,808,150 B，0 链接）与 Aunix `/home/visus/plan-artifacts/plan-1258/`。

若环境提供任务跟踪器，以 T-01 至 T-07 原编号登记。

## 9. 复审记录

2026-12-07 · stage `new` · PLAN-1258 r1 · outcome `pass` · next `work`。已核对作者范围和分包，工作入口等待列明的依赖与仓库开工流程。
2026-12-07 · stage `review` · PLAN-1258 r1 · outcome `pass` · next `merge`。已独立核对 `8bf89424e6..6f1ab6a7b1` 全量 diff、`merge-tree` 零冲突、Aunix 151/151 + 兼容 87/87 实跑及 SD-01～SD-03。
2026-12-07 · stage `merge` · PLAN-1258 r1 · outcome `pass` · next `archived`。`ac0afcb9ed` 合入 `master`，`D-1251-01` 已关闭、路线已更新、双端暂存已清空并完成 worktree 守卫清理。

## 10. 待澄清事项

T-01 负责当前语料增量、既有跳过和缺失后端的适用性核对。T-02 负责本批代表行的真实路径、工具及 fixture 取证。如发现需要变更已有语言语义或平台支持合同，由相应 owner 确认前置条件后继续。
