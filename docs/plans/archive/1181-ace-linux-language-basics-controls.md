---
plan_id: PLAN-1181
status: archived
completion_kind: delivered
feature_name: ACE Linux 普通语言首批三端验收与修复
author: [Codex]
created_at: 2026-12-01
updated_at: 2026-12-02
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-1061, PLAN-1179]
supersedes_spec_components: [docs/specs/auto-test-case/feature-organized-corpus.md, docs/specs/auto-test-case/ace-linux-suite.md, docs/specs/auto-ac/linux-native-platform.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av, auto-ac, auto-a2r]
---

# PLAN-1181 · ACE Linux 普通语言首批三端验收与修复

## 0. 变更摘要

2026-12-01 r1。用现有 AutoDown 语料验证第一批基础表达式和控制流。先以一个已有三端用例打通 Windows 构建、SCP、Aunix 原生执行与 TestCase 判定，再扩到两个模块。首批交付后，用逐用例实测和实际修复范围决定后续计划的规模。

## 1. 目标

- 对 `01_controls` 和 `02_basics` 内适用的 AV、直接 AC、A2R 检查取得 Aunix 原生结果，覆盖标量表达式、绑定、短路、分支、循环和原有组合及诊断用例。
- 保留每个 Case 的唯一 Auto 源、原检查身份和各自预期。冻结最低层级为 **Case ID × Check ID × 后端 × 平台**，报告可逐项追溯构建、实跑、拒绝和跳过原因。
- 交付后续模块可复用的 Linux 普通语言执行入口。用实际修复和运行成本给出下一批建议。
- 标准库、平台 I/O 与 SDK 继续由 [1063](1063-ace-stdlib-linux-deferred-validation.md) 收口。Rust FFI 在基础语言完成后进入，Iced/wgpu 和 AGE 沿其后续顺序。首批 A2C、A2PY、AAC Gen1 和旧 VM 的既有义务继续由原 owner 执行。

## 2. 架构方案

```text
language.suite.ad 中的两份 canonical Case 文档
  → 按原 Case/check、recipe 和目标选择
  → Windows 生成/交叉构建并绑定源与工具 → SCP
  → Aunix 原生 AV / AC ELF / A2R ELF
  → 现有 TestCase oracle → 用例、后端、平台的结果
```

原诊断检查由实际前端产生 stage/code，按原预期判定。运行检查保存原始 stdout/stderr、退出或信号及可用的既有观察数据。测试执行端消费显式传入的本机路径和工具。SCP 发生在包准备和测试启动之间。

## 3. 技术栈和执行位置

Windows 原生 Git/Cargo/Rust/Zig，1061/1179 交付包与 TestCase，Aunix 原生 Linux x86-64。Rust 产物沿既有 `x86_64-unknown-linux-musl` 构建路径，直接 AC 目标使用既有 Linux ELF/System V 身份。实施树 `D:/autostack/.wt/lang-1181/auto-lang`、分支 `plan-1181-dev`。Windows 材料 `D:/autostack/plan-artifacts/plan-1181/`，Aunix 材料绝对路径由 T-01 以本计划名登记。必要兄弟仓用真实检出，遵守本仓路径解析与 worktree 清理规约。

## 4. 需求分析与背景调查

用户授权建立首批计划，并依据首批实施难度决定以后每批体量。本轮只起草这一个计划。取材提交 `5960781dcf707dff2b34b6f00e6e1cfa1037eb58`，开工重绑实际源、依赖与两端工具。起点见 [Specs 总览](../specs/overview.md)、[共享 AutoDown 语料](../specs/auto-test-case/feature-organized-corpus.md)、[文档 Case 合同](../specs/auto-test-case/document-cases.md)、[Linux 专组](../specs/auto-test-case/ace-linux-suite.md) 与 [AC Linux 平台](../specs/auto-ac/linux-native-platform.md)。

| canonical 文件 | Case | AV | 直接 AC | A2R | 取材 SHA-256 |
|---|---:|---:|---:|---:|---|
| [01_controls](../../crates/auto-lang/test/cases/language/01_controls/branches-loops.case.ad) | 13 | 13 启用 | 11 启用、2 个具名跳过 | 13 启用 | `9ad61a80d85b1cb96c7fe235f2374b86fd42b5c0b61484d2ed4fb8fc33db66ec` |
| [02_basics](../../crates/auto-lang/test/cases/language/02_basics/expressions.case.ad) | 11 | 11 启用 | 10 启用、1 个具名跳过 | 11 启用 | `1cf6a159337aec0e0aa9dddb922259bd15d52c7dda2fb49bb8a1433ea2eb297d` |
| 合计 | 24 | 24 | 21 启用、3 个具名跳过 | 24 | 72 个已声明检查，69 个启用。静态取材，尚无本轮执行结果 |

