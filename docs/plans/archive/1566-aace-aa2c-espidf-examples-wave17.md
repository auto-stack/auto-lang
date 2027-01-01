# PLAN-1566: Official ESP-IDF v5.5.2 Examples Wave 17 (Tier 20 — Custom Bootloader Override [New Category #19: `custom_bootloader/` — 100% of ALL 19 ESP-IDF C Categories!], Static IPv4 + DNS Resolve, POSIX Real-Time Message Queue, Multi-FD VFS Select, Sigma-Delta LED Dimmer, Wi-Fi Fast Scan & JTAG Semihost VFS)

## Goal
Expand the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **115 → 122** verified official examples and **18 → 19 top-level categories** (opening `custom_bootloader/`, completing **19/19 = 100% of ALL C top-level categories** in ESP-IDF v5.5.2), adding 7 completely new real-world examples in `crates/a2x-c/tests/aa2c_espidf_examples_wave17.rs`:

1. `t20_115`: `custom_bootloader/bootloader_override/bootloader_components/main/bootloader_start.c` (**New Category #19: `custom_bootloader/` — 100% of all 19 C categories!** Custom 2nd-stage bootloader `call_start_cpu0`: HW init, deep-sleep fast wake, partition table selection, ROM welcome message & app image load)
2. `t20_116`: `protocols/static_ip/main/static_ip_example_main.c` (Static IPv4 + netmask + gateway + main/backup DNS + DHCP client stop + Wi-Fi STA retry + `getaddrinfo` DNS resolve)
3. `t20_117`: `system/rt_mqueue/main/posix_mqueue_example_main.c` (POSIX Real-Time Message Queue: `mq_open`/`mq_send`/`mq_receive` across sender & receiver pthreads)
4. `t20_118`: `system/select/main/select_example.c` (Multi-FD VFS `select()` multiplexing: UART1 loopback VFS + UDP localhost socket simultaneous read/write + timeout handling)
5. `t20_119`: `peripherals/sigma_delta/sdm_led/main/sdm_led_example_main.c` (Sigma-Delta Modulation LED breathing dimmer: 1MHz SDM channel + `-110..+90` triangle-wave pulse density ramp & turnaround)
6. `t20_120`: `wifi/fast_scan/main/fast_scan.c` (Wi-Fi Fast Scan: NVS retry, `WIFI_FAST_SCAN` + `WIFI_CONNECT_AP_BY_SIGNAL`, RSSI `-75` + WPA2 threshold, STA reconnect + GOT_IP)
7. `t20_121`: `storage/semihost_vfs/main/semihost_vfs_example_main.c` (JTAG Semihost Host VFS: `esp_vfs_semihost_register`, `freopen` stdout redirection + 100-line buffered write + `ftell`, restore console stdout, POSIX `open`/`read`/`close` host file & unregister)

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and execute against deterministic host mocks as reference oracle, achieving **100% 4-way exact parity** (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Combined Waves 1–17 regression passes cleanly (**124/124 tests** covering **122 official ESP-IDF v5.5.2 examples** across **19/19 C categories** + real LVGL v9.2.2 + AutoOS QEMU).
4. Report written to `docs/reports/plan-1566.md`, plan archived to `docs/plans/archive/1566-aace-aa2c-espidf-examples-wave17.md`, merged `--ff-only` to `master`, worktree cleaned up.
