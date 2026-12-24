# 联合 M5 · 模块化、宿主接口与离线交付

2026-12-24 · r9 · [版本目标](../../roadmap-v0.6.md#joint-m4-m13) · [Design 78](../78-v06-aace-and-product-architecture.md#m4-exit-m5-start) · [模块路线](modularization-and-refactoring-strategy.md) · [AMP 会话](../79-amp-unified-meta-programming.md#amp-m4-m6) · [Spark 范围](v06-m4-m13-platforms.md#m5)

**M5 首批 1441～1444 已归档 4/4，M5 尚未签收。** 前置案 [1439](../../reports/plan-1439.md) 已在研发线以 `aac-grammar-table` 完成独立重建并退役 `generate-grammar.rs`，手写前端仍作对照。后续接入按[第二节](#join)核对输入，正式签收时再复核 [M4 最终交件](v06-m4-delivery-roadmap.md#exit)。

<a id="spark"></a>

## 1. Spark 首批与分工

**交接顺序。** 四案均已在 Spark 复审并合入，最新交付为 1441 的 `aace-dev@eef2784946`。1440 的工程检查已由 UI-289 接入 LSP。1430、1446、1432 及 [1450 事件入口与 1451 同版包](v06-m4-delivery-roadmap.md#remaining)已交。1449、1453、1452 也已依次合入，语言仓当前组合为 `aace-dev@80670887db`。UI-290、291 的真实采用待交，M5 采用时仍须核对 1454 的最终签收组合。解析器仓 [021 r3](../../../../auto-parser/docs/plans/archived/021-aace-frontend-integration-and-m4-m5-parity.md#m4-handoff) 已归档 7/7，含 027 的 `auto-parser@c72274ca` 已由 1451 采用。

**与 [M4 第五批](v06-m4-delivery-roadmap.md#gen1) 的交接。** 1447 缓存 Gen1 编译器预制件，1444 校验前端生成与恢复的身份，分别管理缓存和失效。1449 选择 Gen1 构建模式（`debug` 或 `release`）并记录实际后端，M5 仍单独标识 ACE 实现、宿主与用户目标。四案交付不依赖 1449，正式交接时核对实际采用的构建模式、后端和工具身份。

| 计划与状态 | 可直接使用的输入 | 专属改动与交付判据 | 后续消费者 |
|---|---|---|---|
| [1441 · 模块依赖](../../plans/archive/1441-m5-aace-module-dependencies.md) · 已归档 5/5（`aace-dev@eef2784946`，[复审](../../reviews/plan-1441.md)、[报告](../../reports/plan-1441.md)） | 1438 装配、1439 重建、现有 Cargo 和宿主调用 | 新增 `scripts/aace-module-dependencies.py`、`m5-module-inputs.rs`、测试和说明。实际 Cargo 边、Auto 导入、服务调用分开列，反向边能定位 | M5 拆分和命名、M6 服务接口、M8 移除试验 |
| [1442 · 离线 SDK](../../plans/archive/1442-m5-aace-offline-frontend-sdk.md) · 已归档 5/5 · `59530ad224` | 1438 校验、装配与重开 | `tests/aac-syntax/examples/m5-frontend-sdk.rs` 与标准库模板：外层受信清单、离线构建与真实生成前端解析、拒绝错包/错宿主/错配置、`--version` 旁路预检与回退；20 个 `verify.sh` case。SD-01 写入 `aac-source-frontend.md`。[报告](../../reports/plan-1442.md) · [复审](../../reviews/plan-1442.md) | 方言包、独立宿主和 M8.5 复建（仅 Linux ARM64 研发范围） |
| [1443 · 检查会话](../../plans/archive/1443-m5-aace-check-session.md) · 已归档 5/5 · `80f790677b` | 1431 工程检查与原始诊断行 | 新增 `aac/driver/check_session.at` 与 `editor_diagnostics.rs` 7 例；两会话交错真实结果，核请求代、入口名/快照准入、取消、工具失败、持有/关闭/末次释放、槽复用与容量边界；SD-01 写入 `aac-service-boundary.md`。[报告](../../reports/plan-1443.md) · [复审](../../reviews/plan-1443.md) | 1440 的后续服务化、AGE 与 LSP；M8.5 复核跨端 |
| [1444 · 解析缓存](../../plans/archive/1444-m5-aace-frontend-cache.md) · 已归档 5/5 · `3833e43316` | 1437 恢复策略、1438 真实生成包、已有 Auto 身份及存储 | `aac/store/frontend_cache.at`、增量 `store.rs` 测试与专用示例。独立进程重开，换包错代拒绝且修复后真命中 | SDK、查询与目标切换 |

<a id="base"></a>

**后续开发基面。** 查 [M4 主线合流计划](v06-m4-delivery-roadmap.md#mainline)的实际验收记录。1454 签收通过并归档后才执行 1455。合流生效前或回退后继续使用 `aace-dev`，冻结窗口暂停相关合入。1455 落地复核通过后，M5～M8 后续案仅在 Spark Linux ARM64 从 `master` 分专树，独立复审后合回 `master`。在途案核对基面差额后移交，保留已归档的 1439 和 1441～1444 的原交付记录。M5 仍须独立验收，生产默认 RACE，正式替换归 [M8.5](v06-m4-m13-platforms.md#m85)。

**首批交付基面。** 首批从含 1437、1438、[1440](../../plans/archive/1440-m4-aace-project-check.md) 的 `aace-dev@68a8f25d8` 起步，交接核至 `eef2784946`。沿用 1428 的 `profiles.locked.json` 对应 `auto-parser@8125b5c`，候选包单独验证。后续各案按上段选择起点，保留 1432 的语义实现、语料清单和比较器，核对 M4 后续使用的生成包与缓存差额。需要共改时明确单一负责人，合入前按差额复跑。仅在 Spark 主检出维护计划与取号。

**1441 回填（2026-12-24）。** 交付提交 `aace-dev@eef2784946`（六提交：`ac6d089b64`、`b44fd6ad74`、`9ee9d11c4c`、`290ba150e7`、`e024721bd3`、`eef2784946`）。命令 `python3 scripts/aace-module-dependencies.py --assembled <dir> [--assembled <dir>] --check`，调用点清单与所有者在依赖指南 `docs/guides/aace-module-dependencies.md`（随交付在 `aace-dev`）。

- **已验证的调用者**：`ace-source-cte` 被 `ace-av`、`ace-native`、`auto-lang-ace-host`、`a2x-worker`、`m2-build`、`a2x-store` 作为运行必需依赖；`ace-source-query` 的调用者另加 `aac-bridge`（仅 dev）。`auto-lang-ace-host` 是唯一把 `ace-session-host`、`ace-av`、`ace-source-query`、`ace-source-cte` 拉进产品的锚点（`auto-gen`、`auto-playground`）；`auto-lang` 闭包只到 `ace-av-core`、`ace-core`、`ace-lowering`。装配工具 `ace-aac-syntax-conformance` 只被 `tests/aac-gen1` 依赖。Auto 侧跨到 Rust 只有 `std.*` 注入与 `app.client.exchange` 两类，仓内没有 Auto 直接调用 `ace-source-query` 的入口；清单 37 条调用点逐条对源码核对，其中 10 条为待判。
- **装配闭包**：`profile_identity` 在闭包内没有调用者；`paged`、`semantic_frontend`、`semantic_tree` 在 `aac` 与 `auto-plain` 间逐字节相同。拆分从 `profile_identity` 开始，其次 `semantic_tree → semantic_frontend`，生成五模块先定命名与来源标识（接 1442），`ace-source-query` 与 `ace-source-cte` 交 M6。
- **实测约束**：cargo 1.100.1 下，这四组 crate 之间任何产品类反向边（normal、build、目标专属、经中间包）都被解析器当作环拒绝；只有 dev 类反向边能解析。四条规则因此对全部依赖类别判定，dev 类命中在路径上标出类别。
- **剩余接入**：第 1 项“服务拆分与命名”与第 4 项“实现选择和隔离”现在可以取号；透传入口已定为宿主拼装的 `main`、`project_check` 与 `client`。10 条待判调用点（`aac-bridge` 两端、`exchange`、`invoke_ct`、`install_ace_session_host`、`inventory::collect!`、`load_backend_cdylib`）在补到实际调用证据前不得标为可移除。第 4 项所需的 [ACE 实现选项](../78-v06-aace-and-product-architecture.md#ace-impl)语义仍未由语言仓写明。
- **M8.5 适用项**：本命令、清单与规则只在 Spark Linux ARM64 的研发线验收。Windows 上需核对 `cfg(windows)` 的目标专属边（本树六个根的仓内闭包里没有此类边，规则未在 Windows 上执行过）、`aac-bridge` 的 MSVC/DLL 装载路径与 COFF 准入，Aunix 与 x64 ELF 核对 ELF 准入，分别交 [M8.5-B、C、D](v06-m4-m13-platforms.md#m85)。固定组里的 `m4::checked_events::*` 在其他平台同样需要先预制 Gen1 编译入口。

<a id="join"></a>

## 2. 后续取号条件与 M5 签收

以下是后续工作范围，尚未取号。达到输入条件即可细化，避免提前绑定仍在变化的宿主接口。

1. **服务拆分与命名。** 1441 已交依赖图。从一个有实际调用的模块开始拆分，核 crate 命名、公开接口、构建与运行依赖和兼容迁移。逐个记录保留的 Rust 调用、责任方、替代条件和复建命令。以独立编译及真实调用证明无反向依赖。
2. **宿主会话接入。** 1440、1443 已合入。先让同一普通工程在单次检查和持有会话下给出相同诊断、发布与清空结果。再接 1432 的同源样本、1450 的受检事件与 M4 的 AGE、组件、LSP 实际输入，验证换代、拒绝、释放和保旧。把仍依赖 Rust 私有布局的接口、错误与资源约定交 M6。
3. **生成器、插件和缓存。** 1442 已交离线 SDK 与独立消费/回退，1444 已交前端解析缓存身份与损坏→隔离新代修复；后续在独立 SDK 消费工程上验证同一包的更新、错目标拒用及离线回退。根据 [Parser-021 的交接](../../../../auto-parser/docs/plans/archived/021-aace-frontend-integration-and-m4-m5-parity.md) 核版本清单、方言插件边界和外部重建。复用解析器仓已有的 `bootstrap/auto-parser-auto/direct_reader.at` 原型和 APG1 → APG2 插件实测，补与语言仓生成包、实际 Overlay 及 Rust 对照的联合差分。Parser-022 在 M7 隔离手写语法机，产品退役交 M8.5-E。
4. **实现选择和隔离。** 1441 已交调用点清单，10 条待判项保留。由语言仓明确 [ACE 实现选项](../78-v06-aace-and-product-architecture.md#ace-impl) 的语义与透传方式，结合 1442～1444 验错误实现拒绝、错包拒用、旧句柄失效和缓存隔离。M5 验接口及负控，完整六种适用组合的产品验证归 M8.5-A。
5. **Spark 签收。** 核实际 M4 提交、调用方、工具身份、模块边界、独立工程、插件回退与缓存。ARM64 本机复核后交 M6 必需服务及 M8 产品清单。不以交叉构建或跨机验收为前置。Aunix ARM64、MSVC/DLL、x64 ELF 和实际发行环境的适用项分别交 [M8.5-B、C、D](v06-m4-m13-platforms.md#m85)。
