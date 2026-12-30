---
plan_id: PLAN-1541
status: execution_done
feature_name: "AA2C-01 · 纯 Auto C 后端奠基：受检 HIR 消费、基础语句与标量 C11 发射器及 RA2C 61 例双轨对拍"
author: [Antigravity]
created_at: 2026-12-30
updated_at: 2026-12-30
plan_revision: 1
priority: P0
depends_on: [PLAN-1499]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-a2c]
current_step: 5
total_steps: 5
---

# [PLAN-1541] AA2C-01 · 纯 Auto C 后端奠基：受检 HIR 消费、基础语句与标量 C11 发射器及 RA2C 61 例双轨对拍

## 0. 变更摘要

按 [Design 87 · AACE 纯 Auto C 后端（AA2C）](../design/87-aace-aa2c-architecture.md) 与 [AA2C 分期交付路线](../design/strategy/v06-aa2c-delivery-roadmap.md) 的 Phase 1（`AA2C-01`），在新建目录 `aa2c/` 中以纯 Auto 源码建立 **AA2C（Auto-implemented A2C）** 基础标量与语句后端：
- 直接复用与 `aa2r/` 相同的 `auto.hir.checked/1` 受检 HIR 线格式（严格 fail-closed 校验 + 纯 Auto SHA-256），零回调 Rust `crates/a2x-c`；
- 实现完整标量与基础语句 C11 发射器（`i32`/`bool`、`let`/`var` 赋值、算术/比较/短路逻辑、`if`/`else`、`for`/`break`/`continue`/`return`、函数调用源序物化、checked 溢出/除零/取余陷阱、`trace` 标记、卫生 `fn_`/`lN_` 命名）；
- 生成确定性的 freestanding C11 文件集（`a2x_c_runtime.h` + `generated.c` + `main.c` + `manifest.json`），在 Spark Linux ARM64 上通过原生编译的 `aa2c` 静态 ELF64 可执行体，对 `a2c-hir-scalar-921`（C01–C03）、`legacy_a2c_parity_1297`（3 例循环）与 **61 例 `scalar_semantics` 冻结语料** 进行 **AA2C vs RA2C（`crates/a2x-c`）双轨真实 `gcc -std=c11 -O2 -Wall -Werror` 编译运行对拍**。

## 1. 目标

1. 建立纯 Auto `aa2c/` 模块树（可由 Direct AC 编译为 Spark Linux ARM64 静态 ELF64 二进制，零 PT_INTERP / 零回调 `crates/a2x-c`）；
2. 实现标量与基础语句的确定性 C11 发射（同输入双次发射 SHA-256 逐字节一致，零手改生成 C 代码）；
3. 实证 AA2C 与 RA2C 在 61 例 A2X 标量语料 + C01–C03 + 循环用例上经真实 `gcc -std=c11 -O2 -Wall -Werror` 编译运行后，输出值、陷阱名称与 stderr trace marks 100% 字节一致，且 `generated.c` 通过 `-ffreestanding -Wall -Werror` 严苛语法门禁；
4. 非法/未受检/截断 HIR 输入在写出任何 C 文件或建目录前 fail-closed 拒绝（零半成品输出）。

## 2. 架构方案

1. **纯 Auto 目录布局（`aa2c/`，镜像 `aa2r/`）**：
   - `aa2c/core/hir_input.at`：解析与校验 `auto.hir.checked/1`（首行 `AA2R_HIR\t1`、`STATUS\tchecked`、`END` 完整性、表 ID 边界）+ 纯 Auto 原生 i64 SHA-256；
   - `aa2c/core/c_runtime.at`：发射版本化 freestanding `a2x_c_runtime.h`（与 RA2C `crates/a2x-c/src/runtime.rs` 同语义、兼容 `-ffreestanding`）与宿主 `main.c` 包装器；
   - `aa2c/core/c_emit.at`：Checked HIR → 确定性 C11 标量/基础语句发射器（源序参数物化、分支内短路、checked 算术、`INT32_MIN` 安全表达式、`for (;;)` 循环、`trace` 标记）；
   - `aa2c/core/project_emit.at`：写出 `a2x_c_runtime.h`、`generated.c`、`main.c`、`manifest.json`（`auto.a2x.c.aa2c.fileset/1`）并校验零半成品；
   - `aa2c/driver/aa2c_main.at`：独立纯 Auto CLI（`aa2c emit <hir> <out>`、`aa2c check <hir>`、`aa2c version`）。
2. **构建与双轨对拍夹具**：
   - `crates/av/examples/prepare_aa2c_native.rs`：使用 Direct AC 将 `aa2c/` 编译为 Spark ARM64 静态 ELF64 `<OUT>/aa2c`；
   - `crates/a2x-c/tests/aa2c_scalar_parity.rs`：对 `a2c-hir-scalar-921`（3 例）、`legacy_a2c_parity_1297`（3 例）与 `scalar_semantics` 冻结标量语料（61 例），分别经原生 `aa2c` 与 Rust `ace-a2x-c` 发射 C11，调用真实 `gcc -std=c11 -O2 -Wall -Werror` 编译并执行，逐字节比对 stdout/stderr/exit code 及独立 oracle，另含 freestanding 检查、双发射确定性与坏 HIR 负控。

