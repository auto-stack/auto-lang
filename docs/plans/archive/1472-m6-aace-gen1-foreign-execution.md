---
plan_id: PLAN-1472
status: archived
feature_name: m6-aace-gen1-foreign-execution
author: [antigravity]
created_at: 2026-12-26
updated_at: 2026-12-26

supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []

affects: [auto-ac/aac-service-boundary]
current_step: 6
total_steps: 6
---

# [PLAN-1472] M6 B1 · Spark Gen1 外部调用原生执行与 1093 实链

## 0. 变更摘要

承接 M6 第二批交接项 **B1（`SVC-08`：Spark Gen1 外部调用原生执行）** 与 [PLAN-1469 报告](../reports/plan-1469.md) 已交付的只编译声明准入与受检 ABC 边界，在 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）上依次打通 `ace-native` → `ace-aac-bridge` → `gen1-worker` 的显式受检外部调用原生发射、静态归档校验链接与密封可执行文件运行链，并完成 1093 三正例（`9`、`0`、`5`）端到端对账与全部反例/保旧/恢复验证。Spark CT 域仍严格拒绝外部 provider（`bridge.foreign-domain`，CT 外部调用 = 0）；默认产品保持 RACE、显式 AACE 启用，不触碰 `crates/auto-host-runtime/src/host_runtime/time_shims.rs` 或外仓脏分支。

## 1. 目标

1. **Native 层（`ace-native`）**：
   - 在 `TargetDesc` 暴露无 TOCTOU 的静态归档字节校验接口 `check_runtime_archive_bytes`，校验 GNU `ar` 成员均为 ELF64 LE `ET_REL` `EM_AARCH64`。
   - 在 `crates/native/src/linux_lang.rs` 新增 `emit_aarch64_foreign_objects`，消费经 `verify_abc_native_foreign` 核验的 MIR 模块与 `AdmittedForeign`，输出 ELF64 AArch64 单元对象、支持对象（`_start`/`mn_exit`）、trap/exit shim 与 `ac_start` 包装器，并返回是否需要 `NativeRuntime::Text`。
   - 在 `crates/native/src/link_driver.rs` 新增 `link_aarch64_elf_with_foreign`（`ArmRuntime::Foreign`），在链接前核验可选 `libac_text_runtime.a` 与外部静态归档 `.a` 的 ELF64 AArch64 成员与未满足运行时导入，支持 `--allow-multiple-definition`（适配 `std` Rust 静态库与 freestanding 文本运行库同链），错误时保旧且不泄漏暂存目录。
2. **Bridge 服务层（`ace-aac-bridge`）**：
   - Spark Linux ARM64 仅在 `Mode::NativeObjects` 放行经宿主 `ForeignPermit` 绑定的外部 provider；`Mode::CompileTime` 及其他模式携带 `external_provider` 仍以 `bridge.foreign-domain` 拒绝（CT 外部调用严格为 0）。
   - `ForeignPermit::admit` 与 `ForeignPermit::verified_image` 在 Spark 上按 `aarch64-unknown-linux-gnu` 核验清单目标、静态归档绝对路径、大小上限、BLAKE3（`bridge.foreign-library-identity`）及 ELF64 AArch64 成员（`bridge.foreign-library-machine`）；`ForeignPermit::load`（CT 动态加载）在非 Windows 上仍以 `bridge.foreign-host-domain` 拒绝。
   - 经 `verify_abc_native_foreign` 核验后调用 `spark_foreign_objects` 产出带 BLAKE3 的 ARM64 ELF 对象包与精确 `NativeRuntime`（`Text` 或 `None`）。
