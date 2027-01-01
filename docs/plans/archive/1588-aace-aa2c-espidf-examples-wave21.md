# PLAN-1588: Official ESP-IDF v5.5.2 Examples Wave 21 (Tier 24 — 150-Example Milestone: IEEE 1588 Ethernet PTP Clock, RMT 1-Wire DS18B20 Bus, PARLIO RX Hardware Logic Analyzer, HTTPS TLS Web Server, ESP-TEE Trusted Execution Secure Storage, SPI Flash Partition Discovery & Custom User Event Loops)

## Goal
Expand the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **143 → 150** verified official examples across all **19/19 (100%) C top-level categories** (**150-Example Milestone!**), adding 7 completely new real-world examples in `crates/a2x-c/tests/aa2c_espidf_examples_wave21.rs`:

1. `t24_143`: `ethernet/ptp/main/ptp_main.c` (IEEE 1588 Ethernet PTP Hardware Clock & PPS Pulse Train: L2TAP + ETH netif glue, `ptpd_start`, `esp_eth_clock_gettime`/`set_target_time`, sync validity debounce `> 2` & ISR pulse toggle)
2. `t24_144`: `peripherals/rmt/onewire/main/onewire_example_main.c` (RMT 1-Wire Bus & DS18B20 Sensor Discovery: `onewire_new_bus_rmt`, device iterator scanning 2 DS18B20 + 1 unknown ROM, 12-bit resolution & periodic temperature conversion/readout)
3. `t24_145`: `peripherals/parlio/parlio_rx/logic_analyzer/main/logic_analyzer_example_main.c` (PARLIO RX Hardware Logic Analyzer: 8MHz 4-GPIO internal pattern generator + SPI Flash FATFS stream + `esp_new_probe`/`start`/`stop` decorator & dumped byte summary)
4. `t24_146`: `protocols/https_server/simple/main/main.c` (HTTPS TLS Web Server: embedded PEM server cert & private key, `httpd_ssl_start`/`stop`, GET `/` handler, mbedTLS session create/close peer-cert user callback, error event & connect/disconnect lifecycle)
5. `t24_147`: `security/tee/tee_secure_storage/main/tee_main.c` (ESP-TEE Secure Storage: dual FreeRTOS tasks performing TEE ECDSA SECP256R1 keygen/sign + mbedTLS verify and TEE AES-256-GCM AEAD encrypt/decrypt + tag verification)
6. `t24_148`: `storage/partition_api/partition_find/main/main.c` (SPI Flash Partition Discovery: embedded partition CSV dump, `esp_partition_find_first` by type/subtype/label + `esp_partition_find`/`next`/`get`/`release` iteration across app & data partitions)
7. `t24_149`: `system/esp_event/user_event_loops/main/main.c` (Custom User Event Loops: dedicated-task `loop_with_task` vs caller-polled `loop_without_task`, even/odd event posting, `ulTaskNotifyTake`/`xTaskNotifyGive` synchronization & `esp_event_loop_run`)

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and execute against deterministic host mocks as reference oracle, achieving **100% 4-way exact parity** (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Combined Waves 1–21 regression passes cleanly (**152/152 tests** covering **150 official ESP-IDF v5.5.2 examples** across **19/19 C categories** + real LVGL v9.2.2 + AutoOS QEMU).
4. Report written to `docs/reports/plan-1588.md`, plan archived to `docs/plans/archive/1588-aace-aa2c-espidf-examples-wave21.md`, merged `--ff-only` to `master`, worktree cleaned up.
