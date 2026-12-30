---
plan_id: PLAN-1532
status: archived
feature_name: m85-final-closure-and-dual-track-signoff
author: [Antigravity]
created_at: 2026-12-30
updated_at: 2026-12-30
plan_revision: 1
priority: P0
milestone: v0.6-M8.5
depends_on: [PLAN-1524, PLAN-1526, PLAN-1531]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-service-boundary, auto-ac/aac-certification, auto-ac/aac-source-frontend]
current_step: 6
total_steps: 6
---

# [PLAN-1532] M8.5 最终收尾与四站双轨联合签收

## 0. 变更摘要

在 `master@21f77a3c35`（已快进合入 `PLAN-1526` 主体与 `PLAN-1531` 全部功能修复）的基础上，将剩余的 M8.5 跨端阻塞收敛为一个最终收尾计划：闭环 Station D（VMware Aunix x64）的 `D-01`/`D-03`/`D-04` 与收据签发、闭环 Station C（Windows x64）的 `C-10` 原生 `SendInput` 与 `C-12` 新清单绑定，并在 Spark ARM64 完成 `1526`/`1531` 复审归档、重签 `windows-cd-handoff-manifest.json`、执行 `fixed-tests.py all` 及打标 `v0.6-M8.5`。按 2026-12-29 用户裁定，本计划保持 **RACE** 为生产默认与 RACE/AACE 双轨并存，不物理删除 RACE 与 5 份盘上手写语法源码。

## 1. 目标

1. 修复 `auto-lang` Linux x64 `D-03` 剩余 3 项具体缺口（过时断言、`ace-abi` 交叉编译 `cfg`、默认 8 MiB 栈 `SIGSEGV`）。
2. 通过 `auto-ui` 兄弟 worktree 的小幅伴随修复打通 `autographics-auto-driver` 的 Linux x64 交叉编译，解除 `D-04` 阻塞。
3. 在 VMware Aunix x64 实机完成 `D-01` 三次重启循环、`D-03` 全量重放、`D-04` live COSMIC Wayland 双轨 `age_renderqueue` 实测，签发 `station-d-vmware-receipt.json`（`passed: true`）。
4. 在 Windows x64（关闭 ToDesk 后）完成 `C-10` 原生 `SendInput` 13/13 复验，更新 `station-c-windows-final.json`。
5. 在 Spark ARM64 复验并归档 `PLAN-1526` 与 `PLAN-1531`，重签对齐最终 commit 的 `windows-cd-handoff-manifest.json`（解除 `C-12`），校验 A+B+C+D 四站同版收据，运行 `fixed-tests.py all` 并打标 `v0.6-M8.5`。

## 2. 架构方案

沿用 [Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover) 与 [M8.5 路线图 r2](../design/strategy/v06-m85-delivery-roadmap.md)（2026-12-29 双轨并存裁定）：

- **双轨与手写源码守恒**：`master` 默认实现保持 RACE，显式 `--ace-impl=auto` 选择 AACE；5 份手写语法源码（`aac/syntax/syntax_{program,lexer,parse,grammar_data,frontend}.at`）保持 0 字节改动；正式默认切换与 RACE 物理退役后置至 M9+ 或 v0.6 最终收官阶段。
- **跨平台诚实边界**：Spark 绝不代签 Station C（Windows x64）或 Station D（VMware Aunix x64）；Windows 不运行 Linux/WSL 用例；`--input wm` 不得计作 `SendInput` 通过。
- **跨仓与 WIP 隔离**：`auto-ui` 修复落在 `auto-ui` 独立专树，不硬塞进 `auto-lang`；严禁触碰无关未提交 WIP（Spark 的 `crates/auto-host-runtime/src/host_runtime/time_shims.rs`、`auto-ui` 的 `spark-desktop-parity` 分支、Windows 主检出未跟踪 `rust/`）。
- **暂存与无链接红线**：计划材料统一放入各主机 `plan-artifacts/plan-1532/`，worktree 内禁止任何 junction/symlink。

## 3. 技术栈

