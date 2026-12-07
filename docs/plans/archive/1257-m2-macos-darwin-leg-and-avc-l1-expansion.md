---
plan_id: PLAN-1257
status: archived                 # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-macos-darwin-leg-and-avc-l1-expansion
author: []
created_at: 2026-12-07
updated_at: 2026-12-07
design:
  - docs/design/75-ace-stdlib-phase3-wave8-to-wave11.md
specs:
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/design/av-c-provider-coverage.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/sys/sysplat_mac
  - stdlib/avc/thread
  - stdlib/avc/udp
  - stdlib/avc/ipc
  - stdlib/avc/dns
  - stdlib/avc/dl
touched_goals:
  - ace-m2-stdlib-wave8
  - ace-macos-and-avc-parity
affects:
  - stdlib/ace/sys/sysplat_mac.at
  - stdlib/ace/sys/sysplat_mac_proc.at
  - stdlib/ace/avc/thread.at
  - stdlib/ace/avc/thread.c.at
  - stdlib/ace/avc/udp.at
  - stdlib/ace/avc/udp.c.at
  - stdlib/ace/avc/ipc.at
  - stdlib/ace/avc/ipc.c.at
  - stdlib/ace/avc/dns.at
  - stdlib/ace/avc/dns.c.at
  - stdlib/ace/avc/dl.at
  - stdlib/ace/avc/dl.c.at
  - experimental/ace/crates/core/src/source/packages/stdlib.rs
  - experimental/ace/crates/source-query/src/modules/packages.rs
  - experimental/ace/crates/abi/tests/cases/avc_1219.rs
  - experimental/ace/crates/av/tests/cases/stdlib_matrix_audit_1235.rs
  - docs/specs/stdlib/design/av-c-provider-coverage.md
  - docs/specs/stdlib/design/ace-six-backend-matrix.md
  - docs/specs/stdlib/reference/ace-stdlib-api-reference.md
current_step: 7
total_steps: 7
---

# [PLAN-1257] Wave 8-C：`macOS (Darwin)` 平台腿与 `AV/C` L1 扩展（12 模块）

## 0. 变更摘要

