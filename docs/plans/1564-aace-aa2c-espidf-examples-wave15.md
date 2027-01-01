# PLAN-1564: Official ESP-IDF v5.5.2 Examples Wave 15 (Tier 18 — POSIX Pthread, Half-Duplex SPI EEPROM, Brushed DC Motor PID Control, CPU Perfmon, HMAC Soft JTAG Security, RMT DShot300 ESC & Himem Bank-Switched PSRAM)

## Goal
Extend the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **101 → 108** verified official examples by adding **7 Tier 18 examples** in `crates/a2x-c/tests/aa2c_espidf_examples_wave15.rs`:

| # | Official ESP-IDF v5.5.2 Example | Key Coverage |
|---|---|---|
| 101 | `system/pthread/main/pthread_example.c` | POSIX `pthread` on FreeRTOS: default thread, `pthread_attr_setstacksize(16384)`, `esp_pthread_set_cfg` (`stack=32768, prio+=2`), `pthread_join`, `pthread_self` & stack high-water mark |
| 102 | `peripherals/spi_master/hd_eeprom/main/spi_eeprom_main.c` | Half-Duplex SPI Master AT93C46D EEPROM: SPI2 bus init, ISR service, write-enable, byte-by-byte write & readback of `"Hello World!"` |
| 103 | `peripherals/mcpwm/mcpwm_bdc_speed_control/main/mcpwm_bdc_control_example_main.c` | Brushed DC Motor Closed-Loop PID Speed Control: 25kHz MCPWM + quadrature PCNT encoder + incremental PID (`kp=0.6, ki=0.4, kd=0.2`) + 10ms loop + Serial-Studio `/*%d*/` telemetry |
| 104 | `system/perfmon/main/perfmon_example_main.c` | CPU Hardware Performance Monitor: `xtensa_perfmon_exec` across all-counters mask & user-defined 7-counter table (`repeat_count=200`, `tracelevel=-1`) |
| 105 | `security/hmac_soft_jtag/main/{example_main.c,jtag_commands.c}` | Hardware HMAC Soft-JTAG Security (`security/` #3): UART REPL, eFuse hard/soft-disable checks, 64-hex-char token validator + byte parser, `esp_hmac_jtag_enable` / `disable` |
| 106 | `peripherals/rmt/dshot_esc/main/dshot_esc_example_main.c` | RMT DShot300 Drone ESC: 40MHz TX channel + DShot300 encoder (`post_delay=50µs`), zero-throttle arming & 90-step `100..990` throttle ramp with `rmt_disable`/`rmt_enable` restart |
| 107 | `system/himem/main/himem_example_main.c` | High-Memory Bank-Switched PSRAM (`himem`): 32KiB bank mapping (`alloc`/`map`/`unmap`/`free`), seeded PRNG fill & bit-exact readback verification across all free banks |

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and run against deterministic host mocks as the reference oracle, achieving **100% 4-way exact parity** (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Any genuine AA2C compiler/runtime gap uncovered is fixed in pure-Auto `aa2c/core/` and rebuilt; `CBackendKind::Ra2c` remains the default in `ace-a2x-c`.
4. Combined Waves 1–15 regression passes cleanly (**110/110 tests** covering **108 official ESP-IDF v5.5.2 examples** + real LVGL v9.2.2 + AutoOS QEMU).
5. Report written to `docs/reports/plan-1564.md`, plan archived to `docs/plans/archive/1564-aace-aa2c-espidf-examples-wave15.md`, fast-forward merged to `master`, worktree and dev branch cleaned up.
