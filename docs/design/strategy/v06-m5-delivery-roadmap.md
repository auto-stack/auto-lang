# 联合 M5 · 模块化、宿主接口与离线交付

2026-12-25 · r12 · [版本目标](../../roadmap-v0.6.md#joint-m4-m13) · [Design 78](../78-v06-aace-and-product-architecture.md#m4-exit-m5-start) · [模块路线](modularization-and-refactoring-strategy.md) · [AMP 会话](../79-amp-unified-meta-programming.md#amp-m4-m6) · [Spark 范围](v06-m4-m13-platforms.md#m5)

**M5 共 11 案，已归档 5 案、执行中 3 案、待执行 3 案。** 首批 1441～1444 已归档 4/4，[第二批 1457～1462](#second) 已归档 0/6。M5 尚未签收。 前置案 [1439](../../reports/plan-1439.md) 已在研发线以 `aac-grammar-table` 完成独立重建并退役 `generate-grammar.rs`，手写前端仍作对照。后续接入按[第二节](#join)核对输入，正式签收时再复核 [M4 最终交件](v06-m4-delivery-roadmap.md#exit)。

<a id="spark"></a>

## 1. Spark 首批与分工

**交接顺序。** 四案均已在 Spark 复审并合入，最新交付为 1441 的 `aace-dev@eef2784946`。1440 的工程检查已由 UI-289 接入 LSP。1430、1446、1432 及 [1450 事件入口与 1451 同版包](v06-m4-delivery-roadmap.md#remaining)已交。1449、1453、1452 也已依次合入，`aace-dev@80670887db` 是第二批提前开发的固定起点。研发线随后接收 1456、1454 的 F-01 与 F-02 修复，现为 `aace-dev@a62544e3e8`（[1454 联合签收报告](../../reports/plan-1454.md)）。UI-290、291 已交真实采用（`9e8b5db7`、`e5e897d2` 及修复 `5edaca1e`）。1454 已签收归档，待 [1455 主线合流](v06-m4-delivery-roadmap.md#mainline) 生效后迁移第二批。解析器仓 [021 r3](../../../../auto-parser/docs/plans/archived/021-aace-frontend-integration-and-m4-m5-parity.md#m4-handoff) 已归档 7/7，含 027 的 `auto-parser@c72274ca` 已由 1451 采用。

**与 [M4 第五批](v06-m4-delivery-roadmap.md#gen1) 的交接。** 1447 缓存 Gen1 编译器预制件，1444 校验前端生成与恢复的身份，分别管理缓存和失效。1449 选择 Gen1 构建模式（`debug` 或 `release`）并记录实际后端，M5 仍单独标识 ACE 实现、宿主与用户目标。四案交付不依赖 1449，正式交接时核对实际采用的构建模式、后端和工具身份。

| 计划与状态 | 可直接使用的输入 | 专属改动与交付判据 | 后续消费者 |
|---|---|---|---|
| [1441 · 模块依赖](../../plans/archive/1441-m5-aace-module-dependencies.md) · 已归档 5/5（`aace-dev@eef2784946`，[复审](../../reviews/plan-1441.md)、[报告](../../reports/plan-1441.md)） | 1438 装配、1439 重建、现有 Cargo 和宿主调用 | 新增 `scripts/aace-module-dependencies.py`、`m5-module-inputs.rs`、测试和说明。实际 Cargo 边、Auto 导入、服务调用分开列，反向边能定位 | M5 拆分和命名、M6 服务接口、M8 移除试验 |
| [1442 · 离线 SDK](../../plans/archive/1442-m5-aace-offline-frontend-sdk.md) · 已归档 5/5 · `59530ad224` | 1438 校验、装配与重开 | `tests/aac-syntax/examples/m5-frontend-sdk.rs` 与标准库模板：外层受信清单、离线构建与真实生成前端解析、拒绝错包/错宿主/错配置、`--version` 旁路预检与回退；20 个 `verify.sh` case。SD-01 写入 `aac-source-frontend.md`。[报告](../../reports/plan-1442.md) · [复审](../../reviews/plan-1442.md) | 方言包、独立宿主和 M8.5 复建（仅 Linux ARM64 研发范围） |
| [1443 · 检查会话](../../plans/archive/1443-m5-aace-check-session.md) · 已归档 5/5 · `80f790677b` | 1431 工程检查与原始诊断行 | 新增 `aac/driver/check_session.at` 与 `editor_diagnostics.rs` 7 例；两会话交错真实结果，核请求代、入口名/快照准入、取消、工具失败、持有/关闭/末次释放、槽复用与容量边界；SD-01 写入 `aac-service-boundary.md`。[报告](../../reports/plan-1443.md) · [复审](../../reviews/plan-1443.md) | 1440 的后续服务化、AGE 与 LSP；M8.5 复核跨端 |
| [1444 · 解析缓存](../../plans/archive/1444-m5-aace-frontend-cache.md) · 已归档 5/5 · `3833e43316` | 1437 恢复策略、1438 真实生成包、已有 Auto 身份及存储 | `aac/store/frontend_cache.at`、增量 `store.rs` 测试与专用示例。独立进程重开，换包错代拒绝且修复后真命中 | SDK、查询与目标切换 |

<a id="base"></a>

**后续开发基面。** 查 [M4 主线合流计划](v06-m4-delivery-roadmap.md#mainline)的实际验收记录。1454 签收通过并归档后才执行 1455。合流生效前或回退后保留 `aace-dev`。1457～1459 按[迁移规程](#migrate)只在专树工作，禁止提前合入。1455 落地复核通过后，M5～M8 后续案仅在 Spark Linux ARM64 从 `master` 分专树，独立复审后合回 `master`。在途案核对基面差额后移交，保留已归档的 1439 和 1441～1444 的原交付记录。M5 仍须独立验收，生产默认 RACE，正式替换归 [M8.5](v06-m4-m13-platforms.md#m85)。

**首批交付基面。** 首批从含 1437、1438、[1440](../../plans/archive/1440-m4-aace-project-check.md) 的 `aace-dev@68a8f25d8` 起步，交接核至 `eef2784946`。沿用 1428 的 `profiles.locked.json` 对应 `auto-parser@8125b5c`，候选包单独验证。后续各案按上段选择起点，保留 1432 的语义实现、语料清单和比较器，核对 M4 后续使用的生成包与缓存差额。需要共改时明确单一负责人，合入前按差额复跑。仅在 Spark 主检出维护计划与取号。

**1441 回填（2026-12-24）。** 交付提交 `aace-dev@eef2784946`（六提交：`ac6d089b64`、`b44fd6ad74`、`9ee9d11c4c`、`290ba150e7`、`e024721bd3`、`eef2784946`）。命令 `python3 scripts/aace-module-dependencies.py --assembled <dir> [--assembled <dir>] --check`，调用点清单与所有者在依赖指南 `docs/guides/aace-module-dependencies.md`（随交付在 `aace-dev`）。

- **已验证的调用者**：`ace-source-cte` 被 `ace-av`、`ace-native`、`auto-lang-ace-host`、`a2x-worker`、`m2-build`、`a2x-store` 作为运行必需依赖；`ace-source-query` 的调用者另加 `aac-bridge`（仅 dev）。`auto-lang-ace-host` 是唯一把 `ace-session-host`、`ace-av`、`ace-source-query`、`ace-source-cte` 拉进产品的锚点（`auto-gen`、`auto-playground`）；`auto-lang` 闭包只到 `ace-av-core`、`ace-core`、`ace-lowering`。装配工具 `ace-aac-syntax-conformance` 只被 `tests/aac-gen1` 依赖。Auto 侧跨到 Rust 只有 `std.*` 注入与 `app.client.exchange` 两类，仓内没有 Auto 直接调用 `ace-source-query` 的入口；清单 37 条调用点逐条对源码核对，其中 10 条为待判。
- **装配闭包**：`profile_identity` 在闭包内没有调用者；`paged`、`semantic_frontend`、`semantic_tree` 在 `aac` 与 `auto-plain` 间逐字节相同。拆分从 `profile_identity` 开始，其次 `semantic_tree → semantic_frontend`，生成五模块先定命名与来源标识（接 1442），`ace-source-query` 与 `ace-source-cte` 交 M6。
- **实测约束**：cargo 1.100.1 下，这四组 crate 之间任何产品类反向边（normal、build、目标专属、经中间包）都被解析器当作环拒绝；只有 dev 类反向边能解析。四条规则因此对全部依赖类别判定，dev 类命中在路径上标出类别。
- **剩余接入。** 首个拆分单元由 1457 接收，1460 核实现选择。已识别的透传入口为宿主拼装的 `main`、`project_check` 与 `client`。10 条待判调用点（`aac-bridge` 两端、`exchange`、`invoke_ct`、`install_ace_session_host`、`inventory::collect!`、`load_backend_cdylib`）在补到实际调用证据前不得标为可移除。[ACE 实现选项](../78-v06-aace-and-product-architecture.md#ace-impl)的落地与复核归 1460。
- **M8.5 适用项**：本命令、清单与规则只在 Spark Linux ARM64 的研发线验收。Windows 上需核对 `cfg(windows)` 的目标专属边（本树六个根的仓内闭包里没有此类边，规则未在 Windows 上执行过）、`aac-bridge` 的 MSVC/DLL 装载路径与 COFF 准入，Aunix 与 x64 ELF 核对 ELF 准入，分别交 [M8.5-B、C、D](v06-m4-m13-platforms.md#m85)。固定组里的 `m4::checked_events::*` 在其他平台同样需要先预制 Gen1 编译入口。

<a id="join"></a>
<a id="second"></a>

## 2. 第二批 · 实施顺序与验收

**当前等待 [1455 主线合流](v06-m4-delivery-roadmap.md#mainline) 生效。** 1457～1459 均已在各自专树完成 T-01～03，保持 `executing` 3/6。1454 已签收归档，1455 可启动，三案不进入合流候选。1460～1462 仍待前置，当前没有可直接启动的 M5 新案。Spark 取号 `ee43ccb635`，分工见 [Design 78](../78-v06-aace-and-product-architecture.md#m5-second)。

| 计划与状态 | 开工条件及专属改动 | Spark 必验结果 |
|---|---|---|
| P0 · [1457](../../plans/1457-m5-aace-module-extraction.md) 装配模块独立拆分 · executing 3/6 | 1438、1441、1451、1452。独占 `m4_profiles.rs` 的身份构造、拆出单元和依赖检查 | `profile_identity` 可独立装配，真实驱动调用与 AV 绑定可追踪。固定和定制配置、两档输出字节与重开一致，反向依赖可定位 |
| P0 · [1458](../../plans/1458-m5-aace-project-session.md) 工程检查与持有会话 · executing 3/6 | 1440、1443、1451。独占新增工程会话入口和 Auto 连接模块，沿用单次协议 | 同一未保存工程的单次与会话检查逐字段相同。实际发布与修复清空、跨会话拒绝、迟到保旧、末次释放均可复验 |
| P0 · [1459](../../plans/1459-m5-aace-offline-sdk-upgrade.md) 离线 SDK 升级与缓存回退 · executing 3/6 | 1442、1444、1451、1453。独占 SDK 工具和独立消费模板，只读缓存接口 | 原 20 例保持。空工程 A→B→A，拒绝错包和错目标，中断可恢复，换代无误读，重启后有真实缓存命中 |
| P1 · [1460](../../plans/1460-m5-aace-implementation-selection.md) 实现选择与隔离 · drafting 0/6 | 1455 生效，接 1441～1444。可与前三案迁移并行。负责宿主实现选择与实际父子调用 | 默认 RACE 可独立运行，显式 AACE 核加载来源。缺件、冲突、错实现、跨代缓存与旧句柄均拒绝，无隐式切换。重核 37 处调用和 10 处待判 |
| P1 · [1461](../../plans/1461-m5-aace-dialect-plugin-rebuild.md) 方言插件与独立重建 · drafting 0/6 | 1455 生效、1459 合回，接 Parser-021 r3 和 027。负责方言重建入口、插件夹具 | 空目录复建，Auto 读文法与 Rust 独立对照，真实 Overlay 产生可观察差异。APG1→APG2、坏包保旧、回退与错代拒绝均实测 |
| P1 · [1462](../../plans/1462-m5-aace-host-session-integration.md) 三类宿主会话接入 · drafting 0/6 | 1454 的 C4 组合已交。待 1455 生效、1458 合回。负责语言侧会话适配与联合样本 | 同源连续编辑实际到达 LSP、AGE 和组件，核诊断清空、入队效果和发射执行。错误无副作用，重开拒旧，未采用的宿主不得代签 |

**分工。** 1457 交后续 `semantic_tree → semantic_frontend` 拆分依据。1458 只接普通工程，1459 只接独立 SDK。三案不相互依赖。1460 不改 Gen1 的 `debug`、`release`、前端配置或执行引擎选择。1461 与 1462 可按上表分别启动，若 1460 后交，联合签收前补验选择与隔离。外仓改动由各仓另案在 Spark 取号。Parser-022 仍归 M7，产品退役归 M8.5-E。

<a id="migrate"></a>

## 3. 1457～1459 与 M4 并行及主线迁移

**交给 1455 的在途清单。** 起点 B 为 `80670887db`。下列结果来自各专树的计划 §9，仅覆盖提前开发部分。1455 生效后，按 [1454 签收报告 §4](../../reports/plan-1454.md)核对 B 之后的 1456 基线、F-01 生产方准入和 F-02 检查入口变更，特别是 `domains.at`、`checked_event.at` 与 `m4-project-check.rs`。

| 计划与工作提交 W | 本树已有证据 | 下一步 |
|---|---|---|
| [1457](../../plans/1457-m5-aace-module-extraction.md) · `plan-1457-dev@f08b63eefe` | 依赖检查 39/39，两个固定档各读取 25/25。补齐回放包后前端组 155/155，另有 3 项原有排除，增量组 41/41 | 保留专树，等 T-04 重建两档、核真实调用与依赖图 |
| [1458](../../plans/1458-m5-aace-project-session.md) · `plan-1458-dev@29e436da12` | 补强完整请求身份绑定后会话专测 8/8，原单次入口 15/15。已验普通工程的发布、清空与保旧 | 保留专树，T-04 重建双入口，按 C4 复核工程检查配置、请求身份与诊断 |
| [1459](../../plans/1459-m5-aace-offline-sdk-upgrade.md) · `plan-1459-dev@901855a5b6` | 工具 19/19，两个空白工程各 42/42，含中断恢复、错代拒用、回退及真实缓存命中 | 保留专树，T-04 重建交付包及空白工程，重验 V-01～04 |

**1459 的覆盖范围。** 两代受信包来自同一生成器 `c72274ca`，实测为 `scalar → auto → scalar`。SDK 框架与工具版本保持不变。同配置更换生成器尚缺第二个获准来源，交 1461 跟进，保留未验记录。

**合流后的顺序。** 1455 生效后，各在途案按以下步骤迁移，1460 可同时开工。1459 合回后启动 1461，1458 合回后启动 1462。

1. **建树。** 合流前三案均已从含首批交件及 1451 新锁的 `aace-dev@80670887db`（B）显式建 `plan-<编号>-dev`，记录 B 的完整提交、生成器 `c72274ca`、锁、工具与输入。各有一个专树、材料目录、target、生成包、预制目录和可写缓存。只读已交接口，不借其他专树的产物。1460～1462 在合流生效且各自前置满足后，从最新已验 `master` 建树。
2. **与 [1454](../../plans/archive/1454-m4-aace-joint-signoff.md) 并行。** 在本树实现并运行计划 §6 正反例。不得改 1456 基线、M4 锁、签收样本、协议、共用门禁或产品默认。需要共享文件时先标清单一负责人及差额，禁止互相拣取未审提交。共享机器上的重型构建、批次和正式计时错峰，优先保证 M4 复验。
3. **与 [1455](v06-m4-delivery-roadmap.md#mainline) 并行。** T-03 后提交本树工作 W，保留干净专树，按 `executing` 等待。交 1455 各案 B、W、路径、冲突风险、验证结果与未验项。尚未开工或尚未完成 T-03 的如实登记，不阻塞合流。1455 的交接只需确认接收人、当前进度和迁移基面，不等待各案完成 T-04。不得把第二批提交、补丁、工件或测试结论带入任一父或合流候选。已并入研发线的 1439、1441～1444 随 D 核验。
4. **逐案迁移。** 1455 将两父合流点 M（第一父 P、第二父 D）快进主线，落地复核通过并登记生效后，T-04 才可开始。核 M 仍生效且为最新主线 H 的祖先，登记 `B..W` 和 `B..H` 的差额。在原专树的本案分支合入 H，审冲突，记录迁移提交 N，逐项核 `H..N` 只含本案交付。未提前建树的核本案起点到 H 的差额。禁止重写共享历史或双线写入。
5. **复验和合入。** 对最终生成包、工具、锁、测试选择与接口重新取证，按各案 T-04 重跑 V-01～04。1457 重建两档并追调用，1458 重建单次与会话入口，1459 重新制备两代包并从空目录消费。独立复审迁移后结果，合入前再核主线差额及受影响固定组、真实消费者。仅合回 `master`。回填 B、W、M、H、N 和实际落点，提前结果不得代签。
6. **失败或回退。** 保留本树 W 和原始记录，暂停迁移、合入和 P1 启动。已迁移者隔离候选并按 1455 核后继影响。待新合流点重新生效后核差额、重建和复审。不得自动把 M5 在途工作送回 `aace-dev`。

<a id="signoff"></a>

## 4. M5 签收条件

第二批交件齐备后，再按实际缺口规划 Spark 联合签收，本次未分配签收号。以同一主线提交对照 1454 的实际版本与 1455 的合流记录，复验首批和第二批的交点、保留的 Rust 调用及替代条件、工程会话、工具来源、插件与缓存回退。列明 M6 服务接口、错误、所有权与资源缺口，交 M8 产品清单。完整六种适用产品组合归 [M8.5-A](v06-m4-m13-platforms.md#m85)，其余平台按 B～D 验收。
