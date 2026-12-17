---
plan_id: PLAN-1379
status: archived
feature_name: M3.5 S0a · Spark 机器、工具链与构建准入
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-18
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md, docs/specs/auto-test-case/ace-linux-suite.md]
new_spec_components: []
touched_goals: []
affects: [auto-test-case, auto-av]
current_step: 7
total_steps: 7
---

# [PLAN-1379] M3.5 S0a · Spark 机器、工具链与构建准入

## 0. 变更摘要

建立第一份可重建的 Spark 主机与工作区基线。先确认原生工具链运行，再定位根工作区和 GUI 依赖能走到哪一步。

## 1. 目标

接收者能从零确定要采用的提交、同组依赖、原生三元组和图形会话。至少一条真实 Rust 编译、运行和一条工作区探针有可验证结果。把缺工具和代码不兼容分别交给正确的负责人。

## 2. 架构方案

分机器、工具、仓库、产品四层。先运行不依赖仓库的最小 Rust 程序，再读 Cargo 工作区与固定组，最后运行单包检查。先拿到可重建的失败点，禁止为让探针过关改产品代码。

## 3. 技术栈

Ubuntu 系 AArch64 原生环境、Bash、Python 3.11+、rustup/rustc/cargo、系统链接器、readelf。 [执行指南](../../guides/m35-spark-execution.md)给出证据目录和命令包装。所有拟增入口在完成对应任务前保持未执行。

## 4. 需求分析与背景调查

