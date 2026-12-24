---
plan_id: PLAN-1448
status: executing
feature_name: "M4 · Gen0 通过直接 AC 与 Cranelift 构建 Spark 原生 Gen1"
author: [Codex]
created_at: 2026-12-24
updated_at: 2026-12-24
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-hosted-profile.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 6
---

# [PLAN-1448] M4 · Gen0 通过直接 AC 与 Cranelift 构建 Spark 原生 Gen1

## 0. 变更摘要

2026-12-24 · r2。本案交付 Auto/Native 的标准 AC → Cranelift 路径，供 1449 的 `debug` 使用。独立探针不增加公开模式，也不接 rustc 的其他代码生成后端。

2026-12-24 · r1。用户同意优先验证跳过 A2R 和 rustc 的 Gen1 制备路径。本案可立即与 [1447](1447-m4-aace-gen1-preparation-cache.md) 独立开工，交可执行的编译器与真实来源证据。

## 1. 目标

在 Spark Linux ARM64 上用 Gen0 的直接 AC 构建与现有 compile-only 同源的完整语义入口。运行这个新 ELF 处理原始 Auto 用例，取得可独立核对的报告、错误和 ABC，供 [1449](1449-m4-aace-gen1-build-modes.md) 接入 `debug`。

## 2. 架构方案

保留 `probe-native-compile` 旧入口，新增独立的 Spark 探针路径。输入为 `semantic_modules()` 加 `COMPILE_DRIVER_SOURCE`，经 Linux AC 装配、检查、降层、MIR 准入、Cranelift、ELF 发射与 LLD 链接。用实际 ELF 的摘要、进程和输出证明运行者。基线 A2R 在隔离目录独立制备，仅作对照。

## 3. 技术栈

Rust Gen0、Auto 语义驱动、`ace-aac-host-conformance`、`ace-native`、现有 Cranelift 和 ARM64 运行库。只需 stable。Rust 用于构建 Gen0 和探针，限制 A2R、rustc 的范围是该探针生成 Gen1 的阶段。

## 4. 需求分析与背景调查

