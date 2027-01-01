# PLAN-1589: Official ESP-IDF v5.5.2 Examples Wave 22 (Tier 25 — NimBLE BLE GATT Server, OpenThread Border Router, I2S PDM Microphone WAV Recorder, DNS-over-HTTPS Resolver, Wi-Fi Captive Portal Server, External SPI Flash FATFS + Wear Levelling & Wi-Fi Aware NAN Publisher)

## Goal
Expand the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **150 → 157** verified official examples across all **19/19 (100%) C top-level categories**, adding 7 completely new real-world examples in `crates/a2x-c/tests/aa2c_espidf_examples_wave22.rs`:

1. `t25_150`: `bluetooth/ble_get_started/nimble/NimBLE_GATT_Server/main/main.c` (NimBLE BLE GATT Server: LED + NVS retry, `nimble_port_init`, GAP + GATT svc init, host reset/sync callbacks, NimBLE host task & periodic heart-rate indication task)
2. `t25_151`: `openthread/ot_br/main/esp_ot_br.c` (OpenThread Border Router: dynamic eventfd sizing, mDNS `esp-ot-br`, RCP hardware reset GPIO handler, `esp_openthread_start`, `esp_openthread_border_router_start`, Wi-Fi/IEEE 802.15.4 SW coexistence & network auto-start)
3. `t25_152`: `peripherals/i2s/i2s_recorder/main/i2s_recorder_main.c` (I2S PDM Microphone WAV Recorder to SDCard: SPI bus + SDSPI FATFS mount, PDM RX 16-bit mono PCM, 44-byte WAV header + chunked read/write to `record.wav`, unmount & cleanup)
4. `t25_153`: `protocols/dns_over_https/main/example_dns_over_https.c` (DNS-over-HTTPS / DoH Resolver: NVS retry, `example_connect`, periodic time sync, `dns_over_https_init` with cert bundle, 6 IPv4/IPv6/UNSPEC `getaddrinfo`/`inet_ntop` resolutions)
5. `t25_154`: `protocols/http_server/captive_portal/main/main.c` (Wi-Fi SoftAP Captive Portal HTTP + DNS Server: SoftAP setup, DHCP Option 114 URI `http://192.168.4.1`, embedded `.rodata` `root.html`, GET `/` + 404 → `303 See Other` redirect, wildcard DNS server & STA join/leave)
6. `t25_155`: `storage/fatfs/ext_flash/main/fatfs_ext_flash_example_main.c` (External SPI Flash FATFS + Wear Levelling: SPI2 bus init, external flash probe + JEDEC ID + size, `esp_partition_register_external` + erase + partition scan, RW WL mount, free space query & `/extflash/hello.txt` write/readback)
7. `t25_156`: `wifi/wifi_aware/nan_publisher/main/publisher_main.c` (Wi-Fi Aware / NAN Service Discovery Publisher: NVS retry, `esp_wifi_nan_start`, `esp_wifi_nan_publish_service`, `NAN_RECEIVE` text + binary SSI hexdump, `NDP_INDICATION` accept response & follow-up reply)

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and execute against deterministic host mocks as reference oracle, achieving **100% 4-way exact parity** (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Combined Waves 1–22 regression passes cleanly (**159/159 tests** covering **157 official ESP-IDF v5.5.2 examples** across **19/19 C categories** + real LVGL v9.2.2 + AutoOS QEMU).
4. Report written to `docs/reports/plan-1589.md`, plan archived to `docs/plans/archive/1589-aace-aa2c-espidf-examples-wave22.md`, merged `--ff-only` to `master`, pushed to `origin/master`, worktree cleaned up.
