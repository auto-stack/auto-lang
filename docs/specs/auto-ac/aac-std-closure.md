# AAC 标准库闭包装配与自举分期规则（aac-std-closure）

> **Status**: normative（PLAN-1068 SD-AACCL-04 沉淀）
> 关联规范：[aac-baseline-and-subject.md](aac-baseline-and-subject.md)、[aac-mir-lowering.md](aac-mir-lowering.md)

## 1. Windows 标准库闭包装载

- `gen-next` 与 `gen1` project 车道在 Windows x64 下按 `std/<stem>` 装配 `stdlib/ace` 闭包并过滤 `*_lnx` 平台模块（共 `main` + 29 个 Windows std 模块：`13 asm + 16 sys`，含 `std/io`）。
- **冻结实证**：`gen1/aac1053-compile.exe` 全链路 `typed → hir → mir` 编译 29 模块闭包 `rc=0`（`122.09s`，`MIR aac.base-mir/1 7751`，`abc=7751B`）；`gen-next` Boot（`2400s` 预算）`PASS`（`boot-exit=177196742`, `compile_ms=1579483`, `abc=667691B`, `objects=158`）。

## 2. `aac.pending-work/1` 宿主面分期规则

未接入 `av-core` host-import 合同的底层系统原语必须以 `aac.pending-work/1` 具名分期（标注阶段码与受影响源码行），禁止静默忽略或空成功：

| 分期域 | 具名符号 | 现行阶段行为 |
|---|---|---|
| `net.tcp` | `net_tcp_{connect,write_some,read_into,close}` | 未接入宿主 import 合同，保持具名分期 |
| `mem.raw` | `mem_alloc` / `mem_free` / `mem_read_u8` | 未接入宿主 import 合同，保持具名分期 |
| `sqlite.provider` | `p967_{open,exec,query_i32,close}` | `bind.unresolved`，保持具名分期 |

## 3. Gen2 编译器内存预算边界

- `gen-next --compiler-entry` 触发 `av.resource.verify-memory` 具名拒绝（零 trap）：`ownership analysis for d213962 needs ~23449704 bytes, above the frozen 16777216 budget`，登记为 **`D-1068-GEN2-COMPILER-MEM`**（owner: `ace-av` / `PLAN-1143`），不得为过门放宽 16 MiB 冻结预算。
