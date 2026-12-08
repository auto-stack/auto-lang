# Design 75: ACE 标准库三期演进——全后端 L1 对齐、高阶协议与 MCU/CAP 弹性体系（Wave 8 – Wave 11）

- **状态**: `active`（2026-12-07 建档；**Wave 8–9 `PLAN-1255..1257`、`PLAN-1276/1278/1279` 已全部 `archived` 落主，114 模块闭环**；Wave 10–13 依次规划，其中 Wave 12–13 为 2026-12-07 增补的通用 AutoDown 语料库与 `AV/C` / `AV/Rust` L1 齐平两波）
- **日期**: 2026-12-07
- **前置基线**:
  - [Design 72: ACE 模块化标准库演进（Wave 1 – Wave 4）](72-ace-modular-stdlib-evolution.md)（`archived`，11/11 计划落主，61 模块基线）
  - [Design 74: ACE 标准库二期演进（Wave 5 – Wave 7）](74-ace-stdlib-phase2-wave5-to-wave7.md)（`completed`，Wave 5–7 + `PLAN-1248`/`PLAN-1250` 全部 `archived` 落主，97 模块闭环）
- **关联文档**:
  - [Design 00: 设计索引](00-intro.md)
  - [Design 46: CAP 跨生态编程架构](46-context-profile-capability-cross-ecosystem.md)
  - [ACE M2 交付路线 §45](strategy/ace-m2-delivery-roadmap.md#45-三期标准库演进wave-8--wave-11design-752026-12-07)
  - [六端支持矩阵与裸机体积基线](../specs/stdlib/design/ace-six-backend-matrix.md)
- [ACE/Native 标准库自研与 FFI 边界审计](../specs/stdlib/design/ace-native-vs-ffi-audit.md)
  - [六端闭环与 `std.specs` 规范](../specs/stdlib/design/ace-six-backend-closure.md)
  - [领域迁移差额与发行就绪合同](../specs/stdlib/design/ace-domain-migration-readiness.md)
  - [已知债与风险台账](../plans/KNOWN-DEBT-AND-RISKS.md)

---

## 0. 当前基线与三期定位

截至 2026-12-07，Design 72 与 Design 74 已完成 **97 个冻结模块**（54 个 `stdlib_assembled_files` 纯 Auto 零 OS 模块 + 43 个 L1 系统/宿主模块）：
- **A2R**：已通过 `PLAN-1248` 完成 `157/157 PLATFORM_SOURCE_OPS` 覆盖与 `use.c` C Provider 接线；`PLAN-1250` 完成富 `ResourceSig` 外语桥与 A2PY `use.c` 动态加载。
- **A2PY**：已通过 `PLAN-1247` 完成 54/54 纯 Auto 模块闭环，但 [ace-a2x-python/src/runtime.rs](../../experimental/ace/crates/a2x-python/src/runtime.rs) 尚缺 Wave 6 `thread`/`atomic`/`udp`/`ipc`/`dns`/`fsx`/`info`/`dl` 等 L1 平台原语，[ace-six-backend-matrix.md §2](../specs/stdlib/design/ace-six-backend-matrix.md#2-l1-系统与宿主服务模块stdlib_sys_files--按需-opt-in-集合) 43 个 L1 模块尚未纳入 `A2PY` 列。
- **A2C / A2TS**：尚未纳入标准库矩阵，且存在既知回归债（`ace-a2x-c` `CERTIFICATION_C_RUNTIME_SHA256`、`a2ts` `D-1066-A2TS-GOLDEN`）。
- **跨平台与外语覆盖**：`sysplat_*` 当前仅覆盖 Windows / Linux（缺 macOS Darwin）；`AV/C` 当前覆盖 7 模块（`env`/`fs`/`io`/`net`/`process`/`rand`/`time`）。

基于上述现状，三期规划 **Wave 8 – Wave 11 共 4 个 Wave（12 个方向）**，并按“先让现有 97 模块全端无死角，再做高阶协议/MCU/工程化闭环”的节奏推进。

---

## 1. 演进总览与优先级（Wave 8 – Wave 13）

> **推荐推进顺序**：`Wave 10 → Wave 11`（先把 ACE/Native 能力面完整封口）→ `Wave 12`（建立标准库 AutoDown 通用跨端测试语料库，锁定统一多端 oracle）→ `Wave 13`（补齐 `AV/C` 与 `AV/Rust` L1 短板，并直接以 Wave 12 语料库作为同源验收门禁）。

| 波次 | 方向 | 核心交付物 | 主要解锁目标 | 状态与优先级 |
|---|---|---|---|---|
| **Wave 8** | **[PLAN-1255 · 8-A `A2PY` L1 157/157 齐平](../plans/archive/1255-m2-a2py-l1-157-platform-ops-parity.md)** | 补齐 `ace-a2x-python` 运行时全部 157 个 `PLATFORM_SOURCE_OPS`（映射 Python 标准库 `threading`/`socket`/`ctypes`/`os`/`select`），升级 `ace-six-backend-matrix.md §2` 纳入 `A2PY` 列并同步 `stdlib_matrix_audit_1235` | 让 `A2PY` 覆盖全部 97 个标准库模块 | **`archived（7/7 已完成，157/157 全绿）`** |
| **Wave 8** | **[PLAN-1256 · 8-B `A2C` & `A2TS` 纳入矩阵与清债](../plans/archive/1256-m2-a2c-a2ts-stdlib-matrix-and-debt-closure.md)** | 清理 `ace-a2x-c` `CERTIFICATION_C_RUNTIME_SHA256` 与 `a2ts` `D-1066-A2TS-GOLDEN` 既有债；把 54 个纯 Auto 模块扩展验证至 `A2C`（C11）与 `A2TS`（TypeScript/Node）并升级矩阵 | 扩展六端矩阵为全后端无死角 | **`archived（7/7 已完成，54/54 纯 Auto 模块 A2C+A2TS 全绿）`** |
| **Wave 8** | **[PLAN-1257 · 8-C `macOS` 平台腿与 `AV/C` 扩展](../plans/archive/1257-m2-macos-darwin-leg-and-avc-l1-expansion.md)** | 新增 `std.sysplat_mac`（Darwin 平台腿）并将 `AV/C` 扩展至 12 模块（`thread`/`udp`/`ipc`/`dns`/`dl`） | 补齐 Darwin 平台与 C Provider L1 全量对称 | **`archived（7/7 已完成，99 模块 & 12 AV/C 全绿）`** |
| **Wave 9** | **[PLAN-1276 · 9-A 主流文本与文档格式](../plans/archive/1276-m2-wave9a-yaml-xml-toml-mime.md)** | `std.yaml`（YAML 1.2 核心子集）、`std.xml`（流式 XML 1.0 + 命名空间）、`std.toml`（完整 TOML v1.0 读写）、`std.mime`（MIME / `multipart/form-data`） | 补齐配置文件、Web 与文档交换格式 | **`archived（7/7 已完成，103 模块六端全绿）`** |
| **Wave 9** | **[PLAN-1278 · 9-B 精确数值与科学计算](../plans/archive/1278-m2-wave9b-bigint-decimal-stats-linalg.md)** | `std.bigint`（任意精度整数 + 模幂）、`std.decimal`（精确十进制小数）、`std.stats` / `std.linalg`（基础统计、复数、小矩阵、FFT） | 金融计费、RSA 自举与数值计算 | **`archived（7/7 已完成，107 模块六端全绿）`** |
| **Wave 9** | **[PLAN-1279 · 9-C 现代传输与认证协议](../plans/archive/1279-m2-wave9c-protobuf-http2-compressx-jwt-totp.md)** | `std.protobuf`（Protobuf v3 线编码）、`std.http2` + `std.hpack`、`std.lz4` / `std.zstd`、`std.jwt` / `std.totp` | 现代 RPC、高吞吐压缩与身份令牌 | **`archived（7/7 已完成，114 模块六端全绿，Wave 9 3/3 收官）`** |
| **Wave 10** | **[PLAN-1280 · 10-A MCU 零堆子集与微体积门禁](../plans/archive/1280-m2-wave10a-mcu-noalloc-micro-pe.md)** | `std.mcu`（纯标量零堆原语）+ `std.noalloc`（`FixedVec`/`FixedRing`/`FixedStr`/`StaticPool`）与 `< 64 KiB` 裸机门禁（实测 `15,360` B） | 面向 MCU/RTOS 的真 `no_alloc` 能力 | **`archived（7/7 已完成，116 模块六端全绿）`** |
| **Wave 10** | **[PLAN-1281 · 10-B 嵌入式协议与 HAL Spec 契约](../plans/archive/1281-m2-wave10b-embedded-protocols-hal-specs.md)** | `std.crc`（CRC-8/16/32C/IEEE）、`std.cobs`/`std.slip`、`std.mqtt`/`std.modbus`、`std.hal_specs`（`Gpio`/`Uart`/`Spi`/`I2c`/`Pwm`/`Timer`） | 嵌入式通信与硬件外设统一抽象 | **`archived（7/7 已完成，122 模块六端全绿）`** |
| **Wave 10** | **[PLAN-1282 · 10-C CAP 驱动的弹性装配](../plans/archive/1282-m2-wave10c-cap-driven-stdlib-assembly.md)** | 对接 [Design 46](46-context-profile-capability-cross-ecosystem.md)，实现 `CapProfile`（`mcu-static@1`/`bare-metal@1`/`wasm-sandbox@1`/`cli-tool@1`/`server@1`）、`compose_profiles` 与 `assemble_stdlib_for_cap_profile` fail-closed 求解 | 从手工模块清单升级为声明式 CAP 求解 | **`archived（7/7 已完成，Wave 10 3/3 收官）`** |
| **Wave 11** | **[PLAN-1283 · 11-A 开发者与文本工具箱](../plans/archive/1283-m2-wave11a-glob-diff-template-wcwidth.md)** | `std.glob`、`std.diff`（LCS diff + unified patch）、`std.template`、`std.wcwidth`（终端宽字符对齐） | CLI/AI coding 工具与终端渲染基础设施 | **`archived（6/6 已完成，126 模块六端全绿）`** |
| **Wave 11** | **[PLAN-1284 · 11-B 原生可观测性](../plans/archive/1284-m2-wave11b-metrics-trace-observability.md)** | `std.metrics`（Counter/Gauge/Histogram + Prometheus 文本导出）与 `std.trace`（W3C `traceparent` + Span 树，联动 `std.log`） | 服务自监控与分布式链路追踪 | **`archived（6/6 已完成，128 模块六端全绿）`** |
| **Wave 11** | **[PLAN-1285 · 11-C 真实数据库驱动与仓外独立发行](../plans/archive/1285-m2-wave11c-db-drivers-standalone-readiness.md)** | `std.pgwire`（PostgreSQL v3 + SCRAM-SHA-256 六端全绿）、`avc/sqlite_c` C-FFI 引擎、`loader.rs` `exe` 同级与 `AUTO_STDLIB_NO_DEV_FALLBACK` 仓外就绪改造 | 生产数据库直连与独立 SDK 发行闭环 | **`archived（7/7 已完成，129 模块，Wave 11 3/3 收官）`** |
| **Wave 12** | **[PLAN-1286 · 12-A 标准库 AutoDown 语料规范与多端 Runner](../plans/archive/1286-m2-wave12a-stdlib-autodown-corpus-runner.md)** | 建立 `crates/auto-lang/test/cases/stdlib/stdlib.suite.ad`（`autolang.suite/2`）、`.case.ad` 规范与 `stdlib_autodown_runner_1286.rs` 六端同源 Runner | 统一标准库跨端测试作者源，消除各后端重复维护 | **`archived（6/6 已完成，6 端种子语料全绿）`** |
| **Wave 12** | **[PLAN-1287 · 12-B 纯 Auto 模块（L0/L2/L3）AutoDown 语料迁移](../plans/archive/1287-m2-wave12b-pure-auto-autodown-corpus.md)** | 将现有全部纯 Auto 零 OS 模块（含 Wave 1–11 全部格式/数值/加密/协议/MCU/工具箱）按能力域沉淀为共享 `.case.ad`（6 域语料，100% 覆盖 `84/84` 模块） | 六端 + MCU 同源 AutoDown 回归覆盖 100% 纯 Auto 模块 | **`archived（6/6 已完成，84/84 纯 Auto 6 端全绿）`** |
| **Wave 12** | **[PLAN-1288 · 12-C L1 系统与宿主模块 AutoDown 语料迁移](../plans/archive/1288-m2-wave12c-l1-sys-autodown-corpus.md)** | 将 `file`/`fs`/`fsx`/`process`/`env`/`time`/`rand`/`http`/`netpoll`/`udp`/`ipc`/`dns`/`thread`/`atomic`/`signal`/`tty`/`info`/`dl`/`path`（19/19）沉淀为 `sys/*.case.ad` 语料（`av` + `core_a2x` 跨 `av`/`a2r`/`a2py` 全绿） | 为 Native / A2R / A2PY 提供统一 L1 契约验收标准 | **`archived（6/6 已完成，Wave 12 3/3 收官）`** |
| **Wave 13** | **[PLAN-1289 · 13-A AV/C L1 高级系统原语补齐](../plans/archive/1289-m2-wave13a-avc-l1-system-primitives.md)** | 在 `stdlib/ace/avc/` 补齐 `fsx`/`info`/`tty`/`signal`/`atomic` 与 `process` 管道（13→18 模块），真实 C DLL 全绿 | 缩小 `AV/C` 与 `ACE/Native` 的系统原语差距 | **`archived（6/6 已完成，18 AV/C 模块全绿）`** |
| **Wave 13** | **[PLAN-1290 · 13-B AV/Rust L1 并发/网络/系统齐平](../plans/archive/1290-m2-wave13b-avrs-l1-parity.md)** | 在 `stdlib/ace/avrs/` 补齐 `thread`/`atomic`/`udp`/`ipc`/`dns`/`dl`/`fsx`/`info`/`signal`/`tty`（12→22 模块，保留 `tls`） | 消除 `AV/Rust` 与 `AV/C` 的不对称缺口 | **`archived（6/6 已完成，22 AV/Rust 模块全绿）`** |
| **Wave 13** | **[PLAN-1291 · 13-C AV/C & AV/Rust 网络/HTTP 闭环与矩阵齐平](../plans/archive/1291-m2-wave13c-avc-avrs-netpoll-http-parity.md)** | 补齐 `AV/C`（20 模块）与 `AV/Rust`（24 模块）的 `netpoll` 与 `http` loopback 关键路径，接入 `stdlib_autodown_1291_ffi_parity_coverage` 并升级 `ace-six-backend-matrix.md §2` | 实现 Native / C-FFI / Rust-FFI 三套标准库 L1 能力面真正齐平 | **`archived（6/6 已完成，Wave 13 3/3 收官）`** |
| **Wave 14** | **[PLAN-1292 · 14-A 84/84 纯 Auto 深度 AutoDown 语料](../plans/archive/1292-m2-wave14a-pure-auto-84-deep-autodown.md)** | 将全部 84 个纯 Auto 模块逐一写入真实 `use std.<mod>.*` 正反例并六端（`av`/`ac`/`a2r`/`a2py`/`a2c`/`a2ts`）实跑，Runner 增加传递闭包裁剪与真实 `use` 集合 `84/84` 断言 | 消除纯 Auto 语料只声明 `covers:` 未逐模块实调的深度缺口 | **`archived（6/6 已完成，84/84 真实 use 六端全绿）`** |
| **Wave 14** | **[PLAN-1293 · 14-B L1 多端实跑、权限负控与可执行 FFI AutoDown 语料](../plans/archive/1293-m2-wave14b-sys-multibackend-negative-ffi-autodown.md)** | 扩展 `sys/*.case.ad` 到 `av`+`ac`+`a2r`+`a2py`、补全权限拒绝/错误码负控用例，新增 `ffi/ffi.suite.ad` 与 `stdlib_autodown_ffi_1293` 实跑 `AV/C`（20）与 `AV/Rust`（24） | 实现 L1 系统能力多端 + 负控 + FFI 原生双端 AutoDown 闭环 | **`archived（sys 四端 + 3×host.unauthorized + AV/C 20 + AV/Rust 24 全绿）`** |
| **Wave 14** | **[PLAN-1294 · 14-C 统一 `cargo t ace-stdlib-full` 标准库回归门禁](../plans/archive/1294-m2-wave14c-unified-stdlib-test-gate.md)** | 在 `scripts/test-groups.toml` 注册 `ace-stdlib-full` 统一门禁（串联 `ace-stdlib-conformance`、`stdlib_autodown_*`、`stdlib_matrix_audit_1235`、`avc_1219`、`wave13`、`stdlib_autodown_ffi_1293`） | 一条命令覆盖标准库全部跨端、矩阵与 FFI 回归（Wave 14 3/3 完成） | **`archived（ace-stdlib-full 15/15 + infra-fixed 全绿）`** |

---

## 2. 工程纪律与门禁

1. **零退化与向后冻结**：Wave 8–11 任何运行时齐平与新模块扩展不得破坏现有 97 个冻结模块的签名字节与纯 Auto 裸机 PE `<= 512 KiB`（零额外 OS DLL）门禁。
2. **四位一体接线**：每个新增/扩展模块同步登记 `stdlib.rs`、`ace-six-backend-matrix.md`、`gen_ace_stdlib_api_docs.py --check` 与 `docs/specs/stdlib/design/` 规范文档。
3. **真实目标端实跑**：`A2PY`、`A2R`、`A2C`、`A2TS` 均须通过真实解释器/编译器执行验证（CPython / `rustc --edition 2021` / `cl` or `clang` / Node or `tsc`），禁止仅以 emit 成功代替运行验收。

---

## 3. 后 Wave 14 演进方向（待设计与立项）

> 以下条目为基于现状审计提出的下一阶段演进候选方向，仅作设计与立项讨论输入，不代表已立项或已实现能力；详细审计依据见 [ACE/Native 标准库自研与 FFI 边界审计](../specs/stdlib/design/ace-native-vs-ffi-audit.md)，分发与加载方案见专题设计 [标准库原生 FFI 依赖分发与本地加载架构](stdlib/stdlib-native-ffi-distribution.md)（2026-12-08 用户裁定：每模块先固定默认实现、暂缓 `pac.at` 切换，供给层先 Offline 后 Online `auto-man`，与消费层解耦）。

1. **JSON 统一收口自研（[PLAN-1298](../plans/archive/1298-m2-json-self-implemented-convergence.md) 已归档完成）**：主线标准库统一使用纯 Auto / 自研 `#![no_std]` 及零依赖纯 Rust RFC 8259 JSON 实现，剥离标准库对 `serde_json` 的依赖。
2. **环节 2 统一本地加载 + 环节 1 Offline 预置（[PLAN-1300](../plans/archive/1300-m2-stdlib-native-ffi-offline-loader.md) 已归档完成）**：已建立四级本地发现与 SHA-256 校验加载协议（`ace-stdlib-native`），提供 Offline 制品包构建/导入与 `ace_std_sqlite` 多句柄参数化 C-ABI（`ace-sqlite-provider`），并接入 `av-core`、`collections-runtime/src/pio_net.rs` 与 `a2x-rust/src/rt.rs`，消除手工环境变量依赖。
3. **二期 Online `auto-man` 与可选 FFI 扩展（`zstd` / `pac.at`）**：后续接入 `auto-man` 按目标平台从云端/镜像自动下载交叉与可选制品包，再开放 `pac.at` 模块级切换。
