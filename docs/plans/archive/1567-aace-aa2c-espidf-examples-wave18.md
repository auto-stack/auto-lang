# PLAN-1567: Official ESP-IDF v5.5.2 Examples Wave 18 (Tier 21 — RMT Stepper Motor, eMMC 8-bit 52MHz Flash, I2S PDM Audio TX, ESP32-P4 ParlIO HUB75 RGB LED Matrix + LVGL, NMI Non-Maskable Interrupt, TinyUSB MSC Flash Drive & ESP Local Control Property Server)

## Goal
Expand the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **122 → 129** verified official examples across all **19/19 C top-level categories** (and cross **105 consecutive zero-defect official examples** on unchanged pure-Auto `aa2c/7`!), adding 7 completely new real-world examples in `crates/a2x-c/tests/aa2c_espidf_examples_wave18.rs`:

1. `t21_122`: `peripherals/rmt/stepper_motor/main/stepper_motor_example_main.c` (RMT Stepper Motor Driver: EN+DIR GPIO, 1MHz RMT TX, 500-step accel 500→1500Hz + 5000-step uniform + 500-step decel 1500→500Hz)
2. `t21_123`: `storage/emmc/main/emmc_example_main.c` (eMMC 8-bit 52MHz High-Speed Flash Storage: `esp_vfs_fat_sdmmc_mount`, card CID info, POSIX write/stat/unlink/rename/read & unmount)
3. `t21_124`: `peripherals/i2s/i2s_basic/i2s_pdm/main/{i2s_pdm_example_main.c,i2s_pdm_tx.c}` (I2S PDM Audio TX: 16kHz sine-wave synthesis of 28-note "Twinkle Twinkle Little Star" across bass/alto/treble octaves)
4. `t21_125`: `peripherals/parlio/parlio_tx/simple_rgb_led_matrix/main/rgb_led_matrix_example_main.c` (ESP32-P4 Parallel IO TX + Dedicated Fast GPIO + LVGL v9.2 RGB565→HUB75 64×32 LED Matrix flush + GPTimer 5ms tick)
5. `t21_126`: `system/nmi_isr/main/nmi_isr_main.c` (Non-Maskable Interrupt ISR: CPU `0xFFFFFFFF` interrupt mask disable, high-level GPIO NMI trigger & verify, mask restore)
6. `t21_127`: `peripherals/usb/device/tusb_msc/main/tusb_msc_main.c` (TinyUSB Mass Storage Class USB Flash Drive: SPI Flash wear-levelling, mount callback, interactive console `status`/`size`/`write`/`read`/`expose`/`exit`)
7. `t21_128`: `protocols/esp_local_ctrl/main/esp_local_ctrl_service.c` (ESP Local Control HTTP+mDNS+Protocomm SEC1 Property Server: `timestamp (us)` [RO], `property1` [RW i32], `property2` [RO toggling bool], `property3` [RW string] + RO rejection check)

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and execute against deterministic host mocks as reference oracle, achieving **100% 4-way exact parity** (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Combined Waves 1–18 regression passes cleanly (**131/131 tests** covering **129 official ESP-IDF v5.5.2 examples** across **19/19 C categories** + real LVGL v9.2.2 + AutoOS QEMU).
4. Report written to `docs/reports/plan-1567.md`, plan archived to `docs/plans/archive/1567-aace-aa2c-espidf-examples-wave18.md`, merged `--ff-only` to `master`, worktree cleaned up.
