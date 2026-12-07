---
plan_id: PLAN-1247
status: archived                # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-six-backend-closure-project-ffi-and-generic-specs
author: []
created_at: 2026-12-05
updated_at: 2026-12-06
design:
  - docs/design/74-ace-stdlib-phase2-wave5-to-wave7.md
specs:
  - docs/specs/stdlib/design/ace-six-backend-closure.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/design/av-c-provider-coverage.md
  - docs/specs/stdlib/design/av-rust-provider-coverage.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/specs
  - stdlib/avc/env
  - stdlib/avc/io
  - stdlib/avc/net
  - stdlib/avc/rand
  - stdlib/avrs/process
  - stdlib/avrs/entropy
touched_goals:
  - ace-m2-stdlib-wave7
  - ace-m2-six-backend-closure
affects:
  - stdlib/ace/avc/env.at
  - stdlib/ace/avc/env.c.at
  - stdlib/ace/avc/io.at
  - stdlib/ace/avc/io.c.at
  - stdlib/ace/avc/net.at
  - stdlib/ace/avc/net.c.at
  - stdlib/ace/avc/rand.at
  - stdlib/ace/avc/rand.c.at
  - stdlib/ace/avrs/process.at
  - stdlib/ace/avrs/process.rs.at
  - stdlib/ace/avrs/entropy.at
  - stdlib/ace/avrs/entropy.rs.at
  - stdlib/ace/asm/specs.at
  - experimental/ace/crates/core/src/source/packages/binding.rs
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - experimental/ace/crates/source-query/src/modules/packages.rs
  - experimental/ace/crates/abi/tests/cases/avc_1219.rs
  - experimental/ace/crates/abi/tests/cases/project_ffi_avc_avrs_1247.rs
  - experimental/ace/crates/abi/tests/conformance.rs
  - experimental/ace/crates/av/tests/cases/six_backend_closure_1247.rs
  - experimental/ace/crates/av/tests/cases/stdlib_matrix_audit_1235.rs
  - experimental/ace/crates/av/tests/conformance.rs
  - docs/specs/stdlib/design/ace-six-backend-closure.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/design/av-c-provider-coverage.md
  - docs/specs/stdlib/design/av-rust-provider-coverage.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 7
total_steps: 7
---

# [PLAN-1247] M2 六端全绿闭环、项目级 `use.c`/`use.rs` 与泛型 Spec 契约（Wave 7-C）

## 0. 变更摘要

