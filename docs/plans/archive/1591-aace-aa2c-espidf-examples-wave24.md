---
plan_id: PLAN-1591
status: archived
feature_name: aace-aa2c-espidf-examples-wave24
author: []
created_at: 2027-01-02
updated_at: 2027-01-02

# /auto-plan:review 逐项核过 §5 的 SD-* 后定稿（无契约变化则保持为空）：
supersedes_spec_components: []
new_spec_components: []
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: []                   # 受影响的 specs 路径，如 [auto-lang/vm]
current_step: 1
total_steps: 1
---

# [PLAN-1591] aace-aa2c-espidf-examples-wave24

## 0. 变更摘要
Official ESP-IDF v5.5.2 examples dual-backend verification Wave 24 (Tier 27): 164 → 171 verified
official examples in `crates/a2x-c/tests/aa2c_espidf_examples_wave24.rs`.

## 1. 目标
Expand the progressive official **ESP-IDF v5.5.2** examples dual-backend verification ladder
(`Official ESP-IDF v5.5.2 C == AA2C-opt == AA2C-std == RA2C`) from **164 → 171** verified official
examples across all **19/19 (100%) C top-level categories**, adding 7 new real-world examples:

1. `t27_164`: `protocols/sockets/tcp_client/main/tcp_client_v4.c` (POSIX TCP Client: `socket`/`connect`/`send`/`recv` loop, `errno` error paths, `shutdown`/`close`)
2. `t27_165`: `ethernet/iperf/main/ethernet_iperf_main.c` (Ethernet iperf Console: multi-port `esp_netif_new` with `ETH_n`/`ethn` keys + `route_prio`, console REPL banner)
3. `t27_166`: `zigbee/light_sample/HA_on_off_light/main/esp_zb_light.c` (Zigbee HA On/Off Light: BDB commissioning signal handler, factory-new steering, ZCL attribute write -> `light_driver_set_power`, scheduler alarm retry)
4. `t27_167`: `security/tee/tee_basic/main/tee_main.c` (ESP-TEE AES-256-CBC: `esp_tee_service_call` encrypt/decrypt with `[0 ... N-1]` range-designated IV, expected-cipher & round-trip verification, hex log dump)
5. `t27_168`: `bluetooth/nimble/hci/main/main.c` (NimBLE HCI over UART: NVS init with `NO_FREE_PAGES`/`NEW_VERSION_FOUND` erase-retry, `BT_CONTROLLER_INIT_CONFIG_DEFAULT`, controller init + `ESP_BT_MODE_BLE` enable)
6. `t27_169`: `openthread/ot_trel/main/esp_ot_trel.c` (OpenThread TREL: 3 eventfds, mDNS `esp-ot-trel` hostname, Wi-Fi/Ethernet connect, `RADIO_MODE_TREL` radio config, default netif + network auto start)
7. `t27_170`: `system/deep_sleep_wake_stub/main/wake_stub_example_main.c` (Deep-sleep Wake Stub: RTC_ATTR `sleep_enter_time`, timer-wakeup elapsed ms, `CONFIG_WAKE_UP_TIME` re-arm, `esp_set_deep_sleep_wake_stub`)

## 2. 架构方案
Same as Waves 4–23: unmodified official `.c` compiled against deterministic host mocks as oracle;
Auto (`.at`) port compiled through pure-Auto **AA2C** (`aa2c/7` `emit-lib` & `emit-lib-opt`) and Rust
**RA2C** (`ForeignTargetProvider`, `Family::Collections`); outputs compared byte-exact.

## 3. 技术栈
Rust integration test (`ace-a2x-c`), `aa2c/7`, `riscv32-esp-elf-gcc` (ESP32-P4 RV32 audit), host `gcc`.

## 4. 需求分析与背景调查
Continuation of `PLAN-1590` (Wave 23). No compiler/runtime changes expected; any AA2C/RA2C defect
found is reported, not papered over.

## 5. 详细设计

### 规范增量
No contract change — test-only plan (new test file + report).

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|

## 6. 测试设计
- `aa2c_espidf_examples_wave24.rs`: 7 tests `t27_164`..`t27_170`, each 4-way exact parity + RV32 audit.
- Combined Waves 1–24 regression (25 test targets, 173 tests).

## 7. 验收标准
- AC-1 (work): 7/7 unmodified official `.c` files reach `Official C == AA2C-opt == AA2C-std == RA2C`.
- AC-2 (work): 7/7 ESP32-P4 RV32 `-Os -std=c11 -ffreestanding -fno-stack-protector -Wall -Werror` clean, 0 libc/FreeRTOS leaks in `aa2c_opt.o`.
- AC-3 (work): Combined Waves 1–24 regression 173/173.
- AC-4 (merge): report `docs/reports/plan-1591.md`, plan archived, `--ff-only` merge to `master`, push, worktree removed.

## 8. 执行步骤
1. Create `crates/a2x-c/tests/aa2c_espidf_examples_wave24.rs` in worktree; run Wave 24 suite until 7/7.
2. Run combined Waves 1–24 regression.
3. Write report, archive, merge, push, clean up.

## 9. 复审记录

## 10. 待澄清事项

### 执行证据
- [✅ 已完成] Wave 24 套件 `aa2c_espidf_examples_wave24` 7/7 通过（4 路精确等价 + RV32 零泄漏，`.text` 3,156 B vs 5,712 B）。
- [✅ 已完成] Waves 1–24 全量回归 25 目标 173/173 通过（`plan-artifacts/plan-1591/regress.log`）。
- [✅ 已完成] 报告 `docs/reports/plan-1591.md`，`--ff-only` 合并至 `master` 并推送 `origin/master`。
