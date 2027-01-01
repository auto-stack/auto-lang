# PLAN-1568: Official ESP-IDF v5.5.2 Examples Wave 19 (Tier 22 — RS-485 Half-Duplex UART, Async Dual-Task UART, DAC Continuous DMA 4-Waveform Signal Generator, USB Host CDC-ACM, HTTPS X.509 Certificate Bundle, SPI Flash Auto-Suspend ISR & PSRAM XIP Execution)

## Goal
Expand the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **129 → 136** verified official examples across all **19/19 C top-level categories**, adding 7 completely new real-world examples in `crates/a2x-c/tests/aa2c_espidf_examples_wave19.rs`:

1. `t22_129`: `peripherals/uart/uart_echo_rs485/main/rs485_example.c` (Industrial RS-485 Half-Duplex UART: `UART_MODE_RS485_HALF_DUPLEX`, RTS DE/RE, `uart_set_rx_timeout`, framed hex dump + `\r→\n` echo & idle `.` heartbeat)
2. `t22_130`: `peripherals/uart/uart_async_rxtxtasks/main/uart_async_rxtxtasks_main.c` (Async Dual-Task UART TX + RX: `tx_task` + `rx_task`, `uart_write_bytes`/`uart_read_bytes`, `ESP_LOG_BUFFER_HEXDUMP`)
3. `t22_131`: `peripherals/dac/dac_continuous/signal_generator/main/{dac_continuous_example_main.c,dac_continuous_example_dma.c}` (DAC Continuous DMA 4-Waveform Signal Generator: sine, triangle, sawtooth, square 400-point LUTs + DMA cycling + ADC2 loopback monitor)
4. `t22_132`: `peripherals/usb/host/cdc/cdc_acm_host/main/usb_cdc_example_main.c` (USB Host CDC-ACM Driver: `usb_host_install`, `cdc_acm_host_install`, VID/PID fallback `0x4001→0x4002`, TX/RX callback, line coding `115200→9600 7O1`, DTR/RTS & disconnect event)
5. `t22_133`: `protocols/https_x509_bundle/main/https_x509_bundle_example_main.c` (HTTPS TLS with ESP X.509 Certificate Bundle: `esp_crt_bundle_attach`, connects across all 9 global CA endpoints in full bundle mode)
6. `t22_134`: `system/flash_suspend/main/app_main.c` (SPI Flash Auto-Suspend during Erase: GPTimer 1MHz ISR executing in `.flash.text` vs `.iram0.text` during `esp_flash_erase_region`, cycle-count → µs latency benchmark)
7. `t22_135`: `system/xip_from_psram/main/xip_from_psram_example_main.c` (XIP Execute-in-Place from PSRAM: `esp_timer` ISR executing in PSRAM vs IRAM during concurrent SPI Flash erase)

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and execute against deterministic host mocks as reference oracle, achieving **100% 4-way exact parity** (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Combined Waves 1–19 regression passes cleanly (**138/138 tests** covering **136 official ESP-IDF v5.5.2 examples** across **19/19 C categories** + real LVGL v9.2.2 + AutoOS QEMU).
4. Report written to `docs/reports/plan-1568.md`, plan archived to `docs/plans/archive/1568-aace-aa2c-espidf-examples-wave19.md`, merged `--ff-only` to `master`, worktree cleaned up.
