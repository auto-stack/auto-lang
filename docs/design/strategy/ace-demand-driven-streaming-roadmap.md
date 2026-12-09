---
status: in_progress
describes: target-state-roadmap
created_at: 2026-12-08
updated_at: 2026-12-09
implemented_by_plans:
  - auto-lang:1305
  - auto-ui:160
  - auto-ui:161
  - auto-lang:1308
  - auto-lang:1309
  - auto-ui:162
  - auto-lang:1312
  - auto-lang:1313
  - auto-lang:1314
---

# ACE 按需/增量/流式静态管线与真解释器三阶段实施路线

上层设计：[Design 76 架构设计](../76-ace-demand-driven-streaming-pipeline.md) · 关联基线：[Design 40 产物与全局缓存](../40-compiler-artifacts-and-cache-lifecycle.md)、[Design 43 ACE 统一架构](../43-ac-av-typed-mir-and-abc.md)、[ACE 后端演化总路线](auto-native-backend-evolution.md)、[AV 真实源码与替换路线](av-source-programs-and-avm-replacement-roadmap.md)。

---

## 0. 路线定位与推进原则

本路线图负责将 [Design 76](../76-ace-demand-driven-streaming-pipeline.md) 拆解为**三个可独立交付、逐阶段验收的演进阶段**：先通过持久缓存与去冗余编解码快速止血，随后在 AV 中恢复真正的“按需/边执行边编译（`CompileLazy`）+ 声明骨架”，最终以扩展后的统一按需查询引擎替代旧有整包全量静态前端。

### 0.1 工程纪律与Plan编号原则

1. **工作包暂不预占 Plan ID**：下文 `SP1-*`、`SP2-*`、`SP3-*` 为候选工作包标识；正式进入实施前，再按仓内 Plan 序列（检查 `docs/plans/` 最大编号）逐批领取 Plan ID，并在独立 git worktree（`.worktree/plan-<NNN>`）内完成编码、测试与独立复审。
2. **禁止隐式回退或弱化校验**：任何阶段不得通过跳过 `verify` / `mir_verify` / `verify_abc` 或回退无类型 AST 解释来换取启动速度；遵循 **I-2（单一语义权威）**。
3. **双实证收官门禁**：每个阶段结束必须给出两份实证——
   - 真实大型应用 `auto-edit` 端到端功能门（既有 `ape_diff_e2e.py`、`ape_editor_tab_e2e.py`、`smoke_t234_diff.py` 全绿，零行为退化）；
   - 结构/性能量化收据（`PLAN-828` [session.rs](../../../experimental/ace/crates/av/src/session.rs) 同源的 11 阶段 per-function 计数器与冷启/热重启/单 handler 编辑耗时实测值）。

---

## 1. 三阶段总览矩阵（Phase 1 → Phase 2 → Phase 3）

以当前 `auto-edit`（11 文件、约 6,400 行、100+ handlers）`auto run -r av` 每次启动约 **38–42 秒** 为实测基线：

| 阶段 | 核心目标 | 主要涉及 Crate / 仓库 | 候选工作包（待取 Plan ID） | 阶段出口门与量化目标 |
|---|---|---|---|---|
| **Phase 1**<br/>短期（数天～1 周）<br/>**已完成** | **持久化缓存止血与 `FunctionCode` 复用闭环**：消除每次启动“整包编完又立刻丢弃”与内存内冗余编解码；补齐 `load_app` 原始输入快速前门缓存 | `auto-lang/experimental/ace/crates/{av,av-core,artifacts}`、`auto-ui/crates/auto-ui-runtime` | `SP1-A` (`auto-lang` `PLAN-1305`)、`SP1-B` (`auto-lang` `PLAN-1305` + `auto-ui` `PLAN-160`)、`SP1-B2` (`auto-ui` `PLAN-161`)、`SP1-C`（已验收） | `auto-edit` 二次热重启实测降至 **`2.274s`**（达标 `<= 3s`，基线 `38.8–42.4s`，提速 ~17×）；冷启消除冗余 `encode→decode`（`95ms`）；全部 `auto-edit` E2E 全绿 |
| **Phase 2**<br/>中期（2～4 周）<br/>**已完成** | **恢复 AV 真解释器形态**：Tier A 声明骨架 + `AGE` 按 handler/view 懒脱糖 + 运行时 `CompileLazy` 桩 | `auto-lang/experimental/ace/crates/{core,lowering,av,av-core}`、`auto-ui/crates/auto-ui-runtime` | `SP2-A` (`auto-lang` `PLAN-1308`)、`SP2-B` (`auto-lang` `PLAN-1309`)、`SP2-C` (`auto-ui` `PLAN-162` + `auto-lang`)、`SP2-D`（已验收） | `auto-edit` 空缓存冷启 **`3.616s`**（基线 `38.1s`，提速 ~10.5×）；热重启 **`1.298s`**；**`98.5%`** 未触达 handler（`133/135`）启动零编译（`G-DEMAND` + `G-ORD` + 3 项 E2E 全绿） |
| **Phase 3**<br/>中长期（4～8 周） | **全语言查询引擎统一与全量管线替代**：`source-query` 扩至全 `Auto` + `AGE`、去扁平化与文本预处理退役、统一驱动 `AV`/`AC`/`-r rs` | `auto-lang/experimental/ace/crates/{source-query,core,lowering,av,a2x-*}`、`auto-ui/crates/auto-ui-runtime` | `SP3-A`、`SP3-B`、`SP3-C`、`SP3-D` | 单一前端驱动 `AV`（懒）+ `AC` / `-r rs` / `auto check`（急切），旧全量前端与 `ace_source_prep` 跨体文本重写清零；`G-EQ` 全绿 |