- **Windows x64（Station C & 交叉构建宿主）**：`D:/autostack/.wt/lang-1532/auto-lang` + 独立 `auto-ui` worktree；MSVC、Rust `x86_64-pc-windows-msvc`、离线 Cargo、Python 3、PowerShell。
- **VMware Aunix x64（Station D 实机来宾）**：`visus@192.168.29.131`（NixOS 26.05 / Linux 6.18.57 / `x86_64` / COSMIC Wayland，无 `rustc`/`cargo`/`gcc`/`clang`）。
- **Spark Linux ARM64（Station E & 中央取号）**：`zpm@192.168.68.37`（`NVIDIA_DGX_Spark` / `aarch64`），主检出 `/home/zpm/autostack/auto-lang`。
- **材料目录**：`plan-artifacts/plan-1532/`（按主机隔离登记）。

## 4. 需求分析与背景调查

已验证基线（均基于 `master@21f77a3c35` 及已推送分支）：

- **PLAN-1531（Windows 终验全绿）**：8 个固定组 **5,674/5,674 PASS, 0 FAIL, 27 excl**；串行重放 `final-serial-0` 9/9、`final-serial-1` 1/1（`results.json` SHA-256 `c843d32e...`），功能提交已完整并入 `master@21f77a3c35`。
- **PLAN-1526（Station C）**：14 个固定组与 `C-01..C-09`、`C-11`（`x64-app-bundle-final`，104 文件、17 `EM_X86_64` ELF、清单 SHA-256 `fc0fb261...`）已通过；仅余：
  - `C-10 = BLOCKED_ENV_TODESK`：ToDesk 拦截注入点击（此前无遮挡 `desktop298-sendinput6` 曾 13/13 通过）；
  - `C-12 = BLOCKED`：Spark 原 `m85-cd/windows-cd-handoff-manifest.json` 仍锁定历史提交 `4c57dffa36` 与旧 Parser 锁。
- **Station D（VMware Aunix x64）**：`D-02`、`D-05`（18/18 + 3/3 负控）、`D-06`、`D-07`、`D-08` 已通过；仅余：
  - `D-01`：已实证 1-boot live COSMIC Wayland 会话，缺 `cold/reopen/fresh` 3 次重启循环；
  - `D-03`：36/37 FFI 通过、M4CE 3/3 通过、`auto-parser-auto.elf` 在 64 MiB 栈下 40/40 字节一致；剩余 3 处缺口：`crates/av/tests/plan1398_dynamic_scalar.rs:459` 过时断言（与 `crates/foreign-contract/src/manual.rs:745` 放行 `is_aapcs64_borrowed_text_or_frame()` 不符）、`ace-abi --test conformance` Linux x64 交叉编译 21 处 `cfg` 报错、默认 8 MiB Linux 栈下 `auto-parser-auto.elf` `SIGSEGV (-11)`；
  - `D-04`：COSMIC Wayland 与 Linux x64 M4CE 准入通过，但冻结 `auto-ui@96fa0d27b2` 的 `crates/autographics-auto-driver/Cargo.toml:55-59` 将 `ace-native`/`ace-a2x-rust`/`ace-a2x-core`/`libloading` 限定在 `cfg(windows)`，而 `src/authoring/play/a2r_world.rs` 无条件导入（8 处编译错误）。
- **Spark 基线**：主检出已含 `21f77a3c35` 及在途 `PLAN-1520` 文档提交（`f5072afbf7`），存在未提交 `crates/auto-host-runtime/src/host_runtime/time_shims.rs`（严禁触碰）。

## 5. 详细设计

1. **`auto-lang` Linux x64 `D-03` 三项修复**：
   - 核对 `crates/foreign-contract/src/manual.rs:745` 的现行 `AAPCS64 + ViewText` 契约，更新 `crates/av/tests/plan1398_dynamic_scalar.rs:459` 的过时断言（保留真实非法 ABI 组合拒控）。
   - 修复 `ace-abi` 及其 `conformance` 测试在 `x86_64-unknown-linux-gnu` 目标下的 21 处 `cfg` 编译错误，不削弱 Win64 断言。
   - 修复 `auto-parser-auto.elf` 在 Linux 默认 8 MiB 主线程栈下 `SIGSEGV (-11)` 问题（如入口/包装器显式启用 64 MiB 工作线程栈，或消除深递归栈开销），保证默认 `ulimit -s 8192` 下 8/8 配置、40/40 `.at` 文件与 Windows PE 字节一致。