依据 [v0.6 总路线](../../roadmap-v0.6.md#v06-m35)、[Design 83](../../design/83-spark-native-linux-and-arm64.md#scope)、[S0a 排期](../../design/strategy/v06-m35-delivery-roadmap.md#s0a)、[规范总览](../../specs/overview.md)和[固定组职责](../../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)、[Linux 包规范](../../specs/auto-test-case/ace-linux-suite.md)。规划基面 auto-lang `b18d7d97e5`，采用时重新核对。

`.cargo/config.toml` 的 build.jobs=12 来自旧开发机，不能直接当成 Spark 最佳值。`cargo t` 经 `scripts/full-regression-driver/src/main.rs` 选择 Python。已有 `ace-linux` 为 x86-64 包执行入口。本案仅做无构建的选择确认。X11 支持由用户报告，提交与实机协议待核。

**接手条件**　可首先分派。没有 Spark 会话时先按工作区文件列输入，禁止代填实测。只读其他仓现状，原生编译问题交 1381/1382，UI 特性交 UI-263。 按[共享文件分工](../../design/strategy/v06-m35-delivery-roadmap.md#writers)交接。用户已批准规划，实施分派后仅改 auto-lang 本案范围。外仓依赖按实际采用提交只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 记录什么

记录系统版本、内核、CPU 架构与实际可用核数、内存上限、文件系统和剩余容量、页大小、glibc 及用户进程资源限制。检查当前会话是否受容器或作业配额约束，区分整机与本次可用量。GPU、显示协议与开发桌面可达性单列。只记会话类型与可用性，避免记录环境变量明文、用户凭据或完整主机清单。无图形会话不阻塞控制台工作，不能判 GUI 已通过。

记录 rustc -vV 的 host、工具来源、Cargo、C 编译器、linker、Python、nextest、pkg-config、readelf。列开发工具缺项与负责方。不得自动安装系统级依赖。根据根 Cargo.toml、锁文件和 cargo metadata 逐层复查 path 依赖。确认 auto-down、auto-ui 等实际使用的兄弟仓均指向预期检出。区分有锁但缺离线依赖、锁漂移和编译失败。

### 5.2 对照次序

在计划目录编译下面的 14 样本，核 ELF 头、动态解释器、输出与进程退出。再把 4 改成 5 得 17，不能重用 14 的结果。保留两份摘要。只对记录副本改机器类型，要求交接时能指出架构与 ELF 不符，禁止执行不匹配文件。

根工作区先查轻包，再查 `ace-av-core`。遇 x86 汇编诊断保留准确源文件、符号、目标和首条原始错误给 1382。检查纯语法包是否同样失败，若仅是缺依赖不得误判 ARM 不支持。不得创建第二个旧 experimental/ace 树。

**下游交接**　把可用程序与版本、缺失工具、源码身份、可重复命令和图形时段交 1380、1381、1382 与 UI-263。实机记录写在本案 §9，规范只更新稳定的环境准入方法。 合入后同步[联合排期](../../design/strategy/v06-m35-delivery-roadmap.md#s0a)的状态、提交和归档入口。

### 规范增量

下列是拟沉淀内容。review 核实交付范围后才填写前置元数据。仅补实测而未改变合同的部分记原因，不用规划结果替代当前事实。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/fixed-regression-baseline-and-ownership.md` | 补 Spark 原生环境识别与独立可用组的判据 | 区别宿主与目标 | AC-01、AC-03 |
| SD-02 | modify | `docs/specs/auto-test-case/ace-linux-suite.md` | 说明原 x86-64 入口不承担 Spark 主机探针 | 防止冒用旧路径 | AC-02 |

## 6. 测试设计

**全部待执行。** work 逐项给出正反控和原始结果，review 独立核对，merge 验冻结输入与实际影响并集。所有计量都注明平台、准备、发现、运行和清理范围。

| ID | 输入与路径 | 预期及能识别的错误 | 验收 |
|---|---|---|---|
| V-01 | 原始环境与 ELF 身份 | 内核、rustc host、实际文件和 CPU 一致，资源有实值 | AC-01 |
| V-02 | 最小程序输入 4 与 5 | 退出 0，stdout 依次为 14、17 各一个 LF，错记录可识别 | AC-01 |
| V-03 | 工作区元数据、锁和消费方 | 能定位每个阻断的首个缺项，核检查前后锁与树状态 | AC-02 |
| V-04 | 固定组预览与单包检查 | 预览无实跑，轻包与 AV 分项。若 AV 失败有可复现首错及接手人 | AC-02 |
| V-05 | 第二位接收者核对身份 | 能复建轻量正控。图形缺会话标未验，不能影响控制台结果 | AC-03 |

### 操作顺序

在获准的 Spark 原生 Bash 会话、本案专树根目录，先按[指南 §1](../../guides/m35-spark-execution.md)设置已登记的 `M35_SCOPE`、`PLAN_NO=1379` 与新一轮 `RUN_ID`，执行初始化段定义 `P` 和 `run_m35`。

```bash
run_m35 kernel uname -srm
run_m35 os cat /etc/os-release
run_m35 cpus nproc
run_m35 pages getconf PAGESIZE
run_m35 libc getconf GNU_LIBC_VERSION
run_m35 memory free -b
run_m35 disk df -B1 "$P" .
run_m35 rust rustc -vV
run_m35 cargo cargo -V
run_m35 cc cc --version
run_m35 python python3 --version
run_m35 lock sha256sum Cargo.lock
for k in 4 5; do
    printf 'fn main(){println!("{}", 2+3*%s);}\n' "$k" > "$P/host-$k.rs"
    run_m35 "compile-$k" rustc --crate-name spark_host "$P/host-$k.rs" -o "$P/host-$k"
    run_m35 "elf-$k" readelf -hW "$P/host-$k"
    grep -q 'AArch64' "$P/elf-$k.out"
    run_m35 "value-$k" "$P/host-$k"
    printf '%s\n' "$((2+3*k))" | cmp - "$P/value-$k.out"
done
run_m35 metadata cargo metadata --locked --format-version 1 --no-deps
run_m35 selected python3 -B scripts/fixed-tests.py ace-syntax --select-only
run_m35 syntax cargo check --locked -p ace-syntax-runtime --lib
run_m35 av cargo check --locked -p ace-av-core --lib
```

在新的阶段补 `cargo nextest --version`、`pkg-config --version`、`readelf -lW` 及完整 `cargo metadata --locked --format-version 1`，再核 `sha256sum Cargo.lock` 和 `git status --short`。命令非零先查本轮 .err。若准备受阻，保留最小失败和接收记录。工作区探针允许交付已定位的产品失败，不允许拿缺机器、假架构或无工具冒充环境完成。

按[指南 §2](../../guides/m35-spark-execution.md#groups)核本次适用固定组。原生入口未就绪时保留诊断，不用选组或编译成功代替实跑。 Windows 只验自身与获准交叉制备，不在 Windows 或 WSL 执行 Linux 用例。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01、02 真实主机能编译运行，两个独立值、ELF 与资源数据可复核。 |
| AC-02 | work | V-03、04 区分环境问题、代码首错和旧固定组，未误改主仓。 |
| AC-03 | work | V-05 交接含工具与源码版本、路径规则、图形条件和责任人。 |
| AC-04 | review | 独立核 ELF、主机、运行结果及一项错架构记录，检查敏感信息未落库。 |
| AC-05 | merge | 确认稳定准入步骤和实际交接，材料可重建，未验产品不充通过。 |

## 8. 执行步骤

一案一树，预定 `plan-1379-dev`。分组参考 `D:/autostack/.wt/lang-1379/auto-lang` 或宿主已关联的本案专树，Spark 采用经核实的对应原生检出。已有实施树不重复创建。主检出维护本文件。登记 `D:/autostack/plan-artifacts/plan-1379/` 与远端实际路径，区分仓名，沿用下列任务 ID。

- [x] T-01 · work · 按 §5.1 采机器、可用额度、工具与显示会话（V-01，AC-01）。
- [x] T-02 · work · 接 T-01，编译两份 Rust 正控，核输出与身份负控（V-02，AC-01）。
- [x] T-03 · work · 接 T-01，查同组依赖、锁与完整 metadata，列缺项（V-03，AC-02）。
- [x] T-04 · work · 接 T-02、03，执行轻包与 AV 对照，按首错分派（V-04，AC-02）。
- [x] T-05 · work · 接 T-04，按 §9 留可重建摘要，交首批接收者核一条正控（V-05，AC-03）。
- [x] T-06 · review · 接 T-01～05。独立复核 AC-01～04、从输入到真实消费者的证据、反控、平台排除、警告与遗漏。失败退回对应工作项，记录复审提交和 SD 结论。
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集、核合入身份及下游接收，沉淀规范、修归档链接、对账材料和受保护工作树，按本仓守卫与批量台账办理。

## 9. 复审记录

- 2026-12-17 · stage: new · PLAN-1379 r1 · outcome: pass · next: work（T-01 核实际账户和工具）。仅完成规划核查，未连接 Spark，未执行产品测试。按[指南 §4](../../guides/m35-spark-execution.md)记录后续任务和未验项。
- 2026-12-18 · stage: work (T-01～T-05, `1379-r01` / `1379-r02`) · 采用提交 `auto-lang@9823e5c20d5ad8b0144e4e75c4868c21cd61034d`（`auto-down@48cd962`、`auto-ui@90458ed` 只读同组；`Cargo.lock` SHA-256 `f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1` 检查前后一致；`git status --short` 零改动）：
  - **V-01 / AC-01（主机与工具）**：`Linux 6.11.0-1014-nvidia aarch64`，`Ubuntu 24.04.3 LTS`（Noble），20 CPU，页大小 `4096`，`glibc 2.39`，RAM `130,669,195,264 B`（available ~`54.0 GB`），磁盘可用 ~`3.35 TB`，`NVIDIA GB10 / 580.82.09`，`XDG_SESSION_TYPE=x11`（`DISPLAY` 已设、`WAYLAND_DISPLAY` 未设，GUI 标未验）。工具：`rustc 1.100.1 (20ddd0171 2026-11-25)`（`host: aarch64-unknown-linux-gnu`）、`cargo 1.100.1`、`cc 13.3.0`、`GNU ld 2.42`、`GNU readelf 2.42`、`Python 3.12.3`、`pkg-config 1.8.1`、`sccache 0.17.0`。缺失工具：`cargo-nextest`（rc=101，交 PLAN-1381）、`rg`（rc=1）、`zig`（rc=1，交 PLAN-1386）。
  - **V-02 / AC-01（独立 Rust 正反控）**：`k=4` 编译运行 `host-4`（SHA-256 `a4e4f7e18eb75774c8dad9b0ab18a72c9179b8d0afa6b569590469b4f82db4ae`）ELF64 `AArch64`、动态解释器 `/lib/ld-linux-aarch64.so.1`，exit 0、`14\n`；`k=5` 编译运行 `host-5`（SHA-256 `0f4ecdeccdc571e61f64cb9beb10f1989856d7e959a2f5f4766137613069c064`）ELF64 `AArch64`，exit 0、`17\n`。负控副本将 `elf-4.out` 的 `AArch64` 改为 `Advanced Micro Devices X86-64` 后，`neg-arch-reject` 拒绝（exit 1），原件 `neg-arch-pass` 退出 0。
  - **V-03 / V-04 / AC-02（工作区与单包）**：`cargo metadata --locked --format-version 1 --no-deps`（81 members）与全依赖 `cargo metadata --locked --format-version 1` 均 exit 0；`python3 -B scripts/fixed-tests.py ace-syntax --select-only` exit 0（4 包）；`cargo check --locked -p ace-syntax-runtime --lib` exit 0（1.33s）；`cargo check --locked -p ace-av-core --lib` exit 0（5.34s，受 `cc5db864c9` 原生 AArch64 `platform_io` 支持）。
  - **V-05 / AC-03（交接与第二轮重放）**：独立轮次 `1379-r02` 重跑 `replay-4`（`14\n`）与 `cargo metadata --no-deps` 全过；完整交接见 [plan-1379 报告](../../reports/plan-1379.md)。
- 2026-12-18 · stage: review & merge (T-06～T-07) · outcome: pass：
  - 独立复核所有原始 `.out`/`.err`/`.rc` 产物、ELF 头、`Cargo.lock` 摘要、零产品代码改动与无敏感环境变量泄漏；SD-01 沉淀至 [fixed-regression-baseline-and-ownership.md](../../specs/auto-test-case/fixed-regression-baseline-and-ownership.md)，SD-02 沉淀至 [ace-linux-suite.md](../../specs/auto-test-case/ace-linux-suite.md)，同步 [联合排期](../../design/strategy/v06-m35-delivery-roadmap.md#s0a) 与 [plan-1379 报告](../../reports/plan-1379.md)。
  - 清理：已删 `/home/zpm/github/plan-artifacts/plan-1379`，经 `scripts/check-junctions.sh` 核验 clean 后移除 `lang-1379` 工作树组与 `plan-1379-dev` 分支。

## 10. 待澄清事项

Spark 路径与使用时段以机器负责人提供的实际登记为准。缺少系统包或驱动时先报告最小需求与影响，获得环境维护授权后再变更。