---

## 2. Phase 1：持久化缓存止血与 `FunctionCode` 复用闭环（短期）

### 2.1 目标与边界

- **核心问题解决**：解决 [live_session.rs](../../../experimental/ace/crates/av/src/age_package/live_session.rs) 中 `WidgetProgram::prepare` 每次重启从头对 ~2,660 个函数做全量 `verify_mir` + `encode` + `admit_bytes` 且退出即全丢弃的问题。
- **诚实边界（非目标）**：Phase 1 **尚不拆分冷启动时的整包前端编译**（即首次全清缓存冷启仍较慢，真正削减冷启工作量由 Phase 2 完成），但把二次启动、未改代码重开和包内 `FunctionCode` 持久复用路径先行建好。

### 2.2 候选工作包拆解

| 工作包 | 核心改造内容 | 主要落点文件 |
|---|---|---|
| **`SP1-A`：`WidgetProgram::prepare` 去冗余编码往返** | 为内存刚验证通过的 `MirModule` 拆分单函数单元后提供受检直装路径，不再强制启动主链路先做全量 `WireCodec::LegacyAbc.encode` 再立刻全量内存 `decode`；将 ABC 编码从“同步阻塞启动的必要步骤”降级为“缓存写盘的序列化动作”。 | [live_session.rs](../../../experimental/ace/crates/av/src/age_package/live_session.rs)、[cache.rs](../../../experimental/ace/crates/av/src/cache.rs) |
| **`SP1-B`：AGE 包单元接入 `ManagedStore` 持久化与恢复重验** | 复用 [cache.rs](../../../experimental/ace/crates/av/src/cache.rs) 的 `MIR_LAYER`（A08）/ `ABC_LAYER`（A09）与 `EnvelopeIdentity`、`UnitSidecar`，为 `WidgetProgram` 每个函数/handler 单元生成包含 `(owner, unit, profile, body+sig hash, callee sigs, tool/schema version, caps)` 的 `QueryKey`；建立包级 link manifest，命中时执行 `decode + verify_abc` 重验装载，损坏或版本错配自动回退重编。 | [cache.rs](../../../experimental/ace/crates/av/src/cache.rs)、[live_session.rs](../../../experimental/ace/crates/av/src/age_package/live_session.rs)、[live.rs](../../../../auto-ui/crates/auto-ui-runtime/src/ui/ace_package_bridge/live.rs) |
| **`SP1-C`：`auto-edit` 基准观测与 `G-CACHE` 验收** | 接入可观测命中率计数（`cache_hits / cache_misses / verify_abc_ms`）；验证 `auto-edit` 第一次冷启落盘 → 第二次热重启命中复用 → 单文件微调精确失效 → 缓存文件损坏/删除自愈；运行全部 `auto-edit` E2E 套件。 | `auto-ui-tool` CLI / `auto-edit` E2E 测试集 |

### 2.3 Phase 1 出口标准

1. **性能**：`auto-edit` `auto run -r av` 热重启耗时 **`<= 3s`**（基线 38–42s），缓存命中率在未改源码重启时达到 **100%**（除显式宿主动态输入）。
2. **安全**：人为篡改磁盘 cache 条目后能被 `verify_abc` 拒绝并安全重编，不触发未授权或崩溃；`G-CACHE` 全通过。
3. **回归**：`ape_diff_e2e.py`（14/14）、`ape_editor_tab_e2e.py`（10/10）、`smoke_t234_diff.py` 全绿。