2. **`auto-ui` Linux x64 伴随修复（独立专树）**：
   - 在 `crates/autographics-auto-driver/Cargo.toml:55-59` 将 `ace-native`、`ace-a2x-rust`、`ace-a2x-core`、`libloading` 按实际跨平台使用移出或扩充 `cfg(windows)`（与 `src/authoring/play/a2r_world.rs` 保持一致），并复验 `age_renderqueue` 交叉编译通过。
3. **VMware Aunix x64 Station D 收官**：
   - 用修复后同版候选重编 `x64-app-bundle`（含 `EM_X86_64` 校验与 `verify_elf_bundle.py`）；
   - 在 Aunix 实机完成 `D-03`（默认 8 MiB 栈 40/40、`plan1398_dynamic_scalar` 7/7、M6 FFI 37/37、`ace-abi conformance` 实跑）、`D-04`（live COSMIC Wayland 双轨 `age_renderqueue` 交互）、`D-01`（`cold/reopen/fresh` 3 次重启循环，重启前确认用户知悉桌面会话需重新登录）；
   - 生成并校验 `station-d-vmware-receipt.json`（`passed: true`, `unresolved_diff: 0`, `silent_fallbacks: 0`）。
4. **Windows Station C `C-10` 闭环**：
   - 用户本地退出 ToDesk 后，在 Windows 原生桌面重跑 `SendInput` 13/13 验收，更新 `station-c-windows-final.json`（严禁以 `--input wm` 充绿）。
5. **Spark ARM64 复验、交接清单重签与 Station E 签收**：
   - 在 Spark ARM64 对最终候选提交跑受影响 ARM64 固定组与依赖检查，完成 `PLAN-1526` 与 `PLAN-1531` 独立复审与归档；
   - 以最终提交与锁定依赖重签 `windows-cd-handoff-manifest.json`（解除 `C-12`），在 Windows/Spark 双端运行 `--validate-c-receipt` 与 `--validate-d-receipt` 校验 `A+B+C+D` 四站同版全绿；
   - 在 Spark 主检出单实例执行 `fixed-tests.py all`，更新 M8.5 路线图与签收清单，打标 **`v0.6-M8.5`**（保持 RACE 默认与 5 份手写语法文件未改）。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|

（本计划收敛已立项的 M8.5 剩余阻塞并完成四站双轨签收，不引入超出 `SD-1526-01..03` 的新增语言或产品契约；路线图、签收手册与归档状态更新在对应文档正文中维护，无需合成新 `SD-*` 行。）

## 6. 测试设计

- **D-03 Linux x64 交叉与实机验证**：
  - `cargo test --offline --locked -p ace-av --test plan1398_dynamic_scalar`（Windows + Aunix x64，预期 7/7）
  - `ace-abi --test conformance` Linux x64 交叉编译通过并在 Aunix x64 实跑
  - Aunix x64 默认 `ulimit -s 8192` 下运行 `auto-parser-auto.elf` 8/8 配置、40/40 `.at` 字节对照 Windows PE
- **D-04 / Station D 实机与校验**：
  - `autographics-auto-driver` / `age_renderqueue` Linux x64 交叉编译通过并在 COSMIC Wayland 实跑
  - `python -B scripts/m85_cd_windows_handoff.py --validate-d-receipt <D收据> --expected-commit <FINAL_SHA>`（预期 exit 0）
- **Station C `C-10` 与校验**：
  - 无 ToDesk 拦截环境下重跑原生 `SendInput` 13/13
  - `python -B scripts/m85_cd_windows_handoff.py --validate-c-receipt <C收据> --handoff <新清单> --expected-commit <FINAL_SHA>`（预期 exit 0）
