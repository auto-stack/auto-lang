---
plan_id: PLAN-1383
status: archived
feature_name: M3.5 S1c · AV 与 A2R 原生同源执行
author: [Codex]
created_at: 2026-12-17
updated_at: 2026-12-18
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-av/language-parity.md, docs/specs/auto-a2r/ordinary-language-and-stdlib.md]
new_spec_components: []
touched_goals: []
affects: [auto-av, auto-a2r, auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1383] M3.5 S1c · AV 与 A2R 原生同源执行

## 0. 变更摘要

在 Spark 从相同 Auto 作者输入走 AV 和 A2R 的真实入口。先跑最小对照，再覆盖跨模块、错误、字节、挂起与重试，向 UI 交可复用的开发链。

## 1. 目标

原生 worker 必须执行所选程序。A2R 交已发射 Rust、实际 rustc、对应 ARM64 ELF 和业务值。两端在原承诺内有独立预期和故障对照，禁止缺一端时切换到另一端补绿。

## 2. 架构方案

沿 `crates/auto-lang/src/bin/auto-case.rs` 读真实作者。AV 复用 `crates/av/src/bin/av-worker.rs` 的 case-serve 与真实受检执行。A2R 从 `crates/a2x-worker/src/bin/a2x-worker.rs` 的 daily-emit 到 Rust 文件集、rustc 和独立 ELF。以 `crates/a2x-worker/tests/cases/lang_a2r_1115.rs::run_lang` 为实编对照。

## 3. 技术栈

AutoDown、Rust、Bash、AV、ARM64 GNU 原生工具和 ELF。 [执行指南](../../guides/m35-spark-execution.md)给出证据目录和命令包装。所有拟增入口在完成对应任务前保持未执行。

## 4. 需求分析与背景调查