### 2.4 Phase 1 实施完成记录（2026-12-08 已收官）

- **已合入主干的交付计划**：
  - `SP1-A` + `SP1-B`（`auto-lang`）：[PLAN-1305](../../plans/archive/1305-ace-phase1-widget-program-cache.md) 已归档并合入 `auto-lang/master`（`f14a6e06e4`）——新增 `admit_unit_mir` 消除冷启内存 `encode -> decode` 往返，并在 `ace-av` 实现基于 `ManagedStore` 的 `WidgetCacheStore`、`save_to_cache`、`restore_from_cache_or_miss` 与 `verify_abc` 篡改自愈。
  - `SP1-B`（`auto-ui`）：[PLAN-160](../../../../auto-ui/docs/plans/archive/160-ace-phase1-package-cache-and-single-compile.md) 已归档并合入 `auto-ui/master`（`f8b36502`）——消除 `PackageStateEngine::new_with_root` 启动重复编译并接入 `ManagedStore` 持久缓存。
  - `SP1-B2`（`auto-ui`）：[PLAN-161](../../../../auto-ui/docs/plans/archive/161-ace-phase1-load-app-raw-input-fast-cache.md) 已归档并合入 `auto-ui/master`（`ddccc7b1`）——为 `NodeDesktopBridge::load_app_in` 新增 `app-fast-v1` 原始输入快速缓存与 `read_watched_string` 全源清单收集，命中时对全部监听源文件执行字节 SHA-256 校验与目录集合核对，随后仍对 `ManagedStore` 全部单元运行完整 `verify_abc` 重验（保持 I-2 零放松），跳过热重启前 ~7.1s 的重复 `ace_source_prep` 与 `project_age_package_unit` 全量 CST 解析。
- **`SP1-C` 量化基准收据**（`auto-edit`：`11` 个 `.at` 文件、`14` 个被监听文件、`943` 个 `FunctionCode` 单元，`auto run -r av` 至 MCP 就绪）：
  - **Phase 1 前基线**：每次启动 `38.8s–42.4s`
  - **冷启动（空缓存）**：`38.102s`（`[ace-cache] MISS entry=app::app compile_ms=27589 units=943 written=943 reused=0 encode_ms=95 store_ms=2155` + `FAST-SAVE watched_files=14`）
  - **热重启（仅 `PLAN-160`，未加 `PLAN-161` 前）**：`11.192s`（`[ace-cache] HIT units=943 restore_verify_ms=1566 total_ms=1574`）
  - **热重启（`PLAN-161` 合入后）**：**`2.274s`**（`[ace-cache] FAST-HIT watched_files=14 hash_ms=0 verify_ms=939 total_ms=945`，较基线提速 **~17×**，满足 `<= 3s` 出口门）
- **`SP1-C` 端到端回归收据**（基于 `ddccc7b1` 重编后的 release `auto-ui-tool.exe`）：
  - `ape_diff_e2e.py`：**14/14 PASS**（`ALL PLAN-030 E2E CHECKS PASSED`）
  - `ape_editor_tab_e2e.py`：**10/10 PASS**（`ALL PLAN-031 E2E CHECKS PASSED`）
  - `smoke_t234_diff.py`：**ALL PASS**（`RESULT: ALL PASS`）

---

## 3. Phase 2：恢复 AV 真解释器——Tier A 声明骨架 + 按需脱糖 + `CompileLazy`（中期）

### 3.1 目标与边界

- **核心问题解决**：把 AV 从“启动时把所有文件/handler 全编完才跑第一行”扭转为真正的**V8 式按需解释执行**——冷启动只扫 Tier A 顶层骨架与入口闭合链路（`App.init` + 首屏 `view`），`editor_store.at` 上百个未点开的 handler 和未打开的模态/子视图在启动阶段**零体解析、零降阶、零字节码生成**；首次触发时通过 `CompileLazy` 桩触发完整静态检查并落盘复用。

### 3.2 候选工作包拆解

