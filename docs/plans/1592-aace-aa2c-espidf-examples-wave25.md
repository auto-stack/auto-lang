# PLAN-1592: Official ESP-IDF v5.5.2 Examples Wave 25 (Tier 28, Examples #171–#177)

- **Status**: executing
- **Created**: 2027-01-02
- **Branch**: `plan-1592-dev`
- **Worktree**: `/home/zpm/autostack/.wt/lang-1592/auto-lang`
- **Artifacts**: `/home/zpm/autostack/plan-artifacts/plan-1592`

## Goal

Expand the 4-way verified (`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) official ESP-IDF v5.5.2 examples ladder from **171** to **178** verified official examples across all **19/19 (100%) C top-level categories**, with ESP32-P4 RV32 freestanding `-Wall -Werror` zero-leak audit on every example and full Waves 1–25 combined regression (`26` test targets, `180/180` tests).

## Wave 25 Roster (Tier 28 — Examples #171–#177)

| # | Test | Category | Official ESP-IDF v5.5.2 Source | Core Pattern |
|---:|---|---|---|---|
| 171 | `t28_171` | `bluetooth` | `bluetooth/ble_get_started/nimble/NimBLE_Security/main/main.c` | NimBLE BLE Security (SM bonding + MITM + key dist, GAP/GATT init, host reset/sync & HR indication task) |
| 172 | `t28_172` | `openthread` | `openthread/ot_sleepy_device/light_sleep/main/esp_ot_sleepy_device.c` | OpenThread Sleepy End Device Light Sleep (PM tickless idle, 32k XTAL check, CLI PM lock lifecycle on `CHILD` role, sleep-debug timer) |
| 173 | `t28_173` | `peripherals` | `peripherals/timer_group/gptimer_capture_hc_sr04/main/gptimer_capture_hc_sr04.c` | GPTimer + ETM Hardware Capture HC-SR04 Ultrasonic Sensor (GPIO ETM -> ETM channel -> GPTimer capture, rising/falling ISR timestamp diff, `>35000` range filter & cm calc) |
| 174 | `t28_174` | `protocols` | `protocols/mqtt/ssl_psk/main/app_main.c` | MQTT over TLS with Pre-Shared Key / PSK Auth (`psk_hint_key_t`, `mqtts://192.168.0.2`, full subscribe/unsubscribe/publish/data/error/disconnect lifecycle) |
| 175 | `t28_175` | `security` | `security/security_features_app/main/security_features_app_main.c` | Security Features App (Secure Boot V2 + Flash Encryption release-mode check/enable + eFuse batch commit + restart, encrypted vs raw flash hexdump, encrypted custom NVS & HMAC JTAG re-enable) |
| 176 | `t28_176` | `storage` | `storage/nvs/nvsgen/main/nvsgen_example_main.c` | Pre-Generated NVS Partition Image (`nvs_open_from_partition` RO, typed read & strict asserts for `u8`/`i8`/`u16`/`u32`/`i32` + 222-byte string) |
| 177 | `t28_177` | `wifi` | `wifi/wifi_easy_connect/dpp-enrollee/main/dpp_enrollee_main.c` | Wi-Fi Easy Connect / DPP Enrollee (NIST P-256 64-hex key DER framing, QR code generation, `DPP_FAILED`/`STA_DISCONNECTED` retries, `DPP_CFG_RECVD` connect & `IP_EVENT_STA_GOT_IP`) |

## Acceptance Criteria

1. `crates/a2x-c/tests/aa2c_espidf_examples_wave25.rs` compiles and passes **7/7** tests (`t28_171`..`t28_177`) with 100% 4-way stdout parity (`Official C == AA2C-opt == AA2C-std == RA2C`).
2. All 7 examples pass ESP32-P4 RV32 freestanding audit (`riscv32-esp-elf-gcc -Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror -march=rv32imafc_zicsr_zifencei -mabi=ilp32` on `aa2c_opt.o`/`aa2c_std.o`, `-Wall` on `ra2c.o`) with **0** libc/FreeRTOS symbol leaks in `aa2c_opt.o`.
3. Full Waves 1–25 combined regression across all **26** test targets passes **180/180** (`0` failures).
4. Pure-Auto `aa2c/` stays 100% pure Auto and `CBackendKind::Ra2c` remains default.
5. `docs/reports/plan-1592.md` written, plan archived to `docs/plans/archive/1592-aace-aa2c-espidf-examples-wave25.md`, merged `--ff-only` into `master`, worktree/branch cleaned, and pushed to `origin/master`.