## 3. 技术栈

Spark Linux ARM64（`aarch64-unknown-linux-gnu`）、Auto 语言（`aa2c/*.at`）、`auto.hir.checked/1` 受检 HIR、Direct AC（`ace-native` + `ld.lld`）、GCC 13.3（`-std=c11 -O2 -Wall -Werror` / `-ffreestanding`）、Rust `ace-a2x-c` 参考实现。

## 4. 需求分析与背景调查

- 设计与路线：[Design 87](../design/87-aace-aa2c-architecture.md) · [AA2C 交付路线](../design/strategy/v06-aa2c-delivery-roadmap.md) · [auto-a2c 标量合同](../specs/auto-a2c/scalar-hir-backend.md)
- 兄弟先例：[PLAN-1499](../plans/archive/1499-m7-aa2r-core-transpiler-foundation.md) 已验证纯 Auto `aa2r/` 通过 Direct AC 编译为静态 ARM64 ELF64 并在离线环境与 `ace-a2x-rust` 同源对拍。
- 实施范围：仅 Spark Linux ARM64，不修改 RACE 默认构建、不改动 `crates/a2x-c` 现有语义、不改动 `master` 上与本案无关的文件；`PLAN-1541` 构建产物外置至 `/home/zpm/autostack/plan-artifacts/plan-1541/`。

## 5. 详细设计

1. **HIR 消费边界**：直接复用 `auto.hir.checked/1` 文本表格式（`MODULE` / `TYPE` / `DEF` / `BODY` / `END`），Phase 1 显式校验并仅接受标量类型（`i32`/`int`、`bool`、`unit`/`void`）及标量语句/表达式；遇到尚未实现的 Phase 2+ 特性（如 `Record`/`Str`/`List`/`Variant`/`FFI_FN`）时在写出文件前以结构化 `AA2C_REJECT:UNSUPPORTED:...` fail-closed 拒绝。
2. **C11 发射语义对齐**：
   - 所有函数统一返回 `a2x_result`（`{ int32_t value; a2x_trap trap; }`）；`bool` 返回通过 `0`/`1` 编码到 `a2x_result.value`（与 RA2C 一致）；
   - `let`/`var` 局部变量集中声明于函数体顶部并按源序初始化；
   - 二元算术 `+ - * / %` 与一元 `-` 经 `a2x_add/sub/mul/div/rem/neg` 计算并在每步检查 `trap != A2X_TRAP_NONE` 立即返回；
   - `&&` / `||` 先物化左操作数 `t_lhs`，仅在需要时于 `if (t_lhs)` / `if (!t_lhs)` 块内求值右操作数；
   - 函数调用先按源码从左到右求值每个实参至独立临时量 `t_arg_i`，全部无陷阱后再调用 `fn_<name>(...)`；
   - `for cond { ... }` / `loop` 发射为 `for (;;)` + 条件物化 `if (!t_cond) { break; }`，原生映射 `break` / `continue` / `return`；
   - `trace` / `mark` 语句按触发时刻调用 `a2x_mark(code)` 输出至 `stderr`（与 RA2C `scalar_semantics` 一致）。
3. **Host 与 Freestanding 双重洁净**：
   - `a2x_c_runtime.h` 仅依赖 `<stdbool.h>` 与 `<stdint.h>`（不引入 `<stdio.h>`/`<stdlib.h>`），`a2x_mark` 在 `#ifdef A2X_HOST_MARKS` 下由 `main.c` 提供，保证 `generated.c` 天然通过 `-std=c11 -ffreestanding -Wall -Werror`；
   - `main.c` 提供统一宿主入口，输出 `value:<i32>\n` 或 `trap:<name>\n`（退出码 `0` 表示 value，`1` 表示 trap，对齐 RA2C 字节协议）。

### 规范增量

本案为 AACE 内部新增纯 Auto 试验后端 Phase 1（显式启用，不改变公开 CLI、RACE 默认路径或既有 `docs/specs/auto-a2c/` 合同），暂无对外稳定 Spec 契约变更。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|

## 6. 测试设计