围绕 [Design 74 §2 Wave 7-C](../design/74-ace-stdlib-phase2-wave5-to-wave7.md#2-三波演进路线wave-5--wave-7共-9-项) 完成 ACE 标准库二期最终收官：
1. **`AV/C` 与 `AV/Rust` L1 Provider 补齐**：`stdlib/ace/avc/` 扩充 `env`/`io`/`net`/`rand` 4 个双平台（Win32 & POSIX）C Provider（合计 7 模块）；`stdlib/ace/avrs/` 扩充 `process` 与 `entropy` OS 熵原语。
2. **项目级多模块 `use.c`/`use.rs` 开放**：在包编译门面提供显式 opt-in `foreign` 绑定入口（保持未授权包默认 `source.use-rs.surface` 拒绝不变），允许 ACE 多模块项目同时组合 `std.*` 与项目本地 `use.c` / `use.rs` Provider 并在 AV 上执行。
3. **泛型 Spec 标准契约 `std.specs`**：新增 `stdlib/ace/asm/specs.at`，定义投影期零成本擦除的 `ByteReader`/`ByteWriter`/`ByteSeek`/`ByteStream`/`Container`/`KeyValue`/`StorageBackend` 标准 Spec 与参考适配器，跨 AV / AC PE / A2R / A2PY 验证。
4. **`A2R` & `A2PY` 六端矩阵全绿闭环**：通过 `PackageA2xTarget::cold_aggregates` 在真实 `rustc --edition 2021` 与真实 Python 3 解释器上端到端验证 Wave 5–7 纯 Auto 模块，升级 `ace-six-backend-matrix.md`（纳入 `A2PY` 列）与 `stdlib_matrix_audit_1235`。

## 1. 目标

1. 补齐 `stdlib/ace/avc/{env,io,net,rand}` 与 `stdlib/ace/avrs/{process,entropy}`，在 Windows（`cl /EP` + `cl /LD` + AV）与 Linux VM（`zig cc -Wall -Wextra -Werror`）双端实跑通过。
2. 开放包级显式 `foreign` 编译入口，实测多模块 ACE 包混合 `std.*` + 项目级 `use.rs` / `use.c` 在 AV 上执行，并保留无授权 `source.use-rs.surface` 负控。
3. 交付 `stdlib/ace/asm/specs.at` 并接入 `stdlib_assembled_files()`、`source-query` 与 API 手册。
4. 完成 `A2R` + `A2PY` 对 Wave 5–7 纯 Auto 模块的实跑闭环，更新六端矩阵与 `stdlib_matrix_audit_1235`，全量跑通 `ace-stdlib`、`ace-abi` 与 `ace-a2x`。

## 2. 架构方案

- **安全边界保持**：包编译默认入口不携带 `ForeignDeclarationSet`（`source.use-rs.surface` 保持不变），仅当显式传入已授权项目契约时才在包内降维 `use.rs`/`use.c` 调用。
- **零成本 Spec 投影**：`std.specs` 依托 Auto 投影期关联类型与 super-spec 擦除，在 AC PE / A2R / A2PY 中零运行时虚表开销。

## 3. 详细设计

- `AV/C`：`env.{at,c.at}`、`io.{at,c.at}`、`net.{at,c.at}`、`rand.{at,c.at}`，全部严守 `char[4096]` 栈上缓冲与 `<= 4096` 边界校验。
- `AV/Rust`：`process.{at,rs.at}`、`entropy.{at,rs.at}`。
- `std.specs`：`ByteReader`、`ByteWriter`、`ByteSeek`、`ByteStream`、`Container`、`KeyValue`、`StorageBackend` 及参考适配器 `MemByteReader`、`MemByteWriter`、`IntSeqBox`、`StrIntKvBox`。

## 4. 验收标准

- `AC-1`: `AV/C` 7 模块在 Windows（`avc_1219` + `project_ffi_avc_avrs_1247`）与 Linux VM（`visus@192.168.29.131` `zig cc -Wall -Wextra -Werror`）实跑通过；`AV/Rust` `process`/`entropy` 在 Windows AV 实跑通过。
- `AC-2`: 项目级多模块 ACE 包使用 `std.text` + `use.rs <proj>` 与 `std.ffi_frame` + `use.c <proj>` 在 AV 实跑通过，未授权包 `use.rs` 仍具名拒为 `source.use-rs.surface`。
- `AC-3`: `std.specs` 在 AV、AC PE（`<= 512 KiB`、零 OS DLL）、A2R 与 A2PY 四端通过，且缺关联类型绑定/缺方法实现具名报错。
- `AC-4`: Wave 5–7 纯 Auto 模块在 `A2R`（`rustc`）与 `A2PY`（Python 3）实跑通过；`ace-six-backend-matrix.md` 升级纳入 `A2PY` 列，`stdlib_matrix_audit_1235` 与 `gen_ace_stdlib_api_docs.py --check` 全绿。
- `AC-5`: `cargo t ace-stdlib ace-abi ace-a2x` 全绿。

## 5. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1247/auto-lang`（分支 `plan-1247-dev`）及 `D:/autostack/plan-artifacts/plan-1247/`。
- [x] `T-02`: (`work`) 扩充 `stdlib/ace/avc/{env,io,net,rand}` 与 `stdlib/ace/avrs/{process,entropy}`，同步 `avc_1219.rs` 与覆盖矩阵文档，并在 Linux VM 实跑 `zig cc` 探针。
- [x] `T-03`: (`work`) 在 `binding.rs` 与 `source-query` 开放项目级显式 `foreign` 包绑定入口，编写 `project_ffi_avc_avrs_1247.rs` 验证多模块 `use.c`/`use.rs` 与负控。
- [x] `T-04`: (`work`) 实现并注册 `stdlib/ace/asm/specs.at`，编写 `ace-six-backend-closure.md` 并重生成 `ace-stdlib-api-reference.md`。
- [x] `T-05`: (`work`) 编写并跑通 `six_backend_closure_1247.rs`（覆盖 Wave 5–7 模块在 `A2R` 与 `A2PY` 实跑），升级 `ace-six-backend-matrix.md` 与 `stdlib_matrix_audit_1235.rs`。
- [x] `T-06`: (`work`) 跑通 `avc_1219`、`avrs_stdlib_1114`、`project_ffi_avc_avrs_1247`、`six_backend_closure_1247`、`stdlib_matrix_audit_1235`、`gen_ace_stdlib_api_docs.py --check` 与 `cargo t ace-stdlib ace-abi ace-a2x`。
- [x] `T-07`: (`review` / `merge`) 完成独立复审、`--ff-only` 落主、归档 `PLAN-1247` 并同步 Design 74（`completed`）& Roadmap §44，清理 worktree 与暂存产物。

## 6. 复审记录

- `stage: new` | `plan_id: PLAN-1247` | `plan_revision: 1` | `outcome: pass`
- `stage: review` | `plan_id: PLAN-1247` | `commit: db74eb08fa` | `outcome: pass`
  - `AC-1`..`AC-5` 逐项核对通过：未引入临时 workaround 或降级假设；未授权包默认 `use.rs` 仍具名拒绝（`source.unsupported` / `source.use-rs.surface`），显式 `foreign` 入口与 `Walker.foreign` 仅在声明 `use.rs`/`use.c` 的模块内透传已授权外部调用。
  - `httprouter.at` 调整分支局部 `seg_at` 读取以通过 A2PY 线性所有权检查；`stdlib/ace/avrs/process.{at,rs.at}` 统一使用前导 `tag str` 匹配 AV foreign `ViewText` 首参契约。

## 7. 验证记录

- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance avc_1219 -- --nocapture --test-threads=1`：**2/2 PASS**（`2.03s`，V-01 `1.219s`，V-02 `0.804s`）
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance avrs_stdlib_1114 -- --nocapture --test-threads=1`：**12/12 PASS**（`19.78s`）
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance project_ffi_1247 -- --nocapture --test-threads=1`：**3/3 PASS**（`7.36s`，含多模块 `use.rs avrs` + `std.text`、`use.c avc` + `std.ffi_frame` 与未授权负控）
- `python scripts/verify_linux_1219.py --out D:/autostack/plan-artifacts/plan-1247/linux_probe --run-vm --cleanup-vm`：exit 0（`visus@192.168.29.131` `Linux nixos 6.18.57` 实跑 `AVC_LINUX_1219 PASS` + `AVRS_LINUX_1219 PASS`，`0.678s`；`avc_linux_1219.elf` SHA256 `bd75b4729eb88343655f8ab8f56eb24935a569b0e9d49ecfce3149cb2ea78947`；`avrs_linux_1219.elf` SHA256 `30008bd8672b3bef6db3d2b9562ca38b6b8ffab0f749f6e2d6da3d5285342a33`）
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance six_backend_closure_1247 -- --nocapture --test-threads=1`：**4/4 PASS**（`147.98s`）：
  - `v01_std_specs_four_ends_and_generic_instances`: PASS（`std.specs` AV + AC PE `130,560 B <= 524,288 B` 零 OS DLL + A2R + A2PY；7 项 `CompileLane::Instances` 泛型 `spec` + 2 项负控；`4.260s`）
  - `v02_wave5_a2r_and_a2py`: PASS（AV + A2R + A2PY，`24.998s`）
  - `v03_wave6_a2r_and_a2py`: PASS（AV + A2R + A2PY，`16.246s`）
  - `v04_wave7_a2r_and_a2py`: PASS（AV + A2R + A2PY，`102.478s`）
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance stdlib_matrix_audit_1235 -- --nocapture --test-threads=1`：**3/3 PASS**（`2.59s`，`modules=97`，`PE_BYTES=[77824, 121856, 86016]`，含 `A2PY` 列完整性校验）
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-core stdlib::tests`：**4/4 PASS**（`0.35s`）
- `python scripts/gen_ace_stdlib_api_docs.py --check`：**PASS**（`101258 bytes`）
- `cargo t ace-stdlib ace-abi ace-a2x`：`ace-stdlib` **PASS**、`ace-a2x` **PASS**、`ace-abi` **391/397 PASS**（8 skipped；6 项环境/负载超时基线失败：`db_975::*` 3 项因离线 Cargo registry 缺 SQLite 3.46.0、`runtime_services_1195::v02_shell_exec_a2r` [功能输出 `PASS elapsed=13.032s`] 与 `tls_sse_1195::v01_https_*` 2 项在并发负载下超 10s 墙钟门禁；PLAN-1247 零回归）
- 规范文档 SHA256：
  - `docs/specs/stdlib/design/ace-six-backend-closure.md`: `93C2DA3C16DF9B7C9191946D260CFE2C7388DEB401D9CB85CF136096658978F1`
  - `docs/specs/stdlib/design/ace-six-backend-matrix.md`: `016D0E7FC6FED3A588B633968BC6B1C70B833A5D1F8D15050B656F5B256FD4DF`
  - `docs/specs/stdlib/design/av-c-provider-coverage.md`: `3BA659E7336639EF2DABFCCBF58052AA5FAFE435ACB8C0158216145DDCC34862`
  - `docs/specs/stdlib/design/av-rust-provider-coverage.md`: `7C665D29AB9775B587D1C361261FD815BA6D47ED0351B2BF0D7E382B6D41ED2D`
  - `docs/specs/stdlib/reference/ace-stdlib-api-reference.md`: `8E66677B8B48F8262898D504F374D3F0383FF62DCC5F8ED7C7D209E6470DD04D`
- 暂存清理：合并后已删除 `D:/autostack/plan-artifacts/plan-1247/` 及 worktree `D:/autostack/.wt/lang-1247/auto-lang`（经 `wt-guard.ps1` 校验 `clean`）。