3. **Gen1 Worker 与端到端实链（`tests/aac-gen1`）**：
   - `gen1-worker.rs` 在 Spark 上开放显式 `foreign`（仍以 `gen1.scope.foreign-python` 拒绝 Python），经 `load_provider_for_native` 加载制备外部 provider，校验 `.a` 静态归档与可选宿主包外审批清单 `ACE_GEN1_FOREIGN_APPROVAL`（`m6.foreign-approval/1`，拒绝自证、同名换库、旧批准/错摘要），将 `foreign-decls.json` + BLAKE3 送 Gen1 编译器、将 `foreign-config.json`（绑定静态归档 `.a` 规范路径与 BLAKE3）送 `ace-aac-bridge`，核验响应与 `library_digests` 后经 `link_aarch64_elf_with_foreign` 链接并通过 `/proc/self/fd` 密封执行返回结果与完整证据链。
   - 新增独立测试二进制 `tests/aac-gen1/examples/m6-gen1-foreign-exec.rs`，在 `debug` 与 `release` 两模式下实跑 1093 三正例（`text_byte_len("A中😀\0") -> 9`、`text_byte_len("") -> 0`、`c_strlen("hello") -> 5`），与普通直接 AC（`spark_parity.py`）和 AV 独立预期逐一比对，并覆盖错机器归档、同名换库（含同时改写局部描述符）、旧/自证批准、缺 `foreign.scalar`、裸头文件 `use.c <string.h>`、Python provider、CT 外部 provider 与保旧可重试反例。

## 2. 架构方案

```
受信任宿主（prepare-av-providers + m6-foreign-admission prepare 生成包外 m6.foreign-approval/1）
  │  显式请求: source.at + caps + foreign{kind, provider, artifact_root}
  │  显式环境: AAC1053_GEN1_DIR, ACE_AAC_TEXT_LIB, ACE_GEN1_FOREIGN_APPROVAL(可选)
  ▼
gen1-worker (Spark ARM64)
  ├─ 1. 拒绝 python -> gen1.scope.foreign-python
  ├─ 2. load_provider_for_native(spec) + 校验 .a 为 ELF64 AArch64
  ├─ 3. 若配置 ACE_GEN1_FOREIGN_APPROVAL: 校验包外路径/target/abi/descriptor_sha256/archive_sha256/authority_blake3
  ├─ 4. env_clear 调 Gen1 编译器 (AAC1047_FOREIGN_PATH + AAC1047_FOREIGN_AUTHORITY + AAC1147_CAPS) -> closure.abc
  ├─ 5. 写 foreign-config.json(library=canonical .a, library_hash=BLAKE3) -> ace-aac-bridge (Mode::NativeObjects)
  │       ├─ 拒绝 CT 外部 provider -> bridge.foreign-domain (CT 外部调用 = 0)
  │       ├─ ForeignPermit::admit(target=aarch64-unknown-linux-gnu)
  │       ├─ verify_abc_native_foreign(decoded, owner, authority)
  │       ├─ ForeignPermit::verified_image() -> 单次读取验 BLAKE3 + ELF64 AArch64 归档成员
  │       └─ emit_aarch64_foreign_objects() -> ARM64 ELF 对象包 + NativeRuntime::Text/None
  ├─ 6. link_aarch64_elf_with_foreign(objects, wrapper, text_archive, &[import_lib]) + 前后 library_digests 复核
  └─ 7. open_aarch64_elf -> /proc/self/fd/<fd> 密封执行 -> 返回 exit code + 完整 BLAKE3 证据
```

## 3. 技术栈

- Rust workspace（Spark Linux ARM64 `aarch64-unknown-linux-gnu`）、Cranelift AArch64 对象发射、LLD（`rust-lld` / `ld.lld`）零 CRT 静态链接、`blake3` / `sha2`、`serde_json`。
- 涉及 crate：`crates/native`、`crates/aac-bridge`、`tests/aac-gen1`。

## 4. 需求分析与背景调查

