# PLAN-1557: Official ESP-IDF v5.5.2 Examples Wave 10 (Tier 13 — LEDC Fade, MCPWM Ultrasonic HC-SR04, Sigma-Delta Sine DAC, SPI Slave Receiver, HTTP Persistent Sockets, I2C EEPROM & DAC Cosine Wave)

## Goal
Extend the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **66 → 73** verified official examples (crossing the **70+ official ESP-IDF v5.5.2 examples** milestone!) by adding **7 Tier 13 examples** in `crates/a2x-c/tests/aa2c_espidf_examples_wave10.rs`:

| # | Official ESP-IDF v5.5.2 Example | Key Coverage |
|---|---|---|
| 66 | `peripherals/ledc/ledc_fade/main/ledc_fade_example_main.c` | 4-channel HW PWM LEDC fade: inverted/normal channels, `cb_ledc_fade_end_event` ISR + counting semaphore, fade up/down + instant duty up/down |
| 67 | `peripherals/mcpwm/mcpwm_capture_hc_sr04/main/mcpwm_capture_hc_sr04.c` | HC-SR04 ultrasonic sensor: MCPWM dual-edge capture ISR (`u32` tick delta), `f64`/`f32` `pulse_width_us` & `/ 58` cm math, `> 35000` out-of-range filter |
| 68 | `peripherals/sigma_delta/sdm_dac/main/sdm_dac_example_main.c` | Sigma-Delta 100Hz Sine Wave DAC: 100-point `sin` LUT (`int8_t`), 10MHz SDM + 1MHz GPTimer 100us ISR streaming + buffer wrap-around |
| 69 | `peripherals/spi_slave/receiver/main/app_main.c` | SPI Slave Receiver: `post_setup_cb` / `post_trans_cb` handshake GPIO toggling, DMA alloc, 128B full-duplex transactions, `disable`/`delay`/`enable` power-save cycle |
| 70 | `protocols/http_server/persistent_sockets/main/main.c` | Stateful HTTP Persistent Sockets Adder Server: `POST`/`PUT`/`GET`, `/login`/`/logout` session ctx lifecycle + `free_ctx`, `408` timeout, Wi-Fi stop/restart |
| 71 | `peripherals/i2c/i2c_eeprom/main/i2c_eeprom_main.c` | I2C Master EEPROM (`0x50`): 48B write, `wait_idle`, readback, pure-Auto 16-bytes-per-row hex dump formatter (`disp_buf`) |
| 72 | `peripherals/dac/dac_cosine_wave/main/dac_cosine_example_main.c` | Dual-Channel DAC Cosine Wave (0°/180° phase, `force_set_freq` 8kHz) + ADC2 oneshot loopback monitor task |

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and run against deterministic host mocks as the reference oracle, achieving **100% 4-way exact parity** (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Any genuine AA2C compiler/runtime gap uncovered is fixed in pure-Auto `aa2c/core/` and rebuilt; `CBackendKind::Ra2c` remains the default in `ace-a2x-c`.
4. Combined Waves 1–10 regression passes cleanly (**75/75 tests** covering **73 official ESP-IDF v5.5.2 examples** + real LVGL v9.2.2 + AutoOS QEMU).
5. Report written to `docs/reports/plan-1557.md`, plan archived to `docs/plans/archive/1557-aace-aa2c-espidf-examples-wave10.md`, fast-forward merged to `master`, worktree and dev branch cleaned up.
