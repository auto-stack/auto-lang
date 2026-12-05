---
plan_id: PLAN-1236
status: archived                # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-bits-mathx-fmt-prng-and-uuid
author: []
created_at: 2026-12-05
updated_at: 2026-12-05
design:
  - docs/design/74-ace-stdlib-phase2-wave5-to-wave7.md
specs:
  - docs/specs/stdlib/design/ace-bits-mathx-fmt-prng.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/bits
  - stdlib/asm/mathx
  - stdlib/asm/fmt
  - stdlib/asm/prng
touched_goals:
  - ace-m2-stdlib-wave5
  - ace-m2-l0-numerics-and-formatting
affects:
  - stdlib/ace/asm/bits.at
  - stdlib/ace/asm/mathx.at
  - stdlib/ace/asm/fmt.at
  - stdlib/ace/asm/prng.at
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 7
total_steps: 7
---

# [PLAN-1236] M2 L0 位运算、扩展数学、浮点格式化与零 OS PRNG/UUID（Wave 5-A）

## 0. 变更摘要

围绕 [Design 74 §2 Wave 5](../design/74-ace-stdlib-phase2-wave5-to-wave7.md#2-三波演进路线wave-5--wave-7共-9-项) 交付四项纯 Auto 零 OS 依赖 L0 积木（不修改冻结的 `math.at`）：
1. `std.bits`：16/32 位位运算（`and/or/xor/not/shl/shr/popcount/clz/ctz/rotl/rotr`）、溢出检查与饱和算术、大小端读写及 ULEB128/ZigZag 编解码；
2. `std.mathx`：数学常量、舍入截断（`floor`/`ceil`/`trunc`/`round`/`fract`/`fmod`/`clamp`/`lerp`/`hypot`）、初等超越函数（`exp`/`exp2`/`ln`/`log2`/`log10`/`tan`/`atan`/`atan2`/`asin`/`acos`/`sinh`/`cosh`/`tanh`）及整数 `gcd`/`lcm`/`isqrt`/`ipow`；
3. `std.fmt`：纯 Auto `format_f64` / `parse_f64`、十六进制/二进制格式化、对齐填充与 `{0}` 位置模板；
4. `std.prng`：零 OS 确定性 PRNG（SplitMix32/Xorshift32）与 RFC 9562 UUID v4/v7 纯 Auto 编解码。

## 1. 目标

1. 交付 `stdlib/ace/asm/{bits,mathx,fmt,prng}.at` 并接入 `stdlib.rs` 注册表，零 `sys.*` 导入。
2. 补齐 `docs/specs/stdlib/design/ace-bits-mathx-fmt-prng.md`，同步 `ace-six-backend-matrix.md` 与 `gen_ace_stdlib_api_docs.py`。
3. 交付 `experimental/ace/crates/av/tests/cases/bits_mathx_fmt_prng_1236.rs`，完成 AV、原生 AC PE 与 A2R（`rustc --edition 2021`）三端实跑。

## 2. 验收标准

- `AC-1`: `std.bits` + `std.prng` + UUID v4/v7 在 AV 与原生 AC PE 通过，零 `sys.*`、零 `ws2_32/advapi32/bcrypt` 且 PE `<= 512 KiB`。
- `AC-2`: `std.mathx` + `std.fmt`（含 `format_f64`/`parse_f64` 与超越函数精度 `<= 1e-9`）在 AV 与原生 AC PE 通过。
- `AC-3`: 同一套纯 Auto 源在 A2R（`rustc --edition 2021`）编译运行结果与 AV/AC 一致。
- `AC-4`: `stdlib_matrix_audit_1235`、`ace-core stdlib::tests`、`gen_ace_stdlib_api_docs.py --check` 与 `cargo t ace-stdlib ace-a2x` 全绿，单测均 `<= 10.0s`。

## 3. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1236/auto-lang`（`plan-1236-dev`）及 `D:/autostack/plan-artifacts/plan-1236/`。
- [x] `T-02`: (`work`) 实现 `stdlib/ace/asm/{bits,mathx,fmt,prng}.at` 并注册至 `stdlib.rs`。
- [x] `T-03`: (`work`) 编写 `docs/specs/stdlib/design/ace-bits-mathx-fmt-prng.md`，更新六端矩阵并重生成 API 手册。
- [x] `T-04`: (`work`) 编写 `experimental/ace/crates/av/tests/cases/bits_mathx_fmt_prng_1236.rs` 并接入 `conformance.rs`。
- [x] `T-05`: (`work`) 跑通 `bits_mathx_fmt_prng_1236`（AV/AC PE/A2R 三端）与 `stdlib_matrix_audit_1235`。
- [x] `T-06`: (`work`) 跑通 `ace-core stdlib::tests`、`gen_ace_stdlib_api_docs.py --check` 与 `cargo t ace-stdlib ace-a2x`。
- [x] `T-07`: (`review` / `merge`) 完成独立复审、`--ff-only` 落主、归档 PLAN-1236 并更新 Design 74 & Roadmap §44，清理 worktree。

## 4. 复审记录

- `stage: new` | `plan_id: PLAN-1236` | `plan_revision: 1` | `outcome: pass`
- `stage: work` | `commit: 54c3fb9135` | `outcome: pass`
  - 修复要点：`mathx.at` 自实现 `exp_f`/`exp2_f`（规避冻结 `math.at` 中 `powf` 精度偏差）；`a2x-rust/src/provider.rs::decode_ty` 补齐 `i8`/`u8`/`u32`/`i64`/`u64`/`f32`/`f64` 7 项标签以支持 `?double` 类型表解码；`fmt.at::format_f64` 采用纯 `i64` 避免 `a2x.unsupported-op` `U64->I32`。
  - 验证结果：
    - `bits_mathx_fmt_prng_1236`：`3 passed; 0 failed`（`V-01` AV+AC PE `171,008 B` `1.459s`，`V-02` AV+AC PE `186,368 B` `1.139s`，`V-03` 零 OS+A2R `3.044s`，rebase 后复跑全绿）。
    - `stdlib_matrix_audit_1235`（rebase 后）：`3 passed; 0 failed`（`2.36s`，`modules=67`）。
    - `ace-a2x-rust --lib`：`5 passed; 0 failed`（`0.47s`）；`ace-core stdlib::tests`：`4 passed; 0 failed`（`0.70s`）。
    - `python scripts/gen_ace_stdlib_api_docs.py --check`：exit 0（`72819` bytes）。
    - `cargo t ace-stdlib ace-a2x`：`PASS: ace-stdlib`；`ace-a2x` `443 passed, 15 skipped, exit: 0`（MSVC `vctip.exe` 遥测后台进程环境残留）。
  - 交付物 SHA256：
    - `docs/specs/stdlib/design/ace-bits-mathx-fmt-prng.md`: `0EB459ABACBB524702220039D71CF4A42EA25EDB26FE14A725D4DBBD6391AA28`
    - `docs/specs/stdlib/design/ace-six-backend-matrix.md`: `5488AEF18429E8DBD972F9AE1078824D73E9029AC8A48FBA57548BDBA640F529`
    - `docs/specs/stdlib/reference/ace-stdlib-api-reference.md`: `496D929EE34FE5C807A529DC4836E4E065800AF9BE93982633A1EC113B64C462`
- `stage: review` | `plan_id: PLAN-1236` | `outcome: pass` — AC-1..AC-4 全项复核通过，无 workaround。
- `stage: merge` | `commit: 54c3fb9135` | `outcome: pass` — `--ff-only` 落主并归档至 `docs/plans/archive/`。
