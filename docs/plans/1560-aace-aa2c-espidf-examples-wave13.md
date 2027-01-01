# PLAN-1560: Official ESP-IDF v5.5.2 Examples Wave 13 (Tier 16 — SmartConfig ESP-Touch v2, Wi-Fi WPS Multi-AP Fallback, RMT Musical Buzzer, ULP RISC-V Coprocessor, Hysteresis Analog Comparator, Network Packet Sniffer/PCAP & Temperature Threshold Monitor)

## Goal
Extend the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **87 → 94** verified official examples by adding **7 Tier 16 examples** in `crates/a2x-c/tests/aa2c_espidf_examples_wave13.rs`:

| # | Official ESP-IDF v5.5.2 Example | Key Coverage |
|---|---|---|
| 87 | `wifi/smart_config/main/smartconfig_main.c` | ESP-Touch v2 SmartConfig: STA init, SmartConfig task + event-group sync (`CONNECTED_BIT \| ESPTOUCH_DONE_BIT`), `SC_EVENT` (`SCAN_DONE`, `FOUND_CHANNEL`, `GOT_SSID_PSWD` w/ BSSID + 33B `RVD_DATA` hex dump, `SEND_ACK_DONE`) & clean stop/delete |
| 88 | `wifi/wps/main/wps.c` | Wi-Fi Protected Setup (WPS PIN/PBC): multi-AP credential table (`MAX_WPS_AP_CRED`), `WPS_ER_PIN` 8-digit PIN format, `WPS_ER_FAILED`/`TIMEOUT` restart, `WPS_ER_SUCCESS`, `MAX_RETRY_ATTEMPTS=2` disconnect retry + AP failover & `GOT_IP` |
| 89 | `peripherals/rmt/musical_buzzer/main/musical_buzzer_example_main.c` | RMT Musical Buzzer: 1MHz TX channel + musical score encoder playing all 66 notes of Beethoven's *Ode to Joy* with exact `loop_count = duration_ms * freq_hz / 1000` computed in pure Auto |
| 90 | `system/ulp/ulp_riscv/gpio/main/ulp_riscv_example_main.c` | ULP RISC-V Coprocessor GPIO Wakeup: RTC GPIO hold/pull config, embedded `_binary_ulp_main_bin` load + 20ms wakeup period + run on cold boot, `ESP_SLEEP_WAKEUP_ULP` wakeups (`Low`/`High`) & deep sleep entry (3 boot cycles) |
| 91 | `peripherals/analog_comparator/main/ana_cmpr_example_main.c` + `ana_cmpr_example_intr.c` | Hardware Analog Comparator with Hysteresis: monitor GPIO init, internal ref 70%↔30% VDD toggling callback on cross events, 100µs debounce `EXAMPLE_WAITE_TIME_US(1000)` & enable |
| 92 | `network/simple_sniffer/main/simple_sniffer_example_main.c` | Network Packet Sniffer + PCAP REPL: NVS erase retry, Wi-Fi NULL-mode init, multi-port Ethernet + 4-way `eth_event_handler`, FATFS history mount, `mount sd` (SPI + SDSPI mount + card info) / `unmount sd` console commands & banner |
| 93 | `peripherals/temperature_sensor/temp_sensor_monitor/main/temp_sensor_monitor_main.c` | Hardware Temperature Sensor Threshold Monitor: `10~50 °C` sensor, absolute thresholds (`high=50`, `low=-10`), `on_threshold` ISR callback firing on crossings & 20-sample `f32` Celsius telemetry loop |

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and run against deterministic host mocks as the reference oracle, achieving **100% 4-way exact parity** (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Any genuine AA2C compiler/runtime gap uncovered is fixed in pure-Auto `aa2c/core/` and rebuilt; `CBackendKind::Ra2c` remains the default in `ace-a2x-c`.
4. Combined Waves 1–13 regression passes cleanly (**96/96 tests** covering **94 official ESP-IDF v5.5.2 examples** + real LVGL v9.2.2 + AutoOS QEMU).
5. Report written to `docs/reports/plan-1560.md`, plan archived to `docs/plans/archive/1560-aace-aa2c-espidf-examples-wave13.md`, fast-forward merged to `master`, worktree and dev branch cleaned up.
