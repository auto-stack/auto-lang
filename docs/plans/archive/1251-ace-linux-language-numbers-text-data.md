---
plan_id: PLAN-1251
status: archived
completion_kind: delivered
feature_name: ACE Linux 数值、文本、Node 与 JSON/CSV 三端验收与修复
author: [Codex]
created_at: 2026-12-06
updated_at: 2026-12-06
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1181, PLAN-1063, PLAN-1164]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md, docs/specs/auto-test-case/ace-linux-suite.md, docs/specs/auto-ac/linux-native-platform.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r]
---

# PLAN-1251 · ACE Linux 数值、文本、Node 与 JSON/CSV 三端验收与修复

## 0. 变更摘要

2026-12-06 r1。承接 PLAN-1181 的后续 A 批。以当前 AutoDown 语料复核范围，在 Aunix 实跑数值与转换、文本、Node 值、JSON/CSV。按用例定位并修复差异，记录完整双平台结果和下一批的测算依据。

## 1. 目标

- 从 `crates/auto-lang/test/cases/language.suite.ad` 的同一份 Auto 源和各自既有预期验证 AV、直接 AC、A2R。关闭本批适用检查的 Linux 差异，并显式记录缺检查、既有跳过及其责任。
- 保持 Windows 原验证入口，在 Windows 原生交叉构建 Linux x86-64 ELF，经 SCP 送到 Aunix 执行。Aunix 只需接收本计划的产物和验收脚本。
- 复用现有纯 Auto JSON/CSV 路线和 Node 检查。Rust FFI、Iced/wgpu、AGE 以及未选中的 A2C、A2PY 检查留在各自的验收范围。

## 2. 架构方案

`scripts/prepare_ace_linux.py` 在 Windows 投影 canonical AutoDown 语料并生成 `ace-linux-bundle/3`。AV 使用静态 Linux `av-worker` 执行源程序，直接 AC 使用 `ace-linux-ac-lang` 生成原生 ELF，A2R 由 `a2x-worker daily-emit` 生成 Rust，再用 Linux musl 目标的 `rustc` 交叉编译。`scripts/ace_linux_suite.py --stage language` 在 Aunix 本机校验清单和产物后执行并逐行判定。编译期拒绝仍按原检查的诊断协议和阶段判定。

一个矩阵行以 `Case ID × Check ID × 后端 × 平台` 标识，并关联来源、源摘要和预期。记录实际构建或执行阶段，以 Windows 原入口、Aunix 原生结果共同判断修复归属。沿用 PLAN-1181 的产物格式，独立保留 1061/1179 的基础及 REPL 回归入口。

## 3. 技术栈和执行位置

Windows x86-64 原生工具链、Rust `x86_64-unknown-linux-musl`、Zig、1061/1181 用于 Linux 静态 ELF 验证的链接器、Python 3、SSH/SCP。编译和测试准备在 Windows 专属 worktree，Aunix `visus@192.168.29.131` 运行交付包。计划临时材料统一放 `D:/autostack/plan-artifacts/plan-1251/`，Aunix 使用 `/home/visus/plan-artifacts/plan-1251/` 下按冻结版本区分的目录。不同工具版本及准备模式使用各自的产物目录。

## 4. 需求分析与背景调查

