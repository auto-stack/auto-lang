# M8 · 脱 RACE 净仓基线、隔离门禁与三路恢复台账（Spark Linux ARM64）

[PLAN-1507](../plans/1507-m8-a1-clean-candidate-baseline-and-race-isolation-gate.md) · [M8 专项路线图](../design/strategy/v06-m8-delivery-roadmap.md) · [M7 统一自举签收清单 (`v0.6-M7`)](m7-bootstrap-signoff-checklist.md) · [M6 服务清单](m6-service-inventory.md) · [M6 统一服务签收清单](m6-service-signoff-checklist.md) · [Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover) · [平台分工 M8/M8.5](../design/strategy/v06-m4-m13-platforms.md#m8) · [1441 依赖指南](aace-module-dependencies.md) · [Parser-022](../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md)

> **定位与红线声明**：本台账是联合 **v0.6-M8（脱 RACE 净仓与 AACE Spark 全能力产品候选）** 的唯一单点事实基线与隔离门禁合同。M8 全期仅在 **Spark Linux ARM64（`aarch64-unknown-linux-gnu`）** 执行研发、验证与联合签收；**产品默认保持 `RACE`**、AACE 显式启用（`--ace-impl=auto` / `AUTO_ACE_IMPL=auto`）、`aace-dev` 只读保留；M8 的“隔离/退役”严格针对 **AACE 候选的构建输入、运行路径、依赖闭包与缓存身份**，主仓盘上 RACE 与 5 份旧手写语法机源码（`syntax_{program,lexer,parse,grammar_data,frontend}.at`）继续零删改保留以支撑生产默认与独立对照；跨端验证（Aunix ARM64 KVM / Windows x64 / VMware Aunix x64）、产品默认切换与物理删码严格归 **[M8.5（A → B → C → D → E）](../design/strategy/v06-m4-m13-platforms.md#m85)**。本文全部提交哈希、依赖锁 SHA-256、源码统计与残留边计数均由 [m8_isolation_audit.py](../../scripts/m8_isolation_audit.py) `--freeze-baseline` 实盘采集（`$P/m8-a1/baseline.json`，Schema `m8.baseline-inventory/1`），**零编造、零美化**。

---

## 1. M8 起步跨仓冻结基线（`m8.baseline-inventory/1`）

### 1.1 五仓实测提交与 `Cargo.lock` 身份

| 仓库 | 访问策略 | 冻结基线 / 标签身份 | 主分支 (`default_branch`) 提交 | 当前检出 `HEAD` (`branch`) | `Cargo.lock` SHA-256（前 16 位 / 完整值见 `baseline.json`） |
|---|---|---|---|---|---|
| `auto-lang` | M8 主研发仓 | `v0.6-M7` = `ec0e41fe15` · M8 起步基面 `ef20f55029` | `master` (`ef20f5502981f46b…` 起步) | `plan-1507-dev@ef20f55029` | `5cc066a37f65ab6fbdbeec9fc568a649df8c050a5d3e0a2843f5928a95e9aaaa` |
| `auto-parser` | 只读协同仓 | `v0.6-M7` = `9387ff8745`；**M8-A2 协同升级 `main@58dfaa8437`**（分页 `hints`/`kids`、`var chunk`、拆分 `gx_run_pipeline` 使 `av-core` 校验 `6.71 MiB <= 16 MiB`）；**`v0.6-M8` 终章同步 `Parser-022` T-05 落 `main@d167ed8917`** | `main@d167ed8917`（代码定版 `58dfaa8437e86ce0…`，起点 `9387ff8745`） | `main@d167ed8917` | `e33f47a62a0d4be5f1cfaf0cabdb25ee9507015da83c0143189a8848b6eca640` |
| `auto-ui` | 只读外仓（严禁触碰 WIP 分支） | `v0.6-M3.5` = `e24eec1c91`；M8 只读隔离复验认 `master` | `master@05c8068f511bc04f…` | `spark-desktop-parity@8909a68b72`（WIP 未采） | `master`: `c2ce1706a37b7858…`（WIP 盘上 `fbb074af3511607b…` 不作为 M8 锁） |
| `auto-man` | 只读外仓 | `v0.6-M3.5` = `ab21959abd` | `master@599270eb59ebb914…` | `master@599270eb59` | `3053ae6ce92f118c2dba64be7ebdc42f078854fcd83f7a1dbb29037db8619c08` |
| `auto-os` | 只读外仓（严禁触碰 WIP 分支） | `v0.6-M3.5` = `c748e1d066`；M8 只读隔离复验认 `main` / `v0.6-M3.5` | `main@5c9024a85b4b68dd…` | `spark-desktop-parity@dca395aba1`（WIP 未采） | `main`: `e41994c74429917d…`（WIP 盘上 `322a438298da99af…` 不作为 M8 锁） |

### 1.2 纯 Auto 核心资产实测体量与聚合哈希

| 组件 / 目录 | `.at` 文件数 | 总行数 | 总字节数 | 聚合 SHA-256（前 16 位） | 说明 |
|---|---:|---:|---:|---|---|
| `aac/`（`auto-lang` 全树） | `83` | `69,197` | `3,418,388` | `3a8f26c43780cdef…` | 含语义/HIR/MIR/支持/驱动与盘上保留的 5 份旧手写语法机 |
| `aav/`（纯 Auto 字节码执行器） | `7` | `7,662` | `298,043` | `c839aaec113d2b86…` | 0 RACE 回落、0 过渡桥、0 手写语法导入 |
| `aa2r/`（纯 Auto Rust 发射器） | `5` | `6,726` | `293,174` | `b7316107dd456461…` | 0 RACE 回落、0 过渡桥、0 手写语法导入 |
| `auto-parser/bootstrap/auto-parser-auto/`（`Parser-022` 10 核心模块） | `10` | `7,831`（M7 起点 `7,033`） | — | `auto-parser@58dfaa8437` | `grammar_frontend_gen.at` + `gx_*.at`（40/40 与 Rust 逐字节一致，且 `Gen1==Gen2==Gen3` 纯 AAC 直编 0 字节差） |
| `tests/aac-syntax/fixtures/aace-frontend/aac/`（生成式 5 模块） | `5` | `22,589` | `903,826` | `937a2a0d27820ec7…` | `aace_frontend_rt.at` + `aace_gen_{kinds,lexer,parser,ast}.at` |

### 1.3 盘上手写语法机源码完好保留实证（直到 M8.5-E 严禁删改）

| 盘上路径 | 行数 | 字节数 | SHA-256 | 状态 |
|---|---:|---:|---|---|
| `aac/syntax/syntax_program.at` | `1,849` | `53,369` | `73dcd19160d78f16aa9c0fee6c390f116a69f6b204dd06d720ebb5bbe02b20bd` | 盘上保留 · AACE 净仓禁止进入 |
| `aac/syntax/syntax_lexer.at` | `901` | `27,295` | `1b34ab8318f1202896c895ec12986dbf8950177fa004abea9727fa69806e29fe` | 盘上保留 · AACE 净仓禁止进入 |
| `aac/syntax/syntax_parse.at` | `2,944` | `107,278` | `fc08f468f364fec3058406c075fe142fb2eec8dad9f5131a3d08d10c33b08697` | 盘上保留 · AACE 净仓禁止进入 |
| `aac/syntax/syntax_grammar_data.at` | `2,775` | `390,518` | `50aba80ebff248e5f49d2edfa44e37b80c91c4a080c40162ac820d13a9a9eae6` | 盘上保留 · AACE 净仓禁止进入 |
| `aac/syntax/syntax_frontend.at` | `245` | `9,540` | `e7702ba0af8cc2a6733dc1572d47074ab54e7ce6bd11dd65c0f43d69ec86b466` | 盘上保留 · AACE 净仓禁止进入 |

### 1.4 M8 起点真实缺口与 M7 移交债务（绝不美化）

| 缺口 / 移交项 | 实盘量化基线（`ef20f55029`） | 归属收口计划 |
|---|---|---|
| `tests/aac-gen1/src/lib.rs::gen1_modules()` 残留手写语法文件 | 起点 **`5 / 5`** → **已清零 `0 / 5`**（`PLAN-1508` 切入 `generated-auto-av`，盘上 5 份手写源码零改动保留） | **PLAN-1508** (`M8-A2` ✅ 已关闭) |
| `tests/aac-gen1/src/lib.rs::gen1_compile_modules()` 残留手写入口 | 起点 **`true`** → **已清零 `false`**（`PLAN-1508` 切入生成式五模块） | **PLAN-1508** (`M8-A2` ✅ 已关闭) |
| `aac/semantics/typecheck.at` 对 `gx_crypto.at` 单处 `Str == str` 边界 | 起点阻碍 AAC 原生直编 → **已关闭**（`PLAN-1508` 1 行精准修复 + `auto-parser@58dfaa8437`，实证 `Gen1==Gen2==Gen3` 纯 AAC 直编 `auto-parser-auto.elf` `2,437,048 B` 0 字节差） | **PLAN-1508** (`M8-A2` ✅ 已关闭) |
| `crates/ace-frontend-autoparser` 过渡桥引用面 | **`10` 文件 / `184` 处命中**（含 `crates/core/Cargo.toml` 默认 feature `5` 处、`crates/core/src/source/cst/project.rs` `149` 处及 5 份波次测试）；中性门面 `crates/auto-host-runtime` = **`0`** | AACE 净仓零引用（**PLAN-1507** 门禁 + **PLAN-1510**） |
| `crates/auto-lang-ace-host/src/project.rs`（`631` 行 / `23,938` B / `6f1ec561af44…`） | 仓内 **`4` 文件 / `5` 处引用**（`debug.rs:39`、`lib.rs:58,718`、`project_script.rs:22`、`tests/p984_embed.rs:32`）；中性门面 `crates/auto-host-runtime` = **`0`** | 显式 AACE CLI/SDK 零引用（**PLAN-1510** + Batch 2） |
| `D-M7-B2-01..05` 静态 AAC 语义/HIR 债务 | 起点 **`8` 条**（`D-M7-B2-01`、`D-M7-B2-02`、`D-M7-B2-03`、`D-M7-B2-04`、`D-M7-B2-05`）→ **已清零 `0 / 8`**（`PLAN-1509` 全部 8 条转为真实 `PASS`，`KNOWN-DEBT-AND-RISKS.md` 已标 `CLOSED`） | **PLAN-1509** (`M8-A3` ✅ 已关闭) |
| 冻结手写语法 `while` 阻塞与 CL 边界终裁 | 起点 **`3` 条 `while`** → **已清零 `0 / 3`**（全量 752 行 CL 达 **`646 PASS / 4 FAIL / 102 named_gap / 0 adapter_error`**，0 误接受；`27` `M8-DIAG-TAXONOMY` + `1` `M8-COMPETING-ENTRIES` 精确五元组终裁，诚实保留 `67 AC-SCOPE-PYTHON`、`9 D-1144-01 DynValue`、`2` 域外探针） | **PLAN-1508** + **PLAN-1509** (`M8-A3` ✅ 已关闭) |
| 外仓断言与产品钩子对账 | `auto-ui` `ui290_v01`（PLAN-1482 前移拒控断言差额）已完成 **PLAN-1511 (`M8-B1` ✅)** 精确核验登记（见 [m8-ide-lsp-candidate.md](m8-ide-lsp-candidate.md)，待 `auto-ui` 合并后由 M8.5 改旧断言）；`CS-34`、`CS-35`、`CS-36`、`CS-37`（`SVC-13` 产品运行钩子）已完成 **PLAN-1513 (`M8-B3` ✅)** 只读跨仓实盘对账（见 [m8-install-upgrade-and-hooks.md](m8-install-upgrade-and-hooks.md)，保持默认 RACE 至 M8.5-E） | **PLAN-1511** (`M8-B1` ✅ 已核验) + **PLAN-1513** (`M8-B3` ✅ 已对账) |

---

## 2. 五类退役目标隔离边界表（构建输入 / 运行闭包 vs 盘上保留）

`scripts/m8_isolation_audit.py --audit-closure` 与 `scripts/aace-module-dependencies.py --check-m8-isolation` 强制把以下 5 类资产完全排除在 AACE 候选闭包与运行路径之外（任一命中即非零退出并输出具名错误码）：

| 编号与类别键 | 退役目标范围 | AACE 候选闭包/运行路径要求 | 盘上源码策略（M8 全期） | 审计错误码 |
|---|---|---|---|---|
| 1. `race_core_stack` | 手写 RACE 核心/语义/AV/A2X-Rust 主体（`ace-core`、`ace-av`、`ace-a2x-rust`、`ace-lowering`、`ace-source-query`、`ace-source-cte`、`auto-lang-ace-host`） | **0 依赖、0 链接、0 运行回落** | 盘上零删改保留（生产默认 RACE & 对照） | `M8_ISO_RACE_CORE_DEPENDENCY` / `M8-ISO-CARGO` |
| 2. `rust_project_rs` | Rust `crates/auto-lang-ace-host/src/project.rs` 与 `auto_lang_ace_host::project` | **0 引用、0 入口回落**（显式 AACE 走纯 Auto 工程检查） | 盘上零删改保留（RACE 工程检查） | `M8_ISO_RUST_PROJECT_RS` / `m8.isolation.neutral-facade` |
| 3. `autoparser_bridge` | `crates/ace-frontend-autoparser` 过渡桥 crate | **0 声明、0 传递依赖、0 符号调用** | 盘上零删改保留（RACE 默认 feature） | `M8_ISO_AUTOPARSER_BRIDGE` |
| 4. `rust_generator_cli` | Rust 版生成器（`auto-parser` Rust CLI、`aace_codegen.rs`、`auto-parser/crates/auto-parser`） | **0 构建输入、0 生成调用**（AACE 候选仅由纯 Auto `auto-parser-auto` 生成） | 盘上保留供对比与 M8.5 前校验 | `M8_ISO_RUST_GENERATOR_CLI` |
| 5. `handwritten_syntax` | 盘上手写语法机 5 文件（`syntax_{program,lexer,parse,grammar_data,frontend}.at`）及任意 `use app.syntax_*` 导入 | **0 文件入包、0 `use app.syntax_*` 边**（统一由生成式 5 模块驱动） | 5/5 盘上字节零改动保留，物理删码归 **M8.5-E** | `M8_ISO_HANDWRITTEN_SYNTAX_FILE` / `M8_ISO_HANDWRITTEN_SYNTAX_IMPORT` |

此外，隔离审计同步强制两条横切卫生红线：
- **零符号链接**：闭包目录内符号链接数恒为 `0`（违例码 `M8_ISO_SYMLINK`）；空目录必拒（`M8_ISO_EMPTY_CLOSURE`）。
- **RACE / AACE 跨轨缓存身份隔离**：缓存键必须显式携带 `ace_impl`（恒为 `"auto"`）、`frontend_identity` 与 `target_triple`（`aarch64-unknown-linux-gnu`），且 `shared_with_race == false`、`cache_namespace` 与 `race_cache_namespace` 物理不重叠、不嵌套、不同键（违例码 `M8_ISO_CACHE_KEY_INVALID` / `M8_ISO_CACHE_KEY_COLLISION`）。

---

## 3. 允许保留的 M6 原生服务白名单（`SVC-01`～`SVC-14`）

脱 RACE 不等于取消 M6 统一原生宿主/链接/FFI 服务；AACE 净仓候选仅允许显式依赖下表中标记为 **允许保留** 的服务与中性/运行库 crate（`ALLOWED_NATIVE_CRATE_WHITELIST`），未列白名单或误列已退役 RACE 服务（`SVC-04`、`SVC-07`）均报 `M8_ISO_UNWHITELISTED_SERVICE`：

| 服务键 | 服务说明 | M8 AACE 候选判定 | 允许进入白名单的原生/中性 crate 或工具 |
|---|---|---|---|
| `SVC-01` | 前端装配与离线 SDK 打包 | **允许保留**（纯 Auto `auto-parser-auto` + 文件交接） | `auto-host-runtime` |
| `SVC-02` | 工程诊断与长驻持有会话（`M5PS/1` / `M4PC/1`） | **允许保留**（纯 Auto `project_session.at` + 中性客户端） | `auto-host-runtime`、`auto-diagnostics` |
| `SVC-03` | 语义查询与 F/T 分层模块 | **允许保留**（纯 Auto F/T 模块，脱 `ace-source-query`） | `auto-host-runtime` |
| `SVC-04` | RACE CT 准备与调度（`ace-source-cte` 过渡服务） | **已排除（RACE 专用）**（AACE 改由纯 Auto AAC + AAV CTE + `SVC-05`） | —（禁止入 AACE 闭包） |
| `SVC-05` | 受限本地桥与 `AQ01`/`AR01` 交换 | **允许保留**（受限原生本地服务） | `ace-aac-bridge` |
| `SVC-06` | Native 机器发射与静态 ELF64 链接（Cranelift + LLD） | **允许保留**（原生后端与静态运行库） | `ace-native`、`ace-{collections,text,data,typed-entry,sched}-runtime`、`ld.lld` |
| `SVC-07` | RACE AV 字节码执行与降级参考（`ace-av` / `ace-lowering`） | **已排除（RACE 专用）**（AACE 改由纯 Auto `aav/` 接管） | —（禁止入 AACE 闭包） |
| `SVC-08` | Gen1 外部声明准入与受检 ABC 重验 | **允许保留**（`foreign_contract.at` + `m6.foreign-approval/1`） | `ace-aac-bridge`、`ace-native`、`auto-host-runtime` |
| `SVC-09` | 宿主反向调用、`M4CE/1` 与四源中立诊断 | **允许保留**（中立宿主契约 `auto.service-diagnostic/1`） | `auto-host-runtime`、`auto-diagnostics`、`auto-atom`、`auto-val` |
| `SVC-10` | 原生异步端口、`CancelScope` 与回调租约 | **允许保留**（零 CRT 静态异步运行库） | `ace-collections-runtime`、`ace-native` |
| `SVC-11` | AA2R 生成 Rust 工程运行库（`a2r-std`） | **允许保留**（纯运行时库，零前端依赖） | `a2r-std`、`auto-host-runtime` |
| `SVC-12` | AutoABI 双向 FFI 绑定与封送 | **允许保留**（独立绑定生成与 ABI 适配） | `auto-bindgen`、`auto-host-runtime` |
| `SVC-13` | 中立实现选择（`--ace-impl`）与产品运行钩子（`CS-34..37`, `CS-43`） | **允许保留**（`CS-34..37` 随 M8-B3/M8.5 对账） | `auto-host-runtime`、`auto-ace-session`、`auto-ace-config` |
| `SVC-14` | 外仓宿主采用契约（`auto-ui` / `auto-parser` / `auto-man` / ROS2 `ForeignView`） | **允许保留**（外仓只读隔离复验，不代外仓签收） | `auto-host-runtime` |

---

## 4. M8 产品消费面清单与三批依赖图

### 4.1 产品消费面清单

| 消费面 | 覆盖能力与代表负载 | 脱 RACE 验收要点 | 归属批次 / 计划 |
|---|---|---|---|
| **全主体生成式前端 & 生成器直编** | `aac/` 全编译器闭包 + `auto-parser-auto` 10 模块原生自编译 + `Gen2 == Gen3` 0 字节固定点 | `gen1_modules()` / `gen1_compile_modules()` 0 手写语法机、`gx_crypto.at` `Str == str` 关闭 | Batch 1 · **PLAN-1508** |
| **静态 AAC 语言债务清零** | `D-M7-B2-01..05`（8 案）+ `3` 条 `while` + `27` 诊断映射 + `1` `entry-script` 终裁 | 全量 CL `reused = 0`、0 误接受、0 回归 | Batch 1 · **PLAN-1509** |
| **显式 AACE CLI / 工程 / 离线 SDK** | `--ace-impl=auto` 驱动 `check`/`run`/`build`/`emit-rust`/`gen-frontend` + 独立离线 Spark ARM64 SDK | 0 `project.rs`、0 `ace-frontend-autoparser`、默认 RACE 0 AACE 启动、错目标/缺件 fail-closed | Batch 1 · **PLAN-1510** |
| **IDE / LSP 增量会话** | `auto-ape` + 只读 `auto-ui` `auto-lsp`（UTF-16 诊断、增量编辑、定义/悬停/符号、错代/取消/重开） | 核销 `ui290_v01` 断言对齐、0 RACE 依赖 | Batch 2 · **M8-B1** |
| **UI / AGE 宿主与代表应用** | `age-ace-session`、`auto-ui-tools` + M3.5 首发 6 应用（Counter/Notes/Explorer/Launcher/AutoTerm/Settings） | `M4CE/1` + `InProcessServiceHost` 真业务链（非首发 24 入口 89 行不入 M8 门槛） | Batch 2 · **M8-B2** |
| **独立安装 / 跨版升级 / 回退 / 钩子** | 无源码树安装、跨版升级保用户数据、坏包/错目标拒控与整包回滚、`CS-34..37` 对账 | 保持产品默认 RACE、零残留 | Batch 2 · **M8-B3** |
| **1338 内存安全 & AMP 持久化** | `aac`/`aav`/`aa2r` 重放 1338（21/21）、AMP（57/57 + 26/26）、持久化崩溃恢复与恰好一次回收、ROS2 `ForeignView` | 脱 RACE 净仓下全绿 | Batch 2 · **M8-B4** |
| **三路独立恢复 & 联合签收 (`v0.6-M8`)** | 上一版 ACE / AA2R 零种子快照 / 冻结兼容 RACE 三路同摘要收敛 + 性能对照 + M8.5-A 迁移清单 | `m8.candidate-manifest/1` + `m8.three-path-recovery/1` 全通、`v0.6-M8` 打标 | Batch 3 · **M8-C1 / M8-C2** |

### 4.2 M8 三批依赖图

```
Batch 1 (底座与 CLI/SDK):
  PLAN-1507 (M8-A1 基线与隔离门禁) ──┬──► PLAN-1510 (M8-A4 净仓 CLI & 离线 SDK)
  PLAN-1508 (M8-A2 全主体生成式切入) ─┼──► PLAN-1509 (M8-A3 M7 债务清零 & CL 复跑)
                                     └──► PLAN-1510 (M8-A4)
Batch 2 (全能力产品消费面):
  PLAN-1509 + PLAN-1510 ──► M8-B1 (IDE/LSP) | M8-B2 (AGE/UI & 代表应用) | M8-B3 (安装升级) | M8-B4 (1338/AMP)
Batch 3 (三路恢复与签收):
  M8-B1..B4 ──► M8-C1 (三路独立恢复同摘要收敛) ──► M8-C2 (Spark 联合签收、M8.5-A 冻结清单与 v0.6-M8)
```

---

## 5. 两份核心 Schema 合同

### 5.1 M8 候选清单 Schema（`m8.candidate-manifest/1`）

由 `scripts/m8_isolation_audit.py::validate_candidate_manifest` 强校验（CLI：`--validate-manifest <file>` 或 `--audit-closure <dir> --manifest <file>`）：

```json
{
  "schema": "m8.candidate-manifest/1",
  "generated_at_utc": "2026-12-27T07:30:00Z",
  "target_triple": "aarch64-unknown-linux-gnu",
  "candidate_digest": "<64-hex SHA-256>",
  "isolation_passed": true,
  "policy": {
    "default_product_impl": "RACE",
    "aace_activation": "explicit-opt-in",
    "aace_dev_readonly": true,
    "handwritten_sources_preserved_on_disk": true
  },
  "source_baseline": {
    "auto_lang_commit": "<40-hex>",
    "auto_lang_cargo_lock_sha256": "<64-hex>",
    "auto_parser_commit": "<40-hex>",
    "auto_parser_cargo_lock_sha256": "<64-hex>"
  },
  "components": {
    "aac": { "files_count": 78, "sha256": "<64-hex>" },
    "aav": { "files_count": 7, "sha256": "<64-hex>" },
    "aa2r": { "files_count": 5, "sha256": "<64-hex>" },
    "auto_parser_auto": { "files_count": 10, "sha256": "<64-hex>" },
    "generated_frontend": { "files_count": 5, "sha256": "<64-hex>" }
  },
  "retained_native_services": [
    { "service_id": "SVC-05", "crates": ["ace-aac-bridge"] },
    { "service_id": "SVC-06", "crates": ["ace-native", "ld.lld"] },
    { "service_id": "SVC-09", "crates": ["auto-host-runtime", "auto-diagnostics"] }
  ],
  "excluded_retirement_targets": {
    "race_core_stack": { "count": 0, "isolated": true },
    "rust_project_rs": { "count": 0, "isolated": true },
    "autoparser_bridge": { "count": 0, "isolated": true },
    "rust_generator_cli": { "count": 0, "isolated": true },
    "handwritten_syntax": { "count": 0, "isolated": true }
  },
  "cache_isolation": {
    "ace_impl": "auto",
    "frontend_identity": "generated-auto-av@9387ff8745",
    "target_triple": "aarch64-unknown-linux-gnu",
    "shared_with_race": false,
    "cache_namespace": "cache/aace/aarch64-unknown-linux-gnu/generated-auto-av",
    "race_cache_namespace": "cache/race/aarch64-unknown-linux-gnu/race-default"
  }
}
```

### 5.2 三路独立恢复收据 Schema（`m8.three-path-recovery/1`）

由 `scripts/m8_isolation_audit.py::validate_three_path_recovery` 强校验（CLI：`--validate-recovery <file>`）。强制三路同时存在、种子种类与摘要两两独立、`isolated_env == true`、`cache_cleared == true`、三路 `produced_candidate_digest` **逐字节等于** `target_candidate_digest`，且每一路均附带通过的 `product`、`memory_safety_1338`、`amp_persistence` 三项重放收据：

```json
{
  "schema": "m8.three-path-recovery/1",
  "generated_at_utc": "2026-12-27T07:30:00Z",
  "target_triple": "aarch64-unknown-linux-gnu",
  "default_product_impl": "RACE",
  "target_candidate_digest": "<64-hex SHA-256>",
  "paths": {
    "previous_ace": {
      "isolated_env": true,
      "cache_cleared": true,
      "seed_kind": "verified-gen-n-minus-1-static-elf64",
      "seed_digest": "<64-hex>",
      "gen2_eq_gen3_zero_diff": true,
      "stages": [{ "name": "self-compile-gen2-gen3", "status": "pass" }],
      "produced_candidate_digest": "<exact match target_candidate_digest>",
      "replay_receipts": {
        "product": { "passed": true, "cases_passed": 12, "sha256": "<64-hex>" },
        "memory_safety_1338": { "passed": true, "cases_passed": 21, "sha256": "<64-hex>" },
        "amp_persistence": { "passed": true, "cases_passed": 83, "sha256": "<64-hex>" }
      }
    },
    "aa2r_zero_seed_rust_snapshot": {
      "isolated_env": true,
      "cache_cleared": true,
      "seed_kind": "aa2r-offline-rust-snapshot-zero-auto",
      "seed_digest": "<64-hex>",
      "zero_auto_binaries": true,
      "zero_handwritten_race": true,
      "stages": [{ "name": "cargo-offline-locked-release", "status": "pass" }],
      "produced_candidate_digest": "<exact match target_candidate_digest>",
      "replay_receipts": {
        "product": { "passed": true, "cases_passed": 12, "sha256": "<64-hex>" },
        "memory_safety_1338": { "passed": true, "cases_passed": 21, "sha256": "<64-hex>" },
        "amp_persistence": { "passed": true, "cases_passed": 83, "sha256": "<64-hex>" }
      }
    },
    "frozen_compatible_race": {
      "isolated_env": true,
      "cache_cleared": true,
      "seed_kind": "frozen-v06-m7-compatible-race-source",
      "seed_digest": "<64-hex>",
      "frozen_race_baseline_commit": "ec0e41fe152cca8fbc3209c75c796025e41bdeee",
      "stages": [{ "name": "historical-aace-stepwise-promote", "status": "pass" }],
      "produced_candidate_digest": "<exact match target_candidate_digest>",
      "replay_receipts": {
        "product": { "passed": true, "cases_passed": 12, "sha256": "<64-hex>" },
        "memory_safety_1338": { "passed": true, "cases_passed": 21, "sha256": "<64-hex>" },
        "amp_persistence": { "passed": true, "cases_passed": 83, "sha256": "<64-hex>" }
      }
    }
  }
}
```

---

## 6. 一键复验命令（PLAN-1507 门禁与负控）

在仓库根目录或专树 `~/.codex/worktrees/plan-1507` 下执行：

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1507"
mkdir -p "$P/tmp" "$P/m8-a1"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

# 1. 冻结 M8 起步跨仓基线与真实缺口扫描（产出 $P/m8-a1/baseline.json）
python3 -B scripts/m8_isolation_audit.py --freeze-baseline --out "$P/m8-a1"

# 2. 运行 M8 隔离审计与双 Schema 快速自测（正例 + 全部 5 类注入负控，<= 10.000s，零隐式构建）
python3 -B scripts/test_m8_isolation_audit.py

# 3. 既有 L01-L04 / M7 依赖门禁（100% 向后兼容）+ M8 中性门面与纯 Auto 净仓隔离门禁
python3 -B scripts/aace-module-dependencies.py --check
python3 -B scripts/aace-module-dependencies.py --check-m8-isolation

# 4. 既有 M7 门禁零回归（注：M7 旧脚本需在兄弟仓同级 auto-lang 主检出或能发现同级 auto-parser 处运行）
python3 -B scripts/test_m7_baseline_audit.py
python3 -B scripts/test_m7_c3_joint_verify.py
```

### 6.1 审计报告 Schema（`m8.closure-audit/1`）

`--audit-closure <dir> [--manifest <file>] --out <out_dir>` 产出 `closure-audit.json`（Schema `m8.closure-audit/1`），记录 `passed`（布尔值）、扫描文件/符号链接计数与全部违例列表（每条含具名 `code`、`category`、`where`、`detail`），任一违例即返回非零退出码。
