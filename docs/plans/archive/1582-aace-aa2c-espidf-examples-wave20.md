# PLAN-1582: Official ESP-IDF v5.5.2 Examples Wave 20 (Tier 23 — BLDC Motor FOC/SVPWM Open-Loop, Multi-Timer MCPWM Phase Sync, I2S TDM Multi-Channel Audio, RMT Simple Callback Encoder LED Strip, ULP-RISC-V ADC Deep-Sleep Wakeup, Ethernet-to-Wi-Fi SoftAP L2 Bridge & Wi-Fi WPS SoftAP Registrar)

## Goal
Expand the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **136 → 143** verified official examples across all **19/19 (100%) C top-level categories** (20th Wave Milestone!), adding 7 completely new real-world examples in `crates/a2x-c/tests/aa2c_espidf_examples_wave20.rs`:

1. `t23_136`: `peripherals/mcpwm/mcpwm_foc_svpwm_open_loop/main/app_main.c` (BLDC Motor FOC / SVPWM Open-Loop Control: 10MHz center-aligned up-down 10kHz MCPWM inverter, gate driver GPIO46, ISR semaphore sync, inverse-Park + SVPWM/inverse-Clarke 3-phase duty modulation)
2. `t23_137`: `peripherals/mcpwm/mcpwm_sync/main/mcpwm_sync_example_main.c` (Multi-Timer MCPWM Phase Synchronization: 3 timers/operators/comparators/generators, staggered start, force-level idle window, software sync propagation `soft -> timer0 -> timer1,2` & phase-aligned release)
3. `t23_138`: `peripherals/i2s/i2s_basic/i2s_tdm/main/i2s_tdm_example_main.c` (I2S TDM Multi-Channel Audio Duplex: 16kHz 32-bit 4-slot MSB TDM duplex loopback, DMA preload loop, dual TX/RX tasks)
4. `t23_139`: `peripherals/rmt/led_strip_simple_encoder/main/led_strip_example_main.c` (RMT Simple Callback-Based Encoder WS2812 LED Strip: 10MHz 24-LED rainbow chase with `rmt_new_simple_encoder` bit-by-bit symbol callback & reset symbol)
5. `t23_140`: `system/ulp/ulp_riscv/adc/main/ulp_riscv_adc_example_main.c` (ULP-RISC-V Low-Power ADC Threshold Wakeup: cold-boot ULP ADC + binary loader + 20ms wakeup period vs `ESP_SLEEP_WAKEUP_ULP` threshold report + deep-sleep entry)
6. `t23_141`: `network/eth2ap/main/ethernet_example_main.c` (Layer-2 Ethernet-to-Wi-Fi SoftAP Bridge: flow-control queue + task with retry backoff, promiscuous ETH input path `pkt_eth2wifi`, MAC cloning `ETH -> SoftAP`, STA join/leave `pkt_wifi2eth` hook)
7. `t23_142`: `wifi/wps_softap_registrar/main/wps.c` (Wi-Fi Protected Setup SoftAP Registrar: `esp_wifi_ap_wps_enable`/`start`/`disable`, PIN/PBC modes, `RG_PIN`, `RG_FAILED` restart, `RG_TIMEOUT` restart, `RG_SUCCESS`, STA join/leave)

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and execute against deterministic host mocks as reference oracle, achieving **100% 4-way exact parity** (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Combined Waves 1–20 regression passes cleanly (**145/145 tests** covering **143 official ESP-IDF v5.5.2 examples** across **19/19 C categories** + real LVGL v9.2.2 + AutoOS QEMU).
4. Report written to `docs/reports/plan-1582.md`, plan archived to `docs/plans/archive/1582-aace-aa2c-espidf-examples-wave20.md`, merged `--ff-only` to `master`, worktree cleaned up.