| 工作包 | 核心改造内容 | 主要落点文件 |
|---|---|---|
| **`SP2-A`：`av-core` `ProgramSnapshot` `CompileLazy` 桩与动态全局表** | 在 [program_snapshot.rs](../../../experimental/ace/crates/av-core/src/program_snapshot.rs) 中将静态固定 `bindings` 扩展为支持 `LazySlot(LogicalUnitKey)`；在 [av.rs](../../../experimental/ace/crates/av-core/src/av.rs) 分派 `CalleeRef::Import` 时遇到 `LazySlot` 触发宿主回调 `LazyCompileHook`（先查 `ManagedStore` 命中重验，未命中则编译该单函数并落盘），随后原子挂接新 `FunctionCode` 并续跑，**保留当前已初始化的 `store` 细胞与在途帧**；同步将全局变量索引升级为追加式 `GlobalTable`（取消启动前冻结整包 `MirModule.globals` 的强制前置）。 | [program_snapshot.rs](../../../experimental/ace/crates/av-core/src/program_snapshot.rs)、[av.rs](../../../experimental/ace/crates/av-core/src/av.rs) |
| **`SP2-B`：Tier A 模块声明骨架扫描器（`ModuleItemTree`）** | 在 `ace-core` 构建按模块按需触发的浅层扫描器：仅解析顶层 `use`/`type`/`enum`/`store`/`fn` 头/`ext`/`spec` 头，遇到 `{ ... }` 函数体、handler 体与 `view` 块按括号平衡切片保留 `(ModuleId, LocalSpan, body_hash)`，跳过体解析；建立跨模块增量 `ExportMap` 与 `NegativeDep`，严格保障前向引用、`ext` 查找与重定义检测的顺序无关性。 | `experimental/ace/crates/core/src/source/`（`cst/`、`modules/`、[binding.rs](../../../experimental/ace/crates/core/src/source/packages/binding.rs)） |
| **`SP2-C`：`AGE / AutoUI` 组件 Schema 与按 Handler/View 懒脱糖** | 拆解 [age_package.rs](../../../experimental/ace/crates/core/src/source/age_package.rs) 与 [widget_runtime.rs](../../../experimental/ace/crates/core/src/source/age_package/widget_runtime.rs)：`add_widget_runtime_state` 只注册组件 Schema（`model` 字段、`msg` 变体、绑定 store 布局）与各 handler/timer/watch 的 `LazySlot` 存根；启动期仅脱糖、校验、降阶并编译 `App.init` 与首屏渲染链路，所有交互 handler 延后至用户事件首次派发时经 `CompileLazy` 脱糖并编译缓存。 | [age_package.rs](../../../experimental/ace/crates/core/src/source/age_package.rs)、[widget_runtime.rs](../../../experimental/ace/crates/core/src/source/age_package/widget_runtime.rs)、[live_session.rs](../../../experimental/ace/crates/av/src/age_package/live_session.rs) |
| **`SP2-D`：真实应用双门验收（`G-DEMAND` + `G-ORD` + 冷启延迟）** | 将 `PLAN-828` [session.rs](../../../experimental/ace/crates/av/src/session.rs) 的 11 阶段 per-function 计数器扩展接入 `AGE/AutoUI` 会话：硬断言冷启动阶段未触达 handler 与未 `use` 模块体计数器为 `0`；编写乱序点击/事件派发序列测试验证顺序无关等价性；实测 `auto-edit` 全清缓存冷启首帧耗时与单次 handler 首次点击编译卡顿（须可感知顺畅）。 | [session.rs](../../../experimental/ace/crates/av/src/session.rs)、`auto-edit` E2E & 基准套件 |

### 3.3 Phase 2 出口标准

1. **结构门（`G-DEMAND`）**：`auto-edit` 全清缓存冷启动至首帧可见时，至少 **70%+ 未触达 `on` handler** 的 `resolve`/`typecheck`/`verify_hir`/`mir_lower`/`verify_abc` 计数严格为 **`0`**。
2. **性能门**：`auto-edit` **全清缓存冷启动至首帧渲染 `<= 3–5s`**（视首屏表达式体积进一步收敛）；首次点击任意冷 handler 的单单元按需编译完成即可渲染响应，且第二次启动/点击零重编直接复用 Phase 1 缓存。
3. **顺序门（`G-ORD`）**：随机化用户操作顺序（例如先点 Diff 再切 Tab vs 先切 Tab 再点 Diff）产生的 `TypeId`、`FunctionCode` 语义与 UI 终态完全一致。

### 3.4 Phase 2 分步实施进度

