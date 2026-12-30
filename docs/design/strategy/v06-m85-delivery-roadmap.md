# 联合 M8.5 · 双轨验证、跨端交接与双轨并存收官（`A → B → C → D → E`）

2026-12-29 · r2 双轨并行裁定（暂保留 RACE，替换与退役后置至 M9+ / v0.6 终局） · [版本路线](../../roadmap-v0.6.md#joint-m4-m13) · [Design 78 §5](../78-v06-aace-and-product-architecture.md#cutover) · [M8.5 平台分工](v06-m4-m13-platforms.md#m85) · [OS 仓 M8.5 交付路线](../../../../auto-os/docs/design/strategy/aace-m85-delivery.md) · [**M8 联合签收清单 (`v0.6-M8`)**](../../guides/m8-candidate-signoff-checklist.md) · [Parser-022](../../../../auto-parser/docs/plans/022-aace-handwritten-frontend-retirement-and-true-bootstrap.md)

**M8.5 的目标是把已经在 Spark Linux ARM64 独立签收的 `v0.6-M8` AACE 脱 RACE 净仓候选，按 `A → B → C → D → E` 五站严格逐站完成双轨实测、跨端复验与双轨并存联合签收（`v0.6-M8.5`），放行 M9。**

> **2026-12-29 用户裁定（保留双轨并行，替换与退役后置）**：当前 AACE 验证主要覆盖语言核心、自举固定点与局部宿主会话切片（所谓 6 款代表应用为抽取的纯 Auto 状态机微模型），尚未完成完整标准库、`auto-ui` 示例集、`auto-edit`、首发应用全量源码与完整 `auto-os` 桌面的 AACE 验证；同时其他 agent 仍在改进 RACE。因此 **M8.5-E 收官保留 RACE 为产品默认、保留 RACE/AACE 双轨并行，不物理删除 RACE 与 5 份盘上手写语法源码**。正式默认切换、命名恢复（`ACE`/`AC`/`AV`/`A2R`）与 RACE 物理退役后置到 **M9+**（待库级、`AA2R` 转 Rust 产物与真实应用均与 RACE 基本齐平后），或作为整个 **v0.6 最终收官阶段里程碑**执行。

**刚性红线（绝不越界、绝不代签）**：
1. **五站严格顺序与跨平台诚实边界**（[平台分工 §M8.5](v06-m4-m13-platforms.md#m85)）：
   - **Station A（Spark Linux ARM64 / `auto-lang`）**：在相同源码、配置与资源预算下显式双轨运行 RACE（`--ace-impl=rust`）与 AACE（`--ace-impl=auto`），独立预期与双轨差异分列；严验跨轨切换后旧缓存、句柄与失败结果零越轨；冻结已验实现、差额台账与 ARM64 应用包交 **Station B**。
   - **Station B（Spark 上的 Aunix ARM64 KVM/QEMU / `auto-os`）**：KVM/QEMU 新写层冷启，核 ARM64 内核/包/ELF/解释器/动态库与真实 Wayland COSMIC 应用（Counter + 5 款首发应用），覆盖断连重连、持久化、更新保数据与恢复，逐项复核 OS-112 的 10 项 AV 排除；A、B 均通过后冻结可从 Git 实际领取的跨仓候选与复建手册集中交 **Windows（Station C）**。
   - **Station C（Windows x64 / `auto-lang` + `auto-ui`）**：**必须由真实 Windows x64 物理/宿主环境执行**（Spark 绝不代签或编造！）。保留 RACE 默认并显式双轨运行 AACE，核 MSVC/PE/COFF/DLL/Win64 ABI、原生三代与恢复、SDK/插件/IDE/真实桌面/安装与回退、`session_restore.rs:476`（OS error 32）及 M4–M8 全部 Windows 列项；通过后交付同版 Linux AMD64 目标制备清单与应用组合交 **Station D**。
   - **Station D（VMware Aunix x64 / `auto-os`）**：**必须由 Windows 上 VMware Aunix x64 实机执行**（Spark 绝不代签或编造！）。核同源 AMD64 客户端、ELF、加载器、SysV ABI、实际库、已登录 Wayland 真交互、系统服务、首发应用、升级保数据、失效与回退及 M4–M8 全部 Aunix x64 列项。
   - **Station E（四站双轨联合签收 / 各产品负责人 · 2026-12-29 裁定修订）**：**A、B、C、D 四站同版全过**（或经用户显式书面豁免）后，在 `master` 上冻结兼容 RACE 标签/种子/校验值与跨平台双轨已验基线，执行主线里程碑 `fixed-tests.py all`，打标 `v0.6-M8.5` 并放行 **M9**。**本阶段保留 RACE 为产品默认、保留 RACE/AACE 双轨并行，不物理删除日常源码/构建/打包中的 RACE 主体、`project.rs`、`ace-frontend-autoparser`、Rust 生成器与 5 份盘上手写语法源码。** 正式切换生产默认（`AceImplChoice::Rust → Auto`、`auto-man`、`CS-34..37`）、物理退役旧代码（闭环 `Parser-022` T-06）与恢复 `ACE`/`AC`/`AV`/`A2R` 产品命名，统一后置至 **M9+ AACE 齐平门禁**或 **v0.6 最终收官阶段里程碑**。
2. **默认实现与盘上手写源码守恒（M8.5 全期至正式替换前）**：在 M8.5 全期（含 Station E 双轨签收后）直至 M9+ / v0.6 终局正式批准切换前，`master` 默认实现保持 **RACE**（省略 `--ace-impl` 零 AACE 启动、零 SDK 探测），`aace-dev` 只读保留，盘上 5 份旧手写语法源码（`aac/syntax/syntax_{program,lexer,parse,grammar_data,frontend}.at`）保持 **0 字节改动**。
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

## 2. Station B · Spark 上的 Aunix ARM64 KVM/QEMU 验证（`PLAN-1523` · ✅ 内核/应用/生命周期/OS-112 执行层实测通过，COSMIC Wayland 图形层诚实留边界）

- **交付与证据**：[PLAN-1523](../../plans/1523-m85-b-spark-aunix-arm64-kvm-aace-guest-verification.md) · [Station B KVM 实测报告](../../guides/m85-station-b-kvm-verification.md) · `scripts/m85_b_kvm_guest_verify.py` · `scripts/test_m85_b_kvm_guest_verify.py` · 收据 `$HOME/autostack/plan-artifacts/plan-1523/m85-b/station-b-kvm-receipt.json`（`m85.station-b-kvm-receipt/1`，SHA-256 `454c9fd1a24d…`，`passed: true`，0 符号链接）。
- **无 `sudo` 私有 KVM/QEMU 与真实 KVM 加速**：经 Ubuntu APT `SHA512SUMS` 校验 24 个 `.deb` 包解包 `qemu-system-aarch64 8.2.2`（`819ec1020c52…`）+ `linux-image-6.8.0-163-generic` + `busybox-static` + `libc6` + `libgcc-s1`；在 `bwrap` 私有命名空间挂载 `/dev/kvm` 实跑 `-machine virt -accel kvm -cpu host` 无盘 QMP 探针（`present=true`, `enabled=true`, `0.063s`）。
- **真实 KVM 来宾 3 轮启动与 6×3=18 次 AACE 实跑**：通过只读 virtio `/dev/vda` 挂载 Station A 冻结 30 文件 ARM64 应用包与离线静态 `aav`、通过 qcow2 写层 `/dev/vdb` 完成 `cold`（`1.538s`）→ `reopen`（`1.218s`）→ `fresh`（`1.281s`）三轮启动（3 个独立 `boot_id`、`uname -m == aarch64`、PID 1 `EM_AARCH64`、无 `rustc`/`cargo`、只读载体与只读基盘 SHA-256 全程零变动）；`cold` 与 `fresh` 双轮均完成全部 6 款代表应用（`counter=32, notes=47, explorer=53, launcher=61, autoterm=74, settings=88`）AAC 静态 ELF64 + AA2R 动态 ELF64 + AAV 字节码 **18/18 PASS**（`aav` 全部 `LIVE_ALLOCS=0`），并实证跨重启 UTF-8 数据持久化、`v1 -> v2` 原子升级保数据、1B 篡改包激活前拒控、`v2 -> v1` 回退保数据及本地后台服务 `SIGKILL` 断连重连恢复（`orphans=0`）。
- **OS-112 10 项 AV 排除重核与诚实图形边界**：将 OS-112 历史 10 项 AV 排除（5 款首发应用 × `av-independent`/`av-rq`，另含 `counter`）的纯 Auto 执行层实测重核为 `AACE_AAV_VERIFIED_IN_KVM_GUEST`（证明 AACE `aav` 在无 `rustc` ARM64 来宾内真实可运行）；同时诚实声明本轮采用 `spark-kvm-arm64-minimal-linux-guest`（未下载 ~2.1 GiB NixOS `sparkCosmic` 桌面镜像），完整 COSMIC Wayland 桌面窗口交互明确标注为 `DEFERRED_TO_COSMIC_DESKTOP_SESSION`（留待 `auto-os` NixOS `sparkCosmic` 桌面会话与 Station D VMware Wayland 验收）。
- **只读跨仓锁定与红线守恒**：默认保持 `RACE`、5/5 盘上手写语法源码 0 字节未变、`auto-os` 工作区 `spark-desktop-parity` 零触碰，只读锁定 `auto-os/main@5c9024a85b4b` 与 `auto-os-distro@dba24061a431`，准备向 **Station C（Windows x64）** 交接。

---

<a id="station-cd"></a>

## 3. Station C（Windows x64）与 Station D（VMware Aunix x64）双轨实测与跨端签收（✅ 已全部通过，2026-12-30，`cb0a036d0a`）

Spark Linux ARM64 **不可代签** Windows x64 或 VMware Aunix x64（`spark_self_sign_forbidden = true`、`master_cutover_gate = REQUIRES_A_B_C_D_PASS_OR_EXPLICIT_USER_WAIVER`）。`PLAN-1524`（`SD-1524-01`）交付跨平台一键交接套件与反代签门禁；`PLAN-1526`、`PLAN-1531` 与 `PLAN-1532`（均已归档）已完成全部真实宿主/来宾实测与同版双端校验：
- **交接与冻结清单**：[PLAN-1524](../../plans/archive/1524-m85-cde-windows-handoff-kit-and-station-e-cutover-rehearsal.md) · [PLAN-1526](../../plans/archive/1526-m85-windows-station-c-repair-and-revalidation.md) · [PLAN-1531](../../plans/archive/1531-windows-av-a2x-regression-repair.md) · [PLAN-1532](../../plans/archive/1532-m85-final-closure-and-dual-track-signoff.md) · [**Windows 端接收与续行手册**](../../guides/m85-windows-intake-and-runbook.md) · [Windows C/D 交接与 Station E 沙箱预演手册](../../guides/m85-windows-cd-handoff-and-e-rehearsal.md) · `scripts/m85_cd_windows_handoff.py` · `scripts/test_m85_cde_readiness.py` · Spark 重签交接包 `$HOME/autostack/plan-artifacts/plan-1532/m85-cd/windows-cd-handoff-manifest.json`（`m85.windows-cd-handoff/1`，SHA-256 `6aade6e6f003815b667698ae163a899e10f6673edcd11fe467e3d50bc3ee4522`，10+1 仓锁定 `auto-lang@cb0a036d0a`、`auto-ui@9f4b22b56f`、`auto-parser@ec94e23571`、`auto-os-distro@dba24061a4`、8 份 Spark 上游收据全验链、5/5 盘上手写语法源码未改、0 符号链接；`--validate-handoff` **PASS，0 违例**）。
- **Station C（Windows x64 · `auto-lang` + `auto-ui` · `✅ PASSED`）**：`C-01..C-12` 全部 `PASSED`（`passed=true`、`station_d_authorized=true`、`unresolved_diff=0`、`silent_fallbacks=0`）。`C-10` 原生 `SendInput` 单轮 **13/13 PASS**（`desktop298-sendinput-1532-r3`，`14s`，4 组像素比对差均为 0，摘要 SHA-256 `454ec52cda16e6645ada35bd205b4d086a2a85f51076e73f882cef3f962bb286`）；`C-11` `x64-app-bundle-final`（`bundle-manifest.json` SHA-256 `3f55d32e450143cbbc4f926ce6327f839fa37379ac806b4684a2648b702fa734`，104 文件、17 个 `EM_X86_64` ELF、0 符号链接）；最终收据 `station-c-windows-final.json`（SHA-256 `1f02940d80a464e2082d244b805fad7a176b8528247785042b005f04743efe24`）在 Windows 与 Spark 双端 `--validate-c-receipt` **PASS（0 违例）**。
- **Station D（VMware Aunix x64 · `auto-os` · `✅ PASSED`）**：实机 `NixOS 26.05 / Linux 6.18.57 / x86_64 / COSMIC Wayland`（`visus@192.168.29.131`）完成全部项：`D-01` 三次重启 `cold/reopen/fresh`（`54/54` `env -i`、`LIVE_ALLOCS=0`、UTF-8 哨兵保留）；`D-02` `104/104` SHA-256 校验、`18/18` `env -i`、ARM64 ELF 与 Windows MZ PE 拒控（`Errno 8`）；`D-03` **默认 8 MiB 栈** `auto-parser-auto.elf` 40/40 与 Win PE 逐字节一致 + M6 SysV FFI `37/37` + `ace-abi__lib_ace_abi` `3/3`（无 `rustc` 来宾内 `conformance` 其余 9/10 依赖宿主工具链/硬编码路径已诚实登记为 `D-1532-02`）；`D-04` **默认 8 MiB 栈** live COSMIC Wayland 双轨 `age_renderqueue` `frame-0` 逐字节一致且篡改身份建窗前拒控（`rc=1`）；`D-05..D-08` 全过。最终收据 `station-d-vmware-receipt.json`（SHA-256 `e9d87bb746c20adfd29316a939f2c132f58b5a9e780acda2ccd6a168b820c649`）在 Windows 与 Spark 双端 `--validate-d-receipt` **PASS（0 违例）**。

---

<a id="station-e"></a>

## 4. Station E · 四站双轨联合签收与后置切换规程（2026-12-29 裁定修订 · 暂保留 RACE 双轨）

1. **Spark 隔离沙箱切换与物理退役全流程预演（`PLAN-1524` · ✅ 已通过，作后置切换技术可行性储备，主线零改动）**：
   - 驱动与实证收据：`scripts/m85_e_cutover_rehearsal.py` · `$HOME/autostack/plan-artifacts/plan-1524/m85-e/station-e-rehearsal-receipt.json`（`m85.station-e-rehearsal/1`，SHA-256 `2de3f050da00…`，`passed = true`，`total_wall_seconds = 131.507s`，0 符号链接）。
   - 在独立丢弃克隆沙箱（`$P/tmp/sandbox-e-repo`）中真实完成五阶段动作：① 核验 `master` 保持 RACE 默认、5/5 盘上手写语法未改、`PLAN-1515`/`PLAN-1519`/`PLAN-1523` 上游收据有效；② 仅在沙箱将 `AceImplChoice::default()` 从 `Rust` 切至 `Auto`，离线编译并跑通 `auto-host-runtime` 单测（`ace_impl` 6/0、`aace_cli` 5/0）、省略 `--ace-impl` 默认 AACE 5 命令全通（`origin = default_omitted`、`race_invocations = 0`、`project_rs_invocations = 0`）及显式 `--ace-impl=rust` 受控回退，并只读盘点 `SVC-13` `CS-34..37` 与 `auto-man@599270eb` 5 文件切换清单；③ 仅在沙箱**物理删除全部 5 份盘上手写语法源码**（实证 `Parser-022` T-06 可行性），`aace-module-dependencies.py --check --check-m8-isolation` 依然通过，默认省略 `--ace-impl` 跑通全部 6 款代表应用（`counter=32, notes=47, explorer=53, launcher=61, autoterm=74, settings=88`，静态 ARM64 ELF64 与 Station A 逐字节一致，`LIVE_ALLOCS=0`）并验证缺失 SDK（`aace.sdk/missing-root`）与 1B 篡改 SDK（`aace.sdk/digest-mismatch`）均 fail-closed 零静默回落；④ `finally` 彻底销毁沙箱（`sandbox_cleaned_up = true`、`leftover_worktrees = 0`），复核 `master` 依然为 **RACE 默认**且 5/5 手写语法 **0 字节未变**。
2. **Station E · 四站双轨联合签收（✅ 已完成，2026-12-30，[PLAN-1532](../../plans/archive/1532-m85-final-closure-and-dual-track-signoff.md)，标签 `v0.6-M8.5`）**：
   - 已在 `cb0a036d0a` 完成 `A+B+C+D` 四站同版收据校验（0 违例）、Spark ARM64 受影响门禁全绿（`aace-module-dependencies.py` 0 违例、`test_m85_cde_readiness.py` 10/10、`test_m85_dual_track_gate.py` PASS、`ace-abi` check/lib PASS、`branch_ownership_1531` 10/10）；主检出单实例 `fixed-tests.py all`（`208.148s`）**32/35 组 PASS**（`infra-meter` `NOT_APPLICABLE`），余 3 项既非 `PLAN-1532` 触面的前置失败已诚实登记至 `KNOWN-DEBT-AND-RISKS.md`（`D-1532-01`）。已创建附注标签 **`v0.6-M8.5`**，**按 2026-12-29 裁定保留 RACE 默认、保留 RACE/AACE 双轨并行、不删 5 份手写语法源码与 RACE crate**，**放行 M9**。
3. **正式默认切换与 RACE 物理退役（已从 M8.5-E 解耦，后置至 M9+ 或 v0.6 终局里程碑）**：
   - `PLAN-1524` 预演验证的切换规程（`AceImplChoice::Rust → Auto`、`SVC-13` / `auto-man` 切换、物理删除旧 RACE 主体与 5 份手写语法源码闭环 `Parser-022` T-06、恢复 `ACE`/`AC`/`AV`/`A2R` 产品命名）**保留为后续切换剧本**，仅在以下条件全部达成并获批准后执行（或作为 **v0.6 最终收官阶段里程碑**）：
     - AACE（含 `AA2R` 转 Rust 产物、标准库、CLI `emit-rust`）与 RACE 基本齐平；
     - 能直接编译并跑通 **`auto-ui` 示例集**、**`auto-edit`**、**首发真实应用全量源码**（而非微模型）与完整 **`auto-os` 桌面**；
     - 独立切换前预演、回退与三路恢复全部复验通过。
