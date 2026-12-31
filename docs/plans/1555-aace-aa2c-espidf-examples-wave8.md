# PLAN-1555: Official ESP-IDF v5.5.2 Examples Wave 8 (Tier 11 — Ethernet, HW JPEG Encode, DMA Continuous ADC, Wi-Fi Scan, RMT IR-NEC Transceiver, TCP Server & USB Host Library)

## Goal
Extend the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **52 → 59** verified official examples by adding **7 Tier 11 examples** in `crates/a2x-c/tests/aa2c_espidf_examples_wave8.rs`:

| # | Official ESP-IDF v5.5.2 Example | Key Coverage |
|---|---|---|
| 52 | `ethernet/basic/main/ethernet_example_main.c` | Multi-port Ethernet EMAC/PHY init (1-port & 2-port `ETH_0`/`ETH_1` route priority), `START`/`CONNECTED` (MAC)/`DISCONNECTED`/`STOP` + `GOT_IP` + full deinit teardown |
| 53 | `peripherals/jpeg/jpeg_encode/main/jpeg_encode_main.c` | ESP32-P4 HW JPEG encoder: SDMMC LDO + FATFS mount, 1080p RGB888 file read, 10:1 DMA buffer alloc, `YUV422` Q80 hardware encode (FNV-1a verified), `.jpg` write & unmount |
| 54 | `peripherals/adc/continuous_read/main/continuous_read_main.c` | DMA Continuous ADC sampling: `on_conv_done` ISR notify, multi-channel `adc_pattern` setup, nested notify + drain-until-`ESP_ERR_TIMEOUT` loop, valid/invalid sample & parse error branches |
| 55 | `wifi/scan/main/scan.c` | Wi-Fi AP Scanner: NVS retry-on-erase, `USE_CHANNEL_BITMAP` (`{1, 6, 11}` bitmask), 13-way Authmode + 11-way Pairwise / 10-way Group Cipher decoding (WEP skip), RSSI & channel dump |
| 56 | `peripherals/rmt/ir_nec_transceiver/main/ir_nec_transceiver_main.c` | RMT IR-NEC Transceiver: 1MHz RX/TX + 38kHz `0.33f32` carrier, `nec_check_in_range` (±200us), bit-level 32-bit NEC frame & repeat decoder in pure Auto, timeout TX (`0x0440`/`0x3003`) |
| 57 | `protocols/sockets/tcp_server/main/tcp_server.c` | IPv4 TCP Echo Server: `socket`→`SO_REUSEADDR`→`bind`→`listen`→`accept`, `TCP_KEEPALIVE` options, partial-send `do_retransmit` loop, close/send-err/recv-err/accept-err recovery |
| 58 | `peripherals/usb/host/usb_host_lib/main/usb_host_lib_main.c` | USB Host Library Stack: BOOT GPIO quit ISR + queue, `set_config_cb` enum filter, `FLAGS_NO_CLIENTS`→`device_free_all`→`FLAGS_ALL_FREE`→`usb_host_uninstall`, attached-device warning & teardown |

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and run against deterministic host mocks as the reference oracle, achieving **100% 4-way exact parity** (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Any genuine AA2C compiler/runtime gap uncovered is fixed in pure-Auto `aa2c/core/` and rebuilt; `CBackendKind::Ra2c` remains the default in `ace-a2x-c`.
4. Combined Waves 1–8 regression passes cleanly (**61/61 tests** covering **59 official ESP-IDF v5.5.2 examples** + real LVGL v9.2.2 + AutoOS QEMU).
5. Report written to `docs/reports/plan-1555.md`, plan archived to `docs/plans/archive/1555-aace-aa2c-espidf-examples-wave8.md`, fast-forward merged to `master`, worktree and dev branch cleaned up.
