---
plan_id: PLAN-1269
status: archived
feature_name: ACE Linux 旧标准库语言兼容验收与修复
author: [Codex]
created_at: 2026-12-07
updated_at: 2026-12-08
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1268, PLAN-1063]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r]
---

# PLAN-1269 · ACE Linux 旧标准库语言兼容验收与修复

## 0. 变更摘要

2026-12-07 r1。将本批语言内容纳入 Linux 原生验收。沿用 1181、1251 已交付的 Windows 原生交叉构建、SCP、Aunix 实跑和独立预期判定。用户授权建立剩余各批计划，实施按仓库流程启动。

## 1. 目标

验收 旧标准库语言兼容 的现行 AutoDown 原源及适用后端。按真实失败阶段修复差异，对照 Windows 原入口与 Aunix 原生行为。为本批具名跳过、缺检查和旧 VM 专项交付逐项结论。

## 2. 架构方案

`language.suite.ad` → `auto-case migration-inventory --schema-version 2` → Windows 准备并认证交付包 → SCP → Aunix 运行 → 按原独立预期判断。AV 以 Linux worker 执行，直接 AC 生成原生 ELF，A2R 发出 Rust 后交叉编译。Windows 保持原三个后端的验收入口。每格记录 Case ID、Check ID、后端、平台、源和预期摘要、构建/运行阶段与回执。

本批重点入口为 `scripts/prepare_ace_linux.py::_prepare_stdlib` 与 `scripts/ace_linux_suite.py --stage stdlib`，选取 PLAN-1063 已交 provider，沿原 VM wrapper 找到可执行入口。

## 3. 技术栈和执行位置

Windows x64 专属检出 `D:/autostack/.wt/lang-1269/auto-lang` 与分支 `plan-1269-dev`。复用现有 Rust musl、Zig、Linux ELF 链接器和 Python 工具。Aunix `visus@192.168.29.131` 只接收验证包和有据的目标依赖。暂存目录为 `D:/autostack/plan-artifacts/plan-1269/` 和 `/home/visus/plan-artifacts/plan-1269/`，按修订、工具档、分包分目录留痕。

## 4. 需求分析与背景调查

