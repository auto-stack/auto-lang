# PLAN-1595: Official ESP-IDF v5.5.2 Examples Wave 28 — 200-Example Milestone (Tier 31, Examples #192–#199)

- **Status**: executing
- **Created**: 2027-01-02
- **Branch**: `plan-1595-dev`
- **Worktree**: `/home/zpm/autostack/.wt/lang-1595/auto-lang`
- **Artifacts**: `/home/zpm/autostack/plan-artifacts/plan-1595`

## Goal

Expand the 4-way verified (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2 examples ladder from **192** to the **200-example milestone** across all **19/19 (100%) C top-level categories**, with ESP32-P4 RV32 freestanding `-Wall -Werror` zero-leak audit on every example and full Waves 1–28 combined regression (`29` test targets, `202/202` tests).

## Wave 28 Roster (Tier 31 — Examples #192–#199, 8 Examples)

| # | Test | Category | Official ESP-IDF v5.5.2 Source | Core Pattern |
|---:|---|---|---|---|
| 192 | `t31_192` | `bluetooth` | `bluetooth/ble_get_started/bluedroid/Bluedroid_Beacon/main/main.c` | Bluedroid BLE Beacon (31B raw AD + 27B scan rsp w/ reversed BD addr & HTTPS URI, dual-flag adv/scan completion gate) |
| 193 | `t31_193` | `openthread` | `openthread/ot_rcp/main/esp_ot_rcp.c` | OpenThread Radio Co-Processor / RCP (eventfd, external IEEE 802.15.4/Wi-Fi coexistence init, native radio RCP stack start) |
| 194 | `t31_194` | `peripherals` | `peripherals/camera/dvp_dsi/main/dvp_dsi_main.c` | ESP32-P4 DVP Camera -> MIPI-DSI Display Pipeline (MIPI LDO, DSI/DPI panel, DVP RGB565 controller, DMA/SPIRAM buffer, SCCB sensor, cache msync, DPI redraw callback) |
| 195 | `t31_195` | `peripherals` | `peripherals/touch_sensor/touch_element/touch_matrix/main/touch_matrix_example_main.c` | Touch Matrix 3x3 Capacitive Keypad (Touch Element + Matrix install, callback dispatch, Press/LongPress/Release axis & index events) |
| 196 | `t31_196` | `peripherals` | `peripherals/uart/uart_select/main/uart_select_example_main.c` | POSIX `select()` over UART VFS `/dev/uart/0` (115200 8N1 driver, `FD_ZERO`/`FD_SET`/`select()` timeout + byte-by-byte `read()` + `close()`) |
| 197 | `t31_197` | `protocols` | `protocols/mqtt/wss/main/app_main.c` | MQTT over Secure WebSockets (`wss://`, embedded CA cert, full subscribe/unsubscribe/publish/data/error/disconnect lifecycle) |
| 198 | `t31_198` | `system` | `system/ulp/lp_core/inter_cpu_critical_section/main/lp_inter_cpu_critical_section_main.c` | ESP32-P4/C6 HP+LP Inter-CPU Spinlock Critical Section (LP-Core firmware load/run, dual-core 100k-iteration critical-section counter -> 200,000) |
| 199 | `t31_199` | `wifi` | `wifi/iperf/main/iperf_example_main.c` | Wi-Fi 6 iPerf Throughput Console (`WIFI_PS_NONE`, HE RX/TX stats, UART REPL `"iperf>"`, command registration, iPerf start/stop stats hook) |

## Acceptance Criteria

1. `crates/a2x-c/tests/aa2c_espidf_examples_wave28.rs` compiles and passes **8/8** tests (`t31_192`..`t31_199`) with 100% 4-way stdout parity (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 8 examples pass ESP32-P4 RV32 freestanding audit (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32` on `aa2c_opt.o`/`aa2c_std.o`, `-Wall` on `ra2c.o`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Full Waves 1–28 combined regression across all **29** test targets passes **202/202** (`0` failures), reaching **200 verified official ESP-IDF v5.5.2 examples**.
4. Pure-Auto `aa2c/` stays 100% pure Auto and `CBackendKind::Ra2c` remains default.
5. `docs/reports/plan-1595.md` written, plan archived to `docs/plans/archive/1595-aace-aa2c-espidf-examples-wave28.md`, merged `--ff-only` into `master`, worktree/branch cleaned, and pushed to `origin/master`.
