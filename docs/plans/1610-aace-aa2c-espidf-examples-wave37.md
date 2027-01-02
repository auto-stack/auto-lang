# PLAN-1610: Official ESP-IDF v5.5.2 Examples Wave 37 (Tier 40 — Peripherals Part 1: 14 Examples)

- **Status**: in_progress
- **Owner**: Antigravity
- **Goal**: Introduce shared test harness `crates/a2x-c/tests/espidf_wave_common/mod.rs` and expand 4-way verified (`Official C == AA2C-opt == AA2C-std == RA2C`) + ESP32-P4 RV32 freestanding examples from **264** to **278** (**+14**), cutting remaining `peripherals` from 27 down to **13** (1 wave away from 100%).

## Scope (14 Official ESP-IDF v5.5.2 Peripherals Examples)
1. `t40_264`: `peripherals/dedicated_gpio/soft_spi/main/soft_spi_master_main.c`
2. `t40_265`: `peripherals/gpio/matrix_keyboard/main/matrix_keyboard_example_main.c`
3. `t40_266`: `peripherals/timer_group/wiegand_interface/main/wiegand_example_main.c`
4. `t40_267`: `peripherals/usb_serial_jtag/usb_serial_jtag_echo/main/usb_serial_echo_main.c`
5. `t40_268`: `peripherals/usb/device/tusb_console/main/tusb_console_main.c`
6. `t40_269`: `peripherals/usb/host/cherryusb_host/main/main.c`
7. `t40_270`: `peripherals/i2c/i2c_tools/main/i2ctools_example_main.c`
8. `t40_271`: `peripherals/touch_sensor/touch_element/touch_element_waterproof/main/waterproof_example_main.c`
9. `t40_272`: `peripherals/touch_sensor/touch_element/touch_button/main/touch_button_example_main.c`
10. `t40_273`: `peripherals/touch_sensor/touch_element/touch_elements_combination/main/touch_elements_example_main.c`
11. `t40_274`: `peripherals/parlio/parlio_tx/advanced_rgb_led_matrix/main/advanced_rgb_led_matrix_example_main.c`
12. `t40_275`: `peripherals/usb/host/uvc/main/main.c`
13. `t40_276`: `peripherals/camera/dvp_spi_lcd/main/dvp_spi_lcd_main.c`
14. `t40_277`: `peripherals/i2s/i2s_advance/i2s_usb/main/i2s_usb_example_main.c`

## Acceptance Contract
- All 14 examples pass 4-way stdout parity (`Official ESP-IDF C == AA2C-opt == AA2C-std == RA2C`) with zero modifications to official ESP-IDF C sources.
- Both `AA2C-opt` and `AA2C-std` C11 outputs compile cleanly with `-std=c11 -Wall -Werror` and ESP32-P4 RV32 freestanding `-Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror` with zero leaks.
- Keep `aa2c/` 100% pure Auto and `CBackendKind::Ra2c` default.