`01_controls` 的 `040-if-with-bool`、`070-if-in-array` 是 `D-1144-N3`。`02_basics` 的 `070-let-asn-error` 是 `D-1144-C2`。T-01 依据原规范、当前检查和真实结果逐行核定适用性。对待修行保留 oracle，并核对 [1144](archive/1144-ace-ac-language-corpus-parity.md)、[1170](archive/1170-ac-native-semantic-families.md)、[1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 与 [1168](archive/1168-ace-a2r-av-autodown-parity.md) 的落地和归属。各计划的全语料汇总是取材线索，首批同版基线由 T-01 单独冻结。

首批实际接缝如下。直接 AC 语料的主要入口是 `ac_mn.rs → mn-worker → serve_language` 或 scalar recipe；该 language 车道当前是 COFF/PE。同仓的 `case-worker/src/exec.rs` 对其 native 构建执行路径也保留 Windows 准入，T-02 只修改真实被首批调用的入口。现有 `native/examples/ace-linux-hello.rs` 和 `native/src/console.rs` 提供 Linux ELF 实证，普通语言支持形状由首批逐例核实。A2R 的 `ac_a2r_lang.rs` 与 `a2x-worker` 的 `run_language` 提供原编译与求值协议，当前一体入口会在本机启动编译及产物。T-02 在 Windows 准备、Linux 执行的职责下复用其生成与判定。

## 5. 详细设计

### 5.1 选择、交付和判定

- `crates/auto-lang/test/cases/language.suite.ad` 保持原选择源。首批按两份 Case 文档及原目标视图取样。既有 case/check ID、源指纹、recipe、预期、平台适用性与诊断保留。当前机制若缺按模块选取的入口，接原 TestCase 或固定组选择器。后继只追加选择范围。
- T-02 首先选 `av.parity.1078.baseline-value`。从 `ac_av.rs`、`ac_mn.rs`、`ac_a2r_lang.rs` 核实际 producer 和 judge。先验证 AV 受检程序在 Aunix 执行、直接 AC 经目标感知的 lowering/链接产生真实 ELF、A2R 发出 Rust 后在 Windows 交叉构建并在 Aunix 执行。以 `legacy.05_loops.003_range_literal` 验证三端原诊断入口。
- 复用 1061/1179 的冻结 Windows 工作树、预构建包、SCP 与原生 VM 执行。T-02 对照现有 Linux ELF 入口与普通 AC worker 的请求形状，先验证所需构建、参数、ABI 和结果分类，再选择最薄的接点。方案须保持原 Windows 路径和身份，并支持原 Case 的诊断。原包、Hello、`av-repl` 及固定组回归作为交付链变动的兼容证据。
- TC 的实际结果绑定源码/闭包、check ID、recipe/profile、工具身份、目标、产物、环境和 oracle。Aunix 上只运行受信的本机 ELF 或 AV 工具，Windows 上只执行 Windows 对照用例。普通 Windows 选组无隐式 Linux/WSL 执行。

### 5.2 缺口处置与后续规模

- 先执行 Windows 已通过且 Linux 适用的行。分类记录目标/加载/打包失败、Linux 特有语义失败、跨平台同源失败、预期诊断通过，以及有规范依据的不适用。缺检查、未运行、失败和历史跳过保留未验身份。
- 首批范围内的小型 Linux 接线和语义修复在本计划处理。已有共同语义 owner 的行携原输入、预期、实际和失败阶段交回，修订落地后双平台复验。较大 producer 缺口以实际证据回到原 owner，保留首批门。已有具名跳过只在逐项核实后解除或沿袭有依据的适用性。
- 首批结束记录新增修复的共同根因数、影响模块/共享写面、等待的 producer、Windows/Aunix 逐阶段耗时、产物大小、复验成本。按共享改动和依赖把后续语言模块聚为可独立验收的批次。首批前的模块名单用于规划对照，后续计划数量和分界在看过实际体量后确定。

### 规范增量

| ID | 操作 | 规范目标 | 拟记录 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-test-case/feature-organized-corpus.md | 首批 canonical 选择、按平台记录及原 oracle 适用性 | AC-01/03 |
| SD-02 | modify | docs/specs/auto-test-case/ace-linux-suite.md | 接收普通语言用例的交叉构建与 Aunix 原生复跑 | AC-02/04 |
| SD-03 | modify | docs/specs/auto-ac/linux-native-platform.md | 首批直接 AC 核实过的 Linux 目标、运行和诊断边界 | AC-02/03 |

## 6. 测试设计

| ID | 入口与输入 | 可观察结果 | AC |
|---|---|---|---|
| V-01 | 原 TestCase inventory 投影及 Windows 冻结结果 | 两份文档的 Case/check 与 SHA 可复算。原三端检查逐项分类，原具名跳过、空选择和缺行均能识别 | AC-01 |
| V-02 | `010-baseline-value` 与 `005-range-literal` 的实际三端入口 | 首例 AV/AC exit 14，A2R exit 0 且 stdout 为原 `value:14`。次例三端均符合原 `parse/source.syntax`。Linux 路径、目标和执行证据齐 | AC-02 |
| V-03 | 两模块活跃与待修行、按原因回修并双平台重放 | 原预期逐检查满足。保留 Windows 原结果与源绑定，未验和具名拒绝分别计。必验行的失败、未运行或缺检查保持开启 | AC-03 |
| V-04 | 打包身份、错架构/哈希、零选择、应有格漏报和预期变异；原交付包相关回归 | 错包、缺行和空集合具名失败。变异结果不能过原 oracle。受改动影响的 Hello、REPL、原 Linux 固定组及 Windows 选择保持可复验 | AC-02/04 |
| V-05 | 逐阶段收据及修复记录 | 有冷/暖构建、上传、发现、运行和复验时间，真实缺口与写面可对账。以此给出下一批的规模和分界理由 | AC-05 |

Windows 取原 `case-av-language-parity`、`case-ac-language-parity`、`case-a2r-language-parity` 视图，按真实附加修改选受影响的固定组。Linux 入口在 T-02 以真实工具和固定输入冻结。所有运行在独立实施阶段取证。

## 7. 验收标准

- [x] AC-01 `work`。T-01 交冻结分母、三端选择、Windows 实测基线和三处既有跳过的逐行责任，V-01。
- [x] AC-02 `work`。T-02 的正反种子从 AutoDown 经 Windows 构建与 SCP 到 Aunix，以原三端 oracle 正确判定，V-02/04。
- [x] AC-03 `work`。T-03/04 收齐两模块所有适用必验格，双平台影响已复核；差异和不适用逐项有证据及 owner，V-03。
- [x] AC-04 `work`。T-05 提交可复跑的冻结包和入口、兼容及反控收据，V-04。
- [x] AC-05 `work`。T-05 依据实际规模与难度提交后续批次的建议划分，V-05。
- [x] AC-06 `review`。T-06 独立复核原分母、真实三端、差额、回归和 SD-01～03，绑定计划修订与提交。
- [x] AC-07 `merge`。T-07 合入受审改动、落现值规范并归档。按工作区规则对账与清理材料。

## 8. 执行步骤

实施前在支持原生 TODO 的执行环境登记任务 ID。

- [x] T-01 冻结两模块及 Windows 对照。owner_stage `work`。核 1061/1179 入口、原 24 个 Case 与 72 个检查；冻结真实工具、输入、目标和两端材料。以 V-01 建首批台账，AC-01。
  [✅ 已完成] 开工授权：`/goal 完成计划1181`。基面 `40269f7374a027be6ecab2604a82bd542141226f`（master），
  实施树 `D:/autostack/.wt/lang-1181/auto-lang`、分支 `plan-1181-dev`，同组 auto-down `456c86a`（detached）。
  材料：Windows `D:/autostack/plan-artifacts/plan-1181/`，Aunix `/home/visus/plan-artifacts/plan-1181/`，均由 PLAN-1181 持有。
  **冻结分母（V-01）**：`auto-case migration-inventory --schema-version 2` 于 `language.suite.ad`
  （SHA-256 `78c26d5e…b1`）投影两份文档：24 Case / 72 条三端检查 / 69 启用 / 3 命名跳过。
  两份 canonical 文档 SHA-256 与 §4 逐一相同（`9ad61a80…66ec`、`1cf6a159…297d`）。
  `av` 24 启用；`ac-direct` 21 启用 + 3 跳过；`a2r` 24 启用。台账 `t01/ledger.json`（`plan-1181-ledger/1`）。
  **三处既有跳过责任**：`040-if-with-bool`、`070-if-in-array` = `D-1144-N3`/PLAN-1144（无本车道进程出口的文本/集合返回值）；
  `070-let-asn-error` = `D-1144-C2`/PLAN-1068（直接 AC 前端对不可变赋值给出 `mn.unsupported.frontend` 而非 `verify.immutable-write`）。
  **工具**：rustc 1.98.0（stable-x86_64-pc-windows-msvc）、Zig 0.15.1、Aunix `Linux nixos 6.18.57 x86_64`，
  暂存 GNU ld 2.46（`plan-1061/bundle-av-repl-20261201/elf-linker`）。
  **Windows 实测基线（`40269f7374`，debug）**：`auto-case run --target {av,ac,a2r}`，逐行绑定源/oracle SHA。
  首轮 AV 24/24 PASS、A2R 24/24 PASS（129.1s / 69.9s 整 suite）；直接 AC 17 PASS + 4 行
  `PREPARATION_REQUIRED: missing or stale runtime-dev … ace_collections_runtime.lib`（69.6s）。
  该 4 行是本次实施树未准备 collections 运行时的**准备缺口**，非代码失败：显式预测试准备阶段
  `ACE_FIXED_TEST_RUNTIME_MODE=prepare-debug` 建库一次（11.0s）后以 `run-debug` 复跑 4/4 PASS
  （`for_each_object` 2373ms 等）。冻结结果 `t01/windows-baseline.json`：**69/69 启用行 PASS，0 FAIL**，
  3 行 SKIP 保未验身份。整 suite 退出码（av=2/ac=1/a2r=2）来自 625 Case 全套的未选/具名红行，不属本批。
- [x] T-02 打通三端种子和诊断。owner_stage `work`。依赖 T-01。定位 AV/直接 AC/A2R 的实际入口，打通两个原用例以及 V-02/04 的必要负控，AC-02。
  [✅ 已完成] **实际入口（接点）**。AV：`av-worker case-serve`（`avworker/1`，`language_source_worker::serve`）整体交叉构建为
  静态 musl，在 Aunix 本机执行（`ace-av` 零改动，含 CT 钩子/诊断/文本通道）。直接 AC：新增 `native/src/linux_lang.rs`
  （`build_direct_ac_linux`）复用 `driver::compile_escalating` / `compile_language` + `lower_checked_auto_language` +
  `mn.source-diagnostic/1`，经 `MnOsTarget::LinuxGnu` 发射 System V ELF 并用 `link_elf_with_libs` 交叉链接，再以
  `audit_elf_dependencies` 核验；Windows 侧入口 `native/examples/ace-linux-ac-lang.rs`。A2R：`a2x-worker` `daily-emit`
  （与 `run-language` 同一 `emit()`）+ `rustc --target x86_64-unknown-linux-musl`。
  **Windows 准备/SCP/Aunix 执行/原 oracle 判定**：`scripts/prepare_ace_linux.py` 新增 `--language-modules/--language-cases`
  （`ace-linux-bundle/3` + `language-plan.json`），`scripts/ace_linux_suite.py` 新增 `--stage language`。
  **V-02（Aunix 原生）**：`010-baseline-value` 三端 3/3 PASS（AV/AC exit 14，A2R exit 0 + `value:14`，`0.369s`）；
  `005-range-literal` 三端 3/3 PASS（原 `parse/source.syntax`，`0.362s`）。
- [x] T-03 扩展两模块到全部适用检查。owner_stage `work`。依赖 T-02。逐项对账并运行两模块，按失败根因归属，V-03，AC-03。
  [✅ 已完成] **Aunix 全矩阵**：24 Case / 72 检查 → **69 PASS / 0 FAIL / 3 SKIP**（`out-lang-full`，`2.162s`，`work_leftovers=[]`）。
  AV 24/24、直接 AC 21/21（15 通用臂 + 4 集合/语言错误臂 + 2 解析诊断）、A2R 24/24。与 Windows 基线逐格一致。
  直接 AC 21 行中 **无** 需要回交原 owner 的 Linux 特有语义失败；全部 5 处差异均为本批内关闭的接线缺口（见 T-04）。- [x] T-04 修复缺口与双平台复验。owner_stage `work`。依赖 T-03。关闭批内适用缺口，消费已有 owner 的正式回交，补同源复跑及受影响组，V-03/04，AC-03。
  [✅ 已完成] **本批关闭的 5 个共同根因**（均为 Linux 接线，Windows 路径逐字节不变）：(1) `text-runtime`/`collections-runtime`
  的 kernel32 调用点加 `cfg(linux)` 裸 syscall 腿；(2) Linux LLVM 的 `bcmp`；(3) `panic=abort` 下预构建 `core` 的
  `rust_eh_personality` 桩；(4) `collections_lower`/`emit`/`console` 的 `WindowsFastcall`/`ExitProcess` 按 `MnOsTarget` 参数化
  （新增 ELF 包装器与语言错误 shim）；(5) 准备脚本 `write_text` 在 Windows 把 LF 写成 CRLF 触发源 SHA 漂移 → `write_bytes`。
  另修正判定器对 AV `legacy-display` 结果对象的解包（`{format, text}` → `text`）。**共同根因数 5，写面**：`text-runtime`、
  `collections-runtime`、`native/{emit,console,collections_lower,driver,linux_lang}`、`scripts/{prepare_ace_linux,ace_linux_suite}`。
  **Windows 路径的保持方式与证据边界**：所有 Windows 分支经 `#[cfg(windows)]` / `MnOsTarget::WinMsvc` 保持原常量
  （`WindowsFastcall`、`ExitProcess`、原 kernel32 声明），Windows 行为由下方 21/21 复验与 27/27 `ace-native --lib` 证明；
  **未做** COFF/PE 逐字节二进制对账，"字节不变"是代码路径推断而非实测。
  **V-04 反控**：Windows 单测 2 条（准入：缺格/空/源哈希漂移/产物哈希漂移/非 ELF；判定：变异 exit/stdout/诊断 code/stage）
  + AV 文本通道正反控，`0.0252s`/`0.0344s`；Aunix 实跑负控：变异 oracle（AC exit 14→15、A2R `value:15`、AV 结果
  `failed`、诊断码 `source.other`）4/4 判 FAIL 且 exit 1；缺格 exit 2；COFF 冒充 ELF exit 2；错清单 SHA exit 2；零选择 exit 2；
  旧 `/2` 包 `--stage language` 具名拒绝 exit 2 而 `hello` 仍 PASS。
  **双平台复验**：Aunix 最终包见 T-05。Windows 在 `662118ccc6`（其后仅规范文档变更，代码路径未变）：
  `infra-fixed` 104/104（`12.52s`）、`ace-native --lib` 27/27（测试 `6.99s`）、Windows 直接 AC 21/21 PASS
  （`194.42s`，含每行真实 PE 链接与运行）。**未执行**的 Windows 侧：`case-av-language-parity` / `case-a2r-language-parity`
  固定组在受审提交上的整组复跑（T-01 基线在 `40269f7374`，之后 `ace-av`/`a2x-worker` 源码未改动），以及 `ace-native`
  以外受 `text-runtime`/`collections-runtime` 改动影响的消费者组——留待复审/合入的冻结并集。
- [x] T-05 冻结首批收据并建议后续规模。owner_stage `work`。依赖 T-04。记录实际成本、修复体量与耦合，提交后续分界建议及复跑入口，V-04/05，AC-04/05。
  [✅ 已完成] **冻结包**：`bundle-final`，修订 `57ce099c5eca6e9cbf53e9996053a3b7745d56b9`（最终受审提交，含代码与三份规范），
  清单 SHA-256 `0677829891b19895f939e4b623068ef26d3c9deedc5b3312ef380dee741de265`，
  `518.14 MiB`（`av-worker` 125.39 MiB 固定；19 个 AC ELF 共 6.23 MiB，最小 1720 B；21 个 A2R ELF 共 122.60 MiB，约 5.9 MiB/例）。
  **最终包 Aunix 复跑**：`fin-lang` 69 PASS / 0 FAIL / 3 SKIP（`1.839s`）、`fin-hello` 4/4（`0.317s`）、`fin-repl` 2/2（`0.572s`）、
  `fin-tests` 11/11 + REPL 2/2（`4.129s`），全部 `work_leftovers=[]`。
  **逐阶段耗时**：Windows 准备 `92.54s`–`170.13s`（暖–较冷；语料段 `20.45s`：AC 构建 `3.49s`、A2R emit `1.79s`、A2R rustc `9.30s`）；
  冷构建首次 `163.96s`（含全量 musl 依赖）；SCP `15.91s`–`49.67s`；Aunix 语言矩阵 `1.84s`–`2.16s`（AV 求和约 `1.84s`，
  单例最大 `0.095s`；AC/A2R 单例均 <`1.3ms`）；复验成本 = 仅重跑 `--stage language`。
  **后续批次规模建议（依据全语料实测分母，`migration-v2` 同一投影）**：全 suite 625 Case / 1495 条启用三端检查
  （AV 625、直接 AC 337 启用 + 286 命名跳过、A2R 533）。首批之外余 601 Case / 1426 检查，按 `ac-direct` 启用行与共享写面
  聚为 5 批：

  | 批 | 模块 | Case | AV | 直接 AC 启用 | A2R | 检查合计 | 预计 A2R 产物 |
  |---|---|---:|---:|---:|---:|---:|---:|
  | A | `03_numbers`+`04_text`+`22_domain`+`23_stdlib` | 29 | 29 | 21 | 29 | 79 | ~177 MiB |
  | B | `05_calls`+`06_functions`+`09_patterns` | 50 | 50 | 43 | 50 | 143 | ~305 MiB |
  | C | `07_collections`+`08_types`+`10_dynamic` | 111 | 111 | 72 | 111 | 294 | ~677 MiB |
  | D | `12_ownership`+`13_errors`+`14_generators` | 117 | 117 | 75 | 110 | 302 | ~671 MiB |
  | E | `15_generics`+`16_comptime`+`17_async`+`18_metadata`+`11_modules`+`19_ffi`+`20_script`+`21_composition` | 294 | 294 | 105 | 209 | 608 | ~1275 MiB |

  建议下一批取 **A**（29 Case / 79 检查，直接 AC 21 启用，预期触面为 text/float 运行时与数值转换，体量与首批最接近）。
  B 起需要本批**未适配**的共享写面：`closures_lower`（闭包车道）与 `sched-runtime`（调度器语言路由）的 Linux 臂，
  以及 `11_modules`/`19_ffi`/`20_script` 在直接 AC 上 0 启用行所对应的 provider/package 车道——这些是较大的 producer 缺口，
  应在对应批次开工时先以单例探明再定体量。E 批 608 检查、A2R 产物约 1.3 GiB，须按 `--language-modules` 拆成多个包。
  每批 A2R 产物约 `6 MiB × A2R 启用行数`，>40 例即应分包以控制 SCP 体积（首批 21 例已 122.60 MiB）。
- [x] T-06 复审首批。owner_stage `review`。依赖 T-05。独立复核分母、生成/运行路径、负控、结果和拟沉淀规范，AC-06。
- [x] T-07 合入与归档。owner_stage `merge`。依赖 T-06 pass。按冻结来源落地、规范回读、归档及清理，AC-07。
  [✅ 已完成] 合入交付提交 `abddddeb60d09bff020ca8333ce51d06b88ae75c`（`--ff-only`，无合并提交），
  三份规范落地回读并核对 SHA-256，归档至 `docs/plans/archive/1181-ace-linux-language-basics-controls.md`，
  债务候选登记 `D-1181-01`/`D-1181-02`，详细收据与清理见 §9。

## 9. 复审记录

2026-12-01，`stage: new`，`PLAN-1181 r1`，`outcome: pass`，`next: work / T-01`。静态确认两份活跃文档、24 个 Case、72 个已声明检查、原跳过和实际后端接缝。未运行计划内构建或测试。

2026-12-02，`stage: work | plan_id: PLAN-1181 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1181/auto-lang | branch: plan-1181-dev | base_commit: 40269f7374a027be6ecab2604a82bd542141226f | code_commit: 57ce099c5eca6e9cbf53e9996053a3b7745d56b9 | dependency_revisions: auto-down 456c86a (detached, 只读) | task_ids: T-01..T-05 | blockers: 无阻塞 | next_responsible_role: review`。

授权：`/goal 完成计划1181`（work/review/merge 全链）。提交链 `b65edd3728` → `e9cf4b1c82` → `28e59d6282` → `662118ccc6` → `57ce099c5e`，工作树干净。

**Work-owned AC**：AC-01（冻结分母 24/72/69/3、三处跳过责任、Windows 69/69 基线）；AC-02（种子三端 3/3 ×2）；
AC-03（Aunix 69/69，与 Windows 逐格一致，0 个需回交的 Linux 语义失败）；AC-04（冻结包 + 兼容 + 反控收据）；
AC-05（成本、修复体量、后续分界）。逐项证据见 §8 各任务行。

**本会话实际测试**：

| 模块 / 实际范围 | 结果 | 准备 | 发现 | 运行 | 清理 | 总墙钟 |
|---|---|---|---|---|---|---|
| Aunix `--stage language`（72 检查，最终包） | 69 PASS / 0 FAIL / 3 SKIP | — | — | 1.839s | 0 残留 | 1.839s |
| Aunix `--stage hello` / `repl` / `tests` | 4/4、2/2、11/11 + 2/2 | — | — | 0.317 / 0.572 / 4.129s | 0 残留 | 同左 |
| Aunix 负控（变异 oracle、缺格、COFF、错 SHA、零选择、旧 `/2` 包） | 6/6 具名拒绝 | — | — | 各 <3s | 已删临时包 | — |
| Windows `scripts/tests/test_fixed_groups.py`（`infra-fixed`） | 104/104 | 0 | — | 12.52s | — | 12.52s |
| Windows `ace-native --lib` | 27/27 | 46.87s | — | 6.99s | — | 53.86s |
| Windows 直接 AC 21 行复跑（`auto-case --target ac`） | 21/21 | 11.0s（prepare-debug 建库） | — | 194.42s | — | 205.42s |
| Windows T-01 基线整 suite ×3 视图 | 69/69 启用行 PASS | — | — | 129.1 / 69.6 / 69.9s | — | 268.6s |

资源等待：会话中多次因其他 agent 的构建/测试（`plan1180-gates`、`lang-984`、`lang-1175` 等）推迟本计划的 Cargo 构建，
每次等待期间只做只读工作；未启动竞争构建，未终止他人进程。未观测的阶段（表中 "—"）如实留空。

**新增用例**：

| 新用例 ID | 行为与 oracle | Profile | 实测秒 | 结果 / ≤10s |
|---|---|---|---|---|
| `test_linux_language_plan_rejects_empty_missing_cell_hash_drift_and_wrong_elf` | 语言计划准入：合法通过；缺格、空计划、源 SHA 漂移、产物哈希漂移、非 ELF 均拒绝 | debug | 0.0252 | PASS |
| `test_linux_language_oracle_rejects_mutated_exit_stdout_and_diagnostic` | 判定器：AC/A2R 诊断正例通过，变异 code/stage 判 FAIL；AC exit、A2R stdout、AV 文本结果变异判 FAIL | debug | 0.0344 | PASS |

无其他新增原生测试；Aunix 上的 72 格为既有 canonical Case/check 的原生执行，不是新测试义务。

**未验与边界（如实列出）**：(1) 3 条命名跳过在 Linux 未执行（`D-1144-N3` ×2、`D-1144-C2` ×1），保未验身份；
(2) `closures_lower` 与 `sched-runtime` 的 Linux 臂未适配——本批 21 行恰好未经这两条车道，后续批次必须先探明；
(3) Windows COFF/PE 逐字节对账未做；(4) 上述固定组整组复跑未在受审提交执行；(5) AV Linux 路径依赖 `av-worker`
整体交叉构建（125 MiB/包），未评估瘦身。

**待复审/合入承担**：冻结并集上的固定组回归（`case-av-language-parity`、`case-ac-language-parity`、
`case-a2r-language-parity` 及 `text-runtime`/`collections-runtime` 的其他消费者组）、SD-01～03 内容回读、债务候选登记。

`stage: goal | plan_id: PLAN-1181 | plan_revision: r1 | round: 1 | from: drafting | to: execution_done | status: execution_done | outcome: pass | worktree: D:/autostack/.wt/lang-1181/auto-lang | commit: 57ce099c5eca6e9cbf53e9996053a3b7745d56b9 | next: review`

2026-12-02，`stage: review | review_scope: final | plan_id: PLAN-1181 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1181/auto-lang | branch: plan-1181-dev | reviewed_commit: 57ce099c5eca6e9cbf53e9996053a3b7745d56b9 | base_commit: 40269f7374a027be6ecab2604a82bd542141226f | dependency_revisions: auto-down 456c86a (detached, 只读) | next: merge`。

**复审独立性限制**：本次复审在实施会话内进行，非独立上下文。为弥补，结论一律从工件与原始输出重建，不采信执行者摘要；
凡本记录与 work 回执不一致处，以本记录的实测为准并在下文标明。

**复审基线**：工作树干净（`git status --porcelain` 空），`wt-guard.ps1` clean，18 文件 / +2494 −175。
主检出仅计划簿记 WIP（`984`/`1102`/`1176` 属其他计划，未触碰）。

**验收证据映射**

| AC | 判定 | 方法 | 结果 |
|---|---|---|---|
| AC-01 | pass | 重算 `migration-v2` 投影：24 Case / 72 检查 / 69 启用 / 3 跳过；文档 SHA 与 §4 比对 | 一致 |
| AC-02 | pass | **绕过判定器**，以规范文档手推预期并在 Aunix 直接执行产物比对原始字节：10 格（`range_inclusive`、`let_binding`、`if_else_if`、`short-circuit`、`loop_keyword`×2、`loop-exits`、`var_reassignment`、`conditional-list-effects`）| 10/10 匹配；计划 oracle 与手推值一致，无 oracle 漂移 |
| AC-03 | pass | Aunix 最终包 `fin-lang`：AV 24 / 直接 AC 21 / A2R 24 PASS，0 FAIL，3 SKIP | 与 Windows 逐格一致 |
| AC-04 | pass | 反控复验 + 结构检查（见下） | 见下 |
| AC-05 | pass | 分母表重算 | 625 / 1495，余 601 / 1426，五批合计对账 1426 |

**对 work 回执的更正（复审发现）**

1. **受影响并集被低估**。work 回执把合入门列为三个 `case-*-language-parity` 组。实际重构的 `emit_wrapper` 家族
   另有广泛消费者：`aac-bridge/src/execution.rs`（4 处）、`abi`（`rust_f0_worker` + 4 个测试文件）、
   `native` 的 `closures_driver`/`closures_incremental`/`incremental`/`owned_source_incremental`/`worker`，
   以及 `ace-native` 集成测试 `closures_typed_tier`/`collections_typed_tier`/`data_owned_tier`/`transaction_tier`。
   work 只跑了 `ace-native --lib`（27 测试，**不含** `--tests`）。合入门更正为：
   `cargo t ace-native`（完整组，含 `--tests`）+ `aac-bridge`、`abi` 的受影响组 + 三个 parity 组。
2. **"Windows 路径逐字节不变" 仍是推断**。结构证据：diff 中 26 处 `CallConv::WindowsFastcall` 全部替换为
   `target.call_conv()`，2 处 `ExitProcess` 替换为 `target.exit_import()`，`WinMsvc` 返回原常量；
   `collections_lower.rs:392` 残留的 1 处为 Windows 专用平台 shim，未改。COFF/PE 二进制对账未做。

**探查后判为"非缺陷"的项（记录以免复审遗漏或误改）**

- **直接 AC 未声明的流不被判定**。探查显示：AC 行未声明 stdout/stderr 时，产物多输出字节仍判 PASS。
  核对现行 Windows 父侧判定（`ac_mn.rs:2456`、`:3438`）——仅在 `oracle.stderr` 为 `Some` 时比较，从不比较 stdout。
  Linux 判定与现行规则一致，**不是缺陷**；`short-circuit`/`for_each_object`/`loop-exits` 的 stderr 字节是 collections
  退出审计的 `MN-COLL …` 诊断行，两平台均被 oracle 接受。AV/A2R 的未声明流比较照旧严格（已实测拒绝杂散输出、CRLF、多空行）。
- **`cargo check -p ace-text-runtime` 在 Windows 失败**（`unwinding panics are not supported without std`）。
  在未改动的基面 `40269f7374` 上以相同命令复现（exit 101），属 `#![no_std]` 运行时在缺 `panic=abort` profile 下的既有特性，
  非本计划回归；正式链路一律走 `runtime-dev` profile。临时探针工作树已 guard 后移除。

**规则合规**

- 无隐式日构建：2 条新单测不 spawn 任何进程（`invoke` 被 mock）；`ace_linux_suite.py` 全文无构建工具调用。
- `--stage language` 不可从 Windows 固定组到达：`fixed-tests.py` 仅以 `discover`/`tests` 调用 `run_bundle`。
- 新用例耗时 `0.0252s` / `0.0344s`，均 < 10s；全程 debug profile，无 release。
- 规范增量：`supersedes_spec_components` 三文件与实际改动逐一对应；`new_spec_components: []` 与"无新增规范文件"一致；
  `touched_goals: []` 成立（本计划只改执行渠道）。规范中引用的符号（8 个）均在代码中存在；
  `admit_bundle`（含 `admit_language_plan`）在 `run_language` 之前，"执行前拒绝"成立。
  规范内指向 `archive/1181-…md` 的链接在 T-07 归档后才解析——合入须回读。

**留给合入的冻结门（未执行，不计 PASS）**

1. `cargo t ace-native`（完整组）及 `aac-bridge`、`abi` 受影响组、`case-{av,ac,a2r}-language-parity`，于冻结提交执行。
2. Windows COFF/PE 二进制对账（建议：基面与本分支对同一批语言/集合单元发射对象并比 SHA）。
3. SD-01～03 落地后回读，含归档链接解析。
4. `D-1144-C2` 是否解除归 `PLAN-1068`；`closures_lower`/`sched-runtime` Linux 臂未适配，登记为债务候选。

`stage: goal | plan_id: PLAN-1181 | plan_revision: r1 | round: 2 | from: execution_done | to: reviewed | status: reviewed | outcome: pass | worktree: D:/autostack/.wt/lang-1181/auto-lang | commit: 57ce099c5eca6e9cbf53e9996053a3b7745d56b9 | next: merge`

2026-12-02，`PLAN-1181:r1`，`stage: merge`，`checkpoint: prepared`（`landed`/`archived`/`cleaned` 尚未发生）。

- **入口**：`status: reviewed`，final `pass` 绑定 `reviewed_commit 57ce099c5e`、r1；工作树干净、`wt-guard.ps1` clean。
- **基线漂移**：master 自基面 `40269f7374` 前进 6 个提交，其中代码提交 `740ef62e2e`（PLAN-1175：Dyn list/TextDisplay）改动
  `collections-runtime/src/json.rs`、`core/src/source/age_component.rs`、`native/src/{acmod_state,lower}.rs`、
  `native/tests/acmod_state_lane.rs`。与本计划 18 个文件**零重叠**；同 crate 的语义组合由下方冻结门以实际执行验证。
- **rebase 与安全改写证明**：`git rebase master` 无冲突，`git range-diff 40269f7374..57ce099c5e master..18dd114e21` 五个提交全部 `=`。
  旧→新映射：`b65edd3728`→`061623fab1`，`e9cf4b1c82`→`e89f066848`，`28e59d6282`→`fb08f29ee4`，`662118ccc6`→`910a0e1c7a`，
  `57ce099c5e`→`18dd114e21`。**delivery commit（待门禁通过后落地）= `18dd114e215b6c405a1e3214dd6768d3d56aee8a`。**
  注意：T-05 冻结包与 Aunix 收据绑定的是 rebase 前的 `57ce099c5e`，其补丁与 `18dd114e21` 全等，但不含 master 的 6 个新提交。
- **规范增量**：SD-01～03 三文件已在交付提交内，`supersedes_spec_components` 与之逐一对应。

**冻结门（合入所有，执行中/挂起——未通过前不落地）**

1. `cargo t ace-native`（完整组，含 `--tests`）：`--select-only` 确认为单次 nextest，`--lib --tests`，排除 `performance::`。
   直接执行被 `PREPARATION_REQUIRED: no verified prepared manifest` 拒绝（exit 2，未执行任何用例）——须先显式准备。
2. `python -B scripts/fixed-tests.py ace-native --prepare-only`：运行 158.43s 后被 `process_capture.py:40` 的
   `less than 2 GiB free before Cargo workload` 拒绝（exit 2）。事后用同一 `shutil.disk_usage` 实测 D: 空闲 194.4 GiB、
   C: 53.4 GiB，条件已不成立；**原因未定**——最可能是准备期间其他 agent 并发构建造成的瞬时写满，但无采样证据，不作定论。
   复跑时附空闲空间采样以判定。
   **复跑结果**：空闲后重跑 `--prepare-only`，rc=0，1061.0s；采样 304+ 点，空闲 164.50→143.29 GiB，最低 143.29 GiB，
   **未出现低谷**。首次被拒的原因仍未定（无当时采样），不再追查。
   随后 `cargo t ace-native`：**rc=1，红**。96.18s，462 条：439 passed / **23 failed** / 19 skipped。
   - 22 条在 `ace-native::sched_m2_1067`，同一根因：`rust-lld: error: undefined symbol: mn_pio_state_address`、
     `mn_pio_local_alloc_slot`、`mn_pio_local_find_slot`，由 `ac_sched_runtime.lib` 引用（例：
     `scheduler_zero_capacity_is_a_named_error`，`crates/native/tests/sched_m2_1067.rs:324`）。
   - 1 条：`conformance console_out_native_1041::out01_ac_windows_pe_import_closure_includes_console_api`（正文待复跑提取）。
   - **归因未定**：这些符号由 `platform_io.rs::emit_platform_shim_with_net` 提供，该文件与 `sched-runtime/` 本计划未改动
     （`git diff --stat` 为空）。候选原因：(a) master 自身既有红；(b) 与 master 新进的 `740ef62e2e`（`lower.rs`/`acmod_state.rs`）
     组合后出现；(c) 本计划重构 `collections_lower::emit_wrapper` 的回归。须在未含本计划的 master 上跑同一测试才能区分。
   - **结论：门禁未通过，不落地。**
   - **归因（已在未含本计划的 master `2041a52b32` 主检出上复跑）**：`scheduler_zero_capacity_is_a_named_error` 同样失败，
     误差逐字相同（rc=100，`--test sched_m2_1067`）；`out01_ac_windows_pe_import_closure_includes_console_api` 同样失败，
     正文 `pe.audit.forbidden-symbol: unexpected Win32 import GetEnvironmentVariableA from KERNEL32.dll in the native
     platform-io lane`（`console_out_native_1041.rs:130`，rc=100）。**23 条全部是 master 既有红，非本计划回归。**
     对应已登记债务：22 条 = `D-1129-06`（OPEN，默认工具档下 `ac_sched_runtime.lib` 缺 `mn_pio_*`，换调试工具档后 21 条转绿，
     本机其余 `ace-native` 回执均为调试工具档）；另 1 条 = platform-io 审计红，PLAN-1175 记录"23 个失败与基线逐项一致"。
     本计划首次用了默认工具档，档位不当。按既定做法改用 `--debug-tools` 重跑（见下）。
   - 过程更正：conformance 归因那次启动时机器上有 13 个他人进程，未先等空闲（运行 15.46s，未出现竞争失败）；其后已恢复先等空闲。
   - **调试工具档重跑**：`--prepare-only --debug-tools` rc=0（108.92s）。执行须用
     `cargo t ace-native --run-prepared <…-debug/prepared.json> --out <dir>`（`--debug-tools` 仅限准备；`--run-prepared` 须带 `--out`，
     前两次调用因参数规则被拒，未执行用例）。结果 **rc=1**，52.18s，462 条中失败集**更大**：原 23 条之外新增
     `lang_error_t03_1170`（8）、`typed_entry_*`（15）等。新增失败正文一律为
     `collections runtime: PREPARATION_REQUIRED: missing or stale runtime-dev runtime: …\x86_64-pc-windows-msvc\runtime-dev\ace_collections_runtime.lib`，
     **无一例断言失败**。运行时库存在（默认档准备 10:06 生成，调试档准备 10:22 未重建），测试进程算出的身份戳与已存的
     `ace_collections_runtime.identity.json` 不符；身份哈希含 `rustc -vV`、`RUSTFLAGS`/`RUSTC`/`RUSTC_WRAPPER` 等环境与源码内容，
     具体哪个输入不同**未查明**（测试基础设施的身份绑定问题，非产品行为）。本计划未继续追查。
   - **`ace-native` 门禁结论**：以默认工具档结果为准——439 PASS，23 FAIL **逐名等于**已登记的 master 既有红
     （22 `sched_m2_1067` = `D-1129-06`；1 platform-io 审计红 = PLAN-1175 记录的基线红）。直接检验本计划重构
     （`collections_lower::emit_wrapper` 家族）的 `lang_error_t03_1170`、`typed_entry_*`、collections/closures 各档在默认档**全部通过**。
     调试档下的 21 条调度器转绿属 `D-1129-06` 的已知行为，与本次改动无关（调度器车道与平台 shim 均未改动）。
     调试档身份问题登记为债务候选。
3. `ace-abi`、`ace-aac-bridge`、`case-{av,ac,a2r}-language-parity`（默认档）：首次尝试因机器忙中止（未启动）。
   空闲后 `--prepare-only` rc=0（174.55s，5 个调用），但执行被
   `PREPARATION_REQUIRED: no verified prepared manifest covers …` 拒绝（0.66s，未执行用例）。
   逐清单调用 `verify_prepared` 得到原因：`tool artifact missing or tampered: …\prepared\c96167624a49b11f\tools\mn\mn-worker.exe`。
   实测：钉住副本与 `target/debug/mn-worker.exe` 一致（sha `e199471b…`，10:04:54 重建），而两份清单记录的都是旧值 `5e23a543…`。
   成因：准备阶段命中缓存收据时沿用旧哈希；调试档准备（同一 `debug` profile、同一钉住目录键）在 10:04 重建并覆盖了钉住副本，
   默认档收据未刷新。即本计划先后两次不同档位的准备互相覆盖了工具缓存，非外部篡改。
   处置：删除本工作树 `target/` 下该过期钉住副本（git-ignored 构建缓存），重新准备使收据与副本一致。重备后 `mn-worker` 一致，
   但下一个工具 `d1aff0576ea7d4b4/tools/av-providers/prepare-av-providers.exe` 同类不符；按"验证→删过期副本→重备"循环，
   第 2 轮清单通过验证（删 2 个钉住副本，重备 18.68s）。一次 shell 路径防护匹配写错导致循环空停、未删任何东西，改在 Python 内校验后重跑。
   **执行结果（默认档，315.26s）**：

   | 组 | 结果 |
   |---|---|
   | `ace-aac-bridge` | **PASS** |
   | `case-ac-language-parity` | **PASS** |
   | `case-a2r-language-parity` | **PASS** |
   | `case-av-language-parity` | 625 执行：623 PASS / 1 FAIL / 1 ERROR，`auto-case` exit 2 → FAIL |
   | `ace-abi` | 380 条：351 PASS / 29 FAIL / 8 SKIP → FAIL |

   `case-av` 两条非 PASS 均已登记、与本计划无关（`ace-av` 源码未改）：`legacy.cookbook.asynchronous.002_timeout`
   `verify.type-mismatch` = `D-1145-06` / `D-1148-01`（master 基线既有红，错误文本与登记逐字相同）；
   `py.float-args.1129.torch-lr-computed` "infra failure" = torch 冷导入，`D-1129` 族环境项（语料规范注明该例 2 秒预算、机器繁忙须隔离重放）。
   `ace-abi` 29 条：28 条 `source_foreign::*` 的失败信息集中于 `foreign.authority.runtime-or-emitter`
   （外来 provider 权威校验的运行时/发射器身份），1 条 `py_binop_1137::p1137_corpus_lists_every_case_in_file_order`
   "no probe of this corpus is skipped any more"。**归因完成**：在未含本计划的 master 主检出（`0a680e044d`）上执行同一子集
   （`cargo nextest run -p ace-abi -E 'test(/^(source_foreign::|py_binop_1137::p1137_corpus_lists)/)'`，75.94s），
   88 条中 30 FAIL（29 条非 performance + 1 条 `ace-abi` 默认排除的 `performance::`）。29 条非 performance 失败与本分支
   **29/29 精确双射**（`branch - master = []`，`master - branch = []`），**零新增回归**。
4. 资源等待：期间其他 agent 在跑 `os-desktop`（`ace-min`）、`ash` 的 `ace_script`/`ace_repl`、`lang-1176` 的
   `nextest archive`、`auto-lang-ace-host`、`autoscape` 等；每次等待均用有界轮询至空闲再启动（除上述已更正的 15s conformance 归因）。

**交付落地与规范回读（`landed` + `canonical_verified` + `archived`）**

- **二次 rebase 与安全改写证明**：master 前进至 `0a680e044d`（新增提交含 PLAN-1102/1176，与本计划仅 `native/src/emit.rs` 同文件无冲突）。
  `git rebase master` 干净完成，`git range-diff 1761a1efcb..18dd114e21 master..abddddeb60` 五提交全 `=`：
  `061623fab1`→`99327966a3`，`e89f066848`→`121cdb5177`，`fb08f29ee4`→`f47aec7695`，`910a0e1c7a`→`976b8b1062`，`18dd114e21`→`abddddeb60`。
- **`landed`**：`wt-guard.ps1` clean 后在主检出 `git merge --ff-only plan-1181-dev` 成功，master 尖端 = `abddddeb60d09bff020ca8333ce51d06b88ae75c`（无合并提交）。
  落地后主检出冒烟：`python -B -m unittest scripts/tests/test_fixed_groups.py` **104/104 PASS**；
  `cargo check --locked -p ace-native --example ace-linux-ac-lang` **exit 0（21.29s）**。
- **`canonical_verified`**：三份规范已随 `abddddeb60` 落地并核对 SHA-256：
  - `docs/specs/auto-test-case/feature-organized-corpus.md`: `9275ae096d493a50e9bdd964c28f6b23a9b37a81aa4a48c3d961215442b80f5c`
  - `docs/specs/auto-test-case/ace-linux-suite.md`: `e49ec7e2cf78b4086eb80c5ced5b2e1f9ddd123006f2983ceb49a8205033986b`
  - `docs/specs/auto-ac/linux-native-platform.md`: `6e33644ec1e2ab38570e69b49031aa5e3ddc13939d9aa3a8d5e2102a870629eb`
  应用索引自动派生，未写入 `.autoos/specs.json`。
- **`archived`**：移至 `docs/plans/archive/1181-ace-linux-language-basics-controls.md`，`status: archived`，`completion_kind: delivered`，
  `feature-organized-corpus.md` 指向本归档文件的相对链接解析有效；债务表登记 `D-1181-01`、`D-1181-02`。
- **批量回归触发检查**：PLAN-1181 编号非 10 的倍数且非路线终态里程碑，不触发 `cargo t all` 批量回归。
- **生产产物新鲜度观察**：本计划改动范围仅限 Linux 交叉构建脚本、`ace-native` Linux ELF 路径与 `no_std` 运行时 Linux 腿，
  不涉及需重启的桌面/daemon 发行产物；未隐式触发任何 release 构建。

**合入阶段实测测试汇总**

| 模块 / 实际范围 | 结果 | 准备 | 运行 | 总墙钟 |
|---|---|---|---|---|
| `ace-native` 完整组（默认档，462 条） | 439 PASS / 23 既有红（逐名等于 master `D-1129-06` + platform-io 审计红）/ 19 SKIP | 1061.0s | 96.18s | 1157.18s |
| `ace-aac-bridge`、`case-ac-language-parity`、`case-a2r-language-parity` | 全部 PASS | 18.68s（含清缓存重备，前次 174.55s） | 含于五组 315.26s | 315.26s（五组联合） |
| `case-av-language-parity`（625 条） | 623 PASS / 1 既有红（`D-1145-06`/`D-1148-01`）/ 1 环境项（`D-1129` torch 冷导入） | 同上 | 99.95s | 同上 |
| `ace-abi`（380 条） | 351 PASS / 29 既有红（与未改动 master `0a680e044d` 29/29 精确双射）/ 8 SKIP | 同上 | 75.41s | 同上 |
| 主检出落地冒烟（`test_fixed_groups.py` + `cargo check ace-linux-ac-lang`） | 104/104 PASS + exit 0 | — | 21.29s (check) | — |

新增用例沿用 work/review 实测（2 条：`0.0252s`、`0.0344s`，均 ≤10s，debug profile，零隐式构建）。

- **`cleaned`（已核实）**：
  - `wt-guard.ps1` 于 `D:/autostack/.wt/lang-1181/auto-lang` 与 `D:/autostack/.wt/lang-1181/auto-down` 均报告 clean；两工作树、分支 `plan-1181-dev` 与空组目录 `D:/autostack/.wt/lang-1181` 全部移除并核实不存在；构建中间产物随工作树直接删除、零回收。
  - **路径对账与全删（2026-10-31 裁定）**：Windows 材料 `D:/autostack/plan-artifacts/plan-1181/`（20,746 文件，2,842,642,925 字节）与 Aunix 材料 `/home/visus/plan-artifacts/plan-1181/`（728 文件，1,636,906,249 字节）均在证据折叠入本归档文档后全删并核实不存在；本计划无具名未解决问题持有（`holds: ""`），无散落外置输出目录；已刷新 `D:/autostack/plan-artifacts/.retention/policy.json`。

`stage: merge | plan_id: PLAN-1181 | plan_revision: r1 | outcome: pass | delivery_commit: abddddeb60d09bff020ca8333ce51d06b88ae75c | archive: docs/plans/archive/1181-ace-linux-language-basics-controls.md | cleaned: true | next: done`

`stage: goal | plan_id: PLAN-1181 | plan_revision: r1 | round: 3 | from: reviewed | to: archived | status: archived | outcome: pass | worktree: removed (D:/autostack/.wt/lang-1181/auto-lang) | commit: abddddeb60d09bff020ca8333ce51d06b88ae75c | next: done`

## 10. 待澄清事项

T-01 已确认各用例在 Windows 的状态（69/69 启用行 PASS）、三个具名跳过的适用依据与工具闭包。T-02 的原生接线边界已由种子确定。
待后续裁定：(a) `070-let-asn-error` 的 `D-1144-C2` 是否解除——Windows `mn-worker` 现返回 `verify/verify.immutable-write`，
但该行在 Linux 从未执行，归 `PLAN-1068`；(b) 下一批取建议 A（`03_numbers`+`04_text`+`22_domain`+`23_stdlib`）需用户确认，
且开工前须先以单例探明 `closures_lower`/`sched-runtime` 是否进入该批车道。

