# 联合 M5 · 模块化、宿主接口与离线交付

2026-12-25 · r17 · [版本目标](../../roadmap-v0.6.md#joint-m4-m13) · [Design 78](../78-v06-aace-and-product-architecture.md#m4-exit-m5-start) · [模块路线](modularization-and-refactoring-strategy.md) · [AMP 会话](../79-amp-unified-meta-programming.md#amp-m4-m6) · [Spark 范围](v06-m4-m13-platforms.md#m5)

**M5（Spark Linux ARM64）已由 [PLAN-1467](../../plans/archive/1467-m5-aace-joint-signoff.md) 完成有条件联合签收并归档（[报告](../../reports/plan-1467.md) · [终审](../../reviews/plan-1467.md)），三仓已建立本地联合里程碑标签 `v0.6-M5`。** 实施案语言仓 **13/13**（前置 [1439](../../reports/plan-1439.md) ＋ [首批](#spark) 5/5、[第二批](#second) 6/6、[第三批](#third) 2/2）与外仓 **2/2**（Parser-028、UI-292）合计 **15/15 全部归档**，加上签收案 1467 共 **16/16 闭项**。

**收口结论。** 统一主线候选 `M5-1467-C1`（`auto-lang@9c642cd295`、`auto-parser/main@9413f7411e`、`auto-ui/master@1940ef376b`）完成 V-01～V-06 跨仓复验与 Spark 6 组冻结固定组并集（410/0/16、`gate_passed=true`），十倍号 1460 主线批量回归（`master@16fe0633b0`）0 新增红项、0 代码漂移。产品默认保持 RACE，`aace-dev@a62544e3e8` 只读保留，开放债务与 M6/M7/M8/M8.5 缺口单列交接。[执行顺序与验收依赖](#order) · [签收结论与标签清单](#signoff)。

前置 1439 已用 `aac-grammar-table` 完成独立重建并退役 `generate-grammar.rs`，手写前端保留作对照。[M4 最终交件](v06-m4-delivery-roadmap.md#exit)的联合复核见 [1467 报告](../../reports/plan-1467.md)。

<a id="spark"></a>

## 1. Spark 首批与分工

**交接顺序。** 四案均已在 Spark 复审并合入，最新交付为 1441 的 `aace-dev@eef2784946`。1440 的工程检查已由 UI-289 接入 LSP。1430、1446、1432 及 [1450 事件入口与 1451 同版包](v06-m4-delivery-roadmap.md#remaining)已交。1449、1453、1452 也已依次合入，`aace-dev@80670887db` 是第二批提前开发的固定起点。研发线随后接收 1456、1454 的 F-01 与 F-02 修复（`aace-dev@a62544e3e8`，[1454 联合签收报告](../../reports/plan-1454.md)）。UI-290、291 已交真实采用（`9e8b5db7`、`e5e897d2` 及修复 `5edaca1e`）。**[1455 主线合流](../../reports/plan-1455.md)已于 `master@67eb8bdc2d` 生效，第二批仅余 1457 需要迁移。** 解析器仓 [021 r3](../../../../auto-parser/docs/plans/archived/021-aace-frontend-integration-and-m4-m5-parity.md#m4-handoff) 已归档 7/7，含 027 的 `auto-parser@c72274ca` 已由 1451 采用。

**与 [M4 第五批](v06-m4-delivery-roadmap.md#gen1) 的交接。** 1447 缓存 Gen1 编译器预制件，1444 校验前端生成与恢复的身份，分别管理缓存和失效。1449 选择 Gen1 构建模式（`debug` 或 `release`）并记录实际后端，M5 仍单独标识 ACE 实现、宿主与用户目标。四案交付不依赖 1449，正式交接时核对实际采用的构建模式、后端和工具身份。

| 计划与状态 | 可直接使用的输入 | 专属改动与交付判据 | 后续消费者 |
|---|---|---|---|
| [1441 · 模块依赖](../../plans/archive/1441-m5-aace-module-dependencies.md) · 已归档 5/5（`aace-dev@eef2784946`，[复审](../../reviews/plan-1441.md)、[报告](../../reports/plan-1441.md)） | 1438 装配、1439 重建、现有 Cargo 和宿主调用 | 新增 `scripts/aace-module-dependencies.py`、`m5-module-inputs.rs`、测试和说明。实际 Cargo 边、Auto 导入、服务调用分开列，反向边能定位 | M5 拆分和命名、M6 服务接口、M8 移除试验 |
| [1442 · 离线 SDK](../../plans/archive/1442-m5-aace-offline-frontend-sdk.md) · 已归档 5/5 · `59530ad224` | 1438 校验、装配与重开 | `tests/aac-syntax/examples/m5-frontend-sdk.rs` 与标准库模板：外层受信清单、离线构建与真实生成前端解析、拒绝错包/错宿主/错配置、`--version` 旁路预检与回退；20 个 `verify.sh` case。SD-01 写入 `aac-source-frontend.md`。[报告](../../reports/plan-1442.md) · [复审](../../reviews/plan-1442.md) | 方言包、独立宿主和 M8.5 复建（仅 Linux ARM64 研发范围） |
| [1443 · 检查会话](../../plans/archive/1443-m5-aace-check-session.md) · 已归档 5/5 · `80f790677b` | 1431 工程检查与原始诊断行 | 新增 `aac/driver/check_session.at` 与 `editor_diagnostics.rs` 7 例；两会话交错真实结果，核请求代、入口名/快照准入、取消、工具失败、持有/关闭/末次释放、槽复用与容量边界；SD-01 写入 `aac-service-boundary.md`。[报告](../../reports/plan-1443.md) · [复审](../../reviews/plan-1443.md) | 1440 的后续服务化、AGE 与 LSP；M8.5 复核跨端 |
| [1444 · 解析缓存](../../plans/archive/1444-m5-aace-frontend-cache.md) · 已归档 5/5 · `3833e43316` | 1437 恢复策略、1438 真实生成包、已有 Auto 身份及存储 | `aac/store/frontend_cache.at`、增量 `store.rs` 测试与专用示例。独立进程重开，换包错代拒绝且修复后真命中 | SDK、查询与目标切换 |

<a id="base"></a>

**后续开发基面。** [1455 主线合流](../../reports/plan-1455.md)已于 2026-12-25 合入 `master@67eb8bdc2d` 并生效，`aace-dev@a62544e3e8` 只读保留。**M5～M8 后续案统一在 Spark Linux ARM64 从 `master` 分专树，独立复审后合回 `master`。** 1458、1459 已从 `B=80670887db` 完成迁移，1463、1464 已从 `C4=a62544e3e8` 完成迁移。1457 沿用原专树按[第 3 节](#migrate)完成复验。M5 已由 1467 独立验收，生产默认 RACE，正式替换归 [M8.5](v06-m4-m13-platforms.md#m85)。

**首批交付基面。** 首批从含 1437、1438、[1440](../../plans/archive/1440-m4-aace-project-check.md) 的 `aace-dev@68a8f25d8` 起步，交接核至 `eef2784946`。沿用 1428 的 `profiles.locked.json` 对应 `auto-parser@8125b5c`，候选包单独验证。后续各案按上段选择起点，保留 1432 的语义实现、语料清单和比较器，核对 M4 后续使用的生成包与缓存差额。需要共改时明确单一负责人，合入前按差额复跑。仅在 Spark 主检出维护计划与取号。

**1441 回填（2026-12-24）。** 交付提交 `aace-dev@eef2784946`（六提交：`ac6d089b64`、`b44fd6ad74`、`9ee9d11c4c`、`290ba150e7`、`e024721bd3`、`eef2784946`）。命令 `python3 scripts/aace-module-dependencies.py --assembled <dir> [--assembled <dir>] --check`，调用点清单与所有者在依赖指南 `docs/guides/aace-module-dependencies.md`（随交付在 `aace-dev`）。

- **已验证的调用者**：`ace-source-cte` 被 `ace-av`、`ace-native`、`auto-lang-ace-host`、`a2x-worker`、`m2-build`、`a2x-store` 作为运行必需依赖；`ace-source-query` 的调用者另加 `aac-bridge`（仅 dev）。`auto-lang-ace-host` 是唯一把 `ace-session-host`、`ace-av`、`ace-source-query`、`ace-source-cte` 拉进产品的锚点（`auto-gen`、`auto-playground`）；`auto-lang` 闭包只到 `ace-av-core`、`ace-core`、`ace-lowering`。装配工具 `ace-aac-syntax-conformance` 只被 `tests/aac-gen1` 依赖。Auto 侧跨到 Rust 只有 `std.*` 注入与 `app.client.exchange` 两类，仓内没有 Auto 直接调用 `ace-source-query` 的入口；清单 37 条调用点逐条对源码核对，其中 10 条为待判。
- **装配闭包**：`profile_identity` 在闭包内没有调用者；`paged`、`semantic_frontend`、`semantic_tree` 在 `aac` 与 `auto-plain` 间逐字节相同。拆分从 `profile_identity` 开始，其次 `semantic_tree → semantic_frontend`，生成五模块先定命名与来源标识（接 1442），`ace-source-query` 与 `ace-source-cte` 交 M6。
- **实测约束**：cargo 1.100.1 下，这四组 crate 之间任何产品类反向边（normal、build、目标专属、经中间包）都被解析器当作环拒绝；只有 dev 类反向边能解析。四条规则因此对全部依赖类别判定，dev 类命中在路径上标出类别。
- **调用清单的后续核验。** 1441 记录宿主拼装的 `main`、`project_check` 与 `client`，原有 10 条待判涉及 `aac-bridge` 两端、`exchange`、`invoke_ct`、`install_ace_session_host`、`inventory::collect!` 和 `load_backend_cdylib`。1463 已实证 CT 入口及桥接调用，1464 已交适配层与语义树的依赖证据。1460 结合两案与 1457 的实际主线差额更新清单，区分已验证的调用和仍需保留的服务，独立核验 [ACE 实现选项](../78-v06-aace-and-product-architecture.md#ace-impl)。
- **M8.5 适用项**：本命令、清单与规则只在 Spark Linux ARM64 的研发线验收。Windows 上需核对 `cfg(windows)` 的目标专属边（本树六个根的仓内闭包里没有此类边，规则未在 Windows 上执行过）、`aac-bridge` 的 MSVC/DLL 装载路径与 COFF 准入，Aunix 与 x64 ELF 核对 ELF 准入，分别交 [M8.5-B、C、D](v06-m4-m13-platforms.md#m85)。固定组里的 `m4::checked_events::*` 在其他平台同样需要先预制 Gen1 编译入口。

<a id="join"></a>
<a id="second"></a>

## 2. 第二批 · 实施顺序与验收

**1455 主线合流已生效。** 1458、1459 已复审并合入，1462、1461 的语言仓前置均已满足。1457 尚在 `f08b63eefe`，无需等待即可迁移。1460～1462 均可与其并行。Spark 取号 `ee43ccb635`，分工见 [Design 78](../78-v06-aace-and-product-architecture.md#m5-second)。

| 计划与状态 | 开工条件及专属改动 | Spark 必验结果 |
|---|---|---|
| P0 · [1457](../../plans/archive/1457-m5-aace-module-extraction.md) 装配模块独立拆分 · 已归档 6/6 · `master`（`N=7d2458f2ae`）· [报告](../../reports/plan-1457.md) · [复审](../../reviews/plan-1457.md) | 1438、1441、1451、1452。独占 `m4_profiles.rs` 的身份构造、`profile_identity.rs` 与依赖检查 | `profile_identity` 纯 `std` 独立编译 6/6，80/80 文件逐字节等同，最小 AV 读 25/25，依赖测试 39/39 ≤9.25s，1464/1458/1459/1452 交点与固定组全绿 |
| P0 · [1458](../../plans/archive/1458-m5-aace-project-session.md) 工程检查与持有会话 · 已归档 6/6 · `master@8267d6e1f1` · [报告](../../reports/plan-1458.md) · [复审](../../reviews/plan-1458.md) | 1440、1443、1451。独占新增工程会话入口和 Auto 连接模块，沿用单次协议 | 同一未保存工程的单次与会话检查逐字段相同。实际发布与修复清空、跨会话拒绝、迟到保旧、末次释放均可复验 |
| P0 · [1459](../../plans/archive/1459-m5-aace-offline-sdk-upgrade.md) 离线 SDK 升级与缓存回退 · 已归档 6/6 · `master@6dcd2ce92c` · [报告](../../reports/plan-1459.md) · [复审](../../reviews/plan-1459.md) | 1442、1444、1451、1453。独占 SDK 工具和独立消费模板，只读缓存接口 | 原 20 例保持。空工程 A→B→A，拒绝错包和错目标，中断可恢复，换代无误读，重启后有真实缓存命中 |
| P1 · [1460](../../plans/archive/1460-m5-aace-implementation-selection.md) 实现选择与隔离 · 已归档 6/6 · `master`（实现 `93587fc52d`）· [报告](../../reports/plan-1460.md) · [复审](../../reviews/plan-1460.md) | 1455 已生效，接 1441～1444、1457、1463、1464。独占 `auto-host-runtime::ace_impl` 与 `m5-ace-impl.rs` 真实父子命令 | 默认 RACE 离线独立运行，显式 AACE 核工具/包/同源结果，伪造/缺件/错代/异目标全拒且对侧启动 0，16 新测 ≤4.92s，37 处调用与 10 待判已归位，4 组冻结并集 `gate_passed=true` |
| P1 · [1461](../../plans/archive/1461-m5-aace-dialect-plugin-rebuild.md) 方言插件与独立重建 · 已归档 6/6 · `master`（实现 `0a93986925`）· [报告](../../reports/plan-1461.md) · [复审](../../reviews/plan-1461.md) | 1455、1459、Parser-021/027/028（只读 `auto-parser@9413f741`）。独占 `m5-dialect-rebuild.rs` 与 14 份隔离夹具/清单 | 双干净目录 `env -i` 离线复建 4/4 零字节差、Parser-028 纯 Auto 直读与 Rust 对照、APG1→APG2 真实 AST/诊断差异、6 类坏包保旧、跨进程缓存隔离与回退、8 新测 ≤9.295s、1459 `.m5sdk` 贯通、前端+增量固定组 `gate_passed=true`（同配置第二获准生成器保留未验） |
| P1 · [1462](../../plans/archive/1462-m5-aace-host-session-integration.md) 三类宿主会话接入 · 已归档 6/6 · `master`（实现 `49fec20d82`）· [报告](../../reports/plan-1462.md) · [复审](../../reviews/plan-1462.md) | 1454、1455、1458、UI-289～292（只读 `auto-ui@1940ef37`）。独占 `m5-host-session.rs` 与同源三宿主夹具 | 8/8 新测 ≤6.84s、CLI `verify-joint` 7.07s、UI-289/290/291/292 四组全绿、UI-292 单次与 `M5PS/1` 会话 UTF-16 对照一致、1458 9/9、前端+增量固定组 `gate_passed=true`；明列 M6 契约缺口与未采用宿主边界 |

**分工。** 1457 负责装配身份，1464 已独立验过语义模块。1458 已交 `M5PS/1` 工程检查会话，包含组件 `CHECK event` 诊断，保留 `M4PC/1` 单次协议。1459 已交 SDK 升级与回退。1460 只核实现选择与隔离，保持 Gen1 的 `debug`、`release`、前端配置和执行引擎选择。Parser-022 仍归 M7，产品退役归 M8.5-E。

<a id="migrate"></a>

## 3. 主线迁移 · 1457、1458、1459 已全部合回

**迁移进度。** [1455 报告 §4](../../reports/plan-1455.md)记录合流当时的在途清单。第二批起点 B 为 `80670887db`，实际合流点 M2 为 `67eb8bdc2d`。下表按目前主线更新（在途迁移全部收口）。

| 计划与工作提交 W | 本树已有证据 | 下一步 |
|---|---|---|
| [1457](../../plans/archive/1457-m5-aace-module-extraction.md) · 已合入 `master`（W `f08b63eefe`、H `7f98e9c2a6`、受审 N `7d2458f2ae`） | 80/80 逐字节等同，最小 AV 25/25，依赖 39/39（233/档，原 `466!=464` 已闭），1464 18/18、1458 9/9、1459 19/19、1452 16/16，固定组 `ace-aac-frontend` 156/0/3 + `ace-aac-incremental` 41/0/0 `gate_passed=true` | 已迁移、交点复验并独立复审通过后合回归档 |
| [1458](../../plans/archive/1458-m5-aace-project-session.md) · 已合入 `master@8267d6e1f1`（W `29e436da12`、N `0f27093d3e`、受审 `761924bd4e`） | 会话专测 9/9，单次入口 22/22，冻结组 `ace-aac-frontend` 149 执行、0 失败、3 项原有忽略。含 1454 组件配置的事件诊断、持有、乱序、取消 | 已迁移、重验并独立复审通过后合入；1462 可开工 |
| [1459](../../plans/archive/1459-m5-aace-offline-sdk-upgrade.md) · 已合入 `master@6dcd2ce92c`（W `901855a5b6`、N `9a7d3b4ef2`） | 工具 19/19，两个空白工程各 42/42，含中断恢复、错代拒用、回退及真实缓存命中 | 已迁移、重验并独立复审通过后合入；1461 可开工 |

**1459 的覆盖范围。** 两代受信包来自同一生成器 `c72274ca`，实测为 `scalar → auto → scalar`。SDK 框架与工具版本保持不变。同配置更换生成器尚缺第二个获准来源，交 1461 跟进，保留未验记录。

### 1457 · T-04 迁移与交叉复验

1. **沿用原树。** 保留 `plan-1457-dev@f08b63eefe`（W）。确认最新已验主线 H 仍包含 M2，核 `B..W` 与 `B..H`，在原树合入 H，记录迁移提交 N 并核 `H..N` 仅含本案。按 [1454 报告 §4](../../reports/plan-1454.md) 复核 1456 基线、F-01 准入和 F-02 检查入口。
2. **共同修改的文件。** 在 `master@38a98df708` 上，B 之后与 W 同时修改的文件为 `tests/aac-syntax/tests/m4/generated_profiles.rs`。保留 [1455 r2](v06-m4-delivery-roadmap.md#mainline) 的 `config-document` EOF 守卫和原有断言。按实际锁复核每档导入 233 条，重跑 `test_real_closure_scan_equals_binder_imports`，验证原 `466 != 464` 差异的修正。不得以覆盖一侧文件消除差异。
3. **验收与合入。** 按 1457 V-01～04 重建工具及两档输入。按 [1464 报告 §4](../../reports/plan-1464.md) 在同时含两案的候选复验完整九模块、F/T、1441 依赖检查和已有消费者，含 1458 会话、1459 SDK。完成 T-05 独立复审和 T-06 冻结复验后仅合回 `master`，登记 B、W、M2、H、N 和落点。早期结果保留为对照。

<a id="third"></a>

## 4. 第三批 · 4/4 已全部归档

**已归档 4/4（语言仓 1463、1464，解析器仓 Parser-028，UI 仓 UI-292）。** Spark 取号提交为语言仓 `68335d28d1`、解析器仓 `2dcb83a`、UI 仓 `a1e4b3e9`。依据 [Design 78](../78-v06-aace-and-product-architecture.md#m5-third) 和 [1454 r3](../../reports/plan-1454.md)。

| 优先级与本仓合同 | 已交成果或待实施范围 | 通过条件与接收方 |
|---|---|---|
| P0 · [1463 · Spark Auto CT 入口](../../plans/archive/1463-m5-aace-spark-ct-entry.md) · 已归档 7/7 · `master@c2c3f9a30f` · [报告](../../reports/plan-1463.md) · [复审](../../reviews/plan-1463.md) | 提前在 C4（`W=5961a0062f`）与合流后 `N=258d6ca73a` 均实证 `invoke.at:86` 硬编码 Windows 域致 `bridge.domains`；T-05 经 `#in sys is current` 静态绑定 `ct_domains_{win,lnx}.at` 并更新三处装配点，SD-01 写入 `aac-service-boundary.md` | 真实 ELF `invoke_ct` 与参照路均返回 `I32(42)`（`m5_spark_ct_entry` 8/8 ≤2.2s、`spark_hosted` 2/2）；单变量域/ABI/身份/关联/类型/期限/pin/冲突全拒、清文件与 `MN-COLL` 归零；双模式 Gen1 复建与旧缓存失效通过，固定组 `ace-aac-gen1` 53 + `ace-aac-bridge` 11 `gate_passed=true`。已交 1460 调用证据与 M6 保留服务清单 |
| P0 · [1464 · 语义模块装配](../../plans/archive/1464-m5-aace-semantic-modules.md) · 已归档 6/6 · `master@941f026eec` · [报告](../../reports/plan-1464.md) · [复审](../../reviews/plan-1464.md) | 新增 `tests/aac-syntax/examples/m5-semantic-modules.rs` 及子目录驱动/夹具（5 文件），严格重开九模块包后于内存分别装配层 F（7 模块、0 `std.*`）与层 T（8 模块 + `std.bytes`/`std.text`）；零改 1457 身份、装配器、依赖检查器与锁；SD-01 写入 `aac-service-boundary.md` 并同步校准 `aace-module-dependencies.md`（`3bf76bceb8`） | `aac`/`auto-plain` 两档 18/18 ≤6.5s（8 类磁盘负控、人工预期与整包对拍、多文件 UTF-8/编辑/换序、11 项模块层缺件/隐藏符号/反向边/缺标准库定位与恢复）、1441 依赖检查 PASS、固定组 `ace-aac-frontend` 149/3 + `ace-aac-incremental` 41/0 `gate_passed=true`。1464 先于 1457 合入（0 登记差额），1457 后合入时负责双含候选交点复验；边界交 1460/M6 |
| P0 · [Parser-028 · 纯 Auto 直读 Overlay](../../../../auto-parser/docs/plans/archived/028-m5-auto-overlay-source-reader.md) · 已归档 6/6 · `auto-parser/main@9413f74`（实现 `939d0eb`、复审 `adc59e3`） | 纯 Auto 零 `std.*` 的 `overlay_reader.at`（AV 8.58 MiB）与 `plan028_overlay_reader.rs`（4/4，dev ≤1.79s / rel ≤0.22s），三路实测 C4/M2/主线同 blob 的 `auto-age.at` 与 `auto-ui-component.at` | 已交付并沉淀 SD-01，交 1461 V-01/02 直读重放与 Parser-022；C4 生成器锁未动，不构成第二个获准生成器 |
| P1 · [UI-292 · LSP 组件诊断回归](../../../../auto-ui/docs/plans/archive/292-m5-aace-lsp-component-diagnostics.md) · 已归档 6/6 · `auto-ui/master@1940ef37`（实现 `a7d27487`、复审 `0cf155e6`） | 新增 `m5_aace_component_diagnostics.rs`（7/7 ≤8.022s）与 `tests/support/mod.rs`，保留 `m4_aace_diagnostics` 10/10 与默认 RACE；主线 `auto-lang@7f98e9c2a6` 两度复建身份与 C4 逐字节一致 | 已交付并发布报告 `docs/reports/plan-292.md`（无 SD 项），交 1462 单次 LSP 对照；持有会话归 1462 |

<a id="order"></a>

### M5 实施顺序与交接（已完成）

**第一步，六案可以并行。** 按下表分配专树，分别准备工具、材料目录、target 与缓存。使用已交付的接口，禁止互取未审提交。共享文件指定唯一负责人，重型构建与正式计时错峰。

| 当前工作 | 可以立即执行 | 完成前要补的验证 |
|---|---|---|
| P0 · 1457 | 原树 T-04，按[第 3 节](#migrate)迁移 | 同时覆盖 1457 和 1464 的候选及已合回消费者，随后独立复审、合回 |
| P0 · Parser-028 ＋ P1 · 1461 | Parser 独立直读两份 C4 原文。1461 可先核 1459 的 `.m5sdk`、两仓锁、021/027 交接及插件复建 | 1461 接 028 已验提交后补真实直读、区间、错误及 Rust 对照，另验升级与回退。028 不提供第二个获准生成器 |
| P1 · UI-292 ＋ P1 · 1462 | UI 独立固化单次诊断。1462 可先按 [1458 接入说明](../../guides/m5-project-session.md) 接持有会话与三类宿主 | 1462 接 292 后补单次 LSP 对照，另验持有会话、AGE 入队、组件发射与实际执行。未采用的宿主不得代签 |
| P1 · 1460 | 按 1441 清单核 37 处调用和原 10 条待判，采用 1463 的真实 CT 证据及 1464 的模块依赖 | 在实际主线核实现选择、来源与缓存隔离。1457 后交则补验装配差额，按十倍号规则核批次覆盖 |

**第二步，按交付顺序补验。** 外仓可独立复审归档。1461、1462 分别记录 C4、实际采用提交、锁与工具来源，在主线重新制备并重放。外仓未交时对应项保持待验。1460 若后交，签收前在实际组合补验实现选择与隔离。各案合入前复核主线增量，保留未验项与首败。

**第三步，交联合签收。** 按[第 5 节](#signoff)核实三批交件与采用结果。若 1455 被撤销，暂停语言仓迁移、合入与新基面采用，保留原始证据，按[回退规则](v06-m4-delivery-roadmap.md#mainline)复核后续提交。外仓可按 C4 独立验证。

<a id="signoff"></a>

## 5. M5 签收结论与标签清单

**已由 [PLAN-1467](../../plans/archive/1467-m5-aace-joint-signoff.md)（`archived` 6/6）在 Spark Linux ARM64 完成有条件联合签收（[报告](../../reports/plan-1467.md) · [独立终审 `PASS`](../../reviews/plan-1467.md)），三仓已建立本地带注释里程碑标签 `v0.6-M5`（未推送远端）。**

- **统一冻结候选 `M5-1467-C1`**：`auto-lang@9c642cd295`（相对 M5 13/13 落点 `f069d22c87` 与十倍号批次 `16fe0633b0` 零代码漂移）、`auto-parser/main@9413f7411e`（含 Parser-028，`c72274ca` 生成器源码 0 改动）、`auto-ui/master@1940ef376b`（含 UI-289～292）。前端三包与 release Gen1 与 M4 C4（`a62544e3e8`）/ 1455（`67eb8bdc2d`）逐字节一致。
- **统一复验结论**：V-01（`profile_identity` 6/6、依赖检查 PASS/39/39、`m5-semantic-modules` 18/18、`m5-frontend-cache` 23/23）、V-02（`m5_spark_ct_entry` 8/8、`spark_hosted` 2/2、双模式 `m4::checked_events` 12/12 与 `spark_gen1` 5/5）、V-03（`auto-host-runtime` 148/148、`auto-lang-ace-host` 12/12、`m5-ace-impl` 8/8、37 处调用归位）、V-04（`m5-frontend-sdk` 19/19、`m5-dialect-rebuild` 8/8、`auto-parser` 028 4/4 + 021 2/2）、V-05（`m5-project-session` 9/9、`m5-host-session` 8/8 + `verify-joint`、`auto-ui` UI-289 10/10 / UI-292 7/7 / UI-290 10/10 / UI-291 10/10 / 默认 RACE 8/8）、V-06（Spark 6 组冻结并集 410/0/16 `gate_passed=true`）全部通过。
- **交接与边界**：保留开放债务 `D-M4-1454-LOCKED-PROFILE-SUBSET`、`D-M4-1455-AUTOPARSER-1436-EOF`、`D-BATCH-1440-WEB-MIGRATION-HISTORY-PIN`；[M6](v06-m6-delivery-roadmap.md#baseline) 接管 1462 五类服务/错误/所有权/资源契约缺口（含 `auto-ui` 尚未在产品路径采纳 `M5PS/1` 的边界）、1463 保留桥服务清单与 1460 `ace-source-query`/`ace-source-cte` 拆分；M7/Parser-022 接管同配置第二获准生成器替换（具名未验）、`age-h0` 1 行 `contextual-slot` 差额与完整纯 Auto 文法读入发射；完整六种适用产品组合与跨端替换仍归 [M8.5](v06-m4-m13-platforms.md#m85)，最终 `v0.6` 标签留给 M13。
