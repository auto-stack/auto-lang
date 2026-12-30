---
plan_id: PLAN-1542
status: archived
feature_name: "AA2C-02 · Foreign 标量薄调用、Freestanding MCU 库模式（emit-lib）与 AutoOS ESP32 内核实跑"
author: [Antigravity]
created_at: 2026-12-30
updated_at: 2026-12-30
plan_revision: 1
priority: P0
depends_on: [PLAN-1541]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-a2c]
current_step: 5
total_steps: 5
---

# [PLAN-1542] AA2C-02 · Foreign 标量薄调用、Freestanding MCU 库模式（emit-lib）与 AutoOS ESP32 内核实跑

## 0. 变更摘要

按 [Design 87](../design/87-aace-aa2c-architecture.md) 与 [AA2C 交付路线](../design/strategy/v06-aa2c-delivery-roadmap.md) 的 Phase 2（`AA2C-02`），在纯 Auto `aa2c/` 后端中补齐 **Foreign 标量薄调用** 与 **无 `main` Freestanding MCU 库模式（`aa2c emit-lib`）**：
- 支持 `DEF foreign` + `FFI_FN` 标量外部声明（pure `i32`/`bool`、`fallible` 状态/出参、`context_symbol` `void *` 上下文、bool 0/1 边界校验、源序实参物化、短路跳过外部调用）；
- 新增 `aa2c emit-lib <hir> <out>`（允许无 `ENTRY` 库模块，产出 `a2x_c_runtime.h` + `generated.c` + `foreign_imports.h` + `foreign_runtime.c` + `manifest.json`，零 `main.c`、零 libc 侵入）；
- 在 12 例 `ace-ca-d-source-938` 外部标量语料上与 Rust RA2C（`ace_a2x_c::foreign::assemble_library`）双轨真实 `gcc -std=c11 -O2 -Wall -Werror` 编译执行 100% 对拍；
- 使用纯 Auto `aa2c emit-lib` 直接编译 `auto-os` 真实 `core/kernel.at`（含 `choose.at`）与 `core/kernel_v2.at`（零手改生成 C），完成 Host 回归、ESP32-P4/C6/S3 交叉编译零符号泄漏审计，以及 **`qemu-system-riscv32` 4 任务裸机抢占 + PIP 防优先级反转实跑**。

## 1. 验收标准

- `AC-01`：`aa2c emit-lib` 纯 Auto 实现并编入 Spark ARM64 静态 `aa2c`（`aa2c/2 pure-auto-foreign-lib`，零回调 `crates/a2x-c`），支持无 `main` 模块（`ENTRY -1`）与 `DEF foreign`/`FFI_FN`；`aa2c emit` 仍拒绝无 `main` 模块。
- `AC-02`：12 例 `ace-ca-d-source-938` 外部标量用例经 AA2C 与 RA2C 双轨发射并用 `gcc -std=c11 -O2 -Wall -Werror` 链接真实 C provider 编译运行，stdout、stderr、退出码（含 `exit 70` `foreign.status=`）与调用顺序 100% 一致；全部 `generated.c` 通过 `gcc -std=c11 -ffreestanding -Wall -Werror -fsyntax-only`。
- `AC-03`：纯 Auto `aa2c emit-lib` 编译真实 AutoOS `kernel.at` 与 `kernel_v2.at`：Host 回归（`replay.c` / `test_kernel_v2.c`）与 RA2C 100% 等价；`riscv32-esp-elf-gcc`（P4/C6/C3）与 `xtensa-esp32s3-elf-gcc`（S3）交叉编译零 libc/FreeRTOS 符号泄漏；**`qemu-system-riscv32` 4 任务 `-nostdlib` 裸机实跑通过**（`pip_boosts=1 pip_beat_mid=1 guards=ok`）。
- `AC-04`：双发射 SHA-256 严格一致，既有 `ace-a2x-c` 全部回归（含 67 例 Phase 1 标量对拍）无退化。

## 2. 执行步骤

- [x] T-01 扩展 `aa2c/core/hir_input.at` 允许库模块 `ENTRY -1`，扩展 `aa2c/core/c_runtime.at` 发射 `foreign_imports.h` 与 `foreign_runtime.c`。
- [x] T-02 扩展 `aa2c/core/c_emit.at` 支持 `dk_foreign` / `FFI_FN` 标量调用（pure/fallible/ctx/bool 边界校验/源序实参）及 `op_ffi_call`。
- [x] T-03 扩展 `aa2c/core/project_emit.at` 与 `aa2c/driver/aa2c_main.at` 实现 `emit-lib` 库模式，重建静态 ARM64 `aa2c`（`2,570,048 B`，`aa2c/2 pure-auto-foreign-lib`）。
- [x] T-04 编写 `crates/a2x-c/tests/aa2c_foreign_parity.rs` 跑通 12/12 `ace-ca-d-source-938` RA2C 对拍、freestanding 门禁、双发射确定性与负控。
- [x] T-05 用纯 Auto `aa2c emit-lib` 实编 AutoOS `kernel.at` 与 `kernel_v2.at`，跑通 Host + ESP32-P4/C6/S3 零符号泄漏交叉编译 + `qemu-system-riscv32` 4 任务裸机 PIP 实跑（`OS126 V2_RV32 PASS ... pip_boosts=1 pip_beat_mid=1 guards=ok`），`--ff-only` 合入 `fef2e8a8b3` 并归档。

## 3. 归档记录
- `stage: merge` · `PLAN-1542 r1` · `landed: fef2e8a8b3` · `report: docs/reports/plan-1542.md` · `worktree_cleaned: /home/zpm/autostack/.wt/lang-1542` · `outcome: archived`。
