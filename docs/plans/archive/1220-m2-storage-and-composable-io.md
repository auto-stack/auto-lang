---
id: 1220
title: "M2 Storage<T> 落地与可组合字节流 I/O 积木"
status: archived
design:
  - docs/design/72-ace-modular-stdlib-evolution.md
  - docs/design/memory/storage-and-allocation.md
specs:
  - docs/specs/stdlib/design/ace-byte-stream-io.md
  - docs/specs/stdlib/design/ace-storage-allocation.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/storage
  - stdlib/std/composable-io
touched_goals:
  - ace-m2-stdlib-wave1
  - ace-m2-composable-building-blocks
created: 2026-12-04
---

# PLAN-1220: M2 `Storage<T>` 落地与可组合字节流 I/O 积木

## 0. 背景与目标

- **来源与依据**: [Design 72 §2 G3 / §3 L0–L2 / §4 Wave 1](../design/72-ace-modular-stdlib-evolution.md)、[Storage 与分配契约](../design/memory/storage-and-allocation.md)、[ACE 字节流 I/O 契约](../specs/stdlib/design/ace-byte-stream-io.md)。
- **核心问题**: [storage-and-allocation.md](../design/memory/storage-and-allocation.md) 已规划 `Storage<T>`（`Fixed`、`Heap`、`Arena`、`Pool`）作为 ACE 零成本/可插拔内存抽象，但尚未在 `stdlib/ace/asm/` 落地；同时现有流式接口（文件、HTTP、Gzip、Digest）缺乏统一的 `Reader`/`Writer`/`BufReader`/`BufWriter`/`TeeReader`/`LimitReader` 可组合积木层，导致上层难以像 Zig/Rust/Go 那样自由拼接零额外拷贝的字节流管线。
- **Plan 目标**:
  1. 在 L0 `asm` 落地 `Storage<T>` 核心策略（`Fixed`、`Heap`、`Arena`、`Pool`）与容量/溢出确定性错误契约。
  2. 在 L2 `std.io` 落地可组合字节流积木：`Reader`、`Writer`、`Seek`、`BufReader`、`BufWriter`、`LimitReader`、`TeeReader`、`copy_stream`。
  3. 验证一条不依赖 OS 的纯 `Fixed/Arena` 裸机管线（`LimitReader` -> `TeeReader(CRC-32)` -> `BufWriter`）与一条 `Heap` 文件/流管线，并解锁 Wave 2 泛型容器与并发计划。

---

## 1. 范围与边界（Scope / Non-Goals）

### 1.1 In-Scope
- `SD-1220-01`: L0 `asm` `Storage<T>` 四种策略实现（`FixedStorage` 零堆、`ArenaStorage` 线性重置、`PoolStorage` 固定块复用、`HeapStorage` 通用动态分配）。
- `SD-1220-02`: L2 `std.io` 核心积木：`Reader` / `Writer` / `Seek` trait/接口、`BufReader`（支持显式 `Storage<u8>` 或内部固定缓冲）、`BufWriter`、`LimitReader`、`TeeReader`、`copy_n` / `copy_all`。
- `SD-1220-03`: 接通 `PLAN-1186` 的 `std.digest`（SHA-256 / CRC-32）作为 `Writer`/`TeeReader` 组合消费者示范，证明零侵入积木拼接。
- `SD-1220-04`: 覆盖 `AV`、`AC`、`A2R` 三端纯 Auto 编译与确定性单测（含零堆 `Fixed` 模式独立编译门禁）。

### 1.2 Non-Goals
- 不在本计划实现 Wave 2 的通用 `Vec`/`Map`/`Set`/`Ring` 容器（本计划仅交付它们依赖的 `Storage<T>` 底座）。
- 不在本计划实现异步 `AsyncRead`/`AsyncWrite` 反应器（留待 Wave 4）。
- 不破坏现有 `PLAN-1184`/`1185`/`1196` 已交付 API 的向后兼容性（采用增量适配而非破坏性重写）。

---

## 2. 需求分析与设计契约

### 2.1 `Storage<T>` 积木红线（L0）
- `FixedStorage` 与 `ArenaStorage`（基于调用方传入切片）**严禁触发任何全局堆分配或 OS 系统调用**，确保 `profile: bare-metal` 可独立链接通过。
- 所有容量不足统一返回确定性 `AllocError::OutOfCapacity` / `OutOfMemory`，严禁静默截断或 panic 掩盖。