依据 [v0.6 总路线](../../roadmap-v0.6.md#v06-m35)、[Design 83](../../design/83-spark-native-linux-and-arm64.md#host)、[S1c 排期](../../design/strategy/v06-m35-delivery-roadmap.md#s1c)、[规范总览](../../specs/overview.md)和[AV 语言语义](../../specs/auto-av/language-parity.md)、[A2R 语言与标准库](../../specs/auto-a2r/ordinary-language-and-stdlib.md)。规划基面 auto-lang `b18d7d97e5`，采用时重新核对。

现有 `scripts/prepare_ace_linux.py` 的 _prepare_language_corpus 和 `scripts/ace_linux_suite.py` 的 judge_language_av、judge_language_a2r 展示了既有输入与观察方式。它们按 x86-64 包工作。原生入口复用协议和预期，不接受其预制二进制。A2R 测试曾在缺 rustc 时提前返回，文件后缀 .exe 也不能证明实际文件格式。

**接手条件**　先取 1078、1085、1365、1361 样本。正式执行接 1381 工具选择和 1382 平台层。1375、1377 清单晚到时先预演，接件后复核增量。S3 的 AC 目标尚未交付不阻塞本案。 按[共享文件分工](../../design/strategy/v06-m35-delivery-roadmap.md#writers)交接。用户已批准规划，实施分派后仅改 auto-lang 本案范围。外仓依赖按实际采用提交只读核对，需改动时交责任仓。

## 5. 详细设计

### 5.1 打通受检输入

从 `crates/auto-lang/test/cases/language.suite.ad` 用 identity-inventory 与 migration-inventory v2 取 case、check、主源、虚拟路径、其他源文件、能力与各自预期。主源和同工程文件必须同版。优先复用原生能运行的正式 Case 入口。若整组工具闭包先拉入 Win64，按 1381 交接将已验真实路径注册到显式选择器。只加需要的配方和测试，保留未选清单，禁止伪造 x86 manifest。

AV 记录真实 worker、入口、原始双流、guest outcome 和值。A2R 核 `auto.a2x.rust.language.fileset/1`、文件角色、rustc 的完整命令、可执行体摘要、ELF 头和实际双流。保留产物身份再清理。测试仅输出 generated.rs 或包装层 return 0 不能签收。

### 5.2 样本与判读

- `av.parity.1078.baseline-value` 源为 2+3×4。AV 成功值 14，A2R 退出 0，业务输出 `value:14` 加 LF。隔离副本把 4 改 5，原预期必失败，新预期 17。最后按原输入重跑，防止缓存错命中。
- `av.parity.1085.multifile-call` 从 lib.at 读 answer，原 42。只改兄弟文件为 43，主源不动。核兄弟文件输入身份和新值。再移除被用文件，按实际前端拒绝，不得读取上轮缓存补齐。
- `av.parity.1365.real-cte-call-changed-input` 为 43。`av.parity.1365.branch-selected-ct-io-denied` 命中 cte.capability/denied，不产生被拒绝输出。保持 AV 与 A2R 原阶段。另用 1115 的数字和 NUL 字节样本比较真实结果。
- `av.parity.1090.owned-capture`、`wait-chain-interleave` 的等待、次序和结果按各端原检查判定。读取 1370 的实际交接，核取消后新运行成功。未获支持的回调不在此强行启用。

### 5.3 定位偏差

先比源、模块装配和诊断，后比发射、编译、装载与业务。AV 有值而 A2R 无值时先保存生成物和 rustc 首错，再查输入文件、运行库和目标选择。若多端均错先送共同前端最小样本。不得手改生成代码作为交付。

**下游交接**　将两端构建命令、可执行路径、样本 ID、身份摘要与真实结果交 1384、S2b/c 和 S3e。只报告已覆盖的子集。 合入后同步[联合排期](../../design/strategy/v06-m35-delivery-roadmap.md#s1c)的状态、提交和归档入口。

### 规范增量

下列是拟沉淀内容。review 核实交付范围后才填写前置元数据。仅补实测而未改变合同的部分记原因，不用规划结果替代当前事实。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-av/language-parity.md` | 增加 ARM64 原生 worker 和真实事件的验证边界 | 区分宿主与 guest | AC-01、AC-03 |
| SD-02 | modify | `docs/specs/auto-a2r/ordinary-language-and-stdlib.md` | 补 AArch64 Rust 发射到执行的证据要求及范围 | 识别跨目标误用 | AC-01、AC-02 |

## 6. 测试设计

**全部待执行。** work 逐项给出正反控和原始结果，review 独立核对，merge 验冻结输入与实际影响并集。所有计量都注明平台、准备、发现、运行和清理范围。

| ID | 输入与路径 | 预期及能识别的错误 | 验收 |
|---|---|---|---|
| V-01 | 1078 A/B/A、实际原生 ELF | 14→17→14，原错值预期被识别，实际后端与目标相符 | AC-01 |
| V-02 | 1085 兄弟模块变值和移除 | 42→43，缺模块受控失败，原件恢复后为 42 | AC-02 |
| V-03 | 1365 与 1115 的数值、NUL、非法运算 | 合法值准确，溢出与能力拒绝阶段正确，无无权写入 | AC-02 |
| V-04 | 1090 捕获及等待链、失败后重试 | 实际输出与原顺序一致，后继可用，无上次残留 | AC-03 |
| V-05 | 目标程序缺失或错 ELF 的记录副本 | 在错误路径明确失败，无静默切换。完整选中集合可重建 | AC-03 |

### 操作顺序

在获准的 Spark 原生 Bash 会话、本案专树根目录，先按[指南 §1](../../guides/m35-spark-execution.md)设置已登记的 `M35_SCOPE`、`PLAN_NO=1383` 与新一轮 `RUN_ID`，执行初始化段定义 `P` 和 `run_m35`。

```bash
run_m35 rust rustc -vV
run_m35 av cargo build --locked -p ace-av --bin av-worker
run_m35 a2r cargo build --locked -p ace-a2x-worker --bin a2x-worker
run_m35 parent cargo build --locked -p auto-lang --bin auto-case
run_m35 headers readelf -hW target/debug/av-worker target/debug/a2x-worker target/debug/auto-case
suite=crates/auto-lang/test/cases/language.suite.ad
run_m35 identity target/debug/auto-case identity-inventory --suite "$suite"
run_m35 sources target/debug/auto-case migration-inventory --schema-version 2 --suite "$suite"
run_m35 rustcontrol cargo test --locked -p ace-a2x-worker --test conformance lang_a2r_1115::v01_a_numeric_bounds_exact -- --nocapture
```

上段是基线命令。若目标目录已重定向，从 Cargo 的实际输出取路径。用 1381 已确认工具绑定，在专树对 `target/debug/auto-case run --suite "$suite" --case av.parity.1078.baseline-value --target av --out "$P/one-av"` 重放，另用 `--target a2r` 和新目录重放。核目标行、身份和退出，缺工具先修定位。用同法完成全部样本。需要新增测试目标时先在对应 Cargo.toml 注册。核实际正式选择器，Windows 回归按修改范围补 `case-av-language-parity`、`case-a2r-language-parity`、`ace-av`、`ace-a2x`。改变共享语义时加直接 AC 消费者。

按[指南 §2](../../guides/m35-spark-execution.md#groups)核本次适用固定组。原生入口未就绪时保留诊断，不用选组或编译成功代替实跑。 Windows 只验自身与获准交叉制备，不在 Windows 或 WSL 执行 Linux 用例。

## 7. 验收标准

| ID | owner_stage | 通过条件 |
|---|---|---|
| AC-01 | work | V-01 两端实际运行，产物是 ARM64，值与重试有区分力。 |
| AC-02 | work | V-02、03 多文件、字节与错误身份可追到原作者。 |
| AC-03 | work | V-04、05 无静默切换、残留与缺工具假绿，子集分母完整。 |
| AC-04 | review | 独立重放兄弟文件变更和原始预期错误，核 A2R 真经 rustc。 |
| AC-05 | merge | 冻结职责组通过，移交可重建的开发闭环及未验能力。 |

## 8. 执行步骤

一案一树，预定 `plan-1383-dev`。分组参考 `D:/autostack/.wt/lang-1383/auto-lang` 或宿主已关联的本案专树，Spark 采用经核实的对应原生检出。已有实施树不重复创建。主检出维护本文件。登记 `D:/autostack/plan-artifacts/plan-1383/` 与远端实际路径，区分仓名，沿用下列任务 ID。

- [x] T-01 · work · 核两端程序与清单，先跑 1115 原实编控制（V-01，AC-01）。
- [x] T-02 · work · 接 T-01 和 1381/1382，补原生路径并完成 14/17/14 控制（V-01，AC-01）。
- [x] T-03 · work · 接 T-02，加入模块变更、CT、数值和字节检查（V-02、03，AC-02）。
- [x] T-04 · work · 接 T-02，重放挂起与失败恢复，验证错件及清理（V-04、05，AC-03）。
- [x] T-05 · work · 接 T-03、04，对齐最新候选，跑适用组并交 1384 与 UI 团队（V-01～05，AC-01～03）。
- [x] T-06 · review · 接 T-01～05。独立复核 AC-01～04、从输入到真实消费者的证据、反控、平台排除、警告与遗漏。失败退回对应工作项，记录复审提交和 SD 结论。
- [x] T-07 · merge · 接 T-06。按 AC-05 验冻结并集、核合入身份及下游接收，沉淀规范、修归档链接、对账材料和受保护工作树，按本仓守卫与批量台账办理。

## 9. 复审记录

- 2026-12-17 · stage: new · PLAN-1383 r1 · outcome: pass · next: work（T-01 先取作者，原生闭环等 1381 和 1382）。仅完成规划核查，未连接 Spark，未执行产品测试。按[指南 §4](../../guides/m35-spark-execution.md)记录后续任务和未验项。
- 2026-12-18 · stage: work (T-01～T-05, `1383-r01`～`1383-r04`) · 采用提交 `2f5f69808`（合入 `76526aa08`，来自 `plan-1383-dev` `1283781ae`）：
  - **V-01 / AC-01（编译隔离、workers 与 1078 A/B/A）**：修复 `crates/a2x-worker/src/crun.rs`（`ace_abi::ctool::find_cl` 限定 `#[cfg(windows)]`）与 `crates/a2x-worker/tests/conformance.rs`（`plan1248_c_provider` 限定 `#[cfg(windows)]`）。原生构建 `av-worker`、`a2x-worker`、`auto-case` 均为 ELF64 `AArch64`；`identity-inventory` 核分母 `av=752 RUN`、`a2r=669 RUN`；`lang_a2r_1115::` **15/15 PASS**（0.91s，产物 `a2x_lang_case.exe` 经 `readelf -hW` 为 ELF64 `AArch64`，SHA-256 `0b915baf142636dbdd1393f5d3e949308095fe6ac8b66eb2a414b7bd64001f8a`）。`1078` A/B/A：14 PASS → 改 5 但留 14 oracle 双端 FAIL → 更新 oracle 17 双端 PASS（`auto.a2x.rust.language.fileset/1` + 真实 `rustc` + ELF64 `e_machine=183`）→ 恢复 14 双端 PASS。
  - **V-02 / V-03 / AC-02（1085 多文件与 1365 CTE/拒绝）**：`1085` 原 42 双端 PASS → 仅改兄弟 `lib.at` 为 43，原 oracle 42 FAIL、新 oracle 43 PASS → 移除 `lib.at` 双端于 `parse/source.unsupported` 拒绝（无缓存污染）→ 恢复 42 PASS。`1365` `real-cte-call-changed-input` 与 `branch-selected-ct-io-denied`（`resolve/cte.capability/denied`）双端 PASS。
  - **V-04 / V-05 / AC-03（1090/1370 异步、错件拒绝与固定组）**：`1090.owned-capture`、`wait-chain-interleave`、`recovery-after-error` 与 `1370.async-generic-compose`、`async-borrow-capture-rejects` 双端 PASS。缺失 `missing-av`/`missing-a2r` 与篡改 `e_machine=62` ELF worker 均显式报工具错误失败（退出 2），紧接重试 `1078` 双端 PASS。新增 `crates/{av,a2x-worker}/tests/spark_parity_1383.rs` 并注册 `ace-spark-av`、`ace-spark-a2r`；`infra-fixed` 132/132、`ace-spark-av` 4/4、`ace-spark-a2r` 19/19、`ace-syntax` 175/175 全通过。
- 2026-12-18 · stage: review & merge (T-06～T-07) · outcome: pass：
  - 独立核查 A2R 编译产物真实 `e_machine=183` ELF64 头、`rustfmt --check`（新文件无差异）、新增代码零编译器警告与语料子集分母口径（`752`/`669`）。
  - 合入 `master`（`76526aa08`）后复验 `infra-fixed`（132/132 PASS）与 `cargo t ace-spark-av ace-spark-a2r --prepare-only` / `--run-prepared`（4/4 + 19/19 PASS）。SD-01/SD-02 已沉淀至 [language-parity.md](../../specs/auto-av/language-parity.md) 与 [ordinary-language-and-stdlib.md](../../specs/auto-a2r/ordinary-language-and-stdlib.md)，同步 [联合排期](../../design/strategy/v06-m35-delivery-roadmap.md#s1c) 与 [plan-1383 报告](../../reports/plan-1383.md)。
  - 清理：已删 `/home/zpm/github/plan-artifacts/plan-1383`，经 `scripts/check-junctions.sh` 核验 clean 后移除 `lang-1383` 工作树组与 `plan-1383-dev` 分支。

## 10. 待澄清事项

本案只承诺有原始预期的 AV 与 A2R 样本。若已有语法在新平台暴露兼容缺陷，先追原实现。新增语言规则、额外后端支持或改变 ABI 交对应负责人。
