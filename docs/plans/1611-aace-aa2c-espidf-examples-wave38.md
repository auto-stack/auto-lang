# PLAN-1611: Official ESP-IDF v5.5.2 Examples Wave 38 (Tier 41 — Peripherals Part 2: 7 Examples)

- **Status**: in_progress
- **Owner**: Antigravity
- **Goal**: Expand 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding examples from **278** to **285** (**+7**), cutting remaining `peripherals` from 13 down to **6** (closing `peripherals` to 100% in Wave 39).

## Scope (7 Official ESP-IDF v5.5.2 Peripherals Examples)
1. `t41_278`: `peripherals/i2s/i2s_codec/i2s_es7210_tdm/main/i2s_es7210_record_example.c`
2. `t41_279`: `peripherals/ledc/ledc_gamma_curve_fade/main/ledc_gamma_curve_fade_example_main.c`
3. `t41_280`: `peripherals/mcpwm/mcpwm_bldc_hall_control/main/mcpwm_bldc_hall_control_example_main.c`
4. `t41_281`: `peripherals/lcd/i80_controller/main/i80_controller_example_main.c`
5. `t41_282`: `peripherals/spi_slave_hd/append_mode/slave/main/app_main.c`
6. `t41_283`: `peripherals/spi_slave_hd/segment_mode/seg_master/main/app_main.c`
7. `t41_284`: `peripherals/spi_slave_hd/segment_mode/seg_slave/main/app_main.c`

## Acceptance Contract
- All 7 examples pass 4-way stdout parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`) with zero modifications to official ESP-IDF C sources.
- Both `AA2C-opt` and `AA2C-std` C11 outputs compile cleanly with `-std=c11 -Wall -Werror` and ESP32-P4 RV32 freestanding `-Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror` with zero leaks.
- Keep `aa2c/` 100% pure Auto and `CBackendKind::Ra2c` default.
