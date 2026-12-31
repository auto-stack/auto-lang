# PLAN-1556: Official ESP-IDF v5.5.2 Examples Wave 9 (Tier 12 — Tab5 ES8311 Audio Codec, UART Events, Partition Ops, Hardware eFuse, MQTT-over-TLS, UDP Server & SPI Handshake Sender)

## Goal
Extend the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **59 → 66** verified official examples (crossing **65+ official ESP-IDF v5.5.2 examples**) by adding **7 Tier 12 examples** in `crates/a2x-c/tests/aa2c_espidf_examples_wave9.rs`:

| # | Official ESP-IDF v5.5.2 Example | Key Coverage |
|---|---|---|
| 59 | `peripherals/i2s/i2s_codec/i2s_es8311/main/i2s_es8311_example.c` | **Tab 5 Audio Codec**: I2S master stereo 16kHz/384× MCLK + I2C ES8311 codec (`5.0f32`/`3.3f32` HW gain, vol + mic gain) + full-duplex `i2s_echo` + short-write warning |
| 60 | `peripherals/uart/uart_events/main/uart_events_example_main.c` | UART Hardware Event Queue: all 8 branches (`DATA`, `FIFO_OVF`, `BUFFER_FULL`, `BREAK`, `PARITY_ERR`, `FRAME_ERR`, `PATTERN_DET` `pos>=0` & `pos==-1`, unknown) |
| 61 | `storage/partition_api/partition_ops/main/main.c` | SPI Flash Partition API: `find_first("storage")`, full erase, write, readback `memcmp`, sector-aligned erase & `0xFF` erase verification |
| 62 | `system/efuse/main/efuse_main.c` | Hardware eFuse & Security: Flash Encryption & Secure Boot RELEASE checks, RS coding scheme, MAC + `secure_version`, virtual batch write begin/commit + custom fields readback |
| 63 | `protocols/mqtt/ssl/main/app_main.c` | MQTT over TLS/SSL: PEM cert verification, `CONNECTED`/`SUBSCRIBED`/`UNSUBSCRIBED`/`PUBLISHED`/`DATA` (`"send binary please"` → `partition_mmap` publish)/`ERROR` (TLS+refused+unknown)/`DISCONNECTED` |
| 64 | `protocols/sockets/udp_server/main/udp_server.c` | IPv4 UDP Echo Server: `socket`→`SO_RCVTIMEO`→`bind`→`recvfrom`+`inet_ntoa_r`+`sendto` echo + timeout/send-err restart + `socket`-fail exit |
| 65 | `peripherals/spi_slave/sender/main/app_main.c` | SPI Master→Slave Handshake: GPIO posedge ISR with 1000us debounce in Auto, binary semaphore, 5MHz 128B full-duplex transactions & truncation check |

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and run against deterministic host mocks as the reference oracle, achieving **100% 4-way exact parity** (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Any genuine AA2C compiler/runtime gap uncovered is fixed in pure-Auto `aa2c/core/` and rebuilt; `CBackendKind::Ra2c` remains the default in `ace-a2x-c`.
4. Combined Waves 1–9 regression passes cleanly (**68/68 tests** covering **66 official ESP-IDF v5.5.2 examples** + real LVGL v9.2.2 + AutoOS QEMU).
5. Report written to `docs/reports/plan-1556.md`, plan archived to `docs/plans/archive/1556-aace-aa2c-espidf-examples-wave9.md`, fast-forward merged to `master`, worktree and dev branch cleaned up.
