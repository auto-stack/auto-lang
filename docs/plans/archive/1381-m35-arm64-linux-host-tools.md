---
plan_id: PLAN-1381
status: archived
feature_name: M3.5 S1a · Linux 原生工作区与测试工具
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-18
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md, docs/specs/auto-test-case/ace-linux-suite.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-ac, auto-av]
current_step: 7
total_steps: 7
---

# [PLAN-1381] M3.5 S1a · Linux 原生工作区与测试工具

## 0. 变更摘要

恢复根工作区在原生 ARM64 Linux 上的工具定位、测试准备和执行。先在不需要原生 AC 的固定语法组闭环，再交 AV、A2R、库测试可复用的接入方式。

## 1. 目标

开发者能在 Spark 运行已声明的原生测试，识别错机器、过期准备和零发现。旧 Windows 和 x86-64 Linux 交付入口保持原有选择与平台保护。

## 2. 架构方案

从 `.cargo/config.toml` 的 t 别名进入 `scripts/full-regression-driver/src/main.rs` 和 `scripts/fixed-tests.py`。按固定组解析、工具准备、归档、实际执行和清理定位第一处依赖 Windows 的假设，先修可复现的宿主差异。保留真实工具、原退出码及截止。

## 3. 技术栈

Cargo 工作区、Python 3.11+、nextest、Bash、PowerShell、Linux ELF。 [执行指南](../../guides/m35-spark-execution.md)给出证据目录和命令包装。所有拟增入口在完成对应任务前保持未执行。

## 4. 需求分析与背景调查

