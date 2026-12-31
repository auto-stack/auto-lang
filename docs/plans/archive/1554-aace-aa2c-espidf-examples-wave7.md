# PLAN-1554: Official ESP-IDF v5.5.2 Examples Wave 7 (Tier 10 — Hardware JPEG Decode, 2D PPA+DSI, GPTimer, TinyUSB CDC-ACM, UDP Socket, Light Sleep & Touch Sensor V3, AA2C + RA2C)

## Goal
Extend the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **45** to **52** verified official examples (crossing the **50+ official ESP-IDF examples** milestone!) by adding **7 Tier 10 examples** spanning ESP32-P4 hardware JPEG decode, ESP32-P4 hardware 2D PPA (SRM/Blend/Fill) + MIPI-DSI, GPTimer 3-mode alarm, TinyUSB dual-port CDC-ACM serial, IPv4 UDP client, Light Sleep microsecond wakeup timing, and Capacitive Touch Sensor V3 calibration.

## Target Official ESP-IDF v5.5.2 Examples (Unmodified Reference Oracles)

| # | Example | Official C Source | Subsystems & Verification Focus |
|---|---|---|---|
| 45 | `peripherals/jpeg/jpeg_decode` | `peripherals/jpeg/jpeg_decode/main/jpeg_decode_main.c` (204 lines) | Tab5 ESP32-P4 Hardware JPEG Decoder: SDMMC LDO + 4-bit mount, 1080p & 720p `fseek`/`ftell`/`fread`, DMA alloc (`1920*1088*3` RGB888 & `720*1280` GRAY), `jpeg_decoder_get_info`, dual hardware decode + `fwrite`, SD unmount + missing-file error path |
| 46 | `peripherals/timer_group/gptimer` | `peripherals/timer_group/gptimer/main/gptimer_example_main.c` (171 lines) | Hardware GPTimer (1 MHz, `u64` ticks): Phase 1 one-shot stop-at-alarm + `set/get_raw_count(100)`, Phase 2 auto-reload (4 events + 1 missed timeout), Phase 3 dynamic alarm bump (`+1M` per ISR), disable & delete |
| 47 | `peripherals/usb/device/tusb_serial_device` | `peripherals/usb/device/tusb_serial_device/main/tusb_serial_device_main.c` (127 lines) | TinyUSB dual-port CDC-ACM (`ACM_0`/`ACM_1`): driver install, RX + DTR/RTS line-state callbacks, FreeRTOS queue, channel hexdump + echo `write_queue`/`write_flush` (OK + read/flush error paths) |
| 48 | `protocols/sockets/udp_client` | `protocols/sockets/udp_client/main/udp_client.c` (141 lines) | IPv4 UDP client: `SOCK_DGRAM`, `setsockopt(SO_RCVTIMEO, 10s)`, `sendto`/`recvfrom` echo, `"OK: "` reconnect trigger, `recvfrom` EAGAIN timeout, `sendto` ENETUNREACH recovery, and `socket` EMFILE exit |
| 49 | `system/light_sleep` | `system/light_sleep/main/light_sleep_example_main.c` (83 lines) | Light Sleep 4-cause wakeup (`TIMER`/`GPIO`+wait-inactive/`UART`+`vTaskDelay(1)`/`other`), UART TX idle wait, pure Auto `i64` microsecond timestamp & sleep duration (`t_after / 1000`, `(t_after - t_before) / 1000`) |
| 50 | `peripherals/touch_sensor/touch_sens_basic` | `peripherals/touch_sensor/touch_sens_basic/main/touch_sens_basic_example_main.c` (183 lines) | Capacitive Touch Sensor V3: 4 channels × 2 frequency-hopping configs, 3× initial oneshot scan, pure Auto `f32` `benchmark * 0.015f32` threshold calibration, active/inactive callbacks, continuous benchmark/smooth loop |
| 51 | `peripherals/ppa/ppa_dsi` | `peripherals/ppa/ppa_dsi/main/ppa_dsi_main.c` (402 lines) | Tab5 ESP32-P4 Hardware 2D PPA + MIPI-DSI: SRM ping-pong double-buffered scale (`0.5×/1×/1.5×`) + rotate 90°/270° + mirror XY, Blend (alpha-scale + RGB color-keying), Fill (4-edge ARGB frame), unregister & DSI destroy |

## Acceptance Criteria
1. **100% 4-way exact parity** (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) on all 7 examples in `crates/a2x-c/tests/aa2c_espidf_examples_wave7.rs`.
2. **ESP32-P4 RV32 cross-compilation & zero-leak audit** confirming **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o` across all 7 examples.
3. **AA2C gap remediation (if any)**: Fix any real AA2C compiler/runtime gap in `aa2c/core/` and rebuild the pure-Auto `aa2c` binary.
4. **Regression verification**: All Waves 1–7 ESP-IDF tests pass cleanly (54/54 test cases covering **52 official ESP-IDF v5.5.2 examples**).
5. **Clean landing**: Report written to `docs/reports/plan-1554.md`, plan archived to `docs/plans/archive/1554-aace-aa2c-espidf-examples-wave7.md`, fast-forward merged to `master`, worktree removed.
