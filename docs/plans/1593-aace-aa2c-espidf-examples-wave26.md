# PLAN-1593: Official ESP-IDF v5.5.2 Examples Wave 26 (Tier 29, Examples #178–#184)

- **Status**: executing
- **Created**: 2027-01-02
- **Branch**: `plan-1593-dev`
- **Worktree**: `/home/zpm/autostack/.wt/lang-1593/auto-lang`
- **Artifacts**: `/home/zpm/autostack/plan-artifacts/plan-1593`

## Goal

Expand the 4-way verified (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2 examples ladder from **178** to **185** verified official examples across all **19/19 (100%) C top-level categories**, with ESP32-P4 RV32 freestanding `-Wall -Werror` zero-leak audit on every example and full Waves 1–26 combined regression (`27` test targets, `187/187` tests).

## Wave 26 Roster (Tier 29 — Examples #178–#184)

| # | Test | Category | Official ESP-IDF v5.5.2 Source | Core Pattern |
|---:|---|---|---|---|
| 178 | `t29_178` | `bluetooth` | `bluetooth/hci/controller_vhci_ble_adv/main/app_bt.c` | BLE HCI VHCI Raw Advertising (NVS retry, Classic BT mem release, BLE controller enable, VHCI RX/TX callbacks, HCI Reset/Param/Data `"ESP-BLE-HELLO"`/Enable state machine) |
| 179 | `t29_179` | `peripherals` | `peripherals/twai/twai_network/twai_sender/main/twai_sender.c` | CAN / TWAI On-Chip Network Sender (1 Mbps node, TX-done & error callbacks, heartbeat `0x7FF`, periodic 1000-byte 125-frame burst `0x100`, bus-off detection) |
| 180 | `t29_180` | `peripherals` | `peripherals/usb/device/tusb_ncm/main/tusb_ncm_main.c` | TinyUSB CDC-NCM USB-WiFi Ethernet Bridge (TinyUSB driver install, MAC readout, NCM net init, Wi-Fi STA connect/disconnect bidirectional packet bridge) |
| 181 | `t29_181` | `protocols` | `protocols/sockets/tcp_transport_client/main/tcp_transport_client.c` | ESP-Transport Composed TCP + SOCKS4 Proxy Client (nested transport init, connect, write/read echo, error close/restart, reconnect error & parent/child destroy) |
| 182 | `t29_182` | `storage` | `storage/fatfs/fatfsgen/main/fatfsgen_example_main.c` | Pre-Generated FATFS Partition Image (RW wear-levelling mount, `stat()` + `localtime_r()` + `strftime` date inspection, `fopen`/`fgets`/strip newline, WL unmount) |
| 183 | `t29_183` | `system` | `system/ulp/ulp_riscv/ds18b20_onewire/main/ulp_riscv_ds18b20_example_main.c` | ULP RISC-V Coprocessor DS18B20 1-Wire Monitor (2-wake lifecycle: cold boot loads embedded ULP binary + 750ms period + deep sleep; ULP wakeup reads `ulp_temp_reg_val / 16.0` °C) |
| 184 | `t29_184` | `wifi` | `wifi/roaming/roaming_app/main/roaming_app_example.c` | Wi-Fi 802.11k/v/r Roaming App (BTM/RM/MBO/FT enabled STA, `WIFI_REASON_ROAMING` non-fatal transition vs disconnect, `IP_EVENT_STA_GOT_IP`, event group sync) |

## Acceptance Criteria

1. `crates/a2x-c/tests/aa2c_espidf_examples_wave26.rs` compiles and passes **7/7** tests (`t29_178`..`t29_184`) with 100% 4-way stdout parity (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples pass ESP32-P4 RV32 freestanding audit (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32` on `aa2c_opt.o`/`aa2c_std.o`, `-Wall` on `ra2c.o`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Full Waves 1–26 combined regression across all **27** test targets passes **187/187** (`0` failures).
4. Pure-Auto `aa2c/` stays 100% pure Auto and `CBackendKind::Ra2c` remains default.
5. `docs/reports/plan-1593.md` written, plan archived to `docs/plans/archive/1593-aace-aa2c-espidf-examples-wave26.md`, merged `--ff-only` into `master`, worktree/branch cleaned, and pushed to `origin/master`.
