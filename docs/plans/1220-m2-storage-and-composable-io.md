---
id: 1220
title: "M2 Storage<T> 落地与可组合字节流 I/O 积木"
status: drafting
design:
  - docs/design/72-ace-modular-stdlib-evolution.md
  - docs/design/memory/storage-and-allocation.md
specs:
  - docs/specs/stdlib/design/ace-byte-stream-io.md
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

- [ ] `T-01`: 核对 `docs/design/memory/storage-and-allocation.md` 与现行泛型/trait 语法，冻结 L0 `Storage<T>` 接口签名。
- [ ] `T-02`: 在 `stdlib/ace/asm/` 实现 `FixedStorage`、`ArenaStorage`、`PoolStorage`、`HeapStorage` 及边界/泄漏/重置单测。
- [ ] `T-03`: 在 `stdlib/ace/std/io/` 实现 `Reader`、`Writer`、`Seek`、`BufReader`、`BufWriter`、`LimitReader`、`TeeReader`、`copy_stream`。
- [ ] `T-04`: 提供 `std.digest`（CRC-32 / SHA-256）的 `Writer` 适配，跑通 `LimitReader -> TeeReader(Digest) -> BufWriter` 零拷贝组合管线。
- [ ] `T-05`: 验证 `FixedStorage + std.io` 在无 OS/无堆配置下的独立编译与最小依赖检查。
- [ ] `T-06`: 在 `AV`、`AC`、`A2R` 三端运行完整单测与组合管线测试并记录证据。
- [ ] `T-07`: 更新 `docs/specs/stdlib/design/ace-byte-stream-io.md` 与 `storage-and-allocation` 落地状态，完成独立复审。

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

_待 `executing` 阶段填写命令、退出码与关键输出摘要。_

---

## 8. 遗留债务与风险（Debt & Risks）

- 风险：若当前 `auto-lang` 泛型单态化对高阶关联类型支持有限，需优先保证零开销显式切片/句柄接口可用，不阻塞 Wave 2 容器推进。

---

## 9. 复审与规划自检记录

- `stage: new`（2026-12-04）：已核对 [storage-and-allocation.md](../design/memory/storage-and-allocation.md) 与 [ace-byte-stream-io.md](../specs/stdlib/design/ace-byte-stream-io.md)，明确 L0 零堆红线、L2 组合边界及 Re-plan 触发条件，满足 `drafting` 准入条件。

---

## 10. 归档与合并检查

- [ ] 复审门禁通过（Checklist + Workaround 扫描 + 零告警）
- [ ] Durable knowledge 已沉淀至 `docs/specs/stdlib/`
- [ ] `status: archived` 并移入 `docs/plans/archive/`