- **`SP2-A`（已完成）**：[PLAN-1308](../../plans/archive/1308-ace-phase2-sp2a-lazy-snapshot-and-globals.md) 已归档并合入 `auto-lang/master`（`b3d0602733`）——在 `ace-av-core`（[lazy.rs](../../../experimental/ace/crates/av-core/src/program_snapshot/lazy.rs)、[program_snapshot.rs](../../../experimental/ace/crates/av-core/src/program_snapshot.rs)、[av.rs](../../../experimental/ace/crates/av-core/src/av.rs)）实现零 `unsafe` `AppendOnlySlots<T>`、`BindingTarget::Lazy`、`LazyCompileHook` 事务性准入与重入防护、`ProgramSnapshot::link_lazy`、追加式 `GlobalTable` 及事务回滚同步，并暴露 `is_materialized` / `lazy_compile_count` / `materialized_lazy_names` 观测接口；`ace-av-core` 196/196 PASS（含 8 组新增懒加载测试）且 `ace-av --lib` 57/57 PASS。
- **`SP2-B`（已完成）**：[PLAN-1309](../../plans/archive/1309-ace-phase2-sp2b-tier-a-item-tree.md) 已归档并合入 `auto-lang/master`（`d9e91ec60a`）——在 `ace-core`（[item_tree.rs](../../../experimental/ace/crates/core/src/source/item_tree.rs)）实现零新增依赖、注释/字符串/`f"..."` 感知的括号平衡 Tier A 声明骨架扫描器 `scan_module_item_tree`、`stub_untouched_handlers`（保留源码行号的未触达 handler 桩化）、以及顺序无关的 `IncrementalPackageIndex`（`ExportMap` / `ExtIndex` / `NegativeDep` / `ModuleUpdateDiff`）；`item_tree` 8/8 PASS（含真实 `auto-edit` `editor_store.at` + `app.at` 扫描在 `0.02s` 内全过、未报错且提取 100+ `EditorStore` 与 50+ `App` handlers），`ace-av --lib` 57/57 PASS。
- **`SP2-C`（已完成）**：[PLAN-162](../../../../auto-ui/docs/plans/archive/162-ace-phase2-sp2c-lazy-bridge-and-skeleton-prep.md) 已归档并合入 `auto-ui/master`（`1357f0b2` / `1d9105b4`），联动 `auto-lang`（`12ebab5608`、`8fa106c881`、`0a20f2d102`、`c91793a758`、`3bca6fb2d0`）与 `auto-ui`（`b926ffaa`）——打通 `WidgetLazyMode::LazyStartup` / `SingleHandler` 懒脱糖与 `CompileLazy` 桩、预桥接 `ModuleItemTree` 骨架投影（[ace_route.rs](../../../../auto-ui/crates/auto-ui-runtime/src/ui/ace_route.rs)、[ace_back_api.rs](../../../../auto-ui/crates/auto-ui-runtime/src/ui/ace_back_api.rs)、[ace_widget_packages.rs](../../../../auto-ui/crates/auto-ui-runtime/src/ui/ace_widget_packages.rs)）、在 `LazyStartup` 与 `SingleHandler` 路径跳过静态场景回放函数生成（[frontdoor.rs](../../../experimental/ace/crates/core/src/source/cst/frontdoor.rs)、[binding.rs](../../../experimental/ace/crates/core/src/source/packages/binding.rs)）、并在 [live.rs](../../../../auto-ui/crates/auto-ui-runtime/src/ui/ace_package_bridge/live.rs) 保障快速 HTTP 挂起事件的 FIFO 公平调度；另同步完成 Plan 1299 `.await` → `.wait` 跨仓适配（`auto-ui` `c8b67b11`，`auto-edit` `b46d850`）。
- **`SP2-D`（已完成，2026-12-09 验收）**：
  - **结构与延迟实测（`auto-edit`，空缓存冷启 `auto run -r av`）**：
    - `COLD_START_SEC = 3.616s`（相对 Phase 1 末冷启 `38.102s` 与 `AUTO_AV_LAZY=0` 实测 `39.717s` 提速 **10.5×–11×**；`compile_ms = 547ms`，`discover_ms = 1041ms`，`back_api_ms = 4ms`）
    - `WARM_RESTART_SEC = 1.298s`（`[ace-cache] FAST-HIT verify_ms = 306 total_ms = 311`）
    - `G-DEMAND`：`[ace-lazy] STARTUP entry=app::app total_handlers=135 eager=2 lazy_stubs=133 untouched_pct=98.5%`
    - 按需单 handler 冷点击：`DiffNext` 编译 `172ms` / 点击至状态落定 `0.423s`（`hunk_idx = 1`），`DiffToggleView` 编译 `182ms` / 点击至状态落定 `0.470s`（`vmode = inline`, `irows = 24`）
  - **单测与 `auto-edit` 端到端全绿收据**：
    - `ace-core`：`item_tree` 8/8 PASS、`age_package` 12/12 PASS；`ace-av --lib` 63/63 PASS（含 `g_demand_cold_start_leaves_untouched_handlers_uncompiled` 与 `g_ord_dispatch_order_independence`）；
    - `auto-ui-runtime --features ace-bridge`：`ace_route` 8/8 PASS、`ace_package_bridge` 2/2 PASS、`plan111_package_text_input` 1/1 PASS、`plan143_package_view_compat` 1/1 PASS、`ace_widget_packages` 13/14 PASS（1 项 `photo_gallery_loads_asset_browser_dependencies` 因仓库既有示例 `examples/ui/029-photo-gallery/src/front/app.at` 残留 `.await` 语法提前被拒绝，与 Phase 2 无关）；
    - `auto-edit` 三套端到端回归（基于最终 release `auto-ui-tool.exe`）：`ape_diff_e2e.py`（`ALL PLAN-030 E2E CHECKS PASSED`，冷启 4.196s）、`ape_editor_tab_e2e.py`（`ALL PLAN-031 E2E CHECKS PASSED`，冷启 4.628s）、`smoke_t234_diff.py`（`RESULT: ALL PASS`，37/37，持久化缓存路径）。
