# Design 73 · ACE M2-B 公共能力差额与实施边界

状态 `proposed r1`，2026-12-04。承接 [1068 r19](../plans/1068-ace-m2b-three-backend-parity-and-aac-proof.md)、[Design 64](64-cst-language-native-bridge.md)、[Design 68](68-ac-native-scheduler-and-unwind.md) 与 [Design 56](56-ace-m2-ffi-and-native-stdlib.md)。本稿确定所有权、实现接缝和取证方式，首轮审计需要把每组候选方案落实到实际失败点。

## 1. 分母与验收身份

以 [公共语料](../specs/auto-test-case/feature-organized-corpus.md)、[直接 AC 车道](../specs/auto-ac/language-native-lane.md) 和 1068 原 required 矩阵为输入。1163/Design 68 曾按首错统计 B=178、E=28+12，1170 开篇按当时的 SKIP 原因与原族标签统计 B=78、E≈128。按 1068 r19 保存的原始 `gate-ac-parity/results.json`（SHA-256 `c305995ee8b959eef76fece9a7c4da8e497c0b095321dc5df86ab03279c6a08f`）重新分组，`ac-direct` 共 643 条检查，408 PASS、235 SKIP，其中 67 条为 `AC-SCOPE-PYTHON`。全报告 396 条 SKIP 另含 2 条旧 `ac-native` 检查和 159 条 legacy VM 检查。历史标签与跳过备注是复验线索。最终份额由各计划用同一源码、检查、平台、前端、执行产物及独立 oracle 重跑确认。

逐条记录 Case/Check ID、原 required、输入与依赖闭包、平台/profile、实际配方、oracle、首个失败阶段与码、owner、结果及证据身份。保留负例的诊断阶段与语义。无检查、跳过、环境故障、批准的不适用与真实通过分列。`coverage_gaps=[]` 只能证明检查登记完整，不能证明已支持所有能力。

## 2. AC 前端、原生运行时与包标准库

| 接缝 | 方案与取舍 | 验证 |
|---|---|---|
| 共享前端和平台选择（1171） | 沿 `ace-core` 的 CST 前门、作用域/包绑定、CTE 能力与共享 Checked HIR。用 `source_error.causes` 还原实际原因。对 CTE 区分语法、能力授权和材料身份；以现有 CTE 合同为目标，只有实际缺接线时才扩大接入。包入口读取既有包闭包，按既定静态选择与可见性合同绑定；单文件与包使用同一语义。nested-fn 维持当前捕获规则，只有 oracle 与规范证明应可用时才修。 | 同源 AV 或既定 oracle；合法正例及相邻不合法例；固定 AC 配方在 Windows 生成、链接与执行真实 PE。AC 使用已签名的共享语义事实。 |
| 原生运行时（1223） | 从已受检 MIR 进入 `generic`、`collections`、`closures`、`sched` 的现有路由。已证前端合法但后端拒绝的值布局、路由、调度和资源边界归本线。混合调用先证实哪一段缺失，再选择既有路由扩展；若跨路由需共享表示或调用约定，先在本设计补数据流、资源上限和释放约束。保持现有冻结值和 error/trap 区别。 | 正反例直接执行 PE，按可观察调度结果、失败通道、释放/回滚或现有诊断判定。 |
| 包标准库和受检 FFI（1224） | 复用 1064/1065 的 Auto 库和 1180 已交的 `PlatformCall` / Windows 薄适配；审计包组合与当前 `collections_units` 的实际缺口。`OutBytes` 沿外部函数受检帧及原调用约定。SQLite 使用 967 钉版 provider，显式供应方、资源身份与授权；文件腿独立于 `:memory:` 验收。 | 原 D-01…D-09 断言，真实文件/目录/进程与 PE；输出帧负控；SQLite 重开、回滚及越权负控。 |

1171 与 1223 以首个可复现失败的边界交接。1224 先核查哪个包能力已由 1180/1194 或 1218–1220 提供，按实际候选身份接收现成结果。1220 的 `Storage<T>` 与 1064 的 `std.storage` 原义务分别对账。已验证的 Linux 切片接 1063，在专用 Linux 环境补其余 required；原有 musl `cdylib` 边界维持具名 `NOT_RUN`。Windows 批量组保持平台过滤。

### 2.1 PLAN-1171 直接 AC 前端分批方案（2026-12-04，基于 `master@f49828a934` 实跑）

基于 `case-ac-language-parity`（`suite_sha256 = 0c4a4f93bad040acae576723e1e0f74b7cf1b8ce83854c80caabd369a8b083c4`）全量重放，643 条 `ac-direct` 检查中 **408 PASS + 235 SKIP**，其中 235 SKIP 逐行实跑归因如下（台账见 `plan-artifacts/plan-1171/t01-ac-direct-attribution.tsv`）：

