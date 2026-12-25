# AACE 模块依赖、装配来源与反向依赖检查

[PLAN-1441](../plans/1441-m5-aace-module-dependencies.md) · [AAC 服务边界](../specs/auto-ac/aac-service-boundary.md) · [Design 78](../design/78-v06-aace-and-product-architecture.md#aace-dev)

本页说明怎样在相同提交与选项下回答：某个模块为何进入运行或构建闭包、由谁调用、能否去掉。命令只读分析，不搬 crate。违反既有方向时给出起点、终点、具体路径和失败原因；解析不出或缺少来源的边进入缺口清单，缺口不等于“无依赖”。

## 运行

```bash
# 1. 准备（显式的预测试构建，测试体不编译）
cargo build --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver \
    --bin prepare-m4-profile --example m5-module-inputs
P=~/autostack/plan-artifacts/plan-1441
target/debug/prepare-m4-profile aac "$P/aac"
target/debug/prepare-m4-profile auto-plain "$P/auto-plain"

# 2. 生成并检查；完整图只写材料目录
python3 scripts/aace-module-dependencies.py --assembled "$P/aac" --assembled "$P/auto-plain" \
    --check --graph-out "$P/graph.json"
python3 scripts/test_aace_module_dependencies.py
```

退出码：`0` 无违规无缺口，`1` 有违规或缺口，`2` 用法或准备问题。cargo 自身失败（例如环）按 `1` 计，原报错逐字保留。输出不含时间戳，同一提交两次生成的 stdout 与 `graph.json` 逐字节相同。`--repo` 换根目录后路径仍为仓内相对路径。

## 三张图与连接键

| 图 | 来源 | 保留的条件 | 连接键 |
|---|---|---|---|
| Cargo | `cargo metadata --offline --locked` 的声明与解析边，`cargo tree -p ace-source-cte -e normal` 独立对照 | 依赖类别 normal / build / dev、可选、启用特性、目标 cfg；声明但未启用的项单列 | 包 ID |
| Auto 装配 | `m5-module-inputs` 对真实 `prepare-m4-profile` 输出做既有严格重开，再走真实 AV 绑定（`bind_packages_auto`）；另由独立文本扫描读 `use` | 九模块清单、SHA-256、逐模块导入、函数级实际直接调用 | `app::<模块名>` |
| 调用点 | 本页手工核实的小型清单，由命令逐条对源码核对 | 类别、方向、线、归属、适用范围 | 文件 + 符号字面量 |

根：`auto-host-runtime`、`auto-lang-ace-host`、`ace-source-query`、`ace-source-cte`、`ace-av`、`ace-aac-syntax-conformance`。每个根分别列 normal、build、dev 三类可达的仓内包；只在 dev 类出现、且由根的 dev 边进入的包标为 `test_only`，不计产品运行必需。

## 装配闭包的真实调用

两个配置（`aac`、`auto-plain`）的结论相同。`profile_identity` 在闭包内没有调用者，只被闭包外的入口（各类驱动）读取；`paged`、`semantic_frontend`、`semantic_tree` 两个配置逐字节相同，生成五模块与 `profile_identity` 随配置不同。

| 模块 | 被谁调用（模块级实际直接调用） | 调用谁 | 外部注入 |
|---|---|---|---|
| `paged` | `semantic_frontend`、`semantic_tree` | 自身 | 无导入 |
| `aace_frontend_rt` | `aace_gen_ast`、`aace_gen_lexer`、`aace_gen_parser`、`semantic_frontend` | 自身 | 无导入 |
| `aace_gen_kinds` | `aace_gen_ast`、`aace_gen_parser`、`semantic_frontend` | 自身 | 无导入 |
| `aace_gen_lexer` | `aace_gen_ast`、`aace_gen_parser` | `aace_frontend_rt`、自身 | 无导入 |
| `aace_gen_parser` | `aace_gen_ast` | `aace_frontend_rt`、`aace_gen_kinds`、`aace_gen_lexer`、自身 | 无导入 |
| `aace_gen_ast` | `semantic_frontend` | `aace_frontend_rt`、`aace_gen_kinds`、`aace_gen_lexer`、`aace_gen_parser`、自身 | 无导入 |
| `profile_identity` | 闭包内无；入口经 `use app.profile_identity.*` 读取 | 无 | 无导入 |
| `semantic_frontend` | `semantic_tree` | `paged`、`aace_frontend_rt`、`aace_gen_kinds`、`aace_gen_ast`、自身 | 无导入 |
| `semantic_tree` | 闭包内无；入口经 `use app.semantic_tree.*` 读取 | `paged`、`semantic_frontend`、自身 | `std.bytes`、`std.text` |

Cargo 看不到这一层：`tests/aac-syntax` 只声明 `ace-source-query`、`ace-av`、`ace-av-core`，九个模块之间的边只存在于装配之后。

### 独立装配边界实测（PLAN-1464 · `semantic_frontend` / `semantic_tree`）

在 Spark Linux ARM64 上，`tests/aac-syntax/examples/m5-semantic-modules.rs` 核实了上述装配闭包内的两层最小可运行集合（仅在 `reopen_assembled_profile` 严格重开完整九模块包核准之后，从内存按模块名选取，不替代九模块发布合同，且独立于 PLAN-1457 的 `profile_identity` 单元）：

- **层 F（`semantic_frontend`）**：7 个闭包模块（`paged`、生成五模块、`semantic_frontend`）+ 闭包外驱动（仅导 `app.paged`、`app.semantic_frontend`），**0 个外部 `std.*` 依赖**，不含 `semantic_tree` 与 `profile_identity`。`aac` 与 `auto-plain` 实测均为 14 条跨模块直接调用（`semantic_frontend` 直接调用 `paged`、`aace_frontend_rt`、`aace_gen_kinds`、`aace_gen_ast`，经 `aace_gen_ast` 间接调用 `aace_gen_parser`；入口可达符号 `aac=1915` / `auto-plain=1285`）。
- **层 T（`semantic_tree`）**：在层 F 上加入 `semantic_tree`（共 8 个闭包模块）+ 闭包外驱动（仅导 `app.paged`、`app.semantic_tree`），显式注入 `std.bytes` 与 `std.text`；不含 `profile_identity`。两档实测均为 18 条跨模块直接调用，严格单向 `semantic_tree -> semantic_frontend`（入口可达符号 `aac=1828` / `auto-plain=1238`）。
- **验证入口与反例**：`target/debug/examples/m5-semantic-modules --frontend "$P/aac" --plain "$P/auto-plain"` 与 `cargo test --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --example m5-semantic-modules`（18 例）。删必需模块、隐藏被用符号、插入 `semantic_frontend -> semantic_tree` 反向导入或省略 `std.bytes`/`std.text` 均在依赖检查或绑定器层定位调用者与缺失目标；磁盘删件/篡改/代入手写 `aac/semantics/semantic_frontend.at`/互换配置均在核准前拒绝。见 [PLAN-1464 规范边界](../specs/auto-ac/aac-service-boundary.md#plan-1464-semantic-modules) 与 [交付报告](../reports/plan-1464.md)。

## 调用点清单

下面的清单由命令逐条核对：文件必须在仓内，符号字面量必须仍在该文件中出现。找不到即为过期映射（`callsite.stale`），不会跳过。改动这些入口时同步改本表。

列：类别 | 方向 | 线 | 文件 | 符号 | 归属 | 适用范围。归属取 `参考工具`（仅开发或测试）、`验证依赖`（测试需要）、`运行必需`（产品运行路径）、`待判`（动态注册或归属未在代码中写明，标记待判的调用点在补到实际调用证据前不得标为可移除）。

```aace-call-sites
# 生成
生成 | Rust→Auto | AACE | tests/aac-syntax/src/bin/prepare-m4-profile.rs | publish_assembled_profile( | 参考工具 | 研发线
生成 | Rust→Auto | AACE | tests/aac-syntax/src/bin/prepare-m4-project.rs | compile_package_product_auto( | 参考工具 | 研发线
生成 | Rust→Auto | AACE | tests/aac-syntax/examples/m5-module-inputs.rs | bind_packages_auto( | 参考工具 | 研发线
生成 | Rust→Rust | RACE | crates/source-cte/src/product.rs | pub fn prepare_auto_ct | 运行必需 | 产品线
生成 | Rust→Rust | RACE | crates/a2x-worker/src/bin/a2x-worker.rs | ace_source_cte::product::prepare_auto_ct( | 运行必需 | 产品线
生成 | Rust→Rust | RACE | crates/native/src/driver.rs | ace_source_cte::product::prepare_auto_ct( | 运行必需 | 产品线
生成 | Rust→Rust | RACE | crates/av/src/language_source_worker.rs | ace_source_cte::product::prepare_auto_ct( | 运行必需 | 产品线
生成 | Rust→Rust | 未标注 | crates/auto-lang-ace-host/src/rust_transpile.rs | ace_source_cte::product::prepare_auto_ct( | 运行必需 | 产品线
# 项目检查
项目检查 | Auto→Auto | AACE | aac/driver/project_check.at | fn main() int { | 验证依赖 | 研发线
项目检查 | Auto→Rust | AACE→RACE | aac/driver/project_check.at | use std.env.get | 验证依赖 | 研发线
项目检查 | Rust→Auto | AACE | tests/aac-syntax/examples/m4-project-check.rs | fn admit_payload( | 参考工具 | 研发线
项目检查 | Rust→Auto | AACE | tests/aac-syntax/examples/m4-project-check.rs | const CHECK_DRIVER: &str = include_str! | 参考工具 | 研发线
# 语义查询
语义查询 | Rust→Rust | RACE | crates/source-query/src/modules/packages.rs | pub fn compile_package_product_auto( | 运行必需 | 研发线+产品线
语义查询 | Auto→Auto | AACE | aac/driver/query.at | pub fn frontend_reuse_bound( | 验证依赖 | 研发线
语义查询 | Rust→Auto | AACE | tests/incremental/tests/query.rs | lane::run_str( | 验证依赖 | 研发线
# 编译期调度
编译期调度 | Auto→Rust | AACE→RACE | aac/host/bridge/client.at | pub fn exchange( | 待判 | 研发线
编译期调度 | Auto→Rust | AACE→RACE | aac/host/bridge/client.at | use std.process.spawn5 | 待判 | 研发线
编译期调度 | Auto→Auto | AACE | aac/host/cte-entry/invoke.at | pub fn invoke_ct( | 待判 | 研发线
编译期调度 | Rust→Rust | RACE | crates/aac-bridge/src/main.rs | "--exchange" => { | 待判 | 研发线
编译期调度 | Rust→Rust | RACE | crates/aac-bridge/src/execution.rs | Mode::CompileTime => ct( | 待判 | 研发线
编译期调度 | Rust→Rust | RACE | crates/source-cte/src/service.rs | pub fn execute_ct( | 运行必需 | 产品线
# 执行
执行 | Rust→Auto | AACE | tests/aac-syntax/tests/m4/generated_profiles.rs | m4_native::run_native(tag, files) | 验证依赖 | 研发线
执行 | Rust→Auto | AACE | tests/aac-syntax/tests/m4/frontend.rs | PackageAvTarget::cold(&dir, &product) | 验证依赖 | 研发线
执行 | Rust→Rust | RACE | crates/av/src/modules/packages.rs | pub fn cold( | 运行必需 | 研发线+产品线
执行 | Rust→Rust | RACE | crates/av/src/modules/packages.rs | ace_lowering::lower_checked_auto_language_with_init( | 运行必需 | 研发线+产品线
执行 | Rust→Rust | RACE | crates/av-core/src/lib.rs | execute_program | 运行必需 | 研发线+产品线
执行 | Auto→Auto | AACE | aac/host/host_main.at | fn main() int { | 验证依赖 | 研发线
# 结果准入
结果准入 | Auto→Rust | AACE→RACE | aac/host/bridge/client.at | fn response_outcome_offset( | 待判 | 研发线
结果准入 | Auto→Auto | AACE | aac/source/project_diagnostics.at | pub fn admit_result( | 验证依赖 | 研发线
结果准入 | Rust→Auto | RACE→AACE | crates/aac-bridge/src/execution.rs | verify_abc_native_foreign( | 运行必需 | 研发线+产品线
结果准入 | Rust→Rust | RACE | crates/av-core/src/abc_verify.rs | pub fn verify_abc_native_foreign( | 运行必需 | 研发线+产品线
结果准入 | Rust→Rust | RACE | crates/av-core/src/function_code.rs | pub fn admit_unit( | 运行必需 | 研发线+产品线
结果准入 | Rust→Rust | RACE | crates/av/src/elf_admission.rs | pub fn check_elf_relocatable( | 运行必需 | 研发线+产品线
# 动态注册（Cargo 图不可见）
编译期调度 | Rust→Rust | 未标注 | crates/auto-ace-session/src/lib.rs | pub fn install_ace_session_host( | 待判 | 产品线
编译期调度 | Rust→Rust | 未标注 | crates/auto-playground/src/ace_runtime.rs | install_session_host( | 待判 | 产品线
执行 | Rust→Rust | 未标注 | crates/auto-host-runtime/src/lib.rs | inventory::collect!( | 待判 | 产品线
执行 | Rust→Rust | 未标注 | crates/auto-host-runtime/src/host_runtime/backend_abi.rs | fn load_backend_cdylib | 待判 | 产品线
```

说明：

- Auto 侧跨到 Rust 只有两类：`use std.<模块>.<符号>` 的注入，以及经 `app.client.exchange` 启动 `aac-bridge` 进程。仓内没有 Auto 直接调用 `ace-source-query` 的入口；`aac/driver/query.at` 是在 AV 车道上的决策逻辑，由 `tests/incremental` 与 Rust 参考逐字节对照。
- “实现选择”的透传入口：`main`（由宿主拼装的入口模块）、`project_check`、`client`（`aac/host/bridge/client.at`）。产品侧对应 `install_session_host`，其语义由语言仓按 [ACE 实现选项](../design/78-v06-aace-and-product-architecture.md#ace-impl) 明确，见路线第 4 项。
- `inventory::collect!` 的提交方与 `load_backend_cdylib` 的调用方在本仓均未找到，保持 `待判`。

## 分层规则与违规链

规则取自各 `Cargo.toml` 已写明的方向，对全部依赖类别生效。cargo 1.100.1 下，这四组 crate 之间任何产品类反向边（normal、build、目标专属、经中间包）都会被解析器以 `cyclic package dependency` 拒绝，命令原样转述；唯一能解析的是 dev 类反向边，命令报出带类别的完整路径并以非零退出。

| 规则 | 起点 | 禁止到达 | 出处 |
|---|---|---|---|
| L01 | `ace-source-cte` | `ace-av` | `crates/source-cte/Cargo.toml` 白名单注释 |
| L02 | `ace-source-cte` | `ace-native`、`ace-comptime*` 探针包 | 同上 |
| L03 | `ace-source-query` | `ace-source-cte`、`ace-av`、`ace-native`、`ace-lowering`、`ace-abi`、`ace-a2x-*` | `crates/source-query/Cargo.toml` 方向注释 |
| L04 | `auto-host-runtime` | `auto-lang-ace-host` | `crates/auto-host-runtime/Cargo.toml` 中立门面说明 |

## 所有者、去留理由与替代条件

| 对象 | 所有者 | 去留 | 理由 | 替代或移除条件 | 后续验证 |
|---|---|---|---|---|---|
| `ace-aac-syntax-conformance`（装配工具） | AACE 研发线 | 保留 | 只被 `tests/aac-gen1` 依赖，不是任何产品 crate 的依赖 | 无 | `cargo t ace-aac-frontend`、本命令 |
| `ace-source-cte` | RACE | 保留 | `ace-av`、`ace-native`、`auto-lang-ace-host`、`a2x-worker`、`m2-build`、`a2x-store` 的运行必需依赖 | M6 证明 Auto 侧 CT 服务可替换后，按实际调用逐个迁移 | `case-ace-source-cte-936` |
| `ace-source-query` | RACE | 保留 | 上述消费者加上 `aac-bridge`（dev）的查询入口 | 同上 | `case-ace-source-query-934` |
| `ace-av` 的 dev 依赖（`a2x-*`、`ace-native`、`a2x-worker`、`abi`） | RACE | 保留为测试依赖 | 跨消费者一致性测试住在 AV 侧，`a2x-*` 不得反向依赖执行器 | 无需处理，不计运行必需 | `cargo t ace` |
| `auto-host-runtime` | 产品线 | 保留 | 中立门面，源码中零处引用实现 crate | 无 | L04 |
| `auto-lang-ace-host` | 产品线 | 保留 | 唯一把 `ace-session-host`、`ace-av`、`ace-source-query`、`ace-source-cte` 拉进产品的锚点（`auto-gen`、`auto-playground`） | M8 移除试验按本清单的调用点逐项替换 | `cargo t ace` |
| `profile_identity`（装配模块） | AACE 研发线 | 保留 | 闭包内零调用者，由入口读取身份 | 入口改从 `manifest.json` 取身份后可移出闭包 | 本命令的“被谁调用” |
| `std.bytes`、`std.text` 注入 | AACE 研发线 | 保留 | 只有 `semantic_tree` 使用 | 在 Auto 内实现后去掉 | 文本扫描与绑定导入对照 |

## M5 拆分优先级

1. **`profile_identity`**：无闭包内调用者，依赖最少，先用来验证“从一个有实际调用的模块开始拆分”的流程（[PLAN-1457](../reports/plan-1457.md) 已拆入独立纯 `std` 单元 `tests/aac-syntax/src/m4_profiles/profile_identity.rs`，`m4_profiles.rs` 唯一委托；命令支持 `--identity <config>=<dir>` 核验独立 AV 最小读取、单元源码零反向引用、门面零重复模板与已登记 Rust 调用者）。
2. **`semantic_tree` → `semantic_frontend`**：单向，`semantic_tree` 只多依赖 `std.bytes`、`std.text`，边界清楚（[PLAN-1464](../reports/plan-1464.md) 已实测 F 7 模块零 `std.*` 与 T 8 模块 + `std.bytes`/`std.text` 的独立装配、整包对拍及反向边拒绝）。
3. **生成五模块**：随配置变化，由 `prepare-m4-profile` 装配，拆分前先定命名与来源标识（交 1442 的 SDK 输出）。
4. **`ace-source-query` / `ace-source-cte`**：调用方最多，交 M6 服务接口。

## 适用范围

本页与命令仅在 Spark Linux ARM64 开发、执行、复审与签收，适用研发线 `aace-dev`。Windows、Aunix 与 x64 ELF 只核声明和依赖方向，平台专属项（MSVC/DLL 装载、`cfg(windows)` 边、ELF/COFF 准入的本机重放）交 [M8.5](../design/strategy/v06-m4-m13-platforms.md#m85)。命令对 `cfg(windows)` 等目标条件只记录不执行。