[Design 78 §2.2](../design/78-v06-aace-and-product-architecture.md#m4-gen1) · [M4 第五批](../design/strategy/v06-m4-delivery-roadmap.md#gen1) · [规范总览](../specs/overview.md) · [1406 复建](archive/1406-m35-spark-aac-native.md) · [Host 规范](../specs/auto-ac/aac-hosted-profile.md) · [Linux 原生平台](../specs/auto-ac/linux-native-platform.md)

- 已核 `aace-dev@68a8f25d8`。`tests/aac-gen1/src/lib.rs::compile_gen1_compile` 走 A2R。旧 `src/bin/probe-native-compile.rs` 取 `gen1_modules()` 全树，调用 `build_hosted_collections_checked`，其链接路径发射 COFF，失败可打印后正常返回。空退出码、boot 和全树探针都不证明当前 Spark 入口。
- 1053 曾记录 `core_atom_bound.bind_body` 分析约 34 MiB，普通限额 16 MiB。后续源码已拆分函数。[1143](../specs/auto-ac/aac-certification.md) 的 Windows 固定点和 [1404](../reports/plan-1404.md) 的 ARM64 能力不能判定当前入口成功或失败。先在冻结版定位第一处拒绝。
- 独占 `tests/aac-gen1/src/bin/probe-native-compile.rs` 和新增同级子目录 `probe-native-compile/` 的实现、测试。可在 `crates/native/src/linux_lang.rs`、相应 ARM64 发射与运行库范围修复经实测定位的必要缺口，逐项补最小反例并复核其他消费者。写前核并发所有权。只读 `lib.rs`、`prepare-gen1.rs`、`gen1-worker.rs`、语义模块和 1430/1446 在途文件，不改 Cargo 清单、锁、共享准入及 1447 缓存。不依赖 1430、1432、1447、Parser 或 M5 交付。

## 5. 详细设计

1. 枚举并对比 A2R 与直接 AC 的模块名、内容、入口、标准库、能力、预算、目标与 provider。用户编译器主体逐份同源，后端专属库差额逐项列明。不得删模块、切换为缩减 driver 或将用例交给 Gen0。
2. 参照 `crates/aac-bridge/tests/spark_hosted.rs`，从 `sys_product_backend(..., AssemblyBackend::Ac)`、`build_stdlib_ac_linux_for_target(TargetDesc::LINUX_AARCH64, ...)` 起核实际入口名、可达导入及授权，使用真实运行库与链接器。验证 `Ready`、链接凭据、ARM64 ELF、依赖与实际运行。逐阶段保留拒绝类别、函数、开销与限额。新探针路径失败须非零退出，不能留下可消费成功记录。
3. 保持 `MAX_VERIFY_ANALYSIS_BYTES`、ABC 上限、所有权检查、平台权限、陷阱、清理和时限。不得冒领 AGE 能力。若超过预算，先定位当前热点及触发输入。需要改共享 HIR、语义模块、验证合同或跨案文件时按 §10 交接，保留失败重放，不能标交付。
4. 探针交独立产物与结构化记录，至少含来源提交、模块清单摘要、实际编译路径（直接 AC）、代码生成后端（Cranelift）、目标、运行库、工具、授权、链接凭据摘要、ELF 摘要、分段耗时及失败阶段。成功仅在输出完整后发布，坏目标、丢件、超时须停止并回收。禁止伪造旧 `compile.manifest`。交 1449 的是可在新专树从源码复建的入口与记录格式，正式发布和 Worker 接线归 1449。
5. 合入时更新 M4 第五批本行与 Design 78 对应范围，保留全树自举、整套 AACE 和平台验证的原边界。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/aac-hosted-profile.md | 从 ARM64 Host 客户端扩至经直接 AC 实际构建并执行的 Gen1 语义入口，列明能力、拒绝和未开放面 | 分开宿主工具与其编译出的用户目标 | AC-01、AC-02 |

## 6. 测试设计

进度与实测范围见 §9。按 1406 §9 在本案独立准备工具和三库。先执行 `cargo test --offline --locked -p ace-aac-bridge --test spark_hosted -- --test-threads=1` 验环境，另以 `target/debug/prepare-gen1 "$P/reference"` 建原始对照。T-01 后运行下列拟交入口。

```bash
cargo build --offline --locked -p ace-aac-gen1-conformance --bin probe-native-compile --bin abc-av-run
cargo test --offline --locked -p ace-aac-gen1-conformance --bin probe-native-compile
target/debug/probe-native-compile --spark-compile "$P/native"
```

| 用例 | 操作及独立判据 | 验收 |
|---|---|---|
| V-01 | 核对主体闭包及实际发射链。预构建工具后隔离 Rust 生成物、rustc 和旧编译器，记录生成阶段子进程及后端调用，同时核实直接 AC 与 Cranelift 两项身份。单写 `debug` 标签不能代替实际生成证据。ELF 头、链接库、授权和运行中的映像与本轮记录一致。拦截直接发射必须失败 | AC-01 |
| V-02 | 对新 ELF 经 `run_compile_case` 或等价受控进程执行 `AAC1047_HIR=mir`。输入 `fn main() int { return 2 + 3 * 4 }` 及返回 257 的变体。核 `MIR aac.base-mir/1` 声明长度与本次 ABC 字节数。以 `target/debug/abc-av-run <abc> [owner-module]` 按真实 owner 验证并在 AV 独立执行，读取 JSON 的 `value` 为 14、257。核来源、摘要和报告随输入改变，不能只看进程低字节 | AC-02 |
| V-03 | 在 `verify` 和 `mir` 分别引入未定义名 `missing_name`，报告须有 `ERROR`。对照原文和同版基线核错误阶段、原因及适用的作者跨度，原目录残留的有效 ABC 不得被复用。随后重跑合法例得 14。改变一次语义输入，比较基线与原生的报告、受检结果和 ABC，保留非预期差异 | AC-02 |
| V-04 | 错架构或缺运行库、缺实际所需权限、链接失败、错 ELF、取消各有可辨拒绝，无冒用上次成功件，无半成品准入。恢复原条件后重建并运行。核资源边界未上调，旧探针调用保持兼容 | AC-01、AC-02 |
| V-05 | 同输入、同预算、全新目录成对测原基线和直接 AC。分报检查、降层与验证、发射与链接、启动、单例和连续小批时间，列次数、中位和范围。保留变慢样本，交 1449 判断适用场景 | AC-02 |

work、review 跑定向用例及 `cargo t ace-aac-gen1 ace-aac-host ace-aac-bridge ace-native`，若真实改动涉及 lowering 或 AV 补 `ace-lowering`、`ace-av` 和相应消费者。merge 核冻结并集。单列排除与空集。`spark_hosted` 的小客户端结果仅证明环境。

## 7. 验收标准

- AC-01 · work · V-01、04 证明 Gen0 将完整同源语义入口直接编译为可执行 ARM64 ELF，未调用 A2R 或 rustc 生成 Gen1，授权和预算不放宽，无失败回退。
- AC-02 · work · V-02～05 真实使用该编译器，正反例、ABC、恢复和独立执行符合判据，交可复建命令、直接 AC 与 Cranelift 的来源清单和性能实测。仅识别阻塞不算通过。
- AC-03 · review · 独立重建，复核源闭包、实际调用及清单，另选 `81 - 38` 验 43，复现一个拒绝和一次恢复，核 SD-01、告警、格式、遗漏和限额。
- AC-04 · merge · 冻结复验通过，交可单独合入的提交和新树复建方法，未依赖 1447 工件。

## 8. 执行步骤

仅在 Spark 实施。开工时从含已核输入的 `aace-dev` 显式创建 `plan-1448-dev` 专树 `~/.codex/worktrees/lang-1448/auto-lang`，记录起点和差额。登记 `P=~/autostack/plan-artifacts/plan-1448`，缓存、临时输入、收据和日志限本案目录，不建链接。计划簿记留在 Spark `master`。按下列编号跟踪，完成时在 §9 记录命令、提交、首败、复验、数量、排除与耗时。

- [ ] T-01 · work · 在 `probe-native-compile.rs` 增加 Spark 独立参数和闭包对照，核平台入口及原始阻塞。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，在新子目录接直接装配、MIR、Cranelift 与 ELF，定位并修复 §4 内必要缺口，记录真实链接身份与失败。V-01、04，AC-01。
- [ ] T-03 · work · 接 T-02，新增探针进程与 ABC 断言、拒绝后恢复和禁回退反控。V-02～04，AC-02。
- [ ] T-04 · work · 接 T-03，完成 §6 分组与对照计时，在 `docs/guides/gen1-direct-ac.md` 交复建入口和适用边界。V-05，AC-01、02。
- [ ] T-05 · review · 接 T-04，独立重放并核完整来源和限额，记录结果。AC-03。
- [ ] T-06 · merge · 接 T-05，核冻结并集和批量回归到期，合入 `aace-dev`，落实 SD-01、路线、归档及守卫清理。AC-04。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1448 r1 · outcome: pass · next: work / T-01。用户同意第五批方案。仅完成立案，§6 未执行，当前直接 AC 能否通过仍待实测。范围见 Design 78 §2.2 与本案 §1～8。

2026-12-24 · stage: new · PLAN-1448 r2 · outcome: pass · next: work / T-01（可与 1447 并行）。按用户确认的两种构建模式修订 [Design 78 §2.2](../design/78-v06-aace-and-product-architecture.md#m4-gen1) 与本案交接及验收。仍为 drafting 0/6，未实施、未运行 §6。

2026-12-24 · stage: work · PLAN-1448 r2 · 进度核对。Spark 已从 `aace-dev@3833e43316` 建立 `plan-1448-dev` 专树，已开始准备 ARM64 运行库，待核对闭包与原生入口。T-01 执行中，0/6，尚未记入验收结果。

2026-12-24 · 在途核对（14:50，Spark）。原探针首拒 `mir.mut-conflict`。专树的 `native/direct-ac-record.json` 已记录 `direct-ac`、`cranelift` 和 AArch64 ELF，输入 66 个模块，装配后 94 个。V-02/03 开发对照中，14 和 257 的 ABC 分别为 280 B 和 140 B，均与原路径逐字节相同，AV 执行值一致。错误输入报 `bind.unresolved`，合法重试得 14。V-05 三组直接生成耗时 102.76、100.41、103.54 s，原路径为 101.04、100.77、103.99 s。只有原路径启用 `strace`，当前样本未显示明显提速。待汇总隔离与拒绝验证、固定组和同条件计时。以上为未提交版本的局部记录，§8 暂记 0/6。

## 10. 待澄清事项

无开工阻塞。若发现跨案共享源码或合同缺口，由本案负责人提交最小重放、首拒点、所需改动和影响，交对应模块负责人协同或由 Spark 另案修复。阻塞仅影响本案对应步骤及 1449，修复合入后原树同步重跑，1447 继续。
