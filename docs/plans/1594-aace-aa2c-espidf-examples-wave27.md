# PLAN-1594: Official ESP-IDF v5.5.2 Examples Wave 27 (Tier 30, Examples #185–#191)

- **Status**: executing
- **Created**: 2027-01-02
- **Branch**: `plan-1594-dev`
- **Worktree**: `/home/zpm/autostack/.wt/lang-1594/auto-lang`
- **Artifacts**: `/home/zpm/autostack/plan-artifacts/plan-1594`

## Goal

Expand the 4-way verified (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2 examples ladder from **185** to **192** verified official examples across all **19/19 (100%) C top-level categories**, with ESP32-P4 RV32 freestanding `-Wall -Werror` zero-leak audit on every example and full Waves 1–27 combined regression (`28` test targets, `194/194` tests).

## Wave 27 Roster (Tier 30 — Examples #185–#191)

| # | Test | Category | Official ESP-IDF v5.5.2 Source | Core Pattern |
|---:|---|---|---|---|
| 185 | `t30_185` | `bluetooth` | `bluetooth/ble_get_started/bluedroid/Bluedroid_Connection/main/main.c` | Bluedroid BLE Connection (BT controller + Bluedroid init, GAP/GATTS callbacks, MTU 500, raw 22B AD data, connect -> conn params update -> disconnect -> re-advertise) |
| 186 | `t30_186` | `custom_bootloader` | `custom_bootloader/bootloader_multiboot/bootloader_components/main/bootloader_start.c` | Custom Second-Stage Multi-Boot Bootloader (partition scan factory/test/OTA, image verify & app desc label, UART VT100 arrow menu selector, boot image load) |
| 187 | `t30_187` | `peripherals` | `peripherals/twai/twai_network/twai_listen_only/main/twai_listen_only.c` | CAN / TWAI On-Chip Listen-Only Sniffer (200-slot counting-semaphore RX ring pool, mask filter `0x100/0x7F0`, ISR RX + error + state-change callbacks) |
| 188 | `t30_188` | `protocols` | `protocols/mqtt/ssl_ds/main/app_main.c` | MQTT Mutual TLS with Hardware Digital Signature (DS) Peripheral (`esp_secure_cert_get_ds_ctx`, device cert, embedded CA cert, full MQTT lifecycle) |
| 189 | `t30_189` | `storage` | `storage/fatfs/getting_started/main/fatfs_getting_started_main.c` | FATFS Getting Started (RW wear-levelling mount with `format_if_mount_failed`, `fopen`/`fprintf` write, `fgets`/strip newline readback, WL unmount) |
| 190 | `t30_190` | `system` | `system/ulp/lp_core/gpio_intr_pulse_counter/main/lp_core_pulse_counter_example_main.c` | ESP32-P4/C6 LP-Core RISC-V GPIO Interrupt Pulse Counter (RTC GPIO setup, 2-wake lifecycle: LP-Core UART + binary load + run; ULP wakeup `ulp_pulse_count` readout) |
| 191 | `t30_191` | `wifi` | `wifi/wifi_eap_fast/main/wifi_eap_fast_main.c` | Wi-Fi WPA3-Enterprise EAP-FAST (embedded CA + PAC file, EAP identity/username/password/FAST params, STA enterprise enable, IP/MASK/GW monitor task) |

## Acceptance Criteria

1. `crates/a2x-c/tests/aa2c_espidf_examples_wave27.rs` compiles and passes **7/7** tests (`t30_185`..`t30_191`) with 100% 4-way stdout parity (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples pass ESP32-P4 RV32 freestanding audit (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32` on `aa2c_opt.o`/`aa2c_std.o`, `-Wall` on `ra2c.o`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Full Waves 1–27 combined regression across all **28** test targets passes **194/194** (`0` failures).
4. Pure-Auto `aa2c/` stays 100% pure Auto and `CBackendKind::Ra2c` remains default.
5. `docs/reports/plan-1594.md` written, plan archived to `docs/plans/archive/1594-aace-aa2c-espidf-examples-wave27.md`, merged `--ff-only` into `master`, worktree/branch cleaned, and pushed to `origin/master`.