- **下一步**：开启 **Phase 3**（`SP3-A..D` 全语言查询引擎统一与全量管线退役）。

---

## 4. Phase 3：全语言查询引擎统一与全量管线收口替代（中长期）

### 4.1 目标与边界

- **核心问题解决**：彻底告别“标量子集走 `source-query` + `PLAN-828`、全语言和 `AGE` 仍残留旧全量逻辑和 `ace_source_prep` 全文本预处理”的分裂态，使一套扩面后的增量流式查询引擎同时成为 `AV`（懒驱动）、`AJ`（热点升级）、`AC` / `auto check` / `-r rs`（急切收敛驱动）的唯一语义上游。

### 4.2 候选工作包拆解

| 工作包 | 核心改造内容 | 主要落点文件 |
|---|---|---|
| **`SP3-A`：`ace-source-query` 全类型扩面与单函数验证/降阶统一** | **已完成（`PLAN-1312`）**：① [type_interner.rs](../../../experimental/ace/crates/core/src/source/type_interner.rs) 落地内容寻址 `GlobalTypeInterner` / `PortableType` / `TypeId`（覆盖全部 26 种 `VT` 变体，满足 `G-ORD` 且带限界二进制编解码）；② [full_facts.rs](../../../experimental/ace/crates/source-query/src/full_facts.rs) 落地 `FullFnSigFacts`/`FullBodyFacts` 与独立 `"S1312"` `ManagedStore` 持久层（不干扰标量 `"S934"`）；③ [verify.rs](../../../experimental/ace/crates/core/src/verify.rs) 新增 `verify_auto_language_function`、`verify_auto_language_age_function`、`verify_foreign_auto_language_function`（保持 `I-2` 闭包上下文门禁）；④ [hir_adapter.rs](../../../experimental/ace/crates/lowering/src/hir_adapter.rs) 新增 `lower_function_auto_unit_checked` 与 `lower_function_age_unit_checked`，通过 `ace-lowering` 与 `ace-av` 单函数对比全量执行等价门（`G-EQ`）。 | [type_interner.rs](../../../experimental/ace/crates/core/src/source/type_interner.rs)、[full_facts.rs](../../../experimental/ace/crates/source-query/src/full_facts.rs)、[verify.rs](../../../experimental/ace/crates/core/src/verify.rs)、[hir_adapter.rs](../../../experimental/ace/crates/lowering/src/hir_adapter.rs) |
| **`SP3-B`：查询化泛型实例化与包图彻底去扁平化** | **已完成（`PLAN-1313`）**：① [resolve_instances.rs](../../../experimental/ace/crates/core/src/source/resolve_instances.rs) 与 [resolve.rs](../../../experimental/ace/crates/core/src/source/resolve.rs) 新增作用域感知 `discover_auto_instance_calls_for_owners`；② [instances.rs](../../../experimental/ace/crates/source-query/src/instances.rs) 升级为脏调用者 + 新实例 worklist 增量调度（`AutoInstanceMetrics`），[generic_query.rs](../../../experimental/ace/crates/source-query/src/generic_query.rs) 落地单点查询 `GenericQuerySession`（`query_fn_instance` / `query_enum_instance`）及 `"S1313"` `ManagedStore` 持久层；③ [graph.rs](../../../experimental/ace/crates/core/src/source/packages/graph.rs) 落地去扁平惰性包图 `LazyPackageGraph`，全流程原生 `(ModuleId, LocalSpan)` 定位并按可达 `use` 子图局部计算 `SubgraphInitPlan`（满足 `G-DEMAND` / `G-ORD` / `G-EQ`）。 | [resolve_instances.rs](../../../experimental/ace/crates/core/src/source/resolve_instances.rs)、[generic_query.rs](../../../experimental/ace/crates/source-query/src/generic_query.rs)、[graph.rs](../../../experimental/ace/crates/core/src/source/packages/graph.rs) |
| **`SP3-C`：`auto-ui` `ace_source_prep.rs` 跨体文本重写收敛与退役** | **`auto-lang` 底座已完成（[PLAN-1314](../../plans/archive/1314-ace-phase3-sp3c-native-style-and-syntax-absorption.md)），`auto-ui` `PLAN-163` 待推进**：`ace-core` 侧已落地三类基础支撑：① [item_tree.rs](../../../experimental/ace/crates/core/src/source/item_tree.rs) 与 [graph.rs](../../../experimental/ace/crates/core/src/source/packages/graph.rs) 新增 `StyleDefKind`、`parse_style_def_decl`、`instantiate_style_template`、`resolve_local_styles_from_tree` 与按需跨模块 `LazyPackageGraph::resolve_style_literal` / `resolve_module_styles`；② [item_tree.rs](../../../experimental/ace/crates/core/src/source/item_tree.rs) 新增 `ModelFieldSkeleton`、`scan_model_field_skeletons`、`extract_pure_store_skeleton` 与 `ModulePrepAudit`（`audit_module_prep` / `is_native_clean`）；③ [fstr.rs](../../../experimental/ace/crates/core/src/source/fstr.rs)、[project.rs](../../../experimental/ace/crates/core/src/source/cst/project.rs) 与 [widget_lists.rs](../../../experimental/ace/crates/core/src/source/age_package/widget_lists.rs) 原生吸收 `view { ... }` 普通 `"${expr}"` 插值及 `button ident { ... }` 裸标签语法（并修复重投影保留原 `source_hash`）。下一步由伴随计划 `auto-ui` `PLAN-163` 完成 [ace_source_prep.rs](../../../../auto-ui/crates/auto-ui-runtime/src/ui/ace_source_prep.rs) 对干净模块的旁路与遗留改写退役。 | [item_tree.rs](../../../experimental/ace/crates/core/src/source/item_tree.rs)、[graph.rs](../../../experimental/ace/crates/core/src/source/packages/graph.rs)、[fstr.rs](../../../experimental/ace/crates/core/src/source/fstr.rs)、[project.rs](../../../experimental/ace/crates/core/src/source/cst/project.rs)、[widget_lists.rs](../../../experimental/ace/crates/core/src/source/age_package/widget_lists.rs)、[ace_source_prep.rs](../../../../auto-ui/crates/auto-ui-runtime/src/ui/ace_source_prep.rs) |
| **`SP3-D`：Eager Driver 切换、旧全量管线退役与 `AJ` 契约对接** | 将 [modules/packages.rs](../../../experimental/ace/crates/source-query/src/modules/packages.rs)、`AC`、`auto check` 与 `-r rs`（[Design 60](../60-ace-rust-route.md)）全部切换至同一查询引擎的 Eager Driver；对照旧全量前端跑通 **G-EQ（全量等价门）** 后正式删除旧全量批处理前门与 `ace_source_prep` 文本重写残余；冻结从 `ManagedStore` 消费已验证 `MirUnit`/`FunctionCode` 进入 **AJ（T1/T2）** 的衔接接口。 | [modules/packages.rs](../../../experimental/ace/crates/source-query/src/modules/packages.rs)、`experimental/ace/crates/{core,a2x-*}` |