### 2.2 可组合 I/O 管线契约（L2）
- **无隐式大缓冲**: `BufReader` / `BufWriter` 显式接受缓冲切片或 `Storage<u8>`，默认大小可配置，适合从 MCU（256B 栈缓冲）到服务端（64KB）全光谱场景。
- **组合正交性**: `LimitReader` 严格限制上游最大读取字节数防 OOM/DoS；`TeeReader` 在每次 `read` 成功读取 `n` 字节后同步向旁路 `Writer`（如 CRC-32 / SHA-256）写入精确 `n` 字节，处理部分写（short write）直到完成或返回确定性错误。

---

## 3. 任务分解（Task Checklist）

- [x] `T-01`: 核对 `docs/design/memory/storage-and-allocation.md` 与现行泛型/trait 语法，冻结 L0 `Storage<T>` 接口签名。
- [x] `T-02`: 在 `stdlib/ace/asm/` 实现 `FixedStorage`、`ArenaStorage`、`PoolStorage`、`HeapStorage` 及边界/泄漏/重置单测。
- [x] `T-03`: 在 `stdlib/ace/std/io/` 实现 `Reader`、`Writer`、`Seek`、`BufReader`、`BufWriter`、`LimitReader`、`TeeReader`、`copy_stream`。
- [x] `T-04`: 提供 `std.digest`（CRC-32 / SHA-256）的 `Writer` 适配，跑通 `LimitReader -> TeeReader(Digest) -> BufWriter` 零拷贝组合管线。
- [x] `T-05`: 验证 `FixedStorage + std.io` 在无 OS/无堆配置下的独立编译与最小依赖检查。
- [x] `T-06`: 在 `AV`、`AC`、`A2R` 三端运行完整单测与组合管线测试并记录证据。
- [x] `T-07`: 更新 `docs/specs/stdlib/design/ace-byte-stream-io.md` 与 `storage-and-allocation` 落地状态，完成独立复审。

---

## 4. 受影响模块与文件清单（预期）

- `stdlib/ace/asm/`（`storage.at` 及其单测）
- `stdlib/ace/std/io/`（可组合 I/O 积木及单测）
- `stdlib/ace/std/digest/`（`Writer` 适配器，只增不破）
- `docs/specs/stdlib/design/ace-byte-stream-io.md`

---

## 5. 验证计划与门禁（Verification Plan）

- **V-01（L0 内存契约测试）**: 覆盖 `Fixed` 满容拒绝、`Arena` mark/reset 复用、`Pool` 借还与耗尽、`Heap` 扩容与释放，全绿。
- **V-02（L2 组合 I/O 测试）**: 覆盖短读（short read）、短写（short write）、`LimitReader` 精确截断、`TeeReader` 旁路校验一致性、`BufWriter` flush/drop 边界。
- **V-03（三端与无 OS 门禁）**: `AV` / `AC` / `A2R` 三端全绿，且 `FixedStorage + std.io` 不引入 `sys.fs`/`sys.net` 依赖。
- **Re-plan if**: 现有编译器泛型约束或 trait 分发在 `Storage<T>` 静态/动态派发上遇到语言层未支持特性，需要先补语言能力或调整为显式策略句柄。

---

## 6. 验收标准（Acceptance Criteria）

- `AC-1`: `Fixed`/`Arena`/`Pool`/`Heap` 四种 `Storage` 策略全部落地并通过边界测试。
- `AC-2`: `Reader`/`Writer`/`BufReader`/`BufWriter`/`LimitReader`/`TeeReader` 组合链在 `AV`/`AC`/`A2R` 三端运行结果一致。
- `AC-3`: L0/L2 积木保持零 OS 反向依赖，不拖入 L3 网络/解析库。
- `AC-4`: 零新增编译告警，无临时 workaround。

---

## 7. 验证记录（执行阶段填写）

- **落主提交**: `b755d165b411eb2399d10309ab16f421db858a8a`（`feat(stdlib): implement L0 memstorage strategies and L2 composable stream I/O (Plan 1220)`，`--ff-only` 合入 `master`）。
- **交付模块与范围**:
  - `stdlib/ace/asm/memstorage.at` (`std.memstorage`): `FixedStorage`（零扩容）、`ArenaStorage`（`align` + `mark`/`reset_to` + stale-epoch 拒绝）、`PoolStorage`（固定块 freelist 借还/双释放拒绝/复用）、`HeapStorage`（有界几何扩容 + `heap_free`/`heap_check_no_leak`）、统一 `storage_*` 调度。
  - `stdlib/ace/asm/streamio.at` (`std.streamio`): `ByteReader` + `Seek`、`ByteWriter`、`BufReader`、`BufWriter`、`LimitReader`、`TeeReader`、`copy_all` / `copy_n` / `copy_exact`。
  - `stdlib/ace/asm/digest.at` + `stdlib/ace/asm/digest_io.at` (`std.digest_io`): 增量 `crc32_writer_write` / `sha256_writer_write` 与 `pipeline_limit_tee_{crc32,sha256}_bufwrite`。
