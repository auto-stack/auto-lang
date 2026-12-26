# M6 · AACE 服务清单、迁移依赖与成本样本

[PLAN-1468](../plans/archive/1468-m6-aace-service-inventory.md) · [M6 专项路线图](../design/strategy/v06-m6-delivery-roadmap.md) · [Design 78 §3.1](../design/78-v06-aace-and-product-architecture.md#m6-gate) · [M5 联合签收](../reports/plan-1467.md) · [1441 依赖指南](aace-module-dependencies.md) · [FFI 能力差距审计](../specs/auto-abi/ffi-capability-gap-audit.md) · [AAC 服务边界](../specs/auto-ac/aac-service-boundary.md)

> **定位与范围声明**：本清单是 M6 后续拆案（首批 1469～1471、第二批 B1～B6、第三批 C1～C3）与 M7 三组件（AAC、AAV、AA2R）共用的服务准入与成本基线。仅在 **Spark Linux ARM64（`aarch64-unknown-linux-gnu`）** 核实。产品默认保持 **RACE**，AACE 显式启用，`aace-dev@a62544e3e8` 只读保留。外仓按主线提交只读核查，不替外仓签收或改写其代码。Windows、Aunix 与默认切换归 [M8.5](../design/strategy/v06-m4-m13-platforms.md#m85)。**本清单不宣称 M6 已签收，也不给任何性能达标结论。**

> **证据时间点**　§1、§2.1 和 §5.1 的输入与摘要保留 1468 在 `94d10faf0e` 的快照。§2.2、§3、§4.1～4.2 和 §5.2 按 `master@280aa28c7e` 补入 [1469](../reports/plan-1469.md)、[1470](../reports/plan-1470.md)、[1471](../reports/plan-1471.md) 的交付证据。1470 已在测试侧增加一条锁依赖，§1 的旧锁摘要不能用作新候选的身份。外仓采用只认 §2.3 所列提交。

> **主线变基对照**　原记录中的 1468 输入 `94d10faf0e` 现对应 `b8273e3817`，1469 实现 `dcd04b3e9e` 对应 `f2be1c8321`，1470 实现 `96cebc6432` 对应 `be47e6a00a`，1471 探针 `dadc14b76c` 对应 `510a02c6a6`。逐项核对 `crates/`、`tests/`、`scripts/`、`aac/` 与锁文件无差异。保留原报告的历史身份。

---

## 1. 基线冻结、六根依赖图与 M5 后差额（AC-01）

### 1.1 实测提交与依赖锁

| 仓库 / 工件 | 本清单核实基线 | 与 `M5-1467-C1`（`v0.6-M5`）对照 |
|---|---|---|
| `auto-lang`（主线提交） | `master@94d10faf0ed8b7b79f2e3ae740f77a75b8c1689d` | 相对 C1 验收提交 `9c642cd295` 含 PLAN-1466、PLAN-112、PLAN-058、1467 签收归档与 1468～1471 规划（详见 §1.3）；主检出无关未提交文件 `crates/auto-host-runtime/src/host_runtime/time_shims.rs` 保持未触碰、未进入提交基线 |
| `auto-lang/Cargo.lock` | SHA-256 `aba6d7b21335277eb69633b699d50dda64beb3b8b4ddf07e5c7fbf33533016e3` | 与 `M5-1467-C1` 逐字节一致（0 diff） |
| `auto-ui`（只读 `master`） | `master@054fe4b4638af8a74a3d0902b0bef375d4e460ca` | 较 `v0.6-M5`（`1940ef376b`）仅增文档提交 `054fe4b4`（PLAN-293 文本选择草案），`crates/` 零代码漂移；主检出 `spark-desktop-parity` WIP 未读取 |
| `auto-parser`（只读 `main`） | `main@1f0973b43a43837f3229ef71b751ac5a1a14ff1c` | 即 `v0.6-M5` 标签提交；生成器源码相对 `c72274ca` 0 改动 |
| `auto-man`（只读 `HEAD`） | `030d95635d694238b2769de206db32d9ae08534f` | 消费中性 `auto-host-runtime` 与可选 `auto-lang-ace-host`（`ace-candidate`） |
| `auto-web` / `auto-down` | `f5ea2536d59ec9147fb449eab28cabcbab81c5ae` / `ec81459e1beb996235032d3f077124276cb858ab` | 与 `M5-1467-C1` 一致（同级构建只读依赖，0 符号链接） |

### 1.2 六根 Cargo 闭包与双档 Auto 装配复核

在 `plan-1468-dev@94d10faf0e` 上经 `prepare-m4-profile` 与 `scripts/aace-module-dependencies.py --assembled ... --identity ... --check` 现场重算（84 个仓内包，L01～L04 全部 0 违例，0 缺口）：

| Cargo 根 | normal | build | dev | test-only（不计产品运行必需） | 分层规则现状 |
|---|---:|---:|---:|---|---|
| `auto-host-runtime` | 13 | 13 | 13 | `[]` | L04 通过：零 `auto-lang-ace-host` / `ace-core` / `ace-av` 依赖 |
| `auto-lang-ace-host` | 42 | 42 | 43 | `crates/auto-s2s` | 产品锚点：仍承载 `ace-source-query`、`ace-source-cte`、`ace-av`、`ace-a2x-*`；零 AACE 试验包依赖 |
| `ace-source-query` | 16 | 16 | 16 | `[]` | L03 通过：消费 `ace-core` 与中性求解器 `ace-semantics`，不反向依赖 `cte/av/native/lowering/abi/a2x` |
| `ace-source-cte` | 20 | 20 | 20 | `[]` | L01/L02 通过：`cargo tree` 与 `metadata` 均为 40 条仓内边（0 差额），不依赖 `ace-av`/`ace-native`/`ace-comptime*` |
| `ace-av` | 23 | 23 | 32 | 9 个跨端对拍包（`a2x-*`/`abi`/`native`） | 运行闭包 23 包 |
| `ace-aac-syntax-conformance` | 27 | 27 | 31 | `aac-bridge`、`auto-test-case`、`native`、`autodown-test-parser` | 仅被 `tests/aac-gen1` 依赖，非产品运行依赖 |

- **双档 Auto 装配（`aac`、`auto-plain`）**：各 9 闭包模块 + 3 宿主/注入（共 12 模块）、231 条内部导入 + 2 条外部注入（`std.bytes`、`std.text`，合计 233）、26 对跨模块调用；`profile_identity.rs` 零反向引用、双档读取 25/25 OK。
- **负控复验**：`scripts/test_aace_module_dependencies.py` 在隔离目录 `$P/dep-test` 下 **39/39 PASS**，验证 L01～L04 违例、删模块、同名替换、过期调用点与身份覆写均非零拒绝。

### 1.3 `9c642cd295..94d10faf0e` 代码差额逐项定性

| 提交 / 变更面 | 变更文件与新增符号 | 归属与 AACE 准入判定 | 排除或纳入依据 |
|---|---|---|---|
| `20cc15202b`（PLAN-1466 Decimal） | `ace-frontend-autoparser/src/wave{1,2}/*`、`ace-source-ast/src/ast.rs`、`core/src/source/*`、`av/tests/cases/plan1466_decimal.rs`、`a2x-{rust,python}/tests/decimal_1466.rs` | **未进入 AACE（语言前端增量）** | 落在 RACE `ace-frontend-autoparser` 与 `ace-core`；锁定 AACE `grammars/auto-source.at`（`c72274ca`）尚未引入 `m` 字面量与 `Decimal` 规则。不静默计入 M6 服务，交 M7 文法同步与 `D-M4-1454-LOCKED-PROFILE-SUBSET` 同案处理 |
| `3fec2054a9`（auto-shell PLAN-112） | `crates/auto-lang-ace-host/src/shell_bridge.rs`（`ConsoleSink`、`execute_prepared_shell_script_streaming`、`run_shell_script_streaming`） | **未进入 AACE（RACE 产品宿主）** | 位于产品锚点 `auto-lang-ace-host`，经 RACE `ace-av` 执行流式 Shell；无 AACE 消费者，不作为 M6 FFI 阻塞项，留待 M8/M8.5 产品宿主切换时按实现选择透传 |
| `eceaddc404`（PLAN-058） | `crates/a2r-std/src/fs.rs::file_identity`、`crates/auto-host-runtime/src/a2r_std.rs`（`time::sleep_ms` 防 Tokio 饥饿包装 + `fs::file_identity`）、`crates/av-core/src/widget_host.rs` & `crates/core/src/source/widget_host_ops.rs`（`auto.widget.editor.reveal-range.v1`）、`crates/a2x-rust/src/web_lib.rs`（`read_text_range`） | **分层登记**：`a2r-std` 与 `auto-host-runtime::a2r_std` 归 **AA2R 保留运行库**（`SVC-11`）；`widget_host` 编辑器宿主操作归 **AV 宿主协议**（`SVC-07` 扩展点） | `auto-host-runtime` 仍保持 13 包、L04 干净；`a2r-std` 是 AA2R 生成 Rust 工程可继续依赖的原生运行库，不引入手写前端 |

---

## 2. 既有 37 处调用点全量映射与新增边（AC-02）

既有 `docs/guides/aace-module-dependencies.md` 中的 `aace-call-sites` 块继续作为 `aace-module-dependencies.py` 的逐文件逐符号校验基准，本表按来源序号 `CS-01`～`CS-37`（与该块行序一一对应）建立一对一/多对一服务映射，并补充 M5 后期及 M6 新显露边 `CS-38`～`CS-47`。

### 2.1 既有 37 处调用点与原 10 条 `待判` 逐条定案

| 来源键 | 原 1441 类别 / 方向 / 归属 | 文件与符号 | 归属服务键 | 变动（删/改/增/原位）与 M6 判定 |
|---|---|---|---|---|
| `CS-01` | 生成 / Rust→Auto / 参考工具 | `tests/aac-syntax/src/bin/prepare-m4-profile.rs::publish_assembled_profile(` | `SVC-01` | 原位 · 构建工具（离线装配器，非运行期跨语言服务） |
| `CS-02` | 生成 / Rust→Auto / 参考工具 | `tests/aac-syntax/src/bin/prepare-m4-project.rs::compile_package_product_auto(` | `SVC-01` | 原位 · 构建工具（工程前端制备器） |
| `CS-03` | 生成 / Rust→Auto / 参考工具 | `tests/aac-syntax/examples/m5-module-inputs.rs::bind_packages_auto(` | `SVC-01` | 原位 · 验证工具（1441/1457 装配绑定检查） |
| `CS-04` | 生成 / Rust→Rust / 运行必需 | `crates/source-cte/src/product.rs::pub fn prepare_auto_ct` | `SVC-04` | 原位 · RACE CT 准备服务（M6 B4 解耦并保兼容） |
| `CS-05` | 生成 / Rust→Rust / 运行必需 | `crates/a2x-worker/src/bin/a2x-worker.rs::ace_source_cte::product::prepare_auto_ct(` | `SVC-04` | 原位 · RACE A2X 消费方（M7 AA2R 迁移前保持） |
| `CS-06` | 生成 / Rust→Rust / 运行必需 | `crates/native/src/driver.rs::ace_source_cte::product::prepare_auto_ct(` | `SVC-04` | 原位 · RACE Native 消费方（M6 B4 对齐服务界） |
| `CS-07` | 生成 / Rust→Rust / 运行必需 | `crates/av/src/language_source_worker.rs::ace_source_cte::product::prepare_auto_ct(` | `SVC-04` | 原位 · RACE AV 消费方（M6 B4 对齐服务界） |
| `CS-08` | 生成 / Rust→Rust / 运行必需 | `crates/auto-lang-ace-host/src/rust_transpile.rs::ace_source_cte::product::prepare_auto_ct(` | `SVC-04` | 原位 · RACE 产品转译消费方（M8/M8.5 替换） |
| `CS-09` | 项目检查 / Auto→Auto / 验证依赖 | `aac/driver/project_check.at::fn main() int {` | `SVC-02` | 原位 · AACE 工程检查核心（1458 已升格 `project_session.at`） |
| `CS-10` | 项目检查 / Auto→Rust / 验证依赖 | `aac/driver/project_check.at::use std.env.get` | `SVC-02` | 原位 · Auto→Rust 注入边（平台环境读取） |
| `CS-11` | 项目检查 / Rust→Auto / 参考工具 | `tests/aac-syntax/examples/m4-project-check.rs::fn admit_payload(` | `SVC-02` | 原位 · `M4PC/1` 单次检查宿主（UI-289/292 现行消费） |
| `CS-12` | 项目检查 / Rust→Auto / 参考工具 | `tests/aac-syntax/examples/m4-project-check.rs::const CHECK_DRIVER: &str = include_str!` | `SVC-02` | 原位 · 嵌入驱动源 |
| `CS-13` | 语义查询 / Rust→Rust / 运行必需 | `crates/source-query/src/modules/packages.rs::pub fn compile_package_product_auto(` | `SVC-03` | 原位 · RACE 语义查询核心（M6 B4 划清与 F/T 界面） |
| `CS-14` | 语义查询 / Auto→Auto / 验证依赖 | `aac/driver/query.at::pub fn frontend_reuse_bound(` | `SVC-03` | 原位 · AACE 查询复用边界（1444/1453 已验） |
| `CS-15` | 语义查询 / Rust→Auto / 验证依赖 | `tests/incremental/tests/query.rs::lane::run_str(` | `SVC-03` | 原位 · 查询增量对拍测试 |
| `CS-16` | 编译期调度 / Auto→Rust / **原待判 #1** | `aac/host/bridge/client.at::pub fn exchange(` | `SVC-05` | **已定案（1463）** · 保留受限本地桥客户端（必需且已验） |
| `CS-17` | 编译期调度 / Auto→Rust / **原待判 #2** | `aac/host/bridge/client.at::use std.process.spawn5` | `SVC-05` | **已定案（1463）** · 保留桥进程拉起边（必需且已验） |
| `CS-18` | 编译期调度 / Auto→Auto / **原待判 #3** | `aac/host/cte-entry/invoke.at::pub fn invoke_ct(` | `SVC-05` | **已定案（1463）** · 经 `#in sys is current` 绑定 Spark 域（必需且已验） |
| `CS-19` | 编译期调度 / Rust→Rust / **原待判 #4** | `crates/aac-bridge/src/main.rs::"--exchange" => {` | `SVC-05` | **已定案（1463）** · 保留 `ace-aac-bridge` 受限本地服务（必需且已验） |
| `CS-20` | 编译期调度 / Rust→Rust / **原待判 #5** | `crates/aac-bridge/src/execution.rs::Mode::CompileTime => ct(` | `SVC-05` | **已定案（1463）** · 保留桥侧 AV CT 执行；M6 B4 补权限隔离 |
| `CS-21` | 编译期调度 / Rust→Rust / 运行必需 | `crates/source-cte/src/service.rs::pub fn execute_ct(` | `SVC-04` | 原位 · RACE CT 执行服务（M6 B4 与 `HostExecPermit` 对齐） |
| `CS-22` | 执行 / Rust→Auto / 验证依赖 | `tests/aac-syntax/tests/m4/generated_profiles.rs::m4_native::run_native(tag, files)` | `SVC-06` | 原位 · 生成前端原生对拍入口 |
| `CS-23` | 执行 / Rust→Auto / 验证依赖 | `tests/aac-syntax/tests/m4/frontend.rs::PackageAvTarget::cold(&dir, &product)` | `SVC-07` | 原位 · AV 冷启动执行入口 |
| `CS-24` | 执行 / Rust→Rust / 运行必需 | `crates/av/src/modules/packages.rs::pub fn cold(` | `SVC-07` | 原位 · AV 包装载执行入口 |
| `CS-25` | 执行 / Rust→Rust / 运行必需 | `crates/av/src/modules/packages.rs::ace_lowering::lower_checked_auto_language_with_init(` | `SVC-07` | 原位 · RACE HIR→MIR 降级（M7 AAV/AAC 接管前保留） |
| `CS-26` | 执行 / Rust→Rust / 运行必需 | `crates/av-core/src/lib.rs::execute_program` | `SVC-07` | 原位 · AV 字节码执行核（M6 保留为受检执行参考与 CT 后端） |
| `CS-27` | 执行 / Auto→Auto / 验证依赖 | `aac/host/host_main.at::fn main() int {` | `SVC-06` | 原位 · AACE 原生宿主入口 |
| `CS-28` | 结果准入 / Auto→Rust / **原待判 #6** | `aac/host/bridge/client.at::fn response_outcome_offset(` | `SVC-05` | **已定案（1463）** · 保留 AR01 响应解析（必需且已验） |
| `CS-29` | 结果准入 / Auto→Auto / 验证依赖 | `aac/source/project_diagnostics.at::pub fn admit_result(` | `SVC-02` | 原位 · 会话诊断准入（1443/1458 已验） |
| `CS-30` | 结果准入 / Rust→Auto / 运行必需 | `crates/aac-bridge/src/execution.rs::verify_abc_native_foreign(` | `SVC-08` | 原位 · 消费端受检 ABC 外部调用重验（M6 1469/B1 重点） |
| `CS-31` | 结果准入 / Rust→Rust / 运行必需 | `crates/av-core/src/abc_verify.rs::pub fn verify_abc_native_foreign(` | `SVC-08` | 原位 · 核心受检 ABC 外部签名/授权校验（1469 复用） |
| `CS-32` | 结果准入 / Rust→Rust / 运行必需 | `crates/av-core/src/function_code.rs::pub fn admit_unit(` | `SVC-08` | 原位 · 单元机器码准入 |
| `CS-33` | 结果准入 / Rust→Rust / 运行必需 | `crates/av/src/elf_admission.rs::pub fn check_elf_relocatable(` | `SVC-06` | 原位 · ARM64/SysV 可重定位 ELF 准入 |
| `CS-34` | 编译期调度 / Rust→Rust / **原待判 #7** | `crates/auto-ace-session/src/lib.rs::pub fn install_ace_session_host(` | `SVC-13` | **已定案（1460）** · RACE 产品运行入口（调用方 `ace-session-host`/`av-repl`/`auto-playground`），M8/M8.5 评估 |
| `CS-35` | 编译期调度 / Rust→Rust / **原待判 #8** | `crates/auto-playground/src/ace_runtime.rs::install_session_host(` | `SVC-13` | **已定案（1460）** · RACE 产品运行入口，M8/M8.5 双轨接入 `AceImplChoice` |
| `CS-36` | 执行 / Rust→Rust / **原待判 #9** | `crates/auto-host-runtime/src/lib.rs::inventory::collect!(` | `SVC-13` | **外仓实证（本案新增）** · 唯一提交方为 `auto-ui@054fe4b4:crates/auto-ui-runtime/src/lib.rs:205`（`inventory::submit!(auto_host_runtime::UiCompatInstaller(plan900_ui_compat_install))`），系 UI 产品 SDK 兼容钩子；**维持 `待判`（不可移除）交 M8.5** |
| `CS-37` | 执行 / Rust→Rust / **原待判 #10** | `crates/auto-host-runtime/src/host_runtime/backend_abi.rs::fn load_backend_cdylib` | `SVC-13` | **外仓实证（本案新增）** · 真实调用方为 `auto-ui@054fe4b4:crates/auto-ui-tools/src/run_vm.rs:1398`（外部后端 cdylib 装载）；**维持 `待判`（不可移除）交 M8.5** |

### 2.2 M5 后期与 M6 新显露调用边（`CS-38`～`CS-47`）

| 来源键 | 类别 / 方向 | 文件与符号 | 归属服务键 | 性质与说明 |
|---|---|---|---|---|
| `CS-38` | 项目检查 / Rust→Auto | `crates/auto-host-runtime/src/service_session.rs` + `tests/aac-syntax/examples/m5-project-session.rs` + `aac/driver/project_session.at`（`M5PS/1`） | `SVC-02` | **1458+1475（B3a）已交付**：中立共享客户端库、强类型私有构造句柄、断连进程组回收与 W4 30 轮零泄漏全绿，放行 1478/1476 与 `auto-ui` UI-294～296 |
| `CS-39` | 结果准入 / Rust→Auto | `tests/aac-syntax/examples/m4-checked-events.rs`（`M4CE/1`） | `SVC-09` | 受检事件与 ABC 发布（1450）；`auto-ui@054fe4b4` 已有 3 个 crate 消费 |
| `CS-40` | 宿主融合 / Rust→Auto | `crates/auto-host-runtime/src/inprocess_contract.rs` + `crates/auto-lang-ace-host/src/inprocess_service.rs` + `tests/aac-syntax/examples/m5-host-session.rs`（`InProcessServiceHost`、`ServiceExecPermit`） | `SVC-09` | **1470+1475+1476+1478 已交付**：统一四源诊断与 O-1 关联、十轴执行许可、进程内零子进程派发与非标量 `Str` 全局所有权全绿，放行 `UI-294`～`296` |
| `CS-41` | 语义模块 / Auto→Auto | `tests/aac-syntax/src/m6_ft_adapter.rs` + `crates/source-query/src/service.rs` + `tests/aac-syntax/examples/m6-query-services.rs`（层 F 7 模块 / 层 T 8 模块 + `std.{bytes,text}`） | `SVC-03` | **1464+1477（B4a）已交付**：双档严格重开、中立查询服务、跨进程重开与 F/T 事实真消费全绿（`grants_execution_permit=false`, `ct_executed=false`），放行 1478 |
| `CS-42` | 缓存与插件 / Rust↔Auto | `tests/aac-syntax/examples/m5-frontend-cache.rs` + `m5-frontend-sdk.rs` + `m5-dialect-rebuild.rs` | `SVC-01` | 离线 SDK、六轴缓存与方言插件复建（1442/1444/1459/1461） |
| `CS-43` | 实现选择 / Rust→Rust | `crates/auto-host-runtime/src/ace_impl.rs::AceImplChoice` + `crates/auto-lang-ace-host/examples/m5-ace-impl.rs` | `SVC-13` | 中立实现选择与父子隔离（1460）；产品 CLI 接线归 M8.5 |
| `CS-44` | Gen1 外部准入 / Auto→Rust | `tests/aac-gen1/src/bin/gen1-worker.rs` + `crates/aac-bridge/src/execution.rs` + `crates/native/src/{linux_lang,link_driver}.rs` + `aac/semantics/foreign_contract.at::admit_foreign_provider_with_spans` | `SVC-08` | **1469+1472（B1）已交付**：Spark `Mode::NativeObjects` 端到端 1093 实链（`9`/`0`/`5`，双模式 9/9 `<=6.52s`）与包外审批/归档校验全绿；CT 域仍拒 `bridge.foreign-domain`（0 外调） |
| `CS-45` | 直接 AC 原生 FFI / Auto→Rust | `crates/native/src/linux_lang.rs::build_direct_ac_linux_with_foreign` + `crates/native/src/lower.rs` + `crates/native/src/link_driver.rs::ArmRuntime::Language` | `SVC-10` | **1479+1480（B5）已全部交付并关闭 `D-1405-01`**：零 CRT 异步实链（`45`/`50`/`7`）+ `CancelScope` 有限等待/在途取消（`--require-static --scope-cases` 8/8）全绿 |
| `CS-46` | 异步端口与回调 / Auto↔Rust | `crates/collections-runtime/src/async_port/{mod,linux_arm64,posix}.rs` + `crates/av-core/src/callback_bridge.rs` + `crates/av/tests/{plan1405_callbacks,linux_async}.rs` + `crates/native/examples/m6-async-probe.rs` | `SVC-10` | **1479+1480（B5）已全部交付**：AV 回调租约加固（锁外重入/64 槽防复用/CT 拦截/分账）、Direct AC 零 CRT 异步端口与 `CancelScope`、A2R `a2x_async_bridge` 全绿 |
| `CS-47` | A2R 外部桥与运行库 / Auto→Rust | `crates/a2x-rust/src/{foreign_bridge,lower_coll}.rs` + `crates/a2r-std/src/fs.rs::file_identity` + `crates/auto-host-runtime/src/a2r_std.rs::time::sleep_ms` | `SVC-11` | **1474（B2b）已交付同步 L-05**：`ResultI32`、同步 `Option`、名义非 `Clone`/`Copy` RAII `A2xHandle_<Name>`（1× 析构）、`CEnum`/`TypedSlice` 回滚与 `f0_panic_flag()` 已经真实生成调用方验证；`GeneralCallback`（L-04）与异步取消（L-06）待 B5 核定，A2C 未触碰 |

### 2.3 外仓实际采用核查结论（按主线只读提交）

| 外仓（只读提交） | 核查命令与实测结果 | 实际采用判定 |
|---|---|---|
| `auto-ui`（`master@054fe4b4`） | `git grep -n -E 'M5PS/1\|M4PC/1\|M4CE/1' 054fe4b4 -- crates`：`M4PC/1` 命中 `crates/auto-lsp/src/m4_project.rs`、`M4CE/1` 命中 `age-ace-session`/`auto-ui-compiler`/`auto-ui-tools`，**`M5PS/1` 0 命中**；另核出 `auto-ui-runtime/src/lib.rs:205`（`inventory::submit! UiCompatInstaller`）与 `auto-ui-tools/src/run_vm.rs:1398`（`load_backend_cdylib`） | **未采用 `M5PS/1` 持有会话**（仍走单次 `M4PC/1`/`M4CE/1`）；误标已采用须失败。真实接入归外仓独立计划与 M6 B6 |
| `auto-parser`（`main@1f0973b4`） | `git grep` 无 `M5PS/M4PC/M4CE/ace-source/auto-host-runtime/load_backend_cdylib/inventory::submit` 命中 | 离线代码生成与文件交接（`plan028_overlay_reader` 4/4），**无跨语言运行期插件调用**（不适用运行期 FFI，保留复建验证） |
| `auto-man`（`HEAD@030d9563`） | 仅依赖中性 `auto-host-runtime` 与可选 `auto-lang-ace-host`（`ace-candidate` 启动注册），无 `M5PS/1`/`M4CE/1`/`AceImplChoice` 接入 | 仍走 RACE 运行入口，不阻塞 M6；产品 CLI `--ace-impl` 接线归 M8.5 |

---

## 3. 服务主表（十六要素全列）

> **状态五分法**：`必需且已验`（M6/M7 可直接领取）、`必需待验`（阻塞对应 M7 消费者，须在 M6 补齐）、`可替代待验`（已有或拟定替代服务，替代方案须过同一验收才可消除依赖）、`不适用`（有调用图依据与重开条件）、`待判`（证据不足或属 M8.5 产品面，禁止记为可移除）。

### 3.1 核心编译、查询、CT 与原生执行服务（`SVC-01`～`SVC-08`）

| 字段 | `SVC-01` 前端生成与离线 SDK | `SVC-02` 工程诊断与持有会话 | `SVC-03` 语义查询与 F/T 分层 | `SVC-04` RACE CT 准备与调度（过渡） |
|---|---|---|---|---|
| **来源键 / 文件与符号** | `CS-01..03, CS-42`：`prepare-m4-profile.rs`、`m5-frontend-sdk.rs`、`m5-frontend-cache.rs`、`m5-dialect-rebuild.rs` | `CS-09..12, CS-29, CS-38`：`project_session.at`、`check_session.at`、`m5-project-session.rs`、`m4-project-check.rs` | `CS-13..15, CS-41`：`source-query/src/modules/packages.rs`、`aac/driver/query.at`、`m5-semantic-modules.rs` | `CS-04..08, CS-21`：`source-cte/src/{product,service}.rs`、`a2x-worker`、`native/driver`、`av`、`auto-lang-ace-host` |
| **生产者 → 消费者** | AutoParser / `prepare-m4-profile` → AACE 前端消费者、SDK | AACE `project_session.at` → 语言仓宿主（1462/1470）、外仓 LSP/UI（待 B6） | 层 F/T Auto 模块 & `ace-source-query` → `ace-source-cte`、AV、Native、A2R | `ace-source-cte` → RACE AV/Native/A2X/宿主 |
| **阶段与能力** | 离线制备 / `PACKAGES_CAPABILITY`、`IN_CAPABILITY` | 编辑期检查（只读，**零执行权**） | 编译期语义绑定/失效 / `std.{bytes,text}` | 编译期求值调度 / CT 读集与能力白名单 |
| **传输与版本** | 磁盘目录 + `manifest.json`（`m4-aace-frontend-assembled/1`）+ `.m5sdk` + `ac1444-cst/v1` | 进程帧 `M5PS/1`（长驻）+ `M4PC/1`（单次兼容）；1470 已在宿主侧投影为 `auto.service-diagnostic/1`，原帧兼容 | 进程内 Rust / AV 装配（B4 划出分层服务契约） | 进程内 Rust（`MemoryEnvelopeSink`）；B4 划清与 `HostExecPermit` 界 |
| **ABI / 目标** | 平台无关源码包 + Spark ARM64 工具 | 文本/JSON 帧，Spark ARM64 | Rust 内部 / Auto 九模块闭包，Spark ARM64 | Rust 内部，Spark ARM64 |
| **借用或转移** | 磁盘不可变快照，按 SHA-256 校验重开 | 快照全量字节转移 + 只读 `hold` 凭据引用计数 | 不可变 AST/CST 视图（B3 补非标量 owned 规则） | 受检包只读借用，产冻结 `CtEnvelope` |
| **取消 / 最后释放** | 失败原子丢弃，不覆旧包 | `session_cancel`（rc=5）+ 末次 `release` 归零（4/4/8 固定表，B3 扩展跨进程不透明句柄） | 缓存按六轴失效，无跨请求持久句柄 | 按请求释放，无跨会话驻留 |
| **适用后端** | AV / Direct AC / A2R（上游） | AV 驱动前端，Rust 宿主合并四源诊断 | AV / Direct AC / A2R | AV（CT 执行器） |
| **重放命令** | `prepare-m4-profile` + `m5-frontend-sdk` + `m5-frontend-cache` + `m5-dialect-rebuild` | [§3.3 宿主重放](#host-replay)（含 `verify-joint`） | `m5-semantic-modules` + `aace-module-dependencies.py --check` | `cargo t ace-comptime case-ace-source-cte-936` |
| **独立预期** | 9 模块 SHA-256 精确一致、坏包保旧、APG1→APG2 变更可读 | UTF-16 双文件 `util.at` 为 `(0,28)..(0,34)`，`SelectDay` 为 `(3,42)..(3,44)` 和 `(3,46)..(3,48)`，修复后显式清空 | F=7 模块 0 `std.*` 14 调用；T=8 模块 + `std.{bytes,text}` 18 单向调用；L03=0 违例 | L01/L02=0 违例；CT 冻结结果与运行期隔离 |
| **现有证据** | 1451/1457/1459/1461/1464/1467 全绿 | 1458（9/9）、1462（8/8）、1467 V-05。1470（`96cebc6432`）宿主 12/12、`verify-joint` 通过，O-1 关闭 | 1464（18/18）、1441（39/39）、1468 V-01 | 1441/1460/1467 实证 |
| **适用判定** | **必需且已验**（工具与纯文件交接） | **必需待验**（四源诊断与 O-1 已验，跨进程句柄和 UI 采用待验） | **可替代待验**（F/T 已验证边界，尚未服务化替换 `source-query` 消费者） | **可替代待验**（AACE 侧由 `SVC-05` + B4 替代） |
| **当前缺口** | M7 同配置第二生成器未验（归 M7） | 固定容量、句柄跨进程释放与取消待验，§2.3 的 UI 提交未采用 `M5PS/1` | 查询事实/失效与 CT 调度、执行边界待在消费方正式解耦 | 仍耦合 `ace-core` 私有结构；未将 `HostExecPermit` 升至服务界 |
| **责任方** | Frontend / SDK（M6 C2 预演复验） | 1470（诊断）+ B3（句柄）+ B6（UI） | B4（查询/CT/权限解耦） | B4（解耦）+ M8（净仓移除 RACE 消费者） |
| **关闭条件** | C2 换目录离线复建与负控通过 | 维持 1470 四源结果，B3 验句柄与释放，B6 按 `auto-ui` 真实采用提交复验，未交则保留待验 | B4 完成 F/T + 查询 + CT + 执行分层接口与负控验收 | B4 证未授权 CT 外部调用=0、独立重开通过 |

| 字段 | `SVC-05` 受限本地桥与 CT 执行 | `SVC-06` Native 机器发射与 ELF 链接 | `SVC-07` AV 字节码执行与宿主协议 | `SVC-08` Gen1 外部声明准入与原生 FFI |
|---|---|---|---|---|
| **来源键 / 文件与符号** | `CS-16..20, CS-28`：`client.at`、`invoke.at`、`ct_domains_{win,lnx}.at`、`aac-bridge/src/{main,execution}.rs` | `CS-22, CS-27, CS-33`：`crates/native/src/{emit,link_driver,linux_lang}.rs`、`elf_admission.rs` | `CS-23..26`：`av/src/modules/packages.rs`、`av-core/src/{lib,widget_host}.rs`、`lowering` | `CS-30..32, CS-44`：`gen1-worker.rs`、`aac-bridge/src/execution.rs`、`av-core/src/abc_verify.rs`、`foreign_contract.at`、`tests/aac-gen1/examples/m6-foreign-admission.rs` |
| **生产者 → 消费者** | `ace-aac-bridge`（Rust 保留服务）← AACE `invoke_ct` / `gen1-worker` | `ace-native`（Cranelift + LLD，Rust 保留服务）← AAC / `prepare-gen1` | `ace-av-core` / `ace-av`（Rust 保留执行与参考）← AACE 驱动 / CT / 宿主 | 受信宿主 + Gen1 编译器 → `verify_abc_native_foreign`（已验），Bridge / Native 执行待 B1 |
| **阶段与能力** | 编译期对象发射与 CT 执行 / 显式能力集 + 零外部 I/O（CT 域） | 后端代码生成与静态链接 / 显式目标三元组与运行库白名单 | 解释执行与编译期求值 / 显式 `ExecLimits`、`CancelFlag`、宿主能力 | 编译期外部声明准入 + 消费端 ABC 重验，运行期显式外部能力（`foreign.scalar` 等）待 B1 |
| **传输与版本** | `AQ01` / `AR01` 二进制帧（BLAKE3 + JSON 元数据 + ABC，8/64 MiB 上限） | 可重定位 ELF64 + 静态运行库 → 静态 ELF64 | 进程内 `ProgramSnapshot` / `MirModule` / `WidgetHostProvider` | 受控声明页（`AAC1047_FOREIGN_PATH` / `AAC1047_FOREIGN_AUTHORITY`，60,000 字节上限）+ 受检 ABC + 包外 `m6.foreign-approval/1` |
| **ABI / 目标** | `av-value/1`（CT）、`aapcs64/priv-i32-bool-v1`（Native），Spark ARM64 | `aarch64-unknown-linux-gnu` / AAPCS64 | 平台无关字节码 + AAPCS64 动态 FFI（1398/1403/1405） | Spark `aarch64-unknown-linux-gnu`（GNU 动态/静态双证） |
| **借用或转移** | 文件交换原子发布，值传递（无跨进程指针） | 字节流转移，原子发布 + 失败回滚旧 ELF | 帧内借用 + `ForeignView` 引用计数（`p1007_foreign_views`） | 声明字节只读；运行期按 AutoABI（借用视图 / `AceOwnedBuf` 转移） |
| **取消 / 最后释放** | 进程树超时回收（5s 机器 / 10s CT）+ 自建交换文件清理 | 链接超时回收 + 临时对象清理 + 保留旧 ELF | `CancelFlag` + 作用域 LIFO 析构 + `MN-COLL` 零泄漏 | 1469 零执行权限；B1 核进程回收、旧件保真与驻留库记账 |
| **适用后端** | Direct AC（机器对象）+ AV（CT） | Direct AC（Cranelift ARM64） | AV | Gen1（`debug` / `release`）仅编译，普通 Direct AC / AV 为独立对照 |
| **重放命令** | 按 [Gen1 指南 §2](gen1-build-modes.md)导出 `ACE_AAC_COLLECTIONS_LIB` 后运行 `cargo test --offline --locked -p ace-aac-bridge --test spark_hosted --test m5_spark_ct_entry -- --test-threads=1` | [§3.3 双模式](#gen1-replay) + `python3 -B scripts/spark_parity.py language --out "$P/language"` | [§3.3 夹具与三组 AV 对照](#av-replay) | [§3.3 双模式只编译](#gen1-replay)，B1 另验 1093 原生实链 |
| **独立预期** | CT `19+23=42`；单变量篡改域/身份/pin/关联均具名拒 | `debug` 无 rustc/A2R、`release` `opt-level=3`；ELF64 AArch64 零动态依赖 | 1398/1403/1405 标量/聚合/回调全对拍 | 1093 参考值（Gen1 执行待 B1）为 `text_byte_len("A中😀\0")=9`、`""=0`、`c_strlen("hello")=5`；缺权=0 调用 |
| **现有证据** | 1463（10/10）、1467 V-02 | 1412（636/636）、1448、1449、1467 V-02 | 1398/1403/1405/1412/1467 | 普通直接 AC 已通（1412）；**1469（`dcd04b3e9e`）已验通双模式 Gen1 只编译声明准入与受检 ABC**；Spark Gen1 Worker 仍拒 `gen1.foreign`、Bridge 仍拒 `bridge.foreign-domain`（原生发射/链接/运行交 B1） |
| **适用判定** | **必需且已验**（CT 标量路径）；外部与权限扩面归 **必需待验** | **必需且已验**（同步标量/1093）；聚合/异步扩展归 **必需待验** | **必需且已验**（保留受检执行与参考） | **必需待验**（M6 最高优先阻塞 AAC） |
| **当前缺口** | Spark 仍拒 `external_provider`；CT 权限需与运行期 `HostExecPermit` 联合验证 | Gen1 外部对象发射与聚合/回调链接尚未接入 | `WidgetHostProvider` 与非标量全局所有权未统一到 M6 宿主服务 ABI | Worker 与 Bridge 的 Spark 原生链仍拒绝外部请求，须对接已验 ABC，实测发射、链接、执行与保旧。CT 域继续拒绝外部调用 |
| **责任方** | 1469（声明准入）+ B1（原生执行）+ B4（CT 权限） | B1（Gen1 发射）+ B2（聚合/数据）+ B5（异步） | B2（数据交叉核）+ B3（所有权）+ B5（回调） | 1469（P0 首批）→ B1（P0 第二批） |
| **关闭条件** | 1469 + B1 验通显式外部请求且 CT 域未授权外部调用恒=0 | B1 + B2 + B5 全链实跑并保留错机器/旧 ELF 回滚 | B2/B3/B5 交叉核通过；M7 AAV 逐步接管主体逻辑 | 1469 双模式 ABC 准入通过 + B1 真实 9/0/5 与负控全绿 |

### 3.2 双向宿主、异步端口、A2R 桥接与产品钩子（`SVC-09`～`SVC-14`）

| 字段 | `SVC-09` 宿主反向调用、事件与四源诊断 | `SVC-10` 回调、取消与原生异步等待 | `SVC-11` A2R 外部桥与离线 Rust 装配 | `SVC-12` 双向数据与绑定适配（AutoABI） |
|---|---|---|---|---|
| **来源键 / 文件与符号** | `CS-39, CS-40`：`m4-checked-events.rs`、`m5-host-session.rs`、`auto-host-runtime/src/{ace_entry,service_diagnostic}.rs`、`auto-lang-ace-host/src/service_diag_adapter.rs` | `CS-45, CS-46`：`collections-runtime/src/async_port.rs`、`native/src/lower.rs`、`av/tests/{plan1405_callbacks,linux_async}.rs`、`native/examples/m6-async-probe.rs` | `CS-47`：`a2x-rust/src/foreign_bridge.rs`、`a2r-std/src/fs.rs`、`auto-host-runtime/src/a2r_std.rs`、`a2x-worker` | `crates/auto-bindgen/src/{c_auto_import,rust_auto_import}.rs`、`crates/abi/`、`crates/av/examples/prepare_{1398,1403}.rs` |
| **生产者 → 消费者** | 四类诊断源 + Auto 服务 → Rust 宿主（LSP/AGE/组件/进程内宿主） | C/Rust 外部回调与 POSIX/原生端口 ↔ AV / Direct AC / A2R | `ace-a2x-rust` 生成代码 + `a2r-std` → 离线 Rust 工程（AA2R 恢复链） | AutoABI 生成绑定/显式适配器 ↔ AV / Direct AC / A2R |
| **阶段与能力** | 编辑/运行期；**检查不授予执行权**（需匹配 `HostExecPermit`） | 运行期 / `foreign.storable-callback`、`foreign.async` | 转译与离线构建期 / `foreign.*` | 编译期绑定生成 + 运行期跨界封送 / `foreign.{scalar,unsafe-raw-ptr,...}` |
| **传输与版本** | `M4PC/1`、`M5PS/1`、`M4CE/1` 保持兼容。1470 中立值 `auto.service-diagnostic/1` 已交，进程内 ABI 与不透明句柄待 B3 | `ace_async_port_*`（256 槽）、`CallbackLeaseRegistry`、POSIX `pthread`/condvar | 生成 Rust 源码 + `Cargo.lock` + 显式原生库 | C ABI / AAPCS64（寄存器、HFA、sret、`AceOwnedBuf`、`TypedSlice`） |
| **ABI / 目标** | 版本化数据值（不暴露 Rust 枚举布局），Spark ARM64 | AAPCS64 + POSIX（Spark Linux ARM64） | Rust + C ABI（Spark ARM64） | AAPCS64（Spark 本机；SysV/Win64 归 M8.5） |
| **借用或转移** | 1470 纯值复制；B3 定义非标量 owned 全局、外来视图、复制回退与借用 | `CancelFlag` 与完成上下文活到外部最后访问；禁止异步借用指针 | `OwnedStr`/`OwnedBytes` 转移；`&mut [T]` shadow 回滚；`TypedHandle` 现退化 `i64` | 区分只读借用视图、所有权转移、可变回写与失败原子回滚 |
| **取消 / 最后释放** | 错代/取消/迟到不清空不派发；末次持有释放恰好一次 | `Registered→Cancelled→Released→LateDropped`；调用租约清零、驻留库按策略记账 | 进程退出释放；`TypedHandle` 缺 RAII `Drop`（L-05）；`Condvar::wait` 无限等（L-06） | panic 隔离、失败分支跳过写回并触发 `drop` 零泄漏 |
| **适用后端** | Rust 宿主适配已验，进程内反向调用待 B3 | AV（已验 POSIX）、Direct AC（1471 已定位，`D-1405-01` OPEN）、A2R（缺 L-04/06） | A2R（AA2R 恢复链） | AV / Direct AC / A2R 三端交叉对照 |
| **重放命令** | [§3.3 四源与关联](#host-replay)，进程内用例待 B3 | [§3.3 AV 与 1471 探针](#av-replay) | `python3 -B scripts/spark_parity.py language --out "$P/language"`（A2R 腿）+ C2 换目录离线复建 | B2：`prepare_1398` + `prepare_1403` + 直接 Rust / C / Auto 交叉 suite |
| **独立预期** | 六种 `AceOutcome` 与四源字段无损；篡改内层 request 过传输后被关联拦截 | C↔Rust 与 AV `6.5/63/45`；旧 A `999` 不顶替 B `44`；端口 256 空闲；1471 定位 AC 首败。B5 须另验真实等待和返回 `45` | 同源 670/670 通过；换目录离线无网可建可跑；缺件/换版具名失败 | 混合整浮点、HFA、间接返回、UTF-8、空值、Option/Result、批量传输三端同值 |
| **现有证据** | 1462（8/8）；**1470（`96cebc6432`）已交付中立 `auto.service-diagnostic/1` v1、四源投影与 O-1 发布前关联核验（`service_diagnostic` 4/4、`auto-lang-ace-host` 12/12+3/3、`m5-host-session` 12/12、`verify-joint` OK）**；进程内反向调用与非标量全局所有权留 B3 | 1405 AV 通过；**1471（`dadc14b76c`）已交付 `m6-async-probe` 并实链定位 Direct AC 三层阻断（Layer-1 `mn_coll_init_hosted`、Layer-2A `ace_foreign_fail`、Layer-2B 10 处 `async_port::posix` 符号）+ 孤立门闩对照，`D-1405-01` 保持 OPEN** | 1412 A2R 670/670；`foreign_bridge.rs::structured_i32` 已支持非异步 `ResultI32` | 1398/1403 AV 通过；Direct AC 聚合与三端统一批次尚缺 |
| **适用判定** | **必需待验**（诊断与请求关联已验；所有权与进程内反向调用待 B3） | **必需待验**（阻塞 B5 与异步消费者） | **必需待验**（阻塞 M7 AA2R 离线恢复预演） | **必需待验**（阻塞 AAC/AAV/AA2R 统一数据交换） |
| **当前缺口** | 缺进程内反向调用与非标量全局所有权（交 B3）；`HostExecPermit` 服务边界交 B4 | Direct AC 零 CRT 无 pthread 宿主实链路线未定；A2R 缺 `GeneralCallback`/取消 | L-04（`GeneralCallback`）、L-05（`TypedHandle` RAII + `Option`）、L-06（无限等） | 缺公开方法/具体实例适配、panic 隔离、批传输与三端统一回归 |
| **责任方** | 1470（诊断）+ B3（所有权/反向调用）+ B4（许可） | 1471（已交探针与路径比较）→ B5（选路、原生等待与回调） | B2/B5（按需补 L-04～06）+ C2（离线自举预演） | B2（绑定与数据） |
| **关闭条件** | 1470 + B3 + B4 全部正反例与 1338 内存反例通过 | B5 选路并实链验等待、超时、取消、迟到及资源归零。独立宿主须过同验收，不能据此关闭 Direct AC 债务 | C2 离线换目录复建+删依赖负控通过，按 M7 需求收口 L-04～06 | B2 重建 1398/1403 并过 AV/AC/A2R 三端交叉验收 |

| 字段 | `SVC-13` 实现选择与产品运行钩子 | `SVC-14` 外仓宿主采用（UI / Parser / Man / ROS2） |
|---|---|---|
| **来源键 / 文件与符号** | `CS-34..37, CS-43`：`ace_impl.rs`、`auto-ace-session`、`auto-playground`、`inventory::collect!(UiCompatInstaller)`、`load_backend_cdylib` | `auto-ui@054fe4b4`（`auto-lsp`/`age-ace-session`/`auto-ui-tools`）、`auto-parser@1f0973b4`、`auto-man@030d9563`、`crates/abi/rustside/ros2_humble.rs` |
| **生产者 → 消费者** | `auto-host-runtime` 中立门面 ↔ `auto-lang-ace-host`、`auto-ui-runtime`、`auto-ui-tools`、`auto-man` | 语言仓服务（`M5PS/1`/`M4CE/1`/诊断/句柄/视图）→ 外仓实际宿主 |
| **阶段与能力** | 启动期实现选择与动态注册 / 无隐式回退 | 产品编辑/运行/离线插件消费 |
| **传输与版本** | `--ace-impl=rust\|auto` + `AUTO_ACE_IMPL` + 链接期 `inventory` + 动态库 `cdylib` | `M4PC/1`、`M4CE/1`（已采）；`M5PS/1`（`auto-ui` 待 B6 另案采纳） |
| **ABI / 目标** | Rust 进程内 + C ABI（`cdylib`），Spark ARM64 | 跨进程帧 / 离线文件 / AV `ForeignView`（ROS2 实板归专项，M6 仅验既有视图） |
| **借用或转移** | 身份按值透传；`cdylib` 进程期驻留 | 快照字节按值；视图引用计数 |
| **取消 / 最后释放** | 按隔离键分区缓存，跨实现/跨代拒绝 | 会话关闭释放；外仓不阻塞语言仓无依赖项 |
| **适用后端** | 正交于 AV / Direct AC / A2R | 显式 AACE + 默认 RACE 双重放 |
| **重放命令** | 预建 `m5-ace-impl`、`m4-project-check` 和普通前端包，设置 `M5_ACE_IMPL_BIN`、`M5_AACE_TOOL`、`M5_AACE_FRONTEND`、`M5_ACE_IMPL_SCRATCH="$P/impl"` 后导出并运行 `cargo test --offline --locked -p auto-lang-ace-host --lib --test m5_ace_impl --example m5-ace-impl -- --test-threads=1` | B6：外仓独立计划验证 + 语言仓按采用提交复验；C2：`p1007_foreign_views` + `m5-dialect-rebuild` |
| **独立预期** | 默认 RACE 零 AACE 启动；显式 AACE 零 RACE 启动；错轴/伪造子进程拒 | `auto-ui` 接入后 `M5PS/1` 与默认 RACE 均全绿；Parser 离线插件无运行期跨语言边 |
| **现有证据** | 1460（16/16）、1467 V-03；本案查实 `CS-36`/`CS-37` 外仓调用方 | 1467 V-04/V-05；本案确认 `auto-ui` `M5PS/1` 尚未采纳 |
| **适用判定** | `CS-43` **必需且已验**；`CS-34..37` **待判**（产品线实存调用，归 M8/M8.5） | `auto-ui` **必需待验（外仓独立排期）**；`auto-parser` 运行期 FFI **不适用**（仅离线文件交接，重开条件：若引入运行期动态插件）；ROS2 实板 **不适用**（M6 仅复放既有视图） |
| **当前缺口** | 产品 CLI 未接线（归 M8.5）；`CS-36`/`CS-37` 需随 UI 迁移评估 | §2.3 的 `auto-ui` 提交尚无 `M5PS/1` 与 1470 诊断值采用证据 |
| **责任方** | M8/M8.5 产品双轨负责人 | `auto-ui` 仓负责人（B6 独立维护计划与签收）+ 语言仓 C2/C3 复验 |
| **关闭条件** | M8.5-E 完成产品默认切换与双轨验收 | B6 外仓提交采用并由语言仓 C3 按实际提交复验（未交则受影响采用行保持待验，不代签） |

### 3.3 首批证据重放（Spark Linux ARM64）

在当前计划专树根执行，`P` 指向本案独立材料目录 `$HOME/autostack/plan-artifacts/plan-<NNN>`。先运行 `mkdir -p "$P/tmp"` 并 `export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp"`。按需重建对应组的工具与输入，引用旧计划时沿用本次 `P`。缺准备、空集合或仅通过对照均不能算候选通过。

<a id="gen1-replay"></a>
**SVC-06 / SVC-08 · 双模式只编译与既有 Worker 对照**

按 [Gen1 指南 §2～3](gen1-build-modes.md)预制同级 `$P/debug`、`$P/release`，按 [1469 §6](../plans/archive/1469-m6-aace-gen1-foreign-admission.md)准备 ARM64 工具、1093 五键 `$P/ref/providers` 和包外 `$P/approved.json`。使用下列循环重放，`spark_gen1` 必须显式开启 `spark-integration`。1469 在两模式各验准入 5/5、现有集成 5/5。外部函数返回值另由 B1 核验。

```bash
set -e
export M6_PROVIDER_ROOT="$P/ref/providers" M6_PROVIDER_APPROVAL="$P/approved.json"
for mode in debug release; do
  export ACE_GEN1_MODE="$mode" AAC1053_GEN1_DIR="$P/$mode"
  cargo test --offline --locked -p ace-aac-gen1-conformance --example m6-foreign-admission -- --test-threads=1
  cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 -- --test-threads=1
done
```

<a id="host-replay"></a>
**SVC-02 / SVC-09 · 四源诊断与宿主关联**

按 [1470 §6](../plans/archive/1470-m6-aace-service-diagnostics.md)构建 CLI，制备普通、组件两档单次与持有包以及同版事件身份，导出 `M4PC_*`、`M5PS_TOOL`、`M5PS_FRONTEND`、`M5PS_COMPONENT_FRONTEND`、`M4CE_TOOL`、`M4CE_GEN1`、`M4CE_IDENTITY`。检查 `verify-joint` 的 `m5ps_executed=3`、`m4ce_calls=3`、`final_stats` 全零。该入口仍有子进程。

```bash
set -e
cargo test --offline --locked -p auto-host-runtime --lib service_diagnostic
cargo test --offline --locked -p auto-lang-ace-host --lib --test m5_ace_impl
cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --example m5-project-session --example m5-host-session -- --test-threads=4
target/debug/examples/m5-host-session verify-joint
```

<a id="av-replay"></a>
**SVC-07 / SVC-10 · AV 夹具与原生异步探针**

按 [1398 / 1405](../specs/auto-abi/linux-dynamic-scalar-provider.md) 和 [1403](../specs/auto-abi/linux-aggregate.md) 分别制备新目录。AV 测试需要 `test-toolchain`。Direct AC 探针还需按 [1471 报告](../reports/plan-1471.md)预建 ARM64 三库并导出 `ACE_LINUX_ELF_LINKER`。

```bash
set -e
export AV_SCALAR_FIXTURES="$P/scalars" AV_AGG_FIXTURES="$P/aggregates" AV_CALLBACK_FIXTURES="$P/callbacks" RUST_MIN_STACK=16777216
cargo build --offline --locked -p ace-av --example prepare_1398 --example prepare_1403 --example prepare_1405
target/debug/examples/prepare_1398 "$AV_SCALAR_FIXTURES" aarch64-unknown-linux-gnu
target/debug/examples/prepare_1403 "$AV_AGG_FIXTURES" aarch64-unknown-linux-gnu
target/debug/examples/prepare_1405 "$AV_CALLBACK_FIXTURES" aarch64-unknown-linux-gnu
cargo test --offline --locked -p ace-av --features test-toolchain --test plan1398_dynamic_scalar --test plan1403_aggregate --test plan1405_callbacks --test linux_async -- --test-threads=1
cargo build --offline --locked -p ace-native --example m6-async-probe
target/debug/examples/m6-async-probe prepare --root "$P/static"
target/debug/examples/m6-async-probe run --root "$P/static" --out "$P/run"
```

1471 的 AV 回调 6/6、端口 1/1。探针成功表示重现 Direct AC 三层阻断并通过孤立 POSIX 对照。对照的 `45`、延迟 `999`、双完成只收 `42`、新槽 `44` 和 `free_final=256` 不能计作 Direct AC 成绩。

---

## 4. 差距关联（L-01～L-08、D-1405-01、1462 五项）与 M7 三组件阻断矩阵（AC-02）

### 4.1 历史差距与当前代码实盘核对

| 历史条目 | 代码与归档证据（截至 `master@280aa28c7e`） | M6 归属与批次 | 需证明 / 关闭条件 |
|---|---|---|---|
| **L-01**（AV 动态标量） | Spark AAPCS64 已实测（1398），SysV/Win64 归 M8.5 | B2 复验 | 重建 `prepare_1398` 并在 M6 服务样本中同源复核 |
| **L-02**（按值聚合与 HFA） | Spark AV 已实测（1403），Direct AC ARM64 静态聚合与三端交叉未统一 | B2 | 重建 `prepare_1403`，Direct Rust / C / Auto 交叉核 HFA、间接返回与回滚 |
| **L-03**（Linux 回调与 POSIX 端口） | Spark AV POSIX 已实测（1405）；Direct AC 静态链由 `D-1405-01` 跟踪 | 1471 + B5 | 1471 已定位 Direct AC 实链首败，B5 选路并验实链与资源清零 |
| **L-04**（A2R/A2C `GeneralCallback`） | **PLAN-1480 实盘维持 OPEN**：`crates/a2x-rust/src/foreign_bridge.rs` 具名拒绝 `a2r.foreign-unsupported`（显式标明 `GeneralCallback (L-04)`），全仓调用图证实当前 AA2R/1474 消费方为 `0` | B5 已核定（保留具名边界） | 责任方 AA2R 桥负责人；重开条件：M7/AA2R 出现经准入消费 `GeneralCallback` 的服务时按同终态合同补齐 |
| **L-05**（A2R/A2C `TypedHandle` RAII 与 `Result`/`Option`） | **PLAN-1474（`10e95cdebc`/`91f21aad73`）已交付 A2R 同步形态**：`ResultI32`、同步 `Option`（含 `Option<TypedHandle>`）与名义非 `Clone`/`Copy` RAII `A2xHandle_<Name>` 经真实生成调用方验证（`created=drops=6, live=0`）；A2C 保持原状态不代签 | B2（A2R 同步已闭环） / B5（异步按需） | A2R 同步形态已闭环；A2R 异步与 A2C 留具名边界 |
| **L-06**（语言级异步取消与有限超时） | **PLAN-1480（`bdec3969da`/`fba6c5de99`）已交付 Spark ARM64 AV/Direct AC/A2R 三端**：`CancelScope` 单调截止、父子继承、兄弟隔离、提交前零外调与在途取消全绿；A2C 与多异步 `select`/调度器保留 OPEN | B5（三端已闭环；A2C/`select` 留档） | A2C 有限等待与多异步 `select` 归后续专项 |
| **L-07**（大型 C/Rust 生态扩面） | `ResourceSig` 16 槽、`union`/位域/泛型等未覆盖 | **不适用（M6 范围外）** | 调用图显示 M7 自举服务均可用显式适配层表达；重开条件：后续消费 Vulkan/复杂 crates.io 时另案 |
| **L-08**（大缓冲真零拷贝与 pinned 异步） | `TypedSlice` 仍分配拷贝；AV `ForeignView` 已有 4 MiB 零拷贝只读视图（`p1007_foreign_views`） | B3 / C1 量化 | M6 优先按批次/只读视图降低复制并在 C1 量化复制字节，不承诺通用 pinned 协议 |
| **D-1405-01**（Direct AC 异步端口链接） | **CLOSED（2026-12-26，PLAN-1479 `240ef02597` + PLAN-1480 `bdec3969da`/`fba6c5de99`，独立复审核准 `0c1a11c8fb`）**：同版 Spark ARM64 零 CRT 静态 ELF 实链全绿（`45`/`50`/`7`、门闩 `256->255->999->256`、`--scope-cases` 8/8、全负控保旧恢复） | 1479+1480 已闭环关闭 | 已由独立复审正式关闭；`L-04` 与 `L-06`（A2C/`select`）独立保持登记 |
| **1462 五项缺口** | ① 私有布局/非标量所有权 → B3；② 四源诊断+O-1 关联 → **1470 已交付（`96cebc6432`）**；③ 固定容量表与跨进程句柄/取消 → B3/B5；④ `HostExecPermit` 服务边界与进程内反向调用 → B3/B4；⑤ `auto-ui` 未采纳 `M5PS/1` → B6 | 1470（已交付）+ B3 + B4 + B5 + B6 | 逐项在对应案实测，外仓采用不代签 |

### 4.2 M7 三组件（AAC、AAV、AA2R）逐项领取与阻断视图

| M7 消费者 | 必需且已验（现可领取） | 必需待验（当前阻塞 M7 迁移） | 可替代待验 / 待判 |
|---|---|---|---|
| **AAC**（原生编译器自举） | `SVC-01`（离线前端包）、`SVC-03`（1477 F/T 与中立查询服务分层）、`SVC-04`（1478 CT 五阶段现行授权与冻结重验）、`SVC-05`（Spark CT 标量桥+1478 零外调隔离）、`SVC-06`（同步+1479 零 CRT 异步 ARM64 ELF 发射）、`SVC-08`（1469+1472 Gen1 原生执行 1093 `9`/`0`/`5`）、**`SVC-10`**（1479 零 CRT 异步端口 + **1480 `CancelScope` 有限等待/取消，`D-1405-01` 已关闭**）、`SVC-12`（1473 同步标量/聚合 + 1474 确定性生成绑定/三端批量/回滚/panic 隔离） | **无（B 批全部必需服务已齐备，待 C1～C3 联合收口）** | 无 |
| **AAV**（字节码执行器自举） | `SVC-02`（1475 中立 `M5PS/1` 共享客户端与句柄生命期）、`SVC-04`/`SVC-05`（1478 `HostExecPermit` 服务边界与未授权 CT=0 隔离）、`SVC-07`（AV 执行核与 AAPCS64 动态 FFI 1398/1403/1405/1473/1474）、`SVC-09`（1470 四源诊断+1475 句柄+1478 许可+1476 进程内零子进程派发与非标量 `Str` 全局所有权/1338 负控/W4 零残留）、**`SVC-10`**（**1480 回调租约锁外重入/64 槽防复用/CT 拦截/语言级取消全绿**） | **无（B 批全部必需服务已齐备，待 C1～C3 联合收口）** | `SVC-14`（B6 `auto-ui` **3/3 已合入 `auto-ui/master@7628a783`**：UI-294 LSP、UI-295 AGE、UI-296 组件，交 C2/C3 跨仓复验） |
| **AA2R**（Rust 转译器与离线恢复） | `SVC-01`（离线锁与生成前端）、`SVC-12`（1473+1474 确定性绑定、具体类型适配与三端批量/回滚）、**`SVC-11`**（1412 A2R 670/670、`a2r-std` 运行库、1474 同步 `ResultI32`/`Option`/RAII `TypedHandle` 1× 析构、1480 `a2x_async_bridge` 单调截止/在途取消与 L-04 具名边界 + **1494 C2 换目录离线 Rust 工程无网重建、删依赖/换版本/断服务负控与恢复全绿**） | **无（全部必需服务与 C2 离线预演已齐备，待 C1/C3 收口）** | `SVC-13`（`CS-34..37` RACE 产品钩子归 M8/M8.5） |

### 4.3 M6 第二批（B1～B6）与第三批（C1～C3）依赖排程

- **首批四案对齐**：`1468`（本清单）冻结服务键、样本键与成本输入；`1469` 对齐 `SVC-08`（1093 五键）；`1470` 对齐 `SVC-09`（四源诊断与 `SelectDay`/双文件）；`1471` 对齐 `SVC-10`（1405 `cb_c::twice` 与 `D-1405-01`）。
- **第二批**　见[逐案依赖与签收条件](../design/strategy/v06-m6-delivery-roadmap.md#services)。**B1 1472（SVC-05/06/08）已归档**（`cdd9868cdf`/`1c892d8c3b`）。B2 1473→1474（SVC-06/07/11/12）、B3 1475→1476（SVC-02/07/09）、B4 1477→1478（SVC-03/04/05/09）、B5 1479→1480（SVC-10/11）和 B6 UI-294～296（SVC-14）按序推进。
- **关键交接**　1478 先接 1472、1475 和 1477，再交 1476。1479 等 1472、1473 和 1475，1480 汇合 1474、1476、1478 和 1479。LSP 接 1475，组件另接 1478，AGE 还需 1476。各宿主按实际采用提交签收。
- **第三批（3/3 已全部归档）**：`C1` [PLAN-1493](../reports/plan-1493.md)（[m6-workload-cost-comparison.md](m6-workload-cost-comparison.md)）· `C2` [PLAN-1494](../reports/plan-1494.md)（换目录离线自举预演）· `C3` [PLAN-1495](../reports/plan-1495.md)（Spark 联合冻结与 [统一 M6 服务签收清单](m6-service-signoff-checklist.md)，本地附注标签 `v0.6-M6`，AAC/AAV/AA2R 全部必需服务正式放行 M7）。

---

## 5. 四类成本对照样本与预算依据（AC-03）

> **声明**：本节冻结可重放输入、结果判据、量测维度与预算来源/待决门槛。**C1 实测结果已由 `PLAN-1493`（`3afb522a7b` / 独立复审 `eb4312d284`）完成落盘**，完整同工作量先核等价再比成本的数据、两次独立实跑对照与 22 项诚实预算判定（5 `MET`、8 `SUGGESTED_PENDING_CONFIRMATION`、9 `OVER_BUDGET`，0 翻转）见 [m6-workload-cost-comparison.md](m6-workload-cost-comparison.md) 与 [PLAN-1493 报告](../reports/plan-1493.md)。所有正式压力/规模门禁仍遵循 `cargo t ace-perf` 独立安排，超预算项如实标注不改门槛。

### 5.1 冻结输入摘要（`master@94d10faf0e`）

| 样本键 | 类别 | 冻结输入文件与 SHA-256 / 规模 | 批次与循环次数 | 独立结果判据（可区分错误结果） |
|---|---|---|---|---|
| **`W1-LARGE-EMIT`** | 大模块发射 | `semantic_modules()` 66 输入 / 94 装配模块 + `tests/aac-syntax/semantic_driver.at`（`2879e77c…`）、`aac/semantics/semantic_tree.at`（`461a2b7c…`）、`aac/hir/core_hir.at`（`8ef6a01d…`）、`aac/mir/lower_base.at`（`e948c923…`）；另附 `crates/native/tests/typed_entry_tier.rs` 增量单函数体编辑夹具（20 样本） | 冷建 3 轮 + 暖重开 5 轮；编译样本 1 例与 5 例小批；增量单元 20 样本 | 生成的 ELF 为合法 ELF64 AArch64（零动态依赖）；用其编译 `14/257/43/17` 所得报告、ABC 与 AV 返回值逐字节匹配独立预期；`missing_name` 精确报 `bind.unresolved 0 23..35`（篡改 1 处位置或返回值须判失败） |
| **`W2-COMPILE-CACHE`** | 工程冷暖编译与缓存 | `tests/aac-syntax/examples/m5-frontend-cache-driver.at`（`aacde4ce…`）+ `aac/store/frontend_cache.at`（`a4cec6a8…`）+ 冻结 `aac`/`auto-plain` 九模块包；另关联 `tests/conformance/tests/host/turnaround.rs` 的 `gen796-1mi/v1` 1 MiB 参考模块局部函数体编辑 | 冷建 1 次 + 独立进程暖命中 10 次 + 单文件编辑失效 5 次；`turnaround` 30 样本 | 暖命中仅在六轴+源码摘要全匹配时 `hit=true` 且 CST/AST 与冷建逐字节一致；改变源码/配置/文法任一轴必 `hit=false` 并重新冷建出新结果 |
| **`W3-GRAPHICS-BATCH`** | 图形帧批量提交 | 语言仓 `crates/av/tests/cases/plan981_age_package_av.rs`（`76ad2151…`）多实例 AGE 组件场景 + `crates/av/tests/cases/ffi_frame_1219.rs`（`e4c09fbe…`）`std.ffi_frame` 批量视图/句柄边界；外仓对照 `auto-ui@054fe4b4:crates/age-ace-session/src/age_session_core.rs`（blob `6c8027e7…`）与 `autographics-auto-driver` 35-tick 帧批次 | 每批 35 ticks（或 60 帧 × 多实例事件批），重复 5 轮 | 每帧每个实例的可见状态值、渲染文本切片与 `WidgetViewItem` 树完全匹配独立算术/状态机 oracle；越界/过期句柄批次原子拒绝且不污染上一已接受帧 |
| **`W4-LONG-HOST`** | 长期宿主会话 | `aac/driver/check_session.at`（`d6928b09…`）+ `aac/driver/project_session.at`（`4431c2a0…`）+ `tests/aac-syntax/examples/m5-host-session/fixtures/{ordinary,panel,selectday}/*`（`selectday/good.at` `d3b9c89f…`、`selectday/bad_swapped.at` `9bf77b92…`、`panel/gen1_good.at` `b0ca2e99…`、`gen2_bad_swapped.at` `2a270474…`、`gen3_repaired.at` `042d60d9…`） | 单长驻会话连续 30 轮 `good → bad → repaired` + 并发持有/取消/迟到注入 + 关闭清理 | 双文件 `util.at` 的 UTF-16 区间为 `(0,28)..(0,34)`，`SelectDay` 的两个区间为 `(3,42)..(3,44)` 和 `(3,46)..(3,48)`，修复后显式清空；错请求/迟到/取消保旧且零未授权派发；末次 `release` 后 `live_results == 0 && live_holds == 0 && live_bytes == 0` |

### 5.2 对照后端、量测维度、预算来源与最小正控现状

| 样本键 | 直接 Rust 对照与适用后端 | 必录计时区段与资源计数 | 既有预算来源 或 待确认上界（正式比较前确定） | 最小正控现状与阻断/恢复命令 |
|---|---|---|---|---|
| **`W1-LARGE-EMIT`** | 直接 Rust：Gen0 A2R 基线（`prepare-gen1-baseline`）与 `ace-native` 直接调用；适用后端：Direct AC（`debug` Cranelift）、A2R（`release` `opt-level=3`）；AV 不适用整编译器静态发射 | `check / lowering / units_admit / emit / link` 分段 ms、调用次数、总复制字节、ELF 体积、峰值 RSS、临时文件归零 | **既有基线（1447/1448/1449 实测）**：无变重开 **≤1s**（已达标，实测 `0.16–0.25s`）；`debug` 冷建目标 ≤20s（实测 `17.2–22.1s`）、单模块编辑目标 5–10s（未达）。**建议 C1 上界（待性能负责人确认）**：M6 引入外部声明/适配层后，纯同步发射较 1449 基线回归 ≤15% 且无变命中保持 ≤1s | **最小正控可运行**：`tests/aac-gen1/src/bin/probe-native-compile.rs` 与 `prepare-gen1 --mode debug\|release`（1467 V-02 已实跑 `17.226s`/`72.333s`）。1469 已验外部声明与 ABC，见[双模式重放](#gen1-replay)。含外部 FFI 的大模块发射仍待 **B1**，普通 `spark_gen1` 不覆盖该项 |
| **`W2-COMPILE-CACHE`** | 直接 Rust：`ace-source-query` 进程内查询；适用后端：AV（`m5-frontend-cache`）、A2R（编译驱动）；Direct AC 待 B4 接查询服务 | `prepare / cache_read_validate / parse / infer / publish` 分段 ms、缓存命中率、序列化复制字节、峰值 RSS、`ManagedStore` 存活页数 | **既有预算**：`turnaround.rs` 1 MiB IPC 编辑会话 **P90 ≤ 2000ms**（`tests/conformance/tests/host/turnaround.rs:274`）；`typed_entry_tier.rs` **P90 ≤ 2000ms**（`:1008`）。**建议 C1 上界（待性能负责人确认）**：AACE `ac1444-cst/v1` 独立进程暖命中 P90 ≤ 250ms、冷暖比 ≥ 5× | **最小正控可运行**：`tests/aac-syntax/examples/m5-frontend-cache.rs`（1467 V-01 实测 23/23 PASS，`16.512s`）；`ace-source-query` 侧与 AACE 进程内对照待 **B3 + B4** 解除阻断。预建 `m5-frontend-cache`，对 `auto`、`auto-plain` 两档分别运行 `target/debug/examples/m5-frontend-cache prepare --config "$config"`，再运行 `cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --example m5-frontend-cache` |
| **`W3-GRAPHICS-BATCH`** | 直接 Rust：`ace-av::age_package` 与 `age-ace-session` 直接调用；适用后端：AV（现可跑）、Direct AC & A2R（待 B2/B3 批量 ABI 与 B6 宿主接入） | 帧批准备、跨界调用次数/帧、批大小、延迟 P50/P90/max、每帧复制字节、GPU/句柄峰值存活数、退出释放余额 | **既有预算（`auto-ui` `autographics-auto-driver`）**：单帧节奏 **16ms**（60 fps）、VM/输出 pump 预算 **8ms**（`viewport-spec-delta.md`）。**建议 C1 上界（待性能负责人与 UI 负责人确认）**：单帧跨界批调用 ≤ 4 次（禁止逐字节/逐图元调用）、批提交 P90 ≤ 4ms、帧间存活对象漂移 = 0 | **语言仓最小正控已实跑通过**：`cargo test --offline --locked -p ace-av --test conformance plan981_age_package_av::age_package_forwarded_empty_list_remains_writable_widget_state`（**1/1 PASS，测试 0.10s / 暖墙钟 0.265s**）。Direct AC / AACE 进程内帧批次与 `auto-ui` `M5PS/1` 帧宿主仍受 **B2 + B3 + B6** 阻断；恢复命令：先完成 B2/B3 批量 ABI 与 B6 `age-ace-session` 接入，再于 Spark 重放 `plan981` + `autographics-auto-driver` |
| **`W4-LONG-HOST`** | 直接 Rust：进程内 `ace-session-host`；适用后端：AV（`M5PS/1` 长驻会话 + `M4CE/1`）、Direct AC/进程内 Auto 服务（待 B3） | 会话打开、单次增量提交/完成、持有/读取、取消/恢复、关闭清理 ms；进程数、峰值 RSS、句柄/诊断/字节最终存活量 | **既有基线（1462 实测）**：单次 `M4PC/1` 每轮 `7.70–8.11s`（UI-292），`M5PS/1` 同会话连续多轮 `0.505s`。**建议 C1 上界（待性能负责人确认）**：长驻会话 30 轮连续编辑 P90 ≤ 150ms/轮（进程内 B3 目标 ≤ 30ms/轮）、30 轮后 RSS 增长 ≤ 5% 且关闭后会话/结果/持有/字节计数严格归 0 | **最小正控可运行**：`m5-project-session`（1467 V-05 9/9，`8.280s`）与 `m5-host-session verify-joint`（`7.103s`，`final_stats` 全归零）。**1470 已验四源诊断与发布前关联**，宿主 12/12，联合检查 `7.08s`，终态全零，见[宿主重放](#host-replay)。无子进程对照待 B3，30 轮与成本门槛待 C1 |

---

## 6. 维护规则

1. **来源单点**：`docs/guides/aace-module-dependencies.md` 中的 `aace-call-sites` 继续由 `scripts/aace-module-dependencies.py --check` 逐行验真；后续案若增删或改名调用点，先更新该块并过 `--check`，再同步更新本清单对应 `SVC-*`/`CS-*` 行。
2. **随案维护**：1469、1470、1471 与 B1～B6、C1～C3 在各自交付合入时更新所改变的服务状态行（`必需待验 → 必需且已验` 或具名替代结论）与实测证据提交，不得批量预填通过。
3. **禁止静默降级**：缺证据的条目维持 `必需待验` 或 `待判`，不得因外仓未交或环境未备改记为 `不适用`。
