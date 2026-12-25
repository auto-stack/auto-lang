---
plan_id: PLAN-1469
status: drafting
feature_name: "M6 · Spark Gen1 外部声明准入与受检 ABC"
author: [Codex]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1252, PLAN-1412, PLAN-1449, PLAN-1467]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 6
---

# [PLAN-1469] M6 · Spark Gen1 外部声明准入与受检 ABC

## 0. 变更摘要

给 Spark 上预制的 Gen1 编译器增加独立的外部声明验证入口。用 1093 同源 C/Rust 样本，把受信宿主准备的声明交给真实 Auto 编译器，再由原生消费者重新验证其 ABC。此案到受检 ABC 为止。

## 1. 目标

明确区分“预制件与核准身份一致”“Auto 编译器识别外部调用”“原生验证器接受同一声明”三个事实。在 `debug` 与 `release` 均得到证据，供 [B1 原生执行](../design/strategy/v06-m6-delivery-roadmap.md#services)接手。保持现有 Worker、Bridge、编译期权限和默认产品路径。

## 2. 架构方案

复用 1412 的 GNU ARM64 预制件与 1449 编译器身份校验，生成受控的声明页。以显式、只编译的验证入口调用 `semantic_driver.at`，按独立授权重验外部调用的所有者、目标和签名。不从请求中接受任意库路径或授予脚本加载能力。

## 3. 技术栈

Linux AArch64 GNU、Auto 语义驱动、Rust `ace-aac-gen1-conformance`、`ace-av`、`ace-av-core`、AutoABI、Cargo 离线构建。复用原预算和进程树回收。

## 4. 需求分析与背景调查

[Design 78 §3.1](../design/78-v06-aace-and-product-architecture.md#m6-gate) · [M6 首批](../design/strategy/v06-m6-delivery-roadmap.md#first) · [M5 交接](../reports/plan-1467.md) · [规范总览](../specs/overview.md)

规划基线为 Spark `auto-lang/master@0a43610bb3`。当前授权限规划。确认后只在语言仓实施，产品默认 RACE、显式 AACE，`aace-dev` 只读。外仓按提交只读。Windows、Aunix 和默认切换归 M8.5。

- [1412](../reports/plan-1412.md) 走 `crates/native/src/linux_lang.rs::build_direct_ac_linux_with_foreign`。`crates/av/src/foreign_source.rs::load_provider_for_native` 可读 GNU 预制件。`scripts/spark_parity.py::prepare_provider` 的 `artifact_sha256` 对应共享对象，静态归档需独立绑定。
- [1252 现行合同](../specs/auto-ac/aac-service-boundary.md)中已有 PE 接线。`tests/aac-gen1/src/bin/gen1-worker.rs` 非 Windows 返回 `gen1.foreign`，`crates/aac-bridge/src/execution.rs::run` 对 Spark 外部绑定返回 `bridge.foreign-domain`。`tests/aac-syntax/tests/semantic_foreign.rs` 限 Windows。
- [外部 MIR/ABC](../specs/auto-ac/aac-mir-lowering.md)与 `aac/semantics/foreign_contract.at::admit_foreign_provider_with_spans` 已定义声明、来源和签名。T-01 分别复现实际编译器可达阶段和拒绝层次。与 1468 对齐用例键，已签样本可先独立复现，冻结前与 1468 首版清单对齐。

## 5. 详细设计

1. 新增 `tests/aac-gen1/examples/m6-foreign-admission.rs` 与同名子目录，复用 `tests/aac-gen1/src/lib.rs::admit_compile_from_with_mode` 及已有工具执行设施。验证入口只消费预制件。宿主从已验准备目录冻结包外清单，分列工具/模式、锁、配置、目标、ABI、来源、生成 shim、导出、描述符、共享对象和实际静态库摘要。制备与消费分步，拒绝自证清单及同名替换。
2. 对比 `load_provider_for_native` 实得合同与清单，从 `source_declarations_ref()` 得到确切声明字节和独立授权摘要。依照 Worker 的受限环境给已核准编译器传 `AAC1047_FOREIGN_PATH`、`AAC1047_FOREIGN_AUTHORITY`、`AAC1147_CAPS` 与 stated 标志、输入、报告及 ABC 输出。复用已有受限执行、身份和预算逻辑，禁止回落 Rust 前端生成 ABC。保留 60,000 字节页界及拒绝行为。
3. 消费新生成的 ABC，经 `decode_abc`、`crates/av-core/src/abc_verify.rs::verify_abc_native_foreign` 与实际授权核对。人工预期另验调用数、参数来源、返回约定及函数对应关系。无授权、换入另一提供者、篡改声明或旧输出不得通过。ABC 只作本轮受检输入，不签发可执行许可。
4. 需要修正 Auto 声明投影时限 `foreign_contract.at` 和 `tests/aac-syntax/semantic_driver.at` 的已有约定，保留来源、配额和旧正反例。若需新线格式、共享 MIR 语义或改变 Worker / Bridge 许可，列首败并在扩面前修订计划。交 B1 的是重建步骤、预期与拒绝层次，不依赖待删产物。

合入更新 M6 首批及 B1 所需输入。独立注明原生发射、链接、真实调用尚未验收。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/aac-service-boundary.md | 原有 Windows provider 与 Spark Worker 拒绝 → 补充 Spark 显式只编译入口、声明与 ABC 准入、拒绝和权限上限 | 区分编译证据与执行许可 | AC-01、AC-02、AC-03 |

## 6. 测试设计

全部待执行。work 在专树按 [1407 §6](archive/1407-m35-spark-s3e-arm64-parity.md)只构建 ARM64 三库、worker 和 Linux 示例，按 [1449 指南 §2～3](../guides/gen1-build-modes.md)在本案 `P` 预制两个模式。仅选 1093 的五个键，无需 Python provider 或 x64 制备。样本来自 `crates/auto-lang/test/cases/language/19_ffi/imports-callbacks.case.ad`。拟新增 example 测试以 `M6_PROVIDER_ROOT` 指向本次准备结果，另传独立清单。缺工具、空集合或未生成本轮 ABC 均失败。

```bash
set -e
P="$HOME/autostack/plan-artifacts/plan-1469"
mkdir -p "$P/tmp"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp"
python3 -B scripts/spark_parity.py language --out "$P/ref" \
  --case av.parity.1093.rust-length-not-strlen --case av.parity.1093.rust-empty-value \
  --case av.parity.1093.explicit-c-library --case av.parity.1093.rust-missing-capability \
  --case av.parity.1093.c-header-spelling-rejected
cargo build --offline --locked -p ace-aac-gen1-conformance --example m6-foreign-admission
target/debug/examples/m6-foreign-admission prepare --root "$P/ref/providers" --out "$P/approved.json"
export M6_PROVIDER_ROOT="$P/ref/providers" M6_PROVIDER_APPROVAL="$P/approved.json"
for mode in debug release; do
  export ACE_GEN1_MODE="$mode" AAC1053_GEN1_DIR="$P/$mode"
  cargo test --offline --locked -p ace-aac-gen1-conformance --example m6-foreign-admission -- --test-threads=1 || exit 1
  cargo test --offline --locked -p ace-aac-gen1-conformance --test spark_gen1 -- --test-threads=1 || exit 1
done
cargo test --offline --locked -p ace-aac-bridge --test spark_hosted --test m5_spark_ct_entry -- --test-threads=1
```

- V-01 / AC-01　先审基准产物及工具来源，再由宿主制备清单。无修改重开成功。逐项替换静态库、共享对象、目标、声明来源或模式，保留其他输入。连同局部摘要一起换库仍须被独立清单拦截。
- V-02 / AC-02　`text_byte_len("A中😀\0")`、空串、`c_strlen("hello")` 的独立运行预期为 9、0、5。这里只在既有参考路径核值。Gen1 核真实外部调用、实参字节、签名、权限与两模式同源 ABC。不能把普通入口值记为 Gen1 执行值。
- V-03 / AC-03　缺能力、裸头文件按 1093 对应 `source.foreign-capability`、`source.use-rs.provider` 验，记录各层原始诊断。错页摘要、换同型声明、错所有者、无许可的原生重验逐项拒绝。有效输入恢复后重新编译并重读新件。复跑 `provider_refusals_do_not_poison_a_plain_request`、`crates/aac-bridge/tests/conformance.rs` 的 `bridge.foreign-domain` 拒绝及 1463 实际 CT 用例，确认没有新增执行权限。
- V-04 / AC-04　work、review 定向复验并跑受影响组，merge 冻结 `cargo t ace-aac-gen1 ace-aac-bridge`。如改共享 Auto 源，重制两模式并补 `ace-aac-frontend ace-aac-incremental` 与受影响的语义消费者。静态产物、共享对象、进程和临时文件分别对账。

## 7. 验收标准

- AC-01 · work　同版双模式与两种 provider 可独立重开，错误身份在对应层拒绝。
- AC-02 · work　每个正例真实生成外部调用 ABC，经独立授权重验，保留末尾零字节、空值和 C 对照。
- AC-03 · work　各负控可区分，旧件不能顶替新结果，Worker、Bridge 与 CT 权限保持。
- AC-04 · review / merge　反查实际生产者、冻结验证、核 SD-01 和 B1 交接，不签发原生执行结论。

## 8. 执行步骤

确认后从当时已验 `master` 建 `$HOME/autostack/.wt/lang-1469/auto-lang`（`plan-1469-dev`），核对实际基面、锁与同级依赖。计划簿记留主检出。登记 `P=$HOME/autostack/plan-artifacts/plan-1469`，日志和夹具副本仅存此处。复审沿用同树冻结提交。合回 `master` 后按仓规核对输出、守卫和清理。

- [ ] T-01 work · 复现 1093、旧 Worker 拒绝与两种编译器实况，核 1468 对应行，V-01/03、AC-01/03。
- [ ] T-02 work · 接 T-01，在新增 example 实现独立清单、静态归档及重开校验，V-01、AC-01。
- [ ] T-03 work · 接 T-02，接 Auto 驱动及现有 ABC 验证器，执行 V-02、AC-02。
- [ ] T-04 work · 接 T-03 与 1468 首版样本，补替换、缺权和错误恢复实际测试，重放 V-01～04、AC-01～03。
- [ ] T-05 review · 接 T-04，同树独立检查授权来源、换库反例、真实外部指令与旧拒绝，AC-01～04。
- [ ] T-06 merge · 接 T-05 通过，冻结 V-04、沉淀 SD-01、更新 B1、报告归档与清理，AC-04。

## 9. 复审记录

`stage: new` · `PLAN-1469 r1` · `outcome: pass`（草案已备）· `next: work`（待确认）。尚未实施、实测或独立复审。确认时登记批准版本与提交，按 §8 任务号同步原生任务跟踪器（如有）。执行时记录首败、重放、命令及子项、排除项、分段耗时和证据摘要。复审逐条核 AC、遗漏、绕行、债务、格式与警告。合入前在冻结提交验证，主线批次按实际交付另核。

## 10. 待澄清事项

T-01 由 Gen1 负责人核声明页与目标 profile 的实际可表示性，列首个不兼容字段。若须改变共享语义或扩大权限，先交最小复现与修订方案，未解决前保持 AC-02 未通过。