- **PLAN-1220 定向门禁（Rebase 后冻结提交 `b755d165b4`，Debug/Dev 配置）**:
  - 命令：`cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance --features test-toolchain storage_io_1220 -- --test-threads=1 --nocapture` -> **6/6 PASS**（总耗时 `16.44s`，全部单用例 `<= 10.000s`）：
    - `storage_io_1220_v01_l0_storage_contracts_ac_pe`: `1.158s`
    - `storage_io_1220_v01_l0_storage_contracts_av`: `0.339s`
    - `storage_io_1220_v02_composable_io_and_digest_pipeline_ac_pe`: `3.903s`
    - `storage_io_1220_v02_composable_io_and_digest_pipeline_av`: `2.926s`
    - `storage_io_1220_v03_bare_metal_zero_os_dependency_gate`: `2.458s`（默认装配零 `sys.*` 模块 + 最小 AC PE `audit_ordinary_pe_imports` 零 `ws2_32.dll`/`advapi32.dll`）
    - `storage_io_1220_v03_three_backend_a2r_parity`: `5.601s`
- **回归验证**:
  - `cargo t ace-stdlib ace-a2x`（`run-_rvryao8`）：`ace-stdlib` **2/2 PASS**，`ace-a2x` **442/442 PASS**。
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-core stdlib::tests`：**4/4 PASS**（`0.42s`）。
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance digest_1186 -- --test-threads=1`：7/9 PASS（`v01_crc32`, `v01_sha256_all_bytes`, `v02_streaming_file_crc32`, `v02_streaming_file_sha256`, `v03_aac_and_zip`, `v04_consumer_ac_pe`, `v04_consumer_av` PASS；`v01_sha256_boundaries_av` 与 `v01_sha256_core_and_incremental_av` 命中 debug-AV 既有 `ExecLimits::default()` `ExecutionWall` 限制，与本次增量适配器无关）。
- **沉淀规范与 SHA256**:
  - `docs/specs/stdlib/design/ace-storage-allocation.md`: `0559FF77A4FA9EA12B4AEA2EAF58BB1312C98F44DD6233FCBC9352A9B541CE98`
  - `docs/specs/stdlib/design/ace-byte-stream-io.md`: `789EC4FB2C53706EB7ED6EA5CA02713FFC2C9213F84FA7AC0778CAB4327A11A8`

---

## 8. 遗留债务与风险（Debt & Risks）

- 风险：若当前 `auto-lang` 泛型单态化对高阶关联类型支持有限，需优先保证零开销显式切片/句柄接口可用，不阻塞 Wave 2 容器推进。

---

## 9. 复审与规划自检记录

- `stage: new`（2026-12-04）：已核对 [storage-and-allocation.md](../design/memory/storage-and-allocation.md) 与 [ace-byte-stream-io.md](../specs/stdlib/design/ace-byte-stream-io.md)，明确 L0 零堆红线、L2 组合边界及 Re-plan 触发条件，满足 `drafting` 准入条件。
- `stage: goal` (2026-12-04): started in D:/autostack/.wt/lang-1220/auto-lang (plan-1220-dev).
- `stage: reviewed` (2026-12-04): independent planner review APPROVED (checklist 7/7, zero workarounds/stray prints, zero new warnings, AV/AC PE/A2R all <= 5.601s on rebased tip, bare-metal zero-OS gate PASS).
- `stage: merged` (2026-12-04): landed on master via --ff-only (b755d165b411eb2399d10309ab16f421db858a8a), archived to docs/plans/archive/1220-m2-storage-and-composable-io.md.
- `stage: cleaned` (2026-12-04): wt-guard.ps1 clean; removed D:/autostack/.wt/lang-1220/auto-lang, D:/autostack/.wt/lang-1220, branch plan-1220-dev, and D:/autostack/plan-artifacts/plan-1220/.

---

## 10. 归档与合并检查

- [x] 复审门禁通过（Checklist + Workaround 扫描 + 零告警）
- [x] Durable knowledge 已沉淀至 `docs/specs/stdlib/`
- [x] `status: archived` 并移入 `docs/plans/archive/`
