# PLAN-1563: Official ESP-IDF v5.5.2 Examples Wave 14 (Tier 17 — 100+ Official Examples Milestone: MCPWM Servo Control, TinyUSB MIDI Device, Wi-Fi Power Save, Default Event Loop, L2TAP Raw Ethernet VFS, DAC Oneshot Ramp & Non-Blocking BSD TCP Client/Server)

## Goal
Cross the **100+ Official ESP-IDF v5.5.2 Examples Milestone** (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) by expanding verified dual-backend support from **94 → 101** official examples in `crates/a2x-c/tests/aa2c_espidf_examples_wave14.rs`:

| # | Official ESP-IDF v5.5.2 Example | Key Coverage |
|---|---|---|
| 94 | `peripherals/mcpwm/mcpwm_servo_control/main/mcpwm_servo_control_example_main.c` | MCPWM Servo Control: 1MHz/20ms timer+operator+comparator+generator, pure-Auto pulse-width mapping `-90°..+90°` → `500..2500 µs` & `-60°..+60°` sweep turnaround |
| 95 | `peripherals/usb/device/tusb_midi/main/tusb_midi_main.c` | TinyUSB MIDI Device: USB descriptor install, 286ms periodic timer streaming 64-note melody (`NOTE_ON`/`NOTE_OFF` with wraparound) & MIDI packet RX task |
| 96 | `wifi/power_save/main/power_save.c` | Wi-Fi 802.11 Power Save: NVS retry, PM DFS + tickless light sleep, listen interval + inactive time + `WIFI_PS_MIN_MODEM`, beacon-offset unstable resample (`f32`) |
| 97 | `system/esp_event/default_event_loop/main/main.c` | ESP Default Event Loop: 8 handlers across `TIMER_EVENTS`, `TASK_EVENTS`, `ESP_EVENT_ANY_ID` & `ESP_EVENT_ANY_BASE`, timer expiry stop/delete & runtime handler unregister |
| 98 | `protocols/l2tap/main/l2tap_main.c` | Raw Layer-2 Ethernet L2TAP VFS (`/dev/net/tap`): blocking echo (`0x2220`), non-blocking `select()` echo (`0x2221`), broadcast Hello TX (`0x2223`) & MAC-swap echo frame builder |
| 99 | `peripherals/dac/dac_oneshot/main/dac_oneshot_example_main.c` | Dual-Channel DAC Oneshot + ADC2 Monitor: `(val + 10) % 250` ramp wraparound across 2 channels & ADC2 readback loop |
| 100 | `protocols/sockets/non_blocking/main/non_blocking_socket_example.c` | **#100 Milestone!** Non-Blocking BSD TCP Server + Client: `fcntl(O_NONBLOCK)`, `accept(EWOULDBLOCK)`, `connect(EINPROGRESS)` + `select()` + `getsockopt(SO_ERROR)`, `EAGAIN` retry send/recv & echo teardown |

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and run against deterministic host mocks as the reference oracle, achieving **100% 4-way exact parity** (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Any genuine AA2C compiler/runtime gap uncovered is fixed in pure-Auto `aa2c/core/` and rebuilt; `CBackendKind::Ra2c` remains the default in `ace-a2x-c`.
4. Combined Waves 1–14 regression passes cleanly (**103/103 tests** covering **101 official ESP-IDF v5.5.2 examples** + real LVGL v9.2.2 + AutoOS QEMU).
5. Report written to `docs/reports/plan-1563.md`, plan archived to `docs/plans/archive/1563-aace-aa2c-espidf-examples-wave14.md`, fast-forward merged to `master`, worktree and dev branch cleaned up.