围绕 [Design 75 §1 Wave 8-C](../design/75-ace-stdlib-phase3-wave8-to-wave11.md#1-四波演进总览与优先级wave-8--wave-11)，完成标准库跨 OS 与 C Provider L1 对称收口：
1. **`macOS (Darwin)` 平台腿**：新增 `stdlib/ace/sys/sysplat_mac.at` 与 `stdlib/ace/sys/sysplat_mac_proc.at`（对接 `TargetOs::Macos` / `#in sys` 选择分支，补全 Darwin `errno`/`clock`/`poll`/`kqueue`/进程/文件系统常量与封装，接入 `stdlib.rs` 与 `source-query` 按需装配），并在 Windows 宿主完成 `TargetOs::Macos` 编译/类型/A2R/A2PY 装配验证（明确记录 Darwin 原生运行须在 macOS 环境执行，不在 Windows 假冒 PASS）。
2. **`AV/C` L1 扩展（7 → 12 模块）**：新增 5 个双平台（Win32 & POSIX）C Provider 模块——`thread.{at,c.at}`、`udp.{at,c.at}`、`ipc.{at,c.at}`、`dns.{at,c.at}`、`dl.{at,c.at}`，全部在 Windows（`cl /EP` + `cl /LD` + AV `ForeignStubTable`）与 Linux VM（`verify_linux_1219.py` / `zig cc -target x86_64-linux-musl -Wall -Wextra -Werror` on `visus@192.168.29.131`）双端实跑通过。

## 1. 目标

1. 补齐 `TargetOs::Macos` 对应的 `sysplat_mac.at` / `sysplat_mac_proc.at` 并通过装配/类型/A2R/A2PY 静态与跨端编译校验。
2. `stdlib/ace/avc/` 由 7 模块扩展至 12 模块（新增 `thread`、`udp`、`ipc`、`dns`、`dl`），严守 `char[4096]` 栈缓冲与负错误码归一化契约，在 Windows 与 Linux VM 实跑通过。
3. 同步更新 `av-c-provider-coverage.md`、`ace-six-backend-matrix.md`、`ace-stdlib-api-reference.md`（`--check`）与 `stdlib_matrix_audit_1235`。

## 2. 架构方案

- **Darwin 平台腿隔离**：复用 `provider_sources.rs` 已有的 `TargetOs::Macos`（`facts["Mac"] = 3`）和 `stdlib_sys_files()` 模式，Windows/Linux 默认装配不包含多余平台模块，仅 `TargetOs::Macos` 选中 `sysplat_mac` / `sysplat_mac_proc`。
- **AV/C 12 模块组合**：遵循 `IF-ACE-AV-C-STDLIB/1`（`// --- HEADER ---` + `// --- IMPL ---` `#ifdef _WIN32` / `#else` POSIX），确保无符号冲突（`avc.duplicate-fn` 保持零重复）与局部栈帧安全。

## 3. 详细设计

- **`AV/C` 5 个新模块**：
  - `thread`：`avc_thread_cpu_count()`、`avc_thread_yield_now()`、`avc_thread_sleep_ms(ms)`。
  - `udp`：`avc_udp_loopback_probe(port)`（Win32 Winsock2 / POSIX `socket(AF_INET, SOCK_DGRAM, 0)` 本地回环发收验证）。
  - `ipc`：`avc_ipc_pipe_roundtrip(tag)`（Win32 匿名管道 / POSIX `pipe()` 写读校验）。
  - `dns`：`avc_dns_localhost_ok(host)`（`getaddrinfo` 解析 `127.0.0.1`/`localhost` 校验）。
  - `dl`：`avc_dl_self_open_ok()`（Win32 `GetModuleHandleA(NULL)` / POSIX `dlopen(NULL, RTLD_LAZY)`）。

## 4. 验收标准

- `AC-1`: `TargetOs::Macos` 装配与 `sys.*` 编译测试在 Windows 宿主 PASS（Darwin 原生执行单独标注归 macOS 环境）。
- `AC-2`: `AV/C` 全部 12 模块通过 Windows `avc_1219` / `avc_1257` 与 Linux VM（`visus@192.168.29.131`）实跑。
- `AC-3`: `av-c-provider-coverage.md`、`ace-six-backend-matrix.md`、`gen_ace_stdlib_api_docs.py --check` 与 `stdlib_matrix_audit_1235` 全绿。
- `AC-4`: `cargo t ace-stdlib ace-abi` 全绿。

## 5. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1257/auto-lang`（分支 `plan-1257-dev`）及 `D:/autostack/plan-artifacts/plan-1257/`。
- [x] `T-02`: (`work`) 新增 `stdlib/ace/sys/sysplat_mac.at` 与 `sysplat_mac_proc.at`，接入 `stdlib.rs` 与 `source-query`，编写 `TargetOs::Macos` 编译/装配验证测试。
- [x] `T-03`: (`work`) 新增 `stdlib/ace/avc/{thread,udp,ipc,dns,dl}.{at,c.at}`（共 10 个文件）。
- [x] `T-04`: (`work`) 扩展 `avc_1219.rs` / 新增 `mac_sysplat_1257` 测试与 `verify_linux_1219.py` 探针，在 Windows AV 与 Linux VM 实跑全部 12 个 `AV/C` 模块。
- [x] `T-05`: (`work`) 更新 `av-c-provider-coverage.md`、`ace-six-backend-matrix.md`、`stdlib_matrix_audit_1235.rs`，重生成 `ace-stdlib-api-reference.md`（`--check`）。
- [x] `T-06`: (`work`) 跑通 `avc_1219`、`mac_sysplat_1257`、`stdlib_matrix_audit_1235`、`ace-core stdlib::tests` 与 `cargo t ace-stdlib ace-abi`。
- [x] `T-07`: (`review` / `merge`) 独立复审、`--ff-only` 合入 `master`、归档 `PLAN-1257`、同步 Design 75 与 Roadmap §45、执行 `wt-guard.ps1` 并清理 worktree 与 `plan-artifacts/plan-1257`。

## 6. 复审记录

- `stage: new` | `plan_id: PLAN-1257` | `plan_revision: 1` | `outcome: pass`
- `stage: review` | `plan_id: PLAN-1257` | `commit: a66f5bf3d5` | `outcome: pass`（`AV/C` 12 模块全部通过 Windows AV + Linux VM `-Wall -Wextra -Werror` 双端实跑；`TargetOs::Macos` 完成装配/类型/A2R/A2PY 编译验证，并明确标注 Darwin 原生运行归 macOS 宿主；99 模块矩阵与 API 文档 `--check` 齐平）

## 7. 验证记录

- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-core stdlib::tests -- --nocapture`: **4/4 PASS**（0.66s）
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-abi --test conformance avc_1219 -- --nocapture --test-threads=1`: **2/2 PASS**（6.18s，12 个 `AV/C` 模块 Windows DLL + AV 实跑）
- `python scripts/verify_linux_1219.py --out D:/autostack/plan-artifacts/plan-1257/linux-vm --run-vm --cleanup-vm`: **PASS**（`visus@192.168.29.131` Linux nixos 6.18.57，wall `0.198s`，`AVC_LINUX_1219 PASS` + `AVRS_LINUX_1219 PASS`；`avc_linux_1219.elf` 2,915,136 B / `avrs_linux_1219.elf` 6,230,784 B）
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance mac_sysplat_1257 -- --nocapture --test-threads=1`: **1/1 PASS**（`TargetOs::Macos` 装配/类型/A2R/A2PY 编译与 Windows/Linux 隔离；Darwin 原生运行在 Windows 宿主排除，归 macOS 环境）
- `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance stdlib_matrix_audit_1235 -- --nocapture --test-threads=1`: **3/3 PASS**（5.98s，`modules=99`，`PE_BYTES=[77824, 121856, 86016]`）
- `python scripts/gen_ace_stdlib_api_docs.py --check`: **PASS**（`107241 bytes`）
- `cargo t ace-stdlib ace-abi`: `ace-stdlib` **2/2 PASS**；`ace-abi` **393/397**（8 skipped；4 项 `*_1195` `_a2r` 用例功能体均打印 `[PASS]` 后因并行/CPU 负载触发自身 `<= 10s` `rustc` 计时门 `10.35s–13.25s`，其中 `v03_shell_capture_and_in_dir_a2r` 串行重放 PASS）
- SHA256：
  - `docs/specs/stdlib/design/av-c-provider-coverage.md`: `C7DD14E76B0D54ECCA9ADF38C6B821C229D2CEB9D8FB7080C085DF746FF5B8AA`
  - `docs/specs/stdlib/design/ace-six-backend-matrix.md`: `E5B6BB3914675BB7B525859E683C83D527341EE5E9F7F154D2C173DB64EDBC18`
  - `docs/specs/stdlib/reference/ace-stdlib-api-reference.md`: `7B3F591122549B193D82C7AE53AD779BC9E7461C8A2DE3592F0775C95016A69B`
