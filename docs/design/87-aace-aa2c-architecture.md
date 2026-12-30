# Design 87 · AACE 纯 Auto C 后端（AA2C）分层架构与双轨齐平路线

2026-12-30 · **已定方向**　延续 [Design 78](78-v06-aace-and-product-architecture.md#ownership) 的“共享受检 HIR + 纯 Auto 转译后端”分工，在 AACE 中与 [AA2R](../../aa2r/) 并列建立纯 Auto 实现的 **AA2C（Auto-implemented A2C）** 后端（`aa2c/`），直接消费 `auto.hir.checked/1` 受检 HIR 产出可移植、确定性的 freestanding C11 代码，逐步与手写 Rust 版 RA2C（[crates/a2x-c](../../crates/a2x-c)）全量齐平，并在语言层完备后对接 ESP-IDF / LVGL 官方示例进行 Idiomatic C 质量对拍与优化。分期实施顺序与门禁见 [AA2C 交付路线](strategy/v06-aa2c-delivery-roadmap.md)。

## 1. 背景与目标

- **现状差距**：M7/M8 已交付纯 Auto 的 AAC、AAV 与 AA2R，但当前 MCU/ESP32（如 `auto-os` `PLAN-126` 的 `kernel.at` / `kernel_v2.at`）仍依赖手写 Rust 版 `crates/a2x-c`（RA2C）。在 AACE 体系内尚未建立纯 Auto 的 C 后端。
- **核心目标**：
  1. **纯 Auto 零回调**：`aa2c/` 全部以 Auto 编写，编译为 Spark ARM64 原生静态可执行体，零回调 `crates/a2x-c` 或旧 AST `trans::c`。
  2. **从最简基础语句起步，基于 A2X 冻结语料驱动**：逐阶段复用 `a2c-hir-scalar-921`、61 例 `scalar_semantics`、`ace-ca-d-source-938`、`a2c-hir-record-text-925`、`a2c-hir-collections-926` 作为黄金基准，确保 **AA2C 与 RA2C 行为 100% 一致**。
  3. **先语义齐平，再做原生 C 质量优化**：Phase 1–4 严格遵守 [auto-a2c 标量/记录/集合合同](../specs/auto-a2c/project.md)（无 UB 溢出检查、源序单次求值、短路守卫、确定性清理、strict freestanding C11）；Phase 5 在语言能力齐平后引入 Idiomatic / Embedded C 优化通道，并与 ESP-IDF 官方 LVGL 及外设示例做代码可读性、Flash/RAM 体积与运行性能四维对拍。

## 2. 总体架构与模块边界

`aa2c/` 与 `aa2r/` 共享同一上游受检 HIR 线格式（`auto.hir.checked/1`，首行 `AA2R_HIR\t1`，未来可平滑兼容通用头），不另造前端，不另造 HIR 序列化格式：

```text
Auto 源码 → AACE 前端 + 语义校验 → Checked HIR (`auto.hir.checked/1`)
    ├─ aa2r/ (纯 Auto) → 离线 Rust 工程 (`Cargo.toml` + `src/*.rs`)
    └─ aa2c/ (纯 Auto) → 确定性 C11 文件集 (`a2x_c_runtime.h` + `generated.c` + [main.c] + `manifest.json`)
                            ├─ Host C11 认证路径：`gcc/clang -std=c11 -O2 -Wall -Werror`
                            └─ MCU Freestanding 路径：`riscv32-esp-elf-gcc` / `xtensa-esp32s3-elf-gcc` (`-ffreestanding`)
```

目录布局（纯 Auto 源码，镜像 `aa2r/`）：

| 文件 | 职责 |
|---|---|
| `aa2c/core/hir_input.at` | 严格 fail-closed 解析与校验 `auto.hir.checked/1`（版本、checked 标记、尾帧 `END`、ID 越界检查）+ 原生 i64 SHA-256 |
| `aa2c/core/c_runtime.at` | 发射版本化 freestanding `a2x_c_runtime.h`（无 `<stdio.h>`/`<stdlib.h>`，兼容 Host 与 ESP32 RV32/Xtensa）与可选 `main.c` 宿主包装 |
| `aa2c/core/c_emit.at` | Checked HIR → 确定性 C11 发射器（分期扩展：Scalar → Foreign → Record/Text → Collections → Idiomatic 优化） |
| `aa2c/core/project_emit.at` | 文件集装配与 `manifest.json`（`auto.a2x.c.aa2c.fileset/1`）确定性写出；校验失败前零目录/零文件触碰 |
| `aa2c/driver/aa2c_main.at` | 独立 CLI：`aa2c emit <hir> <out>`、`aa2c emit-lib <hir> <out>`、`aa2c check <hir>`、`aa2c version` |

## 3. 核心语义与安全不变式（Phase 1–4 对齐 RA2C）

1. **无 C 未定义行为（UB）**：
   - `int` 固定映射 `int32_t`，`bool` 固定映射 `bool`（`<stdbool.h>` / `<stdint.h>`），不依赖平台 `long` 宽度。
   - 加减乘取负在 `int64_t` 中计算并检查范围后收窄；除法/取余先判除零（`A2X_TRAP_DIV_BY_ZERO` / `A2X_TRAP_REM_BY_ZERO`）再判 `INT32_MIN / -1`（`A2X_TRAP_DIV_OVERFLOW` / `A2X_TRAP_REM_OVERFLOW`）。
   - `INT32_MIN` 常量统一发射为 `(int32_t)(-2147483647 - 1)`，避免 C 字面量溢出告警。
2. **源序单次求值与短路**：
   - 函数调用实参按源码从左到右逐一物化到临时量 `tN` 并立即传播陷阱，不赌 C 实参求值顺序。
   - `&&` / `||` 右侧全部置于守卫分支内，短路分支永不求值、永不触发副作用或陷阱。
3. **卫生命名与严苛编译零告警**：
   - 所有用户函数带 `fn_` 前缀、局部变量带 `l<idx>_` 前缀（并清洗非 ASCII 标识符字符），天然避开全部 C 关键字与下划线保留名。
   - 生成的 `generated.c` 必须同时通过 Host `gcc -std=c11 -O2 -Wall -Werror` 与 `gcc -std=c11 -ffreestanding -Wall -Werror -fsyntax-only` 零告警检查。
4. **双轨隔离与确定性**：
   - AA2C 显式启用，不改变 RACE 默认产品路径。
   - 同一受检 HIR 连续两次发射的 `generated.c`、`a2x_c_runtime.h`、`main.c`、`manifest.json` 逐字节 SHA-256 严格一致。

## 4. Phase 5 展望：Idiomatic C 与 ESP-IDF 对拍

当 Phase 1–4 在语义上与 RA2C 全量齐平后，Phase 5 引入可选的 **Idiomatic / Embedded C 优化 Pass**（仅在静态证明无溢出或显式目标 profile 下生效）：
- 冗余单用临时量折叠与无用局部变量消除；
- 面向 LVGL / ESP-IDF 的 `static lv_style_t` 共享、静态字面量零拷贝（`lv_label_set_text_static`）与原生 struct/回调直连；
- 以 ESP-IDF 官方 `mipi_dsi` / `spi_lcd_touch` / `rgb_panel` LVGL 示例及外设驱动示例为黄金标杆，量化对比源码可读性、`.text`/`.rodata`/RAM 占用与实机渲染性能。
