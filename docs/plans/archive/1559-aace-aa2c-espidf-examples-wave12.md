# PLAN-1559: Official ESP-IDF v5.5.2 Examples Wave 12 (Tier 15 — 4 New Categories + Core Drivers: Wi-Fi Provisioning Manager, NimBLE BLE SPP Server, RGB LCD Panel + LVGL, SD Card over SPI/FATFS, IEEE 802.15.4 CLI, Low-Power VBAT Charging & PHY Multi-Antenna Switch)

## Goal
Extend the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **80 → 87** verified official examples — opening **4 new top-level ESP-IDF categories** (`provisioning/`, `ieee802154/`, `lowpower/`, `phy/`, taking total coverage from 13 → **17 top-level categories**!) plus 3 high-value core drivers (`bluetooth/nimble`, `peripherals/lcd/rgb_panel`, `storage/sd_card/sdspi`) in `crates/a2x-c/tests/aa2c_espidf_examples_wave12.rs`:

| # | Official ESP-IDF v5.5.2 Example | Key Coverage |
|---|---|---|
| 80 | `provisioning/wifi_prov_mgr/main/app_main.c` | Wi-Fi Provisioning Manager (`provisioning/` 1/1): NVS erase retry, BLE transport + Security 2 SRP6a (salt/verifier), custom 128-bit UUID, `"custom-data"` endpoint, QR code JSON payload, full `WIFI_PROV`/`PROTOCOMM`/`IP_EVENT` state machine & re-init |
| 81 | `bluetooth/nimble/ble_spp/spp_server/main/main.c` | NimBLE BLE GATT SPP Server (`bluetooth/` #2): UART0 queue bridge + `xTaskCreate`, NimBLE GAP advertising + connection descriptors, GATT SPP service (`0xABF0`/`0xABF1`) R/W/Notify, subscription table & UART→BLE notification fanout |
| 82 | `peripherals/lcd/rgb_panel/main/rgb_lcd_example_main.c` | RGB LCD Panel + LVGL 9 (`peripherals/lcd`): 800×480 18MHz 16-bit RGB565 panel + bounce buffer, partial draw buffer allocation, VSYNC/color-trans-done flush sync, 2ms `esp_timer` LVGL tick, mutex-locked LVGL render task (`MIN`/`MAX` delay clamp) |
| 83 | `storage/sd_card/sdspi/main/sd_card_example_main.c` | SD Card over SPI + FATFS (`storage/sd_card`): SPI bus init, SDSPI FATFS mount, card info print, POSIX file write/stat/unlink/rename/read (`hello.txt` → `foo.txt`, `nihao.txt`), newline stripping, unmount & SPI bus free |
| 84 | `ieee802154/ieee802154_cli/main/esp_ieee802154_cli.c` | IEEE 802.15.4 Radio CLI (`ieee802154/` 1/1): NVS erase retry, `esp_ieee802154_enable`, UART REPL (`ieee802154>`, `max_cmdline_length=256`), help + 802.15.4 + system + debug command registration & REPL start |
| 85 | `lowpower/vbat/main/vbat_example_main.c` | Low-Power VBAT Rechargeable Battery (`lowpower/` 1/1): PM light-sleep enable/disable, wakeup cause dispatch (`VBAT_UNDER_VOLT`/`TIMER`/none), charging wait polling loop, RTC time logging & `esp_deep_sleep_try_to_start` retry loop |
| 86 | `phy/antenna/main/antenna_switch_example_main.c` | PHY Multi-Antenna Soft Switch (`phy/` 1/2): NVS retry, Wi-Fi STA connect with retry limit + `WIFI_PS_NONE`, antenna GPIO pin config/readback (GPIO 21/22), 3-antenna auto-switch config & periodic `esp_phy_get_ant` telemetry |

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and run against deterministic host mocks as the reference oracle, achieving **100% 4-way exact parity** (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Any genuine AA2C compiler/runtime gap uncovered is fixed in pure-Auto `aa2c/core/` and rebuilt; `CBackendKind::Ra2c` remains the default in `ace-a2x-c`.
4. Combined Waves 1–12 regression passes cleanly (**89/89 tests** covering **87 official ESP-IDF v5.5.2 examples** + real LVGL v9.2.2 + AutoOS QEMU).
5. Report written to `docs/reports/plan-1559.md`, plan archived to `docs/plans/archive/1559-aace-aa2c-espidf-examples-wave12.md`, fast-forward merged to `master`, worktree and dev branch cleaned up.
