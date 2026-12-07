---
plan_id: PLAN-1281
status: archived                # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-wave10b-embedded-protocols-hal-specs
author: []
created_at: 2026-12-07
updated_at: 2026-12-07
design:
  - docs/design/75-ace-stdlib-phase3-wave8-to-wave11.md
specs:
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/crc
  - stdlib/asm/cobs
  - stdlib/asm/slip
  - stdlib/asm/mqtt
  - stdlib/asm/modbus
  - stdlib/asm/hal_specs
touched_goals:
  - ace-m2-stdlib-wave10
affects:
  - stdlib/ace/asm/crc.at
  - stdlib/ace/asm/cobs.at
  - stdlib/ace/asm/slip.at
  - stdlib/ace/asm/mqtt.at
  - stdlib/ace/asm/modbus.at
  - stdlib/ace/asm/hal_specs.at
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - experimental/ace/crates/source-query/src/modules/packages.rs
  - experimental/ace/crates/av/tests/cases/wave10b_embedded_1281.rs
  - experimental/ace/crates/av/tests/cases/stdlib_a2c_a2ts_1256.rs
  - experimental/ace/crates/av/tests/conformance.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 7
total_steps: 7
---

# [PLAN-1281] Wave 10-B：`std.crc` + `std.cobs` + `std.slip` + `std.mqtt` + `std.modbus` + `std.hal_specs`

## 0. 变更摘要

围绕 [Design 75 §1 Wave 10-B](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-演进总览与优先级wave-8--wave-13)，新增 6 个纯 Auto 零 OS 嵌入式协议与硬件抽象模块（`stdlib_assembled_files` `71 → 77`，全库 `116 → 122`）：
1. `std.crc`：CRC-8/SMBUS、CRC-8/MAXIM、CRC-16/CCITT-FALSE、CRC-16/MODBUS、CRC-32C、CRC-32/IEEE。
2. `std.cobs`：Consistent Overhead Byte Stuffing 编码/解码与帧封装。
3. `std.slip`：RFC 1055 Serial Line IP 编码/解码。
4. `std.mqtt`：MQTT 3.1.1 变长编码、CONNECT/CONNACK/PUBLISH/SUBSCRIBE/PINGREQ/DISCONNECT 帧构建与解析。
5. `std.modbus`：Modbus RTU（含 `std.crc.crc16_modbus` 校验）与 Modbus TCP MBAP 封包/解析。
6. `std.hal_specs`：六大硬件外设契约与纯 Auto 虚拟回环适配器（`Gpio`、`Uart`、`Spi`、`I2c`、`Pwm`、`Timer`）。

## 1. 目标

1. 全部 6 个模块零 OS 依赖，在 **AV / AC 裸机 PE（`<= 524,288` B，零 OS DLL）/ A2R / A2PY / A2C / A2TS** 六端同 oracle 实跑通过。
2. 同步更新 `stdlib.rs`、`packages.rs`、`ace-six-backend-matrix.md §1`、`stdlib_a2c_a2ts_1256.rs` 与 `gen_ace_stdlib_api_docs.py --check`。

## 2. 验收标准

- `AC-1`: `wave10b_embedded_1281` 六端实跑全绿，AC PE `<= 524,288` B、零 OS DLL。
- `AC-2`: `stdlib_matrix_audit_1235`（`modules=122`）、`stdlib_1256_all_`（`77/77`）、`gen_ace_stdlib_api_docs.py --check`、`ace-core stdlib::tests` 与 `cargo t ace-stdlib` 全绿。

## 3. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1281/auto-lang`（分支 `plan-1281-dev`）及 `D:/autostack/plan-artifacts/plan-1281/`。
- [x] `T-02`: (`work`) 实现 `stdlib/ace/asm/{crc,cobs,slip,mqtt,modbus,hal_specs}.at`。
- [x] `T-03`: (`work`) 接入 `stdlib.rs`、`packages.rs`、`ace-six-backend-matrix.md §1` 与 `stdlib_a2c_a2ts_1256.rs`，重生成 API 文档并校验 `--check`。
- [x] `T-04`: (`work`) 编写 `wave10b_embedded_1281.rs` 覆盖六端实跑与裸机 PE 门禁。
- [x] `T-05`: (`work`) 跑通 `ace-core stdlib::tests`、`wave10b_embedded_1281`、`stdlib_matrix_audit_1235`、`stdlib_1256_all_` 与 `cargo t ace-stdlib`。
- [x] `T-06`: (`review`) 独立复审。
- [x] `T-07`: (`merge`) `--ff-only` 合入 `master`、归档 `PLAN-1281`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1281`。

## 4. 复审与验证记录

- `stage: new` | `plan_id: PLAN-1281` | `plan_revision: 1` | `outcome: pass`
- `stage: verify`（全量在冻结代码 `d20dbfa63d` 运行）：
  - `python scripts/gen_ace_stdlib_api_docs.py --check` → `OK`（`129,393` bytes）
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-core stdlib::tests -- --nocapture` → `4 passed; 0 failed`
  - `wave10b_embedded_1281`（AV / AC PE / A2R / A2PY / A2C / A2TS 六端全绿，零额外 OS DLL）：
    - `wave10b_crc_cobs_slip`: `AC PE_BYTES=109568`
    - `wave10b_mqtt_modbus`: `AC PE_BYTES=220160`
    - `wave10b_hal_specs`: `AC PE_BYTES=116224`
  - `stdlib_matrix_audit_1235` → `3 passed; 0 failed`（`V-03 completeness PASS modules=122`）
  - `stdlib_1256_all_` → `1 passed; 0 failed`（`77/77` 纯 Auto 模块全覆盖）
  - `cargo t ace-stdlib` → `PASS: ace-stdlib`
- `stage: review` | `outcome: approved` | 6/6 模块、六端门禁、`<= 512 KiB` 裸机 PE 门禁与 API 文档 100% 达标，无 workaround/遗留债务。
