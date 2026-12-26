---
plan_id: PLAN-1502
status: archived
feature_name: "M7 B3 · AAV 完整执行语义、M6 宿主原语、AGE 受检事件与 AAC CTE 接管"
author: [Antigravity]
created_at: 2026-12-26
updated_at: 2026-12-26
plan_revision: 1
priority: P0
depends_on: [PLAN-1498]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-av, auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1502] M7 B3 · AAV 完整执行语义、M6 宿主原语、AGE 受检事件与 AAC CTE 接管

## 0. 变更摘要

在 `PLAN-1498`（纯 Auto `aav/` 4,228 行核心解释器）的基础上，补齐 **AAV 完整执行语义**（浮点 `f32`/`f64` 与无符号 `u64 >= 2^63`、闭包与捕获环境、`Variant`/枚举/模式匹配、`try/catch/finally` 异常与展开清理、协作任务/生成器状态机、集合/Map/对象/模块全局、M6 显式宿主原语接缝、AGE `M4CE/1` 受检事件派发与驻留状态更新），对齐 `av.resource.instr-steps` 诊断码，并**以真实原生编译的纯 Auto AAV 接管 AAC 的 CTE 编译期执行路径**（满足 [Design 59 §4.1](../design/59-aac-native-bootstrap-and-compiler-subject.md#amp-bootstrap)），在 `language.suite.ad` 扩展样本、AGE Counter/Panel 与 AAC CTE 上全量差分对拍 Rust `ace-av`（零 Rust 整段解释代跑）。

## 1. 目标

完成 [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md) 对 AAV 的全部核心交付判据：
1. `aav/` 纯 Auto 源码完整覆盖浮点、闭包、异常展开、`Variant`/对象、集合与模块全局，与 Rust `ace-av` 全量差分一致；
2. `aav/` 支持 AGE 受检事件会话（装载已发布 ABC、多实例隔离状态更新、零参/带参事件派发、非法实参拒并保旧）；
3. 交付 **AAV CTE 执行桥（`aav/cte/` + 显式宿主入口）**：让 AAC 的受检编译期求值（含 `19+23=42`、复合 CT 计算、未授权 CT 外部调用 `= 0` 拒绝、超预算拒绝）由真实纯 Auto AAV 执行而非 Rust `ace-av` 解释器代跑！

## 2. 架构方案

1. **扩展纯 Auto `aav/` 模块树**：
   - `aav/core/{abc_decode,value,exec}.at`：补齐浮点 IEEE-754、`u64` 全域算术、闭包环境对象、`Variant` 构造/判别/投影、`Invoke`/`Raise`/`LangFail` 异常展开（严格触发 `finally` 清理并保证 `LIVE_ALLOCS == 0`）、模块全局表、Map/Object/Slice/Array 扩展指令，并将 fuel 诊断码对齐为 `av.resource.instr-steps`（同步收口 PLAN-1498 复审的 4 条非阻断打磨建议）。
   - `aav/host/age_session.at`：纯 Auto AGE 多实例受检事件执行器（执行 `M4CE/1` 已发布组件 ABC，返回精确模型槽位快照，越界/坏实参原子拒绝保旧）。
   - `aav/host/cte_exec.at`：纯 Auto CTE 受检执行入口（读取 `AQ01` 风格定型 CT 执行请求与权限掩码，严禁任何未授权外部调用，输出确定性 `AR01` 冻结结果与读集/资源统计）。
2. **Rust 侧仅做显式宿主服务与差分/CTE 集成验证**：
   - 扩展 `crates/av/examples/prepare_m7_aav.rs` 编译完整 `aav/` 为静态 ELF64 AArch64（零 `PT_INTERP`/零 `PT_DYNAMIC`/零禁止 Rust 解释符号）；
   - 新增 `crates/av/tests/m7_aav_full_diff.rs` 覆盖浮点/闭包/异常/枚举/全局/AGE 事件/CTE 接管与负控（含 AAC CT 请求经真实纯 Auto AAV 返回 `42` 且未授权外部调用被执行前拒绝、计数 `= 0`）。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、纯 Auto（`aav/`）、Direct AC 静态链接、`crates/av` 差分验证与 M6 冻结 ABC/CTE 契约。保持默认 RACE 与 `aace-dev` 只读。

## 4. 需求分析与背景调查

- [PLAN-1498 报告](../reports/plan-1498.md) · [PLAN-1498 复审](../reviews/plan-1498.md)（4 条明确打磨项） · [M7 专项路线图](../design/strategy/v06-m7-delivery-roadmap.md#batch2) · [Design 59 §4.1](../design/59-aac-native-bootstrap-and-compiler-subject.md) · [M6 签收清单](../guides/m6-service-signoff-checklist.md)（`SVC-05`/`07`/`09`/`10`）

## 5. 详细设计

1. 收口 PLAN-1498 复审观察项：`av.resource.instr-steps` 对齐、`format_value` 尊重 `v_strview` 切片范围、`validate_structure` 补全 `variant_*`/`list_field_*`/`term_invoke`/`op_list_new` 边界校验。
2. 补齐 `aav/` 浮点、`u64` 全域、闭包、异常 `try/catch/finally`、`Variant`/枚举、模块全局、对象/Map 与有界协作调度原语。
3. 实现 `aav/host/age_session.at`（Counter / Panel 多实例事件派发与坏实参保旧）与 `aav/host/cte_exec.at`（AAC 编译期定型执行与零外调隔离），经 `aav_main.at` 子命令暴露（`run` / `age-dispatch` / `cte-eval`）。
4. 在 `crates/av/tests/m7_aav_full_diff.rs` 实跑全部新增差分、AGE 与 CTE 接管验证（每例 `<= 10.000s`，零隐式编译，`LIVE_ALLOCS == 0` & `MN-COLL live == 0`）。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/guides/m7-bootstrap-inventory.md` | Before: AAV 仅交付基础内核（4 文件），CTE 仍由 Rust AV 承担；After: 纯 Auto `aav/` 完整覆盖浮点/闭包/异常/全局/AGE 事件并支持接管 AAC CTE 执行路径 | 达成 M7 AAV 全语义与 CTE 接管退出判据 | AC-01, AC-02, AC-03 |

## 6. 测试设计

- V-01 / AC-01：静态 ELF64 AArch64 `aav` 零 `PT_INTERP`/零 `PT_DYNAMIC`/零禁用 Rust 解释符号；`aace-module-dependencies.py --check` `0 forbidden`。
- V-02 / AC-02：`m7_aav_full_diff` 覆盖浮点/全域 `u64`/闭包/异常 `try-catch-finally`/`Variant`/模块全局/集合，与 Rust `ace-av` 100% 一致，所有退出路径 `LIVE_ALLOCS == 0`。
- V-03 / AC-03：AGE 多实例受检事件（Counter `Add(7)`/`Reset`、Panel 双实例隔离、坏实参保旧）与 AAC CTE 接管（`19+23=42`、复合 CT 表达式、未授权外部调用拒且外调数 `= 0`、超 fuel 拒）全绿。
- V-04 / AC-04：原 `m7_aav_core_diff`（9/9）零回归，受影响固定组 `ace-spark-av` PASS，每单测 `<= 10.000s`。

## 7. 验收标准

- AC-01 · work：纯 Auto `aav/` 完整语义内核经 Direct AC 静态 ELF64 编译且字节可复现、零 Rust 解释符号。
- AC-02 · work：扩展语言语义 + AGE 多实例受检事件与 Rust `ace-av` 全量差分一致，全退出路径零泄漏。
- AC-03 · work：真实纯 Auto AAV 接管 AAC CTE 求值正反例全绿（含未授权零外调与超预算拒控）。
- AC-04 · review / merge：独立复审验证重建、符号审计、差分与固定组通过，合入 `master`、沉淀 SD-01 并归档清理。

## 8. 执行步骤

- [x] T-01 work · 审计 `av-core` 浮点/闭包/异常/全局/AGE/CTE 冻结指令与协议，收口 PLAN-1498 4 条打磨建议。
- [x] T-02 work · 扩展 `aav/core/` 完整执行语义并新增 `aav/host/age_session.at` 与 `aav/host/cte_exec.at` 及 CLI 子命令。
- [x] T-03 work · 扩展 `prepare_m7_aav.rs` 与新增 `crates/av/tests/m7_aav_full_diff.rs`，跑通全部扩展差分、AGE 与 CTE 接管正反例。
- [x] T-04 work · 跑通 `m7_aav_core_diff` + `m7_aav_full_diff`（每例 `<= 10s`）、`aace-module-dependencies.py --check` 与 `rustfmt --check`，提交专树 `plan-1502-dev`（`.wt/lang-1502`）。
- [x] T-05 review · 同树独立复审纯 Auto 实现、ELF64 符号审计、全量差分、AGE/CTE 接管与负控，提交 `docs/reviews/plan-1502.md`。
- [x] T-06 merge · 变基跑通冻结固定组（`ace-spark-av`），合回 `master`，沉淀 SD-01，发布报告并归档清理。

## 9. 复审记录

- `stage: new` · `PLAN-1502 r1` · `outcome: pass` · `next: work`（`PLAN-1498` 已归档，立即并行启动）。
- `stage: final` · `PLAN-1502 r1` · `reviewed_commit: e124aedafc`（复审提交 `8f121a9b08`）· `outcome: pass` · [复审记录](../reviews/plan-1502.md) · [交付报告](../reports/plan-1502.md)。

## 10. 待澄清事项

无阻断项；在 M7-C2/C3 阶段将 `aav/` 全树纳入 AA2R 自译与无 Auto 种子恢复。