- [仓库总览](../specs/overview.md)、[语料设计及后续批次](../design/testing/ace-feature-organized-autodown-corpus.md#7-linux-普通语言后续批次)、[当前语料规范](../specs/auto-test-case/feature-organized-corpus.md) 与 [Linux 套件规范](../specs/auto-test-case/ace-linux-suite.md) 定义作者来源及真实执行入口。当前批准的动作是起草本批计划。实施按仓库流程获确认后启动，项目修改限定在 auto-lang 相关生产者、语料或验收脚本。
- [PLAN-1181 首批及测算](archive/1181-ace-linux-language-basics-controls.md#8-执行步骤) 已交付 `01_controls`、`02_basics` 的首批验收，建议本批四模块合并。其当时记录本批 29 个 Case、79 项启用检查。当前六份作者文件的静态复点见下表，正式以 T-01 从实际 runner 使用的投影取得的行清单为准。
- [PLAN-1164](archive/1164-ace-language-corpus-expansion.md) 并入 4 项原生 AC 陷阱义务，它们在当前语料中为 AC 专项。[PLAN-1063](archive/1063-ace-stdlib-linux-deferred-validation.md) 已交付 Linux 标准库专项路径和证据，本批仍按普通语言语料的 JSON/CSV 用例及其独立预期验收。现有共享 TLS/SQLite 等延后义务继续沿原责任。
- 2026-12-06 静态复点共 33 个 Case、91 项所选后端检查，其中 88 项启用、3 项具名 AC 跳过。其余后端及专项旁证由原合同管理。

| canonical 模块 | 作者文件 | Case | AV | 直接 AC 启用 | A2R | 直接 AC 跳过 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| `03_numbers` | `literals-conversions.case.ad` | 5 | 5 | 4 | 5 | 1 |
| `03_numbers` | `wide-unsigned-conversion.case.ad` | 10 | 10 | 9 | 10 | 1 |
| `03_numbers` | `overflow-traps.case.ad` | 4 | 0 | 4 | 0 | 0 |
| `04_text` | `interpolation-unicode.case.ad` | 4 | 4 | 4 | 4 | 0 |
| `22_domain` | `node-values.case.ad` | 1 | 1 | 1 | 1 | 0 |
| `23_stdlib` | `json-csv.case.ad` | 9 | 9 | 8 | 9 | 1 |
| 合计 | 6 | 33 | 29 | 30 | 29 | 3 |

作者文件由 `crates/auto-lang/test/cases/language.suite.ad` 纳入套件，位于 `crates/auto-lang/test/cases/language/<模块>/`。冻结时对全部选中作者文件、提取源及独立预期记录 SHA-256，逐行核对 `recipe`、`entry-mode`、诊断阶段和具名跳过。4 项 AC 专项以各自原生出口 70 判定。若复点发现原合同确实要求 AV/A2R 覆盖却缺检查，按第 5 节补原义务并登记分母变化。

## 5. 详细设计

### 5.1 首跑、修复和复跑

1. 用同一冻结修订获取 Windows 和 Aunix 首跑结果。先用代表用例验证 Windows 准备、清单、SCP、Aunix 原生 runner、后端独立预期的全路径，再扩大到四模块。保留底层输出和诊断归属，分清 Windows 已有语义缺口、Linux 专属缺口、工具环境错误和缺检查。
2. 沿失败阶段回到负责入口。AV 查 `av-worker case-serve` 和运行时。直接 AC 从 `experimental/ace/crates/native/src/linux_lang.rs` 的 `build_direct_ac_linux` 及实际调用的 lower 或链接路径定位。A2R 从 `daily-emit`、生成 Rust、目标编译和原生退出依次定位。计划内修复限于支撑现有预期且能独立回归的改动。共享生产者若需改接口或已由其他计划持有，带最小 Case、阶段、Windows/Aunix 差异、owner 和重验条件移交，该必验项保持阻塞直到同源复验通过。
3. 三个具名 AC 跳过逐项复核现状。`av.parity.1079.overflow-is-not-wrap` 对应 `D-1144-C4`，`av.parity.1122.legacy-global` 对应 `D-1144-C1`，`av.parity.1124.csv-rfc4180` 对应 `D-1144-01`。只有原预期和双平台证据均成立时才移除 `#ignore`。保留时记录原 issue、reason、owner 和复验条件。首跑和最终行表须能解释每一行变化。
4. 统计 Windows 准备与分后端构建时长、产物字节、SCP 时间、Aunix 执行时间、失败阶段和写面。以实测成本决定下一批分包，1181 的 40 项 A2R 启用行作为优先考虑拆包的参考值。

### 规范增量

| ID | 文件 | 已有记录 | 交付后增量 | 验收 |
| --- | --- | --- | --- | --- |
| SD-01 | `../specs/auto-test-case/feature-organized-corpus.md` | 首批普通语言 Linux 签章 | 补记本批四模块的实测覆盖、具名剩余项、检查矩阵和平台范围，引用交付计划 | AC-01、AC-04、AC-07 |
| SD-02 | `../specs/auto-test-case/ace-linux-suite.md` | `/3` 语言包的准备与执行职责 | 多文件 `project` 行、运行期传输判定、原生 `verify` 阶段词表与 `nodes` oracle 的 Linux 判定（包 schema 不变） | AC-02、AC-03、AC-06 |
| SD-03 | `../specs/auto-ac/linux-native-platform.md` | 首批直接 AC 核实过的 Linux 目标、运行和诊断边界 | 语言臂的闭包路径与语言 nonce、项目前门；`sched-runtime` 仍未适配；lowering 拒绝在 Linux 记为构建错误的具名缺口 | AC-03、AC-06 |

若实际修复扩展 Linux 原生可支持形态或 suite 合约，复审前追加精确 Spec delta，目标分别为 `../specs/auto-ac/linux-native-platform.md` 或 `../specs/auto-test-case/ace-linux-suite.md`。将交付后的覆盖状态和下一批建议同步到 `../design/testing/ace-feature-organized-autodown-corpus.md` 第 7 节。

## 6. 测试设计

| 验证 | 代表来源 | 判据 |
| --- | --- | --- |
| V-01 数值 | `av.parity.1079.wide-exact`、`av.parity.1122.checked-u64`、`overflow-traps.case.ad` | 按原行核对宽整数、转换与真实出口。AC 的加法/乘法溢出和除零应得到 70。短路样例仍用其原预期，另用仅保留安全短路分支的临时探针验证被跳过的 RHS 不触发陷阱 |
| V-02 文本与数据 | `av.parity.1079.text-nul-and-format`、`av.parity.1095.node-ordinary-coexist`、`av.parity.1124.json-csv-packages`，以及 JSON 精确数字和 CSV RFC4180 原行 | 原预期逐行判定。捕获 NUL、Unicode 和格式化输出的原始字节，核对 Node 形状、JSON/CSV 值和各后端声明的退出/诊断 |
| V-03 验收链负控 | 从真实 bundle 搭建临时副本，分别改变哈希及单行独立预期 | 产物哈希不符时在执行前 exit 2。更新副本外层清单以保持完整性后，错误预期应判该行 FAIL 并 exit 1 |
| V-04 冻结复跑 | 四个模块的全部适用检查 | Windows 走原验证入口，Aunix 重跑 `--stage language`。记录源与 ELF 摘要、退出状态、所需双流和诊断。因修复触及的消费者组按实际路径追加 |

Windows 原有组为 `cargo t case-av-language-parity`、`cargo t case-ac-language-parity`、`cargo t case-a2r-language-parity`。工作阶段从这些入口取本计划选中行，交付阶段按冻结改动执行受影响固定组并解释无关既有红项；若触及 native 或 runner，分别核定 `ace-native`、`infra-fixed` 及其他真实消费者。若触及交付包或 Linux runner，使用同一冻结包复跑 Aunix 的 `--stage hello` 和 1179 的 `--stage repl`。Windows 默认组维持原平台约束。

```text
# Windows worktree，<out> 等占位符于 T-01 冻结
python -B scripts/prepare_ace_linux.py --out <out> --zig <zig> --elf-linker <elf-linker> --language-modules 03_numbers 04_text 22_domain 23_stdlib
scp -r <out> visus@192.168.29.131:<remote-parent>/

# Aunix
python3 <bundle>/ace_linux_suite.py --bundle <bundle> --revision <rev> --manifest-sha256 <sha256> --out <receipt-dir> --stage language
```

代表小包沿同一准备入口使用 `--language-cases <Case ID ...>`，Aunix 诊断可加 `--case <Case ID>` 和 `--backend av|ac-direct|a2r` 中的具体取值。V-01 至 V-04 均待实施。

## 7. 验收标准

- **AC-01**（work）冻结 33 Case 与 91 项当前检查的完整清单。适用检查和具名跳过逐行对账。源或合同合法演进时记录变更前后、独立预期和 owner。
- **AC-02**（work）代表用例和负控贯通 Windows 交叉构建、SCP、Aunix 原生执行及原预期判定。保留构建、清单核验、实际运行阶段及证据。
- **AC-03**（work）本批已启用或按原合同补齐的必验检查双平台通过。红项修复落原生产者并复验，不能在本计划内修复的阻断项必须交接并留为阻塞。已有具名跳过逐项复核并留据。
- **AC-04**（work）按冻结版本完成全部范围的双平台矩阵。每个 Case、Check、后端、平台只记一个最终状态，并保留关联的构建/执行收据。归档用汇总能解释所有 PASS、SKIP、FAIL、ERROR 或未执行的行。
- **AC-05**（work）提交分后端耗时、产物字节和修复范围，给出 `05_calls`、`06_functions`、`09_patterns` 下一批的候选规模和闭包探针。下一批按已交付路线和本批实际数据定界。
- **AC-06**（review）独立复核同源、原预期、分母、负控、冻结复跑、缺口归属和拟沉淀规范。复审结论绑定修订及验证证据。
- **AC-07**（merge）从已复审修订完成要求的受影响组回归，复读实际落地的规范和计划，登记归档与计划产物清理证据。

## 8. 执行步骤

按仓库流程开工时备好 `plan-1251-dev` 专属 worktree 和必要的 auto-down 兄弟检出。若执行环境提供任务跟踪器，用 T-01 至 T-07 原编号登记。

- [x] T-01 冻结来源和工具。owner_stage `work`。从 `crates/auto-lang/test/cases/language.suite.ad` 获取 `auto-case migration-inventory --schema-version 2` 的实际投影，按第 4 节对账，登记两个平台和工具版本、Git SHA、源及预期摘要。AC-01。
  [✅ 已完成] 授权：`/goal 完成计划1251`（work/review/merge 全链）。基面 `8220657f1ae131c3ba23a18aca32b0e3103ab52a`（master），
  实施树 `D:/autostack/.wt/lang-1251/auto-lang`、分支 `plan-1251-dev`；同组只读兄弟 auto-down `5b2dd60`，另按门禁需要补 auto-ui `90370d19`
  （detached，`ace-native` 的 `acmod_package_lane` 以相对路径包含其 `packages/dock-layout/layout_model.at`）。
  材料：Windows `D:/autostack/plan-artifacts/plan-1251/`，Aunix `/home/visus/plan-artifacts/plan-1251/`，均由 PLAN-1251 持有。
  **冻结分母（V-01）**：`language.suite.ad` SHA-256 `0c4a4f93bad040acae576723e1e0f74b7cf1b8ce83854c80caabd369a8b083c4` 投影全 suite 2627 条检查，
  四模块选中 **33 Case / 91 条检查**：`av` 29、`ac-direct` 30 启用 + 3 具名跳过、`a2r` 29，与 §4 表逐文件一致。六份作者文件 SHA-256：
  `literals-conversions` `d2931c75…8a37`、`overflow-traps` `382bfe44…4bb1b`、`wide-unsigned-conversion` `5cb66b4d…4226`、
  `interpolation-unicode` `da3e9e68…ffde`、`node-values` `4328462c…b210`、`json-csv` `82425e21…f5d0`。台账 `t01/ledger.json`。
  **工具**：rustc 1.98.0（stable-x86_64-pc-windows-msvc）、Zig 0.15.1、暂存 GNU ld 2.46（`plan-1061-replay-20261201/elf-linker`）；
  Aunix `Aunix 26.05 (Yarara)`、内核 6.18.57、x86_64、4 核，Python 3.13.15（nix store 绝对路径，`python3` 不在其非登录 PATH）。
  **Windows 实测基线**（`8220657f1a`，debug）：`--prepare-only` 482.2s 后运行三个 parity 组——`case-ac` PASS（84.0s）、`case-a2r` PASS（70.1s）、
  `case-av` 623 PASS / 2 ERROR / 0 FAIL（123.4s；两条为范围外的 torch 冷导入环境项 `py.slicing.1127.numpy-torch`、`py.float-args.1129.torch-lr-computed`）。
  本批 91 行：**88 PASS / 0 FAIL / 3 SKIP**，逐行绑定源与 oracle 身份（`t01/win-baseline-rows.json`）。
- [x] T-02 代表小包和负控。owner_stage `work`，依赖 T-01。用当前 `scripts/prepare_ace_linux.py` 和 `scripts/ace_linux_suite.py` 在 Aunix 实跑 V-01 至 V-03，保留原生运行与判定收据。AC-02。
  [✅ 已完成] 代表包（基面 `8220657f1a`，9 个 Case / 23 检查，含 V-01、V-02 代表行）：准备 270.7s（冷，musl 依赖首编）、447.1 MiB、SCP 10.8s、
  Aunix `--stage language` 2.41s → **19 PASS / 1 SKIP / 3 FAIL**；唯一失败族是 `av.parity.1124.json-csv-packages` 三端同报
  `` `use` is not part of this source profile``（见 T-03）。Windows 准备、清单核验、SCP、Aunix 原生执行、原预期判定的全路径贯通。
  **V-01 极性探针**：仅保留安全短路分支的临时源 exit 0，仅保留会触发分支的源 exit 70——被跳过的 RHS 不触发陷阱。
  **V-03 负控**（真实包的临时副本）：改产物哈希 → exit 2、未执行；改计划内源文本 → exit 2；错清单 SHA → exit 2；
  重封外层清单后把一条独立预期 exit 42 改为 43 → 恰该行 FAIL 且 exit 1。
- [x] T-03 跑四模块首轮并修差异。owner_stage `work`，依赖 T-02。按矩阵定位 Windows 基线、Linux 路由、生成、运行或预期检查的责任；在实际生产者处修复、复跑，并处置三个具名 AC 跳过。AC-03。
  [✅ 已完成] **首轮**（`1ebbf47c8e`，含多文件修复；91 格）：**83 PASS / 5 FAIL / 3 SKIP**（8.85s）。五个红项与根因：
  (1) `json-csv-packages` 三端——交付链只投影入口源，多文件 Case 的兄弟模块没有按 Windows 父侧的 `project` 投递（准备脚本缺口，非后端语义）；
  (2) `1079.overflow-is-not-wrap`、`1122.narrow-overflow` 的 AV 行——Linux 判定器没读 AV step 独立的 `trap` 种类字段；
  (3) `1122.narrow-overflow` 的直接 AC 行——陷阱种类靠 collections 运行时的认证行 `MN-LANG-TRAP <nonce> …` 上报，Linux 构建器的集合臂没有安装语言 nonce；
  (4) `1122.option-needs-handling` 的直接 AC 行——原生 `verify` 阶段未映射到探针词表 `typecheck`（`ac_mn.rs` 的 `mapped_stage`）；
  (5) `1124.graft-local-names` 的直接 AC 行——Windows 语言臂对含闭包指令的模块走闭包路径，Linux 构建器缺这条路径。
  **修复**（均落在原生产者或 Linux 判定链，Windows 路径不改，5 个提交）：`1ebbf47c8e` 多文件 `project`（AV `case-serve`、
  `ace-linux-ac-lang` → `build_direct_ac_linux_project`、`a2x-worker` `package`/`files`，包名推导移植 `package_closure`）；
  `6c56901f76` 语言 nonce + `DynAuto` + 闭包路径（`linux_lang.rs`）、运行期传输读取器与 AV 陷阱种类判定、`verify→typecheck`（仅直接 AC）；
  `47138b1be5`/`63a7878780` 节点 oracle（见下）。复跑 `6c56901f76`：**88 PASS / 0 FAIL / 3 SKIP**。
  **缺检查补齐**：`av.parity.1095.node-ordinary-coexist` 的 `nodes: { Hello: ["你好"] }` 是 AV 与直接 AC 两个 probe 各自声明的原义务，
  Windows 两个父侧都判定；`migration-inventory --schema-version 2` 自称无损却没有带出 `expect.nodes`，Linux 端此前只核 exit 42。
  现投影 `expect.nodes`，AV 取 step 自带节点报告，直接 AC 由新增的 `av-worker node-observe` 操作取得同一 979 生产者对同源的观测。
  检查数不变（仍 91），该行两端从“仅出口”变为“出口 + 节点视图文本”；篡改节点预期在 AV 与直接 AC 均判红。
  首次尝试用 `ace-av` 的 example 目标做观测工具，musl 交叉构建会把仅主机可用的开发依赖拉进来而失败，已撤回改为 worker 操作。
  **三项具名跳过**（均保留，owner `PLAN-1068`；以各自声明的 `ac/mir-native-scalar-v1` 在 Linux 构建取证）：
  `1079.overflow-is-not-wrap`（`D-1144-C4`）声明 `run/av.trap.int-overflow`，Windows 为 exit 70 无种类，Linux 在 lowering 以 `lower.domain` 拒绝；
  `1122.legacy-global`（`D-1144-C1`）Linux 与登记一致为 `Text/source.unsupported`；`1124.csv-rfc4180`（`D-1144-01`）
  Windows 登记 `mn.admit.runtime-value`，Linux 在 `Text/source.syntax`（`try`）拒绝。原预期与双平台证据均不成立，不移除 `#ignore`。
  四项原生 AC 陷阱专项（`overflow-traps.case.ad`）三端均在首轮直接通过（exit 70），无缺检查。
- [x] T-04 冻结修订复跑与对账。owner_stage `work`，依赖 T-03。按第 6 节完成 Windows/Aunix 矩阵，记录原生执行证据与构建、SCP、运行成本。AC-04。
  [✅ 已完成] **最终冻结修订 `0004de91a4e87afc963bbb54915634f2de3ab741`**（T-06 两轮修复之后的修订；`7d498cbeef`、`3020b6ef79` 两个中间修订的包
  `f5229901…41de7`、`4aa45e57…9060` 结果与之相同），清单 SHA-256
  `7fb4dc9be825c395d5167da45e89a30cc1052fcf220acb03ac891ec7790067f2`，596.4 MiB（`av-worker` 132.41 MiB；27 个 AC ELF 共 34.54 MiB；
  26 个 A2R ELF 共 155.58 MiB）。
  **Aunix 最终矩阵**（`t06/aunix-fin-language/result.json`）：`fin-language` **91 = 88 PASS / 0 FAIL / 3 SKIP**（8.79s，`work_leftovers=[]`）——AV 29/29、直接 AC 30/30
  （通用 12 + 集合 13 + 闭包 2 + 前端诊断 3）、A2R 29/29，3 行 SKIP 保原 issue。与 Windows 冻结行**逐格一致**，源 SHA-256 逐行绑定台账。
  同包 `fin-hello` 4/4（0.32s）、`fin-repl` 2/2（0.56s）、`fin-tests` 11/11 + REPL 2/2（4.00s）。
  **V-03 最终负控 8 项 = 3 项准入 + 5 项预期变异**（`t06/v03-r2.out`）：产物哈希漂移 exit 2 未执行；兄弟模块漂移 exit 2 未执行；错清单 SHA exit 2 未执行；
  重封后单行预期变异（直接 AC exit、A2R stdout、节点 oracle 的 AV 行与直接 AC 行、陷阱码）各恰 1 行 FAIL 且 exit 1。
  **V-02 原始字节**：`text-nul-and-format` 的 stdout 在 AV、直接 AC 为 `41 0a 42 0a`、A2R 为 `41 0a 42 0a` + `value:42`，与各自预期逐字节相等；
  节点行直接 AC 的观测为 `Hello → ["你好"]`；直接 AC 未声明的 stderr 是 collections 退出审计行（583–5719 字节，同 Windows 父侧口径，不比较）。
  **首批兼容**（最终修订 `0004de91a4`，`01_controls`+`02_basics` 现有 87 格，收据 `t06/aunix-compat-0102/result.json`，1.84s）：86 PASS / 1 FAIL / 0 SKIP；1181 原交付的 69 个启用格全部仍 PASS。
  唯一 FAIL 是 1181 之后 PLAN-1171 并入的 `lang.02_basics_200_entry_missing`（本批模块之外，见债务候选）。
  **Windows 冻结门**（`7d498cbeef`，基面 `8220657f1a`；准备 575.8s；`--run-prepared` 每次执行清单内全部 6 组，合计 2292.8s）：

  | 组 | 结果 | 归因 |
  | --- | --- | --- |
  | `case-ac-language-parity` / `case-a2r-language-parity` | PASS（528 / 544 执行） | — |
  | `case-av-language-parity` | 623 PASS / 2 ERROR / 0 FAIL（625） | 与 T-01 基线相同的两条 torch 环境项，`ace-av` 行为未改 |
  | `ace-native` | PASS（530 执行，含 `--tests`） | 直接覆盖 `linux_lang.rs` 所在 crate |
  | `ace-av` | 2205 PASS / 14 FAIL（2219 执行），1800s 截止后另有未到达终态的行 | 14 条中 7 条在未含本计划的 master `6245829efd` 上同样失败；另 7 条均为 `execution exceeded wall budget`，在 master 与本分支以 4 线程复跑均 7/7 通过（并行负载项） |
  | `auto-lang-core` | 1686 PASS / 7 FAIL（1693 执行） | 7 条在 master `6245829efd` 上同样失败（钉住的文档身份哈希过期 ×6、`IDENTITY_SOURCE_CRATES` 缺路径依赖 ×1） |
  | `infra-fixed` | 110/111 | `test_all_is_explicit_language_only` 在未改动的主检出上同样红 |

  本计划三个 parity 组的本批行在冻结修订上：AV 29 PASS、直接 AC 30 PASS + 3 SKIP、A2R 29 PASS，0 FAIL。
- [x] T-05 整理交付与下一批测算。owner_stage `work`，依赖 T-04。总结逐行结论和债务候选，按第 5 节更新规范草案和下一批范围建议。AC-05。
  [✅ 已完成] **成本**（本批四模块）：Windows 准备暖机 1m45s–2m13s（冷首编 4m31s）；语料段 AC 构建 23.55s、A2R emit 7.34s、A2R rustc 14.53s
  （合计 55.7s，其余为同源基础产物）；包 596.4 MiB；SCP 14.7–31.2s（约 20–40 MiB/s）；Aunix 语言矩阵 8.9–11.7s
  （AV 合计 8.4s，单例最大 1.16s；直接 AC 单例最大 14ms；A2R 单例最大 2.3ms）。每个 A2R ELF 约 6.0 MiB、每个 AC ELF 平均 1.28 MiB、最大 2.44 MiB。
  **写面**：`native/src/linux_lang.rs`（项目前门、语言 nonce、闭包路径）、`native/examples/ace-linux-ac-lang.rs`、
  `av/src/bin/av-worker.rs`（`node-observe` 操作）、`av/src/language_source_worker.rs`（`observe_node_facts` 转 pub）、
  `auto-lang-core/src/test_cases/inventory.rs`（`expect.nodes`）、`scripts/{prepare_ace_linux,ace_linux_suite}.py`。
  共同根因 5 类，均为 Linux 交付链对 Windows 父侧既有义务的对齐，未改任何作者源或独立预期。
  **规范增量**：SD-01、SD-02（`ace-linux-suite.md`，包 schema 仍为 `/3`）、SD-03（`linux-native-platform.md`）已随分支提交。
  **下一批候选**（按当前语料静态复点）：`05_calls`+`06_functions`+`09_patterns` = 51 Case / 152 条检查（AV 50、直接 AC 51 启用 + 1 跳过、A2R 50），
  估算包约 770 MiB（基础约 406 + A2R 50×5.98 + AC 51×1.28），单包可行、SCP 约 30s。闭包探针：本批已有 2 行经 Linux 闭包路径通过
  （`1122.legacy-neighbors`、`1124.graft-local-names`），下一批开工仍须先以 `06_functions/references-closures` 的代表行探明闭包与调度路径。
  **债务候选**（合入时登记到 `KNOWN-DEBT-AND-RISKS.md`）：`D-1251-01` Linux 语言构建器把 lowering 的适配器拒绝记为构建错误，而 Windows 父侧
  判为 `typecheck/mn.unsupported.adapter` 诊断（最小 Case `lang.02_basics_200_entry_missing`，Aunix FAIL / Windows PASS，owner 下一批）；
  `D-1181-01` 的闭包部分随本批关闭，`sched-runtime` 仍开。
- [x] T-06 独立复审。owner_stage `review`，依赖 T-05。对照 AC-01 至 AC-05 和 SD-01，检查修订、负控与真实执行。AC-06。
  [✅ 已完成] 两轮，均由独立上下文的复审代理执行（结论从工件与原始输出重建，自行在 Aunix 重跑最终包并做实施者未做过的预期篡改）。
  首轮对 `7d498cbeef` 判 `needs_fix`：1 个阻塞缺陷（见 §9）与 8 条注记；修复 `3d888bb0a2`（含一次修复自身引入的回归，见 §9）与诊断提交 `3020b6ef79` 后
  复核判 `pass`，另留 1 条非阻塞 should-fix，已按其方案落地为 `0004de91a4`（一行守卫 + 测试）。最终修订的 Aunix 复跑见 T-04。
- [x] T-07 合入归档。owner_stage `merge`，依赖 T-06 pass。跑冻结的受影响组，复读落地规范及计划，归档与清理。AC-07。
  [✅ 已完成] 分支变基到 `6245829efd` 后 8 个提交逐个与复审修订相同（补丁等价），master 快进到交付提交 `db12594907`。
  规范三处增量随分支落地；主检出只提交簿记（本计划、设计文档 §7、债务表 `D-1251-01` 与 `D-1181-01` 的闭包部分关闭；
  债务表与设计文档中他人在途的改动未入本次提交）。落地冒烟在主检出等机器空闲后执行。清理见 §9 合入记录。

## 9. 复审记录

2026-12-06 · stage `new` · PLAN-1251 r1 · outcome `pass` · next `work`。起草依据为归档 PLAN-1181 第 8 节后续 A 批、现行 Linux suite v3 和第 4 节的静态语料复点。按仓库流程确认后开工。没有实施或验收结果。

2026-12-06，`stage: work | plan_id: PLAN-1251 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1251/auto-lang | branch: plan-1251-dev | base_commit: 8220657f1ae131c3ba23a18aca32b0e3103ab52a | code_commit: 7d498cbeef5072fb226bd3204e2d54db8512747a | dependency_revisions: auto-down 5b2dd60（detached，只读）、auto-ui 90370d19（detached，只读，仅门禁包含文件） | task_ids: T-01..T-05 | blockers: 无阻塞 | next_responsible_role: review`。

授权：`/goal 完成计划1251`（work/review/merge 全链）。提交链 `1ebbf47c8e` → `6c56901f76` → `47138b1be5` → `63a7878780` → `7d498cbeef`，工作树干净。
master 自基面前进 5 个提交（至 `6245829efd`，4 个文件），与本分支 11 个文件零重叠。

**Work-owned AC**：AC-01（冻结分母 33/91、88 启用 + 3 跳过、Windows 88/88 基线）；AC-02（代表包贯通 + 极性探针 + 负控）；
AC-03（Aunix 88/88，逐格一致，0 个需回交的 Linux 语义失败；三项跳过复核留据）；AC-04（最终冻结包 + 首批兼容 + 7 项负控 + 冻结门归因）；
AC-05（成本、写面、规范增量、下一批测算）。逐项证据见 §8 各任务行。

**本会话实际测试**：

| 模块 / 实际范围 | 结果 | 准备 | 发现 | 运行 | 清理 | 总墙钟 |
|---|---|---|---|---|---|---|
| Aunix `--stage language`（最终包，91 检查） | 88 PASS / 0 FAIL / 3 SKIP | — | — | 8.90s | 0 残留 | 8.90s |
| Aunix `--stage hello` / `repl` / `tests` | 4/4、2/2、11/11 + 2/2 | — | — | 0.32 / 0.56 / 3.99s | 0 残留 | 同左 |
| Aunix 负控（最终包副本 ×8） | 3 项 exit 2 未执行、5 项恰 1 行 FAIL exit 1 | — | — | 每项一次完整语言矩阵（约 9s） | 已删临时副本 | — |
| Aunix 首批兼容包（`01`+`02`，87 检查） | 86 PASS / 1 FAIL / 0 SKIP | 准备 70.1s | — | 1.84s | 0 残留 | — |
| Windows `case-ac` / `case-a2r` language parity（冻结） | PASS（528 / 544 执行） | 含于 575.8s 联合准备 | — | 84.0 / 66.0s | — | — |
| Windows `case-av` language parity（冻结） | 623 PASS / 2 ERROR / 0 FAIL（两条 torch 环境项，同基线） | 同上 | — | 126.9s | — | — |
| Windows `ace-native`（含 `--tests`，冻结） | PASS（530 执行） | 同上 | — | 121.1s | — | — |
| Windows `ace-av`（冻结，20 路并行） | 2205 PASS / 14 FAIL + 截止未达终态行；14 条全部归因（7 条 master 既有红、7 条负载墙钟项，4 线程复跑 7/7 通过） | 同上 | — | 1800.0s（截止） | — | — |
| Windows `auto-lang-core`（冻结） | 1686 PASS / 7 FAIL；7 条在 master `6245829efd` 同样失败 | 同上 | — | 34.6s | — | — |
| Windows `infra-fixed`（`test_fixed_groups` 等） | 110/111；1 条在未改动主检出同样红（复审修复后于 `3020b6ef79` 重跑：`t06/run-infra-fixed.log`，11.0s） | 0 | — | 10.7–15.9s | — | 同左 |
| Windows T-01 基线整 suite ×3 视图 | 本批 88/88 启用行 PASS | 482.2s | — | 123.4 / 84.0 / 70.1s | — | 759.7s |
| Windows 基线归因复跑（master 主检出 `6245829efd`） | `auto-lang-core` 7 条 7 红；`ace-av` 14 条 4 线程 7 红 7 绿 | — | — | 约 151s（av） | — | — |
| Windows 本分支 `ace-av` 7 条墙钟项 4 线程复跑 | 7/7 通过 | — | — | 132.3s | — | — |

资源等待：门禁脚本每次启动前以 10s 间隔轮询机器上的 Cargo/rustc/nextest/链接器进程，等其他 agent 的构建结束后才启动
（首次等待 30s；其间只做只读与文档工作）。`--run-prepared` 每次执行清单内全部 6 组，6 次调用结果相同，表中取最后一次；
这是入口的既有行为，非本计划改动，已如实记录耗时。未观测的阶段（表中 “—”）如实留空。

**新增用例**：

| 新用例 ID | 行为与 oracle | Profile | 实测秒 | 结果 / ≤10s |
|---|---|---|---|---|
| `test_linux_language_multifile_project_rides_all_three_backends` | 多文件 Case 的包名推导（移植 `package_closure`）、AV `project` 请求、兄弟模块绑定的诊断、兄弟哈希漂移与重复路径的准入拒绝 | debug | 0.025–0.029 | PASS |
| `test_linux_language_judges_authenticated_trap_and_result_frames` | 认证陷阱行/结果帧的读取与剥离、错误 nonce/种类/重复/畸形均无观测、AV `trap` 种类判定、`verify→typecheck` 仅作用于直接 AC | debug | 0.020–0.029 | PASS |
| `test_linux_language_judges_the_node_cpu_oracle_on_av_and_direct_ac` | 节点视图文本逐项按序判定、AV 缺节点报告与观测器无观测均判红、旧包无该操作为具名 FAIL | debug | 0.020–0.029 | PASS |
| `migration_inventory_v2_projects_the_node_cpu_oracle` | v2 投影带出 `av` 与 `ac-direct` probe 的 `nodes`，未声明者为 `null` | debug | 2.95 | PASS |

前三条不 spawn 任何进程（`invoke` 被 mock）；第四条只读规范语料并做内存投影。Aunix 上的 91 格为既有 canonical Case/check 的原生执行，不是新测试义务。

**未验与边界（如实列出）**：(1) 3 条具名跳过在 Linux 未执行，保未验身份；(2) `lang.02_basics_200_entry_missing` 在 Linux 为 FAIL（本批模块之外，债务候选）；
(3) `ace-av` 冻结门在 1800s 截止处有未到达终态的行，未重跑整组；(4) Windows COFF/PE 逐字节对账未做（`linux_lang.rs` 与 `av-worker` 的改动限于 Linux 构建入口与新增操作）；
(5) `sched-runtime` 的 Linux 臂仍未适配；(6) AV Linux 路径依赖整体交叉构建的 `av-worker`（132 MiB/包），未评估瘦身。

**待复审/合入承担**：独立复审 AC-01～AC-05 与 SD-01～03；合入时在主检出登记债务候选（`D-1251-01`、`D-1181-01` 部分关闭）并更新设计文档 §7 的状态
（两文件在主检出有他人在途簿记，故不随分支提交）；rebase 到 `6245829efd` 后的落地冒烟。

`stage: goal | plan_id: PLAN-1251 | plan_revision: r1 | round: 1 | from: drafting | to: execution_done | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1251/auto-lang | commit: 7d498cbeef5072fb226bd3204e2d54db8512747a | next: review`

**Work 阶段补记（复审修复）**：work 回执绑定 `7d498cbeef`；其后两个修复提交的最终冻结与门禁：
最终修订 `0004de91a4` 准备 100.7s / SCP 14.4s；`infra-fixed` 110/111（10.5s，同一条既有红，`t06/run-infra-fixed-2.log`）。
其余五个 Windows 组沿用 `7d498cbeef` 的证据，理由经复审确认：其间的改动只有 Aunix 判定/准备脚本（Windows 组不消费）、
`test_fixed_groups.py`（已重跑）、规范文档，以及 `linux_lang.rs` 的纯空白 rustfmt 整形（去空白后文件哈希与基面相同）。

2026-12-06，`stage: review | review_scope: final | plan_id: PLAN-1251 | plan_revision: r1 | round: 1 | outcome: needs_fix | reviewed_commit: 7d498cbeef5072fb226bd3204e2d54db8512747a | base_commit: 8220657f1ae131c3ba23a18aca32b0e3103ab52a | worktree_path: D:/autostack/.wt/lang-1251/auto-lang | branch: plan-1251-dev | next: work`。

- **阻塞缺陷**：`judge_language_ac` 重构后，成功预期的行若以未捕获语言错误结束（exit 73 加认证尾行），`lang.error` 分支对成功预期
  跑诊断 oracle 得零条不符、又跳过了出口与输出比较，判 PASS；基面版本判 FAIL，Windows 父侧也判 FAIL。本批 91 行中有 9 行
  `lang_error: true` 且预期成功（潜在，交付运行中未触发）。
- **注记**：`verify→typecheck` 漏了 `mir.*` 保持 Verify 的特例；传输读取器遇到坏行后继续扫描且只去 CR/LF（原生读取器整体返回无观测并去掉行尾 ASCII 空白）；
  诊断信封按“任一项目文件哈希”而非按信封 `path` 绑定；计划把负控记为 7 项（实为 8 项 = 3 准入 + 5 变异）、把 `case-av` 记为 1 FAIL / 1 ERROR
  （实为 2 ERROR / 0 FAIL）；新增闭包路径块有一处 rustfmt 不合规；a2x 请求在无兄弟模块时也带 `files`；首批兼容运行缺收据；规范链接在归档后会失效。
- **修复**：`3d888bb0a2` 逐条关闭，并补回归用例（成功预期遇语言错误判 FAIL、`mir.*` 阶段、坏行前后的无效观测、按路径绑定的信封）。
  **修复过程中引入并撤回的回归**：为 a2x 请求加条件时，局部变量 `modules` 覆盖了函数的模块过滤参数，端到端准备以“选择为零”失败；
  改名为 `package_modules`，并让该报错带出各步计数（`3020b6ef79`）。随后一度误判为产品脚本问题，实际另有临时冻结脚本的参数展开笔误，已在计划材料内修正，未入产品代码。
- AC-01～AC-05 首轮均由复审独立复算/重跑确认（分母、六份作者文件哈希、91 格逐格、冻结 Windows 组的本批行、Aunix 重跑 88/0/3、
  自选篡改恰 1 行 FAIL、下一批 51/152）。

`stage: goal | plan_id: PLAN-1251 | plan_revision: r1 | round: 2 | from: execution_done | to: execution_done | status: execution_done | outcome: needs_fix | worktree: D:/autostack/.wt/lang-1251/auto-lang | commit: 7d498cbeef5072fb226bd3204e2d54db8512747a | next: work`

2026-12-06，`stage: review | review_scope: final | plan_id: PLAN-1251 | plan_revision: r1 | round: 3 | outcome: pass | reviewed_commit: 3020b6ef79695e6a37a6b7c67f207c1711091210 | base_commit: 8220657f1ae131c3ba23a18aca32b0e3103ab52a | worktree_path: D:/autostack/.wt/lang-1251/auto-lang | branch: plan-1251-dev | next: merge`。

- 八项原发现全部关闭，逐项有证据（复审重跑了首轮的探针：同一输入在 `3020b6ef79` 上成功预期判 FAIL、error 预期判 PASS）。
- 复核自行重跑：Aunix 最终包 91 = 88 / 0 / 3（8.77s，无残留）；另一处实施者未做过的篡改（多文件行的 AV 出口 42→43）恰 1 行 FAIL；
  `linux_lang.rs` 去空白后哈希与 `7d498cbeef` 相同；`_prepare_language_corpus` 无参数遮蔽；a2x 请求形状与 `package_closure` 一致。
- **新增 should-fix（非阻塞）**：结果帧的十六进制合法但字节非 UTF-8 时，判定器抛 `UnicodeDecodeError` 使整次调用中止；原生读取器为无观测。
  当前不可达（nonce 只存在于链接镜像，运行时只发合法 UTF-8），且失败形态是整门红而非误绿。已按复审方案修复：解码失败记为坏帧并加用例（`0004de91a4`）。
- **门禁证据复用**：`7d498cbeef` 的 Windows 六组证据对 `3020b6ef79` 成立（理由见上）；`infra-fixed` 已在最终修订重跑。
- **合入须做**：计划文件与收据绑定 `0004de91a4`；归档计划使规范内的 `archive/` 链接解析。

`stage: goal | plan_id: PLAN-1251 | plan_revision: r1 | round: 4 | from: execution_done | to: reviewed | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1251/auto-lang | commit: 0004de91a4e87afc963bbb54915634f2de3ab741 | reviewed_commit: 3020b6ef79695e6a37a6b7c67f207c1711091210 | landed_guard: 0004de91a4 | next: merge`

2026-12-06，`stage: merge | plan_id: PLAN-1251 | plan_revision: r1 | outcome: pass | delivery_commit: db125949077335122a08dcc8a7f82d29481f5e3d | reviewed_landed_guard: 0004de91a4e87afc963bbb54915634f2de3ab741 | next: archived`。

- **合入**：`plan-1251-dev` 变基到 master `6245829efd`（基面前进 5 个提交，零文件重叠），8 个提交 `1ebbf47c8e…0004de91a4` 的补丁逐一相同；
  master 快进到 `db12594907`。落地规范 `docs/specs/auto-test-case/feature-organized-corpus.md`、`ace-linux-suite.md`、
  `auto-ac/linux-native-platform.md` 与 `supersedes_spec_components` 三项一一对应，内容与分支修订相同。
- **落地冒烟（主检出 `db12594907`）**：`python -B -m unittest scripts.tests.test_fixed_groups` 等待 10s 空闲后执行，111 条 11.9s，
  110 通过，1 条失败 `test_all_is_explicit_language_only`（未改动的主检出同样红，见 T-04）。其余五个 Windows 组沿用 §9 已归因的冻结证据：
  变基只移动提交位置，补丁内容未变。
- **簿记**：`KNOWN-DEBT-AND-RISKS.md` 登记 `D-1251-01`（OPEN），`D-1181-01` 记闭包部分关闭、`sched-runtime` 保持 OPEN；
  `docs/design/testing/ace-feature-organized-autodown-corpus.md` §7 本批改记已交付，下一批 `05_calls`+`06_functions`+`09_patterns` 记当前立项。
  两文件在主检出含他人在途改动：债务表以 HEAD 版本制作补丁只暂存本计划的两处改动，设计文档的 §7 为本计划起草时所写、随本次提交。
- **路径对账**：计划与各任务日志中出现的输出路径为 `D:/autostack/plan-artifacts/plan-1251/`（`t01`–`t06`、`t07`）、
  `/home/visus/plan-artifacts/plan-1251/` 与组目录 `D:/autostack/.wt/lang-1251/`。`D:/autostack-build`、其他盘符同名目录、散落的
  `plan1251-*` 均不存在。`--elf-linker` 指向的 `plan-artifacts/plan-1061-replay-20261201/elf-linker` 属 PLAN-1061，未动。
  删除前三处均无符号链接（guard clean；Aunix `find -type l` 为 0），Aunix 无 `av-worker`/`a2x-worker`/`ace_linux_suite` 残留进程。
- **删除**（无具名持有；`D-1251-01`、`D-1181-01` 的余项记在债务表，不依赖原始材料）：

| 位置 | 文件数 | 字节 | 处置 |
|---|---|---|---|
| `D:/autostack/plan-artifacts/plan-1251/`（交付包、Aunix 收据副本、台账、冻结与门禁脚本、日志） | 63841 | 9683842502 | 整目录删除 |
| `D:/autostack/.wt/lang-1251/auto-lang`（含 cargo target 树） | — | 约 43G | `git worktree remove` |
| `D:/autostack/.wt/lang-1251/auto-down`、`auto-ui`（detached 兄弟检出） | — | 约 30M + 134M | `git worktree remove` |
| `/home/visus/plan-artifacts/plan-1251/`（四阶段结果、首批兼容收据、负控输出） | 367 | 359757 | 整目录删除 |

  另删分支 `plan-1251-dev` 与组目录 `.wt/lang-1251`；三仓 `git worktree list`、分支列表与两处 `plan-artifacts` 均已核对无 1251 残留。
  `.retention/policy.json` 的 `deleted_scopes` 追加本计划（交付提交、文件数、字节数、归档计划 SHA-256）。
- **批量回归**：交付编号 1251 不是 10 的倍数，未达具名里程碑，本次不触发 `cargo t all`。

`stage: goal | plan_id: PLAN-1251 | plan_revision: r1 | round: 5 | from: reviewed | to: archived | status: archived | outcome: pass | commit: db125949077335122a08dcc8a7f82d29481f5e3d | next: none`

## 10. 待澄清事项

三项既有 AC 跳过能否解除、四项原生 AC 专项是否还有已声明却缺检查的跨端义务，由 work 阶段按原合同核对，随 T-03 给出证据。下一批分组和是否拆包依据 T-05 的数据决定。
