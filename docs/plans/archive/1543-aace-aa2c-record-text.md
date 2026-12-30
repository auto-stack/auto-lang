---
plan_id: PLAN-1543
status: executing
feature_name: "AA2C-03 · Record、UTF-8 文本（str/Str/char）、静态与实例方法及确定性 LIFO 资源清理"
author: [Antigravity]
created_at: 2026-12-30
updated_at: 2026-12-30
plan_revision: 1
priority: P0
depends_on: [PLAN-1542]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-a2c]
current_step: 1
total_steps: 5
---

# [PLAN-1543] AA2C-03 · Record、UTF-8 文本（str/Str/char）、静态与实例方法及确定性 LIFO 资源清理

## 0. 变更摘要

按 [Design 87](../design/87-aace-aa2c-architecture.md) 与 [AA2C 交付路线](../design/strategy/v06-aa2c-delivery-roadmap.md) 的 Phase 3（`AA2C-03`），在纯 Auto `aa2c/` 后端中补齐 **Record / UTF-8 Text / Char / Methods / Borrows / LIFO Cleanup**（对齐 RA2C `AXC2` `lower_rt.rs` + `rt_runtime.rs`）：
- 新增纯 Auto 类型表与值通道模块 `aa2c/core/c_types.at`：拓扑排序发射 `a2x_rec_<Name>`、`a2x_res_a2x_rec_<Name>`、`a2x_rt_clone_*`（中途分配失败自动回滚零泄漏）与幂等 `a2x_rt_free_*`；
- 扩展 `aa2c/core/c_runtime.at` 发射与 RA2C 同语义的 `a2x_c_rt_runtime.h`（UTF-8 标量计数 `len` / 字节长 `len_bytes` / 含 NUL 安全 `eq`/`ne` / `char_at` / `slice` / `concat` / `clone` / `display` / `from_char` / `char.from_codepoint` + `A2X_RT_FAULT_ALLOC` 与 `A2X_RT_EVENTS` 观测账本），纯标量/Foreign 模块继续保持 freestanding `a2x_c_runtime.h` 零退化；
- 扩展 `aa2c/core/c_emit.at` 支持 `str`/`Str`/`char`/`f32`/`record`、嵌套字段读写（`FieldPath`）、`view`/`mut` 借用参数（`const a2x_rec_X*` / `a2x_rec_X*` / `a2x_str_view`）、`move` 所有权转移、`clone` 深拷贝、静态与实例方法、临时资源释放及正常/陷阱全路径 LIFO 清理；
- 新增 `crates/a2x-c/tests/aa2c_record_text_parity.rs`，对 `a2c-hir-record-text-925` 全部 5 例黄金用例（`C04`、`R07`、`R08`、`T03`、`T05`）及扩展 UTF-8/嵌套记录/陷阱/`A2X_RT_FAULT_ALLOC` 故障注入与 `A2X_RT_EVENTS=1` 零泄漏验证，与 Rust RA2C 进行 100% 双轨 `gcc -std=c11 -O2 -Wall -Werror` 对拍。

## 1. 验收标准

- `AC-01`：纯 Auto `aa2c/`（含 `c_types.at`）编译为 Spark ARM64 静态 ELF64（`aa2c/3 pure-auto-record-text`，零回调 `crates/a2x-c`）。
- `AC-02`：`a2c-hir-record-text-925` 全部 5 例（`C04`/`R07`/`R08`/`T03`/`T05`）与扩展 Record/Text/Char/Nested/Trap 语料经 AA2C 与 RA2C 双轨发射并由 `gcc -std=c11 -O2 -Wall -Werror` 编译执行，stdout/trap/stderr 100% 一致。
- `AC-03`：在 `A2X_RT_EVENTS=1` 下所有正常用例与 `A2X_RT_FAULT_ALLOC=1..N` 分配失败注入用例均满足 `alloc_count == free_count` 且释放字节总额严格相等（零泄漏、零双重释放）。
- `AC-04`：Phase 1（67 例标量）与 Phase 2（12 例 Foreign + AutoOS v1/v2 ESP32/QEMU）及 `ace-a2x-c` 既有测试 100% 无退化。

## 2. 执行步骤

- [ ] T-01 新增 `aa2c/core/c_types.at` 并在 `crates/av/examples/prepare_aa2c_native.rs` 注册该模块。
- [ ] T-02 扩展 `aa2c/core/c_runtime.at` 发射 `a2x_c_rt_runtime.h` 与 Record/Text `main.c`。
- [ ] T-03 扩展 `aa2c/core/c_emit.at` 与 `aa2c/core/project_emit.at` 支持全部 Record/Text/Char/Borrow/Move/Clone/FieldPath/LIFO 清理。
- [ ] T-04 重建静态 ARM64 `aa2c`，编写并跑通 `crates/a2x-c/tests/aa2c_record_text_parity.rs`（含 925 全量、扩展用例、故障注入零泄漏与双发射确定性）。
- [ ] T-05 跑通全量 `ace-a2x-c`（Phase 1 + 2 + 3），合并归档 `PLAN-1543`。
