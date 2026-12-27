# 联合 M7 · AACE 完整自举（共享生成式前端、AAC、AAV、AA2R）

2026-12-27 · r2 M7 联合签收就绪 · [版本目标](../../roadmap-v0.6.md#joint-m4-m13) · [Design 78 §4](../78-v06-aace-and-product-architecture.md#bootstrap) · [AAC 自举设计](../59-aac-native-bootstrap-and-compiler-subject.md#spark-first-aac) · [三组件旧路线](aac-delivery-roadmap.md#v06-m7) · [平台分工](v06-m4-m13-platforms.md#m7) · [**M7 统一自举签收清单 (`v0.6-M7`)**](../../guides/m7-bootstrap-signoff-checklist.md) · [M6 统一服务签收清单](../../guides/m6-service-signoff-checklist.md) · [Parser-022](../../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md)

**交给 M8 的成果是三条同等优先、无手写语法机且可双路径恢复的纯 Auto 引擎主体（共享生成式前端 + AAC + AAV + AA2R）。** 在 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）上完成两条独立自举与恢复证明：① **原生三代固定点**（`Gen0 → Gen1 → Gen2 → Gen3`，逐代重建纯 Auto 生成器、直读语法源生成五模块、编译下一代并全量过 CL/CS/AMP/内存安全）；② **无 Auto 种子 Rust 源码恢复**（AA2R 自译全闭包为离线 Rust 工程，脱离全部 Auto 二进制与手写 RACE 用 `cargo build --offline --locked` 重建并复验前端生成与三代固定点）。

**当前进度**　M6 已于 `auto-lang@5adf2b26a2` / `auto-ui@7628a783` 签收并推送 `v0.6-M6`（AAC 8/8、AAV 7/7、AA2R 3/3 必需服务齐备）。M7 [第一批](#batch1) **4/4 全部归档**（[1496](../../plans/archive/1496-m7-aace-bootstrap-baseline-and-dual-manifests.md) ✅ · [1497](../../plans/archive/1497-m7-aac-spark-three-gen-elf-certification.md) ✅ · [1498](../../plans/archive/1498-m7-aav-core-interpreter-foundation.md) ✅ · [1499](../../plans/archive/1499-m7-aa2r-core-transpiler-foundation.md) ✅）；[第二批](#batch2) **4/4 全部归档**（[1500](../../plans/archive/1500-m7-generated-frontend-default-and-handwritten-isolation.md) ✅ · [1501](../../plans/archive/1501-m7-aac-spark-cl-full-parity-and-bridge-lanes.md) ✅ · [1502](../../plans/archive/1502-m7-aav-full-semantics-age-and-cte-takeover.md) ✅ · [1503](../../plans/archive/1503-m7-aa2r-full-language-ffi-and-self-transpile-prep.md) ✅）；[第三批](#batch3) 前两案已归档（[1504 三代固定点与三代全量 CL 认证](../../plans/archive/1504-m7-c1-three-gen-generator-frontend-aac-certification.md) ✅ · [1505 AA2R 四组件无 Auto 种子离线恢复](../../plans/archive/1505-m7-c2-full-aace-aa2r-zero-seed-offline-recovery.md) ✅），终章 [1506 无手写干净重建、性能对照与 v0.6-M7 联合签收](../../plans/1506-m7-c3-clean-rebuild-perf-dual-manifests-and-m7-signoff.md) 已完成全部实测、最终 `verified` 双清单与 [M7 统一自举签收清单](../../guides/m7-bootstrap-signoff-checklist.md) 编制，进入独立复审、主线里程碑回归与本地打标 `v0.6-M7`！全期仍在 Spark Linux ARM64 从 `master` 分专树开发与签收，保留产品默认 **RACE**、AACE 显式启用、`aace-dev` 只读；Windows/Aunix 跨端回签与默认切换留 [M8.5](v06-m4-m13-platforms.md#m85)。

<a id="baseline"></a>

## 1. M7 起步基线与真实差距（`auto-lang@5adf2b26a2`，`v0.6-M6`）

| 组件 / 资产 | 当前实盘基线 | M7 必须补齐的真实缺口 |
|---|---|---|
| **共享层 & 生成式前端** | `aac/` 83 文件 66,922 行（含 `aac/syntax/` 11 文件 11,104 行手写语法机）；`auto-parser/bootstrap/auto-parser-auto/` 已交 2,449 行（Parser-021/028 原型） | ① 完成 `Parser-022` 纯 Auto 语法源直读与五模块发射；② 在 AACE 内将生成式前端设为默认并隔离 4 份手写语法文件；③ 关闭 `D-M4-1454-LOCKED-PROFILE-SUBSET`、`D-M4-1455-AUTOPARSER-1436-EOF`、`age-h0` 诊断差额 |
| **AAC（原生编译器主体）** | Spark ARM64 已有 `prepare-gen1`（`debug`/`release`）、`direct_ac`、`elf_admission`、M6 `Mode::NativeObjects` 与零 CRT 异步；**但 `tests/aac-gen1/src/bin/gen-next.rs` 与 `certification.rs` 仍绑定 Windows PE**；`PLAN-1375` CL 基线为 `553 PASS / 50 FAIL / 149 named_gap`（含 67 Python + 50 FAIL + 82 非 Python 缺口） | ① 将 `gen-next` 与 `aac-cert` 迁通 Spark Linux ARM64 静态 ELF64 三代链（`Gen1→Gen2→Gen3` 固定点与篡改反控）；② 逐桶清零 `language.suite.ad` 全部适用 FAIL 与非 Python `named_gap`（数组/切片、对象/空值、绑定/类型/HIR、溢出/浮点 `D-1375-02`、JSON/CSV、1338 内存安全、AMP）；③ 纳入纯 Auto 生成器与生成式前端完成三代固定点 |
| **AAV（Auto 字节码执行器）** | **0 行**新版 M7 `aav/` Auto 源码（Rust 参考为 `crates/av-core` + `crates/av`，历史 `docs/specs/aavm` 仅作差分参考） | 在 `aav/` 以纯 Auto 实现受检 ABC 装载与执行引擎（保留 M6 显式宿主原语，禁止 Rust 整段代跑），覆盖值/堆/所有权/集合/闭包/对象/异常/任务/AGE `M4CE/1`，并**替代 Rust AV 接管 AAC 的 CTE 执行路径**（Design 59 §4.1） |
| **AA2R（Auto Rust 转译器与恢复）** | **0 行**新版 M7 `aa2r/` Auto 源码（Rust 参考为 `crates/a2x-core` + `crates/a2x-rust`，M6 `PLAN-1494` 已验证换目录离线 Rust 恢复壳） | 在 `aa2r/` 以纯 Auto 消费受检 HIR/语义事实发射独立离线 Rust 工程（禁止回调 Rust `ace-a2x-rust`），跑通全语言与 AACE 全闭包自译，并完成**零 Auto 二进制、零手写 RACE** 的 Rust 源码恢复复验 |

**与并行优化线隔离**：`PLAN-1483`～`1492`（[ACE 性能路线](v06-ace-performance-roadmap.md)）仍在独立专树运行，M7 任何计划不得修改其计划文件或占用其专树；共享文件触面（如 `tests/aac-gen1/`、`crates/native/`）按 `master` 串行变基合入并重核结果。

<a id="batch1"></a>

## 2. 第一批 · 基线冻结、Spark 三代骨架与三组件奠基

| 优先级与计划 | 写入范围（严格互不冲突） | 最小可验成果 | 下游 |
|---|---|---|---|
| P0 · [1496 基线、分母与双清单](../../plans/archive/1496-m7-aace-bootstrap-baseline-and-dual-manifests.md)（✅ 已归档，[报告](../../reports/plan-1496.md) · [台账](../../guides/m7-bootstrap-inventory.md)） | `docs/guides/m7-bootstrap-inventory.md`、`scripts/m7_baseline_audit.py`、`scripts/test_m7_baseline_audit.py`、`scripts/aace-module-dependencies.py` | 已交付 M7 统一分母（752 required / 821 total）、Spark ARM64 全量 CL 摸底（`169 PASS / 40 FAIL / 136 named_gap / 407 adapter_error` 6 项精确桥缺口）、双清单 Schema 与 `aav/`/`aa2r/` 零 RACE 回落守卫（13/13 + 39/39 PASS） | 全部 Batch 2/3 案 |
| P0 · [1497 AAC Spark ARM64 三代与 ELF64 认证](../../plans/archive/1497-m7-aac-spark-three-gen-elf-certification.md)（✅ 已归档，[报告](../../reports/plan-1497.md) · [复审](../../reviews/plan-1497.md)） | `tests/aac-gen1/src/{elf.rs,certification.rs,bin/gen-next.rs,bin/aac-cert.rs}`、Spark 宿主桥/运行库与 4 处 `aac/` 自编译修复 | 已在 Spark ARM64 跑通真实 `Gen0 → Gen1 → Gen2 → Gen3`（Compiler 12.38 MB & Boot 1.27 MB 均为 **0 字节差异**，0 `PT_INTERP`/0 `PT_DYNAMIC`/0 禁用符号），仓外重定位运行全绿，`aac-cert` 6 类篡改反控与 `ace-aac-gen1`+`ace-aac-bridge` 全绿 | B2、C1、C3 |
| P0 · [1498 AAV 奠基：纯 Auto 核心执行器](../../plans/archive/1498-m7-aav-core-interpreter-foundation.md)（✅ 已归档，[报告](../../reports/plan-1498.md) · [复审](../../reviews/plan-1498.md)） | 新建 `aav/`（4 文件 4,228 行）与 `crates/av/{examples/prepare_m7_aav.rs,tests/m7_aav_core_diff.rs}` | 已交付纯 Auto `aav/` ABC 解码与核心执行器，Direct AC 静态 ELF64 字节逐位复现（`1,991,000 B`，0 `PT_INTERP`/0 禁用符号），`m7_aav_core_diff` 9/9（39 例 `1.02s`）与 `ace-spark-av` 全绿 | B3、C2 |
| P0 · [1499 AA2R 奠基：纯 Auto 核心 Rust 发射器](../../plans/archive/1499-m7-aa2r-core-transpiler-foundation.md)（✅ 已归档，[报告](../../reports/plan-1499.md) · [复审](../../reviews/plan-1499.md)） | 新建 `aa2r/`（4 文件 3,162 行）与 `crates/a2x-rust/{examples/prepare_m7_aa2r.rs,tests/m7_aa2r_core_diff.rs}` | 已交付纯 Auto `aa2r/` 受检 HIR 消费与离线 Rust 工程发射器，Direct AC 静态 ELF64 字节逐位复现（`2,456,864 B`，0 `PT_INTERP`/0 禁用符号），`m7_aa2r_core_diff` 14/14（25 正例+双次确定性+5 拒控+换目录离线实建）与 `ace-spark-a2r` 全绿 | B4、C2 |

**跨仓协同（`auto-parser`）**：[Parser-022](../../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md) T-01～T-02 在 `auto-parser` 专树补齐 `bootstrap/auto-parser-auto/` 完整语法源直读与五模块发射，向语言仓 Batch 2 `M7-B1` 交付冻结版本。

<a id="batch2"></a>

## 3. 第二批 · 生成式前端切换与三组件全能力补齐（已正式取号 `PLAN-1500`～`1503`）

1. **`M7-B1` · [PLAN-1500 生成式前端默认切换与手写语法机隔离](../../plans/archive/1500-m7-generated-frontend-default-and-handwritten-isolation.md)**（✅ 已归档，[报告](../../reports/plan-1500.md) · [复审](../../reviews/plan-1500.md) · 协同 `auto-parser@216385f974`）：交付 10 模块纯 Auto 完整文法编译器与五模块发射器（8 配置 + 4 Overlay 共 40/40 模块 4.27 MB 与 Rust 逐字节一致），关闭 `D-M4-1454-LOCKED-PROFILE-SUBSET`、`D-M4-1455-AUTOPARSER-1436-EOF` 与 `age-h0` 诊断差额，将 `semantic_modules()` 与 AACE 默认前端切至生成式五模块（`generated-auto-av`）并严格隔离 4 份手写语法文件（保留盘上源码供 RACE 对照）。
2. **`M7-B2` · [PLAN-1501 AAC Spark ARM64 6 项桥/Worker 车道清零与 Gen1 CL 语义清债](../../plans/archive/1501-m7-aac-spark-cl-full-parity-and-bridge-lanes.md)**（✅ 已归档，[报告](../../reports/plan-1501.md) · [复审](../../reviews/plan-1501.md)）：清零全部 6 项 Spark 桥/Worker 车道（`adapter_error` `407 → 0`）、关闭 `D-1375-02`（`fmod`/`fmodf`），Spark Gen1 单代全量 752 行 CL 推升至 **`635 PASS / 31 FAIL / 86 named_gap (67 AC-SCOPE-PYTHON + 19 non-Python) / 0 adapter_error`**（`+466 PASS`、较 Windows 1375 高 `+82 PASS`、0 误接受、0 回归），1338 内存安全（21/21）、AMP（57/57）与全部固定组全绿，具名登记 42 条边界与 `D-M7-B2-01..05` 8 条债务并将三代 CL 认证交接 `M7-C1`。
3. **`M7-B3` · [PLAN-1502 AAV 完整执行语义、M6 宿主服务与 AAC CTE 接管](../../plans/archive/1502-m7-aav-full-semantics-age-and-cte-takeover.md)**（✅ 已归档，[报告](../../reports/plan-1502.md) · [复审](../../reviews/plan-1502.md)）：纯 Auto `aav/` 扩至 7 文件 7,662 行（IEEE-754 浮点+纯 Auto `fmod`、全域 `u64`、闭包、`try/catch/finally`、全局、AGE 多实例事件与 AAC CTE `cte.foreign-forbidden` 零外调接管），静态 ELF64 字节逐位复现（`2,414,696 B`、0 禁用符号），`m7_aav_core_diff` 9/9 + `m7_aav_full_diff` 9/9 + `ace-spark-av` 全绿。
4. **`M7-B4` · [PLAN-1503 AA2R 完整语言、M6 FFI/AGE 发射与自译准备](../../plans/archive/1503-m7-aa2r-full-language-ffi-and-self-transpile-prep.md)**（✅ 已归档，[报告](../../reports/plan-1503.md) · [复审](../../reviews/plan-1503.md)）：纯 Auto `aa2r/` 扩至 5 文件 6,090 行（宽整数/浮点、闭包、借用切片、异常、全局、hosted `platform.*`、M6 FFI RAII `created=6/drops=6/live=0` 与 AGE 多实例），静态 ELF64 字节逐位复现（`3,261,312 B`、0 禁用符号），**首次完成纯 Auto `aa2r/` 自身 16 文件离线 Rust 自译与 gen1==gen2 逐字节固定点**（`m7_aa2r_core_diff` 14/14 + `m7_aa2r_full_diff` 10/10 + `ace-spark-a2r` 全绿）。

<a id="batch3"></a>

## 4. 第三批 · 双路径自举认证与 M7 Spark 联合签收（已正式取号 `PLAN-1504`～`1506`）

1. **`M7-C1` · [PLAN-1504 生成器 + 生成式前端 + AAC 全闭环三代固定点认证](../../plans/archive/1504-m7-c1-three-gen-generator-frontend-aac-certification.md)**（✅ 已归档，[报告](../../reports/plan-1504.md) · [复审](../../reviews/plan-1504.md)）：实证最新主线 `Gen2 == Gen3` Compiler（`12,983,416 B`）与 Boot（`1,279,696 B`）及 `s.abc` 均 **0 字节原始差异**，**821/821 三代全量 CL 逐行 0 差异**（`635 PASS / 31 FAIL / 86 named_gap / 0 adapter_error`，0 误接受），三代隔离纯 Auto 生成器重生成 5/5 `aac` 与 40/40 多配置逐字节一致且 1B 篡改检出，AMP（57/57+26/26）、1338（21/21）与扩展 `aac-cert` 8 类篡改反控全绿。
2. **`M7-C2` · [PLAN-1505 AA2R 全闭包自译与无 Auto 种子离线 Rust 源码恢复](../../plans/archive/1505-m7-c2-full-aace-aa2r-zero-seed-offline-recovery.md)**（✅ 已归档，[报告](../../reports/plan-1505.md) · [复审](../../reviews/plan-1505.md)）：纯 Auto `aa2r/`（5 文件 6,726 行，静态 ELF64 `3,391,640 B`，0 禁用符号）转译四组件全闭包共 **120 文件**（`aa2r` 16 + `aav` 14 + `auto-parser-auto` 18 + `aac` 72）为零外部依赖离线 Rust 快照；在最小 `PATH` 零 Auto 二进制、零 RACE 目录经 `CARGO_NET_OFFLINE=true cargo build --offline --locked --release`（`53.72s`）重建并通过四向自证（5/5 前端重生成逐字节一致 + 120/120 `gen1==gen2` 逐字节一致 + AAV/AAC 行为等价，29/29 日测与 `ace-spark-a2r` 全绿）。
3. **`M7-C3` · [PLAN-1506 无手写语法机干净重建、性能对照与 M7 联合签收 (`v0.6-M7`)](../../plans/1506-m7-c3-clean-rebuild-perf-dual-manifests-and-m7-signoff.md)**（签收就绪，[统一签收清单](../../guides/m7-bootstrap-signoff-checklist.md)）：已完成无手写语法机 80 文件隔离闭包干净重建（0 手写文件、0 `use app.syntax_*` 导入、5/5 套件 48/48 PASS，主仓盘上源码零改动保留供 RACE）、Spark ARM64 `debug` vs `release` 实测对照（冷建 `38.785s` vs `87.105s`；5 负载编译延迟 `7,210.0ms` vs `94.7ms` 即 `76.15×`、ABC 0-diff）、最终 `verified` 双清单（5/5 跨目标负控拒止）与全路线/Design 78/`Parser-022` 同步，待 T-05 独立终审、主线合入、单实例 `fixed-tests.py all` 对账并本地打标 `v0.6-M7`。

**交接界线**　M7 保留 RACE 作参考、保持产品默认 RACE 与 `aace-dev` 只读；脱 RACE 净仓与产品全能力候选归 **M8**，Windows/Aunix 跨端回签、产品默认切换与旧主体物理清理归 **M8.5**。
