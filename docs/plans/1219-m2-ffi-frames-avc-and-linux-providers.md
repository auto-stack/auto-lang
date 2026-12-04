---
id: 1219
title: "M2 FFI 帧边界、AV/C 骨架与 Linux Provider 对齐"
status: drafting
design:
  - docs/design/72-ace-modular-stdlib-evolution.md
  - docs/design/stdlib/backend-provider-coverage.md
  - docs/design/56-ace-m2-ffi-and-native-stdlib.md
specs:
  - docs/specs/stdlib/design/av-rust-provider-coverage.md
  - docs/specs/ace-migration/m2-host.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/ffi-frame
  - stdlib/avc/provider-skeleton
touched_goals:
  - ace-m2-stdlib-wave1
  - ace-m2-ffi-and-linux-parity
created: 2026-12-04
---

# PLAN-1219: M2 FFI 帧边界、AV/C 骨架与 Linux Provider 对齐

## 0. 背景与目标

- **来源与依据**: [Design 72 §2 G2 / §4 Wave 1](../design/72-ace-modular-stdlib-evolution.md)、[六路径后端覆盖模型](../design/stdlib/backend-provider-coverage.md)、[AV/Rust Provider 覆盖契约](../specs/stdlib/design/av-rust-provider-coverage.md)、[M2 Host / FFI 接口契约](../specs/ace-migration/m2-host.md)、[PLAN-1063 归档](archive/1063-ace-stdlib-linux-deferred-validation.md)。
- **核心问题**: 当前 `stdlib/ace/avc/` 目录尚不存在；`stdlib/ace/avrs/` 已有 10 个模块但主要覆盖 Windows 路径，Linux 宿主的 `*.c.at` / `*.rs.at` provider 覆盖与 C/Rust FFI 跨界生命周期（借用视图、回调上下文、错误码映射）尚未形成统一 `FFI Frame` 契约并在 Linux VM 实跑对齐。
- **Plan 目标**:
  1. 在 L0 `asm` 定义标准 `FFI Frame` 契约（C ABI 借用切片、空终止/长度显式边界、所有权转移与错误码映射）。
  2. 建立 `stdlib/ace/avc/` 目录骨架与首批核心 C provider（`sys.mem` / `sys.fs` / `sys.process` / `sys.time` 最小闭环）。
  3. 对齐 `avrs/` 与 `avc/` 在 Linux 宿主的系统调用/errno 映射，并通过 Windows 交叉编译 + Linux VM（`192.168.29.131`）实跑验证。

---

## 1. 范围与边界（Scope / Non-Goals）

### 1.1 In-Scope
- `SD-1219-01`: L0 `asm` `FFI Frame` 规范与类型原语（`CView` / `CMutView` / `CResult` / `OpaqueHandle` 生命周期约束）。
- `SD-1219-02`: `stdlib/ace/avc/` 骨架落地，覆盖核心 `sys` 端口（文件系统基础读写、进程参数/退出码、单调时钟/Wall Clock）。
- `SD-1219-03`: 核对 `stdlib/ace/avrs/` 现有 10 个模块在 Linux target 下的编译与行为一致性，补齐缺失的 POSIX/Linux 分支。
- `SD-1219-04`: 复用 `PLAN-1063` 的交叉编译 + `ssh visus@192.168.29.131` 实跑闭环，验证 `avc` 与 `avrs` 关键用例在 Linux 真实通过。

### 1.2 Non-Goals
- 不在本计划实现完整的 C 头文件自动解析器（bindgen 语法扩展另有独立契约）。
- 不在 Windows 宿主的日常 `cargo t` 中默认执行 Linux 用例（严格遵守 `AGENTS.md` 2026-11-14 裁定：Linux 用例在专用 Linux 环境单独执行）。
- 不在本计划覆盖 GUI/GPU 或音频设备 FFI。

---

## 2. 需求分析与设计契约

### 2.1 L0 `FFI Frame` 边界原则
- **零隐式拷贝**: 跨 C/Rust FFI 边界传递字节缓冲优先使用显式 `(ptr, len)` 借用视图，仅在宿主明确要求 NUL 结尾（如 POSIX `open`/`stat` 路径）时通过有界临时栈帧转换，超长路径直接返回确定性错误，禁止静默截断。
- **所有权单向清晰**: Auto 侧分配的对象由 Auto 释放；宿主返回的不透明句柄必须配对 `close`/`drop` 原语。