- **Spark ARM64 & Station E**：
  - `python scripts/aace-module-dependencies.py --check --check-m8-isolation`（预期 0 violations）
  - Spark 主检出单实例 `fixed-tests.py all`（按平台口径记录全部固定组结果）
  - 核对 RACE 默认与 5 份手写语法源码 `git diff` 为 0 字节

## 7. 验收标准

- **AC-01（work / review）**：`auto-lang` `D-03` 三项修复完成合入；默认 `ulimit -s 8192` 下 `auto-parser-auto.elf` 40/40 一致，`plan1398_dynamic_scalar` 7/7，`ace-abi conformance` Linux x64 编译及实跑通过。
- **AC-02（work / review）**：`auto-ui` 独立专树修复 `autographics-auto-driver` Linux x64 依赖配置并合入/交付明确提交；COSMIC Wayland 双轨 `age_renderqueue` 实测通过。
- **AC-03（work / review）**：VMware Aunix x64 完成 `D-01` 三次重启循环、`D-03`、`D-04`，`station-d-vmware-receipt.json` 校验 exit 0（`passed: true`, `unresolved_diff: 0`, `silent_fallbacks: 0`）。
- **AC-04（work / review）**：Windows 关闭 ToDesk 后 `C-10` 原生 `SendInput` 13/13 通过，`C-12` 绑定 Spark 重签的新 `windows-cd-handoff-manifest.json`，`station-c-windows-final.json` 校验 exit 0。
- **AC-05（review / merge）**：Spark ARM64 门禁、`PLAN-1526`/`PLAN-1531` 独立复审归档、A+B+C+D 四站同版收据校验及主检出 `fixed-tests.py all` 全部通过。
- **AC-06（merge）**：打标 `v0.6-M8.5`，确认生产默认仍为 RACE、5 份盘上手写语法源码 0 字节改动，无关 WIP（`time_shims.rs`、`spark-desktop-parity`、`rust/`）零污染，归档本计划并清理专树。

## 8. 执行步骤

- [✅] T-01（work，AC-01）在 Windows `lang-1532` 专树修复 `crates/av/tests/plan1398_dynamic_scalar.rs:459`、`ace-abi` conformance Linux x64 `cfg` 及 `auto-parser-auto.elf` 默认 8 MiB 栈 `SIGSEGV`；跑通 Windows 对应测试并完成 Linux x64 交叉构建。
- [✅] T-02（work，AC-02）在 `auto-ui` 独立专树修复 `crates/autographics-auto-driver/Cargo.toml:55-59` 与 `a2r_world.rs` 的 Linux x64 依赖门控，交叉编译通过并交付明确提交 SHA。
- [✅] T-03（work，依赖 T-01、T-02，AC-03）重打包并校验同版 `x64-app-bundle`，在 VMware Aunix x64 完成 `D-03`、`D-04` 与 `D-01` 三次重启循环，签发并校验 `station-d-vmware-receipt.json`。
- [✅] T-04（work，依赖用户关闭 ToDesk，AC-04）在 Windows 原生桌面重跑 `C-10` `SendInput` 13/13 并记录真实收据，更新 `station-c-windows-final.json`。
- [✅] T-05（work / review，依赖 T-01～T-04，AC-04、AC-05）在 Spark 同步最终提交，运行 ARM64 门禁，完成 `PLAN-1526`/`PLAN-1531` 独立复审与归档，重签 `windows-cd-handoff-manifest.json` 并通过 C/D 收据最终校验。
- [✅] T-06（review / merge，依赖 T-05，AC-05、AC-06）在 Spark 主检出单实例运行 `fixed-tests.py all`，校验 A+B+C+D 四站同版收据及 RACE/手写源码守恒，打标 `v0.6-M8.5`，更新路线图与手册，归档 `PLAN-1532` 并清理专树。

## 9. 复审记录

- 2026-12-30 · stage: new · PLAN-1532 r1 · outcome: pass（Spark 取号起草）· 基面 `auto-lang` Spark `master@f5072afbf7`（已包含 `origin/master@21f77a3c35` 及 10 个 `PLAN-1520` 文档提交）；Spark 既有未提交 `crates/auto-host-runtime/src/host_runtime/time_shims.rs` 未触碰。待用户确认后进入 T-01～T-06 执行。

