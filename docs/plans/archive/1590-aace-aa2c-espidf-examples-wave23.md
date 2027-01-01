# PLAN-1590: Official ESP-IDF v5.5.2 Examples Wave 23 (Tier 26 — Bluedroid BLE Eddystone Sender, OpenThread Sleepy Deep-Sleep Device, DAC Continuous Async Audio, I2C Slave Network Sensor, MQTT Mutual TLS Auth, FATFS Full POSIX Operations & Wi-Fi WPA3-Enterprise EAP-TLS)

## Goal
Expand the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **157 → 164** verified official examples across all **19/19 (100%) C top-level categories**, adding 7 completely new real-world examples in `crates/a2x-c/tests/aa2c_espidf_examples_wave23.rs`:

1. `t26_157`: `bluetooth/bluedroid/ble/ble_eddystone_sender/main/esp_eddystone_demo.c` (Bluedroid BLE Eddystone Beacon Sender: BT controller + Bluedroid init, Eddystone-UID 31-byte raw adv packet framing, GAP raw-set & adv-start callbacks)
2. `t26_158`: `openthread/ot_sleepy_device/deep_sleep/main/esp_ot_sleepy_device.c` (OpenThread Sleepy End Device Deep Sleep: 2-boot lifecycle cold boot vs `ESP_SLEEP_WAKEUP_TIMER`, 20s timer + EXT1 GPIO7 wakeup, `CHILD` role transition -> 5s oneshot timer -> deep sleep)
3. `t26_159`: `peripherals/dac/dac_continuous/dac_audio/main/dac_audio_example_main.c` (DAC Continuous DMA Async Audio Playback: real `audio_example_file.h` PCM table, async convert-done ISR queue, chunked DMA loading, 4-descriptor clear & 2 playback cycles)
4. `t26_160`: `peripherals/i2c/i2c_slave_network_sensor/main/i2c_slave_main.c` (I2C Slave Network Sensor: HTTP GET GitHub JSON + cJSON parsing into shared buffers, I2C slave RX/TX ISR queue dispatching `STARS`, `FORKS`, `OPENISSUES`, `DESCRIPTIONS` & invalid command)
5. `t26_161`: `protocols/mqtt/ssl_mutual_auth/main/app_main.c` (MQTT Mutual TLS / mTLS: embedded `.rodata` client cert, client key & CA cert, `mqtts://test.mosquitto.org:8884`, full event lifecycle `CONNECTED`/`SUBSCRIBED`/`UNSUBSCRIBED`/`PUBLISHED`/`DATA`/`ERROR`/`DISCONNECTED`)
6. `t26_162`: `storage/fatfs/fs_operations/main/fatfs_fs_operations_example_main.c` (FATFS Full POSIX Filesystem Operations: RW WL mount, `clean_dir`, `open`/`write`/`stat`/`sleep`/`fsync`/`lseek`/`read`/`close`, `mkdir`, `rename`, `opendir`/`readdir`/`list_dir` & unmount)
7. `t26_163`: `wifi/wifi_enterprise/main/wifi_enterprise_main.c` (Wi-Fi WPA3-Enterprise EAP-TLS Client: embedded `.rodata` CA/client cert/key, EAP-TLS + PMF config, STA start/disconnect/got-IP events & IP/MASK/GW monitor task)

## Acceptance Criteria
1. All 7 unmodified official ESP-IDF v5.5.2 `.c` files compile and execute against deterministic host mocks as reference oracle, achieving **100% 4-way exact parity** (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples cross-compile cleanly for ESP32-P4 RV32 (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Combined Waves 1–23 regression passes cleanly (**166/166 tests** covering **164 official ESP-IDF v5.5.2 examples** across **19/19 C categories** + real LVGL v9.2.2 + AutoOS QEMU).
4. Report written to `docs/reports/plan-1590.md`, plan archived to `docs/plans/archive/1590-aace-aa2c-espidf-examples-wave23.md`, merged `--ff-only` to `master`, pushed to `origin/master`, worktree cleaned up.
