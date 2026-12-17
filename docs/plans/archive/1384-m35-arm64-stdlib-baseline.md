---
plan_id: PLAN-1384
status: archived
feature_name: M3.5 S1d · 原生标准库、文件与回环服务
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-18
plan_revision: 1
supersedes_spec_components: [docs/specs/stdlib/design/linux-validation.md, docs/specs/auto-test-case/language-feature-matrix.md]
new_spec_components: []
touched_goals: [v06-m35-s1d, arm64-stdlib-parity]
affects: [stdlib, auto-av, auto-a2r, auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1384] M3.5 S1d · 原生标准库、文件与回环服务

## 0. 变更摘要

在 Spark 用 AV 与真实 A2R 验证基础标准库。先核本机库的架构、ABI 与装配，再验证 JSON、CSV、文件、路径、回环 HTTP 和失败恢复。

## 1. 目标

相同 Auto 源在两端的可观察行为符合原预期，真实文件和独立对端能发现假成功。错误 ABI 的原生库不能进入运行。输出首批应用可直接采用的模块表。

## 2. 架构方案

从 `crates/core/src/source/packages/stdlib.rs` 的模块绑定和 `crates/core/src/source/adapter.rs` 进入实际实现。区分纯 Auto、平台操作、静态库和外部 provider。用 1383 的真实入口驱动，独立检查文件原字节和网络对端。外部调用新 ABI 交 S4。

## 3. 技术栈

Rust、Auto、AutoDown、ARM64 ELF、UTF-8、临时文件与本机回环。 [执行指南](../../guides/m35-spark-execution.md)给出证据目录和命令包装。所有拟增入口在完成对应任务前保持未执行。

## 4. 需求分析与背景调查

