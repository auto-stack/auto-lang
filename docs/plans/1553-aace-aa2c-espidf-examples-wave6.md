# PLAN-1553: Official ESP-IDF v5.5.2 Examples Wave 6 (Tier 9 — MIPI-CSI Camera+ISP+DSI, TinyUSB HID, TWAI CAN Recovery, WebSocket Server, Deep Sleep Multi-Wakeup, FreeRTOS Real-Time Stats & Wear Levelling, AA2C + RA2C)

## Goal
Extend the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **38** to **45** verified official examples by adding **7 Tier 9 examples** spanning ESP32-P4 MIPI-CSI Camera/ISP/MIPI-DSI pipeline, TinyUSB composite Keyboard+Mouse HID, TWAI/CAN bus-off recovery, WebSocket Echo Server with pre-handshake auth & async work queue, Deep Sleep multi-source wakeup with `u64` pin masks, FreeRTOS multi-core real-time CPU stats, and SPI Flash Wear-Levelling FATFS.

## Target Official ESP-IDF v5.5.2 Examples (Unmodified Reference Oracles)

| # | Example | Official C Source | Subsystems & Verification Focus |
|---|---|---|---|
| 38 | `peripherals/camera/mipi_isp_dsi` | `peripherals/camera/mipi_isp_dsi/main/mipi_isp_dsi_main.c` (158 lines) | Tab5 ESP32-P4 MIPI-CSI→ISP→MIPI-DSI match: MIPI LDO, 800×640 RGB565 framebuffer sizing (`1,024,000 B`), SCCB sensor init, 2-lane CSI controller + callbacks, 80 MHz ISP (`RAW8→RGB565`), cache sync, DPI panel init & capture loop + error paths |
| 39 | `peripherals/usb/device/tusb_hid` | `peripherals/usb/device/tusb_hid/main/tusb_hid_example_main.c` (191 lines) | TinyUSB composite Keyboard + Mouse HID: GPIO BOOT config, driver install, Keyboard `'a'` press/release, 100-step 4-direction square mouse trajectory (`DISTANCE_MAX=125, DELTA_SCALAR=5`) in pure Auto, button-gated re-trigger loop |
| 40 | `peripherals/twai/twai_error_recovery` | `peripherals/twai/twai_error_recovery/main/twai_recovery_main.c` (102 lines) | CAN/TWAI bus-off error recovery: on-chip node (`100 kbps`, self-test), `on_error` + `on_state_change` callbacks (`error_active→warning→passive→bus_off→active`), `twai_node_recover()` polling wait loop, frame TX resume, disable & delete |
| 41 | `protocols/http_server/ws_echo_server` | `protocols/http_server/ws_echo_server/main/ws_echo_server.c` (242 lines) | WebSocket Echo Server: `ws_pre_handshake_cb` token auth (`token=valid` accept/reject), 2-phase `httpd_ws_recv_frame`, echo reply, `"Trigger async"` → `httpd_queue_work` → `ws_async_send`, Wi-Fi disconnect/reconnect server stop/restart |
| 42 | `system/deep_sleep` | `system/deep_sleep/main/deep_sleep_example_main.c` (156 lines) | 5-boot multi-source wakeup: `UNDEFINED`, `TIMER` elapsed ms math, `GPIO` `u64` bitmask pin scan (`1<<7`), `EXT0`, `EXT1` >32-bit `u64` bitmask scan (`1ULL<<33`), timer wakeup config (`20s`) & `esp_deep_sleep_start()` |
| 43 | `system/freertos/real_time_stats` | `system/freertos/real_time_stats/main/real_time_stats_example_main.c` (188 lines) | FreeRTOS multi-core CPU % stats: counting/binary semaphore sync, O(N²) start/end task handle matching in pure Auto, dual-core `% = elapsed*100/(total*2)`, Deleted & Created task detection, `total_elapsed==0` error path |
| 44 | `storage/wear_levelling` | `storage/wear_levelling/main/wear_levelling_example_main.c` (131 lines) | SPI Flash Wear-Levelling FATFS: mount `/spiflash`, write/read `hello.txt`, `format_rw_wl` + verify gone, write/read `nihao.txt`, `unmount_rw_wl` + mount failure path |

## Acceptance Criteria
1. **100% 4-way exact parity** (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) on all 7 examples in `crates/a2x-c/tests/aa2c_espidf_examples_wave6.rs`.
2. **ESP32-P4 RV32 cross-compilation & zero-leak audit** confirming **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o` across all 7 examples.
3. **AA2C gap remediation (if any)**: Fix any real AA2C compiler/runtime gap in `aa2c/core/` and rebuild the pure-Auto `aa2c` binary.
4. **Regression verification**: All Waves 1–6 ESP-IDF tests pass cleanly (47/47 test cases covering 45 official ESP-IDF v5.5.2 examples).
5. **Clean landing**: Report written to `docs/reports/plan-1553.md`, plan archived to `docs/plans/archive/1553-aace-aa2c-espidf-examples-wave6.md`, fast-forward merged to `master`, worktree removed.