### 4.3 Phase 3 出口标准

1. **全量等价门（`G-EQ`）**：ACE 全部回归语料、标准库跨端套件与 `auto-edit` 在 Eager Driver 下产出的诊断、HIR/MIR 语义及 `-r rs` 生成结果与旧全量基准 100% 等价（无未声明的语义漂移）。
2. **全线增量收益**：不仅 AV 保持秒级懒启动，连带 `auto check` 与 `-r rs` 编辑单个函数后的增量重编仅重算受影响单元，全量旧批处理管线代码彻底退役。

---

## 5. 依赖拓扑、风险台账与防偏航护栏

### 5.1 跨阶段依赖拓扑

```mermaid
flowchart LR
    SP1A["SP1-A: 去冗余编码往返"] --> SP1B["SP1-B: ManagedStore 包持久化"]
    SP1B --> SP1C["SP1-C: 热重启/缓存验收"]

    SP1B --> SP2A["SP2-A: ProgramSnapshot CompileLazy 与追加 GlobalId"]
    SP2A --> SP2C["SP2-C: AGE Schema 与按 Handler 懒脱糖"]
    SP2B["SP2-B: Tier A 模块声明骨架扫描"] --> SP2C
    SP2C --> SP2D["SP2-D: G-DEMAND 与 G-ORD 双门验收"]

    SP2B --> SP3B["SP3-B: 查询化泛型与去扁平包图"]
    SP2C --> SP3C["SP3-C: ace_source_prep 收敛退役"]
    SP3A["SP3-A: source-query 全类型扩面与单函数验证"] --> SP3B
    SP3A --> SP3D["SP3-D: Eager Driver 切换与旧管线退役"]
    SP3B --> SP3D
    SP3C --> SP3D
```

