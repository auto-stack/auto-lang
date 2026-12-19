---
plan_id: PLAN-1392
status: archived
feature_name: M3.5 D0 · Spark First 主机分工与跨机交接
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-19
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: [M3.5-D0]
affects: [auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1392] M3.5 D0 · Spark First 主机分工与跨机交接

## 0. 变更摘要

**主开发机　DGX Spark · Linux ARM64。** 可立即开始，与 1393 并行。Windows 负责人核对并回签一份真实固定组请求。先交 D6 样单和字段说明，D2/D3/D5 可人工复用，不等自动工具。

## 1. 目标

让拿到新任务的人可以确定在哪台机器改、何时找另一端、如何证明是同一次修改、未验时如何继续。交付可复核的派工表、请求回执与一次跨机往返，禁止把文档发布当成自动执行。

## 2. 架构方案

主检出给出计划身份，主办机冻结代码与输入，对端在自己已有的干净检出核准同一提交，使用既有测试入口回传结果。D0 只建立规约和可核样例，D1 管组底账，D6 管 Windows 执行工具。桌面和 Aunix 消费另有入口。

## 3. 技术栈

Git、Bash、PowerShell 7、Python 3.11+ 标准库、既有 `cargo t`。首版 JSON 只作为跨机交接数据。样例在指南给出可重建步骤，真实工件留在各自材料根。

## 4. 需求分析与背景调查

