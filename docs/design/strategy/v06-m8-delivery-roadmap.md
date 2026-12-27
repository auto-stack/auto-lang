# 联合 M8 · 脱 RACE 净仓与 AACE Spark 全能力产品候选

2026-12-27 · r2 M8 联合签收完成（`v0.6-M8`） · [版本目标](../../roadmap-v0.6.md#joint-m4-m13) · [Design 78 §5](../78-v06-aace-and-product-architecture.md#cutover) · [平台分工](v06-m4-m13-platforms.md#m8) · [M8.5 双轨与替换](v06-m4-m13-platforms.md#m85) · [**M8 联合签收清单 (`v0.6-M8`)**](../../guides/m8-candidate-signoff-checklist.md) · [M7 统一自举签收清单 (`v0.6-M7`)](../../guides/m7-bootstrap-signoff-checklist.md) · [M6 统一服务签收清单](../../guides/m6-service-signoff-checklist.md) · [Parser-022](../../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md)

**交给 M8.5-A 的成果是在 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）上完成“脱 RACE 净仓”的 AACE 全能力产品候选与可复建冻结清单。** 在隔离环境中彻底排除手写 RACE、Rust `project.rs`、`ace-frontend-autoparser` 过渡桥、Rust 版生成器与盘上手写语法机的构建输入、运行路径与依赖闭包，用纯 Auto 主体（**共享生成式前端 + AAC + AAV + AA2R**）完整驱动编译器、工程、CLI、离线 SDK、IDE/LSP、AGE/UI 宿主、代表应用、安装升级回退与 1338/AMP 持久化恢复，并在三个独立隔离环境中演练**三路恢复**（上一版已验 ACE、AA2R 零 Auto 种子离线 Rust 快照、冻结兼容 RACE）抵达同一目标版本。

**红线与边界**　M8 全期仅在 **Spark Linux ARM64** 执行研发、验证与联合签收；**产品默认保持 RACE**、AACE 显式启用、`aace-dev` 只读保留；M8 的“移除/隔离”严格针对 **AACE 候选的构建输入、运行路径、依赖闭包与缓存身份**，主仓盘上 RACE 与旧手写语法源码（`syntax_{program,lexer,parse,grammar_data,frontend}.at`）继续零删改保留以支撑生产默认与独立对照；Windows x64 / Aunix ARM64 KVM / VMware Aunix x64 跨端回签、产品默认切换及不可逆物理删码统一归 **[M8.5（A → B → C → D → E）](v06-m4-m13-platforms.md#m85)**。M3.5 非首发 24 入口 89 行按 2026-12-22 裁定在 M8 完成后由 `auto-os` 另行分批规划，不作 M8 退出门槛。

**当前进度**　联合 M7（11/11 归档）已于 `auto-lang@ec0e41fe15` / `auto-parser@9387ff8745` 完成双路径自举与 `v0.6-M7` 打标并推送远端。**联合 M8 全三批 10/10 实施案（`PLAN-1507`～`1516` + `auto-parser@58dfaa8437`）已在 Spark Linux ARM64 全部独立复审归档并联合签收（`v0.6-M8`）**：权威交接见 [**M8 联合签收清单 (`v0.6-M8`)**](../../guides/m8-candidate-signoff-checklist.md)，保持产品默认 **RACE**、`aace-dev` 只读与盘上 5 份旧手写源码零删改，整洁放行 **[M8.5-A](v06-m4-m13-platforms.md#m85)**。

<a id="baseline"></a>

## 1. M8 起步基线与 M7 移交的真实缺口（`v0.6-M7`）

| 领域 / 资产 | `v0.6-M7` 实盘基线（已推送远端） | M8 必须关闭的真实缺口 |
|---|---|---|
| **跨仓冻结基面** | `auto-lang@ec0e41fe15`（`v0.6-M7`）、`auto-parser@9387ff8745`（`v0.6-M7`，10 模块 7,033 行纯 Auto 生成器）、只读 `auto-ui@7628a783`（M6 B6 三宿主已验）、只读 `auto-man@599270eb`、只读 `auto-os@c748e1d0`（`v0.6-M3.5`） | 冻结 M8 候选依赖图与净仓隔离门禁，自动检出任何误拉入 RACE 核心、`crates/auto-lang-ace-host/src/project.rs`、`crates/ace-frontend-autoparser`、Rust 生成器、手写语法机或跨轨缓存串扰的边 |
| **全主体前端与生成器直编** | `semantic_modules()` 已切默认生成式前端（`PLAN-1500`）并完成 80 文件零手写干净重建（`PLAN-1506`）；**但 `tests/aac-gen1/src/lib.rs::gen1_modules()` 与 `gen1_compile_modules()` 仍含手写 `syntax_{program,lexer,parse,grammar_data,frontend}.at`**；且 `aac/hir/core_hir.at` 在 `gx_crypto.at` 存在单处 `Str == str` 边界，使 M7-C1 生成器三代走 `ace-core+a2x-rust+rustc-isolated-per-gen` | ① 补齐 `aac/hir/core_hir.at` 的 `Str == str` 降层，实现 AAC 直接原生自编译 `auto-parser-auto`（全 10 模块）；② 将 `gen1_modules()` / `gen1_compile_modules()` 全编译器主体切至生成式五模块（零手写语法机进入编译闭包）；③ 复证 `Gen2 == Gen3` 0 字节固定点（闭环 `Parser-022` T-05 前端核心） |
| **静态 AAC 语言债务** | M7 Spark 三代 CL 实测 `635 PASS / 31 FAIL / 86 named_gap (67 Python + 19 non-Python) / 0 adapter_error`（0 误接受），具名移交 **`D-M7-B2-01..05`（8 条静态 AAC 债务）**、`3` 条 `while` 语法（被冻结手写语法阻塞）及 `27` 诊断码映射 / `1` `entry-script` 裁定 | ① 清零全部 `D-M7-B2-01..05` 8 条静态 AAC 债务（0 回归、0 误接受）；② 随 `gen1_modules()` 生成式前端切入一并关闭 `3` 条 `while` 语法行；③ 对 `27` 诊断体系行与 `1` `entry-script` 行形成可机器复核的 M8 边界终裁（诚实保留 `67 AC-SCOPE-PYTHON`、`9 D-1144-01 DynValue` 与 `2` 测试探针域外行） |
| **产品 CLI / 工程 / 离线 SDK** | 已有 M5 `m5-ace-impl`、`m5-frontend-sdk`、`m5-dialect-rebuild` 与 M7 `aac`/`aav`/`aa2r` 静态 ELF64；**但尚未形成脱 `project.rs`、脱 `ace-frontend-autoparser` 的显式 AACE 产品 CLI 与完整离线 SDK 交付包** | 在显式 `--ace-impl=auto` 下以纯 Auto `aac`/`aav`/`aa2r` + `auto-parser-auto` 驱动 `check`/`run`/`build`/`emit-rust`/`gen-frontend` 与独立工程检查（零 `project.rs`/RACE 回落），交付可重定位离线 Spark ARM64 AACE SDK（含方言插件重建、版本升级/回退与错目标拒控） |
| **IDE/LSP、UI/AGE、应用与安装** | M6 已在只读 `auto-ui@7628a783` 实测 `auto-lsp`、`age-ace-session`、`auto-ui-tools`（含 `ui290_v01` PLAN-1482 断言差额）；M3.5 已验首发代表应用（Counter/Notes/Explorer/Launcher/AutoTerm/Settings） | 在脱 RACE 净仓候选下复验 IDE/LSP 增量会话（并核销 `ui290_v01` 断言对齐）、AGE/UI 宿主与代表应用真实业务链、无源码树独立安装/跨版升级保数据/损坏回退与 `CS-34..37` 对账 |
| **1338 / AMP 持久化与三路恢复** | M7 已验两路恢复（原生三代固定点 + AA2R 零 Auto 种子离线 Rust 快照）与 1338 21/21、AMP 57/57+26/26；**尚未完成第三路（冻结兼容 RACE → 历史兼容 AACE → 目标候选）演练，也未在脱 RACE 净仓下复验全产品持久化/故障恢复/资源回收** | 按 Design 78 §5–6 在脱 RACE 候选上重放 1338 + AMP 持久化/崩溃恢复/恰好一次回收；在三个干净隔离环境完整演练**三路恢复**收敛至同一目标版本并重放产品/1338/AMP 样本，输出面向 **M8.5-A** 的跨仓迁移冻结清单与 `v0.6-M8` 标签 |

**并行与本地工作区隔离**：严禁触碰并行优化线 `PLAN-1483`～`1492`、用户未提交 WIP（`crates/auto-host-runtime/src/host_runtime/time_shims.rs`）、`auto-ui` 工作分支 `spark-desktop-parity` 及 `.wt/{lang-1483,lang-1490,os-119,os-126,_tmp_main_119_r2}`；所有跨仓复验一律使用只读隔离 detached worktree 并在运行结束即销毁（`leftover_worktrees = 0`）。

<a id="batch1"></a>

## 2. 第一批 · 脱 RACE 净仓底座、全主体生成式切入、M7 清债与 CLI/SDK 候选（已取号 `PLAN-1507`～`1510`）

| 优先级与计划 | 写入范围（严格划界、避免冲突） | 最小可验成果 | 下游 |
|---|---|---|---|
| **P0 · [PLAN-1507](../../plans/archive/1507-m8-a1-clean-candidate-baseline-and-race-isolation-gate.md)** (`M8-A1`, ✅ 已归档，[报告](../../reports/plan-1507.md) · [复审](../../reviews/plan-1507.md) · [台账](../../guides/m8-candidate-inventory.md)) | `docs/guides/m8-candidate-inventory.md`、`scripts/m8_isolation_audit.py`、`scripts/test_m8_isolation_audit.py`、`scripts/aace-module-dependencies.py` | 已冻结 M8 跨仓基线台账、`m8.candidate-manifest/1` & 三路恢复 Schema，交付脱 RACE 五类隔离门禁与 `--check-m8-isolation`（12/12 PASS `3.350s`） | 全部 Batch 1–3 案 |
| **P0 · [PLAN-1508](../../plans/archive/1508-m8-a2-gen1-generated-frontend-and-autoparser-self-compile.md)** (`M8-A2`, ✅ 已归档，[报告](../../reports/plan-1508.md) · [复审](../../reviews/plan-1508.md) · 协同 `auto-parser@58dfaa8`) | `aac/semantics/typecheck.at`、`aac/mir/lower_base.at`、`tests/aac-syntax/`（重锁五模块）、`tests/aac-gen1/` | 已关闭 `gx_crypto.at` `Str == str` 边界并协同 `auto-parser@58dfaa8`（分页 `hints`/`kids`、`var chunk`、拆分 `gx_run_pipeline` `6.71 MiB <= 16 MiB`）；`gen1_modules()`/`gen1_compile_modules()` 全面切至 `generated-auto-av`（0 手写语法机入包、盘上源码零删改）；实证 `Gen2==Gen3` Compiler（`13,577,640 B`）/Boot（`1,024,632 B`）与 **`Gen1==Gen2==Gen3` 纯 AAC 直编 `auto-parser-auto.elf`（`2,437,048 B`，0 `rustc`/0 `a2r`/0 `ace-core`）0 字节物理固定点**（5/5 & 40/40 逐字节一致 + `aac-cert` 11/11 负控） | `1509`、`1510`、Batch 2、C1 |
| **P1 · [PLAN-1509](../../plans/archive/1509-m8-a3-m7-static-aac-debt-closure-and-cl-reconciliation.md)** (`M8-A3`, ✅ 已归档，[报告](../../reports/plan-1509.md) · [复审](../../reviews/plan-1509.md)) | `aac/semantics/*`、`aac/hir/core_hir.at`、`crates/auto-test-cases/src/ac_gen1.rs`、`docs/plans/KNOWN-DEBT-AND-RISKS.md` | 已清零 `D-M7-B2-01..05` 全部 8 条静态 AAC 债务与 `3` 条 `while` 语法行，Spark 全量 752 行 CL（`reused=0`）达 **`646 PASS / 4 FAIL / 102 named_gap / 0 adapter_error`**（0 回归、0 误接受、19 项负控拒控），完成 `27+1` 边界终裁，1338 21/21 + AMP 57/57+26/26 + AAV 9/9 + AA2R 10/10 全绿 | `M8-B2`、`M8-B4`、`M8-C1` |
| **P1 · [PLAN-1510](../../plans/archive/1510-m8-a4-clean-aace-cli-project-and-offline-sdk.md)** (`M8-A4`, ✅ 已归档，[报告](../../reports/plan-1510.md) · [复审](../../reviews/plan-1510.md) · [指南](../../guides/m8-aace-cli-and-sdk.md)) | `crates/auto-host-runtime/src/{lib.rs,aace_cli.rs}`、`crates/auto-lang-ace-host/examples/m8-aace-cli.rs`、`scripts/m8_sdk_package.py`、`scripts/test_m8_sdk_package.py`、`docs/guides/m8-aace-cli-and-sdk.md` | 已交付显式 `--ace-impl=auto` 净仓五命令 CLI（直连纯 Auto `aac`/`aav`/`aa2r`/`auto-parser-auto`，`race_invocations=0`、`project_rs_invocations=0`）与 73 文件仓外可重定位离线 Spark ARM64 AACE SDK（`m8_isolation_audit` 0 违例、v1→v2 升级与坏 v2 回退、7 类负控与默认 RACE 零 AACE 调用实证，9/9 单测 `0.018s`） | Batch 2、Batch 3 |

**首批推进顺序建议**：**先启动 `PLAN-1507` 与 `PLAN-1508`（写面严格互不重叠，可并行执行）**；待 `1508` 合并后，并行推进 `PLAN-1509`（清债与全量 CL 复跑）和 `PLAN-1510`（净仓 CLI 与离线 SDK 候选）。

<a id="batch2"></a>

## 3. 第二批 · IDE/LSP、UI/AGE 宿主、代表应用、安装升级与 1338/AMP 持久化恢复（4/4 全部归档：`PLAN-1511`～`1514`）

1. **`M8-B1` · [PLAN-1511 IDE/LSP 与增量编辑 AACE 净仓候选](../../plans/archive/1511-m8-b1-ide-lsp-incremental-aace-candidate.md)**（✅ 已归档，[报告](../../reports/plan-1511.md) · [复审](../../reviews/plan-1511.md) · [指南](../../guides/m8-ide-lsp-candidate.md)）：已以 M8 生成式前端（`auto-parser@58dfaa8`）实证语言仓 8/8 套件（109/109，资源终态全 `0`）+ 只读隔离 `auto-ui@7628a783` 5/5 套件（42/42，`zero_aace_invocations=true`，`leftover_worktrees=0`）+ `ui290_v01` PLAN-1482 精确核销台账（11/11 单测 `0.001s`）。
2. **`M8-B2` · [PLAN-1512 UI/AGE 宿主与 Spark 代表应用 AACE 候选复验](../../plans/archive/1512-m8-b2-ui-age-host-and-spark-apps-aace-candidate.md)**（✅ 已归档，[报告](../../reports/plan-1512.md) · [复审](../../reviews/plan-1512.md) · [指南](../../guides/m8-ui-host-and-apps-candidate.md)）：已实证语言仓 AGE 37/37 + 只读隔离 `auto-ui@7628a783` UI-295/296（1,345 PASS，`leftover_worktrees=0`）+ 6 款 Spark 代表应用（Counter/Notes/Explorer/Launcher/AutoTerm/Settings）净仓 `aac`/`aav`/`aa2r` 三端 100% 等价（`32/47/53/61/74/88`，0 字节复现，`race_invocations=0`，9/9 单测 `0.001s`），诚实保留非首发 89 行于 M8 后。
3. **`M8-B3` · [PLAN-1513 无源码树安装、跨版升级保数据、故障回退与 AutoOS 宿主打包及 `CS-34..37` 对账](../../plans/archive/1513-m8-b3-relocated-install-upgrade-rollback-and-hooks.md)**（✅ 已归档，[报告](../../reports/plan-1513.md) · [复审](../../reviews/plan-1513.md) · [指南](../../guides/m8-install-upgrade-and-hooks.md)）：已在仓外无源码树安装根实证冷装 `v1`（`41`/`i32:101`）、`v1→v2` 原子升级保数据（`52`/`i32:202`，SHA-256 逐字节保真）、3 类损坏升级包安装前 fail-closed 拒控、回退 `v1`、`CS-34..37`/`CS-43` 只读实盘对账与默认 RACE 守恒（8/8 单测 `0.038s`）。
4. **`M8-B4` · [PLAN-1514 脱 RACE 净仓下的 1338 内存安全、AMP 持久化/故障恢复与 ROS2 `ForeignView` 重放](../../plans/archive/1514-m8-b4-clean-aace-1338-amp-persistence-and-ros2-replay.md)**（✅ 已归档，[报告](../../reports/plan-1514.md) · [复审](../../reviews/plan-1514.md) · [指南](../../guides/m8-safety-amp-recovery-replay.md)）：已实证净仓 `aac`/`aav`/`aa2r` 三端 1338 P0/P1（`12`/`20`, `live=0`, 0 误接受, 21/21）、AMP 三路径区分 + `cte.foreign-forbidden`（`EXTERNAL_CALLS=0`）+ 1B 篡改缓存恢复 + 57/57 + 9/9、ROS2 `p1007_foreign_views` 7/7 + FFI RAII `6/6/0` 及供 `M8-C1` 复用的规范重放摘要（11/11 单测 `0.005s`）。

<a id="batch3"></a>

## 4. 第三批 · 三路独立恢复演练、性能/质量复核与 M8 Spark 联合签收（已正式取号 `PLAN-1515`～`1516`）

1. **`M8-C1` · [PLAN-1515 三路独立恢复全链演练（上一版 ACE / AA2R 无种子快照 / 冻结兼容 RACE）](../../plans/archive/1515-m8-c1-three-path-independent-recovery-drill.md)**（✅ 已归档，[报告](../../reports/plan-1515.md) · [复审](../../reviews/plan-1515.md) · [手册](../../guides/m8-three-path-recovery.md)）：已在三个物理隔离干净目录实证路径一（上一版 ACE + `Gen2==Gen3` 0 字节固定点）、路径二（AA2R 122 文件零外依零 Auto 种子快照 `59.8s` 重建）与路径三（冻结 `v0.6-M7` RACE 逐代推进，`leftover_worktrees=0`）三路 0 字节收敛至同一目标候选摘要（`423e76159ec4d346…`）与同一离线 SDK 摘要（`0b0be143c79340c9…`），三路独立 SDK 均通过 `m8_isolation_audit`、CLI 5 命令与 `M8-B4 --replay-only`（0 字节一致重放摘要 `d81c997f9b982964…`），3 类负控全绿、9/9 单测 `0.003s`。
2. **`M8-C2` · [PLAN-1516 M8 Spark 联合签收、性能对照、M8.5-A 迁移冻结清单与 `v0.6-M8` 阶段交付](../../plans/archive/1516-m8-c2-spark-joint-signoff-and-m85a-freeze-handoff.md)**（✅ 已归档，[报告](../../reports/plan-1516.md) · [终审](../../reviews/plan-1516.md) · [M8 联合签收清单](../../guides/m8-candidate-signoff-checklist.md)）：已完成 `OBS-1515-01` 零语义变更拆分闭环（`desugar_source.at` 压回 `< 16,777,216 B`，`gen-next` 全量 `s.abc` 0 校验错误）、10/10 M8/M7 快速门禁全绿、Spark ARM64 `debug` vs `release` 实测对照（冷建 `59.504s` vs `93.955s`，5 负载合计 `4,188.633ms` vs `32.715ms` `128.03×`，5/5 ABC 0-diff，较 M7 提速 `41.91%`/`65.45%`）、最终 `m8.candidate-manifest/1`（0 违例）与面向 **[M8.5-A..E](v06-m4-m13-platforms.md#m85)** 的 10 仓 `m8.m85-migration-freeze/1` 冻结清单；独立 T-05 终审 `pass`、同步 `Parser-022` T-05、完成主线里程碑 `fixed-tests.py all` 并建立本地附注标签 **`v0.6-M8`**（保持产品默认 **RACE** 与盘上 5 份旧手写源码零删改）。

<a id="exit"></a>

## 5. M8 联合出口判据

- **脱 RACE 净仓实证**：AACE 候选的构建输入、运行路径、依赖闭包与缓存身份均 0 依赖手写 RACE、Rust `project.rs`、`ace-frontend-autoparser`、Rust 版生成器与盘上手写语法机；缺件/错目标/串轨均 fail-closed，零静默回落。
- **全能力消费实证**：`aac`、`aav`、`aa2r`、`auto-parser-auto` 在 Spark Linux ARM64 全部通过全主体生成式自举、M7 遗留静态债务清零、CLI、离线 SDK、IDE/LSP、AGE/UI 宿主、代表应用、安装升级回退与 1338/AMP 持久化恢复验证。
- **三路恢复实证**：上一版 ACE、AA2R 零 Auto 种子 Rust 快照、冻结兼容 RACE 三路均在隔离环境独立收敛至同一目标版本并重放通过。
- **平台与默认红线守恒**：全期仅签 Spark Linux ARM64，保持产品默认 **RACE**、`aace-dev` 只读与盘上旧手写源码零删改；跨端验证（Aunix ARM64 KVM / Windows x64 / VMware Aunix x64）、默认切换与物理删码严格移交 **M8.5**。