- **上游路线与依据**：
  - [M6 专项路线图 §3 B1](../design/strategy/v06-m6-delivery-roadmap.md)
  - [M6 服务清单 `SVC-08`](../guides/m6-service-inventory.md)
  - [PLAN-1469 报告](../reports/plan-1469.md) 与 [AAC 服务边界 Spec (`#plan-1469-spark-gen1-foreign-admission`)](../specs/auto-ac/aac-service-boundary.md#plan-1469-spark-gen1-foreign-admission)
- **现状核查**：
  - `crates/aac-bridge/src/execution.rs:42` 在 Spark 上一刀切拒绝所有 `request.external_provider.is_some()`（`bridge.foreign-domain`）；`crates/aac-bridge/src/foreign.rs:87,221-235` 硬编码 `TARGET`（Windows x64）并在 `#[cfg(not(windows))]` 上拒绝 `verified_image` 与 `load`。
  - `tests/aac-gen1/src/bin/gen1-worker.rs:694-734,889-925,984,1003-1025` 在非 Windows 上拒绝外部 provider（`gen1.foreign`），且 Spark 分支强制 `NativeRuntime::None` 并只调 `link_aarch64_elf`（不接 `text_lib` 与 `extra_libs`）。
  - `crates/native/src/emit.rs::emit_arm_language_unit` 与 `crates/native/src/link_driver.rs::link_arm` 已具备 AArch64 外部调用降低、ELF64 AArch64 归档校验与 `allow_multiple_definition` 链接能力，仅缺面向 Bridge/Worker 的公开包装入口。

## 5. 详细设计

1. **`crates/native/src/mn_target.rs`**：
   - 新增 `pub fn check_runtime_archive_bytes(self, path: &Path, bytes: &[u8]) -> Result<(), MnError>`，复用 `require(TargetStage::Runtime)` 与 `check_runtime_members`，支持调用方对单次读取的静态归档字节同时做 BLAKE3 与 ELF64 AArch64 成员检查。
2. **`crates/native/src/linux_lang.rs`**：
   - 新增 `pub fn emit_aarch64_foreign_objects(module: &MirModule, foreign: &ace_foreign_contract::manual::AdmittedForeign, nonce: u64, push: impl FnMut(emit::UnitObject) -> Result<(), MnError>) -> Result<(emit::UnitObject, bool), MnError>`：
     - 校验 `TargetDesc::LINUX_AARCH64.require_linux_door()`、非零 `nonce`、完整无状态闭环（`!module.is_unit && module.globals.is_empty() && module.init.is_empty() && module.host_imports.is_empty()`）、零参 `I32 | Bool | Char` 入口。
     - 拆分单函数单元，逐单元调用 `emit::emit_arm_language_unit(unit, Some(foreign), None, false, true)` 并检测是否需要文本运行库（`TEXT_RUNTIME_CAPABILITY` 或对象未定义符号包含 `ac_rt_*`）。
     - 依次追加 `linux_support`、trap shim (`mn_typed_trap`)、exit shim (`mn_lang_exit_report`)，返回 `ac_start` 包装器对象及 `needs_text_runtime: bool`。
3. **`crates/native/src/link_driver.rs`**：
   - 在 `ArmRuntime` 新增 `Foreign { archive: Option<&'a Path>, extra_libs: &'a [PathBuf] }` 分支（`allow_multiple_definition = true`，输出至 `workdir` 默认路径并生成 `.link.receipt`）。
   - 新增 `pub fn link_aarch64_elf_with_foreign(objects: &[ObjectInput], wrapper: &[u8], workdir: &Path, runtime_archive: Option<&Path>, extra_libs: &[PathBuf]) -> Result<ElfLink, MnError>`。
4. **`crates/aac-bridge/src/foreign.rs` 与 `crates/aac-bridge/src/execution.rs`**：
   - `foreign.rs`：`host_foreign_target()` 在 Spark 返回 `TargetDesc::LINUX_AARCH64.triple()`，在 Windows 保持 `TARGET`；`admit` 按 `host_foreign_target()` 核验 `manifest.target`；Spark 上实现 `verified_image()`，单次有界读取 `.a`、验 BLAKE3（不符报 `bridge.foreign-library-identity`）、调 `TargetDesc::LINUX_AARCH64.check_runtime_archive_bytes`（错机器/坏归档报 `bridge.foreign-library-machine`）；`load()` 在非 Windows 仍报 `bridge.foreign-host-domain`。
   - `execution.rs`：Spark 仅放行 `Mode::NativeObjects` 携带 `external_provider`，`Mode::CompileTime` 及其他模式继续以 `bridge.foreign-domain` 拒绝；`Mode::NativeObjects` + `Some(permit)` 经 `admit` → `verify_abc_native_foreign` → `verified_image` 后，在 Spark 调用 `spark_foreign_objects`（调用 `emit_aarch64_foreign_objects`，按 `needs_text_runtime` 返回 `NativeRuntime::Text` 或 `NativeRuntime::None`）。
5. **`tests/aac-gen1/src/bin/gen1-worker.rs`**：
   - 在 Spark 上放开非 Python 显式 `foreign`：`load_provider_for_native(spec)`、校验 `import_lib` 为有效 ELF64 AArch64 `.a`；若环境提供 `ACE_GEN1_FOREIGN_APPROVAL`，加载并校验包外 `m6.foreign-approval/1`（拒绝包内自证、错 target/ABI、缺 provider、描述符 SHA-256 失配、静态归档 SHA-256 失配、声明页 `authority_blake3` 失配）。
   - 写 `foreign-decls.json` 送 Gen1 编译器，写 `foreign-config.json`（绑定规范 `.a` 路径及 BLAKE3）送 `ace-aac-bridge`。
   - Spark 响应校验允许 `NativeRuntime::None` 或（当 `foreign_art.is_some()` 时）`NativeRuntime::Text`；按 `native_runtime_libraries(runtime)` 取得 `ACE_AAC_TEXT_LIB`，并将 `import_lib` 纳入 `library_digests` 链接前后双校验；使用 `link_aarch64_elf_with_foreign` 链接并经 `/proc/self/fd` 密封执行，证据增加 `foreign_provider` 与 `foreign_archive_blake3`。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-service-boundary.md` | **Before**: Spark Gen1 仅支持 PLAN-1469 只编译外部声明准入与受检 ABC，`ace-aac-bridge` 与 `gen1-worker` 一律拒绝外部 provider（`bridge.foreign-domain` / `gen1.foreign`）。<br>**After**: 新增 `#plan-1472-spark-gen1-foreign-execution`，确立 Spark Linux ARM64 上 `Mode::NativeObjects` 外部静态归档受检发射、零 TOCTOU BLAKE3+ELF64-AArch64 校验、`ACE_GEN1_FOREIGN_APPROVAL` 包外审批绑定与密封执行契约，同时保持 Spark `Mode::CompileTime` 零外部调用（`bridge.foreign-domain`）及 Python 显式拒绝（`gen1.scope.foreign-python`）。 | M6 B1 正式交付 Spark Gen1 外部调用原生执行服务面，供 M6 后续批次与 M7 自举依赖。 | AC-01, AC-02, AC-03, AC-04 |

## 6. 测试设计

- **V-01（`ace-aac-bridge` 单元与一致性测试）**：
  - `crates/aac-bridge/tests/conformance.rs`：更新 Spark 测试核对 `Mode::NativeObjects` 无安装 permit 携带 `external_provider` 返回 `bridge.foreign-authority`，`Mode::CompileTime` 携带 `external_provider` 仍返回 `bridge.foreign-domain`（CT 外部调用 = 0）。
  - `crates/aac-bridge/src/foreign.rs` / `tests/conformance.rs`：新增 Spark 原生外部对象服务测试（合成有效 ELF64 AArch64 `.a` 与受检外呼 MIR → 输出 ELF64 AArch64 对象；篡改 `.a` 报 `bridge.foreign-library-identity`；`EM_X86_64` `.a` 报 `bridge.foreign-library-machine`；错 target 报 `bridge.foreign-host-domain`；CT 域携带同有效 permit 仍报 `bridge.foreign-domain`；拒绝后有效请求恢复）。
- **V-02（`ace-native` 单元测试）**：
  - 验证 `TargetDesc::LINUX_AARCH64.check_runtime_archive_bytes`、`emit_aarch64_foreign_objects` 与 `link_aarch64_elf_with_foreign` 对合法 AArch64 `.a` 正常链接，对 `EM_X86_64` 错机器归档在链接前拒绝且保留先前 `out.elf`。
- **V-03（1093 Spark Gen1 端到端实链与跨入口对账）**：
  - `tests/aac-gen1/examples/m6-gen1-foreign-exec.rs`（每个 `--exact` 用例实测耗时 `<= 10.000s`，绝不隐式编译工具或跳过）：在 `debug`（以及验证 `release`）制备 Gen1 下经真实 `gen1-worker` 执行 1093 三正例（`f0_text::text_byte_len("A中😀\0") == 9`、`f0_text::text_byte_len("") == 0`、`parity1093_c::c_strlen("hello") == 5`），并与普通直接 AC（`spark_parity.py`）和 AV 独立预期一致，校验全部 BLAKE3 证据与零临时目录泄漏。
- **V-04（执行前反例、保旧与恢复）**：
  - 在 `m6-gen1-foreign-exec.rs` 逐项验证：错机器 `.a`（`EM_X86_64`）、同名换库（含同时改写局部描述符 `artifact_sha256`）、旧批准/错摘要、包内自证批准、缺 `foreign.scalar`、裸头文件 `use.c <string.h>`、Python provider（`gen1.scope.foreign-python`）、CT 域外部 provider（`bridge.foreign-domain`，0 外部调用），并在所有拒绝后验证先前良品完好且合法请求立即恢复返回 `9`/`0`/`5`。
- **V-05（回归与固定组并集）**：
  - 复跑 PLAN-1469 `m6-foreign-admission` 与既有 `spark_gen1` 测试全绿；合并前执行冻结受影响固定组并集 `ace-aac-bridge ace-aac-gen1`。

## 7. 验收标准

- **AC-01（work + review）**：`ace-native`、`ace-aac-bridge`、`gen1-worker` 在 Spark Linux ARM64 上完成显式受检外部调用原生发射、归档校验链接与密封执行；1093 三正例经真实 Gen1（`debug` 与 `release`）实跑返回 `9`、`0`、`5`，与普通直接 AC 和 AV 独立预期一致。
- **AC-02（work + review）**：错机器归档、同名换库（含改写局部描述符）、旧/自证批准、缺 `foreign.scalar`、裸头文件、`use.py` 及 Spark `Mode::CompileTime` 外部 provider 均在执行前具名拒绝（CT 外部调用 = 0），不覆盖先前良品，恢复后可重试通过，且零工作区泄漏。
- **AC-03（work + review）**：全部新增测试用例按 `--exact` 逐例实测耗时 `<= 10.000s`，测试期零隐式构建、零警告、`rustfmt --check` 通过，无未授权修改（保留 `time_shims.rs` 原状）。
- **AC-04（review + merge）**：独立子代理复审 `docs/reviews/plan-1472.md` 签 `pass`；冻结固定组并集 `ace-aac-bridge ace-aac-gen1` 与 PLAN-1469 复验全绿；合入 `master` 后落盘 SD-01、撰写 `docs/reports/plan-1472.md`、更新 M6 路线图与服务清单（`SVC-08`）并归档清理工作树与临时工件。

## 8. 执行步骤

- **T-01**：在 `master` 提交 PLAN-1472 与 `.next-id`，新建独立工作树 `.wt/lang-1472`（分支 `plan-1472-dev`）与工件目录 `plan-artifacts/plan-1472`。 [✅ 已完成]
- **T-02**：实施 `ace-native`（`mn_target.rs`、`linux_lang.rs`、`link_driver.rs`）与 `ace-aac-bridge`（`foreign.rs`、`execution.rs`、`tests/conformance.rs`），完成 V-01 与 V-02 单元测试。 [✅ 已完成]
- **T-03**：实施 `tests/aac-gen1/src/bin/gen1-worker.rs` Spark 外部原生执行与包外审批核验，编写 `tests/aac-gen1/examples/m6-gen1-foreign-exec.rs` 完成 V-03、V-04 及双模式 1093 端到端对账。 [✅ 已完成]
- **T-04**：全量核验（逐例 `--exact <= 10.000s`、PLAN-1469 复验、`spark_parity.py` 对账、`rustfmt --check`、0 警告），提交实施变更至 `plan-1472-dev`。 [✅ 已完成：`cdd9868cdf` + F-01 修复 `7f214a3ebc`]
- **T-05**：启动全新独立子代理执行最终复审，落盘并提交 `docs/reviews/plan-1472.md`（`pass`）。 [✅ 已完成：终审 `pass` `1c892d8c3b`]
- **T-06**：执行冻结固定组并集 `ace-aac-bridge ace-aac-gen1`，`--ff-only` 合入 `master`，落盘 SD-01、报告 `docs/reports/plan-1472.md`、更新路线图与清单，归档 PLAN-1472 并清理工作树与临时工件。 [✅ 已完成：`ace-aac-bridge` 12/12 + `ace-aac-gen1` 53/53 `gate_passed=true` `9.291s`]

## 9. 复审记录

- 独立复审终判 `pass`（`docs/reviews/plan-1472.md`，提交 `1c892d8c3b`），初审 F-01（`linux_lang.rs` 格式化）已于 `7f214a3ebc` 关闭；详见 `docs/reports/plan-1472.md`。

## 10. 待澄清事项

无。
