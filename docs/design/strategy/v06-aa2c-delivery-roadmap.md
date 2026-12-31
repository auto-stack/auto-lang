# v0.6 AA2C（AACE 纯 Auto C 后端）分期交付路线

2026-12-30 · 对应架构设计：[Design 87 · AACE 纯 Auto C 后端（AA2C）](../87-aace-aa2c-architecture.md) · 上游规范：[docs/specs/auto-a2c/](../../specs/auto-a2c/project.md)。

本路线遵循“**最简基础语句先行 → 复用 A2X 冻结语料与 RA2C 双轨对拍 → 接管 AutoOS ESP32 内核 → 全语言齐平 → ESP-IDF 官方示例 Idiomatic 对拍**”五阶段演进。只在 Spark Linux ARM64 开展研发与验证，不改变 RACE 生产默认路径。

## 阶段总览与依赖

| 阶段 | 标识 | 目标范围 | 核心对拍基准 | 依赖 | 状态 |
|---|---|---|---|---|---|
| Phase 1 | `AA2C-01` | 纯 Auto `aa2c/` 骨架 + 基础语句与标量 C11 发射器（`i32`/`bool`、`let`/`var`、算术/比较/短路、`if`/`for`/`break`/`continue`/`return`、函数调用、checked 陷阱） | `a2c-hir-scalar-921`（C01–C03）+ **61 例 `scalar_semantics`** + `legacy_a2c_parity_1297` | `aa2r`（已归档 `PLAN-1499/1503`） | ✅ [PLAN-1541](../../plans/archive/1541-aace-aa2c-scalar-foundation.md) |
| Phase 2 | `AA2C-02` | Foreign 标量薄调用（`FFI_FN` / `foreign_imports.h`）+ 无 `main` Freestanding MCU 库模式（`emit-lib`） | `ace-ca-d-source-938` + **AutoOS `kernel.at` / `kernel_v2.at`**（Host / S3 / P4 / C6 / QEMU RV32 4 任务裸机） | `AA2C-01` | ✅ [PLAN-1542](../../plans/archive/1542-aace-aa2c-foreign-mcu-lib.md) |
| Phase 3 | `AA2C-03` | Record / Text / 静态与实例方法 / UTF-8 `Str` / `view`/`mut`/`move`/`clone` 与出口 LIFO 清理 | `a2c-hir-record-text-925`（5 例 + 10 扩展/20 次故障注入零泄漏） | `AA2C-02` | ✅ [PLAN-1543](../../plans/archive/1543-aace-aa2c-record-text.md) |
| Phase 4 | `AA2C-04` | Collections（`List<T>`）+ Tagged Union `Variant` / `Option` / `Result` + `is` 模式匹配 + `for-in` | `a2c-hir-collections-926`（20 源 + 7 扩展/55 次故障注入零泄漏 + 位运算） | `AA2C-03` | ✅ [PLAN-1544](../../plans/archive/1544-aace-aa2c-collections-variant.md) |
| Phase 5 | `AA2C-05` | Idiomatic / Embedded C 优化 Pass + AutoUI 逻辑层收归 + ESP-IDF 官方 LVGL/外设示例四维对拍 | ESP-IDF `spi_lcd_touch` 官方 C 源码 + AutoOS `kernel_v2` RV32/QEMU（四维 100% 对拍） | `AA2C-04` | ✅ [PLAN-1545](../../plans/archive/1545-aace-aa2c-idiomatic-espidf-parity.md) |
| Phase 6 | `AA2C-06` | 全宽 checked 数值与强转矩阵（`i8`/`u8`/`i32`/`u32`/`i64`/`u64`/`f32`/`f64`）+ 非捕获闭包 + `Stmt::Fail` + 预算与协作取消（`A2X_RT_BUDGET`/`A2X_RT_CANCEL`） | `aa2c_parity_gap_1546`（15 例数值/强转 + `fail` 零泄漏 + 闭包 + 预算/取消零泄漏） | `AA2C-05` | ✅ [PLAN-1546](../../plans/archive/1546-aace-aa2c-lang-budget-parity.md) |
| Phase 7 | `AA2C-07` | 公共 C ABI 导出封装（`aa2c emit-c-abi`）+ 高级资源/异步 FFI（`RecVal`/`OwnedStr`/`OwnedBytes`/`List` 切片/`async`）+ `ace-a2x-c` 可选后端切换桥接 | `aa2c_full_parity_1547` + `ace-a2x-c` 全量 **40/40** 绿灯（**与 RA2C 100% 功能平齐**） | `AA2C-06` | ✅ [PLAN-1547](../../plans/archive/1547-aace-aa2c-abi-ffi-bridge-parity.md) |

## 各阶段退出条件

### Phase 1（`AA2C-01` · 基础语句与标量对拍）
- `aa2c/` 100% 纯 Auto 源码，经 Direct AC 编译为 Spark ARM64 静态 ELF64 可执行体（零回调 `crates/a2x-c`）。
- 对 `a2c-hir-scalar-921`（C01–C03）、`legacy_a2c_parity_1297`（3 例循环）及 **61 例 `scalar_semantics` 语料** 经 AA2C 与 RA2C 双轨发射，均以 `gcc -std=c11 -O2 -Wall -Werror` 零告警编译并实跑，stdout/stderr/trap 与独立 oracle **100% 字节一致**。
- `generated.c` 通过 `gcc -std=c11 -ffreestanding -Wall -Werror -fsyntax-only` 严苛检查。
- 双次发射 SHA-256 逐字节同一；损坏/未受检/截断 HIR 负控 fail-closed 且输出目录零半成品。

### Phase 2（`AA2C-02` · Foreign 库模式与 AutoOS ESP32 实跑）
- `aa2c emit-lib` 支持 `FFI_FN` 外部标量声明，生成零 libc 依赖的 `generated.c` + `a2x_c_runtime.h` + `foreign_imports.h`。
- 使用 `aa2c` 替换 Rust `a2x-c` 编译 `auto-os` 的 `core/kernel.at` 与 `core/kernel_v2.at`，在 Host、Xtensa ESP32-S3、RV32 ESP32-P4/C6（0 符号泄漏）及 QEMU RV32 4 任务裸机 PIP 实跑中全部绿灯。

### Phase 3–4（`AA2C-03` / `AA2C-04` · 与 RA2C 全量齐平）
- 依次闭环 `a2c-hir-record-text-925` 与 `a2c-hir-collections-926` 全部正反例与资源/分配失败清理断言，实现 AA2C 与 RA2C 在完整语言子集上的全量等价。

### Phase 5（`AA2C-05` · Idiomatic C 与 ESP-IDF 官方示例对拍）
- 复刻 ESP-IDF `mipi_dsi/main/lvgl_demo_ui.c`、`spi_lcd_touch/main/lvgl_demo_ui.c` 等官方示例，与原版 C 对拍代码结构、ESP32-P4 `.text`/RAM 体积、帧渲染性能与像素一致度，并沉淀优化规则进 AA2C。