> **并行提示**：Phase 2 中 `SP2-A`（`av-core` 运行时桩）与 `SP2-B`（`ace-core` 浅层骨架扫描器）写面正交，可由不同工作流并行推进；Phase 3 中 `SP3-A`（`source-query` 扩面）也可在 Phase 2 后期提前并行准备，`SP2-D` / `SP3-D` 则在各自核心接缝合入后串行验收收口。

### 5.2 风险台账与缓解措施

| 风险点 | 影响阶段 | 触发信号与危害 | 缓解与防偏航护栏 |
|---|---|---|---|
| **`ace_source_prep` 隐式跨体反推兼容性** | Phase 2–3 | 既有 `auto-ui` 示例或 `auto-edit` 旧代码依赖 `var xs = []` 无类型标注而靠全文件 `.push()` 反推，直接删掉导致编译失败 | 先扫描统计依赖跨体反推的字段清单，制定有序迁移规范或受控静态成员查询，在 E2E 与 `auto-ui` 全示例全绿前提下逐类退役，禁止静默退回 `Any`/`Dyn`。 |
| **懒链接期间的活帧与 `Rc` 引用一致性** | Phase 2 | 运行中触发 `CompileLazy` 修改 `ProgramSnapshot` 绑定表时破坏在途帧、闭包环境或 `store` 借用规则 | 严格沿用 `PLAN-828` [program_snapshot.rs](../../../experimental/ace/crates/av-core/src/program_snapshot.rs) 不可变快照与在途代际隔离原则，只在安全函数调用边界挂起并原子回填新槽位，禁止原地篡改活帧局部槽布局。 |
| **持久化缓存键遗漏构建工具链/语义版本** | Phase 1–3 | 更新 `auto-lang` 编译器或 `auto-ui` 运行时桥接后命中旧 `ABC` 缓存，引发隐蔽 ABI 或语义不匹配 | 强制将 `PRODUCER_ID`、编译产物 schema 版本、`MIR_SEMANTICS`/`ABC_SEMANTICS`/`AV_SEMANTICS`、capabilities 及依赖签名哈希全部纳入 `QueryKey`，且加载时必跑 `verify_abc`。 |
| **去扁平化坐标迁移遗漏 Span 还原** | Phase 3 | 诊断行号或 `UnitSidecar` 仍按旧拼接 `PackageSegment.start` 偏移计算，导致报错位置错乱 | 在 `SP3-B` 设立显式 span 归位专项测试（覆盖多模块跨文件诊断与源码变更重锚），保留原 `BoundPackages::locate` 对拍基线直至全切换。 |

### 5.3 下一步启动方式（进入实施规划）

当用户审阅并确认 [Design 76](../76-ace-demand-driven-streaming-pipeline.md) 与本三阶段路线文档后，按仓内标准工作流启动 **Phase 1**：

1. 在 `D:\autostack\auto-lang\docs\plans\` 查询最新 Plan 编号，按工作包 `SP1-A` / `SP1-B` / `SP1-C` 起草 L1 实施计划（`docs/plans/<NNN>-*.md`）；
2. 按规定建立独立 worktree（如 `git worktree add .worktree/plan-<NNN> -b plan-<NNN>`）实施、跑通 `G-CACHE` 与 `auto-edit` 实测基准；
3. 完成独立复审后归档合入主干，再按路线滚动开启 **Phase 2**（`SP2-A..D`）。
