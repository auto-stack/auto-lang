# PLAN-1597: Official ESP-IDF v5.5.2 Examples Wave 30 (Tier 33, Examples #207–#213)

- **Status**: executing
- **Created**: 2027-01-02
- **Branch**: `plan-1597-dev`
- **Worktree**: `/home/zpm/autostack/.wt/lang-1597/auto-lang`
- **Artifacts**: `/home/zpm/autostack/plan-artifacts/plan-1597`

## Goal

Expand the 4-way verified (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2 examples ladder from **207** to **214** verified official examples across all **19/19 (100%) C top-level categories**, with ESP32-P4 RV32 freestanding `-Wall -Werror` zero-leak audit on every example and full Waves 1–30 combined regression (`31` test targets, `216/216` tests).

## Wave 30 Roster (Tier 33 — Examples #207–#213)

| # | Test | Category | Official ESP-IDF v5.5.2 Source | Core Pattern |
|---:|---|---|---|---|
| 207 | `t33_207` | `bluetooth` | `bluetooth/ble_get_started/nimble/NimBLE_Beacon/main/main.c` | NimBLE BLE Beacon (NVS init/erase retry, NimBLE port/GAP init, reset/sync/store callbacks, host task startup & advertising sync) |
| 208 | `t33_208` | `openthread` | `openthread/ot_sleepy_device/light_sleep/main/esp_ot_sleepy_device.c` | OpenThread Sleepy End Device Light Sleep (PM tickless idle + 32k XTAL check, CLI PM lock lifecycle across child role attach, auto-start dataset/link-mode & sleep debug timer) |
| 209 | `t33_209` | `peripherals` | `peripherals/camera/dvp_isp_dsi/main/dvp_isp_dsi_main.c` | ESP32-P4 DVP Camera + ISP (RAW8→RGB565) + MIPI-DSI Pipeline (LDO PHY, LEDC 20MHz XCLK, SCCB sensor, ISP processor, DVP cam controller, cache msync & DPI callback loop) |
| 210 | `t33_210` | `peripherals` | `peripherals/uart/uart_repl/main/uart_repl_example_main.c` | UART Console REPL Loopback (`esp_console` dumb-mode UART REPL, cross-connected GPIO matrix signals, `consoletest` command registration & async UART command/response verification) |
| 211 | `t33_211` | `peripherals` | `peripherals/touch_sensor/touch_sens_sleep/main/touch_sens_sleep.c` | Touch Sensor Deep-Sleep Wakeup (3-channel touch controller, initial 3-pass scanning, float 2% benchmark threshold recalc, PD deep-sleep wakeup & 5-sec countdown) |
| 212 | `t33_212` | `protocols` | `protocols/mqtt/ws/main/app_main.c` | MQTT over WebSockets (log-level setup, Wi-Fi/Eth connect, full MQTT event dispatch: connect/pub/sub/unsub/data/TCP-transport-error/disconnect/unknown) |
| 213 | `t33_213` | `system` | `system/ulp/lp_core/lp_adc/main/lp_adc_main.c` | ESP32-P4/C6 LP-Core LP-ADC + LP-UART Deep Sleep (LP-ADC1 2-channel 12dB config, LP-UART init, embedded LP-Core binary load/run with 1s LP timer & ULP deep sleep) |

## Acceptance Criteria

1. `crates/a2x-c/tests/aa2c_espidf_examples_wave30.rs` compiles and passes **7/7** tests (`t33_207`..`t33_213`) with 100% 4-way stdout parity (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples pass ESP32-P4 RV32 freestanding audit (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32` on `aa2c_opt.o`/`aa2c_std.o`, `-Wall` on `ra2c.o`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Full Waves 1–30 combined regression across all **31** test targets passes **216/216** (`0` failures), reaching **214 verified official ESP-IDF v5.5.2 examples**.
4. Pure-Auto `aa2c/` stays 100% pure Auto and `CBackendKind::Ra2c` remains default.
5. `docs/reports/plan-1597.md` written, plan archived to `docs/plans/archive/1597-aace-aa2c-espidf-examples-wave30.md`, merged `--ff-only` into `master`, worktree/branch cleaned, and pushed to `origin/master`.