依赖 PLAN-1268、PLAN-1063。入口、分批与交付去向见 [普通语言路线](../design/testing/ace-feature-organized-autodown-corpus.md#7-linux-普通语言后续批次)、[1181 回执](archive/1181-ace-linux-language-basics-controls.md#8-执行步骤)、[1251 回执](archive/1251-ace-linux-language-numbers-text-data.md#8-执行步骤) 和 [Linux 验收规范](../specs/auto-test-case/ace-linux-suite.md)。

2026-12-07 以现有 `auto-case.exe` 对主检出 `4cfb936063` 的语料做只读 v2 投影，suite SHA-256 为 `4c051302434046d5ae08527cf8d90d4fd0f48ae2ba3512206ec9e348f5447fe1`。本批 54 个 Case，0 项启用、0 项具名跳过，另有 54 个只有旧 VM 检查的 Case。启用检查分布为 AV 0、直接 AC 0、A2R 0。54 个 Case 当前只有 VM 专项。冻结旧 wrapper 的 adapter、action、expected、skip 与支持状态，再选实际平台验证入口。CSV 专项按普通语言套件执行并单列。 工作阶段以当前工具和冻结语料重取，差额须逐行解释。

本批 canonical 作者文件

- `crates/auto-lang/test/cases/language/23_stdlib/legacy-native-library.case.ad`

## 5. 详细设计

| 验收包或阶段 | 选择边界 | Case | 启用 / 跳过 | 传输估算 |
| --- | --- | ---: | ---: | --- |
| 旧标准库兼容上半 | 从 `legacy.18_ffi.001_file_exists` 到 `legacy.18_ffi.031_str_starts_ends`，含首尾 | 27 | 0 / 0 | 先按实际兼容输入、目标库和 fixture 测量 |
| 旧标准库兼容下半 | 从 `legacy.18_ffi.032_char_is_alpha` 到 `legacy.18_ffi.058_read_text_range`，含首尾 | 27 | 0 / 0 | 先按实际兼容输入、目标库和 fixture 测量 |

估算以 1251 的约 406 MiB 基础包、每个 A2R ELF 约 6 MiB、每个实际 AC ELF 平均约 1.28 MiB 为参考。密集、需外部运行时或高风险的批次以单包实测修正。独立分包复用 Windows 已构建工具，源和 oracle 身份在各包保持一致。

54 条旧 VM 专项逐一核对文件、数据和其他已承诺平台 API，先对账 1063 真实覆盖后补差额；保持旧结果、stdout 或 smoke 各自义务。需要的 fixture 小包、隔离路径和可重放输入在工作阶段冻结。另接收 1251 的 `av.parity.1124.csv-rfc4180`（`D-1144-01`），同时核对语料 AC oracle；纯 1063 收据不代替该行。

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
| V-01 | `legacy.18_ffi.001_file_exists` | 独立临时目录中分别验证文件存在和不存在 |
| V-02 | `legacy.18_ffi.006_string_len` | 从原源码核对长度与类型结果 |
| V-03 | `legacy.18_ffi.058_read_text_range` | 本地可复现 fixture 核对读取范围、失败与清理 |

以上为代表种子，实施尚未运行。除原后端判据外，改动涉及共享验收链时验证包哈希失配在执行前拒绝和独立预期变异使真实选中行失败。涉及包或 Linux runner 时保留 1061/1179 的 `--stage hello` 与 `--stage repl` 实跑。

```text
# 对已有三端检查或实施补齐的适用 Case 使用普通语言包
python -B scripts/prepare_ace_linux.py --out <bundle> --zig <zig> --elf-linker <linker> --language-cases <case-ids>
scp -r <bundle> visus@192.168.29.131:<remote-parent>/
python3 <bundle>/ace_linux_suite.py --bundle <bundle> --revision <rev> --manifest-sha256 <sha256> --out <receipt> --stage language
```

旧标准库专项先运行 `python -B scripts/prepare_ace_linux.py --out <bundle> --zig <zig> --elf-linker <linker> --stdlib-spec <spec.json>` 所覆盖的 PLAN-1063 路径，并用 `--stage stdlib` 复验证据。需沿旧 wrapper 验收的 Case 使用经 T-02 确认的目标入口并单列记录。CSV 行使用普通语言包。 Windows 取原 `case-av-language-parity`、`case-ac-language-parity`、`case-a2r-language-parity` 的适用行和本批专题组。按改动检查 `ace-stdlib`、`ace-abi`，以及项目现有 VM wrapper 所属固定组。若更改验收链，追加 `infra-fixed` 及相关消费者。Windows 固定组保持其平台隔离。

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
  - `[✅]` 依赖 `PLAN-1268`、`PLAN-1063` 均已归档；以 `121c7f7142` 对冻结语料 `language.suite.ad`（SHA-256 `4C051302434046D5AE08527CF8D90D4FD0F48AE2BA3512206EC9E348F5447FE1`）投影 `t01/ledger.json`：**54 仅旧 VM Case**（上半 27 `001_file_exists`..`031_str_starts_ends` + 下半 27 `032_char_is_alpha`..`058_read_text_range`，0 项三端检查、`AV-ONLY-1078-1096`）与跨批承接 `av.parity.1124.csv-rfc4180`（`av`/`a2py`/`a2r` 启用，`ac-direct` 跳过 `D-1144-01`）。
  - `[✅]` Windows 基线固定组（`332.24s`）：`ace-stdlib` PASS、`ace-abi` PASS、`case-ac-language-parity` 528/528 PASS、`case-a2r-language-parity` 544/544 PASS、`case-av-language-parity` 625/625 PASS（`av.parity.1124.csv-rfc4180` PASS）。
  - `[✅]` Windows `cargo test -p auto-lang --lib tests::vm_file_tests::test_18_ffi_ -- --ignored`（`3.54s`）：诚实记录 **29 PASS / 25 既有 `#[ignore]` 旧 VM 漂移**（上半 13/27、下半 16/27；21 项布尔 `1`/`0` vs `true`/`false`、1 项 `019_math_abs_f`、2 项 `038`/`042` 旧 JSON shim、1 项 `058_read_text_range` UTF-8 范围），属主线既有 `#[ignore]` 漂移，不修改用例/金样（`t01/legacy_vm_54_summary.json`）。
- [x] T-02 跑代表正反例。owner_stage `work`，依赖 T-01。用第 6 节命令和实际声明的路径验证 Aunix 格式、可达行为和独立预期。AC-02。
  - `[✅]` `av.parity.1124.csv-rfc4180` 语言包（`t02/bundle-csv`：412.72 MiB / 432,765,971 B，准备 179.46s，`tar | ssh` 23.4s，清单 `1bd3018bd5e1f2a228f0c2e520b0f2dac196471d888e5f19e4f7b022f812ecbc`）Aunix 实跑（`0.529s`，`work_leftovers: []`，`exit 0`）：**2 PASS / 0 FAIL / 1 SKIP**（`av` PASS、`a2r` PASS、`ac-direct` 维持 `D-1144-01` 跳过，owner `PLAN-1068`）。
  - `[✅]` 负控 1（错误 `--manifest-sha256`）`exit 2`（`PREPARATION_REQUIRED`）；负控 2（篡改 `av` `expect.exit=99` 并重算清单 `c9e5c8e1...`）`exit 1`（1 PASS / 1 FAIL / 1 SKIP，`passed: false`，`exit mismatch: expected 99, actual 42`）。
- [x] T-03 分包全跑及修复。owner_stage `work`，依赖 T-02。每个分包先跑源端与目标端对照，再逐包修复和回放。分包结果按 Case/Check 去重后合并。 跟踪当前适用的跳过、缺检查与旧义务。AC-03。
  - `[✅]` 按 `PLAN-1063` 路径构建并实跑 `--stage stdlib` 验证包（`t03/bundle-stdlib`：342.71 MiB / 359,359,802 B，准备 378.86s，`tar | ssh` 25.7s，清单 `ac35a9211db0e2bbd223f7fd7f461b2598a67cf301759873e11af324da208a05`）：**13 PASS / 0 FAIL**（77.649s，`work_leftovers: []`，**零代码修改**），覆盖 `std1269_file_fs`（`av`/`ac-direct`/`a2r`/`a2py` 4/4）、`std1269_text_char_math`（3/3）、`std1269_core_math_ac`（3/3）与 `std1269_json_data`（3/3）。
- [x] T-04 双平台冻结复验。owner_stage `work`，依赖 T-03。复跑各包、跨批承接用例和受影响消费方，产出按检查身份合并的对账。AC-04。
  - `[✅]` 冻结基面 `121c7f7142` `--stage stdlib`、`--stage hello`、`--stage repl`、`--stage tests` 全部 `exit 0`；产出 `t04/legacy-stdlib-reconciliation.json` 逐行对账全部 54 项 `legacy.18_ffi.*`（`AV-ONLY-1078-1096`、Windows `29/25`、PLAN-1063 `130/130` + PLAN-1269 `13/13` + `csv-rfc4180` `2/0/1`、Linux 无旧 `avm` 阶段边界）。
- [x] T-05 准备交付。owner_stage `work`，依赖 T-04。记录成本、边界、剩余项与下一批输入，更新规范增量草案。AC-05。
  - `[✅]` SD-01 已写入 `docs/specs/auto-test-case/feature-organized-corpus.md` 并于 `plan-1269-dev` 提交。下一批 `PLAN-1270` 承接 Python 调用、上下文与值桥接（`20_script/python-context.case.ad`，25 Case）。交 T-06 独立复审。
- [x] T-06 独立复审。owner_stage `review`，依赖 T-05。复核源码、预期、实际执行、回执与文档。AC-06。
  - `[✅]` 独立核对冻结修订 `121c7f7142`、规范提交 `1d861a6637`（零代码修改）与 `master` 无冲突 `merge-tree`（`c7f60f4755`）；核对 54 仅旧 VM 用例 Windows 诚实实跑 29 PASS / 25 既有 `#[ignore]` 漂移、`av.parity.1124.csv-rfc4180` Aunix 2 PASS / 0 FAIL / 1 SKIP、Aunix `--stage stdlib` 13/13 PASS 与 `--stage hello`/`repl`/`tests` 全过。结论：PASS。
- [x] T-07 合入与归档。owner_stage `merge`，依赖 T-06 pass。按冻结写面执行固定组和落地主线复读，更新路线和归档。AC-07。
  - `[✅]` 已通过 `git merge --no-ff plan-1269-dev` 合入 `master`（合并提交 `5ebe59218b5b408488093c3dcd4e903b15683281`）；SD-01 已落地 `master`；已更新路线文档、删除双端暂存并归档。

若环境提供任务跟踪器，以 T-01 至 T-07 原编号登记。

## 9. 复审记录

2026-12-07 · stage `new` · PLAN-1269 r1 · outcome `pass` · next `work`。已核对作者范围和分包，工作入口等待列明的依赖与仓库开工流程。

2026-12-08 · stage `review` · 绑定修订 `121c7f7142601302268cc514b6c5f8a2b91af7b5` / `1d861a6637118cb596a62e59878b8455887c9313` · outcome `pass` · next `merge`。零代码修改；独立复审核验 54 仅旧 VM 用例 Windows 29/25 诚实分类、`av.parity.1124.csv-rfc4180` Aunix 2/0/1、`--stage stdlib` 13/13 PASS 与 `--stage hello`/`repl`/`tests` 全过及 SD-01 规范增量。

2026-12-08 · stage `merge` · 合并提交 `5ebe59218b5b408488093c3dcd4e903b15683281` · outcome `archived`。
- 落地复验：SD-01 已落地 `docs/specs/auto-test-case/feature-organized-corpus.md`。
- merge-time 清理与路径对账：Windows `D:/autostack/plan-artifacts/plan-1269/`（88,314 文件，1,852,307,756 B）与 Aunix `/home/visus/plan-artifacts/plan-1269/`（134 文件，792,164,371 B）已整目录删除，无任何遗留 `*1269*` 散落路径。

## 10. 待澄清事项

T-01 负责当前语料增量、既有跳过和缺失后端的适用性核对。T-02 负责本批代表行的真实路径、工具及 fixture 取证。如发现需要变更已有语言语义或平台支持合同，由相应 owner 确认前置条件后继续。
