---
plan_id: PLAN-1260
status: archived
feature_name: ACE Linux 类型、变体与运算符方法验收与修复
author: [Codex]
created_at: 2026-12-07
updated_at: 2026-12-07
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1258]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r]
---

# PLAN-1260 · ACE Linux 类型、变体与运算符方法验收与修复

## 0. 变更摘要

2026-12-07 r1。将本批语言内容纳入 Linux 原生验收。沿用 1181、1251 已交付的 Windows 原生交叉构建、SCP、Aunix 实跑和独立预期判定。用户授权建立剩余各批计划，实施按仓库流程启动。

## 1. 目标

验收 类型、变体与运算符方法 的现行 AutoDown 原源及适用后端。按真实失败阶段修复差异，对照 Windows 原入口与 Aunix 原生行为。为本批具名跳过、缺检查和旧 VM 专项交付逐项结论。

## 2. 架构方案

`language.suite.ad` → `auto-case migration-inventory --schema-version 2` → Windows 准备并认证交付包 → SCP → Aunix 运行 → 按原独立预期判断。AV 以 Linux worker 执行，直接 AC 生成原生 ELF，A2R 发出 Rust 后交叉编译。Windows 保持原三个后端的验收入口。每格记录 Case ID、Check ID、后端、平台、源和预期摘要、构建/运行阶段与回执。

本批重点入口为 `experimental/ace/crates/native/src/linux_lang.rs` 的普通语言 lower/ELF 路由与 `ace-semantics` 的方法选择。

## 3. 技术栈和执行位置

Windows x64 专属检出 `D:/autostack/.wt/lang-1260/auto-lang` 与分支 `plan-1260-dev`。复用现有 Rust musl、Zig、Linux ELF 链接器和 Python 工具。Aunix `visus@192.168.29.131` 只接收验证包和有据的目标依赖。暂存目录为 `D:/autostack/plan-artifacts/plan-1260/` 和 `/home/visus/plan-artifacts/plan-1260/`，按修订、工具档、分包分目录留痕。

## 4. 需求分析与背景调查

