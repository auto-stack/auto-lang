---
plan_id: PLAN-1572
status: drafting
feature_name: m9-aunix-validation
author: [Codex]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1570]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: []
current_step: 0
total_steps: 4
---

# [PLAN-1572] M9 · M9-A Aunix 目标选择、ELF 与 SysV 验收

## 0. 变更摘要

从 1570 的同版输入制备 GNU x64 工具、用例和对照件，在 Aunix AMD64 验证实例选择、真实降层、执行与失败恢复。交 1573 独立的来宾结果。

## 1. 目标

区分制备机、执行机和产物目标。通用实例与 Spark 的值和拒绝位置对应，平台调用在来宾选择正确实现，实际按 SysV ABI 执行。

## 2. 架构方案

Spark 制备，来宾先核身份与装载，再跑同源工程、受检下游和本机回调。分列宿主侧制备、来宾侧编译或消费、执行和清理。只交叉编译、解析文件或在宿主运行均不算来宾通过。

## 3. 技术栈

Spark Linux ARM64、GNU x64 工具链、VMware Aunix AMD64、ELF64、SysV、AACE、AAV、C/Rust 动态库。

## 4. 需求分析与背景调查

依据 [Design 86 §2.2](../design/86-v06-typed-instances-and-task-lifetimes.md#m9-final)、[最终批路线](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-final)和[模块总览](../specs/overview.md)。

- [平台责任](../design/strategy/v06-m4-m13-platforms.md#m9)和[交接指南](../guides/m35-spark-execution.md#transfer)要求实测。[Linux 原生合同](../specs/auto-ac/linux-native-platform.md)区分静态 ELF 与运行库依赖。[M8.5 来宾](archive/1532-m85-final-closure-and-dual-track-signoff.md)曾缺 rustc 并受宿主路径限制。
- [SDK 包装器](../../scripts/m8_sdk_package.py#L51)接受 GNU x64，但 [Linux 编译时域](../../aac/host/cte-entry/ct_domains_lnx.at)现写 ARM64。按实际执行域核工具，不从文件名推断目标能力。[回调夹具](../../crates/av/examples/prepare_1405.rs)与[消费端](../../crates/av/tests/plan1405_callbacks.rs#L82)可分机制备和执行。

## 5. 详细设计

1. 从 1570 取源码、锁、工具来源、目标及用例。按 §10 先通一例 Aunix 降层和执行。核输入、分支及依赖、目标三元组、对象和入口。讲明哪一步在何处运行，保留 SDK、运行库、链接器和来宾系统代际。
2. 按包外预期核全体摘要、相对路径、ELF 类型、动态加载器、GLIBC、库及搜索路径。静态件按其静态合同验，动态件查实际加载。换目录后冷跑、重开、失败再恢复。执行前拒绝错版及错误架构副本。
3. 本案只改验收入口。共同缺陷连同真实首败交生产方，补齐后与 1571 对版并重验影响面。拒绝用 ARM64 效果、错目标缓存或 RACE 回退填补 AACE 结果。

### 规范增量

无。沿用已交付合同，平台结果和未覆盖项写入 §9 及最终批路线。

## 6. 测试设计

均未执行。Spark 依 [1405 §9](archive/1405-m35-linux-ffi-callback-async.md)复核本期 GNU 交叉环境，使用全新目录。T-02 建 `tests/m9/product/1572/` 下的制备和来宾入口，提取本轮 Cargo 输出中的确切测试程序。不得从旧目录挑二进制。

```bash
# Spark，SDK 和语言工具由 T-01 核定
target=x86_64-unknown-linux-gnu
python3 -B scripts/m8_sdk_package.py --target "$target" --validate-sdk "$SDK"
cargo build --offline --locked -p ace-av --example prepare_1405
target/debug/examples/prepare_1405 "$P/callbacks" "$target"
cargo test --offline --locked -p ace-av --features test-toolchain --test plan1405_callbacks --target "$target" --no-run --message-format=json > "$P/runner.json"
python3 -B tests/m9/product/1572/prepare.py --sdk "$SDK" --work "$P" --out "$P/bundle"
# Aunix，核准收件后，使用来宾实际路径及已核解释器
uname -sm
readelf -hW -lW -dW -VW "$CALLBACK_TEST"
AV_CALLBACK_FIXTURES="$BUNDLE/callbacks" "$CALLBACK_TEST" --exact checked_callbacks_and_close --test-threads=1
"$PYTHON" -B "$BUNDLE/replay.py" --bundle "$BUNDLE" --out "$GUEST_P/m9-a"
```

| 项 | 输入与判据 | 验收 |
|---|---|---|
| V-01 | 核 Aunix Linux x86_64、ELF64 LE、`EM_X86_64` 和真实依赖。独立副本换错架构或换库，记录未执行，原良品仍可启动。1570 V-06 选 Linux 实现得 41，重复当前分支原位拒绝。 | AC-01 |
| V-02 | 重放冻结交接，含 1569 的 440/450、1364 编辑再恢复、460 AAV 得 42、470 原位拒绝。对适用正例追踪到真实降层、ELF 执行值和输出，错约束、活动借用、亲和冲突无违规调用或新产物。分列各后端适用性、首次失败与复跑。 | AC-02 |
| V-03 | 动态文本交接核真实工作线程、一次接收释放和失败回收。另验 1405 的 C/Rust 回调得 6.5、63、45，C 同步回调跨线程拒绝 `foreign.callback-cross-thread`。核关闭后无活租约及合法重开。单独的 ABI 对照不能抵扣受检实例执行。 | AC-02 |

## 7. 验收标准

- AC-01 work · V-01 确认目标、实际加载及选中实现，错误副本具名拒绝。
- AC-02 work · V-02/03 有来宾执行、失败及恢复记录，制备与执行、排除与未跑各自计数。
- AC-03 review · 独立核对同版来源、来宾子项、负控与目标实际行为，追查首败及归因。
- AC-04 merge · 核冻结并集后合回，§9 交 1573 可复建命令和实测摘要，归档并守卫清理。

## 8. 执行步骤

确认后从含 1570 的 Spark `master` 建 `~/autostack/.wt/lang-1572/auto-lang`、`plan-1572-dev`，登记 `P=$HOME/autostack/plan-artifacts/plan-1572` 及来宾对应 `GUEST_P`。与 1571 同源并行，独审后顺次合回。M10 变更另核，不改变冻结输入。

- [ ] T-01 work · 接 1570。核 §10、登记目标、制备并跑 V-01 最小例，AC-01。
- [ ] T-02 work · 接 T-01。补 `tests/m9/product/1572/{prepare,replay}.py`，按 §6 制备、核件、实跑与恢复，AC-01/02。
- [ ] T-03 review · 接 T-02。独立核验来宾和制备机记录及重放，AC-03。
- [ ] T-04 merge · 接 T-03 通过。核合入差异与两端输出，交接后清理，AC-04。

## 9. 复审记录

2027-01-01 · `stage: new` · PLAN-1572 r1 · `outcome: pass`（仅草案编制）。设计基面 `abb849267f`，Spark 取号 `6b6570cf47`。已获规划授权，尚未实施或验收。`next: work` 须确认本案范围并核实前置交付。

2027-01-02 · 用户确认 M9 收官与 M10 分案，PLAN-1572 r1 按 `9fcbd43757` 的 §5～8 实施。`next: work` 待 1570 合入并核实交件。当前未开工。

## 10. 待澄清事项

OS/ABI 负责人 T-01 核实当前来宾、授权交接途径、可用工具和真实降层链。若本机 SDK 只支持预编译消费，记录已跑部分并将缺失能力交生产方。必验路径未跑通时保留待验，不改目标、不放宽预期。