- `V-01 / AC-01`（纯 Auto 原生二进制构建）：`cargo run --offline --locked -p ace-av --example prepare_aa2c_native -- /home/zpm/autostack/plan-artifacts/plan-1541/aa2c-bin`，验证生成静态 ARM64 ELF64 `aa2c` 且 `aa2c version` 输出 `aa2c/1 pure-auto-scalar`。
- `V-02 / AC-02`（61+6 例 AA2C vs RA2C 双轨实编实跑对拍）：`M7_AA2C_BIN=... cargo test --offline --locked -p ace-a2x-c --test aa2c_scalar_parity`，覆盖 `a2c-hir-scalar-921`（C01–C03）、`legacy_a2c_parity_1297`（3 例循环）与全部 61 例 A2X 标量语料，每例真实 `gcc -std=c11 -O2 -Wall -Werror` 编译运行，逐字节比对 AA2C、RA2C 与独立 oracle（含溢出/除零/取余陷阱、短路极性、参数求值序与 stderr marks）。
- `V-03 / AC-03`（Freestanding 零告警 + 双发射确定性 + 坏 HIR fail-closed）：对生成 `generated.c` 执行 `gcc -std=c11 -ffreestanding -Wall -Werror -fsyntax-only`；同输入双次发射逐文件 SHA-256 严格一致；坏头/未受检/截断/越界/未支持类型 HIR 返回非零且输出目录零半成品。
- `V-04 / AC-04`（既有 RA2C 无回归 + 模块边界守卫）：`cargo test --offline --locked -p ace-a2x-c` 全绿，且工作树干净、产物全部位于外部 `plan-artifacts/plan-1541/`。

## 7. 验收标准

- `AC-01`（work / review）：`aa2c/` 纯 Auto 源码（零回调 `crates/a2x-c`）可编译为 Spark ARM64 静态 ELF64 可执行体。
- `AC-02`（work / review）：61 例 A2X 标量语料 + C01–C03 + 3 例循环经 AA2C 与 RA2C 双轨发射并由真实 `gcc -std=c11 -O2 -Wall -Werror` 编译执行，结果与独立 oracle 100% 字节一致。
- `AC-03`（work / review）：`generated.c` 通过 `-std=c11 -ffreestanding -Wall -Werror`；双次发射 SHA-256 同一；5 类坏 HIR 负控 fail-closed 且零半成品。
- `AC-04`（review / merge）：`ace-a2x-c` 全量测试通过、专树提交干净、计划与文档同步更新。

## 8. 执行步骤

- [x] T-01 work · 创建隔离实施树 `/home/zpm/autostack/.wt/lang-1541/auto-lang`（分支 `plan-1541-dev`，基线 `156b6f3ba1`），核对 `aa2r/core/hir_input.at` 与 `crates/a2x-c/src/{lower,runtime}.rs` 标量语义细节。
- [x] T-02 work · 实现纯 Auto `aa2c/core/{hir_input,c_runtime,c_emit,project_emit}.at` 与 `aa2c/driver/aa2c_main.at`（零回调 `crates/a2x-c`，仅 `app.*` + `std.*` 纯 Auto 依赖）。
- [x] T-03 work · 实现 `crates/av/examples/prepare_aa2c_native.rs`，通过 Direct AC 编译出 Spark ARM64 静态 ELF64 `/home/zpm/autostack/plan-artifacts/plan-1541/aa2c-bin/aa2c`（`2,441,488 B`，`sha256=bfcdc3f29559cafaf5e6ffefac6b57d97af0da75a997c4d6f121f630ac9fd375`，`aa2c version` 输出 `aa2c/1 pure-auto-scalar`）。
- [x] T-04 work · 实现 `crates/a2x-c/tests/aa2c_scalar_parity.rs` 并跑通全部 **67/67** 例（C01–C03 + 3 循环 + 61 标量语料）AA2C vs RA2C 双轨真实 `gcc -std=c11 -O2 -Wall -Werror` 编译运行对拍（stdout/trap/stderr marks 100% 字节一致）、67/67 `gcc -std=c11 -ffreestanding -Wall -Werror -fsyntax-only` 零告警、3/3 双发射 4 文件 SHA-256 严格一致、5/5 坏 HIR `AA2C_REJECT:` fail-closed 且零半成品目录。
- [x] T-05 work · 跑通 `cargo test --offline --locked -p ace-a2x-c` 全量 `22 passed; 0 failed`（12 unit + 3 `aa2c_scalar_parity` + 3 `legacy_a2c_parity_1297` + 4 `plan1359_fixed_array_reject`），工作树零杂物并提交 `plan-1541-dev`（`6590ed9797`）。

## 9. 复审记录

- `stage: new` · `PLAN-1541 r1` · `outcome: pass` · `next: work`（基于已确认的 Design 87 与 `v06-aa2c-delivery-roadmap.md` Phase 1 立项）。
- `stage: work` · `PLAN-1541 r1` · `impl_rev: 6590ed9797`（`plan-1541-dev`）· `outcome: execution_done` · `next: review`（AC-01..AC-04 全部自验通过：`prepare_aa2c_native` 静态 ARM64 ELF64 + `AA2C_SCALAR_PARITY_PASS cases=67/67 freestanding=ok ra2c_parity=100%` + `ace-a2x-c` 全量 `22 passed; 0 failed`）。

## 10. 待澄清事项

无阻断项；Foreign 标量薄调用与 AutoOS ESP32 `kernel.at`/`kernel_v2.at` 实跑归 Phase 2（`AA2C-02`），Record/Text 归 Phase 3（`AA2C-03`），Collections/Variant 归 Phase 4（`AA2C-04`），Idiomatic 优化与 ESP-IDF 官方示例对拍归 Phase 5（`AA2C-05`）。
