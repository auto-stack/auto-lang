# 联合 M8.5 · 双轨验证、跨端交接与正式替换（`A → B → C → D → E`）

2026-12-28 · r1 规划与 Station A 启动 · [版本路线](../../roadmap-v0.6.md#joint-m4-m13) · [Design 78 §5](../78-v06-aace-and-product-architecture.md#cutover) · [M8.5 平台分工](v06-m4-m13-platforms.md#m85) · [OS 仓 M8.5 交付路线](../../../../auto-os/docs/design/strategy/aace-m85-delivery.md) · [**M8 联合签收清单 (`v0.6-M8`)**](../../guides/m8-candidate-signoff-checklist.md) · [Parser-022](../../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md)

**M8.5 的目标是把已经在 Spark Linux ARM64 独立签收的 `v0.6-M8` AACE 脱 RACE 净仓候选，按 `A → B → C → D → E` 五站严格逐站完成双轨实测、跨端复验与安全切换，直至 AACE 正式替代 RACE 并放行 M9。**

**刚性红线（绝不越界、绝不代签）**：
1. **五站严格顺序与跨平台诚实边界**（[平台分工 §M8.5](v06-m4-m13-platforms.md#m85)）：
   - **Station A（Spark Linux ARM64 / `auto-lang`）**：在相同源码、配置与资源预算下显式双轨运行 RACE（`--ace-impl=rust`）与 AACE（`--ace-impl=auto`），独立预期与双轨差异分列；严验跨轨切换后旧缓存、句柄与失败结果零越轨；冻结已验实现、差额台账与 ARM64 应用包交 **Station B**。
   - **Station B（Spark 上的 Aunix ARM64 KVM/QEMU / `auto-os`）**：KVM/QEMU 新写层冷启，核 ARM64 内核/包/ELF/解释器/动态库与真实 Wayland COSMIC 应用（Counter + 5 款首发应用），覆盖断连重连、持久化、更新保数据与恢复，逐项复核 OS-112 的 10 项 AV 排除；A、B 均通过后冻结可从 Git 实际领取的跨仓候选与复建手册集中交 **Windows（Station C）**。
   - **Station C（Windows x64 / `auto-lang` + `auto-ui`）**：**必须由真实 Windows x64 物理/宿主环境执行**（Spark 绝不代签或编造！）。保留 RACE 默认并显式双轨运行 AACE，核 MSVC/PE/COFF/DLL/Win64 ABI、原生三代与恢复、SDK/插件/IDE/真实桌面/安装与回退、`session_restore.rs:476`（OS error 32）及 M4–M8 全部 Windows 列项；通过后交付同版 Linux AMD64 目标制备清单与应用组合交 **Station D**。
   - **Station D（VMware Aunix x64 / `auto-os`）**：**必须由 Windows 上 VMware Aunix x64 实机执行**（Spark 绝不代签或编造！）。核同源 AMD64 客户端、ELF、加载器、SysV ABI、实际库、已登录 Wayland 真交互、系统服务、首发应用、升级保数据、失效与回退及 M4–M8 全部 Aunix x64 列项。
   - **Station E（四站联合切换与物理退役 / 各产品负责人）**：**A、B、C、D 四站同版全过**（或经用户显式书面豁免）后，方可在 `master` 上冻结兼容 RACE 标签/种子/校验值、切换生产默认 `RACE → AACE`（含 `auto-host-runtime`、`auto-man`、`CS-34..37`）、验证回退，随后**物理删除**日常源码/构建/打包中的旧 RACE 主体、`project.rs`、`ace-frontend-autoparser`、Rust 生成器与 5 份盘上手写语法源码（闭环 `Parser-022` T-06），干净重建复测并恢复 `ACE`/`AC`/`AV`/`A2R` 产品命名，放行 **M9**。
2. **默认实现与盘上手写源码守恒（A～D 阶段）**：在进入正式 Station E 切换前，`master` 默认实现保持 **RACE**（省略 `--ace-impl` 零 AACE 启动、零 SDK 探测），`aace-dev` 只读保留，盘上 5 份旧手写语法源码（`aac/syntax/syntax_{program,lexer,parse,grammar_data,frontend}.at`）保持 **0 字节改动**。
3. **禁止静默回落或拼凑不同候选**：任一差额、排除、未验或失败必须具名如实登记；禁止靠静默回落、删例、降预算或拼接不同提交的结果换取通过。
4. **并行工作区隔离**：严禁触碰无关未提交 WIP（`crates/auto-host-runtime/src/host_runtime/time_shims.rs`、`auto-ui` / `auto-os` 工作分支 `spark-desktop-parity`、`.wt/{lang-1483,lang-1490,os-119,os-126,os-141,_tmp_main_119_r2}`）。外仓复验一律采用只读隔离 detached worktree 并在运行结束即销毁（`leftover_worktrees = 0`）。

---

<a id="station-a"></a>

## 1. Station A · Spark Linux ARM64 同源同预算双轨验证（`auto-lang` · 已取号 `PLAN-1517`～`1519`）

入口基线：`auto-lang@v0.6-M8`（`master@ce14f1e7b9`）、`auto-parser@v0.6-M8`（`main@d167ed8917`）、`PLAN-1516` 双冻结清单（`$HOME/autostack/plan-artifacts/plan-1516/m8-c2-final/{candidate-manifest.json,m85-migration-freeze-manifest.json}`）。

| 阶段与计划 | 写入范围（严格划界、互不冲突） | 核心验证与冻结产出 | 下游 |
|---|---|---|---|
| **M8.5-A1 · [PLAN-1517](../../plans/archive/1517-m85-a1-dual-track-selector-cache-isolation-and-diff-gate.md)**（✅ 已归档，[报告](../../reports/plan-1517.md) · [复审](../../reviews/plan-1517.md) · [合同](../../guides/m85-dual-track-contract.md)） | `scripts/m85_dual_track_gate.py`、`scripts/test_m85_dual_track_gate.py`、`docs/guides/m85-dual-track-contract.md` | 已冻结 `m85.dual-track-parity/1` 与 `m85.a1-isolation-receipt/1`；实证 8 步往返切轨零串扰（含缓存投毒、1B 篡改 SDK fail-closed、0 静默回落、`aav_live_allocs=0`、静态 ARM64 ELF64 `4712 B`、17/17 负控单测 `0.005s`） | `PLAN-1518`、`PLAN-1519` |
| **M8.5-A2 · [PLAN-1518](../../plans/archive/1518-m85-a2-dual-track-same-source-matrix-replay.md)**（✅ 已归档，[报告](../../reports/plan-1518.md) · [复审](../../reviews/plan-1518.md) · [台账](../../guides/m85-a2-matrix-parity-ledger.md)） | `scripts/m85_a2_matrix_replay.py`、`scripts/test_m85_a2_matrix_replay.py`、`docs/guides/m85-a2-matrix-parity-ledger.md` | 已实跑 14 项同源同预算三后端双轨矩阵（`AV vs AAV` / `Direct AC vs AAC` / `A2R vs AA2R`：`9 EXACT_MATCH` / `5 APPROVED_BOUNDARY` / `0 UNRESOLVED_DIFF` / `0 FAIL` / `0 false_accepts`、`max_aav_live_allocs=0`）+ 核心套件（`1338` 21/21、`AMP` 57/57、`AAV` 9/9、`AA2R` 10/10、`ForeignView` 7/7、`B4 --replay-only`）+ CL 752 行对账（11/11 单测 `0.008s`） | `PLAN-1519` |
| **M8.5-A3 · [PLAN-1519](../../plans/archive/1519-m85-a3-dual-track-product-parity-and-station-a-freeze.md)**（✅ 已归档，[报告](../../reports/plan-1519.md) · [复审](../../reviews/plan-1519.md) · [Station A 联合签收与交接手册](../../guides/m85-station-a-signoff-and-handoff.md)） | `scripts/m85_a3_product_parity.py`、`scripts/test_m85_a3_product_parity.py`、`docs/guides/m85-station-a-signoff-and-handoff.md` | 已完成全产品消费面实盘双轨验证（CLI 5 命令 + 73 文件离线 SDK + B3 无源码安装/升级保数据/3 类损坏拒控/回退、`lang` IDE/LSP/AGE/RQHost 8 套件 87/0 + 只读 `auto-ui@7628a783` 显式 AACE 60/0 与默认 RACE 1,318/0 且诚实保留 `ui290_v01` PLAN-1482 差额与 `leftover_worktrees=0`、6 款首发代表应用 Counter/Notes/Explorer/Launcher/AutoTerm/Settings 三后端 6/6 `EXACT_MATCH`、0 `UNRESOLVED_DIFF`、0 静默回落）并冻结 30 文件 0 符号链接 **ARM64 应用包**（`m85.arm64-app-bundle/1`，12 份 `EM_AARCH64` ELF64 + 6 份 `.abc` `env -i` 独立实跑全通）与 **Station A 联合冻结清单**（`m85.station-a-freeze/1`，`b25adcfb2940…`，`next_station="M8.5-B"`），**Station A 3/3 全过放行 Station B** | **Station B** |

---

<a id="station-b"></a>

## 2. Station B · Spark 上的 Aunix ARM64 KVM/QEMU 验证（`auto-os`）

待 **Station A** 全部通过并冻结 ARM64 应用包后启动：
- 严格遵循 [OS 仓 M8.5 交付路线](../../../../auto-os/docs/design/strategy/aace-m85-delivery.md) 与 [Spark Aunix ARM64 隔离验证指南](../../../../auto-os/docs/guides/aunix-arm64-kvm.md)，在 `auto-os/main` 的干净隔离 worktree 上执行（严禁触碰 `spark-desktop-parity` WIP）。
- 核对并准备 Spark 私有 KVM/QEMU + Nix 工具链（`/dev/kvm` + `bwrap` 私有命名空间）；若环境离线或需网络下载 ~2.1 GiB NixOS ARM64 桌面镜像依赖，必须如实上报环境前置状态，绝不伪造来宾启动结果。
- 冷启新写层 KVM/QEMU Aunix ARM64 来宾：核内核与系统包确为 `aarch64`、核目标 ELF/解释器/动态库来源、COSMIC 原生 Wayland 实测 Counter 与 5 款首发应用的首帧/输入/业务/服务断连重连/重开持久化/更新保数据与故障恢复，并逐项重验 OS-112 原 10 项 AV 排除在 AACE（AAC/AAV/AA2R）下的真实适用性。
- A、B 均通过后，冻结一套可从 Git 实际领取的跨仓候选与复建说明，交 **Station C（Windows x64）**。

---

<a id="station-cd"></a>

## 3. Station C（Windows x64）与 Station D（VMware Aunix x64）交接准备

Spark Linux ARM64 **不可代签** Windows x64 或 VMware Aunix x64。Spark 侧在完成 A（及 B）后，构建自包含、一键可执行的 **Windows C/D 交接验证套件**（`M8.5-CD-Prep`）：
- **Station C（Windows x64 · `auto-lang` + `auto-ui`）交接清单**：保留 RACE 默认 + 显式 `--ace-impl=auto` 对照；MSVC / PE / COFF / DLL / Win64 ABI；Windows 原生三代固定点与三路恢复；SDK / 插件 / IDE / 真实桌面 / 安装升级与回退；`session_restore.rs:476` 清理时句柄占用（OS error 32）复核；`v06-m4-m13-platforms.md` 中 M4–M8 全部 Windows 列项；通过后输出同版 Linux AMD64 目标制备清单与应用组合。
- **Station D（VMware Aunix x64 · `auto-os`）交接清单**：Windows 运行 VMware 启动 Aunix x64；核同源 AMD64 客户端、ELF、动态加载器、SysV ABI、实际库、已登录 Wayland 真交互、系统服务、首发应用、升级保数据、失效与回退，以及 M4–M8 全部 Aunix x64 列项。

---

<a id="station-e"></a>

## 4. Station E · 联合切换、回退演练与物理退役（先隔离沙箱预演，四站全过后正式切主线）

1. **Spark 隔离沙箱切换预演（`M8.5-E-Prep`，不改动 `master` 默认）**：在临时隔离 worktree 中端到端预演完整 Station E 动作并产出验证收据，提前排除所有切换隐患：
   - 冻结兼容 RACE 标签、种子、工具链与校验值清单；
   - 试切换 `AceImplChoice::default()` `Rust → Auto` 并验证显式 `--ace-impl=rust` 回退路径；
   - 试接通 `auto-man` `--ace-impl` 与 `SVC-13` `CS-34..37` 产品运行钩子；
   - 试物理删除日常构建/源码中的旧 RACE 主体、`project.rs`、`ace-frontend-autoparser`、Rust 生成器依赖及 5 份盘上手写语法源码（验证 `Parser-022` T-06 闭环）；
   - 在无 RACE 隔离沙箱中完成干净重建、全套自测、三路独立恢复与反控测试（故意缺种子/缺服务 fail-closed），完成后彻底清理沙箱 worktree，保持 `master` 依然为 RACE 默认！
2. **正式 Station E 切换与退役（需 A + B + C + D 四站同版通过）**：
   - 收到 Windows Station C 与 VMware Station D 同版通过收据（或用户显式书面豁免跨端门禁）后，将经沙箱预演验证的切换、物理删码、`Parser-022` T-06 闭环与产品命名恢复（`ACE`/`AC`/`AV`/`A2R`）正式合入主线，运行主线单实例 `fixed-tests.py all` 里程碑回归，打标 `v0.6-M8.5`，正式放行 **M9**！