### 2.2 Linux Provider 验证策略
- 遵循 [PLAN-1063](archive/1063-ace-stdlib-linux-deferred-validation.md) 确立的流程：Windows 交叉编译 Linux 目标产物 -> `scp` 至 `visus@192.168.29.131` -> 实跑并收回退出码与输出摘要。

---

## 3. 任务分解（Task Checklist）

- [ ] `T-01`: 审查现有 `stdlib/ace/avrs/` 10 个模块与 `docs/specs/ace-migration/m2-host.md`，冻结 L0 `FFI Frame` 原语定义。
- [ ] `T-02`: 在 `stdlib/ace/asm/` 落地 `FFI Frame` 模块及纯 Auto 边界检查单测（空指针、零长度、越界、路径 NUL 注入拒绝）。
- [ ] `T-03`: 创建 `stdlib/ace/avc/` 骨架并实现 `fs`、`process`、`time` 首批 C provider（支持 Windows 与 Linux POSIX）。
- [ ] `T-04`: 补齐 `stdlib/ace/avrs/` 在 Linux target 下的编译与 `errno` 映射缺口。
- [ ] `T-05`: 编写 C/Rust FFI 互操作回归测试（含借用视图、错误码往返与资源释放检查）。
- [ ] `T-06`: 在 Windows 完成交叉编译并赴 Linux VM（`192.168.29.131`）实跑 `avc` 与 `avrs` 用例，记录实测证据。
- [ ] `T-07`: 更新 `docs/specs/stdlib/design/av-rust-provider-coverage.md`（及对应 `avc` 契约）并完成独立复审。

---

## 4. 受影响模块与文件清单（预期）

- `stdlib/ace/asm/`（`ffi_frame.at` 及单测）
- `stdlib/ace/avc/`（新建目录及首批 `.c.at` provider）
- `stdlib/ace/avrs/`（Linux target 兼容性补齐）
- `crates/auto-lang/`（AV/C 路由与测试接线）

---

## 5. 验证计划与门禁（Verification Plan）

- **V-01（Windows 侧单测）**: `cargo t` 相关受影响组（L0 `FFI Frame` 边界测试 + `avc`/`avrs` Windows 路径）全绿。
- **V-02（Linux 实跑门禁）**: Windows 交叉编译产出在 `visus@192.168.29.131` 实跑通过，输出退出码与摘要写入 §7。
- **V-03（红线核查）**: 确认未将 Linux 用例混入 Windows 默认 `cargo t` 门禁。
- **Re-plan if**: AV/C 执行引擎在现有编译器中缺少关键 C ABI 调用约定支持，导致无法不改编译器核心即跑通 `avc/` 首批 provider。

---

## 6. 验收标准（Acceptance Criteria）

- `AC-1`: `FFI Frame` 契约文档与 L0 代码实现落地，异常输入（越界/内嵌 NUL）100% 返回确定性错误。
- `AC-2`: `stdlib/ace/avc/` 骨架建立且首批 `fs`/`process`/`time` provider 在 Windows 与 Linux VM 双端跑通。
- `AC-3`: `stdlib/ace/avrs/` 在 Linux VM 实跑无新增回归。
- `AC-4`: 零新增编译告警，无临时 workaround。

---

## 7. 验证记录（执行阶段填写）

_待 `executing` 阶段填写命令、退出码与关键输出摘要。_

---

## 8. 遗留债务与风险（Debt & Risks）

- 风险：Windows 与 Linux 的路径分隔符、错误码（Win32 Error vs POSIX `errno`）需在 L1 provider 内完成归一化，严禁泄露到 L2/L3。

---

## 9. 复审与规划自检记录

- `stage: new`（2026-12-04）：已核对 `stdlib/ace/avrs/` 现状、`stdlib/ace/avc/` 缺位事实及 `PLAN-1063` Linux VM 验证流程，契约、非目标与 Re-plan 条件明确，满足 `drafting` 准入条件。

---

## 10. 归档与合并检查

- [ ] 复审门禁通过（Checklist + Workaround 扫描 + 零告警）
- [ ] Durable knowledge 已沉淀至 `docs/specs/stdlib/`
- [ ] `status: archived` 并移入 `docs/plans/archive/`