- **67 条** `AC-SCOPE-PYTHON`（已核实全部为 Python provider 边界）
- **117 条**归 **`PLAN-1171`**：
  - `52` 条 `1171.recipe-already-passes`：原 `.case.ad` 仍挂旧 `ac/mir-native-scalar-v1`，切换至 `ac/mir-native-language-v1` 已直接通过；
  - `10` 条 `1171.verify-stage-mapping`：`ac_mn.rs::source_diag::admit` 将 `"verify"` 误映射为 `Stage::Typecheck`；
  - `14` 条 `1171.cte-capability`：`ace-native` `compile_language` 未接入 `ace-source-cte`（`prepare_ct`）且 `.case.ad` `Probe ac-direct` 缺 `Probe av` 的 `ac.source.cte.scalar/v1` 能力；
  - `39` 条 `1171.multifile-package-globals`：`ac_mn.rs` → `mn-worker.rs` → `native/driver.rs` 未接入多文件 `project`（`compile_package_product_auto_prepared`）与模块全局入口；
  - `1` 条 `1171.nested-fn-no-capture`（`av.parity.1089.close-finally-once`）+ `1` 条 `1171.other`（`av.parity.1088.generic-record-wrong-argument` 或同类）。
- **50 条**移交 **`PLAN-1223`**（原生后端/lowering/运行时：`22` `lowering-sched`、`7` `place-copy`、`7` `variant-arm-trap`、`6` `mir-admit-ownership`、`6` `runtime-value`、`1` `native-instruction`、`1` `runtime-oracle-div`）。
- **1 条**移交 **`PLAN-1226`**（`legacy.cookbook.asynchronous.002_timeout`）。

实施分两批：
1. **Batch 1（T-03）**：修正 `ac_mn.rs` `"verify" => Stage::Verify`；为 `ace-native` 接入 `ace-source-cte`（`prepare_ct` 复用 `language_source_worker` 合同）；同步 `52 + 10 + 14` 行的 `ac/mir-native-language-v1` 配方与合法能力声明（不改 `### Auto` 源码与 oracle）。
2. **Batch 2（T-04）**：打通 `ac_mn.rs` → `mn-worker.rs` → `native/driver.rs` 的多文件/包（`project` / `compile_package_product_auto_prepared`）与模块全局入口，复验并晋级通过的包/多文件行。

## 3. A2R、桌面与验证链

- **A2R 1222**。在现有 Rust fileset、`a2x-rust` lowering/运行时及包解析上补 1168 的生成器、任务与包差额。所有权表示尝试先局部证明，保留对照的 owned 容器状态。消息按既有任务/错误协议观察，跨任务 stdout 顺序以冻结规范与 oracle 对账。包静态分支用与 1171 相同的语言合同，若根因为共享前门，双方只安排一个修复 owner。
- **W2 1225**。以 1190/1217 的实际原页及 985 W1 合同复验。在 AC 正常组件、原生模块与宿主路径验证 Notes 多段 JSON 重放、Launcher 递延释放、Gallery 动态行、Code Editor 原页游标。运行时或组件修复与页面修复分记。019 等旧阶段残差是否已经关闭由新候选核实，差额总数按 985 原分母发布。
- **AV 与固定门禁 1226**。保留超时原用例、跨引擎语义差异及所有门禁的原始故障类。调度负例 r19 在执行前被父端拒绝，作者层给省略的流补空值，旧 scheduler validator 仍拒绝任何流断言。计划须复核判据适用性，在真实负例执行与非空输出负控下修复。SDK 进程生命周期沿 D-1108-01 裁定，真实实际调用与 Job 完整回收都取证。

## 4. 1068 收件与实施次序

1171、1222～1226 和已有 1169 可先按各自冻结基线审计。对共享 `ace-core`、typed MIR、native runtime 的重叠改动，在首次可复现失败处确定唯一写入方，另一计划接收落主身份并复验。需要变更共享表示、ABI、资源合同或扩大语义时，负责计划在动实现前更新对应 Design，保留原有验证条件和反例，再按范围拆批落地。每个计划将已验分批交 1068，无需等待其他计划整案。

1068 T-02 接 1171/1222/1223/1226/1169；T-03 接 1223/1224/1226；T-04 接 1225；T-07 接 1226 的门禁结果并执行原 978 SDK 仓外验收。T-06 复跑同一候选五端适用检查，T-08 核原 required 零差额和支持范围。1142 继续提供已落地 AAC 阶段证据，1143 独立承接完整代际和 `D-1068-GEN2-COMPILER-MEM`。
