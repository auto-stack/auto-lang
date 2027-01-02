# PLAN-1596: Official ESP-IDF v5.5.2 Examples Wave 29 (Tier 32, Examples #200–#206)

- **Status**: executing
- **Created**: 2027-01-02
- **Branch**: `plan-1596-dev`
- **Worktree**: `/home/zpm/autostack/.wt/lang-1596/auto-lang`
- **Artifacts**: `/home/zpm/autostack/plan-artifacts/plan-1596`

## Goal

Expand the 4-way verified (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2 examples ladder from **200** to **207** verified official examples across all **19/19 (100%) C top-level categories**, with ESP32-P4 RV32 freestanding `-Wall -Werror` zero-leak audit on every example and full Waves 1–29 combined regression (`30` test targets, `209/209` tests).

## Wave 29 Roster (Tier 32 — Examples #200–#206)

| # | Test | Category | Official ESP-IDF v5.5.2 Source | Core Pattern |
|---:|---|---|---|---|
| 200 | `t32_200` | `bluetooth` | `bluetooth/ble_get_started/nimble/NimBLE_Connection/main/main.c` | NimBLE BLE Connection (LED + NVS retry, NimBLE port/GAP init, host reset/sync callbacks & host task) |
| 201 | `t32_201` | `peripherals` | `peripherals/uart/uart_dma_ota/main/uart_dma_ota_example_main.c` | UART UHCI DMA Over-The-Air Firmware Update (double-buffered UHCI RX ISR queue, partial + EOF chunks, `esp_ota_begin/write/end/set_boot_partition` & reboot) |
| 202 | `t32_202` | `peripherals` | `peripherals/spi_slave_hd/append_mode/master/main/app_main.c` | SPI Slave HD Append-Mode Master (ESSL SPI init, slave-ready register polling, 10-cycle RX packet + hex dump & 10-cycle TX packet burst, clean teardown) |
| 203 | `t32_203` | `peripherals` | `peripherals/usb/device/tusb_composite_msc_serialdevice/main/tusb_composite_main.c` | TinyUSB Composite MSC + CDC-ACM Serial Device (WL FATFS mount, `/usb/esp/test.txt` create/read, TinyUSB MSC + CDC-ACM RX queue echo & line-state callback) |
| 204 | `t32_204` | `protocols` | `protocols/sockets/tcp_client_multi_net/main/tcp_client_multiple.c` | Dual-Netif Multi-Interface TCP Client (`"eth"` + `"sta"` tasks, DNS `getaddrinfo`, local-IP `bind()`, `connect`/`send`/`recv` HTTP GET & clean exit) |
| 205 | `t32_205` | `protocols` | `protocols/mqtt/custom_outbox/main/app_main.c` | MQTT Custom Outbox (pre-start `esp_mqtt_client_enqueue` QoS1/QoS2 buffering, TCP transport error breakdown + `strerror`, full MQTT lifecycle) |
| 206 | `t32_206` | `system` | `system/ulp/lp_core/lp_i2c/main/lp_i2c_main.c` | ESP32-P4/C6 LP-Core LP-I2C Ambient Light Monitor (2-wake deep-sleep lifecycle: LP-I2C master init + LP-Core binary load/run; ULP wakeup `ulp_lux` readout) |

## Acceptance Criteria

1. `crates/a2x-c/tests/aa2c_espidf_examples_wave29.rs` compiles and passes **7/7** tests (`t32_200`..`t32_206`) with 100% 4-way stdout parity (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples pass ESP32-P4 RV32 freestanding audit (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32` on `aa2c_opt.o`/`aa2c_std.o`, `-Wall` on `ra2c.o`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Full Waves 1–29 combined regression across all **30** test targets passes **209/209** (`0` failures), reaching **207 verified official ESP-IDF v5.5.2 examples**.
4. Pure-Auto `aa2c/` stays 100% pure Auto and `CBackendKind::Ra2c` remains default.
5. `docs/reports/plan-1596.md` written, plan archived to `docs/plans/archive/1596-aace-aa2c-espidf-examples-wave29.md`, merged `--ff-only` into `master`, worktree/branch cleaned, and pushed to `origin/master`.
