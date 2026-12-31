# PLAN-1551: Official ESP-IDF v5.5.2 Examples Wave 4 (Tier 7 — BLE NimBLE, SNTP/Sleep, TCP Sockets, SPIFFS, PCNT, HTTPS OTA & Console REPL, AA2C + RA2C)

## Goal
Extend the progressive official **ESP-IDF v5.5.2** examples support ladder for **BOTH** pure-Auto **AA2C** (`aa2c/7`, `emit-lib` & `emit-lib-opt`) AND Rust **RA2C** (`ace-a2x-c::foreign::ForeignTargetProvider`, `Family::Collections`) from **24** to **31** verified official examples by adding **7 Tier 7 examples** spanning Bluetooth NimBLE, SNTP + Deep Sleep, IPv4 TCP Sockets, SPIFFS VFS, PCNT Quadrature Rotary Encoder, HTTPS OTA Firmware Upgrade, and USB-Serial-JTAG Console REPL.

## Target Official ESP-IDF v5.5.2 Examples (Unmodified Reference Oracles)
All 7 reference `.c` files are compiled directly unmodified from `/home/zpm/autostack/plan-artifacts/plan-126/sdk/esp-idf/examples/`:

| # | Example | Official C Source | Subsystems & Verification Focus |
|---|---|---|---|
| 24 | `bluetooth/nimble/blehr` | `bluetooth/nimble/blehr/main/main.c` (308 lines) | BLE NimBLE GAP/GATT Heart Rate Sensor (Tab5 ESP32-C6 match): NVS init/erase recovery, `blehr_on_sync` address print + advertise, GAP event FSM (`CONNECT` ok/fail→re-adv, `MTU`, `SUBSCRIBE` matching/mismatched handle, `DISCONNECT`→re-adv, `ADV_COMPLETE`→re-adv), heart-rate timer tick (`90..159->90` wrap, notify & stop/reset) |
| 25 | `protocols/sntp` | `protocols/sntp/main/sntp_example_main.c` (226 lines) | Multi-boot RTC `boot_count`, `obtain_time()` server enumeration + SNTP timeout retry loop `(1/15..N/15)`, NY (`EST5EDT`) + Shanghai (`CST-8`) TZ formatting, Boot 2 smooth-sync `int64_t` microsecond error injection + `adjtime` convergence loop, `esp_deep_sleep(10_000_000LL)` |
| 26 | `protocols/sockets/tcp_client` | `protocols/sockets/tcp_client/main/tcp_client_v4.c` (92 lines) | IPv4 POSIX TCP client reconnect loop: `inet_pton`/`htons`/`socket`/`connect`, inner `send`/`recv` echo + null-termination, recovery across `recv < 0`, `send < 0`, `shutdown`/`close` + reconnect, and `connect != 0` exit |
| 27 | `storage/spiffs` | `storage/spiffs/main/spiffs_example_main.c` (126 lines) | SPIFFS VFS lifecycle across 4 scenarios: happy path + existing `foo.txt` `stat`/`unlink`/`rename`/`fgets` strip-newline, corrupt `used > total` `esp_spiffs_check()` self-repair, `esp_spiffs_info` failure → `esp_spiffs_format()`, and `ESP_ERR_NOT_FOUND` mount failure |
| 28 | `peripherals/pcnt/rotary_encoder` | `peripherals/pcnt/rotary_encoder/main/rotary_encoder_example_main.c` (105 lines) | Quadrature PCNT unit (`[-100, +100]`), glitch filter (`1000 ns`), dual channels (`GPIO 0`/`GPIO 2`) complementary edge/level actions, 5 watch points (`-100, -50, 0, 50, 100`), ISR callback → FreeRTOS queue + light-sleep wake setup + queue/poll event loop |
| 29 | `system/ota/simple_ota_example` | `system/ota/simple_ota_example/main/simple_ota_example.c` (207 lines) | NVS recovery, 32-byte SHA-256 hex digest formatting for bootloader & running partition, Wi-Fi `WIFI_PS_NONE`, 8-event `_http_event_handler` FSM, `esp_https_ota` success (`esp_restart`) + failure recovery |
| 30 | `system/console/basic` | `system/console/basic/main/console_example_main.c` (122 lines) | ESP32-P4 USB-Serial-JTAG REPL bringup (Tab5 match): NVS recovery, FATFS wear-levelling history mount (OK + error path), 6 command registrations (`help`, `system_common`, `light_sleep`, `deep_sleep`, `wifi`, `nvs`), REPL config (`esp32p4>`) + `esp_console_start_repl` |

## Acceptance Criteria
1. **100% 4-way exact parity** (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) on all 7 examples across normal + error/recovery paths in `crates/a2x-c/tests/aa2c_espidf_examples_wave4.rs`.
2. **ESP32-P4 RV32 cross-compilation & zero-leak audit** (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32` + `riscv32-esp-elf-size` + `riscv32-esp-elf-nm -u`) confirming **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o` across all 7 examples.
3. **AA2C gap remediation (if any)**: Any real AA2C compiler/runtime gap surfaced during Wave 4 is fixed directly in `aa2c/core/` and rebuilt into the pure-Auto `aa2c` binary.
4. **Regression verification**: All Waves 1–4 ESP-IDF tests (`aa2c_espidf_examples_ladder`, `aa2c_espidf_examples_wave2`, `aa2c_espidf_examples_wave3`, `aa2c_espidf_examples_wave4`, `aa2c_idiomatic_espidf_parity`) pass cleanly (33/33 test cases covering 31 official ESP-IDF v5.5.2 examples).
5. **Clean landing**: Report written to `docs/reports/plan-1551.md`, plan archived to `docs/plans/archive/1551-aace-aa2c-espidf-examples-wave4.md`, fast-forward merged to `master`, worktree removed.