依据 [v0.6 总路线](../../roadmap-v0.6.md#v06-m35)、[Design 83](../../design/83-spark-native-linux-and-arm64.md#host)、[S1d 排期](../../design/strategy/v06-m35-delivery-roadmap.md#s1d)、[规范总览](../../specs/overview.md)和[1368](1368-m3-stdlib-surface-and-json-csv.md)、[1369](1369-m3-stdlib-file-and-network-parity.md)、[库平台验证](../../specs/stdlib/design/linux-validation.md)。规划基面 auto-lang `b18d7d97e5`，采用时重新核对。

`crates/stdlib-native/src/manifest.rs::host_target_triple` 对 Linux AArch64 返回 musl 名称。当前开发宿主目标按 GNU 核实。先确定该值表示发布包策略还是实际宿主，不能只替换字符串。1369 的 `sys_d01_d06_1064.rs` 包含直接 AC PE 检查，不能在 ARM64 原样启动整条 Windows 测试。

**接手条件**　可先查库清单，按 1382、1383 的实际可用路径推进。1377 维护 x86 验收，1385 维护目标描述。涉及通用 FFI 分类与回调留 S4。尚不具备 AC 时不得伪造三端通过。 按[共享文件分工](../../design/strategy/v06-m35-delivery-roadmap.md#writers)交接。用户已批准规划，实施分派后仅改 auto-lang 本案范围。外仓依赖按实际采用提交只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 先确认加载身份

沿 `crates/stdlib-native/src/bin/prepare_stdlib_native.rs`、`StdlibNativeManifest`、`read_and_validate_manifest`、`verify_manifest_library` 和实际加载调用方核目标三元组、库 ID、版本、大小、摘要和导出合同。分别记录运行宿主、实际库的架构、ABI 与打包目标。GNU 主机可能消费另行声明的静态产物，不凭名称推定其可装载。对应用所需动态库核解释器和依赖。

在材料目录复制一份合法清单，用改变目标、替换错误架构文件和修改字节三个独立控制验证不匹配被拒，再以未改正本恢复。需要真实库时从当前仓可重建样本开始。若尚无可用 ARM provider，先给出缺件与错误拒绝，继续纯 Auto 样本。业务所需 provider 无法交付时该项仍未验。

### 5.2 两端共用样本

1. `crates/auto-lang/test/cases/language/23_stdlib/json-csv.case.ad` 先查 `av.parity.1124.json-csv-packages`、`av.parity.1368.json-dup-type-and-recovery` 和 `av.parity.1368.csv-delimiters-bytes-and-recovery`。对照 `crates/av/tests/cases/plan1124_json_csv.rs` 的 1368 四条测试，核重复键改型、错误后再读、CRLF、非 ASCII 分隔符和 UTF-8 字节上限。
2. 取 `crates/av/tests/cases/sys_d01_d06_1064.rs::plan1369_v01_v02_file_path_nul_replace_and_reopen_cross_end` 的 Auto 输入，隔离 Windows PE 驱动。每端使用自己的临时目录。文件名含中文和空格，写 A、中、NUL、Z，独立读出 `41 e4 b8 ad 00 5a`。再验 empty、missing、坏父目录、失败保留 OLD、成功替换 NEW、关句柄和进程重启。
3. 复用 `crates/av/tests/cases/httpclient_1184.rs` 的独占回环服务与原响应序列，按原来九场景核分段、分块、HEAD/204、冲突 -8、读正文截断 -9、超时 -6 及恢复。每端重新绑定 `127.0.0.1:0`，核请求计数与连接释放。拒绝授权时对端无请求。禁止用公网或硬编码端口。
4. 拟增 ARM64 适用的测试入口，复用同一源和独立 oracle。原 Windows 跨端测试保留。若使用已有 Rust 测试文件，核其 cfg、dev-dependencies 及测试注册，拒绝将未编入的函数算入通过。

### 5.3 输出能力表

按模块、实现、消费者、平台、实际结果和已知限制交表。参照 1368 的库清单和 54 个旧 ID，表内明确本批实测子集，其余交后续覆盖。不能用目录遍历证明库已可用。

**下游交接**　把可运行模块和重建命令交 Counter、Notes、文件应用及 S2，外部库差异交 S4，增量输入交 S3e、S5。 合入后同步[联合排期](../../design/strategy/v06-m35-delivery-roadmap.md#s1d)的状态、提交和归档入口。

### 规范增量

下列是拟沉淀内容。review 核实交付范围后才填写前置元数据。仅补实测而未改变合同的部分记原因，不用规划结果替代当前事实。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/stdlib/design/linux-validation.md` | 新增 Spark 实测子集和原 x86 行的对应来源 | 保留平台适用性 | AC-01、AC-03 |
| SD-02 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | 记录首批 ARM64 库消费者与未验项 | 避免用原 Windows 证据代签 | AC-02、AC-03 |

## 6. 测试设计

**全部待执行。** work 逐项给出正反控和原始结果，review 独立核对，merge 验冻结输入与实际影响并集。所有计量都注明平台、准备、发现、运行和清理范围。

| ID | 输入与路径 | 预期及能识别的错误 | 验收 |
|---|---|---|---|
| V-01 | 正本和三个独立的坏库副本 | 合法输入可消费，不符目标或摘要不得加载，恢复后可再次使用 | AC-01 |
| V-02 | 原三个 JSON/CSV 作者与 1368 四条边界 | 两端按原预期比较值、失败、UTF-8 字节与下一次合法调用 | AC-02 |
| V-03 | 真实临时文件与原子替换 | 六字节完全一致，失败 OLD、恢复 NEW，重启回读正确 | AC-02 |
| V-04 | 九个回环样本与无权限控制 | 服务端可独立观察，区分各错误码、无请求和最后回收 | AC-03 |
| V-05 | 业务调用者与未覆盖清单 | 实际成功可回读，缺库或错平台单列，保留 x86 原证据和 ARM 未验项 | AC-03 |

### 操作顺序

在获准的 Spark 原生 Bash 会话、本案专树根目录，先按[指南 §1](../../guides/m35-spark-execution.md)设置已登记的 `M35_SCOPE`、`PLAN_NO=1384` 与新一轮 `RUN_ID`，执行初始化段定义 `P` 和 `run_m35`。

```bash
run_m35 libmap rg -n 'host_target_triple|read_and_validate_manifest|verify_manifest_library' crates/stdlib-native/src
run_m35 offline cargo check --locked -p ace-stdlib-native --bin prepare-stdlib-native
run_m35 source rg -n 'plan1368_|plan1369_' crates/av/tests/cases/plan1124_json_csv.rs crates/av/tests/cases/sys_d01_d06_1064.rs crates/av/tests/cases/httpclient_1184.rs
run_m35 available cargo test --locked -p ace-av --test conformance -- --list
run_m35 data cargo test --locked -p ace-av --test conformance plan1368_ -- --nocapture
```

上述 conformance 若因旧目标专属依赖编译失败，保留首错，按 1381 方案注册适用目标并证明同源，不能批量取消 Windows 断言。按 1383 的 `auto-case run` 逐个执行 §5.2 三条 ID，分别选 `--target av`、`--target a2r`，另跑文件和回环实编夹具。正式验收按实际 ARM 入口选全职责组。旧平台改动补 `ace-stdlib`、`ace-stdlib-full`、`ace-av`、`ace-a2x`，若触及原生库装配核相应 consumer。

按[指南 §2](../../guides/m35-spark-execution.md#groups)核本次适用固定组。原生入口未就绪时保留诊断，不用选组或编译成功代替实跑。 Windows 只验自身与获准交叉制备，不在 Windows 或 WSL 执行 Linux 用例。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01 真实装配、目标、拒绝与恢复可证，未放松校验。 |
| AC-02 | work | V-02、03 解析、字节、错误和恢复在两端成立。 |
| AC-03 | work | V-04、05 真实回环和业务覆盖表可核，未通过项明确。 |
| AC-04 | review | 独立核 A2R 产物、磁盘内容、服务端请求和一个失配库，排除只读缓存。 |
| AC-05 | merge | 冻结组和跨平台回归通过，向 S2/S4 交可复验清单。 |

## 8. 执行步骤

一案一树，预定 `plan-1384-dev`。分组参考 `D:/autostack/.wt/lang-1384/auto-lang` 或宿主已关联的本案专树，Spark 采用经核实的对应原生检出。已有实施树不重复创建。主检出维护本文件。登记 `D:/autostack/plan-artifacts/plan-1384/` 与远端实际路径，区分仓名，沿用下列任务 ID。

- [x] T-01 · work · 核原生库与实际装配目标，取得正本和错架构控制（V-01，AC-01）。
- [x] T-02 · work · 接 1383 的执行入口，完成数据、错误和预算对照（V-02，AC-02）。
- [x] T-03 · work · 接 1382 平台层和 T-01，移接文件输入，核两端六字节与重开（V-03，AC-02）。
- [x] T-04 · work · 接 T-03，移接回环、拒绝与恢复，核请求次数和资源收尾（V-04，AC-03）。
- [x] T-05 · work · 接 T-02～04，按模块复算覆盖、复测完整组并交应用清单（V-05，AC-03）。
- [x] T-06 · review · 接 T-01～05。独立复核 AC-01～04、从输入到真实消费者的证据、反控、平台排除、警告与遗漏。失败退回对应工作项，记录复审提交和 SD 结论。
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集、核合入身份及下游接收，沉淀规范、修归档链接、对账材料和受保护工作树，按本仓守卫与批量台账办理。

## 9. 复审记录

2026-12-17 · stage: new · PLAN-1384 r1 · outcome: pass · next: work（T-01 先读 manifest 与上游义务）。仅完成规划核查，未连接 Spark，未执行产品测试。按[指南 §4](../../guides/m35-spark-execution.md)记录后续任务和未验项。

2026-12-18 · stage: review & merge · PLAN-1384 · outcome: merged & archived（交付提交 `d1f3b3779`，合入提交 `98ce0f066`，报告 [plan-1384](../../reports/plan-1384.md)）。
- **T-01..T-05 实证汇总（`1384-r02` / `1384-r03`）**：
  - `V-01`（原生动态库、ELF64 AArch64 门禁与负控）：保留 `host_target_triple()` musl 发布策略不变；`verify_library_binary_target()` 并入 `manifest.rs` 与 `pack.rs`，`ace-sqlite-provider`（`libace_std_sqlite.so`, 6,728,144 B）与 `ace-tls-stream-provider`（`libace_tls_stream_provider.so`, 10,020,888 B）编为 ELF64 `AArch64`（`e_machine=183`）；`cargo test --locked -p ace-stdlib-native` **5/5 PASS**（0.92s）；`prepare-stdlib-native` 对 `aarch64-unknown-linux-gnu` pack/import PASS，3 项负控（`x86_64-unknown-linux-gnu`、`elf-machine-62` 重签名、`1-byte` 校验和破坏）全以 exit 1 拒收且 `restore_import` 恢复 PASS。
  - `V-02`（JSON/CSV 同源与恢复）：修复 `crates/auto-test-cases/src/{ac_av,sema,ac_mn,abi,ac_cte}.rs` 中的 `std::path::MAIN_SEPARATOR_STR` 路径拼接缺陷，消除 Linux 字面 `\tmp\...` 遗留目录；`auto-case run` 对 `av.parity.1124.json-csv-packages`、`av.parity.1368.json-dup-type-and-recovery`、`av.parity.1368.csv-delimiters-bytes-and-recovery` 双端 `--target av` / `--target a2r` 全 PASS（A2R 产物确认为 ELF64 `AArch64`）；`cargo test --locked -p ace-av --test conformance plan1368_` **4/4 PASS**（3.52s）。
  - `V-03` / `V-04`（文件、`LinuxPlatformIo` 与 9 场景 HTTP 回环）：[spark_stdlib_1384.rs](../../../crates/av/tests/spark_stdlib_1384.rs) 4 项跨端测试在 AV + 真实 `rustc` A2R 全 PASS（3.20s），覆盖中文+空格路径、6 字节 `A中\0Z`（`41 e4 b8 ad 00 5a`）、`empty/missing`、坏父目录失败保 `OLD`、原子替换 `NEW` 重开、独占 `127.0.0.1:0` 9 场景及无权限零请求恢复。
  - `V-05` & 固定组（`1384-r03`）：`prepare_tools.py` 在非 Windows 将 `.dll` 映射为 `lib<stem>.so`；`test-groups.toml` 注册 `ace-spark-stdlib`（`all = false`、`domain = "ace"`）。`unit_prep`（146 tests: 143 PASS / 3 nt-only skipped, 4.314s）PASS；`infra-fixed` **132/132 PASS**（4.426s）；`ace-spark-stdlib` **13/13 PASS**、`ace-spark-av` **4/4 PASS**、`ace-spark-a2r` **19/19 PASS**；已编辑 Rust 源码（`manifest.rs`、`pack.rs`、`spark_stdlib_1384.rs`、`abi.rs`）`rustfmt --check` 与 `cargo check --locked` 零新增告警。
- **Master 合入复验（`1384-merge` @ `98ce0f066`） & 规范/归档/清理**：
  - `cargo t infra-fixed`：**132/132 PASS**（3.849s）；`cargo t ace-spark-stdlib --prepare-only`（21.271s）+ `--run-prepared`（driver 7.968s）：**13/13 PASS**（`libace_std_sqlite.so` SHA-256 `03159d9287c19f3d34e2e24affe0f0b1f4d54e4b89ff9b7a5346d14df4484295`，`libace_tls_stream_provider.so` SHA-256 `38d2ca6a085fd66f320f7c5cc5a54e39efabdeae1f066c6d4ce3dd73f4faacc0`），`git status --short` 无 `\...` 遗留。
  - `SD-01` 沉淀至 [linux-validation.md](../../specs/stdlib/design/linux-validation.md) §4、`SD-02` 沉淀至 [language-feature-matrix.md](../../specs/auto-test-case/language-feature-matrix.md) `LFM-16`、路线图同步至 `#s1d`；`plan-artifacts/plan-1384` 已删除，`.wt/lang-1384/{auto-lang,auto-down}` 经 `scripts/check-junctions.sh` 检查 clean 后连同 `plan-1384-dev` 一并移除。

## 10. 待澄清事项

若需要新增 GNU 发布包策略、改变现有 musl 合同或接入新的第三方运行库，由标准库和 ABI 负责人明确映射后再做。对已可用的纯 Auto 路径独立验证。
