# PLAN-1545: AACE Pure-Auto C Backend (AA2C) Phase 5 — Idiomatic / Embedded C Pass & ESP-IDF Official LVGL Example 4-Dimensional Parity

- **Owner**: AACE / AA2C (`AA2C-05`)
- **Design**: [87-aace-aa2c-architecture.md](../design/87-aace-aa2c-architecture.md)
- **Roadmap**: [v06-aa2c-delivery-roadmap.md](../design/strategy/v06-aa2c-delivery-roadmap.md)

## Goal
Complete the final Phase 5 milestone of pure-Auto `aa2c/` (`aa2c/5 pure-auto-idiomatic`, zero Rust `crates/a2x-c` callbacks):
1. **Idiomatic / Embedded C Optimization Pass (`emit-opt` / `emit-lib-opt`)**:
   - Pure-Auto `aa2c/core/c_idiomatic.at` optimization pass that folds pure leaf expressions inline (constants, local reads, non-trapping comparisons/booleans/unary ops), eliminates redundant temporary chains (`int32_t t0 = ...; bool t1 = ...;`), emits clean `type name = init;` and suppresses unnecessary `(void)lN;` casts on referenced locals, and emits compact readable C11 while preserving 100% identical runtime/trap/freestanding semantics.
2. **ESP-IDF Official LVGL Example 4-Dimensional Parity Benchmark**:
   - Replicate the official ESP-IDF v5.5.2 LVGL UI examples (`mipi_dsi/main/lvgl_demo_ui.c` & `spi_lcd_touch/main/lvgl_demo_ui.c`) in Auto using thin LVGL C foreign bindings, compile via **pure-Auto AA2C (`emit-lib` & `emit-lib-opt`)** AND **Rust RA2C**, and benchmark all 4 dimensions against the official ESP-IDF C source:
     1. **Code readability / line count & temporary reduction** (Official C vs AA2C standard vs AA2C idiomatic vs RA2C).
     2. **ESP32-P4 RV32 `.text` / `.rodata` / `.bss` binary size** (`riscv32-esp-elf-gcc -Os -ffreestanding -Wall -Werror` + `riscv32-esp-elf-size`, zero libc/FreeRTOS symbol leaks).
     3. **Host LVGL v9.2.2 framebuffer pixel-for-pixel equivalence** (linking against real `liblvgl.a` and comparing SHA-256 / pixel diff across initial + animation/rotation states).
     4. **Frame render performance** (microseconds/frame across 100 ticks: Official C vs AA2C idiomatic vs RA2C).
3. **Full Cross-Phase Regression**:
   - Verify idiomatic mode matches standard mode & RA2C 100% across Phase 1 (67 scalar), Phase 2 (12 foreign + AutoOS `kernel.at`/`kernel_v2.at` RV32/QEMU), Phase 3 (15 record/text + zero-leak), Phase 4 (27 collections/variant + zero-leak + bitwise), and Phase 5 (ESP-IDF LVGL parity).