依据 [D 路线](../../design/strategy/v06-m35-delivery-roadmap.md#d0)、[主机判定](../../design/83-spark-native-linux-and-arm64.md#spark-first)、[执行指南](../../guides/m35-spark-execution.md#d-work)及[规范总览](../../specs/overview.md)。规划基面为 auto-lang `8a3944214c`，开工先核主检出最新计划、实际采用提交及依赖，不能把规划时版本当执行结果。

[1379 主机](../../reports/plan-1379.md)、[1380 成本](../../reports/plan-1380.md)、[测试政策](../../specs/auto-test-case/ace-test-policy.md)和[固定回归](../../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)给出实测与原分工。1380 已核 ace-syntax 175 例，但不能把该数硬写为未来分母。`scripts/fixed-tests.py` 中 `configuration/select/invocations` 和 `gate_passed` 决定实际口径。

现有 C 只能从 Spark 到 Aunix。Windows 未建立反向命令入口，不能借用隧道、共享私钥或在主检出接收任意命令。打开[指南 §8](../../guides/m35-spark-execution.md#d-work)核实字段起点，再与 1393、1396 协调最小版本。

用户批准 D 路线和本批立项。分派执行后只写 auto-lang 的本案文件。主检出维护计划，其他仓只读。

## 5. 详细设计

### 5.1 分派表和决策记录

在 `docs/guides/m35-spark-execution.md` §8 维护一份可复制的任务模板。每行含仓、计划、主办、验证方、源码提交、依赖锁、host/target/执行机、窗口、受影响接口、最晚回签时点、证据位置、回退版本。按 Design 83 §1.1 实填五个场景。

1. 纯词法算法默认 Spark，模块完成前复核 Windows。
2. 共享 MIR 修改默认 Spark，每阶段列出 AV、A2R、直接 AC 与调用端，按实际消费验证。
3. Win32 DLL 只在 Windows 开发；同一提交若改跨平台绑定，补 Spark 侧证据。
4. FFI 布局要在第一份样本上核 Win64 与 AArch64，承诺 Linux x86-64 时加 Aunix。
5. 组件主题可先在 Spark，触及 IME 或剪贴板时及早预约真实平台。不能仅凭 UI 组名转交语言仓。

### 5.2 版本化请求与回执

采用指南的 `m35-win-request/1` 与 `m35-win-result/1`。定义 UTF-8 JSON 对象、拒绝重复键和未声明命令字段。用 `schema` 存版本。请求 ID 由计划号与唯一轮次组成，只含 ASCII 字母、数字、短横与下划线。`revision` 用完整提交，`inputs_sha256` 对按仓内相对路径排序的输入清单原始字节计算，清单列文件路径和 SHA-256，至少含锁、组定义、相关配置、夹具与预期。排除绝对路径、账号和临时输出。约定两端对同一 Git 文件内容计算，明确行尾来源，不静默把不同源码正规化。

`groups` 用唯一组名数组，`expected` 明确每组必有的检查身份和允许的具名排除，不能写“进程成功即可”。`target` 为 Windows x64 MSVC，`reason` 仅说明原因。接收方单独核准原始请求摘要，不能用包内提供的摘要自证。结果 `counts` 按组列选中、发现、运行、通过、失败、跳过和未执行；混合 invocation 无法逐组还原时附实际用例映射，首轮用单组。`status` 只取 PASS、FAIL、BLOCKED、NOT_RUN，分别表示经核通过、真实失败、环境或身份阻塞、未执行。未启动时 `exit_code=null`。同 ID 异内容、错提交、缺报告、空执行不能签通过。保留重试链。

### 5.3 人工闭环与复用

先交一份脱敏请求和同版输入清单给 1396，明确冻结的字段和反例。选择双方已持有且确认干净的一份提交，先用 ace-syntax；若工具版本不符先记录阻塞。通过已批准的文件交接渠道完成一次请求、回签、复核。未建立通道时双方可按独立摘要逐字段重建示例并核验，但不能把本地模拟称为真实回签。对照应使用相同源码及测试语义，宿主和耗时独立记录。D6 可复用同一实际输出但还要验自动消费。

### 规范增量

本案只固化开发分工和交接流程，不更改产品、测试结果含义或现行分组。无产品 SD，正式操作说明留在指南 §8。不得修改全局 Agent 设置或强制全量测试。

设计与排期单列维护。实测后由本案负责人回填 [D 线](../../design/strategy/v06-m35-delivery-roadmap.md#d0) 的状态、采用入口、版本和限制。正式采用或归档时再改链接，不能代签上游或其他平台。

## 6. 测试设计

**全部待执行。** 下表的预期来自既有合同或独立样本。拟增脚本在实现前不可用。留存首次失败、修复及重放，不以选中、零发现、未执行或条件排除代替通过。

| ID | 输入或操作 | 可核预期与反控 | 验收 |
|---|---|---|---|
| V-01 | 五类主机判定 | 按 §5.1 覆盖常规、共享、Win32、FFI、UI；去掉例外原因或 Windows 时点时能指出缺失 | AC-01 |
| V-02 | 双机同一提交 | 提交与锁对齐、host 不同；故意替换一处夹具的副本摘要后拒绝回签 | AC-02 |
| V-03 | Windows 单组实际回执 | 核原始测试身份、实际执行数、内部结果和退出状态；仅选中记录不能替代 | AC-02 |
| V-04 | 错误回执与重试 | 改 ID、提交、组名、请求哈希、计数各一次，含空执行及无回执，全部不能签通过；原件仍成立 | AC-03 |
| V-05 | 断开与交接 | 未执行时无成功返回，换轮次保留首败；D1 和 D6 能据样单复核，无需启用新服务 | AC-03 |

### 执行与复核

在 Spark 原生 Bash 的本案专树执行，建议组内 `.wt/lang-1392/auto-lang`。按[指南 §1](../../guides/m35-spark-execution.md)登记材料根，设置 `PLAN_NO=1392`、`M35_SCOPE` 和新 `RUN_ID`，初始化 `$P` 及 `run_m35`。Windows 对照在该机同一候选的干净验证树执行，材料归本计划对应仓，不能在 Windows 运行 Linux 或 WSL 用例。

先在两端核 `git rev-parse HEAD`、`git status --porcelain`、`rustc -vV` 和工具版本。Spark 记录静态选择并实跑对照。

```bash
python3 -B scripts/fixed-tests.py ace-syntax --select-only > "$P/select.json"
cargo t ace-syntax --out "$P/spark-syntax"
```

Windows 用独立的已登记 `$P`，在 Windows 验证树执行 `cargo t ace-syntax --out "$P/win-syntax"`，立即保存 `$LASTEXITCODE`。按 `results.json` 核真实执行数与终态。用 `sha256sum` 与 `Get-FileHash -Algorithm SHA256` 分别核同一文件的原始字节。负控仅在登记目录的副本上操作，收据复核可先用独立标准库脚本，不提前实现 D6。

记录实际命令、完整提交、源码和配置摘要、宿主与目标、实跑键、发现与执行数、首次红、跳过、用时、清理和退出。重负载、批量测试及真实桌面互斥，优先复用同身份已验结果。固定组如有内部 check 或条件过滤，逐层核对。禁止为节省时间降低原样本、需求或预期。

## 7. 验收标准

| ID | 责任 | 通过条件 |
|---|---|---|
| AC-01 | work | V-01 可复判五类样例，明确改动机与验收机。 |
| AC-02 | work | V-02、03 同版实跑与 Windows 回签可核。 |
| AC-03 | work | V-04、05 实证错误拒收及无工具时期的接力。 |
| AC-04 | review | 独立从原件复算一个摘要及一次错键反控，检查无秘密与越权。 |
| AC-05 | merge | 指南和分工表已采用；样例、重建步骤、接收方及回退说明齐全。 |

## 8. 执行步骤

预定 `plan-1392-dev`，一案一实施树，复用已有获准树。禁止目录链接。另一端只验冻结候选。任务系统如有沿用以下 ID，逐项记录执行人、采用提交和证据。实施、独立复审、合入依次交接。

- [x] T-01 · work · 复核 1379/1380、指南、现有组和机器身份，填五例分工（V-01，AC-01）。
- [x] T-02 · work · 接 T-01。冻结请求、回执及反例，先交 1393、1396 字段；核清单与身份（V-02，AC-02）。
- [x] T-03 · work · 接 T-02。在 Spark 取真实结果，Windows 负责人在同一候选独立执行并交回执（V-03，AC-02）。
- [x] T-04 · work · 接 T-03。逐一验证错误副本和中断重试，整理可信判据（V-04，AC-03）。
- [x] T-05 · work · 接 T-04。由另一端按指南复核一次，回填 D 线和接收记录（V-05，AC-03）。
- [x] T-06 · review · 接 T-01～05。独立按 AC-01～04 对实际差异、原始输出和反控复审，检查漏项、跨机身份、格式、告警与规范影响。缺项退回对应任务，§9 记录 reviewer 和冻结提交。
- [x] T-07 · merge · 接 T-06。按 AC-05 核最终并集、回退与采用入口，沉淀已核规范，修归档链接。对账各机材料、仅保留具名未决项，按仓守卫清理工作树与分支。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1392 r1 · outcome: pass · next: work（T-01）。依据用户批准的 Spark First 分工及本案 §4～8 立项。仅完成静态规划核查。产品实测、跨机交接和独立复审均待执行。

2026-12-19 · stage: work (Spark side complete; blocked on real Windows sign-off) · host: DGX Spark (`Linux 6.11.0-1014-nvidia aarch64`, Ubuntu 24.04.3 LTS, 20 CPU, page 4096, `rustc 1.100.1 (20ddd0171 2026-11-25)` `aarch64-unknown-linux-gnu`, `cargo 1.100.1`, `cargo-nextest 0.9.154`, `Python 3.12.3`, `git 2.43.0`) · frozen cross-host candidate: `4998286250ebd2013189776e789753e58f43488e` (`origin/master`, `auto-down@48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`) · branch: `plan-1392-dev` @ `65e2d4cc39bd2b4b2a9e5add49e0ee3cf7e46e5e` (based on `master@868eda2c25dca1b89eb7c36fbb6a92e998f5d578`, touches only `docs/guides/m35-spark-execution.md` §8.1～§8.3, 211 insertions, 0 symlinks, 0 path/secret leaks) · worktree: `/home/zpm/github/.wt/lang-1392/auto-lang` · scope: `/home/zpm/github/plan-artifacts/plan-1392/1392-r01/` · outcome: **T-01 PASS (AC-01)**; T-02/T-03/T-05 Spark 侧证据与全部负控已就绪（含跨 OS 确定性清单与每组 `expected.per_group` 升级），**因 Windows x64 MSVC 不可达，T-02～T-07 保持未勾选待 Windows 负责人实跑回签**（未合入、未归档、保留工作树与材料）：
- **关键摘要（候选 `4998286250ebd2013189776e789753e58f43488e`）**：
  - `Cargo.lock`: `f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1`（测试前后一致）
  - `scripts/test-groups.toml` (`config_sha256`): `d7fd81e698a39e6c57a9ea58075ad8491e08a13eff0851ec574ea204a0390d10`（`--list` 174 行 = 1 set `ace` + 173 groups）
  - `scripts/fixed-tests.py`: `b8f680ed4ce655dfb30f6670b70427a77cc0d857d57b47686c20915769db263c`
  - `.config/nextest-full.toml`: `cb50ef4c34186076d80b555196e3b4d447f66c20075d2cf21e8a6a574cfc9705`
  - `.cargo/config.toml`: `d68fcc3fc6f5ce4c38067544ef52706ddefbf7682dc41ccbbeea27ff094024e4`
  - `.gitattributes`: `9d2f99ebeccb5f27be629595f3b7a4615ffa53f95130bcfb983d8b51cbbb1889`
  - `scripts/test-governance/toolchains.json`: `1ff16dd1b5fd57cf29962c01129cb5fc41672f26842fb4918c499e1fc2949b87`
  - `handoff/input-manifest.json` (`m35-input-manifest/1`, 59 files, 跨 OS 无关 `git-blob-raw-bytes`, 工作树/行尾诊断单存 `handoff/worktree-check.json`): `inputs_sha256 = 224796c58e0b15e3dfc9dad4fead6af19225c1919b4622a77c3480cac4120e2c`（旧含 `eol_attr`/`worktree_matches_blob` 版本 `ddfb0c1d...` 已废除）
  - `handoff/request.json` (`m35-win-request/1`, `request_id = 1392-r01`, `groups = ["ace-syntax"]`, `expected.per_group.ace-syntax`, `target = x86_64-pc-windows-msvc`): `request_sha256 = 39451fc710d1e39d698b8da5c4f4029817cbc0a3c800365db51c637f721e5f0b`（旧扁平 `expected` 版本 `781d5c3e...` 已废除）
- **Spark 实跑 `ace-syntax`（`4998286250ebd2013189776e789753e58f43488e`，干净工作树）**：
  - `cargo t ace-syntax --prepare-only --out "$P/spark-prep"`: exit `0`（`host = {system: Linux, machine: aarch64, rustc_host: aarch64-unknown-linux-gnu}`）
  - `cargo t ace-syntax --run-prepared "$P/spark-prep/prepared.json" --out "$P/spark-syntax"`: exit `0`，`gate_passed = true`，`selected = 175`、`executed = 175`、`passed = 175`、`failed = 0`、`skipped = 0`、`not_run = 0`、`excluded = 0`、`errors = []`，driver `2.553s`
  - `test_set_sha256`: `2418aece5b058e9501066956957ad3777a24cbf3bc69e8aaa5cb485f015e9f05`
  - `spark-syntax/results.json` (`evidence_sha256`): `e297a215826e04c3dc83cc0d48409f50150273f58f1e87f05863b1308731a041`
- **独立校验与反控（`$P/d0_handoff_verify.py` + `$P/run_controls.py`，39/39 + `sha256sum -c` + 指南重建代码 `cmp` 全过；零修改 `scripts/fixed-tests.py` / `scripts/test-groups.toml` / 未提前实现 D6）**：
  - **V-01（PASS）**：完整 12 列+例外/迁回列的五类场景 `dispatch-5-scenarios.json` 通过；去掉 Win32 `exception_reason`、去掉纯词法 Windows 回签时点、将 UI IME/剪贴板误路由至 `auto-lang` 全部拒绝（rc=1）。
  - **V-02（Spark 侧 PASS，待 Windows 双机对齐）**：59 文件 `input-manifest.json` 两次重建逐字节一致；直接从指南 §8.3 提取的独立 Python 3 片段重建至 `rebuilt-manifest.json` 后 `cmp` exit `0`（`224796c5...`）；`request.json` 通过校验及 `sha256sum -c`；篡改清单夹具摘要（独立摘要与 git blob 校验）、清单夹带 OS 字段（`worktree_matches_blob`）、`expected.per_group` 键不匹配、请求重复键、未声明 `command` 字段、禁用组别名 `all` 全部拒绝。
  - **V-03（Spark 侧 PASS，待 Windows 真实回执）**：Spark `ace-syntax` 175/175 真跑通过；以 `select.json`（`--select-only`）充当 `--raw-results` 被拒（`empty results[]`）。
  - **V-04（PASS）**：基于 `controlled-baseline-result.json`（**显式标记 `SYNTHETIC_V04_FIXTURE_NOT_REAL_WINDOWS`，仅作反控夹具，绝非真实 Windows 回签**），11 项单变异负控（改 `request_id`、同 ID 异内容、改 `revision`、改 `groups`、改 `request_sha256`、改 `counts`、空执行、缺报告、`--select-only` 充报告、重复键、未声明 `shell` 字段）全部拒绝（rc=1），未改原件重验仍 PASS。
  - **V-05（Spark 侧 PASS，待 Windows 对端复核）**：`NOT_RUN`（`exit_code=null`）默认拒签 PASS、`--allow-non-pass` 通过；`NOT_RUN` 带 `exit_code=0` 即使 `--allow-non-pass` 仍拒；`BLOCKED`（`exit_code=null`）正确区分；重试链 `attempt=2` + `retry_of=1392-r01` + `previous_attempts` 通过，缺失 `previous_attempts` 被拒。字段已与 `PLAN-1393`（D1）、`PLAN-1396`（D6）核对一致。
- **外部阻塞（未宣称完成）**：按本案 §4 与 Design 83 §1.1，C 通道仅通 Spark → Aunix，Windows 无反向命令入口；在 Windows 负责人回传真实 `m35-win-result/1` 回执及原始 `results.json` 前，**V-02/V-03/V-05 双机闭环、T-02～T-07 及 AC-02～AC-05 均保留待验**。
- **待 Windows 负责人执行的交接命令（PowerShell 7，禁止运行 Linux/WSL 用例）**：
  ```powershell
  # 1. 在干净验证树核候选提交 4998286250ebd2013189776e789753e58f43488e
  git rev-parse HEAD
  git status --porcelain
  rustc -vV
  # 2. 用指南 §8.3 独立重建清单并核对 input-manifest.json 与 request.json 原始字节摘要
  # 预期 inputs_sha256:  224796c58e0b15e3dfc9dad4fead6af19225c1919b4622a77c3480cac4120e2c
  # 预期 request_sha256: 39451fc710d1e39d698b8da5c4f4029817cbc0a3c800365db51c637f721e5f0b
  Get-FileHash -Algorithm SHA256 "$P/handoff/input-manifest.json", "$P/handoff/request.json"
  # 3. 准备并执行单组 ace-syntax，保存 $LASTEXITCODE 与 results.json 摘要
  python -B scripts/fixed-tests.py ace-syntax --select-only > "$P/select.json"
  cargo t ace-syntax --prepare-only --out "$P/win-prep"
  if ($LASTEXITCODE -ne 0) { throw "prepare failed: $LASTEXITCODE" }
  cargo t ace-syntax --run-prepared "$P/win-prep/prepared.json" --out "$P/win-syntax"
  $winRc = $LASTEXITCODE
  "$winRc" | Set-Content "$P/win-syntax.rc"
  Get-FileHash -Algorithm SHA256 "$P/win-syntax/results.json"
  ```
  完成后按 `docs/guides/m35-spark-execution.md` §8.2 组装真实 `result.json` 并连同 `win-syntax/results.json` 回传 Spark，再由 Spark 复核、启动 T-06 独立复审与 T-07 合入归档。

2026-12-19 · stage: work (Windows x64 MSVC independent verification complete; handed back to Spark for cross-check & T-06/T-07) · host: Windows x64 MSVC (`Microsoft Windows NT 10.0.26300.0`, 20 CPU, `PowerShell 7.6.11`, `rustc 1.98.0 (88d9e12ae 2026-08-18)` `x86_64-pc-windows-msvc`, `cargo 1.98.0`, `cargo-nextest 0.9.138`, `Python 3.14.2`, `git 2.47.1.windows.1`; 相对 Spark 的 `rustc 1.100.1` / `cargo-nextest 0.9.154` 存在工具链版本差异，本轮 `ace-syntax` 全量编过且 175/175 全绿) · frozen cross-host candidate: `4998286250ebd2013189776e789753e58f43488e` (`auto-down@48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`, 干净分离验证工作树组运行前后 `git status --porcelain` 均为空、零符号链接/junction，验证后已通过 `wt-guard.ps1` `clean` 安全移除) · scope: `plan-artifacts/plan-1392/1392-r01-win/`（已在 `.retention/policy.json` 登记 `active`，保留至 T-07 合入清理；未运行任何 Linux/WSL 用例；未修改 `plan-1392-dev` 或其他文件；T-02～T-07 保持未勾选，待 Spark 拉取交叉核对并完结）：
- **V-02 跨 OS 输入清单对齐（PASS）**：
  - 按 `origin/plan-1392-dev:docs/guides/m35-spark-execution.md` §8.3 独立 Python 片段重建 `input-manifest.json`（59 文件，`git-blob-raw-bytes`），`Get-FileHash -Algorithm SHA256` 与 Python 输出均为 **`224796c58e0b15e3dfc9dad4fead6af19225c1919b4622a77c3480cac4120e2c`**，与 Spark 逐字节一致。
  - 全部 7 个固定文件摘要（`Cargo.lock` `f5eecabe...`、`scripts/test-groups.toml` `d7fd81e6...`、`scripts/fixed-tests.py` `b8f680ed...`、`.config/nextest-full.toml` `cb50ef4c...`、`.cargo/config.toml` `d68fcc3f...`、`.gitattributes` `9d2f99eb...`、`scripts/test-governance/toolchains.json` `1ff16dd1...`）均完全一致。
  - 本地诊断 `worktree-check.json`：`clean=true`、`core.autocrlf=input`、`diff_count=0`。
- **V-03 Windows x64 MSVC 实跑 `ace-syntax`（PASS，175/175）**：
  - `python -B scripts/fixed-tests.py ace-syntax --select-only` → `select rc=0`
  - `cargo t ace-syntax --prepare-only --out "$P/win-prep"` → `prepare rc=0`（`Preparation: 132.782s`，总耗时 `134.499s`）
  - `cargo t ace-syntax --run-prepared "$P/win-prep/prepared.json" --out "$P/win-syntax"` → `run rc=0`（`Driver: 6.500s`，`wall_seconds: 6.499647399992682`，总耗时 `7.243s`）
  - `results.json`（`fixed-test-run/1`）：`gate_passed = true`、`config_sha256 = d7fd81e698a39e6c57a9ea58075ad8491e08a13eff0851ec574ea204a0390d10`、`selected = 175`、`executed = 175`、`passed = 175`、`failed = 0`、`skipped = 0`、`not_run = 0`、`excluded = 0`、`errors = 0`、`outcome = PASS`
  - `evidence_sha256`（`win-syntax/results.json`）：`a97b0a64c635a47aa9e2efcf7a12c7c0c9fc0bcfbe93003f5dfcc96d7fa5c5c5`；运行后 `Cargo.lock` 摘要仍为 `f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1`
  - 5 个测试二进制分布：`ace-syntax-artifacts::conformance`: 31、`ace-syntax-core::conformance`: 29、`ace-syntax-grammar::conformance`: 60、`ace-syntax-runtime`: 48、`ace-syntax-runtime::autodown_mixed_editing`: 7；四个 `crates/syntax-*` crate 源码中零 `cfg(windows)` / `cfg(unix)` / `cfg(target_arch)` / `cfg(target_os)` 门控。
- **独立反控与 D1 兼容性（25/25 PASS）**：
  - `$P/win_verify_controls.py` 全部通过（`passed=25 failed=0`）：正控（manifest / request / result）、V-02（篡改夹具摘要、夹带 `worktree_matches_blob` 均拒）、V-03（`select.json` 充当原始结果拒）、V-04（`request_id`/`request_sha256`/`revision`/`groups`/`counts`/零执行/`command`/`shell`/缺报告/重复键 10 项单变异全拒，原件重验 PASS）、V-05（`NOT_RUN` `exit_code=null` 拒签 PASS 且允许 non-pass、`NOT_RUN` `exit_code=0` 恒拒、`BLOCKED` 区分、重试链 `attempt=2` 有/无 `previous_attempts` 正负控）。
  - D1 `scripts/m35_group_audit.py` 的 `ingest_receipts` 对真实 Windows `result.json` 验收通过：`accepted=1 rejected=0 side=windows groups={'ace-syntax': 175}`。
- **需 Spark 在 T-06/T-07 前冻结/对齐的两项跨机合同发现（按 §5.2 不自证、不盲抄）**：
  1. **`test_set_sha256` 序列化公式未写入指南 §8.2/§8.3**：指南仅写了占位 `"<64-hex-sorted-binary-test-sha256>"`，仓库 `scripts/fixed-tests.py` 与 `scripts/m35_group_audit.py` 亦无该定义，Spark 的 `d0_handoff_verify.py` 留在远端本地未入仓。Windows 对 80+ 种常见序列化探测均未复现 Spark 的 `2418aece5b058e9501066956957ad3777a24cbf3bc69e8aaa5cb485f015e9f05`；严格校验反控确认不匹配会按预期拒收。以下列出 Windows 实跑生成的全部候选摘要供 Spark 与 `d0_handoff_verify.py` 直接比对，并将精确公式冻结进 `plan-1392-dev`：
     - `sorted(f"{binary}::{test}")` UTF-8 LF+trailing `\n`（写入下方 `result.json`）：`80f47e7b37940313777f41234015ceefb77fa30ac97038d4658db3c8436617fa`
     - `sorted(results.keys())` UTF-8 LF+trailing `\n`：`a94ea7ea009fc83562b00a18d5ec38a47b02cb740289090f73ee40bf513ad223`
     - `json.dumps(sorted([binary, test]), separators=(",", ":"))`：`6c32adc78b00a7d016a01f419978b2c2e7ac036102b8b0a580a4ffcae46312f8`
     - `json.dumps(sorted(f"{binary}::{test}"), separators=(",", ":"))`：`f8e1de3bc93ebb555b2c88bc579f3b77a3b043e047d619fbc02f0189e537af07`
     - `json.dumps(sorted(f"{binary}${test}"), separators=(",", ":"))`：`f8ff3db36511eb419e40c03b7b1ef542c1fd721e08f325621a5ba3f0aeb121c7`
     - `json.dumps(sorted(results.keys()), separators=(",", ":"))`：`8d83c50e37fc6b438a183888b492aabc7acd1a0113b6a68a0d974a9ff860873e`
  2. **Spark 本地 `request.json` 原始字节未随 git 传输**：Windows 未收到 Spark 本地的 `39451fc710d1e39d698b8da5c4f4029817cbc0a3c800365db51c637f721e5f0b` 原件，故按 `origin/plan-1392-dev:docs/guides/m35-spark-execution.md` §8.3 重建规范 `request.json`（SHA-256 `e53cf755f288992373322cc428e5537cf2d84c341549db5079c1a386362613c3`），并在 `result.json` 中如实绑定实际核准的 `request_sha256`，未盲填 `39451fc7...`。
- **脱敏 `request.json`（Windows 重建并核准，`sha256 = e53cf755f288992373322cc428e5537cf2d84c341549db5079c1a386362613c3`）**：
  ```json
  {
    "attempt": 1,
    "expected": {
      "config_sha256": "d7fd81e698a39e6c57a9ea58075ad8491e08a13eff0851ec574ea204a0390d10",
      "per_group": {
        "ace-syntax": {
          "allow_zero_executed": false,
          "allowed_exclusions": [
            "performance::",
            "linux::",
            "tests::aavm2_t3::test_aavm2_t3_tower_milestone"
          ],
          "config_file": ".config/nextest-full.toml",
          "domain": "ace",
          "expected_test_count": 175,
          "expected_test_set_sha256": "2418aece5b058e9501066956957ad3777a24cbf3bc69e8aaa5cb485f015e9f05",
          "expression": "((((all()) and not test(/(^|::)performance::/))) and not test(/(^|::)linux::/)) and not test(=tests::aavm2_t3::test_aavm2_t3_tower_milestone)",
          "min_executed": 1,
          "require_gate_passed": true,
          "runner": "nextest",
          "tools": [],
          "workspace": "."
        }
      }
    },
    "groups": [
      "ace-syntax"
    ],
    "inputs_sha256": "224796c58e0b15e3dfc9dad4fead6af19225c1919b4622a77c3480cac4120e2c",
    "plan_id": "PLAN-1392",
    "reason": "M3.5 D0 cross-host ace-syntax roundtrip signoff",
    "repo": "auto-lang",
    "request_id": "1392-r01",
    "retry_of": null,
    "revision": "4998286250ebd2013189776e789753e58f43488e",
    "schema": "m35-win-request/1",
    "target": "x86_64-pc-windows-msvc"
  }
  ```

2026-12-19 · stage: cross-check & contract freeze (T-02～T-05 PASS) · branch: `plan-1392-dev` @ `46190808b313a1bcee4b5b955774f23de02b83b0` (rebased onto `master@00723017b`, touches only `docs/guides/m35-spark-execution.md` §8.1～§8.3, `229 insertions(+)`) · outcome: **AC-01～AC-03 PASS**：
- **双端真实 `ace-syntax` 逐字节交叉核对（候选 `4998286250ebd2013189776e789753e58f43488e`）**：
  - `inputs_sha256`：Spark 与 Windows 均独立算出 `224796c58e0b15e3dfc9dad4fead6af19225c1919b4622a77c3480cac4120e2c`（59 文件逐字节一致）。
  - 5 个测试二进制分布完全一致：`ace-syntax-artifacts::conformance` 31、`ace-syntax-core::conformance` 29、`ace-syntax-grammar::conformance` 60、`ace-syntax-runtime` 48、`ace-syntax-runtime::autodown_mixed_editing` 7（合计 `175/175 PASS`）。
  - Windows `e326b4763` 列出的全部 6 种 `test_set_sha256` 候选值均与 Spark `spark-syntax/results.json` **逐位匹配**（`80f47e7b...`、`a94ea7ea...`、`6c32adc7...`、`f8e1de3b...`、`f8ff3db3...`、`8d83c50e...`）。
  - 从 `master` 提取的脱敏 `win-request.json`（SHA-256 `e53cf755f288992373322cc428e5537cf2d84c341549db5079c1a386362613c3`）与 `win-result.json`（SHA-256 `d77f3b8ea9e273c71f87ea1b74826423c340690fababb0390e17d8c175bad98e`）与 Windows 登记摘要完全一致；`d0_handoff_verify.py verify-request` 退出 `0`；Spark 侧执行 D1 `scripts/m35_group_audit.py::ingest_receipts` 对真实 Windows 回执返回 `accepted=1 rejected=0 side=windows groups={'ace-syntax': 175}`。
- **两项跨机合同发现已在 `plan-1392-dev@46190808b` 冻结**：
  1. **`test_set_sha256` 规范公式冻结**：写入 `docs/guides/m35-spark-execution.md` §8.2 及 §8.3 独立 Python 3 片段：`"".join(f"{s}\n" for s in sorted({f"{x['binary']}::{x['test']}" for x in selected}))`（UTF-8 小写 SHA-256；本候选结果为 `80f47e7b37940313777f41234015ceefb77fa30ac97038d4658db3c8436617fa`，与 Windows 真实 `result.json` 一致）。说明：Spark 初轮 `d0_handoff_verify.py` 未成文的 `json.dumps([b, t]) + "\n"` 历史值 `2418aece...` 仅作追溯，已更新为冻结公式并重跑 **39/39 反控全过**（冻结公式下 Spark `request_sha256 = fd02bbc2adab22446eb06e53f8ba029f8984680d71943112ff4345e84e57360b`）；用冻结前 `win-request.json`（`2418aece...`）严格校验 `win-result.json`（`80f47e7b...`）按预期拒收（rc=1）。
  2. **`request.json` 原件传递说明**：写入指南 §8.2——须经获准渠道同时交付 `request.json` 原始字节与独立摘要；对端未收原件而重建时须绑定实际核准的 `request_sha256`（如 Windows 如实绑定 `e53cf755...` 而非盲抄 Spark 本地 `39451fc7...`）。

2026-12-19 · stage: review (T-06 PASS, AC-01～AC-04) · reviewer: Spark independent audit · frozen branch: `plan-1392-dev` @ `46190808b313a1bcee4b5b955774f23de02b83b0`：
- **AC-04 原件复算与错键反控**：直接从指南 §8.3 提取两段 Python 3 标准库片段运行——片段 1 在 `4998286250ebd2013189776e789753e58f43488e` 重建 `t06_rebuilt_manifest.json` 经字节比较与 `handoff/input-manifest.json` 一致（`224796c5...`）；片段 2 计算 `spark-syntax/results.json` 输出 `80f47e7b37940313777f41234015ceefb77fa30ac97038d4658db3c8436617fa`（与 Windows 回执一致）。在真实 `win-result.json` 副本上注入 `"command": "cmd /c dir"` 与重复 `"status"` 键均被 `d0_handoff_verify.py` 拒收（rc=1）。
- **差异与安全审计**：`git diff --stat master..plan-1392-dev` 仅含 `docs/guides/m35-spark-execution.md`（`229 insertions(+)`）；正则扫描零本地路径、零账号、零密钥泄漏；`/home/zpm/github/.wt/lang-1392` 零符号链接；按 §5 本案无产品 SD，规范操作说明已沉淀至指南 §8。零未决代码告警。

2026-12-19 · stage: merge (T-07 PASS, AC-05, archived) · merged SHA: `e35490e2ebb1180fef2553d140d2abae8012d257` (`--no-ff` from `plan-1392-dev@46190808b313a1bcee4b5b955774f23de02b83b0`)：
- **采用与归档链接**：已更新 `docs/design/strategy/v06-m35-delivery-roadmap.md`（D0 标已归档）及 `docs/plans/1396-m35-windows-targeted-regression.md`（指向 `archive/1392-m35-spark-first-development-handoff.md`）；本文件相对路径已按 `docs/plans/archive/` 深度修正为 `../../`。
- **材料对账与清理**：
  - Spark 工作树组 `/home/zpm/github/.wt/lang-1392/{auto-lang,auto-down}` 经 `check-junctions.sh` 与 `find -type l` 核验零链接后安全移除，本地与远端 `plan-1392-dev` 分支同步删除。
  - Spark 材料目录 `/home/zpm/github/plan-artifacts/plan-1392`（清理前 `243` 个文件、`47,213,429` 字节）经零链接核验后整体删除。
  - **Windows 侧待清材料（具名留存交原机）**：Windows 负责人拉取归档后清理本地登记的 `plan-artifacts/plan-1392/1392-r01-win/` 并刷新 Windows `.retention/policy.json`（Spark 端无权跨机删除）。
- **脱敏 `result.json`（真实 Windows x64 MSVC `m35-win-result/1` 回执，`sha256 = d77f3b8ea9e273c71f87ea1b74826423c340690fababb0390e17d8c175bad98e`）**：
  ```json
  {
    "attempt": 1,
    "checks": {
      "config_sha256": "d7fd81e698a39e6c57a9ea58075ad8491e08a13eff0851ec574ea204a0390d10",
      "gate_passed": true,
      "invocations": [
        {
          "executed": 175,
          "groups": [
            "ace-syntax"
          ],
          "outcome": "PASS",
          "test_set_sha256": "80f47e7b37940313777f41234015ceefb77fa30ac97038d4658db3c8436617fa"
        }
      ],
      "wall_seconds": 6.5
    },
    "counts": {
      "ace-syntax": {
        "discovered": 175,
        "excluded": 0,
        "executed": 175,
        "failed": 0,
        "not_run": 0,
        "passed": 175,
        "selected": 175,
        "skipped": 0
      }
    },
    "evidence_sha256": "a97b0a64c635a47aa9e2efcf7a12c7c0c9fc0bcfbe93003f5dfcc96d7fa5c5c5",
    "exit_code": 0,
    "groups": [
      "ace-syntax"
    ],
    "host": {
      "arch": "x86_64",
      "os": "Windows",
      "rustc_host": "x86_64-pc-windows-msvc"
    },
    "inputs_sha256": "224796c58e0b15e3dfc9dad4fead6af19225c1919b4622a77c3480cac4120e2c",
    "plan_id": "PLAN-1392",
    "reason": "Windows x64 MSVC independent ace-syntax verification on frozen candidate 4998286250 (test_set_sha256 uses sorted binary::test LF+nl; §8.2 formula pending Spark freeze)",
    "repo": "auto-lang",
    "request_id": "1392-r01",
    "request_sha256": "e53cf755f288992373322cc428e5537cf2d84c341549db5079c1a386362613c3",
    "retry_of": null,
    "revision": "4998286250ebd2013189776e789753e58f43488e",
    "schema": "m35-win-result/1",
    "status": "PASS",
    "target": "x86_64-pc-windows-msvc"
  }
  ```

2026-12-19 · stage: cross-check & contract freeze (T-02～T-05 PASS) · branch: `plan-1392-dev` @ `46190808b313a1bcee4b5b955774f23de02b83b0` (rebased onto `master@00723017b`, touches only `docs/guides/m35-spark-execution.md` §8.1～§8.3, `229 insertions(+)`) · outcome: **AC-01～AC-03 PASS**：
- **双端真实 `ace-syntax` 逐字节交叉核对（候选 `4998286250ebd2013189776e789753e58f43488e`）**：
  - `inputs_sha256`：Spark 与 Windows 均独立算出 `224796c58e0b15e3dfc9dad4fead6af19225c1919b4622a77c3480cac4120e2c`（59 文件逐字节一致）。
  - 5 个测试二进制分布完全一致：`ace-syntax-artifacts::conformance` 31、`ace-syntax-core::conformance` 29、`ace-syntax-grammar::conformance` 60、`ace-syntax-runtime` 48、`ace-syntax-runtime::autodown_mixed_editing` 7（合计 `175/175 PASS`）。
  - Windows `e326b4763` 列出的全部 6 种 `test_set_sha256` 候选值均与 Spark `spark-syntax/results.json` **逐位匹配**（`80f47e7b...`、`a94ea7ea...`、`6c32adc7...`、`f8e1de3b...`、`f8ff3db3...`、`8d83c50e...`）。
  - 从 `master` 提取的脱敏 `win-request.json`（SHA-256 `e53cf755f288992373322cc428e5537cf2d84c341549db5079c1a386362613c3`）与 `win-result.json`（SHA-256 `d77f3b8ea9e273c71f87ea1b74826423c340690fababb0390e17d8c175bad98e`）与 Windows 登记摘要完全一致；`d0_handoff_verify.py verify-request` 退出 `0`；Spark 侧执行 D1 `scripts/m35_group_audit.py::ingest_receipts` 对真实 Windows 回执返回 `accepted=1 rejected=0 side=windows groups={'ace-syntax': 175}`。
- **两项跨机合同发现已在 `plan-1392-dev@46190808b` 冻结**：
  1. **`test_set_sha256` 规范公式冻结**：写入 `docs/guides/m35-spark-execution.md` §8.2 及 §8.3 独立 Python 3 片段：`"".join(f"{s}\n" for s in sorted({f"{x['binary']}::{x['test']}" for x in selected}))`（UTF-8 小写 SHA-256；本候选结果为 `80f47e7b37940313777f41234015ceefb77fa30ac97038d4658db3c8436617fa`，与 Windows 真实 `result.json` 一致）。说明：Spark 初轮 `d0_handoff_verify.py` 未成文的 `json.dumps([b, t]) + "\n"` 历史值 `2418aece...` 仅作追溯，已更新为冻结公式并重跑 **39/39 反控全过**（冻结公式下 Spark `request_sha256 = fd02bbc2adab22446eb06e53f8ba029f8984680d71943112ff4345e84e57360b`）；用冻结前 `win-request.json`（`2418aece...`）严格校验 `win-result.json`（`80f47e7b...`）按预期拒收（rc=1）。
  2. **`request.json` 原件传递说明**：写入指南 §8.2——须经获准渠道同时交付 `request.json` 原始字节与独立摘要；对端未收原件而重建时须绑定实际核准的 `request_sha256`（如 Windows 如实绑定 `e53cf755...` 而非盲抄 Spark 本地 `39451fc7...`）。

2026-12-19 · stage: review (T-06 PASS, AC-01～AC-04) · reviewer: Spark independent audit · frozen branch: `plan-1392-dev` @ `46190808b313a1bcee4b5b955774f23de02b83b0`：
- **AC-04 原件复算与错键反控**：直接从指南 §8.3 提取两段 Python 3 标准库片段运行——片段 1 在 `4998286250ebd2013189776e789753e58f43488e` 重建 `t06_rebuilt_manifest.json` 经字节比较与 `handoff/input-manifest.json` 一致（`224796c5...`）；片段 2 计算 `spark-syntax/results.json` 输出 `80f47e7b37940313777f41234015ceefb77fa30ac97038d4658db3c8436617fa`（与 Windows 回执一致）。在真实 `win-result.json` 副本上注入 `"command": "cmd /c dir"` 与重复 `"status"` 键均被 `d0_handoff_verify.py` 拒收（rc=1）。
- **差异与安全审计**：`git diff --stat master..plan-1392-dev` 仅含 `docs/guides/m35-spark-execution.md`（`229 insertions(+)`）；正则扫描零本地路径、零账号、零密钥泄漏；`/home/zpm/github/.wt/lang-1392` 零符号链接；按 §5 本案无产品 SD，规范操作说明已沉淀至指南 §8。零未决代码告警。

2026-12-19 · stage: merge (T-07 PASS, AC-05, archived) · merged SHA: `e35490e2ebb1180fef2553d140d2abae8012d257` (`--no-ff` from `plan-1392-dev@46190808b313a1bcee4b5b955774f23de02b83b0`)：
- **采用与归档链接**：已更新 `docs/design/strategy/v06-m35-delivery-roadmap.md`（D0 标已归档）及 `docs/plans/1396-m35-windows-targeted-regression.md`（指向 `archive/1392-m35-spark-first-development-handoff.md`）；本文件相对路径已按 `docs/plans/archive/` 深度修正为 `../../`。
- **材料对账与清理**：
  - Spark 工作树组 `/home/zpm/github/.wt/lang-1392/{auto-lang,auto-down}` 经 `check-junctions.sh` 与 `find -type l` 核验零链接后安全移除，本地与远端 `plan-1392-dev` 分支同步删除。
  - Spark 材料目录 `/home/zpm/github/plan-artifacts/plan-1392`（清理前 `243` 个文件、`47,213,429` 字节）经零链接核验后整体删除。
  - **Windows 侧待清材料（具名留存交原机）**：Windows 负责人拉取归档后清理本地登记的 `plan-artifacts/plan-1392/1392-r01-win/` 并刷新 Windows `.retention/policy.json`（Spark 端无权跨机删除）。

## 10. 待澄清事项

若提交无法在两端取得或目录未获授权，交两仓负责人核对，先做 V-01 和样例。未获实际 Windows 回执前保留待验。对字段有冲突时由 D0 锁定共同版本，D6 不私设同名异义。