依赖 PLAN-1258。入口、分批与交付去向见 [普通语言路线](../design/testing/ace-feature-organized-autodown-corpus.md#7-linux-普通语言后续批次)、[1181 回执](archive/1181-ace-linux-language-basics-controls.md#8-执行步骤)、[1251 回执](archive/1251-ace-linux-language-numbers-text-data.md#8-执行步骤) 和 [Linux 验收规范](../specs/auto-test-case/ace-linux-suite.md)。

2026-12-07 以现有 `auto-case.exe` 对主检出 `4cfb936063` 的语料做只读 v2 投影，suite SHA-256 为 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`。本批 43 个 Case，129 项启用、0 项具名跳过，另有 0 个只有旧 VM 检查的 Case。启用检查分布为 AV 43、直接 AC 43、A2R 43。冻结现行作者清单、具体检查身份及预期。任何模块中缺少某个后端检查的 Case 须按原生产者合同判定适用性。 工作阶段以当前工具和冻结语料重取，差额须逐行解释。

本批 canonical 作者文件

- `crates/auto-lang/test/cases/language/08_types/variants.case.ad`
- `crates/auto-lang/test/cases/language/08_types/operator-methods.case.ad`

## 5. 详细设计

| 验收包或阶段 | 选择边界 | Case | 启用 / 跳过 | 传输估算 |
| --- | --- | ---: | ---: | --- |
| 类型、变体和 payload | `08_types/variants.case.ad` | 32 | 96 / 0 | 参考 638 MiB |
| 运算符方法 | `08_types/operator-methods.case.ad` | 11 | 33 / 0 | 参考 486 MiB |

估算以 1251 的约 406 MiB 基础包、每个 A2R ELF 约 6 MiB、每个实际 AC ELF 平均约 1.28 MiB 为参考。密集、需外部运行时或高风险的批次以单包实测修正。独立分包复用 Windows 已构建工具，源和 oracle 身份在各包保持一致。

保留与 `09_patterns` 的回归联系。Python 对象运算符协议及第三方库由 Python 数值批处理。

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
| V-01 | `av.parity.1083.named-enum-payload` | 核对命名字段顺序和构造/读取的真实结果 |
| V-02 | `av.parity.1083.option-none-match` | 区分 None 构造与带 payload 分支 |
| V-03 | `ops.methods.1136.two-definitions-of-one-slot` | 双定义在原阶段拒绝，同时验证合法运算符方法的分派 |

以上为代表种子，实施尚未运行。除原后端判据外，改动涉及共享验收链时验证包哈希失配在执行前拒绝和独立预期变异使真实选中行失败。涉及包或 Linux runner 时保留 1061/1179 的 `--stage hello` 与 `--stage repl` 实跑。

```text
# 对已有三端检查或实施补齐的适用 Case 使用普通语言包
python -B scripts/prepare_ace_linux.py --out <bundle> --zig <zig> --elf-linker <linker> --language-cases <case-ids>
scp -r <bundle> visus@192.168.29.131:<remote-parent>/
python3 <bundle>/ace_linux_suite.py --bundle <bundle> --revision <rev> --manifest-sha256 <sha256> --out <receipt> --stage language
```

子包由本批冻结的 Case ID 生成，便于按失败阶段复跑。 Windows 取原 `case-av-language-parity`、`case-ac-language-parity`、`case-a2r-language-parity` 的适用行和本批专题组。按改动检查 `ace-semantics`、`case-ace-m1-typed-native-891`。若更改验收链，追加 `infra-fixed` 及相关消费者。Windows 固定组保持其平台隔离。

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
  - `[✅]` 专树 `D:/autostack/.wt/lang-1260/{auto-lang,auto-down,auto-ui}`（`plan-1260-dev` 基面 `master@918cd3b173`）；`language.suite.ad` SHA-256 `4C051302434046D5AE08527CF8D90D4FD0F48AE2BA3512206EC9E348F5447FE1`（2,697 检查）；`08_types/{variants,operator-methods}.case.ad` 投影为 **43 Case / 129 启用 / 0 跳过**（`av` 43、`ac-direct` 43、`a2r` 43；`variants` 32 Case + `operator-methods` 11 Case）。Windows 基线（`run-wp_7naq0`）：`case-ac-language-parity` 528/528 PASS（本批 43/43）、`case-a2r-language-parity` 544/544 PASS（本批 43/43）、`case-ace-m1-typed-native-891` 12/12 PASS、`case-av-language-parity` 623 PASS / 0 FAIL / 2 既有范围外 torch 冷导入 ERROR（本批 43/43 全部 PASS）。
- [x] T-02 跑代表正反例。owner_stage `work`，依赖 T-01。用第 6 节命令和实际声明的路径验证 Aunix 格式、可达行为和独立预期。AC-02。
  - `[✅]` 种子包 `t02/bundle-seed`（V-01～V-03 3 Case / 9 启用检查；421.7 MiB，准备 200.90s，`tar | ssh` 39.51s，清单 `de7fba8692ae42f6d0ce5e3cc77f2eb0740ab6ea08658566696c7474b63866db`）Aunix 实跑（0.44s，`work_leftovers: []`）：**9/9 PASS**（含 `option-none-match` 负退出码 `-1` / `posix_exit=255` 经 `MN-LANG-EXIT` 认证帧通过）。两项负控通过：篡改 `.mn-link.txt` 哈希 `exit 2` 执行前拒绝；篡改 `named-enum-payload/ac-direct` 预期（`42→99`）并重封清单 `exit 1`（8 PASS / 1 FAIL）。
- [x] T-03 分包全跑及修复。owner_stage `work`，依赖 T-02。每个分包先跑源端与目标端对照，再逐包修复和回放。分包结果按 Case/Check 去重后合并。 跟踪当前适用的跳过、缺检查与旧义务。AC-03。
  - `[✅]` 分两包 Aunix 实跑（`0` 残留 `work_leftovers: []`）：
    - `t03/bundle-variants`（32 Case / 96 检查；638.2 MiB，准备 77.30s，`tar | ssh` 56.72s，运行 2.56s，清单 `68f34b3770cb530b0b0146744c19949610bacd8d88b5e56a9fe0eebd751b1317`）：**96/96 PASS**（AC 臂 `collections: 25`、`generic: 7`；`option-none-match` `-1`/`255` 与 `result-family` `-2`/`254` 经 `MN-LANG-EXIT` 全部通过）。
    - `t03/bundle-ops`（11 Case / 33 检查；431.3 MiB，准备 64.20s，`tar | ssh` 41.79s，运行 0.97s，清单 `f956df764a4b858ce20a652f3bfc9a5ad48799274969e068674341815b71f55c`）：**33/33 PASS**（AC 臂 `generic: 4`、预期诊断拒绝 `7`）。
    - 两包去重并集 = 精确 **129/129 PASS / 0 FAIL / 0 SKIP**（与 `t01/ledger.json` 逐行 1:1 一致）。零代码修复需求。
- [x] T-04 双平台冻结复验。owner_stage `work`，依赖 T-03。复跑各包、跨批承接用例和受影响消费方，产出按检查身份合并的对账。AC-04。
  - `[✅]` 因 T-03 零代码变更，冻结基面即 `918cd3b173`：Aunix `t03-variants` 与 `t03-ops` 合并 **129/129 PASS**，`--stage hello`/`repl`/`tests` 全部 `exit 0`；Windows 同基面 `run-wp_7naq0` 4 个固定组全部通过本批检查（`case-av-language-parity` 本批 43/43 PASS，仅含 2 条范围外 torch 冷导入 ERROR）。
- [x] T-05 准备交付。owner_stage `work`，依赖 T-04。记录成本、边界、剩余项与下一批输入，更新规范增量草案。AC-05。
  - `[✅]` 规范增量 SD-01 已在 `plan-1260-dev` 提交；分包成本基线（638.2+431.3 MiB / `tar | ssh` 56.72+41.79s / Aunix 2.56+0.97s）交下一批 `PLAN-1261`（`10_dynamic`，42 Case / 122 启用 / 4 跳过）。交 T-06 独立复审。
- [x] T-06 独立复审。owner_stage `review`，依赖 T-05。复核源码、预期、实际执行、回执与文档。AC-06。
  - `[✅]` 复审 `918cd3b173..811545cccb`（1 文件，SD-01 `+16/-0` 于 `docs/specs/auto-test-case/feature-organized-corpus.md`）与 `git merge-tree`（`d7f597a6c0`，与 `master@bc6be6d323` 零冲突）：AC-01～AC-06 全部满足，Aunix 分包并集 129/129（含负退出码 `-1`/`-2` 经 `MN-LANG-EXIT` 通过）与 Windows 4 组同提交对账一致。结论：`outcome: pass`。
- [x] T-07 合入与归档。owner_stage `merge`，依赖 T-06 pass。按冻结写面执行固定组和落地主线复读，更新路线和归档。AC-07。
  - `[✅]` `master` 合入 `plan-1260-dev`（`--no-ff` 提交 `d0a6e78c8854319987ac603176b6ce227a9e4bb1`），回读主线已落地 SD-01；已更新 `ace-feature-organized-autodown-corpus.md` 第 7 节；路径对账确认无散落 `plan1260*` 目录、`plan-1061-replay-20261201/elf-linker` 未触动，已删除 Windows `D:/autostack/plan-artifacts/plan-1260/`（11,563 文件 / 1,934,594,461 B，0 链接）与 Aunix `/home/visus/plan-artifacts/plan-1260/`（419 文件 / 1,563,871,362 B，0 链接）。

若环境提供任务跟踪器，以 T-01 至 T-07 原编号登记。

## 9. 复审记录

2026-12-07 · stage `new` · PLAN-1260 r1 · outcome `pass` · next `work`。已核对作者范围和分包，工作入口等待列明的依赖与仓库开工流程。
2026-12-07 · stage `review` · PLAN-1260 r1 · outcome `pass` · next `merge`。已独立核对 `811545cccb` SD-01、`merge-tree` 零冲突、Aunix 129/129 + `hello`/`repl`/`tests` 及 Windows 4 组对账。
2026-12-07 · stage `merge` · PLAN-1260 r1 · outcome `pass` · next `archived`。`d0a6e78c88` 合入 `master`，路线已更新、双端暂存已清空并完成 worktree 守卫清理。

## 10. 待澄清事项

T-01 负责当前语料增量、既有跳过和缺失后端的适用性核对。T-02 负责本批代表行的真实路径、工具及 fixture 取证。如发现需要变更已有语言语义或平台支持合同，由相应 owner 确认前置条件后继续。
