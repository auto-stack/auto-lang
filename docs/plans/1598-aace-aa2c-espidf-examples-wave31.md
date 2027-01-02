# PLAN-1598: Official ESP-IDF v5.5.2 Examples Wave 31 (Tier 34, Examples #214–#220)

- **Status**: executing
- **Created**: 2027-01-02
- **Branch**: `plan-1598-dev`
- **Worktree**: `/home/zpm/autostack/.wt/lang-1598/auto-lang`
- **Artifacts**: `/home/zpm/autostack/plan-artifacts/plan-1598`

## Goal

Expand the 4-way verified (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2 examples ladder from **214** to **221** verified official examples across all **19/19 (100%) C top-level categories**, with ESP32-P4 RV32 freestanding `-Wall -Werror` zero-leak audit on every example and full Waves 1–31 combined regression (`32` test targets, `223/223` tests).

## Wave 31 Roster (Tier 34 — Examples #214–#220)

| # | Test | Category | Official ESP-IDF v5.5.2 Source | Core Pattern |
|---:|---|---|---|---|
| 214 | `t34_214` | `bluetooth` | `bluetooth/bluedroid/ble_50/periodic_sync/main/periodic_sync_demo.c` | BLE 5.0 Periodic Advertising Sync (NVS retry, BT controller/Bluedroid init, GAP ext-scan semaphore handshake, adv report peer match & periodic sync lifecycle) |
| 215 | `t34_215` | `peripherals` | `peripherals/dedicated_gpio/soft_i2c/main/soft_i2c_master_main.c` | Dedicated GPIO Software I2C Master (`soft_i2c_master_new`, register write/read/write-read roundtrip & resource teardown) |
| 216 | `t34_216` | `peripherals` | `peripherals/dedicated_gpio/soft_uart/main/soft_uart_main.c` | Dedicated GPIO Software UART (`soft_uart_new`, dummy byte priming, message TX, 16-byte RX hex dump loop & teardown) |
| 217 | `t34_217` | `peripherals` | `peripherals/touch_sensor/touch_element/touch_slider/main/touch_slider_example_main.c` | Touch Element 5-Channel Slider (global/slider install, 5-channel sensitivity config, callback dispatch for Press/Calculate/Release events) |
| 218 | `t34_218` | `system` | `system/ulp/lp_core/lp_uart/lp_uart_echo/main/lp_uart_main.c` | ESP32-P4/C6 LP-Core LP-UART Echo (2-wake deep-sleep lifecycle: LP-UART init + HP-CPU LP-Core binary load/run; ULP wakeup re-sleep) |
| 219 | `t34_219` | `system` | `system/ulp/ulp_riscv/interrupts/main/ulp_riscv_example_main.c` | ULP RISC-V Interrupts (3-wake deep-sleep lifecycle: cold boot binary load + 20ms period; SW interrupt count wakeup; GPIO interrupt wakeup) |
| 220 | `t34_220` | `wifi` | `wifi/wifi_aware/nan_subscriber/main/subscriber_main.c` | Wi-Fi Aware NAN Subscriber (NVS + Wi-Fi init, NAN active subscribe, follow-up message TX/RX, NDP datapath confirm & IPv6 ping session statistics) |

## Acceptance Criteria

1. `crates/a2x-c/tests/aa2c_espidf_examples_wave31.rs` compiles and passes **7/7** tests (`t34_214`..`t34_220`) with 100% 4-way stdout parity (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples pass ESP32-P4 RV32 freestanding audit (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32` on `aa2c_opt.o`/`aa2c_std.o`, `-Wall` on `ra2c.o`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Full Waves 1–31 combined regression across all **32** test targets passes **223/223** (`0` failures), reaching **221 verified official ESP-IDF v5.5.2 examples**.
4. Pure-Auto `aa2c/` stays 100% pure Auto and `CBackendKind::Ra2c` remains default.
5. `docs/reports/plan-1598.md` written, plan archived to `docs/plans/archive/1598-aace-aa2c-espidf-examples-wave31.md`, merged `--ff-only` into `master`, worktree/branch cleaned, and pushed to `origin/master`.
