# PLAN-1549: Official ESP-IDF v5.5.2 Examples Wave 2 — Complex Peripherals, Pixel Shader, NVS, Wi-Fi & Event Loop (AA2C + RA2C)

- **Status**: In Progress
- **Owner**: Antigravity
- **Scope**: `crates/a2x-c/tests/aa2c_espidf_examples_wave2.rs`, plus any `aa2c/core/` improvements uncovered by Wave 2 examples.
- **Baseline**: `PLAN-1548` merged on `master` (`dccb12d77d`) with 10 official ESP-IDF examples verified 4-way (`Official C == AA2C-opt == AA2C-std == RA2C`).

## Goal

Expand official ESP-IDF v5.5.2 example support from 10 to **18 official examples** by adding **8 more complex real-world examples** across Tier 4 (Advanced Peripherals & Real-Time Pixel/DSP Shader) and Tier 5 (NVS Flash Storage, Wi-Fi Station State Machine, and Multi-Subscriber Event Bus), all verified 4-way (**Official C == AA2C-opt == AA2C-std == RA2C**) + **ESP32-P4 RV32 (`-Os -ffreestanding -Wall -Werror`) zero-leak size audit**:

### Tier 4 — Advanced Peripherals & Real-Time Pixel Shader (`peripherals`)
10. `peripherals/i2c/i2c_basic/main/i2c_basic_example_main.c` — MPU9250 I2C bus/device lifecycle, `WHO_AM_I` (`0x75 -> 0x71`) register read, `PWR_MGMT_1` reset bit (`1 << 7`) write, teardown.
11. `peripherals/mcpwm/mcpwm_servo_control/main/mcpwm_servo_control_example_main.c` — MCPWM timer/operator/comparator/generator setup, angle-to-pulsewidth math (`[-90..90] -> [500..2500] us`), bidirectional `-60..+60` sweep reversal.
12. `peripherals/uart/uart_echo/main/uart_echo_example_main.c` — UART driver install, 8N1 param config, pin routing, RX/TX framing & echo loop.
13. `peripherals/adc/oneshot_read/main/oneshot_read_main.c` — Dual-unit (`ADC1` ch2/ch3 + `ADC2` ch0) oneshot read + conditional calibration curve mV conversion (tested both calibrated & uncalibrated).
14. `peripherals/lcd/tjpgd/main/pretty_effect.c` — Real-time 320×240 RGB565 trigonometric plasma/wave distortion shader (`f64` `sin` -> `i8` LUT precomputation, 76,800-pixel nested loop, frame cache hit/miss, bit-exact pixel framebuffer FNV-1a parity + render perf).

### Tier 5 — Storage, Wi-Fi & Event Loop State Machines (`storage`, `wifi`, `system`)
15. `storage/nvs/nvs_rw_value/main/nvs_value_example_main.c` — NVS flash init + truncated-page erase/retry recovery, `i32` & string R/W, 3-way status dispatch (`OK`/`NOT_FOUND`/`ERR`), iterator loop with 11-type name lookup, erase, commit, close.
16. `wifi/getting_started/station/main/station_example_main.c` — Full Wi-Fi Station connect/retry/IP state machine (`STA_START`, `STA_DISCONNECTED` retry counter up to `MAX_RETRY`, `IP_EVENT_STA_GOT_IP`, `EventGroup` bitmask wait) tested on BOTH retry-then-connect and max-retry-fail scenarios (**Tab5 ESP32-P4+C6 Wi-Fi match**).
17. `system/esp_event/default_event_loop/main/main.c` — Multi-subscriber publish/subscribe event bus: 2 event bases (`TIMER_EVENTS`, `TASK_EVENTS`), 8 handlers including duplicate registration with distinct instance args, `ESP_EVENT_ANY_ID` & `ESP_EVENT_ANY_BASE` wildcards, mid-stream handler unregistration, timer stop/delete.

## Acceptance Criteria
1. All 8 new official ESP-IDF examples pass 4-way exact behavioral/pixel parity (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 8 compile cleanly for ESP32-P4 RV32 (`-Os -std=c11 -ffreestanding -Wall -Werror -march=rv32imafc_zicsr_zifencei`) with 0 libc/FreeRTOS symbol leaks.
3. Full `cargo test --offline --locked -p ace-a2x-c` passes 100%, merged `--ff-only` to `master`, report written to `docs/reports/plan-1549.md`, plan archived, worktree removed.
