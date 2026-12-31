# PLAN-1550: Official ESP-IDF v5.5.2 Examples Wave 3 — Protocols, GPS NMEA Parser & High-Complexity Drivers (AA2C + RA2C)

- **Status**: In Progress
- **Owner**: Antigravity
- **Scope**: `crates/a2x-c/tests/aa2c_espidf_examples_wave3.rs`, plus any `aa2c/core/` fixes uncovered by Wave 3.
- **Baseline**: `PLAN-1548` + `PLAN-1549` merged on `master` (`15aa1ebe5c`) with 18 official ESP-IDF v5.5.2 examples verified 4-way (`Official C == AA2C-opt == AA2C-std == RA2C`).

## Goal

Expand official **ESP-IDF v5.5.2** example support from 18 to **24 official examples** by adding **6 high-complexity Wave 3 (`Tier 6`) examples** covering RMT WS2812 HSV color-space math, POSIX TCP HTTP client with error recovery, MQTT over TCP 7-event state machine, HTTP Server with dynamic URI & 404 registration, GPS NMEA-0183 byte-level protocol parser with XOR CRC & lat/lon `f32` math, and SPI Master ILI9341/ST7789 pipelined DMA LCD driver:

### Tier 6 — Protocols, Parsers & High-Complexity Drivers
18. `peripherals/rmt/led_strip/main/led_strip_example_main.c` — `led_strip_hsv2rgb` 6-sector modulo HSV->RGB conversion (`f32`) across 24 GRB LEDs × full 360° rainbow chase, bit-exact 72-byte WS2812 framebuffer parity.
19. `protocols/http_request/main/http_request_example_main.c` — POSIX/lwIP TCP socket HTTP/1.0 client (`getaddrinfo`, `socket`, `connect`, `write`, `setsockopt(SO_RCVTIMEO)`, chunked `read`, `close`, 10..0 countdown) across DNS-fail, connect-fail, and HTTP 200 multi-chunk recovery.
20. `protocols/mqtt/tcp/main/app_main.c` — Full MQTT over TCP 7-event state machine (`CONNECTED`, `SUBSCRIBED`, `UNSUBSCRIBED`, `PUBLISHED`, `DATA`, `ERROR` with nested TLS/socket errno logging, `DISCONNECTED`, unknown default).
21. `protocols/http_server/simple/main/main.c` — ESP-IDF HTTP Server (`/hello` GET headers + query params + custom headers + post-send check, `/echo` POST multi-chunk body echo with `TIMEOUT` retry, `/ctrl` PUT dynamic URI unregister/re-register + custom `http_404_error_handler` socket policy).
22. `peripherals/uart/nmea0183_parser/main/nmea_parser.c` — Real GPS NMEA-0183 byte-stream parser (`$`/`*`/`\r` state machine, XOR hex CRC check, `$GPGGA` & `$GPRMC` fields, `ddmm.mmmm` -> decimal degree `f32` math, UTC `HHMMSS.sss`, bad-CRC rejection, unknown sentence dispatch).
23. `peripherals/spi_master/lcd/main/spi_master_example_main.c` — SPI Master ILI9341/ST7789 LCD driver (`lcd_get_id` bus lock + auto-detect, command table init with bit-7 delay & `0xFF` sentinel, `pre_cb` DC toggle, 6-transaction pipelined double-buffered DMA `send_lines` / `send_line_finish`).

## Acceptance Criteria
1. All 6 Wave 3 official ESP-IDF examples pass 4-way exact trace/pixel parity (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 6 compile cleanly under ESP32-P4 RV32 (`-Os -std=c11 -ffreestanding -Wall -Werror -march=rv32imafc_zicsr_zifencei`) with 0 libc/FreeRTOS symbol leaks.
3. Combined 24-example ESP-IDF test suites pass 100%, merged `--ff-only` to `master`, report written to `docs/reports/plan-1550.md`, plan archived, worktree removed.
