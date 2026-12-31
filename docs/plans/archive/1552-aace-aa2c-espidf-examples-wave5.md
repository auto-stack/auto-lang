# PLAN-1552: Official ESP-IDF v5.5.2 Examples Wave 5 (Tier 8 — I2S Audio, SDMMC SD Card, Wi-Fi SoftAP, Task Watchdog, mbedTLS HTTPS, Flash Encryption & ICMP Ping, AA2C + RA2C)

## Goal
Extend the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **31** to **38** verified official examples by adding **7 Tier 8 examples** spanning I2S full-duplex audio, SDMMC FATFS microSD, Wi-Fi SoftAP, FreeRTOS Task Watchdog Timer, mbedTLS TLS 1.3 HTTPS client, hardware Flash Encryption + encrypted NVS, and ICMP Echo Ping.

## Target Official ESP-IDF v5.5.2 Examples (Unmodified Reference Oracles)

| # | Example | Official C Source | Subsystems & Verification Focus |
|---|---|---|---|
| 31 | `peripherals/i2s/i2s_basic/i2s_std` | `peripherals/i2s/i2s_basic/i2s_std/main/i2s_std_example_main.c` (210 lines) | Tab5 ES8388 audio match: full-duplex 16kHz 32-bit stereo MSB init, 2048-byte `0x12..0xF0` PCM pattern loop in Auto, DMA preload loop, TX write + RX loopback read (OK + error paths) |
| 32 | `storage/sd_card/sdmmc` | `storage/sd_card/sdmmc/main/sd_card_example_main.c` (286 lines) | Tab5 microSD match: on-chip LDO power control, 4-bit HS SDMMC mount, CID info, `hello.txt`→`foo.txt` `stat`/`unlink`/`rename`/`fgets`, `esp_vfs_fat_sdcard_format` + verify, `nihao.txt`, unmount + LDO delete, plus mount error recovery |
| 33 | `wifi/getting_started/softAP` | `wifi/getting_started/softAP/main/softap_example_main.c` (117 lines) | Tab5 ESP32-C6 Wi-Fi AP match: NVS erase/reinit, SoftAP WPA2/WPA3 & empty-password OPEN auth fallback, `WIFI_EVENT_AP_STACONNECTED` & `STADISCONNECTED` MAC/AID/reason dispatch |
| 34 | `system/task_watchdog` | `system/task_watchdog/main/task_watchdog_example_main.c` (103 lines) | Manual TWDT init (`3000ms`, dual-core `idle_core_mask`), task + user (`func_a`, `func_b`) subscription, status check, periodic feed loop, orderly unsubscribe, `xTaskNotifyGive`/`ulTaskNotifyTake`, TWDT deinit |
| 35 | `protocols/https_mbedtls` | `protocols/https_mbedtls/main/https_mbedtls_example_main.c` (269 lines) | TLS 1.3 + PSA Crypto HTTPS client: RNG seed, CRT bundle, hostname/config/setup, `WANT_READ`/`WANT_WRITE` handshake & partial write retries, `NEW_SESSION_TICKET`, cert-verify warning (`x509_crt_verify_info`), `PEER_CLOSE_NOTIFY`, error `mbedtls_strerror`, 10→0 countdown |
| 36 | `security/flash_encryption` | `security/flash_encryption/main/flash_encrypt_main.c` (182 lines) | Chip info (`esp32p4`), eFuse `SPI_BOOT_CRYPT_CNT`, `DISABLED`/`DEVELOPMENT`/`RELEASE` mode reporting, 32-byte plaintext→`esp_partition_write`/`read` vs raw `esp_flash_read` ciphertext audit, FATFS partition probe, `CONFIG_NVS_ENCRYPTION` `nvs_keys` secure NVS init |
| 37 | `protocols/icmp_echo` | `protocols/icmp_echo/main/echo_example_main.c` (244 lines) | Console REPL + `ping` arg parsing (`f64` timeout/interval ms conversion), hostname DNS + unknown host error, `on_ping_success`/`on_ping_timeout`/`on_ping_end` (`f32` packet loss % math) + session cleanup |

## Acceptance Criteria
1. **100% 4-way exact parity** (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) on all 7 examples in `crates/a2x-c/tests/aa2c_espidf_examples_wave5.rs`.
2. **ESP32-P4 RV32 cross-compilation & zero-leak audit** (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32` + `riscv32-esp-elf-size` + `riscv32-esp-elf-nm -u`) confirming **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o` across all 7 examples.
3. **AA2C gap remediation (if any)**: Fix any real AA2C compiler/runtime gap in `aa2c/core/` and rebuild the pure-Auto `aa2c` binary.
4. **Regression verification**: All Waves 1–5 ESP-IDF tests pass cleanly (40/40 test cases covering 38 official ESP-IDF v5.5.2 examples).
5. **Clean landing**: Report written to `docs/reports/plan-1552.md`, plan archived to `docs/plans/archive/1552-aace-aa2c-espidf-examples-wave5.md`, fast-forward merged to `master`, worktree removed.
