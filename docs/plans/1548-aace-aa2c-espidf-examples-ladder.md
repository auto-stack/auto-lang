# PLAN-1548: Official ESP-IDF v5.5.2 Examples Progressive Parity Ladder (AA2C + RA2C)

- **Status**: In Progress
- **Owner**: Antigravity
- **Scope**: `aa2c/core/`, `crates/a2x-c/src/aa2c_bridge.rs`, `crates/a2x-c/tests/aa2c_espidf_examples_ladder.rs`
- **Baseline**: `PLAN-1541`–`PLAN-1547` merged on `master` (`aa2c/7`, 40/40 `ace-a2x-c` tests passing, `spi_lcd_touch/main/lvgl_demo_ui.c` 4D parity established).

## Goal

Systematically expand support for official **ESP-IDF v5.5.2** examples (located at `/home/zpm/autostack/plan-artifacts/plan-126/sdk/esp-idf/examples/`) from **simple to complex**, authoring clean Auto (`.at`) implementations and verifying **3-way parity** across:

1. **Official ESP-IDF C source** (reference oracle compiled directly from ESP-IDF v5.5.2)
2. **Pure-Auto AA2C** (`aa2c emit-lib` & `aa2c emit-lib-opt`, zero Rust callbacks, freestanding C11 `-Wall -Wextra -Werror`)
3. **Rust RA2C** (`ace-a2x-c` `ForeignTargetProvider` / `assemble_library`)

Verified across **Host deterministic runtime / LVGL v9.2.2 pixel-for-pixel RGB565 framebuffer hashes** AND **ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -march=rv32imafc_zicsr_zifencei`) cross-compilation, `.text`/`.data`/`.bss` footprint comparison, and zero libc/FreeRTOS symbol-leak audit**.

## Progressive Example Ladder (9 New Official Examples + `spi_lcd_touch` Baseline = 10 Total)

### Tier 1 — Basic (`get-started`)
1. `get-started/hello_world/main/hello_world_main.c` — chip info feature bitmask, silicon revision div/mod, flash size error path, min heap, 10..0 countdown + `esp_restart`.
2. `get-started/blink/main/blink_example_main.c` — GPIO LED and addressable RGB LED strip configuration, toggle state machine (`s_led_state`), periodic `vTaskDelay`.

### Tier 2 — Peripherals & System (`peripherals` & `system`)
3. `peripherals/ledc/ledc_basic/main/ledc_basic_example_main.c` — LEDC PWM timer + channel configuration, fallible `ESP_ERROR_CHECK` error propagation (both OK and injected error paths), 50% duty (`4096`) update.
4. `peripherals/temperature_sensor/temp_sensor/main/temp_sensor_main.c` — resource handle lifecycle (`install` -> `enable` -> 20x `get_celsius`), `f64` floating-point telemetry + `ESP_ERROR_CHECK`.
5. `peripherals/gpio/generic_gpio/main/gpio_example_main.c` — 64-bit pin bitmask (`(1ULL << p0) | (1ULL << p1)`), output/input config, ISR install/add/remove/re-add lifecycle, loopback ISR event queue dispatch + toggle loop.
6. `system/esp_timer/main/esp_timer_example_main.c` — 64-bit microsecond timestamps (`i64`), periodic (500ms) + one-shot (5s) timers, one-shot callback reconfiguring periodic timer to 1s, light-sleep elapsed time tolerance assertion, stop/delete cleanup.

### Tier 3 — Display & Real LVGL v9.2.2 Pixel-for-Pixel UI (`peripherals/lcd`)
7. `peripherals/lcd/i2c_oled/main/lvgl_demo_ui.c` — OLED scrolling label (`"Hello Espressif, Hello LVGL."` via `ViewText` FFI), display horizontal resolution query, top-mid alignment, 128×64 pixel-for-pixel parity.
8. `peripherals/lcd/mipi_dsi/main/lvgl_demo_ui.c` — **M5Stack Tab5 MIPI-DSI match**: dark theme, circle bullet style, round outer `lv_scale` + 2×5 CSS Grid legend (`Revenue`/`Sales`/`Costs`), 3 concentric animated `lv_arc` indicators with independent playback animations and live formatted label callbacks, 640×720 RGB565 multi-frame pixel-for-pixel parity + RV32 size + perf.
9. `peripherals/lcd/parlio_simulate/main/lvgl_demo_ui.c` — Espressif boot splash animation: `f64` trig (`sin`/`cos`), 4-phase timer state machine (`count = -90..220`), 3 spinning arcs -> arc deletion -> `esp_logo` & `esp_text` sine-eased slide/fade -> timer self-delete, 320×240 RGB565 multi-stage pixel-for-pixel parity + RV32 size + perf.

*(Baseline #10 already covered in `PLAN-1545`: `peripherals/lcd/spi_lcd_touch/main/lvgl_demo_ui.c`.)*

## Compiler / Codegen Improvements Driven by Real Examples
- Fold `op_const_num` (`i64`/`u64`/`f64`/`f32`/`u32`/`i8`/`u8` numeric literals) as pure const/leaf in `aa2c/core/c_idiomatic.at` so `emit-lib-opt` produces crisp idiomatic C for `i64`/`u64`/`f64` ESP-IDF peripheral & LVGL math examples.
- Any additional AA2C / `aa2c_bridge` gaps uncovered while porting Tiers 1–3 are fixed directly in `aa2c/core/` and rebuilt into `/home/zpm/autostack/plan-artifacts/plan-1548/aa2c-bin/aa2c`.

## Acceptance Criteria
1. All 9 new official ESP-IDF examples run end-to-end with **100% behavioral/trace/pixel-for-pixel parity** across **Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C**.
2. All 9 AA2C-opt & AA2C-std outputs compile cleanly under **ESP32-P4 RV32** (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0 libc/FreeRTOS symbol leaks** on freestanding scalar/foreign targets.
3. Full `cargo test --offline --locked -p ace-a2x-c` passes 100% with the rebuilt pure-Auto `aa2c` binary.
4. Merged `--ff-only` to `master`, report written to `docs/reports/plan-1548.md`, plan archived, worktree removed.
