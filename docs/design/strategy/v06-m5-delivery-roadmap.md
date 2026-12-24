# 联合 M5 · 模块化、宿主接口与离线交付

2026-12-24 · r6 · [版本目标](../../roadmap-v0.6.md#joint-m4-m13) · [Design 78](../78-v06-aace-and-product-architecture.md#m4-exit-m5-start) · [模块路线](modularization-and-refactoring-strategy.md) · [AMP 会话](../79-amp-unified-meta-programming.md#amp-m4-m6) · [Spark 范围](v06-m4-m13-platforms.md#m5)

**M5 四案中 1442、1443、1444 已归档交付，1441 按自身状态继续。** [1439](../../reports/plan-1439.md) 已在研发线以 `aac-grammar-table` 完成独立重建并退役 `generate-grammar.rs`。四案依赖已归档的实现；手写前端仍作对照。[M4 收尾](v06-m4-delivery-roadmap.md#closure)无需等待这四案，M5 正式签收时再复核 M4 最终交件。

<a id="spark"></a>

## 1. Spark 首批与分工

**执行顺序。** 1440 的工程检查已由 UI-289 接入 LSP。1430 和 1446 已合入，优先给 [1432 同版复验](v06-m4-delivery-roadmap.md#entry)安排资源。解析器仓 [021 r3](../../../../auto-parser/docs/plans/archived/021-aace-frontend-integration-and-m4-m5-parity.md#m4-handoff) 已归档 7/7，027 已交候选。1441 按本案复审记录核对收尾，1442 已归档交付至 `aace-dev@59530ad224`，1443 已归档交付至 `aace-dev@80f790677b`，1444 已归档交付至 `aace-dev@3833e43316`。四案互不依赖，均只在 Spark 实施、复审、归档。

**与 [M4 第五批](v06-m4-delivery-roadmap.md#gen1) 并行。** 1447 缓存 Gen1 编译器预制件，1444 校验前端生成与恢复的身份，分别管理缓存和失效。1449 选择 Gen1 构建模式（`debug` 或 `release`）并记录实际后端，M5 仍单独标识 ACE 实现、宿主与用户目标。四案不依赖 1449，正式交接时核对实际采用的构建模式、后端和工具身份。

| 计划与状态 | 可直接使用的输入 | 专属改动与交付判据 | 后续消费者 |
|---|---|---|---|
| [1441 · 模块依赖](../../plans/1441-m5-aace-module-dependencies.md) · execution_done 3/5，见 §9 复审交接 | 1438 装配、1439 重建、现有 Cargo 和宿主调用 | 新增 `scripts/aace-module-dependencies.py`、`m5-module-inputs.rs`、测试和说明。实际 Cargo 边、Auto 导入、服务调用分开列，反向边能定位 | M5 拆分和命名、M6 服务接口、M8 移除试验 |
| [1442 · 离线 SDK](../../plans/archive/1442-m5-aace-offline-frontend-sdk.md) · 已归档 · `59530ad224` | 1438 校验、装配与重开 | `tests/aac-syntax/examples/m5-frontend-sdk.rs` 与标准库模板：外层受信清单、离线构建与真实生成前端解析、拒绝错包/错宿主/错配置、`--version` 旁路预检与回退；20 个 `verify.sh` case。SD-01 写入 `aac-source-frontend.md`。[报告](../../reports/plan-1442.md) · [复审](../../reviews/plan-1442.md) | 方言包、独立宿主和 M8.5 复建（仅 Linux ARM64 研发范围） |
| [1443 · 检查会话](../../plans/archive/1443-m5-aace-check-session.md) · 已归档 · `80f790677b` | 1431 工程检查与原始诊断行 | 新增 `aac/driver/check_session.at` 与 `editor_diagnostics.rs` 7 例；两会话交错真实结果，核请求代、入口名/快照准入、取消、工具失败、持有/关闭/末次释放、槽复用与容量边界；SD-01 写入 `aac-service-boundary.md`。[报告](../../reports/plan-1443.md) · [复审](../../reviews/plan-1443.md) | 1440 的后续服务化、AGE 与 LSP；M8.5 复核跨端 |
| [1444 · 解析缓存](../../plans/archive/1444-m5-aace-frontend-cache.md) · 已归档交付至 `aace-dev@3833e43316` | 1437 恢复策略、1438 真实生成包、已有 Auto 身份及存储 | `aac/store/frontend_cache.at`、增量 `store.rs` 测试与专用示例。独立进程重开，换包错代拒绝且修复后真命中 | SDK、查询与目标切换 |

**实施约束。** 以含 1437、1438、[1440](../../plans/archive/1440-m4-aace-project-check.md) 的 `aace-dev@68a8f25d8` 为首批起点，交接时核至 `aace-dev@3833e43316`，沿用已建专树，记录实际提交与差额。继续用 1428 的 `profiles.locked.json` 对应 `auto-parser@8125b5c`。新候选与当前锁分开验证。1440、1441、1442、1444 分用不同示例，1443 只增补原有编辑诊断测试。保留 1430、1432 的语义实现、共享测试注册、语料清单和比较器。出现共同修改需求先明确单一负责人。每案独立验证和复审，逐案合回 `aace-dev`，后合入者按差额复跑。仅在 Spark 主检出维护计划与取号。

<a id="join"></a>

## 2. 后续取号条件与 M5 签收

以下是后续工作范围，尚未取号。达到输入条件即可细化，避免提前绑定仍在变化的宿主接口。

1. **服务拆分与命名。** 1441 交图后，从一个有实际调用的模块开始拆分，核 crate 命名、公开接口、构建与运行依赖和兼容迁移。逐个记录保留的 Rust 调用、责任方、替代条件和复建命令。以独立编译及真实调用证明无反向依赖。
2. **宿主会话接入。** 1440、1443 合入后，先让同一普通工程在单次检查和持有会话下给出相同诊断、发布与清空结果。再接 1432 和 M4 的 AGE、组件与 LSP 实际输入，验证换代、拒绝、释放和保旧。把仍依赖 Rust 私有布局的接口、错误与资源约定交 M6。
3. **生成器、插件和缓存。** 1442 已交离线 SDK 与独立消费/回退，1444 已交前端解析缓存身份与损坏→隔离新代修复；后续在独立 SDK 消费工程上验证同一包的更新、错目标拒用及离线回退。根据 [Parser-021 的交接](../../../../auto-parser/docs/plans/archived/021-aace-frontend-integration-and-m4-m5-parity.md) 核版本清单、方言插件边界和外部重建。复用解析器仓已有的 `bootstrap/auto-parser-auto/direct_reader.at` 原型和 APG1 → APG2 插件实测，补与语言仓生成包、实际 Overlay 及 Rust 对照的联合差分。Parser-022 在 M7 隔离手写语法机，产品退役交 M8.5-E。
4. **实现选择和隔离。** 1441 确认调用点后，由语言仓明确 [ACE 实现选项](../78-v06-aace-and-product-architecture.md#ace-impl) 的语义与透传方式，结合 1442～1444 验错误实现拒绝、错包拒用、旧句柄失效和缓存隔离。M5 验接口及负控，完整六种适用组合的产品验证归 M8.5-A。
5. **Spark 签收。** 核实际 M4 提交、调用方、工具身份、模块边界、独立工程、插件回退与缓存。ARM64 本机复核后交 M6 必需服务及 M8 产品清单。不以交叉构建或跨机验收为前置。Aunix ARM64、MSVC/DLL、x64 ELF 和实际发行环境的适用项分别交 [M8.5-B、C、D](v06-m4-m13-platforms.md#m85)。