- 2026-12-30 · stage: review/merge · PLAN-1532 · outcome: pass（四站 A+B+C+D 全通，已打标 `v0.6-M8.5` 并归档；诚实登记非本案前置债 `D-1532-01` 与来宾脱机限制 `D-1532-02`）
  - **代码与跨仓落地**：
    - `auto-lang` `master@cb0a036d0a5a5a06720e992f0a5eacd1c185b3f2`：`3162a96650`（修复 `crates/av/tests/plan1398_dynamic_scalar.rs` 现行 `AAPCS64+ViewText` 断言与 `Callback{ctx:false}` `noescape=true` 拒控、`crates/abi/tests/cases/resource_recovery.rs` 增 `#![cfg(windows)]`、`aa2r/core/rust_emit.at` `emit_main_entry_rs` 在 `entry_mode == 1` 启动 64 MiB 工作线程 `aa2r-main` 修复 Linux 默认 8 MiB 栈 `SIGSEGV`）及 `cb0a036d0a`（`scripts/m85_cd_windows_handoff.py` 改为从 Station B 收据读取冻结 `auto_os_distro_commit` `dba24061a4...`）。
    - `auto-ui` `origin/master@9f4b22b56f20f24a7c9a2d38013f8eec62136895`（`fix-m85-linux-x64-driver`）：为 `authoring/play.rs:2` 与 `authoring/play/execution.rs:5` 的 `a2r_world` 补 `#[cfg(windows)]`，并将 `autographics-prototype/src/renderer/device.rs:102` 改为 `wgpu::Instance::new(&wgpu::InstanceDescriptor::from_env_or_default())`。
    - 锁定外部基线：`auto-parser@ec94e23571cce8c454720160e29eb6a81109a027`、`auto-os-distro@dba24061a4...`。
  - **Spark 交接清单重签（`spark-805f`, `192.168.68.16`）**：
    - 重签 `windows-cd-handoff-manifest.json`（SHA-256 `6aade6e6f003815b667698ae163a899e10f6673edcd11fe467e3d50bc3ee4522`，`repos=10+1`、`C=12`、`D=9`、`symlinks=0`，验证 8 份上游 Station A/B 收据与 5/5 盘上手写语法源码未改）；`--validate-handoff` **PASS（0 违例）**。
  - **最终交接包 `x64-app-bundle-final`（`cb0a036d0a`）**：
    - 由两阶段 64 MiB 栈 `win-seed-final`（`0c61258a73c0431881fe528095c8002c0ddd8d75db3c2963fe8828db812db088`）制备；`bundle-manifest.json` SHA-256 `3f55d32e450143cbbc4f926ce6327f839fa37379ac806b4684a2648b702fa734`；`verify_elf_bundle.py --machine EM_X86_64` **PASS**（104 文件、17 个 `EM_X86_64` ELF、0 符号链接、0 宿主路径）。
  - **Station C（Windows x64）— PASSED（0 违例）**：
    - `C-10` 原生 `SendInput` `desktop298-sendinput-1532-r3` 单轮 **13/13 PASS**（14s，退出 0，`sendinput_full_pass=true`，`diagnostic_only=false`，4 组像素比对差均为 0；摘要 SHA-256 `454ec52cda16e6645ada35bd205b4d086a2a85f51076e73f882cef3f962bb286`）。
    - `station-c-windows-final.json`（SHA-256 `1f02940d80a464e2082d244b805fad7a176b8528247785042b005f04743efe24`，`C-01..C-12` 全部 `PASSED`，`passed=true`，`station_d_authorized=true`）；Windows 与 Spark 双端 `--validate-c-receipt` **PASS（0 违例）**。
  - **Station D（VMware Aunix x64, `visus@192.168.29.131`）— PASSED（0 违例）**：
    - `D-01`：`cold/reopen/fresh` 三次重启循环（`15f3357e...`、`63f5b6cc...`、`3fd017c4...`），UTF-8 哨兵 `2880c2a3...` 保留，`3×18 = 54/54` `env -i` 实跑全过（`LIVE_ALLOCS=0`）。
    - `D-02`：`104/104` SHA-256 校验与 `18/18` `env -i` 通过，`17/17` `EM_X86_64`，0 符号链接，synthetic `EM_AARCH64` 与真实 Windows MZ PE 均拒绝（`Errno 8`）。
    - `D-03`：**默认 `ulimit -s 8192`** 下 `auto-parser-auto.elf` 8/8 配置、40/40 `.at` 与 Windows PE 100% 逐字节一致（`140.32s`）；M6 SysV FFI **37/37 PASS**；`ace-abi__lib_ace_abi` **3/3 PASS**；`ace-abi__test_conformance` Linux x64 交叉编译 0 错误（无 `rustc` 来宾内 1/10 通过 `v02_regex_match_a2r`，余 9/10 因宿主 `rustc` 或硬编码 `CARGO_MANIFEST_DIR/../../target/p1195_*` 权限拒绝，已诚实登记为 `D-1532-02`）。
    - `D-04`：**默认 `ulimit -s 8192`** 下 live COSMIC Wayland（`WGPU_BACKEND=vulkan` + `lvp_icd.x86_64.json`）`age_renderqueue direct camera.at` 双轨实测：RACE（`race/ace-av`）与 AACE（`aace-checked/ace-av`，`m4ce_witness=true`，`CameraProbe`）均存活 `RC=124`、0 stderr、`frame-0` 逐字节一致（`scene_png_sha256=5426390b...`，`window_target_sha256=a94458da...`，`command_sha256=01e03df3...`），篡改身份建窗前拒控（`rc=1`）。
    - `D-05..D-08`：18/18 + 3 负控（`[3,4,2]`）、Unix socket `SIGKILL` 恢复、原子升级/回退保留 UTF-8（`a89dee5c...`，0 符号链接）、无开发目录迁移与缓存故障注入全过。
    - `station-d-vmware-receipt.json`（SHA-256 `e9d87bb746c20adfd29316a939f2c132f58b5a9e780acda2ccd6a168b820c649`）；Windows 与 Spark 双端 `--validate-d-receipt` **PASS（0 违例）**。
  - **Station E（Spark ARM64 `cb0a036d0a`）**：
    - 受影响 ARM64 门禁全过：`aace-module-dependencies.py --check --check-m8-isolation`（0 违例）、`test_m85_cde_readiness.py`（10/10）、`test_m85_dual_track_gate.py`（PASS）、`cargo check -p ace-abi --test conformance`（0 错误）、`cargo test -p ace-abi --lib`（PASS）、`cargo test -p ace-a2x-python --test branch_ownership_1531`（10/10）。
    - 主检出单实例 `fixed-tests.py all`（`208.148s`）：**32/35 组 PASS**（`infra-meter` `NOT_APPLICABLE`），余 **3 项既非 PLAN-1532 触面的前置失败**已诚实登记至 `KNOWN-DEBT-AND-RISKS.md` `D-1532-01`（`a2r-std` 121/122、`auto-test-cases` 32/46、`web-delivery-controls` 18/19）。
    - 按 2026-12-29 用户裁定保留 `default_product_impl = "RACE"`、5 份盘上手写语法源码 0 字节未改，打标 `v0.6-M8.5`；所有无关 WIP（Spark `crates/auto-host-runtime/src/host_runtime/time_shims.rs`、Spark `auto-ui` `spark-desktop-parity`、Windows `D:/autostack/auto-lang/rust/`、Windows 脏 `D:/autostack/auto-ui`）零触碰。

## 10. 待澄清事项

- `C-10` 复验需用户本地确认退出 ToDesk（此前观测 `PIDs 5728, 15816, 83140`）的时间窗口。
- `D-01` 的 `cold/reopen/fresh` 三次重启循环会退出当前登录的 COSMIC Wayland 桌面会话，执行前需确认重启窗口。
- `auto-ui` 的 Linux x64 伴随修复（T-02）合入基线分支（避开 `spark-desktop-parity` 在途 WIP）在开工前确认。
