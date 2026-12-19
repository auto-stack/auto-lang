---
plan_id: PLAN-1392
status: drafting
feature_name: M3.5 D0 · Spark First 主机分工与跨机交接
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-19
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-test-case]
current_step: 0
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

依据 [D 路线](../design/strategy/v06-m35-delivery-roadmap.md#d0)、[主机判定](../design/83-spark-native-linux-and-arm64.md#spark-first)、[执行指南](../guides/m35-spark-execution.md#d-work)及[规范总览](../specs/overview.md)。规划基面为 auto-lang `8a3944214c`，开工先核主检出最新计划、实际采用提交及依赖，不能把规划时版本当执行结果。

[1379 主机](../reports/plan-1379.md)、[1380 成本](../reports/plan-1380.md)、[测试政策](../specs/auto-test-case/ace-test-policy.md)和[固定回归](../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)给出实测与原分工。1380 已核 ace-syntax 175 例，但不能把该数硬写为未来分母。`scripts/fixed-tests.py` 中 `configuration/select/invocations` 和 `gate_passed` 决定实际口径。

现有 C 只能从 Spark 到 Aunix。Windows 未建立反向命令入口，不能借用隧道、共享私钥或在主检出接收任意命令。打开[指南 §8](../guides/m35-spark-execution.md#d-work)核实字段起点，再与 1393、1396 协调最小版本。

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

设计与排期单列维护。实测后由本案负责人回填 [D 线](../design/strategy/v06-m35-delivery-roadmap.md#d0) 的状态、采用入口、版本和限制。正式采用或归档时再改链接，不能代签上游或其他平台。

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

在 Spark 原生 Bash 的本案专树执行，建议组内 `.wt/lang-1392/auto-lang`。按[指南 §1](../guides/m35-spark-execution.md)登记材料根，设置 `PLAN_NO=1392`、`M35_SCOPE` 和新 `RUN_ID`，初始化 `$P` 及 `run_m35`。Windows 对照在该机同一候选的干净验证树执行，材料归本计划对应仓，不能在 Windows 运行 Linux 或 WSL 用例。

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

- [ ] T-01 · work · 复核 1379/1380、指南、现有组和机器身份，填五例分工（V-01，AC-01）。
- [ ] T-02 · work · 接 T-01。冻结请求、回执及反例，先交 1393、1396 字段；核清单与身份（V-02，AC-02）。
- [ ] T-03 · work · 接 T-02。在 Spark 取真实结果，Windows 负责人在同一候选独立执行并交回执（V-03，AC-02）。
- [ ] T-04 · work · 接 T-03。逐一验证错误副本和中断重试，整理可信判据（V-04，AC-03）。
- [ ] T-05 · work · 接 T-04。由另一端按指南复核一次，回填 D 线和接收记录（V-05，AC-03）。
- [ ] T-06 · review · 接 T-01～05。独立按 AC-01～04 对实际差异、原始输出和反控复审，检查漏项、跨机身份、格式、告警与规范影响。缺项退回对应任务，§9 记录 reviewer 和冻结提交。
- [ ] T-07 · merge · 接 T-06。按 AC-05 核最终并集、回退与采用入口，沉淀已核规范，修归档链接。对账各机材料、仅保留具名未决项，按仓守卫清理工作树与分支。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1392 r1 · outcome: pass · next: work（T-01）。依据用户批准的 Spark First 分工及本案 §4～8 立项。仅完成静态规划核查。产品实测、跨机交接和独立复审均待执行。

## 10. 待澄清事项

若提交无法在两端取得或目录未获授权，交两仓负责人核对，先做 V-01 和样例。未获实际 Windows 回执前保留待验。对字段有冲突时由 D0 锁定共同版本，D6 不私设同名异义。