依据 [v0.6 总路线](../../roadmap-v0.6.md#v06-m35)、[Design 83](../../design/83-spark-native-linux-and-arm64.md#host)、[S1a 排期](../../design/strategy/v06-m35-delivery-roadmap.md#s1a)、[规范总览](../../specs/overview.md)和[固定组归属](../../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)、[现有 Linux 包](../../specs/auto-test-case/ace-linux-suite.md)。规划基面 auto-lang `b18d7d97e5`，采用时重新核对。

`scripts/test-groups.toml` 的 ace-syntax 使用四个语法包、无工具注入。ace-source、ace-av 等会准备更多后端。旧 ace-linux 明确只接受 Windows 预制的 x86-64 包。当前 Rust 包在根 Cargo.toml。工具配置与默认目录需逐处核实，不能依据旧文档批量替换路径。

**接手条件**　可与 1382 独立调查。接 1379 的实际 host 和最小构建。主写固定驱动、工具声明与配置。先让 1377 核旧入口；不改其制备脚本。若 AV 尚未就绪，先完成语法工具和可扩展性控制。 按[共享文件分工](../../design/strategy/v06-m35-delivery-roadmap.md#writers)交接。用户已批准规划，实施分派后仅改 auto-lang 本案范围。外仓依赖按实际采用提交只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 从最小组定位

先用 `cargo metadata --locked` 查根工作区，再用无构建选择核 `ace-syntax` 的四包和 `ace-linux` 的显式目标。追到 `prepare_plan`、`build_archive`、`verify_prepared`、`execute_plan`。比较 PATH 程序、Cargo 实际输出、manifest 记录和子进程使用的路径。分别核可执行位、路径大小写、换行、扩展名、Rust sysroot、Python 解释器及工具依赖。不得全局删除 .exe，交叉制备内仍有真实 Windows 工具。

排查 `scripts/test-governance/toolchains.json` 与固定驱动的宿主选择。准备记录绑定宿主、目标、ABI、编译设置、输入与实际运行器。已有字段足够时复用，缺少时在最小层增加区分和兼容测试。只有目标相关缓存需要分开。路径或内容漂移必须在子程序启动前具名失败，失败不破坏上一份合法准备。

### 5.2 新组的明确边界

已有 `ace-syntax` 可直接运行时优先复用。1382～1384 的用例若无法进入已有完整职责组，由本案交接新增**显式**组的规则和负控。建议使用 `ace-spark-av`、`ace-spark-a2r`、`ace-spark-stdlib` 作为候选名，只有真实测试已注册且可发现才允许落组。各计划负责真实样本，修改配置按顺序交接。追加时复核 `all = false`、平台拒绝、测试命名空间与对应工具。不得预先写空组、放宽 ace-linux、改变 Windows 默认范围或用整组排除掩盖编译错误。

### 5.3 负控方法

在本案材料里复制原 manifest。每次只改变宿主、输入哈希或实际运行器中的一个。核首个拒绝原因和执行计数，原件仍可运行。已有 Linux x86 包只读核对，无需在 Spark 执行其二进制。平台控制应先于工具准备，保留 `--list` 和 `--select-only` 可读。若入口有锁、预算或进程清理，补启动失败、守时到期、子程序已退出与邻居无影响四项。

**下游交接**　向 1380 交可重复的最小组，向 1382～1384 交注册清单、选择器、验证命令和共享配置写入顺序。记录需要等待消费方的工具项，不把完整 ACE 当作已验。 合入后同步[联合排期](../../design/strategy/v06-m35-delivery-roadmap.md#s1a)的状态、提交和归档入口。

### 规范增量

下列是拟沉淀内容。review 核实交付范围后才填写前置元数据。仅补实测而未改变合同的部分记原因，不用规划结果替代当前事实。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md` | 增加原生 ARM64 的准备、工具身份与固定组接入规则 | 避免跨机误复用 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-test-case/ace-linux-suite.md` | 区分原生宿主和既有 x86 交付入口 | 保留平台校验 | AC-03 |

## 6. 测试设计

**全部待执行。** work 逐项给出正反控和原始结果，review 独立核对，merge 验冻结输入与实际影响并集。所有计量都注明平台、准备、发现、运行和清理范围。

| ID | 输入与路径 | 预期及能识别的错误 | 验收 |
|---|---|---|---|
| V-01 | Cargo 元数据和现有两组预览 | 工作区与四语法包可定位。预览不构建，原 x86 组仍为显式 | AC-01 |
| V-02 | ace-syntax 完整准备和执行 | 至少一个真实测试，按四包逐个说明发现与执行，未增加隐式 AC 工具 | AC-01 |
| V-03 | 错误 host、源或工具摘要的准备副本 | 使用前拒绝并指出原因。原件可重复通过 | AC-02 |
| V-04 | 错误平台、零命中和无效参数 | 不能在 Spark 误运行 x86 包。空选择不能算已验。保留清理证据 | AC-02 |
| V-05 | 原 Windows 范围、受影响驱动控制和交接样本 | 默认/全部与显式入口边界符合原合同，消费方能重放 | AC-03 |

### 操作顺序

在获准的 Spark 原生 Bash 会话、本案专树根目录，先按[指南 §1](../../guides/m35-spark-execution.md)设置已登记的 `M35_SCOPE`、`PLAN_NO=1381` 与新一轮 `RUN_ID`，执行初始化段定义 `P` 和 `run_m35`。

```bash
run_m35 workspace cargo metadata --locked --format-version 1 --no-deps
run_m35 names cargo t --list
run_m35 syntax python3 -B scripts/fixed-tests.py ace-syntax --select-only
run_m35 x86 python3 -B scripts/fixed-tests.py ace-linux --select-only
run_m35 prep cargo t ace-syntax --prepare-only --out "$P/prepare"
test -s "$P/prepare/prepared.json"
run_m35 tests cargo t ace-syntax --run-prepared "$P/prepare/prepared.json" --out "$P/verify"
run_m35 again cargo t ace-syntax --run-prepared "$P/prepare/prepared.json" --out "$P/repeat"
```

先读 `scripts/tests/test_fixed_groups.py` 内 `FixedGroups` 和 `PreparedRunGate`，新增以本案编号标记的正负控，再按实际平台运行 `infra-fixed` 适用检查。Windows 单独比对 `python -B scripts/fixed-tests.py ace-syntax --select-only` 与旧组清单。配置有变须在对应真实机器核选中数，保留默认日常、原 Linux 专项和 ACE 性能组的隔离。不要在 Linux 运行 Windows 专属进程或反之。

按[指南 §2](../../guides/m35-spark-execution.md#groups)核本次适用固定组。原生入口未就绪时保留诊断，不用选组或编译成功代替实跑。 Windows 只验自身与获准交叉制备，不在 Windows 或 WSL 执行 Linux 用例。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、02 原生固定组从选择到真实运行闭环，位置和身份可查。 |
| AC-02 | work | V-03、04 新鲜度、错误目标及清理可区分，原件仍可运行。 |
| AC-03 | work | V-05 旧入口与窗口隔离保持，下游有可照用的接入方式。 |
| AC-04 | review | 用一份错工具副本抽验是否真在启动前拒绝，核四包和有无暗中排除。 |
| AC-05 | merge | 冻结本机与原平台受影响控制，先交组接入，再按使用者补实测。 |

## 8. 执行步骤

一案一树，预定 `plan-1381-dev`。分组参考 `D:/autostack/.wt/lang-1381/auto-lang` 或宿主已关联的本案专树，Spark 采用经核实的对应原生检出。已有实施树不重复创建。主检出维护本文件。登记 `D:/autostack/plan-artifacts/plan-1381/` 与远端实际路径，区分仓名，沿用下列任务 ID。

- [x] T-01 · work · 接环境清单，核工作区、Python 和组选择，定位首个差异（V-01，AC-01）。
- [x] T-02 · work · 接 T-01，打通四语法包准备执行并交 1380，不依赖 A2R 结果（V-02，AC-01）。
- [x] T-03 · work · 接 T-02，按现有验证入口做准备副本控制和最小修复（V-03，AC-02）。
- [x] T-04 · work · 接 T-02，补平台、无效选择与收尾检查，交后续组注册规则（V-04，AC-02）。
- [x] T-05 · work · 接 T-03、04，核旧路径、完整组与配置写入交接（V-05，AC-03）。
- [x] T-06 · review · 接 T-01～05。独立复核 AC-01～04、从输入到真实消费者的证据、反控、平台排除、警告与遗漏。失败退回对应工作项，记录复审提交和 SD 结论。
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集、核合入身份及下游接收，沉淀规范、修归档链接、对账材料和受保护工作树，按本仓守卫与批量台账办理。

## 9. 复审记录

- 2026-12-17 · stage: new · PLAN-1381 r1 · outcome: pass · next: work（T-01 可先清点，真实主机接 1379）。仅完成规划核查，未连接 Spark，未执行产品测试。按[指南 §4](../../guides/m35-spark-execution.md)记录后续任务和未验项。
- 2026-12-18 · stage: work (T-01～T-05, `1381-r01` / `1381-r02`) · 采用提交 `9b9a2c344`（合入 `22fa63717`，来自 `plan-1381-dev` `43ed141b0`）：
  - **工具安装**：用户态 `cargo install cargo-nextest --locked` 安装 `cargo-nextest 0.9.154 (9849ad241 2026-12-14)` 至 `~/.cargo/bin/cargo-nextest`（ELF64 `AArch64`，SHA-256 `5bca9201da327c83364da3558260199ae474973f377a6013957ddac3849cc278`）。
  - **V-01 / V-02 / AC-01（工作区与 `ace-syntax`）**：`cargo metadata --locked --no-deps`、`cargo t --list`、`ace-syntax --select-only`、`ace-linux --select-only` 均 exit 0。首轮 `1381-r01` 准备 exit 0，实跑 174 passed / 1 failed（`syntax_admission_root_replacement_lease_release_gc_lifecycle`）：定位到 `crates/artifacts/src/store/mod.rs` 的 `#[cfg(not(windows))] mod flock` 为无锁空桩。改用 `std::fs::File::{try_lock, try_lock_shared, unlock}` 修复后，`ace-artifacts --lib` 与该用例立即通过（0 警告）。第二轮 `1381-r02`：`cargo t ace-syntax --prepare-only` exit 0（`1.805s`，archive `46,592,288 B`，SHA-256 `3faeca96f3c97420a50af90b2f7f7225ad58ac9cf294e8e2f7dc44d529800f88`）；`--run-prepared`（`verify`、`repeat`、`restore`）三次均 exit 0，**175/175 PASS**（`ace-syntax-runtime: 55`、`ace-syntax-grammar: 60`、`ace-syntax-core: 29`、`ace-syntax-artifacts: 31`，0 excluded、0 隐式 AC 工具；nextest `-E` 按原配置排除 3 条 `performance::`）。
  - **V-03 / V-04 / AC-02（身份绑定与负控）**：`scripts/fixed-tests.py` 增 `host_identity()`（写入 `prepared.json` 并校验）与 `verify_native_artifact_arch()`（Linux 下启动前拒绝跨架构 ELF 或 PE/COFF 工具产物）。独立篡改 `host.machine`、`source_state`、`archive.sha256` 副本均以 exit 2（`PREPARATION_REQUIRED`）拒绝且 0 测试运行，未改原件仍 175/175 PASS。`cargo t ace-linux` 假包参数在 `check_platform()` 以 exit 2 拒绝；`--test-name nonexistent_plan1381_zero_match` 报零选择拒绝（exit 1）；未知组 exit 2；所有运行后 `target/test-groups/active` 无残留。
  - **V-05 / AC-03（治理组与交接）**：`scripts/tests/test_fixed_groups.py` 新增 `Plan1381NativeHostControls` 5 条正负控；`cargo t infra-fixed` exit 0，**132 executed PASS**（3 条 Windows 驱动器相对路径控制按 `@unittest.skipUnless(os.name == 'nt')` 排除）。新增组规则与交接见 [plan-1381 报告](../../reports/plan-1381.md)。
- 2026-12-18 · stage: review & merge (T-06～T-07) · outcome: pass：
  - 独立复核伪造 x86-64 ELF（`e_machine=62`）工具收据副本于启动前报 `PREPARATION_REQUIRED: prepared tool ELF architecture mismatch` 拒绝；核四语法包计数（55+60+29+31=175）无暗中排除；`rustfmt --check crates/artifacts/src/store/mod.rs` 通过、`ace-artifacts --tests` 零警告。
  - `plan-1381-dev` 已合入 `master`（`22fa63717`）；主干复跑 `cargo t infra-fixed`（132/132 PASS）与 `ace-syntax`（175/175 PASS）验证冻结并集。SD-01/SD-02 已沉淀至 [fixed-regression-baseline-and-ownership.md](../../specs/auto-test-case/fixed-regression-baseline-and-ownership.md) 与 [ace-linux-suite.md](../../specs/auto-test-case/ace-linux-suite.md)，同步 [联合排期](../../design/strategy/v06-m35-delivery-roadmap.md#s1a)。
  - 清理：已删 `/home/zpm/github/plan-artifacts/plan-1381`，经 `scripts/check-junctions.sh` 核验 clean 后移除 `lang-1381` 工作树组与 `plan-1381-dev` 分支。

## 10. 待澄清事项

本案允许复用现有入口和补最小原生宿主支持。新默认集合、全仓测试语义、性能门槛或另一套测试框架须由测试负责人另行确认。
